// SPDX-License-Identifier: AGPL-3.0-or-later

//! The OSNI Open Data 50 m DTM: one CSV of `X,Y,Z` points in the Irish Grid, kept in the cache
//! as a grid of 32-bit floats that a map reads row by row.

use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};

use freemapper_georef::crs::BoundingBox;
use freemapper_sources::raster::{GridSpec, Raster};
use zip::ZipArchive;
use zip::result::ZipError;

const CELL_METRES: f64 = 50.0;
const MAGIC: &[u8; 8] = b"FMNIDTM1";
const HEADER_BYTES: u64 = 32;
/// The CSV of the whole province has 129 MB; more than 256 MiB is refused.
const MAX_CSV_BYTES: u64 = 268_435_456;
const MAX_WINDOW_CELLS: u64 = 4_000_000;

#[derive(Debug, thiserror::Error)]
pub enum DtmError {
    #[error(transparent)]
    Zip(#[from] ZipError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("the archive holds no CSV of the 50 m DTM")]
    NoCsv,
    #[error("the CSV of the 50 m DTM is too large")]
    TooLarge,
    #[error("line {0} of the 50 m DTM is no point X,Y,Z on its 50 m lattice")]
    BadLine(u64),
    #[error("the CSV of the 50 m DTM holds no point")]
    Empty,
    #[error("the stored 50 m DTM grid does not match its lattice")]
    BadGrid,
    #[error("the window must have finite bounds and positive width and height")]
    InvalidWindow,
    #[error("the window exceeds {MAX_WINDOW_CELLS} cells")]
    WindowTooLarge,
}

/// The cells of the grid: their outer edges in the Irish Grid and their count.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lattice {
    pub west: f64,
    pub north: f64,
    pub width: u32,
    pub height: u32,
}

/// The lattice of the OSNI DTM: cell centres from E 188 325 to 366 875 and N 310 025 to 453 175.
pub const PROVINCE: Lattice = Lattice {
    west: 188_300.0,
    north: 453_200.0,
    width: 3572,
    height: 2864,
};

impl Lattice {
    /// The length of the stored grid file.
    pub fn file_bytes(self) -> u64 {
        HEADER_BYTES + 4 * u64::from(self.width) * u64::from(self.height)
    }

    /// The column and row of a cell centre, `None` off the lattice.
    fn cell(self, x: f64, y: f64) -> Option<(u32, u32)> {
        let column = (x - self.west) / CELL_METRES - 0.5;
        let row = (self.north - y) / CELL_METRES - 0.5;
        let whole = |v: f64| v.fract() == 0.0 && v >= 0.0;
        if !(whole(column) && whole(row)) {
            return None;
        }
        let (column, row) = (column as u64, row as u64);
        (column < u64::from(self.width) && row < u64::from(self.height))
            .then_some((column as u32, row as u32))
    }

    fn header(self) -> [u8; 32] {
        let mut header = [0u8; 32];
        header[..8].copy_from_slice(MAGIC);
        header[8..16].copy_from_slice(&self.west.to_le_bytes());
        header[16..24].copy_from_slice(&self.north.to_le_bytes());
        header[24..28].copy_from_slice(&self.width.to_le_bytes());
        header[28..32].copy_from_slice(&self.height.to_le_bytes());
        header
    }
}

/// Reads the CSV from the downloaded ZIP and writes the grid: the header, then the rows from
/// the north as little-endian floats, `NaN` where the CSV has no point (the sea).
pub fn convert<R: Read + Seek>(
    archive: R,
    lattice: Lattice,
    out: &mut impl Write,
) -> Result<(), DtmError> {
    convert_limited(archive, lattice, out, MAX_CSV_BYTES)
}

/// [`convert`] with the largest CSV it reads, counted as it is unpacked: the size the archive
/// declares is not trusted.
fn convert_limited<R: Read + Seek>(
    archive: R,
    lattice: Lattice,
    out: &mut impl Write,
    max_bytes: u64,
) -> Result<(), DtmError> {
    let mut archive = ZipArchive::new(archive)?;
    let mut csv = None;
    for name in archive.file_names() {
        let name = name?;
        if name.to_ascii_lowercase().ends_with(".csv") {
            csv = Some(name.into_owned());
            break;
        }
    }
    let name = csv.ok_or(DtmError::NoCsv)?;
    let member = archive.by_name(&name)?;
    let mut cells = vec![f32::NAN; lattice.width as usize * lattice.height as usize];
    let mut reader = BufReader::new(member.take(max_bytes + 1));
    let (mut line, mut number, mut read, mut points) = (String::new(), 0u64, 0u64, 0u64);
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        read += n as u64;
        if read > max_bytes {
            return Err(DtmError::TooLarge);
        }
        number += 1;
        let text = line.trim();
        if text.is_empty() || (number == 1 && text.eq_ignore_ascii_case("x,y,z")) {
            continue;
        }
        let mut fields = text.split(',').map(|f| f.trim().parse::<f64>());
        let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(DtmError::BadLine(number));
        };
        let Some((column, row)) = lattice.cell(x, y).filter(|_| z.is_finite()) else {
            return Err(DtmError::BadLine(number));
        };
        cells[row as usize * lattice.width as usize + column as usize] = z as f32;
        points += 1;
    }
    if points == 0 {
        return Err(DtmError::Empty);
    }
    out.write_all(&lattice.header())?;
    let bytes: Vec<u8> = cells.iter().flat_map(|z| z.to_le_bytes()).collect();
    out.write_all(&bytes)?;
    Ok(())
}

/// Reads the cells of the stored grid that cover `bounds` (Irish Grid), `NaN` outside the
/// lattice and over the sea.
pub fn read_window<R: Read + Seek>(
    grid_file: &mut R,
    lattice: Lattice,
    bounds: &BoundingBox,
) -> Result<Raster<f32>, DtmError> {
    if ![bounds.min_e, bounds.min_n, bounds.max_e, bounds.max_n]
        .into_iter()
        .all(f64::is_finite)
        || bounds.min_e >= bounds.max_e
        || bounds.min_n >= bounds.max_n
    {
        return Err(DtmError::InvalidWindow);
    }
    let grid = GridSpec::covering(&bounds.snapped_outward(CELL_METRES), CELL_METRES);
    if u64::from(grid.width) * u64::from(grid.height) > MAX_WINDOW_CELLS {
        return Err(DtmError::WindowTooLarge);
    }
    let mut header = [0u8; 32];
    grid_file.seek(SeekFrom::Start(0))?;
    grid_file.read_exact(&mut header)?;
    if header != lattice.header() || grid_file.seek(SeekFrom::End(0))? != lattice.file_bytes() {
        return Err(DtmError::BadGrid);
    }
    let mut raster = Raster::filled(grid, f32::NAN);
    // The window in columns and rows of the lattice; the lattice edges lie on the 50 m steps.
    let first_column = ((grid.west - lattice.west) / CELL_METRES).round() as i64;
    let first_row = ((lattice.north - grid.north) / CELL_METRES).round() as i64;
    let columns =
        first_column.max(0)..(first_column + i64::from(grid.width)).min(i64::from(lattice.width));
    if columns.is_empty() {
        return Ok(raster);
    }
    let mut row_bytes = vec![0u8; 4 * (columns.end - columns.start) as usize];
    for y in 0..grid.height {
        let row = first_row + i64::from(y);
        if !(0..i64::from(lattice.height)).contains(&row) {
            continue;
        }
        let offset = HEADER_BYTES as i64 + 4 * (row * i64::from(lattice.width) + columns.start);
        grid_file.seek(SeekFrom::Start(offset as u64))?;
        grid_file.read_exact(&mut row_bytes)?;
        for (i, chunk) in row_bytes.as_chunks::<4>().0.iter().enumerate() {
            let z = f32::from_le_bytes(*chunk);
            let x = (columns.start - first_column) as u32 + i as u32;
            raster.set(x, y, z);
        }
    }
    Ok(raster)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    /// Four columns and three rows, cell centres E 1 025 to 1 175 and N 2 125 to 2 025.
    const SMALL: Lattice = Lattice {
        west: 1_000.0,
        north: 2_150.0,
        width: 4,
        height: 3,
    };

    pub(crate) fn zip(name: &str, text: &str) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(text.as_bytes()).unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn converted(text: &str) -> Result<Vec<u8>, DtmError> {
        let mut out = Vec::new();
        convert(
            Cursor::new(zip("OSNI_OpenData_50m_DTM.csv", text)),
            SMALL,
            &mut out,
        )?;
        Ok(out)
    }

    fn window(grid: Vec<u8>, min_e: f64, min_n: f64, max_e: f64, max_n: f64) -> Raster<f32> {
        read_window(
            &mut Cursor::new(grid),
            SMALL,
            &BoundingBox {
                min_e,
                min_n,
                max_e,
                max_n,
            },
        )
        .unwrap()
    }

    #[test]
    fn the_points_become_cells_and_the_missing_ones_stay_empty() {
        let grid = converted("X,Y,Z\n1025,2125,-0.5800\r\n1175,2025,12.25\n1075,2075,3\n").unwrap();
        assert_eq!(grid.len() as u64, SMALL.file_bytes());
        assert_eq!(&grid[..8], MAGIC);
        let raster = window(grid, 1_000.0, 2_000.0, 1_200.0, 2_150.0);
        assert_eq!(
            raster.grid,
            GridSpec {
                west: 1_000.0,
                north: 2_150.0,
                pixel_size: 50.0,
                width: 4,
                height: 3,
            }
        );
        assert_eq!(raster.get(0, 0), -0.58);
        assert_eq!(raster.get(3, 2), 12.25);
        assert_eq!(raster.get(1, 1), 3.0);
        assert!(raster.get(1, 0).is_nan());
    }

    #[test]
    fn a_window_beyond_the_lattice_is_empty_there() {
        let grid = converted("X,Y,Z\n1025,2125,1\n1175,2125,4\n").unwrap();
        // Two cells to the west of the lattice and one beyond its north edge.
        let raster = window(grid.clone(), 920.0, 2_110.0, 1_040.0, 2_190.0);
        assert_eq!((raster.grid.west, raster.grid.north), (900.0, 2_200.0));
        assert_eq!((raster.grid.width, raster.grid.height), (3, 2));
        assert!(raster.get(0, 1).is_nan() && raster.get(1, 1).is_nan());
        assert_eq!(raster.get(2, 1), 1.0);
        assert!(raster.get(2, 0).is_nan());
        // East of the lattice altogether.
        let raster = window(grid, 1_300.0, 2_000.0, 1_400.0, 2_100.0);
        assert!(raster.data.iter().all(|z| z.is_nan()));
    }

    #[test]
    fn a_point_off_the_lattice_or_a_broken_line_is_refused_with_its_number() {
        for (text, line) in [
            ("X,Y,Z\n1030,2125,1\n", 2),
            ("X,Y,Z\n1025,2125,1\n1225,2125,1\n", 3),
            ("X,Y,Z\n1025,1975,1\n", 2),
            ("X,Y,Z\n1025,2125\n", 2),
            ("X,Y,Z\n1025,2125,1,4\n", 2),
            ("X,Y,Z\n1025,2125,NaN\n", 2),
            ("X,Y,Z\n1025,2125,high\n", 2),
        ] {
            assert!(
                matches!(converted(text), Err(DtmError::BadLine(n)) if n == line),
                "{text:?}"
            );
        }
    }

    fn converted_limited(text: &str, max: u64) -> Result<Vec<u8>, DtmError> {
        let mut out = Vec::new();
        convert_limited(Cursor::new(zip("dtm.csv", text)), SMALL, &mut out, max)?;
        Ok(out)
    }

    #[test]
    fn a_csv_up_to_the_limit_is_read_whole_and_a_byte_more_is_too_large() {
        // Without a closing line break: a cut-off last byte would change the height.
        let text = "X,Y,Z\n1025,2125,12";
        let max = text.len() as u64;
        let grid = converted_limited(text, max).unwrap();
        let raster = window(grid, 1_000.0, 2_100.0, 1_050.0, 2_150.0);
        assert_eq!(raster.get(0, 0), 12.0);
        assert!(matches!(
            converted_limited(text, max - 1),
            Err(DtmError::TooLarge)
        ));
        assert!(matches!(
            converted_limited(&format!("{text}5"), max),
            Err(DtmError::TooLarge)
        ));
    }

    #[test]
    fn a_csv_without_a_header_starts_with_its_first_point() {
        let grid = converted("1025,2125,7\n1075,2125,8\n").unwrap();
        let raster = window(grid, 1_000.0, 2_100.0, 1_100.0, 2_150.0);
        assert_eq!((raster.get(0, 0), raster.get(1, 0)), (7.0, 8.0));
        // A header further down is no point.
        assert!(matches!(
            converted("1025,2125,7\nX,Y,Z\n"),
            Err(DtmError::BadLine(2))
        ));
    }

    #[test]
    fn a_window_of_four_million_cells_is_allowed_and_one_more_row_is_not() {
        let grid = converted("X,Y,Z\n1025,2125,1\n").unwrap();
        let bounds = |max_n: f64| BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 100_000.0,
            max_n,
        };
        let raster =
            read_window(&mut Cursor::new(grid.clone()), SMALL, &bounds(100_000.0)).unwrap();
        assert_eq!(raster.data.len(), 4_000_000);
        assert!(matches!(
            read_window(&mut Cursor::new(grid), SMALL, &bounds(100_050.0)),
            Err(DtmError::WindowTooLarge)
        ));
    }

    #[test]
    fn an_archive_without_points_or_without_a_csv_is_refused() {
        assert!(matches!(converted("X,Y,Z\n"), Err(DtmError::Empty)));
        let mut out = Vec::new();
        let result = convert(Cursor::new(zip("readme.txt", "x")), SMALL, &mut out);
        assert!(matches!(result, Err(DtmError::NoCsv)), "{result:?}");
        assert!(out.is_empty());
    }

    #[test]
    fn a_grid_of_another_lattice_or_length_is_refused() {
        let grid = converted("X,Y,Z\n1025,2125,1\n").unwrap();
        let bounds = BoundingBox {
            min_e: 1_000.0,
            min_n: 2_000.0,
            max_e: 1_100.0,
            max_n: 2_100.0,
        };
        let other = Lattice { width: 5, ..SMALL };
        let result = read_window(&mut Cursor::new(grid.clone()), other, &bounds);
        assert!(matches!(result, Err(DtmError::BadGrid)), "{result:?}");
        let short = grid[..grid.len() - 1].to_vec();
        let result = read_window(&mut Cursor::new(short), SMALL, &bounds);
        assert!(matches!(result, Err(DtmError::BadGrid)), "{result:?}");
    }

    #[test]
    fn invalid_or_oversized_windows_are_refused() {
        let grid = converted("X,Y,Z\n1025,2125,1\n").unwrap();
        for (min_e, min_n, max_e, max_n) in [
            (f64::NAN, 0.0, 100.0, 100.0),
            (100.0, 0.0, 100.0, 100.0),
            (0.0, 100.0, 100.0, 0.0),
            (0.0, 0.0, 100_050.0, 100_000.0),
        ] {
            let bounds = BoundingBox {
                min_e,
                min_n,
                max_e,
                max_n,
            };
            assert!(
                read_window(&mut Cursor::new(grid.clone()), SMALL, &bounds).is_err(),
                "{bounds:?}"
            );
        }
    }

    #[test]
    fn the_province_lattice_holds_the_corners_of_the_osni_data() {
        assert_eq!(PROVINCE.cell(188_325.0, 453_175.0), Some((0, 0)));
        assert_eq!(PROVINCE.cell(366_875.0, 310_025.0), Some((3571, 2863)));
        assert_eq!(PROVINCE.cell(314_925.0, 450_025.0), Some((2532, 63)));
        assert_eq!(PROVINCE.cell(366_925.0, 310_025.0), None);
        assert_eq!(PROVINCE.cell(188_275.0, 310_025.0), None);
        assert_eq!(PROVINCE.file_bytes(), 32 + 4 * 3572 * 2864);
    }
}
