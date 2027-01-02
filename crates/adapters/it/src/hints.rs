// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{HintFacts, HintRules, Hints, area_hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: a protected area lies on the map in Trentino (ADR 0334).
    pub const PROTECTED_AREAS_TN: &str = "permits-hint-protected-areas-tn";
    /// No args: protected buildings or sites lie on the map in Trentino (ADR 0334).
    pub const MONUMENTS_TN: &str = "permits-hint-monuments-tn";
    /// No args: the map area has forest in Trentino (ADR 0334).
    pub const FOREST_TN: &str = "permits-hint-forest-tn";
    /// `municipalities`: the municipalities of the map in Trentino (ADR 0334).
    pub const MUNICIPALITIES_TN: &str = "permits-hint-municipalities-tn";
    /// No args: a protected area or object lies on the map in South Tyrol (ADR 0348).
    pub const PROTECTED_AREAS_BZ: &str = "permits-hint-protected-areas-bz";
    /// No args: listed buildings or archaeological zones lie on the map in South Tyrol.
    pub const MONUMENTS_BZ: &str = "permits-hint-monuments-bz";
    /// No args: the map area has forest in South Tyrol.
    pub const FOREST_BZ: &str = "permits-hint-forest-bz";
    /// `municipalities`: the municipalities of the map in South Tyrol.
    pub const MUNICIPALITIES_BZ: &str = "permits-hint-municipalities-bz";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::It),
    rank: 40,
    write: hints,
    ids: &[
        keys::PROTECTED_AREAS_TN,
        keys::MONUMENTS_TN,
        keys::FOREST_TN,
        keys::MUNICIPALITIES_TN,
    ],
};

/// The hints of a map area in Trentino (ADR 0334), by the rules of [`estonian_hints`].
fn hints(forest: bool, regional: &[HintFacts]) -> Hints {
    let keys = [
        keys::PROTECTED_AREAS_TN,
        keys::FOREST_TN,
        keys::MONUMENTS_TN,
        keys::MUNICIPALITIES_TN,
    ];
    area_hints(keys, forest, regional)
}

/// The hints of South Tyrol: its sources name `it-bz`, so they are not those of Trentino.
pub const RULES_BZ: HintRules = HintRules {
    country: Some(Country::ItBz),
    rank: 41,
    write: hints_bz,
    ids: &[
        keys::PROTECTED_AREAS_BZ,
        keys::MONUMENTS_BZ,
        keys::FOREST_BZ,
        keys::MUNICIPALITIES_BZ,
    ],
};

/// The hints of a map area in South Tyrol (ADR 0348).
fn hints_bz(forest: bool, regional: &[HintFacts]) -> Hints {
    let keys = [
        keys::PROTECTED_AREAS_BZ,
        keys::FOREST_BZ,
        keys::MONUMENTS_BZ,
        keys::MUNICIPALITIES_BZ,
    ];
    area_hints(keys, forest, regional)
}
