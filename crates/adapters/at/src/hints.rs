// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: protected areas of the states lie on the map in Austria (ADR 0224).
    pub const PROTECTED_AREAS_AT: &str = "permits-hint-protected-areas-at";
    /// No args: the map is in Austria, where no source gives the position of the monuments; the
    /// hint names the list of the Bundesdenkmalamt and the regional office to ask (ADR 0230).
    pub const MONUMENTS_AT: &str = "permits-hint-monuments-at";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::At),
    rank: 90,
    write: hints,
    ids: &[keys::PROTECTED_AREAS_AT, keys::MONUMENTS_AT],
};

/// The hints of a map area in Austria (ADR 0224, 0230): the protected areas of the states, the
/// monuments (always: no source gives their position, and the hint says so) and the operators OSM
/// names for a park or a school. The notes of Austria have no hint on forest owners or roads yet.
fn hints(_forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_AT, &[]));
    }
    hints.push(Hint::new(keys::MONUMENTS_AT, &[]));
    Hints::lead(hints)
}
