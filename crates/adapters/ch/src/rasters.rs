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
    // The corners and the middles of the edges: the border of the area bulges a little in LV95.
    let (mid_e, mid_n) = (
        (bbox.min_e + bbox.max_e) / 2.0,
        (bbox.min_n + bbox.max_n) / 2.0,
    );
    for (e, n) in [
        (bbox.min_e, bbox.min_n),
        (bbox.min_e, bbox.max_n),
        (bbox.max_e, bbox.min_n),
        (bbox.max_e, bbox.max_n),
        (mid_e, bbox.min_n),
        (mid_e, bbox.max_n),
        (bbox.min_e, mid_n),
        (bbox.max_e, mid_n),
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
fn degrees(lv95: &BoundingBox) -> [f64; 4] {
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
fn cell(item: &StacItem) -> &str {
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
fn newest_per_cell(items: Vec<StacItem>) -> Vec<StacItem> {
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
    let mut read_any = false;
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
        if (grid.pixel_size - res).abs() > 1e-9 {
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
        let dx = ((grid.west - window.grid.west) / res).round() as i64;
        let dy = ((window.grid.north - grid.north) / res).round() as i64;
        let (width, height) = (i64::from(window.grid.width), i64::from(window.grid.height));
        for (index, values) in read {
            let (bx, by) = (index as u32 % across, index as u32 / across);
            for row in 0..layout.block_height {
                let sy = by * layout.block_height + row;
                let oy = dy + i64::from(sy);
                if sy >= layout.height || oy < 0 || oy >= height {
                    continue;
                }
                for column in 0..layout.block_width {
                    let sx = bx * layout.block_width + column;
                    let ox = dx + i64::from(sx);
                    if sx >= layout.width || ox < 0 || ox >= width {
                        continue;
                    }
                    let z = values[(row * layout.block_width + column) as usize];
                    if !z.is_nan() {
                        window.set(ox as u32, oy as u32, z);
                        read_any = true;
                    }
                }
            }
        }
        let year = item
            .datetime
            .as_deref()
            .map(|d| d.chars().take(4).collect::<String>());
        if date.is_none() || year > date {
            date = year;
        }
    }
    if !read_any {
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

#[cfg(test)]
mod tests {
    use freemapper_georef::crs::LatLon;

    use super::*;

    fn item(id: &str, datetime: &str) -> StacItem {
        StacItem {
            id: id.to_string(),
            collection: TERRAIN_COLLECTION.to_string(),
            datetime: Some(datetime.to_string()),
            bbox_proj: None,
            assets: std::collections::BTreeMap::from([
                (
                    format!("{id}_0.5_2056_5728.tif"),
                    freemapper_sources::stac::StacAsset {
                        href: format!("https://data.geo.admin.ch/{id}_0.5.tif"),
                        size: None,
                        media_type: None,
                    },
                ),
                (
                    format!("{id}_2_2056_5728.tif"),
                    freemapper_sources::stac::StacAsset {
                        href: format!("https://data.geo.admin.ch/{id}_2.tif"),
                        size: None,
                        media_type: None,
                    },
                ),
                (
                    format!("{id}_0.5_2056_5728.xyz.zip"),
                    freemapper_sources::stac::StacAsset {
                        href: format!("https://data.geo.admin.ch/{id}.zip"),
                        size: None,
                        media_type: None,
                    },
                ),
            ]),
        }
    }

    #[test]
    fn the_newest_flight_of_a_cell_is_chosen_and_the_cells_are_sorted() {
        let chosen = newest_per_cell(vec![
            item("swissalti3d_2019_2600-1198", "2019-01-01T00:00:00Z"),
            item("swissalti3d_2025_2599-1198", "2025-01-01T00:00:00Z"),
            item("swissalti3d_2019_2599-1198", "2019-01-01T00:00:00Z"),
        ]);
        let ids: Vec<&str> = chosen.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(
            ids,
            ["swissalti3d_2025_2599-1198", "swissalti3d_2019_2600-1198"]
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
    fn a_large_area_is_read_from_the_coarse_tiles() {
        let small = BoundingBox {
            min_e: 2_600_000.0,
            min_n: 1_200_000.0,
            max_e: 2_603_000.0,
            max_n: 1_203_000.0,
        };
        let large = BoundingBox {
            max_e: 2_606_000.0,
            max_n: 1_206_000.0,
            ..small
        };
        assert_eq!(resolution(&small), 0.5);
        assert_eq!(resolution(&large), 2.0);
    }

    #[test]
    fn the_lv95_box_of_an_area_in_bern_holds_the_old_observatory_with_a_margin() {
        let centre = Crs::Utm32.forward(LatLon {
            lat: 46.9511,
            lon: 7.4386,
        });
        let area = BoundingBox {
            min_e: centre.easting - 500.0,
            min_n: centre.northing - 500.0,
            max_e: centre.easting + 500.0,
            max_n: centre.northing + 500.0,
        };
        let lv95 = area_in_lv95(Crs::Utm32, &area).unwrap();
        assert!(lv95.min_e < 2_599_500.0 && lv95.max_e > 2_600_500.0 - 3.0);
        assert!(lv95.min_n < 1_199_500.0 + 3.0 && lv95.max_n > 1_200_500.0 - 3.0);
        let [w, s, e, n] = degrees(&lv95);
        assert!(w < 7.4386 && e > 7.4386 && s < 46.9511 && n > 46.9511);
    }

    #[test]
    fn the_warp_puts_a_plane_into_the_project_grid() {
        // A window of 200 m by 200 m of a plane z = (E - 2 600 000) / 10 in LV95.
        let window_grid = GridSpec {
            west: 2_599_900.0,
            north: 1_200_100.0,
            pixel_size: 0.5,
            width: 400,
            height: 400,
        };
        let mut window = Raster::filled(window_grid, 0.0f32);
        for y in 0..400 {
            for x in 0..400 {
                let e = 2_599_900.0 + (f64::from(x) + 0.5) * 0.5;
                window.set(x, y, ((e - 2_600_000.0) / 10.0) as f32);
            }
        }
        let utm = Crs::Utm32.forward(LatLon {
            lat: 46.9511,
            lon: 7.4386,
        });
        let grid = GridSpec::covering(
            &BoundingBox {
                min_e: utm.easting - 20.0,
                min_n: utm.northing - 20.0,
                max_e: utm.easting + 20.0,
                max_n: utm.northing + 20.0,
            },
            1.0,
        );
        let out = warp_into_project(&window, grid, Crs::Utm32);
        // Every cell has a height, and it is the plane at the LV95 easting of the cell.
        for y in 0..grid.height {
            for x in 0..grid.width {
                let e = grid.west + (f64::from(x) + 0.5);
                let n = grid.north - (f64::from(y) + 0.5);
                let at = Lv95::of_project(Crs::Utm32, e, n).unwrap();
                let z = out.get(x, y);
                assert!(!z.is_nan());
                assert!(
                    (f64::from(z) - (at.easting - 2_600_000.0) / 10.0).abs() < 0.01,
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn a_cell_outside_the_window_stays_empty_and_a_hole_falls_back_to_the_nearest_cell() {
        let grid = GridSpec {
            west: 0.0,
            north: 4.0,
            pixel_size: 1.0,
            width: 4,
            height: 4,
        };
        let mut window = Raster::filled(grid, 10.0f32);
        window.set(1, 1, f32::NAN);
        assert_eq!(sample(&window, 5.0, 2.0), None);
        // On the hole: no value. Next to it: the nearest cell, not a blend with NaN.
        assert_eq!(sample(&window, 1.5, 2.5), None);
        assert_eq!(sample(&window, 2.4, 1.6), Some(10.0));
        // On a smooth part the bilinear value is the cell value.
        assert_eq!(sample(&window, 3.5, 0.5), Some(10.0));
    }

    #[test]
    fn the_estimate_names_the_three_rasters() {
        let rasters = SwisstopoRasters::new();
        let bbox = BoundingBox {
            min_e: 380_000.0,
            min_n: 5_200_000.0,
            max_e: 382_000.0,
            max_n: 5_201_000.0,
        };
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let items = rasters.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 3);
        // 2 km² at 0.5 m: 36 MB for each model.
        assert!((items[0].megabytes - 36.0).abs() < 1e-9);
        assert!(items[1].what.contains("SWISSIMAGE"));
    }
}
