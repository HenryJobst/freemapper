// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{HintFacts, HintRules, Hints, area_hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: a protected area lies on the map in Estonia (ADR 0323).
    pub const PROTECTED_AREAS_EE: &str = "permits-hint-protected-areas-ee";
    /// No args: cultural monuments lie on the map in Estonia (ADR 0323).
    pub const MONUMENTS_EE: &str = "permits-hint-monuments-ee";
    /// No args: the map area has forest in Estonia, whose owners are the state and private
    /// (ADR 0323).
    pub const FOREST_EE: &str = "permits-hint-forest-ee";
    /// `municipalities`: the municipalities of the map in Estonia (ADR 0323).
    pub const MUNICIPALITIES_EE: &str = "permits-hint-municipalities-ee";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Ee),
    rank: 50,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_EE,
        keys::MONUMENTS_EE,
        keys::FOREST_EE,
        keys::MUNICIPALITIES_EE,
    ],
};

/// The hints of a map area in Estonia (ADR 0323): the protected areas and monuments where the
/// data show some, the forest of a forest map, the municipalities of the units and the operators
/// OSM names for a park or a school.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let keys = [
        keys::PROTECTED_AREAS_EE,
        keys::FOREST_EE,
        keys::MONUMENTS_EE,
        keys::MUNICIPALITIES_EE,
    ];
    area_hints(keys, forest, regional)
}
