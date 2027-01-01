// SPDX-License-Identifier: AGPL-3.0-or-later

//! Symbol sets in Gratic's form: what Gratic itself wrote after it imported a map of each of
//! freemapper's symbol sets, stored under `sets/` and scaled to the map being sent.

use freemapper_adapter_api::codes;
use std::collections::BTreeSet;

use serde_json::Value;

use crate::project::MapKind;

/// A symbol set freemapper draws with, as far as there is a template of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Set {
    /// Sprint maps on foot.
    Issprom,
    /// Forest maps on foot.
    Isom,
    /// MTBO forest maps.
    Ismtbom,
    /// Schoolyard maps on foot.
    School,
    /// MTBO sprint maps.
    SprintMtbo,
    /// MTBO schoolyard maps.
    SchoolMtbo,
}

/// Keys of a template whose numbers are millimetres on paper, `points` for whole coordinate lists.
const LENGTHS: [&str; 16] = [
    "line_width",
    "diameter",
    "points",
    "dash_length",
    "gap_length",
    "inner_gap",
    "spacing",
    "spacing_x",
    "spacing_y",
    "mid_symbol_spacing",
    "shift",
    "width",
    "half_width",
    "font_size",
    "size",
    "radius",
];

/// freemapper's sheet symbols and paper frame: their sizes are absolute on paper.
const UNSCALED: [&str; 5] = [
    codes::MAP_TITLE,
    codes::MAP_TEXT,
    codes::MAP_SMALL_TEXT,
    codes::SCALE_BAR,
    codes::PAPER_FRAME,
];

/// The route symbols of an MTBO sprint or schoolyard map: freemapper enlarges them to 150 %
/// whatever the factor of the base symbols (`SymbolSet::with_mtbo_routes`).
const ROUTES: [&str; 24] = [
    codes::PAVED_AREA_BORDERED,
    codes::PAVED_EDGE,
    codes::HEAVY_TRAFFIC_BORDERED,
    codes::WIDE_ROAD,
    codes::WIDE_ROAD_VARIANT,
    codes::OBSTACLE_ACROSS_WAY,
    codes::FORBIDDEN_TO_PASS,
    codes::DANGEROUS_SECTION,
    codes::WIDE_TRACK_FAST,
    codes::NARROW_PATH_FAST,
    codes::WIDE_TRACK_MEDIUM,
    codes::NARROW_PATH_MEDIUM,
    codes::WIDE_TRACK_SLOW,
    codes::NARROW_PATH_SLOW,
    codes::WIDE_TRACK_VERY_SLOW,
    codes::NARROW_PATH_VERY_SLOW,
    codes::RIDE_FAST,
    codes::RIDE_MEDIUM,
    codes::RIDE_SLOW,
    codes::RIDE_VERY_SLOW,
    codes::ONE_WAY,
    codes::MTBO_PATH_TO_CHECK,
    codes::TRACK_END,
    codes::RIDABLE_OPEN_LAND,
];

impl Set {
    /// Whether the symbol `code` keeps its size whatever the factor of the map.
    fn keeps_size(self, code: &str) -> bool {
        UNSCALED.contains(&code)
            || matches!(self, Self::SprintMtbo | Self::SchoolMtbo)
                && (ROUTES.contains(&code)
                    || code.starts_with(codes::FOREST_RIDING_FAMILY)
                    || code == codes::RIDABLE_ROUGH_OPEN_LAND)
    }

    #[cfg(test)]
    pub(crate) const ALL: [Self; 6] = [
        Self::Issprom,
        Self::Isom,
        Self::Ismtbom,
        Self::School,
        Self::SprintMtbo,
        Self::SchoolMtbo,
    ];

    fn template(self) -> &'static str {
        match self {
            Self::Issprom => include_str!("sets/issprom.json"),
            Self::Isom => include_str!("sets/isom.json"),
            Self::Ismtbom => include_str!("sets/ismtbom.json"),
            Self::School => include_str!("sets/school.json"),
            Self::SprintMtbo => include_str!("sets/sprint-mtbo.json"),
            Self::SchoolMtbo => include_str!("sets/school-mtbo.json"),
        }
    }

    /// The enlargement against the norm of the map the template was taken from.
    pub(crate) fn template_factor(self) -> f64 {
        match self {
            Self::Issprom | Self::SprintMtbo => 1.0,
            Self::School | Self::SchoolMtbo => 1.25,
            Self::Isom | Self::Ismtbom => 1.5,
        }
    }

    /// Width in mm of the contour (101) in the norm the set draws after: ISSprOM 2019-2 or
    /// ISOM 2017-2.
    fn contour_mm(self) -> f64 {
        match self {
            Self::Isom | Self::Ismtbom => 0.14,
            Self::Issprom | Self::School | Self::SprintMtbo | Self::SchoolMtbo => 0.21,
        }
    }

    fn parsed(self) -> Value {
        serde_json::from_str(self.template()).expect("the embedded template is valid JSON")
    }
}

/// The set of a map with this symbol set name and these codes, `None` for a set without a
/// template. `kind` is the map kind of the project, for a map whose unused symbols were deleted.
pub(crate) fn set_of(name: &str, codes: &BTreeSet<String>, kind: Option<MapKind>) -> Option<Set> {
    // The school set and the MTBO sprint set keep their base set's name.
    let school = codes.contains(codes::PLAYGROUND_EQUIPMENT) || kind == Some(MapKind::Schoolyard);
    let issprom_base = codes.contains(codes::PAVED_AREA) || kind == Some(MapKind::Sprint);
    match name {
        "ISSprOM 2019" if school => Some(Set::School),
        "ISSprOM 2019" => Some(Set::Issprom),
        "ISOM 2017-2" => Some(Set::Isom),
        "ISMTBOM 2022" if school => Some(Set::SchoolMtbo),
        "ISMTBOM 2022" if issprom_base => Some(Set::SprintMtbo),
        "ISMTBOM 2022" => Some(Set::Ismtbom),
        _ => None,
    }
}

/// The `embedded` classifier of the set for a map whose symbols are enlarged by `factor`.
pub(crate) fn classifier(set: Set, factor: f64) -> Value {
    let mut classifier = set.parsed();
    let ratio = factor / set.template_factor();
    if let Some(symbols) = classifier["symbols"].as_object_mut() {
        for (code, symbol) in symbols {
            if !set.keeps_size(code) {
                scale(symbol, ratio, false);
            }
        }
    }
    classifier
}

fn scale(value: &mut Value, ratio: f64, length: bool) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                scale(value, ratio, LENGTHS.contains(&key.as_str()));
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|v| scale(v, ratio, length)),
        Value::Number(number) if length => {
            let scaled = number.as_f64().unwrap_or_default() * ratio;
            *value = Value::from((scaled * 1000.0).round() / 1000.0);
        }
        _ => {}
    }
}

/// The enlargement of a map's symbols, read from the width of its contour (101). Without one, as
/// after deleting the unused symbols in OOM, from the widest line of the template the map has;
/// `None` when it has none of them.
pub(crate) fn factor(set: Set, symbols_xml: &str) -> Option<f64> {
    // Not against the template: Gratic rounds its widths to two decimals.
    if let Some(width) = line_width(symbols_xml, codes::CONTOUR) {
        return Some(width / set.contour_mm());
    }
    let template = set.parsed();
    let (width, norm) = template["symbols"]
        .as_object()?
        .iter()
        .filter(|(code, _)| !set.keeps_size(code))
        .filter_map(|(code, symbol)| {
            let norm = symbol["line_width"].as_f64().filter(|&w| w > 0.0)?;
            let width = line_width(symbols_xml, code).filter(|&w| w > 0.0)?;
            Some((width, norm))
        })
        // The rounding of the template matters least on the widest line.
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(width * set.template_factor() / norm)
}

/// Width in mm of the line of the symbol `code`.
fn line_width(symbols_xml: &str, code: &str) -> Option<f64> {
    let symbol = &symbols_xml[symbols_xml.find(&format!(r#" code="{code}""#))?..];
    let symbol = symbol.split("</symbol>").next()?;
    let width = symbol.split(r#" line_width=""#).nth(1)?;
    // OOM stores lengths in 1/1000 mm.
    let width: f64 = width.split('"').next()?.parse().ok()?;
    Some(width / 1000.0)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use serde_json::Value;

    use super::*;
    use crate::omap::symbol_set::{PAPER_FRAME_CODE, SymbolSet};
    use crate::project::{MapKind, Sport};

    /// The symbol set freemapper draws a map of `set` with, at a scale of its kind.
    fn own(set: Set, scale: u32) -> SymbolSet {
        match set {
            Set::Issprom => MapKind::Sprint.symbol_set_for(Sport::Foot, scale),
            Set::Isom => MapKind::Forest.symbol_set_for(Sport::Foot, scale),
            Set::Ismtbom => MapKind::Forest.symbol_set_for(Sport::Mtbo, scale),
            Set::School => MapKind::Schoolyard.symbol_set_for(Sport::Foot, scale),
            Set::SprintMtbo => MapKind::Sprint.symbol_set_for(Sport::Mtbo, scale),
            Set::SchoolMtbo => MapKind::Schoolyard.symbol_set_for(Sport::Mtbo, scale),
        }
    }

    fn default_scale(set: Set) -> u32 {
        match set {
            Set::Issprom | Set::SprintMtbo => 4000,
            Set::School | Set::SchoolMtbo => 1000,
            Set::Isom | Set::Ismtbom => 15000,
        }
    }

    /// A code two symbols share would keep every map of the set from being sent.
    #[test]
    fn no_two_symbols_of_an_own_set_share_a_code() {
        for set in Set::ALL {
            let codes = codes(&own(set, default_scale(set)));
            let all = read(&own(set, default_scale(set))).codes().count();
            assert_eq!(codes.len(), all, "{set:?}");
        }
    }

    /// The set as `freemapper-omap` reads it from a written map.
    fn read(set: &SymbolSet) -> freemapper_omap::SymbolSet {
        freemapper_omap::SymbolSet::from_omap_xml(&format!(
            r#"<map><georeferencing scale="{}"/>{}<barrier>{}<view>{}</view></barrier></map>"#,
            set.scale_denominator, set.colors_xml, set.symbols_xml, set.grid_xml
        ))
        .unwrap()
    }

    /// Width in mm of every line symbol of the set, by code.
    fn line_widths(set: &SymbolSet) -> BTreeMap<String, f64> {
        let omap = read(set);
        omap.codes()
            .filter(|&(_, id)| omap.symbol_type(id) == Some(2))
            .filter_map(|(code, id)| {
                let at = set
                    .symbols_xml
                    .find(&format!(r#"<symbol type="2" id="{id}""#))?;
                let tag = &set.symbols_xml[at..];
                let tag = &tag[tag.find("<line_symbol")?..];
                let value = tag[..tag.find('>')?].split(r#" line_width=""#).nth(1)?;
                let width: f64 = value.split('"').next()?.parse().ok()?;
                Some((code.to_string(), width / 1000.0))
            })
            .collect()
    }

    fn codes(set: &SymbolSet) -> BTreeSet<String> {
        read(set).codes().map(|(c, _)| c.to_string()).collect()
    }

    #[test]
    fn every_symbol_of_freemapper_is_in_its_template() {
        for set in Set::ALL {
            let classifier = classifier(set, set.template_factor());
            let missing: Vec<String> = codes(&own(set, default_scale(set)))
                .into_iter()
                .filter(|code| code != PAPER_FRAME_CODE)
                .filter(|code| classifier["symbols"].get(code).is_none())
                .collect();
            assert_eq!(missing, Vec::<String>::new(), "{set:?}");
        }
    }

    // Gratic writes widths with two decimals, so a scaled one may be off by up to 0.01 mm.
    #[test]
    fn line_widths_agree_with_the_symbol_set_at_every_scale() {
        for (set, scale) in [
            (Set::Issprom, 4000),
            (Set::Issprom, 3000),
            (Set::Isom, 15000),
            (Set::Isom, 7500),
            (Set::Ismtbom, 15000),
            (Set::Ismtbom, 10000),
            (Set::School, 1000),
            (Set::SprintMtbo, 4000),
            (Set::SprintMtbo, 3000),
            (Set::SchoolMtbo, 1000),
        ] {
            let map = own(set, scale);
            let factor = factor(set, &map.symbols_xml).unwrap();
            let classifier = classifier(set, factor);
            let wrong: Vec<(String, f64, Value)> = line_widths(&map)
                .into_iter()
                .filter(|(code, _)| code != PAPER_FRAME_CODE)
                .filter_map(|(code, width)| {
                    let sent = classifier["symbols"][&code]["line_width"].clone();
                    let close = sent.as_f64().is_some_and(|s| (s - width).abs() < 0.01);
                    (!close).then_some((code, width, sent))
                })
                .collect();
            assert_eq!(wrong, Vec::new(), "{set:?} 1:{scale}");
        }
    }

    /// A template is Gratic's picture of one symbol set. Whatever changes a set, also a colour
    /// or a point symbol, needs a new export (`sets/README.md`).
    #[test]
    fn a_changed_symbol_set_needs_a_new_export() {
        use sha2::{Digest, Sha256};

        let now: Vec<(Set, String)> = Set::ALL
            .into_iter()
            .map(|set| {
                let map = own(set, default_scale(set));
                let mut hash = Sha256::new();
                hash.update(&map.colors_xml);
                hash.update(&map.symbols_xml);
                let hex = hash
                    .finalize()
                    .iter()
                    .take(8)
                    .map(|b| format!("{b:02x}"))
                    .collect();
                (set, hex)
            })
            .collect();
        let exported: Vec<(Set, String)> = EXPORTED_FROM
            .iter()
            .map(|&(set, hash)| (set, hash.to_string()))
            .collect();
        assert_eq!(
            now, exported,
            "a symbol set changed: renew its template as crates/freemapper/src/gratic/sets/README.md says"
        );
    }

    /// The symbol sets the templates were exported from.
    const EXPORTED_FROM: [(Set, &str); 6] = [
        (Set::Issprom, "54135110b814c0ae"),
        (Set::Isom, "cdcf8950b46dfc44"),
        (Set::Ismtbom, "cebc8f82ed36448e"),
        (Set::School, "440a4a6174db98f4"),
        (Set::SprintMtbo, "41dca995852b73df"),
        (Set::SchoolMtbo, "0b3b417df05a96f7"),
    ];

    /// The margin texts keep the white halo freemapper gives them (#696).
    #[test]
    fn the_sheet_texts_have_a_halo_in_every_template() {
        for set in Set::ALL {
            for code in ["991", "992", "993"] {
                let symbol = &classifier(set, set.template_factor())["symbols"][code];
                assert_eq!(symbol["framing"]["half_width"], 0.25, "{set:?} {code}");
            }
        }
    }

    #[test]
    fn lengths_follow_the_factor_and_nothing_else() {
        let base = classifier(Set::Isom, 1.0);
        let large = classifier(Set::Isom, 1.5);
        assert_eq!(base["symbols"]["101"]["line_width"], 0.14);
        assert_eq!(large["symbols"]["101"]["line_width"], 0.21);
        // The margin texts keep their size on paper.
        for code in ["991", "992", "993", "994"] {
            assert_eq!(base["symbols"][code], large["symbols"][code], "{code}");
        }
        // Angles and counts are not lengths.
        let symbols = large["symbols"].as_object().unwrap();
        for (code, symbol) in symbols {
            assert_eq!(symbol["number"], base["symbols"][code]["number"]);
            for (hatch, small) in symbol["hatches"]
                .as_array()
                .unwrap()
                .iter()
                .zip(base["symbols"][code]["hatches"].as_array().unwrap())
            {
                assert_eq!(hatch["angle"], small["angle"], "{code}");
            }
            assert_eq!(
                symbol["dash"]["group_size"], base["symbols"][code]["dash"]["group_size"],
                "{code}"
            );
        }
    }

    #[test]
    fn the_factor_is_read_from_the_map() {
        let factor = factor(Set::Isom, &own(Set::Isom, 10000).symbols_xml).unwrap();
        assert!((factor - 1.5).abs() < 0.01, "{factor}");
        assert_eq!(
            super::factor(Set::Isom, "<symbols count=\"0\"></symbols>"),
            None
        );
    }

    #[test]
    fn the_set_of_a_map_is_told_by_its_name() {
        for set in Set::ALL {
            let map = own(set, default_scale(set));
            assert_eq!(set_of(&map.name, &codes(&map), None), Some(set), "{set:?}");
        }
        assert_eq!(set_of("Own set", &BTreeSet::new(), None), None);
    }

    /// The symbols that tell the school and MTBO sprint sets apart may be deleted as unused.
    #[test]
    fn the_kind_of_the_project_tells_the_set_when_the_symbols_do_not() {
        let none = BTreeSet::new();
        for (name, kind, set) in [
            ("ISSprOM 2019", MapKind::Schoolyard, Set::School),
            ("ISSprOM 2019", MapKind::Sprint, Set::Issprom),
            ("ISMTBOM 2022", MapKind::Sprint, Set::SprintMtbo),
            ("ISMTBOM 2022", MapKind::Schoolyard, Set::SchoolMtbo),
            ("ISMTBOM 2022", MapKind::Forest, Set::Ismtbom),
        ] {
            assert_eq!(
                set_of(name, &none, Some(kind)),
                Some(set),
                "{name} {kind:?}"
            );
        }
    }
}
