// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapter of Austria (ADR 0215): one national adapter, `austria`, that reads the open
//! geodata of the BEV (the federal office of metrology and surveying): the terrain model and the
//! surface model from airborne laser scanning, 1 m cells in 50 km tiles of ETRS89-extended /
//! LAEA Europe ([`rasters`], read by range and warped into UTM 32 or 33), and the orthophoto of
//! basemap.at as map tiles ([`orthophoto`], ADR 0216). Buildings, paths and land use come from
//! OpenStreetMap. The crate knows the api crate and the source readers, and nothing of the engine.
//!
//! Terms follow `docs/glossary.md`.

pub mod austria;
pub mod boundaries;
pub mod buildings;
pub mod hints;
pub mod kinds;
pub mod laea;
pub mod orthophoto;
pub mod permits;
pub mod rasters;

pub use austria::{AUSTRIA, register, register_with_hosts};
