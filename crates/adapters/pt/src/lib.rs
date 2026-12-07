// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of mainland Portugal, `portugal`: the terrain tiles, the orthophoto and the
//! land cover of the DGT, and the OSM extract of Geofabrik. The crate knows the api crate and the
//! source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod cos;
pub mod orthophoto;
pub mod portugal;
pub mod rasters;
pub mod tiles;
pub mod tm06;

pub use portugal::{register, register_with_hosts};
