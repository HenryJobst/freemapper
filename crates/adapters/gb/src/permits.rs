// SPDX-License-Identifier: AGPL-3.0-or-later

//! Local authority districts for the permit notes in Great Britain.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    Wording,
};
use geo_types::{Geometry, Rect};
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
        let url = format!(
            "{}/query?where=1%3D1&geometry={:.6},{:.6},{:.6},{:.6}\
             &geometryType=esriGeometryEnvelope&inSR=4326&spatialRel=esriSpatialRelIntersects\
             &outFields=LAD26CD,LAD26NM,LAD26NMW&returnGeometry=true&outSR=4326&geometryPrecision=6&f=geojson",
            self.endpoint,
            bbox.min().x,
            bbox.min().y,
            bbox.max().x,
            bbox.max().y,
        );
        // The entire register has fewer features than the service's 2,000-record page limit.
        get_limited_with_retries(fetcher, &url, part, 64 << 20, |bytes| {
            let problem = |message: String| FetchError::Http {
                url: url.clone(),
                message,
            };
            let mut answer: Value = serde_json::from_slice(bytes)
                .map_err(|error| problem(format!("invalid GeoJSON: {error}")))?;
            if let Some(error) = answer.get("error") {
                return Err(problem(format!(
                    "the service answered with an error: {error}"
                )));
            }
            if [
                &answer["exceededTransferLimit"],
                &answer["properties"]["exceededTransferLimit"],
            ]
            .iter()
            .any(|value| value.as_bool() == Some(true))
            {
                return Err(problem(
                    "the service truncated the council boundaries".into(),
                ));
            }
            match answer.get_mut("features").map(Value::take) {
                Some(Value::Array(features)) if answer["type"] == "FeatureCollection" => {
                    Ok(vec![features])
                }
                _ => Err(problem(
                    "the answer is not a GeoJSON FeatureCollection".into(),
                )),
            }
        })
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
    let shape: geojson::Geometry = serde_json::from_value(feature.get("geometry")?.clone()).ok()?;
    let geometry = Geometry::<f64>::try_from(shape).ok()?;
    matches!(geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_)).then(|| PermitFinding {
        kind: FindingKind::AdminUnit {
            level: AdminUnitLevel::AuthorityDistrict,
            name,
            code: code.to_owned(),
        },
        geometry,
    })
}
