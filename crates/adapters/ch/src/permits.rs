// SPDX-License-Identifier: AGPL-3.0-or-later

//! The source of the permit notes of Switzerland (ADR 0221): the protected areas and the federal
//! inventories of nature conservation of the Federal Office for the Environment (BAFU), asked
//! through the identify service of the federal geoportal (`api3.geo.admin.ch`). It is open,
//! needs no key and answers GeoJSON in WGS 84.
//!
//! One request per layer asks the box of the map area. The service gives at most 200 features
//! per answer and has no paging, so a full answer is an error and not a silent cut: a map area
//! is far smaller than what 200 areas of one layer fill.

use std::collections::HashSet;
use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    ProtectedObjectKind, Wording,
};
use geo_types::{Geometry, Rect};
use serde_json::{Map, Value, json};

/// The host of the service.
pub const PERMITS_HOST: &str = "api3.geo.admin.ch";

/// The credit line: the federal geoportal names the Federal Office for the Environment as the
/// owner of these layers, and the federal open government data ask for the source (ADR 0221).
pub const CREDIT: &str = "Quelle: Bundesamt für Umwelt BAFU";

/// The identify service of the federal geoportal.
const IDENTIFY: &str = "https://api3.geo.admin.ch/rest/services/api/MapServer/identify";

/// The features the service gives per answer at most; an answer of this size may be cut off.
const PAGE: usize = 200;

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// One layer of the federal geoportal the notes read.
struct Layer {
    /// The key of the layer in the store.
    key: &'static str,
    /// The id of the layer at the geoportal.
    id: &'static str,
    /// The attribute that holds the name of an area.
    name: &'static str,
    /// What the notes put before the name, in German as the inventories are called.
    label: &'static str,
}

/// The layers, in the order of [`PermitSourceInfo::layers`].
const LAYERS: [Layer; 13] = [
    Layer {
        key: "bln",
        id: "ch.bafu.bundesinventare-bln",
        name: "bln_name",
        label: "BLN",
    },
    Layer {
        key: "auen",
        id: "ch.bafu.bundesinventare-auen",
        name: "name",
        label: "Auengebiet",
    },
    Layer {
        key: "flachmoore",
        id: "ch.bafu.bundesinventare-flachmoore",
        name: "name",
        label: "Flachmoor",
    },
    Layer {
        key: "hochmoore",
        id: "ch.bafu.bundesinventare-hochmoore",
        name: "name",
        label: "Hochmoor",
    },
    Layer {
        key: "moorlandschaften",
        id: "ch.bafu.bundesinventare-moorlandschaften",
        name: "name",
        label: "Moorlandschaft",
    },
    Layer {
        key: "amphibien",
        id: "ch.bafu.bundesinventare-amphibien",
        name: "name",
        label: "Amphibienlaichgebiet",
    },
    Layer {
        key: "trockenwiesen",
        id: "ch.bafu.bundesinventare-trockenwiesen_trockenweiden",
        name: "name",
        label: "Trockenwiese und -weide",
    },
    Layer {
        key: "jagdbanngebiete",
        id: "ch.bafu.bundesinventare-jagdbanngebiete",
        name: "gebietsname",
        label: "Jagdbanngebiet",
    },
    Layer {
        key: "vogelreservate",
        id: "ch.bafu.bundesinventare-vogelreservate",
        name: "name",
        label: "Wasser- und Zugvogelreservat",
    },
    Layer {
        key: "waldreservate",
        id: "ch.bafu.waldreservate",
        name: "name",
        label: "Waldreservat",
    },
    Layer {
        key: "paerke",
        id: "ch.bafu.schutzgebiete-paerke_nationaler_bedeutung_perimeter",
        name: "name",
        label: "",
    },
    Layer {
        key: "smaragd",
        id: "ch.bafu.schutzgebiete-smaragd",
        name: "em_name",
        label: "Smaragd-Gebiet",
    },
    Layer {
        key: "wildruhezonen",
        id: "ch.bafu.wrz-wildruhezonen_portal",
        name: "wrz_name",
        label: "",
    },
];

/// The keys of the layers, for [`PermitSourceInfo::layers`].
const KEYS: [&str; 13] = [
    "bln",
    "auen",
    "flachmoore",
    "hochmoore",
    "moorlandschaften",
    "amphibien",
    "trockenwiesen",
    "jagdbanngebiete",
    "vogelreservate",
    "waldreservate",
    "paerke",
    "smaragd",
    "wildruhezonen",
];

/// The category of the Swiss National Park in the layer of the parks.
const NATIONAL_PARK: &str = "SNP";

/// The credit line of the boundaries: swisstopo, as for its other data (ADR 0208).
pub const CREDIT_BOUNDARIES: &str = "© swisstopo";

/// The credit line of the cultural property layers (ADR 0222): the federal offices that keep
/// the inventories.
pub const CREDIT_HERITAGE: &str =
    "Quelle: Bundesamt für Bevölkerungsschutz BABS, Bundesamt für Kultur BAK";

/// The layers of the boundaries: the cantons, the municipalities and the districts (ADR 0223).
/// The layer of the municipalities is a time series of one entry per year, so it is asked for
/// one year.
const BOUNDARY_LAYERS: [Layer; 3] = [
    Layer {
        key: "kantone",
        id: "ch.swisstopo.swissboundaries3d-kanton-flaeche.fill",
        name: "name",
        label: "Kanton",
    },
    Layer {
        key: "gemeinden",
        id: "ch.swisstopo.swissboundaries3d-gemeinde-flaeche.fill",
        name: "gemname",
        label: "Gemeinde",
    },
    Layer {
        key: "bezirke",
        id: "ch.swisstopo.swissboundaries3d-bezirk-flaeche.fill",
        name: "name",
        label: "Bezirk",
    },
];

/// The layers of the cultural property: the inventory of cultural property of national
/// importance (KGS, points), the townscapes of the federal inventory ISOS (one point per
/// site) and the UNESCO World Heritage cultural sites (areas).
const HERITAGE_LAYERS: [Layer; 3] = [
    Layer {
        key: "kgs",
        id: "ch.babs.kulturgueter",
        name: "beschreibung",
        label: "KGS-Objekt",
    },
    Layer {
        key: "isos",
        id: "ch.bak.bundesinventar-schuetzenswerte-ortsbilder",
        name: "name",
        label: "ISOS-Ortsbild",
    },
    Layer {
        key: "welterbe",
        id: "ch.bak.schutzgebiete-unesco_weltkulturerbe",
        name: "name_de",
        label: "UNESCO-Welterbe",
    },
];

/// The sources of Switzerland.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        protected_areas(),
        Box::new(Boundaries {
            info: PermitSourceInfo {
                key: "swisstopo-boundaries",
                label: Wording {
                    en: "swisstopo",
                    de: "swisstopo",
                },
                what: Wording {
                    en: "cantons, districts and municipalities",
                    de: "Kantone, Bezirke und Gemeinden",
                },
                credit: CREDIT_BOUNDARIES,
                note: None,
                sampled: false,
                gaps: None,
                layers: &["kantone", "gemeinden", "bezirke"],
                sections: &[PermitSection::AdminUnits],
                offices: None,
            },
        }),
        Box::new(Heritage {
            info: PermitSourceInfo {
                key: "federal-heritage",
                label: Wording {
                    en: "BABS and BAK",
                    de: "BABS und BAK",
                },
                what: Wording {
                    en: "cultural property of national importance",
                    de: "Kulturgüter von nationaler Bedeutung",
                },
                credit: CREDIT_HERITAGE,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the cultural property of regional importance and the monument lists of the cantons are not in it; the townscapes of ISOS are one point per site",
                    de: "die Kulturgüter von regionaler Bedeutung und die Denkmallisten der Kantone fehlen darin; die Ortsbilder des ISOS sind ein Punkt je Ortsbild",
                }),
                layers: &["kgs", "isos", "welterbe"],
                sections: &[PermitSection::Monuments],
                offices: None,
            },
        }),
    ]
}

/// The source of the protected areas of the BAFU.
fn protected_areas() -> Box<dyn PermitSource> {
    Box::new(Bafu {
        info: PermitSourceInfo {
            key: "bafu-protected-areas",
            label: Wording {
                en: "BAFU",
                de: "BAFU",
            },
            what: Wording {
                en: "protected areas and federal inventories of nature conservation",
                de: "Schutzgebiete und Bundesinventare des Naturschutzes",
            },
            credit: CREDIT,
            note: None,
            sampled: false,
            gaps: Some(Wording {
                en: "the protected areas of the cantons and the municipalities are not in it",
                de: "die Schutzgebiete der Kantone und der Gemeinden fehlen darin",
            }),
            layers: &KEYS,
            sections: &[PermitSection::ProtectedObjects],
            offices: None,
        },
    })
}

/// The protected areas and inventories of the BAFU.
struct Bafu {
    info: PermitSourceInfo,
}

/// The URL of the features of `layer` inside `bbox` (WGS 84): the geometry of the answer comes as
/// GeoJSON in WGS 84, and the tolerance 0 keeps to the box.
fn query_url(layer: &Layer, bbox: &Rect<f64>, year: Option<i32>) -> String {
    let (w, s, e, n) = (bbox.min().x, bbox.min().y, bbox.max().x, bbox.max().y);
    let time = year
        .map(|y| format!("&timeInstant={y}"))
        .unwrap_or_default();
    format!(
        "{IDENTIFY}?geometryType=esriGeometryEnvelope&geometry={w:.6},{s:.6},{e:.6},{n:.6}\
         &sr=4326&layers=all:{id}&mapExtent={w:.6},{s:.6},{e:.6},{n:.6}\
         &imageDisplay=1000,1000,96&tolerance=0&returnGeometry=true&geometryFormat=geojson\
         &lang=de&limit={PAGE}{time}",
        id = layer.id,
    )
}

/// The features of one answer. The service answers an error as JSON with a `code`.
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
        wrong(format!("the answer is not JSON ({e}): {start}"))
    })?;
    match value.get_mut("results").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => {
            let detail = value
                .get("detail")
                .and_then(Value::as_str)
                .unwrap_or("no list of results");
            Err(wrong(format!("the answer has no results: {detail}")))
        }
    }
}

/// The features of `layer` inside `bbox`, as the service gives them. A full answer is an error and
/// not a silent cut: the service has no second page.
fn fetch_layer(
    fetcher: &dyn Fetcher,
    layer: &Layer,
    bbox: &Rect<f64>,
    part: &Path,
    year: Option<i32>,
) -> Result<Vec<Value>, FetchError> {
    let url = query_url(layer, bbox, year);
    let page = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
        read_page(&url, bytes)
    })?;
    if page.len() >= PAGE {
        return Err(FetchError::Http {
            url,
            message: format!(
                "the layer {} holds {PAGE} or more areas in the box, more than one answer gives",
                layer.id
            ),
        });
    }
    Ok(page)
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank.
fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// What the notes read of an area: the name, with the kind of inventory before it, and for a
/// park the category and for a wildlife quiet zone the legal basis, and nothing else the layer
/// holds.
fn slim(layer: &Layer, feature: Value) -> Option<(String, Value)> {
    let id = match feature.get("id").or_else(|| feature.get("featureId"))? {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let name = property(&feature, layer.name)?;
    let name = if layer.label.is_empty() {
        name
    } else {
        format!("{}: {name}", layer.label)
    };
    let mut kept = Map::new();
    kept.insert("name".to_string(), Value::String(name));
    if layer.key == "paerke" {
        kept.insert(
            "category".to_string(),
            Value::String(property(&feature, "kategorie")?),
        );
    }
    if layer.key == "wildruhezonen"
        && let Some(basis) = property(&feature, "grundlage")
    {
        kept.insert("basis".to_string(), Value::String(basis));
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

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// The kind of the areas of a layer; `None` for a layer or a park category the notes do not know.
fn kind_of(layer: &str, category: Option<&str>) -> Option<ProtectedObjectKind> {
    Some(match layer {
        "bln" | "auen" | "flachmoore" | "hochmoore" | "moorlandschaften" | "amphibien"
        | "trockenwiesen" => ProtectedObjectKind::FederalInventoryCh,
        "jagdbanngebiete" | "vogelreservate" => ProtectedObjectKind::GameReserveCh,
        "waldreservate" => ProtectedObjectKind::ForestReserveCh,
        "smaragd" => ProtectedObjectKind::EmeraldSiteCh,
        "wildruhezonen" => ProtectedObjectKind::WildlifeQuietZoneCh,
        "paerke" => match category? {
            NATIONAL_PARK => ProtectedObjectKind::NationalParkCh,
            // The regional nature parks and the nature discovery parks.
            _ => ProtectedObjectKind::NatureParkCh,
        },
        _ => return None,
    })
}

impl PermitSource for Bafu {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Ch)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let mut out = Vec::new();
        for layer in &LAYERS {
            let page = fetch_layer(fetcher, layer, bbox, part, None)?;
            let mut seen = HashSet::new();
            out.push(
                page.into_iter()
                    .filter_map(|feature| slim(layer, feature))
                    .filter(|(id, _)| seen.insert(id.clone()))
                    .map(|(_, feature)| feature)
                    .collect(),
            );
        }
        Ok(out)
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        features
            .iter()
            .filter_map(|feature| {
                let kind = kind_of(layer, property(feature, "category").as_deref())?;
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind,
                        name: property(feature, "name"),
                        citation: property(feature, "basis"),
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The cantons and municipalities of swissBOUNDARIES3D.
struct Boundaries {
    info: PermitSourceInfo,
}

/// The cultural property of the federal offices.
struct Heritage {
    info: PermitSourceInfo,
}

/// The boolean property `key`; `None` when it is missing or not a boolean.
fn flag(feature: &Value, key: &str) -> Option<bool> {
    feature.get("properties")?.get(key)?.as_bool()
}

/// What the notes read of a canton or a municipality: the name with `Kanton` or `Gemeinde` before
/// it, and the code: the abbreviation of a canton, the number of the Federal Statistical Office
/// (BFS) of a municipality.
fn slim_unit(layer: &Layer, feature: Value) -> Option<(String, Value)> {
    let id = id_of(&feature)?;
    let name = property(&feature, layer.name)?;
    let code = if layer.key == "kantone" {
        property(&feature, "ak")?
    } else if layer.key == "bezirke" {
        // The layer of the districts has no number: the name is all there is.
        String::new()
    } else {
        // The municipalities of the layer in force: the others belong to an earlier year.
        if flag(&feature, "is_current_jahr") != Some(true) {
            return None;
        }
        feature
            .get("properties")?
            .get("gde_nr")?
            .as_i64()?
            .to_string()
    };
    Some((
        id,
        json!({
            "type": "Feature",
            "geometry": feature.get("geometry")?,
            "properties": {"name": format!("{}: {name}", layer.label), "code": code},
        }),
    ))
}

/// The identifier of a result of the service.
fn id_of(feature: &Value) -> Option<String> {
    Some(
        match feature.get("id").or_else(|| feature.get("featureId"))? {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        },
    )
}

/// What the notes read of a cultural property: the name with the kind before it and the link of
/// an ISOS townscape.
fn slim_heritage(layer: &Layer, feature: Value) -> Option<(String, Value)> {
    let id = id_of(&feature)?;
    let name = property(&feature, layer.name)?;
    let mut kept = Map::new();
    kept.insert(
        "name".to_string(),
        Value::String(format!("{}: {name}", layer.label)),
    );
    kept.insert("kind".to_string(), Value::String(layer.label.to_string()));
    if layer.key == "isos"
        && let Some(url) = property(&feature, "url")
        && url.starts_with("https://")
    {
        kept.insert("link".to_string(), Value::String(url));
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

/// The year the layer of the municipalities is asked for: this one, and the one before it when
/// the layer has no entry in force for this one yet.
fn years() -> [i32; 2] {
    use chrono::Datelike;
    let year = chrono::Utc::now().year();
    [year, year - 1]
}

impl PermitSource for Boundaries {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Ch)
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
        let level = match layer {
            "kantone" => AdminUnitLevel::Region,
            "gemeinden" => AdminUnitLevel::Municipality,
            "bezirke" => AdminUnitLevel::County,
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

impl Boundaries {
    /// [`PermitSource::fetch`] with the years to ask for the layer of the municipalities, the
    /// first with a municipality in force wins.
    fn fetch_in_years(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        years: [i32; 2],
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let dedupe = |layer: &Layer, page: Vec<Value>| -> Vec<Value> {
            let mut seen = HashSet::new();
            page.into_iter()
                .filter_map(|feature| slim_unit(layer, feature))
                .filter(|(id, _)| seen.insert(id.clone()))
                .map(|(_, feature)| feature)
                .collect()
        };
        let cantons = dedupe(
            &BOUNDARY_LAYERS[0],
            fetch_layer(fetcher, &BOUNDARY_LAYERS[0], bbox, part, None)?,
        );
        let mut municipalities = Vec::new();
        for year in years {
            let page = fetch_layer(fetcher, &BOUNDARY_LAYERS[1], bbox, part, Some(year))?;
            municipalities = dedupe(&BOUNDARY_LAYERS[1], page);
            if !municipalities.is_empty() {
                break;
            }
        }
        let districts = dedupe(
            &BOUNDARY_LAYERS[2],
            fetch_layer(fetcher, &BOUNDARY_LAYERS[2], bbox, part, None)?,
        );
        Ok(vec![cantons, municipalities, districts])
    }
}

impl PermitSource for Heritage {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Ch)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let mut out = Vec::new();
        for layer in &HERITAGE_LAYERS {
            let page = fetch_layer(fetcher, layer, bbox, part, None)?;
            let mut seen = HashSet::new();
            out.push(
                page.into_iter()
                    .filter_map(|feature| slim_heritage(layer, feature))
                    .filter(|(id, _)| seen.insert(id.clone()))
                    .map(|(_, feature)| feature)
                    .collect(),
            );
        }
        Ok(out)
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if !HERITAGE_LAYERS.iter().any(|l| l.key == layer) {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::Monument {
                        kind: property(feature, "kind")?,
                        link: property(feature, "link"),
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

    use geo_types::coord;

    use super::*;

    /// A fetcher that answers by the layer in the URL and records what it was asked.
    struct Service {
        /// The features per layer id, as the service gives them.
        answers: Vec<(&'static str, Vec<Value>)>,
        asked: RefCell<Vec<String>>,
    }

    impl Fetcher for Service {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            let results: Vec<Value> = self
                .answers
                .iter()
                .find(|(id, _)| url.contains(&format!("layers=all:{id}&")))
                .map(|(_, features)| features.clone())
                .unwrap_or_default();
            Ok(serde_json::to_vec(&json!({ "results": results })).unwrap())
        }
    }

    /// An area as the service gives it with `geometryFormat=geojson`: a square of 0.001° with an
    /// id and the properties.
    fn area(id: u32, properties: Value) -> Value {
        json!({
            "type": "Feature",
            "id": id,
            "featureId": id,
            "layerBodId": "x",
            "geometry": {"type": "MultiPolygon", "coordinates": [[[
                [7.45, 46.95], [7.451, 46.95], [7.451, 46.951], [7.45, 46.951], [7.45, 46.95]
            ]]]},
            "properties": properties,
        })
    }

    fn answering(answers: Vec<(&'static str, Vec<Value>)>) -> Service {
        Service {
            answers,
            asked: RefCell::new(Vec::new()),
        }
    }

    /// A map box of about 1 km at Bern.
    fn bern() -> Rect<f64> {
        Rect::new(coord! { x: 7.44, y: 46.94 }, coord! { x: 7.455, y: 46.955 })
    }

    fn fetch(service: &Service) -> Result<Vec<Vec<Value>>, FetchError> {
        let part = tempfile::tempdir().unwrap();
        sources()[0].fetch(service, &bern(), &part.path().join("x.part"))
    }

    #[test]
    fn the_source_names_the_layers_in_the_order_it_fetches_them() {
        let info = sources().remove(0).info().clone();
        let ids: Vec<_> = LAYERS.iter().map(|l| l.key).collect();
        assert_eq!(info.layers, ids);
        assert_eq!(info.layers.len(), 13);
        assert_eq!(info.sections, [PermitSection::ProtectedObjects]);
        assert_eq!(sources()[0].country(), Some(Country::Ch));
    }

    #[test]
    fn each_layer_is_asked_with_the_box_in_wgs_84_and_a_limit() {
        let service = answering(vec![]);
        let layers = fetch(&service).unwrap();
        assert_eq!(layers.len(), 13);
        let asked = service.asked.borrow();
        assert_eq!(asked.len(), 13);
        for (url, layer) in asked.iter().zip(&LAYERS) {
            assert!(
                url.starts_with("https://api3.geo.admin.ch/rest/services/api/MapServer/identify?"),
                "{url}"
            );
            assert!(url.contains(&format!("layers=all:{}&", layer.id)), "{url}");
            assert!(
                url.contains("geometry=7.440000,46.940000,7.455000,46.955000&sr=4326"),
                "{url}"
            );
            assert!(url.contains("tolerance=0&returnGeometry=true&geometryFormat=geojson"));
            assert!(url.ends_with("limit=200"), "{url}");
        }
    }

    #[test]
    fn an_area_keeps_its_name_with_the_kind_of_inventory_and_nothing_else() {
        let service = answering(vec![(
            "ch.bafu.bundesinventare-bln",
            vec![area(
                1314,
                json!({"bln_name": "Aarelandschaft zwischen Thun und Bern",
                       "bln_obj": 1314, "linkurldescription": "https://x"}),
            )],
        )]);
        let layers = fetch(&service).unwrap();
        assert_eq!(layers[0].len(), 1);
        let properties = layers[0][0]["properties"].as_object().unwrap();
        assert_eq!(properties.len(), 1);
        assert_eq!(
            properties["name"],
            "BLN: Aarelandschaft zwischen Thun und Bern"
        );
        let findings = sources()[0].findings("bln", &layers[0]);
        assert_eq!(findings.len(), 1);
        assert!(matches!(
            &findings[0].kind,
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::FederalInventoryCh,
                name: Some(name),
                citation: None,
            } if name == "BLN: Aarelandschaft zwischen Thun und Bern"
        ));
    }

    #[test]
    fn a_part_of_one_area_is_kept_once() {
        let one = area(7, json!({"name": "Belper Giessen"}));
        let service = answering(vec![(
            "ch.bafu.bundesinventare-auen",
            vec![one.clone(), one],
        )]);
        let layers = fetch(&service).unwrap();
        assert_eq!(layers[1].len(), 1);
    }

    #[test]
    fn every_layer_has_its_kind_and_the_parks_split_by_category() {
        use ProtectedObjectKind as K;
        let expected = [
            ("bln", K::FederalInventoryCh),
            ("auen", K::FederalInventoryCh),
            ("flachmoore", K::FederalInventoryCh),
            ("hochmoore", K::FederalInventoryCh),
            ("moorlandschaften", K::FederalInventoryCh),
            ("amphibien", K::FederalInventoryCh),
            ("trockenwiesen", K::FederalInventoryCh),
            ("jagdbanngebiete", K::GameReserveCh),
            ("vogelreservate", K::GameReserveCh),
            ("waldreservate", K::ForestReserveCh),
            ("smaragd", K::EmeraldSiteCh),
            ("wildruhezonen", K::WildlifeQuietZoneCh),
        ];
        for (layer, kind) in expected {
            assert_eq!(kind_of(layer, None), Some(kind), "{layer}");
        }
        assert_eq!(kind_of("paerke", None), None);
        assert_eq!(kind_of("paerke", Some("SNP")), Some(K::NationalParkCh));
        assert_eq!(kind_of("paerke", Some("RN")), Some(K::NatureParkCh));
        assert_eq!(kind_of("paerke", Some("NE")), Some(K::NatureParkCh));
        assert_eq!(kind_of("other", None), None);
    }

    #[test]
    fn the_layers_use_their_own_name_attribute() {
        let names = [
            (
                "ch.bafu.bundesinventare-jagdbanngebiete",
                "gebietsname",
                "Augstmatthorn",
            ),
            ("ch.bafu.schutzgebiete-smaragd", "em_name", "Belpau"),
            (
                "ch.bafu.wrz-wildruhezonen_portal",
                "wrz_name",
                "Weissenstein (Nr. 1.0)",
            ),
        ];
        for (id, attribute, name) in names {
            let service = answering(vec![(id, vec![area(1, json!({ attribute: name }))])]);
            let layers = fetch(&service).unwrap();
            let layer = LAYERS.iter().position(|l| l.id == id).unwrap();
            assert_eq!(layers[layer].len(), 1, "{id}");
            let stored = layers[layer][0]["properties"]["name"].as_str().unwrap();
            assert!(stored.ends_with(name), "{stored}");
        }
        // A layer reads its own attribute only: a name under another key is no name.
        let service = answering(vec![(
            "ch.bafu.bundesinventare-jagdbanngebiete",
            vec![area(1, json!({"name": "wrong"}))],
        )]);
        assert!(fetch(&service).unwrap()[7].is_empty());
    }

    #[test]
    fn a_wildlife_quiet_zone_keeps_its_legal_basis_as_the_citation() {
        let service = answering(vec![(
            "ch.bafu.wrz-wildruhezonen_portal",
            vec![area(
                3,
                json!({"wrz_name": "Wildruhezonen Weissenstein (Nr. 1.0)",
                       "grundlage": " RRB 2021/1041 ", "bestimmung": "R100"}),
            )],
        )]);
        let layers = fetch(&service).unwrap();
        let findings = sources()[0].findings("wildruhezonen", &layers[12]);
        assert!(matches!(
            &findings[0].kind,
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::WildlifeQuietZoneCh,
                name: Some(name),
                citation: Some(citation),
            } if name == "Wildruhezonen Weissenstein (Nr. 1.0)" && citation == "RRB 2021/1041"
        ));
        // Another layer keeps no basis.
        let service = answering(vec![(
            "ch.bafu.waldreservate",
            vec![area(4, json!({"name": "Aareufer", "grundlage": "x"}))],
        )]);
        let layers = fetch(&service).unwrap();
        assert_eq!(layers[9][0]["properties"].as_object().unwrap().len(), 1);
    }

    #[test]
    fn a_park_without_a_category_or_a_feature_without_a_geometry_is_left_out() {
        let mut without_geometry = area(2, json!({"name": "Ohne Form"}));
        without_geometry.as_object_mut().unwrap().remove("geometry");
        let service = answering(vec![
            (
                "ch.bafu.schutzgebiete-paerke_nationaler_bedeutung_perimeter",
                vec![
                    area(
                        1,
                        json!({"name": "Schweizerischer Nationalpark", "kategorie": "SNP"}),
                    ),
                    area(2, json!({"name": "Naturpark Beverin"})),
                    area(3, json!({"name": "Naturpark Gantrisch", "kategorie": "RN"})),
                ],
            ),
            ("ch.bafu.waldreservate", vec![without_geometry]),
        ]);
        let layers = fetch(&service).unwrap();
        let parks = sources()[0].findings("paerke", &layers[10]);
        let kinds: Vec<_> = parks
            .iter()
            .map(|f| match &f.kind {
                FindingKind::ProtectedObject { kind, .. } => *kind,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                ProtectedObjectKind::NationalParkCh,
                ProtectedObjectKind::NatureParkCh
            ]
        );
        assert!(layers[9].is_empty());
        assert!(sources()[0].findings("unknown", &layers[10]).is_empty());
    }

    #[test]
    fn a_full_answer_is_an_error_and_not_a_silent_cut() {
        let many: Vec<Value> = (0..PAGE as u32)
            .map(|i| area(i, json!({"name": format!("Moor {i}")})))
            .collect();
        let service = answering(vec![("ch.bafu.bundesinventare-hochmoore", many)]);
        let error = fetch(&service).unwrap_err().to_string();
        assert!(error.contains("200 or more"), "{error}");
        assert!(error.contains("hochmoore"), "{error}");
        // One feature fewer is an answer.
        let almost: Vec<Value> = (0..PAGE as u32 - 1)
            .map(|i| area(i, json!({"name": format!("Moor {i}")})))
            .collect();
        let service = service_of(almost);
        assert_eq!(fetch(&service).unwrap()[3].len(), PAGE - 1);
    }

    fn service_of(features: Vec<Value>) -> Service {
        answering(vec![("ch.bafu.bundesinventare-hochmoore", features)])
    }

    #[test]
    fn an_answer_that_is_not_a_list_of_results_is_an_error_with_the_detail() {
        struct Broken(&'static [u8]);
        impl Fetcher for Broken {
            fn get(&self, _: &str) -> Result<Vec<u8>, FetchError> {
                Ok(self.0.to_vec())
            }
        }
        let part = tempfile::tempdir().unwrap();
        let part = part.path().join("x.part");
        let error = sources()[0]
            .fetch(
                &Broken(br#"{"detail": "No GeoTable was found", "status": "error", "code": 400}"#),
                &bern(),
                &part,
            )
            .unwrap_err()
            .to_string();
        assert!(error.contains("No GeoTable was found"), "{error}");
        let error = sources()[0]
            .fetch(&Broken(b"<html>oops</html>"), &bern(), &part)
            .unwrap_err()
            .to_string();
        assert!(error.contains("not JSON"), "{error}");
        assert!(error.contains("<html>oops</html>"), "{error}");
        let error = sources()[0]
            .fetch(&Broken(b"{}"), &bern(), &part)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no list of results"), "{error}");
    }

    /// The source with the key `key`.
    fn source(key: &str) -> Box<dyn PermitSource> {
        sources().into_iter().find(|s| s.info().key == key).unwrap()
    }

    fn fetch_from(
        source: &dyn PermitSource,
        service: &dyn Fetcher,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let part = tempfile::tempdir().unwrap();
        source.fetch(service, &bern(), &part.path().join("x.part"))
    }

    #[test]
    fn the_three_sources_have_their_own_keys_sections_and_layers() {
        let all = sources();
        let keys: Vec<_> = all.iter().map(|s| s.info().key).collect();
        assert_eq!(
            keys,
            [
                "bafu-protected-areas",
                "swisstopo-boundaries",
                "federal-heritage"
            ]
        );
        assert_eq!(all[1].info().sections, [PermitSection::AdminUnits]);
        assert_eq!(all[1].info().layers, ["kantone", "gemeinden", "bezirke"]);
        assert_eq!(all[2].info().sections, [PermitSection::Monuments]);
        assert_eq!(all[2].info().layers, ["kgs", "isos", "welterbe"]);
        assert!(all.iter().all(|s| s.country() == Some(Country::Ch)));
        assert!(all.iter().all(|s| s.info().credit.len() > 5));
    }

    #[test]
    fn a_canton_and_the_municipalities_in_force_become_administrative_units() {
        let service = answering(vec![
            (
                "ch.swisstopo.swissboundaries3d-kanton-flaeche.fill",
                vec![area(2, json!({"ak": "BE", "name": "Bern"}))],
            ),
            (
                "ch.swisstopo.swissboundaries3d-gemeinde-flaeche.fill",
                vec![
                    area(
                        351,
                        json!({"gemname": "Bern", "gde_nr": 351, "is_current_jahr": true}),
                    ),
                    area(
                        1351,
                        json!({"gemname": "Bern", "gde_nr": 351, "is_current_jahr": false}),
                    ),
                    area(352, json!({"gemname": "Köniz", "is_current_jahr": true})),
                ],
            ),
            (
                "ch.swisstopo.swissboundaries3d-bezirk-flaeche.fill",
                vec![area(246, json!({"name": "Bern-Mittelland"}))],
            ),
        ]);
        let boundaries = source("swisstopo-boundaries");
        let layers = fetch_from(boundaries.as_ref(), &service).unwrap();
        // The municipality of an earlier year and the one without a number are left out.
        assert_eq!(layers[0].len(), 1);
        assert_eq!(layers[1].len(), 1);
        assert_eq!(layers[2].len(), 1);
        let units = |layer: &str, features: &[Value]| -> Vec<(AdminUnitLevel, String, String)> {
            boundaries
                .findings(layer, features)
                .into_iter()
                .map(|f| match f.kind {
                    FindingKind::AdminUnit { level, name, code } => (level, name, code),
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(
            units("kantone", &layers[0]),
            [(AdminUnitLevel::Region, "Kanton: Bern".into(), "BE".into())]
        );
        assert_eq!(
            units("gemeinden", &layers[1]),
            [(
                AdminUnitLevel::Municipality,
                "Gemeinde: Bern".into(),
                "351".into()
            )]
        );
        // A district has a name and no number.
        assert_eq!(
            units("bezirke", &layers[2]),
            [(
                AdminUnitLevel::County,
                "Bezirk: Bern-Mittelland".into(),
                String::new()
            )]
        );
        assert!(boundaries.findings("other", &layers[0]).is_empty());
        // The layer of the municipalities is a time series: it is asked for one year.
        let asked = service.asked.borrow();
        assert!(!asked[0].contains("timeInstant"), "{}", asked[0]);
        assert!(asked[1].contains("&timeInstant="), "{}", asked[1]);
    }

    /// A service that answers the layer of the municipalities only for one year.
    struct OneYear(i32);

    impl Fetcher for OneYear {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            let results = if url.contains(&format!("timeInstant={}", self.0)) {
                vec![area(
                    1,
                    json!({"gemname": "Bern", "gde_nr": 351, "is_current_jahr": true}),
                )]
            } else {
                Vec::new()
            };
            Ok(serde_json::to_vec(&json!({ "results": results })).unwrap())
        }
    }

    #[test]
    fn the_municipalities_come_from_the_year_before_when_this_year_has_none_in_force() {
        let part = tempfile::tempdir().unwrap();
        let part = part.path().join("x.part");
        let boundaries = Boundaries {
            info: sources().remove(1).info().clone(),
        };
        let layers = boundaries
            .fetch_in_years(&OneYear(2025), &bern(), &part, [2026, 2025])
            .unwrap();
        assert_eq!(layers[1].len(), 1);
        // With the year the service knows first, the other year is not asked.
        let layers = boundaries
            .fetch_in_years(&OneYear(2026), &bern(), &part, [2026, 2025])
            .unwrap();
        assert_eq!(layers[1].len(), 1);
        // With none of the two years, the layer is empty.
        let layers = boundaries
            .fetch_in_years(&OneYear(1999), &bern(), &part, [2026, 2025])
            .unwrap();
        assert!(layers[1].is_empty());
        assert!(years()[0] > 2025 && years()[1] == years()[0] - 1);
    }

    #[test]
    fn cultural_property_becomes_monuments_and_only_a_townscape_keeps_its_https_link() {
        let service = answering(vec![
            (
                "ch.babs.kulturgueter",
                vec![area(
                    11620,
                    json!({"beschreibung": "Gesellschaftshaus zu Pfistern", "url": "https://x"}),
                )],
            ),
            (
                "ch.bak.bundesinventar-schuetzenswerte-ortsbilder",
                vec![
                    area(
                        499,
                        json!({"name": "Bern", "url": "https://www.gisos.bak.admin.ch/sites/499"}),
                    ),
                    area(
                        500,
                        json!({"name": "Thun", "url": "http://insecure.example"}),
                    ),
                ],
            ),
            (
                "ch.bak.schutzgebiete-unesco_weltkulturerbe",
                vec![area(1, json!({"name_de": "Bern, Altstadt"}))],
            ),
        ]);
        let heritage = source("federal-heritage");
        let layers = fetch_from(heritage.as_ref(), &service).unwrap();
        let monuments = |layer: &str, features: &[Value]| -> Vec<(String, Option<String>)> {
            heritage
                .findings(layer, features)
                .into_iter()
                .map(|f| match f.kind {
                    FindingKind::Monument { kind, link } => (kind, link),
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(
            monuments("kgs", &layers[0]),
            [("KGS-Objekt".to_string(), None)]
        );
        assert_eq!(
            monuments("isos", &layers[1]),
            [
                (
                    "ISOS-Ortsbild".to_string(),
                    Some("https://www.gisos.bak.admin.ch/sites/499".to_string())
                ),
                ("ISOS-Ortsbild".to_string(), None)
            ]
        );
        assert_eq!(
            monuments("welterbe", &layers[2]),
            [("UNESCO-Welterbe".to_string(), None)]
        );
        assert!(heritage.findings("other", &layers[0]).is_empty());
        assert_eq!(
            layers[0][0]["properties"]["name"],
            "KGS-Objekt: Gesellschaftshaus zu Pfistern"
        );
    }
}
