// SPDX-License-Identifier: AGPL-3.0-or-later

//! The hints of the permit notes a region writes (ADR 0341): what the sources of its adapter
//! found, as far as a country's hints need it, and the function that turns it into hints.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::info::Country;

/// A hint, rendered from the Fluent id `key` with `args`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hint {
    pub key: String,
    pub args: BTreeMap<String, String>,
}

impl Hint {
    pub fn new(key: &str, args: &[(&str, &str)]) -> Self {
        Self {
            key: key.to_string(),
            args: args
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }
}

/// The ids of the hints the program itself looks at: it fills arguments a hint leaves out.
pub mod hint_key {
    pub const GMINA_ROADS_PL: &str = "permits-hint-gmina-roads-pl";
    pub const GMINA_LAND_PL: &str = "permits-hint-gmina-land-pl";
    pub const ROADS_CZ: &str = "permits-hint-roads-cz";
    /// Args `office`, `administration` and, where the source names them, `units` (joined with
    /// ", "): a forest office that is more than an edge of the map, for a map area with forest
    /// (ADR 0127).
    pub const FOREST_OFFICE: &str = "permits-hint-forest-office";
    /// Arg `office`: `known` when a [`FOREST_OFFICE`] hint is there, else `unknown`. For a map
    /// area with forest in Poland (ADR 0175), in place of the German forest owner hint.
    pub const FOREST_OWNER_PL: &str = "permits-hint-forest-owner-pl";
    /// Arg `orp` as of [`MONUMENTS_CZ`]: for a map area with forest in Czechia (ADR 0201), in
    /// place of the German forest owner hint.
    pub const FOREST_OWNER_CZ: &str = "permits-hint-forest-owner-cz";
    /// Arg `orp` (the districts of the municipalities with extended powers on the map, joined
    /// with ", "), missing when none is known: cultural monuments or monument areas lie on the
    /// map in Czechia (ADR 0201).
    pub const MONUMENTS_CZ: &str = "permits-hint-monuments-cz";
    /// Args (ADR 0193), missing when no municipality is known: `gmina` (the municipalities of the
    /// map by share, all of them, joined with ", "), `shares` (their shares in percent, one
    /// decimal, joined with ",") and `count` (how many municipalities the map has). Of these hints:
    /// a natural monument, an ecological site, a nature and landscape complex or a documentation
    /// site lies on the map in Poland. The council of the gmina establishes them (ADR 0183).
    pub const GMINA_NATURE_PL: &str = "permits-hint-gmina-nature-pl";
}

/// A municipality (Polish gmina) of the map for the hints: the name as the register writes it and
/// the share of the map area in percent, one decimal.
#[derive(Debug, Clone, PartialEq)]
pub struct Municipality {
    pub name: String,
    pub percent: f64,
}

/// A forest office the hints name.
#[derive(Debug, Clone, PartialEq)]
pub struct ForestOffice {
    pub administration: String,
    pub office: String,
    /// The units of the office on the map that are more than an edge, by share.
    pub units: Vec<String>,
}

/// What the sources of one adapter found, as far as the hints of a country need it.
#[derive(Debug, Default, Clone)]
pub struct HintFacts {
    /// The country the sources of the adapter ask the hints of, by its code.
    pub country: Option<String>,
    /// Authority districts (Czech ORP or British local authority districts) on the map that are
    /// more than an edge, by share, descending, as the register writes them; all of them when
    /// each lies only at the edge (ADR 0201).
    pub authority_districts: Vec<String>,
    /// The monuments on the map, for the lower monument authority outside the city states
    /// (ADR 0144).
    pub monuments: usize,
    /// Naturdenkmale, protected landscape parts or biotopes lie on the map (ADR 0146).
    pub nature_objects: bool,
    /// A public forest under the forest regime (French forêt domaniale or another public forest
    /// the ONF manages) lies on the map (ADR 0241).
    pub public_forest: bool,
    /// A kind of protected object that the council of a gmina establishes lies on the map: a
    /// natural monument, an ecological site, a nature and landscape complex or a documentation
    /// site (Polish Nature Conservation Act, art. 44; ADR 0183).
    pub gmina_nature_forms: bool,
    /// The municipalities (Polish gminas) on the map that are more than an edge, by share,
    /// descending, as the register writes them; all of them when each lies only at the edge.
    pub municipalities: Vec<Municipality>,
    /// The monuments of a register without positions in the rectangle around the map area
    /// (Poland, ADR 0184).
    pub register_monuments: usize,
    /// The archaeological monuments of a register without positions in the rectangle around the
    /// map area (Poland, ADR 0190).
    pub register_archaeology: usize,
    /// The monuments of history in the rectangle around the map area, in the area or not (Poland,
    /// ADR 0191).
    pub register_history: usize,
    /// The forest offices on the map, by share, descending, each with its administration and
    /// its units, for the offices that are more than an edge; an office that lies only at the
    /// edge is left out.
    pub forest_offices: Vec<ForestOffice>,
}

/// The hints a region writes. The program puts the operators of parks and schools that
/// OpenStreetMap names between `lead` and `trail` and drops repeated hints.
#[derive(Debug, Default)]
pub struct Hints {
    pub lead: Vec<Hint>,
    pub trail: Vec<Hint>,
}

impl Hints {
    /// Hints that all come before the operators.
    pub fn lead(lead: Vec<Hint>) -> Self {
        Self {
            lead,
            trail: Vec::new(),
        }
    }
}

/// How a region writes its hints. `write` gets whether the map area has forest and the facts of
/// every adapter on the map.
#[derive(Debug, Clone, Copy)]
pub struct HintRules {
    /// The country the sources name ([`crate::permits::PermitSource::country`]); `None` for the
    /// general hints of sources that name none.
    pub country: Option<Country>,
    /// Which rules write the hints where sources of several countries are on one map.
    pub rank: u8,
    pub write: fn(forest: bool, facts: &[HintFacts]) -> Hints,
    /// Every id `write` can give a hint, so that the program can check that its catalogs
    /// hold them all.
    pub ids: &'static [&'static str],
}

/// Hints by what the area holds: `keys` are those of protected areas, forest, monuments and
/// municipalities; the operators of parks and schools follow.
pub fn area_hints(keys: [&'static str; 4], forest: bool, regional: &[HintFacts]) -> Hints {
    let [nature, woods, monuments, municipalities] = keys;
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(nature, &[]));
    }
    if forest {
        hints.push(Hint::new(woods, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(monuments, &[]));
    }
    let mut names: Vec<&str> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        if !names.contains(&m.name.as_str()) {
            names.push(&m.name);
        }
    }
    if !names.is_empty() {
        hints.push(Hint::new(
            municipalities,
            &[("municipalities", &names.join(", "))],
        ));
    }
    Hints::lead(hints)
}
