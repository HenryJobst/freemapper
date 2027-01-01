// SPDX-License-Identifier: AGPL-3.0-or-later

//! The land cover of Portugal: COS 2025 (Carta de Uso e Ocupação do Solo, from Sentinel-2) of
//! the DGT. Its GeoServer answers a GetMap as GeoJSON, the polygons clipped to the box, in
//! PT-TM06; they become the land use classes (`nutzart`, `bez`) the map already draws, in the
//! grid of the map. The table is in `docs/regions/portugal-reference.md`. It has no buildings.

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{get_with_retries, one_line};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::wms::{mm, xml_message};
use serde_json::{Value, json};

use crate::tm06;

/// The WMS of the GeoServer with COS 2025.
pub const COS_URL: &str = "https://geo2.dgterritorio.gov.pt/geoserver/COS-S2/wms";
/// The layer of COS 2025, version 1, from Sentinel-2.
pub const LAYER: &str = "COS-S2:cos2025v1-s2";
/// The attribute with the class of level 4 (`5.1.1.6`).
const CLASS: &str = "cos25v1_n4_c";
/// What the object ids of the land cover start with.
pub const OBJECT_ID_PREFIX: &str = "PT.COS2025.";
/// The size of the GetMap: it decides how finely the server simplifies the polygons.
const SIZE_PX: u32 = 4000;

/// The request for the land cover of `bbox` (PT-TM06).
pub fn request_url(bbox: &BoundingBox) -> String {
    format!(
        "{COS_URL}?service=WMS&version=1.3.0&request=GetMap&layers={LAYER}&styles=&crs=EPSG:{}\
         &bbox={},{},{},{}&width={SIZE_PX}&height={SIZE_PX}&format=application/json;type=geojson",
        tm06::EPSG,
        mm(bbox.min_e),
        mm(bbox.min_n),
        mm(bbox.max_e),
        mm(bbox.max_n)
    )
}

/// The land use (`nutzart`, `bez`) a class of level 4 stands for; `None` for a class that says
/// nothing the map draws or is too coarse for it (roads, quarries, beaches, rock).
pub fn class(code: &str) -> Option<(&'static str, Option<&'static str>)> {
    const RECREATION: &str = "Sport-, Freizeit- und Erholungsfläche";
    let plain = |nutzart| Some((nutzart, None));
    let parts: Vec<&str> = code.split('.').collect();
    let [a, b, c, _] = parts[..] else {
        return None;
    };
    match (a, b, c) {
        ("1", "1", _) => plain("Wohnbaufläche"),
        ("1", "2", "1") | ("1", "4", _) => plain("Industrie- und Gewerbefläche"),
        ("1", "2", "2") if code == "1.2.2.1" => plain("Fläche gemischter Nutzung"),
        ("1", "3", "3") => Some((RECREATION, Some("Erholungsfläche"))),
        ("1", "3", "4") if code == "1.3.4.1" => plain("Friedhof"),
        ("1", "5", "1") if code == "1.5.1.2" => plain("Bahnverkehr"),
        ("1", "8", "1") if code == "1.8.1.1" => Some((RECREATION, Some("Grünanlage"))),
        ("1", "8", "1") if code == "1.8.1.2" => Some((RECREATION, Some("Kleingarten"))),
        ("2", "1", _) | ("2", "3", _) => Some(("Landwirtschaft", Some("Ackerland"))),
        ("2", "2", "1") => Some(("Landwirtschaft", Some("Weingarten"))),
        ("2", "2", _) => Some(("Landwirtschaft", Some("Obstplantage"))),
        ("2", "4", _) | ("4", _, _) => plain("Landwirtschaft"),
        ("3", "1", "1") => Some(("Landwirtschaft", Some("Grünland"))),
        ("3", "1", "2") | ("6", _, _) => plain("Heide"),
        ("7", "1", "3") => plain("Heide"),
        ("5", _, _) => plain("Wald"),
        ("8", _, _) => plain("Sumpf"),
        ("9", "1", "1") | ("9", "3", "3") => plain("Fließgewässer"),
        ("9", "3", "4") => plain("Meer"),
        ("9", _, _) => plain("Stehendes Gewässer"),
        _ => None,
    }
}

/// `geometry` with every position moved from PT-TM06 into `crs`; `None` when one has no position.
fn reprojected(value: &Value, crs: Crs) -> Option<Value> {
    let items = value.as_array()?;
    if let [x, y, ..] = &items[..]
        && let (Some(x), Some(y)) = (x.as_f64(), y.as_f64())
    {
        let p = tm06::from_tm06(crs, x, y)?;
        return Some(json!([p.easting, p.northing]));
    }
    items
        .iter()
        .map(|item| reprojected(item, crs))
        .collect::<Option<Vec<_>>>()
        .map(Value::Array)
}

/// The land use of one answer of the GeoServer in the grid `crs` of the map. An error the
/// service reports (an XML document instead of GeoJSON) is an error naming it.
pub fn land_use_of(body: &[u8], url: &str, crs: Crs) -> Result<Vec<Value>, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    if let Some(message) = xml_message(&String::from_utf8_lossy(&body[..body.len().min(4096)])) {
        return Err(refused(format!(
            "the WMS answered with an error: {message}"
        )));
    }
    let answer: Value = serde_json::from_slice(body).map_err(|e| {
        let start = one_line(&String::from_utf8_lossy(&body[..body.len().min(200)]), 200);
        refused(format!("no GeoJSON in the answer ({e}): {start}"))
    })?;
    let Some(features) = answer.get("features").and_then(Value::as_array) else {
        return Err(refused("the answer has no features".to_string()));
    };
    Ok(features
        .iter()
        .filter_map(|feature| {
            let properties = feature.get("properties")?;
            let (nutzart, bez) = class(properties.get(CLASS)?.as_str()?)?;
            let geometry = feature.get("geometry")?;
            let kind = geometry.get("type")?.as_str()?;
            if !["Polygon", "MultiPolygon"].contains(&kind) {
                return None;
            }
            let coordinates = reprojected(geometry.get("coordinates")?, crs)?;
            let id = properties
                .get("ID")
                .or_else(|| properties.get("id"))
                .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
                .or_else(|| {
                    let id = feature.get("id")?.as_str()?;
                    Some(id.rsplit('.').next()?.to_string())
                })?;
            let oid = format!("{OBJECT_ID_PREFIX}{id}");
            let mut properties = json!({"oid": oid, "nutzart": nutzart});
            if let Some(bez) = bez {
                properties["bez"] = json!(bez);
            }
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": {"type": kind, "coordinates": coordinates},
                "properties": properties,
            }))
        })
        .collect())
}

/// The land cover of the DGT as the land use of a map. The engine puts the fetcher behind the
/// policy of the adapter before it asks (ADR 0322).
pub struct CosSource;

impl AlkisSource for CosSource {
    /// None: the buildings come from OpenStreetMap.
    fn buildings(
        &self,
        _env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        Ok(AlkisPart {
            features: Vec::new(),
            crs: area.crs,
        })
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let bbox =
            crate::rasters::area_in_tm06(area.crs, &area.bbox).ok_or_else(|| FetchError::Http {
                url: COS_URL.to_string(),
                message: "the map area has no position in PT-TM06".to_string(),
            })?;
        let url = request_url(&bbox);
        let features = get_with_retries(env.fetcher, &url, |bytes| {
            // A refusal of the service would come again: final, not retried.
            Ok(land_use_of(bytes, &url, area.crs))
        })??;
        Ok(AlkisPart {
            features,
            crs: area.crs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::testing::MapFetcher;
    use serde_json::json;

    #[test]
    fn the_classes_become_the_land_use_the_map_draws() {
        let plain = |nutzart| Some((nutzart, None));
        assert_eq!(class("5.1.1.6"), plain("Wald"));
        assert_eq!(class("5.1.2.1"), plain("Wald"));
        assert_eq!(class("6.1.1.1"), plain("Heide"));
        assert_eq!(class("7.1.3.1"), plain("Heide"));
        assert_eq!(class("3.1.2.1"), plain("Heide"));
        assert_eq!(class("3.1.1.1"), Some(("Landwirtschaft", Some("Grünland"))));
        assert_eq!(
            class("2.1.1.1"),
            Some(("Landwirtschaft", Some("Ackerland")))
        );
        assert_eq!(
            class("2.3.1.2"),
            Some(("Landwirtschaft", Some("Ackerland")))
        );
        assert_eq!(
            class("2.2.1.1"),
            Some(("Landwirtschaft", Some("Weingarten")))
        );
        assert_eq!(
            class("2.2.3.3"),
            Some(("Landwirtschaft", Some("Obstplantage")))
        );
        assert_eq!(class("2.4.1.1"), plain("Landwirtschaft"));
        assert_eq!(class("4.2.1.1"), plain("Landwirtschaft"));
        let recreation = "Sport-, Freizeit- und Erholungsfläche";
        assert_eq!(class("1.8.1.1"), Some((recreation, Some("Grünanlage"))));
        assert_eq!(class("1.8.1.2"), Some((recreation, Some("Kleingarten"))));
        assert_eq!(
            class("1.3.3.3"),
            Some((recreation, Some("Erholungsfläche")))
        );
        assert_eq!(class("1.3.4.1"), plain("Friedhof"));
        assert_eq!(class("1.1.2.1"), plain("Wohnbaufläche"));
        assert_eq!(class("1.1.1.1"), plain("Wohnbaufläche"));
        assert_eq!(class("1.2.1.2"), plain("Industrie- und Gewerbefläche"));
        assert_eq!(class("1.4.6.1"), plain("Industrie- und Gewerbefläche"));
        assert_eq!(class("1.2.2.1"), plain("Fläche gemischter Nutzung"));
        assert_eq!(class("1.5.1.2"), plain("Bahnverkehr"));
        assert_eq!(class("8.1.2.1"), plain("Sumpf"));
        assert_eq!(class("9.1.1.1"), plain("Fließgewässer"));
        assert_eq!(class("9.3.3.1"), plain("Fließgewässer"));
        assert_eq!(class("9.1.2.3"), plain("Stehendes Gewässer"));
        assert_eq!(class("9.3.1.1"), plain("Stehendes Gewässer"));
        assert_eq!(class("9.3.4.1"), plain("Meer"));
        for left_out in [
            "1.5.1.1", "1.5.4.1", "1.5.2.1", "1.5.3.1", "1.3.1.1", "1.3.2.1", "1.3.4.2", "1.2.2.2",
            "1.2.3.1", "1.6.1.2", "1.7.1.1", "7.1.1.2", "7.1.2.1", "", "5", "10.1.1.1", "1.8.1.3",
            "1.2.2.3",
        ] {
            assert_eq!(class(left_out), None, "{left_out}");
        }
    }

    #[test]
    fn the_request_asks_the_layer_as_geojson_in_pt_tm06() {
        let url = request_url(&BoundingBox {
            min_e: -25_480.0,
            min_n: 59_000.5,
            max_e: -24_000.0,
            max_n: 61_000.0,
        });
        assert_eq!(
            url,
            "https://geo2.dgterritorio.gov.pt/geoserver/COS-S2/wms?service=WMS&version=1.3.0\
             &request=GetMap&layers=COS-S2:cos2025v1-s2&styles=&crs=EPSG:3763\
             &bbox=-25480,59000.5,-24000,61000&width=4000&height=4000\
             &format=application/json;type=geojson"
        );
    }

    /// An answer as the GeoServer gave it at Coimbra on 2026-12-07, with a forest, a road and a
    /// river (multipolygon).
    fn answer() -> Vec<u8> {
        json!({"type": "FeatureCollection", "totalFeatures": 3, "features": [
            {"type": "Feature", "id": "cos2025v1-s2.149463", "geometry_name": "geom",
             "geometry": {"type": "Polygon", "coordinates":
                [[[-25480.0, 60118.43], [-25463.29, 60119.33], [-25424.06, 60076.61], [-25480.0, 60118.43]]]},
             "properties": {"ID": 149463, "cos25v1_n4_c": "5.1.1.6", "cos25v1_n4_l": "Florestas de eucalipto"}},
            {"type": "Feature", "id": "cos2025v1-s2.2",
             "geometry": {"type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [0.0, 0.0]]]},
             "properties": {"ID": 2, "cos25v1_n4_c": "1.5.1.1"}},
            {"type": "Feature", "id": "cos2025v1-s2.3",
             "geometry": {"type": "MultiPolygon", "coordinates":
                [[[[-25000.0, 60000.0], [-24990.0, 60000.0], [-24990.0, 60010.0], [-25000.0, 60000.0]]]]},
             "properties": {"cos25v1_n4_c": "9.1.1.1"}}
        ]})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn an_answer_becomes_land_use_in_the_grid_of_the_map() {
        let features = land_use_of(&answer(), COS_URL, Crs::Utm29).unwrap();
        assert_eq!(features.len(), 2, "{features:?}");
        let forest = &features[0];
        assert_eq!(forest["properties"]["oid"], "PT.COS2025.149463");
        assert_eq!(forest["id"], "PT.COS2025.149463");
        assert_eq!(forest["properties"]["nutzart"], "Wald");
        assert!(forest["properties"].get("bez").is_none());
        let first = &forest["geometry"]["coordinates"][0][0];
        let expected = crate::tm06::from_tm06(Crs::Utm29, -25_480.0, 60_118.43).unwrap();
        assert!((first[0].as_f64().unwrap() - expected.easting).abs() < 1e-6);
        assert!((first[1].as_f64().unwrap() - expected.northing).abs() < 1e-6);
        let river = &features[1];
        assert_eq!(river["properties"]["oid"], "PT.COS2025.3");
        assert_eq!(river["properties"]["nutzart"], "Fließgewässer");
        assert_eq!(river["geometry"]["type"], "MultiPolygon");
        let corner = &river["geometry"]["coordinates"][0][0][1];
        let expected = crate::tm06::from_tm06(Crs::Utm29, -24_990.0, 60_000.0).unwrap();
        assert!((corner[0].as_f64().unwrap() - expected.easting).abs() < 1e-6);
        // A class with a `bez`.
        let grass = json!({"type": "FeatureCollection", "features": [
            {"type": "Feature", "id": "cos2025v1-s2.7",
             "geometry": {"type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [0.0, 10.0], [0.0, 0.0]]]},
             "properties": {"cos25v1_n4_c": "3.1.1.1"}}]});
        let grass = land_use_of(grass.to_string().as_bytes(), COS_URL, Crs::Utm29).unwrap();
        assert_eq!(grass[0]["properties"]["bez"], "Grünland");
    }

    #[test]
    fn an_error_of_the_service_is_an_error_with_its_text() {
        let error = land_use_of(
            b"<?xml version=\"1.0\"?><ServiceExceptionReport><ServiceException>Layer not found</ServiceException></ServiceExceptionReport>",
            COS_URL,
            Crs::Utm29,
        )
        .unwrap_err();
        assert!(error.to_string().contains("Layer not found"), "{error}");
        let error = land_use_of(b"{\"type\":\"Feature\"}", COS_URL, Crs::Utm29).unwrap_err();
        assert!(error.to_string().contains("no features"), "{error}");
    }

    #[test]
    fn the_source_asks_the_box_of_the_area_and_has_no_buildings() {
        use freemapper_adapter_api::alkis::FetchArea;
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::env::AdapterEnv;
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::registry::Registry;
        use freemapper_georef::crs::LatLon;
        let centre = Crs::Utm33.forward(LatLon {
            lat: 40.21,
            lon: -8.42,
        });
        let area = FetchArea::new(
            RegionBox::in_region_crs(BoundingBox {
                min_e: centre.easting,
                min_n: centre.northing,
                max_e: centre.easting + 300.0,
                max_n: centre.northing + 200.0,
            }),
            Crs::Utm29,
        );
        let fetcher = MapFetcher::default();
        let url = request_url(&crate::rasters::area_in_tm06(area.crs, &area.bbox).unwrap());
        fetcher.insert(&url, answer());
        // The fetcher as the engine hands it over: behind the policy of the adapter.
        let portugal = crate::portugal::Portugal::new(&[]);
        let held = freemapper_adapter_api::testing::held(&portugal, &fetcher);
        let source = CosSource;
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let regions = Registry::default();
        let mut progress = |_| {};
        let mut env = AdapterEnv {
            fetcher: &held,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let part = source.land_use(&mut env, &area).unwrap();
        assert_eq!(part.crs, Crs::Utm29);
        assert_eq!(part.features.len(), 2);
        assert_eq!(fetcher.calls.get(), 1);
        let buildings = source.buildings(&mut env, &area).unwrap();
        assert!(buildings.features.is_empty());
        assert_eq!(fetcher.calls.get(), 1);
        // A host the policy before the source does not name is not asked.
        let narrow =
            freemapper_adapter_api::policy::UrlPolicy::new(["geo.dgterritorio.gov.pt"]).unwrap();
        let closed = freemapper_adapter_api::policy::PolicyFetcher::new(&fetcher, &narrow);
        let mut env = env.with_fetcher(&closed);
        assert!(source.land_use(&mut env, &area).is_err());
        assert_eq!(fetcher.calls.get(), 1);
    }
}
