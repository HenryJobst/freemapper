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

use crate::permits::Councils;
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

#[derive(serde::Deserialize)]
struct PermitConfig {
    ons_councils_arcgis: String,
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
        permits: vec![Box::new(Councils {
            endpoint: sources.permits.ons_councils_arcgis,
        })],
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
        let Some(text) = used
            .terrain
            .and_then(|r| r.source.as_deref())
            .and_then(rasters::credit)
        else {
            return Vec::new();
        };
        vec![
            CreditLine::with_licence(text, self.licence_credit.as_str()),
            CreditLine::new("OSTN15 transformation derived from Ordnance Survey (BSD-2-Clause)"),
        ]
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
