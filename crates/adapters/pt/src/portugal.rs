// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `portugal`: mainland Portugal as one region. The outline is Geofabrik's polygon of
//! the extract `europe/portugal/portugal` cut at 9.9° W, so Madeira and the Azores lie outside;
//! it is embedded as GeoJSON in WGS 84 and projected to EPSG:25833. Maps lie in zone 29
//! (EPSG:25829). The terrain comes from the tiles of the DGT a person downloads
//! ([`crate::rasters`]), the orthophoto and the land cover ([`crate::cos`]) from its services;
//! the buildings and paths from OpenStreetMap.

use std::collections::BTreeMap;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, Remedy};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::info::{
    Country, Coverage, Declared, Names, OsmExtractInfo, PreviewInfo, RegionInfo,
};
use freemapper_adapter_api::policy::{Owner, PolicyFetcher, UrlPolicy};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, ProviderInfo, RasterArea, RasterBackend, StoredRasters,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem};
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
use geo::MapCoords;
use geo_types::{Coord, MultiPolygon};
use geojson::{Feature, GeoJson};

use crate::cos::{self, CosSource};
use crate::orthophoto;
use crate::rasters::DgtRasters;

/// The id of the adapter.
pub const PORTUGAL: &str = "portugal";

/// The id of the provider of the rasters.
pub const PROVIDER: &str = "dgt";

/// The host of the STAC catalogue of the terrain tiles, and the port it listens on.
pub const STAC_HOST: &str = "dgt-be.a.incd.pt";
pub const STAC_PORT: u16 = 8081;

/// The hosts of the data: the STAC catalogue of the terrain tiles, the data centre with the
/// links of their downloads, the orthophoto and the GeoServer with the land cover.
pub const HOSTS: [&str; 4] = [
    STAC_HOST,
    "cdd.dgterritorio.gov.pt",
    "geo.dgterritorio.gov.pt",
    "geo2.dgterritorio.gov.pt",
];

/// The credit the licence asks for: the DGT named as the owner of the data (CC BY 4.0).
pub const CREDIT: &str = "Fonte: Direção-Geral do Território (DGT), CC BY 4.0";

/// The outline of the mainland with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/portugal.geojson");

fn projected(feature: &Feature) -> MultiPolygon<f64> {
    let geometry = feature.geometry.as_ref().expect("embedded geometry");
    let polygons = MultiPolygon::try_from(&geometry.value).expect("embedded multipolygon");
    polygons.map_coords(|c| {
        let p = Crs::Utm33.forward(LatLon { lat: c.y, lon: c.x });
        Coord {
            x: p.easting,
            y: p.northing,
        }
    })
}

fn extract_info(feature: &Feature) -> OsmExtractInfo {
    let property = |name| feature.property(name).expect("embedded extract property");
    let string = |name| property(name).as_str().expect("embedded string");
    OsmExtractInfo {
        geofabrik_path: string("path").to_owned(),
        label: string("name").to_owned(),
        prefix: "pt_".to_string(),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

/// The policy of the adapter: [`HOSTS`], the STAC host on its port, and the hosts a person
/// allowed.
fn policy(allowed: &[String]) -> UrlPolicy {
    let mut policy = UrlPolicy::new(HOSTS)
        .and_then(|p| p.with_port(STAC_HOST, STAC_PORT))
        .expect("the hosts are DNS names");
    for host in allowed {
        if let Ok(wider) = policy.clone().with_hosts([host.as_str()]) {
            policy = wider;
        }
    }
    policy.owned_by(Owner {
        adapter: PORTUGAL.into(),
        name: "Portugal".into(),
        remedy: Remedy::AllowHost,
    })
}

/// Mainland Portugal as one region.
pub struct Portugal {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    cos: CosSource,
    boundary: MultiPolygon<f64>,
}

impl Portugal {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let policy = policy(allowed);
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(PORTUGAL),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Portugal".into(),
                    de: "Portugal".into(),
                    pl: Some("Portugalia".into()),
                    cs: Some("Portugalsko".into()),
                    fr: Some("Portugal".into()),
                    it: Some("Portogallo".into()),
                },
                crs: Crs::Utm29,
                country: Country::Pt,
                // The rasters and the land cover of the DGT; the buildings are OSM's.
                coverage: Coverage::Full,
                object_id_prefix: Some(cos::OBJECT_ID_PREFIX.into()),
                osm: vec![extract_info(&outline)],
                credit_short: Some("Fonte: DGT".into()),
                preview: Some(PreviewInfo {
                    wms: orthophoto::WMS_URL.to_string(),
                    layer: orthophoto::LAYER.to_string(),
                    format: "image/jpeg".into(),
                    params: Vec::new(),
                    attribution: "Fonte: DGT (CC BY 4.0)".into(),
                    agency: "DGT".into(),
                }),
            },
            declared: Declared {
                revision: 1,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 7),
            },
            rasters: GuardedRasters {
                inner: DgtRasters::new(),
                policy: policy.clone(),
            },
            cos: CosSource::new(policy.clone()),
            policy,
            boundary: projected(&outline),
        }
    }
}

impl RegionAdapter for Portugal {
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
        Crs::Utm29
    }

    /// The land cover COS 2025; it has no buildings.
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cos)
    }

    /// Portugal has no open register of buildings: they come from OpenStreetMap.
    fn buildings_from_osm(&self) -> bool {
        true
    }

    /// One line for every product of the DGT the project holds, with the newest day of a
    /// download.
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
            .chain(used.alkis_fetches(PORTUGAL))
            .max()
            .map(|day| CreditLine::new(format!("{CREDIT}, {day}")))
            .into_iter()
            .collect()
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The tiles to download and the orthophoto ([`DgtRasters`]); the land cover is a small
    /// answer.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// The rasters of the DGT with every request held to the hosts of the adapter's policy: the
/// engine hands the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: DgtRasters,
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

/// Adds the adapter of Portugal to `registry`, with the hosts a person allowed for it, by
/// adapter id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(PORTUGAL).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Portugal::new(allowed)))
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
    fn the_outline_holds_the_mainland_and_not_spain_madeira_or_the_azores() {
        let portugal = Portugal::new(&[]);
        for (name, lat, lon) in [
            ("Lisbon", 38.72, -9.14),
            ("Porto", 41.15, -8.61),
            ("Faro", 37.02, -7.93),
            ("Sintra", 38.80, -9.38),
            ("Coimbra", 40.21, -8.42),
            ("Bragança", 41.81, -6.76),
        ] {
            assert!(portugal.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Badajoz", 38.88, -6.97),
            ("Vigo", 42.24, -8.72),
            ("Funchal", 32.65, -16.91),
            ("Ponta Delgada", 37.74, -25.67),
            ("Madrid", 40.42, -3.70),
        ] {
            assert!(!portugal.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_29_and_reads_the_extract_of_portugal() {
        let portugal = Portugal::new(&[]);
        assert_eq!(
            portugal.crs_for(LatLon {
                lat: 41.81,
                lon: -6.76
            }),
            Crs::Utm29
        );
        assert_eq!(portugal.info().crs, Crs::Utm29);
        let osm = &portugal.info().osm;
        assert_eq!(osm.len(), 1);
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/portugal/portugal-latest.osm.pbf"
        );
        assert_eq!(osm[0].label, "Portugal");
        assert_eq!(osm[0].prefix, "pt_");
        assert!((osm[0].megabytes - 430.0).abs() < 1e-9);
    }

    #[test]
    fn requests_go_to_the_four_hosts_the_stac_port_and_allowed_hosts_only() {
        let portugal = Portugal::new(&[]);
        let policy = portugal.policy().unwrap();
        for url in [
            "https://dgt-be.a.incd.pt:8081/collections/MDT-2m/items?bbox=1,2,3,4",
            "https://cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items/x",
            "https://geo.dgterritorio.gov.pt/wms/ortos2025",
            "https://geo2.dgterritorio.gov.pt/geoserver/COS-S2/wms",
        ] {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        for url in [
            "https://example.org/x",
            "https://geo.dgterritorio.gov.pt:8081/x",
            "https://stor-002.a.acnca.pt:9000/lidar/MDT2m/x.tif",
        ] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
        let allowed = Portugal::new(&["example.org".to_string()]);
        assert!(
            allowed
                .policy()
                .unwrap()
                .check_url("https://example.org/x")
                .is_ok()
        );
    }

    #[test]
    fn it_registers_as_portugal_of_the_country_pt() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let portugal = Portugal::new(&[]);
        assert_eq!(portugal.info().id.as_str(), "portugal");
        assert_eq!(portugal.info().country, Country::Pt);
        assert_eq!(Country::Pt.code(), "pt");
        assert_eq!(portugal.info().names.en, "Portugal");
        assert_eq!(portugal.info().names.de, "Portugal");
        assert_eq!(portugal.info().names.pl.as_deref(), Some("Portugalia"));
        assert_eq!(portugal.info().names.cs.as_deref(), Some("Portugalsko"));
        assert_eq!(portugal.info().names.it.as_deref(), Some("Portogallo"));
        assert_eq!(portugal.declared().unwrap().revision, 1);
        assert_eq!(portugal.declared().unwrap().hosts.len(), 4);
        assert!(portugal.buildings_from_osm());
        assert_eq!(portugal.info().coverage, Coverage::Full);
        assert!(portugal.alkis().is_some());
        assert_eq!(portugal.rasters().unwrap().provider().id.as_str(), "dgt");
        let preview = portugal.info().preview.as_ref().unwrap();
        assert_eq!(preview.wms, "https://geo.dgterritorio.gov.pt/wms/ortos2025");
        assert_eq!(preview.layer, "Ortos2025-RGB");
        assert_eq!(preview.agency, "DGT");
        assert_eq!(
            portugal.info().object_id_prefix.as_deref(),
            Some("PT.COS2025.")
        );
    }

    #[test]
    fn the_credit_names_the_dgt_the_licence_and_the_newest_day() {
        use freemapper_adapter_api::credit::{AlkisUse, UsedSources};
        use freemapper_adapter_api::records::WcsRecord;
        let portugal = Portugal::new(&[]);
        assert!(portugal.attribution(&UsedSources::default()).is_empty());
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let record = WcsRecord {
            source: None,
            fetched: day(7),
            bbox: [0.0; 4],
            date: None,
        };
        let rasters = UsedSources {
            raster_provider: Some(AdapterId::built_in(PROVIDER)),
            terrain: Some(&record),
            ..UsedSources::default()
        };
        let lines = |used: &UsedSources<'_>| -> Vec<String> {
            portugal
                .attribution(used)
                .into_iter()
                .map(|l| l.text)
                .collect()
        };
        assert_eq!(
            lines(&rasters),
            ["Fonte: Direção-Geral do Território (DGT), CC BY 4.0, 2026-12-07"]
        );
        // The land cover alone, and both: one line with the newest day.
        let cover = UsedSources {
            alkis: vec![AlkisUse {
                regions: vec![AdapterId::built_in(PORTUGAL)],
                fetched: day(9),
            }],
            ..UsedSources::default()
        };
        assert_eq!(
            lines(&cover),
            ["Fonte: Direção-Geral do Território (DGT), CC BY 4.0, 2026-12-09"]
        );
        let both = UsedSources {
            alkis: cover.alkis.clone(),
            ..rasters
        };
        assert_eq!(lines(&both).len(), 1);
        assert!(lines(&both)[0].ends_with("2026-12-09"));
        // Rasters of another provider are not the DGT's.
        let other = UsedSources {
            raster_provider: Some(AdapterId::built_in("ignes")),
            terrain: Some(&record),
            ..UsedSources::default()
        };
        assert!(lines(&other).is_empty());
    }

    /// The guarded rasters hand the fetch on to the DGT and pass its failure back; the policy
    /// lets the catalogue on its port through.
    #[test]
    fn the_guarded_rasters_ask_the_dgt_and_report_its_failure() {
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::testing::MapFetcher;
        let scratch = tempfile::tempdir().unwrap();
        let p = crate::tm06::from_tm06(Crs::Utm29, -108_000.0, -96_500.0).unwrap();
        let bbox = BoundingBox {
            min_e: p.easting.round(),
            min_n: p.northing.round(),
            max_e: p.easting.round() + 40.0,
            max_n: p.northing.round() + 40.0,
        };
        let mut project = crate::rasters::tests::Project {
            dir: scratch.path().to_path_buf(),
            bbox,
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let fetcher = MapFetcher::default();
        let regions = Registry::default();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let mut progress = |_| {};
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let portugal = Portugal::new(&[]);
        let result = portugal
            .rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &bbox);
        assert!(result.is_err());
        assert!(
            fetcher
                .log
                .borrow()
                .iter()
                .any(|u| u.starts_with(orthophoto::WMS_URL)),
            "{:?}",
            fetcher.log.borrow()
        );
        assert!(project.terrain.is_none());
        // The estimate of the adapter is that of its rasters: the tiles and the orthophoto.
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
        let items = portugal.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 2, "{items:?}");
        assert!(items[0].what.starts_with("DGT terrain tiles"), "{items:?}");
    }
}
