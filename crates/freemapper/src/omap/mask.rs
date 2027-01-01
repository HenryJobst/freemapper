// SPDX-License-Identifier: AGPL-3.0-or-later

//! The white mask of ISMTBOM 2022 under brown point symbols (symbols 824 and 826: "White mask
//! (0.1 mm) is used under all brown point symbols and black 60 % point symbols, to improve
//! readability", ADR 0267).
//!
//! A symbol of a set cannot know that it lies on an orange area, so the mask is part of the
//! symbol: a white element 0.1 mm wider than the brown one, in a colour that is drawn above the
//! orange and below every other colour. On white, yellow and green it is not seen.

/// The point symbols of ISOM 2017-2 and ISSprOM 2019 that are drawn in brown (no point symbol of
/// either set is black 60 %).
use freemapper_adapter_api::codes;

const BROWN_POINT_CODES: [&str; 7] = [
    codes::SMALL_KNOLL,
    codes::ELONGATED_KNOLL,
    codes::SMALL_DEPRESSION,
    codes::PIT,
    codes::BROKEN_GROUND_DOT,
    codes::BROKEN_GROUND_DOT_LARGE,
    codes::PROMINENT_LANDFORM,
];

/// Gives every brown point symbol of `symbols_xml` its white mask: `brown` is the colour index of
/// brown, `mask` that of the white colour, `margin` the width of the mask beyond the symbol in
/// 1/1000 mm.
pub(super) fn with_white_mask(symbols_xml: &str, brown: usize, mask: usize, margin: i64) -> String {
    BROWN_POINT_CODES
        .iter()
        .fold(symbols_xml.to_string(), |xml, code| {
            mask_point_symbol(&xml, code, brown, mask, margin).unwrap_or(xml)
        })
}

/// The symbol `code` with its mask, `None` when the set has no such point symbol or it holds no
/// brown.
fn mask_point_symbol(
    xml: &str,
    code: &str,
    brown: usize,
    mask: usize,
    margin: i64,
) -> Option<String> {
    let at = xml.find(&format!(r#" code="{code}" name=""#))?;
    let start = xml[..at].rfind("<symbol ")?;
    if !xml[start..].starts_with(r#"<symbol type="1""#) {
        return None;
    }
    let tag_start = start + xml[start..].find("<point_symbol ")?;
    let tag_end = tag_start + xml[tag_start..].find('>')? + 1;
    let tag = &xml[tag_start..tag_end];
    let (before, replaced) = if tag.ends_with("/>") {
        // A dot: the inner circle in brown.
        if attribute(tag, "inner_color")? != brown.to_string() || attribute(tag, "elements")? != "0"
        {
            return None;
        }
        let radius: i64 = attribute(tag, "inner_radius")?.parse().ok()?;
        let open = tag
            .trim_end_matches("/>")
            .trim_end()
            .replace(r#"elements="0""#, r#"elements="1""#);
        (
            tag_start..tag_end,
            format!(
                "{open}>{}</point_symbol>",
                area_element(mask, &circle(radius + margin))
            ),
        )
    } else {
        let close = tag_end + xml[tag_end..].find("</point_symbol>")?;
        let body = &xml[tag_end..close];
        let (masks, count) = masks_of_elements(body, brown, mask, margin);
        if count == 0 {
            return None;
        }
        let elements: usize = attribute(tag, "elements")?.parse().ok()?;
        let new_tag = tag.replace(
            &format!(r#"elements="{elements}""#),
            &format!(r#"elements="{}""#, elements + count),
        );
        (tag_start..close, format!("{new_tag}{masks}{body}"))
    };
    Some(format!(
        "{}{}{}",
        &xml[..before.start],
        replaced,
        &xml[before.end..]
    ))
}

/// The masks of the brown elements in `body` (the `<element>…</element>` of a point symbol) and
/// how many there are.
fn masks_of_elements(body: &str, brown: usize, mask: usize, margin: i64) -> (String, usize) {
    let mut out = String::new();
    let mut count = 0;
    let mut rest = body;
    while let Some(from) = rest.find("<element>") {
        let Some(len) = rest[from..].find("</element>") else {
            break;
        };
        let end = from + len + "</element>".len();
        let element = &rest[from..end];
        rest = &rest[end..];
        if element.contains(&format!(r#"<area_symbol inner_color="{brown}""#)) {
            // The fill, and a line round it that reaches `margin` beyond it.
            out.push_str(&element.replacen(
                &format!(r#"inner_color="{brown}""#),
                &format!(r#"inner_color="{mask}""#),
                1,
            ));
            if let Some(object) = element.find("<object ") {
                let object = &element[object..element.len() - "</element>".len()];
                out.push_str(&format!(
                    r#"<element><symbol type="2" code=""><line_symbol color="{mask}" line_width="{}" minimum_length="0" join_style="2" cap_style="0"/></symbol>{object}</element>"#,
                    2 * margin
                ));
                count += 1;
            }
            count += 1;
        } else if element.contains(&format!(r#"<line_symbol color="{brown}""#)) {
            let width: i64 = attribute(element, "line_width")
                .and_then(|w| w.parse().ok())
                .unwrap_or(0);
            out.push_str(
                &element
                    .replacen(
                        &format!(r#"<line_symbol color="{brown}""#),
                        &format!(r#"<line_symbol color="{mask}""#),
                        1,
                    )
                    .replacen(
                        &format!(r#"line_width="{width}""#),
                        &format!(r#"line_width="{}""#, width + 2 * margin),
                        1,
                    ),
            );
            count += 1;
        }
    }
    (out, count)
}

/// An `<element>` filling `coords` with the colour `mask`.
fn area_element(mask: usize, coords: &str) -> String {
    format!(
        r#"<element><symbol type="4" code=""><area_symbol inner_color="{mask}" min_area="0" patterns="0"/></symbol><object type="1"><coords count="13">{coords}</coords><pattern rotation="0"><coord x="0" y="0"/></pattern></object></element>"#
    )
}

/// The coordinates of a circle of `radius` (1/1000 mm) about the origin as four Béziers, in the
/// form OOM writes them (curve starts flagged 1, the closing point 3).
fn circle(radius: i64) -> String {
    // Control point distance of a quarter circle: 4/3 · (√2 − 1) · r.
    let k = (radius as f64 * 0.552_284_75).round() as i64;
    let (r, nr, nk) = (radius, -radius, -k);
    format!(
        "0 {nr} 1;{k} {nr};{r} {nk};{r} 0 1;{r} {k};{k} {r};0 {r} 1;{nk} {r};{nr} {k};{nr} 0 1;{nr} {nk};{nk} {nr};0 {nr} 3;"
    )
}

/// The value of attribute `name` in `tag`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!(" {name}=\"");
    let start = tag.find(&needle)? + needle.len();
    Some(&tag[start..start + tag[start..].find('"')?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omap::SymbolSet;

    /// The `<symbol>` of the point symbol `code`.
    fn symbol<'a>(set: &'a SymbolSet, code: &str) -> &'a str {
        let at = set
            .symbols_xml
            .find(&format!(r#" code="{code}" name=""#))
            .unwrap();
        let start = set.symbols_xml[..at].rfind("<symbol ").unwrap();
        let end = start
            + set.symbols_xml[start..]
                .find("</point_symbol></symbol>")
                .unwrap();
        &set.symbols_xml[start..end]
    }

    fn mask_index(set: &SymbolSet) -> usize {
        let at = set
            .colors_xml
            .find(r#"name="White mask for riding permission""#)
            .unwrap();
        let from = set.colors_xml[..at].rfind("priority=\"").unwrap() + "priority=\"".len();
        set.colors_xml[from..from + 3]
            .trim_end_matches('"')
            .split('"')
            .next()
            .unwrap()
            .parse()
            .unwrap()
    }

    #[test]
    fn the_mask_colour_lies_between_the_others_and_the_orange() {
        for set in [
            SymbolSet::ismtbom_2022(15_000, 1.0),
            SymbolSet::issprom_2019().with_mtbo_routes(4000, 1.0),
        ] {
            let mask = mask_index(&set);
            let orange_at = set.colors_xml.find("Orange for riding permission").unwrap();
            let orange_priority = format!(r#"priority="{}""#, mask + 1);
            assert!(
                set.colors_xml[..orange_at].ends_with(&format!("{orange_priority} name=\""))
                    || set.colors_xml[orange_at.saturating_sub(40)..orange_at]
                        .contains(&orange_priority),
                "the orange follows the mask"
            );
            assert!(
                set.colors_xml.contains(&format!(
                    r#"<component factor="0" spotcolor="{}"/>"#,
                    mask + 1
                )),
                "the mask knocks out the orange"
            );
        }
    }

    #[test]
    fn every_brown_point_symbol_has_its_mask() {
        let set = SymbolSet::issprom_2019().with_mtbo_routes(4000, 1.0);
        let mask = mask_index(&set);
        let masked = |code: &str| symbol(&set, code).contains(&format!(r#"="{mask}""#));
        for code in ["109", "110", "111", "112", "113.1", "113.6", "115"] {
            assert!(masked(code), "{code}");
        }
        // 109: the brown dot of radius 375 and a white one 100 wider.
        let knoll = symbol(&set, "109");
        assert!(
            knoll.contains(r#"inner_radius="375" inner_color="8""#),
            "{knoll}"
        );
        assert!(knoll.contains(r#"elements="1""#));
        assert!(knoll.contains("0 -475 1;"), "radius 375 + 100: {knoll}");
        // 111: the white arc is 2 × 100 wider than the brown one (250).
        assert!(
            symbol(&set, "111")
                .contains(&format!(r#"<line_symbol color="{mask}" line_width="450""#))
        );
        // 112: the fill and a line of 200 round it.
        assert!(
            symbol(&set, "112")
                .contains(&format!(r#"<line_symbol color="{mask}" line_width="200""#))
        );
        assert!(symbol(&set, "112").contains(r#"elements="3""#));
        // A symbol that is not brown stays as it was.
        assert!(!symbol(&set, "201").contains(&format!(r#"="{mask}""#)));
    }

    #[test]
    fn the_mask_grows_with_the_symbols() {
        let set = SymbolSet::issprom_2019_enlarged(1.5).with_mtbo_routes(4000, 1.5);
        let knoll = symbol(&set, "109");
        // 375 × 1.5 = 563 (rounded), the mask 150 wider.
        assert!(knoll.contains(r#"inner_radius="563""#), "{knoll}");
        assert!(knoll.contains("0 -713 1;"), "{knoll}");
        assert!(
            symbol(&set, "111").contains(r#"line_width="675""#),
            "250 × 1.5 + 2 × 150"
        );
    }

    #[test]
    fn a_set_without_the_symbol_or_with_no_brown_is_left_alone() {
        let xml = r#"<symbol type="1" id="1" code="109" name="x"><point_symbol inner_radius="100" inner_color="2" outer_width="0" outer_color="-1" elements="0"/></symbol>"#;
        assert_eq!(with_white_mask(xml, 8, 30, 100), xml);
        assert_eq!(with_white_mask("<symbols/>", 8, 30, 100), "<symbols/>");
    }

    #[test]
    fn the_masked_symbols_are_well_formed() {
        let set = SymbolSet::issprom_2019().with_mtbo_routes(4000, 1.0);
        let mut reader = quick_xml::Reader::from_str(&set.symbols_xml);
        while !matches!(
            reader.read_event().expect("well-formed XML"),
            quick_xml::events::Event::Eof
        ) {}
    }

    #[test]
    fn the_circle_is_four_curves_round_the_centre() {
        assert_eq!(
            circle(1000),
            "0 -1000 1;552 -1000;1000 -552;1000 0 1;1000 552;552 1000;0 1000 1;-552 1000;-1000 552;-1000 0 1;-1000 -552;-552 -1000;0 -1000 3;"
        );
    }

    #[test]
    fn every_brown_element_of_a_symbol_gets_its_mask_and_others_none() {
        let line = |colour: &str, width: u32| {
            format!(
                r#"<element><symbol type="2" code=""><line_symbol color="{colour}" line_width="{width}" minimum_length="0"/></symbol><object type="1"><coords count="2">0 0;100 0;</coords></object></element>"#
            )
        };
        let xml = format!(
            r#"<symbol type="1" id="1" code="111" name="x"><point_symbol inner_radius="1000" inner_color="-1" outer_width="0" outer_color="-1" elements="3">{}{}{}</point_symbol></symbol>"#,
            line("8", 250),
            line("2", 100),
            line("8", 300),
        );
        let out = with_white_mask(&xml, 8, 30, 100);
        assert!(out.contains(r#"elements="5""#), "{out}");
        assert!(
            out.contains(r#"<line_symbol color="30" line_width="450""#),
            "{out}"
        );
        assert!(
            out.contains(r#"<line_symbol color="30" line_width="500""#),
            "{out}"
        );
        assert_eq!(out.matches(r#"color="30""#).count(), 2, "{out}");
        // The originals stay.
        assert!(out.contains(r#"<line_symbol color="8" line_width="250""#));
        assert!(out.contains(r#"<line_symbol color="2" line_width="100""#));
        assert!(out.contains(r#"<line_symbol color="8" line_width="300""#));
    }
}
