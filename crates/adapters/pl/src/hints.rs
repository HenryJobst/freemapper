// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints, Municipality};

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    pub use freemapper_adapter_api::hints::hint_key::{
        FOREST_OFFICE, FOREST_OWNER_PL, GMINA_LAND_PL, GMINA_NATURE_PL, GMINA_ROADS_PL,
    };
    /// No args: protected areas or objects of the GDOŚ lie on the map in Poland (ADR 0175). In
    /// place of the hints that name German authorities.
    pub const PROTECTED_AREAS_PL: &str = "permits-hint-protected-areas-pl";
    /// No args: monuments of the register lie in the rectangle around the map area in Poland;
    /// the voivodeship conservator decides on work at them (ADR 0184).
    pub const MONUMENT_REGISTER_PL: &str = "permits-hint-monument-register-pl";
    /// No args: archaeological monuments of the register lie in the rectangle around the map area
    /// in Poland; searching and digging at them needs the conservator's permit (ADR 0190).
    pub const ARCHAEOLOGY_REGISTER_PL: &str = "permits-hint-archaeology-register-pl";
    /// No args: a monument of history lies in or near the map area in Poland; it is a monument
    /// of the register or a cultural park, and the voivodeship conservator decides on work at
    /// it (ADR 0191).
    pub const HISTORY_REGISTER_PL: &str = "permits-hint-history-register-pl";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: None,
    rank: 0,
    write: hints,
    ids: &[
        keys::FOREST_OFFICE,
        keys::FOREST_OWNER_PL,
        keys::GMINA_NATURE_PL,
        keys::PROTECTED_AREAS_PL,
        keys::GMINA_ROADS_PL,
        keys::GMINA_LAND_PL,
        keys::MONUMENT_REGISTER_PL,
        keys::ARCHAEOLOGY_REGISTER_PL,
        keys::HISTORY_REGISTER_PL,
    ],
};

/// The general hints of a map area in a region without the German national sources (Poland,
/// ADR 0175): the protected areas and objects the region's sources found and the forest districts
/// of a map area with forest. Nothing here assumes a Kreis, a Gemeinde or the German law of
/// forest and land registers.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_PL, &[]));
    }
    // The municipalities of the map, from the administrative units of the register; where
    // none was read the hint of the nature objects names no gmina and the others stay out.
    let mut seen: Vec<&Municipality> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        if !seen.iter().any(|s| s.name == m.name) {
            seen.push(m);
        }
    }
    let names = seen
        .iter()
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let shares = seen
        .iter()
        .map(|m| format!("{:.1}", m.percent))
        .collect::<Vec<_>>()
        .join(",");
    let count = seen.len().to_string();
    let mut gmina: Vec<(&str, &str)> = Vec::new();
    if !seen.is_empty() {
        gmina.push(("gmina", names.as_str()));
        gmina.push(("shares", shares.as_str()));
        gmina.push(("count", count.as_str()));
    }
    if regional.iter().any(|f| f.gmina_nature_forms) {
        hints.push(Hint::new(keys::GMINA_NATURE_PL, &gmina));
    }
    if regional.iter().any(|f| f.register_monuments > 0) {
        hints.push(Hint::new(keys::MONUMENT_REGISTER_PL, &[]));
    }
    if regional.iter().any(|f| f.register_archaeology > 0) {
        hints.push(Hint::new(keys::ARCHAEOLOGY_REGISTER_PL, &[]));
    }
    if regional.iter().any(|f| f.register_history > 0) {
        hints.push(Hint::new(keys::HISTORY_REGISTER_PL, &[]));
    }
    if forest {
        let offices: Vec<_> = regional.iter().flat_map(|f| &f.forest_offices).collect();
        for office in &offices {
            let units = office.units.join(", ");
            let mut args = vec![
                ("office", office.office.as_str()),
                ("administration", office.administration.as_str()),
            ];
            if !units.is_empty() {
                args.push(("units", units.as_str()));
            }
            hints.push(Hint::new(keys::FOREST_OFFICE, &args));
        }
        let office = if offices.is_empty() {
            "unknown"
        } else {
            "known"
        };
        hints.push(Hint::new(keys::FOREST_OWNER_PL, &[("office", office)]));
    }
    let lead = std::mem::take(&mut hints);
    if !gmina.is_empty() {
        hints.push(Hint::new(keys::GMINA_ROADS_PL, &gmina));
        hints.push(Hint::new(keys::GMINA_LAND_PL, &gmina));
    }
    Hints { lead, trail: hints }
}
