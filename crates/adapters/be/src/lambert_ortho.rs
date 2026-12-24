// SPDX-License-Identifier: AGPL-3.0-or-later

//! An orthophoto from a service that answers in Lambert 72 only (UrbIS of Brussels, the SPW of
//! Wallonia): each piece of the UTM grid of the map is cut from a box in Lambert 72 on whole
//! metres and warped back pixel by pixel from the centre of the UTM pixel, bilinear in every
//! colour. A pixel the service holds nothing of (a transparent one) stays white.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line, write_inside};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::raster::GridSpec;
use freemapper_sources::wcs::exception_text;
use freemapper_sources::wms::ORTHOPHOTO_PIXEL_M;

use crate::flanders::{pieces, source_box};
use crate::lambert72::Lambert72;

/// JPEG quality of the stitched orthophoto, as for the other countries.
const JPEG_QUALITY: u8 = 90;

/// An answer of a service that holds nothing in the box asked for (a 404: the box lies wholly
/// outside its region, as a piece of a map across a border can) is `None`; any other error stays.
pub(crate) fn held<T>(answer: Result<T, FetchError>) -> Result<Option<T>, FetchError> {
    match answer {
        Ok(value) => Ok(Some(value)),
        Err(FetchError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn refused(url: &str, message: String) -> FetchError {
    FetchError::Http {
        url: url.to_string(),
        message,
    }
}

/// An answer that is an exception report or a page, not the image asked for.
pub(crate) fn not_an_image(bytes: &[u8], url: &str, what: &str) -> FetchError {
    let start = one_line(
        &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
        200,
    );
    refused(
        url,
        format!(
            "no {what} in the answer ({}): {start}",
            exception_text(bytes)
        ),
    )
}

/// One answer of the orthophoto request as an image of `width` × `height` pixels.
pub fn decode_orthophoto(
    bytes: &[u8],
    url: &str,
    (width, height): (u32, u32),
) -> Result<image::RgbaImage, FetchError> {
    if matches!(bytes.first(), Some(b'<' | b'{')) {
        return Err(not_an_image(bytes, url, "orthophoto"));
    }
    let image = image::load_from_memory(bytes)
        .map_err(|e| refused(url, format!("the orthophoto is no image ({e})")))?
        .into_rgba8();
    if (image.width(), image.height()) != (width, height) {
        return Err(refused(
            url,
            format!(
                "{} × {} pixels instead of {width} × {height}",
                image.width(),
                image.height()
            ),
        ));
    }
    Ok(image)
}

/// The colour of `src` (pixels of [`ORTHOPHOTO_PIXEL_M`] from the north-west corner `west`,
/// `north` in Lambert 72) at the position `e`, `n`, read bilinearly; `None` outside the image.
fn colour_at(src: &image::RgbaImage, (west, north): (f64, f64), e: f64, n: f64) -> Option<[u8; 3]> {
    let fx = (e - west) / ORTHOPHOTO_PIXEL_M - 0.5;
    let fy = (north - n) / ORTHOPHOTO_PIXEL_M - 0.5;
    let (w, h) = (f64::from(src.width()), f64::from(src.height()));
    if fx < -0.5 || fy < -0.5 || fx > w - 0.5 || fy > h - 0.5 {
        return None;
    }
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let at = |x: f64, y: f64| {
        let x = x.clamp(0.0, w - 1.0) as u32;
        let y = y.clamp(0.0, h - 1.0) as u32;
        src.get_pixel(x, y).0
    };
    let corners = [
        (at(x0, y0), (1.0 - tx) * (1.0 - ty)),
        (at(x0 + 1.0, y0), tx * (1.0 - ty)),
        (at(x0, y0 + 1.0), (1.0 - tx) * ty),
        (at(x0 + 1.0, y0 + 1.0), tx * ty),
    ];
    // The service marks what it holds nothing of with a transparent pixel.
    if corners.iter().all(|(p, _)| p[3] == 0) {
        return None;
    }
    let mut out = [0_u8; 3];
    for (c, slot) in out.iter_mut().enumerate() {
        let v: f64 = corners.iter().map(|(p, k)| f64::from(p[c]) * k).sum();
        *slot = v.round().clamp(0.0, 255.0) as u8;
    }
    Some(out)
}

/// `src` (the box `source`, Lambert 72) on the grid `piece` of the CRS `crs`, pasted into
/// `mosaic` whose north-west corner is `grid`'s.
pub fn warp_orthophoto(
    src: &image::RgbaImage,
    source: &BoundingBox,
    piece: &GridSpec,
    crs: Crs,
    (grid, mosaic): (&GridSpec, &mut image::RgbImage),
) {
    let origin = (source.min_e, source.max_n);
    let x0 = ((piece.west - grid.west) / grid.pixel_size).round() as u32;
    let y0 = ((grid.north - piece.north) / grid.pixel_size).round() as u32;
    for y in 0..piece.height {
        for x in 0..piece.width {
            let easting = piece.west + (f64::from(x) + 0.5) * piece.pixel_size;
            let northing = piece.north - (f64::from(y) + 0.5) * piece.pixel_size;
            let Some(at) = crs.inverse(ProjectedPoint { easting, northing }) else {
                continue;
            };
            let p = Lambert72::forward(at);
            if let Some(rgb) = colour_at(src, origin, p.easting, p.northing) {
                mosaic.put_pixel(x0 + x, y0 + y, image::Rgb(rgb));
            }
        }
    }
}

/// How a service is asked for the box `source` (Lambert 72, whole metres): the URL and the size in
/// pixels of the image it answers with.
pub type Request<'a> = dyn Fn(&BoundingBox) -> (String, (u32, u32)) + 'a;

/// The orthophoto of `bbox` (the CRS `crs` of the map) as the JPEG `out` with its world file
/// (`.jgw`), on the template grid of `bbox`, from a service that answers in Lambert 72.
/// `request(source)` gives the URL for the box `source` (whole metres) and the size in pixels of
/// the image the URL answers with; `service` names the service in an error.
pub fn fetch_lambert_orthophoto(
    fetcher: &dyn Fetcher,
    (bbox, crs): (&BoundingBox, Crs),
    (root, out): (&Path, &Path),
    service: &str,
    request: &Request<'_>,
) -> Result<(), FetchError> {
    let grid = GridSpec::covering(bbox, ORTHOPHOTO_PIXEL_M);
    let mut mosaic = image::RgbImage::from_pixel(grid.width, grid.height, image::Rgb([255; 3]));
    let (mut answered, mut unanswered) = (0_u32, None);
    for piece in pieces(&grid) {
        let Some(source) = source_box(&piece, crs) else {
            continue;
        };
        let (url, size) = request(&source);
        let answer = get_with_retries(fetcher, &url, |bytes| decode_orthophoto(bytes, &url, size));
        // A piece wholly outside the region of the service stays white; but a service that holds
        // none of the pieces has moved.
        match held(answer) {
            Ok(Some(image)) => {
                warp_orthophoto(&image, &source, &piece, crs, (&grid, &mut mosaic));
                answered += 1;
            }
            Ok(None) => unanswered = Some(url),
            Err(e) => return Err(e),
        }
    }
    if let (0, Some(url)) = (answered, unanswered) {
        return Err(FetchError::NotFound(url));
    }
    write_mosaic(&mosaic, &grid, (root, out), service)?;
    Ok(())
}

/// The mosaic `mosaic` on `grid` as the JPEG `out` with its world file (`.jgw`).
pub(crate) fn write_mosaic(
    mosaic: &image::RgbImage,
    grid: &GridSpec,
    (root, out): (&Path, &Path),
    service: &str,
) -> Result<(), FetchError> {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            mosaic.as_raw(),
            mosaic.width(),
            mosaic.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| refused(service, e.to_string()))?;
    write_inside(root, out, &jpeg)?;
    write_inside(
        root,
        &out.with_extension("jgw"),
        grid.world_file().as_bytes(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;

    fn png(width: u32, height: u32, pixel: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba(pixel));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn an_image_of_the_wrong_size_is_refused() {
        let bytes = png(4, 4, [10, 20, 30, 255]);
        assert!(decode_orthophoto(&bytes, "https://x", (4, 4)).is_ok());
        let error = decode_orthophoto(&bytes, "https://x", (5, 4))
            .unwrap_err()
            .to_string();
        assert!(error.contains("4 × 4 pixels instead of 5 × 4"), "{error}");
    }

    #[test]
    fn an_error_page_of_either_kind_is_an_error_that_says_what_it_wrote() {
        for page in [
            &br#"<ows:ExceptionReport><ows:ExceptionText>Illegal output type!</ows:ExceptionText></ows:ExceptionReport>"#[..],
            &br#"{"error":{"code":400,"message":"Unable to complete operation."}}"#[..],
        ] {
            let error = decode_orthophoto(page, "https://x", (1, 1))
                .unwrap_err()
                .to_string();
            assert!(error.contains("no orthophoto"), "{error}");
        }
    }

    #[test]
    fn a_colour_is_read_between_pixels_and_a_transparent_corner_is_no_colour() {
        let mut image = image::RgbaImage::from_pixel(2, 1, image::Rgba([0, 0, 0, 255]));
        image.put_pixel(1, 0, image::Rgba([200, 100, 50, 255]));
        let origin = (0.0, 0.2);
        // The centre of the left pixel, of the right one, and half way between them.
        assert_eq!(colour_at(&image, origin, 0.1, 0.1), Some([0, 0, 0]));
        assert_eq!(colour_at(&image, origin, 0.3, 0.1), Some([200, 100, 50]));
        assert_eq!(colour_at(&image, origin, 0.2, 0.1), Some([100, 50, 25]));
        // Outside the image.
        assert_eq!(colour_at(&image, origin, 0.5, 0.1), None);
        let nothing = image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 0]));
        assert_eq!(colour_at(&nothing, origin, 0.2, 0.1), None);
    }

    /// Every pixel has a colour of its own: red is the column, green the row.
    fn ramp(width: u32, height: u32) -> image::RgbaImage {
        image::RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x * 20) as u8, (y * 20) as u8, 7, 255])
        })
    }

    #[test]
    fn a_colour_is_read_where_the_position_lies_in_the_image() {
        let image = ramp(6, 4);
        let origin = (100.0, 50.0);
        let pixel = ORTHOPHOTO_PIXEL_M;
        // The centre of every pixel gives its own colour.
        for y in 0..4 {
            for x in 0..6 {
                let e = origin.0 + (f64::from(x) + 0.5) * pixel;
                let n = origin.1 - (f64::from(y) + 0.5) * pixel;
                assert_eq!(
                    colour_at(&image, origin, e, n),
                    Some([(x * 20) as u8, (y * 20) as u8, 7]),
                    "{x} {y}"
                );
            }
        }
        // A quarter of a pixel beyond a centre leans a quarter to the next pixel.
        let e = origin.0 + 2.75 * pixel;
        let n = origin.1 - 1.5 * pixel;
        assert_eq!(colour_at(&image, origin, e, n), Some([45, 20, 7]));
        let n = origin.1 - 1.75 * pixel;
        assert_eq!(
            colour_at(&image, origin, origin.0 + 2.5 * pixel, n),
            Some([40, 25, 7])
        );
        // The edge of the image is in, a little beyond it is out, on all four sides.
        let (w, h) = (6.0 * pixel, 4.0 * pixel);
        let mid_e = origin.0 + w / 2.0;
        let mid_n = origin.1 - h / 2.0;
        let beyond = pixel / 100.0;
        assert!(colour_at(&image, origin, origin.0, mid_n).is_some());
        assert!(colour_at(&image, origin, origin.0 + w - beyond, mid_n).is_some());
        assert!(colour_at(&image, origin, mid_e, origin.1).is_some());
        assert!(colour_at(&image, origin, mid_e, origin.1 - h + beyond).is_some());
        assert!(colour_at(&image, origin, origin.0 - beyond, mid_n).is_none());
        assert!(colour_at(&image, origin, origin.0 + w + beyond, mid_n).is_none());
        assert!(colour_at(&image, origin, mid_e, origin.1 + beyond).is_none());
        assert!(colour_at(&image, origin, mid_e, origin.1 - h - beyond).is_none());
        // A single transparent corner is no reason to give no colour.
        let mut holed = ramp(2, 2);
        holed.put_pixel(0, 0, image::Rgba([0, 0, 0, 0]));
        assert!(colour_at(&holed, (0.0, 2.0 * pixel), pixel, pixel).is_some());
    }

    fn leuven_piece(width: u32, height: u32, shift: (u32, u32)) -> (GridSpec, GridSpec) {
        let c = crate::rasters::utm31(50.879, 4.700);
        let grid = GridSpec {
            west: (c.0 / 10.0).floor() * 10.0,
            north: (c.1 / 10.0).ceil() * 10.0,
            pixel_size: ORTHOPHOTO_PIXEL_M,
            width: 60,
            height: 50,
        };
        let piece = GridSpec {
            west: grid.west + f64::from(shift.0) * grid.pixel_size,
            north: grid.north - f64::from(shift.1) * grid.pixel_size,
            pixel_size: grid.pixel_size,
            width,
            height,
        };
        (grid, piece)
    }

    #[test]
    fn a_piece_is_warped_into_the_mosaic_where_it_belongs() {
        let (grid, piece) = leuven_piece(20, 16, (7, 5));
        let source = source_box(&piece, Crs::Utm31).unwrap();
        let (w, h) = (
            ((source.max_e - source.min_e) / ORTHOPHOTO_PIXEL_M) as u32,
            ((source.max_n - source.min_n) / ORTHOPHOTO_PIXEL_M) as u32,
        );
        let image = ramp(w, h);
        let mut mosaic = image::RgbImage::from_pixel(grid.width, grid.height, image::Rgb([255; 3]));
        warp_orthophoto(&image, &source, &piece, Crs::Utm31, (&grid, &mut mosaic));
        let origin = (source.min_e, source.max_n);
        for y in 0..grid.height {
            for x in 0..grid.width {
                let inside = (7..27).contains(&x) && (5..21).contains(&y);
                let got = mosaic.get_pixel(x, y).0;
                if !inside {
                    assert_eq!(got, [255; 3], "{x} {y} lies outside the piece");
                    continue;
                }
                let e = piece.west + (f64::from(x - 7) + 0.5) * piece.pixel_size;
                let n = piece.north - (f64::from(y - 5) + 0.5) * piece.pixel_size;
                let at = Crs::Utm31
                    .inverse(ProjectedPoint {
                        easting: e,
                        northing: n,
                    })
                    .unwrap();
                let p = Lambert72::forward(at);
                let want = colour_at(&image, origin, p.easting, p.northing).unwrap();
                assert_eq!(got, want, "{x} {y}");
            }
        }
        // The ramp makes the test sharp: the colours differ along both axes.
        assert_ne!(mosaic.get_pixel(7, 5), mosaic.get_pixel(26, 5));
        assert_ne!(mosaic.get_pixel(7, 5), mosaic.get_pixel(7, 20));
    }

    #[test]
    fn a_fetch_stitches_the_pieces_into_a_jpeg_with_its_world_file() {
        let (grid, _) = leuven_piece(60, 50, (0, 0));
        let area = grid.bounds();
        let fetcher = MapFetcher::default();
        let request = |source: &BoundingBox| {
            let size = (
                ((source.max_e - source.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32,
                ((source.max_n - source.min_n) / ORTHOPHOTO_PIXEL_M).round() as u32,
            );
            (
                format!(
                    "https://example.org/ortho?{},{},{},{}",
                    source.min_e, source.min_n, source.max_e, source.max_n
                ),
                size,
            )
        };
        for piece in pieces(&GridSpec::covering(&area, ORTHOPHOTO_PIXEL_M)) {
            let source = source_box(&piece, Crs::Utm31).unwrap();
            let (url, (w, h)) = request(&source);
            fetcher.insert(&url, png(w, h, [200, 100, 50, 255]));
        }
        let scratch = tempfile::tempdir().unwrap();
        let out = scratch.path().join("data/orthophoto.jpg");
        fetch_lambert_orthophoto(
            &fetcher,
            (&area, Crs::Utm31),
            (scratch.path(), &out),
            "https://example.org",
            &request,
        )
        .unwrap();
        let jpeg = image::open(&out).unwrap().into_rgb8();
        assert_eq!((jpeg.width(), jpeg.height()), (60, 50));
        let [r, g, b] = jpeg.get_pixel(30, 25).0;
        assert!(
            r.abs_diff(200) < 12 && g.abs_diff(100) < 12 && b.abs_diff(50) < 12,
            "{r} {g} {b}"
        );
        let world = std::fs::read_to_string(out.with_extension("jgw")).unwrap();
        assert!(world.starts_with("0.2"), "{world}");
    }

    #[test]
    fn a_service_that_answers_nothing_useful_stops_the_fetch() {
        let (grid, _) = leuven_piece(60, 50, (0, 0));
        let scratch = tempfile::tempdir().unwrap();
        let out = scratch.path().join("orthophoto.jpg");
        let result = fetch_lambert_orthophoto(
            &MapFetcher::default(),
            (&grid.bounds(), Crs::Utm31),
            (scratch.path(), &out),
            "https://example.org",
            &|_| ("https://example.org/none".to_string(), (1, 1)),
        );
        assert!(result.is_err());
        assert!(!out.exists());
    }

    /// A strip of Leuven wide enough for two pieces, and the request of a service for it.
    fn strip() -> (BoundingBox, impl Fn(&BoundingBox) -> (String, (u32, u32))) {
        let (grid, _) = leuven_piece(60, 50, (0, 0));
        let b = grid.bounds();
        let area = BoundingBox {
            min_e: b.min_e,
            min_n: b.min_n,
            max_e: b.min_e + 600.0,
            max_n: b.min_n + 20.0,
        };
        let request = |source: &BoundingBox| {
            let size = (
                ((source.max_e - source.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32,
                ((source.max_n - source.min_n) / ORTHOPHOTO_PIXEL_M).round() as u32,
            );
            (
                format!(
                    "https://example.org/ortho?{},{}",
                    source.min_e, source.min_n
                ),
                size,
            )
        };
        (area, request)
    }

    #[test]
    fn a_piece_beyond_the_region_of_the_service_stays_white() {
        let (area, request) = strip();
        let all = pieces(&GridSpec::covering(&area, ORTHOPHOTO_PIXEL_M));
        assert!(all.len() >= 2, "{}", all.len());
        let fetcher = MapFetcher::default();
        let first = source_box(&all[0], Crs::Utm31).unwrap();
        let (url, (w, h)) = request(&first);
        fetcher.insert(&url, png(w, h, [200, 100, 50, 255]));
        let scratch = tempfile::tempdir().unwrap();
        let out = scratch.path().join("orthophoto.jpg");
        fetch_lambert_orthophoto(
            &fetcher,
            (&area, Crs::Utm31),
            (scratch.path(), &out),
            "https://example.org",
            &request,
        )
        .unwrap();
        let jpeg = image::open(&out).unwrap().into_rgb8();
        let [r, ..] = jpeg.get_pixel(10, 50).0;
        assert!(r.abs_diff(200) < 12, "{r}");
        let end = jpeg.width() - 5;
        assert_eq!(jpeg.get_pixel(end, 50).0, [255, 255, 255]);
    }

    #[test]
    fn a_service_that_holds_none_of_the_pieces_is_not_found() {
        let (area, request) = strip();
        let scratch = tempfile::tempdir().unwrap();
        let out = scratch.path().join("orthophoto.jpg");
        let error = fetch_lambert_orthophoto(
            &MapFetcher::default(),
            (&area, Crs::Utm31),
            (scratch.path(), &out),
            "https://example.org",
            &request,
        )
        .unwrap_err();
        assert!(matches!(error, FetchError::NotFound(_)), "{error}");
        assert!(!out.exists());
    }
}
