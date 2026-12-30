// SPDX-License-Identifier: AGPL-3.0-or-later

//! Symbol sets in Gratic's form: what Gratic itself wrote after it imported a map of each of
//! freemapper's symbol sets, stored under `sets/` and scaled to the map being sent.

use std::collections::BTreeSet;

use serde_json::Value;

/// A symbol set freemapper draws with, as far as there is a template of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Set {
    /// Sprint maps on foot.
    Issprom,
    /// Forest maps on foot.
    Isom,
    /// MTBO forest maps.
    Ismtbom,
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
const UNSCALED: [&str; 5] = ["991", "992", "993", "994", "995"];

impl Set {
    pub(crate) const ALL: [Self; 3] = [Self::Issprom, Self::Isom, Self::Ismtbom];

    fn template(self) -> &'static str {
        match self {
            Self::Issprom => include_str!("sets/issprom.json"),
            Self::Isom => include_str!("sets/isom.json"),
            Self::Ismtbom => include_str!("sets/ismtbom.json"),
        }
    }

    /// The enlargement against the norm of the map the template was taken from.
    pub(crate) fn template_factor(self) -> f64 {
        match self {
            Self::Issprom => 1.0,
            Self::Isom | Self::Ismtbom => 1.5,
        }
    }

    fn parsed(self) -> Value {
        serde_json::from_str(self.template()).expect("the embedded template is valid JSON")
    }
}

/// The set of a map with this symbol set name and these codes, `None` for a set without a
/// template.
pub(crate) fn set_of(name: &str, codes: &BTreeSet<String>) -> Option<Set> {
    // The school set and the MTBO sprint set keep their base set's name.
    let school = codes.contains("541");
    let issprom_base = codes.contains("501.5");
    match name {
        "ISSprOM 2019" if !school => Some(Set::Issprom),
        "ISOM 2017-2" => Some(Set::Isom),
        "ISMTBOM 2022" if !issprom_base => Some(Set::Ismtbom),
        _ => None,
    }
}

/// The `embedded` classifier of the set for a map whose symbols are enlarged by `factor`.
pub(crate) fn classifier(set: Set, factor: f64) -> Value {
    let mut classifier = set.parsed();
    let ratio = factor / set.template_factor();
    if let Some(symbols) = classifier["symbols"].as_object_mut() {
        for (code, symbol) in symbols {
            if !UNSCALED.contains(&code.as_str()) {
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

/// The enlargement of a map's symbols, read from the width of its contour (101); `None` when the
/// map has none.
pub(crate) fn factor(set: Set, symbols_xml: &str) -> Option<f64> {
    let contour = &symbols_xml[symbols_xml.find(r#" code="101""#)?..];
    let width = contour.split(r#" line_width=""#).nth(1)?;
    // OOM stores lengths in 1/1000 mm.
    let width: f64 = width.split('"').next()?.parse().ok()?;
    let template = set.parsed()["symbols"]["101"]["line_width"].as_f64()?;
    Some(width / 1000.0 / template * set.template_factor())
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
        }
    }

    fn default_scale(set: Set) -> u32 {
        match set {
            Set::Issprom => 4000,
            Set::Isom | Set::Ismtbom => 15000,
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
            assert_eq!(set_of(&map.name, &codes(&map)), Some(set), "{set:?}");
        }
        assert_eq!(set_of("Own set", &BTreeSet::new()), None);
    }
}
