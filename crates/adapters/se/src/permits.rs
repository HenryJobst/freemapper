// SPDX-License-Identifier: AGPL-3.0-or-later

//! The source of the permit notes of Sweden (ADR 0218): the protected areas of the nature
//! conservation register (Naturvårdsregistret) of the Swedish Environmental Protection Agency
//! (Naturvårdsverket). Its WFS 2.0 is open, without a login, and answers GeoJSON.
//!
//! Two quirks of the service shape the reader. It reads a box in EPSG:3006 with the axes of the
//! EPSG URN, northing first, and answers in WGS 84 with longitude first; the box in WGS 84 of the
//! engine would find nothing. And it gives at most 500 features per answer and pages
//! unreliably (`startIndex` skips whole pages), so a box that fills a page is cut into four and
//! each quarter asked on its own, down to a small cell.

use std::collections::HashSet;
use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, ProtectedObjectKind,
    Wording,
};
use freemapper_georef::crs::{Crs, LatLon};
use geo_types::{Geometry, Rect};
use serde_json::{Map, Value, json};

/// The host of the service.
pub const NATURVARDSVERKET_HOST: &str = "geodata.naturvardsverket.se";

/// The credit line the agency asks for; its description of the open data names the licence CC0
/// ("Data publiceras enligt licenstypen CC0") and asks for the reference "Källa:
/// Naturvårdsverket" (ADR 0218).
pub const CREDIT: &str = "Källa: Naturvårdsverket (CC0)";

/// The WFS of the register.
const WFS: &str = "https://geodata.naturvardsverket.se/naturvardsregistret/wfs";

/// The feature type of the areas. The type of the points (`SkyddadePunkter`) holds no feature.
const TYPE_NAME: &str = "Naturvardsregistret_WFS:SkyddadeOmraden";

/// The features the service gives per answer at most; an answer of this size may be cut off.
const PAGE: usize = 500;

/// How often a full box is cut into four: 5 times is a cell of 1/32 of the box on each side.
const MAX_DEPTH: u32 = 5;

/// Requests of one fetch at most; more is a box far larger than a map area.
const MAX_REQUESTS: usize = 400;

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The key of the only layer.
const LAYER: &str = "skyddade-omraden";

/// The status of an area in force (it has won legal force); the others are decided, but not yet
/// in force, or appealed.
const IN_FORCE: &str = "Gällande";

/// The sources of Sweden.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![Box::new(Naturvardsregistret {
        info: PermitSourceInfo {
            key: "naturvardsregistret",
            label: Wording {
                en: "Naturvårdsverket",
                de: "Naturvårdsverket",
            },
            what: Wording {
                en: "protected areas of nature conservation",
                de: "Schutzgebiete des Naturschutzes",
            },
            credit: CREDIT,
            note: None,
            sampled: false,
            gaps: Some(Wording {
                en: "Natura 2000 sites and the shore protection (strandskydd) are not in it",
                de: "Natura-2000-Gebiete und der Strandschutz (strandskydd) fehlen darin",
            }),
            layers: &[LAYER],
            sections: &[PermitSection::ProtectedObjects],
            offices: None,
        },
    })]
}

/// The protected areas of the register.
struct Naturvardsregistret {
    info: PermitSourceInfo,
}

/// A box in EPSG:3006, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cell {
    min_e: f64,
    min_n: f64,
    max_e: f64,
    max_n: f64,
}

impl Cell {
    /// The box of `bbox` (WGS 84) in EPSG:3006: the corners' span, a little wider than the box
    /// where the grid turns.
    fn of(bbox: &Rect<f64>) -> Self {
        let corners = [
            (bbox.min().y, bbox.min().x),
            (bbox.min().y, bbox.max().x),
            (bbox.max().y, bbox.min().x),
            (bbox.max().y, bbox.max().x),
        ]
        .map(|(lat, lon)| Crs::Utm33.forward(LatLon { lat, lon }));
        let span = |f: fn(&freemapper_georef::crs::ProjectedPoint) -> f64| {
            corners
                .iter()
                .map(f)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                })
        };
        let (min_e, max_e) = span(|p| p.easting);
        let (min_n, max_n) = span(|p| p.northing);
        Self {
            min_e,
            min_n,
            max_e,
            max_n,
        }
    }

    /// The four quarters.
    fn quarters(self) -> [Self; 4] {
        let e = (self.min_e + self.max_e) / 2.0;
        let n = (self.min_n + self.max_n) / 2.0;
        [
            Self {
                max_e: e,
                max_n: n,
                ..self
            },
            Self {
                min_e: e,
                max_n: n,
                ..self
            },
            Self {
                max_e: e,
                min_n: n,
                ..self
            },
            Self {
                min_e: e,
                min_n: n,
                ..self
            },
        ]
    }
}

/// The URL of the areas inside `cell`: the box northing first, as the EPSG URN says.
fn query_url(cell: &Cell) -> String {
    format!(
        "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames={TYPE_NAME}\
         &outputFormat=GEOJSON&count={PAGE}&bbox={:.0},{:.0},{:.0},{:.0},urn:ogc:def:crs:EPSG::3006",
        cell.min_n.floor(),
        cell.min_e.floor(),
        cell.max_n.ceil(),
        cell.max_e.ceil(),
    )
}

/// The features of one answer. The service answers an error as XML with the code 200.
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

/// What the notes read of an area: the name, the type and the status, and nothing else the
/// register holds (the decision dates, the managers and the like stay out of the store).
fn slim(feature: Value) -> Option<(String, Value)> {
    let id = match feature.get("id")? {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let properties = feature.get("properties")?;
    let status = properties.get("BESLUTSSTATUS")?.as_str()?.trim();
    if status != IN_FORCE {
        return None;
    }
    let mut kept = Map::new();
    for key in ["NAMN", "SKYDDSTYP", "BESLUTSSTATUS"] {
        if let Some(value) = properties.get(key) {
            kept.insert(key.to_string(), value.clone());
        }
    }
    Some((
        id,
        json!({
            "type": "Feature",
            "geometry": feature.get("geometry")?,
            "properties": kept,
        }),
    ))
}

/// Asks `cell`; a full answer may be cut off, so the cell is cut in four and the quarters asked
/// instead, down to `MAX_DEPTH`.
fn collect(
    fetcher: &dyn Fetcher,
    cell: Cell,
    depth: u32,
    part: &Path,
    requests: &mut usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<Value>,
) -> Result<(), FetchError> {
    *requests += 1;
    let url = query_url(&cell);
    if *requests > MAX_REQUESTS {
        return Err(FetchError::Http {
            url,
            message: format!("the service was asked more than {MAX_REQUESTS} times; stopped"),
        });
    }
    let page = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
        read_page(&url, bytes)
    })?;
    if page.len() >= PAGE {
        if depth >= MAX_DEPTH {
            return Err(FetchError::Http {
                url,
                message: format!("a cell holds {PAGE} or more areas, more than one answer gives"),
            });
        }
        for quarter in cell.quarters() {
            collect(fetcher, quarter, depth + 1, part, requests, seen, out)?;
        }
        return Ok(());
    }
    for (id, feature) in page.into_iter().filter_map(slim) {
        if seen.insert(id) {
            out.push(feature);
        }
    }
    Ok(())
}

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank.
fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The kind of a protection type of the register; `None` for a type the notes do not know.
fn kind_of(protection: &str) -> Option<ProtectedObjectKind> {
    Some(match protection {
        "Nationalpark" => ProtectedObjectKind::NationalParkSe,
        // The old nature care area counts as a nature reserve under the Environmental Code.
        "Naturreservat" | "Naturvårdsområde" => ProtectedObjectKind::NatureReserveSe,
        "Kulturreservat" => ProtectedObjectKind::CultureReserveSe,
        "Naturminne" => ProtectedObjectKind::NatureMonumentSe,
        "Övrigt biotopskyddsområde" | "Biotopskyddsområde" => {
            ProtectedObjectKind::BiotopeProtectionSe
        }
        "Djur- och växtskyddsområde" => ProtectedObjectKind::AnimalPlantProtectionSe,
        "Landskapsbildsskyddsområde" => ProtectedObjectKind::LandscapeImageProtectionSe,
        "Vattenskyddsområde" => ProtectedObjectKind::WaterProtectionAreaSe,
        "Interimistiskt förbud" => ProtectedObjectKind::InterimBanSe,
        _ => return None,
    })
}

impl PermitSource for Naturvardsregistret {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Se)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let mut out = Vec::new();
        collect(
            fetcher,
            Cell::of(bbox),
            0,
            part,
            &mut 0,
            &mut HashSet::new(),
            &mut out,
        )?;
        Ok(vec![out])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != LAYER {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                if property(feature, "BESLUTSSTATUS").as_deref() != Some(IN_FORCE) {
                    return None;
                }
                let kind = kind_of(&property(feature, "SKYDDSTYP")?)?;
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind,
                        name: property(feature, "NAMN"),
                        citation: None,
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use freemapper_adapter_api::fetch::Fetcher;
    use geo_types::coord;

    use super::*;

    /// A fetcher that answers by the box in the URL and records what it was asked.
    struct Service {
        /// The areas the service holds: id, type, status and a square of this side in degrees at
        /// the position.
        areas: Vec<(u32, &'static str, &'static str, f64, f64)>,
        asked: RefCell<Vec<String>>,
    }

    /// The box of a URL as (min northing, min easting, max northing, max easting).
    fn box_of(url: &str) -> [f64; 4] {
        let start = url.find("bbox=").unwrap() + 5;
        let values: Vec<f64> = url[start..]
            .split(',')
            .take(4)
            .map(|v| v.parse().unwrap())
            .collect();
        [values[0], values[1], values[2], values[3]]
    }

    impl Fetcher for Service {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            let [min_n, min_e, max_n, max_e] = box_of(url);
            let features: Vec<Value> = self
                .areas
                .iter()
                .filter(|(_, _, _, lon, lat)| {
                    let p = Crs::Utm33.forward(LatLon {
                        lat: *lat,
                        lon: *lon,
                    });
                    (min_e..=max_e).contains(&p.easting) && (min_n..=max_n).contains(&p.northing)
                })
                .take(PAGE)
                .map(|(id, kind, status, lon, lat)| {
                    json!({
                        "type": "Feature",
                        "id": id.to_string(),
                        "geometry": {"type": "MultiPolygon", "coordinates": [[[
                            [lon, lat], [lon + 0.001, lat], [lon + 0.001, lat + 0.001],
                            [lon, lat + 0.001], [lon, lat]
                        ]]]},
                        "properties": {
                            "NAMN": format!("Område {id}"),
                            "SKYDDSTYP": kind,
                            "BESLUTSSTATUS": status,
                            "FORVALTARE": "Länsstyrelsen",
                        }
                    })
                })
                .collect();
            Ok(
                serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features}))
                    .unwrap(),
            )
        }
    }

    fn service(areas: Vec<(u32, &'static str, &'static str, f64, f64)>) -> Service {
        Service {
            areas,
            asked: RefCell::new(Vec::new()),
        }
    }

    /// A map box of about 2 km at Stockholm.
    fn stockholm() -> Rect<f64> {
        Rect::new(coord! { x: 18.04, y: 59.32 }, coord! { x: 18.07, y: 59.34 })
    }

    fn run(service: &Service, bbox: &Rect<f64>) -> Result<Vec<Value>, FetchError> {
        let scratch = tempfile::tempdir().unwrap();
        let mut layers = sources()
            .remove(0)
            .fetch(service, bbox, &scratch.path().join("part"))?;
        Ok(layers.remove(0))
    }

    #[test]
    fn it_asks_northing_first_in_sweref_and_nothing_in_wgs84() {
        let service = service(vec![(1, "Naturreservat", "Gällande", 18.05, 59.33)]);
        let features = run(&service, &stockholm()).unwrap();
        assert_eq!(features.len(), 1);
        let asked = service.asked.borrow();
        assert_eq!(asked.len(), 1);
        let [min_n, min_e, max_n, max_e] = box_of(&asked[0]);
        // Stockholm: easting about 674 000 to 677 000, northing about 6 579 000 to 6 581 000.
        assert!((6_570_000.0..6_590_000.0).contains(&min_n), "{min_n}");
        assert!((6_570_000.0..6_590_000.0).contains(&max_n), "{max_n}");
        assert!((660_000.0..690_000.0).contains(&min_e), "{min_e}");
        assert!((660_000.0..690_000.0).contains(&max_e), "{max_e}");
        assert!(
            asked[0].ends_with("urn:ogc:def:crs:EPSG::3006"),
            "{}",
            asked[0]
        );
        assert!(asked[0].starts_with("https://geodata.naturvardsverket.se/"));
    }

    #[test]
    fn it_keeps_only_areas_in_force_and_only_what_the_notes_read() {
        let service = service(vec![
            (1, "Naturreservat", "Gällande", 18.05, 59.33),
            (2, "Naturreservat", "Beslutat", 18.051, 59.33),
            (3, "Naturminne", "Överklagat", 18.052, 59.33),
        ]);
        let features = run(&service, &stockholm()).unwrap();
        assert_eq!(features.len(), 1);
        let properties = features[0]["properties"].as_object().unwrap();
        let mut keys: Vec<_> = properties.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["BESLUTSSTATUS", "NAMN", "SKYDDSTYP"]);
    }

    #[test]
    fn a_full_answer_is_cut_into_quarters_without_duplicates() {
        // 600 areas in a row along the box, more than one answer holds.
        let areas = (0..600)
            .map(|i| {
                (
                    i,
                    "Vattenskyddsområde",
                    "Gällande",
                    18.0401 + f64::from(i) * 0.00004,
                    59.325,
                )
            })
            .collect();
        let service = service(areas);
        let features = run(&service, &stockholm()).unwrap();
        assert_eq!(features.len(), 600);
        assert!(service.asked.borrow().len() > 1);
        let ids: HashSet<String> = features
            .iter()
            .map(|f| f["properties"]["NAMN"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(ids.len(), 600);
    }

    /// A service whose answer is full (500 areas) for every box wider than `full_above` metres of
    /// easting and holds one area elsewhere.
    struct Dense {
        full_above: f64,
        asked: RefCell<usize>,
    }

    impl Fetcher for Dense {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            let n = {
                let mut asked = self.asked.borrow_mut();
                *asked += 1;
                *asked
            };
            let [_, min_e, _, max_e] = box_of(url);
            let count = if max_e - min_e > self.full_above {
                PAGE
            } else {
                1
            };
            let features: Vec<Value> = (0..count)
                .map(|i| {
                    json!({
                        "type": "Feature",
                        "id": format!("{n}-{i}"),
                        "geometry": {"type": "MultiPolygon", "coordinates": []},
                        "properties": {"BESLUTSSTATUS": "Gällande", "SKYDDSTYP": "Naturreservat"}
                    })
                })
                .collect();
            Ok(
                serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features}))
                    .unwrap(),
            )
        }
    }

    fn fetch_dense(dense: &Dense) -> Result<Vec<Vec<Value>>, FetchError> {
        let scratch = tempfile::tempdir().unwrap();
        sources()
            .remove(0)
            .fetch(dense, &stockholm(), &scratch.path().join("part"))
    }

    #[test]
    fn the_quarters_tile_the_cell_exactly() {
        let cell = Cell {
            min_e: 100.0,
            min_n: 1000.0,
            max_e: 140.0,
            max_n: 1300.0,
        };
        let quarter = |min_e, min_n, max_e, max_n| Cell {
            min_e,
            min_n,
            max_e,
            max_n,
        };
        assert_eq!(
            cell.quarters(),
            [
                quarter(100.0, 1000.0, 120.0, 1150.0),
                quarter(120.0, 1000.0, 140.0, 1150.0),
                quarter(100.0, 1150.0, 120.0, 1300.0),
                quarter(120.0, 1150.0, 140.0, 1300.0),
            ]
        );
    }

    #[test]
    fn a_cell_that_stays_full_at_the_lowest_level_is_an_error_after_five_cuts() {
        let dense = Dense {
            full_above: 0.0,
            asked: RefCell::new(0),
        };
        let err = fetch_dense(&dense).unwrap_err();
        assert!(
            err.to_string().contains("more than one answer gives"),
            "{err}"
        );
        // The first cell and one cell at each of the five levels below it.
        assert_eq!(*dense.asked.borrow(), 6);
    }

    #[test]
    fn a_box_that_needs_too_many_requests_is_stopped_at_the_limit() {
        // Full down to the fifth cut, so the quarters ask 1 + 4 + 16 + 64 + 256 full cells and
        // then 1024 small ones: the limit of 400 requests stops it.
        let width = Cell::of(&stockholm()).max_e - Cell::of(&stockholm()).min_e;
        let dense = Dense {
            full_above: width / 32.0 * 1.5,
            asked: RefCell::new(0),
        };
        let err = fetch_dense(&dense).unwrap_err();
        assert!(err.to_string().contains("more than 400 times"), "{err}");
        assert_eq!(*dense.asked.borrow(), MAX_REQUESTS);
    }

    #[test]
    fn an_error_answer_is_an_error() {
        struct Broken;
        impl Fetcher for Broken {
            fn get(&self, _url: &str) -> Result<Vec<u8>, FetchError> {
                Ok(b"<?xml version=\"1.0\"?><ExceptionReport/>".to_vec())
            }
        }
        let scratch = tempfile::tempdir().unwrap();
        let source = sources().remove(0);
        let err = source
            .fetch(&Broken, &stockholm(), &scratch.path().join("part"))
            .unwrap_err();
        assert!(err.to_string().contains("not GeoJSON"), "{err}");
    }

    #[test]
    fn every_type_of_the_register_has_a_kind() {
        let expected = BTreeMap::from([
            ("Nationalpark", ProtectedObjectKind::NationalParkSe),
            ("Naturreservat", ProtectedObjectKind::NatureReserveSe),
            ("Naturvårdsområde", ProtectedObjectKind::NatureReserveSe),
            ("Kulturreservat", ProtectedObjectKind::CultureReserveSe),
            ("Naturminne", ProtectedObjectKind::NatureMonumentSe),
            (
                "Övrigt biotopskyddsområde",
                ProtectedObjectKind::BiotopeProtectionSe,
            ),
            (
                "Djur- och växtskyddsområde",
                ProtectedObjectKind::AnimalPlantProtectionSe,
            ),
            (
                "Landskapsbildsskyddsområde",
                ProtectedObjectKind::LandscapeImageProtectionSe,
            ),
            (
                "Vattenskyddsområde",
                ProtectedObjectKind::WaterProtectionAreaSe,
            ),
            ("Interimistiskt förbud", ProtectedObjectKind::InterimBanSe),
        ]);
        for (protection, kind) in expected {
            assert_eq!(kind_of(protection), Some(kind), "{protection}");
        }
        assert_eq!(kind_of("Något nytt"), None);
    }

    #[test]
    fn the_findings_carry_kind_name_and_shape_and_skip_what_is_not_in_force() {
        let service = service(vec![
            (7, "Nationalpark", "Gällande", 18.05, 59.33),
            (8, "Något nytt", "Gällande", 18.06, 59.33),
        ]);
        let features = run(&service, &stockholm()).unwrap();
        let source = sources().remove(0);
        let findings = source.findings(LAYER, &features);
        assert_eq!(findings.len(), 1);
        match &findings[0].kind {
            FindingKind::ProtectedObject {
                kind,
                name,
                citation,
            } => {
                assert_eq!(*kind, ProtectedObjectKind::NationalParkSe);
                assert_eq!(name.as_deref(), Some("Område 7"));
                assert!(citation.is_none());
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(findings[0].geometry, Geometry::MultiPolygon(_)));
        let stored = json!({"geometry": features[0]["geometry"],
            "properties": {"SKYDDSTYP": "Nationalpark", "BESLUTSSTATUS": "Beslutat"}});
        assert!(source.findings(LAYER, &[stored]).is_empty());
        assert!(source.findings("other", &features).is_empty());
    }

    #[test]
    fn the_source_names_its_country_credit_and_licence() {
        let source = sources().remove(0);
        assert_eq!(source.country(), Some(Country::Se));
        assert_eq!(source.info().key, "naturvardsregistret");
        assert_eq!(source.info().credit, "Källa: Naturvårdsverket (CC0)");
        assert_eq!(source.info().layers, [LAYER]);
        assert!(!source.info().sampled);
    }
}
