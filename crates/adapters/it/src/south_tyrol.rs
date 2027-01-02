// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `southtyrol`: the autonomous province Bozen. The outline is its boundary in
//! OpenStreetMap (relation 47046), simplified and embedded as GeoJSON in WGS 84. A map lies in
//! UTM zone 32, the projection the province uses. Terrain and surface model (CC0) and orthophoto
//! (CC BY 4.0) come from the province; buildings, land use, streets and paths from OpenStreetMap.

use freemapper_sources::shell::{self, RegionFacts, RegionShell};
use std::collections::BTreeMap;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::endpoints::{Endpoint, EndpointKind};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::hints::HintRules;
use freemapper_adapter_api::info::{Country, Coverage, Declared, Names, RegionInfo};
use freemapper_adapter_api::permits::PermitSource;
use freemapper_adapter_api::policy::UrlPolicy;
use freemapper_adapter_api::rasters::RasterBackend;
use freemapper_adapter_api::records::EstimateItem;
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{Crs, LatLon};
use geo_types::MultiPolygon;

use crate::bz_rasters::{PROVIDER, PabRasters};

/// The id of the adapter.
pub const SOUTH_TYROL: &str = "southtyrol";

/// The hosts of the data: the WCS, the WMS and the WFS of the permit notes.
pub const HOSTS: [&str; 3] = [
    "geoservices9.civis.bz.it",
    "geoservices.buergernetz.bz.it",
    "geoservices1.civis.bz.it",
];

/// The credit of the data.
pub const CREDIT: &str = "© Provincia autonoma di Bolzano - Alto Adige (CC0, CC BY 4.0)";

/// The outline of the province with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/south-tyrol.geojson");

/// The province South Tyrol.
pub struct SouthTyrol {
    shell: RegionShell,
    rasters: PabRasters,
    permits: Vec<Box<dyn PermitSource>>,
}

impl SouthTyrol {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        Self {
            shell: RegionShell::from_outline(
                RegionFacts {
                    id: SOUTH_TYROL,
                    provider: PROVIDER,
                    names: Names::new("South Tyrol")
                        .with("de", "Südtirol")
                        .with("pl", "Tyrol Południowy")
                        .with("cs", "Jižní Tyrolsko")
                        .with("fr", "Tyrol du Sud")
                        .with("it", "Alto Adige"),
                    crs: Crs::Utm32,
                    country: Country::It,
                    cadastre_label: "OpenStreetMap",
                    // The rasters; buildings, land use and streets come from OSM (ADR 0338).
                    coverage: Coverage::Rasters,
                    object_id_prefix: None,
                    credit_short: Some("© Provincia autonoma di Bolzano"),
                    preview: None,
                    osm_prefix: "it_",
                    revision: 2,
                    verified: (2027, 1, 2),
                },
                OUTLINE,
                &HOSTS,
                allowed,
            ),
            rasters: PabRasters::new(),
            permits: crate::bz_permits::sources(),
        }
    }
}

/// What the adapter asks, for the service check.
const ENDPOINTS: [Endpoint; 3] = [
    Endpoint {
        name: "permits",
        url: crate::bz_permits::WFS,
        kind: EndpointKind::Wfs,
    },
    Endpoint {
        name: "terrain",
        url: crate::bz_rasters::WCS,
        kind: EndpointKind::Wcs,
    },
    Endpoint {
        name: "orthophoto",
        url: crate::bz_rasters::WMS,
        kind: EndpointKind::Wms,
    },
];

impl RegionAdapter for SouthTyrol {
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

    fn crs_for(&self, _centre: LatLon) -> Crs {
        Crs::Utm32
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        None
    }

    /// Buildings come from OpenStreetMap, as in the other regions of Italy (ADR 0338).
    fn buildings_from_osm(&self) -> bool {
        true
    }

    /// One line when the project holds data of the region, with the newest day of a download.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        let rasters = used.rasters_from(PROVIDER).then(|| {
            [
                used.terrain.map(|r| r.fetched),
                used.orthophoto.map(|r| r.fetched),
            ]
        });
        rasters
            .into_iter()
            .flatten()
            .flatten()
            .max()
            .map(|day| CreditLine::new(format!("{CREDIT}, {day}")))
            .into_iter()
            .collect()
    }

    /// The rasters of the region. The engine puts the fetcher behind the policy of the adapter
    /// before it asks (ADR 0322).
    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The hints of the permit notes: the laws of this province (ADR 0348).
    fn hint_rules(&self) -> Option<HintRules> {
        Some(crate::hints::RULES_BZ)
    }

    /// The protected areas and objects, the water protection zones, the cultural property and
    /// the municipalities of the province (ADR 0348).
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// Adds the adapter of South Tyrol to `registry`, with the hosts a person allowed for it, by adapter
/// id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    shell::register_with_hosts(registry, SOUTH_TYROL, extra, SouthTyrol::new)
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::records::AdapterId;
    use freemapper_georef::crs::BoundingBox;
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_province_and_not_its_neighbours() {
        let province = SouthTyrol::new(&[]);
        for (name, lat, lon) in [
            ("Bozen", 46.50, 11.35),
            ("Meran", 46.67, 11.16),
            ("Brixen", 46.715, 11.657),
            ("Sterzing", 46.90, 11.43),
            ("Innichen", 46.73, 12.28),
        ] {
            assert!(province.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Trento", 46.07, 11.12),
            ("Innsbruck", 47.27, 11.39),
            ("Cortina", 46.54, 12.14),
            ("Bormio", 46.47, 10.37),
        ] {
            assert!(!province.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_32_and_reads_the_extract_of_the_north_east() {
        let region = SouthTyrol::new(&[]);
        assert_eq!(
            region.crs_for(LatLon {
                lat: 44.06,
                lon: 12.57
            }),
            Crs::Utm32
        );
        let osm = &region.info().osm;
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/italy/nord-est/nord-est-latest.osm.pbf"
        );
        assert_eq!(osm[0].prefix, "it_");
        assert!(region.buildings_from_osm());
        assert!(region.alkis().is_none());
    }

    #[test]
    fn requests_go_to_the_hosts_of_the_province_and_allowed_hosts_only() {
        let province = SouthTyrol::new(&[]);
        let policy = province.policy().unwrap();
        for host in HOSTS {
            assert!(policy.check_url(&format!("https://{host}/x")).is_ok());
        }
        for url in [
            "https://example.org/x",
            "http://geoservices.buergernetz.bz.it/x",
            "https://geocatalogo.retecivica.bz.it/x",
        ] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
        let wider = SouthTyrol::new(&["geocatalogo.retecivica.bz.it".to_string()]);
        assert!(
            wider
                .policy()
                .unwrap()
                .check_url("https://geocatalogo.retecivica.bz.it/x")
                .is_ok()
        );
    }

    #[test]
    fn it_registers_once_as_a_region_of_italy() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let region = SouthTyrol::new(&[]);
        assert_eq!(region.info().id.as_str(), "southtyrol");
        assert_eq!(region.info().country, Country::It);
        assert_eq!(region.declared().unwrap().hosts, HOSTS);
        assert_eq!(region.rasters().unwrap().provider().id.as_str(), "pab");
    }

    #[test]
    fn the_credit_names_the_region_and_the_newest_day() {
        use freemapper_adapter_api::records::WcsRecord;
        let region = SouthTyrol::new(&[]);
        assert!(region.attribution(&UsedSources::default()).is_empty());
        let terrain = WcsRecord {
            source: None,
            fetched: chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap(),
            bbox: [0.0; 4],
            date: None,
        };
        let used = UsedSources {
            raster_provider: Some(AdapterId::built_in(PROVIDER)),
            terrain: Some(&terrain),
            ..UsedSources::default()
        };
        let lines: Vec<_> = region
            .attribution(&used)
            .into_iter()
            .map(|l| l.text)
            .collect();
        assert_eq!(lines, [format!("{CREDIT}, 2026-12-26")]);
    }

    #[test]
    fn the_estimate_names_the_three_rasters_and_the_fetch_needs_the_terrain() {
        use crate::testing::{TestProject, with_env};
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::testing::MapFetcher;
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let bbox = BoundingBox {
            min_e: 664_000.0,
            min_n: 5_103_000.0,
            max_e: 664_100.0,
            max_n: 5_103_100.0,
        };
        let area = EstimateArea {
            region_bbox: RegionBox::utm33(bbox),
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap(),
        };
        let region = SouthTyrol::new(&[]);
        assert_eq!(
            region.estimate(&area, &EstimateEnv { cache: &cache }).len(),
            3
        );
        let mut project = TestProject {
            dir: dir.path().to_path_buf(),
            ..TestProject::default()
        };
        let fetcher = MapFetcher::default();
        let backend = region.rasters().expect("a raster backend");
        assert!(with_env(&fetcher, |env| backend.fetch(env, &mut project, &bbox)).is_err());
    }
}
