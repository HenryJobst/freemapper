// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Norway from Kartverket: the terrain model (`las_dtm`) and the surface model
//! (`las_dom`) of the Geonorge WCS, a seamless mosaic of the laser surveys with a 0.25 m grid. The
//! server reprojects to the CRS of the map and resamples to the pixel count it is told, so a
//! request for a box of whole metres with that many pixels gives the 1 m grid of the area;
//! nothing is warped here. There is no orthophoto: Norge i bilder needs a GeoID account.

use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, one_line};
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, OrthophotoInput, ProviderInfo, RasterArea, RasterBackend,
    RasterKind, StoredRasters,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::{decode_float_tiff, require_stored};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{fetch_area_heights, write_heights};

/// The id of the provider.
pub const PROVIDER: &str = "kartverket";

/// MB of a height model per km² at 1 m: a Float32 raster, 4 MB for a kilometre as it comes.
const HEIGHT_MB_PER_KM2: f64 = 4.0;

/// The most pixels of one answer per side: a kilometre at 1 m.
pub const PIECE_PX: u32 = 1000;

/// The heights in metres a cell may hold. The service marks a cell without a height with a huge
/// value, and near the coast (the harbour of Bergen) it also answers values like 5.7e29 or
/// 1e22, which a bound of 1e30 let through and which broke the contours. Norway stands between
/// the sea floor of the fjords and 2469 m; a value outside this range is no height.
const HEIGHT_RANGE: std::ops::RangeInclusive<f32> = -1000.0..=4000.0;

/// A height model of Kartverket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// The terrain, coverage `las_dtm`.
    Dtm,
    /// The surface with buildings and trees, coverage `las_dom`.
    Dsm,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Dtm => "terrain model (Kartverket DTM)",
            Self::Dsm => "surface model (Kartverket DOM)",
        }
    }

    /// The model as the record names its source.
    pub fn source(self) -> &'static str {
        match self {
            Self::Dtm => "Kartverket DTM",
            Self::Dsm => "Kartverket DOM",
        }
    }

    /// The WCS of the model.
    pub fn service(self) -> &'static str {
        match self {
            Self::Dtm => "https://wcs.geonorge.no/skwms1/wcs.hoyde-dtm_somlos",
            Self::Dsm => "https://wcs.geonorge.no/skwms1/wcs.hoyde-dom_somlos",
        }
    }

    fn coverage(self) -> &'static str {
        match self {
            Self::Dtm => "las_dtm",
            Self::Dsm => "las_dom",
        }
    }
}

/// The request for `piece` (a 1 m grid in `crs`): the model as a Float32 GeoTIFF of exactly the
/// pixels of the grid.
pub fn coverage_url(model: Model, crs: Crs, piece: &GridSpec) -> String {
    let b = piece.bounds();
    format!(
        "{}?service=WCS&version=1.0.0&request=GetCoverage&coverage={}&CRS=EPSG:{}\
         &BBOX={},{},{},{}&WIDTH={}&HEIGHT={}&FORMAT=GeoTIFF",
        model.service(),
        model.coverage(),
        crs.epsg(),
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
    let spans = |len: u32| {
        (0..len)
            .step_by(PIECE_PX as usize)
            .map(move |start| (start, PIECE_PX.min(len - start)))
    };
    spans(grid.height)
        .flat_map(|(top, height)| {
            spans(grid.width).map(move |(left, width)| GridSpec {
                west: grid.west + f64::from(left) * grid.pixel_size,
                north: grid.north - f64::from(top) * grid.pixel_size,
                pixel_size: grid.pixel_size,
                width,
                height,
            })
        })
        .collect()
}

/// Whether `bytes` is a tiled TIFF that names the size of `piece` and has no data in any tile
/// (every tile has a byte count of 0): what the service answers where no laser survey covers the
/// box (1135 bytes for a piece of 100 × 100 pixels, measured on 2026-12-22 in Finnmark and on
/// Svalbard).
fn header_only(bytes: &[u8], piece: &GridSpec) -> bool {
    let word = |at: usize| {
        bytes
            .get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
    };
    let long = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if bytes.get(..4) != Some(&[0x49, 0x49, 0x2a, 0x00][..]) {
        return false;
    }
    let Some(entries) = long(4).and_then(|ifd| word(ifd as usize).map(|n| (ifd as usize, n)))
    else {
        return false;
    };
    let (mut width, mut height, mut counts) = (None, None, None);
    for i in 0..usize::from(entries.1) {
        let at = entries.0 + 2 + i * 12;
        let entry = (word(at), word(at + 2), long(at + 4), long(at + 8));
        match entry {
            (Some(256), _, _, Some(v)) => width = Some(v & 0xffff),
            (Some(257), _, _, Some(v)) => height = Some(v & 0xffff),
            (Some(325), Some(4), Some(count), Some(v)) => {
                counts = Some(if count == 1 {
                    vec![v]
                } else {
                    (0..count as usize)
                        .map(|k| long(v as usize + 4 * k))
                        .collect::<Option<Vec<_>>>()
                        .unwrap_or_else(|| vec![1])
                });
            }
            _ => {}
        }
    }
    (width, height) == (Some(piece.width), Some(piece.height))
        && counts.is_some_and(|c| c.iter().all(|&n| n == 0))
}

/// One answer of the service as the heights of `piece`, or why it is none (an exception report,
/// a page of a proxy, an image of another size or place). The server writes the corner of the
/// box to a few millimetres, so a corner within a centimetre counts as the one asked for.
pub fn decode_piece(bytes: &[u8], piece: &GridSpec, url: &str) -> Result<Raster<f32>, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    if header_only(bytes, piece) {
        return Ok(Raster::filled(*piece, f32::NAN));
    }
    let mut raster = decode_float_tiff(bytes).map_err(|e| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
            200,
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
        if !HEIGHT_RANGE.contains(z) {
            *z = f32::NAN;
        }
    }
    Ok(raster)
}

/// The model over `bbox` (the CRS `crs`) on the 1 m grid of the area, read from the service in
/// pieces. Cells the model does not hold (the sea, abroad, land without a laser survey) are
/// `NaN`; an area without any height is an error.
pub fn read_model(
    fetcher: &dyn Fetcher,
    model: Model,
    crs: Crs,
    bbox: &BoundingBox,
) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut all = Raster::filled(grid, f32::NAN);
    for piece in pieces(&grid) {
        let url = coverage_url(model, crs, &piece);
        let part = get_with_retries(fetcher, &url, |bytes| decode_piece(bytes, &piece, &url))?;
        all.paste(&part).map_err(|e| FetchError::Http {
            url: url.clone(),
            message: e.to_string(),
        })?;
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: model.service().to_string(),
            message: format!(
                "the {} holds no height inside the map area; it covers the land that Kartverket \
                 has surveyed with a laser",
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
    crs: Crs,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<HeightModel, FetchError> {
    if mode == FetchMode::Offline {
        let area = GridSpec::covering(bbox, 1.0).bounds();
        require_stored(out, &area, model.label())?;
        return Ok(HeightModel::default());
    }
    write_heights(
        &read_model(fetcher, model, crs, bbox)?,
        root,
        out,
        model.source(),
    )
}

/// The rasters of Kartverket: requested for the area and stored in the project folder.
pub struct KartverketRasters {
    info: ProviderInfo,
}

impl KartverketRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "kartverket".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for KartverketRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for KartverketRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The terrain model (required) and the surface model (a template: a failure costs a warning
    /// and a stored one stays while it covers the area). There is no orthophoto.
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (fetcher, mode) = (env.fetcher, env.mode);
        let crs = project.crs();
        {
            let records = project.records();
            *records.orthophoto = None;
            records.tiles.clear();
            records.ndsm_tiles.clear();
        }
        let root = project.dir().to_path_buf();
        fetch_area_heights(
            env,
            project,
            bbox,
            "norway",
            (Model::Dtm.label(), Model::Dsm.label()),
            &mut |surface, out: &Path, _progress: &mut dyn FnMut(Note)| {
                let model = if surface { Model::Dsm } else { Model::Dtm };
                fetch_model(fetcher, mode, model, crs, bbox, &root, out)
            },
            &mut |_, _, _, _| {},
        )?;
        Ok(())
    }

    /// The area at the size the service answers: heights at 1 m as Float32.
    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.bbox_25833;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let item = |what: &str, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes: km2 * HEIGHT_MB_PER_KM2,
            cached: false,
            part,
            store: Store::Project,
        };
        vec![
            item("Kartverket terrain model (DTM)", Part::Terrain),
            item("Kartverket surface model (DOM)", Part::Surface),
        ]
    }

    /// No orthophoto; the heights lie in the project folder.
    fn derive_inputs(
        &self,
        _: &DeriveEnv<'_>,
        _: &StoredRasters<'_>,
        _: &RasterArea,
    ) -> DeriveInputs {
        DeriveInputs {
            outdated: Vec::new(),
            orthophoto: Ok(OrthophotoInput::Absent),
            dtm: Ok(HeightInput::Stored),
            dsm: Some(Ok(HeightInput::Stored)),
            ndsm: Vec::new(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freemapper_adapter_api::project::{RasterProject, RasterRecords};
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::float_tiff::encode_float_geotiff;

    const OSLO_DTM: &[u8] = include_bytes!("../tests/fixtures/dtm-oslo-100m.tif");
    const OSLO_DOM: &[u8] = include_bytes!("../tests/fixtures/dom-oslo-100m.tif");
    const NO_LASER: &[u8] = include_bytes!("../tests/fixtures/dtm-nodata-100m.tif");

    /// 100 m in Oslo, whole metres of UTM 32.
    pub(crate) fn area() -> BoundingBox {
        BoundingBox {
            min_e: 598_000.0,
            min_n: 6_643_000.0,
            max_e: 598_100.0,
            max_n: 6_643_100.0,
        }
    }

    pub(crate) fn grid(side: u32) -> GridSpec {
        GridSpec {
            west: 598_000.0,
            north: 6_643_100.0,
            pixel_size: 1.0,
            width: side,
            height: side,
        }
    }

    /// The piece of the fixture without a laser survey, in UTM 33.
    fn no_laser_grid() -> GridSpec {
        GridSpec {
            west: 560_000.0,
            north: 7_750_100.0,
            ..grid(100)
        }
    }

    #[test]
    fn the_request_names_the_coverage_the_crs_the_box_and_the_pixels() {
        assert_eq!(
            coverage_url(Model::Dtm, Crs::Utm32, &grid(100)),
            "https://wcs.geonorge.no/skwms1/wcs.hoyde-dtm_somlos?service=WCS&version=1.0.0\
             &request=GetCoverage&coverage=las_dtm&CRS=EPSG:25832\
             &BBOX=598000,6643000,598100,6643100&WIDTH=100&HEIGHT=100&FORMAT=GeoTIFF"
        );
        let dom = coverage_url(Model::Dsm, Crs::Utm34, &grid(100));
        assert!(dom.starts_with("https://wcs.geonorge.no/skwms1/wcs.hoyde-dom_somlos?"));
        assert!(dom.contains("coverage=las_dom") && dom.contains("CRS=EPSG:25834"));
        let east = coverage_url(Model::Dtm, Crs::Utm35, &grid(100));
        assert!(east.contains("coverage=las_dtm") && east.contains("CRS=EPSG:25835"));
    }

    #[test]
    fn a_piece_of_the_service_is_a_height_model_on_the_grid_that_was_asked_for() {
        for bytes in [OSLO_DTM, OSLO_DOM] {
            let raster = decode_piece(bytes, &grid(100), "u").unwrap();
            assert_eq!(raster.grid, grid(100));
            let heights: Vec<f32> = raster
                .data
                .iter()
                .copied()
                .filter(|z| z.is_finite())
                .collect();
            assert!(heights.len() > 9_000, "{}", heights.len());
            assert!(heights.iter().all(|z| (-5.0..400.0).contains(z)));
        }
    }

    #[test]
    fn land_without_a_laser_survey_is_no_height() {
        // The service answers a header that names the size and holds no pixels.
        let raster = decode_piece(NO_LASER, &no_laser_grid(), "u").unwrap();
        assert_eq!(raster.grid, no_laser_grid());
        assert!(raster.data.iter().all(|z| z.is_nan()));
        // A header of another size is no answer for the piece, and a cut-off full answer is none.
        assert!(decode_piece(NO_LASER, &grid(50), "u").is_err());
        assert!(decode_piece(&OSLO_DTM[..OSLO_DTM.len() / 2], &grid(100), "u").is_err());
        // And a cell among heights, in either direction.
        let mut mixed = Raster::filled(grid(4), 2.5_f32);
        mixed.set(1, 1, f32::MAX);
        mixed.set(2, 2, -f32::MAX);
        let bytes = encode_float_geotiff(&mixed).unwrap();
        let raster = decode_piece(&bytes, &grid(4), "u").unwrap();
        assert!(raster.get(1, 1).is_nan() && raster.get(2, 2).is_nan());
        assert_eq!(raster.get(0, 0), 2.5);
        // Garbage below the old bound of 1e30 is no height either; the edges of the range count.
        let mut odd = Raster::filled(grid(4), 2.5_f32);
        for (x, z) in [(0, 5.7e29_f32), (1, -9103.95), (2, 4000.1), (3, -1000.1)] {
            odd.set(x, 0, z);
        }
        odd.set(0, 1, 4000.0);
        odd.set(1, 1, -1000.0);
        let bytes = encode_float_geotiff(&odd).unwrap();
        let raster = decode_piece(&bytes, &grid(4), "u").unwrap();
        assert!((0..4).all(|x| raster.get(x, 0).is_nan()));
        assert_eq!((raster.get(0, 1), raster.get(1, 1)), (4000.0, -1000.0));
    }

    #[test]
    fn an_answer_that_is_no_tiff_or_has_another_size_or_place_is_an_error_that_says_so() {
        let error = decode_piece(b"<ServiceExceptionReport/>", &grid(100), "u")
            .unwrap_err()
            .to_string();
        assert!(error.contains("no height model"), "{error}");
        let error = decode_piece(OSLO_DTM, &grid(50), "u")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("100 × 100 pixels instead of 50 × 50"),
            "{error}"
        );
        let shifted = GridSpec {
            west: 599_000.0,
            ..grid(100)
        };
        let error = decode_piece(OSLO_DTM, &shifted, "u")
            .unwrap_err()
            .to_string();
        assert!(error.contains("elsewhere"), "{error}");
    }

    #[test]
    fn a_big_area_is_cut_into_pieces_that_tile_it() {
        let big = GridSpec {
            width: 2500,
            height: 1800,
            ..grid(1)
        };
        let parts = pieces(&big);
        assert_eq!(parts.len(), 6);
        assert!(
            parts
                .iter()
                .all(|p| p.width <= PIECE_PX && p.height <= PIECE_PX)
        );
        assert_eq!(
            parts
                .iter()
                .map(|p| u64::from(p.width) * u64::from(p.height))
                .sum::<u64>(),
            2500 * 1800
        );
        assert_eq!((parts[0].west, parts[0].north), (big.west, big.north));
        assert_eq!(parts[1].west, big.west + 1000.0);
        assert_eq!(parts[3].north, big.north - 1000.0);
    }

    #[test]
    fn a_model_is_read_piece_by_piece_onto_the_grid_of_the_area() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &coverage_url(Model::Dtm, Crs::Utm32, &grid(100)),
            OSLO_DTM.to_vec(),
        );
        let raster = read_model(&fetcher, Model::Dtm, Crs::Utm32, &area()).unwrap();
        assert_eq!(raster.grid, grid(100));
    }

    #[test]
    fn an_area_without_a_height_is_an_error_that_names_the_model() {
        let fetcher = MapFetcher::default();
        let empty = no_laser_grid();
        let bbox = empty.bounds();
        fetcher.insert(
            &coverage_url(Model::Dsm, Crs::Utm33, &empty),
            NO_LASER.to_vec(),
        );
        let error = read_model(&fetcher, Model::Dsm, Crs::Utm33, &bbox)
            .unwrap_err()
            .to_string();
        assert!(error.contains("surface model (Kartverket DOM)"), "{error}");
        assert!(error.contains("hoyde-dom_somlos"), "{error}");
    }

    #[test]
    fn the_estimate_lists_both_models_and_no_orthophoto() {
        use freemapper_adapter_api::cache::CacheDir;
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let b = BoundingBox {
            min_e: 1000.0,
            min_n: 500.0,
            max_e: 3000.0,
            max_n: 1500.0,
        };
        let items = KartverketRasters::new().estimate(
            &EstimateArea {
                bbox_25833: b,
                map_bbox: b,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        let parts: Vec<_> = items.iter().map(|i| i.part).collect();
        assert_eq!(parts, [Part::Terrain, Part::Surface]);
        assert!(items.iter().all(|i| (i.megabytes - 8.0).abs() < 1e-9));
        assert!(items.iter().all(|i| !i.cached && i.store == Store::Project));
    }

    #[test]
    fn a_model_names_its_source() {
        assert_eq!(Model::Dtm.source(), "Kartverket DTM");
        assert_eq!(Model::Dsm.source(), "Kartverket DOM");
    }

    #[test]
    fn pieces_keep_the_pixel_size_and_place_by_it() {
        let big = GridSpec {
            pixel_size: 2.0,
            width: 1500,
            height: 1200,
            ..grid(1)
        };
        let parts = pieces(&big);
        assert_eq!(parts.len(), 4);
        assert!(parts.iter().all(|p| p.pixel_size == 2.0));
        assert_eq!(parts[1].west, big.west + 2000.0);
        assert_eq!((parts[1].width, parts[1].height), (500, 1000));
        assert_eq!(parts[2].north, big.north - 2000.0);
        assert_eq!((parts[3].width, parts[3].height), (500, 200));
    }

    #[test]
    fn a_corner_or_a_cell_size_off_by_more_than_the_tolerance_is_refused() {
        let at = |west: f64, north: f64, pixel_size: f64| GridSpec {
            west,
            north,
            pixel_size,
            ..grid(100)
        };
        let (w, n) = (598_000.0, 6_643_100.0);
        assert!(decode_piece(OSLO_DTM, &at(w + 0.005, n, 1.0), "u").is_ok());
        assert!(decode_piece(OSLO_DTM, &at(w, n - 0.005, 1.0), "u").is_ok());
        assert!(decode_piece(OSLO_DTM, &at(w, n, 1.0005), "u").is_ok());
        assert!(decode_piece(OSLO_DTM, &at(w + 0.02, n, 1.0), "u").is_err());
        assert!(decode_piece(OSLO_DTM, &at(w, n - 0.02, 1.0), "u").is_err());
        assert!(decode_piece(OSLO_DTM, &at(w, n, 1.01), "u").is_err());
    }

    #[test]
    fn a_model_is_written_to_the_project_and_offline_it_must_be_there() {
        use freemapper_adapter_api::testing::MapFetcher;
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &coverage_url(Model::Dtm, Crs::Utm32, &grid(100)),
            OSLO_DTM.to_vec(),
        );
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("dtm.tif");
        let offline = |mode| {
            fetch_model(
                &fetcher,
                mode,
                Model::Dtm,
                Crs::Utm32,
                &area(),
                dir.path(),
                &out,
            )
        };
        assert!(
            offline(FetchMode::Offline).is_err(),
            "nothing is stored yet"
        );
        offline(FetchMode::Online).unwrap();
        let stored = freemapper_sources::float_tiff::stored_grid(&out).unwrap();
        assert_eq!((stored.width, stored.height), (100, 100));
        offline(FetchMode::Offline).unwrap();
    }

    pub(crate) struct TestProject {
        pub(crate) dir: std::path::PathBuf,
        pub(crate) tiles: Vec<TileRecord>,
        pub(crate) ndsm_tiles: Vec<NdsmRecord>,
        pub(crate) orthophoto: Option<WmsRecord>,
        pub(crate) terrain: Option<WcsRecord>,
        pub(crate) surface: Option<WcsRecord>,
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

    /// One fetch of the area with `dtm` as the answer for the terrain.
    fn fetched(dtm: Vec<u8>) -> (TestProject, Vec<Note>, tempfile::TempDir) {
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::registry::Registry;
        use freemapper_adapter_api::testing::MapFetcher;
        let fetcher = MapFetcher::default();
        fetcher.insert(&coverage_url(Model::Dtm, Crs::Utm32, &grid(100)), dtm);
        fetcher.insert(
            &coverage_url(Model::Dsm, Crs::Utm32, &grid(100)),
            OSLO_DOM.to_vec(),
        );
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let regions = Registry::new();
        let mut project = TestProject {
            dir: dir.path().to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let mut notes = Vec::new();
        let mut progress = |note: Note| notes.push(note);
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        KartverketRasters::new()
            .fetch(&mut env, &mut project, &area())
            .unwrap();
        (project, notes, dir)
    }

    #[test]
    fn the_backend_stores_both_models_and_no_orthophoto() {
        let (project, notes, _dir) = fetched(OSLO_DTM.to_vec());
        assert!(project.terrain.is_some() && project.surface.is_some());
        assert!(project.orthophoto.is_none());
        assert!(
            notes.iter().all(|n| !n.id().starts_with("warning-")),
            "{notes:?}"
        );
    }

    /// The coast, or land no laser has seen: the map is made, and the run says how much of it
    /// has no heights.
    #[test]
    fn a_terrain_with_gaps_is_stored_with_a_warning_that_names_the_share() {
        let mut dtm = decode_float_tiff(OSLO_DTM).unwrap();
        for y in 0..25 {
            for x in 0..100 {
                dtm.set(x, y, -32767.0);
            }
        }
        let bytes = freemapper_sources::float_tiff::encode_float_geotiff(&dtm).unwrap();
        let (project, notes, _dir) = fetched(bytes);
        assert!(project.terrain.is_some());
        let warning = notes
            .iter()
            .find(|n| n.id() == "warning-terrain-area-uncovered")
            .unwrap_or_else(|| panic!("{notes:?}"));
        assert!(format!("{warning:?}").contains("25.0"), "{warning:?}");
    }
}
