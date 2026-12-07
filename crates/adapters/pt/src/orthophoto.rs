// SPDX-License-Identifier: AGPL-3.0-or-later

//! The orthophoto 2025 of the DGT: the WMS `ortos2025`, 25 cm, which answers in PT-TM06
//! (EPSG:3763) and refuses EPSG:25829. The image of the map is made in blocks: each block of the
//! project grid (0.2 m, UTM 29) is asked once in PT-TM06 around it and warped backwards, every
//! pixel projected to the image and read there bilinear. The mapping between the grids is smooth,
//! so it is computed at every 16th pixel and interpolated in between.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line, write_inside};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::raster::GridSpec;
use freemapper_sources::wms::{ORTHOPHOTO_PIXEL_M, mm, xml_message};
use image::RgbImage;

use crate::tm06;

/// The WMS of the orthophoto 2025.
pub const WMS_URL: &str = "https://geo.dgterritorio.gov.pt/wms/ortos2025";
/// The layer of the true-colour image.
pub const LAYER: &str = "Ortos2025-RGB";
/// The largest side of a GetMap request (`MaxWidth`, `MaxHeight`).
pub const MAX_PX: u32 = 4000;
/// The largest side of a block of the project grid: its box in PT-TM06, turned by the
/// difference of the grid convergences (about a degree) and with the margin, stays under
/// [`MAX_PX`].
const BLOCK_PX: u32 = 3800;
/// The margin of a request around its block, in pixels.
const MARGIN_PX: f64 = 8.0;
/// The distance, in pixels of the project grid, between two points the mapping is computed at.
const LATTICE: u32 = 16;
/// The quality of the JPEG that is written.
const JPEG_QUALITY: u8 = 90;
/// MB of the orthophoto per km² at 0.2 m.
pub const MB_PER_KM2: f64 = 6.6;

/// The GetMap request for `bbox` (PT-TM06) at `width` × `height` pixels.
pub fn piece_url(bbox: &BoundingBox, width: u32, height: u32) -> String {
    format!(
        "{WMS_URL}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS={LAYER}&STYLES=\
         &CRS=EPSG:{}&BBOX={},{},{},{}&WIDTH={width}&HEIGHT={height}&FORMAT=image/jpeg",
        tm06::EPSG,
        mm(bbox.min_e),
        mm(bbox.min_n),
        mm(bbox.max_e),
        mm(bbox.max_n)
    )
}

/// The blocks of `grid`: sub-grids of at most [`BLOCK_PX`] pixels a side that tile it.
fn blocks(grid: &GridSpec) -> Vec<GridSpec> {
    let mut out = Vec::new();
    for top in (0..grid.height).step_by(BLOCK_PX as usize) {
        for left in (0..grid.width).step_by(BLOCK_PX as usize) {
            out.push(GridSpec {
                west: grid.west + f64::from(left) * grid.pixel_size,
                north: grid.north - f64::from(top) * grid.pixel_size,
                pixel_size: grid.pixel_size,
                width: BLOCK_PX.min(grid.width - left),
                height: BLOCK_PX.min(grid.height - top),
            });
        }
    }
    out
}

/// The image grid in PT-TM06 that holds `block` (in `crs`) with a margin, on whole pixels; none
/// when the image would be larger than the WMS answers ([`MAX_PX`]).
fn source_grid(block: &GridSpec, crs: Crs) -> Option<GridSpec> {
    let b = block.bounds();
    let mut out: Option<BoundingBox> = None;
    for fe in [0.0, 0.5, 1.0] {
        for fn_ in [0.0, 0.5, 1.0] {
            let (x, y) = tm06::to_tm06(
                crs,
                b.min_e + fe * (b.max_e - b.min_e),
                b.min_n + fn_ * (b.max_n - b.min_n),
            )?;
            let o = out.get_or_insert(BoundingBox {
                min_e: x,
                min_n: y,
                max_e: x,
                max_n: y,
            });
            o.min_e = o.min_e.min(x);
            o.min_n = o.min_n.min(y);
            o.max_e = o.max_e.max(x);
            o.max_n = o.max_n.max(y);
        }
    }
    let o = out?;
    let px = ORTHOPHOTO_PIXEL_M;
    let margin = MARGIN_PX * px;
    let west = ((o.min_e - margin) / px).floor() * px;
    let north = ((o.max_n + margin) / px).ceil() * px;
    let width = ((o.max_e + margin - west) / px).ceil();
    let height = ((north - (o.min_n - margin)) / px).ceil();
    // The WMS answers no larger image; checked before any pixel is held.
    let fits = |side: f64| side <= f64::from(MAX_PX);
    (fits(width) && fits(height)).then_some(GridSpec {
        west,
        north,
        pixel_size: px,
        width: width as u32,
        height: height as u32,
    })
}

/// The image of one request, checked to be a JPEG of the size asked.
fn fetch_image(fetcher: &dyn Fetcher, source: &GridSpec) -> Result<RgbImage, FetchError> {
    let url = piece_url(&source.bounds(), source.width, source.height);
    get_with_retries(fetcher, &url, |bytes| {
        let refused = |message: String| FetchError::Http {
            url: url.clone(),
            message,
        };
        if let Some(message) =
            xml_message(&String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]))
        {
            return Ok(Err(refused(format!(
                "the WMS answered with an error: {message}"
            ))));
        }
        let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
            .map_err(|e| {
                let start = one_line(&String::from_utf8_lossy(&bytes[..bytes.len().min(80)]), 80);
                refused(format!("not a JPEG ({e}): {start}"))
            })?
            .into_rgb8();
        if (image.width(), image.height()) != (source.width, source.height) {
            return Ok(Err(refused(format!(
                "{} × {} pixels instead of {} × {}",
                image.width(),
                image.height(),
                source.width,
                source.height
            ))));
        }
        Ok(Ok(image))
    })?
}

/// The colour of `image` at a position in its pixels, bilinear between the four around it.
fn sample(image: &RgbImage, x: f64, y: f64) -> [u8; 3] {
    let (gx, gy) = (x - 0.5, y - 0.5);
    let (x0, y0) = (gx.floor(), gy.floor());
    let (tx, ty) = (gx - x0, gy - y0);
    let clamp = |v: f64, len: u32| v.clamp(0.0, f64::from(len - 1)) as u32;
    let mut mixed = [0.0f64; 3];
    for (dx, dy, weight) in [
        (0.0, 0.0, (1.0 - tx) * (1.0 - ty)),
        (1.0, 0.0, tx * (1.0 - ty)),
        (0.0, 1.0, (1.0 - tx) * ty),
        (1.0, 1.0, tx * ty),
    ] {
        let pixel = image.get_pixel(
            clamp(x0 + dx, image.width()),
            clamp(y0 + dy, image.height()),
        );
        for (m, p) in mixed.iter_mut().zip(pixel.0) {
            *m += weight * f64::from(p);
        }
    }
    mixed.map(|v| v.round().clamp(0.0, 255.0) as u8)
}

/// `block` (in `crs`) of `mosaic`, read from `image` (on `source`, PT-TM06).
fn warp_block(
    mosaic: &mut RgbImage,
    (grid, block): (&GridSpec, &GridSpec),
    (image, source): (&RgbImage, &GridSpec),
    crs: Crs,
) -> Result<(), FetchError> {
    let (nodes_x, nodes_y) = (
        block.width.div_ceil(LATTICE) + 1,
        block.height.div_ceil(LATTICE) + 1,
    );
    let mut lattice = Vec::with_capacity(nodes_x as usize * nodes_y as usize);
    for j in 0..nodes_y {
        for i in 0..nodes_x {
            let e = block.west + f64::from(i * LATTICE) * block.pixel_size;
            let n = block.north - f64::from(j * LATTICE) * block.pixel_size;
            let (x, y) = tm06::to_tm06(crs, e, n).ok_or_else(|| FetchError::Http {
                url: WMS_URL.to_string(),
                message: "a point of the map area has no position in PT-TM06".to_string(),
            })?;
            lattice.push((
                (x - source.west) / source.pixel_size,
                (source.north - y) / source.pixel_size,
            ));
        }
    }
    let node = |i: u32, j: u32| lattice[(j * nodes_x + i) as usize];
    let (left, top) = (
        ((block.west - grid.west) / grid.pixel_size).round() as u32,
        ((grid.north - block.north) / grid.pixel_size).round() as u32,
    );
    for y in 0..block.height {
        let (j, fy) = (y / LATTICE, f64::from(y % LATTICE) / f64::from(LATTICE));
        for x in 0..block.width {
            let (i, fx) = (x / LATTICE, f64::from(x % LATTICE) / f64::from(LATTICE));
            let (a, b, c, d) = (
                node(i, j),
                node(i + 1, j),
                node(i, j + 1),
                node(i + 1, j + 1),
            );
            // The pixel centre: half a pixel into the cell of the lattice.
            let (fx, fy) = (fx + 0.5 / f64::from(LATTICE), fy + 0.5 / f64::from(LATTICE));
            let at = |f: fn((f64, f64)) -> f64| {
                let upper = f(a) * (1.0 - fx) + f(b) * fx;
                let lower = f(c) * (1.0 - fx) + f(d) * fx;
                upper * (1.0 - fy) + lower * fy
            };
            let rgb = sample(image, at(|p| p.0), at(|p| p.1));
            mosaic.put_pixel(left + x, top + y, image::Rgb(rgb));
        }
    }
    Ok(())
}

/// The orthophoto of `bbox` (in `crs`) as `out` (JPEG, 0.2 m) with its world file.
pub fn download(
    fetcher: &dyn Fetcher,
    crs: Crs,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<(), FetchError> {
    let grid = GridSpec::covering(bbox, ORTHOPHOTO_PIXEL_M);
    let mut mosaic = RgbImage::new(grid.width, grid.height);
    for block in blocks(&grid) {
        let source = source_grid(&block, crs).ok_or_else(|| FetchError::Http {
            url: WMS_URL.to_string(),
            message: "the map area has no position in PT-TM06 or a block of it is too large"
                .to_string(),
        })?;
        let image = fetch_image(fetcher, &source)?;
        warp_block(&mut mosaic, (&grid, &block), (&image, &source), crs)?;
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            mosaic.as_raw(),
            mosaic.width(),
            mosaic.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| FetchError::Http {
            url: WMS_URL.to_string(),
            message: e.to_string(),
        })?;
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
    use std::cell::RefCell;

    /// The value of `key=` in `url`.
    fn value<'a>(url: &'a str, key: &str) -> &'a str {
        url.split(&format!("{key}="))
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap()
    }

    /// The WMS: red west of E -108 000 (PT-TM06), blue east of it, at the size asked.
    #[derive(Default)]
    struct Wms {
        log: RefCell<Vec<String>>,
    }

    impl Fetcher for Wms {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.log.borrow_mut().push(url.to_string());
            assert!(url.starts_with(WMS_URL), "{url}");
            let numbers: Vec<f64> = value(url, "BBOX")
                .split(',')
                .map(|v| v.parse().unwrap())
                .collect();
            let (width, height) = (
                value(url, "WIDTH").parse::<u32>().unwrap(),
                value(url, "HEIGHT").parse::<u32>().unwrap(),
            );
            let px = (numbers[2] - numbers[0]) / f64::from(width);
            let image = RgbImage::from_fn(width, height, |x, _| {
                if numbers[0] + (f64::from(x) + 0.5) * px < -108_000.0 {
                    image::Rgb([220, 20, 20])
                } else {
                    image::Rgb([20, 20, 220])
                }
            });
            let mut jpeg = std::io::Cursor::new(Vec::new());
            image.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
            Ok(jpeg.into_inner())
        }
    }

    fn area_around(x: f64, y: f64, half: f64) -> BoundingBox {
        let c = tm06::from_tm06(Crs::Utm29, x, y).unwrap();
        BoundingBox {
            min_e: (c.easting - half).round(),
            min_n: (c.northing - half).round(),
            max_e: (c.easting + half).round(),
            max_n: (c.northing + half).round(),
        }
    }

    #[test]
    fn the_request_names_the_layer_pt_tm06_and_the_box() {
        let url = piece_url(
            &BoundingBox {
                min_e: -108_100.0,
                min_n: -96_600.0,
                max_e: -107_900.2,
                max_n: -96_400.0,
            },
            999,
            1000,
        );
        assert_eq!(
            url,
            "https://geo.dgterritorio.gov.pt/wms/ortos2025?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap\
             &LAYERS=Ortos2025-RGB&STYLES=&CRS=EPSG:3763&BBOX=-108100,-96600,-107900.2,-96400\
             &WIDTH=999&HEIGHT=1000&FORMAT=image/jpeg"
        );
    }

    #[test]
    fn the_image_is_asked_in_pt_tm06_and_warped_into_the_grid_of_the_map() {
        let wms = Wms::default();
        let bbox = area_around(-108_000.0, -96_500.0, 60.0);
        let root = tempfile::tempdir().unwrap();
        let out = root.path().join("data/orthophoto-wms.jpg");
        download(&wms, Crs::Utm29, &bbox, root.path(), &out).unwrap();
        assert_eq!(wms.log.borrow().len(), 1);
        let image = image::open(&out).unwrap().into_rgb8();
        let grid = GridSpec::covering(&bbox, ORTHOPHOTO_PIXEL_M);
        assert_eq!((image.width(), image.height()), (grid.width, grid.height));
        let world = std::fs::read_to_string(out.with_extension("jgw")).unwrap();
        assert_eq!(world, grid.world_file());
        // 3 m west and east of the seam, at its middle.
        for (x, red) in [(-108_003.0, true), (-107_997.0, false)] {
            let p = tm06::from_tm06(Crs::Utm29, x, -96_500.0).unwrap();
            let px = ((p.easting - grid.west) / grid.pixel_size) as u32;
            let py = ((grid.north - p.northing) / grid.pixel_size) as u32;
            let [r, _, b] = image.get_pixel(px, py).0;
            assert_eq!(r > b, red, "{x}: {r} {b}");
        }
    }

    #[test]
    fn a_block_whose_image_would_pass_the_limit_of_the_wms_has_no_source_grid() {
        // 3800 cells of 10 m high: the image in 25 cm pixels would be about 150 000 pixels high,
        // though its width of 10 cells would fit.
        let at = tm06::from_tm06(Crs::Utm29, -100_000.0, -100_000.0).unwrap();
        let tall = GridSpec {
            west: at.easting,
            north: at.northing,
            pixel_size: 10.0,
            width: 10,
            height: BLOCK_PX,
        };
        assert_eq!(source_grid(&tall, Crs::Utm29), None);
        let wide = GridSpec {
            width: BLOCK_PX,
            height: 10,
            ..tall
        };
        assert_eq!(source_grid(&wide, Crs::Utm29), None);
    }

    #[test]
    fn a_large_area_is_asked_in_blocks_of_at_most_4000_pixels() {
        let grid = GridSpec {
            west: 600_000.0,
            north: 4_650_000.0,
            pixel_size: ORTHOPHOTO_PIXEL_M,
            width: 4001,
            height: 7601,
        };
        let parts = blocks(&grid);
        // 3800 + 201 across, 3800 + 3800 + 1 down.
        let sides: Vec<(u32, u32)> = parts.iter().map(|b| (b.width, b.height)).collect();
        assert_eq!(
            sides,
            [
                (3800, 3800),
                (201, 3800),
                (3800, 3800),
                (201, 3800),
                (3800, 1),
                (201, 1)
            ]
        );
        assert_eq!(parts[1].west, 600_760.0);
        assert_eq!(parts[2].north, 4_649_240.0);
        assert_eq!(parts[5].north, 4_648_480.0);
        // A whole block in the far east of the mainland, where the two grids turn most against
        // each other, still fits one request.
        let east = tm06::from_tm06(Crs::Utm29, 160_000.0, 200_000.0).unwrap();
        let block = GridSpec {
            west: east.easting,
            north: east.northing,
            pixel_size: ORTHOPHOTO_PIXEL_M,
            width: BLOCK_PX,
            height: BLOCK_PX,
        };
        let source = source_grid(&block, Crs::Utm29).unwrap();
        assert!(
            source.width <= MAX_PX && source.height <= MAX_PX,
            "{source:?}"
        );
        assert!(
            source.width > BLOCK_PX && source.height > BLOCK_PX,
            "{source:?}"
        );
        let (x, y) = tm06::to_tm06(Crs::Utm29, block.west, block.north).unwrap();
        let s = source.bounds();
        assert!(s.min_e < x && x < s.max_e && s.min_n < y && y < s.max_n);
        assert_eq!((source.west / ORTHOPHOTO_PIXEL_M).fract(), 0.0);
    }

    /// A colour of `x`, `y` (pixel indices) that rises by 3 a pixel on each axis.
    fn gradient(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            image::Rgb([(3 * x) as u8, (3 * y) as u8, 7])
        })
    }

    #[test]
    fn a_colour_is_read_bilinear_between_the_four_pixels_around_it() {
        let image = gradient(5, 4);
        // A pixel centre is the pixel itself.
        assert_eq!(sample(&image, 1.5, 2.5), [3, 6, 7]);
        // Between two centres: the mean.
        assert_eq!(sample(&image, 2.0, 1.5), [5, 3, 7]);
        assert_eq!(sample(&image, 3.5, 2.0), [9, 5, 7]);
        // A quarter of the way: 3 × 1.25 = 3.75 → 4, 3 × 2.75 = 8.25 → 8.
        assert_eq!(sample(&image, 1.75, 3.25), [4, 8, 7]);
        // Beyond the edge the edge pixels hold.
        assert_eq!(sample(&image, 0.1, 0.1), [0, 0, 7]);
        assert_eq!(sample(&image, 9.0, 9.0), [12, 9, 7]);
    }

    #[test]
    fn the_request_holds_its_block_with_a_margin_of_eight_pixels() {
        let p = tm06::from_tm06(Crs::Utm29, -108_000.0, -96_500.0).unwrap();
        let block = GridSpec {
            west: p.easting.round(),
            north: p.northing.round(),
            pixel_size: ORTHOPHOTO_PIXEL_M,
            width: 100,
            height: 60,
        };
        let source = source_grid(&block, Crs::Utm29).unwrap();
        let b = block.bounds();
        let mut corners = Vec::new();
        for (e, n) in [
            (b.min_e, b.min_n),
            (b.min_e, b.max_n),
            (b.max_e, b.min_n),
            (b.max_e, b.max_n),
        ] {
            corners.push(tm06::to_tm06(Crs::Utm29, e, n).unwrap());
        }
        let min = |f: fn(&(f64, f64)) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
        let max =
            |f: fn(&(f64, f64)) -> f64| corners.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        let s = source.bounds();
        // 8 pixels of 0.2 m, and less than one more pixel for the rounding to whole pixels.
        for gap in [
            min(|c| c.0) - s.min_e,
            s.max_e - max(|c| c.0),
            min(|c| c.1) - s.min_n,
            s.max_n - max(|c| c.1),
        ] {
            assert!((1.6..1.8 + 1e-9).contains(&gap), "{gap} {source:?}");
        }
        assert!(
            ((source.west / ORTHOPHOTO_PIXEL_M).round() * ORTHOPHOTO_PIXEL_M - source.west).abs()
                < 1e-6
        );
        assert!(
            ((source.north / ORTHOPHOTO_PIXEL_M).round() * ORTHOPHOTO_PIXEL_M - source.north).abs()
                < 1e-6
        );
    }

    #[test]
    fn every_pixel_of_a_block_is_read_where_it_lies_in_pt_tm06() {
        let p = tm06::from_tm06(Crs::Utm29, -108_000.0, -96_500.0).unwrap();
        // A block of 40 × 35 pixels inside a map grid that starts 10 and 5 pixels before it.
        let grid = GridSpec {
            west: p.easting.round() - 2.0,
            north: p.northing.round() + 1.0,
            pixel_size: ORTHOPHOTO_PIXEL_M,
            width: 50,
            height: 40,
        };
        let block = GridSpec {
            west: grid.west + 2.0,
            north: grid.north - 1.0,
            width: 40,
            height: 35,
            ..grid
        };
        let source = source_grid(&block, Crs::Utm29).unwrap();
        let image = gradient(source.width, source.height);
        let mut mosaic = RgbImage::new(grid.width, grid.height);
        warp_block(&mut mosaic, (&grid, &block), (&image, &source), Crs::Utm29).unwrap();
        for y in 0..grid.height {
            for x in 0..grid.width {
                let [r, g, _] = mosaic.get_pixel(x, y).0;
                let inside = (10..50).contains(&x) && (5..40).contains(&y);
                if !inside {
                    assert_eq!((r, g), (0, 0), "{x} {y} outside the block");
                    continue;
                }
                let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
                let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
                let (tx, ty) = tm06::to_tm06(Crs::Utm29, e, n).unwrap();
                let fx = (tx - source.west) / source.pixel_size;
                let fy = (source.north - ty) / source.pixel_size;
                let (er, eg) = (3.0 * (fx - 0.5), 3.0 * (fy - 0.5));
                assert!((f64::from(r) - er).abs() <= 0.75, "{x} {y}: {r} {er}");
                assert!((f64::from(g) - eg).abs() <= 0.75, "{x} {y}: {g} {eg}");
            }
        }
    }

    #[test]
    fn an_answer_of_the_wrong_size_or_an_error_document_is_an_error() {
        struct Odd(&'static [u8]);
        impl Fetcher for Odd {
            fn get(&self, _url: &str) -> Result<Vec<u8>, FetchError> {
                Ok(self.0.to_vec())
            }
        }
        let bbox = area_around(-108_000.0, -96_500.0, 10.0);
        let root = tempfile::tempdir().unwrap();
        let out = root.path().join("o.jpg");
        let error = download(
            &Odd(b"<?xml version=\"1.0\"?><ServiceExceptionReport><ServiceException>CRS not supported</ServiceException></ServiceExceptionReport>"),
            Crs::Utm29,
            &bbox,
            root.path(),
            &out,
        )
        .unwrap_err();
        assert!(error.to_string().contains("CRS not supported"), "{error}");
        let mut small = std::io::Cursor::new(Vec::new());
        RgbImage::new(3, 3)
            .write_to(&mut small, image::ImageFormat::Jpeg)
            .unwrap();
        let small: &'static [u8] = Box::leak(small.into_inner().into_boxed_slice());
        let error = download(&Odd(small), Crs::Utm29, &bbox, root.path(), &out).unwrap_err();
        assert!(error.to_string().contains("3 × 3 pixels"), "{error}");
        assert!(!out.exists());
    }
}
