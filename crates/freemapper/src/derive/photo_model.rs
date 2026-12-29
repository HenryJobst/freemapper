// SPDX-License-Identifier: AGPL-3.0-or-later

//! The photo model: the IGN's FLAIR land cover network (ONNX), which estimates wood, open land
//! and vineyards from an orthophoto at 0.2 m per pixel. `scripts/photo-model.py` makes its file.

use std::path::Path;
use std::sync::Arc;

use image::{GrayImage, RgbImage};
use tract_onnx::prelude::*;

use super::DeriveError;
use crate::crs::BoundingBox;
use crate::note::{Note, note};
use crate::raster::{GridSpec, Raster};

/// Side of the square the model reads; the outer [`MARGIN`] of its answer is thrown away.
const TILE: u32 = 512;
const MARGIN: u32 = 64;
/// Step between tiles: each tile gives its inner [`STEP`] square.
const STEP: u32 = TILE - 2 * MARGIN;
/// Channels of the output.
const CHANNELS: usize = 19;
/// Normalisation of red, green and blue the weights were trained with.
const MEAN: [f32; 3] = [105.08, 110.87, 101.82];
const STD: [f32; 3] = [52.17, 45.38, 44.00];
/// A class counts where the probabilities of its channels add up to this.
const THRESHOLD: f32 = 0.6;
/// A progress line comes after this many tiles.
const TILES_PER_NOTE: u32 = 25;

/// What the model is asked about; its value is the pixel in the result of [`PhotoModel::classify`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoClass {
    Wood = 1,
    Open = 2,
    Vineyard = 3,
}

impl PhotoClass {
    const ALL: [PhotoClass; 3] = [PhotoClass::Wood, PhotoClass::Open, PhotoClass::Vineyard];

    /// The output channels of the model that make up the class (0-based).
    fn channels(self) -> &'static [usize] {
        match self {
            PhotoClass::Wood => &[5, 6, 7],
            PhotoClass::Open => &[9, 10, 11],
            PhotoClass::Vineyard => &[8],
        }
    }
}

/// The loaded photo model.
pub struct PhotoModel {
    plan: Arc<TypedRunnableModel>,
}

impl PhotoModel {
    /// Reads the ONNX file at `path`.
    pub fn load(path: &Path) -> Result<Self, DeriveError> {
        let side = TILE as usize;
        let plan = tract_onnx::onnx()
            .model_for_path(path)
            .and_then(|m| m.with_input_fact(0, f32::fact([1, 3, side, side]).into()))
            .and_then(|m| m.into_optimized())
            .and_then(|m| m.into_runnable())
            .map_err(model_error)?;
        Ok(Self { plan })
    }

    /// The class of every pixel of `photo` (0.2 m per pixel): 0 nothing, else a [`PhotoClass`].
    /// Pixels without data (white or black) stay 0. `cancelled` is asked before every tile.
    pub fn classify(
        &self,
        photo: &RgbImage,
        progress: &mut dyn FnMut(Note),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<GrayImage, DeriveError> {
        let mut cover = GrayImage::new(photo.width(), photo.height());
        self.classify_pixels(
            photo.dimensions(),
            &|x, y| photo.get_pixel(x, y).0,
            &mut |x, y, class| cover.put_pixel(x, y, image::Luma([class])),
            progress,
            cancelled,
        )?;
        Ok(cover)
    }

    /// [`PhotoModel::classify`] for a picture that is read pixel by pixel and whose classes go
    /// pixel by pixel to `put`, so neither has to be held whole. `put` is not asked for pixels
    /// without data.
    fn classify_pixels(
        &self,
        (width, height): (u32, u32),
        pixel: &dyn Fn(u32, u32) -> [u8; 3],
        put: &mut dyn FnMut(u32, u32, u8),
        progress: &mut dyn FnMut(Note),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(), DeriveError> {
        let total = width.div_ceil(STEP) * height.div_ceil(STEP);
        let mut done = 0;
        for top in (0..height).step_by(STEP as usize) {
            for left in (0..width).step_by(STEP as usize) {
                if cancelled() {
                    return Err(DeriveError::Cancelled);
                }
                self.classify_tile((width, height), pixel, (left, top), put)?;
                done += 1;
                if done % TILES_PER_NOTE == 0 || done == total {
                    progress(note!(
                        "progress-photo-tiles",
                        done = done.to_string(),
                        total = total.to_string()
                    ));
                }
            }
        }
        Ok(())
    }

    /// Classifies the [`STEP`] square at `left`, `top` from one tile around it.
    fn classify_tile(
        &self,
        (width, height): (u32, u32),
        pixel: &dyn Fn(u32, u32) -> [u8; 3],
        (left, top): (u32, u32),
        put: &mut dyn FnMut(u32, u32, u8),
    ) -> Result<(), DeriveError> {
        let side = TILE as usize;
        let at = |start: u32, offset: usize, len: u32| {
            reflect(i64::from(start) + offset as i64 - i64::from(MARGIN), len)
        };
        // Read once per place: a pixel of a resampled photo costs a few reads of the source.
        let colours: Vec<[u8; 3]> = (0..side * side)
            .map(|i| pixel(at(left, i % side, width), at(top, i / side, height)))
            .collect();
        let input: Tensor =
            tract_ndarray::Array4::from_shape_fn((1, 3, side, side), |(_, c, y, x)| {
                (f32::from(colours[y * side + x][c]) - MEAN[c]) / STD[c]
            })
            .into();
        let output = self.plan.run(tvec!(input.into())).map_err(model_error)?;
        let scores = output[0]
            .to_plain_array_view::<f32>()
            .map_err(model_error)?;
        if scores.shape() != [1, CHANNELS, side, side] {
            return Err(DeriveError::Model(format!(
                "unexpected output shape {:?}",
                scores.shape()
            )));
        }
        for y in top..height.min(top + STEP) {
            for x in left..width.min(left + STEP) {
                let (tx, ty) = ((x - left + MARGIN) as usize, (y - top + MARGIN) as usize);
                let colour = colours[ty * side + tx];
                if colour.iter().all(|&v| v >= 252) || colour.iter().all(|&v| v <= 3) {
                    continue;
                }
                let logits: [f32; CHANNELS] = std::array::from_fn(|c| scores[[0, c, ty, tx]]);
                put(x, y, class_of(&logits));
            }
        }
        Ok(())
    }
}

/// Side of a pixel the model reads, in metres.
const MODEL_PIXEL_M: f64 = 0.2;
/// Side of a cell of the class raster in metres.
pub(crate) const COVER_CELL_M: f64 = 2.0;
/// Pixels of the model along one side of a cell.
const PIXELS_PER_CELL: u32 = 10;

/// The class of every cell of [`COVER_CELL_M`] over `bbox`: what most of its pixels of 0.2 m
/// show, 0 (nothing) included; a tie goes to the lower value. `photo` lies on `grid` and is read
/// at 0.2 m, so the photo is the only large thing in memory.
pub(crate) fn photo_cover(
    model: &PhotoModel,
    photo: &RgbImage,
    grid: &GridSpec,
    bbox: &BoundingBox,
    progress: &mut dyn FnMut(Note),
    cancelled: &dyn Fn() -> bool,
) -> Result<Raster<f32>, DeriveError> {
    let cells = GridSpec::covering(bbox, COVER_CELL_M);
    // The pixels of each cell that show wood, open land and vineyard.
    let mut counts = vec![[0_u8; 3]; cells.width as usize * cells.height as usize];
    model.classify_pixels(
        (
            cells.width * PIXELS_PER_CELL,
            cells.height * PIXELS_PER_CELL,
        ),
        &|x, y| {
            let east = cells.west + f64::from(x) * MODEL_PIXEL_M;
            let north = cells.north - f64::from(y) * MODEL_PIXEL_M;
            resampled(photo, grid, east, north)
        },
        &mut |x, y, class| {
            if class > 0 {
                let cell = (y / PIXELS_PER_CELL * cells.width + x / PIXELS_PER_CELL) as usize;
                counts[cell][usize::from(class - 1)] += 1;
            }
        },
        progress,
        cancelled,
    )?;
    let data = counts
        .into_iter()
        .map(|count| {
            let all = PIXELS_PER_CELL * PIXELS_PER_CELL;
            let nothing = all - count.iter().map(|&n| u32::from(n)).sum::<u32>();
            let mut best = (0_u8, nothing);
            for (class, n) in (1..).zip(count) {
                if u32::from(n) > best.1 {
                    best = (class, u32::from(n));
                }
            }
            f32::from(best.0)
        })
        .collect();
    Ok(Raster { grid: cells, data })
}

/// The colour of the model's pixel whose north-west corner is at `east`, `north`: white (no
/// data) with its centre outside the photo, else the mean of bilinear samples, one for a photo
/// of 0.2 m or coarser and up to 4 × 4 for a finer one.
fn resampled(photo: &RgbImage, grid: &GridSpec, east: f64, north: f64) -> [u8; 3] {
    // Position in pixels of the photo, from its north-west corner.
    let u = |part: f64| (east + part * MODEL_PIXEL_M - grid.west) / grid.pixel_size;
    let v = |part: f64| (grid.north - north + part * MODEL_PIXEL_M) / grid.pixel_size;
    let inside = |at: f64, len: u32| at >= 0.0 && at < f64::from(len);
    if !inside(u(0.5), photo.width()) || !inside(v(0.5), photo.height()) {
        return [255; 3];
    }
    let n = (MODEL_PIXEL_M / grid.pixel_size - 1e-6)
        .ceil()
        .clamp(1.0, 4.0) as u32;
    let mut sum = [0.0_f64; 3];
    for j in 0..n {
        for i in 0..n {
            // Beyond the last pixel `get_pixel` below reads the last one again.
            let x = (u((f64::from(i) + 0.5) / f64::from(n)) - 0.5).max(0.0);
            let y = (v((f64::from(j) + 0.5) / f64::from(n)) - 0.5).max(0.0);
            let (left, top) = (x as u32, y as u32);
            let (fx, fy) = (x - f64::from(left), y - f64::from(top));
            for (dx, dy, weight) in [
                (0, 0, (1.0 - fx) * (1.0 - fy)),
                (1, 0, fx * (1.0 - fy)),
                (0, 1, (1.0 - fx) * fy),
                (1, 1, fx * fy),
            ] {
                let pixel = photo.get_pixel(
                    (left + dx).min(photo.width() - 1),
                    (top + dy).min(photo.height() - 1),
                );
                for (sum, &value) in sum.iter_mut().zip(&pixel.0) {
                    *sum += weight * f64::from(value);
                }
            }
        }
    }
    sum.map(|value| (value / f64::from(n * n)).round() as u8)
}

/// The value of the class whose channels hold at least [`THRESHOLD`] of the softmax, else 0.
fn class_of(logits: &[f32; CHANNELS]) -> u8 {
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exp = logits.map(|l| (l - max).exp());
    let sum: f32 = exp.iter().sum();
    PhotoClass::ALL
        .into_iter()
        .find(|class| class.channels().iter().map(|&c| exp[c]).sum::<f32>() >= THRESHOLD * sum)
        .map_or(0, |class| class as u8)
}

/// `index` mirrored at the edges of `0..len`, without repeating the edge pixel.
fn reflect(index: i64, len: u32) -> u32 {
    if len <= 1 {
        return 0;
    }
    let period = 2 * (i64::from(len) - 1);
    let i = index.rem_euclid(period);
    i.min(period - i) as u32
}

fn model_error(error: impl std::fmt::Display) -> DeriveError {
    DeriveError::Model(format!("{error:#}"))
}

#[cfg(test)]
mod tests {
    use image::{Rgb, RgbImage};

    use super::PhotoModel;
    use crate::crs::BoundingBox;
    use crate::derive::DeriveError;
    use crate::raster::{GridSpec, Raster};

    fn tiny() -> PhotoModel {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/data/tiny-photo-model.onnx"
        );
        PhotoModel::load(path.as_ref()).unwrap()
    }

    fn classify(photo: &RgbImage) -> image::GrayImage {
        tiny().classify(photo, &mut |_| {}, &|| false).unwrap()
    }

    #[test]
    fn colours_become_their_classes() {
        let colours = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
        let photo = RgbImage::from_fn(600, 600, |x, _| Rgb(colours[x as usize / 200]));
        let cover = classify(&photo);
        assert_eq!(cover.dimensions(), (600, 600));
        for (x, _, class) in cover.enumerate_pixels() {
            assert_eq!(u32::from(class.0[0]), x / 200 + 1, "column {x}");
        }
    }

    #[test]
    fn an_unsure_pixel_stays_empty() {
        let photo = RgbImage::from_pixel(100, 80, Rgb([128, 128, 128]));
        assert!(classify(&photo).pixels().all(|p| p.0[0] == 0));
    }

    /// Every pixel of a pattern that changes on both axes, with a period no tile step divides,
    /// gets its own class: a tile put or read in the wrong place would show.
    #[test]
    fn a_picture_larger_than_one_tile_has_no_seam() {
        let colours = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
        let class = |x: u32, y: u32| (x / 7 + y / 11) % 3;
        for (width, height) in [(385, 385), (900, 500)] {
            let photo = RgbImage::from_fn(width, height, |x, y| Rgb(colours[class(x, y) as usize]));
            let cover = classify(&photo);
            assert_eq!(cover.dimensions(), (width, height));
            for (x, y, pixel) in cover.enumerate_pixels() {
                assert_eq!(u32::from(pixel.0[0]), class(x, y) + 1, "pixel {x}, {y}");
            }
        }
    }

    #[test]
    fn progress_comes_every_25_tiles_and_after_the_last() {
        // 26 tiles in one row.
        let photo = RgbImage::from_pixel(25 * super::STEP + 1, 1, Rgb([0, 255, 0]));
        let mut told = Vec::new();
        tiny()
            .classify(&photo, &mut |note| told.push(note.to_string()), &|| false)
            .unwrap();
        assert_eq!(
            told,
            ["photo model: tile 25 of 26", "photo model: tile 26 of 26"]
        );
    }

    #[test]
    fn white_no_data_stays_empty() {
        for level in [255, 252, 3, 0] {
            let photo = RgbImage::from_pixel(64, 64, Rgb([level; 3]));
            assert!(classify(&photo).pixels().all(|p| p.0[0] == 0), "{level}");
        }
        // One step further in the model does give a class, so the mask is what empties them.
        for level in [251, 4] {
            let photo = RgbImage::from_pixel(64, 64, Rgb([level; 3]));
            assert!(classify(&photo).pixels().all(|p| p.0[0] != 0), "{level}");
        }
    }

    #[test]
    fn a_stop_ends_between_tiles() {
        let photo = RgbImage::from_pixel(1000, 900, Rgb([0, 255, 0]));
        let asked = std::cell::Cell::new(0);
        let result = tiny().classify(&photo, &mut |_| {}, &|| {
            asked.set(asked.get() + 1);
            asked.get() > 2
        });
        assert!(matches!(result, Err(DeriveError::Cancelled)), "{result:?}");
        assert_eq!(asked.get(), 3);
    }

    #[test]
    fn a_file_that_is_no_model_is_refused() {
        let result = PhotoModel::load(env!("CARGO_MANIFEST_DIR").as_ref());
        assert!(matches!(result, Err(DeriveError::Model(_))));
    }

    /// A photo of `pixel_size` with its north-west corner at 1000, 2000.
    fn cover_of(photo: &RgbImage, pixel_size: f64, bbox: &BoundingBox) -> Raster<f32> {
        let grid = GridSpec {
            west: 1000.0,
            north: 2000.0,
            pixel_size,
            width: photo.width(),
            height: photo.height(),
        };
        super::photo_cover(&tiny(), photo, &grid, bbox, &mut |_| {}, &|| false).unwrap()
    }

    fn metres(width: f64, height: f64) -> BoundingBox {
        BoundingBox {
            min_e: 1000.0,
            min_n: 2000.0 - height,
            max_e: 1000.0 + width,
            max_n: 2000.0,
        }
    }

    /// The majority of the 100 pixels of a cell counts, nothing included; a tie leaves it empty.
    #[test]
    fn a_cell_takes_what_most_of_its_pixels_show() {
        // One cell each: 60 % red, 60 % grey (nothing), 50 % red and 50 % grey.
        let photo = RgbImage::from_fn(30, 10, |x, y| {
            let red = match x / 10 {
                0 => y < 6,
                1 => y < 4,
                _ => y < 5,
            };
            Rgb(if red { [255, 0, 0] } else { [128, 128, 128] })
        });
        let cover = cover_of(&photo, 0.2, &metres(6.0, 2.0));
        assert_eq!((cover.grid.pixel_size, cover.grid.width), (2.0, 3));
        assert_eq!(cover.data, [1.0, 0.0, 0.0]);
    }

    /// The photo begins 4 m west and 2 m north of the box; the classes change from west to east
    /// and from north to south.
    #[test]
    fn the_cells_lie_where_the_photo_shows_them() {
        let colours = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
        let grid = GridSpec {
            west: 996.0,
            north: 2002.0,
            pixel_size: 0.2,
            width: 50,
            height: 50,
        };
        let photo = RgbImage::from_fn(grid.width, grid.height, |x, y| {
            // The centre of the pixel from the north-west corner of the box.
            let east = (f64::from(x) + 0.5) * 0.2 - 4.0;
            let south = (f64::from(y) + 0.5) * 0.2 - 2.0;
            if !(0.0..4.0).contains(&east) || !(0.0..6.0).contains(&south) {
                return Rgb([128, 128, 128]);
            }
            Rgb(colours[((east / 2.0) as usize + (south / 2.0) as usize) % 3])
        });
        let bbox = metres(4.0, 6.0);
        let cover =
            super::photo_cover(&tiny(), &photo, &grid, &bbox, &mut |_| {}, &|| false).unwrap();
        assert_eq!((cover.grid.west, cover.grid.north), (1000.0, 2000.0));
        assert_eq!((cover.grid.width, cover.grid.height), (2, 3));
        assert_eq!(cover.data, [1.0, 2.0, 2.0, 3.0, 3.0, 1.0]);
    }

    /// A photo finer or coarser than 0.2 m is read at 0.2 m, and what lies beyond it is empty.
    #[test]
    fn a_photo_of_another_pixel_size_is_resampled() {
        for pixel_size in [0.1, 0.5] {
            let side = (4.0_f64 / pixel_size).round() as u32;
            let photo = RgbImage::from_fn(side, side, |x, _| {
                Rgb(if x < side / 2 {
                    [0, 255, 0]
                } else {
                    [0, 0, 255]
                })
            });
            let cover = cover_of(&photo, pixel_size, &metres(6.0, 4.0));
            assert_eq!(cover.data, [2.0, 3.0, 0.0, 2.0, 3.0, 0.0], "{pixel_size}");
        }
    }

    #[test]
    fn a_reflected_index_stays_inside() {
        let at = |i| super::reflect(i, 4);
        assert_eq!(
            [-4, -3, -2, -1, 0, 3, 4, 5, 6, 7].map(at),
            [2, 3, 2, 1, 0, 3, 2, 1, 0, 1]
        );
        assert_eq!(super::reflect(-64, 1), 0);
    }

    /// The grey of the pixel of the model `east`, `south` metres from the north-west corner of a
    /// photo of `side` × `side` pixels.
    fn grey_at(
        side: u32,
        pixel_size: f64,
        grey: impl Fn(u32, u32) -> u8,
        (east, south): (f64, f64),
    ) -> u8 {
        let photo = RgbImage::from_fn(side, side, |x, y| Rgb([grey(x, y); 3]));
        let grid = GridSpec {
            west: 1000.0,
            north: 2000.0,
            pixel_size,
            width: side,
            height: side,
        };
        super::resampled(&photo, &grid, 1000.0 + east, 2000.0 - south)[0]
    }

    #[test]
    fn a_pixel_with_its_centre_on_the_edge_of_the_photo_is_no_data() {
        let photo = RgbImage::from_pixel(1, 1, Rgb([7; 3]));
        let grid = GridSpec {
            west: 0.0,
            north: 0.0,
            pixel_size: 0.2,
            width: 1,
            height: 1,
        };
        assert_eq!(super::resampled(&photo, &grid, 0.1, 0.0), [255; 3]);
        assert_eq!(super::resampled(&photo, &grid, 0.0, 0.0), [7; 3]);
    }

    #[test]
    fn a_pixel_of_the_model_reads_the_photo_under_it() {
        // Same pixel size: the one pixel, nothing of its neighbours.
        let dot = |x, y| if (x, y) == (1, 1) { 100 } else { 0 };
        assert_eq!(grey_at(3, 0.2, dot, (0.2, 0.2)), 100);
        // Coarser: between four pixels, each by its share of the way.
        let four = |x, y| [[64, 16], [32, 128]][y as usize][x as usize];
        assert_eq!(grey_at(2, 0.4, four, (0.2, 0.2)), 53);
        // Four times as fine: all 16 pixels below it, not only the middle ones.
        let corner = |x, y| if (x, y) == (0, 0) { 160 } else { 0 };
        assert_eq!(grey_at(4, 0.05, corner, (0.0, 0.0)), 10);
        // Twice as fine: the mean of the four pixels below it.
        let steps = |x: u32, y: u32| (x * 4 + y * y * 16) as u8;
        assert_eq!(grey_at(4, 0.1, steps, (0.0, 0.0)), 10);
    }
}
