// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Estonia from the geoportal of the Land and Spatial Development Board: the
//! terrain model of 1 m (one tiled Float32 GeoTIFF of 12 to 20 MB of blocks per sheet of 5 km,
//! read by range), the surface model of 1 m (one file of about 4 MB per sheet of 1 km, kept in the
//! cache) and the orthophoto ([`crate::orthophoto`]). All are in L-EST97 and are warped onto the
//! UTM 35 grid of the map.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, write_cache_file};
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::{decode_float_tiff, require_stored};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    WMS_ORTHOPHOTO_RELPATH, Within, fetch_area_heights, fetch_orthophoto_with, write_heights,
};
use freemapper_sources::tiff_range::{read_blocks, read_layout};
use freemapper_sources::warp::sample_whole;

use crate::lest;
use crate::orthophoto;
use crate::sheets::{PORTAL_HOST, Product, file_url, sheet_5km, sheets_under};

/// The id of the provider.
pub const PROVIDER: &str = "maaamet";

/// The margin around the area read from the sheets, in metres, so that the warp has cells on every
/// side of the area's edge.
const MARGIN_M: f64 = 5.0;
/// MB of the blocks of the terrain model per km², with room for the blocks that reach beyond the
/// area (a block of 512 m holds about 0.55 MB).
const TERRAIN_MB_PER_KM2: f64 = 2.5;
/// MB of a sheet of 1 km of the surface model.
const SURFACE_SHEET_MB: f64 = 3.8;
/// MB of a sheet of 5 km of the orthophoto, the worst case (170 to 350 MB).
const ORTHOPHOTO_SHEET_MB: f64 = 260.0;

/// A model of the Board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Terrain,
    Surface,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "terrain model (Maa- ja Ruumiamet DTM 1 m)",
            Self::Surface => "surface model (Maa- ja Ruumiamet DSM 1 m)",
        }
    }
}

/// The error of a service that answered something else than asked.
pub(crate) fn refused(url: &str, message: impl Into<String>) -> FetchError {
    FetchError::Http {
        url: url.to_string(),
        message: message.into(),
    }
}

/// `bbox` (in `crs`) as a box in L-EST97 with a margin of 5 m; `None` when a point has no
/// position on the globe.
pub fn area_in_lest(crs: Crs, bbox: &BoundingBox) -> Option<BoundingBox> {
    // The edges of the box are straight in the map's system and curve a little in this one, so the
    // corners and the middles of the edges are projected.
    let mut points = Vec::new();
    for fe in [0.0, 0.5, 1.0] {
        for fn_ in [0.0, 0.5, 1.0] {
            points.push(lest::of_project(
                crs,
                bbox.min_e + fe * (bbox.max_e - bbox.min_e),
                bbox.min_n + fn_ * (bbox.max_n - bbox.min_n),
            )?);
        }
    }
    let extreme = |value: fn(&ProjectedPoint) -> f64, pick: fn(f64, f64) -> f64| {
        points.iter().map(value).reduce(pick)
    };
    Some(
        BoundingBox {
            min_e: extreme(|p| p.easting, f64::min)?,
            min_n: extreme(|p| p.northing, f64::min)?,
            max_e: extreme(|p| p.easting, f64::max)?,
            max_n: extreme(|p| p.northing, f64::max)?,
        }
        .buffered(MARGIN_M),
    )
}

/// The terrain heights under `area` (in L-EST97) on the whole metres of L-EST97; NaN where no
/// sheet has a height.
pub fn read_terrain(
    fetcher: &dyn Fetcher,
    area: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) -> Result<Raster<f32>, FetchError> {
    let mut window = Raster::filled(GridSpec::covering(area, 1.0), f32::NAN);
    for (sheet, ..) in sheets_under(area, 5) {
        let url = file_url(Product::Terrain, &sheet, &format!("{sheet}_dtm_1m.tif"));
        let layout = match read_layout(fetcher, &url) {
            Ok(Ok(layout)) => layout,
            // A web page: the portal has no such sheet (or is down).
            Ok(Err(why)) if why == "not a TIFF" => continue,
            Ok(Err(why)) => {
                return Err(refused(
                    &url,
                    format!("not a height tile freemapper can read: {why}"),
                ));
            }
            Err(FetchError::NotFound(_)) => continue,
            Err(e) => return Err(e),
        };
        let grid = layout.grid();
        let blocks = layout.blocks_under(area);
        if blocks.is_empty() {
            continue;
        }
        progress(freemapper_adapter_api::note!(
            "progress-model-read",
            model = freemapper_adapter_api::note::model(&format!("DTM 1 m {sheet}"))
        ));
        let across = layout.blocks_across();
        for (index, values) in read_blocks(fetcher, &url, &layout, &blocks)? {
            let (x0, y0) = (
                (index as u32 % across) * layout.block_width,
                (index as u32 / across) * layout.block_height,
            );
            // Without the padding of the last row and column of blocks, which would write
            // NoData over the neighbouring sheet.
            let block = GridSpec {
                west: grid.west + f64::from(x0),
                north: grid.north - f64::from(y0),
                pixel_size: grid.pixel_size,
                width: layout.block_width.min(layout.width - x0),
                height: layout.block_height.min(layout.height - y0),
            };
            window
                .paste_with(&block, |x, y| values[(y * layout.block_width + x) as usize])
                .map_err(|e| refused(&url, e.to_string()))?;
        }
    }
    if window.data.iter().all(|z| z.is_nan()) {
        return Err(refused(
            &file_url(Product::Terrain, "…", "…"),
            "no terrain model for the map area: the geoportal answered with a web page or with \
             heights elsewhere; its data cover Estonia only",
        ));
    }
    Ok(window)
}

/// The surface heights under `area` (in L-EST97) from the sheets of 1 km, kept in the cache.
pub fn read_surface(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    area: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) -> Result<Raster<f32>, FetchError> {
    let mut window = Raster::filled(GridSpec::covering(area, 1.0), f32::NAN);
    for (sheet, ..) in sheets_under(area, 1) {
        let file = format!("{sheet}_dsm_1m.tif");
        let path = surface_path(cache, &sheet);
        let url = file_url(Product::Surface, &sheet, &file);
        let bytes = if let Ok(bytes) = std::fs::read(&path) {
            bytes
        } else {
            let bytes = get_with_retries(fetcher, &url, |bytes| Ok(bytes.to_vec()))?;
            if !bytes.starts_with(b"II*\0") {
                progress(freemapper_adapter_api::note!(
                    "warning-model-tile-unavailable",
                    model = freemapper_adapter_api::note::model(Model::Surface.label()),
                    tile = sheet.as_str(),
                    error = "the portal answered with a web page instead of the file"
                ));
                continue;
            }
            write_cache_file(&path, &bytes)?;
            bytes
        };
        let tile = decode_float_tiff(&bytes).map_err(|e| {
            let _ = std::fs::remove_file(&path);
            refused(&url, format!("not a height model ({e})"))
        })?;
        window
            .paste(&tile)
            .map_err(|e| refused(&url, e.to_string()))?;
    }
    if window.data.iter().all(|z| z.is_nan()) {
        return Err(refused(
            &file_url(Product::Surface, "…", "…"),
            "no surface model for the map area",
        ));
    }
    Ok(window)
}

/// Where a sheet of the surface model is kept in the cache.
fn surface_path(cache: &CacheDir, sheet: &str) -> PathBuf {
    cache
        .provider_dir(PROVIDER)
        .join("dsm")
        .join(format!("{sheet}_dsm_1m.tif"))
}

/// `source` (in L-EST97) on `grid` of the map CRS `crs`.
pub fn warp_into_project(source: &Raster<f32>, grid: GridSpec, crs: Crs) -> Raster<f32> {
    let mut out = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
            let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
            if let Some(at) = lest::of_project(crs, e, n)
                && let Some(z) = sample_whole(source, at.easting, at.northing)
            {
                out.set(x, y, z);
            }
        }
    }
    out
}

/// The rasters of Estonia.
pub struct EeRasters {
    info: ProviderInfo,
}

impl EeRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "maaamet-dtm".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for EeRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for EeRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The orthophoto first, then the terrain model (required) and the surface model (a
    /// template: a failure costs a warning and a stored one stays while it covers the area).
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (fetcher, mode, cache) = (env.fetcher, env.mode, env.cache);
        let crs = project.crs();
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        let lest_area = area_in_lest(crs, bbox)
            .ok_or_else(|| refused(PORTAL_HOST, "the map area has no position in L-EST97"))?;
        let planned = match mode {
            FetchMode::Online => orthophoto::plan(fetcher, &lest_area)?,
            FetchMode::Offline => Vec::new(),
        };
        let flight = planned.iter().map(|p| p.photo.flight.clone()).max();
        // The sheets are downloaded before the image is written, so that the progress shows.
        let path = project.dir().join(WMS_ORTHOPHOTO_RELPATH);
        let stored = project
            .records()
            .orthophoto
            .as_ref()
            .is_some_and(|r| r.covers(bbox) && r.flight == flight && path.exists());
        let mut sheets = Vec::new();
        if !stored {
            for sheet in &planned {
                sheets.push(orthophoto::ensure_tiff(
                    fetcher,
                    cache,
                    sheet,
                    env.progress,
                )?);
            }
            // A built-up sheet may be flown only in part: the sheet of 5 km fills the rest.
            let mut gaps = Vec::new();
            for (sheet, tiff) in planned.iter().zip(&sheets) {
                if sheet.product == Product::OrthophotoBuiltUp
                    && orthophoto::has_gap(tiff, &lest_area)?
                {
                    gaps.push(sheet.sheet.clone());
                }
            }
            for sheet in orthophoto::filling(fetcher, &planned, &gaps, &lest_area)? {
                sheets.push(orthophoto::ensure_tiff(
                    fetcher,
                    cache,
                    &sheet,
                    env.progress,
                )?);
            }
        }
        let white = Cell::new(0);
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("GeoTIFF", "Maa- ja Ruumiamet", &|| flight.clone(), None),
            &|_, bbox, root, out| {
                white.set(orthophoto::compose(&sheets, crs, bbox, root, out)?);
                Ok(())
            },
        )?;
        if white.get() > 0 {
            (env.progress)(freemapper_adapter_api::note!(
                "warning-orthophoto-gaps",
                percent = format!("{:.1}", f64::from(white.get()) / 10.0)
            ));
        }
        let root = project.dir().to_path_buf();
        fetch_area_heights(
            env,
            project,
            bbox,
            Within::MapArea,
            (Model::Terrain.label(), Model::Surface.label()),
            &mut |surface, out: &Path, progress: &mut dyn FnMut(Note)| {
                let model = if surface {
                    Model::Surface
                } else {
                    Model::Terrain
                };
                let grid = GridSpec::covering(bbox, 1.0);
                if mode == FetchMode::Offline {
                    require_stored(out, &grid.bounds(), model.label())?;
                    return Ok(HeightModel::default());
                }
                let window = if surface {
                    read_surface(fetcher, cache, &lest_area, progress)?
                } else {
                    read_terrain(fetcher, &lest_area, progress)?
                };
                let heights = warp_into_project(&window, grid, crs);
                write_heights(&heights, &root, out, model.label())
            },
            &mut |_, _, _, _| {},
        )?;
        Ok(())
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.map_bbox;
        let km2 = b.width() * b.height() / 1.0e6;
        let lest_area = area_in_lest(Crs::Utm35, b).unwrap_or(*b);
        let small = sheets_under(&lest_area, 1);
        let large = sheets_under(&lest_area, 5);
        let ortho_dir = env.cache.provider_dir(PROVIDER).join("ortho");
        let cached_sheets: Vec<String> = std::fs::read_dir(&ortho_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| f.file_name().into_string().ok())
            .filter(|name| name.ends_with(".tif"))
            .filter_map(|name| Some(name.split_once('_')?.0.to_string()))
            .collect();
        let item = |what: &str, megabytes: f64, cached, part, store| EstimateItem {
            what: what.to_string(),
            megabytes: megabytes.max(0.1),
            cached,
            part,
            store,
        };
        vec![
            item(
                "Maa- ja Ruumiamet terrain model (DTM 1 m)",
                km2 * TERRAIN_MB_PER_KM2,
                false,
                Part::Terrain,
                Store::Project,
            ),
            item(
                "Maa- ja Ruumiamet orthophoto (at most; built-up areas need 20 to 55 MB per km²)",
                large.len() as f64 * ORTHOPHOTO_SHEET_MB,
                small.iter().all(|(sheet, e, n)| {
                    cached_sheets.contains(sheet) || cached_sheets.contains(&sheet_5km(*e, *n))
                }),
                Part::Orthophoto,
                Store::Cache,
            ),
            item(
                "Maa- ja Ruumiamet surface model (DSM 1 m)",
                small.len() as f64 * SURFACE_SHEET_MB,
                small
                    .iter()
                    .all(|(sheet, ..)| surface_path(env.cache, sheet).exists()),
                Part::Surface,
                Store::Cache,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheets::list_url;
    use crate::testing::TestProject;
    use chrono::NaiveDate;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::orto::test_support::{fixture_at, fixture_coloured};
    use freemapper_sources::testing::{geotiff, tiled_float_tiff_with};
    use freemapper_sources::zip_range::test_support::archive;

    /// The line between the 5 km sheets 54752 and 54761, and the 1 km sheets 474659 and 474660,
    /// in L-EST97.
    const LINE_E: f64 = 660_000.0;
    const MID_N: f64 = 6_474_500.0;

    /// A plane rising with both coordinates, so that a mix-up of the axes shows.
    fn height(e: f64, n: f64) -> f32 {
        (20.0 + (e - LINE_E) * 0.1 + (n - MID_N) * 0.3) as f32
    }

    /// A tiled model of 200 m by 200 m whose north-west corner is (`west`, `north`).
    fn sheet(west: f64, north: f64) -> Vec<u8> {
        let grid = GridSpec {
            west,
            north,
            pixel_size: 1.0,
            width: 200,
            height: 200,
        };
        let values: Vec<f32> = (0..200 * 200)
            .map(|i| {
                height(
                    west + f64::from(i % 200) + 0.5,
                    north - f64::from(i / 200) - 0.5,
                )
            })
            .collect();
        tiled_float_tiff_with(&grid, &values, 64, 1, None, 8)
    }

    fn dtm_url(sheet: &str) -> String {
        file_url(Product::Terrain, sheet, &format!("{sheet}_dtm_1m.tif"))
    }

    fn dsm_url(sheet: &str) -> String {
        file_url(Product::Surface, sheet, &format!("{sheet}_dsm_1m.tif"))
    }

    /// 60 m by 60 m in UTM 35 around the point where the line crosses `MID_N`.
    fn area() -> BoundingBox {
        let p = Crs::Utm35.forward(lest::inverse(ProjectedPoint {
            easting: LINE_E,
            northing: MID_N,
        }));
        let (e, n) = (p.easting.round(), p.northing.round());
        BoundingBox {
            min_e: e - 30.0,
            min_n: n - 30.0,
            max_e: e + 30.0,
            max_n: n + 30.0,
        }
    }

    fn terrain_served(sheets: &[(&str, f64)]) -> MapFetcher {
        let fetcher = MapFetcher::default();
        for (name, west) in sheets {
            fetcher.insert(&dtm_url(name), sheet(*west, MID_N + 100.0));
        }
        fetcher
    }

    fn check_plane(model: &Raster<f32>, column: u32, row: u32) {
        let grid = model.grid;
        let at = lest::of_project(
            Crs::Utm35,
            grid.west + f64::from(column) + 0.5,
            grid.north - f64::from(row) - 0.5,
        )
        .unwrap();
        let want = height(at.easting, at.northing);
        let got = model.get(column, row);
        assert!((got - want).abs() < 0.01, "{column} {row}: {got} {want}");
    }

    #[test]
    fn the_box_in_lest_holds_the_area_with_a_margin() {
        let lest = area_in_lest(Crs::Utm35, &area()).unwrap();
        assert!(lest.min_e < LINE_E - 34.0 && lest.max_e > LINE_E + 34.0);
        assert!(lest.min_e > LINE_E - 45.0 && lest.max_e < LINE_E + 45.0);
        assert!(lest.min_n < MID_N - 34.0 && lest.max_n > MID_N + 34.0);
    }

    #[test]
    fn the_terrain_of_two_sheets_is_read_by_range_and_warped_onto_the_map() {
        let fetcher = terrain_served(&[("54752", LINE_E - 200.0), ("54761", LINE_E)]);
        let lest_area = area_in_lest(Crs::Utm35, &area()).unwrap();
        let window = read_terrain(&fetcher, &lest_area, &mut |_| {}).unwrap();
        let model = warp_into_project(&window, GridSpec::covering(&area(), 1.0), Crs::Utm35);
        assert!(model.data.iter().all(|z| z.is_finite()));
        for (column, row) in [(0, 0), (59, 0), (30, 30), (0, 59), (59, 59)] {
            check_plane(&model, column, row);
        }
    }

    #[test]
    fn a_sheet_the_portal_answers_with_a_web_page_leaves_its_part_without_heights() {
        let fetcher = terrain_served(&[("54752", LINE_E - 200.0)]);
        fetcher.insert(
            &dtm_url("54761"),
            b"<div class=\"alert\">Viga</div>".to_vec(),
        );
        let lest_area = area_in_lest(Crs::Utm35, &area()).unwrap();
        let window = read_terrain(&fetcher, &lest_area, &mut |_| {}).unwrap();
        let model = warp_into_project(&window, GridSpec::covering(&area(), 1.0), Crs::Utm35);
        assert!(model.get(59, 30).is_nan() && model.get(0, 30).is_finite());
    }

    #[test]
    fn web_pages_alone_are_an_error_that_says_so() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://geoportaal.maaruum.ee/",
            b"<div class=\"alert\">Viga</div>".to_vec(),
        );
        let lest_area = area_in_lest(Crs::Utm35, &area()).unwrap();
        let error = read_terrain(&fetcher, &lest_area, &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(error.contains("web page"), "{error}");
    }

    fn dsm_file(west: f64) -> Vec<u8> {
        let grid = GridSpec {
            west,
            north: MID_N + 100.0,
            pixel_size: 1.0,
            width: 200,
            height: 200,
        };
        geotiff(&grid, &vec![50.0; 200 * 200])
    }

    #[test]
    fn the_surface_sheets_are_kept_in_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&dsm_url("474659"), dsm_file(LINE_E - 200.0));
        fetcher.insert(&dsm_url("474660"), dsm_file(LINE_E));
        let lest_area = area_in_lest(Crs::Utm35, &area()).unwrap();
        let window = read_surface(&fetcher, &cache, &lest_area, &mut |_| {}).unwrap();
        assert!(window.data.iter().all(|z| *z == 50.0));
        read_surface(&MapFetcher::default(), &cache, &lest_area, &mut |_| {}).unwrap();
    }

    #[test]
    fn a_missing_surface_sheet_is_warned_about_and_not_cached() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&dsm_url("474659"), dsm_file(LINE_E - 200.0));
        fetcher.insert(&dsm_url("474660"), b"<div>Viga</div>".to_vec());
        let lest_area = area_in_lest(Crs::Utm35, &area()).unwrap();
        let mut notes = Vec::new();
        read_surface(&fetcher, &cache, &lest_area, &mut |n| notes.push(n)).unwrap();
        assert!(
            notes
                .iter()
                .any(|n| n.id() == "warning-model-tile-unavailable")
        );
        assert!(!dir.path().join("maaamet/dsm/474660_dsm_1m.tif").exists());
        assert!(dir.path().join("maaamet/dsm/474659_dsm_1m.tif").exists());
    }

    /// Everything a fetch asks for, for [`area`].
    fn served() -> MapFetcher {
        let fetcher = terrain_served(&[("54752", LINE_E - 200.0), ("54761", LINE_E)]);
        fetcher.insert(&dsm_url("474659"), dsm_file(LINE_E - 200.0));
        fetcher.insert(&dsm_url("474660"), dsm_file(LINE_E));
        // The sheets of 5 km are no newer than the built-up ones.
        for sheet in ["54752", "54761"] {
            let file = format!("{sheet}_OF_RGB_GeoTIFF_2023_05_01.zip");
            fetcher.insert(
                &list_url(Product::Orthophoto, sheet),
                format!("<a href=\"x?f={file}&amp;a\">y</a>").into_bytes(),
            );
        }
        for (sheet, west) in [("474659", LINE_E - 3.2), ("474660", LINE_E)] {
            let file = format!("{sheet}_OF_RGB_GeoTIFF_2024_04_27.zip");
            fetcher.insert(
                &list_url(Product::OrthophotoBuiltUp, sheet),
                format!("<a href=\"x?f={file}&amp;a\">y</a>").into_bytes(),
            );
            let tiff = fixture_at(0.2, 3301, false, (0.0, 0.0), (west, MID_N + 3.2));
            fetcher.insert(
                &file_url(Product::OrthophotoBuiltUp, sheet, &file),
                archive(&[(&format!("{sheet}.tif"), tiff, true)]),
            );
        }
        fetcher
    }

    #[test]
    fn a_built_up_sheet_in_black_brings_the_sheet_of_5_km() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = served();
        let file = "474659_OF_RGB_GeoTIFF_2024_04_27.zip";
        let black = fixture_coloured(0.2, 3301, [[0; 3]; 4], (LINE_E - 3.2, MID_N + 3.2));
        fetcher.insert(
            &file_url(Product::OrthophotoBuiltUp, "474659", file),
            archive(&[("474659.tif", black, true)]),
        );
        let whole = "54752_OF_RGB_GeoTIFF_2023_05_01.zip";
        let tiff = fixture_coloured(0.2, 3301, [[90; 3]; 4], (LINE_E - 3.2, MID_N + 3.2));
        let url = file_url(Product::Orthophoto, "54752", whole);
        fetcher.insert(&url, archive(&[("54752.tif", tiff, true)]));
        let registry = Registry::default();
        let mut project = TestProject::new(&dir.path().join("p"), area());
        EeRasters::new()
            .fetch(
                &mut AdapterEnv {
                    fetcher: &fetcher,
                    regions: &registry,
                    cache: &cache,
                    mode: FetchMode::Online,
                    today: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
                    skip_surface: false,
                    progress: &mut |_| {},
                },
                &mut project,
                &area(),
            )
            .unwrap();
        assert!(fetcher.log.borrow().contains(&url));
    }

    #[test]
    fn an_orthophoto_without_a_gap_is_not_warned_about() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = served();
        // A built-up sheet of 128 m a side that covers the whole map area.
        let tiff = fixture_coloured(4.0, 3301, [[90; 3]; 4], (LINE_E - 64.0, MID_N + 64.0));
        let file = "474659_OF_RGB_GeoTIFF_2024_04_27.zip";
        fetcher.insert(
            &file_url(Product::OrthophotoBuiltUp, "474659", file),
            archive(&[("474659.tif", tiff, true)]),
        );
        let registry = Registry::default();
        let mut project = TestProject::new(&dir.path().join("p"), area());
        let mut notes = Vec::new();
        EeRasters::new()
            .fetch(
                &mut AdapterEnv {
                    fetcher: &fetcher,
                    regions: &registry,
                    cache: &cache,
                    mode: FetchMode::Online,
                    today: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
                    skip_surface: false,
                    progress: &mut |n| notes.push(n),
                },
                &mut project,
                &area(),
            )
            .unwrap();
        assert!(notes.iter().all(|n| n.id() != "warning-orthophoto-gaps"));
    }

    #[test]
    fn a_fetch_stores_the_three_rasters_and_a_second_one_reuses_the_orthophoto() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = served();
        let registry = Registry::default();
        let mut project = TestProject::new(&dir.path().join("p"), area());
        let run = |fetcher: &MapFetcher, project: &mut TestProject, mode| {
            let mut notes = Vec::new();
            EeRasters::new()
                .fetch(
                    &mut AdapterEnv {
                        fetcher,
                        regions: &registry,
                        cache: &cache,
                        mode,
                        today: NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(),
                        skip_surface: false,
                        progress: &mut |n| notes.push(n),
                    },
                    project,
                    &area(),
                )
                .map(|()| notes)
        };
        run(&fetcher, &mut project, FetchMode::Online).unwrap();
        let ortho = project.orthophoto.clone().unwrap();
        assert_eq!(ortho.flight.as_deref(), Some("2024-04-27"));
        assert!(project.terrain.is_some() && project.surface.is_some());
        for file in ["orthophoto-wms.jpg", "dgm1.tif", "dom1.tif"] {
            assert!(project.dir.join("data").join(file).exists(), "{file}");
        }
        fetcher.log.borrow_mut().clear();
        let notes = run(&fetcher, &mut project, FetchMode::Online).unwrap();
        assert!(
            notes
                .iter()
                .any(|n| n.id() == "progress-orthophoto-unchanged-dated")
        );
        assert!(!fetcher.log.borrow().iter().any(|u| u.ends_with(".zip")));
        // Offline, what is stored serves.
        run(&MapFetcher::default(), &mut project, FetchMode::Offline).unwrap();
    }

    #[test]
    fn the_estimate_names_the_models_and_the_orthophoto_and_knows_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let area = EstimateArea {
            region_bbox: RegionBox::in_region_crs(area()),
            map_bbox: area(),
            today: NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(),
        };
        let items = EeRasters::new().estimate(&area, &EstimateEnv { cache: &cache });
        let parts: Vec<Part> = items.iter().map(|i| i.part).collect();
        assert_eq!(parts, [Part::Terrain, Part::Orthophoto, Part::Surface]);
        // A 5 km sheet of the orthophoto is the worst case; two 1 km sheets of the surface.
        assert!(items[1].megabytes >= 170.0, "{items:?}");
        assert!((items[2].megabytes - 7.6).abs() < 0.01, "{items:?}");
        assert!(!items[2].cached);
        for sheet in ["474659", "474660"] {
            write_cache_file(
                &dir.path().join(format!("maaamet/dsm/{sheet}_dsm_1m.tif")),
                b"x",
            )
            .unwrap();
        }
        let items = EeRasters::new().estimate(&area, &EstimateEnv { cache: &cache });
        assert!(items[2].cached);
    }

    #[test]
    fn the_terrain_estimate_grows_with_the_area() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let mut map_bbox = area();
        map_bbox.max_e = map_bbox.min_e + 2000.0;
        map_bbox.max_n = map_bbox.min_n + 1000.0;
        let area = EstimateArea {
            region_bbox: RegionBox::in_region_crs(map_bbox),
            map_bbox,
            today: NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(),
        };
        let items = EeRasters::new().estimate(&area, &EstimateEnv { cache: &cache });
        // 2 km² at 2.5 MB per km².
        assert!((items[0].megabytes - 5.0).abs() < 1e-6, "{items:?}");
    }
}
