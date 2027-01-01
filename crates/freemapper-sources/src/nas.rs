// SPDX-License-Identifier: AGPL-3.0-or-later

//! The full ALKIS from the states' NAS WFS (NAS-konform, GML 3.2 only, AdV namespace `adv:`):
//! surveyed walls, fences, hedges, embankment edges, bridges and monuments for candidates.
//!
//! One service row per state (the adapter of the state names it) and one layer row per AdV feature type
//! ([`NAS_LAYERS`]); the AdV schema and its code lists are the same nationwide, so a later state
//! adds a service row only. The services do not page: one GetFeature per type with
//! `COUNT=max_count`, and an answer cut at the cap is asked again in four quadrants.

#[cfg(any(test, feature = "testing"))]
use std::borrow::Cow;
use std::collections::HashSet;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::crs::BoundingBox;
#[cfg(any(test, feature = "testing"))]
use crate::crs::Crs;
use crate::fetch::{
    FetchError, Fetcher, get_limited_with_retries, is_ogc_report, ogc_exception, one_line,
};
use crate::ogc_api::{AlkisError, FetchArea, invalid, reproject_feature};
use crate::xml::resolve_entity;
pub use freemapper_adapter_api::extras::{NasModel, NasSchema, NasService};
use freemapper_adapter_api::records::AdapterId;
use freemapper_contract::MapKind;

/// 256 MB: 100 000 features of about 1.1 KB (Sanssouci) and room to spare.
#[cfg(any(test, feature = "testing"))]
const MAX_ANSWER_BYTES: u64 = 256 << 20;

#[cfg(any(test, feature = "testing"))]
/// LGB, Brandenburg: "WFS BB ALKIS NAS-konform" (GID 7.1, EPSG:25833; `CountDefault` 100 000,
/// `ImplementsResultPaging` FALSE).
pub const LGB_NAS: NasService = NasService {
    name: Cow::Borrowed("LGB ALKIS (NAS)"),
    url: Cow::Borrowed("https://isk.geobasis-bb.de/ows/alkis_nas_wfs"),
    region: AdapterId::built_in("brandenburg"),
    crs: Crs::Utm33,
    max_count: 100_000,
    max_bytes: MAX_ANSWER_BYTES,
    layers: None,
    namespaces: None,
    model: NasModel::Alkis,
    schema: NasSchema::Nas,
    type_name: None,
};

/// The files in the layer list of `service` that name no NAS layer. A misspelled file would
/// drop that layer for the state silently, so a list is checked before it is used.
pub fn unknown_layers(service: &NasService) -> Vec<&str> {
    service
        .layers
        .iter()
        .flat_map(|files| files.iter())
        .map(|file| file.as_ref())
        .filter(|file| !NAS_LAYERS.iter().any(|layer| layer.file == *file))
        .collect()
}

/// One AdV feature type, stored as `data/alkis-nas/<file>.geojson` for the map kinds that use it.
#[derive(Debug, PartialEq)]
pub struct NasLayer {
    pub file: &'static str,
    /// `adv:AX_…` as the services know it.
    pub type_name: &'static str,
    pub kinds: &'static [MapKind],
    /// The types of the AdV Shape schema the objects of the layer are in (the landscape model
    /// only, ADR 0147); each holds other AdV types too.
    pub shape_types: &'static [&'static str],
}

// A forest map takes what a sprint map takes (spec 2026-11-13).
const BOTH_KINDS: &[MapKind] = &[MapKind::Sprint, MapKind::Schoolyard, MapKind::Forest];
const SPRINT_ONLY: &[MapKind] = &[MapKind::Sprint, MapKind::Forest];
const FOREST_ONLY: &[MapKind] = &[MapKind::Forest];

/// The NAS layers in fetch order, the six of the cadastre first, then those of the landscape
/// model (their files start with `dlm-`). `AX_BoeschungKliff` has no geometry property (the services
/// answer an exception), and `AX_Bauteil` is not fetched: its parts are the vereinfacht building
/// parts already stored (vereinfacht `oid` = NAS `gml:id` + `BL`).
pub const NAS_LAYERS: [NasLayer; 16] = [
    NasLayer {
        file: "sonstiges-bauwerk",
        type_name: "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung",
        kinds: BOTH_KINDS,
        shape_types: &[],
    },
    NasLayer {
        file: "vegetationsmerkmal",
        type_name: "adv:AX_Vegetationsmerkmal",
        kinds: BOTH_KINDS,
        shape_types: &[],
    },
    NasLayer {
        file: "strukturlinie",
        type_name: "adv:AX_Strukturlinie3D",
        kinds: SPRINT_ONLY,
        shape_types: &[],
    },
    NasLayer {
        file: "bauwerk-verkehr",
        type_name: "adv:AX_BauwerkImVerkehrsbereich",
        kinds: SPRINT_ONLY,
        shape_types: &[],
    },
    NasLayer {
        file: "bauwerk-gewaesser",
        type_name: "adv:AX_BauwerkImGewaesserbereich",
        kinds: BOTH_KINDS,
        shape_types: &[],
    },
    NasLayer {
        file: "untergeordnetes-gewaesser",
        type_name: "adv:AX_UntergeordnetesGewaesser",
        kinds: BOTH_KINDS,
        shape_types: &[],
    },
    // The landscape model (ATKIS Basis-DLM, ADR 0135): the point and line objects a map can
    // use. Power lines and areas are left out; OpenStreetMap and the land use have them.
    NasLayer {
        file: "dlm-bauwerk",
        type_name: "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung",
        kinds: BOTH_KINDS,
        shape_types: &[
            "Siedlungen_SIE03_P",
            "Siedlungen_SIE03_L",
            "Siedlungen_SIE03_F",
        ],
    },
    NasLayer {
        file: "dlm-vegetation",
        type_name: "adv:AX_Vegetationsmerkmal",
        kinds: BOTH_KINDS,
        shape_types: &[
            "Vegetation_VEG04_P",
            "Vegetation_VEG04_L",
            "Vegetation_VEG04_F",
        ],
    },
    NasLayer {
        file: "dlm-felsen",
        type_name: "adv:AX_FelsenFelsblockFelsnadel",
        kinds: BOTH_KINDS,
        shape_types: &["Relief_REL01_P", "Relief_REL01_L", "Relief_REL01_F"],
    },
    NasLayer {
        file: "dlm-hoehle",
        type_name: "adv:AX_Hoehleneingang",
        kinds: BOTH_KINDS,
        shape_types: &["Relief_REL01_P"],
    },
    NasLayer {
        file: "dlm-gewaessermerkmal",
        type_name: "adv:AX_Gewaessermerkmal",
        kinds: BOTH_KINDS,
        shape_types: &[
            "Gewaesser_GEW02_P",
            "Gewaesser_GEW02_L",
            "Gewaesser_GEW02_F",
        ],
    },
    NasLayer {
        file: "dlm-damm",
        type_name: "adv:AX_DammWallDeich",
        kinds: BOTH_KINDS,
        shape_types: &["Relief_REL01_L", "Relief_REL01_F"],
    },
    NasLayer {
        file: "dlm-turm",
        type_name: "adv:AX_Turm",
        kinds: BOTH_KINDS,
        shape_types: &["Siedlungen_SIE05_P", "Siedlungen_SIE05_F"],
    },
    NasLayer {
        file: "dlm-gewaesserachse",
        type_name: "adv:AX_Gewaesserachse",
        kinds: BOTH_KINDS,
        shape_types: &["Gewaesser_GEW01_L"],
    },
    // The paths of the model, for the forest map: candidates where OpenStreetMap has no path
    // (the user's decision of 2026-11-14). In a town OpenStreetMap and the traffic areas of the
    // land use have them.
    NasLayer {
        file: "dlm-weg",
        type_name: "adv:AX_WegPfadSteig",
        kinds: FOREST_ONLY,
        shape_types: &["Verkehr_VER02_L"],
    },
    NasLayer {
        file: "dlm-fahrweg",
        type_name: "adv:AX_Fahrwegachse",
        kinds: FOREST_ONLY,
        shape_types: &["Verkehr_VER02_L"],
    },
];

/// The `freemapper:source` of the objects of the layer stored as `file`: `alkis-nas/<file>` for
/// the cadastre, `atkis-dlm/<name>` for the landscape model.
pub fn layer_source(file: &str) -> String {
    match file.strip_prefix(NasModel::DLM_PREFIX) {
        Some(name) => format!("atkis-dlm/{name}"),
        None => format!("alkis-nas/{file}"),
    }
}

/// How often an area is split into quadrants when an answer is cut at the cap: 4 levels, down
/// to 1/256 of the area.
pub const NAS_SPLIT_MAX_DEPTH: u32 = 4;

/// The largest angle one straight piece of a densified arc spans.
pub const ARC_STEP_DEG: f64 = 10.0;

/// The NAS layers `kind` uses.
pub fn nas_layers(kind: MapKind) -> impl Iterator<Item = &'static NasLayer> {
    NAS_LAYERS.iter().filter(move |l| l.kinds.contains(&kind))
}

/// One NAS answer: its features as GeoJSON (in the service's CRS), the features it could not
/// read (`<gml:id> (<type>): <why>`), and its `numberMatched` (`None`: "unknown") and
/// `numberReturned` (the members counted when the attribute is missing).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NasAnswer {
    pub features: Vec<Value>,
    pub skipped: Vec<String>,
    pub matched: Option<usize>,
    pub returned: usize,
}

/// The features of a NAS `wfs:FeatureCollection`. Each GeoJSON feature has `id` = `gml:id` and
/// the properties `oid` (= `gml:id`), `nas_type` (the AdV feature type, e.g.
/// `AX_Vegetationsmerkmal`), every simple property as text (codes such as `bauwerksfunktion`
/// `1740`; a property with one nested value, such as `objekthoehe`, gets that value), `beginnt`
/// (the date of `lebenszeitintervall/beginnt`) and `gehoert_zu` (the oid an `xlink:href` of a
/// `gehoertZu…` property points to). An answer that is not a collection (an exception report,
/// an HTML page) is an error; a feature whose geometry it cannot read is skipped and listed.
pub fn parse_nas_gml(text: &str) -> Result<NasAnswer, AlkisError> {
    parse_gml(text, NasSchema::Nas)
}

/// The features of an answer in the AdV Shape schema (ADR 0147) as [`parse_nas_gml`] gives them:
/// `nas_type` from `objart_txt`, `id` and `oid` from `objid`, `beginnt` from `beginn`, and the
/// codes and the name under their NAS names ([`SHAPE_NAMES`]).
pub fn parse_shape_gml(text: &str) -> Result<NasAnswer, AlkisError> {
    let mut answer = parse_gml(text, NasSchema::Shape)?;
    answer.features = answer.features.into_iter().map(from_shape).collect();
    Ok(answer)
}

/// The answer of `service`, read as its schema.
fn parse_answer(text: &str, schema: NasSchema) -> Result<NasAnswer, AlkisError> {
    match schema {
        NasSchema::Nas => parse_nas_gml(text),
        NasSchema::Shape => parse_shape_gml(text),
        NasSchema::ForestRoads => parse_forest_roads(text),
    }
}

/// A road class of the forest road network: its name, the AdV type and the codes.
type ForestRoadClass = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// The classes of the forest road network of the Saarland (`WKLASSE`, ADR 0155) with the AdV
/// type and the codes the rules of the landscape model read: a main road for trucks is a main
/// farm road (5211), a side road for trucks a farm road with a firm surface (5212, 1000), the
/// others a farm road without a surface (5212), a footway a footpath (1103). Machine roads and
/// skidding lanes are not paths and stay out.
const FOREST_ROAD_CLASSES: [ForestRoadClass; 5] = [
    ("Hauptweg LKW", "AX_Fahrwegachse", &[("funktion", "5211")]),
    (
        "Nebenweg LKW",
        "AX_Fahrwegachse",
        &[("funktion", "5212"), ("befestigung", "1000")],
    ),
    (
        "Nebenweg LKW (eingeschränkt nutzbar)",
        "AX_Fahrwegachse",
        &[("funktion", "5212")],
    ),
    ("Waldweg PKW", "AX_Fahrwegachse", &[("funktion", "5212")]),
    ("Fußweg", "AX_WegPfadSteig", &[("art", "1103")]),
];

/// The features of a GeoJSON answer of the forest road network (ADR 0155) as
/// [`parse_nas_gml`] gives them: `nas_type` and the codes from the road class
/// (`FOREST_ROAD_CLASSES`), `oid` and `id` from `GmlID`. A road of another class is left out
/// and still counts as returned, because the cap of the service is on the answer.
pub fn parse_forest_roads(text: &str) -> Result<NasAnswer, AlkisError> {
    let answer: Value = serde_json::from_str(text).map_err(|e| {
        invalid(format!(
            "not a GeoJSON FeatureCollection ({e}): {}",
            one_line(text.trim_start(), 80)
        ))
    })?;
    let Some(members) = answer["features"].as_array() else {
        return Err(invalid(format!(
            "not a GeoJSON FeatureCollection: {}",
            one_line(text.trim_start(), 80)
        )));
    };
    let mut features = Vec::new();
    for member in members {
        let properties = &member["properties"];
        let Some(class) = properties["WKLASSE"].as_str() else {
            continue;
        };
        let Some((_, nas_type, codes)) = FOREST_ROAD_CLASSES
            .iter()
            .find(|(known, ..)| *known == class)
        else {
            continue;
        };
        let Some(oid) = properties["GmlID"].as_str() else {
            continue;
        };
        let mut mapped = serde_json::Map::new();
        mapped.insert("oid".into(), oid.into());
        mapped.insert("nas_type".into(), (*nas_type).into());
        for (name, value) in *codes {
            mapped.insert((*name).into(), (*value).into());
        }
        features.push(serde_json::json!({
            "type": "Feature",
            "id": oid,
            "geometry": member["geometry"],
            "properties": mapped,
        }));
    }
    Ok(NasAnswer {
        features,
        skipped: Vec::new(),
        matched: None,
        returned: members.len(),
    })
}

/// The Shape names of the properties the rules read, with their NAS names.
pub const SHAPE_NAMES: [(&str, &str); 5] = [
    ("bwf", "bauwerksfunktion"),
    ("bws", "bewuchs"),
    ("fkt", "funktion"),
    ("bef", "befestigung"),
    ("nam", "name"),
];

/// A feature of a Shape answer with the properties of a NAS one.
fn from_shape(mut feature: Value) -> Value {
    let Some(properties) = feature["properties"].as_object_mut() else {
        return feature;
    };
    if let Some(nas_type) = properties.remove("objart_txt") {
        properties.insert("nas_type".into(), nas_type);
    }
    if let Some(Value::String(oid)) = properties.remove("objid") {
        properties.insert("oid".into(), oid.clone().into());
        feature["id"] = oid.into();
    }
    let properties = feature["properties"].as_object_mut().expect("an object");
    if let Some(Value::String(begin)) = properties.remove("beginn") {
        let date: String = begin.chars().take(10).collect();
        properties.insert("beginnt".into(), date.into());
    }
    for (short, name) in SHAPE_NAMES {
        if let Some(value) = properties.remove(short) {
            properties.insert(name.into(), value);
        }
    }
    feature
}

/// [`parse_nas_gml`] with the geometry in the property of `schema`.
fn parse_gml(text: &str, schema: NasSchema) -> Result<NasAnswer, AlkisError> {
    use quick_xml::events::Event;
    let geometry = match schema {
        NasSchema::Nas => "position",
        NasSchema::Shape => "msGeometry",
        NasSchema::ForestRoads => unreachable!("a GeoJSON answer has its own reader"),
    };
    let refused = || {
        if is_ogc_report(text.as_bytes()) {
            let detail = ogc_exception(text.as_bytes()).unwrap_or_default();
            return invalid(format!("exception report: {detail}"));
        }
        invalid(format!(
            "not a WFS FeatureCollection: {}",
            one_line(text.trim_start(), 80)
        ))
    };
    let mut reader = quick_xml::Reader::from_str(text);
    let mut answer = NasAnswer::default();
    let mut members = 0;
    let mut returned = None;
    // Local names of the open elements below the collection's root: `member`, the feature,
    // its property, and what the property holds.
    let mut path: Vec<String> = Vec::new();
    let mut root_seen = false;
    let mut root_closed = false;
    let mut feature: Option<NasFeature> = None;
    let mut text_buf = String::new();
    loop {
        let event = reader
            .read_event()
            .map_err(|e| invalid(format!("GML: {e}")))?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let name = local(e.name().as_ref());
                // By local name: `gml:id` and `xlink:href` whatever the prefixes are.
                let attribute = |key: &str| {
                    e.attributes()
                        .flatten()
                        .find(|a| local(a.key.as_ref()) == key)
                        .map(|a| a.value.to_string())
                };
                if !root_seen {
                    if name != "FeatureCollection" {
                        return Err(refused());
                    }
                    root_seen = true;
                    answer.matched = attribute("numberMatched").and_then(|m| m.parse().ok());
                    returned = attribute("numberReturned").and_then(|r| r.parse().ok());
                    if empty {
                        break;
                    }
                    continue;
                }
                let depth = path.len();
                match (depth, feature.as_mut()) {
                    // wfs:member / <AX_…>; wfs:boundedBy holds no feature.
                    (1, None) if path[0] == "member" => {
                        members += 1;
                        let started =
                            NasFeature::new(attribute("id").unwrap_or_default(), name.clone());
                        if empty {
                            // A feature without any property.
                            answer.skipped.extend(started.into_geojson().err());
                        } else {
                            feature = Some(started);
                        }
                    }
                    (2, Some(f)) => {
                        f.leaves = 0;
                        f.leaf.clear();
                        if name == geometry {
                            f.has_position = true;
                        }
                        if name.starts_with("gehoertZu")
                            && let Some(href) = attribute("href")
                        {
                            let oid = href.strip_prefix(OID_URN).unwrap_or(&href);
                            f.properties
                                .entry(RELATION_KEY)
                                .or_insert_with(|| Value::from(oid));
                        }
                    }
                    (3.., Some(f)) if path[2] == geometry => {
                        f.geometry.open(&name, depth, &attribute);
                        if empty {
                            f.geometry.close(&name, depth, "");
                        }
                    }
                    _ => {}
                }
                text_buf.clear();
                if !empty {
                    path.push(name);
                }
            }
            Event::CData(t) => text_buf.push_str(&t.into_inner()),
            Event::Text(t) => text_buf.push_str(t.as_ref()),
            Event::GeneralRef(r) => text_buf.extend(resolve_entity(r.as_ref())),
            Event::End(_) => {
                let Some(name) = path.pop() else {
                    root_closed = true;
                    continue;
                };
                let depth = path.len();
                if let Some(f) = feature.as_mut() {
                    let value = text_buf.trim();
                    match depth {
                        1 => {
                            if let Some(done) = feature.take() {
                                match done.into_geojson() {
                                    Ok(geojson) => answer.features.push(geojson),
                                    Err(why) => answer.skipped.push(why),
                                }
                            }
                        }
                        3.. if path[2] == geometry => f.geometry.close(&name, depth, value),
                        _ => {
                            if name == "beginnt" {
                                let date: String = value.chars().take(10).collect();
                                f.properties.insert("beginnt".into(), date.into());
                            } else if !value.is_empty() {
                                f.leaves += 1;
                                f.leaf = value.to_string();
                            }
                            // A property with one value, directly or nested (`objekthoehe`).
                            if depth == 2
                                && f.leaves == 1
                                && !NOT_PROPERTIES.contains(&name.as_str())
                            {
                                let leaf = std::mem::take(&mut f.leaf);
                                f.properties.entry(name).or_insert_with(|| leaf.into());
                            }
                        }
                    }
                }
                text_buf.clear();
            }
            Event::Eof if root_seen && !root_closed => {
                return Err(invalid("the answer is cut off before its end"));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !root_seen {
        return Err(refused());
    }
    answer.returned = returned.unwrap_or(members);
    Ok(answer)
}

/// The prefix of an AdV object id in an `xlink:href`.
const OID_URN: &str = "urn:adv:oid:";
/// The property that holds the oid a `gehoertZu…` relation points to.
const RELATION_KEY: &str = "gehoert_zu";
/// Direct children of a NAS feature that are not stored as properties: the object id, the
/// version interval (its `beginnt` is), the model, the occasion, the quality notes and the
/// geometry (`msGeometry` in the Shape schema).
const NOT_PROPERTIES: [&str; 8] = [
    "identifier",
    "lebenszeitintervall",
    "modellart",
    "anlass",
    "qualitaetsangaben",
    "position",
    "boundedBy",
    "msGeometry",
];

/// The GML elements of `position` the reader knows; anything else (clothoids, splines,
/// B-splines, …) is not read, and the feature is listed as skipped instead.
const GEOMETRY_ELEMENTS: [&str; 27] = [
    "Point",
    "pos",
    "posList",
    "LineString",
    "Curve",
    "CompositeCurve",
    "MultiCurve",
    "OrientableCurve",
    "baseCurve",
    "curveMember",
    "segments",
    "LineStringSegment",
    "Arc",
    "ArcString",
    "Circle",
    "Surface",
    "CompositeSurface",
    "MultiSurface",
    "surfaceMember",
    "patches",
    "PolygonPatch",
    "Polygon",
    "exterior",
    "interior",
    "Ring",
    "LinearRing",
    "curveMembers",
];

/// One feature while it is read.
struct NasFeature {
    id: String,
    nas_type: String,
    properties: Map<String, Value>,
    /// The values seen in the open property so far, and the last of them.
    leaves: usize,
    leaf: String,
    has_position: bool,
    geometry: GeometryBuilder,
}

impl NasFeature {
    fn new(id: String, nas_type: String) -> Self {
        let mut properties = Map::new();
        properties.insert("oid".into(), id.clone().into());
        properties.insert("nas_type".into(), nas_type.clone().into());
        Self {
            id,
            nas_type,
            properties,
            leaves: 0,
            leaf: String::new(),
            has_position: false,
            geometry: GeometryBuilder::default(),
        }
    }

    /// The GeoJSON feature, or why it was skipped (`<gml:id> (<type>): <why>`).
    fn into_geojson(self) -> Result<Value, String> {
        let why = |why: &str| format!("{} ({}): {why}", self.id, self.nas_type);
        if !self.has_position {
            return Err(why("no geometry"));
        }
        let geometry = self.geometry.finish().map_err(|e| why(&e))?;
        Ok(serde_json::json!({
            "type": "Feature",
            "id": self.id,
            "geometry": geometry,
            "properties": self.properties,
        }))
    }
}

type Point = [f64; 2];

/// The geometry of one `position` while it is read: curve pieces (segments in reading order),
/// the polygons built from closed rings, or a point.
#[derive(Default)]
struct GeometryBuilder {
    /// Coordinates of the open coordinate list(s) of a segment, ring or point.
    coords: Vec<Point>,
    /// Curve pieces not yet in a ring.
    pieces: Vec<Vec<Point>>,
    /// Where the pieces of each open ring start.
    rings: Vec<usize>,
    /// Open `OrientableCurve`s: where their pieces start and whether they run backwards.
    orientations: Vec<(usize, bool)>,
    /// `srsDimension` of open elements, by path depth.
    dimensions: Vec<(usize, usize)>,
    polygons: Vec<Vec<Vec<Point>>>,
    point: Option<Point>,
    /// Why the geometry cannot be read.
    error: Option<String>,
}

impl GeometryBuilder {
    fn fail(&mut self, why: String) {
        self.error.get_or_insert(why);
    }

    fn open(&mut self, name: &str, depth: usize, attribute: &dyn Fn(&str) -> Option<String>) {
        if !GEOMETRY_ELEMENTS.contains(&name) {
            self.fail(format!("unsupported GML element {name}"));
            return;
        }
        if let Some(dimension) = attribute("srsDimension") {
            match dimension.parse::<usize>() {
                Ok(d) if d >= 2 => self.dimensions.push((depth, d)),
                _ => self.fail(format!("srsDimension {}", one_line(&dimension, 20))),
            }
        }
        match name {
            "Polygon" | "PolygonPatch" => self.polygons.push(Vec::new()),
            "Ring" | "LinearRing" => self.rings.push(self.pieces.len()),
            "OrientableCurve" => {
                let backwards = attribute("orientation").is_some_and(|o| o == "-");
                self.orientations.push((self.pieces.len(), backwards));
            }
            _ => {}
        }
    }

    fn close(&mut self, name: &str, depth: usize, text: &str) {
        if self.error.is_some() {
            return;
        }
        match name {
            "posList" | "pos" => {
                let dimension = self.dimensions.last().map_or(2, |&(_, d)| d);
                let numbers: Result<Vec<f64>, _> =
                    text.split_ascii_whitespace().map(str::parse).collect();
                match numbers {
                    Ok(numbers) if numbers.len().is_multiple_of(dimension) => self
                        .coords
                        .extend(numbers.chunks_exact(dimension).map(|c| [c[0], c[1]])),
                    _ => self.fail(format!("unreadable {name}")),
                }
            }
            "LineStringSegment" | "LineString" | "LinearRing" => {
                let piece = std::mem::take(&mut self.coords);
                self.pieces.push(piece);
            }
            "Arc" | "ArcString" | "Circle" => {
                let given = std::mem::take(&mut self.coords);
                match densify_arcs(&given, name == "Circle") {
                    Some(piece) => self.pieces.push(piece),
                    None => self.fail(format!("{name} of {} points", given.len())),
                }
            }
            "Point" => self.point = std::mem::take(&mut self.coords).first().copied(),
            "OrientableCurve" => {
                if let Some((start, true)) = self.orientations.pop() {
                    self.pieces[start..].reverse();
                    self.pieces[start..].iter_mut().for_each(|p| p.reverse());
                }
            }
            _ => {}
        }
        if matches!(name, "Ring" | "LinearRing") {
            self.close_ring();
        }
        self.dimensions.retain(|&(d, _)| d < depth);
    }

    /// The pieces of the open ring as one closed ring of the last polygon.
    fn close_ring(&mut self) {
        let start = self.rings.pop().unwrap_or(0);
        let mut ring = join(self.pieces.drain(start..));
        if ring.first() != ring.last() {
            ring.push(ring[0]);
        }
        if ring.len() < 4 {
            self.fail(format!("ring of {} points", ring.len()));
            return;
        }
        match self.polygons.last_mut() {
            Some(polygon) => polygon.push(ring),
            None => self.polygons.push(vec![ring]),
        }
    }

    /// The GeoJSON geometry: a Point, a (Multi)Polygon of the rings, or a (Multi)LineString of
    /// the pieces (pieces that touch end to start make one line).
    fn finish(mut self) -> Result<Value, String> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if let Some([e, n]) = self.point {
            return Ok(serde_json::json!({ "type": "Point", "coordinates": [e, n] }));
        }
        self.polygons.retain(|p| !p.is_empty());
        match self.polygons.len() {
            0 => {}
            1 => {
                let polygon = self.polygons.pop();
                return Ok(serde_json::json!({ "type": "Polygon", "coordinates": polygon }));
            }
            _ => {
                return Ok(
                    serde_json::json!({ "type": "MultiPolygon", "coordinates": self.polygons }),
                );
            }
        }
        let mut lines: Vec<Vec<Point>> = Vec::new();
        let pieces = self.pieces.into_iter().map(|p| join([p]));
        for piece in pieces.filter(|p| !p.is_empty()) {
            match lines.last_mut() {
                Some(line) if line.last() == piece.first() => line.extend(&piece[1..]),
                _ => lines.push(piece),
            }
        }
        lines.retain(|l| l.len() >= 2);
        match lines.len() {
            0 => Err("no geometry".to_string()),
            1 => Ok(serde_json::json!({ "type": "LineString", "coordinates": lines[0] })),
            _ => Ok(serde_json::json!({ "type": "MultiLineString", "coordinates": lines })),
        }
    }
}

/// `pieces` end to end as one point list, without the doubled point where one ends and the next
/// starts (or any other point repeated in a row).
fn join(pieces: impl IntoIterator<Item = Vec<Point>>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for p in pieces.into_iter().flatten() {
        if out.last() != Some(&p) {
            out.push(p);
        }
    }
    out
}

/// The arcs through `given` (start, middle, end; an `ArcString` chains them, each end the next
/// start) as one line with pieces of at most [`ARC_STEP_DEG`], from the start to the end through
/// the middle points; `full` (`gml:Circle`): the whole circle through the three points, back to
/// the first. Three points on a line are a straight line. `None` for a wrong number of points.
fn densify_arcs(given: &[Point], full: bool) -> Option<Vec<Point>> {
    if full && given.len() != 3 || given.len() < 3 || given.len().is_multiple_of(2) {
        return None;
    }
    let mut out = vec![given[0]];
    for triple in given.windows(3).step_by(2) {
        out.extend(arc(triple[0], triple[1], triple[2], full));
    }
    Some(out)
}

/// The points of the arc from `a` through `b` to `c` after `a`, ending exactly on `c` (on `a`
/// when `full`).
fn arc(a: Point, b: Point, c: Point, full: bool) -> Vec<Point> {
    use std::f64::consts::TAU;
    // Relative to `a`: UTM coordinates squared lose precision.
    let (bx, by) = (b[0] - a[0], b[1] - a[1]);
    let (cx, cy) = (c[0] - a[0], c[1] - a[1]);
    let cross = bx * cy - by * cx;
    let scale = (bx * bx + by * by).max(cx * cx + cy * cy);
    if cross.abs() <= 1e-12 * scale {
        return if full { vec![b, a] } else { vec![b, c] };
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let ux = (cy * b2 - by * c2) / (2.0 * cross);
    let uy = (bx * c2 - cx * b2) / (2.0 * cross);
    let radius = ux.hypot(uy);
    let start = (-uy).atan2(-ux);
    // A positive cross product turns counter-clockwise from `a` over `b` to `c`.
    let sweep = if full {
        TAU.copysign(cross)
    } else {
        let ccw = ((cy - uy).atan2(cx - ux) - start).rem_euclid(TAU);
        if cross > 0.0 { ccw } else { ccw - TAU }
    };
    let steps = (sweep.abs() / ARC_STEP_DEG.to_radians() - 1e-9)
        .ceil()
        .max(1.0) as usize;
    let mut points: Vec<Point> = (1..steps)
        .map(|i| {
            let angle = start + sweep * i as f64 / steps as f64;
            [
                a[0] + ux + radius * angle.cos(),
                a[1] + uy + radius * angle.sin(),
            ]
        })
        .collect();
    points.push(if full { a } else { c });
    points
}

/// The element name without its namespace prefix.
fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or_default().to_string()
}

/// The features of one NAS layer, from every service of the area, in the map's CRS.
#[derive(Debug, Clone, PartialEq)]
pub struct NasFeatures {
    pub features: Vec<Value>,
    /// Features no geometry could be read for, as [`NasAnswer::skipped`].
    pub skipped: Vec<String>,
    /// The adapters of the states whose services were asked.
    pub regions: Vec<AdapterId>,
}

/// One NAS layer as fetched; an empty `features` is a layer without objects in the area.
#[derive(Debug)]
pub struct FetchedNasLayer {
    pub layer: &'static NasLayer,
    pub features: Result<NasFeatures, FetchError>,
}

/// The NAS layers of `kind` for `area` from `services`: the layers that at least one of them
/// serves, each from the services that serve it. A layer that fails does not stop the others; one
/// service that fails fails the layer (a half-filled file would pass for complete). Features two
/// services or two quadrants both return (same `gml:id`) are kept once. Each answer streams into
/// a file `part` names right before the download (removed afterwards), so an oversized one is
/// stopped while it is read.
pub fn fetch_layers_from(
    fetcher: &dyn Fetcher,
    services: &[&NasService],
    area: &FetchArea,
    kind: MapKind,
    part: PartFile,
) -> Vec<FetchedNasLayer> {
    let services: Vec<(&NasService, &dyn Fetcher)> =
        services.iter().map(|service| (*service, fetcher)).collect();
    fetch_layers_through(&services, area, kind, part)
}

/// [`fetch_layers_from`] with a fetcher per service: the services of adapters that are held to
/// different hosts are each asked through their own.
pub fn fetch_layers_through(
    services: &[(&NasService, &dyn Fetcher)],
    area: &FetchArea,
    kind: MapKind,
    part: PartFile,
) -> Vec<FetchedNasLayer> {
    nas_layers(kind)
        .filter_map(|layer| {
            let serving: Vec<(&NasService, &dyn Fetcher)> = services
                .iter()
                .copied()
                .filter(|(service, _)| service.serves(layer.file))
                .collect();
            (!serving.is_empty()).then(|| FetchedNasLayer {
                layer,
                features: fetch_layer(&serving, layer, area, part),
            })
        })
        .collect()
}

/// `layer` from each of `services`, reprojected into the map's CRS.
fn fetch_layer(
    services: &[(&NasService, &dyn Fetcher)],
    layer: &NasLayer,
    area: &FetchArea,
    part: PartFile,
) -> Result<NasFeatures, FetchError> {
    let mut seen = HashSet::new();
    let mut fetched = NasFeatures {
        features: Vec::new(),
        skipped: Vec::new(),
        regions: Vec::new(),
    };
    for &(service, fetcher) in services {
        let mut answer = NasAnswer::default();
        let bbox = area.bbox_for(service.crs);
        let own_type = [service.type_name.as_deref().unwrap_or_default()];
        let type_names: &[&str] = match service.schema {
            NasSchema::Nas => std::slice::from_ref(&layer.type_name),
            NasSchema::Shape => layer.shape_types,
            NasSchema::ForestRoads => &own_type,
        };
        for type_name in type_names {
            let request = Request {
                fetcher,
                service,
                type_name,
                part,
            };
            fetch_split(&request, &bbox, 0, &mut seen, &mut answer)?;
        }
        if service.schema != NasSchema::Nas {
            // A Shape type holds other AdV types too, and the road network both of the layers
            // of the paths.
            let own = layer.type_name.trim_start_matches("adv:");
            answer
                .features
                .retain(|f| f["properties"]["nas_type"] == own);
        }
        fetched.features.extend(
            answer
                .features
                .into_iter()
                .map(|f| reproject_feature(f, service.crs, area.crs)),
        );
        fetched.skipped.extend(answer.skipped);
        fetched.regions.push(service.region.clone());
    }
    Ok(fetched)
}

/// All `type_name` features of `service` in `bbox` (in the service's CRS) and the skipped ones.
/// An answer cut at the cap (`numberReturned < numberMatched`, or `numberMatched` unknown and
/// `numberReturned >= max_count`) is asked again in four quadrants, at most
/// [`NAS_SPLIT_MAX_DEPTH`] levels deep, and so is an answer larger than `max_bytes`. Answers
/// stream into the file `part` names right before each download.
pub fn fetch_nas_type(
    fetcher: &dyn Fetcher,
    service: &NasService,
    type_name: &str,
    bbox: &BoundingBox,
    part: PartFile,
) -> Result<NasAnswer, FetchError> {
    let request = Request {
        fetcher,
        service,
        type_name,
        part,
    };
    let mut answer = NasAnswer::default();
    fetch_split(&request, bbox, 0, &mut HashSet::new(), &mut answer)?;
    answer.matched = Some(answer.features.len() + answer.skipped.len());
    answer.returned = answer.features.len() + answer.skipped.len();
    Ok(answer)
}

/// Names the partial file of the next download, and checks its folder, right before it: a new
/// name each time (concurrent fetches of one project never share one), and an error when the
/// folder may not be written (it then fails the type without a request).
pub type PartFile<'a> = &'a dyn Fn() -> Result<PathBuf, FetchError>;

/// What one type is asked for, and where its answers stream to.
struct Request<'a> {
    fetcher: &'a dyn Fetcher,
    service: &'a NasService,
    type_name: &'a str,
    part: PartFile<'a>,
}

/// [`fetch_nas_type`] for `bbox` at split level `depth`, adding to `out` the features whose
/// `gml:id` is not in `seen` yet.
fn fetch_split(
    request: &Request,
    bbox: &BoundingBox,
    depth: u32,
    seen: &mut HashSet<String>,
    out: &mut NasAnswer,
) -> Result<(), FetchError> {
    let service = request.service;
    let answer = match get_answer(request, bbox) {
        Err(FetchError::TooLarge { .. }) if depth < NAS_SPLIT_MAX_DEPTH => {
            for quadrant in quadrants(bbox) {
                fetch_split(request, &quadrant, depth + 1, seen, out)?;
            }
            return Ok(());
        }
        answer => answer?,
    };
    let cut = match answer.matched {
        Some(matched) => answer.returned < matched,
        None => answer.returned >= service.max_count,
    };
    if cut {
        if depth >= NAS_SPLIT_MAX_DEPTH {
            let of = answer
                .matched
                .map_or_else(|| "an unknown number of".to_string(), |m| m.to_string());
            return Err(FetchError::Alkis(invalid(format!(
                "{} returned {} of {of} features; choose a smaller area",
                service.name, answer.returned
            ))));
        }
        for quadrant in quadrants(bbox) {
            fetch_split(request, &quadrant, depth + 1, seen, out)?;
        }
        return Ok(());
    }
    for feature in answer.features {
        // An object without an id is known by all it says: two quadrants return the same.
        let key = match feature["id"].as_str() {
            Some(id) if !id.is_empty() => id.to_string(),
            _ => feature.to_string(),
        };
        if seen.insert(key) {
            out.features.push(feature);
        }
    }
    for skipped in answer.skipped {
        if !out.skipped.contains(&skipped) {
            out.skipped.push(skipped);
        }
    }
    Ok(())
}

/// One GetFeature in `bbox`, read: retried like every download, but an exception report (the type
/// has no geometry, the request is refused) and an answer over `max_bytes` are not asked again.
fn get_answer(request: &Request, bbox: &BoundingBox) -> Result<NasAnswer, FetchError> {
    let Request {
        fetcher,
        service,
        type_name,
        part,
    } = *request;
    let url = service.get_feature_url(type_name, bbox);
    let name = &service.name;
    let part = part()?;
    get_limited_with_retries(fetcher, &url, &part, service.max_bytes, |bytes| {
        if is_ogc_report(bytes) {
            return Err(FetchError::Refused {
                url: url.clone(),
                status: 200,
                detail: ogc_exception(bytes),
            });
        }
        let text = crate::xml::decode(bytes)
            .map_err(|e| FetchError::Alkis(invalid(format!("{url}: {e}"))))?;
        parse_answer(&text, service.schema)
            .map_err(|e| FetchError::Alkis(invalid(format!("{url}: {}", e.message))))
    })
    .map_err(|e| match e {
        FetchError::Refused { status, detail, .. } => {
            let detail = detail.map(|d| format!(": {d}")).unwrap_or_default();
            let what = if status == 200 {
                "an exception report".to_string()
            } else {
                format!("a refusal (HTTP {status})")
            };
            FetchError::Alkis(invalid(format!(
                "{name} answered {type_name} with {what}{detail}"
            )))
        }
        e => e,
    })
}

/// The four quarters of `bbox`.
fn quadrants(bbox: &BoundingBox) -> [BoundingBox; 4] {
    let mid_e = (bbox.min_e + bbox.max_e) / 2.0;
    let mid_n = (bbox.min_n + bbox.max_n) / 2.0;
    let part = |min_e, min_n, max_e, max_n| BoundingBox {
        min_e,
        min_n,
        max_e,
        max_n,
    };
    [
        part(bbox.min_e, bbox.min_n, mid_e, mid_n),
        part(mid_e, bbox.min_n, bbox.max_e, mid_n),
        part(bbox.min_e, mid_n, mid_e, bbox.max_n),
        part(mid_e, mid_n, bbox.max_e, bbox.max_n),
    ]
}

#[cfg(any(test, feature = "testing"))]
pub mod test_support {
    pub const SONSTIGES_BAUWERK: &str =
        include_str!("../../../tests/fixtures/brandenburg-nas-sonstiges-bauwerk.gml");
    pub const VEGETATION: &str =
        include_str!("../../../tests/fixtures/brandenburg-nas-vegetation.gml");
    pub const STRUKTURLINIE: &str =
        include_str!("../../../tests/fixtures/brandenburg-nas-strukturlinie.gml");

    /// A NAS answer with `numberMatched` = `matched` and one line feature per id.
    pub fn answer(matched: &str, ids: &[&str]) -> String {
        let members: String = ids
            .iter()
            .map(|id| {
                format!(
                    r#"<wfs:member><AX_SonstigesBauwerkOderSonstigeEinrichtung gml:id="{id}"><position><gml:LineString><gml:posList>366300 5807200 366310 5807210</gml:posList></gml:LineString></position><bauwerksfunktion>1740</bauwerksfunktion></AX_SonstigesBauwerkOderSonstigeEinrichtung></wfs:member>"#
                )
            })
            .collect();
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?><wfs:FeatureCollection numberReturned="{}" numberMatched="{matched}" xmlns="http://www.adv-online.de/namespaces/adv/gid/7.1" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:xlink="http://www.w3.org/1999/xlink">{members}</wfs:FeatureCollection>"#,
            ids.len()
        )
    }

    /// The empty answer of a layer without objects in the area (a self-closing collection).
    pub const EMPTY: &str = r#"<?xml version="1.0" encoding="utf-8"?><wfs:FeatureCollection numberReturned="0" numberMatched="0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:wfs="http://www.opengis.net/wfs/2.0"/>"#;

    /// An exception report as the service sends it for a type without geometry.
    pub const EXCEPTION: &str = r#"<?xml version="1.0" encoding="UTF-8"?><ows:ExceptionReport xmlns:ows="http://www.opengis.net/ows/1.1" version="2.0.0"><ows:Exception exceptionCode="InvalidParameterValue" locator="typeNames"><ows:ExceptionText>no geometry property</ows:ExceptionText></ows:Exception></ows:ExceptionReport>"#;
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use freemapper_adapter_api::geometry::RegionBox;
    use std::path::PathBuf;

    /// Sanssouci, Potsdam (EPSG:25833), where the fixtures come from.
    const SANSSOUCI: BoundingBox = BoundingBox {
        min_e: 366_200.0,
        min_n: 5_807_100.0,
        max_e: 367_100.0,
        max_n: 5_807_700.0,
    };

    /// A collection with the members `members` (GML text).
    fn collection(members: &str) -> String {
        format!(
            r#"<wfs:FeatureCollection numberReturned="1" numberMatched="1" xmlns="http://www.adv-online.de/namespaces/adv/gid/7.1" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:xlink="http://www.w3.org/1999/xlink">{members}</wfs:FeatureCollection>"#
        )
    }

    /// One `AX_SonstigesBauwerkOderSonstigeEinrichtung` member with `position` = `geometry`.
    fn member(id: &str, geometry: &str) -> String {
        format!(
            r#"<wfs:member><AX_SonstigesBauwerkOderSonstigeEinrichtung gml:id="{id}"><position>{geometry}</position><bauwerksfunktion>1740</bauwerksfunktion></AX_SonstigesBauwerkOderSonstigeEinrichtung></wfs:member>"#
        )
    }

    fn points(geometry: &Value) -> Vec<[f64; 2]> {
        geometry["coordinates"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
            .collect()
    }

    fn by_id<'a>(answer: &'a NasAnswer, id: &str) -> &'a Value {
        answer
            .features
            .iter()
            .find(|f| f["id"] == id)
            .unwrap_or_else(|| panic!("{id} in {:?}", answer.skipped))
    }

    #[test]
    fn nas_curve_with_arc_becomes_line() {
        // A half circle of radius 10 through its top: densified in steps of 10°, the right way
        // round (every point above the chord), ending exactly on the last point.
        let (e, n) = (366_400.0, 5_807_400.0);
        let arc = |p: [f64; 6]| {
            format!(
                "<gml:Curve><gml:segments><gml:Arc><gml:posList>{} {} {} {} {} {}</gml:posList></gml:Arc></gml:segments></gml:Curve>",
                e + p[0],
                n + p[1],
                e + p[2],
                n + p[3],
                e + p[4],
                n + p[5]
            )
        };
        let top = member("DEBBAL0000000001", &arc([-10.0, 0.0, 0.0, 10.0, 10.0, 0.0]));
        let bottom = member(
            "DEBBAL0000000002",
            &arc([10.0, 0.0, 0.0, -10.0, -10.0, 0.0]),
        );
        let parsed = parse_nas_gml(&collection(&(top + &bottom))).unwrap();
        for (id, side) in [("DEBBAL0000000001", 1.0), ("DEBBAL0000000002", -1.0)] {
            let line = &by_id(&parsed, id)["geometry"];
            assert_eq!(line["type"], "LineString");
            let line = points(line);
            assert_eq!(line.len(), 19, "180° in 18 pieces: {line:?}");
            assert_eq!(line[0], [e - 10.0 * side, n]);
            assert_eq!(line[18], [e + 10.0 * side, n]);
            for p in &line {
                let r = (p[0] - e).hypot(p[1] - n);
                assert!((r - 10.0).abs() < 1e-6, "{p:?} on the circle");
                assert!(
                    (p[1] - n) * side >= -1e-9,
                    "{p:?} on the side of the middle point"
                );
            }
        }
        // A full circle (`gml:Circle`) closes on its first point.
        let circle = member(
            "DEBBAL0000000003",
            &format!(
                "<gml:Curve><gml:segments><gml:Circle><gml:posList>{} {n} {e} {} {} {n}</gml:posList></gml:Circle></gml:segments></gml:Curve>",
                e - 5.0,
                n + 5.0,
                e + 5.0
            ),
        );
        let parsed = parse_nas_gml(&collection(&circle)).unwrap();
        let ring = points(&by_id(&parsed, "DEBBAL0000000003")["geometry"]);
        assert_eq!(ring.len(), 37);
        assert_eq!(ring[0], ring[36]);
        // A curve used backwards runs from its end to its start.
        let backwards = member(
            "DEBBAL0000000004",
            r#"<gml:CompositeCurve><gml:curveMember><gml:OrientableCurve orientation="-"><gml:baseCurve><gml:Curve><gml:segments><gml:LineStringSegment><gml:posList>0 0 1 0</gml:posList></gml:LineStringSegment><gml:LineStringSegment><gml:posList>1 0 1 1</gml:posList></gml:LineStringSegment></gml:segments></gml:Curve></gml:baseCurve></gml:OrientableCurve></gml:curveMember><gml:curveMember><gml:LineString><gml:posList>0 0 -1 0</gml:posList></gml:LineString></gml:curveMember></gml:CompositeCurve>"#,
        );
        let parsed = parse_nas_gml(&collection(&backwards)).unwrap();
        assert_eq!(
            by_id(&parsed, "DEBBAL0000000004")["geometry"]["coordinates"],
            serde_json::json!([[1.0, 1.0], [1.0, 0.0], [0.0, 0.0], [-1.0, 0.0]])
        );
        // Live hedges: arcs and straight segments of one curve make one line, without doubled
        // points at the joins, longer than the straight posLists alone.
        let parsed = parse_nas_gml(VEGETATION).unwrap();
        assert_eq!(parsed.features.len(), 3, "{:?}", parsed.skipped);
        assert!(parsed.skipped.is_empty());
        for feature in &parsed.features {
            assert_eq!(feature["geometry"]["type"], "LineString", "{feature}");
            let line = points(&feature["geometry"]);
            assert!(line.windows(2).all(|w| w[0] != w[1]), "{line:?}");
        }
        let mixed = points(&by_id(&parsed, "DEBBAL540001vq9T")["geometry"]);
        assert_eq!(mixed[0], [366_727.581, 5_807_585.932]);
        assert_eq!(mixed[0], *mixed.last().unwrap(), "a closed hedge");
        let given = VEGETATION
            .split("gml:id=\"DEBBAL540001vq9T\"")
            .nth(1)
            .unwrap()
            .split("</wfs:member>")
            .next()
            .unwrap()
            .matches("<gml:posList>")
            .count();
        assert!(mixed.len() > given * 2, "{} points", mixed.len());
        // Walls with arcs in a CompositeCurve, too.
        let parsed = parse_nas_gml(SONSTIGES_BAUWERK).unwrap();
        let wall = points(&by_id(&parsed, "DEBBAL540001vq3A")["geometry"]);
        assert_eq!(wall[0], [366_546.605, 5_807_566.740]);
        assert_eq!(*wall.last().unwrap(), [366_543.091, 5_807_572.108]);
        assert!(wall.len() > 6);
    }

    #[test]
    fn nas_surface_of_curve_rings_becomes_polygon() {
        // The canopy of the Sanssouci fixture: a ring of two curve members, closed.
        let parsed = parse_nas_gml(SONSTIGES_BAUWERK).unwrap();
        assert_eq!(parsed.features.len(), 5, "{:?}", parsed.skipped);
        let canopy = &by_id(&parsed, "DEBBAL540001vmqB")["geometry"];
        assert_eq!(canopy["type"], "Polygon");
        let rings = canopy["coordinates"].as_array().unwrap();
        assert_eq!(rings.len(), 1);
        let ring = points(&serde_json::json!({ "coordinates": rings[0] }));
        assert_eq!(ring.len(), 7, "{ring:?}");
        assert_eq!(ring[0], [366_452.539, 5_807_339.060]);
        assert_eq!(ring[0], ring[6]);
        // An open ring is closed; a hole stays a hole; two surfaces make a MultiPolygon.
        let open = "<gml:Ring><gml:curveMember><gml:Curve><gml:segments><gml:LineStringSegment><gml:posList>0 0 10 0 10 10 0 10</gml:posList></gml:LineStringSegment></gml:segments></gml:Curve></gml:curveMember></gml:Ring>";
        let hole = "<gml:LinearRing><gml:posList>2 2 4 2 4 4 2 2</gml:posList></gml:LinearRing>";
        let polygon = format!(
            "<gml:Polygon><gml:exterior>{open}</gml:exterior><gml:interior>{hole}</gml:interior></gml:Polygon>"
        );
        let multi = format!(
            "<gml:MultiSurface><gml:surfaceMember>{polygon}</gml:surfaceMember><gml:surfaceMember><gml:Surface><gml:patches><gml:PolygonPatch><gml:exterior>{open}</gml:exterior></gml:PolygonPatch></gml:patches></gml:Surface></gml:surfaceMember></gml:MultiSurface>"
        );
        let parsed = parse_nas_gml(&collection(
            &(member("DEBBAL0000000001", &polygon) + &member("DEBBAL0000000002", &multi)),
        ))
        .unwrap();
        let one = &by_id(&parsed, "DEBBAL0000000001")["geometry"];
        assert_eq!(one["type"], "Polygon");
        assert_eq!(
            one["coordinates"],
            serde_json::json!([
                [
                    [0.0, 0.0],
                    [10.0, 0.0],
                    [10.0, 10.0],
                    [0.0, 10.0],
                    [0.0, 0.0]
                ],
                [[2.0, 2.0], [4.0, 2.0], [4.0, 4.0], [2.0, 2.0]]
            ])
        );
        let two = &by_id(&parsed, "DEBBAL0000000002")["geometry"];
        assert_eq!(two["type"], "MultiPolygon");
        assert_eq!(two["coordinates"].as_array().unwrap().len(), 2);
        // A geometry the reader does not know, and a feature without one, are listed, not an error.
        let unknown = member(
            "DEBBAL0000000003",
            "<gml:Curve><gml:segments><gml:Clothoid><gml:posList>0 0 1 1</gml:posList></gml:Clothoid></gml:segments></gml:Curve>",
        );
        let none = r#"<wfs:member><AX_BoeschungKliff gml:id="DEBBAL0000000004"><beginnt>2020-01-01</beginnt></AX_BoeschungKliff></wfs:member>"#;
        let parsed = parse_nas_gml(&collection(&(unknown + none))).unwrap();
        assert!(parsed.features.is_empty());
        assert_eq!(
            parsed.skipped,
            [
                "DEBBAL0000000003 (AX_SonstigesBauwerkOderSonstigeEinrichtung): unsupported GML element Clothoid",
                "DEBBAL0000000004 (AX_BoeschungKliff): no geometry"
            ]
        );
    }

    #[test]
    fn nas_3d_poslist_drops_height() {
        let line = member(
            "DEBBAL0000000001",
            r#"<gml:LineString srsDimension="3"><gml:posList>1 2 30 3 4 40 5 6 50</gml:posList></gml:LineString>"#,
        );
        let own = member(
            "DEBBAL0000000002",
            r#"<gml:Curve><gml:segments><gml:LineStringSegment><gml:posList srsDimension="3">1 2 30 3 4 40</gml:posList></gml:LineStringSegment></gml:segments></gml:Curve>"#,
        );
        let point = member(
            "DEBBAL0000000003",
            r#"<gml:Point srsDimension="3"><gml:pos>7 8 9</gml:pos></gml:Point>"#,
        );
        let plain = member(
            "DEBBAL0000000004",
            "<gml:Point><gml:pos>7 8</gml:pos></gml:Point>",
        );
        let parsed = parse_nas_gml(&collection(&(line + &own + &point + &plain))).unwrap();
        assert!(parsed.skipped.is_empty(), "{:?}", parsed.skipped);
        assert_eq!(
            by_id(&parsed, "DEBBAL0000000001")["geometry"]["coordinates"],
            serde_json::json!([[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]])
        );
        assert_eq!(
            by_id(&parsed, "DEBBAL0000000002")["geometry"]["coordinates"],
            serde_json::json!([[1.0, 2.0], [3.0, 4.0]])
        );
        for id in ["DEBBAL0000000003", "DEBBAL0000000004"] {
            assert_eq!(
                by_id(&parsed, id)["geometry"],
                serde_json::json!({ "type": "Point", "coordinates": [7.0, 8.0] })
            );
        }
        // The live 3D structure lines are served in 2D.
        let parsed = parse_nas_gml(STRUKTURLINIE).unwrap();
        assert_eq!(parsed.features.len(), 4, "{:?}", parsed.skipped);
        let first = points(&by_id(&parsed, "DEBBAL540001BNEB")["geometry"]);
        assert_eq!(first[0], [366_402.079, 5_807_381.342]);
        assert_eq!(first.len(), 7);
    }

    #[test]
    fn nas_feature_keeps_codes_date_and_relation() {
        let parsed = parse_nas_gml(SONSTIGES_BAUWERK).unwrap();
        let wall = by_id(&parsed, "DEBBAL540001vq3A");
        assert_eq!(
            wall["properties"],
            serde_json::json!({
                "oid": "DEBBAL540001vq3A",
                "nas_type": "AX_SonstigesBauwerkOderSonstigeEinrichtung",
                "beginnt": "2013-01-29",
                "bauwerksfunktion": "1702",
            })
        );
        let parsed = parse_nas_gml(STRUKTURLINIE).unwrap();
        let top = &by_id(&parsed, "DEBBAL540001BNEB")["properties"];
        assert_eq!(top["art"], "1220");
        assert_eq!(top["nas_type"], "AX_Strukturlinie3D");
        assert!(top.get("qualitaetsangaben").is_none(), "{top}");
        // A stair edge points to its stair (MV shape); a height is one nested value.
        let edge = r#"<wfs:member><AX_SonstigesBauwerkOderSonstigeEinrichtung gml:id="DEMVHR030000xCDq"><lebenszeitintervall><AA_Lebenszeitintervall><beginnt>2019-04-02T10:11:12Z</beginnt></AA_Lebenszeitintervall></lebenszeitintervall><position><gml:LineString><gml:posList>1 2 3 4</gml:posList></gml:LineString></position><bauwerksfunktion>1630</bauwerksfunktion><objekthoehe><AX_RelativeHoehe><hoehe uom="urn:adv:uom:m">3.500</hoehe></AX_RelativeHoehe></objekthoehe><name>Treppe &amp; Rampe</name><gehoertZuBauwerk_AX_SonstigesBauwerkOderSonstigeEinrichtung xlink:href="urn:adv:oid:DEMVHR030000xwpx"/></AX_SonstigesBauwerkOderSonstigeEinrichtung></wfs:member>"#;
        let parsed = parse_nas_gml(&collection(edge)).unwrap();
        let properties = &by_id(&parsed, "DEMVHR030000xCDq")["properties"];
        assert_eq!(properties["gehoert_zu"], "DEMVHR030000xwpx");
        assert_eq!(properties["beginnt"], "2019-04-02");
        assert_eq!(properties["bauwerksfunktion"], "1630");
        assert_eq!(properties["objekthoehe"], "3.500");
        assert_eq!(properties["name"], "Treppe & Rampe");
        assert_eq!((parsed.matched, parsed.returned), (Some(1), 1));
    }

    /// GitLab issue 37: an object without a `gml:id` was kept every time it came, so one across
    /// the border of two quadrants was on the map twice.
    #[test]
    fn an_object_without_an_id_that_two_quadrants_return_is_kept_once() {
        const TYPE: &str = "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung";
        let service = NasService {
            max_count: 3,
            ..LGB_NAS
        };
        let scratch = tempfile::tempdir().unwrap();
        let part_path = scratch.path().join("answer.gml.part");
        let part = || -> Result<PathBuf, FetchError> { Ok(part_path.clone()) };
        let [a, b, c, d] = quadrants(&SANSSOUCI);
        let fetcher = MapFetcher::default();
        let cut = answer("5", &["", "DEBBAL02", "DEBBAL03"]);
        fetcher.insert(&service.get_feature_url(TYPE, &SANSSOUCI), cut.into_bytes());
        // Another object without an id: it lies elsewhere.
        let other = answer("1", &[""]).replace("366300 5807200", "366900 5807600");
        assert_ne!(other, answer("1", &[""]));
        for (bbox, body) in [
            (a, answer("2", &["", "DEBBAL02"])),
            (b, answer("2", &["", "DEBBAL03"])),
            (c, other),
            (d, answer("0", &[])),
        ] {
            fetcher.insert(&service.get_feature_url(TYPE, &bbox), body.into_bytes());
        }
        let fetched = fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &part).unwrap();
        let mut ids: Vec<&str> = fetched
            .features
            .iter()
            .map(|f| f["id"].as_str().unwrap())
            .collect();
        ids.sort_unstable();
        assert_eq!(ids, ["", "", "DEBBAL02", "DEBBAL03"]);
        let starts: Vec<String> = fetched
            .features
            .iter()
            .filter(|f| f["id"] == "")
            .map(|f| f["geometry"]["coordinates"][0].to_string())
            .collect();
        assert_eq!(starts.len(), 2);
        assert_ne!(starts[0], starts[1], "the two are different objects");
    }

    #[test]
    fn nas_answer_over_the_cap_is_split_into_quadrants() {
        const TYPE: &str = "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung";
        let service = NasService {
            max_count: 3,
            ..LGB_NAS
        };
        let scratch = tempfile::tempdir().unwrap();
        let part_path = scratch.path().join("answer.gml.part");
        let part = || -> Result<PathBuf, FetchError> { Ok(part_path.clone()) };
        assert_eq!(
            service.get_feature_url(TYPE, &SANSSOUCI),
            "https://isk.geobasis-bb.de/ows/alkis_nas_wfs?SERVICE=WFS&VERSION=2.0.0\
             &REQUEST=GetFeature&TYPENAMES=adv:AX_SonstigesBauwerkOderSonstigeEinrichtung\
             &SRSNAME=urn:ogc:def:crs:EPSG::25833\
             &BBOX=366200,5807100,367100,5807700,urn:ogc:def:crs:EPSG::25833&COUNT=3"
        );
        let quadrant = |min_e: f64, min_n: f64| BoundingBox {
            min_e,
            min_n,
            max_e: min_e + 450.0,
            max_n: min_n + 300.0,
        };
        let quadrants = [
            (
                quadrant(366_200.0, 5_807_100.0),
                vec!["DEBBAL01", "DEBBAL02"],
            ),
            // An object across the quadrant border comes twice.
            (
                quadrant(366_650.0, 5_807_100.0),
                vec!["DEBBAL02", "DEBBAL03"],
            ),
            (quadrant(366_200.0, 5_807_400.0), vec!["DEBBAL04"]),
            (quadrant(366_650.0, 5_807_400.0), vec!["DEBBAL05"]),
        ];
        for matched in ["5", "unknown"] {
            let fetcher = MapFetcher::default();
            let cut = answer(matched, &["DEBBAL01", "DEBBAL02", "DEBBAL03"]);
            fetcher.insert(&service.get_feature_url(TYPE, &SANSSOUCI), cut.into_bytes());
            for (bbox, ids) in &quadrants {
                let part = answer(&ids.len().to_string(), ids);
                fetcher.insert(&service.get_feature_url(TYPE, bbox), part.into_bytes());
            }
            let fetched = fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &part).unwrap();
            let mut ids: Vec<&str> = fetched
                .features
                .iter()
                .map(|f| f["id"].as_str().unwrap())
                .collect();
            ids.sort_unstable();
            assert_eq!(
                ids,
                ["DEBBAL01", "DEBBAL02", "DEBBAL03", "DEBBAL04", "DEBBAL05"],
                "numberMatched={matched}"
            );
            assert_eq!(fetcher.calls.get(), 5, "the area, then its quadrants");
        }
        // Unknown but below the cap: complete, not split.
        let fetcher = MapFetcher::default();
        let below = answer("unknown", &["DEBBAL01", "DEBBAL02"]);
        fetcher.insert(
            &service.get_feature_url(TYPE, &SANSSOUCI),
            below.into_bytes(),
        );
        let fetched = fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &part).unwrap();
        assert_eq!(fetched.features.len(), 2);
        assert_eq!(fetcher.calls.get(), 1);
        // Cut on every level: an error after 4 splits.
        let fetcher = MapFetcher::default();
        let cut = answer("5", &["DEBBAL01", "DEBBAL02", "DEBBAL03"]);
        fetcher.insert_prefix(&service.url, cut.into_bytes());
        let err = fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &part).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid ALKIS data: LGB ALKIS (NAS) returned 3 of 5 features; choose a smaller area"
        );
        assert_eq!(fetcher.calls.get(), 1 + NAS_SPLIT_MAX_DEPTH as usize);
    }

    #[test]
    fn nas_answer_over_the_size_cap_is_split() {
        const TYPE: &str = "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung";
        let whole = answer("3", &["DEBBAL01", "DEBBAL02", "DEBBAL03"]);
        let half = answer("2", &["DEBBAL01", "DEBBAL02"]);
        // Complete by count, but larger than the service reads at once.
        let service = NasService {
            max_bytes: half.len() as u64,
            ..LGB_NAS
        };
        let scratch = tempfile::tempdir().unwrap();
        let part_path = scratch.path().join("answer.gml.part");
        let part = || -> Result<PathBuf, FetchError> { Ok(part_path.clone()) };
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &service.get_feature_url(TYPE, &SANSSOUCI),
            whole.clone().into_bytes(),
        );
        let [a, b, c, d] = quadrants(&SANSSOUCI);
        for (bbox, ids) in [
            (a, &["DEBBAL01", "DEBBAL02"][..]),
            (b, &["DEBBAL03"][..]),
            (c, &[][..]),
            (d, &[][..]),
        ] {
            let text = answer(&ids.len().to_string(), ids);
            fetcher.insert(&service.get_feature_url(TYPE, &bbox), text.into_bytes());
        }
        let fetched = fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &part).unwrap();
        assert_eq!(fetched.features.len(), 3);
        assert_eq!(fetcher.calls.get(), 5, "the area, then its quadrants");
        assert!(!part_path.exists(), "the part file is removed");
        // Too large on every level: an error after 4 splits, not asked again.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&service.url, whole.into_bytes());
        let err = fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &part).unwrap_err();
        assert!(matches!(err, FetchError::TooLarge { .. }), "{err}");
        assert_eq!(fetcher.calls.get(), 1 + NAS_SPLIT_MAX_DEPTH as usize);
    }

    #[test]
    fn nas_service_asks_only_its_layers() {
        // A state whose service lacks most types, and needs the prefix declared.
        let service = NasService {
            layers: Some(Cow::Borrowed(&[Cow::Borrowed("sonstiges-bauwerk")])),
            namespaces: Some(Cow::Borrowed(
                "xmlns(adv,http://www.adv-online.de/namespaces/adv/gid/7.1)",
            )),
            ..LGB_NAS
        };
        assert!(
            service
                .get_feature_url(NAS_LAYERS[0].type_name, &SANSSOUCI)
                .ends_with("&COUNT=100000&NAMESPACES=xmlns(adv,http://www.adv-online.de/namespaces/adv/gid/7.1)")
        );
        assert!(service.serves(NAS_LAYERS[0].file) && !service.serves(NAS_LAYERS[1].file));
        assert!(LGB_NAS.serves(NAS_LAYERS[5].file), "LGB serves every layer");
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&service.url, EMPTY.as_bytes().to_vec());
        let scratch = tempfile::tempdir().unwrap();
        let part_path = scratch.path().join("answer.gml.part");
        let part = || -> Result<PathBuf, FetchError> { Ok(part_path.clone()) };
        let area = FetchArea::new(RegionBox::in_region_crs(SANSSOUCI), Crs::Utm33);
        let fetched = fetch_layers_from(&fetcher, &[&service], &area, MapKind::Sprint, &part);
        let files: Vec<&str> = fetched.iter().map(|l| l.layer.file).collect();
        assert_eq!(files, ["sonstiges-bauwerk"]);
        assert_eq!(
            fetcher.calls.get(),
            1,
            "no request for a type the service lacks"
        );
    }

    #[test]
    fn nas_part_file_comes_fresh_for_each_download() {
        const TYPE: &str = "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung";
        let service = NasService {
            max_count: 3,
            ..LGB_NAS
        };
        let fetcher = MapFetcher::default();
        let cut = answer("5", &["DEBBAL01", "DEBBAL02", "DEBBAL03"]);
        fetcher.insert(&service.get_feature_url(TYPE, &SANSSOUCI), cut.into_bytes());
        for quadrant in quadrants(&SANSSOUCI) {
            fetcher.insert(
                &service.get_feature_url(TYPE, &quadrant),
                EMPTY.as_bytes().to_vec(),
            );
        }
        // The caller names (and checks) the part file anew before every download.
        let scratch = tempfile::tempdir().unwrap();
        let asked = std::cell::RefCell::new(Vec::new());
        let part = || -> Result<PathBuf, FetchError> {
            let mut asked = asked.borrow_mut();
            let path = scratch.path().join(format!("answer.{}.part", asked.len()));
            asked.push(path.clone());
            Ok(path)
        };
        fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &part).unwrap();
        assert_eq!(asked.borrow().len(), 5, "one part file per download");
        // A refused part file fails the type before any request.
        let fetcher = MapFetcher::default();
        let refused = || -> Result<PathBuf, FetchError> {
            Err(FetchError::Io(
                scratch.path().to_path_buf(),
                std::io::Error::other(crate::fsutil::OUTSIDE_PROJECT),
            ))
        };
        let err = fetch_nas_type(&fetcher, &service, TYPE, &SANSSOUCI, &refused).unwrap_err();
        assert!(
            err.to_string().contains(crate::fsutil::OUTSIDE_PROJECT),
            "{err}"
        );
        assert_eq!(fetcher.calls.get(), 0);
    }

    #[test]
    fn nas_service_layer_lists_name_known_layers() {
        // A misspelled file in a service's list would drop that layer for the state silently.
        assert_eq!(unknown_layers(&LGB_NAS), Vec::<&str>::new());
        let service = NasService {
            layers: Some(Cow::Borrowed(&[
                Cow::Borrowed("sonstiges-bauwerk"),
                Cow::Borrowed("vegetationsmerkmale"),
            ])),
            ..LGB_NAS
        };
        assert_eq!(unknown_layers(&service), ["vegetationsmerkmale"]);
    }

    #[test]
    fn the_layer_table_has_the_layers_of_the_basis_dlm() {
        let dlm: Vec<(&str, &str)> = NAS_LAYERS
            .iter()
            .filter(|layer| NasModel::of_layer(layer.file) == NasModel::BasisDlm)
            .map(|layer| (layer.file, layer.type_name))
            .collect();
        assert_eq!(
            dlm,
            [
                (
                    "dlm-bauwerk",
                    "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung"
                ),
                ("dlm-vegetation", "adv:AX_Vegetationsmerkmal"),
                ("dlm-felsen", "adv:AX_FelsenFelsblockFelsnadel"),
                ("dlm-hoehle", "adv:AX_Hoehleneingang"),
                ("dlm-gewaessermerkmal", "adv:AX_Gewaessermerkmal"),
                ("dlm-damm", "adv:AX_DammWallDeich"),
                ("dlm-turm", "adv:AX_Turm"),
                ("dlm-gewaesserachse", "adv:AX_Gewaesserachse"),
                ("dlm-weg", "adv:AX_WegPfadSteig"),
                ("dlm-fahrweg", "adv:AX_Fahrwegachse"),
            ]
        );
        // Every kind of map takes the first eight; the paths are for the forest map, where
        // OpenStreetMap is thin. The six layers of the cadastre are as they were.
        let count = |kind: MapKind| {
            nas_layers(kind)
                .filter(|layer| layer.file.starts_with("dlm-"))
                .count()
        };
        assert_eq!(
            (
                count(MapKind::Sprint),
                count(MapKind::Schoolyard),
                count(MapKind::Forest)
            ),
            (8, 8, 10)
        );
        assert_eq!(NAS_LAYERS.len(), 16);
    }

    #[test]
    fn the_source_of_a_layer_names_its_model() {
        assert_eq!(
            layer_source("sonstiges-bauwerk"),
            "alkis-nas/sonstiges-bauwerk"
        );
        assert_eq!(layer_source("dlm-turm"), "atkis-dlm/turm");
    }

    #[test]
    fn a_service_is_asked_only_for_the_layers_of_its_model() {
        let dlm = NasService {
            model: NasModel::BasisDlm,
            ..LGB_NAS
        };
        assert!(dlm.serves("dlm-turm") && !dlm.serves("strukturlinie"));
        assert!(LGB_NAS.serves("strukturlinie") && !LGB_NAS.serves("dlm-turm"));
        // A list narrows the layers of the model further.
        let narrowed = NasService {
            layers: Some(Cow::Borrowed(&[Cow::Borrowed("dlm-turm")])),
            ..dlm.clone()
        };
        assert!(narrowed.serves("dlm-turm") && !narrowed.serves("dlm-damm"));
    }

    #[test]
    fn an_answer_cut_off_after_a_member_is_an_error() {
        let whole = include_str!("../../../tests/fixtures/bayern-dlm-turm.gml");
        let end = whole.rfind("</").unwrap();
        let error = parse_nas_gml(&whole[..end]).unwrap_err();
        assert!(error.message.contains("cut off"), "{}", error.message);
    }

    #[test]
    fn a_feature_of_empty_lines_is_skipped_and_named() {
        let line = "<gml:LineString><gml:posList></gml:posList></gml:LineString>";
        let curve = |lines: &str| {
            format!(
                "<wfs:member><AX_Leitung gml:id=\"L1\"><position><gml:MultiCurve>{lines}\
                 </gml:MultiCurve></position></AX_Leitung></wfs:member>"
            )
        };
        let member = |part: &str| format!("<gml:curveMember>{part}</gml:curveMember>");
        let empty = member(line);
        let answer = parse_nas_gml(&collection(&curve(&(empty.clone() + &empty)))).unwrap();
        assert!(answer.features.is_empty());
        assert_eq!(answer.skipped, ["L1 (AX_Leitung): no geometry"]);
        // An empty line beside a real one takes nothing from it.
        let real = member(&line.replace("></gml:posList>", ">0 0 5 5</gml:posList>"));
        let answer = parse_nas_gml(&collection(&curve(&(empty.clone() + &empty + &real)))).unwrap();
        assert_eq!(answer.features[0]["geometry"]["type"], "LineString");
    }

    /// The answer of the Bavarian Basis-DLM service for the towers at the Schmausenbuck
    /// (2026-11-14): the AAA schema with a default namespace, `numberMatched="unknown"`.
    #[test]
    fn an_answer_of_the_basis_dlm_is_read() {
        let answer =
            parse_nas_gml(include_str!("../../../tests/fixtures/bayern-dlm-turm.gml")).unwrap();
        assert_eq!((answer.matched, answer.returned), (None, 1));
        assert!(answer.skipped.is_empty(), "{:?}", answer.skipped);
        let tower = &answer.features[0];
        let properties = &tower["properties"];
        assert_eq!(properties["nas_type"], "AX_Turm");
        assert_eq!(properties["bauwerksfunktion"], "1003");
        assert_eq!(properties["name"], "Aussichtsturm Schmausenbuck");
        assert!(properties["oid"].as_str().unwrap().starts_with("DEBYBDLM"));
        assert!(properties["beginnt"].as_str().unwrap().starts_with("20"));
        assert_eq!(tower["geometry"]["type"], "Point");
    }

    /// The answers of the Rhineland-Palatinate Basis-DLM in the AdV Shape schema near Dahn
    /// (2026-11-15): flat properties under their Shape abbreviations, the type in `objart_txt`.
    #[test]
    fn an_answer_in_the_shape_schema_is_read_as_the_nas_types() {
        let rocks = parse_shape_gml(include_str!(
            "../../../tests/fixtures/rheinland-pfalz-dlm-relief.gml"
        ))
        .unwrap();
        assert_eq!((rocks.matched, rocks.returned), (Some(2), 2));
        assert!(rocks.skipped.is_empty(), "{:?}", rocks.skipped);
        let rock = &rocks.features[0];
        assert_eq!(rock["id"], "DERPTL3a0000aFE0");
        assert_eq!(rock["geometry"]["type"], "Point");
        let properties = &rock["properties"];
        assert_eq!(properties["nas_type"], "AX_FelsenFelsblockFelsnadel");
        assert_eq!(properties["oid"], "DERPTL3a0000aFE0");
        assert_eq!(properties["name"], "Rabenfelsen");
        assert_eq!(properties["beginnt"], "2010-06-23");
        assert!(properties.get("msGeometry").is_none(), "{properties}");
        // The codes the rules read get their NAS names.
        let paths = parse_shape_gml(include_str!(
            "../../../tests/fixtures/rheinland-pfalz-dlm-verkehr.gml"
        ))
        .unwrap();
        let track = by_id(&paths, "DERPTL3a0000aIUe");
        assert_eq!(track["geometry"]["type"], "LineString");
        let properties = &track["properties"];
        assert_eq!(properties["nas_type"], "AX_Fahrwegachse");
        assert_eq!(properties["funktion"], "5212");
        assert_eq!(properties["befestigung"], "1000");
        assert!(properties.get("fkt").is_none(), "{properties}");
        let path = &by_id(&paths, "DERPTL3a0000anB6")["properties"];
        assert_eq!(path["nas_type"], "AX_WegPfadSteig");
        assert_eq!(path["art"], "1103");
    }

    /// A Shape-schema service holds several AdV types in one Shape type: a layer asks the Shape
    /// types its objects can be in and keeps those of its own type.
    #[test]
    fn a_shape_service_asks_the_shape_types_and_keeps_the_layer_type() {
        let service = NasService {
            model: NasModel::BasisDlm,
            schema: NasSchema::Shape,
            type_name: None,
            layers: Some(Cow::Borrowed(&[
                Cow::Borrowed("dlm-felsen"),
                Cow::Borrowed("dlm-hoehle"),
            ])),
            ..LGB_NAS
        };
        let member = |id: &str, kind: &str| {
            format!(
                r#"<wfs:member><vermkv:Relief_REL01_P gml:id="Relief_REL01_P.{id}"><vermkv:msGeometry><gml:Point><gml:pos>366500 5807400</gml:pos></gml:Point></vermkv:msGeometry><vermkv:objart_txt>{kind}</vermkv:objart_txt><vermkv:objid>{id}</vermkv:objid></vermkv:Relief_REL01_P></wfs:member>"#
            )
        };
        let points = format!(
            r#"<wfs:FeatureCollection numberMatched="2" numberReturned="2" xmlns:vermkv="https://www.vermkv.rlp.de" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:wfs="http://www.opengis.net/wfs/2.0">{}{}</wfs:FeatureCollection>"#,
            member("DERPROCK", "AX_FelsenFelsblockFelsnadel"),
            member("DERPCAVE", "AX_Hoehleneingang"),
        );
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &service.get_feature_url("Relief_REL01_P", &SANSSOUCI),
            points.into_bytes(),
        );
        fetcher.insert_prefix(&service.url, EMPTY.as_bytes().to_vec());
        let scratch = tempfile::tempdir().unwrap();
        let part_path = scratch.path().join("answer.gml.part");
        let part = || -> Result<PathBuf, FetchError> { Ok(part_path.clone()) };
        let area = FetchArea::new(RegionBox::in_region_crs(SANSSOUCI), Crs::Utm33);
        let fetched = fetch_layers_from(&fetcher, &[&service], &area, MapKind::Forest, &part);
        let ids: Vec<(&str, Vec<&str>)> = fetched
            .iter()
            .map(|layer| {
                let features = &layer.features.as_ref().unwrap().features;
                let ids = features.iter().map(|f| f["id"].as_str().unwrap()).collect();
                (layer.layer.file, ids)
            })
            .collect();
        assert_eq!(
            ids,
            [
                ("dlm-felsen", vec!["DERPROCK"]),
                ("dlm-hoehle", vec!["DERPCAVE"])
            ]
        );
        let asked: Vec<String> = fetcher
            .log
            .borrow()
            .iter()
            .map(|url| {
                url.split("TYPENAMES=")
                    .nth(1)
                    .unwrap()
                    .split('&')
                    .next()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(
            asked,
            [
                "Relief_REL01_P",
                "Relief_REL01_L",
                "Relief_REL01_F",
                "Relief_REL01_P"
            ]
        );
    }

    #[test]
    fn every_layer_of_the_landscape_model_names_its_shape_types() {
        for layer in &NAS_LAYERS {
            let dlm = NasModel::of_layer(layer.file) == NasModel::BasisDlm;
            assert_eq!(!layer.shape_types.is_empty(), dlm, "{}", layer.file);
        }
    }

    /// The forest roads of the Saarland (2026-11-15, one road of each of the seven classes): a
    /// road class gives the AdV type and codes the rules read; machine roads and skidding lanes
    /// stay out but count as returned, because the service's cap is on the answer.
    #[test]
    fn the_forest_roads_of_the_saarland_get_the_types_of_the_landscape_model() {
        let answer = parse_forest_roads(include_str!(
            "../../../tests/fixtures/saarland-forstwegenetz.geojson"
        ))
        .unwrap();
        assert_eq!((answer.matched, answer.returned), (None, 7));
        assert_eq!(answer.features.len(), 5);
        let code = |f: &Value, name: &str| f["properties"][name].as_str().map(str::to_string);
        let types: Vec<String> = answer
            .features
            .iter()
            .map(|f| {
                [
                    code(f, "nas_type"),
                    code(f, "funktion"),
                    code(f, "befestigung"),
                    code(f, "art"),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ")
            })
            .collect();
        assert_eq!(
            types,
            [
                "AX_Fahrwegachse 5211",
                "AX_Fahrwegachse 5212",
                "AX_Fahrwegachse 5212",
                "AX_Fahrwegachse 5212 1000",
                "AX_WegPfadSteig 1103",
            ]
        );
        let first = &answer.features[0];
        assert!(first["id"].as_str().unwrap().starts_with("Forstwegenetz."));
        assert_eq!(first["id"], first["properties"]["oid"]);
        assert_eq!(first["geometry"]["type"], "MultiLineString");
    }

    #[test]
    fn an_answer_that_is_no_collection_is_refused() {
        assert!(parse_forest_roads("<html>busy</html>").is_err());
        assert!(parse_forest_roads(r#"{"error": "no"}"#).is_err());
    }

    #[test]
    fn a_forest_road_service_asks_for_geojson_in_its_type() {
        let service = NasService {
            model: NasModel::BasisDlm,
            schema: NasSchema::ForestRoads,
            type_name: Some(Cow::Borrowed("Forstwirtschaft:Forstwegenetz")),
            ..LGB_NAS
        };
        let url = service.get_feature_url("Forstwirtschaft:Forstwegenetz", &SANSSOUCI);
        assert!(
            url.contains("TYPENAMES=Forstwirtschaft:Forstwegenetz&")
                && url.ends_with("&OUTPUTFORMAT=GEOJSON"),
            "{url}"
        );
        assert!(
            !LGB_NAS
                .get_feature_url("adv:AX_Turm", &SANSSOUCI)
                .contains("OUTPUTFORMAT")
        );
    }

    /// Both layers of the paths ask the one type of the road network and keep their own AdV
    /// type: the tracks and the footpaths.
    #[test]
    fn a_forest_road_service_serves_the_tracks_and_the_paths_from_one_type() {
        let service = NasService {
            model: NasModel::BasisDlm,
            schema: NasSchema::ForestRoads,
            crs: Crs::Utm32,
            url: Cow::Borrowed("https://geo.example.org/forest/wfs"),
            type_name: Some(Cow::Borrowed("Forstwirtschaft:Forstwegenetz")),
            layers: Some(Cow::Borrowed(&[
                Cow::Borrowed("dlm-fahrweg"),
                Cow::Borrowed("dlm-weg"),
            ])),
            ..LGB_NAS
        };
        let bbox = BoundingBox {
            min_e: 340_000.0,
            min_n: 5_450_000.0,
            max_e: 360_000.0,
            max_n: 5_470_000.0,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &service.url,
            include_str!("../../../tests/fixtures/saarland-forstwegenetz.geojson")
                .as_bytes()
                .to_vec(),
        );
        let scratch = tempfile::tempdir().unwrap();
        let part_path = scratch.path().join("answer.json.part");
        let part = || -> Result<PathBuf, FetchError> { Ok(part_path.clone()) };
        let area = FetchArea::new(RegionBox::in_region_crs(bbox), Crs::Utm32);
        let fetched = fetch_layers_from(&fetcher, &[&service], &area, MapKind::Forest, &part);
        let counts: Vec<(&str, usize)> = fetched
            .iter()
            .map(|layer| {
                (
                    layer.layer.file,
                    layer.features.as_ref().unwrap().features.len(),
                )
            })
            .collect();
        assert_eq!(counts, [("dlm-weg", 1), ("dlm-fahrweg", 4)]);
    }
}
