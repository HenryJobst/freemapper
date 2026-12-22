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
    for piece in pieces(&grid) {
        let Some(source) = source_box(&piece, crs) else {
            continue;
        };
        let (url, size) = request(&source);
        let image = get_with_retries(fetcher, &url, |bytes| decode_orthophoto(bytes, &url, size))?;
        warp_orthophoto(&image, &source, &piece, crs, (&grid, &mut mosaic));
    }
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
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
