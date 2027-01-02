// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of the Netherlands: the terrain and surface model (AHN), the aerial
//! photographs, the buildings (BAG) and the large-scale topography (BGT) of PDOK, all in the CRS
//! of the map. The crate knows the api crate and the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod cadastre;
pub mod cloud;
pub mod hints;
pub mod kinds;
pub mod netherlands;
pub mod permits;
pub mod potree;
pub mod rasters;
pub mod rd;
pub mod topography;

pub use netherlands::{register, register_with_hosts};
