// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Portugal from the DGT: the terrain model MDT-2m from the tiles a person
//! downloads ([`crate::tiles`]), mosaicked in PT-TM06 and warped backwards onto the 1 m grid of
//! the map in UTM 29, and the orthophoto 2025 ([`crate::orthophoto`]). There is no surface model.

use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError, TERRAIN_TILES_MD, TilesToDownload};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::FetchMode;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, OrthophotoInput, ProviderInfo, RasterArea, RasterBackend,
    RasterKind, StoredRasters,
};
use freemapper_adapter_api::records::{
    AdapterId, EstimateItem, Part, Store, WcsRecord, stored_bbox,
};
use freemapper_adapter_api::{note, note::model};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::{require_stored, write_float_raster};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    SURFACE_RELPATH, TERRAIN_RELPATH, fetch_orthophoto_with, uncovered_permille, warn_uncovered,
};
use freemapper_sources::warp::{Resample, sample};

use crate::portugal::PROVIDER;
use crate::tiles::{self, CELL_M, STAC_URL, TILE_M, TILE_MB, TileItem};
use crate::{orthophoto, tm06};

/// The terrain model in the project folder.
const TERRAIN_LABEL: &str = "terrain model (DGT MDT-2m, LiDAR 2024)";
/// The terrain model as the list of tiles to download names it, in every language.
const SOURCE: &str = "MDT-2m (DGT)";
/// What the area read from the tiles reaches beyond the map area (in PT-TM06), so that the
/// interpolation at its edge has cells on every side.
const MARGIN_M: f64 = 4.0;

/// `bbox` (in `crs`) as a box in PT-TM06 with a small margin; the edges of the box are straight
/// in the map's grid and bend a little in PT-TM06, so the corners and the middles are projected.
pub fn area_in_tm06(crs: Crs, bbox: &BoundingBox) -> Option<BoundingBox> {
    let mut out: Option<BoundingBox> = None;
    for fe in [0.0, 0.5, 1.0] {
        for fn_ in [0.0, 0.5, 1.0] {
            let (x, y) = tm06::to_tm06(
                crs,
                bbox.min_e + fe * (bbox.max_e - bbox.min_e),
                bbox.min_n + fn_ * (bbox.max_n - bbox.min_n),
            )?;
            let b = out.get_or_insert(BoundingBox {
                min_e: x,
                min_n: y,
                max_e: x,
                max_n: y,
            });
            b.min_e = b.min_e.min(x);
            b.min_n = b.min_n.min(y);
            b.max_e = b.max_e.max(x);
            b.max_n = b.max_n.max(y);
        }
    }
    out.map(|b| b.buffered(MARGIN_M))
}

/// The box in degrees (west, south, east, north) around `area` (PT-TM06) the catalogue is asked
/// for.
pub fn search_box(area: &BoundingBox) -> [f64; 4] {
    let tm = tm06::pt_tm06();
    let corners = [
        tm.inverse(area.min_e, area.min_n),
        tm.inverse(area.min_e, area.max_n),
        tm.inverse(area.max_e, area.min_n),
        tm.inverse(area.max_e, area.max_n),
    ];
    let lats = corners.map(|c| c.0);
    let lons = corners.map(|c| c.1);
    let min = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min);
    let max = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
    [min(lons), min(lats), max(lons), max(lats)]
}

/// Whether two boxes share more than an edge.
fn overlap(a: &BoundingBox, b: &BoundingBox) -> bool {
    a.min_e < b.max_e && b.min_e < a.max_e && a.min_n < b.max_n && b.min_n < a.max_n
}

/// The codes (`EEENNN` of the ids) of the 1 km tiles under `area` (PT-TM06).
fn codes_under(area: &BoundingBox) -> Vec<String> {
    let first = |v: f64| (v / TILE_M).floor() as i64;
    let last = |v: f64| (v / TILE_M).ceil() as i64 - 1;
    let mut codes = Vec::new();
    for col in first(area.min_e)..=last(area.max_e) {
        for row in first(area.min_n)..=last(area.max_n) {
            codes.push(format!("{:03}{:03}", col + 200, row + 1 + 300));
        }
    }
    codes
}

/// Whether the tile folder holds a file of the tile `code`, under any flight date.
fn has_code(folder: &Path, code: &str) -> bool {
    let prefix = format!("MDT-2m-{code}-");
    std::fs::read_dir(folder).is_ok_and(|entries| {
        entries.filter_map(Result::ok).any(|entry| {
            entry.file_name().to_string_lossy().starts_with(&prefix) && entry.path().is_file()
        })
    })
}

/// The mosaic of the tiles `items` (PT-TM06): their files from `folder`, read and checked.
fn mosaic(
    items: &[TileItem],
    folder: &Path,
    progress: &mut dyn FnMut(freemapper_adapter_api::note::Note),
) -> Result<Raster<f32>, AdapterError> {
    let west = items
        .iter()
        .map(|i| i.bounds.min_e)
        .fold(f64::INFINITY, f64::min);
    let north = items
        .iter()
        .map(|i| i.bounds.max_n)
        .fold(f64::NEG_INFINITY, f64::max);
    let east = items
        .iter()
        .map(|i| i.bounds.max_e)
        .fold(f64::NEG_INFINITY, f64::max);
    let south = items
        .iter()
        .map(|i| i.bounds.min_n)
        .fold(f64::INFINITY, f64::min);
    let grid = GridSpec {
        west,
        north,
        pixel_size: CELL_M,
        width: ((east - west) / CELL_M).round() as u32,
        height: ((north - south) / CELL_M).round() as u32,
    };
    let mut window = Raster::filled(grid, f32::NAN);
    for item in items {
        let path = tiles::find(folder, item).expect("every tile was found before");
        progress(note!(
            "progress-model-read",
            model = model(&format!("terrain model (DGT {})", item.id))
        ));
        let tile = tiles::read_tile(&path, item).map_err(|why| {
            AdapterError::Io(
                path.clone(),
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "not the terrain tile {} of the DGT: {why}; download it again from {}",
                        item.id,
                        item.page()
                    ),
                ),
            )
        })?;
        // The tile on the whole metres of the mosaic: its corner lies within a metre of the
        // item's, which lies on the kilometres.
        let placed = Raster {
            grid: GridSpec {
                west: item.bounds.min_e,
                north: item.bounds.max_n,
                ..tile.grid
            },
            data: tile.data,
        };
        window
            .paste(&placed)
            .map_err(|e| AdapterError::Io(path.clone(), std::io::Error::other(e.to_string())))?;
    }
    Ok(window)
}

/// `window` (PT-TM06) on `grid` of a map in `crs`, bilinear; the warp runs backwards.
fn warp_into_project(window: &Raster<f32>, grid: GridSpec, crs: Crs) -> Raster<f32> {
    let mut out = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
            let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
            if let Some((tx, ty)) = tm06::to_tm06(crs, e, n)
                && let Some(z) = sample(window, tx, ty, Resample::Bilinear)
            {
                out.set(x, y, z);
            }
        }
    }
    out
}

/// The terrain of `bbox` (in the map's CRS) from the tiles in the tile folder, written as
/// `data/dgm1.tif` on the 1 m grid. A tile the folder lacks stops the fetch with the list of
/// every tile to download ([`AdapterError::TilesToDownload`]). Offline, the stored model must
/// cover the area.
pub fn fetch_terrain(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
) -> Result<(), AdapterError> {
    let crs = project.crs();
    let root = project.dir().to_path_buf();
    let out = root.join(TERRAIN_RELPATH);
    if env.mode == FetchMode::Offline {
        if !project
            .records()
            .terrain
            .as_ref()
            .is_some_and(|r| r.covers(bbox))
        {
            return Err(AdapterError::TerrainNotFetched);
        }
        return Ok(require_stored(&out, bbox, TERRAIN_LABEL)?);
    }
    let no_position = || FetchError::Http {
        url: STAC_URL.to_string(),
        message: "the map area has no position in PT-TM06".to_string(),
    };
    let area = area_in_tm06(crs, bbox).ok_or_else(no_position)?;
    let items: Vec<TileItem> = tiles::search(env.fetcher, search_box(&area))?
        .into_iter()
        .filter(|item| overlap(&item.bounds, &area))
        .collect();
    if items.is_empty() {
        return Err(FetchError::Http {
            url: STAC_URL.to_string(),
            message: "the catalogue of the DGT lists no terrain tile under the map area; \
                      MDT-2m covers mainland Portugal only"
                .to_string(),
        }
        .into());
    }
    let folder = tiles::tile_folder(env.cache);
    let missing: Vec<_> = items
        .iter()
        .filter(|item| tiles::find(&folder, item).is_none())
        .map(|item| item.to_download(env.fetcher))
        .collect();
    if !missing.is_empty() {
        let absolute = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        return Err(AdapterError::TilesToDownload(Box::new(TilesToDownload {
            source: SOURCE.to_string(),
            folder: absolute(&folder),
            project: absolute(&root),
            tiles: missing,
            megabytes_each: TILE_MB,
        })));
    }
    let window = mosaic(&items, &folder, &mut *env.progress)?;
    let raster = warp_into_project(&window, GridSpec::covering(bbox, 1.0), crs);
    if raster.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: STAC_URL.to_string(),
            message: "the terrain tiles of the DGT hold no height inside the map area".to_string(),
        }
        .into());
    }
    write_float_raster(&raster, &root, &out, TERRAIN_LABEL)?;
    warn_uncovered(env.progress, TERRAIN_LABEL, uncovered_permille(&raster));
    // The list of an earlier stop for missing tiles is out of date now.
    let _ = std::fs::remove_file(root.join(TERRAIN_TILES_MD));
    let records = project.records();
    *records.terrain = Some(WcsRecord {
        source: Some(TERRAIN_LABEL.to_string()),
        fetched: env.today,
        bbox: stored_bbox(bbox),
        date: None,
    });
    // Portugal has no surface model here: one of an earlier area must not meet this terrain.
    *records.surface = None;
    let surface = root.join(SURFACE_RELPATH);
    for stale in [surface.clone(), surface.with_extension("tfw")] {
        freemapper_fs::remove_inside(&root, &stale);
    }
    project.save()
}

/// The rasters of the DGT: the terrain from the tile folder, the orthophoto by WMS, both stored
/// in the project folder.
pub struct DgtRasters {
    info: ProviderInfo,
}

impl DgtRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: None,
                terrain_source: "dgt-mdt-2m".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for DgtRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for DgtRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The orthophoto first, so that it is stored while the person fetches tiles, then the
    /// terrain.
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let crs = project.crs();
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        // The service names no flight date per place; a stored image is renewed after 30 days.
        let flight = || None;
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("WMS", "DGT", &flight, None),
            &|fetcher, bbox, root, out| orthophoto::download(fetcher, crs, bbox, root, out),
        )?;
        fetch_terrain(env, project, bbox)
    }

    /// The tiles under the map area, as many as the tile folder lacks to download by hand, and
    /// the orthophoto.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.map_bbox;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let folder = tiles::tile_folder(env.cache);
        let codes = area_in_tm06(Crs::Utm29, b)
            .map(|a| codes_under(&a))
            .unwrap_or_default();
        let missing = codes.iter().filter(|c| !has_code(&folder, c)).count();
        let terrain = if missing == 0 {
            EstimateItem {
                what: format!(
                    "DGT terrain tiles MDT-2m: {}, all in the tile folder",
                    codes.len()
                ),
                megabytes: TILE_MB * codes.len() as f64,
                cached: true,
                part: Part::Terrain,
                store: Store::Cache,
            }
        } else {
            EstimateItem {
                what: format!(
                    "DGT terrain tiles MDT-2m: {missing} of {} to download yourself (about {TILE_MB} MB each)",
                    codes.len()
                ),
                megabytes: TILE_MB * missing as f64,
                cached: false,
                part: Part::Terrain,
                store: Store::Cache,
            }
        };
        vec![
            terrain,
            EstimateItem {
                what: "DGT orthophoto 2025".to_string(),
                megabytes: (km2 * orthophoto::MB_PER_KM2).max(0.1),
                cached: false,
                part: Part::Orthophoto,
                store: Store::Project,
            },
        ]
    }

    /// The stored image and terrain; no surface model, so no nDSM.
    fn derive_inputs(
        &self,
        _env: &DeriveEnv<'_>,
        _stored: &StoredRasters<'_>,
        _area: &RasterArea,
    ) -> DeriveInputs {
        DeriveInputs {
            outdated: Vec::new(),
            orthophoto: Ok(OrthophotoInput::Image),
            dtm: Ok(HeightInput::Stored),
            dsm: None,
            ndsm: Vec::new(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tiles::testing::{feature, geotiff, page};
    use crate::tiles::{TILE_M, search_url, tile_folder};
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::error::AdapterError;
    use freemapper_adapter_api::fetch::FetchMode;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::project::{RasterProject, RasterRecords};
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::{BoundingBox, Crs};
    use std::path::{Path, PathBuf};

    /// A project that holds the records in memory.
    pub(crate) struct Project {
        pub dir: PathBuf,
        pub bbox: BoundingBox,
        pub tiles: Vec<TileRecord>,
        pub ndsm_tiles: Vec<NdsmRecord>,
        pub orthophoto: Option<WmsRecord>,
        pub terrain: Option<WcsRecord>,
        pub surface: Option<WcsRecord>,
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
            RegionBox::in_region_crs(self.bbox)
        }
        fn crs(&self) -> Crs {
            Crs::Utm29
        }
    }

    /// The heights of the synthetic tiles: a ramp in PT-TM06.
    fn ramp(x: f64, y: f64) -> f32 {
        ((x + 110_000.0) + 2.0 * (y + 100_000.0)) as f32
    }

    /// The corner of the two tiles west of Sintra: the area straddles E -108 000 (PT-TM06).
    const SEAM: (f64, f64) = (-108_000.0, -96_500.0);

    /// An area of 200 m by 120 m in UTM 29 around [`SEAM`].
    fn area() -> BoundingBox {
        let c = crate::tm06::from_tm06(Crs::Utm29, SEAM.0, SEAM.1).unwrap();
        BoundingBox {
            min_e: (c.easting - 100.0).round(),
            min_n: (c.northing - 60.0).round(),
            max_e: (c.easting + 100.0).round(),
            max_n: (c.northing + 60.0).round(),
        }
    }

    struct Scene {
        root: tempfile::TempDir,
        cache: CacheDir,
        fetcher: MapFetcher,
        project: Project,
    }

    /// The catalogue lists the two tiles of the seam; `present` of them lie in the tile folder.
    fn scene(present: &[(f64, f64)]) -> Scene {
        let root = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(root.path().join("cache"));
        let folder = tile_folder(&cache);
        std::fs::create_dir_all(&folder).unwrap();
        for &(west, north) in present {
            let id = crate::tiles::testing::id_at(west, north);
            std::fs::write(
                folder.join(format!("{id}_v01.tif")),
                geotiff(west, north, 3763, ramp),
            )
            .unwrap();
        }
        let fetcher = MapFetcher::default();
        let bbox = area();
        let search = search_url(search_box(&area_in_tm06(Crs::Utm29, &bbox).unwrap()));
        fetcher.insert(
            &search,
            page(
                vec![
                    feature(-109_000.0, -96_000.0),
                    feature(-108_000.0, -96_000.0),
                    // Beyond the area: listed by a catalogue that answers generously, never asked for.
                    feature(-108_000.0, -97_000.0 - TILE_M),
                ],
                None,
            ),
        );
        let dir = root.path().join("project");
        std::fs::create_dir_all(&dir).unwrap();
        Scene {
            project: Project {
                dir,
                bbox,
                tiles: Vec::new(),
                ndsm_tiles: Vec::new(),
                orthophoto: None,
                terrain: None,
                surface: None,
            },
            root,
            cache,
            fetcher,
        }
    }

    fn fetch_terrain_of(scene: &mut Scene, mode: FetchMode) -> Result<(), AdapterError> {
        fetch_terrain_noting(scene, mode, &mut |_| {})
    }

    fn fetch_terrain_noting(
        scene: &mut Scene,
        mode: FetchMode,
        progress: &mut dyn FnMut(freemapper_adapter_api::note::Note),
    ) -> Result<(), AdapterError> {
        let regions = Registry::default();
        let mut env = freemapper_adapter_api::env::AdapterEnv {
            fetcher: &scene.fetcher,
            regions: &regions,
            cache: &scene.cache,
            mode,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            skip_surface: false,
            progress,
        };
        let bbox = scene.project.bbox;
        fetch_terrain(&mut env, &mut scene.project, &bbox)
    }

    /// The catalogue knows only the tile west of the seam (the border, the sea): the map gets
    /// its heights, and the run says that the rest has none.
    #[test]
    fn a_terrain_with_gaps_is_stored_with_a_warning() {
        for (tiles, warned) in [
            (vec![(-109_000.0, -96_000.0)], true),
            (
                vec![(-109_000.0, -96_000.0), (-108_000.0, -96_000.0)],
                false,
            ),
        ] {
            let mut scene = scene(&tiles);
            let tm = area_in_tm06(Crs::Utm29, &scene.project.bbox).unwrap();
            let listed = tiles.iter().map(|&(w, n)| feature(w, n)).collect();
            scene
                .fetcher
                .insert(&search_url(search_box(&tm)), page(listed, None));
            let mut notes = Vec::new();
            fetch_terrain_noting(&mut scene, FetchMode::Online, &mut |n| notes.push(n)).unwrap();
            assert_eq!(
                notes
                    .iter()
                    .any(|n| n.id() == "warning-terrain-area-uncovered"),
                warned,
                "{notes:?}"
            );
        }
    }

    #[test]
    fn the_area_in_pt_tm06_holds_the_corners_of_the_map_area() {
        let bbox = area();
        let tm = area_in_tm06(Crs::Utm29, &bbox).unwrap();
        for (e, n) in [
            (bbox.min_e, bbox.min_n),
            (bbox.max_e, bbox.max_n),
            (bbox.min_e, bbox.max_n),
            (bbox.max_e, bbox.min_n),
        ] {
            let (x, y) = crate::tm06::to_tm06(Crs::Utm29, e, n).unwrap();
            assert!(
                tm.min_e < x && x < tm.max_e && tm.min_n < y && y < tm.max_n,
                "{x} {y} {tm:?}"
            );
        }
        assert!(tm.width() < 220.0 && tm.height() < 150.0, "{tm:?}");
        let [west, south, east, north] = search_box(&tm);
        assert!(west < -9.37 && east > -9.38 && south < 38.80 && north > 38.79);
        assert!(west < east && south < north);
    }

    #[test]
    fn the_terrain_of_two_tiles_lands_on_the_1_m_grid_of_the_map() {
        let mut scene = scene(&[(-109_000.0, -96_000.0), (-108_000.0, -96_000.0)]);
        // The list of an earlier stop is out of date once the tiles are read.
        let list = scene.project.dir.join(TERRAIN_TILES_MD);
        std::fs::write(&list, "# Terrain tiles to download\n").unwrap();
        fetch_terrain_of(&mut scene, FetchMode::Online).unwrap();
        assert!(!list.exists());
        let out = scene.project.dir.join(TERRAIN_RELPATH);
        let grid = freemapper_sources::float_tiff::stored_grid(&out).unwrap();
        assert_eq!(grid.pixel_size, 1.0);
        let bytes = std::fs::read(&out).unwrap();
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(bytes)).unwrap();
        let tiff::decoder::DecodingResult::F32(values) = decoder.read_image().unwrap() else {
            panic!("not Float32");
        };
        let mut checked = 0;
        for (y, x) in [(0, 0), (60, 99), (60, 100), (119, 199), (30, 150)] {
            let e = grid.west + (f64::from(x) + 0.5);
            let n = grid.north - (f64::from(y) + 0.5);
            let (tx, ty) = crate::tm06::to_tm06(Crs::Utm29, e, n).unwrap();
            let z = values[(y * grid.width + x) as usize];
            assert!(
                (z - ramp(tx, ty)).abs() < 0.01,
                "{x} {y}: {z} {}",
                ramp(tx, ty)
            );
            checked += 1;
        }
        assert_eq!(checked, 5);
        let record = scene.project.terrain.as_ref().unwrap();
        assert_eq!(
            record.fetched,
            chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
        );
        assert!(record.covers(&scene.project.bbox));
        // The catalogue was asked once, and no tile file was downloaded.
        assert_eq!(scene.fetcher.calls.get(), 1);
        drop(scene.root);
    }

    #[test]
    fn a_missing_tile_stops_the_fetch_with_every_tile_to_download_and_the_folder() {
        let mut scene = scene(&[(-108_000.0, -96_000.0)]);
        let error = fetch_terrain_of(&mut scene, FetchMode::Online).unwrap_err();
        let AdapterError::TilesToDownload(tiles) = error else {
            panic!("{error}");
        };
        assert_eq!(tiles.tiles.len(), 1);
        assert_eq!(tiles.tiles[0].id, "MDT-2m-091204-07-2024");
        assert_eq!(
            tiles.tiles[0].page,
            "https://cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items/MDT-2m-091204-07-2024"
        );
        assert!(tiles.folder.is_absolute());
        assert!(tiles.folder.ends_with("portugal/mdt-2m"));
        assert_eq!(
            tiles.project,
            std::path::absolute(&scene.project.dir).unwrap()
        );
        assert_eq!(tiles.source, "MDT-2m (DGT)");
        assert!((tiles.megabytes_each - 1.0).abs() < 1e-9);
        assert!(!scene.project.dir.join(TERRAIN_RELPATH).exists());
        assert!(scene.project.terrain.is_none());
        // With none present both are listed, in order.
        let mut empty = scene_without_tiles();
        let Err(AdapterError::TilesToDownload(tiles)) =
            fetch_terrain_of(&mut empty, FetchMode::Online)
        else {
            panic!("no list");
        };
        let ids: Vec<&str> = tiles.tiles.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["MDT-2m-091204-07-2024", "MDT-2m-092204-07-2024"]);
    }

    #[test]
    fn a_missing_tile_is_listed_with_the_link_of_its_download() {
        let mut scene = scene(&[(-108_000.0, -96_000.0)]);
        let id = crate::tiles::testing::id_at(-109_000.0, -96_000.0);
        let link = format!("{}0123456789abcdef0123", crate::tiles::DOWNLOAD_URL);
        scene.fetcher.insert(
            &format!("{}/{id}", crate::tiles::PAGE_URL),
            serde_json::to_vec(&serde_json::json!({
                "status": 200,
                "data": {"id": id, "assets": {"data": {"href": link}}}
            }))
            .unwrap(),
        );
        let Err(AdapterError::TilesToDownload(tiles)) =
            fetch_terrain_of(&mut scene, FetchMode::Online)
        else {
            panic!("no list");
        };
        assert_eq!(tiles.tiles[0].id, id);
        assert_eq!(tiles.tiles[0].page, link);
    }

    fn scene_without_tiles() -> Scene {
        scene(&[])
    }

    #[test]
    fn a_tile_that_is_no_tile_of_the_dgt_is_named_with_its_page() {
        let mut scene = scene(&[(-109_000.0, -96_000.0)]);
        let folder = tile_folder(&scene.cache);
        std::fs::write(
            folder.join("MDT-2m-092204-07-2024.tif"),
            geotiff(-108_000.0, -96_000.0, 25829, ramp),
        )
        .unwrap();
        let error = fetch_terrain_of(&mut scene, FetchMode::Online).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("MDT-2m-092204-07-2024.tif"), "{text}");
        assert!(text.contains("EPSG:25829"), "{text}");
        assert!(text.contains("items/MDT-2m-092204-07-2024"), "{text}");
    }

    #[test]
    fn an_area_without_a_tile_in_the_catalogue_is_an_error_naming_portugal() {
        let mut scene = scene(&[]);
        let bbox = scene.project.bbox;
        let search = search_url(search_box(&area_in_tm06(Crs::Utm29, &bbox).unwrap()));
        scene.fetcher.insert(&search, page(vec![], None));
        let error = fetch_terrain_of(&mut scene, FetchMode::Online).unwrap_err();
        assert!(error.to_string().contains("mainland Portugal"), "{error}");
    }

    #[test]
    fn offline_the_stored_terrain_is_kept_and_without_one_it_is_missing() {
        let mut scene = scene(&[(-109_000.0, -96_000.0), (-108_000.0, -96_000.0)]);
        assert!(matches!(
            fetch_terrain_of(&mut scene, FetchMode::Offline),
            Err(AdapterError::TerrainNotFetched)
        ));
        fetch_terrain_of(&mut scene, FetchMode::Online).unwrap();
        let calls = scene.fetcher.calls.get();
        std::fs::remove_dir_all(tile_folder(&scene.cache)).unwrap();
        fetch_terrain_of(&mut scene, FetchMode::Offline).unwrap();
        assert_eq!(scene.fetcher.calls.get(), calls);
    }

    #[test]
    fn the_estimate_lists_the_tiles_to_download_yourself_and_the_orthophoto() {
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
        use freemapper_adapter_api::records::{Part, Store};
        let scene = scene(&[(-108_000.0, -96_000.0)]);
        let estimate = |scene: &Scene| {
            DgtRasters::new().estimate(
                &EstimateArea {
                    region_bbox: RegionBox::in_region_crs(scene.project.bbox),
                    map_bbox: scene.project.bbox,
                    today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
                },
                &EstimateEnv {
                    cache: &scene.cache,
                },
            )
        };
        let items = estimate(&scene);
        assert_eq!(items.len(), 2, "{items:?}");
        let terrain = &items[0];
        assert_eq!(
            terrain.what,
            "DGT terrain tiles MDT-2m: 1 of 2 to download yourself (about 1 MB each)"
        );
        assert!((terrain.megabytes - 1.0).abs() < 1e-9);
        assert!(!terrain.cached);
        assert_eq!((terrain.part, terrain.store), (Part::Terrain, Store::Cache));
        assert_eq!(items[1].part, Part::Orthophoto);
        assert!(items[1].megabytes > 0.0);
        let all = scene_with_both();
        let terrain = &estimate(&all)[0];
        assert_eq!(
            terrain.what,
            "DGT terrain tiles MDT-2m: 2, all in the tile folder"
        );
        assert!(terrain.cached);
        assert!((terrain.megabytes - 2.0).abs() < 1e-9);
    }

    #[test]
    fn boxes_that_only_touch_do_not_overlap() {
        let b = |min_e, min_n, max_e, max_n| BoundingBox {
            min_e,
            min_n,
            max_e,
            max_n,
        };
        let area = b(0.0, 0.0, 10.0, 10.0);
        assert!(overlap(&area, &b(9.0, 9.0, 20.0, 20.0)));
        assert!(overlap(&area, &b(-5.0, -5.0, 1.0, 1.0)));
        for touching in [
            b(10.0, 0.0, 20.0, 10.0),
            b(-10.0, 0.0, 0.0, 10.0),
            b(0.0, 10.0, 10.0, 20.0),
            b(0.0, -10.0, 10.0, 0.0),
        ] {
            assert!(!overlap(&area, &touching), "{touching:?}");
        }
    }

    #[test]
    fn the_codes_under_an_area_are_those_of_the_kilometres_it_reaches_into() {
        let area = BoundingBox {
            min_e: -108_100.0,
            min_n: -97_200.0,
            max_e: -107_000.0,
            max_n: -96_000.0,
        };
        // Columns -109 and -108 (E), rows -98 and -97 (N): ids of the upper-left corner.
        assert_eq!(codes_under(&area), ["091203", "091204", "092203", "092204"]);
    }

    #[test]
    fn an_area_in_the_first_positive_kilometre_has_one_tile_code() {
        let area = BoundingBox {
            min_e: 25.0,
            min_n: 50.0,
            max_e: 125.0,
            max_n: 150.0,
        };
        assert_eq!(codes_under(&area), ["200301"]);
    }

    #[test]
    fn the_mosaic_lays_each_tile_on_the_kilometres_of_its_item() {
        let scene = scene(&[]);
        let folder = tile_folder(&scene.cache);
        // The western tile half a metre off its item to the east and the north, within the
        // tolerance.
        std::fs::write(
            folder.join("MDT-2m-091204-07-2024.tif"),
            geotiff(-108_999.5, -95_999.5, 3763, |x, y| ramp(x - 0.5, y - 0.5)),
        )
        .unwrap();
        std::fs::write(
            folder.join("MDT-2m-092204-07-2024.tif"),
            geotiff(-108_000.0, -96_000.0, 3763, ramp),
        )
        .unwrap();
        let items: Vec<TileItem> = [(-109_000.0, -96_000.0), (-108_000.0, -96_000.0)]
            .iter()
            .map(|&(west, north)| TileItem {
                id: crate::tiles::testing::id_at(west, north),
                file: None,
                bounds: BoundingBox {
                    min_e: west,
                    min_n: north - TILE_M,
                    max_e: west + TILE_M,
                    max_n: north,
                },
            })
            .collect();
        let window = mosaic(&items, &folder, &mut |_| {}).unwrap();
        assert_eq!(
            (
                window.grid.west,
                window.grid.north,
                window.grid.width,
                window.grid.height
            ),
            (-109_000.0, -96_000.0, 1000, 500)
        );
        for (x, y) in [(0, 0), (499, 250), (500, 250), (999, 499)] {
            let (cx, cy) = (
                -109_000.0 + 2.0 * f64::from(x) + 1.0,
                -96_000.0 - 2.0 * f64::from(y) - 1.0,
            );
            assert!((window.get(x, y) - ramp(cx, cy)).abs() < 0.01, "{x} {y}");
        }
    }

    #[test]
    fn the_estimate_of_the_orthophoto_follows_the_size_of_the_area() {
        use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
        let scene = scene(&[]);
        let b = scene.project.bbox;
        let bbox = BoundingBox {
            max_e: b.min_e + 1000.0,
            max_n: b.min_n + 2000.0,
            ..b
        };
        let items = DgtRasters::new().estimate(
            &EstimateArea {
                region_bbox: RegionBox::in_region_crs(bbox),
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            },
            &EstimateEnv {
                cache: &scene.cache,
            },
        );
        assert!(
            (items[1].megabytes - 2.0 * orthophoto::MB_PER_KM2).abs() < 1e-9,
            "{items:?}"
        );
        // 1 km × 2 km reaches into at least two tiles, none in the folder.
        assert!(!items[0].cached);
        assert!(items[0].megabytes >= 2.0, "{items:?}");
    }

    fn scene_with_both() -> Scene {
        scene(&[(-109_000.0, -96_000.0), (-108_000.0, -96_000.0)])
    }
}
