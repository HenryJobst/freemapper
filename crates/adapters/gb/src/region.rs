// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{collections::BTreeMap, sync::Arc};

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
use geo::{MapCoords, unary_union};
use geo_types::{Coord, MultiPolygon};
use geojson::{Feature, FeatureCollection};

use crate::permits::PermitConfig;
use crate::rasters::{self, BritishTerrain, TerrainSources};

const ID: &str = "greatbritain";

struct GreatBritain {
    info: RegionInfo,
    policy: UrlPolicy,
    declared: Declared,
    terrain: BritishTerrain,
    permits: Vec<Box<dyn PermitSource>>,
    licence_credit: String,
    boundary: MultiPolygon<f64>,
    extracts: Vec<MultiPolygon<f64>>,
}

#[derive(serde::Deserialize)]
struct SourceConfig {
    net: NetConfig,
    terrain: TerrainSources,
    permits: PermitConfig,
    licence_credit: String,
}

#[derive(serde::Deserialize)]
struct NetConfig {
    hosts: Vec<String>,
}

/// Registers Great Britain with the permitted additional hosts for its data sources.
pub fn register(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let sources: SourceConfig = toml::from_str(crate::SOURCES_TOML).expect("embedded GB sources");
    let mut policy = UrlPolicy::new(sources.net.hosts.iter().map(String::as_str))
        .expect("GB source hosts are DNS names");
    for host in extra.get(ID).into_iter().flatten() {
        if let Ok(allowed) = policy.clone().with_hosts([host.as_str()]) {
            policy = allowed;
        }
    }
    let policy = policy.owned_by(Owner {
        adapter: ID.into(),
        name: "Great Britain".into(),
        remedy: Remedy::AllowHost,
    });
    let boundaries: FeatureCollection = include_str!("../data/boundary.geojson")
        .parse()
        .expect("embedded Natural Earth country boundaries");
    let outlines: Vec<_> = boundaries.features.iter().map(projected).collect();
    let boundary = unary_union(&outlines);
    let country = |name| {
        projected(
            boundaries
                .features
                .iter()
                .find(|f| f.property("name").and_then(|v| v.as_str()) == Some(name))
                .expect("embedded country"),
        )
    };
    let terrain = BritishTerrain::new(
        ID,
        policy.clone(),
        sources.terrain,
        country("England"),
        country("Wales"),
    );
    let extracts: FeatureCollection = include_str!("../data/extracts.geojson")
        .parse()
        .expect("embedded Geofabrik extracts");

    let info = RegionInfo {
        id: AdapterId::built_in(ID),
        provider: AdapterId::built_in(ID),
        names: Names {
            en: "Great Britain".into(),
            de: "Großbritannien".into(),
            pl: Some("Wielka Brytania".into()),
            cs: Some("Velká Británie".into()),
            fr: Some("Grande-Bretagne".into()),
            it: Some("Gran Bretagna".into()),
        },
        crs: Crs::Utm30,
        country: Country::Gb,
        coverage: Coverage::Rasters,
        object_id_prefix: None,
        osm: extracts.features.iter().map(extract_info).collect(),
        credit_short: None,
        preview: None,
    };
    registry.add(Arc::new(GreatBritain {
        info,
        policy,
        declared: Declared {
            revision: 1,
            hosts: sources.net.hosts,
            last_verified: None,
        },
        terrain,
        permits: sources.permits.sources(&boundaries),
        licence_credit: sources.licence_credit,
        boundary,
        extracts: extracts.features.iter().map(projected).collect(),
    }))
}

fn projected(feature: &Feature) -> MultiPolygon<f64> {
    let geometry = feature.geometry.as_ref().expect("embedded geometry");
    let polygons = MultiPolygon::try_from(&geometry.value).expect("embedded multipolygon");
    polygons.map_coords(|point| {
        let p = Crs::Utm33.forward(LatLon {
            lat: point.y,
            lon: point.x,
        });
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
        prefix: format!("gb-{}_", string("id")),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

impl RegionAdapter for GreatBritain {
    fn info(&self) -> &RegionInfo {
        &self.info
    }

    fn declared(&self) -> Option<&Declared> {
        Some(&self.declared)
    }

    fn policy(&self) -> Option<&UrlPolicy> {
        Some(&self.policy)
    }

    fn crs_for(&self, centre: LatLon) -> Crs {
        Crs::for_position(centre)
    }

    fn boundary(&self) -> &MultiPolygon<f64> {
        &self.boundary
    }

    fn extract_boundary(&self, index: usize) -> Option<&MultiPolygon<f64>> {
        self.extracts.get(index)
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        None
    }

    fn buildings_from_osm(&self) -> bool {
        true
    }

    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        if !used.rasters_from(ID) {
            return Vec::new();
        }
        let source = used.terrain.and_then(|r| r.source.as_deref());
        let mut lines: Vec<_> = rasters::credits(source.unwrap_or_default())
            .into_iter()
            .map(|text| CreditLine::with_licence(text, self.licence_credit.as_str()))
            .collect();
        if !lines.is_empty() {
            lines.push(CreditLine::new(
                "OSTN15 transformation derived from Ordnance Survey (BSD-2-Clause)",
            ));
        }
        lines
    }

    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &self.permits
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.terrain)
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        self.terrain.estimate(area, env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::records::WcsRecord;
    use freemapper_georef::crs::BoundingBox;

    fn registered(extra: &[(&str, &[&str])]) -> Registry {
        let mut registry = Registry::new();
        let extra = extra
            .iter()
            .map(|(id, hosts)| {
                (
                    (*id).to_owned(),
                    hosts.iter().map(|h| (*h).to_owned()).collect(),
                )
            })
            .collect();
        register(&mut registry, &extra).unwrap();
        registry
    }

    fn britain(registry: &Registry) -> &dyn RegionAdapter {
        registry.get(ID).expect("Great Britain is registered")
    }

    #[test]
    fn great_britain_is_registered_once() {
        let mut registry = registered(&[]);
        assert!(registry.get("greatbritain").is_some());
        assert!(register(&mut registry, &BTreeMap::new()).is_err());
    }

    #[test]
    fn the_manifest_names_the_hosts_and_the_revision() {
        let registry = registered(&[]);
        let declared = britain(&registry).declared().unwrap();
        assert_eq!(declared.revision, 1);
        assert_eq!(declared.last_verified, None);
        assert!(declared.hosts.iter().any(|h| h == "api.os.uk"));
        assert!(declared.hosts.iter().any(|h| h == "inspire.hes.scot"));
    }

    #[test]
    fn requests_are_held_to_the_declared_hosts_and_the_ones_the_person_added() {
        let registry = registered(&[]);
        let policy = britain(&registry).policy().unwrap();
        assert!(policy.check_url("https://api.os.uk/downloads").is_ok());
        assert!(policy.check_url("https://elsewhere.example/x").is_err());
        let registry = registered(&[
            ("greatbritain", &["mirror.example"]),
            ("other", &["unrelated.example"]),
        ]);
        let policy = britain(&registry).policy().unwrap();
        assert!(policy.check_url("https://mirror.example/x").is_ok());
        assert!(policy.check_url("https://unrelated.example/x").is_err());
        assert!(policy.check_url("https://api.os.uk/downloads").is_ok());
    }

    #[test]
    fn the_map_takes_the_utm_zone_of_its_position() {
        let registry = registered(&[]);
        let zone = |lat, lon| britain(&registry).crs_for(LatLon { lat, lon });
        assert_eq!(zone(51.5, -3.0), Crs::Utm30);
        assert_eq!(zone(52.0, 1.2), Crs::Utm31);
        assert_eq!(zone(57.0, -7.0), Crs::Utm29);
        assert_eq!(britain(&registry).info().crs, Crs::Utm30);
    }

    #[test]
    fn buildings_come_from_osm_and_there_is_no_alkis() {
        let registry = registered(&[]);
        let adapter = britain(&registry);
        assert!(adapter.buildings_from_osm());
        assert!(adapter.alkis().is_none());
    }

    #[test]
    fn the_osm_extracts_have_their_own_outlines() {
        let registry = registered(&[]);
        let adapter = britain(&registry);
        let count = adapter.info().osm.len();
        assert!(count > 1);
        for index in 0..count {
            assert!(adapter.extract_boundary(index).is_some(), "{index}");
        }
        assert!(adapter.extract_boundary(count).is_none());
        for extract in &adapter.info().osm {
            assert!(extract.prefix.starts_with("gb-") && extract.prefix.ends_with('_'));
            assert!(extract.megabytes > 0.0);
            assert!(!extract.label.is_empty() && !extract.geofabrik_path.is_empty());
        }
    }

    #[test]
    fn the_boundary_covers_the_three_countries() {
        let registry = registered(&[]);
        let boundary = britain(&registry).boundary();
        let at = |lat, lon| {
            let p = Crs::Utm33.forward(LatLon { lat, lon });
            geo_types::Point::new(p.easting, p.northing)
        };
        for (lat, lon) in [(51.5, -0.1), (51.48, -3.18), (55.95, -3.19)] {
            assert!(
                geo::Contains::contains(boundary, &at(lat, lon)),
                "{lat} {lon}"
            );
        }
        assert!(!geo::Contains::contains(boundary, &at(48.85, 2.35)));
    }

    #[test]
    fn there_are_ten_permit_sources_and_a_raster_backend_that_estimates() {
        let registry = registered(&[]);
        let adapter = britain(&registry);
        assert_eq!(adapter.permit_sources().len(), 10);
        let backend = adapter.rasters().expect("a raster backend");
        assert_eq!(backend.provider().id.as_str(), ID);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let env = EstimateEnv { cache: &cache };
        let at = |lat, lon| {
            let p = Crs::Utm33.forward(LatLon { lat, lon });
            BoundingBox {
                min_e: p.easting - 500.0,
                min_n: p.northing - 500.0,
                max_e: p.easting + 500.0,
                max_n: p.northing + 500.0,
            }
        };
        let area = |bbox: BoundingBox| EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
        };
        // London lies in England, Cardiff in Wales and Edinburgh in Scotland.
        for (lat, lon, what) in [
            (51.5, -0.1, "Environment Agency LiDAR DTM 1 m"),
            (51.48, -3.18, "Welsh Government LiDAR DTM 1 m"),
            (55.95, -3.19, "Scottish Land LiDAR DTM 0.5 m"),
        ] {
            let items = adapter.estimate(&area(at(lat, lon)), &env);
            assert_eq!(items.len(), 2);
            assert_eq!(items[1].what, what);
            assert_eq!(
                items[1].what,
                backend.estimate(&area(at(lat, lon)), &env)[1].what
            );
        }
    }

    fn used<'a>(provider: Option<&'static str>, terrain: Option<&'a WcsRecord>) -> UsedSources<'a> {
        UsedSources {
            raster_provider: provider.map(AdapterId::built_in),
            overlapped: Vec::new(),
            tiles: &[],
            orthophoto: None,
            terrain,
            surface: None,
            alkis: Vec::new(),
            alkis_datasets: Vec::new(),
            extra_layers: Vec::new(),
            extra_templates: Vec::new(),
            drawn_registers: &[],
        }
    }

    fn record(source: Option<&str>) -> WcsRecord {
        WcsRecord {
            source: source.map(Into::into),
            fetched: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
            bbox: [0.0; 4],
            date: None,
        }
    }

    #[test]
    fn the_credit_names_the_terrain_model_and_the_shift_grid_when_the_rasters_are_british() {
        let registry = registered(&[]);
        let adapter = britain(&registry);
        let english = record(Some("Environment Agency LiDAR DTM 1 m"));
        let lines = adapter.attribution(&used(Some(ID), Some(&english)));
        assert_eq!(lines.len(), 2);
        assert!(lines[0].text.contains("Environment Agency"));
        assert!(
            lines[0]
                .licence
                .as_deref()
                .is_some_and(|l| l.contains("Open Government Licence"))
        );
        assert!(lines[1].text.contains("OSTN15"));
        assert!(lines[1].licence.is_none());
    }

    #[test]
    fn there_is_no_credit_without_british_rasters_or_a_known_terrain_model() {
        let registry = registered(&[]);
        let adapter = britain(&registry);
        let english = record(Some("Environment Agency LiDAR DTM 1 m"));
        assert!(
            adapter
                .attribution(&used(Some("poland"), Some(&english)))
                .is_empty()
        );
        assert!(adapter.attribution(&used(None, Some(&english))).is_empty());
        assert!(adapter.attribution(&used(Some(ID), None)).is_empty());
        let unnamed = record(None);
        assert!(
            adapter
                .attribution(&used(Some(ID), Some(&unnamed)))
                .is_empty()
        );
        let unknown = record(Some("Another model"));
        assert!(
            adapter
                .attribution(&used(Some(ID), Some(&unknown)))
                .is_empty()
        );
    }
}
