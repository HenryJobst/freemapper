// SPDX-License-Identifier: AGPL-3.0-or-later

//! The orthophoto of Lantmäteriet (Ortofoto Nedladdning, ADR 0254): cloud-optimised GeoTIFFs of
//! 2.5 km (5 km for older flights) in EPSG:3006, so EPSG:25833 in the plane, with three or four
//! 8-bit samples (red, green, blue and infrared) in Deflate blocks, found through the STAC API of
//! the image products. Only the blocks under the map area are read. The newest flight comes
//! first; older ones fill what it leaves out.

use std::path::Path;

use crate::account;
use crate::stac_terrain::degrees;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, write_inside};
use freemapper_georef::crs::BoundingBox;
use freemapper_sources::raster::GridSpec;
use freemapper_sources::stac::{self, StacItem};
use freemapper_sources::tiff_range::{TiledTiff, read_colour_blocks, read_colour_layout};
use image::RgbImage;

/// The product a person orders for the download, named when the server refuses it.
pub(crate) const ORDER: &str = "Ortofoto Nedladdning";

/// The cell of the image written, metres.
const PIXEL_M: f64 = 0.2;

/// Above this area the first overview is read (about 0.32 m): the full images are about 107 MB
/// per km², the first overview a quarter of it.
const FULL_RESOLUTION_MAX_KM2: f64 = 3.0;

/// The coarsest flight taken, metres a pixel.
const COARSEST_M: f64 = 0.5;

/// The blocks read and held at once.
const BLOCKS_AT_ONCE: usize = 16;

/// The most tiles one image is put together from.
const MAX_TILES: usize = 200;

const JPEG_QUALITY: u8 = 90;

/// The overview read for `bbox`: 0 is the image itself.
fn level_for(bbox: &BoundingBox) -> u32 {
    u32::from(bbox.width() * bbox.height() / 1e6 > FULL_RESOLUTION_MAX_KM2)
}

/// Megabytes to download for `bbox`, about.
pub(crate) fn megabytes(bbox: &BoundingBox) -> f64 {
    let per_km2 = if level_for(bbox) == 0 { 110.0 } else { 28.0 };
    (bbox.width() * bbox.height() / 1e6 * per_km2).max(0.1)
}

/// One flight's image of one square.
pub(crate) struct Tile {
    url: String,
    /// `YYYY-MM-DD`; empty when the catalogue names none.
    date: String,
    bounds: Option<BoundingBox>,
}

fn tile_of(item: &StacItem) -> Option<Tile> {
    let properties = &item.properties;
    // Colour images only: the catalogue also lists infrared and grey ones, and surface models
    // made from the photos.
    let colour = matches!(properties["spektraltyp"].as_str(), Some("rgb" | "rgbi"));
    let fine = properties["upplosning"]
        .as_f64()
        .is_some_and(|m| m <= COARSEST_M);
    if !colour || !fine || item.collection.contains("dsm") {
        return None;
    }
    Some(Tile {
        url: item.assets.get("data")?.href.clone(),
        date: item
            .datetime
            .as_deref()
            .and_then(|d| d.get(..10))
            .unwrap_or_default()
            .to_string(),
        bounds: item
            .bbox_proj
            .map(|[min_e, min_n, max_e, max_n]| BoundingBox {
                min_e,
                min_n,
                max_e,
                max_n,
            }),
    })
}

/// The colour images under `bbox` (EPSG:25833), the newest first.
pub(crate) fn find(
    fetcher: &dyn Fetcher,
    stac_bild: &str,
    bbox: &BoundingBox,
) -> Result<Vec<Tile>, FetchError> {
    let wgs84 = degrees(bbox).ok_or_else(|| FetchError::Http {
        url: stac_bild.to_string(),
        message: "the map area lies outside the coordinate system of Sweden".to_string(),
    })?;
    let mut tiles: Vec<Tile> = stac::search_all(fetcher, stac_bild, wgs84, 200)?
        .iter()
        .filter_map(tile_of)
        .collect();
    tiles.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.url.cmp(&b.url)));
    Ok(tiles)
}

/// The date of the newest image that holds the middle of `bbox`.
pub(crate) fn flight_date(tiles: &[Tile], bbox: &BoundingBox) -> Option<String> {
    let (e, n) = (
        (bbox.min_e + bbox.max_e) / 2.0,
        (bbox.min_n + bbox.max_n) / 2.0,
    );
    tiles
        .iter()
        .find(|t| {
            t.bounds
                .is_none_or(|b| e >= b.min_e && e <= b.max_e && n >= b.min_n && n <= b.max_n)
        })
        .map(|t| t.date.clone())
        .filter(|d| !d.is_empty())
}

/// The columns and rows of `grid` whose cell centres lie in `area`, as half-open ranges.
fn window(grid: &GridSpec, area: &BoundingBox) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
    let index = |metres: f64, cells: u32| {
        ((metres / grid.pixel_size - 0.5).ceil().max(0.0) as u32).min(cells)
    };
    (
        index(area.min_e - grid.west, grid.width)..index(area.max_e - grid.west, grid.width),
        index(grid.north - area.max_n, grid.height)..index(grid.north - area.min_n, grid.height),
    )
}

/// The image being put together.
struct Canvas {
    grid: GridSpec,
    image: RgbImage,
    filled: Vec<bool>,
    missing: usize,
}

impl Canvas {
    fn new(grid: GridSpec) -> Self {
        let cells = grid.width as usize * grid.height as usize;
        Self {
            image: RgbImage::new(grid.width, grid.height),
            filled: vec![false; cells],
            missing: cells,
            grid,
        }
    }

    /// Whether a cell whose centre lies in `area` still has no colour.
    fn wants(&self, area: &BoundingBox) -> bool {
        let (columns, mut rows) = window(&self.grid, area);
        rows.any(|y| {
            columns
                .clone()
                .any(|x| !self.filled[(y * self.grid.width + x) as usize])
        })
    }

    /// Fills the empty cells that lie in the block at `area` of an image with cells of `pixel`
    /// metres and `block_width` x `block_height` pixels, from its colours `rgb`. Black is what the
    /// source writes where it has no photo, and stays empty.
    fn paint(
        &mut self,
        area: &BoundingBox,
        pixel: f64,
        (block_width, block_height): (u32, u32),
        rgb: &[u8],
    ) {
        let at = |x: i64, y: i64| -> [u8; 3] {
            let x = x.clamp(0, i64::from(block_width) - 1) as usize;
            let y = y.clamp(0, i64::from(block_height) - 1) as usize;
            let i = (y * block_width as usize + x) * 3;
            [rgb[i], rgb[i + 1], rgb[i + 2]]
        };
        let west = area.min_e;
        let north = area.max_n;
        let (columns, rows) = window(&self.grid, area);
        for y in rows {
            let n = self.grid.north - (f64::from(y) + 0.5) * self.grid.pixel_size;
            let source_y = (north - n) / pixel - 0.5;
            for x in columns.clone() {
                let cell = (y * self.grid.width + x) as usize;
                if self.filled[cell] {
                    continue;
                }
                let e = self.grid.west + (f64::from(x) + 0.5) * self.grid.pixel_size;
                let source_x = (e - west) / pixel - 0.5;
                let nearest = at(source_x.round() as i64, source_y.round() as i64);
                if nearest == [0; 3] {
                    continue;
                }
                // Bilinear between the four pixels around the position, unless one of them has
                // no photo and would darken the edge.
                let (x0, y0) = (source_x.floor(), source_y.floor());
                let (tx, ty) = (source_x - x0, source_y - y0);
                let (x0, y0) = (x0 as i64, y0 as i64);
                let around = [
                    (at(x0, y0), (1.0 - tx) * (1.0 - ty)),
                    (at(x0 + 1, y0), tx * (1.0 - ty)),
                    (at(x0, y0 + 1), (1.0 - tx) * ty),
                    (at(x0 + 1, y0 + 1), tx * ty),
                ];
                let colour = if around.iter().any(|(c, _)| *c == [0; 3]) {
                    nearest
                } else {
                    std::array::from_fn(|i| {
                        around
                            .iter()
                            .map(|(c, w)| f64::from(c[i]) * w)
                            .sum::<f64>()
                            .round()
                            .clamp(0.0, 255.0) as u8
                    })
                };
                self.image.put_pixel(x, y, image::Rgb(colour));
                self.filled[cell] = true;
                self.missing -= 1;
            }
        }
    }
}

/// The square of block `index` of `layout`.
fn block_bounds(layout: &TiledTiff, index: usize) -> BoundingBox {
    let grid = layout.grid();
    let across = layout.blocks_across() as usize;
    let (bx, by) = ((index % across) as f64, (index / across) as f64);
    let width = f64::from(layout.block_width) * grid.pixel_size;
    let height = f64::from(layout.block_height) * grid.pixel_size;
    let min_e = grid.west + bx * width;
    let max_n = grid.north - by * height;
    BoundingBox {
        min_e,
        min_n: max_n - height,
        max_e: min_e + width,
        max_n,
    }
}

/// Reads one image into `canvas`.
fn read_tile(
    fetcher: &dyn Fetcher,
    tile: &Tile,
    level: u32,
    bbox: &BoundingBox,
    canvas: &mut Canvas,
) -> Result<(), FetchError> {
    let url = &tile.url;
    let refused = |e| account::refusal(url, ORDER, e);
    let layout = read_colour_layout(fetcher, url, level)
        .map_err(refused)?
        .map_err(|why| FetchError::Http {
            url: url.clone(),
            message: format!("not an orthophoto freemapper can read: {why}"),
        })?;
    let size = (layout.block_width, layout.block_height);
    let pixel = layout.grid().pixel_size;
    let bounds = layout.grid().bounds();
    // The last blocks of an image reach past it; what is there is padding, not photo.
    let inside = |b: BoundingBox| BoundingBox {
        min_e: b.min_e,
        min_n: b.min_n.max(bounds.min_n),
        max_e: b.max_e.min(bounds.max_e),
        max_n: b.max_n,
    };
    let blocks: Vec<usize> = layout
        .blocks_under(bbox)
        .into_iter()
        .filter(|&i| canvas.wants(&inside(block_bounds(&layout, i))))
        .collect();
    for some in blocks.chunks(BLOCKS_AT_ONCE) {
        for (index, rgb) in read_colour_blocks(fetcher, url, &layout, some).map_err(refused)? {
            let full = block_bounds(&layout, index);
            let cut = inside(full);
            // The west and north edges stay those of the block, so that `paint` finds its pixels.
            canvas.paint(&cut, pixel, size, &rgb);
        }
    }
    Ok(())
}

/// The orthophoto of `bbox` as `out` (JPEG, 0.2 m) with its world file, from `tiles`.
pub(crate) fn download(
    fetcher: &dyn Fetcher,
    tiles: &[Tile],
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<(), FetchError> {
    let mut canvas = Canvas::new(GridSpec::covering(bbox, PIXEL_M));
    let level = level_for(bbox);
    let under = |t: &&Tile| t.bounds.is_none_or(|b| canvas_overlaps(&b, bbox));
    let wanted: Vec<&Tile> = tiles.iter().filter(under).take(MAX_TILES).collect();
    for tile in wanted {
        if canvas.missing == 0 {
            break;
        }
        if tile.bounds.is_none_or(|b| canvas.wants(&b)) {
            read_tile(fetcher, tile, level, bbox, &mut canvas)?;
        }
    }
    if canvas.missing == canvas.filled.len() {
        return Err(FetchError::Http {
            url: tiles.first().map(|t| t.url.clone()).unwrap_or_default(),
            message: "no orthophoto of Lantmäteriet shows the map area".to_string(),
        });
    }
    let failed = |e: image::ImageError| FetchError::Io(out.to_path_buf(), std::io::Error::other(e));
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            canvas.image.as_raw(),
            canvas.image.width(),
            canvas.image.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(failed)?;
    write_inside(root, out, &jpeg)?;
    write_inside(
        root,
        &out.with_extension("jgw"),
        canvas.grid.world_file().as_bytes(),
    )?;
    Ok(())
}

/// Whether the two boxes share ground.
fn canvas_overlaps(a: &BoundingBox, b: &BoundingBox) -> bool {
    a.min_e < b.max_e && a.max_e > b.min_e && a.min_n < b.max_n && a.max_n > b.min_n
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::testing::tiled_colour_tiff;
    use serde_json::json;

    const STAC: &str = "https://stac.example.org/stac-bild/v1";

    /// An image of 40 x 40 m in cells of 0.5 m with its north-west corner at 385 000, 6 177 040;
    /// the western `dark` columns are black (no photo), the rest of `colour`.
    fn image(colour: [u8; 3], dark: u32) -> Vec<u8> {
        let grid = GridSpec {
            west: 385_000.0,
            north: 6_177_040.0,
            pixel_size: 0.5,
            width: 80,
            height: 80,
        };
        let pixels: Vec<u8> = (0..80u32 * 80)
            .flat_map(|i| {
                let [r, g, b] = if i % 80 < dark { [0; 3] } else { colour };
                [r, g, b, 99]
            })
            .collect();
        tiled_colour_tiff(&grid, 4, 32, &[(80, 80, pixels)])
    }

    fn item(name: &str, date: &str, spectrum: &str, collection: &str) -> serde_json::Value {
        json!({
            "id": name,
            "collection": collection,
            "properties": {
                "datetime": format!("{date}T08:00:00Z"),
                "spektraltyp": spectrum,
                "upplosning": 0.16,
                "proj:bbox": [385_000.0, 6_177_000.0, 385_040.0, 6_177_040.0]
            },
            "assets": { "data": { "href": format!("https://dl.example.org/{name}.tif") } }
        })
    }

    fn served(items: &[serde_json::Value]) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC}/search?bbox="),
            serde_json::to_vec(&json!({ "features": items, "links": [] })).unwrap(),
        );
        fetcher
    }

    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 385_000.0,
            min_n: 6_177_000.0,
            max_e: 385_040.0,
            max_n: 6_177_040.0,
        }
    }

    #[test]
    fn only_colour_photos_are_taken_the_newest_first() {
        let fetcher = served(&[
            item("old", "2019-06-01", "rgb", "orto-o2-2019"),
            item("infrared", "2025-05-31", "cir", "orto-o2-2025"),
            item("surface", "2025-05-31", "rgbi", "orto-dsm-cog"),
            item("new", "2025-05-31", "rgbi", "orto-o2-2025"),
        ]);
        let tiles = find(&fetcher, STAC, &area()).unwrap();
        let urls: Vec<&str> = tiles.iter().map(|t| t.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://dl.example.org/new.tif",
                "https://dl.example.org/old.tif"
            ]
        );
        assert_eq!(flight_date(&tiles, &area()).as_deref(), Some("2025-05-31"));
    }

    #[test]
    fn an_older_photo_fills_what_the_newest_leaves_black() {
        let fetcher = served(&[
            item("new", "2025-05-31", "rgbi", "orto-o2-2025"),
            item("old", "2019-06-01", "rgb", "orto-o2-2019"),
        ]);
        // The newest has no photo in its western half.
        fetcher.insert("https://dl.example.org/new.tif", image([200, 10, 10], 40));
        fetcher.insert("https://dl.example.org/old.tif", image([10, 200, 10], 0));
        let tiles = find(&fetcher, STAC, &area()).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let out = scratch.path().join("photo.jpg");
        download(&fetcher, &tiles, &area(), scratch.path(), &out).unwrap();
        let written = image::open(&out).unwrap().into_rgb8();
        assert_eq!(written.dimensions(), (200, 200));
        let close = |x: u32, y: u32, want: [u8; 3]| {
            let got = written.get_pixel(x, y).0;
            assert!(
                got.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 12),
                "({x}, {y}): {got:?} is not {want:?}"
            );
        };
        close(20, 100, [10, 200, 10]);
        close(180, 100, [200, 10, 10]);
        let world = std::fs::read_to_string(out.with_extension("jgw")).unwrap();
        assert!(world.starts_with("0.2"), "{world}");
    }

    #[test]
    fn a_photo_that_shows_nothing_of_the_area_is_an_error() {
        let fetcher = served(&[item("black", "2025-05-31", "rgbi", "orto-o2-2025")]);
        fetcher.insert("https://dl.example.org/black.tif", image([9, 9, 9], 80));
        let tiles = find(&fetcher, STAC, &area()).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let out = scratch.path().join("photo.jpg");
        let error = download(&fetcher, &tiles, &area(), scratch.path(), &out).unwrap_err();
        assert!(error.to_string().contains("no orthophoto"), "{error}");
        assert!(!out.exists());
    }

    #[test]
    fn a_large_area_reads_the_overview() {
        let square = |side: f64| BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: side,
            max_n: side,
        };
        assert_eq!(level_for(&square(1_700.0)), 0);
        // Three square kilometres are still read in full.
        let at_the_limit = BoundingBox {
            max_n: 3_000.0,
            ..square(1_000.0)
        };
        assert_eq!(level_for(&at_the_limit), 0);
        assert_eq!(level_for(&square(1_800.0)), 1);
        assert!((megabytes(&square(1_000.0)) - 110.0).abs() < 1e-9);
        assert!((megabytes(&square(2_000.0)) - 112.0).abs() < 1e-9);
    }

    fn bounds(min_e: f64, min_n: f64, max_e: f64, max_n: f64) -> BoundingBox {
        BoundingBox {
            min_e,
            min_n,
            max_e,
            max_n,
        }
    }

    fn tile(date: &str, held: BoundingBox) -> Tile {
        Tile {
            url: date.to_string(),
            date: date.to_string(),
            bounds: Some(held),
        }
    }

    #[test]
    fn the_window_counts_from_the_north_west_corner_of_the_grid() {
        let grid = GridSpec {
            west: 100.0,
            north: 200.0,
            pixel_size: 0.5,
            width: 20,
            height: 20,
        };
        let (columns, rows) = window(&grid, &bounds(102.0, 193.0, 105.0, 198.0));
        assert_eq!((columns, rows), (4..10, 4..14));
    }

    #[test]
    fn a_canvas_wants_an_area_as_long_as_one_of_its_cells_is_empty() {
        let grid = GridSpec {
            west: 0.0,
            north: 3.0,
            pixel_size: 1.0,
            width: 4,
            height: 3,
        };
        // Each cell in turn is the only empty one.
        for empty in 0..12 {
            let mut canvas = Canvas::new(grid);
            canvas.filled.fill(true);
            canvas.filled[empty] = false;
            for cell in 0..12 {
                let (e, n) = ((cell % 4) as f64, 3.0 - (cell / 4) as f64);
                let one = bounds(e, n - 1.0, e + 1.0, n);
                assert_eq!(canvas.wants(&one), cell == empty, "{cell} of {empty}");
            }
        }
    }

    /// A canvas of 16 x 16 cells of 2 m painted from a block of 4 x 4 pixels of 4 m that
    /// lies 8 m east and 8 m south of its corner. `colour` gives the pixel at a column and row.
    fn painted(colour: impl Fn(u8, u8) -> [u8; 3]) -> Canvas {
        let mut canvas = Canvas::new(GridSpec {
            west: 1000.0,
            north: 2024.0,
            pixel_size: 2.0,
            width: 16,
            height: 16,
        });
        let rgb: Vec<u8> = (0..4u8)
            .flat_map(|y| (0..4u8).map(move |x| (x, y)))
            .flat_map(|(x, y)| colour(x, y))
            .collect();
        canvas.paint(&bounds(1008.0, 2000.0, 1024.0, 2016.0), 4.0, (4, 4), &rgb);
        canvas
    }

    #[test]
    fn a_block_is_painted_bilinearly_at_its_place() {
        let canvas = painted(|x, y| [20 + 40 * x, 20 + 40 * y, 8]);
        // The position of a cell of 4..12 among the four pixel centres, cut at the edges.
        let source = |cell: u32| ((f64::from(cell) * 0.5) - 2.25).clamp(0.0, 3.0);
        for y in 0..16 {
            for x in 0..16 {
                let inside = (4..12).contains(&x) && (4..12).contains(&y);
                assert_eq!(canvas.filled[(y * 16 + x) as usize], inside, "({x}, {y})");
                let want = if inside {
                    let along = |cell| (20.0 + 40.0 * source(cell)) as u8;
                    [along(x), along(y), 8]
                } else {
                    [0; 3]
                };
                assert_eq!(canvas.image.get_pixel(x, y).0, want, "({x}, {y})");
            }
        }
        assert_eq!(canvas.missing, 256 - 64);
    }

    #[test]
    fn a_pixel_without_photo_stays_empty_and_does_not_darken_its_neighbours() {
        let canvas = painted(|x, y| if (x, y) == (1, 1) { [0; 3] } else { [90; 3] });
        // Cells 6 and 7 are nearest to the black pixel in both directions.
        for y in 4..12 {
            for x in 4..12 {
                let black = (6..8).contains(&x) && (6..8).contains(&y);
                let want = if black { [0; 3] } else { [90; 3] };
                assert_eq!(canvas.image.get_pixel(x, y).0, want, "({x}, {y})");
            }
        }
        assert_eq!(canvas.missing, 256 - 60);
    }

    #[test]
    fn a_block_lies_where_its_number_says() {
        let grid = GridSpec {
            west: 100.0,
            north: 200.0,
            pixel_size: 0.5,
            width: 12,
            height: 8,
        };
        let fetcher = MapFetcher::default();
        let file = tiled_colour_tiff(&grid, 3, 4, &[(12, 8, vec![1; 12 * 8 * 3])]);
        fetcher.insert("https://dl.example.org/blocks.tif", file);
        let layout = read_colour_layout(&fetcher, "https://dl.example.org/blocks.tif", 0)
            .unwrap()
            .unwrap();
        let block = block_bounds(&layout, 5);
        assert_eq!(
            (block.min_e, block.min_n, block.max_e, block.max_n),
            (104.0, 196.0, 106.0, 198.0)
        );
    }

    #[test]
    fn the_flight_date_is_that_of_a_tile_that_holds_the_middle() {
        // The middle is (50, 50); each of the first four misses it on one side.
        let tiles = [
            tile("2025-01-04", bounds(60.0, 0.0, 100.0, 100.0)),
            tile("2025-01-03", bounds(0.0, 0.0, 40.0, 100.0)),
            tile("2025-01-02", bounds(0.0, 60.0, 100.0, 100.0)),
            tile("2025-01-01", bounds(0.0, 0.0, 100.0, 40.0)),
            tile("2019-06-01", bounds(50.0, 50.0, 50.0, 50.0)),
        ];
        let middle = bounds(0.0, 0.0, 100.0, 100.0);
        assert_eq!(flight_date(&tiles, &middle).as_deref(), Some("2019-06-01"));
    }

    #[test]
    fn boxes_that_only_touch_share_no_ground() {
        let a = bounds(0.0, 0.0, 10.0, 10.0);
        assert!(canvas_overlaps(&a, &bounds(9.0, 9.0, 20.0, 20.0)));
        for apart in [
            bounds(10.0, 0.0, 20.0, 10.0),
            bounds(-10.0, 0.0, 0.0, 10.0),
            bounds(0.0, 10.0, 10.0, 20.0),
            bounds(0.0, -10.0, 10.0, 0.0),
        ] {
            assert!(!canvas_overlaps(&a, &apart), "{apart:?}");
        }
    }
}
