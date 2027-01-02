// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Norway: the terrain and surface model of Kartverket (Geonorge WCS),
//! asked for in the UTM zone of the map. There is no orthophoto (Norge i bilder needs a GeoID
//! account, which a private person does not get) and no cadastre: buildings, land use and paths
//! come from OpenStreetMap. The crate knows the api crate and the source readers, and nothing of
//! the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod hints;
pub mod kinds;
pub mod norway;
pub mod permits;
pub mod rasters;

pub use norway::{register, register_with_hosts};
