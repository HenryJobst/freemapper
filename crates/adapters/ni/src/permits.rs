// SPDX-License-Identifier: AGPL-3.0-or-later

//! Councils, protected sites and historic designations in Northern Ireland (ADR 0248, stage 3).
//!
//! The councils come from the ONS boundaries of the United Kingdom, the ASSI, SAC and SPA from
//! the ArcGIS services of DAERA, the listed buildings and scheduled monument areas from the
//! service of the Historic Environment Division. Ramsar sites and nature reserves have no
//! service: OpenDataNI has each as one GeoJSON file of the province, which is kept in the cache.

use std::path::Path;
use std::time::Duration;

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::clock;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, write_cache_file};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    ProtectedObjectKind, Wording,
};
use geo::{BoundingRect, Intersects};
use geo_types::{Geometry, Rect};
use serde_json::Value;

/// The addresses of the sources, from `[permits]` of `sources.toml`.
#[derive(serde::Deserialize)]
pub(crate) struct PermitConfig {
    ons_councils_arcgis: String,
    niea_assi: String,
    niea_sac: String,
    niea_spa: String,
    niea_ramsar: String,
    niea_nature_reserves: String,
    hed_scheduled: String,
    hed_listed: String,
}

impl PermitConfig {
    pub fn sources(self) -> Vec<Box<dyn PermitSource>> {
        let site = |kind| Reading::Site(kind);
        let layers = [
            (
                &COUNCILS,
                Service::ArcGis(self.ons_councils_arcgis),
                Reading::Council,
            ),
            (
                &ASSI,
                Service::ArcGis(self.niea_assi),
                site(ProtectedObjectKind::AreaOfSpecialScientificInterest),
            ),
            (
                &SAC,
                Service::ArcGis(self.niea_sac),
                site(ProtectedObjectKind::SpecialAreaOfConservation),
            ),
            (
                &SPA,
                Service::ArcGis(self.niea_spa),
                site(ProtectedObjectKind::SpecialProtectionArea),
            ),
            (
                &RAMSAR,
                Service::File(self.niea_ramsar),
                site(ProtectedObjectKind::RamsarSite),
            ),
            (
                &NATURE_RESERVES,
                Service::File(self.niea_nature_reserves),
                site(ProtectedObjectKind::NatureReserveNi),
            ),
            (
                &SCHEDULED,
                Service::ArcGis(self.hed_scheduled),
                Reading::Scheduled,
            ),
            (&LISTED, Service::ArcGis(self.hed_listed), Reading::Listed),
        ];
        layers
            .into_iter()
            .map(|(info, service, reading)| {
                Box::new(Layer {
                    info,
                    service,
                    reading,
                }) as Box<dyn PermitSource>
            })
            .collect()
    }
}

/// Where a source answers.
enum Service {
    /// An ArcGIS feature layer, asked for the rectangle.
    ArcGis(String),
    /// A GeoJSON file of the whole province, kept in the cache.
    File(String),
}

/// What the features of a source are.
#[derive(Clone, Copy)]
enum Reading {
    Council,
    Site(ProtectedObjectKind),
    Scheduled,
    Listed,
}

/// The grades of the listed buildings; the record also holds buildings it only records
/// ("Record Only") and those that were delisted.
const LISTED_GRADES: [&str; 5] = ["A", "B+", "B1", "B2", "B"];

/// The entry of a listed building in the Buildings Database of the Department for Communities.
const LISTED_LINK: &str = "https://apps.communities-ni.gov.uk/Buildings/buildview.aspx?id=";

/// The largest file of the province read; the Ramsar sites have 4.3 MB.
const MAX_FILE: u64 = 32 << 20;

/// How long a file kept in the cache is used before it is fetched again.
const KEEP_FOR: Duration = Duration::from_secs(30 * 24 * 3600);

impl Reading {
    /// The fields and the filter an ArcGIS query asks for.
    fn query(self) -> (&'static str, String) {
        match self {
            Reading::Council => ("LAD26CD,LAD26NM", "1=1".into()),
            Reading::Site(_) => ("NAME", "1=1".into()),
            Reading::Scheduled => ("SMNO", "1=1".into()),
            Reading::Listed => (
                "HB_ref,MainID,CurrentGra",
                format!(
                    "CurrentGra IN ({})",
                    LISTED_GRADES.map(|g| format!("'{g}'")).join(",")
                ),
            ),
        }
    }

    fn finding(self, feature: &Value) -> Option<PermitFinding> {
        match self {
            Reading::Council => council(feature),
            Reading::Site(kind) => Some(PermitFinding {
                kind: FindingKind::ProtectedObject {
                    kind,
                    name: property(feature, "NAME"),
                    citation: None,
                },
                geometry: polygon_geometry(feature)?,
            }),
            Reading::Scheduled => Some(PermitFinding {
                kind: FindingKind::Monument {
                    kind: "Scheduled monument".into(),
                    link: None,
                },
                geometry: polygon_geometry(feature)?,
            }),
            Reading::Listed => {
                let grade = property(feature, "CurrentGra")?;
                if !LISTED_GRADES.contains(&grade.as_str()) {
                    return None;
                }
                let position = geometry(feature)?;
                if !matches!(position, Geometry::Point(_) | Geometry::MultiPoint(_)) {
                    return None;
                }
                let link = feature["properties"]["MainID"]
                    .as_u64()
                    .map(|id| format!("{LISTED_LINK}{id}"));
                Some(PermitFinding {
                    kind: FindingKind::Monument {
                        kind: "Listed building".into(),
                        link,
                    },
                    geometry: position,
                })
            }
        }
    }
}

/// A council of Northern Ireland: the ONS boundaries hold all of the United Kingdom, and the
/// codes of Northern Ireland start with N.
fn council(feature: &Value) -> Option<PermitFinding> {
    let code = property(feature, "LAD26CD")?;
    if !code.starts_with('N') {
        return None;
    }
    Some(PermitFinding {
        kind: FindingKind::AdminUnit {
            level: AdminUnitLevel::AuthorityDistrict,
            name: property(feature, "LAD26NM")?,
            code,
        },
        geometry: polygon_geometry(feature)?,
    })
}

struct Layer {
    info: &'static PermitSourceInfo,
    service: Service,
    reading: Reading,
}

impl Layer {
    /// The features of the file `bytes` whose box meets `bbox`.
    fn features_in(
        &self,
        url: &str,
        bytes: &[u8],
        bbox: &Rect<f64>,
    ) -> Result<Vec<Value>, FetchError> {
        let mut features = collection(url, bytes)?;
        features.retain(|feature| {
            geometry(feature)
                .and_then(|shape| shape.bounding_rect())
                .is_some_and(|extent| extent.intersects(bbox))
        });
        Ok(features)
    }
}

impl PermitSource for Layer {
    fn info(&self) -> &PermitSourceInfo {
        self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::GbNir)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let features = match &self.service {
            Service::ArcGis(endpoint) => {
                let (fields, filter) = self.reading.query();
                let url = arcgis_query(endpoint, bbox, fields, &filter);
                get_limited_with_retries(fetcher, &url, part, MAX_FILE, |bytes| {
                    collection(&url, bytes)
                })?
            }
            Service::File(url) => {
                get_limited_with_retries(fetcher, url, part, MAX_FILE, |bytes| {
                    self.features_in(url, bytes, bbox)
                })?
            }
        };
        Ok(vec![features])
    }

    fn fetch_cached(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        cache: &CacheDir,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let Service::File(url) = &self.service else {
            return self.fetch(fetcher, bbox, part);
        };
        let kept = cache
            .provider_dir("permits")
            .join(format!("northernireland-{}.geojson", self.info.key));
        let bytes = kept_file(fetcher, url, part, &kept)?;
        Ok(vec![self.features_in(url, &bytes, bbox)?])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != self.info.layers[0] {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| self.reading.finding(feature))
            .collect()
    }
}

/// The bytes of the file at `url`: the copy at `kept` while it is younger than [`KEEP_FOR`],
/// else a new download, which replaces it. When the download fails, an older copy serves.
fn kept_file(
    fetcher: &dyn Fetcher,
    url: &str,
    part: &Path,
    kept: &Path,
) -> Result<Vec<u8>, FetchError> {
    let read = || std::fs::read(kept).map_err(|e| FetchError::Io(kept.to_path_buf(), e));
    if clock::age_of(kept).is_some_and(|age| age < KEEP_FOR) {
        return read();
    }
    let fresh = get_limited_with_retries(fetcher, url, part, MAX_FILE, |bytes| {
        collection(url, bytes).map(|_| bytes.to_vec())
    });
    match fresh {
        Ok(bytes) => {
            write_cache_file(kept, &bytes)?;
            Ok(bytes)
        }
        Err(e) => read().map_err(|_| e),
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

fn arcgis_query(endpoint: &str, bbox: &Rect<f64>, fields: &str, filter: &str) -> String {
    format!(
        "{endpoint}/query?where={}&geometry={:.6},{:.6},{:.6},{:.6}\
         &geometryType=esriGeometryEnvelope&inSR=4326&spatialRel=esriSpatialRelIntersects\
         &outFields={fields}&returnGeometry=true&outSR=4326&geometryPrecision=6&f=geojson",
        encode(filter),
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y,
    )
}

/// `text` for the query of an address: letters, digits and `,` stay, everything else is
/// percent-encoded.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b',' {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The features of a GeoJSON FeatureCollection; an error answer, one the service cut short or
/// anything else is refused.
fn collection(url: &str, bytes: &[u8]) -> Result<Vec<Value>, FetchError> {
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
    if truncated {
        return Err(problem(
            "the service truncated the requested features".into(),
        ));
    }
    match answer.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) if answer["type"] == "FeatureCollection" => Ok(features),
        _ => Err(problem(
            "the answer is not a GeoJSON FeatureCollection".into(),
        )),
    }
}

const NIEA: Wording = Wording {
    en: "Northern Ireland Environment Agency (DAERA)",
    de: "Northern Ireland Environment Agency (DAERA)",
};
const NIEA_CREDIT: &str = "DAERA NIEA dataset, licensed under the Open Government Licence v3.0.";
const HED: Wording = Wording {
    en: "Department for Communities, Historic Environment Division",
    de: "Department for Communities, Historic Environment Division",
};
const HED_CREDIT: &str = "Contains Department for Communities, Historic Environment Division data, licensed under the Open Government Licence v3.0.";

const COUNCILS: PermitSourceInfo = PermitSourceInfo {
    key: "ons",
    label: Wording {
        en: "Office for National Statistics",
        de: "Office for National Statistics",
    },
    what: Wording {
        en: "councils (local government districts, May 2026)",
        de: "Councils (Bezirke der Kommunalverwaltung, Mai 2026)",
    },
    credit: "Source: Office for National Statistics licensed under the Open Government Licence v.3.0. Contains LPS Intellectual Property © Crown copyright and database right {year}.",
    note: None,
    sampled: false,
    gaps: None,
    layers: &["councils"],
    sections: &[PermitSection::AdminUnits],
    offices: None,
};

const fn site(
    key: &'static str,
    layer: &'static [&'static str],
    what: Wording,
    gaps: Option<Wording>,
) -> PermitSourceInfo {
    PermitSourceInfo {
        key,
        label: NIEA,
        what,
        credit: NIEA_CREDIT,
        note: None,
        sampled: false,
        gaps,
        layers: layer,
        sections: &[PermitSection::ProtectedObjects],
        offices: None,
    }
}

const ASSI: PermitSourceInfo = site(
    "niea-assi",
    &["assi"],
    Wording {
        en: "Areas of Special Scientific Interest (ASSI)",
        de: "Gebiete von besonderem wissenschaftlichem Interesse (ASSI)",
    },
    None,
);
const SAC: PermitSourceInfo = site(
    "niea-sac",
    &["sac"],
    Wording {
        en: "Special Areas of Conservation (SAC, Natura 2000)",
        de: "besondere Schutzgebiete für Lebensräume (SAC, Natura 2000)",
    },
    None,
);
const SPA: PermitSourceInfo = site(
    "niea-spa",
    &["spa"],
    Wording {
        en: "Special Protection Areas for birds (SPA, Natura 2000)",
        de: "Vogelschutzgebiete (SPA, Natura 2000)",
    },
    None,
);
const RAMSAR: PermitSourceInfo = site(
    "niea-ramsar",
    &["ramsar"],
    Wording {
        en: "Ramsar sites (as of August 2020)",
        de: "Ramsar-Gebiete (Stand August 2020)",
    },
    None,
);
const NATURE_RESERVES: PermitSourceInfo = site(
    "niea-nature-reserves",
    &["reserves"],
    Wording {
        en: "national nature reserves and nature reserves (as of August 2020)",
        de: "nationale und andere Naturschutzgebiete (Stand August 2020)",
    },
    Some(Wording {
        en: "the local nature reserves of the councils are not in these data",
        de: "die örtlichen Naturschutzgebiete der Councils fehlen in diesen Daten",
    }),
);
const SCHEDULED: PermitSourceInfo = PermitSourceInfo {
    key: "hed-scheduled",
    label: HED,
    what: Wording {
        en: "scheduled monument areas (Scheduled Zones)",
        de: "Flächen national geschützter Denkmäler (Scheduled Zones)",
    },
    credit: HED_CREDIT,
    note: None,
    sampled: false,
    gaps: None,
    layers: &["scheduled"],
    sections: &[PermitSection::Monuments],
    offices: None,
};
const LISTED: PermitSourceInfo = PermitSourceInfo {
    key: "hed-listed",
    what: Wording {
        en: "Listed Buildings (register locations)",
        de: "Listed Buildings (Registerpunkte)",
    },
    layers: &["listed"],
    ..SCHEDULED
};

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::{Coord, Point};
    use serde_json::json;

    fn bbox() -> Rect<f64> {
        Rect::new(Coord { x: -5.95, y: 54.55 }, Coord { x: -5.9, y: 54.6 })
    }

    fn square(x: f64, y: f64) -> Value {
        json!({"type": "Polygon", "coordinates": [[[x, y], [x + 0.01, y], [x + 0.01, y + 0.01], [x, y + 0.01], [x, y]]]})
    }

    fn point() -> Value {
        json!({"type": "Point", "coordinates": [-5.93, 54.59]})
    }

    fn feature(properties: Value, geometry: Value) -> Value {
        json!({"type": "Feature", "properties": properties, "geometry": geometry})
    }

    fn collection_of(features: &[Value]) -> Vec<u8> {
        json!({"type": "FeatureCollection", "features": features})
            .to_string()
            .into_bytes()
    }

    fn sources() -> Vec<Box<dyn PermitSource>> {
        let all: toml::Value = toml::from_str(crate::SOURCES_TOML).unwrap();
        let config: PermitConfig = all["permits"].clone().try_into().unwrap();
        config.sources()
    }

    fn source(key: &str) -> Box<dyn PermitSource> {
        sources().into_iter().find(|s| s.info().key == key).unwrap()
    }

    fn endpoint(name: &str) -> String {
        let all: toml::Value = toml::from_str(crate::SOURCES_TOML).unwrap();
        all["permits"][name].as_str().unwrap().to_owned()
    }

    #[test]
    fn the_sources_are_eight_with_their_own_keys_and_layers_and_northern_irish_hints() {
        let sources = sources();
        let keys: Vec<_> = sources.iter().map(|s| s.info().key).collect();
        assert_eq!(
            keys,
            [
                "ons",
                "niea-assi",
                "niea-sac",
                "niea-spa",
                "niea-ramsar",
                "niea-nature-reserves",
                "hed-scheduled",
                "hed-listed",
            ]
        );
        let layers: Vec<_> = sources.iter().map(|s| s.info().layers).collect();
        assert_eq!(
            layers,
            [
                ["councils"],
                ["assi"],
                ["sac"],
                ["spa"],
                ["ramsar"],
                ["reserves"],
                ["scheduled"],
                ["listed"],
            ]
        );
        assert!(sources.iter().all(|s| s.country() == Some(Country::GbNir)));
        assert!(sources.iter().all(|s| s.applies_to(&bbox())));
    }

    #[test]
    fn each_source_says_what_it_holds_and_whose_data_it_is() {
        assert!(COUNCILS.credit.contains("LPS Intellectual Property"));
        assert_eq!(ASSI.label.en, "Northern Ireland Environment Agency (DAERA)");
        assert_eq!(ASSI.sections, [PermitSection::ProtectedObjects]);
        assert!(ASSI.gaps.is_none());
        assert!(
            NATURE_RESERVES
                .gaps
                .is_some_and(|g| g.en.contains("local nature reserves"))
        );
        assert!(RAMSAR.what.en.contains("August 2020"));
        assert_eq!(LISTED.label, SCHEDULED.label);
        assert_eq!(LISTED.sections, [PermitSection::Monuments]);
        assert_eq!(LISTED.credit, HED_CREDIT);
        assert_eq!(LISTED.what.de, "Listed Buildings (Registerpunkte)");
    }

    fn query_url(name: &str, fields: &str, filter: &str) -> String {
        format!(
            "{}/query?where={filter}&geometry=-5.950000,54.550000,-5.900000,54.600000\
             &geometryType=esriGeometryEnvelope&inSR=4326&spatialRel=esriSpatialRelIntersects\
             &outFields={fields}&returnGeometry=true&outSR=4326&geometryPrecision=6&f=geojson",
            endpoint(name)
        )
    }

    #[test]
    fn each_service_is_asked_for_the_rectangle_its_fields_and_its_filter() {
        let all = "1%3D1";
        for (key, name, fields, filter) in [
            ("ons", "ons_councils_arcgis", "LAD26CD,LAD26NM", all),
            ("niea-assi", "niea_assi", "NAME", all),
            ("niea-sac", "niea_sac", "NAME", all),
            ("niea-spa", "niea_spa", "NAME", all),
            ("hed-scheduled", "hed_scheduled", "SMNO", all),
            (
                "hed-listed",
                "hed_listed",
                "HB_ref,MainID,CurrentGra",
                "CurrentGra%20IN%20%28%27A%27,%27B%2B%27,%27B1%27,%27B2%27,%27B%27%29",
            ),
        ] {
            let fetcher = MapFetcher::default();
            let one = feature(json!({"NAME": "X"}), square(-5.93, 54.58));
            fetcher.insert(
                &query_url(name, fields, filter),
                collection_of(std::slice::from_ref(&one)),
            );
            let dir = tempfile::tempdir().unwrap();
            let parts = source(key)
                .fetch(&fetcher, &bbox(), &dir.path().join("part"))
                .unwrap_or_else(|e| panic!("{key}: {e}"));
            assert_eq!(parts, vec![vec![one]], "{key}");
        }
    }

    fn ask(key: &str, answer: &[u8]) -> Result<Vec<Vec<Value>>, FetchError> {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", answer.to_vec());
        let dir = tempfile::tempdir().unwrap();
        source(key).fetch(&fetcher, &bbox(), &dir.path().join("part"))
    }

    #[test]
    fn an_answer_is_a_feature_collection_that_the_service_did_not_cut() {
        let features = json!([feature(json!({}), square(-5.93, 54.58))]);
        let ok = |answer: Value| ask("niea-sac", answer.to_string().as_bytes());
        assert!(ok(json!({"type": "FeatureCollection", "features": features})).is_ok());
        assert!(
            ok(json!({"type": "FeatureCollection", "features": features, "exceededTransferLimit": false}))
                .is_ok()
        );
        for bad in [
            json!({"type": "FeatureCollection", "features": features, "exceededTransferLimit": true}),
            json!({"type": "FeatureCollection", "features": features, "properties": {"exceededTransferLimit": true}}),
            json!({"type": "FeatureCollection", "features": features, "error": {"code": 400}}),
            json!({"type": "Feature", "features": features}),
            json!({"features": features}),
            json!({"type": "FeatureCollection", "features": "none"}),
            json!({"type": "FeatureCollection"}),
        ] {
            let error = ok(bad.clone()).unwrap_err().to_string();
            assert!(error.contains("https://services-eu1"), "{bad}: {error}");
        }
        assert!(ask("niea-sac", b"<html>").is_err());
        let truncated =
            ok(json!({"type": "FeatureCollection", "features": [], "exceededTransferLimit": true}));
        assert!(truncated.unwrap_err().to_string().contains("truncated"));
    }

    #[test]
    fn a_file_of_the_province_is_cut_to_the_rectangle() {
        let inside = feature(json!({"NAME": "Inside"}), square(-5.93, 54.58));
        // Its box meets the rectangle only at the west edge.
        let edge = feature(json!({"NAME": "Edge"}), square(-5.96, 54.58));
        let outside = feature(json!({"NAME": "Far"}), square(-6.5, 54.58));
        let nowhere = json!({"type": "Feature", "properties": {"NAME": "None"}, "geometry": null});
        let parts = ask(
            "niea-ramsar",
            &collection_of(&[inside.clone(), edge.clone(), outside, nowhere]),
        )
        .unwrap();
        assert_eq!(parts, vec![vec![inside, edge]]);
        assert!(ask("niea-ramsar", b"{\"type\":\"Feature\"}").is_err());
    }

    fn cached(fetcher: &MapFetcher, cache: &CacheDir) -> Result<Vec<Vec<Value>>, FetchError> {
        let dir = tempfile::tempdir().unwrap();
        source("niea-nature-reserves").fetch_cached(
            fetcher,
            &bbox(),
            &dir.path().join("part"),
            cache,
        )
    }

    fn noon(day: u32) -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2027, 1, day)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
    }

    #[test]
    fn a_file_is_kept_in_the_cache_for_thirty_days_and_serves_when_the_server_is_down() {
        let root = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(root.path().to_path_buf());
        let url = endpoint("niea_nature_reserves");
        let kept = root
            .path()
            .join("permits/northernireland-niea-nature-reserves.geojson");
        let old = feature(json!({"NAME": "Old"}), square(-5.93, 54.58));
        let new = feature(json!({"NAME": "New"}), square(-5.93, 54.58));
        let fetcher = MapFetcher::default();
        fetcher.insert(&url, collection_of(std::slice::from_ref(&old)));
        // Written now, the file is dated now: the clock stands on the day of the download.
        let now = std::time::SystemTime::now();
        let at = |days: u64| {
            chrono::DateTime::<chrono::Utc>::from(now + Duration::from_secs(days * 24 * 3600))
                .naive_utc()
        };
        let first = clock::with_fixed(at(0), || cached(&fetcher, &cache)).unwrap();
        assert_eq!(first, vec![vec![old.clone()]]);
        assert!(kept.exists());
        fetcher.insert(&url, collection_of(std::slice::from_ref(&new)));
        // 29 days on, the copy serves without asking.
        let calls = fetcher.calls.get();
        let later = clock::with_fixed(at(29), || cached(&fetcher, &cache)).unwrap();
        assert_eq!(later, vec![vec![old.clone()]]);
        assert_eq!(fetcher.calls.get(), calls);
        // Exactly 30 days after it was written, it is fetched again.
        let written = std::fs::metadata(&kept).unwrap().modified().unwrap();
        let due = chrono::DateTime::<chrono::Utc>::from(written + KEEP_FOR).naive_utc();
        let calls = fetcher.calls.get();
        clock::with_fixed(due, || cached(&fetcher, &cache)).unwrap();
        assert!(fetcher.calls.get() > calls);
        // 31 days on, the file is fetched again and replaces the copy.
        let renewed = clock::with_fixed(at(31), || cached(&fetcher, &cache)).unwrap();
        assert_eq!(renewed, vec![vec![new.clone()]]);
        // When the server fails, the old copy serves however old it is.
        fetcher.failing.borrow_mut().push(url.clone());
        let down = clock::with_fixed(at(400), || cached(&fetcher, &cache)).unwrap();
        assert_eq!(down, vec![vec![new]]);
        // Without a copy, the failure is the answer.
        std::fs::remove_file(&kept).unwrap();
        assert!(clock::with_fixed(noon(1), || cached(&fetcher, &cache)).is_err());
        // A page that is no collection is not kept.
        let fetcher = MapFetcher::default();
        fetcher.insert(&url, b"<html>maintenance</html>".to_vec());
        assert!(cached(&fetcher, &cache).is_err());
        assert!(!kept.exists());
    }

    #[test]
    fn a_service_is_not_kept_in_the_cache() {
        let root = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(root.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", collection_of(&[]));
        let dir = tempfile::tempdir().unwrap();
        let parts = source("niea-assi")
            .fetch_cached(&fetcher, &bbox(), &dir.path().join("part"), &cache)
            .unwrap();
        assert_eq!(parts, vec![Vec::<Value>::new()]);
        assert!(!root.path().join("permits").exists());
    }

    #[test]
    fn a_council_of_northern_ireland_is_named_and_coded_like_the_register() {
        let councils = source("ons");
        let belfast = feature(
            json!({"LAD26CD": "N09000003", "LAD26NM": " Belfast "}),
            square(-5.93, 54.58),
        );
        let found = councils.findings("councils", std::slice::from_ref(&belfast));
        assert_eq!(
            found[0].kind,
            FindingKind::AdminUnit {
                level: AdminUnitLevel::AuthorityDistrict,
                name: "Belfast".into(),
                code: "N09000003".into(),
            }
        );
        assert!(councils.findings("assi", &[belfast]).is_empty());
        for (code, name, shape) in [
            ("E09000001", "City of London", square(-5.93, 54.58)),
            ("", "Belfast", square(-5.93, 54.58)),
            ("N09000003", " ", square(-5.93, 54.58)),
            ("N09000003", "Belfast", point()),
        ] {
            let other = feature(json!({"LAD26CD": code, "LAD26NM": name}), shape);
            assert!(
                councils.findings("councils", &[other]).is_empty(),
                "{code} {name}"
            );
        }
    }

    #[test]
    fn a_protected_site_is_an_area_of_its_kind_with_its_name() {
        for (key, layer, kind) in [
            (
                "niea-assi",
                "assi",
                ProtectedObjectKind::AreaOfSpecialScientificInterest,
            ),
            (
                "niea-sac",
                "sac",
                ProtectedObjectKind::SpecialAreaOfConservation,
            ),
            (
                "niea-spa",
                "spa",
                ProtectedObjectKind::SpecialProtectionArea,
            ),
            ("niea-ramsar", "ramsar", ProtectedObjectKind::RamsarSite),
            (
                "niea-nature-reserves",
                "reserves",
                ProtectedObjectKind::NatureReserveNi,
            ),
        ] {
            let source = source(key);
            let site = feature(json!({"NAME": " Belvoir Park "}), square(-5.93, 54.58));
            let found = source.findings(layer, std::slice::from_ref(&site));
            assert_eq!(
                found,
                [PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind,
                        name: Some("Belvoir Park".into()),
                        citation: None,
                    },
                    geometry: geometry(&site).unwrap(),
                }],
                "{key}"
            );
            assert!(source.findings("listed", &[site]).is_empty(), "{key}");
            let unnamed = feature(json!({}), square(-5.93, 54.58));
            assert!(matches!(
                &source.findings(layer, &[unnamed])[0].kind,
                FindingKind::ProtectedObject { name: None, .. }
            ));
            assert!(
                source
                    .findings(layer, &[feature(json!({"NAME": "X"}), point())])
                    .is_empty()
            );
        }
    }

    #[test]
    fn a_scheduled_monument_is_an_area_without_a_link() {
        let source = source("hed-scheduled");
        let zone = feature(json!({"SMNO": "012:010"}), square(-5.93, 54.58));
        let found = source.findings("scheduled", std::slice::from_ref(&zone));
        assert_eq!(
            found[0].kind,
            FindingKind::Monument {
                kind: "Scheduled monument".into(),
                link: None,
            }
        );
        assert!(source.findings("listed", &[zone]).is_empty());
        assert!(
            source
                .findings("scheduled", &[feature(json!({}), point())])
                .is_empty()
        );
    }

    #[test]
    fn a_listed_building_is_a_point_of_a_grade_with_its_entry() {
        let source = source("hed-listed");
        let building = |grade: &str, shape: Value| {
            feature(json!({"CurrentGra": grade, "MainID": 5853}), shape)
        };
        for grade in LISTED_GRADES {
            let found = source.findings("listed", &[building(grade, point())]);
            assert_eq!(
                found,
                [PermitFinding {
                    kind: FindingKind::Monument {
                        kind: "Listed building".into(),
                        link: Some(
                            "https://apps.communities-ni.gov.uk/Buildings/buildview.aspx?id=5853"
                                .into()
                        ),
                    },
                    geometry: Geometry::Point(Point::new(-5.93, 54.59)),
                }],
                "{grade}"
            );
        }
        let several =
            json!({"type": "MultiPoint", "coordinates": [[-5.93, 54.59], [-5.92, 54.59]]});
        assert_eq!(
            source.findings("listed", &[building("A", several)]).len(),
            1
        );
        // A building the record only records, or one that was delisted, is no listed building.
        for grade in ["Record Only", "D1 Record Only", "Delisted", " "] {
            assert!(
                source
                    .findings("listed", &[building(grade, point())])
                    .is_empty(),
                "{grade}"
            );
        }
        assert!(
            source
                .findings("listed", &[building("A", square(-5.93, 54.58))])
                .is_empty()
        );
        assert!(
            source
                .findings("scheduled", &[building("A", point())])
                .is_empty()
        );
        let no_id = feature(json!({"CurrentGra": "B1"}), point());
        assert!(matches!(
            &source.findings("listed", &[no_id])[0].kind,
            FindingKind::Monument { link: None, .. }
        ));
        assert!(
            source
                .findings("listed", &[json!({"properties": {"CurrentGra": "A"}})])
                .is_empty()
        );
    }

    #[test]
    fn a_filter_is_encoded_for_the_address() {
        assert_eq!(encode("1=1"), "1%3D1");
        assert_eq!(encode("Az09,"), "Az09,");
        assert_eq!(encode("B+ 'x'()"), "B%2B%20%27x%27%28%29");
    }
}
