// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of France from the Geoplateforme of IGN: the terrain and surface models of LiDAR HD
//! and the orthophoto, all by WMS (`docs/regions/france-reference.md`). Heights come as BIL, raw
//! little-endian float32, on the 1 m grid of the area. Where LiDAR HD holds no terrain, the general
//! elevation model of IGN stands in and the run says so; the surface model is never filled, so that
//! the nDSM never mixes two surveys.

use std::borrow::Cow;
use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, one_line};
use freemapper_adapter_api::note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::require_stored;
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_wms_orthophoto, write_heights,
};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

/// The id of the provider.
pub const PROVIDER: &str = "ign";

/// The raster WMS of the Geoplateforme.
pub const WMS_URL: &str = "https://data.geopf.fr/wms-r/wms";

/// The orthophoto layer.
pub const ORTHOPHOTO_LAYER: &str = "ORTHOIMAGERY.ORTHOPHOTOS";

/// The most pixels of one request per side (the service answers 5010 at most).
const MAX_PX: u32 = 4000;
/// Heights below this are no data: the service blends its -9999 with real heights at coasts.
const NODATA_BELOW: f32 = -20.0;
/// How far around a pixel without data its blend reaches.
const NODATA_MARGIN: usize = 2;
/// MB of a height model per km² at 1 m (a million float32).
const HEIGHT_MB_PER_KM2: f64 = 4.0;
/// MB of the orthophoto per km² at 0.2 m.
const ORTHOPHOTO_MB_PER_KM2: f64 = 6.6;

/// A height layer of the WMS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    LidarTerrain,
    LidarSurface,
    /// IGN's general elevation model, for where LiDAR HD has none.
    General,
}

impl Layer {
    fn name(self) -> &'static str {
        match self {
            Self::LidarTerrain => "IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93",
            Self::LidarSurface => "IGNF_LIDAR-HD_MNS_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93",
            Self::General => "ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES",
        }
    }
}

const TERRAIN_LABEL: &str = "terrain model (IGN LiDAR HD)";
const SURFACE_LABEL: &str = "surface model (IGN LiDAR HD)";

/// The WGS 84 / UTM code the service takes for the ETRS89 zone of the map (below a metre apart).
pub fn wms_epsg(crs: Crs) -> u32 {
    crs.epsg() - 25800 + 32600
}

/// `url` of a request in the ETRS89 zone, asked in the WGS 84 zone instead.
fn wgs84_zone(url: &str) -> String {
    url.replace("&CRS=EPSG:258", "&CRS=EPSG:326")
}

/// The request for `piece` of a height layer, in the zone of `crs`.
pub fn map_url(layer: Layer, crs: Crs, piece: &GridSpec) -> String {
    let b = piece.bounds();
    format!(
        "{WMS_URL}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS={}&STYLES=\
         &CRS=EPSG:{}&BBOX={},{},{},{}&WIDTH={}&HEIGHT={}&FORMAT=image/x-bil;bits=32",
        layer.name(),
        wms_epsg(crs),
        b.min_e,
        b.min_n,
        b.max_e,
        b.max_n,
        piece.width,
        piece.height
    )
}

/// The heights of a BIL answer for `piece`: little-endian float32, row by row from the north.
pub fn decode_bil(bytes: &[u8], piece: &GridSpec) -> Result<Raster<f32>, String> {
    let pixels = piece.width as usize * piece.height as usize;
    if bytes.len() != pixels * 4 {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
            200,
        );
        return Err(format!(
            "{} bytes instead of {} × {} heights: {start}",
            bytes.len(),
            piece.width,
            piece.height
        ));
    }
    let mut raster = Raster::filled(*piece, f32::NAN);
    for (value, four) in raster.data.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *value = f32::from_le_bytes(*four);
    }
    Ok(raster)
}

/// Makes every height that is no data, and every pixel within `NODATA_MARGIN` of one, `NaN`.
pub fn mask_nodata(raster: &mut Raster<f32>) {
    let (width, height) = (raster.grid.width as usize, raster.grid.height as usize);
    let bad: Vec<usize> = raster
        .data
        .iter()
        .enumerate()
        .filter(|(_, z)| !z.is_finite() || **z < NODATA_BELOW)
        .map(|(i, _)| i)
        .collect();
    for i in bad {
        let (x, y) = (i % width, i / width);
        for row in y.saturating_sub(NODATA_MARGIN)..(y + NODATA_MARGIN + 1).min(height) {
            for column in x.saturating_sub(NODATA_MARGIN)..(x + NODATA_MARGIN + 1).min(width) {
                raster.data[row * width + column] = f32::NAN;
            }
        }
    }
}

/// The pieces of `grid`: sub-grids of at most [`MAX_PX`] pixels a side that tile it.
fn height_pieces(grid: &GridSpec) -> Vec<GridSpec> {
    let mut out = Vec::new();
    for top in (0..grid.height).step_by(MAX_PX as usize) {
        for left in (0..grid.width).step_by(MAX_PX as usize) {
            out.push(GridSpec {
                west: grid.west + f64::from(left) * grid.pixel_size,
                north: grid.north - f64::from(top) * grid.pixel_size,
                pixel_size: grid.pixel_size,
                width: MAX_PX.min(grid.width - left),
                height: MAX_PX.min(grid.height - top),
            });
        }
    }
    out
}

/// `layer` over `bbox` on the 1 m grid of the area, no data as `NaN`.
fn read_layer(
    fetcher: &dyn Fetcher,
    layer: Layer,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut whole = Raster::filled(grid, f32::NAN);
    for piece in height_pieces(&grid) {
        let url = map_url(layer, crs, &piece);
        let part = get_with_retries(fetcher, &url, |bytes| {
            decode_bil(bytes, &piece).map_err(|message| FetchError::Http {
                url: url.clone(),
                message,
            })
        })?;
        whole.paste(&part).map_err(|e| FetchError::Http {
            url: url.clone(),
            message: e.to_string(),
        })?;
    }
    // Over the whole grid, so that a blend at the edge of a piece goes too.
    mask_nodata(&mut whole);
    Ok(whole)
}

/// The terrain of an area.
#[derive(Debug)]
pub struct Terrain {
    pub heights: Raster<f32>,
    /// Per pixel, whether LiDAR HD holds its height.
    pub lidar: Vec<bool>,
    /// The share of the pixels the general model filled.
    pub filled_share: f64,
}

/// The LiDAR HD terrain over `bbox`, its holes filled from the general model.
pub fn read_terrain(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Terrain, FetchError> {
    let mut heights = read_layer(fetcher, Layer::LidarTerrain, bbox, crs)?;
    let lidar: Vec<bool> = heights.data.iter().map(|z| z.is_finite()).collect();
    let mut filled = 0usize;
    if lidar.contains(&false) {
        let general = read_layer(fetcher, Layer::General, bbox, crs)?;
        for (z, other) in heights.data.iter_mut().zip(&general.data) {
            if !z.is_finite() && other.is_finite() {
                *z = *other;
                filled += 1;
            }
        }
    }
    if heights.data.iter().all(|z| !z.is_finite()) {
        return Err(FetchError::Http {
            url: WMS_URL.to_string(),
            message: format!(
                "the {TERRAIN_LABEL} holds no height inside the map area; it covers France only"
            ),
        });
    }
    Ok(Terrain {
        filled_share: filled as f64 / heights.data.len() as f64,
        heights,
        lidar,
    })
}

/// The LiDAR HD surface over `bbox`, `NaN` also where `lidar` says the terrain is not LiDAR HD.
pub fn read_surface(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
    lidar: &[bool],
) -> Result<Raster<f32>, FetchError> {
    let mut surface = read_layer(fetcher, Layer::LidarSurface, bbox, crs)?;
    for (z, held) in surface.data.iter_mut().zip(lidar) {
        if !held {
            *z = f32::NAN;
        }
    }
    if surface.data.iter().all(|z| !z.is_finite()) {
        return Err(FetchError::Http {
            url: WMS_URL.to_string(),
            message: format!("the {SURFACE_LABEL} holds no height inside the map area"),
        });
    }
    Ok(surface)
}

/// The orthophoto layer in the zone of `crs`.
fn orthophoto(crs: Crs) -> WmsService {
    WmsService {
        url: Cow::Borrowed(WMS_URL),
        layer: Cow::Borrowed(ORTHOPHOTO_LAYER),
        crs,
        extra: Cow::Borrowed(""),
        max_px: MAX_PX,
    }
}

/// The fetcher of the run with every request asked in the WGS 84 zone: the shared orthophoto
/// reader names the CRS of the map, which the service refuses.
struct Wgs84Zone<'a>(&'a dyn Fetcher);

impl Fetcher for Wgs84Zone<'_> {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.0.get(&wgs84_zone(url))
    }
}

/// The rasters of IGN: requested for the area and stored in the project folder.
pub struct IgnRasters {
    info: ProviderInfo,
}

impl IgnRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "ign-lidar-hd".to_string(),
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

    /// The orthophoto first, then the terrain model (required) and the surface model.
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (fetcher, mode, crs) = (env.fetcher, env.mode, project.crs());
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        let zone = Wgs84Zone(fetcher);
        let mut asked = env.with_fetcher(&zone);
        // The service names no flight date; a stored image is renewed after 30 days.
        let flight = || None;
        fetch_wms_orthophoto(
            &mut asked,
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
        // Which pixels of the terrain are LiDAR HD, for the surface that follows it.
        let mut lidar = Vec::new();
        fetch_area_heights(
            env,
            project,
            bbox,
            Within::MapArea,
            (TERRAIN_LABEL, SURFACE_LABEL),
            &mut |surface, out: &Path, progress| {
                let label = if surface {
                    SURFACE_LABEL
                } else {
                    TERRAIN_LABEL
                };
                if mode == FetchMode::Offline {
                    require_stored(out, &GridSpec::covering(bbox, 1.0).bounds(), label)?;
                    return Ok(HeightModel::default());
                }
                let raster = if surface {
                    // Without any LiDAR terrain a stored surface would be compared with the
                    // general model: it goes, so the run does not keep it as after an outage.
                    if !lidar.contains(&true) {
                        let _ = std::fs::remove_file(out);
                        let _ = std::fs::remove_file(out.with_extension("tfw"));
                    }
                    read_surface(fetcher, bbox, crs, &lidar)?
                } else {
                    let terrain = read_terrain(fetcher, bbox, crs)?;
                    if terrain.filled_share > 0.0 {
                        progress(note!(
                            in crate::messages::NOTES, "warning-terrain-general-model",
                            percent = percent_of(terrain.filled_share)
                        ));
                    }
                    lidar = terrain.lidar;
                    terrain.heights
                };
                write_heights(&raster, &root, out, label)
            },
            &mut |_, _, _, _| {},
        )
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
            item(
                "IGN terrain model (LiDAR HD)",
                HEIGHT_MB_PER_KM2,
                Part::Terrain,
            ),
            item("IGN orthophoto", ORTHOPHOTO_MB_PER_KM2, Part::Orthophoto),
            item(
                "IGN surface model (LiDAR HD)",
                HEIGHT_MB_PER_KM2,
                Part::Surface,
            ),
        ]
    }
}

/// The share `share` (0 to 1) of the map area as a percentage with one decimal. A share that is
/// not zero reads at least `0.1`.
fn percent_of(share: f64) -> String {
    let tenths = (share * 1000.0)
        .round()
        .max(if share > 0.0 { 1.0 } else { 0.0 });
    format!("{:.1}", tenths / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use freemapper_adapter_api::adapter::RegionAdapter;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::project::RasterRecords;
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::wms::{ORTHOPHOTO_PIXEL_M, pieces};
    use std::path::PathBuf;

    /// Fontainebleau, in UTM 31.
    const E: f64 = 472_000.0;
    const N: f64 = 5_362_000.0;
    const SIDE: f64 = 20.0;

    fn area() -> BoundingBox {
        BoundingBox {
            min_e: E,
            min_n: N,
            max_e: E + SIDE,
            max_n: N + SIDE,
        }
    }

    fn grid() -> GridSpec {
        GridSpec::covering(&area(), 1.0)
    }

    /// A BIL answer for the test area: `z(x, y)` per pixel.
    fn bil(z: impl Fn(u32, u32) -> f32) -> Vec<u8> {
        let g = grid();
        let mut out = Vec::new();
        for y in 0..g.height {
            for x in 0..g.width {
                out.extend_from_slice(&z(x, y).to_le_bytes());
            }
        }
        out
    }

    fn url(layer: Layer) -> String {
        map_url(layer, Crs::Utm31, &grid())
    }

    fn served(terrain: Vec<u8>, surface: Vec<u8>, general: Vec<u8>) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert(&url(Layer::LidarTerrain), terrain);
        fetcher.insert(&url(Layer::LidarSurface), surface);
        fetcher.insert(&url(Layer::General), general);
        fetcher
    }

    #[test]
    fn the_request_names_the_layer_the_grid_and_the_wgs84_zone() {
        assert_eq!(
            url(Layer::LidarTerrain),
            "https://data.geopf.fr/wms-r/wms?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap\
             &LAYERS=IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93&STYLES=\
             &CRS=EPSG:32631&BBOX=472000,5362000,472020,5362020&WIDTH=20&HEIGHT=20\
             &FORMAT=image/x-bil;bits=32"
        );
        assert!(url(Layer::LidarSurface).contains("IGNF_LIDAR-HD_MNS_ELEVATION"));
        assert!(url(Layer::General).contains("LAYERS=ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES&"));
        assert_eq!((wms_epsg(Crs::Utm30), wms_epsg(Crs::Utm32)), (32630, 32632));
    }

    #[test]
    fn a_bil_answer_is_read_row_by_row_from_the_north() {
        let raster = decode_bil(&bil(|x, y| (y * 100 + x) as f32), &grid()).unwrap();
        assert_eq!(raster.get(3, 0), 3.0);
        assert_eq!(raster.get(0, 2), 200.0);
    }

    #[test]
    fn an_answer_of_another_length_is_an_error_that_shows_what_came() {
        let error = decode_bil(
            b"<ServiceException>no such layer</ServiceException>",
            &grid(),
        )
        .unwrap_err();
        assert!(error.contains("no such layer"), "{error}");
    }

    #[test]
    fn no_data_goes_with_two_pixels_around_it_and_low_land_stays() {
        let mut raster = Raster::filled(grid(), -19.0f32);
        raster.set(5, 5, -8983.0);
        raster.set(12, 5, -21.0);
        raster.set(5, 12, f32::NAN);
        mask_nodata(&mut raster);
        for (x, y) in [(5, 5), (3, 3), (7, 7), (12, 5), (14, 7), (5, 12), (3, 14)] {
            assert!(raster.get(x, y).is_nan(), "{x} {y}");
        }
        for (x, y) in [(2, 5), (8, 5), (15, 5), (0, 0), (19, 19)] {
            assert_eq!(raster.get(x, y), -19.0, "{x} {y}");
        }
    }

    #[test]
    fn the_margin_ends_after_two_pixels_and_the_threshold_itself_is_a_height() {
        let mut raster = Raster::filled(grid(), 100.0f32);
        raster.set(10, 5, -9999.0);
        raster.set(2, 15, -20.0);
        mask_nodata(&mut raster);
        assert_eq!(raster.get(10, 8), 100.0);
        assert_eq!(raster.get(10, 2), 100.0);
        assert_eq!(raster.get(2, 15), -20.0);
        assert_eq!(raster.get(3, 15), 100.0);
    }

    #[test]
    fn a_wide_grid_is_tiled_without_gap_or_overlap() {
        let wide = GridSpec {
            west: 1000.0,
            north: 20_000.0,
            pixel_size: 2.0,
            width: 5000,
            height: 4500,
        };
        let held: Vec<(f64, f64, u32, u32)> = height_pieces(&wide)
            .iter()
            .map(|p| (p.west, p.north, p.width, p.height))
            .collect();
        assert_eq!(
            held,
            [
                (1000.0, 20_000.0, 4000, 4000),
                (9000.0, 20_000.0, 1000, 4000),
                (1000.0, 12_000.0, 4000, 500),
                (9000.0, 12_000.0, 1000, 500),
            ]
        );
    }

    /// The estimate and the fetch of the adapter reach the backend.
    #[test]
    fn the_adapter_estimates_by_area_and_fetches_through_its_policy() {
        let france = crate::france::France::new(&[]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        // 2 km by 3 km, away from the origin.
        let bbox = BoundingBox {
            min_e: 400_000.0,
            min_n: 5_000_000.0,
            max_e: 402_000.0,
            max_n: 5_003_000.0,
        };
        let asked = EstimateArea {
            region_bbox: RegionBox::utm33(bbox),
            map_bbox: bbox,
            today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
        };
        let env = EstimateEnv { cache: &cache };
        for items in [
            france.estimate(&asked, &env),
            france.rasters().unwrap().estimate(&asked, &env),
        ] {
            let sizes: Vec<(Part, f64)> = items.iter().map(|i| (i.part, i.megabytes)).collect();
            assert_eq!(sizes.len(), 3, "{items:?}");
            for ((part, mb), (wanted, wanted_mb)) in sizes.into_iter().zip([
                (Part::Terrain, 24.0),
                (Part::Orthophoto, 39.6),
                (Part::Surface, 24.0),
            ]) {
                assert_eq!(part, wanted);
                assert!((mb - wanted_mb).abs() < 1e-9, "{mb} {wanted_mb}");
            }
        }
        assert_eq!(france.declared().unwrap().hosts, ["data.geopf.fr"]);

        let fetcher = served(bil(|_, _| 100.0), bil(|_, _| 110.0), Vec::new());
        with_orthophoto(&fetcher);
        // The fetcher as the engine hands it to the adapter, behind the hosts the adapter names.
        let fetcher = freemapper_adapter_api::testing::held(&france, &fetcher);
        let mut project = fresh(scratch.path());
        let regions = Registry::default();
        let mut progress = |_: Note| {};
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        france
            .rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &area())
            .unwrap();
        assert!(scratch.path().join("data/dgm1.tif").is_file());
    }

    #[test]
    fn holes_of_the_lidar_terrain_come_from_the_general_model() {
        let fetcher = served(
            bil(|x, _| if x < 10 { -9999.0 } else { 100.0 }),
            bil(|_, _| 110.0),
            bil(|_, _| 50.0),
        );
        let terrain = read_terrain(&fetcher, &area(), Crs::Utm31).unwrap();
        // The holes and the two pixels beside them: 12 of 20 columns.
        assert_eq!(terrain.heights.get(0, 0), 50.0);
        assert_eq!(terrain.heights.get(11, 0), 50.0);
        assert_eq!(terrain.heights.get(12, 0), 100.0);
        assert!((terrain.filled_share - 0.6).abs() < 1e-9);
        assert!(!terrain.lidar[0] && terrain.lidar[12]);
    }

    /// A few cells of the general model in a large map are less than a twentieth of a percent.
    /// The warning still names a share: `0.0 %` would say that nothing is coarse.
    #[test]
    fn a_share_below_a_tenth_of_a_percent_is_still_named() {
        assert_eq!(percent_of(0.000_04), "0.1");
        assert_eq!(percent_of(0.000_6), "0.1");
        assert_eq!(percent_of(0.6), "60.0");
        assert_eq!(percent_of(1.0), "100.0");
    }

    #[test]
    fn a_complete_lidar_terrain_asks_no_general_model() {
        let fetcher = served(bil(|_, _| 100.0), bil(|_, _| 110.0), Vec::new());
        let terrain = read_terrain(&fetcher, &area(), Crs::Utm31).unwrap();
        assert_eq!(terrain.filled_share, 0.0);
        assert!(
            !fetcher
                .log
                .borrow()
                .iter()
                .any(|u| *u == url(Layer::General))
        );
    }

    #[test]
    fn an_area_without_any_height_is_refused() {
        let nothing = || bil(|_, _| -9999.0);
        let fetcher = served(nothing(), nothing(), nothing());
        let error = read_terrain(&fetcher, &area(), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("covers France only"), "{error}");
    }

    #[test]
    fn the_surface_is_missing_where_either_lidar_model_is() {
        let fetcher = served(
            Vec::new(),
            bil(|_, y| if y < 4 { -9999.0 } else { 110.0 }),
            Vec::new(),
        );
        let mut lidar = vec![true; 400];
        lidar[19 * 20] = false;
        let surface = read_surface(&fetcher, &area(), Crs::Utm31, &lidar).unwrap();
        assert!(surface.get(10, 0).is_nan());
        assert!(surface.get(0, 19).is_nan());
        assert_eq!(surface.get(10, 10), 110.0);
        assert_eq!(fetcher.log.borrow().len(), 1);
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
            Crs::Utm31
        }
    }

    fn ortho_pieces() -> Vec<(GridSpec, String)> {
        let grid = GridSpec::covering(&area(), ORTHOPHOTO_PIXEL_M);
        pieces(&orthophoto(Crs::Utm31), &grid)
    }

    /// A white JPEG for every piece of the orthophoto of the test area.
    fn with_orthophoto(fetcher: &MapFetcher) {
        for (piece, address) in ortho_pieces() {
            let mut jpeg = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(piece.width, piece.height, image::Rgb([255, 255, 255]))
                .write_to(&mut jpeg, image::ImageFormat::Jpeg)
                .unwrap();
            fetcher.insert(&wgs84_zone(&address), jpeg.into_inner());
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

    /// Runs the backend on `project`; the notes of the run.
    fn run(fetcher: &MapFetcher, project: &mut TestProject, mode: FetchMode) -> Vec<Note> {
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
            today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        IgnRasters::new().fetch(&mut env, project, &area()).unwrap();
        notes
    }

    fn keys(notes: &[Note]) -> Vec<&str> {
        notes.iter().map(Note::id).collect()
    }

    #[test]
    fn a_fetch_stores_the_three_rasters_and_warns_of_nothing_when_lidar_is_whole() {
        let fetcher = served(bil(|_, _| 100.0), bil(|_, _| 110.0), Vec::new());
        with_orthophoto(&fetcher);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let notes = run(&fetcher, &mut project, FetchMode::Online);
        assert!(scratch.path().join("data/dgm1.tif").is_file());
        assert!(scratch.path().join("data/dom1.tif").is_file());
        assert!(project.orthophoto.is_some() && project.surface.is_some());
        assert!(
            !keys(&notes).iter().any(|k| k.starts_with("warning-")),
            "{notes:?}"
        );

        let offline = MapFetcher::default();
        run(&offline, &mut project, FetchMode::Offline);
        assert!(project.terrain.is_some());
        assert!(offline.log.borrow().is_empty());
    }

    #[test]
    fn without_lidar_the_run_warns_once_of_the_general_model_and_of_the_missing_surface() {
        let nothing = || bil(|_, _| -9999.0);
        let fetcher = served(nothing(), nothing(), bil(|_, _| 50.0));
        with_orthophoto(&fetcher);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let notes = run(&fetcher, &mut project, FetchMode::Online);
        let keys = keys(&notes);
        assert_eq!(
            keys.iter()
                .filter(|k| **k == "warning-terrain-general-model")
                .count(),
            1,
            "{notes:?}"
        );
        assert!(keys.contains(&"warning-model-unavailable"), "{notes:?}");
        assert!(project.surface.is_none());
        assert!(!scratch.path().join("data/dom1.tif").exists());
    }

    /// A surface of an earlier run must not meet a terrain of the general model in the nDSM.
    #[test]
    fn a_stored_surface_goes_when_the_terrain_is_no_longer_lidar() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = fresh(scratch.path());
        let whole = served(bil(|_, _| 100.0), bil(|_, _| 110.0), Vec::new());
        with_orthophoto(&whole);
        run(&whole, &mut project, FetchMode::Online);
        let nothing = || bil(|_, _| -9999.0);
        let general = served(nothing(), nothing(), bil(|_, _| 50.0));
        with_orthophoto(&general);
        let notes = run(&general, &mut project, FetchMode::Online);
        assert!(project.surface.is_none(), "{notes:?}");
        assert!(!scratch.path().join("data/dom1.tif").exists());
        assert!(
            !keys(&notes).contains(&"warning-model-unavailable-kept"),
            "{notes:?}"
        );
    }

    #[test]
    fn the_orthophoto_is_asked_in_the_wgs84_zone() {
        let (_, address) = ortho_pieces().remove(0);
        let address = wgs84_zone(&address);
        assert!(address.contains("&CRS=EPSG:32631&"), "{address}");
        assert!(
            address.contains("LAYERS=ORTHOIMAGERY.ORTHOPHOTOS&"),
            "{address}"
        );
    }
}
