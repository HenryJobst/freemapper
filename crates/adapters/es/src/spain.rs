// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `spain`: mainland Spain and the Balearic Islands as one region. The outline and
//! the OSM extracts are the 16 regional ones of Geofabrik, embedded as GeoJSON in WGS 84 and
//! projected to EPSG:25833. Until the rasters and the cadastre are in, a map there is built from OSM
//! alone ([`Coverage::OsmOnly`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::error::Remedy;
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::info::{
    Country, Coverage, Declared, Names, OsmExtractInfo, RegionInfo,
};
use freemapper_adapter_api::policy::{Owner, UrlPolicy};
use freemapper_adapter_api::rasters::RasterBackend;
use freemapper_adapter_api::records::{AdapterId, EstimateItem};
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{Crs, LatLon};
use geo::MapCoords;
use geo_types::{Coord, MultiPolygon};
use geojson::{Feature, FeatureCollection, GeoJson};

/// The id of the adapter.
pub const SPAIN: &str = "spain";

/// The hosts of the data: the elevation services of the IDEE, the orthophoto of IGN and the
/// INSPIRE services of the Catastro.
pub const HOSTS: [&str; 3] = ["servicios.idee.es", "www.ign.es", "ovc.catastro.meh.es"];

/// The outline of the mainland and the Balearic Islands, WGS 84 (coarse: it holds the sea
/// between them).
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

/// Spain as one region.
pub struct Spain {
    info: RegionInfo,
    declared: Declared,
    policy: UrlPolicy,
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
                provider: AdapterId::built_in(SPAIN),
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
                coverage: Coverage::OsmOnly,
                object_id_prefix: None,
                osm: extracts.features.iter().map(extract_info).collect(),
                credit_short: None,
                preview: None,
            },
            declared: Declared {
                revision: 1,
                hosts: HOSTS.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 7),
            },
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

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        None
    }

    /// Until the cadastre is in (a later stage), the buildings come from OSM.
    fn buildings_from_osm(&self) -> bool {
        true
    }

    /// No raster is fetched yet, so no data source needs a credit line.
    fn attribution(&self, _used: &UsedSources<'_>) -> Vec<CreditLine> {
        Vec::new()
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        None
    }

    fn estimate(&self, _area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        Vec::new()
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
            ("Las Palmas", 28.12, -15.43),
            ("Lisbon", 38.72, -9.14),
            ("Andorra", 42.51, 1.52),
            ("Perpignan", 42.70, 2.90),
        ] {
            assert!(!spain.boundary().contains(&at(lat, lon)), "{name}");
        }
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
    fn each_of_the_16_extracts_has_its_polygon() {
        let spain = Spain::new(&[]);
        let osm = &spain.info().osm;
        assert_eq!(osm.len(), 16);
        for index in 0..osm.len() {
            assert!(spain.extract_boundary(index).is_some(), "{index}");
        }
        assert!(spain.extract_boundary(16).is_none());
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
    fn requests_go_to_the_three_hosts_and_to_allowed_hosts_only() {
        let spain = Spain::new(&[]);
        let policy = spain.policy().unwrap();
        for url in [
            "https://servicios.idee.es/wcs-inspire/mdt",
            "https://www.ign.es/wms-inspire/pnoa-ma",
            "https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx",
        ] {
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
        assert_eq!(spain.info().coverage, Coverage::OsmOnly);
        assert_eq!(spain.declared().unwrap().revision, 1);
        assert_eq!(spain.declared().unwrap().hosts.len(), 3);
    }
}
