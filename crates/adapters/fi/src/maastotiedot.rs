// SPDX-License-Identifier: AGPL-3.0-or-later

//! The buildings and the land use of Finland from the topographic database of the National Land
//! Survey (Maastotietokanta), asked from its OGC API Features. The service answers GeoJSON for
//! `f=json`, takes the box and answers in ETRS-TM35FIN (EPSG:3067), which is the projection of the
//! maps of Finland (UTM 35N) under another number, and it takes the key of the person like every
//! service of the survey ([`crate::keyed`]). The objects come in the schema the engine reads
//! (ALKIS "vereinfacht": `oid`, `gebnutzbez`, `funktion`, `nutzart`, `bez`), with the German words
//! it knows.
//!
//! The service lists a collection page by page. Its link to the next page repeats the address of
//! the request with the key in it, and the fetcher of the key scrubs that from every answer, so
//! the reader takes only the token of the next page from the link and builds the address itself.

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::auth::Password;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line};
use freemapper_georef::crs::BoundingBox;
use freemapper_sources::pages::follow_links;
use serde_json::{Value, json};

use crate::keyed::keyed;

/// The collections of the topographic database.
pub const COLLECTIONS: &str =
    "https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1/collections";

/// Objects per request.
pub const PAGE: usize = 1000;

/// Requests per collection before a fetch gives up: a guard against a service that never ends its
/// list.
pub const MAX_PAGES: usize = 100;

/// The collections that tell what the ground is, each with its words of the engine.
pub const LAND_COLLECTIONS: [&str; 12] = [
    "suo",
    "soistuma",
    "jarvi",
    "virtavesialue",
    "kallioalue",
    "kivikko",
    "hietikko",
    "maatalousmaa",
    "niitty",
    "hautausmaa",
    "urheilujavirkistysalue",
    "puisto",
];

/// The request for one page of `collection` inside `bbox` (the box of a map, in UTM 35N, which is
/// EPSG:3067 under another number), as GeoJSON in EPSG:3067, starting at the page that `next`
/// names (`None`: the first). It names no key: [`keyed`] adds it.
pub fn url(collection: &str, bbox: &BoundingBox, next: Option<&str>) -> String {
    let mut url = format!(
        "{COLLECTIONS}/{collection}/items?f=json&limit={PAGE}\
         &bbox={},{},{},{}\
         &bbox-crs=http://www.opengis.net/def/crs/EPSG/0/3067\
         &crs=http://www.opengis.net/def/crs/EPSG/0/3067",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    );
    if let Some(token) = next {
        url.push_str("&next=");
        url.push_str(token);
    }
    url
}

/// The token of the next page in the links of an answer, as it stands in the link (encoded).
fn next_token(links: &[Value]) -> Option<String> {
    let href = links
        .iter()
        .find(|l| l.get("rel").and_then(Value::as_str) == Some("next"))?
        .get("href")?
        .as_str()?;
    let query = href.split_once('?')?.1;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("next="))
        .filter(|token| !token.is_empty())
        .map(str::to_string)
}

/// The features of one answer and the token of the next page. A page that is no feature
/// collection (an exception report of the service, a proxy page) is an error naming it.
pub fn read_page(body: &[u8], url: &str) -> Result<(Vec<Value>, Option<String>), FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let value: Value = serde_json::from_slice(body).map_err(|e| {
        let start = one_line(&String::from_utf8_lossy(&body[..body.len().min(200)]), 200);
        refused(format!("no GeoJSON in the answer ({e}): {start}"))
    })?;
    let features = value
        .get("features")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(|| refused("the answer holds no list of features".to_string()))?;
    let next = value
        .get("links")
        .and_then(Value::as_array)
        .and_then(|links| next_token(links));
    Ok((features, next))
}

/// Every object of `collection` inside `bbox`, page by page.
pub fn fetch_collection(
    fetcher: &dyn Fetcher,
    collection: &str,
    bbox: &BoundingBox,
) -> Result<Vec<Value>, FetchError> {
    let mut out = Vec::new();
    let what = format!("objects of {collection}");
    let first = url(collection, bbox, None);
    follow_links(COLLECTIONS, &what, MAX_PAGES, first, |page| {
        let (features, token) = get_with_retries(fetcher, page, |body| read_page(body, page))?;
        let empty = features.is_empty();
        out.extend(features);
        Ok(token
            .filter(|_| !empty)
            .map(|token| url(collection, bbox, Some(&token))))
    })?;
    Ok(out)
}

/// The id of an object, a number or a string.
fn id(properties: &Value) -> Option<String> {
    match properties.get("mtk_id")? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The buildings of the database as the engine reads them. The database tells a use of a
/// building only as a code, so each is a building of no known function. One without a shape is
/// left out.
pub fn buildings(features: &[Value], crs: freemapper_georef::crs::Crs) -> AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("mtk-rakennus-{}", id(p)?);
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

/// `nutzart` and `bez` in the words of the engine for an object of `collection`, or `None` for
/// what tells nothing about the ground.
fn words(collection: &str) -> Option<(&'static str, Option<&'static str>)> {
    Some(match collection {
        "suo" | "soistuma" => ("Sumpf", None),
        "jarvi" => ("Stehendes Gewässer", None),
        "virtavesialue" => ("Fließgewässer", None),
        "kallioalue" | "kivikko" | "hietikko" => ("Unland/Vegetationslose Fläche", None),
        "maatalousmaa" => ("Landwirtschaft", None),
        "niitty" => ("Landwirtschaft", Some("Grünland")),
        "hautausmaa" => ("Friedhof", None),
        "urheilujavirkistysalue" => ("Sport-, Freizeit- und Erholungsfläche", None),
        "puisto" => ("Sport-, Freizeit- und Erholungsfläche", Some("Grünanlage")),
        _ => return None,
    })
}

/// The land use of one collection as the engine reads it. An object without a shape or an id is
/// left out; the `oid` names the collection, so that two collections never give one twice.
pub fn land_use_of(collection: &str, features: &[Value]) -> Vec<Value> {
    let Some((nutzart, bez)) = words(collection) else {
        return Vec::new();
    };
    features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("mtk-{collection}-{}", id(p)?);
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

/// The cadastre of Finland: the buildings and the land use of the topographic database, with
/// every request carrying the key. The engine puts the fetcher behind the policy of the adapter
/// before it asks (ADR 0322).
pub struct FiCadastre {
    pub key: Option<Password>,
}

impl AlkisSource for FiCadastre {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let keyed = keyed(env.fetcher, self.key.as_ref());
        let features = fetch_collection(&keyed, "rakennus", &area.bbox)?;
        Ok(buildings(&features, area.crs))
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let keyed = keyed(env.fetcher, self.key.as_ref());
        let mut out = Vec::new();
        for collection in LAND_COLLECTIONS {
            let features = fetch_collection(&keyed, collection, &area.bbox)?;
            out.extend(land_use_of(collection, &features));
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
    use freemapper_georef::crs::Crs;

    fn bbox() -> BoundingBox {
        BoundingBox {
            min_e: 385_000.0,
            min_n: 6_672_000.0,
            max_e: 385_200.0,
            max_n: 6_672_200.0,
        }
    }

    fn square() -> Value {
        json!({"type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 0.0]]]})
    }

    fn object(id: u64) -> Value {
        json!({"type": "Feature", "geometry": square(), "properties": {"mtk_id": id}})
    }

    fn oids(features: &[Value]) -> Vec<&str> {
        features
            .iter()
            .map(|f| f["properties"]["oid"].as_str().unwrap())
            .collect()
    }

    fn page(features: Vec<Value>, next: Option<&str>) -> Vec<u8> {
        let mut links = vec![json!({"rel": "self", "href": "https://x.example/items?f=json"})];
        if let Some(token) = next {
            links.push(json!({
                "rel": "next",
                "href": format!("https://x.example/items?bbox-crs=a&next={token}&api-key=<key>&f=json"),
            }));
        }
        json!({"type": "FeatureCollection", "features": features, "links": links})
            .to_string()
            .into_bytes()
    }

    #[test]
    fn the_request_names_the_collection_the_box_the_crs_and_no_key() {
        let first = url("rakennus", &bbox(), None);
        assert_eq!(
            first,
            "https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1/collections/rakennus/items\
             ?f=json&limit=1000&bbox=385000,6672000,385200,6672200\
             &bbox-crs=http://www.opengis.net/def/crs/EPSG/0/3067\
             &crs=http://www.opengis.net/def/crs/EPSG/0/3067"
        );
        assert!(!first.contains("api-key"));
        assert!(url("suo", &bbox(), Some("MDo0MDUxNw%3D%3D")).ends_with("&next=MDo0MDUxNw%3D%3D"));
    }

    #[test]
    fn the_token_of_the_next_page_is_read_from_its_link_and_nothing_else_of_it() {
        let (features, next) = read_page(&page(vec![object(1)], Some("abc%3D")), "u").unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(next.as_deref(), Some("abc%3D"));
        let (_, last) = read_page(&page(vec![object(1)], None), "u").unwrap();
        assert_eq!(last, None);
        // A link without a token, or one that is no next link, gives none.
        let body = json!({"features": [], "links": [
            {"rel": "next", "href": "https://x.example/items?next="},
            {"rel": "next", "href": "https://x.example/items"},
            {"rel": "alternate", "href": "https://x.example/items?next=zzz"},
        ]})
        .to_string();
        assert_eq!(read_page(body.as_bytes(), "u").unwrap().1, None);
    }

    #[test]
    fn a_building_carries_the_schema_of_the_engine_and_one_without_shape_or_id_is_dropped() {
        let mut without_shape = object(2);
        without_shape["geometry"] = Value::Null;
        let mut without_id = object(3);
        without_id["properties"]["mtk_id"] = Value::Null;
        let mut text_id = object(4);
        text_id["properties"]["mtk_id"] = json!("x4");
        let mut empty_id = object(5);
        empty_id["properties"]["mtk_id"] = json!("");
        let part = buildings(
            &[object(1), without_shape, without_id, text_id, empty_id],
            Crs::Utm35,
        );
        assert_eq!(oids(&part.features), ["mtk-rakennus-1", "mtk-rakennus-x4"]);
        assert_eq!(part.crs, Crs::Utm35);
        let f = &part.features[0];
        assert_eq!(f["id"], "mtk-rakennus-1");
        assert_eq!(f["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(f["properties"]["funktion"], "Sonstiges Gebäude");
        assert_eq!(f["geometry"], square());
    }

    #[test]
    fn each_collection_of_land_has_its_words() {
        let one = [object(1)];
        let word = |collection: &str| {
            let part = land_use_of(collection, &one);
            let p = &part[0]["properties"];
            (
                p["nutzart"].as_str().unwrap().to_string(),
                p.get("bez").and_then(Value::as_str).map(str::to_string),
            )
        };
        let plain = |s: &str| (s.to_string(), None);
        assert_eq!(word("suo"), plain("Sumpf"));
        assert_eq!(word("soistuma"), plain("Sumpf"));
        assert_eq!(word("jarvi"), plain("Stehendes Gewässer"));
        assert_eq!(word("virtavesialue"), plain("Fließgewässer"));
        for rock in ["kallioalue", "kivikko", "hietikko"] {
            assert_eq!(word(rock), plain("Unland/Vegetationslose Fläche"));
        }
        assert_eq!(word("maatalousmaa"), plain("Landwirtschaft"));
        assert_eq!(
            word("niitty"),
            ("Landwirtschaft".to_string(), Some("Grünland".to_string()))
        );
        assert_eq!(word("hautausmaa"), plain("Friedhof"));
        assert_eq!(
            word("urheilujavirkistysalue"),
            plain("Sport-, Freizeit- und Erholungsfläche")
        );
        assert_eq!(
            word("puisto"),
            (
                "Sport-, Freizeit- und Erholungsfläche".to_string(),
                Some("Grünanlage".to_string())
            )
        );
    }

    #[test]
    fn a_collection_the_map_does_not_read_gives_nothing_and_every_listed_one_gives_something() {
        let one = [object(1)];
        assert!(land_use_of("tieviiva", &one).is_empty());
        for collection in LAND_COLLECTIONS {
            assert_eq!(land_use_of(collection, &one).len(), 1, "{collection}");
        }
    }

    #[test]
    fn land_without_shape_or_id_is_left_out_and_the_oid_names_the_collection() {
        let mut without_shape = object(3);
        without_shape["geometry"] = Value::Null;
        let mut without_id = object(4);
        without_id["properties"] = json!({});
        let part = land_use_of("jarvi", &[object(1), without_shape, without_id]);
        assert_eq!(oids(&part), ["mtk-jarvi-1"]);
        assert_eq!(part[0]["id"], "mtk-jarvi-1");
        assert!(part[0]["properties"].get("bez").is_none());
    }

    #[test]
    fn the_objects_are_read_page_by_page_until_a_page_has_no_next_link() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url("rakennus", &bbox(), None),
            page(vec![object(1), object(2)], Some("T1")),
        );
        fetcher.insert(
            &url("rakennus", &bbox(), Some("T1")),
            page(vec![object(3)], Some("T2")),
        );
        fetcher.insert(
            &url("rakennus", &bbox(), Some("T2")),
            page(vec![object(4)], None),
        );
        let all = fetch_collection(&fetcher, "rakennus", &bbox()).unwrap();
        assert_eq!(all.len(), 4);
        assert_eq!(fetcher.log.borrow().len(), 3);
    }

    #[test]
    fn an_empty_page_ends_the_list_even_with_a_next_link() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&url("suo", &bbox(), None), page(vec![], Some("T1")));
        let all = fetch_collection(&fetcher, "suo", &bbox()).unwrap();
        assert!(all.is_empty());
        assert_eq!(fetcher.log.borrow().len(), 1);
    }

    #[test]
    fn a_service_that_lists_objects_without_end_is_stopped() {
        let fetcher = MapFetcher::default();
        let mut token = None;
        for n in 0..MAX_PAGES {
            let next = format!("T{n}");
            fetcher.insert(
                &url("rakennus", &bbox(), token.as_deref()),
                page(vec![object(1)], Some(&next)),
            );
            token = Some(next);
        }
        let error = fetch_collection(&fetcher, "rakennus", &bbox())
            .unwrap_err()
            .to_string();
        assert!(error.contains("more than"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), MAX_PAGES);
    }

    /// The token of NLS is a position, so one sent again is a list that goes in a circle.
    #[test]
    fn a_token_sent_again_is_an_error_at_once() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(COLLECTIONS, page(vec![object(1)], Some("T")));
        let error = fetch_collection(&fetcher, "rakennus", &bbox())
            .unwrap_err()
            .to_string();
        assert!(error.contains("leads back"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), 2);
    }

    #[test]
    fn an_exception_report_or_an_answer_without_features_is_an_error_that_names_it() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url("rakennus", &bbox(), None),
            b"<html>bad request</html>".to_vec(),
        );
        let error = fetch_collection(&fetcher, "rakennus", &bbox())
            .unwrap_err()
            .to_string();
        assert!(error.contains("no GeoJSON"), "{error}");
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url("rakennus", &bbox(), None),
            br#"{"message": "nope"}"#.to_vec(),
        );
        let error = fetch_collection(&fetcher, "rakennus", &bbox())
            .unwrap_err()
            .to_string();
        assert!(error.contains("no list of features"), "{error}");
    }
}
