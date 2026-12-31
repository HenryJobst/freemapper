// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the sources of the permit notes read from a service that answers GeoJSON: the features of
//! one answer, their text properties and their shape.

use crate::fetch::{FetchError, one_line};
use geo_types::Geometry;
use serde_json::{Map, Value, json};

/// The features of one answer of `url`. A service may answer an error as XML, or as JSON with a
/// member `error`, and both with the code 200.
pub fn read_page(url: &str, bytes: &[u8]) -> Result<Vec<Value>, FetchError> {
    read_page_and_more(url, bytes).map(|(features, _)| features)
}

/// [`read_page`] and whether more features follow (`exceededTransferLimit`, which ArcGIS writes at
/// the top and in `properties`).
pub fn read_page_and_more(url: &str, bytes: &[u8]) -> Result<(Vec<Value>, bool), FetchError> {
    let (features, rest) = read_document(url, bytes)?;
    let more = [
        &rest["exceededTransferLimit"],
        &rest["properties"]["exceededTransferLimit"],
    ]
    .iter()
    .any(|v| v.as_bool() == Some(true));
    Ok((features, more))
}

/// The features of one answer of `url` and what the answer says beside them (`numberMatched`,
/// `links`). An answer without a list of features is an error with what the service said.
pub fn read_document(url: &str, bytes: &[u8]) -> Result<(Vec<Value>, Value), FetchError> {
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
        Some(Value::Array(features)) => Ok((features, value)),
        _ => {
            let detail = value["detail"]
                .as_str()
                .map(|detail| format!(": {}", one_line(detail, 200)))
                .unwrap_or_default();
            Err(wrong(format!(
                "the answer is not a FeatureCollection{detail}"
            )))
        }
    }
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank.
pub fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
pub fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// A feature cut down to its shape and the properties `keys` that are there; a feature without a
/// shape is dropped.
pub fn slim(feature: Value, keys: &[&str]) -> Option<Value> {
    let mut kept = Map::new();
    for key in keys {
        if let Some(value) = property(&feature, key) {
            kept.insert((*key).to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point() -> Value {
        json!({"type": "Feature", "id": 1,
            "geometry": {"type": "Point", "coordinates": [10.7, 59.9]},
            "properties": {"name": " Østmarka ", "blank": " ", "number": 3, "other": "x"}})
    }

    #[test]
    fn a_document_keeps_what_it_says_beside_its_features() {
        let body = br#"{"features":[{"id":1}],"numberMatched":7,"links":[]}"#;
        let (features, rest) = read_document("u", body).unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(rest["numberMatched"], 7);
        for (body, said) in [
            (&b"<html>proxy</html>"[..], "proxy"),
            (br#"{"error":{"code":400}}"#, "400"),
            (br#"{"detail":"bad bbox","status":400}"#, "bad bbox"),
        ] {
            let error = read_document("https://x.example", body)
                .unwrap_err()
                .to_string();
            assert!(error.contains(said), "{error}");
            assert!(error.contains("https://x.example"), "{error}");
        }
    }

    #[test]
    fn the_features_of_an_answer_are_read_and_a_cut_one_says_that_more_follow() {
        let page = |top: Value| {
            let mut page = json!({"type": "FeatureCollection", "features": [point()]});
            page.as_object_mut()
                .unwrap()
                .extend(top.as_object().unwrap().clone());
            read_page_and_more("u", page.to_string().as_bytes()).unwrap()
        };
        let (features, more) = page(json!({}));
        assert_eq!((features, more), (vec![point()], false));
        assert!(page(json!({"exceededTransferLimit": true})).1);
        assert!(page(json!({"properties": {"exceededTransferLimit": true}})).1);
        assert!(!page(json!({"exceededTransferLimit": false})).1);
    }

    #[test]
    fn an_answer_that_is_no_collection_is_an_error_that_shows_what_came() {
        for (answer, says) in [
            (
                "<ExceptionReport>no such layer</ExceptionReport>",
                "no such layer",
            ),
            (r#"{"error": {"message": "bad geometry"}}"#, "bad geometry"),
            (r#"{"features": 3}"#, "not a FeatureCollection"),
            ("{}", "not a FeatureCollection"),
        ] {
            let error = read_page("https://s", answer.as_bytes())
                .unwrap_err()
                .to_string();
            assert!(
                error.contains(says) && error.contains("https://s"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_slim_feature_keeps_its_shape_and_the_text_asked_for() {
        let kept = slim(point(), &["name", "blank", "number", "missing"]).unwrap();
        assert_eq!(kept["properties"], json!({"name": "Østmarka"}));
        assert_eq!(kept["geometry"], point()["geometry"]);
        let Some(Geometry::Point(at)) = geometry_of(&kept) else {
            panic!("{kept}");
        };
        assert_eq!((at.x(), at.y()), (10.7, 59.9));
        assert!(slim(json!({"geometry": null, "properties": {}}), &[]).is_none());
        assert!(geometry_of(&json!({"geometry": {"type": "Blob"}})).is_none());
    }
}
