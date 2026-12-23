// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Denmark from Datafordeler: the terrain model (DHM terrain) and the surface
//! model (DHM surface) from one WCS, and the orthophoto of the GeoDanmark WMS. The server
//! resamples to the pixel count it is told, so a request for a box of whole metres with that many
//! pixels gives the 1 m grid of the area; nothing is warped here. The addresses carry no key: the
//! fetcher of [`crate::keyed`] adds it.

use std::borrow::Cow;
use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, one_line};
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::{decode_float_tiff, require_stored, write_float_raster};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{fetch_area_heights, fetch_wms_orthophoto};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

/// The id of the provider.
pub const PROVIDER: &str = "datafordeler";

/// The WMS of the GeoDanmark orthophoto of the spring flight at 12.5 cm, asked for in the CRS of the
/// map, at most 4000 px a side (the server allows 10000).
pub const WMS: WmsService = WmsService {
    url: Cow::Borrowed("https://wms.datafordeler.dk/GeoDanmarkOrto/orto_foraar/1.0.0/WMS"),
    layer: Cow::Borrowed("orto_foraar_12_5"),
    crs: Crs::Utm32,
    extra: Cow::Borrowed(""),
    max_px: 4000,
};

/// The WCS of the DHM at Datafordeler.
pub const DHM_WCS: &str = "https://wcs.datafordeler.dk/DHMNedboer/dhm_wcs/1.0.0/WCS";

/// MB of a height model per km² at 1 m: a Float32 raster, measured on 400 m (4 MB for 0.16 km²,
/// so 25 MB/km² as the server sends it; stored deflated about a third of that), rounded up.
const HEIGHT_MB_PER_KM2: f64 = 4.0;
/// MB of the orthophoto per km² at 0.2 m, measured on a 1000 px JPEG of 0.04 km² (178 kB).
pub const ORTHOPHOTO_MB_PER_KM2: f64 = 4.5;

/// The most pixels of one answer per side: a kilometre at 1 m, 4 MB.
pub const PIECE_PX: u32 = 1000;

/// A height model of the DHM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// The terrain, `dhm_terraen`.
    Terrain,
    /// The surface with buildings and trees, `dhm_overflade`.
    Surface,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "terrain model (DHM terrain)",
            Self::Surface => "surface model (DHM surface)",
        }
    }

    /// The model as the record names its source.
    pub fn source(self) -> &'static str {
        match self {
            Self::Terrain => "DHM terrain",
            Self::Surface => "DHM surface",
        }
    }

    fn coverage(self) -> &'static str {
        match self {
            Self::Terrain => "dhm_terraen",
            Self::Surface => "dhm_overflade",
        }
    }
}

/// The request for `piece` (a 1 m grid in UTM 32N): the model as a Float32 GeoTIFF of exactly the
/// pixels of the grid. WCS 1.0.0 asks for the box and the pixel count.
pub fn coverage_url(model: Model, piece: &GridSpec) -> String {
    let b = piece.bounds();
    format!(
        "{DHM_WCS}?service=WCS&version=1.0.0&request=GetCoverage&coverage={}&crs=EPSG:{}\
         &bbox={},{},{},{}&width={}&height={}&format=GTiff",
        model.coverage(),
        Crs::Utm32.epsg(),
        b.min_e,
        b.min_n,
        b.max_e,
        b.max_n,
        piece.width,
        piece.height
    )
}

/// The pieces of `grid`: sub-grids of at most [`PIECE_PX`] pixels a side that tile it.
pub fn pieces(grid: &GridSpec) -> Vec<GridSpec> {
    let step = PIECE_PX as usize;
    let mut out = Vec::new();
    for top in (0..grid.height).step_by(step) {
        let height = PIECE_PX.min(grid.height - top);
        for left in (0..grid.width).step_by(step) {
            out.push(GridSpec {
                west: grid.west + f64::from(left) * grid.pixel_size,
                north: grid.north - f64::from(top) * grid.pixel_size,
                pixel_size: grid.pixel_size,
                width: PIECE_PX.min(grid.width - left),
                height,
            });
        }
    }
    out
}

/// A value below this or from [`NO_DATA_FROM`] up is no height (the service writes -9999 or the
/// largest float for a cell without one).
const NO_DATA_BELOW: f32 = -1000.0;
const NO_DATA_FROM: f32 = 1.0e30;

/// One answer of the service as the heights of `piece`, or why it is none (an exception report,
/// a page of a proxy, an image of another size or place). The server writes the corner of the
/// box to a few millimetres, so a corner within a centimetre counts as the one asked for.
pub fn decode_piece(bytes: &[u8], piece: &GridSpec, url: &str) -> Result<Raster<f32>, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut raster = decode_float_tiff(bytes).map_err(|e| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(300)]),
            300,
        );
        refused(format!("no height model in the answer ({e}): {start}"))
    })?;
    let got = raster.grid;
    if (got.width, got.height) != (piece.width, piece.height) {
        return Err(refused(format!(
            "{} × {} pixels instead of {} × {}",
            got.width, got.height, piece.width, piece.height
        )));
    }
    if (got.west - piece.west).abs() > 0.01
        || (got.north - piece.north).abs() > 0.01
        || (got.pixel_size - piece.pixel_size).abs() > 1.0e-3
    {
        return Err(refused(format!(
            "the image lies elsewhere than asked: {got:?} instead of {piece:?}"
        )));
    }
    raster.grid = *piece;
    for z in &mut raster.data {
        if *z < NO_DATA_BELOW || *z >= NO_DATA_FROM {
            *z = f32::NAN;
        }
    }
    Ok(raster)
}

/// The model over `bbox` (the CRS of the map) on the 1 m grid of the area, read from the service
/// in pieces. Cells the model does not hold (the sea, abroad) are `NaN`; an area without any
/// height is an error.
pub fn read_model(
    fetcher: &dyn Fetcher,
    model: Model,
    bbox: &BoundingBox,
) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut all = Raster::filled(grid, f32::NAN);
    for piece in pieces(&grid) {
        let url = coverage_url(model, &piece);
        let part = get_with_retries(fetcher, &url, |bytes| decode_piece(bytes, &piece, &url))?;
        all.paste(&part).map_err(|e| FetchError::Http {
            url: url.clone(),
            message: e.to_string(),
        })?;
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: DHM_WCS.to_string(),
            message: format!(
                "the {} holds no height inside the map area; it covers Denmark only",
                model.label()
            ),
        });
    }
    Ok(all)
}

/// [`read_model`] written as a Float32 GeoTIFF `out` with its world file. Offline, the model
/// stored at `out` is kept when it covers the area.
pub fn fetch_model(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    model: Model,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<HeightModel, FetchError> {
    if mode == FetchMode::Offline {
        let area = GridSpec::covering(bbox, 1.0).bounds();
        require_stored(out, &area, model.label())?;
        return Ok(HeightModel::default());
    }
    write_float_raster(
        &read_model(fetcher, model, bbox)?,
        root,
        out,
        model.source(),
    )?;
    Ok(HeightModel::default())
}

/// The rasters of Datafordeler: requested for the area and stored in the project folder.
pub struct DhmRasters {
    info: ProviderInfo,
}

impl DhmRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "datafordeler-dhm".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for DhmRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for DhmRasters {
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
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        // The service names no flight date; a stored image is renewed after 30 days.
        let flight = || None;
        fetch_wms_orthophoto(
            env,
            project,
            bbox,
            (&OrthophotoSource::Wms(WMS), "Datafordeler", &flight, None),
        )?;
        let root = project.dir().to_path_buf();
        fetch_area_heights(
            env,
            project,
            bbox,
            "denmark",
            (Model::Terrain.label(), Model::Surface.label()),
            &mut |surface, out: &Path, _progress: &mut dyn FnMut(Note)| {
                let model = if surface {
                    Model::Surface
                } else {
                    Model::Terrain
                };
                fetch_model(fetcher, mode, model, bbox, &root, out)
            },
            &mut |_, _, _, _| {},
        )?;
        Ok(())
    }

    /// The area at the sizes the services answer: heights at 1 m as Float32, the orthophoto as
    /// JPEG at 0.2 m. All three are stored in the project folder.
    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.bbox_25833;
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
                "Datafordeler terrain model (DHM)",
                HEIGHT_MB_PER_KM2,
                Part::Terrain,
            ),
            item(
                "Datafordeler orthophoto",
                ORTHOPHOTO_MB_PER_KM2,
                Part::Orthophoto,
            ),
            item(
                "Datafordeler surface model (DHM)",
                HEIGHT_MB_PER_KM2,
                Part::Surface,
            ),
        ]
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freemapper_adapter_api::project::{RasterProject, RasterRecords};
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use freemapper_sources::float_tiff::encode_float_geotiff;
    use std::path::PathBuf;

    /// The 10 cm layer holds images only around Copenhagen and answers a white image elsewhere, so a map
    /// anywhere else came out without an orthophoto (found at the Himmelbjerget).
    #[test]
    fn the_orthophoto_layer_covers_the_whole_country() {
        assert_eq!(WMS.layer, "orto_foraar_12_5");
        assert_eq!(WMS.max_px, 4000);
    }

    const COPENHAGEN: &[u8] = include_bytes!("../tests/fixtures/dhm-terraen-copenhagen-200m.tif");

    /// 100 m at the Rådhuspladsen of Copenhagen, whole metres of UTM 32.
    pub(crate) fn grid(side: u32) -> GridSpec {
        GridSpec {
            west: 722_000.0,
            north: 6_176_100.0,
            pixel_size: 1.0,
            width: side,
            height: side,
        }
    }

    /// A project of a 40 m square in memory, for the tests of the adapter.
    pub(crate) struct TestProject {
        pub(crate) dir: PathBuf,
        pub(crate) tiles: Vec<TileRecord>,
        pub(crate) ndsm_tiles: Vec<NdsmRecord>,
        pub(crate) orthophoto: Option<WmsRecord>,
        pub(crate) terrain: Option<WcsRecord>,
        pub(crate) surface: Option<WcsRecord>,
        pub(crate) side: u32,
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
            grid(self.side).bounds()
        }

        fn crs(&self) -> Crs {
            Crs::Utm32
        }
    }

    #[test]
    fn the_request_names_the_coverage_the_crs_the_box_and_the_pixels() {
        assert_eq!(
            coverage_url(Model::Terrain, &grid(100)),
            "https://wcs.datafordeler.dk/DHMNedboer/dhm_wcs/1.0.0/WCS?service=WCS&version=1.0.0\
             &request=GetCoverage&coverage=dhm_terraen&crs=EPSG:25832\
             &bbox=722000,6176000,722100,6176100&width=100&height=100&format=GTiff"
        );
        assert!(coverage_url(Model::Surface, &grid(100)).contains("coverage=dhm_overflade"));
        // No key in an address: the fetcher adds it.
        assert!(!coverage_url(Model::Terrain, &grid(100)).contains("apikey"));
    }

    #[test]
    fn a_piece_of_the_service_is_a_height_model_on_the_grid_that_was_asked_for() {
        let raster = decode_piece(COPENHAGEN, &grid(100), "u").unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (100, 100));
        assert_eq!(raster.grid, grid(100));
        // The centre of Copenhagen lies a few metres above the sea, and the model of the terrain
        // holds a height under every building.
        let heights: Vec<f32> = raster
            .data
            .iter()
            .copied()
            .filter(|z| z.is_finite())
            .collect();
        assert_eq!(heights.len(), 100 * 100);
        assert!(heights.iter().all(|z| (0.0..30.0).contains(z)));
    }

    #[test]
    fn what_the_service_marks_as_no_data_is_nan() {
        let mut mixed = Raster::filled(grid(4), 2.5_f32);
        mixed.set(1, 1, -9999.0);
        mixed.set(2, 2, f32::MAX);
        let bytes = encode_float_geotiff(&mixed).unwrap();
        let raster = decode_piece(&bytes, &grid(4), "u").unwrap();
        assert!(raster.get(1, 1).is_nan());
        assert!(raster.get(2, 2).is_nan());
        assert_eq!(raster.get(0, 0), 2.5);
    }

    #[test]
    fn an_answer_that_is_no_tiff_or_has_another_size_or_place_is_an_error_that_says_so() {
        // The service answers a box outside its extent with an exception report.
        let error = decode_piece(
            b"<ServiceExceptionReport>Requested BBOX is outside requested coverage BBOX (441000,6049000,894000,6403000)</ServiceExceptionReport>",
            &grid(100),
            "u",
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("outside requested coverage"), "{error}");
        let error = decode_piece(COPENHAGEN, &grid(50), "u")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("100 × 100 pixels instead of 50 × 50"),
            "{error}"
        );
        let elsewhere = GridSpec {
            west: 723_000.0,
            ..grid(100)
        };
        let error = decode_piece(COPENHAGEN, &elsewhere, "u")
            .unwrap_err()
            .to_string();
        assert!(error.contains("elsewhere"), "{error}");
    }

    #[test]
    fn a_grid_is_cut_into_pieces_of_a_kilometre_that_tile_it() {
        let big = GridSpec {
            width: 2300,
            height: 1100,
            ..grid(100)
        };
        let cut = pieces(&big);
        assert_eq!(cut.len(), 6);
        assert!(
            cut.iter()
                .all(|p| p.width <= PIECE_PX && p.height <= PIECE_PX)
        );
        let covered: u64 = cut
            .iter()
            .map(|p| u64::from(p.width) * u64::from(p.height))
            .sum();
        assert_eq!(covered, 2300 * 1100);
        assert_eq!(cut[0].west, big.west);
        assert_eq!(cut[0].north, big.north);
        assert_eq!(cut[3].north, big.north - 1000.0);
    }

    #[test]
    fn the_whole_model_is_read_piece_by_piece() {
        use freemapper_adapter_api::testing::MapFetcher;
        let fetcher = MapFetcher::default();
        let area = grid(100).bounds();
        fetcher.insert(
            &coverage_url(Model::Terrain, &grid(100)),
            COPENHAGEN.to_vec(),
        );
        let raster = read_model(&fetcher, Model::Terrain, &area).unwrap();
        assert_eq!(raster.grid, grid(100));
        // A box the service does not answer is an error that names the model.
        let sea = BoundingBox {
            min_e: 400_000.0,
            min_n: 6_100_000.0,
            max_e: 400_010.0,
            max_n: 6_100_010.0,
        };
        assert!(read_model(&fetcher, Model::Terrain, &sea).is_err());
    }

    #[test]
    fn the_models_name_themselves_for_the_log_and_the_record() {
        assert_eq!(Model::Terrain.label(), "terrain model (DHM terrain)");
        assert_eq!(Model::Surface.label(), "surface model (DHM surface)");
        assert_eq!(Model::Terrain.source(), "DHM terrain");
        assert_eq!(Model::Surface.source(), "DHM surface");
    }

    #[test]
    fn the_pieces_lie_where_their_pixels_are_at_any_pixel_size() {
        let big = GridSpec {
            width: 2300,
            height: 1100,
            pixel_size: 2.0,
            ..grid(100)
        };
        let cut = pieces(&big);
        assert_eq!(cut[1].west, big.west + 2000.0);
        assert_eq!(cut[2].west, big.west + 4000.0);
        assert_eq!(cut[3].north, big.north - 2000.0);
        assert_eq!((cut[2].width, cut[3].height), (300, 100));
        assert!(cut.iter().all(|p| p.pixel_size == 2.0));
    }

    /// A GeoTIFF of 2 × 2 cells whose upper left corner is `(west, north)`.
    fn small(west: f64, north: f64, pixel_size: f64, z: f32) -> Vec<u8> {
        let grid = GridSpec {
            west,
            north,
            pixel_size,
            width: 2,
            height: 2,
        };
        encode_float_geotiff(&Raster::filled(grid, z)).unwrap()
    }

    #[test]
    fn an_image_may_be_off_by_a_hundredth_of_a_metre_but_not_more() {
        let want = GridSpec {
            west: 0.0,
            north: 0.0,
            pixel_size: 1.0,
            width: 2,
            height: 2,
        };
        // Exactly the tolerance still passes, in every direction.
        assert!(decode_piece(&small(0.01, 0.0, 1.0, 1.0), &want, "u").is_ok());
        assert!(decode_piece(&small(0.0, 0.01, 1.0, 1.0), &want, "u").is_ok());
        assert!(decode_piece(&small(0.0, 0.0, 1.001, 1.0), &want, "u").is_ok());
        // The pixel size may differ by exactly a thousandth (0.002 - 0.001 is exact in binary).
        let fine = GridSpec {
            pixel_size: 0.001,
            ..want
        };
        assert!(decode_piece(&small(0.0, 0.0, 0.002, 1.0), &fine, "u").is_ok());
        // More than it fails, in each of the three alone.
        for bad in [
            small(0.5, 0.0, 1.0, 1.0),
            small(0.0, 0.5, 1.0, 1.0),
            small(0.0, 0.0, 1.5, 1.0),
        ] {
            let error = decode_piece(&bad, &want, "u").unwrap_err().to_string();
            assert!(error.contains("elsewhere"), "{error}");
        }
    }

    #[test]
    fn the_edges_of_what_counts_as_no_data() {
        let want = GridSpec {
            west: 0.0,
            north: 0.0,
            pixel_size: 1.0,
            width: 2,
            height: 2,
        };
        // -1000 m is a height (the Dead Sea would be), just below it is none.
        let deep = decode_piece(&small(0.0, 0.0, 1.0, -1000.0), &want, "u").unwrap();
        assert_eq!(deep.get(0, 0), -1000.0);
        let below = decode_piece(&small(0.0, 0.0, 1.0, -1000.5), &want, "u").unwrap();
        assert!(below.get(0, 0).is_nan());
        let top = decode_piece(&small(0.0, 0.0, 1.0, 1.0e30), &want, "u").unwrap();
        assert!(top.get(0, 0).is_nan());
        let high = decode_piece(&small(0.0, 0.0, 1.0, 9.0e29), &want, "u").unwrap();
        assert_eq!(high.get(0, 0), 9.0e29);
    }

    #[test]
    fn a_model_is_written_to_the_project_and_offline_it_must_be_there() {
        use freemapper_adapter_api::testing::MapFetcher;
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &coverage_url(Model::Terrain, &grid(100)),
            COPENHAGEN.to_vec(),
        );
        let area = grid(100).bounds();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("dgm1.tif");
        let offline = fetch_model(
            &fetcher,
            FetchMode::Offline,
            Model::Terrain,
            &area,
            dir.path(),
            &out,
        );
        assert!(offline.is_err(), "nothing is stored yet");
        fetch_model(
            &fetcher,
            FetchMode::Online,
            Model::Terrain,
            &area,
            dir.path(),
            &out,
        )
        .unwrap();
        assert!(out.exists());
        let stored = freemapper_sources::float_tiff::stored_grid(&out).unwrap();
        assert_eq!((stored.width, stored.height), (100, 100));
        fetch_model(
            &fetcher,
            FetchMode::Offline,
            Model::Terrain,
            &area,
            dir.path(),
            &out,
        )
        .unwrap();
    }

    #[test]
    fn the_estimate_counts_the_square_kilometres_of_the_area() {
        let bbox = BoundingBox {
            min_e: 700_000.0,
            min_n: 6_100_000.0,
            max_e: 702_000.0,
            max_n: 6_103_000.0,
        };
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let items = DhmRasters::new().estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        // 2 km × 3 km = 6 km².
        let mb = |part: Part| items.iter().find(|i| i.part == part).unwrap().megabytes;
        assert_eq!(items.len(), 3);
        assert_eq!(mb(Part::Terrain), 24.0);
        assert_eq!(mb(Part::Surface), 24.0);
        assert_eq!(mb(Part::Orthophoto), 27.0);
    }
}
