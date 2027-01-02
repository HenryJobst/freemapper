// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `trentino`: the autonomous province. The outline is its boundary in
//! OpenStreetMap (relation 45756), simplified and embedded as GeoJSON in WGS 84. A map lies in
//! UTM zone 32, the projection the province uses. Terrain, surface and orthophoto come from the
//! province (CC BY 4.0); buildings, land use, streets and paths from OpenStreetMap.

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
use freemapper_adapter_api::pointcloud::PointCloudBackend;
use freemapper_adapter_api::policy::UrlPolicy;
use freemapper_adapter_api::rasters::RasterBackend;
use freemapper_adapter_api::records::EstimateItem;
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{Crs, LatLon};
use geo_types::MultiPolygon;

use crate::tn_cloud::PatClouds;
use crate::tn_rasters::{PROVIDER, PatRasters};

/// The id of the adapter.
pub const TRENTINO: &str = "trentino";

/// The hosts of the data: the files and the WMS.
pub const HOSTS: [&str; 2] = ["siatservices.provincia.tn.it", "siat.provincia.tn.it"];

/// The credit of the data.
pub const CREDIT: &str = "© Provincia autonoma di Trento (CC BY 4.0)";

/// The outline of the province with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/trentino.geojson");

/// The province Trentino.
pub struct Trentino {
    shell: RegionShell,
    rasters: PatRasters,
    clouds: PatClouds,
    permits: Vec<Box<dyn PermitSource>>,
}

impl Trentino {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        Self {
            shell: RegionShell::from_outline(
                RegionFacts {
                    id: TRENTINO,
                    provider: PROVIDER,
                    names: Names::new("Trentino")
                        .with("de", "Trentino")
                        .with("pl", "Trydent")
                        .with("cs", "Trentino")
                        .with("fr", "Trentin")
                        .with("it", "Trentino"),
                    crs: Crs::Utm32,
                    country: Country::It,
                    cadastre_label: "OpenStreetMap",
                    // The rasters; buildings, land use and streets come from OSM (ADR 0326).
                    coverage: Coverage::Rasters,
                    object_id_prefix: None,
                    credit_short: Some("© Provincia autonoma di Trento"),
                    preview: None,
                    osm_prefix: "it_",
                    revision: 2,
                    verified: (2027, 1, 1),
                },
                OUTLINE,
                &HOSTS,
                allowed,
            ),
            rasters: PatRasters::new(),
            clouds: PatClouds::new(),
            permits: crate::tn_permits::sources(),
        }
    }
}

/// What the adapter asks, for the service check.
const ENDPOINTS: [Endpoint; 4] = [
    Endpoint {
        name: "permits.files",
        url: crate::tn_permits::ZIPS,
        kind: EndpointKind::Folder,
    },
    Endpoint {
        name: "permits",
        url: crate::tn_permits::WFS,
        kind: EndpointKind::Wfs,
    },
    Endpoint {
        name: "terrain",
        url: crate::tn_rasters::FILES,
        kind: EndpointKind::Folder,
    },
    Endpoint {
        name: "orthophoto",
        url: crate::tn_rasters::WMS,
        kind: EndpointKind::Wms,
    },
];

impl RegionAdapter for Trentino {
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

    /// The buildings of the province are a file of 2019 for all of it; OpenStreetMap is newer.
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

    /// The laser points of the flight of the height models (ADR 0327).
    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        Some(&self.clouds)
    }

    /// The protected areas, the protected buildings and sites and the municipalities of the
    /// province (ADR 0334).
    fn hint_rules(&self) -> Option<HintRules> {
        Some(crate::hints::RULES)
    }

    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// Adds the adapter of Trentino to `registry`, with the hosts a person allowed for it, by adapter
/// id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    shell::register_with_hosts(registry, TRENTINO, extra, Trentino::new)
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
        let province = Trentino::new(&[]);
        for (name, lat, lon) in [
            ("Trento", 46.07, 11.12),
            ("Rovereto", 45.89, 11.04),
            ("Madonna di Campiglio", 46.23, 10.83),
            ("Cavalese", 46.29, 11.46),
        ] {
            assert!(province.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Bozen", 46.50, 11.35),
            ("Verona", 45.44, 10.99),
            ("Belluno", 46.14, 12.22),
            ("Brescia", 45.54, 10.22),
        ] {
            assert!(!province.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_32_and_reads_the_extract_of_the_north_east() {
        let region = Trentino::new(&[]);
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
        let province = Trentino::new(&[]);
        let policy = province.policy().unwrap();
        for host in HOSTS {
            assert!(policy.check_url(&format!("https://{host}/x")).is_ok());
        }
        for url in [
            "https://example.org/x",
            "http://siat.provincia.tn.it/x",
            "https://idt.provincia.tn.it/x",
        ] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
        let wider = Trentino::new(&["idt.provincia.tn.it".to_string()]);
        assert!(
            wider
                .policy()
                .unwrap()
                .check_url("https://idt.provincia.tn.it/x")
                .is_ok()
        );
    }

    #[test]
    fn it_registers_once_as_a_region_of_italy() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let region = Trentino::new(&[]);
        assert_eq!(region.info().id.as_str(), "trentino");
        assert_eq!(region.info().country, Country::It);
        assert_eq!(region.declared().unwrap().hosts, HOSTS);
        assert_eq!(region.rasters().unwrap().provider().id.as_str(), "pat");
    }

    #[test]
    fn the_credit_names_the_region_and_the_newest_day() {
        use freemapper_adapter_api::records::WcsRecord;
        let region = Trentino::new(&[]);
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
        let region = Trentino::new(&[]);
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
