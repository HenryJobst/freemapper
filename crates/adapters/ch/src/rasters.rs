// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Switzerland from swisstopo (ADR 0208): the terrain model swissALTI3D and the
//! surface model swissSURFACE3D as 1 km cloud-optimised GeoTIFFs of Float32 in LV95 (EPSG:2056,
//! 0.5 m cells), found through the STAC API of the federal geoportal and read by range, so that a
//! map area costs the blocks it needs and not the 16 MB of a tile. The blocks are mosaicked into
//! one LV95 window and warped into the grid of the project (UTM 32, 1 m) ([`warp_into_project`]).
//! The orthophoto SWISSIMAGE comes from the WMS of the geoportal, which answers EPSG:25832
//! itself.

use std::borrow::Cow;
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
use freemapper_sources::float_tiff::{require_stored, write_float_raster};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{fetch_area_heights, fetch_wms_orthophoto};
use freemapper_sources::stac::{self, StacItem};
use freemapper_sources::tiff_range::{TiledTiff, read_blocks, read_layout};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

use crate::lv95::Lv95;

/// The id of the provider.
pub const PROVIDER: &str = "swisstopo";

/// The host of the tiles and of the STAC API.
pub const DATA_HOST: &str = "data.geo.admin.ch";

/// The host of the WMS of the federal geoportal.
pub const WMS_HOST: &str = "wms.geo.admin.ch";

/// The STAC API of the federal geoportal.
pub const STAC_API: &str = "https://data.geo.admin.ch/api/stac/v0.9";

/// The collection of the terrain model swissALTI3D.
pub const TERRAIN_COLLECTION: &str = "ch.swisstopo.swissalti3d";

/// The collection of the raster of the surface model swissSURFACE3D.
pub const SURFACE_COLLECTION: &str = "ch.swisstopo.swisssurface3d-raster";

/// The WMS of SWISSIMAGE, asked for EPSG:25832: the server reprojects, so no tile is warped.
pub const WMS: WmsService = WmsService {
    url: Cow::Borrowed("https://wms.geo.admin.ch/"),
    layer: Cow::Borrowed("ch.swisstopo.images-swissimage"),
    crs: Crs::Utm32,
    extra: Cow::Borrowed(""),
    max_px: 4000,
};

/// The cells of the project grid, in metres.
const PROJECT_PIXEL_M: f64 = 1.0;
/// The margin around the area read from the tiles, in metres, so that the warp has cells on
/// every side of the area's edge.
const MARGIN_M: f64 = 5.0;
/// An area of more km² than this is read from the 2 m tiles: the 0.5 m window would hold more
/// than 100 million cells.
const FINE_LIMIT_KM2: f64 = 25.0;
/// MB of 0.5 m tile blocks per km², measured on `swissalti3d_2019_2599-1198` (16.0 MB for 1 km²,
/// LZW), with room for the blocks that reach beyond the area.
const FINE_MB_PER_KM2: f64 = 18.0;
/// MB of 2 m tile blocks per km² (1.0 MB for 1 km²).
const COARSE_MB_PER_KM2: f64 = 1.5;
/// MB of the orthophoto per km² at 0.25 m (JPEG).
const ORTHOPHOTO_MB_PER_KM2: f64 = 8.0;

/// A height model of swisstopo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// swissALTI3D, the terrain.
    Terrain,
    /// swissSURFACE3D, the surface with trees and buildings.
    Surface,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "terrain model (swisstopo swissALTI3D)",
            Self::Surface => "surface model (swisstopo swissSURFACE3D)",
        }
    }

    fn collection(self) -> &'static str {
        match self {
            Self::Terrain => TERRAIN_COLLECTION,
            Self::Surface => SURFACE_COLLECTION,
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::Terrain => "swisstopo swissALTI3D",
            Self::Surface => "swisstopo swissSURFACE3D",
        }
    }
}

/// The cell size, in metres, a window of `lv95` is read at.
fn resolution(lv95: &BoundingBox) -> f64 {
    if lv95.width() * lv95.height() / 1.0e6 > FINE_LIMIT_KM2 {
        2.0
    } else {
        0.5
    }
}

/// `bbox` (in `crs`) as a box in LV95 with a small margin; `None` when a corner has no position
/// on the globe.
pub fn area_in_lv95(crs: Crs, bbox: &BoundingBox) -> Option<BoundingBox> {
    let mut out: Option<BoundingBox> = None;
    // The four corners: the area is small against the country, so its edges bulge by less than
    // the margin in LV95.
    for (e, n) in [
        (bbox.min_e, bbox.min_n),
        (bbox.min_e, bbox.max_n),
        (bbox.max_e, bbox.min_n),
        (bbox.max_e, bbox.max_n),
    ] {
        let p = Lv95::of_project(crs, e, n)?;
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
    out.map(|b| BoundingBox {
        min_e: b.min_e - MARGIN_M,
        min_n: b.min_n - MARGIN_M,
        max_e: b.max_e + MARGIN_M,
        max_n: b.max_n + MARGIN_M,
    })
}

/// The corners of an LV95 box as a box in degrees: west, south, east, north.
pub(crate) fn degrees(lv95: &BoundingBox) -> [f64; 4] {
    let mut out: Option<[f64; 4]> = None;
    for (easting, northing) in [
        (lv95.min_e, lv95.min_n),
        (lv95.min_e, lv95.max_n),
        (lv95.max_e, lv95.min_n),
        (lv95.max_e, lv95.max_n),
    ] {
        let at = Lv95 { easting, northing }.inverse();
        let [w, s, e, n] = out.get_or_insert([at.lon, at.lat, at.lon, at.lat]);
        *w = w.min(at.lon);
        *s = s.min(at.lat);
        *e = e.max(at.lon);
        *n = n.max(at.lat);
    }
    out.unwrap_or([0.0; 4])
}

/// The tile of an item, `2599-1198`: the last part of its id.
pub(crate) fn cell(item: &StacItem) -> &str {
    item.id.rsplit('_').next().unwrap_or(&item.id)
}

/// The file of `item` at `res` metres: the GeoTIFF whose name carries the cell size.
fn asset_at(item: &StacItem, res: f64) -> Option<&str> {
    let token = if res.fract() == 0.0 {
        format!("_{}_2056", res as u32)
    } else {
        format!("_{res}_2056")
    };
    item.assets
        .iter()
        .find(|(name, _)| name.ends_with(".tif") && name.contains(&token))
        .map(|(_, asset)| asset.href.as_str())
}

/// The newest item of each cell. The catalogue keeps the flights of earlier years beside the
/// newest.
pub(crate) fn newest_per_cell(items: Vec<StacItem>) -> Vec<StacItem> {
    let mut chosen: Vec<StacItem> = Vec::new();
    for item in items {
        match chosen.iter_mut().find(|c| cell(c) == cell(&item)) {
            Some(held) if item.datetime > held.datetime => *held = item,
            Some(_) => {}
            None => chosen.push(item),
        }
    }
    chosen.sort_by(|a, b| cell(a).cmp(cell(b)));
    chosen
}

/// The blocks of `layout` that lie under `bbox` (LV95), row by row.
fn blocks_under(layout: &TiledTiff, bbox: &BoundingBox) -> Vec<usize> {
    let bounds = layout.grid().bounds();
    let overlaps = bbox.min_e < bounds.max_e
        && bbox.max_e > bounds.min_e
        && bbox.min_n < bounds.max_n
        && bbox.max_n > bounds.min_n;
    if !overlaps {
        return Vec::new();
    }
    let pixel = layout.grid().pixel_size;
    let across = layout.blocks_across();
    let down = layout.height.div_ceil(layout.block_height);
    let column = |e: f64| {
        ((e - bounds.min_e) / (f64::from(layout.block_width) * pixel))
            .floor()
            .clamp(0.0, f64::from(across - 1)) as u32
    };
    let row = |n: f64| {
        ((bounds.max_n - n) / (f64::from(layout.block_height) * pixel))
            .floor()
            .clamp(0.0, f64::from(down - 1)) as u32
    };
    let (x0, x1) = (column(bbox.min_e), column(bbox.max_e - 1e-9));
    let (y0, y1) = (row(bbox.max_n), row(bbox.min_n + 1e-9));
    let mut blocks = Vec::new();
    for by in y0..=y1 {
        for bx in x0..=x1 {
            blocks.push((by * across + bx) as usize);
        }
    }
    blocks
}

/// The blocks under `lv95` of the tiles `items` (at `res`), as one raster in LV95. Cells no tile
/// covers, and NoData, stay `NaN`. The second value is the year of the newest flight.
fn read_window(
    fetcher: &dyn Fetcher,
    items: &[StacItem],
    res: f64,
    lv95: &BoundingBox,
    progress: &mut dyn FnMut(Note),
    label: &str,
) -> Result<(Raster<f32>, Option<String>), FetchError> {
    let mut window = Raster::filled(GridSpec::covering(lv95, res), f32::NAN);
    let mut date: Option<String> = None;
    for item in items {
        let Some(url) = asset_at(item, res) else {
            continue;
        };
        let layout = match read_layout(fetcher, url)? {
            Ok(layout) => layout,
            Err(why) => {
                return Err(FetchError::Http {
                    url: url.to_string(),
                    message: format!("not a height tile freemapper can read: {why}"),
                });
            }
        };
        let grid = layout.grid();
        if grid.pixel_size.to_bits() != res.to_bits() {
            return Err(FetchError::Http {
                url: url.to_string(),
                message: format!(
                    "not a height tile freemapper can read: cells of {} m, not {res} m",
                    grid.pixel_size
                ),
            });
        }
        let blocks = blocks_under(&layout, lv95);
        if blocks.is_empty() {
            continue;
        }
        progress(freemapper_adapter_api::note!(
            "progress-model-read",
            model = freemapper_adapter_api::note::model(&format!("{label} {}", cell(item)))
        ));
        let read = read_blocks(fetcher, url, &layout, &blocks)?;
        let across = layout.blocks_across();
        for (index, values) in read {
            let (x0, y0) = (
                (index as u32 % across) * layout.block_width,
                (index as u32 / across) * layout.block_height,
            );
            // The block without the padding of the last row and column of blocks, which would
            // write NoData over the neighbouring tile.
            let block = GridSpec {
                west: grid.west + f64::from(x0) * res,
                north: grid.north - f64::from(y0) * res,
                pixel_size: res,
                width: layout.block_width.min(layout.width - x0),
                height: layout.block_height.min(layout.height - y0),
            };
            window
                .paste_with(&block, |x, y| values[(y * layout.block_width + x) as usize])
                .map_err(|e| FetchError::Http {
                    url: url.to_string(),
                    message: e.to_string(),
                })?;
        }
        date = date.max(
            item.datetime
                .as_deref()
                .map(|d| d.chars().take(4).collect::<String>()),
        );
    }
    if window.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: STAC_API.to_string(),
            message: format!(
                "no {label} tile holds a height inside the map area; the models of swisstopo \
                 cover Switzerland and Liechtenstein only"
            ),
        });
    }
    Ok((window, date))
}

/// The height of `src` (in LV95) at a position, bilinear between the four cells around it, or
/// the nearest cell when one of the four holds nothing; `None` outside the window or on NoData.
fn sample(src: &Raster<f32>, easting: f64, northing: f64) -> Option<f32> {
    let g = &src.grid;
    let fx = (easting - g.west) / g.pixel_size;
    let fy = (g.north - northing) / g.pixel_size;
    if !(0.0..f64::from(g.width)).contains(&fx) || !(0.0..f64::from(g.height)).contains(&fy) {
        return None;
    }
    let nearest = src.get(fx as u32, fy as u32);
    let (gx, gy) = (fx - 0.5, fy - 0.5);
    let (x0, y0) = (gx.floor(), gy.floor());
    let (tx, ty) = (gx - x0, gy - y0);
    let at = |dx: f64, dy: f64| {
        let x = (x0 + dx).clamp(0.0, f64::from(g.width - 1)) as u32;
        let y = (y0 + dy).clamp(0.0, f64::from(g.height - 1)) as u32;
        src.get(x, y)
    };
    let (a, b, c, d) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0), at(1.0, 1.0));
    if [a, b, c, d].iter().any(|z| z.is_nan()) {
        return (!nearest.is_nan()).then_some(nearest);
    }
    let top = f64::from(a) * (1.0 - tx) + f64::from(b) * tx;
    let bottom = f64::from(c) * (1.0 - tx) + f64::from(d) * tx;
    Some((top * (1.0 - ty) + bottom * ty) as f32)
}

/// The window `src` (in LV95) on `grid` of the project CRS `crs`: the warp runs backwards, every
/// cell of the project grid is projected to LV95 and read there. `NaN` where `src` holds nothing.
pub fn warp_into_project(src: &Raster<f32>, grid: GridSpec, crs: Crs) -> Raster<f32> {
    let mut out = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
            let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
            let Some(at) = Lv95::of_project(crs, e, n) else {
                continue;
            };
            if let Some(z) = sample(src, at.easting, at.northing) {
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
    let lv95 = area_in_lv95(crs, &grid.bounds()).ok_or_else(|| FetchError::Http {
        url: STAC_API.to_string(),
        message: "the map area has no position in LV95".to_string(),
    })?;
    let res = resolution(&lv95);
    let items = newest_per_cell(stac::search(
        fetcher,
        STAC_API,
        model.collection(),
        degrees(&lv95),
        100,
    )?);
    let (window, date) = read_window(fetcher, &items, res, &lv95, progress, model.source())?;
    let raster = warp_into_project(&window, grid, crs);
    write_float_raster(&raster, root, out, model.source())?;
    Ok(HeightModel {
        date,
        ..HeightModel::default()
    })
}

/// The rasters of swisstopo: requested for the area and stored in the project folder.
pub struct SwisstopoRasters {
    info: ProviderInfo,
}

impl SwisstopoRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "swisstopo-swissalti3d".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for SwisstopoRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for SwisstopoRasters {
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
        // The WMS names no flight date; a stored image is renewed after 30 days.
        let flight = || None;
        fetch_wms_orthophoto(
            env,
            project,
            bbox,
            (&OrthophotoSource::Wms(WMS), "swisstopo", &flight, None),
        )?;
        let root = project.dir().to_path_buf();
        let site = Site { mode, crs, bbox };
        fetch_area_heights(
            env,
            project,
            bbox,
            "switzerland",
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

    /// The area at the sizes the tiles are read: heights at 0.5 m (2 m for a large area), the
    /// orthophoto as JPEG.
    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        // The map's own grid: the areas of the two UTM grids differ by a few per cent.
        let b = &area.map_bbox;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let per_km2 = if km2 > FINE_LIMIT_KM2 {
            COARSE_MB_PER_KM2
        } else {
            FINE_MB_PER_KM2
        };
        let item = |what: &str, per_km2: f64, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes: (km2 * per_km2).max(0.1),
            cached: false,
            part,
            store: Store::Project,
        };
        vec![
            item(
                "swisstopo terrain model (swissALTI3D)",
                per_km2,
                Part::Terrain,
            ),
            item(
                "swisstopo orthophoto (SWISSIMAGE)",
                ORTHOPHOTO_MB_PER_KM2,
                Part::Orthophoto,
            ),
            item(
                "swisstopo surface model (swissSURFACE3D)",
                per_km2,
                Part::Surface,
            ),
        ]
    }
}

/// Synthetic tiles, services and projects for the tests of this crate.
#[cfg(test)]
pub(crate) mod testing {
    use std::path::{Path, PathBuf};

    use freemapper_adapter_api::error::AdapterError;
    use freemapper_adapter_api::project::{RasterProject, RasterRecords};
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
    use freemapper_sources::raster::GridSpec;
    use freemapper_sources::testing::tiled_float_tiff_with;
    use freemapper_sources::wms::ORTHOPHOTO_PIXEL_M;

    use super::{STAC_API, SURFACE_COLLECTION, TERRAIN_COLLECTION};

    /// The height of the synthetic terrain at an LV95 position: a plane that rises with both
    /// coordinates, so that a mix-up of the axes shows.
    pub fn terrain(e: f64, n: f64) -> f32 {
        ((e - 2_599_900.0) * 0.01 + (n - 1_199_900.0) * 0.02) as f32
    }

    /// The synthetic surface: the terrain and 10 m.
    pub fn surface(e: f64, n: f64) -> f32 {
        terrain(e, n) + 10.0
    }

    /// A map area of 80 m by 80 m around the old observatory of Bern, in UTM 32.
    pub fn area() -> BoundingBox {
        let c = Crs::Utm32.forward(LatLon {
            lat: 46.9511,
            lon: 7.4386,
        });
        BoundingBox {
            min_e: c.easting - 40.0,
            min_n: c.northing - 40.0,
            max_e: c.easting + 40.0,
            max_n: c.northing + 40.0,
        }
    }

    /// A tile of 100 m by 100 m (200 cells of 0.5 m, in blocks of 64: the last row and column of
    /// blocks are padding) with its north-west corner at (`west`, `north`) in LV95.
    pub fn tile(west: f64, north: f64, height: fn(f64, f64) -> f32) -> Vec<u8> {
        let grid = GridSpec {
            west,
            north,
            pixel_size: 0.5,
            width: 200,
            height: 200,
        };
        let mut values = Vec::new();
        for y in 0..200 {
            for x in 0..200 {
                values.push(height(
                    west + (f64::from(x) + 0.5) * 0.5,
                    north - (f64::from(y) + 0.5) * 0.5,
                ));
            }
        }
        tiled_float_tiff_with(&grid, &values, 64, 1, None, 5)
    }

    /// The four tiles around (2 600 000, 1 200 000): the cell, its north-west corner. The names
    /// are made up so that a tile in the east is read before its neighbour in the west and a
    /// tile in the north after its neighbour in the south: the padding of a block that is not
    /// cut off would then write NoData over the neighbour in both directions.
    pub const CELLS: [(&str, f64, f64); 4] = [
        ("2601-1199", 2_599_900.0, 1_200_000.0),
        ("2600-1199", 2_600_000.0, 1_200_000.0),
        ("2601-1200", 2_599_900.0, 1_200_100.0),
        ("2600-1200", 2_600_000.0, 1_200_100.0),
    ];

    fn item(product: &str, year: u32, cell: &str) -> String {
        let id = format!("{product}_{year}_{cell}");
        format!(
            r#"{{"id":"{id}","collection":"x","properties":{{"datetime":"{year}-01-01T00:00:00Z"}},
            "assets":{{"{id}_0.5_2056_5728.tif":{{"href":"https://data.geo.admin.ch/{id}_0.5.tif",
            "type":"image/tiff"}},"{id}_0.5_2056_5728.xyz.zip":{{"href":"https://data.geo.admin.ch/{id}.zip"}}}}}}"#
        )
    }

    fn search_answer(items: &[String]) -> Vec<u8> {
        format!(
            r#"{{"type":"FeatureCollection","features":[{}],"links":[]}}"#,
            items.join(",")
        )
        .into_bytes()
    }

    /// The services of swisstopo for the four tiles: both catalogues, with an older flight of
    /// one cell that is not served (so choosing it fails), the tiles and the WMS answer.
    pub fn served() -> MapFetcher {
        let fetcher = MapFetcher::default();
        for (product, collection, year, height) in [
            (
                "swissalti3d",
                TERRAIN_COLLECTION,
                2019,
                terrain as fn(f64, f64) -> f32,
            ),
            (
                "swisssurface3d-raster",
                SURFACE_COLLECTION,
                2023,
                surface as fn(f64, f64) -> f32,
            ),
        ] {
            let mut items: Vec<String> = CELLS
                .iter()
                .map(|(cell, _, _)| item(product, year, cell))
                .collect();
            // An older flight of one cell, listed after the newest: never read.
            items.push(item(product, year - 4, CELLS[3].0));
            fetcher.insert_prefix(
                &format!("{STAC_API}/search?collections={collection}"),
                search_answer(&items),
            );
            for (cell, west, north) in CELLS {
                fetcher.insert(
                    &format!("https://data.geo.admin.ch/{product}_{year}_{cell}_0.5.tif"),
                    tile(west, north, height),
                );
            }
        }
        let grid = GridSpec::covering(&area(), ORTHOPHOTO_PIXEL_M);
        let image = image::RgbImage::from_pixel(grid.width, grid.height, image::Rgb([10, 120, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode(
                image.as_raw(),
                grid.width,
                grid.height,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        fetcher.insert_prefix("https://wms.geo.admin.ch/?", jpeg);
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

        fn region_bbox(&self) -> BoundingBox {
            area()
        }

        fn crs(&self) -> Crs {
            Crs::Utm32
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::LatLon;
    use freemapper_sources::stac::StacAsset;

    use super::testing::{TestProject, area, served, surface, terrain, tile};
    use super::*;

    fn item(id: &str, datetime: &str) -> StacItem {
        StacItem {
            id: id.to_string(),
            collection: TERRAIN_COLLECTION.to_string(),
            datetime: Some(datetime.to_string()),
            bbox_proj: None,
            properties: serde_json::Value::Null,
            assets: std::collections::BTreeMap::from([
                (
                    format!("{id}_0.5_2056_5728.tif"),
                    StacAsset {
                        href: format!("https://data.geo.admin.ch/{id}_0.5.tif"),
                        size: None,
                        media_type: None,
                    },
                ),
                (
                    format!("{id}_2_2056_5728.tif"),
                    StacAsset {
                        href: format!("https://data.geo.admin.ch/{id}_2.tif"),
                        size: None,
                        media_type: None,
                    },
                ),
                (
                    format!("{id}_0.5_2056_5728.xyz.zip"),
                    StacAsset {
                        href: format!("https://data.geo.admin.ch/{id}.zip"),
                        size: None,
                        media_type: None,
                    },
                ),
            ]),
        }
    }

    fn ids(items: &[StacItem]) -> Vec<&str> {
        items.iter().map(|i| i.id.as_str()).collect()
    }

    fn lv95_box(width: f64, height: f64) -> BoundingBox {
        BoundingBox {
            min_e: 2_600_000.0,
            min_n: 1_200_000.0,
            max_e: 2_600_000.0 + width,
            max_n: 1_200_000.0 + height,
        }
    }

    #[test]
    fn the_models_are_named_for_the_log_the_record_and_the_catalogue() {
        assert_eq!(
            Model::Terrain.label(),
            "terrain model (swisstopo swissALTI3D)"
        );
        assert_eq!(
            Model::Surface.label(),
            "surface model (swisstopo swissSURFACE3D)"
        );
        assert_eq!(Model::Terrain.source(), "swisstopo swissALTI3D");
        assert_eq!(Model::Surface.source(), "swisstopo swissSURFACE3D");
        assert_eq!(Model::Terrain.collection(), "ch.swisstopo.swissalti3d");
        assert_eq!(
            Model::Surface.collection(),
            "ch.swisstopo.swisssurface3d-raster"
        );
    }

    #[test]
    fn the_newest_flight_of_a_cell_is_chosen_whatever_the_order_and_the_cells_are_sorted() {
        let older_first = newest_per_cell(vec![
            item("swissalti3d_2019_2599-1198", "2019-01-01T00:00:00Z"),
            item("swissalti3d_2025_2599-1198", "2025-01-01T00:00:00Z"),
        ]);
        assert_eq!(ids(&older_first), ["swissalti3d_2025_2599-1198"]);
        let newer_first = newest_per_cell(vec![
            item("swissalti3d_2025_2599-1198", "2025-01-01T00:00:00Z"),
            item("swissalti3d_2019_2599-1198", "2019-01-01T00:00:00Z"),
        ]);
        assert_eq!(ids(&newer_first), ["swissalti3d_2025_2599-1198"]);
        // The same date twice: the first one stays.
        let same = newest_per_cell(vec![
            item("swissalti3d_a_2599-1198", "2025-01-01T00:00:00Z"),
            item("swissalti3d_b_2599-1198", "2025-01-01T00:00:00Z"),
        ]);
        assert_eq!(ids(&same), ["swissalti3d_a_2599-1198"]);
        let sorted = newest_per_cell(vec![
            item("swissalti3d_2019_2600-1198", "2019-01-01T00:00:00Z"),
            item("swissalti3d_2019_2599-1198", "2019-01-01T00:00:00Z"),
        ]);
        assert_eq!(
            ids(&sorted),
            ["swissalti3d_2019_2599-1198", "swissalti3d_2019_2600-1198"]
        );
    }

    #[test]
    fn the_file_of_a_cell_size_is_the_tiff_and_not_the_xyz_archive() {
        let i = item("swissalti3d_2019_2599-1198", "2019-01-01T00:00:00Z");
        assert_eq!(
            asset_at(&i, 0.5),
            Some("https://data.geo.admin.ch/swissalti3d_2019_2599-1198_0.5.tif")
        );
        assert_eq!(
            asset_at(&i, 2.0),
            Some("https://data.geo.admin.ch/swissalti3d_2019_2599-1198_2.tif")
        );
        assert_eq!(asset_at(&i, 1.0), None);
    }

    #[test]
    fn an_area_over_25_square_kilometres_is_read_from_the_coarse_tiles() {
        assert_eq!(resolution(&lv95_box(5_000.0, 5_000.0)), 0.5);
        assert_eq!(resolution(&lv95_box(5_000.0, 5_001.0)), 2.0);
        assert_eq!(resolution(&lv95_box(3_000.0, 3_000.0)), 0.5);
    }

    #[test]
    fn the_lv95_box_of_an_area_is_its_corners_with_a_margin_of_five_metres() {
        let bbox = area();
        let corner = |e, n| Lv95::of_project(Crs::Utm32, e, n).unwrap();
        let corners = [
            corner(bbox.min_e, bbox.min_n),
            corner(bbox.min_e, bbox.max_n),
            corner(bbox.max_e, bbox.min_n),
            corner(bbox.max_e, bbox.max_n),
        ];
        let low = |f: fn(&Lv95) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
        let high = |f: fn(&Lv95) -> f64| corners.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        let lv95 = area_in_lv95(Crs::Utm32, &bbox).unwrap();
        assert!((lv95.min_e - (low(|p| p.easting) - 5.0)).abs() < 1e-6);
        assert!((lv95.min_n - (low(|p| p.northing) - 5.0)).abs() < 1e-6);
        assert!((lv95.max_e - (high(|p| p.easting) + 5.0)).abs() < 1e-6);
        assert!((lv95.max_n - (high(|p| p.northing) + 5.0)).abs() < 1e-6);
        // Around the observatory, about 80 m wide and a little more for the turn of the grids.
        assert!(lv95.width() > 90.0 && lv95.width() < 100.0, "{lv95:?}");
        assert!(lv95.height() > 90.0 && lv95.height() < 100.0, "{lv95:?}");
    }

    #[test]
    fn the_degrees_of_an_lv95_box_hold_the_observatory() {
        let [w, s, e, n] = degrees(&area_in_lv95(Crs::Utm32, &area()).unwrap());
        assert!(w < 7.4386 && 7.4386 < e && s < 46.9511 && 46.9511 < n);
        assert!(e - w < 0.002 && n - s < 0.002, "{w} {s} {e} {n}");
    }

    /// The layout of a synthetic tile with its north-west corner at 2 600 000, 1 200 100.
    fn layout() -> TiledTiff {
        let fetcher = MapFetcher::default();
        fetcher.insert("https://x/t.tif", tile(2_600_000.0, 1_200_100.0, terrain));
        read_layout(&fetcher, "https://x/t.tif").unwrap().unwrap()
    }

    #[test]
    fn the_blocks_under_a_box_are_those_it_touches_row_by_row() {
        let layout = layout();
        // 200 cells in blocks of 64: four by four blocks of 32 m, the last of 4 m.
        assert_eq!(layout.blocks_across(), 4);
        let inside = |e0: f64, n0: f64, e1: f64, n1: f64| {
            blocks_under(
                &layout,
                &BoundingBox {
                    min_e: e0,
                    min_n: n0,
                    max_e: e1,
                    max_n: n1,
                },
            )
        };
        // The whole tile.
        assert_eq!(
            inside(2_599_000.0, 1_199_000.0, 2_601_000.0, 1_201_000.0),
            (0..16).collect::<Vec<usize>>()
        );
        // The north-west block alone.
        assert_eq!(
            inside(2_600_001.0, 1_200_070.0, 2_600_010.0, 1_200_099.0),
            [0]
        );
        // The block east of it and the one below, over a box that crosses both borders.
        assert_eq!(
            inside(2_600_030.0, 1_200_060.0, 2_600_040.0, 1_200_070.0),
            [0, 1, 4, 5]
        );
        // The south-east corner block.
        assert_eq!(
            inside(2_600_099.0, 1_200_001.0, 2_600_100.0, 1_200_002.0),
            [15]
        );
        // A box that ends exactly on a border of a block does not touch the next one.
        assert_eq!(
            inside(2_600_000.0, 1_200_068.0, 2_600_032.0, 1_200_100.0),
            [0]
        );
        // Beside the tile on each side, and touching its edge: nothing.
        assert!(inside(2_599_900.0, 1_200_000.0, 2_600_000.0, 1_200_100.0).is_empty());
        assert!(inside(2_600_100.0, 1_200_000.0, 2_600_200.0, 1_200_100.0).is_empty());
        assert!(inside(2_600_000.0, 1_200_100.0, 2_600_100.0, 1_200_200.0).is_empty());
        assert!(inside(2_600_000.0, 1_199_900.0, 2_600_100.0, 1_200_000.0).is_empty());
    }

    /// The window of the four tiles under the area, read at 0.5 m.
    fn window() -> (Raster<f32>, Option<String>) {
        let fetcher = served();
        let lv95 = area_in_lv95(Crs::Utm32, &area()).unwrap();
        let items = newest_per_cell(
            stac::search(&fetcher, STAC_API, TERRAIN_COLLECTION, degrees(&lv95), 100).unwrap(),
        );
        let mut lines = Vec::new();
        let read = read_window(
            &fetcher,
            &items,
            0.5,
            &lv95,
            &mut |n| lines.push(n.id().to_string()),
            "terrain",
        )
        .unwrap();
        assert_eq!(lines, ["progress-model-read"; 4]);
        read
    }

    #[test]
    fn four_tiles_are_joined_in_lv95_without_the_padding_of_a_tile_cutting_into_another() {
        let (window, date) = window();
        assert_eq!(window.grid.pixel_size, 0.5);
        // The newest flight of 2019, as the year of the window.
        assert_eq!(date.as_deref(), Some("2019"));
        for y in 0..window.grid.height {
            for x in 0..window.grid.width {
                let e = window.grid.west + (f64::from(x) + 0.5) * 0.5;
                let n = window.grid.north - (f64::from(y) + 0.5) * 0.5;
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

    #[test]
    fn a_window_beside_every_tile_is_an_error_that_names_the_country() {
        let fetcher = served();
        let lv95 = lv95_box(50.0, 50.0);
        let beside = BoundingBox {
            min_e: 2_700_000.0,
            max_e: 2_700_050.0,
            ..lv95
        };
        let items = newest_per_cell(
            stac::search(&fetcher, STAC_API, TERRAIN_COLLECTION, degrees(&lv95), 100).unwrap(),
        );
        let error =
            read_window(&fetcher, &items, 0.5, &beside, &mut |_| {}, "terrain").unwrap_err();
        assert!(
            error.to_string().contains("Switzerland and Liechtenstein"),
            "{error}"
        );
    }

    #[test]
    fn a_tile_of_another_cell_size_is_refused_with_what_the_file_has() {
        let fetcher = served();
        let lv95 = area_in_lv95(Crs::Utm32, &area()).unwrap();
        let items = newest_per_cell(
            stac::search(&fetcher, STAC_API, TERRAIN_COLLECTION, degrees(&lv95), 100).unwrap(),
        );
        // Asked at 2 m the items have no such file: nothing is read at all.
        let error = read_window(&fetcher, &items, 2.0, &lv95, &mut |_| {}, "terrain").unwrap_err();
        assert!(error.to_string().contains("no terrain tile"), "{error}");
        // A file whose cells are 0.5 m, named as the 2 m file.
        let wrong = vec![StacItem {
            assets: std::collections::BTreeMap::from([(
                "x_2_2056_5728.tif".to_string(),
                StacAsset {
                    href: asset_at(&items[0], 0.5).unwrap().to_string(),
                    size: None,
                    media_type: None,
                },
            )]),
            ..items[0].clone()
        }];
        let error = read_window(&fetcher, &wrong, 2.0, &lv95, &mut |_| {}, "terrain").unwrap_err();
        assert!(
            error.to_string().contains("cells of 0.5 m, not 2 m"),
            "{error}"
        );
        // A file that is no TIFF.
        let fetcher = MapFetcher::default();
        fetcher.insert(
            asset_at(&items[0], 0.5).unwrap(),
            b"this is no tiff file".to_vec(),
        );
        let error =
            read_window(&fetcher, &items[..1], 0.5, &lv95, &mut |_| {}, "terrain").unwrap_err();
        assert!(error.to_string().contains("not a height tile"), "{error}");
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
            let z = sample(&window, e, n).unwrap();
            assert!(
                (f64::from(z) - (e + 100.0 * n)).abs() < 1e-3,
                "({e}, {n}): {z}"
            );
        }
        // The last half cell on each side still has a value, from the cell that is there.
        for (e, n) in [(13.9, 16.1), (10.1, 19.9), (13.9, 19.9), (10.1, 16.1)] {
            let z = sample(&window, e, n).unwrap();
            assert!(
                (f64::from(z) - (e + 100.0 * n)).abs() < 51.0,
                "({e}, {n}): {z}"
            );
        }
        let corner = sample(&window, 13.9, 16.1).unwrap();
        assert_eq!(corner, window.get(7, 7));
        let corner = sample(&window, 10.1, 19.9).unwrap();
        assert_eq!(corner, window.get(0, 0));
        // Outside: east, west, south and north of the window.
        assert_eq!(sample(&window, 14.1, 18.0), None);
        assert_eq!(sample(&window, 9.9, 18.0), None);
        assert_eq!(sample(&window, 12.0, 15.9), None);
        assert_eq!(sample(&window, 12.0, 20.1), None);
        // A hole: no value on it, the cell itself beside it.
        window.set(3, 3, f32::NAN);
        assert_eq!(sample(&window, 11.75, 18.25), None);
        let beside = sample(&window, 12.1, 18.25).unwrap();
        assert!((f64::from(beside) - (f64::from(window.get(4, 3)))).abs() < 1e-3);
    }

    #[test]
    fn the_warp_puts_a_slope_into_the_project_grid_cell_by_cell() {
        let (window, _) = window();
        let bbox = area();
        let grid = GridSpec::covering(&bbox, 1.0);
        let out = warp_into_project(&window, grid, Crs::Utm32);
        assert_eq!((out.grid.width, out.grid.height), (81, 81));
        for y in 0..grid.height {
            for x in 0..grid.width {
                let e = grid.west + (f64::from(x) + 0.5);
                let n = grid.north - (f64::from(y) + 0.5);
                let at = Lv95::of_project(Crs::Utm32, e, n).unwrap();
                let z = out.get(x, y);
                assert!(
                    (z - terrain(at.easting, at.northing)).abs() < 1e-3,
                    "({x}, {y}): {z}"
                );
            }
        }
    }

    #[test]
    fn the_warp_reads_the_centre_of_a_cell_of_two_metres() {
        let (window, _) = window();
        let c = Crs::Utm32.forward(LatLon {
            lat: 46.9511,
            lon: 7.4386,
        });
        let grid = GridSpec {
            west: (c.easting / 2.0).floor() * 2.0 - 10.0,
            north: (c.northing / 2.0).floor() * 2.0 + 10.0,
            pixel_size: 2.0,
            width: 10,
            height: 10,
        };
        let out = warp_into_project(&window, grid, Crs::Utm32);
        for y in 0..10 {
            for x in 0..10 {
                let e = grid.west + (f64::from(x) + 0.5) * 2.0;
                let n = grid.north - (f64::from(y) + 0.5) * 2.0;
                let at = Lv95::of_project(Crs::Utm32, e, n).unwrap();
                assert!(
                    (out.get(x, y) - terrain(at.easting, at.northing)).abs() < 1e-3,
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn a_cell_that_has_no_position_on_the_globe_stays_empty() {
        let window = Raster::filled(GridSpec::covering(&lv95_box(100.0, 100.0), 0.5), 1.0f32);
        // Far outside every zone: the inverse has no answer.
        let grid = GridSpec {
            west: 1.0e12,
            north: 1.0e12,
            pixel_size: 1.0,
            width: 2,
            height: 2,
        };
        assert!(
            warp_into_project(&window, grid, Crs::Utm32)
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
        SwisstopoRasters::new().fetch(&mut env, project, &area())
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
        ] {
            assert!(project.dir.join("data").join(file).exists(), "{file}");
        }
        assert!(project.orthophoto.is_some());
        // The records name the year of the newest flight of each model.
        assert_eq!(
            project.terrain.as_ref().unwrap().date.as_deref(),
            Some("2019")
        );
        assert_eq!(
            project.surface.as_ref().unwrap().date.as_deref(),
            Some("2023")
        );
        let (dgm, dom) = (stored(&project, "dgm1.tif"), stored(&project, "dom1.tif"));
        assert_eq!(dgm.grid, GridSpec::covering(&area(), 1.0));
        assert_eq!(dom.grid, dgm.grid);
        for y in [0, 40, 80] {
            for x in [0, 33, 80] {
                let e = dgm.grid.west + f64::from(x) + 0.5;
                let n = dgm.grid.north - f64::from(y) - 0.5;
                let at = Lv95::of_project(Crs::Utm32, e, n).unwrap();
                assert!((dgm.get(x, y) - terrain(at.easting, at.northing)).abs() < 1e-3);
                assert!((dom.get(x, y) - surface(at.easting, at.northing)).abs() < 1e-3);
            }
        }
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
        let mut project = TestProject::new(&scratch.path().join("project"));
        // The services answer for the four tiles of Bern only; an area in the Alps has no tile.
        let fetcher = served();
        let alps = Crs::Utm32.forward(LatLon {
            lat: 46.5,
            lon: 8.0,
        });
        let bbox = BoundingBox {
            min_e: alps.easting,
            min_n: alps.northing,
            max_e: alps.easting + 50.0,
            max_n: alps.northing + 50.0,
        };
        let result = fetch_model(
            &fetcher,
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
        project.terrain = None;
    }

    #[test]
    fn the_estimate_names_the_three_rasters_and_reads_a_large_area_from_the_coarse_tiles() {
        let rasters = SwisstopoRasters::new();
        let cache = CacheDir::new(std::env::temp_dir().join("freemapper-ch-estimate"));
        let estimate = |side: f64| {
            let bbox = BoundingBox {
                min_e: 380_000.0,
                min_n: 5_200_000.0,
                max_e: 380_000.0 + side,
                max_n: 5_200_000.0 + side,
            };
            rasters.estimate(
                &EstimateArea {
                    // The map's own grid decides, not the grid of the boundaries.
                    bbox_25833: lv95_box(1.0, 1.0),
                    map_bbox: bbox,
                    today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
                },
                &EstimateEnv { cache: &cache },
            )
        };
        let small = estimate(2_000.0);
        assert_eq!(small.len(), 3);
        // 4 km² at 0.5 m: 72 MB for each model, and the orthophoto at 8 MB per km².
        assert!((small[0].megabytes - 72.0).abs() < 1e-9);
        assert!((small[1].megabytes - 32.0).abs() < 1e-9);
        assert!((small[2].megabytes - 72.0).abs() < 1e-9);
        assert!(small[1].what.contains("SWISSIMAGE"));
        // Exactly 25 km² is still read at 0.5 m; a little more is read at 2 m.
        assert!((estimate(5_000.0)[0].megabytes - 25.0 * 18.0).abs() < 1e-6);
        assert!((estimate(5_001.0)[0].megabytes - 5.001 * 5.001 * 1.5).abs() < 1e-6);
    }
}
