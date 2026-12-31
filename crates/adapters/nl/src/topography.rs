// SPDX-License-Identifier: AGPL-3.0-or-later

//! The land use of the Netherlands from the BGT (CC0), the large-scale topography of PDOK. The
//! OGC API of the BGT answers in WGS 84 (or RD New), not in the CRS of the map, so the box of the
//! map goes out in degrees and the answer is projected back. The objects come in the schema the
//! engine reads (ALKIS "vereinfacht": `oid`, `nutzart`, `bez`), with the German words it knows.

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon, ProjectedPoint};
use freemapper_sources::pages::{follow_links, next_link};
use serde_json::{Value, json};

/// The OGC API of the BGT at PDOK.
pub const BGT_API: &str = "https://api.pdok.nl/lv/bgt/ogc/v1";

/// The collections that tell what the ground is: plants, bare ground and water.
pub const COLLECTIONS: [&str; 4] = [
    "begroeidterreindeel",
    "onbegroeidterreindeel",
    "wegdeel",
    "waterdeel",
];

/// Objects per request.
pub const PAGE: usize = 500;

/// Requests per collection before a fetch gives up: a guard against a service that never ends
/// its list.
pub const MAX_PAGES: usize = 200;

/// The request for the first page of `collection` inside `bbox` (in `crs`). The service takes
/// degrees, so the box is the envelope of the four corners. Only objects in force are asked for:
/// the BGT keeps every older version of an object as well, and those have an end of registration.
pub fn items_url(collection: &str, bbox: &BoundingBox, crs: Crs) -> String {
    let corners = [
        (bbox.min_e, bbox.min_n),
        (bbox.min_e, bbox.max_n),
        (bbox.max_e, bbox.min_n),
        (bbox.max_e, bbox.max_n),
    ];
    let points: Vec<LatLon> = corners
        .into_iter()
        .filter_map(|(easting, northing)| crs.inverse(ProjectedPoint { easting, northing }))
        .collect();
    let lowest = |value: fn(&LatLon) -> f64| points.iter().map(value).fold(f64::INFINITY, f64::min);
    let highest =
        |value: fn(&LatLon) -> f64| points.iter().map(value).fold(f64::NEG_INFINITY, f64::max);
    format!(
        "{BGT_API}/collections/{collection}/items?f=json&limit={PAGE}\
         &bbox={:.6},{:.6},{:.6},{:.6}&filter-lang=cql2-text&filter=eind_registratie%20IS%20NULL",
        lowest(|p| p.lon),
        lowest(|p| p.lat),
        highest(|p| p.lon),
        highest(|p| p.lat),
    )
}

/// The features of one answer and the link to the next page, if there is one. A page that is no
/// feature collection (an error of the service, a proxy page) is an error naming it.
pub fn read_page(body: &[u8], url: &str) -> Result<(Vec<Value>, Option<String>), FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let value: Value = serde_json::from_slice(body).map_err(|e| {
        let start = one_line(&String::from_utf8_lossy(&body[..body.len().min(200)]), 200);
        refused(format!("no GeoJSON in the answer ({e}): {start}"))
    })?;
    let Some(features) = value.get("features").and_then(Value::as_array) else {
        let detail = value.get("detail").and_then(Value::as_str).unwrap_or("");
        return Err(refused(format!(
            "the answer holds no list of features {detail}"
        )));
    };
    let next = next_link(&value);
    Ok((features.clone(), next))
}

/// Every object in force of `collection` inside `bbox`, page by page along the links of the
/// service.
pub fn fetch_collection(
    fetcher: &dyn Fetcher,
    collection: &str,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    let mut out = Vec::new();
    let what = format!("objects of {collection}");
    follow_links(
        BGT_API,
        &what,
        MAX_PAGES,
        items_url(collection, bbox, crs),
        |url| {
            let (features, next) = get_with_retries(fetcher, url, |body| read_page(body, url))?;
            out.extend(features);
            Ok(next)
        },
    )?;
    Ok(out)
}

/// The coordinates of a GeoJSON array, projected from degrees to `crs`: a position keeps its
/// first two numbers (a height goes), every other array is projected inside.
fn project(coordinates: &Value, crs: Crs) -> Option<Value> {
    let items = coordinates.as_array()?;
    if let [lon, lat, ..] = items.as_slice()
        && let (Some(lon), Some(lat)) = (lon.as_f64(), lat.as_f64())
    {
        let point = crs.forward(LatLon { lat, lon });
        return Some(json!([point.easting, point.northing]));
    }
    items
        .iter()
        .map(|item| project(item, crs))
        .collect::<Option<Vec<_>>>()
        .map(Value::Array)
}

/// A GeoJSON shape in degrees as the same kind of shape in `crs`; `None` for no shape.
pub fn project_geometry(geometry: &Value, crs: Crs) -> Option<Value> {
    let kind = geometry.get("type")?.as_str()?;
    let coordinates = project(geometry.get("coordinates")?, crs)?;
    Some(json!({"type": kind, "coordinates": coordinates}))
}

/// `nutzart` and `bez` in the words of the engine for an object of `collection`, or `None` for
/// what tells nothing about the ground: a transition object, a yard, a dry ditch.
fn words(collection: &str, properties: &Value) -> Option<(&'static str, Option<&'static str>)> {
    let text = |key: &str| properties.get(key).and_then(Value::as_str);
    let kind = text("fysiek_voorkomen");
    Some(match collection {
        "begroeidterreindeel" => match kind? {
            "loofbos" | "naaldbos" | "gemengd bos" => ("Wald", None),
            "heesters" | "struikrozen" | "houtwal" => ("Gehölz", None),
            "heide" => ("Heide", None),
            "moeras" | "rietland" | "kwelder" => ("Sumpf", None),
            "grasland agrarisch" | "grasland overig" => ("Landwirtschaft", Some("Grünland")),
            "bouwland" => ("Landwirtschaft", Some("Ackerland")),
            "fruitteelt" | "boomteelt" => ("Landwirtschaft", Some("Gartenland")),
            "groenvoorziening" => ("Sport-, Freizeit- und Erholungsfläche", Some("Grünanlage")),
            "duin" => ("Unland/Vegetationslose Fläche", None),
            _ => return None,
        },
        "onbegroeidterreindeel" => match kind? {
            "zand" | "onverhard" => ("Unland/Vegetationslose Fläche", None),
            "gesloten verharding" | "open verharding" => ("Platz", None),
            "half verhard" => ("Weg", None),
            _ => return None,
        },
        // A bridge (height 1) or a tunnel (-1) lies over or under another object, and steps come
        // from OSM, where they are steps.
        "wegdeel"
            if properties
                .get("relatieve_hoogteligging")
                .and_then(Value::as_i64)
                != Some(0) =>
        {
            return None;
        }
        "wegdeel" => match text("functie")? {
            f if f.starts_with("rijbaan") => ("Straßenverkehr", None),
            "woonerf" | "OV-baan" => ("Straßenverkehr", None),
            "voetpad" | "fietspad" | "ruiterpad" | "inrit" | "overweg" => ("Weg", None),
            "parkeervlak" => ("Platz", Some("Parkplatz")),
            "voetgangersgebied" => ("Platz", None),
            _ => return None,
        },
        "waterdeel" => match (text("plus_type"), text("type")?) {
            (Some("rivier"), _) => ("Fließgewässer", None),
            (Some("meer, plas, ven, vijver"), _) => ("Stehendes Gewässer", None),
            (_, "waterloop") => ("Fließgewässer", None),
            (_, "watervlakte" | "zee") => ("Stehendes Gewässer", None),
            _ => return None,
        },
        _ => return None,
    })
}

/// The land use of one collection as the engine reads it, in `crs`. An object that has ended, has
/// no shape or tells nothing about the ground (`words`) is left out; the `oid` names the
/// collection, so that two collections never give one twice.
pub fn land_use_of(collection: &str, features: &[Value], crs: Crs) -> Vec<Value> {
    features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            if !p.get("eind_registratie").is_none_or(Value::is_null) {
                return None;
            }
            let (nutzart, bez) = words(collection, p)?;
            let geometry = project_geometry(f.get("geometry")?, crs)?;
            let oid = format!("bgt-{collection}-{}", p.get("lokaal_id")?.as_str()?);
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

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
    use serde_json::{Value, json};

    /// 200 m in the west of Utrecht: 140.6 km east of the central meridian (3° E) is about
    /// 2.05° of longitude at 52° N, so 5.05° E.
    fn bbox() -> BoundingBox {
        BoundingBox {
            min_e: 640_600.0,
            min_n: 5_772_600.0,
            max_e: 640_800.0,
            max_n: 5_772_800.0,
        }
    }

    fn square() -> Value {
        json!({"type": "Polygon", "coordinates": [[[5.12, 52.09], [5.13, 52.09], [5.13, 52.10], [5.12, 52.09]]]})
    }

    fn object(id: &str, kind: &str, ended: Option<&str>) -> Value {
        json!({"type": "Feature", "geometry": square(), "properties": {
            "lokaal_id": id, "fysiek_voorkomen": kind, "type": kind, "eind_registratie": ended}})
    }

    fn page(features: Vec<Value>, next: Option<&str>) -> Vec<u8> {
        let links = next.map_or(vec![], |href| vec![json!({"rel": "next", "href": href})]);
        json!({"type": "FeatureCollection", "features": features, "links": links})
            .to_string()
            .into_bytes()
    }

    fn query_value(url: &str, key: &str) -> String {
        url.split_once('?')
            .unwrap()
            .1
            .split('&')
            .find_map(|pair| pair.strip_prefix(&format!("{key}=")))
            .unwrap_or_else(|| panic!("no {key} in {url}"))
            .to_string()
    }

    #[test]
    fn the_request_asks_current_objects_inside_the_box_in_degrees() {
        let url = items_url("waterdeel", &bbox(), Crs::Utm31);
        assert!(
            url.starts_with(
                "https://api.pdok.nl/lv/bgt/ogc/v1/collections/waterdeel/items?f=json&"
            ),
            "{url}"
        );
        assert_eq!(query_value(&url, "limit"), PAGE.to_string());
        assert_eq!(query_value(&url, "filter-lang"), "cql2-text");
        assert_eq!(query_value(&url, "filter"), "eind_registratie%20IS%20NULL");
        let bbox: Vec<f64> = query_value(&url, "bbox")
            .split(',')
            .map(|v| v.parse().unwrap())
            .collect();
        // West, south, east, north: the square lies at about 5.053° E, 52.087° N, and the box
        // is a little wider than the square.
        assert!((bbox[0] - 5.0535).abs() < 0.002, "{bbox:?}");
        assert!((bbox[1] - 52.0869).abs() < 0.002, "{bbox:?}");
        assert!(bbox[2] > bbox[0] && bbox[3] > bbox[1], "{bbox:?}");
        assert!(
            bbox[2] - bbox[0] > 0.002 && bbox[3] - bbox[1] > 0.0015,
            "{bbox:?}"
        );
    }

    #[test]
    fn a_page_gives_its_features_and_the_link_to_the_next() {
        let body = page(
            vec![object("a", "loofbos", None)],
            Some("https://api.pdok.nl/next"),
        );
        let (features, next) = read_page(&body, "u").unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(next.as_deref(), Some("https://api.pdok.nl/next"));
        let (_, none) = read_page(&page(vec![], None), "u").unwrap();
        assert_eq!(none, None);
    }

    #[test]
    fn an_answer_that_is_no_page_is_an_error_that_names_it() {
        let error = read_page(b"<html>proxy</html>", "u")
            .unwrap_err()
            .to_string();
        assert!(error.contains("no GeoJSON"), "{error}");
        let error = read_page(br#"{"detail":"bad","status":400}"#, "u")
            .unwrap_err()
            .to_string();
        assert!(error.contains("no list of features"), "{error}");
    }

    #[test]
    fn a_shape_in_degrees_lies_in_the_crs_of_the_map_afterwards() {
        let shape = project_geometry(&square(), Crs::Utm31).unwrap();
        let corner = Crs::Utm31.forward(LatLon {
            lat: 52.09,
            lon: 5.12,
        });
        let first = &shape["coordinates"][0][0];
        assert!((first[0].as_f64().unwrap() - corner.easting).abs() < 1e-6);
        assert!((first[1].as_f64().unwrap() - corner.northing).abs() < 1e-6);
        // Utrecht lies at about 640 km east and 5 772 km north of the zone.
        assert!((600_000.0..700_000.0).contains(&corner.easting));
        assert!((5_770_000.0..5_780_000.0).contains(&corner.northing));
    }

    #[test]
    fn every_kind_of_shape_is_projected_and_a_height_is_dropped() {
        let multi = json!({"type": "MultiPolygon", "coordinates": [[[[5.12, 52.09, 3.5], [5.13, 52.09, 3.5], [5.13, 52.10, 3.5], [5.12, 52.09, 3.5]]]]});
        let shape = project_geometry(&multi, Crs::Utm31).unwrap();
        assert_eq!(shape["type"], "MultiPolygon");
        assert_eq!(shape["coordinates"][0][0][0].as_array().unwrap().len(), 2);
        let line = json!({"type": "LineString", "coordinates": [[5.12, 52.09], [5.13, 52.10]]});
        assert_eq!(
            project_geometry(&line, Crs::Utm31).unwrap()["coordinates"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(project_geometry(&Value::Null, Crs::Utm31).is_none());
        assert!(project_geometry(&json!({"type": "Polygon"}), Crs::Utm31).is_none());
    }

    #[test]
    fn plants_water_and_bare_ground_get_the_words_of_the_engine() {
        let nutzart = |collection: &str, kind: &str| -> Option<(String, Option<String>)> {
            land_use_of(collection, &[object("1", kind, None)], Crs::Utm31)
                .first()
                .map(|f| {
                    (
                        f["properties"]["nutzart"].as_str().unwrap().to_string(),
                        f["properties"]["bez"].as_str().map(str::to_string),
                    )
                })
        };
        let plain = |word: &str| Some((word.to_string(), None));
        let with = |word: &str, bez: &str| Some((word.to_string(), Some(bez.to_string())));
        assert_eq!(nutzart("begroeidterreindeel", "loofbos"), plain("Wald"));
        assert_eq!(nutzart("begroeidterreindeel", "naaldbos"), plain("Wald"));
        assert_eq!(nutzart("begroeidterreindeel", "gemengd bos"), plain("Wald"));
        assert_eq!(nutzart("begroeidterreindeel", "heesters"), plain("Gehölz"));
        assert_eq!(nutzart("begroeidterreindeel", "houtwal"), plain("Gehölz"));
        assert_eq!(nutzart("begroeidterreindeel", "heide"), plain("Heide"));
        assert_eq!(nutzart("begroeidterreindeel", "moeras"), plain("Sumpf"));
        assert_eq!(nutzart("begroeidterreindeel", "rietland"), plain("Sumpf"));
        assert_eq!(
            nutzart("begroeidterreindeel", "grasland agrarisch"),
            with("Landwirtschaft", "Grünland")
        );
        assert_eq!(
            nutzart("begroeidterreindeel", "bouwland"),
            with("Landwirtschaft", "Ackerland")
        );
        assert_eq!(
            nutzart("begroeidterreindeel", "groenvoorziening"),
            with("Sport-, Freizeit- und Erholungsfläche", "Grünanlage")
        );
        assert_eq!(
            nutzart("onbegroeidterreindeel", "zand"),
            plain("Unland/Vegetationslose Fläche")
        );
        assert_eq!(nutzart("waterdeel", "waterloop"), plain("Fließgewässer"));
        assert_eq!(
            nutzart("waterdeel", "watervlakte"),
            plain("Stehendes Gewässer")
        );
        assert_eq!(nutzart("waterdeel", "zee"), plain("Stehendes Gewässer"));
        // What tells nothing about the ground stays out.
        assert_eq!(nutzart("begroeidterreindeel", "transitie"), None);
        assert_eq!(nutzart("onbegroeidterreindeel", "erf"), None);
        assert_eq!(nutzart("waterdeel", "greppel, droge sloot"), None);
    }

    /// A road surface of the BGT as the object the engine draws: carriageways are traffic area,
    /// foot and cycle paths are paths, car parks and pedestrian areas are squares.
    fn surface(collection: &str, function: Option<&str>, look: &str, height: i64) -> Value {
        let mut feature = object("1", look, None);
        feature["properties"]["functie"] = json!(function);
        feature["properties"]["relatieve_hoogteligging"] = json!(height);
        let land = land_use_of(collection, &[feature], Crs::Utm31);
        land.first()
            .map_or(Value::Null, |f| f["properties"].clone())
    }

    #[test]
    fn road_surfaces_get_the_words_of_traffic_paths_and_squares() {
        let word = |function: &str, look: &str| {
            let p = surface("wegdeel", Some(function), look, 0);
            (
                p["nutzart"].as_str().map(str::to_string),
                p["bez"].as_str().map(str::to_string),
            )
        };
        let plain = |w: &str| (Some(w.to_string()), None);
        assert_eq!(
            word("rijbaan lokale weg", "open verharding"),
            plain("Straßenverkehr")
        );
        assert_eq!(
            word("rijbaan autoweg", "gesloten verharding"),
            plain("Straßenverkehr")
        );
        assert_eq!(word("voetpad", "open verharding"), plain("Weg"));
        assert_eq!(word("fietspad", "open verharding"), plain("Weg"));
        assert_eq!(word("ruiterpad", "onverhard"), plain("Weg"));
        assert_eq!(
            word("parkeervlak", "open verharding"),
            (Some("Platz".into()), Some("Parkplatz".into()))
        );
        assert_eq!(
            word("voetgangersgebied", "gesloten verharding"),
            plain("Platz")
        );
        // Steps come from OSM and are drawn there as steps, not as a path.
        assert_eq!(word("voetpad op trap", "gesloten verharding"), (None, None));
        // A bridge or a tunnel lies over or under another object.
        assert_eq!(
            surface("wegdeel", Some("rijbaan lokale weg"), "open verharding", 1),
            Value::Null
        );
        assert_eq!(
            surface("wegdeel", Some("voetpad"), "open verharding", -1),
            Value::Null
        );
    }

    #[test]
    fn paved_ground_beside_the_roads_is_a_square_and_a_yard_is_still_left_out() {
        let kind = |look: &str| {
            surface("onbegroeidterreindeel", None, look, 0)["nutzart"]
                .as_str()
                .map(str::to_string)
        };
        assert_eq!(kind("gesloten verharding").as_deref(), Some("Platz"));
        assert_eq!(kind("open verharding").as_deref(), Some("Platz"));
        assert_eq!(kind("half verhard").as_deref(), Some("Weg"));
        assert_eq!(
            kind("onverhard").as_deref(),
            Some("Unland/Vegetationslose Fläche")
        );
        assert_eq!(kind("erf"), None);
    }

    #[test]
    fn the_road_surfaces_are_one_more_collection_to_ask() {
        assert!(COLLECTIONS.contains(&"wegdeel"));
    }

    #[test]
    fn a_lake_that_the_register_names_beats_the_type_of_the_water() {
        let mut river = object("1", "waterloop", None);
        river["properties"]["plus_type"] = json!("meer, plas, ven, vijver");
        let land = land_use_of("waterdeel", &[river], Crs::Utm31);
        assert_eq!(land[0]["properties"]["nutzart"], "Stehendes Gewässer");
    }

    #[test]
    fn an_object_that_has_ended_or_has_no_shape_is_left_out_and_the_rest_keeps_an_oid() {
        let mut shapeless = object("3", "loofbos", None);
        shapeless["geometry"] = Value::Null;
        let land = land_use_of(
            "begroeidterreindeel",
            &[
                object("G0344.a", "loofbos", None),
                object("2", "loofbos", Some("2018-03-20T11:40:41Z")),
                shapeless,
            ],
            Crs::Utm31,
        );
        assert_eq!(land.len(), 1);
        assert_eq!(
            land[0]["properties"]["oid"],
            "bgt-begroeidterreindeel-G0344.a"
        );
        assert_eq!(land[0]["id"], "bgt-begroeidterreindeel-G0344.a");
        assert_eq!(land[0]["geometry"]["type"], "Polygon");
    }

    #[test]
    fn a_collection_is_read_page_by_page_by_the_links_of_the_service() {
        let fetcher = MapFetcher::default();
        let first = items_url("waterdeel", &bbox(), Crs::Utm31);
        let second = "https://api.pdok.nl/kadaster/bgt/ogc/v1/collections/waterdeel/items?cursor=x";
        fetcher.insert(
            &first,
            page(vec![object("1", "waterloop", None)], Some(second)),
        );
        fetcher.insert(second, page(vec![object("2", "waterloop", None)], None));
        let all = fetch_collection(&fetcher, "waterdeel", &bbox(), Crs::Utm31).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(fetcher.log.borrow().len(), 2);
    }

    #[test]
    fn a_collection_that_never_ends_is_stopped() {
        let fetcher = MapFetcher::default();
        let at = |n: usize| {
            format!(
                "https://api.pdok.nl/kadaster/bgt/ogc/v1/collections/waterdeel/items?cursor={n}"
            )
        };
        let answer = |n: usize| page(vec![object("1", "waterloop", None)], Some(&at(n)));
        fetcher.insert_prefix(
            "https://api.pdok.nl/lv/bgt/ogc/v1/collections/waterdeel/items?",
            answer(1),
        );
        for n in 1..MAX_PAGES {
            fetcher.insert(&at(n), answer(n + 1));
        }
        let error = fetch_collection(&fetcher, "waterdeel", &bbox(), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("more than"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), MAX_PAGES);
    }

    /// A cursor sent again is a list that goes in a circle.
    #[test]
    fn a_next_link_that_leads_back_is_an_error_at_once() {
        let fetcher = MapFetcher::default();
        let again = "https://api.pdok.nl/kadaster/bgt/ogc/v1/collections/waterdeel/items?cursor=x";
        for prefix in ["lv", "kadaster"] {
            fetcher.insert_prefix(
                &format!("https://api.pdok.nl/{prefix}/bgt/ogc/v1/collections/waterdeel/items?"),
                page(vec![object("1", "waterloop", None)], Some(again)),
            );
        }
        let error = fetch_collection(&fetcher, "waterdeel", &bbox(), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("leads back"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), 2);
    }

    #[test]
    fn dunes_are_bare_ground_and_a_river_is_running_water_whatever_its_type() {
        let dune = json!({"fysiek_voorkomen": "duin"});
        assert_eq!(
            words("begroeidterreindeel", &dune),
            Some(("Unland/Vegetationslose Fläche", None))
        );
        let orchard = json!({"fysiek_voorkomen": "fruitteelt"});
        assert_eq!(
            words("begroeidterreindeel", &orchard),
            Some(("Landwirtschaft", Some("Gartenland")))
        );
        for function in ["woonerf", "OV-baan"] {
            let road = json!({"functie": function, "relatieve_hoogteligging": 0});
            assert_eq!(
                words("wegdeel", &road),
                Some(("Straßenverkehr", None)),
                "{function}"
            );
        }
        let river = json!({"plus_type": "rivier", "type": "watervlakte"});
        assert_eq!(words("waterdeel", &river), Some(("Fließgewässer", None)));
    }
}
