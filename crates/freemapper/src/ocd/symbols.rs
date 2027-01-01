// SPDX-License-Identifier: AGPL-3.0-or-later

//! Colours and placeholder symbols for OCAD, read from the OOM symbol set, and the freemapper code
//! → OCAD symbol number table.
//!
//! The placeholders carry the right number, name, type and main colour. In OCAD the official
//! symbol set of the map kind (ISSprOM 2019, the school set or ISOM 2017-2) replaces them by
//! number ("Load colors and symbols from").

use freemapper_adapter_api::codes;
use std::collections::{HashMap, HashSet};

use super::file::{OcdSymbolKind, TextAlign};
use crate::map_kind::MapKind;
use crate::omap::SymbolSet;

/// freemapper codes whose OCAD number differs from the plain `code × 1000` rule, checked against
/// OCAD's official ISSprOM 2019-2 set (`docs/ocad/ocd12-reference.md` §9).
const NUMBERS: [(&str, i32); 11] = [
    (codes::PAVED_EDGE, 501_100),
    (codes::PAVED_AREA, 501_001),
    (codes::HEAVY_TRAFFIC_BORDERED, 501_020),
    (codes::UNPAVED_PATH_1_4M, 505_000),
    (codes::UNPAVED_TRACK_2M, 505_001),
    (codes::PASSABLE_WALL, 513_100),
    (codes::RETAINED_WALL, 513_200),
    (codes::BUILDING_MINIMUM, 521_003),
    (codes::HEDGE, 411_002),
    (codes::UNCROSSABLE_WATER_FILL, 301_001),
    (codes::WATER_BANK, 301_002),
];

/// The OCAD number of a freemapper symbol code. OCAD reads the part after the dot as a three-place
/// decimal ("501.1" = 501.100); the hedge is 411.002 in ISSprOM 2019-2 but 410.002 in the school
/// set, which follows the first 2019 edition. The exceptions of `NUMBERS` belong to the ISSprOM
/// sets; a forest map's ISOM codes follow the decimal rule.
pub fn ocad_number(code: &str, kind: MapKind) -> Option<i32> {
    if code == codes::HEDGE && kind == MapKind::Schoolyard {
        return Some(410_002);
    }
    if !kind.uses_forest_terrain()
        && let Some(&(_, number)) = NUMBERS.iter().find(|(c, _)| *c == code)
    {
        return Some(number);
    }
    let (main, sub) = code.split_once('.').unwrap_or((code, ""));
    let main: i32 = main.parse().ok()?;
    if sub.len() > 3 || !sub.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let sub: i32 = if sub.is_empty() {
        0
    } else {
        format!("{sub:0<3}").parse().ok()?
    };
    (main > 0 || sub > 0).then_some(main * 1000 + sub)
}

/// Hands out unique OCAD numbers: the table or decimal rule, else the next free number.
#[derive(Debug, Default)]
pub struct Numbers {
    taken: HashSet<i32>,
}

impl Numbers {
    pub fn assign(&mut self, code: &str, kind: MapKind) -> i32 {
        let mut number = ocad_number(code, kind).unwrap_or(999_000);
        while !self.taken.insert(number) {
            number += 1;
        }
        number
    }
}

/// A colour of the OCAD colour table.
#[derive(Debug, Clone, PartialEq)]
pub struct OcdColour {
    /// OOM colour priority, which OOM symbols refer to; also the OCAD colour number.
    pub number: i16,
    pub name: String,
    /// CMYK in percent.
    pub cmyk: [f64; 4],
    pub opacity: f64,
}

impl OcdColour {
    /// The type 9 parameter string.
    pub fn parameter_string(&self) -> String {
        let [c, m, y, k] = self.cmyk;
        format!(
            "{}\tn{}\tc{c:.1}\tm{m:.1}\ty{y:.1}\tk{k:.1}\to0\tt{:.0}",
            self.name,
            self.number,
            self.opacity * 100.0
        )
    }

    /// Index in OCAD's 5 × 5 × 5 icon palette.
    pub fn icon_index(&self) -> u8 {
        let [c, m, y, k] = self.cmyk.map(|v| v / 100.0);
        let level = |v: f64| ((255.0 * (1.0 - v) * (1.0 - k) + 32.0) / 64.0).floor() as u8;
        25 * level(c).min(4) + 5 * level(m).min(4) + level(y).min(4)
    }
}

/// The base letters of U+00C0 to U+00FF (Latin-1), one per code point; `?` where
/// [`latin_base`] writes something else or nothing.
const LATIN_1: &[u8; 64] = b"AAAAAA?CEEEEIIIIDNOOOOO?OUUUUY??aaaaaa?ceeeeiiiidnooooo?ouuuuy?y";

/// The base letters of U+0100 to U+017F (Latin Extended-A), one per code point.
const LATIN_EXTENDED_A: &[u8; 128] = b"AaAaAaCcCcCcCcDdDdEeEeEeEeEeGgGgGgGgHhHhIiIiIiIiIi??JjKkk\
LlLlLlLlLlNnNnNnnNnOoOoOo??RrRrRrSsSsSsSsTtTtTtUuUuUuUuUuUuWwYyYZzZzZzs";

/// The ASCII letters a Latin letter with a mark is formed from (`Č` is `C`, `ø` is `o`, `œ` is
/// `oe`); `None` for everything else. The credits of every region keep their letters by it.
fn latin_base(c: char) -> Option<&'static str> {
    const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let one = |base: u8| {
        let at = LETTERS.bytes().position(|letter| letter == base)?;
        LETTERS.get(at..=at)
    };
    match c {
        'Æ' => Some("AE"),
        'æ' => Some("ae"),
        'Œ' => Some("OE"),
        'œ' => Some("oe"),
        'Ĳ' => Some("IJ"),
        'ĳ' => Some("ij"),
        'Þ' => Some("Th"),
        'þ' => Some("th"),
        '×' => Some("x"),
        'Ș' | 'Ş' => Some("S"),
        'ș' | 'ş' => Some("s"),
        'Ț' | 'Ţ' => Some("T"),
        'ț' | 'ţ' => Some("t"),
        '\u{c0}'..='\u{ff}' => one(LATIN_1[c as usize - 0xc0]),
        '\u{100}'..='\u{17f}' => one(LATIN_EXTENDED_A[c as usize - 0x100]),
        _ => None,
    }
}

/// ASCII for parameter strings and symbol names: German letters transliterated, other Latin
/// letters with a mark written as the letter they are formed from, other non-ASCII characters
/// dropped, tabs replaced by spaces.
pub fn ascii(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'Ä' => out.push_str("Ae"),
            'Ö' => out.push_str("Oe"),
            'Ü' => out.push_str("Ue"),
            '©' => out.push_str("(c)"),
            'ß' => out.push_str("ss"),
            '–' | '—' => out.push('-'),
            '·' => out.push('-'),
            '\t' => out.push(' '),
            c if c.is_ascii() && !c.is_ascii_control() || c == '\r' || c == '\n' => out.push(c),
            c => out.push_str(latin_base(c).unwrap_or_default()),
        }
    }
    out
}

fn attr(e: &quick_xml::events::BytesStart<'_>, name: &str) -> Option<String> {
    crate::omap::symbol_set::attribute(e, name).ok().flatten()
}

fn num(e: &quick_xml::events::BytesStart<'_>, name: &str) -> Option<f64> {
    attr(e, name).and_then(|v| v.parse().ok())
}

/// The colour table in OOM priority order (first is on top).
pub fn colours(set: &SymbolSet) -> Vec<OcdColour> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(&set.colors_xml);
    let mut colours = Vec::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.name().as_ref() == "color" => {
                let percent = |n| num(&e, n).unwrap_or(0.0) * 100.0;
                colours.push(OcdColour {
                    number: num(&e, "priority").unwrap_or(0.0) as i16,
                    name: ascii(&attr(&e, "name").unwrap_or_default()),
                    cmyk: [percent("c"), percent("m"), percent("y"), percent("k")],
                    opacity: num(&e, "opacity").unwrap_or(1.0),
                });
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    colours.sort_by_key(|c| c.number);
    colours
}

/// What a placeholder looks like, in OCAD units (0.01 mm).
#[derive(Debug, Clone, PartialEq)]
pub enum PlaceholderKind {
    /// A dot of `diameter` (0 for none) with an optional ring around it.
    Point {
        color: i16,
        diameter: i16,
        ring: Option<Ring>,
    },
    Line {
        color: i16,
        width: i16,
        dash: Option<(i16, i16)>,
        double: Option<Double>,
    },
    Area {
        color: i16,
        /// Whether the colour fills the area; false when only hatching or the border draws it.
        fill: bool,
        hatch: Option<Hatch>,
        border: Option<Border>,
    },
    Text {
        color: i16,
        size: i16,
        bold: bool,
    },
}

/// The edge lines of a line symbol: OCAD calls them a double line. Sizes in OCAD units (0.01 mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Double {
    /// Of the edge lines, on both sides.
    pub color: i16,
    pub edge_width: i16,
    /// Between the edge lines, as OCAD counts it: the line width less the edge width plus twice
    /// the shift of the edges.
    pub distance: i16,
    pub dash: Option<(i16, i16)>,
}

/// A circle line of a point symbol, in OCAD units (0.01 mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub color: i16,
    pub width: i16,
    /// Of the centre line: the outer diameter less the width.
    pub diameter: i16,
}

/// Parallel lines in an area, in OCAD units (0.01 mm; the angle in 0.1°).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hatch {
    pub color: i16,
    pub width: i16,
    /// Centre to centre.
    pub distance: i16,
    pub angle: i16,
    /// The angle of a second set of lines, which makes a cross hatch.
    pub cross_angle: Option<i16>,
}

/// The outline of an area, drawn as a line symbol of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Border {
    pub color: i16,
    pub width: i16,
    pub dash: Option<(i16, i16)>,
}

impl PlaceholderKind {
    pub fn color(&self) -> i16 {
        match self {
            Self::Point { color, .. }
            | Self::Line { color, .. }
            | Self::Area { color, .. }
            | Self::Text { color, .. } => *color,
        }
    }

    /// The OCAD symbol kind; texts get the alignment of their objects.
    pub fn ocd_kind(&self, align: TextAlign) -> OcdSymbolKind {
        match *self {
            Self::Point {
                color,
                diameter,
                ring,
            } => OcdSymbolKind::Point {
                color,
                diameter,
                ring,
            },
            Self::Line {
                color,
                width,
                dash,
                double,
            } => OcdSymbolKind::Line {
                color,
                width,
                dash,
                double,
            },
            Self::Area {
                color,
                fill,
                hatch,
                border,
            } => OcdSymbolKind::Area {
                color,
                fill,
                hatch,
                // The symbol table gives the border its number.
                border: border.map(|_| 0),
            },
            Self::Text { color, size, bold } => OcdSymbolKind::Text {
                color,
                size,
                bold,
                align,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placeholder {
    pub code: String,
    pub name: String,
    pub kind: PlaceholderKind,
}

/// Default sizes when the OOM symbol gives none: 0.5 mm dot, 0.1 mm line.
const DEFAULT_DOT: i16 = 50;
const DEFAULT_WIDTH: i16 = 10;

/// OOM 0.001 mm → OCAD 0.01 mm.
fn ocad_units(v: f64) -> i16 {
    (v / 10.0).round().clamp(1.0, f64::from(i16::MAX)) as i16
}

/// Main line of an OOM line symbol: colour, width, (dash, gap) when dashed.
type OomLine = (i16, f64, Option<(f64, f64)>);

/// One OOM symbol as far as placeholders need it.
#[derive(Debug, Clone, Default)]
struct OomSymbol {
    code: String,
    name: String,
    kind: u32,
    line: Option<OomLine>,
    border: Option<(i16, f64)>,
    /// Shift and dashes (dash, gap) of `border`, in OOM 0.001 mm.
    border_edge: (f64, Option<(f64, f64)>),
    area_color: Option<i16>,
    pattern_color: Option<i16>,
    /// Hatch patterns: (angle rad, spacing, width, colour).
    hatches: Vec<(f64, f64, f64, i16)>,
    point: Option<(i16, f64, i16, f64)>,
    first_color: Option<i16>,
    text: Option<(f64, bool)>,
    text_color: Option<i16>,
    parts: Vec<u32>,
}

fn color_of(e: &quick_xml::events::BytesStart<'_>, name: &str) -> Option<i16> {
    num(e, name).map(|v| v as i16).filter(|&c| c >= 0)
}

/// Parses the symbols of an OOM symbol set by id.
fn oom_symbols(set: &SymbolSet) -> HashMap<u32, OomSymbol> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(&set.symbols_xml);
    let mut symbols = HashMap::new();
    let mut current: Option<(u32, OomSymbol)> = None;
    // Open elements inside the current top-level symbol (0: its direct children). Point symbol
    // elements nest further `<symbol>`s, which must not end the current one.
    let mut depth = 0usize;
    while let Ok(event) = reader.read_event() {
        let (e, empty) = match event {
            Event::Start(e) => (e, false),
            Event::Empty(e) => (e, true),
            Event::End(_) => {
                if depth == 0 {
                    if let Some((id, symbol)) = current.take() {
                        symbols.insert(id, symbol);
                    }
                } else {
                    depth -= 1;
                }
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        let name = e.name().as_ref().to_string();
        let just_opened = current.is_none();
        match (name.as_str(), current.as_mut()) {
            ("symbol", None) => {
                let id = num(&e, "id").map(|v| v as u32);
                if let Some(id) = id {
                    let symbol = OomSymbol {
                        code: attr(&e, "code").unwrap_or_default(),
                        name: attr(&e, "name").unwrap_or_default(),
                        kind: num(&e, "type").unwrap_or(0.0) as u32,
                        ..OomSymbol::default()
                    };
                    // `<symbol …/>` has no end event: it is complete already.
                    if empty {
                        symbols.insert(id, symbol);
                        continue;
                    }
                    current = Some((id, symbol));
                    depth = 0;
                }
            }
            (_, Some((_, symbol))) => {
                if let Some(c) = color_of(&e, "color")
                    .or_else(|| color_of(&e, "inner_color"))
                    .or_else(|| color_of(&e, "outer_color"))
                {
                    symbol.first_color.get_or_insert(c);
                }
                match name.as_str() {
                    // Combined symbols may define private parts inline.
                    "line_symbol" if symbol.line.is_none() && (depth == 0 || symbol.kind == 16) => {
                        let dash = (attr(&e, "dashed").as_deref() == Some("true")).then(|| {
                            (
                                num(&e, "dash_length").unwrap_or(0.0),
                                num(&e, "break_length").unwrap_or(0.0),
                            )
                        });
                        symbol.line = Some((
                            color_of(&e, "color").unwrap_or(-1),
                            num(&e, "line_width").unwrap_or(0.0),
                            dash,
                        ));
                    }
                    "border" if symbol.border.is_none() => {
                        if let Some(c) = color_of(&e, "color") {
                            symbol.border = Some((c, num(&e, "width").unwrap_or(0.0)));
                            let dash = (attr(&e, "dashed").as_deref() == Some("true")).then(|| {
                                (
                                    num(&e, "dash_length").unwrap_or(0.0),
                                    num(&e, "break_length").unwrap_or(0.0),
                                )
                            });
                            symbol.border_edge = (num(&e, "shift").unwrap_or(0.0), dash);
                        }
                    }
                    "area_symbol"
                        if symbol.area_color.is_none() && (depth == 0 || symbol.kind == 16) =>
                    {
                        symbol.area_color = color_of(&e, "inner_color");
                    }
                    "pattern" => {
                        if symbol.pattern_color.is_none() {
                            symbol.pattern_color = color_of(&e, "color");
                        }
                        if num(&e, "type") == Some(1.0)
                            && let Some(color) = color_of(&e, "color")
                        {
                            symbol.hatches.push((
                                num(&e, "angle").unwrap_or(0.0),
                                num(&e, "line_spacing").unwrap_or(0.0),
                                num(&e, "line_width").unwrap_or(0.0),
                                color,
                            ));
                        }
                    }
                    "point_symbol" if symbol.point.is_none() && depth == 0 => {
                        symbol.point = Some((
                            color_of(&e, "inner_color").unwrap_or(-1),
                            num(&e, "inner_radius").unwrap_or(0.0),
                            color_of(&e, "outer_color").unwrap_or(-1),
                            num(&e, "outer_width").unwrap_or(0.0),
                        ));
                    }
                    "font" => {
                        symbol.text = Some((
                            num(&e, "size").unwrap_or(4000.0),
                            attr(&e, "bold").as_deref() == Some("true"),
                        ));
                    }
                    "text" if symbol.text_color.is_none() => {
                        symbol.text_color = color_of(&e, "color");
                    }
                    "part" => {
                        if let Some(id) = num(&e, "symbol") {
                            symbol.parts.push(id as u32);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        let opened_top_symbol = name == "symbol" && depth == 0 && just_opened;
        if !empty && current.is_some() && !opened_top_symbol {
            depth += 1;
        }
    }
    symbols
}

/// An area symbol: its fill colour or hatching and the given outline.
fn area_kind(s: &OomSymbol, border: Option<Border>) -> PlaceholderKind {
    let hatch = s.hatches.first().map(|&(angle, spacing, width, color)| {
        let deci_degrees = |rad: f64| (rad.to_degrees() * 10.0).round() as i16;
        Hatch {
            color,
            width: ocad_units(width),
            distance: ocad_units(spacing),
            angle: deci_degrees(angle),
            cross_angle: s
                .hatches
                .get(1)
                .filter(|h| h.1 == spacing && h.2 == width && h.3 == color)
                .map(|h| deci_degrees(h.0)),
        }
    });
    PlaceholderKind::Area {
        color: s
            .area_color
            .or(hatch.map(|h| h.color))
            .or(s.pattern_color)
            .unwrap_or(s.first_color.unwrap_or(0)),
        fill: s.area_color.is_some() || hatch.is_none(),
        hatch,
        border,
    }
}

fn placeholder_kind(symbols: &HashMap<u32, OomSymbol>, s: &OomSymbol) -> Option<PlaceholderKind> {
    let fallback = s.first_color.unwrap_or(0);
    match s.kind {
        1 => {
            let (inner, radius, outer, outer_width) = s.point.unwrap_or_default();
            let dot = (inner >= 0 && radius > 0.0).then_some((inner, 2.0 * radius));
            let ring = (outer >= 0 && outer_width > 0.0).then_some(outer);
            let (color, diameter, ring) = match (dot, ring) {
                // A ring around nothing is a disc, which a circle element cannot draw.
                (None, Some(outer)) if radius <= 0.0 => (outer, 2.0 * outer_width, None),
                (None, Some(outer)) => (
                    outer,
                    0.0,
                    Some(Ring {
                        color: outer,
                        width: ocad_units(outer_width),
                        diameter: ocad_units(2.0 * radius + outer_width),
                    }),
                ),
                (Some((color, diameter)), Some(outer)) => (
                    color,
                    diameter,
                    Some(Ring {
                        color: outer,
                        width: ocad_units(outer_width),
                        diameter: ocad_units(2.0 * radius + outer_width),
                    }),
                ),
                (Some((color, diameter)), None) => (color, diameter, None),
                (None, None) => (fallback, f64::from(DEFAULT_DOT) * 10.0, None),
            };
            Some(PlaceholderKind::Point {
                color,
                diameter: if diameter > 0.0 {
                    ocad_units(diameter)
                } else {
                    0
                },
                ring,
            })
        }
        2 => {
            let (color, width, dash) = match s.line {
                Some((color, width, dash)) if color >= 0 && width > 0.0 => (color, width, dash),
                _ => match s.border {
                    Some((color, width)) if width > 0.0 => (color, width, None),
                    _ => (fallback, f64::from(DEFAULT_WIDTH) * 10.0, None),
                },
            };
            // Edge lines beside a main line: both sides alike, the way OOM writes one `<border>`.
            let double = match (s.line, s.border) {
                (Some((_, line_width, _)), Some((edge_color, edge_width)))
                    if line_width > 0.0 && edge_width > 0.0 =>
                {
                    let (shift, edge_dash) = s.border_edge;
                    Some(Double {
                        color: edge_color,
                        edge_width: ocad_units(edge_width),
                        distance: ocad_units(line_width - edge_width + 2.0 * shift),
                        dash: edge_dash.map(|(d, g)| (ocad_units(d), ocad_units(g))),
                    })
                }
                _ => None,
            };
            Some(PlaceholderKind::Line {
                color,
                width: ocad_units(width),
                dash: dash.map(|(d, g)| (ocad_units(d), ocad_units(g))),
                double,
            })
        }
        4 => Some(area_kind(
            s,
            s.border
                .filter(|&(_, width)| width > 0.0)
                .map(|(color, width)| Border {
                    color,
                    width: ocad_units(width),
                    dash: None,
                }),
        )),
        8 => {
            let (size_um, bold) = s.text.unwrap_or((4000.0, false));
            // Em size in mm → points × 10.
            let size = (10.0 * size_um / 1000.0 / 25.4 * 72.0).round() as i16;
            Some(PlaceholderKind::Text {
                color: s.text_color.unwrap_or(fallback),
                size,
                bold,
            })
        }
        16 => {
            let parts: Vec<PlaceholderKind> = s
                .parts
                .iter()
                .filter_map(|id| symbols.get(id))
                .filter_map(|part| placeholder_kind(symbols, part))
                .collect();
            let own = [
                s.area_color.map(|_| area_kind(s, None)),
                s.line.map(|(color, width, dash)| PlaceholderKind::Line {
                    color: if color >= 0 { color } else { fallback },
                    width: ocad_units(width.max(f64::from(DEFAULT_WIDTH) * 10.0)),
                    dash: dash.map(|(d, g)| (ocad_units(d), ocad_units(g))),
                    double: None,
                }),
            ];
            let parts: Vec<PlaceholderKind> =
                parts.into_iter().chain(own.into_iter().flatten()).collect();
            // OCAD has no combined symbols: the area carries the first line part as its border.
            let line = parts.iter().find_map(|k| match *k {
                PlaceholderKind::Line {
                    color, width, dash, ..
                } => Some(Border { color, width, dash }),
                _ => None,
            });
            let area = parts.iter().find_map(|k| match *k {
                PlaceholderKind::Area { .. } => Some(k.clone()),
                _ => None,
            });
            match area {
                Some(PlaceholderKind::Area {
                    color,
                    fill,
                    hatch,
                    border,
                }) => Some(PlaceholderKind::Area {
                    color,
                    fill,
                    hatch,
                    border: border.or(line),
                }),
                _ => parts
                    .iter()
                    .find(|k| matches!(k, PlaceholderKind::Line { .. }))
                    .or(parts.first())
                    .cloned(),
            }
        }
        _ => None,
    }
}

/// Placeholders for the symbols of `set`, by OOM symbol id.
pub fn placeholders(set: &SymbolSet) -> HashMap<u32, Placeholder> {
    let symbols = oom_symbols(set);
    symbols
        .iter()
        .filter_map(|(&id, s)| {
            Some((
                id,
                Placeholder {
                    code: s.code.clone(),
                    name: ascii(s.name.trim()),
                    kind: placeholder_kind(&symbols, s)?,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_ocads_decimal_rule() {
        for (code, number) in [
            ("101", 101_000),
            ("501.1", 501_100),
            ("501.5", 501_001),
            ("501.10", 501_020),
            ("505.1", 505_000),
            ("505.2", 505_001),
            ("513.2", 513_200),
            ("509.1", 509_100),
            ("509.2", 509_200),
            ("521", 521_000),
            ("521.1", 521_003),
            ("993", 993_000),
            ("530.25", 530_250),
        ] {
            assert_eq!(ocad_number(code, MapKind::Sprint), Some(number), "{code}");
        }
        assert_eq!(ocad_number("abc", MapKind::Sprint), None);
        assert_eq!(ocad_number("1.2345", MapKind::Sprint), None);
    }

    #[test]
    fn ocad_numbers_for_water() {
        for kind in [MapKind::Sprint, MapKind::Schoolyard] {
            assert_eq!(ocad_number("301.1", kind), Some(301_001));
            assert_eq!(ocad_number("301.6", kind), Some(301_002));
            for (code, number) in [
                ("301", 301_000),
                ("305", 305_000),
                ("306", 306_000),
                ("311", 311_000),
                ("312", 312_000),
                ("313", 313_000),
            ] {
                assert_eq!(ocad_number(code, kind), Some(number), "{code}");
            }
            let set = kind.symbol_set(kind.default_scale());
            let all = placeholders(&set);
            let kind_of = |code: &str| all[&set.id_for_code(code).unwrap()].kind.clone();
            assert!(matches!(kind_of("301.1"), PlaceholderKind::Area { .. }));
            assert!(matches!(kind_of("301.6"), PlaceholderKind::Line { .. }));
        }
    }

    #[test]
    fn hedge_number_depends_on_kind() {
        assert_eq!(ocad_number("410.1", MapKind::Sprint), Some(411_002));
        // A forest map has ISOM codes: the decimal rule, not the ISSprOM exceptions.
        assert_eq!(ocad_number("301.1", MapKind::Forest), Some(301_100));
        assert_eq!(ocad_number("521.1", MapKind::Forest), Some(521_100));
        assert_eq!(ocad_number("505", MapKind::Forest), Some(505_000));
        assert_eq!(ocad_number("410.1", MapKind::Schoolyard), Some(410_002));
    }

    #[test]
    fn unknown_codes_get_unique_numbers() {
        let mut numbers = Numbers::default();
        assert_eq!(numbers.assign("530.1", MapKind::Sprint), 530_100);
        assert_eq!(numbers.assign("530.10", MapKind::Sprint), 530_101);
        assert_eq!(numbers.assign("x", MapKind::Sprint), 999_000);
        assert_eq!(numbers.assign("y", MapKind::Sprint), 999_001);
    }

    #[test]
    fn colours_keep_priority_order() {
        let colours = colours(&SymbolSet::issprom_2019());
        assert_eq!(colours.len(), 32);
        assert_eq!(colours[0].number, 0);
        assert_eq!(colours[0].name, "Purple for course overprint");
        let black = &colours[2];
        assert_eq!(
            black.parameter_string(),
            "Black 100%\tn2\tc0.0\tm0.0\ty0.0\tk100.0\to0\tt100"
        );
        assert_eq!(black.icon_index(), 0);
        assert_eq!(
            colours[8].parameter_string(),
            "Brown 100%\tn8\tc25.0\tm75.0\ty100.0\tk0.0\to0\tt100",
            "IOF Rev. 4"
        );
        let white = &colours[1];
        assert_eq!(white.icon_index(), 124);
        assert!(colours.windows(2).all(|w| w[0].number < w[1].number));
    }

    #[test]
    fn walkable_area_is_the_last_ocad_colour_and_symbol_990() {
        let set = MapKind::Sprint.symbol_set(4000);
        let colours = colours(&set);
        assert_eq!(colours.len(), 33);
        let base = colours.last().unwrap();
        assert_eq!(
            base.parameter_string(),
            "Lower brown 30% for walkable area\tn32\tc6.0\tm23.0\ty33.0\tk0.0\to0\tt100"
        );
        assert_eq!(base.cmyk, colours[14].cmyk);
        assert_eq!(ocad_number("990", MapKind::Sprint), Some(990_000));
        let all = placeholders(&set);
        let walkable = all.values().find(|p| p.code == "990").unwrap();
        assert!(matches!(
            walkable.kind,
            PlaceholderKind::Area {
                color: 32,
                fill: true,
                ..
            }
        ));
        assert_eq!(walkable.name, "Walkable area (base fill)");
    }

    #[test]
    fn names_are_ascii() {
        assert_eq!(
            ascii("Straßenverkehr · Äquidistanz\tgrün"),
            "Strassenverkehr - Aequidistanz gruen"
        );
        assert_eq!(ascii("© GeoBasis-DE/LGB"), "(c) GeoBasis-DE/LGB");
        assert_eq!(ascii("Ω"), "");
        assert_eq!(
            ascii("Świnoujście Łódź, Żółć Wągrów"),
            "Swinoujscie Lodz, Zolc Wagrow"
        );
    }

    /// A credit keeps its letters in the note of the OCAD file: every Latin letter with a mark
    /// falls back to the letter it is formed from, in the languages of all regions.
    #[test]
    fn latin_letters_of_every_region_keep_their_base_letter() {
        for (text, expected) in [
            ("© ČÚZK (CC BY 4.0)", "(c) CUZK (CC BY 4.0)"),
            ("Český úřad zeměměřický", "Cesky urad zememericky"),
            (
                "Miljødirektoratet, Århus, Færøerne",
                "Miljodirektoratet, Arhus, Faeroerne",
            ),
            (
                "Naturvårdsverket, Riksantikvarieämbetet",
                "Naturvardsverket, Riksantikvarieaembetet",
            ),
            (
                "Géoportail, forêt, Île, cœur, garçon",
                "Geoportail, foret, Ile, coeur, garcon",
            ),
            (
                "Dirección General del Catastro, España",
                "Direccion General del Catastro, Espana",
            ),
            ("Direção-Geral do Território", "Direcao-Geral do Territorio"),
            ("Põlva, Šiauliai, Rīga, Győr", "Polva, Siauliai, Riga, Gyor"),
            ("Þingvellir, Ðakovo, Ĳssel", "Thingvellir, Dakovo, IJssel"),
        ] {
            assert_eq!(ascii(text), expected);
        }
        // The Polish letters of ADR 0164, each with the letter it is formed from.
        assert_eq!(ascii("ąćęłńóśźżĄĆĘŁŃÓŚŹŻ"), "acelnoszzACELNOSZZ");
        // Signs that are no letters, and letters of other scripts, are still left out.
        assert_eq!(ascii("5 × 7 ÷ 2 ¿Київ?"), "5 x 7  2 ?");
    }

    #[test]
    fn areas_keep_their_outline_and_hatching() {
        let set = SymbolSet::issprom_2019().with_sheet_symbols();
        let all = placeholders(&set);
        let by_code = |code: &str| {
            all.values()
                .find(|p| p.code == code)
                .unwrap_or_else(|| panic!("{code}"))
                .kind
                .clone()
        };
        let PlaceholderKind::Area { border, .. } = by_code("521") else {
            panic!("a building is an area");
        };
        assert!(border.is_some_and(|b| b.width > 0), "{border:?}");
        let PlaceholderKind::Area { hatch, .. } = by_code("408.1") else {
            panic!("408.1 is an area");
        };
        let hatch = hatch.expect("the dense vegetation is hatched");
        assert_eq!((hatch.distance, hatch.width, hatch.angle), (150, 40, 900));
    }

    #[test]
    fn area_fill_and_cross_hatch_follow_the_symbol() {
        let hatched = |inner: Option<i16>, hatches: Vec<(f64, f64, f64, i16)>| OomSymbol {
            area_color: inner,
            hatches,
            ..OomSymbol::default()
        };
        let area = |s: &OomSymbol| match area_kind(s, None) {
            PlaceholderKind::Area {
                color, fill, hatch, ..
            } => (color, fill, hatch),
            other => panic!("{other:?}"),
        };
        let line = (0.0, 600.0, 100.0, 5);
        // Hatching alone leaves the area unfilled; a fill colour or no hatching fills it.
        assert_eq!(area(&hatched(None, vec![line])).0, 5);
        assert!(!area(&hatched(None, vec![line])).1);
        assert!(area(&hatched(Some(3), vec![line])).1);
        assert_eq!(area(&hatched(Some(3), vec![line])).0, 3);
        assert!(area(&hatched(None, vec![])).1);
        // A second set of the same spacing, width and colour makes a cross hatch.
        let across = (std::f64::consts::FRAC_PI_2, 600.0, 100.0, 5);
        let cross = area(&hatched(None, vec![line, across])).2.unwrap();
        assert_eq!((cross.angle, cross.cross_angle), (0, Some(900)));
        for other in [
            (0.5, 700.0, 100.0, 5),
            (0.5, 600.0, 200.0, 5),
            (0.5, 600.0, 100.0, 6),
        ] {
            let plain = area(&hatched(None, vec![line, other])).2.unwrap();
            assert_eq!(plain.cross_angle, None, "{other:?}");
        }
    }

    #[test]
    fn line_edges_follow_the_border() {
        let line = |line_width: f64, border: Option<(i16, f64)>| {
            let s = OomSymbol {
                kind: 2,
                line: Some((14, line_width, None)),
                border,
                border_edge: (50.0, Some((2000.0, 250.0))),
                ..OomSymbol::default()
            };
            match placeholder_kind(&HashMap::new(), &s) {
                Some(PlaceholderKind::Line { double, .. }) => double,
                other => panic!("{other:?}"),
            }
        };
        // Width 350, edges 100 wide and 50 off the line: 350 - 100 + 2 * 50, in 0.01 mm.
        assert_eq!(
            line(350.0, Some((15, 100.0))),
            Some(Double {
                color: 15,
                edge_width: 10,
                distance: 35,
                dash: Some((200, 25))
            })
        );
        assert_eq!(line(350.0, Some((15, 0.0))), None);
        assert_eq!(line(0.0, Some((15, 100.0))), None);
        assert_eq!(line(350.0, None), None);
    }

    #[test]
    fn point_rings_and_dots() {
        let point = |inner: i16, radius: f64, outer: i16, width: f64| {
            let s = OomSymbol {
                kind: 1,
                point: Some((inner, radius, outer, width)),
                first_color: Some(1),
                ..OomSymbol::default()
            };
            placeholder_kind(&HashMap::new(), &s)
        };
        let ring = |color, width, diameter| {
            Some(Ring {
                color,
                width,
                diameter,
            })
        };
        // Radius 300 and ring width 100 (OOM 0.001 mm): the centre line has Ø 70, in 0.01 mm.
        assert_eq!(
            point(2, 300.0, 5, 100.0),
            Some(PlaceholderKind::Point {
                color: 2,
                diameter: 60,
                ring: ring(5, 10, 70)
            })
        );
        assert_eq!(
            point(-1, 300.0, 5, 100.0),
            Some(PlaceholderKind::Point {
                color: 5,
                diameter: 0,
                ring: ring(5, 10, 70)
            })
        );
        // Without a point element the symbol is a 0.5 mm dot in its first colour.
        let bare = OomSymbol {
            kind: 1,
            first_color: Some(8),
            ..OomSymbol::default()
        };
        assert_eq!(
            placeholder_kind(&HashMap::new(), &bare),
            Some(PlaceholderKind::Point {
                color: 8,
                diameter: 50,
                ring: None
            })
        );
        // A ring around nothing is a disc of the ring's outer diameter.
        assert_eq!(
            point(-1, 0.0, 5, 100.0),
            Some(PlaceholderKind::Point {
                color: 5,
                diameter: 20,
                ring: None
            })
        );
        assert_eq!(
            point(2, 300.0, -1, 0.0),
            Some(PlaceholderKind::Point {
                color: 2,
                diameter: 60,
                ring: None
            })
        );
    }

    #[test]
    fn an_area_border_needs_a_width() {
        let area = |width: f64| OomSymbol {
            kind: 4,
            area_color: Some(2),
            border: Some((7, width)),
            ..OomSymbol::default()
        };
        let border = |width: f64| match placeholder_kind(&HashMap::new(), &area(width)) {
            Some(PlaceholderKind::Area { border, .. }) => border,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            border(200.0),
            Some(Border {
                color: 7,
                width: 20,
                dash: None
            })
        );
        assert_eq!(border(0.0), None);
    }

    #[test]
    fn placeholder_colour_is_the_symbols_colour() {
        let kinds = [
            PlaceholderKind::Point {
                color: 3,
                diameter: 10,
                ring: None,
            },
            PlaceholderKind::Line {
                color: 4,
                width: 10,
                dash: None,
                double: None,
            },
            PlaceholderKind::Area {
                color: 5,
                fill: true,
                hatch: None,
                border: None,
            },
            PlaceholderKind::Text {
                color: 6,
                size: 100,
                bold: false,
            },
        ];
        assert_eq!(kinds.map(|k| k.color()), [3, 4, 5, 6]);
    }

    #[test]
    fn line_area_point_text_placeholders() {
        let set = SymbolSet::issprom_2019().with_sheet_symbols();
        let all = placeholders(&set);
        let by_code = |code: &str| {
            all.values()
                .find(|p| p.code == code)
                .unwrap_or_else(|| panic!("{code}"))
                .clone()
        };
        assert_eq!(
            by_code("505.1").kind,
            PlaceholderKind::Line {
                color: 14,
                width: 35,
                dash: None,
                double: Some(Double {
                    color: 15,
                    edge_width: 10,
                    distance: 35,
                    dash: Some((200, 25))
                })
            }
        );
        assert!(matches!(
            by_code("520").kind,
            PlaceholderKind::Area { color: 22, .. }
        ));
        assert_eq!(
            by_code("418").kind,
            PlaceholderKind::Point {
                color: 21,
                diameter: 20,
                ring: Some(Ring {
                    color: 3,
                    width: 30,
                    diameter: 50
                })
            }
        );
        assert_eq!(
            by_code("991").kind,
            PlaceholderKind::Text {
                color: 2,
                size: 142,
                bold: true
            }
        );
        assert_eq!(
            by_code("505.1").name,
            "Unpaved footpath or track, footprint: 1.4 m"
        );
    }

    #[test]
    fn school_set_symbols_get_placeholders() {
        let set = SymbolSet::school_2019();
        let all = placeholders(&set);
        assert_eq!(all.len(), set.symbol_count());
        for code in ["321", "541", "542", "543", "544", "545"] {
            let id = set.id_for_code(code).unwrap();
            assert_eq!(all[&id].code, code);
        }
    }

    #[test]
    fn empty_symbol_elements_do_not_swallow_the_next() {
        let omap = include_str!("../../../../assets/symbol-sets/ISSprOM 2019_4000.omap");
        let at = omap.find("<symbol type=").unwrap();
        let omap = format!(
            r#"{}<symbol type="1" id="900" code="900" name="Empty"/>{}"#,
            &omap[..at],
            &omap[at..]
        );
        let set = SymbolSet::from_omap_xml(&omap).unwrap();
        let all = placeholders(&set);
        let first = set.id_for_code("101").unwrap();
        assert_eq!(all[&first].code, "101");
    }

    #[test]
    fn every_symbol_gets_a_placeholder_despite_nested_elements() {
        let set = SymbolSet::issprom_2019();
        let all = placeholders(&set);
        assert_eq!(all.len(), set.symbol_count());
        for (code, _) in [("543", ()), ("418", ()), ("521", ())] {
            if let Some(id) = set.id_for_code(code) {
                assert_eq!(all[&id].code, code);
            }
        }
        for id in 0..set.symbol_count() as u32 {
            if let Some(p) = all.get(&id) {
                assert_eq!(set.id_for_code(&p.code), Some(id), "{p:?}");
            }
        }
    }

    #[test]
    fn combined_symbols_use_their_area_part() {
        let set = SymbolSet::issprom_2019();
        let all = placeholders(&set);
        let building = all.values().find(|p| p.code == "521").unwrap();
        assert!(
            matches!(building.kind, PlaceholderKind::Area { .. }),
            "{building:?}"
        );
        let paved = all.values().find(|p| p.code == "501.10").unwrap();
        assert!(
            matches!(paved.kind, PlaceholderKind::Area { .. }),
            "{paved:?}"
        );
    }

    /// Letters that the tables by code point do not give: ligatures and `ș` outside them.
    #[test]
    fn letters_outside_the_tables_keep_their_base() {
        assert_eq!(ascii("Œ ĳ ș ş"), "OE ij s s");
    }
}
