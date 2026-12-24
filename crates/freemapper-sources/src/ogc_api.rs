// SPDX-License-Identifier: AGPL-3.0-or-later

//! The reader of an "ALKIS vereinfacht" OGC API Features service: paging through a collection,
//! and parsing buildings and land use in the LGB property schema, which the WFS reader produces
//! too. Which service serves which state is decided by the caller.

use chrono::NaiveDate;
use freemapper_adapter_api::fetch::get_with_retries;
use serde_json::Value;

use crate::crs::{BoundingBox, Crs, ProjectedPoint};
use crate::fetch::{FetchError, Fetcher};

pub use freemapper_adapter_api::alkis::FetchArea;
pub use freemapper_adapter_api::error::AlkisError;

/// Features per page; a 1 km tile holds about 800 buildings.
const PAGE_LIMIT: u32 = 10_000;
/// The most pages of one collection. A service may cap its pages far below [`PAGE_LIMIT`]; with
/// 1000 features each this is still half a million, more than a map area holds.
const MAX_PAGES: usize = 500;
/// `rellage` value of building parts below ground.
const UNDERGROUND: &str = "Unter der Erdoberfläche";

pub fn invalid(message: impl Into<String>) -> AlkisError {
    AlkisError {
        message: message.into(),
    }
}

/// One `gebaeude_bauwerk` feature.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    /// ALKIS object id, e.g. `DEBBAL010007KdLbBL`.
    pub oid: String,
    /// `gebnutzbez`, e.g. `Gebäude` or `Bauteil`.
    pub kind: String,
    /// `funktion`, e.g. `Wohnhaus`.
    pub function: String,
    pub underground: bool,
    /// Date of `aktualit`.
    pub updated: Option<NaiveDate>,
    /// Footprint in EPSG:25833.
    pub footprint: geo_types::MultiPolygon<f64>,
}

/// URL of the first page of the features of a collection endpoint in `bbox` (EPSG:25833),
/// rounded outward.
pub fn collection_url(endpoint: &str, bbox: &BoundingBox) -> String {
    collection_url_in(endpoint, bbox, Crs::Utm33)
}

/// URL of the first page of a collection endpoint in `bbox`, asked and answered in `crs`.
pub fn collection_url_in(endpoint: &str, bbox: &BoundingBox, crs: Crs) -> String {
    let crs = format!("http://www.opengis.net/def/crs/EPSG/0/{}", crs.epsg());
    format!(
        "{endpoint}?f=json&bbox={},{},{},{}&bbox-crs={crs}&crs={crs}&limit={PAGE_LIMIT}",
        bbox.min_e.floor(),
        bbox.min_n.floor(),
        bbox.max_e.ceil(),
        bbox.max_n.ceil()
    )
}

/// `feature` with its geometry's coordinates moved from `from` into `to`.
pub fn reproject_feature(mut feature: Value, from: Crs, to: Crs) -> Value {
    fn walk(v: &mut Value, from: Crs, to: Crs) {
        let Some(items) = v.as_array_mut() else {
            return;
        };
        if let [Value::Number(e), Value::Number(n), ..] = items.as_slice()
            && let (Some(e), Some(n)) = (e.as_f64(), n.as_f64())
        {
            if let Some(p) = to.reproject(
                from,
                ProjectedPoint {
                    easting: e,
                    northing: n,
                },
            ) {
                items[0] = Value::from(p.easting);
                items[1] = Value::from(p.northing);
            }
            return;
        }
        for item in items {
            walk(item, from, to);
        }
    }
    if from != to {
        walk(&mut feature["geometry"]["coordinates"], from, to);
    }
    feature
}

pub fn feature_collection(features: Vec<Value>) -> String {
    serde_json::json!({ "type": "FeatureCollection", "features": features }).to_string()
}

/// Downloads all pages of a collection endpoint in `bbox` as one GeoJSON FeatureCollection.
/// Paging stops at an empty page; a feature repeated on a later page (same `oid`) is kept once.
/// Fewer features than the service names (`numberMatched`), a `next` link that leads back or no end
/// after [`MAX_PAGES`] are errors: part of an area must not pass for all of it.
pub fn fetch_collection(
    fetcher: &dyn Fetcher,
    endpoint: &str,
    bbox: &BoundingBox,
) -> Result<String, FetchError> {
    collection_features(fetcher, endpoint, bbox).map(feature_collection)
}

/// The features of all pages of a collection endpoint in `bbox`.
pub fn collection_features(
    fetcher: &dyn Fetcher,
    endpoint: &str,
    bbox: &BoundingBox,
) -> Result<Vec<Value>, FetchError> {
    collection_features_in(fetcher, endpoint, bbox, Crs::Utm33)
}

/// The features of all pages of a collection endpoint in `bbox`, in `crs`.
pub fn collection_features_in(
    fetcher: &dyn Fetcher,
    endpoint: &str,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    let mut features: Vec<Value> = Vec::new();
    let mut seen_oids = std::collections::HashSet::new();
    let mut visited = Vec::new();
    // Counts every feature sent, also one sent twice: so does `numberMatched`.
    let mut sent = 0;
    let mut matched = None;
    let mut next = Some(collection_url_in(endpoint, bbox, crs));
    while let Some(url) = next.take() {
        let all_there = matched.is_some_and(|matched| sent >= matched);
        if visited.contains(&url) {
            if all_there {
                break;
            }
            return Err(
                invalid(format!("{url}: the link to the next page leads back to it")).into(),
            );
        }
        if visited.len() == MAX_PAGES {
            return Err(invalid(format!("{endpoint}: more than {MAX_PAGES} pages")).into());
        }
        let bytes = get_with_retries(fetcher, &url, |bytes| Ok(bytes.to_vec()))?;
        let page: Value =
            serde_json::from_slice(&bytes).map_err(|e| invalid(format!("{url}: {e}")))?;
        let page_features = page["features"]
            .as_array()
            .ok_or_else(|| invalid(format!("{url}: no features")))?;
        sent += page_features.len() as u64;
        matched = page["numberMatched"].as_u64().or(matched);
        for feature in page_features {
            let new = match feature["properties"]["oid"].as_str() {
                Some(oid) => seen_oids.insert(oid.to_string()),
                None => true,
            };
            if new {
                features.push(feature.clone());
            }
        }
        visited.push(url);
        if page_features.is_empty() {
            break;
        }
        next = page["links"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|link| link["rel"] == "next")
            .and_then(|link| link["href"].as_str())
            .map(str::to_string);
    }
    if let Some(matched) = matched.filter(|matched| sent < *matched) {
        return Err(invalid(format!(
            "{endpoint}: the service sent {sent} of {matched} features"
        ))
        .into());
    }
    Ok(features)
}

/// Buildings read from a FeatureCollection, and the features that could not be read.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedBuildings {
    pub buildings: Vec<Building>,
    /// One line per skipped feature: its oid (if any) and why.
    pub skipped: Vec<String>,
}

/// Reads the buildings of a GeoJSON FeatureCollection as returned by `fetch_buildings`.
/// A feature without oid or with an unusable geometry is skipped and listed; a document that is
/// not a FeatureCollection is an error.
pub fn parse_buildings(geojson: &str) -> Result<ParsedBuildings, AlkisError> {
    let collection: Value = serde_json::from_str(geojson).map_err(|e| invalid(e.to_string()))?;
    let features = collection["features"]
        .as_array()
        .ok_or_else(|| invalid("no features"))?;
    Ok(parse_building_features(features))
}

/// Like [`parse_buildings`] for the features of an already parsed collection.
pub fn parse_building_features(features: &[Value]) -> ParsedBuildings {
    let mut parsed = ParsedBuildings {
        buildings: Vec::new(),
        skipped: Vec::new(),
    };
    for feature in features {
        match parse_feature(feature) {
            Ok(building) => parsed.buildings.push(building),
            Err(e) => parsed.skipped.push(e.message),
        }
    }
    parsed
}

/// The oid, polygon footprint and `aktualit` date every ALKIS feature has.
fn feature_basics(
    feature: &Value,
) -> Result<(String, geo_types::MultiPolygon<f64>, Option<NaiveDate>), AlkisError> {
    let properties = &feature["properties"];
    let oid = properties["oid"].as_str().unwrap_or_default().to_string();
    if oid.is_empty() {
        return Err(invalid("feature without oid"));
    }
    let geometry = serde_json::from_value::<geojson::Geometry>(feature["geometry"].clone())
        .map_err(|e| invalid(format!("{oid}: {e}")))?;
    let footprint = match geo_types::Geometry::<f64>::try_from(geometry)
        .map_err(|e| invalid(format!("{oid}: {e}")))?
    {
        geo_types::Geometry::Polygon(p) => geo_types::MultiPolygon(vec![p]),
        geo_types::Geometry::MultiPolygon(mp) => mp,
        other => return Err(invalid(format!("{oid}: unexpected geometry {other:?}"))),
    };
    let updated = properties["aktualit"]
        .as_str()
        .and_then(|t| t.get(..10))
        .and_then(|d| d.parse().ok());
    Ok((oid, footprint, updated))
}

fn parse_feature(feature: &Value) -> Result<Building, AlkisError> {
    let properties = &feature["properties"];
    let text = |key: &str| properties[key].as_str().unwrap_or_default().to_string();
    let (oid, footprint, updated) = feature_basics(feature)?;
    Ok(Building {
        kind: text("gebnutzbez"),
        function: text("funktion"),
        underground: properties["rellage"] == UNDERGROUND,
        updated,
        footprint,
        oid,
    })
}

/// One part of a parcel with its actual land use (`nutzung_flurstueck`).
#[derive(Debug, Clone, PartialEq)]
pub struct LandUse {
    pub oid: String,
    /// `nutzart`, e.g. `Wohnbaufläche`.
    pub nutzart: String,
    /// `bez`, a refinement such as `Bildung und Wissenschaft`.
    pub bez: Option<String>,
    pub updated: Option<NaiveDate>,
    /// Footprint in EPSG:25833.
    pub footprint: geo_types::MultiPolygon<f64>,
}

/// Reads the land use features of a FeatureCollection as returned by [`fetch_collection`];
/// features without oid or with an unusable geometry are skipped.
pub fn parse_land_use(geojson: &str) -> Result<Vec<LandUse>, AlkisError> {
    let collection: Value = serde_json::from_str(geojson).map_err(|e| invalid(e.to_string()))?;
    let features = collection["features"]
        .as_array()
        .ok_or_else(|| invalid("no features"))?;
    Ok(features
        .iter()
        .filter_map(|feature| {
            let (oid, footprint, updated) = feature_basics(feature).ok()?;
            let properties = &feature["properties"];
            Some(LandUse {
                oid,
                // Also a file stored before the classes were normalised.
                nutzart: crate::alkis_source::land_use_class(
                    properties["nutzart"].as_str().unwrap_or_default(),
                ),
                bez: properties["bez"].as_str().map(str::to_string),
                updated,
                footprint,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::fetch::test_support::MapFetcher;

    fn bbox() -> BoundingBox {
        BoundingBox {
            min_e: 1.0,
            min_n: 2.0,
            max_e: 3.0,
            max_n: 4.0,
        }
    }

    fn feature(oid: &str) -> Value {
        json!({ "type": "Feature", "properties": { "oid": oid }, "geometry": null })
    }

    fn page(oids: &[&str], next: Option<&str>) -> Vec<u8> {
        let links: Vec<Value> = next
            .map(|href| json!({ "rel": "next", "href": href }))
            .into_iter()
            .collect();
        json!({ "features": oids.iter().map(|o| feature(o)).collect::<Vec<_>>(), "links": links })
            .to_string()
            .into_bytes()
    }

    #[test]
    fn the_pages_are_followed_and_a_repeated_oid_is_kept_once() {
        let fetcher = MapFetcher::default();
        let first = collection_url_in("https://example.invalid/items", &bbox(), Crs::Utm32);
        fetcher.insert(
            &first,
            page(&["a", "b"], Some("https://example.invalid/p2")),
        );
        fetcher.insert(
            "https://example.invalid/p2",
            page(&["b", "c"], Some("https://example.invalid/p3")),
        );
        // An empty page ends the paging, whatever link it carries.
        fetcher.insert(
            "https://example.invalid/p3",
            page(&[], Some("https://example.invalid/p4")),
        );
        let features = collection_features_in(
            &fetcher,
            "https://example.invalid/items",
            &bbox(),
            Crs::Utm32,
        )
        .unwrap();
        let oids: Vec<&str> = features
            .iter()
            .map(|f| f["properties"]["oid"].as_str().unwrap())
            .collect();
        assert_eq!(oids, ["a", "b", "c"]);
    }

    const ITEMS: &str = "https://example.invalid/items";

    /// [`page`] of a service that says it has `matched` features.
    fn numbered(oids: &[&str], next: Option<&str>, matched: u64) -> Vec<u8> {
        let mut page: Value = serde_json::from_slice(&page(oids, next)).unwrap();
        page["numberMatched"] = matched.into();
        page.to_string().into_bytes()
    }

    #[test]
    fn a_next_link_seen_before_is_an_error_unless_all_features_are_there() {
        let fetcher = MapFetcher::default();
        let first = collection_url(ITEMS, &bbox());
        fetcher.insert(&first, page(&["a"], Some(&first)));
        let err = collection_features(&fetcher, ITEMS, &bbox()).unwrap_err();
        assert!(err.to_string().contains("leads back"), "{err}");
        fetcher.insert(&first, numbered(&["a"], Some(&first), 1));
        let features = collection_features(&fetcher, ITEMS, &bbox()).unwrap();
        assert_eq!(features.len(), 1);
    }

    #[test]
    fn fewer_features_than_the_service_has_are_an_error() {
        let fetcher = MapFetcher::default();
        let first = collection_url(ITEMS, &bbox());
        // A feature the service lists twice counts twice in its number.
        fetcher.insert(&first, numbered(&["a", "a"], None, 2));
        assert_eq!(
            collection_features(&fetcher, ITEMS, &bbox()).unwrap().len(),
            1
        );
        fetcher.insert(&first, numbered(&["a", "a"], None, 3));
        let err = collection_features(&fetcher, ITEMS, &bbox()).unwrap_err();
        assert!(err.to_string().contains("2 of 3 features"), "{err}");
    }

    #[test]
    fn links_without_an_end_stop_at_the_cap() {
        /// Each page links to one that was not there before.
        struct Endless(std::cell::Cell<usize>);
        impl Fetcher for Endless {
            fn get(&self, _: &str) -> Result<Vec<u8>, FetchError> {
                let n = self.0.get() + 1;
                self.0.set(n);
                assert!(n <= MAX_PAGES, "no end");
                let next = format!("https://example.invalid/p{n}");
                Ok(page(&[&n.to_string()], Some(&next)))
            }
        }
        let endless = Endless(std::cell::Cell::new(0));
        let err = collection_features(&endless, ITEMS, &bbox()).unwrap_err();
        assert!(err.to_string().contains("pages"), "{err}");
        assert_eq!(endless.0.get(), MAX_PAGES);
    }

    #[test]
    fn a_page_without_features_is_invalid() {
        let fetcher = MapFetcher::default();
        let first = collection_url("https://example.invalid/items", &bbox());
        fetcher.insert(&first, br#"{"links": []}"#.to_vec());
        let result = collection_features(&fetcher, "https://example.invalid/items", &bbox());
        assert!(result.is_err());
    }
}
