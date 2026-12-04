// SPDX-License-Identifier: AGPL-3.0-or-later

//! OS Terrain 50 terrain tiles in the British National Grid (EPSG:27700).

use std::io::{Cursor, Read, Seek};

use freemapper_georef::crs::BoundingBox;
use freemapper_sources::asc::{AscError, read_asc};
use freemapper_sources::raster::{GridSpec, Raster, RasterError};
use zip::ZipArchive;
use zip::result::ZipError;

const TILE_METRES: u32 = 10_000;
const CELL_METRES: u32 = 50;
const TILE_CELLS: u32 = TILE_METRES / CELL_METRES;
const GRID_WIDTH_TILES: u32 = 70;
const GRID_HEIGHT_TILES: u32 = 130;
const MAX_WINDOW_CELLS: u64 = 4_000_000;
const MAX_MEMBER_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum TerrainError {
    #[error(transparent)]
    Zip(#[from] ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Grid(#[from] AscError),
    #[error(transparent)]
    Mosaic(#[from] RasterError),
    #[error("multiple OS Terrain 50 archives for tile {0}")]
    DuplicateTile(String),
    #[error("unexpected OS Terrain 50 grid in tile {0}")]
    UnexpectedGrid(String),
    #[error("OS Terrain 50 member {0} is too large")]
    MemberTooLarge(String),
    #[error("OS Terrain 50 window must have finite bounds and positive width and height")]
    InvalidWindow,
    #[error("OS Terrain 50 window exceeds {MAX_WINDOW_CELLS} cells")]
    WindowTooLarge,
}

/// The tiles a side of a window reaches into, cut off at the edge of the grid.
fn tile_span(min: f64, max: f64, tiles: u32) -> std::ops::Range<u32> {
    let tile_size = f64::from(TILE_METRES);
    let end = (max / tile_size).ceil().min(f64::from(tiles));
    (min / tile_size).floor() as u32..end as u32
}

/// The national ASCII Grid and GML download, read without unpacking it to disk.
pub struct Terrain50<R> {
    archive: ZipArchive<R>,
}

impl<R: Read + Seek> Terrain50<R> {
    pub fn open(reader: R) -> Result<Self, TerrainError> {
        Ok(Self {
            archive: ZipArchive::new(reader)?,
        })
    }

    /// Reads the available 50 m elevations in a window in the British National Grid.
    /// Missing tiles leave `NaN` cells. A window with no source tile returns `None`.
    pub fn read_window(
        &mut self,
        bounds: &BoundingBox,
    ) -> Result<Option<Raster<f32>>, TerrainError> {
        if ![bounds.min_e, bounds.min_n, bounds.max_e, bounds.max_n]
            .into_iter()
            .all(f64::is_finite)
            || bounds.min_e >= bounds.max_e
            || bounds.min_n >= bounds.max_n
        {
            return Err(TerrainError::InvalidWindow);
        }
        let cell_size = f64::from(CELL_METRES);
        let grid = GridSpec::covering(&bounds.snapped_outward(cell_size), cell_size);
        if u64::from(grid.width) * u64::from(grid.height) > MAX_WINDOW_CELLS {
            return Err(TerrainError::WindowTooLarge);
        }
        let snapped = grid.bounds();
        let east = tile_span(snapped.min_e, snapped.max_e, GRID_WIDTH_TILES);
        let north = tile_span(snapped.min_n, snapped.max_n, GRID_HEIGHT_TILES);
        let mut raster = None;
        for n in north {
            for e in east.clone() {
                let Some(tile) = self.read_tile(e * TILE_METRES, n * TILE_METRES)? else {
                    continue;
                };
                raster
                    .get_or_insert_with(|| Raster::filled(grid, f32::NAN))
                    .paste(&tile)?;
            }
        }
        Ok(raster)
    }

    /// Reads the 10 km tile containing the given whole-metre British National Grid position.
    /// Returns `None` if that tile is outside the grid or absent from the archive.
    pub fn read_tile(
        &mut self,
        easting: u32,
        northing: u32,
    ) -> Result<Option<Raster<f32>>, TerrainError> {
        let east = easting / TILE_METRES;
        let north = northing / TILE_METRES;
        let Some(tile) = tile_name(east, north) else {
            return Ok(None);
        };
        let prefix = format!("data/{}/{tile}_OST50GRID_", &tile[..2]);
        let mut matching_name = None;
        for name in self.archive.file_names() {
            let name = name?;
            if !name.starts_with(&prefix) || !name.ends_with(".zip") {
                continue;
            }
            if matching_name.replace(name.into_owned()).is_some() {
                return Err(TerrainError::DuplicateTile(tile));
            }
        }
        let Some(name) = matching_name else {
            return Ok(None);
        };

        let inner = read_member(&mut self.archive, &name)?;
        let mut archive = ZipArchive::new(Cursor::new(inner))?;
        let asc = read_member(&mut archive, &format!("{}.asc", tile.to_ascii_uppercase()))?;
        let raster = read_asc(&asc)?;
        let expected = GridSpec {
            west: f64::from(east * TILE_METRES),
            north: f64::from((north + 1) * TILE_METRES),
            pixel_size: f64::from(CELL_METRES),
            width: TILE_CELLS,
            height: TILE_CELLS,
        };
        if raster.grid != expected {
            return Err(TerrainError::UnexpectedGrid(tile));
        }
        Ok(Some(raster))
    }
}

fn read_member<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Result<Vec<u8>, TerrainError> {
    let member = archive.by_name(name)?;
    let mut bytes = Vec::new();
    member.take(MAX_MEMBER_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_MEMBER_BYTES {
        return Err(TerrainError::MemberTooLarge(name.into()));
    }
    Ok(bytes)
}

/// The National Grid's two nested 5 × 5 letter grids omit I. Each 100 km square
/// adds the easting digit followed by the northing digit of the 10 km tile.
pub(crate) fn tile_name(east: u32, north: u32) -> Option<String> {
    grid_name(east, north, 10, 1)
}

pub(crate) fn kilometre_name(east_m: u32, north_m: u32) -> Option<String> {
    grid_name(east_m / 1000, north_m / 1000, 100, 2)
}

fn grid_name(east: u32, north: u32, per_square: u32, digits: usize) -> Option<String> {
    if east / per_square >= 7 || north / per_square >= 13 {
        return None;
    }
    let letters = b"abcdefghjklmnopqrstuvwxyz";
    let column = (east / per_square + 10) as usize;
    let row = (19 - north / per_square) as usize;
    let first = letters[row / 5 * 5 + column / 5] as char;
    let second = letters[row % 5 * 5 + column % 5] as char;
    Some(format!(
        "{first}{second}{:0digits$}{:0digits$}",
        east % per_square,
        north % per_square
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    fn zip(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in members {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn reads_the_tile_for_a_british_national_grid_position() {
        let inner = zip(&[("TQ38.asc", &ascii_tile(530_000, 180_000, "42.5"))]);
        let outer = zip(&[("data/tq/tq38_OST50GRID_20260529.zip", &inner)]);
        let mut terrain = Terrain50::open(Cursor::new(outer)).unwrap();
        let tile = terrain.read_tile(532_000, 186_000).unwrap().unwrap();
        assert_eq!(tile.get(0, 0), 42.5);
        assert!(terrain.read_tile(540_000, 186_000).unwrap().is_none());
        assert!(terrain.read_tile(u32::MAX, 186_000).unwrap().is_none());

        assert_eq!(tile_name(31, 17).as_deref(), Some("st17"));
        assert_eq!(tile_name(32, 67).as_deref(), Some("nt27"));
        assert_eq!(tile_name(46, 120).as_deref(), Some("hp60"));
    }

    #[test]
    fn reads_one_window_across_a_tile_boundary() {
        let west = zip(&[("TQ38.asc", &ascii_tile(530_000, 180_000, "42.5"))]);
        let east = zip(&[("TQ48.asc", &ascii_tile(540_000, 180_000, "57.5"))]);
        let outer = zip(&[
            ("data/tq/tq38_OST50GRID_20260529.zip", &west),
            ("data/tq/tq48_OST50GRID_20260529.zip", &east),
        ]);
        let mut terrain = Terrain50::open(Cursor::new(outer)).unwrap();
        let bounds = BoundingBox {
            min_e: 539_975.0,
            min_n: 183_975.0,
            max_e: 540_025.0,
            max_n: 184_025.0,
        };
        let raster = terrain.read_window(&bounds).unwrap().expect("two tiles");
        assert_eq!(
            raster.grid,
            GridSpec {
                west: 539_950.0,
                north: 184_050.0,
                pixel_size: 50.0,
                width: 2,
                height: 2,
            }
        );
        assert_eq!(raster.data, vec![42.5, 57.5, 42.5, 57.5]);
    }

    #[test]
    fn keeps_available_elevations_when_the_adjacent_tile_is_absent() {
        let east = zip(&[("TQ48.asc", &ascii_tile(540_000, 180_000, "57.5"))]);
        let outer = zip(&[("data/tq/tq48_OST50GRID_20260529.zip", &east)]);
        let mut terrain = Terrain50::open(Cursor::new(outer)).unwrap();
        let bounds = BoundingBox {
            min_e: 539_950.0,
            min_n: 183_950.0,
            max_e: 540_050.0,
            max_n: 184_000.0,
        };
        let raster = terrain.read_window(&bounds).unwrap().expect("eastern tile");
        assert!(raster.get(0, 0).is_nan());
        assert_eq!(raster.get(1, 0), 57.5);
    }

    #[test]
    fn rejects_invalid_or_oversized_windows_before_reading_tiles() {
        let outer = zip(&[("licence.txt", b"fixture")]);
        let mut terrain = Terrain50::open(Cursor::new(outer)).unwrap();
        for (min_e, min_n, max_e, max_n) in [
            (f64::NAN, 180_000.0, 530_050.0, 180_050.0),
            (530_050.0, 180_000.0, 530_000.0, 180_050.0),
            (530_000.0, 180_000.0, 530_050.0, 180_000.0),
            (0.0, 0.0, 700_000.0, 1_300_000.0),
        ] {
            let bounds = BoundingBox {
                min_e,
                min_n,
                max_e,
                max_n,
            };
            assert!(terrain.read_window(&bounds).is_err(), "{bounds:?}");
        }
    }

    fn ascii_tile(west: u32, south: u32, height: &str) -> Vec<u8> {
        format!(
            "ncols 200\nnrows 200\nxllcorner {west}\nyllcorner {south}\ncellsize 50\n{}",
            format!("{height} ").repeat(40_000)
        )
        .into_bytes()
    }

    #[test]
    fn rejects_a_tile_whose_grid_origin_disagrees_with_its_name() {
        let inner = zip(&[("TQ38.asc", &ascii_tile(540_000, 180_000, "42.5"))]);
        let outer = zip(&[("data/tq/tq38_OST50GRID_20260529.zip", &inner)]);
        let mut terrain = Terrain50::open(Cursor::new(outer)).unwrap();
        assert!(matches!(
            terrain.read_tile(532_000, 186_000),
            Err(TerrainError::UnexpectedGrid(tile)) if tile == "tq38"
        ));
    }

    /// A tile of exactly `len` bytes: the header, blanks, and the last value at the very end.
    fn tile_of_bytes(len: usize) -> Vec<u8> {
        let header = "ncols 200\nnrows 200\nxllcorner 530000\nyllcorner 180000\ncellsize 50\n";
        let values = "1 ".repeat(39_999);
        let body = header.len() + values.len() + 3;
        assert!(len >= body);
        let mut bytes = header.as_bytes().to_vec();
        bytes.extend(vec![b' '; len - body]);
        bytes.extend(values.as_bytes());
        bytes.extend(b"977");
        assert_eq!(bytes.len(), len);
        bytes
    }

    fn read_big_tile(len: usize) -> Result<Option<Raster<f32>>, TerrainError> {
        let inner = zip(&[("TQ38.asc", &tile_of_bytes(len))]);
        let outer = zip(&[("data/tq/tq38_OST50GRID_20260529.zip", &inner)]);
        Terrain50::open(Cursor::new(outer))
            .unwrap()
            .read_tile(532_000, 186_000)
    }

    #[test]
    fn a_member_of_two_mebibytes_is_read_whole_and_a_byte_more_is_too_large() {
        let tile = read_big_tile(2_097_152).unwrap().expect("the tile");
        // The last value is not cut off.
        assert_eq!(tile.get(199, 199), 977.0);
        assert_eq!(tile.get(0, 0), 1.0);
        assert!(matches!(
            read_big_tile(2_097_153),
            Err(TerrainError::MemberTooLarge(name)) if name == "TQ38.asc"
        ));
        assert!(matches!(
            read_big_tile(3_000_000),
            Err(TerrainError::MemberTooLarge(_))
        ));
    }

    #[test]
    fn a_window_of_four_million_cells_is_allowed_and_one_more_is_not() {
        let outer = zip(&[("licence.txt", b"fixture")]);
        let mut terrain = Terrain50::open(Cursor::new(outer)).unwrap();
        let window = |width: f64| BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: width,
            max_n: 100_000.0,
        };
        assert!(terrain.read_window(&window(100_000.0)).unwrap().is_none());
        assert!(matches!(
            terrain.read_window(&window(100_050.0)),
            Err(TerrainError::WindowTooLarge)
        ));
    }

    #[test]
    fn a_window_over_several_tiles_in_both_directions_is_put_together() {
        let tile = |name: &str, west: u32, south: u32, height: &str| {
            let inner = zip(&[(
                &format!("{}.asc", name.to_ascii_uppercase()),
                &ascii_tile(west, south, height),
            )]);
            (format!("data/tq/{name}_OST50GRID_20260529.zip"), inner)
        };
        let tiles = [
            tile("tq28", 520_000, 180_000, "1.0"),
            tile("tq38", 530_000, 180_000, "2.0"),
            tile("tq27", 520_000, 170_000, "3.0"),
            tile("tq37", 530_000, 170_000, "4.0"),
        ];
        let members: Vec<(&str, &[u8])> = tiles
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let mut terrain = Terrain50::open(Cursor::new(zip(&members))).unwrap();
        let bounds = BoundingBox {
            min_e: 529_900.0,
            min_n: 179_900.0,
            max_e: 530_100.0,
            max_n: 180_100.0,
        };
        let raster = terrain.read_window(&bounds).unwrap().unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (4, 4));
        // North-west, north-east, south-west, south-east, as the rows run from the north.
        assert_eq!(raster.get(0, 0), 1.0);
        assert_eq!(raster.get(3, 0), 2.0);
        assert_eq!(raster.get(0, 3), 3.0);
        assert_eq!(raster.get(3, 3), 4.0);
    }

    #[test]
    fn a_kilometre_square_is_named_by_its_hundred_kilometre_letters_and_two_digits() {
        assert_eq!(kilometre_name(532_000, 186_000).as_deref(), Some("tq3286"));
        assert_eq!(kilometre_name(532_999, 186_999).as_deref(), Some("tq3286"));
        assert_eq!(kilometre_name(325_000, 673_000).as_deref(), Some("nt2573"));
        assert_eq!(kilometre_name(0, 0).as_deref(), Some("sv0000"));
        assert_eq!(
            kilometre_name(699_000, 1_299_000).as_deref(),
            Some("jm9999")
        );
        assert_eq!(kilometre_name(700_000, 100_000), None);
        assert_eq!(kilometre_name(100_000, 1_300_000), None);
        assert_eq!(kilometre_name(u32::MAX, 0), None);
    }

    #[test]
    fn a_window_asks_only_the_tiles_it_reaches_into() {
        assert_eq!(tile_span(530_000.0, 540_000.0, 70), 53..54);
        assert_eq!(tile_span(539_950.0, 540_050.0, 70), 53..55);
        assert_eq!(tile_span(690_000.0, 800_000.0, 70), 69..70);
    }

    #[test]
    fn a_ten_kilometre_tile_is_named_by_one_digit_each() {
        assert_eq!(tile_name(53, 18).as_deref(), Some("tq38"));
        assert_eq!(tile_name(0, 0).as_deref(), Some("sv00"));
        assert_eq!(tile_name(69, 129).as_deref(), Some("jm99"));
        assert_eq!(tile_name(70, 0), None);
        assert_eq!(tile_name(0, 130), None);
    }
}
