// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of France (metropolitan France and Corsica), `france`: the data of IGN from
//! the Geoplateforme and the regional OSM extracts of Geofabrik. The crate knows the api crate and
//! the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod hints;
/// The messages only this adapter has.
pub mod kinds;
mod messages {
    freemapper_adapter_api::adapter_catalog!();
}
pub mod boundaries;
pub mod cadastre;
pub mod cloud;
pub mod france;
pub mod gpu;
pub mod lambert93;
pub mod permits;
pub mod rasters;
mod remote;

pub use france::{register, register_with_hosts};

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
