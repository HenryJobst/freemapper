// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the adapter of a country with one region does not have to write itself: its info, what it
//! declares, its host list and its outline (ADR 0324). The adapter keeps the zone of its maps,
//! its credits and its backends.

use std::collections::BTreeMap;
use std::sync::Arc;

use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::error::Remedy;
use freemapper_adapter_api::info::{
    Country, Coverage, Declared, Names, OsmExtractInfo, PreviewInfo, RegionInfo,
};
use freemapper_adapter_api::policy::{Owner, UrlPolicy};
use freemapper_adapter_api::records::AdapterId;
use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};
use freemapper_georef::crs::Crs;
use geo_types::MultiPolygon;
use geojson::GeoJson;

use crate::boundary::projected;

/// What a person knows about a region and nothing can derive. The fields of [`RegionInfo`] and
/// [`Declared`] carry the same names.
pub struct RegionFacts {
    pub id: &'static str,
    pub provider: &'static str,
    pub names: Names,
    pub crs: Crs,
    pub country: Country,
    pub coverage: Coverage,
    /// See [`RegionInfo::cadastre_label`].
    pub cadastre_label: &'static str,
    pub object_id_prefix: Option<&'static str>,
    pub credit_short: Option<&'static str>,
    pub preview: Option<PreviewInfo>,
    /// What the name of the cached OSM extract starts with (`no_`).
    pub osm_prefix: &'static str,
    pub revision: u32,
    /// Year, month and day of the last check against the services.
    pub verified: (i32, u32, u32),
}

/// The parts of an adapter that [`RegionAdapter::info`], `declared`, `policy` and `boundary`
/// hand out.
pub struct RegionShell {
    pub info: RegionInfo,
    pub declared: Declared,
    pub policy: UrlPolicy,
    pub boundary: MultiPolygon<f64>,
}

impl RegionShell {
    /// The shell of a region with the outline `outline`: one GeoJSON feature in WGS 84 whose
    /// properties name its OSM extract (`path`, `name`, `megabytes`). Otherwise as [`Self::new`].
    /// The outline is embedded in the program, so a fault in it panics.
    pub fn from_outline(
        facts: RegionFacts,
        outline: &str,
        hosts: &[&str],
        allowed: &[String],
    ) -> Self {
        let GeoJson::Feature(outline) = outline.parse().expect("the outline is GeoJSON") else {
            panic!("the outline is a feature");
        };
        let property = |name| outline.property(name).expect("embedded extract property");
        let string = |name| property(name).as_str().expect("embedded string");
        let extract = (
            string("path"),
            string("name"),
            property("megabytes").as_f64().expect("embedded size"),
        );
        Self::new(facts, projected(&outline), extract, hosts, allowed)
    }

    /// The shell of a region whose `boundary` (EPSG:25833) and OSM extract (Geofabrik path,
    /// name, size in MB) do not come from one outline. The adapter asks `hosts` and the
    /// `allowed` ones a person added; a name among those that is no host is left out. The
    /// hosts are embedded in the program, so a fault in them panics.
    pub fn new(
        facts: RegionFacts,
        boundary: MultiPolygon<f64>,
        extract: (&str, &str, f64),
        hosts: &[&str],
        allowed: &[String],
    ) -> Self {
        let mut policy = UrlPolicy::new(hosts.iter().copied()).expect("the hosts are DNS names");
        for host in allowed {
            if let Ok(wider) = policy.clone().with_hosts([host.as_str()]) {
                policy = wider;
            }
        }
        let policy = policy.owned_by(Owner {
            adapter: facts.id.into(),
            name: facts.names.en.clone(),
            remedy: Remedy::AllowHost,
        });
        let (year, month, day) = facts.verified;
        Self {
            declared: Declared {
                revision: facts.revision,
                hosts: hosts.iter().map(|h| (*h).to_string()).collect(),
                last_verified: chrono::NaiveDate::from_ymd_opt(year, month, day),
            },
            policy,
            boundary,
            info: RegionInfo {
                id: AdapterId::built_in(facts.id),
                provider: AdapterId::built_in(facts.provider),
                names: facts.names,
                crs: facts.crs,
                country: facts.country,
                cadastre_label: facts.cadastre_label,
                coverage: facts.coverage,
                object_id_prefix: facts.object_id_prefix.map(str::to_owned),
                osm: vec![OsmExtractInfo {
                    geofabrik_path: extract.0.to_owned(),
                    label: extract.1.to_owned(),
                    prefix: facts.osm_prefix.to_owned(),
                    megabytes: extract.2,
                }],
                credit_short: facts.credit_short.map(str::to_owned),
                preview: facts.preview,
            },
        }
    }
}

/// Adds the adapter `make` builds to `registry`, with the hosts a person allowed for the
/// adapter `id`, by adapter id.
pub fn register_with_hosts<A: RegionAdapter + 'static>(
    registry: &mut Registry,
    id: &str,
    extra: &BTreeMap<String, Vec<String>>,
    make: impl FnOnce(&[String]) -> A,
) -> Result<(), DuplicateAdapter> {
    let allowed = extra.get(id).map_or(&[][..], Vec::as_slice);
    registry.add(Arc::new(make(allowed)))
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
