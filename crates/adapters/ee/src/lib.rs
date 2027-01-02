// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Estonia: the terrain model and the surface model of 1 m, the orthophoto
//! the laser point clouds and the Estonian Topographic Database (ETAK) of the Land and Spatial
//! Development Board; paths from OpenStreetMap. The crate knows the api crate and the source readers, and nothing of the
//! engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod cadastre;
pub mod cloud;
pub mod estonia;
pub mod hints;
pub mod kinds;
pub mod lest;
pub mod orthophoto;
pub mod permits;
pub mod rasters;
pub mod sheets;
#[cfg(test)]
mod testing;

pub use estonia::{register, register_with_hosts};
