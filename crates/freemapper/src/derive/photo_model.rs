// SPDX-License-Identifier: AGPL-3.0-or-later

//! The photo model: the IGN's FLAIR land cover network (ONNX), which estimates wood, open land
//! and vineyards from an orthophoto at 0.2 m per pixel. `scripts/photo-model.py` makes its file.

use std::path::Path;
use std::sync::Arc;

use image::{GrayImage, RgbImage};
use tract_onnx::prelude::*;

use super::DeriveError;
use crate::note::{Note, note};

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
        let (width, height) = photo.dimensions();
        let mut cover = GrayImage::new(width, height);
        let total = width.div_ceil(STEP) * height.div_ceil(STEP);
        let mut done = 0;
        for top in (0..height).step_by(STEP as usize) {
            for left in (0..width).step_by(STEP as usize) {
                if cancelled() {
                    return Err(DeriveError::Cancelled);
                }
                self.classify_tile(photo, left, top, &mut cover)?;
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
        Ok(cover)
    }

    /// Fills the [`STEP`] square of `cover` at `left`, `top` from one tile around it.
    fn classify_tile(
        &self,
        photo: &RgbImage,
        left: u32,
        top: u32,
        cover: &mut GrayImage,
    ) -> Result<(), DeriveError> {
        let (width, height) = photo.dimensions();
        let side = TILE as usize;
        let at = |start: u32, offset: usize, len: u32| {
            reflect(i64::from(start) + offset as i64 - i64::from(MARGIN), len)
        };
        let input: Tensor =
            tract_ndarray::Array4::from_shape_fn((1, 3, side, side), |(_, c, y, x)| {
                let pixel = photo.get_pixel(at(left, x, width), at(top, y, height));
                (f32::from(pixel.0[c]) - MEAN[c]) / STD[c]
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
                let pixel = photo.get_pixel(x, y).0;
                if pixel.iter().all(|&v| v >= 252) || pixel.iter().all(|&v| v <= 3) {
                    continue;
                }
                let (tx, ty) = ((x - left + MARGIN) as usize, (y - top + MARGIN) as usize);
                let logits: [f32; CHANNELS] = std::array::from_fn(|c| scores[[0, c, ty, tx]]);
                cover.put_pixel(x, y, image::Luma([class_of(&logits)]));
            }
        }
        Ok(())
    }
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
    use crate::derive::DeriveError;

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

    #[test]
    fn a_reflected_index_stays_inside() {
        let at = |i| super::reflect(i, 4);
        assert_eq!(
            [-4, -3, -2, -1, 0, 3, 4, 5, 6, 7].map(at),
            [2, 3, 2, 1, 0, 3, 2, 1, 0, 1]
        );
        assert_eq!(super::reflect(-64, 1), 0);
    }
}
