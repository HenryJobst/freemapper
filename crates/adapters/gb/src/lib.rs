// SPDX-License-Identifier: AGPL-3.0-or-later

//! Data sources for Great Britain (England, Scotland and Wales).

pub mod terrain50;

mod permits;
mod region;

pub use region::register;

/// Published endpoint configuration used by the adapter and the service probe.
pub const SOURCES_TOML: &str = include_str!("../data/sources.toml");

mod ostn15;
mod rasters;
