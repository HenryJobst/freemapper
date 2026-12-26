// SPDX-License-Identifier: AGPL-3.0-or-later

//! The buildings of the Netherlands from the BAG (CC0), one footprint per `pand`, asked from the
//! WFS of PDOK in the CRS of the map. The objects come in the schema the engine reads (ALKIS
//! "vereinfacht": `oid`, `gebnutzbez`, `funktion`), with the German words the engine knows.

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries};
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use freemapper_georef::crs::{BoundingBox, Crs};
use serde_json::{Value, json};

use crate::topography::{self, COLLECTIONS, MAX_PAGES};

/// The WFS of the BAG at PDOK.
pub const BAG_WFS: &str = "https://service.pdok.nl/lv/bag/wfs/v2_0";

/// Objects per request.
pub const PAGE: usize = 1000;

/// The request for one page of the footprints inside `bbox` (in `crs`), as GeoJSON in the same
/// CRS, in a stable order, from object number `start` on.
pub fn pand_url(bbox: &BoundingBox, crs: Crs, start: usize) -> String {
    let epsg = crs.epsg();
    format!(
        "{BAG_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=bag:pand\
         &outputFormat=application/json&srsName=EPSG:{epsg}\
         &bbox={},{},{},{},urn:ogc:def:crs:EPSG::{epsg}\
         &sortBy=identificatie&count={PAGE}&startIndex={start}",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// Whether a building of this status of the BAG stands: one that is planned, only started, torn
/// down, never built or entered by mistake is not on the ground.
fn stands(status: &str) -> bool {
    matches!(
        status,
        "Pand in gebruik"
            | "Pand in gebruik (niet ingemeten)"
            | "Verbouwing pand"
            | "Pand buiten gebruik"
            | "Sloopvergunning verleend"
    )
}

/// The purposes of the BAG (`gebruiksdoel`) in the order the map ranks them, with the function
/// ALKIS words for each. The first one a building has decides.
const PURPOSES: &[(&str, &str)] = &[
    ("woonfunctie", "Wohngebäude"),
    ("onderwijsfunctie", "Gebäude für öffentliche Zwecke"),
    ("gezondheidszorgfunctie", "Gebäude für öffentliche Zwecke"),
    ("bijeenkomstfunctie", "Gebäude für öffentliche Zwecke"),
    ("celfunctie", "Gebäude für öffentliche Zwecke"),
    ("sportfunctie", "Gebäude zur Freizeitgestaltung"),
    ("winkelfunctie", "Handels- und Dienstleistungsgebäude"),
    ("logiesfunctie", "Handels- und Dienstleistungsgebäude"),
    ("kantoorfunctie", "Bürogebäude"),
    ("industriefunctie", "Industriegebäude"),
];

/// The function of a building from its list of purposes, comma separated.
fn function(purposes: Option<&str>) -> &'static str {
    let purposes = purposes.unwrap_or_default();
    PURPOSES
        .iter()
        .find(|(purpose, _)| purposes.split(',').any(|p| p.trim() == *purpose))
        .map_or("Sonstiges Gebäude", |(_, function)| function)
}

/// The buildings of the BAG as the engine reads them. One that does not stand (`stands`) or has
/// no shape is left out.
pub fn buildings(features: &[Value], crs: Crs) -> AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            if !stands(p.get("status")?.as_str()?) {
                return None;
            }
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("bag-{}", p.get("identificatie")?.as_str()?);
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": geometry,
                "properties": {
                    "oid": oid,
                    "gebnutzbez": "Gebäude",
                    "funktion": function(p.get("gebruiksdoel").and_then(Value::as_str)),
                },
            }))
        })
        .collect();
    AlkisPart { features, crs }
}

/// Every building of the BAG inside `bbox`, page by page.
pub fn fetch_buildings(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    let mut out = Vec::new();
    for page in 0..MAX_PAGES {
        let url = pand_url(bbox, crs, page * PAGE);
        let (features, _) =
            get_with_retries(fetcher, &url, |body| topography::read_page(body, &url))?;
        // PDOK sends short pages with more to follow; `startIndex` still counts in full pages.
        if features.is_empty() {
            return Ok(out);
        }
        out.extend(features);
    }
    Err(FetchError::Http {
        url: BAG_WFS.to_string(),
        message: format!(
            "the service lists more than {} buildings for the map area",
            MAX_PAGES * PAGE
        ),
    })
}

/// The cadastre of the Netherlands: the buildings of the BAG and the land use of the BGT, with
/// every request held to the hosts of the adapter's policy.
pub struct NlCadastre {
    pub policy: UrlPolicy,
}

impl AlkisSource for NlCadastre {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let features = fetch_buildings(&fetcher, &area.bbox, area.crs)?;
        Ok(buildings(&features, area.crs))
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let mut out = Vec::new();
        for collection in COLLECTIONS {
            let features =
                topography::fetch_collection(&fetcher, collection, &area.bbox, area.crs)?;
            out.extend(topography::land_use_of(collection, &features, area.crs));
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
    use freemapper_georef::crs::{BoundingBox, Crs};
    use serde_json::{Value, json};

    fn bbox() -> BoundingBox {
        BoundingBox {
            min_e: 640_600.0,
            min_n: 5_772_600.0,
            max_e: 640_800.0,
            max_n: 5_772_800.0,
        }
    }

    fn square() -> Value {
        json!({"type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 0.0]]]})
    }

    fn pand(id: &str, status: &str, purpose: Option<&str>) -> Value {
        json!({"type": "Feature", "geometry": square(), "properties": {
            "identificatie": id, "status": status, "gebruiksdoel": purpose}})
    }

    #[test]
    fn the_request_names_the_type_the_box_the_crs_of_the_map_and_a_stable_order() {
        assert_eq!(
            pand_url(&bbox(), Crs::Utm31, 1000),
            "https://service.pdok.nl/lv/bag/wfs/v2_0?service=WFS&version=2.0.0&request=GetFeature\
             &typeNames=bag:pand&outputFormat=application/json&srsName=EPSG:25831\
             &bbox=640600,5772600,640800,5772800,urn:ogc:def:crs:EPSG::25831\
             &sortBy=identificatie&count=1000&startIndex=1000"
        );
    }

    #[test]
    fn a_building_that_stands_is_kept_and_one_that_is_gone_or_never_built_is_left_out() {
        let part = buildings(
            &[
                pand("1", "Pand in gebruik", Some("woonfunctie")),
                pand("2", "Pand in gebruik (niet ingemeten)", Some("woonfunctie")),
                pand("3", "Verbouwing pand", Some("woonfunctie")),
                pand("4", "Pand buiten gebruik", Some("woonfunctie")),
                pand("5", "Sloopvergunning verleend", Some("woonfunctie")),
                pand("6", "Pand gesloopt", Some("woonfunctie")),
                pand("7", "Niet gerealiseerd pand", Some("woonfunctie")),
                pand("8", "Pand ten onrechte opgevoerd", Some("woonfunctie")),
                pand("9", "Bouwvergunning verleend", Some("woonfunctie")),
                pand("10", "Bouw gestart", Some("woonfunctie")),
            ],
            Crs::Utm31,
        );
        let ids: Vec<&str> = part
            .features
            .iter()
            .map(|f| f["properties"]["oid"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["bag-1", "bag-2", "bag-3", "bag-4", "bag-5"]);
        assert_eq!(part.crs, Crs::Utm31);
    }

    #[test]
    fn the_first_purpose_in_the_order_of_the_map_gives_the_function() {
        let function = |purpose| {
            let part = buildings(&[pand("1", "Pand in gebruik", purpose)], Crs::Utm31);
            part.features[0]["properties"]["funktion"]
                .as_str()
                .unwrap()
                .to_string()
        };
        assert_eq!(function(Some("woonfunctie")), "Wohngebäude");
        assert_eq!(function(Some("kantoorfunctie,woonfunctie")), "Wohngebäude");
        assert_eq!(function(Some("industriefunctie")), "Industriegebäude");
        assert_eq!(function(Some("kantoorfunctie")), "Bürogebäude");
        assert_eq!(
            function(Some("winkelfunctie")),
            "Handels- und Dienstleistungsgebäude"
        );
        assert_eq!(
            function(Some("onderwijsfunctie")),
            "Gebäude für öffentliche Zwecke"
        );
        assert_eq!(
            function(Some("sportfunctie")),
            "Gebäude zur Freizeitgestaltung"
        );
        assert_eq!(
            function(Some("overige gebruiksfunctie")),
            "Sonstiges Gebäude"
        );
        assert_eq!(function(Some("")), "Sonstiges Gebäude");
        assert_eq!(function(None), "Sonstiges Gebäude");
    }

    #[test]
    fn a_building_carries_the_schema_of_the_engine_and_a_building_without_a_shape_is_dropped() {
        let mut without_shape = pand("2", "Pand in gebruik", Some("woonfunctie"));
        without_shape["geometry"] = Value::Null;
        let part = buildings(
            &[
                pand("1", "Pand in gebruik", Some("woonfunctie")),
                without_shape,
            ],
            Crs::Utm31,
        );
        assert_eq!(part.features.len(), 1);
        let f = &part.features[0];
        assert_eq!(f["id"], "bag-1");
        assert_eq!(f["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(f["geometry"], square());
    }

    #[test]
    fn a_short_page_is_not_the_last_one_only_an_empty_page_is() {
        use freemapper_adapter_api::testing::MapFetcher;
        let fetcher = MapFetcher::default();
        let collection = |features: Vec<Value>| {
            json!({"type": "FeatureCollection", "features": features})
                .to_string()
                .into_bytes()
        };
        let named = |id| pand(id, "Pand in gebruik", None);
        fetcher.insert(
            &pand_url(&bbox(), Crs::Utm31, 0),
            collection(vec![named("a")]),
        );
        fetcher.insert(
            &pand_url(&bbox(), Crs::Utm31, PAGE),
            collection(vec![named("b")]),
        );
        fetcher.insert(&pand_url(&bbox(), Crs::Utm31, 2 * PAGE), collection(vec![]));
        let all = fetch_buildings(&fetcher, &bbox(), Crs::Utm31).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(fetcher.log.borrow().len(), 3);
    }

    #[test]
    fn a_service_that_lists_buildings_without_end_is_stopped() {
        use freemapper_adapter_api::testing::MapFetcher;
        let fetcher = MapFetcher::default();
        let full: Vec<Value> = (0..PAGE)
            .map(|i| pand(&i.to_string(), "Pand in gebruik", None))
            .collect();
        fetcher.insert_prefix(
            BAG_WFS,
            json!({"type": "FeatureCollection", "features": full})
                .to_string()
                .into_bytes(),
        );
        let error = fetch_buildings(&fetcher, &bbox(), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("more than"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), MAX_PAGES);
    }

    #[test]
    fn an_exception_report_of_the_wfs_is_an_error_that_names_it() {
        use freemapper_adapter_api::testing::MapFetcher;
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &pand_url(&bbox(), Crs::Utm31, 0),
            b"<ows:ExceptionReport>bad request</ows:ExceptionReport>".to_vec(),
        );
        let error = fetch_buildings(&fetcher, &bbox(), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no GeoJSON"), "{error}");
    }
}
