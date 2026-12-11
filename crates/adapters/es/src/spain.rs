// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `spain`: mainland Spain, the Balearic and the Canary Islands as one region. The
//! outline and the OSM extracts are the 17 regional ones of Geofabrik (16 under `europe/spain`, the
//! Canary Islands under `africa`), embedded as GeoJSON in WGS 84 and projected to EPSG:25833. Maps
//! on the Canary Islands lie in zone 28 (EPSG:25828), the others in zone 29, 30 or 31.
//! The buildings come from the national and regional cadastres ([`EsCadastre`]), land use
//! from OSM ([`Coverage::Rasters`]), and the terrain and orthophoto from IGN.

use std::collections::BTreeMap;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError, Remedy};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_adapter_api::info::{
    Country, Coverage, Declared, Names, OsmExtractInfo, PreviewInfo, RegionInfo,
};
use freemapper_adapter_api::policy::{Owner, PolicyFetcher, UrlPolicy};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, ManualRasterFile, ProviderInfo, RasterArea, RasterBackend,
    StoredRasters,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
use geo::MapCoords;
use geo_types::{Coord, MultiPolygon};
use geojson::{Feature, FeatureCollection, GeoJson};

use crate::cadastre::{self, EsCadastre};
use crate::rasters::{IgnRasters, ORTHOPHOTO_LAYER, PROVIDER, WMS_URL};

/// The id of the adapter.
pub const SPAIN: &str = "spain";

/// The hosts of the elevation service, orthophoto, building cadastres and manual elevation files.
pub const HOSTS: [&str; 8] = [
    "servicios.idee.es",
    "www.ign.es",
    "ovc.catastro.meh.es",
    "inspire.navarra.es",
    "geo.araba.eus",
    "b5m.gipuzkoa.eus",
    "geo.bizkaia.eus",
    crate::manual::HOST,
];

/// The outline of the mainland and the Balearic Islands, and that of the Canary Islands, WGS 84
/// (coarse: each holds the sea between its islands).
const OUTLINE: &str = include_str!("../data/spain.geojson");

/// The clipping polygons of the regional Geofabrik extracts, WGS 84, with their paths and sizes.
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
        prefix: format!("es-{}_", string("id")),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

/// Provincial outlines from Instituto Geográfico Nacional (CC BY 4.0 ign.es).
fn regional_outlines() -> Vec<MultiPolygon<f64>> {
    let provinces: FeatureCollection = include_str!("../data/cadastres.geojson")
        .parse()
        .expect("the provincial outlines are GeoJSON");
    cadastre::REGIONAL_SERVICES
        .iter()
        .map(|service| {
            let province = provinces
                .features
                .iter()
                .find(|f| f.property("id").and_then(|id| id.as_str()) == Some(service.id))
                .expect("each regional service has an embedded outline");
            projected(province)
        })
        .collect()
}

/// Spain as one region.
pub struct Spain {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    cadastre: EsCadastre,
    boundary: MultiPolygon<f64>,
    extracts: Vec<MultiPolygon<f64>>,
}

impl Spain {
    /// The adapter, held to [`HOSTS`] and to `allowed`, the hosts a person allowed for it.
    pub fn new(allowed: &[String]) -> Self {
        let mut policy = UrlPolicy::new(HOSTS).expect("the hosts are DNS names");
        for host in allowed {
            if let Ok(wider) = policy.clone().with_hosts([host.as_str()]) {
                policy = wider;
            }
        }
        let policy = policy.owned_by(Owner {
            adapter: SPAIN.into(),
            name: "Spain".into(),
            remedy: Remedy::AllowHost,
        });
        let GeoJson::Feature(outline) = OUTLINE.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let extracts: FeatureCollection = EXTRACTS.parse().expect("the extracts are GeoJSON");
        Self {
            info: RegionInfo {
                id: AdapterId::built_in(SPAIN),
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Spain".into(),
                    de: "Spanien".into(),
                    pl: Some("Hiszpania".into()),
                    cs: Some("Španělsko".into()),
                    fr: Some("Espagne".into()),
                    it: Some("Spagna".into()),
                },
                // The zone of the capital; `crs_for` picks the one of an area.
                crs: Crs::Utm30,
                country: Country::Es,
                // The rasters and the buildings of the Catastro; the land use is OSM's.
                coverage: Coverage::Rasters,
                object_id_prefix: Some(cadastre::OBJECT_ID_PREFIX.into()),
                osm: extracts.features.iter().map(extract_info).collect(),
                credit_short: None,
                preview: Some(PreviewInfo {
                    wms: WMS_URL.to_string(),
                    layer: ORTHOPHOTO_LAYER.to_string(),
                    format: "image/jpeg".into(),
                    params: Vec::new(),
                    attribution: "CC BY 4.0 scne.es".into(),
                    agency: "IGN".into(),
                }),
            },
            declared: Declared {
                revision: 3,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 8),
            },
            rasters: GuardedRasters {
                inner: IgnRasters::new(),
                policy: policy.clone(),
            },
            cadastre: EsCadastre::new(policy.clone(), regional_outlines()),
            policy,
            boundary: projected(&outline),
            extracts: extracts.features.iter().map(projected).collect(),
        }
    }
}

impl RegionAdapter for Spain {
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

    /// The buildings of the Catastro; there is no land use of a register, it comes from OSM
    /// with the paths.
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.cadastre)
    }

    fn buildings_fall_back_to_osm(&self) -> bool {
        true
    }

    fn alkis_dataset(&self, oid: &str) -> Option<&'static str> {
        if oid.starts_with(cadastre::OBJECT_ID_PREFIX) {
            return Some(SPAIN);
        }
        cadastre::REGIONAL_SERVICES
            .iter()
            .find(|service| oid.starts_with(service.id_prefix))
            .map(|service| service.id)
    }

    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        let mut lines = Vec::new();
        if used.rasters_from(PROVIDER)
            && let Some(day) = [
                used.terrain.map(|r| r.fetched),
                used.orthophoto.map(|r| r.fetched),
                used.surface.map(|r| r.fetched),
            ]
            .into_iter()
            .flatten()
            .max()
        {
            let from = |record: Option<&freemapper_adapter_api::records::WcsRecord>, label| {
                record.and_then(|r| r.source.as_deref()) == Some(label)
            };
            let products = match (
                from(used.terrain, crate::rasters::MDT02_LABEL),
                from(used.surface, crate::rasters::MDS02_LABEL),
            ) {
                (true, true) => "PNOA, MDT02 y MDS02",
                (true, false) => "PNOA y MDT02",
                (false, true) => "PNOA, MDT y MDS02",
                (false, false) => "PNOA y MDT",
            };
            lines.push(CreditLine::new(format!(
                "Obra derivada de {products}, CC BY 4.0 scne.es, {day}"
            )));
        }
        let mut has_regional = false;
        for service in &cadastre::REGIONAL_SERVICES {
            if let Some(day) = used.alkis_dataset_date(service.id) {
                has_regional = true;
                lines.push(CreditLine::with_licence(
                    format!("{}, {day}", service.credit),
                    "CC BY 4.0: https://creativecommons.org/licenses/by/4.0/".to_owned(),
                ));
            }
        }
        let national = used.alkis_dataset_date(SPAIN).or_else(|| {
            if has_regional {
                None
            } else {
                used.alkis_fetches(SPAIN).max()
            }
        });
        if let Some(day) = national {
            lines.push(CreditLine::new(format!("{}, {day}", cadastre::CREDIT)));
        }
        lines
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The estimate of [`IgnRasters`] and the answers of the Catastro for the buildings.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let mut items = self.rasters.estimate(area, env);
        let b = &area.map_bbox;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let b = area.bbox_25833;
        let rect = geo_types::Rect::new((b.min_e, b.min_n), (b.max_e, b.max_n));
        let (national, regional) = self.cadastre.services_for(&rect);
        items.extend(
            national
                .then_some(("Catastro", cadastre::MB_PER_KM2))
                .into_iter()
                .chain(regional.map(|service| (service.name, service.mb_per_km2)))
                .map(|(name, mb_per_km2)| EstimateItem {
                    what: format!("{name} buildings"),
                    megabytes: (km2 * mb_per_km2).max(0.1),
                    cached: false,
                    part: Part::MapData,
                    store: Store::Project,
                }),
        );
        items
    }
}

/// The rasters of the IGN with every request held to the hosts of the adapter's policy: the engine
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

    fn manual_downloads(
        &self,
        fetcher: &dyn Fetcher,
        cache: &CacheDir,
        bbox: &BoundingBox,
        crs: Crs,
    ) -> Result<Vec<ManualRasterFile>, FetchError> {
        self.inner
            .manual_downloads(&PolicyFetcher::new(fetcher, &self.policy), cache, bbox, crs)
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

/// Adds the adapter of Spain to `registry`, with the hosts a person allowed for it, by adapter id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(SPAIN).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Spain::new(allowed)))
}

/// [`register_with_hosts`] without a host allowed.
pub fn register(registry: &mut Registry) -> Result<(), DuplicateAdapter> {
    register_with_hosts(registry, &BTreeMap::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::adapter::RegionAdapter;
    use freemapper_adapter_api::info::{Country, Coverage};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_georef::crs::{Crs, LatLon};
    use geo::Contains;
    use geo_types::Point;

    fn at(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_outline_holds_the_mainland_and_the_balearics_and_not_the_neighbours() {
        let spain = Spain::new(&[]);
        for (name, lat, lon) in [
            ("Madrid", 40.42, -3.70),
            ("A Coruña", 43.37, -8.40),
            ("Barcelona", 41.39, 2.17),
            ("Palma", 39.57, 2.65),
        ] {
            assert!(spain.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Lisbon", 38.72, -9.14),
            ("Andorra", 42.51, 1.52),
            ("Perpignan", 42.70, 2.90),
        ] {
            assert!(!spain.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    /// The seven islands, and neither Morocco, Western Sahara nor Madeira, which lie near the
    /// coarse polygon of the Geofabrik extract.
    #[test]
    fn the_outline_holds_the_canary_islands_and_not_africa_or_madeira() {
        let spain = Spain::new(&[]);
        for (name, lat, lon) in [
            ("Santa Cruz de Tenerife", 28.468, -16.254),
            ("Las Palmas de Gran Canaria", 28.10, -15.42),
            ("Arrecife", 28.96, -13.55),
            ("Valverde", 27.81, -17.91),
        ] {
            assert!(spain.boundary().contains(&at(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("Agadir", 30.42, -9.60),
            ("Funchal", 32.65, -16.91),
            ("Laayoune", 27.15, -13.20),
        ] {
            assert!(!spain.boundary().contains(&at(lat, lon)), "{name}");
        }
    }

    /// The Canary Islands lie in zone 28, also El Hierro in the far west and Lanzarote in the
    /// east; Galicia stays in zone 29.
    #[test]
    fn a_map_on_the_canary_islands_lies_in_zone_28() {
        let spain = Spain::new(&[]);
        let zone = |lat, lon| spain.crs_for(LatLon { lat, lon });
        assert_eq!(zone(28.468, -16.254), Crs::Utm28);
        assert_eq!(zone(28.10, -15.42), Crs::Utm28);
        assert_eq!(zone(27.81, -17.91), Crs::Utm28);
        assert_eq!(zone(28.96, -13.55), Crs::Utm28);
        assert_eq!(zone(43.37, -8.40), Crs::Utm29);
        assert_eq!(Crs::Utm28.epsg(), 25828);
    }

    #[test]
    fn the_extract_of_the_canary_islands_holds_tenerife() {
        let spain = Spain::new(&[]);
        let osm = &spain.info().osm;
        let tenerife = at(28.468, -16.254);
        let held: Vec<&OsmExtractInfo> = (0..osm.len())
            .filter(|&i| spain.extract_boundary(i).unwrap().contains(&tenerife))
            .map(|i| &osm[i])
            .collect();
        assert_eq!(held.len(), 1, "{held:?}");
        assert_eq!(
            held[0].geofabrik_path,
            "africa/canary-islands/canary-islands"
        );
        assert_eq!(held[0].prefix, "es-canary-islands_");
        assert_eq!(
            held[0].url(),
            "https://download.geofabrik.de/africa/canary-islands/canary-islands-latest.osm.pbf"
        );
        assert_eq!(held[0].label, "Canary Islands");
        assert!(
            (held[0].megabytes - 58.0).abs() < 1.0,
            "{}",
            held[0].megabytes
        );
    }

    #[test]
    fn the_zone_follows_the_centre_of_the_area() {
        let spain = Spain::new(&[]);
        let zone = |lat, lon| spain.crs_for(LatLon { lat, lon });
        assert_eq!(zone(43.37, -8.40), Crs::Utm29);
        assert_eq!(zone(40.42, -3.70), Crs::Utm30);
        assert_eq!(zone(41.39, 2.17), Crs::Utm31);
        assert_eq!(zone(39.57, 2.65), Crs::Utm31);
    }

    #[test]
    fn each_of_the_17_extracts_has_its_polygon() {
        let spain = Spain::new(&[]);
        let osm = &spain.info().osm;
        assert_eq!(osm.len(), 17);
        for index in 0..osm.len() {
            assert!(spain.extract_boundary(index).is_some(), "{index}");
        }
        assert!(spain.extract_boundary(17).is_none());
        let madrid = at(40.42, -3.70);
        let held: Vec<&str> = (0..osm.len())
            .filter(|&i| spain.extract_boundary(i).unwrap().contains(&madrid))
            .map(|i| osm[i].geofabrik_path.as_str())
            .collect();
        assert!(held.contains(&"europe/spain/madrid/madrid"), "{held:?}");
        let found = osm
            .iter()
            .find(|o| o.geofabrik_path.ends_with("/madrid"))
            .unwrap();
        assert_eq!(found.prefix, "es-madrid_");
        assert!(found.megabytes > 50.0);
    }

    #[test]
    fn requests_go_to_the_declared_hosts_and_to_allowed_hosts_only() {
        let spain = Spain::new(&[]);
        let policy = spain.policy().unwrap();
        for url in [
            "https://servicios.idee.es/wcs-inspire/mdt",
            "https://www.ign.es/wms-inspire/pnoa-ma",
            "https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx",
        ]
        .into_iter()
        .chain(
            cadastre::REGIONAL_SERVICES
                .iter()
                .map(|service| service.url),
        )
        .chain(std::iter::once(
            "https://centrodedescargas.cnig.es/CentroDescargas/archivosTotalesSerieVisor",
        )) {
            assert!(policy.check_url(url).is_ok(), "{url}");
        }
        assert!(policy.check_url("https://example.org/x").is_err());
        let allowed = Spain::new(&["example.org".to_string()]);
        assert!(
            allowed
                .policy()
                .unwrap()
                .check_url("https://example.org/x")
                .is_ok()
        );
    }

    #[test]
    fn it_registers_as_spain_of_the_country_es() {
        let mut registry = Registry::default();
        register(&mut registry).unwrap();
        assert!(register(&mut registry).is_err());
        let spain = Spain::new(&[]);
        assert_eq!(spain.info().id.as_str(), SPAIN);
        assert_eq!(SPAIN, "spain");
        assert_eq!(spain.info().country, Country::Es);
        assert_eq!(Country::Es.code(), "es");
        assert_eq!(spain.info().names.de, "Spanien");
        assert_eq!(spain.info().names.en, "Spain");
        assert_eq!(spain.info().coverage, Coverage::Rasters);
        assert_eq!(spain.declared().unwrap().revision, 3);
        assert_eq!(spain.declared().unwrap().hosts.len(), 8);
    }

    #[test]
    fn the_building_services_fall_back_to_osm_when_unavailable() {
        let spain = Spain::new(&[]);
        assert!(spain.alkis().is_some());
        assert!(!spain.buildings_from_osm());
        assert!(spain.buildings_fall_back_to_osm());
        assert_eq!(
            spain.info().object_id_prefix.as_deref(),
            Some(crate::cadastre::OBJECT_ID_PREFIX)
        );
        assert_eq!(crate::cadastre::OBJECT_ID_PREFIX, "ES.SDGC.BU");
    }

    #[test]
    fn national_and_regional_building_ids_give_their_own_credits() {
        let spain = Spain::new(&[]);
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let regional = [
            ("ES.RRTN.BU.1", "navarra", "Gobierno de Navarra"),
            (
                "BU.Building.ES.AFA.BU.1",
                "araba",
                "Diputación Foral de Álava",
            ),
            ("ES.GFA.BU.1", "gipuzkoa", "Diputación Foral de Gipuzkoa"),
            ("ES.BFA.BU.1", "bizkaia", "Diputación Foral de Bizkaia"),
        ];
        for (oid, expected_dataset, provider) in regional {
            let dataset = spain.alkis_dataset(oid).unwrap();
            assert_eq!(dataset, expected_dataset);
            let credits = spain.attribution(&UsedSources {
                alkis_datasets: vec![
                    (dataset, day),
                    (spain.alkis_dataset("ES.SDGC.BU.1").unwrap(), day),
                ],
                ..UsedSources::default()
            });
            assert_eq!(credits.len(), 2);
            assert!(credits[0].text.contains(provider));
            assert!(credits[0].text.ends_with("2026-12-08"));
            assert!(credits[1].text.contains("Dirección General del Catastro"));
        }
        assert_eq!(spain.alkis_dataset("osm/1"), None);
    }

    #[test]
    fn the_credit_names_the_catastro_when_the_buildings_are_its() {
        use freemapper_adapter_api::credit::{AlkisUse, UsedSources};
        use freemapper_adapter_api::records::AdapterId;
        let spain = Spain::new(&[]);
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let used = UsedSources {
            alkis: vec![AlkisUse {
                regions: vec![AdapterId::built_in(SPAIN)],
                fetched: day(8),
            }],
            ..UsedSources::default()
        };
        let lines: Vec<String> = spain
            .attribution(&used)
            .into_iter()
            .map(|l| l.text)
            .collect();
        assert_eq!(
            lines,
            ["Edificios: © Dirección General del Catastro, 2026-12-08"]
        );
        for line in &lines {
            assert!(!line.to_lowercase().contains("catastral"), "{line}");
        }
    }

    #[test]
    fn the_credit_names_the_licence_and_scne_and_the_day_the_data_were_read() {
        use freemapper_adapter_api::credit::UsedSources;
        use freemapper_adapter_api::records::{AdapterId, WcsRecord};
        let spain = Spain::new(&[]);
        assert!(spain.attribution(&UsedSources::default()).is_empty());
        let record = WcsRecord {
            source: None,
            fetched: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            bbox: [0.0; 4],
            date: None,
        };
        let used = UsedSources {
            raster_provider: Some(AdapterId::built_in(crate::rasters::PROVIDER)),
            terrain: Some(&record),
            ..UsedSources::default()
        };
        let lines = spain.attribution(&used);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0].text,
            "Obra derivada de PNOA y MDT, CC BY 4.0 scne.es, 2026-12-07"
        );
    }

    #[test]
    fn provincial_routes_select_the_local_service_and_keep_empty_answers() {
        use freemapper_adapter_api::alkis::FetchArea;
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::error::{AdapterError, FetchError};
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::testing::MapFetcher;

        let mut spain = Spain::new(&[]);
        spain.cadastre.sleep = |_| {};
        let registry = Registry::default();
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));

        for (lat, lon, service) in [
            (42.81, -1.65, Some(&cadastre::REGIONAL_SERVICES[0])),
            (42.85, -2.67, Some(&cadastre::REGIONAL_SERVICES[1])),
            (43.32, -1.98, Some(&cadastre::REGIONAL_SERVICES[2])),
            (43.26, -2.94, Some(&cadastre::REGIONAL_SERVICES[3])),
            (40.80, -4.05, None),
        ] {
            let crs = Crs::Utm30;
            let corner = crs.forward(LatLon { lat, lon });
            let bbox = BoundingBox {
                min_e: corner.easting,
                min_n: corner.northing,
                max_e: corner.easting + 120.0,
                max_n: corner.northing + 100.0,
            };
            let area = FetchArea {
                region_bbox: bbox,
                crs,
                bbox,
            };
            let fetcher = MapFetcher::default();
            let url = service.map_or_else(
                || cadastre::tile_url(&bbox, 25830),
                |service| service.tile_url(&bbox, crs).unwrap(),
            );
            let mut notes = Vec::new();
            let mut env = AdapterEnv {
                fetcher: &fetcher,
                regions: &registry,
                cache: &cache,
                mode: FetchMode::Online,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
                skip_surface: false,
                progress: &mut |n| notes.push(n),
            };
            assert!(matches!(
                spain.cadastre.buildings(&mut env, &area),
                Err(AdapterError::Fetch(FetchError::NotFound(_)))
            ));
            fetcher.insert(
                &url,
                b"<wfs:FeatureCollection xmlns:wfs=\"http://www.opengis.net/wfs/2.0\"/>".to_vec(),
            );
            assert!(
                spain
                    .cadastre
                    .buildings(&mut env, &area)
                    .unwrap()
                    .features
                    .is_empty()
            );
            assert_eq!(fetcher.calls.get(), 2);
            assert!(notes.is_empty());
        }
    }

    #[test]
    fn buildings_at_a_provincial_boundary_can_be_asked_of_both_cadastres() {
        let spain = Spain::new(&[]);
        // The France–Navarra–Gipuzkoa tripoint is near the summit of Larrun, while
        // this box crosses the Navarra–Gipuzkoa border farther south, near Leitzalarrea.
        let sw = at(43.06, -1.97);
        let ne = at(43.16, -1.85);
        let rect = geo_types::Rect::new(sw.0, ne.0);
        let (_, regional) = spain.cadastre.services_for(&rect);
        let ids: Vec<_> = regional.map(|service| service.id).collect();
        assert_eq!(ids, ["navarra", "gipuzkoa"]);

        // The Ebro valley near the Navarra–Araba–La Rioja tripoint.
        let rect = geo_types::Rect::new(at(42.46, -2.46).0, at(42.52, -2.36).0);
        let (national, regional) = spain.cadastre.services_for(&rect);
        assert!(national);
        assert_eq!(
            regional.map(|service| service.id).collect::<Vec<_>>(),
            ["navarra", "araba"]
        );
    }

    #[test]
    fn it_has_rasters_an_estimate_and_a_preview_of_the_orthophoto() {
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
        let spain = Spain::new(&[]);
        assert_eq!(spain.info().provider.as_str(), crate::rasters::PROVIDER);
        assert_eq!(
            spain.rasters().unwrap().provider().id.as_str(),
            crate::rasters::PROVIDER
        );
        let preview = spain.info().preview.as_ref().unwrap();
        assert_eq!(preview.layer, "OI.OrthoimageCoverage");
        assert_eq!(preview.agency, "IGN");
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let bbox = freemapper_georef::crs::BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 1000.0,
            max_n: 1000.0,
        };
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        };
        let items = spain.estimate(&area, &EstimateEnv { cache: &cache });
        assert_eq!(items.len(), 3, "{items:?}");
        let catastro = items
            .iter()
            .find(|i| i.what.contains("Catastro"))
            .expect("the buildings of the Catastro are listed");
        // 1 km²: the answers of the WFS are not stored, but they are downloaded.
        assert!(
            (catastro.megabytes - cadastre::MB_PER_KM2).abs() < 1e-9,
            "{catastro:?}"
        );
        assert!(!catastro.cached);
        assert_eq!(
            catastro.part,
            freemapper_adapter_api::records::Part::MapData
        );
        assert_eq!(
            catastro.store,
            freemapper_adapter_api::records::Store::Project
        );
        // A small area still lists a tenth of a megabyte.
        let tiny = freemapper_georef::crs::BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 10.0,
            max_n: 10.0,
        };
        let small = spain.estimate(
            &EstimateArea {
                bbox_25833: tiny,
                map_bbox: tiny,
                today: area.today,
            },
            &EstimateEnv { cache: &cache },
        );
        let small = small.iter().find(|i| i.what.contains("Catastro")).unwrap();
        assert!((small.megabytes - 0.1).abs() < 1e-9, "{small:?}");
    }

    /// The buildings of an area away from the origin are estimated by its width and height;
    /// catches `-` turned into `+` in the area of the estimate.
    #[test]
    fn the_estimate_of_the_buildings_follows_the_size_of_the_area_not_its_position() {
        use freemapper_adapter_api::cache::CacheDir;
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let bbox = BoundingBox {
            min_e: 440_000.0,
            min_n: 4_474_000.0,
            max_e: 441_000.0,
            max_n: 4_476_000.0,
        };
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        };
        let items = Spain::new(&[]).estimate(&area, &EstimateEnv { cache: &cache });
        let catastro = items.iter().find(|i| i.what.contains("Catastro")).unwrap();
        assert!(
            (catastro.megabytes - 2.0 * cadastre::MB_PER_KM2).abs() < 1e-9,
            "{catastro:?}"
        );
    }

    /// A project that holds the records in memory.
    struct Project {
        dir: std::path::PathBuf,
        tiles: Vec<freemapper_adapter_api::records::TileRecord>,
        ndsm_tiles: Vec<freemapper_adapter_api::records::NdsmRecord>,
        orthophoto: Option<freemapper_adapter_api::records::WmsRecord>,
        terrain: Option<freemapper_adapter_api::records::WcsRecord>,
        surface: Option<freemapper_adapter_api::records::WcsRecord>,
    }

    impl RasterProject for Project {
        fn records(&mut self) -> freemapper_adapter_api::project::RasterRecords<'_> {
            freemapper_adapter_api::project::RasterRecords {
                tiles: &mut self.tiles,
                ndsm_tiles: &mut self.ndsm_tiles,
                orthophoto: &mut self.orthophoto,
                terrain: &mut self.terrain,
                surface: &mut self.surface,
            }
        }
        fn save(&mut self) -> Result<(), AdapterError> {
            Ok(())
        }
        fn dir(&self) -> &std::path::Path {
            &self.dir
        }
        fn region_bbox(&self) -> BoundingBox {
            BoundingBox {
                min_e: 440_000.0,
                min_n: 4_474_000.0,
                max_e: 440_040.0,
                max_n: 4_474_040.0,
            }
        }
        fn crs(&self) -> Crs {
            Crs::Utm30
        }
    }

    /// The guarded rasters hand the fetch on to the IGN and pass its failure back; catches the
    /// body of `GuardedRasters::fetch` replaced with `Ok(())`.
    #[test]
    fn the_guarded_rasters_ask_the_ign_and_report_its_failure() {
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::testing::MapFetcher;
        let scratch = tempfile::tempdir().unwrap();
        let mut project = Project {
            dir: scratch.path().to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let bbox = project.region_bbox();
        // Nothing served: every request fails.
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
        let spain = Spain::new(&[]);
        let result = spain
            .rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &bbox);
        assert!(result.is_err());
        assert!(
            fetcher.log.borrow().iter().any(|u| u.starts_with(WMS_URL)),
            "{:?}",
            fetcher.log.borrow()
        );
        assert!(project.terrain.is_none());
    }
}
