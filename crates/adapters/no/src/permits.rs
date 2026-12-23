// SPDX-License-Identifier: AGPL-3.0-or-later

//! The source of the permit notes of Norway (ADR 0275): the nature protection areas
//! (naturvernområder) of the Miljødirektoratet, an ArcGIS MapServer that needs no key and answers
//! GeoJSON. The data come under the Norwegian licence for public data (NLOD 2.0).
//!
//! The counties (fylker) and municipalities (kommuner) come from the WFS of Kartverket
//! `wfs.administrative_enheter` (CC BY 4.0), which answers GML only. It is asked by a box in
//! EPSG:25833, where a WFS 2.0 box is easting first, and its areas are turned back into WGS 84.
//!
//! The monuments of the Riksantikvaren (Askeladden) are not read: the terms of the data ask for
//! the written permission of the agency before they are passed on, and the notes are passed on.
//! The notes carry a hint on the monuments instead, as the notes of Austria do.
//!
//! A box is asked as `geometry=minLon,minLat,maxLon,maxLat` with `inSR=4326` and `f=geojson`; the
//! answer holds at most 2000 features, far more than a map area holds.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    ProtectedObjectKind, Wording,
};
use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};
use freemapper_sources::geojson_wfs::{GeoJsonWfs, ProjectedBox, get_projected_features};
use geo_types::{Coord, Geometry, Rect};
use serde_json::{Value, json};

/// The credit line of the protection areas, as the catalogue asks: "Miljødirektoratet" as the
/// reference, under NLOD 2.0.
pub const CREDIT: &str = "Kilde: Miljødirektoratet (NLOD 2.0)";

/// The layer `naturvern_omrade` of the MapServer `vern`.
pub(crate) const PROTECTED_AREAS: &str =
    "https://kart.miljodirektoratet.no/arcgis/rest/services/vern/MapServer/0/query";

/// The credit line of the counties and municipalities: Kartverket, under CC BY 4.0.
pub const CREDIT_UNITS: &str = "Kilde: Kartverket (CC BY 4.0)";

/// The WFS of the administrative units: GML 3.2 only, asked by a box in a projected CRS.
const UNITS_WFS: GeoJsonWfs = GeoJsonWfs {
    base: "https://wfs.geonorge.no/skwms1/wfs.administrative_enheter",
    output_format: "application%2Fgml%2Bxml%3B%20version%3D3.2",
    bbox_crs_suffix: true,
};

/// The CRS the units are asked and answered in.
const UNITS_CRS: Crs = Crs::Utm33;

/// The layers of the units: the key of the layer, the type name, the property of the name and
/// the property of the number.
const UNIT_LAYERS: [(&str, &str, &str, &str); 2] = [
    ("fylker", "app:Fylke", "fylkesnavn", "fylkesnummer"),
    ("kommuner", "app:Kommune", "kommunenavn", "kommunenummer"),
];

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The sources of Norway.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(Protection {
            info: PermitSourceInfo {
                key: "md-naturvern",
                label: Wording {
                    en: "Miljødirektoratet (nature protection areas)",
                    de: "Miljødirektoratet (Naturschutzgebiete)",
                },
                what: Wording {
                    en: "protected areas (national parks, nature reserves, landscape protection areas \
                     and other protections under the Nature Diversity Act)",
                    de: "Schutzgebiete (Nationalparks, Naturreservate, Landschaftsschutzgebiete und \
                     andere Schutzformen des Naturmangfoldgesetzes)",
                },
                credit: CREDIT,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the areas that are only proposed, the cultural heritage (the monuments of \
                     the Riksantikvaren are not read) and the owners of \
                     forest are not in this source",
                    de: "die nur vorgeschlagenen Gebiete, das Kulturerbe (die Denkmäler der \
                     Riksantikvaren werden nicht gelesen) und die Eigentümer des \
                     Waldes stehen nicht in dieser Quelle",
                }),
                layers: &["areas"],
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
        }),
        Box::new(Units {
            info: PermitSourceInfo {
                key: "kartverket-administrative-enheter",
                label: Wording {
                    en: "Kartverket (administrative units)",
                    de: "Kartverket (Verwaltungseinheiten)",
                },
                what: Wording {
                    en: "counties and municipalities",
                    de: "Fylker und Kommunen",
                },
                credit: CREDIT_UNITS,
                note: None,
                sampled: false,
                gaps: None,
                layers: &["fylker", "kommuner"],
                sections: &[PermitSection::AdminUnits],
                offices: None,
            },
        }),
    ]
}

/// The URL of the protection areas inside `bbox` (WGS 84, longitude first).
fn box_url(bbox: &Rect<f64>) -> String {
    format!(
        "{PROTECTED_AREAS}?where=1%3D1&geometry={:.6},{:.6},{:.6},{:.6}\
         &geometryType=esriGeometryEnvelope&inSR=4326&outSR=4326&spatialRel=esriSpatialRelIntersects\
         &outFields=navn,verneformAggregert&returnGeometry=true&f=geojson",
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y,
    )
}

/// The features of one answer. The service answers an error as JSON with an `error` member.
fn read_page(url: &str, bytes: &[u8]) -> Result<Vec<Value>, FetchError> {
    let wrong = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut value: Value = serde_json::from_slice(bytes).map_err(|e| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
            200,
        );
        wrong(format!("the answer is not GeoJSON ({e}): {start}"))
    })?;
    if let Some(error) = value.get("error") {
        return Err(wrong(format!(
            "the service answered an error: {}",
            one_line(&error.to_string(), 200)
        )));
    }
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => Err(wrong("the answer is not a FeatureCollection".to_string())),
    }
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank.
fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// A feature cut down to its shape, its name and its form of protection; a feature without a
/// shape is dropped.
fn slim(feature: Value) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    for key in ["navn", "verneformAggregert"] {
        if let Some(value) = property(&feature, key) {
            kept.insert(key.to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The form of protection as it reads in a name: the five forms that carry a plain word, none for
/// the other fredninger.
fn form(aggregated: &str) -> Option<&'static str> {
    match aggregated {
        "naturreservat" => Some("naturreservat"),
        "landskapsvernområde" => Some("landskapsvernområde"),
        "nasjonalpark" => Some("nasjonalpark"),
        "marintVerneområde" => Some("marint verneområde"),
        _ => None,
    }
}

/// The name of an area as the notes list it: its name and, in brackets, its form of protection.
fn name_of(feature: &Value) -> Option<String> {
    let name = property(feature, "navn")?;
    Some(
        match property(feature, "verneformAggregert")
            .as_deref()
            .and_then(form)
        {
            Some(form) => format!("{name} ({form})"),
            None => name,
        },
    )
}

/// The protection areas of the Miljødirektoratet.
struct Protection {
    info: PermitSourceInfo,
}

impl PermitSource for Protection {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::No)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let url = box_url(bbox);
        let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
            read_page(&url, bytes)
        })?;
        Ok(vec![features.into_iter().filter_map(slim).collect()])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "areas" {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind: ProtectedObjectKind::ProtectedAreaNo,
                        name: name_of(feature),
                        citation: None,
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The counties and municipalities of Kartverket.
struct Units {
    info: PermitSourceInfo,
}

/// The box in [`UNITS_CRS`] around `bbox` (WGS 84, x = longitude): the corners projected, their
/// smallest and largest values.
fn projected_box(bbox: &Rect<f64>) -> ProjectedBox {
    let corners = [
        (bbox.min().y, bbox.min().x),
        (bbox.min().y, bbox.max().x),
        (bbox.max().y, bbox.min().x),
        (bbox.max().y, bbox.max().x),
    ]
    .map(|(lat, lon)| UNITS_CRS.forward(LatLon { lat, lon }));
    let fold = |f: fn(f64, f64) -> f64, start: f64, get: fn(&ProjectedPoint) -> f64| {
        corners.iter().map(get).fold(start, f)
    };
    ProjectedBox {
        epsg: UNITS_CRS.epsg(),
        min_x: fold(f64::min, f64::INFINITY, |p| p.easting),
        min_y: fold(f64::min, f64::INFINITY, |p| p.northing),
        max_x: fold(f64::max, f64::NEG_INFINITY, |p| p.easting),
        max_y: fold(f64::max, f64::NEG_INFINITY, |p| p.northing),
    }
}

/// A unit cut down to its name, its number and its shape in WGS 84, longitude first; `None` when
/// it has no shape or a position cannot be turned.
fn slim_unit(feature: &Value, name: &str, number: &str) -> Option<Value> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    let mut shape = Geometry::<f64>::try_from(geometry).ok()?;
    let turn = |c: Coord<f64>| {
        UNITS_CRS
            .inverse(ProjectedPoint {
                easting: c.x,
                northing: c.y,
            })
            .map(|p| Coord { x: p.lon, y: p.lat })
    };
    if geo::CoordsIter::coords_iter(&shape).any(|c| turn(c).is_none()) {
        return None;
    }
    geo::MapCoordsInPlace::map_coords_in_place(&mut shape, |c| turn(c).unwrap_or(c));
    let mut kept = serde_json::Map::new();
    for key in [name, number] {
        if let Some(value) = property(feature, key) {
            kept.insert(key.to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": geojson::Geometry::new(geojson::GeometryValue::from(&shape)),
        "properties": kept,
    }))
}

impl PermitSource for Units {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::No)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let projected = projected_box(bbox);
        UNIT_LAYERS
            .iter()
            .map(|(_, type_name, name, number)| {
                let features =
                    get_projected_features(fetcher, &UNITS_WFS, type_name, &projected, true, part)?;
                Ok(features
                    .iter()
                    .filter_map(|f| slim_unit(f, name, number))
                    .collect())
            })
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let Some((_, _, name, number)) = UNIT_LAYERS.iter().find(|(key, ..)| *key == layer) else {
            return Vec::new();
        };
        let level = if layer == "fylker" {
            AdminUnitLevel::Region
        } else {
            AdminUnitLevel::Municipality
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::AdminUnit {
                        level,
                        name: property(feature, name)?,
                        code: property(feature, number).unwrap_or_default(),
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::permits::plain_key;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;

    use super::*;

    fn rect() -> Rect<f64> {
        Rect::new(
            coord! { x: 10.690, y: 59.920 },
            coord! { x: 10.720, y: 59.940 },
        )
    }

    fn feature(properties: Value) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[10.69, 59.92], [10.72, 59.92], [10.72, 59.94], [10.69, 59.94], [10.69, 59.92]]]},
            "properties": properties,
        })
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features})).unwrap()
    }

    #[test]
    fn the_source_has_a_plain_key_a_credit_and_the_country() {
        let sources = sources();
        assert_eq!(sources.len(), 2);
        for source in &sources {
            let info = source.info();
            assert!(plain_key(info.key) && info.layers.iter().all(|l| plain_key(l)));
            assert_eq!(source.country(), Some(Country::No));
        }
        let info = sources[0].info();
        assert_eq!(info.credit, "Kilde: Miljødirektoratet (NLOD 2.0)");
        assert!(info.gaps.is_some());
        assert_eq!(info.layers, &["areas"]);
        assert_eq!(info.sections, &[PermitSection::ProtectedObjects]);
        let info = sources[1].info();
        assert_eq!(info.credit, "Kilde: Kartverket (CC BY 4.0)");
        assert_eq!(info.layers, &["fylker", "kommuner"]);
        assert_eq!(info.sections, &[PermitSection::AdminUnits]);
    }

    #[test]
    fn a_box_goes_longitude_first_in_wgs_84_and_asks_for_geojson() {
        let url = box_url(&rect());
        assert!(url.starts_with(PROTECTED_AREAS), "{url}");
        assert!(
            url.contains("geometry=10.690000,59.920000,10.720000,59.940000&"),
            "{url}"
        );
        for part in [
            "inSR=4326",
            "outSR=4326",
            "geometryType=esriGeometryEnvelope",
            "spatialRel=esriSpatialRelIntersects",
            "outFields=navn,verneformAggregert",
            "f=geojson",
        ] {
            assert!(url.contains(part), "{part}: {url}");
        }
    }

    #[test]
    fn the_host_of_the_service_is_named_by_the_adapter() {
        assert!(PROTECTED_AREAS.starts_with("https://kart.miljodirektoratet.no/"));
        assert!(crate::norway::HOSTS.contains(&"kart.miljodirektoratet.no"));
        assert!(UNITS_WFS.base.starts_with("https://wfs.geonorge.no/"));
        assert!(crate::norway::HOSTS.contains(&"wfs.geonorge.no"));
    }

    /// The answer of the WFS for one unit, as it comes: a square of 15 km around Oslo in
    /// EPSG:25833, the names nested as the service writes them.
    fn unit_gml(kind: &str, fields: &str) -> Vec<u8> {
        format!(
            r#"<?xml version='1.0' encoding='UTF-8'?>
<wfs:FeatureCollection xmlns:wfs="http://www.opengis.net/wfs/2.0" xmlns:gml="http://www.opengis.net/gml/3.2" numberMatched="unknown" numberReturned="0">
  <wfs:member>
    <app:{kind} xmlns:app="https://skjema.geonorge.no/SOSI/produktspesifikasjon/AdmEnheter/20240101" gml:id="x.1">
      <app:identifikasjon><app:Identifikasjon><app:lokalId>abc</app:lokalId></app:Identifikasjon></app:identifikasjon>
      <app:område>
        <gml:Polygon gml:id="x.1_OMRADE" srsName="urn:ogc:def:crs:EPSG::25833">
          <gml:exterior><gml:LinearRing>
            <gml:posList>255000 6648000 270000 6648000 270000 6663000 255000 6663000 255000 6648000</gml:posList>
          </gml:LinearRing></gml:exterior>
        </gml:Polygon>
      </app:område>
      <app:administrativEnhetNavn><app:AdministrativEnhetNavn><app:navn>Wrong</app:navn></app:AdministrativEnhetNavn></app:administrativEnhetNavn>
      {fields}
    </app:{kind}>
  </wfs:member>
</wfs:FeatureCollection>"#
        )
        .into_bytes()
    }

    #[test]
    fn a_county_and_a_municipality_are_read_from_gml_and_turned_into_wgs_84() {
        let fetcher = MapFetcher::default();
        let base = "https://wfs.geonorge.no/skwms1/wfs.administrative_enheter?service=WFS";
        fetcher.insert_prefix(
            &format!("{base}&version=2.0.0&request=GetFeature&outputFormat=application%2Fgml%2Bxml%3B%20version%3D3.2&srsName=urn:ogc:def:crs:EPSG::25833&typeNames=app:Fylke"),
            unit_gml(
                "Fylke",
                "<app:fylkesnummer>03</app:fylkesnummer><app:fylkesnavn>Oslo</app:fylkesnavn>",
            ),
        );
        fetcher.insert_prefix(
            &format!("{base}&version=2.0.0&request=GetFeature&outputFormat=application%2Fgml%2Bxml%3B%20version%3D3.2&srsName=urn:ogc:def:crs:EPSG::25833&typeNames=app:Kommune"),
            unit_gml(
                "Kommune",
                "<app:kommunenummer>0301</app:kommunenummer><app:kommunenavn>Oslo</app:kommunenavn>",
            ),
        );
        let dir = tempfile::tempdir().unwrap();
        let source = &sources()[1];
        let layers = source
            .fetch(&fetcher, &rect(), &dir.path().join("part"))
            .unwrap();
        assert_eq!(layers.len(), 2);
        // The service is asked in EPSG:25833, so the box is easting first.
        let asked = fetcher.log.borrow().clone();
        assert!(asked.iter().all(|u| u.contains("bbox=2")), "{asked:?}");
        // The nested name of the unit is not the one the notes read.
        assert_eq!(layers[1][0]["properties"]["kommunenavn"], "Oslo");
        assert_eq!(layers[1][0]["properties"].as_object().unwrap().len(), 2);
        // Longitude first in WGS 84, around Oslo.
        let first = &layers[1][0]["geometry"]["coordinates"][0][0][0];
        let (lon, lat) = (first[0].as_f64().unwrap(), first[1].as_f64().unwrap());
        assert!(
            (10.0..11.5).contains(&lon) && (59.5..60.5).contains(&lat),
            "{lon} {lat}"
        );

        let county = source.findings("fylker", &layers[0]);
        assert!(matches!(
            &county[0].kind,
            FindingKind::AdminUnit { level: AdminUnitLevel::Region, name, code }
                if name == "Oslo" && code == "03"
        ));
        let town = source.findings("kommuner", &layers[1]);
        assert!(matches!(
            &town[0].kind,
            FindingKind::AdminUnit { level: AdminUnitLevel::Municipality, name, code }
                if name == "Oslo" && code == "0301"
        ));
        assert!(source.findings("other", &layers[1]).is_empty());
    }

    #[test]
    fn a_unit_without_a_name_or_a_shape_is_left_out() {
        let nameless = slim_unit(&feature(json!({})), "kommunenavn", "kommunenummer");
        // A shape in metres that cannot be turned is dropped; one without a shape too.
        assert!(slim_unit(&json!({"properties": {}}), "kommunenavn", "kommunenummer").is_none());
        let kept = nameless.map(|f| sources()[1].findings("kommuner", &[f]));
        assert!(kept.is_none_or(|found| found.is_empty()));
    }

    #[test]
    fn an_area_is_a_protected_object_named_with_its_form() {
        let source = &sources()[0];
        let kept = slim(feature(json!({
            "navn": " Maridalen ", "verneformAggregert": "landskapsvernområde", "kommune": "Oslo",
        })))
        .unwrap();
        assert_eq!(
            kept["properties"],
            json!({"navn": "Maridalen", "verneformAggregert": "landskapsvernområde"})
        );
        let found = source.findings("areas", std::slice::from_ref(&kept));
        assert_eq!(found.len(), 1);
        assert!(matches!(
            &found[0].kind,
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::ProtectedAreaNo,
                name: Some(name),
                citation: None,
            } if name == "Maridalen (landskapsvernområde)"
        ));
        assert!(source.findings("other", &[kept]).is_empty());
    }

    #[test]
    fn the_forms_with_a_plain_word_are_named_and_the_others_are_not() {
        let name = |form: &str| name_of(&feature(json!({"navn": "X", "verneformAggregert": form})));
        assert_eq!(name("naturreservat").as_deref(), Some("X (naturreservat)"));
        assert_eq!(name("nasjonalpark").as_deref(), Some("X (nasjonalpark)"));
        assert_eq!(
            name("marintVerneområde").as_deref(),
            Some("X (marint verneområde)")
        );
        assert_eq!(name("annenFredning").as_deref(), Some("X"));
        // An area without a name is still an area.
        let found = sources()[0].findings("areas", &[feature(json!({}))]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::ProtectedObject { name: None, .. }
        ));
    }

    #[test]
    fn the_answer_is_read_and_an_error_or_a_page_is_refused() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &box_url(&rect()),
            collection(vec![
                feature(json!({"navn": "A"})),
                json!({"type": "Feature", "geometry": null, "properties": {"navn": "no shape"}}),
            ]),
        );
        let dir = tempfile::tempdir().unwrap();
        let layers = sources()[0]
            .fetch(&fetcher, &rect(), &dir.path().join("part"))
            .unwrap();
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].len(), 1, "a feature without a shape is dropped");
        assert_eq!(layers[0][0]["properties"]["navn"], "A");
        assert_eq!(layers[0][0]["geometry"]["type"], "Polygon");

        let error = read_page(
            "u",
            br#"{"error":{"code":400,"message":"Invalid geometry"}}"#,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("Invalid geometry"), "{error}");
        assert!(read_page("u", b"<html>proxy</html>").is_err());
        assert!(read_page("u", br#"{"type":"x"}"#).is_err());
    }
}
