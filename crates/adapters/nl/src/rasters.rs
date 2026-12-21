// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of the Netherlands from PDOK: the terrain model (AHN DTM) and the surface model
//! (AHN DSM), both from one WCS (CC0), and the aerial photographs of the WMS of Beeldmateriaal
//! Nederland. The server reprojects to the CRS of the map and resamples to the pixel count it is
//! told, so a request for a box of whole metres with that many pixels gives the 1 m grid of the
//! area; nothing is warped here.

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
pub const PROVIDER: &str = "pdok";

/// The WMS of the aerial photographs of Beeldmateriaal Nederland at PDOK: the current national
/// mosaic at 8 cm, asked for in the CRS of the map, at most 2500 px a side.
pub const WMS: WmsService = WmsService {
    url: Cow::Borrowed("https://service.pdok.nl/hwh/luchtfotorgb/wms/v1_0"),
    layer: Cow::Borrowed("Actueel_orthoHR"),
    crs: Crs::Utm31,
    extra: Cow::Borrowed(""),
    max_px: 2500,
};

/// MB of a height model per km² at 1 m: a Float32 raster, deflated, measured on 100 m of Utrecht
/// (27 kB, a fifth of it empty under buildings, so 2.7 MB), rounded up.
const HEIGHT_MB_PER_KM2: f64 = 3.0;
/// MB of the orthophoto per km² at 0.2 m, measured on a 1000 px JPEG of 0.04 km² (271 kB).
pub const ORTHOPHOTO_MB_PER_KM2: f64 = 6.8;

/// The WCS of the AHN at PDOK.
pub const AHN_WCS: &str = "https://service.pdok.nl/rws/ahn/wcs/v1_0";

/// The most pixels of one answer per side: a kilometre at 1 m, about 3 MB.
pub const PIECE_PX: u32 = 1000;

/// What the service writes into a cell without a height: the largest float. Anything from here
/// up is no height.
const NO_DATA_FROM: f32 = 1.0e30;

/// A height model of the AHN.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// The terrain, `dtm_05m`.
    Dtm,
    /// The surface with buildings and trees, `dsm_05m`.
    Dsm,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Dtm => "terrain model (AHN DTM)",
            Self::Dsm => "surface model (AHN DSM)",
        }
    }

    /// The model as the record names its source.
    pub fn source(self) -> &'static str {
        match self {
            Self::Dtm => "AHN DTM",
            Self::Dsm => "AHN DSM",
        }
    }

    fn coverage(self) -> &'static str {
        match self {
            Self::Dtm => "dtm_05m",
            Self::Dsm => "dsm_05m",
        }
    }
}

/// The request for `piece` (a 1 m grid in the CRS of the map): the model as a Float32 GeoTIFF of
/// exactly the pixels of the grid. Asking for the pixel count lets the server resample from its
/// 0.5 m grid in RD New, whose rows do not run along the UTM axes.
pub fn coverage_url(model: Model, piece: &GridSpec) -> String {
    let b = piece.bounds();
    let crs = format!(
        "http://www.opengis.net/def/crs/EPSG/0/{}",
        Crs::Utm31.epsg()
    );
    format!(
        "{AHN_WCS}?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage&COVERAGEID={}&FORMAT=image/tiff\
         &SUBSETTINGCRS={crs}&OUTPUTCRS={crs}\
         &SUBSET=x({},{})&SUBSET=y({},{})&SCALESIZE=x({}),y({})",
        model.coverage(),
        b.min_e,
        b.max_e,
        b.min_n,
        b.max_n,
        piece.width,
        piece.height
    )
}

/// The pieces of `grid`: sub-grids of at most [`PIECE_PX`] pixels a side that tile it.
pub fn pieces(grid: &GridSpec) -> Vec<GridSpec> {
    let mut out = Vec::new();
    let mut top = 0;
    while top < grid.height {
        let height = PIECE_PX.min(grid.height - top);
        let mut left = 0;
        while left < grid.width {
            let width = PIECE_PX.min(grid.width - left);
            out.push(GridSpec {
                west: grid.west + f64::from(left) * grid.pixel_size,
                north: grid.north - f64::from(top) * grid.pixel_size,
                pixel_size: grid.pixel_size,
                width,
                height,
            });
            left += width;
        }
        top += height;
    }
    out
}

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
        if *z >= NO_DATA_FROM {
            *z = f32::NAN;
        }
    }
    Ok(raster)
}

/// The holes of `raster` filled from their surroundings, up to `reach` cells from a height. The
/// model has no height under buildings and other objects, and without one the contours and the
/// relief of a map break at every house. Each pass gives an empty cell next to a height the mean
/// of its neighbours that have one, so a hole closes from its edge inwards; what lies farther than
/// `reach` from every height (the sea, abroad) stays empty.
pub fn fill_voids(raster: &mut Raster<f32>, reach: u32) {
    let (width, height) = (raster.grid.width as i64, raster.grid.height as i64);
    let index = |x: i64, y: i64| (y * width + x) as usize;
    // The empty cells next to a height: the only ones a pass can fill. After the first scan a
    // pass looks at these cells alone, so the sea far from the land costs nothing.
    let mut frontier: Vec<(i64, i64)> = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if !raster.data[index(x, y)].is_finite() && has_height_around(raster, x, y) {
                frontier.push((x, y));
            }
        }
    }
    for _ in 0..reach {
        if frontier.is_empty() {
            return;
        }
        // Every cell of a pass is read from the state before it, so the order does not matter.
        let filled: Vec<f32> = frontier
            .iter()
            .map(|&(x, y)| mean_around(raster, x, y))
            .collect();
        for (&(x, y), z) in frontier.iter().zip(filled) {
            raster.data[index(x, y)] = z;
        }
        let mut next = Vec::new();
        for &(x, y) in &frontier {
            for (dx, dy) in NEIGHBOURS {
                let (nx, ny) = (x + dx, y + dy);
                if (0..width).contains(&nx)
                    && (0..height).contains(&ny)
                    && !raster.data[index(nx, ny)].is_finite()
                {
                    next.push((nx, ny));
                }
            }
        }
        next.sort_unstable();
        next.dedup();
        frontier = next;
    }
}

/// Whether one of the eight neighbours of the cell holds a height.
fn has_height_around(raster: &Raster<f32>, x: i64, y: i64) -> bool {
    NEIGHBOURS
        .iter()
        .any(|&(dx, dy)| neighbour(raster, x + dx, y + dy).is_some())
}

/// The mean of the heights among the eight neighbours of the cell (`NaN` when there is none).
fn mean_around(raster: &Raster<f32>, x: i64, y: i64) -> f32 {
    let (mut sum, mut count) = (0.0_f32, 0_u32);
    for (dx, dy) in NEIGHBOURS {
        if let Some(z) = neighbour(raster, x + dx, y + dy) {
            sum += z;
            count += 1;
        }
    }
    sum / count as f32
}

/// The height at a cell, `None` outside the raster or where it holds none.
fn neighbour(raster: &Raster<f32>, x: i64, y: i64) -> Option<f32> {
    let (width, height) = (raster.grid.width as i64, raster.grid.height as i64);
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return None;
    }
    let z = raster.data[(y * width + x) as usize];
    z.is_finite().then_some(z)
}

const NEIGHBOURS: [(i64, i64); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

/// How far a hole is filled from the nearest height, in metres: a building of 100 m closes from
/// both sides. The sea at the coast gets a shelf of the same width, which the water of the map
/// covers.
pub const FILL_REACH_M: u32 = 50;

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
            url: AHN_WCS.to_string(),
            message: format!(
                "the {} holds no height inside the map area; it covers the Netherlands only",
                model.label()
            ),
        });
    }
    fill_voids(&mut all, FILL_REACH_M);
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

/// The rasters of PDOK: requested for the area and stored in the project folder.
pub struct PdokRasters {
    info: ProviderInfo,
}

impl PdokRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "pdok-ahn".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for PdokRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for PdokRasters {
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
            (&OrthophotoSource::Wms(WMS), "PDOK", &flight, None),
        )?;
        let root = project.dir().to_path_buf();
        fetch_area_heights(
            env,
            project,
            bbox,
            "netherlands",
            (Model::Dtm.label(), Model::Dsm.label()),
            &mut |surface, out: &Path, _progress: &mut dyn FnMut(Note)| {
                let model = if surface { Model::Dsm } else { Model::Dtm };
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
                "PDOK terrain model (AHN DTM)",
                HEIGHT_MB_PER_KM2,
                Part::Terrain,
            ),
            item("PDOK orthophoto", ORTHOPHOTO_MB_PER_KM2, Part::Orthophoto),
            item(
                "PDOK surface model (AHN DSM)",
                HEIGHT_MB_PER_KM2,
                Part::Surface,
            ),
        ]
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::BoundingBox;
    use freemapper_sources::float_tiff::encode_float_geotiff;
    use freemapper_sources::raster::{GridSpec, Raster};

    const UTRECHT: &[u8] = include_bytes!("../tests/fixtures/ahn-dtm-utrecht-100m.tif");
    const SEA: &[u8] = include_bytes!("../tests/fixtures/ahn-dtm-zandvoort-100m.tif");

    /// 100 m in the west of Utrecht, whole metres of UTM 31.
    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 640_600.0,
            min_n: 5_772_700.0,
            max_e: 640_700.0,
            max_n: 5_772_800.0,
        }
    }

    /// The piece over the sea at Zandvoort, where the service answers NoData only.
    fn sea_grid() -> GridSpec {
        GridSpec {
            west: 602_900.0,
            north: 5_805_000.0,
            ..grid(100)
        }
    }

    pub(crate) fn grid(side: u32) -> GridSpec {
        GridSpec {
            west: 640_600.0,
            north: 5_772_800.0,
            pixel_size: 1.0,
            width: side,
            height: side,
        }
    }

    #[test]
    fn the_request_names_the_coverage_the_crs_the_box_and_the_pixels() {
        assert_eq!(
            coverage_url(Model::Dtm, &grid(100)),
            "https://service.pdok.nl/rws/ahn/wcs/v1_0?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage\
             &COVERAGEID=dtm_05m&FORMAT=image/tiff\
             &SUBSETTINGCRS=http://www.opengis.net/def/crs/EPSG/0/25831\
             &OUTPUTCRS=http://www.opengis.net/def/crs/EPSG/0/25831\
             &SUBSET=x(640600,640700)&SUBSET=y(5772700,5772800)&SCALESIZE=x(100),y(100)"
        );
        assert!(coverage_url(Model::Dsm, &grid(100)).contains("COVERAGEID=dsm_05m"));
    }

    #[test]
    fn a_piece_of_the_service_is_a_height_model_on_the_grid_that_was_asked_for() {
        let raster = decode_piece(UTRECHT, &grid(100), "u").unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (100, 100));
        assert_eq!(raster.grid, grid(100));
        // Utrecht lies a few metres above sea level. The model has no height under buildings
        // and other objects, so a good part of the cells are empty.
        let heights: Vec<f32> = raster
            .data
            .iter()
            .copied()
            .filter(|z| z.is_finite())
            .collect();
        assert!(heights.iter().all(|z| (-5.0..30.0).contains(z)));
        assert!(
            heights.len() > 5_000 && heights.len() < 9_000,
            "{}",
            heights.len()
        );
    }

    #[test]
    fn what_the_service_marks_as_no_data_is_nan() {
        // A piece over the sea: the service fills it with its NoData value (the largest float).
        let sea = decode_piece(SEA, &sea_grid(), "u").unwrap();
        assert!(sea.data.iter().all(|z| z.is_nan()));
        // And a cell among heights.
        let mut mixed = Raster::filled(grid(4), 2.5_f32);
        mixed.set(1, 1, f32::MAX);
        let bytes = encode_float_geotiff(&mixed).unwrap();
        let raster = decode_piece(&bytes, &grid(4), "u").unwrap();
        assert!(raster.get(1, 1).is_nan());
        assert_eq!(raster.get(0, 0), 2.5);
    }

    #[test]
    fn an_answer_that_is_no_tiff_or_has_another_size_or_place_is_an_error_that_says_so() {
        let error = decode_piece(
            b"<ows:ExceptionReport>boom</ows:ExceptionReport>",
            &grid(100),
            "u",
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("no height model"), "{error}");
        let error = decode_piece(UTRECHT, &grid(50), "u")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("100 × 100 pixels instead of 50 × 50"),
            "{error}"
        );
        let shifted = GridSpec {
            west: 641_600.0,
            ..grid(100)
        };
        let error = decode_piece(UTRECHT, &shifted, "u")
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
        assert_eq!(parts[0].west, big.west);
        assert_eq!(parts[0].north, big.north);
    }

    #[test]
    fn a_model_is_read_piece_by_piece_onto_the_grid_of_the_area() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&coverage_url(Model::Dtm, &grid(100)), UTRECHT.to_vec());
        let raster = read_model(&fetcher, Model::Dtm, &area()).unwrap();
        assert_eq!(raster.grid, grid(100));
        assert!(raster.data.iter().all(|z| z.is_finite()));
    }

    #[test]
    fn an_area_outside_the_country_is_an_error_that_names_the_model() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&coverage_url(Model::Dsm, &sea_grid()), SEA.to_vec());
        let sea = sea_grid().bounds();
        let error = read_model(&fetcher, Model::Dsm, &sea)
            .unwrap_err()
            .to_string();
        assert!(error.contains("holds no height"), "{error}");
        assert!(error.contains("surface model"), "{error}");
    }

    /// A raster of `side` × `side` cells, all `z`.
    fn flat(side: u32, z: f32) -> Raster<f32> {
        Raster::filled(grid(side), z)
    }

    #[test]
    fn the_pieces_of_a_coarser_grid_lie_a_piece_apart_in_metres() {
        let big = GridSpec {
            width: 2500,
            height: 1800,
            pixel_size: 2.0,
            ..grid(1)
        };
        let step = f64::from(PIECE_PX) * 2.0;
        for (i, part) in pieces(&big).iter().enumerate() {
            let (row, column) = ((i / 3) as f64, (i % 3) as f64);
            assert_eq!(part.west, big.west + column * step, "piece {i}");
            assert_eq!(part.north, big.north - row * step, "piece {i}");
        }
    }

    #[test]
    fn an_answer_that_lies_a_few_centimetres_north_of_the_box_is_refused() {
        let shifted = GridSpec {
            north: grid(100).north + 0.02,
            ..grid(100)
        };
        let error = decode_piece(UTRECHT, &shifted, "u")
            .unwrap_err()
            .to_string();
        assert!(error.contains("elsewhere"), "{error}");
        let near = GridSpec {
            north: grid(100).north + 0.005,
            ..grid(100)
        };
        assert!(decode_piece(UTRECHT, &near, "u").is_ok());
        let coarser = GridSpec {
            pixel_size: 1.01,
            ..grid(100)
        };
        let error = decode_piece(UTRECHT, &coarser, "u")
            .unwrap_err()
            .to_string();
        assert!(error.contains("elsewhere"), "{error}");
    }

    #[test]
    fn a_hole_is_filled_from_the_rows_above_and_below_it() {
        // A plane that rises one decimetre per metre southwards: the mean of the eight
        // neighbours of a single hole is the height of its own row.
        let mut raster = flat(9, 0.0);
        for y in 0..9 {
            for x in 0..9 {
                raster.set(x, y, y as f32 * 0.1);
            }
        }
        raster.set(4, 4, f32::NAN);
        fill_voids(&mut raster, 1);
        assert!(
            (raster.get(4, 4) - 0.4).abs() < 1e-5,
            "{}",
            raster.get(4, 4)
        );
    }

    #[test]
    fn a_height_reaches_all_eight_neighbours_in_one_pass() {
        let mut raster = flat(3, f32::NAN);
        raster.set(1, 1, 5.0);
        fill_voids(&mut raster, 1);
        assert!(raster.data.iter().all(|z| *z == 5.0), "{:?}", raster.data);
        // And from a corner only the three cells next to it get it, the others wait a pass.
        let mut corner = flat(3, f32::NAN);
        corner.set(0, 0, 5.0);
        fill_voids(&mut corner, 1);
        assert_eq!(corner.get(1, 1), 5.0);
        assert!(corner.get(2, 2).is_nan());
    }

    #[test]
    fn a_hole_among_heights_is_filled_from_its_surroundings() {
        // A plane that rises one decimetre per metre eastwards, with a hole of 6 × 6 cells.
        let mut raster = flat(20, 0.0);
        for y in 0..20 {
            for x in 0..20 {
                raster.set(x, y, x as f32 * 0.1);
            }
        }
        for y in 7..13 {
            for x in 7..13 {
                raster.set(x, y, f32::NAN);
            }
        }
        fill_voids(&mut raster, 10);
        for y in 0..20 {
            for x in 0..20 {
                let z = raster.get(x, y);
                assert!(z.is_finite(), "({x}, {y})");
                // A filled cell lies between the heights that border the hole (0.6 to 1.3 m).
                if (7..13).contains(&x) && (7..13).contains(&y) {
                    assert!((0.6 - 1e-6..=1.3 + 1e-6).contains(&z), "({x}, {y}): {z}");
                } else {
                    assert!((z - x as f32 * 0.1).abs() < 1e-6, "({x}, {y}) changed: {z}");
                }
            }
        }
    }

    #[test]
    fn a_void_far_from_every_height_stays_empty() {
        // Heights in the first ten columns of a strip, nothing beyond: the sea or abroad.
        let mut raster = Raster::filled(
            GridSpec {
                width: 100,
                height: 3,
                ..grid(1)
            },
            f32::NAN,
        );
        for y in 0..3 {
            for x in 0..10 {
                raster.set(x, y, 1.0);
            }
        }
        fill_voids(&mut raster, 20);
        assert!(raster.get(29, 1).is_finite(), "within the reach");
        assert!(raster.get(30, 1).is_nan(), "beyond the reach");
        assert!(raster.get(99, 1).is_nan());
    }

    /// The pass-by-pass version over the whole raster, which `fill_voids` replaced: the reference
    /// that the frontier version has to match cell for cell.
    fn fill_voids_by_full_passes(raster: &mut Raster<f32>, reach: u32) {
        let (width, height) = (raster.grid.width as i64, raster.grid.height as i64);
        for _ in 0..reach {
            let before = raster.data.clone();
            for y in 0..height {
                for x in 0..width {
                    if before[(y * width + x) as usize].is_finite() {
                        continue;
                    }
                    let (mut sum, mut count) = (0.0_f32, 0_u32);
                    for (dx, dy) in NEIGHBOURS {
                        let (nx, ny) = (x + dx, y + dy);
                        if (0..width).contains(&nx) && (0..height).contains(&ny) {
                            let z = before[(ny * width + nx) as usize];
                            if z.is_finite() {
                                sum += z;
                                count += 1;
                            }
                        }
                    }
                    if count > 0 {
                        raster.data[(y * width + x) as usize] = sum / count as f32;
                    }
                }
            }
        }
    }

    #[test]
    fn the_frontier_fill_matches_the_full_passes_cell_for_cell() {
        // A scattered pattern of heights and holes of every size, from a fixed generator.
        let mut state = 12345_u32;
        let mut next = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 16
        };
        for reach in [1, 3, 7, 20] {
            let mut raster = flat(40, f32::NAN);
            for y in 0..40 {
                for x in 0..40 {
                    if next() % 9 == 0 {
                        raster.set(x, y, (next() % 1000) as f32 / 10.0);
                    }
                }
            }
            let mut reference = raster.clone();
            fill_voids_by_full_passes(&mut reference, reach);
            fill_voids(&mut raster, reach);
            for (i, (a, b)) in raster.data.iter().zip(&reference.data).enumerate() {
                assert!(
                    (a.is_nan() && b.is_nan()) || a == b,
                    "reach {reach}, cell {i}: {a} instead of {b}"
                );
            }
        }
    }

    #[test]
    fn a_raster_without_a_height_is_left_alone_and_a_full_one_is_not_changed() {
        let mut empty = flat(10, f32::NAN);
        fill_voids(&mut empty, 10);
        assert!(empty.data.iter().all(|z| z.is_nan()));
        let mut full = flat(10, 3.0);
        fill_voids(&mut full, 10);
        assert!(full.data.iter().all(|z| *z == 3.0));
    }

    #[test]
    fn a_model_read_for_the_area_has_no_hole_under_the_buildings() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&coverage_url(Model::Dtm, &grid(100)), UTRECHT.to_vec());
        let raster = read_model(&fetcher, Model::Dtm, &area()).unwrap();
        assert!(raster.data.iter().all(|z| z.is_finite()));
        assert!(raster.data.iter().all(|z| (-5.0..30.0).contains(z)));
    }

    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::env::AdapterEnv;
    use freemapper_adapter_api::error::AdapterError;
    use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
    use freemapper_adapter_api::fetch::FetchMode;
    use freemapper_adapter_api::project::{RasterProject, RasterRecords};
    use freemapper_adapter_api::rasters::RasterBackend;
    use freemapper_adapter_api::records::{
        NdsmRecord, Part, Store, TileRecord, WcsRecord, WmsRecord,
    };
    use freemapper_adapter_api::registry::Registry;
    use std::path::{Path, PathBuf};

    /// What the service answers for `piece`: `z` metres everywhere.
    fn answer(piece: &GridSpec, z: f32) -> Vec<u8> {
        encode_float_geotiff(&Raster::filled(*piece, z)).unwrap()
    }

    fn served(side: u32, terrain: f32, surface: f32) -> MapFetcher {
        let fetcher = MapFetcher::default();
        for piece in pieces(&grid(side)) {
            fetcher.insert(&coverage_url(Model::Dtm, &piece), answer(&piece, terrain));
            fetcher.insert(&coverage_url(Model::Dsm, &piece), answer(&piece, surface));
        }
        fetcher
    }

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
            Crs::Utm31
        }
    }

    #[test]
    fn a_model_is_stored_on_the_one_metre_grid_of_the_area() {
        let fetcher = served(40, 1.5, 9.0);
        let scratch = tempfile::tempdir().unwrap();
        let out = scratch.path().join("data/dgm1.tif");
        fetch_model(
            &fetcher,
            FetchMode::Online,
            Model::Dtm,
            &grid(40).bounds(),
            scratch.path(),
            &out,
        )
        .unwrap();
        let stored = freemapper_sources::float_tiff::stored_grid(&out).unwrap();
        assert_eq!(
            (stored.width, stored.height, stored.pixel_size),
            (40, 40, 1.0)
        );
        assert_eq!((stored.west, stored.north), (640_600.0, 5_772_800.0));
    }

    #[test]
    fn offline_needs_the_model_stored_for_the_area() {
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let result = fetch_model(
            &fetcher,
            FetchMode::Offline,
            Model::Dtm,
            &grid(40).bounds(),
            scratch.path(),
            &scratch.path().join("dgm1.tif"),
        );
        assert!(
            matches!(result, Err(FetchError::NotStored { .. })),
            "{result:?}"
        );
        assert!(fetcher.log.borrow().is_empty());
    }

    #[test]
    fn the_models_are_named_for_the_log_and_the_record() {
        assert_eq!(Model::Dtm.label(), "terrain model (AHN DTM)");
        assert_eq!(Model::Dsm.label(), "surface model (AHN DSM)");
        assert_eq!(Model::Dtm.source(), "AHN DTM");
        assert_eq!(Model::Dsm.source(), "AHN DSM");
    }

    #[test]
    fn the_estimate_lists_the_three_downloads_with_their_sizes() {
        let rasters = PdokRasters::new();
        let cache = CacheDir::new(std::env::temp_dir().join("freemapper-nl-estimate"));
        let one_km = grid(1000).bounds();
        let items = rasters.estimate(
            &EstimateArea {
                bbox_25833: one_km,
                map_bbox: one_km,
                today: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 3, "{items:?}");
        assert!(items.iter().all(|i| i.what.contains("PDOK")));
        assert!(items.iter().all(|i| i.store == Store::Project));
        let ortho = items.iter().find(|i| i.part == Part::Orthophoto).unwrap();
        assert!((ortho.megabytes - ORTHOPHOTO_MB_PER_KM2).abs() < 1e-9);
    }

    #[test]
    fn a_fetch_stores_the_orthophoto_and_both_models() {
        let side = 40;
        let fetcher = served(side, 1.5, 9.0);
        let image = image::RgbImage::from_pixel(200, 200, image::Rgb([10, 120, 30]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode(image.as_raw(), 200, 200, image::ExtendedColorType::Rgb8)
            .unwrap();
        fetcher.insert_prefix("https://service.pdok.nl/hwh/luchtfotorgb/wms/v1_0?", jpeg);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let regions = Registry::new();
        let mut progress = |_| {};
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let dir = scratch.path().join("project");
        std::fs::create_dir_all(&dir).unwrap();
        let mut project = TestProject {
            dir: dir.clone(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
            side,
        };
        PdokRasters::new()
            .fetch(&mut env, &mut project, &grid(side).bounds())
            .unwrap();
        for file in ["dgm1.tif", "dgm1.tfw", "dom1.tif", "orthophoto-wms.jpg"] {
            assert!(dir.join("data").join(file).exists(), "{file}");
        }
        assert!(project.terrain.is_some() && project.surface.is_some());
        assert!(project.orthophoto.is_some());
    }
}
