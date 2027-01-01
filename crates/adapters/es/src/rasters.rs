// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Spain from the IGN: the terrain model of the WCS of the IDEE (the 5 m coverage
//! of PNOA-LiDAR, as float ASCII) and the PNOA orthophoto by WMS (`docs/regions/spain-reference.md`).
//! On the mainland and the Balearic Islands the terrain exists in EPSG:25830 only: a map in zone 29
//! or 31 asks it there and lays it on the 1 m grid of the map by bilinear interpolation. The Canary
//! Islands have a coverage of their own in REGCAN95 / UTM 28 (EPSG:4083), whose metres a map in
//! EPSG:25828 takes as they are. Optional CNIG files provide a 2 m terrain and surface model.

use std::borrow::Cow;
use std::collections::HashMap;

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError, TERRAIN_TILES_MD};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, one_line};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, ManualRasterFile, OrthophotoInput, ProviderInfo,
    RasterArea, RasterBackend, RasterKind, StoredRasters,
};
use freemapper_adapter_api::records::{
    AdapterId, EstimateItem, Part, Store, WcsRecord, stored_bbox,
};
use freemapper_adapter_api::{note, note::model};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::{require_stored, write_float_raster};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    SURFACE_RELPATH, TERRAIN_RELPATH, fetch_wms_orthophoto, keep_stored_surface,
    uncovered_permille, warn_uncovered,
};
use freemapper_sources::warp::{Resample, sample};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

use crate::manual::{self, LocalTile, Product};

/// The id of the provider.
pub const PROVIDER: &str = "ignes";
/// The WCS of the IDEE with the terrain models of the IGN.
pub const WCS_URL: &str = "https://servicios.idee.es/wcs-inspire/mdt";
/// The WMS of the PNOA orthophoto.
pub const WMS_URL: &str = "https://www.ign.es/wms-inspire/pnoa-ma";
/// The orthophoto layer.
pub const ORTHOPHOTO_LAYER: &str = "OI.OrthoimageCoverage";

/// The terrain model in the project folder.
const TERRAIN_LABEL: &str = "terrain model (IGN MDT, PNOA-LiDAR)";
pub(crate) const MDT02_LABEL: &str = "terrain model (CNIG MDT02, PNOA-LiDAR)";
pub(crate) const MDS02_LABEL: &str = "surface model (CNIG MDS02, PNOA-LiDAR)";
/// The coverage of the 5 m terrain model in EPSG:25830, the mainland and the Balearic Islands.
const COVERAGE_ID: &str = "Elevacion25830_5";
/// The coverage of the 5 m terrain model of the Canary Islands in EPSG:4083 (REGCAN95 / UTM 28),
/// which agrees with ETRS89 / UTM 28 (EPSG:25828) to well under a metre.
const COVERAGE_ID_CANARIAS: &str = "Elevacion4083_5";
/// The most cells of one piece of the map grid per side.
const MAX_CELLS: u32 = 1000;
/// What a request for a piece reaches beyond it, so that the interpolation at its edge has two
/// cells on either side.
const MARGIN_M: f64 = 10.0;
/// The most pixels of one orthophoto request per side.
const MAX_PX: u32 = 2000;
/// At or below this a height is no data (the service writes -9999).
const NODATA_BELOW: f64 = -9000.0;
/// MB of the terrain answer per km²: float ASCII, about 9 characters per 5 m cell.
const TERRAIN_MB_PER_KM2: f64 = 0.4;
/// MB of the orthophoto per km² at 0.2 m.
const ORTHOPHOTO_MB_PER_KM2: f64 = 6.6;

/// The cell of the coverage in metres; its grid lies on whole multiples of it.
const CELL_M: f64 = 5.0;

/// The zone the terrain of a map in `crs` is asked in, and its coverage: zone 28 (the Canary
/// Islands) its own, every other zone that of zone 30.
pub fn native(crs: Crs) -> (Crs, &'static str) {
    match crs {
        Crs::Utm28 => (Crs::Utm28, COVERAGE_ID_CANARIAS),
        _ => (Crs::Utm30, COVERAGE_ID),
    }
}

/// The request for the terrain of `piece` (a box in the zone [`native`] gives for a map in
/// `crs`), rounded outward to whole cells: for a box off the 5 m grid the service answers
/// stretched cells (`dx`, `dy`) instead of `cellsize`.
pub fn terrain_url(piece: &BoundingBox, crs: Crs) -> String {
    let b = piece;
    let coverage = native(crs).1;
    let down = |v: f64| (v / CELL_M).floor() * CELL_M;
    let up = |v: f64| (v / CELL_M).ceil() * CELL_M;
    format!(
        "{WCS_URL}?service=WCS&version=2.0.1&request=GetCoverage&coverageId={coverage}\
         &format=application/asc&subset=x({},{})&subset=y({},{})",
        down(b.min_e),
        up(b.max_e),
        down(b.min_n),
        up(b.max_n)
    )
}

/// The text of an `ExceptionReport`, or the start of whatever else came.
fn service_text(body: &str) -> String {
    let named = body
        .split_once("ExceptionText>")
        .and_then(|(_, rest)| rest.split_once('<'))
        .map(|(text, _)| text.trim())
        .filter(|text| !text.is_empty());
    match named {
        Some(text) => one_line(text, 300),
        None => one_line(body, 200),
    }
}

/// The heights of a float ASCII answer in its MIME wrapper, no data as `NaN`. Rows run from the
/// north.
pub fn decode_asc(body: &[u8]) -> Result<Raster<f32>, String> {
    let text = String::from_utf8_lossy(body);
    if text.contains("ExceptionReport") || text.trim_start().starts_with('<') {
        return Err(format!("the service answered: {}", service_text(&text)));
    }
    let mut header: HashMap<String, f64> = HashMap::new();
    let mut rows: Vec<Vec<f32>> = Vec::new();
    let mut in_grid = false;
    for line in text.lines().map(str::trim) {
        let first = line.split_whitespace().next().unwrap_or("");
        if first.starts_with("--") {
            if in_grid {
                break;
            }
            continue;
        }
        let key = first.to_ascii_lowercase();
        if key == "ncols" {
            in_grid = true;
        }
        if !in_grid || line.is_empty() {
            continue;
        }
        if first.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let value = line
                .split_whitespace()
                .nth(1)
                .and_then(|v| v.parse::<f64>().ok())
                .ok_or_else(|| format!("the header line `{line}` has no number"))?;
            header.insert(key, value);
        } else {
            let row: Result<Vec<f32>, _> = line.split_whitespace().map(str::parse).collect();
            rows.push(row.map_err(|e| format!("a height of the grid is no number: {e}"))?);
        }
    }
    let get = |name: &str| {
        header.get(name).copied().ok_or_else(|| {
            let start = one_line(&text, 200);
            format!("the answer has no `{name}` of a float ASCII grid: {start}")
        })
    };
    let (cols, nrows) = (get("ncols")? as usize, get("nrows")? as usize);
    let (west, south, cell) = (get("xllcorner")?, get("yllcorner")?, get("cellsize")?);
    if rows.len() != nrows {
        return Err(format!("{} rows of heights instead of {nrows}", rows.len()));
    }
    if let Some(row) = rows.iter().find(|r| r.len() != cols) {
        return Err(format!("a row of {} heights instead of {cols}", row.len()));
    }
    let nodata = header.get("nodata_value").copied();
    let grid = GridSpec {
        west,
        north: south + nrows as f64 * cell,
        pixel_size: cell,
        width: cols as u32,
        height: nrows as u32,
    };
    let mut raster = Raster::filled(grid, f32::NAN);
    for (value, z) in raster.data.iter_mut().zip(rows.iter().flatten()) {
        let z = f64::from(*z);
        if z.is_finite() && z > NODATA_BELOW && nodata.is_none_or(|n| (z - n).abs() > 1e-6) {
            *value = z as f32;
        }
    }
    Ok(raster)
}

/// The pieces of `grid`: sub-grids of at most [`MAX_CELLS`] cells a side that tile it.
fn pieces_of(grid: &GridSpec) -> Vec<GridSpec> {
    freemapper_sources::height_pieces::pieces(grid, MAX_CELLS)
}

/// The box in the zone of the coverage ([`native`]) that holds `piece` of a map in `crs`, with the
/// margin of the interpolation.
pub(crate) fn box_in_crs(b: &BoundingBox, crs: Crs, zone: Crs) -> Option<BoundingBox> {
    let mut out: Option<BoundingBox> = None;
    for (easting, northing) in [
        (b.min_e, b.min_n),
        (b.min_e, b.max_n),
        (b.max_e, b.min_n),
        (b.max_e, b.max_n),
    ] {
        let p = zone.reproject(crs, ProjectedPoint { easting, northing })?;
        out = Some(match out {
            None => BoundingBox {
                min_e: p.easting,
                min_n: p.northing,
                max_e: p.easting,
                max_n: p.northing,
            },
            Some(o) => BoundingBox {
                min_e: o.min_e.min(p.easting),
                min_n: o.min_n.min(p.northing),
                max_e: o.max_e.max(p.easting),
                max_n: o.max_n.max(p.northing),
            },
        });
    }
    out.map(|o| o.buffered(MARGIN_M))
}

fn native_box(piece: &GridSpec, crs: Crs) -> Option<BoundingBox> {
    box_in_crs(&piece.bounds(), crs, native(crs).0)
}

/// `heights` (in the zone of the coverage, [`native`]) on `piece` of a map in `crs`, bilinear; the
/// warp runs backwards.
fn lay_on(heights: &Raster<f32>, piece: GridSpec, crs: Crs) -> Raster<f32> {
    lay_on_from(heights, piece, crs, native(crs).0)
}

/// `heights` in `source_crs` laid on `piece` in `map_crs`, bilinear; the warp runs backwards.
fn lay_on_from(
    heights: &Raster<f32>,
    piece: GridSpec,
    map_crs: Crs,
    source_crs: Crs,
) -> Raster<f32> {
    let mut out = Raster::filled(piece, f32::NAN);
    for y in 0..piece.height {
        for x in 0..piece.width {
            let at = ProjectedPoint {
                easting: piece.west + (f64::from(x) + 0.5) * piece.pixel_size,
                northing: piece.north - (f64::from(y) + 0.5) * piece.pixel_size,
            };
            if let Some(there) = source_crs.reproject(map_crs, at)
                && let Some(z) = sample(heights, there.easting, there.northing, Resample::Bilinear)
            {
                out.set(x, y, z);
            }
        }
    }
    out
}

pub(crate) fn boxes_intersect(a: &BoundingBox, b: &BoundingBox) -> bool {
    a.min_e < b.max_e && a.max_e > b.min_e && a.min_n < b.max_n && a.max_n > b.min_n
}

/// Lays `tile` (in `source_crs`) on `out`, a raster of a map in `map_crs`: its valid heights
/// replace those of `out`, the rest stays.
fn lay_tile(out: &mut Raster<f32>, tile: &Raster<f32>, source_crs: Crs, map_crs: Crs) {
    for piece in pieces_of(&out.grid) {
        if !box_in_crs(&piece.bounds(), map_crs, source_crs)
            .is_some_and(|b| boxes_intersect(&b, &tile.grid.bounds()))
        {
            continue;
        }
        let laid = lay_on_from(tile, piece, map_crs, source_crs);
        let left = ((piece.west - out.grid.west) / out.grid.pixel_size).round() as u32;
        let top = ((out.grid.north - piece.north) / out.grid.pixel_size).round() as u32;
        for y in 0..piece.height {
            for x in 0..piece.width {
                let z = laid.get(x, y);
                if z.is_finite() {
                    out.set(left + x, top + y, z);
                }
            }
        }
    }
}

/// Fills the cells of `fine` without a height from `coarse`, on the same grid; how many it filled.
fn fill_gaps(fine: &mut Raster<f32>, coarse: &Raster<f32>) -> usize {
    let mut filled = 0;
    for (z, base) in fine.data.iter_mut().zip(&coarse.data) {
        if !z.is_finite() && base.is_finite() {
            *z = *base;
            filled += 1;
        }
    }
    filled
}

/// The terrain over `bbox` (in `crs`) on the 1 m grid of the area, no data as `NaN`.
pub fn read_terrain(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut whole = Raster::filled(grid, f32::NAN);
    for piece in pieces_of(&grid) {
        let wanted = native_box(&piece, crs).ok_or_else(|| FetchError::Http {
            url: WCS_URL.to_string(),
            message: format!(
                "the map area has no position in zone {}",
                native(crs).0.utm_zone().unwrap_or_default()
            ),
        })?;
        let url = terrain_url(&wanted, crs);
        let native = get_with_retries(fetcher, &url, |bytes| {
            decode_asc(bytes).map_err(|message| FetchError::Http {
                url: url.clone(),
                message,
            })
        })?;
        whole
            .paste(&lay_on(&native, piece, crs))
            .map_err(|e| FetchError::Http {
                url: url.clone(),
                message: e.to_string(),
            })?;
    }
    if whole.data.iter().all(|z| !z.is_finite()) {
        return Err(FetchError::Http {
            url: WCS_URL.to_string(),
            message: "the terrain model of the IGN holds no height inside the map area; \
                      it covers Spain only (the mainland, the Balearic and the Canary Islands)"
                .to_string(),
        });
    }
    Ok(whole)
}

/// The orthophoto layer in the zone of `crs` (the service takes 25828 to 25831).
fn orthophoto(crs: Crs) -> WmsService {
    WmsService {
        url: Cow::Borrowed(WMS_URL),
        layer: Cow::Borrowed(ORTHOPHOTO_LAYER),
        crs,
        extra: Cow::Borrowed(""),
        max_px: MAX_PX,
    }
}

/// The 2 m heights of the files at hand, on the 1 m grid of the map; `NaN` where none lies.
struct Fine {
    heights: Raster<f32>,
    tiles: usize,
}

fn read_fine(
    env: &mut AdapterEnv<'_>,
    local: &[LocalTile],
    bbox: &BoundingBox,
    crs: Crs,
) -> Option<Fine> {
    let mut heights = Raster::filled(GridSpec::covering(bbox, 1.0), f32::NAN);
    let mut tiles = 0;
    for tile in local {
        match manual::read_tile(tile, bbox, crs) {
            Ok(Some(raster)) => {
                lay_tile(&mut heights, &raster, tile.crs, crs);
                tiles += 1;
            }
            Ok(None) => {}
            Err(error) => (env.progress)(note!(
                in crate::messages::NOTES, "warning-spain-second-coverage-file",
                filename = tile.path.display().to_string(),
                error = error
            )),
        }
    }
    heights
        .data
        .iter()
        .any(|z| z.is_finite())
        .then_some(Fine { heights, tiles })
}

/// The files of `product` under the map. `None` when the catalogue gives no list: it failed, or
/// its page names no file, as a maintenance page does. A warning says so.
fn listed_files(
    env: &mut AdapterEnv<'_>,
    bbox: &BoundingBox,
    crs: Crs,
    product: Product,
) -> Result<Option<Vec<manual::Tile>>, AdapterError> {
    let reason = match manual::catalogue(env.fetcher, bbox, crs, product) {
        Ok(tiles) if !tiles.is_empty() => return Ok(Some(tiles)),
        Ok(_) => "the answer names no file".to_owned(),
        Err(
            error @ (FetchError::Cancelled
            | FetchError::NotAllowed { .. }
            | FetchError::HostNotNamed(_)),
        ) => return Err(error.into()),
        Err(error) => error.to_string(),
    };
    (env.progress)(note!(
        in crate::messages::NOTES, "warning-cnig-catalogue",
        product = product.code(),
        reason = reason
    ));
    Ok(None)
}

fn record(env: &AdapterEnv<'_>, bbox: &BoundingBox, source: &str) -> WcsRecord {
    WcsRecord {
        source: Some(source.to_owned()),
        fetched: env.today,
        bbox: stored_bbox(bbox),
        date: None,
    }
}

/// The terrain: the 2 m files at hand where they lie, the 5 m model of the WCS elsewhere. With no
/// file at hand and no list of the CNIG (`listed`), stored 2 m heights of the area stay.
fn fetch_terrain(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    local: &[LocalTile],
    listed: bool,
) -> Result<(), AdapterError> {
    let (root, crs) = (project.dir().to_path_buf(), project.crs());
    let out = root.join(TERRAIN_RELPATH);
    let fine = read_fine(env, local, bbox, crs);
    let stored = project
        .records()
        .terrain
        .as_ref()
        .filter(|r| r.covers(bbox) && r.source.as_deref() == Some(MDT02_LABEL))
        .map(|r| r.fetched)
        .filter(|_| require_stored(&out, bbox, MDT02_LABEL).is_ok());
    if let (None, false, Some(fetched)) = (&fine, listed, stored) {
        (env.progress)(note!(
            in crate::messages::NOTES, "warning-spain-terrain-kept",
            fetched = fetched.to_string()
        ));
        return Ok(());
    }
    let (heights, label) = match fine {
        Some(fine) if fine.heights.data.iter().all(|z| z.is_finite()) => {
            (env.progress)(note!("progress-model-read", model = model(MDT02_LABEL)));
            (fine.heights, MDT02_LABEL)
        }
        fine => {
            (env.progress)(note!("progress-model-read", model = model(TERRAIN_LABEL)));
            let coarse = read_terrain(env.fetcher, bbox, crs)?;
            match fine {
                Some(mut fine) => {
                    let filled = fill_gaps(&mut fine.heights, &coarse);
                    (env.progress)(note!(
                        in crate::messages::NOTES, "progress-spain-second-coverage-used",
                        count = fine.tiles
                    ));
                    if filled > 0 {
                        let share = filled as f64 * 100.0 / coarse.data.len() as f64;
                        (env.progress)(note!(
                            in crate::messages::NOTES, "warning-spain-terrain-fallback",
                            percent = format!("{share:.1}")
                        ));
                    }
                    (fine.heights, MDT02_LABEL)
                }
                None => {
                    (env.progress)(
                        note!(in crate::messages::NOTES, "warning-terrain-coarse-source"),
                    );
                    (coarse, TERRAIN_LABEL)
                }
            }
        }
    };
    write_float_raster(&heights, &root, &out, label)?;
    warn_uncovered(env.progress, label, uncovered_permille(&heights));
    *project.records().terrain = Some(record(env, bbox, label));
    project.save()
}

/// The surface model from the files at hand. With none, the stored one goes when the CNIG lists
/// files for the area, and stays when it gives no list (`listed`).
fn fetch_surface(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    local: &[LocalTile],
    listed: bool,
) -> Result<(), AdapterError> {
    let root = project.dir().to_path_buf();
    let out = root.join(SURFACE_RELPATH);
    if let Some(fine) = read_fine(env, local, bbox, project.crs()) {
        write_float_raster(&fine.heights, &root, &out, MDS02_LABEL)?;
        *project.records().surface = Some(record(env, bbox, MDS02_LABEL));
    } else if listed {
        *project.records().surface = None;
        for stale in [out.with_extension("tfw"), out] {
            freemapper_fs::remove_inside(&root, &stale);
        }
    } else {
        keep_stored_surface(env, project, bbox);
    }
    Ok(())
}

/// The rasters of the IGN: requested for the area and stored in the project folder.
pub struct IgnRasters {
    info: ProviderInfo,
}

impl IgnRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: None,
                terrain_source: "ign-mdt-pnoa-lidar".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for IgnRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for IgnRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The orthophoto first, then the terrain and any available surface model.
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (mode, crs) = (env.mode, project.crs());
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        // The service names no flight date; a stored image is renewed after 30 days.
        let flight = || None;
        fetch_wms_orthophoto(
            env,
            project,
            bbox,
            (
                &OrthophotoSource::Wms(orthophoto(crs)),
                "IGN",
                &flight,
                None,
            ),
        )?;
        let root = project.dir().to_path_buf();
        let out = root.join(TERRAIN_RELPATH);
        if mode == FetchMode::Offline {
            if !project
                .records()
                .terrain
                .as_ref()
                .is_some_and(|r| r.covers(bbox))
            {
                return Err(AdapterError::TerrainNotFetched);
            }
            return Ok(require_stored(&out, bbox, TERRAIN_LABEL)?);
        }
        freemapper_fs::remove_inside(&root, &root.join(manual::FORMER_LIST));
        let mut missing = Vec::new();
        let mut models = Vec::new();
        for product in [Product::Terrain, Product::Surface] {
            if product == Product::Surface && env.skip_surface {
                continue;
            }
            let local = manual::local_tiles(env.cache, Some(&root), product);
            let listed = listed_files(env, bbox, crs, product)?;
            missing.extend(manual::missing(
                env.cache,
                product,
                listed.as_deref().unwrap_or_default(),
                &local,
            ));
            models.push((local, listed.is_some()));
        }
        // Without a list of the CNIG an earlier one still helps.
        if !missing.is_empty() || models.iter().all(|(_, listed)| *listed) {
            manual::write_list(&root, &missing)?;
        }
        if !missing.is_empty() {
            let megabytes: f64 = missing.iter().map(|file| file.megabytes).sum();
            (env.progress)(note!(
                in crate::messages::NOTES, "warning-cnig-manual-tiles",
                path = root.join(TERRAIN_TILES_MD).display().to_string(),
                megabytes = format!("{megabytes:.1}")
            ));
        }
        let mut models = models.into_iter();
        if let Some((local, listed)) = models.next() {
            fetch_terrain(env, project, bbox, &local, listed)?;
        }
        match models.next() {
            Some((local, listed)) => fetch_surface(env, project, bbox, &local, listed)?,
            None => keep_stored_surface(env, project, bbox),
        }
        project.save()
    }

    fn manual_downloads(
        &self,
        fetcher: &dyn Fetcher,
        cache: &CacheDir,
        bbox: &BoundingBox,
        crs: Crs,
    ) -> Result<Vec<ManualRasterFile>, FetchError> {
        let mut files = Vec::new();
        for product in [Product::Terrain, Product::Surface] {
            let tiles = manual::catalogue(fetcher, bbox, crs, product)?;
            let local = manual::local_tiles(cache, None, product);
            files.extend(manual::missing(cache, product, &tiles, &local));
        }
        Ok(files)
    }

    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.map_bbox;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let item = |what: &str, per_km2: f64, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes: km2 * per_km2,
            cached: false,
            part,
            store: Store::Project,
        };
        vec![
            item("IGN terrain model (5 m)", TERRAIN_MB_PER_KM2, Part::Terrain),
            item("IGN orthophoto", ORTHOPHOTO_MB_PER_KM2, Part::Orthophoto),
        ]
    }

    /// Use the stored surface model when it covers the area.
    fn derive_inputs(
        &self,
        _env: &DeriveEnv<'_>,
        stored: &StoredRasters<'_>,
        area: &RasterArea,
    ) -> DeriveInputs {
        DeriveInputs {
            outdated: Vec::new(),
            orthophoto: Ok(OrthophotoInput::Image),
            dtm: Ok(HeightInput::Stored),
            dsm: stored
                .surface
                .filter(|record| record.covers(&area.bbox))
                .map(|_| Ok(HeightInput::Stored)),
            ndsm: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use freemapper_adapter_api::adapter::RegionAdapter;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::fetch::FetchMode;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::project::RasterRecords;
    use freemapper_adapter_api::rasters::{HeightInput, OrthophotoInput};
    use freemapper_adapter_api::records::{NdsmRecord, Part, TileRecord, WcsRecord, WmsRecord};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_georef::crs::{LatLon, ProjectedPoint};
    use freemapper_sources::float_tiff::{encode_float_geotiff, stored_grid};
    use freemapper_sources::wms::{ORTHOPHOTO_PIXEL_M, WmsService, pieces};
    use std::borrow::Cow;
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};

    /// `fallback` with the valid heights of `tile` on it, and how many cells they gave.
    fn merge_fine(fallback: &Raster<f32>, tile: &Raster<f32>) -> (Raster<f32>, usize) {
        let mut out = Raster::filled(fallback.grid, f32::NAN);
        lay_tile(&mut out, tile, Crs::Utm30, Crs::Utm30);
        let filled = fill_gaps(&mut out, fallback);
        let cells = out.data.len() - filled;
        (out, cells)
    }

    #[test]
    fn second_coverage_replaces_fallback_cells_and_keeps_fallback_under_nodata() {
        let grid = GridSpec {
            west: 0.0,
            north: 4.0,
            pixel_size: 1.0,
            width: 4,
            height: 4,
        };
        let fallback = Raster::filled(grid, 10.0);
        let fine_grid = GridSpec {
            west: 0.0,
            north: 4.0,
            pixel_size: 2.0,
            width: 2,
            height: 2,
        };
        let fine = Raster {
            grid: fine_grid,
            data: vec![20.0, 20.0, f32::NAN, 20.0],
        };
        let (merged, fine_cells) = merge_fine(&fallback, &fine);
        assert_eq!(fine_cells, 12);
        assert_eq!(merged.get(0, 0), 20.0);
        assert_eq!(merged.get(3, 0), 20.0);
        assert_eq!(merged.get(0, 3), 10.0);
        assert_eq!(merged.get(3, 3), 20.0);
    }

    #[test]
    fn boxes_intersect_only_when_their_areas_overlap() {
        let a = BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 10.0,
            max_n: 10.0,
        };
        let overlap = BoundingBox {
            min_e: 9.0,
            min_n: 9.0,
            max_e: 11.0,
            max_n: 11.0,
        };
        let touches = BoundingBox {
            min_e: 10.0,
            min_n: 2.0,
            max_e: 12.0,
            max_n: 8.0,
        };
        let east = BoundingBox {
            min_e: 11.0,
            min_n: 2.0,
            max_e: 12.0,
            max_n: 8.0,
        };
        let north = BoundingBox {
            min_e: 2.0,
            min_n: 11.0,
            max_e: 8.0,
            max_n: 12.0,
        };

        assert!(boxes_intersect(&a, &overlap));
        assert!(!boxes_intersect(&a, &touches));
        assert!(!boxes_intersect(&a, &east));
        assert!(!boxes_intersect(&a, &north));
    }

    #[test]
    fn boxes_that_touch_on_the_west_or_south_side_do_not_intersect() {
        let a = BoundingBox {
            min_e: 10.0,
            min_n: 10.0,
            max_e: 20.0,
            max_n: 20.0,
        };
        let west = BoundingBox {
            min_e: 0.0,
            min_n: 12.0,
            max_e: 10.0,
            max_n: 18.0,
        };
        let south = BoundingBox {
            min_e: 12.0,
            min_n: 0.0,
            max_e: 18.0,
            max_n: 10.0,
        };
        let north = BoundingBox {
            min_e: 12.0,
            min_n: 20.0,
            max_e: 18.0,
            max_n: 30.0,
        };
        assert!(!boxes_intersect(&a, &west));
        assert!(!boxes_intersect(&a, &south));
        assert!(!boxes_intersect(&a, &north));
    }

    #[test]
    fn fine_tiles_of_coarser_maps_land_on_the_right_cells_of_later_pieces() {
        let wide = |pixel_size: f64, width: u32, height: u32| GridSpec {
            west: 0.0,
            north: f64::from(height) * pixel_size,
            pixel_size,
            width,
            height,
        };
        let map = Raster::filled(wide(2.0, 1001, 1), 5.0);
        let fine = Raster::filled(wide(4.0, 501, 1), 20.0);
        let (merged, fine_cells) = merge_fine(&map, &fine);
        assert_eq!(merged.get(1000, 0), 20.0);
        assert_eq!(fine_cells, 1001);

        let tall_map = Raster::filled(wide(2.0, 1, 1001), 5.0);
        let tall_fine = Raster::filled(wide(4.0, 1, 501), 20.0);
        let (merged, fine_cells) = merge_fine(&tall_map, &tall_fine);
        assert_eq!(merged.get(0, 1000), 20.0);
        assert_eq!(fine_cells, 1001);
    }

    #[test]
    fn fine_tiles_are_placed_in_later_grid_pieces() {
        let map = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 1.0,
                pixel_size: 1.0,
                width: 1001,
                height: 1,
            },
            5.0,
        );
        let fine = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 1.0,
                pixel_size: 2.0,
                width: 501,
                height: 1,
            },
            20.0,
        );

        let (merged, fine_cells) = merge_fine(&map, &fine);

        assert_eq!(merged.get(1000, 0), 20.0);
        assert_eq!(fine_cells, 1001);

        let tall_map = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 1001.0,
                pixel_size: 1.0,
                width: 1,
                height: 1001,
            },
            5.0,
        );
        let tall_fine = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 1001.0,
                pixel_size: 2.0,
                width: 1,
                height: 501,
            },
            20.0,
        );
        let (merged, fine_cells) = merge_fine(&tall_map, &tall_fine);
        assert_eq!(merged.get(0, 1000), 20.0);
        assert_eq!(fine_cells, 1001);
    }

    /// A float ASCII answer of the WCS, in its MIME wrapper, rows from the north.
    fn asc(
        west: f64,
        south: f64,
        cols: usize,
        rows: usize,
        z: impl Fn(f64, f64) -> f64,
    ) -> Vec<u8> {
        let mut out = String::from(
            "\r\n--wcs\r\nContent-Type: application/asc\r\nContent-ID: coverage/out.asc\r\n\r\n",
        );
        out += &format!(
            "ncols {cols}\nnrows {rows}\nxllcorner {west}\nyllcorner {south}\ncellsize 5\nNODATA_value -9999\n"
        );
        for row in 0..rows {
            let n = south + (rows - row) as f64 * 5.0 - 2.5;
            let line: Vec<String> = (0..cols)
                .map(|col| format!("{:.3}", z(west + col as f64 * 5.0 + 2.5, n)))
                .collect();
            out += &line.join(" ");
            out += "\n";
        }
        out += "\r\n--wcs--\r\n";
        out.into_bytes()
    }

    /// The numbers of `subset=x(a,b)` or `subset=y(a,b)` in a request.
    fn subset(url: &str, axis: &str) -> (f64, f64) {
        let start = url.find(&format!("subset={axis}(")).unwrap() + 9;
        let inner = &url[start..url[start..].find(')').unwrap() + start];
        let (a, b) = inner.split_once(',').unwrap();
        (a.parse().unwrap(), b.parse().unwrap())
    }

    /// The WCS: answers every request with the heights `z(e, n)` of the area it names.
    struct Wcs<F: Fn(f64, f64) -> f64> {
        z: F,
        log: RefCell<Vec<String>>,
    }

    impl<F: Fn(f64, f64) -> f64> Wcs<F> {
        fn new(z: F) -> Self {
            Self {
                z,
                log: RefCell::new(Vec::new()),
            }
        }
    }

    impl<F: Fn(f64, f64) -> f64> Fetcher for Wcs<F> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.log.borrow_mut().push(url.to_string());
            assert!(url.starts_with(WCS_URL), "{url}");
            let (x0, x1) = subset(url, "x");
            let (y0, y1) = subset(url, "y");
            if [x0, x1, y0, y1].iter().any(|v| v % 5.0 != 0.0) {
                // As the real service: a box off the 5 m grid gets stretched cells.
                return Ok(b"\r\n--wcs\r\nContent-Type: application/asc\r\n\r\n\
                    ncols 1\nnrows 1\nxllcorner 0\nyllcorner 0\ndx 4.98\ndy 4.99\n1.0\n\r\n--wcs--\r\n"
                    .to_vec());
            }
            Ok(asc(
                x0,
                y0,
                ((x1 - x0) / 5.0).ceil() as usize,
                ((y1 - y0) / 5.0).ceil() as usize,
                &self.z,
            ))
        }
    }

    fn ramp(e: f64, n: f64) -> f64 {
        0.01 * (e - 400_000.0) + 0.02 * (n - 4_500_000.0)
    }

    /// Madrid, zone 30.
    const E: f64 = 440_000.0;
    const N: f64 = 4_474_000.0;

    fn area() -> BoundingBox {
        BoundingBox {
            min_e: E,
            min_n: N,
            max_e: E + 40.0,
            max_n: N + 40.0,
        }
    }

    #[test]
    fn the_request_names_the_5_m_coverage_the_ascii_format_and_the_box() {
        let url = terrain_url(
            &BoundingBox {
                min_e: 406_000.0,
                min_n: 4_531_000.0,
                max_e: 406_200.0,
                max_n: 4_531_200.0,
            },
            Crs::Utm30,
        );
        assert_eq!(
            url,
            "https://servicios.idee.es/wcs-inspire/mdt?service=WCS&version=2.0.1\
             &request=GetCoverage&coverageId=Elevacion25830_5&format=application/asc\
             &subset=x(406000,406200)&subset=y(4531000,4531200)"
        );
        let odd = terrain_url(
            &BoundingBox {
                min_e: 405_999.4,
                min_n: 4_530_999.5,
                max_e: 406_200.2,
                max_n: 4_531_200.0,
            },
            Crs::Utm30,
        );
        // The service answers `dx`/`dy` instead of `cellsize` for a box off its 5 m grid (Madrid,
        // 2026-12-07), so the box grows to whole cells.
        assert!(
            odd.contains("subset=x(405995,406205)&subset=y(4530995,4531200)"),
            "{odd}"
        );
    }

    /// The Canary Islands: the coverage in REGCAN95 / UTM 28 (EPSG:4083), whose metres are those
    /// of a map in EPSG:25828 (Santa Cruz de Tenerife, probe of 2026-12-07).
    #[test]
    fn the_request_in_zone_28_names_the_4083_coverage_and_the_box_as_it_is() {
        let url = terrain_url(
            &BoundingBox {
                min_e: 377_000.0,
                min_n: 3_149_500.0,
                max_e: 377_500.0,
                max_n: 3_150_000.0,
            },
            Crs::Utm28,
        );
        assert_eq!(
            url,
            "https://servicios.idee.es/wcs-inspire/mdt?service=WCS&version=2.0.1\
             &request=GetCoverage&coverageId=Elevacion4083_5&format=application/asc\
             &subset=x(377000,377500)&subset=y(3149500,3150000)"
        );
        for crs in [Crs::Utm29, Crs::Utm30, Crs::Utm31] {
            assert_eq!(native(crs), (Crs::Utm30, "Elevacion25830_5"), "{crs:?}");
        }
        assert_eq!(native(Crs::Utm28), (Crs::Utm28, "Elevacion4083_5"));
    }

    /// The header of the Canary answer has no `NODATA_value` line and gives the sea as 0.000
    /// (probe of 2026-12-07): the sea stays a height of 0 m, as the coast is.
    #[test]
    fn an_answer_without_a_no_data_line_keeps_the_sea_at_0_m() {
        let text = String::from_utf8(asc(377_000.0, 3_149_500.0, 3, 1, |e, _| {
            if e < 377_005.0 { 0.0 } else { 12.5 }
        }))
        .unwrap()
        .replace("NODATA_value -9999\n", "")
        // The answer goes on with two parts after the grid: the statistics and the projection.
        .replace(
            "\r\n--wcs--\r\n",
            "\r\n--wcs\r\nContent-Type: application/octet-stream\r\n\
             Content-ID: coverage/out.asc.aux.xml\r\n\r\n<PAMDataset>\n</PAMDataset>\n\
             \r\n--wcs\r\nContent-Type: application/octet-stream\r\n\
             Content-ID: coverage/out.prj\r\n\r\nPROJCS[\"REGCAN95_UTM_zone_28N\"]\
             \r\n--wcs--\r\n",
        );
        assert!(!text.contains("NODATA"));
        let raster = decode_asc(text.as_bytes()).unwrap();
        assert_eq!(raster.get(0, 0), 0.0);
        assert_eq!(raster.get(1, 0), 12.5);
        assert_eq!(raster.grid.west, 377_000.0);
    }

    /// A map in zone 28 asks in its own metres, with no reprojection, and the heights stay where
    /// they are.
    #[test]
    fn a_map_in_zone_28_asks_the_4083_coverage_in_its_own_metres() {
        let bbox = BoundingBox {
            min_e: 377_000.0,
            min_n: 3_149_500.0,
            max_e: 377_060.0,
            max_n: 3_149_540.0,
        };
        // Heights of a slope above the harbour, well above the -9000 of no data.
        let slope = |e: f64, n: f64| 0.01 * (e - 377_000.0) + 0.02 * (n - 3_149_000.0);
        let wcs = Wcs::new(slope);
        let heights = read_terrain(&wcs, &bbox, Crs::Utm28).unwrap();
        let log = wcs.log.borrow();
        assert_eq!(log.len(), 1, "{log:?}");
        assert!(log[0].contains("coverageId=Elevacion4083_5&"), "{}", log[0]);
        // The box of the map with the margin of the interpolation, nothing moved.
        assert_eq!(subset(&log[0], "x"), (376_990.0, 377_070.0));
        assert_eq!(subset(&log[0], "y"), (3_149_490.0, 3_149_550.0));
        assert_eq!((heights.grid.width, heights.grid.height), (60, 40));
        for (x, y) in [(0u32, 0u32), (30, 20), (59, 39)] {
            let want = slope(
                bbox.min_e + f64::from(x) + 0.5,
                bbox.max_n - f64::from(y) - 0.5,
            );
            let got = f64::from(heights.get(x, y));
            assert!((got - want).abs() < 0.01, "{x} {y}: {got} {want}");
        }
    }

    #[test]
    fn an_ascii_answer_loses_its_wrapper_and_reads_its_rows_from_the_north() {
        let body = asc(1000.0, 2000.0, 3, 2, |e, n| e / 10.0 + n);
        let raster = decode_asc(&body).unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (3, 2));
        assert_eq!(raster.grid.pixel_size, 5.0);
        assert_eq!((raster.grid.west, raster.grid.north), (1000.0, 2010.0));
        // The first row is the north one: its centre lies at 2007.5.
        assert!((raster.get(0, 0) - (1002.5 / 10.0 + 2007.5)).abs() < 1e-3);
        assert!((raster.get(2, 1) - (1012.5 / 10.0 + 2002.5)).abs() < 1e-3);
    }

    #[test]
    fn the_no_data_value_becomes_nan() {
        let mut text = String::from_utf8(asc(0.0, 0.0, 2, 1, |_, _| 7.0)).unwrap();
        text = text.replace("7.000 7.000", "7.000 -9999");
        let raster = decode_asc(text.as_bytes()).unwrap();
        assert_eq!(raster.get(0, 0), 7.0);
        assert!(raster.get(1, 0).is_nan());
    }

    /// A declared no-data value other than -9999 and a -9999 without it both become `NaN`; catches
    /// `&&` turned into `||` and `-` turned into `+` or `/` in the no-data test of `decode_asc`.
    #[test]
    fn any_declared_no_data_value_and_minus_9999_become_nan() {
        let mut text = String::from_utf8(asc(0.0, 0.0, 3, 1, |_, _| 7.0)).unwrap();
        text = text
            .replace("NODATA_value -9999", "NODATA_value -1")
            .replace("7.000 7.000 7.000", "7.000 -1 -9999");
        let raster = decode_asc(text.as_bytes()).unwrap();
        assert_eq!(raster.get(0, 0), 7.0);
        assert!(raster.get(1, 0).is_nan(), "{}", raster.get(1, 0));
        assert!(raster.get(2, 0).is_nan(), "{}", raster.get(2, 0));
    }

    /// -9000 itself is no data, and so is a height that lies exactly 1e-6 from the declared value
    /// (0 against -0.000001); catches `>` turned into `>=` twice in the no-data test of
    /// `decode_asc`.
    #[test]
    fn the_bounds_of_no_data_count_as_no_data() {
        let mut text = String::from_utf8(asc(0.0, 0.0, 3, 1, |_, _| 7.0)).unwrap();
        text = text
            .replace("NODATA_value -9999", "NODATA_value -0.000001")
            .replace("7.000 7.000 7.000", "7.000 -9000 0");
        let raster = decode_asc(text.as_bytes()).unwrap();
        assert_eq!(raster.get(0, 0), 7.0);
        assert!(raster.get(1, 0).is_nan(), "{}", raster.get(1, 0));
        assert!(raster.get(2, 0).is_nan(), "{}", raster.get(2, 0));
    }

    /// An HTML page instead of heights is the answer of the service, not a grid without a header;
    /// catches `||` turned into `&&` in `decode_asc`.
    #[test]
    fn a_page_of_markup_is_named_as_the_answer_of_the_service() {
        let error = decode_asc(b"<html><body>Service unavailable</body></html>").unwrap_err();
        assert!(error.starts_with("the service answered: "), "{error}");
        assert!(error.contains("Service unavailable"), "{error}");
    }

    /// The text of an `ExceptionReport` alone, not the whole report; catches the deleted `!` in
    /// `service_text`.
    #[test]
    fn the_text_of_an_exception_report_stands_alone() {
        let xml = "<ows:ExceptionReport><ows:Exception><ows:ExceptionText> Coverage X not found \
                   </ows:ExceptionText></ows:Exception></ows:ExceptionReport>";
        assert_eq!(service_text(xml), "Coverage X not found");
        // An empty text names the start of the answer instead.
        let empty =
            "<ows:ExceptionReport><ows:ExceptionText></ows:ExceptionText></ows:ExceptionReport>";
        assert_eq!(service_text(empty), one_line(empty, 200));
    }

    /// Pieces of a grid of 2 m cells: their corners in metres and the cut last row and column;
    /// catches `*` turned into `/` and `-` turned into `+` in `pieces_of`.
    #[test]
    fn the_pieces_of_a_coarse_grid_lie_at_their_corners_and_the_last_ones_are_cut() {
        let grid = GridSpec {
            west: 1000.0,
            north: 9000.0,
            pixel_size: 2.0,
            width: 2500,
            height: 1500,
        };
        let pieces = pieces_of(&grid);
        let got: Vec<(f64, f64, u32, u32)> = pieces
            .iter()
            .map(|p| (p.west, p.north, p.width, p.height))
            .collect();
        assert_eq!(
            got,
            [
                (1000.0, 9000.0, 1000, 1000),
                (3000.0, 9000.0, 1000, 1000),
                (5000.0, 9000.0, 500, 1000),
                (1000.0, 7000.0, 1000, 500),
                (3000.0, 7000.0, 1000, 500),
                (5000.0, 7000.0, 500, 500),
            ]
        );
        assert!(pieces.iter().all(|p| p.pixel_size == 2.0));
    }

    /// A ramp laid on a grid of 2 m cells is read at the centres of those cells; catches `*`
    /// turned into `/` in `lay_on`.
    #[test]
    fn a_ramp_laid_on_a_coarse_piece_is_read_at_the_centres_of_its_cells() {
        let native = decode_asc(&asc(E - 20.0, N - 20.0, 16, 16, ramp)).unwrap();
        let piece = GridSpec {
            west: E,
            north: N + 40.0,
            pixel_size: 2.0,
            width: 20,
            height: 20,
        };
        let laid = lay_on(&native, piece, Crs::Utm30);
        for (x, y) in [(0u32, 0u32), (19, 19), (7, 12)] {
            let want = ramp(
                E + (f64::from(x) + 0.5) * 2.0,
                N + 40.0 - (f64::from(y) + 0.5) * 2.0,
            );
            let got = f64::from(laid.get(x, y));
            assert!((got - want).abs() < 0.01, "{x} {y}: {got} {want}");
        }
    }

    #[test]
    fn a_row_count_that_does_not_match_is_an_error() {
        let body = String::from_utf8(asc(0.0, 0.0, 2, 3, |_, _| 7.0)).unwrap();
        let short = body.replace("nrows 3", "nrows 4");
        assert!(decode_asc(short.as_bytes()).unwrap_err().contains("rows"));
        let narrow = body.replacen("7.000 7.000", "7.000", 1);
        assert!(decode_asc(narrow.as_bytes()).is_err());
    }

    #[test]
    fn an_exception_report_is_an_error_with_the_text_of_the_service() {
        let xml = br#"<?xml version="1.0"?><ows:ExceptionReport xmlns:ows="http://www.opengis.net/ows/2.0"><ows:Exception exceptionCode="NoSuchCoverage"><ows:ExceptionText>Coverage Elevacion25830_7 not found</ows:ExceptionText></ows:Exception></ows:ExceptionReport>"#;
        let error = decode_asc(xml).unwrap_err();
        assert!(
            error.contains("Coverage Elevacion25830_7 not found"),
            "{error}"
        );
        let fetcher = Wcs::new(|_, _| 0.0);
        let _ = fetcher;
        let served = freemapper_adapter_api::testing::MapFetcher::default();
        served.insert_prefix(WCS_URL, xml.to_vec());
        let error = read_terrain(&served, &area(), Crs::Utm30)
            .unwrap_err()
            .to_string();
        assert!(error.contains("not found"), "{error}");
    }

    #[test]
    fn the_terrain_lies_on_the_1_m_grid_of_the_map() {
        let wcs = Wcs::new(ramp);
        let heights = read_terrain(&wcs, &area(), Crs::Utm30).unwrap();
        assert_eq!(heights.grid, GridSpec::covering(&area(), 1.0));
        assert_eq!((heights.grid.width, heights.grid.height), (40, 40));
        assert!(heights.data.iter().all(|z| z.is_finite()));
        // A ramp stays a ramp, also between the 5 m cells: pixel (7, 3), centre (E+7.5, N+36.5).
        let want = ramp(E + 7.5, N + 40.0 - 3.5);
        assert!(
            (f64::from(heights.get(7, 3)) - want).abs() < 0.01,
            "{}",
            heights.get(7, 3)
        );
        let want = ramp(E + 39.5, N + 0.5);
        assert!((f64::from(heights.get(39, 39)) - want).abs() < 0.01);
    }

    #[test]
    fn a_map_in_zone_29_or_31_asks_the_25830_coverage_and_keeps_the_ramp_in_place() {
        for (crs, lat, lon) in [(Crs::Utm29, 43.37, -8.40), (Crs::Utm31, 41.39, 2.17)] {
            let origin = crs.forward(LatLon { lat, lon });
            let bbox = BoundingBox {
                min_e: origin.easting.floor(),
                min_n: origin.northing.floor(),
                max_e: origin.easting.floor() + 60.0,
                max_n: origin.northing.floor() + 40.0,
            };
            let wcs = Wcs::new(ramp);
            let heights = read_terrain(&wcs, &bbox, crs).unwrap();
            assert!(!wcs.log.borrow().is_empty());
            // The request lies in zone 30 coordinates, not in those of the map.
            let (x0, _) = subset(&wcs.log.borrow()[0], "x");
            assert!((x0 - bbox.min_e).abs() > 10_000.0, "{x0}");
            for (x, y) in [(0u32, 0u32), (30, 20), (59, 39), (12, 33)] {
                let at = ProjectedPoint {
                    easting: bbox.min_e + f64::from(x) + 0.5,
                    northing: bbox.max_n - f64::from(y) - 0.5,
                };
                let there = Crs::Utm30.reproject(crs, at).unwrap();
                let want = ramp(there.easting, there.northing);
                let got = f64::from(heights.get(x, y));
                assert!((got - want).abs() < 0.02, "{crs:?} {x} {y}: {got} {want}");
            }
        }
    }

    #[test]
    fn a_wide_area_is_cut_into_pieces_of_at_most_1000_cells_a_side() {
        let wide = BoundingBox {
            min_e: E,
            min_n: N,
            max_e: E + 2500.0,
            max_n: N + 1200.0,
        };
        let wcs = Wcs::new(ramp);
        let heights = read_terrain(&wcs, &wide, Crs::Utm30).unwrap();
        assert_eq!((heights.grid.width, heights.grid.height), (2500, 1200));
        // 3 × 2 pieces; none asks for more than 1000 m plus the margin of the interpolation.
        let log = wcs.log.borrow();
        assert_eq!(log.len(), 6, "{log:?}");
        for url in log.iter() {
            let (x0, x1) = subset(url, "x");
            let (y0, y1) = subset(url, "y");
            assert!(x1 - x0 <= 1030.0 && y1 - y0 <= 1030.0, "{url}");
        }
        assert!(heights.data.iter().all(|z| z.is_finite()));
        let want = ramp(E + 1500.5, N + 1200.0 - 700.5);
        assert!((f64::from(heights.get(1500, 700)) - want).abs() < 0.01);
    }

    #[test]
    fn an_area_without_any_height_is_refused_and_the_error_names_spain() {
        let wcs = Wcs::new(|_, _| -9999.0);
        let error = read_terrain(&wcs, &area(), Crs::Utm30)
            .unwrap_err()
            .to_string();
        assert!(error.contains("Spain"), "{error}");
        assert!(error.contains("Canary Islands"), "{error}");
    }

    struct TestProject {
        dir: PathBuf,
        tiles: Vec<TileRecord>,
        ndsm_tiles: Vec<NdsmRecord>,
        orthophoto: Option<WmsRecord>,
        terrain: Option<WcsRecord>,
        surface: Option<WcsRecord>,
    }

    impl RasterProject for TestProject {
        fn records(&mut self) -> RasterRecords<'_> {
            RasterRecords {
                tiles: &mut self.tiles,
                ndsm_tiles: &mut self.ndsm_tiles,
                orthophoto: &mut self.orthophoto,
                terrain: &mut self.terrain,
                surface: &mut self.surface,
            }
        }
        fn save(&mut self) -> Result<(), AdapterError> {
            Ok(())
        }
        fn dir(&self) -> &Path {
            &self.dir
        }
        fn region_bbox(&self) -> RegionBox {
            RegionBox::utm33(area())
        }
        fn crs(&self) -> Crs {
            Crs::Utm30
        }
    }

    fn fresh(dir: &Path) -> TestProject {
        TestProject {
            dir: dir.to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        }
    }

    fn ortho_service(crs: Crs) -> WmsService {
        WmsService {
            url: Cow::Borrowed(WMS_URL),
            layer: Cow::Borrowed(ORTHOPHOTO_LAYER),
            crs,
            extra: Cow::Borrowed(""),
            max_px: 2000,
        }
    }

    /// The WCS and the WMS in one: JPEGs for the orthophoto, heights for the terrain.
    struct Ign {
        wcs: Wcs<fn(f64, f64) -> f64>,
        log: RefCell<Vec<String>>,
        listing: Listing,
    }

    /// What the file list of the CNIG answers.
    #[derive(Clone, Copy)]
    enum Listing {
        Files,
        /// A page with status 200 that names no file.
        Empty,
        Down,
    }

    const MDT_TILE: &str = "MDT02-ETRS89-HU30-0276-2-COB2.TIF";
    const MDS_TILE: &str = "MDS02-ETRS89-HU30-0276-2-COB2.TIF";

    /// A row of the file list, as the CNIG writes it.
    fn row(name: &str, id: &str) -> String {
        format!(
            r#"<tr><td data-th="Nombre"><div>{name}</div></td><td data-th="Tamaño&nbsp;(MB)"><div>10.5</div></td><td><a href="./detalleArchivo?sec={id}">Detalles</a></td></tr>"#
        )
    }

    impl Ign {
        fn new() -> Self {
            Self {
                wcs: Wcs::new(ramp),
                log: RefCell::new(Vec::new()),
                listing: Listing::Files,
            }
        }
    }

    impl Fetcher for Ign {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.log.borrow_mut().push(url.to_string());
            if url.starts_with(WCS_URL) {
                return self.wcs.get(url);
            }
            assert!(url.starts_with(WMS_URL), "{url}");
            let width: u32 = url
                .split("WIDTH=")
                .nth(1)
                .unwrap()
                .split('&')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let height: u32 = url
                .split("HEIGHT=")
                .nth(1)
                .unwrap()
                .split('&')
                .next()
                .unwrap()
                .parse()
                .unwrap();
            let mut jpeg = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(width, height, image::Rgb([255, 255, 255]))
                .write_to(&mut jpeg, image::ImageFormat::Jpeg)
                .unwrap();
            Ok(jpeg.into_inner())
        }
        fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>, FetchError> {
            self.log.borrow_mut().push(format!("POST {url}"));
            let product = fields
                .iter()
                .find(|field| field.0 == "codSerie")
                .map(|field| field.1)
                .unwrap_or("");
            match self.listing {
                Listing::Files => {}
                Listing::Empty => return Ok(b"<html><body>Mantenimiento</body></html>".to_vec()),
                Listing::Down => {
                    return Err(FetchError::Http {
                        url: url.to_owned(),
                        message: "status 503".to_owned(),
                    });
                }
            }
            Ok(match product {
                "MDT02" => row(MDT_TILE, "11587258").into_bytes(),
                "MDS02" => row(MDS_TILE, "11587259").into_bytes(),
                _ => Vec::new(),
            })
        }
    }

    /// Puts a 2 m tile of one height over `grid` into `folder`.
    fn put_tile(folder: &Path, name: &str, grid: GridSpec, z: f32) {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(
            folder.join(name),
            encode_float_geotiff(&Raster::filled(grid, z)).unwrap(),
        )
        .unwrap();
    }

    fn cache_folder(project: &TestProject, product: &str) -> PathBuf {
        project.dir.join("cache/spain").join(product)
    }

    fn whole_area() -> GridSpec {
        GridSpec::covering(&area().buffered(4.0), 2.0)
    }

    fn ids(notes: &[Note]) -> Vec<&str> {
        notes.iter().map(Note::id).collect()
    }

    /// The heights of a stored model at the west and the east end of its tenth row.
    fn ends(project: &TestProject, relative: &str) -> (f32, f32) {
        let file = std::fs::File::open(project.dir.join(relative)).unwrap();
        let mut decoder = tiff::decoder::Decoder::new(file).unwrap();
        let width = decoder.dimensions().unwrap().0 as usize;
        let tiff::decoder::DecodingResult::F32(values) = decoder.read_image().unwrap() else {
            panic!("expected a stored Float32 model");
        };
        (values[10 * width + 1], values[11 * width - 2])
    }

    fn run(
        fetcher: &dyn Fetcher,
        project: &mut TestProject,
        mode: FetchMode,
    ) -> Result<Vec<Note>, AdapterError> {
        run_with_skip_surface(fetcher, project, mode, false)
    }

    fn run_with_skip_surface(
        fetcher: &dyn Fetcher,
        project: &mut TestProject,
        mode: FetchMode,
        skip_surface: bool,
    ) -> Result<Vec<Note>, AdapterError> {
        let dir = project.dir.clone();
        let regions = Registry::default();
        let cache = CacheDir::new(dir.join("cache"));
        let mut notes = Vec::new();
        let mut progress = |note: Note| notes.push(note);
        let mut env = AdapterEnv {
            fetcher,
            regions: &regions,
            cache: &cache,
            mode,
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            skip_surface,
            progress: &mut progress,
        };
        IgnRasters::new().fetch(&mut env, project, &area())?;
        Ok(notes)
    }

    #[test]
    fn a_surface_model_is_kept_when_the_caller_skips_it_and_the_record_covers_the_map() {
        let ign = Ign::new();
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        project.surface = Some(WcsRecord {
            source: Some("existing source".to_owned()),
            fetched: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            bbox: stored_bbox(&area()),
            date: None,
        });
        let surface_path = scratch.path().join(SURFACE_RELPATH);
        std::fs::create_dir_all(surface_path.parent().unwrap()).unwrap();
        std::fs::write(&surface_path, b"preserved surface").unwrap();

        run_with_skip_surface(&ign, &mut project, FetchMode::Online, true).unwrap();

        assert_eq!(
            project.surface.as_ref().unwrap().source.as_deref(),
            Some("existing source")
        );
        assert_eq!(std::fs::read(surface_path).unwrap(), b"preserved surface");
    }

    #[test]
    fn a_surface_model_is_removed_when_the_caller_does_not_skip_it_and_no_surface_is_available() {
        let ign = Ign::new();
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        project.surface = Some(WcsRecord {
            source: Some("existing source".to_owned()),
            fetched: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            bbox: stored_bbox(&area()),
            date: None,
        });
        let surface_path = scratch.path().join(SURFACE_RELPATH);
        std::fs::create_dir_all(surface_path.parent().unwrap()).unwrap();
        std::fs::write(&surface_path, b"stale surface").unwrap();

        run_with_skip_surface(&ign, &mut project, FetchMode::Online, false).unwrap();

        assert!(project.surface.is_none());
        assert!(!surface_path.exists());
    }

    #[test]
    fn a_fetch_stores_the_terrain_and_the_orthophoto_and_warns_once_of_the_5_m_source() {
        let ign = Ign::new();
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let notes = run(&ign, &mut project, FetchMode::Online).unwrap();
        assert!(scratch.path().join("data/dgm1.tif").is_file());
        assert!(project.terrain.is_some() && project.orthophoto.is_some());
        // No surface model: nothing stored, its file is on the list.
        assert!(project.surface.is_none());
        assert!(!scratch.path().join("data/dom1.tif").exists());
        let warnings: Vec<&str> = notes
            .iter()
            .map(Note::id)
            .filter(|k| k.starts_with("warning-"))
            .collect();
        assert_eq!(
            warnings,
            ["warning-cnig-manual-tiles", "warning-terrain-coarse-source"],
            "{notes:?}"
        );
        // The orthophoto is asked in the zone of the map.
        assert!(ign.log.borrow().iter().any(|u| u.starts_with(WMS_URL)
            && u.contains("CRS=EPSG:25830&")
            && u.contains("LAYERS=OI.OrthoimageCoverage&")),);
    }

    #[test]
    fn a_map_uses_coarse_terrain_until_the_cnig_files_cover_its_area() {
        struct Catalogue(Ign);

        impl Fetcher for Catalogue {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                self.0.get(url)
            }

            fn post_form(&self, url: &str, fields: &[(&str, &str)]) -> Result<Vec<u8>, FetchError> {
                assert!(url.ends_with("/archivosTotalesSerieVisor"));
                let product = fields.iter().find(|field| field.0 == "codSerie").unwrap().1;
                let geometry = fields
                    .iter()
                    .find(|field| field.0 == "coordenadas")
                    .unwrap()
                    .1;
                let value: serde_json::Value = serde_json::from_str(geometry).unwrap();
                assert_eq!(value["features"][0]["geometry"]["type"], "Polygon");
                Ok(match product {
                    "MDT02" => include_bytes!("../tests/fixtures/mdt02-catalogue.html").to_vec(),
                    "MDS02" => include_bytes!("../tests/fixtures/mds02-catalogue.html").to_vec(),
                    _ => panic!("unexpected product {product}"),
                })
            }
        }

        let service = Catalogue(Ign::new());
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let cache = CacheDir::new(scratch.path().join("cache"));
        let list = scratch.path().join(TERRAIN_TILES_MD);
        let notes = run(&service, &mut project, FetchMode::Online).unwrap();
        assert!(
            notes
                .iter()
                .any(|note| note.id() == "warning-terrain-coarse-source")
        );
        assert!(
            notes
                .iter()
                .any(|note| note.id() == "warning-cnig-manual-tiles")
        );
        // The coarse run reads the 5 m model and says nothing of MDT02.
        assert!(
            notes.iter().all(|note| !(note.id() == "progress-model-read"
                && format!("{note:?}").contains("CNIG MDT02"))),
            "{notes:?}"
        );
        let instructions = std::fs::read_to_string(&list).unwrap();
        assert!(instructions.contains("156.8 MB") && instructions.contains("sec=10409926"));
        let manual = IgnRasters::new()
            .manual_downloads(&service, &cache, &area(), Crs::Utm30)
            .unwrap();
        assert_eq!(manual.len(), 2);
        // The adapter answers the same behind the hosts it names, as the engine asks it.
        let spain = crate::spain::Spain::new(&[]);
        let held = freemapper_adapter_api::testing::held(&spain, &service);
        let adapter_manual = spain
            .rasters()
            .unwrap()
            .manual_downloads(&held, &cache, &area(), Crs::Utm30)
            .unwrap();
        assert_eq!(adapter_manual.len(), 2);
        assert_eq!(adapter_manual[0].folder.file_name().unwrap(), "mdt02");
        assert_eq!(adapter_manual[1].folder.file_name().unwrap(), "mds02");

        let grid = GridSpec::covering(&area().buffered(4.0), 2.0);
        let terrain = Raster::filled(grid, 110.0_f32);
        let surface = Raster::filled(grid, 114.0_f32);
        for ((file, raster), browser_name) in manual.iter().zip([terrain, surface]).zip([
            "MDT02-ETRS89-HU30-0483-1-COB2.tif",
            "MDS02_ETRS89_H30_PM-2_0483-1.tif",
        ]) {
            std::fs::create_dir_all(&file.folder).unwrap();
            std::fs::write(
                file.folder.join(browser_name),
                freemapper_sources::float_tiff::encode_float_geotiff(&raster).unwrap(),
            )
            .unwrap();
        }

        service.0.wcs.log.borrow_mut().clear();
        let notes = run(&service, &mut project, FetchMode::Online).unwrap();
        assert!(service.0.wcs.log.borrow().is_empty());
        assert!(!list.exists());
        assert!(notes.iter().all(|note| !note.id().starts_with("warning-")));
        // Manual heights alone are no second coverage tile under the map, and they are announced.
        assert!(
            notes
                .iter()
                .all(|note| note.id() != "progress-spain-second-coverage-used"),
            "{notes:?}"
        );
        assert!(
            notes.iter().any(|note| note.id() == "progress-model-read"
                && format!("{note:?}").contains("CNIG MDT02")),
            "{notes:?}"
        );
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(MDT02_LABEL)
        );
        assert_eq!(
            project.surface.as_ref().unwrap().source.as_deref(),
            Some(MDS02_LABEL)
        );
        for (relative, value) in [(TERRAIN_RELPATH, 110.0), (SURFACE_RELPATH, 114.0)] {
            let expected_path = scratch.path().join("expected.tif");
            let expected = Raster::filled(GridSpec::covering(&area(), 1.0), value);
            write_float_raster(&expected, scratch.path(), &expected_path, "test").unwrap();
            assert_eq!(
                std::fs::read(scratch.path().join(relative)).unwrap(),
                std::fs::read(expected_path).unwrap()
            );
        }
        let stored = StoredRasters {
            tiles: &[],
            ndsm_tiles: &[],
            orthophoto: project.orthophoto.as_ref(),
            terrain: project.terrain.as_ref(),
            surface: project.surface.as_ref(),
        };
        let inputs = IgnRasters::new().derive_inputs(
            &DeriveEnv {
                regions: &Registry::default(),
                cache: &cache,
            },
            &stored,
            &RasterArea {
                bbox: area(),
                region_bbox: RegionBox::utm33(area()),
            },
        );
        assert!(matches!(inputs.dsm, Some(Ok(HeightInput::Stored))));
        assert!(
            IgnRasters::new()
                .manual_downloads(&service, &cache, &area(), Crs::Utm30)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_manual_raster_samples_the_georeferenced_location_not_a_constant_value() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let bbox = area();
        let source_grid = GridSpec::covering(&bbox.buffered(4.0), 2.0);
        let mut source = Raster::filled(source_grid, 0.0_f32);
        for row in 0..source.grid.height {
            for col in 0..source.grid.width {
                let easting = source.grid.west + (f64::from(col) + 0.5) * 2.0;
                let northing = source.grid.north - (f64::from(row) + 0.5) * 2.0;
                source.set(
                    col,
                    row,
                    ((easting - source.grid.west) + (source.grid.north - northing)) as f32,
                );
            }
        }
        let folder = cache.provider_dir("spain").join(Product::Terrain.folder());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("MDT02-ETRS89-HU30-0483-1-COB2.TIF"),
            freemapper_sources::float_tiff::encode_float_geotiff(&source).unwrap(),
        )
        .unwrap();

        let tile = &manual::local_tiles(&cache, None, Product::Terrain)[0];
        let read = manual::read_tile(tile, &bbox, Crs::Utm30)
            .unwrap()
            .expect("the source covers the map");
        let mut output = Raster::filled(GridSpec::covering(&bbox, 1.0), f32::NAN);
        lay_tile(&mut output, &read, tile.crs, Crs::Utm30);
        let northwest = output.get(0, 0);
        let southeast = output.get(output.grid.width - 1, output.grid.height - 1);
        let expected = |col: u32, row: u32| {
            let easting = output.grid.west + (f64::from(col) + 0.5) * output.grid.pixel_size;
            let northing = output.grid.north - (f64::from(row) + 0.5) * output.grid.pixel_size;
            (easting - source.grid.west + source.grid.north - northing) as f32
        };
        assert!((northwest - expected(0, 0)).abs() < 0.1, "{northwest}");
        assert!(
            (southeast - expected(output.grid.width - 1, output.grid.height - 1)).abs() < 0.1,
            "{southeast}"
        );
        assert!(southeast > northwest + 50.0, "{northwest}, {southeast}");
    }

    #[test]
    fn a_manual_raster_rejects_pixels_that_are_not_two_metres() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let bbox = area();
        let source = Raster::filled(GridSpec::covering(&bbox.buffered(4.0), 2.02), 100.0_f32);
        let folder = cache.provider_dir("spain").join(Product::Terrain.folder());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("MDT02-ETRS89-HU30-0483-1-COB2.TIF"),
            freemapper_sources::float_tiff::encode_float_geotiff(&source).unwrap(),
        )
        .unwrap();

        let tile = &manual::local_tiles(&cache, None, Product::Terrain)[0];
        let error = manual::read_tile(tile, &bbox, Crs::Utm30).unwrap_err();
        assert!(error.contains("2.02 m pixels instead of 2 m"), "{error}");
        // The cache holds the sheets of every map: one elsewhere is no matter of this map.
        let elsewhere = BoundingBox {
            min_e: bbox.min_e + 5000.0,
            max_e: bbox.max_e + 5000.0,
            ..bbox
        };
        assert_eq!(
            manual::read_tile(tile, &elsewhere, Crs::Utm30)
                .unwrap()
                .map(|raster| raster.grid),
            None
        );
    }

    #[test]
    fn a_local_surface_tile_without_valid_heights_leaves_no_surface_model() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let directory = cache_folder(&project, "mds02");
        std::fs::create_dir_all(&directory).unwrap();
        let tile = Raster::filled(GridSpec::covering(&area().buffered(4.0), 2.0), f32::NAN);
        std::fs::write(
            directory.join("MDS02-ETRS89-HU30-0276-2-COB2.TIF"),
            encode_float_geotiff(&tile).unwrap(),
        )
        .unwrap();

        let notes = run(&Ign::new(), &mut project, FetchMode::Online).unwrap();

        assert!(
            notes
                .iter()
                .all(|note| note.id() != "warning-spain-second-coverage-file"),
            "{notes:?}"
        );
        assert!(project.surface.is_none());
        assert!(!project.dir.join(SURFACE_RELPATH).exists());
    }

    /// The tiles lie in the cache; that the file list does not answer, or answers without a file,
    /// must not cost the map its 2 m heights (GitLab issue 10).
    #[test]
    fn a_file_list_that_fails_or_names_nothing_keeps_the_heights_of_the_tiles_at_hand() {
        for listing in [Listing::Down, Listing::Empty] {
            let scratch = tempfile::tempdir().unwrap();
            let mut project = fresh(scratch.path());
            put_tile(
                &cache_folder(&project, "mdt02"),
                MDT_TILE,
                whole_area(),
                50.0,
            );
            put_tile(
                &cache_folder(&project, "mds02"),
                MDS_TILE,
                whole_area(),
                70.0,
            );
            let mut ign = Ign::new();
            run(&ign, &mut project, FetchMode::Online).unwrap();
            assert_eq!(ends(&project, TERRAIN_RELPATH), (50.0, 50.0));

            ign.listing = listing;
            let notes = run(&ign, &mut project, FetchMode::Online).unwrap();

            assert_eq!(ends(&project, TERRAIN_RELPATH), (50.0, 50.0));
            assert_eq!(ends(&project, SURFACE_RELPATH), (70.0, 70.0));
            for model in [TERRAIN_RELPATH, SURFACE_RELPATH] {
                assert_eq!(
                    stored_grid(&project.dir.join(model)),
                    Some(GridSpec::covering(&area(), 1.0))
                );
            }
            assert!(project.surface.is_some());
            assert!(ids(&notes).contains(&"warning-cnig-catalogue"), "{notes:?}");
        }
    }

    /// Without the tiles too (a cleared cache), what the project holds stays as long as nobody
    /// can say which files it should have.
    #[test]
    fn a_file_list_that_fails_keeps_the_stored_models_when_the_tiles_are_gone() {
        for listing in [Listing::Down, Listing::Empty] {
            let scratch = tempfile::tempdir().unwrap();
            let mut project = fresh(scratch.path());
            put_tile(
                &cache_folder(&project, "mdt02"),
                MDT_TILE,
                whole_area(),
                50.0,
            );
            put_tile(
                &cache_folder(&project, "mds02"),
                MDS_TILE,
                whole_area(),
                70.0,
            );
            let mut ign = Ign::new();
            run(&ign, &mut project, FetchMode::Online).unwrap();
            std::fs::remove_dir_all(scratch.path().join("cache/spain")).unwrap();

            ign.listing = listing;
            let notes = run(&ign, &mut project, FetchMode::Online).unwrap();

            assert_eq!(ends(&project, TERRAIN_RELPATH), (50.0, 50.0));
            assert_eq!(ends(&project, SURFACE_RELPATH), (70.0, 70.0));
            assert_eq!(
                project.terrain.as_ref().unwrap().source.as_deref(),
                Some(MDT02_LABEL)
            );
            assert!(project.surface.is_some());
            assert!(
                !ids(&notes).contains(&"warning-terrain-coarse-source"),
                "{notes:?}"
            );
        }
    }

    /// The sea: a cell without a height in either model is no cell the 5 m model filled.
    #[test]
    fn only_cells_the_coarse_model_has_a_height_for_count_as_filled() {
        let grid = GridSpec {
            west: 0.0,
            north: 1.0,
            pixel_size: 1.0,
            width: 3,
            height: 1,
        };
        let mut fine = Raster {
            grid,
            data: vec![1.0, f32::NAN, f32::NAN],
        };
        let coarse = Raster {
            grid,
            data: vec![9.0, 9.0, f32::NAN],
        };
        assert_eq!(fill_gaps(&mut fine, &coarse), 1);
        assert_eq!(fine.data[..2], [1.0, 9.0]);
        assert!(fine.data[2].is_nan());
    }

    /// One list, one folder: the cache. Tiles there serve where they lie, the 5 m model the rest.
    #[test]
    fn a_tile_in_the_cache_serves_its_part_and_one_list_names_the_files() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        std::fs::write(scratch.path().join("second-coverage-tiles.md"), "old").unwrap();
        let west_half = GridSpec {
            west: E - 20.0,
            north: N + 60.0,
            pixel_size: 2.0,
            width: 20,
            height: 40,
        };
        put_tile(&cache_folder(&project, "mdt02"), MDT_TILE, west_half, 50.0);

        let notes = run(&Ign::new(), &mut project, FetchMode::Online).unwrap();

        let (west, east) = ends(&project, TERRAIN_RELPATH);
        assert_eq!(west, 50.0);
        assert!(
            (f64::from(east) - ramp(E + 38.5, N + 29.5)).abs() < 0.1,
            "{east}"
        );
        // The warning names the share of the cells the tile did not give, and one tile did.
        let file = std::fs::File::open(project.dir.join(TERRAIN_RELPATH)).unwrap();
        let mut decoder = tiff::decoder::Decoder::new(file).unwrap();
        let tiff::decoder::DecodingResult::F32(values) = decoder.read_image().unwrap() else {
            panic!("expected a stored Float32 model");
        };
        let coarse = values.iter().filter(|z| **z != 50.0).count();
        let share = format!("\"{:.1}\"", coarse as f64 * 100.0 / values.len() as f64);
        let note = |id: &str| {
            let note = notes.iter().find(|note| note.id() == id);
            format!("{:?}", note.unwrap_or_else(|| panic!("{notes:?}")))
        };
        assert!(
            note("warning-spain-terrain-fallback").contains(&share),
            "{share}"
        );
        assert!(
            note("progress-spain-second-coverage-used").contains("(1)"),
            "{notes:?}"
        );
        let list = std::fs::read_to_string(scratch.path().join(TERRAIN_TILES_MD)).unwrap();
        assert!(
            list.contains(MDS_TILE) && !list.contains(MDT_TILE),
            "{list}"
        );
        // Windows writes the folder with its own separators.
        let folder: std::path::PathBuf = ["cache", "spain", "mds02"].iter().collect();
        assert!(list.contains(&folder.display().to_string()), "{list}");
        assert!(!scratch.path().join("second-coverage-tiles.md").exists());
    }

    /// The sea beside a tile: the 5 m model has nothing there either, so it filled nothing.
    #[test]
    fn a_gap_the_coarse_model_does_not_fill_is_no_share_of_it() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let west_half = GridSpec {
            west: E - 20.0,
            north: N + 60.0,
            pixel_size: 2.0,
            width: 20,
            height: 40,
        };
        put_tile(&cache_folder(&project, "mdt02"), MDT_TILE, west_half, 50.0);
        let mut ign = Ign::new();
        ign.wcs = Wcs::new(|e, _| if e < E + 10.0 { 40.0 } else { -9999.0 });

        let notes = run(&ign, &mut project, FetchMode::Online).unwrap();
        let (west, east) = ends(&project, TERRAIN_RELPATH);
        assert!(west == 50.0 && east.is_nan(), "{west} {east}");
        assert!(
            !ids(&notes).contains(&"warning-spain-terrain-fallback"),
            "{notes:?}"
        );
        assert!(
            ids(&notes).contains(&"warning-terrain-area-uncovered"),
            "{notes:?}"
        );
    }

    /// A stored 5 m terrain is nothing to keep: the service of the IGN gives it again.
    #[test]
    fn a_file_list_that_fails_does_not_keep_a_stored_5_m_terrain() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let mut ign = Ign::new();
        run(&ign, &mut project, FetchMode::Online).unwrap();
        let list = scratch.path().join(TERRAIN_TILES_MD);
        assert!(list.exists());
        ign.listing = Listing::Down;
        let notes = run(&ign, &mut project, FetchMode::Online).unwrap();
        assert!(
            ids(&notes).contains(&"warning-terrain-coarse-source"),
            "{notes:?}"
        );
        assert!(
            !ids(&notes).contains(&"warning-spain-terrain-kept"),
            "{notes:?}"
        );
        // The list of the run before still says what to download.
        assert!(list.exists());
    }

    /// Without room for the surface model neither its list is asked nor its tiles are read; the
    /// terrain is not touched by that.
    #[test]
    fn a_skipped_surface_leaves_the_terrain_to_its_tiles() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        put_tile(
            &cache_folder(&project, "mdt02"),
            MDT_TILE,
            whole_area(),
            50.0,
        );
        put_tile(
            &cache_folder(&project, "mds02"),
            MDS_TILE,
            whole_area(),
            70.0,
        );
        let ign = Ign::new();
        run_with_skip_surface(&ign, &mut project, FetchMode::Online, true).unwrap();
        assert_eq!(ends(&project, TERRAIN_RELPATH), (50.0, 50.0));
        assert!(project.surface.is_none());
        assert_eq!(
            ign.log
                .borrow()
                .iter()
                .filter(|u| u.starts_with("POST"))
                .count(),
            1
        );
    }

    /// A list of 0.36.0 and 0.37.0 named a folder in the project: files there still count.
    #[test]
    fn tiles_in_the_former_project_folder_still_serve_and_are_not_listed_as_missing() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let former = scratch.path().join("data/second-coverage");
        put_tile(&former.join("mdt02"), MDT_TILE, whole_area(), 50.0);
        put_tile(&former.join("mds02"), MDS_TILE, whole_area(), 70.0);

        let ign = Ign::new();
        run(&ign, &mut project, FetchMode::Online).unwrap();

        assert_eq!(ends(&project, TERRAIN_RELPATH), (50.0, 50.0));
        assert_eq!(ends(&project, SURFACE_RELPATH), (70.0, 70.0));
        assert!(!scratch.path().join(TERRAIN_TILES_MD).exists());
        assert!(
            ign.wcs.log.borrow().is_empty(),
            "the 5 m model is not needed"
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_is_named_and_the_other_heights_serve() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let folder = cache_folder(&project, "mdt02");
        put_tile(&folder, MDT_TILE, whole_area(), 50.0);
        std::fs::write(folder.join("MDT02-ETRS89-HU30-0276-4-COB2.TIF"), "<html>").unwrap();

        let notes = run(&Ign::new(), &mut project, FetchMode::Online).unwrap();

        assert_eq!(ends(&project, TERRAIN_RELPATH), (50.0, 50.0));
        assert!(
            notes
                .iter()
                .any(|note| note.id() == "warning-spain-second-coverage-file"
                    && format!("{note:?}").contains("0276-4")),
            "{notes:?}"
        );
    }

    #[test]
    fn the_orthophoto_is_asked_in_the_zone_of_the_map() {
        let grid = GridSpec::covering(&area(), ORTHOPHOTO_PIXEL_M);
        for (crs, code) in [
            (Crs::Utm28, "25828"),
            (Crs::Utm29, "25829"),
            (Crs::Utm30, "25830"),
            (Crs::Utm31, "25831"),
        ] {
            let (_, address) = pieces(&ortho_service(crs), &grid).remove(0);
            assert!(address.contains(&format!("&CRS=EPSG:{code}&")), "{address}");
        }
    }

    #[test]
    fn offline_keeps_the_stored_files_and_asks_for_nothing() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        run(&Ign::new(), &mut project, FetchMode::Online).unwrap();
        let offline = Ign::new();
        let notes = run(&offline, &mut project, FetchMode::Offline).unwrap();
        assert!(offline.log.borrow().is_empty());
        assert!(project.terrain.is_some());
        assert!(
            notes.iter().all(|n| !n.id().starts_with("warning-")),
            "{notes:?}"
        );
        // Without a stored model offline fails instead of asking.
        let mut empty = fresh(tempfile::tempdir().unwrap().path());
        assert!(run(&offline, &mut empty, FetchMode::Offline).is_err());
    }

    #[test]
    fn the_estimate_lists_the_terrain_and_the_orthophoto_by_area() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let bbox = BoundingBox {
            min_e: 400_000.0,
            min_n: 4_400_000.0,
            max_e: 402_000.0,
            max_n: 4_403_000.0,
        };
        let asked = EstimateArea {
            region_bbox: RegionBox::utm33(bbox),
            map_bbox: bbox,
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        };
        let items = IgnRasters::new().estimate(&asked, &EstimateEnv { cache: &cache });
        let parts: Vec<Part> = items.iter().map(|i| i.part).collect();
        assert_eq!(parts, [Part::Terrain, Part::Orthophoto]);
        assert!((items[1].megabytes - 39.6).abs() < 1e-9, "{items:?}");
        assert!(items[0].megabytes > 0.0 && items[0].megabytes < 10.0);
    }

    #[test]
    fn derive_reads_the_stored_terrain_and_image_and_expects_no_surface() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let regions = Registry::default();
        let stored = StoredRasters {
            tiles: &[],
            ndsm_tiles: &[],
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let inputs = IgnRasters::new().derive_inputs(
            &DeriveEnv {
                regions: &regions,
                cache: &cache,
            },
            &stored,
            &RasterArea {
                bbox: area(),
                region_bbox: RegionBox::utm33(area()),
            },
        );
        assert!(matches!(inputs.orthophoto, Ok(OrthophotoInput::Image)));
        assert!(matches!(inputs.dtm, Ok(HeightInput::Stored)));
        assert!(inputs.dsm.is_none());
        assert_eq!(IgnRasters::new().provider().id.as_str(), PROVIDER);
    }
}
