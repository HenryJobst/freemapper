// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter as the engine uses it: a fetch in each region against a served map, the estimate,
//! the credit line and the regions of a map area.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::credit::UsedSources;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::FetchMode;
use freemapper_adapter_api::project::{RasterProject, RasterRecords};
use freemapper_adapter_api::records::{
    AdapterId, NdsmRecord, Part, TileRecord, WcsRecord, WmsRecord,
};
use freemapper_adapter_api::registry::Registry;
use freemapper_adapter_api::testing::MapFetcher;
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::{encode_float_geotiff, stored_grid};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::wms::ORTHOPHOTO_PIXEL_M;

use crate::belgium::Belgium;
use crate::flanders::{Model, coverage_url, pieces, source_box};
use crate::rasters::{FLANDERS_WMS, Territory, utm31};
use crate::{brussels, wallonia, walloon_terrain};

const SIDE: f64 = 40.0;

fn area_at(lat: f64, lon: f64) -> BoundingBox {
    let c = utm31(lat, lon);
    BoundingBox {
        min_e: c.0.floor(),
        min_n: c.1.floor(),
        max_e: c.0.floor() + SIDE,
        max_n: c.1.floor() + SIDE,
    }
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()
}

struct Project {
    dir: PathBuf,
    area: BoundingBox,
    tiles: Vec<TileRecord>,
    ndsm_tiles: Vec<NdsmRecord>,
    orthophoto: Option<WmsRecord>,
    terrain: Option<WcsRecord>,
    surface: Option<WcsRecord>,
}

impl Project {
    fn new(dir: &Path, area: BoundingBox) -> Self {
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

impl RasterProject for Project {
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

    fn region_bbox(&self) -> BoundingBox {
        self.area
    }

    fn crs(&self) -> Crs {
        Crs::Utm31
    }
}

/// A fetch of `area` with `fetcher`; `mode` online or offline; the cache folder is `cache`.
fn fetch(
    fetcher: &MapFetcher,
    mode: FetchMode,
    cache: &Path,
    project: &mut Project,
) -> Result<(), AdapterError> {
    let registry = Registry::new();
    let cache = CacheDir::new(cache.to_path_buf());
    let mut progress = |_| {};
    let mut env = AdapterEnv {
        fetcher,
        regions: &registry,
        cache: &cache,
        mode,
        today: today(),
        skip_surface: false,
        progress: &mut progress,
    };
    let area = project.area;
    Belgium::new(&[])
        .rasters()
        .unwrap()
        .fetch(&mut env, project, &area)
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([40, 80, 120, 255]));
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    bytes
}

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(width, height, image::Rgb([40, 80, 120]));
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90)
        .encode(
            image.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();
    bytes
}

/// A height model of `z` metres over `source` (Lambert 72) as a Float32 GeoTIFF.
fn heights(source: &BoundingBox, z: f32) -> Vec<u8> {
    let grid = GridSpec {
        west: source.min_e,
        north: source.max_n,
        pixel_size: 1.0,
        width: (source.max_e - source.min_e) as u32,
        height: (source.max_n - source.min_n) as u32,
    };
    encode_float_geotiff(&Raster::filled(grid, z)).unwrap()
}

fn multipart(tiff: &[u8]) -> Vec<u8> {
    let mut bytes =
        b"--wcs\r\nContent-Type: application/gml+xml\r\n\r\n<gml/>\r\n--wcs\r\nContent-Type: image/tiff\r\n\r\n"
            .to_vec();
    bytes.extend_from_slice(tiff);
    bytes.extend_from_slice(b"\r\n--wcs--\r\n");
    bytes
}

fn data(project: &Project, file: &str) -> bool {
    project.dir.join("data").join(file).is_file()
}

#[test]
fn flanders_stores_the_orthophoto_and_both_models() {
    let area = area_at(50.879, 4.700);
    let fetcher = MapFetcher::default();
    fetcher.insert_prefix(&format!("{}?", FLANDERS_WMS.url), jpeg(200, 200));
    for piece in pieces(&GridSpec::covering(&area, 1.0)) {
        let source = source_box(&piece, Crs::Utm31).unwrap();
        fetcher.insert(
            &coverage_url(Model::Dtm, &source),
            multipart(&heights(&source, 60.0)),
        );
        fetcher.insert(
            &coverage_url(Model::Dsm, &source),
            multipart(&heights(&source, 72.0)),
        );
    }
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project).unwrap();
    for file in ["dgm1.tif", "dom1.tif", "orthophoto-wms.jpg"] {
        assert!(data(&project, file), "{file}");
    }
    assert!(project.terrain.is_some() && project.surface.is_some() && project.orthophoto.is_some());
}

#[test]
fn offline_a_flemish_map_needs_what_an_online_run_stored() {
    let area = area_at(50.879, 4.700);
    let fetcher = MapFetcher::default();
    fetcher.insert_prefix(&format!("{}?", FLANDERS_WMS.url), jpeg(200, 200));
    for piece in pieces(&GridSpec::covering(&area, 1.0)) {
        let source = source_box(&piece, Crs::Utm31).unwrap();
        fetcher.insert(
            &coverage_url(Model::Dtm, &source),
            multipart(&heights(&source, 60.0)),
        );
        fetcher.insert(
            &coverage_url(Model::Dsm, &source),
            multipart(&heights(&source, 72.0)),
        );
    }
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    // Nothing stored yet: offline fails and asks for nothing.
    let nothing = MapFetcher::default();
    assert!(fetch(&nothing, FetchMode::Offline, scratch.path(), &mut project).is_err());
    assert!(nothing.log.borrow().is_empty());
    fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project).unwrap();
    fetch(&nothing, FetchMode::Offline, scratch.path(), &mut project).unwrap();
    assert!(nothing.log.borrow().is_empty());
}

#[test]
fn brussels_stores_the_orthophoto_and_the_terrain_and_no_surface_model() {
    let area = area_at(50.847, 4.357);
    let fetcher = MapFetcher::default();
    for piece in pieces(&GridSpec::covering(&area, ORTHOPHOTO_PIXEL_M)) {
        let source = source_box(&piece, Crs::Utm31).unwrap();
        let (w, h) = (
            ((source.max_e - source.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32,
            ((source.max_n - source.min_n) / ORTHOPHOTO_PIXEL_M).round() as u32,
        );
        fetcher.insert(&brussels::orthophoto_url(&source), png(w, h));
    }
    for piece in pieces(&GridSpec::covering(&area, 1.0)) {
        let source = source_box(&piece, Crs::Utm31).unwrap();
        fetcher.insert(&brussels::terrain_url(&source), heights(&source, 90.0));
    }
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project).unwrap();
    assert!(data(&project, "dgm1.tif"));
    assert!(data(&project, "orthophoto-wms.jpg"));
    assert!(!data(&project, "dom1.tif"));
    assert!(project.terrain.is_some() && project.surface.is_none());
    // Offline, the stored model is enough.
    let nothing = MapFetcher::default();
    fetch(&nothing, FetchMode::Offline, scratch.path(), &mut project).unwrap();
    let mut empty = Project::new(&scratch.path().join("q"), area);
    assert!(fetch(&nothing, FetchMode::Offline, scratch.path(), &mut empty).is_err());
}

#[test]
fn wallonia_stores_the_orthophoto_and_stops_for_the_terrain_files() {
    let area = area_at(50.467, 4.867);
    let fetcher = MapFetcher::default();
    for piece in pieces(&GridSpec::covering(&area, ORTHOPHOTO_PIXEL_M)) {
        let source = source_box(&piece, Crs::Utm31).unwrap();
        fetcher.insert(&wallonia::orthophoto_url(&source), jpeg_png(&source));
    }
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    let error = fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project)
        .unwrap_err()
        .to_string();
    assert!(error.contains("No GeoTIFF file is in"), "{error}");
    // The orthophoto was stored before the stop, the terrain was not.
    assert!(data(&project, "orthophoto-wms.jpg"));
    assert!(!data(&project, "dgm1.tif"));
    // With the files in the folder the fetch goes through.
    let folder = walloon_terrain::folder(&CacheDir::new(scratch.path().to_path_buf()));
    std::fs::create_dir_all(&folder).unwrap();
    let c = crate::lambert2008::forward(
        Crs::Utm31
            .inverse(freemapper_georef::crs::ProjectedPoint {
                easting: area.min_e + SIDE / 2.0,
                northing: area.min_n + SIDE / 2.0,
            })
            .unwrap(),
    );
    let grid = GridSpec {
        west: (c.easting - 300.0).floor(),
        north: (c.northing + 300.0).ceil(),
        pixel_size: 0.5,
        width: 1_200,
        height: 1_200,
    };
    std::fs::write(
        folder.join("mnt.tif"),
        encode_float_geotiff(&Raster::filled(grid, 140.0_f32)).unwrap(),
    )
    .unwrap();
    fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project).unwrap();
    assert!(data(&project, "dgm1.tif"));
    assert!(!data(&project, "dom1.tif"));
    let stored = stored_grid(&project.dir.join("data/dgm1.tif")).unwrap();
    assert_eq!((stored.width, stored.height), (40, 40));
    // Offline, the stored model is enough, and a project without one is refused.
    let nothing = MapFetcher::default();
    fetch(&nothing, FetchMode::Offline, scratch.path(), &mut project).unwrap();
    let mut empty = Project::new(&scratch.path().join("q"), area);
    assert!(fetch(&nothing, FetchMode::Offline, scratch.path(), &mut empty).is_err());
}

fn jpeg_png(source: &BoundingBox) -> Vec<u8> {
    let w = ((source.max_e - source.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32;
    let h = ((source.max_n - source.min_n) / ORTHOPHOTO_PIXEL_M).round() as u32;
    jpeg(w, h)
}

#[test]
fn an_area_in_two_regions_is_refused_by_the_fetch() {
    let (a, b) = (area_at(50.879, 4.700), area_at(50.718, 4.610));
    let area = BoundingBox {
        min_e: a.min_e.min(b.min_e),
        min_n: b.min_n,
        max_e: a.max_e.max(b.max_e),
        max_n: a.max_n,
    };
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    let fetcher = MapFetcher::default();
    let error = fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Flanders") && error.contains("Wallonia"),
        "{error}"
    );
    assert!(fetcher.log.borrow().is_empty());
}

fn estimate_of(area: BoundingBox) -> Vec<(String, f64, Part)> {
    let cache = CacheDir::new(std::env::temp_dir().join("freemapper-be-estimate"));
    // Two km² of the map in UTM 31: 1 km × 2 km.
    let km = BoundingBox {
        min_e: area.min_e,
        min_n: area.min_n,
        max_e: area.min_e + 1_000.0,
        max_n: area.min_n + 2_000.0,
    };
    Belgium::new(&[])
        .estimate(
            &EstimateArea {
                bbox_25833: km,
                map_bbox: area,
                today: today(),
            },
            &EstimateEnv { cache: &cache },
        )
        .into_iter()
        .map(|i| (i.what, i.megabytes, i.part))
        .collect()
}

#[test]
fn the_estimate_follows_the_region_and_its_sizes_per_km2() {
    let flanders = estimate_of(area_at(50.879, 4.700));
    assert_eq!(flanders.len(), 3, "{flanders:?}");
    assert!(
        flanders
            .iter()
            .all(|(what, ..)| what.starts_with("Digitaal Vlaanderen"))
    );
    let size = |items: &[(String, f64, Part)], part: Part| {
        items.iter().find(|i| i.2 == part).map(|i| i.1).unwrap()
    };
    assert!((size(&flanders, Part::Terrain) - 2.0 * 5.3).abs() < 1e-9);
    assert!((size(&flanders, Part::Surface) - 2.0 * 5.3).abs() < 1e-9);
    assert!((size(&flanders, Part::Orthophoto) - 2.0 * 6.8).abs() < 1e-9);

    let brussels = estimate_of(area_at(50.847, 4.357));
    assert_eq!(brussels.len(), 2, "{brussels:?}");
    assert!(brussels.iter().all(|(what, ..)| what.starts_with("UrbIS")));
    assert!((size(&brussels, Part::Terrain) - 2.0 * 9.0).abs() < 1e-9);
    assert!((size(&brussels, Part::Orthophoto) - 2.0 * 67.0).abs() < 1e-9);

    let wallonia = estimate_of(area_at(50.467, 4.867));
    assert_eq!(wallonia.len(), 2, "{wallonia:?}");
    assert!(wallonia.iter().all(|(what, ..)| what.starts_with("SPW")));
    assert!((size(&wallonia, Part::Terrain) - 2.0 * 16.0).abs() < 1e-9);
    assert!((size(&wallonia, Part::Orthophoto) - 2.0 * 6.8).abs() < 1e-9);
}

fn used<'a>(
    terrain: Option<&'a WcsRecord>,
    orthophoto: Option<&'a WmsRecord>,
    provider: &'static str,
) -> UsedSources<'a> {
    UsedSources {
        raster_provider: Some(AdapterId::built_in(provider)),
        overlapped: Vec::new(),
        tiles: &[],
        orthophoto,
        terrain,
        surface: None,
        alkis: Vec::new(),
        alkis_datasets: Vec::new(),
        extra_layers: Vec::new(),
        extra_templates: Vec::new(),
        drawn_registers: &[],
    }
}

fn credit_for(area: BoundingBox) -> Vec<String> {
    let terrain = WcsRecord {
        source: None,
        fetched: NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
        bbox: [area.min_e, area.min_n, area.max_e, area.max_n],
        date: None,
    };
    let orthophoto = WmsRecord {
        flight: None,
        flight_label: None,
        fetched: today(),
        bbox: terrain.bbox,
    };
    let be = Belgium::new(&[]);
    // Another provider's rasters get no line from this adapter.
    assert!(
        be.attribution(&used(Some(&terrain), Some(&orthophoto), "netherlands"))
            .is_empty()
    );
    be.attribution(&used(Some(&terrain), Some(&orthophoto), "belgium"))
        .iter()
        .map(|c| c.text.clone())
        .collect()
}

#[test]
fn the_credit_names_the_region_of_the_map_and_the_newest_day() {
    let flanders = credit_for(area_at(50.879, 4.700));
    assert_eq!(flanders.len(), 1);
    assert!(
        flanders[0].starts_with("Bron: Grootschalig Referentie Bestand Vlaanderen"),
        "{flanders:?}"
    );
    assert!(flanders[0].ends_with("2026-12-22"), "{flanders:?}");
    let brussels = credit_for(area_at(50.847, 4.357));
    assert!(brussels[0].starts_with("Source : UrbIS"), "{brussels:?}");
    let wallonia = credit_for(area_at(50.467, 4.867));
    assert!(
        wallonia[0].starts_with("Source : Service public de Wallonie"),
        "{wallonia:?}"
    );
}

fn box_around(points: &[(f64, f64)]) -> BoundingBox {
    let p: Vec<(f64, f64)> = points.iter().map(|&(lat, lon)| utm31(lat, lon)).collect();
    BoundingBox {
        min_e: p.iter().map(|q| q.0).fold(f64::MAX, f64::min),
        min_n: p.iter().map(|q| q.1).fold(f64::MAX, f64::min),
        max_e: p.iter().map(|q| q.0).fold(f64::MIN, f64::max),
        max_n: p.iter().map(|q| q.1).fold(f64::MIN, f64::max),
    }
}

#[test]
fn the_regions_of_an_area_are_read_across_all_of_it() {
    let regions = crate::belgium::test_regions();
    let leuven = area_at(50.879, 4.700);
    assert!(regions.wholly_in(&leuven, Territory::Flanders));
    assert!(!regions.wholly_in(&leuven, Territory::Brussels));
    assert!(!regions.wholly_in(&leuven, Territory::Wallonia));
    assert_eq!(regions.touched(&leuven), vec![Territory::Flanders]);
    // A strip across Brussels from Dilbeek to Tervuren touches Flanders on both ends and Brussels
    // in the middle; one from Wallonia up through Brussels to Flanders touches all three.
    let across = box_around(&[(50.845, 4.20), (50.850, 4.52)]);
    assert_eq!(
        regions.touched(&across),
        vec![Territory::Flanders, Territory::Brussels]
    );
    let north_south = box_around(&[(50.65, 4.355), (50.88, 4.365)]);
    assert_eq!(
        regions.touched(&north_south),
        vec![
            Territory::Flanders,
            Territory::Brussels,
            Territory::Wallonia
        ]
    );
    // The window of 21 × 21 points sees a region that holds only the last tenth of the area.
    let east_end = box_around(&[(50.846, 4.36), (50.848, 4.50)]);
    assert_eq!(
        regions.touched(&east_end),
        vec![Territory::Flanders, Territory::Brussels]
    );
}
