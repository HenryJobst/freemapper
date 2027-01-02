// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Denmark: the terrain and surface model (DHM) and the orthophoto of
//! Datafordeler and the buildings and land use of GeoDanmark, in the CRS of the map. Every request carries the person's free API key
//! ([`keyed`]). The crate knows the api crate and the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod denmark;
pub mod geodanmark;
pub mod hints;
pub mod keyed;
pub mod kinds;
pub mod permits;
pub mod rasters;

pub use denmark::{register, register_with_hosts, register_with_key};
