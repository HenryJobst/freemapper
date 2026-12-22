// SPDX-License-Identifier: AGPL-3.0-or-later

//! The source of the permit notes of Norway (ADR 0275): the nature protection areas
//! (naturvernområder) of the Miljødirektoratet, an ArcGIS MapServer that needs no key and answers
//! GeoJSON. The data come under the Norwegian licence for public data (NLOD 2.0).
//!
//! The monuments of the Riksantikvaren (Askeladden) are not read: the terms of the data ask for
//! the written permission of the agency before they are passed on, and the notes are passed on.
//! The notes carry a hint on the monuments instead, as the notes of Austria do.
//!
//! A box is asked as `geometry=minLon,minLat,maxLon,maxLat` with `inSR=4326` and `f=geojson`; the
//! answer holds at most 2000 features, far more than a map area holds.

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

/// The credit line of the protection areas, as the catalogue asks: "Miljødirektoratet" as the
/// reference, under NLOD 2.0.
pub const CREDIT: &str = "Kilde: Miljødirektoratet (NLOD 2.0)";

/// The layer `naturvern_omrade` of the MapServer `vern`.
pub(crate) const PROTECTED_AREAS: &str =
    "https://kart.miljodirektoratet.no/arcgis/rest/services/vern/MapServer/0/query";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The sources of Norway.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![Box::new(Protection {
        info: PermitSourceInfo {
            key: "md-naturvern",
            label: Wording {
                en: "Miljødirektoratet (nature protection areas)",
                de: "Miljødirektoratet (Naturschutzgebiete)",
            },
            what: Wording {
                en: "protected areas (national parks, nature reserves, landscape protection areas \
                     and other protections under the Nature Diversity Act)",
                de: "Schutzgebiete (Nationalparks, Naturreservate, Landschaftsschutzgebiete und \
                     andere Schutzformen des Naturmangfoldgesetzes)",
            },
            credit: CREDIT,
            note: None,
            sampled: false,
            gaps: Some(Wording {
                en: "the areas that are only proposed, the cultural heritage (the monuments of \
                     the Riksantikvaren are not read), the municipalities and the owners of \
                     forest are not in this source",
                de: "die nur vorgeschlagenen Gebiete, das Kulturerbe (die Denkmäler der \
                     Riksantikvaren werden nicht gelesen), die Gemeinden und die Eigentümer des \
                     Waldes stehen nicht in dieser Quelle",
            }),
            layers: &["areas"],
            sections: &[PermitSection::ProtectedObjects],
            offices: None,
        },
    })]
}

/// The URL of the protection areas inside `bbox` (WGS 84, longitude first).
fn box_url(bbox: &Rect<f64>) -> String {
    format!(
        "{PROTECTED_AREAS}?where=1%3D1&geometry={:.6},{:.6},{:.6},{:.6}\
         &geometryType=esriGeometryEnvelope&inSR=4326&outSR=4326&spatialRel=esriSpatialRelIntersects\
         &outFields=navn,verneformAggregert&returnGeometry=true&f=geojson",
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y,
    )
}

/// The features of one answer. The service answers an error as JSON with an `error` member.
fn read_page(url: &str, bytes: &[u8]) -> Result<Vec<Value>, FetchError> {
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
    if let Some(error) = value.get("error") {
        return Err(wrong(format!(
            "the service answered an error: {}",
            one_line(&error.to_string(), 200)
        )));
    }
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => Err(wrong("the answer is not a FeatureCollection".to_string())),
    }
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank.
fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// A feature cut down to its shape, its name and its form of protection; a feature without a
/// shape is dropped.
fn slim(feature: Value) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    for key in ["navn", "verneformAggregert"] {
        if let Some(value) = property(&feature, key) {
            kept.insert(key.to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The form of protection as it reads in a name: the five forms that carry a plain word, none for
/// the other fredninger.
fn form(aggregated: &str) -> Option<&'static str> {
    match aggregated {
        "naturreservat" => Some("naturreservat"),
        "landskapsvernområde" => Some("landskapsvernområde"),
        "nasjonalpark" => Some("nasjonalpark"),
        "marintVerneområde" => Some("marint verneområde"),
        _ => None,
    }
}

/// The name of an area as the notes list it: its name and, in brackets, its form of protection.
fn name_of(feature: &Value) -> Option<String> {
    let name = property(feature, "navn")?;
    Some(
        match property(feature, "verneformAggregert")
            .as_deref()
            .and_then(form)
        {
            Some(form) => format!("{name} ({form})"),
            None => name,
        },
    )
}

/// The protection areas of the Miljødirektoratet.
struct Protection {
    info: PermitSourceInfo,
}

impl PermitSource for Protection {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::No)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let url = box_url(bbox);
        let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
            read_page(&url, bytes)
        })?;
        Ok(vec![features.into_iter().filter_map(slim).collect()])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "areas" {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind: ProtectedObjectKind::ProtectedAreaNo,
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
    use freemapper_adapter_api::permits::plain_key;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;

    use super::*;

    fn rect() -> Rect<f64> {
        Rect::new(
            coord! { x: 10.690, y: 59.920 },
            coord! { x: 10.720, y: 59.940 },
        )
    }

    fn feature(properties: Value) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[10.69, 59.92], [10.72, 59.92], [10.72, 59.94], [10.69, 59.94], [10.69, 59.92]]]},
            "properties": properties,
        })
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features})).unwrap()
    }

    #[test]
    fn the_source_has_a_plain_key_a_credit_and_the_country() {
        let sources = sources();
        assert_eq!(sources.len(), 1);
        let info = sources[0].info();
        assert!(plain_key(info.key) && info.layers.iter().all(|l| plain_key(l)));
        assert_eq!(info.credit, "Kilde: Miljødirektoratet (NLOD 2.0)");
        assert!(info.gaps.is_some());
        assert_eq!(info.layers, &["areas"]);
        assert_eq!(info.sections, &[PermitSection::ProtectedObjects]);
        assert_eq!(sources[0].country(), Some(Country::No));
    }

    #[test]
    fn a_box_goes_longitude_first_in_wgs_84_and_asks_for_geojson() {
        let url = box_url(&rect());
        assert!(url.starts_with(PROTECTED_AREAS), "{url}");
        assert!(
            url.contains("geometry=10.690000,59.920000,10.720000,59.940000&"),
            "{url}"
        );
        for part in [
            "inSR=4326",
            "outSR=4326",
            "geometryType=esriGeometryEnvelope",
            "spatialRel=esriSpatialRelIntersects",
            "outFields=navn,verneformAggregert",
            "f=geojson",
        ] {
            assert!(url.contains(part), "{part}: {url}");
        }
    }

    #[test]
    fn the_host_of_the_service_is_named_by_the_adapter() {
        assert!(PROTECTED_AREAS.starts_with("https://kart.miljodirektoratet.no/"));
        assert!(crate::norway::HOSTS.contains(&"kart.miljodirektoratet.no"));
    }

    #[test]
    fn an_area_is_a_protected_object_named_with_its_form() {
        let source = &sources()[0];
        let kept = slim(feature(json!({
            "navn": " Maridalen ", "verneformAggregert": "landskapsvernområde", "kommune": "Oslo",
        })))
        .unwrap();
        assert_eq!(
            kept["properties"],
            json!({"navn": "Maridalen", "verneformAggregert": "landskapsvernområde"})
        );
        let found = source.findings("areas", std::slice::from_ref(&kept));
        assert_eq!(found.len(), 1);
        assert!(matches!(
            &found[0].kind,
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::ProtectedAreaNo,
                name: Some(name),
                citation: None,
            } if name == "Maridalen (landskapsvernområde)"
        ));
        assert!(source.findings("other", &[kept]).is_empty());
    }

    #[test]
    fn the_forms_with_a_plain_word_are_named_and_the_others_are_not() {
        let name = |form: &str| name_of(&feature(json!({"navn": "X", "verneformAggregert": form})));
        assert_eq!(name("naturreservat").as_deref(), Some("X (naturreservat)"));
        assert_eq!(name("nasjonalpark").as_deref(), Some("X (nasjonalpark)"));
        assert_eq!(
            name("marintVerneområde").as_deref(),
            Some("X (marint verneområde)")
        );
        assert_eq!(name("annenFredning").as_deref(), Some("X"));
        // An area without a name is still an area.
        let found = sources()[0].findings("areas", &[feature(json!({}))]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::ProtectedObject { name: None, .. }
        ));
    }

    #[test]
    fn the_answer_is_read_and_an_error_or_a_page_is_refused() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &box_url(&rect()),
            collection(vec![
                feature(json!({"navn": "A"})),
                json!({"type": "Feature", "geometry": null, "properties": {"navn": "no shape"}}),
            ]),
        );
        let dir = tempfile::tempdir().unwrap();
        let layers = sources()[0]
            .fetch(&fetcher, &rect(), &dir.path().join("part"))
            .unwrap();
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].len(), 1, "a feature without a shape is dropped");
        assert_eq!(layers[0][0]["properties"]["navn"], "A");
        assert_eq!(layers[0][0]["geometry"]["type"], "Polygon");

        let error = read_page(
            "u",
            br#"{"error":{"code":400,"message":"Invalid geometry"}}"#,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("Invalid geometry"), "{error}");
        assert!(read_page("u", b"<html>proxy</html>").is_err());
        assert!(read_page("u", br#"{"type":"x"}"#).is_err());
    }
}
