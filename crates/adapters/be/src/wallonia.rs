// SPDX-License-Identifier: AGPL-3.0-or-later

//! What Wallonia publishes through the map services of the SPW (ArcGIS): the orthophoto of the
//! newest campaign (`ORTHO_LAST`) and the building outlines of the PICC (`PICC_VDIFF`, layer 11).
//! The orthophoto is asked in Lambert 72 and warped onto the UTM grid ([`crate::lambert_ortho`]);
//! the buildings come in UTM from the service, which projects them itself. The terrain model is
//! no service: the SPW hands it out in files ([`crate::walloon_terrain`]).

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::wms::ORTHOPHOTO_PIXEL_M;
use serde_json::{Value, json};

use crate::grb::{PAGE, fetch_pages};
use crate::lambert_ortho::fetch_lambert_orthophoto;

/// The map services of the SPW.
const SERVICES: &str = "https://geoservices.wallonie.be/arcgis/rest/services";

/// The newest orthophoto of Wallonia.
pub const ORTHOPHOTO: &str =
    "https://geoservices.wallonie.be/arcgis/rest/services/IMAGERIE/ORTHO_LAST/MapServer";

/// The layer of the building outlines of the PICC.
pub const PICC_BUILDINGS: &str =
    "https://geoservices.wallonie.be/arcgis/rest/services/TOPOGRAPHIE/PICC_VDIFF/MapServer/11";

/// The size in pixels of the orthophoto of `b` (Lambert 72, whole metres) at
/// [`ORTHOPHOTO_PIXEL_M`].
fn orthophoto_size(b: &BoundingBox) -> (u32, u32) {
    (
        ((b.max_e - b.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32,
        ((b.max_n - b.min_n) / ORTHOPHOTO_PIXEL_M).round() as u32,
    )
}

/// The request for the orthophoto in the box `b` (Lambert 72, whole metres) as JPEG. The edge of
/// the answer is the edge of the box.
pub fn orthophoto_url(b: &BoundingBox) -> String {
    let (width, height) = orthophoto_size(b);
    format!(
        "{ORTHOPHOTO}/export?bbox={},{},{},{}&bboxSR=31370&imageSR=31370\
         &size={width},{height}&format=jpg&f=image",
        b.min_e, b.min_n, b.max_e, b.max_n
    )
}

/// The orthophoto of `bbox` (the CRS `crs` of the map) as the JPEG `out` with its world file.
pub fn fetch_orthophoto(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
    root: &Path,
    out: &Path,
) -> Result<(), FetchError> {
    fetch_lambert_orthophoto(fetcher, (bbox, crs), (root, out), ORTHOPHOTO, &|source| {
        (orthophoto_url(source), orthophoto_size(source))
    })
}

/// The request for one page of the building outlines inside `bbox` (in `crs`), as GeoJSON in the
/// same CRS, in a stable order, from object number `start` on.
pub fn building_url(bbox: &BoundingBox, crs: Crs, start: usize) -> String {
    let epsg = crs.epsg();
    format!(
        "{PICC_BUILDINGS}/query?where=1%3D1&geometry={},{},{},{}&geometryType=esriGeometryEnvelope\
         &inSR={epsg}&outSR={epsg}&spatialRel=esriSpatialRelIntersects&outFields=GEOREF_ID,NATUR_DESC\
         &orderByFields=OBJECTID&resultOffset={start}&resultRecordCount={PAGE}&f=geojson",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// Every building outline of the PICC inside `bbox`, page by page.
pub fn fetch_buildings(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    fetch_pages(fetcher, PICC_BUILDINGS, &|start| {
        building_url(bbox, crs, start)
    })
}

/// The function a building of the PICC has, from its nature, in the words the engine knows.
fn function(nature: &str) -> &'static str {
    match nature {
        "Habitation" => "Wohngebäude",
        "Administration"
        | "Maison communale"
        | "Police"
        | "Pompier"
        | "Poste"
        | "Prison"
        | "Hôpital"
        | "Maison de repos"
        | "Musée"
        | "Lieu de culte"
        | "Funérarium"
        | "Gare"
        | "Bus - gare"
        | "Scolaire"
        | "Scolaire fondamental"
        | "Scolaire secondaire"
        | "Scolaire supérieur" => "Gebäude für öffentliche Zwecke",
        "Culture, sport ou loisir" => "Gebäude zur Freizeitgestaltung",
        "Commerce ou service" | "Station service" => "Handels- und Dienstleistungsgebäude",
        "Industriel" | "Station d'épuration" | "Château d'eau" => "Industriegebäude",
        _ => "Sonstiges Gebäude",
    }
}

/// The buildings of the PICC as the engine reads them. An outline without a shape or a number is
/// left out.
pub fn buildings(features: &[Value], crs: Crs) -> freemapper_adapter_api::alkis::AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let p = f.get("properties")?;
            let id = p
                .get("GEOREF_ID")?
                .as_str()?
                .rsplit('.')
                .next()?
                .to_lowercase();
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("picc-{id}");
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": geometry,
                "properties": {
                    "oid": oid,
                    "gebnutzbez": "Gebäude",
                    "funktion": function(p.get("NATUR_DESC").and_then(Value::as_str).unwrap_or("")),
                },
            }))
        })
        .collect();
    freemapper_adapter_api::alkis::AlkisPart { features, crs }
}

/// The services of the SPW as the log names them.
pub const SERVICE_LABEL: &str = SERVICES;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_orthophoto_request_names_the_box_in_lambert_72_and_the_size() {
        let b = BoundingBox {
            min_e: 190_000.0,
            min_n: 124_000.0,
            max_e: 190_206.0,
            max_n: 124_206.0,
        };
        assert_eq!(
            orthophoto_url(&b),
            "https://geoservices.wallonie.be/arcgis/rest/services/IMAGERIE/ORTHO_LAST/MapServer/export\
             ?bbox=190000,124000,190206,124206&bboxSR=31370&imageSR=31370&size=1030,1030\
             &format=jpg&f=image"
        );
    }

    #[test]
    fn the_building_request_names_the_layer_the_box_the_crs_and_a_stable_order() {
        let b = BoundingBox {
            min_e: 632_600.0,
            min_n: 5_592_200.0,
            max_e: 632_700.0,
            max_n: 5_592_300.0,
        };
        assert_eq!(
            building_url(&b, Crs::Utm31, 1000),
            "https://geoservices.wallonie.be/arcgis/rest/services/TOPOGRAPHIE/PICC_VDIFF/MapServer/11/query\
             ?where=1%3D1&geometry=632600,5592200,632700,5592300&geometryType=esriGeometryEnvelope\
             &inSR=25831&outSR=25831&spatialRel=esriSpatialRelIntersects&outFields=GEOREF_ID,NATUR_DESC\
             &orderByFields=OBJECTID&resultOffset=1000&resultRecordCount=1000&f=geojson"
        );
    }

    #[test]
    fn a_building_takes_its_function_from_its_nature_and_its_number_from_the_georef_id() {
        let shape = json!({"type": "Polygon", "coordinates": []});
        let feature = |id: Option<&str>, nature: &str, shape: &Value| {
            json!({"type": "Feature", "geometry": shape,
                   "properties": {"GEOREF_ID": id, "NATUR_DESC": nature}})
        };
        let part = buildings(
            &[
                feature(Some("BE.WL.GEOREF.E4128758-6233"), "Habitation", &shape),
                feature(Some("BE.WL.GEOREF.AAAA"), "Scolaire fondamental", &shape),
                feature(Some("BE.WL.GEOREF.BBBB"), "Annexe", &shape),
                feature(Some("BE.WL.GEOREF.CCCC"), "Habitation", &Value::Null),
                feature(None, "Habitation", &shape),
            ],
            Crs::Utm31,
        );
        let seen: Vec<(&str, &str)> = part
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
            seen,
            [
                ("picc-e4128758-6233", "Wohngebäude"),
                ("picc-aaaa", "Gebäude für öffentliche Zwecke"),
                ("picc-bbbb", "Sonstiges Gebäude"),
            ]
        );
    }

    fn utm_box() -> BoundingBox {
        let c = crate::rasters::utm31(50.467, 4.867);
        BoundingBox {
            min_e: c.0.floor(),
            min_n: c.1.floor(),
            max_e: c.0.floor() + 100.0,
            max_n: c.1.floor() + 100.0,
        }
    }

    #[test]
    fn the_building_pages_are_read_from_the_service() {
        let fetcher = freemapper_adapter_api::testing::MapFetcher::default();
        let page = json!({"type": "FeatureCollection", "features": [
            {"type": "Feature", "geometry": null, "properties": {"GEOREF_ID": "a"}},
        ]});
        fetcher.insert(
            &building_url(&utm_box(), Crs::Utm31, 0),
            page.to_string().into_bytes(),
        );
        let found = fetch_buildings(&fetcher, &utm_box(), Crs::Utm31).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["properties"]["GEOREF_ID"], "a");
    }

    #[test]
    fn the_natures_of_the_picc_map_to_the_functions_the_engine_knows() {
        for (nature, function_of) in [
            ("Habitation", "Wohngebäude"),
            ("Maison communale", "Gebäude für öffentliche Zwecke"),
            ("Culture, sport ou loisir", "Gebäude zur Freizeitgestaltung"),
            ("Station service", "Handels- und Dienstleistungsgebäude"),
            ("Château d'eau", "Industriegebäude"),
            ("Annexe", "Sonstiges Gebäude"),
        ] {
            assert_eq!(function(nature), function_of, "{nature}");
        }
    }
}
