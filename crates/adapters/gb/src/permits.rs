// SPDX-License-Identifier: AGPL-3.0-or-later

//! Local authorities, protected sites and historic designations in Great Britain.

use std::path::Path;
use std::sync::Arc;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    ProtectedObjectKind, Wording,
};
use geo::Intersects;
use geo_types::{Coord, Geometry, MultiPolygon, Rect};
use geojson::FeatureCollection;
use serde_json::Value;

pub(crate) struct Councils {
    pub endpoint: String,
}

const INFO: PermitSourceInfo = PermitSourceInfo {
    key: "ons",
    label: Wording {
        en: "Office for National Statistics",
        de: "Office for National Statistics",
    },
    what: Wording {
        en: "local authority districts (May 2026)",
        de: "örtliche Verwaltungsbezirke (Mai 2026)",
    },
    credit: "Source: Office for National Statistics licensed under the Open Government Licence v.3.0. Contains OS data © Crown copyright and database right 2026.",
    note: None,
    sampled: false,
    gaps: None,
    layers: &["councils"],
    sections: &[PermitSection::AdminUnits],
    offices: None,
};

impl PermitSource for Councils {
    fn info(&self) -> &PermitSourceInfo {
        &INFO
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Gb)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let url = arcgis_query(&self.endpoint, bbox, "LAD26CD,LAD26NM,LAD26NMW");
        features(fetcher, &url, part).map(|features| vec![features])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "councils" {
            return Vec::new();
        }
        features.iter().filter_map(council).collect()
    }
}

fn council(feature: &Value) -> Option<PermitFinding> {
    let code = feature["properties"]["LAD26CD"].as_str()?.trim();
    if !code.starts_with(['E', 'S', 'W']) {
        return None;
    }
    let name = feature["properties"]["LAD26NM"].as_str()?.trim();
    if name.is_empty() {
        return None;
    }
    let welsh = feature["properties"]["LAD26NMW"]
        .as_str()
        .unwrap_or_default()
        .trim();
    let name = if welsh.is_empty() || welsh == name {
        name.to_owned()
    } else {
        format!("{name} / {welsh}")
    };
    Some(PermitFinding {
        kind: FindingKind::AdminUnit {
            level: AdminUnitLevel::AuthorityDistrict,
            name,
            code: code.to_owned(),
        },
        geometry: polygon_geometry(feature)?,
    })
}

#[derive(serde::Deserialize)]
pub(crate) struct PermitConfig {
    ons_councils_arcgis: String,
    england_sssi: String,
    wales_sssi: String,
    scotland_sssi: String,
    england_scheduled: String,
    wales_scheduled: String,
    scotland_scheduled: String,
    england_listed: String,
    wales_listed: String,
    scotland_listed: String,
}

impl PermitConfig {
    pub fn sources(self, boundaries: &FeatureCollection) -> Vec<Box<dyn PermitSource>> {
        let boundary = |name| {
            let feature = boundaries
                .features
                .iter()
                .find(|f| f.property("name").and_then(Value::as_str) == Some(name))
                .expect("embedded GB country");
            Arc::new(
                MultiPolygon::try_from(&feature.geometry.as_ref().expect("country geometry").value)
                    .expect("country multipolygon"),
            )
        };
        let england = boundary("England");
        let wales = boundary("Wales");
        let scotland = boundary("Scotland");
        vec![
            Box::new(Councils {
                endpoint: self.ons_councils_arcgis,
            }),
            Box::new(Designations::new(
                &ENGLAND_SSSI,
                &england,
                Service::ArcGis(self.england_sssi),
                Designation::Sssi("NAME"),
            )),
            Box::new(Designations::new(
                &WALES_SSSI,
                &wales,
                Service::Wfs(self.wales_sssi, "inspire-nrw:NRW_SSSI"),
                Designation::Sssi("sssi_name"),
            )),
            Box::new(Designations::new(
                &SCOTLAND_SSSI,
                &scotland,
                Service::ArcGis(self.scotland_sssi),
                Designation::Sssi("NAME"),
            )),
            Box::new(Designations::new(
                &ENGLAND_SCHEDULED,
                &england,
                Service::ArcGis(self.england_scheduled),
                Designation::Scheduled("hyperlink"),
            )),
            Box::new(Designations::new(
                &WALES_SCHEDULED,
                &wales,
                Service::Wfs(self.wales_scheduled, "inspire-wg:Cadw_SAM"),
                Designation::Scheduled("Report"),
            )),
            Box::new(Designations::new(
                &SCOTLAND_SCHEDULED,
                &scotland,
                Service::ArcGis(self.scotland_scheduled),
                Designation::Scheduled("LINK"),
            )),
            Box::new(Designations::new(
                &ENGLAND_LISTED,
                &england,
                Service::ArcGis(self.england_listed),
                Designation::Listed("hyperlink"),
            )),
            Box::new(Designations::new(
                &WALES_LISTED,
                &wales,
                Service::Wfs(self.wales_listed, "inspire-wg:Cadw_ListedBuildings"),
                Designation::Listed("Report"),
            )),
            Box::new(Designations::new(
                &SCOTLAND_LISTED,
                &scotland,
                Service::ArcGis(self.scotland_listed),
                Designation::Listed("LINK"),
            )),
        ]
    }
}

enum Service {
    ArcGis(String),
    Wfs(String, &'static str),
}

enum Designation {
    Sssi(&'static str),
    Scheduled(&'static str),
    Listed(&'static str),
}

struct Designations {
    info: &'static PermitSourceInfo,
    boundary: Arc<MultiPolygon<f64>>,
    service: Service,
    designation: Designation,
}

impl Designations {
    fn new(
        info: &'static PermitSourceInfo,
        boundary: &Arc<MultiPolygon<f64>>,
        service: Service,
        designation: Designation,
    ) -> Self {
        Self {
            info,
            boundary: Arc::clone(boundary),
            service,
            designation,
        }
    }

    fn finding(&self, feature: &Value) -> Option<PermitFinding> {
        let (kind, geometry) = match self.designation {
            Designation::Sssi(field) => (
                FindingKind::ProtectedObject {
                    kind: ProtectedObjectKind::SiteOfSpecialScientificInterest,
                    name: property(feature, field),
                    citation: None,
                },
                polygon_geometry(feature)?,
            ),
            Designation::Scheduled(field) => (
                FindingKind::Monument {
                    kind: "Scheduled monument".into(),
                    link: property(feature, field),
                },
                polygon_geometry(feature)?,
            ),
            Designation::Listed(field) => {
                let position = geometry(feature)?;
                if !matches!(position, Geometry::Point(_) | Geometry::MultiPoint(_)) {
                    return None;
                }
                (
                    FindingKind::Monument {
                        kind: "Listed building".into(),
                        link: property(feature, field),
                    },
                    position,
                )
            }
        };
        Some(PermitFinding { kind, geometry })
    }
}

impl PermitSource for Designations {
    fn info(&self) -> &PermitSourceInfo {
        self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Gb)
    }

    fn applies_to(&self, bbox: &Rect<f64>) -> bool {
        // The embedded Natural Earth outlines are approximate. Query both agencies near a border.
        let margin = Coord { x: 0.05, y: 0.05 };
        self.boundary
            .intersects(&Rect::new(bbox.min() - margin, bbox.max() + margin))
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let url = match &self.service {
            Service::ArcGis(endpoint) => {
                let (Designation::Sssi(field)
                | Designation::Scheduled(field)
                | Designation::Listed(field)) = self.designation;
                arcgis_query(endpoint, bbox, field)
            }
            Service::Wfs(endpoint, layer) => format!(
                "{endpoint}?service=WFS&version=2.0.0&request=GetFeature&typeNames={layer}\
                 &bbox={},urn:ogc:def:crs:OGC::CRS84&srsName=EPSG:4326&outputFormat=application/json",
                coordinates(bbox),
            ),
        };
        features(fetcher, &url, part).map(|features| vec![features])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if self.info.layers.contains(&layer) {
            features
                .iter()
                .filter_map(|feature| self.finding(feature))
                .collect()
        } else {
            Vec::new()
        }
    }
}

fn property(feature: &Value, field: &str) -> Option<String> {
    let value = feature["properties"][field].as_str()?.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn geometry(feature: &Value) -> Option<Geometry<f64>> {
    let shape: geojson::Geometry = serde_json::from_value(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(shape).ok()
}

fn polygon_geometry(feature: &Value) -> Option<Geometry<f64>> {
    let geometry = geometry(feature)?;
    matches!(geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_)).then_some(geometry)
}

fn coordinates(bbox: &Rect<f64>) -> String {
    format!(
        "{:.6},{:.6},{:.6},{:.6}",
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y
    )
}

fn arcgis_query(endpoint: &str, bbox: &Rect<f64>, fields: &str) -> String {
    format!(
        "{endpoint}/query?where=1%3D1&geometry={}\
         &geometryType=esriGeometryEnvelope&inSR=4326&spatialRel=esriSpatialRelIntersects\
         &outFields={fields}&returnGeometry=true&outSR=4326&geometryPrecision=6&f=geojson",
        coordinates(bbox),
    )
}

fn features(fetcher: &dyn Fetcher, url: &str, part: &Path) -> Result<Vec<Value>, FetchError> {
    get_limited_with_retries(fetcher, url, part, 64 << 20, |bytes| {
        let problem = |message: String| FetchError::Http {
            url: url.to_owned(),
            message,
        };
        let mut answer: Value = serde_json::from_slice(bytes)
            .map_err(|error| problem(format!("invalid GeoJSON: {error}")))?;
        if let Some(error) = answer.get("error") {
            return Err(problem(format!(
                "the service answered with an error: {error}"
            )));
        }
        let truncated = [
            &answer["exceededTransferLimit"],
            &answer["properties"]["exceededTransferLimit"],
        ]
        .iter()
        .any(|value| value.as_bool() == Some(true));
        let matched = answer["numberMatched"].as_u64();
        match answer.get_mut("features").map(Value::take) {
            Some(Value::Array(features)) if answer["type"] == "FeatureCollection" => {
                if truncated || matched.is_some_and(|count| count > features.len() as u64) {
                    Err(problem(
                        "the service truncated the requested features".into(),
                    ))
                } else {
                    Ok(features)
                }
            }
            _ => Err(problem(
                "the answer is not a GeoJSON FeatureCollection".into(),
            )),
        }
    })
}

const ENGLAND_SSSI: PermitSourceInfo = sssi_info(
    "natural-england-sssi",
    "Natural England",
    "© Natural England copyright. Contains Ordnance Survey data © Crown copyright and database right 2026. Open Government Licence.",
);
const WALES_SSSI: PermitSourceInfo = sssi_info(
    "nrw-sssi",
    "Natural Resources Wales",
    "Contains Natural Resources Wales information © Natural Resources Wales and Database Right. All rights Reserved. Contains Ordnance Survey Data. Ordnance Survey Licence number AC0000849444. Crown Copyright and Database Right.",
);
const SCOTLAND_SSSI: PermitSourceInfo = sssi_info(
    "naturescot-sssi",
    "NatureScot",
    "© SNH, Contains Ordnance Survey data © Crown copyright and database right (2023). Open Government Licence v3.0.",
);
const HISTORIC_ENGLAND_CREDIT: &str = "© Crown Copyright 2026. Contains Ordnance Survey data © Crown copyright and database right 2026. Released under OGL.";
const CADW_CREDIT: &str = include_str!("../data/cadw-credit.txt");
const HES_CREDIT: &str = "Contains Historic Environment Scotland and Ordnance Survey data © Historic Environment Scotland - Scottish Charity No. SC045925 © Crown copyright and database right 2026.";

const ENGLAND_SCHEDULED: PermitSourceInfo = scheduled_info(
    "historic-england-scheduled",
    "Historic England",
    HISTORIC_ENGLAND_CREDIT,
);
const WALES_SCHEDULED: PermitSourceInfo = scheduled_info("cadw-scheduled", "Cadw", CADW_CREDIT);
const SCOTLAND_SCHEDULED: PermitSourceInfo =
    scheduled_info("hes-scheduled", "Historic Environment Scotland", HES_CREDIT);

const ENGLAND_LISTED: PermitSourceInfo = listed_info(
    "historic-england-listed",
    "Historic England",
    HISTORIC_ENGLAND_CREDIT,
);
const WALES_LISTED: PermitSourceInfo = listed_info("cadw-listed", "Cadw", CADW_CREDIT);
const SCOTLAND_LISTED: PermitSourceInfo =
    listed_info("hes-listed", "Historic Environment Scotland", HES_CREDIT);

const fn sssi_info(
    key: &'static str,
    publisher: &'static str,
    credit: &'static str,
) -> PermitSourceInfo {
    PermitSourceInfo {
        key,
        label: Wording {
            en: publisher,
            de: publisher,
        },
        what: Wording {
            en: "Sites of Special Scientific Interest",
            de: "Gebiete von besonderem wissenschaftlichem Interesse (SSSI)",
        },
        credit,
        note: None,
        sampled: false,
        gaps: None,
        layers: &["sssi"],
        sections: &[PermitSection::ProtectedObjects],
        offices: None,
    }
}

const fn scheduled_info(
    key: &'static str,
    publisher: &'static str,
    credit: &'static str,
) -> PermitSourceInfo {
    PermitSourceInfo {
        key,
        label: Wording {
            en: publisher,
            de: publisher,
        },
        what: Wording {
            en: "Scheduled Monuments",
            de: "national geschützte Denkmäler (Scheduled Monuments)",
        },
        credit,
        note: None,
        sampled: false,
        gaps: None,
        layers: &["scheduled"],
        sections: &[PermitSection::Monuments],
        offices: None,
    }
}

const fn listed_info(
    key: &'static str,
    publisher: &'static str,
    credit: &'static str,
) -> PermitSourceInfo {
    PermitSourceInfo {
        what: Wording {
            en: "Listed Buildings (register locations)",
            de: "Listed Buildings (Registerpunkte)",
        },
        layers: &["listed"],
        ..scheduled_info(key, publisher, credit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::{Point, polygon};
    use serde_json::json;

    fn bbox() -> Rect<f64> {
        Rect::new(Coord { x: -0.2, y: 51.4 }, Coord { x: -0.1, y: 51.5 })
    }

    fn square(x: f64, y: f64) -> Value {
        json!({"type": "Polygon", "coordinates": [[[x, y], [x + 1.0, y], [x + 1.0, y + 1.0], [x, y + 1.0], [x, y]]]})
    }

    fn council_feature(code: &str, name: &str, welsh: Option<&str>) -> Value {
        json!({
            "type": "Feature",
            "properties": {"LAD26CD": code, "LAD26NM": name, "LAD26NMW": welsh},
            "geometry": square(0.0, 0.0),
        })
    }

    fn collection(features: &[Value]) -> Vec<u8> {
        json!({"type": "FeatureCollection", "features": features})
            .to_string()
            .into_bytes()
    }

    fn councils() -> Councils {
        Councils {
            endpoint: "https://ons.example/FeatureServer/0".into(),
        }
    }

    fn ask(source: &dyn PermitSource, answer: &[u8]) -> Result<Vec<Vec<Value>>, FetchError> {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", answer.to_vec());
        let dir = tempfile::tempdir().unwrap();
        source.fetch(&fetcher, &bbox(), &dir.path().join("part"))
    }

    #[test]
    fn the_councils_are_an_office_source_of_great_britain() {
        let source = councils();
        assert_eq!(source.info().key, "ons");
        assert_eq!(source.country(), Some(Country::Gb));
    }

    #[test]
    fn the_councils_are_asked_for_the_rectangle_and_the_three_fields() {
        let fetcher = MapFetcher::default();
        let url = "https://ons.example/FeatureServer/0/query?where=1%3D1\
                   &geometry=-0.200000,51.400000,-0.100000,51.500000\
                   &geometryType=esriGeometryEnvelope&inSR=4326&spatialRel=esriSpatialRelIntersects\
                   &outFields=LAD26CD,LAD26NM,LAD26NMW&returnGeometry=true&outSR=4326\
                   &geometryPrecision=6&f=geojson";
        let one = council_feature("E09000001", "City of London", None);
        fetcher.insert(url, collection(&[one.clone(), one.clone()]));
        let dir = tempfile::tempdir().unwrap();
        let parts = councils()
            .fetch(&fetcher, &bbox(), &dir.path().join("part"))
            .unwrap();
        assert_eq!(parts, vec![vec![one.clone(), one]]);
    }

    #[test]
    fn an_answer_is_a_feature_collection_that_the_service_did_not_cut() {
        let one = council_feature("E09000001", "City of London", None);
        let ok = |answer: Value| ask(&councils(), answer.to_string().as_bytes());
        let features = json!([one]);
        assert!(ok(json!({"type": "FeatureCollection", "features": features})).is_ok());
        // Every number of matches up to the features at hand is fine.
        assert!(
            ok(json!({"type": "FeatureCollection", "features": features, "numberMatched": 1}))
                .is_ok()
        );
        assert!(
            ok(json!({"type": "FeatureCollection", "features": features, "numberMatched": 0}))
                .is_ok()
        );
        assert!(ok(json!({"type": "FeatureCollection", "features": features, "exceededTransferLimit": false})).is_ok());
        // More matches than features, a limit that was exceeded (in either place) or an error are not.
        for bad in [
            json!({"type": "FeatureCollection", "features": features, "numberMatched": 2}),
            json!({"type": "FeatureCollection", "features": features, "exceededTransferLimit": true}),
            json!({"type": "FeatureCollection", "features": features, "properties": {"exceededTransferLimit": true}}),
            json!({"type": "FeatureCollection", "features": features, "error": {"code": 400}}),
            json!({"type": "Feature", "features": features}),
            json!({"features": features}),
            json!({"type": "FeatureCollection", "features": "none"}),
            json!({"type": "FeatureCollection"}),
        ] {
            assert!(ok(bad.clone()).is_err(), "{bad}");
        }
        assert!(ask(&councils(), b"<html>").is_err());
    }

    #[test]
    fn a_service_that_cannot_be_reached_is_an_error() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        assert!(
            councils()
                .fetch(&fetcher, &bbox(), &dir.path().join("part"))
                .is_err()
        );
    }

    #[test]
    fn the_councils_are_findings_of_the_layer_councils_only() {
        let features = [council_feature("E09000001", "City of London", None)];
        assert_eq!(councils().findings("councils", &features).len(), 1);
        assert!(councils().findings("sssi", &features).is_empty());
        assert!(councils().findings("", &features).is_empty());
    }

    #[test]
    fn a_council_is_named_and_coded_like_the_register() {
        let finding = council(&council_feature("E09000001", " City of London ", None)).unwrap();
        assert_eq!(
            finding.kind,
            FindingKind::AdminUnit {
                level: AdminUnitLevel::AuthorityDistrict,
                name: "City of London".into(),
                code: "E09000001".into(),
            }
        );
        assert!(matches!(finding.geometry, Geometry::Polygon(_)));
    }

    #[test]
    fn a_welsh_name_is_added_when_it_differs() {
        let name = |welsh| match council(&council_feature("W06000015", "Cardiff", welsh))
            .unwrap()
            .kind
        {
            FindingKind::AdminUnit { name, .. } => name,
            other => panic!("{other:?}"),
        };
        assert_eq!(name(Some("Caerdydd")), "Cardiff / Caerdydd");
        assert_eq!(name(Some(" Caerdydd ")), "Cardiff / Caerdydd");
        assert_eq!(name(Some("Cardiff")), "Cardiff");
        assert_eq!(name(Some("")), "Cardiff");
        assert_eq!(name(Some("  ")), "Cardiff");
        assert_eq!(name(None), "Cardiff");
    }

    #[test]
    fn only_england_scotland_and_wales_have_councils() {
        for code in ["E06000001", "S12000005", "W06000001"] {
            assert!(
                council(&council_feature(code, "Somewhere", None)).is_some(),
                "{code}"
            );
        }
        for code in ["N09000001", "K02000001", "", "e06000001"] {
            assert!(
                council(&council_feature(code, "Somewhere", None)).is_none(),
                "{code}"
            );
        }
    }

    #[test]
    fn a_council_needs_a_code_a_name_and_an_area() {
        let mut no_code = council_feature("E1", "X", None);
        no_code["properties"]["LAD26CD"] = Value::Null;
        assert!(council(&no_code).is_none());
        let mut no_name = council_feature("E1", "X", None);
        no_name["properties"]["LAD26NM"] = Value::Null;
        assert!(council(&no_name).is_none());
        assert!(council(&council_feature("E1", "  ", None)).is_none());
        let mut point = council_feature("E1", "X", None);
        point["geometry"] = json!({"type": "Point", "coordinates": [0.0, 0.0]});
        assert!(council(&point).is_none());
        let mut none = council_feature("E1", "X", None);
        none["geometry"] = Value::Null;
        assert!(council(&none).is_none());
    }

    fn designation(
        info: &'static PermitSourceInfo,
        service: Service,
        kind: Designation,
    ) -> Designations {
        let boundary = Arc::new(MultiPolygon::new(vec![polygon![
            (x: -5.0, y: 50.0),
            (x: 2.0, y: 50.0),
            (x: 2.0, y: 56.0),
            (x: -5.0, y: 56.0),
        ]]));
        Designations::new(info, &boundary, service, kind)
    }

    fn feature(properties: Value, geometry: Value) -> Value {
        json!({"type": "Feature", "properties": properties, "geometry": geometry})
    }

    fn point() -> Value {
        json!({"type": "Point", "coordinates": [-0.1, 51.5]})
    }

    #[test]
    fn a_site_of_special_scientific_interest_is_an_area_with_a_name() {
        let source = designation(
            &ENGLAND_SSSI,
            Service::ArcGis("https://x".into()),
            Designation::Sssi("NAME"),
        );
        let sssi = feature(json!({"NAME": " Epping Forest "}), square(0.0, 51.0));
        let found = source.findings("sssi", std::slice::from_ref(&sssi));
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].kind,
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::SiteOfSpecialScientificInterest,
                name: Some("Epping Forest".into()),
                citation: None,
            }
        );
        assert!(source.findings("scheduled", &[sssi]).is_empty());
        let unnamed = feature(json!({"NAME": " "}), square(0.0, 51.0));
        let found = source.findings("sssi", &[unnamed]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::ProtectedObject { name: None, .. }
        ));
        let a_point = feature(json!({"NAME": "X"}), point());
        assert!(source.findings("sssi", &[a_point]).is_empty());
    }

    #[test]
    fn a_scheduled_monument_is_an_area_with_a_link() {
        let source = designation(
            &WALES_SCHEDULED,
            Service::ArcGis("https://x".into()),
            Designation::Scheduled("Report"),
        );
        let area = feature(
            json!({"Report": "https://cadw.example/1"}),
            square(0.0, 51.0),
        );
        let found = source.findings("scheduled", std::slice::from_ref(&area));
        assert_eq!(
            found[0].kind,
            FindingKind::Monument {
                kind: "Scheduled monument".into(),
                link: Some("https://cadw.example/1".into()),
            }
        );
        assert!(source.findings("listed", &[area]).is_empty());
        assert!(
            source
                .findings("scheduled", &[feature(json!({}), point())])
                .is_empty()
        );
        let nolink = feature(json!({}), square(0.0, 51.0));
        assert!(matches!(
            &source.findings("scheduled", &[nolink])[0].kind,
            FindingKind::Monument { link: None, .. }
        ));
    }

    #[test]
    fn a_listed_building_is_a_point_with_a_link() {
        let source = designation(
            &SCOTLAND_LISTED,
            Service::ArcGis("https://x".into()),
            Designation::Listed("LINK"),
        );
        let found = source.findings(
            "listed",
            &[feature(json!({"LINK": "https://hes.example/2"}), point())],
        );
        assert_eq!(
            found[0].kind,
            FindingKind::Monument {
                kind: "Listed building".into(),
                link: Some("https://hes.example/2".into()),
            }
        );
        assert_eq!(found[0].geometry, Geometry::Point(Point::new(-0.1, 51.5)));
        let several = json!({"type": "MultiPoint", "coordinates": [[-0.1, 51.5], [-0.2, 51.6]]});
        assert_eq!(
            source
                .findings("listed", &[feature(json!({}), several)])
                .len(),
            1
        );
        for shape in [
            square(0.0, 51.0),
            json!({"type": "LineString", "coordinates": [[0.0, 0.0], [1.0, 1.0]]}),
        ] {
            assert!(
                source
                    .findings("listed", &[feature(json!({}), shape)])
                    .is_empty()
            );
        }
        assert!(
            source
                .findings("sssi", &[feature(json!({}), point())])
                .is_empty()
        );
        assert!(
            source
                .findings("listed", &[json!({"properties": {}})])
                .is_empty()
        );
    }

    #[test]
    fn a_designation_applies_to_areas_in_or_near_its_country() {
        let source = designation(
            &ENGLAND_SSSI,
            Service::ArcGis("https://x".into()),
            Designation::Sssi("NAME"),
        );
        let at = |x: f64, y: f64| {
            Rect::new(
                Coord { x, y },
                Coord {
                    x: x + 0.01,
                    y: y + 0.01,
                },
            )
        };
        assert!(source.applies_to(&at(-1.0, 52.0)));
        // 0.04° beyond the edge is still near it; 0.06° is not.
        assert!(source.applies_to(&at(2.03, 52.0)));
        assert!(!source.applies_to(&at(2.06, 52.0)));
        assert!(source.applies_to(&at(-1.0, 56.03)));
        assert!(!source.applies_to(&at(-1.0, 56.06)));
        assert!(source.applies_to(&Rect::new(
            Coord { x: -5.04, y: 52.0 },
            Coord { x: -5.03, y: 52.01 }
        )));
        assert!(!source.applies_to(&at(-5.07, 52.0)));
        assert!(!source.applies_to(&at(-1.0, 49.94)));
        assert_eq!(source.country(), Some(Country::Gb));
        assert_eq!(source.info().key, "natural-england-sssi");
    }

    #[test]
    fn an_arcgis_service_is_asked_for_the_field_of_its_designation() {
        let sources = [
            (Designation::Sssi("NAME"), "NAME"),
            (Designation::Scheduled("hyperlink"), "hyperlink"),
            (Designation::Listed("LINK"), "LINK"),
        ];
        for (kind, field) in sources {
            let source = designation(
                &ENGLAND_LISTED,
                Service::ArcGis("https://x.example/0".into()),
                kind,
            );
            let fetcher = MapFetcher::default();
            let url = format!(
                "https://x.example/0/query?where=1%3D1&geometry=-0.200000,51.400000,-0.100000,51.500000\
                 &geometryType=esriGeometryEnvelope&inSR=4326&spatialRel=esriSpatialRelIntersects\
                 &outFields={field}&returnGeometry=true&outSR=4326&geometryPrecision=6&f=geojson"
            );
            fetcher.insert(&url, collection(&[]));
            let dir = tempfile::tempdir().unwrap();
            let parts = source
                .fetch(&fetcher, &bbox(), &dir.path().join("part"))
                .unwrap();
            assert_eq!(parts, vec![Vec::<Value>::new()], "{field}");
        }
    }

    #[test]
    fn a_wfs_service_is_asked_for_its_layer_in_the_rectangle() {
        let source = designation(
            &WALES_SSSI,
            Service::Wfs("https://wfs.example/ows".into(), "inspire-nrw:NRW_SSSI"),
            Designation::Sssi("sssi_name"),
        );
        let fetcher = MapFetcher::default();
        let url = "https://wfs.example/ows?service=WFS&version=2.0.0&request=GetFeature\
                   &typeNames=inspire-nrw:NRW_SSSI\
                   &bbox=-0.200000,51.400000,-0.100000,51.500000,urn:ogc:def:crs:OGC::CRS84\
                   &srsName=EPSG:4326&outputFormat=application/json";
        let one = feature(json!({"sssi_name": "X"}), square(0.0, 51.0));
        fetcher.insert(url, collection(std::slice::from_ref(&one)));
        let dir = tempfile::tempdir().unwrap();
        let parts = source
            .fetch(&fetcher, &bbox(), &dir.path().join("part"))
            .unwrap();
        assert_eq!(parts, vec![vec![one]]);
    }

    #[test]
    fn the_configured_sources_are_ten_and_each_has_its_own_key() {
        let all: toml::Value = toml::from_str(crate::SOURCES_TOML).unwrap();
        let config: PermitConfig = all["permits"].clone().try_into().unwrap();
        let boundaries: FeatureCollection =
            include_str!("../data/boundary.geojson").parse().unwrap();
        let sources = config.sources(&boundaries);
        let keys: Vec<_> = sources.iter().map(|s| s.info().key).collect();
        assert_eq!(
            keys,
            [
                "ons",
                "natural-england-sssi",
                "nrw-sssi",
                "naturescot-sssi",
                "historic-england-scheduled",
                "cadw-scheduled",
                "hes-scheduled",
                "historic-england-listed",
                "cadw-listed",
                "hes-listed",
            ]
        );
        assert!(sources.iter().all(|s| s.country() == Some(Country::Gb)));
    }

    #[test]
    fn each_designation_is_asked_in_the_country_of_its_agency_only() {
        let all: toml::Value = toml::from_str(crate::SOURCES_TOML).unwrap();
        let config: PermitConfig = all["permits"].clone().try_into().unwrap();
        let boundaries: FeatureCollection =
            include_str!("../data/boundary.geojson").parse().unwrap();
        let sources = config.sources(&boundaries);
        let near = |lon: f64, lat: f64| {
            Rect::new(
                Coord { x: lon, y: lat },
                Coord {
                    x: lon + 0.01,
                    y: lat + 0.01,
                },
            )
        };
        // London, Cardiff, the Scottish Highlands, and Paris.
        let places = [
            near(-0.1, 51.5),
            near(-3.2, 51.5),
            near(-4.5, 57.3),
            near(2.3, 48.8),
        ];
        let applies = |key: &str| -> Vec<bool> {
            let source = sources.iter().find(|s| s.info().key == key).unwrap();
            places.iter().map(|p| source.applies_to(p)).collect()
        };
        for key in [
            "natural-england-sssi",
            "historic-england-scheduled",
            "historic-england-listed",
        ] {
            assert_eq!(applies(key), [true, false, false, false], "{key}");
        }
        for key in ["nrw-sssi", "cadw-scheduled", "cadw-listed"] {
            assert_eq!(applies(key), [false, true, false, false], "{key}");
        }
        for key in ["naturescot-sssi", "hes-scheduled", "hes-listed"] {
            assert_eq!(applies(key), [false, false, true, false], "{key}");
        }
    }

    #[test]
    fn each_kind_of_register_says_what_it_holds() {
        for (info, what) in [
            (&ENGLAND_SSSI, "Sites of Special Scientific Interest"),
            (&ENGLAND_SCHEDULED, "Scheduled Monuments"),
            (&ENGLAND_LISTED, "Listed Buildings (register locations)"),
        ] {
            assert_eq!(info.what.en, what);
        }
        assert_eq!(WALES_LISTED.what.de, "Listed Buildings (Registerpunkte)");
    }
}
