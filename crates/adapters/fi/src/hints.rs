// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: a protected area lies on the map in Finland (ADR 0279).
    pub const PROTECTED_AREAS_FI: &str = "permits-hint-protected-areas-fi";
    /// No args: protected cultural heritage lies on the map in Finland (ADR 0279).
    pub const MONUMENTS_FI: &str = "permits-hint-monuments-fi";
    /// No args: the map area has forest in Finland, whose owners are many (ADR 0279).
    pub const FOREST_FI: &str = "permits-hint-forest-fi";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Fi),
    rank: 30,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_FI,
        keys::MONUMENTS_FI,
        keys::FOREST_FI,
    ],
};

/// The hints of a map area in Finland (ADR 0279): the protected areas and the protected heritage
/// where the data show some, the forest of a forest map, and the operators OSM names for a park or
/// a school. No source gives the municipalities, so the notes name none.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_FI, &[]));
    }
    if forest {
        hints.push(Hint::new(keys::FOREST_FI, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(keys::MONUMENTS_FI, &[]));
    }
    Hints::lead(hints)
}
