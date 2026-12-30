// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `austria`: Austria as one region. Its boundary is the state border of Natural
//! Earth (1:10 m, public domain; a few hundred metres accurate); its one OSM extract is the
//! clipping polygon of Geofabrik for Austria, which reaches past the border and only chooses the
//! extract. Both are embedded as GeoJSON in WGS 84 and projected to EPSG:25833 once on first use,
//! as the engine expects every boundary. The map itself is made in UTM zone 32 west of 12° E and
//! in zone 33 east of it ([`RegionAdapter::crs_for`]), as Poland's maps are. It gives the rasters
//! of the BEV and of basemap.at ([`crate::rasters::BevRasters`]); buildings, paths and land use
//! come from OpenStreetMap (ADR 0215). The adapter asks the two hosts of the services
//! ([`HOSTS`]).

use freemapper_sources::boundary::projected_text;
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
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
use geo_types::MultiPolygon;

use crate::boundaries;
use crate::buildings::{self, StateBuildings};
use crate::orthophoto;
use crate::permits;
use crate::rasters::{BevRasters, DATA_HOST, PROVIDER};

/// The id of the adapter.
pub const AUSTRIA: &str = "austria";

/// The credit line of the terrain model and the surface model of the BEV. The data are open
/// under CC BY 4.0, which asks for the source and the licence.
pub const CREDIT_BEV: &str = "© BEV (CC BY 4.0)";

/// The credit line of the orthophoto of basemap.at, in the words basemap.at asks for, with the
/// licence (Open Government Data Austria, CC BY 4.0).
pub const CREDIT_BASEMAP: &str = "Datenquelle: basemap.at (CC BY 4.0)";

/// The hosts the adapter asks besides what a person allowed: the tiles of the BEV, the tiles of
/// basemap.at, the services of the buildings of Tirol and Vienna (ADR 0223) and the service of the
/// protected areas of the Umweltbundesamt (ADR 0224) and the administrative units of Statistik
/// Austria (ADR 0229). The OSM extract comes through the core hosts.
pub const HOSTS: [&str; 6] = [
    DATA_HOST,
    orthophoto::HOST,
    buildings::TIROL_HOST,
    buildings::WIEN_HOST,
    permits::UMWELTBUNDESAMT_HOST,
    boundaries::STATISTIK_HOST,
];

/// The state border of Austria (Natural Earth 1:10 m), WGS 84.
const BOUNDARY: &str = include_str!("../data/austria.geojson");

/// The state borders of Tirol and Vienna (Natural Earth 1:10 m), WGS 84: where the buildings
/// come from the service of the state.
const TIROL: &str = include_str!("../data/tirol.geojson");
const WIEN: &str = include_str!("../data/wien.geojson");

/// The clipping polygon of the Geofabrik extract of Austria, WGS 84.
const EXTRACT_BOUNDARY: &str = include_str!("../data/extract.geojson");

/// The extract of Geofabrik: the path without `-latest.osm.pbf`, and its size in MB at the time
/// of writing (checked 29 November 2026).
const EXTRACT: (&str, f64) = ("europe/austria/austria", 817.0);

/// Austria as one region.
pub struct Austria {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
    rasters: GuardedRasters,
    pub(crate) buildings: StateBuildings,
    permits: Vec<Box<dyn PermitSource>>,
    boundary: MultiPolygon<f64>,
    extract: MultiPolygon<f64>,
}

impl Austria {
    /// The adapter, held to the hosts of the BEV and basemap.at ([`HOSTS`]) and to `allowed`, the
    /// hosts a person allowed for it (`freemapper adapters allow-host austria <host>`). The OSM
    /// extract comes from the engine, which asks Geofabrik itself.
    pub fn new(allowed: &[String]) -> Self {
        let mut policy = UrlPolicy::new(HOSTS).expect("the hosts are DNS names");
        for host in allowed {
            if let Ok(wider) = policy.clone().with_hosts([host.as_str()]) {
                policy = wider;
            }
        }
        let policy = policy.owned_by(Owner {
            adapter: AUSTRIA.into(),
            name: "Austria".into(),
            remedy: Remedy::AllowHost,
        });
        Self {
            declared: Declared {
                revision: 1,
                hosts: HOSTS.iter().map(ToString::to_string).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 11, 29),
            },
            rasters: GuardedRasters {
                inner: BevRasters::new(),
                policy: policy.clone(),
            },
            buildings: StateBuildings {
                policy: policy.clone(),
                tirol: projected_text(TIROL),
                wien: projected_text(WIEN),
            },
            permits: permits::sources(),
            policy,
            info: RegionInfo {
                id: AdapterId::built_in(AUSTRIA),
                // The rasters are those of the BEV ([`BevRasters`]).
                provider: AdapterId::built_in(PROVIDER),
                names: Names {
                    en: "Austria".into(),
                    de: "Österreich".into(),
                    pl: Some("Austria".into()),
                    cs: Some("Rakousko".into()),
                    fr: Some("Autriche".into()),
                    it: Some("Austria".into()),
                },
                // The zone of a map is chosen by its centre ([`RegionAdapter::crs_for`]).
                crs: Crs::Utm33,
                country: Country::At,
                // The rasters; buildings, paths and land use are those of OSM (ADR 0215), the
                // buildings of Tirol and Vienna those of their services (ADR 0223).
                coverage: Coverage::Rasters,
                object_id_prefix: None,
                osm: vec![OsmExtractInfo {
                    geofabrik_path: EXTRACT.0.to_string(),
                    megabytes: EXTRACT.1,
                    label: "Austria".into(),
                    prefix: "austria_".into(),
                }],
                credit_short: None,
                // basemap.at has tiles and no WMS: the area page shows no orthophoto of its own
                // for Austria (the page asks a WMS in the browser).
                preview: None,
            },
            boundary: projected_text(BOUNDARY),
            extract: projected_text(EXTRACT_BOUNDARY),
        }
    }
}

impl Austria {
    /// The credit of the service the buildings of a project came from, if they came from one. The
    /// record of the buildings names no state (the registry knows no object id prefix of
    /// Austria), so it is told from the area of the terrain model or the orthophoto, which the
    /// engine fetches for the area of the buildings plus a margin: the margin of the border is
    /// shortened by as much, so that an area that took its buildings from a service is
    /// found. The area is in the zone of the map. Read in the other zone it lies 6° away, where
    /// the Burgenland falls into Tirol; only a caller that does not know the zone has both
    /// tried.
    fn building_credit(&self, used: &UsedSources<'_>) -> Option<CreditLine> {
        let [min_e, min_n, max_e, max_n] = used
            .terrain
            .map(|r| r.bbox)
            .or_else(|| used.orthophoto.map(|r| r.bbox))?;
        let zones = match used.crs {
            Some(zone) => vec![zone],
            None => vec![Crs::Utm32, Crs::Utm33],
        };
        zones.into_iter().find_map(|zone| {
            let corner = |e, n| {
                Crs::Utm33.reproject(
                    zone,
                    freemapper_georef::crs::ProjectedPoint {
                        easting: e,
                        northing: n,
                    },
                )
            };
            let (low, high) = (corner(min_e, min_n)?, corner(max_e, max_n)?);
            self.buildings
                .service_within(
                    &BoundingBox {
                        min_e: low.easting,
                        min_n: low.northing,
                        max_e: high.easting,
                        max_n: high.northing,
                    },
                    buildings::BORDER_MARGIN_M - buildings::RASTER_MARGIN_M,
                )
                .map(|service| CreditLine::new(service.credit()))
        })
    }
}

impl RegionAdapter for Austria {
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
        (index == 0).then_some(&self.extract)
    }

    /// The credit of the BEV for a project whose rasters came from it and holds a terrain model,
    /// and the credit of basemap.at for one that holds the orthophoto.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        if !used.rasters_from(PROVIDER) {
            return Vec::new();
        }
        let mut lines = Vec::new();
        lines.extend(self.building_credit(used));
        if used.terrain.is_some() {
            lines.push(CreditLine::new(CREDIT_BEV));
        }
        if used.orthophoto.is_some() {
            lines.push(CreditLine::new(CREDIT_BASEMAP));
        }
        lines
    }

    /// The buildings of Tirol and Vienna from the services of the two states, elsewhere those of
    /// the BEV ([`StateBuildings`], ADR 0228); there is no land use of the register, it comes
    /// from OpenStreetMap with the paths. No building comes from OpenStreetMap
    /// (`buildings_from_osm` is false).
    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.buildings)
    }

    /// The OSM buildings stand in for a service of buildings that is down (ADR 0228).
    fn buildings_fall_back_to_osm(&self) -> bool {
        true
    }

    /// The protected areas of the Umweltbundesamt (ADR 0224).
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    /// The estimate of [`BevRasters`], and the building areas of the BEV where no state service
    /// has the buildings.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let mut items = self.rasters.estimate(area, env);
        if self.buildings.service_for(&area.bbox_25833) == buildings::Service::Bev {
            let b = &area.map_bbox;
            let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
            items.push(EstimateItem {
                what: "BEV buildings (DLM)".to_string(),
                megabytes: (km2 * buildings::BEV_MB_PER_KM2).max(0.1),
                cached: false,
                part: Part::MapData,
                store: Store::Project,
            });
        }
        items
    }

    fn crs_for(&self, centre: LatLon) -> Crs {
        Crs::for_position(centre)
    }
}

/// The rasters of the BEV with every request held to the hosts of the adapter's policy: the
/// engine hands the backend a fetcher that knows no adapter, so the backend is wrapped here.
struct GuardedRasters {
    inner: BevRasters,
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

/// Adds the adapter of Austria to `registry`, with the hosts a person allowed for it, by adapter
/// id (as the states take them).
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(AUSTRIA).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(Austria::new(allowed)))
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
    use freemapper_adapter_api::records::{WcsRecord, WmsRecord};
    use geo::Contains;
    use geo_types::Point;

    fn utm(lat: f64, lon: f64) -> Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        Point::new(p.easting, p.northing)
    }

    #[test]
    fn the_border_holds_austrian_places_and_leaves_the_neighbours_out() {
        let at = Austria::new(&[]);
        for (name, lat, lon) in [
            ("Wien", 48.2082, 16.3738),
            ("Graz", 47.0707, 15.4395),
            ("Linz", 48.3069, 14.2858),
            ("Salzburg", 47.8095, 13.0550),
            ("Innsbruck", 47.2692, 11.4041),
            ("Bregenz", 47.5031, 9.7471),
            ("Klagenfurt", 46.6247, 14.3050),
            ("Eisenstadt", 47.8456, 16.5233),
            ("Lienz", 46.8300, 12.7690),
        ] {
            assert!(at.boundary().contains(&utm(lat, lon)), "{name}");
        }
        for (name, lat, lon) in [
            ("München", 48.1351, 11.5820),
            ("Prag", 50.0755, 14.4378),
            ("Bratislava", 48.1486, 17.1077),
            ("Budapest", 47.4979, 19.0402),
            ("Ljubljana", 46.0569, 14.5058),
            ("Bozen", 46.4983, 11.3548),
            ("Zürich", 47.3769, 8.5417),
            ("Konstanz", 47.6779, 9.1732),
        ] {
            assert!(!at.boundary().contains(&utm(lat, lon)), "{name}");
        }
    }

    #[test]
    fn the_extract_reaches_past_the_border() {
        let at = Austria::new(&[]);
        let extract = at.extract_boundary(0).expect("one extract");
        assert!(extract.contains(&utm(48.2082, 16.3738)));
        assert!(extract.contains(&utm(47.5031, 9.7471)));
        assert!(!extract.contains(&utm(52.52, 13.40)));
        assert!(at.extract_boundary(1).is_none());
        assert_eq!(
            at.info().osm[0].url(),
            "https://download.geofabrik.de/europe/austria/austria-latest.osm.pbf"
        );
    }

    #[test]
    fn the_region_is_named_in_every_language_of_the_program() {
        let names = Austria::new(&[]).info().names.clone();
        assert_eq!(names.in_lang("en"), "Austria");
        assert_eq!(names.in_lang("de"), "Österreich");
        assert_eq!(names.in_lang("fr"), "Autriche");
        assert_eq!(names.in_lang("cs"), "Rakousko");
        assert_eq!(names.in_lang("pl"), "Austria");
        assert_eq!(names.in_lang("it"), "Austria");
    }

    #[test]
    fn it_maps_with_rasters_and_takes_no_building_from_openstreetmap() {
        let at = Austria::new(&[]);
        assert_eq!(at.info().country, Country::At);
        assert_eq!(at.info().coverage, Coverage::Rasters);
        assert!(at.alkis().is_some());
        assert!(!at.buildings_from_osm());
        assert!(at.rasters().is_some());
        assert!(at.info().preview.is_none());
        assert_eq!(at.info().provider, AdapterId::built_in(PROVIDER));
        assert_eq!(at.info().id, AdapterId::built_in(AUSTRIA));
    }

    /// The map is made in zone 32 west of 12° E and in zone 33 east of it.
    #[test]
    fn the_zone_of_a_map_follows_its_centre() {
        let at = Austria::new(&[]);
        let zone = |lat: f64, lon: f64| at.crs_for(LatLon { lat, lon });
        assert_eq!(zone(47.5031, 9.7471), Crs::Utm32, "Bregenz");
        assert_eq!(zone(47.2692, 11.4041), Crs::Utm32, "Innsbruck");
        assert_eq!(zone(47.8095, 13.0550), Crs::Utm33, "Salzburg");
        assert_eq!(zone(48.2082, 16.3738), Crs::Utm33, "Wien");
    }

    #[test]
    fn the_adapter_asks_the_hosts_of_the_bev_and_basemap_and_those_a_person_allowed() {
        let plain = Austria::new(&[]);
        assert_eq!(
            plain.declared().unwrap().hosts,
            [
                "data.bev.gv.at",
                "mapsneu.wien.gv.at",
                "dservices3.arcgis.com",
                "data.wien.gv.at",
                "dservices7.arcgis.com",
                "www.statistik.at"
            ]
        );
        let policy = plain.policy().unwrap();
        assert!(
            policy
                .check_url("https://data.bev.gv.at/download/ALS/DTM/20250915/x.tif")
                .is_ok()
        );
        assert!(
            policy
                .check_url("https://mapsneu.wien.gv.at/basemap/bmaporthofoto30cm/normal/google3857/19/1/2.jpeg")
                .is_ok()
        );
        assert!(policy.check_url("https://example.org/x").is_err());
        let wider = Austria::new(&["mirror.example.org".to_string()]);
        assert!(
            wider
                .policy()
                .unwrap()
                .check_url("https://mirror.example.org/x")
                .is_ok()
        );
    }

    #[test]
    fn the_credit_names_the_bev_for_the_terrain_and_basemap_for_the_orthophoto() {
        let at = Austria::new(&[]);
        assert!(at.attribution(&UsedSources::default()).is_empty());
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
        let bev = || Some(AdapterId::built_in(PROVIDER));
        let with_terrain = UsedSources {
            raster_provider: bev(),
            terrain: Some(&terrain),
            ..UsedSources::default()
        };
        assert_eq!(
            at.attribution(&with_terrain),
            vec![CreditLine::new(CREDIT_BEV)]
        );
        let with_orthophoto = UsedSources {
            raster_provider: bev(),
            orthophoto: Some(&orthophoto),
            ..UsedSources::default()
        };
        assert_eq!(
            at.attribution(&with_orthophoto),
            vec![CreditLine::new(CREDIT_BASEMAP)]
        );
        let both = UsedSources {
            raster_provider: bev(),
            terrain: Some(&terrain),
            orthophoto: Some(&orthophoto),
            ..UsedSources::default()
        };
        assert_eq!(
            at.attribution(&both),
            vec![CreditLine::new(CREDIT_BEV), CreditLine::new(CREDIT_BASEMAP)]
        );
        // The provider alone, with nothing stored from it.
        let nothing = UsedSources {
            raster_provider: bev(),
            ..UsedSources::default()
        };
        assert!(at.attribution(&nothing).is_empty());
        // Rasters stored, but of another provider.
        let foreign = UsedSources {
            raster_provider: Some(AdapterId::built_in("gugik")),
            terrain: Some(&terrain),
            orthophoto: Some(&orthophoto),
            ..UsedSources::default()
        };
        assert!(at.attribution(&foreign).is_empty());
    }

    /// A map area of 1 km round `lat`, `lon` in the zone of the map, as the record of its terrain
    /// model has it.
    fn area_at(lat: f64, lon: f64, zone: Crs) -> WcsRecord {
        let p = zone.forward(LatLon { lat, lon });
        WcsRecord {
            source: None,
            fetched: NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
            bbox: [
                p.easting - 500.0,
                p.northing - 500.0,
                p.easting + 500.0,
                p.northing + 500.0,
            ],
            date: None,
        }
    }

    /// The window of a map of 1 km round a place, in EPSG:25833 as the engine asks.
    fn window_at(lat: f64, lon: f64) -> BoundingBox {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        BoundingBox {
            min_e: p.easting - 500.0,
            min_n: p.northing - 500.0,
            max_e: p.easting + 500.0,
            max_n: p.northing + 500.0,
        }
    }

    #[test]
    fn the_buildings_come_from_the_service_of_tirol_or_vienna_and_from_the_bev_elsewhere() {
        let at = Austria::new(&[]);
        let service = |lat, lon| at.buildings.service_for(&window_at(lat, lon));
        // Innsbruck and Vienna have a service of their state, Salzburg and Graz have the BEV.
        assert_eq!(service(47.2692, 11.4041), buildings::Service::Tirol);
        assert_eq!(service(48.2082, 16.3738), buildings::Service::Wien);
        assert_eq!(service(47.8095, 13.0550), buildings::Service::Bev);
        assert_eq!(service(47.0707, 15.4395), buildings::Service::Bev);
        // Near the border of Tirol the BEV has them (Kiefersfelden is Bavaria and no map there).
        assert_eq!(service(47.6150, 12.1850), buildings::Service::Bev);
        // No building comes from OpenStreetMap, anywhere.
        for (lat, lon) in [(47.2692, 11.4041), (48.2082, 16.3738), (47.8095, 13.0550)] {
            let area =
                freemapper_adapter_api::alkis::FetchArea::new(window_at(lat, lon), Crs::Utm33);
            assert!(!at.buildings_from_osm_in(&area));
        }
        assert!(!at.buildings_from_osm());
    }

    #[test]
    fn the_credit_of_the_buildings_names_the_state_that_gave_them() {
        let at = Austria::new(&[]);
        fn used(terrain: Option<&WcsRecord>) -> UsedSources<'_> {
            UsedSources {
                raster_provider: Some(AdapterId::built_in(PROVIDER)),
                terrain,
                ..UsedSources::default()
            }
        }
        let innsbruck = area_at(47.2692, 11.4041, Crs::Utm32);
        assert_eq!(
            at.attribution(&used(Some(&innsbruck))),
            vec![
                CreditLine::new(buildings::CREDIT_TIROL),
                CreditLine::new(CREDIT_BEV)
            ]
        );
        let vienna = area_at(48.2082, 16.3738, Crs::Utm33);
        assert_eq!(
            at.attribution(&used(Some(&vienna))),
            vec![
                CreditLine::new(buildings::CREDIT_WIEN),
                CreditLine::new(CREDIT_BEV)
            ]
        );
        // East Tyrol is in zone 33.
        let lienz = area_at(46.8290, 12.7690, Crs::Utm33);
        assert_eq!(
            at.attribution(&used(Some(&lienz)))[0],
            CreditLine::new(buildings::CREDIT_TIROL)
        );
        // Salzburg takes its buildings from OpenStreetMap: no state is named.
        let salzburg = area_at(47.8095, 13.0550, Crs::Utm33);
        assert_eq!(
            at.attribution(&used(Some(&salzburg))),
            vec![CreditLine::new(CREDIT_BEV)]
        );
        // Güssing, Oberpullendorf and Rechnitz in the Burgenland lie in zone 33. Read as zone 32
        // their coordinates fall into Tirol, 6° further west: the zone of the map decides.
        for (place, lat, lon) in [
            ("Güssing", 47.0590, 16.3230),
            ("Oberpullendorf", 47.5040, 16.5040),
            ("Rechnitz", 47.3040, 16.4410),
        ] {
            let record = area_at(lat, lon, Crs::Utm33);
            let east = UsedSources {
                crs: Some(Crs::Utm33),
                ..used(Some(&record))
            };
            assert_eq!(
                at.attribution(&east),
                vec![CreditLine::new(CREDIT_BEV)],
                "{place}"
            );
        }
        // A map of Innsbruck says its zone too.
        let west = UsedSources {
            crs: Some(Crs::Utm32),
            ..used(Some(&innsbruck))
        };
        assert_eq!(
            at.attribution(&west)[0],
            CreditLine::new(buildings::CREDIT_TIROL)
        );
        // Without a record of the area no state is named, and nothing of another provider.
        assert!(at.attribution(&used(None)).is_empty());
        let foreign = UsedSources {
            raster_provider: Some(AdapterId::built_in("gugik")),
            terrain: Some(&innsbruck),
            ..UsedSources::default()
        };
        assert!(at.attribution(&foreign).is_empty());
    }

    #[test]
    fn the_guarded_rasters_give_the_estimate_of_the_backend() {
        let at = Austria::new(&[]);
        // 1 km² round Salzburg: no state service has the buildings there.
        let bbox = window_at(47.8095, 13.0550);
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let items = at.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        // The three rasters and the buildings of the BEV: 1 km² at 0.5 MB.
        assert_eq!(items.len(), 4, "{items:?}");
        assert!(items[0].what.contains("BEV terrain model"));
        assert!(items[3].what.contains("BEV buildings"));
        assert!((items[3].megabytes - 0.5).abs() < 1e-9, "{items:?}");
        assert_eq!(items[3].part, Part::MapData);
    }

    /// A map inside Tirol takes its buildings from the service of the state: no item of the BEV.
    #[test]
    fn the_estimate_names_no_buildings_of_the_bev_where_a_state_has_them() {
        let at = Austria::new(&[]);
        let bbox = window_at(47.2692, 11.4041);
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let items = at.estimate(
            &EstimateArea {
                bbox_25833: bbox,
                map_bbox: bbox,
                today: NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert_eq!(items.len(), 3, "{items:?}");
    }

    /// The guarded rasters of the adapter pass the fetch on to the backend, over the hosts of the
    /// adapter's policy.
    #[test]
    fn the_guarded_rasters_store_the_three_rasters_through_the_hosts_of_the_policy() {
        use crate::rasters::testing::{TestProject, area, served};
        let at = Austria::new(&[]);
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
        at.rasters()
            .unwrap()
            .fetch(&mut env, &mut project, &area())
            .unwrap();
        for file in ["dgm1.tif", "dom1.tif", "orthophoto-wms.jpg"] {
            assert!(project.dir.join("data").join(file).exists(), "{file}");
        }
    }

    #[test]
    fn the_adapter_is_registered_once_and_takes_the_hosts_a_person_allowed() {
        let mut registry = Registry::new();
        register(&mut registry).unwrap();
        assert!(registry.get(AUSTRIA).is_some());
        assert!(register(&mut registry).is_err());
        let mut registry = Registry::new();
        let extra = BTreeMap::from([(AUSTRIA.to_string(), vec!["mirror.example.org".to_string()])]);
        register_with_hosts(&mut registry, &extra).unwrap();
        let policy = registry.get(AUSTRIA).unwrap().policy().unwrap().clone();
        assert!(policy.check_url("https://mirror.example.org/x").is_ok());
    }
}
