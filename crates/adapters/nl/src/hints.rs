// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: a Natura 2000 area lies on the map in the Netherlands (ADR 0268).
    pub const PROTECTED_AREAS_NL: &str = "permits-hint-protected-areas-nl";
    /// No args: national monuments or protected townscapes lie on the map in the Netherlands
    /// (ADR 0268).
    pub const MONUMENTS_NL: &str = "permits-hint-monuments-nl";
    /// No args: the map area has forest in the Netherlands, whose owners are many (ADR 0268).
    pub const FOREST_NL: &str = "permits-hint-forest-nl";
    /// Args `municipalities` (the municipalities of the map area, separated by commas): the
    /// municipality decides on the public space and permits events (ADR 0268).
    pub const MUNICIPALITIES_NL: &str = "permits-hint-municipalities-nl";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Nl),
    rank: 15,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_NL,
        keys::MONUMENTS_NL,
        keys::FOREST_NL,
        keys::MUNICIPALITIES_NL,
    ],
};

/// The hints of a map area in the Netherlands (ADR 0268): the Natura 2000 areas, the monuments
/// where the data show some, the forest of a forest map, the municipalities and the operators OSM
/// names for a park or a school.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_NL, &[]));
    }
    if forest {
        hints.push(Hint::new(keys::FOREST_NL, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(keys::MONUMENTS_NL, &[]));
    }
    // The municipalities of the map, in the order of the units, each once.
    let mut names: Vec<&str> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        if !names.contains(&m.name.as_str()) {
            names.push(&m.name);
        }
    }
    if !names.is_empty() {
        hints.push(Hint::new(
            keys::MUNICIPALITIES_NL,
            &[("municipalities", &names.join(", "))],
        ));
    }
    Hints::lead(hints)
}
