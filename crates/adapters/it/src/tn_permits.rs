// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of Trentino (ADR 0334): the protected areas, the protected
//! buildings and sites and the municipalities of the Autonomous Province of Trento. The areas and
//! monuments are zipped shapefiles in UTM 32 for the whole province, kept in the shared cache;
//! the municipalities are a layer of the province's public GeoServer. None needs a key.
//!
//! A box is asked of the GeoServer as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`; with
//! `srsName=EPSG:4326` the shapes come back longitude first.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    Wording,
};
use freemapper_georef::crs::Crs;
use freemapper_sources::geojson_page::{geometry_of, property, read_page, slim};
use freemapper_sources::shape_zip::{cached_shape_records, record_feature, shape_records};
use freemapper_sources::shapefile::ShapeRecord;
use geo_types::Rect;
use serde_json::Value;

/// The credit line of the data of the province (CC BY 4.0).
pub const CREDIT: &str = "Provincia autonoma di Trento (CC BY 4.0)";

/// The zips of the province's catalogue, one per data set.
pub(crate) const ZIPS: &str = "https://siatservices.provincia.tn.it/idt/vector/p_TN_";

/// The public GeoServer.
pub(crate) const WFS: &str = "https://siat.provincia.tn.it/geoserver/wfs";

/// The municipalities.
const UNITS_LAYER: &str = "stem:ammcom";

/// The largest answer of the GeoServer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The sites of the habitats directive (ZSC) and of the birds directive (ZPS).
const NATURA: [&str; 2] = [
    "c743e9d8-7055-417e-a47b-269460a83d74",
    "39ca8500-d9d5-4a2f-b791-2f574372dea1",
];

/// The natural parks and the Trentino part of the Stelvio National Park.
const PARKS: &str = "19f69f91-e5bc-435b-840f-9be5a859002d";

/// The provincial nature reserves.
const RESERVES: &str = "ef4cc49b-83e0-44e8-95f6-44c8ad3ff271";

/// The plots of the protected buildings.
const BUILDINGS: &str = "dc61e7e4-54fe-432b-b3e2-a69e35bf61e0";

/// Further direct constraints, the archaeological sites among them.
const SITES: &str = "d07eb674-8444-4dac-b403-464fdac5249d";

/// The devices of [`SITES`] that protect; the others record that a thing was examined and found
/// without interest, or that a protection was withdrawn.
const PROTECTING: [&str; 5] = [
    "DICHIARAZIONE INTERESSE CULTURALE",
    "INDIVIDUAZIONE AREA DI RISPETTO",
    "MODIFICA AREA DI RISPETTO",
    "PRESENZA INTERESSE L. 364",
    "RICONOSCIMENTO IMPLICITO",
];

/// The sources of Trentino.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(Shapes {
            info: PermitSourceInfo {
                key: "pat-natura",
                label: Wording {
                    en: "Province of Trento (protected areas)",
                    de: "Provinz Trient (Schutzgebiete)",
                },
                what: Wording {
                    en: "Natura 2000 sites, natural parks, the national park and provincial \
                         nature reserves",
                    de: "Natura-2000-Gebiete, Naturparks, der Nationalpark und Naturreservate \
                         der Provinz",
                },
                credit: CREDIT,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the local reserves (riserve locali), the habitats of protected species \
                         and the owners of forest are not in this source",
                    de: "die örtlichen Reservate (riserve locali), die Lebensräume geschützter \
                         Arten und die Waldeigentümer stehen nicht in dieser Quelle",
                }),
                layers: &["natura", "parks", "reserves"],
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
            layers: &[&NATURA, &[PARKS], &[RESERVES]],
            kept: &["DENOMINAZI", "CODICE", "nome"],
            keeps: |_| true,
        }),
        Box::new(Shapes {
            info: PermitSourceInfo {
                key: "pat-beni-culturali",
                label: Wording {
                    en: "Province of Trento (cultural property)",
                    de: "Provinz Trient (Kulturgüter)",
                },
                what: Wording {
                    en: "the plots of protected buildings and further protected sites",
                    de: "Grundstücke geschützter Bauten und weitere geschützte Stätten",
                },
                credit: CREDIT,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the province has not mapped every constraint yet; indirect protection is \
                         listed only in part, and relics of the First World War, archaeology \
                         still in the ground and old public or church buildings protected by law \
                         alone are not listed",
                    de: "die Provinz hat noch nicht alle Bindungen kartiert; der mittelbare \
                         Schutz ist nur teilweise erfasst, und Zeugnisse des Ersten Weltkriegs, \
                         Funde im Boden und ältere öffentliche oder kirchliche Bauten, die allein \
                         kraft Gesetzes geschützt sind, fehlen",
                }),
                layers: &["monuments", "sites"],
                sections: &[PermitSection::Monuments],
                offices: None,
            },
            layers: &[&[BUILDINGS], &[SITES]],
            kept: &["spec_disp", "id_bene"],
            keeps: |record| {
                // The buildings table holds only protected plots; only the other one also
                // records negative results.
                record.fields.contains_key("tp_ogt")
                    || record
                        .fields
                        .get("spec_disp")
                        .is_none_or(|device| protects(device))
            },
        }),
        Box::new(Units {
            info: PermitSourceInfo {
                key: "pat-comuni",
                label: Wording {
                    en: "Province of Trento (municipalities)",
                    de: "Provinz Trient (Gemeinden)",
                },
                what: Wording {
                    en: "municipalities",
                    de: "Gemeinden",
                },
                credit: CREDIT,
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

/// Whether the device of a record of [`SITES`] protects.
fn protects(device: &str) -> bool {
    let device = device.trim();
    device.is_empty()
        || PROTECTING.contains(&device)
        || device.starts_with("BENI OGGETTO DI SPECIFICHE")
}

/// The address of the zip of the data set `id`.
fn zip_url(id: &str) -> String {
    format!("{ZIPS}{id}.zip")
}

/// A source of zipped shapefiles: each of its layers is read from one or more zips.
struct Shapes {
    info: PermitSourceInfo,
    /// The data sets of each layer of `info`, in its order.
    layers: &'static [&'static [&'static str]],
    /// The fields a stored feature keeps.
    kept: &'static [&'static str],
    keeps: fn(&ShapeRecord) -> bool,
}

impl Shapes {
    fn read(
        &self,
        records: impl Fn(&str) -> Result<Vec<ShapeRecord>, FetchError>,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.layers
            .iter()
            .map(|ids| {
                let mut features = Vec::new();
                for id in *ids {
                    features.extend(
                        records(&zip_url(id))?
                            .iter()
                            .filter(|r| (self.keeps)(r))
                            .filter_map(|r| record_feature(r, self.kept, Crs::Utm32)),
                    );
                }
                Ok(joined(features))
            })
            .collect()
    }
}

impl PermitSource for Shapes {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::It)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.read(|url| shape_records(fetcher, url, Crs::Utm32, bbox, part))
    }

    fn fetch_cached(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        cache: &CacheDir,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.read(|url| cached_shape_records(fetcher, url, Crs::Utm32, bbox, part, cache))
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: finding_kind(layer, feature)?,
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The features of one thing of the register (`id_bene`) and one device as one: the province has a
/// record for each cadastral plot, and the notes count monuments. Natura 2000 sites are listed once
/// by their code.
fn joined(features: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashMap<(String, Option<String>), usize> = HashMap::new();
    let mut sites: HashSet<String> = HashSet::new();
    for feature in features {
        // A site of both directives is in both files with the same extent.
        if property(&feature, "CODICE").is_some_and(|code| !sites.insert(code)) {
            continue;
        }
        let Some(id) = property(&feature, "id_bene") else {
            out.push(feature);
            continue;
        };
        match seen.entry((id, property(&feature, "spec_disp"))) {
            Entry::Vacant(free) => {
                free.insert(out.len());
                out.push(feature);
            }
            Entry::Occupied(first) => add_plot(&mut out[*first.get()], &feature),
        }
    }
    out
}

/// Adds the polygons of `plot` to the geometry of `feature`.
pub(crate) fn add_plot(feature: &mut Value, plot: &Value) {
    let polygons = |geometry: &Value| match geometry["type"].as_str() {
        Some("Polygon") => vec![geometry["coordinates"].clone()],
        _ => geometry["coordinates"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
    };
    let mut all = polygons(&feature["geometry"]);
    all.extend(polygons(&plot["geometry"]));
    feature["geometry"] = serde_json::json!({"type": "MultiPolygon", "coordinates": all});
}

/// What a stored feature of `layer` is.
fn finding_kind(layer: &str, feature: &Value) -> Option<FindingKind> {
    let object = |kind, name| {
        Some(FindingKind::ProtectedObject {
            kind,
            name,
            citation: None,
        })
    };
    let monument = |kind: &str| {
        Some(FindingKind::Monument {
            kind: kind.to_string(),
            link: None,
        })
    };
    match layer {
        "natura" => {
            let name =
                property(feature, "DENOMINAZI").map(|name| match property(feature, "CODICE") {
                    Some(code) => format!("{name} ({code})"),
                    None => name,
                });
            object(crate::kinds::NATURA2000_IT, name)
        }
        "parks" => object(crate::kinds::PARK_TN, property(feature, "nome")),
        "reserves" => object(crate::kinds::RESERVE_TN, property(feature, "nome")),
        "monuments" => monument("Bene architettonico"),
        "sites" => {
            let respect = property(feature, "spec_disp")
                .is_some_and(|device| device.contains("AREA DI RISPETTO"));
            monument(if respect {
                "Zona di rispetto"
            } else {
                "Sito con vincolo diretto"
            })
        }
        _ => None,
    }
}

/// The municipalities.
struct Units {
    info: PermitSourceInfo,
}

impl PermitSource for Units {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::It)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let url = format!(
            "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames={UNITS_LAYER}\
             &outputFormat=application/json&srsName=EPSG:4326\
             &bbox={:.6},{:.6},{:.6},{:.6},urn:ogc:def:crs:EPSG::4326",
            bbox.min().y,
            bbox.min().x,
            bbox.max().y,
            bbox.max().x,
        );
        let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
            read_page(&url, bytes)
        })?;
        Ok(vec![
            features
                .into_iter()
                .filter_map(|f| slim(f, &["descrizione"]))
                .collect(),
        ])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != "municipalities" {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::AdminUnit {
                        level: AdminUnitLevel::Municipality,
                        name: property(feature, "descrizione")?,
                        code: String::new(),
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
    use freemapper_georef::crs::LatLon;
    use freemapper_sources::shapefile::test_support::{Entry, shape_files};
    use freemapper_sources::testing::zip_of;
    use geo_types::coord;
    use serde_json::json;

    use super::*;

    /// A box around Arco.
    fn rect() -> Rect<f64> {
        Rect::new(coord! { x: 10.88, y: 45.91 }, coord! { x: 10.90, y: 45.93 })
    }

    /// A square of 100 m around a point inside [`rect`], in UTM 32.
    fn square() -> Vec<[f64; 2]> {
        let p = Crs::Utm32.forward(LatLon {
            lat: 45.92,
            lon: 10.89,
        });
        let (e, n) = (p.easting, p.northing);
        vec![
            [e, n],
            [e, n + 100.0],
            [e + 100.0, n + 100.0],
            [e + 100.0, n],
            [e, n],
        ]
    }

    fn zipped(fetcher: &MapFetcher, id: &str, fields: &[&[(&str, &str)]]) {
        let rings = [square()];
        let entries: Vec<Entry<'_>> = fields.iter().map(|f| (*f, &rings[..])).collect();
        let (shp, dbf) = shape_files(&entries);
        fetcher.insert(&zip_url(id), zip_of(&[("a.shp", &shp), ("a.dbf", &dbf)]));
    }

    fn fetch(source: usize, fetcher: &MapFetcher) -> Vec<Vec<Value>> {
        let scratch = tempfile::tempdir().unwrap();
        sources()[source]
            .fetch(fetcher, &rect(), &scratch.path().join("part"))
            .unwrap()
    }

    #[test]
    fn three_sources_of_italy_with_plain_keys_credits_and_gaps() {
        let sources = sources();
        let keys: Vec<_> = sources.iter().map(|s| s.info().key).collect();
        assert_eq!(keys, ["pat-natura", "pat-beni-culturali", "pat-comuni"]);
        for source in &sources {
            let info = source.info();
            assert!(plain_key(info.key), "{}", info.key);
            assert!(info.layers.iter().all(|l| plain_key(l)), "{}", info.key);
            assert!(info.credit.contains("CC BY 4.0"), "{}", info.key);
            assert_eq!(source.country(), Some(Country::It));
        }
        assert!(sources[0].info().gaps.is_some() && sources[1].info().gaps.is_some());
    }

    #[test]
    fn natura_sites_parks_and_reserves_are_layers_of_their_own_kind() {
        let fetcher = MapFetcher::default();
        zipped(
            &fetcher,
            NATURA[0],
            &[&[("CODICE", "IT3120020"), ("DENOMINAZI", "Palu' Longa")]],
        );
        zipped(&fetcher, NATURA[1], &[&[("DENOMINAZI", "Inghiaie")]]);
        zipped(
            &fetcher,
            PARKS,
            &[&[("nome", "PARCO NATURALE ADAMELLO BRENTA")]],
        );
        zipped(&fetcher, RESERVES, &[&[("nome", "CANNETO DI LEVICO")]]);
        let layers = fetch(0, &fetcher);
        let source = &sources()[0];
        let found =
            |layer: &str,
             i: usize|
             -> Vec<(freemapper_adapter_api::permits::ProtectedObjectKind, String)> {
                source
                    .findings(layer, &layers[i])
                    .into_iter()
                    .map(|f| match f.kind {
                        FindingKind::ProtectedObject { kind, name, .. } => (kind, name.unwrap()),
                        other => panic!("{other:?}"),
                    })
                    .collect()
            };
        use crate::kinds::{NATURA2000_IT, PARK_TN, RESERVE_TN};
        assert_eq!(
            found("natura", 0),
            [
                (NATURA2000_IT, "Palu' Longa (IT3120020)".to_string()),
                (NATURA2000_IT, "Inghiaie".to_string()),
            ]
        );
        assert_eq!(
            found("parks", 1),
            [(PARK_TN, "PARCO NATURALE ADAMELLO BRENTA".to_string())]
        );
        assert_eq!(
            found("reserves", 2),
            [(RESERVE_TN, "CANNETO DI LEVICO".to_string())]
        );
    }

    #[test]
    fn a_site_counts_only_while_it_protects() {
        let fetcher = MapFetcher::default();
        zipped(&fetcher, BUILDINGS, &[&[("tp_ogt", "CHIESA")]]);
        zipped(
            &fetcher,
            SITES,
            &[
                &[("spec_disp", "DICHIARAZIONE INTERESSE CULTURALE")],
                &[("spec_disp", "INDIVIDUAZIONE AREA DI RISPETTO")],
                &[("spec_disp", "ASSENZA INTERESSE")],
                &[("spec_disp", "ACCERTATO DI NON INTERESSE")],
                &[("spec_disp", "REVOCATO")],
            ],
        );
        let layers = fetch(1, &fetcher);
        let source = &sources()[1];
        let kinds = |layer: &str, i: usize| -> Vec<String> {
            source
                .findings(layer, &layers[i])
                .into_iter()
                .map(|f| match f.kind {
                    FindingKind::Monument { kind, link: None } => kind,
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(kinds("monuments", 0), ["Bene architettonico"]);
        assert_eq!(
            kinds("sites", 1),
            ["Sito con vincolo diretto", "Zona di rispetto"]
        );
    }

    #[test]
    fn the_plots_of_one_monument_count_once() {
        let fetcher = MapFetcher::default();
        zipped(
            &fetcher,
            BUILDINGS,
            &[
                &[("tp_ogt", "PALAZZO"), ("id_bene", "9051")],
                &[("tp_ogt", "PARCO"), ("id_bene", "9051")],
                &[("tp_ogt", "CHIESA"), ("id_bene", "7")],
            ],
        );
        zipped(&fetcher, SITES, &[]);
        let layers = fetch(1, &fetcher);
        assert_eq!(sources()[1].findings("monuments", &layers[0]).len(), 2);
    }

    #[test]
    fn a_site_of_both_directives_is_listed_once() {
        let fetcher = MapFetcher::default();
        let both: &[(&str, &str)] = &[("CODICE", "IT3120038"), ("DENOMINAZI", "Inghiaie")];
        for id in NATURA {
            zipped(&fetcher, id, &[both]);
        }
        zipped(&fetcher, PARKS, &[]);
        zipped(&fetcher, RESERVES, &[]);
        let layers = fetch(0, &fetcher);
        assert_eq!(sources()[0].findings("natura", &layers[0]).len(), 1);
    }

    #[test]
    fn a_zip_is_kept_in_the_cache() {
        let fetcher = MapFetcher::default();
        for id in [NATURA[0], NATURA[1], PARKS, RESERVES] {
            zipped(&fetcher, id, &[&[("nome", "x")]]);
        }
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let part = dir.path().join("part");
        for _ in 0..2 {
            sources()[0]
                .fetch_cached(&fetcher, &rect(), &part, &cache)
                .unwrap();
        }
        assert_eq!(fetcher.log.borrow().len(), 4);
    }

    #[test]
    fn a_municipality_is_asked_latitude_first_and_has_no_code() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            WFS,
            serde_json::to_vec(&json!({"type": "FeatureCollection", "features": [{
                "type": "Feature",
                "geometry": {"type": "Polygon", "coordinates":
                    [[[10.88, 45.91], [10.90, 45.91], [10.90, 45.93], [10.88, 45.91]]]},
                "properties": {"descrizione": "ARCO", "comu": 6},
            }]}))
            .unwrap(),
        );
        let layers = fetch(2, &fetcher);
        let url = fetcher.log.borrow()[0].clone();
        for part in [
            "typeNames=stem:ammcom&",
            "srsName=EPSG:4326",
            "bbox=45.910000,10.880000,45.930000,10.900000,urn:ogc:def:crs:EPSG::4326",
        ] {
            assert!(url.contains(part), "{part} {url}");
        }
        match &sources()[2].findings("municipalities", &layers[0])[0].kind {
            FindingKind::AdminUnit { level, name, code } => {
                assert_eq!(*level, AdminUnitLevel::Municipality);
                assert_eq!((name.as_str(), code.as_str()), ("ARCO", ""));
            }
            other => panic!("{other:?}"),
        }
    }
}
