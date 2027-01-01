// SPDX-License-Identifier: AGPL-3.0-or-later

//! A project folder for the tests of this crate.

use freemapper_adapter_api::geometry::RegionBox;
use std::path::{Path, PathBuf};

use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::project::{RasterProject, RasterRecords};
use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
use freemapper_georef::crs::{BoundingBox, Crs};

pub struct TestProject {
    pub dir: PathBuf,
    pub area: BoundingBox,
    pub tiles: Vec<TileRecord>,
    pub ndsm_tiles: Vec<NdsmRecord>,
    pub orthophoto: Option<WmsRecord>,
    pub terrain: Option<WcsRecord>,
    pub surface: Option<WcsRecord>,
}

impl TestProject {
    pub fn new(dir: &Path, area: BoundingBox) -> Self {
        std::fs::create_dir_all(dir).unwrap();
        Self {
            dir: dir.to_path_buf(),
            area,
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        }
    }
}

impl RasterProject for TestProject {
    fn records(&mut self) -> RasterRecords<'_> {
        RasterRecords {
            tiles: &mut self.tiles,
            ndsm_tiles: &mut self.ndsm_tiles,
            orthophoto: &mut self.orthophoto,
            terrain: &mut self.terrain,
            surface: &mut self.surface,
        }
    }

    fn save(&mut self) -> Result<(), AdapterError> {
        Ok(())
    }

    fn dir(&self) -> &Path {
        &self.dir
    }

    fn region_bbox(&self) -> RegionBox {
        RegionBox::in_region_crs(self.area)
    }

    fn crs(&self) -> Crs {
        Crs::Utm35
    }
}
