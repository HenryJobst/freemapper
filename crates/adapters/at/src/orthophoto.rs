// SPDX-License-Identifier: AGPL-3.0-or-later

//! The orthophoto of Austria from basemap.at (ADR 0216): the layer `bmaporthofoto30cm`, a map of
//! tiles of 256 by 256 pixels in Web Mercator (EPSG:3857, the tile scheme `google3857`), up to
//! zoom 19, which is 0.2 m on the ground at 47° N. The service is open (credit "basemap.at", CC BY
//! 4.0), needs no key and has no WMS; the BEV's own WMS asks for a registration.
//!
//! The tiles under the map area are fetched, and the image of the project is made backwards:
//! every pixel of the project grid (0.2 m, UTM 32 or 33) is projected to the tile grid and read
//! there, bilinear between the four pixels around it. The mapping between the two grids is smooth,
//! so it is computed at every 16th pixel and interpolated in between.

use std::collections::HashMap;
use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, write_inside};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::raster::GridSpec;
use freemapper_sources::wms::ORTHOPHOTO_PIXEL_M;
use image::RgbImage;

/// The host of the tiles.
pub const HOST: &str = "mapsneu.wien.gv.at";

/// The tiles of the orthophoto layer, in the tile scheme `google3857`.
pub const URL: &str = "https://mapsneu.wien.gv.at/basemap/bmaporthofoto30cm/normal/google3857";

/// The credit of basemap.at.
pub const CREDIT: &str = "Datenquelle: basemap.at";

/// The sharpest zoom the layer has (the tile of a higher one does not exist).
const MAX_ZOOM: u32 = 19;
/// The coarsest zoom that is still worth drawing a map from (4 m on the ground).
const MIN_ZOOM: u32 = 15;
/// The most tiles one map area may need: a larger area is read at a coarser zoom, so a map of
/// 5 km by 5 km does not ask the service for ten thousand tiles.
const MAX_TILES: u64 = 1600;
/// The size of a tile, in pixels.
const TILE_PX: u32 = 256;
/// The distance, in pixels of the project grid, between two points the mapping is computed at.
const LATTICE: u32 = 16;
/// The tiles kept decoded; the cache is emptied when it is full.
const DECODED_TILES: usize = 256;
/// The quality of the JPEG that is written.
const JPEG_QUALITY: u8 = 90;
/// MB of the orthophoto per km² at zoom 19 (a tile of 14 KB holds 2 700 m²).
pub const MB_PER_KM2: f64 = 6.0;

/// The first and the last tile of a row or a column of tiles.
type Span = (u32, u32);

/// The address of a tile.
pub fn tile_url(zoom: u32, x: u32, y: u32) -> String {
    format!("{URL}/{zoom}/{y}/{x}.jpeg")
}

/// A position in the tile grid of `zoom`, in pixels from the north-west corner of the world.
pub fn mercator_pixels(lat: f64, lon: f64, zoom: u32) -> (f64, f64) {
    let world = f64::from(TILE_PX) * f64::from(1u32 << zoom);
    let x = (lon + 180.0) / 360.0 * world;
    let y = (1.0 - lat.to_radians().tan().asinh() / std::f64::consts::PI) / 2.0 * world;
    (x, y)
}

/// The latitude and longitude of a point of the grid, `None` when it has none.
fn degrees(crs: Crs, e: f64, n: f64) -> Option<(f64, f64)> {
    crs.inverse(ProjectedPoint {
        easting: e,
        northing: n,
    })
    .map(|at| (at.lat, at.lon))
}

/// The tiles (x range, y range, inclusive) that cover `grid` at `zoom`, one more pixel around.
fn tile_range(crs: Crs, grid: &GridSpec, zoom: u32) -> Option<(Span, Span)> {
    let b = grid.bounds();
    let mut out: Option<[f64; 4]> = None;
    // The corners and the middles of the edges: the edges of the grid are straight in UTM and
    // slightly curved in Web Mercator.
    for fe in [0.0, 0.5, 1.0] {
        for fn_ in [0.0, 0.5, 1.0] {
            let (lat, lon) = degrees(
                crs,
                b.min_e + fe * (b.max_e - b.min_e),
                b.min_n + fn_ * (b.max_n - b.min_n),
            )?;
            let (x, y) = mercator_pixels(lat, lon, zoom);
            let [x0, y0, x1, y1] = out.get_or_insert([x, y, x, y]);
            *x0 = x0.min(x);
            *y0 = y0.min(y);
            *x1 = x1.max(x);
            *y1 = y1.max(y);
        }
    }
    let [x0, y0, x1, y1] = out?;
    let tile = |v: f64| (v / f64::from(TILE_PX)).floor().max(0.0) as u32;
    Some((
        (tile(x0 - 1.0), tile(x1 + 1.0)),
        (tile(y0 - 1.0), tile(y1 + 1.0)),
    ))
}

/// The number of tiles in a block of columns and rows (both ends included).
fn tile_count(xs: Span, ys: Span) -> u64 {
    u64::from(xs.1 - xs.0 + 1) * u64::from(ys.1 - ys.0 + 1)
}

/// The sharpest zoom at which the area needs at most [`MAX_TILES`] tiles, with its tile ranges.
fn zoom_for(crs: Crs, grid: &GridSpec) -> Option<(u32, Span, Span)> {
    (MIN_ZOOM..=MAX_ZOOM).rev().find_map(|zoom| {
        let (xs, ys) = tile_range(crs, grid, zoom)?;
        (tile_count(xs, ys) <= MAX_TILES).then_some((zoom, xs, ys))
    })
}

/// The colour of the image where the service has no tile, as the other tiled orthophotos have
/// it: a hole that prints as paper.
const WHITE: [f64; 3] = [255.0; 3];

/// The tiles of an area, still as JPEG, and the ones decoded for the pixel being read.
struct Mosaic {
    jpeg: HashMap<(u32, u32), Vec<u8>>,
    decoded: HashMap<(u32, u32), RgbImage>,
}

impl Mosaic {
    /// Whether the service has the tile under a position of the tile grid.
    fn has(&self, x: f64, y: f64) -> bool {
        let tile = |v: f64| (v.floor() as i64).div_euclid(i64::from(TILE_PX)) as u32;
        self.jpeg.contains_key(&(tile(x), tile(y)))
    }

    /// The colour of a pixel of the tile grid (in pixels from the north-west corner of the world);
    /// white where the service has no tile.
    fn pixel(&mut self, px: i64, py: i64) -> [f64; 3] {
        let tile = (
            px.div_euclid(i64::from(TILE_PX)) as u32,
            py.div_euclid(i64::from(TILE_PX)) as u32,
        );
        if !self.decoded.contains_key(&tile) {
            let Some(bytes) = self.jpeg.get(&tile) else {
                return WHITE;
            };
            let Ok(image) = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
            else {
                return WHITE;
            };
            if self.decoded.len() >= DECODED_TILES {
                self.decoded.clear();
            }
            self.decoded.insert(tile, image.into_rgb8());
        }
        let image = &self.decoded[&tile];
        let (lx, ly) = (
            px.rem_euclid(i64::from(TILE_PX)) as u32,
            py.rem_euclid(i64::from(TILE_PX)) as u32,
        );
        let [r, g, b] = image.get_pixel(lx, ly).0;
        [f64::from(r), f64::from(g), f64::from(b)]
    }

    /// The colour at a position of the tile grid, bilinear between the four pixels around it.
    fn sample(&mut self, x: f64, y: f64) -> [u8; 3] {
        let (gx, gy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (gx.floor(), gy.floor());
        let (tx, ty) = (gx - x0, gy - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let mut mixed = [0.0f64; 3];
        for (dx, dy, weight) in [
            (0, 0, (1.0 - tx) * (1.0 - ty)),
            (1, 0, tx * (1.0 - ty)),
            (0, 1, (1.0 - tx) * ty),
            (1, 1, tx * ty),
        ] {
            let pixel = self.pixel(x0 + dx, y0 + dy);
            for (m, p) in mixed.iter_mut().zip(pixel) {
                *m += weight * p;
            }
        }
        mixed.map(|v| v.round().clamp(0.0, 255.0) as u8)
    }
}

/// Fetches the tiles of `xs` by `ys` at `zoom`; a tile the service lacks stays out (white in the
/// image). Every tile is checked to be a JPEG of the right size, and asked for again if not.
fn fetch_tiles(
    fetcher: &dyn Fetcher,
    zoom: u32,
    (xs, ys): ((u32, u32), (u32, u32)),
) -> Result<HashMap<(u32, u32), Vec<u8>>, FetchError> {
    let mut jpeg = HashMap::new();
    for y in ys.0..=ys.1 {
        for x in xs.0..=xs.1 {
            let url = tile_url(zoom, x, y);
            let answer = get_with_retries(fetcher, &url, |bytes| {
                let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
                    .map_err(|e| FetchError::Http {
                        url: url.clone(),
                        message: format!("not a JPEG ({e})"),
                    })?;
                if (image.width(), image.height()) != (TILE_PX, TILE_PX) {
                    return Err(FetchError::Http {
                        url: url.clone(),
                        message: format!(
                            "{} × {} pixels instead of {TILE_PX} × {TILE_PX}",
                            image.width(),
                            image.height()
                        ),
                    });
                }
                Ok(bytes.to_vec())
            });
            match answer {
                Ok(bytes) => {
                    jpeg.insert((x, y), bytes);
                }
                Err(FetchError::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(jpeg)
}

/// The orthophoto of `bbox` (in `crs`) as `out` (JPEG, 0.2 m) with its world file, made from the
/// tiles of basemap.at. Returns the thousandths of the image without a tile (white there), at
/// least one when a pixel has none.
pub fn download(
    fetcher: &dyn Fetcher,
    crs: Crs,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<u32, FetchError> {
    let grid = GridSpec::covering(bbox, ORTHOPHOTO_PIXEL_M);
    let (zoom, xs, ys) = zoom_for(crs, &grid).ok_or_else(|| FetchError::Http {
        url: URL.to_string(),
        message: format!(
            "the map area needs more than {MAX_TILES} tiles even at zoom {MIN_ZOOM}, or has no \
             position on the globe"
        ),
    })?;
    let mut mosaic = Mosaic {
        jpeg: fetch_tiles(fetcher, zoom, (xs, ys))?,
        decoded: HashMap::new(),
    };
    if mosaic.jpeg.is_empty() {
        return Err(FetchError::Http {
            url: URL.to_string(),
            message: "basemap.at has no orthophoto tile inside the map area; it covers Austria \
                      and the border regions only"
                .to_string(),
        });
    }
    // The mapping from the project grid to the tile grid, at every `LATTICE`-th pixel corner.
    let (nodes_x, nodes_y) = (
        grid.width.div_ceil(LATTICE) + 1,
        grid.height.div_ceil(LATTICE) + 1,
    );
    let mut lattice = Vec::with_capacity(nodes_x as usize * nodes_y as usize);
    for j in 0..nodes_y {
        for i in 0..nodes_x {
            let e = grid.west + f64::from(i * LATTICE) * grid.pixel_size;
            let n = grid.north - f64::from(j * LATTICE) * grid.pixel_size;
            let (lat, lon) = degrees(crs, e, n).ok_or_else(|| FetchError::Http {
                url: URL.to_string(),
                message: "a point of the map area has no position on the globe".to_string(),
            })?;
            lattice.push(mercator_pixels(lat, lon, zoom));
        }
    }
    let node = |i: u32, j: u32| lattice[(j * nodes_x + i) as usize];
    let mut image = RgbImage::new(grid.width, grid.height);
    let mut white = 0_u64;
    for y in 0..grid.height {
        let (j, fy) = (
            y / LATTICE,
            (f64::from(y % LATTICE) + 0.5) / f64::from(LATTICE),
        );
        for x in 0..grid.width {
            let (i, fx) = (
                x / LATTICE,
                (f64::from(x % LATTICE) + 0.5) / f64::from(LATTICE),
            );
            let (a, b, c, d) = (
                node(i, j),
                node(i + 1, j),
                node(i, j + 1),
                node(i + 1, j + 1),
            );
            let at = |f: fn((f64, f64)) -> f64| {
                let top = f(a) * (1.0 - fx) + f(b) * fx;
                let bottom = f(c) * (1.0 - fx) + f(d) * fx;
                top * (1.0 - fy) + bottom * fy
            };
            let (tx, ty) = (at(|p| p.0), at(|p| p.1));
            if !mosaic.has(tx, ty) {
                white += 1;
            }
            image.put_pixel(x, y, image::Rgb(mosaic.sample(tx, ty)));
        }
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| FetchError::Http {
            url: URL.to_string(),
            message: e.to_string(),
        })?;
    write_inside(root, out, &jpeg)?;
    write_inside(
        root,
        &out.with_extension("jgw"),
        grid.world_file().as_bytes(),
    )?;
    let pixels = u64::from(grid.width) * u64::from(grid.height);
    let permille = (white * 1000).div_ceil(pixels.max(1));
    Ok(permille as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::LatLon;

    /// A tile of one colour, as JPEG.
    fn tile(rgb: [u8; 3]) -> Vec<u8> {
        let image = RgbImage::from_pixel(TILE_PX, TILE_PX, image::Rgb(rgb));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
            .encode(
                image.as_raw(),
                TILE_PX,
                TILE_PX,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        jpeg
    }

    /// A map area of 40 m by 40 m around the cathedral of Vienna, in UTM 33.
    fn area() -> BoundingBox {
        let c = Crs::Utm33.forward(LatLon {
            lat: 48.2085,
            lon: 16.3731,
        });
        BoundingBox {
            min_e: c.easting - 20.0,
            min_n: c.northing - 20.0,
            max_e: c.easting + 20.0,
            max_n: c.northing + 20.0,
        }
    }

    #[test]
    fn a_tile_is_asked_for_by_row_and_column() {
        assert_eq!(
            tile_url(19, 285_990, 181_796),
            "https://mapsneu.wien.gv.at/basemap/bmaporthofoto30cm/normal/google3857/19/181796/285990.jpeg"
        );
    }

    /// The tile of Vienna at zoom 19, as the service has it (checked on 2026-11-29).
    #[test]
    fn vienna_lies_in_the_tile_the_service_has() {
        let (x, y) = mercator_pixels(48.2082, 16.3738, 19);
        assert_eq!(
            ((x / 256.0).floor() as u32, (y / 256.0).floor() as u32),
            (285_990, 181_796)
        );
        // The world is 256 pixels at zoom 0: the equator and the date line.
        let (x, y) = mercator_pixels(0.0, 0.0, 0);
        assert!((x - 128.0).abs() < 1e-9 && (y - 128.0).abs() < 1e-9);
        let (x, _) = mercator_pixels(0.0, -180.0, 0);
        assert!(x.abs() < 1e-9);
    }

    #[test]
    fn a_small_area_is_read_at_the_sharpest_zoom_and_a_large_one_coarser() {
        let grid = GridSpec::covering(&area(), ORTHOPHOTO_PIXEL_M);
        let (zoom, xs, ys) = zoom_for(Crs::Utm33, &grid).unwrap();
        assert_eq!(zoom, 19);
        // 40 m on the ground are about 200 pixels: one or two tiles each way.
        assert!(xs.1 - xs.0 <= 2 && ys.1 - ys.0 <= 2, "{xs:?} {ys:?}");
        // 8 km by 8 km at zoom 19 would be 40 000 tiles.
        let c = area();
        let big = BoundingBox {
            max_e: c.min_e + 8000.0,
            max_n: c.min_n + 8000.0,
            ..c
        };
        let (zoom, xs, ys) =
            zoom_for(Crs::Utm33, &GridSpec::covering(&big, ORTHOPHOTO_PIXEL_M)).unwrap();
        assert!(zoom < 19, "{zoom}");
        assert!(u64::from(xs.1 - xs.0 + 1) * u64::from(ys.1 - ys.0 + 1) <= MAX_TILES);
    }

    #[test]
    fn the_tiles_of_a_block_are_counted_with_both_ends() {
        assert_eq!(tile_count((5, 5), (7, 9)), 3);
        assert_eq!(tile_count((0, 39), (0, 39)), MAX_TILES);
        assert_eq!(tile_count((10, 50), (3, 42)), 41 * 40);
    }

    /// The decoded tiles stay in the cache until it is full; then it is emptied.
    #[test]
    fn the_decoded_tiles_are_kept_until_the_cache_is_full() {
        let jpeg = |tiles: &[(u32, u32)]| -> HashMap<(u32, u32), Vec<u8>> {
            tiles.iter().map(|t| (*t, tile([9, 9, 9]))).collect()
        };
        let mut mosaic = Mosaic {
            jpeg: jpeg(&[(1, 1), (2, 1), (3, 1)]),
            decoded: HashMap::new(),
        };
        mosaic.pixel(256, 256);
        mosaic.pixel(512, 256);
        assert_eq!(mosaic.decoded.len(), 2);
        // Room for one more: nothing is dropped; full: the cache starts again with the new tile.
        mosaic.decoded.clear();
        for i in 0..DECODED_TILES as u32 - 1 {
            mosaic.decoded.insert((1000 + i, 0), RgbImage::new(1, 1));
        }
        mosaic.pixel(256, 256);
        assert_eq!(mosaic.decoded.len(), DECODED_TILES);
        mosaic.pixel(512, 256);
        assert_eq!(mosaic.decoded.len(), 1);
    }

    /// The latitude and longitude of a pixel of the tile grid of `zoom`.
    fn degrees_of_pixel(x: f64, y: f64, zoom: u32) -> LatLon {
        let world = f64::from(TILE_PX) * f64::from(1u32 << zoom);
        LatLon {
            lat: (std::f64::consts::PI * (1.0 - 2.0 * y / world))
                .sinh()
                .atan()
                .to_degrees(),
            lon: x / world * 360.0 - 180.0,
        }
    }

    /// The tiles of a point-sized area are the tile it lies in and, when it lies within a pixel
    /// of a tile's edge, the neighbour across the edge (the margin of one pixel keeps the
    /// bilinear read inside the tiles that are fetched).
    #[test]
    fn the_margin_of_one_pixel_reaches_the_tile_across_the_edge() {
        let zoom = 19;
        let (tx, ty) = (285_990u32, 181_796u32);
        let tile_px = f64::from(TILE_PX);
        // The area is one pixel wide: from half a pixel before to half a pixel after `c`.
        let tiles_at = |cx: f64, cy: f64| {
            let at = degrees_of_pixel(cx, cy, zoom);
            let c = Crs::Utm33.forward(at);
            let area = BoundingBox {
                min_e: c.easting - 0.05,
                min_n: c.northing - 0.05,
                max_e: c.easting + 0.05,
                max_n: c.northing + 0.05,
            };
            tile_range(
                Crs::Utm33,
                &GridSpec::covering(&area, ORTHOPHOTO_PIXEL_M),
                zoom,
            )
            .unwrap()
        };
        let (base_x, base_y) = (f64::from(tx) * tile_px, f64::from(ty) * tile_px);
        // Just inside the tile on its west and north edge: the tile before it is needed too.
        assert_eq!(
            tiles_at(base_x + 1.5, base_y + 1.0),
            ((tx - 1, tx), (ty - 1, ty))
        );
        // Just inside it on its east and south edge: the tile after it.
        assert_eq!(
            tiles_at(base_x + 255.0, base_y + 255.0),
            ((tx, tx + 1), (ty, ty + 1))
        );
        // In the middle: this tile alone.
        assert_eq!(
            tiles_at(base_x + 128.0, base_y + 128.0),
            ((tx, tx), (ty, ty))
        );
    }

    #[test]
    fn an_area_that_is_too_large_for_every_zoom_is_an_error() {
        let c = area();
        let huge = BoundingBox {
            max_e: c.min_e + 800_000.0,
            max_n: c.min_n + 800_000.0,
            ..c
        };
        assert!(zoom_for(Crs::Utm33, &GridSpec::covering(&huge, ORTHOPHOTO_PIXEL_M)).is_none());
    }

    /// Every tile a gradient (red = the column of the pixel in its tile, green = the row): the
    /// colour of an output pixel says which pixel of the tile grid it was read from, so it must
    /// be the one the projection of the pixel's position gives.
    #[test]
    fn every_pixel_is_read_from_the_place_its_position_projects_to() {
        let dir = tempfile::tempdir().unwrap();
        let image = RgbImage::from_fn(TILE_PX, TILE_PX, |x, y| image::Rgb([x as u8, y as u8, 128]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 100)
            .encode(
                image.as_raw(),
                TILE_PX,
                TILE_PX,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&format!("{URL}/19/"), jpeg);
        let bbox = area();
        let out = dir.path().join("o.jpg");
        download(&fetcher, Crs::Utm33, &bbox, dir.path(), &out).unwrap();
        let image = image::open(&out).unwrap().into_rgb8();
        let grid = GridSpec::covering(&bbox, ORTHOPHOTO_PIXEL_M);
        let mut checked = 0;
        for fx in [0.02, 0.2, 0.37, 0.5, 0.71, 0.98] {
            for fy in [0.03, 0.25, 0.5, 0.64, 0.97] {
                let (x, y) = (
                    (f64::from(grid.width) * fx) as u32,
                    (f64::from(grid.height) * fy) as u32,
                );
                let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
                let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
                let (lat, lon) = degrees(Crs::Utm33, e, n).unwrap();
                let (gx, gy) = mercator_pixels(lat, lon, 19);
                let (want_r, want_g) = ((gx - 0.5).rem_euclid(256.0), (gy - 0.5).rem_euclid(256.0));
                // Near the edge of a tile the gradient wraps, and the JPEG blurs it.
                if [want_r, want_g].iter().any(|w| !(6.0..250.0).contains(w)) {
                    continue;
                }
                let [r, g, _] = image.get_pixel(x, y).0;
                assert!(
                    (f64::from(r) - want_r).abs() < 1.6 && (f64::from(g) - want_g).abs() < 1.6,
                    "({x}, {y}): {r} {g}, wanted {want_r:.1} {want_g:.1}"
                );
                checked += 1;
            }
        }
        assert!(checked >= 15, "{checked} pixels checked");
    }

    /// Every tile one colour: the image has that colour, the world file says where it lies, and
    /// the tiles were asked for once each.
    #[test]
    fn the_image_is_made_from_the_tiles_and_written_with_its_world_file() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&format!("{URL}/19/"), tile([200, 40, 10]));
        let out = dir.path().join("data/orthophoto-wms.jpg");
        download(&fetcher, Crs::Utm33, &area(), dir.path(), &out).unwrap();
        let image = image::open(&out).unwrap().into_rgb8();
        let grid = GridSpec::covering(&area(), ORTHOPHOTO_PIXEL_M);
        assert_eq!((image.width(), image.height()), (grid.width, grid.height));
        for (x, y) in [
            (0, 0),
            (grid.width / 2, grid.height / 2),
            (grid.width - 1, grid.height - 1),
        ] {
            let [r, g, b] = image.get_pixel(x, y).0;
            assert!(r > 180 && g < 60 && b < 30, "({x}, {y}): {r} {g} {b}");
        }
        let world = std::fs::read_to_string(out.with_extension("jgw")).unwrap();
        assert_eq!(world, grid.world_file());
        let log = fetcher.log.borrow();
        let mut once = log.clone();
        once.sort();
        once.dedup();
        assert_eq!(log.len(), once.len(), "a tile was asked for twice");
        assert!(log.iter().all(|u| u.starts_with(&format!("{URL}/19/"))));
    }

    /// The latitude of the line between two rows of tiles at `zoom` (the inverse of
    /// [`mercator_pixels`] for the northing).
    fn latitude_of_row(row: u32, zoom: u32) -> f64 {
        let world = f64::from(TILE_PX) * f64::from(1u32 << zoom);
        let y = f64::from(row) * f64::from(TILE_PX);
        (std::f64::consts::PI * (1.0 - 2.0 * y / world))
            .sinh()
            .atan()
            .to_degrees()
    }

    /// An area that lies on the line between two rows of tiles: the northern row is served
    /// (red), the southern one is not. North stays north, and a tile the service lacks is white
    /// in the image and counted, so the run can name the share.
    #[test]
    fn north_stays_north_and_a_missing_tile_is_white_and_counted() {
        let dir = tempfile::tempdir().unwrap();
        let row = 181_796;
        let c = Crs::Utm33.forward(LatLon {
            lat: latitude_of_row(row, 19),
            lon: 16.3731,
        });
        let bbox = BoundingBox {
            min_e: c.easting - 20.0,
            min_n: c.northing - 20.0,
            max_e: c.easting + 20.0,
            max_n: c.northing + 20.0,
        };
        let grid = GridSpec::covering(&bbox, ORTHOPHOTO_PIXEL_M);
        let (zoom, xs, ys) = zoom_for(Crs::Utm33, &grid).unwrap();
        assert_eq!(zoom, 19);
        assert!(ys.0 < row && row <= ys.1, "{ys:?}");
        let fetcher = MapFetcher::default();
        for y in ys.0..row {
            for x in xs.0..=xs.1 {
                fetcher.insert(&tile_url(zoom, x, y), tile([220, 10, 10]));
            }
        }
        let out = dir.path().join("o.jpg");
        let without = download(&fetcher, Crs::Utm33, &bbox, dir.path(), &out).unwrap();
        let image = image::open(&out).unwrap().into_rgb8();
        let top = image.get_pixel(grid.width / 2, 2).0;
        let bottom = image.get_pixel(grid.width / 2, grid.height - 3).0;
        assert!(top[0] > 150 && top[1] < 60, "the north is served: {top:?}");
        assert!(
            bottom.iter().all(|c| *c > 215),
            "the south is not: {bottom:?}"
        );
        // The line between the rows runs through the middle of the area.
        assert!((450..=550).contains(&without), "{without} ‰");
    }

    #[test]
    fn an_area_without_a_single_tile_is_an_error_that_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        let error = download(
            &fetcher,
            Crs::Utm33,
            &area(),
            dir.path(),
            &dir.path().join("o.jpg"),
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("no orthophoto tile inside the map area"),
            "{error}"
        );
    }

    #[test]
    fn a_tile_that_is_no_jpeg_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&format!("{URL}/19/"), b"<html>error</html>".to_vec());
        let error = download(
            &fetcher,
            Crs::Utm33,
            &area(),
            dir.path(),
            &dir.path().join("o.jpg"),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("not a JPEG"), "{error}");
    }

    #[test]
    fn a_tile_of_the_wrong_size_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        let image = RgbImage::from_pixel(64, 64, image::Rgb([1, 2, 3]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode(image.as_raw(), 64, 64, image::ExtendedColorType::Rgb8)
            .unwrap();
        fetcher.insert_prefix(&format!("{URL}/19/"), jpeg);
        let error = download(
            &fetcher,
            Crs::Utm33,
            &area(),
            dir.path(),
            &dir.path().join("o.jpg"),
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("64 × 64 pixels instead of 256 × 256"),
            "{error}"
        );
    }
}
