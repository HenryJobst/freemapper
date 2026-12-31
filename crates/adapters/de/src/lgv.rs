// SPDX-License-Identifier: AGPL-3.0-or-later

//! LGV Hamburg open data (dl-de/by-2-0, "Freie und Hansestadt Hamburg, Landesbetrieb
//! Geoinformation und Vermessung (LGV)"), all in EPSG:25832: ALKIS from the OGC API with its
//! ASCII spellings normalised to the LGB ones.

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterConfig, RasterKind};
use freemapper_adapter_api::records::{AdapterId, WcsRecord, stored_bbox};
use freemapper_sources::raster_fetch::{
    SURFACE_RELPATH, TERRAIN_RELPATH, fetch_wms_orthophoto, keep_stored_surface, keep_surface,
    warn_beyond_state,
};
use freemapper_sources::wms::OrthophotoSource;

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::crs::BoundingBox;
#[cfg(any(test, feature = "testing"))]
use crate::crs::Crs;
use crate::fetch::{CacheDir, FetchError, FetchMode, Fetcher, write_cache_file};
use crate::note::{Arg, Note, note};
use crate::raster::{GridSpec, Raster};
use crate::sources::float_tiff::{decode_float_tiff, write_float_raster};
use crate::sources::region::{HAMBURG, tile_centre_in};
use crate::sources::wms::WmsService;
use crate::sources::zip_range::{
    cached_member, find_member, parse_directory, read_directory_bytes, refused,
};
use crate::tiles::{TileId, tiles_covering};

/// What the WMS request adds to the address of the manifest: the leaf-off True-DOP time series
/// is pinned to the open 2026 vintage (a missing `TIME` would follow the newest, and 2023 is a
/// closed-licence satellite image).
const WMS_EXTRA: &str = "&TIME=2026";
/// The orthophoto WMS, as the manifest of Hamburg declares it (`[orthophoto]`, issue #273); the
/// tests are held to these values.
#[cfg(any(test, feature = "testing"))]
pub const WMS: WmsService = WmsService {
    url: Cow::Borrowed("https://geodienste.hamburg.de/wms_dop_zeitreihe_unbelaubt"),
    layer: Cow::Borrowed("dop_zeitreihe_unbelaubt"),
    crs: Crs::Utm32,
    extra: Cow::Borrowed(WMS_EXTRA),
    max_px: 4000,
};
/// The flight dates of the DOP tiles, per vintage, as the manifest of Hamburg declares them.
#[cfg(any(test, feature = "testing"))]
pub const METADATA_URL: &str = "https://www.daten-hamburg.de/opendata/fernerkundung_luftbilder/dop_unbelaubt/DOP_unbelaubt_AdV-Metadaten_Hamburg.zip";
const VINTAGE: &str = "2026";

/// The flight date (`DD.MM.YYYY`) of the orthophoto tile at the centre of `bbox`
/// (EPSG:25832), from the metadata archive at `metadata_url`; `None` when the metadata does not
/// tell it.
pub fn flight_date(
    fetcher: &dyn Fetcher,
    metadata_url: &str,
    bbox: &BoundingBox,
) -> Option<String> {
    use std::io::Read as _;
    let bytes = crate::fetch::get_with_retries(fetcher, metadata_url, |b| Ok(b.to_vec())).ok()?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let wanted = format!("AdV-Metadaten_DOP_{VINTAGE}_unbelaubt_hh.csv");
    let index = (0..archive.len()).find(|&i| {
        archive.by_index(i).is_ok_and(|f| {
            f.name()
                .is_ok_and(|n| n.rsplit('/').next() == Some(wanted.as_str()))
        })
    })?;
    let mut raw = Vec::new();
    archive.by_index(index).ok()?.read_to_end(&mut raw).ok()?;
    // UTF-8 with BOM in the newer vintages, Latin-1 in the older ones.
    let text = String::from_utf8(raw.clone())
        .unwrap_or_else(|_| raw.iter().map(|&b| char::from(b)).collect());
    let (e, n) = (
        ((bbox.min_e + bbox.max_e) / 2000.0).floor(),
        ((bbox.min_n + bbox.max_n) / 2000.0).floor(),
    );
    let tile = format!("dop20rgbi_32_{e:03}_{n:04}_1_hh_{VINTAGE}.tif");
    text.lines().find_map(|line| {
        let mut fields = line.split(';');
        (fields.next()? == tile)
            .then(|| fields.next().map(str::to_string))
            .flatten()
    })
}

/// A statewide height model archive (1 km Float32 GeoTIFF tiles, 2022).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// DGM1 from the 2022 laser scan.
    Dgm1,
    /// bDOM, the image-based 1 m surface model of 2022.
    Bdom,
}

impl Model {
    /// The archive the manifest of Hamburg declares (`dgm1` and `bdom` of its `endpoints`). The
    /// backend reads the address from its config; this one names the release folder the
    /// download estimate looks into.
    pub fn archive_url(self) -> &'static str {
        match self {
            Self::Dgm1 => {
                "https://archiv.transparenz.hamburg.de/hmbtgarchive/HMDK/dgm1_hh_2022-04-30_258334_snap_1.zip"
            }
            Self::Bdom => {
                "https://www.daten-hamburg.de/opendata/Digitales_Hoehenmodell_bDOM/dom1_hh_2022-11-21.zip"
            }
        }
    }

    /// The archive's file stem; the cache keeps each release apart, so a newer archive is
    /// never mixed with tiles of an older one.
    pub fn release(self) -> &'static str {
        release_of(self.archive_url())
    }

    /// When the release was surveyed, as recorded in the project.
    pub fn date(self) -> &'static str {
        match self {
            Self::Dgm1 => "2022-03",
            Self::Bdom => "2022",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dgm1 => "terrain model (LGV DGM1 2022)",
            Self::Bdom => "surface model (LGV bDOM 2022)",
        }
    }

    /// Start of the tile file names, e.g. `dgm1_32_565_5937_1_hh_2022.tif`.
    fn file_prefix(self) -> &'static str {
        match self {
            Self::Dgm1 => "dgm1",
            Self::Bdom => "dom1",
        }
    }

    /// Where a tile of this model out of the archive at `archive` is cached: named after the
    /// tile, never the archive member, in the folder of the release of that archive.
    pub fn tile_cache_file(self, cache: &CacheDir, tile: TileId, archive: &str) -> PathBuf {
        cache
            .provider_dir("lgv")
            .join(self.cache_name())
            .join(release_of(archive))
            .join(format!(
                "{}_32_{:03}_{:04}_.tif",
                self.file_prefix(),
                tile.east_km,
                tile.north_km
            ))
    }

    fn cache_name(self) -> &'static str {
        match self {
            Self::Dgm1 => "dgm1",
            Self::Bdom => "bdom",
        }
    }
}

/// The release folder of the archive at `url`: its file stem.
fn release_of(url: &str) -> &str {
    let file = url.rsplit('/').next().unwrap_or_default();
    file.strip_suffix(".zip").unwrap_or(file)
}

/// `tile 32_566_5937` or `tiles 32_566_5937, 32_567_5937`, as LGV names its 1 km tiles.
pub fn tile_names(tiles: &[TileId]) -> String {
    let noun = if tiles.len() == 1 { "tile" } else { "tiles" };
    format!("{noun} {}", names(tiles))
}

pub(crate) use freemapper_sources::height_model::names;
use freemapper_sources::height_model::{HeightModel, paste_tile, short_name};

/// The 1 km tiles of `model` over `bbox` (EPSG:25832), read out of the statewide archive and
/// cached, mosaicked into a Float32 GeoTIFF `out` with its world file. Tiles outside Hamburg
/// are missing from the archive and stay empty; returned are the missing tiles inside Hamburg.
/// No tile at all is an error (the archive was renamed or restructured).
#[cfg(any(test, feature = "testing"))]
pub fn fetch_model(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    mode: FetchMode,
    model: Model,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<HeightModel, FetchError> {
    fetch_model_from(
        fetcher,
        cache,
        mode,
        (model, model.archive_url()),
        bbox,
        root,
        out,
    )
}

/// `fetch_model` for the archive at `url`, which the cache keeps under its own release.
pub fn fetch_model_from(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    mode: FetchMode,
    (model, url): (Model, &str),
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<HeightModel, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut raster = Raster::filled(grid, f32::NAN);
    let dir = cache
        .provider_dir("lgv")
        .join(model.cache_name())
        .join(release_of(url));
    // The member count (u16, little-endian), then the central directory.
    let directory_file = dir.join("directory.bin");
    let offline_hint = |what: &str| {
        refused(
            url,
            format!("offline and not cached: {what}; run `freemapper fetch` online"),
        )
    };
    let members = match mode {
        FetchMode::Online => {
            let (directory, count) = read_directory_bytes(fetcher, url)?;
            let members =
                parse_directory(&directory, count).map_err(|message| refused(url, message))?;
            // Kept only once it parsed, so a broken answer never replaces a good copy.
            write_cache_file(
                &directory_file,
                &[&count.to_le_bytes()[..], &directory].concat(),
            )?;
            members
        }
        FetchMode::Offline => {
            let cached = std::fs::read(&directory_file).map_err(|_| offline_hint(model.label()))?;
            let (count, directory) = cached
                .split_at_checked(2)
                .ok_or_else(|| offline_hint(model.label()))?;
            parse_directory(directory, u16::from_le_bytes([count[0], count[1]]))
                .map_err(|message| refused(url, message))?
        }
    };
    let mut found = 0;
    let mut missing = Vec::new();
    let mut warnings = Vec::new();
    for tile in tiles_covering(bbox) {
        let prefix = format!(
            "{}_32_{:03}_{:04}_",
            model.file_prefix(),
            tile.east_km,
            tile.north_km
        );
        let Some(member) = find_member(&members, |file| {
            file.starts_with(&prefix) && file.ends_with(".tif")
        }) else {
            if tile_centre_in(tile, HAMBURG) {
                missing.push(tile);
            }
            continue;
        };
        found += 1;
        // Named after the tile, never after the archive's member name (which comes from the
        // server and could hold `..` or `\`).
        let file = dir.join(format!("{prefix}.tif"));
        let bytes = cached_member(fetcher, mode, url, member, &file, || {
            offline_hint(&member.name)
        })?;
        let part = decode_float_tiff(&bytes).map_err(|message| refused(url, message))?;
        let empty = paste_tile(&mut raster, &part).map_err(|message| refused(url, message))?;
        if empty > 0 {
            warnings.push(note!(
                "warning-model-tile-cells-empty",
                model = crate::note::model(model.label()),
                tile = short_name(tile),
                count = empty
            ));
        }
    }
    if found == 0 {
        return Err(refused(
            url,
            format!(
                "no tile of the {} covers the map area; the archive may have been renamed",
                model.label()
            ),
        ));
    }
    write_float_raster(&raster, root, out, url)?;
    Ok(HeightModel {
        missing,
        warnings,
        ..HeightModel::default()
    })
}

#[cfg(any(test, feature = "testing"))]
/// The ALKIS-vereinfacht OGC API collections (LGB-like JSON, `next` links, EPSG:25832).
pub const BUILDINGS_ENDPOINT: &str =
    "https://api.hamburg.de/datasets/v1/alkis_vereinfacht/collections/GebaeudeBauwerk/items";
#[cfg(any(test, feature = "testing"))]
pub const LAND_USE_ENDPOINT: &str =
    "https://api.hamburg.de/datasets/v1/alkis_vereinfacht/collections/NutzungFlurstueck/items";

/// The provider id of the adapters.
const PROVIDER: &str = "lgv";

/// The rasters of LGV (Hamburg): requested for the area and stored in the project folder.
pub struct LgvBackend {
    info: ProviderInfo,
    /// The orthophoto WMS and the addresses of the metadata and of the two archives, as the
    /// manifest says them.
    wms: WmsService,
    addresses: Addresses,
}

/// The addresses of the files LGV serves besides the WMS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addresses {
    /// The flight dates of the orthophoto tiles.
    pub metadata: String,
    /// The DGM1 archive.
    pub dgm1: String,
    /// The bDOM archive.
    pub bdom: String,
}

impl Addresses {
    /// The addresses `config` states.
    pub fn of(config: &RasterConfig) -> Result<Self, String> {
        Ok(Self {
            metadata: config.require("lgv", "metadata")?,
            dgm1: config.require("lgv", "dgm1")?,
            bdom: config.require("lgv", "bdom")?,
        })
    }

    fn of_model(&self, model: Model) -> &str {
        match model {
            Model::Dgm1 => &self.dgm1,
            Model::Bdom => &self.bdom,
        }
    }
}

impl LgvBackend {
    /// The backend that asks `wms` for the orthophoto (the vintage is added here) and the
    /// archives at `addresses`.
    pub fn with_addresses(wms: WmsService, addresses: Addresses) -> Self {
        let wms = WmsService {
            extra: Cow::Borrowed(WMS_EXTRA),
            ..wms
        };
        Self {
            wms,
            addresses,
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some("lgv".to_string()),
                terrain_source: "lgv-dgm1".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl LgvBackend {
    /// The backend with the addresses the manifest of Hamburg declares.
    pub fn new() -> Self {
        Self::with_addresses(
            WMS,
            Addresses {
                metadata: METADATA_URL.to_string(),
                dgm1: Model::Dgm1.archive_url().to_string(),
                bdom: Model::Bdom.archive_url().to_string(),
            },
        )
    }
}

#[cfg(any(test, feature = "testing"))]
impl Default for LgvBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for LgvBackend {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        fetch_rasters(env, project, bbox, (&self.wms, &self.addresses))
    }
}

/// The LGV rasters of `bbox` (EPSG:25832): the orthophoto from the WMS (2026), DGM1 and bDOM
/// (2022) read out of the statewide archives. The bDOM is only a template: an unavailable one
/// costs a warning.
fn fetch_rasters(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    (wms, addresses): (&WmsService, &Addresses),
) -> Result<(), AdapterError> {
    let (fetcher, mode, skip_surface) = (env.fetcher, env.mode, env.skip_surface);
    let cache = env.cache;
    let dir = &project.dir().to_path_buf();
    project.records().tiles.clear();
    project.records().ndsm_tiles.clear();
    warn_beyond_state(env, project, PROVIDER, "LGV");
    let flight = || flight_date(fetcher, &addresses.metadata, bbox);
    fetch_wms_orthophoto(
        env,
        project,
        bbox,
        (&OrthophotoSource::Wms(wms.clone()), "LGV", &flight, None),
    )?;
    // Offline the tiles come from the cache: they were fetched when the record says.
    let record = |model: Model, old: &Option<WcsRecord>| WcsRecord {
        source: None,
        fetched: match (mode, old) {
            (FetchMode::Offline, Some(old)) => old.fetched,
            _ => env.today,
        },
        bbox: stored_bbox(bbox),
        date: Some(model.date().to_string()),
    };
    let warn_missing = |progress: &mut dyn FnMut(Note), model: Model, found: HeightModel| {
        for warning in found.warnings {
            progress(warning);
        }
        let missing = found.missing;
        if !missing.is_empty() {
            progress(note!(
                "warning-model-tiles-missing",
                model = crate::note::model(model.label()),
                count = missing.len(),
                names = names(&missing),
                state = "hamburg"
            ));
        }
    };
    (env.progress)(note!(
        "progress-model-read",
        model = crate::note::model(Model::Dgm1.label())
    ));
    let found = fetch_model_from(
        fetcher,
        cache,
        mode,
        (Model::Dgm1, addresses.of_model(Model::Dgm1)),
        bbox,
        dir,
        &dir.join(TERRAIN_RELPATH),
    )?;
    warn_missing(env.progress, Model::Dgm1, found);
    let old = project.records().terrain.clone();
    *project.records().terrain = Some(record(Model::Dgm1, &old));
    if skip_surface {
        keep_stored_surface(env, project, bbox);
        project.save()?;
        return Ok(());
    }
    (env.progress)(note!(
        "progress-model-read",
        model = crate::note::model(Model::Bdom.label())
    ));
    match fetch_model_from(
        fetcher,
        cache,
        mode,
        (Model::Bdom, addresses.of_model(Model::Bdom)),
        bbox,
        dir,
        &dir.join(SURFACE_RELPATH),
    ) {
        Ok(found) => {
            warn_missing(env.progress, Model::Bdom, found);
            let old = project.records().surface.clone();
            *project.records().surface = Some(record(Model::Bdom, &old));
        }
        Err(e) => keep_surface(env, project, bbox, Model::Bdom.label(), Arg::error(e)),
    }
    project.save()?;
    Ok(())
}

#[cfg(any(test, feature = "testing"))]
pub mod test_support {
    pub const BUILDINGS: &str = include_str!("../../../../tests/fixtures/hamburg-buildings.json");
    pub const LAND_USE: &str = include_str!("../../../../tests/fixtures/hamburg-land-use.json");
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::sources::alkis::parse_land_use;
    use crate::sources::zip_range::test_support::archive;
    use freemapper_sources::alkis_source::{normalise_building, normalise_land_use};
    use serde_json::Value;

    fn normalised(collection: &str, f: fn(Value) -> Value) -> String {
        let mut v: Value = serde_json::from_str(collection).unwrap();
        let features: Vec<Value> = v["features"]
            .as_array()
            .unwrap()
            .iter()
            .cloned()
            .map(f)
            .collect();
        v["features"] = Value::from(features);
        v.to_string()
    }

    #[test]
    fn hamburg_spellings_are_normalised() {
        let land = parse_land_use(&normalised(LAND_USE, normalise_land_use)).unwrap();
        let classes: Vec<(&str, Option<&str>)> = land
            .iter()
            .map(|l| (l.nutzart.as_str(), l.bez.as_deref()))
            .collect();
        assert_eq!(
            classes,
            [
                (
                    "Fläche besonderer funktionaler Prägung",
                    Some("Bildung und Wissenschaft")
                ),
                ("Straßenverkehr", Some("Begleitfläche Straßenverkehr")),
                ("Wohnbaufläche", None),
                ("Platz", Some("Parkplatz")),
                (
                    "Industrie- und Gewerbefläche",
                    Some("Handel und Dienstleistung")
                ),
            ]
        );
        let unknown = serde_json::json!({"type":"Feature","geometry":null,"properties":{"oid":"DEHH1","nutzart":"Kaum Bekannt"}});
        assert_eq!(
            normalise_land_use(unknown)["properties"]["nutzart"],
            "Kaum Bekannt"
        );
        for (hamburg, lgb) in [
            (
                "Sport Freizeit Und Erholungsflaeche",
                "Sport-, Freizeit- und Erholungsfläche",
            ),
            ("Fliessgewaesser", "Fließgewässer"),
            (
                "Unland Vegetationslose Flaeche",
                "Unland/Vegetationslose Fläche",
            ),
            ("Flaeche Gemischter Nutzung", "Fläche gemischter Nutzung"),
            ("Gehoelz", "Gehölz"),
        ] {
            let f = serde_json::json!({"type":"Feature","geometry":null,"properties":{"oid":"DEHH1","nutzart":hamburg}});
            assert_eq!(
                normalise_land_use(f)["properties"]["nutzart"],
                lgb,
                "{hamburg}"
            );
        }
    }

    use crate::fetch::test_support::{MapFetcher, geotiff};
    use crate::fetch::{Cache, FetchMode};
    use crate::raster::GridSpec;
    use crate::tiles::TileId;

    fn tile(e_km: u32, n_km: u32, value: f32) -> Vec<u8> {
        let grid = GridSpec {
            west: f64::from(e_km) * 1000.0 - 1e-10,
            north: f64::from(n_km + 1) * 1000.0 + 1e-9,
            pixel_size: 1.0,
            width: 1000,
            height: 1000,
        };
        let mut values = vec![value; 1000 * 1000];
        // The state edge: NoData in the first row, both ways LGV writes it.
        values[0] = -9999.0;
        values[1] = -3.402_823_5e38;
        geotiff(&grid, &values)
    }

    #[test]
    fn tiles_mosaic_into_the_area() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let zip = archive(&[
            (
                "d/s32_565/dgm1_32_565_5937_1_hh_2022.tif",
                tile(565, 5937, 6.0),
                true,
            ),
            (
                "d/s32_566/dgm1_32_566_5937_1_hh_2022.tif",
                tile(566, 5937, 8.0),
                true,
            ),
        ]);
        let fetcher = MapFetcher::default();
        fetcher.insert(Model::Dgm1.archive_url(), zip);
        // Across the tile edge E 566 000.
        let bbox = BoundingBox {
            min_e: 565_900.0,
            min_n: 5_937_500.0,
            max_e: 566_100.0,
            max_n: 5_937_600.0,
        };
        let out = dir.path().join("dgm1.tif");
        fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &bbox,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        let raster = crate::derive::terrain::read_float_raster(&out).unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (200, 100));
        assert_eq!(raster.get(10, 50), 6.0);
        assert_eq!(raster.get(190, 50), 8.0);
        // Offline the cached members are used.
        let offline = MapFetcher::default();
        fetch_model(
            &offline,
            &cache,
            FetchMode::Offline,
            Model::Dgm1,
            &bbox,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(offline.calls.get(), 0);
    }

    #[test]
    fn member_names_never_name_cache_files() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let zip = archive(&[(
            "..\\..\\escape\\dgm1_32_565_5937_1_hh_2022.tif",
            tile(565, 5937, 6.0),
            true,
        )]);
        let fetcher = MapFetcher::default();
        fetcher.insert(Model::Dgm1.archive_url(), zip);
        let bbox = BoundingBox {
            min_e: 565_000.0,
            min_n: 5_937_000.0,
            max_e: 565_010.0,
            max_n: 5_937_010.0,
        };
        fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &bbox,
            dir.path(),
            &dir.path().join("o.tif"),
        )
        .unwrap();
        assert!(
            release_dir(&cache, Model::Dgm1)
                .join("dgm1_32_565_5937_.tif")
                .exists()
        );
        assert!(!dir.path().join("escape").exists());
    }

    #[test]
    fn nodata_values_become_nan() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let zip = archive(&[(
            "s32_565/dgm1_32_565_5937_1_hh_2022.tif",
            tile(565, 5937, 6.0),
            true,
        )]);
        let fetcher = MapFetcher::default();
        fetcher.insert(Model::Dgm1.archive_url(), zip);
        // The tile's north-west corner.
        let bbox = BoundingBox {
            min_e: 565_000.0,
            min_n: 5_937_990.0,
            max_e: 565_010.0,
            max_n: 5_938_000.0,
        };
        let out = dir.path().join("dgm1.tif");
        let found = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &bbox,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        let raster = crate::derive::terrain::read_float_raster(&out).unwrap();
        assert!(raster.get(0, 0).is_nan() && raster.get(1, 0).is_nan());
        assert_eq!(raster.get(2, 0), 6.0);
        // The two cells without a height inside the delivered tile are told with their tile.
        let warnings: Vec<String> = found.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].starts_with("warning:")
                && warnings[0].contains("terrain model (LGV DGM1 2022)")
                && warnings[0].contains("32_565_5937")
                && warnings[0].contains("2 cells"),
            "{warnings:?}"
        );
    }

    fn release_dir(cache: &Cache, model: Model) -> std::path::PathBuf {
        cache
            .provider_dir("lgv")
            .join(model.cache_name())
            .join(model.release())
    }

    /// The tile 565/5937 (Gymnasium Eppendorf) and, with `both`, its eastern neighbour.
    fn eppendorf(both: bool) -> BoundingBox {
        BoundingBox {
            min_e: 565_900.0,
            min_n: 5_937_500.0,
            max_e: if both { 566_100.0 } else { 565_990.0 },
            max_n: 5_937_600.0,
        }
    }

    fn fetch_dgm(
        fetcher: &dyn Fetcher,
        cache: &Cache,
        mode: FetchMode,
        bbox: &BoundingBox,
        out: &Path,
    ) -> Result<HeightModel, FetchError> {
        fetch_model(
            fetcher,
            cache,
            mode,
            Model::Dgm1,
            bbox,
            out.parent().unwrap(),
            out,
        )
    }

    #[test]
    fn failed_directory_read_keeps_the_cached_one() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let out = dir.path().join("dgm1.tif");
        let fetcher = MapFetcher::default();
        fetcher.insert(
            Model::Dgm1.archive_url(),
            archive(&[(
                "s32_565/dgm1_32_565_5937_1_hh_2022.tif",
                tile(565, 5937, 6.0),
                true,
            )]),
        );
        fetch_dgm(&fetcher, &cache, FetchMode::Online, &eppendorf(false), &out).unwrap();
        // A broken directory: 100 bytes of junk, then an end record pointing at them.
        let mut broken = vec![b'x'; 100];
        broken.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 1, 0, 1, 0]);
        broken.extend_from_slice(&100u32.to_le_bytes());
        broken.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let bad = MapFetcher::default();
        bad.insert(Model::Dgm1.archive_url(), broken);
        assert!(fetch_dgm(&bad, &cache, FetchMode::Online, &eppendorf(false), &out).is_err());
        fetch_dgm(
            &MapFetcher::default(),
            &cache,
            FetchMode::Offline,
            &eppendorf(false),
            &out,
        )
        .unwrap();
    }

    #[test]
    fn renamed_tiles_are_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        fetcher.insert(
            Model::Dgm1.archive_url(),
            archive(&[("dgm1_hh_32_565_5937.tif", tile(565, 5937, 6.0), true)]),
        );
        let err = fetch_dgm(
            &fetcher,
            &cache,
            FetchMode::Online,
            &eppendorf(false),
            &dir.path().join("o.tif"),
        )
        .unwrap_err();
        assert!(err.to_string().contains("no tile"), "{err}");
    }

    #[test]
    fn missing_tiles_inside_hamburg_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        fetcher.insert(
            Model::Dgm1.archive_url(),
            archive(&[(
                "s32_565/dgm1_32_565_5937_1_hh_2022.tif",
                tile(565, 5937, 6.0),
                true,
            )]),
        );
        let found = fetch_dgm(
            &fetcher,
            &cache,
            FetchMode::Online,
            &eppendorf(true),
            &dir.path().join("o.tif"),
        )
        .unwrap();
        assert!(found.warnings.is_empty(), "{found:?}");
        assert_eq!(
            found.missing,
            [TileId {
                east_km: 566,
                north_km: 5937
            }]
        );
    }

    #[test]
    fn archive_reads_are_retried() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        fetcher.insert(
            Model::Dgm1.archive_url(),
            archive(&[(
                "s32_565/dgm1_32_565_5937_1_hh_2022.tif",
                tile(565, 5937, 6.0),
                true,
            )]),
        );
        fetcher
            .flaky
            .borrow_mut()
            .insert(Model::Dgm1.archive_url().to_string(), 2);
        fetch_dgm(
            &fetcher,
            &cache,
            FetchMode::Online,
            &eppendorf(false),
            &dir.path().join("o.tif"),
        )
        .unwrap();
    }

    #[test]
    fn tile_names_are_in_zone_32() {
        let tiles = [
            TileId {
                east_km: 566,
                north_km: 5937,
            },
            TileId {
                east_km: 567,
                north_km: 5937,
            },
        ];
        assert_eq!(tile_names(&tiles), "tiles 32_566_5937, 32_567_5937");
        assert_eq!(tile_names(&tiles[..1]), "tile 32_566_5937");
    }

    #[test]
    fn cache_is_kept_per_release() {
        assert_eq!(Model::Dgm1.release(), "dgm1_hh_2022-04-30_258334_snap_1");
        assert_eq!(Model::Bdom.release(), "dom1_hh_2022-11-21");
    }

    #[test]
    fn damaged_cached_tile_is_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let out = dir.path().join("dgm1.tif");
        let fetcher = MapFetcher::default();
        fetcher.insert(
            Model::Dgm1.archive_url(),
            archive(&[(
                "s32_565/dgm1_32_565_5937_1_hh_2022.tif",
                tile(565, 5937, 6.0),
                true,
            )]),
        );
        fetch_dgm(&fetcher, &cache, FetchMode::Online, &eppendorf(false), &out).unwrap();
        let cached = release_dir(&cache, Model::Dgm1).join("dgm1_32_565_5937_.tif");
        std::fs::write(&cached, b"damaged").unwrap();
        let err = fetch_dgm(
            &MapFetcher::default(),
            &cache,
            FetchMode::Offline,
            &eppendorf(false),
            &out,
        )
        .unwrap_err();
        assert!(err.to_string().contains("online"), "{err}");
        fetch_dgm(&fetcher, &cache, FetchMode::Online, &eppendorf(false), &out).unwrap();
        let raster = crate::derive::terrain::read_float_raster(&out).unwrap();
        assert_eq!(raster.get(10, 50), 6.0);
    }

    #[test]
    fn feature_without_object_properties_is_kept() {
        let feature = serde_json::json!({"type": "Feature", "properties": "broken"});
        assert_eq!(normalise_land_use(feature.clone()), feature);
        let feature = serde_json::json!({"type": "Feature"});
        assert_eq!(normalise_building(feature.clone()), feature);
    }

    #[test]
    fn wms_asks_for_the_2026_vintage() {
        let grid = GridSpec::covering(
            &BoundingBox {
                min_e: 564_950.0,
                min_n: 5_937_650.0,
                max_e: 565_350.0,
                max_n: 5_937_950.0,
            },
            0.2,
        );
        let (_, url) = &crate::sources::wms::pieces(&WMS, &grid)[0];
        assert!(
            url.starts_with("https://geodienste.hamburg.de/wms_dop_zeitreihe_unbelaubt?"),
            "{url}"
        );
        assert!(url.contains("LAYERS=dop_zeitreihe_unbelaubt&"), "{url}");
        assert!(
            url.contains("&CRS=EPSG:25832&") && url.ends_with("&TIME=2026"),
            "{url}"
        );
    }

    #[test]
    fn flight_date_from_the_metadata_csv() {
        let csv = "\u{feff}Kachelinformation der DOP20 für die Datenabgabe;;\nLand;Hamburg ;;\nEigentuemer;LGV;;\nAktualitaet_Kachelinformation;10.08.2026;;\nVersion_Standard;4.1;;\nKachelname;Aktualitaet;Erfassungsmethode\ndop20rgbi_32_564_5937_1_hh_2026.tif;18.03.2026;0\ndop20rgbi_32_565_5937_1_hh_2026.tif;19.03.2026;0\n";
        let zip = archive(&[(
            "DOP_unbelaubt_AdV-Metadaten_Hamburg/AdV-Metadaten_DOP_2026_unbelaubt_hh.csv",
            csv.as_bytes().to_vec(),
            true,
        )]);
        let fetcher = MapFetcher::default();
        fetcher.insert(METADATA_URL, zip);
        let school = BoundingBox {
            min_e: 564_950.0,
            min_n: 5_937_650.0,
            max_e: 565_350.0,
            max_n: 5_937_950.0,
        };
        assert_eq!(
            flight_date(&fetcher, METADATA_URL, &school).as_deref(),
            Some("19.03.2026")
        );
        let elsewhere = BoundingBox {
            min_e: 500_000.0,
            min_n: 5_900_000.0,
            max_e: 500_100.0,
            max_n: 5_900_100.0,
        };
        assert_eq!(flight_date(&fetcher, METADATA_URL, &elsewhere), None);
    }

    /// The backend asks the addresses its config names: the archive and its cache folder, the
    /// metadata, and the WMS with the vintage the code pins.
    #[test]
    fn the_backend_asks_the_addresses_it_is_given() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let zip = archive(&[(
            "d/s32_565/dgm1_32_565_5937_1_hh_2022.tif",
            tile(565, 5937, 6.0),
            true,
        )]);
        let custom = "https://archive.example.org/files/dgm1_new_2030.zip";
        let fetcher = MapFetcher::default();
        fetcher.insert(custom, zip);
        let bbox = BoundingBox {
            min_e: 565_100.0,
            min_n: 5_937_500.0,
            max_e: 565_200.0,
            max_n: 5_937_600.0,
        };
        let out = dir.path().join("dgm1.tif");
        fetch_model_from(
            &fetcher,
            &cache,
            FetchMode::Online,
            (Model::Dgm1, custom),
            &bbox,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert!(
            cache
                .provider_dir("lgv")
                .join("dgm1")
                .join("dgm1_new_2030")
                .join("dgm1_32_565_5937_.tif")
                .exists()
        );
        assert!(fetcher.log.borrow().iter().all(|url| url == custom));

        let metadata = "https://meta.example.org/dop.zip";
        let csv = "Kachelname;Aktualitaet\ndop20rgbi_32_565_5937_1_hh_2026.tif;18.03.2026;0\n";
        let meta = MapFetcher::default();
        meta.insert(
            metadata,
            archive(&[(
                "AdV-Metadaten_DOP_2026_unbelaubt_hh.csv",
                csv.as_bytes().to_vec(),
                true,
            )]),
        );
        let school = BoundingBox {
            min_e: 564_950.0,
            min_n: 5_937_650.0,
            max_e: 565_050.0,
            max_n: 5_937_750.0,
        };
        assert_eq!(
            flight_date(&meta, metadata, &school).as_deref(),
            Some("18.03.2026")
        );
        assert_eq!(meta.log.borrow().as_slice(), [metadata]);
    }

    #[test]
    fn the_config_must_name_all_three_addresses_and_the_vintage_stays_in_the_code() {
        let config = |names: &[&str]| RasterConfig {
            endpoints: names
                .iter()
                .map(|n| (n.to_string(), format!("https://{n}.example.org/f.zip")))
                .collect(),
            ..RasterConfig::default()
        };
        for missing in ["metadata", "dgm1", "bdom"] {
            let names: Vec<&str> = ["metadata", "dgm1", "bdom"]
                .into_iter()
                .filter(|n| *n != missing)
                .collect();
            let err = Addresses::of(&config(&names)).unwrap_err();
            assert!(err.contains(missing), "{err}");
        }
        let all = Addresses::of(&config(&["metadata", "dgm1", "bdom"])).unwrap();
        assert_eq!(all.metadata, "https://metadata.example.org/f.zip");
        assert_eq!(all.of_model(Model::Dgm1), "https://dgm1.example.org/f.zip");
        assert_eq!(all.of_model(Model::Bdom), "https://bdom.example.org/f.zip");
        let backend = LgvBackend::with_addresses(
            WmsService {
                url: Cow::Borrowed("https://wms.example.org/dop"),
                layer: Cow::Borrowed("l"),
                crs: Crs::Utm32,
                extra: Cow::Borrowed(""),
                max_px: 1000,
            },
            all,
        );
        assert_eq!(backend.wms.extra, "&TIME=2026");
        assert_eq!(backend.wms.url, "https://wms.example.org/dop");
        assert_eq!(release_of("https://h.example.org/a/b/file_1.zip"), "file_1");
        assert_eq!(release_of("https://h.example.org/noext"), "noext");
    }
}
