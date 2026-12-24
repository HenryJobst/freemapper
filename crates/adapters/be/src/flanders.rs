// SPDX-License-Identifier: AGPL-3.0-or-later

//! The height models of Flanders (DHMV II, Digitaal Vlaanderen): the terrain `DHMVII_DTM_1m` and
//! the surface `DHMVII_DSM_1m` of one WCS. The service answers in Lambert 72 only (it refuses
//! `OUTPUTCRS` UTM) and as a `multipart/related` answer with the TIFF as its second part, so each
//! piece of the UTM grid of the map is cut from a box in Lambert 72 and warped back, pixel by pixel
//! from the centre of the UTM pixel.

use crate::lambert_ortho::held;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::decode_float_tiff;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::warp::{Resample, sample};
use freemapper_sources::wcs::{exception_text, multipart_tiff};

use crate::lambert72::Lambert72;

/// The WCS of the height models at Digitaal Vlaanderen.
pub const DHMV_WCS: &str = "https://geo.api.vlaanderen.be/DHMV/wcs";

/// The most pixels of one piece per side: a kilometre at 1 m.
pub const PIECE_PX: u32 = 1000;

/// What a piece may reach beyond its edge in Lambert 72, in metres: the rows of the two systems
/// do not run alike, and the bilinear read needs the pixel next to the edge.
const MARGIN_M: f64 = 3.0;

/// A height model of Flanders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// The terrain, `DHMVII_DTM_1m`.
    Dtm,
    /// The surface with buildings and trees, `DHMVII_DSM_1m`.
    Dsm,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Dtm => "terrain model (DHMV II DTM)",
            Self::Dsm => "surface model (DHMV II DSM)",
        }
    }

    /// The model as the record names its source.
    pub fn source(self) -> &'static str {
        match self {
            Self::Dtm => "DHMV II DTM",
            Self::Dsm => "DHMV II DSM",
        }
    }

    fn coverage(self) -> &'static str {
        match self {
            Self::Dtm => "DHMVII_DTM_1m",
            Self::Dsm => "DHMVII_DSM_1m",
        }
    }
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

/// The box in Lambert 72 that holds `piece` (a grid in `crs`) and a margin of 3 m around it, rounded
/// outward to whole metres. `None` when a point of its edge has no position (far off the zone).
pub fn source_box(piece: &GridSpec, crs: Crs) -> Option<BoundingBox> {
    let b = piece.bounds();
    // The edge is sampled in steps of 100 m; the projection bends by far less than a metre
    // between two samples.
    let steps = |min: f64, max: f64| {
        let n = ((max - min) / 100.0).ceil().max(1.0) as u32;
        (0..=n).map(move |i| min + (max - min) * f64::from(i) / f64::from(n))
    };
    let mut hull: Option<BoundingBox> = None;
    let mut take = |easting: f64, northing: f64| -> Option<()> {
        let at = crs.inverse(ProjectedPoint { easting, northing })?;
        let p = Lambert72::forward(at);
        let b = hull.get_or_insert(BoundingBox {
            min_e: p.easting,
            min_n: p.northing,
            max_e: p.easting,
            max_n: p.northing,
        });
        b.min_e = b.min_e.min(p.easting);
        b.max_e = b.max_e.max(p.easting);
        b.min_n = b.min_n.min(p.northing);
        b.max_n = b.max_n.max(p.northing);
        Some(())
    };
    for e in steps(b.min_e, b.max_e) {
        take(e, b.min_n)?;
        take(e, b.max_n)?;
    }
    for n in steps(b.min_n, b.max_n) {
        take(b.min_e, n)?;
        take(b.max_e, n)?;
    }
    let hull = hull?.buffered(MARGIN_M);
    Some(BoundingBox {
        min_e: hull.min_e.floor(),
        min_n: hull.min_n.floor(),
        max_e: hull.max_e.ceil(),
        max_n: hull.max_n.ceil(),
    })
}

/// The request for the box `b` (Lambert 72): the model as a Float32 GeoTIFF.
pub fn coverage_url(model: Model, b: &BoundingBox) -> String {
    format!(
        "{DHMV_WCS}?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage&COVERAGEID={}&FORMAT=image/tiff\
         &SUBSET=x({},{})&SUBSET=y({},{})",
        model.coverage(),
        b.min_e,
        b.max_e,
        b.min_n,
        b.max_n
    )
}

/// One answer of the service as a raster in Lambert 72, or why it is none (an exception report, a
/// page of the gateway, an image that is no TIFF).
pub fn decode_answer(bytes: &[u8], url: &str) -> Result<Raster<f32>, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let tiff = multipart_tiff(bytes).map_err(|_| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
            200,
        );
        refused(format!(
            "no height model in the answer ({}): {start}",
            exception_text(bytes)
        ))
    })?;
    decode_float_tiff(tiff).map_err(|e| refused(format!("the height model is unreadable: {e}")))
}

/// The raster `src` (in Lambert 72) on the grid `piece` of the CRS `crs`: every pixel of the piece
/// is read at its centre; `NaN` where `src` holds nothing.
pub fn warp_piece(src: &Raster<f32>, piece: &GridSpec, crs: Crs) -> Raster<f32> {
    let mut out = Raster::filled(*piece, f32::NAN);
    for y in 0..piece.height {
        for x in 0..piece.width {
            let easting = piece.west + (f64::from(x) + 0.5) * piece.pixel_size;
            let northing = piece.north - (f64::from(y) + 0.5) * piece.pixel_size;
            let Some(at) = crs.inverse(ProjectedPoint { easting, northing }) else {
                continue;
            };
            let p = Lambert72::forward(at);
            if let Some(z) = sample(src, p.easting, p.northing, Resample::Bilinear) {
                out.set(x, y, z);
            }
        }
    }
    out
}

/// The model over `bbox` (the CRS `crs` of the map) on the 1 m grid of the area, read from the
/// service in pieces. Cells the model does not hold (abroad, Wallonia, Brussels) are `NaN`; an
/// area without any height is an error.
pub fn read_model(
    fetcher: &dyn Fetcher,
    model: Model,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut all = Raster::filled(grid, f32::NAN);
    for piece in pieces(&grid) {
        let Some(source) = source_box(&piece, crs) else {
            continue;
        };
        let url = coverage_url(model, &source);
        // The service holds Flanders and Brussels; a piece beyond answers 404.
        let Some(part) = held(get_with_retries(fetcher, &url, |bytes| {
            decode_answer(bytes, &url)
        }))?
        else {
            continue;
        };
        all.paste(&warp_piece(&part, &piece, crs))
            .map_err(|e| FetchError::Http {
                url: url.clone(),
                message: e.to_string(),
            })?;
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: DHMV_WCS.to_string(),
            message: format!(
                "the {} holds no height inside the map area; it covers Flanders only",
                model.label()
            ),
        });
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::float_tiff::encode_float_geotiff;

    /// The real answer of the service for 30 m of Leuven (Lambert 72 x 173000..173030, y
    /// 174000..174030).
    const LEUVEN: &[u8] = include_bytes!("../tests/fixtures/dhmv-dtm-leuven-30m.multipart");

    /// 60 m south-west of the centre of Leuven, whole metres of UTM 31.
    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 619_300.0,
            min_n: 5_637_600.0,
            max_e: 619_360.0,
            max_n: 5_637_660.0,
        }
    }

    /// A multipart answer as the service writes it, with `raster` as its TIFF.
    fn multipart(raster: &Raster<f32>) -> Vec<u8> {
        let mut bytes = b"--wcs\nContent-Type: text/xml\nContent-ID: GML-Part\n\n<x/>\n--wcs\n\
            Content-Type: image/tiff\nContent-ID: cid:1.tif\n\n"
            .to_vec();
        bytes.extend(encode_float_geotiff(raster).unwrap());
        bytes.extend(b"\n--wcs--\n");
        bytes
    }

    #[test]
    fn the_real_answer_of_the_service_is_a_height_model_in_lambert_72() {
        let raster = decode_answer(LEUVEN, "https://example/wcs").unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (30, 30));
        assert_eq!(
            (raster.grid.west, raster.grid.north),
            (173_000.0, 174_030.0)
        );
        assert!(raster.data.iter().all(|z| z.is_finite() && *z > 0.0));
    }

    #[test]
    fn an_exception_report_or_a_page_of_the_gateway_is_an_error_that_says_so() {
        let page = b"<html><head><title>403 Forbidden</title></head></html>";
        let e = decode_answer(page, "https://example/wcs").unwrap_err();
        assert!(e.to_string().contains("403 Forbidden"), "{e}");
    }

    #[test]
    fn a_box_in_lambert_72_holds_the_piece_with_a_margin() {
        let piece = GridSpec::covering(&area(), 1.0);
        let b = source_box(&piece, Crs::Utm31).unwrap();
        // 60 m of the map are 60 m in Lambert 72 within a few centimetres; the box is the piece
        // turned a little, plus the margin on each side.
        assert!((60.0 + 2.0 * MARGIN_M..80.0).contains(&b.width()), "{b:?}");
        assert!((60.0 + 2.0 * MARGIN_M..80.0).contains(&b.height()), "{b:?}");
        let centre = Crs::Utm31
            .inverse(ProjectedPoint {
                easting: 619_330.0,
                northing: 5_637_630.0,
            })
            .map(Lambert72::forward)
            .unwrap();
        assert!(
            b.min_e < centre.easting - 30.0 && centre.easting + 30.0 < b.max_e,
            "{b:?}"
        );
        assert!(
            b.min_n < centre.northing - 30.0 && centre.northing + 30.0 < b.max_n,
            "{b:?}"
        );
    }

    #[test]
    fn the_request_names_the_coverage_and_the_box_in_lambert_72() {
        let b = BoundingBox {
            min_e: 173_000.0,
            min_n: 174_000.0,
            max_e: 173_030.0,
            max_n: 174_030.0,
        };
        assert_eq!(
            coverage_url(Model::Dsm, &b),
            "https://geo.api.vlaanderen.be/DHMV/wcs?SERVICE=WCS&VERSION=2.0.1&REQUEST=GetCoverage\
             &COVERAGEID=DHMVII_DSM_1m&FORMAT=image/tiff&SUBSET=x(173000,173030)\
             &SUBSET=y(174000,174030)"
        );
    }

    #[test]
    fn a_model_in_lambert_72_lands_on_the_utm_grid_where_the_server_puts_it() {
        // The height is the Lambert 72 easting minus 173000, so each UTM pixel must read the
        // easting of its own centre, whichever way the grids are turned against each other.
        let grid = GridSpec::covering(&area(), 1.0);
        let source = source_box(&grid, Crs::Utm31).unwrap();
        let src_grid = GridSpec::covering(&source, 1.0);
        let mut src = Raster::filled(src_grid, 0.0_f32);
        for y in 0..src_grid.height {
            for x in 0..src_grid.width {
                src.set(
                    x,
                    y,
                    (src_grid.west + f64::from(x) + 0.5 - 173_000.0) as f32,
                );
            }
        }
        let fetcher = MapFetcher::default();
        fetcher.insert(&coverage_url(Model::Dtm, &source), multipart(&src));
        let model = read_model(&fetcher, Model::Dtm, &area(), Crs::Utm31).unwrap();
        for (x, y) in [(0, 0), (59, 0), (0, 59), (30, 30), (59, 59)] {
            let at = Crs::Utm31
                .inverse(ProjectedPoint {
                    easting: grid.west + f64::from(x) + 0.5,
                    northing: grid.north - f64::from(y) - 0.5,
                })
                .unwrap();
            let want = Lambert72::forward(at).easting - 173_000.0;
            let got = f64::from(model.get(x, y));
            assert!(
                (got - want).abs() < 0.01,
                "({x}, {y}): {got} instead of {want}"
            );
        }
    }

    #[test]
    fn an_area_the_service_holds_no_height_for_is_an_error_that_names_the_model() {
        let grid = GridSpec::covering(&area(), 1.0);
        let source = source_box(&grid, Crs::Utm31).unwrap();
        // A model of far away: every pixel of the area lies outside it.
        let far = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 100.0,
                pixel_size: 1.0,
                width: 100,
                height: 100,
            },
            1.0_f32,
        );
        let fetcher = MapFetcher::default();
        fetcher.insert(&coverage_url(Model::Dsm, &source), multipart(&far));
        let e = read_model(&fetcher, Model::Dsm, &area(), Crs::Utm31).unwrap_err();
        assert!(e.to_string().contains("surface model (DHMV II DSM)"), "{e}");
    }

    #[test]
    fn a_big_area_is_cut_into_pieces_that_tile_it() {
        let grid = GridSpec {
            west: 600_000.0,
            north: 5_650_000.0,
            pixel_size: 1.0,
            width: 2_300,
            height: 1_100,
        };
        let all = pieces(&grid);
        assert_eq!(all.len(), 6);
        let pixels: u64 = all
            .iter()
            .map(|p| u64::from(p.width) * u64::from(p.height))
            .sum();
        assert_eq!(pixels, 2_300 * 1_100);
        assert!(
            all.iter()
                .all(|p| p.width <= PIECE_PX && p.height <= PIECE_PX)
        );
    }

    #[test]
    fn the_pieces_of_a_fine_grid_start_where_the_pixels_say() {
        let grid = GridSpec {
            west: 500_000.0,
            north: 5_700_000.0,
            pixel_size: 0.5,
            width: 1_500,
            height: 1_200,
        };
        let found: Vec<(f64, f64)> = pieces(&grid).iter().map(|p| (p.west, p.north)).collect();
        assert_eq!(
            found,
            vec![
                (500_000.0, 5_700_000.0),
                (500_500.0, 5_700_000.0),
                (500_000.0, 5_699_500.0),
                (500_500.0, 5_699_500.0),
            ]
        );
    }

    #[test]
    fn a_large_grid_is_cut_into_pieces_that_tile_it_exactly() {
        let grid = GridSpec {
            west: 500_000.0,
            north: 5_700_000.0,
            pixel_size: 1.0,
            width: 2_500,
            height: 1_200,
        };
        let found: Vec<(f64, f64, u32, u32)> = pieces(&grid)
            .iter()
            .map(|p| (p.west, p.north, p.width, p.height))
            .collect();
        assert_eq!(
            found,
            vec![
                (500_000.0, 5_700_000.0, 1_000, 1_000),
                (501_000.0, 5_700_000.0, 1_000, 1_000),
                (502_000.0, 5_700_000.0, 500, 1_000),
                (500_000.0, 5_699_000.0, 1_000, 200),
                (501_000.0, 5_699_000.0, 1_000, 200),
                (502_000.0, 5_699_000.0, 500, 200),
            ]
        );
        let small = GridSpec {
            width: 40,
            height: 30,
            ..grid
        };
        assert_eq!(pieces(&small).len(), 1);
        let half = GridSpec {
            pixel_size: 0.5,
            width: 1_000,
            height: 1_000,
            ..grid
        };
        let found = pieces(&half);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].west, found[0].north), (500_000.0, 5_700_000.0));
        let fine = GridSpec {
            pixel_size: 0.5,
            width: 2_000,
            height: 1_000,
            ..grid
        };
        let found = pieces(&fine);
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].west, 500_500.0);
    }

    #[test]
    fn the_models_name_their_source_for_the_record() {
        assert_eq!(Model::Dtm.source(), "DHMV II DTM");
        assert_eq!(Model::Dsm.source(), "DHMV II DSM");
    }

    #[test]
    fn a_source_box_holds_the_piece_with_a_margin_on_whole_metres() {
        let c = crate::rasters::utm31(50.879, 4.700);
        let piece = GridSpec {
            west: c.0.floor(),
            north: c.1.ceil(),
            pixel_size: 1.0,
            width: 300,
            height: 200,
        };
        let b = source_box(&piece, Crs::Utm31).unwrap();
        for v in [b.min_e, b.min_n, b.max_e, b.max_n] {
            assert_eq!(v, v.round());
        }
        // The piece is 300 m × 200 m; Lambert 72 is turned a little against UTM 31 there.
        assert!((306.0..330.0).contains(&(b.max_e - b.min_e)), "{b:?}");
        assert!((206.0..230.0).contains(&(b.max_n - b.min_n)), "{b:?}");
        for (e, n) in [
            (piece.west, piece.north),
            (piece.west + 300.0, piece.north),
            (piece.west, piece.north - 200.0),
            (piece.west + 300.0, piece.north - 200.0),
        ] {
            let at = Crs::Utm31
                .inverse(ProjectedPoint {
                    easting: e,
                    northing: n,
                })
                .unwrap();
            let p = Lambert72::forward(at);
            assert!(
                p.easting - b.min_e >= 3.0 && b.max_e - p.easting >= 3.0,
                "{b:?} {p:?}"
            );
            assert!(
                p.northing - b.min_n >= 3.0 && b.max_n - p.northing >= 3.0,
                "{b:?} {p:?}"
            );
        }
    }
}
