// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: a Natura 2000 area lies on the map in Denmark (ADR 0273).
    pub const PROTECTED_AREAS_DK: &str = "permits-hint-protected-areas-dk";
    /// No args: protected ancient monuments lie on the map in Denmark (ADR 0273).
    pub const MONUMENTS_DK: &str = "permits-hint-monuments-dk";
    /// No args: the map area has forest in Denmark, whose owners are many (ADR 0273).
    pub const FOREST_DK: &str = "permits-hint-forest-dk";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Dk),
    rank: 70,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_DK,
        keys::MONUMENTS_DK,
        keys::FOREST_DK,
    ],
};

/// The hints of a map area in Denmark (ADR 0273): the Natura 2000 areas and the ancient monuments
/// where the data show some, the forest of a forest map, and the operators OSM names for a park or
/// a school. No source gives the municipalities, so the notes name none.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_DK, &[]));
    }
    if forest {
        hints.push(Hint::new(keys::FOREST_DK, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(keys::MONUMENTS_DK, &[]));
    }
    Hints::lead(hints)
}
