// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the tests of the adapter share.

use freemapper_adapter_api::geometry::RegionBox;
use std::path::PathBuf;

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::fetch::{FetchMode, Fetcher};
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::{RasterProject, RasterRecords};
use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
use freemapper_adapter_api::registry::Registry;
use freemapper_georef::crs::Crs;

/// Runs `run` with an online environment on `fetcher`; the notes are dropped.
pub fn with_env<T>(fetcher: &dyn Fetcher, run: impl FnOnce(&mut AdapterEnv<'_>) -> T) -> T {
    with_env_notes(fetcher, run).0
}

/// [`with_env`] that also returns the ids of the notes.
pub fn with_env_notes<T>(
    fetcher: &dyn Fetcher,
    run: impl FnOnce(&mut AdapterEnv<'_>) -> T,
) -> (T, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let cache = CacheDir::new(dir.path().join("cache"));
    let regions = Registry::new();
    let mut notes = Vec::new();
    let mut progress = |note: Note| notes.push(note.id().to_string());
    let mut env = AdapterEnv {
        fetcher,
        regions: &regions,
        cache: &cache,
        mode: FetchMode::Online,
        today: chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap(),
        skip_surface: false,
        progress: &mut progress,
    };
    let result = run(&mut env);
    (result, notes)
}

/// [`with_env_notes`] with a cache that outlives the call.
pub fn with_cache<T>(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    run: impl FnOnce(&mut AdapterEnv<'_>) -> T,
) -> (T, Vec<String>) {
    let regions = Registry::new();
    let mut notes = Vec::new();
    let mut progress = |note: Note| notes.push(note.id().to_string());
    let mut env = AdapterEnv {
        fetcher,
        regions: &regions,
        cache,
        mode: FetchMode::Online,
        today: chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap(),
        skip_surface: false,
        progress: &mut progress,
    };
    let result = run(&mut env);
    (result, notes)
}

/// A project that only keeps the raster records.
#[derive(Default)]
pub struct TestProject {
    pub dir: PathBuf,
    pub tiles: Vec<TileRecord>,
    pub ndsm_tiles: Vec<NdsmRecord>,
    pub orthophoto: Option<WmsRecord>,
    pub terrain: Option<WcsRecord>,
    pub surface: Option<WcsRecord>,
}

impl RasterProject for TestProject {
    fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    fn region_bbox(&self) -> RegionBox {
        RegionBox::in_region_crs(crate::rasters::tests::area())
    }

    fn crs(&self) -> Crs {
        Crs::Utm32
    }

    fn records(&mut self) -> RasterRecords<'_> {
        RasterRecords {
            tiles: &mut self.tiles,
            ndsm_tiles: &mut self.ndsm_tiles,
            orthophoto: &mut self.orthophoto,
            terrain: &mut self.terrain,
            surface: &mut self.surface,
        }
    }

    fn save(&mut self) -> Result<(), freemapper_adapter_api::error::AdapterError> {
        Ok(())
    }
}
