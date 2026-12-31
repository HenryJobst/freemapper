// SPDX-License-Identifier: AGPL-3.0-or-later

//! OCAD 12 binary file builder (layout: `docs/ocad/ocd12-reference.md`).
//!
//! Everything is little-endian and packed; records are written field by field at their offsets.

/// Size of a symbol index block: next + 256 positions.
pub(crate) const SYMBOL_BLOCK_SIZE: usize = 4 + 256 * 4;
/// Size of an object index block: next + 256 entries of 40 bytes.
pub(crate) const OBJECT_BLOCK_SIZE: usize = 4 + 256 * 40;
/// Size of a string index block: next + 256 entries of 16 bytes.
pub(crate) const STRING_BLOCK_SIZE: usize = 4 + 256 * 16;
const HEADER_SIZE: usize = 60;
use super::symbols::{Double, Hatch, Ring};

const BASE_SYMBOL_SIZE: usize = 796;
const OBJECT_HEADER_SIZE: usize = 56;
/// Icon palette index of white (5 × 5 × 5 colour cube).
pub const ICON_WHITE: u8 = 124;

/// One coordinate in 0.01 mm on OCAD paper (y up) with its flag bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OcdCoord {
    pub x: i32,
    pub y: i32,
    pub xflags: u8,
    pub yflags: u8,
}

impl OcdCoord {
    pub fn new(x: i32, y: i32) -> Self {
        Self {
            x,
            y,
            xflags: 0,
            yflags: 0,
        }
    }
}

/// y flag: first point of a hole in an area.
pub const Y_HOLE: u8 = 2;
/// x flags: first and second Bézier control point.
pub const X_CURVE_1: u8 = 1;
pub const X_CURVE_2: u8 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left = 0,
    Centre = 1,
    Right = 2,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OcdSymbolKind {
    /// A filled disc of `diameter` (0.01 mm; 0 for none) and an optional ring around it.
    Point {
        color: i16,
        diameter: i16,
        ring: Option<Ring>,
    },
    /// A line of `width` (0.01 mm), optionally dashed (dash, gap).
    Line {
        color: i16,
        width: i16,
        dash: Option<(i16, i16)>,
        double: Option<Double>,
    },
    /// A filled and/or hatched area. `border` is the number of a line symbol; the symbol table sets it.
    Area {
        color: i16,
        fill: bool,
        hatch: Option<Hatch>,
        border: Option<i32>,
    },
    /// Arial at `size` (pt × 10).
    Text {
        color: i16,
        size: i16,
        bold: bool,
        align: TextAlign,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcdSymbol {
    /// Symbol number × 1000 (521000 for 521.000).
    pub number: i32,
    pub name: String,
    pub kind: OcdSymbolKind,
    /// Icon palette index of the glyph colour.
    pub icon_color: u8,
}

impl OcdSymbol {
    fn otp(&self) -> u8 {
        match self.kind {
            OcdSymbolKind::Point { .. } => 1,
            OcdSymbolKind::Line { .. } => 2,
            OcdSymbolKind::Area { .. } => 3,
            OcdSymbolKind::Text { .. } => 4,
        }
    }

    /// Reach of the rendering beyond the coordinates (0.01 mm).
    fn extent(&self) -> i32 {
        match self.kind {
            OcdSymbolKind::Point { diameter, ring, .. } => {
                let dot = i32::from(diameter);
                let ring = ring.map_or(0, |r| i32::from(r.diameter) + i32::from(r.width));
                (dot.max(ring) + 1) / 2
            }
            OcdSymbolKind::Line { width, double, .. } => {
                let edges = double.map_or(0, |d| i32::from(d.distance) + i32::from(d.edge_width));
                i32::from(width).max(edges) / 2
            }
            OcdSymbolKind::Area { .. } | OcdSymbolKind::Text { .. } => 0,
        }
    }

    fn color(&self) -> i16 {
        match self.kind {
            OcdSymbolKind::Point { color, .. }
            | OcdSymbolKind::Line { color, .. }
            | OcdSymbolKind::Area { color, .. }
            | OcdSymbolKind::Text { color, .. } => color,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OcdObjectKind {
    /// Angle in 0.1°, counter-clockwise.
    Point {
        angle: i16,
    },
    Line,
    Area,
    /// Unformatted text: coordinates are the anchor and the box corners BL, BR, TR, TL.
    Text {
        angle: i16,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcdObject {
    pub symbol: i32,
    pub kind: OcdObjectKind,
    pub coords: Vec<OcdCoord>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum OcdBuildError {
    #[error("symbol number {0} is used twice")]
    DuplicateSymbol(i32),
    #[error("object refers to symbol {0}, which is not in the file")]
    UnknownSymbol(i32),
    #[error("an object of symbol {symbol} has the wrong type for its symbol")]
    WrongType { symbol: i32 },
}

/// Collects strings, symbols and objects and lays out an OCAD 12 file.
#[derive(Debug, Default)]
pub struct OcdBuilder {
    strings: Vec<(i32, String)>,
    symbols: Vec<OcdSymbol>,
    objects: Vec<OcdObject>,
}

impl OcdBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// A parameter string of `kind` (e.g. 9 colour, 1039 scale); `text` without the NUL.
    pub fn add_string(&mut self, kind: i32, text: &str) {
        self.strings.push((kind, text.to_string()));
    }

    pub fn add_symbol(&mut self, symbol: OcdSymbol) -> Result<(), OcdBuildError> {
        if self.symbol(symbol.number).is_some() {
            return Err(OcdBuildError::DuplicateSymbol(symbol.number));
        }
        self.symbols.push(symbol);
        Ok(())
    }

    pub fn add_object(&mut self, object: OcdObject) -> Result<(), OcdBuildError> {
        let symbol = self
            .symbol(object.symbol)
            .ok_or(OcdBuildError::UnknownSymbol(object.symbol))?;
        if symbol.otp() != object_otp(&object.kind) {
            return Err(OcdBuildError::WrongType {
                symbol: object.symbol,
            });
        }
        self.objects.push(object);
        Ok(())
    }

    fn symbol(&self, number: i32) -> Option<&OcdSymbol> {
        self.symbols.iter().find(|s| s.number == number)
    }

    /// Lays out the file: header, the three index chains, then strings, symbols and objects.
    pub fn finish(self) -> Vec<u8> {
        let mut buf = vec![0u8; HEADER_SIZE];
        put_u16(&mut buf, 0, 0x0CAD);
        put_u16(&mut buf, 4, 12);
        let string_blocks = add_chain(&mut buf, self.strings.len(), STRING_BLOCK_SIZE);
        let symbol_blocks = add_chain(&mut buf, self.symbols.len(), SYMBOL_BLOCK_SIZE);
        let object_blocks = add_chain(&mut buf, self.objects.len(), OBJECT_BLOCK_SIZE);
        put_u32(&mut buf, 32, string_blocks[0] as u32);
        put_u32(&mut buf, 8, symbol_blocks[0] as u32);
        put_u32(&mut buf, 12, object_blocks[0] as u32);

        for (i, (kind, text)) in self.strings.iter().enumerate() {
            let mut bytes = text.as_bytes().to_vec();
            bytes.push(0);
            let pos = add_entity(&mut buf, &bytes);
            let entry = entry_offset(&string_blocks, i, 16);
            put_u32(&mut buf, entry, pos as u32);
            put_i32(&mut buf, entry + 4, bytes.len() as i32);
            put_i32(&mut buf, entry + 8, *kind);
        }
        for (i, symbol) in self.symbols.iter().enumerate() {
            let pos = add_entity(&mut buf, &symbol_record(symbol));
            put_u32(&mut buf, entry_offset(&symbol_blocks, i, 4), pos as u32);
        }
        for (i, object) in self.objects.iter().enumerate() {
            let symbol = self.symbol(object.symbol).expect("checked in add_object");
            let record = object_record(object);
            let pos = add_entity(&mut buf, &record);
            let entry = entry_offset(&object_blocks, i, 40);
            let extent = symbol.extent();
            let (min_x, min_y, max_x, max_y) = bounds(&object.coords);
            put_i32(&mut buf, entry, (min_x - extent) << 8);
            put_i32(&mut buf, entry + 4, (min_y - extent) << 8);
            put_i32(&mut buf, entry + 8, (max_x + extent) << 8);
            put_i32(&mut buf, entry + 12, (max_y + extent) << 8);
            put_i32(&mut buf, entry + 16, pos as i32);
            put_i32(&mut buf, entry + 20, record.len() as i32);
            put_i32(&mut buf, entry + 24, object.symbol);
            buf[entry + 28] = object_otp(&object.kind);
            buf[entry + 30] = 1;
            put_i16(&mut buf, entry + 32, symbol.color());
        }
        buf
    }
}

fn object_otp(kind: &OcdObjectKind) -> u8 {
    match kind {
        OcdObjectKind::Point { .. } => 1,
        OcdObjectKind::Line => 2,
        OcdObjectKind::Area => 3,
        OcdObjectKind::Text { .. } => 4,
    }
}

fn put_u16(buf: &mut [u8], at: usize, v: u16) {
    buf[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_i16(buf: &mut [u8], at: usize, v: i16) {
    buf[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_i32(buf: &mut [u8], at: usize, v: i32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Pads to a multiple of 8, appends `bytes` and returns their position.
fn add_entity(buf: &mut Vec<u8>, bytes: &[u8]) -> usize {
    buf.resize(buf.len().next_multiple_of(8), 0);
    let pos = buf.len();
    buf.extend_from_slice(bytes);
    pos
}

/// Appends enough linked, zeroed index blocks for `entries` (at least one) and returns their
/// positions.
fn add_chain(buf: &mut Vec<u8>, entries: usize, block_size: usize) -> Vec<usize> {
    let blocks: Vec<usize> = (0..entries.div_ceil(256).max(1))
        .map(|_| add_entity(buf, &vec![0u8; block_size]))
        .collect();
    for pair in blocks.windows(2) {
        put_u32(buf, pair[0], pair[1] as u32);
    }
    blocks
}

/// File position of index entry `i` in a chain.
fn entry_offset(blocks: &[usize], i: usize, entry_size: usize) -> usize {
    blocks[i / 256] + 4 + (i % 256) * entry_size
}

fn bounds(coords: &[OcdCoord]) -> (i32, i32, i32, i32) {
    coords.iter().fold(
        (i32::MAX, i32::MAX, i32::MIN, i32::MIN),
        |(min_x, min_y, max_x, max_y), c| {
            (
                min_x.min(c.x),
                min_y.min(c.y),
                max_x.max(c.x),
                max_y.max(c.y),
            )
        },
    )
}

fn coord_bytes(c: &OcdCoord) -> [u8; 8] {
    let mut bytes = [0u8; 8];
    bytes[0..4].copy_from_slice(&((c.x << 8) | i32::from(c.xflags)).to_le_bytes());
    bytes[4..8].copy_from_slice(&((c.y << 8) | i32::from(c.yflags)).to_le_bytes());
    bytes
}

/// The 22 × 22 icon: white with a glyph for the symbol type, bottom row first.
fn icon(symbol: &OcdSymbol) -> [u8; 484] {
    let mut icon = [ICON_WHITE; 484];
    let inside = |x: i32, y: i32| match symbol.kind {
        OcdSymbolKind::Point { .. } => (x - 11) * (x - 11) + (y - 11) * (y - 11) <= 25,
        OcdSymbolKind::Line { .. } => (3..19).contains(&x) && (10..12).contains(&y),
        OcdSymbolKind::Area { .. } => (4..18).contains(&x) && (4..18).contains(&y),
        // A capital T.
        OcdSymbolKind::Text { .. } => {
            ((5..17).contains(&x) && (15..18).contains(&y))
                || ((10..12).contains(&x) && (4..18).contains(&y))
        }
    };
    for y in 0..22 {
        for x in 0..22 {
            if inside(x, y) {
                icon[(y * 22 + x) as usize] = symbol.icon_color;
            }
        }
    }
    icon
}

fn symbol_record(symbol: &OcdSymbol) -> Vec<u8> {
    let size = match symbol.kind {
        // 800 bytes and 3 units of 8 bytes for each element: a dot, a ring or both.
        OcdSymbolKind::Point { diameter, ring, .. } => {
            800 + 24 * (usize::from(diameter > 0) + usize::from(ring.is_some()))
        }
        OcdSymbolKind::Line { .. } => 872,
        OcdSymbolKind::Area { .. } => 832,
        OcdSymbolKind::Text { .. } => 1036,
    };
    let mut r = vec![0u8; size];
    put_i32(&mut r, 0, size as i32);
    put_i32(&mut r, 4, symbol.number);
    r[8] = symbol.otp();
    // Points and texts can be rotated.
    r[9] = u8::from(matches!(
        symbol.kind,
        OcdSymbolKind::Point { .. } | OcdSymbolKind::Text { .. }
    ));
    put_i32(&mut r, 16, symbol.extent());
    put_i16(&mut r, 26, 1);
    put_i16(&mut r, 28, symbol.color());
    for (i, unit) in symbol.name.encode_utf16().take(63).enumerate() {
        put_u16(&mut r, 56 + 2 * i, unit);
    }
    r[184..668].copy_from_slice(&icon(symbol));
    let b = BASE_SYMBOL_SIZE;
    match symbol.kind {
        OcdSymbolKind::Point {
            color,
            diameter,
            ring,
        } => {
            // Each element has 3 units: a 16-byte header and the centre point.
            let mut at = b + 4;
            if let Some(ring) = ring {
                put_i16(&mut r, at, 3);
                put_i16(&mut r, at + 4, ring.color);
                put_i16(&mut r, at + 6, ring.width);
                put_i16(&mut r, at + 8, ring.diameter);
                put_i16(&mut r, at + 10, 1);
                at += 24;
            }
            if diameter > 0 {
                put_i16(&mut r, at, 4);
                put_i16(&mut r, at + 4, color);
                put_i16(&mut r, at + 8, diameter);
                put_i16(&mut r, at + 10, 1);
                at += 24;
            }
            put_u16(&mut r, b, ((at - b - 4) / 8) as u16);
        }
        OcdSymbolKind::Line {
            color,
            width,
            dash,
            double,
        } => {
            put_i16(&mut r, b, color);
            put_i16(&mut r, b + 2, width);
            // Round joins and caps.
            put_i16(&mut r, b + 4, 1);
            if let Some((dash, gap)) = dash {
                put_i16(&mut r, b + 10, dash);
                put_i16(&mut r, b + 12, dash);
                put_i16(&mut r, b + 14, gap);
            }
            if let Some(d) = double {
                // 1: both edge lines solid, 3: both dashed.
                put_u16(&mut r, b + 26, if d.dash.is_some() { 3 } else { 1 });
                put_i16(&mut r, b + 32, d.color);
                put_i16(&mut r, b + 34, d.color);
                put_i16(&mut r, b + 36, d.distance);
                put_i16(&mut r, b + 38, d.edge_width);
                put_i16(&mut r, b + 40, d.edge_width);
                if let Some((dash, gap)) = d.dash {
                    put_i16(&mut r, b + 42, dash);
                    put_i16(&mut r, b + 44, gap);
                }
            }
        }
        OcdSymbolKind::Area {
            color,
            fill,
            hatch,
            border,
        } => {
            put_i16(&mut r, b + 4, if fill { color } else { 0 });
            if let Some(h) = hatch {
                // Mode 1 draws one set of lines, 2 a second one across.
                put_i16(&mut r, b + 6, if h.cross_angle.is_some() { 2 } else { 1 });
                put_i16(&mut r, b + 8, h.color);
                put_i16(&mut r, b + 10, h.width);
                put_i16(&mut r, b + 12, h.distance);
                put_i16(&mut r, b + 14, h.angle);
                put_i16(&mut r, b + 16, h.cross_angle.unwrap_or(0));
            }
            if let Some(number) = border {
                put_i32(&mut r, b, number);
                r[b + 19] = 1;
            }
            r[b + 18] = u8::from(fill);
        }
        OcdSymbolKind::Text {
            color,
            size,
            bold,
            align,
        } => {
            r[b] = 5;
            r[b + 1..b + 6].copy_from_slice(b"Arial");
            put_i16(&mut r, 828, color);
            put_i16(&mut r, 830, size);
            put_i16(&mut r, 832, if bold { 700 } else { 400 });
            put_i16(&mut r, 838, 100);
            put_i16(&mut r, 840, align as i16);
            put_i16(&mut r, 842, 120);
        }
    }
    r
}

fn object_record(object: &OcdObject) -> Vec<u8> {
    let text_bytes = match &object.kind {
        OcdObjectKind::Text { text, .. } => {
            let mut bytes: Vec<u8> = text
                .replace("\r\n", "\n")
                .replace('\n', "\r\n")
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            bytes.resize(bytes.len().next_multiple_of(64), 0);
            bytes
        }
        _ => Vec::new(),
    };
    let mut r = vec![0u8; OBJECT_HEADER_SIZE];
    put_i32(&mut r, 0, object.symbol);
    r[4] = object_otp(&object.kind);
    let angle = match object.kind {
        OcdObjectKind::Point { angle } | OcdObjectKind::Text { angle, .. } => angle,
        _ => 0,
    };
    put_i16(&mut r, 6, angle);
    put_u32(&mut r, 44, object.coords.len() as u32);
    put_u16(&mut r, 48, (text_bytes.len() / 8) as u16);
    for c in &object.coords {
        r.extend_from_slice(&coord_bytes(c));
    }
    r.extend_from_slice(&text_bytes);
    r
}

/// The string type of a background map (OCD 12 `ParameterString` type 8).
pub(crate) const BACKGROUND_STRING_TYPE: i32 = 8;

/// The file names of the background maps an OCD file lists: the first field of each string of
/// type 8. Every offset is checked, so bytes that are no OCD file, or one OCAD rewrote in a way
/// this reader does not know, give what can be read and never a panic; no OCD file gives none.
pub(crate) fn background_names(b: &[u8]) -> Vec<String> {
    let u32_at = |o: usize| {
        b.get(o..o + 4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
    };
    let i32_at = |o: usize| {
        b.get(o..o + 4)
            .map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };
    let mut names = Vec::new();
    // The OCAD mark 0x0CAD, little-endian.
    if b.get(0..2) != Some(&[0xAD, 0x0C]) {
        return names;
    }
    let mut block = u32_at(32).unwrap_or(0);
    let mut blocks = 0;
    while block != 0 && blocks < 10_000 {
        for slot in 0..256 {
            let entry = block + 4 + slot * 16;
            let (Some(pos), Some(kind)) = (u32_at(entry), i32_at(entry + 8)) else {
                return names;
            };
            if pos == 0 || kind != BACKGROUND_STRING_TYPE {
                continue;
            }
            let Some(rest) = b.get(pos..) else {
                continue;
            };
            let end = rest.iter().position(|&c| c == 0).unwrap_or(rest.len());
            let text = String::from_utf8_lossy(&rest[..end]);
            names.push(text.split('\t').next().unwrap_or_default().to_string());
        }
        block = u32_at(block).unwrap_or(0);
        blocks += 1;
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocd::read::read;

    /// The count of coordinates of an object has 32 bits in OCD 12 (reference 5.1): an object
    /// longer than the 32,767 coordinates of OCD 8 is written whole, with its true count.
    #[test]
    fn an_object_longer_than_the_limit_of_ocd_8_keeps_its_count() {
        let coords: Vec<OcdCoord> = (0..70_000).map(|i| OcdCoord::new(i, i % 7)).collect();
        let record = object_record(&OcdObject {
            symbol: 1,
            kind: OcdObjectKind::Line,
            coords,
        });
        let count = u32::from_le_bytes(record[44..48].try_into().unwrap());
        assert_eq!(count, 70_000);
        assert_eq!(record.len(), OBJECT_HEADER_SIZE + 8 * 70_000);
    }

    fn dot(number: i32) -> OcdSymbol {
        OcdSymbol {
            number,
            name: "Prominent bush or small tree".into(),
            kind: OcdSymbolKind::Point {
                color: 3,
                diameter: 50,
                ring: None,
            },
            icon_color: 10,
        }
    }

    fn line_symbol() -> OcdSymbol {
        OcdSymbol {
            number: 505000,
            name: "Unpaved footpath".into(),
            kind: OcdSymbolKind::Line {
                color: 14,
                width: 35,
                dash: Some((200, 25)),
                double: None,
            },
            icon_color: 0,
        }
    }

    fn area_symbol() -> OcdSymbol {
        OcdSymbol {
            number: 521000,
            name: "Building".into(),
            kind: OcdSymbolKind::Area {
                color: 2,
                fill: true,
                hatch: None,
                border: None,
            },
            icon_color: 0,
        }
    }

    fn text_symbol() -> OcdSymbol {
        OcdSymbol {
            number: 991000,
            name: "Map title".into(),
            kind: OcdSymbolKind::Text {
                color: 2,
                size: 142,
                bold: true,
                align: TextAlign::Centre,
            },
            icon_color: 0,
        }
    }

    fn square(x: i32, y: i32, side: i32) -> Vec<OcdCoord> {
        [(0, 0), (side, 0), (side, side), (0, side), (0, 0)]
            .iter()
            .map(|&(dx, dy)| OcdCoord::new(x + dx, y + dy))
            .collect()
    }

    fn builder() -> OcdBuilder {
        let mut b = OcdBuilder::new();
        for s in [dot(418000), line_symbol(), area_symbol(), text_symbol()] {
            b.add_symbol(s).unwrap();
        }
        b
    }

    #[test]
    fn header_and_chains() {
        let mut b = builder();
        b.add_string(9, "Black\tn0\tc0\tm0\ty0\tk100\to0\tt100");
        let bytes = b.finish();
        assert_eq!(&bytes[0..2], &[0xAD, 0x0C]);
        assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 12);
        assert_eq!(bytes[2], 0, "normal map");
        let file = read(&bytes);
        assert_eq!(file.version, 12);
        assert_eq!(file.symbols.len(), 4);
        assert_eq!(file.strings.len(), 1);
        assert!(file.objects.is_empty());
    }

    #[test]
    fn chains_grow_past_256_entries() {
        let mut b = builder();
        for i in 0..300 {
            b.add_object(OcdObject {
                symbol: 418000,
                kind: OcdObjectKind::Point { angle: 0 },
                coords: vec![OcdCoord::new(i * 10, 0)],
            })
            .unwrap();
            b.add_string(9, &format!("Colour {i}\tn{i}"));
        }
        let file = read(&b.finish());
        assert_eq!(file.objects.len(), 300);
        assert_eq!(file.strings.len(), 300);
        assert_eq!(file.objects[299].coords[0].0, 2990);
        assert_eq!(file.strings[299].text, "Colour 299\tn299");
    }

    #[test]
    fn line_symbol_with_edge_lines_record() {
        let line = |dash| {
            let mut b = OcdBuilder::new();
            b.add_symbol(OcdSymbol {
                number: 501_006,
                name: "Path".into(),
                kind: OcdSymbolKind::Line {
                    color: 14,
                    width: 35,
                    dash: None,
                    double: Some(Double {
                        color: 15,
                        edge_width: 10,
                        distance: 41,
                        dash,
                    }),
                },
                icon_color: 0,
            })
            .unwrap();
            read(&b.finish()).symbols.remove(0)
        };
        let solid = line(None);
        let at = |s: &super::super::read::ReadSymbol, off: usize| {
            i16::from_le_bytes([s.bytes[off], s.bytes[off + 1]])
        };
        // Mode, left and right colour, distance, left and right width, dash and gap.
        assert_eq!(
            [822, 828, 830, 832, 834, 836, 838, 840].map(|o| at(&solid, o)),
            [1, 15, 15, 41, 10, 10, 0, 0]
        );
        assert_eq!(solid.extent, 25, "(41 + 10) / 2, more than the line itself");
        let dashed = line(Some((200, 25)));
        assert_eq!(
            [822, 838, 840].map(|o| at(&dashed, o)),
            [3, 200, 25],
            "both edges dashed"
        );
    }

    #[test]
    fn point_symbol_with_ring_and_dot() {
        let point = |diameter, ring| {
            let mut b = OcdBuilder::new();
            b.add_symbol(OcdSymbol {
                number: 311_000,
                name: "Well".into(),
                kind: OcdSymbolKind::Point {
                    color: 3,
                    diameter,
                    ring,
                },
                icon_color: 0,
            })
            .unwrap();
            read(&b.finish()).symbols.remove(0)
        };
        let ring = Ring {
            color: 9,
            width: 20,
            diameter: 101,
        };
        let both = point(40, Some(ring));
        assert_eq!((both.size, both.extent), (848, 61));
        let at = |off: usize| i16::from_le_bytes([both.bytes[off], both.bytes[off + 1]]);
        assert_eq!(at(796), 6, "units");
        // The ring comes first: type 3, colour, line width, centre-line diameter, one point.
        assert_eq!(
            [at(800), at(804), at(806), at(808), at(810)],
            [3, 9, 20, 101, 1]
        );
        // Then the dot: type 4, colour, diameter, one point.
        assert_eq!([at(824), at(828), at(832), at(834)], [4, 3, 40, 1]);
        let only_ring = point(0, Some(ring));
        assert_eq!((only_ring.size, only_ring.extent), (824, 61));
        assert_eq!(
            i16::from_le_bytes([only_ring.bytes[796], only_ring.bytes[797]]),
            3
        );
        let only_dot = point(41, None);
        assert_eq!((only_dot.size, only_dot.extent), (824, 21));
        assert_eq!(
            i16::from_le_bytes([only_dot.bytes[800], only_dot.bytes[801]]),
            4
        );
    }

    #[test]
    fn hatched_area_with_border_record() {
        let mut b = OcdBuilder::new();
        b.add_symbol(OcdSymbol {
            number: 408_100,
            name: "Hatched".into(),
            kind: OcdSymbolKind::Area {
                color: 7,
                fill: false,
                hatch: Some(Hatch {
                    color: 21,
                    width: 40,
                    distance: 150,
                    angle: 900,
                    cross_angle: Some(1800),
                }),
                border: Some(521_001),
            },
            icon_color: 0,
        })
        .unwrap();
        let file = read(&b.finish());
        let a = &file.symbols[0].bytes;
        let at = |off: usize| i16::from_le_bytes([a[off], a[off + 1]]);
        assert_eq!(i32::from_le_bytes(a[796..800].try_into().unwrap()), 521_001);
        assert_eq!(at(800), 0, "no fill colour");
        assert_eq!(at(802), 2, "cross hatch");
        assert_eq!(
            [at(804), at(806), at(808), at(810), at(812)],
            [21, 40, 150, 900, 1800]
        );
        assert_eq!((a[814], a[815]), (0, 1), "fill off, border on");
    }

    #[test]
    fn symbol_record_sizes() {
        let file = read(&builder().finish());
        let sizes: Vec<(u8, i32)> = file.symbols.iter().map(|s| (s.otp, s.size)).collect();
        assert_eq!(sizes, [(1, 824), (2, 872), (3, 832), (4, 1036)]);
        let bush = &file.symbols[0];
        assert_eq!(bush.number, 418000);
        assert_eq!(bush.name, "Prominent bush or small tree");
        assert_eq!(bush.extent, 25);
        assert_eq!(bush.colors, [3]);
        // Dot element: type 4, colour 3, diameter 50, one coordinate.
        let element = &bush.bytes[800..816];
        assert_eq!(i16::from_le_bytes([element[0], element[1]]), 4);
        assert_eq!(i16::from_le_bytes([element[4], element[5]]), 3);
        assert_eq!(i16::from_le_bytes([element[8], element[9]]), 50);
        assert_eq!(i16::from_le_bytes([element[10], element[11]]), 1);
        let line = &file.symbols[1].bytes;
        assert_eq!(
            i16::from_le_bytes([line[796], line[797]]),
            14,
            "line colour"
        );
        assert_eq!(i16::from_le_bytes([line[798], line[799]]), 35, "line width");
        assert_eq!(i16::from_le_bytes([line[806], line[807]]), 200, "dash");
        assert_eq!(i16::from_le_bytes([line[810], line[811]]), 25, "gap");
        let area = &file.symbols[2].bytes;
        assert_eq!(i16::from_le_bytes([area[800], area[801]]), 2, "fill colour");
        assert_eq!(area[814], 1, "fill on");
        let text = &file.symbols[3].bytes;
        assert_eq!(&text[796..802], &[5, b'A', b'r', b'i', b'a', b'l']);
        assert_eq!(i16::from_le_bytes([text[830], text[831]]), 142, "size");
        assert_eq!(i16::from_le_bytes([text[832], text[833]]), 700, "bold");
        assert_eq!(
            i16::from_le_bytes([text[838], text[839]]),
            100,
            "word space"
        );
        assert_eq!(i16::from_le_bytes([text[840], text[841]]), 1, "centred");
        // Icon: white with a glyph.
        assert!(bush.bytes[184..668].contains(&ICON_WHITE));
        assert!(bush.bytes[184..668].contains(&10));
    }

    #[test]
    fn object_len_is_bytes() {
        let mut b = builder();
        b.add_object(OcdObject {
            symbol: 521000,
            kind: OcdObjectKind::Area,
            coords: square(0, 0, 1000),
        })
        .unwrap();
        let file = read(&b.finish());
        let o = &file.objects[0];
        assert_eq!(o.len, 56 + 8 * 5);
        assert_eq!(o.len as usize, o.record_size);
        assert_eq!((o.otp, o.index_otp, o.status), (3, 3, 1));
        assert_eq!((o.symbol, o.index_symbol, o.color), (521000, 521000, 2));
    }

    #[test]
    fn bbox_covers_points_and_extent() {
        let mut b = builder();
        b.add_object(OcdObject {
            symbol: 505000,
            kind: OcdObjectKind::Line,
            coords: vec![OcdCoord::new(-500, 300), OcdCoord::new(700, -200)],
        })
        .unwrap();
        b.add_object(OcdObject {
            symbol: 418000,
            kind: OcdObjectKind::Point { angle: 450 },
            coords: vec![OcdCoord::new(100, 100)],
        })
        .unwrap();
        let file = read(&b.finish());
        // Line extent 17 (half of 35), point extent 25.
        assert_eq!(file.objects[0].bbox, [-517, -217, 717, 317]);
        assert_eq!(file.objects[1].bbox, [75, 75, 125, 125]);
        assert_eq!(file.objects[1].angle, 450);
    }

    #[test]
    fn text_is_utf16_padded() {
        let mut b = builder();
        let coords = vec![OcdCoord::new(0, 0); 5];
        b.add_object(OcdObject {
            symbol: 991000,
            kind: OcdObjectKind::Text {
                angle: 0,
                text: "Maßstab 1:4000\nÄquidistanz".into(),
            },
            coords,
        })
        .unwrap();
        let file = read(&b.finish());
        let o = &file.objects[0];
        assert_eq!(o.text, "Maßstab 1:4000\r\nÄquidistanz");
        // 26 characters + NUL = 54 bytes, padded to 64.
        assert_eq!(o.n_text, 8);
        assert_eq!(o.len, 56 + 8 * 5 + 64);
        assert_eq!(o.otp, 4);
    }

    #[test]
    fn strings_are_nul_terminated() {
        let mut b = builder();
        b.add_string(1039, "\tm4000\tr1");
        let file = read(&b.finish());
        assert_eq!(file.strings[0].kind, 1039);
        assert_eq!(file.strings[0].text, "\tm4000\tr1");
        assert_eq!(file.strings[0].reserved, 10);
    }

    #[test]
    fn symbol_problems_are_refused() {
        let mut b = builder();
        assert_eq!(
            b.add_symbol(dot(418000)),
            Err(OcdBuildError::DuplicateSymbol(418000))
        );
        let point = |symbol| OcdObject {
            symbol,
            kind: OcdObjectKind::Point { angle: 0 },
            coords: vec![OcdCoord::new(0, 0)],
        };
        assert_eq!(
            b.add_object(point(1000)),
            Err(OcdBuildError::UnknownSymbol(1000))
        );
        assert_eq!(
            b.add_object(point(521000)),
            Err(OcdBuildError::WrongType { symbol: 521000 })
        );
    }
}
