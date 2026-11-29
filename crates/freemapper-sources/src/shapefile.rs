// SPDX-License-Identifier: AGPL-3.0-or-later

//! The polygons of an ESRI Shapefile: the shapes of the `.shp` with the text fields of the
//! `.dbf`, cut to a box. Read are the polygon types (with or without heights and measures, of
//! which only x and y are kept); the index file `.shx` is not needed.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

use crate::crs::BoundingBox;

/// A closed ring of `[x, y]`.
pub type Ring = Vec<[f64; 2]>;
/// A polygon: its outer ring first, then its holes.
pub type Polygon = Vec<Ring>;

/// One record: the DBF fields by their name as written (values trimmed, empty ones left out)
/// and its polygons, each a list of closed rings of `[x, y]`, the outer ring first.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapeRecord {
    pub fields: BTreeMap<String, String>,
    pub polygons: Vec<Polygon>,
}

/// The polygon records whose box (in the record header) meets `bbox`. The i-th shape belongs
/// to the i-th row of the table; a row flagged deleted is left out with its shape, and so is a
/// null shape.
pub fn polygons_in(shp: &[u8], dbf: &[u8], bbox: &BoundingBox) -> Result<Vec<ShapeRecord>, String> {
    polygons_in_reader(shp, std::io::Cursor::new(dbf), bbox)
}

/// [`polygons_in`] for a `.shp` read from `shp` record by record and a `.dbf` of which only the
/// rows of the kept records are read, so that files of a gigabyte are never held in memory
/// (swissTLM3D has Shapefiles of 1.5 GB and tables of 1.2 GB); wrap a `.shp` file in a
/// `BufReader`.
pub fn polygons_in_reader(
    mut shp: impl Read,
    mut dbf: impl Read + Seek,
    bbox: &BoundingBox,
) -> Result<Vec<ShapeRecord>, String> {
    let table = Table::open(&mut dbf)?;
    let mut header = [0_u8; FILE_HEADER];
    if read_up_to(&mut shp, &mut header)? < FILE_HEADER || be_i32(&header, 0) != Some(FILE_CODE) {
        return Err("not a Shapefile (no file code 9994)".to_string());
    }
    // The header is 100 bytes long here, so its shape type is always there.
    polygon_type(i32::from_le_bytes([
        header[32], header[33], header[34], header[35],
    ]))?;
    let mut records = Vec::new();
    let mut content = Vec::new();
    let mut index = 0_usize;
    loop {
        let number = index + 1;
        let cut = || format!("record {number}: the file ends inside it");
        let mut head = [0_u8; RECORD_HEADER];
        match read_up_to(&mut shp, &mut head)? {
            0 => break,
            RECORD_HEADER => {}
            _ => return Err(cut()),
        }
        // The length counts 16-bit words of the content, after the 8 bytes of the header.
        let words = be_i32(&head, 4).ok_or_else(cut)?;
        let length = usize::try_from(words)
            .ok()
            .and_then(|w| w.checked_mul(2))
            .ok_or_else(|| format!("record {number}: a length of {words} words"))?;
        if length > MAX_RECORD_BYTES {
            return Err(format!(
                "record {number}: a content of {length} bytes is more than a record may have"
            ));
        }
        content.resize(length, 0);
        if read_up_to(&mut shp, &mut content)? < length {
            return Err(cut());
        }
        if index >= table.rows {
            return Err(format!(
                "the table has {} rows for more shapes than that",
                table.rows
            ));
        }
        if let Some(polygons) =
            shape(&content, bbox).map_err(|e| format!("record {number}: {e}"))?
        {
            let row = table.row(&mut dbf, index)?;
            if !Table::deleted(&row) {
                records.push(ShapeRecord {
                    fields: table.fields(&row),
                    polygons,
                });
            }
        }
        index += 1;
    }
    Ok(records)
}

/// Fills `buffer` from `reader` as far as the reader goes; the bytes read.
fn read_up_to(reader: &mut impl Read, buffer: &mut [u8]) -> Result<usize, String> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(format!("the file cannot be read: {e}")),
        }
    }
    Ok(filled)
}

/// The box of all shapes in the header of a `.shp` (its first 100 bytes), in the units of the
/// file; `None` for a header that is too short or has another file code.
pub fn header_box(header: &[u8]) -> Option<BoundingBox> {
    if be_i32(header, 0) != Some(FILE_CODE) {
        return None;
    }
    Some(BoundingBox {
        min_e: le_f64(header, 36)?,
        min_n: le_f64(header, 44)?,
        max_e: le_f64(header, 52)?,
        max_n: le_f64(header, 60)?,
    })
}

/// The longest record content [`polygons_in_reader`] allocates. A real record is a few
/// megabytes at most; a length in the header of a file from a server is not trusted with more.
const MAX_RECORD_BYTES: usize = 256 << 20;

/// The file code at the start of a `.shp`.
const FILE_CODE: i32 = 9994;
/// The bytes of the file header and of a record header.
const FILE_HEADER: usize = 100;
const RECORD_HEADER: usize = 8;
/// The bytes of a polygon record before its part indices: type, box, part and point count.
const POLYGON_HEADER: usize = 44;

fn be_i32(bytes: &[u8], at: usize) -> Option<i32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(i32::from_be_bytes(four.try_into().ok()?))
}

fn le_i32(bytes: &[u8], at: usize) -> Option<i32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(i32::from_le_bytes(four.try_into().ok()?))
}

fn le_f64(bytes: &[u8], at: usize) -> Option<f64> {
    let eight = bytes.get(at..at.checked_add(8)?)?;
    Some(f64::from_le_bytes(eight.try_into().ok()?))
}

/// Whether shapes of `shape_type` are read: `Ok(false)` for the null shape, an error for a
/// type that is no polygon.
fn polygon_type(shape_type: i32) -> Result<bool, String> {
    match shape_type {
        0 => Ok(false),
        // Polygon, PolygonZ, PolygonM: the x and y of all three start the same way.
        5 | 15 | 25 => Ok(true),
        other => Err(format!("shape type {other} is not a polygon")),
    }
}

/// The polygons of one record content; `None` for a null shape and for one whose box does not
/// meet `bbox` (its points are not read then).
fn shape(content: &[u8], bbox: &BoundingBox) -> Result<Option<Vec<Polygon>>, String> {
    let cut = || "its content is shorter than its counts say".to_string();
    if !polygon_type(le_i32(content, 0).ok_or_else(cut)?)? {
        return Ok(None);
    }
    let corner = |i: usize| le_f64(content, 4 + 8 * i).ok_or_else(cut);
    let (min_x, min_y, max_x, max_y) = (corner(0)?, corner(1)?, corner(2)?, corner(3)?);
    if max_x < bbox.min_e || min_x > bbox.max_e || max_y < bbox.min_n || min_y > bbox.max_n {
        return Ok(None);
    }
    let count = |at: usize| {
        le_i32(content, at)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(cut)
    };
    let (parts, points) = (count(36)?, count(40)?);
    let first_point = parts
        .checked_mul(4)
        .and_then(|n| n.checked_add(POLYGON_HEADER))
        .ok_or_else(cut)?;
    let end = points
        .checked_mul(16)
        .and_then(|n| n.checked_add(first_point))
        .ok_or_else(cut)?;
    if end > content.len() {
        return Err(cut());
    }
    let mut starts = Vec::with_capacity(parts + 1);
    for part in 0..parts {
        let start = count(POLYGON_HEADER + 4 * part)?;
        if start > points || starts.last().is_some_and(|last| *last > start) {
            return Err(format!("part {part} starts at point {start} of {points}"));
        }
        starts.push(start);
    }
    starts.push(points);
    let mut rings = Vec::with_capacity(parts);
    for pair in starts.windows(2) {
        let mut ring = Vec::with_capacity(pair[1] - pair[0] + 1);
        for point in pair[0]..pair[1] {
            let at = first_point + 16 * point;
            ring.push([
                le_f64(content, at).ok_or_else(cut)?,
                le_f64(content, at + 8).ok_or_else(cut)?,
            ]);
        }
        if ring.first() != ring.last() {
            ring.push(ring[0]);
        }
        if ring.len() >= 4 {
            rings.push(ring);
        }
    }
    Ok(Some(polygons_of(rings)))
}

/// Twice the signed area of a closed ring: negative for a clockwise ring.
fn doubled_area(ring: &[[f64; 2]]) -> f64 {
    ring.windows(2)
        .map(|pair| pair[0][0] * pair[1][1] - pair[1][0] * pair[0][1])
        .sum()
}

/// Whether `point` lies inside the closed `ring` (even-odd).
fn holds(ring: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut inside = false;
    for pair in ring.windows(2) {
        let ([x1, y1], [x2, y2]) = (pair[0], pair[1]);
        if (y1 > point[1]) != (y2 > point[1])
            && point[0] < (x2 - x1) * (point[1] - y1) / (y2 - y1) + x1
        {
            inside = !inside;
        }
    }
    inside
}

/// The rings of a record as polygons: a clockwise ring is an outer ring; a counter-clockwise
/// ring is a hole of the smallest outer ring that holds its first point, and an outer ring
/// itself when none does.
fn polygons_of(rings: Vec<Ring>) -> Vec<Polygon> {
    let (outer, holes): (Vec<_>, Vec<_>) = rings
        .into_iter()
        .partition(|ring| doubled_area(ring) <= 0.0);
    let mut polygons: Vec<Polygon> = outer.into_iter().map(|ring| vec![ring]).collect();
    let outer_count = polygons.len();
    for hole in holes {
        let home = (0..outer_count)
            .filter(|&i| holds(&polygons[i][0], hole[0]))
            .min_by(|&a, &b| {
                doubled_area(&polygons[a][0])
                    .abs()
                    .total_cmp(&doubled_area(&polygons[b][0]).abs())
            });
        match home {
            Some(i) => polygons[i].push(hole),
            None => polygons.push(vec![hole]),
        }
    }
    polygons
}

/// The table of a `.dbf`: where its rows are and what its columns are called. The rows stay in
/// the file: a table of a gigabyte (the buildings of swissTLM3D) is never held in memory, a row
/// is read when its shape is kept.
#[derive(Debug)]
struct Table {
    rows: usize,
    first_row: usize,
    row_length: usize,
    /// Name, offset in the row, length.
    columns: Vec<(String, usize, usize)>,
}

impl Table {
    /// The table of `dbf`: its header read from the start, its size checked against its rows.
    fn open(dbf: &mut (impl Read + Seek)) -> Result<Self, String> {
        let short = || "not a dBASE table (too short)".to_string();
        let io = |e: std::io::Error| format!("the table cannot be read: {e}");
        let len = dbf.seek(SeekFrom::End(0)).map_err(io)?;
        dbf.seek(SeekFrom::Start(0)).map_err(io)?;
        let mut start = [0_u8; 12];
        if read_up_to(dbf, &mut start)? < start.len() {
            return Err(short());
        }
        let rows = u32::from_le_bytes([start[4], start[5], start[6], start[7]]);
        let rows = usize::try_from(rows).map_err(|_| short())?;
        let first_row = usize::from(u16::from_le_bytes([start[8], start[9]]));
        let row_length = usize::from(u16::from_le_bytes([start[10], start[11]]));
        if first_row < 33 || row_length == 0 || first_row as u64 > len {
            return Err("not a dBASE table (its header does not fit)".to_string());
        }
        let needed = rows
            .checked_mul(row_length)
            .and_then(|n| n.checked_add(first_row));
        if needed.is_none_or(|n| n as u64 > len) {
            return Err(format!(
                "the table says {rows} rows of {row_length} bytes and is shorter than that"
            ));
        }
        // The header, from the start of the file to the first row.
        dbf.seek(SeekFrom::Start(0)).map_err(io)?;
        let mut header = vec![0_u8; first_row];
        dbf.read_exact(&mut header).map_err(io)?;
        let mut columns = Vec::new();
        // The first byte of a row is its deletion flag.
        let mut offset = 1;
        for descriptor in header[32..].as_chunks::<32>().0 {
            if descriptor[0] == 0x0D {
                break;
            }
            let name: Vec<u8> = descriptor[..11]
                .iter()
                .copied()
                .take_while(|b| *b != 0)
                .collect();
            let length = usize::from(descriptor[16]);
            columns.push((
                String::from_utf8_lossy(&name).trim().to_string(),
                offset,
                length,
            ));
            offset += length;
        }
        if offset > row_length {
            return Err("the columns of the table are longer than its rows".to_string());
        }
        Ok(Self {
            rows,
            first_row,
            row_length,
            columns,
        })
    }

    /// The bytes of row `index`, read from the file.
    fn row(&self, dbf: &mut (impl Read + Seek), index: usize) -> Result<Vec<u8>, String> {
        let io = |e: std::io::Error| format!("the table cannot be read: {e}");
        let start = (self.first_row as u64) + (index as u64) * (self.row_length as u64);
        dbf.seek(SeekFrom::Start(start)).map_err(io)?;
        let mut row = vec![0_u8; self.row_length];
        dbf.read_exact(&mut row).map_err(io)?;
        Ok(row)
    }

    fn deleted(row: &[u8]) -> bool {
        row[0] == b'*'
    }

    fn fields(&self, row: &[u8]) -> BTreeMap<String, String> {
        self.columns
            .iter()
            .filter_map(|(name, offset, length)| {
                let text = decode(&row[*offset..offset + length]);
                let text = text.trim_matches(|c: char| c == ' ' || c == '\0');
                (!text.is_empty()).then(|| (name.clone(), text.to_string()))
            })
            .collect()
    }
}

/// The text of a field: UTF-8 when it is, else Latin-1, the code page of the older tables that
/// come without a `.cpg` (NRW's water protection areas). One byte is one character there, so
/// an umlaut survives that UTF-8 would turn into a replacement character.
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

#[cfg(any(test, feature = "testing"))]
pub mod test_support {
    use super::Ring;

    /// The fields and the rings of one record of [`shape_files`].
    pub type Entry<'a> = (&'a [(&'a str, &'a str)], &'a [Ring]);

    /// A `.shp` and a `.dbf` with one record per entry: its fields and its rings as given. An
    /// entry without rings is a null shape. The columns are those of all entries, in the order
    /// they first appear, as wide as their longest value.
    pub fn shape_files(records: &[Entry<'_>]) -> (Vec<u8>, Vec<u8>) {
        let mut shp = vec![0_u8; 100];
        shp[..4].copy_from_slice(&9994_i32.to_be_bytes());
        shp[28..32].copy_from_slice(&1000_i32.to_le_bytes());
        shp[32..36].copy_from_slice(&5_i32.to_le_bytes());
        for (number, (_, rings)) in records.iter().enumerate() {
            let mut content = Vec::new();
            if rings.is_empty() {
                content.extend_from_slice(&0_i32.to_le_bytes());
            } else {
                let points: Vec<[f64; 2]> = rings.iter().flatten().copied().collect();
                let fold = |pick: fn(f64, f64) -> f64, axis: usize, start: f64| {
                    points.iter().fold(start, |acc, p| pick(acc, p[axis]))
                };
                content.extend_from_slice(&5_i32.to_le_bytes());
                for corner in [
                    fold(f64::min, 0, f64::INFINITY),
                    fold(f64::min, 1, f64::INFINITY),
                    fold(f64::max, 0, f64::NEG_INFINITY),
                    fold(f64::max, 1, f64::NEG_INFINITY),
                ] {
                    content.extend_from_slice(&corner.to_le_bytes());
                }
                content.extend_from_slice(&(rings.len() as i32).to_le_bytes());
                content.extend_from_slice(&(points.len() as i32).to_le_bytes());
                let mut start = 0_i32;
                for ring in *rings {
                    content.extend_from_slice(&start.to_le_bytes());
                    start += ring.len() as i32;
                }
                for point in &points {
                    content.extend_from_slice(&point[0].to_le_bytes());
                    content.extend_from_slice(&point[1].to_le_bytes());
                }
            }
            shp.extend_from_slice(&(number as i32 + 1).to_be_bytes());
            shp.extend_from_slice(&((content.len() / 2) as i32).to_be_bytes());
            shp.extend_from_slice(&content);
        }
        let words = (shp.len() / 2) as i32;
        shp[24..28].copy_from_slice(&words.to_be_bytes());

        let mut columns: Vec<(&str, usize)> = Vec::new();
        for (fields, _) in records {
            for (name, value) in *fields {
                match columns.iter_mut().find(|(known, _)| known == name) {
                    Some((_, width)) => *width = (*width).max(value.len()),
                    None => columns.push((name, value.len().max(1))),
                }
            }
        }
        let header = 32 + 32 * columns.len() + 1;
        let row = 1 + columns.iter().map(|(_, width)| width).sum::<usize>();
        let mut dbf = vec![0_u8; 32];
        dbf[0] = 3;
        dbf[4..8].copy_from_slice(&(records.len() as u32).to_le_bytes());
        dbf[8..10].copy_from_slice(&(header as u16).to_le_bytes());
        dbf[10..12].copy_from_slice(&(row as u16).to_le_bytes());
        for (name, width) in &columns {
            let mut descriptor = [0_u8; 32];
            descriptor[..name.len()].copy_from_slice(name.as_bytes());
            descriptor[11] = b'C';
            descriptor[16] = *width as u8;
            dbf.extend_from_slice(&descriptor);
        }
        dbf.push(0x0D);
        for (fields, _) in records {
            dbf.push(b' ');
            for (name, width) in &columns {
                let value = fields
                    .iter()
                    .find(|(known, _)| known == name)
                    .map_or("", |(_, value)| *value);
                dbf.extend_from_slice(value.as_bytes());
                dbf.extend(std::iter::repeat_n(b' ', width - value.len()));
            }
        }
        dbf.push(0x1A);
        (shp, dbf)
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_latin_1_field_keeps_its_umlauts() {
        assert_eq!(decode(b"D\xfcsterm\xfchle"), "Düstermühle");
        assert_eq!(decode("Düstermühle".as_bytes()), "Düstermühle");
    }

    use super::test_support::{Entry, shape_files};
    use super::*;

    const ALL: BoundingBox = BoundingBox {
        min_e: -1e9,
        min_n: -1e9,
        max_e: 1e9,
        max_n: 1e9,
    };

    /// A square with the corners (`x`, `y`) and (`x + side`, `y + side`), clockwise.
    fn square(x: f64, y: f64, side: f64) -> Vec<[f64; 2]> {
        vec![
            [x, y],
            [x, y + side],
            [x + side, y + side],
            [x + side, y],
            [x, y],
        ]
    }

    /// The same square counter-clockwise: a hole.
    fn hole(x: f64, y: f64, side: f64) -> Vec<[f64; 2]> {
        let mut ring = square(x, y, side);
        ring.reverse();
        ring
    }

    #[test]
    fn a_polygon_with_a_hole_keeps_its_rings() {
        let rings = [square(0.0, 0.0, 10.0), hole(4.0, 4.0, 2.0)];
        let (shp, dbf) = shape_files(&[(&[("oid", "A"), ("nutzart", "Wald")], &rings)]);
        let records = polygons_in(&shp, &dbf, &ALL).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].polygons.len(), 1);
        assert_eq!(records[0].polygons[0].len(), 2);
        assert_eq!(records[0].polygons[0][0].len(), 5);
        assert_eq!(records[0].polygons[0][0], square(0.0, 0.0, 10.0));
        assert_eq!(records[0].fields["nutzart"], "Wald");
        assert_eq!(records[0].fields["oid"], "A");
    }

    #[test]
    fn two_outer_rings_are_two_polygons() {
        let rings = [square(0.0, 0.0, 10.0), square(20.0, 0.0, 10.0)];
        let (shp, dbf) = shape_files(&[(&[("oid", "A")], &rings)]);
        let records = polygons_in(&shp, &dbf, &ALL).unwrap();
        assert_eq!(records[0].polygons.len(), 2);
        assert_eq!(records[0].polygons[1][0], square(20.0, 0.0, 10.0));
    }

    #[test]
    fn a_hole_belongs_to_the_ring_that_holds_it() {
        let rings = [
            square(0.0, 0.0, 10.0),
            square(20.0, 0.0, 10.0),
            hole(24.0, 4.0, 2.0),
        ];
        let (shp, dbf) = shape_files(&[(&[("oid", "A")], &rings)]);
        let records = polygons_in(&shp, &dbf, &ALL).unwrap();
        assert_eq!(records[0].polygons[0].len(), 1);
        assert_eq!(records[0].polygons[1].len(), 2);
    }

    #[test]
    fn records_outside_the_box_are_left_out() {
        let (a, b) = ([square(0.0, 0.0, 10.0)], [square(100.0, 100.0, 10.0)]);
        let (shp, dbf) = shape_files(&[(&[("oid", "A")], &a), (&[("oid", "B")], &b)]);
        let bbox = BoundingBox {
            min_e: 105.0,
            min_n: 105.0,
            max_e: 120.0,
            max_n: 120.0,
        };
        let records = polygons_in(&shp, &dbf, &bbox).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].fields["oid"], "B");
    }

    #[test]
    fn umlauts_and_padding_are_read() {
        let rings = [square(0.0, 0.0, 10.0)];
        let first: &[(&str, &str)] = &[
            ("nutzart", "Sport-, Freizeit- und Erholungsfläche"),
            ("name", ""),
        ];
        // The second row makes the columns wider than the values of the first.
        let second: &[(&str, &str)] = &[
            (
                "nutzart",
                "Fläche besonderer funktionaler Prägung, die sehr lang ist",
            ),
            ("name", "Stadtpark"),
        ];
        let (shp, dbf) = shape_files(&[(first, &rings), (second, &rings)]);
        let records = polygons_in(&shp, &dbf, &ALL).unwrap();
        assert_eq!(
            records[0].fields["nutzart"],
            "Sport-, Freizeit- und Erholungsfläche"
        );
        assert!(!records[0].fields.contains_key("name"));
        assert_eq!(records[1].fields["name"], "Stadtpark");
    }

    #[test]
    fn a_deleted_row_and_a_null_shape_are_left_out() {
        let rings = [square(0.0, 0.0, 10.0)];
        let none: &[Vec<[f64; 2]>] = &[];
        let (shp, mut dbf) = shape_files(&[
            (&[("oid", "A")], &rings),
            (&[("oid", "B")], none),
            (&[("oid", "C")], &rings),
        ]);
        // Flag the first row deleted: the first byte of the first record.
        let header = usize::from(u16::from_le_bytes([dbf[8], dbf[9]]));
        dbf[header] = b'*';
        let records = polygons_in(&shp, &dbf, &ALL).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].fields["oid"], "C");
    }

    #[test]
    fn a_file_cut_short_is_an_error() {
        let rings = [square(0.0, 0.0, 10.0)];
        let (shp, dbf) = shape_files(&[(&[("oid", "A")], &rings), (&[("oid", "B")], &rings)]);
        let cut = &shp[..shp.len() - 20];
        let error = polygons_in(cut, &dbf, &ALL).unwrap_err();
        assert!(error.contains("record 2"), "{error}");
        // The table is cut short as well: one row for two shapes.
        let (_, one_row) = shape_files(&[(&[("oid", "A")], &rings)]);
        let error = polygons_in(&shp, &one_row, &ALL).unwrap_err();
        assert!(error.contains("1 rows for"), "{error}");
        // Neither file is a Shapefile at all.
        assert!(polygons_in(b"<html>", &dbf, &ALL).is_err());
        assert!(polygons_in(&shp, b"<html>", &ALL).is_err());
    }

    #[test]
    fn a_count_that_reaches_past_the_record_is_an_error() {
        let rings = [square(0.0, 0.0, 10.0)];
        let (mut shp, dbf) = shape_files(&[(&[("oid", "A")], &rings)]);
        // The number of points of the first record (after header, type, box and part count).
        let points = 100 + 8 + 4 + 32 + 4;
        shp[points..points + 4].copy_from_slice(&1_000_000_i32.to_le_bytes());
        let error = polygons_in(&shp, &dbf, &ALL).unwrap_err();
        assert!(error.contains("record 1"), "{error}");
    }

    /// A reader that gives one byte at a time and one interruption first: the records are
    /// put together from whatever sizes the file system answers.
    struct Dribble<'a> {
        bytes: &'a [u8],
        interrupted: bool,
    }

    impl Read for Dribble<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            if !self.interrupted {
                self.interrupted = true;
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            let Some((first, rest)) = self.bytes.split_first() else {
                return Ok(0);
            };
            buffer[0] = *first;
            self.bytes = rest;
            Ok(1)
        }
    }

    #[test]
    fn a_reader_gives_the_records_of_the_slice_whatever_sizes_it_answers() {
        let rings = [square(0.0, 0.0, 10.0), hole(4.0, 4.0, 2.0)];
        let other = [square(100.0, 100.0, 10.0)];
        let (shp, dbf) = shape_files(&[(&[("oid", "A")], &rings), (&[("oid", "B")], &other)]);
        let slice = polygons_in(&shp, &dbf, &ALL).unwrap();
        let dribbled = polygons_in_reader(
            Dribble {
                bytes: &shp,
                interrupted: false,
            },
            std::io::Cursor::new(&dbf),
            &ALL,
        )
        .unwrap();
        assert_eq!(dribbled, slice);
        assert_eq!(dribbled.len(), 2);
    }

    /// A table that counts the bytes read from it.
    struct Counting<'a> {
        inner: std::io::Cursor<&'a [u8]>,
        read: usize,
    }

    impl Read for Counting<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buffer)?;
            self.read += n;
            Ok(n)
        }
    }

    impl Seek for Counting<'_> {
        fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
            self.inner.seek(to)
        }
    }

    /// The bytes of a table: the header with `columns` (name, length), `rows` as it says, rows
    /// of `row_length` bytes, and `held` rows in the file.
    fn table_bytes(rows: u32, row_length: u16, columns: &[(&str, u8)], held: usize) -> Vec<u8> {
        let first_row = 32 + 32 * columns.len() + 1;
        let mut bytes = vec![0_u8; 32];
        bytes[0] = 3;
        bytes[4..8].copy_from_slice(&rows.to_le_bytes());
        bytes[8..10].copy_from_slice(&(first_row as u16).to_le_bytes());
        bytes[10..12].copy_from_slice(&row_length.to_le_bytes());
        for (name, length) in columns {
            let mut descriptor = [0_u8; 32];
            descriptor[..name.len()].copy_from_slice(name.as_bytes());
            descriptor[11] = b'C';
            descriptor[16] = *length;
            bytes.extend_from_slice(&descriptor);
        }
        bytes.push(0x0D);
        bytes.extend(std::iter::repeat_n(b' ', held * usize::from(row_length)));
        bytes
    }

    fn open(bytes: &[u8]) -> Result<Table, String> {
        Table::open(&mut std::io::Cursor::new(bytes))
    }

    #[test]
    fn a_table_is_refused_by_the_first_thing_that_does_not_fit() {
        let good = table_bytes(2, 6, &[("A", 5)], 2);
        let table = open(&good).unwrap();
        assert_eq!((table.rows, table.row_length, table.first_row), (2, 6, 65));
        assert_eq!(table.columns, [("A".to_string(), 1, 5)]);
        // Less than the 12 bytes that say what the table is, and exactly those 12 bytes.
        assert!(open(&good[..11]).unwrap_err().contains("too short"));
        assert!(
            open(&good[..12])
                .unwrap_err()
                .contains("header does not fit")
        );
        // A header that begins after the end of the file, and one that ends with it.
        let mut late = good.clone();
        late[8..10].copy_from_slice(&((good.len() + 1) as u16).to_le_bytes());
        assert!(open(&late).unwrap_err().contains("header does not fit"));
        let none = table_bytes(0, 1, &[], 0);
        assert_eq!(none.len(), 33);
        assert_eq!(open(&none).unwrap().rows, 0);
        // The first row cannot begin inside the 32 bytes of the start, and a row has a length.
        let mut inside = none.clone();
        inside[8..10].copy_from_slice(&32_u16.to_le_bytes());
        assert!(open(&inside).unwrap_err().contains("header does not fit"));
        let mut empty = good.clone();
        empty[10..12].copy_from_slice(&0_u16.to_le_bytes());
        assert!(open(&empty).unwrap_err().contains("header does not fit"));
    }

    #[test]
    fn a_table_that_is_shorter_than_its_rows_say_is_refused_to_the_byte() {
        // Two rows of six bytes: exactly what the file holds, and one byte short of it.
        let whole = table_bytes(2, 6, &[("A", 5)], 2);
        assert!(open(&whole).is_ok());
        let error = open(&whole[..whole.len() - 1]).unwrap_err();
        assert!(error.contains("shorter than that"), "{error}");
        // More rows than the file has.
        let few = table_bytes(3, 6, &[("A", 5)], 2);
        assert!(open(&few).unwrap_err().contains("3 rows of 6 bytes"));
        // The rows may be followed by the end-of-file byte and more.
        let mut longer = whole.clone();
        longer.push(0x1A);
        assert!(open(&longer).is_ok());
    }

    #[test]
    fn columns_may_fill_a_row_but_not_be_longer_than_it() {
        // One deletion byte and five bytes of text make a row of six: it fits; of five does not.
        assert!(open(&table_bytes(1, 6, &[("A", 5)], 1)).is_ok());
        let error = open(&table_bytes(1, 5, &[("A", 5)], 1)).unwrap_err();
        assert!(error.contains("longer than its rows"), "{error}");
        // Two columns count together.
        assert!(open(&table_bytes(1, 8, &[("A", 3), ("B", 4)], 1)).is_ok());
        assert!(open(&table_bytes(1, 7, &[("A", 3), ("B", 4)], 1)).is_err());
    }

    #[test]
    fn only_the_rows_of_the_kept_records_are_read_from_the_table() {
        let (near, far) = ([square(0.0, 0.0, 10.0)], [square(500.0, 500.0, 10.0)]);
        let records: Vec<Entry<'_>> = vec![
            (&[("oid", "far-1")], &far),
            (&[("oid", "far-2")], &far),
            (&[("oid", "near")], &near),
            (&[("oid", "far-3")], &far),
        ];
        let (shp, dbf) = shape_files(&records);
        let first_row = usize::from(u16::from_le_bytes([dbf[8], dbf[9]]));
        let row_length = usize::from(u16::from_le_bytes([dbf[10], dbf[11]]));
        let mut table = Counting {
            inner: std::io::Cursor::new(&dbf),
            read: 0,
        };
        let near_box = BoundingBox {
            min_e: -1.0,
            min_n: -1.0,
            max_e: 11.0,
            max_n: 11.0,
        };
        let found = polygons_in_reader(&shp[..], &mut table, &near_box).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].fields["oid"], "near");
        // The start of the header, the header, and the one row: no other row.
        assert_eq!(table.read, 12 + first_row + row_length);
    }

    #[test]
    fn a_reader_cut_inside_a_header_a_record_or_the_file_header_is_an_error() {
        let rings = [square(0.0, 0.0, 10.0)];
        let (shp, dbf) = shape_files(&[(&[("oid", "A")], &rings), (&[("oid", "B")], &rings)]);
        let first_end = 100 + 8 + (shp.len() - 100) / 2 - 4;
        // Ends inside the header of the second record, inside its content, and inside the file
        // header.
        for (cut, text) in [(first_end + 3 + 1, "record 2"), (shp.len() - 1, "record 2")] {
            let error =
                polygons_in_reader(&shp[..cut], std::io::Cursor::new(&dbf), &ALL).unwrap_err();
            assert!(error.contains(text), "{cut}: {error}");
        }
        assert!(polygons_in_reader(&shp[..99], std::io::Cursor::new(&dbf), &ALL).is_err());
        // An empty file after the header has no record.
        assert_eq!(
            polygons_in_reader(&shp[..100], std::io::Cursor::new(&dbf), &ALL).unwrap(),
            []
        );
        // A file that stops after exactly one record gives that one.
        let one = 100 + 8 + (shp.len() - 100) / 2 - 8;
        assert_eq!(
            polygons_in_reader(&shp[..one], std::io::Cursor::new(&dbf), &ALL)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn a_record_that_claims_more_than_a_record_may_have_is_refused_before_it_is_allocated() {
        let rings = [square(0.0, 0.0, 10.0)];
        let (mut shp, dbf) = shape_files(&[(&[("oid", "A")], &rings)]);
        // The length of the first record, in 16-bit words: 2 GB of content.
        shp[104..108].copy_from_slice(&i32::MAX.to_be_bytes());
        let error = polygons_in_reader(&shp[..], std::io::Cursor::new(&dbf), &ALL).unwrap_err();
        assert!(error.contains("more than a record may have"), "{error}");
        // The longest record that is allowed is read as far as the file goes, no further.
        let words = (MAX_RECORD_BYTES / 2) as i32;
        shp[104..108].copy_from_slice(&words.to_be_bytes());
        let error = polygons_in_reader(&shp[..], std::io::Cursor::new(&dbf), &ALL).unwrap_err();
        assert!(error.contains("the file ends inside it"), "{error}");
    }

    #[test]
    fn a_reader_that_fails_names_the_failure() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("disk gone"))
            }
        }
        let rings = [square(0.0, 0.0, 10.0)];
        let (_, dbf) = shape_files(&[(&[("oid", "A")], &rings)]);
        let error = polygons_in_reader(Broken, std::io::Cursor::new(&dbf), &ALL).unwrap_err();
        assert!(error.contains("disk gone"), "{error}");
    }

    #[test]
    fn the_header_gives_the_box_of_the_file_in_its_own_units() {
        let rings = [square(5.0, 6.0, 10.0)];
        let (mut shp, _) = shape_files(&[(&[("oid", "A")], &rings)]);
        // The test files leave the box of the header at zero: write one.
        for (i, v) in [5.0_f64, 6.0, 15.0, 16.0].iter().enumerate() {
            shp[36 + 8 * i..44 + 8 * i].copy_from_slice(&v.to_le_bytes());
        }
        let b = header_box(&shp[..100]).unwrap();
        assert_eq!((b.min_e, b.min_n, b.max_e, b.max_n), (5.0, 6.0, 15.0, 16.0));
        assert!(header_box(&shp[..67]).is_none());
        assert!(header_box(b"<html>").is_none());
        shp[3] = 0;
        assert!(header_box(&shp).is_none());
    }

    #[test]
    fn another_shape_type_is_named() {
        let rings = [square(0.0, 0.0, 10.0)];
        let (mut shp, dbf) = shape_files(&[(&[("oid", "A")], &rings)]);
        shp[32..36].copy_from_slice(&3_i32.to_le_bytes());
        shp[108..112].copy_from_slice(&3_i32.to_le_bytes());
        let error = polygons_in(&shp, &dbf, &ALL).unwrap_err();
        assert!(error.contains("shape type 3"), "{error}");
    }

    #[test]
    fn heights_after_the_points_are_passed_over() {
        let rings = [square(0.0, 0.0, 10.0)];
        let (shp, dbf) = shape_files(&[(&[("oid", "A")], &rings)]);
        // The same record as a PolygonZ: the z range and one z per point follow the points.
        let mut z = shp.clone();
        z[32..36].copy_from_slice(&15_i32.to_le_bytes());
        z[108..112].copy_from_slice(&15_i32.to_le_bytes());
        z.extend_from_slice(&[0_u8; 16 + 5 * 8]);
        let words = i32::try_from((z.len() - 108) / 2).unwrap();
        z[104..108].copy_from_slice(&words.to_be_bytes());
        let records = polygons_in(&z, &dbf, &ALL).unwrap();
        assert_eq!(records[0].polygons[0][0], square(0.0, 0.0, 10.0));
    }
}
