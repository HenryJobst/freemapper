// SPDX-License-Identifier: AGPL-3.0-or-later

//! LAiV Mecklenburg-Vorpommern open data (CC BY 4.0, "©GeoBasis-DE/MV"), all in EPSG:25833:
//! DGM1 and DOM1 from the MapServer WCS, masked to the 2 km tiles that the Downloadportal's
//! `overview.php` lists.
//!
//! The height models mark nothing as NoData: the sea, the Bodden and the Warnow are 0.0 m, and
//! the WCS fills areas without a tile (Brandenburg beyond the MV tiles, open sea) with 0.0 too.
//! So the tile set decides: cells outside it become NaN, zeros inside it stay.

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterConfig, RasterKind};
use freemapper_adapter_api::records::AdapterId;
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_wms_orthophoto, warn_beyond_state,
};
use freemapper_sources::wms::OrthophotoSource;

use crate::note::{Arg, Note, note};
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;

use chrono::NaiveDate;
use serde_json::Value;

use crate::crs::{BoundingBox, Crs};
use crate::fetch::{
    CacheDir, FetchError, FetchMode, Fetcher, get_with_attempts, one_line, write_cache_file,
};
use crate::raster::{GridSpec, Raster};
use crate::sources::float_tiff::{require_stored, write_float_raster};
use crate::sources::height_model::HeightModel;
use crate::sources::region::{MECKLENBURG_VORPOMMERN, contains_point};
use crate::sources::wcs::{WcsOrthophoto, WcsService};
use crate::tiles::{TileId, tiles_covering_grid};

/// The Downloadportal's AJAX tile index, as the manifest of Mecklenburg-Vorpommern declares it
/// (`overview` of its `endpoints`); the tests are held to these values.
#[cfg(any(test, feature = "testing"))]
pub const OVERVIEW: &str = "https://laiv.geodaten-mv.de/afgvk/_apps/dladownload/_ajax/overview.php";

/// The extent of `mv_dgm` and `mv_dom1` (DescribeCoverage: 265,000 x 189,000 cells of 1 m).
pub const ENVELOPE: BoundingBox = BoundingBox {
    min_e: 200_000.0,
    min_n: 5_886_000.0,
    max_e: 465_000.0,
    max_n: 6_075_000.0,
};

/// Edge of a portal tile in km.
const TILE_KM: u32 = 2;
/// Tries of an `overview.php` request: the portal answers a few requests with an empty body.
const OVERVIEW_ATTEMPTS: u32 = 5;
/// Largest side of one GetCoverage (the WCS answered 8000 px; 4000 px take about a minute).
const WCS_MAX_M: f64 = 4000.0;

/// The orthophoto (DOP20 RGB, a 256-colour dithered palette) from the WCS: the WMS stamps a
/// watermark into every image, the WCS gives JPEG pieces on the exact 0.2 m grid. This one
/// has the address of the manifest of Mecklenburg-Vorpommern (`dop-wcs`).
#[cfg(any(test, feature = "testing"))]
pub const DOP: WcsOrthophoto = WcsOrthophoto {
    url: Cow::Borrowed("https://www.geodaten-mv.de/dienste/inspire_oi_dop_wcs"),
    coverage: Cow::Borrowed("mv_dop20"),
    crs: Crs::Utm33,
    max_px: 4000,
};

/// The coverage of the orthophoto on its WCS.
const DOP_COVERAGE: &str = "mv_dop20";
/// The largest side of one orthophoto request in pixels.
const DOP_MAX_PX: u32 = 4000;

/// The addresses of the services of the LAiV M-V: the tile index of the Downloadportal and the
/// WCS of the orthophoto and of the two height models. The coverages, the extent and the piece
/// sizes are code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addresses {
    /// `overview.php` of the Downloadportal.
    pub overview: String,
    /// The WCS of the orthophoto.
    pub dop_wcs: String,
    /// The WCS of DGM1.
    pub dgm_wcs: String,
    /// The WCS of DOM1.
    pub dom_wcs: String,
}

impl Addresses {
    /// The addresses `config` states.
    pub fn of(config: &RasterConfig) -> Result<Self, String> {
        Ok(Self {
            overview: config.require("laiv-mv", "overview")?,
            dop_wcs: config.require("laiv-mv", "dop-wcs")?,
            dgm_wcs: config.require("laiv-mv", "dgm-wcs")?,
            dom_wcs: config.require("laiv-mv", "dom-wcs")?,
        })
    }

    /// The addresses the manifest of Mecklenburg-Vorpommern declares.
    #[cfg(any(test, feature = "testing"))]
    pub fn builtin() -> Self {
        Self {
            overview: OVERVIEW.to_string(),
            dop_wcs: DOP.url.to_string(),
            dgm_wcs: "https://www.geodaten-mv.de/dienste/dgm_wcs".to_string(),
            dom_wcs: "https://www.geodaten-mv.de/dienste/dom_wcs".to_string(),
        }
    }

    /// The orthophoto WCS.
    fn dop(&self) -> WcsOrthophoto {
        WcsOrthophoto {
            url: Cow::Owned(self.dop_wcs.clone()),
            coverage: Cow::Borrowed(DOP_COVERAGE),
            crs: Crs::Utm33,
            max_px: DOP_MAX_PX,
        }
    }

    /// The WCS of `model`: a plain LZW TIFF, cut to [`ENVELOPE`].
    fn wcs(&self, model: Model) -> WcsService {
        let (url, coverage) = match model {
            Model::Dgm1 => (&self.dgm_wcs, "mv_dgm"),
            Model::Dom1 => (&self.dom_wcs, "mv_dom1"),
        };
        WcsService {
            url: Cow::Owned(url.clone()),
            coverage: Cow::Borrowed(coverage),
            extra: Cow::Borrowed("&GEOTIFF:COMPRESSION=LZW"),
            multipart: false,
            envelope: ENVELOPE,
            max_m: WCS_MAX_M,
            nodata: None,
        }
    }

    /// The tile lookup of `model` over `bbox` (EPSG:25833), rounded outward to whole metres. The
    /// type comes first, so a test server can answer each product by URL prefix.
    pub(crate) fn overview_url(&self, bbox: &BoundingBox, model: Model) -> String {
        format!(
            "{}{}&crs=EPSG:25833",
            self.overview_prefix(model),
            bbox_key(bbox).replace('_', ",")
        )
    }

    /// The start of every `overview_url` of `model`, up to the bbox.
    pub fn overview_prefix(&self, model: Model) -> String {
        format!("{}?type[]={}&bbox=", self.overview, model.overview_type())
    }
}

/// A height model served by the WCS at 1 m.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// DGM1, the terrain.
    Dgm1,
    /// DOM1, the (image-matched) surface.
    Dom1,
}

impl Model {
    /// The WCS of `self` at the address of the manifest of Mecklenburg-Vorpommern.
    #[cfg(any(test, feature = "testing"))]
    pub fn wcs(self) -> WcsService {
        Addresses::builtin().wcs(self)
    }

    /// The `type[]` of `overview.php` (`dom1` is an "Interner Fehler" there).
    pub fn overview_type(self) -> &'static str {
        match self {
            Self::Dgm1 => "dgm1",
            Self::Dom1 => "dom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dgm1 => "terrain model (LAiV M-V DGM1)",
            Self::Dom1 => "surface model (LAiV M-V DOM1)",
        }
    }
}

/// A tile as the portal lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedTile {
    /// The 2 km tile (south-west corner in km).
    pub tile: TileId,
    /// `aktualitaet`, `YYYY-MM-DD` (DGM1/DOM1: the first of the month).
    pub date: Option<String>,
}

/// [`Addresses::overview_url`] at the address of the manifest.
#[cfg(test)]
pub(crate) fn overview_url(bbox: &BoundingBox, model: Model) -> String {
    Addresses::builtin().overview_url(bbox, model)
}

/// [`Addresses::overview_prefix`] at the address of the manifest.
#[cfg(any(test, feature = "testing"))]
pub fn overview_prefix(model: Model) -> String {
    Addresses::builtin().overview_prefix(model)
}

/// `min_e_min_n_max_e_max_n`, rounded outward to whole metres.
fn bbox_key(bbox: &BoundingBox) -> String {
    format!(
        "{}_{}_{}_{}",
        bbox.min_e.floor(),
        bbox.min_n.floor(),
        bbox.max_e.ceil(),
        bbox.max_n.ceil()
    )
}

/// Why an `overview.php` answer was not read.
struct OverviewError {
    /// An empty or non-JSON body (the portal sends a few): asking again helps.
    retry: bool,
    error: FetchError,
}

/// An `overview.php` answer from `url`: the listed tiles of `model`, sorted.
fn parse_overview(url: &str, bytes: &[u8], model: Model) -> Result<Vec<ListedTile>, OverviewError> {
    let fail = |retry: bool, message: String| OverviewError {
        retry,
        error: FetchError::Http {
            url: url.to_string(),
            message,
        },
    };
    let json: Value = serde_json::from_slice(bytes).map_err(|_| {
        let text = String::from_utf8_lossy(bytes);
        let what = if text.trim().is_empty() {
            "an empty answer".to_string()
        } else {
            format!("not a tile overview: {}", excerpt(&text))
        };
        fail(true, what)
    })?;
    if json["success"] != true {
        return Err(fail(
            false,
            match json["reason"].as_str() {
                Some("tooManyObjects") => format!(
                    "the Downloadportal lists at most {} tiles per request; reduce the map area",
                    json["max"].as_u64().unwrap_or(500)
                ),
                _ => format!("not a tile overview: {}", excerpt(&json.to_string())),
            },
        ));
    }
    let features = json["result"]["features"]
        .as_array()
        .ok_or_else(|| fail(false, "not a tile overview: no features".to_string()))?;
    let matching: Vec<&Value> = features
        .iter()
        .map(|feature| &feature["properties"])
        .filter(|properties| properties["type"].as_str() == Some(model.overview_type()))
        .collect();
    // Features, but none of the requested type: the portal changed, not an empty area.
    if matching.is_empty() && !features.is_empty() {
        return Err(fail(
            false,
            format!(
                "the overview lists {} tiles but none of type `{}`; the Downloadportal has changed",
                features.len(),
                model.overview_type()
            ),
        ));
    }
    let mut tiles = matching
        .into_iter()
        .map(|properties| {
            let key = properties["kachel_nr"].as_str().unwrap_or_default();
            let tile = parse_tile_key(key)
                .ok_or_else(|| fail(false, format!("unknown tile key `{}`", excerpt(key))))?;
            let date = properties["aktualitaet"]
                .as_str()
                .filter(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok())
                .map(str::to_string);
            Ok(ListedTile { tile, date })
        })
        .collect::<Result<Vec<_>, _>>()?;
    tiles.sort_by_key(|t| t.tile);
    tiles.dedup_by_key(|t| t.tile);
    Ok(tiles)
}

/// `33_312_5996` (zone 33, the south-west corner of a 2 km tile in km).
fn parse_tile_key(key: &str) -> Option<TileId> {
    let (east, north) = key.strip_prefix("33_")?.split_once('_')?;
    let digits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(east, 3) || !digits(north, 4) {
        return None;
    }
    let tile = TileId {
        east_km: east.parse().ok()?,
        north_km: north.parse().ok()?,
    };
    (tile.east_km.is_multiple_of(TILE_KM) && tile.north_km.is_multiple_of(TILE_KM)).then_some(tile)
}

/// The start of an answer as one clean line (see [`one_line`]).
fn excerpt(text: &str) -> String {
    one_line(text, 200)
}

/// The overview of `model` over `bbox`, kept in `dir` for offline runs (and for an online run
/// whose overview stays unreadable, with a warning). Empty and non-JSON answers are asked again
/// up to [`OVERVIEW_ATTEMPTS`] times; a refusal by the portal (`success: false`) is not.
fn tile_list(
    fetcher: &dyn Fetcher,
    addresses: &Addresses,
    (dir, mode): (&Path, FetchMode),
    (bbox, model): (&BoundingBox, Model),
    warnings: &mut Vec<Note>,
) -> Result<Vec<ListedTile>, FetchError> {
    let url = addresses.overview_url(bbox, model);
    let path =
        dir.join("overview")
            .join(format!("{}_{}.json", model.overview_type(), bbox_key(bbox)));
    let cached = || {
        std::fs::read(&path)
            .ok()
            .and_then(|bytes| parse_overview(&url, &bytes, model).ok())
    };
    if mode == FetchMode::Offline {
        return cached().ok_or_else(|| FetchError::Http {
            url: url.clone(),
            message: format!(
                "offline and not cached: the tile list of the {} for this area; run \
                 `freemapper fetch` online",
                model.label()
            ),
        });
    }
    // The outer error is retried, the inner one is final.
    let answer = get_with_attempts(
        fetcher,
        &url,
        OVERVIEW_ATTEMPTS,
        |bytes| match parse_overview(&url, bytes, model) {
            Ok(tiles) => Ok(Ok((tiles, bytes.to_vec()))),
            Err(OverviewError { retry: true, error }) => Err(error),
            Err(OverviewError { error, .. }) => Ok(Err(error)),
        },
    )
    .and_then(|answer| answer);
    match answer {
        Ok((tiles, bytes)) => {
            write_cache_file(&path, &bytes)?;
            Ok(tiles)
        }
        Err(e) => {
            let Some(tiles) = cached() else {
                return Err(e);
            };
            warnings.push(note!(
                in crate::messages::NOTES, "warning-portal-list-unreadable-kept",
                model = crate::note::model(model.label()),
                error = Arg::error(e)
            ));
            Ok(tiles)
        }
    }
}

/// The flight date (`DD.MM.YYYY`) of the orthophoto at the centre of `bbox` (EPSG:25833), from
/// the portal's `dop20` overview; `None` when the portal does not tell it. The overview is asked
/// again when it comes back empty (a failed one costs a re-download of the orthophoto).
#[cfg(any(test, feature = "testing"))]
pub fn flight_date(fetcher: &dyn Fetcher, bbox: &BoundingBox) -> Option<String> {
    flight_date_at(fetcher, OVERVIEW, bbox)
}

/// `flight_date` with the tile index at `overview`.
pub fn flight_date_at(fetcher: &dyn Fetcher, overview: &str, bbox: &BoundingBox) -> Option<String> {
    let (e, n) = (
        (bbox.min_e + bbox.max_e) / 2.0,
        (bbox.min_n + bbox.max_n) / 2.0,
    );
    let centre = tile_at(e, n);
    let url = format!(
        "{overview}?type[]=dop20&bbox={},{},{},{}&crs=EPSG:25833",
        (e - 10.0).floor(),
        (n - 10.0).floor(),
        (e + 10.0).ceil(),
        (n + 10.0).ceil()
    );
    get_with_attempts(fetcher, &url, OVERVIEW_ATTEMPTS, |bytes| {
        let json: Value = serde_json::from_slice(bytes).map_err(|e| FetchError::Http {
            url: url.clone(),
            message: format!("not a tile overview: {e}"),
        })?;
        Ok(overview_flight_date(&json, centre))
    })
    .ok()
    .flatten()
}

/// `aktualitaet` of `centre` in a `dop20` overview, as `DD.MM.YYYY`.
fn overview_flight_date(json: &Value, centre: TileId) -> Option<String> {
    json["result"]["features"]
        .as_array()?
        .iter()
        .map(|feature| &feature["properties"])
        .filter(|p| p["type"].as_str() == Some("dop20"))
        .find(|p| p["kachel_nr"].as_str().and_then(parse_tile_key) == Some(centre))
        .and_then(|p| p["aktualitaet"].as_str())
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        .map(|d| d.format("%d.%m.%Y").to_string())
}

/// The 2 km tile holding the point.
fn tile_at(e: f64, n: f64) -> TileId {
    let km = |v: f64| ((v / 1000.0).floor() as u32) / TILE_KM * TILE_KM;
    TileId {
        east_km: km(e),
        north_km: km(n),
    }
}

/// DGM1 or DOM1 over `bbox` (EPSG:25833) from the WCS, masked to the MV tile set and written as
/// a Float32 GeoTIFF `out` with its world file.
///
/// The tile set and the dates come from `overview.php` (kept per area for offline runs, and as
/// the fallback when the portal does not answer), the heights from one GetCoverage per piece of
/// at most 4000 m. Cells whose 2 km tile is not in the set are NaN; zeros inside it (sea,
/// Bodden) stay. Tiles whose centre lies in Mecklenburg-Vorpommern but that the portal does not
/// list are returned as missing; the date is the centre tile's. No listed tile at all is an
/// error.
///
/// Offline, the model stored at `out` is kept when it covers the area (the caller checks its
/// record too, as for Saxony-Anhalt); the kept tile list gives the missing tiles and the date.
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
    fetch_model_at(
        &Addresses::builtin(),
        (fetcher, cache, mode),
        (model, bbox),
        (root, out),
    )
}

/// `fetch_model` with the services at `addresses`.
pub fn fetch_model_at(
    addresses: &Addresses,
    (fetcher, cache, mode): (&dyn Fetcher, &CacheDir, FetchMode),
    (model, bbox): (Model, &BoundingBox),
    (root, out): (&Path, &Path),
) -> Result<HeightModel, FetchError> {
    let dir = cache.provider_dir("laiv_mv");
    let mut warnings = Vec::new();
    let grid = GridSpec::covering(bbox, 1.0);
    let area = grid.bounds();
    if mode == FetchMode::Offline {
        require_stored(out, &area, model.label())?;
        let set = match tile_list(
            fetcher,
            addresses,
            (&dir, mode),
            (bbox, model),
            &mut warnings,
        ) {
            Ok(listed) => tile_set(listed, &area),
            Err(e) => {
                warnings.push(note!(
                    in crate::messages::NOTES, "warning-mv-list-failed-date-kept",
                    error = Arg::error(e)
                ));
                return Ok(HeightModel {
                    warnings,
                    ..HeightModel::default()
                });
            }
        };
        return Ok(summary(&set, &area, bbox, model, warnings));
    }
    let listed = tile_list(
        fetcher,
        addresses,
        (&dir, mode),
        (bbox, model),
        &mut warnings,
    )?;
    let set = tile_set(listed, &area);
    // The WCS is asked for the listed tiles' part of the area only.
    let Some(within) = set
        .keys()
        .map(|tile| tile.bounds_km(TILE_KM))
        .reduce(|a, b| BoundingBox {
            min_e: a.min_e.min(b.min_e),
            min_n: a.min_n.min(b.min_n),
            max_e: a.max_e.max(b.max_e),
            max_n: a.max_n.max(b.max_n),
        })
    else {
        return Err(FetchError::Http {
            url: addresses.overview_url(bbox, model),
            message: format!(
                "no tile of the {} covers the map area; the Downloadportal may have changed",
                model.label()
            ),
        });
    };
    let mut raster = Raster::filled(grid, f32::NAN);
    addresses.wcs(model).fill(fetcher, &mut raster, &within)?;
    let column_tiles: Vec<u32> = (0..grid.width)
        .map(|x| tile_at(grid.west + f64::from(x) + 0.5, area.min_n).east_km)
        .collect();
    let mut empty = 0usize;
    for y in 0..grid.height {
        let north_km = tile_at(area.min_e, grid.north - f64::from(y) - 0.5).north_km;
        let row = &mut raster.data[y as usize * grid.width as usize..][..grid.width as usize];
        for (z, &east_km) in row.iter_mut().zip(&column_tiles) {
            if !set.contains_key(&TileId { east_km, north_km }) {
                *z = f32::NAN;
            } else if z.is_nan() {
                empty += 1;
            }
        }
    }
    if empty > 0 {
        warnings.push(note!(
            in crate::messages::NOTES, "warning-mv-cells-empty",
            model = crate::note::model(model.label()),
            count = empty
        ));
    }
    write_float_raster(&raster, root, out, &addresses.wcs(model).url)?;
    Ok(summary(&set, &area, bbox, model, warnings))
}

/// The listed tiles touching `area`, with their dates.
fn tile_set(listed: Vec<ListedTile>, area: &BoundingBox) -> HashMap<TileId, Option<String>> {
    listed
        .into_iter()
        .filter(|t| t.tile.bounds_km(TILE_KM).intersection(area).is_some())
        .map(|t| (t.tile, t.date))
        .collect()
}

/// The missing tiles and the centre tile's date of a fetch with the tile `set`.
fn summary(
    set: &HashMap<TileId, Option<String>>,
    area: &BoundingBox,
    bbox: &BoundingBox,
    model: Model,
    mut warnings: Vec<Note>,
) -> HeightModel {
    let missing = tiles_covering_grid(area, TILE_KM)
        .into_iter()
        .filter(|tile| !set.contains_key(tile))
        .filter(|tile| {
            let b = tile.bounds_km(TILE_KM);
            // The exact boundary: a tile centred just beyond it need not exist.
            let (e, n) = ((b.min_e + b.max_e) / 2.0, (b.min_n + b.max_n) / 2.0);
            contains_point(MECKLENBURG_VORPOMMERN, e, n)
        })
        .collect();
    let centre = tile_at(
        (bbox.min_e + bbox.max_e) / 2.0,
        (bbox.min_n + bbox.max_n) / 2.0,
    );
    // Listed without a date, or not listed (a border map centred beyond the MV tiles).
    let date = set.get(&centre).cloned().flatten();
    if date.is_none() {
        warnings.push(note!(
            in crate::messages::NOTES, "warning-mv-centre-no-date",
            model = crate::note::model(model.label()),
            tile = format!("33_{:03}_{:04}", centre.east_km, centre.north_km)
        ));
    }
    HeightModel {
        missing,
        date,
        warnings,
        ..HeightModel::default()
    }
}

/// The provider id of the adapters.
const PROVIDER: &str = "laivmv";

/// The rasters of LAiV M-V (Mecklenburg-Vorpommern): requested for the area and stored in the project folder.
pub struct LaivMvBackend {
    info: ProviderInfo,
    /// The services, as the manifest says them.
    addresses: Addresses,
}

impl LaivMvBackend {
    /// The backend that asks the services at `addresses`.
    pub fn with_addresses(addresses: Addresses) -> Self {
        Self {
            addresses,
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some("laiv_mv".to_string()),
                terrain_source: "laiv-mv-dgm1".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl LaivMvBackend {
    /// The backend with the addresses the manifest of the state declares.
    pub fn new() -> Self {
        Self::with_addresses(Addresses::builtin())
    }
}

#[cfg(any(test, feature = "testing"))]
impl Default for LaivMvBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for LaivMvBackend {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        fetch_rasters(env, project, bbox, &self.addresses)
    }
}

/// The LAiV M-V rasters of `bbox` (EPSG:25833): the orthophoto from the DOP WCS, DGM1 and DOM1
/// from the height WCS, masked to the MV tile set. The DOM1 is only a template: an unavailable
/// one costs a warning.
fn fetch_rasters(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    addresses: &Addresses,
) -> Result<(), AdapterError> {
    let (fetcher, mode) = (env.fetcher, env.mode);
    let cache = env.cache;
    let dir = &project.dir().to_path_buf();
    project.records().tiles.clear();
    project.records().ndsm_tiles.clear();
    warn_beyond_state(env, project, PROVIDER, "LAiV M-V");
    let flight = || flight_date_at(fetcher, &addresses.overview, bbox);
    fetch_wms_orthophoto(
        env,
        project,
        bbox,
        (
            &OrthophotoSource::Wcs(addresses.dop()),
            "LAiV M-V",
            &flight,
            None,
        ),
    )?;
    fetch_area_heights(
        env,
        project,
        bbox,
        Within::State("Mecklenburg-Vorpommern"),
        (Model::Dgm1.label(), Model::Dom1.label()),
        &mut |surface, out, _| {
            let model = if surface { Model::Dom1 } else { Model::Dgm1 };
            fetch_model_at(addresses, (fetcher, cache, mode), (model, bbox), (dir, out))
        },
        &mut |_, found, _, progress| {
            for warning in &found.warnings {
                progress(warning.clone());
            }
        },
    )?;
    project.save()?;
    Ok(())
}

#[cfg(any(test, feature = "testing"))]
pub mod test_support {
    use super::*;
    use crate::fetch::test_support::{MapFetcher, geotiff, solid_jpeg};

    pub const WCS_DGM1: &[u8] =
        include_bytes!("../../../../tests/fixtures/mecklenburg-vorpommern-wcs-dgm1.tif");
    pub const WCS_DOM1: &[u8] =
        include_bytes!("../../../../tests/fixtures/mecklenburg-vorpommern-wcs-dom1.tif");
    pub const OVERVIEW_DGM1: &str =
        include_str!("../../../../tests/fixtures/mecklenburg-vorpommern-overview-dgm1.json");
    pub const OVERVIEW_DOP20: &str =
        include_str!("../../../../tests/fixtures/mecklenburg-vorpommern-overview-dop20.json");
    pub const OVERVIEW_DOM: &str =
        include_str!("../../../../tests/fixtures/mecklenburg-vorpommern-overview-dom.json");

    /// An `overview.php` answer listing `tiles` of `model`, each dated `date`.
    pub fn overview_answer(model: Model, tiles: &[TileId], date: &str) -> Vec<u8> {
        overview_answer_of(model.overview_type(), tiles, date)
    }

    /// An `overview.php` answer listing `tiles` of the `dop20` orthophoto.
    pub fn dop20_overview_answer(tiles: &[TileId], date: &str) -> Vec<u8> {
        overview_answer_of("dop20", tiles, date)
    }

    fn overview_answer_of(kind: &str, tiles: &[TileId], date: &str) -> Vec<u8> {
        let features: Vec<Value> = tiles
            .iter()
            .enumerate()
            .map(|(i, tile)| {
                let b = tile.bounds_km(TILE_KM);
                serde_json::json!({
                    "type": "Feature",
                    "geometry": {"type": "Polygon", "coordinates": [[
                        [b.min_e, b.min_n], [b.min_e, b.max_n], [b.max_e, b.max_n],
                        [b.max_e, b.min_n], [b.min_e, b.min_n]
                    ]]},
                    "properties": {
                        "gid": (1000 + i).to_string(),
                        "aktualitaet": date,
                        "kachel_nr": format!("33_{:03}_{:04}", tile.east_km, tile.north_km),
                        "type": kind,
                    }
                })
            })
            .collect();
        serde_json::json!({
            "success": true,
            "result": {"type": "FeatureCollection", "features": features}
        })
        .to_string()
        .into_bytes()
    }

    /// A plain WCS answer (an uncompressed Float32 GeoTIFF) on `grid`.
    pub fn plain_answer(grid: &GridSpec, values: &[f32]) -> Vec<u8> {
        crate::fetch::test_support::geotiff(grid, values)
    }

    /// Serves the LAiV M-V height models of `bbox` (EPSG:25833, at most 4000 m a side): the
    /// overview lists the 2 km tiles that touch Mecklenburg-Vorpommern (DGM1 dated 2024-03-01,
    /// DOM1 2024-08-01), and the WCS answers with a plain TIFF of the area inside the coverage
    /// (one answer for any subset). In the listed tiles the terrain rises 0.01 m per metre east
    /// from 5 m and the surface lies 12 m above it; elsewhere both are 0.0, as the real WCS fills
    /// areas without a tile.
    pub fn serve_synthetic_mv(fetcher: &MapFetcher, bbox: &crate::crs::BoundingBox) {
        use super::{DOP, ENVELOPE, Model, OVERVIEW, overview_prefix};
        use crate::sources::region::{MECKLENBURG_VORPOMMERN, touches};
        let tiles: Vec<TileId> = crate::tiles::tiles_covering_grid(bbox, 2)
            .into_iter()
            // `regions_for` adds 100 m around the box: the tile itself.
            .filter(|tile| {
                touches(
                    MECKLENBURG_VORPOMMERN,
                    &freemapper_adapter_api::geometry::RegionBox::utm33(
                        tile.bounds_km(2).buffered(-100.0),
                    ),
                )
            })
            .collect();
        for (model, date, lift) in [
            (Model::Dgm1, "2024-03-01", 5.0),
            (Model::Dom1, "2024-08-01", 17.0),
        ] {
            fetcher.insert_prefix(
                &overview_prefix(model),
                overview_answer(model, &tiles, date),
            );
            let Some(inside) = bbox.intersection(&ENVELOPE) else {
                continue;
            };
            let grid = crate::raster::GridSpec::covering(&inside, 1.0);
            let values: Vec<f32> = (0..grid.height)
                .flat_map(|y| (0..grid.width).map(move |x| (x, y)))
                .map(|(x, y)| {
                    let (e, n) = (
                        grid.west + f64::from(x) + 0.5,
                        grid.north - f64::from(y) - 0.5,
                    );
                    let tile = TileId {
                        east_km: (e / 2000.0).floor() as u32 * 2,
                        north_km: (n / 2000.0).floor() as u32 * 2,
                    };
                    if tiles.contains(&tile) {
                        lift + x as f32 * 0.01
                    } else {
                        0.0
                    }
                })
                .collect();
            fetcher.insert_prefix(&model.wcs().url, geotiff(&grid, &values));
        }
        // The dop20 overview (tiles dated 2024-08-14) and the DOP WCS: a flat JPEG per piece.
        fetcher.insert_prefix(
            &format!("{}?type[]=dop20&bbox=", OVERVIEW),
            dop20_overview_answer(&tiles, "2024-08-14"),
        );
        let ortho =
            crate::raster::GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        let source = crate::sources::wms::OrthophotoSource::Wcs(DOP);
        for (piece, url) in crate::sources::wms::source_pieces(&source, &ortho) {
            fetcher.insert(&url, solid_jpeg(piece.width, piece.height, [120, 130, 110]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::fetch::Cache;
    use crate::fetch::test_support::MapFetcher;
    use crate::sources::float_tiff::decode_float_tiff;

    /// The school tile and its eastern neighbour.
    const SCHOOL_TILE: TileId = TileId {
        east_km: 312,
        north_km: 5996,
    };
    const EAST_TILE: TileId = TileId {
        east_km: 314,
        north_km: 5996,
    };

    /// 40 x 20 m straddling E 314 000, the edge between [`SCHOOL_TILE`] and [`EAST_TILE`].
    const ACROSS: BoundingBox = BoundingBox {
        min_e: 313_980.0,
        min_n: 5_997_000.0,
        max_e: 314_020.0,
        max_n: 5_997_020.0,
    };

    fn cache() -> (tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        (dir, cache)
    }

    /// Serves `model` over `bbox`: the overview lists `tiles` (dated 2024-03-01), and the WCS
    /// answers `height(e, n)` at each cell centre.
    fn serve(
        fetcher: &MapFetcher,
        model: Model,
        bbox: &BoundingBox,
        tiles: &[TileId],
        height: impl Fn(f64, f64) -> f32,
    ) {
        fetcher.insert_prefix(
            &overview_prefix(model),
            overview_answer(model, tiles, "2024-03-01"),
        );
        let grid = GridSpec::covering(bbox, 1.0);
        let values: Vec<f32> = (0..grid.height)
            .flat_map(|y| (0..grid.width).map(move |x| (x, y)))
            .map(|(x, y)| {
                height(
                    grid.west + f64::from(x) + 0.5,
                    grid.north - f64::from(y) - 0.5,
                )
            })
            .collect();
        fetcher.insert_prefix(&model.wcs().url, plain_answer(&grid, &values));
    }

    #[test]
    fn dop_flight_date_from_overview() {
        // The school lies in tile 33_312_5996 (flown 14.08.2024), its eastern neighbour in 2023.
        let school = BoundingBox {
            min_e: 312_057.0,
            min_n: 5_996_217.0,
            max_e: 312_257.0,
            max_n: 5_996_417.0,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{OVERVIEW}?type[]=dop20&bbox="),
            OVERVIEW_DOP20.as_bytes().to_vec(),
        );
        assert_eq!(
            flight_date(&fetcher, &school).as_deref(),
            Some("14.08.2024")
        );
        let east = BoundingBox {
            min_e: 314_100.0,
            max_e: 314_300.0,
            ..school
        };
        assert_eq!(flight_date(&fetcher, &east).as_deref(), Some("02.05.2023"));
        // A centre tile that is not listed has no date.
        let far = BoundingBox {
            min_e: 320_100.0,
            max_e: 320_300.0,
            ..school
        };
        assert_eq!(flight_date(&fetcher, &far), None);
        // An empty answer is asked again; a portal that stays down gives no date.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&format!("{OVERVIEW}?type[]=dop20"), Vec::new());
        assert_eq!(flight_date(&fetcher, &school), None);
        assert_eq!(fetcher.calls.get(), OVERVIEW_ATTEMPTS as usize);
    }

    #[test]
    fn mv_wcs_answer_decodes() {
        use tiff::tags::Tag;
        let expected = GridSpec {
            west: 312_100.0,
            north: 5_996_350.0,
            pixel_size: 1.0,
            width: 100,
            height: 100,
        };
        let mut rasters = Vec::new();
        for (model, bytes) in [(Model::Dgm1, WCS_DGM1), (Model::Dom1, WCS_DOM1)] {
            // The answer is LZW-compressed, as asked for.
            let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(bytes)).unwrap();
            assert_eq!(
                decoder.find_tag_unsigned::<u16>(Tag::Compression).unwrap(),
                Some(5)
            );
            let tiff = model.wcs().tiff(bytes).unwrap();
            let raster = decode_float_tiff(tiff).unwrap();
            assert_eq!(raster.grid, expected, "{model:?}");
            assert!(raster.data.iter().all(|z| z.is_finite()), "{model:?}");
            rasters.push(raster);
        }
        let (dgm, dom) = (&rasters[0], &rasters[1]);
        // GetFeatureInfo on dgm_wms gives 12.542 m at E 312157.5 / N 5996316.5 (reference §5.3).
        assert_eq!(dgm.get(57, 33), 12.542);
        // The surface lies on or above the terrain, with buildings and trees on the school site.
        let above: Vec<f32> = dom.data.iter().zip(&dgm.data).map(|(s, t)| s - t).collect();
        assert!(above.iter().all(|d| *d > -1.0), "surface below terrain");
        assert!(above.iter().any(|d| *d > 5.0), "no object above 5 m");
    }

    #[test]
    fn cells_outside_the_tile_set_are_nan() {
        let (dir, cache) = cache();
        let fetcher = MapFetcher::default();
        // The portal lists only the school tile; the WCS fills the eastern one with 0.0.
        serve(&fetcher, Model::Dgm1, &ACROSS, &[SCHOOL_TILE], |e, _| {
            if e < 314_000.0 { 7.5 } else { 0.0 }
        });
        let out = dir.path().join("dgm1.tif");
        let found = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        let raster = crate::derive::terrain::read_float_raster(&out).unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (40, 20));
        for y in 0..20 {
            for x in 0..40 {
                let z = raster.get(x, y);
                if x < 20 {
                    assert_eq!(z, 7.5, "({x}, {y})");
                } else {
                    assert!(z.is_nan(), "({x}, {y}): {z}");
                }
            }
        }
        // Rostock lies east of E 314 000 too, so the portal should have the tile.
        assert_eq!(found.missing, vec![EAST_TILE]);
        // The centre (E 314 000) lies in the unlisted tile: no date.
        assert_eq!(found.date, None);
        // The request asks only for the listed tile's part.
        let wcs: Vec<String> = fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.starts_with(&*Model::Dgm1.wcs().url))
            .cloned()
            .collect();
        assert_eq!(
            wcs,
            [format!(
                "{}?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage&COVERAGEID=mv_dgm\
                 &FORMAT=image/tiff&GEOTIFF:COMPRESSION=LZW\
                 &SUBSET=x(313980,314000)&SUBSET=y(5997000,5997020)",
                Model::Dgm1.wcs().url
            )]
        );
    }

    #[test]
    fn sea_inside_stays_zero() {
        let (dir, cache) = cache();
        let fetcher = MapFetcher::default();
        // Both tiles listed; the Warnow at 0.0 m west of E 314 000.
        serve(
            &fetcher,
            Model::Dom1,
            &ACROSS,
            &[SCHOOL_TILE, EAST_TILE],
            |e, _| if e < 314_000.0 { 0.0 } else { 3.25 },
        );
        let out = dir.path().join("dom1.tif");
        let found = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dom1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        let raster = crate::derive::terrain::read_float_raster(&out).unwrap();
        assert!(raster.data[..20].iter().all(|z| *z == 0.0), "sea kept");
        assert!(raster.data[20..40].iter().all(|z| *z == 3.25));
        assert!(raster.data.iter().all(|z| z.is_finite()));
        assert!(found.missing.is_empty());
        assert!(found.warnings.is_empty(), "{:?}", found.warnings);
        assert_eq!(found.date.as_deref(), Some("2024-03-01"));
        // The DOM1 is listed as `dom`.
        assert!(
            fetcher
                .log
                .borrow()
                .iter()
                .any(|u| u.starts_with(&format!("{OVERVIEW}?type[]=dom&bbox=")))
        );
    }

    /// A MapServer WCS 2.0 exception report.
    const EXTENT_ERROR: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<ows:ExceptionReport xmlns:ows="http://www.opengis.net/ows/2.0" version="2.0.1" xml:lang="en-US">
  <ows:Exception exceptionCode="ExtentError" locator="mapserv">
    <ows:ExceptionText>msWCSGetCoverage20(): WCS server error. Image extent does not intersect with desired region.</ows:ExceptionText>
  </ows:Exception>
</ows:ExceptionReport>"#;

    #[test]
    fn wcs_exception_is_an_error() {
        let wcs = Model::Dgm1.wcs();
        let calls = |fetcher: &MapFetcher| {
            fetcher
                .log
                .borrow()
                .iter()
                .filter(|u| u.starts_with(&*wcs.url))
                .count()
        };
        // With status 200: an error with the exception's text (a report is final, not retried).
        let (dir, cache) = cache();
        let fetcher = MapFetcher::default();
        serve(&fetcher, Model::Dgm1, &ACROSS, &[SCHOOL_TILE], |_, _| 1.0);
        fetcher.insert_prefix(&wcs.url, EXTENT_ERROR.to_vec());
        let out = dir.path().join("dgm1.tif");
        let err = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("no TIFF in the WCS answer"), "{err}");
        assert!(err.contains("ExtentError: msWCSGetCoverage20()"), "{err}");
        assert_eq!(calls(&fetcher), 1, "a report is final");
        assert!(!out.exists());

        // With status 400: refused at once, with the exception's text.
        let fetcher = MapFetcher::default();
        serve(&fetcher, Model::Dgm1, &ACROSS, &[SCHOOL_TILE], |_, _| 1.0);
        fetcher.refusing.borrow_mut().push(wcs.url.to_string());
        fetcher
            .refusal_bodies
            .borrow_mut()
            .insert(wcs.url.to_string(), EXTENT_ERROR.to_vec());
        let err = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("refused the request (HTTP 400)"), "{err}");
        assert!(
            err.contains("ExtentError: msWCSGetCoverage20(): WCS server error. Image extent"),
            "{err}"
        );
        assert_eq!(calls(&fetcher), 1, "a refusal is not retried");

        // A dropped connection is retried.
        let fetcher = MapFetcher::default();
        serve(&fetcher, Model::Dgm1, &ACROSS, &[SCHOOL_TILE], |_, _| 1.0);
        fetcher.flaky.borrow_mut().insert(wcs.url.to_string(), 2);
        fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(calls(&fetcher), 3);
    }

    #[test]
    fn overview_answers_parse() {
        let url = overview_url(&ACROSS, Model::Dgm1);
        let school = |date: &str| {
            vec![ListedTile {
                tile: SCHOOL_TILE,
                date: Some(date.to_string()),
            }]
        };
        let parse = |bytes: &[u8], model| parse_overview(&url, bytes, model);
        assert_eq!(
            parse(OVERVIEW_DGM1.as_bytes(), Model::Dgm1).ok(),
            Some(school("2024-03-01"))
        );
        assert_eq!(
            parse(OVERVIEW_DOM.as_bytes(), Model::Dom1).ok(),
            Some(school("2024-08-01"))
        );
        // Another product's answer is not taken for this one.
        assert!(parse(OVERVIEW_DOM.as_bytes(), Model::Dgm1).is_err());
        // Refusals are final, empty and HTML answers are asked again.
        for (body, retry, text) in [
            (
                &br#"{"success":false,"message":"Too many objects returned - max 500","reason":"tooManyObjects","max":500}"#[..],
                false,
                "at most 500 tiles",
            ),
            (
                br#"{"success":false,"message":"Interner Fehler"}"#,
                false,
                "Interner Fehler",
            ),
            (b"", true, "an empty answer"),
            (b"<html>\x1b[31mBad\xe2\x80\xae Gateway</html>", true, "<html> [31mBad Gateway"),
        ] {
            let Err(e) = parse(body, Model::Dgm1) else {
                panic!("{body:?} parsed")
            };
            assert_eq!(e.retry, retry, "{body:?}");
            assert!(e.error.to_string().contains(text), "{}", e.error);
        }
        assert_eq!(parse_tile_key("33_313_5996"), None, "odd corner");
        assert_eq!(parse_tile_key("32_312_5996"), None);
    }

    /// Answers the first `empty` overview requests with an empty body, like the portal now and
    /// then.
    struct EmptyFirst {
        inner: MapFetcher,
        empty: std::cell::Cell<u32>,
    }

    impl Fetcher for EmptyFirst {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            if url.starts_with(OVERVIEW) && self.empty.get() > 0 {
                self.empty.set(self.empty.get() - 1);
                return Ok(Vec::new());
            }
            self.inner.get(url)
        }
    }

    #[test]
    fn empty_overview_answers_are_retried() {
        let (dir, cache) = cache();
        let fetcher = EmptyFirst {
            inner: MapFetcher::default(),
            empty: std::cell::Cell::new(OVERVIEW_ATTEMPTS - 1),
        };
        serve(
            &fetcher.inner,
            Model::Dgm1,
            &ACROSS,
            &[SCHOOL_TILE],
            |_, _| 4.0,
        );
        let out = dir.path().join("dgm1.tif");
        fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(fetcher.empty.get(), 0);

        // Empty every time: the list kept from the run above, with a warning.
        fetcher.empty.set(u32::MAX);
        let found = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        // The second warning: the centre (E 314 000) lies in the unlisted tile.
        assert_eq!(found.warnings.len(), 2, "{:?}", found.warnings);
        assert!(
            found.warnings[0].contains("an empty answer"),
            "{:?}",
            found.warnings
        );
        assert_eq!(fetcher.empty.get(), u32::MAX - OVERVIEW_ATTEMPTS);

        // And without a kept list, an error.
        let (_other, empty_cache) = self::cache();
        let err = fetch_model(
            &fetcher,
            &empty_cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap_err();
        assert!(err.to_string().contains("an empty answer"), "{err}");
    }

    #[test]
    fn offline_reuses_the_stored_model() {
        let (dir, cache) = cache();
        let fetcher = MapFetcher::default();
        serve(&fetcher, Model::Dgm1, &ACROSS, &[SCHOOL_TILE], |e, _| {
            (e - 313_000.0) as f32
        });
        let out = dir.path().join("dgm1.tif");
        let online = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        let first = std::fs::read(&out).unwrap();
        // No mosaic is kept in the shared cache.
        assert!(!cache.provider_dir("laiv_mv").join("wcs").exists());
        // Offline: the stored model stays, the kept tile list gives the same result.
        let none = MapFetcher::default();
        let offline = fetch_model(
            &none,
            &cache,
            FetchMode::Offline,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(none.calls.get(), 0);
        assert_eq!(offline, online);
        assert_eq!(std::fs::read(&out).unwrap(), first);
        // A smaller area inside it is covered too.
        let inner = BoundingBox {
            min_e: 313_990.0,
            max_e: 314_010.0,
            ..ACROSS
        };
        let found = fetch_model(
            &none,
            &cache,
            FetchMode::Offline,
            Model::Dgm1,
            &inner,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(found.date, None);
        assert_eq!(std::fs::read(&out).unwrap(), first);
        // A larger area is not, and nothing stored is the usual error.
        let wider = BoundingBox {
            max_e: 314_100.0,
            ..ACROSS
        };
        for (bbox, path) in [(wider, out.clone()), (ACROSS, dir.path().join("dom1.tif"))] {
            let err = fetch_model(
                &none,
                &cache,
                FetchMode::Offline,
                Model::Dgm1,
                &bbox,
                path.parent().unwrap(),
                &path,
            )
            .unwrap_err();
            assert!(
                err.to_string().starts_with(&format!(
                    "no terrain model (LAiV M-V DGM1) stored for this map area: {} is missing, \
                     cannot be read or does not cover it; run `freemapper fetch` online first",
                    path.display()
                )),
                "{err}"
            );
        }
    }

    #[test]
    fn brandenburg_beyond_the_mv_tiles_is_nan() {
        // Brüssow: the MV tile row N 5918 exists, the row N 5916 (all Brandenburg) does not.
        let bbox = BoundingBox {
            min_e: 436_800.0,
            min_n: 5_917_800.0,
            max_e: 437_200.0,
            max_n: 5_918_200.0,
        };
        let (dir, cache) = cache();
        let fetcher = MapFetcher::default();
        test_support::serve_synthetic_mv(&fetcher, &bbox);
        for (model, date, lift) in [
            (Model::Dgm1, "2024-03-01", 5.0),
            (Model::Dom1, "2024-08-01", 17.0),
        ] {
            let out = dir.path().join("model.tif");
            let found = fetch_model(
                &fetcher,
                &cache,
                FetchMode::Online,
                model,
                &bbox,
                out.parent().unwrap(),
                &out,
            )
            .unwrap();
            let raster = crate::derive::terrain::read_float_raster(&out).unwrap();
            assert_eq!((raster.grid.width, raster.grid.height), (400, 400));
            for y in [0, 199, 200, 399] {
                let z = raster.get(10, y);
                if y < 200 {
                    assert_eq!(z, lift + 0.1, "{model:?} ({y})");
                } else {
                    assert!(z.is_nan(), "{model:?} ({y}): {z}");
                }
            }
            assert!(found.missing.is_empty(), "{:?}", found.missing);
            assert_eq!(found.date.as_deref(), Some(date));
        }
    }

    #[test]
    #[ignore = "live: asks the LAiV M-V portal and WCS"]
    fn live_rostock_school_models() {
        // 200 m around the Innerstädtisches Gymnasium Rostock.
        let bbox = BoundingBox {
            min_e: 312_050.0,
            min_n: 5_996_200.0,
            max_e: 312_250.0,
            max_n: 5_996_400.0,
        };
        let (dir, cache) = cache();
        let fetcher = crate::fetch::HttpFetcher::new();
        let mut rasters = Vec::new();
        for model in [Model::Dgm1, Model::Dom1] {
            let out = dir.path().join(format!("{}.tif", model.wcs().coverage));
            let found = fetch_model(
                &fetcher,
                &cache,
                FetchMode::Online,
                model,
                &bbox,
                out.parent().unwrap(),
                &out,
            )
            .unwrap();
            let raster = crate::derive::terrain::read_float_raster(&out).unwrap();
            let (min, max) = raster
                .data
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &z| (lo.min(z), hi.max(z)));
            eprintln!(
                "{}: {:?}, {min} .. {max} m, {} NaN, {found:?}",
                model.label(),
                raster.grid,
                raster.data.iter().filter(|z| z.is_nan()).count()
            );
            assert_eq!((raster.grid.width, raster.grid.height), (200, 200));
            assert!(raster.data.iter().all(|z| z.is_finite()));
            assert!(
                found.missing.is_empty() && found.warnings.is_empty(),
                "{found:?}"
            );
            assert!(found.date.is_some());
            rasters.push(raster);
        }
        // E 312157.5 / N 5996316.5 (reference §5.3).
        assert_eq!(rasters[0].get(107, 83), 12.542);
    }

    #[test]
    fn missing_needs_the_tile_centre_inside_mv() {
        // The centre of 33_256_5890 lies in Brandenburg, less than 100 m from Mecklenburg-
        // Vorpommern: an unlisted tile there is not missing.
        let south = TileId {
            east_km: 256,
            north_km: 5890,
        };
        let north = TileId {
            east_km: 256,
            north_km: 5892,
        };
        let bbox = BoundingBox {
            min_e: 256_980.0,
            min_n: 5_891_980.0,
            max_e: 257_020.0,
            max_n: 5_892_020.0,
        };
        let (dir, cache) = cache();
        let fetcher = MapFetcher::default();
        serve(&fetcher, Model::Dgm1, &bbox, &[north], |_, _| 30.0);
        let found = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &bbox,
            dir.path(),
            &dir.path().join("dgm1.tif"),
        )
        .unwrap();
        assert!(!found.missing.contains(&south), "{:?}", found.missing);
        assert!(found.missing.is_empty(), "{:?}", found.missing);
    }

    #[test]
    fn centre_tile_without_date_warns() {
        let bbox = BoundingBox {
            min_e: 312_100.0,
            min_n: 5_996_250.0,
            max_e: 312_200.0,
            max_n: 5_996_350.0,
        };
        let (dir, cache) = cache();
        let out = dir.path().join("dgm1.tif");
        // Listed, but `aktualitaet` is not a date.
        let fetcher = MapFetcher::default();
        serve(&fetcher, Model::Dgm1, &bbox, &[SCHOOL_TILE], |_, _| 9.0);
        fetcher.insert_prefix(
            &overview_prefix(Model::Dgm1),
            OVERVIEW_DGM1.replace("2024-03-01", "03.2024").into_bytes(),
        );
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
        assert_eq!(found.date, None);
        assert_eq!(
            found.warnings,
            ["terrain model (LAiV M-V DGM1): no date for the centre tile 33_312_5996"]
        );
        // Not listed at all (a border map centred beyond the MV tiles).
        let fetcher = MapFetcher::default();
        serve(&fetcher, Model::Dgm1, &ACROSS, &[SCHOOL_TILE], |_, _| 9.0);
        let found = fetch_model(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &ACROSS,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(found.date, None);
        assert_eq!(
            found.warnings,
            ["terrain model (LAiV M-V DGM1): no date for the centre tile 33_314_5996"]
        );
    }

    fn elsewhere() -> Addresses {
        Addresses {
            overview: "https://portal.example.org/overview.php".to_string(),
            dop_wcs: "https://wcs.example.org/dop".to_string(),
            dgm_wcs: "https://wcs.example.org/dgm".to_string(),
            dom_wcs: "https://wcs.example.org/dom".to_string(),
        }
    }

    /// The tile index, the date and both height models are asked at the addresses the backend
    /// is given, and nowhere else.
    #[test]
    fn the_services_are_asked_at_the_addresses_the_backend_is_given() {
        let addresses = elsewhere();
        for model in [Model::Dgm1, Model::Dom1] {
            let fetcher = MapFetcher::default();
            fetcher.insert_prefix(
                &addresses.overview_prefix(model),
                overview_answer(model, &[SCHOOL_TILE, EAST_TILE], "2024-03-01"),
            );
            let grid = GridSpec::covering(&ACROSS, 1.0);
            let values = vec![7.0_f32; (grid.width * grid.height) as usize];
            fetcher.insert_prefix(&addresses.wcs(model).url, plain_answer(&grid, &values));
            let (_dir, cache) = cache();
            let out = _dir.path().join("m.tif");
            let found = fetch_model_at(
                &addresses,
                (&fetcher, &cache, FetchMode::Online),
                (model, &ACROSS),
                (_dir.path(), &out),
            )
            .unwrap();
            assert_eq!(found.date.as_deref(), Some("2024-03-01"));
            let log = fetcher.log.borrow();
            assert_eq!(log.len(), 2, "{log:?}");
            assert!(
                log[0].starts_with("https://portal.example.org/overview.php?type[]="),
                "{log:?}"
            );
            assert!(
                log[1].starts_with(&addresses.wcs(model).url.to_string()),
                "{log:?}"
            );
        }
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://portal.example.org/overview.php?type[]=dop20&bbox=",
            OVERVIEW_DOP20.as_bytes().to_vec(),
        );
        let school = BoundingBox {
            min_e: 312_057.0,
            min_n: 5_996_217.0,
            max_e: 312_257.0,
            max_n: 5_996_417.0,
        };
        assert_eq!(
            flight_date_at(&fetcher, &addresses.overview, &school).as_deref(),
            Some("14.08.2024")
        );
        // The coverage, the size and the CRS of the orthophoto are code.
        let dop = addresses.dop();
        assert_eq!(dop.url, "https://wcs.example.org/dop");
        assert_eq!(
            (dop.coverage.as_ref(), dop.max_px, dop.crs),
            ("mv_dop20", 4000, Crs::Utm33)
        );
        assert_eq!(addresses.wcs(Model::Dgm1).coverage, "mv_dgm");
        assert_eq!(addresses.wcs(Model::Dom1).coverage, "mv_dom1");
    }

    #[test]
    fn the_config_must_name_all_four_addresses() {
        let names = ["overview", "dop-wcs", "dgm-wcs", "dom-wcs"];
        for missing in names {
            let config = RasterConfig {
                endpoints: names
                    .iter()
                    .filter(|n| **n != missing)
                    .map(|n| (n.to_string(), format!("https://{n}.example.org")))
                    .collect(),
                ..RasterConfig::default()
            };
            let err = Addresses::of(&config).unwrap_err();
            assert!(err.contains(&format!("`{missing}`")), "{err}");
        }
    }

    /// The built-in addresses are those the manifest declares and the code held before.
    #[test]
    fn the_built_in_addresses_are_the_ones_of_the_services() {
        let built = Addresses::builtin();
        assert_eq!(built.overview, OVERVIEW);
        assert_eq!(built.dop(), DOP);
        assert_eq!(Model::Dgm1.wcs().coverage, "mv_dgm");
        assert_eq!(
            Model::Dom1.wcs().url,
            "https://www.geodaten-mv.de/dienste/dom_wcs"
        );
    }
}
