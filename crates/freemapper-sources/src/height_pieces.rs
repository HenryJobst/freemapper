// SPDX-License-Identifier: AGPL-3.0-or-later

//! Height models that a service cuts out for the map area: the area is asked for in pieces, every
//! answer is checked against the piece it is for, and the pieces become one raster. What differs
//! between the countries (the address, the heights that count, the holes) stays in their adapters.

use std::path::Path;

use crate::crs::BoundingBox;
use crate::fetch::{FetchError, FetchMode, one_line};
use crate::float_tiff::{decode_float_tiff, require_stored};
use crate::height_model::HeightModel;
use crate::raster::{GridSpec, Raster};
use crate::raster_fetch::write_heights;

/// The pieces of `grid`, row by row from the north-west: sub-grids of at most `max_px` pixels a
/// side that tile it.
pub fn pieces(grid: &GridSpec, max_px: u32) -> Vec<GridSpec> {
    let mut out = Vec::new();
    for top in (0..grid.height).step_by(max_px as usize) {
        for left in (0..grid.width).step_by(max_px as usize) {
            out.push(GridSpec {
                west: grid.west + f64::from(left) * grid.pixel_size,
                north: grid.north - f64::from(top) * grid.pixel_size,
                pixel_size: grid.pixel_size,
                width: max_px.min(grid.width - left),
                height: max_px.min(grid.height - top),
            });
        }
    }
    out
}

fn refused(url: &str, message: String) -> FetchError {
    FetchError::Http {
        url: url.to_string(),
        message,
    }
}

/// One answer of a service as heights with the pixels of `piece`, or why it is none (an exception
/// report, a page of a proxy, an image of another size). Where it lies is not checked.
pub fn decode_sized(bytes: &[u8], piece: &GridSpec, url: &str) -> Result<Raster<f32>, FetchError> {
    let raster = decode_float_tiff(bytes).map_err(|e| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(300)]),
            300,
        );
        refused(url, format!("no height model in the answer ({e}): {start}"))
    })?;
    let got = raster.grid;
    if (got.width, got.height) != (piece.width, piece.height) {
        return Err(refused(
            url,
            format!(
                "{} × {} pixels instead of {} × {}",
                got.width, got.height, piece.width, piece.height
            ),
        ));
    }
    Ok(raster)
}

/// [`decode_sized`] for an answer that has to lie on `piece`. A server writes the corner of the
/// box to a few millimetres, so a corner within a centimetre counts as the one asked for. A value
/// that is no height by `is_height` becomes `NaN`.
pub fn decode_piece(
    bytes: &[u8],
    piece: &GridSpec,
    url: &str,
    is_height: impl Fn(f32) -> bool,
) -> Result<Raster<f32>, FetchError> {
    let mut raster = decode_sized(bytes, piece, url)?;
    let got = raster.grid;
    if (got.west - piece.west).abs() > 0.01
        || (got.north - piece.north).abs() > 0.01
        || (got.pixel_size - piece.pixel_size).abs() > 1.0e-3
    {
        return Err(refused(
            url,
            format!("the image lies elsewhere than asked: {got:?} instead of {piece:?}"),
        ));
    }
    raster.grid = *piece;
    for z in &mut raster.data {
        if !is_height(*z) {
            *z = f32::NAN;
        }
    }
    Ok(raster)
}

/// The heights on `grid`, put together from `read`, which gives the raster of one of the pieces of
/// at most `max_px` pixels (`None`: the service holds nothing there). Cells without a height are
/// `NaN`; a grid without any is an error with the address `service` that says `nothing`.
pub fn read_pieces(
    grid: GridSpec,
    max_px: u32,
    (service, nothing): (&str, &str),
    read: impl Fn(&GridSpec) -> Result<Option<Raster<f32>>, FetchError>,
) -> Result<Raster<f32>, FetchError> {
    let mut all = Raster::filled(grid, f32::NAN);
    for piece in pieces(&grid, max_px) {
        if let Some(part) = read(&piece)? {
            all.paste(&part)
                .map_err(|e| refused(service, e.to_string()))?;
        }
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(refused(service, nothing.to_string()));
    }
    Ok(all)
}

/// The model of `read` written as a Float32 GeoTIFF `out` with its world file and the name
/// `source`. Offline, the model `label` stored at `out` is kept when it covers `bbox`.
pub fn store_model(
    mode: FetchMode,
    (label, source): (&str, &str),
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
    read: impl FnOnce() -> Result<Raster<f32>, FetchError>,
) -> Result<HeightModel, FetchError> {
    if mode == FetchMode::Offline {
        require_stored(out, &GridSpec::covering(bbox, 1.0).bounds(), label)?;
        return Ok(HeightModel::default());
    }
    write_heights(&read()?, root, out, source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::float_tiff::encode_float_geotiff;

    fn grid(width: u32, height: u32) -> GridSpec {
        GridSpec {
            west: 500_000.0,
            north: 6_000_000.0,
            pixel_size: 1.0,
            width,
            height,
        }
    }

    #[test]
    fn the_pieces_tile_the_grid_and_none_is_larger_than_asked() {
        let found: Vec<_> = pieces(&grid(5, 3), 2)
            .iter()
            .map(|p| (p.west - 500_000.0, 6_000_000.0 - p.north, p.width, p.height))
            .collect();
        assert_eq!(
            found,
            [
                (0.0, 0.0, 2, 2),
                (2.0, 0.0, 2, 2),
                (4.0, 0.0, 1, 2),
                (0.0, 2.0, 2, 1),
                (2.0, 2.0, 2, 1),
                (4.0, 2.0, 1, 1),
            ]
        );
    }

    #[test]
    fn the_corners_of_the_pieces_follow_the_pixel_size() {
        let coarse = GridSpec {
            pixel_size: 2.0,
            ..grid(3, 3)
        };
        let last = pieces(&coarse, 2)[3];
        assert_eq!((last.west, last.north), (500_004.0, 5_999_996.0));
        assert_eq!((last.pixel_size, last.width, last.height), (2.0, 1, 1));
    }

    #[test]
    fn an_answer_counts_only_with_the_size_and_the_place_asked_for() {
        let asked = grid(2, 2);
        let answer = |g: GridSpec| encode_float_geotiff(&Raster::filled(g, 7.0)).unwrap();
        let read = |g: GridSpec| decode_piece(&answer(g), &asked, "u", |_| true);
        let near = GridSpec {
            west: asked.west + 0.005,
            ..asked
        };
        assert_eq!(read(near).unwrap().grid, asked);
        let far = GridSpec {
            west: asked.west + 1.0,
            ..asked
        };
        assert!(read(far).unwrap_err().to_string().contains("elsewhere"));
        let south = GridSpec {
            north: asked.north - 1.0,
            ..asked
        };
        let finer = GridSpec {
            pixel_size: 0.5,
            ..asked
        };
        for wrong in [south, finer] {
            let error = read(wrong).unwrap_err().to_string();
            assert!(error.contains("elsewhere"), "{error}");
        }
        assert!(decode_sized(&answer(far), &asked, "u").is_ok());
        let wrong = read(grid(3, 2)).unwrap_err().to_string();
        assert!(wrong.contains("3 × 2 pixels instead of 2 × 2"), "{wrong}");
        let page = decode_sized(b"<html>down</html>", &asked, "u").unwrap_err();
        assert!(page.to_string().contains("<html>down"), "{page}");
        let none = decode_piece(&answer(asked), &asked, "u", |z| z < 7.0).unwrap();
        assert!(none.data.iter().all(|z| z.is_nan()));
    }

    #[test]
    fn pieces_the_service_does_not_hold_stay_empty_and_all_of_them_are_an_error() {
        let read = |held: u32| {
            read_pieces(grid(4, 1), 2, ("https://s", "no height here"), |piece| {
                let index = (piece.west - 500_000.0) as u32 / 2;
                Ok((index < held).then(|| Raster::filled(*piece, index as f32)))
            })
        };
        assert_eq!(read(2).unwrap().data, [0.0, 0.0, 1.0, 1.0]);
        let half = read(1).unwrap().data;
        assert!(half[1] == 0.0 && half[2].is_nan());
        let error = read(0).unwrap_err().to_string();
        assert!(error.contains("https://s") && error.contains("no height here"));
    }

    #[test]
    fn offline_the_stored_model_is_kept_and_nothing_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("dgm.tif");
        let bbox = grid(4, 4).bounds();
        let store = |mode, read: fn() -> Result<Raster<f32>, FetchError>| {
            store_model(mode, ("terrain", "X"), &bbox, dir.path(), &out, read)
        };
        let unread = || -> Result<Raster<f32>, FetchError> { panic!("nothing is read offline") };
        assert!(store(FetchMode::Offline, unread).is_err());
        store(FetchMode::Online, || Ok(Raster::filled(grid(4, 4), 1.0))).unwrap();
        store(FetchMode::Offline, unread).unwrap();
    }
}
