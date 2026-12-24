// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `norway`: the country as one region. The outline is the boundary of Norway in
//! OpenStreetMap (relation 2978650: the mainland, Svalbard and Jan Mayen, territorial waters
//! included), simplified and embedded as GeoJSON in WGS 84. A map lies in UTM zone 32, 33, 34 or
//! 35 by its centre (west of 12° E, up to 18° E, up to 24° E, east of that). The terrain and surface model come from the
//! WCS of Kartverket, which reprojects to the zone; buildings, land use and paths from
//! OpenStreetMap, since the FKB vectors are Norge digitalt data and the orthophoto needs a GeoID
//! account.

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

use crate::rasters::{KartverketRasters, PROVIDER};

/// The id of the adapter.
pub const NORWAY: &str = "norway";

/// The host of the data: the WCS of the height models.
pub const HOSTS: [&str; 3] = [
    "wcs.geonorge.no",
    "wfs.geonorge.no",
    "kart.miljodirektoratet.no",
];

/// The credit of the data.
pub const CREDIT: &str = "Kilde: Kartverket (CC BY 4.0)";

/// The outline of the country with its OSM extract, WGS 84.
const OUTLINE: &str = include_str!("../data/norway.geojson");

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
        prefix: "no_".to_string(),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

/// The zone of a map by its centre.
fn zone(centre: LatLon) -> Crs {
    if centre.lon < 12.0 {
        Crs::Utm32
    } else if centre.lon < 18.0 {
        Crs::Utm33
    } else if centre.lon < 24.0 {
        Crs::Utm34
    } else {
        Crs::Utm35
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
        adapter: NORWAY.into(),
        name: "Norway".into(),
        remedy: Remedy::AllowHost,
    })
}

/// Norway as one region.
pub struct Norway {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
}

impl Norway {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let policy = policy(allowed);
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(NORWAY),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Norway".into(),
                    de: "Norwegen".into(),
                    pl: Some("Norwegia".into()),
                    cs: Some("Norsko".into()),
                    fr: Some("Norvège".into()),
                    it: Some("Norvegia".into()),
                },
                crs: Crs::Utm33,
                country: Country::No,
                // The rasters; buildings and land use come from OSM.
                coverage: Coverage::Rasters,
                object_id_prefix: None,
                osm: vec![extract_info(&outline)],
                credit_short: Some("Kilde: Kartverket (CC BY 4.0)".into()),
                preview: None,
            },
            declared: Declared {
                revision: 2,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 22),
            },
            rasters: GuardedRasters {
                inner: KartverketRasters::new(),
                policy: policy.clone(),
            },
            permits: crate::permits::sources(),
            policy,
            boundary: projected(&outline),
        }
    }
}

impl RegionAdapter for Norway {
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

    fn crs_for(&self, centre: LatLon) -> Crs {
        zone(centre)
    }

    /// The protected areas of the Miljødirektoratet (ADR 0275).
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        None
    }

    /// The FKB vectors are Norge digitalt data: the buildings come from OpenStreetMap.
    fn buildings_from_osm(&self) -> bool {
        true
    }

    /// One line when the project holds a height model of Kartverket, with the newest day of a
    /// download.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        if !used.rasters_from(PROVIDER) {
            return Vec::new();
        }
        [
            used.terrain.map(|r| r.fetched),
            used.surface.map(|r| r.fetched),
        ]
        .into_iter()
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

/// The rasters of Kartverket with every request held to the hosts of the adapter's policy: the
/// engine hands the backend a fetcher that knows no adapter.
struct GuardedRasters {
    inner: KartverketRasters,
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

/// Adds the adapter of Norway to `registry`, with the hosts a person allowed for it, by adapter
/// id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(NORWAY).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Norway::new(allowed)))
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
    fn the_outline_holds_the_country_and_not_its_neighbours() {
        let no = Norway::new(&[]);
        for (name, lat, lon) in [
            ("Oslo", 59.91, 10.75),
            ("Bergen", 60.39, 5.32),
            ("Trondheim", 63.43, 10.40),
            ("Tromsø", 69.65, 18.96),
            ("Kirkenes", 69.73, 30.05),
            ("Kristiansand", 58.15, 8.00),
            ("Longyearbyen", 78.22, 15.63),
        ] {
            assert!(no.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Stockholm", 59.33, 18.07),
            ("Gothenburg", 57.71, 11.97),
            ("Kiruna", 67.86, 20.23),
            ("Helsinki", 60.17, 24.94),
            ("Copenhagen", 55.68, 12.57),
            ("Murmansk", 68.97, 33.09),
        ] {
            assert!(!no.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    #[test]
    fn a_map_lies_in_the_zone_of_its_centre() {
        let no = Norway::new(&[]);
        for ((lat, lon), crs) in [
            ((59.91, 10.75), Crs::Utm32),
            ((60.39, 5.32), Crs::Utm32),
            ((63.43, 11.99), Crs::Utm32),
            ((63.43, 12.0), Crs::Utm33),
            ((67.28, 14.40), Crs::Utm33),
            ((69.0, 17.99), Crs::Utm33),
            ((69.65, 18.0), Crs::Utm34),
            ((69.65, 23.99), Crs::Utm34),
            ((69.65, 24.0), Crs::Utm35),
            ((69.73, 30.05), Crs::Utm35),
        ] {
            assert_eq!(no.crs_for(LatLon { lat, lon }), crs, "{lon}");
        }
        assert_eq!(no.info().crs, Crs::Utm33);
    }

    #[test]
    fn the_extract_is_that_of_norway_and_buildings_come_from_osm() {
        let no = Norway::new(&[]);
        let osm = &no.info().osm;
        assert_eq!(osm.len(), 1);
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/norway/norway-latest.osm.pbf"
        );
        assert_eq!(osm[0].prefix, "no_");
        assert!(no.buildings_from_osm());
        assert!(no.alkis().is_none());
        assert!(no.info().preview.is_none());
    }

    #[test]
    fn requests_go_to_the_wcs_of_kartverket_and_allowed_hosts_only() {
        let no = Norway::new(&[]);
        let policy = no.policy().unwrap();
        assert!(
            policy
                .check_url("https://wcs.geonorge.no/skwms1/wcs.hoyde-dtm_somlos?service=WCS")
                .is_ok()
        );
        for url in [
            "https://example.org/x",
            "http://wcs.geonorge.no/x",
            "https://wms.geonorge.no/skwms1/wms.nib",
        ] {
            assert!(policy.check_url(url).is_err(), "{url}");
        }
        let wider = Norway::new(&["wms.geonorge.no".to_string()]);
        assert!(
            wider
                .policy()
                .unwrap()
                .check_url("https://wms.geonorge.no/x")
                .is_ok()
        );
    }

    #[test]
    fn it_registers_as_norway_of_the_country_no() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let no = Norway::new(&[]);
        assert_eq!(no.info().id.as_str(), "norway");
        assert_eq!(no.info().country, Country::No);
        assert_eq!(no.info().names.de, "Norwegen");
        let keys: Vec<_> = no.permit_sources().iter().map(|s| s.info().key).collect();
        assert_eq!(keys, ["md-naturvern", "kartverket-administrative-enheter"]);
        assert_eq!(
            no.declared().unwrap().hosts,
            [
                "wcs.geonorge.no",
                "wfs.geonorge.no",
                "kart.miljodirektoratet.no"
            ]
        );
        assert_eq!(no.rasters().unwrap().provider().id.as_str(), "kartverket");
    }

    #[test]
    fn the_credit_names_the_agency_and_the_newest_day() {
        use freemapper_adapter_api::records::WcsRecord;
        let no = Norway::new(&[]);
        assert!(no.attribution(&UsedSources::default()).is_empty());
        let record = |d| WcsRecord {
            source: None,
            fetched: chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap(),
            bbox: [0.0; 4],
            date: None,
        };
        let (terrain, surface) = (record(22), record(24));
        let used = UsedSources {
            raster_provider: Some(AdapterId::built_in(PROVIDER)),
            terrain: Some(&terrain),
            surface: Some(&surface),
            ..UsedSources::default()
        };
        let lines: Vec<_> = no.attribution(&used).into_iter().map(|l| l.text).collect();
        assert_eq!(lines, ["Kilde: Kartverket (CC BY 4.0), 2026-12-24"]);
    }

    #[test]
    fn the_adapter_and_its_guarded_backend_estimate_the_two_models() {
        use freemapper_adapter_api::cache::CacheDir;
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let b = BoundingBox {
            min_e: 1000.0,
            min_n: 500.0,
            max_e: 3000.0,
            max_n: 1500.0,
        };
        let area = EstimateArea {
            bbox_25833: b,
            map_bbox: b,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
        };
        let env = EstimateEnv { cache: &cache };
        let no = Norway::new(&[]);
        assert_eq!(no.estimate(&area, &env).len(), 2);
        let backend = no.rasters().expect("a raster backend");
        assert_eq!(backend.estimate(&area, &env).len(), 2);
    }

    #[test]
    fn the_guarded_backend_fetches_through_the_policy() {
        use crate::rasters::tests::{TestProject, area};
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::note::Note;
        use freemapper_adapter_api::registry::Registry;
        use freemapper_adapter_api::testing::MapFetcher;
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let regions = Registry::new();
        let mut project = TestProject {
            dir: dir.path().to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let fetcher = MapFetcher::default();
        let mut progress = |_: Note| {};
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        // The fetcher knows no answer: the terrain model is required, so the fetch fails.
        let no = Norway::new(&[]);
        let backend = no.rasters().expect("a raster backend");
        assert!(backend.fetch(&mut env, &mut project, &area()).is_err());
    }
}
