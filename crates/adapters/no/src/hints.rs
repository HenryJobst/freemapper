// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: a protected area (verneområde) lies on the map in Norway (ADR 0275).
    pub const PROTECTED_AREAS_NO: &str = "permits-hint-protected-areas-no";
    /// No args: the data show no monuments in Norway, so the hint says how the law protects them
    /// (ADR 0275).
    pub const MONUMENTS_NO: &str = "permits-hint-monuments-no";
    /// No args: the map area has forest in Norway, whose owners are many (ADR 0275).
    pub const FOREST_NO: &str = "permits-hint-forest-no";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::No),
    rank: 20,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_NO,
        keys::MONUMENTS_NO,
        keys::FOREST_NO,
    ],
};

/// The hints of a map area in Norway (ADR 0275): the protected areas where the data show some, the
/// forest of a forest map, the monuments always (no open source gives their position, so the hint
/// says how the law protects them) and the operators OSM names for a park or a school.
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_NO, &[]));
    }
    if forest {
        hints.push(Hint::new(keys::FOREST_NO, &[]));
    }
    hints.push(Hint::new(keys::MONUMENTS_NO, &[]));
    Hints::lead(hints)
}
