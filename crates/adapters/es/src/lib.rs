// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Spain (the mainland, the Balearic and the Canary Islands), `spain`: the
//! data of IGN and the Catastro, and the regional OSM extracts of Geofabrik. The crate knows the api
//! crate and the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

/// The messages only this adapter has.
mod messages {
    freemapper_adapter_api::adapter_catalog!();
}
pub mod cadastre;
pub mod rasters;
pub mod spain;

pub use spain::{register, register_with_hosts};

mod manual;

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
