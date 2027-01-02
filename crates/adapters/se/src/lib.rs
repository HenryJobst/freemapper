// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Sweden (ADR 0204): one national adapter, `sweden`, whose addresses are
//! its manifest (`manifests/sweden/manifest.toml`, ADR 0189) and whose code reads what no
//! manifest table says: the STAC catalogues of Lantmäteriet, the terrain model by range, the
//! point clouds and the land cover. The crate knows the api crate and the source readers, and
//! nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod hints;
/// The messages only this adapter has.
pub mod kinds;
mod messages {
    freemapper_adapter_api::adapter_catalog!();
}
mod account;
pub mod copc;
pub mod marktacke;
pub mod monuments;
mod orthophoto;
pub mod permits;
pub mod stac_terrain;
pub mod sweden;

pub use sweden::{SWEDEN, register, register_with_hosts};

/// The manifest of Sweden, for the service check.
pub const MANIFEST: &str = sweden::MANIFEST;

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
