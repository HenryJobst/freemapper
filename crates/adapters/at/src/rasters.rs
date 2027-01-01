// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Austria (ADR 0215): the terrain model and the surface model of the airborne laser
//! scanning of the BEV, 1 m cells of Float32 in tiles of 50 km by 50 km in ETRS89-extended / LAEA
//! Europe (EPSG:3035), as BigTIFFs of 12 GB each, so a map area costs the blocks it needs and
//! never a tile: the blocks are read by range, mosaicked into one window in EPSG:3035 and warped
//! backwards into the grid of the project (UTM 32 or 33, 1 m) ([`warp_into_project`]). The
//! orthophoto comes from the tiles of basemap.at ([`crate::orthophoto`]).
//!
//! The tiles are named by the south-west corner of their cells, `ALS_DTM_CRS3035RES50000mN2800000E4750000`,
//! and published once a year in a folder by the date of the release (15 September). Each release
//! holds all 55 tiles of the country; the newest is read, an older one when the newest has no
//! tile.

use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher};
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::require_stored;
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_orthophoto_with, write_heights,
};
use freemapper_sources::tiff_range::{TiledTiff, read_blocks, read_layout};
use freemapper_sources::warp::sample_whole;

use crate::laea::Laea;
use crate::orthophoto;

/// The id of the provider.
pub const PROVIDER: &str = "bev";

/// The host of the tiles.
pub const DATA_HOST: &str = "data.bev.gv.at";

/// The folder of the tiles.
const BASE: &str = "https://data.bev.gv.at/download/ALS";

/// The releases of the tiles, newest first, by their folder (the date of the release). Each holds
/// the 55 tiles of the country; an older one serves when the newest lacks a tile.
pub const RELEASES: [&str; 3] = ["20250915", "20240915", "20230915"];

/// The side of a tile, in metres.
const TILE_M: f64 = 50_000.0;
/// The cells of the project grid, in metres.
const PROJECT_PIXEL_M: f64 = 1.0;
// The offset of a block in metres is its offset in cells (`read_window` relies on it).
const _: () = assert!(PROJECT_PIXEL_M == 1.0);
/// The margin around the area read from the tiles, in metres, so that the warp has cells on every
/// side of the area's edge.
const MARGIN_M: f64 = 5.0;
/// MB of tile blocks per km² of a model, measured on the tile `N2800000E4750000` of the release
/// of 2025 (8.1 GB over 2 500 km², in blocks of 512 by 512 cells), with room for the blocks that
/// reach beyond the area.
const MB_PER_KM2: f64 = 4.0;

/// A height model of the BEV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// The digital terrain model (DGM), the bare earth.
    Terrain,
    /// The digital surface model (DOM), with trees and buildings.
    Surface,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "terrain model (BEV ALS DGM)",
            Self::Surface => "surface model (BEV ALS DOM)",
        }
    }

    /// The name of the product in the address of its tiles.
    fn product(self) -> &'static str {
        match self {
            Self::Terrain => "DTM",
            Self::Surface => "DSM",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::Terrain => "BEV ALS DGM",
            Self::Surface => "BEV ALS DOM",
        }
    }
}

/// The address of the tile of `model` in `release` whose cells start at (`east`, `north`), the
/// south-west corner, both multiples of 50 000 in EPSG:3035.
pub fn tile_url(model: Model, release: &str, east: i64, north: i64) -> String {
    let product = model.product();
    format!("{BASE}/{product}/{release}/ALS_{product}_CRS3035RES50000mN{north}E{east}.tif")
}

/// `bbox` (in `crs`) as a box in EPSG:3035 with a small margin; `None` when a point has no
/// position on the globe. The edges of the box are straight in the project's system and curve a
/// little in this one, so the corners and the middles of the edges are projected.
pub fn area_in_laea(crs: Crs, bbox: &BoundingBox) -> Option<BoundingBox> {
    let mut out: Option<BoundingBox> = None;
    for fe in [0.0, 0.5, 1.0] {
        for fn_ in [0.0, 0.5, 1.0] {
            let p = Laea::of_project(
                crs,
                bbox.min_e + fe * (bbox.max_e - bbox.min_e),
                bbox.min_n + fn_ * (bbox.max_n - bbox.min_n),
            )?;
            out = Some(match out {
                None => BoundingBox {
                    min_e: p.easting,
                    min_n: p.northing,
                    max_e: p.easting,
                    max_n: p.northing,
                },
                Some(b) => BoundingBox {
                    min_e: b.min_e.min(p.easting),
                    min_n: b.min_n.min(p.northing),
                    max_e: b.max_e.max(p.easting),
                    max_n: b.max_n.max(p.northing),
                },
            });
        }
    }
    out.map(|b| BoundingBox {
        min_e: b.min_e - MARGIN_M,
        min_n: b.min_n - MARGIN_M,
        max_e: b.max_e + MARGIN_M,
        max_n: b.max_n + MARGIN_M,
    })
}

/// The grid of a window over `area` (in EPSG:3035) whose edges lie where the edges of the cells of
/// the tiles do: on the half metres (the tiles say PixelIsArea with a tiepoint of
/// 4 699 999.5 m, so the centre of a cell is a whole metre).
fn window_grid(area: &BoundingBox) -> GridSpec {
    let west = (area.min_e - 0.5).floor() + 0.5;
    let north = (area.max_n - 0.5).ceil() + 0.5;
    GridSpec {
        west,
        north,
        pixel_size: PROJECT_PIXEL_M,
        width: (area.max_e - west).ceil().max(1.0) as u32,
        height: (north - area.min_n).ceil().max(1.0) as u32,
    }
}

/// The tiles that reach under `area` (in EPSG:3035), as the south-west corner of their cells: a
/// tile holds the cells from its corner up to 50 000 m beyond it, so the tile of the next row
/// starts on the last row of cells of this one.
fn tiles_under(area: &BoundingBox) -> Vec<(i64, i64)> {
    let first = |v: f64| ((v - 1.0) / TILE_M).floor() as i64;
    let last = |v: f64| ((v + 1.0) / TILE_M).floor() as i64;
    let mut tiles = Vec::new();
    for north in first(area.min_n)..=last(area.max_n) {
        for east in first(area.min_e)..=last(area.max_e) {
            tiles.push((east * TILE_M as i64, north * TILE_M as i64));
        }
    }
    tiles
}

/// The layout of the tile of `model` at the corner (`east`, `north`) from the newest release that
/// has it; `None` when no release has it (a tile outside Austria).
fn layout_of_tile(
    fetcher: &dyn Fetcher,
    model: Model,
    (east, north): (i64, i64),
) -> Result<Option<(TiledTiff, String, &'static str)>, FetchError> {
    for release in RELEASES {
        let url = tile_url(model, release, east, north);
        match read_layout(fetcher, &url) {
            Ok(Ok(layout)) => return Ok(Some((layout, url, release))),
            Ok(Err(why)) => {
                return Err(FetchError::Http {
                    url,
                    message: format!("not a height tile freemapper can read: {why}"),
                });
            }
            Err(FetchError::NotFound(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// The blocks under `area` of the tiles of `model`, as one raster in EPSG:3035. Cells no tile
/// covers, and NoData, stay `NaN`. The second value is the year of the newest release read.
fn read_window(
    fetcher: &dyn Fetcher,
    model: Model,
    area: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) -> Result<(Raster<f32>, Option<String>), FetchError> {
    let mut window = Raster::filled(window_grid(area), f32::NAN);
    let mut year: Option<String> = None;
    for corner in tiles_under(area) {
        let Some((layout, url, release)) = layout_of_tile(fetcher, model, corner)? else {
            continue;
        };
        let grid = layout.grid();
        if grid.pixel_size.to_bits() != PROJECT_PIXEL_M.to_bits() {
            return Err(FetchError::Http {
                url,
                message: format!(
                    "not a height tile freemapper can read: cells of {} m, not {PROJECT_PIXEL_M} m",
                    grid.pixel_size
                ),
            });
        }
        let blocks = layout.blocks_under(area);
        if blocks.is_empty() {
            continue;
        }
        progress(freemapper_adapter_api::note!(
            "progress-model-read",
            model = freemapper_adapter_api::note::model(&format!(
                "{} N{} E{}",
                model.source(),
                corner.1,
                corner.0
            ))
        ));
        let read = read_blocks(fetcher, &url, &layout, &blocks)?;
        let across = layout.blocks_across();
        for (index, values) in read {
            let (x0, y0) = (
                (index as u32 % across) * layout.block_width,
                (index as u32 / across) * layout.block_height,
            );
            // The block without the padding of the last row and column of blocks, which would
            // write NoData over the neighbouring tile.
            let block = GridSpec {
                west: grid.west + f64::from(x0),
                north: grid.north - f64::from(y0),
                pixel_size: PROJECT_PIXEL_M,
                width: layout.block_width.min(layout.width - x0),
                height: layout.block_height.min(layout.height - y0),
            };
            // The tiles share a row and a column of cells with their neighbours; the heights
            // there are the same, so the later tile may write over the earlier one.
            window
                .paste_with(&block, |x, y| values[(y * layout.block_width + x) as usize])
                .map_err(|e| FetchError::Http {
                    url: url.clone(),
                    message: e.to_string(),
                })?;
        }
        year = year.max(Some(release.chars().take(4).collect()));
    }
    if window.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: BASE.to_string(),
            message: format!(
                "no {} tile holds a height inside the map area; the models of the BEV cover \
                 Austria only",
                model.source()
            ),
        });
    }
    Ok((window, year))
}

/// The window `src` (in EPSG:3035) on `grid` of the project CRS `crs`: the warp runs backwards,
/// every cell of the project grid is projected to EPSG:3035 and read there. `NaN` where `src`
/// holds nothing.
pub fn warp_into_project(src: &Raster<f32>, grid: GridSpec, crs: Crs) -> Raster<f32> {
    let mut out = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
            let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
            let Some(at) = Laea::of_project(crs, e, n) else {
                continue;
            };
            if let Some(z) = sample_whole(src, at.easting, at.northing) {
                out.set(x, y, z);
            }
        }
    }
    out
}

/// Where and how a model is read: the mode of the fetch, the CRS of the project and the area.
#[derive(Clone, Copy)]
pub struct Site<'a> {
    pub mode: FetchMode,
    pub crs: Crs,
    pub bbox: &'a BoundingBox,
}

/// One model over `bbox` (in `crs`) on the 1 m grid of the area, written as a Float32 GeoTIFF
/// `out`. Offline, the model stored at `out` is kept when it covers the area.
pub fn fetch_model(
    fetcher: &dyn Fetcher,
    model: Model,
    site: &Site<'_>,
    (root, out): (&Path, &Path),
    progress: &mut dyn FnMut(Note),
) -> Result<HeightModel, FetchError> {
    let Site { mode, crs, bbox } = *site;
    let grid = GridSpec::covering(bbox, PROJECT_PIXEL_M);
    if mode == FetchMode::Offline {
        require_stored(out, &grid.bounds(), model.label())?;
        return Ok(HeightModel::default());
    }
    let area = area_in_laea(crs, &grid.bounds()).ok_or_else(|| FetchError::Http {
        url: BASE.to_string(),
        message: "the map area has no position in EPSG:3035".to_string(),
    })?;
    let (window, date) = read_window(fetcher, model, &area, progress)?;
    let raster = warp_into_project(&window, grid, crs);
    Ok(HeightModel {
        date,
        ..write_heights(&raster, root, out, model.source())?
    })
}

/// The rasters of Austria: requested for the area and stored in the project folder.
pub struct BevRasters {
    info: ProviderInfo,
}

impl BevRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "bev-als-dtm".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for BevRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for BevRasters {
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
        let (fetcher, mode) = (env.fetcher, env.mode);
        let crs = project.crs();
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        // The tiles name no flight date; a stored image is renewed after 30 days.
        let flight = || None;
        // The thousandths of the image without a tile of basemap.at.
        let white = std::cell::Cell::new(0);
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("WMTS", "basemap.at", &flight, None),
            &|fetcher, bbox, root, out| {
                white.set(orthophoto::download(fetcher, crs, bbox, root, out)?);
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
        let site = Site { mode, crs, bbox };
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
                fetch_model(fetcher, model, &site, (&root, out), progress)
            },
            &mut |_, _, _, _| {},
        )?;
        Ok(())
    }

    /// The blocks the models are read at and the tiles of the orthophoto, per km² of the map.
    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        // The map's own grid: the areas of the two UTM grids differ by a few per cent.
        let b = &area.map_bbox;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let item = |what: &str, per_km2: f64, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes: (km2 * per_km2).max(0.1),
            cached: false,
            part,
            store: Store::Project,
        };
        vec![
            item("BEV terrain model (ALS DGM)", MB_PER_KM2, Part::Terrain),
            item(
                "basemap.at orthophoto",
                orthophoto::MB_PER_KM2,
                Part::Orthophoto,
            ),
            item("BEV surface model (ALS DOM)", MB_PER_KM2, Part::Surface),
        ]
    }
}

/// Synthetic tiles, services and projects for the tests of this crate.
#[cfg(test)]
pub(crate) mod testing {
    use freemapper_adapter_api::geometry::RegionBox;
    use std::path::{Path, PathBuf};

    use freemapper_adapter_api::error::AdapterError;
    use freemapper_adapter_api::project::{RasterProject, RasterRecords};
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
    use freemapper_sources::raster::GridSpec;
    use freemapper_sources::testing::{tiled_float_tiff_with, to_bigtiff};

    use super::{Model, tile_url};
    use crate::laea::Laea;

    /// The height of the synthetic terrain at an EPSG:3035 position: a plane that rises with both
    /// coordinates, so that a mix-up of the axes shows.
    pub fn terrain(e: f64, n: f64) -> f32 {
        ((e - 4_794_200.0) * 0.01 + (n - 2_800_000.0) * 0.02) as f32
    }

    /// The synthetic surface: the terrain and 10 m.
    pub fn surface(e: f64, n: f64) -> f32 {
        terrain(e, n) + 10.0
    }

    /// The point of the north edge of the tile `N2750000`, in EPSG:3035, that the area is
    /// centred on.
    pub const CENTRE: (f64, f64) = (4_794_300.0, 2_800_000.0);

    /// A map area of 80 m by 80 m, in UTM 33, centred on [`CENTRE`]: it lies on the line where the
    /// tile of the south ends and the tile of the north begins.
    pub fn area() -> BoundingBox {
        let at = Laea {
            easting: CENTRE.0,
            northing: CENTRE.1,
        }
        .inverse();
        let c = Crs::Utm33.forward(LatLon {
            lat: at.lat,
            lon: at.lon,
        });
        BoundingBox {
            min_e: c.easting - 40.0,
            min_n: c.northing - 40.0,
            max_e: c.easting + 40.0,
            max_n: c.northing + 40.0,
        }
    }

    /// A BigTIFF tile of `width` by `height` cells of 1 m (blocks of 64: the last row and column
    /// of blocks are padding) with its north-west corner at (`west`, `north`) in EPSG:3035.
    pub fn tile(
        (west, north): (f64, f64),
        (width, height): (u32, u32),
        value: fn(f64, f64) -> f32,
    ) -> Vec<u8> {
        let grid = GridSpec {
            west,
            north,
            pixel_size: 1.0,
            width,
            height,
        };
        let mut values = Vec::new();
        for y in 0..height {
            for x in 0..width {
                values.push(value(west + f64::from(x) + 0.5, north - f64::from(y) - 0.5));
            }
        }
        to_bigtiff(&tiled_float_tiff_with(&grid, &values, 64, 3, None, 5))
    }

    /// The tile south of the line, cell `N2750000E4750000`: 400 by 200 cells ending at the line.
    pub const SOUTH: ((f64, f64), (u32, u32)) = ((4_794_099.5, 2_800_000.5), (400, 200));
    /// The tile north of the line, cell `N2800000E4750000`: 400 by 120 cells starting at the line.
    /// Its blocks of 64 make 128 rows; the last 8 are padding that lies over the other tile.
    pub const NORTH: ((f64, f64), (u32, u32)) = ((4_794_099.5, 2_800_100.5), (400, 120));

    /// The address of the tile `which` (a corner of the grid of tiles) of `model` in `release`.
    pub fn url(model: Model, release: &str, which: &str) -> String {
        let north = if which == "south" {
            2_750_000
        } else {
            2_800_000
        };
        tile_url(model, release, 4_750_000, north)
    }

    /// The services of the BEV and basemap.at for the two tiles: the newest release of the
    /// terrain, and for the surface the newest release has the north tile only, so the south one
    /// is read from the year before.
    pub fn served() -> MapFetcher {
        let fetcher = MapFetcher::default();
        let put = |model: Model, release: &str, which: &str, value: fn(f64, f64) -> f32| {
            let (corner, size) = if which == "south" { SOUTH } else { NORTH };
            fetcher.insert(&url(model, release, which), tile(corner, size, value));
        };
        put(Model::Terrain, "20250915", "south", terrain);
        put(Model::Terrain, "20250915", "north", terrain);
        // An older release of the north tile, with other heights: never read.
        put(Model::Terrain, "20240915", "north", surface);
        put(Model::Surface, "20250915", "north", surface);
        put(Model::Surface, "20240915", "south", surface);
        let image = image::RgbImage::from_pixel(256, 256, image::Rgb([10, 120, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode(image.as_raw(), 256, 256, image::ExtendedColorType::Rgb8)
            .unwrap();
        fetcher.insert_prefix(&format!("{}/19/", crate::orthophoto::URL), jpeg);
        fetcher
    }

    /// A project folder with the records of the rasters.
    pub struct TestProject {
        pub dir: PathBuf,
        pub tiles: Vec<TileRecord>,
        pub ndsm_tiles: Vec<NdsmRecord>,
        pub orthophoto: Option<WmsRecord>,
        pub terrain: Option<WcsRecord>,
        pub surface: Option<WcsRecord>,
    }

    impl TestProject {
        pub fn new(dir: &Path) -> Self {
            std::fs::create_dir_all(dir).unwrap();
            Self {
                dir: dir.to_path_buf(),
                tiles: Vec::new(),
                ndsm_tiles: Vec::new(),
                orthophoto: None,
                terrain: None,
                surface: None,
            }
        }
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
            RegionBox::in_region_crs(area())
        }

        fn crs(&self) -> Crs {
            Crs::Utm33
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::LatLon;

    use super::testing::{CENTRE, TestProject, area, served, surface, terrain, url};
    use super::*;

    /// The area as a box in EPSG:3035, around [`CENTRE`].
    fn laea_box(half: f64) -> BoundingBox {
        BoundingBox {
            min_e: CENTRE.0 - half,
            min_n: CENTRE.1 - half,
            max_e: CENTRE.0 + half,
            max_n: CENTRE.1 + half,
        }
    }

    #[test]
    fn the_models_are_named_for_the_log_the_record_and_the_address() {
        assert_eq!(Model::Terrain.label(), "terrain model (BEV ALS DGM)");
        assert_eq!(Model::Surface.label(), "surface model (BEV ALS DOM)");
        assert_eq!(Model::Terrain.source(), "BEV ALS DGM");
        assert_eq!(Model::Surface.source(), "BEV ALS DOM");
        assert_eq!(
            tile_url(Model::Terrain, "20250915", 4_750_000, 2_800_000),
            "https://data.bev.gv.at/download/ALS/DTM/20250915/ALS_DTM_CRS3035RES50000mN2800000E4750000.tif"
        );
        assert_eq!(
            tile_url(Model::Surface, "20240915", 4_300_000, 2_700_000),
            "https://data.bev.gv.at/download/ALS/DSM/20240915/ALS_DSM_CRS3035RES50000mN2700000E4300000.tif"
        );
    }

    /// The area in EPSG:3035 has the size of the area in UTM 33, a little larger for the margin
    /// and the turn of the two grids; a point of no position has no box.
    #[test]
    fn the_area_in_epsg_3035_has_a_margin_and_follows_the_turn_of_the_grid() {
        let laea = area_in_laea(Crs::Utm33, &area()).unwrap();
        // Centred on the point the area was made around.
        let (e, n) = (
            (laea.min_e + laea.max_e) / 2.0,
            (laea.min_n + laea.max_n) / 2.0,
        );
        assert!(
            (e - CENTRE.0).abs() < 2.0 && (n - CENTRE.1).abs() < 2.0,
            "{e} {n}"
        );
        // 80 m turned by a few degrees, plus 5 m of margin on each side.
        let (w, h) = (laea.max_e - laea.min_e, laea.max_n - laea.min_n);
        assert!(
            (90.0..100.0).contains(&w) && (90.0..100.0).contains(&h),
            "{w} {h}"
        );
        let far = BoundingBox {
            min_e: 1.0e12,
            min_n: 1.0e12,
            max_e: 1.0e12 + 1.0,
            max_n: 1.0e12 + 1.0,
        };
        assert!(area_in_laea(Crs::Utm33, &far).is_none());
    }

    /// The window's edges lie on the half metres of the cells of the tiles, and it covers the
    /// area.
    #[test]
    fn the_window_lies_on_the_cells_of_the_tiles() {
        let grid = window_grid(&BoundingBox {
            min_e: 4_794_200.2,
            min_n: 2_799_950.7,
            max_e: 4_794_300.0,
            max_n: 2_800_050.3,
        });
        assert_eq!((grid.west, grid.north), (4_794_199.5, 2_800_050.5));
        assert_eq!((grid.width, grid.height), (101, 100));
        assert_eq!(grid.pixel_size, 1.0);
        let b = grid.bounds();
        assert!(b.min_e <= 4_794_200.2 && b.max_e >= 4_794_300.0);
        assert!(b.min_n <= 2_799_950.7 && b.max_n >= 2_800_050.3);
        // A box already on the half metres keeps them.
        let exact = window_grid(&BoundingBox {
            min_e: 100.5,
            min_n: 200.5,
            max_e: 110.5,
            max_n: 210.5,
        });
        assert_eq!((exact.west, exact.north), (100.5, 210.5));
        assert_eq!((exact.width, exact.height), (10, 10));
    }

    /// A tile holds the cells from its corner up to 50 000 m beyond it, so the next tile's first
    /// row lies on the last row of this one: an area on the line needs both.
    #[test]
    fn the_tiles_under_an_area_are_those_whose_cells_reach_into_it() {
        let inside = BoundingBox {
            min_e: 4_794_000.0,
            min_n: 2_810_000.0,
            max_e: 4_794_100.0,
            max_n: 2_810_100.0,
        };
        assert_eq!(tiles_under(&inside), [(4_750_000, 2_800_000)]);
        assert_eq!(
            tiles_under(&laea_box(50.0)),
            [(4_750_000, 2_750_000), (4_750_000, 2_800_000)]
        );
        // On the line between two tiles in the east, and on the corner of four.
        let east = BoundingBox {
            min_e: 4_799_950.0,
            min_n: 2_810_000.0,
            max_e: 4_800_050.0,
            max_n: 2_810_100.0,
        };
        assert_eq!(
            tiles_under(&east),
            [(4_750_000, 2_800_000), (4_800_000, 2_800_000)]
        );
        let corner = BoundingBox {
            min_e: 4_799_950.0,
            min_n: 2_799_950.0,
            max_e: 4_800_050.0,
            max_n: 2_800_050.0,
        };
        assert_eq!(tiles_under(&corner).len(), 4);
        // Just beside the line (more than the cell beyond it): one tile.
        let beside = BoundingBox {
            min_e: 4_794_000.0,
            min_n: 2_800_003.0,
            max_e: 4_794_100.0,
            max_n: 2_800_100.0,
        };
        assert_eq!(tiles_under(&beside), [(4_750_000, 2_800_000)]);
        let below = BoundingBox {
            min_e: 4_794_000.0,
            min_n: 2_799_900.0,
            max_e: 4_794_100.0,
            max_n: 2_799_997.0,
        };
        assert_eq!(tiles_under(&below), [(4_750_000, 2_750_000)]);
        // Within the cell beyond the line (a metre) the next tile counts, on either side.
        let just_north = BoundingBox {
            min_n: 2_800_000.5,
            max_n: 2_800_100.0,
            ..beside
        };
        assert_eq!(
            tiles_under(&just_north),
            [(4_750_000, 2_750_000), (4_750_000, 2_800_000)]
        );
        let just_south = BoundingBox {
            min_n: 2_799_900.0,
            max_n: 2_799_999.5,
            ..beside
        };
        assert_eq!(
            tiles_under(&just_south),
            [(4_750_000, 2_750_000), (4_750_000, 2_800_000)]
        );
    }

    /// The blocks of the last column and the last row of a tile reach beyond its cells; what lies
    /// there (-9999 in the file) is not copied into the window, which stays empty beside the tile.
    #[test]
    fn the_padding_of_the_last_blocks_stays_out_of_the_window() {
        // The south tile ends at the east at 4 794 499.5 and at the south at 2 799 800.5.
        let area = BoundingBox {
            min_e: 4_794_460.0,
            min_n: 2_799_790.0,
            max_e: 4_794_520.0,
            max_n: 2_799_830.0,
        };
        let fetcher = served();
        let (window, _) = read_window(&fetcher, Model::Terrain, &area, &mut |_| {}).unwrap();
        let (mut inside, mut outside) = (0, 0);
        for y in 0..window.grid.height {
            for x in 0..window.grid.width {
                let e = window.grid.west + (f64::from(x) + 0.5);
                let n = window.grid.north - (f64::from(y) + 0.5);
                let z = window.get(x, y);
                if e < 4_794_499.5 && n > 2_799_800.5 {
                    inside += 1;
                    assert!((z - terrain(e, n)).abs() < 1e-3, "({x}, {y}): {z}");
                } else {
                    outside += 1;
                    assert!(z.is_nan(), "({x}, {y}): {z}");
                }
            }
        }
        assert!(inside > 100 && outside > 100, "{inside} {outside}");
    }

    /// The padding of a tile that lies east of the window's cells does not cut into the tile
    /// beside it: the second tile (read later) ends 100 cells past its corner in a block of 128.
    #[test]
    fn the_padding_of_the_last_column_does_not_cut_into_the_tile_beside() {
        let fetcher = MapFetcher::default();
        // Two tiles over the line at 4 800 000: the one west of it has 300 cells from 4 799 800.5,
        // the one east of it 100 cells from 4 799 900.5 (so its padding lies over the first).
        let (north, height) = (2_810_100.5, 100);
        for (east, west, width) in [(4_750_000, 4_799_800.5, 300), (4_800_000, 4_799_900.5, 100)] {
            fetcher.insert(
                &tile_url(Model::Terrain, RELEASES[0], east, 2_800_000),
                super::testing::tile((west, north), (width, height), terrain),
            );
        }
        let area = BoundingBox {
            min_e: 4_799_950.0,
            min_n: 2_810_010.0,
            max_e: 4_800_050.0,
            max_n: 2_810_090.0,
        };
        let (window, _) = read_window(&fetcher, Model::Terrain, &area, &mut |_| {}).unwrap();
        for y in 0..window.grid.height {
            for x in 0..window.grid.width {
                let e = window.grid.west + (f64::from(x) + 0.5);
                let n = window.grid.north - (f64::from(y) + 0.5);
                assert!(
                    (window.get(x, y) - terrain(e, n)).abs() < 1e-3,
                    "({x}, {y}): {}",
                    window.get(x, y)
                );
            }
        }
    }

    /// The window of the two tiles under the area.
    fn window(model: Model) -> (Raster<f32>, Option<String>) {
        let fetcher = served();
        let mut lines = Vec::new();
        let read = read_window(
            &fetcher,
            model,
            &area_in_laea(Crs::Utm33, &area()).unwrap(),
            &mut |n| lines.push(n.id().to_string()),
        )
        .unwrap();
        assert_eq!(lines, ["progress-model-read"; 2]);
        read
    }

    /// The two tiles are joined without a gap, and the padding of the tile read last (the one in
    /// the north, whose last 8 rows of blocks lie over the other tile) does not cut into the
    /// tile read first.
    #[test]
    fn two_tiles_are_joined_without_the_padding_of_one_cutting_into_the_other() {
        let (window, year) = window(Model::Terrain);
        assert_eq!(window.grid.pixel_size, 1.0);
        // The newest release, 2025, even though the older one has a tile of the north.
        assert_eq!(year.as_deref(), Some("2025"));
        for y in 0..window.grid.height {
            for x in 0..window.grid.width {
                let e = window.grid.west + (f64::from(x) + 0.5);
                let n = window.grid.north - (f64::from(y) + 0.5);
                let z = window.get(x, y);
                assert!(
                    !z.is_nan(),
                    "({x}, {y}) of {}x{}",
                    window.grid.width,
                    window.grid.height
                );
                assert!((z - terrain(e, n)).abs() < 1e-3, "({x}, {y}): {z}");
            }
        }
    }

    /// A model whose newest release lacks a tile is read from the release before, and the year of
    /// the newest release read is the year of the window.
    #[test]
    fn a_tile_the_newest_release_lacks_is_read_from_the_one_before() {
        let (window, year) = window(Model::Surface);
        assert_eq!(year.as_deref(), Some("2025"));
        for y in 0..window.grid.height {
            for x in 0..window.grid.width {
                let e = window.grid.west + (f64::from(x) + 0.5);
                let n = window.grid.north - (f64::from(y) + 0.5);
                assert!(
                    (window.get(x, y) - surface(e, n)).abs() < 1e-3,
                    "({x}, {y})"
                );
            }
        }
        // The south tile only, from 2024: the year of the window is 2024.
        let fetcher = served();
        let (south, year) = read_window(
            &fetcher,
            Model::Surface,
            &BoundingBox {
                min_n: CENTRE.1 - 60.0,
                max_n: CENTRE.1 - 30.0,
                ..laea_box(30.0)
            },
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(year.as_deref(), Some("2024"));
        assert!(south.data.iter().all(|z| !z.is_nan()));
    }

    #[test]
    fn a_window_beside_every_tile_is_an_error_that_names_the_country() {
        let fetcher = served();
        // A cell of the grid of tiles that no release has: the service answers 404.
        let beside = BoundingBox {
            min_e: 4_200_000.0,
            min_n: 2_500_000.0,
            max_e: 4_200_050.0,
            max_n: 2_500_050.0,
        };
        let error = read_window(&fetcher, Model::Terrain, &beside, &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(error.contains("cover Austria only"), "{error}");
        assert!(error.contains("BEV ALS DGM"), "{error}");
    }

    /// A tile whose cells are not 1 m is refused with what the file has.
    #[test]
    fn a_tile_of_another_cell_size_is_refused_with_what_the_file_has() {
        use freemapper_sources::testing::{tiled_float_tiff_with, to_bigtiff};
        let fetcher = MapFetcher::default();
        let grid = GridSpec {
            west: 4_794_099.5,
            north: 2_810_100.5,
            pixel_size: 2.0,
            width: 100,
            height: 100,
        };
        let values = vec![1.0f32; 100 * 100];
        let bytes = to_bigtiff(&tiled_float_tiff_with(&grid, &values, 64, 3, None, 5));
        fetcher.insert(&url(Model::Terrain, "20250915", "north"), bytes);
        let error = read_window(&fetcher, Model::Terrain, &laea_box(30.0), &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(error.contains("cells of 2 m, not 1 m"), "{error}");
    }

    /// A file that is no tile freemapper can read says what it has, and a failing service is
    /// passed on.
    #[test]
    fn a_file_that_is_no_readable_tile_and_a_failing_service_are_errors() {
        let fetcher = MapFetcher::default();
        let north = url(Model::Terrain, "20250915", "north");
        fetcher.insert(
            &north,
            b"GIF89a not a tiff at all, more bytes to fill".to_vec(),
        );
        let error = read_window(&fetcher, Model::Terrain, &laea_box(30.0), &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("not a height tile freemapper can read: not a TIFF"),
            "{error}"
        );
        let broken = MapFetcher::default();
        broken.failing.borrow_mut().push(north);
        let error = read_window(&broken, Model::Terrain, &laea_box(30.0), &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(error.contains("503"), "{error}");
    }

    #[test]
    fn the_sample_is_bilinear_and_falls_back_to_the_nearest_cell_beside_a_hole() {
        let grid = GridSpec {
            west: 10.0,
            north: 20.0,
            pixel_size: 0.5,
            width: 8,
            height: 8,
        };
        // z = 1 east + 100 north: a slope in both directions, so that the axes cannot swap.
        let mut window = Raster::filled(grid, 0.0f32);
        for y in 0..8 {
            for x in 0..8 {
                let e = 10.0 + (f64::from(x) + 0.5) * 0.5;
                let n = 20.0 - (f64::from(y) + 0.5) * 0.5;
                window.set(x, y, (e + 100.0 * n) as f32);
            }
        }
        for (e, n) in [(11.3, 18.4), (10.6, 19.1), (13.4, 16.7)] {
            let z = sample_whole(&window, e, n).unwrap();
            assert!(
                (f64::from(z) - (e + 100.0 * n)).abs() < 1e-3,
                "({e}, {n}): {z}"
            );
        }
        // The last half cell on each side still has a value, from the cell that is there.
        let corner = sample_whole(&window, 13.9, 16.1).unwrap();
        assert_eq!(corner, window.get(7, 7));
        let corner = sample_whole(&window, 10.1, 19.9).unwrap();
        assert_eq!(corner, window.get(0, 0));
        // Outside: east, west, south and north of the window.
        assert_eq!(sample_whole(&window, 14.1, 18.0), None);
        assert_eq!(sample_whole(&window, 9.9, 18.0), None);
        assert_eq!(sample_whole(&window, 12.0, 15.9), None);
        assert_eq!(sample_whole(&window, 12.0, 20.1), None);
        // A hole: no value on it, the cell itself beside it.
        window.set(3, 3, f32::NAN);
        assert_eq!(sample_whole(&window, 11.75, 18.25), None);
        let beside = sample_whole(&window, 12.1, 18.25).unwrap();
        assert!((f64::from(beside) - f64::from(window.get(4, 3))).abs() < 1e-3);
    }

    #[test]
    fn the_warp_puts_a_slope_into_the_project_grid_cell_by_cell() {
        let (window, _) = window(Model::Terrain);
        let grid = GridSpec::covering(&area(), 1.0);
        let out = warp_into_project(&window, grid, Crs::Utm33);
        assert_eq!((out.grid.width, out.grid.height), (81, 81));
        for y in 0..grid.height {
            for x in 0..grid.width {
                let e = grid.west + (f64::from(x) + 0.5);
                let n = grid.north - (f64::from(y) + 0.5);
                let at = Laea::of_project(Crs::Utm33, e, n).unwrap();
                let z = out.get(x, y);
                assert!(
                    (z - terrain(at.easting, at.northing)).abs() < 1e-3,
                    "({x}, {y}): {z}"
                );
            }
        }
    }

    /// The cells of the project grid are placed by their size: a coarser grid reads the same
    /// slope at the middles of its own cells.
    #[test]
    fn the_warp_places_cells_of_every_size_by_their_middle() {
        let (window, _) = window(Model::Terrain);
        for size in [0.5, 2.0] {
            let grid = GridSpec::covering(&area(), size);
            let out = warp_into_project(&window, grid, Crs::Utm33);
            for y in 0..grid.height {
                for x in 0..grid.width {
                    let e = grid.west + (f64::from(x) + 0.5) * size;
                    let n = grid.north - (f64::from(y) + 0.5) * size;
                    let at = Laea::of_project(Crs::Utm33, e, n).unwrap();
                    let z = out.get(x, y);
                    assert!(
                        (z - terrain(at.easting, at.northing)).abs() < 1e-2,
                        "{size}: ({x}, {y}): {z}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_cell_that_has_no_position_on_the_globe_stays_empty() {
        let window = Raster::filled(window_grid(&laea_box(50.0)), 1.0f32);
        // Far outside every zone: the inverse has no answer.
        let grid = GridSpec {
            west: 1.0e12,
            north: 1.0e12,
            pixel_size: 1.0,
            width: 2,
            height: 2,
        };
        assert!(
            warp_into_project(&window, grid, Crs::Utm33)
                .data
                .iter()
                .all(|z| z.is_nan())
        );
    }

    fn fetch_into(
        fetcher: &dyn Fetcher,
        project: &mut TestProject,
        mode: FetchMode,
        skip_surface: bool,
    ) -> Result<(), AdapterError> {
        let cache = CacheDir::new(project.dir.join("cache"));
        let regions = Registry::new();
        let mut progress = |_| {};
        let mut env = AdapterEnv {
            fetcher,
            regions: &regions,
            cache: &cache,
            mode,
            today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            skip_surface,
            progress: &mut progress,
        };
        BevRasters::new().fetch(&mut env, project, &area())
    }

    /// Where basemap.at has no tile for a part of the map area, the run names the share: the
    /// image is white there, and nothing else says why.
    #[test]
    fn a_part_of_the_area_without_a_tile_is_told_with_its_share() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(&scratch.path().join("project"));
        let c = Crs::Utm33
            .inverse(freemapper_georef::crs::ProjectedPoint {
                easting: (area().min_e + area().max_e) / 2.0,
                northing: (area().min_n + area().max_n) / 2.0,
            })
            .unwrap();
        let row = (crate::orthophoto::mercator_pixels(c.lat, c.lon, 19).1 / 256.0).floor() as u32;
        // Only the row of tiles under the centre is served; the rows north and south are not.
        let fetcher = served();
        fetcher.prefixes.borrow_mut().clear();
        let image = image::RgbImage::from_pixel(256, 256, image::Rgb([10, 120, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode(image.as_raw(), 256, 256, image::ExtendedColorType::Rgb8)
            .unwrap();
        fetcher.insert_prefix(&format!("{}/19/{row}/", crate::orthophoto::URL), jpeg);
        let cache = CacheDir::new(project.dir.join("cache"));
        let regions = Registry::new();
        let mut notes = Vec::new();
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            skip_surface: false,
            progress: &mut |n| notes.push(n.to_string()),
        };
        BevRasters::new()
            .fetch(&mut env, &mut project, &area())
            .unwrap();
        let gaps: Vec<&String> = notes
            .iter()
            .filter(|n| n.contains("the orthophoto has no image for"))
            .collect();
        assert_eq!(gaps.len(), 1, "{notes:?}");
        assert!(
            gaps[0].starts_with("warning:") && !gaps[0].contains(" 0.0 %"),
            "{gaps:?}"
        );
        // The whole area served: no such line.
        let mut whole = TestProject::new(&scratch.path().join("whole"));
        let mut quiet = Vec::new();
        let cache = CacheDir::new(whole.dir.join("cache"));
        let mut env = AdapterEnv {
            fetcher: &served(),
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            skip_surface: false,
            progress: &mut |n| quiet.push(n.to_string()),
        };
        BevRasters::new()
            .fetch(&mut env, &mut whole, &area())
            .unwrap();
        assert!(quiet.iter().all(|n| !n.contains("no image")), "{quiet:?}");
    }

    fn stored(project: &TestProject, name: &str) -> Raster<f32> {
        let path = project.dir.join("data").join(name);
        let bytes = std::fs::read(&path).unwrap();
        let world = std::fs::read_to_string(path.with_extension("tfw")).unwrap();
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(bytes)).unwrap();
        let (width, height) = decoder.dimensions().unwrap();
        let tiff::decoder::DecodingResult::F32(data) = decoder.read_image().unwrap() else {
            panic!("not Float32");
        };
        Raster {
            grid: GridSpec::from_world_file(&world, width, height).unwrap(),
            data,
        }
    }

    #[test]
    fn a_fetch_stores_the_terrain_the_surface_and_the_orthophoto_of_the_area() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(&scratch.path().join("project"));
        fetch_into(&served(), &mut project, FetchMode::Online, false).unwrap();
        for file in [
            "dgm1.tif",
            "dgm1.tfw",
            "dom1.tif",
            "dom1.tfw",
            "orthophoto-wms.jpg",
            "orthophoto-wms.jgw",
        ] {
            assert!(project.dir.join("data").join(file).exists(), "{file}");
        }
        assert!(project.orthophoto.is_some());
        // The records name the year of the newest release of each model.
        assert_eq!(
            project.terrain.as_ref().unwrap().date.as_deref(),
            Some("2025")
        );
        assert_eq!(
            project.surface.as_ref().unwrap().date.as_deref(),
            Some("2025")
        );
        let (dgm, dom) = (stored(&project, "dgm1.tif"), stored(&project, "dom1.tif"));
        assert_eq!(dgm.grid, GridSpec::covering(&area(), 1.0));
        assert_eq!(dom.grid, dgm.grid);
        for y in [0, 40, 80] {
            for x in [0, 33, 80] {
                let e = dgm.grid.west + f64::from(x) + 0.5;
                let n = dgm.grid.north - f64::from(y) - 0.5;
                let at = Laea::of_project(Crs::Utm33, e, n).unwrap();
                assert!((dgm.get(x, y) - terrain(at.easting, at.northing)).abs() < 1e-3);
                assert!((dom.get(x, y) - surface(at.easting, at.northing)).abs() < 1e-3);
            }
        }
        // The orthophoto came from the tiles of basemap.at, once each.
        let image = image::open(project.dir.join("data/orthophoto-wms.jpg"))
            .unwrap()
            .into_rgb8();
        let [r, g, b] = image.get_pixel(image.width() / 2, image.height() / 2).0;
        assert!(g > 90 && r < 40 && b < 60, "{r} {g} {b}");
    }

    #[test]
    fn an_offline_fetch_keeps_what_an_online_one_stored_and_asks_for_it_otherwise() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(&scratch.path().join("project"));
        // Nothing stored: the error says the model must be fetched online.
        let nothing = MapFetcher::default();
        assert!(fetch_into(&nothing, &mut project, FetchMode::Offline, false).is_err());
        fetch_into(&served(), &mut project, FetchMode::Online, false).unwrap();
        let before = std::fs::read(project.dir.join("data/dgm1.tif")).unwrap();
        // Offline, without any answer from the services, the files stay as they were.
        fetch_into(&nothing, &mut project, FetchMode::Offline, false).unwrap();
        assert_eq!(
            std::fs::read(project.dir.join("data/dgm1.tif")).unwrap(),
            before
        );
        assert!(project.terrain.is_some() && project.surface.is_some());
    }

    #[test]
    fn a_run_without_the_surface_model_leaves_its_file_alone() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(&scratch.path().join("project"));
        fetch_into(&served(), &mut project, FetchMode::Online, true).unwrap();
        assert!(project.dir.join("data/dgm1.tif").exists());
        assert!(!project.dir.join("data/dom1.tif").exists());
        assert!(project.surface.is_none());
    }

    #[test]
    fn a_fetch_beside_every_tile_fails_with_the_message_about_the_country() {
        let scratch = tempfile::tempdir().unwrap();
        let project = TestProject::new(&scratch.path().join("project"));
        // The services answer for the two tiles of Vienna only; an area in the Tyrol has none.
        let tyrol = Crs::Utm32.forward(LatLon {
            lat: 47.1,
            lon: 11.0,
        });
        let bbox = BoundingBox {
            min_e: tyrol.easting,
            min_n: tyrol.northing,
            max_e: tyrol.easting + 50.0,
            max_n: tyrol.northing + 50.0,
        };
        let result = fetch_model(
            &served(),
            Model::Terrain,
            &Site {
                mode: FetchMode::Online,
                crs: Crs::Utm32,
                bbox: &bbox,
            },
            (&project.dir, &project.dir.join("data/dgm1.tif")),
            &mut |_| {},
        );
        let text = result.unwrap_err().to_string();
        assert!(text.contains("tile holds a height"), "{text}");
    }

    /// Offline, a model stored for another area is refused; one that covers it is kept.
    #[test]
    fn offline_a_stored_model_must_cover_the_area() {
        let scratch = tempfile::tempdir().unwrap();
        let project = TestProject::new(&scratch.path().join("project"));
        let out = project.dir.join("data/dgm1.tif");
        let site = |bbox: &BoundingBox| {
            fetch_model(
                &MapFetcher::default(),
                Model::Terrain,
                &Site {
                    mode: FetchMode::Offline,
                    crs: Crs::Utm33,
                    bbox,
                },
                (&project.dir, &out),
                &mut |_| {},
            )
        };
        let bbox = area();
        assert!(site(&bbox).is_err());
        fetch_model(
            &served(),
            Model::Terrain,
            &Site {
                mode: FetchMode::Online,
                crs: Crs::Utm33,
                bbox: &bbox,
            },
            (&project.dir, &out),
            &mut |_| {},
        )
        .unwrap();
        assert!(site(&bbox).is_ok());
        let wider = BoundingBox {
            max_e: bbox.max_e + 500.0,
            ..bbox
        };
        assert!(site(&wider).is_err());
    }

    #[test]
    fn the_estimate_names_the_three_rasters_per_square_kilometre() {
        let rasters = BevRasters::new();
        let cache = CacheDir::new(std::env::temp_dir().join("freemapper-at-estimate"));
        let bbox = BoundingBox {
            min_e: 600_000.0,
            min_n: 5_340_000.0,
            max_e: 602_000.0,
            max_n: 5_342_000.0,
        };
        let estimate = rasters.estimate(
            &EstimateArea {
                // The map's own grid decides, not the grid of the boundaries.
                region_bbox: RegionBox::in_region_crs(laea_box(1.0)),
                map_bbox: bbox,
                today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(estimate.len(), 3);
        // 4 km²: 4 MB per km² of each model, the orthophoto at 6 MB per km².
        assert!((estimate[0].megabytes - 16.0).abs() < 1e-9);
        assert!((estimate[1].megabytes - 24.0).abs() < 1e-9);
        assert!((estimate[2].megabytes - 16.0).abs() < 1e-9);
        assert!(estimate[0].what.contains("BEV terrain model"));
        assert!(estimate[1].what.contains("basemap.at orthophoto"));
        assert!(estimate[2].what.contains("BEV surface model"));
        assert_eq!(rasters.provider().id, AdapterId::built_in(PROVIDER));
    }
}
