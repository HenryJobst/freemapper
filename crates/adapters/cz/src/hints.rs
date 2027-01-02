// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints, Municipality};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    pub use freemapper_adapter_api::hints::hint_key::{FOREST_OWNER_CZ, MONUMENTS_CZ, ROADS_CZ};
    /// No args: protected areas or objects of the AOPK lie on the map in Czechia (ADR 0201).
    pub const PROTECTED_AREAS_CZ: &str = "permits-hint-protected-areas-cz";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Cz),
    rank: 110,
    write: hints,
    ids: &[
        keys::FOREST_OWNER_CZ,
        keys::MONUMENTS_CZ,
        keys::PROTECTED_AREAS_CZ,
        keys::ROADS_CZ,
    ],
};

/// The hints of a map area in Czechia (ADR 0201): the protected areas of the AOPK, the monuments
/// of the NPÚ, the forest and the municipalities of the map. Each law the texts quote is named in
/// the texts themselves.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    // The districts of the municipalities with extended powers, by share, each once.
    let mut orp: Vec<&str> = Vec::new();
    for name in regional.iter().flat_map(|f| &f.authority_districts) {
        if !orp.contains(&name.as_str()) {
            orp.push(name);
        }
    }
    let orp = orp.join(", ");
    let orp_args: Vec<(&str, &str)> = if orp.is_empty() {
        Vec::new()
    } else {
        vec![("orp", orp.as_str())]
    };
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_CZ, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(keys::MONUMENTS_CZ, &orp_args));
    }
    if forest {
        hints.push(Hint::new(keys::FOREST_OWNER_CZ, &orp_args));
    }
    let lead = std::mem::take(&mut hints);
    let mut seen: Vec<&Municipality> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        if !seen.iter().any(|s| s.name == m.name) {
            seen.push(m);
        }
    }
    if !seen.is_empty() {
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
        hints.push(Hint::new(
            keys::ROADS_CZ,
            &[("gmina", &names), ("shares", &shares), ("count", &count)],
        ));
    }
    Hints { lead, trail: hints }
}
