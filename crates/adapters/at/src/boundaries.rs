// SPDX-License-Identifier: AGPL-3.0-or-later

//! The administrative units of the permit notes of Austria (ADR 0229): the state (Bundesland), the
//! political district (Bezirk) and the municipality (Gemeinde) the map area lies in, from the open
//! WFS "Regionale Gliederungen" of Statistik Austria. It answers GeoJSON in WGS 84, longitude
//! first, with four decimals (about 10 m), and needs no login. The licence is CC BY 4.0.
//!
//! Two things shape the request:
//!
//! - The layers carry the date of validity in their names (`STATISTIK_AUSTRIA_GEM_20260101`), one
//!   set per 1 January. The request asks the layers of this year and, where the service does not
//!   know them yet (it answers an XML exception, not an empty list), those of the year before.
//! - The states are the NUTS 2 units of the service: Austria has no layer of its own for them.
//!
//! In Vienna the layer of the municipalities holds the 23 districts of the city ("Wien-Innere
//! Stadt"), not the city; the layer of the political districts holds the city as one ("Wien").

use std::path::Path;

use chrono::Datelike;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    Wording,
};
use geo_types::Rect;
use serde_json::{Value, json};

use freemapper_sources::geojson_page::{geometry_of, property, read_page};

/// The host of the service.
pub const STATISTIK_HOST: &str = "www.statistik.at";

/// The credit line the data portal of Statistik Austria asks for ("Datenquelle: Statistik Austria
/// - data.statistik.gv.at"), with the licence.
pub const CREDIT: &str = "Datenquelle: Statistik Austria - data.statistik.gv.at (CC BY 4.0)";

/// The WFS of the regional divisions.
pub(crate) const WFS: &str = "https://www.statistik.at/gs-open/GEODATA/ows";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// A layer of the service: its key, the stem of its name, the level and the word before the name.
struct Layer {
    key: &'static str,
    stem: &'static str,
    level: AdminUnitLevel,
    label: &'static str,
}

/// The layers: the states, the political districts and the municipalities, top down.
const LAYERS: [Layer; 3] = [
    Layer {
        key: "bundeslaender",
        stem: "NUTS2",
        level: AdminUnitLevel::Region,
        label: "Bundesland",
    },
    Layer {
        key: "bezirke",
        stem: "POLBEZ",
        level: AdminUnitLevel::County,
        label: "Bezirk",
    },
    Layer {
        key: "gemeinden",
        stem: "GEM",
        level: AdminUnitLevel::Municipality,
        label: "Gemeinde",
    },
];

/// The keys of [`LAYERS`].
const KEYS: [&str; 3] = ["bundeslaender", "bezirke", "gemeinden"];

/// The source of the administrative units of Austria.
pub fn source() -> Box<dyn PermitSource> {
    Box::new(Boundaries {
        info: PermitSourceInfo {
            key: "statistik-austria",
            label: Wording {
                en: "Statistik Austria",
                de: "Statistik Austria",
            },
            what: Wording {
                en: "states, districts and municipalities",
                de: "Bundesländer, Bezirke und Gemeinden",
            },
            credit: CREDIT,
            note: None,
            sampled: false,
            gaps: None,
            layers: &KEYS,
            sections: &[PermitSection::AdminUnits],
            offices: None,
        },
    })
}

/// The units of the permit notes.
struct Boundaries {
    info: PermitSourceInfo,
}

/// The URL of the units of `layer` valid on 1 January of `year`, inside `bbox` (WGS 84,
/// longitude first, as the service takes it).
fn query_url(layer: &Layer, year: i32, bbox: &Rect<f64>) -> String {
    format!(
        "{WFS}?service=WFS&version=1.0.0&request=GetFeature\
         &typeName=GEODATA:STATISTIK_AUSTRIA_{}_{year}0101&outputFormat=application/json\
         &srsName=EPSG:4326&bbox={:.6},{:.6},{:.6},{:.6},EPSG:4326",
        layer.stem,
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y,
    )
}

/// What the notes read of a unit: the shape, the name with `Bundesland`, `Bezirk` or `Gemeinde`
/// before it, and the code of the service (the municipality key, the district number, the NUTS
/// code); nothing else the layer holds.
fn slim(layer: &Layer, feature: Value) -> Option<Value> {
    let name = property(&feature, "g_name")?;
    let code = property(&feature, "g_id").unwrap_or_default();
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": {"name": format!("{}: {name}", layer.label), "code": code},
    }))
}

impl Boundaries {
    /// [`PermitSource::fetch`] with the years to ask, the first the service knows wins.
    fn fetch_in_years(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        years: [i32; 2],
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        LAYERS
            .iter()
            .map(|layer| {
                let mut last = None;
                for year in years {
                    let url = query_url(layer, year, bbox);
                    // The transport is tried again by the call; what the service answers is read
                    // once: an answer that is no GeoJSON means it does not know the layer.
                    let bytes =
                        get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
                            Ok(bytes.to_vec())
                        })?;
                    match read_page(&url, &bytes) {
                        Ok(features) => {
                            return Ok(features
                                .into_iter()
                                .filter_map(|f| slim(layer, f))
                                .collect());
                        }
                        Err(e) => last = Some(e),
                    }
                }
                Err(last.expect("two years are asked"))
            })
            .collect()
    }
}

/// This year and the year before.
fn years() -> [i32; 2] {
    let year = chrono::Utc::now().year();
    [year, year - 1]
}

impl PermitSource for Boundaries {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::At)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.fetch_in_years(fetcher, bbox, part, years())
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let Some(layer) = LAYERS.iter().find(|l| l.key == layer) else {
            return Vec::new();
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::AdminUnit {
                        level: layer.level,
                        name: property(feature, "name")?,
                        code: property(feature, "code").unwrap_or_default(),
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;

    use super::*;

    fn rect() -> Rect<f64> {
        Rect::new(coord! { x: 11.38, y: 47.28 }, coord! { x: 11.42, y: 47.31 })
    }

    fn feature(id: &str, name: &str) -> Value {
        json!({
            "type": "Feature",
            "id": format!("STATISTIK_AUSTRIA_GEM_20260101.{id}"),
            "geometry": {"type": "MultiPolygon", "coordinates":
                [[[[11.35, 47.25], [11.45, 47.25], [11.45, 47.35], [11.35, 47.35], [11.35, 47.25]]]]},
            "properties": {"g_id": id, "g_name": name},
        })
    }

    fn page(features: Vec<Value>) -> Vec<u8> {
        json!({"type": "FeatureCollection", "features": features})
            .to_string()
            .into_bytes()
    }

    #[test]
    fn the_layers_have_plain_keys_levels_from_the_top_and_one_key_each() {
        assert_eq!(LAYERS.len(), KEYS.len());
        for (layer, key) in LAYERS.iter().zip(KEYS) {
            assert_eq!(layer.key, key);
            assert!(freemapper_adapter_api::permits::plain_key(key), "{key}");
        }
        let levels: Vec<_> = LAYERS.iter().map(|l| l.level).collect();
        assert_eq!(
            levels,
            [
                AdminUnitLevel::Region,
                AdminUnitLevel::County,
                AdminUnitLevel::Municipality
            ]
        );
        assert_eq!(source().info().layers, &KEYS);
        assert_eq!(source().info().sections, &[PermitSection::AdminUnits]);
        assert_eq!(source().country(), Some(Country::At));
    }

    #[test]
    fn the_box_is_asked_longitude_first_with_the_date_of_the_layer() {
        let url = query_url(&LAYERS[2], 2026, &rect());
        assert!(url.starts_with(WFS), "{url}");
        assert!(
            url.contains("typeName=GEODATA:STATISTIK_AUSTRIA_GEM_20260101&"),
            "{url}"
        );
        assert!(url.contains("outputFormat=application/json"), "{url}");
        assert!(
            url.ends_with("bbox=11.380000,47.280000,11.420000,47.310000,EPSG:4326"),
            "{url}"
        );
        assert!(query_url(&LAYERS[0], 2025, &rect()).contains("_NUTS2_20250101&"));
        assert!(query_url(&LAYERS[1], 2025, &rect()).contains("_POLBEZ_20250101&"));
    }

    #[test]
    fn a_unit_keeps_the_shape_the_name_with_its_word_and_the_code() {
        let slimmed = slim(&LAYERS[1], feature("701", "Innsbruck-Stadt")).unwrap();
        assert_eq!(slimmed["properties"]["name"], "Bezirk: Innsbruck-Stadt");
        assert_eq!(slimmed["properties"]["code"], "701");
        assert_eq!(slimmed["properties"].as_object().unwrap().len(), 2);
        assert!(slimmed["geometry"]["coordinates"].is_array());
        // The id of the feature does not stay in the store.
        assert!(slimmed.get("id").is_none());
        // A unit without a shape or a name is none.
        assert!(slim(&LAYERS[0], json!({"properties": {"g_name": "x"}})).is_none());
        assert!(
            slim(
                &LAYERS[0],
                json!({"properties": {"g_name": "x"}, "geometry": null})
            )
            .is_none()
        );
        let nameless = json!({"properties": {"g_name": " "}, "geometry": {"type": "Point", "coordinates": [1, 2]}});
        assert!(slim(&LAYERS[0], nameless).is_none());
    }

    #[test]
    fn a_unit_without_a_code_stays_and_the_findings_carry_the_level() {
        let source = source();
        let mut no_code = feature("1", "Tirol");
        no_code["properties"]
            .as_object_mut()
            .unwrap()
            .remove("g_id");
        let stored = vec![slim(&LAYERS[0], no_code).unwrap()];
        let found = source.findings("bundeslaender", &stored);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].kind,
            FindingKind::AdminUnit {
                level: AdminUnitLevel::Region,
                name: "Bundesland: Tirol".to_string(),
                code: String::new(),
            }
        );
        let municipalities = vec![slim(&LAYERS[2], feature("70101", "Innsbruck")).unwrap()];
        let found = source.findings("gemeinden", &municipalities);
        assert_eq!(
            found[0].kind,
            FindingKind::AdminUnit {
                level: AdminUnitLevel::Municipality,
                name: "Gemeinde: Innsbruck".to_string(),
                code: "70101".to_string(),
            }
        );
        // An unknown layer and a unit without a shape give nothing.
        assert!(source.findings("anders", &municipalities).is_empty());
        let shapeless = vec![json!({"type": "Feature", "properties": {"name": "x", "code": "1"}})];
        assert!(source.findings("gemeinden", &shapeless).is_empty());
    }

    #[test]
    fn the_fetch_asks_every_layer_once_in_order() {
        let source = Boundaries {
            info: source().info().clone(),
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &query_url(&LAYERS[0], 2026, &rect()),
            page(vec![feature("AT33", "Tirol")]),
        );
        fetcher.insert(
            &query_url(&LAYERS[1], 2026, &rect()),
            page(vec![
                feature("701", "Innsbruck-Stadt"),
                feature("703", "Innsbruck-Land"),
            ]),
        );
        fetcher.insert(&query_url(&LAYERS[2], 2026, &rect()), page(vec![]));
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch_in_years(
                &fetcher,
                &rect(),
                &scratch.path().join("p.part"),
                [2026, 2025],
            )
            .unwrap();
        assert_eq!(layers.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2, 0]);
        assert_eq!(fetcher.log.borrow().len(), 3);
    }

    #[test]
    fn a_layer_the_service_does_not_know_yet_is_asked_for_the_year_before() {
        let source = Boundaries {
            info: source().info().clone(),
        };
        let fetcher = MapFetcher::default();
        let exception = b"<ServiceExceptionReport><ServiceException>unknown</ServiceException>\
                          </ServiceExceptionReport>"
            .to_vec();
        for layer in &LAYERS {
            fetcher.insert(&query_url(layer, 2027, &rect()), exception.clone());
            fetcher.insert(
                &query_url(layer, 2026, &rect()),
                page(vec![feature("1", "Wien")]),
            );
        }
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch_in_years(
                &fetcher,
                &rect(),
                &scratch.path().join("p.part"),
                [2027, 2026],
            )
            .unwrap();
        assert_eq!(layers.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1]);
        let asked = fetcher.log.borrow().clone();
        assert_eq!(asked.len(), 6, "{asked:?}");
        assert!(asked[0].contains("_20270101&") && asked[1].contains("_20260101&"));
    }

    #[test]
    fn a_service_that_knows_neither_year_stops_the_fetch_with_the_last_error() {
        let source = Boundaries {
            info: source().info().clone(),
        };
        let fetcher = MapFetcher::default();
        let exception = b"<ServiceExceptionReport/>".to_vec();
        for year in [2027, 2026] {
            fetcher.insert(&query_url(&LAYERS[0], year, &rect()), exception.clone());
        }
        let scratch = tempfile::tempdir().unwrap();
        let error = source
            .fetch_in_years(
                &fetcher,
                &rect(),
                &scratch.path().join("p.part"),
                [2027, 2026],
            )
            .unwrap_err();
        assert!(error.to_string().contains("not GeoJSON"), "{error}");
        assert!(error.to_string().contains("NUTS2_20260101"), "{error}");
    }

    #[test]
    fn the_trait_fetch_asks_this_year_first_and_gives_the_units_of_every_layer() {
        let source = source();
        let fetcher = MapFetcher::default();
        for layer in &LAYERS {
            let prefix = format!(
                "{WFS}?service=WFS&version=1.0.0&request=GetFeature&typeName=GEODATA:STATISTIK_AUSTRIA_{}_",
                layer.stem
            );
            fetcher.insert_prefix(&prefix, page(vec![feature("1", layer.label)]));
        }
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap();
        assert_eq!(layers.len(), 3);
        for (layer, features) in LAYERS.iter().zip(&layers) {
            assert_eq!(features.len(), 1, "{}", layer.key);
            let found = source.findings(layer.key, features);
            assert_eq!(found.len(), 1);
        }
        let asked = fetcher.log.borrow().clone();
        let [now, _] = years();
        assert_eq!(asked.len(), 3, "{asked:?}");
        assert!(
            asked.iter().all(|u| u.contains(&format!("_{now}0101&"))),
            "{asked:?}"
        );
    }

    #[test]
    fn this_year_and_the_year_before_are_asked() {
        let [now, before] = years();
        assert_eq!(now - 1, before);
        assert!(now >= 2026);
    }
}
