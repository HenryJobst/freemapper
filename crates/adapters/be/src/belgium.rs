// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `belgium`: the country as one region. Belgium has no national geodata service:
//! Flanders, Wallonia and the Brussels-Capital Territory each run their own, and the adapter sends an
//! area to the services of the region it lies in. The outline is the administrative boundary of
//! OpenStreetMap (ODbL, fetched on 22 December 2026) and simplified to a few metres, with the
//! outlines of Flanders and Brussels; Wallonia is the rest of the country. Maps lie in UTM zone 31
//! (EPSG:25831) everywhere; the east (Eupen) lies in zone 32, where zone 31 stays valid (the
//! scale error stays under 0.1 %).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::{AlkisSource, FetchArea};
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
use geojson::{Feature, FeatureCollection, GeoJson};

use crate::cloud::FlandersClouds;
use crate::grb::BelgianBuildings;
use crate::rasters::{BelgianRasters, FLANDERS_WMS, PROVIDER, Regions, Territory};

/// The id of the adapter.
pub const BELGIUM: &str = "belgium";

/// The hosts of the data: the services of Digitaal Vlaanderen (the open LiDAR portal among them),
/// UrbIS (Brussels) and the SPW, and the services of the permit notes (ADR 0285).
pub const HOSTS: [&str; 8] = [
    "geo.api.vlaanderen.be",
    "remotesensing.vlaanderen.be",
    "geoservices-urbis.irisnet.be",
    "geoservices-vector.irisnet.be",
    "geoservices.wallonie.be",
    crate::permits::HOSTS[0],
    crate::permits::HOSTS[1],
    crate::permits::HOSTS[2],
];

/// The credit of the data of Flanders: the licence asks for the source.
pub const CREDIT: &str = "Bron: Grootschalig Referentie Bestand Vlaanderen, Orthofotomozaïek Vlaanderen, DHMV II, Digitaal Vlaanderen";

/// The credit of the data of Brussels. The vector data and the terrain model of UrbIS are CC0;
/// the orthophotos are CC BY 4.0 and ask for the source (ADR 0286).
pub const CREDIT_BRUSSELS: &str =
    "Source : UrbIS (Paradigm, Région de Bruxelles-Capitale), orthophotos CC BY 4.0";

/// The credit of the data of Wallonia: the terrain model, the orthophoto and the PICC of the SPW
/// (the terrain model is CC BY 4.0 and asks for the source).
pub const CREDIT_WALLONIA: &str = "Source : Service public de Wallonie (SPW) - MNT 2021-2022, orthophotos, PICC - https://geoportail.wallonie.be";

/// The environment variable that turns on the point clouds of Flanders.
pub const LIDAR_ENV: &str = "FREEMAPPER_BE_LIDAR";

/// Whether the value of [`LIDAR_ENV`] turns the point clouds on: `1`, `true` or `yes`.
fn clouds_enabled(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

/// The outlines of the country, of Flanders and of Brussels, WGS 84.
const OUTLINES: &str = include_str!("../data/belgium.geojson");

fn outlines() -> Vec<Feature> {
    let GeoJson::FeatureCollection(FeatureCollection { features, .. }) =
        OUTLINES.parse().expect("the outlines are GeoJSON")
    else {
        panic!("the outlines are a feature collection");
    };
    features
}

fn feature<'a>(features: &'a [Feature], id: &str) -> &'a Feature {
    features
        .iter()
        .find(|f| f.property("id").and_then(|v| v.as_str()) == Some(id))
        .expect("an embedded outline")
}

/// The outline of `feature` in `crs`.
fn projected(feature: &Feature, crs: Crs) -> MultiPolygon<f64> {
    let geometry = feature.geometry.as_ref().expect("embedded geometry");
    let polygons = MultiPolygon::try_from(&geometry.value).expect("embedded multipolygon");
    polygons.map_coords(|c| {
        let p = crs.forward(LatLon { lat: c.y, lon: c.x });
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
        prefix: "be_".to_string(),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

/// The regions of the country in the CRS of the maps.
fn regions(features: &[Feature]) -> Regions {
    let utm31 = |id| projected(feature(features, id), Crs::Utm31);
    Regions::new(utm31("flanders"), utm31("brussels"), utm31("wallonia"))
}

/// The regions of the country, for the tests of other modules.
#[cfg(test)]
pub(crate) fn test_regions() -> Regions {
    regions(&outlines())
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
        adapter: BELGIUM.into(),
        name: "Belgium".into(),
        remedy: Remedy::AllowHost,
    })
}

/// Belgium as one region.
pub struct Belgium {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    clouds: GuardedClouds,
    /// Whether the person turned the point clouds on.
    clouds_on: bool,
    buildings: BelgianBuildings,
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
}

impl Belgium {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        Self::with_clouds(
            allowed,
            clouds_enabled(std::env::var(LIDAR_ENV).ok().as_deref()),
        )
    }

    /// The adapter with the point clouds of Flanders turned on or off ([`LIDAR_ENV`]).
    pub fn with_clouds(allowed: &[String], clouds: bool) -> Self {
        let features = outlines();
        let regions = Arc::new(regions(&features));
        let policy = policy(allowed);
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(BELGIUM),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Belgium".into(),
                    de: "Belgien".into(),
                    pl: Some("Belgia".into()),
                    cs: Some("Belgie".into()),
                    fr: Some("Belgique".into()),
                    it: Some("Belgio".into()),
                },
                crs: Crs::Utm31,
                country: Country::Be,
                // The rasters and the buildings of Flanders; the land use comes from OpenStreetMap.
                coverage: Coverage::Rasters,
                object_id_prefix: None,
                osm: vec![extract_info(feature(&features, "belgium"))],
                credit_short: Some("Bron: Digitaal Vlaanderen".into()),
                preview: Some(PreviewInfo {
                    wms: FLANDERS_WMS.url.to_string(),
                    layer: FLANDERS_WMS.layer.to_string(),
                    format: "image/jpeg".into(),
                    params: Vec::new(),
                    attribution: "Bron: Digitaal Vlaanderen".into(),
                    agency: "Digitaal Vlaanderen".into(),
                }),
            },
            declared: Declared {
                revision: 3,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 22),
            },
            rasters: GuardedRasters {
                inner: BelgianRasters::new(regions.clone()),
                policy: policy.clone(),
            },
            clouds_on: clouds,
            clouds: GuardedClouds {
                inner: FlandersClouds::new(regions.clone()),
                policy: policy.clone(),
            },
            buildings: BelgianBuildings {
                policy: policy.clone(),
                regions: regions.clone(),
            },
            permits: crate::permits::sources(&regions),
            policy,
            boundary: projected(feature(&features, "belgium"), Crs::Utm33),
        }
    }
}

impl RegionAdapter for Belgium {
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

    /// The buildings of Flanders from the GRB and of Brussels from UrbIS; there is no land use of a register, it comes from
    /// OpenStreetMap with the paths.
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.buildings)
    }

    /// The buildings come from the GRB where the area lies wholly in Flanders, from UrbIS where
    /// it lies wholly in Brussels, from the PICC where it lies wholly in Wallonia, and from
    /// OpenStreetMap where it lies in two regions or outside the country.
    fn buildings_from_osm_in(&self, area: &FetchArea) -> bool {
        // The map area in UTM 31, as the rasters and the service of the buildings get it. The
        // box in EPSG:25833 is turned by 9° against it and a third wider than the map.
        let map = area.bbox_for(Crs::Utm31);
        // Wholly in one region: that region's service has the buildings.
        self.rasters.inner.regions().touched(&map).len() != 1
    }

    /// The OSM buildings stand in for a service of buildings that is down.
    fn buildings_fall_back_to_osm(&self) -> bool {
        true
    }

    /// One line for the products of Digitaal Vlaanderen (Flanders), UrbIS (Brussels) or the SPW
    /// (Wallonia) for each region the map touches, with the newest day of a download.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        if !used.rasters_from(PROVIDER) {
            return Vec::new();
        }
        let area = used
            .terrain
            .map(|r| r.bbox)
            .or_else(|| used.orthophoto.map(|r| r.bbox));
        // Every region the map touches is named; a map outside the country gets the Flemish line.
        let mut territories = area
            .map(|[min_e, min_n, max_e, max_n]| {
                self.rasters.inner.regions().touched(&BoundingBox {
                    min_e,
                    min_n,
                    max_e,
                    max_n,
                })
            })
            .unwrap_or_default();
        if territories.is_empty() {
            territories.push(Territory::Flanders);
        }
        let Some(day) = [
            used.terrain.map(|r| r.fetched),
            used.orthophoto.map(|r| r.fetched),
        ]
        .into_iter()
        .flatten()
        .max() else {
            return Vec::new();
        };
        territories
            .into_iter()
            .map(|territory| {
                let credit = match territory {
                    Territory::Brussels => CREDIT_BRUSSELS,
                    Territory::Wallonia => CREDIT_WALLONIA,
                    Territory::Flanders => CREDIT,
                };
                CreditLine::new(format!("{credit}, {day}"))
            })
            .collect()
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The municipalities, protected areas and protected heritage of the regions (ADR 0285).
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    /// The laser point clouds of Flanders, converted into UTM 31, only when the person turned them
    /// on with [`LIDAR_ENV`]: the licence of the DHMV II point clouds is for tasks of the public
    /// good after a registration (ADR 0286).
    /// The licence of the Flemish point clouds covers tasks of the public good only (ADR 0286).
    fn point_cloud_restricted(&self) -> bool {
        true
    }

    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        self.clouds_on.then(|| self.clouds())
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

impl Belgium {
    /// The point clouds of Flanders, whether or not the person turned them on.
    pub(crate) fn clouds(&self) -> &dyn PointCloudBackend {
        &self.clouds
    }
}

/// The point clouds of Flanders with every request held to the hosts of the adapter's policy.
struct GuardedClouds {
    inner: FlandersClouds,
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

/// The rasters with every request held to the hosts of the adapter's policy: the engine hands
/// the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: BelgianRasters,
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

/// Adds the adapter of Belgium to `registry`, with the hosts a person allowed for it, by adapter
/// id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(BELGIUM).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Belgium::new(allowed)))
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rasters::{Territory, utm31};
    use freemapper_adapter_api::adapter::RegionAdapter;
    use freemapper_georef::crs::ProjectedPoint;
    use geo::Contains;
    use geo_types::Point;

    #[test]
    fn the_point_clouds_are_off_until_the_person_turns_them_on() {
        assert!(!clouds_enabled(None));
        assert!(!clouds_enabled(Some("")));
        assert!(!clouds_enabled(Some("0")));
        assert!(!clouds_enabled(Some("no")));
        assert!(clouds_enabled(Some("1")));
        assert!(clouds_enabled(Some(" True ")));
        assert!(clouds_enabled(Some("YES")));
    }

    #[test]
    fn the_adapter_offers_the_point_clouds_only_when_they_are_on() {
        assert!(Belgium::with_clouds(&[], false).point_cloud().is_none());
        assert!(Belgium::with_clouds(&[], true).point_cloud().is_some());
        assert!(Belgium::with_clouds(&[], true).point_cloud_restricted());
        assert!(!Belgium::with_clouds(&[], true).buildings_restricted());
    }

    #[test]
    fn the_credit_of_brussels_names_the_licence_of_the_orthophotos() {
        assert!(CREDIT_BRUSSELS.contains("CC BY 4.0"), "{CREDIT_BRUSSELS}");
    }

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_country_and_not_its_neighbours() {
        let be = Belgium::new(&[]);
        for (name, lat, lon) in [
            ("Brussels", 50.85, 4.35),
            ("Antwerp", 51.22, 4.40),
            ("Ghent", 51.05, 3.72),
            ("Liège", 50.63, 5.57),
            ("Namur", 50.47, 4.87),
            ("Eupen", 50.63, 6.04),
            ("Arlon", 49.68, 5.81),
            ("Ostend", 51.22, 2.91),
            ("Baarle-Hertog", 51.44, 4.93),
        ] {
            assert!(be.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Breda", 51.59, 4.78),
            ("Maastricht", 50.85, 5.69),
            ("Aachen", 50.78, 6.08),
            ("Luxembourg", 49.61, 6.13),
            ("Lille", 50.63, 3.06),
            ("Sluis", 51.31, 3.39),
            ("London", 51.51, -0.13),
        ] {
            assert!(!be.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_position_belongs_to_the_region_it_lies_in() {
        let regions = regions(&outlines());
        for (name, lat, lon, region) in [
            ("Leuven", 50.879, 4.700, Territory::Flanders),
            ("Ghent", 51.054, 3.722, Territory::Flanders),
            ("Antwerp", 51.221, 4.400, Territory::Flanders),
            ("Brussels", 50.847, 4.357, Territory::Brussels),
            ("Ixelles", 50.833, 4.373, Territory::Brussels),
            ("Namur", 50.467, 4.867, Territory::Wallonia),
            ("Liège", 50.633, 5.567, Territory::Wallonia),
            ("Eupen", 50.628, 6.036, Territory::Wallonia),
            ("Mons", 50.454, 3.952, Territory::Wallonia),
        ] {
            let (e, n) = utm31(lat, lon);
            assert_eq!(regions.at(e, n), Some(region), "{name}");
        }
        let (e, n) = utm31(52.09, 5.12);
        assert_eq!(regions.at(e, n), None, "Utrecht");
    }

    #[test]
    fn an_area_in_two_regions_is_refused_with_both_named() {
        let regions = regions(&outlines());
        // Across the border of Flanders and Wallonia south of Leuven (Wavre lies in Wallonia).
        let (e, n) = utm31(50.76, 4.62);
        let area = BoundingBox {
            min_e: e - 1_500.0,
            min_n: n - 1_500.0,
            max_e: e + 1_500.0,
            max_n: n + 1_500.0,
        };
        let touched = regions.touched(&area);
        assert!(touched.len() >= 2, "{touched:?}");
        let message = regions.one(&area).unwrap_err().to_string();
        assert!(message.contains("more than one region"), "{message}");
        assert!(
            message.contains("Flanders") && message.contains("Wallonia"),
            "{message}"
        );
        // Inside one region the area is its region's.
        let (e, n) = utm31(50.879, 4.700);
        let leuven = BoundingBox {
            min_e: e - 300.0,
            min_n: n - 300.0,
            max_e: e + 300.0,
            max_n: n + 300.0,
        };
        assert_eq!(regions.one(&leuven).unwrap(), Territory::Flanders);
        // Abroad.
        let (e, n) = utm31(52.09, 5.12);
        let utrecht = BoundingBox {
            min_e: e - 300.0,
            min_n: n - 300.0,
            max_e: e + 300.0,
            max_n: n + 300.0,
        };
        assert!(
            regions
                .one(&utrecht)
                .unwrap_err()
                .to_string()
                .contains("outside Belgium")
        );
    }

    #[test]
    fn a_map_lies_in_zone_31_also_in_the_east_and_reads_the_extract_of_the_country() {
        let be = Belgium::new(&[]);
        for (lat, lon) in [(50.88, 4.70), (50.63, 6.04)] {
            assert_eq!(be.crs_for(LatLon { lat, lon }), Crs::Utm31);
        }
        assert_eq!(be.info().crs, Crs::Utm31);
        let osm = &be.info().osm;
        assert_eq!(osm.len(), 1);
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/belgium/belgium-latest.osm.pbf"
        );
        assert_eq!(osm[0].prefix, "be_");
        assert_eq!(osm[0].label, "Belgium");
    }

    #[test]
    fn requests_go_to_the_host_of_digitaal_vlaanderen_and_allowed_hosts_only() {
        let be = Belgium::new(&[]);
        let policy = be.policy().unwrap();
        for url in [
            "https://geo.api.vlaanderen.be/DHMV/wcs?SERVICE=WCS",
            "https://geo.api.vlaanderen.be/OMW/wms?SERVICE=WMS",
        ] {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        for url in ["https://example.org/x", "http://geo.api.vlaanderen.be/x"] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
        let allowed = Belgium::new(&["example.org".to_string()]);
        assert!(
            allowed
                .policy()
                .unwrap()
                .check_url("https://example.org/x")
                .is_ok()
        );
    }

    #[test]
    fn it_registers_as_belgium_of_the_country_be() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let be = Belgium::new(&[]);
        assert_eq!(be.info().id.as_str(), "belgium");
        assert_eq!(be.info().country, Country::Be);
        assert_eq!(be.info().names.en, "Belgium");
        assert_eq!(be.info().names.de, "Belgien");
        assert_eq!(
            be.declared().unwrap().hosts,
            [
                "geo.api.vlaanderen.be",
                "remotesensing.vlaanderen.be",
                "geoservices-urbis.irisnet.be",
                "geoservices-vector.irisnet.be",
                "geoservices.wallonie.be",
                "www.mercator.vlaanderen.be",
                "ows.environnement.brussels",
                "gis.urban.brussels"
            ]
        );
        let sources: Vec<_> = be.permit_sources().iter().map(|s| s.info().key).collect();
        assert_eq!(
            sources,
            [
                "vl-bestuur",
                "vl-natuur",
                "vl-erfgoed",
                "bxl-communes",
                "bxl-nature",
                "bxl-patrimoine",
                "wal-limites",
                "wal-nature",
                "wal-patrimoine"
            ]
        );
        assert_eq!(be.info().coverage, Coverage::Rasters);
        assert!(be.alkis().is_some());
        assert_eq!(be.rasters().unwrap().provider().id.as_str(), "belgium");
    }

    /// The area of a map of `bbox` (UTM 31) as the engine hands it over: the box itself and its
    /// envelope in EPSG:25833, which is wider because the two grids are turned by 9°.
    fn map_area(bbox: BoundingBox) -> FetchArea {
        let corners = [
            (bbox.min_e, bbox.min_n),
            (bbox.min_e, bbox.max_n),
            (bbox.max_e, bbox.min_n),
            (bbox.max_e, bbox.max_n),
        ]
        .map(|(easting, northing)| {
            Crs::Utm33
                .reproject(Crs::Utm31, ProjectedPoint { easting, northing })
                .unwrap()
        });
        let fold = |f: fn(f64, f64) -> f64, start: f64, of: fn(&ProjectedPoint) -> f64| {
            corners.iter().map(of).fold(start, f)
        };
        FetchArea {
            region_bbox: BoundingBox {
                min_e: fold(f64::min, f64::INFINITY, |p| p.easting),
                min_n: fold(f64::min, f64::INFINITY, |p| p.northing),
                max_e: fold(f64::max, f64::NEG_INFINITY, |p| p.easting),
                max_n: fold(f64::max, f64::NEG_INFINITY, |p| p.northing),
            },
            crs: Crs::Utm31,
            bbox,
        }
    }

    /// A map of 300 m around a position.
    fn window(lat: f64, lon: f64) -> FetchArea {
        let centre = Crs::Utm31.forward(LatLon { lat, lon });
        map_area(BoundingBox {
            min_e: centre.easting - 150.0,
            min_n: centre.northing - 150.0,
            max_e: centre.easting + 150.0,
            max_n: centre.northing + 150.0,
        })
    }

    /// A map of 2 km in Flanders that ends 300 m before Brussels (Dilbeek): rasters and the
    /// service of the buildings see one region, so the buildings come from the GRB. The box in
    /// EPSG:25833 and its envelope back in UTM 31 are 320 m wider on each side and reach into
    /// Brussels; deciding from them gave such a map the buildings of OpenStreetMap.
    #[test]
    fn a_map_close_to_another_region_but_wholly_in_one_takes_its_building_service() {
        let be = Belgium::new(&[]);
        let regions = be.rasters.inner.regions();
        let (mut east, north) = crate::rasters::utm31(50.845, 4.20);
        // Eastwards to the first position of Brussels along the whole height of the map.
        let flemish = |east: f64| {
            (-10..=10).all(|i| {
                regions.at(east, north + f64::from(i) * 100.0) == Some(Territory::Flanders)
            })
        };
        while flemish(east) {
            east += 10.0;
        }
        let bbox = BoundingBox {
            min_e: east - 2300.0,
            min_n: north - 1000.0,
            max_e: east - 300.0,
            max_n: north + 1000.0,
        };
        assert!(regions.wholly_in(&bbox, Territory::Flanders));
        let area = map_area(bbox);
        // The wider box does reach into Brussels: that is what the test is about.
        let wide = area.bbox_for(Crs::Utm33);
        assert!(wide.max_e - wide.min_e > 2250.0);
        assert!(!be.buildings_from_osm_in(&area));
        // 400 m further east the map itself reaches into Brussels.
        let across = map_area(BoundingBox {
            min_e: bbox.min_e + 400.0,
            max_e: bbox.max_e + 400.0,
            ..bbox
        });
        assert!(be.buildings_from_osm_in(&across));
    }

    #[test]
    fn the_buildings_come_from_the_service_of_the_region_and_from_osm_across_regions() {
        let be = Belgium::new(&[]);
        assert!(!be.buildings_from_osm_in(&window(50.879, 4.700)), "Leuven");
        assert!(!be.buildings_from_osm_in(&window(51.221, 4.400)), "Antwerp");
        assert!(
            !be.buildings_from_osm_in(&window(50.847, 4.357)),
            "Brussels"
        );
        assert!(!be.buildings_from_osm_in(&window(50.467, 4.867)), "Namur");
        // From Leuven (Flanders) south to Wavre (Wallonia): one area in two regions.
        let (north, south) = (window(50.879, 4.700).bbox, window(50.718, 4.610).bbox);
        let border = map_area(BoundingBox {
            min_e: north.min_e.min(south.min_e),
            min_n: south.min_n,
            max_e: north.max_e.max(south.max_e),
            max_n: north.max_n,
        });
        assert!(be.buildings_from_osm_in(&border));
        assert!(be.buildings_fall_back_to_osm());
    }
}
