// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `netherlands`: the country as one region. The outline is the Landgebied of the
//! Bestuurlijke Gebieden of the Kadaster (CC0, from PDOK, fetched on 20 December 2026), simplified to
//! 25 m, without islands under 0.03 km² and with the Belgian enclaves of Baarle as holes;
//! embedded as GeoJSON in WGS 84 and projected to EPSG:25833. (Geofabrik's polygon of the
//! extract has 451 points for the whole border and is off by hundreds of metres at it.) Maps
//! lie in zone 31 (EPSG:25831) everywhere; the east lies in zone 32, where zone 31 stays valid
//! (the scale error stays under 0.04 %). The rasters, the buildings and the land use come from
//! PDOK; the paths from OpenStreetMap.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, Remedy};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::info::{
    Country, Coverage, Declared, Names, OsmExtractInfo, PreviewInfo, RegionInfo,
};
use freemapper_adapter_api::permits::PermitSource;
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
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

use crate::cadastre::NlCadastre;
use crate::cloud::AhnClouds;
use crate::permits;
use crate::rasters::{PROVIDER, PdokRasters, WMS};

/// The id of the adapter.
pub const NETHERLANDS: &str = "netherlands";

/// The hosts of the data: the services of PDOK (the WCS and the WFS, and the OGC API of the BGT)
/// and, for the point clouds, `basisdata.nl`, which sends every file on to the object store
/// `fsn1.your-objectstorage.com` that holds it (ADR 0265).
pub const HOSTS: [&str; 4] = [
    "service.pdok.nl",
    "api.pdok.nl",
    "basisdata.nl",
    "fsn1.your-objectstorage.com",
];

/// The credit of the data (CC0 asks for none): PDOK named with the three agencies whose data it
/// serves.
pub const CREDIT: &str = "Bron: PDOK (Kadaster, Rijkswaterstaat, Beeldmateriaal Nederland)";

/// The outline of the country with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/netherlands.geojson");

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
        prefix: "nl_".to_string(),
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
        adapter: NETHERLANDS.into(),
        name: "Netherlands".into(),
        remedy: Remedy::AllowHost,
    })
}

/// The Netherlands as one region.
pub struct Netherlands {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    cadastre: NlCadastre,
    clouds: GuardedClouds,
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
}

impl Netherlands {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let policy = policy(allowed);
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(NETHERLANDS),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Netherlands".into(),
                    de: "Niederlande".into(),
                    pl: Some("Holandia".into()),
                    cs: Some("Nizozemsko".into()),
                    fr: Some("Pays-Bas".into()),
                    it: Some("Paesi Bassi".into()),
                },
                crs: Crs::Utm31,
                country: Country::Nl,
                // The rasters, the buildings and the land use of PDOK.
                coverage: Coverage::Full,
                object_id_prefix: None,
                osm: vec![extract_info(&outline)],
                credit_short: Some("Bron: PDOK".into()),
                preview: Some(PreviewInfo {
                    wms: WMS.url.to_string(),
                    layer: "Actueel_ortho25".to_string(),
                    format: "image/jpeg".into(),
                    params: Vec::new(),
                    attribution: "Bron: PDOK, Beeldmateriaal Nederland".into(),
                    agency: "PDOK".into(),
                }),
            },
            declared: Declared {
                revision: 3,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 20),
            },
            rasters: GuardedRasters {
                inner: PdokRasters::new(),
                policy: policy.clone(),
            },
            cadastre: NlCadastre {
                policy: policy.clone(),
            },
            clouds: GuardedClouds {
                inner: AhnClouds::new(),
                policy: policy.clone(),
            },
            permits: permits::sources(),
            policy,
            boundary: projected(&outline),
        }
    }
}

impl RegionAdapter for Netherlands {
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
        Crs::Utm31
    }

    /// The Natura 2000 areas, the provinces and municipalities and the protected monuments.
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    /// The buildings of the BAG and the land use of the BGT.
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cadastre)
    }

    /// One line for every product of PDOK the project holds, with the newest day of a download.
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
            .chain(used.alkis_fetches(NETHERLANDS))
            .max()
            .map(|day| CreditLine::new(format!("{CREDIT}, {day}")))
            .into_iter()
            .collect()
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The point clouds of the AHN, for the vegetation; every map lies in UTM 31.
    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        Some(&self.clouds)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// The rasters of PDOK with every request held to the hosts of the adapter's policy: the engine
/// hands the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: PdokRasters,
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

/// The point clouds of the AHN with every request held to the hosts of the adapter's policy.
struct GuardedClouds {
    inner: AhnClouds,
    policy: UrlPolicy,
}

impl PointCloudBackend for GuardedClouds {
    fn info(&self) -> &PointCloudInfo {
        self.inner.info()
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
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
        self.inner.fetch(&mut guarded, bbox)
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        self.inner.cached(cache, record)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.inner.estimate(area, env)
    }
}

/// Adds the adapter of the Netherlands to `registry`, with the hosts a person allowed for it, by
/// adapter id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(NETHERLANDS).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Netherlands::new(allowed)))
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::adapter::RegionAdapter;
    use freemapper_adapter_api::credit::{AlkisUse, UsedSources};
    use freemapper_adapter_api::records::WcsRecord;
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_country_and_not_its_neighbours() {
        let nl = Netherlands::new(&[]);
        for (name, lat, lon) in [
            ("Amsterdam", 52.37, 4.90),
            ("Utrecht", 52.09, 5.12),
            ("Enschede", 52.22, 6.89),
            ("Maastricht", 50.85, 5.69),
            ("Venlo", 51.37, 6.17),
            ("Groningen", 53.22, 6.57),
            ("Middelburg", 51.50, 3.61),
            ("Tilburg", 51.56, 5.09),
        ] {
            assert!(nl.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Kleve", 51.79, 6.14),
            ("Gronau", 52.21, 7.20),
            ("Aachen", 50.78, 6.08),
            ("Emden", 53.37, 7.21),
            ("Antwerp", 51.22, 4.40),
            ("Liège", 50.63, 5.57),
            ("Brussels", 50.85, 4.35),
            ("London", 51.51, -0.13),
        ] {
            assert!(!nl.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_31_also_in_the_east_and_reads_the_extract_of_the_country() {
        let nl = Netherlands::new(&[]);
        for (lat, lon) in [(52.09, 5.12), (52.22, 6.89)] {
            assert_eq!(nl.crs_for(LatLon { lat, lon }), Crs::Utm31);
        }
        assert_eq!(nl.info().crs, Crs::Utm31);
        let osm = &nl.info().osm;
        assert_eq!(osm.len(), 1);
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/netherlands/netherlands-latest.osm.pbf"
        );
        assert_eq!(
            osm[0].state_url(),
            "https://download.geofabrik.de/europe/netherlands/updates/state.txt"
        );
        assert_eq!(osm[0].label, "Netherlands");
        assert_eq!(osm[0].prefix, "nl_");
        assert!((osm[0].megabytes - 1352.0).abs() < 1e-9);
    }

    #[test]
    fn requests_go_to_the_two_hosts_of_pdok_and_allowed_hosts_only() {
        let nl = Netherlands::new(&[]);
        let policy = nl.policy().unwrap();
        for url in [
            "https://service.pdok.nl/rws/ahn/wcs/v1_0?SERVICE=WCS",
            "https://service.pdok.nl/lv/bag/wfs/v2_0?service=WFS",
            "https://api.pdok.nl/lv/bgt/ogc/v1/collections/waterdeel/items",
            "https://api.pdok.nl/kadaster/bgt/ogc/v1/collections/waterdeel/items?cursor=x",
        ] {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        for url in ["https://example.org/x", "http://service.pdok.nl/x"] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
        let allowed = Netherlands::new(&["example.org".to_string()]);
        assert!(
            allowed
                .policy()
                .unwrap()
                .check_url("https://example.org/x")
                .is_ok()
        );
    }

    #[test]
    fn the_point_clouds_come_in_utm_31_and_only_from_basisdata_and_its_object_store() {
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::testing::MapFetcher;

        let nl = Netherlands::new(&[]);
        let clouds = nl.point_cloud().expect("point clouds");
        assert_eq!(clouds.info().epsg, Crs::Utm31.epsg());
        assert_eq!(clouds.info().source, "ahn-als");
        assert_eq!(clouds.info().left_out, [14, 26]);
        assert!(nl.point_cloud_in(Crs::Utm31).is_some());
        assert!(nl.point_cloud_in(Crs::Utm32).is_none());
        let policy = nl.policy().unwrap();
        for url in [
            "https://basisdata.nl/hwh-ahn/AHN_POTREE/AHN5/pointclouds/octree.bin",
            "https://fsn1.your-objectstorage.com/hwh-ahn/AHN_POTREE/AHN5/pointclouds/octree.bin",
        ] {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        assert!(policy.check_url("https://objectstorage.example/x").is_err());

        // What the guarded backend answers is what the cloud backend answers.
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let bbox = BoundingBox {
            min_e: 645_190.0,
            min_n: 5_773_120.0,
            max_e: 645_290.0,
            max_n: 5_773_220.0,
        };
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
        };
        let items = clouds.estimate(&area, &EstimateEnv { cache: &cache });
        assert_eq!(items.len(), 1);
        assert!(items[0].megabytes > 0.0);
        let tile = "ahn5-645-5773-w1s1e3n3";
        let record = PointCloudRecord {
            tile: tile.to_string(),
            url: String::new(),
            published: None,
        };
        assert_eq!(clouds.cached(&cache, &record), None);
        let folder = cache
            .provider_dir("ahn")
            .join("pointcloud")
            .join(Crs::Utm31.epsg().to_string());
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{tile}.laz")), b"").unwrap();
        assert_eq!(
            clouds.cached(&cache, &record),
            Some(folder.join(format!("{tile}.laz")))
        );

        // The fetcher is held to the policy: a host that is not named is not asked, and the map
        // gets the warning of a cloud that is not there.
        let blocked = Netherlands::new(&[]);
        let fetcher = MapFetcher::default();
        fetcher.insert("https://example.org/x", b"x".to_vec());
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let regions = Registry::default();
        let mut notes = Vec::new();
        let mut progress = |n: freemapper_adapter_api::note::Note| notes.push(n.id().to_string());
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let bbox = BoundingBox {
            min_e: 645_190.0,
            min_n: 5_773_120.0,
            max_e: 645_290.0,
            max_n: 5_773_220.0,
        };
        assert!(
            blocked
                .point_cloud()
                .unwrap()
                .fetch(&mut env, &bbox)
                .unwrap()
                .is_empty()
        );
        assert!(
            notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped")
        );
    }

    #[test]
    fn it_registers_as_netherlands_of_the_country_nl() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let nl = Netherlands::new(&[]);
        assert_eq!(nl.info().id.as_str(), "netherlands");
        assert_eq!(nl.info().country, Country::Nl);
        assert_eq!(nl.info().names.en, "Netherlands");
        assert_eq!(nl.info().names.de, "Niederlande");
        assert_eq!(nl.info().names.pl.as_deref(), Some("Holandia"));
        assert_eq!(nl.info().names.cs.as_deref(), Some("Nizozemsko"));
        assert_eq!(nl.info().names.fr.as_deref(), Some("Pays-Bas"));
        assert_eq!(nl.info().names.it.as_deref(), Some("Paesi Bassi"));
        assert_eq!(nl.declared().unwrap().revision, 3);
        let keys: Vec<_> = nl.permit_sources().iter().map(|s| s.info().key).collect();
        assert_eq!(
            keys,
            [
                "rvo-natura2000",
                "cbs-gebiedsindelingen",
                "rce-beschermde-gebieden"
            ]
        );
        assert_eq!(nl.declared().unwrap().hosts.len(), 4);
        // The BAG gives the buildings, so OpenStreetMap does not.
        assert!(!nl.buildings_from_osm());
        assert_eq!(nl.info().coverage, Coverage::Full);
        assert!(nl.alkis().is_some());
        assert_eq!(nl.rasters().unwrap().provider().id.as_str(), "pdok");
        let preview = nl.info().preview.as_ref().unwrap();
        assert_eq!(
            preview.wms,
            "https://service.pdok.nl/hwh/luchtfotorgb/wms/v1_0"
        );
        assert_eq!(preview.layer, "Actueel_ortho25");
        assert_eq!(preview.agency, "PDOK");
    }

    #[test]
    fn the_credit_names_pdok_and_the_newest_day() {
        let nl = Netherlands::new(&[]);
        assert!(nl.attribution(&UsedSources::default()).is_empty());
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let record = WcsRecord {
            source: None,
            fetched: day(20),
            bbox: [0.0; 4],
            date: None,
        };
        let rasters = UsedSources {
            raster_provider: Some(AdapterId::built_in(PROVIDER)),
            terrain: Some(&record),
            ..UsedSources::default()
        };
        let lines = |used: &UsedSources<'_>| -> Vec<String> {
            nl.attribution(used).into_iter().map(|l| l.text).collect()
        };
        assert_eq!(
            lines(&rasters),
            ["Bron: PDOK (Kadaster, Rijkswaterstaat, Beeldmateriaal Nederland), 2026-12-20"]
        );
        let cadastre = UsedSources {
            alkis: vec![AlkisUse {
                regions: vec![AdapterId::built_in(NETHERLANDS)],
                fetched: day(22),
            }],
            ..UsedSources::default()
        };
        assert!(lines(&cadastre)[0].ends_with("2026-12-22"));
        let both = UsedSources {
            alkis: cadastre.alkis.clone(),
            ..rasters
        };
        assert_eq!(lines(&both).len(), 1);
        assert!(lines(&both)[0].ends_with("2026-12-22"));
        let other = UsedSources {
            raster_provider: Some(AdapterId::built_in("ignes")),
            terrain: Some(&record),
            ..UsedSources::default()
        };
        assert!(lines(&other).is_empty());
    }

    /// The guarded rasters hand the fetch on to PDOK and pass its failure back.
    #[test]
    fn the_guarded_rasters_ask_pdok_and_report_its_failure() {
        use crate::rasters::tests::{TestProject, grid};
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::testing::MapFetcher;
        let scratch = tempfile::tempdir().unwrap();
        let bbox = grid(40).bounds();
        let mut project = TestProject {
            dir: scratch.path().to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
            side: 40,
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
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let nl = Netherlands::new(&[]);
        let result = nl.rasters().unwrap().fetch(&mut env, &mut project, &bbox);
        assert!(result.is_err());
        assert!(
            fetcher
                .log
                .borrow()
                .iter()
                .any(|u| u.starts_with("https://service.pdok.nl/hwh/luchtfotorgb/wms/v1_0")),
            "{:?}",
            fetcher.log.borrow()
        );
        // The estimate of the adapter is that of its rasters.
        let items = nl.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 3, "{items:?}");
    }

    #[test]
    fn the_border_runs_where_the_register_puts_it_not_where_a_coarse_outline_cuts_it() {
        // At Coevorden and Laar in the Emsland the cadastre of Lower Saxony puts this point 150 m
        // inside Germany. An outline of a few hundred points for the whole border (Geofabrik's
        // has 451) is off by more than that here and calls it Dutch. The border zigzags: 300 m
        // to the north there is Dutch land again.
        let nl = Netherlands::new(&[]);
        assert!(!nl.boundary().contains(&at(52.64901, 6.84395)));
        assert!(nl.boundary().contains(&at(52.6517, 6.8420)));
    }
}
