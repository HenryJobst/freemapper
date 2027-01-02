// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: protected areas or inventory objects of the BAFU lie on the map in Switzerland
    /// (ADR 0221).
    pub const PROTECTED_AREAS_CH: &str = "permits-hint-protected-areas-ch";
    /// No args: the map in Switzerland holds forest (WaG art. 14, ADR 0221).
    pub const FOREST_CH: &str = "permits-hint-forest-ch";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Ch),
    rank: 10,
    write: hints,
    ids: &[keys::PROTECTED_AREAS_CH, keys::FOREST_CH],
};

/// The hints of a map area in Switzerland (ADR 0221): the protected areas and inventories of the
/// BAFU, the forest law of the cantons for a map with forest, and the operators OSM names for a
/// park or a school. The notes of Switzerland have no hint on monuments, roads or the
/// administrative units yet.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_CH, &[]));
    }
    if forest {
        hints.push(Hint::new(keys::FOREST_CH, &[]));
    }
    Hints::lead(hints)
}
