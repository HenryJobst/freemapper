// SPDX-License-Identifier: AGPL-3.0-or-later

//! The buildings and the land use of Denmark from GeoDanmark Vektor, asked from the WFS of
//! Datafordeler in the CRS of the map. The service answers GeoJSON when asked for
//! `application/json`, and it takes the API key of the person like every service of Datafordeler
//! ([`crate::keyed`]). The objects come in the schema the engine reads (ALKIS "vereinfacht":
//! `oid`, `gebnutzbez`, `funktion`, `nutzart`, `bez`), with the German words it knows.

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::auth::Password;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line};
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::pages::{Page, Paging, fetch_pages};
use serde_json::{Value, json};

use crate::keyed::keyed;

/// The WFS of GeoDanmark Vektor at Datafordeler.
pub const GEODKV_WFS: &str = "https://wfs.datafordeler.dk/GEODKV/GEODKV_WFS/1.0.0/WFS";

/// Objects per request.
pub const PAGE: usize = 5000;

/// Requests per type before a fetch gives up: a guard against a service that never ends its list.
pub const MAX_PAGES: usize = 100;

/// The types that tell what the ground is, with the words of the engine for each. `Skov` is split
/// by its use in `words`.
pub const LAND_TYPES: [&str; 6] = [
    "skov",
    "kratbevoksning",
    "hede",
    "vaadomraade",
    "soe",
    "sandklit",
];

/// The request for one page of `type_name` (current objects only) inside `bbox` (in `crs`), as
/// GeoJSON in the same CRS, in a stable order, from object number `start` on. It names no key:
/// [`keyed`] adds it.
pub fn url(type_name: &str, bbox: &BoundingBox, crs: Crs, start: usize) -> String {
    let epsg = crs.epsg();
    format!(
        "{GEODKV_WFS}?service=WFS&version=2.0.0&request=GetFeature\
         &typeNames=geodkv_v001:{type_name}_current&outputFormat=application/json\
         &srsName=EPSG:{epsg}&bbox={},{},{},{},urn:ogc:def:crs:EPSG::{epsg}\
         &sortBy=id_lokalId&count={PAGE}&startIndex={start}",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// The features of one answer and how many the service says the list has (`numberMatched`). A
/// page that is no feature collection (an exception report of the service, a proxy page) is an
/// error naming it.
pub fn read_page(body: &[u8], url: &str) -> Result<Page, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut value: Value = serde_json::from_slice(body).map_err(|e| {
        let start = one_line(&String::from_utf8_lossy(&body[..body.len().min(200)]), 200);
        refused(format!("no GeoJSON in the answer ({e}): {start}"))
    })?;
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(Page::of_geojson(features, &value)),
        _ => Err(refused("the answer holds no list of features".to_string())),
    }
}

/// Every current object of `type_name` inside `bbox`, page by page, until the list has as many
/// as the service names ([`fetch_pages`]).
pub fn fetch_type(
    fetcher: &dyn Fetcher,
    type_name: &str,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    let paging = Paging {
        service: GEODKV_WFS,
        what: &format!("objects of {type_name}"),
        page_size: PAGE,
        max_pages: MAX_PAGES,
    };
    fetch_pages(&paging, |start| {
        let url = url(type_name, bbox, crs, start);
        get_with_retries(fetcher, &url, |body| read_page(body, &url))
    })
}

/// Whether a building of this status stands: one that is only planned or approved is not on the
/// ground; one that is being torn down still is.
fn stands(status: Option<&str>) -> bool {
    matches!(status, Some("Anlagt" | "Under nedlæggelse"))
}

/// The buildings of GeoDanmark as the engine reads them. One that does not stand, is hidden
/// (`synligBygning` false) or has no shape is left out. GeoDanmark tells no use of a building (that
/// is the BBR's), so each is a building of no known function.
pub fn buildings(features: &[Value], crs: Crs) -> AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            if !stands(p.get("status").and_then(Value::as_str))
                || p.get("synligBygning").and_then(Value::as_bool) == Some(false)
            {
                return None;
            }
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("geodk-bygning-{}", id(p)?);
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": geometry,
                "properties": {
                    "oid": oid,
                    "gebnutzbez": "Gebäude",
                    "funktion": "Sonstiges Gebäude",
                },
            }))
        })
        .collect();
    AlkisPart { features, crs }
}

/// The local id of an object, a string or a number.
fn id(properties: &Value) -> Option<String> {
    match properties.get("id_lokalId")? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// `nutzart` and `bez` in the words of the engine for an object of `type_name`, or `None` for
/// what tells nothing about the ground.
fn words(type_name: &str, properties: &Value) -> Option<(&'static str, Option<&'static str>)> {
    Some(match type_name {
        // A shelter belt is a row of trees, not a forest.
        "skov" => match properties.get("anvendelse").and_then(Value::as_str) {
            Some("Plantebælte") => ("Gehölz", None),
            _ => ("Wald", None),
        },
        "kratbevoksning" => ("Gehölz", None),
        "hede" => ("Heide", None),
        "vaadomraade" => ("Sumpf", None),
        "soe" => ("Stehendes Gewässer", None),
        "sandklit" => ("Unland/Vegetationslose Fläche", None),
        _ => return None,
    })
}

/// The land use of one type as the engine reads it (the service answers in the CRS of the map). An object that does not stand
/// (`status`), has ended or has no shape is left out; the `oid` names the type, so that two types
/// never give one twice.
pub fn land_use_of(type_name: &str, features: &[Value]) -> Vec<Value> {
    features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            if !stands(p.get("status").and_then(Value::as_str)) {
                return None;
            }
            let (nutzart, bez) = words(type_name, p)?;
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("geodk-{type_name}-{}", id(p)?);
            let mut properties = json!({"oid": oid, "nutzart": nutzart});
            if let Some(bez) = bez {
                properties["bez"] = json!(bez);
            }
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": geometry,
                "properties": properties,
            }))
        })
        .collect()
}

/// The cadastre of Denmark: the buildings and the land use of GeoDanmark, with every request held
/// to the hosts of the adapter's policy and carrying the key.
pub struct DkCadastre {
    pub policy: UrlPolicy,
    pub key: Option<Password>,
}

impl AlkisSource for DkCadastre {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let policed = PolicyFetcher::new(env.fetcher, &self.policy);
        let keyed = keyed(&policed, self.key.as_ref());
        let features = fetch_type(&keyed, "bygning", &area.bbox, area.crs)?;
        Ok(buildings(&features, area.crs))
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let policed = PolicyFetcher::new(env.fetcher, &self.policy);
        let keyed = keyed(&policed, self.key.as_ref());
        let mut out = Vec::new();
        for type_name in LAND_TYPES {
            let features = fetch_type(&keyed, type_name, &area.bbox, area.crs)?;
            out.extend(land_use_of(type_name, &features));
        }
        Ok(AlkisPart {
            features: out,
            crs: area.crs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;

    fn bbox() -> BoundingBox {
        BoundingBox {
            min_e: 725_000.0,
            min_n: 6_176_000.0,
            max_e: 725_200.0,
            max_n: 6_176_200.0,
        }
    }

    fn square() -> Value {
        json!({"type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 0.0]]]})
    }

    fn object(id: &str, status: &str, extra: Value) -> Value {
        let mut properties = json!({"id_lokalId": id, "status": status});
        for (k, v) in extra.as_object().unwrap() {
            properties[k] = v.clone();
        }
        json!({"type": "Feature", "geometry": square(), "properties": properties})
    }

    fn oids(features: &[Value]) -> Vec<&str> {
        features
            .iter()
            .map(|f| f["properties"]["oid"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn the_request_names_the_type_the_box_the_crs_of_the_map_a_stable_order_and_no_key() {
        let url = url("bygning", &bbox(), Crs::Utm32, 5000);
        assert_eq!(
            url,
            "https://wfs.datafordeler.dk/GEODKV/GEODKV_WFS/1.0.0/WFS?service=WFS&version=2.0.0\
             &request=GetFeature&typeNames=geodkv_v001:bygning_current\
             &outputFormat=application/json&srsName=EPSG:25832\
             &bbox=725000,6176000,725200,6176200,urn:ogc:def:crs:EPSG::25832\
             &sortBy=id_lokalId&count=5000&startIndex=5000"
        );
        assert!(!url.contains("apikey"));
    }

    #[test]
    fn a_building_that_stands_is_kept_and_one_that_is_planned_or_hidden_is_left_out() {
        let part = buildings(
            &[
                object("1", "Anlagt", json!({"synligBygning": true})),
                object("2", "Under nedlæggelse", json!({})),
                object("3", "Projekt godkendt", json!({})),
                object("4", "Anlagt", json!({"synligBygning": false})),
                object("5", "Nedlagt", json!({})),
                json!({"type": "Feature", "geometry": square(), "properties": {"id_lokalId": "6"}}),
            ],
            Crs::Utm32,
        );
        assert_eq!(oids(&part.features), ["geodk-bygning-1", "geodk-bygning-2"]);
        assert_eq!(part.crs, Crs::Utm32);
    }

    #[test]
    fn a_building_carries_the_schema_of_the_engine_and_one_without_shape_or_id_is_dropped() {
        let mut without_shape = object("2", "Anlagt", json!({}));
        without_shape["geometry"] = Value::Null;
        let mut without_id = object("3", "Anlagt", json!({}));
        without_id["properties"]["id_lokalId"] = Value::Null;
        let mut empty_id = object("4", "Anlagt", json!({}));
        empty_id["properties"]["id_lokalId"] = json!("");
        let part = buildings(
            &[
                object("1", "Anlagt", json!({})),
                without_shape,
                without_id,
                empty_id,
            ],
            Crs::Utm32,
        );
        assert_eq!(part.features.len(), 1);
        let f = &part.features[0];
        assert_eq!(f["id"], "geodk-bygning-1");
        assert_eq!(f["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(f["properties"]["funktion"], "Sonstiges Gebäude");
        assert_eq!(f["geometry"], square());
    }

    #[test]
    fn a_numeric_local_id_is_read_like_a_text_one() {
        let mut number = object("x", "Anlagt", json!({}));
        number["properties"]["id_lokalId"] = json!(1064803208);
        assert_eq!(
            oids(&buildings(&[number], Crs::Utm32).features),
            ["geodk-bygning-1064803208"]
        );
    }

    #[test]
    fn each_type_of_land_has_its_words_and_a_shelter_belt_is_no_forest() {
        let nutzart = |type_name: &str, extra: Value| {
            let part = land_use_of(type_name, &[object("1", "Anlagt", extra)]);
            part[0]["properties"]["nutzart"]
                .as_str()
                .unwrap()
                .to_string()
        };
        assert_eq!(nutzart("skov", json!({"anvendelse": "Skov"})), "Wald");
        assert_eq!(nutzart("skov", json!({"anvendelse": null})), "Wald");
        assert_eq!(nutzart("skov", json!({})), "Wald");
        assert_eq!(
            nutzart("skov", json!({"anvendelse": "Plantebælte"})),
            "Gehölz"
        );
        assert_eq!(nutzart("kratbevoksning", json!({})), "Gehölz");
        assert_eq!(nutzart("hede", json!({})), "Heide");
        assert_eq!(nutzart("vaadomraade", json!({})), "Sumpf");
        assert_eq!(nutzart("soe", json!({})), "Stehendes Gewässer");
        assert_eq!(
            nutzart("sandklit", json!({})),
            "Unland/Vegetationslose Fläche"
        );
    }

    #[test]
    fn a_type_the_map_does_not_read_gives_nothing_and_every_listed_type_gives_something() {
        let one = [object("1", "Anlagt", json!({}))];
        assert!(land_use_of("plads", &one).is_empty());
        for type_name in LAND_TYPES {
            assert_eq!(land_use_of(type_name, &one).len(), 1, "{type_name}");
        }
    }

    #[test]
    fn land_that_does_not_stand_or_has_no_shape_is_left_out_and_the_oid_names_the_type() {
        let mut without_shape = object("3", "Anlagt", json!({}));
        without_shape["geometry"] = Value::Null;
        let part = land_use_of(
            "soe",
            &[
                object("1", "Anlagt", json!({})),
                object("2", "Nedlagt", json!({})),
                without_shape,
            ],
        );
        assert_eq!(oids(&part), ["geodk-soe-1"]);
        assert_eq!(part[0]["id"], "geodk-soe-1");
        assert!(part[0]["properties"].get("bez").is_none());
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        json!({"type": "FeatureCollection", "features": features})
            .to_string()
            .into_bytes()
    }

    #[test]
    fn the_objects_are_read_page_by_page_until_a_page_is_not_full() {
        let fetcher = MapFetcher::default();
        let full: Vec<Value> = (0..PAGE)
            .map(|i| object(&i.to_string(), "Anlagt", json!({})))
            .collect();
        fetcher.insert(&url("bygning", &bbox(), Crs::Utm32, 0), collection(full));
        fetcher.insert(
            &url("bygning", &bbox(), Crs::Utm32, PAGE),
            collection(vec![object("last", "Anlagt", json!({}))]),
        );
        let all = fetch_type(&fetcher, "bygning", &bbox(), Crs::Utm32).unwrap();
        assert_eq!(all.len(), PAGE + 1);
        assert_eq!(fetcher.log.borrow().len(), 2);
    }

    #[test]
    fn a_page_one_short_of_full_ends_the_list() {
        let fetcher = MapFetcher::default();
        let almost: Vec<Value> = (0..PAGE - 1)
            .map(|i| object(&i.to_string(), "Anlagt", json!({})))
            .collect();
        fetcher.insert(&url("skov", &bbox(), Crs::Utm32, 0), collection(almost));
        let all = fetch_type(&fetcher, "skov", &bbox(), Crs::Utm32).unwrap();
        assert_eq!(all.len(), PAGE - 1);
        assert_eq!(fetcher.log.borrow().len(), 1);
    }

    #[test]
    fn a_service_that_sends_the_same_page_again_is_stopped() {
        let fetcher = MapFetcher::default();
        let full: Vec<Value> = (0..PAGE)
            .map(|i| object(&i.to_string(), "Anlagt", json!({})))
            .collect();
        fetcher.insert_prefix(GEODKV_WFS, collection(full));
        let error = fetch_type(&fetcher, "bygning", &bbox(), Crs::Utm32)
            .unwrap_err()
            .to_string();
        assert!(error.contains("same page twice"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), 2);
    }

    /// A page as GeoServer answers it, with the number of all objects in the map area.
    fn counted(features: Vec<Value>, matched: usize) -> Vec<u8> {
        json!({"type": "FeatureCollection", "features": features,
               "totalFeatures": matched, "numberMatched": matched})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn a_page_the_service_cut_short_is_followed_to_the_number_it_names() {
        // The service sends two objects where 5000 were asked for and names three.
        let fetcher = MapFetcher::default();
        let two = vec![
            object("a", "Anlagt", json!({})),
            object("b", "Anlagt", json!({})),
        ];
        fetcher.insert(&url("bygning", &bbox(), Crs::Utm32, 0), counted(two, 3));
        fetcher.insert(
            &url("bygning", &bbox(), Crs::Utm32, 2),
            counted(vec![object("c", "Anlagt", json!({}))], 3),
        );
        let all = fetch_type(&fetcher, "bygning", &bbox(), Crs::Utm32).unwrap();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn a_list_that_ends_before_the_number_the_service_names_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url("bygning", &bbox(), Crs::Utm32, 0),
            counted(vec![object("a", "Anlagt", json!({}))], 7),
        );
        fetcher.insert(
            &url("bygning", &bbox(), Crs::Utm32, 1),
            counted(Vec::new(), 7),
        );
        let error = fetch_type(&fetcher, "bygning", &bbox(), Crs::Utm32)
            .unwrap_err()
            .to_string();
        assert!(error.contains("1 of 7 objects of bygning"), "{error}");
        assert!(error.contains(GEODKV_WFS), "{error}");
    }

    #[test]
    fn an_exception_report_or_an_answer_without_features_is_an_error_that_names_it() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url("bygning", &bbox(), Crs::Utm32, 0),
            b"<ows:ExceptionReport>bad request</ows:ExceptionReport>".to_vec(),
        );
        let error = fetch_type(&fetcher, "bygning", &bbox(), Crs::Utm32)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no GeoJSON"), "{error}");
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url("bygning", &bbox(), Crs::Utm32, 0),
            br#"{"message": "nope"}"#.to_vec(),
        );
        let error = fetch_type(&fetcher, "bygning", &bbox(), Crs::Utm32)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no list of features"), "{error}");
    }
}
