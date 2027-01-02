// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Belgium: Flanders, Wallonia and the Brussels-Capital Region, each with
//! the services of its own. The crate knows the api crate and the source readers, and nothing of
//! the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod across;
pub mod belgium;
pub mod brussels;
pub mod cloud;
pub mod flanders;
pub mod grb;
pub mod hints;
pub mod kinds;
pub mod lambert2008;
pub mod lambert72;
pub mod lambert_ortho;
pub mod permits;
pub mod rasters;
pub mod wallonia;
pub mod walloon_terrain;

pub use belgium::{register, register_with_hosts};
pub use rasters::SPW_TRUST;

#[cfg(test)]
mod fetch_tests;
