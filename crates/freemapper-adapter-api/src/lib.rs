// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a region adapter of freemapper works with (ADR 0082).
//!
//! The engine, the generic readers (`freemapper-sources`) and the adapters share these types. The
//! crate knows no state and no service, and it has no HTTP client: `freemapper` brings the
//! fetcher that talks to the network.
//!
//! Terms follow `docs/glossary.md`.

pub mod adapter;
pub mod alkis;
pub mod auth;
pub mod cache;
pub mod clock;
pub mod codes;
pub mod credit;
pub mod endpoints;
pub mod env;
pub mod error;
pub mod estimate;
pub mod extras;
pub mod fetch;
pub mod fs;
pub mod geometry;
pub mod hints;
pub mod info;
pub mod note;
pub mod permits;
pub mod pointcloud;
pub mod policy;
pub mod project;
pub mod rasters;
pub mod records;
pub mod registry;
pub mod tags;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod trust;
