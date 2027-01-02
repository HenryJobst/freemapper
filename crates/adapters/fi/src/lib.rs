// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Finland: the terrain model (2 m) and the orthophoto of the National Land
//! Survey (Maanmittauslaitos, NLS), in ETRS-TM35FIN. Every request carries the person's free API
//! key ([`keyed`]). The crate knows the api crate and the source readers, and nothing of the
//! engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod cloud;
pub mod finland;
pub mod hints;
pub mod keyed;
pub mod kinds;
pub mod maastotiedot;
pub mod permits;
pub mod rasters;

pub use finland::{register, register_with_hosts, register_with_key};
