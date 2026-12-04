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
