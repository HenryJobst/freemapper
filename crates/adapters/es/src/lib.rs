// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Spain (the mainland, the Balearic and the Canary Islands), `spain`: the
//! data of IGN and the Catastro, and the regional OSM extracts of Geofabrik. The crate knows the api
//! crate and the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod cadastre;
pub mod rasters;
pub mod spain;

pub use spain::{register, register_with_hosts};

mod manual;
