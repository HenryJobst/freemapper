// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the permit notes advise for a map area of this region.

use freemapper_adapter_api::hints::{Hint, HintFacts, HintRules, Hints};
use freemapper_adapter_api::info::Country;

/// The ids of the hints, texts of the catalogs of the program.
pub mod keys {
    /// No args: protected areas or objects of the nature conservation register lie on the map
    /// in Sweden (ADR 0218).
    pub const PROTECTED_AREAS_SE: &str = "permits-hint-protected-areas-se";
    /// No args: ancient monuments or other remains of cultural history of the register of the
    /// National Heritage Board lie on the map in Sweden (ADR 0219).
    pub const MONUMENTS_SE: &str = "permits-hint-monuments-se";
}

/// The hints of the region and the country whose sources they belong to. Where sources of two
/// countries are on one map, the higher rank writes the hints.
pub const RULES: HintRules = HintRules {
    country: Some(Country::Se),
    rank: 100,
    write: hints,
    ids: &[keys::PROTECTED_AREAS_SE, keys::MONUMENTS_SE],
};

/// The hints of a map area in Sweden (ADR 0218): the protected areas of the nature conservation
/// register, the remains of the register of the National Heritage Board and the operators OSM
/// names for a park or a school. The notes of Sweden have no hint on forest owners or roads yet.
fn hints(_forest: bool, regional: &[HintFacts]) -> Hints {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(keys::PROTECTED_AREAS_SE, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(keys::MONUMENTS_SE, &[]));
    }
    Hints::lead(hints)
}
