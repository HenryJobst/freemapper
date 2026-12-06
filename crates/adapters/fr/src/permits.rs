// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of France (ADR 0241): the protected areas of nature
//! conservation of the INPN (Muséum national d'histoire naturelle) and the public forests of the
//! ONF, both served by the WFS of the Géoplateforme of IGN, the one host the adapter asks. The
//! service is open, needs no login and answers GeoJSON in WGS 84.
//!
//! Two quirks shape the request:
//!
//! - The box is asked as `BBOX=lon,lat,lon,lat,EPSG:4326` with `SRSNAME=EPSG:4326`: that short
//!   form of the CRS keeps longitude first in the box and in the answer. The form with the URN
//!   (`urn:ogc:def:crs:EPSG::4326`) is latitude first in both, and the filter language of the
//!   service (`CQL_FILTER`) takes longitude first again (the monuments, ADR 0242).
//! - The layers of the INPN name their geometry field differently, so the box goes in the plain
//!   `BBOX` parameter, which needs no field name.
//!
//! A layer holds only the part of France its objects lie in, so a box in a town finds none of
//! most of them. A ZNIEFF is an inventory without a legal protection; the notes list it for
//! information and name no authority for it.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, ProtectedObjectKind,
    Wording,
};
use geo_types::{Geometry, Rect};
use serde_json::{Value, json};

/// The WFS of the Géoplateforme.
pub(crate) const WFS: &str = "https://data.geopf.fr/wfs/ows";

/// The credit line of the INPN data: the layers are those of the MNHN, which publishes them under
/// the Licence Ouverte 2.0 (Etalab).
pub const CREDIT_INPN: &str = "© MNHN - INPN, via la Géoplateforme de l'IGN (Licence Ouverte 2.0)";

/// The credit line of the forests of the ONF (Licence Ouverte 2.0).
pub const CREDIT_ONF: &str = "© ONF, via la Géoplateforme de l'IGN (Licence Ouverte 2.0)";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// A layer of the INPN: its key, its feature type and the kind of its areas.
struct Layer {
    key: &'static str,
    type_name: &'static str,
    kind: ProtectedObjectKind,
}

/// The layers in the order of the notes: the strict protections first.
const LAYERS: [Layer; 11] = [
    Layer {
        key: "parc-national",
        type_name: "patrinat_pn2:pn",
        kind: ProtectedObjectKind::NationalParkFr,
    },
    Layer {
        key: "reserve-naturelle-nationale",
        type_name: "patrinat_rnn:rnn",
        kind: ProtectedObjectKind::NationalNatureReserveFr,
    },
    Layer {
        key: "reserve-naturelle-regionale",
        type_name: "patrinat_rnr:rnr",
        kind: ProtectedObjectKind::RegionalNatureReserveFr,
    },
    Layer {
        key: "natura2000-habitats",
        type_name: "patrinat_sic:sic",
        kind: ProtectedObjectKind::Natura2000HabitatsFr,
    },
    Layer {
        key: "natura2000-oiseaux",
        type_name: "patrinat_zps:zps",
        kind: ProtectedObjectKind::Natura2000BirdsFr,
    },
    Layer {
        key: "arrete-biotope",
        type_name: "patrinat_apb:apb",
        kind: ProtectedObjectKind::BiotopeOrderFr,
    },
    Layer {
        key: "reserve-biologique",
        type_name: "patrinat_rb:rb",
        kind: ProtectedObjectKind::BiologicalReserveFr,
    },
    Layer {
        key: "parc-naturel-regional",
        type_name: "patrinat_pnr:pnr",
        kind: ProtectedObjectKind::RegionalNatureParkFr,
    },
    Layer {
        key: "conservatoire-du-littoral",
        type_name: "patrinat_cdl2:cdl",
        kind: ProtectedObjectKind::CoastalConservatoryFr,
    },
    Layer {
        key: "znieff1",
        type_name: "patrinat_znieff1:znieff1",
        kind: ProtectedObjectKind::Znieff1Fr,
    },
    Layer {
        key: "znieff2",
        type_name: "patrinat_znieff2:znieff2",
        kind: ProtectedObjectKind::Znieff2Fr,
    },
];

/// The keys of [`LAYERS`].
const KEYS: [&str; 11] = [
    "parc-national",
    "reserve-naturelle-nationale",
    "reserve-naturelle-regionale",
    "natura2000-habitats",
    "natura2000-oiseaux",
    "arrete-biotope",
    "reserve-biologique",
    "parc-naturel-regional",
    "conservatoire-du-littoral",
    "znieff1",
    "znieff2",
];

/// The feature type of the public forests of the ONF.
const FOREST_TYPE: &str = "ONF.FORETS_PUBLIQUES:ONF_FORETS_PUBLIQUES";

/// The sources of France: nature conservation and public forests, then the monuments and sites
/// of the Géoportail de l'Urbanisme and the administrative units of IGN.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(Inpn {
            info: PermitSourceInfo {
                key: "inpn",
                label: Wording {
                    en: "INPN (Muséum national d'histoire naturelle)",
                    de: "INPN (Muséum national d'histoire naturelle)",
                },
                what: Wording {
                    en: "protected areas of nature conservation and ZNIEFF",
                    de: "Schutzgebiete des Naturschutzes und ZNIEFF",
                },
                credit: CREDIT_INPN,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "only the sites the INPN holds are in it; the ZNIEFF are an inventory \
                         without a legal protection",
                    de: "nur die Gebiete, die das INPN führt; die ZNIEFF sind ein Inventar \
                         ohne rechtlichen Schutz",
                }),
                layers: &KEYS,
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
        }),
        Box::new(Forests {
            info: PermitSourceInfo {
                key: "onf-forets-publiques",
                label: Wording {
                    en: "Office national des forêts (ONF)",
                    de: "Office national des forêts (ONF)",
                },
                what: Wording {
                    en: "public forests under the forest regime",
                    de: "öffentliche Wälder unter dem Forstregime",
                },
                credit: CREDIT_ONF,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "private forests are in no open layer, and a public forest the ONF \
                         does not manage is not in this one",
                    de: "private Wälder stehen in keiner offenen Ebene, und ein öffentlicher \
                         Wald, den der ONF nicht verwaltet, steht nicht in dieser",
                }),
                layers: &["forets-publiques"],
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
        }),
        crate::gpu::source(),
        crate::boundaries::source(),
    ]
}

/// The URL of the features of `type_name` inside `bbox` (WGS 84): the box longitude first, as the
/// short CRS form takes it.
pub(crate) fn box_url(type_name: &str, bbox: &Rect<f64>) -> String {
    format!(
        "{WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}\
         &outputFormat=application/json&SRSNAME=EPSG:4326\
         &BBOX={:.6},{:.6},{:.6},{:.6},EPSG:4326",
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y,
    )
}

/// The features of one answer. The service answers an error as XML.
pub(crate) fn read_page(url: &str, bytes: &[u8]) -> Result<Vec<Value>, FetchError> {
    let wrong = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut value: Value = serde_json::from_slice(bytes).map_err(|e| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
            200,
        );
        wrong(format!("the answer is not GeoJSON ({e}): {start}"))
    })?;
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => Err(wrong("the answer is not a FeatureCollection".to_string())),
    }
}

/// Asks `url` and reads its features, each cut down by `slim` (a feature without a shape is
/// dropped there).
pub(crate) fn fetch_features(
    fetcher: &dyn Fetcher,
    url: &str,
    part: &Path,
    slim: impl Fn(Value) -> Option<Value>,
) -> Result<Vec<Value>, FetchError> {
    let features =
        get_limited_with_retries(fetcher, url, part, MAX_BYTES, |bytes| read_page(url, bytes))?;
    Ok(features.into_iter().filter_map(slim).collect())
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank.
pub(crate) fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
pub(crate) fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// The protected areas of the INPN.
struct Inpn {
    info: PermitSourceInfo,
}

/// What the notes read of an area: the shape, the name and who looks after it. The INPN gives the
/// manager (`gest_site`) for most sites and the operator (`operateur`, often the authority) for
/// the others; the first that is there is kept. The rest of the record stays out of the store.
fn slim_area(feature: Value) -> Option<Value> {
    let name = property(&feature, "nom_site");
    let manager = property(&feature, "gest_site").or_else(|| property(&feature, "operateur"));
    let mut kept = serde_json::Map::new();
    if let Some(name) = name {
        kept.insert("nom_site".into(), json!(name));
    }
    if let Some(manager) = manager {
        kept.insert("gestionnaire".into(), json!(manager));
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The name of an area with its manager in brackets, as "Gâtinais Français (Syndicat mixte …)";
/// the name alone where the data name no manager or the manager is the name.
fn area_name(feature: &Value) -> Option<String> {
    let name = property(feature, "nom_site")?;
    Some(match property(feature, "gestionnaire") {
        Some(manager) if manager != name => format!("{name} ({manager})"),
        _ => name,
    })
}

impl PermitSource for Inpn {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Fr)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        LAYERS
            .iter()
            .map(|layer| fetch_features(fetcher, &box_url(layer.type_name, bbox), part, slim_area))
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let Some(layer) = LAYERS.iter().find(|l| l.key == layer) else {
            return Vec::new();
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind: layer.kind,
                        name: area_name(feature),
                        citation: None,
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The public forests of the ONF.
struct Forests {
    info: PermitSourceInfo,
}

/// What the notes read of a forest: the shape, the name and whether it is a forest of the State
/// (`cdom_frt` is `OUI` for a forêt domaniale, `NON` for the others).
fn slim_forest(feature: Value) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    if let Some(name) = property(&feature, "llib_frt") {
        kept.insert("llib_frt".into(), json!(name));
    }
    if let Some(domanial) = property(&feature, "cdom_frt") {
        kept.insert("cdom_frt".into(), json!(domanial));
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The kind of a forest: a forest of the State when the data say `OUI`, else another public
/// forest (a forest without the flag counts as that, which is the wider and safer reading).
fn forest_kind(feature: &Value) -> ProtectedObjectKind {
    match property(feature, "cdom_frt").as_deref() {
        Some("OUI") => ProtectedObjectKind::StateForestFr,
        _ => ProtectedObjectKind::PublicForestFr,
    }
}

impl PermitSource for Forests {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Fr)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        Ok(vec![fetch_features(
            fetcher,
            &box_url(FOREST_TYPE, bbox),
            part,
            slim_forest,
        )?])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "forets-publiques" {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind: forest_kind(feature),
                        name: property(feature, "llib_frt"),
                        citation: None,
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;

    use super::*;

    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/permits/");

    fn rect() -> Rect<f64> {
        Rect::new(
            coord! { x: 2.616, y: 48.405 },
            coord! { x: 2.632, y: 48.413 },
        )
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{DIR}{name}")).unwrap()
    }

    fn area(name: Option<&str>, manager: Option<&str>) -> Value {
        let mut properties = json!({"id_mnhn": "FR1", "area_sig": 3.0});
        if let Some(name) = name {
            properties["nom_site"] = json!(name);
        }
        if let Some(manager) = manager {
            properties["gest_site"] = json!(manager);
        }
        json!({
            "type": "Feature",
            "geometry": {"type": "MultiPolygon", "coordinates":
                [[[[2.61, 48.40], [2.64, 48.40], [2.64, 48.42], [2.61, 48.42], [2.61, 48.40]]]]},
            "properties": properties,
        })
    }

    #[test]
    fn every_layer_has_a_plain_key_a_feature_type_and_a_kind_of_its_own() {
        assert_eq!(LAYERS.len(), KEYS.len());
        for (layer, key) in LAYERS.iter().zip(KEYS) {
            assert_eq!(layer.key, key);
            assert!(freemapper_adapter_api::permits::plain_key(key), "{key}");
            assert!(layer.type_name.starts_with("patrinat_"), "{key}");
        }
        let mut kinds: Vec<_> = LAYERS.iter().map(|l| format!("{:?}", l.kind)).collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), LAYERS.len());
        assert_eq!(sources()[0].info().layers, &KEYS);
        assert_eq!(sources()[1].info().layers, &["forets-publiques"]);
    }

    #[test]
    fn the_box_goes_longitude_first_with_the_short_form_of_the_crs() {
        let url = box_url("patrinat_sic:sic", &rect());
        assert!(url.starts_with(WFS), "{url}");
        assert!(url.contains("TYPENAMES=patrinat_sic:sic&"), "{url}");
        assert!(url.contains("SRSNAME=EPSG:4326&"), "{url}");
        assert!(!url.contains("urn:ogc"), "{url}");
        assert!(url.contains("outputFormat=application/json"), "{url}");
        assert!(
            url.ends_with("BBOX=2.616000,48.405000,2.632000,48.413000,EPSG:4326"),
            "{url}"
        );
    }

    /// The area as the store keeps it.
    fn stored(name: Option<&str>, manager: Option<&str>) -> Value {
        slim_area(area(name, manager)).unwrap()
    }

    #[test]
    fn an_area_is_named_with_its_manager_where_the_data_name_one() {
        assert_eq!(
            area_name(&stored(Some("Aiguilles Rouges"), Some("Asters-CEN 74"))).as_deref(),
            Some("Aiguilles Rouges (Asters-CEN 74)")
        );
        assert_eq!(
            area_name(&stored(Some("Vanoise"), None)).as_deref(),
            Some("Vanoise")
        );
        // A manager that is the name says nothing more.
        assert_eq!(
            area_name(&stored(Some("ONF"), Some("ONF"))).as_deref(),
            Some("ONF")
        );
        // Without a name there is no name, whatever the manager is.
        assert_eq!(area_name(&stored(None, Some("ONF"))), None);
        assert_eq!(area_name(&stored(Some("  "), Some("ONF"))), None);
    }

    #[test]
    fn the_store_keeps_the_shape_the_name_and_one_manager_only() {
        let mut feature = area(Some("Chêne Brûlé (du)"), Some("ONF"));
        feature["properties"]["operateur"] = json!("Office National des Forêts");
        let slimmed = slim_area(feature).unwrap();
        let properties = slimmed["properties"].as_object().unwrap();
        let mut keys: Vec<&str> = properties.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["gestionnaire", "nom_site"]);
        // The manager wins over the operator; the operator stands in where there is none.
        assert_eq!(properties["gestionnaire"], "ONF");
        let mut feature = area(Some("Ile De Thérouanne"), None);
        feature["properties"]["operateur"] = json!("DRIEAT");
        assert_eq!(
            slim_area(feature).unwrap()["properties"]["gestionnaire"],
            "DRIEAT"
        );
        assert!(slimmed["geometry"]["coordinates"].is_array());
        // A feature without a shape is no area.
        let mut shapeless = area(Some("x"), None);
        shapeless["geometry"] = Value::Null;
        assert!(slim_area(shapeless).is_none());
        let mut missing = area(Some("x"), None);
        missing.as_object_mut().unwrap().remove("geometry");
        assert!(slim_area(missing).is_none());
    }

    #[test]
    fn an_answer_is_its_features_and_anything_else_is_an_error_that_names_it() {
        let ok = br#"{"type":"FeatureCollection","features":[{"a":1}]}"#;
        assert_eq!(read_page("u", ok).unwrap().len(), 1);
        let xml = read_page("u", b"<ows:ExceptionReport>no</ows:ExceptionReport>").unwrap_err();
        assert!(xml.to_string().contains("not GeoJSON"), "{xml}");
        let none = read_page("u", br#"{"type":"FeatureCollection"}"#).unwrap_err();
        assert!(none.to_string().contains("FeatureCollection"), "{none}");
    }

    #[test]
    fn each_layer_gives_its_kind_and_the_name_of_its_areas() {
        let source = &sources()[0];
        let features = vec![
            slim_area(area(Some("Massif de Fontainebleau"), Some("DREAL"))).unwrap(),
            slim_area(area(Some("Gâtinais Français"), None)).unwrap(),
        ];
        for layer in &LAYERS {
            let found = source.findings(layer.key, &features);
            assert_eq!(found.len(), 2, "{}", layer.key);
            let FindingKind::ProtectedObject {
                kind,
                name,
                citation,
            } = &found[0].kind
            else {
                panic!("a protected object");
            };
            assert_eq!(*kind, layer.kind);
            assert_eq!(name.as_deref(), Some("Massif de Fontainebleau (DREAL)"));
            assert!(citation.is_none());
        }
        // An unknown layer and an area without a shape give nothing.
        assert!(source.findings("anders", &features).is_empty());
        let shapeless = vec![json!({"type": "Feature", "properties": {"nom_site": "x"}})];
        assert!(source.findings("znieff1", &shapeless).is_empty());
        assert_eq!(source.country(), Some(Country::Fr));
    }

    #[test]
    fn the_fetch_asks_every_layer_once_and_returns_them_in_order() {
        let source = &sources()[0];
        let fetcher = MapFetcher::default();
        for layer in &LAYERS {
            let body = match layer.key {
                "natura2000-habitats" => fixture("natura2000-habitats-fontainebleau.json"),
                "znieff1" => fixture("znieff1-fontainebleau.json"),
                _ => json!({"type": "FeatureCollection", "features": []})
                    .to_string()
                    .into_bytes(),
            };
            fetcher.insert(&box_url(layer.type_name, &rect()), body);
        }
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap();
        assert_eq!(layers.len(), KEYS.len());
        let counts: Vec<usize> = layers.iter().map(Vec::len).collect();
        assert_eq!(counts, [0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0]);
        assert_eq!(fetcher.log.borrow().len(), KEYS.len());
        let found = source.findings("natura2000-habitats", &layers[3]);
        let FindingKind::ProtectedObject { kind, name, .. } = &found[0].kind else {
            panic!("a protected object");
        };
        assert_eq!(*kind, ProtectedObjectKind::Natura2000HabitatsFr);
        assert_eq!(
            name.as_deref(),
            Some("Massif de Fontainebleau (DREAL ILE-DE-FRANCE)")
        );
    }

    #[test]
    fn a_layer_that_fails_stops_the_fetch_and_names_the_layer() {
        let source = &sources()[0];
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let error = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap_err();
        assert!(error.to_string().contains("patrinat_pn2"), "{error}");
    }

    #[test]
    fn a_forest_of_the_state_and_another_public_forest_are_told_apart() {
        let source = &sources()[1];
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &box_url(FOREST_TYPE, &rect()),
            fixture("forets-publiques.json"),
        );
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap();
        assert_eq!(layers.len(), 1);
        let found = source.findings("forets-publiques", &layers[0]);
        let kinds: Vec<(ProtectedObjectKind, Option<&str>)> = found
            .iter()
            .map(|f| match &f.kind {
                FindingKind::ProtectedObject { kind, name, .. } => (*kind, name.as_deref()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                (
                    ProtectedObjectKind::StateForestFr,
                    Some("Forêt domaniale de Fontainebleau")
                ),
                (
                    ProtectedObjectKind::PublicForestFr,
                    Some("Forêt communale d'Annecy-Fier")
                ),
            ]
        );
        assert!(source.findings("autre", &layers[0]).is_empty());
        assert_eq!(source.country(), Some(Country::Fr));
    }

    #[test]
    fn a_forest_without_the_flag_counts_as_another_public_forest() {
        let flagged = |flag: Option<&str>| {
            let mut properties = json!({"llib_frt": "Forêt du Grand-Annecy"});
            if let Some(flag) = flag {
                properties["cdom_frt"] = json!(flag);
            }
            json!({"properties": properties})
        };
        assert_eq!(
            forest_kind(&flagged(Some("OUI"))),
            ProtectedObjectKind::StateForestFr
        );
        assert_eq!(
            forest_kind(&flagged(Some("NON"))),
            ProtectedObjectKind::PublicForestFr
        );
        assert_eq!(
            forest_kind(&flagged(Some(" "))),
            ProtectedObjectKind::PublicForestFr
        );
        assert_eq!(
            forest_kind(&flagged(None)),
            ProtectedObjectKind::PublicForestFr
        );
        // The store keeps the name, the flag and the shape, and nothing of the rest.
        let mut feature = area(None, None);
        feature["properties"] = json!({
            "iidtn_frt": "F10491M", "llib_frt": "Forêt domaniale de Fontainebleau",
            "cdom_frt": "OUI", "cinse_dep": "77"
        });
        let slimmed = slim_forest(feature).unwrap();
        let mut keys: Vec<&str> = slimmed["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["cdom_frt", "llib_frt"]);
        let mut shapeless = area(None, None);
        shapeless["geometry"] = Value::Null;
        assert!(slim_forest(shapeless).is_none());
    }

    #[test]
    fn the_credit_lines_name_the_publisher_and_the_licence() {
        for credit in [CREDIT_INPN, CREDIT_ONF] {
            assert!(credit.contains("Licence Ouverte 2.0"), "{credit}");
            assert!(credit.contains("Géoplateforme"), "{credit}");
        }
        assert!(CREDIT_INPN.contains("INPN"));
        assert!(CREDIT_ONF.contains("ONF"));
        let all = sources();
        assert_eq!(all[0].info().credit, CREDIT_INPN);
        assert_eq!(all[1].info().credit, CREDIT_ONF);
    }

    #[test]
    fn the_adapter_brings_the_four_sources_in_order() {
        use freemapper_adapter_api::adapter::RegionAdapter;
        let adapter = crate::france::France::new(&[]);
        let keys: Vec<&str> = adapter
            .permit_sources()
            .iter()
            .map(|s| s.info().key)
            .collect();
        assert_eq!(
            keys,
            [
                "inpn",
                "onf-forets-publiques",
                "gpu-servitudes",
                "admin-express"
            ]
        );
        assert!(
            adapter
                .permit_sources()
                .iter()
                .all(|s| s.country() == Some(Country::Fr))
        );
    }
}
