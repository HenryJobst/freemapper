// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Belgium: Flanders, Wallonia and the Brussels-Capital Region, each with
//! the services of its own. The crate knows the api crate and the source readers, and nothing of
//! the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod belgium;
pub mod brussels;
pub mod flanders;
pub mod grb;
pub mod lambert72;
pub mod rasters;

pub use belgium::{register, register_with_hosts};
