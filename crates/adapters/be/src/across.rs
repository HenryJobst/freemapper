// SPDX-License-Identifier: AGPL-3.0-or-later

//! A map area across the border of two regions (ADR 0284). Every region has services of its own,
//! so each region that the area touches is asked for the whole area, and the answers are put
//! together:
//!
//! - the terrain model: the services hold nothing outside their region (`NaN`), so the models
//!   fill each other's gaps;
//! - the orthophoto: each pixel comes from the image of the region it lies in, read on a grid of
//!   5 m cells, so the seam can be off the border by 2.5 m;
//! - no surface model: only Flanders has one, so the nDSM would stop at the border.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::wms::{ORTHOPHOTO_PIXEL_M, OrthophotoSource};

use crate::flanders::{self, Model};
use crate::lambert_ortho::{refused, write_mosaic};
use crate::rasters::{FLANDERS_WMS, Regions, Territory};
use crate::{brussels, wallonia, walloon_terrain};

/// The name of the terrain model of a map across regions, as the log and the record name it.
pub const TERRAIN_LABEL: &str = "terrain model (DHMV II, UrbIS, SPW)";

/// The source of that model as the record names it.
pub const TERRAIN_SOURCE: &str = "DHMV II, UrbIS, SPW";

/// The side of the cells in which the region of a pixel is looked up, in metres.
const CELL_M: f64 = 5.0;

/// The step, in pixels of the 1 m grid, at which the Walloon share without a height is counted.
const SHARE_STEP: u32 = 5;

/// The region of each cell of `grid`, as an index into `order` (a position outside the country
/// takes the first). Returns the cells row by row and the number of cells in a row.
pub(crate) fn cells(regions: &Regions, grid: &GridSpec, order: &[Territory]) -> (Vec<u8>, u32) {
    let size = |pixels: u32| (f64::from(pixels) * grid.pixel_size / CELL_M).ceil() as u32;
    let (cols, rows) = (size(grid.width), size(grid.height));
    let mut out = Vec::with_capacity(cols as usize * rows as usize);
    for row in 0..rows {
        for col in 0..cols {
            let easting = grid.west + (f64::from(col) + 0.5) * CELL_M;
            let northing = grid.north - (f64::from(row) + 0.5) * CELL_M;
            let index = regions
                .at(easting, northing)
                .and_then(|r| order.iter().position(|o| *o == r))
                .unwrap_or(0);
            out.push(index as u8);
        }
    }
    (out, cols)
}

/// The share of the Walloon cells of `model` (read every [`SHARE_STEP`]th cell) that hold no height,
/// when it is more than the files of Wallonia may leave.
fn walloon_gap(regions: &Regions, model: &Raster<f32>) -> Option<f64> {
    let grid = model.grid;
    let (mut walloon, mut missing) = (0_u32, 0_u32);
    for y in (0..grid.height).step_by(SHARE_STEP as usize) {
        for x in (0..grid.width).step_by(SHARE_STEP as usize) {
            let easting = grid.west + f64::from(x) + 0.5;
            let northing = grid.north - f64::from(y) - 0.5;
            if regions.at(easting, northing) == Some(Territory::Wallonia) {
                walloon += 1;
                missing += u32::from(model.get(x, y).is_nan());
            }
        }
    }
    let share = f64::from(missing) / f64::from(walloon.max(1));
    (share > walloon_terrain::MAX_MISSING).then_some(share)
}

/// The terrain model over `bbox` (the CRS `crs` of the map) on the 1 m grid of the area, read from
/// each region in `touched` and put together. The Walloon files are those in `folder`; they must
/// cover the Walloon part of the area as they must for a map in Wallonia alone.
pub fn terrain(
    fetcher: &dyn Fetcher,
    regions: &Regions,
    touched: &[Territory],
    (bbox, crs): (&BoundingBox, Crs),
    folder: &Path,
) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut all = Raster::filled(grid, f32::NAN);
    for region in touched {
        let part = match region {
            Territory::Flanders => flanders::read_model(fetcher, Model::Dtm, bbox, crs)?,
            Territory::Brussels => brussels::read_terrain(fetcher, bbox, crs)?,
            Territory::Wallonia => walloon_terrain::read_files(folder, bbox, crs)?,
        };
        for (cell, z) in all.data.iter_mut().zip(&part.data) {
            if cell.is_nan() {
                *cell = *z;
            }
        }
    }
    if touched.contains(&Territory::Wallonia)
        && let Some(share) = walloon_gap(regions, &all)
    {
        return Err(walloon_terrain::incomplete(folder, bbox, crs, share));
    }
    Ok(all)
}

/// The orthophoto of `bbox` as the JPEG `out` with its world file: each region in `touched` writes
/// its image of the whole area next to it, and each pixel is taken from the image of its region.
pub fn orthophoto(
    fetcher: &dyn Fetcher,
    regions: &Regions,
    touched: &[Territory],
    (bbox, crs): (&BoundingBox, Crs),
    (root, out): (&Path, &Path),
) -> Result<(), FetchError> {
    let grid = GridSpec::covering(bbox, ORTHOPHOTO_PIXEL_M);
    let (cells, cols) = cells(regions, &grid, touched);
    let mut mosaic = image::RgbImage::from_pixel(grid.width, grid.height, image::Rgb([255; 3]));
    for (index, region) in touched.iter().enumerate() {
        let part = out.with_file_name(format!("orthophoto-part-{index}.jpg"));
        let written = match region {
            Territory::Flanders => freemapper_sources::wms::fetch_orthophoto_from(
                fetcher,
                &OrthophotoSource::Wms(FLANDERS_WMS),
                bbox,
                root,
                &part,
            ),
            Territory::Brussels => brussels::fetch_orthophoto(fetcher, bbox, crs, root, &part),
            Territory::Wallonia => wallonia::fetch_orthophoto(fetcher, bbox, crs, root, &part),
        };
        let image = written.and_then(|()| {
            image::open(&part)
                .map(image::DynamicImage::into_rgb8)
                .map_err(|e| refused(region.label(), e.to_string()))
        });
        // The part is a scratch file of this run, whatever came of it.
        let _ = std::fs::remove_file(&part);
        let _ = std::fs::remove_file(part.with_extension("jgw"));
        let image = image?;
        if (image.width(), image.height()) != (grid.width, grid.height) {
            return Err(refused(
                region.label(),
                format!(
                    "the orthophoto has {} × {} pixels instead of {} × {}",
                    image.width(),
                    image.height(),
                    grid.width,
                    grid.height
                ),
            ));
        }
        for y in 0..grid.height {
            let row = (f64::from(y) * ORTHOPHOTO_PIXEL_M / CELL_M) as u32;
            for x in 0..grid.width {
                let col = (f64::from(x) * ORTHOPHOTO_PIXEL_M / CELL_M) as u32;
                if cells[(row * cols + col) as usize] as usize == index {
                    mosaic.put_pixel(x, y, *image.get_pixel(x, y));
                }
            }
        }
    }
    write_mosaic(&mosaic, &grid, (root, out), "Belgium")
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo_types::{MultiPolygon, Rect};

    fn rect(min: (f64, f64), max: (f64, f64)) -> MultiPolygon<f64> {
        MultiPolygon::new(vec![Rect::new(min, max).to_polygon()])
    }

    /// A country of 200 m × 200 m: Flanders is the north half, Brussels the south-east quarter and
    /// Wallonia the south-west quarter.
    fn regions() -> Regions {
        Regions::new(
            rect((0.0, 0.0), (200.0, 200.0)),
            rect((0.0, 100.0), (200.0, 200.0)),
            rect((100.0, 0.0), (200.0, 100.0)),
        )
    }

    const ALL: [Territory; 3] = [
        Territory::Flanders,
        Territory::Brussels,
        Territory::Wallonia,
    ];

    #[test]
    fn every_cell_of_the_grid_has_the_region_it_lies_in() {
        let grid = GridSpec {
            west: 0.0,
            north: 200.0,
            pixel_size: 2.0,
            width: 100,
            height: 60,
        };
        // 200 m × 120 m in cells of 5 m: 40 columns and 24 rows, from the north-west corner.
        let (cells, cols) = cells(&regions(), &grid, &ALL);
        assert_eq!((cols, cells.len()), (40, 40 * 24));
        let at = |row: usize, col: usize| cells[row * 40 + col];
        assert_eq!(at(0, 0), 0, "north-west");
        assert_eq!(at(0, 39), 0, "north-east");
        // The north edge of the south half lies at 100 m: 100 m below the top, row 20.
        assert_eq!(at(19, 39), 0);
        assert_eq!(at(20, 39), 1, "south-east");
        assert_eq!(at(20, 19), 2, "south-west");
        assert_eq!(at(23, 20), 1);
        assert_eq!(at(23, 19), 2);
    }

    #[test]
    fn a_cell_outside_the_country_takes_the_first_region() {
        let grid = GridSpec {
            west: 150.0,
            north: 250.0,
            pixel_size: 5.0,
            width: 20,
            height: 20,
        };
        // The area lies 50 m beyond the north edge of the country, and half of it beyond the east edge.
        let (cells, cols) = cells(
            &regions(),
            &grid,
            &[Territory::Brussels, Territory::Flanders],
        );
        assert_eq!(cols, 20);
        assert_eq!(cells[0], 0, "abroad is the first region of the list");
        assert_eq!(cells[10 * 20], 1, "Flanders, in the list second");
        assert_eq!(cells[10 * 20 + 19], 0, "beyond the east edge");
    }

    /// A model of the area of the country with a height everywhere but in `holes`.
    fn model(holes: impl Fn(u32, u32) -> bool) -> Raster<f32> {
        let grid = GridSpec {
            west: 0.0,
            north: 200.0,
            pixel_size: 1.0,
            width: 200,
            height: 200,
        };
        let mut raster = Raster::filled(grid, 10.0_f32);
        for y in 0..200 {
            for x in 0..200 {
                if holes(x, y) {
                    raster.set(x, y, f32::NAN);
                }
            }
        }
        raster
    }

    #[test]
    fn only_the_walloon_cells_count_for_the_gap() {
        let regions = regions();
        // Nothing missing, and everything missing outside Wallonia (x 0 to 100, y 100 to 200 rows).
        assert_eq!(walloon_gap(&regions, &model(|_, _| false)), None);
        assert_eq!(
            walloon_gap(&regions, &model(|x, y| y < 100 || x >= 100)),
            None
        );
        // Everything missing in Wallonia.
        let gap = walloon_gap(&regions, &model(|x, y| y >= 100 && x < 100)).unwrap();
        assert!((gap - 1.0).abs() < 1e-9, "{gap}");
        // The west half of Wallonia missing.
        let gap = walloon_gap(&regions, &model(|x, y| y >= 100 && x < 50)).unwrap();
        assert!((gap - 0.5).abs() < 1e-9, "{gap}");
    }

    #[test]
    fn a_hundredth_of_the_walloon_cells_without_a_height_is_still_enough() {
        let regions = regions();
        // The cells read are every fifth in both directions: 20 × 20 of them in Wallonia. Four of
        // them make exactly a hundredth.
        // Holes on the first row of Wallonia, at every fifth column.
        let holes = |count: u32| move |x: u32, y: u32| y == 100 && x < 5 * count;
        assert_eq!(walloon_gap(&regions, &model(holes(4))), None);
        let gap = walloon_gap(&regions, &model(holes(5))).unwrap();
        assert!((gap - 0.0125).abs() < 1e-9, "{gap}");
    }
}
