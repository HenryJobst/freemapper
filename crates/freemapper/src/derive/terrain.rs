// SPDX-License-Identifier: AGPL-3.0-or-later

//! Terrain templates from the DTM: mosaic, hillshade and slope.

use freemapper_adapters_de::lgb::ProductTiles as _;
use std::path::Path;

use super::{DeriveError, read_member, template_grid, write_image_with_world_file};
use crate::crs::BoundingBox;
use crate::fetch::FetchedTile;
use crate::raster::{GridSpec, Raster};

/// DGM1 marks cells without data with -9999.
const NODATA_BELOW: f32 = -9998.0;
/// No ground and no roof lies higher: a value above it marks a cell without data (some files
/// write 3.4e38 there).
const NODATA_ABOVE: f32 = 9000.0;

/// `z` as a height, or `NaN` where the file marks a cell without data or holds no number.
fn height_of(z: f32) -> f32 {
    if z > NODATA_BELOW && z < NODATA_ABOVE {
        z
    } else {
        f32::NAN
    }
}
/// Sun position for the hillshade, in degrees.
const SUN_AZIMUTH_DEG: f64 = 315.0;
const SUN_ALTITUDE_DEG: f64 = 45.0;

/// Mosaics the DTM tiles over `bbox`; cells without data are `NaN`.
pub fn mosaic_dtm(tiles: &[FetchedTile], bbox: &BoundingBox) -> Result<Raster<f32>, DeriveError> {
    let mut mosaic: Option<Raster<f32>> = None;
    for tile in tiles {
        let tiff_bytes = read_member(&tile.zip, &tile.product.raster_member(tile.tile))?;
        let world = read_member(&tile.zip, &tile.product.world_file_member(tile.tile))?;
        let tiff_error = |e: tiff::TiffError| DeriveError::Image(e.to_string());
        let mut decoder =
            tiff::decoder::Decoder::new(std::io::Cursor::new(tiff_bytes)).map_err(tiff_error)?;
        let (width, height) = decoder.dimensions().map_err(tiff_error)?;
        let tiff::decoder::DecodingResult::F32(values) =
            decoder.read_image().map_err(tiff_error)?
        else {
            return Err(DeriveError::Image(format!(
                "{}: {} is not 32-bit float",
                tile.tile.name(),
                tile.product
            )));
        };
        let grid = GridSpec::from_world_file(&String::from_utf8_lossy(&world), width, height)?;
        let mosaic = match &mut mosaic {
            Some(m) => m,
            None => mosaic.insert(Raster::filled(
                template_grid(bbox, grid.pixel_size)?,
                f32::NAN,
            )),
        };
        mosaic.paste_with(&grid, |x, y| {
            height_of(values[y as usize * width as usize + x as usize])
        })?;
    }
    mosaic.ok_or(DeriveError::NoTiles)
}

/// A Float32 GeoTIFF with its world file (`.tfw`) as a raster, `NaN` where it holds no data, like
/// the LVermGeo height models freemapper stores per map area.
pub fn read_float_raster(path: &Path) -> Result<Raster<f32>, DeriveError> {
    let read = |p: &Path| std::fs::read(p).map_err(|e| DeriveError::Io(p.to_path_buf(), e));
    let tiff_bytes = read(path)?;
    let world = read(&path.with_extension("tfw"))?;
    let tiff_error = |e: tiff::TiffError| DeriveError::Image(format!("{}: {e}", path.display()));
    let mut decoder =
        tiff::decoder::Decoder::new(std::io::Cursor::new(tiff_bytes)).map_err(tiff_error)?;
    let (width, height) = decoder.dimensions().map_err(tiff_error)?;
    let tiff::decoder::DecodingResult::F32(values) = decoder.read_image().map_err(tiff_error)?
    else {
        return Err(DeriveError::Image(format!(
            "{}: not 32-bit float",
            path.display()
        )));
    };
    let grid = GridSpec::from_world_file(&String::from_utf8_lossy(&world), width, height)?;
    Ok(Raster {
        grid,
        data: values.into_iter().map(height_of).collect(),
    })
}

/// Height gradient (dz/de, dz/dn) at a cell after Horn, with edge cells replicated and the
/// spacing reduced accordingly; `None` if a height in the 3 × 3 window is missing.
pub(crate) fn gradient(dtm: &Raster<f32>, x: u32, y: u32) -> Option<(f64, f64)> {
    let (w, h) = (dtm.grid.width, dtm.grid.height);
    let (left, right) = (x.saturating_sub(1), (x + 1).min(w - 1));
    let (top, bottom) = (y.saturating_sub(1), (y + 1).min(h - 1));
    let z = |xx: u32, yy: u32| -> Option<f64> {
        let v = dtm.get(xx, yy);
        (!v.is_nan()).then_some(f64::from(v))
    };
    let column = |xx: u32| Some(z(xx, top)? + 2.0 * z(xx, y)? + z(xx, bottom)?);
    let row = |yy: u32| Some(z(left, yy)? + 2.0 * z(x, yy)? + z(right, yy)?);
    let (west, east, north, south) = (column(left)?, column(right)?, row(top)?, row(bottom)?);
    // The sums above cover all cells but the centre one; it must exist too.
    column(x)?;
    let px = dtm.grid.pixel_size;
    let spacing = |a: u32, b: u32| f64::from(b - a) * px;
    let dz_de = if right > left {
        (east - west) / (4.0 * spacing(left, right))
    } else {
        0.0
    };
    let dz_dn = if bottom > top {
        (north - south) / (4.0 * spacing(top, bottom))
    } else {
        0.0
    };
    Some((dz_de, dz_dn))
}

fn map_cells<T: Copy>(dtm: &Raster<f32>, f: impl Fn(f64, f64) -> T) -> Raster<Option<T>> {
    let mut out = Raster::filled(dtm.grid, None);
    for y in 0..dtm.grid.height {
        for x in 0..dtm.grid.width {
            out.set(x, y, gradient(dtm, x, y).map(|(de, dn)| f(de, dn)));
        }
    }
    out
}

/// Hillshade, sun at azimuth 315° and altitude 45°; flat ground is 180.
pub fn hillshade(dtm: &Raster<f32>) -> Raster<Option<u8>> {
    let (az, alt) = (SUN_AZIMUTH_DEG.to_radians(), SUN_ALTITUDE_DEG.to_radians());
    let sun = (az.sin() * alt.cos(), az.cos() * alt.cos(), alt.sin());
    map_cells(dtm, |dz_de, dz_dn| {
        let norm = (dz_de * dz_de + dz_dn * dz_dn + 1.0).sqrt();
        let light = (-dz_de * sun.0 - dz_dn * sun.1 + sun.2) / norm;
        (255.0 * light.max(0.0)).round() as u8
    })
}

/// Slope in degrees.
pub fn slope_deg(dtm: &Raster<f32>) -> Raster<Option<f32>> {
    map_cells(dtm, |dz_de, dz_dn| {
        (dz_de * dz_de + dz_dn * dz_dn).sqrt().atan().to_degrees() as f32
    })
}

/// Slope as grey: flat white, `black_deg` and steeper black.
pub fn slope_shade(slope: &Raster<Option<f32>>, black_deg: f32) -> Raster<Option<u8>> {
    Raster {
        grid: slope.grid,
        data: slope
            .data
            .iter()
            .map(|s| s.map(|s| 255 - (s.min(black_deg) / black_deg * 255.0).round() as u8))
            .collect(),
    }
}

/// Writes a grey + alpha PNG (`None` transparent) and its world file (`.pgw`).
pub fn write_gray_png(
    r: &Raster<Option<u8>>,
    root: &Path,
    out_png: &Path,
) -> Result<(), DeriveError> {
    let pixels: Vec<u8> = r
        .data
        .iter()
        .flat_map(|v| match v {
            Some(g) => [*g, 255],
            None => [0, 0],
        })
        .collect();
    let image = image::GrayAlphaImage::from_raw(r.grid.width, r.grid.height, pixels)
        .expect("buffer matches the grid");
    let mut png = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| DeriveError::Image(e.to_string()))?;
    write_image_with_world_file(root, out_png, png.get_ref(), "pgw", &r.grid.world_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::test_support::{dtm_tiff, tile_zip};
    use crate::tiles::TileId;
    use freemapper_adapters_de::lgb::{Product, TileCurrency};

    const TILE: TileId = TileId {
        east_km: 421,
        north_km: 5821,
    };

    /// 5 × 5 DTM with 1 m pixels and heights from `z(e, n)` (metres relative to the north-west corner).
    fn dtm(z: impl Fn(f64, f64) -> f32) -> Raster<f32> {
        let grid = GridSpec {
            west: 0.0,
            north: 5.0,
            pixel_size: 1.0,
            width: 5,
            height: 5,
        };
        let mut r = Raster::filled(grid, 0.0);
        for y in 0..5 {
            for x in 0..5 {
                r.set(x, y, z(f64::from(x), -f64::from(y)));
            }
        }
        r
    }

    fn all(r: &Raster<Option<u8>>) -> Vec<Option<u8>> {
        r.data.clone()
    }

    #[test]
    fn non_float_surface_model_is_named() {
        use crate::fetch::test_support::tile_zip;
        use freemapper_adapters_de::lgb::{Product, TileCurrency};
        let dir = tempfile::tempdir().unwrap();
        let tile = crate::tiles::TileId::parse("33392-5820").unwrap();
        let mut tiff = std::io::Cursor::new(Vec::new());
        tiff::encoder::TiffEncoder::new(&mut tiff)
            .unwrap()
            .write_image::<tiff::encoder::colortype::Gray8>(2, 2, &[0, 1, 2, 3])
            .unwrap();
        let zip = dir.path().join("bdom.zip");
        let world = "1\n0\n0\n-1\n392000.5\n5820999.5\n";
        let bytes = tile_zip(Product::ImageDsm, tile, &tiff.into_inner(), world);
        std::fs::write(&zip, bytes).unwrap();
        let date = "2026-09-10".parse().unwrap();
        let fetched = FetchedTile {
            product: Product::ImageDsm,
            tile,
            url: String::new(),
            currency: TileCurrency {
                created: date,
                revised: None,
                published: date,
            },
            zip,
        };
        let err = mosaic_dtm(&[fetched], &tile.bounds()).unwrap_err();
        assert!(
            err.to_string()
                .contains("surface model (bDOM) is not 32-bit float"),
            "{err}"
        );
    }

    #[test]
    fn flat_hillshade_is_180() {
        let flat = dtm(|_, _| 40.0);
        assert!(all(&hillshade(&flat)).iter().all(|v| *v == Some(180)));
        assert!(slope_deg(&flat).data.iter().all(|v| *v == Some(0.0)));
    }

    #[test]
    fn east_rising_plane() {
        let plane = dtm(|e, _| e as f32);
        assert!(
            all(&hillshade(&plane)).iter().all(|v| *v == Some(218)),
            "{:?}",
            all(&hillshade(&plane))
        );
        for s in slope_deg(&plane).data {
            assert!((s.unwrap() - 45.0).abs() < 0.01, "{s:?}");
        }
    }

    #[test]
    fn west_rising_plane() {
        let plane = dtm(|e, _| -e as f32);
        assert!(all(&hillshade(&plane)).iter().all(|v| *v == Some(37)));
    }

    /// A height no ground has (the 3.4e38 some files mark missing cells with, an infinite
    /// value) is a cell without data, as -9999 is. Read as a height it made the contour step ask
    /// for a level at every interval up to it.
    #[test]
    fn a_height_no_ground_has_is_a_cell_without_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dtm.tif");
        let raster = Raster {
            grid: GridSpec {
                west: 400_000.0,
                north: 5_800_002.0,
                pixel_size: 1.0,
                width: 2,
                height: 2,
            },
            data: vec![f32::MAX, f32::INFINITY, -9999.0, 12.5],
        };
        std::fs::write(
            &path,
            freemapper_sources::float_tiff::encode_float_geotiff(&raster).unwrap(),
        )
        .unwrap();
        std::fs::write(path.with_extension("tfw"), raster.grid.world_file()).unwrap();
        let read = read_float_raster(&path).unwrap();
        assert!(read.data[..3].iter().all(|z| z.is_nan()), "{:?}", read.data);
        assert_eq!(read.data[3], 12.5);
        assert!(crate::derive::contours::contour_lines(&read, 5.0).is_empty());
    }

    #[test]
    fn north_rising_plane() {
        let plane = dtm(|_, n| n as f32);
        assert!(all(&hillshade(&plane)).iter().all(|v| *v == Some(37)));
    }

    #[test]
    fn nodata_neighbourhood_is_transparent() {
        let mut holed = dtm(|_, _| 40.0);
        holed.set(2, 2, f32::NAN);
        let shade = hillshade(&holed);
        for y in 0..5 {
            for x in 0..5 {
                let near_hole = (1..=3).contains(&x) && (1..=3).contains(&y);
                assert_eq!(shade.get(x, y).is_none(), near_hole, "({x}, {y})");
            }
        }
        assert_eq!(slope_deg(&holed).get(0, 0), Some(0.0));
        assert_eq!(slope_deg(&holed).get(2, 1), None);
    }

    #[test]
    fn slope_shade_flat_ground_ramp() {
        let slope = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 1.0,
                pixel_size: 1.0,
                width: 1,
                height: 1,
            },
            Some(7.5f32),
        );
        assert_eq!(slope_shade(&slope, 15.0).data, vec![Some(127)]);
    }

    #[test]
    fn slope_shade_ramp() {
        let mut slope = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 1.0,
                pixel_size: 1.0,
                width: 4,
                height: 1,
            },
            Some(0.0f32),
        );
        slope.set(1, 0, Some(15.0));
        slope.set(2, 0, Some(45.0));
        slope.set(3, 0, None);
        assert_eq!(
            slope_shade(&slope, 30.0).data,
            vec![Some(255), Some(127), Some(0), None]
        );
    }

    #[test]
    fn dtm_from_synthetic_tile() {
        let dir = tempfile::tempdir().unwrap();
        let mut values: Vec<f32> = (0..16).map(|v| v as f32).collect();
        values[5] = -9999.0;
        let zip = dir.path().join("dgm.zip");
        let world = "1\n0\n0\n-1\n421000.5\n5821999.5\n";
        std::fs::write(
            &zip,
            tile_zip(Product::Dtm, TILE, &dtm_tiff(4, 4, &values), world),
        )
        .unwrap();
        let date = "2026-01-26".parse().unwrap();
        let tile = FetchedTile {
            product: Product::Dtm,
            tile: TILE,
            url: String::new(),
            currency: TileCurrency {
                created: date,
                revised: None,
                published: date,
            },
            zip,
        };
        let bbox = BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_996.0,
            max_e: 421_004.0,
            max_n: 5_822_000.0,
        };
        let mosaic = mosaic_dtm(&[tile], &bbox).unwrap();
        assert_eq!((mosaic.grid.width, mosaic.grid.height), (4, 4));
        assert_eq!(mosaic.get(0, 0), 0.0);
        assert_eq!(mosaic.get(3, 3), 15.0);
        assert!(mosaic.get(1, 1).is_nan());
    }

    #[test]
    fn cross_tile_dtm_is_seamless() {
        let dir = tempfile::tempdir().unwrap();
        let mut tiles = Vec::new();
        for (east_km, height) in [(421, 10.0f32), (422, 20.0)] {
            let tile = TileId {
                east_km,
                north_km: 5821,
            };
            let b = tile.bounds();
            let world = format!("10\n0\n0\n-10\n{}\n{}\n", b.min_e + 5.0, b.max_n - 5.0);
            let zip = dir.path().join(format!("{}.zip", tile.name()));
            let values = vec![height; 100 * 100];
            std::fs::write(
                &zip,
                tile_zip(Product::Dtm, tile, &dtm_tiff(100, 100, &values), &world),
            )
            .unwrap();
            let date = "2026-01-26".parse().unwrap();
            tiles.push(FetchedTile {
                product: Product::Dtm,
                tile,
                url: String::new(),
                currency: TileCurrency {
                    created: date,
                    revised: None,
                    published: date,
                },
                zip,
            });
        }
        let bbox = BoundingBox {
            min_e: 421_900.0,
            min_n: 5_821_400.0,
            max_e: 422_100.0,
            max_n: 5_821_600.0,
        };
        let mosaic = mosaic_dtm(&tiles, &bbox).unwrap();
        assert_eq!(mosaic.grid.width, 20);
        for x in 0..20 {
            assert_eq!(
                mosaic.get(x, 5),
                if x < 10 { 10.0 } else { 20.0 },
                "column {x}"
            );
        }
    }

    #[test]
    fn gray_png_has_alpha_and_world_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = Raster::filled(
            GridSpec {
                west: 421_000.0,
                north: 5_822_000.0,
                pixel_size: 1.0,
                width: 2,
                height: 1,
            },
            Some(10u8),
        );
        r.set(1, 0, None);
        let out = dir.path().join("hillshade.png");
        write_gray_png(&r, out.parent().unwrap(), &out).unwrap();
        let img = image::open(&out).unwrap().to_luma_alpha8();
        assert_eq!(img.get_pixel(0, 0).0, [10, 255]);
        assert_eq!(img.get_pixel(1, 0).0[1], 0);
        let world = std::fs::read_to_string(dir.path().join("hillshade.pgw")).unwrap();
        assert_eq!(
            GridSpec::from_world_file(&world, 2, 1).unwrap().west,
            421_000.0
        );
    }
}
