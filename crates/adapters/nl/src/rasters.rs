// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of the Netherlands from PDOK: the terrain model (AHN DTM) and the surface model
//! (AHN DSM), both from one WCS (CC0), and the aerial photographs of the WMS of Beeldmateriaal
//! Nederland. The server reprojects to the CRS of the map and resamples to the pixel count it is
//! told, so a request for a box of whole metres with that many pixels gives the 1 m grid of the
//! area; nothing is warped here.

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::decode_float_tiff;
use freemapper_sources::raster::{GridSpec, Raster};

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
    for _ in 0..reach {
        let before = raster.data.clone();
        let mut changed = false;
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
                    changed = true;
                }
            }
        }
        if !changed {
            return;
        }
    }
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

#[cfg(test)]
mod tests {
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

    fn grid(side: u32) -> GridSpec {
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
}
