// SPDX-License-Identifier: AGPL-3.0-or-later

//! Data sources for Great Britain (England, Scotland and Wales).

pub mod hints;
/// The messages only this adapter has.
pub mod kinds;
mod messages {
    freemapper_adapter_api::adapter_catalog!();
}
pub mod terrain50;

mod permits;
mod region;

pub use region::register;

/// Published endpoint configuration used by the adapter and the service probe.
pub const SOURCES_TOML: &str = include_str!("../data/sources.toml");

mod ostn15;
mod rasters;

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
