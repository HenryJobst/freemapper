// SPDX-License-Identifier: AGPL-3.0-or-later

//! The tile download of LGB and GeoSN: where the tiles and their currency lists lie in the
//! cache, which publication of a tile is current, and the nDSM point clouds of LGB.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::cache::STALE_PART_AGE;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::geometry::provider_tiles_in;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, NdsmInput, OrthophotoInput, RasterArea, StoredRasters,
};

use crate::fetch::{
    CacheDir, FetchError, FetchMode, FetchedTile, Fetcher, get_with_retries, write_cache_file,
};
use crate::lgb::{
    Addresses, Product, ProductTiles as _, TileCurrency, TileProvider, parse_currency_csv,
};
use crate::note::{Arg, Note, note};
use crate::tiles::TileId;

/// Where the tiles of LGB and GeoSN and their currency lists lie in the cache. It stays here,
/// beside the tile download, until the tile backends move (ADR 0082).
pub trait TilePaths {
    fn tile_path(&self, product: Product, tile: TileId, published: NaiveDate) -> PathBuf;

    /// Folder of the cached nDSM point clouds.
    fn ndsm_dir(&self) -> PathBuf;

    /// Cached nDSM file of `tile`, named after the server date (`<tile>.laz` when undated).
    fn ndsm_path(&self, tile: TileId, published: Option<NaiveDate>) -> PathBuf;

    /// Whether some publication of `tile` of `product` is cached.
    fn has_tile(&self, product: Product, tile: TileId) -> bool;

    /// Whether an nDSM point cloud of `tile` is cached.
    fn has_ndsm(&self, tile: TileId) -> bool;

    fn currency_csv_path(&self, product: Product) -> PathBuf;

    /// The collected GeoSN tile index rows of `product`.
    fn currency_index_path(&self, product: Product) -> PathBuf;
}

/// The folder of `product` in the cache.
fn product_dir(cache: &CacheDir, product: Product) -> PathBuf {
    cache
        .provider_dir(product.provider_dir_name())
        .join(product.cache_dir_name())
}

impl TilePaths for CacheDir {
    fn tile_path(&self, product: Product, tile: TileId, published: NaiveDate) -> PathBuf {
        product_dir(self, product).join(format!("{}_{published}.zip", tile.name()))
    }

    fn ndsm_dir(&self) -> PathBuf {
        self.provider_dir("lgb").join("ndom")
    }

    fn ndsm_path(&self, tile: TileId, published: Option<NaiveDate>) -> PathBuf {
        self.ndsm_dir().join(match published {
            Some(date) => format!("{}_{date}.laz", tile.name()),
            None => format!("{}.laz", tile.name()),
        })
    }

    fn has_tile(&self, product: Product, tile: TileId) -> bool {
        let probe = self.tile_path(product, tile, NaiveDate::MIN);
        !cached_versions(&probe, tile).is_empty()
    }

    fn has_ndsm(&self, tile: TileId) -> bool {
        !cached_ndsm(&self.ndsm_dir(), tile).is_empty()
    }

    fn currency_csv_path(&self, product: Product) -> PathBuf {
        product_dir(self, product).join("currency.csv")
    }

    fn currency_index_path(&self, product: Product) -> PathBuf {
        product_dir(self, product).join("currency.json")
    }
}

/// Makes `tiles` of `product` available in `cache` and returns them in the given order.
///
/// Online, the currency CSV is downloaded on every call and a tile is downloaded only when the
/// cache lacks its current publication. Offline, the cached CSV and archives are used.
pub fn fetch_tiles(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    product: Product,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<FetchedTile>, FetchError> {
    fetch_tiles_at(
        &Addresses::builtin(),
        fetcher,
        cache,
        product,
        tiles,
        mode,
        progress,
    )
}

/// [`fetch_tiles`] from the LGB folders `addresses` names (GeoSN products ignore them).
pub fn fetch_tiles_at(
    addresses: &Addresses,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    product: Product,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<FetchedTile>, FetchError> {
    let table = currency_table(addresses, fetcher, cache, product, tiles, mode, progress)?;
    let uncovered: Vec<TileId> = tiles
        .iter()
        .copied()
        .filter(|tile| !table.contains_key(tile))
        .collect();
    if !uncovered.is_empty() {
        return Err(not_in_table(product, mode, uncovered));
    }
    let mut fetched = Vec::new();
    let mut missing = Vec::new();
    for &tile in tiles {
        match fetch_tile(
            fetcher,
            cache,
            product,
            tile,
            table[&tile].clone(),
            mode,
            progress,
        )? {
            Some(tile) => fetched.push(tile),
            None => missing.push(tile),
        }
    }
    if !missing.is_empty() {
        return Err(FetchError::MissingOffline(product, missing));
    }
    Ok(fetched)
}

/// One tile of [`fetch_tiles_each`] and how fetching it went.
pub type TileOutcome = (TileId, Result<FetchedTile, FetchError>);

/// Like [`fetch_tiles`], but every tile succeeds or fails on its own; only a currency CSV that
/// cannot be read fails the whole call.
pub fn fetch_tiles_each(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    product: Product,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<TileOutcome>, FetchError> {
    fetch_tiles_each_at(
        &Addresses::builtin(),
        fetcher,
        cache,
        product,
        tiles,
        mode,
        progress,
    )
}

/// [`fetch_tiles_each`] from the LGB folders `addresses` names (GeoSN products ignore them).
pub fn fetch_tiles_each_at(
    addresses: &Addresses,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    product: Product,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<TileOutcome>, FetchError> {
    let table = currency_table(addresses, fetcher, cache, product, tiles, mode, progress)?;
    Ok(tiles
        .iter()
        .map(|&tile| {
            let result = match table.get(&tile) {
                None => Err(not_in_table(product, mode, vec![tile])),
                Some(entry) => {
                    fetch_tile(fetcher, cache, product, tile, entry.clone(), mode, progress)
                        .and_then(|fetched| {
                            fetched.ok_or(FetchError::MissingOffline(product, vec![tile]))
                        })
                }
            };
            (tile, result)
        })
        .collect())
}

/// Tiles missing from the currency table: not published, or (GeoSN offline, whose cached index
/// only holds the areas asked for before) not fetched yet.
fn not_in_table(product: Product, mode: FetchMode, tiles: Vec<TileId>) -> FetchError {
    if mode == FetchMode::Offline && product.provider() == TileProvider::GeoSn {
        FetchError::MissingOffline(product, tiles)
    } else {
        FetchError::TilesNotCovered(tiles)
    }
}

/// Currency and download URL of each tile a provider publishes.
type CurrencyTable = HashMap<TileId, (TileCurrency, String)>;

/// The currency table of `product`, from its provider: the LGB currency CSV or the GeoSN tile
/// index. Online the answer replaces (CSV) or extends (index) the cached copy once it parses;
/// offline the cached copy is used.
fn currency_table(
    addresses: &Addresses,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    product: Product,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<CurrencyTable, FetchError> {
    match product.provider() {
        TileProvider::Lgb => {
            lgb_currency_table(addresses, fetcher, cache, product, tiles, mode, progress)
        }
        TileProvider::GeoSn => geosn_currency_table(
            (fetcher, &addresses.geosn.index),
            cache,
            product,
            tiles,
            mode,
            progress,
        ),
    }
}

fn lgb_currency_table(
    addresses: &Addresses,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    product: Product,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<CurrencyTable, FetchError> {
    let csv_path = cache.currency_csv_path(product);
    let csv = match mode {
        FetchMode::Online => {
            let url = addresses.currency_url_of(product);
            progress(note!("progress-downloading", url = &url));
            get_with_retries(fetcher, &url, |bytes| Ok(bytes.to_vec()))?
        }
        FetchMode::Offline => match std::fs::read(&csv_path) {
            Ok(bytes) => bytes,
            Err(_) => return Err(FetchError::MissingOffline(product, tiles.to_vec())),
        },
    };
    let table = parse_currency_csv(&String::from_utf8_lossy(&csv))?;
    if mode == FetchMode::Online {
        // Only a CSV that parsed replaces the cached one, so `--offline` keeps working.
        write_cache_file(&csv_path, &csv)?;
    }
    Ok(table
        .into_iter()
        .map(|(tile, currency)| (tile, (currency, addresses.tile_url_of(product, tile))))
        .collect())
}

/// The GeoSN index rows of `tiles`. The index is queried per area, so the cached copy collects
/// the rows of every query (`{"33414-5654": ["2024-11-30", "https://…"], …}`).
fn geosn_currency_table(
    (fetcher, index): (&dyn Fetcher, &str),
    cache: &CacheDir,
    product: Product,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<CurrencyTable, FetchError> {
    let path = cache.currency_index_path(product);
    let mut cached: std::collections::BTreeMap<String, (NaiveDate, String)> = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    if mode == FetchMode::Online {
        let url = crate::sources::geosn::index_url(index, product, tiles);
        progress(note!(
            in crate::messages::NOTES, "progress-tile-index-download",
            product = format!("{product}")
        ));
        let index = get_with_retries(fetcher, &url, |answer| {
            crate::sources::geosn::parse_index(&String::from_utf8_lossy(answer)).map_err(
                |message| FetchError::Http {
                    url: url.clone(),
                    message,
                },
            )
        })?;
        // A row that is left out makes its tile a missing one; the count points at the list.
        for (key, count) in [
            ("warning-list-rows-unusable", index.unusable),
            ("warning-list-rows-undated", index.undated),
        ] {
            if count > 0 {
                progress(
                    Note::of(&crate::messages::NOTES, key)
                        .with("count", count)
                        .with("model", crate::note::model(&format!("{product}"))),
                );
            }
        }
        for row in index.rows {
            let download = row.url.unwrap_or_else(|| product.tile_url(row.tile));
            cached.insert(row.tile.name(), (row.currency, download));
        }
        let json = serde_json::to_vec(&cached).expect("index table serialises");
        write_cache_file(&path, &json)?;
    } else if cached.is_empty() {
        return Err(FetchError::MissingOffline(product, tiles.to_vec()));
    }
    Ok(cached
        .into_iter()
        .filter_map(|(name, (date, url))| {
            let currency = TileCurrency {
                created: date,
                revised: None,
                published: date,
            };
            Some((TileId::parse(&name)?, (currency, url)))
        })
        .collect())
}

/// One tile of `product` in the cache; `None` offline when no version of it is cached.
fn fetch_tile(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    product: Product,
    tile: TileId,
    (mut currency, url): (TileCurrency, String),
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Option<FetchedTile>, FetchError> {
    let mut zip = cache.tile_path(product, tile, currency.published);
    if zip.exists() {
        progress(note!(in crate::messages::NOTES, "progress-tile-cached", tile = tile.name()));
    } else if mode == FetchMode::Offline {
        match newest_cached_version(&zip, tile) {
            Some((published, older)) => {
                progress(note!(
                    "warning-tile-cached-older",
                    product = format!("{product}"),
                    tile = tile.name(),
                    published = published.to_string(),
                    newer = currency.published.to_string()
                ));
                currency.published = published;
                zip = older;
            }
            None => return Ok(None),
        }
    } else {
        progress(note!("progress-downloading", url = &url));
        let bytes = get_with_retries(fetcher, &url, |bytes| Ok(bytes.to_vec()))?;
        check_archive(&bytes, product, tile).map_err(|message| FetchError::CorruptArchive {
            url: url.clone(),
            message,
        })?;
        write_cache_file(&zip, &bytes)?;
        remove_older_versions(&zip, tile)?;
        freemapper_fs::remove_stale_cache_parts(zip.parent().expect("cache paths"), STALE_PART_AGE);
    }
    Ok(Some(FetchedTile {
        product,
        tile,
        url,
        currency,
        zip,
    }))
}

/// A cached nDSM point cloud of one tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NdsmTile {
    pub tile: TileId,
    pub url: String,
    /// The server's `Last-Modified` date, if it sends one.
    pub published: Option<NaiveDate>,
    pub path: PathBuf,
}

/// Makes the nDSM point clouds of `tiles` available in `cache`. A tile is downloaded when the
/// server's `Last-Modified` date has no cached file yet; tiles the server does not have are
/// skipped with a warning. Offline, the newest cached file per tile is used.
pub fn fetch_ndsm_tiles(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<NdsmTile>, FetchError> {
    fetch_ndsm_tiles_at(&Addresses::builtin(), fetcher, cache, tiles, mode, progress)
}

/// [`fetch_ndsm_tiles`] from the folder `addresses` names.
pub fn fetch_ndsm_tiles_at(
    addresses: &Addresses,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    tiles: &[TileId],
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<NdsmTile>, FetchError> {
    let dir = cache.ndsm_dir();
    let mut fetched = Vec::new();
    for &tile in tiles {
        let url = addresses.ndsm_tile_url(tile);
        let cached = cached_ndsm(&dir, tile);
        if mode == FetchMode::Offline {
            match cached.into_iter().next() {
                Some((published, path)) => fetched.push(NdsmTile {
                    tile,
                    url,
                    published,
                    path,
                }),
                None => progress(
                    note!(in crate::messages::NOTES, "warning-ndsm-no-cached", tile = tile.name()),
                ),
            }
            continue;
        }
        // The nDSM is only a template: a failing server falls back to the cache or skips the tile.
        let unavailable = |reason: Arg, progress: &mut dyn FnMut(Note)| {
            let fallback = cached.first().cloned();
            progress(if fallback.is_some() {
                note!(
                    in crate::messages::NOTES, "warning-ndsm-tile-unavailable-cached",
                    tile = tile.name(),
                    reason = reason
                )
            } else {
                note!(
                    in crate::messages::NOTES, "warning-ndsm-tile-unavailable-skipped",
                    tile = tile.name(),
                    reason = reason
                )
            });
            fallback
        };
        let published = match fetcher.last_modified(&url) {
            Ok(date) => date,
            Err(FetchError::NotFound(_)) => {
                progress(
                    note!(in crate::messages::NOTES, "progress-ndsm-not-published", tile = tile.name()),
                );
                continue;
            }
            Err(e) => {
                if let Some((published, path)) = unavailable(Arg::error(e), progress) {
                    fetched.push(NdsmTile {
                        tile,
                        url,
                        published,
                        path,
                    });
                }
                continue;
            }
        };
        let path = cache.ndsm_path(tile, published);
        if path.exists() {
            progress(note!(in crate::messages::NOTES, "progress-ndsm-cached", tile = tile.name()));
        } else {
            progress(note!("progress-downloading", url = &url));
            let bytes = match get_with_retries(fetcher, &url, |b| check_las(&url, b.to_vec())) {
                Ok(bytes) => bytes,
                Err(e) => {
                    if let Some((published, path)) = unavailable(Arg::error(e), progress) {
                        fetched.push(NdsmTile {
                            tile,
                            url,
                            published,
                            path,
                        });
                    }
                    continue;
                }
            };
            write_cache_file(&path, &bytes)?;
            for (_, older) in cached_ndsm(&dir, tile)
                .into_iter()
                .filter(|(_, p)| *p != path)
            {
                let _ = std::fs::remove_file(older);
            }
        }
        fetched.push(NdsmTile {
            tile,
            url,
            published,
            path,
        });
    }
    Ok(fetched)
}

/// Checks that `bytes` is a complete LAS/LAZ point cloud: the header, the LAZ chunk table at the
/// end of the file and the point count all have to be readable.
fn check_las(url: &str, bytes: Vec<u8>) -> Result<Vec<u8>, FetchError> {
    let corrupt = |message: String| FetchError::CorruptArchive {
        url: url.to_string(),
        message: format!("not a complete LAS point cloud: {message}"),
    };
    {
        let mut reader = las::Reader::new(std::io::Cursor::new(bytes.clone()))
            .map_err(|e| corrupt(e.to_string()))?;
        let total = reader.header().number_of_points();
        // The last chunk ends the file: reading the final point fails on a truncated download.
        if total > 0 {
            reader.seek(total - 1).map_err(|e| corrupt(e.to_string()))?;
            reader.read_points(1).map_err(|e| corrupt(e.to_string()))?;
        }
    }
    Ok(bytes)
}

/// Cached nDSM files of `tile`, newest first (undated ones last).
pub fn cached_ndsm(dir: &Path, tile: TileId) -> Vec<(Option<NaiveDate>, PathBuf)> {
    let name = tile.name();
    let mut files: Vec<(Option<NaiveDate>, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name().to_string_lossy().into_owned();
            let stem = file.strip_prefix(&name)?.strip_suffix(".laz")?;
            let date = match stem {
                "" => None,
                dated => Some(dated.strip_prefix('_')?.parse().ok()?),
            };
            Some((date, entry.path()))
        })
        .collect();
    files.sort_by_key(|(date, _)| std::cmp::Reverse(*date));
    files
}

/// Checks that `bytes` is a zip archive with the tile's raster and world file, reading both
/// members to the end so their checksums are verified.
fn check_archive(bytes: &[u8], product: Product, tile: TileId) -> Result<(), String> {
    check_archive_within(
        bytes,
        product,
        tile,
        freemapper_sources::zip_range::MAX_TILE_MEMBER_BYTES,
    )
}

/// [`check_archive`] for members that unpack to at most `limit` bytes each.
fn check_archive_within(
    bytes: &[u8],
    product: Product,
    tile: TileId,
    limit: u64,
) -> Result<(), String> {
    use std::io::Read as _;
    let mut archive =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for member in [product.raster_member(tile), product.world_file_member(tile)] {
        let entry = archive
            .by_name(&member)
            .map_err(|e| format!("{member}: {e}"))?;
        // One byte more than the limit tells a member of exactly the limit from a larger one.
        let unpacked = std::io::copy(
            &mut entry.take(limit.saturating_add(1)),
            &mut std::io::sink(),
        )
        .map_err(|e| format!("{member}: {e}"))?;
        if unpacked > limit {
            return Err(format!("{member}: unpacks to more than {limit} bytes"));
        }
    }
    Ok(())
}

/// Cached publications of `tile` in the folder of `path`, newest first.
fn cached_versions(path: &Path, tile: TileId) -> Vec<(NaiveDate, PathBuf)> {
    let dir = path.parent().expect("cache paths have a parent");
    let prefix = format!("{}_", tile.name());
    let mut versions: Vec<(NaiveDate, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let date = name
                .strip_prefix(&prefix)?
                .strip_suffix(".zip")?
                .parse()
                .ok()?;
            Some((date, entry.path()))
        })
        .collect();
    versions.sort_by_key(|v| std::cmp::Reverse(v.0));
    versions
}

fn newest_cached_version(path: &Path, tile: TileId) -> Option<(NaiveDate, PathBuf)> {
    cached_versions(path, tile).into_iter().next()
}

/// Deletes the other cached publications of `tile` next to `current`.
fn remove_older_versions(current: &Path, tile: TileId) -> Result<(), FetchError> {
    let dir = current.parent().expect("cache paths have a parent");
    let prefix = format!("{}_", tile.name());
    let entries = std::fs::read_dir(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path != current && name.starts_with(&prefix) && name.ends_with(".zip") {
            std::fs::remove_file(&path).map_err(|e| FetchError::Io(path.clone(), e))?;
        }
    }
    Ok(())
}

/// The tile products of a tile provider.
pub struct TileProducts {
    /// The products every tile of the area must be recorded with.
    pub required: &'static [Product],
    /// The orthophoto tiles; `None`: the orthophoto is an image fetched for the area.
    pub orthophoto: Option<Product>,
    pub dtm: Product,
    pub dsm: Product,
}

/// What `derive` reads of a tile provider: the recorded tiles as archives in the cache.
pub fn tile_inputs(
    provider: &str,
    products: &TileProducts,
    env: &DeriveEnv<'_>,
    stored: &StoredRasters<'_>,
    area: &RasterArea,
) -> DeriveInputs {
    let needed = provider_tiles_in(
        env.regions,
        &area.region_bbox,
        provider,
        products.dtm.grid_km(),
    );
    let outdated: Vec<TileId> = needed
        .into_iter()
        .filter(|tile| {
            products.required.iter().any(|product| {
                !stored
                    .tiles
                    .iter()
                    .any(|r| r.product == *product && r.tile == tile.name())
            })
        })
        .collect();
    let tiles = |product: Product| -> Result<Vec<FetchedTile>, AdapterError> {
        let mut fetched = Vec::new();
        let mut missing = Vec::new();
        for record in stored.tiles.iter().filter(|r| r.product == product) {
            let tile = TileId::parse(&record.tile).ok_or_else(|| {
                AdapterError::ProjectFile(format!("invalid tile id {:?}", record.tile))
            })?;
            let zip = env.cache.tile_path(product, tile, record.published);
            if !zip.exists() {
                missing.push(tile);
                continue;
            }
            fetched.push(FetchedTile {
                product,
                tile,
                url: record.url.clone(),
                currency: TileCurrency {
                    created: record.currency,
                    revised: None,
                    published: record.published,
                },
                zip,
            });
        }
        if !missing.is_empty() {
            return Err(FetchError::MissingOffline(product, missing).into());
        }
        Ok(fetched)
    };
    DeriveInputs {
        outdated,
        orthophoto: match products.orthophoto {
            Some(product) => tiles(product).map(OrthophotoInput::Tiles),
            None => Ok(OrthophotoInput::Image),
        },
        dtm: tiles(products.dtm).map(HeightInput::Tiles),
        dsm: stored
            .tiles
            .iter()
            .any(|r| r.product == products.dsm)
            .then(|| tiles(products.dsm).map(HeightInput::Tiles)),
        ndsm: stored
            .ndsm_tiles
            .iter()
            .map(|record| NdsmInput {
                tile: record.tile.clone(),
                // The tile comes from the project file: only a valid tile id names a cache file.
                path: TileId::parse(&record.tile)
                    .map(|tile| env.cache.ndsm_path(tile, record.published)),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::Write as _;

    use super::*;
    use crate::lgb::ndsm_tile_url;

    /// Serves what was put in; every other address is not found.
    #[derive(Default)]
    struct MapFetcher {
        bodies: RefCell<HashMap<String, Vec<u8>>>,
        dates: RefCell<HashMap<String, NaiveDate>>,
    }

    impl Fetcher for MapFetcher {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.bodies
                .borrow()
                .get(url)
                .cloned()
                .ok_or_else(|| FetchError::NotFound(url.to_string()))
        }

        fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
            if self.bodies.borrow().contains_key(url) {
                Ok(self.dates.borrow().get(url).copied())
            } else {
                Err(FetchError::NotFound(url.to_string()))
            }
        }
    }

    const TILE: TileId = TileId {
        east_km: 421,
        north_km: 5821,
    };
    const PRODUCT: Product = Product::Dtm;

    fn serve_tile(fetcher: &MapFetcher, published: &str) {
        serve_tile_at(
            fetcher,
            &PRODUCT.currency_csv_url(),
            &PRODUCT.tile_url(TILE),
            published,
        );
    }

    fn serve_tile_at(fetcher: &MapFetcher, csv_url: &str, tile_url: &str, published: &str) {
        let csv = format!(
            "\u{feff}sheetnr;sheetname;creationdate;revisiondate;publicationdate;processstepdate\n{};;2018-11-27;;{published};\n",
            TILE.name()
        );
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(PRODUCT.raster_member(TILE), options)
            .unwrap();
        zip.write_all(b"raster").unwrap();
        zip.start_file(PRODUCT.world_file_member(TILE), options)
            .unwrap();
        zip.write_all(b"1\n0\n0\n-1\n421000.5\n5821999.5\n")
            .unwrap();
        let mut bodies = fetcher.bodies.borrow_mut();
        bodies.insert(csv_url.to_string(), csv.into_bytes());
        bodies.insert(tile_url.to_string(), zip.finish().unwrap().into_inner());
    }

    /// GitLab issue 37: the check unpacked both members to their end whatever their size, so a
    /// small archive that unpacks to gigabytes kept the run busy with it.
    #[test]
    fn an_archive_whose_member_unpacks_past_the_limit_is_refused() {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(PRODUCT.raster_member(TILE), options)
            .unwrap();
        zip.write_all(&[7; 1000]).unwrap();
        zip.start_file(PRODUCT.world_file_member(TILE), options)
            .unwrap();
        zip.write_all(b"1\n").unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert_eq!(check_archive_within(&bytes, PRODUCT, TILE, 1000), Ok(()));
        let error = check_archive_within(&bytes, PRODUCT, TILE, 999).unwrap_err();
        assert!(
            error.contains(&PRODUCT.raster_member(TILE)) && error.contains("999 bytes"),
            "{error}"
        );
        assert_eq!(check_archive(&bytes, PRODUCT, TILE), Ok(()));
    }

    /// Folders the manifest of a folder adapter may name instead of the built-in ones.
    fn moved() -> Addresses {
        Addresses {
            data: "https://tiles.example.org/data".to_string(),
            currency: "https://tiles.example.org/lists".to_string(),
            geosn: crate::geosn::Addresses::builtin(),
        }
    }

    /// A row of the GeoSN tile index without a usable tile name or without a date is left out,
    /// and the run says how many: such a tile comes out as missing, and without the count
    /// nothing points at the list.
    #[test]
    fn rows_of_the_geosn_index_that_are_left_out_are_counted() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let tile = TileId {
            east_km: 393,
            north_km: 5640,
        };
        let product = Product::SaxonyDtm;
        let addresses = Addresses::builtin();
        let index = crate::geosn::index_url(&addresses.geosn.index, product, &[tile]);
        let fetcher = MapFetcher::default();
        fetcher.bodies.borrow_mut().insert(
            index,
            br#"{"features":[
                {"attributes":{"Kachel":"3935640","Stand":"2024-11-27","Download":"https://example.org/tile.zip"}},
                {"attributes":{"Kachel":"39356","Stand":"2024-11-27"}},
                {"attributes":{"Kachel":"394x640","Stand":"2024-11-27"}},
                {"attributes":{"Kachel":"3955640","Stand":"unbekannt"}}
            ]}"#
            .to_vec(),
        );
        let mut notes = Vec::new();
        let table = currency_table(
            &addresses,
            &fetcher,
            &cache,
            product,
            &[tile],
            FetchMode::Online,
            &mut |n| notes.push(n.to_string()),
        )
        .unwrap();
        assert_eq!(table.len(), 1);
        let warnings: Vec<&String> = notes.iter().filter(|n| n.starts_with("warning:")).collect();
        assert_eq!(warnings.len(), 2, "{notes:?}");
        assert!(
            warnings[0].contains("2 rows") && warnings[0].contains("no usable tile name"),
            "{warnings:?}"
        );
        assert!(
            warnings[1].contains("1 row") && warnings[1].contains("no readable date"),
            "{warnings:?}"
        );
    }

    /// The currency table of a GeoSN product comes from the tile index: the tile with its date
    /// and its download address, kept in the cache for an offline run.
    #[test]
    fn the_currency_table_of_a_geosn_product_is_read_from_the_tile_index() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let tile = TileId {
            east_km: 393,
            north_km: 5640,
        };
        let product = Product::SaxonyDtm;
        let addresses = Addresses::builtin();
        let index = crate::geosn::index_url(&addresses.geosn.index, product, &[tile]);
        let fetcher = MapFetcher::default();
        fetcher.bodies.borrow_mut().insert(
            index,
            br#"{"features":[{"attributes":{"Kachel":"3935640","Stand":"2024-11-27","Download":"https://example.org/tile.zip"}}]}"#
                .to_vec(),
        );
        let table = currency_table(
            &addresses,
            &fetcher,
            &cache,
            product,
            &[tile],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        let (currency, url) = &table[&tile];
        assert_eq!(url, "https://example.org/tile.zip");
        assert_eq!(
            currency.published,
            NaiveDate::from_ymd_opt(2024, 11, 27).unwrap()
        );
        // Offline the kept index answers; the fetcher holds nothing now.
        let offline = currency_table(
            &addresses,
            &MapFetcher::default(),
            &cache,
            product,
            &[tile],
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(offline.len(), 1);
    }

    /// A tile is asked where the manifest says, never at the built-in address: the fetcher holds
    /// nothing else.
    #[test]
    fn the_tiles_come_from_the_folders_the_manifest_names() {
        let (csv, zip) = (
            "https://tiles.example.org/lists/bb_dgm_aktualitaet.csv",
            "https://tiles.example.org/data/dgm/tif/dgm_33421-5821.zip",
        );
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve_tile_at(&fetcher, csv, zip, "2026-01-26");
        let fetched = fetch_tiles_at(
            &moved(),
            &fetcher,
            &cache,
            PRODUCT,
            &[TILE],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetched[0].url, zip);

        let each = fetch_tiles_each_at(
            &moved(),
            &fetcher,
            &cache,
            PRODUCT,
            &[TILE],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(each[0].1.as_ref().unwrap().url, zip);
    }

    #[test]
    fn the_point_clouds_come_from_the_folder_the_manifest_names() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let url = "https://tiles.example.org/data/ndom/NDOM_33421-5821_LAS12.laz";
        fetcher
            .bodies
            .borrow_mut()
            .insert(url.to_string(), laz_bytes());
        fetcher.dates.borrow_mut().insert(
            url.to_string(),
            NaiveDate::from_ymd_opt(2025, 3, 4).unwrap(),
        );
        let fetched = fetch_ndsm_tiles_at(
            &moved(),
            &fetcher,
            &cache,
            &[TILE],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetched[0].url, url);
    }

    #[test]
    fn a_tile_is_downloaded_online_and_found_in_the_cache_offline() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve_tile(&fetcher, "2026-01-26");

        let online = fetch_tiles(
            &fetcher,
            &cache,
            PRODUCT,
            &[TILE],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(online.len(), 1);
        assert_eq!(online[0].tile, TILE);
        assert_eq!(online[0].url, PRODUCT.tile_url(TILE));
        assert_eq!(online[0].currency.published.to_string(), "2026-01-26");
        assert!(online[0].zip.exists());
        assert!(cache.currency_csv_path(PRODUCT).exists());

        let offline = fetch_tiles(
            &MapFetcher::default(),
            &cache,
            PRODUCT,
            &[TILE],
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(offline.len(), 1);
        assert_eq!(offline[0].zip, online[0].zip);
    }

    #[test]
    fn each_tile_succeeds_or_fails_on_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve_tile(&fetcher, "2026-01-26");
        let other = TileId {
            east_km: 422,
            north_km: 5821,
        };
        let outcomes = fetch_tiles_each(
            &fetcher,
            &cache,
            PRODUCT,
            &[TILE, other],
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(outcomes.len(), 2);
        assert_eq!(outcomes[0].0, TILE);
        assert!(outcomes[0].1.as_ref().unwrap().zip.exists());
        assert_eq!(outcomes[1].0, other);
        assert!(matches!(outcomes[1].1, Err(FetchError::TilesNotCovered(_))));
    }

    #[test]
    fn offline_without_a_cached_tile_is_missing_and_not_empty() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve_tile(&fetcher, "2026-01-26");
        // Only the currency list is cached, not the tile.
        let csv = cache.currency_csv_path(PRODUCT);
        std::fs::create_dir_all(csv.parent().unwrap()).unwrap();
        std::fs::write(&csv, fetcher.get(&PRODUCT.currency_csv_url()).unwrap()).unwrap();
        let result = fetch_tiles(
            &fetcher,
            &cache,
            PRODUCT,
            &[TILE],
            FetchMode::Offline,
            &mut |_| {},
        );
        assert!(matches!(result, Err(FetchError::MissingOffline(_, tiles)) if tiles == [TILE]));
    }

    fn laz_bytes() -> Vec<u8> {
        let mut writer = las::Writer::new(
            std::io::Cursor::new(Vec::new()),
            las::Builder::from((1, 2)).into_header().unwrap(),
        )
        .unwrap();
        for i in 0..5 {
            writer
                .write_point(las::Point {
                    x: f64::from(i),
                    y: 1.0,
                    z: 2.0,
                    ..Default::default()
                })
                .unwrap();
        }
        writer.into_inner().unwrap().into_inner()
    }

    #[test]
    fn an_ndsm_tile_is_downloaded_online_and_used_from_the_cache_offline() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let url = ndsm_tile_url(TILE);
        fetcher.bodies.borrow_mut().insert(url.clone(), laz_bytes());
        let date = NaiveDate::from_ymd_opt(2025, 3, 4).unwrap();
        fetcher.dates.borrow_mut().insert(url.clone(), date);

        let online =
            fetch_ndsm_tiles(&fetcher, &cache, &[TILE], FetchMode::Online, &mut |_| {}).unwrap();
        assert_eq!(online.len(), 1);
        assert_eq!(online[0].tile, TILE);
        assert_eq!(online[0].url, url);
        assert_eq!(online[0].published, Some(date));
        assert!(online[0].path.exists());

        let offline = fetch_ndsm_tiles(
            &MapFetcher::default(),
            &cache,
            &[TILE],
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(offline.len(), 1);
        assert_eq!(offline[0].path, online[0].path);
    }
}
