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
use crate::rasters::{self, NorthernIrishTerrain, TerrainSources};

const ID: &str = "northernireland";

/// Northern Ireland: OpenStreetMap, the LiDAR of OpenDataNI and the OSNI 50 m DTM (ADR 0248). It shares
/// [`Country::Gb`] with Great Britain: both are the United Kingdom, and their grounds do not
/// meet, so an area can lie in only one of them. Its permit notes name the councils, the
/// protected sites of the NIEA and the historic designations of the Department for Communities
/// (stage 3 of the ADR).
struct NorthernIreland {
    info: RegionInfo,
    policy: UrlPolicy,
    declared: Declared,
    terrain: NorthernIrishTerrain,
    licence_credit: String,
    boundary: MultiPolygon<f64>,
    extracts: Vec<MultiPolygon<f64>>,
    permits: Vec<Box<dyn PermitSource>>,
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

/// Registers Northern Ireland with the permitted additional hosts for its data sources.
pub fn register(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    let sources: SourceConfig = toml::from_str(crate::SOURCES_TOML).expect("embedded NI sources");
    let mut policy = UrlPolicy::new(sources.net.hosts.iter().map(String::as_str))
        .expect("NI source hosts are DNS names");
    for host in extra.get(ID).into_iter().flatten() {
        if let Ok(allowed) = policy.clone().with_hosts([host.as_str()]) {
            policy = allowed;
        }
    }
    let policy = policy.owned_by(Owner {
        adapter: ID.into(),
        name: "Northern Ireland".into(),
        remedy: Remedy::AllowHost,
    });
    let boundaries: FeatureCollection = include_str!("../data/boundary.geojson")
        .parse()
        .expect("embedded Natural Earth boundary");
    let outlines: Vec<_> = boundaries.features.iter().map(projected).collect();
    let extracts: FeatureCollection = include_str!("../data/extracts.geojson")
        .parse()
        .expect("embedded Geofabrik extract");
    let info = RegionInfo {
        id: AdapterId::built_in(ID),
        provider: AdapterId::built_in(ID),
        names: Names {
            en: "Northern Ireland".into(),
            de: "Nordirland".into(),
            pl: Some("Irlandia Północna".into()),
            cs: Some("Severní Irsko".into()),
            fr: Some("Irlande du Nord".into()),
            it: Some("Irlanda del Nord".into()),
        },
        // The province lies on both sides of 6° W; a map takes the zone of its centre.
        crs: Crs::Utm29,
        country: Country::Gb,
        coverage: Coverage::Rasters,
        object_id_prefix: None,
        osm: extracts.features.iter().map(extract_info).collect(),
        credit_short: None,
        preview: None,
    };
    registry.add(Arc::new(NorthernIreland {
        info,
        terrain: NorthernIrishTerrain::new(ID, policy.clone(), sources.terrain),
        policy,
        declared: Declared {
            revision: 1,
            hosts: sources.net.hosts,
            last_verified: None,
        },
        licence_credit: sources.licence_credit,
        boundary: unary_union(&outlines),
        extracts: extracts.features.iter().map(projected).collect(),
        permits: sources.permits.sources(),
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
        prefix: format!("ni-{}_", string("id")),
        megabytes: property("megabytes").as_f64().expect("embedded size"),
    }
}

impl RegionAdapter for NorthernIreland {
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
        let terrain = used.terrain.and_then(|r| r.source.as_deref());
        if !used.rasters_from(ID) {
            return Vec::new();
        }
        rasters::credits(terrain.unwrap_or_default())
            .iter()
            .map(|credit| CreditLine::with_licence(*credit, self.licence_credit.as_str()))
            .collect()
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

    fn ni(registry: &Registry) -> &dyn RegionAdapter {
        registry.get(ID).expect("Northern Ireland is registered")
    }

    fn at(lat: f64, lon: f64) -> geo_types::Point<f64> {
        let p = Crs::Utm33.forward(LatLon { lat, lon });
        geo_types::Point::new(p.easting, p.northing)
    }

    #[test]
    fn northern_ireland_is_registered_once_as_a_part_of_the_united_kingdom() {
        let mut registry = registered(&[]);
        let adapter = ni(&registry);
        assert_eq!(adapter.info().country, Country::Gb);
        assert_eq!(adapter.info().coverage, Coverage::Rasters);
        assert_eq!(adapter.info().names.en, "Northern Ireland");
        assert_eq!(adapter.info().names.de, "Nordirland");
        assert!(adapter.info().preview.is_none());
        assert!(register(&mut registry, &BTreeMap::new()).is_err());
    }

    #[test]
    fn requests_are_held_to_the_declared_hosts_and_the_ones_the_person_added() {
        let registry = registered(&[]);
        let declared = ni(&registry).declared().unwrap();
        assert_eq!(declared.revision, 1);
        assert!(
            declared
                .hosts
                .iter()
                .any(|h| h == "admin.opendatani.gov.uk")
        );
        let policy = ni(&registry).policy().unwrap();
        assert!(
            policy
                .check_url("https://admin.opendatani.gov.uk/dataset/x")
                .is_ok()
        );
        // The redirect of the download leads to the R2 bucket of OpenDataNI.
        assert!(
            policy
                .check_url("https://83025b28472d6aa2bf5ae59f3724aa78.eu.r2.cloudflarestorage.com/dx-ni-prod/x.zip")
                .is_ok()
        );
        // The permit notes ask the ArcGIS services of the ONS, DAERA and the Department for
        // Communities.
        for host in [
            "services1.arcgis.com",
            "services-eu1.arcgis.com",
            "services2.arcgis.com",
        ] {
            assert!(
                policy.check_url(&format!("https://{host}/x")).is_ok(),
                "{host}"
            );
        }
        assert!(policy.check_url("https://elsewhere.example/x").is_err());
        let registry = registered(&[
            ("northernireland", &["mirror.example"]),
            ("other", &["unrelated.example"]),
        ]);
        let policy = ni(&registry).policy().unwrap();
        assert!(policy.check_url("https://mirror.example/x").is_ok());
        assert!(policy.check_url("https://unrelated.example/x").is_err());
    }

    #[test]
    fn the_map_takes_the_utm_zone_of_its_centre() {
        let registry = registered(&[]);
        let zone = |lat, lon| ni(&registry).crs_for(LatLon { lat, lon });
        // Belfast lies east of 6° W, Derry and Enniskillen west of it.
        assert_eq!(zone(54.58, -5.93), Crs::Utm30);
        assert_eq!(zone(55.0, -7.31), Crs::Utm29);
        assert_eq!(zone(54.34, -7.64), Crs::Utm29);
    }

    #[test]
    fn the_boundary_holds_the_province_and_not_the_republic_or_great_britain() {
        let registry = registered(&[]);
        let boundary = ni(&registry).boundary();
        // Belfast, Derry, Enniskillen, Newry.
        for (lat, lon) in [
            (54.58, -5.93),
            (55.0, -7.31),
            (54.34, -7.64),
            (54.18, -6.34),
        ] {
            assert!(
                geo::Contains::contains(boundary, &at(lat, lon)),
                "{lat} {lon}"
            );
        }
        // Dublin, Donegal town, Dundalk, Glasgow.
        for (lat, lon) in [(53.35, -6.26), (54.65, -8.11), (54.0, -6.4), (55.86, -4.25)] {
            assert!(
                !geo::Contains::contains(boundary, &at(lat, lon)),
                "{lat} {lon}"
            );
        }
    }

    #[test]
    fn the_osm_extract_of_the_island_has_its_outline() {
        let registry = registered(&[]);
        let adapter = ni(&registry);
        let osm = &adapter.info().osm;
        assert_eq!(osm.len(), 1);
        assert_eq!(
            osm[0].url(),
            "https://download.geofabrik.de/europe/ireland-and-northern-ireland/ireland-and-northern-ireland-latest.osm.pbf"
        );
        assert_eq!(osm[0].prefix, "ni-ireland-and-northern-ireland_");
        assert!(osm[0].megabytes > 100.0);
        let outline = adapter.extract_boundary(0).unwrap();
        assert!(geo::Contains::contains(outline, &at(54.58, -5.93)));
        assert!(geo::Contains::contains(outline, &at(53.35, -6.26)));
        assert!(adapter.extract_boundary(1).is_none());
    }

    #[test]
    fn buildings_come_from_osm_and_the_permit_notes_have_eight_sources() {
        let registry = registered(&[]);
        let adapter = ni(&registry);
        assert!(adapter.buildings_from_osm());
        assert!(adapter.alkis().is_none());
        assert_eq!(adapter.permit_sources().len(), 8);
    }

    #[test]
    fn the_estimate_is_that_of_the_terrain() {
        let registry = registered(&[]);
        let adapter = ni(&registry);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let env = EstimateEnv { cache: &cache };
        let p = Crs::Utm33.forward(LatLon {
            lat: 54.58,
            lon: -5.93,
        });
        let bbox = BoundingBox {
            min_e: p.easting - 500.0,
            min_n: p.northing - 500.0,
            max_e: p.easting + 500.0,
            max_n: p.northing + 500.0,
        };
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        };
        let items = adapter.estimate(&area, &env);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].what, "OSNI 50 m DTM");
        assert!(!items[0].cached);
        assert_eq!(
            adapter.rasters().unwrap().provider().id.as_str(),
            "northernireland"
        );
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
            fetched: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            bbox: [0.0; 4],
            date: None,
        }
    }

    #[test]
    fn the_credit_names_osni_and_the_open_government_licence() {
        let registry = registered(&[]);
        let adapter = ni(&registry);
        let dtm = record(Some("OSNI 50 m DTM"));
        let lines = adapter.attribution(&used(Some(ID), Some(&dtm)));
        assert_eq!(lines.len(), 1);
        assert!(lines[0].text.contains("OSNI Open Data 50 m DTM"));
        assert!(lines[0].text.contains("Land & Property Services"));
        assert!(
            lines[0]
                .licence
                .as_deref()
                .is_some_and(|l| l.contains("Open Government Licence v3.0"))
        );
        // Not for the rasters of another region or a model it did not use.
        assert!(
            adapter
                .attribution(&used(Some("greatbritain"), Some(&dtm)))
                .is_empty()
        );
        assert!(adapter.attribution(&used(Some(ID), None)).is_empty());
        let other = record(Some("OS Terrain 50"));
        assert!(
            adapter
                .attribution(&used(Some(ID), Some(&other)))
                .is_empty()
        );
    }
}
