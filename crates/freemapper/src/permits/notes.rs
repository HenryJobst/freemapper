// SPDX-License-Identifier: AGPL-3.0-or-later

//! The document model of the permit notes: which administrative units and protected areas the
//! map area lies in, with their shares, which OSM objects tell who runs a part of it, and the
//! hints whom this usually concerns.
//!
//! The notes are text: no entry carries a geometry. The geometries stay in the stored raw
//! files of the sources. Shares are area(map ∩ unit) / area(map), computed in the project's
//! UTM zone.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike as _, NaiveDate};
use freemapper_sources::bfn::{BFN_CREDIT, ProtectedArea};
use freemapper_sources::vg250::{AdminUnit, BKG_CREDIT};

/// The levels and kinds the entries name, for the writers of the notes.
pub use freemapper_sources::bfn::ProtectedKind;
pub use freemapper_sources::vg250::AdminLevel;
use geo_types::{LineString, MultiPolygon, Polygon};
use serde::{Deserialize, Serialize};

use crate::area::MapArea;
use crate::crs::{Crs, LatLon};
use crate::permits::osm::{OsmFinding, OsmFindingKind, RoadClass};
use crate::permits::regional::{
    AUSTRIAN, BELGIAN, BRITISH, CZECH, DANISH, DUTCH, DistrictOffices, ESTONIAN, FINNISH, FRENCH,
    ForestFunctionKind, GERMAN, HintFacts, ITALIAN, Municipality, NORTHERN_IRISH, NORWEGIAN,
    RegionalInput, RegionalNotes, SWEDISH, SWISS, assemble_regional,
};
use crate::project::MapKind;
use freemapper_adapter_api::permits::inner_zone;

/// The version of the JSON shape of [`PermitNotes`].
pub const SCHEMA: u32 = 1;

/// Below this share of the map area a unit or protected area only touches the map at its edge.
const EDGE_SHARE: f64 = 0.005;

/// An OSM protected area is left out when its overlap with a BfN area is at least this part of
/// the larger of the two: the two footprints mostly match.
const COVERED_BY_BFN: f64 = 0.5;

/// Overlaps smaller than this are noise of the floating point arithmetic, not a touch.
const MIN_OVERLAP_M2: f64 = 0.01;

/// The Fluent ids of the hints, in the order the notes give them.
pub mod hint_key {
    pub const CITY_STATE: &str = "permits-hint-city-state";
    /// Args `kreis` and `kreisfrei` (`yes`/`no`); both missing when no Kreis is known.
    pub const NATURE_AUTHORITY: &str = "permits-hint-nature-authority";
    pub const NATIONAL_PARK: &str = "permits-hint-national-park";
    pub const NSG_PATHS: &str = "permits-hint-nsg-paths";
    pub const NATURA2000: &str = "permits-hint-natura2000";
    /// Args `gemeinde` and, where there is one, `amt` (kind and name, "Amt Märkische Schweiz").
    pub const ORDER_OFFICE: &str = "permits-hint-order-office";
    /// Arg `operator`.
    pub const PARK_OPERATOR: &str = "permits-hint-park-operator";
    /// Arg `operator`: a school or similar on the map.
    pub const SCHOOL_OPERATOR: &str = "permits-hint-school-operator";
    /// Args `district` and `offices` (`berlin`, `hamburg`): the offices of its Bezirksamt. In
    /// place of [`CITY_STATE`] and [`ORDER_OFFICE`] when a regional source read the districts.
    pub const DISTRICT_OFFICE: &str = "permits-hint-district-office";
    /// Arg `district`: a monument on the map lies in it.
    pub const MONUMENT_AUTHORITY: &str = "permits-hint-monument-authority";
    /// Args `kreis` and `kreisfrei` as for [`NATURE_AUTHORITY`], `gemeinde` where known, and
    /// `known` `no` when a source with gaps names no monument: monuments on a map outside the
    /// city states (ADR 0144).
    pub const MONUMENT_LOWER_AUTHORITY: &str = "permits-hint-monument-lower-authority";
    /// Arg `district`: a Naturdenkmal or a geschützter Landschaftsbestandteil on the map lies
    /// in it.
    pub const NATURE_OBJECT_AUTHORITY: &str = "permits-hint-nature-object-authority";
    /// Args `kreis` and `kreisfrei` as for [`NATURE_AUTHORITY`]: Naturdenkmale, protected
    /// landscape parts or biotopes on a map outside the city states, when no protected area
    /// brought [`NATURE_AUTHORITY`] already (ADR 0146).
    pub const NATURE_OBJECT_LOWER_AUTHORITY: &str = "permits-hint-nature-object-lower-authority";
    /// Arg `names`, the types of biotope on the map (at most three, then `…`): gesetzlich
    /// geschützte Biotope on the map (ADR 0146).
    pub const BIOTOPE: &str = "permits-hint-biotope";
    /// Args `owner` and `percent` (the share of the map area, one decimal, a point).
    pub const OWNER_SHARE: &str = "permits-hint-owner-share";
    /// Arg `rest` (`yes`) when a regional source named public owners: the text speaks of the
    /// rest of the map area.
    pub const OWNERS_UNKNOWN: &str = "permits-hint-owners-unknown";
    /// Args `office`, `administration` and, where the source names them, `units` (joined with
    /// ", "): a forest office that is more than an edge of the map, for a map area with forest
    /// (ADR 0127).
    pub const FOREST_OFFICE: &str = "permits-hint-forest-office";
    /// Arg `office`: `known` when a [`FOREST_OFFICE`] hint is there, else `unknown`. For a map
    /// area with forest (ADR 0127).
    pub const FOREST_OWNER: &str = "permits-hint-forest-owner";
    /// Args `owner`, `percent` (as for [`OWNER_SHARE`]) and, where known, `office`.
    pub const STATE_FOREST: &str = "permits-hint-state-forest";
    /// Args `class` (`autobahn`, `bundesstrasse`, `landesstrasse`, `kreisstrasse`) and `refs`
    /// (joined with ", "): classified roads through the map area (ADR 0133).
    pub const ROAD_CLASS: &str = "permits-hint-road-class";
    /// Args `inner` (`yes` for zone I or II, `no`, `unknown`) and, where the data give them,
    /// `name`, `zone` and `authority`: a water protection area or zone on the map (ADR 0129,
    /// ADR 0143).
    pub const WATER_PROTECTION: &str = "permits-hint-water-protection";
    /// Args `kind` (`recreation`, `protected`, `natural`, `closed`) and, where known, `names`
    /// (joined with ", "): forest with that function or protection on the map.
    pub const FOREST_FUNCTION: &str = "permits-hint-forest-function";
    /// No args: protected areas or objects of the GDOŚ lie on the map in Poland (ADR 0175). In
    /// place of the hints that name German authorities.
    pub const PROTECTED_AREAS_PL: &str = "permits-hint-protected-areas-pl";
    /// Arg `office`: `known` when a [`FOREST_OFFICE`] hint is there, else `unknown`. For a map
    /// area with forest in Poland (ADR 0175), in place of [`FOREST_OWNER`].
    pub const FOREST_OWNER_PL: &str = "permits-hint-forest-owner-pl";
    /// Args (ADR 0193), missing when no municipality is known: `gmina` (the municipalities of the
    /// map by share, all of them, joined with ", "), `shares` (their shares in percent, one
    /// decimal, joined with ",") and `count` (how many municipalities the map has). Of these hints:
    /// a natural monument, an ecological site, a nature and landscape complex or a documentation
    /// site lies on the map in Poland. The council of the gmina establishes them (ADR 0183).
    pub const GMINA_NATURE_PL: &str = "permits-hint-gmina-nature-pl";
    /// Args as of [`GMINA_NATURE_PL`]: the road manager and the traffic permit of an event on public roads in
    /// Poland (ADR 0183).
    pub const GMINA_ROADS_PL: &str = "permits-hint-gmina-roads-pl";
    /// Args as of [`GMINA_NATURE_PL`]: land of the gmina, which the wójt manages (ADR 0183).
    pub const GMINA_LAND_PL: &str = "permits-hint-gmina-land-pl";
    /// No args: monuments of the register lie in the rectangle around the map area in Poland;
    /// the voivodeship conservator decides on work at them (ADR 0184).
    pub const MONUMENT_REGISTER_PL: &str = "permits-hint-monument-register-pl";
    /// No args: archaeological monuments of the register lie in the rectangle around the map area
    /// in Poland; searching and digging at them needs the conservator's permit (ADR 0190).
    pub const ARCHAEOLOGY_REGISTER_PL: &str = "permits-hint-archaeology-register-pl";
    /// No args: a monument of history lies in or near the map area in Poland; it is a monument
    /// of the register or a cultural park, and the voivodeship conservator decides on work at
    /// it (ADR 0191).
    pub const HISTORY_REGISTER_PL: &str = "permits-hint-history-register-pl";
    /// No args: protected areas or objects of the AOPK lie on the map in Czechia (ADR 0201).
    pub const PROTECTED_AREAS_CZ: &str = "permits-hint-protected-areas-cz";
    /// Arg `orp` (the districts of the municipalities with extended powers on the map, joined
    /// with ", "), missing when none is known: cultural monuments or monument areas lie on the
    /// map in Czechia (ADR 0201).
    pub const MONUMENTS_CZ: &str = "permits-hint-monuments-cz";
    /// Arg `orp` as of [`MONUMENTS_CZ`]: for a map area with forest in Czechia (ADR 0201), in
    /// place of [`FOREST_OWNER`].
    pub const FOREST_OWNER_CZ: &str = "permits-hint-forest-owner-cz";
    /// Args as of [`GMINA_NATURE_PL`] (`gmina`, `shares`, `count`; here the municipalities,
    /// obce): the road authority and the permit for a special use of a road in Czechia (ADR 0201).
    pub const ROADS_CZ: &str = "permits-hint-roads-cz";
    /// No args: protected areas or objects of the nature conservation register lie on the map
    /// in Sweden (ADR 0218).
    pub const PROTECTED_AREAS_SE: &str = "permits-hint-protected-areas-se";
    /// No args: protected areas of the states lie on the map in Austria (ADR 0224).
    pub const PROTECTED_AREAS_AT: &str = "permits-hint-protected-areas-at";
    /// No args: the map is in Austria, where no source gives the position of the monuments; the
    /// hint names the list of the Bundesdenkmalamt and the regional office to ask (ADR 0230).
    pub const MONUMENTS_AT: &str = "permits-hint-monuments-at";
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
    /// No args: a Natura 2000 area lies on the map in Denmark (ADR 0273).
    pub const PROTECTED_AREAS_DK: &str = "permits-hint-protected-areas-dk";
    /// No args: protected ancient monuments lie on the map in Denmark (ADR 0273).
    pub const MONUMENTS_DK: &str = "permits-hint-monuments-dk";
    /// No args: the map area has forest in Denmark, whose owners are many (ADR 0273).
    pub const FOREST_DK: &str = "permits-hint-forest-dk";
    /// No args: a protected area (verneområde) lies on the map in Norway (ADR 0275).
    pub const PROTECTED_AREAS_NO: &str = "permits-hint-protected-areas-no";
    /// No args: the data show no monuments in Norway, so the hint says how the law protects them
    /// (ADR 0275).
    pub const MONUMENTS_NO: &str = "permits-hint-monuments-no";
    /// No args: the map area has forest in Norway, whose owners are many (ADR 0275).
    pub const FOREST_NO: &str = "permits-hint-forest-no";
    /// No args: a protected area lies on the map in Belgium (ADR 0285).
    pub const PROTECTED_AREAS_BE: &str = "permits-hint-protected-areas-be";
    /// No args: protected heritage lies on the map in Belgium (ADR 0285).
    pub const MONUMENTS_BE: &str = "permits-hint-monuments-be";
    /// No args: the map area has forest in Belgium, whose owners are many (ADR 0285).
    pub const FOREST_BE: &str = "permits-hint-forest-be";
    /// No args: a protected area lies on the map in Finland (ADR 0279).
    pub const PROTECTED_AREAS_FI: &str = "permits-hint-protected-areas-fi";
    /// No args: protected cultural heritage lies on the map in Finland (ADR 0279).
    pub const MONUMENTS_FI: &str = "permits-hint-monuments-fi";
    /// No args: the map area has forest in Finland, whose owners are many (ADR 0279).
    pub const FOREST_FI: &str = "permits-hint-forest-fi";
    /// No args: a protected area lies on the map in Estonia (ADR 0323).
    pub const PROTECTED_AREAS_EE: &str = "permits-hint-protected-areas-ee";
    /// No args: cultural monuments lie on the map in Estonia (ADR 0323).
    pub const MONUMENTS_EE: &str = "permits-hint-monuments-ee";
    /// No args: the map area has forest in Estonia, whose owners are the state and private
    /// (ADR 0323).
    pub const FOREST_EE: &str = "permits-hint-forest-ee";
    /// `municipalities`: the municipalities of the map in Estonia (ADR 0323).
    pub const MUNICIPALITIES_EE: &str = "permits-hint-municipalities-ee";
    /// No args: a protected area lies on the map in Trentino (ADR 0334).
    pub const PROTECTED_AREAS_TN: &str = "permits-hint-protected-areas-tn";
    /// No args: protected buildings or sites lie on the map in Trentino (ADR 0334).
    pub const MONUMENTS_TN: &str = "permits-hint-monuments-tn";
    /// No args: the map area has forest in Trentino (ADR 0334).
    pub const FOREST_TN: &str = "permits-hint-forest-tn";
    /// `municipalities`: the municipalities of the map in Trentino (ADR 0334).
    pub const MUNICIPALITIES_TN: &str = "permits-hint-municipalities-tn";
    /// No args: a Natura 2000 area lies on the map in the Netherlands (ADR 0268).
    pub const PROTECTED_AREAS_NL: &str = "permits-hint-protected-areas-nl";
    /// No args: national monuments or protected townscapes lie on the map in the Netherlands
    /// (ADR 0268).
    pub const MONUMENTS_NL: &str = "permits-hint-monuments-nl";
    /// No args: the map area has forest in the Netherlands, whose owners are many (ADR 0268).
    pub const FOREST_NL: &str = "permits-hint-forest-nl";
    /// Args `municipalities` (the municipalities of the map area, separated by commas): the
    /// municipality decides on the public space and permits events (ADR 0268).
    pub const MUNICIPALITIES_NL: &str = "permits-hint-municipalities-nl";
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
    /// No args: protected areas or inventory objects of the BAFU lie on the map in Switzerland
    /// (ADR 0221).
    pub const PROTECTED_AREAS_CH: &str = "permits-hint-protected-areas-ch";
    /// No args: the map in Switzerland holds forest (WaG art. 14, ADR 0221).
    pub const FOREST_CH: &str = "permits-hint-forest-ch";
    /// No args: ancient monuments or other remains of cultural history of the register of the
    /// National Heritage Board lie on the map in Sweden (ADR 0219).
    pub const MONUMENTS_SE: &str = "permits-hint-monuments-se";
}

/// The credit line of the OSM data, as on the map.
const OSM_CREDIT: &str = crate::project::OSM_ATTRIBUTION;

/// What one source gave.
#[derive(Debug, Clone, PartialEq)]
pub enum SourceInput<T> {
    Read { items: Vec<T>, fetched: NaiveDate },
    Unreachable { reason: String },
    NotRead,
}

impl<T> SourceInput<T> {
    pub(crate) fn items(&self) -> &[T] {
        match self {
            SourceInput::Read { items, .. } => items,
            _ => &[],
        }
    }
}

/// What the three national sources and the regional ones gave for the map area.
#[derive(Debug, Clone, PartialEq)]
pub struct Inputs {
    /// Whether the German national sources (VG250, BfN) belong to the map area. `false` in a
    /// region of another country (Poland, ADR 0175): `admin` and `protected` are then
    /// `NotRead`, and the notes name neither them nor the German authorities.
    pub national: bool,
    pub admin: SourceInput<AdminUnit>,
    pub protected: SourceInput<ProtectedArea>,
    pub osm: SourceInput<OsmFinding>,
    /// The sources of the region adapters whose ground the map area touches, adapter by
    /// adapter in the order of the registry (ADR 0120).
    pub regional: Vec<RegionalInput>,
}

/// The permit notes of one map area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PermitNotes {
    /// [`SCHEMA`].
    pub schema: u32,
    pub created: NaiveDate,
    pub map_kind: MapKind,
    /// The map area in square metres, in the project's UTM zone.
    pub area_m2: f64,
    /// Land, Kreis, Verwaltungsgemeinschaft, Gemeinde; within a level by share, descending.
    pub admin: Vec<Share<AdminEntry>>,
    /// BfN areas in the order of the spec; within a kind by share, descending.
    pub protected: Vec<Share<ProtectedEntry>>,
    /// OSM protected areas no BfN area covers, by share, descending.
    pub osm_protected: Vec<Share<OsmEntry>>,
    /// Operators and owners of public-kind OSM objects on the map, by name.
    pub operators: Vec<OperatorEntry>,
    /// The classified roads through the map area, by class, from OSM (ADR 0133). Missing in
    /// notes written before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roads: Vec<RoadEntry>,
    pub hints: Vec<Hint>,
    /// `vg250`, `bfn`, `osm`, in this order; only `osm` for a region without the German
    /// national sources (ADR 0175).
    pub sources: Vec<SourceStatus>,
    /// What the region adapters brought, one entry per adapter (ADR 0120). Missing in notes
    /// written before it existed and in notes of a map area no adapter brings sources for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regional: Vec<RegionalNotes>,
}

/// The classified roads of one class through the map area.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadEntry {
    pub class: RoadClass,
    /// The refs as OSM writes them ("B 1"), sorted, each once.
    pub refs: Vec<String>,
}

/// An entry with its share of the map area.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Share<T> {
    pub item: T,
    /// The share of the map area in percent, rounded to one decimal.
    pub percent: f64,
    /// The entry covers less than 0.5 % of the map area.
    pub at_edge: bool,
}

/// An administrative unit of VG250.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminEntry {
    pub level: AdminLevel,
    /// `gen`.
    pub name: String,
    /// `bez`, for example "Kreisfreie Stadt" or "Amt".
    pub kind: String,
    pub ags: String,
    /// `ars`, the Regionalschlüssel: that of a Verwaltungsgemeinschaft is the start of that of
    /// its Gemeinden. Empty where the source gives none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ars: String,
}

/// A protected area of the BfN.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProtectedEntry {
    pub kind: ProtectedKind,
    pub name: String,
    pub legal_date: Option<NaiveDate>,
    pub legal_title: Option<String>,
    pub legal_link: Option<String>,
    /// The Natura 2000 site page of an FFH or bird area.
    #[serde(default)]
    pub site_link: Option<String>,
    pub year: Option<i32>,
}

/// A protected area of OSM that the BfN does not list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OsmEntry {
    pub osm_id: String,
    /// The matching `key=value`, for example `boundary=protected_area`.
    pub object: String,
    pub name: Option<String>,
    pub operator: Option<String>,
    pub protect_class: Option<String>,
    pub protection_title: Option<String>,
}

/// How a name is given on an OSM object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OperatorRole {
    Operator,
    Owner,
}

/// One operator or owner with the kinds of object it runs or owns on the map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperatorEntry {
    pub name: String,
    /// Sorted and without duplicates.
    pub roles: Vec<OperatorRole>,
    /// The `key=value` of the objects, sorted and without duplicates.
    pub objects: Vec<String>,
}

/// A hint, rendered from the Fluent id `key` with `args`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hint {
    pub key: String,
    pub args: BTreeMap<String, String>,
}

impl Hint {
    fn new(key: &str, args: &[(&str, &str)]) -> Self {
        Self {
            key: key.to_string(),
            args: args
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }
}

/// What became of one source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceStatus {
    /// `vg250`, `bfn` or `osm`.
    pub id: String,
    /// `read`, `unreachable` or `not-read`.
    pub state: String,
    pub fetched: Option<NaiveDate>,
    pub reason: Option<String>,
    /// The credit line the licence asks for; only for a source that was read.
    pub credit: Option<String>,
}

/// The permit notes of `area` from what the sources gave. Shares are computed in `crs`, the
/// project's UTM zone; a source that was not read gives no entries and only its status.
pub fn assemble(
    area: &MapArea,
    crs: Crs,
    kind: MapKind,
    inputs: &Inputs,
    today: NaiveDate,
) -> PermitNotes {
    let plane = Plane::new(area, crs);
    let bfn: Vec<MultiPolygon<f64>> = inputs
        .protected
        .items()
        .iter()
        .map(|p| plane.project(&p.geometry))
        .collect();
    let admin = without_own_vwg(admin_shares(&plane, inputs.admin.items()));
    let protected = protected_shares(&plane, inputs.protected.items(), &bfn);
    let osm: Vec<(&OsmFinding, MultiPolygon<f64>, f64)> = inputs
        .osm
        .items()
        .iter()
        .filter_map(|f| {
            let geometry = plane.project(&f.geometry);
            let share = plane.share(&geometry)?;
            Some((f, geometry, share))
        })
        .collect();
    // OSM protected areas are those "the BfN does not list": without the BfN there is no such
    // list (ADR 0175).
    let osm_protected = if inputs.national {
        osm_protected(&osm, &bfn)
    } else {
        Vec::new()
    };
    let operated: Vec<&OsmFinding> = osm
        .iter()
        .map(|(f, _, _)| *f)
        .filter(|f| f.kind == OsmFindingKind::Operated)
        .collect();
    // The classes of road are German (Autobahn, Bundes-, Landes-, Kreisstraße).
    let roads = if inputs.national {
        roads(&plane, inputs.osm.items())
    } else {
        Vec::new()
    };
    let (mut regional, facts) = assemble_regional(&plane, &inputs.regional);
    // Forest hints and the forest offices belong to a map area with forest: a forest map, an
    // area with forest in OSM, or one where OSM could not tell (ADR 0127). A Revier also covers
    // towns, so a town without forest gets neither.
    let forest = kind.uses_forest_terrain()
        || !matches!(inputs.osm, SourceInput::Read { .. })
        || osm.iter().any(|(f, _, share)| {
            *share > 0.0 && crate::permits::osm::FOREST_OBJECTS.contains(&f.object.as_str())
        });
    if !forest {
        for part in &mut regional {
            part.forest_units = None;
        }
    }
    // The hints of a map in Germany name German authorities. Where it reaches over the border,
    // what the neighbouring country found stays in its sections and brings no hint: those
    // authorities are not in charge of it.
    let facts: Vec<HintFacts> = facts
        .into_iter()
        .filter(|f| !inputs.national || f.country.as_deref().is_none_or(|c| c == GERMAN))
        .collect();
    let hints = hints(
        inputs.national,
        forest,
        &admin,
        &protected,
        &operated,
        &roads,
        &facts,
    );
    PermitNotes {
        schema: SCHEMA,
        created: today,
        map_kind: kind,
        area_m2: plane.area_m2,
        admin,
        protected,
        osm_protected,
        operators: operators(&operated),
        roads,
        hints,
        sources: if inputs.national {
            vec![
                status("vg250", &inputs.admin, BKG_CREDIT),
                status("bfn", &inputs.protected, BFN_CREDIT),
                status("osm", &inputs.osm, OSM_CREDIT),
            ]
        } else {
            vec![status("osm", &inputs.osm, OSM_CREDIT)]
        },
        regional,
    }
}

/// The map area in the project's UTM zone, against which shares are measured.
pub(crate) struct Plane {
    crs: Crs,
    map: MultiPolygon<f64>,
    area_m2: f64,
}

impl Plane {
    fn new(area: &MapArea, crs: Crs) -> Self {
        use geo::Area as _;
        let mut plane = Self {
            crs,
            map: MultiPolygon::new(vec![]),
            area_m2: 0.0,
        };
        plane.map = plane.project(&MultiPolygon::new(vec![area.polygon.clone()]));
        plane.area_m2 = plane.map.unsigned_area();
        plane
    }

    /// A position (WGS 84, x = longitude) in the plane; `None` when it is no finite position.
    pub(crate) fn project_point(&self, c: geo_types::Coord<f64>) -> Option<geo_types::Coord<f64>> {
        if !((-180.0..=180.0).contains(&c.x) && (-90.0..=90.0).contains(&c.y)) {
            return None;
        }
        let p = self.crs.forward(LatLon { lat: c.y, lon: c.x });
        (p.easting.is_finite() && p.northing.is_finite())
            .then_some(geo_types::coord! { x: p.easting, y: p.northing })
    }

    /// A line (WGS 84, x = longitude) in the plane; `None` when it has fewer than two positions
    /// or one is no finite position.
    pub(crate) fn project_line(&self, line: &LineString<f64>) -> Option<LineString<f64>> {
        let points: Option<Vec<_>> = line.0.iter().map(|c| self.project_point(*c)).collect();
        points.filter(|p| p.len() >= 2).map(LineString::new)
    }

    /// Whether a projected line touches the map area.
    pub(crate) fn crosses(&self, line: &LineString<f64>) -> bool {
        use geo::Intersects as _;
        self.map.intersects(line)
    }

    /// Whether a projected position lies inside the map area (on its border counts).
    pub(crate) fn contains(&self, c: geo_types::Coord<f64>) -> bool {
        use geo::Intersects as _;
        self.map.intersects(&c)
    }

    /// Whether the part of the projected `geometry` on the map overlaps `district` (both
    /// projected) by more than the noise of the arithmetic.
    pub(crate) fn share_within(
        &self,
        geometry: &MultiPolygon<f64>,
        district: &MultiPolygon<f64>,
    ) -> bool {
        use geo::BooleanOps as _;
        if overlap(geometry, district) < MIN_OVERLAP_M2 {
            return false;
        }
        let on_map = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.map.intersection(geometry)
        }));
        on_map.is_ok_and(|on_map| overlap(&on_map, district) >= MIN_OVERLAP_M2)
    }

    /// `geometry` (WGS 84, x = longitude) in the plane, without degenerate rings: fewer than
    /// four corners, or a corner that is not a finite position.
    pub(crate) fn project(&self, geometry: &MultiPolygon<f64>) -> MultiPolygon<f64> {
        let ring = |ring: &LineString<f64>| -> Option<LineString<f64>> {
            if ring.0.len() < 4
                || !ring
                    .0
                    .iter()
                    .all(|c| (-180.0..=180.0).contains(&c.x) && (-90.0..=90.0).contains(&c.y))
            {
                return None;
            }
            let projected: LineString<f64> = ring
                .0
                .iter()
                .map(|c| {
                    let p = self.crs.forward(LatLon { lat: c.y, lon: c.x });
                    geo_types::coord! { x: p.easting, y: p.northing }
                })
                .collect();
            projected
                .0
                .iter()
                .all(|c| c.x.is_finite() && c.y.is_finite())
                .then_some(projected)
        };
        MultiPolygon::new(
            geometry
                .0
                .iter()
                .filter_map(|p| {
                    let exterior = ring(p.exterior())?;
                    Some(Polygon::new(
                        exterior,
                        p.interiors().iter().filter_map(ring).collect(),
                    ))
                })
                .collect(),
        )
    }

    /// The share of the map area a projected geometry covers, from 0 to 1; `None` when it is
    /// not on the map.
    pub(crate) fn share(&self, projected: &MultiPolygon<f64>) -> Option<f64> {
        let overlap = overlap(&self.map, projected);
        (self.area_m2 > 0.0 && overlap >= MIN_OVERLAP_M2).then(|| (overlap / self.area_m2).min(1.0))
    }
}

/// The area two projected geometries share. The boolean operations of `geo` 0.33 (i_overlay)
/// do not panic on the inputs `Plane::project` lets through; should one still panic, the two
/// count as apart instead of ending the run.
fn overlap(a: &MultiPolygon<f64>, b: &MultiPolygon<f64>) -> f64 {
    use geo::{Area as _, BooleanOps as _, BoundingRect as _, Intersects as _};
    match (a.bounding_rect(), b.bounding_rect()) {
        (Some(ra), Some(rb)) if ra.intersects(&rb) => {}
        _ => return 0.0,
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        a.intersection(b).unsigned_area()
    }))
    .unwrap_or(0.0)
}

impl<T> Share<T> {
    pub(crate) fn new(item: T, share: f64) -> Self {
        Self {
            item,
            percent: (share * 1000.0).round() / 10.0,
            at_edge: share < EDGE_SHARE,
        }
    }
}

fn level_rank(level: AdminLevel) -> usize {
    AdminLevel::ALL
        .iter()
        .position(|l| *l == level)
        .unwrap_or(usize::MAX)
}

fn kind_rank(kind: ProtectedKind) -> usize {
    ProtectedKind::ALL
        .iter()
        .position(|k| *k == kind)
        .unwrap_or(usize::MAX)
}

/// The units on the map, top down; within a level by share, descending.
fn admin_shares(plane: &Plane, units: &[AdminUnit]) -> Vec<Share<AdminEntry>> {
    let mut measured: Vec<(f64, AdminEntry)> = units
        .iter()
        .filter_map(|u| {
            let share = plane.share(&plane.project(&u.geometry))?;
            Some((
                share,
                AdminEntry {
                    level: u.level,
                    name: u.name.clone(),
                    kind: u.kind.clone(),
                    ags: u.ags.clone(),
                    ars: u.ars.clone(),
                },
            ))
        })
        .collect();
    measured.sort_by(|(a, x), (b, y)| {
        level_rank(x.level)
            .cmp(&level_rank(y.level))
            .then(b.total_cmp(a))
            .then_with(|| x.name.cmp(&y.name))
    });
    measured
        .into_iter()
        .map(|(share, entry)| Share::new(entry, share))
        .collect()
}

/// `units` without the `vg250_vwg` entries that are no Verwaltungsgemeinschaft: VG250 lists an
/// amtsfreie or verbandsfreie Gemeinde (and a kreisfreie Stadt, as "Amtsfreie Gemeinde") there
/// too. Only the kind tells them apart: an Amt or a Verbandsgemeinde often carries the name of
/// one of its Gemeinden.
fn without_own_vwg(units: Vec<Share<AdminEntry>>) -> Vec<Share<AdminEntry>> {
    units
        .into_iter()
        .filter(|s| s.item.level != AdminLevel::Verwaltungsgemeinschaft || !is_free(&s.item))
        .collect()
}

/// The Verwaltungsgemeinschaft among `admin` that `gemeinde` belongs to: the one whose
/// Regionalschlüssel is the start of that of the Gemeinde. A map over an amtsfreie Stadt and the
/// Gemeinde of an Amt holds that Amt too, and it is not the office of the Stadt. Where a key is
/// missing, the only Verwaltungsgemeinschaft of a map with one Gemeinde is taken.
fn amt_of<'a>(gemeinde: &AdminEntry, admin: &'a [Share<AdminEntry>]) -> Option<&'a AdminEntry> {
    let of_level = |level: AdminLevel| {
        admin
            .iter()
            .map(|s| &s.item)
            .filter(move |u| u.level == level)
    };
    let mut offices = of_level(AdminLevel::Verwaltungsgemeinschaft).filter(|v| !is_free(v));
    if gemeinde.ars.is_empty() {
        let alone = of_level(AdminLevel::Gemeinde).count() == 1;
        return offices.next().filter(|_| alone);
    }
    offices.find(|v| !v.ars.is_empty() && gemeinde.ars.starts_with(v.ars.as_str()))
}

/// A `vg250_vwg` entry that is a Gemeinde of its own ("Amtsfreie Gemeinde", "Verbandsfreie
/// Gemeinde").
fn is_free(unit: &AdminEntry) -> bool {
    unit.kind.to_lowercase().contains("frei")
}

/// The BfN areas on the map in the order of the spec, within a kind by share, descending; the
/// zones of a Biosphärenreservat right after their reserve.
fn protected_shares(
    plane: &Plane,
    areas: &[ProtectedArea],
    projected: &[MultiPolygon<f64>],
) -> Vec<Share<ProtectedEntry>> {
    let mut measured: Vec<(f64, ProtectedEntry)> = areas
        .iter()
        .zip(projected)
        .filter_map(|(p, geometry)| {
            let share = plane.share(geometry)?;
            Some((
                share,
                ProtectedEntry {
                    kind: p.kind,
                    name: p.name.clone(),
                    legal_date: p.legal_date,
                    legal_title: p.legal_title.clone(),
                    legal_link: p.legal_link.clone(),
                    site_link: p.site_link.clone(),
                    year: p.year,
                },
            ))
        })
        .collect();
    measured.sort_by(|(a, x), (b, y)| {
        kind_rank(x.kind)
            .cmp(&kind_rank(y.kind))
            .then(b.total_cmp(a))
            .then_with(|| x.name.cmp(&y.name))
    });
    let (mut zones, rest): (Vec<_>, Vec<_>) = measured
        .into_iter()
        .partition(|(_, e)| e.kind == ProtectedKind::BiosphaerenreservatZone);
    let zone_rank = kind_rank(ProtectedKind::BiosphaerenreservatZone);
    let mut ordered = Vec::new();
    for (share, entry) in rest {
        // Zones whose reserve is not on the map keep the place of their kind.
        if kind_rank(entry.kind) > zone_rank {
            ordered.append(&mut zones);
        }
        let reserve =
            (entry.kind == ProtectedKind::Biosphaerenreservat).then(|| format!("{} (", entry.name));
        ordered.push((share, entry));
        if let Some(prefix) = reserve {
            let (mine, others): (Vec<_>, Vec<_>) = std::mem::take(&mut zones)
                .into_iter()
                .partition(|(_, z)| z.name.starts_with(&prefix));
            ordered.extend(mine);
            zones = others;
        }
    }
    ordered.append(&mut zones);
    ordered
        .into_iter()
        .map(|(share, entry)| Share::new(entry, share))
        .collect()
}

/// The OSM protected areas on the map that the BfN does not list: one is the same as a BfN area
/// when their overlap is at least half of the larger of the two. A small OSM area inside a large
/// LSG or Naturpark stays. By share, descending.
fn osm_protected(
    on_map: &[(&OsmFinding, MultiPolygon<f64>, f64)],
    bfn: &[MultiPolygon<f64>],
) -> Vec<Share<OsmEntry>> {
    use geo::Area as _;
    let bfn: Vec<(&MultiPolygon<f64>, f64)> = bfn.iter().map(|g| (g, g.unsigned_area())).collect();
    let mut kept: Vec<(f64, OsmEntry)> = on_map
        .iter()
        .filter(|(f, _, _)| f.kind == OsmFindingKind::ProtectedArea)
        .filter(|(_, geometry, _)| {
            let own = geometry.unsigned_area();
            !bfn.iter().any(|(b, area)| {
                let larger = own.max(*area);
                larger > 0.0 && overlap(geometry, b) / larger >= COVERED_BY_BFN
            })
        })
        .map(|(f, _, share)| {
            (
                *share,
                OsmEntry {
                    osm_id: f.osm_id.clone(),
                    object: f.object.clone(),
                    name: f.name.clone(),
                    operator: f.operator.clone(),
                    protect_class: f.protect_class.clone(),
                    protection_title: f.protection_title.clone(),
                },
            )
        })
        .collect();
    kept.sort_by(|(a, x), (b, y)| b.total_cmp(a).then_with(|| x.osm_id.cmp(&y.osm_id)));
    kept.into_iter()
        .map(|(share, entry)| Share::new(entry, share))
        .collect()
}

/// The operators and owners of the public-kind objects on the map, by name.
fn operators(operated: &[&OsmFinding]) -> Vec<OperatorEntry> {
    let mut by_name: BTreeMap<&str, (BTreeSet<OperatorRole>, BTreeSet<&str>)> = BTreeMap::new();
    for f in operated {
        for (role, name) in [
            (OperatorRole::Operator, &f.operator),
            (OperatorRole::Owner, &f.owner),
        ] {
            if let Some(name) = name {
                let (roles, objects) = by_name.entry(name).or_default();
                roles.insert(role);
                objects.insert(&f.object);
            }
        }
    }
    by_name
        .into_iter()
        .map(|(name, (roles, objects))| OperatorEntry {
            name: name.to_string(),
            roles: roles.into_iter().collect(),
            objects: objects.into_iter().map(str::to_string).collect(),
        })
        .collect()
}

/// Berlin (`11`) and Hamburg (`02`): the Land is the Gemeinde.
fn is_city_state(land: &AdminEntry) -> bool {
    land.level == AdminLevel::Land && (land.ags.starts_with("11") || land.ags.starts_with("02"))
}

/// The kinds the nature authority looks after.
fn needs_nature_authority(kind: ProtectedKind) -> bool {
    use ProtectedKind::*;
    matches!(
        kind,
        Naturschutzgebiet
            | Landschaftsschutzgebiet
            | Ffh
            | Vogelschutzgebiet
            | Biosphaerenreservat
            | BiosphaerenreservatZone
            | NationalesNaturmonument
    )
}

/// The classified roads whose line crosses the map area, by class, their refs sorted.
fn roads(plane: &Plane, findings: &[OsmFinding]) -> Vec<RoadEntry> {
    let mut by_class: BTreeMap<RoadClass, BTreeSet<String>> = BTreeMap::new();
    for f in findings.iter().filter(|f| f.kind == OsmFindingKind::Road) {
        let line: Option<Vec<geo_types::Coord<f64>>> =
            f.line.iter().map(|c| plane.project_point(*c)).collect();
        let Some(line) = line.filter(|l| l.len() >= 2) else {
            continue;
        };
        if !plane.crosses(&LineString::new(line)) {
            continue;
        }
        for (class, reference) in f.road_classes() {
            by_class.entry(class).or_default().insert(reference);
        }
    }
    by_class
        .into_iter()
        .map(|(class, refs)| RoadEntry {
            class,
            refs: refs.into_iter().collect(),
        })
        .collect()
}

/// The names that run the objects of `objects` on the map: `operator`, else `owner`.
fn runners<'a>(operated: &[&'a OsmFinding], objects: &[&str]) -> BTreeSet<&'a str> {
    operated
        .iter()
        .filter(|f| objects.contains(&f.object.as_str()))
        .filter_map(|f| f.operator.as_deref().or(f.owner.as_deref()))
        .collect()
}

/// The hints, in the order of [`hint_key`], each key and args once.
fn hints(
    national: bool,
    forest: bool,
    admin: &[Share<AdminEntry>],
    protected: &[Share<ProtectedEntry>],
    operated: &[&OsmFinding],
    roads: &[RoadEntry],
    regional: &[HintFacts],
) -> Vec<Hint> {
    if !national {
        return regional_hints(forest, operated, regional);
    }
    // Within a level the first unit has the largest share.
    let largest = |level: AdminLevel| admin.iter().map(|s| &s.item).find(|u| u.level == level);
    let any_protected =
        |test: &dyn Fn(ProtectedKind) -> bool| protected.iter().any(|s| test(s.item.kind));
    let mut hints = Vec::new();
    // The districts a regional source read: their offices take the place of the general
    // hint of the city state.
    let districts: Vec<&str> = regional
        .iter()
        .flat_map(|f| f.districts.iter().map(String::as_str))
        .collect();

    if admin.iter().any(|s| is_city_state(&s.item)) && districts.is_empty() {
        hints.push(Hint::new(hint_key::CITY_STATE, &[]));
    }
    // The lower authority of the Kreis: the city state or the kreisfreie Stadt itself, else
    // the Landkreis with the largest share.
    let lower_authority = |key: &str, gemeinde: bool| {
        let land = largest(AdminLevel::Land).filter(|l| is_city_state(l));
        let authority = match (land, largest(AdminLevel::Kreis)) {
            (Some(land), _) => Some((land.name.as_str(), true)),
            // Baden-Württemberg calls a kreisfreie Stadt Stadtkreis.
            (None, Some(kreis)) => Some((
                kreis.name.as_str(),
                ["Kreisfreie Stadt", "Stadtkreis"].contains(&kreis.kind.as_str()),
            )),
            (None, None) => None,
        };
        match authority {
            Some((name, kreisfrei)) => {
                let mut args = vec![
                    ("kreis", name),
                    ("kreisfrei", if kreisfrei { "yes" } else { "no" }),
                ];
                if gemeinde
                    && !kreisfrei
                    && let Some(g) = largest(AdminLevel::Gemeinde)
                {
                    args.push(("gemeinde", g.name.as_str()));
                }
                Hint::new(key, &args)
            }
            None => Hint::new(key, &[]),
        }
    };
    let nature_areas = any_protected(&needs_nature_authority);
    if nature_areas {
        hints.push(lower_authority(hint_key::NATURE_AUTHORITY, false));
    }
    // The protected objects of a state outside the city states, whose district offices have
    // hints of their own (ADR 0146).
    let in_city_state_land = largest(AdminLevel::Land).is_some_and(is_city_state);
    if !nature_areas && !in_city_state_land && regional.iter().any(|f| f.nature_objects) {
        hints.push(lower_authority(
            hint_key::NATURE_OBJECT_LOWER_AUTHORITY,
            false,
        ));
    }
    let mut biotopes: Vec<&str> = Vec::new();
    for name in regional.iter().flat_map(|f| &f.biotopes) {
        if !biotopes.contains(&name.as_str()) {
            biotopes.push(name);
        }
    }
    if !biotopes.is_empty() {
        let mut names = biotopes
            .iter()
            .filter(|n| !n.is_empty())
            .take(3)
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        if biotopes.iter().filter(|n| !n.is_empty()).count() > 3 {
            names.push_str(", …");
        }
        let args: Vec<(&str, &str)> = if names.is_empty() {
            Vec::new()
        } else {
            vec![("names", names.as_str())]
        };
        hints.push(Hint::new(hint_key::BIOTOPE, &args));
    }
    // Monuments where no district office looks after them: the lower monument authority, which
    // in some states is the Gemeinde. A source with gaps that names none cannot rule them out.
    // In a city state the office of the Bezirk looks after them (or the hint on the city state).
    let known = regional.iter().any(|f| f.monuments > 0);
    let city_state = largest(AdminLevel::Land).is_some_and(is_city_state);
    if (known || regional.iter().any(|f| f.monument_gaps))
        && !city_state
        && regional.iter().all(|f| f.monument_districts.is_empty())
    {
        let mut hint = lower_authority(hint_key::MONUMENT_LOWER_AUTHORITY, true);
        if !known {
            hint.args.insert("known".to_string(), "no".to_string());
        }
        hints.push(hint);
    }
    if any_protected(&|k| k == ProtectedKind::Nationalpark) {
        hints.push(Hint::new(hint_key::NATIONAL_PARK, &[]));
    }
    if any_protected(&|k| k == ProtectedKind::Naturschutzgebiet) {
        hints.push(Hint::new(hint_key::NSG_PATHS, &[]));
    }
    if any_protected(&|k| matches!(k, ProtectedKind::Ffh | ProtectedKind::Vogelschutzgebiet)) {
        hints.push(Hint::new(hint_key::NATURA2000, &[]));
    }
    for water in regional.iter().flat_map(|f| &f.water) {
        let inner = match water.zone.as_deref().and_then(inner_zone) {
            Some(true) => "yes",
            Some(false) => "no",
            None => "unknown",
        };
        let mut args = vec![("inner", inner)];
        if let Some(name) = &water.name {
            args.push(("name", name.as_str()));
        }
        if let Some(zone) = &water.zone {
            args.push(("zone", zone.as_str()));
        }
        if let Some(authority) = &water.authority {
            args.push(("authority", authority.as_str()));
        }
        hints.push(Hint::new(hint_key::WATER_PROTECTION, &args));
    }
    if forest {
        let offices: Vec<_> = regional.iter().flat_map(|f| &f.forest_offices).collect();
        for office in &offices {
            let units = office.units.join(", ");
            let mut args = vec![
                ("office", office.office.as_str()),
                ("administration", office.administration.as_str()),
            ];
            if !units.is_empty() {
                args.push(("units", units.as_str()));
            }
            hints.push(Hint::new(hint_key::FOREST_OFFICE, &args));
        }
        let office = if offices.is_empty() {
            "unknown"
        } else {
            "known"
        };
        hints.push(Hint::new(hint_key::FOREST_OWNER, &[("office", office)]));
    }
    for (kind, names) in regional.iter().flat_map(|f| &f.forest_functions) {
        let kind = match kind {
            ForestFunctionKind::Recreation => "recreation",
            ForestFunctionKind::Protected => "protected",
            ForestFunctionKind::Natural => "natural",
            ForestFunctionKind::Closed => "closed",
        };
        let names = names.join(", ");
        let mut args = vec![("kind", kind)];
        if !names.is_empty() {
            args.push(("names", names.as_str()));
        }
        hints.push(Hint::new(hint_key::FOREST_FUNCTION, &args));
    }
    let in_city_state = largest(AdminLevel::Land).is_some_and(is_city_state);
    if let Some(gemeinde) =
        largest(AdminLevel::Gemeinde).filter(|_| districts.is_empty() || !in_city_state)
    {
        // `without_own_vwg` has left out the amtsfreie Gemeinden; an Amt may carry the name
        // of the Gemeinde.
        let amt =
            amt_of(gemeinde, admin).map(|v| format!("{} {}", v.kind, v.name).trim().to_string());
        let mut args = vec![("gemeinde", gemeinde.name.as_str())];
        if let Some(amt) = &amt {
            args.push(("amt", amt.as_str()));
        }
        hints.push(Hint::new(hint_key::ORDER_OFFICE, &args));
    }
    // Each city state names its own offices (ADR 0129), as the source of its districts says;
    // a source that says nothing speaks as the first city state with districts did, without
    // `offices`.
    for facts in regional {
        let offices = facts.offices.map(DistrictOffices::key);
        let with = |district: &str| -> Vec<(&'static str, String)> {
            let mut args = vec![("district", district.to_string())];
            if let Some(offices) = offices {
                args.push(("offices", offices.to_string()));
            }
            args
        };
        let hint = |key: &str, args: Vec<(&'static str, String)>| {
            let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            Hint::new(key, &args)
        };
        for district in &facts.districts {
            hints.push(hint(hint_key::DISTRICT_OFFICE, with(district)));
        }
        let central = facts
            .offices
            .is_some_and(DistrictOffices::central_monuments);
        for district in &facts.monument_districts {
            // A central office looks after all monuments: one hint, without a district.
            hints.push(if central {
                hint(
                    hint_key::MONUMENT_AUTHORITY,
                    offices
                        .map(|o| ("offices", o.to_string()))
                        .into_iter()
                        .collect(),
                )
            } else {
                hint(hint_key::MONUMENT_AUTHORITY, with(district))
            });
        }
        for district in &facts.nature_districts {
            hints.push(hint(hint_key::NATURE_OBJECT_AUTHORITY, with(district)));
        }
    }
    for road in roads {
        let class = match road.class {
            RoadClass::Autobahn => "autobahn",
            RoadClass::Bundesstrasse => "bundesstrasse",
            RoadClass::Landesstrasse => "landesstrasse",
            RoadClass::Kreisstrasse => "kreisstrasse",
        };
        let refs = road.refs.join(", ");
        hints.push(Hint::new(
            hint_key::ROAD_CLASS,
            &[("class", class), ("refs", refs.as_str())],
        ));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    // A school on the map matters on every kind of map: a sprint on a campus too.
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let owners: Vec<&(Option<String>, f64)> = regional
        .iter()
        .flat_map(|f| f.owners.iter().flatten())
        .collect();
    for (owner, percent) in &owners {
        let percent = format!("{percent:.1}");
        hints.push(match owner {
            Some(owner) => Hint::new(
                hint_key::OWNER_SHARE,
                &[("owner", owner), ("percent", &percent)],
            ),
            None => Hint::new(
                hint_key::OWNER_SHARE,
                &[("unnamed", "yes"), ("percent", &percent)],
            ),
        });
    }
    let state_forest: Vec<_> = regional.iter().flat_map(|f| &f.state_forest).collect();
    for (forest, percent) in &state_forest {
        let percent = format!("{percent:.1}");
        let mut args = vec![
            ("owner", forest.owner.as_str()),
            ("percent", percent.as_str()),
        ];
        if let Some(office) = &forest.office {
            args.push(("office", office.as_str()));
        }
        hints.push(Hint::new(hint_key::STATE_FOREST, &args));
    }
    hints.push(if owners.is_empty() && state_forest.is_empty() {
        Hint::new(hint_key::OWNERS_UNKNOWN, &[])
    } else {
        Hint::new(hint_key::OWNERS_UNKNOWN, &[("rest", "yes")])
    });

    once(hints)
}

/// Each hint once, in order.
fn once(hints: Vec<Hint>) -> Vec<Hint> {
    let mut once: Vec<Hint> = Vec::with_capacity(hints.len());
    for hint in hints {
        if !once.contains(&hint) {
            once.push(hint);
        }
    }
    once
}

/// The hints of a map area in a region without the German national sources (Poland, ADR 0175):
/// the protected areas and objects the region's sources found, the forest districts of a map
/// area with forest, and the operators OSM names. Nothing here assumes a Kreis, a Gemeinde or
/// the German law of forest and land registers.
fn regional_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    if regional
        .iter()
        .any(|f| matches!(f.country.as_deref(), Some(BRITISH | NORTHERN_IRISH)))
    {
        return british_hints(forest, operated, regional);
    }
    if regional.iter().any(|f| f.country.as_deref() == Some(CZECH)) {
        return czech_hints(forest, operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(SWEDISH))
    {
        return swedish_hints(operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(AUSTRIAN))
    {
        return austrian_hints(operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(FRENCH))
    {
        return french_hints(forest, operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(DANISH))
    {
        return danish_hints(forest, operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(BELGIAN))
    {
        return belgian_hints(forest, operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(ESTONIAN))
    {
        return estonian_hints(forest, operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(ITALIAN))
    {
        return trentino_hints(forest, operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(FINNISH))
    {
        return finnish_hints(forest, operated, regional);
    }
    if regional
        .iter()
        .any(|f| f.country.as_deref() == Some(NORWEGIAN))
    {
        return norwegian_hints(forest, operated, regional);
    }
    if regional.iter().any(|f| f.country.as_deref() == Some(DUTCH)) {
        return dutch_hints(forest, operated, regional);
    }
    if regional.iter().any(|f| f.country.as_deref() == Some(SWISS)) {
        return swiss_hints(forest, operated, regional);
    }
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_PL, &[]));
    }
    // The municipalities of the map, from the administrative units of the register; where
    // none was read the hint of the nature objects names no gmina and the others stay out.
    let mut seen: Vec<&Municipality> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        if !seen.iter().any(|s| s.name == m.name) {
            seen.push(m);
        }
    }
    let names = seen
        .iter()
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let shares = seen
        .iter()
        .map(|m| format!("{:.1}", m.percent))
        .collect::<Vec<_>>()
        .join(",");
    let count = seen.len().to_string();
    let mut gmina: Vec<(&str, &str)> = Vec::new();
    if !seen.is_empty() {
        gmina.push(("gmina", names.as_str()));
        gmina.push(("shares", shares.as_str()));
        gmina.push(("count", count.as_str()));
    }
    if regional.iter().any(|f| f.gmina_nature_forms) {
        hints.push(Hint::new(hint_key::GMINA_NATURE_PL, &gmina));
    }
    if regional.iter().any(|f| f.register_monuments > 0) {
        hints.push(Hint::new(hint_key::MONUMENT_REGISTER_PL, &[]));
    }
    if regional.iter().any(|f| f.register_archaeology > 0) {
        hints.push(Hint::new(hint_key::ARCHAEOLOGY_REGISTER_PL, &[]));
    }
    if regional.iter().any(|f| f.register_history > 0) {
        hints.push(Hint::new(hint_key::HISTORY_REGISTER_PL, &[]));
    }
    if forest {
        let offices: Vec<_> = regional.iter().flat_map(|f| &f.forest_offices).collect();
        for office in &offices {
            let units = office.units.join(", ");
            let mut args = vec![
                ("office", office.office.as_str()),
                ("administration", office.administration.as_str()),
            ];
            if !units.is_empty() {
                args.push(("units", units.as_str()));
            }
            hints.push(Hint::new(hint_key::FOREST_OFFICE, &args));
        }
        let office = if offices.is_empty() {
            "unknown"
        } else {
            "known"
        };
        hints.push(Hint::new(hint_key::FOREST_OWNER_PL, &[("office", office)]));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    if !gmina.is_empty() {
        hints.push(Hint::new(hint_key::GMINA_ROADS_PL, &gmina));
        hints.push(Hint::new(hint_key::GMINA_LAND_PL, &gmina));
    }
    once(hints)
}

/// The hints of a map area in Czechia (ADR 0201): the protected areas of the AOPK, the monuments
/// of the NPÚ, the forest and the municipalities of the map. Each law the texts quote is named in
/// the texts themselves.
fn czech_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    // The districts of the municipalities with extended powers, by share, each once.
    let mut orp: Vec<&str> = Vec::new();
    for name in regional.iter().flat_map(|f| &f.authority_districts) {
        if !orp.contains(&name.as_str()) {
            orp.push(name);
        }
    }
    let orp = orp.join(", ");
    let orp_args: Vec<(&str, &str)> = if orp.is_empty() {
        Vec::new()
    } else {
        vec![("orp", orp.as_str())]
    };
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_CZ, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(hint_key::MONUMENTS_CZ, &orp_args));
    }
    if forest {
        hints.push(Hint::new(hint_key::FOREST_OWNER_CZ, &orp_args));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let mut seen: Vec<&Municipality> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        if !seen.iter().any(|s| s.name == m.name) {
            seen.push(m);
        }
    }
    if !seen.is_empty() {
        let names = seen
            .iter()
            .map(|m| m.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let shares = seen
            .iter()
            .map(|m| format!("{:.1}", m.percent))
            .collect::<Vec<_>>()
            .join(",");
        let count = seen.len().to_string();
        hints.push(Hint::new(
            hint_key::ROADS_CZ,
            &[("gmina", &names), ("shares", &shares), ("count", &count)],
        ));
    }
    once(hints)
}

/// The hints of a map area in Sweden (ADR 0218): the protected areas of the nature conservation
/// register, the remains of the register of the National Heritage Board and the operators OSM
/// names for a park or a school. The notes of Sweden have no hint on forest owners or roads yet.
fn swedish_hints(operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_SE, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(hint_key::MONUMENTS_SE, &[]));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in Switzerland (ADR 0221): the protected areas and inventories of the
/// BAFU, the forest law of the cantons for a map with forest, and the operators OSM names for a
/// park or a school. The notes of Switzerland have no hint on monuments, roads or the
/// administrative units yet.
fn swiss_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_CH, &[]));
    }
    if forest {
        hints.push(Hint::new(hint_key::FOREST_CH, &[]));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// Council contacts and the operators OpenStreetMap names for Great Britain and Northern Ireland;
/// in Northern Ireland also the protected sites, the forest and the monuments (ADR 0248).
fn british_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let councils: BTreeSet<&str> = regional
        .iter()
        .flat_map(|facts| facts.authority_districts.iter().map(String::as_str))
        .collect();
    let mut hints = Vec::new();
    if !councils.is_empty() {
        let names = councils.into_iter().collect::<Vec<_>>().join(", ");
        hints.push(Hint::new(hint_key::COUNCILS_GB, &[("councils", &names)]));
    }
    for facts in regional
        .iter()
        .filter(|f| f.country.as_deref() == Some(NORTHERN_IRISH))
    {
        if facts.nature_objects {
            hints.push(Hint::new(hint_key::PROTECTED_SITES_NI, &[]));
        }
        if forest {
            hints.push(Hint::new(hint_key::FOREST_NI, &[]));
        }
        if facts.monuments > 0 {
            hints.push(Hint::new(hint_key::MONUMENTS_NI, &[]));
        }
    }
    let parks = ["leisure=park", "leisure=garden"];
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for (tags, key) in [
        (parks.as_slice(), hint_key::PARK_OPERATOR),
        (schools.as_slice(), hint_key::SCHOOL_OPERATOR),
    ] {
        for operator in runners(operated, tags) {
            hints.push(Hint::new(key, &[("operator", operator)]));
        }
    }
    once(hints)
}

/// The hints of a map area in Denmark (ADR 0273): the Natura 2000 areas and the ancient monuments
/// where the data show some, the forest of a forest map, and the operators OSM names for a park or
/// a school. No source gives the municipalities, so the notes name none.
fn danish_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_DK, &[]));
    }
    if forest {
        hints.push(Hint::new(hint_key::FOREST_DK, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(hint_key::MONUMENTS_DK, &[]));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in Belgium (ADR 0285): the protected areas and the protected heritage
/// where the data show some, the forest of a forest map, and the operators OSM names for a park or
/// a school. The municipalities come from the sources of the regions, but the notes name no office of them.
fn belgian_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_BE, &[]));
    }
    if forest {
        hints.push(Hint::new(hint_key::FOREST_BE, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(hint_key::MONUMENTS_BE, &[]));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in Estonia (ADR 0323): the protected areas and monuments where the
/// data show some, the forest of a forest map, the municipalities of the units and the operators
/// OSM names for a park or a school.
fn estonian_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let keys = [
        hint_key::PROTECTED_AREAS_EE,
        hint_key::FOREST_EE,
        hint_key::MONUMENTS_EE,
        hint_key::MUNICIPALITIES_EE,
    ];
    area_hints(keys, forest, operated, regional)
}

/// The hints of a map area in Trentino (ADR 0334), by the rules of [`estonian_hints`].
fn trentino_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let keys = [
        hint_key::PROTECTED_AREAS_TN,
        hint_key::FOREST_TN,
        hint_key::MONUMENTS_TN,
        hint_key::MUNICIPALITIES_TN,
    ];
    area_hints(keys, forest, operated, regional)
}

/// Hints by what the area holds: `keys` are those of protected areas, forest, monuments and
/// municipalities; the operators of parks and schools follow.
fn area_hints(
    keys: [&'static str; 4],
    forest: bool,
    operated: &[&OsmFinding],
    regional: &[HintFacts],
) -> Vec<Hint> {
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
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in Finland (ADR 0279): the protected areas and the protected heritage
/// where the data show some, the forest of a forest map, and the operators OSM names for a park or
/// a school. No source gives the municipalities, so the notes name none.
fn finnish_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_FI, &[]));
    }
    if forest {
        hints.push(Hint::new(hint_key::FOREST_FI, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(hint_key::MONUMENTS_FI, &[]));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in Norway (ADR 0275): the protected areas where the data show some, the
/// forest of a forest map, the monuments always (no open source gives their position, so the hint
/// says how the law protects them) and the operators OSM names for a park or a school.
fn norwegian_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_NO, &[]));
    }
    if forest {
        hints.push(Hint::new(hint_key::FOREST_NO, &[]));
    }
    hints.push(Hint::new(hint_key::MONUMENTS_NO, &[]));
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in the Netherlands (ADR 0268): the Natura 2000 areas, the monuments
/// where the data show some, the forest of a forest map, the municipalities and the operators OSM
/// names for a park or a school.
fn dutch_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_NL, &[]));
    }
    if forest {
        hints.push(Hint::new(hint_key::FOREST_NL, &[]));
    }
    if regional.iter().any(|f| f.monuments > 0) {
        hints.push(Hint::new(hint_key::MONUMENTS_NL, &[]));
    }
    // The municipalities of the map, in the order of the units, each once.
    let mut names: Vec<&str> = Vec::new();
    for m in regional.iter().flat_map(|f| &f.municipalities) {
        if !names.contains(&m.name.as_str()) {
            names.push(&m.name);
        }
    }
    if !names.is_empty() {
        hints.push(Hint::new(
            hint_key::MUNICIPALITIES_NL,
            &[("municipalities", &names.join(", "))],
        ));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in France (ADR 0241, 0242): the protected areas of nature conservation,
/// the forest (a public forest of the ONF named, a forest in general with the owners to ask), the
/// monuments (always: the data are incomplete, and the hint says so), the communes and the
/// operators OSM names for a park or a school.
fn french_hints(forest: bool, operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_FR, &[]));
    }
    let public = regional.iter().any(|f| f.public_forest);
    if forest || public {
        let args: &[(&str, &str)] = if public { &[("public", "yes")] } else { &[] };
        hints.push(Hint::new(hint_key::FOREST_FR, args));
    }
    hints.push(Hint::new(hint_key::MONUMENTS_FR, &[]));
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
            hint_key::COMMUNES_FR,
            &[("communes", &communes.join(", "))],
        ));
    }
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The hints of a map area in Austria (ADR 0224, 0230): the protected areas of the states, the
/// monuments (always: no source gives their position, and the hint says so) and the operators OSM
/// names for a park or a school. The notes of Austria have no hint on forest owners or roads yet.
fn austrian_hints(operated: &[&OsmFinding], regional: &[HintFacts]) -> Vec<Hint> {
    let mut hints = Vec::new();
    if regional.iter().any(|f| f.nature_objects) {
        hints.push(Hint::new(hint_key::PROTECTED_AREAS_AT, &[]));
    }
    hints.push(Hint::new(hint_key::MONUMENTS_AT, &[]));
    for operator in runners(operated, &["leisure=park", "leisure=garden"]) {
        hints.push(Hint::new(
            hint_key::PARK_OPERATOR,
            &[("operator", operator)],
        ));
    }
    let schools = [
        "amenity=school",
        "amenity=kindergarten",
        "amenity=college",
        "amenity=university",
    ];
    for operator in runners(operated, &schools) {
        hints.push(Hint::new(
            hint_key::SCHOOL_OPERATOR,
            &[("operator", operator)],
        ));
    }
    once(hints)
}

/// The status of one source and the dated credit when the source was read.
pub(crate) fn status<T>(id: &str, input: &SourceInput<T>, credit: &str) -> SourceStatus {
    let (state, fetched, reason) = match input {
        SourceInput::Read { fetched, .. } => ("read", Some(*fetched), None),
        SourceInput::Unreachable { reason } => ("unreachable", None, Some(reason.clone())),
        SourceInput::NotRead => ("not-read", None, None),
    };
    SourceStatus {
        id: id.to_string(),
        state: state.to_string(),
        fetched,
        reason,
        credit: fetched.map(|f| {
            credit
                .replace("{year}", &f.year().to_string())
                .replace("{date}", &f.to_string())
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permits::regional::{MAX_MONUMENT_LINKS, RegisterMonuments};
    use geo_types::{Coord, LineString, Polygon};

    const FETCHED: NaiveDate = NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();

    /// A box in degrees near Berlin, x = longitude.
    fn square(min_lon: f64, min_lat: f64, max_lon: f64, max_lat: f64) -> MultiPolygon<f64> {
        let c = |x, y| Coord { x, y };
        MultiPolygon::new(vec![Polygon::new(
            LineString::new(vec![
                c(min_lon, min_lat),
                c(max_lon, min_lat),
                c(max_lon, max_lat),
                c(min_lon, max_lat),
                c(min_lon, min_lat),
            ]),
            vec![],
        )])
    }

    /// The map area: 13.0–13.1 E, 52.0–52.1 N.
    fn map_area() -> MapArea {
        MapArea {
            polygon: square(13.0, 52.0, 13.1, 52.1).0.remove(0),
            source_id: None,
        }
    }

    fn unit(
        level: AdminLevel,
        name: &str,
        kind: &str,
        ags: &str,
        g: MultiPolygon<f64>,
    ) -> AdminUnit {
        AdminUnit {
            level,
            name: name.into(),
            kind: kind.into(),
            ags: ags.into(),
            ars: String::new(),
            geometry: g,
        }
    }

    fn protected(kind: ProtectedKind, name: &str, g: MultiPolygon<f64>) -> ProtectedArea {
        ProtectedArea {
            kind,
            name: name.into(),
            legal_date: None,
            legal_title: None,
            legal_link: None,
            site_link: None,
            year: Some(2024),
            geometry: g,
        }
    }

    fn finding(kind: OsmFindingKind, id: &str, object: &str, g: MultiPolygon<f64>) -> OsmFinding {
        OsmFinding {
            kind,
            osm_id: id.into(),
            object: object.into(),
            name: Some(format!("Name {id}")),
            operator: None,
            owner: None,
            protect_class: None,
            protection_title: None,
            road_ref: None,
            geometry: g,
            line: Vec::new(),
        }
    }

    fn read<T>(items: Vec<T>) -> SourceInput<T> {
        SourceInput::Read {
            items,
            fetched: FETCHED,
        }
    }

    fn inputs(
        admin: Vec<AdminUnit>,
        protected: Vec<ProtectedArea>,
        osm: Vec<OsmFinding>,
    ) -> Inputs {
        Inputs {
            national: true,
            admin: read(admin),
            protected: read(protected),
            osm: read(osm),
            regional: Vec::new(),
        }
    }

    fn notes(kind: MapKind, inputs: &Inputs) -> PermitNotes {
        assemble(&map_area(), Crs::Utm33, kind, inputs, FETCHED)
    }

    fn hint<'a>(notes: &'a PermitNotes, key: &str) -> Vec<&'a Hint> {
        notes.hints.iter().filter(|h| h.key == key).collect()
    }

    fn args(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        Hint::new("", pairs).args
    }

    fn brandenburg() -> AdminUnit {
        unit(
            AdminLevel::Land,
            "Brandenburg",
            "Land",
            "12",
            square(12.0, 51.0, 15.0, 54.0),
        )
    }

    #[test]
    fn shares_of_an_area_across_two_kreise() {
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    unit(
                        AdminLevel::Kreis,
                        "Kreis Ost",
                        "Landkreis",
                        "12002",
                        square(13.07, 51.9, 13.3, 52.2),
                    ),
                    unit(
                        AdminLevel::Kreis,
                        "Kreis West",
                        "Landkreis",
                        "12001",
                        square(12.8, 51.9, 13.07, 52.2),
                    ),
                    brandenburg(),
                    // Beside the map area: not listed.
                    unit(
                        AdminLevel::Kreis,
                        "Kreis Fern",
                        "Landkreis",
                        "12003",
                        square(13.5, 51.9, 13.6, 52.2),
                    ),
                ],
                vec![],
                vec![],
            ),
        );
        let listed: Vec<(AdminLevel, &str)> = found
            .admin
            .iter()
            .map(|s| (s.item.level, s.item.name.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                (AdminLevel::Land, "Brandenburg"),
                (AdminLevel::Kreis, "Kreis West"),
                (AdminLevel::Kreis, "Kreis Ost"),
            ]
        );
        assert!((found.admin[0].percent - 100.0).abs() <= 0.1);
        assert!(
            (found.admin[1].percent - 70.0).abs() <= 0.5,
            "{:?}",
            found.admin[1]
        );
        assert!(
            (found.admin[2].percent - 30.0).abs() <= 0.5,
            "{:?}",
            found.admin[2]
        );
        let kreise: f64 = found.admin[1..].iter().map(|s| s.percent).sum();
        assert!((kreise - 100.0).abs() <= 1.0, "{kreise}");
        assert!(found.admin.iter().all(|s| !s.at_edge));
        // Rounded to one decimal.
        for s in &found.admin {
            assert_eq!((s.percent * 10.0).round() / 10.0, s.percent);
        }
        // About 11.1 km × 6.9 km.
        assert!((7.0e7..8.0e7).contains(&found.area_m2), "{}", found.area_m2);
    }

    #[test]
    fn a_unit_touching_the_edge_is_marked() {
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    unit(
                        AdminLevel::Gemeinde,
                        "Randdorf",
                        "Gemeinde",
                        "12002002",
                        square(13.0997, 51.9, 13.3, 52.2),
                    ),
                    unit(
                        AdminLevel::Gemeinde,
                        "Hauptstadt",
                        "Stadt",
                        "12001001",
                        square(12.8, 51.9, 13.0997, 52.2),
                    ),
                ],
                vec![protected(
                    ProtectedKind::Landschaftsschutzgebiet,
                    "Randlandschaft",
                    // As wide as the map area: a long edge in degrees bows away in UTM.
                    square(13.0, 52.0997, 13.1, 53.0),
                )],
                vec![],
            ),
        );
        let gemeinden: Vec<(&str, bool)> = found
            .admin
            .iter()
            .map(|s| (s.item.name.as_str(), s.at_edge))
            .collect();
        assert_eq!(gemeinden, [("Hauptstadt", false), ("Randdorf", true)]);
        assert!(found.admin[1].percent < 0.5);
        assert_eq!(found.protected.len(), 1);
        assert!(found.protected[0].at_edge);
        // An area at the edge still asks for the nature authority.
        assert_eq!(hint(&found, hint_key::NATURE_AUTHORITY).len(), 1);
    }

    #[test]
    fn protected_areas_follow_the_order_of_the_spec() {
        use ProtectedKind::*;
        // Shares by width: a box from 13.0 to 13.0 + w covers w × 1000 % of the map area.
        let part = |w: f64| square(12.9, 51.9, 13.0 + w, 52.2);
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![],
                vec![
                    protected(Naturpark, "Naturpark", part(0.1)),
                    protected(Landschaftsschutzgebiet, "LSG", part(0.1)),
                    protected(BiosphaerenreservatZone, "Reserve B (Kernzone)", part(0.01)),
                    protected(Naturschutzgebiet, "NSG klein", part(0.02)),
                    protected(
                        BiosphaerenreservatZone,
                        "Reserve A (Pflegezone)",
                        part(0.05),
                    ),
                    protected(Biosphaerenreservat, "Reserve B", part(0.03)),
                    protected(Vogelschutzgebiet, "SPA", part(0.1)),
                    protected(Ffh, "FFH", part(0.1)),
                    protected(Naturschutzgebiet, "NSG groß", part(0.06)),
                    protected(Biosphaerenreservat, "Reserve A", part(0.08)),
                    protected(NationalesNaturmonument, "NNM", part(0.1)),
                    protected(Nationalpark, "NLP", part(0.1)),
                    // Beside the map area: not listed.
                    protected(
                        Naturschutzgebiet,
                        "NSG fern",
                        square(14.0, 52.0, 14.1, 52.1),
                    ),
                ],
                vec![],
            ),
        );
        let names: Vec<&str> = found
            .protected
            .iter()
            .map(|s| s.item.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "NLP",
                "NNM",
                "NSG groß",
                "NSG klein",
                "FFH",
                "SPA",
                "Reserve A",
                "Reserve A (Pflegezone)",
                "Reserve B",
                "Reserve B (Kernzone)",
                "LSG",
                "Naturpark",
            ]
        );
        assert!((found.protected[2].percent - 60.0).abs() <= 0.5);
        assert_eq!(found.protected[0].item.year, Some(2024));
        assert_eq!(hint(&found, hint_key::NATIONAL_PARK).len(), 1);
        assert_eq!(hint(&found, hint_key::NSG_PATHS).len(), 1);
        assert_eq!(hint(&found, hint_key::NATURA2000).len(), 1);
    }

    fn osm_protected(id: &str, g: MultiPolygon<f64>) -> OsmFinding {
        let mut f = finding(
            OsmFindingKind::ProtectedArea,
            id,
            "boundary=protected_area",
            g,
        );
        f.protection_title = Some("Geschützter Landschaftsbestandteil".into());
        f
    }

    #[test]
    fn an_osm_area_the_bfn_covers_is_dropped() {
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![],
                vec![
                    protected(
                        ProtectedKind::Naturschutzgebiet,
                        "NSG",
                        square(13.0, 52.0, 13.05, 52.1),
                    ),
                    protected(
                        ProtectedKind::Landschaftsschutzgebiet,
                        "LSG groß",
                        square(13.055, 51.0, 14.0, 53.0),
                    ),
                ],
                vec![
                    // The NSG again, slightly shifted: the two cover each other mostly.
                    osm_protected("way/1", square(13.001, 52.0, 13.051, 52.1)),
                ],
            ),
        );
        assert!(found.osm_protected.is_empty(), "{:?}", found.osm_protected);
    }

    /// The BfN merges large areas (LSG, Naturpark) that hold small ones it does not list, such
    /// as a Geschützter Landschaftsbestandteil. Those stay, and so does a large OSM area around
    /// a small BfN one: only footprints that mostly match are the same area.
    #[test]
    fn a_small_osm_area_inside_a_large_lsg_stays() {
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![],
                vec![
                    protected(
                        ProtectedKind::Landschaftsschutzgebiet,
                        "LSG groß",
                        square(13.055, 51.0, 14.0, 53.0),
                    ),
                    protected(
                        ProtectedKind::Naturschutzgebiet,
                        "NSG klein",
                        square(13.01, 52.01, 13.02, 52.02),
                    ),
                ],
                vec![
                    // A small area inside the large LSG.
                    osm_protected("way/2", square(13.06, 52.05, 13.07, 52.06)),
                    // A large area around the small NSG.
                    osm_protected("way/5", square(13.0, 52.0, 13.05, 52.05)),
                ],
            ),
        );
        let ids: Vec<&str> = found
            .osm_protected
            .iter()
            .map(|s| s.item.osm_id.as_str())
            .collect();
        assert_eq!(ids, ["way/5", "way/2"], "{:?}", found.osm_protected);
    }

    #[test]
    fn an_osm_area_beside_it_stays() {
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![],
                vec![protected(
                    ProtectedKind::Naturschutzgebiet,
                    "NSG",
                    square(13.0, 52.0, 13.03, 52.1),
                )],
                vec![
                    // Overlaps the NSG with 0.01 of its 0.04 width: a third of the smaller.
                    osm_protected("way/3", square(13.02, 52.0, 13.06, 52.1)),
                    // Not on the map: not listed.
                    osm_protected("way/4", square(13.5, 52.0, 13.6, 52.1)),
                ],
            ),
        );
        assert_eq!(found.osm_protected.len(), 1);
        let kept = &found.osm_protected[0];
        assert_eq!(kept.item.osm_id, "way/3");
        assert_eq!(kept.item.object, "boundary=protected_area");
        assert_eq!(
            kept.item.protection_title.as_deref(),
            Some("Geschützter Landschaftsbestandteil")
        );
        assert!((kept.percent - 40.0).abs() <= 0.5, "{kept:?}");
    }

    #[test]
    fn a_kreisfreie_stadt_is_its_own_nature_authority() {
        let lsg = || {
            vec![protected(
                ProtectedKind::Landschaftsschutzgebiet,
                "LSG",
                square(12.0, 51.0, 14.0, 53.0),
            )]
        };
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    brandenburg(),
                    unit(
                        AdminLevel::Kreis,
                        "Potsdam",
                        "Kreisfreie Stadt",
                        "12054",
                        square(12.9, 51.9, 13.2, 52.2),
                    ),
                ],
                lsg(),
                vec![],
            ),
        );
        let found = hint(&found, hint_key::NATURE_AUTHORITY);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].args,
            args(&[("kreis", "Potsdam"), ("kreisfrei", "yes")])
        );

        // A Landkreis with the larger share, a kreisfreie Stadt with the smaller one.
        let landkreis = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    brandenburg(),
                    unit(
                        AdminLevel::Kreis,
                        "Potsdam",
                        "Kreisfreie Stadt",
                        "12054",
                        square(12.9, 51.9, 13.02, 52.2),
                    ),
                    unit(
                        AdminLevel::Kreis,
                        "Potsdam-Mittelmark",
                        "Landkreis",
                        "12069",
                        square(13.02, 51.9, 13.2, 52.2),
                    ),
                ],
                lsg(),
                vec![],
            ),
        );
        let found = hint(&landkreis, hint_key::NATURE_AUTHORITY);
        assert_eq!(
            found[0].args,
            args(&[("kreis", "Potsdam-Mittelmark"), ("kreisfrei", "no")])
        );
        assert!(hint(&landkreis, hint_key::CITY_STATE).is_empty());

        // No protected area of a kind the nature authority looks after: no hint.
        let naturpark = notes(
            MapKind::Sprint,
            &inputs(
                vec![brandenburg()],
                vec![protected(
                    ProtectedKind::Naturpark,
                    "Naturpark",
                    square(12.0, 51.0, 14.0, 53.0),
                )],
                vec![],
            ),
        );
        assert!(hint(&naturpark, hint_key::NATURE_AUTHORITY).is_empty());
    }

    #[test]
    fn berlin_gets_the_city_state_hint() {
        let berlin = || square(12.9, 51.9, 13.2, 52.2);
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    unit(
                        AdminLevel::Gemeinde,
                        "Berlin",
                        "Stadt",
                        "11000000",
                        berlin(),
                    ),
                    unit(
                        AdminLevel::Kreis,
                        "Berlin",
                        "Kreisfreie Stadt",
                        "11000",
                        berlin(),
                    ),
                    unit(AdminLevel::Land, "Berlin", "Land", "11", berlin()),
                ],
                vec![protected(
                    ProtectedKind::Naturschutzgebiet,
                    "NSG",
                    square(13.0, 52.0, 13.05, 52.05),
                )],
                vec![],
            ),
        );
        let keys: Vec<&str> = found.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                hint_key::CITY_STATE,
                hint_key::NATURE_AUTHORITY,
                hint_key::NSG_PATHS,
                hint_key::ORDER_OFFICE,
                hint_key::OWNERS_UNKNOWN,
            ]
        );
        assert_eq!(
            hint(&found, hint_key::NATURE_AUTHORITY)[0].args,
            args(&[("kreis", "Berlin"), ("kreisfrei", "yes")])
        );
        let levels: Vec<AdminLevel> = found.admin.iter().map(|s| s.item.level).collect();
        assert_eq!(
            levels,
            [AdminLevel::Land, AdminLevel::Kreis, AdminLevel::Gemeinde]
        );
    }

    #[test]
    fn an_amt_is_named_in_the_order_office_hint() {
        let all = || square(12.9, 51.9, 13.2, 52.2);
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    unit(AdminLevel::Gemeinde, "Buckow", "Stadt", "12064061", all()),
                    unit(
                        AdminLevel::Verwaltungsgemeinschaft,
                        "Märkische Schweiz",
                        "Amt",
                        "12064",
                        all(),
                    ),
                    brandenburg(),
                ],
                vec![],
                vec![],
            ),
        );
        let office = hint(&found, hint_key::ORDER_OFFICE);
        assert_eq!(office.len(), 1);
        assert_eq!(
            office[0].args,
            args(&[("amt", "Amt Märkische Schweiz"), ("gemeinde", "Buckow")])
        );

        // An amtsfreie Gemeinde is its own Verwaltungsgemeinschaft in VG250: no Amt is named.
        let amtsfrei = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    unit(
                        AdminLevel::Gemeinde,
                        "Strausberg",
                        "Stadt",
                        "12064472",
                        all(),
                    ),
                    unit(
                        AdminLevel::Verwaltungsgemeinschaft,
                        "Strausberg",
                        "Amtsfreie Gemeinde",
                        "12064472",
                        all(),
                    ),
                ],
                vec![],
                vec![],
            ),
        );
        assert_eq!(
            hint(&amtsfrei, hint_key::ORDER_OFFICE)[0].args,
            args(&[("gemeinde", "Strausberg")])
        );
    }

    /// A map over an amtsfreie Stadt and a Gemeinde of an Amt (live 2026-12-30: Strausberg and
    /// Rehfelde, the keys as VG250 gives them): the Amt is named only for its own Gemeinde. The
    /// Regionalschlüssel of an Amt is the start of that of its Gemeinden.
    #[test]
    fn the_amt_of_another_gemeinde_is_not_the_order_office() {
        let found = |strausberg: MultiPolygon<f64>, rehfelde: MultiPolygon<f64>| {
            let keyed = |level, name: &str, kind: &str, ags: &str, ars: &str, g| AdminUnit {
                ars: ars.into(),
                ..unit(level, name, kind, ags, g)
            };
            notes(
                MapKind::Sprint,
                &inputs(
                    vec![
                        brandenburg(),
                        keyed(
                            AdminLevel::Gemeinde,
                            "Strausberg",
                            "Stadt",
                            "12064472",
                            "120640472472",
                            strausberg.clone(),
                        ),
                        keyed(
                            AdminLevel::Gemeinde,
                            "Rehfelde",
                            "Gemeinde",
                            "12064408",
                            "120645408408",
                            rehfelde.clone(),
                        ),
                        keyed(
                            AdminLevel::Verwaltungsgemeinschaft,
                            "Strausberg",
                            "Amtsfreie Gemeinde",
                            "--------",
                            "120640472",
                            strausberg,
                        ),
                        keyed(
                            AdminLevel::Verwaltungsgemeinschaft,
                            "Märkische Schweiz",
                            "Amt",
                            "--------",
                            "120645408",
                            rehfelde,
                        ),
                    ],
                    vec![],
                    vec![],
                ),
            )
        };
        // The map area spans 13.0 to 13.1: 70 % of it and the other 30 %.
        let west = || square(12.9, 51.9, 13.07, 52.2);
        let east = || square(13.07, 51.9, 13.2, 52.2);
        let mostly_strausberg = found(west(), east());
        assert_eq!(
            hint(&mostly_strausberg, hint_key::ORDER_OFFICE)[0].args,
            args(&[("gemeinde", "Strausberg")]),
            "the Amt of Rehfelde is not the office of Strausberg"
        );
        let mostly_rehfelde = found(east(), west());
        assert_eq!(
            hint(&mostly_rehfelde, hint_key::ORDER_OFFICE)[0].args,
            args(&[("amt", "Amt Märkische Schweiz"), ("gemeinde", "Rehfelde")])
        );
    }

    /// VG250 lists an amtsfreie Gemeinde and a kreisfreie Stadt in `vg250_vwg` too, under the
    /// name of the Gemeinde (live for Sanssouci: "Amtsfreie Gemeinde Potsdam"). That is no
    /// Verwaltungsgemeinschaft and is left out of the list.
    #[test]
    fn an_amtsfreie_gemeinde_is_no_verwaltungsgemeinschaft() {
        let all = || square(12.9, 51.9, 13.2, 52.2);
        let levels = |found: &PermitNotes| -> Vec<(AdminLevel, String)> {
            found
                .admin
                .iter()
                .map(|s| (s.item.level, s.item.name.clone()))
                .collect()
        };
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    brandenburg(),
                    unit(
                        AdminLevel::Kreis,
                        "Potsdam",
                        "Kreisfreie Stadt",
                        "12054",
                        all(),
                    ),
                    unit(
                        AdminLevel::Verwaltungsgemeinschaft,
                        "Potsdam",
                        "Amtsfreie Gemeinde",
                        "120540000",
                        all(),
                    ),
                    unit(AdminLevel::Gemeinde, "Potsdam", "Stadt", "12054000", all()),
                ],
                vec![],
                vec![],
            ),
        );
        assert_eq!(
            levels(&found),
            [
                (AdminLevel::Land, "Brandenburg".to_string()),
                (AdminLevel::Kreis, "Potsdam".to_string()),
                (AdminLevel::Gemeinde, "Potsdam".to_string()),
            ]
        );
        // A kind with "frei" alone is enough. The name of a Gemeinde on the map is not: the
        // entry of kind "Gemeinde" stays (fix round 1; see an_amt_named_after_its_gemeinde_stays).
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    unit(
                        AdminLevel::Verwaltungsgemeinschaft,
                        "Irgendwo",
                        "Verbandsfreie Gemeinde",
                        "1",
                        all(),
                    ),
                    unit(
                        AdminLevel::Verwaltungsgemeinschaft,
                        "Buckow",
                        "Gemeinde",
                        "2",
                        all(),
                    ),
                    unit(AdminLevel::Gemeinde, "Buckow", "Stadt", "3", all()),
                ],
                vec![],
                vec![],
            ),
        );
        assert_eq!(
            levels(&found),
            [
                (AdminLevel::Verwaltungsgemeinschaft, "Buckow".to_string()),
                (AdminLevel::Gemeinde, "Buckow".to_string())
            ]
        );
        // A real Amt stays.
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    unit(
                        AdminLevel::Verwaltungsgemeinschaft,
                        "Märkische Schweiz",
                        "Amt",
                        "12064",
                        all(),
                    ),
                    unit(AdminLevel::Gemeinde, "Buckow", "Stadt", "3", all()),
                ],
                vec![],
                vec![],
            ),
        );
        assert_eq!(found.admin.len(), 2);
    }

    /// An Amt can carry the name of one of its Gemeinden (live VG250 near Brück: the Amt Brück
    /// holds the Stadt Brück). It is a real Verwaltungsgemeinschaft and stays, and the order
    /// office is that of the Amt.
    #[test]
    fn an_amt_named_after_its_gemeinde_stays() {
        let all = || square(12.9, 51.9, 13.2, 52.2);
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![
                    brandenburg(),
                    unit(
                        AdminLevel::Verwaltungsgemeinschaft,
                        "Brück",
                        "Amt",
                        "120695",
                        all(),
                    ),
                    unit(AdminLevel::Gemeinde, "Brück", "Stadt", "12069052", all()),
                ],
                vec![],
                vec![],
            ),
        );
        let levels: Vec<(AdminLevel, &str, &str)> = found
            .admin
            .iter()
            .map(|s| (s.item.level, s.item.kind.as_str(), s.item.name.as_str()))
            .collect();
        assert_eq!(
            levels,
            [
                (AdminLevel::Land, "Land", "Brandenburg"),
                (AdminLevel::Verwaltungsgemeinschaft, "Amt", "Brück"),
                (AdminLevel::Gemeinde, "Stadt", "Brück"),
            ]
        );
        assert_eq!(
            hint(&found, hint_key::ORDER_OFFICE)[0].args,
            args(&[("amt", "Amt Brück"), ("gemeinde", "Brück")])
        );
    }

    #[test]
    fn unreachable_sources_are_recorded() {
        let found = notes(
            MapKind::Schoolyard,
            &Inputs {
                national: true,
                admin: SourceInput::Unreachable {
                    reason: "HTTP 503".into(),
                },
                protected: SourceInput::NotRead,
                osm: read(vec![]),
                regional: Vec::new(),
            },
        );
        assert!(found.admin.is_empty() && found.protected.is_empty());
        let keys: Vec<&str> = found.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(keys, [hint_key::OWNERS_UNKNOWN]);
        assert_eq!(
            found.sources,
            [
                SourceStatus {
                    id: "vg250".into(),
                    state: "unreachable".into(),
                    fetched: None,
                    reason: Some("HTTP 503".into()),
                    credit: None,
                },
                SourceStatus {
                    id: "bfn".into(),
                    state: "not-read".into(),
                    fetched: None,
                    reason: None,
                    credit: None,
                },
                SourceStatus {
                    id: "osm".into(),
                    state: "read".into(),
                    fetched: Some(FETCHED),
                    reason: None,
                    credit: Some("© OpenStreetMap contributors, ODbL".into()),
                },
            ]
        );

        let read_all = notes(MapKind::Sprint, &inputs(vec![], vec![], vec![]));
        let credits: Vec<&str> = read_all
            .sources
            .iter()
            .map(|s| s.credit.as_deref().unwrap())
            .collect();
        assert!(
            credits[0].starts_with("© BKG (2026) dl-de/by-2-0"),
            "{}",
            credits[0]
        );
        assert!(credits[1].starts_with("© Bundesamt für Naturschutz (BfN) (2026)"));
        assert!(credits[1].ends_with("Nicht für Planungszwecke geeignet."));
    }

    #[test]
    fn operators_are_grouped_by_name() {
        let on_map = || square(13.01, 52.01, 13.02, 52.02);
        let with = |id: &str, object: &str, operator: Option<&str>, owner: Option<&str>| {
            let mut f = finding(OsmFindingKind::Operated, id, object, on_map());
            f.operator = operator.map(str::to_string);
            f.owner = owner.map(str::to_string);
            f
        };
        let osm = vec![
            with("way/1", "leisure=park", Some("Grünflächenamt"), None),
            with(
                "way/2",
                "leisure=pitch",
                Some("Grünflächenamt"),
                Some("Stadt X"),
            ),
            with("way/3", "leisure=park", Some("Grünflächenamt"), None),
            with("way/4", "amenity=school", None, Some("Stadt X")),
            with(
                "way/5",
                "landuse=cemetery",
                Some("Kirchengemeinde"),
                Some("Kirchengemeinde"),
            ),
            // Not on the map.
            {
                let mut f = with("way/6", "leisure=park", Some("Fernpark gGmbH"), None);
                f.geometry = square(13.5, 52.0, 13.6, 52.1);
                f
            },
        ];
        let sprint = notes(MapKind::Sprint, &inputs(vec![], vec![], osm.clone()));
        assert_eq!(
            sprint.operators,
            [
                OperatorEntry {
                    name: "Grünflächenamt".into(),
                    roles: vec![OperatorRole::Operator],
                    objects: vec!["leisure=park".into(), "leisure=pitch".into()],
                },
                OperatorEntry {
                    name: "Kirchengemeinde".into(),
                    roles: vec![OperatorRole::Operator, OperatorRole::Owner],
                    objects: vec!["landuse=cemetery".into()],
                },
                OperatorEntry {
                    name: "Stadt X".into(),
                    roles: vec![OperatorRole::Owner],
                    objects: vec!["amenity=school".into(), "leisure=pitch".into()],
                },
            ]
        );
        let park = hint(&sprint, hint_key::PARK_OPERATOR);
        assert_eq!(park.len(), 1);
        assert_eq!(park[0].args, args(&[("operator", "Grünflächenamt")]));
        // A school on the map is named on every kind of map (ADR 0127).
        for map in [
            &sprint,
            &notes(MapKind::Schoolyard, &inputs(vec![], vec![], osm)),
        ] {
            let school = hint(map, hint_key::SCHOOL_OPERATOR);
            assert_eq!(school.len(), 1);
            assert_eq!(school[0].args, args(&[("operator", "Stadt X")]));
        }
        // Protected OSM areas are not operators.
        assert!(sprint.osm_protected.is_empty());
    }

    #[test]
    fn degenerate_geometries_do_not_break_the_notes() {
        let c = |x, y| Coord { x, y };
        let broken = MultiPolygon::new(vec![
            // Two corners only.
            Polygon::new(LineString::new(vec![c(13.0, 52.0), c(13.1, 52.1)]), vec![]),
            // Not a number.
            Polygon::new(
                LineString::new(vec![
                    c(13.0, 52.0),
                    c(f64::NAN, 52.0),
                    c(13.1, 52.1),
                    c(13.0, 52.0),
                ]),
                vec![],
            ),
            // All corners in one place. (A line in degrees is not one in UTM.)
            Polygon::new(
                LineString::new(vec![
                    c(13.05, 52.05),
                    c(13.05, 52.05),
                    c(13.05, 52.05),
                    c(13.05, 52.05),
                ]),
                vec![],
            ),
        ]);
        let found = notes(
            MapKind::Sprint,
            &inputs(
                vec![unit(
                    AdminLevel::Gemeinde,
                    "Kaputt",
                    "Gemeinde",
                    "1",
                    broken.clone(),
                )],
                vec![protected(
                    ProtectedKind::Naturschutzgebiet,
                    "Kaputt",
                    broken,
                )],
                vec![],
            ),
        );
        assert!(found.admin.is_empty() && found.protected.is_empty());
    }

    #[test]
    fn the_site_link_stays_apart_from_the_legal_link() {
        let mut ffh = protected(ProtectedKind::Ffh, "FFH", square(13.0, 52.0, 13.05, 52.1));
        ffh.site_link = Some("https://natura2000.example/DE1".into());
        let found = notes(MapKind::Sprint, &inputs(vec![], vec![ffh], vec![]));
        let entry = &found.protected[0].item;
        assert_eq!(entry.legal_link, None);
        assert_eq!(
            entry.site_link.as_deref(),
            Some("https://natura2000.example/DE1")
        );
    }

    #[test]
    fn notes_round_trip_through_json() {
        let mut nsg = protected(
            ProtectedKind::Naturschutzgebiet,
            "NSG",
            square(13.0, 52.0, 13.05, 52.1),
        );
        nsg.legal_date = NaiveDate::from_ymd_opt(1966, 8, 1);
        nsg.legal_title = Some("Verordnung".into());
        nsg.legal_link = Some("https://example.org/vo".into());
        nsg.site_link = Some("https://natura2000.example/DE1".into());
        let mut park = finding(
            OsmFindingKind::Operated,
            "way/9",
            "leisure=park",
            square(13.01, 52.01, 13.02, 52.02),
        );
        park.operator = Some("Grünflächenamt".into());
        let found = notes(
            MapKind::Schoolyard,
            &Inputs {
                national: true,
                admin: read(vec![
                    brandenburg(),
                    unit(
                        AdminLevel::Gemeinde,
                        "Buckow",
                        "Stadt",
                        "12064061",
                        square(12.9, 51.9, 13.2, 52.2),
                    ),
                ]),
                protected: read(vec![nsg]),
                osm: SourceInput::Unreachable {
                    reason: "no extract".into(),
                },
                regional: Vec::new(),
            },
        );
        assert_eq!(found.schema, SCHEMA);
        assert_eq!(found.created, FETCHED);
        let json = serde_json::to_string_pretty(&found).unwrap();
        let back: PermitNotes = serde_json::from_str(&json).unwrap();
        assert_eq!(back, found);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["schema"], 1);
        assert_eq!(value["map_kind"], "schoolyard");
        assert_eq!(value["protected"][0]["item"]["kind"], "naturschutzgebiet");
        assert_eq!(value["protected"][0]["item"]["legal_date"], "1966-08-01");
        assert_eq!(value["admin"][0]["item"]["level"], "land");
        assert_eq!(value["sources"][2]["state"], "unreachable");
        // Nothing of a geometry is written.
        assert!(!json.contains("coordinates") && !json.contains("geometry"));
    }

    // The regional part (ADR 0120).

    use crate::permits::regional::{RegionalSource, Words};
    use freemapper_adapter_api::permits::{
        AdminUnitLevel, FindingKind, PermitFinding, PermitSection, ProtectedObjectKind,
    };

    fn regional_source(key: &str, section: PermitSection) -> RegionalSource {
        RegionalSource {
            key: key.into(),
            label: Words {
                en: "Portal".into(),
                de: "Portal".into(),
            },
            what: Words {
                en: key.into(),
                de: key.into(),
            },
            credit: "dl-de/zero-2-0".into(),
            note: None,
            sampled: false,
            gaps: None,
            sections: vec![section],
            offices: None,
            country: None,
        }
    }

    fn regional(key: &str, section: PermitSection, findings: Vec<PermitFinding>) -> RegionalInput {
        RegionalInput {
            adapter: "city".into(),
            source: regional_source(key, section),
            findings: read(findings),
        }
    }

    fn area(kind: FindingKind, g: MultiPolygon<f64>) -> PermitFinding {
        PermitFinding {
            kind,
            geometry: geo_types::Geometry::MultiPolygon(g),
        }
    }

    fn point(kind: FindingKind, lon: f64, lat: f64) -> PermitFinding {
        PermitFinding {
            kind,
            geometry: geo_types::Geometry::MultiPoint(geo_types::MultiPoint(vec![
                geo_types::Point::new(lon, lat),
            ])),
        }
    }

    fn district(name: &str, g: MultiPolygon<f64>) -> PermitFinding {
        area(FindingKind::District { name: name.into() }, g)
    }

    /// A city state over the whole map: Land, Kreis and Gemeinde with the AGS of Berlin.
    fn city_state() -> Vec<AdminUnit> {
        let all = || square(12.9, 51.9, 13.2, 52.2);
        vec![
            unit(AdminLevel::Land, "Berlin", "Land", "11", all()),
            unit(
                AdminLevel::Kreis,
                "Berlin",
                "Kreisfreie Stadt",
                "11000",
                all(),
            ),
            unit(AdminLevel::Gemeinde, "Berlin", "Stadt", "11000000", all()),
        ]
    }

    fn with_regional(admin: Vec<AdminUnit>, regional: Vec<RegionalInput>) -> Inputs {
        Inputs {
            national: true,
            regional,
            ..inputs(admin, vec![], vec![])
        }
    }

    fn keys(notes: &PermitNotes) -> Vec<&str> {
        notes.hints.iter().map(|h| h.key.as_str()).collect()
    }

    fn near(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() < 1.0
    }

    /// A map in Germany that reaches over the border also has the findings of the neighbouring
    /// country. They stay in their sections and bring no German hint: the German authorities
    /// are not in charge of them.
    #[test]
    fn findings_of_another_country_bring_no_german_hint() {
        let tree = FindingKind::ProtectedObject {
            kind: ProtectedObjectKind::NaturalMonument,
            name: Some("Eik".into()),
            citation: None,
        };
        let monument = FindingKind::Monument {
            kind: "Rijksmonument".into(),
            link: None,
        };
        let sources = |country: Option<&str>| {
            let of = |mut input: RegionalInput| {
                input.source.country = country.map(str::to_string);
                input
            };
            vec![
                of(regional(
                    "natuur",
                    PermitSection::ProtectedObjects,
                    vec![point(tree.clone(), 13.08, 52.05)],
                )),
                of(regional(
                    "monumenten",
                    PermitSection::Monuments,
                    vec![area(monument.clone(), square(13.0, 52.0, 13.001, 52.001))],
                )),
            ]
        };
        let german = [
            hint_key::NATURE_OBJECT_LOWER_AUTHORITY,
            hint_key::MONUMENT_LOWER_AUTHORITY,
        ];
        let home = notes(
            MapKind::Sprint,
            &with_regional(vec![brandenburg()], sources(None)),
        );
        for key in german {
            assert!(keys(&home).contains(&key), "{key}: {:?}", keys(&home));
        }
        let abroad = notes(
            MapKind::Sprint,
            &with_regional(vec![brandenburg()], sources(Some("nl"))),
        );
        for key in german {
            assert!(!keys(&abroad).contains(&key), "{key}: {:?}", keys(&abroad));
        }
        let part = &abroad.regional[0];
        assert_eq!(part.protected_objects.as_ref().unwrap().len(), 1);
        assert_eq!(part.monuments.as_ref().unwrap().total, 1);
    }

    /// Monuments outside the city states point to the lower monument authority, named like the
    /// nature authority, with the Gemeinde where the state makes it the authority (ADR 0144).
    #[test]
    fn monuments_outside_the_city_states_name_the_lower_authority() {
        let admin = vec![
            brandenburg(),
            unit(
                AdminLevel::Kreis,
                "Potsdam-Mittelmark",
                "Landkreis",
                "12069",
                square(12.9, 51.9, 13.2, 52.2),
            ),
            unit(
                AdminLevel::Gemeinde,
                "Werder (Havel)",
                "Stadt",
                "120690304304",
                square(12.9, 51.9, 13.2, 52.2),
            ),
        ];
        let monuments = |kinds: &[&str]| {
            vec![regional(
                "baudenkmale",
                PermitSection::Monuments,
                kinds
                    .iter()
                    .map(|kind| {
                        area(
                            FindingKind::Monument {
                                kind: (*kind).into(),
                                link: None,
                            },
                            square(13.0, 52.0, 13.001, 52.001),
                        )
                    })
                    .collect(),
            )]
        };
        let found = notes(
            MapKind::Forest,
            &with_regional(admin.clone(), monuments(&["Baudenkmal", "Gartendenkmal"])),
        );
        let lower = hint(&found, hint_key::MONUMENT_LOWER_AUTHORITY);
        assert_eq!(lower.len(), 1, "{:?}", found.hints);
        assert_eq!(
            lower[0].args,
            args(&[
                ("kreis", "Potsdam-Mittelmark"),
                ("kreisfrei", "no"),
                ("gemeinde", "Werder (Havel)"),
            ])
        );
        // No monument on the map: no hint.
        let none = notes(MapKind::Forest, &with_regional(admin, monuments(&[])));
        assert!(hint(&none, hint_key::MONUMENT_LOWER_AUTHORITY).is_empty());
    }

    /// A monument source with gaps that names no monument still brings the hint, saying that
    /// the data cannot tell (ADR 0144).
    #[test]
    fn a_monument_source_with_gaps_and_no_monument_still_names_the_authority() {
        let admin = vec![unit(
            AdminLevel::Kreis,
            "Potsdam",
            "Kreisfreie Stadt",
            "12054",
            square(12.9, 51.9, 13.2, 52.2),
        )];
        let mut source = regional("baudenkmale", PermitSection::Monuments, vec![]);
        source.source.gaps = Some(Words {
            en: "Potsdam keeps its own list".into(),
            de: "Potsdam führt die Liste selbst".into(),
        });
        let found = notes(MapKind::Sprint, &with_regional(admin, vec![source]));
        assert_eq!(
            hint(&found, hint_key::MONUMENT_LOWER_AUTHORITY)[0].args,
            args(&[("kreis", "Potsdam"), ("kreisfrei", "yes"), ("known", "no")])
        );
    }

    /// Outside the city states the protected objects of a state name the lower nature
    /// authority, biotopes bring a hint of their own, and the areas of one kind and name are one
    /// entry with their summed share (ADR 0146).
    #[test]
    fn biotopes_and_natural_monuments_outside_the_city_states() {
        let admin = vec![unit(
            AdminLevel::Kreis,
            "Märkisch-Oderland",
            "Landkreis",
            "12064",
            square(12.9, 51.9, 13.2, 52.2),
        )];
        let biotope = |name: &str| FindingKind::ProtectedObject {
            kind: ProtectedObjectKind::Biotope,
            name: Some(name.into()),
            citation: None,
        };
        let objects = vec![
            area(biotope("Kleingewässer"), square(13.0, 52.0, 13.01, 52.1)),
            area(biotope("Kleingewässer"), square(13.01, 52.0, 13.02, 52.1)),
            area(biotope("Trockenrasen"), square(13.02, 52.0, 13.025, 52.1)),
            point(
                FindingKind::ProtectedObject {
                    kind: ProtectedObjectKind::NaturalMonument,
                    name: Some("Stieleiche".into()),
                    citation: None,
                },
                13.05,
                52.05,
            ),
        ];
        let found = notes(
            MapKind::Forest,
            &with_regional(
                admin,
                vec![regional("natur", PermitSection::ProtectedObjects, objects)],
            ),
        );
        let entries = found.regional[0].protected_objects.as_ref().unwrap();
        let kinds: Vec<(ProtectedObjectKind, Option<&str>, usize)> = entries
            .iter()
            .map(|o| (o.kind, o.name.as_deref(), o.count))
            .collect();
        assert_eq!(
            kinds,
            [
                (ProtectedObjectKind::NaturalMonument, Some("Stieleiche"), 1),
                (ProtectedObjectKind::Biotope, Some("Kleingewässer"), 2),
                (ProtectedObjectKind::Biotope, Some("Trockenrasen"), 1),
            ]
        );
        assert!(near(entries[1].percent.unwrap(), 20.0), "{entries:?}");
        assert_eq!(
            hint(&found, hint_key::BIOTOPE)[0].args,
            args(&[("names", "Kleingewässer, Trockenrasen")])
        );
        assert_eq!(
            hint(&found, hint_key::NATURE_OBJECT_LOWER_AUTHORITY)[0].args,
            args(&[("kreis", "Märkisch-Oderland"), ("kreisfrei", "no")])
        );
    }

    /// Baden-Württemberg calls its kreisfreie Städte Stadtkreis; they are their own authority.
    #[test]
    fn a_stadtkreis_is_kreisfrei() {
        let admin = vec![unit(
            AdminLevel::Kreis,
            "Heidelberg",
            "Stadtkreis",
            "08221",
            square(12.9, 51.9, 13.2, 52.2),
        )];
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                admin,
                vec![regional(
                    "denkmale",
                    PermitSection::Monuments,
                    vec![area(
                        FindingKind::Monument {
                            kind: "Kulturdenkmal".into(),
                            link: None,
                        },
                        square(13.0, 52.0, 13.001, 52.001),
                    )],
                )],
            ),
        );
        assert_eq!(
            hint(&found, hint_key::MONUMENT_LOWER_AUTHORITY)[0].args,
            args(&[("kreis", "Heidelberg"), ("kreisfrei", "yes")])
        );
    }

    /// A map area on the border of two municipalities of one county: each municipality has its
    /// share, and the county and the region, found once per municipality, are summed (ADR 0181).
    #[test]
    fn admin_units_of_a_straddling_area_are_summed_level_by_level() {
        use freemapper_adapter_api::permits::AdminUnitLevel;
        let unit = |level, name: &str, code: &str, g| {
            area(
                FindingKind::AdminUnit {
                    level,
                    name: name.into(),
                    code: code.into(),
                },
                g,
            )
        };
        let west = || square(12.9, 51.9, 13.07, 52.2);
        let east = || square(13.07, 51.9, 13.2, 52.2);
        let found: Vec<PermitFinding> = [
            (west(), "0001012", "gmina A"),
            (east(), "0001022", "gmina B"),
        ]
        .into_iter()
        .flat_map(|(g, code, name)| {
            [
                unit(AdminUnitLevel::Municipality, name, code, g.clone()),
                unit(AdminUnitLevel::County, "powiat X", "0001", g.clone()),
                unit(AdminUnitLevel::Region, "wojewodztwo Y", "00", g),
            ]
        })
        .collect();
        let notes = notes(
            MapKind::Sprint,
            &with_regional(
                city_state(),
                vec![regional("granice", PermitSection::AdminUnits, found)],
            ),
        );
        let units: Vec<(AdminUnitLevel, &str, f64)> = notes.regional[0]
            .admin_units
            .as_ref()
            .unwrap()
            .iter()
            .map(|s| (s.item.level, s.item.name.as_str(), s.percent))
            .collect();
        assert_eq!(units.len(), 4, "{units:?}");
        assert_eq!(
            (units[0].0, units[0].1),
            (AdminUnitLevel::Region, "wojewodztwo Y")
        );
        assert!(near(units[0].2, 100.0), "{units:?}");
        assert_eq!(
            (units[1].0, units[1].1),
            (AdminUnitLevel::County, "powiat X")
        );
        assert!(near(units[1].2, 100.0), "{units:?}");
        assert_eq!(units[2].1, "gmina A");
        assert!(near(units[2].2, 70.0), "{units:?}");
        assert_eq!(units[3].1, "gmina B");
        assert!(near(units[3].2, 30.0), "{units:?}");
        let value = serde_json::to_value(&notes).unwrap();
        assert_eq!(value["regional"][0]["admin_units"][0]["item"]["code"], "00");
        assert_eq!(
            value["regional"][0]["admin_units"][3]["item"]["level"],
            "municipality"
        );
    }

    /// Two sources fill one section and one of them does not answer: what the other found stays
    /// in the notes and feeds the hints (ADR 0120, addendum). A section none of whose sources was
    /// read is left to the text, which says so.
    #[test]
    fn a_section_keeps_the_findings_of_the_source_that_was_read() {
        let tree = FindingKind::ProtectedObject {
            kind: ProtectedObjectKind::NaturalMonument,
            name: Some("Platane".into()),
            citation: None,
        };
        let down = |key: &str, section: PermitSection| RegionalInput {
            findings: SourceInput::Unreachable {
                reason: "timed out".into(),
            },
            ..regional(key, section, vec![])
        };
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![brandenburg()],
                vec![
                    regional(
                        "schutz",
                        PermitSection::ProtectedObjects,
                        vec![point(tree, 13.08, 52.05)],
                    ),
                    down("wald", PermitSection::ProtectedObjects),
                    down("denkmale", PermitSection::Monuments),
                ],
            ),
        );
        let part = &found.regional[0];
        let objects = part.protected_objects.as_ref().expect("the section stays");
        assert_eq!(objects.len(), 1);
        assert_eq!(objects[0].name.as_deref(), Some("Platane"));
        assert_eq!(part.monuments, None, "no source of the monuments was read");
        let states: Vec<(&str, &str)> = part
            .sources
            .iter()
            .map(|s| (s.source.key.as_str(), s.status.state.as_str()))
            .collect();
        assert_eq!(
            states,
            [
                ("schutz", "read"),
                ("wald", "unreachable"),
                ("denkmale", "unreachable")
            ]
        );
        // The tree still brings the hint on the nature authority.
        assert!(
            keys(&found).contains(&hint_key::NATURE_OBJECT_LOWER_AUTHORITY),
            "{:?}",
            keys(&found)
        );
    }

    #[test]
    fn bezirk_shares_and_the_bezirksamt_hints() {
        let monument = FindingKind::Monument {
            kind: "Baudenkmal".into(),
            link: None,
        };
        let tree = FindingKind::ProtectedObject {
            kind: ProtectedObjectKind::NaturalMonument,
            name: Some("Platane".into()),
            citation: None,
        };
        let sources = |districts: SourceInput<PermitFinding>| {
            vec![
                RegionalInput {
                    findings: districts,
                    ..regional("bezirke", PermitSection::Districts, vec![])
                },
                regional(
                    "denkmale",
                    PermitSection::Monuments,
                    vec![area(monument.clone(), square(13.01, 52.01, 13.02, 52.02))],
                ),
                regional(
                    "schutz",
                    PermitSection::ProtectedObjects,
                    vec![point(tree.clone(), 13.08, 52.05)],
                ),
            ]
        };
        let districts = read(vec![
            district("West", square(12.9, 51.9, 13.07, 52.2)),
            district("Ost", square(13.07, 51.9, 13.2, 52.2)),
            district("Fern", square(13.5, 51.9, 13.6, 52.2)),
        ]);
        let found = notes(
            MapKind::Sprint,
            &with_regional(city_state(), sources(districts)),
        );
        let part = &found.regional[0];
        assert_eq!(part.adapter, "city");
        let shares: Vec<(&str, f64)> = part
            .districts
            .as_ref()
            .unwrap()
            .iter()
            .map(|s| (s.item.name.as_str(), s.percent))
            .collect();
        assert_eq!(shares.len(), 2, "{shares:?}");
        assert!(
            shares[0].0 == "West" && near(shares[0].1, 70.0),
            "{shares:?}"
        );
        assert!(
            shares[1].0 == "Ost" && near(shares[1].1, 30.0),
            "{shares:?}"
        );
        assert_eq!(
            keys(&found),
            [
                hint_key::DISTRICT_OFFICE,
                hint_key::DISTRICT_OFFICE,
                hint_key::MONUMENT_AUTHORITY,
                hint_key::NATURE_OBJECT_AUTHORITY,
                hint_key::OWNERS_UNKNOWN,
            ],
            "the Bezirke take the place of the city-state and Gemeinde hints"
        );
        let district_args: Vec<&str> = found
            .hints
            .iter()
            .filter_map(|h| h.args.get("district").map(String::as_str))
            .collect();
        assert_eq!(district_args, ["West", "Ost", "West", "Ost"]);

        // Without the Bezirke the hints of step 1 come back, and the section drops.
        let down = SourceInput::Unreachable {
            reason: "HTTP 503".into(),
        };
        let found = notes(MapKind::Sprint, &with_regional(city_state(), sources(down)));
        assert_eq!(found.regional[0].districts, None);
        assert_eq!(
            keys(&found),
            [
                hint_key::CITY_STATE,
                hint_key::ORDER_OFFICE,
                hint_key::OWNERS_UNKNOWN,
            ]
        );
        assert!(found.regional[0].monuments.is_some());
        assert_eq!(found.regional[0].sources[0].status.state, "unreachable");
        assert_eq!(found.regional[0].sources[1].status.state, "read");
        assert_eq!(
            found.regional[0].sources[1].status.credit.as_deref(),
            Some("dl-de/zero-2-0")
        );

        // Hamburg, or any city state without a regional source, keeps the general hint.
        let found = notes(MapKind::Sprint, &with_regional(city_state(), vec![]));
        assert!(found.regional.is_empty());
        assert_eq!(keys(&found)[0], hint_key::CITY_STATE);
    }

    /// The parts of a park are one entry with the sum of their shares (review finding 1).
    #[test]
    fn the_parts_of_a_park_are_summed() {
        let park = || FindingKind::GreenSpace {
            name: "Viktoriapark".into(),
            district: Some("West".into()),
            dedication: Some("gewidmet".into()),
        };
        let parts = vec![
            // 10 % and 9 % of the map.
            area(park(), square(13.0, 52.0, 13.01, 52.1)),
            area(park(), square(13.01, 52.0, 13.019, 52.1)),
        ];
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![regional("gruen", PermitSection::GreenSpaces, parts)],
            ),
        );
        let entries = &found.regional[0].green_spaces.as_ref().unwrap().entries;
        let shares: Vec<(&str, f64)> = entries
            .iter()
            .map(|s| (s.item.name.as_str(), s.percent))
            .collect();
        assert_eq!(shares.len(), 1, "{shares:?}");
        assert!(
            shares[0].0 == "Viktoriapark" && (shares[0].1 - 19.0).abs() < 0.3,
            "{shares:?}"
        );
    }

    fn forest_unit(office: &str, unit: &str, g: MultiPolygon<f64>) -> PermitFinding {
        area(
            FindingKind::ForestUnit {
                administration: "Landesforst".into(),
                office: office.into(),
                unit: Some(unit.into()),
            },
            g,
        )
    }

    fn state_forest(office: &str, g: MultiPolygon<f64>) -> PermitFinding {
        area(
            FindingKind::StateForest {
                owner: "Bundesland Nordrhein-Westfalen".into(),
                office: Some(office.into()),
            },
            g,
        )
    }

    /// Forest units are summed per office and unit, by share; a forest map gets the hint of
    /// each office that is more than an edge, with its units, and the hint on the owner's
    /// consent (ADR 0124).
    #[test]
    fn forest_units_are_summed_and_name_their_office_on_a_forest_map() {
        let units = || {
            regional(
                "reviere",
                PermitSection::ForestUnits,
                vec![
                    // 30 % and 20 % of the map in one Revier, 49.8 % in another of the same
                    // office, 0.2 % of another office at the east edge.
                    forest_unit(
                        "Oberförsterei A",
                        "Revier Nord",
                        square(12.9, 51.9, 13.03, 52.2),
                    ),
                    forest_unit(
                        "Oberförsterei A",
                        "Revier Nord",
                        square(13.03, 51.9, 13.05, 52.2),
                    ),
                    forest_unit(
                        "Oberförsterei A",
                        "Revier Süd",
                        square(13.05, 51.9, 13.0998, 52.2),
                    ),
                    forest_unit(
                        "Oberförsterei B",
                        "Revier Rand",
                        square(13.0998, 51.9, 13.2, 52.2),
                    ),
                ],
            )
        };
        let found = notes(MapKind::Forest, &with_regional(vec![], vec![units()]));
        let shares: Vec<(&str, Option<&str>, f64, bool)> = found.regional[0]
            .forest_units
            .as_ref()
            .unwrap()
            .iter()
            .map(|s| {
                (
                    s.item.office.as_str(),
                    s.item.unit.as_deref(),
                    s.percent,
                    s.at_edge,
                )
            })
            .collect();
        assert_eq!(shares.len(), 3, "{shares:?}");
        assert!(
            shares[0].0 == "Oberförsterei A"
                && shares[0].1 == Some("Revier Nord")
                && near(shares[0].2, 50.0),
            "{shares:?}"
        );
        assert!(
            shares[1].1 == Some("Revier Süd") && near(shares[1].2, 49.8),
            "{shares:?}"
        );
        assert!(
            shares[2].0 == "Oberförsterei B" && shares[2].3,
            "{shares:?}"
        );
        assert_eq!(
            found.regional[0].forest_units.as_ref().unwrap()[0]
                .item
                .administration,
            "Landesforst"
        );

        let offices: Vec<&Hint> = found
            .hints
            .iter()
            .filter(|h| h.key == hint_key::FOREST_OFFICE)
            .collect();
        assert_eq!(offices.len(), 1, "{:?}", found.hints);
        assert_eq!(offices[0].args["office"], "Oberförsterei A");
        assert_eq!(offices[0].args["administration"], "Landesforst");
        assert_eq!(offices[0].args["units"], "Revier Nord, Revier Süd");
        let owner = found
            .hints
            .iter()
            .find(|h| h.key == hint_key::FOREST_OWNER)
            .expect("the owner's consent");
        assert_eq!(owner.args.get("office").map(String::as_str), Some("known"));

        // A sprint map without forest gets neither the section nor the hints: a Revier also
        // covers towns (ADR 0127).
        let found = notes(MapKind::Sprint, &with_regional(vec![], vec![units()]));
        assert_eq!(found.regional[0].forest_units, None);
        assert!(
            !keys(&found)
                .iter()
                .any(|k| [hint_key::FOREST_OFFICE, hint_key::FOREST_OWNER].contains(k)),
            "{:?}",
            found.hints
        );
        // A wood on the sprint map, however small, brings both.
        let wood = finding(
            OsmFindingKind::Forest,
            "way/7",
            "natural=wood",
            square(13.05, 52.05, 13.051, 52.051),
        );
        let inputs = Inputs {
            osm: read(vec![wood]),
            ..with_regional(vec![], vec![units()])
        };
        let found = notes(MapKind::Sprint, &inputs);
        assert!(found.regional[0].forest_units.is_some());
        assert!(
            keys(&found).contains(&hint_key::FOREST_OFFICE),
            "{:?}",
            found.hints
        );
        // Without OSM it cannot be told, and the notes rather say too much.
        let inputs = Inputs {
            osm: SourceInput::NotRead,
            ..with_regional(vec![], vec![units()])
        };
        let found = notes(MapKind::Schoolyard, &inputs);
        assert!(found.regional[0].forest_units.is_some());
        assert!(
            keys(&found).contains(&hint_key::FOREST_OWNER),
            "{:?}",
            found.hints
        );
    }

    /// A forest map without forest units, in a state without such a source or with the source
    /// down, gets the general hint on the owner's consent that says the office is not named.
    #[test]
    fn a_forest_map_without_forest_units_gets_the_general_forest_hint() {
        for regional_inputs in [
            vec![],
            vec![RegionalInput {
                findings: SourceInput::Unreachable {
                    reason: "HTTP 503".into(),
                },
                ..regional("reviere", PermitSection::ForestUnits, vec![])
            }],
        ] {
            let found = notes(MapKind::Forest, &with_regional(vec![], regional_inputs));
            assert!(!keys(&found).contains(&hint_key::FOREST_OFFICE));
            let owner = found
                .hints
                .iter()
                .find(|h| h.key == hint_key::FOREST_OWNER)
                .expect("the owner's consent");
            assert_eq!(
                owner.args.get("office").map(String::as_str),
                Some("unknown")
            );
        }
        let found = notes(MapKind::Schoolyard, &with_regional(vec![], vec![]));
        assert!(!keys(&found).contains(&hint_key::FOREST_OWNER));
    }

    /// State forest is summed per owner and office and named in a hint on every map kind; the
    /// owners hint then speaks of the rest of the map.
    #[test]
    fn state_forest_is_summed_and_named() {
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![regional(
                    "staatswald",
                    PermitSection::StateForest,
                    vec![
                        // 10 % and 9 %.
                        state_forest("Regionalforstamt X", square(13.0, 52.0, 13.01, 52.1)),
                        state_forest("Regionalforstamt X", square(13.01, 52.0, 13.019, 52.1)),
                    ],
                )],
            ),
        );
        let entries = found.regional[0].state_forest.as_ref().unwrap();
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(entries[0].item.owner, "Bundesland Nordrhein-Westfalen");
        assert_eq!(
            entries[0].item.office.as_deref(),
            Some("Regionalforstamt X")
        );
        assert!((entries[0].percent - 19.0).abs() < 0.3, "{entries:?}");
        let hint = found
            .hints
            .iter()
            .find(|h| h.key == hint_key::STATE_FOREST)
            .expect("the state forest hint");
        assert_eq!(hint.args["owner"], "Bundesland Nordrhein-Westfalen");
        assert_eq!(hint.args["office"], "Regionalforstamt X");
        let unknown = found
            .hints
            .iter()
            .find(|h| h.key == hint_key::OWNERS_UNKNOWN)
            .unwrap();
        assert_eq!(unknown.args.get("rest").map(String::as_str), Some("yes"));
    }

    /// Hamburg's Bezirke name the Bezirksamt with Hamburg's words, and its monuments the
    /// central Denkmalschutzamt in one hint (ADR 0129).
    #[test]
    fn hamburgs_bezirke_name_hamburgs_offices() {
        let mut bezirke = regional(
            "bezirke",
            PermitSection::Districts,
            vec![district("Altona", square(12.9, 51.9, 13.2, 52.2))],
        );
        bezirke.source.offices = Some(DistrictOffices::Hamburg);
        let monuments = regional(
            "denkmale",
            PermitSection::Monuments,
            vec![
                point(
                    FindingKind::Monument {
                        kind: "Gartendenkmal".into(),
                        link: None,
                    },
                    13.05,
                    52.05,
                ),
                point(
                    FindingKind::Monument {
                        kind: "Baudenkmal".into(),
                        link: None,
                    },
                    13.06,
                    52.06,
                ),
            ],
        );
        let found = notes(
            MapKind::Sprint,
            &with_regional(city_state(), vec![bezirke, monuments]),
        );
        let office = found
            .hints
            .iter()
            .find(|h| h.key == hint_key::DISTRICT_OFFICE)
            .unwrap();
        assert_eq!(office.args["offices"], "hamburg");
        assert_eq!(office.args["district"], "Altona");
        let monuments: Vec<&Hint> = found
            .hints
            .iter()
            .filter(|h| h.key == hint_key::MONUMENT_AUTHORITY)
            .collect();
        assert_eq!(monuments.len(), 1, "{:?}", found.hints);
        assert_eq!(monuments[0].args, args(&[("offices", "hamburg")]));
    }

    /// Water protection zones are summed per area and zone and each gets a hint that says
    /// whether it is an inner zone (ADR 0129).
    #[test]
    fn water_protection_zones_are_named_with_their_zone() {
        let zone = |name: &str, zone: &str| FindingKind::WaterProtection {
            name: Some(name.into()),
            zone: Some(zone.into()),
            citation: None,
            authority: None,
        };
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![regional(
                    "wsg",
                    PermitSection::WaterProtection,
                    vec![
                        // 10 % and 9 % of zone III, 5 % of zone II.
                        area(
                            zone("Baursberg", "Schutzzone III"),
                            square(13.0, 52.0, 13.01, 52.1),
                        ),
                        area(
                            zone("Baursberg", "Schutzzone III"),
                            square(13.01, 52.0, 13.019, 52.1),
                        ),
                        area(
                            zone("Baursberg", "Schutzzone II"),
                            square(13.019, 52.0, 13.024, 52.1),
                        ),
                    ],
                )],
            ),
        );
        let entries = found.regional[0].water_protection.as_ref().unwrap();
        assert_eq!(entries.len(), 2, "{entries:?}");
        assert_eq!(entries[0].item.zone.as_deref(), Some("Schutzzone III"));
        assert!((entries[0].percent - 19.0).abs() < 0.3, "{entries:?}");
        let inner: Vec<(&str, &str)> = found
            .hints
            .iter()
            .filter(|h| h.key == hint_key::WATER_PROTECTION)
            .map(|h| (h.args["zone"].as_str(), h.args["inner"].as_str()))
            .collect();
        assert_eq!(inner, [("Schutzzone III", "no"), ("Schutzzone II", "yes")]);
    }

    /// A water protection area whose data name the authority in charge carries it into its
    /// hint (ADR 0143).
    #[test]
    fn a_water_authority_goes_into_the_hint() {
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![regional(
                    "wsg",
                    PermitSection::WaterProtection,
                    vec![area(
                        FindingKind::WaterProtection {
                            name: Some("Ditzingen".into()),
                            zone: Some("Zone IIIB".into()),
                            citation: None,
                            authority: Some("Landratsamt Ludwigsburg".into()),
                        },
                        square(13.0, 52.0, 13.01, 52.1),
                    )],
                )],
            ),
        );
        let entries = found.regional[0].water_protection.as_ref().unwrap();
        assert_eq!(
            entries[0].item.authority.as_deref(),
            Some("Landratsamt Ludwigsburg")
        );
        let hint = found
            .hints
            .iter()
            .find(|h| h.key == hint_key::WATER_PROTECTION)
            .unwrap();
        assert_eq!(hint.args["authority"], "Landratsamt Ludwigsburg");
    }

    /// Forest functions are summed per kind and name; each kind gets one hint with the names.
    #[test]
    fn forest_functions_get_one_hint_per_kind() {
        let function = |kind, name: &str| FindingKind::ForestFunction {
            kind,
            name: Some(name.into()),
        };
        let found = notes(
            MapKind::Forest,
            &with_regional(
                vec![],
                vec![regional(
                    "wald",
                    PermitSection::ForestFunctions,
                    vec![
                        area(
                            function(ForestFunctionKind::Recreation, "von hoher Bedeutung"),
                            square(13.0, 52.0, 13.05, 52.1),
                        ),
                        // 20 % and 10 %: the larger first.
                        area(
                            function(ForestFunctionKind::Protected, "Die Reit"),
                            square(13.05, 52.0, 13.07, 52.1),
                        ),
                        area(
                            function(ForestFunctionKind::Protected, "Heuckenlock"),
                            square(13.07, 52.0, 13.08, 52.1),
                        ),
                    ],
                )],
            ),
        );
        assert_eq!(
            found.regional[0].forest_functions.as_ref().unwrap().len(),
            3
        );
        let hints: Vec<(&str, &str)> = found
            .hints
            .iter()
            .filter(|h| h.key == hint_key::FOREST_FUNCTION)
            .map(|h| (h.args["kind"].as_str(), h.args["names"].as_str()))
            .collect();
        assert_eq!(
            hints,
            [
                ("recreation", "von hoher Bedeutung"),
                ("protected", "Die Reit, Heuckenlock")
            ]
        );
    }

    fn road(id: &str, reference: &str, line: &[(f64, f64)]) -> OsmFinding {
        OsmFinding {
            road_ref: Some(reference.into()),
            line: line.iter().map(|&(x, y)| Coord { x, y }).collect(),
            ..finding(
                OsmFindingKind::Road,
                id,
                "highway=primary",
                MultiPolygon::new(vec![]),
            )
        }
    }

    /// A classified road crossing the map gets its class entry and hint, with its refs once
    /// and sorted; a road beside the map gets none (ADR 0133).
    #[test]
    fn classified_roads_through_the_map_area() {
        let osm = vec![
            road("way/1", "B 1", &[(12.9, 52.05), (13.2, 52.05)]),
            road("way/2", "B 1;L 30", &[(13.05, 51.9), (13.05, 52.2)]),
            road("way/3", "K 7", &[(13.3, 52.0), (13.4, 52.1)]),
        ];
        let found = notes(MapKind::Sprint, &inputs(vec![], vec![], osm));
        assert_eq!(
            found.roads,
            [
                RoadEntry {
                    class: RoadClass::Bundesstrasse,
                    refs: vec!["B 1".into()],
                },
                RoadEntry {
                    class: RoadClass::Landesstrasse,
                    refs: vec!["L 30".into()],
                },
            ]
        );
        let hints: Vec<(&str, &str)> = found
            .hints
            .iter()
            .filter(|h| h.key == hint_key::ROAD_CLASS)
            .map(|h| (h.args["class"].as_str(), h.args["refs"].as_str()))
            .collect();
        assert_eq!(hints, [("bundesstrasse", "B 1"), ("landesstrasse", "L 30")]);
        // Roads are no OSM areas: no protected area, no operator.
        assert!(found.osm_protected.is_empty() && found.operators.is_empty());
    }

    /// A Bezirk that comes as two features is one entry with the sum of both (review finding 9).
    #[test]
    fn a_bezirk_in_two_features_is_summed() {
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                city_state(),
                vec![regional(
                    "bezirke",
                    PermitSection::Districts,
                    vec![
                        // 30 % and 20 % of the map.
                        district("West", square(12.9, 51.9, 13.03, 52.2)),
                        district("West", square(13.03, 51.9, 13.05, 52.2)),
                        district("Ost", square(13.05, 51.9, 13.2, 52.2)),
                    ],
                )],
            ),
        );
        let shares: Vec<(&str, f64)> = found.regional[0]
            .districts
            .as_ref()
            .unwrap()
            .iter()
            .map(|s| (s.item.name.as_str(), s.percent))
            .collect();
        assert_eq!(shares.len(), 2, "{shares:?}");
        assert!(
            shares[0].0 == "West" && (shares[0].1 - 50.0).abs() < 0.5,
            "{shares:?}"
        );
        assert!(
            shares[1].0 == "Ost" && (shares[1].1 - 50.0).abs() < 0.5,
            "{shares:?}"
        );
    }

    /// The authority hints name the Bezirke that are more than an edge, as the Bezirksamt hint
    /// does; an object that lies only in edge Bezirke names those (review finding 6).
    #[test]
    fn authority_hints_skip_edge_bezirke_unless_the_object_lies_only_there() {
        let monument = FindingKind::Monument {
            kind: "Baudenkmal".into(),
            link: None,
        };
        let pond = FindingKind::ProtectedObject {
            kind: ProtectedObjectKind::ProtectedLandscapePart,
            name: Some("Pfuhl".into()),
            citation: None,
        };
        // West 70 %, Ost about 30 %, Rand 0.2 % of the map at its east side.
        let bezirke = || {
            regional(
                "bezirke",
                PermitSection::Districts,
                vec![
                    district("West", square(12.9, 51.9, 13.07, 52.2)),
                    district("Ost", square(13.07, 51.9, 13.0998, 52.2)),
                    district("Rand", square(13.0998, 51.9, 13.2, 52.2)),
                ],
            )
        };
        let hints = |objects: Vec<PermitFinding>, objects_too: Vec<PermitFinding>| {
            let found = notes(
                MapKind::Sprint,
                &with_regional(
                    city_state(),
                    vec![
                        bezirke(),
                        regional("denkmale", PermitSection::Monuments, objects),
                        regional("schutz", PermitSection::ProtectedObjects, objects_too),
                    ],
                ),
            );
            let of = |key: &str| -> Vec<String> {
                hint(&found, key)
                    .iter()
                    .map(|h| h.args["district"].clone())
                    .collect()
            };
            (
                of(hint_key::DISTRICT_OFFICE),
                of(hint_key::MONUMENT_AUTHORITY),
                of(hint_key::NATURE_OBJECT_AUTHORITY),
            )
        };
        // Both objects cross from Ost into Rand: only Ost is named.
        let (offices, monuments, nature) = hints(
            vec![area(monument.clone(), square(13.09, 52.05, 13.1, 52.06))],
            vec![area(pond.clone(), square(13.09, 52.07, 13.1, 52.08))],
        );
        assert_eq!(
            offices,
            ["West", "Ost"],
            "an edge Bezirk has no office hint"
        );
        assert_eq!(monuments, ["Ost"]);
        assert_eq!(nature, ["Ost"]);
        // Both objects lie only in Rand: Rand is named, the edge Bezirk it is.
        let (offices, monuments, nature) = hints(
            vec![area(monument, square(13.0999, 52.05, 13.1, 52.06))],
            vec![area(pond, square(13.0999, 52.07, 13.1, 52.08))],
        );
        assert_eq!(offices, ["West", "Ost"]);
        assert_eq!(monuments, ["Rand"]);
        assert_eq!(nature, ["Rand"]);
    }

    #[test]
    fn owner_shares_are_one_line_per_owner() {
        let owner = |name: &str| FindingKind::OwnerShare {
            owner: Some(name.into()),
        };
        let parcels = vec![
            area(owner("Land Berlin"), square(13.0, 52.0, 13.02, 52.1)),
            area(owner("Land Berlin"), square(13.02, 52.0, 13.05, 52.1)),
            area(
                owner("Bundesrepublik Deutschland"),
                square(13.09, 52.0, 13.1, 52.1),
            ),
            // Off the map.
            area(owner("Land Berlin"), square(13.5, 52.0, 13.6, 52.1)),
        ];
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![regional("liegenschaften", PermitSection::Owners, parcels)],
            ),
        );
        let owners: Vec<(&str, f64)> = found.regional[0]
            .owners
            .as_ref()
            .unwrap()
            .iter()
            .map(|s| (s.item.owner.as_deref().unwrap(), s.percent))
            .collect();
        assert_eq!(owners.len(), 2, "{owners:?}");
        assert!(
            owners[0].0 == "Land Berlin" && near(owners[0].1, 50.0),
            "{owners:?}"
        );
        assert!(
            owners[1].0 == "Bundesrepublik Deutschland" && near(owners[1].1, 10.0),
            "{owners:?}"
        );
        let shares = hint(&found, hint_key::OWNER_SHARE);
        assert_eq!(shares.len(), 2);
        assert_eq!(shares[0].args["owner"], "Land Berlin");
        assert_eq!(shares[0].args["percent"], format!("{:.1}", owners[0].1));
        assert_eq!(
            hint(&found, hint_key::OWNERS_UNKNOWN)[0].args,
            args(&[("rest", "yes")])
        );
        // The notes name no parcel.
        let json = serde_json::to_string(&found).unwrap();
        assert!(!json.contains("coordinates"), "{json}");
    }

    /// The owners a source does not name are summed into one entry without a name, and their
    /// hint carries no name either (review finding 8).
    #[test]
    fn unnamed_owners_are_one_entry_without_a_name() {
        let parcels = vec![
            area(
                FindingKind::OwnerShare {
                    owner: Some("Land Berlin".into()),
                },
                square(13.0, 52.0, 13.05, 52.1),
            ),
            area(
                FindingKind::OwnerShare { owner: None },
                square(13.05, 52.0, 13.07, 52.1),
            ),
            area(
                FindingKind::OwnerShare { owner: None },
                square(13.07, 52.0, 13.08, 52.1),
            ),
        ];
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![regional("liegenschaften", PermitSection::Owners, parcels)],
            ),
        );
        let owners: Vec<(Option<&str>, f64)> = found.regional[0]
            .owners
            .as_ref()
            .unwrap()
            .iter()
            .map(|s| (s.item.owner.as_deref(), s.percent))
            .collect();
        assert_eq!(owners.len(), 2, "{owners:?}");
        assert!(
            owners[0].0 == Some("Land Berlin") && near(owners[0].1, 50.0),
            "{owners:?}"
        );
        assert!(
            owners[1].0.is_none() && near(owners[1].1, 30.0),
            "{owners:?}"
        );
        let shares = hint(&found, hint_key::OWNER_SHARE);
        assert_eq!(shares.len(), 2);
        assert_eq!(shares[0].args["owner"], "Land Berlin");
        assert_eq!(
            shares[1].args,
            args(&[
                ("unnamed", "yes"),
                ("percent", &format!("{:.1}", owners[1].1))
            ])
        );
    }

    #[test]
    fn monuments_are_counted_and_links_capped_at_20() {
        let monument = |kind: &str, link: Option<String>| FindingKind::Monument {
            kind: kind.into(),
            link,
        };
        let on_map = || square(13.01, 52.01, 13.02, 52.02);
        let mut found_list: Vec<PermitFinding> = (0..25)
            .map(|i| {
                area(
                    monument("Baudenkmal", Some(format!("https://list.example/{i:02}"))),
                    on_map(),
                )
            })
            .collect();
        found_list.push(area(
            monument("Gartendenkmal", Some("https://list.example/garden".into())),
            on_map(),
        ));
        found_list.push(area(monument("Ensemble", None), on_map()));
        found_list.push(point(monument("Ensemble", None), 13.05, 52.05));
        // Off the map.
        found_list.push(area(
            monument("Baudenkmal", Some("https://list.example/far".into())),
            square(13.5, 52.0, 13.6, 52.1),
        ));
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![regional("denkmale", PermitSection::Monuments, found_list)],
            ),
        );
        let monuments = found.regional[0].monuments.as_ref().unwrap();
        assert_eq!(monuments.total, 28);
        let groups: Vec<(&str, usize, usize)> = monuments
            .groups
            .iter()
            .map(|g| (g.kind.as_str(), g.count, g.links.len()))
            .collect();
        assert_eq!(
            groups,
            [
                ("Baudenkmal", 25, 19),
                ("Ensemble", 2, 0),
                ("Gartendenkmal", 1, 1)
            ]
        );
        let links: usize = monuments.groups.iter().map(|g| g.links.len()).sum();
        assert_eq!(links, MAX_MONUMENT_LINKS);
        assert_eq!(monuments.links_left, 6);
        assert!(
            !monuments.groups[0]
                .links
                .contains(&"https://list.example/far".to_string())
        );
        // No district is known, so the hint of the monument authority names none.
        assert!(hint(&found, hint_key::MONUMENT_AUTHORITY).is_empty());
    }

    #[test]
    fn a_naturdenkmal_point_inside_counts_and_outside_not() {
        let tree = |name: &str| FindingKind::ProtectedObject {
            kind: ProtectedObjectKind::NaturalMonument,
            name: Some(name.into()),
            citation: Some("VO vom 20.05.2021".into()),
        };
        let objects = vec![
            point(tree("Platane"), 13.05, 52.05),
            point(tree("Platane"), 13.06, 52.05),
            point(tree("Eiche"), 13.5, 52.05),
            area(
                FindingKind::ProtectedObject {
                    kind: ProtectedObjectKind::ProtectedLandscapePart,
                    name: Some("Pfuhl".into()),
                    citation: None,
                },
                square(13.09, 52.0, 13.11, 52.1),
            ),
        ];
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![
                    regional(
                        "bezirke",
                        PermitSection::Districts,
                        vec![district("Mitte", square(12.9, 51.9, 13.2, 52.2))],
                    ),
                    regional("schutz", PermitSection::ProtectedObjects, objects),
                ],
            ),
        );
        let objects = found.regional[0].protected_objects.as_ref().unwrap();
        assert_eq!(objects.len(), 2, "{objects:?}");
        assert_eq!(objects[0].kind, ProtectedObjectKind::NaturalMonument);
        assert_eq!(objects[0].name.as_deref(), Some("Platane"));
        assert_eq!((objects[0].count, objects[0].percent), (2, None));
        assert_eq!(objects[1].kind, ProtectedObjectKind::ProtectedLandscapePart);
        assert!(near(objects[1].percent.unwrap(), 10.0), "{objects:?}");
        assert_eq!(
            hint(&found, hint_key::NATURE_OBJECT_AUTHORITY)[0].args,
            args(&[("district", "Mitte")])
        );

        // Only a point outside: nothing on the map, and no hint.
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                vec![],
                vec![
                    regional(
                        "bezirke",
                        PermitSection::Districts,
                        vec![district("Mitte", square(12.9, 51.9, 13.2, 52.2))],
                    ),
                    regional(
                        "schutz",
                        PermitSection::ProtectedObjects,
                        vec![point(tree("Eiche"), 13.5, 52.05)],
                    ),
                ],
            ),
        );
        assert_eq!(found.regional[0].protected_objects, Some(vec![]));
        assert!(hint(&found, hint_key::NATURE_OBJECT_AUTHORITY).is_empty());
    }

    /// `permits.json` as step 1 wrote it, without the regional part, still reads; notes without
    /// a regional part are written as before.
    #[test]
    fn an_old_permits_json_still_reads() {
        let old = r#"{
            "schema": 1,
            "created": "2026-11-13",
            "map_kind": "sprint",
            "area_m2": 1032000.0,
            "admin": [{"item": {"level": "land", "name": "Brandenburg", "kind": "Land", "ags": "12"}, "percent": 100.0, "at_edge": false}],
            "protected": [],
            "osm_protected": [],
            "operators": [],
            "hints": [{"key": "permits-hint-owners-unknown", "args": {}}],
            "sources": [{"id": "vg250", "state": "read", "fetched": "2026-11-13", "reason": null, "credit": "© BKG"}]
        }"#;
        let notes: PermitNotes = serde_json::from_str(old).unwrap();
        assert!(notes.regional.is_empty());
        assert_eq!(notes.schema, SCHEMA);
        let written = serde_json::to_value(&notes).unwrap();
        assert!(written.get("regional").is_none());
        assert_eq!(
            written,
            serde_json::from_str::<serde_json::Value>(old).unwrap()
        );
    }

    #[test]
    fn regional_notes_round_trip_through_json() {
        let found = notes(
            MapKind::Sprint,
            &with_regional(
                city_state(),
                vec![regional(
                    "bezirke",
                    PermitSection::Districts,
                    vec![district("Mitte", square(12.9, 51.9, 13.2, 52.2))],
                )],
            ),
        );
        let json = serde_json::to_string_pretty(&found).unwrap();
        let back: PermitNotes = serde_json::from_str(&json).unwrap();
        assert_eq!(back, found);
        assert_eq!(found.schema, 1);
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            value["regional"][0]["districts"][0]["item"]["name"],
            "Mitte"
        );
        // A section no source fills is not written.
        assert!(value["regional"][0].get("monuments").is_none());
        assert!(!json.contains("coordinates"));
    }

    // Notes of a region without the German national sources (Poland, ADR 0175).

    /// What a Polish map area gets from the GDOŚ and the PRG and from OSM: the German national
    /// sources are not asked.
    fn polish(osm: Vec<OsmFinding>, regional: Vec<RegionalInput>) -> Inputs {
        Inputs {
            national: false,
            admin: SourceInput::NotRead,
            protected: SourceInput::NotRead,
            osm: read(osm),
            regional,
        }
    }

    fn polish_forest_unit(g: MultiPolygon<f64>) -> PermitFinding {
        area(
            FindingKind::ForestUnit {
                administration: "Regionalna Dyrekcja Lasów Państwowych w Warszawie".into(),
                office: "Nadleśnictwo Chojnów".into(),
                unit: None,
            },
            g,
        )
    }

    fn polish_object(kind: ProtectedObjectKind, name: &str, g: MultiPolygon<f64>) -> PermitFinding {
        area(
            FindingKind::ProtectedObject {
                kind,
                name: Some(name.into()),
                citation: None,
            },
            g,
        )
    }

    /// The notes of a Polish map area name neither VG250 nor the BfN, and none of their
    /// German units, authorities or roads; the protected areas and the forest district come
    /// from the regional sources, with hints that assume no Kreis or Gemeinde.
    #[test]
    fn a_polish_map_area_gets_notes_without_the_german_national_sources() {
        let regional = vec![
            regional(
                "gdos",
                PermitSection::ProtectedObjects,
                vec![polish_object(
                    ProtectedObjectKind::NationalPark,
                    "Kampinoski Park Narodowy",
                    square(12.9, 51.9, 13.2, 52.2),
                )],
            ),
            regional(
                "prg",
                PermitSection::ForestUnits,
                vec![polish_forest_unit(square(12.9, 51.9, 13.2, 52.2))],
            ),
        ];
        // OSM would give a classified road and a protected area too: both are German notions
        // here and stay out.
        let osm = vec![
            road("way/1", "B 1", &[(12.9, 52.05), (13.2, 52.05)]),
            finding(
                OsmFindingKind::ProtectedArea,
                "relation/2",
                "boundary=protected_area",
                square(12.9, 51.9, 13.2, 52.2),
            ),
        ];
        let found = notes(MapKind::Forest, &polish(osm, regional));
        assert_eq!(
            found
                .sources
                .iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>(),
            ["osm"]
        );
        assert!(found.admin.is_empty() && found.protected.is_empty());
        assert!(found.osm_protected.is_empty() && found.roads.is_empty());
        let json = serde_json::to_string(&found).unwrap();
        assert!(!json.contains("vg250") && !json.contains("bfn"), "{json}");
        assert_eq!(
            keys(&found),
            [
                hint_key::PROTECTED_AREAS_PL,
                hint_key::FOREST_OFFICE,
                hint_key::FOREST_OWNER_PL,
            ],
            "{:?}",
            found.hints
        );
        assert_eq!(
            hint(&found, hint_key::FOREST_OWNER_PL)[0].args,
            args(&[("office", "known")])
        );
        let objects = found.regional[0].protected_objects.as_ref().unwrap();
        assert_eq!(objects[0].kind, ProtectedObjectKind::NationalPark);
        assert!(objects[0].percent.is_some_and(|p| p > 99.0));
        // The notes read back from their JSON are the same.
        let back: PermitNotes =
            serde_json::from_str(&serde_json::to_string(&found).unwrap()).unwrap();
        assert_eq!(back, found);
    }

    /// The forest-office hint of a Polish map names the units of the district when the source
    /// gives them and carries no `units` argument when it gives none.
    #[test]
    fn the_polish_forest_office_hint_names_units_only_when_there_are_some() {
        let with_unit = |unit: Option<&str>| {
            let finding = area(
                FindingKind::ForestUnit {
                    administration: "Regionalna Dyrekcja Lasów Państwowych w Warszawie".into(),
                    office: "Nadleśnictwo Chojnów".into(),
                    unit: unit.map(str::to_string),
                },
                square(12.9, 51.9, 13.2, 52.2),
            );
            let regional = vec![regional("prg", PermitSection::ForestUnits, vec![finding])];
            notes(MapKind::Forest, &polish(vec![], regional))
        };
        let named = with_unit(Some("Obręb Północ"));
        assert_eq!(
            hint(&named, hint_key::FOREST_OFFICE)[0].args["units"],
            "Obręb Północ"
        );
        let bare = with_unit(None);
        assert!(
            !hint(&bare, hint_key::FOREST_OFFICE)[0]
                .args
                .contains_key("units")
        );
    }

    /// Without a forest district the general hint says the owner is to be found out apart; a
    /// map without forest gets no forest hint; no object, no protected-areas hint.
    #[test]
    fn a_polish_map_area_without_findings_gets_only_what_applies() {
        let found = notes(MapKind::Forest, &polish(vec![], vec![]));
        assert_eq!(keys(&found), [hint_key::FOREST_OWNER_PL]);
        assert_eq!(
            hint(&found, hint_key::FOREST_OWNER_PL)[0].args,
            args(&[("office", "unknown")])
        );
        let park = regional(
            "gdos",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                ProtectedObjectKind::NaturalMonumentPl,
                "Wojtek",
                square(13.0, 52.0, 13.001, 52.001),
            )],
        );
        // A town without forest: OSM read, no forest object on the map.
        let found = notes(MapKind::Sprint, &polish(vec![], vec![park]));
        assert_eq!(
            keys(&found),
            [hint_key::PROTECTED_AREAS_PL, hint_key::GMINA_NATURE_PL]
        );
    }

    /// The municipalities of the register as a regional source (ADR 0181).
    fn municipality(name: &str, code: &str, g: MultiPolygon<f64>) -> PermitFinding {
        area(
            FindingKind::AdminUnit {
                level: freemapper_adapter_api::permits::AdminUnitLevel::Municipality,
                name: name.into(),
                code: code.into(),
            },
            g,
        )
    }

    /// A natural monument, an ecological site, a nature and landscape complex and a
    /// documentation site are established by the council of the gmina: the hint names the gmina
    /// of the map, and the hints for roads and for land of the gmina follow (ADR 0183).
    #[test]
    fn polish_hints_name_the_gmina_where_it_is_the_body_to_ask() {
        let granice =
            |units: Vec<PermitFinding>| regional("prg-granice", PermitSection::AdminUnits, units);
        let objects = |kind| {
            regional(
                "gdos",
                PermitSection::ProtectedObjects,
                vec![polish_object(
                    kind,
                    "Wojtek",
                    square(13.0, 52.0, 13.001, 52.001),
                )],
            )
        };
        let whole = || square(12.9, 51.9, 13.2, 52.2);
        for kind in [
            ProtectedObjectKind::NaturalMonumentPl,
            ProtectedObjectKind::EcologicalSite,
            ProtectedObjectKind::LandscapeComplex,
            ProtectedObjectKind::DocumentationSite,
        ] {
            let found = notes(
                MapKind::Sprint,
                &polish(
                    vec![],
                    vec![
                        objects(kind),
                        granice(vec![municipality(
                            "gmina miejska Słubice",
                            "0805053",
                            whole(),
                        )]),
                    ],
                ),
            );
            assert_eq!(
                keys(&found),
                [
                    hint_key::PROTECTED_AREAS_PL,
                    hint_key::GMINA_NATURE_PL,
                    hint_key::GMINA_ROADS_PL,
                    hint_key::GMINA_LAND_PL,
                ],
                "{kind:?}"
            );
            for key in [
                hint_key::GMINA_NATURE_PL,
                hint_key::GMINA_ROADS_PL,
                hint_key::GMINA_LAND_PL,
            ] {
                assert_eq!(
                    hint(&found, key)[0].args,
                    args(&[
                        ("gmina", "gmina miejska Słubice"),
                        ("shares", "100.0"),
                        ("count", "1"),
                    ]),
                    "{kind:?} {key}"
                );
            }
        }

        // Two gminas: by share, and one that lies only at the edge is left out.
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![],
                vec![granice(vec![
                    municipality("gmina B", "0001022", square(13.07, 51.9, 13.2, 52.2)),
                    municipality("gmina A", "0001012", square(12.9, 51.9, 13.07, 52.2)),
                    municipality("gmina C", "0001032", square(13.0998, 51.9, 13.2, 52.2)),
                ])],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::GMINA_ROADS_PL, hint_key::GMINA_LAND_PL]
        );
        assert_eq!(
            hint(&found, hint_key::GMINA_ROADS_PL)[0].args,
            args(&[
                ("gmina", "gmina A, gmina B"),
                ("shares", "70.0,30.0"),
                ("count", "2"),
            ])
        );
        // Where every gmina lies only at the edge, they all stay.
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![],
                vec![granice(vec![
                    municipality("gmina C", "0001032", square(13.0998, 51.9, 13.2, 52.2)),
                    municipality("gmina D", "0001042", square(12.9, 51.9, 13.0004, 52.2)),
                ])],
            ),
        );
        assert_eq!(
            hint(&found, hint_key::GMINA_ROADS_PL)[0].args,
            args(&[
                ("gmina", "gmina D, gmina C"),
                ("shares", "0.4,0.2"),
                ("count", "2"),
            ])
        );
    }

    /// Every gmina of the map area is named, none left out and none counted away (ADR 0193):
    /// 0, 1, 2 and 12 gminas, by share descending, equal shares by name; a gmina named twice by
    /// two parts of the adapter once.
    #[test]
    fn polish_gmina_hints_name_every_gmina_by_share_then_name() {
        let gmina_args = |units: Vec<PermitFinding>| {
            let found = notes(
                MapKind::Sprint,
                &polish(
                    vec![],
                    vec![regional("prg-granice", PermitSection::AdminUnits, units)],
                ),
            );
            hint(&found, hint_key::GMINA_ROADS_PL)
                .first()
                .map(|h| h.args.clone())
        };
        // None known: no hint, no args.
        assert_eq!(gmina_args(vec![]), None);
        // Equal shares: by name, whatever the order of the findings.
        let halves = gmina_args(vec![
            municipality("gmina Z", "0001022", square(13.05, 51.9, 13.2, 52.2)),
            municipality("gmina M", "0001012", square(12.9, 51.9, 13.05, 52.2)),
        ])
        .unwrap();
        assert_eq!(halves["gmina"], "gmina M, gmina Z");
        assert_eq!(halves["shares"], "50.0,50.0");
        assert_eq!(halves["count"], "2");
        // Twelve strips of growing width, the widest named last: they come widest first.
        let total: f64 = (1..=12).map(f64::from).sum();
        let mut x = 13.0;
        let strips: Vec<PermitFinding> = (1..=12)
            .map(|i| {
                let width = 0.1 * f64::from(i) / total;
                let g = square(x, 51.9, x + width, 52.2);
                x += width;
                municipality(&format!("gmina {i:02}"), &format!("00010{i:02}"), g)
            })
            .collect();
        let many = gmina_args(strips).unwrap();
        let expected: Vec<String> = (1..=12).rev().map(|i| format!("gmina {i:02}")).collect();
        assert_eq!(many["gmina"], expected.join(", "));
        assert_eq!(many["count"], "12");
        assert!(!many.contains_key("more"));
        let shares: Vec<f64> = many["shares"]
            .split(',')
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(shares.len(), 12);
        assert!(shares.windows(2).all(|w| w[0] > w[1]), "{shares:?}");
        assert!(
            (shares.iter().sum::<f64>() - 100.0).abs() < 0.6,
            "{shares:?}"
        );
        assert_eq!(shares[0], 15.4);
        assert_eq!(shares[11], 1.3);
    }

    /// Only what applies: a national park has no gmina hint, and without the municipalities of
    /// the register the hints about roads and land stay out while the nature hint names no gmina.
    #[test]
    fn polish_gmina_hints_only_where_the_data_supports_them() {
        let park = |kind| {
            regional(
                "gdos",
                PermitSection::ProtectedObjects,
                vec![polish_object(
                    kind,
                    "Park",
                    square(13.0, 52.0, 13.001, 52.001),
                )],
            )
        };
        let found = notes(
            MapKind::Sprint,
            &polish(vec![], vec![park(ProtectedObjectKind::NationalPark)]),
        );
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_PL]);
        let found = notes(
            MapKind::Sprint,
            &polish(vec![], vec![park(ProtectedObjectKind::NaturalMonumentPl)]),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PROTECTED_AREAS_PL, hint_key::GMINA_NATURE_PL]
        );
        assert!(hint(&found, hint_key::GMINA_NATURE_PL)[0].args.is_empty());
        // Municipalities that were not read: no hint at all.
        let found = notes(MapKind::Sprint, &polish(vec![], vec![]));
        assert!(keys(&found).is_empty(), "{:?}", found.hints);
        // A German map area gets none of them.
        let found = notes(MapKind::Sprint, &inputs(city_state(), vec![], vec![]));
        assert!(!keys(&found).contains(&hint_key::GMINA_ROADS_PL));
    }

    /// The German path is as before: all three sources, the German hints, the roads.
    #[test]
    fn a_german_map_area_keeps_its_three_sources_and_hints() {
        let found = notes(MapKind::Sprint, &inputs(city_state(), vec![], vec![]));
        assert_eq!(
            found
                .sources
                .iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>(),
            ["vg250", "bfn", "osm"]
        );
        assert!(keys(&found).contains(&hint_key::CITY_STATE));
        assert!(keys(&found).contains(&hint_key::OWNERS_UNKNOWN));
        assert!(!keys(&found).contains(&hint_key::PROTECTED_AREAS_PL));
    }
    // The monuments of history (ADR 0191).

    fn history_part(
        id: &str,
        name: Option<&str>,
        geometry: geo_types::Geometry<f64>,
    ) -> PermitFinding {
        PermitFinding {
            kind: FindingKind::RegisterHistory {
                id: id.into(),
                name: name.map(String::from),
            },
            geometry,
        }
    }

    fn rectangle(
        min_lon: f64,
        min_lat: f64,
        max_lon: f64,
        max_lat: f64,
    ) -> geo_types::Geometry<f64> {
        geo_types::Geometry::Polygon(square(min_lon, min_lat, max_lon, max_lat).0.remove(0))
    }

    fn path(positions: &[(f64, f64)]) -> geo_types::Geometry<f64> {
        geo_types::Geometry::LineString(LineString::from(positions.to_vec()))
    }

    fn dot(lon: f64, lat: f64) -> geo_types::Geometry<f64> {
        geo_types::Geometry::Point(geo_types::Point::new(lon, lat))
    }

    /// Inside the map area (13.0-13.1 E, 52.0-52.1 N) and outside it.
    fn inside() -> geo_types::Geometry<f64> {
        rectangle(13.04, 52.04, 13.06, 52.06)
    }

    fn outside() -> geo_types::Geometry<f64> {
        rectangle(13.2, 52.2, 13.21, 52.21)
    }

    fn history_notes(findings: Vec<PermitFinding>) -> PermitNotes {
        let source = regional("pomniki", PermitSection::HistoryRegister, findings);
        poland(vec![source])
    }

    /// The inputs of a region without the German national sources, as Poland's.
    fn poland(regional: Vec<RegionalInput>) -> PermitNotes {
        let inputs = Inputs {
            national: false,
            ..with_regional(vec![], regional)
        };
        notes(MapKind::Sprint, &inputs)
    }

    fn counted(register: &RegisterMonuments) -> (usize, Vec<(&str, usize)>, usize) {
        (
            register.total,
            register
                .names
                .iter()
                .map(|n| (n.name.as_str(), n.count))
                .collect(),
            register.left,
        )
    }

    /// Every kind of shape is in the area when it touches the map and nearby when it does not;
    /// an edge that only touches an area, a corner that touches a point or a line counts as on
    /// the map for the point and the line (their border counts), not for the area.
    #[test]
    fn monuments_of_history_are_in_the_area_or_nearby_by_their_shape() {
        let found = history_notes(vec![
            history_part("area-in", Some("Fläche innen"), inside()),
            history_part("area-out", Some("Fläche außen"), outside()),
            // Shares only an edge with the map: no overlap.
            history_part(
                "area-edge",
                Some("Fläche am Rand"),
                rectangle(13.1, 52.0, 13.2, 52.1),
            ),
            history_part(
                "line-in",
                Some("Linie quer"),
                path(&[(12.9, 52.05), (13.2, 52.05)]),
            ),
            history_part(
                "line-3",
                Some("Linie drei"),
                path(&[(13.01, 52.01), (13.02, 52.02), (13.03, 52.01)]),
            ),
            history_part(
                "line-out",
                Some("Linie außen"),
                path(&[(13.3, 52.05), (13.4, 52.05)]),
            ),
            history_part(
                "line-corner",
                Some("Linie Ecke"),
                path(&[(13.1, 52.1), (13.2, 52.2)]),
            ),
            history_part(
                "line-near-corner",
                Some("Linie neben Ecke"),
                path(&[(13.1001, 52.1), (13.2, 52.2)]),
            ),
            history_part("line-one", Some("Linie ein Punkt"), path(&[(13.05, 52.05)])),
            history_part(
                "line-bad",
                Some("Linie Fehler"),
                path(&[(13.05, 52.05), (13.05, 95.0)]),
            ),
            history_part("point-in", Some("Punkt innen"), dot(13.05, 52.05)),
            history_part("point-out", Some("Punkt außen"), dot(13.3, 52.3)),
            history_part("point-corner", Some("Punkt Ecke"), dot(13.1, 52.1)),
            history_part(
                "point-near-corner",
                Some("Punkt neben Ecke"),
                dot(13.1001, 52.1),
            ),
        ]);
        let history = found.regional[0].register_history.as_ref().unwrap();
        let names = |r: &RegisterMonuments| -> Vec<String> {
            let mut names: Vec<String> = r.names.iter().map(|n| n.name.clone()).collect();
            names.sort();
            names
        };
        assert_eq!(
            names(&history.in_area),
            [
                "Fläche innen",
                "Linie Ecke",
                "Linie drei",
                "Linie quer",
                "Punkt Ecke",
                "Punkt innen"
            ]
        );
        assert_eq!(history.in_area.total, 6);
        assert_eq!(
            names(&history.nearby),
            [
                "Fläche am Rand",
                "Fläche außen",
                "Linie Fehler",
                "Linie außen",
                "Linie ein Punkt",
                "Linie neben Ecke",
                "Punkt außen",
                "Punkt neben Ecke"
            ]
        );
        assert_eq!(history.nearby.total, 8);
        assert!(keys(&found).contains(&hint_key::HISTORY_REGISTER_PL));
    }

    /// A multi-line counts when one of its lines crosses; one with a broken line still counts
    /// by the others.
    #[test]
    fn a_multi_line_monument_of_history_counts_by_its_lines_that_can_be_placed() {
        let multi = |lines: Vec<Vec<(f64, f64)>>| {
            geo_types::Geometry::MultiLineString(geo_types::MultiLineString::new(
                lines.into_iter().map(LineString::from).collect(),
            ))
        };
        let found = history_notes(vec![
            history_part(
                "a",
                Some("A"),
                multi(vec![
                    vec![(13.3, 52.3), (13.4, 52.3)],
                    vec![(13.0, 52.05), (13.2, 52.05)],
                ]),
            ),
            history_part(
                "b",
                Some("B"),
                multi(vec![
                    vec![(13.05, 95.0), (13.06, 52.05)],
                    vec![(13.0, 52.05), (13.2, 52.05)],
                ]),
            ),
            history_part(
                "c",
                Some("C"),
                multi(vec![vec![(13.3, 52.3), (13.4, 52.3)]]),
            ),
        ]);
        let history = found.regional[0].register_history.as_ref().unwrap();
        assert_eq!(counted(&history.in_area), (2, vec![("A", 1), ("B", 1)], 0));
        assert_eq!(counted(&history.nearby), (1, vec![("C", 1)], 0));
    }

    /// A monument with several parts counts once, in the area when any part touches the map,
    /// and takes the first name that any part has.
    #[test]
    fn a_monument_of_history_with_several_parts_counts_once() {
        let found = history_notes(vec![
            history_part("m", None, outside()),
            history_part("m", Some("Name M"), path(&[(12.9, 52.05), (13.2, 52.05)])),
            history_part("m", Some("Anders"), inside()),
            history_part("n", None, outside()),
            history_part("n", Some("Name N"), dot(13.3, 52.3)),
            history_part("n", Some("Anders"), dot(13.4, 52.4)),
            history_part("o", Some("Erst"), outside()),
            history_part("o", Some("Zweit"), outside()),
            history_part("p", Some("Name P"), outside()),
        ]);
        let history = found.regional[0].register_history.as_ref().unwrap();
        assert_eq!(counted(&history.in_area), (1, vec![("Name M", 1)], 0));
        assert_eq!(
            counted(&history.nearby),
            (3, vec![("Erst", 1), ("Name N", 1), ("Name P", 1)], 0)
        );
    }

    /// At most ten names; the monuments beyond them and those without a name are counted as the
    /// rest. Names with the same text are one line with their count, the longest first, then by
    /// name. The area and the rectangle are capped each.
    #[test]
    fn the_names_of_monuments_of_history_are_capped_at_ten() {
        let many = |count: usize, shape: fn() -> geo_types::Geometry<f64>, tag: &str| {
            (0..count)
                .map(|i| history_part(&format!("{tag}{i}"), Some(&format!("{tag}{i:02}")), shape()))
                .collect::<Vec<_>>()
        };
        for (count, listed, left) in [(9, 9, 0), (10, 10, 0), (11, 10, 1), (25, 10, 15)] {
            let found = history_notes(many(count, inside, "n"));
            let history = found.regional[0].register_history.as_ref().unwrap();
            assert_eq!(history.in_area.total, count);
            assert_eq!(history.in_area.names.len(), listed, "{count}");
            assert_eq!(history.in_area.left, left, "{count}");
            assert_eq!(history.nearby.total, 0);
            assert_eq!(history.nearby.left, 0);
        }
        // Both lists are capped on their own.
        let mut both = many(11, inside, "i");
        both.extend(many(12, outside, "o"));
        let found = history_notes(both);
        let history = found.regional[0].register_history.as_ref().unwrap();
        assert_eq!((history.in_area.total, history.in_area.left), (11, 1));
        assert_eq!((history.nearby.total, history.nearby.left), (12, 2));
        assert_eq!(history.nearby.names.len(), 10);
        // Monuments without a name are only counted; equal names are one line with a count.
        let found = history_notes(vec![
            history_part("1", Some("B"), inside()),
            history_part("2", Some("B"), inside()),
            history_part("3", Some("A"), inside()),
            history_part("4", Some("C"), inside()),
            history_part("5", None, inside()),
        ]);
        let history = found.regional[0].register_history.as_ref().unwrap();
        assert_eq!(
            counted(&history.in_area),
            (5, vec![("B", 2), ("A", 1), ("C", 1)], 1)
        );
    }

    /// No monument: the section is there and says so, no hint. Only a monument in the rectangle
    /// already brings the hint. A source that was down leaves the section and the hint out.
    #[test]
    fn the_hint_on_monuments_of_history_follows_the_count_and_the_source() {
        let found = history_notes(vec![]);
        let history = found.regional[0].register_history.as_ref().unwrap();
        assert_eq!((history.in_area.total, history.nearby.total), (0, 0));
        assert!(!keys(&found).contains(&hint_key::HISTORY_REGISTER_PL));

        let found = history_notes(vec![history_part("a", Some("A"), outside())]);
        assert!(keys(&found).contains(&hint_key::HISTORY_REGISTER_PL));
        let found = history_notes(vec![history_part("a", Some("A"), inside())]);
        assert_eq!(
            keys(&found)
                .iter()
                .filter(|k| **k == hint_key::HISTORY_REGISTER_PL)
                .count(),
            1
        );

        let down = RegionalInput {
            findings: SourceInput::Unreachable {
                reason: "HTTP 503".into(),
            },
            ..regional("pomniki", PermitSection::HistoryRegister, vec![])
        };
        let found = poland(vec![down]);
        assert_eq!(found.regional[0].register_history, None);
        assert!(!keys(&found).contains(&hint_key::HISTORY_REGISTER_PL));
        // The notes survive their own file.
        let found = history_notes(vec![history_part("a", Some("A"), inside())]);
        let json = serde_json::to_string(&found).unwrap();
        assert_eq!(serde_json::from_str::<PermitNotes>(&json).unwrap(), found);
    }

    // Notes of a map area in Czechia (ADR 0201).

    fn czech_input(
        key: &str,
        section: PermitSection,
        findings: Vec<PermitFinding>,
    ) -> RegionalInput {
        RegionalInput {
            adapter: "cesko".into(),
            source: RegionalSource {
                country: Some("cz".into()),
                ..regional_source(key, section)
            },
            findings: read(findings),
        }
    }

    fn czech(osm: Vec<OsmFinding>, regional: Vec<RegionalInput>) -> Inputs {
        polish(osm, regional)
    }

    fn czech_unit(
        level: freemapper_adapter_api::permits::AdminUnitLevel,
        name: &str,
        code: &str,
        g: MultiPolygon<f64>,
    ) -> PermitFinding {
        area(
            FindingKind::AdminUnit {
                level,
                name: name.into(),
                code: code.into(),
            },
            g,
        )
    }

    fn czech_units(parts: &[(&str, f64)]) -> RegionalInput {
        use freemapper_adapter_api::permits::AdminUnitLevel;
        // The map is 13.0-13.1 E, 52.0-52.1 N: a strip of `width` degrees of longitude from its
        // west edge is the share `width` / 0.1 of it.
        let mut at = 13.0;
        let mut units = Vec::new();
        for (name, width) in parts {
            let g = || square(at, 52.0, at + width, 52.1);
            units.push(czech_unit(
                AdminUnitLevel::AuthorityDistrict,
                &format!("ORP {name}"),
                "1031",
                g(),
            ));
            units.push(czech_unit(
                AdminUnitLevel::Municipality,
                &format!("obec {name}"),
                "547786",
                g(),
            ));
            at += width;
        }
        czech_input("ruian-hranice", PermitSection::AdminUnits, units)
    }

    fn czech_object(kind: ProtectedObjectKind) -> RegionalInput {
        czech_input(
            "aopk",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                kind,
                "Broumovsko",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        )
    }

    fn czech_monuments(count: usize) -> RegionalInput {
        let monument = || {
            area(
                FindingKind::Monument {
                    kind: "kulturní památka".into(),
                    link: None,
                },
                square(13.01, 52.01, 13.02, 52.02),
            )
        };
        czech_input(
            "npu-pamatky",
            PermitSection::Monuments,
            (0..count).map(|_| monument()).collect(),
        )
    }

    /// A forest map in Czechia gets the Czech hints with the districts and municipalities of the
    /// map, and none of the Polish or German ones.
    #[test]
    fn a_czech_map_area_gets_the_czech_hints_with_its_units() {
        let found = notes(
            MapKind::Forest,
            &czech(
                vec![],
                vec![
                    czech_object(ProtectedObjectKind::NationalNatureReserve),
                    czech_monuments(2),
                    czech_units(&[("Broumov", 0.07), ("Náchod", 0.03)]),
                ],
            ),
        );
        assert_eq!(
            keys(&found),
            [
                hint_key::PROTECTED_AREAS_CZ,
                hint_key::MONUMENTS_CZ,
                hint_key::FOREST_OWNER_CZ,
                hint_key::ROADS_CZ,
            ]
        );
        let orp = args(&[("orp", "ORP Broumov, ORP Náchod")]);
        assert_eq!(hint(&found, hint_key::MONUMENTS_CZ)[0].args, orp);
        assert_eq!(hint(&found, hint_key::FOREST_OWNER_CZ)[0].args, orp);
        let roads = &hint(&found, hint_key::ROADS_CZ)[0].args;
        assert_eq!(roads["gmina"], "obec Broumov, obec Náchod");
        assert_eq!(roads["shares"], "70.0,30.0");
        assert_eq!(roads["count"], "2");
        assert!(!found.hints.iter().any(|h| h.key.ends_with("-pl")));
    }

    /// The unit that only touches the edge of the map is left out of the districts of the hints
    /// when another one is more than an edge.
    #[test]
    fn a_district_at_the_edge_of_the_map_is_not_named_beside_a_larger_one() {
        let found = notes(
            MapKind::Forest,
            &czech(
                vec![],
                vec![czech_units(&[("Broumov", 0.0995), ("Náchod", 0.0005)])],
            ),
        );
        assert_eq!(
            hint(&found, hint_key::FOREST_OWNER_CZ)[0].args,
            args(&[("orp", "ORP Broumov")])
        );
        // A district alone at the edge is named: it is all there is.
        let found = notes(
            MapKind::Forest,
            &czech(vec![], vec![czech_units(&[("Náchod", 0.0004)])]),
        );
        assert_eq!(
            hint(&found, hint_key::FOREST_OWNER_CZ)[0].args,
            args(&[("orp", "ORP Náchod")])
        );
    }

    /// Without the administrative units the hints name no district and no municipality, and the
    /// hint on roads stays out; no object and no monument, no hint on them.
    #[test]
    fn a_czech_map_area_without_findings_gets_only_what_applies() {
        let found = notes(MapKind::Forest, &czech(vec![], vec![czech_monuments(0)]));
        assert_eq!(keys(&found), [hint_key::FOREST_OWNER_CZ]);
        assert!(hint(&found, hint_key::FOREST_OWNER_CZ)[0].args.is_empty());
        // A town without forest: OSM read, no forest object on the map.
        let found = notes(MapKind::Sprint, &czech(vec![], vec![czech_monuments(0)]));
        assert!(found.hints.is_empty(), "{:?}", keys(&found));
        let found = notes(MapKind::Sprint, &czech(vec![], vec![czech_monuments(1)]));
        assert_eq!(keys(&found), [hint_key::MONUMENTS_CZ]);
        assert!(hint(&found, hint_key::MONUMENTS_CZ)[0].args.is_empty());
    }

    /// Every protected kind of Czechia brings the hint on protected areas; the kinds of Poland
    /// do not bring the Czech one.
    #[test]
    fn every_czech_kind_brings_the_hint_on_protected_areas() {
        for kind in [
            ProtectedObjectKind::NationalParkCz,
            ProtectedObjectKind::ProtectedLandscapeAreaCz,
            ProtectedObjectKind::NationalNatureReserve,
            ProtectedObjectKind::NationalNatureMonument,
            ProtectedObjectKind::NatureReserveCz,
            ProtectedObjectKind::NatureMonumentCz,
            ProtectedObjectKind::ProtectiveZoneCz,
            ProtectedObjectKind::NatureZoneCz,
            ProtectedObjectKind::Natura2000HabitatsCz,
            ProtectedObjectKind::Natura2000BirdsCz,
            ProtectedObjectKind::MemorialTree,
        ] {
            let found = notes(MapKind::Sprint, &czech(vec![], vec![czech_object(kind)]));
            assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_CZ], "{kind:?}");
        }
        let found = notes(
            MapKind::Sprint,
            &czech(
                vec![],
                vec![regional(
                    "gdos",
                    PermitSection::ProtectedObjects,
                    vec![polish_object(
                        ProtectedObjectKind::NationalPark,
                        "Kampinoski",
                        square(13.0, 52.0, 13.1, 52.1),
                    )],
                )],
            ),
        );
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_PL]);
    }

    /// The operators OSM names for a park or a school come with the Czech hints too.
    #[test]
    fn a_czech_map_area_names_the_operators_of_osm() {
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &czech(
                vec![
                    operated("way/1", "leisure=park", "Město Náchod"),
                    operated("way/2", "amenity=school", "Základní škola"),
                ],
                vec![],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PARK_OPERATOR, hint_key::SCHOOL_OPERATOR]
        );
    }
    // Notes of a map area in Sweden (ADR 0218).

    fn swedish_input(findings: Vec<PermitFinding>) -> RegionalInput {
        RegionalInput {
            adapter: "sweden".into(),
            source: RegionalSource {
                country: Some("se".into()),
                ..regional_source("naturvardsregistret", PermitSection::ProtectedObjects)
            },
            findings: read(findings),
        }
    }

    fn swedish_object(kind: ProtectedObjectKind) -> RegionalInput {
        swedish_input(vec![polish_object(
            kind,
            "Hellasgården",
            square(13.0, 52.0, 13.1, 52.1),
        )])
    }

    /// Every protected kind of Sweden brings the Swedish hint on protected areas, and none of the
    /// Polish or Czech ones.
    #[test]
    fn every_swedish_kind_brings_the_hint_on_protected_areas() {
        for kind in [
            ProtectedObjectKind::NationalParkSe,
            ProtectedObjectKind::NatureReserveSe,
            ProtectedObjectKind::CultureReserveSe,
            ProtectedObjectKind::NatureMonumentSe,
            ProtectedObjectKind::BiotopeProtectionSe,
            ProtectedObjectKind::AnimalPlantProtectionSe,
            ProtectedObjectKind::LandscapeImageProtectionSe,
            ProtectedObjectKind::WaterProtectionAreaSe,
            ProtectedObjectKind::InterimBanSe,
        ] {
            let found = notes(MapKind::Forest, &polish(vec![], vec![swedish_object(kind)]));
            assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_SE], "{kind:?}");
        }
    }

    fn swedish_monuments(kinds: &[&str]) -> RegionalInput {
        RegionalInput {
            adapter: "sweden".into(),
            source: RegionalSource {
                country: Some("se".into()),
                ..regional_source("lamningar", PermitSection::Monuments)
            },
            findings: read(
                kinds
                    .iter()
                    .map(|kind| {
                        area(
                            FindingKind::Monument {
                                kind: (*kind).into(),
                                link: Some("https://pub.raa.se/visa/objekt/lamning/u-1".into()),
                            },
                            square(13.01, 52.01, 13.02, 52.02),
                        )
                    })
                    .collect(),
            ),
        }
    }

    /// Remains of the register bring the Swedish hint on monuments, counted by assessment, and
    /// none when there are none; the Swedish hints stay free of the Polish and Czech ones.
    #[test]
    fn swedish_monuments_bring_their_hint_and_are_counted_by_assessment() {
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![],
                vec![swedish_monuments(&[
                    "Fornlämning",
                    "Fornlämning",
                    "Övrig kulturhistorisk lämning",
                ])],
            ),
        );
        assert_eq!(keys(&found), [hint_key::MONUMENTS_SE]);
        let monuments = found.regional[0].monuments.as_ref().unwrap();
        assert_eq!(monuments.total, 3);
        assert_eq!(monuments.groups[0].kind, "Fornlämning");
        assert_eq!(monuments.groups[0].count, 2);
        let found = notes(
            MapKind::Sprint,
            &polish(vec![], vec![swedish_monuments(&[])]),
        );
        assert!(found.hints.is_empty(), "{:?}", keys(&found));
        // Protected areas and monuments together: both hints, areas first.
        let found = notes(
            MapKind::Forest,
            &polish(
                vec![],
                vec![
                    swedish_object(ProtectedObjectKind::NatureReserveSe),
                    swedish_monuments(&["Möjlig fornlämning"]),
                ],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PROTECTED_AREAS_SE, hint_key::MONUMENTS_SE]
        );
    }

    /// A Swedish map area without a protected area gets no hint of the Polish or Czech kind, also
    /// on a forest map; the operators OSM names come with it.
    #[test]
    fn a_swedish_map_area_gets_only_what_applies() {
        let found = notes(
            MapKind::Forest,
            &polish(vec![], vec![swedish_input(vec![])]),
        );
        assert!(found.hints.is_empty(), "{:?}", keys(&found));
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Stockholms stad"),
                    operated("way/2", "amenity=school", "Utbildningsförvaltningen"),
                ],
                vec![swedish_input(vec![])],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PARK_OPERATOR, hint_key::SCHOOL_OPERATOR]
        );
    }

    // Notes of a map area in Switzerland (ADR 0221).

    fn swiss_input(findings: Vec<PermitFinding>) -> RegionalInput {
        RegionalInput {
            adapter: "switzerland".into(),
            source: RegionalSource {
                country: Some("ch".into()),
                ..regional_source("bafu-protected-areas", PermitSection::ProtectedObjects)
            },
            findings: read(findings),
        }
    }

    fn swiss_object(kind: ProtectedObjectKind) -> RegionalInput {
        swiss_input(vec![polish_object(
            kind,
            "BLN: Aarelandschaft",
            square(13.0, 52.0, 13.1, 52.1),
        )])
    }

    /// Every protected kind of Switzerland brings the Swiss hint on protected areas, and none of
    /// the Polish, Czech or Swedish ones.
    #[test]
    fn every_swiss_kind_brings_the_hint_on_protected_areas() {
        for kind in [
            ProtectedObjectKind::NationalParkCh,
            ProtectedObjectKind::NatureParkCh,
            ProtectedObjectKind::FederalInventoryCh,
            ProtectedObjectKind::GameReserveCh,
            ProtectedObjectKind::ForestReserveCh,
            ProtectedObjectKind::EmeraldSiteCh,
            ProtectedObjectKind::WildlifeQuietZoneCh,
        ] {
            // On a sprint map with OSM read and no forest, only the protected areas count.
            let found = notes(MapKind::Sprint, &polish(vec![], vec![swiss_object(kind)]));
            assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_CH], "{kind:?}");
        }
    }

    /// A Swiss forest map gets the forest hint, a sprint map without forest does not, and a map
    /// area without a protected area gets no hint of the other countries.
    #[test]
    fn a_swiss_map_area_gets_the_forest_hint_only_with_forest_and_nothing_else() {
        let found = notes(MapKind::Forest, &polish(vec![], vec![swiss_input(vec![])]));
        assert_eq!(keys(&found), [hint_key::FOREST_CH]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![swiss_input(vec![])]));
        assert!(found.hints.is_empty(), "{:?}", keys(&found));
        let found = notes(
            MapKind::Forest,
            &polish(
                vec![],
                vec![swiss_object(ProtectedObjectKind::GameReserveCh)],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PROTECTED_AREAS_CH, hint_key::FOREST_CH]
        );
    }

    /// The operators OSM names for a park or a school come with the Swiss hints.
    #[test]
    fn a_swiss_map_area_names_the_operators_osm_gives() {
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Stadtgrün Bern"),
                    operated("way/2", "amenity=school", "Schulamt der Stadt Bern"),
                ],
                vec![swiss_input(vec![])],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PARK_OPERATOR, hint_key::SCHOOL_OPERATOR]
        );
    }

    // Notes of a map area in Austria (ADR 0224).

    fn austrian_input(findings: Vec<PermitFinding>) -> RegionalInput {
        RegionalInput {
            adapter: "austria".into(),
            source: RegionalSource {
                country: Some("at".into()),
                ..regional_source("umweltbundesamt", PermitSection::ProtectedObjects)
            },
            findings: read(findings),
        }
    }

    fn austrian_object(kind: ProtectedObjectKind) -> RegionalInput {
        austrian_input(vec![polish_object(
            kind,
            "Nordkette",
            square(13.0, 52.0, 13.1, 52.1),
        )])
    }

    /// Every protected kind of Austria brings the Austrian hint on protected areas, and none of
    /// the Polish, Czech or Swedish ones.
    #[test]
    fn every_austrian_kind_brings_the_hint_on_protected_areas() {
        for kind in [
            ProtectedObjectKind::NationalParkAt,
            ProtectedObjectKind::NatureReserveAt,
            ProtectedObjectKind::EuropeanProtectedAreaAt,
            ProtectedObjectKind::LandscapeProtectionAt,
            ProtectedObjectKind::ProtectedLandscapePartAt,
            ProtectedObjectKind::NatureParkAt,
            ProtectedObjectKind::BiosphereReserveAt,
            ProtectedObjectKind::OtherProtectedAreaAt,
        ] {
            let found = notes(
                MapKind::Forest,
                &polish(vec![], vec![austrian_object(kind)]),
            );
            assert_eq!(
                keys(&found),
                [hint_key::PROTECTED_AREAS_AT, hint_key::MONUMENTS_AT],
                "{kind:?}"
            );
        }
    }

    /// An Austrian map area without a protected area gets no hint of the other countries, also on
    /// a forest map; the monuments hint and the operators OSM names come with it.
    #[test]
    fn an_austrian_map_area_gets_only_what_applies() {
        let found = notes(
            MapKind::Forest,
            &polish(vec![], vec![austrian_input(vec![])]),
        );
        // The monuments hint is the one that comes without a finding: no source gives their
        // position, and the hint says so.
        assert_eq!(keys(&found), [hint_key::MONUMENTS_AT]);
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Stadt Innsbruck"),
                    operated("way/2", "amenity=school", "Land Tirol"),
                ],
                vec![austrian_input(vec![])],
            ),
        );
        assert_eq!(
            keys(&found),
            [
                hint_key::MONUMENTS_AT,
                hint_key::PARK_OPERATOR,
                hint_key::SCHOOL_OPERATOR
            ]
        );
    }

    // Notes of a map area in France (ADR 0241).

    fn british_input(country: &str, source: &str, findings: Vec<PermitFinding>) -> RegionalInput {
        let section = match findings.first().map(|f| &f.kind) {
            Some(FindingKind::Monument { .. }) => PermitSection::Monuments,
            Some(FindingKind::AdminUnit { .. }) => PermitSection::AdminUnits,
            _ => PermitSection::ProtectedObjects,
        };
        RegionalInput {
            adapter: "uk".into(),
            source: RegionalSource {
                country: Some(country.into()),
                ..regional_source(source, section)
            },
            findings: read(findings),
        }
    }

    /// In Northern Ireland a protected site brings the hint on the NIEA, a monument the hint on
    /// the Historic Environment Division and forest the hint on the Forest Service; Great
    /// Britain gets none of them for the same findings (ADR 0248).
    #[test]
    fn northern_ireland_brings_its_hints_on_sites_forest_and_monuments() {
        let site = || {
            polish_object(
                ProtectedObjectKind::AreaOfSpecialScientificInterest,
                "Belvoir Park",
                square(13.0, 52.0, 13.1, 52.1),
            )
        };
        let monument = || {
            area(
                FindingKind::Monument {
                    kind: "Scheduled monument".into(),
                    link: None,
                },
                square(13.0, 52.0, 13.05, 52.05),
            )
        };
        let both = |country: &str| {
            vec![
                british_input(country, "niea-assi", vec![site()]),
                british_input(country, "hed-scheduled", vec![monument()]),
            ]
        };
        let found = notes(MapKind::Forest, &polish(vec![], both("gb-nir")));
        assert_eq!(
            keys(&found),
            [
                hint_key::PROTECTED_SITES_NI,
                hint_key::FOREST_NI,
                hint_key::MONUMENTS_NI,
            ]
        );
        assert!(found.hints.iter().all(|h| h.args.is_empty()));
        assert!(keys(&notes(MapKind::Forest, &polish(vec![], both("gb")))).is_empty());
        // A sprint map without forest, sites or monuments in OSM gets none of them.
        let empty = vec![
            british_input("gb-nir", "niea-assi", vec![]),
            british_input("gb-nir", "hed-scheduled", vec![]),
        ];
        assert!(keys(&notes(MapKind::Sprint, &polish(vec![], empty))).is_empty());
        // Each alone brings its own hint.
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![],
                vec![british_input("gb-nir", "niea-assi", vec![site()])],
            ),
        );
        assert_eq!(keys(&found), [hint_key::PROTECTED_SITES_NI]);
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![],
                vec![british_input("gb-nir", "hed-scheduled", vec![monument()])],
            ),
        );
        assert_eq!(keys(&found), [hint_key::MONUMENTS_NI]);
    }

    fn french_input(source: &str, findings: Vec<PermitFinding>) -> RegionalInput {
        RegionalInput {
            adapter: "france".into(),
            source: RegionalSource {
                country: Some("fr".into()),
                ..regional_source(source, PermitSection::ProtectedObjects)
            },
            findings: read(findings),
        }
    }

    fn french_object(kind: ProtectedObjectKind) -> RegionalInput {
        french_input(
            "inpn",
            vec![polish_object(
                kind,
                "Massif de Fontainebleau",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        )
    }

    /// Every protection of nature of France brings the French hint on protected areas, and none
    /// of the Polish, Czech or Swedish ones.
    #[test]
    fn every_french_protection_brings_the_hint_on_protected_areas() {
        for kind in [
            ProtectedObjectKind::NationalParkFr,
            ProtectedObjectKind::NationalNatureReserveFr,
            ProtectedObjectKind::RegionalNatureReserveFr,
            ProtectedObjectKind::Natura2000HabitatsFr,
            ProtectedObjectKind::Natura2000BirdsFr,
            ProtectedObjectKind::BiotopeOrderFr,
            ProtectedObjectKind::RegionalNatureParkFr,
            ProtectedObjectKind::CoastalConservatoryFr,
            ProtectedObjectKind::BiologicalReserveFr,
        ] {
            let found = notes(MapKind::Sprint, &polish(vec![], vec![french_object(kind)]));
            assert_eq!(
                keys(&found),
                [hint_key::PROTECTED_AREAS_FR, hint_key::MONUMENTS_FR],
                "{kind:?}"
            );
        }
    }

    /// A ZNIEFF is an inventory: it is listed, but it brings no hint on protected areas.
    #[test]
    fn a_znieff_alone_brings_no_hint() {
        for kind in [
            ProtectedObjectKind::Znieff1Fr,
            ProtectedObjectKind::Znieff2Fr,
        ] {
            let found = notes(MapKind::Sprint, &polish(vec![], vec![french_object(kind)]));
            assert_eq!(keys(&found), [hint_key::MONUMENTS_FR], "{kind:?}");
            assert_eq!(
                found.regional[0].protected_objects.as_ref().unwrap().len(),
                1
            );
        }
    }

    /// A public forest of the ONF brings the forest hint with its argument, also on a map that
    /// is no forest map; a forest map without one brings the hint without it.
    #[test]
    fn a_french_forest_brings_its_hint_with_the_public_forest_where_there_is_one() {
        for kind in [
            ProtectedObjectKind::StateForestFr,
            ProtectedObjectKind::PublicForestFr,
        ] {
            let found = notes(MapKind::Sprint, &polish(vec![], vec![french_object(kind)]));
            assert_eq!(
                keys(&found),
                [hint_key::FOREST_FR, hint_key::MONUMENTS_FR],
                "{kind:?}"
            );
            assert_eq!(
                found.hints[0].args.get("public").map(String::as_str),
                Some("yes")
            );
        }
        let found = notes(
            MapKind::Forest,
            &polish(vec![], vec![french_input("inpn", vec![])]),
        );
        assert_eq!(keys(&found), [hint_key::FOREST_FR, hint_key::MONUMENTS_FR]);
        assert!(found.hints[0].args.is_empty());
        // Both together: the areas first, then the forest.
        let found = notes(
            MapKind::Forest,
            &polish(
                vec![],
                vec![
                    french_object(ProtectedObjectKind::Natura2000BirdsFr),
                    french_object(ProtectedObjectKind::StateForestFr),
                ],
            ),
        );
        assert_eq!(
            keys(&found),
            [
                hint_key::PROTECTED_AREAS_FR,
                hint_key::FOREST_FR,
                hint_key::MONUMENTS_FR
            ]
        );
    }

    /// A French map area without anything on it gets no hint of the other countries, also on a
    /// sprint map; the monuments hint and the operators OSM names come with it.
    #[test]
    fn a_french_map_area_gets_only_what_applies() {
        let found = notes(
            MapKind::Sprint,
            &polish(vec![], vec![french_input("inpn", vec![])]),
        );
        assert_eq!(keys(&found), [hint_key::MONUMENTS_FR]);
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Ville d'Annecy"),
                    operated("way/2", "amenity=school", "Commune de Fontainebleau"),
                ],
                vec![french_input("inpn", vec![])],
            ),
        );
        assert_eq!(
            keys(&found),
            [
                hint_key::MONUMENTS_FR,
                hint_key::PARK_OPERATOR,
                hint_key::SCHOOL_OPERATOR
            ]
        );
    }

    /// The communes of the map come with the hint, by share, each once, without the word the
    /// name of the unit starts with.
    #[test]
    fn the_communes_of_a_french_map_come_with_their_hint() {
        let commune = |name: &str, code: &str, g| {
            area(
                FindingKind::AdminUnit {
                    level: AdminUnitLevel::Municipality,
                    name: name.into(),
                    code: code.into(),
                },
                g,
            )
        };
        let units = RegionalInput {
            adapter: "france".into(),
            source: RegionalSource {
                country: Some("fr".into()),
                ..regional_source("admin-express", PermitSection::AdminUnits)
            },
            findings: read(vec![
                commune(
                    "Commune: Fontainebleau",
                    "77186",
                    square(13.0, 52.0, 13.07, 52.1),
                ),
                commune("Commune: Avon", "77014", square(13.07, 52.0, 13.1, 52.1)),
                // The same commune in a second part counts once.
                commune("Commune: Avon", "77014", square(13.09, 52.0, 13.1, 52.05)),
            ]),
        };
        let found = notes(MapKind::Sprint, &polish(vec![], vec![units]));
        assert_eq!(
            keys(&found),
            [hint_key::MONUMENTS_FR, hint_key::COMMUNES_FR]
        );
        assert_eq!(
            found.hints[1].args.get("communes").map(String::as_str),
            Some("Fontainebleau, Avon")
        );
    }

    fn dutch_input(
        source: &str,
        section: PermitSection,
        findings: Vec<PermitFinding>,
    ) -> RegionalInput {
        RegionalInput {
            adapter: "netherlands".into(),
            source: RegionalSource {
                country: Some("nl".into()),
                ..regional_source(source, section)
            },
            findings: read(findings),
        }
    }

    fn danish_input(
        source: &str,
        section: PermitSection,
        findings: Vec<PermitFinding>,
    ) -> RegionalInput {
        RegionalInput {
            adapter: "denmark".into(),
            source: RegionalSource {
                country: Some("dk".into()),
                ..regional_source(source, section)
            },
            findings: read(findings),
        }
    }

    /// A Danish map area gets only the hints that apply (ADR 0273): a Natura 2000 area brings the
    /// hint on protected areas, an ancient monument the hint on monuments, the forest map the hint
    /// on the owners of forest, a park or a school the operator OSM names, and none of the hints
    /// of other countries.
    #[test]
    fn a_danish_map_area_gets_only_what_applies() {
        let natura = danish_input(
            "mst-natura2000",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                ProtectedObjectKind::Natura2000Dk,
                "Vestamager",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let monument = danish_input(
            "slks-fortidsminder",
            PermitSection::Monuments,
            vec![area(
                FindingKind::Monument {
                    kind: "Fredet fortidsminde".into(),
                    link: None,
                },
                square(13.0, 52.0, 13.05, 52.05),
            )],
        );
        let empty = || danish_input("mst-natura2000", PermitSection::ProtectedObjects, vec![]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![empty()]));
        assert!(keys(&found).is_empty(), "{:?}", keys(&found));
        let found = notes(MapKind::Sprint, &polish(vec![], vec![natura]));
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_DK]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![monument]));
        assert_eq!(keys(&found), [hint_key::MONUMENTS_DK]);
        let found = notes(MapKind::Forest, &polish(vec![], vec![empty()]));
        assert_eq!(keys(&found), [hint_key::FOREST_DK]);
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Københavns Kommune"),
                    operated("way/2", "amenity=school", "Frederiksberg Kommune"),
                ],
                vec![empty()],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PARK_OPERATOR, hint_key::SCHOOL_OPERATOR]
        );
    }

    fn norwegian_input(findings: Vec<PermitFinding>) -> RegionalInput {
        RegionalInput {
            adapter: "norway".into(),
            source: RegionalSource {
                country: Some("no".into()),
                ..regional_source("md-naturvern", PermitSection::ProtectedObjects)
            },
            findings: read(findings),
        }
    }

    /// A Norwegian map area gets only the hints that apply (ADR 0275): a protected area brings
    /// the hint on protected areas, the forest map the hint on the owners of forest, every map the
    /// hint on monuments (no source gives their position), a park or a school the operator OSM
    /// names, and none of the hints of other countries.
    #[test]
    fn a_norwegian_map_area_gets_only_what_applies() {
        let area = norwegian_input(vec![polish_object(
            ProtectedObjectKind::ProtectedAreaNo,
            "Maridalen (landskapsvernområde)",
            square(13.0, 52.0, 13.1, 52.1),
        )]);
        let empty = || norwegian_input(vec![]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![empty()]));
        assert_eq!(keys(&found), [hint_key::MONUMENTS_NO]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![area]));
        assert_eq!(
            keys(&found),
            [hint_key::PROTECTED_AREAS_NO, hint_key::MONUMENTS_NO]
        );
        let found = notes(MapKind::Forest, &polish(vec![], vec![empty()]));
        assert_eq!(keys(&found), [hint_key::FOREST_NO, hint_key::MONUMENTS_NO]);
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Oslo kommune"),
                    operated("way/2", "amenity=school", "Utdanningsetaten"),
                ],
                vec![empty()],
            ),
        );
        assert_eq!(
            keys(&found),
            [
                hint_key::MONUMENTS_NO,
                hint_key::PARK_OPERATOR,
                hint_key::SCHOOL_OPERATOR
            ]
        );
    }

    fn finnish_input(
        source: &str,
        section: PermitSection,
        findings: Vec<PermitFinding>,
    ) -> RegionalInput {
        RegionalInput {
            adapter: "finland".into(),
            source: RegionalSource {
                country: Some("fi".into()),
                ..regional_source(source, section)
            },
            findings: read(findings),
        }
    }

    /// A map area in Trentino gets only the hints that apply (ADR 0334).
    #[test]
    fn a_map_area_in_trentino_gets_only_what_applies() {
        let trentino = |source: &str, section, findings: Vec<PermitFinding>| RegionalInput {
            adapter: "trentino".into(),
            source: RegionalSource {
                country: Some("it".into()),
                ..regional_source(source, section)
            },
            findings: read(findings),
        };
        let natura = trentino(
            "pat-natura",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                ProtectedObjectKind::ParkTn,
                "Adamello Brenta",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let found = notes(MapKind::Sprint, &polish(vec![], vec![natura]));
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_TN]);
        let units = trentino(
            "pat-comuni",
            PermitSection::AdminUnits,
            vec![area(
                FindingKind::AdminUnit {
                    level: AdminUnitLevel::Municipality,
                    name: "ARCO".into(),
                    code: String::new(),
                },
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let found = notes(MapKind::Forest, &polish(vec![], vec![units]));
        assert_eq!(
            keys(&found),
            [hint_key::FOREST_TN, hint_key::MUNICIPALITIES_TN]
        );
    }

    /// An Estonian map area gets only the hints that apply (ADR 0323): protected areas,
    /// monuments, the owners of forest and the municipality of the units.
    #[test]
    fn an_estonian_map_area_gets_only_what_applies() {
        let estonian = |source: &str, section, findings: Vec<PermitFinding>| RegionalInput {
            adapter: "estonia".into(),
            source: RegionalSource {
                country: Some("ee".into()),
                ..regional_source(source, section)
            },
            findings: read(findings),
        };
        let empty = || estonian("eelis-kaitsealad", PermitSection::ProtectedObjects, vec![]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![empty()]));
        assert!(keys(&found).is_empty(), "{:?}", keys(&found));
        let natura = estonian(
            "eelis-kaitsealad",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                ProtectedObjectKind::Natura2000Ee,
                "Ahja jõe ürgoru",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let found = notes(MapKind::Sprint, &polish(vec![], vec![natura]));
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_EE]);
        let monument = estonian(
            "muinsus-malestised",
            PermitSection::Monuments,
            vec![area(
                FindingKind::Monument {
                    kind: "Ehitismälestis".into(),
                    link: None,
                },
                square(13.0, 52.0, 13.05, 52.05),
            )],
        );
        let found = notes(MapKind::Sprint, &polish(vec![], vec![monument]));
        assert_eq!(keys(&found), [hint_key::MONUMENTS_EE]);
        let units = estonian(
            "ehak-omavalitsused",
            PermitSection::AdminUnits,
            vec![area(
                FindingKind::AdminUnit {
                    level: AdminUnitLevel::Municipality,
                    name: "Põlva vald".into(),
                    code: "0622".into(),
                },
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let found = notes(MapKind::Forest, &polish(vec![], vec![units]));
        assert_eq!(
            keys(&found),
            [hint_key::FOREST_EE, hint_key::MUNICIPALITIES_EE]
        );
    }

    /// A Finnish map area gets only the hints that apply (ADR 0279): a protected area brings the
    /// hint on protected areas, a monument the hint on monuments, the forest map the hint on the
    /// owners of forest, a park or a school the operator OSM names, and none of the hints of
    /// other countries.
    #[test]
    fn a_finnish_map_area_gets_only_what_applies() {
        let natura = finnish_input(
            "syke-suojelualueet",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                ProtectedObjectKind::Natura2000Fi,
                "Nuuksio",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let monument = finnish_input(
            "mv-kulttuuriperinto",
            PermitSection::Monuments,
            vec![area(
                FindingKind::Monument {
                    kind: "Muinaisjäännös".into(),
                    link: None,
                },
                square(13.0, 52.0, 13.05, 52.05),
            )],
        );
        let empty = || {
            finnish_input(
                "syke-suojelualueet",
                PermitSection::ProtectedObjects,
                vec![],
            )
        };
        let found = notes(MapKind::Sprint, &polish(vec![], vec![empty()]));
        assert!(keys(&found).is_empty(), "{:?}", keys(&found));
        let found = notes(MapKind::Sprint, &polish(vec![], vec![natura]));
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_FI]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![monument]));
        assert_eq!(keys(&found), [hint_key::MONUMENTS_FI]);
        let found = notes(MapKind::Forest, &polish(vec![], vec![empty()]));
        assert_eq!(keys(&found), [hint_key::FOREST_FI]);
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Helsingin kaupunki"),
                    operated("way/2", "amenity=school", "Opetusvirasto"),
                ],
                vec![empty()],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PARK_OPERATOR, hint_key::SCHOOL_OPERATOR]
        );
    }

    fn belgian_input(
        source: &str,
        section: PermitSection,
        findings: Vec<PermitFinding>,
    ) -> RegionalInput {
        RegionalInput {
            adapter: "belgium".into(),
            source: RegionalSource {
                country: Some("be".into()),
                ..regional_source(source, section)
            },
            findings: read(findings),
        }
    }

    /// A Belgian map area gets only the hints that apply (ADR 0285): a protected area brings the
    /// hint on protected areas, a monument the hint on monuments, the forest map the hint on the
    /// owners of forest, a park or a school the operator OSM names, and none of the hints of
    /// other countries.
    #[test]
    fn a_belgian_map_area_gets_only_what_applies() {
        let natura = belgian_input(
            "vl-natuur",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                ProtectedObjectKind::Natura2000Be,
                "Zwin",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let monument = belgian_input(
            "vl-erfgoed",
            PermitSection::Monuments,
            vec![area(
                FindingKind::Monument {
                    kind: "beschermd monument".into(),
                    link: None,
                },
                square(13.0, 52.0, 13.05, 52.05),
            )],
        );
        let empty = || belgian_input("vl-natuur", PermitSection::ProtectedObjects, vec![]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![empty()]));
        assert!(keys(&found).is_empty(), "{:?}", keys(&found));
        let found = notes(MapKind::Sprint, &polish(vec![], vec![natura]));
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_BE]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![monument]));
        assert_eq!(keys(&found), [hint_key::MONUMENTS_BE]);
        let found = notes(MapKind::Forest, &polish(vec![], vec![empty()]));
        assert_eq!(keys(&found), [hint_key::FOREST_BE]);
        let operated = |id: &str, object: &str, operator: &str| {
            let mut f = finding(
                OsmFindingKind::Operated,
                id,
                object,
                square(13.0, 52.0, 13.1, 52.1),
            );
            f.operator = Some(operator.into());
            f
        };
        let found = notes(
            MapKind::Sprint,
            &polish(
                vec![
                    operated("way/1", "leisure=park", "Stad Gent"),
                    operated("way/2", "amenity=school", "Onderwijs"),
                ],
                vec![empty()],
            ),
        );
        assert_eq!(
            keys(&found),
            [hint_key::PARK_OPERATOR, hint_key::SCHOOL_OPERATOR]
        );
    }

    /// A Dutch map area gets only the hints that apply (ADR 0268): a Natura 2000 area brings the
    /// hint on protected areas, a monument the hint on monuments, the forest map the hint on the
    /// owners of forest, and none of the hints of other countries.
    #[test]
    fn a_dutch_map_area_gets_only_what_applies() {
        let natura = dutch_input(
            "rvo-natura2000",
            PermitSection::ProtectedObjects,
            vec![polish_object(
                ProtectedObjectKind::Natura2000Nl,
                "Oostelijke Vechtplassen",
                square(13.0, 52.0, 13.1, 52.1),
            )],
        );
        let monument = dutch_input(
            "rce-beschermde-gebieden",
            PermitSection::Monuments,
            vec![area(
                FindingKind::Monument {
                    kind: "Rijksmonument".into(),
                    link: None,
                },
                square(13.0, 52.0, 13.05, 52.05),
            )],
        );
        let empty = || dutch_input("rvo-natura2000", PermitSection::ProtectedObjects, vec![]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![empty()]));
        assert!(keys(&found).is_empty(), "{:?}", keys(&found));
        let found = notes(MapKind::Sprint, &polish(vec![], vec![natura]));
        assert_eq!(keys(&found), [hint_key::PROTECTED_AREAS_NL]);
        let found = notes(MapKind::Sprint, &polish(vec![], vec![monument]));
        assert_eq!(keys(&found), [hint_key::MONUMENTS_NL]);
        let found = notes(MapKind::Forest, &polish(vec![], vec![empty()]));
        assert_eq!(keys(&found), [hint_key::FOREST_NL]);
    }

    /// The municipalities of the map come with the hint, each once, in the order of their share.
    #[test]
    fn the_municipalities_of_a_dutch_map_come_with_their_hint() {
        let town = |name: &str, code: &str, g| {
            area(
                FindingKind::AdminUnit {
                    level: AdminUnitLevel::Municipality,
                    name: name.into(),
                    code: code.into(),
                },
                g,
            )
        };
        let units = dutch_input(
            "cbs-gebiedsindelingen",
            PermitSection::AdminUnits,
            vec![
                town("Utrecht", "GM0344", square(13.0, 52.0, 13.07, 52.1)),
                town("De Bilt", "GM0310", square(13.07, 52.0, 13.1, 52.1)),
                town("De Bilt", "GM0310", square(13.09, 52.0, 13.1, 52.05)),
            ],
        );
        let found = notes(MapKind::Sprint, &polish(vec![], vec![units]));
        assert_eq!(keys(&found), [hint_key::MUNICIPALITIES_NL]);
        assert_eq!(
            found.hints[0]
                .args
                .get("municipalities")
                .map(String::as_str),
            Some("Utrecht, De Bilt")
        );
    }
}
