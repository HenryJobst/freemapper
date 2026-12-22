// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `denmark`: the country as one region. The outline is the boundary of Denmark in
//! OpenStreetMap (relation 50046, territorial waters included, without Greenland and the Faroe
//! Islands), embedded as GeoJSON in WGS 84 and projected to EPSG:25833; it has about 2300 points,
//! so it is coarse at the border to Germany, where the adapter of Schleswig-Holstein holds the
//! other side. Maps lie in zone 32 (EPSG:25832) everywhere; Bornholm lies in zone 33, where zone
//! 32 stays valid (the scale error stays under 0.2 %). The rasters, the buildings and the land use
//! come from Datafordeler with the API key of the person ([`crate::keyed`]); the paths from
//! OpenStreetMap.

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

use crate::geodanmark::DkCadastre;
use crate::keyed::{KEY_ENV, KeyedFetcher};
use crate::permits;
use crate::rasters::{DhmRasters, PROVIDER};

/// The id of the adapter.
pub const DENMARK: &str = "denmark";

/// The hosts of the data: the WCS of the height models, the WMS of the orthophoto and the WFS of
/// GeoDanmark, then the services of the permit notes, which need no key (ADR 0273).
pub const HOSTS: [&str; 5] = [
    "wcs.datafordeler.dk",
    "wms.datafordeler.dk",
    "wfs.datafordeler.dk",
    "arealeditering-dist-geo.miljoeportal.dk",
    "www.kulturarv.dk",
];

/// The credit of the data: the agency that publishes the DHM and the GeoDanmark orthophoto.
pub const CREDIT: &str = "Kilde: Styrelsen for Dataforsyning og Infrastruktur (SDFI)";

/// The outline of the country with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/denmark.geojson");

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
        prefix: "dk_".to_string(),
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
        adapter: DENMARK.into(),
        name: "Denmark".into(),
        remedy: Remedy::AllowHost,
    })
}

/// Denmark as one region.
pub struct Denmark {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    cadastre: DkCadastre,
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
}

impl Denmark {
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
                id: AdapterId::built_in(DENMARK),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Denmark".into(),
                    de: "Dänemark".into(),
                    pl: Some("Dania".into()),
                    cs: Some("Dánsko".into()),
                    fr: Some("Danemark".into()),
                    it: Some("Danimarca".into()),
                },
                crs: Crs::Utm32,
                country: Country::Dk,
                // The rasters, the buildings and the land use of Datafordeler.
                coverage: Coverage::Full,
                object_id_prefix: None,
                osm: vec![extract_info(&outline)],
                credit_short: Some("Kilde: SDFI".into()),
                // The orthophoto service takes the key in the address, which a page must not
                // carry.
                preview: None,
            },
            declared: Declared {
                revision: 1,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 22),
            },
            rasters: GuardedRasters {
                inner: DhmRasters::new(),
                policy: policy.clone(),
                key: password(),
            },
            cadastre: DkCadastre {
                policy: policy.clone(),
                key: password(),
            },
            permits: permits::sources(),
            policy,
            boundary: projected(&outline),
        }
    }
}

impl RegionAdapter for Denmark {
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

    /// The Natura 2000 areas and the protected ancient monuments (ADR 0273).
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    /// The buildings and the land use of GeoDanmark.
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cadastre)
    }

    /// GeoDanmark Vektor is being phased out by Datafordeler: a service that does not answer, or
    /// an account without access, still gets a map, with the buildings of OpenStreetMap.
    fn buildings_fall_back_to_osm(&self) -> bool {
        true
    }

    /// One line for every product of Datafordeler the project holds, with the newest day of a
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
            .chain(used.alkis_fetches(DENMARK))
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

/// The rasters of Datafordeler with every request held to the hosts of the adapter's policy and
/// carrying the key: the engine hands the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: DhmRasters,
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

/// Adds the adapter of Denmark to `registry`, with the hosts a person allowed for it, by adapter
/// id, and `key` as the API key.
pub fn register_with_key(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
    key: Option<String>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(DENMARK).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Denmark::with_key(allowed, key)))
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
    use freemapper_adapter_api::fetch::FetchMode;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_country_and_not_its_neighbours() {
        let dk = Denmark::with_key(&[], None);
        for (name, lat, lon) in [
            ("Copenhagen", 55.68, 12.57),
            ("Aarhus", 56.16, 10.20),
            ("Aalborg", 57.05, 9.92),
            ("Odense", 55.40, 10.39),
            ("Esbjerg", 55.47, 8.45),
            ("Rønne on Bornholm", 55.10, 14.70),
            ("Tønder", 54.94, 8.87),
            ("Skagen", 57.72, 10.58),
        ] {
            assert!(dk.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Hamburg", 53.55, 9.99),
            ("Kiel", 54.32, 10.14),
            ("Lübeck", 53.87, 10.69),
            ("Malmö", 55.60, 13.00),
            ("Gothenburg", 57.71, 11.97),
            ("Oslo", 59.91, 10.75),
        ] {
            assert!(!dk.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_32_and_reads_the_extract_of_the_country() {
        let dk = Denmark::with_key(&[], None);
        for (lat, lon) in [(55.68, 12.57), (55.10, 14.70)] {
            assert_eq!(dk.crs_for(LatLon { lat, lon }), Crs::Utm32);
        }
        assert_eq!(dk.info().crs, Crs::Utm32);
        let osm = &dk.info().osm;
        assert_eq!(osm.len(), 1);
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/denmark/denmark-latest.osm.pbf"
        );
        assert_eq!(osm[0].prefix, "dk_");
    }

    #[test]
    fn requests_go_to_the_two_hosts_of_datafordeler_and_allowed_hosts_only() {
        let dk = Denmark::with_key(&[], None);
        let policy = dk.policy().unwrap();
        for url in [
            "https://wcs.datafordeler.dk/DHMNedboer/dhm_wcs/1.0.0/WCS?service=WCS",
            "https://wms.datafordeler.dk/GeoDanmarkOrto/orto_foraar/1.0.0/WMS?SERVICE=WMS",
        ] {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        for url in [
            "https://example.org/x",
            "http://wcs.datafordeler.dk/x",
            "https://api.dataforsyningen.dk/x",
        ] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
    }

    #[test]
    fn it_registers_as_denmark_of_the_country_dk() {
        let mut registry = Registry::default();
        register_with_key(&mut registry, &BTreeMap::new(), None).unwrap();
        assert!(register_with_key(&mut registry, &BTreeMap::new(), None).is_err());
        let dk = Denmark::with_key(&[], None);
        assert_eq!(dk.info().id.as_str(), "denmark");
        assert_eq!(dk.info().country, Country::Dk);
        assert_eq!(dk.info().names.de, "Dänemark");
        assert_eq!(dk.declared().unwrap().hosts.len(), 5);
        let keys: Vec<_> = dk.permit_sources().iter().map(|s| s.info().key).collect();
        assert_eq!(keys, ["mst-natura2000", "slks-fortidsminder"]);
        assert!(!dk.buildings_from_osm());
        assert!(dk.buildings_fall_back_to_osm());
        assert!(dk.alkis().is_some());
        assert_eq!(dk.rasters().unwrap().provider().id.as_str(), "datafordeler");
        assert!(dk.info().preview.is_none());
    }

    #[test]
    fn the_credit_names_the_agency_and_the_newest_day() {
        use freemapper_adapter_api::records::WcsRecord;
        let dk = Denmark::with_key(&[], None);
        assert!(dk.attribution(&UsedSources::default()).is_empty());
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
        let lines: Vec<_> = dk.attribution(&used).into_iter().map(|l| l.text).collect();
        assert_eq!(
            lines,
            ["Kilde: Styrelsen for Dataforsyning og Infrastruktur (SDFI), 2026-12-22"]
        );
    }

    /// The guarded rasters ask Datafordeler with the key, and an error does not repeat it.
    #[test]
    fn the_guarded_rasters_send_the_key_and_leave_it_out_of_the_error() {
        use crate::rasters::tests::TestProject;
        use crate::rasters::tests::grid;
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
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
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let dk = Denmark::with_key(&[], Some("  k3y-of-the-person \n".to_string()));
        let error = dk
            .rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &bbox)
            .unwrap_err();
        assert!(!format!("{error} {error:?}").contains("k3y-of-the-person"));
        let asked = fetcher.log.borrow();
        assert!(
            asked.iter().any(|u| u
                .starts_with("https://wms.datafordeler.dk/GeoDanmarkOrto/orto_foraar/1.0.0/WMS")
                && u.ends_with("&apikey=k3y-of-the-person")),
            "{asked:?}"
        );
        drop(asked);

        // Without a key nothing is asked, and the error names the variable.
        let fetcher = MapFetcher::default();
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let error = Denmark::with_key(&[], Some("   ".to_string()))
            .rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &bbox)
            .unwrap_err();
        assert!(error.to_string().contains("FREEMAPPER_DK_TOKEN"), "{error}");
        assert!(fetcher.log.borrow().is_empty());

        // The estimate is that of the rasters.
        let items = dk.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 3);
    }

    #[test]
    fn the_credit_counts_the_day_of_the_cadastre_too() {
        use freemapper_adapter_api::credit::AlkisUse;
        let dk = Denmark::with_key(&[], None);
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let line = |regions: Vec<AdapterId>| -> Vec<String> {
            let used = UsedSources {
                alkis: vec![AlkisUse {
                    regions,
                    fetched: day(23),
                }],
                ..UsedSources::default()
            };
            dk.attribution(&used).into_iter().map(|l| l.text).collect()
        };
        assert_eq!(
            line(vec![AdapterId::built_in(DENMARK)]),
            ["Kilde: Styrelsen for Dataforsyning og Infrastruktur (SDFI), 2026-12-23"]
        );
        assert!(line(vec![AdapterId::built_in("netherlands")]).is_empty());
    }

    /// The cadastre asks GeoDanmark with the key, holds to the hosts of the policy and says what
    /// is missing without a key; its errors do not repeat the key.
    #[test]
    fn the_cadastre_sends_the_key_and_stays_on_its_hosts() {
        use freemapper_adapter_api::alkis::FetchArea;
        use freemapper_adapter_api::cache::CacheDir;
        let scratch = tempfile::tempdir().unwrap();
        let regions = Registry::default();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let area = FetchArea::new(
            BoundingBox {
                min_e: 40_000.0,
                min_n: 6_176_000.0,
                max_e: 40_200.0,
                max_n: 6_176_200.0,
            },
            Crs::Utm32,
        );
        let ask = |fetcher: &MapFetcher, key: Option<&str>, buildings: bool| {
            let mut progress = |_| {};
            let mut env = AdapterEnv {
                fetcher,
                regions: &regions,
                cache: &cache,
                mode: FetchMode::Online,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            let dk = Denmark::with_key(&[], key.map(str::to_string));
            let cadastre = dk.alkis().unwrap();
            if buildings {
                cadastre.buildings(&mut env, &area)
            } else {
                cadastre.land_use(&mut env, &area)
            }
        };

        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://wfs.datafordeler.dk/GEODKV/GEODKV_WFS/1.0.0/WFS",
            br#"{"type": "FeatureCollection", "features": []}"#.to_vec(),
        );
        let part = ask(&fetcher, Some("k3y-of-the-person"), true).unwrap();
        assert!(part.features.is_empty());
        assert_eq!(part.crs, Crs::Utm32);
        let asked = fetcher.log.borrow().clone();
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0].contains("typeNames=geodkv_v001:bygning_current"),
            "{asked:?}"
        );
        assert!(asked[0].ends_with("&apikey=k3y-of-the-person"), "{asked:?}");

        // The land use asks every type, each with the key.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://wfs.datafordeler.dk/GEODKV/GEODKV_WFS/1.0.0/WFS",
            br#"{"type": "FeatureCollection", "features": []}"#.to_vec(),
        );
        let part = ask(&fetcher, Some("k3y-of-the-person"), false).unwrap();
        assert!(part.features.is_empty());
        assert_eq!(part.crs, Crs::Utm32);
        let asked = fetcher.log.borrow().clone();
        assert_eq!(asked.len(), crate::geodanmark::LAND_TYPES.len());
        assert!(
            asked
                .iter()
                .all(|u| u.ends_with("&apikey=k3y-of-the-person"))
        );

        // Without a key nothing is asked, and the error names the variable.
        for buildings in [true, false] {
            let fetcher = MapFetcher::default();
            let error = ask(&fetcher, None, buildings).unwrap_err();
            assert!(error.to_string().contains("FREEMAPPER_DK_TOKEN"), "{error}");
            assert!(fetcher.log.borrow().is_empty());
        }

        // A service that fails does not give the key back in its error.
        let fetcher = MapFetcher::default();
        fetcher
            .failing
            .borrow_mut()
            .push("https://wfs.datafordeler.dk/GEODKV/GEODKV_WFS/1.0.0/WFS".to_string());
        let error = ask(&fetcher, Some("k3y-of-the-person"), true).unwrap_err();
        assert!(!format!("{error} {error:?}").contains("k3y-of-the-person"));
    }

    #[test]
    fn register_adds_the_adapter_once() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
    }
}
