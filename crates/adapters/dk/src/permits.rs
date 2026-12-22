// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of Denmark (ADR 0272): the Natura 2000 areas of the
//! Miljøstyrelsen and the protected ancient monuments of the Slots- og Kulturstyrelsen. Both
//! services are GeoServers that need no key and answer GeoJSON, so the person's Datafordeler key
//! never goes to them.
//!
//! A box is asked as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`; with `srsName=EPSG:4326`
//! the shapes come back longitude first. One request reads a whole layer of the map area: at most
//! [`MAX_FEATURES`] features.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, ProtectedObjectKind,
    Wording,
};
use geo_types::{Geometry, Rect};
use serde_json::{Value, json};

/// The credit line of the Natura 2000 areas (CC0 1.0, as the catalogue of the Miljøportal lists).
pub const CREDIT_NATURA: &str = "Kilde: Miljøstyrelsen, Natura 2000 (CC0 1.0)";

/// The credit line of the ancient monuments.
pub const CREDIT_HERITAGE: &str = "Kilde: Slots- og Kulturstyrelsen, Fund og Fortidsminder";

/// The GeoServer of the Natura 2000 areas.
pub(crate) const NATURA_WFS: &str = "https://arealeditering-dist-geo.miljoeportal.dk/geoserver/wfs";

/// The GeoServer of the protected ancient monuments.
pub(crate) const HERITAGE_WFS: &str = "https://www.kulturarv.dk/ffgeoserver/public/wfs";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The most features of one layer one map reads.
const MAX_FEATURES: usize = 10_000;

/// The kind the notes give an ancient monument: the notes count the findings of one kind.
const MONUMENT_KIND: &str = "Fredet fortidsminde";

/// The sources of Denmark.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(Natura {
            info: PermitSourceInfo {
                key: "mst-natura2000",
                label: Wording {
                    en: "Miljøstyrelsen (Natura 2000)",
                    de: "Miljøstyrelsen (Natura 2000)",
                },
                what: Wording {
                    en: "Natura 2000 habitat and bird protection areas",
                    de: "Natura-2000-Habitat- und Vogelschutzgebiete",
                },
                credit: CREDIT_NATURA,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the conservation orders (fredninger), the national parks, the \
                         protected nature (§ 3 areas) and the forest reserves are not in this \
                         source",
                    de: "die Naturschutzverfügungen (Fredninger), die Nationalparks, die \
                         geschützte Natur (§-3-Flächen) und die Waldreservate stehen nicht in \
                         dieser Quelle",
                }),
                layers: &["habitat", "birds"],
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
        }),
        Box::new(Heritage {
            info: PermitSourceInfo {
                key: "slks-fortidsminder",
                label: Wording {
                    en: "Slots- og Kulturstyrelsen (Fund og Fortidsminder)",
                    de: "Slots- og Kulturstyrelsen (Fund og Fortidsminder)",
                },
                what: Wording {
                    en: "protected ancient monuments",
                    de: "geschützte Fortidsminder (Bodendenkmäler)",
                },
                credit: CREDIT_HERITAGE,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the listed buildings, the protection lines around the monuments and \
                         the sites that are not protected are not in this source; at most \
                         10 000 monuments of one kind are read",
                    de: "die geschützten Gebäude, die Schutzlinien um die Denkmäler und die \
                         nicht geschützten Fundstellen stehen nicht in dieser Quelle; von \
                         einer Art werden höchstens 10 000 Denkmäler gelesen",
                }),
                layers: &["areas", "points", "lines"],
                sections: &[PermitSection::Monuments],
                offices: None,
            },
        }),
    ]
}

/// The URL of the features of `type_name` at `service` inside `bbox` (WGS 84): the box latitude
/// first as the URN form takes it, the answer longitude first.
fn box_url(service: &str, type_name: &str, bbox: &Rect<f64>) -> String {
    format!(
        "{service}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}\
         &outputFormat=application/json&srsName=EPSG:4326&count={MAX_FEATURES}\
         &bbox={:.6},{:.6},{:.6},{:.6},urn:ogc:def:crs:EPSG::4326",
        bbox.min().y,
        bbox.min().x,
        bbox.max().y,
        bbox.max().x,
    )
}

/// The features of one answer. The service answers an error as XML.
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
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => Err(wrong("the answer is not a FeatureCollection".to_string())),
    }
}

/// The features of `type_name`, each cut down to its shape and the properties `keys`.
fn fetch_layer(
    fetcher: &dyn Fetcher,
    service: &str,
    type_name: &str,
    bbox: &Rect<f64>,
    part: &Path,
    keys: &[&str],
) -> Result<Vec<Value>, FetchError> {
    let url = box_url(service, type_name, bbox);
    let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
        read_page(&url, bytes)
    })?;
    Ok(features.into_iter().filter_map(|f| slim(f, keys)).collect())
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

/// A feature cut down to its shape and the properties `keys` that are there; a feature without a
/// shape is dropped.
fn slim(feature: Value, keys: &[&str]) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    for key in keys {
        if let Some(value) = property(&feature, key) {
            kept.insert((*key).to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The Natura 2000 areas of the Miljøstyrelsen.
struct Natura {
    info: PermitSourceInfo,
}

impl PermitSource for Natura {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Dk)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        ["dai:habitat_omr", "dai:fugle_bes_omr"]
            .iter()
            .map(|name| fetch_layer(fetcher, NATURA_WFS, name, bbox, part, &["Objektnavn"]))
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "habitat" && layer != "birds" {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind: ProtectedObjectKind::Natura2000Dk,
                        name: property(feature, "Objektnavn"),
                        citation: None,
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The protected ancient monuments of the Slots- og Kulturstyrelsen.
struct Heritage {
    info: PermitSourceInfo,
}

/// The keys the notes read of a monument.
const HERITAGE_KEYS: [&str; 1] = ["url"];

/// The page of the monument in Fund og Fortidsminder, when the data give an address of the
/// publisher (the data write `http`, the site answers `https` too).
fn heritage_link(feature: &Value) -> Option<String> {
    let url = property(feature, "url")?;
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    rest.starts_with("www.kulturarv.dk/")
        .then(|| format!("https://{rest}"))
}

impl PermitSource for Heritage {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Dk)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        [
            "public:fundogfortidsminder_areal_fredet",
            "public:fundogfortidsminder_punkt_fredet",
            "public:fundogfortidsminder_linje_fredet",
        ]
        .iter()
        .map(|name| fetch_layer(fetcher, HERITAGE_WFS, name, bbox, part, &HERITAGE_KEYS))
        .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if !["areas", "points", "lines"].contains(&layer) {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::Monument {
                        kind: MONUMENT_KIND.to_string(),
                        link: heritage_link(feature),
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
            coord! { x: 12.500, y: 55.600 },
            coord! { x: 12.550, y: 55.640 },
        )
    }

    fn feature(properties: Value) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[12.50, 55.60], [12.55, 55.60], [12.55, 55.64], [12.50, 55.64], [12.50, 55.60]]]},
            "properties": properties,
        })
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features})).unwrap()
    }

    #[test]
    fn every_source_and_layer_has_a_plain_key_and_a_publisher_credit() {
        let sources = sources();
        assert_eq!(sources.len(), 2);
        for source in &sources {
            let info = source.info();
            assert!(plain_key(info.key), "{}", info.key);
            assert!(info.layers.iter().all(|l| plain_key(l)), "{}", info.key);
            assert!(info.credit.starts_with("Kilde: "), "{}", info.key);
            assert!(info.gaps.is_some(), "{}", info.key);
            assert_eq!(source.country(), Some(Country::Dk));
        }
        assert_eq!(sources[0].info().layers, &["habitat", "birds"]);
        assert_eq!(
            sources[0].info().sections,
            &[PermitSection::ProtectedObjects]
        );
        assert_eq!(sources[1].info().layers, &["areas", "points", "lines"]);
        assert_eq!(sources[1].info().sections, &[PermitSection::Monuments]);
    }

    #[test]
    fn a_box_goes_latitude_first_and_the_answer_comes_longitude_first() {
        let url = box_url(NATURA_WFS, "dai:habitat_omr", &rect());
        assert!(url.starts_with(NATURA_WFS), "{url}");
        assert!(url.contains("TYPENAMES=dai:habitat_omr&"), "{url}");
        assert!(url.contains("srsName=EPSG:4326&"), "{url}");
        assert!(url.contains("count=10000&"), "{url}");
        assert!(url.contains("outputFormat=application/json"), "{url}");
        assert!(
            url.ends_with(
                "bbox=55.600000,12.500000,55.640000,12.550000,urn:ogc:def:crs:EPSG::4326"
            ),
            "{url}"
        );
    }

    /// The services need no key, so their hosts are not the Datafordeler hosts and carry none.
    #[test]
    fn the_hosts_of_the_services_are_named_by_the_adapter() {
        for (url, host) in [
            (NATURA_WFS, "arealeditering-dist-geo.miljoeportal.dk"),
            (HERITAGE_WFS, "www.kulturarv.dk"),
        ] {
            assert!(url.starts_with(&format!("https://{host}/")), "{url}");
            assert!(crate::denmark::HOSTS.contains(&host), "{host}");
        }
    }

    #[test]
    fn a_natura_2000_area_is_a_protected_object_with_its_name() {
        let source = &sources()[0];
        let kept = slim(
            feature(json!({"Objektnavn": " Vestamager ", "Loc_ident": "SAC127", "Site_nr": 127})),
            &["Objektnavn"],
        )
        .unwrap();
        assert_eq!(kept["properties"], json!({"Objektnavn": "Vestamager"}));
        for layer in ["habitat", "birds"] {
            let found = source.findings(layer, std::slice::from_ref(&kept));
            assert_eq!(found.len(), 1, "{layer}");
            assert!(matches!(
                &found[0].kind,
                FindingKind::ProtectedObject {
                    kind: ProtectedObjectKind::Natura2000Dk,
                    name: Some(name),
                    citation: None,
                } if name == "Vestamager"
            ));
        }
        assert!(source.findings("other", &[kept]).is_empty());
        // An area without a name is still an area.
        let found = source.findings("habitat", &[feature(json!({}))]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::ProtectedObject { name: None, .. }
        ));
    }

    #[test]
    fn a_monument_is_one_kind_with_the_page_of_the_publisher() {
        let source = &sources()[1];
        let monument = feature(json!({
            "url": "http://www.kulturarv.dk/fundogfortidsminder/Lokalitet/94843/",
        }));
        for layer in ["areas", "points", "lines"] {
            let found = source.findings(layer, std::slice::from_ref(&monument));
            assert!(
                matches!(
                    &found[0].kind,
                    FindingKind::Monument { kind, link: Some(link) }
                        if kind == "Fredet fortidsminde"
                            && link == "https://www.kulturarv.dk/fundogfortidsminder/Lokalitet/94843/"
                ),
                "{layer}"
            );
        }
        assert!(source.findings("other", &[monument]).is_empty());
    }

    #[test]
    fn only_an_address_of_the_publisher_is_a_link() {
        let link = |url: &str| heritage_link(&feature(json!({"url": url})));
        assert_eq!(
            link("https://www.kulturarv.dk/x/1").as_deref(),
            Some("https://www.kulturarv.dk/x/1")
        );
        assert_eq!(
            link("http://www.kulturarv.dk/x/1").as_deref(),
            Some("https://www.kulturarv.dk/x/1")
        );
        assert_eq!(link("http://example.org/x"), None);
        assert_eq!(link("www.kulturarv.dk/x"), None);
        assert_eq!(link("ftp://www.kulturarv.dk/x"), None);
        assert_eq!(heritage_link(&feature(json!({}))), None);
    }

    #[test]
    fn an_answer_that_is_no_geojson_is_an_error_with_its_start() {
        let url = "https://www.kulturarv.dk/x";
        let error = read_page(url, b"<?xml version='1.0'?><ExceptionReport/>").unwrap_err();
        assert!(error.to_string().contains("not GeoJSON"), "{error}");
        assert!(error.to_string().contains("ExceptionReport"), "{error}");
        let error = read_page(url, b"{\"type\": \"x\"}").unwrap_err();
        assert!(error.to_string().contains("FeatureCollection"), "{error}");
    }

    #[test]
    fn a_feature_without_a_shape_is_dropped() {
        let bare = json!({"type": "Feature", "geometry": null, "properties": {"Objektnavn": "x"}});
        assert!(slim(bare, &["Objektnavn"]).is_none());
        let missing = json!({"type": "Feature", "properties": {}});
        assert!(slim(missing, &["Objektnavn"]).is_none());
    }

    #[test]
    fn a_finding_needs_a_readable_shape() {
        let broken = json!({"type": "Feature", "geometry": {"type": "Nope"}, "properties": {}});
        assert!(
            sources()[0]
                .findings("habitat", std::slice::from_ref(&broken))
                .is_empty()
        );
        assert!(
            sources()[1]
                .findings("points", std::slice::from_ref(&broken))
                .is_empty()
        );
    }

    #[test]
    fn the_natura_source_reads_habitats_and_birds_in_that_order() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{NATURA_WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=dai:habitat_omr"),
            collection(vec![feature(json!({"Objektnavn": "A"}))]),
        );
        fetcher.insert_prefix(
            &format!("{NATURA_WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=dai:fugle_bes_omr"),
            collection(vec![
                feature(json!({"Objektnavn": "B"})),
                feature(json!({"Objektnavn": "C"})),
            ]),
        );
        let dir = tempfile::tempdir().unwrap();
        let layers = sources()[0]
            .fetch(&fetcher, &rect(), &dir.path().join("a.part"))
            .unwrap();
        assert_eq!((layers[0].len(), layers[1].len()), (1, 2));
    }

    #[test]
    fn the_heritage_source_reads_areas_points_and_lines_in_that_order() {
        let fetcher = MapFetcher::default();
        for (name, count) in [("areal", 1), ("punkt", 2), ("linje", 3)] {
            fetcher.insert_prefix(
                &format!("{HERITAGE_WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=public:fundogfortidsminder_{name}_fredet"),
                collection((0..count).map(|_| feature(json!({}))).collect()),
            );
        }
        let dir = tempfile::tempdir().unwrap();
        let layers = sources()[1]
            .fetch(&fetcher, &rect(), &dir.path().join("a.part"))
            .unwrap();
        assert_eq!(layers.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[test]
    fn a_failing_service_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.failing.borrow_mut().push(NATURA_WFS.to_string());
        let dir = tempfile::tempdir().unwrap();
        assert!(
            sources()[0]
                .fetch(&fetcher, &rect(), &dir.path().join("a.part"))
                .is_err()
        );
    }
}
