// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapters of Italy, one region at a time: Emilia-Romagna, Trentino and South
//! Tyrol, each with the terrain and the orthophotos of its government. Buildings, land use and paths come from
//! OpenStreetMap. The crate knows the api crate and the source readers, and nothing of
//! the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod hints;
/// The messages only this adapter has.
pub mod kinds;
mod messages {
    freemapper_adapter_api::adapter_catalog!();
}
pub mod bz_permits;
pub mod bz_rasters;
pub mod emilia_romagna;
pub mod orthophoto;
pub mod rasters;
pub mod south_tyrol;
#[cfg(test)]
mod testing;
pub mod tn_cloud;
pub mod tn_permits;
pub mod tn_rasters;
pub mod trentino;

use std::collections::BTreeMap;

use freemapper_adapter_api::registry::{DuplicateAdapter, Registry};

/// Adds the adapters of Italy to `registry`, with the hosts a person allowed for each, by
/// adapter id.
pub fn register_with_hosts(
    registry: &mut Registry,
    extra: &BTreeMap<String, Vec<String>>,
) -> Result<(), DuplicateAdapter> {
    emilia_romagna::register_with_hosts(registry, extra)?;
    trentino::register_with_hosts(registry, extra)?;
    south_tyrol::register_with_hosts(registry, extra)
}

#[cfg(test)]
mod catalog_tests {
    #[test]
    fn the_messages_of_the_adapter_are_complete_and_used() {
        freemapper_adapter_api::testing::assert_catalog(
            &crate::messages::NOTES,
            env!("CARGO_MANIFEST_DIR"),
        );
    }
}
