// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter `france`: metropolitan France and Corsica as one region. The outline is that of the
//! regions of BD TOPO (IGN, Licence Ouverte 2.0), the OSM extracts are the 22 regional ones of
//! Geofabrik. Both are embedded as GeoJSON in WGS 84 and projected to EPSG:25833.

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
use freemapper_adapter_api::permits::PermitSource;
use freemapper_adapter_api::policy::{Owner, UrlPolicy};
use freemapper_adapter_api::rasters::RasterBackend;
use freemapper_adapter_api::records::{AdapterId, EstimateItem};
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::{Crs, LatLon};
use geo::MapCoords;
use geo_types::{Coord, MultiPolygon};
use geojson::{Feature, FeatureCollection, GeoJson};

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
    boundary: MultiPolygon<f64>,
    extracts: Vec<MultiPolygon<f64>>,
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
                provider: id,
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
                coverage: Coverage::OsmOnly,
                object_id_prefix: None,
                osm: extracts.features.iter().map(extract_info).collect(),
                credit_short: None,
                preview: None,
            },
            declared: Declared {
                revision: 1,
                hosts: vec![HOST.to_string()],
                last_verified: chrono::NaiveDate::from_ymd_opt(2026, 12, 4),
            },
            policy,
            boundary: projected(&outline),
            extracts: extracts.features.iter().map(projected).collect(),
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

    fn attribution(&self, _used: &UsedSources<'_>) -> Vec<CreditLine> {
        Vec::new()
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        None
    }

    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &[]
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        None
    }

    fn estimate(&self, _area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        Vec::new()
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
}
