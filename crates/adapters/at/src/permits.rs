// SPDX-License-Identifier: AGPL-3.0-or-later

//! The source of the permit notes of Austria (ADR 0224): the protected areas of the nature
//! conservation of the nine states, as the Umweltbundesamt (Environment Agency Austria) puts them
//! together from the INSPIRE services of the states once a year. Its WFS 2.0 is open, without a
//! login, and answers GeoJSON in WGS 84, longitude first.
//!
//! One quirk shapes the request: the box of a WFS 2.0 in EPSG:4326 is read with the axes of the
//! EPSG URN, latitude first (the same box with longitude first finds nothing and gives no
//! error). The service has no paging that the answer needs: a box of a map area holds a few
//! dozen features.
//!
//! The layers are those of the national collection. A zone of a national park, a nature reserve
//! or a biosphere park is a feature of its own in the layer of its kind and is kept: some parks
//! (Kalkalpen, Gesäuse) have only zones in the layer.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, ProtectedObjectKind,
    Wording,
};
use geo_types::{Geometry, Rect};
use serde_json::{Map, Value, json};

/// The host of the service (ArcGIS Online of the Umweltbundesamt).
pub const UMWELTBUNDESAMT_HOST: &str = "dservices7.arcgis.com";

/// The credit line of the collection: the item of the service names the licence CC BY 4.0 and
/// asks for the compilation of the Umweltbundesamt on the INSPIRE services of the states.
pub const CREDIT: &str =
    "© Umweltbundesamt, Zusammenstellung der INSPIRE-Dienste der Länder (CC BY 4.0)";

/// The WFS of the collection of April 2025.
const WFS: &str =
    "https://dservices7.arcgis.com/JhrnFQUbVgiJfOG5/arcgis/services/SG_AT_2025_v_April/WFSServer";

/// The namespace of the feature types of the service.
const NAMESPACE: &str = "SG_AT_2025_v_April";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// A layer of the collection: its key, its feature type and the kind of its areas.
struct Layer {
    key: &'static str,
    type_name: &'static str,
    kind: ProtectedObjectKind,
}

/// The layers in the order of the source.
const LAYERS: [Layer; 8] = [
    Layer {
        key: "nationalpark",
        type_name: "NP_AT",
        kind: ProtectedObjectKind::NationalParkAt,
    },
    Layer {
        key: "naturschutzgebiet",
        type_name: "NSG_AT",
        kind: ProtectedObjectKind::NatureReserveAt,
    },
    Layer {
        key: "europaschutzgebiet",
        type_name: "ESG_AT",
        kind: ProtectedObjectKind::EuropeanProtectedAreaAt,
    },
    Layer {
        key: "landschaftsschutzgebiet",
        type_name: "LSG_AT",
        kind: ProtectedObjectKind::LandscapeProtectionAt,
    },
    Layer {
        key: "geschuetzter-landschaftsteil",
        type_name: "GLT_AT",
        kind: ProtectedObjectKind::ProtectedLandscapePartAt,
    },
    Layer {
        key: "naturpark",
        type_name: "NAP_AT",
        kind: ProtectedObjectKind::NatureParkAt,
    },
    Layer {
        key: "biosphaerenpark",
        type_name: "BP_AT_2025__exkl._St_-_Untere_Mur_",
        kind: ProtectedObjectKind::BiosphereReserveAt,
    },
    Layer {
        key: "sonstige",
        type_name: "S_AT",
        kind: ProtectedObjectKind::OtherProtectedAreaAt,
    },
];

/// The keys of [`LAYERS`].
const KEYS: [&str; 8] = [
    "nationalpark",
    "naturschutzgebiet",
    "europaschutzgebiet",
    "landschaftsschutzgebiet",
    "geschuetzter-landschaftsteil",
    "naturpark",
    "biosphaerenpark",
    "sonstige",
];

/// The sources of Austria.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(Schutzgebiete {
            info: PermitSourceInfo {
                key: "umweltbundesamt",
                label: Wording {
                    en: "Umweltbundesamt",
                    de: "Umweltbundesamt",
                },
                what: Wording {
                    en: "protected areas of nature conservation of the states",
                    de: "Schutzgebiete des Naturschutzes der Länder",
                },
                credit: CREDIT,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the collection is made once a year from the services of the states; \
                     water protection areas, protected forests and monuments are not in it",
                    de: "die Sammlung entsteht einmal im Jahr aus den Diensten der Länder; \
                     Wasserschutzgebiete, Schutzwälder und Denkmäler fehlen darin",
                }),
                layers: &KEYS,
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
        }),
        crate::boundaries::source(),
    ]
}

/// The protected areas of the collection.
struct Schutzgebiete {
    info: PermitSourceInfo,
}

/// The URL of the areas of `layer` inside `bbox` (WGS 84): the box latitude first, as the EPSG
/// URN says.
fn query_url(layer: &Layer, bbox: &Rect<f64>) -> String {
    format!(
        "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames={NAMESPACE}:{}\
         &outputFormat=GEOJSON&srsName=EPSG:4326&bbox={:.6},{:.6},{:.6},{:.6},EPSG:4326",
        layer.type_name,
        bbox.min().y,
        bbox.min().x,
        bbox.max().y,
        bbox.max().x,
    )
}

/// What the notes read of an area: the shape, the name and the zone; the rest of the register
/// (the law, the districts, the ids) stays out of the store.
fn slim(feature: Value) -> Option<Value> {
    let properties = feature.get("properties")?;
    let mut kept = Map::new();
    for key in ["SG_NAME", "ZONEN", "KAT"] {
        if let Some(value) = properties.get(key) {
            kept.insert(key.to_string(), value.clone());
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The features of one answer. The service answers an error as XML with the code 200.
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

/// The name of an area: the name of the park or the reserve and, for a zone, its name, where it
/// adds to it ("Hohe Tauern, Kernzone").
fn name_of(feature: &Value) -> Option<String> {
    let name = property(feature, "SG_NAME")?;
    Some(match property(feature, "ZONEN") {
        Some(zone) if zone.starts_with(&name) => zone,
        Some(zone) => format!("{name}, {zone}"),
        None => name,
    })
}

impl PermitSource for Schutzgebiete {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::At)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        LAYERS
            .iter()
            .map(|layer| {
                let url = query_url(layer, bbox);
                let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
                    read_page(&url, bytes)
                })?;
                Ok(features.into_iter().filter_map(slim).collect())
            })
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
                        name: name_of(feature),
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

    fn rect() -> Rect<f64> {
        Rect::new(coord! { x: 11.38, y: 47.28 }, coord! { x: 11.42, y: 47.31 })
    }

    fn feature(name: &str, zone: Option<&str>) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[11.39, 47.29], [11.41, 47.29], [11.41, 47.30], [11.39, 47.30], [11.39, 47.29]]]},
            "properties": {
                "SG_NAME": name, "ZONEN": zone.unwrap_or(""), "KAT": "NSG",
                "BEZIRK": "Innsbruck", "VO_aktuell": "LGBl. 1/2000", "UBA_ID": "7"
            },
        })
    }

    #[test]
    fn every_layer_has_a_plain_key_and_a_kind_of_its_own() {
        assert_eq!(LAYERS.len(), KEYS.len());
        for (layer, key) in LAYERS.iter().zip(KEYS) {
            assert_eq!(layer.key, key);
            assert!(freemapper_adapter_api::permits::plain_key(key), "{key}");
        }
        let mut kinds: Vec<_> = LAYERS.iter().map(|l| format!("{:?}", l.kind)).collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), LAYERS.len());
        let info = sources()[0].info().layers;
        assert_eq!(info, &KEYS);
    }

    #[test]
    fn the_box_is_asked_latitude_first_with_the_type_of_the_layer() {
        let url = query_url(&LAYERS[1], &rect());
        assert!(url.starts_with(WFS), "{url}");
        assert!(url.contains("typeNames=SG_AT_2025_v_April:NSG_AT"), "{url}");
        assert!(url.contains("srsName=EPSG:4326"), "{url}");
        assert!(
            url.ends_with("bbox=47.280000,11.380000,47.310000,11.420000,EPSG:4326"),
            "{url}"
        );
        // The biosphere layer keeps the odd name of the service.
        assert!(query_url(&LAYERS[6], &rect()).contains(":BP_AT_2025__exkl._St_-_Untere_Mur_&"));
    }

    #[test]
    fn a_zone_is_named_with_its_park_where_the_zone_does_not_say_it() {
        assert_eq!(
            name_of(&feature("Hohe Tauern", Some("Kernzone"))).as_deref(),
            Some("Hohe Tauern, Kernzone")
        );
        // A zone name that starts with the name of the park stands alone.
        assert_eq!(
            name_of(&feature("Kalkalpen", Some("Kalkalpen Naturzone"))).as_deref(),
            Some("Kalkalpen Naturzone")
        );
        assert_eq!(
            name_of(&feature("Gesäuse", Some("Gesäuse"))).as_deref(),
            Some("Gesäuse")
        );
        assert_eq!(
            name_of(&feature("Thayatal", None)).as_deref(),
            Some("Thayatal")
        );
        // Without a name there is no name, but the area stays.
        assert_eq!(name_of(&json!({"properties": {"SG_NAME": " "}})), None);
    }

    #[test]
    fn the_store_keeps_the_shape_the_name_and_the_zone_only() {
        let slimmed = slim(feature("Nordkette", Some("Zone A"))).unwrap();
        let kept: Vec<&str> = slimmed["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(kept, ["KAT", "SG_NAME", "ZONEN"]);
        assert!(slimmed["geometry"]["coordinates"].is_array());
        // A feature without a shape is no area.
        assert!(slim(json!({"properties": {"SG_NAME": "x"}, "geometry": null})).is_none());
        assert!(slim(json!({"properties": {"SG_NAME": "x"}})).is_none());
    }

    #[test]
    fn an_answer_is_its_features_and_anything_else_is_an_error_that_names_it() {
        let ok = br#"{"type":"FeatureCollection","features":[{"a":1}]}"#;
        assert_eq!(read_page("u", ok).unwrap().len(), 1);
        let xml = read_page("u", b"<ExceptionReport>no</ExceptionReport>").unwrap_err();
        assert!(xml.to_string().contains("not GeoJSON"), "{xml}");
        let none = read_page("u", br#"{"type":"FeatureCollection"}"#).unwrap_err();
        assert!(none.to_string().contains("FeatureCollection"), "{none}");
    }

    #[test]
    fn each_layer_gives_its_kind_and_the_name_of_its_areas() {
        let source = &sources()[0];
        let features = vec![
            slim(feature("Nordkette", None)).unwrap(),
            slim(feature("Karwendel", Some("Ruhezone"))).unwrap(),
        ];
        for layer in &LAYERS {
            let found = source.findings(layer.key, &features);
            assert_eq!(found.len(), 2, "{}", layer.key);
            let FindingKind::ProtectedObject { kind, name, .. } = &found[0].kind else {
                panic!("a protected object");
            };
            assert_eq!(*kind, layer.kind);
            assert_eq!(name.as_deref(), Some("Nordkette"));
        }
        // An unknown layer and an area without a shape give nothing.
        assert!(source.findings("anders", &features).is_empty());
        let shapeless = vec![json!({"type": "Feature", "properties": {"SG_NAME": "x"}})];
        assert!(source.findings("nationalpark", &shapeless).is_empty());
    }

    #[test]
    fn the_fetch_asks_every_layer_once_and_returns_them_in_order() {
        let source = &sources()[0];
        let fetcher = MapFetcher::default();
        for layer in &LAYERS {
            let body = if layer.key == "naturschutzgebiet" {
                json!({"type": "FeatureCollection", "features": [feature("Nordkette", None)]})
            } else {
                json!({"type": "FeatureCollection", "features": []})
            };
            fetcher.insert(&query_url(layer, &rect()), body.to_string().into_bytes());
        }
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap();
        assert_eq!(layers.len(), 8);
        assert_eq!(
            layers.iter().map(Vec::len).collect::<Vec<_>>(),
            [0, 1, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(fetcher.log.borrow().len(), 8);
        assert_eq!(source.country(), Some(Country::At));
    }

    #[test]
    fn a_layer_that_fails_stops_the_fetch() {
        let source = &sources()[0];
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let error = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap_err();
        assert!(error.to_string().contains("NP_AT"), "{error}");
    }
}
