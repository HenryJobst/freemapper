// SPDX-License-Identifier: AGPL-3.0-or-later

//! Symbol sets: symbols copied verbatim from OOM symbol set files, colours in the CMYK of IOF
//! "Printing and Colour Definitions" Rev. 4 (see `assets/symbol-sets/README.md`).

use super::OmapError;
use super::enlarge::enlarge_symbols;
use crate::measure::{PaperMm, PaperMm2};
use freemapper_adapter_api::codes;

/// Symbol number of a norm, e.g. "521" or "501.5".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolCode(pub String);

/// Colours, symbols and grid of a symbol set as raw OOM XML fragments plus a code → id table.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolSet {
    /// Value of `<symbols id="…">`, e.g. "ISSprOM 2019".
    pub name: String,
    pub scale_denominator: u32,
    pub colors_xml: String,
    pub symbols_xml: String,
    pub grid_xml: String,
    codes: Vec<(SymbolCode, u32)>,
    /// Codes of another norm and the code of this set that draws them, `None` for a code this
    /// set leaves out (`isom-aliases.toml`); asked before `codes`.
    aliases: Vec<(String, Option<String>)>,
    /// The factor its symbols are enlarged by against the norm (ISSprOM 2019 at 1:4000, ISOM
    /// 2017-2 at 1:15000); 1 for a set read as it is.
    enlargement: f64,
}

const SCHOOL_2019_ADDITIONS: &str =
    include_str!("../../../../assets/symbol-sets/school-2019-additions.xml");
const SHEET_ADDITIONS: &str = include_str!("../../../../assets/symbol-sets/sheet-additions.xml");
const WALKABLE_AREA_ADDITIONS: &str =
    include_str!("../../../../assets/symbol-sets/walkable-area-additions.xml");
/// The code of the walkable area (belaufbare Fläche), the base fill of the sprint map.
pub const WALKABLE_AREA_CODE: &str = codes::WALKABLE_AREA;
/// The colour of the walkable area: the CMYK and spot colour mix of "Lower brown 30%" (501.5,
/// IOF Rev. 4: 6/23/33/0), at a priority behind every other colour, so that it is painted first
/// and everything else lies on it. `{priority}` is the next free priority.
const WALKABLE_AREA_COLOUR: &str = r#"<color priority="{priority}" name="Lower brown 30% for walkable area" c="0.06" m="0.23" y="0.33" k="0" opacity="1"><spotcolors knockout="true"><component factor="0.3" spotcolor="8"/></spotcolors><cmyk method="custom"/><rgb method="cmyk" r="0.94" g="0.77" b="0.67"/></color>"#;
/// The code of the paper frame line, the helper symbol of `templates/paper-frame.omap`. The
/// norms number their symbols from 101 to 799 (ISOM 2017-2, ISSprOM 2019-2 and the school set);
/// freemapper keeps 990 and up for its own symbols (990 to 994), and 995 is the next free one
/// there. It lives only in the frame document's copy of the symbol set.
pub const PAPER_FRAME_CODE: &str = codes::PAPER_FRAME;
const PAPER_FRAME_ADDITIONS: &str =
    include_str!("../../../../assets/symbol-sets/paper-frame-additions.xml");
/// The colour of the paper frame line: the full red of OOM's "Red for logos" (0/100/100/0, RGB
/// 1/0/0) as a spot colour of its own. No norm map colour is red, so the line is not taken for
/// map content (the course overprint is purple), and it reads over the greens and greys of an
/// orthophoto. `{priority}` is the next free priority.
const PAPER_FRAME_COLOUR: &str = r#"<color priority="{priority}" name="Red for paper frames" c="0" m="1" y="1" k="0" opacity="1"><spotcolors knockout="true"><namedcolor>PAPER FRAME RED</namedcolor></spotcolors><cmyk method="custom"/><rgb method="cmyk" r="1" g="0" b="0"/></color>"#;
/// IOF school symbol set 2019: all ISSprOM 2019 symbols are enlarged to 125 %.
pub const SCHOOL_SYMBOL_ENLARGEMENT: f64 = 1.25;

const ISSPROM_2019_4000: &str =
    include_str!("../../../../assets/symbol-sets/ISSprOM 2019_4000.omap");
const ISOM_2017_2_15000: &str =
    include_str!("../../../../assets/symbol-sets/ISOM 2017-2_15000.omap");
const ISMTBOM_ADDITIONS: &str =
    include_str!("../../../../assets/symbol-sets/ismtbom-additions.xml");
/// The other riding symbols of ISMTBOM 2022 Rev. 4, with the colours of the base set as
/// placeholders (`{black}`, `{purple}`, `{white}`, `{road_fill}`, `{road_border}`, `{orange}`).
const ISMTBOM_RIDING_ADDITIONS: &str =
    include_str!("../../../../assets/symbol-sets/ismtbom-riding-additions.xml");
/// ISMTBOM 2022 Rev. 4 orange (60 % magenta, 100 % yellow) of the symbols where riding is
/// permitted (824 to 830), appended behind all other colours of the set.
const MTBO_ORANGE_COLOUR: &str = r#"<color priority="{priority}" name="Orange for riding permission" c="0" m="0.6" y="1" k="0" opacity="1"><spotcolors knockout="true"><namedcolor>ORANGE</namedcolor></spotcolors><cmyk method="custom"/><rgb method="cmyk" r="1" g="0.4" b="0"/></color>"#;
/// The white of the mask under brown point symbols (ISMTBOM 824 and 826, ADR 0267): a knockout of
/// the orange, which comes next in the colour table, so that it lies above the orange and below
/// every other colour.
const MTBO_MASK_COLOUR: &str = r#"<color priority="{priority}" name="White mask for riding permission" c="0" m="0" y="0" k="0" opacity="1"><spotcolors knockout="true"><component factor="0" spotcolor="{next}"/></spotcolors><cmyk method="spotcolor"/><rgb method="spotcolor" r="1" g="1" b="1"/></color>"#;
const ISOM_ALIASES: &str = include_str!("../../../../assets/symbol-sets/isom-aliases.toml");

/// `isom-aliases.toml`.
#[derive(serde::Deserialize)]
struct AliasTable {
    drop: Vec<String>,
    alias: std::collections::BTreeMap<String, String>,
}

impl SymbolSet {
    /// Extracts colours, symbols, grid and the code → id table from an OOM map file.
    pub fn from_omap_xml(xml: &str) -> Result<Self, OmapError> {
        use quick_xml::Reader;
        use quick_xml::events::Event;

        let mut reader = Reader::from_str(xml);
        let mut stack: Vec<String> = Vec::new();
        let mut scale_denominator = None;
        let mut name = None;
        let (mut colors, mut symbols, mut grid) = (None, None, None);
        let (mut colors_start, mut symbols_start) = (0, 0);
        let mut codes = Vec::new();

        loop {
            let before = position(&reader);
            let event = reader
                .read_event()
                .map_err(|e| OmapError::Xml(e.to_string()))?;
            let after = position(&reader);
            let (e, is_start) = match event {
                Event::Start(e) => (e, true),
                Event::Empty(e) => (e, false),
                Event::End(e) => {
                    match e.name().as_ref() {
                        "colors" => colors = Some(xml[colors_start..after].to_string()),
                        "symbols" => symbols = Some(xml[symbols_start..after].to_string()),
                        _ => {}
                    }
                    stack.pop();
                    continue;
                }
                Event::Eof => break,
                _ => continue,
            };
            let tag = e.name().as_ref().to_string();
            let parent = stack.last().map(String::as_str);
            match (tag.as_str(), parent) {
                ("georeferencing", _) => {
                    scale_denominator = attribute(&e, "scale")?.and_then(|v| v.parse().ok());
                }
                ("colors", _) => colors_start = before,
                ("symbols", _) => {
                    symbols_start = before;
                    name = attribute(&e, "id")?;
                }
                ("symbol", Some("symbols")) => {
                    let id = attribute(&e, "id")?.and_then(|v| v.parse::<u32>().ok());
                    let code = attribute(&e, "code")?;
                    if let (Some(id), Some(code)) = (id, code) {
                        codes.push((SymbolCode(code), id));
                    }
                }
                ("grid", Some("view")) => grid = Some(xml[before..after].to_string()),
                _ => {}
            }
            if is_start {
                stack.push(tag);
            }
        }

        Ok(Self {
            name: name.ok_or(OmapError::MissingElement("symbols"))?,
            scale_denominator: scale_denominator
                .ok_or(OmapError::MissingElement("georeferencing"))?,
            colors_xml: colors.ok_or(OmapError::MissingElement("colors"))?,
            symbols_xml: symbols.ok_or(OmapError::MissingElement("symbols"))?,
            grid_xml: grid.unwrap_or_default(),
            codes,
            aliases: Vec::new(),
            enlargement: 1.0,
        })
    }

    /// ISSprOM 2019 at 1:4000 as shipped with OOM, with the colours of IOF Rev. 4.
    pub fn issprom_2019() -> Self {
        Self::from_omap_xml(ISSPROM_2019_4000).expect("embedded ISSprOM 2019 symbol set is valid")
    }

    /// ISSprOM 2019 as shipped for 1:4000, its symbols enlarged by `enlargement` (2.0 for
    /// 1:2000) and its georeferencing scale 4000 / `enlargement`. At 1.0 it is
    /// [`SymbolSet::issprom_2019`] byte for byte.
    pub fn issprom_2019_enlarged(enlargement: f64) -> Self {
        let issprom = Self::issprom_2019();
        if enlargement == 1.0 {
            return issprom;
        }
        let symbols = enlarge_symbols(&issprom.symbols_xml, enlargement)
            .expect("embedded ISSprOM 2019 symbols are valid XML");
        let scale = (f64::from(issprom.scale_denominator) / enlargement).round();
        let map = ISSPROM_2019_4000
            .replacen(&issprom.symbols_xml, &symbols, 1)
            .replacen(
                r#"<georeferencing scale="4000""#,
                &format!(r#"<georeferencing scale="{scale}""#),
                1,
            );
        Self {
            enlargement,
            ..Self::from_omap_xml(&map).expect("generated ISSprOM 2019 symbol set is valid")
        }
    }

    /// ISOM 2017-2 as shipped with OOM for 1:15000, with the colours of IOF Rev. 4, its symbols
    /// enlarged by `enlargement` (1.5 for 1:10000, 2.0 for 1:7500). It answers the ISSprOM codes
    /// the build modules use through `isom-aliases.toml`.
    pub fn isom_2017_2(enlargement: f64) -> Self {
        let isom = Self::from_omap_xml(ISOM_2017_2_15000)
            .expect("embedded ISOM 2017-2 symbol set is valid");
        let symbols = enlarge_symbols(&isom.symbols_xml, enlargement)
            .expect("embedded ISOM 2017-2 symbols are valid XML");
        let scale = (f64::from(isom.scale_denominator) / enlargement).round();
        let map = ISOM_2017_2_15000
            .replacen(&isom.symbols_xml, &symbols, 1)
            .replacen(
                r#"<georeferencing scale="15000""#,
                &format!(r#"<georeferencing scale="{scale}""#),
                1,
            );
        let table: AliasTable =
            toml::from_str(ISOM_ALIASES).expect("embedded isom-aliases.toml is valid");
        let aliases = table
            .drop
            .into_iter()
            .map(|code| (code, None))
            .chain(table.alias.into_iter().map(|(from, to)| (from, Some(to))))
            .collect();
        Self {
            aliases,
            enlargement,
            ..Self::from_omap_xml(&map).expect("generated ISOM 2017-2 symbol set is valid")
        }
    }

    /// MTBO starter set with ISOM background symbols and ISMTBOM 2022 riding symbols.
    pub fn ismtbom_2022(scale: u32, enlargement: f64) -> Self {
        let mut base = Self::isom_2017_2(enlargement);
        let scaled_road = |width: f64, shift: f64| {
            format!(
                r#"<border color="14" width="{:.0}" shift="{:.0}"/>"#,
                width * enlargement,
                shift * enlargement
            )
        };
        base.symbols_xml =
            base.symbols_xml
                .replacen(&scaled_road(140.0, 70.0), &scaled_road(180.0, 90.0), 1);
        base.symbols_xml =
            base.symbols_xml
                .replacen(r#"id="ISOM 2017-2""#, r#"id="ISMTBOM 2022""#, 1);
        // Rev. 4 uses a blue 0.12 mm north line at the base scale.
        base.symbols_xml =
            replace_first_attribute_after(&base.symbols_xml, r#" code="601.1""#, "color", "5");
        base.symbols_xml = replace_first_attribute_after(
            &base.symbols_xml,
            r#" code="601.1""#,
            "line_width",
            &(120.0 * enlargement).round().to_string(),
        );
        // 501: the thin black border of the paved area is 0.18 mm since the revision of
        // 2023-02-01 (ISOM: 0.14 mm).
        base.symbols_xml = replace_first_attribute_after(
            &base.symbols_xml,
            r#"name="Paved area, bounding line (below"#,
            "line_width",
            &(180.0 * enlargement).round().to_string(),
        );
        base.symbols_xml = replace_first_attribute_after(
            &base.symbols_xml,
            r#"name="Paved area, bounding line""#,
            "line_width",
            &(180.0 * enlargement).round().to_string(),
        );
        base.scale_denominator = scale;
        // ISOM keeps a hidden 502.1 for migration from ISOM2000; ISMTBOM 2022 gives the code to
        // the unpaved road, and a code must name one symbol only (ADR 0269).
        base.symbols_xml = without_symbol(&base.symbols_xml, codes::WIDE_ROAD_VARIANT);
        // The code table still holds the old ids; adding nothing reads the symbols again.
        base = base.with_additions("");
        let additions = enlarge_symbols(ISMTBOM_ADDITIONS, enlargement)
            .expect("embedded MTBO symbols are valid XML");
        base.with_additions(&additions).with_mtbo_riding_symbols(
            enlargement,
            [
                ("black", 2),
                ("purple", 7),
                ("white", 4),
                ("brown", 6),
                ("upper_purple", 0),
            ],
            (11, 14),
        )
    }

    /// This set plus the riding symbols of ISMTBOM 2022 Rev. 4 beside 815–822: the unpaved road
    /// 502.1, the track end 823, the areas and narrow rides where riding is permitted (824 to
    /// 830) and the one-way chevron 841, and the white mask under its brown point symbols (ADR
    /// 0267), and the purple symbols 717 to 719 of the mapper (ADR 0270). `colours` names the base
    /// set's black, purple (under black), white (a knockout), brown and upper purple (over black);
    /// `road` is its fill and border of the paved road 502.
    fn with_mtbo_riding_symbols(
        &self,
        enlargement: f64,
        colours: [(&str, usize); 5],
        road: (usize, usize),
    ) -> Self {
        let (set, mask) = self.with_colour(MTBO_MASK_COLOUR);
        let (mut set, orange) = set.with_colour(MTBO_ORANGE_COLOUR);
        let brown = colours
            .iter()
            .find_map(|&(name, index)| (name == "brown").then_some(index))
            .expect("the base set names its brown");
        let margin = (100.0 * enlargement).round() as i64;
        set.symbols_xml = super::mask::with_white_mask(&set.symbols_xml, brown, mask, margin);
        let mut xml = ISMTBOM_RIDING_ADDITIONS
            .replace("{orange}", &orange.to_string())
            .replace("{road_fill}", &road.0.to_string())
            .replace("{road_border}", &road.1.to_string());
        for (name, index) in colours {
            xml = xml.replace(&format!("{{{name}}}"), &index.to_string());
        }
        let additions =
            enlarge_symbols(&xml, enlargement).expect("embedded MTBO symbols are valid XML");
        set.with_additions(&additions)
    }

    /// Adds ISMTBOM route symbols to a sprint or schoolyard symbol set. These share the
    /// ISSprOM colour table, including its black and road casing colours.
    pub(crate) fn with_mtbo_routes(mut self, scale: u32, enlargement: f64) -> Self {
        const ROAD: &str = r#"<symbol type="2" id="@" code="502" name="Paved road"><line_symbol color="13" line_width="300" minimum_length="0" join_style="1" cap_style="0"><borders><border color="2" width="180" shift="90"/></borders></line_symbol></symbol>"#;
        self.symbols_xml =
            self.symbols_xml
                .replacen(&format!(r#"id="{}""#, self.name), r#"id="ISMTBOM 2022""#, 1);
        self.scale_denominator = scale;
        self.enlargement = enlargement;
        // 501.1, the edge of a paved area: 0.18 mm since 2023-02-01, in the combined 501 and alone.
        let width = (180.0 * enlargement).round().to_string();
        let mut from = 0;
        while let Some(at) = self.symbols_xml[from..].find(r#" code="501.1" name=" Step or edge"#) {
            let anchor = from + at;
            let xml = &self.symbols_xml[anchor..];
            self.symbols_xml = format!(
                "{}{}",
                &self.symbols_xml[..anchor],
                replace_first_attribute_after(xml, "", "line_width", &width)
            );
            from = anchor + 1;
        }
        // 501: ISMTBOM has one paved area, brown 50 %; ISSprOM's light-traffic fill is lower brown 30 %.
        self.symbols_xml = replace_first_attribute_after(
            &self.symbols_xml,
            r#" code="501.5" name="Paved area, light traffic""#,
            "inner_color",
            "13",
        );
        let routes = ISMTBOM_ADDITIONS.replace(r#"color="8""#, r#"color="2""#);
        let additions = enlarge_symbols(&format!("{ROAD}\n{routes}"), enlargement)
            .expect("embedded MTBO symbols are valid XML");
        self.with_additions(&additions).with_mtbo_riding_symbols(
            enlargement,
            [
                ("black", 2),
                ("purple", 5),
                ("white", 4),
                ("brown", 8),
                ("upper_purple", 0),
            ],
            (13, 2),
        )
    }

    /// Whether this set carries the MTBO riding symbols.
    pub fn is_mtbo(&self) -> bool {
        self.name == "ISMTBOM 2022"
    }

    /// IOF symbol set for school orienteering maps 2019 at 1:1000.
    ///
    /// All ISSprOM 2019 symbols enlarged to 125 %, the border of paved areas (501, 501.10) as
    /// wide as an unpaved footpath (505.1), plus the six school symbols 321 and 541–545.
    pub fn school_2019() -> Self {
        let issprom = Self::issprom_2019();
        let mut symbols = enlarge_symbols(&issprom.symbols_xml, SCHOOL_SYMBOL_ENLARGEMENT)
            .expect("embedded ISSprOM 2019 symbols are valid XML");

        // IOF school set, 501: the edge line has the width of an unpaved footpath (505.1).
        let path_width: u32 = first_attribute_after(&symbols, r#" code="505.1""#, "line_width")
            .and_then(|w| w.parse().ok())
            .expect("ISSprOM 2019 defines 505.1");
        symbols = replace_first_attribute_after(
            &symbols,
            r#"<symbol type="2" id="108""#,
            "line_width",
            &path_width.to_string(),
        );
        // The edge inside the combined paved-area symbols is drawn half below the fill, so its
        // line is twice as wide as the visible part.
        for combined in [
            r#"<symbol type="16" id="104""#,
            r#"<symbol type="16" id="113""#,
        ] {
            symbols = replace_first_attribute_after(
                &symbols,
                combined,
                "line_width",
                &(2 * path_width).to_string(),
            );
        }

        let map = ISSPROM_2019_4000
            .replacen(&issprom.symbols_xml, &symbols, 1)
            .replacen(
                r#"<georeferencing scale="4000""#,
                r#"<georeferencing scale="1000""#,
                1,
            );
        Self {
            enlargement: SCHOOL_SYMBOL_ENLARGEMENT,
            ..Self::from_omap_xml(&map).expect("generated school symbol set is valid")
        }
        .with_additions(SCHOOL_2019_ADDITIONS)
    }

    /// This set plus the freemapper sheet symbols for the peripheral information (991–994).
    /// They are added unscaled: their sizes are absolute on paper.
    pub fn with_sheet_symbols(&self) -> Self {
        self.with_additions(SHEET_ADDITIONS)
    }

    /// This set plus the walkable area (belaufbare Fläche, [`WALKABLE_AREA_CODE`]): a colour
    /// with the mix of "Lower brown 30%" appended behind all others, and the area symbol in it.
    /// Existing colour priorities and symbol ids stay unchanged.
    pub fn with_walkable_area(&self) -> Self {
        let (set, colour) = self.with_colour(WALKABLE_AREA_COLOUR);
        let symbol = WALKABLE_AREA_ADDITIONS
            .replace(r#"inner_color="32""#, &format!(r#"inner_color="{colour}""#));
        set.with_additions(&symbol)
    }

    /// This set plus the paper frame line ([`PAPER_FRAME_CODE`]) in a red of its own, appended
    /// behind all other colours. For the template map of the paper frames only: the map and the
    /// candidate layers never carry it. Existing colour priorities and symbol ids stay unchanged.
    pub fn with_paper_frame_line(&self) -> Self {
        let (set, colour) = self.with_colour(PAPER_FRAME_COLOUR);
        set.with_additions(&PAPER_FRAME_ADDITIONS.replace("{colour}", &colour.to_string()))
    }

    /// This set with `colour` (a `<color>` element with `priority="{priority}"`) appended behind
    /// all others, and the priority it got.
    fn with_colour(&self, colour: &str) -> (Self, usize) {
        let count: usize = first_attribute_after(&self.colors_xml, "<colors ", "count")
            .and_then(|c| c.parse().ok())
            .expect("colours fragment has a count");
        let colour = colour
            .replace("{priority}", &count.to_string())
            .replace("{next}", &(count + 1).to_string());
        let closing = self
            .colors_xml
            .rfind("</colors>")
            .expect("colours fragment is closed");
        let colors_xml = format!("{}{colour}\n</colors>", &self.colors_xml[..closing]).replacen(
            &format!(r#"<colors count="{count}""#),
            &format!(r#"<colors count="{}""#, count + 1),
            1,
        );
        (
            Self {
                colors_xml,
                ..self.clone()
            },
            count,
        )
    }

    /// Appends symbols given one per line with `id="@"`; they get consecutive ids after the
    /// highest existing id, so existing ids stay unchanged.
    pub fn with_additions(&self, additions_xml: &str) -> Self {
        let mut next_id = self.max_id() + 1;
        let additions = additions_xml
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let symbol = line.replacen(r#"id="@""#, &format!(r#"id="{next_id}""#), 1);
                next_id += 1;
                symbol
            })
            .collect::<Vec<_>>();
        let count: usize = first_attribute_after(&self.symbols_xml, "<symbols ", "count")
            .and_then(|c| c.parse().ok())
            .expect("symbols fragment has a count");
        let closing = self
            .symbols_xml
            .rfind("</symbols>")
            .expect("symbols fragment is closed");
        let symbols = format!(
            "{}{}\n</symbols>",
            &self.symbols_xml[..closing],
            additions.join("\n")
        )
        .replacen(
            &format!(r#"<symbols count="{count}""#),
            &format!(r#"<symbols count="{}""#, count + additions.len()),
            1,
        );
        let map = format!(
            r#"<map><georeferencing scale="{}"/>{}<barrier>{symbols}<view>{}</view></barrier></map>"#,
            self.scale_denominator, self.colors_xml, self.grid_xml
        );
        Self {
            aliases: self.aliases.clone(),
            enlargement: self.enlargement,
            ..Self::from_omap_xml(&map).expect("symbol set with additions is valid")
        }
    }

    /// The factor the symbols of this set are enlarged by against the norm: what a symbol
    /// measure ([`crate::measure::SymbolMm`]) grows by on a map drawn with it.
    pub fn enlargement(&self) -> f64 {
        self.enlargement
    }

    /// Id of the first top-level symbol with the given code, or with the code an alias names
    /// for it; `None` for a code the set has not or leaves out.
    pub fn id_for_code(&self, code: &str) -> Option<u32> {
        let code = match self.aliases.iter().find(|(from, _)| from == code) {
            Some((_, to)) => to.as_deref()?,
            None => code,
        };
        self.codes
            .iter()
            .find(|(c, _)| c.0 == code)
            .map(|(_, id)| *id)
    }

    /// A code that names the top-level symbol `id`: [`Self::id_for_code`] gives `id` back for it.
    /// The set's own codes come first, then the codes of other norms its aliases answer.
    pub fn code_for_id(&self, id: u32) -> Option<&str> {
        let own = self.codes.iter().map(|(c, _)| c.0.as_str());
        let aliased = self.aliases.iter().map(|(from, _)| from.as_str());
        own.chain(aliased)
            .find(|code| self.id_for_code(code) == Some(id))
    }

    /// The minimum length of the line symbol `id` as the set gives it (already enlarged); `None`
    /// when 0 or unknown.
    pub fn minimum_length(&self, id: u32) -> Option<PaperMm> {
        if self.symbol_type(id) != Some(2) {
            return None;
        }
        let at = self
            .symbols_xml
            .find(&format!(r#"<symbol type="2" id="{id}""#))?;
        // Only the attributes of this symbol's own `<line_symbol …>` tag.
        let rest = &self.symbols_xml[at..];
        let open = rest.find("<line_symbol")?;
        let tag = &rest[open..open + rest[open..].find('>')?];
        let value: f64 = first_attribute_after(tag, "<line_symbol", "minimum_length")?
            .parse()
            .ok()?;
        // OOM stores lengths in 1/1000 mm.
        (value > 0.0).then(|| PaperMm(value / 1000.0))
    }

    /// The minimum area of the area symbol `id` as the set gives it (already enlarged); `None`
    /// when 0 or unknown.
    pub fn minimum_area(&self, id: u32) -> Option<PaperMm2> {
        if self.symbol_type(id) != Some(4) {
            return None;
        }
        let at = self
            .symbols_xml
            .find(&format!(r#"<symbol type="4" id="{id}""#))?;
        // Only the attributes of this symbol's own `<area_symbol …>` tag.
        let rest = &self.symbols_xml[at..];
        let open = rest.find("<area_symbol")?;
        let tag = &rest[open..open + rest[open..].find('>')?];
        let value: f64 = first_attribute_after(tag, "<area_symbol", "min_area")?
            .parse()
            .ok()?;
        // OOM stores areas in 1/1000 mm².
        (value > 0.0).then(|| PaperMm2(value / 1000.0))
    }

    /// Whether an alias of this set answers the code: the set has no symbol of its own for it.
    pub fn is_aliased(&self, code: &str) -> bool {
        self.aliases.iter().any(|(from, _)| from == code)
    }

    /// Whether an alias of this set leaves the code out (a code the norm has no symbol for).
    pub fn leaves_out(&self, code: &str) -> bool {
        self.aliases
            .iter()
            .any(|(from, to)| from == code && to.is_none())
    }

    /// Whether the symbol `id` fills an area: an area symbol, or a combined one with an area
    /// among its parts (the 521 building with its outline, not the 509 railway of two lines).
    pub fn draws_area(&self, id: u32) -> bool {
        match self.symbol_type(id) {
            Some(4) => true,
            Some(16) => {
                let Some((_, rest)) = self
                    .symbols_xml
                    .split_once(&format!(r#"<symbol type="16" id="{id}""#))
                else {
                    return false;
                };
                let body = rest.split("</combined_symbol>").next().unwrap_or(rest);
                body.contains(r#"<symbol type="4""#)
                    || body.split(r#"<part symbol=""#).skip(1).any(|part| {
                        part.split('"')
                            .next()
                            .and_then(|id| id.parse().ok())
                            .is_some_and(|id| self.symbol_type(id) == Some(4))
                    })
            }
            _ => false,
        }
    }

    /// OOM type of the top-level symbol `id` (1 point, 2 line, 4 area, 8 text, 16 combined).
    pub fn symbol_type(&self, id: u32) -> Option<u32> {
        let marker = format!(r#"" id="{id}""#);
        self.symbols_xml
            .match_indices(r#"<symbol type=""#)
            .find_map(|(at, open)| {
                let rest = &self.symbols_xml[at + open.len()..];
                let digits = rest.find('"')?;
                rest[digits..]
                    .starts_with(&marker)
                    .then(|| rest[..digits].parse().ok())?
            })
    }

    pub fn symbol_count(&self) -> usize {
        self.codes.len()
    }

    pub fn max_id(&self) -> u32 {
        self.codes.iter().map(|(_, id)| *id).max().unwrap_or(0)
    }
}

/// `xml` without the first plain `<symbol …>…</symbol>` of `code` (one that holds no other
/// symbol), with the `count` of `<symbols>` lowered by one and the ids above the removed one
/// closed up. Mapper reads the id of a symbol as its place in the list, so a gap would make every
/// `<part symbol="…"/>` of a combined symbol point one symbol too far (ADR 0269). Unchanged when
/// there is none.
fn without_symbol(xml: &str, code: &str) -> String {
    let Some(at) = xml.find(&format!(r#" code="{code}" name=""#)) else {
        return xml.to_string();
    };
    let Some(start) = xml[..at].rfind("<symbol ") else {
        return xml.to_string();
    };
    let Some(len) = xml[at..].find("</symbol>") else {
        return xml.to_string();
    };
    let removed: u32 = first_attribute_after(&xml[start..], "<symbol ", "id")
        .and_then(|id| id.parse().ok())
        .expect("a symbol has a numeric id");
    let mut end = at + len + "</symbol>".len();
    if xml[end..].starts_with('\n') {
        end += 1;
    }
    let count: usize = first_attribute_after(xml, "<symbols ", "count")
        .and_then(|c| c.parse().ok())
        .expect("symbols fragment has a count");
    let rest = format!("{}{}", &xml[..start], &xml[end..]).replacen(
        &format!(r#"<symbols count="{count}""#),
        &format!(r#"<symbols count="{}""#, count - 1),
        1,
    );
    let ids = shift_numbers(&rest, r#"<symbol "#, r#" id=""#, removed);
    shift_numbers(&ids, r#"<part symbol=""#, "", removed)
}

/// `xml` with each number after `tag` (and then `attribute`, within that tag) above `removed`
/// lowered by one.
fn shift_numbers(xml: &str, tag: &str, attribute: &str, removed: u32) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(at) = rest.find(tag) {
        let tag_end = rest[at..].find('>').map_or(rest.len(), |e| at + e);
        let head = &rest[at..tag_end];
        let from = at + tag.len();
        let (done, tail) = rest.split_at(from);
        out.push_str(done);
        let pattern = if attribute.is_empty() {
            Some(0)
        } else {
            head.find(attribute)
                .map(|a| a + attribute.len() - tag.len())
        };
        let Some(offset) = pattern else {
            rest = tail;
            continue;
        };
        let (before, number_and_rest) = tail.split_at(offset);
        out.push_str(before);
        let digits = number_and_rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(number_and_rest.len());
        match number_and_rest[..digits].parse::<u32>() {
            Ok(n) if n > removed => out.push_str(&(n - 1).to_string()),
            _ => out.push_str(&number_and_rest[..digits]),
        }
        rest = &number_and_rest[digits..];
    }
    out.push_str(rest);
    out
}

/// Value of attribute `name` in the first tag at or after the first occurrence of `anchor`.
fn first_attribute_after<'a>(xml: &'a str, anchor: &str, name: &str) -> Option<&'a str> {
    let (start, end) = attribute_range_after(xml, anchor, name)?;
    Some(&xml[start..end])
}

fn replace_first_attribute_after(xml: &str, anchor: &str, name: &str, value: &str) -> String {
    match attribute_range_after(xml, anchor, name) {
        Some((start, end)) => format!("{}{value}{}", &xml[..start], &xml[end..]),
        None => xml.to_string(),
    }
}

fn attribute_range_after(xml: &str, anchor: &str, name: &str) -> Option<(usize, usize)> {
    let from = xml.find(anchor)?;
    let needle = format!(" {name}=\"");
    let start = from + xml[from..].find(&needle)? + needle.len();
    let end = start + xml[start..].find('"')?;
    Some((start, end))
}

/// Current byte offset of `reader` in its input.
pub(crate) fn position(reader: &quick_xml::Reader<&[u8]>) -> usize {
    usize::try_from(reader.buffer_position()).expect("XML input fits in memory")
}

/// Unescaped value of attribute `name`, if present.
pub(crate) fn attribute(
    e: &quick_xml::events::BytesStart<'_>,
    name: &str,
) -> Result<Option<String>, OmapError> {
    let attr = e
        .try_get_attribute(name)
        .map_err(|err| OmapError::Xml(err.to_string()))?;
    attr.map(|a| {
        a.normalized_value(quick_xml::XmlVersion::Explicit1_0)
            .map(|v| v.into_owned())
    })
    .transpose()
    .map_err(|err| OmapError::Xml(err.to_string()))
}

#[cfg(test)]
mod tests {
    /// The margin texts stay readable over the orthophoto: a white line around them, in a
    /// colour below the black of the letters (issue #696).
    #[test]
    fn the_sheet_texts_have_a_white_halo() {
        for set in [
            SymbolSet::school_2019(),
            SymbolSet::issprom_2019(),
            SymbolSet::isom_2017_2(1.0),
            SymbolSet::ismtbom_2022(15000, 1.0),
        ] {
            let set = set.with_sheet_symbols();
            for code in ["991", "992", "993"] {
                let symbol = set
                    .symbols_xml
                    .lines()
                    .find(|line| line.contains(&format!(r#"code="{code}""#)))
                    .expect("the sheet text is in the set");
                assert!(
                    symbol.contains(r#"<text color="2""#)
                        && symbol
                            .contains(r#"<framing color="4" mode="1" line_half_width="250"/>"#),
                    "{code}: {symbol}"
                );
            }
            assert!(set.colors_xml.contains(
                r#"<color priority="4" name="White for railway" c="0" m="0" y="0" k="0""#
            ));
        }
    }

    #[test]
    fn the_purple_symbols_717_to_719_have_their_colours() {
        let forest = SymbolSet::ismtbom_2022(15_000, 1.0);
        let colours_of = |set: &SymbolSet, code: &str| {
            let at = set
                .symbols_xml
                .find(&format!(r#" code="{code}" name=""#))
                .unwrap();
            let end = set.symbols_xml[at..].find("</symbol>\n").unwrap();
            let mut colours: Vec<&str> = set.symbols_xml[at..at + end]
                .split(r#" color=""#)
                .skip(1)
                .map(|c| c.split('"').next().unwrap())
                .collect();
            colours.dedup();
            colours.join(",")
        };
        // 717 is lower purple (under black: 7 in ISOM, 5 in ISSprOM); 718 and 719 are upper
        // purple (over black: 0 in both).
        assert_eq!(colours_of(&forest, "717"), "7");
        assert_eq!(colours_of(&forest, "718"), "0");
        assert_eq!(colours_of(&forest, "719"), "0");
        let sprint = SymbolSet::issprom_2019().with_mtbo_routes(4000, 1.0);
        assert_eq!(colours_of(&sprint, "717"), "5");
        assert_eq!(colours_of(&sprint, "718"), "0");
        assert_eq!(colours_of(&sprint, "719"), "0");
    }

    #[test]
    fn every_code_of_the_mtbo_forest_set_names_one_symbol() {
        let set = SymbolSet::ismtbom_2022(10_000, 1.5);
        let xml = &set.symbols_xml;
        let wide = xml.matches(r#" code="502.1" name=""#).count();
        assert_eq!(wide, 1, "502.1 is the unpaved road of ISMTBOM only");
        assert!(xml.contains(r#" code="502.1" name="Wide unpaved road, fast riding""#));
        let declared: usize = first_attribute_after(xml, "<symbols ", "count")
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(declared, xml.matches("<symbol type=").count() - nested(xml));
    }

    /// Symbols inside a combined symbol: the `private` parts and the dash and pattern symbols.
    fn nested(xml: &str) -> usize {
        xml.matches("<symbol type=").count() - top_level(xml)
    }

    fn top_level(xml: &str) -> usize {
        xml.lines()
            .filter(|l| l.starts_with("<symbol type="))
            .count()
    }

    #[test]
    fn without_symbol_drops_it_counts_one_less_and_closes_up_the_ids() {
        let xml = "<symbols count=\"3\" id=\"set 7\">\n<symbol type=\"2\" id=\"0\" code=\"a\" name=\"A\"><x/></symbol>\n<symbol type=\"2\" id=\"1\" code=\"b\" name=\"B\"><x/></symbol>\n<symbol type=\"16\" id=\"2\" code=\"c\" name=\"C\"><combined_symbol parts=\"2\"><part symbol=\"0\"/><part symbol=\"2\"/></combined_symbol></symbol>\n</symbols>";
        let out = without_symbol(xml, "b");
        assert_eq!(
            out,
            "<symbols count=\"2\" id=\"set 7\">\n<symbol type=\"2\" id=\"0\" code=\"a\" name=\"A\"><x/></symbol>\n<symbol type=\"16\" id=\"1\" code=\"c\" name=\"C\"><combined_symbol parts=\"2\"><part symbol=\"0\"/><part symbol=\"1\"/></combined_symbol></symbol>\n</symbols>"
        );
        assert_eq!(without_symbol(xml, "zz"), xml);
        // A part that points at the removed symbol is left alone, not moved on to its neighbour.
        let dangling = "<symbols count=\"3\">\n<symbol type=\"2\" id=\"0\" code=\"a\" name=\"A\"><x/></symbol>\n<symbol type=\"2\" id=\"1\" code=\"b\" name=\"B\"><x/></symbol>\n<symbol type=\"16\" id=\"2\" code=\"c\" name=\"C\"><part symbol=\"1\"/></symbol>\n</symbols>";
        assert!(without_symbol(dangling, "b").contains(r#"<part symbol="1"/>"#));
    }

    #[test]
    fn the_ids_of_the_mtbo_forest_set_run_without_a_gap_and_its_combined_symbols_keep_their_parts()
    {
        let plain = SymbolSet::isom_2017_2(1.5);
        let set = SymbolSet::ismtbom_2022(10_000, 1.5);
        let ids: Vec<u32> = set.codes.iter().map(|(_, id)| *id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..ids.len() as u32).collect::<Vec<_>>());
        // The parts of a combined symbol, by the code they point at, are those of ISOM.
        let parts = |s: &SymbolSet| -> Vec<(String, Vec<String>)> {
            let code_of = |id: &str| {
                let id: u32 = id.parse().unwrap();
                s.codes.iter().find(|(_, i)| *i == id).unwrap().0.0.clone()
            };
            let mut found = Vec::new();
            for symbol in s.symbols_xml.split("<symbol type=\"16\"").skip(1) {
                let own = symbol.split('>').next().unwrap();
                let name = own
                    .split("code=\"")
                    .nth(1)
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap();
                let body = &symbol[..symbol.find("</combined_symbol>").unwrap()];
                let refs: Vec<String> = body
                    .split("<part symbol=\"")
                    .skip(1)
                    .map(|p| code_of(p.split('"').next().unwrap()))
                    .collect();
                found.push((name.to_string(), refs));
            }
            found
        };
        let isom: std::collections::HashMap<_, _> = parts(&plain).into_iter().collect();
        for (code, refs) in parts(&set) {
            if let Some(expected) = isom.get(&code) {
                assert_eq!(&refs, expected, "the parts of {code}");
            }
        }
    }

    use super::*;

    fn first_attr<'a>(xml: &'a str, anchor: &str, name: &str) -> &'a str {
        first_attribute_after(xml, anchor, name).unwrap_or_else(|| panic!("{anchor} {name}"))
    }

    #[test]
    fn the_minimum_length_of_an_earth_bank_is_read() {
        // ISOM 2017-2, 104: "Minimum length: 0.6 mm"; at 1:10 000 the set is enlarged to 150 %.
        let set = SymbolSet::isom_2017_2(1.5);
        let bank = set.id_for_code("104").unwrap();
        assert_eq!(set.minimum_length(bank), Some(PaperMm(0.9)));
        assert_eq!(
            SymbolSet::isom_2017_2(1.0).minimum_length(bank),
            Some(PaperMm(0.6))
        );
        // 532 gives 0, an area none, an unknown id none.
        assert_eq!(set.minimum_length(set.id_for_code("532").unwrap()), None);
        assert_eq!(set.minimum_length(set.id_for_code("401").unwrap()), None);
        assert_eq!(set.minimum_length(99_999), None);
    }

    #[test]
    fn the_minimum_area_of_a_paved_area_is_read() {
        // The bundled ISSprOM 2019-2 set gives 501.11 0.5 mm², at 1:4000 at 100 %.
        let set = SymbolSet::issprom_2019();
        let heavy = set.id_for_code("501.11").unwrap();
        assert_eq!(set.minimum_area(heavy), Some(PaperMm2(0.5)));
        // A line none, an area of 0 none, an unknown id none.
        assert_eq!(set.minimum_area(set.id_for_code("501.1").unwrap()), None);
        assert_eq!(set.minimum_area(set.id_for_code("501.12").unwrap()), None);
        assert_eq!(set.minimum_area(99_999), None);
    }

    #[test]
    fn a_line_symbol_without_a_minimum_length_does_not_read_the_next() {
        let xml = r#"<map><georeferencing scale="4000"/><colors count="0"></colors><symbols id="T"><symbol type="2" id="1" code="1"><line_symbol color="0" line_width="100"/></symbol><symbol type="2" id="2" code="2"><line_symbol color="0" line_width="100" minimum_length="500"/></symbol></symbols></map>"#;
        let set = SymbolSet::from_omap_xml(xml).unwrap();
        assert_eq!(set.minimum_length(1), None);
        assert_eq!(set.minimum_length(2), Some(PaperMm(0.5)));
    }

    #[test]
    fn the_code_of_a_symbol_names_it_back() {
        let set = SymbolSet::isom_2017_2(1.0);
        let bank = set.id_for_code("104").unwrap();
        assert_eq!(set.code_for_id(bank), Some("104"));
        // 501.1 is left out of the ISOM set: its own 501.1 symbol has no code that names it.
        let footpath = set.id_for_code("505").unwrap();
        assert_eq!(set.code_for_id(footpath), Some("505"));
        assert_eq!(set.code_for_id(99_999), None);
    }

    #[test]
    fn the_isom_set_has_the_path_classes_and_answers_issprom_codes() {
        let set = SymbolSet::isom_2017_2(1.0);
        assert_eq!(set.name, "ISOM 2017-2");
        assert_eq!(set.scale_denominator, 15000);
        for code in [
            "101", "102", "502", "503", "504", "505", "506", "507", "508", "520", "521", "532",
        ] {
            assert!(set.id_for_code(code).is_some(), "{code}");
        }
        assert_eq!(set.id_for_code("505.1"), set.id_for_code("505"));
        assert_eq!(set.id_for_code("505.2"), set.id_for_code("504"));
        assert_eq!(set.id_for_code("532.7"), set.id_for_code("532"));
        // 501.1 is a step line in ISSprOM and the paved-area fill in ISOM: the alias wins.
        assert_eq!(set.id_for_code("501.1"), None);
        assert!(set.leaves_out("501.1"));
        assert_eq!(set.id_for_code("990"), None);
        assert!(!set.leaves_out("505"));
        // Impassable vegetation is ISOM 2017-2's 410, not the first edition's 411.
        assert!(!set.is_aliased("410"));
        let fight = set.id_for_code("410").unwrap();
        assert!(set.symbols_xml.contains(&format!(
            r#"id="{fight}" code="410" name="Vegetation: fight""#
        )));
        // The sheet symbols keep the aliases.
        let sheet = set.with_sheet_symbols();
        assert!(sheet.id_for_code("991").is_some());
        assert_eq!(sheet.id_for_code("505.1"), set.id_for_code("505"));
    }

    #[test]
    fn the_isom_set_at_1_to_10000_and_7500_is_enlarged() {
        let base = SymbolSet::isom_2017_2(1.0);
        let width = |set: &SymbolSet| -> f64 {
            first_attr(&set.symbols_xml, r#" code="505""#, "line_width")
                .parse()
                .unwrap()
        };
        for (enlargement, scale) in [(1.5, 10000), (2.0, 7500)] {
            let set = SymbolSet::isom_2017_2(enlargement);
            assert_eq!(set.scale_denominator, scale);
            assert_eq!(width(&set), (width(&base) * enlargement).round());
        }
    }

    #[test]
    fn the_mtbo_forest_set_has_the_paved_area_border_of_0_18_mm() {
        let width = |set: &SymbolSet| -> f64 {
            first_attr(
                &set.symbols_xml,
                r#"name="Paved area, bounding line (below"#,
                "line_width",
            )
            .parse()
            .unwrap()
        };
        assert_eq!(width(&SymbolSet::ismtbom_2022(15000, 1.0)), 180.0);
        assert_eq!(width(&SymbolSet::ismtbom_2022(10000, 1.5)), 270.0);
        // The bounding line alone (ISMTBOM 501.1) has it too.
        let alone = SymbolSet::ismtbom_2022(15000, 1.0);
        assert_eq!(
            first_attr(
                &alone.symbols_xml,
                r#"name="Paved area, bounding line""#,
                "line_width"
            ),
            "180"
        );
        let enlarged = SymbolSet::ismtbom_2022(10000, 1.5);
        assert_eq!(
            first_attr(
                &enlarged.symbols_xml,
                r#"name="Paved area, bounding line""#,
                "line_width"
            ),
            "270"
        );
        // The plain ISOM set keeps its 0.14 mm.
        assert_eq!(width(&SymbolSet::isom_2017_2(1.0)), 140.0);
    }

    #[test]
    fn the_mtbo_sprint_set_has_the_edge_of_paved_areas_at_0_18_mm() {
        let set = SymbolSet::issprom_2019().with_mtbo_routes(4000, 1.5);
        let mut from = 0;
        let mut seen = 0;
        while let Some(at) = set.symbols_xml[from..].find(r#" code="501.1" name=" Step or edge"#) {
            let anchor = from + at;
            assert_eq!(
                first_attr(&set.symbols_xml[anchor..], "", "line_width"),
                "270"
            );
            from = anchor + 1;
            seen += 1;
        }
        assert_eq!(seen, 3);
    }

    #[test]
    fn the_mtbo_sets_have_the_unpaved_area_501_4_with_a_dashed_border() {
        for set in [
            SymbolSet::ismtbom_2022(15000, 1.0),
            SymbolSet::issprom_2019().with_mtbo_routes(4000, 1.0),
        ] {
            assert!(set.id_for_code("501.4").is_some());
            let xml = &set.symbols_xml;
            let from = xml.find(r#" code="501.4""#).unwrap();
            let symbol = &xml[from..from
                + xml[from..]
                    .find("</symbol></part></combined_symbol>")
                    .unwrap()];
            assert!(
                symbol.contains(r#"dash_length="2000" break_length="250""#),
                "{symbol}"
            );
            assert!(symbol.contains(r#"line_width="180""#));
        }
    }

    #[test]
    fn the_mtbo_sprint_set_fills_the_paved_area_with_brown_50() {
        let colour = |set: &SymbolSet| {
            first_attr(
                &set.symbols_xml,
                r#" code="501.5" name="Paved area, light traffic""#,
                "inner_color",
            )
            .to_string()
        };
        let plain = SymbolSet::issprom_2019();
        let mtbo = SymbolSet::issprom_2019().with_mtbo_routes(4000, 1.0);
        assert_eq!(colour(&plain), "14");
        assert_eq!(colour(&mtbo), "13");
    }

    #[test]
    fn sprint_symbols_at_2000_are_twice_the_size() {
        let base = SymbolSet::issprom_2019();
        let width = |set: &SymbolSet| -> f64 {
            first_attr(&set.symbols_xml, r#" code="505.1""#, "line_width")
                .parse()
                .unwrap()
        };
        let set = SymbolSet::issprom_2019_enlarged(2.0);
        assert_eq!(width(&set), width(&base) * 2.0);
        assert_eq!(set.enlargement(), 2.0);
        assert_eq!(set.name, "ISSprOM 2019");
        assert_eq!(set.scale_denominator, 2000);
        // The sheet symbols and the walkable area keep scale and enlargement.
        let sheet = set.with_sheet_symbols().with_walkable_area();
        assert_eq!(sheet.scale_denominator, 2000);
        assert_eq!(sheet.enlargement(), 2.0);
        assert_eq!(width(&sheet), width(&base) * 2.0);
        // At 100 % it is the set as shipped.
        let plain = SymbolSet::issprom_2019_enlarged(1.0);
        assert_eq!(plain.scale_denominator, 4000);
        assert_eq!(width(&plain), width(&base));
    }

    #[test]
    fn areas_are_told_from_lines() {
        let set = SymbolSet::issprom_2019();
        let draws = |code: &str| set.draws_area(set.id_for_code(code).unwrap());
        for code in ["401", "521", "522", "301", "714"] {
            assert!(draws(code), "{code}");
        }
        for code in ["509.1", "518", "418"] {
            assert!(!draws(code), "{code}");
        }
    }

    /// An alias keeps the kind of geometry: a line code answers with a line symbol, an area code
    /// with an area or a combined symbol.
    #[test]
    fn isom_aliases_keep_the_symbol_type() {
        let issprom = SymbolSet::issprom_2019();
        let isom = SymbolSet::isom_2017_2(1.0);
        let table: AliasTable = toml::from_str(ISOM_ALIASES).unwrap();
        for (from, to) in &table.alias {
            let before = issprom
                .symbol_type(
                    issprom
                        .id_for_code(from)
                        .unwrap_or_else(|| panic!("{from}")),
                )
                .unwrap();
            let after = isom
                .symbol_type(isom.id_for_code(to).unwrap_or_else(|| panic!("{to}")))
                .unwrap();
            assert!(
                before == after || after == 16,
                "{from} (type {before}) -> {to} (type {after})"
            );
        }
        for code in &table.drop {
            assert!(isom.leaves_out(code));
        }
    }

    #[test]
    fn school_set() {
        let issprom = SymbolSet::issprom_2019();
        let school = SymbolSet::school_2019();
        assert_eq!(school.symbol_count(), 191);
        assert_eq!(school.scale_denominator, 1000);
        assert_eq!(school.name, "ISSprOM 2019");
        for (code, id) in [
            ("321", 185),
            ("541", 186),
            ("542", 187),
            ("543", 188),
            ("544", 189),
            ("545", 190),
        ] {
            assert_eq!(school.id_for_code(code), Some(id), "code {code}");
        }
        assert!(
            school
                .symbols_xml
                .starts_with(r#"<symbols count="191" id="ISSprOM 2019">"#)
        );

        let contour = r#"<symbol type="2" id="0" code="101""#;
        let base: f64 = first_attr(&issprom.symbols_xml, contour, "line_width")
            .parse()
            .unwrap();
        let enlarged = first_attr(&school.symbols_xml, contour, "line_width");
        assert_eq!(enlarged, format!("{}", (base * 1.25).round()));

        let path = first_attr(&school.symbols_xml, r#"code="505.1""#, "line_width");
        assert_eq!(path, "438");
        let edge = first_attr(
            &school.symbols_xml,
            r#"<symbol type="2" id="108""#,
            "line_width",
        );
        assert_eq!(edge, path, "visible edge 501.1 is as wide as 505.1");
        for id in ["104", "113"] {
            // The border of the combined symbols is drawn half below the brown fill.
            let combined = format!(r#"<symbol type="16" id="{id}""#);
            assert_eq!(
                first_attr(&school.symbols_xml, &combined, "line_width"),
                "876",
                "id {id}"
            );
        }

        let mut reader = quick_xml::Reader::from_str(&school.symbols_xml);
        while !matches!(reader.read_event().unwrap(), quick_xml::events::Event::Eof) {}
    }

    /// (top-level symbol id, element, attribute, value) for every size attribute in `xml`.
    fn size_attributes(xml: &str) -> Vec<(String, String, &'static str, f64)> {
        use quick_xml::events::Event;
        const SIZES: [(&str, &str); 3] = [
            ("line_symbol", "line_width"),
            ("point_symbol", "inner_radius"),
            ("point_symbol", "outer_width"),
        ];
        let mut reader = quick_xml::Reader::from_str(xml);
        let (mut depth, mut symbol_id) = (0, String::new());
        let mut sizes = Vec::new();
        loop {
            let (e, is_start) = match reader.read_event().unwrap() {
                Event::Start(e) => (e, true),
                Event::Empty(e) => (e, false),
                Event::End(_) => {
                    depth -= 1;
                    continue;
                }
                Event::Eof => break,
                _ => continue,
            };
            let tag = e.name().as_ref().to_string();
            if tag == "symbol" && depth == 1 {
                symbol_id = attribute(&e, "id").unwrap().unwrap();
            }
            for (element, name) in SIZES {
                if tag == element
                    && let Some(value) = attribute(&e, name).unwrap()
                {
                    sizes.push((symbol_id.clone(), tag.clone(), name, value.parse().unwrap()));
                }
            }
            if is_start {
                depth += 1;
            }
        }
        sizes
    }

    #[test]
    fn school_set_enlarges_every_issprom_size() {
        let issprom = size_attributes(&SymbolSet::issprom_2019().symbols_xml);
        let school = size_attributes(&SymbolSet::school_2019().symbols_xml);
        assert!(issprom.len() > 300, "{} sizes", issprom.len());
        // The school additions come after all ISSprOM symbols.
        assert!(school.len() > issprom.len());
        // 501 edge (108) and the combined paved areas (104, 113) are redefined by the norm.
        let redefined = ["104", "108", "113"];
        for (base, enlarged) in issprom.iter().zip(&school) {
            assert_eq!(
                (&base.0, &base.1, base.2),
                (&enlarged.0, &enlarged.1, enlarged.2)
            );
            if redefined.contains(&base.0.as_str()) && base.2 == "line_width" {
                continue;
            }
            assert_eq!(enlarged.3, (base.3 * 1.25).round(), "{base:?}");
        }
    }

    #[test]
    fn sheet_additions_extend_both_sets() {
        let school = SymbolSet::school_2019().with_sheet_symbols();
        assert_eq!(school.symbol_count(), 195);
        assert_eq!(school.id_for_code("321"), Some(185));
        for (code, id) in [("991", 191), ("992", 192), ("993", 193), ("994", 194)] {
            assert_eq!(school.id_for_code(code), Some(id), "code {code}");
        }
        assert!(
            school
                .symbols_xml
                .starts_with(r#"<symbols count="195" id="ISSprOM 2019">"#)
        );
        assert_eq!(school.scale_denominator, 1000);

        let sprint = SymbolSet::issprom_2019().with_sheet_symbols();
        assert_eq!(sprint.symbol_count(), 189);
        assert_eq!(sprint.id_for_code("991"), Some(185));
        assert_eq!(sprint.scale_denominator, 4000);
        assert_eq!(
            first_attr(&sprint.symbols_xml, r#"code="994""#, "line_width"),
            "250"
        );
        let title = r#"code="991""#;
        assert_eq!(first_attr(&sprint.symbols_xml, title, "size"), "5000");
        assert_eq!(first_attr(&sprint.symbols_xml, title, "bold"), "true");
    }

    #[test]
    fn the_paper_frame_line_is_a_red_of_its_own_behind_all_colours() {
        for plain in [
            SymbolSet::issprom_2019().with_sheet_symbols(),
            SymbolSet::isom_2017_2(1.0).with_sheet_symbols(),
        ] {
            let count: usize = first_attr(&plain.colors_xml, "<colors ", "count")
                .parse()
                .unwrap();
            let set = plain.with_paper_frame_line();
            let table = colour_table(&set.colors_xml);
            assert_eq!(table.len(), count + 1);
            assert_eq!(table[count].name, "Red for paper frames");
            let red = &table[count];
            assert_eq!((red.cmyk, red.rgb), ([0.0, 1.0, 1.0, 0.0], [1.0, 0.0, 0.0]));
            // Every other colour is as before.
            let before = colour_table(&plain.colors_xml);
            for (a, b) in table.iter().zip(&before) {
                assert_eq!((&a.name, a.cmyk, a.rgb), (&b.name, b.cmyk, b.rgb));
            }
            let id = set.id_for_code(PAPER_FRAME_CODE).unwrap();
            assert_eq!(id, plain.max_id() + 1);
            assert_eq!(set.symbol_type(id), Some(2));
            let from = set.symbols_xml.find(r#" code="995""#).unwrap();
            assert_eq!(
                first_attr(&set.symbols_xml[from..], "<line_symbol ", "color"),
                count.to_string()
            );
            for code in ["101", "521", "991", "994"] {
                assert_eq!(set.id_for_code(code), plain.id_for_code(code), "{code}");
            }
        }
    }

    #[test]
    fn walkable_area_is_the_last_colour_and_its_own_symbol() {
        let plain = SymbolSet::issprom_2019().with_sheet_symbols();
        let set = plain.with_walkable_area();
        // A colour behind all 32 of the norm set, the priorities stay contiguous.
        assert!(set.colors_xml.starts_with(r#"<colors count="33">"#));
        let table = colour_table(&set.colors_xml);
        assert_eq!(table.len(), 33);
        let base = &table[32];
        assert_eq!(base.name, "Lower brown 30% for walkable area");
        assert!(
            set.colors_xml
                .contains(r#"<color priority="32" name="Lower brown 30% for walkable area""#)
        );
        // The mix of the paved area's lower brown (501.5), IOF Rev. 4.
        let lower = table.iter().find(|c| c.name == "Lower brown 30%").unwrap();
        assert_eq!(base.cmyk, lower.cmyk);
        assert_eq!(base.rgb, lower.rgb);
        assert_eq!(base.components, lower.components);
        // Its symbol comes after the sheet symbols, which keep their ids.
        assert_eq!(set.id_for_code(WALKABLE_AREA_CODE), Some(189));
        assert_eq!(set.id_for_code("991"), plain.id_for_code("991"));
        assert_eq!(set.symbol_type(189), Some(4));
        let from = set.symbols_xml.find(r#" code="990""#).unwrap();
        assert_eq!(
            first_attr(&set.symbols_xml[from..], "<area_symbol ", "inner_color"),
            "32"
        );
        assert!(
            set.symbols_xml
                .contains(r#"name="Walkable area (base fill)""#)
        );
        // Every other colour is as before.
        assert!(set.colors_xml.starts_with(
            &plain.colors_xml[..plain.colors_xml.len() - "</colors>".len()].replacen(
                "count=\"32\"",
                "count=\"33\"",
                1
            )
        ));
    }

    #[test]
    fn issprom_codes() {
        let set = SymbolSet::issprom_2019();
        for (code, id) in [
            ("101", 0),
            ("102", 2),
            ("103", 5),
            ("501", 104),
            ("501.5", 105),
            ("501.1", 108),
            ("520", 139),
            ("521", 141),
            ("522", 145),
        ] {
            assert_eq!(set.id_for_code(code), Some(id), "code {code}");
        }
        assert_eq!(set.id_for_code("9999"), None);
        assert_eq!(set.symbol_count(), 185);
        assert_eq!(set.max_id(), 184);
        assert_eq!(set.name, "ISSprOM 2019");
        assert_eq!(set.scale_denominator, 4000);
        assert!(set.colors_xml.starts_with(r#"<colors count="32">"#));
        assert!(set.colors_xml.ends_with("</colors>"));
        assert!(
            set.symbols_xml
                .starts_with(r#"<symbols count="185" id="ISSprOM 2019">"#)
        );
        assert!(set.symbols_xml.ends_with("</symbols>"));
        assert!(set.grid_xml.starts_with("<grid "));
    }

    /// One `<color>` of a colour table: name, CMYK, RGB, both methods and the spot colour
    /// components (factor, priority).
    struct Colour {
        name: String,
        cmyk: [f64; 4],
        rgb: [f64; 3],
        cmyk_method: String,
        rgb_method: String,
        components: Vec<(f64, usize)>,
    }

    fn colour_table(colors_xml: &str) -> Vec<Colour> {
        let num = |xml: &str, anchor: &str, name: &str| -> f64 {
            first_attr(xml, anchor, name).parse().unwrap()
        };
        // Each piece keeps a blank before its first attribute, which `first_attr` needs.
        colors_xml
            .split("<color ")
            .skip(1)
            .map(|c| format!(" {c}"))
            .map(|c| Colour {
                name: first_attr(&c, "", "name").to_string(),
                cmyk: ["c", "m", "y", "k"].map(|n| num(&c, "", n)),
                rgb: ["r", "g", "b"].map(|n| num(&c, "<rgb ", n)),
                cmyk_method: first_attr(&c, "<cmyk ", "method").to_string(),
                rgb_method: first_attr(&c, "<rgb ", "method").to_string(),
                components: c
                    .split("<component")
                    .skip(1)
                    .map(|k| (num(k, "", "factor"), num(k, "", "spotcolor") as usize))
                    .collect(),
            })
            .collect()
    }

    fn close(a: &[f64], b: &[f64]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.0006)
    }

    #[test]
    fn colours_follow_iof_rev4() {
        let table = colour_table(&SymbolSet::issprom_2019().colors_xml);
        let cmyk = |name: &str| {
            let c = table.iter().find(|c| c.name == name).unwrap();
            c.cmyk.map(|v| (v * 1000.0).round() / 10.0)
        };
        // IOF "Printing and Colour Definitions", Revision 4 (September 2024), chapter 6.
        for (name, expected) in [
            ("Purple for course overprint", [35.0, 85.0, 0.0, 0.0]),
            ("Purple 50%", [18.0, 43.0, 0.0, 0.0]),
            ("Black 100%", [0.0, 0.0, 0.0, 100.0]),
            ("Green 100%", [80.0, 0.0, 100.0, 0.0]),
            ("Green 60%", [48.0, 0.0, 60.0, 0.0]),
            ("Green 30%", [24.0, 0.0, 30.0, 0.0]),
            ("Blue 100%", [100.0, 0.0, 0.0, 0.0]),
            ("Blue 70%", [70.0, 0.0, 0.0, 0.0]),
            ("Brown 100%", [25.0, 75.0, 100.0, 0.0]),
            ("Lower brown 50%", [10.0, 35.0, 50.0, 0.0]),
            ("Lower brown 30%", [6.0, 23.0, 33.0, 0.0]),
            ("Green 50%/Yellow 100%", [38.0, 27.0, 100.0, 0.0]),
            ("Yellow 100%", [0.0, 27.0, 79.0, 0.0]),
            ("Yellow 50%", [0.0, 14.0, 40.0, 0.0]),
        ] {
            assert_eq!(cmyk(name), expected, "{name}");
        }
    }

    #[test]
    fn buildings_are_black_50() {
        // ISSprOM 2019-2 (02.01.2022): 521 Building, change of colour 60 % to 50 %.
        for set in [SymbolSet::issprom_2019(), SymbolSet::school_2019()] {
            let table = colour_table(&set.colors_xml);
            let black_50 = table.iter().position(|c| c.name == "Black 50%").unwrap();
            for code in ["521.1", "521.3"] {
                let from = set.symbols_xml.find(&format!(r#" code="{code}""#)).unwrap();
                let fill = first_attr(&set.symbols_xml[from..], "<area_symbol ", "inner_color");
                assert_eq!(fill, black_50.to_string(), "{code}");
            }
        }
    }

    #[test]
    fn isom_colours_follow_iof_rev4() {
        let table = colour_table(&SymbolSet::isom_2017_2(1.0).colors_xml);
        let cmyk = |name: &str| {
            let c = table.iter().find(|c| c.name == name).unwrap();
            c.cmyk.map(|v| (v * 1000.0).round() / 10.0)
        };
        for (name, expected) in [
            ("Green 100%", [80.0, 0.0, 100.0, 0.0]),
            ("Green 60%", [48.0, 0.0, 60.0, 0.0]),
            ("Brown 100%", [25.0, 75.0, 100.0, 0.0]),
            ("Upper brown 50%", [10.0, 35.0, 50.0, 0.0]),
            ("Lower brown 50%", [10.0, 35.0, 50.0, 0.0]),
            ("Yellow 100%/Green 50%", [38.0, 27.0, 100.0, 0.0]),
            ("Yellow", [0.0, 27.0, 79.0, 0.0]),
            ("Yellow 50%", [0.0, 14.0, 40.0, 0.0]),
            ("Blue 100%", [100.0, 0.0, 0.0, 0.0]),
            ("Black 65%", [0.0, 0.0, 0.0, 65.0]),
        ] {
            assert_eq!(cmyk(name), expected, "{name}");
        }
    }

    #[test]
    fn colour_table_is_what_oom_computes() {
        for set in [SymbolSet::issprom_2019(), SymbolSet::isom_2017_2(1.0)] {
            colour_table_matches_oom(&set.colors_xml);
        }
    }

    fn colour_table_matches_oom(colors_xml: &str) {
        let table = colour_table(colors_xml);
        for c in &table {
            // OOM recomputes these on load (MapColor::cmykFromSpotColors, rgbFromSpotColors).
            let mut cmyk = [0.0; 4];
            let mut rgb = [1.0; 3];
            for &(factor, spot) in &c.components {
                let spot = &table[spot];
                for (v, spot) in cmyk.iter_mut().zip(spot.cmyk) {
                    *v += factor * spot * (1.0 - *v);
                }
                for (v, spot) in rgb.iter_mut().zip(spot.rgb) {
                    *v -= factor * (1.0 - spot) * *v;
                }
            }
            match c.cmyk_method.as_str() {
                "spotcolor" => assert!(close(&c.cmyk, &cmyk), "{} {:?}", c.name, cmyk),
                method => assert_eq!(method, "custom", "{}", c.name),
            }
            let [cy, m, y, k] = c.cmyk;
            let from_cmyk = [
                (1.0 - cy) * (1.0 - k),
                (1.0 - m) * (1.0 - k),
                (1.0 - y) * (1.0 - k),
            ];
            match c.rgb_method.as_str() {
                "spotcolor" => assert!(close(&c.rgb, &rgb), "{} {:?}", c.name, rgb),
                "cmyk" => assert!(close(&c.rgb, &from_cmyk), "{} {:?}", c.name, from_cmyk),
                other => panic!("{}: rgb method {other}", c.name),
            }
        }
    }

    #[test]
    fn the_mtbo_north_lines_are_0_12_mm_enlarged_with_the_symbols() {
        for (scale, enlargement, width) in [(15000, 1.0, "120"), (10000, 1.5, "180")] {
            let set = SymbolSet::ismtbom_2022(scale, enlargement);
            assert_eq!(
                first_attr(&set.symbols_xml, r#" code="601.1""#, "line_width"),
                width
            );
        }
    }
}
