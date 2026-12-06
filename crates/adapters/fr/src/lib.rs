// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of France (metropolitan France and Corsica), `france`: the data of IGN from
//! the Geoplateforme and the regional OSM extracts of Geofabrik. The crate knows the api crate and
//! the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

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
