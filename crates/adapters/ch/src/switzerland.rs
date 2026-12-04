// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `switzerland`: Switzerland as one region. Its boundary is that of Switzerland and
//! Liechtenstein in OpenStreetMap (relations 51701 and 1155955, ODbL, simplified to about 25 m;
//! ADR 0235); its one OSM extract is
//! the clipping polygon of Geofabrik for Switzerland, which reaches past the border and only
//! chooses the extract. Both are embedded as GeoJSON in WGS 84 and projected to EPSG:25833 once
//! on first use, as the engine expects every boundary (the map itself is made in UTM zone 32, in
//! which all of Switzerland lies). It gives the rasters of swisstopo
//! ([`crate::rasters::SwisstopoRasters`]) and the land cover of swissTLM3D
//! ([`crate::tlm::TlmLandCover`], ADR 0209) and the buildings; paths come from OpenStreetMap
//! (ADR 0208). The laser point clouds ([`crate::cloud`], ADR 0213) serve the vegetation. The
//! adapter asks the two hosts of the federal geoportal ([`HOSTS`]).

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
use geo_types::MultiPolygon;

use crate::cloud::SwisstopoClouds;
use crate::permits::PERMITS_HOST;
use crate::rasters::{DATA_HOST, PROVIDER, SwisstopoRasters, WMS, WMS_HOST};
use crate::tlm::TlmLandCover;

/// The id of the adapter.
pub const SWITZERLAND: &str = "switzerland";

/// The credit line of the data of swisstopo (terrain model, surface model, orthophoto), and the
/// text of the WMS the area page shows. The data are open government data of the Confederation
/// since 1 March 2021; the terms ask for the source and a note when the data were changed.
pub const CREDIT: &str = "© swisstopo";

/// The hosts the adapter asks besides what a person allowed: the tiles with the STAC API, the
/// WMS of the federal geoportal and its identify service for the permit notes (ADR 0221). The OSM extract comes through the core hosts, and the area page
/// asks the WMS itself, in the browser.
pub const HOSTS: [&str; 3] = [DATA_HOST, WMS_HOST, PERMITS_HOST];

/// The state borders of Switzerland and of Liechtenstein, which swisstopo covers with its models
/// and its vector data (Natural Earth 1:10 m), WGS 84.
const BOUNDARY: &str = include_str!("../data/switzerland.geojson");

/// The clipping polygon of the Geofabrik extract of Switzerland, WGS 84.
const EXTRACT_BOUNDARY: &str = include_str!("../data/extract.geojson");

/// The clipping polygon of the Geofabrik extract of Liechtenstein, WGS 84. The extract of
/// Switzerland leaves Liechtenstein out.
const EXTRACT_BOUNDARY_LI: &str = include_str!("../data/extract-liechtenstein.geojson");

/// The extracts of Geofabrik: the path without `-latest.osm.pbf`, and the size in MB at the time
/// of writing (checked 29 November 2026).
const EXTRACT: (&str, f64) = ("europe/switzerland/switzerland", 552.0);
const EXTRACT_LI: (&str, f64) = ("europe/liechtenstein/liechtenstein", 3.5);

/// The first geometry of an embedded GeoJSON feature in WGS 84, projected to EPSG:25833.
fn project(text: &str) -> MultiPolygon<f64> {
    let geojson: geojson::GeoJson = text.parse().expect("embedded boundary is GeoJSON");
    let geojson::GeoJson::Feature(feature) = geojson else {
        panic!("embedded boundary is a feature");
    };
    let geometry = feature.geometry.expect("embedded boundary has a geometry");
    let wgs84 =
        MultiPolygon::try_from(geometry.value).expect("embedded boundary is a MultiPolygon");
    wgs84.map_coords(|c| {
        let p = Crs::Utm33.forward(LatLon { lat: c.y, lon: c.x });
        geo_types::Coord {
            x: p.easting,
            y: p.northing,
        }
    })
}

/// Switzerland as one region.
pub struct Switzerland {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    land_cover: TlmLandCover,
    clouds: GuardedClouds,
    /// The protected areas of the Federal Office for the Environment (ADR 0221).
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
    extract: MultiPolygon<f64>,
    extract_li: MultiPolygon<f64>,
}

impl Switzerland {
    /// The adapter, held to the hosts of swisstopo ([`HOSTS`]) and to `allowed`, the hosts a
    /// person allowed for it (`freemapper adapters allow-host switzerland <host>`). The OSM
    /// extract comes from the engine, which asks Geofabrik itself.
    pub fn new(allowed: &[String]) -> Self {
        let mut policy = UrlPolicy::new(HOSTS).expect("the hosts are DNS names");
        for host in allowed {
            if let Ok(wider) = policy.clone().with_hosts([host.as_str()]) {
                policy = wider;
            }
        }
        let policy = policy.owned_by(Owner {
            adapter: SWITZERLAND.into(),
            name: "Switzerland".into(),
            remedy: Remedy::AllowHost,
        });
        Self {
            declared: Declared {
                revision: 2,
                hosts: HOSTS.iter().map(ToString::to_string).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 11, 30),
            },
            rasters: GuardedRasters {
                inner: SwisstopoRasters::new(),
                policy: policy.clone(),
            },
            land_cover: TlmLandCover {
                policy: policy.clone(),
            },
            clouds: GuardedClouds {
                inner: SwisstopoClouds::new(),
                policy: policy.clone(),
            },
            permits: crate::permits::sources(),
            policy,
            info: RegionInfo {
                id: AdapterId::built_in(SWITZERLAND),
                // The rasters are those of swisstopo ([`SwisstopoRasters`]).
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Switzerland".into(),
                    de: "Schweiz".into(),
                    pl: Some("Szwajcaria".into()),
                    cs: Some("Švýcarsko".into()),
                    fr: Some("Suisse".into()),
                    it: Some("Svizzera".into()),
                },
                // Switzerland lies between 6° and 10.5° E: zone 32 serves all of it.
                crs: Crs::Utm32,
                country: Country::Ch,
                // The rasters and the land cover of swisstopo; the buildings and paths are those
                // of OSM (ADR 0208, ADR 0209).
                coverage: Coverage::Full,
                object_id_prefix: None,
                osm: vec![
                    OsmExtractInfo {
                        geofabrik_path: EXTRACT.0.to_string(),
                        megabytes: EXTRACT.1,
                        label: "Switzerland".into(),
                        prefix: "switzerland_".into(),
                    },
                    OsmExtractInfo {
                        geofabrik_path: EXTRACT_LI.0.to_string(),
                        megabytes: EXTRACT_LI.1,
                        label: "Liechtenstein".into(),
                        prefix: "liechtenstein_".into(),
                    },
                ],
                credit_short: None,
                // The orthophoto the browser shows on the area page (swisstopo, open data).
                preview: Some(PreviewInfo {
                    wms: WMS.url.to_string(),
                    layer: WMS.layer.to_string(),
                    format: "image/jpeg".into(),
                    params: Vec::new(),
                    attribution: CREDIT.into(),
                    agency: "swisstopo".into(),
                }),
            },
            boundary: project(BOUNDARY),
            extract: project(EXTRACT_BOUNDARY),
            extract_li: project(EXTRACT_BOUNDARY_LI),
        }
    }
}

impl RegionAdapter for Switzerland {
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

    fn extract_boundary(&self, index: usize) -> Option<&MultiPolygon<f64>> {
        match index {
            0 => Some(&self.extract),
            1 => Some(&self.extract_li),
            _ => None,
        }
    }

    /// The credit of swisstopo for a project whose rasters came from it and holds a terrain
    /// model or an orthophoto.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        if used.rasters_from(PROVIDER) && (used.terrain.is_some() || used.orthophoto.is_some()) {
            vec![CreditLine::new(CREDIT)]
        } else {
            Vec::new()
        }
    }

    /// The land cover and the buildings of swissTLM3D.
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.land_cover)
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The estimate of [`SwisstopoRasters`] and the downloads of the land cover and the buildings.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let mut items = self.rasters.estimate(area, env);
        items.extend(crate::tlm::estimate_items(env.cache));
        items
    }

    fn crs_for(&self, _centre: LatLon) -> Crs {
        Crs::Utm32
    }

    /// The laser point clouds of swisstopo, converted into UTM 32 (ADR 0213).
    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        Some(&self.clouds)
    }

    /// The protected areas and federal inventories of the BAFU (ADR 0221).
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }
}

/// The point clouds of swisstopo with every request held to the hosts of the adapter's policy.
struct GuardedClouds {
    inner: SwisstopoClouds,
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

/// The rasters of swisstopo with every request held to the hosts of the adapter's policy: the
/// engine hands the backend a fetcher that knows no adapter, so the backend is wrapped here.
struct GuardedRasters {
    inner: SwisstopoRasters,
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

/// Adds the adapter of Switzerland to `registry`, with the hosts a person allowed for it, by
/// adapter id (as the states take them).
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(SWITZERLAND).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Switzerland::new(allowed)))
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use freemapper_adapter_api::credit::UsedSources;
    use geo::Contains;
    use geo_types::Point;

    fn utm(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_border_holds_swiss_places_and_leaves_the_neighbours_out() {
        let ch = Switzerland::new(&[]);
        for (name, lat, lon) in [
            ("Bern", 46.948, 7.447),
            ("Zürich", 47.377, 8.540),
            ("Genève", 46.204, 6.143),
            ("Lugano", 46.004, 8.951),
            ("Chur", 46.851, 9.532),
            ("Basel", 47.560, 7.589),
            ("Scuol", 46.797, 10.299),
            ("Vaduz", 47.141, 9.521),
            ("Balzers", 47.067, 9.503),
            ("Ruggell", 47.236, 9.532),
        ] {
            assert!(ch.boundary().contains(&utm(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Freiburg im Breisgau", 47.996, 7.849),
            ("Lörrach-Nord", 47.700, 7.650),
            ("Konstanz-Nord", 47.700, 9.170),
            ("Mailand", 45.464, 9.190),
            ("Annecy", 45.899, 6.129),
            ("Bregenz", 47.503, 9.747),
        ] {
            assert!(!ch.boundary().contains(&utm(lat, lon)), "{name}");
        }
    }

    #[test]
    fn the_extract_reaches_past_the_border() {
        let ch = Switzerland::new(&[]);
        let extract = ch.extract_boundary(0).expect("one extract");
        assert!(extract.contains(&utm(46.948, 7.447)));
        assert!(ch.extract_boundary(2).is_none());
        assert_eq!(
            ch.info().osm[0].url(),
            "https://download.geofabrik.de/europe/switzerland/switzerland-latest.osm.pbf"
        );
    }

    #[test]
    fn liechtenstein_has_its_own_extract_that_holds_its_places_and_not_the_swiss_ones() {
        let ch = Switzerland::new(&[]);
        let extract = ch.extract_boundary(1).expect("a second extract");
        assert!(extract.contains(&utm(47.141, 9.521)), "Vaduz");
        assert!(!extract.contains(&utm(46.948, 7.447)), "Bern");
        assert!(
            !ch.extract_boundary(0)
                .unwrap()
                .contains(&utm(47.141, 9.521))
        );
        assert_eq!(
            ch.info().osm[1].url(),
            "https://download.geofabrik.de/europe/liechtenstein/liechtenstein-latest.osm.pbf"
        );
    }

    #[test]
    fn the_region_is_named_in_the_four_languages_of_the_country_and_more() {
        let names = Switzerland::new(&[]).info().names.clone();
        assert_eq!(names.in_lang("en"), "Switzerland");
        assert_eq!(names.in_lang("de"), "Schweiz");
        assert_eq!(names.in_lang("fr"), "Suisse");
        assert_eq!(names.in_lang("it"), "Svizzera");
        assert_eq!(names.in_lang("cs"), "Švýcarsko");
        assert_eq!(names.in_lang("pl"), "Szwajcaria");
    }

    #[test]
    fn it_maps_with_rasters_land_cover_and_buildings_of_swisstopo() {
        let ch = Switzerland::new(&[]);
        assert_eq!(ch.info().crs, Crs::Utm32);
        assert_eq!(ch.info().country, Country::Ch);
        assert_eq!(ch.info().coverage, Coverage::Full);
        assert!(ch.alkis().is_some());
        // The buildings are those of swissTLM3D, not of OpenStreetMap.
        assert!(!ch.buildings_from_osm());
        assert!(ch.rasters().is_some());
    }

    #[test]
    fn the_adapter_asks_the_three_hosts_of_the_geoportal_and_those_a_person_allowed() {
        let plain = Switzerland::new(&[]);
        assert_eq!(
            plain.declared().unwrap().hosts,
            ["data.geo.admin.ch", "wms.geo.admin.ch", "api3.geo.admin.ch"]
        );
        assert_eq!(plain.declared().unwrap().revision, 2);
        let policy = plain.policy().unwrap();
        assert!(
            policy
                .check_url("https://data.geo.admin.ch/api/stac/v0.9/collections")
                .is_ok()
        );
        assert!(
            policy
                .check_url("https://wms.geo.admin.ch/?SERVICE=WMS")
                .is_ok()
        );
        assert!(
            policy
                .check_url("https://api3.geo.admin.ch/rest/services/api/MapServer/identify")
                .is_ok()
        );
        let keys: Vec<_> = plain
            .permit_sources()
            .iter()
            .map(|s| s.info().key)
            .collect();
        assert_eq!(
            keys,
            [
                "bafu-protected-areas",
                "swisstopo-boundaries",
                "federal-heritage"
            ]
        );
        assert!(policy.check_url("https://example.org/x").is_err());
        let wider = Switzerland::new(&["mirror.example.org".to_string()]);
        assert!(
            wider
                .policy()
                .unwrap()
                .check_url("https://mirror.example.org/x")
                .is_ok()
        );
    }

    #[test]
    fn the_guarded_rasters_give_the_estimate_of_the_backend() {
        let ch = Switzerland::new(&[]);
        let bbox = BoundingBox {
            min_e: 380_000.0,
            min_n: 5_200_000.0,
            max_e: 381_000.0,
            max_n: 5_201_000.0,
        };
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let items = ch.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 5, "{items:?}");
        assert!(items[3].what.contains("land cover") && items[3].what.contains("swissTLM3D"));
        assert!(items[4].what.contains("buildings") && items[4].what.contains("swissTLM3D"));
    }

    #[test]
    fn the_credit_comes_with_the_rasters_of_swisstopo_that_the_project_holds() {
        use freemapper_adapter_api::records::{AdapterId, WcsRecord, WmsRecord};
        let ch = Switzerland::new(&[]);
        assert!(ch.attribution(&UsedSources::default()).is_empty());
        let terrain = WcsRecord {
            source: None,
            fetched: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            bbox: [0.0; 4],
            date: None,
        };
        let orthophoto = WmsRecord {
            flight: None,
            flight_label: None,
            fetched: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            bbox: [0.0; 4],
        };
        let swisstopo = || Some(AdapterId::built_in(PROVIDER));
        let credited = vec![CreditLine::new(CREDIT)];
        let with_terrain = UsedSources {
            raster_provider: swisstopo(),
            terrain: Some(&terrain),
            ..UsedSources::default()
        };
        assert_eq!(ch.attribution(&with_terrain), credited);
        let with_orthophoto = UsedSources {
            raster_provider: swisstopo(),
            orthophoto: Some(&orthophoto),
            ..UsedSources::default()
        };
        assert_eq!(ch.attribution(&with_orthophoto), credited);
        // The provider alone, with nothing stored from it.
        let nothing = UsedSources {
            raster_provider: swisstopo(),
            ..UsedSources::default()
        };
        assert!(ch.attribution(&nothing).is_empty());
        // Rasters stored, but of another provider.
        let foreign = UsedSources {
            raster_provider: Some(AdapterId::built_in("gugik")),
            terrain: Some(&terrain),
            orthophoto: Some(&orthophoto),
            ..UsedSources::default()
        };
        assert!(ch.attribution(&foreign).is_empty());
    }

    /// The guarded rasters of the adapter pass the fetch on to the backend, over the hosts of the
    /// adapter's policy.
    #[test]
    fn the_guarded_rasters_store_the_three_rasters_through_the_hosts_of_the_policy() {
        use crate::rasters::testing::{TestProject, served};
        let ch = Switzerland::new(&[]);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(&scratch.path().join("project"));
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let regions = Registry::new();
        let mut progress = |_| {};
        let fetcher = served();
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: freemapper_adapter_api::fetch::FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let area = crate::rasters::testing::area();
        ch.rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &area)
            .unwrap();
        for file in ["dgm1.tif", "dom1.tif", "orthophoto-wms.jpg"] {
            assert!(project.dir.join("data").join(file).exists(), "{file}");
        }
    }

    #[test]
    fn it_offers_point_clouds_in_the_crs_of_its_maps_and_asks_only_its_hosts_for_them() {
        use crate::cloud::COLLECTION;
        use crate::rasters::STAC_API;
        let ch = Switzerland::new(&[]);
        let clouds = ch.point_cloud().expect("point clouds");
        assert_eq!(clouds.info().epsg, ch.info().crs.epsg());
        assert_eq!(clouds.info().id.as_str(), "swisstopo");
        // A tile whose address lies on a host the adapter does not ask is left out, with a
        // warning, as every tile that fails; the estimate is that of the backend.
        let fetcher = freemapper_adapter_api::testing::MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={COLLECTION}"),
            br#"{"type":"FeatureCollection","links":[],"features":[
                {"id":"swisssurface3d_2023_2599-1198","collection":"x",
                 "properties":{"datetime":"2023-01-01T00:00:00Z"},
                 "assets":{"a_2056_5728.las.zip":{"href":"https://example.org/tile.las.zip"}}}]}"#
                .to_vec(),
        );
        fetcher.insert("https://example.org/tile.las.zip", b"never asked".to_vec());
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let regions = Registry::new();
        let mut notes = Vec::new();
        let mut progress = |n: freemapper_adapter_api::note::Note| notes.push(n.id().to_string());
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: freemapper_adapter_api::fetch::FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let c = freemapper_georef::crs::Crs::Utm32.forward(freemapper_georef::crs::LatLon {
            lat: 46.9511,
            lon: 7.4386,
        });
        let bbox = BoundingBox {
            min_e: c.easting - 50.0,
            min_n: c.northing - 50.0,
            max_e: c.easting + 50.0,
            max_n: c.northing + 50.0,
        };
        let tiles = clouds.fetch(&mut env, &bbox).unwrap();
        assert!(tiles.is_empty());
        assert!(
            notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped"),
            "{notes:?}"
        );
        let items = clouds.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert!(!items.is_empty() && items.iter().all(|i| i.what.contains("point cloud")));
        // The record of a tile the cache does not have has no file.
        let record = PointCloudRecord {
            tile: "swisssurface3d_2023_2599-1198".to_string(),
            url: String::new(),
            published: None,
        };
        assert!(clouds.cached(&cache, &record).is_none());
        // One that it has is found.
        let dir = scratch.path().join("cache/swisstopo/pointcloud");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("swisssurface3d_2023_2599-1198.laz"), b"x").unwrap();
        assert_eq!(
            clouds.cached(&cache, &record),
            Some(dir.join("swisssurface3d_2023_2599-1198.laz"))
        );
    }

    #[test]
    fn the_adapter_is_registered_once() {
        let mut registry = Registry::new();
        register(&mut registry).unwrap();
        assert!(registry.get(SWITZERLAND).is_some());
        assert!(register(&mut registry).is_err());
    }
}
