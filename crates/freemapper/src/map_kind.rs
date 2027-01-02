// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a map kind, a sport and a paper frame are. A leaf beside `project`, so that the modules
//! that make a map from data do not reach up into the project that calls them.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::note::{Note, note};
use crate::omap::SymbolSet;

/// What [`MapKind::scale_class`] says of a scale inside the range of the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleClass {
    /// One of [`MapKind::allowed_scales`], which a UI lists.
    Usual,
    /// Any other scale in [`MapKind::scale_range`]: drawn after a confirmation.
    Unusual,
}

/// Kind of orienteering map. The suite contract defines its scales (ADR 0095).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapKind {
    Schoolyard,
    Sprint,
    /// Forest map after ISOM 2017-2 (spec 2026-11-13).
    Forest,
}

pub use freemapper_contract::Sport;

/// What freemapper adds to the [`Sport`] of the contract: the default scale of a sport and kind.
pub trait SportScale {
    /// The default for one sport and kind can be overridden without changing either range.
    fn default_scale(self, kind: MapKind) -> u32;
}

impl SportScale for Sport {
    fn default_scale(self, kind: MapKind) -> u32 {
        let key = format!(
            "FREEMAPPER_DEFAULT_SCALE_{}_{}",
            self.name().to_ascii_uppercase(),
            kind.name().to_ascii_uppercase(),
        );
        std::env::var(key)
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|&value| kind.scale_class(value).is_some())
            .unwrap_or_else(|| kind.default_scale())
    }
}

/// The usual scales of the kind named `kind` as the texts list them, `1:3000, 1:4000, 1:5000`; empty for
/// a name that is no kind.
pub fn usual_scales_text(kind: &str) -> String {
    MapKind::from_name(kind)
        .map(|kind| {
            kind.allowed_scales()
                .iter()
                .map(|scale| format!("1:{scale}"))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

pub(crate) fn scale_range_text(min: u32, max: u32, between: &str) -> String {
    if min == max {
        format!("1:{min}")
    } else {
        format!("1:{min}{between}1:{max}")
    }
}

impl MapKind {
    /// Every kind freemapper writes.
    pub const ALL: [MapKind; 3] = [Self::Schoolyard, Self::Sprint, Self::Forest];

    /// The equivalent kind in the shared suite contract.
    pub fn contract(self) -> freemapper_contract::MapKind {
        match self {
            Self::Schoolyard => freemapper_contract::MapKind::Schoolyard,
            Self::Sprint => freemapper_contract::MapKind::Sprint,
            Self::Forest => freemapper_contract::MapKind::Forest,
        }
    }

    /// The kind with this name, as `freemapper.toml` and the command line write it.
    pub fn from_name(name: &str) -> Option<MapKind> {
        MapKind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn default_scale(self) -> u32 {
        self.contract().base_scale()
    }

    /// The map scales a UI lists. For schoolyard this is the only valid scale.
    /// Sprint and forest also accept unusual scales after a confirmation.
    pub fn allowed_scales(self) -> &'static [u32] {
        self.contract().drawing_scales()
    }

    /// The lowest and highest denominators, both included.
    pub fn scale_range(self) -> RangeInclusive<u32> {
        self.contract().scale_range()
    }

    /// The lower-case name, as `freemapper.toml` and the command line write it.
    pub fn name(self) -> &'static str {
        self.contract().name()
    }

    /// Whether a scale between the listed scales can be entered.
    pub fn accepts_unusual_scales(self) -> bool {
        matches!(self, Self::Sprint | Self::Forest)
    }

    /// Whether this kind needs a terrain model and uses the automatic forest contour interval.
    pub fn uses_forest_terrain(self) -> bool {
        matches!(self, Self::Forest)
    }

    /// The range of the kind joined by `between`: `1:500 to 1:8000`, or `1:1000` for a kind of
    /// one scale.
    pub(crate) fn range_text(self, between: &str) -> String {
        let range = self.scale_range();
        scale_range_text(*range.start(), *range.end(), between)
    }

    /// Whether `scale` is a usual one, an unusual one in the range of the kind, or none the kind
    /// is drawn at (`None`, 0 included).
    pub fn scale_class(self, scale: u32) -> Option<ScaleClass> {
        if scale != 0 && self.allowed_scales().contains(&scale) {
            Some(ScaleClass::Usual)
        } else if scale != 0 && self.accepts_unusual_scales() && self.scale_range().contains(&scale)
        {
            Some(ScaleClass::Unusual)
        } else {
            None
        }
    }

    /// A note for an allowed scale that has a catch, shown after `init`: sprint 1:5000 is not in
    /// the norm, and a file at an unusual scale may lie outside it (forest 1:5000 has a row there,
    /// sprint 1:2000 has none); the note lists the usual scales.
    pub fn scale_note(self, scale: u32) -> Option<Note> {
        if self == Self::Sprint && scale == 5000 {
            return Some(note!("note-scale-outside-norm"));
        }
        (self.scale_class(scale) == Some(ScaleClass::Unusual)).then(|| {
            note!(
                "note-scale-unusual",
                scale = scale.to_string(),
                usual = usual_scales_text(self.name())
            )
        })
    }

    pub fn default_buffer_m(self) -> f64 {
        match self {
            Self::Schoolyard => 20.0,
            Self::Sprint => 50.0,
            Self::Forest => 100.0,
        }
    }

    /// The symbol set of the map kind at this scale with the sheet symbols; the sprint map also
    /// gets the walkable area (belaufbare Fläche, ADR 0069).
    pub fn symbol_set(self, scale: u32) -> SymbolSet {
        match self {
            Self::Schoolyard => SymbolSet::school_2019().with_sheet_symbols(),
            Self::Sprint => SymbolSet::issprom_2019_enlarged(self.symbol_enlargement(scale))
                .with_sheet_symbols()
                .with_walkable_area(),
            Self::Forest => {
                SymbolSet::isom_2017_2(self.symbol_enlargement(scale)).with_sheet_symbols()
            }
        }
    }

    /// The base symbols of this map kind with the route symbols for the chosen sport.
    pub fn symbol_set_for(self, sport: Sport, scale: u32) -> SymbolSet {
        match (sport, self) {
            (Sport::Foot, _) => self.symbol_set(scale),
            (Sport::Mtbo, Self::Forest) => {
                SymbolSet::ismtbom_2022(scale, if scale <= 10_000 { 1.5 } else { 1.0 })
                    .with_sheet_symbols()
            }
            (Sport::Mtbo, _) => self.symbol_set(scale).with_mtbo_routes(scale, 1.5),
        }
    }

    /// Enlargement of the norm's symbols at this scale: the school set draws ISSprOM 2019 at
    /// 125 %; sprint and forest maps take the factor of the suite contract
    /// ([`freemapper_contract::MapKind::symbol_enlargement`]), the base scale divided by the
    /// scale between 1.0 and 4.0: ISSprOM 2019 at 200 % for 1:2000, ISOM 2017-2 at 150 % for
    /// 1:10000 and 200 % for 1:7500.
    pub fn symbol_enlargement(self, scale: u32) -> f64 {
        match self {
            Self::Schoolyard => crate::omap::symbol_set::SCHOOL_SYMBOL_ENLARGEMENT,
            Self::Sprint | Self::Forest => self.contract().symbol_enlargement(scale),
        }
    }

    /// Slope at which the slope template turns black: school grounds are flat, so their ramp is
    /// steeper to show small banks and ramps.
    pub fn slope_black_deg(self) -> f32 {
        match self {
            Self::Schoolyard => 15.0,
            Self::Sprint | Self::Forest => 30.0,
        }
    }

    /// Gaussian smoothing of the DTM before tracing contours, in metres.
    pub fn contour_sigma_m(self) -> f64 {
        match self {
            Self::Schoolyard => 1.5,
            Self::Sprint => 2.0,
            Self::Forest => 3.0,
        }
    }

    /// Width of the mean the local relief template is measured against (`derive/relief.rs`).
    pub fn relief_sigma_m(self) -> f64 {
        match self {
            Self::Schoolyard => 3.0,
            Self::Sprint => 5.0,
            Self::Forest => 8.0,
        }
    }

    /// Smallest height of a knoll, depth of a depression or drop of a bank candidate
    /// (`derive/landforms.rs`).
    pub fn landform_min_height_m(self) -> f64 {
        match self {
            Self::Schoolyard => 0.5,
            Self::Sprint | Self::Forest => 1.0,
        }
    }

    /// Contour interval in metres (spec §4.4, sprint: ADR 0346); a forest map in flat land halves it
    /// (`derive::contours::contour_interval_for`).
    pub fn contour_interval_m(self) -> f64 {
        match self {
            Self::Schoolyard => 1.0,
            Self::Sprint => 2.5,
            Self::Forest => 5.0,
        }
    }

    /// The interval of stored contours and of a `freemapper.toml` that name none: 2 m for a sprint
    /// map, its interval until ADR 0346. The suite reads such files the same way, so it never
    /// changes; `derive` records every other interval.
    pub fn unrecorded_contour_interval_m(self) -> f64 {
        match self {
            Self::Sprint => 2.0,
            Self::Schoolyard | Self::Forest => self.contour_interval_m(),
        }
    }
}

/// A paper frame: a sheet of `format` and `orientation` centred on a point (EPSG:4326).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperFrame {
    pub format: crate::paper::PaperFormat,
    pub orientation: crate::paper::Orientation,
    pub lon: f64,
    pub lat: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_is_usual_unusual_or_none_of_the_kind() {
        assert_eq!(MapKind::Sprint.scale_class(4000), Some(ScaleClass::Usual));
        assert_eq!(MapKind::Sprint.scale_class(2000), Some(ScaleClass::Unusual));
        assert_eq!(MapKind::Sprint.scale_class(0), None);
        assert_eq!(MapKind::Sprint.scale_class(9000), None);
        assert_eq!(MapKind::Schoolyard.scale_class(2000), None);
    }
}
