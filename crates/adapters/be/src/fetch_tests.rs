// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapter as the engine uses it: a fetch in each region against a served map, the estimate,
//! the credit line and the regions of a map area.

use freemapper_adapter_api::geometry::RegionBox;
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

    fn region_bbox(&self) -> RegionBox {
        RegionBox::in_region_crs(self.area)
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
    // The fetcher as the engine hands it to the adapter, behind the hosts the adapter names.
    let be = Belgium::new(&[]);
    let fetcher = freemapper_adapter_api::testing::held(&be, fetcher);
    let mut env = AdapterEnv {
        fetcher: &fetcher,
        regions: &registry,
        cache: &cache,
        mode,
        today: today(),
        skip_surface: false,
        progress: &mut progress,
    };
    let area = project.area;
    be.rasters().unwrap().fetch(&mut env, project, &area)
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

/// Where a line of latitude 50.845 passes from Flanders into Brussels, as a position in UTM 31.
fn flanders_brussels_border() -> (f64, f64) {
    let regions = crate::belgium::test_regions();
    let mut lon = 4.20;
    loop {
        let (e, n) = utm31(50.845, lon);
        if regions.at(e, n) == Some(Territory::Brussels) {
            return (e, n);
        }
        lon += 0.0005;
        assert!(lon < 4.36, "no border found");
    }
}

/// A square of `side` metres with the border of Flanders and Brussels in its middle.
fn across_area(side: f64) -> BoundingBox {
    let (e, n) = flanders_brussels_border();
    BoundingBox {
        min_e: (e - side / 2.0).floor(),
        min_n: (n - side / 2.0).floor(),
        max_e: (e - side / 2.0).floor() + side,
        max_n: (n - side / 2.0).floor() + side,
    }
}

fn plain(width: u32, height: u32, pixel: [u8; 3], png: bool) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(width, height, image::Rgb(pixel));
    let mut bytes = Vec::new();
    if png {
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
    } else {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 100)
            .encode(
                image.as_raw(),
                width,
                height,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
    }
    bytes
}

/// The services of Flanders (blue image, 60 m) and Brussels (red image, 90 m) for `area`; each
/// model holds a height only east or west of the line of Lambert 72 that the border is on, the
/// way the real ones hold nothing outside their region.
fn flanders_and_brussels(area: &BoundingBox) -> MapFetcher {
    let fetcher = MapFetcher::default();
    let width = ((area.max_e - area.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32;
    fetcher.insert_prefix(
        &format!("{}?", FLANDERS_WMS.url),
        plain(width, width, [0, 0, 255], false),
    );
    for piece in pieces(&GridSpec::covering(area, ORTHOPHOTO_PIXEL_M)) {
        let source = source_box(&piece, Crs::Utm31).unwrap();
        let (w, h) = (
            ((source.max_e - source.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32,
            ((source.max_n - source.min_n) / ORTHOPHOTO_PIXEL_M).round() as u32,
        );
        fetcher.insert(
            &brussels::orthophoto_url(&source),
            plain(w, h, [255, 0, 0], true),
        );
    }
    let (e, n) = flanders_brussels_border();
    let split = crate::lambert72::Lambert72::forward(
        Crs::Utm31
            .inverse(freemapper_georef::crs::ProjectedPoint {
                easting: e,
                northing: n,
            })
            .unwrap(),
    )
    .easting;
    let half = |source: &BoundingBox, z: f32, west: bool| {
        let grid = GridSpec {
            west: source.min_e,
            north: source.max_n,
            pixel_size: 1.0,
            width: (source.max_e - source.min_e) as u32,
            height: (source.max_n - source.min_n) as u32,
        };
        let mut raster = Raster::filled(grid, if west { f32::NAN } else { 0.0 });
        for y in 0..grid.height {
            for x in 0..grid.width {
                if (source.min_e + f64::from(x) < split) == west {
                    raster.set(x, y, z);
                }
            }
        }
        encode_float_geotiff(&raster).unwrap()
    };
    for piece in pieces(&GridSpec::covering(area, 1.0)) {
        let source = source_box(&piece, Crs::Utm31).unwrap();
        fetcher.insert(
            &coverage_url(Model::Dtm, &source),
            multipart(&half(&source, 60.0, true)),
        );
        fetcher.insert(&brussels::terrain_url(&source), half(&source, 90.0, false));
    }
    fetcher
}

#[test]
fn an_area_across_flanders_and_brussels_takes_each_part_from_its_region() {
    let area = across_area(100.0);
    let fetcher = flanders_and_brussels(&area);
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    let mut lines = Vec::new();
    let mut progress = |n: freemapper_adapter_api::note::Note| lines.push(n.id().to_string());
    let registry = Registry::new();
    let cache = CacheDir::new(scratch.path().to_path_buf());
    let be = Belgium::new(&[]);
    let fetcher = freemapper_adapter_api::testing::held(&be, &fetcher);
    let mut env = AdapterEnv {
        fetcher: &fetcher,
        regions: &registry,
        cache: &cache,
        mode: FetchMode::Online,
        today: today(),
        skip_surface: false,
        progress: &mut progress,
    };
    be.rasters()
        .unwrap()
        .fetch(&mut env, &mut project, &area)
        .unwrap();
    assert!(data(&project, "dgm1.tif") && data(&project, "orthophoto-wms.jpg"));
    // No surface model, and the scratch images of the regions are gone.
    assert!(!data(&project, "dom1.tif") && project.surface.is_none());
    for file in ["orthophoto-part-0.jpg", "orthophoto-part-1.jpg"] {
        assert!(!data(&project, file), "{file}");
    }
    // The west of the area is Flemish and the east Brussels', in the image and in the heights.
    let image = image::open(project.dir.join("data/orthophoto-wms.jpg"))
        .unwrap()
        .into_rgb8();
    let (west, east) = (image.get_pixel(20, 250), image.get_pixel(480, 250));
    assert!(west[2] > 200 && west[0] < 60, "{west:?}");
    assert!(east[0] > 200 && east[2] < 60, "{east:?}");
    let model = crate::across::terrain(
        &fetcher,
        &crate::belgium::test_regions(),
        &[Territory::Flanders, Territory::Brussels],
        (&area, Crs::Utm31),
        &scratch.path().join("none"),
    )
    .unwrap();
    assert!(
        (model.get(5, 50) - 60.0).abs() < 0.01,
        "{}",
        model.get(5, 50)
    );
    assert!(
        (model.get(95, 50) - 90.0).abs() < 0.01,
        "{}",
        model.get(95, 50)
    );
    assert!(model.data.iter().all(|z| z.is_finite()));
    assert_eq!(
        stored_grid(&project.dir.join("data/dgm1.tif"))
            .unwrap()
            .width,
        100
    );
    // The user is told that the nDSM is missing.
    assert!(
        lines.iter().any(|l| l == "warning-model-unavailable"),
        "{lines:?}"
    );
    // Offline the stored model is enough.
    let nothing = MapFetcher::default();
    fetch(&nothing, FetchMode::Offline, scratch.path(), &mut project).unwrap();
    assert!(nothing.log.borrow().is_empty());
}

#[test]
fn a_piece_of_a_long_area_that_a_service_has_no_part_of_is_left_to_the_other_region() {
    // 1.4 km from Flanders into Brussels: the terrain is read in two pieces of 1 000 px, and
    // UrbIS answers 404 for the one that lies wholly in Flanders.
    let (e, n) = flanders_brussels_border();
    let area = BoundingBox {
        min_e: (e - 1_300.0).floor(),
        min_n: (n - 50.0).floor(),
        max_e: (e + 100.0).floor(),
        max_n: (n + 50.0).floor(),
    };
    let regions = crate::belgium::test_regions();
    assert_eq!(
        regions.touched(&area),
        vec![Territory::Flanders, Territory::Brussels]
    );
    let fetcher = MapFetcher::default();
    let all = pieces(&GridSpec::covering(&area, 1.0));
    assert_eq!(all.len(), 2);
    for (i, piece) in all.iter().enumerate() {
        let source = source_box(piece, Crs::Utm31).unwrap();
        fetcher.insert(
            &coverage_url(Model::Dtm, &source),
            multipart(&heights(&source, 60.0)),
        );
        if i == 1 {
            fetcher.insert(&brussels::terrain_url(&source), heights(&source, 90.0));
        }
    }
    let model = crate::across::terrain(
        &fetcher,
        &regions,
        &[Territory::Flanders, Territory::Brussels],
        (&area, Crs::Utm31),
        std::path::Path::new("none"),
    )
    .unwrap();
    assert!(model.data.iter().all(|z| z.is_finite()));
    assert!((model.get(10, 50) - 60.0).abs() < 0.01);
}

#[test]
fn a_service_that_fails_across_regions_stops_the_fetch_with_its_error() {
    let area = across_area(100.0);
    let fetcher = MapFetcher::default();
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    assert!(fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project).is_err());
    assert!(!data(&project, "orthophoto-wms.jpg"));
}

#[test]
fn the_walloon_part_of_an_area_asks_for_the_files_as_a_map_in_wallonia_does() {
    let (a, b) = (area_at(50.879, 4.700), area_at(50.718, 4.610));
    let area = BoundingBox {
        min_e: a.min_e.min(b.min_e),
        min_n: b.min_n,
        max_e: a.max_e.max(b.max_e),
        max_n: a.max_n,
    };
    let regions = crate::belgium::test_regions();
    assert!(regions.touched(&area).contains(&Territory::Wallonia));
    // Without files in the folder the error is the one for a map in Wallonia.
    let scratch = tempfile::tempdir().unwrap();
    let folder = walloon_terrain::folder(&CacheDir::new(scratch.path().to_path_buf()));
    std::fs::create_dir_all(&folder).unwrap();
    let error = crate::across::terrain(
        &MapFetcher::default(),
        &regions,
        &[Territory::Wallonia],
        (&area, Crs::Utm31),
        &folder,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("No GeoTIFF file is in"), "{error}");
}

#[test]
fn outside_the_country_the_fetch_says_so() {
    let area = area_at(52.09, 5.12);
    let scratch = tempfile::tempdir().unwrap();
    let mut project = Project::new(&scratch.path().join("p"), area);
    let fetcher = MapFetcher::default();
    let error = fetch(&fetcher, FetchMode::Online, scratch.path(), &mut project)
        .unwrap_err()
        .to_string();
    assert!(error.contains("outside Belgium"), "{error}");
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
                region_bbox: RegionBox::in_region_crs(km),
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

#[test]
fn the_estimate_across_regions_splits_the_area_by_region_and_has_no_surface_model() {
    let items = estimate_of(across_area(1_000.0));
    assert!(items.iter().all(|i| i.2 != Part::Surface), "{items:?}");
    let sum = |prefix: &str, part: Part| {
        items
            .iter()
            .find(|i| i.0.starts_with(prefix) && i.2 == part)
            .map(|i| i.1)
            .unwrap()
    };
    let (flemish, brussels) = (
        sum("Digitaal Vlaanderen", Part::Orthophoto),
        sum("UrbIS", Part::Orthophoto),
    );
    // The border runs through the middle of the area: each region has a part of its 2 km².
    assert!(flemish > 0.0 && flemish < 2.0 * 6.8, "{flemish}");
    assert!(brussels > 0.0 && brussels < 2.0 * 67.0, "{brussels}");
    let share = flemish / 6.8 + brussels / 67.0;
    assert!((share - 2.0).abs() < 1e-9, "{share}");
}

#[test]
fn an_area_partly_abroad_is_estimated_as_if_the_country_held_all_of_it() {
    // North of Antwerp the Dutch border cuts the area: the shares sum to less than 1, and the
    // sizes are still those of the whole of it.
    let area = box_around(&[(51.30, 4.40), (51.60, 4.45)]);
    let regions = crate::belgium::test_regions();
    let shares = regions.shares(&area);
    assert_eq!(shares.len(), 1, "{shares:?}");
    assert!(shares[0].1 < 0.9, "{shares:?}");
    let items = estimate_of(area);
    let orthophoto = items.iter().find(|i| i.2 == Part::Orthophoto).unwrap();
    assert!((orthophoto.1 - 2.0 * 6.8).abs() < 1e-9, "{items:?}");
}

fn used<'a>(
    terrain: Option<&'a WcsRecord>,
    orthophoto: Option<&'a WmsRecord>,
    provider: &'static str,
) -> UsedSources<'a> {
    UsedSources {
        crs: None,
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

#[test]
fn a_map_across_regions_names_each_of_them() {
    let credit = credit_for(across_area(100.0));
    assert_eq!(credit.len(), 2, "{credit:?}");
    assert!(credit[0].starts_with("Bron: Grootschalig"), "{credit:?}");
    assert!(credit[1].starts_with("Source : UrbIS"), "{credit:?}");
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

/// The outline of the country holds the territorial sea, which no region outline does. The
/// sea is not Wallonia: a map of a beach lies in Flanders alone.
#[test]
fn the_sea_off_the_coast_is_no_region() {
    let regions = crate::belgium::test_regions();
    for (place, lat, lon) in [
        ("Ostend", 51.2360, 2.9120),
        ("Knokke", 51.3540, 3.2870),
        ("De Panne", 51.1040, 2.5850),
    ] {
        // 2 km across the beach, half of it sea.
        let centre = Crs::Utm31.forward(freemapper_georef::crs::LatLon { lat, lon });
        let area = BoundingBox {
            min_e: centre.easting - 1000.0,
            min_n: centre.northing - 1000.0,
            max_e: centre.easting + 1000.0,
            max_n: centre.northing + 1000.0,
        };
        assert_eq!(regions.touched(&area), vec![Territory::Flanders], "{place}");
        assert!(regions.wholly_in(&area, Territory::Flanders), "{place}");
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
    assert_eq!(regions.shares(&leuven), vec![(Territory::Flanders, 1.0)]);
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
