// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `cesko`: Czechia as one region. Its boundary is the state border of OpenStreetMap
//! (relation 51684, ODbL, simplified to about 40 m); its one OSM extract is the clipping polygon
//! of Geofabrik for the Czech Republic, which reaches past the border and only chooses the
//! extract. Both are embedded as GeoJSON in WGS 84 and projected to EPSG:25833 once on first use.
//! It gives the rasters of ČÚZK (terrain model, surface model and orthophoto,
//! [`crate::rasters::CuzkRasters`]) and the cadastre ([`crate::cadastre`]: the buildings of RÚIAN and
//! the land use of ZABAGED), and the sources of the permit notes ([`crate::permits`], ADR 0201).
//! The adapter asks the host of the ČÚZK services and those of the AOPK and the NPÚ ([`HOSTS`]).

use freemapper_sources::boundary::projected_text;
use freemapper_sources::shell::{self, RegionFacts, RegionShell};
use std::collections::BTreeMap;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::endpoints::{Endpoint, EndpointKind};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::hints::HintRules;
use freemapper_adapter_api::info::{Country, Coverage, Declared, Names, PreviewInfo, RegionInfo};
use freemapper_adapter_api::permits::PermitSource;
use freemapper_adapter_api::permits::{AdminCodeLabel, AdminUnitLevel};
use freemapper_adapter_api::policy::UrlPolicy;
use freemapper_adapter_api::rasters::RasterBackend;
use freemapper_adapter_api::records::EstimateItem;
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{Crs, LatLon};
use geo_types::MultiPolygon;

use crate::cadastre::CzCadastre;
use crate::permits::{AOPK_HOST, NPU_HOST};
use crate::rasters::{CuzkRasters, HOST, PROVIDER};

/// The id of the adapter.
pub const CESKO: &str = "cesko";

/// The credit line of the data of ČÚZK (terrain model, surface model, orthophoto), and the text
/// of the WMS the area page shows. The licence is CC BY 4.0 (open data of ČÚZK since 1 July 2023).
pub const CREDIT: &str = "© ČÚZK (CC BY 4.0)";

/// The hosts the adapter asks besides what a person allowed: the image services, the orthophoto
/// and the vector services of ČÚZK. The OSM extract comes through the core
/// hosts, and the area page asks the WMS of the same host itself, in the browser.
pub const HOSTS: [&str; 3] = [HOST, AOPK_HOST, NPU_HOST];

/// The state border of Czechia (OSM relation 51684), WGS 84.
const CZECHIA_BOUNDARY: &str = include_str!("../data/czechia.geojson");

/// The clipping polygon of the Geofabrik extract of the Czech Republic, WGS 84.
const EXTRACT_BOUNDARY: &str = include_str!("../data/extract.geojson");

/// The extract of Geofabrik: the path without `-latest.osm.pbf`, and its size in MB at the time
/// of writing (checked 26 November 2026).
const EXTRACT: (&str, f64) = ("europe/czech-republic/czech-republic", 910.0);

/// Czechia as one region.
pub struct Cesko {
    shell: RegionShell,
    rasters: CuzkRasters,
    cadastre: CzCadastre,
    permits: Vec<Box<dyn PermitSource>>,
    extract: MultiPolygon<f64>,
}

impl Cesko {
    /// The adapter, held to the host of ČÚZK ([`HOSTS`]) and to `allowed`, the hosts a person
    /// allowed for it (`freemapper adapters allow-host cesko <host>`). The OSM extract comes
    /// from the engine, which asks Geofabrik itself.
    pub fn new(allowed: &[String]) -> Self {
        Self {
            shell: RegionShell::new(
                RegionFacts {
                    id: CESKO,
                    // The rasters are those of ČÚZK ([`CuzkRasters`]).
                    provider: PROVIDER,
                    names: Names::new("Czechia")
                        .with("de", "Tschechien")
                        .with("pl", "Czechy")
                        .with("cs", "Česko"),
                    // Czechia lies between 12° and 19° E; one zone serves it (the east is past the
                    // border of zone 33 by less than a degree, where the scale is still 1:1.0004).
                    crs: Crs::Utm33,
                    country: Country::Cz,
                    cadastre_label: "RÚIAN",
                    // The rasters and the cadastre of ČÚZK: RÚIAN and ZABAGED (ADR 0197).
                    coverage: Coverage::Full,
                    object_id_prefix: None,
                    credit_short: None,
                    // The orthophoto the browser shows on the area page (ČÚZK, open data).
                    preview: Some(PreviewInfo {
                        wms: crate::rasters::WMS.url.to_string(),
                        layer: crate::rasters::WMS.layer.to_string(),
                        format: "image/jpeg".into(),
                        params: Vec::new(),
                        attribution: CREDIT.into(),
                        agency: "ČÚZK".into(),
                    }),
                    osm_prefix: "czechia_",
                    revision: 2,
                    verified: (2026, 11, 26),
                },
                projected_text(CZECHIA_BOUNDARY),
                (EXTRACT.0, "Czechia", EXTRACT.1),
                &HOSTS,
                allowed,
            ),
            rasters: CuzkRasters::new(),
            cadastre: CzCadastre,
            permits: crate::permits::sources(),
            extract: projected_text(EXTRACT_BOUNDARY),
        }
    }
}

/// What the adapter asks, for the service check.
const ENDPOINTS: [Endpoint; 9] = [
    Endpoint {
        name: "buildings",
        url: crate::cadastre::RUIAN,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "topography",
        url: crate::cadastre::ZABAGED,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "permits.protection",
        url: crate::permits::AOPK_PROTECTION,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "permits.natura2000",
        url: crate::permits::AOPK_NATURA,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "permits.trees",
        url: crate::permits::AOPK_TREES,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "permits.heritage",
        url: crate::permits::NPU_SITES,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "terrain",
        url: crate::rasters::DMR5G,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "surface",
        url: crate::rasters::DMP1G,
        kind: EndpointKind::Api,
    },
    Endpoint {
        name: "orthophoto",
        url: "https://ags.cuzk.gov.cz/arcgis1/services/ORTOFOTO/MapServer/WMSServer",
        kind: EndpointKind::Wms,
    },
];

impl RegionAdapter for Cesko {
    fn info(&self) -> &RegionInfo {
        &self.shell.info
    }

    fn declared(&self) -> Option<&Declared> {
        Some(&self.shell.declared)
    }

    fn endpoints(&self) -> &[Endpoint] {
        &ENDPOINTS
    }

    fn policy(&self) -> Option<&UrlPolicy> {
        Some(&self.shell.policy)
    }

    fn boundary(&self) -> &MultiPolygon<f64> {
        &self.shell.boundary
    }

    fn extract_boundary(&self, index: usize) -> Option<&MultiPolygon<f64>> {
        (index == 0).then_some(&self.extract)
    }

    /// The credit of ČÚZK for a project whose rasters came from it and holds a terrain model or
    /// an orthophoto, or that has buildings or land use of the cadastre (the same office and the
    /// same credit line).
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        let holds = used.terrain.is_some() || used.orthophoto.is_some();
        let cadastre = used.alkis_fetches(CESKO).next().is_some();
        if (used.rasters_from(PROVIDER) && holds) || cadastre {
            vec![CreditLine::new(CREDIT)]
        } else {
            Vec::new()
        }
    }

    /// The buildings of RÚIAN and the land use of ZABAGED ([`crate::cadastre`]).
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cadastre)
    }

    /// The protected areas of the AOPK, the administrative units of RÚIAN and the monuments of
    /// the NPÚ (ADR 0201).
    fn admin_code_label(&self, _level: AdminUnitLevel) -> AdminCodeLabel {
        AdminCodeLabel {
            message: "permits-admin-unit-code-ruian",
            prefix: "",
        }
    }

    fn hint_rules(&self) -> Option<HintRules> {
        Some(crate::hints::RULES)
    }

    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The estimate of [`CuzkRasters`]: the engine adds the item of the cadastre itself.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }

    fn crs_for(&self, _centre: LatLon) -> Crs {
        Crs::Utm33
    }
}

/// Adds the adapter of Czechia to `registry`, with the hosts a person allowed for it, by adapter
/// id (as the states take them).
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    shell::register_with_hosts(registry, CESKO, extra, Cesko::new)
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::credit::AlkisUse;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::records::AdapterId;
    use freemapper_adapter_api::records::WcsRecord;
    use freemapper_georef::crs::BoundingBox;
    use geo::Contains;
    use geo_types::Point;

    fn utm(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_border_holds_czech_places_and_leaves_the_neighbours_out() {
        let cesko = Cesko::new(&[]);
        let inside = [
            ("Praha", 50.087, 14.421),
            ("Brno", 49.195, 16.608),
            ("Ostrava", 49.835, 18.292),
            ("Cheb", 50.080, 12.374),
        ];
        for (name, lat, lon) in inside {
            assert!(cesko.boundary().contains(&utm(lat, lon)), "{name}");
        }
        let outside = [
            ("Dresden", 51.050, 13.738),
            ("Wien", 48.208, 16.373),
            ("Wrocław", 51.108, 17.039),
            ("Bratislava", 48.149, 17.107),
        ];
        for (name, lat, lon) in outside {
            assert!(!cesko.boundary().contains(&utm(lat, lon)), "{name}");
        }
    }

    #[test]
    fn the_extract_reaches_past_the_border() {
        let cesko = Cesko::new(&[]);
        let extract = cesko.extract_boundary(0).expect("one extract");
        assert!(extract.contains(&utm(50.087, 14.421)));
        assert!(cesko.extract_boundary(1).is_none());
        assert_eq!(cesko.info().osm.len(), 1);
        assert_eq!(
            cesko.info().osm[0].url(),
            "https://download.geofabrik.de/europe/czech-republic/czech-republic-latest.osm.pbf"
        );
    }

    #[test]
    fn the_region_is_named_in_four_languages() {
        let names = Cesko::new(&[]).info().names.clone();
        assert_eq!(names.in_lang("en"), "Czechia");
        assert_eq!(names.in_lang("de"), "Tschechien");
        assert_eq!(names.in_lang("cs"), "Česko");
        assert_eq!(names.in_lang("pl"), "Czechy");
    }

    #[test]
    fn the_adapter_asks_the_hosts_of_cuzk_aopk_and_npu_and_those_a_person_allowed() {
        let plain = Cesko::new(&[]);
        assert_eq!(
            plain.declared().unwrap().hosts,
            ["ags.cuzk.gov.cz", "gis.nature.cz", "geoportal.npu.cz"]
        );
        assert_eq!(plain.declared().unwrap().revision, 2);
        for url in [
            "https://gis.nature.cz/arcgis/rest/services",
            "https://geoportal.npu.cz/arcgis/rest/services",
        ] {
            assert!(plain.policy().unwrap().check_url(url).is_ok(), "{url}");
        }
        assert!(
            plain
                .policy()
                .unwrap()
                .check_url("https://example.org/x")
                .is_err()
        );
        // The adapter brings the three sources of the permit notes.
        let keys: Vec<_> = plain
            .permit_sources()
            .iter()
            .map(|s| s.info().key)
            .collect();
        assert_eq!(keys, ["aopk", "ruian-hranice", "npu-pamatky"]);
        let wider = Cesko::new(&["atom.cuzk.gov.cz".to_string()]);
        let policy = wider.policy().unwrap();
        assert!(policy.check_url("https://atom.cuzk.gov.cz/x").is_ok());
        assert!(
            plain
                .policy()
                .unwrap()
                .check_url("https://atom.cuzk.gov.cz/x")
                .is_err()
        );
    }

    #[test]
    fn the_credit_names_cuzk_and_its_licence_where_its_rasters_are_used() {
        assert!(CREDIT.contains("ČÚZK") && CREDIT.contains("CC BY 4.0"));
    }

    /// The adapter gives the estimate of its rasters: the three downloads of ČÚZK.
    #[test]
    fn the_adapter_gives_the_estimate_of_its_rasters() {
        let cesko = Cesko::new(&[]);
        let bbox = BoundingBox {
            min_e: 458_000.0,
            min_n: 5_548_000.0,
            max_e: 459_000.0,
            max_n: 5_549_000.0,
        };
        let cache = CacheDir::new(std::env::temp_dir().join("freemapper-cz-adapter-estimate"));
        let items = cesko.estimate(
            &EstimateArea {
                region_bbox: RegionBox::utm33(bbox),
                map_bbox: bbox,
                today: NaiveDate::from_ymd_opt(2026, 11, 26).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 3, "{items:?}");
    }

    fn record_day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 26).unwrap()
    }

    fn credit_of(used: &UsedSources<'_>) -> Vec<CreditLine> {
        Cesko::new(&[]).attribution(used)
    }

    #[test]
    fn the_credit_comes_with_the_rasters_or_the_cadastre_of_cuzk_alone() {
        let terrain = WcsRecord {
            source: None,
            fetched: record_day(),
            bbox: [0.0; 4],
            date: None,
        };
        let cuzk = || Some(AdapterId::built_in(PROVIDER));
        let credited = vec![CreditLine::new(CREDIT)];
        // Rasters of ČÚZK that the project holds.
        let with_rasters = UsedSources {
            raster_provider: cuzk(),
            terrain: Some(&terrain),
            ..UsedSources::default()
        };
        assert_eq!(credit_of(&with_rasters), credited);
        // The provider alone, with nothing stored from it.
        let nothing_stored = UsedSources {
            raster_provider: cuzk(),
            ..UsedSources::default()
        };
        assert!(credit_of(&nothing_stored).is_empty());
        // Rasters stored, but of another provider.
        let foreign = UsedSources {
            raster_provider: Some(AdapterId::built_in("gugik")),
            terrain: Some(&terrain),
            ..UsedSources::default()
        };
        assert!(credit_of(&foreign).is_empty());
        // The cadastre of the region without rasters of ČÚZK.
        let cadastre = UsedSources {
            alkis: vec![AlkisUse {
                regions: vec![AdapterId::built_in(CESKO)],
                fetched: record_day(),
            }],
            ..UsedSources::default()
        };
        assert_eq!(credit_of(&cadastre), credited);
        assert!(credit_of(&UsedSources::default()).is_empty());
    }

    #[test]
    fn the_adapter_offers_its_cadastre_and_its_rasters() {
        let cesko = Cesko::new(&[]);
        assert!(cesko.alkis().is_some());
        assert!(cesko.rasters().is_some());
    }

    #[test]
    fn the_adapter_is_added_to_a_registry_once() {
        let mut registry = Registry::new();
        register(&mut registry).unwrap();
        assert!(registry.get(CESKO).is_some());
        assert!(register(&mut registry).is_err());
        let mut wider = Registry::new();
        let extra = BTreeMap::from([(CESKO.to_string(), vec!["atom.cuzk.gov.cz".to_string()])]);
        register_with_hosts(&mut wider, &extra).unwrap();
        assert!(wider.get(CESKO).is_some());
    }
}
