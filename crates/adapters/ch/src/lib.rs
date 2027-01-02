// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Switzerland (ADR 0208): one national adapter, `switzerland`, that reads the
//! open geodata of swisstopo: the terrain model swissALTI3D and the surface model swissSURFACE3D
//! as tiles in LV95 ([`rasters`], read by range and warped into UTM 32), and the orthophoto
//! SWISSIMAGE through the WMS of the federal geoportal. The land cover comes from swissTLM3D
//! ([`tlm`], ADR 0209); buildings and paths come from OpenStreetMap. The crate knows the api crate and the source readers, and nothing
//! of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod cloud;
pub mod hints;
pub mod kinds;
pub mod lv95;
pub mod permits;
pub mod rasters;
pub mod switzerland;
pub mod tlm;

pub use switzerland::{SWITZERLAND, register, register_with_hosts};
