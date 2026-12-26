// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapters of Italy, one region at a time; so far Emilia-Romagna: the terrain models
//! (WCS) and the orthophotos (WMS) of the region. Buildings, land use and paths come from
//! OpenStreetMap. The crate knows the api crate and the source readers, and nothing of
//! the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod emilia_romagna;
pub mod orthophoto;
pub mod rasters;
#[cfg(test)]
mod testing;

pub use emilia_romagna::{register, register_with_hosts};
