// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: a protected area lies on the map in Belgium (ADR 0285).
    pub const PROTECTED_AREAS_BE: &str = "permits-hint-protected-areas-be";
    /// No args: protected heritage lies on the map in Belgium (ADR 0285).
    pub const MONUMENTS_BE: &str = "permits-hint-monuments-be";
    /// No args: the map area has forest in Belgium, whose owners are many (ADR 0285).
    pub const FOREST_BE: &str = "permits-hint-forest-be";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Be),
    rank: 60,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_BE,
        keys::MONUMENTS_BE,
        keys::FOREST_BE,
    ],
};

/// The hints of a map area in Belgium (ADR 0285): the protected areas and the protected heritage
/// where the data show some, the forest of a forest map, and the operators OSM names for a park or
/// a school. The municipalities come from the sources of the regions, but the notes name no office of them.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_BE, &[]));
    }
    if forest {
        hints.push(Hint::new(keys::FOREST_BE, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(keys::MONUMENTS_BE, &[]));
    }
    Hints::lead(hints)
}
