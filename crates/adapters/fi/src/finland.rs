// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `finland`: the country as one region. The outline is the boundary of Finland in
//! OpenStreetMap (relation 54224, territorial waters and Åland included), embedded as GeoJSON in
//! WGS 84 and projected to EPSG:25833; it has about 1000 points, so it is coarse at the borders.
//! Maps lie in zone 35 (EPSG:25835, the same projection as ETRS-TM35FIN, EPSG:3067) everywhere,
//! as the National Land Survey publishes its data: the east of the country lies in zone 36 and
//! the south-west in zone 34, where zone 35 stays valid (the scale error stays under 0.1 % up to
//! 6° from the central meridian and under 0.2 % beyond). The rasters come from the National Land
//! Survey with the API key of the person ([`crate::keyed`]); buildings and land use from
//! its topographic database; paths from OpenStreetMap.

use std::collections::BTreeMap;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::auth::Password;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, Remedy};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::info::{
    Country, Coverage, Declared, Names, OsmExtractInfo, RegionInfo,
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

use crate::cloud::NlsClouds;
use crate::keyed::{KEY_ENV, KeyedFetcher};
use crate::maastotiedot::FiCadastre;
use crate::rasters::{FILES_HOST, NlsRasters, PROVIDER, TILES_HOST};

/// The id of the adapter.
pub const FINLAND: &str = "finland";

/// The hosts of the data: the file service and the tile service of the National Land Survey, and
/// the services of the permit notes (Syke and Museovirasto, ADR 0279).
pub const HOSTS: [&str; 4] = [
    FILES_HOST,
    TILES_HOST,
    crate::permits::HOSTS[0],
    crate::permits::HOSTS[1],
];

/// The credit of the data: the agency and the licence of its open data.
pub const CREDIT: &str = "Sisältää Maanmittauslaitoksen aineistoa (CC BY 4.0)";

/// The outline of the country with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/finland.geojson");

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
        prefix: "fi_".to_string(),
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
        adapter: FINLAND.into(),
        name: "Finland".into(),
        remedy: Remedy::AllowHost,
    })
}

/// Finland as one region.
pub struct Finland {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    clouds: GuardedClouds,
    cadastre: FiCadastre,
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
}

impl Finland {
    /// The adapter with the key from [`KEY_ENV`], held to [`HOSTS`] and to `allowed`, the hosts a
    /// person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        Self::with_key(allowed, std::env::var(KEY_ENV).ok())
    }

    /// [`Self::new`] with `key` as the key (blank: none).
    pub fn with_key(allowed: &[String], key: Option<String>) -> Self {
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let policy = policy(allowed);
        let key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
        let password = || key.clone().map(Password::new);
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(FINLAND),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Finland".into(),
                    de: "Finnland".into(),
                    pl: Some("Finlandia".into()),
                    cs: Some("Finsko".into()),
                    fr: Some("Finlande".into()),
                    it: Some("Finlandia".into()),
                },
                crs: Crs::Utm35,
                country: Country::Fi,
                // The rasters, the buildings and the land use of the National Land Survey; paths
                // from OpenStreetMap.
                coverage: Coverage::Full,
                object_id_prefix: None,
                osm: vec![extract_info(&outline)],
                credit_short: Some("© Maanmittauslaitos".into()),
                // The services take the key in the address, which a page must not carry.
                preview: None,
            },
            declared: Declared {
                revision: 2,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 22),
            },
            rasters: GuardedRasters {
                inner: NlsRasters::new(),
                policy: policy.clone(),
                key: password(),
            },
            clouds: GuardedClouds {
                inner: NlsClouds::new(),
                policy: policy.clone(),
                key: password(),
            },
            cadastre: FiCadastre {
                policy: policy.clone(),
                key: password(),
            },
            permits: crate::permits::sources(),
            policy,
            boundary: projected(&outline),
        }
    }
}

impl RegionAdapter for Finland {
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
        Crs::Utm35
    }

    /// The buildings and the land use of the topographic database.
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cadastre)
    }

    /// A service that does not answer, or a key the service refuses, still gets a map, with the
    /// buildings of OpenStreetMap.
    fn buildings_fall_back_to_osm(&self) -> bool {
        true
    }

    /// One line for every product of the National Land Survey the project holds, with the newest day of a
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
            .chain(used.alkis_fetches(FINLAND))
            .max()
            .map(|day| CreditLine::new(format!("{CREDIT}, {day}")))
            .into_iter()
            .collect()
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The protected areas of Syke and the protected heritage of Museovirasto (ADR 0279).
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    /// The laser point clouds of the survey, by map sheet (ADR 0278).
    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        Some(&self.clouds)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// The point clouds of the survey with every request held to the hosts of the adapter's policy
/// and carrying the key.
struct GuardedClouds {
    inner: NlsClouds,
    policy: UrlPolicy,
    key: Option<Password>,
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
        let policed = PolicyFetcher::new(env.fetcher, &self.policy);
        let keyed = KeyedFetcher::new(&policed, self.key.as_ref());
        let mut guarded = AdapterEnv {
            fetcher: &keyed,
            regions: env.regions,
            cache: env.cache,
            mode: env.mode,
            today: env.today,
            skip_surface: env.skip_surface,
            progress: &mut *env.progress,
        };
        self.inner.fetch(&mut guarded, bbox)
    }

    fn cached(
        &self,
        cache: &freemapper_adapter_api::cache::CacheDir,
        record: &PointCloudRecord,
    ) -> Option<std::path::PathBuf> {
        self.inner.cached(cache, record)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.inner.estimate(area, env)
    }
}

/// The rasters of the National Land Survey with every request held to the hosts of the adapter's policy and
/// carrying the key: the engine hands the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: NlsRasters,
    policy: UrlPolicy,
    key: Option<Password>,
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
        let policed = PolicyFetcher::new(env.fetcher, &self.policy);
        let keyed = KeyedFetcher::new(&policed, self.key.as_ref());
        let mut guarded = AdapterEnv {
            fetcher: &keyed,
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

/// Adds the adapter of Finland to `registry`, with the hosts a person allowed for it, by adapter
/// id, and `key` as the API key.
pub fn register_with_key(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
    key: Option<String>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(FINLAND).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Finland::with_key(allowed, key)))
}

/// [`register_with_key`] with the key of the environment variable [`KEY_ENV`].
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    register_with_key(registry, extra, std::env::var(KEY_ENV).ok())
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_country_and_not_its_neighbours() {
        let fi = Finland::with_key(&[], None);
        for (name, lat, lon) in [
            ("Helsinki", 60.17, 24.94),
            ("Mariehamn on Åland", 60.10, 19.94),
            ("Tampere", 61.50, 23.76),
            ("Oulu", 65.01, 25.47),
            ("Rovaniemi", 66.50, 25.72),
            ("Tornio", 65.85, 24.15),
            ("Utsjoki", 69.90, 27.00),
            ("Joensuu", 62.60, 29.76),
        ] {
            assert!(fi.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Haparanda", 65.83, 24.14),
            ("Stockholm", 59.33, 18.07),
            ("Tallinn", 59.44, 24.75),
            ("Vyborg", 60.71, 28.75),
            ("Murmansk", 68.97, 33.09),
            ("Narvik", 68.44, 17.43),
        ] {
            assert!(!fi.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_35_and_reads_the_extract_of_the_country() {
        let fi = Finland::with_key(&[], None);
        for (lat, lon) in [(60.17, 24.94), (69.9, 27.0), (62.6, 29.76), (60.1, 19.9)] {
            assert_eq!(fi.crs_for(LatLon { lat, lon }), Crs::Utm35);
        }
        assert_eq!(fi.info().crs, Crs::Utm35);
        assert_eq!(Crs::Utm35.epsg(), 25835);
        let osm = &fi.info().osm;
        assert_eq!(osm.len(), 1);
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/finland/finland-latest.osm.pbf"
        );
        assert_eq!(osm[0].prefix, "fi_");
    }

    #[test]
    fn requests_go_to_the_two_hosts_of_the_survey_and_allowed_hosts_only() {
        let fi = Finland::with_key(&[], None);
        let policy = fi.policy().unwrap();
        for url in [
            "https://avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu/ogcproc/v1/processes",
            "https://avoin-karttakuva.maanmittauslaitos.fi/avoin/wmts/1.0.0/ortokuva/default/ETRS-TM35FIN/15/1/1.jpg",
        ] {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        for url in [
            "https://example.org/x",
            "http://avoin-paikkatieto.maanmittauslaitos.fi/x",
            "https://karttakuva.maanmittauslaitos.fi/x",
        ] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn it_registers_as_finland_of_the_country_fi() {
        let mut registry = Registry::default();
        register_with_key(&mut registry, &BTreeMap::new(), None).unwrap();
        assert!(register_with_key(&mut registry, &BTreeMap::new(), None).is_err());
        let fi = Finland::with_key(&[], None);
        assert_eq!(fi.info().id.as_str(), "finland");
        assert_eq!(fi.info().country, Country::Fi);
        assert_eq!(fi.info().names.de, "Finnland");
        assert_eq!(fi.declared().unwrap().hosts.len(), 4);
        let keys: Vec<_> = fi.permit_sources().iter().map(|s| s.info().key).collect();
        assert_eq!(keys, ["syke-suojelualueet", "mv-kulttuuriperinto"]);
        assert!(!fi.buildings_from_osm());
        assert!(fi.buildings_fall_back_to_osm());
        assert!(fi.alkis().is_some());
        assert_eq!(fi.rasters().unwrap().provider().id.as_str(), "nls");
        assert!(fi.info().preview.is_none());
    }

    #[test]
    fn the_adapter_estimates_the_terrain_and_the_orthophoto() {
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
        let bbox = crate::rasters::tests::area();
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let fi = Finland::with_key(&[], None);
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
        };
        let env = EstimateEnv { cache: &cache };
        assert_eq!(fi.estimate(&area, &env).len(), 2);
        let items = fi.rasters().unwrap().estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn the_credit_names_the_survey_and_the_licence() {
        use freemapper_adapter_api::records::WcsRecord;
        let fi = Finland::with_key(&[], None);
        assert!(fi.attribution(&UsedSources::default()).is_empty());
        let record = WcsRecord {
            source: None,
            fetched: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            bbox: [0.0; 4],
            date: None,
        };
        let used = UsedSources {
            raster_provider: Some(AdapterId::built_in(PROVIDER)),
            terrain: Some(&record),
            ..UsedSources::default()
        };
        let lines: Vec<_> = fi.attribution(&used).into_iter().map(|l| l.text).collect();
        assert_eq!(
            lines,
            ["Sisältää Maanmittauslaitoksen aineistoa (CC BY 4.0), 2026-12-22"]
        );
    }

    /// Without a key no request leaves the machine, and the run says what to do.
    #[test]
    fn a_run_without_a_key_names_the_variable_and_sends_nothing() {
        let error = run_with_key(None);
        assert!(error.contains("FREEMAPPER_FI_TOKEN"), "{error}");
    }

    /// A key of blanks is no key.
    #[test]
    fn a_key_of_blanks_is_no_key() {
        let error = run_with_key(Some("  \t ".to_string()));
        assert!(error.contains("FREEMAPPER_FI_TOKEN"), "{error}");
    }

    #[test]
    fn the_registration_functions_add_the_adapter() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let mut registry = Registry::default();
        register_with_hosts(&mut registry, &BTreeMap::new()).unwrap();
        assert!(register_with_hosts(&mut registry, &BTreeMap::new()).is_err());
    }

    #[test]
    fn the_credit_counts_the_day_of_the_cadastre_too() {
        use freemapper_adapter_api::credit::AlkisUse;
        let fi = Finland::with_key(&[], None);
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let line = |regions: Vec<AdapterId>| -> Vec<String> {
            let used = UsedSources {
                alkis: vec![AlkisUse {
                    regions,
                    fetched: day(23),
                }],
                ..UsedSources::default()
            };
            fi.attribution(&used).into_iter().map(|l| l.text).collect()
        };
        assert_eq!(
            line(vec![AdapterId::built_in(FINLAND)]),
            ["Sisältää Maanmittauslaitoksen aineistoa (CC BY 4.0), 2026-12-23"]
        );
        assert!(line(vec![AdapterId::built_in("denmark")]).is_empty());
    }

    /// The cadastre asks the topographic database with the key, holds to the hosts of the policy
    /// and says what is missing without a key; its errors do not repeat the key.
    #[test]
    fn the_cadastre_sends_the_key_and_stays_on_its_hosts() {
        use freemapper_adapter_api::alkis::FetchArea;
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::fetch::FetchMode;
        const KEY: &str = "k3y-of-the-person";
        const API: &str = "https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1";
        let scratch = tempfile::tempdir().unwrap();
        let regions = Registry::default();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let area = FetchArea::new(
            BoundingBox {
                min_e: 385_000.0,
                min_n: 6_672_000.0,
                max_e: 385_200.0,
                max_n: 6_672_200.0,
            },
            Crs::Utm35,
        );
        let ask = |fetcher: &MapFetcher, key: Option<&str>, buildings: bool| {
            let mut progress = |_| {};
            let mut env = AdapterEnv {
                fetcher,
                regions: &regions,
                cache: &cache,
                mode: FetchMode::Online,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            let fi = Finland::with_key(&[], key.map(str::to_string));
            let cadastre = fi.alkis().unwrap();
            if buildings {
                cadastre.buildings(&mut env, &area)
            } else {
                cadastre.land_use(&mut env, &area)
            }
        };
        let empty = br#"{"type": "FeatureCollection", "features": []}"#.to_vec();

        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(API, empty.clone());
        let part = ask(&fetcher, Some(KEY), true).unwrap();
        assert!(part.features.is_empty());
        assert_eq!(part.crs, Crs::Utm35);
        let asked = fetcher.log.borrow().clone();
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0].contains("/collections/rakennus/items?"),
            "{asked:?}"
        );
        assert!(asked[0].ends_with(KEY), "{asked:?}");

        // The land use asks every collection, each with the key.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(API, empty);
        let part = ask(&fetcher, Some(KEY), false).unwrap();
        assert!(part.features.is_empty());
        assert_eq!(part.crs, Crs::Utm35);
        let asked = fetcher.log.borrow().clone();
        assert_eq!(asked.len(), crate::maastotiedot::LAND_COLLECTIONS.len());
        assert!(asked.iter().all(|u| u.ends_with(KEY)));

        // Without a key nothing is asked, and the error names the variable.
        for buildings in [true, false] {
            let fetcher = MapFetcher::default();
            let error = ask(&fetcher, None, buildings).unwrap_err();
            assert!(error.to_string().contains("FREEMAPPER_FI_TOKEN"), "{error}");
            assert!(fetcher.log.borrow().is_empty());
        }

        // A service that fails does not give the key back in its error.
        let fetcher = MapFetcher::default();
        fetcher.failing.borrow_mut().push(API.to_string());
        let error = ask(&fetcher, Some(KEY), true).unwrap_err();
        assert!(!format!("{error} {error:?}").contains(KEY));
    }

    /// The point clouds go through the guard: the key rides on every request, the sheet lands in
    /// the cache and the estimate and the cache lookup answer from the same backend.
    #[test]
    fn the_point_clouds_are_asked_with_the_key_and_kept_in_the_cache() {
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::error::FetchError;
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
        use freemapper_adapter_api::fetch::{FetchMode, Fetcher};
        use std::cell::RefCell;
        const KEY: &str = "k3y-of-the-person";
        const API: &str = "https://avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu";
        struct Service(RefCell<Vec<String>>);
        impl Fetcher for Service {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                self.0.borrow_mut().push(url.to_string());
                Ok(if url.contains("/results") {
                    format!(
                        "{{\"results\":[{{\"path\":\"{API}/dl/v1/j1/L4134C1.laz\",\
                         \"lastModified\":\"2020-09-29T05:54:10Z\"}}]}}"
                    )
                    .into_bytes()
                } else if url.contains("/jobs/") {
                    br#"{"status":"successful"}"#.to_vec()
                } else {
                    b"LASF".to_vec()
                })
            }
            fn post_json(&self, url: &str, _body: &str) -> Result<Vec<u8>, FetchError> {
                self.0.borrow_mut().push(url.to_string());
                Ok(br#"{"jobID":"j1"}"#.to_vec())
            }
        }
        let bbox = BoundingBox {
            min_e: 386_500.0,
            min_n: 6_680_500.0,
            max_e: 386_600.0,
            max_n: 6_680_600.0,
        };
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let regions = Registry::default();
        let service = Service(RefCell::new(Vec::new()));
        let fi = Finland::with_key(&[], Some(KEY.to_string()));
        let clouds = fi.point_cloud().unwrap();
        assert_eq!(clouds.info().id.as_str(), "nls");
        let tiles = {
            let mut progress = |_| {};
            let mut env = AdapterEnv {
                fetcher: &service,
                regions: &regions,
                cache: &cache,
                mode: FetchMode::Online,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            clouds.fetch(&mut env, &bbox).unwrap()
        };
        assert_eq!(tiles.len(), 1);
        let asked = service.0.borrow().clone();
        assert!(asked.len() >= 3, "{asked:?}");
        assert!(asked.iter().all(|u| u.ends_with(KEY)), "{asked:?}");
        assert_eq!(
            clouds.cached(&cache, &tiles[0].record),
            Some(tiles[0].path.clone())
        );
        let items = clouds.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 1);
        assert!(items[0].cached);
    }

    /// The error of a raster fetch with `key`.
    fn run_with_key(key: Option<String>) -> String {
        use crate::rasters::tests::{TestProject, area};
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::fetch::FetchMode;
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let mut project = TestProject {
            dir: scratch.path().to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let fetcher = MapFetcher::default();
        let fi = Finland::with_key(&[], key);
        let regions = freemapper_adapter_api::registry::Registry::default();
        let mut progress = |_: freemapper_adapter_api::note::Note| {};
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        fi.rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &area())
            .unwrap_err()
            .to_string()
    }
}
