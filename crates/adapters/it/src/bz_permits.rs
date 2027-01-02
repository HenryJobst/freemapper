// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of South Tyrol (ADR 0348): the protected areas and natural
//! monuments, the drinking water protection zones, the monuments and archaeological zones and the
//! municipalities of the Autonomous Province of Bozen, all layers of its public WFS (CC0, no key).
//!
//! A box is asked as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`; with `srsName=EPSG:4326`
//! the shapes come back longitude first.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    ProtectedObjectKind, Wording,
};
use freemapper_sources::geojson_page::{property, slim};
use freemapper_sources::layer_source::{Layer, LayerSource, Request, keys};
use geo_types::Rect;
use serde_json::Value;

use crate::kinds::{
    BIOTOPE_BZ, ELEMENT_BZ, LANDSCAPE_BZ, NATURA2000_IT, NATURAL_MONUMENT_BZ, PARK_TN,
};
use crate::tn_permits::add_plot;

/// The credit line of the data of the province (CC0).
pub const CREDIT: &str = "Provincia autonoma di Bolzano - Alto Adige (CC0)";

/// The public WFS of the province.
pub(crate) const WFS: &str = "https://geoservices1.civis.bz.it/geoserver/ows";

/// The request of one layer of the WFS, all its features in the box.
const fn layer_of(type_name: &'static str) -> Request {
    Request::Wfs {
        service: WFS,
        type_name,
        count: None,
    }
}

const NAMED: &[&str] = &["NSO_DESC_DE", "NSO_DESC_IT"];
const TYPED: &[&str] = &["NSO_DESC_DE", "NSO_DESC_IT", "BEZ_D", "BEZ_I"];
const PARCEL: &[&str] = &["PRECAUTION", "KULTIS_NR", "FSPOT_DE", "URL"];

const NATURE: [Layer; 6] = [
    Layer {
        key: "natura",
        requests: &[layer_of("p_bz-TerritorialPlans:LandscapePlan-Natura2000")],
        keep: &["BEZEICHNUNG_D", "BEZEICHNUNG_I", "N2000_CODE"],
        finding: |f| {
            let name = both(f, "BEZEICHNUNG_D", "BEZEICHNUNG_I").map(|name| {
                match property(f, "N2000_CODE") {
                    Some(code) => format!("{name} ({code})"),
                    None => name,
                }
            });
            object(NATURA2000_IT, name)
        },
    },
    Layer {
        key: "parks",
        requests: &[layer_of(
            "p_bz-TerritorialPlans:LandscapePlan-NationalAndNaturalParks",
        )],
        keep: NAMED,
        finding: |f| object(PARK_TN, both(f, "NSO_DESC_DE", "NSO_DESC_IT")),
    },
    Layer {
        key: "biotopes",
        requests: &[layer_of("p_bz-TerritorialPlans:LandscapePlan-Biotopes")],
        keep: NAMED,
        finding: |f| object(BIOTOPE_BZ, both(f, "NSO_DESC_DE", "NSO_DESC_IT")),
    },
    Layer {
        key: "monuments",
        requests: &[
            layer_of("p_bz-TerritorialPlans:LandscapePlan-NaturalMonuments-Polygons"),
            layer_of("p_bz-TerritorialPlans:LandscapePlan-NaturalMonuments-Points"),
        ],
        keep: NAMED,
        finding: |f| object(NATURAL_MONUMENT_BZ, both(f, "NSO_DESC_DE", "NSO_DESC_IT")),
    },
    Layer {
        key: "landscape",
        requests: &[layer_of(
            "p_bz-TerritorialPlans:LandscapePlan-ProtectedAreas",
        )],
        keep: TYPED,
        // Not the ensemble protection and the procedure of the province among the plans.
        finding: |f| {
            let kind = property(f, "BEZ_D")?;
            if kind != "Landschaftsschutzgebiet" && kind != "Landschaftliche Bannzone" {
                return None;
            }
            object(
                LANDSCAPE_BZ,
                both(f, "NSO_DESC_DE", "NSO_DESC_IT").or_else(|| both(f, "BEZ_D", "BEZ_I")),
            )
        },
    },
    Layer {
        key: "elements",
        requests: &[layer_of(
            "p_bz-TerritorialPlans:LandscapePlan-LandscapeProtectedElements-Polygons",
        )],
        keep: TYPED,
        finding: |f| object(ELEMENT_BZ, both(f, "BEZ_D", "BEZ_I")),
    },
];

const WATER: [Layer; 1] = [Layer {
    key: "drinking",
    requests: &[layer_of("p_bz-Hydrology:DrinkingWaterSafeZones")],
    keep: &["NAME_DE", "NAME_IT", "TYPE_DE"],
    finding: |f| {
        Some(FindingKind::WaterProtection {
            name: both(f, "NAME_DE", "NAME_IT"),
            zone: property(f, "TYPE_DE"),
            citation: None,
            authority: None,
        })
    },
}];

const CULTURE: [Layer; 2] = [
    Layer {
        key: "buildings",
        requests: &[layer_of("p_bz-CulturalHeritage:HistoricalMonuments")],
        keep: PARCEL,
        finding: |f| monument(f, "Baudenkmal"),
    },
    Layer {
        key: "archaeology",
        requests: &[layer_of("p_bz-CulturalHeritage:ArchaeologicalSites")],
        keep: PARCEL,
        finding: |f| {
            let kind = match property(f, "PRECAUTION")?.as_str() {
                "V" => "Unterschutzgestellte archäologische Zone",
                "C" => "Archäologische Zone",
                _ => return None,
            };
            monument(f, kind)
        },
    },
];

const UNITS: [Layer; 1] = [Layer {
    key: "municipalities",
    requests: &[layer_of("p_bz-AdministrativeUnits:Municipalities")],
    keep: &["NAME_DE", "NAME_IT"],
    finding: |f| {
        Some(FindingKind::AdminUnit {
            level: AdminUnitLevel::Municipality,
            name: both(f, "NAME_DE", "NAME_IT")?,
            code: String::new(),
        })
    },
}];

/// The sources of South Tyrol.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    let info = |key, label_en, label_de, what_en, what_de| PermitSourceInfo {
        key,
        label: Wording {
            en: label_en,
            de: label_de,
        },
        what: Wording {
            en: what_en,
            de: what_de,
        },
        credit: CREDIT,
        note: None,
        sampled: false,
        gaps: None,
        layers: &[],
        sections: &[],
        offices: None,
    };
    let natur = PermitSourceInfo {
        gaps: Some(Wording {
            en: "ensemble protection, the habitats of protected species and the owners of forest \
                 are not in this source",
            de: "der Ensembleschutz, die Lebensräume geschützter Arten und die Waldeigentümer \
                 stehen nicht in dieser Quelle",
        }),
        layers: &const { keys(&NATURE) },
        sections: &[PermitSection::ProtectedObjects],
        ..info(
            "pab-natur",
            "Province of Bozen (protected areas)",
            "Provinz Bozen (Schutzgebiete)",
            "Natura 2000 sites, natural parks, the national park, biotopes, natural monuments, \
             landscape protection areas and protected landscape elements",
            "Natura-2000-Gebiete, Naturparks, der Nationalpark, Biotope, Naturdenkmäler, \
             Landschaftsschutzgebiete und geschützte Landschaftselemente",
        )
    };
    let water = PermitSourceInfo {
        layers: &const { keys(&WATER) },
        sections: &[PermitSection::WaterProtection],
        ..info(
            "pab-wasser",
            "Province of Bozen (drinking water)",
            "Provinz Bozen (Trinkwasser)",
            "drinking water protection zones",
            "Trinkwasserschutzgebiete",
        )
    };
    let culture = PermitSourceInfo {
        gaps: Some(Wording {
            en: "areas of archaeological risk, where nothing is proven, are left out, and so is \
                 ensemble protection",
            de: "archäologische Risikozonen, in denen nichts nachgewiesen ist, sind ausgelassen, \
                 ebenso der Ensembleschutz",
        }),
        layers: &const { keys(&CULTURE) },
        sections: &[PermitSection::Monuments],
        ..info(
            "pab-kulturgueter",
            "Province of Bozen (cultural property)",
            "Provinz Bozen (Kulturgüter)",
            "listed buildings and archaeological zones",
            "Baudenkmäler und archäologische Zonen",
        )
    };
    let units = PermitSourceInfo {
        layers: &const { keys(&UNITS) },
        sections: &[PermitSection::AdminUnits],
        ..info(
            "pab-gemeinden",
            "Province of Bozen (municipalities)",
            "Provinz Bozen (Gemeinden)",
            "municipalities",
            "Gemeinden",
        )
    };
    let table = |info, layers| LayerSource {
        info,
        country: Country::ItBz,
        layers,
    };
    vec![
        Box::new(table(natur, &NATURE)),
        Box::new(table(water, &WATER)),
        Box::new(Parcels(table(culture, &CULTURE))),
        Box::new(table(units, &UNITS)),
    ]
}

/// The parcels of one thing of the register, or of one named site, as one: the province has a
/// record for each parcel, and the notes count monuments. The areas where archaeology is only
/// possible (`R`) are not listed, and neither is a protected zone (`V`) of a thing in `buildings`,
/// the numbers of the listed monuments: nearly every monument has its plot in that layer too.
fn joined(layer: &str, features: Vec<Value>, buildings: &HashSet<String>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashMap<[Option<String>; 3], usize> = HashMap::new();
    for feature in features {
        let precaution = property(&feature, "PRECAUTION");
        if precaution.as_deref() == Some("R") {
            continue;
        }
        let code = property(&feature, "KULTIS_NR");
        if layer == "archaeology"
            && precaution.as_deref() == Some("V")
            && code.as_ref().is_some_and(|code| buildings.contains(code))
        {
            continue;
        }
        let site = property(&feature, "FSPOT_DE").filter(|_| code.is_none());
        let key = [precaution, code, site];
        let Some(kept) = slim(feature, &["PRECAUTION", "URL"]) else {
            continue;
        };
        if layer == "buildings" && key[1].is_none() {
            out.push(kept);
        } else if let Some(&first) = seen.get(&key) {
            add_plot(&mut out[first], &kept);
        } else {
            seen.insert(key, out.len());
            out.push(kept);
        }
    }
    out
}

/// The cultural property: the table, with the parcels of a thing joined.
struct Parcels(LayerSource);

impl PermitSource for Parcels {
    fn info(&self) -> &PermitSourceInfo {
        self.0.info()
    }

    fn country(&self) -> Option<Country> {
        self.0.country()
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let layers = self.0.fetch(fetcher, bbox, part)?;
        let buildings: HashSet<String> = self
            .info()
            .layers
            .iter()
            .zip(&layers)
            .filter(|(layer, _)| **layer == "buildings")
            .flat_map(|(_, features)| features)
            .filter_map(|feature| property(feature, "KULTIS_NR"))
            .collect();
        Ok(self
            .info()
            .layers
            .iter()
            .zip(layers)
            .map(|(layer, features)| joined(layer, features, &buildings))
            .collect())
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        self.0.findings(layer, features)
    }
}

fn object(kind: ProtectedObjectKind, name: Option<String>) -> Option<FindingKind> {
    Some(FindingKind::ProtectedObject {
        kind,
        name,
        citation: None,
    })
}

fn monument(feature: &Value, kind: &str) -> Option<FindingKind> {
    Some(FindingKind::Monument {
        kind: kind.to_string(),
        link: property(feature, "URL"),
    })
}

/// The German and the Italian name, once when they are the same.
fn both(feature: &Value, german: &str, italian: &str) -> Option<String> {
    let german = property(feature, german);
    let italian = property(feature, italian);
    match (german, italian) {
        (Some(de), Some(it)) if de != it => Some(format!("{de} / {it}")),
        (de, it) => de.or(it),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use freemapper_adapter_api::info::Country;
    use freemapper_adapter_api::permits::{AdminUnitLevel, FindingKind, PermitFinding, plain_key};
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::{Rect, coord};
    use serde_json::{Value, json};

    use super::*;

    /// A box around Klausen.
    fn rect() -> Rect<f64> {
        Rect::new(coord! { x: 11.55, y: 46.62 }, coord! { x: 11.59, y: 46.66 })
    }

    fn square() -> Value {
        json!({"type": "Polygon", "coordinates":
            [[[11.56, 46.63], [11.57, 46.63], [11.57, 46.64], [11.56, 46.63]]]})
    }

    /// The URL of the layer `name` (`Topic:Layer`) for [`rect`].
    fn url(name: &str) -> String {
        format!(
            "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=p_bz-{name}\
             &outputFormat=application/json&srsName=EPSG:4326\
             &startIndex=0\
             &bbox=46.620000,11.550000,46.660000,11.590000,urn:ogc:def:crs:EPSG::4326"
        )
    }

    /// The findings of each layer of the source `key`, where each of `layers` answers with the
    /// features of these properties and every other layer with none.
    fn findings(key: &str, layers: &[(&str, &[Value])]) -> Vec<Vec<PermitFinding>> {
        let fetcher = MapFetcher::default();
        for name in [
            "TerritorialPlans:LandscapePlan-Natura2000",
            "TerritorialPlans:LandscapePlan-NationalAndNaturalParks",
            "TerritorialPlans:LandscapePlan-Biotopes",
            "TerritorialPlans:LandscapePlan-NaturalMonuments-Polygons",
            "TerritorialPlans:LandscapePlan-NaturalMonuments-Points",
            "TerritorialPlans:LandscapePlan-ProtectedAreas",
            "TerritorialPlans:LandscapePlan-LandscapeProtectedElements-Polygons",
            "Hydrology:DrinkingWaterSafeZones",
            "CulturalHeritage:HistoricalMonuments",
            "CulturalHeritage:ArchaeologicalSites",
            "AdministrativeUnits:Municipalities",
        ] {
            let features: Vec<Value> = layers
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, properties)| {
                    properties
                        .iter()
                        .map(|p| json!({"type": "Feature", "geometry": square(), "properties": p}))
                        .collect()
                })
                .unwrap_or_default();
            let page = json!({"type": "FeatureCollection", "features": features});
            fetcher.insert(&url(name), serde_json::to_vec(&page).unwrap());
        }
        let source = sources().into_iter().find(|s| s.info().key == key).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let part: &Path = &dir.path().join("part");
        let stored = source.fetch(&fetcher, &rect(), part).unwrap();
        source
            .info()
            .layers
            .iter()
            .zip(&stored)
            .map(|(layer, features)| source.findings(layer, features))
            .collect()
    }

    fn objects(found: &[PermitFinding]) -> Vec<(&str, String)> {
        use freemapper_adapter_api::permits::ProtectedObjectKind::Regional;
        found
            .iter()
            .map(|f| match &f.kind {
                FindingKind::ProtectedObject {
                    kind: Regional(kind),
                    name,
                    ..
                } => (kind.name, name.clone().unwrap_or_default()),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn monuments(found: &[PermitFinding]) -> Vec<&str> {
        found
            .iter()
            .map(|f| match &f.kind {
                FindingKind::Monument { kind, .. } => kind.as_str(),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn four_sources_of_south_tyrol_with_plain_keys_and_cc0() {
        let sources = sources();
        let keys: Vec<_> = sources.iter().map(|s| s.info().key).collect();
        assert_eq!(
            keys,
            [
                "pab-natur",
                "pab-wasser",
                "pab-kulturgueter",
                "pab-gemeinden"
            ]
        );
        for source in &sources {
            let info = source.info();
            assert!(info.layers.iter().all(|l| plain_key(l)), "{}", info.key);
            assert!(info.credit.contains("CC0"), "{}", info.key);
            assert_eq!(source.country(), Some(Country::ItBz));
        }
    }

    #[test]
    fn protected_things_have_their_kind_and_both_names() {
        let found = findings(
            "pab-natur",
            &[
                (
                    "TerritorialPlans:LandscapePlan-Natura2000",
                    &[
                        json!({"BEZEICHNUNG_D": "Schlern", "BEZEICHNUNG_I": "Sciliar",
                             "N2000_CODE": "IT3110001"}),
                    ],
                ),
                (
                    "TerritorialPlans:LandscapePlan-NationalAndNaturalParks",
                    &[json!({"NSO_DESC_DE": "Puez-Geisler", "NSO_DESC_IT": "Puez-Odle"})],
                ),
                (
                    "TerritorialPlans:LandscapePlan-Biotopes",
                    &[json!({"NSO_DESC_DE": "Prader Sand", "NSO_DESC_IT": "Prader Sand"})],
                ),
                (
                    "TerritorialPlans:LandscapePlan-NaturalMonuments-Polygons",
                    &[json!({"NSO_DESC_DE": "Rötkees"})],
                ),
                (
                    "TerritorialPlans:LandscapePlan-NaturalMonuments-Points",
                    &[json!({"NSO_DESC_DE": "1 Kastanienbaum"})],
                ),
                (
                    "TerritorialPlans:LandscapePlan-ProtectedAreas",
                    &[
                        json!({"BEZ_D": "Landschaftliche Bannzone"}),
                        json!({"BEZ_D": "Landschaftsschutzgebiet"}),
                        json!({"BEZ_D": "Gebiet mit Ensembleschutz"}),
                        json!({"BEZ_D": "Landschaftsschutzermächtigung durch die Landesverwaltung"}),
                    ],
                ),
                (
                    "TerritorialPlans:LandscapePlan-LandscapeProtectedElements-Polygons",
                    &[json!({"BEZ_D": "Feuchtgebiet", "BEZ_I": "Zona umida"})],
                ),
            ],
        );
        let all: Vec<_> = found.iter().flat_map(|layer| objects(layer)).collect();
        let expected = [
            ("natura2000-it", "Schlern / Sciliar (IT3110001)"),
            ("park-tn", "Puez-Geisler / Puez-Odle"),
            ("biotope-bz", "Prader Sand"),
            ("natural-monument-bz", "Rötkees"),
            ("natural-monument-bz", "1 Kastanienbaum"),
            ("landscape-bz", "Landschaftliche Bannzone"),
            ("landscape-bz", "Landschaftsschutzgebiet"),
            ("element-bz", "Feuchtgebiet / Zona umida"),
        ]
        .map(|(k, n)| (k, n.to_string()));
        assert_eq!(all, expected);
    }

    #[test]
    fn a_water_zone_is_named_with_its_zone() {
        let found = findings(
            "pab-wasser",
            &[(
                "Hydrology:DrinkingWaterSafeZones",
                &[json!({"NAME_DE": "Zone II Säbenquelle", "TYPE_DE": "Zone II"})],
            )],
        );
        match &found[0][0].kind {
            FindingKind::WaterProtection { name, zone, .. } => {
                assert_eq!(name.as_deref(), Some("Zone II Säbenquelle"));
                assert_eq!(zone.as_deref(), Some("Zone II"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn parcels_count_once_and_risk_zones_not_at_all() {
        let site = json!({"PRECAUTION": "C", "FSPOT_DE": "Säben"});
        let listed = json!({"PRECAUTION": "V", "KULTIS_NR": "15430", "FSPOT_DE": "Säben"});
        let risk = json!({"PRECAUTION": "R", "FSPOT_DE": "---"});
        let building = json!({"KULTIS_NR": "50103", "URL": "http://example.org/50103"});
        // The plot of the building as a protected zone, as the service has it for nearly every
        // monument: the same thing of the register, not a second one.
        let plot = json!({"PRECAUTION": "V", "KULTIS_NR": "50103", "FSPOT_DE": "St. Sebastian"});
        let found = findings(
            "pab-kulturgueter",
            &[
                (
                    "CulturalHeritage:HistoricalMonuments",
                    &[building.clone(), building],
                ),
                (
                    "CulturalHeritage:ArchaeologicalSites",
                    &[site.clone(), site, listed.clone(), listed, plot, risk],
                ),
            ],
        );
        assert_eq!(monuments(&found[0]), ["Baudenkmal"]);
        assert_eq!(
            monuments(&found[1]),
            [
                "Archäologische Zone",
                "Unterschutzgestellte archäologische Zone"
            ]
        );
        match &found[0][0].kind {
            FindingKind::Monument { link, .. } => {
                assert_eq!(link.as_deref(), Some("http://example.org/50103"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_municipality_has_both_names() {
        let found = findings(
            "pab-gemeinden",
            &[(
                "AdministrativeUnits:Municipalities",
                &[json!({"NAME_DE": "Klausen", "NAME_IT": "Chiusa"})],
            )],
        );
        match &found[0][0].kind {
            FindingKind::AdminUnit { level, name, code } => {
                assert_eq!(*level, AdminUnitLevel::Municipality);
                assert_eq!((name.as_str(), code.as_str()), ("Klausen / Chiusa", ""));
            }
            other => panic!("{other:?}"),
        }
    }
}
