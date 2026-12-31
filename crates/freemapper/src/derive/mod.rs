// SPDX-License-Identifier: AGPL-3.0-or-later

//! Derived templates: orthophoto mosaic, hillshade, slope, local relief; terrain candidates.

pub mod contours;
pub mod landforms;
pub mod ndsm;
pub mod orthophoto;
pub mod photo_model;
pub mod relief;
pub mod rock_seen;
pub mod terrain;
pub mod vegetation;

use std::path::PathBuf;

use crate::raster::RasterError;

#[derive(Debug, thiserror::Error)]
pub enum DeriveError {
    #[error("{}", crate::space::io_error_text(.0, .1))]
    Io(PathBuf, std::io::Error),
    #[error("tile archive: {0}")]
    Zip(String),
    #[error("image: {0}")]
    Image(String),
    #[error(transparent)]
    Raster(#[from] RasterError),
    #[error("no tiles to derive from")]
    NoTiles,
    #[error(
        "map area too large for one template: {width} × {height} pixels (at most {} per side); reduce the map area or buffer_m in freemapper.toml",
        max_raster_side_px()
    )]
    AreaTooLarge { width: u32, height: u32 },
    #[error("photo model: {0}")]
    Model(String),
    #[error("cancelled")]
    Cancelled,
}

/// Largest template side in pixels: 4 km of orthophoto at 0.2 m.
pub const MAX_RASTER_SIDE_PX: u32 = 20_000;

/// Environment variable that sets the largest side of map area plus buffer in metres.
pub const MAX_AREA_SIDE_ENV: &str = "FREEMAPPER_MAX_AREA_SIDE_M";

/// Largest side of map area plus buffer in metres: from `FREEMAPPER_MAX_AREA_SIDE_M` (a positive
/// number), else [`MAX_RASTER_SIDE_PX`] orthophoto pixels of 0.2 m (4000 m). A larger area needs
/// memory in proportion to its size, so the default stays low (#525).
pub fn max_area_side_m() -> f64 {
    area_side_from(std::env::var(MAX_AREA_SIDE_ENV).ok().as_deref())
}

fn area_side_from(value: Option<&str>) -> f64 {
    value
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|m| m.is_finite() && *m > 0.0)
        .unwrap_or(f64::from(MAX_RASTER_SIDE_PX) * 0.2)
}

/// Largest template side in pixels now in force: [`max_area_side_m`] at 0.2 m.
pub fn max_raster_side_px() -> u32 {
    (max_area_side_m() / 0.2).round().min(f64::from(u32::MAX)) as u32
}

/// The pixel grid of a template covering `bbox`, refused when it exceeds [`MAX_RASTER_SIDE_PX`].
pub(crate) fn template_grid(
    bbox: &crate::crs::BoundingBox,
    pixel_size: f64,
) -> Result<crate::raster::GridSpec, DeriveError> {
    template_grid_within(bbox, pixel_size, max_raster_side_px())
}

/// [`template_grid`] with the largest side in pixels given.
fn template_grid_within(
    bbox: &crate::crs::BoundingBox,
    pixel_size: f64,
    max_px: u32,
) -> Result<crate::raster::GridSpec, DeriveError> {
    let grid = crate::raster::GridSpec::covering(bbox, pixel_size);
    if grid.width > max_px || grid.height > max_px {
        return Err(DeriveError::AreaTooLarge {
            width: grid.width,
            height: grid.height,
        });
    }
    Ok(grid)
}

/// Writes a template image and its world file together into the project in `root`: either both
/// are replaced or neither (see [`crate::fsutil::write_files_inside`]).
pub(crate) fn write_image_with_world_file(
    root: &std::path::Path,
    image_path: &std::path::Path,
    image: &[u8],
    world_extension: &str,
    world_file: &str,
) -> Result<(), DeriveError> {
    let world_path = image_path.with_extension(world_extension);
    crate::fsutil::write_files_inside(
        root,
        &[(image_path, image), (&world_path, world_file.as_bytes())],
    )
    .map_err(|(path, e)| DeriveError::Io(path, e))
}

/// Reads one member of a tile archive.
pub(crate) fn read_member(zip: &std::path::Path, member: &str) -> Result<Vec<u8>, DeriveError> {
    read_member_within(
        zip,
        member,
        freemapper_sources::zip_range::MAX_TILE_MEMBER_BYTES,
    )
}

/// [`read_member`] for a member that unpacks to at most `limit` bytes.
fn read_member_within(
    zip: &std::path::Path,
    member: &str,
    limit: u64,
) -> Result<Vec<u8>, DeriveError> {
    use std::io::Read as _;
    let file = std::fs::File::open(zip).map_err(|e| DeriveError::Io(zip.to_path_buf(), e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| DeriveError::Zip(e.to_string()))?;
    let entry = archive
        .by_name(member)
        .map_err(|e| DeriveError::Zip(format!("{member}: {e}")))?;
    let mut bytes = Vec::new();
    // One byte more than the limit tells a member of exactly the limit from a larger one.
    entry
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| DeriveError::Io(zip.to_path_buf(), e))?;
    if bytes.len() as u64 > limit {
        return Err(DeriveError::Zip(format!(
            "{member}: unpacks to more than {limit} bytes"
        )));
    }
    Ok(bytes)
}

#[cfg(test)]
mod member_tests {
    use super::*;
    use crate::fetch::test_support::tile_zip;
    use freemapper_adapters_de::lgb::{Product, ProductTiles as _};

    /// GitLab issue 37: a member was unpacked to its end whatever its size, so a small archive
    /// that unpacks to gigabytes filled the memory.
    #[test]
    fn a_member_that_unpacks_past_the_limit_is_refused() {
        let tile = crate::tiles::TileId {
            east_km: 421,
            north_km: 5821,
        };
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("tile.zip");
        std::fs::write(&zip, tile_zip(Product::Dtm, tile, &[7; 1000], "1\n")).unwrap();
        let member = Product::Dtm.raster_member(tile);
        assert_eq!(read_member_within(&zip, &member, 1000).unwrap(), [7; 1000]);
        let error = read_member_within(&zip, &member, 999)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&member) && error.contains("999 bytes"),
            "{error}"
        );
        assert_eq!(read_member(&zip, &member).unwrap().len(), 1000);
    }
}

#[cfg(test)]
mod area_side_tests {
    fn bbox(w: f64, h: f64) -> crate::crs::BoundingBox {
        crate::crs::BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: w,
            max_n: h,
        }
    }

    #[test]
    fn a_template_side_is_refused_one_pixel_over_the_limit_on_either_axis() {
        assert!(super::template_grid_within(&bbox(10.0, 5.0), 1.0, 10).is_ok());
        assert!(super::template_grid_within(&bbox(5.0, 10.0), 1.0, 10).is_ok());
        for (w, h) in [(11.0, 5.0), (5.0, 11.0)] {
            let err = super::template_grid_within(&bbox(w, h), 1.0, 10).unwrap_err();
            assert!(
                matches!(err, super::DeriveError::AreaTooLarge { .. }),
                "{err:?}"
            );
        }
    }

    #[test]
    fn the_area_side_follows_the_variable_and_falls_back() {
        assert_eq!(super::area_side_from(None), 4000.0);
        assert_eq!(super::area_side_from(Some(" 7000 ")), 7000.0);
        for bad in ["0", "-5", "abc", "NaN", "inf", ""] {
            assert_eq!(super::area_side_from(Some(bad)), 4000.0, "{bad}");
        }
    }
}
