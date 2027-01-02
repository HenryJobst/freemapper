// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: protected areas of nature conservation or inventories lie on the map in France
    /// (ADR 0241).
    pub const PROTECTED_AREAS_FR: &str = "permits-hint-protected-areas-fr";
    /// No args: the map is in France, where the position of the monuments is known only as far as
    /// the servitudes of the Géoportail de l'Urbanisme go; the hint names the abords, the sites and
    /// the authority to ask (ADR 0242).
    pub const MONUMENTS_FR: &str = "permits-hint-monuments-fr";
    /// Args `communes` (the communes of the map area, separated by commas): the mairie decides on
    /// the public space and the roads of a commune (ADR 0242).
    pub const COMMUNES_FR: &str = "permits-hint-communes-fr";
    /// Arg `public` (`yes` when a public forest of the ONF lies on the map): the map area has
    /// forest in France (ADR 0241).
    pub const FOREST_FR: &str = "permits-hint-forest-fr";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Fr),
    rank: 80,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_FR,
        keys::MONUMENTS_FR,
        keys::COMMUNES_FR,
        keys::FOREST_FR,
    ],
};

/// The hints of a map area in France (ADR 0241, 0242): the protected areas of nature conservation,
/// the forest (a public forest of the ONF named, a forest in general with the owners to ask), the
/// monuments (always: the data are incomplete, and the hint says so), the communes and the
/// operators OSM names for a park or a school.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_FR, &[]));
    }
    let public = regional.iter().any(|f| f.public_forest);
    if forest || public {
        let args: &[(&str, &str)] = if public { &[("public", "yes")] } else { &[] };
        hints.push(Hint::new(keys::FOREST_FR, args));
    }
    hints.push(Hint::new(keys::MONUMENTS_FR, &[]));
    // The communes of the map, by share, each once, without the word the unit's name starts with.
    let mut communes: Vec<&str> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        let name = m.name.strip_prefix("Commune: ").unwrap_or(&m.name);
        if !communes.contains(&name) {
            communes.push(name);
        }
    }
    if !communes.is_empty() {
        hints.push(Hint::new(
            keys::COMMUNES_FR,
            &[("communes", &communes.join(", "))],
        ));
    }
    Hints::lead(hints)
}
