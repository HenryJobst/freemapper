// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `estonia`: the country as one region. The outline is the boundary of Estonia in
//! OpenStreetMap (relation 79510, territorial waters included), simplified and embedded as GeoJSON
//! in WGS 84 and projected to EPSG:25833. Maps lie in zone 35 (EPSG:25835) everywhere: the west
//! of the islands lies in zone 34, where zone 35 stays valid. The data of the Land and Spatial
//! Development Board are in L-EST97 ([`crate::lest`]); the rasters are warped, the objects of
//! ETAK the server moves itself. Paths come from OpenStreetMap.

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
use freemapper_sources::boundary::projected;
use geo_types::MultiPolygon;
use geojson::{Feature, GeoJson};

use crate::cadastre::{EeCadastre, OBJECT_ID_PREFIX, WFS_HOST};
use crate::cloud::MaaametClouds;
use crate::rasters::{EeRasters, PROVIDER};
use crate::sheets::PORTAL_HOST;

/// The id of the adapter.
pub const ESTONIA: &str = "estonia";

/// The hosts of the data: the geoportal of the Board and the WFS of ETAK.
pub const HOSTS: [&str; 2] = [PORTAL_HOST, WFS_HOST];

/// The licensor, as the licence asks the data to be named.
const LICENSOR: &str = "Republic of Estonia Land and Spatial Development Board";
/// The licence, which goes with the data when they are passed on.
const LICENCE: &str = "Licence: https://geoportaal.maaruum.ee/opendata-licence";

/// The outline of the country with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/estonia.geojson");

fn extract_info(feature: &Feature) -> OsmExtractInfo {
    let property = |name| feature.property(name).expect("embedded extract property");
    let string = |name| property(name).as_str().expect("embedded string");
    OsmExtractInfo {
        geofabrik_path: string("path").to_owned(),
        label: string("name").to_owned(),
        prefix: "ee_".to_string(),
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
        adapter: ESTONIA.into(),
        name: "Estonia".into(),
        remedy: Remedy::AllowHost,
    })
}

/// Estonia as one region.
pub struct Estonia {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    cadastre: EeCadastre,
    clouds: GuardedClouds,
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
}

impl Estonia {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it
    /// (`freemapper adapters allow-host estonia <host>`).
    pub fn new(allowed: &[String]) -> Self {
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let policy = policy(allowed);
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(ESTONIA),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Estonia".into(),
                    de: "Estland".into(),
                    pl: Some("Estonia".into()),
                    cs: Some("Estonsko".into()),
                    fr: Some("Estonie".into()),
                    it: Some("Estonia".into()),
                },
                crs: Crs::Utm35,
                country: Country::Ee,
                // The rasters, the buildings and the land use of the Board; paths from
                // OpenStreetMap.
                coverage: Coverage::Full,
                object_id_prefix: Some(OBJECT_ID_PREFIX.into()),
                osm: vec![extract_info(&outline)],
                credit_short: Some("© Maa- ja Ruumiamet".into()),
                // The photo WMS of the Board is watermarked.
                preview: None,
            },
            declared: Declared {
                revision: 3,
                hosts: HOSTS.iter().map(ToString::to_string).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 31),
            },
            rasters: GuardedRasters {
                inner: EeRasters::new(),
                policy: policy.clone(),
            },
            clouds: GuardedClouds {
                inner: MaaametClouds::new(),
                policy: policy.clone(),
            },
            cadastre: EeCadastre {
                policy: policy.clone(),
            },
            permits: crate::permits::sources(),
            policy,
            boundary: projected(&outline),
        }
    }
}

impl RegionAdapter for Estonia {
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

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cadastre)
    }

    /// The licence asks for the licensor, the title of the data and their age, and for the
    /// licence to go with them.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        let mut texts = Vec::new();
        if used.rasters_from(PROVIDER) {
            if let Some(terrain) = used.terrain {
                texts.push(format!("Elevation data {}: {LICENSOR}", terrain.fetched));
            }
            if let Some(photo) = used.orthophoto {
                let date = photo
                    .flight
                    .clone()
                    .unwrap_or_else(|| photo.fetched.to_string());
                texts.push(format!("Orthophoto {date}, {LICENSOR}"));
            }
        }
        if let Some(day) = used.alkis_fetches(ESTONIA).max() {
            texts.push(format!("Estonian Topographic Database {day}: {LICENSOR}"));
        }
        texts
            .into_iter()
            .map(|text| CreditLine::with_licence(text, LICENCE))
            .collect()
    }

    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The laser points of the spring flights (ADR 0312).
    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        Some(&self.clouds)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// The point clouds with every request held to the hosts of the adapter's policy.
struct GuardedClouds {
    inner: MaaametClouds,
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

/// The rasters with every request held to the hosts of the adapter's policy: the engine hands the
/// backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: EeRasters,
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

/// Adds the adapter of Estonia to `registry`, with the hosts a person allowed for it, by adapter
/// id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(ESTONIA).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Estonia::new(allowed)))
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use freemapper_adapter_api::credit::{AlkisUse, lines_with_licences};
    use freemapper_adapter_api::records::{WcsRecord, WmsRecord, stored_bbox};
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_country_and_not_its_neighbours() {
        let ee = Estonia::new(&[]);
        for (name, lat, lon) in [
            ("Tallinn", 59.437, 24.754),
            ("Tartu", 58.380, 26.722),
            ("Pärnu", 58.385, 24.497),
            ("Narva", 59.377, 28.180),
            ("Kuressaare", 58.253, 22.490),
            ("Võru", 57.834, 27.019),
            ("Valga", 57.780, 26.045),
        ] {
            assert!(ee.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Riga", 56.949, 24.106),
            ("Valmiera", 57.541, 25.427),
            ("Helsinki", 60.170, 24.940),
            ("Pskov", 57.819, 28.332),
            ("Ivangorod", 59.367, 28.230),
        ] {
            assert!(!ee.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_zone_35_and_reads_the_extract_of_the_country() {
        let ee = Estonia::new(&[]);
        assert_eq!(
            ee.crs_for(LatLon {
                lat: 58.4,
                lon: 22.0
            }),
            Crs::Utm35
        );
        assert_eq!(ee.info().crs, Crs::Utm35);
        assert_eq!(ee.info().country, Country::Ee);
        assert_eq!(
            ee.info().osm[0].url(),
            "https://download.geofabrik.de/europe/estonia/estonia-latest.osm.pbf"
        );
        assert_eq!(ee.info().osm[0].prefix, "ee_");
    }

    #[test]
    fn requests_go_to_the_portal_the_wfs_and_allowed_hosts_only() {
        let ee = Estonia::new(&[]);
        let policy = ee.policy().unwrap();
        for url in [
            "https://geoportaal.maaruum.ee/index.php?dl=1",
            "https://gsavalik.envir.ee/geoserver/etak/wfs",
        ] {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        assert!(policy.check_url("https://example.org/").is_err());
        let wider = Estonia::new(&["example.org".to_string()]);
        assert!(
            wider
                .policy()
                .unwrap()
                .check_url("https://example.org/")
                .is_ok()
        );
    }

    #[test]
    fn the_credit_names_the_licensor_the_data_their_age_and_the_licence() {
        let ee = Estonia::new(&[]);
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        let area = BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 1.0,
            max_n: 1.0,
        };
        let terrain = WcsRecord {
            source: None,
            fetched: day,
            bbox: stored_bbox(&area),
            date: None,
        };
        let orthophoto = WmsRecord {
            flight: Some("2024-04-27".into()),
            flight_label: None,
            fetched: day,
            bbox: stored_bbox(&area),
        };
        let used = UsedSources {
            raster_provider: Some(AdapterId::built_in(PROVIDER)),
            terrain: Some(&terrain),
            orthophoto: Some(&orthophoto),
            alkis: vec![AlkisUse {
                regions: vec![AdapterId::built_in(ESTONIA)],
                fetched: day,
            }],
            ..UsedSources::default()
        };
        let lines = lines_with_licences(&ee.attribution(&used));
        assert_eq!(
            lines,
            [
                "Elevation data 2026-12-30: Republic of Estonia Land and Spatial Development Board",
                "Orthophoto 2024-04-27, Republic of Estonia Land and Spatial Development Board",
                "Estonian Topographic Database 2026-12-30: Republic of Estonia Land and Spatial \
                 Development Board",
                "Licence: https://geoportaal.maaruum.ee/opendata-licence",
            ]
        );
        assert!(ee.attribution(&UsedSources::default()).is_empty());
    }

    /// The engine tells by the prefix of the object ids whose data a project holds, and only
    /// then credits them.
    #[test]
    fn every_object_of_etak_carries_the_prefix_of_the_region() {
        let ee = Estonia::new(&[]);
        let prefix = ee.info().object_id_prefix.clone().expect("a prefix");
        let square = serde_json::json!({"type": "Polygon", "coordinates":
            [[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0]]]});
        let feature = serde_json::json!({"type": "Feature", "geometry": square,
            "properties": {"etak_id": 7, "tyyp": 10}});
        let features = [feature];
        let objects = crate::cadastre::buildings(&features, Crs::Utm35)
            .features
            .into_iter()
            .chain(crate::cadastre::land_use_of(
                "e_303_haritav_maa_a",
                &features,
            ));
        let mut count = 0;
        for object in objects {
            let oid = object["properties"]["oid"].as_str().unwrap();
            assert!(oid.starts_with(&prefix), "{oid}");
            count += 1;
        }
        assert_eq!(count, 2);
    }

    #[test]
    fn it_is_registered_once() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let ee = registry.adapters().next().unwrap();
        assert_eq!(ee.info().id.as_str(), "estonia");
        assert!(ee.alkis().is_some() && ee.rasters().is_some());
        assert!(ee.permit_sources().len() == 3 && ee.point_cloud().is_some());
        assert!(!ee.buildings_fall_back_to_osm());
    }
}
