// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `emiliaromagna`: the region as one adapter. The outline is its boundary in
//! OpenStreetMap (relation 42611), simplified and embedded as GeoJSON in WGS 84, with the sea off
//! the coast added: a map of a beach reaches into the water. A map lies in
//! UTM zone 32, the projection the region uses for all of its data (Rimini lies just east of the
//! zone). Terrain and orthophoto come from the region (CC BY 4.0); buildings, land use, streets
//! and paths from OpenStreetMap: the topographic database (DBTR) is only handed out as booked
//! extracts, and the land use map of the region holds no street areas a map could draw.

use freemapper_sources::boundary::projected;
use std::collections::BTreeMap;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, Remedy};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::info::{
    Country, Coverage, Declared, Names, OsmExtractInfo, RegionInfo,
};
use freemapper_adapter_api::policy::{Owner, PolicyFetcher, UrlPolicy};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, ProviderInfo, RasterArea, RasterBackend, StoredRasters,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem};
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
use geo_types::MultiPolygon;
use geojson::{Feature, GeoJson};

use crate::rasters::{PROVIDER, RerRasters};

/// The id of the adapter.
pub const EMILIA_ROMAGNA: &str = "emiliaromagna";

/// The host of the data: WCS and WMS.
pub const HOSTS: [&str; 1] = ["servizigis.regione.emilia-romagna.it"];

/// The credit of the data. The cities of Bologna and Modena gave the region their own flights.
pub const CREDIT: &str =
    "© Regione Emilia-Romagna, Comune di Bologna, Comune di Modena (CC BY 4.0)";

/// The outline of the region with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/emilia-romagna.geojson");

fn extract_info(feature: &Feature) -> OsmExtractInfo {
    let property = |name| feature.property(name).expect("embedded extract property");
    let string = |name| property(name).as_str().expect("embedded string");
    OsmExtractInfo {
        geofabrik_path: string("path").to_owned(),
        label: string("name").to_owned(),
        prefix: "it_".to_string(),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

/// The policy of the adapter: [`HOSTS`] and the hosts a person allowed.
fn policy(allowed: &[String]) -> UrlPolicy {
    let mut policy = UrlPolicy::new(HOSTS).expect("the hosts are DNS names");
    for host in allowed {
        if let Ok(wider) = policy.clone().with_hosts([host.as_str()]) {
            policy = wider;
        }
    }
    policy.owned_by(Owner {
        adapter: EMILIA_ROMAGNA.into(),
        name: "Emilia-Romagna".into(),
        remedy: Remedy::AllowHost,
    })
}

/// The region Emilia-Romagna.
pub struct EmiliaRomagna {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    boundary: MultiPolygon<f64>,
}

impl EmiliaRomagna {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let policy = policy(allowed);
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(EMILIA_ROMAGNA),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Emilia-Romagna".into(),
                    de: "Emilia-Romagna".into(),
                    pl: Some("Emilia-Romania".into()),
                    cs: Some("Emilia-Romagna".into()),
                    fr: Some("Émilie-Romagne".into()),
                    it: Some("Emilia-Romagna".into()),
                },
                crs: Crs::Utm32,
                country: Country::It,
                // The rasters; buildings, land use and streets come from OSM (ADR 0289).
                coverage: Coverage::Rasters,
                object_id_prefix: None,
                osm: vec![extract_info(&outline)],
                credit_short: Some("© Regione Emilia-Romagna".into()),
                preview: None,
            },
            declared: Declared {
                revision: 1,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 26),
            },
            rasters: GuardedRasters {
                inner: RerRasters::new(),
                policy: policy.clone(),
            },
            policy,
            boundary: projected(&outline),
        }
    }
}

impl RegionAdapter for EmiliaRomagna {
    fn info(&self) -> &RegionInfo {
        &self.info
    }

    fn declared(&self) -> Option<&Declared> {
        Some(&self.declared)
    }

    fn policy(&self) -> Option<&UrlPolicy> {
        Some(&self.policy)
    }

    fn boundary(&self) -> &MultiPolygon<f64> {
        &self.boundary
    }

    fn crs_for(&self, _centre: LatLon) -> Crs {
        Crs::Utm32
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        None
    }

    /// The buildings of the DBTR are only handed out as booked extracts: they come from
    /// OpenStreetMap.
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

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// The rasters of the region with every request held to the hosts of the adapter's policy: the
/// engine hands the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: RerRasters,
    policy: UrlPolicy,
}

impl RasterBackend for GuardedRasters {
    fn provider(&self) -> &ProviderInfo {
        self.inner.provider()
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let mut guarded = AdapterEnv {
            fetcher: &fetcher,
            regions: env.regions,
            cache: env.cache,
            mode: env.mode,
            today: env.today,
            skip_surface: env.skip_surface,
            progress: &mut *env.progress,
        };
        self.inner.fetch(&mut guarded, project, bbox)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.inner.estimate(area, env)
    }

    fn derive_inputs(
        &self,
        env: &DeriveEnv<'_>,
        stored: &StoredRasters<'_>,
        area: &RasterArea,
    ) -> DeriveInputs {
        self.inner.derive_inputs(env, stored, area)
    }
}

/// Adds the adapter of Emilia-Romagna to `registry`, with the hosts a person allowed for it, by adapter
/// id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(EMILIA_ROMAGNA).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(EmiliaRomagna::new(allowed)))
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_region_and_not_its_neighbours() {
        let region = EmiliaRomagna::new(&[]);
        for (name, lat, lon) in [
            ("Bologna", 44.49, 11.34),
            ("Modena", 44.65, 10.93),
            ("Piacenza", 45.05, 9.69),
            ("Rimini", 44.06, 12.57),
            ("Ferrara", 44.84, 11.62),
            ("Ravenna", 44.42, 12.20),
            ("Comacchio beach", 44.69, 12.25),
            ("off Rimini", 44.09, 12.62),
            ("off Marina di Ravenna", 44.48, 12.33),
        ] {
            assert!(region.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Florence", 43.77, 11.25),
            ("Mantua", 45.16, 10.79),
            ("Pesaro", 43.91, 12.91),
            ("Genoa", 44.41, 8.93),
            ("Rovigo", 45.07, 11.79),
        ] {
            assert!(!region.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_32_and_reads_the_extract_of_the_north_east() {
        let region = EmiliaRomagna::new(&[]);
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
    fn requests_go_to_the_host_of_the_region_and_allowed_hosts_only() {
        let region = EmiliaRomagna::new(&[]);
        let policy = region.policy().unwrap();
        assert!(
            policy
                .check_url("https://servizigis.regione.emilia-romagna.it/wcs/x")
                .is_ok()
        );
        for url in [
            "https://example.org/x",
            "http://servizigis.regione.emilia-romagna.it/x",
            "https://geoportale.regione.emilia-romagna.it/x",
        ] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
        let wider = EmiliaRomagna::new(&["geoportale.regione.emilia-romagna.it".to_string()]);
        assert!(
            wider
                .policy()
                .unwrap()
                .check_url("https://geoportale.regione.emilia-romagna.it/x")
                .is_ok()
        );
    }

    #[test]
    fn it_registers_once_as_a_region_of_italy() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let region = EmiliaRomagna::new(&[]);
        assert_eq!(region.info().id.as_str(), "emiliaromagna");
        assert_eq!(region.info().country, Country::It);
        assert_eq!(region.declared().unwrap().hosts, HOSTS);
        assert_eq!(region.rasters().unwrap().provider().id.as_str(), "rer");
    }

    #[test]
    fn the_credit_names_the_region_and_the_newest_day() {
        use freemapper_adapter_api::records::WcsRecord;
        let region = EmiliaRomagna::new(&[]);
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
    fn the_estimate_names_terrain_and_orthophoto_and_the_fetch_needs_the_terrain() {
        use crate::testing::{TestProject, with_env};
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::testing::MapFetcher;
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let bbox = crate::rasters::tests::area();
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap(),
        };
        let region = EmiliaRomagna::new(&[]);
        assert_eq!(
            region.estimate(&area, &EstimateEnv { cache: &cache }).len(),
            2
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
