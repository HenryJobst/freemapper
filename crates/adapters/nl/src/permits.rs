// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of the Netherlands (ADR 0268): the Natura 2000 areas (RVO), the
//! provinces and municipalities (CBS) and the protected monuments and townscapes (RCE), all served
//! by the WFS of PDOK on `service.pdok.nl`, a host the adapter asks already. The services are open,
//! need no login and answer GeoJSON.
//!
//! Two quirks shape the request:
//!
//! - A box is asked as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`: the short form
//!   `lon,lat,lon,lat,EPSG:4326` finds nothing at PDOK. With `srsName=EPSG:4326` the shapes
//!   come back longitude first in WGS 84; without it they come in RD New.
//! - The monument points are limited to 1000 a page, and a town holds many more, so they are
//!   read page by page up to the first empty one (`POINT_PAGES` at most); a short page is not
//!   the last.

use freemapper_sources::geojson_page::property;
use freemapper_sources::layer_source::{Layer, LayerSource, Request, keys};

use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitSection, PermitSource, PermitSourceInfo, Wording,
};
use serde_json::Value;

/// The credit line of the Natura 2000 areas (public domain mark).
pub const CREDIT_NATURA: &str = "Bron: RVO, Natura 2000, via PDOK (Public Domain Mark 1.0)";

/// The credit line of the provinces and municipalities (CC BY 4.0).
pub const CREDIT_UNITS: &str = "Bron: CBS, Gebiedsindelingen, via PDOK (CC BY 4.0)";

/// The credit line of the protected monuments and townscapes (CC BY 4.0).
pub const CREDIT_HERITAGE: &str = "Bron: Rijksdienst voor het Cultureel Erfgoed, Beschermde gebieden cultuurhistorie, via PDOK (CC BY 4.0)";

/// The WFS of the Natura 2000 areas.
pub(crate) const NATURA_WFS: &str = "https://service.pdok.nl/rvo/natura2000/wfs/v1_0";

/// The WFS of the administrative units of the year of the data.
pub(crate) const UNITS_WFS: &str = "https://service.pdok.nl/cbs/gebiedsindelingen/2026/wfs/v1_0";

/// The WFS of the protected monuments and townscapes.
pub(crate) const HERITAGE_WFS: &str =
    "https://service.pdok.nl/rce/beschermde-gebieden-cultuurhistorie/wfs/v1_0";

/// The most monument points one page holds.
const PAGE: usize = 1000;

/// The most pages of monument points one map reads: 10 000 points.
const POINT_PAGES: usize = 10;

/// The sources of the Netherlands.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(LayerSource {
            info: PermitSourceInfo {
                key: "rvo-natura2000",
                label: Wording {
                    en: "RVO (Natura 2000)",
                    de: "RVO (Natura 2000)",
                },
                what: Wording {
                    en: "Natura 2000 areas",
                    de: "Natura-2000-Gebiete",
                },
                credit: CREDIT_NATURA,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the national parks and nature reserves outside Natura 2000, the \
                         Nature Network Netherlands and the protected nature monuments are \
                         not in this source",
                    de: "die Nationalparks und Naturschutzgebiete außerhalb von Natura 2000, \
                         das Natuurnetwerk Nederland und die geschützten Naturdenkmäler \
                         stehen nicht in dieser Quelle",
                }),
                layers: &NATURA_KEYS,
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
            country: Country::Nl,
            layers: &NATURA_LAYERS,
        }),
        Box::new(LayerSource {
            info: PermitSourceInfo {
                key: "cbs-gebiedsindelingen",
                label: Wording {
                    en: "CBS (Gebiedsindelingen)",
                    de: "CBS (Gebiedsindelingen)",
                },
                what: Wording {
                    en: "provinces and municipalities",
                    de: "Provinzen und Gemeinden",
                },
                credit: CREDIT_UNITS,
                note: None,
                sampled: false,
                gaps: None,
                layers: &UNIT_KEYS,
                sections: &[PermitSection::AdminUnits],
                offices: None,
            },
            country: Country::Nl,
            layers: &UNIT_LAYERS,
        }),
        Box::new(LayerSource {
            info: PermitSourceInfo {
                key: "rce-beschermde-gebieden",
                label: Wording {
                    en: "Rijksdienst voor het Cultureel Erfgoed (RCE)",
                    de: "Rijksdienst voor het Cultureel Erfgoed (RCE)",
                },
                what: Wording {
                    en: "national monuments, protected townscapes and villages and world \
                         heritage",
                    de: "Rijksmonumente, geschützte Stadt- und Dorfbilder und Welterbe",
                },
                credit: CREDIT_HERITAGE,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "monuments of a province or a municipality and archaeological sites \
                         are not in this source; at most 10 000 monuments of one map are \
                         read",
                    de: "Denkmäler einer Provinz oder Gemeinde und archäologische Stätten \
                         stehen nicht in dieser Quelle; von einer Karte werden höchstens \
                         10 000 Denkmäler gelesen",
                }),
                layers: &HERITAGE_LAYER_KEYS,
                sections: &[PermitSection::Monuments],
                offices: None,
            },
            country: Country::Nl,
            layers: &HERITAGE_LAYERS,
        }),
    ]
}

fn natura(feature: &Value) -> Option<FindingKind> {
    Some(FindingKind::ProtectedObject {
        kind: crate::kinds::NATURA2000_NL,
        name: property(feature, "naamN2K"),
        citation: None,
    })
}

fn unit(feature: &Value, level: AdminUnitLevel) -> Option<FindingKind> {
    Some(FindingKind::AdminUnit {
        level,
        name: property(feature, "statnaam")?,
        code: property(feature, "statcode").unwrap_or_default(),
    })
}

fn province(feature: &Value) -> Option<FindingKind> {
    unit(feature, AdminUnitLevel::Region)
}

fn municipality(feature: &Value) -> Option<FindingKind> {
    unit(feature, AdminUnitLevel::Municipality)
}

/// The keys the notes read of a monument or an area.
const HERITAGE_KEYS: [&str; 3] = ["namespace", "text", "ciCitation"];

/// The kind of a monument as the notes name it, from the data set its record belongs to.
fn heritage_kind(namespace: Option<&str>) -> &'static str {
    match namespace {
        Some("nlps-rijksmonumenten") => "Rijksmonument",
        Some("nlps-stadsendorpsgezichten") => "Beschermd stads- of dorpsgezicht",
        Some("nlps-werelderfgoed") => "Werelderfgoed",
        _ => "Beschermd erfgoed",
    }
}

/// The kind with the name in brackets for an area ("Beschermd stads- of dorpsgezicht (Utrecht)").
/// A single monument is named by its kind alone: the notes count the findings of one kind, and a
/// name each would split a town's 150 monuments into 150 lines.
fn heritage_label(feature: &Value, named: bool) -> String {
    let kind = heritage_kind(property(feature, "namespace").as_deref());
    match property(feature, "text") {
        Some(name) if named => format!("{kind} ({name})"),
        _ => kind.to_string(),
    }
}

/// The link to the entry in the register, when the data give an address of the RCE.
fn heritage_link(feature: &Value) -> Option<String> {
    property(feature, "ciCitation").filter(|link| link.starts_with("https://"))
}

fn monument(feature: &Value, named: bool) -> Option<FindingKind> {
    Some(FindingKind::Monument {
        kind: heritage_label(feature, named),
        link: heritage_link(feature),
    })
}

fn area(feature: &Value) -> Option<FindingKind> {
    monument(feature, true)
}

fn point(feature: &Value) -> Option<FindingKind> {
    monument(feature, false)
}

const NATURA_LAYERS: [Layer; 1] = [Layer {
    key: "natura2000",
    requests: &[Request::Wfs {
        service: NATURA_WFS,
        type_name: "natura2000:natura2000",
        count: None,
    }],
    keep: &["naamN2K"],
    finding: natura,
}];
const NATURA_KEYS: [&str; 1] = keys(&NATURA_LAYERS);

const UNIT_LAYERS: [Layer; 2] = [
    Layer {
        key: "provincies",
        requests: &[Request::Wfs {
            service: UNITS_WFS,
            type_name: "gebiedsindelingen:provincie_gegeneraliseerd",
            count: None,
        }],
        keep: &["statnaam", "statcode"],
        finding: province,
    },
    Layer {
        key: "gemeenten",
        requests: &[Request::Wfs {
            service: UNITS_WFS,
            type_name: "gebiedsindelingen:gemeente_gegeneraliseerd",
            count: None,
        }],
        keep: &["statnaam", "statcode"],
        finding: municipality,
    },
];
const UNIT_KEYS: [&str; 2] = keys(&UNIT_LAYERS);

const HERITAGE_LAYERS: [Layer; 2] = [
    Layer {
        key: "areas",
        requests: &[Request::Wfs {
            service: HERITAGE_WFS,
            type_name: "ps-ch:rce_inspire_polygons",
            count: None,
        }],
        keep: &HERITAGE_KEYS,
        finding: area,
    },
    Layer {
        key: "monuments",
        requests: &[Request::WfsPages {
            service: HERITAGE_WFS,
            type_name: "ps-ch:rce_inspire_points",
            page: PAGE,
            max_pages: POINT_PAGES,
            what: "monument points",
        }],
        keep: &HERITAGE_KEYS,
        finding: point,
    },
];
const HERITAGE_LAYER_KEYS: [&str; 2] = keys(&HERITAGE_LAYERS);

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::permits::plain_key;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;

    use super::*;
    use freemapper_sources::geojson_page::{read_page, slim};
    use freemapper_sources::layer_source::wfs_geojson_url;
    use geo_types::Rect;

    fn box_url(service: &str, type_name: &str, bbox: &Rect<f64>, start: usize) -> String {
        wfs_geojson_url(service, type_name, bbox, &format!("startIndex={start}"))
    }
    use serde_json::json;

    fn rect() -> Rect<f64> {
        Rect::new(
            coord! { x: 5.100, y: 52.080 },
            coord! { x: 5.130, y: 52.100 },
        )
    }

    fn feature(properties: Value) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[5.10, 52.08], [5.13, 52.08], [5.13, 52.10], [5.10, 52.10], [5.10, 52.08]]]},
            "properties": properties,
        })
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features})).unwrap()
    }

    fn point(namespace: &str, text: &str) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Point", "coordinates": [5.12, 52.09]},
            "properties": {"namespace": namespace, "text": text,
                "ciCitation": "https://monumentenregister.cultureelerfgoed.nl/monumenten/1",
                "localid": "1.00"},
        })
    }

    #[test]
    fn every_source_and_layer_has_a_plain_key_and_a_publisher_credit() {
        let sources = sources();
        assert_eq!(sources.len(), 3);
        for source in &sources {
            let info = source.info();
            assert!(plain_key(info.key), "{}", info.key);
            assert!(info.layers.iter().all(|l| plain_key(l)), "{}", info.key);
            assert!(info.credit.starts_with("Bron: "), "{}", info.key);
            assert_eq!(source.country(), Some(Country::Nl));
        }
        assert_eq!(sources[0].info().layers, &["natura2000"]);
        assert_eq!(sources[1].info().layers, &["provincies", "gemeenten"]);
        assert_eq!(sources[2].info().layers, &["areas", "monuments"]);
    }

    #[test]
    fn a_box_goes_latitude_first_and_the_answer_comes_longitude_first() {
        let url = box_url(NATURA_WFS, "natura2000:natura2000", &rect(), 2000);
        assert!(url.starts_with(NATURA_WFS), "{url}");
        assert!(url.contains("typeNames=natura2000:natura2000&"), "{url}");
        assert!(url.contains("srsName=EPSG:4326&"), "{url}");
        assert!(url.contains("startIndex=2000&"), "{url}");
        assert!(url.contains("outputFormat=application/json"), "{url}");
        assert!(
            url.ends_with("bbox=52.080000,5.100000,52.100000,5.130000,urn:ogc:def:crs:EPSG::4326"),
            "{url}"
        );
    }

    #[test]
    fn the_hosts_of_the_services_are_one_the_adapter_names() {
        for url in [NATURA_WFS, UNITS_WFS, HERITAGE_WFS] {
            assert!(url.starts_with("https://service.pdok.nl/"), "{url}");
        }
        assert!(crate::netherlands::HOSTS.contains(&"service.pdok.nl"));
    }

    #[test]
    fn a_natura_2000_area_is_a_protected_object_with_its_name() {
        let source = &sources()[0];
        let kept = slim(
            feature(json!({"naamN2K": "Veluwe", "sitecodeV": "NL3009017", "nr": 57})),
            &["naamN2K"],
        )
        .unwrap();
        assert_eq!(kept["properties"], json!({"naamN2K": "Veluwe"}));
        let found = source.findings("natura2000", &[kept]);
        assert_eq!(found.len(), 1);
        assert!(matches!(
            &found[0].kind,
            FindingKind::ProtectedObject {
                kind,
                name: Some(name),
                citation: None,
            } if name == "Veluwe" && *kind == crate::kinds::NATURA2000_NL
        ));
        assert!(source.findings("other", &[feature(json!({}))]).is_empty());
    }

    #[test]
    fn a_province_is_a_region_and_a_municipality_a_municipality() {
        let source = &sources()[1];
        let province = feature(json!({"statnaam": "Utrecht", "statcode": "PV26"}));
        let town = feature(json!({"statnaam": "Utrecht", "statcode": "GM0344"}));
        let found = source.findings("provincies", &[province]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::AdminUnit { level: AdminUnitLevel::Region, name, code }
                if name == "Utrecht" && code == "PV26"
        ));
        let found = source.findings("gemeenten", std::slice::from_ref(&town));
        assert!(matches!(
            &found[0].kind,
            FindingKind::AdminUnit { level: AdminUnitLevel::Municipality, code, .. }
                if code == "GM0344"
        ));
        assert!(source.findings("buurten", &[town]).is_empty());
        // A unit without a name is no finding.
        assert!(
            source
                .findings("gemeenten", &[feature(json!({"statcode": "GM1"}))])
                .is_empty()
        );
    }

    #[test]
    fn a_monument_names_its_kind_its_name_and_its_entry() {
        let source = &sources()[2];
        let gezicht = feature(json!({
            "namespace": "nlps-stadsendorpsgezichten", "text": "Utrecht",
            "ciCitation": "https://kennis.cultureelerfgoed.nl/index.php/Gezicht/1657",
        }));
        let found = source.findings("areas", &[gezicht]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::Monument { kind, link: Some(link) }
                if kind == "Beschermd stads- of dorpsgezicht (Utrecht)"
                    && link.ends_with("/Gezicht/1657")
        ));
        // A monument without a name is named by its kind alone, and an entry that is no https
        // address is not linked.
        let bare = feature(json!({"namespace": "nlps-rijksmonumenten", "ciCitation": "x"}));
        // A monument point is named by its kind alone, an area with its name.
        let named = feature(json!({"namespace": "nlps-rijksmonumenten", "text": "Domplein"}));
        let found = source.findings("monuments", std::slice::from_ref(&named));
        assert!(matches!(
            &found[0].kind,
            FindingKind::Monument { kind, .. } if kind == "Rijksmonument"
        ));
        let found = source.findings("areas", &[named]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::Monument { kind, .. } if kind == "Rijksmonument (Domplein)"
        ));
        let found = source.findings("monuments", &[bare]);
        assert!(matches!(
            &found[0].kind,
            FindingKind::Monument { kind, link: None } if kind == "Rijksmonument"
        ));
        for (namespace, kind) in [
            ("nlps-werelderfgoed", "Werelderfgoed"),
            ("nlps-iets-nieuws", "Beschermd erfgoed"),
        ] {
            assert_eq!(heritage_kind(Some(namespace)), kind);
        }
        assert_eq!(heritage_kind(None), "Beschermd erfgoed");
        assert!(source.findings("units", &[feature(json!({}))]).is_empty());
    }

    #[test]
    fn an_answer_that_is_no_geojson_is_an_error_with_its_start() {
        let url = "https://service.pdok.nl/x";
        let error = read_page(url, b"<?xml version='1.0'?><ExceptionReport/>").unwrap_err();
        assert!(error.to_string().contains("not GeoJSON"), "{error}");
        assert!(error.to_string().contains("ExceptionReport"), "{error}");
        let error = read_page(url, b"{\"type\": \"x\"}").unwrap_err();
        assert!(error.to_string().contains("FeatureCollection"), "{error}");
    }

    #[test]
    fn a_feature_without_a_shape_is_dropped() {
        let bare = json!({"type": "Feature", "geometry": null, "properties": {"statnaam": "x"}});
        assert!(slim(bare, &["statnaam"]).is_none());
    }

    #[test]
    fn the_source_reads_the_layers_in_the_order_it_names() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            NATURA_WFS,
            collection(vec![feature(json!({"naamN2K": "Veluwe"}))]),
        );
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join("a.part");
        let layers = sources()[0].fetch(&fetcher, &rect(), &part).unwrap();
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].len(), 1);

        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{UNITS_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=gebiedsindelingen:provincie"),
            collection(vec![feature(json!({"statnaam": "Utrecht", "statcode": "PV26"}))]),
        );
        fetcher.insert_prefix(
            &format!("{UNITS_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=gebiedsindelingen:gemeente"),
            collection(vec![
                feature(json!({"statnaam": "Utrecht", "statcode": "GM0344"})),
                feature(json!({"statnaam": "De Bilt", "statcode": "GM0310"})),
            ]),
        );
        let layers = sources()[1].fetch(&fetcher, &rect(), &part).unwrap();
        assert_eq!(layers.len(), 2);
        assert_eq!((layers[0].len(), layers[1].len()), (1, 2));
    }

    #[test]
    fn monument_points_are_read_page_by_page_until_an_empty_page() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{HERITAGE_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=ps-ch:rce_inspire_polygons"),
            collection(vec![feature(json!({"namespace": "nlps-werelderfgoed"}))]),
        );
        let full: Vec<Value> = (0..PAGE)
            .map(|_| point("nlps-rijksmonumenten", ""))
            .collect();
        let points = "typeNames=ps-ch:rce_inspire_points";
        let url = |page: usize| box_url(HERITAGE_WFS, "ps-ch:rce_inspire_points", &rect(), page);
        fetcher.insert(&url(0), collection(full.clone()));
        fetcher.insert(&url(PAGE), collection(full));
        fetcher.insert(
            &url(2 * PAGE),
            collection(vec![point("nlps-rijksmonumenten", "")]),
        );
        fetcher.insert(&url(3 * PAGE), collection(Vec::new()));
        let dir = tempfile::tempdir().unwrap();
        let layers = sources()[2]
            .fetch(&fetcher, &rect(), &dir.path().join("a.part"))
            .unwrap();
        assert_eq!(layers[0].len(), 1);
        assert_eq!(layers[1].len(), 2 * PAGE + 1);
        let asked = fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.contains(points))
            .count();
        assert_eq!(asked, 4);
    }

    #[test]
    fn the_points_stop_at_the_page_limit() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{HERITAGE_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=ps-ch:rce_inspire_polygons"),
            collection(Vec::new()),
        );
        let full: Vec<Value> = (0..PAGE)
            .map(|_| point("nlps-rijksmonumenten", ""))
            .collect();
        fetcher.insert_prefix(
            &format!("{HERITAGE_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=ps-ch:rce_inspire_points"),
            collection(full),
        );
        let dir = tempfile::tempdir().unwrap();
        let layers = sources()[2]
            .fetch(&fetcher, &rect(), &dir.path().join("a.part"))
            .unwrap();
        assert_eq!(layers[1].len(), POINT_PAGES * PAGE);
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
