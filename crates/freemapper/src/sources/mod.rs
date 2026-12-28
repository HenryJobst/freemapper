// SPDX-License-Identifier: AGPL-3.0-or-later

//! Data sources.

pub mod alkis;
pub mod alkis_nas;
#[cfg(test)]
mod hvbg;
#[cfg(test)]
mod lgv;
#[cfg(test)]
mod lvermgeo_sh;
pub mod osm;
pub mod osm_buildings;
pub mod photo_model;
pub mod region;
pub mod trees;
pub mod wms;
