// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of Estonia (ADR 0323): the protected areas of the Estonian
//! Nature Information System (EELIS), the cultural monuments of the National Heritage Board and
//! the municipalities of the Land and Spatial Development Board. All three are layers of the
//! public GeoServer that also serves ETAK; none needs a key.
//!
//! A box is asked as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`; with `srsName=EPSG:4326`
//! the shapes come back longitude first.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    ProtectedObjectKind, Wording,
};
use freemapper_sources::geojson_page::{geometry_of, property, read_page, slim};
use geo_types::Rect;
use serde_json::Value;

/// The credit line of the protected areas (CC BY 4.0, as the layers state it).
pub const CREDIT_NATURE: &str = "EELIS (Eesti looduse infosüsteem), Keskkonnaagentuur (CC BY 4.0)";

/// The credit line of the cultural monuments.
pub const CREDIT_HERITAGE: &str =
    "Kultuurimälestiste register, Muinsuskaitseamet; Maa- ja Ruumiamet (CC BY 4.0)";

/// The credit line of the municipalities.
pub const CREDIT_UNITS: &str = "Haldus- ja asustusjaotus, Maa- ja Ruumiamet (CC BY 4.0)";

/// The public GeoServer.
pub(crate) const WFS: &str = "https://gsavalik.envir.ee/geoserver/wfs";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The most features of one layer one map reads.
const MAX_FEATURES: usize = 10_000;

/// The Natura 2000 areas: the sites of the habitats and of the birds directive.
const NATURA_LAYERS: [&str; 2] = ["eelis:kr_loodusala", "eelis:kr_linnuala"];

/// The national and local protected areas and the single protected objects of nature.
const RESERVE_LAYERS: [&str; 4] = [
    "eelis:kr_kaitseala",
    "eelis:kr_hoiuala",
    "eelis:kr_yksikobjektid",
    "eelis:kr_kohalik_objekt",
];

/// The immovable monuments and the heritage conservation areas of the register.
const MONUMENT_LAYER: &str = "muinsuskaitse:kpo_malestised";

/// The municipalities, each with the county it lies in.
const UNITS_LAYER: &str = "ehak:omavalitsuste_piirid";

/// The sources of Estonia.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(Nature {
            info: PermitSourceInfo {
                key: "eelis-kaitsealad",
                label: Wording {
                    en: "Estonian Nature Information System (protected areas)",
                    de: "Estnisches Naturinformationssystem EELIS (Schutzgebiete)",
                },
                what: Wording {
                    en: "Natura 2000 areas, protected areas, limited-conservation areas and \
                         protected single objects of nature",
                    de: "Natura-2000-Gebiete, Schutzgebiete, Gebiete mit eingeschränktem Schutz \
                         und geschützte Einzelobjekte der Natur",
                },
                credit: CREDIT_NATURE,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the habitats of protected species and the owners of forest (the state's \
                         RMK and private) are not in this source",
                    de: "die Lebensräume geschützter Arten und die Waldeigentümer (staatliche RMK \
                         und Private) stehen nicht in dieser Quelle",
                }),
                layers: &["natura", "reserves"],
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
        }),
        Box::new(Heritage {
            info: PermitSourceInfo {
                key: "muinsus-malestised",
                label: Wording {
                    en: "National Heritage Board (cultural monuments)",
                    de: "Muinsuskaitseamet (Kulturdenkmäler)",
                },
                what: Wording {
                    en: "immovable cultural monuments and heritage conservation areas",
                    de: "unbewegliche Kulturdenkmäler und Denkmalschutzgebiete",
                },
                credit: CREDIT_HERITAGE,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the protection zones around the monuments, the valuable buildings of \
                         plans and heritage that is not registered are not listed",
                    de: "die Schutzzonen um die Denkmäler, wertvolle Gebäude aus Plänen und \
                         nicht erfasstes Erbe werden nicht aufgeführt",
                }),
                layers: &["monuments"],
                sections: &[PermitSection::Monuments],
                offices: None,
            },
        }),
        Box::new(Units {
            info: PermitSourceInfo {
                key: "ehak-omavalitsused",
                label: Wording {
                    en: "Estonian administrative units",
                    de: "Estnische Verwaltungseinheiten",
                },
                what: Wording {
                    en: "counties and municipalities",
                    de: "Landkreise und Gemeinden",
                },
                credit: CREDIT_UNITS,
                note: None,
                sampled: false,
                gaps: None,
                layers: &["municipalities"],
                sections: &[PermitSection::AdminUnits],
                offices: None,
            },
        }),
    ]
}

/// The URL of the features of `type_name` inside `bbox` (WGS 84): the box latitude first as the
/// URN form takes it, the answer longitude first.
fn box_url(type_name: &str, bbox: &Rect<f64>) -> String {
    format!(
        "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames={type_name}\
         &outputFormat=application/json&srsName=EPSG:4326&count={MAX_FEATURES}\
         &bbox={:.6},{:.6},{:.6},{:.6},urn:ogc:def:crs:EPSG::4326",
        bbox.min().y,
        bbox.min().x,
        bbox.max().y,
        bbox.max().x,
    )
}

/// The features of the layers `names`, each cut down to its shape and the properties `keys`.
fn fetch_layers(
    fetcher: &dyn Fetcher,
    names: &[&str],
    bbox: &Rect<f64>,
    part: &Path,
    keys: &[&str],
) -> Result<Vec<Value>, FetchError> {
    let mut all = Vec::new();
    for name in names {
        let url = box_url(name, bbox);
        let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
            read_page(&url, bytes)
        })?;
        all.extend(features.into_iter().filter_map(|f| slim(f, keys)));
    }
    Ok(all)
}

/// The protected areas of EELIS.
struct Nature {
    info: PermitSourceInfo,
}

impl PermitSource for Nature {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Ee)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        [&NATURA_LAYERS[..], &RESERVE_LAYERS[..]]
            .iter()
            .map(|layers| fetch_layers(fetcher, layers, bbox, part, &["nimi"]))
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let kind = match layer {
            "natura" => ProtectedObjectKind::Natura2000Ee,
            "reserves" => ProtectedObjectKind::ProtectedAreaEe,
            _ => return Vec::new(),
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind,
                        name: property(feature, "nimi"),
                        citation: None,
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The cultural monuments of the register.
struct Heritage {
    info: PermitSourceInfo,
}

/// The page of the monument in the register, from its number; the address the data carry is an
/// HTML link over `http`.
fn register_link(feature: &Value) -> Option<String> {
    let number = property(feature, "vk_registrinumber")?;
    number
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| format!("https://register.muinas.ee/?menuID=monument&action=view&id={number}"))
}

impl PermitSource for Heritage {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Ee)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let keys = ["tyyp_nimi", "vk_registrinumber"];
        Ok(vec![fetch_layers(
            fetcher,
            &[MONUMENT_LAYER],
            bbox,
            part,
            &keys,
        )?])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "monuments" {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::Monument {
                        kind: property(feature, "tyyp_nimi")
                            .unwrap_or_else(|| "Kultuurimälestis".to_string()),
                        link: register_link(feature),
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The municipalities and their counties.
struct Units {
    info: PermitSourceInfo,
}

impl PermitSource for Units {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Ee)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let keys = ["omavalitsus", "ehak_kood", "maakond", "maakond_kood"];
        Ok(vec![fetch_layers(
            fetcher,
            &[UNITS_LAYER],
            bbox,
            part,
            &keys,
        )?])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "municipalities" {
            return Vec::new();
        }
        let units = [
            (AdminUnitLevel::Region, "maakond", "maakond_kood"),
            (AdminUnitLevel::Municipality, "omavalitsus", "ehak_kood"),
        ];
        features
            .iter()
            .flat_map(|feature| {
                units.iter().filter_map(move |&(level, name, code)| {
                    Some(PermitFinding {
                        kind: FindingKind::AdminUnit {
                            level,
                            name: property(feature, name)?,
                            code: property(feature, code).unwrap_or_default(),
                        },
                        geometry: geometry_of(feature)?,
                    })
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
    use serde_json::json;

    use super::*;

    fn rect() -> Rect<f64> {
        Rect::new(coord! { x: 27.02, y: 58.09 }, coord! { x: 27.08, y: 58.13 })
    }

    fn feature(properties: Value) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[27.02, 58.09], [27.08, 58.09], [27.08, 58.13], [27.02, 58.09]]]},
            "properties": properties,
        })
    }

    fn served(properties: Value) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            WFS,
            serde_json::to_vec(
                &json!({"type": "FeatureCollection", "features": [feature(properties)]}),
            )
            .unwrap(),
        );
        fetcher
    }

    fn fetch(source: usize, fetcher: &MapFetcher) -> Vec<Vec<Value>> {
        let scratch = tempfile::tempdir().unwrap();
        sources()[source]
            .fetch(fetcher, &rect(), &scratch.path().join("part"))
            .unwrap()
    }

    #[test]
    fn three_sources_of_the_country_with_plain_keys_credits_and_gaps() {
        let sources = sources();
        let keys: Vec<_> = sources.iter().map(|s| s.info().key).collect();
        assert_eq!(
            keys,
            [
                "eelis-kaitsealad",
                "muinsus-malestised",
                "ehak-omavalitsused"
            ]
        );
        for source in &sources {
            let info = source.info();
            assert!(plain_key(info.key), "{}", info.key);
            assert!(info.layers.iter().all(|l| plain_key(l)), "{}", info.key);
            assert!(info.credit.contains("CC BY 4.0"), "{}", info.key);
            assert_eq!(source.country(), Some(Country::Ee));
        }
        assert_eq!(
            sources[0].info().sections,
            &[PermitSection::ProtectedObjects]
        );
        assert_eq!(sources[1].info().sections, &[PermitSection::Monuments]);
        assert_eq!(sources[2].info().sections, &[PermitSection::AdminUnits]);
        assert!(sources[0].info().gaps.is_some() && sources[1].info().gaps.is_some());
    }

    #[test]
    fn a_box_goes_latitude_first_and_asks_for_geojson_in_wgs_84() {
        let fetcher = served(json!({"nimi": "x"}));
        fetch(1, &fetcher);
        let url = fetcher.log.borrow()[0].clone();
        assert!(url.starts_with(WFS), "{url}");
        for part in [
            "typeNames=muinsuskaitse:kpo_malestised&",
            "outputFormat=application/json",
            "srsName=EPSG:4326",
            "count=10000",
            "bbox=58.090000,27.020000,58.130000,27.080000,urn:ogc:def:crs:EPSG::4326",
        ] {
            assert!(url.contains(part), "{part} {url}");
        }
    }

    #[test]
    fn natura_areas_and_the_others_are_two_layers_of_their_own_kind() {
        let fetcher = served(json!({"nimi": " Ahja jõe ürgoru ", "tyyp": "KMKA"}));
        let layers = fetch(0, &fetcher);
        assert_eq!((layers[0].len(), layers[1].len()), (2, 4));
        assert_eq!(fetcher.log.borrow().len(), 6);
        let source = &sources()[0];
        for (layer, features, want) in [
            ("natura", &layers[0], ProtectedObjectKind::Natura2000Ee),
            ("reserves", &layers[1], ProtectedObjectKind::ProtectedAreaEe),
        ] {
            match &source.findings(layer, features)[0].kind {
                FindingKind::ProtectedObject { kind, name, .. } => {
                    assert_eq!(*kind, want);
                    assert_eq!(name.as_deref(), Some("Ahja jõe ürgoru"));
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(source.findings("other", &layers[0]).is_empty());
    }

    #[test]
    fn a_monument_has_its_kind_and_the_page_of_its_number_in_the_register() {
        let fetcher = served(json!({"tyyp_nimi": "Ehitismälestis", "vk_registrinumber": "23802"}));
        let layers = fetch(1, &fetcher);
        let source = &sources()[1];
        match &source.findings("monuments", &layers[0])[0].kind {
            FindingKind::Monument { kind, link } => {
                assert_eq!(kind, "Ehitismälestis");
                assert_eq!(
                    link.as_deref(),
                    Some("https://register.muinas.ee/?menuID=monument&action=view&id=23802")
                );
            }
            other => panic!("{other:?}"),
        }
        // A number that is not one gives no link, and a kind that is missing the general word.
        let odd = [feature(json!({"vk_registrinumber": "1&x=2"}))];
        match &source.findings("monuments", &odd)[0].kind {
            FindingKind::Monument { kind, link } => {
                assert_eq!(kind, "Kultuurimälestis");
                assert_eq!(*link, None);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_municipality_brings_its_county() {
        let fetcher = served(json!({"omavalitsus": "Põlva vald", "ehak_kood": "0622",
            "maakond": "Põlva maakond", "maakond_kood": "0064"}));
        let layers = fetch(2, &fetcher);
        let found = sources()[2].findings("municipalities", &layers[0]);
        let units: Vec<_> = found
            .iter()
            .map(|f| match &f.kind {
                FindingKind::AdminUnit { level, name, code } => {
                    (*level, name.as_str(), code.as_str())
                }
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            units,
            [
                (AdminUnitLevel::Region, "Põlva maakond", "0064"),
                (AdminUnitLevel::Municipality, "Põlva vald", "0622"),
            ]
        );
    }
}
