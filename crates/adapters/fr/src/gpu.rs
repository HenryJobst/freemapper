// SPDX-License-Identifier: AGPL-3.0-or-later

//! The monuments and sites of the permit notes of France (ADR 0242): the servitudes of public
//! utility of the Géoportail de l'Urbanisme (GPU), served by the WFS of the Géoplateforme. The
//! register of the monuments (Mérimée) has no service that answers a box, so the servitudes are the
//! only open source with a position:
//!
//! - `ac1`: protected historic monuments and their surroundings (`abords`, usually a radius of
//!   500 m),
//! - `ac2`: classified and inscribed sites,
//! - `ac4`: remarkable heritage sites (`site patrimonial remarquable`, also the older ZPPAUP and
//!   AVAP).
//!
//! The servitudes are those the communes and the state offices uploaded; the coverage is not
//! complete and can be older than the law. The notes say so (the `gaps` of the source).
//!
//! The one layer `assiette_sup_s` holds the polygons of all servitudes, so each request filters by
//! `suptype`. A box and a filter cannot go together in the parameters of the service, so both go
//! into one `CQL_FILTER`, where the box is `BBOX(the_geom, lon, lat, lon, lat, 'EPSG:4326')`,
//! longitude first.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, Wording,
};
use geo_types::Rect;
use serde_json::{Value, json};

use crate::permits::{WFS, fetch_features};
use freemapper_sources::geojson_page::{geometry_of, property};

/// The credit line: the servitudes of the Géoportail de l'Urbanisme are open data of the ministry
/// in charge of urban planning, served by IGN. The licence text is not given by the service, so
/// the line names the source only.
pub const CREDIT: &str = "Source : Géoportail de l'Urbanisme (servitudes d'utilité publique), \
     ministère chargé de l'urbanisme et IGN, via la Géoplateforme de l'IGN";

/// The feature type of the polygons of the servitudes.
const TYPE_NAME: &str = "wfs_sup:assiette_sup_s";

/// A layer of the source: its key and the code of the servitude (`suptype`).
struct Layer {
    key: &'static str,
    suptype: &'static str,
}

/// The layers: the monuments, the sites and the remarkable heritage sites.
const LAYERS: [Layer; 3] = [
    Layer {
        key: "monuments-historiques",
        suptype: "ac1",
    },
    Layer {
        key: "sites",
        suptype: "ac2",
    },
    Layer {
        key: "sites-patrimoniaux-remarquables",
        suptype: "ac4",
    },
];

/// The keys of [`LAYERS`].
const KEYS: [&str; 3] = [
    "monuments-historiques",
    "sites",
    "sites-patrimoniaux-remarquables",
];

/// The source of the monuments and sites of France.
pub fn source() -> Box<dyn PermitSource> {
    Box::new(Servitudes {
        info: PermitSourceInfo {
            key: "gpu-servitudes",
            label: Wording {
                en: "Géoportail de l'Urbanisme",
                de: "Géoportail de l'Urbanisme",
            },
            what: Wording {
                en: "monuments historiques and their surroundings, classified and inscribed \
                     sites, remarkable heritage sites",
                de: "Monuments historiques und ihre Umgebung, klassifizierte und eingetragene \
                     Stätten, bemerkenswerte Kulturerbestätten",
            },
            credit: CREDIT,
            note: None,
            sampled: false,
            gaps: Some(Wording {
                en: "the servitudes are those the communes and state offices uploaded, so the \
                     coverage is not complete and can be out of date; the register of the \
                     monuments (Mérimée) has no service with positions, and archaeological \
                     sites are not in it",
                de: "die Servituten sind die, die Gemeinden und staatliche Stellen hochgeladen \
                     haben, daher ist die Abdeckung nicht vollständig und kann veraltet sein; \
                     das Denkmalregister (Mérimée) hat keinen Dienst mit Lagedaten, und \
                     archäologische Stätten fehlen darin",
            }),
            layers: &KEYS,
            sections: &[PermitSection::Monuments],
            offices: None,
        },
    })
}

/// The percent-encoded `CQL_FILTER` for the servitude `suptype` inside `bbox` (WGS 84): the code
/// and the box, longitude first.
fn filter(suptype: &str, bbox: &Rect<f64>) -> String {
    // suptype='ac1' AND BBOX(the_geom,lon0,lat0,lon1,lat1,'EPSG:4326')
    format!(
        "suptype%3D%27{suptype}%27%20AND%20BBOX%28the_geom%2C{:.6}%2C{:.6}%2C{:.6}%2C{:.6}%2C%27EPSG%3A4326%27%29",
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y,
    )
}

/// The URL of the polygons of the servitude `suptype` inside `bbox`.
fn query_url(suptype: &str, bbox: &Rect<f64>) -> String {
    format!(
        "{WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={TYPE_NAME}\
         &outputFormat=application/json&SRSNAME=EPSG:4326&CQL_FILTER={}",
        filter(suptype, bbox)
    )
}

/// What the notes read of a servitude: the shape, the kind (`typeass`), the name of the monument
/// or site (`nomsuplitt`) and the name of the file of the act, which tells a classified site from
/// an inscribed one; the rest of the record stays out of the store.
fn slim(feature: Value) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    for key in ["typeass", "nomsuplitt", "fichier"] {
        if let Some(value) = property(&feature, key) {
            kept.insert(key.to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// Whether the file of the act of a site names a classified (`SC`) or an inscribed (`SI`) site, as
/// in `AC2_SC5013_19650702_act.pdf`.
fn site_class(file: Option<&str>) -> Option<&'static str> {
    let rest = file?.strip_prefix("AC2_")?;
    let mut chars = rest.chars();
    let (a, b, c) = (chars.next()?, chars.next()?, chars.next()?);
    if !c.is_ascii_digit() {
        return None;
    }
    match (a, b) {
        ('S', 'C') => Some("Site classé"),
        ('S', 'I') => Some("Site inscrit"),
        _ => None,
    }
}

/// The kind of a servitude as the notes name it, with the name of the monument or site in brackets
/// where the data give one: "Abords de monument historique (Hôtel de la Préfecture)".
fn label(suptype: &str, feature: &Value) -> String {
    let typeass = property(feature, "typeass");
    let base = match suptype {
        "ac1" => match typeass.as_deref() {
            Some("Périmètre des abords") => "Abords de monument historique".to_string(),
            Some("Monument historique") | None => "Monument historique".to_string(),
            Some(other) => format!("Monument historique ({other})"),
        },
        "ac2" => site_class(property(feature, "fichier").as_deref())
            .unwrap_or("Site classé ou inscrit")
            .to_string(),
        _ => "Site patrimonial remarquable".to_string(),
    };
    match property(feature, "nomsuplitt") {
        Some(name) => format!("{base} ({name})"),
        None => base,
    }
}

/// The servitudes of the Géoportail de l'Urbanisme.
struct Servitudes {
    info: PermitSourceInfo,
}

impl PermitSource for Servitudes {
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
        LAYERS
            .iter()
            .map(|layer| fetch_features(fetcher, &query_url(layer.suptype, bbox), part, slim))
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let Some(layer) = LAYERS.iter().find(|l| l.key == layer) else {
            return Vec::new();
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::Monument {
                        kind: label(layer.suptype, feature),
                        link: None,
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
            coord! { x: 6.1215, y: 45.8955 },
            coord! { x: 6.1345, y: 45.901 },
        )
    }

    fn servitude(typeass: Option<&str>, name: Option<&str>, file: Option<&str>) -> Value {
        let mut properties = json!({"suptype": "ac1", "partition": "x", "paramcalc": 500});
        for (key, value) in [
            ("typeass", typeass),
            ("nomsuplitt", name),
            ("fichier", file),
        ] {
            if let Some(value) = value {
                properties[key] = json!(value);
            }
        }
        json!({
            "type": "Feature",
            "geometry": {"type": "MultiPolygon", "coordinates":
                [[[[6.11, 45.89], [6.14, 45.89], [6.14, 45.91], [6.11, 45.91], [6.11, 45.89]]]]},
            "properties": properties,
        })
    }

    #[test]
    fn the_layers_have_plain_keys_codes_and_one_key_each() {
        assert_eq!(LAYERS.len(), KEYS.len());
        for (layer, key) in LAYERS.iter().zip(KEYS) {
            assert_eq!(layer.key, key);
            assert!(freemapper_adapter_api::permits::plain_key(key), "{key}");
        }
        let codes: Vec<&str> = LAYERS.iter().map(|l| l.suptype).collect();
        assert_eq!(codes, ["ac1", "ac2", "ac4"]);
        assert_eq!(source().info().layers, &KEYS);
        assert_eq!(source().info().sections, &[PermitSection::Monuments]);
        assert!(source().info().gaps.is_some());
        assert!(source().info().credit.contains("Géoportail de l'Urbanisme"));
    }

    #[test]
    fn the_filter_holds_the_code_and_the_box_longitude_first() {
        let url = query_url("ac2", &rect());
        assert!(url.starts_with(WFS), "{url}");
        assert!(url.contains("TYPENAMES=wfs_sup:assiette_sup_s&"), "{url}");
        assert!(url.contains("SRSNAME=EPSG:4326&"), "{url}");
        assert!(
            url.ends_with(
                "CQL_FILTER=suptype%3D%27ac2%27%20AND%20BBOX%28the_geom%2C6.121500%2C45.895500%2C6.134500%2C45.901000%2C%27EPSG%3A4326%27%29"
            ),
            "{url}"
        );
        assert!(!url.contains(' ') && !url.contains('\''), "{url}");
    }

    #[test]
    fn a_site_is_classified_or_inscribed_by_the_file_of_its_act() {
        assert_eq!(
            site_class(Some("AC2_SC5013_19650702_act.pdf")),
            Some("Site classé")
        );
        assert_eq!(
            site_class(Some("AC2_SI553_19370824_act.pdf")),
            Some("Site inscrit")
        );
        // Anything else is not told apart: a file of another code, a letter pair of another
        // kind, no digit after the pair, too short a name, no file.
        assert_eq!(site_class(Some("AC1_SC5013_x.pdf")), None);
        assert_eq!(site_class(Some("AC2_XX5013_x.pdf")), None);
        assert_eq!(site_class(Some("AC2_SCx_x.pdf")), None);
        assert_eq!(site_class(Some("AC2_SC")), None);
        assert_eq!(site_class(Some("AC2_S")), None);
        assert_eq!(site_class(Some("")), None);
        assert_eq!(site_class(None), None);
    }

    #[test]
    fn a_servitude_is_named_by_its_kind_and_the_monument_or_site() {
        let name = Some("Hôtel de la Préfecture");
        assert_eq!(
            label("ac1", &servitude(Some("Périmètre des abords"), name, None)),
            "Abords de monument historique (Hôtel de la Préfecture)"
        );
        assert_eq!(
            label("ac1", &servitude(Some("Monument historique"), name, None)),
            "Monument historique (Hôtel de la Préfecture)"
        );
        assert_eq!(
            label("ac1", &servitude(None, name, None)),
            "Monument historique (Hôtel de la Préfecture)"
        );
        assert_eq!(
            label("ac1", &servitude(Some("Zone de protection"), None, None)),
            "Monument historique (Zone de protection)"
        );
        assert_eq!(
            label("ac1", &servitude(Some("Périmètre des abords"), None, None)),
            "Abords de monument historique"
        );
        assert_eq!(
            label(
                "ac2",
                &servitude(
                    None,
                    Some("LAC D'ANNECY"),
                    Some("AC2_SI553_19370824_act.pdf")
                )
            ),
            "Site inscrit (LAC D'ANNECY)"
        );
        assert_eq!(
            label(
                "ac2",
                &servitude(None, None, Some("AC2_SC125_19390531_act.pdf"))
            ),
            "Site classé"
        );
        assert_eq!(
            label("ac2", &servitude(None, None, None)),
            "Site classé ou inscrit"
        );
        assert_eq!(
            label(
                "ac4",
                &servitude(Some("Périmètre du SPR"), Some("Annecy"), None)
            ),
            "Site patrimonial remarquable (Annecy)"
        );
    }

    #[test]
    fn the_store_keeps_the_shape_the_kind_the_name_and_the_file_only() {
        let slimmed = slim(servitude(
            Some("Périmètre des abords"),
            Some("Statue de Berthollet"),
            Some("AC1_x_act.pdf"),
        ))
        .unwrap();
        let mut keys: Vec<&str> = slimmed["properties"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["fichier", "nomsuplitt", "typeass"]);
        assert!(slimmed["geometry"]["coordinates"].is_array());
        // A servitude without a shape is no area; blank values are not kept.
        let mut shapeless = servitude(Some("x"), None, None);
        shapeless["geometry"] = Value::Null;
        assert!(slim(shapeless).is_none());
        let mut missing = servitude(Some("x"), None, None);
        missing.as_object_mut().unwrap().remove("geometry");
        assert!(slim(missing).is_none());
        let blank = slim(servitude(Some(" "), Some(""), None)).unwrap();
        assert!(blank["properties"].as_object().unwrap().is_empty());
    }

    #[test]
    fn the_fetch_asks_every_code_once_and_each_layer_gives_monuments() {
        let source = source();
        let fetcher = MapFetcher::default();
        for (layer, file) in LAYERS.iter().zip([
            "gpu-ac1-annecy.json",
            "gpu-ac2-annecy.json",
            "gpu-ac4-annecy.json",
        ]) {
            fetcher.insert(
                &query_url(layer.suptype, &rect()),
                std::fs::read(format!("{DIR}{file}")).unwrap(),
            );
        }
        let scratch = tempfile::tempdir().unwrap();
        let layers = source
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap();
        assert_eq!(layers.iter().map(Vec::len).collect::<Vec<_>>(), [3, 2, 1]);
        assert_eq!(fetcher.log.borrow().len(), 3);
        let names = |layer: &str, features: &[Value]| -> Vec<String> {
            source
                .findings(layer, features)
                .into_iter()
                .map(|f| match f.kind {
                    FindingKind::Monument { kind, link } => {
                        assert!(link.is_none());
                        kind
                    }
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(
            names("monuments-historiques", &layers[0]),
            [
                "Abords de monument historique (Hôtel de la Préfecture)",
                "Monument historique (Statue de Berthollet)",
                "Abords de monument historique (Statue de Berthollet)",
            ]
        );
        assert_eq!(
            names("sites", &layers[1]),
            [
                "Site classé (Canaux du Thiou et du Vassé)",
                "Site inscrit (LAC D'ANNECY)"
            ]
        );
        assert_eq!(
            names("sites-patrimoniaux-remarquables", &layers[2]),
            ["Site patrimonial remarquable (Site patrimonial remarquable d'Annecy)"]
        );
        // An unknown layer and a servitude without a shape give nothing.
        assert!(source.findings("autre", &layers[0]).is_empty());
        let shapeless = vec![json!({"type": "Feature", "properties": {"typeass": "x"}})];
        assert!(source.findings("sites", &shapeless).is_empty());
        assert_eq!(source.country(), Some(Country::Fr));
    }

    #[test]
    fn a_code_that_fails_stops_the_fetch_and_names_the_filter() {
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let error = source()
            .fetch(&fetcher, &rect(), &scratch.path().join("p.part"))
            .unwrap_err();
        assert!(error.to_string().contains("ac1"), "{error}");
    }
}
