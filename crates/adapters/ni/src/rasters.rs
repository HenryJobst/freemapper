// SPDX-License-Identifier: AGPL-3.0-or-later

//! The terrain of Northern Ireland: the OSNI 50 m DTM, read in the Irish Grid and warped into
//! the map's UTM zone.

use std::fs;
use std::path::Path;

use freemapper_adapter_api::cache::STALE_PART_AGE;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, download_with_retries};
use freemapper_adapter_api::fs::fresh_part_name;
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, OrthophotoInput, ProviderInfo, RasterArea, RasterBackend,
    RasterKind, StoredRasters,
};
use freemapper_adapter_api::records::{
    AdapterId, EstimateItem, Part, Store, WcsRecord, stored_bbox,
};
use freemapper_adapter_api::{note, note::model};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::{require_stored, write_float_raster};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::warp::{Resample, sample};

use crate::dtm::{self, Lattice};
use crate::irish_grid::to_irish_grid;

const CACHE: &str = "northernireland";
const ARCHIVE: &str = "osni-dtm50.zip";
const GRID: &str = "osni-dtm50.grid";
const TERRAIN_PATH: &str = "data/dgm1.tif";
/// The name of the model in the records, the progress lines and the credit.
pub(crate) const LABEL: &str = "OSNI 50 m DTM";
/// The ZIP has 37.4 MB; a download of more than twice that is refused.
const MAX_ARCHIVE_BYTES: u64 = 80_000_000;
const ARCHIVE_MEGABYTES: f64 = 37.4;
/// The stored terrain: 5 m cells, bilinear from the 50 m lattice, so that contours and the
/// hillshade follow the ground smoothly instead of in 50 m steps.
const PIXEL_METRES: f64 = 5.0;

/// The credit of the model.
pub(crate) const CREDIT: &str = "Contains public sector information from the OSNI Open Data 50 m DTM, \
     © Land & Property Services (Northern Ireland)";

#[derive(serde::Deserialize)]
pub(crate) struct TerrainSources {
    pub dtm50: String,
}

pub(crate) struct NorthernIrishTerrain {
    provider: ProviderInfo,
    policy: UrlPolicy,
    sources: TerrainSources,
    lattice: Lattice,
}

impl NorthernIrishTerrain {
    pub(crate) fn new(id: &'static str, policy: UrlPolicy, sources: TerrainSources) -> Self {
        Self::with_lattice(id, policy, sources, dtm::PROVINCE)
    }

    fn with_lattice(
        id: &'static str,
        policy: UrlPolicy,
        sources: TerrainSources,
        lattice: Lattice,
    ) -> Self {
        Self {
            provider: ProviderInfo {
                id: AdapterId::built_in(id),
                cache_dir: Some(CACHE.into()),
                terrain_source: "OSNI 50 m DTM".into(),
                kind: RasterKind::PerArea,
            },
            policy,
            sources,
            lattice,
        }
    }

    /// The stored grid of the province in the cache, downloaded and converted on first use.
    fn grid(
        &self,
        fetcher: &dyn Fetcher,
        dir: &Path,
        progress: &mut dyn FnMut(Note),
    ) -> Result<fs::File, FetchError> {
        let path = dir.join(GRID);
        let io = |p: &Path, e| FetchError::Io(p.into(), e);
        if path
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() == self.lattice.file_bytes())
        {
            return fs::File::open(&path).map_err(|e| io(&path, e));
        }
        fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
        let url = self.sources.dtm50.as_str();
        let archive = fresh_part_name(&dir.join(ARCHIVE));
        let part = fresh_part_name(&path);
        let result = (|| {
            download_with_retries(fetcher, url, &archive, MAX_ARCHIVE_BYTES, progress)?;
            let zip = fs::File::open(&archive).map_err(|e| io(&archive, e))?;
            let mut out =
                std::io::BufWriter::new(fs::File::create(&part).map_err(|e| io(&part, e))?);
            dtm::convert(zip, self.lattice, &mut out).map_err(|e| bad_data(url, e))?;
            std::io::Write::flush(&mut out).map_err(|e| io(&part, e))?;
            drop(out);
            freemapper_fs::rename_cache_file(&part, &path).map_err(|(p, e)| FetchError::Io(p, e))
        })();
        let _ = fs::remove_file(&archive);
        let _ = fs::remove_file(&part);
        result?;
        fs::File::open(&path).map_err(|e| io(&path, e))
    }
}

impl RasterBackend for NorthernIrishTerrain {
    fn provider(&self) -> &ProviderInfo {
        &self.provider
    }

    fn estimate(&self, _area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let grid = env.cache.provider_dir(CACHE).join(GRID);
        vec![EstimateItem {
            what: LABEL.into(),
            megabytes: ARCHIVE_MEGABYTES,
            cached: grid
                .metadata()
                .is_ok_and(|m| m.len() == self.lattice.file_bytes()),
            part: Part::Terrain,
            store: Store::Cache,
        }]
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        // Every map says it, with or without a download: the heights are coarse everywhere.
        (env.progress)(note!("warning-terrain-coarse-osni"));
        let dir = project.dir().to_path_buf();
        let out = dir.join(TERRAIN_PATH);
        if env.mode == FetchMode::Offline {
            let records = project.records();
            if !records.terrain.as_ref().is_some_and(|r| r.covers(bbox)) {
                return Err(AdapterError::TerrainNotFetched);
            }
            return Ok(require_stored(&out, bbox, LABEL)?);
        }
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let cache = env.cache.provider_dir(CACHE);
        freemapper_fs::remove_stale_cache_parts(&cache, STALE_PART_AGE);
        (env.progress)(note!("progress-model-read", model = model(LABEL)));
        let mut file = self.grid(&fetcher, &cache, env.progress)?;
        let url = self.sources.dtm50.as_str();
        let crs = project.crs();
        let bounds = irish_bounds(crs, bbox)
            .ok_or_else(|| bad_data(url, "the map area has no position in the Irish Grid"))?;
        let native = dtm::read_window(&mut file, self.lattice, &bounds.buffered(100.0))
            .map_err(|e| bad_data(url, e))?;
        let raster = warp(&native, crs, bbox);
        let missing = raster.data.iter().filter(|z| !z.is_finite()).count();
        if missing == raster.data.len() {
            return Err(bad_data(url, "no terrain for the map area").into());
        }
        if missing > 0 {
            let percent = missing as f64 * 100.0 / raster.data.len() as f64;
            (env.progress)(note!(
                "warning-terrain-area-uncovered",
                model = model(LABEL),
                percent = format!("{percent:.1}")
            ));
        }
        write_float_raster(&raster, &dir, &out, LABEL)?;
        let records = project.records();
        *records.terrain = Some(WcsRecord {
            source: Some(LABEL.into()),
            fetched: env.today,
            bbox: stored_bbox(bbox),
            date: None,
        });
        *records.surface = None;
        *records.orthophoto = None;
        records.tiles.clear();
        records.ndsm_tiles.clear();
        project.save()
    }

    fn derive_inputs(
        &self,
        _: &DeriveEnv<'_>,
        _: &StoredRasters<'_>,
        _: &RasterArea,
    ) -> DeriveInputs {
        DeriveInputs {
            outdated: Vec::new(),
            orthophoto: Ok(OrthophotoInput::Absent),
            dtm: Ok(HeightInput::Stored),
            dsm: None,
            ndsm: Vec::new(),
        }
    }
}

fn bad_data(url: &str, message: impl ToString) -> FetchError {
    FetchError::Http {
        url: url.into(),
        message: message.to_string(),
    }
}

/// The box in the Irish Grid around the map area, from its corners. Over a few kilometres both
/// grids are transverse Mercator a few degrees apart, so the edges stay straight to well below
/// the buffer the caller adds.
fn irish_bounds(crs: Crs, bbox: &BoundingBox) -> Option<BoundingBox> {
    let mut bounds = BoundingBox {
        min_e: f64::INFINITY,
        min_n: f64::INFINITY,
        max_e: f64::NEG_INFINITY,
        max_n: f64::NEG_INFINITY,
    };
    for easting in [bbox.min_e, bbox.max_e] {
        for northing in [bbox.min_n, bbox.max_n] {
            let at = to_irish_grid(crs.inverse(ProjectedPoint { easting, northing })?);
            bounds.min_e = bounds.min_e.min(at.easting);
            bounds.max_e = bounds.max_e.max(at.easting);
            bounds.min_n = bounds.min_n.min(at.northing);
            bounds.max_n = bounds.max_n.max(at.northing);
        }
    }
    Some(bounds)
}

/// The heights on a grid of [`PIXEL_METRES`] over `bbox` in the map's CRS, each sampled bilinearly
/// where its centre lies in the Irish Grid.
fn warp(native: &Raster<f32>, crs: Crs, bbox: &BoundingBox) -> Raster<f32> {
    let grid = GridSpec::covering(bbox, PIXEL_METRES);
    let mut raster = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let at = ProjectedPoint {
                easting: grid.west + (f64::from(x) + 0.5) * grid.pixel_size,
                northing: grid.north - (f64::from(y) + 0.5) * grid.pixel_size,
            };
            if let Some(native_at) = crs.inverse(at).map(to_irish_grid)
                && let Some(z) = sample(
                    native,
                    native_at.easting,
                    native_at.northing,
                    Resample::Bilinear,
                )
            {
                raster.set(x, y, z);
            }
        }
    }
    raster
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::project::RasterRecords;
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WmsRecord};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::LatLon;
    use std::io::{Cursor, Write};
    use std::path::PathBuf;
    use tiff::decoder::{Decoder, DecodingResult};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    const HOST: &str = "https://dtm.example";
    /// Botanic Gardens, Belfast.
    const BELFAST: LatLon = LatLon {
        lat: 54.5823,
        lon: -5.9325,
    };

    /// A lattice of 4 km around the Irish Grid position of Belfast's Botanic Gardens.
    const AROUND_BELFAST: Lattice = Lattice {
        west: 332_000.0,
        north: 374_600.0,
        width: 80,
        height: 80,
    };

    /// The ground: a plane rising 1 m per 100 m to the east and 2 m per 100 m to the north.
    fn plane(e: f64, n: f64) -> f64 {
        (e - 330_000.0) / 100.0 + 2.0 * (n - 370_000.0) / 100.0
    }

    fn archive(lattice: Lattice) -> Vec<u8> {
        let mut csv = String::from("X,Y,Z\n");
        for row in 0..lattice.height {
            for column in 0..lattice.width {
                let e = lattice.west + 25.0 + 50.0 * f64::from(column);
                let n = lattice.north - 25.0 - 50.0 * f64::from(row);
                csv += &format!("{e},{n},{:.4}\n", plane(e, n));
            }
        }
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("OSNI_OpenData_50m_DTM.csv", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(csv.as_bytes()).unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn terrain() -> NorthernIrishTerrain {
        NorthernIrishTerrain::with_lattice(
            "northernireland",
            UrlPolicy::new(["dtm.example"]).unwrap(),
            TerrainSources {
                dtm50: format!("{HOST}/dtm.zip"),
            },
            AROUND_BELFAST,
        )
    }

    struct TestProject {
        dir: PathBuf,
        tiles: Vec<TileRecord>,
        ndsm_tiles: Vec<NdsmRecord>,
        orthophoto: Option<WmsRecord>,
        terrain: Option<WcsRecord>,
        surface: Option<WcsRecord>,
        saved: u32,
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
            self.saved += 1;
            Ok(())
        }

        fn dir(&self) -> &Path {
            &self.dir
        }

        fn region_bbox(&self) -> BoundingBox {
            area(BELFAST, 500.0)
        }

        fn crs(&self) -> Crs {
            Crs::Utm30
        }
    }

    fn project(scratch: &Path) -> TestProject {
        let dir = scratch.join("project");
        fs::create_dir_all(&dir).unwrap();
        TestProject {
            dir,
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
            saved: 0,
        }
    }

    fn area(at: LatLon, half: f64) -> BoundingBox {
        let p = Crs::Utm30.forward(at);
        BoundingBox {
            min_e: p.easting - half,
            min_n: p.northing - half,
            max_e: p.easting + half,
            max_n: p.northing + half,
        }
    }

    fn fetch(
        fetcher: &dyn Fetcher,
        project: &mut TestProject,
        mode: FetchMode,
        bbox: &BoundingBox,
        notes: &mut Vec<Note>,
    ) -> Result<(), AdapterError> {
        let cache = CacheDir::new(project.dir.join("cache"));
        let regions = Registry::new();
        let mut progress = |note: Note| notes.push(note);
        let mut env = AdapterEnv {
            fetcher,
            regions: &regions,
            cache: &cache,
            mode,
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        terrain().fetch(&mut env, project, bbox)
    }

    fn stored(project: &TestProject) -> Raster<f32> {
        let path = project.dir.join(TERRAIN_PATH);
        let bytes = fs::read(&path).unwrap();
        let world = fs::read_to_string(path.with_extension("tfw")).unwrap();
        let mut decoder = Decoder::new(Cursor::new(bytes)).unwrap();
        let (width, height) = decoder.dimensions().unwrap();
        let DecodingResult::F32(data) = decoder.read_image().unwrap() else {
            panic!("not Float32");
        };
        Raster {
            grid: GridSpec::from_world_file(&world, width, height).unwrap(),
            data,
        }
    }

    fn ids(notes: &[Note]) -> Vec<&str> {
        notes.iter().map(Note::id).collect()
    }

    #[test]
    fn the_heights_are_warped_into_the_zone_of_the_map_and_recorded_with_the_warning() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/dtm.zip"), archive(AROUND_BELFAST));
        let bbox = area(BELFAST, 200.0);
        let mut notes = Vec::new();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        assert_eq!(
            ids(&notes)[..2],
            ["warning-terrain-coarse-osni", "progress-model-read"]
        );
        assert!(!ids(&notes).contains(&"warning-terrain-area-uncovered"));
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, PIXEL_METRES));
        // Each cell holds the plane where its centre lies in the Irish Grid.
        for (x, y) in [(0, 0), (40, 40), (79, 0), (13, 71)] {
            let at = ProjectedPoint {
                easting: raster.grid.west + (f64::from(x) + 0.5) * PIXEL_METRES,
                northing: raster.grid.north - (f64::from(y) + 0.5) * PIXEL_METRES,
            };
            let irish = to_irish_grid(Crs::Utm30.inverse(at).unwrap());
            let expected = plane(irish.easting, irish.northing);
            assert!(
                (f64::from(raster.get(x, y)) - expected).abs() < 0.01,
                "{x} {y}: {} against {expected}",
                raster.get(x, y)
            );
        }
        let record = project.terrain.as_ref().unwrap();
        assert_eq!(record.source.as_deref(), Some(LABEL));
        assert!(record.covers(&bbox));
        assert_eq!(project.saved, 1);
        // The cache keeps the grid, not the archive.
        let cache = project.dir.join("cache").join(CACHE);
        assert_eq!(
            fs::metadata(cache.join(GRID)).unwrap().len(),
            AROUND_BELFAST.file_bytes()
        );
        assert!(!cache.join(ARCHIVE).exists());
        // A second map asks nothing.
        let before = fetcher.calls.get();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        assert_eq!(fetcher.calls.get(), before);
    }

    #[test]
    fn an_area_partly_beyond_the_heights_is_stored_with_a_warning_and_one_beyond_all_is_refused() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/dtm.zip"), archive(AROUND_BELFAST));
        // The lattice ends about 2.2 km east of the gardens.
        let east = Crs::Utm30.forward(BELFAST);
        let edge = BoundingBox {
            min_e: east.easting + 1_200.0,
            min_n: east.northing - 200.0,
            max_e: east.easting + 2_400.0,
            max_n: east.northing + 200.0,
        };
        let mut notes = Vec::new();
        fetch(&fetcher, &mut project, FetchMode::Online, &edge, &mut notes).unwrap();
        let stored = stored(&project);
        let missing = stored.data.iter().filter(|z| z.is_nan()).count();
        let percent = format!("{:.1}", missing as f64 * 100.0 / stored.data.len() as f64);
        assert!((1..stored.data.len()).contains(&missing), "{missing}");
        let warning = notes
            .iter()
            .find(|n| n.id() == "warning-terrain-area-uncovered")
            .expect("the gap is warned about");
        assert!(
            warning.contains(&format!("{percent} %")),
            "{percent}: {warning}"
        );
        let far = BoundingBox {
            min_e: east.easting + 10_000.0,
            max_e: east.easting + 10_400.0,
            ..edge
        };
        let mut project = self::project(&scratch.path().join("other"));
        let result = fetch(&fetcher, &mut project, FetchMode::Online, &far, &mut notes);
        assert!(
            matches!(result, Err(AdapterError::Fetch(FetchError::Http { ref message, .. })) if message == "no terrain for the map area"),
            "{result:?}"
        );
        assert!(project.terrain.is_none() && project.saved == 0);
    }

    #[test]
    fn a_cached_grid_of_another_length_is_downloaded_again() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/dtm.zip"), archive(AROUND_BELFAST));
        let cache = project.dir.join("cache").join(CACHE);
        fs::create_dir_all(&cache).unwrap();
        fs::write(cache.join(GRID), b"short").unwrap();
        let mut notes = Vec::new();
        fetch(
            &fetcher,
            &mut project,
            FetchMode::Online,
            &area(BELFAST, 200.0),
            &mut notes,
        )
        .unwrap();
        assert!(fetcher.calls.get() > 0);
        assert_eq!(
            fs::metadata(cache.join(GRID)).unwrap().len(),
            AROUND_BELFAST.file_bytes()
        );
    }

    #[test]
    fn a_broken_archive_is_refused_and_nothing_is_kept_in_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/dtm.zip"), b"no zip".to_vec());
        let mut notes = Vec::new();
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Online,
            &area(BELFAST, 200.0),
            &mut notes,
        );
        assert!(
            matches!(result, Err(AdapterError::Fetch(FetchError::Http { .. }))),
            "{result:?}"
        );
        let cache = project.dir.join("cache").join(CACHE);
        let left: Vec<_> = fs::read_dir(&cache).unwrap().flatten().collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn offline_the_stored_terrain_is_used_and_the_warning_still_comes() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/dtm.zip"), archive(AROUND_BELFAST));
        let bbox = area(BELFAST, 200.0);
        let mut notes = Vec::new();
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Offline,
            &bbox,
            &mut notes,
        );
        assert!(
            matches!(result, Err(AdapterError::TerrainNotFetched)),
            "{result:?}"
        );
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let asked = fetcher.calls.get();
        let mut offline = Vec::new();
        fetch(
            &fetcher,
            &mut project,
            FetchMode::Offline,
            &bbox,
            &mut offline,
        )
        .unwrap();
        assert_eq!(fetcher.calls.get(), asked);
        assert_eq!(ids(&offline), ["warning-terrain-coarse-osni"]);
    }

    #[test]
    fn the_estimate_names_the_archive_once_and_whether_the_grid_is_cached() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let env = EstimateEnv { cache: &cache };
        let bbox = area(BELFAST, 500.0);
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        };
        let backend = terrain();
        let items = backend.estimate(&area, &env);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].what, LABEL);
        assert_eq!(items[0].megabytes, ARCHIVE_MEGABYTES);
        assert_eq!(
            (items[0].part, items[0].store),
            (Part::Terrain, Store::Cache)
        );
        assert!(!items[0].cached);
        let dir = cache.provider_dir(CACHE);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(GRID),
            vec![0u8; AROUND_BELFAST.file_bytes() as usize],
        )
        .unwrap();
        assert!(backend.estimate(&area, &env)[0].cached);
    }

    #[test]
    fn the_derive_reads_the_stored_terrain_and_nothing_else() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let regions = Registry::default();
        let stored = StoredRasters {
            tiles: &[],
            ndsm_tiles: &[],
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let bbox = area(BELFAST, 200.0);
        let inputs = terrain().derive_inputs(
            &DeriveEnv {
                regions: &regions,
                cache: &cache,
            },
            &stored,
            &RasterArea {
                bbox,
                region_bbox: bbox,
            },
        );
        assert!(matches!(inputs.dtm, Ok(HeightInput::Stored)));
        assert!(matches!(inputs.orthophoto, Ok(OrthophotoInput::Absent)));
        assert!(inputs.dsm.is_none() && inputs.ndsm.is_empty() && inputs.outdated.is_empty());
    }
}
