// SPDX-License-Identifier: AGPL-3.0-or-later

//! The buildings and the land use of the Estonian Topographic Database (ETAK), from the WFS of
//! the Environment Agency. The server moves the objects into the CRS of the map itself. They
//! come out in the schema the engine reads (ALKIS "vereinfacht"), with the German words it knows.

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries};
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::geojson_page::read_page;
use freemapper_sources::pages::{Page, Paging, fetch_pages};
use serde_json::{Value, json};

/// The host of the WFS.
pub const WFS_HOST: &str = "gsavalik.envir.ee";

const WFS: &str = "https://gsavalik.envir.ee/geoserver/etak/wfs";

/// The type of the buildings.
pub const BUILDINGS: &str = "e_401_hoone_ka";

/// The types that tell what the ground is: other parcels, yards, fields, open land, wood,
/// wetland, sea, standing and flowing water, and the areas of roads.
pub const GROUND: [&str; 10] = [
    "e_301_muu_kolvik_a",
    "e_302_ou_a",
    "e_303_haritav_maa_a",
    "e_304_lage_a",
    "e_305_puittaimestik_a",
    "e_306_margala_a",
    "e_201_meri_a",
    "e_202_seisuveekogu_a",
    "e_203_vooluveekogu_a",
    "e_501_tee_a",
];

/// Objects per request; the server answers at most 5000.
pub const PAGE: usize = 2000;

/// Requests per type before a fetch gives up: a guard against a service that never ends its list.
pub const MAX_PAGES: usize = 200;

/// What every object id of ETAK starts with: the engine tells by it whose data a project holds.
pub const OBJECT_ID_PREFIX: &str = "etak-";

/// The request for one page of `kind` inside `bbox` (in `crs`), in the same CRS and in a stable
/// order, from object number `start` on.
pub fn page_url(kind: &str, bbox: &BoundingBox, crs: Crs, start: usize) -> String {
    let srs = format!("urn:ogc:def:crs:EPSG::{}", crs.epsg());
    format!(
        "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=etak:{kind}\
         &outputFormat=application/json&srsName={srs}&bbox={},{},{},{},{srs}\
         &sortBy=etak_id&count={PAGE}&startIndex={start}",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// The page of one answer, with the number of objects the service names for the whole list.
fn page_of(url: &str, body: &[u8]) -> Result<Page, FetchError> {
    let features = read_page(url, body)?;
    let answer = serde_json::from_slice(body).unwrap_or_default();
    Ok(Page::of_geojson(features, &answer))
}

/// Every object of `kind` inside `bbox`, page by page, until the list has as many as the service
/// names ([`fetch_pages`]).
pub fn fetch_type(
    fetcher: &dyn Fetcher,
    kind: &str,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    let paging = Paging {
        service: WFS,
        what: &format!("objects of {kind}"),
        page_size: PAGE,
        max_pages: MAX_PAGES,
    };
    fetch_pages(&paging, |start| {
        let url = page_url(kind, bbox, crs, start);
        get_with_retries(fetcher, &url, |body| page_of(&url, body))
    })
}

/// The buildings as the engine reads them. A foundation, a ruin and a building under
/// construction are left out.
pub fn buildings(features: &[Value], crs: Crs) -> AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let function = match kind_of(f)? {
                10 => "Wohngebäude",
                20 => "Sonstiges Gebäude",
                _ => return None,
            };
            let (oid, geometry) = shape_of(f, "")?;
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": geometry,
                "properties": {"oid": oid, "gebnutzbez": "Gebäude", "funktion": function},
            }))
        })
        .collect();
    AlkisPart { features, crs }
}

/// The type (`tyyp`) of an object of ETAK.
fn kind_of(feature: &Value) -> Option<u64> {
    feature.get("properties")?.get("tyyp")?.as_u64()
}

/// The id of an object, with `prefix`, and its shape; `None` when it lacks either.
fn shape_of<'a>(feature: &'a Value, kind: &str) -> Option<(String, &'a Value)> {
    let geometry = feature.get("geometry").filter(|g| !g.is_null())?;
    let id = feature.get("properties")?.get("etak_id")?.as_u64()?;
    Some((format!("{OBJECT_ID_PREFIX}{kind}{id}"), geometry))
}

/// `nutzart` and `bez` in the words of the engine for an object of the type `kind` with the
/// subtype `tyyp`.
fn words(kind: &str, tyyp: Option<u64>) -> Option<(&'static str, Option<&'static str>)> {
    const LEISURE: &str = "Sport-, Freizeit- und Erholungsfläche";
    const FARM: &str = "Landwirtschaft";
    Some(match (kind, tyyp) {
        // Green areas; wasteland (20) tells nothing.
        ("e_301_muu_kolvik_a", Some(10)) => (LEISURE, Some("Grünanlage")),
        // The yards: private ones and those of production.
        ("e_302_ou_a", Some(10)) => ("Wohnbaufläche", None),
        ("e_302_ou_a", Some(20)) => ("Industrie- und Gewerbefläche", None),
        ("e_303_haritav_maa_a", Some(10)) => (FARM, Some("Ackerland")),
        ("e_303_haritav_maa_a", Some(20)) => (FARM, Some("Gartenland")),
        ("e_304_lage_a", Some(10)) => (FARM, Some("Grünland")),
        ("e_304_lage_a", Some(20)) => ("Unland/Vegetationslose Fläche", None),
        ("e_304_lage_a", Some(30)) => (FARM, None),
        ("e_305_puittaimestik_a", Some(10)) => ("Wald", None),
        ("e_305_puittaimestik_a", Some(30)) => ("Gehölz", None),
        // A raised bog is a moor; fens, floating mats and waterlogged ground are swamps.
        ("e_306_margala_a", Some(20)) => ("Moor", None),
        ("e_306_margala_a", _) => ("Sumpf", None),
        ("e_201_meri_a", _) => ("Meer", None),
        ("e_202_seisuveekogu_a", _) => ("Stehendes Gewässer", None),
        ("e_203_vooluveekogu_a", _) => ("Fließgewässer", None),
        ("e_501_tee_a", Some(10)) => ("Straßenverkehr", None),
        ("e_501_tee_a", Some(20)) => ("Platz", Some("Parkplatz")),
        ("e_501_tee_a", Some(60)) => ("Platz", Some("Fußgängerzone")),
        ("e_501_tee_a", Some(999)) => ("Weg", None),
        _ => return None,
    })
}

/// The land use of one type as the engine reads it. An object that tells nothing about the ground
/// is left out.
pub fn land_use_of(kind: &str, features: &[Value]) -> Vec<Value> {
    features
        .iter()
        .filter_map(|f| {
            let (nutzart, bez) = words(kind, kind_of(f))?;
            let (oid, geometry) = shape_of(f, &format!("{kind}-"))?;
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": geometry,
                "properties": {"oid": oid, "nutzart": nutzart, "bez": bez},
            }))
        })
        .collect()
}

/// The cadastre of Estonia, with every request held to the hosts of the adapter's policy.
pub struct EeCadastre {
    pub policy: UrlPolicy,
}

impl AlkisSource for EeCadastre {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let features = fetch_type(&fetcher, BUILDINGS, &area.bbox, area.crs)?;
        Ok(buildings(&features, area.crs))
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let mut out = Vec::new();
        for kind in GROUND {
            let features = fetch_type(&fetcher, kind, &area.bbox, area.crs)?;
            out.extend(land_use_of(kind, &features));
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
            min_e: 483_600.0,
            min_n: 6_470_900.0,
            max_e: 483_900.0,
            max_n: 6_471_200.0,
        }
    }

    fn square() -> Value {
        json!({"type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 0.0]]]})
    }

    fn object(id: u64, tyyp: Option<u64>) -> Value {
        json!({"type": "Feature", "geometry": square(), "properties": {"etak_id": id, "tyyp": tyyp}})
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        json!({"type": "FeatureCollection", "features": features})
            .to_string()
            .into_bytes()
    }

    #[test]
    fn the_request_names_the_type_the_box_the_crs_of_the_map_and_a_stable_order() {
        assert_eq!(
            page_url(BUILDINGS, &bbox(), Crs::Utm35, 2000),
            "https://gsavalik.envir.ee/geoserver/etak/wfs?service=WFS&version=2.0.0\
             &request=GetFeature&typeNames=etak:e_401_hoone_ka&outputFormat=application/json\
             &srsName=urn:ogc:def:crs:EPSG::25835\
             &bbox=483600,6470900,483900,6471200,urn:ogc:def:crs:EPSG::25835\
             &sortBy=etak_id&count=2000&startIndex=2000"
        );
    }

    #[test]
    fn a_full_page_is_followed_by_the_next_and_a_short_one_ends_the_list() {
        let fetcher = MapFetcher::default();
        let url = |start| page_url(BUILDINGS, &bbox(), Crs::Utm35, start);
        fetcher.insert(
            &url(0),
            collection((0..PAGE as u64).map(|i| object(i, Some(10))).collect()),
        );
        fetcher.insert(&url(PAGE), collection(vec![object(9_999, Some(10))]));
        let all = fetch_type(&fetcher, BUILDINGS, &bbox(), Crs::Utm35).unwrap();
        assert_eq!(all.len(), PAGE + 1);
        assert_eq!(fetcher.log.borrow().len(), 2);
    }

    #[test]
    fn a_service_that_sends_the_same_page_again_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            WFS,
            collection((0..PAGE as u64).map(|i| object(i, Some(10))).collect()),
        );
        let error = fetch_type(&fetcher, BUILDINGS, &bbox(), Crs::Utm35)
            .unwrap_err()
            .to_string();
        assert!(error.contains("same page twice"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), 2);
    }

    #[test]
    fn a_page_capped_below_what_was_asked_for_is_followed_to_the_number() {
        let fetcher = MapFetcher::default();
        let url = |start| page_url(BUILDINGS, &bbox(), Crs::Utm35, start);
        let page = |ids: &[u64]| {
            let features: Vec<Value> = ids.iter().map(|i| object(*i, Some(10))).collect();
            json!({"type": "FeatureCollection", "totalFeatures": 3, "numberMatched": 3,
                   "features": features})
            .to_string()
            .into_bytes()
        };
        fetcher.insert(&url(0), page(&[1, 2]));
        fetcher.insert(&url(2), page(&[3]));
        let all = fetch_type(&fetcher, BUILDINGS, &bbox(), Crs::Utm35).unwrap();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn a_web_page_in_place_of_data_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(WFS, b"<html><body>Maintenance</body></html>".to_vec());
        let error = fetch_type(&fetcher, BUILDINGS, &bbox(), Crs::Utm35)
            .unwrap_err()
            .to_string();
        assert!(error.contains("gsavalik.envir.ee"), "{error}");
    }

    #[test]
    fn a_house_and_an_outbuilding_are_buildings_and_a_foundation_and_a_ruin_are_not() {
        let part = buildings(
            &[
                object(1, Some(10)),
                object(2, Some(20)),
                object(3, Some(30)),
                object(4, Some(40)),
                object(5, Some(50)),
            ],
            Crs::Utm35,
        );
        let got: Vec<(&str, &str)> = part
            .features
            .iter()
            .map(|f| {
                (
                    f["properties"]["oid"].as_str().unwrap(),
                    f["properties"]["funktion"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [("etak-1", "Wohngebäude"), ("etak-2", "Sonstiges Gebäude")]
        );
        assert_eq!(part.features[0]["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(part.features[0]["geometry"], square());
        assert_eq!(part.crs, Crs::Utm35);
    }

    #[test]
    fn the_types_of_the_ground_become_the_words_of_the_engine() {
        let words = |kind: &str, tyyp: Option<u64>| {
            land_use_of(kind, &[object(1, tyyp)]).first().map(|f| {
                (
                    f["properties"]["nutzart"].as_str().unwrap().to_string(),
                    f["properties"]["bez"].as_str().map(str::to_string),
                )
            })
        };
        let is =
            |nutzart: &str, bez: Option<&str>| Some((nutzart.to_string(), bez.map(str::to_string)));
        let leisure = "Sport-, Freizeit- und Erholungsfläche";
        let cases = [
            (
                "e_301_muu_kolvik_a",
                Some(10),
                is(leisure, Some("Grünanlage")),
            ),
            ("e_301_muu_kolvik_a", Some(20), None),
            ("e_302_ou_a", Some(10), is("Wohnbaufläche", None)),
            (
                "e_302_ou_a",
                Some(20),
                is("Industrie- und Gewerbefläche", None),
            ),
            (
                "e_303_haritav_maa_a",
                Some(10),
                is("Landwirtschaft", Some("Ackerland")),
            ),
            (
                "e_303_haritav_maa_a",
                Some(20),
                is("Landwirtschaft", Some("Gartenland")),
            ),
            (
                "e_304_lage_a",
                Some(10),
                is("Landwirtschaft", Some("Grünland")),
            ),
            (
                "e_304_lage_a",
                Some(20),
                is("Unland/Vegetationslose Fläche", None),
            ),
            ("e_304_lage_a", Some(30), is("Landwirtschaft", None)),
            ("e_305_puittaimestik_a", Some(10), is("Wald", None)),
            ("e_305_puittaimestik_a", Some(30), is("Gehölz", None)),
            ("e_306_margala_a", Some(10), is("Sumpf", None)),
            ("e_306_margala_a", Some(20), is("Moor", None)),
            ("e_306_margala_a", Some(30), is("Sumpf", None)),
            ("e_306_margala_a", Some(40), is("Sumpf", None)),
            ("e_201_meri_a", None, is("Meer", None)),
            (
                "e_202_seisuveekogu_a",
                Some(10),
                is("Stehendes Gewässer", None),
            ),
            ("e_203_vooluveekogu_a", None, is("Fließgewässer", None)),
            ("e_501_tee_a", Some(10), is("Straßenverkehr", None)),
            ("e_501_tee_a", Some(20), is("Platz", Some("Parkplatz"))),
            ("e_501_tee_a", Some(50), None),
            ("e_501_tee_a", Some(60), is("Platz", Some("Fußgängerzone"))),
            ("e_501_tee_a", Some(999), is("Weg", None)),
        ];
        for (kind, tyyp, want) in cases {
            assert_eq!(words(kind, tyyp), want, "{kind} {tyyp:?}");
        }
        // Two types never give one id twice.
        let id = |kind| land_use_of(kind, &[object(1, Some(10))])[0]["id"].clone();
        assert_ne!(id("e_302_ou_a"), id("e_303_haritav_maa_a"));
    }
}
