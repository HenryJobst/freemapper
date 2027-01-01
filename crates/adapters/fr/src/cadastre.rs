// SPDX-License-Identifier: AGPL-3.0-or-later

//! The buildings and land use of France from the WFS of the Geoplateforme (Licence Ouverte 2.0):
//! the buildings, vegetation, water, sports grounds and cemeteries of BD TOPO, and farmland and
//! meadows from the register of farm parcels (RPG). The objects come in the schema the engine
//! reads (ALKIS "vereinfacht": `oid`, `gebnutzbez`, `funktion`; `nutzart`, `bez`), with the German
//! words the engine knows. The values are listed in `docs/regions/france-reference.md`.

use std::collections::HashSet;

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::geojson_page::read_document;
use freemapper_sources::pages::{Page, Paging, fetch_pages};
use serde_json::{Value, json};

use crate::rasters::wms_epsg;

/// The WFS of the Geoplateforme.
pub const WFS_URL: &str = "https://data.geopf.fr/wfs/ows";

/// Objects per request; the service answers 5000 at most.
pub const PAGE: usize = 5000;

/// Requests per layer before a fetch gives up: a guard against a service that never ends.
const MAX_PAGES: usize = 100;

const BUILDINGS: &str = "BDTOPO_V3:batiment";

/// A layer the land use comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Vegetation,
    Water,
    Sport,
    Cemetery,
    /// The register of farm parcels.
    Farm,
}

const LAND_USE: [(Source, &str); 5] = [
    (Source::Vegetation, "BDTOPO_V3:zone_de_vegetation"),
    (Source::Water, "BDTOPO_V3:surface_hydrographique"),
    (Source::Sport, "BDTOPO_V3:terrain_de_sport"),
    (Source::Cemetery, "BDTOPO_V3:cimetiere"),
    (Source::Farm, "RPG.LATEST:parcelles_graphiques"),
];

/// The box around `area` in degrees: west, south, east, north. `None`: a corner is outside what
/// the zone can hold.
pub fn wgs84_box(area: &FetchArea) -> Option<[f64; 4]> {
    let BoundingBox {
        min_e,
        min_n,
        max_e,
        max_n,
    } = area.bbox;
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (easting, northing) in [
        (min_e, min_n),
        (min_e, max_n),
        (max_e, min_n),
        (max_e, max_n),
    ] {
        let at = area.crs.inverse(ProjectedPoint { easting, northing })?;
        out = [
            out[0].min(at.lon),
            out[1].min(at.lat),
            out[2].max(at.lon),
            out[3].max(at.lat),
        ];
    }
    Some(out)
}

/// What the pages of `type_name` are sorted by: WFS gives no order of its own, and without one a
/// second page may repeat objects of the first.
fn sort_key(type_name: &str) -> &'static str {
    if type_name.starts_with("RPG") {
        "num_ilot,num_parcel"
    } else {
        "cleabs"
    }
}

/// The request for the page of `type_name` that begins at `start`: the objects in `degrees`, with
/// coordinates in the zone of `crs`.
pub fn query_url(type_name: &str, degrees: [f64; 4], crs: Crs, start: usize) -> String {
    let [west, south, east, north] = degrees;
    format!(
        "{WFS_URL}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}\
         &OUTPUTFORMAT=application/json&SRSNAME=EPSG:{}&BBOX={west},{south},{east},{north},CRS:84\
         &SORTBY={}&COUNT={PAGE}&STARTINDEX={start}",
        wms_epsg(crs),
        sort_key(type_name)
    )
}

/// The features of one answer and how many the service matched.
fn read_page(body: &[u8], url: &str) -> Result<(Vec<Value>, Option<u64>), FetchError> {
    let (features, answer) = read_document(url, body)?;
    Ok((features, answer["numberMatched"].as_u64()))
}

/// Every object of `type_name` in the box of `area`, page by page.
pub fn fetch_layer(
    fetcher: &dyn Fetcher,
    type_name: &str,
    area: &FetchArea,
) -> Result<Vec<Value>, FetchError> {
    let degrees = wgs84_box(area).ok_or_else(|| FetchError::Http {
        url: WFS_URL.to_string(),
        message: "the map area lies outside its UTM zone".to_string(),
    })?;
    let what = format!("objects of {type_name}");
    let paging = Paging {
        service: WFS_URL,
        what: &what,
        page_size: PAGE,
        max_pages: MAX_PAGES,
    };
    let mut all = None;
    let mut out = fetch_pages(&paging, |start| {
        let url = query_url(type_name, degrees, area.crs, start);
        let (features, matched) = get_with_retries(fetcher, &url, |body| read_page(body, &url))?;
        all = matched.map(|n| n as usize);
        Ok(Page {
            features,
            matched: all,
            more: false,
        })
    })?;
    // An object sent on two pages is one object.
    let mut seen = HashSet::new();
    out.retain(|f| text(f, "id").is_none_or(|id| seen.insert(id.to_string())));
    // Objects that come twice stand for others that never came.
    if let Some(all) = all.filter(|all| out.len() < *all) {
        return Err(FetchError::Http {
            url: WFS_URL.to_string(),
            message: format!(
                "the service gave {} of {all} objects of {type_name}",
                out.len()
            ),
        });
    }
    Ok(out)
}

fn text<'a>(properties: &'a Value, key: &str) -> Option<&'a str> {
    properties.get(key).and_then(Value::as_str)
}

/// `geometry` with every position cut to easting and northing.
fn flat(geometry: &Value) -> Value {
    match geometry {
        Value::Array(items) if items.first().is_some_and(Value::is_number) => {
            Value::Array(items.iter().take(2).cloned().collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(flat).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        if k == "coordinates" {
                            flat(v)
                        } else {
                            v.clone()
                        },
                    )
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The object `f` with the id `{prefix}-{cleabs or feature id}` and the properties of the engine.
fn object(f: &Value, prefix: &str, mut properties: Value) -> Option<Value> {
    let geometry = f.get("geometry").filter(|g| !g.is_null())?;
    let id = text(f.get("properties")?, "cleabs").or_else(|| text(f, "id"))?;
    let oid = format!("{prefix}-{id}");
    properties["oid"] = json!(oid);
    Some(json!({
        "type": "Feature",
        "id": oid,
        "geometry": flat(geometry),
        "properties": properties,
    }))
}

/// The function of a building as ALKIS words it, from its use and nature in BD TOPO.
fn building_function(usage: Option<&str>, nature: Option<&str>) -> &'static str {
    if nature == Some("Serre") {
        return "Treibhaus, Gewächshaus";
    }
    match usage {
        Some("Résidentiel") => "Wohngebäude",
        Some("Agricole" | "Commercial et services") => "Gebäude für Wirtschaft und Gewerbe",
        Some("Industriel") => "Industriegebäude",
        _ => "Sonstiges Gebäude",
    }
}

/// The buildings in use, as the engine reads them. Light constructions are drawn like any other:
/// the flag does not tell an open roof from a closed shed.
pub fn buildings(features: &[Value], crs: Crs) -> AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            if text(p, "etat_de_l_objet") != Some("En service") {
                return None;
            }
            let function = building_function(text(p, "usage_1"), text(p, "nature"));
            object(
                f,
                "bdtopo",
                json!({"gebnutzbez": "Gebäude", "funktion": function}),
            )
        })
        .collect();
    AlkisPart { features, crs }
}

/// `nutzart` and `bez` of an object of `source`; `None` for what the map does not take.
fn land_class(source: Source, p: &Value) -> Option<(&'static str, Option<&'static str>)> {
    let nature = text(p, "nature");
    Some(match source {
        Source::Vegetation => match nature? {
            "Bois" | "Forêt ouverte" | "Peupleraie" => ("Wald", None),
            n if n.starts_with("Forêt fermée") => ("Wald", None),
            "Haie" | "Lande ligneuse" => ("Gehölz", None),
            "Lande herbacée" => ("Heide", None),
            "Verger" => ("Landwirtschaft", Some("Gartenland")),
            "Vigne" => ("Landwirtschaft", Some("Weingarten")),
            _ => return None,
        },
        Source::Water => {
            if text(p, "persistance") == Some("Intermittent") {
                return None;
            }
            match nature? {
                "Ecoulement naturel" | "Canal" => ("Fließgewässer", None),
                "Lac"
                | "Mare"
                | "Retenue"
                | "Retenue-bassin portuaire"
                | "Réservoir-bassin"
                | "Réservoir-bassin d'orage" => ("Stehendes Gewässer", None),
                _ => return None,
            }
        }
        // A pool is no ground to run on.
        Source::Sport if nature == Some("Bassin de natation") => return None,
        Source::Sport => ("Sport-, Freizeit- und Erholungsfläche", Some("Sportplatz")),
        Source::Cemetery => ("Friedhof", None),
        Source::Farm => match text(p, "cat_cult_p")? {
            "TA" => ("Landwirtschaft", Some("Ackerland")),
            "PP" => ("Landwirtschaft", Some("Grünland")),
            // Group 21 of the register is vines.
            "CP" if text(p, "code_group") == Some("21") => ("Landwirtschaft", Some("Weingarten")),
            "CP" => ("Landwirtschaft", Some("Gartenland")),
            _ => return None,
        },
    })
}

/// The land use of the layers, as the engine reads it.
pub fn land_use(layers: &[(Source, Vec<Value>)], crs: Crs) -> AlkisPart {
    let features = layers
        .iter()
        .flat_map(|(source, features)| {
            features.iter().filter_map(|f| {
                let (nutzart, bez) = land_class(*source, f.get("properties")?)?;
                let mut properties = json!({"nutzart": nutzart});
                if let Some(bez) = bez {
                    properties["bez"] = json!(bez);
                }
                let prefix = if *source == Source::Farm {
                    "rpg"
                } else {
                    "bdtopo"
                };
                object(f, prefix, properties)
            })
        })
        .collect();
    AlkisPart { features, crs }
}

/// The vector data of IGN. The engine puts the fetcher behind the policy of the adapter before
/// it asks (ADR 0322).
pub struct FrCadastre;

impl AlkisSource for FrCadastre {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let features = fetch_layer(env.fetcher, BUILDINGS, area)?;
        Ok(buildings(&features, area.crs))
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let mut layers = Vec::new();
        for (source, type_name) in LAND_USE {
            layers.push((source, fetch_layer(env.fetcher, type_name, area)?));
        }
        Ok(land_use(&layers, area.crs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::testing::MapFetcher;

    fn area() -> FetchArea {
        let bbox = BoundingBox {
            min_e: 472_000.0,
            min_n: 5_362_000.0,
            max_e: 472_500.0,
            max_n: 5_362_500.0,
        };
        FetchArea {
            region_bbox: RegionBox::in_region_crs(bbox),
            crs: Crs::Utm31,
            bbox,
        }
    }

    fn square() -> Value {
        json!({"type": "Polygon", "coordinates": [[[0.0, 0.0, 9.0], [10.0, 0.0, 9.0], [10.0, 10.0, 9.0], [0.0, 0.0, 9.0]]]})
    }

    fn feature(id: &str, properties: Value) -> Value {
        json!({"type": "Feature", "id": id, "geometry": square(), "properties": properties})
    }

    fn collection(features: &[Value], matched: usize) -> Vec<u8> {
        json!({"type": "FeatureCollection", "features": features, "numberMatched": matched})
            .to_string()
            .into_bytes()
    }

    #[test]
    fn the_request_names_the_layer_the_page_the_box_and_the_wgs84_zone() {
        let url = query_url(
            "BDTOPO_V3:batiment",
            [2.5, 48.4, 2.51, 48.41],
            Crs::Utm31,
            5000,
        );
        assert_eq!(
            url,
            "https://data.geopf.fr/wfs/ows?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature\
             &TYPENAMES=BDTOPO_V3:batiment&OUTPUTFORMAT=application/json&SRSNAME=EPSG:32631\
             &BBOX=2.5,48.4,2.51,48.41,CRS:84&SORTBY=cleabs&COUNT=5000&STARTINDEX=5000"
        );
    }

    #[test]
    fn the_box_of_an_area_is_given_in_degrees_around_all_its_corners() {
        let [west, south, east, north] = wgs84_box(&area()).unwrap();
        assert!((2.5..2.7).contains(&west) && west < east, "{west} {east}");
        assert!(
            (48.3..48.5).contains(&south) && south < north,
            "{south} {north}"
        );
    }

    #[test]
    fn every_page_is_fetched_until_the_number_matched() {
        let fetcher = MapFetcher::default();
        let degrees = wgs84_box(&area()).unwrap();
        let page = |from: usize, count: usize| {
            let features: Vec<Value> = (from..from + count)
                .map(|i| feature(&format!("batiment.{i}"), json!({})))
                .collect();
            collection(&features, 5002)
        };
        let url = |start| query_url("BDTOPO_V3:batiment", degrees, Crs::Utm31, start);
        fetcher.insert(&url(0), page(0, PAGE));
        fetcher.insert(&url(PAGE), page(PAGE, 2));
        let all = fetch_layer(&fetcher, "BDTOPO_V3:batiment", &area()).unwrap();
        assert_eq!(all.len(), 5002);
    }

    #[test]
    fn the_parcels_are_sorted_by_their_block_and_number() {
        let url = query_url(
            "RPG.LATEST:parcelles_graphiques",
            [2.5, 48.4, 2.51, 48.41],
            Crs::Utm31,
            0,
        );
        assert!(url.contains("&SORTBY=num_ilot,num_parcel&"), "{url}");
    }

    /// A server that answers fewer objects a page than asked is paged from where it stopped.
    #[test]
    fn a_short_page_before_the_number_matched_is_followed_by_the_rest() {
        let fetcher = MapFetcher::default();
        let degrees = wgs84_box(&area()).unwrap();
        let one = |i: usize| feature(&format!("batiment.{i}"), json!({}));
        let url = |start| query_url(BUILDINGS, degrees, Crs::Utm31, start);
        fetcher.insert(&url(0), collection(&[one(0), one(1)], 3));
        fetcher.insert(&url(2), collection(&[one(2)], 3));
        assert_eq!(fetch_layer(&fetcher, BUILDINGS, &area()).unwrap().len(), 3);
    }

    /// Without `numberMatched` only a page shorter than asked ends the list.
    #[test]
    fn a_full_page_without_a_number_matched_is_followed_by_the_next() {
        let fetcher = MapFetcher::default();
        let degrees = wgs84_box(&area()).unwrap();
        let page = |from: usize, count: usize| {
            let features: Vec<Value> = (from..from + count)
                .map(|i| feature(&format!("batiment.{i}"), json!({})))
                .collect();
            json!({"type": "FeatureCollection", "features": features})
                .to_string()
                .into_bytes()
        };
        let url = |start| query_url(BUILDINGS, degrees, Crs::Utm31, start);
        fetcher.insert(&url(0), page(0, PAGE));
        fetcher.insert(&url(PAGE), page(PAGE, 1));
        let all = fetch_layer(&fetcher, BUILDINGS, &area()).unwrap();
        assert_eq!(all.len(), PAGE + 1);
    }

    /// Objects that come twice stand for others that never came.
    #[test]
    fn a_list_that_repeats_objects_instead_of_giving_all_is_an_error() {
        let fetcher = MapFetcher::default();
        let degrees = wgs84_box(&area()).unwrap();
        let one = |i: usize| feature(&format!("batiment.{i}"), json!({}));
        let url = |start| query_url(BUILDINGS, degrees, Crs::Utm31, start);
        fetcher.insert(&url(0), collection(&[one(0), one(1)], 3));
        fetcher.insert(&url(2), collection(&[one(1)], 3));
        fetcher.insert(&url(3), collection(&[], 3));
        let error = fetch_layer(&fetcher, BUILDINGS, &area())
            .unwrap_err()
            .to_string();
        assert!(error.contains("same page twice"), "{error}");
    }

    /// The double need not stand at the end of the page before for the list to fall short.
    #[test]
    fn a_double_from_further_up_does_not_stand_for_a_missing_object() {
        let fetcher = MapFetcher::default();
        let degrees = wgs84_box(&area()).unwrap();
        let one = |i: usize| feature(&format!("batiment.{i}"), json!({}));
        let url = |start| query_url(BUILDINGS, degrees, Crs::Utm31, start);
        fetcher.insert(&url(0), collection(&[one(0), one(1)], 3));
        fetcher.insert(&url(2), collection(&[one(0)], 3));
        let error = fetch_layer(&fetcher, BUILDINGS, &area())
            .unwrap_err()
            .to_string();
        assert!(error.contains("2 of 3"), "{error}");
    }

    #[test]
    fn an_exception_report_is_an_error_that_shows_its_text() {
        let fetcher = MapFetcher::default();
        let url = query_url("a:b", wgs84_box(&area()).unwrap(), Crs::Utm31, 0);
        fetcher.insert(
            &url,
            b"<ows:ExceptionReport><ows:ExceptionText>Unknown typename</ows:ExceptionText></ows:ExceptionReport>".to_vec(),
        );
        let error = fetch_layer(&fetcher, "a:b", &area())
            .unwrap_err()
            .to_string();
        assert!(error.contains("Unknown typename"), "{error}");
    }

    fn building(state: &str, usage: &str, nature: &str) -> Value {
        feature(
            "batiment.1",
            json!({"cleabs": "BATIMENT1", "etat_de_l_objet": state, "usage_1": usage,
                   "nature": nature, "construction_legere": true}),
        )
    }

    #[test]
    fn a_building_in_use_is_read_with_its_function_and_without_heights() {
        let part = buildings(
            &[building("En service", "Résidentiel", "Indifférenciée")],
            Crs::Utm31,
        );
        assert_eq!(part.features.len(), 1);
        let f = &part.features[0];
        assert_eq!(f["properties"]["oid"], "bdtopo-BATIMENT1");
        assert_eq!(f["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(f["properties"]["funktion"], "Wohngebäude");
        assert_eq!(f["geometry"]["coordinates"][0][1], json!([10.0, 0.0]));
    }

    #[test]
    fn the_function_follows_the_use_and_a_greenhouse_its_nature() {
        for (usage, nature, function) in [
            (
                "Agricole",
                "Indifférenciée",
                "Gebäude für Wirtschaft und Gewerbe",
            ),
            (
                "Commercial et services",
                "Indifférenciée",
                "Gebäude für Wirtschaft und Gewerbe",
            ),
            ("Industriel", "Indifférenciée", "Industriegebäude"),
            ("Annexe", "Indifférenciée", "Sonstiges Gebäude"),
            ("Indifférencié", "Indifférenciée", "Sonstiges Gebäude"),
            ("Agricole", "Serre", "Treibhaus, Gewächshaus"),
        ] {
            let part = buildings(&[building("En service", usage, nature)], Crs::Utm31);
            assert_eq!(
                part.features[0]["properties"]["funktion"], function,
                "{usage} {nature}"
            );
        }
    }

    #[test]
    fn a_building_not_in_use_is_left_out() {
        for state in ["En construction", "En projet", "En ruine"] {
            let part = buildings(
                &[building(state, "Résidentiel", "Indifférenciée")],
                Crs::Utm31,
            );
            assert!(part.features.is_empty(), "{state}");
        }
    }

    fn class(source: Source, properties: Value) -> Option<(String, Option<String>)> {
        let part = land_use(&[(source, vec![feature("x.1", properties)])], Crs::Utm31);
        part.features.first().map(|f| {
            let p = &f["properties"];
            (
                p["nutzart"].as_str().unwrap().to_string(),
                p.get("bez").and_then(Value::as_str).map(str::to_string),
            )
        })
    }

    #[test]
    fn each_value_of_a_layer_has_its_land_use() {
        use Source::{Cemetery, Farm, Sport, Vegetation, Water};
        let nature = |source, value: &str| {
            class(source, json!({"nature": value, "persistance": "Permanent"}))
        };
        let farm =
            |cat: &str, group: &str| class(Farm, json!({"cat_cult_p": cat, "code_group": group}));
        let is =
            |nutzart: &str, bez: Option<&str>| Some((nutzart.to_string(), bez.map(str::to_string)));
        for value in [
            "Bois",
            "Forêt fermée de feuillus",
            "Forêt fermée de conifères",
            "Forêt fermée mixte",
            "Forêt ouverte",
            "Peupleraie",
        ] {
            assert_eq!(nature(Vegetation, value), is("Wald", None), "{value}");
        }
        assert_eq!(nature(Vegetation, "Haie"), is("Gehölz", None));
        assert_eq!(nature(Vegetation, "Lande ligneuse"), is("Gehölz", None));
        assert_eq!(nature(Vegetation, "Lande herbacée"), is("Heide", None));
        assert_eq!(
            nature(Vegetation, "Verger"),
            is("Landwirtschaft", Some("Gartenland"))
        );
        assert_eq!(
            nature(Vegetation, "Vigne"),
            is("Landwirtschaft", Some("Weingarten"))
        );
        assert_eq!(nature(Vegetation, "Something new"), None);
        assert_eq!(nature(Water, "Lac"), is("Stehendes Gewässer", None));
        assert_eq!(
            nature(Water, "Ecoulement naturel"),
            is("Fließgewässer", None)
        );
        assert_eq!(nature(Water, "Canal"), is("Fließgewässer", None));
        assert_eq!(nature(Water, "Glacier, névé"), None);
        assert_eq!(nature(Water, "Marais"), None);
        for value in [
            "Retenue",
            "Réservoir-bassin",
            "Réservoir-bassin d'orage",
            "Retenue-bassin portuaire",
            "Mare",
        ] {
            assert_eq!(
                nature(Water, value),
                is("Stehendes Gewässer", None),
                "{value}"
            );
        }
        assert_eq!(nature(Sport, "Bassin de natation"), None);
        assert_eq!(
            class(
                Water,
                json!({"nature": "Lac", "persistance": "Intermittent"})
            ),
            None
        );
        assert_eq!(
            nature(Sport, "Grand terrain de sport"),
            is("Sport-, Freizeit- und Erholungsfläche", Some("Sportplatz"))
        );
        assert_eq!(nature(Cemetery, "Civil"), is("Friedhof", None));
        assert_eq!(farm("TA", "1"), is("Landwirtschaft", Some("Ackerland")));
        assert_eq!(farm("PP", "18"), is("Landwirtschaft", Some("Grünland")));
        assert_eq!(farm("CP", "20"), is("Landwirtschaft", Some("Gartenland")));
        assert_eq!(farm("CP", "21"), is("Landwirtschaft", Some("Weingarten")));
        assert_eq!(farm("NA", "28"), None);
    }

    #[test]
    fn two_layers_never_give_one_oid_twice() {
        let wood = feature(
            "zone_de_vegetation.7",
            json!({"cleabs": "ZONE7", "nature": "Bois"}),
        );
        let field = feature("parcelles_graphiques.7", json!({"cat_cult_p": "TA"}));
        let part = land_use(
            &[
                (Source::Vegetation, vec![wood]),
                (Source::Farm, vec![field]),
            ],
            Crs::Utm31,
        );
        let ids: Vec<&str> = part
            .features
            .iter()
            .map(|f| f["properties"]["oid"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["bdtopo-ZONE7", "rpg-parcelles_graphiques.7"]);
    }
}
