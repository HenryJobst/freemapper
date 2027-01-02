// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use std::collections::BTreeSet;

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// Arg `councils`: the local authority districts of the area, separated by commas.
    pub const COUNCILS_GB: &str = "permits-hint-councils-gb";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Gb),
    rank: 120,
    write: hints,
    ids: &[keys::COUNCILS_GB],
};

/// The council contacts of a map area in Great Britain: the local authority districts on the map.
fn hints(_forest: bool, regional: &[HintFacts]) -> Hints {
    let councils: BTreeSet<&str> = regional
        .iter()
        .flat_map(|facts| facts.authority_districts.iter().map(String::as_str))
        .collect();
    let mut hints = Vec::new();
    if !councils.is_empty() {
        let names = councils.into_iter().collect::<Vec<_>>().join(", ");
        hints.push(Hint::new(keys::COUNCILS_GB, &[("councils", &names)]));
    }
    Hints::lead(hints)
}
