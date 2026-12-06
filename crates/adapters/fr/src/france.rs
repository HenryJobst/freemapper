// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `france`: metropolitan France and Corsica as one region. The outline is OSM
//! relation 1403916 with the territorial waters (ODbL), the OSM extracts are the 22 regional ones of
//! Geofabrik. Both are embedded as GeoJSON in WGS 84 and projected to EPSG:25833.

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
use geojson::{Feature, FeatureCollection, GeoJson};

use crate::cadastre::FrCadastre;
use crate::cloud::IgnClouds;
use crate::permits;
use crate::rasters::{IgnRasters, ORTHOPHOTO_LAYER, PROVIDER, WMS_URL};

/// The id of the adapter.
pub const FRANCE: &str = "france";

/// The Geoplateforme of IGN, the only host of the data.
pub const HOST: &str = "data.geopf.fr";

/// The outline of metropolitan France and Corsica, WGS 84.
const OUTLINE: &str = include_str!("../data/france.geojson");

/// The clipping polygons of the regional Geofabrik extracts, WGS 84, with their paths and sizes
/// (checked 4 December 2026).
const EXTRACTS: &str = include_str!("../data/extracts.geojson");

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
        prefix: format!("fr-{}_", string("id")),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

/// France as one region.
pub struct France {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    cadastre: FrCadastre,
    clouds: [GuardedClouds; 3],
    boundary: MultiPolygon<f64>,
    extracts: Vec<MultiPolygon<f64>>,
    permits: Vec<Box<dyn PermitSource>>,
}

impl France {
    /// The adapter, held to [`HOST`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        let mut policy = UrlPolicy::new([HOST]).expect("the host is a DNS name");
        for host in allowed {
            if let Ok(wider) = policy.clone().with_hosts([host.as_str()]) {
                policy = wider;
            }
        }
        let policy = policy.owned_by(Owner {
            adapter: FRANCE.into(),
            name: "France".into(),
            remedy: Remedy::AllowHost,
        });
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let extracts: FeatureCollection = EXTRACTS.parse().expect("the extracts are GeoJSON");
        let id = AdapterId::built_in(FRANCE);
        Self {
            info: RegionInfo {
                id: id.clone(),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "France".into(),
                    de: "Frankreich".into(),
                    pl: Some("Francja".into()),
                    cs: Some("Francie".into()),
                    fr: Some("France".into()),
                    it: Some("Francia".into()),
                },
                // The zone most of the country lies in; `crs_for` picks the one of an area.
                crs: Crs::Utm31,
                country: Country::Fr,
                coverage: Coverage::Full,
                object_id_prefix: None,
                osm: extracts.features.iter().map(extract_info).collect(),
                credit_short: None,
                preview: Some(PreviewInfo {
                    wms: WMS_URL.to_string(),
                    layer: ORTHOPHOTO_LAYER.to_string(),
                    format: "image/jpeg".into(),
                    params: Vec::new(),
                    attribution: "© IGN (Licence Ouverte 2.0)".into(),
                    agency: "IGN".into(),
                }),
            },
            declared: Declared {
                revision: 1,
                hosts: vec![HOST.to_string()],
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 4),
            },
            rasters: GuardedRasters {
                inner: IgnRasters::new(),
                policy: policy.clone(),
            },
            cadastre: FrCadastre {
                policy: policy.clone(),
            },
            // The zone of most of the country first.
            clouds: [Crs::Utm31, Crs::Utm30, Crs::Utm32].map(|crs| GuardedClouds {
                inner: IgnClouds::new(crs),
                crs,
                policy: policy.clone(),
            }),
            policy,
            boundary: projected(&outline),
            extracts: extracts.features.iter().map(projected).collect(),
            permits: permits::sources(),
        }
    }
}

impl RegionAdapter for France {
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
        self.extracts.get(index)
    }

    fn crs_for(&self, centre: LatLon) -> Crs {
        Crs::for_position(centre)
    }

    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        Some(&self.clouds[0])
    }

    /// One backend per zone: the clouds are converted into the CRS of the map (ADR 0236).
    fn point_cloud_in(&self, crs: Crs) -> Option<&dyn PointCloudBackend> {
        self.clouds
            .iter()
            .find(|clouds| clouds.crs == crs)
            .map(|clouds| clouds as &dyn PointCloudBackend)
    }

    /// The Licence Ouverte asks for the source and the date of the data; the services name no
    /// date of their last update, so the line gives the day the data were read.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        let ours = used.rasters_from(PROVIDER);
        // The parcels of the RPG, among the stored objects, are ASP's data that IGN distributes.
        let who = if used.has_alkis_of(FRANCE) {
            "IGN, ASP"
        } else {
            "IGN"
        };
        let rasters = [
            used.terrain.map(|r| r.fetched),
            used.orthophoto.map(|r| r.fetched),
        ];
        rasters
            .into_iter()
            .flatten()
            .filter(|_| ours)
            .chain(used.alkis_fetches(FRANCE))
            .max()
            .map(|day| CreditLine::new(format!("© {who} (Licence Ouverte 2.0), {day}")))
            .into_iter()
            .collect()
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cadastre)
    }

    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.rasters.estimate(area, env)
    }
}

/// The rasters of IGN with every request held to the hosts of the adapter's policy: the engine
/// hands the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: IgnRasters,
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

/// The point clouds of one zone with every request held to the hosts of the adapter's policy.
struct GuardedClouds {
    inner: IgnClouds,
    crs: Crs,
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

/// Adds the adapter of France to `registry`, with the hosts a person allowed for it, by adapter id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(FRANCE).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(France::new(allowed)))
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::credit::AlkisUse;
    use freemapper_adapter_api::records::WcsRecord;
    use freemapper_adapter_api::registry::Registry;
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_france_and_corsica_and_nothing_else() {
        let france = France::new(&[]);
        for (lat, lon) in [
            (48.857, 2.352),
            (48.39, -4.49),
            (48.575, 7.75),
            (41.92, 8.74),
        ] {
            assert!(france.boundary().contains(&at(lat, lon)), "{lat} {lon}");
        }
        for (lat, lon) in [(46.20, 6.14), (50.85, 4.35), (4.92, -52.31), (51.5, -0.12)] {
            assert!(!france.boundary().contains(&at(lat, lon)), "{lat} {lon}");
        }
    }

    /// A map of a harbour or a beach reaches onto the sea: the outline holds the coastal waters.
    #[test]
    fn the_outline_holds_the_waters_along_the_coast() {
        let france = France::new(&[]);
        for (name, lat, lon) in [
            ("Rade de Brest", 48.370, -4.480),
            ("off Marseille", 43.280, 5.320),
            ("off Ajaccio", 41.910, 8.760),
            ("off Biarritz", 43.490, -1.580),
        ] {
            assert!(france.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn the_zone_follows_the_centre_of_the_area() {
        let france = France::new(&[]);
        let zone = |lat, lon| france.crs_for(LatLon { lat, lon });
        assert_eq!(zone(48.39, -4.49), Crs::Utm30);
        assert_eq!(zone(48.857, 2.352), Crs::Utm31);
        assert_eq!(zone(48.575, 7.75), Crs::Utm32);
        assert_eq!(zone(41.92, 8.74), Crs::Utm32);
    }

    #[test]
    fn each_of_the_22_extracts_has_its_polygon() {
        let france = France::new(&[]);
        let osm = &france.info().osm;
        assert_eq!(osm.len(), 22);
        for index in 0..osm.len() {
            assert!(france.extract_boundary(index).is_some(), "{index}");
        }
        assert!(france.extract_boundary(22).is_none());
        let paris = at(48.857, 2.352);
        let held: Vec<&str> = (0..osm.len())
            .filter(|&i| france.extract_boundary(i).unwrap().contains(&paris))
            .map(|i| osm[i].geofabrik_path.as_str())
            .collect();
        assert_eq!(held, ["europe/france/ile-de-france/ile-de-france"]);
        let idf = osm
            .iter()
            .find(|o| o.geofabrik_path.ends_with("/ile-de-france"))
            .unwrap();
        assert_eq!(idf.prefix, "fr-ile-de-france_");
        assert!(idf.megabytes > 100.0);
    }

    #[test]
    fn requests_go_to_the_geoplateforme_and_to_allowed_hosts_only() {
        let france = France::new(&[]);
        let policy = france.policy().unwrap();
        assert!(policy.check_url("https://data.geopf.fr/wfs/ows").is_ok());
        assert!(policy.check_url("https://example.org/x").is_err());
        let allowed = France::new(&["example.org".to_string()]);
        assert!(
            allowed
                .policy()
                .unwrap()
                .check_url("https://example.org/x")
                .is_ok()
        );
    }

    #[test]
    fn the_credit_names_ign_the_licence_and_the_day_the_data_were_read() {
        let france = France::new(&[]);
        assert!(france.attribution(&UsedSources::default()).is_empty());
        let record = WcsRecord {
            source: None,
            fetched: chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
            bbox: [0.0; 4],
            date: None,
        };
        let used = UsedSources {
            raster_provider: Some(AdapterId::built_in(PROVIDER)),
            terrain: Some(&record),
            ..UsedSources::default()
        };
        let lines = france.attribution(&used);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "© IGN (Licence Ouverte 2.0), 2026-12-04");
        assert!(france.alkis().is_some());
        assert_eq!(france.info().coverage, Coverage::Full);
        let vectors = UsedSources {
            alkis: vec![AlkisUse {
                regions: vec![AdapterId::built_in(FRANCE)],
                fetched: chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            }],
            ..UsedSources::default()
        };
        assert_eq!(
            france.attribution(&vectors)[0].text,
            "© IGN, ASP (Licence Ouverte 2.0), 2026-12-05"
        );
    }

    #[test]
    fn it_has_rasters_an_estimate_and_a_preview_of_the_orthophoto() {
        let france = France::new(&[]);
        assert_eq!(france.info().provider.as_str(), PROVIDER);
        assert_eq!(
            france.rasters().unwrap().provider().terrain_source,
            "ign-lidar-hd"
        );
        let preview = france.info().preview.as_ref().unwrap();
        assert_eq!(preview.layer, "ORTHOIMAGERY.ORTHOPHOTOS");
        assert_eq!(preview.agency, "IGN");
    }

    #[test]
    fn it_registers_as_france_of_the_country_fr() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let france = France::new(&[]);
        assert_eq!(france.info().id.as_str(), FRANCE);
        assert_eq!(france.info().country, Country::Fr);
        assert_eq!(Country::Fr.code(), "fr");
        assert_eq!(france.info().names.de, "Frankreich");
    }

    #[test]
    fn point_clouds_come_in_the_zone_of_the_map_and_only_from_its_hosts() {
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::testing::MapFetcher;

        let france = France::new(&[]);
        for crs in [Crs::Utm30, Crs::Utm31, Crs::Utm32] {
            let clouds = france.point_cloud_in(crs).expect("point clouds");
            assert_eq!(clouds.info().epsg, crs.epsg());
            assert_eq!(clouds.info().source, "ign-lidar-hd");
        }
        assert!(france.point_cloud_in(Crs::Utm33).is_none());
        assert_eq!(france.point_cloud().unwrap().info().epsg, Crs::Utm31.epsg());

        // The index names a tile on a host the adapter does not know: it is not asked.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://data.geopf.fr/wfs/ows?",
            br#"{"features":[{"properties":{"coordonnees_nw":"0652-6862",
            "date_edition":"2025-01-21Z","url_npl":"https://example.org/x.copc.laz"}}]}"#
                .to_vec(),
        );
        fetcher.insert("https://example.org/x.copc.laz", b"x".to_vec());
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
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        // 200 m around 48.857 N, 2.352 E (Paris), in the tile 0652-6862.
        let c = Crs::Utm31.forward(LatLon {
            lat: 48.857,
            lon: 2.352,
        });
        let bbox = BoundingBox {
            min_e: c.easting - 100.0,
            min_n: c.northing - 100.0,
            max_e: c.easting + 100.0,
            max_n: c.northing + 100.0,
        };
        let clouds = france.point_cloud_in(Crs::Utm31).unwrap();
        assert!(clouds.fetch(&mut env, &bbox).unwrap().is_empty());
        let area = EstimateArea {
            bbox_25833: BoundingBox {
                min_e: Crs::Utm33
                    .forward(LatLon {
                        lat: 48.857,
                        lon: 2.352,
                    })
                    .easting,
                min_n: Crs::Utm33
                    .forward(LatLon {
                        lat: 48.857,
                        lon: 2.352,
                    })
                    .northing,
                max_e: Crs::Utm33
                    .forward(LatLon {
                        lat: 48.857,
                        lon: 2.352,
                    })
                    .easting
                    + 10.0,
                max_n: Crs::Utm33
                    .forward(LatLon {
                        lat: 48.857,
                        lon: 2.352,
                    })
                    .northing
                    + 10.0,
            },
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
        };
        assert!(
            !clouds
                .estimate(&area, &EstimateEnv { cache: &cache })
                .is_empty()
        );
        let record = PointCloudRecord {
            tile: "0652-6862_2025-01-21".into(),
            url: String::new(),
            published: None,
        };
        assert_eq!(clouds.cached(&cache, &record), None);
        let held = scratch
            .path()
            .join("ign/pointcloud/25831/0652-6862_2025-01-21.laz");
        std::fs::create_dir_all(held.parent().unwrap()).unwrap();
        std::fs::write(&held, b"x").unwrap();
        assert_eq!(clouds.cached(&cache, &record), Some(held));
        assert!(
            notes.contains(&"warning-point-cloud-unavailable-skipped".to_string()),
            "{notes:?}"
        );
        assert!(
            !fetcher
                .log
                .borrow()
                .iter()
                .any(|u| u.contains("example.org"))
        );
    }
}
