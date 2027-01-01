// SPDX-License-Identifier: AGPL-3.0-or-later

//! The land use classes the engine tells apart (ADR 0330). The adapters write the `nutzart` of the
//! German cadastre, also for other countries; the engine compares the class of that name.

use crate::alkis_source::spelling_key;
use crate::ogc_api::LandUse;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandClass {
    Residential,
    Industry,
    Mixed,
    Railway,
    Road,
    Way,
    Square,
    Recreation,
    Farmland,
    Cemetery,
    Forest,
    Copse,
    Heath,
    Moor,
    Swamp,
    BareGround,
    FlowingWater,
    StandingWater,
    HarbourBasin,
    Sea,
    AirTraffic,
    Shipping,
}

impl LandClass {
    pub const ALL: [Self; 22] = [
        Self::Residential,
        Self::Industry,
        Self::Mixed,
        Self::Railway,
        Self::Road,
        Self::Way,
        Self::Square,
        Self::Recreation,
        Self::Farmland,
        Self::Cemetery,
        Self::Forest,
        Self::Copse,
        Self::Heath,
        Self::Moor,
        Self::Swamp,
        Self::BareGround,
        Self::FlowingWater,
        Self::StandingWater,
        Self::HarbourBasin,
        Self::Sea,
        Self::AirTraffic,
        Self::Shipping,
    ];

    /// The `nutzart` of the cadastre.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Residential => "Wohnbaufläche",
            Self::Industry => "Industrie- und Gewerbefläche",
            Self::Mixed => "Fläche gemischter Nutzung",
            Self::Railway => "Bahnverkehr",
            Self::Road => "Straßenverkehr",
            Self::Way => "Weg",
            Self::Square => "Platz",
            Self::Recreation => "Sport-, Freizeit- und Erholungsfläche",
            Self::Farmland => "Landwirtschaft",
            Self::Cemetery => "Friedhof",
            Self::Forest => "Wald",
            Self::Copse => "Gehölz",
            Self::Heath => "Heide",
            Self::Moor => "Moor",
            Self::Swamp => "Sumpf",
            Self::BareGround => "Unland/Vegetationslose Fläche",
            Self::FlowingWater => "Fließgewässer",
            Self::StandingWater => "Stehendes Gewässer",
            Self::HarbourBasin => "Hafenbecken",
            Self::Sea => "Meer",
            Self::AirTraffic => "Flugverkehr",
            Self::Shipping => "Schiffsverkehr",
        }
    }

    /// The class of `nutzart`, whichever way it is spelled ([`spelling_key`]); `None` for a name
    /// the engine does nothing with.
    pub fn of(nutzart: &str) -> Option<Self> {
        let key = spelling_key(nutzart);
        Self::ALL
            .into_iter()
            .find(|class| spelling_key(class.name()) == key)
    }
}

/// The class of the `nutzart` of `land`.
pub fn land_class(land: &LandUse) -> Option<LandClass> {
    LandClass::of(&land.nutzart)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_class_is_found_by_its_name_and_its_spellings() {
        for class in LandClass::ALL {
            assert_eq!(LandClass::of(class.name()), Some(class));
        }
        assert_eq!(
            LandClass::of("Sport Freizeit und Erholungsflaeche"),
            Some(LandClass::Recreation)
        );
        assert_eq!(LandClass::of("STRASSENVERKEHR"), Some(LandClass::Road));
        assert_eq!(
            LandClass::of("Fläche besonderer funktionaler Prägung"),
            None
        );
        assert_eq!(LandClass::of(""), None);
    }
}
