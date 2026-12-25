// SPDX-License-Identifier: AGPL-3.0-or-later

//! The administrative units of the permit notes of France (ADR 0242): the region, the department
//! and the commune the map area lies in, from ADMIN EXPRESS (COG) of IGN, served by the WFS of the
//! Géoplateforme (Licence Ouverte 2.0).
//!
//! A box asked of the layers of the departments and the regions returns the neighbours of a big
//! polygon as well (the box of a town in Haute-Savoie finds Ain and Savoie), and their shapes are
//! hundreds of kilobytes each. So only the communes are asked with the box; they are exact. The
//! department and the region come from the codes each commune carries, their names from one
//! request without shapes, and their findings take the shape of the communes that belong to them:
//! the share of the map area a department or a region holds is the share of its communes.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    Wording,
};
use geo_types::Rect;
use serde_json::{Value, json};

use crate::permits::{WFS, box_url, fetch_features};
use freemapper_sources::geojson_page::{geometry_of, property, read_page};

/// The credit line of ADMIN EXPRESS.
pub const CREDIT: &str =
    "Source : IGN, ADMIN EXPRESS (Licence Ouverte 2.0), via la Géoplateforme de l'IGN";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The keys of the layers: the regions, the departments and the communes, top down.
const KEYS: [&str; 3] = ["regions", "departements", "communes"];

/// The source of the administrative units of France.
pub fn source() -> Box<dyn PermitSource> {
    Box::new(Boundaries {
        info: PermitSourceInfo {
            key: "admin-express",
            label: Wording {
                en: "IGN (ADMIN EXPRESS)",
                de: "IGN (ADMIN EXPRESS)",
            },
            what: Wording {
                en: "regions, departments and communes",
                de: "Regionen, Départements und Gemeinden",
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

/// The URL of the communes inside `bbox`.
fn communes_url(bbox: &Rect<f64>) -> String {
    box_url("ADMINEXPRESS-COG.LATEST:commune", bbox)
}

/// The URL of the names of the units of `level` (`departement` or `region`) with the codes `codes`,
/// without shapes. The codes come from the service; only letters and digits are asked for, so no
/// odd text reaches the filter.
fn names_url(level: &str, codes: &[String]) -> String {
    let list = codes
        .iter()
        .map(|code| format!("%27{code}%27"))
        .collect::<Vec<_>>()
        .join("%2C");
    format!(
        "{WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature\
         &TYPENAMES=ADMINEXPRESS-COG.LATEST:{level}&outputFormat=application/json\
         &CQL_FILTER=code_insee%20IN%20%28{list}%29&PROPERTYNAME=nom_officiel,code_insee"
    )
}

/// What the notes read of a commune: the shape, the name, the code and the codes of its
/// department and region.
fn slim_commune(feature: Value) -> Option<Value> {
    let name = property(&feature, "nom_officiel")?;
    let code = property(&feature, "code_insee").unwrap_or_default();
    let mut kept = serde_json::Map::new();
    kept.insert("name".into(), json!(name));
    kept.insert("code".into(), json!(code));
    for (from, to) in [
        ("code_insee_du_departement", "departement"),
        ("code_insee_de_la_region", "region"),
    ] {
        if let Some(value) = property(&feature, from) {
            kept.insert(to.into(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The distinct codes the communes carry under `key`, in the order of the communes, as plain
/// letters and digits (a code with another character is left out).
fn codes(communes: &[Value], key: &str) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    for commune in communes {
        if let Some(code) = property(commune, key)
            && code.chars().all(|c| c.is_ascii_alphanumeric())
            && !codes.contains(&code)
        {
            codes.push(code);
        }
    }
    codes
}

/// The units of the higher level: for each commune a feature with the shape of the commune, the
/// name `"{label}: {name}"` and the code, where the names list knows the commune's code under
/// `key`.
fn parents(communes: &[Value], key: &str, label: &str, names: &[Value]) -> Vec<Value> {
    communes
        .iter()
        .filter_map(|commune| {
            let code = property(commune, key)?;
            let name = names
                .iter()
                .find(|n| property(n, "code_insee").as_deref() == Some(code.as_str()))
                .and_then(|n| property(n, "nom_officiel"))?;
            Some(json!({
                "type": "Feature",
                "geometry": commune.get("geometry")?.clone(),
                "properties": {"name": format!("{label}: {name}"), "code": code},
            }))
        })
        .collect()
}

/// The names of the units of `level` with the codes `codes`; none are asked for no codes.
fn fetch_names(
    fetcher: &dyn Fetcher,
    part: &Path,
    level: &str,
    codes: &[String],
) -> Result<Vec<Value>, FetchError> {
    if codes.is_empty() {
        return Ok(Vec::new());
    }
    let url = names_url(level, codes);
    get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
        read_page(&url, bytes)
    })
}

impl PermitSource for Boundaries {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Fr)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let communes = fetch_features(fetcher, &communes_url(bbox), part, slim_commune)?;
        let departements = fetch_names(
            fetcher,
            part,
            "departement",
            &codes(&communes, "departement"),
        )?;
        let regions = fetch_names(fetcher, part, "region", &codes(&communes, "region"))?;
        Ok(vec![
            parents(&communes, "region", "Région", &regions),
            parents(&communes, "departement", "Département", &departements),
            communes
                .into_iter()
                .map(|commune| {
                    let name = property(&commune, "name").unwrap_or_default();
                    json!({
                        "type": "Feature",
                        "geometry": commune["geometry"].clone(),
                        "properties": {
                            "name": format!("Commune: {name}"),
                            "code": property(&commune, "code").unwrap_or_default(),
                        },
                    })
                })
                .collect(),
        ])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let level = match layer {
            "regions" => AdminUnitLevel::Region,
            "departements" => AdminUnitLevel::County,
            "communes" => AdminUnitLevel::Municipality,
            _ => return Vec::new(),
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::AdminUnit {
                        level,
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

    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/permits/");

    fn rect() -> Rect<f64> {
        Rect::new(
            coord! { x: 2.616, y: 48.405 },
            coord! { x: 2.632, y: 48.413 },
        )
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{DIR}{name}")).unwrap()
    }

    fn commune(name: &str, code: &str, departement: Option<&str>, region: Option<&str>) -> Value {
        let mut properties = json!({
            "nom_officiel": name, "code_insee": code, "population": 15583, "statut": "Commune"
        });
        if let Some(d) = departement {
            properties["code_insee_du_departement"] = json!(d);
        }
        if let Some(r) = region {
            properties["code_insee_de_la_region"] = json!(r);
        }
        json!({
            "type": "Feature",
            "geometry": {"type": "MultiPolygon", "coordinates":
                [[[[2.60, 48.39], [2.65, 48.39], [2.65, 48.42], [2.60, 48.42], [2.60, 48.39]]]]},
            "properties": properties,
        })
    }

    fn stored(c: Value) -> Value {
        slim_commune(c).unwrap()
    }

    #[test]
    fn the_layers_have_plain_keys_and_the_levels_come_from_the_top() {
        for key in KEYS {
            assert!(freemapper_adapter_api::permits::plain_key(key), "{key}");
        }
        let source = source();
        assert_eq!(source.info().layers, &KEYS);
        assert_eq!(source.info().sections, &[PermitSection::AdminUnits]);
        assert_eq!(source.country(), Some(Country::Fr));
        assert!(CREDIT.contains("Licence Ouverte 2.0"));
        let one = vec![stored(commune(
            "Fontainebleau",
            "77186",
            Some("77"),
            Some("11"),
        ))];
        let level = |layer: &str| match &source.findings(layer, &one)[0].kind {
            FindingKind::AdminUnit { level, .. } => *level,
            other => panic!("{other:?}"),
        };
        assert_eq!(level("regions"), AdminUnitLevel::Region);
        assert_eq!(level("departements"), AdminUnitLevel::County);
        assert_eq!(level("communes"), AdminUnitLevel::Municipality);
        assert!(source.findings("autre", &one).is_empty());
    }

    #[test]
    fn the_communes_are_asked_longitude_first_and_the_names_without_shapes() {
        let url = communes_url(&rect());
        assert!(
            url.contains("TYPENAMES=ADMINEXPRESS-COG.LATEST:commune&"),
            "{url}"
        );
        assert!(
            url.ends_with("BBOX=2.616000,48.405000,2.632000,48.413000,EPSG:4326"),
            "{url}"
        );
        let names = names_url("departement", &["77".to_string(), "2A".to_string()]);
        assert!(
            names.contains("TYPENAMES=ADMINEXPRESS-COG.LATEST:departement&"),
            "{names}"
        );
        assert!(
            names.ends_with(
                "CQL_FILTER=code_insee%20IN%20%28%2777%27%2C%272A%27%29&PROPERTYNAME=nom_officiel,code_insee"
            ),
            "{names}"
        );
        assert!(
            !names.contains("SRSNAME") && !names.contains(' '),
            "{names}"
        );
    }

    #[test]
    fn the_store_keeps_the_shape_the_name_the_code_and_the_codes_above() {
        let slimmed = stored(commune("Annecy", "74010", Some("74"), Some("84")));
        let properties = slimmed["properties"].as_object().unwrap();
        let mut keys: Vec<&str> = properties.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["code", "departement", "name", "region"]);
        assert_eq!(properties["departement"], "74");
        // Codes above are optional; a commune without a name or a shape is no unit.
        let bare = stored(commune("X", "1", None, None));
        assert_eq!(bare["properties"].as_object().unwrap().len(), 2);
        assert!(slim_commune(json!({"properties": {"code_insee": "1"}, "geometry": {}})).is_none());
        let mut shapeless = commune("X", "1", None, None);
        shapeless["geometry"] = Value::Null;
        assert!(slim_commune(shapeless).is_none());
        let mut missing = commune("X", "1", None, None);
        missing.as_object_mut().unwrap().remove("geometry");
        assert!(slim_commune(missing).is_none());
    }

    #[test]
    fn the_codes_are_distinct_in_order_and_only_letters_and_digits() {
        let communes = vec![
            stored(commune("A", "1", Some("74"), Some("84"))),
            stored(commune("B", "2", Some("01"), Some("84"))),
            stored(commune("C", "3", Some("74"), Some("84"))),
            stored(commune("D", "4", Some("2A"), None)),
            stored(commune("E", "5", Some("7'4"), None)),
            stored(commune("F", "6", Some("  "), None)),
            stored(commune("G", "7", None, None)),
        ];
        assert_eq!(codes(&communes, "departement"), ["74", "01", "2A"]);
        assert_eq!(codes(&communes, "region"), ["84"]);
    }

    #[test]
    fn a_unit_above_takes_the_shape_of_its_communes_and_the_name_of_the_list() {
        let communes = vec![
            stored(commune("A", "1", Some("74"), Some("84"))),
            stored(commune("B", "2", Some("01"), Some("84"))),
            stored(commune("C", "3", Some("99"), Some("84"))),
            stored(commune("D", "4", None, None)),
        ];
        let names = vec![
            json!({"properties": {"code_insee": "74", "nom_officiel": "Haute-Savoie"}}),
            json!({"properties": {"code_insee": "01", "nom_officiel": "Ain"}}),
            json!({"properties": {"code_insee": "02"}}),
        ];
        let found = parents(&communes, "departement", "Département", &names);
        let list: Vec<(String, String)> = found
            .iter()
            .map(|f| (property(f, "name").unwrap(), property(f, "code").unwrap()))
            .collect();
        // The commune whose code the list does not know and the one without a code are left out.
        assert_eq!(
            list,
            [
                ("Département: Haute-Savoie".to_string(), "74".to_string()),
                ("Département: Ain".to_string(), "01".to_string())
            ]
        );
        assert_eq!(found[0]["geometry"], communes[0]["geometry"]);
    }

    #[test]
    fn the_fetch_asks_the_communes_then_the_names_and_gives_the_three_levels() {
        let source = source();
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &communes_url(&rect()),
            fixture("communes-fontainebleau.json"),
        );
        fetcher.insert(
            &names_url("departement", &["77".to_string()]),
            fixture("departements-77.json"),
        );
        fetcher.insert(
            &names_url("region", &["11".to_string()]),
            fixture("regions-11.json"),
        );
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap();
        assert_eq!(layers.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1]);
        assert_eq!(fetcher.log.borrow().len(), 3);
        let unit = |layer: &str, features: &[Value]| match &source.findings(layer, features)[0].kind
        {
            FindingKind::AdminUnit { name, code, .. } => (name.clone(), code.clone()),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            unit("regions", &layers[0]),
            ("Région: Île-de-France".into(), "11".into())
        );
        assert_eq!(
            unit("departements", &layers[1]),
            ("Département: Seine-et-Marne".into(), "77".into())
        );
        assert_eq!(
            unit("communes", &layers[2]),
            ("Commune: Fontainebleau".into(), "77186".into())
        );
    }

    #[test]
    fn a_box_without_a_commune_asks_for_no_names() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &communes_url(&rect()),
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
        let scratch = tempfile::tempdir().unwrap();
        let layers = source()
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap();
        assert!(layers.iter().all(Vec::is_empty));
        assert_eq!(fetcher.log.borrow().len(), 1);
    }

    #[test]
    fn a_request_that_fails_stops_the_fetch() {
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("p.part");
        let error = source().fetch(&fetcher, &rect(), &part).unwrap_err();
        assert!(error.to_string().contains("commune"), "{error}");
        // The communes answer, the names do not: the fetch fails and names the department layer.
        fetcher.insert(
            &communes_url(&rect()),
            fixture("communes-fontainebleau.json"),
        );
        let error = source().fetch(&fetcher, &rect(), &part).unwrap_err();
        assert!(error.to_string().contains("departement"), "{error}");
    }
}
