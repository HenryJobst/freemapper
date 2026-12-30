// SPDX-License-Identifier: AGPL-3.0-or-later

//! The buildings of Belgium: Flanders from the GRB (Grootschalig Referentie Bestand), asked from its WFS in
//! the CRS of the map. The GRB has the outline of every building (`GBG`); it tells nothing about
//! what a building is used for, and its land use is too patchy to stand for the ground (a
//! terrain object exists only where someone mapped one), so the land use comes from OpenStreetMap.
//! The objects come in the schema the engine reads (ALKIS "vereinfacht": `oid`, `gebnutzbez`,
//! `funktion`).

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line};
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::pages::{Page, Paging};
use serde_json::{Value, json};
use std::sync::Arc;

use crate::rasters::{Regions, Territory};

/// The WFS of the GRB.
pub const GRB_WFS: &str = "https://geo.api.vlaanderen.be/GRB/wfs";

/// Objects per request.
pub const PAGE: usize = 1000;

/// Requests before a fetch gives up: a guard against a service that never ends its list.
pub const MAX_PAGES: usize = 100;

/// The request for one page of the building outlines inside `bbox` (in `crs`), as GeoJSON in the
/// same CRS, in a stable order, from object number `start` on.
pub fn building_url(bbox: &BoundingBox, crs: Crs, start: usize) -> String {
    let epsg = crs.epsg();
    format!(
        "{GRB_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=GRB:GBG\
         &outputFormat=application/json&srsName=EPSG:{epsg}\
         &bbox={},{},{},{},urn:ogc:def:crs:EPSG::{epsg}\
         &sortBy=OIDN&count={PAGE}&startIndex={start}",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// The features of one answer and what it says about the whole list: `numberMatched` of the WFS
/// of Flanders and of Brussels, `exceededTransferLimit` of the ArcGIS server of Wallonia. A page
/// that is no feature collection (an exception of the service, a proxy page) is an error naming
/// what it says.
pub fn read_page(body: &[u8], url: &str) -> Result<Page, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut value: Value = serde_json::from_slice(body).map_err(|e| {
        let start = one_line(&String::from_utf8_lossy(&body[..body.len().min(200)]), 200);
        refused(format!("no GeoJSON in the answer ({e}): {start}"))
    })?;
    // An ArcGIS service writes an error as HTTP 200 with an `error` object.
    let said = value
        .get("error")
        .map(|e| format!(": {}", one_line(&e.to_string(), 200)))
        .unwrap_or_default();
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(Page::of_geojson(features, &value)),
        _ => Err(refused(format!(
            "the answer holds no list of features{said}"
        ))),
    }
}

/// The buildings of the GRB as the engine reads them. An outline without a shape or a number is
/// left out.
pub fn buildings(features: &[Value], crs: Crs) -> AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("grb-{}", p.get("OIDN")?.as_i64()?);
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

/// Every building of a list, page by page, until it has as many as the service names
/// ([`freemapper_sources::pages::fetch_pages`]): `url_of(start)` is the request for the page from
/// object number `start` on, `service` names the service in an error.
pub fn fetch_pages(
    fetcher: &dyn Fetcher,
    service: &str,
    url_of: &dyn Fn(usize) -> String,
) -> Result<Vec<Value>, FetchError> {
    let paging = Paging {
        service,
        what: "buildings",
        page_size: PAGE,
        max_pages: MAX_PAGES,
    };
    freemapper_sources::pages::fetch_pages(&paging, |start| {
        let url = url_of(start);
        get_with_retries(fetcher, &url, |body| read_page(body, &url))
    })
}

/// Every building outline of the GRB inside `bbox`, page by page.
pub fn fetch_buildings(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    fetch_pages(fetcher, GRB_WFS, &|start| building_url(bbox, crs, start))
}

/// The buildings of Belgium: the GRB in Flanders, UrbIS in Brussels, the PICC in Wallonia, with
/// every request held to the hosts of the adapter's policy.
pub struct BelgianBuildings {
    pub policy: UrlPolicy,
    pub regions: Arc<Regions>,
}

impl AlkisSource for BelgianBuildings {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let features = match self.regions.one(&area.bbox)? {
            Territory::Flanders => {
                buildings(&fetch_buildings(&fetcher, &area.bbox, area.crs)?, area.crs)
            }
            Territory::Brussels => crate::brussels::buildings(
                &crate::brussels::fetch_buildings(&fetcher, &area.bbox, area.crs)?,
                area.crs,
            ),
            Territory::Wallonia => crate::wallonia::buildings(
                &crate::wallonia::fetch_buildings(&fetcher, &area.bbox, area.crs)?,
                area.crs,
            ),
        };
        Ok(features)
    }

    /// The land use comes from OpenStreetMap.
    fn land_use(
        &self,
        _env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        Ok(AlkisPart {
            features: Vec::new(),
            crs: area.crs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;

    const ANSWER: &[u8] = include_bytes!("../tests/fixtures/grb-gbg-leuven.json");

    fn bbox() -> BoundingBox {
        BoundingBox {
            min_e: 619_900.0,
            min_n: 5_637_500.0,
            max_e: 619_960.0,
            max_n: 5_637_560.0,
        }
    }

    #[test]
    fn the_request_names_the_type_the_box_the_crs_of_the_map_and_a_stable_order() {
        assert_eq!(
            building_url(&bbox(), Crs::Utm31, 1000),
            "https://geo.api.vlaanderen.be/GRB/wfs?service=WFS&version=2.0.0&request=GetFeature\
             &typeNames=GRB:GBG&outputFormat=application/json&srsName=EPSG:25831\
             &bbox=619900,5637500,619960,5637560,urn:ogc:def:crs:EPSG::25831\
             &sortBy=OIDN&count=1000&startIndex=1000"
        );
    }

    #[test]
    fn a_real_answer_gives_buildings_with_their_outline_in_the_crs_of_the_map() {
        let url = building_url(&bbox(), Crs::Utm31, 0);
        let page = read_page(ANSWER, &url).unwrap();
        assert_eq!(page.matched, None, "totalFeatures is the text unknown");
        let features = page.features;
        assert_eq!(features.len(), 6);
        let part = buildings(&features, Crs::Utm31);
        assert_eq!(part.features.len(), 6);
        assert_eq!(part.crs, Crs::Utm31);
        let first = &part.features[0];
        assert!(
            first["properties"]["oid"]
                .as_str()
                .unwrap()
                .starts_with("grb-")
        );
        assert_eq!(first["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(first["geometry"]["type"], "Polygon");
        let corner = &first["geometry"]["coordinates"][0][0];
        let (e, n) = (corner[0].as_f64().unwrap(), corner[1].as_f64().unwrap());
        assert!((619_800.0..620_100.0).contains(&e), "{e}");
        assert!((5_637_400.0..5_637_700.0).contains(&n), "{n}");
    }

    #[test]
    fn an_outline_without_a_shape_or_a_number_is_left_out() {
        let features = [
            json!({"type": "Feature", "geometry": null, "properties": {"OIDN": 1}}),
            json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": []}, "properties": {}}),
            json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": []}, "properties": {"OIDN": 3}}),
        ];
        let part = buildings(&features, Crs::Utm31);
        assert_eq!(part.features.len(), 1);
        assert_eq!(part.features[0]["properties"]["oid"], "grb-3");
    }

    #[test]
    fn a_page_that_is_no_list_of_features_is_an_error_that_says_what_it_holds() {
        let exception = br#"<ows:ExceptionReport>no such layer</ows:ExceptionReport>"#;
        let error = read_page(exception, "https://x").unwrap_err().to_string();
        assert!(error.contains("no GeoJSON"), "{error}");
        let error = read_page(br#"{"type":"Error"}"#, "https://x")
            .unwrap_err()
            .to_string();
        assert!(error.contains("no list of features"), "{error}");
    }

    #[test]
    fn a_full_page_asks_for_the_next_one_and_a_short_one_ends_the_list() {
        let one = |id: i64| {
            json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": []},
                   "properties": {"OIDN": id}})
        };
        let page = |from: i64, n: usize| {
            json!({"type": "FeatureCollection",
                   "features": (0..n as i64).map(|i| one(from + i)).collect::<Vec<_>>()})
            .to_string()
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &building_url(&bbox(), Crs::Utm31, 0),
            page(0, PAGE).into_bytes(),
        );
        fetcher.insert(
            &building_url(&bbox(), Crs::Utm31, PAGE),
            page(PAGE as i64, 3).into_bytes(),
        );
        let all = fetch_buildings(&fetcher, &bbox(), Crs::Utm31).unwrap();
        assert_eq!(all.len(), PAGE + 3);
    }

    fn outline(id: i64) -> Value {
        json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": []},
               "properties": {"OIDN": id}})
    }

    #[test]
    fn a_page_the_service_cut_short_is_followed_to_the_number_it_names() {
        // The WFS sends two outlines where 1000 were asked for and names three.
        let page = |ids: &[i64]| {
            json!({"type": "FeatureCollection",
                   "features": ids.iter().map(|&id| outline(id)).collect::<Vec<_>>(),
                   "totalFeatures": 3, "numberMatched": 3, "numberReturned": ids.len()})
            .to_string()
            .into_bytes()
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(&building_url(&bbox(), Crs::Utm31, 0), page(&[1, 2]));
        fetcher.insert(&building_url(&bbox(), Crs::Utm31, 2), page(&[3]));
        let all = fetch_buildings(&fetcher, &bbox(), Crs::Utm31).unwrap();
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn a_list_that_ends_before_the_number_the_service_names_is_an_error() {
        let page = |ids: &[i64]| {
            json!({"type": "FeatureCollection",
                   "features": ids.iter().map(|&id| outline(id)).collect::<Vec<_>>(),
                   "numberMatched": 9})
            .to_string()
            .into_bytes()
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(&building_url(&bbox(), Crs::Utm31, 0), page(&[1, 2]));
        fetcher.insert(&building_url(&bbox(), Crs::Utm31, 2), page(&[]));
        let error = fetch_buildings(&fetcher, &bbox(), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("2 of 9 buildings"), "{error}");
        assert!(error.contains(GRB_WFS), "{error}");
    }

    #[test]
    fn a_page_of_an_arcgis_server_that_says_more_follow_is_followed() {
        // Wallonia: the server cut the page at its transfer limit.
        let page = |ids: &[i64], more: bool| {
            json!({"type": "FeatureCollection",
                   "features": ids.iter().map(|&id| outline(id)).collect::<Vec<_>>(),
                   "properties": {"exceededTransferLimit": more}})
            .to_string()
            .into_bytes()
        };
        let url_of = |start: usize| format!("https://example.org/query?resultOffset={start}");
        let fetcher = MapFetcher::default();
        fetcher.insert(&url_of(0), page(&[1, 2], true));
        fetcher.insert(&url_of(2), page(&[3], false));
        let all = fetch_pages(&fetcher, "https://example.org", &url_of).unwrap();
        assert_eq!(all.len(), 3);
    }
}
