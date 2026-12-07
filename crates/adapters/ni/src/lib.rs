// SPDX-License-Identifier: AGPL-3.0-or-later

//! Data sources for Northern Ireland.

pub mod dtm;

mod irish_grid;
mod lidar;
mod permits;
mod rasters;
mod region;

pub use region::register;

/// Published endpoint configuration used by the adapter and the service probe.
pub const SOURCES_TOML: &str = include_str!("../data/sources.toml");
