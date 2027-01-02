// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use std::collections::BTreeSet;

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// Arg `councils`: the local authority districts of the area, separated by commas.
    pub const COUNCILS_GB: &str = "permits-hint-councils-gb";
    /// No args: protected sites of the NIEA (ASSI, SAC, SPA, Ramsar sites, nature reserves) lie
    /// on the map in Northern Ireland (ADR 0248).
    pub const PROTECTED_SITES_NI: &str = "permits-hint-protected-sites-ni";
    /// No args: the map in Northern Ireland holds forest; no open source shows the land of the
    /// Forest Service (ADR 0248).
    pub const FOREST_NI: &str = "permits-hint-forest-ni";
    /// No args: scheduled monuments or listed buildings lie on the map in Northern Ireland
    /// (ADR 0248).
    pub const MONUMENTS_NI: &str = "permits-hint-monuments-ni";
}

/// The code the sources of Northern Ireland give their country in the facts.
const NI: &str = "gb-nir";

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::GbNir),
    rank: 130,
    write: hints,
    ids: &[
        keys::COUNCILS_GB,
        keys::PROTECTED_SITES_NI,
        keys::FOREST_NI,
        keys::MONUMENTS_NI,
    ],
};

/// The hints of a map area in Northern Ireland (ADR 0248): the council contacts, and the protected
/// sites, the forest and the monuments.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let councils: BTreeSet<&str> = regional
        .iter()
        .flat_map(|facts| facts.authority_districts.iter().map(String::as_str))
        .collect();
    let mut hints = Vec::new();
    if !councils.is_empty() {
        let names = councils.into_iter().collect::<Vec<_>>().join(", ");
        hints.push(Hint::new(keys::COUNCILS_GB, &[("councils", &names)]));
    }
    for facts in regional.iter().filter(|f| f.country.as_deref() == Some(NI)) {
        if facts.nature_objects {
            hints.push(Hint::new(keys::PROTECTED_SITES_NI, &[]));
        }
        if forest {
            hints.push(Hint::new(keys::FOREST_NI, &[]));
        }
        if facts.monuments > 0 {
            hints.push(Hint::new(keys::MONUMENTS_NI, &[]));
        }
    }
    Hints::lead(hints)
}
