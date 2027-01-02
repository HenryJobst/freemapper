// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Poland (ADR 0164): one national adapter, `polska`, whose OSM extracts
//! are those of the voivodeships. The crate knows the api crate and the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod hints;
/// The messages only this adapter has.
pub mod kinds;
mod messages {
    freemapper_adapter_api::adapter_catalog!();
}
pub mod bdot10k;
pub mod bdot_roads;
pub mod egib;
pub mod gugik_index;
pub mod permits;
pub mod polska;
pub mod rasters;
pub mod sheets;

pub use polska::{register, register_with_hosts};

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
