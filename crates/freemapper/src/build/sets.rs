// SPDX-License-Identifier: AGPL-3.0-or-later

//! The layers of the sets of extra layers that bring their rules (ADR 0149), drawn without
//! knowing the region: each feature is tagged `<prefix>:<property>` and `<prefix>:layer=<file>`
//! and drawn through the set's rules, with the source `<set key>/<file>`. The stair layers of a
//! set are left to `build/stairs.rs`, which takes their areas through `stair_areas`.

use freemapper_adapter_api::extras::{SetDrawing, SetRank};
use freemapper_adapter_api::tags;
use geo_types::Polygon;
use serde_json::Value;

use crate::build::assembly::Layer;
use crate::build::candidates::{Rules, Target, osm_objects};
use crate::build::content::CANDIDATE_ONLY_KEY;
use crate::build::tagged;
use chrono::NaiveDate;

use crate::crs::{Crs, LatLon};
use crate::georef::{GeorefError, Georeferencing};
use crate::map_kind::MapKind;
use crate::omap::{MapObject, SymbolSet};
use crate::sources::osm::{OsmFeature, OsmGeometry};

/// The drawings of the sets, by the prefix of their sources, from the registry of the run: the
/// sets the engine draws through them and those it still draws by its own code (Berlin).
fn drawings() -> &'static [(&'static str, &'static SetDrawing)] {
    static DRAWINGS: std::sync::OnceLock<Vec<(&'static str, &'static SetDrawing)>> =
        std::sync::OnceLock::new();
    DRAWINGS.get_or_init(|| {
        crate::adapters::registry()
            .adapters()
            .flat_map(|adapter| adapter.extras().iter())
            .filter_map(|set| set.drawing())
            .map(|drawing| (drawing.source_prefix, drawing))
            .collect()
    })
}

/// The drawing of the set whose objects carry `source` (`<source prefix>/<layer>`); `None` for
/// the objects of every other source.
pub(crate) fn drawing_of_source(source: &str) -> Option<&'static SetDrawing> {
    let prefix = source.split('/').next()?;
    drawings()
        .iter()
        .find(|(own, _)| *own == prefix)
        .map(|(_, drawing)| *drawing)
}

/// The rank of the objects with `source` in the duplicate step, when a set draws them: the rank
/// its drawing gives their layer.
pub(crate) fn rank_of_source(source: &str) -> Option<crate::build::dedup::Rank> {
    use crate::build::dedup::Rank;
    let drawing = drawing_of_source(source)?;
    let layer = source.split_once('/').map_or("", |(_, layer)| layer);
    Some(match drawing.rank_of(layer) {
        SetRank::Landscape => Rank::Landscape,
        SetRank::Survey => Rank::Survey,
        SetRank::Cadastre => Rank::Alkis,
        SetRank::Register => Rank::Register,
    })
}

/// The drawings of all sets, in the order of the registry.
pub(crate) fn all_drawings() -> impl Iterator<Item = &'static SetDrawing> {
    drawings().iter().map(|(_, drawing)| *drawing)
}

/// The point dedups of the sets, set by set in the order of the registry.
pub(crate) fn point_dedups()
-> impl Iterator<Item = &'static freemapper_adapter_api::extras::PointDedup> {
    drawings()
        .iter()
        .flat_map(|(_, drawing)| drawing.point_dedups.iter())
}

/// The layers the sets name in the credit line, with the prefix of their sources: (prefix, file).
pub(crate) fn credited_layers() -> impl Iterator<Item = (&'static str, &'static str)> {
    drawings().iter().flat_map(|(prefix, drawing)| {
        drawing
            .credited_layers
            .iter()
            .map(move |(file, _)| (*prefix, *file))
    })
}

/// The stored layers of one set that brings its rules.
pub struct SetLayers {
    pub key: &'static str,
    pub drawing: &'static SetDrawing,
    /// The CRS the stored features are in.
    pub crs: Crs,
    pub layers: Vec<Layer>,
}

impl SetLayers {
    /// The source of the objects of `layer`.
    pub fn source(&self, layer: &str) -> String {
        format!("{}/{layer}", self.drawing.source_prefix)
    }

    /// The layers whose areas are stairs.
    pub fn stair_layers(&self) -> impl Iterator<Item = &Layer> {
        self.layers
            .iter()
            .filter(|l| self.drawing.stair_layers.contains(&l.name.as_str()))
    }
}

/// The objects of the layers of `set` other than its stair layers, through the set's rules,
/// within `buffer_m` of `map_area` (map CRS). A set whose rules do not parse draws nothing; a test
/// keeps the built-in ones parsing.
pub fn set_objects(
    set: &SetLayers,
    kind: MapKind,
    map_area: &Polygon<f64>,
    buffer_m: f64,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> Result<Vec<MapObject>, GeorefError> {
    let Ok(rules) = Rules::from_toml(set.drawing.rules) else {
        return Ok(Vec::new());
    };
    let frame = LayerFrame {
        rules: &rules,
        kind,
        map_area,
        buffer_m,
        georef,
        symbol_set,
    };
    let mut objects = Vec::new();
    for layer in &set.layers {
        if set.drawing.stair_layers.contains(&layer.name.as_str()) {
            continue;
        }
        objects.extend(layer_objects(set.drawing, set.crs, layer, &frame)?);
    }
    Ok(objects)
}

/// The objects of the building parts among the stored `buildings` (map CRS, fetched on
/// `fetched`) for every set that names a layer for them, through its rules (Berlin's passages
/// and arcades), whether its own layers are stored or not.
pub fn building_part_objects(
    buildings: &[Value],
    fetched: NaiveDate,
    kind: MapKind,
    map_area: &Polygon<f64>,
    buffer_m: f64,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> Result<Vec<MapObject>, GeorefError> {
    let mut objects = Vec::new();
    for drawing in all_drawings() {
        let Some(name) = drawing.building_parts else {
            continue;
        };
        let Ok(rules) = Rules::from_toml(drawing.rules) else {
            continue;
        };
        let parts = Layer {
            name: name.to_string(),
            features: building_part_features(buildings),
            fetched,
        };
        let frame = LayerFrame {
            rules: &rules,
            kind,
            map_area,
            buffer_m,
            georef,
            symbol_set,
        };
        objects.extend(layer_objects(drawing, georef.crs(), &parts, &frame)?);
    }
    Ok(objects)
}

/// What the objects of one layer of a set are drawn with.
pub(crate) struct LayerFrame<'a> {
    pub rules: &'a Rules,
    pub kind: MapKind,
    pub map_area: &'a Polygon<f64>,
    pub buffer_m: f64,
    pub georef: &'a Georeferencing,
    pub symbol_set: &'a SymbolSet,
}

/// The objects of one stored `layer` (in `crs`) of the set `drawing` describes, through
/// `frame.rules`, each tagged `freemapper:source=<source prefix>/<layer>`: the lines of a
/// notch-free layer lose their notches, and those of a candidate layer stay candidates.
pub(crate) fn layer_objects(
    drawing: &SetDrawing,
    crs: Crs,
    layer: &Layer,
    frame: &LayerFrame<'_>,
) -> Result<Vec<MapObject>, GeorefError> {
    let source = format!("{}/{}", drawing.source_prefix, layer.name);
    let mut drawn = osm_objects(
        &set_features(drawing, crs, &layer.name, &layer.features),
        frame.rules,
        Target::Candidates,
        frame.kind,
        frame.map_area,
        frame.buffer_m,
        frame.georef,
        frame.symbol_set,
        &source,
        layer.fetched,
    )?;
    if drawing.notch_free_layers.contains(&layer.name.as_str()) {
        drawn = drawn
            .into_iter()
            .filter_map(crate::build::notches::drop_notches)
            .collect();
    }
    if drawing.candidate_layers.contains(&layer.name.as_str()) {
        for object in &mut drawn {
            object
                .tags
                .push((CANDIDATE_ONLY_KEY.to_string(), "yes".to_string()));
        }
    }
    Ok(drawn)
}

/// The tagged features of `layer` (in `crs`) of the set `drawing` describes, ready for its rules:
/// a point stays a point, each part of a line is a line, each polygon is its exterior as a closed
/// line plus a point at its centroid (a rule picks one by its `draw`), and a line the set names in
/// `line_middles` gives a point at its middle too. Id: `<id_prefix>/<layer>/<feature id>`.
pub(crate) fn set_features(
    drawing: &SetDrawing,
    crs: Crs,
    layer: &str,
    features: &[Value],
) -> Vec<OsmFeature> {
    with_line_middles(
        tagged::tagged_features(
            &format!("{}/{layer}", drawing.id_prefix),
            features,
            crs,
            tagged::PointOn::Centroid,
            |feature| tags_of(drawing, layer, feature),
        ),
        drawing,
    )
}

/// `tagged` and, for each line among them of a type `drawing` names in `line_middles`, a point at
/// the middle of the line's extent with the same tags plus `<prefix>:point=middle`. A rule
/// that draws the line skips the point by that tag.
pub(crate) fn with_line_middles(
    mut tagged: Vec<OsmFeature>,
    drawing: &SetDrawing,
) -> Vec<OsmFeature> {
    let middles: Vec<OsmFeature> = tagged
        .iter()
        .filter_map(|f| {
            let OsmGeometry::Line(points) = &f.geometry else {
                return None;
            };
            if !f.tags.iter().any(|(k, v)| {
                drawing
                    .line_middles
                    .iter()
                    .any(|(key, value)| k == key && v == value)
            }) {
                return None;
            }
            let (min_lat, max_lat) = points.iter().fold((f64::MAX, f64::MIN), |(a, b), p| {
                (a.min(p.lat), b.max(p.lat))
            });
            let (min_lon, max_lon) = points.iter().fold((f64::MAX, f64::MIN), |(a, b), p| {
                (a.min(p.lon), b.max(p.lon))
            });
            let mut tags = f.tags.clone();
            tags.push((
                format!("{}:point", drawing.tag_prefix),
                "middle".to_string(),
            ));
            tags.sort();
            Some(OsmFeature {
                id: f.id.clone(),
                tags,
                geometry: OsmGeometry::Point(LatLon {
                    lat: (min_lat + max_lat) / 2.0,
                    lon: (min_lon + max_lon) / 2.0,
                }),
            })
        })
        .collect();
    tagged.extend(middles);
    tagged
}

/// The tags of a feature of `layer` of the set `drawing` describes: the set's own
/// ([`SetDrawing::feature_tags`]), else [`feature_tags`] with its prefix.
pub(crate) fn tags_of(drawing: &SetDrawing, layer: &str, feature: &Value) -> Vec<(String, String)> {
    match drawing.feature_tags {
        Some(tags) => tags(layer, feature),
        None => feature_tags(drawing.tag_prefix, layer, feature),
    }
}

/// The provenance tags of a map object or candidate built from a feature of `layer` of the set
/// `drawing` describes directly (not through the rules), in the order [`osm_objects`] writes
/// them: `freemapper:source`, `freemapper:source_id`, `freemapper:currency`, `freemapper:alkis`.
pub(crate) fn provenance_tags(
    drawing: &SetDrawing,
    layer: &str,
    feature: &Value,
    currency: NaiveDate,
) -> Vec<(String, String)> {
    let own = tags_of(drawing, layer, feature);
    let own = |key: &str| own.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    let mut tags = vec![(
        tags::SOURCE_KEY.to_string(),
        format!("{}/{layer}", drawing.source_prefix),
    )];
    if let Some(id) = own(tags::SOURCE_ID_KEY) {
        tags.push((tags::SOURCE_ID_KEY.to_string(), id));
    }
    tags.push((tags::CURRENCY_KEY.to_string(), currency.to_string()));
    if let Some(alkis) = own(tags::ALKIS_KEY) {
        tags.push((tags::ALKIS_KEY.to_string(), alkis));
    }
    tags
}

/// The tags of an object built from a dated feature of `layer` (a surveyed one) of the set
/// `drawing` describes directly: the [`provenance_tags`] with the feature's own date as
/// currency (`currency` without one), `freemapper:currency_guessed=yes` when its date is
/// guessed, then its `<prefix>:layer` and the [`SetDrawing::kept_tags`] it has.
pub(crate) fn dated_tags(
    drawing: &SetDrawing,
    layer: &str,
    feature: &Value,
    currency: NaiveDate,
) -> Vec<(String, String)> {
    let own = tags_of(drawing, layer, feature);
    let value = |key: &str| own.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let dated = value(tags::CURRENCY_KEY)
        .and_then(|d| d.parse().ok())
        .unwrap_or(currency);
    let mut tags = provenance_tags(drawing, layer, feature, dated);
    if value(tags::CURRENCY_GUESSED_KEY) == Some("yes") {
        tags.push((tags::CURRENCY_GUESSED_KEY.to_string(), "yes".to_string()));
    }
    let layer_key = format!("{}:layer", drawing.tag_prefix);
    tags.extend(
        own.into_iter()
            .filter(|(k, _)| *k == layer_key || drawing.kept_tags.contains(&k.as_str())),
    );
    tags
}

/// `<prefix>:layer=<layer>` and `<prefix>:<property>` for every text and number property.
pub(crate) fn feature_tags(prefix: &str, layer: &str, feature: &Value) -> Vec<(String, String)> {
    let mut tags = vec![(format!("{prefix}:layer"), layer.to_string())];
    for (key, value) in feature["properties"].as_object().into_iter().flatten() {
        let text = match value {
            Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => continue,
        };
        tags.push((format!("{prefix}:{key}"), text));
    }
    tags.sort();
    tags
}

/// The building parts (`AX_Bauteil` with a `bauart`) among the normalised stored buildings.
pub(crate) fn building_part_features(buildings: &[Value]) -> Vec<Value> {
    buildings
        .iter()
        .filter(|f| {
            f["properties"]["gebnutzbez"] == "Bauteil" && f["properties"]["bauart"].is_string()
        })
        .cloned()
        .collect()
}

/// The polygons of an area feature in `from`, in `to`, without their holes: a stair is its outline.
pub(crate) fn stair_areas(feature: &Value, from: Crs, to: Crs) -> Vec<Polygon<f64>> {
    tagged::polygons_in(feature, from, to)
        .into_iter()
        .map(|p| Polygon::new(p.exterior().clone(), Vec::new()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A set may tag its features itself (Berlin: the ids, the ALKIS names and the trees, ADR
    /// 0149); Hamburg's get the plain `<prefix>:<property>` tags.
    #[test]
    fn a_set_may_tag_its_features_itself() {
        let feature = json!({"properties": {"gisid": "a1", "bezbwf": "Überdachung"}});
        let berlin = drawing_of_source("geoportal-berlin/bauwerke-flaechen").unwrap();
        let tags = tags_of(berlin, "bauwerke-flaechen", &feature);
        for tag in [
            ("berlin:layer", "bauwerke-flaechen"),
            ("freemapper:source_id", "a1"),
            ("freemapper:alkis", "Überdachung"),
        ] {
            assert!(
                tags.contains(&(tag.0.to_string(), tag.1.to_string())),
                "{tag:?} in {tags:?}"
            );
        }
        let hamburg = drawing_of_source("lgv-feinkartierung/fk-treppen").unwrap();
        assert_eq!(
            tags_of(hamburg, "fk-treppen", &feature),
            feature_tags("hamburg", "fk-treppen", &feature)
        );
    }

    /// A set may give its rules the building parts of the buildings under a layer name, and date
    /// the buildings from one of its layers (Berlin: the passages and the 2022 heights, ADR 0149).
    #[test]
    fn a_set_may_name_building_parts_and_footprint_dates() {
        let berlin = drawing_of_source("geoportal-berlin/").unwrap();
        assert_eq!(berlin.building_parts, Some("building-parts"));
        let dates = berlin.footprint_dates.as_ref().unwrap();
        assert_eq!(dates.layer, "gebaeudehoehen");
        let mut buildings = [json!({"properties": {"oid": "B1"}})];
        (dates.join)(
            &mut buildings,
            &[json!({"properties": {"gml_id": "B1", "grundrissaktualitaet": "2022-03-01"}})],
        );
        assert_eq!(buildings[0]["properties"]["aktualit"], "2022-03-01");
        let hamburg = drawing_of_source("lgv-feinkartierung/fk-treppen").unwrap();
        assert_eq!(hamburg.building_parts, None);
        assert!(hamburg.footprint_dates.is_none());
    }

    /// A feature is named `<id_prefix>/<layer>/<feature id>`, which stands in for a source id it
    /// lacks; Berlin keeps its older `berlin/…` (ADR 0149).
    #[test]
    fn a_set_names_its_features_by_its_id_prefix() {
        let berlin = drawing_of_source("geoportal-berlin/").unwrap();
        assert_eq!(berlin.id_prefix, "berlin");
        let hamburg = drawing_of_source("lgv-feinkartierung/").unwrap();
        assert_eq!(hamburg.id_prefix, "lgv-feinkartierung");
        let lamp = json!({"type": "Feature", "id": "beleuchtung.7",
            "geometry": {"type": "Point", "coordinates": [392400.0, 5820400.0]},
            "properties": {}});
        let tagged = set_features(berlin, Crs::Utm33, "beleuchtung", &[lamp]);
        assert_eq!(tagged[0].id, "berlin/beleuchtung/beleuchtung.7");
    }

    #[test]
    fn a_feature_is_tagged_with_the_prefix_of_its_set() {
        let feature = json!({"properties": {"inhalt": "Geländer", "objectid": 7, "leer": " ", "nichts": null}});
        assert_eq!(
            feature_tags("hamburg", "fk-strasse-linien", &feature),
            [
                ("hamburg:inhalt".to_string(), "Geländer".to_string()),
                ("hamburg:layer".to_string(), "fk-strasse-linien".to_string()),
                ("hamburg:objectid".to_string(), "7".to_string()),
            ]
        );
    }

    #[test]
    fn the_rules_of_every_built_in_set_parse_and_draw_known_symbols() {
        let registry = crate::adapters::registry();
        let mut checked = 0;
        for adapter in registry.adapters() {
            for set in adapter.extras() {
                // A set the engine still draws by its own code brings no rules yet (Berlin).
                let Some(drawing) = set.drawing().filter(|d| d.generic) else {
                    continue;
                };
                let rules = Rules::from_toml(drawing.rules)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", set.info().key));
                // The sets draw on sprint and schoolyard maps.
                for kind in [MapKind::Sprint, MapKind::Schoolyard] {
                    let symbols = kind.symbol_set(4000);
                    for code in rules.codes(kind) {
                        assert!(
                            symbols.id_for_code(&code).is_some(),
                            "{}: {code} on a {kind:?} map",
                            set.info().key
                        );
                    }
                }
                checked += 1;
            }
        }
        assert!(checked >= 1);
    }

    /// The rank of a set's objects comes from the data of its drawing: Berlin's survey, registers
    /// and cadastre layers, and Hamburg's survey (ADR 0149).
    #[test]
    fn a_source_ranks_by_the_data_of_its_set() {
        use crate::build::dedup::Rank;
        assert_eq!(
            rank_of_source("geoportal-berlin/sb-gelaender"),
            Some(Rank::Survey)
        );
        assert_eq!(
            rank_of_source("geoportal-berlin/beleuchtung"),
            Some(Rank::Register)
        );
        assert_eq!(
            rank_of_source("geoportal-berlin/strassenbaeume"),
            Some(Rank::Register)
        );
        assert_eq!(
            rank_of_source("geoportal-berlin/bauwerke-linien"),
            Some(Rank::Alkis)
        );
        assert_eq!(
            rank_of_source("lgv-feinkartierung/fk-treppen"),
            Some(Rank::Survey)
        );
        assert_eq!(rank_of_source("osm"), None);
    }

    /// The registers a set names in its credit line, by the file they are stored in.
    #[test]
    fn berlin_names_the_registers_of_its_credit_line() {
        assert_eq!(
            credited_layers().collect::<Vec<_>>(),
            [
                ("geoportal-berlin", "beleuchtung"),
                ("geoportal-berlin", "zierbrunnen"),
                ("geoportal-berlin", "trinkwasserbrunnen"),
            ]
        );
    }

    /// Which of Berlin's points beat which others is data of its set, in order: the registers
    /// first, then the survey (ADR 0149).
    #[test]
    fn berlin_brings_its_point_dedups() {
        let berlin = drawing_of_source("geoportal-berlin/").unwrap();
        let winners: Vec<(&str, &str)> = berlin.point_dedups.iter().map(|d| d.winner).collect();
        assert_eq!(winners.len(), 13, "{winners:?}");
        assert_eq!(
            winners[0],
            ("freemapper:source", "geoportal-berlin/beleuchtung")
        );
        assert_eq!(winners[12], ("berlin:layer", "aw_spielgeraet"));
        // Every set's come after one another in the order of the registry.
        let all: Vec<(&str, &str)> = point_dedups().map(|d| d.winner).collect();
        assert_eq!(all[..13], winners[..]);
        assert!(all.contains(&("hamburg:control", "bench")), "{all:?}");
    }

    /// Berlin's control-site kinds, the tags its candidates keep, its fountains and the bridge
    /// decks that may win a duplicate are data of its set (ADR 0149).
    #[test]
    fn berlin_brings_its_control_kinds_kept_tags_fountains_and_bridges() {
        let berlin = drawing_of_source("geoportal-berlin/sb-moebel").unwrap();
        assert!(berlin.control_kinds.contains(&("av_poller", "bollard")));
        assert!(
            berlin
                .control_kinds
                .contains(&("beleuchtung", "street_lamp"))
        );
        assert!(berlin.kept_tags.contains(&"berlin:material"));
        assert!(
            berlin
                .fountain_tags
                .contains(&("berlin:layer", "bv_springbrunnen_zierbrunnen"))
        );
        assert_eq!(
            berlin.winning_areas,
            [("berlin:layer", "bauwerke-flaechen")]
        );
    }

    /// Berlin's set brings its rules; the engine draws Berlin's layers through them (ADR 0149).
    #[test]
    fn berlin_brings_its_rules() {
        let berlin = drawing_of_source("geoportal-berlin/bauwerke-linien").unwrap();
        assert!(berlin.rules.contains("berlin:layer=bauwerke-linien"));
        assert!(Rules::from_toml(berlin.rules).is_ok());
    }

    /// A line of a type a set names in `line_middles` gives a point at the middle of its extent
    /// too, tagged `<prefix>:point=middle` (Berlin's surveyed benches, ADR 0149).
    #[test]
    fn a_named_line_gives_a_point_at_its_middle() {
        use crate::crs::LatLon;
        use crate::sources::osm::{OsmFeature, OsmGeometry};
        let berlin = drawing_of_source("geoportal-berlin/sb-moebel").unwrap();
        assert!(
            berlin
                .line_middles
                .contains(&("berlin:layer", "bj_sitzbank"))
        );
        let line = |layer: &str| OsmFeature {
            id: "berlin/sb-moebel/1".to_string(),
            tags: vec![("berlin:layer".to_string(), layer.to_string())],
            geometry: OsmGeometry::Line(vec![
                LatLon {
                    lat: 52.0,
                    lon: 13.0,
                },
                LatLon {
                    lat: 52.0002,
                    lon: 13.0004,
                },
            ]),
        };
        let out = with_line_middles(vec![line("bj_sitzbank"), line("av_poller")], berlin);
        assert_eq!(out.len(), 3);
        let OsmGeometry::Point(middle) = &out[2].geometry else {
            panic!("{:?}", out[2].geometry)
        };
        assert!((middle.lat - 52.0001).abs() < 1e-9 && (middle.lon - 13.0002).abs() < 1e-9);
        assert!(
            out[2]
                .tags
                .contains(&("berlin:point".to_string(), "middle".to_string()))
        );
    }

    /// The lines of a layer a set names in `notch_free_layers` lose their notches (Berlin's
    /// kerbs around tree pits, ADR 0149).
    #[test]
    fn berlin_names_its_notch_free_layers() {
        let berlin = drawing_of_source("geoportal-berlin/sb-bordstein").unwrap();
        assert_eq!(berlin.notch_free_layers, ["sb-bordstein"]);
    }

    /// The roofs of a set that give way to a canopy of the cadastre (Berlin's surveyed bus
    /// shelters, ADR 0149).
    #[test]
    fn berlin_names_the_roofs_that_yield_to_canopies() {
        let berlin = drawing_of_source("geoportal-berlin/sb-objekte").unwrap();
        assert_eq!(
            berlin.canopy_yielding,
            [("berlin:layer", "br_fahrgastunterstand")]
        );
    }
}
