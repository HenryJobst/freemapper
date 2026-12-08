// SPDX-License-Identifier: AGPL-3.0-or-later

//! The terrain of Northern Ireland: the LiDAR of OpenDataNI where it was flown, the OSNI 50 m
//! DTM elsewhere, read in the Irish Grid and warped into the map's UTM zone.

use std::fs;
use std::path::Path;

use freemapper_adapter_api::cache::STALE_PART_AGE;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, download_with_retries};
use freemapper_adapter_api::fs::fresh_part_name;
use freemapper_adapter_api::note::{Arg, Note};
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
use freemapper_georef::crs::{BoundingBox, Crs, LatLon, ProjectedPoint};
use freemapper_sources::float_tiff::write_float_raster;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{SURFACE_RELPATH, keep_stored_surface, keep_surface};
use freemapper_sources::warp::{Resample, sample};

use crate::dtm::{self, Lattice};
use crate::irish_grid::to_irish_grid;
use crate::lidar::{Index, Kind, Tile};

const CACHE: &str = "northernireland";
const ARCHIVE: &str = "osni-dtm50.zip";
const GRID: &str = "osni-dtm50.grid";
const TERRAIN_PATH: &str = "data/dgm1.tif";
/// The name of the coarse model in the records, the progress lines and the credit.
pub(crate) const LABEL: &str = "OSNI 50 m DTM";
/// The terrain of a map wholly on the LiDAR.
pub(crate) const LIDAR: &str = "OpenDataNI LiDAR DTM";
/// The terrain of a map partly on the LiDAR.
pub(crate) const MIXED: &str = "OpenDataNI LiDAR DTM and OSNI 50 m DTM";
/// The surface model, only where the terrain is LiDAR.
const SURFACE: &str = "OpenDataNI LiDAR DSM";
/// The ZIP has 37.4 MB; a download of more than twice that is refused.
const MAX_ARCHIVE_BYTES: u64 = 80_000_000;
const ARCHIVE_MEGABYTES: f64 = 37.4;
/// The stored terrain without LiDAR: 5 m cells, bilinear from the 50 m lattice, so that contours
/// and the hillshade follow the ground smoothly instead of in 50 m steps.
const PIXEL_METRES: f64 = 5.0;
/// The stored terrain where LiDAR lies under the map: the cells of the LiDAR.
const LIDAR_PIXEL_METRES: f64 = 1.0;
/// The positions of the pixels in the Irish Grid are worked out exactly every this many pixels
/// and linearly between.
const STEP: u32 = 16;

/// The credit of the coarse model.
pub(crate) const CREDIT: &str = "Contains public sector information from the OSNI Open Data 50 m DTM, \
     © Land & Property Services (Northern Ireland)";
/// The credit of the LiDAR: OSNI flew the river basins, the Department for Infrastructure
/// Belfast and the shores of Lough Neagh.
pub(crate) const LIDAR_CREDIT: &str = "Contains public sector information from the River Basin LiDAR of OSNI, \
     © Land & Property Services, and the LiDAR of the Department for Infrastructure (Rivers), Northern Ireland";

/// The credits of the terrain recorded as `source`.
pub(crate) fn credits(source: &str) -> &'static [&'static str] {
    match source {
        LABEL => &[CREDIT],
        LIDAR => &[LIDAR_CREDIT],
        MIXED => &[LIDAR_CREDIT, CREDIT],
        _ => &[],
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct TerrainSources {
    pub dtm50: String,
}

pub(crate) struct NorthernIrishTerrain {
    provider: ProviderInfo,
    policy: UrlPolicy,
    sources: TerrainSources,
    lattice: Lattice,
    index: Index,
}

impl NorthernIrishTerrain {
    pub(crate) fn new(id: &'static str, policy: UrlPolicy, sources: TerrainSources) -> Self {
        Self::with(id, policy, sources, dtm::PROVINCE, Index::embedded())
    }

    fn with(
        id: &'static str,
        policy: UrlPolicy,
        sources: TerrainSources,
        lattice: Lattice,
        index: Index,
    ) -> Self {
        Self {
            provider: ProviderInfo {
                id: AdapterId::built_in(id),
                cache_dir: Some(CACHE.into()),
                terrain_source: "Northern Irish terrain model".into(),
                kind: RasterKind::PerArea,
            },
            policy,
            sources,
            lattice,
            index,
        }
    }

    /// The stored grid of the province in the cache, downloaded and converted on first use;
    /// offline only the stored one.
    fn grid(
        &self,
        fetcher: &dyn Fetcher,
        mode: FetchMode,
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
        if mode == FetchMode::Offline {
            return Err(FetchError::NotStored {
                label: LABEL.into(),
                path,
            });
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

    /// The heights of `tiles` in the Irish Grid, in their order.
    fn read_tiles(
        &self,
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        dir: &Path,
        tiles: &[&Tile],
    ) -> Result<Vec<Raster<f32>>, FetchError> {
        tiles
            .iter()
            .map(|tile| self.index.read(fetcher, mode, dir, tile))
            .collect()
    }

    /// The surface model where the terrain is LiDAR (`lidar`, one flag per pixel): the nDSM
    /// compares it with that terrain only. Without a surface tile under the map the stored one
    /// goes; a failure keeps a stored one that covers the map, as everywhere.
    #[allow(clippy::too_many_arguments)]
    fn surface(
        &self,
        env: &mut AdapterEnv<'_>,
        fetcher: &dyn Fetcher,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
        bounds: &BoundingBox,
        positions: &Positions,
        lidar: &[bool],
    ) -> Result<(), AdapterError> {
        if env.skip_surface {
            keep_stored_surface(env, project, bbox);
            return project.save();
        }
        let dir = project.dir().to_path_buf();
        let tiles = self.index.touching(&bounds.buffered(2.0), Kind::Surface);
        if tiles.is_empty() || !lidar.contains(&true) {
            *project.records().surface = None;
            let file = dir.join(SURFACE_RELPATH);
            for path in [file.with_extension("tfw"), file] {
                freemapper_fs::remove_inside(&dir, &path);
            }
            return project.save();
        }
        (env.progress)(note!("progress-model-read", model = model(SURFACE)));
        let cache = env.cache.provider_dir(CACHE);
        let read = self
            .read_tiles(fetcher, env.mode, &cache, &tiles)
            .map(|sources| {
                let mut surface = Raster::filled(positions.grid, f32::NAN);
                paint(&mut surface, positions, &sources);
                for (z, _) in surface.data.iter_mut().zip(lidar).filter(|(_, l)| !**l) {
                    *z = f32::NAN;
                }
                surface
            });
        match read {
            Ok(surface) => {
                write_float_raster(&surface, &dir, &dir.join(SURFACE_RELPATH), SURFACE)?;
                let records = project.records();
                let fetched = fetched_on(env, records.surface.as_ref());
                *records.surface = Some(WcsRecord {
                    source: Some(SURFACE.into()),
                    fetched,
                    bbox: stored_bbox(bbox),
                    date: None,
                });
            }
            Err(e) => keep_surface(env, project, bbox, SURFACE, Arg::error(e)),
        }
        project.save()
    }
}

/// The day a model is recorded as fetched: today, offline the day of the stored one.
fn fetched_on(env: &AdapterEnv<'_>, old: Option<&WcsRecord>) -> chrono::NaiveDate {
    match (env.mode, old) {
        (FetchMode::Offline, Some(old)) => old.fetched,
        _ => env.today,
    }
}

impl RasterBackend for NorthernIrishTerrain {
    fn provider(&self) -> &ProviderInfo {
        &self.provider
    }

    /// The 50 m DTM, and the LiDAR tiles under the map by survey and model, with their names.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let cache = env.cache.provider_dir(CACHE);
        let mut items = vec![EstimateItem {
            what: LABEL.into(),
            megabytes: ARCHIVE_MEGABYTES,
            cached: cache
                .join(GRID)
                .metadata()
                .is_ok_and(|m| m.len() == self.lattice.file_bytes()),
            part: Part::Terrain,
            store: Store::Cache,
        }];
        let b = &area.bbox_25833;
        let centre = Crs::Utm33.inverse(ProjectedPoint {
            easting: (b.min_e + b.max_e) / 2.0,
            northing: (b.min_n + b.max_n) / 2.0,
        });
        let Some(bounds) =
            centre.and_then(|c: LatLon| irish_bounds(Crs::for_position(c), &area.map_bbox))
        else {
            return items;
        };
        for (kind, model, part) in [
            (Kind::Terrain, LIDAR, Part::Terrain),
            (Kind::Surface, SURFACE, Part::Surface),
        ] {
            let tiles = self.index.touching(&bounds.buffered(2.0), kind);
            for (i, survey) in self.index.surveys.iter().enumerate() {
                let of: Vec<&&Tile> = tiles.iter().filter(|t| t.survey == i).collect();
                if of.is_empty() {
                    continue;
                }
                let names: Vec<&str> = of.iter().map(|t| t.name.as_str()).collect();
                items.push(EstimateItem {
                    what: format!(
                        "{model} {} ({}): {}",
                        survey.year,
                        survey.name(),
                        names.join(", ")
                    ),
                    megabytes: of.iter().map(|t| t.packed as f64).sum::<f64>() / 1e6,
                    cached: of.iter().all(|t| t.cache_file(&cache, survey).is_file()),
                    part,
                    store: Store::Cache,
                });
            }
        }
        items
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let dir = project.dir().to_path_buf();
        let out = dir.join(TERRAIN_PATH);
        let mode = env.mode;
        if mode == FetchMode::Offline
            && !project
                .records()
                .terrain
                .as_ref()
                .is_some_and(|r| r.covers(bbox))
        {
            return Err(AdapterError::TerrainNotFetched);
        }
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let cache = env.cache.provider_dir(CACHE);
        freemapper_fs::remove_stale_cache_parts(&cache, STALE_PART_AGE);
        let url = self.sources.dtm50.as_str();
        let crs = project.crs();
        let bounds = irish_bounds(crs, bbox)
            .ok_or_else(|| bad_data(url, "the map area has no position in the Irish Grid"))?;
        let tiles = self.index.touching(&bounds.buffered(2.0), Kind::Terrain);
        let pixel = if tiles.is_empty() {
            PIXEL_METRES
        } else {
            LIDAR_PIXEL_METRES
        };
        let positions = Positions::new(crs, GridSpec::covering(bbox, pixel));
        let mut raster = Raster::filled(positions.grid, f32::NAN);
        let mut lidar = 0;
        if !tiles.is_empty() {
            (env.progress)(note!("progress-model-read", model = model(LIDAR)));
            let sources = self.read_tiles(&fetcher, mode, &cache, &tiles)?;
            lidar = paint(&mut raster, &positions, &sources);
        }
        let on_lidar: Vec<bool> = raster.data.iter().map(|z| z.is_finite()).collect();
        let total = raster.data.len();
        let mut coarse = 0;
        if lidar < total {
            (env.progress)(note!("progress-model-read", model = model(LABEL)));
            let mut file = self.grid(&fetcher, mode, &cache, env.progress)?;
            let native = dtm::read_window(&mut file, self.lattice, &bounds.buffered(100.0))
                .map_err(|e| bad_data(url, e))?;
            coarse = paint(&mut raster, &positions, &[native]);
        }
        let missing = total - lidar - coarse;
        if missing == total {
            return Err(bad_data(url, "no terrain for the map area").into());
        }
        let label = match (lidar, coarse) {
            (0, _) => LABEL,
            (_, 0) => LIDAR,
            _ => MIXED,
        };
        if lidar == 0 {
            // The heights are coarse everywhere.
            (env.progress)(note!("warning-terrain-coarse-osni"));
        } else if coarse > 0 {
            (env.progress)(note!(
                "warning-terrain-coarse-osni-share",
                percent = percent(coarse, total)
            ));
        }
        if missing > 0 {
            (env.progress)(note!(
                "warning-terrain-area-uncovered",
                model = model(label),
                percent = percent(missing, total)
            ));
        }
        write_float_raster(&raster, &dir, &out, label)?;
        drop(raster);
        let records = project.records();
        let fetched = fetched_on(env, records.terrain.as_ref());
        *records.terrain = Some(WcsRecord {
            source: Some(label.into()),
            fetched,
            bbox: stored_bbox(bbox),
            date: None,
        });
        *records.orthophoto = None;
        records.tiles.clear();
        records.ndsm_tiles.clear();
        project.save()?;
        self.surface(env, &fetcher, project, bbox, &bounds, &positions, &on_lidar)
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
            dsm: Some(Ok(HeightInput::Stored)),
            ndsm: Vec::new(),
        }
    }
}

/// `part` of `total` in percent with one decimal. A share of a few pixels reads 0.1 % and not
/// 0.0 %, and one short of the whole 99.9 % and not 100.0 %.
fn percent(part: usize, total: usize) -> String {
    let share = part as f64 * 100.0 / total as f64;
    let share = match part {
        0 => 0.0,
        _ if part == total => 100.0,
        _ => share.clamp(0.1, 99.9),
    };
    format!("{share:.1}")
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

/// Where the pixel centres of a grid in the map's CRS lie in the Irish Grid: worked out exactly
/// at every [`STEP`]th pixel in both directions and linearly between. Over 16 pixels of a metre
/// the two transverse Mercator grids bend by far less than a millimetre.
struct Positions {
    grid: GridSpec,
    /// The nodes, row by row, `columns` to a row.
    nodes: Vec<Option<ProjectedPoint>>,
    columns: u32,
}

impl Positions {
    fn new(crs: Crs, grid: GridSpec) -> Self {
        let columns = (grid.width - 1) / STEP + 2;
        let rows = (grid.height - 1) / STEP + 2;
        let mut nodes = Vec::with_capacity((columns * rows) as usize);
        for row in 0..rows {
            for column in 0..columns {
                let at = ProjectedPoint {
                    easting: grid.west + (f64::from(column * STEP) + 0.5) * grid.pixel_size,
                    northing: grid.north - (f64::from(row * STEP) + 0.5) * grid.pixel_size,
                };
                nodes.push(crs.inverse(at).map(to_irish_grid));
            }
        }
        Self {
            grid,
            nodes,
            columns,
        }
    }

    /// The Irish Grid position of the centre of pixel (`x`, `y`).
    fn at(&self, x: u32, y: u32) -> Option<ProjectedPoint> {
        let (column, row) = (x / STEP, y / STEP);
        let node = |c: u32, r: u32| self.nodes[(r * self.columns + c) as usize];
        let (nw, ne, sw, se) = (
            node(column, row)?,
            node(column + 1, row)?,
            node(column, row + 1)?,
            node(column + 1, row + 1)?,
        );
        let tx = f64::from(x % STEP) / f64::from(STEP);
        let ty = f64::from(y % STEP) / f64::from(STEP);
        let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
        Some(ProjectedPoint {
            easting: mix(
                mix(nw.easting, ne.easting, tx),
                mix(sw.easting, se.easting, tx),
                ty,
            ),
            northing: mix(
                mix(nw.northing, ne.northing, tx),
                mix(sw.northing, se.northing, tx),
                ty,
            ),
        })
    }
}

/// Fills the pixels of `raster` that have no height yet, each from the first of `sources` (in
/// the Irish Grid) that has one where the pixel lies, sampled bilinearly; returns how many it
/// filled.
fn paint(raster: &mut Raster<f32>, positions: &Positions, sources: &[Raster<f32>]) -> usize {
    let mut filled = 0;
    for y in 0..raster.grid.height {
        for x in 0..raster.grid.width {
            if !raster.get(x, y).is_nan() {
                continue;
            }
            let Some(at) = positions.at(x, y) else {
                continue;
            };
            let z = sources
                .iter()
                .find_map(|s| sample(s, at.easting, at.northing, Resample::Bilinear));
            if let Some(z) = z {
                raster.set(x, y, z);
                filled += 1;
            }
        }
    }
    filled
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_share_of_a_few_pixels_is_never_written_as_zero() {
        assert_eq!(super::percent(1, 1_000_000), "0.1");
        assert_eq!(super::percent(146, 1000), "14.6");
        assert_eq!(super::percent(1000, 1000), "100.0");
        assert_eq!(super::percent(0, 1000), "0.0");
        assert_eq!(super::percent(999_999, 1_000_000), "99.9");
    }

    use super::*;
    use crate::lidar::tests::{Ranges, grid, survey_zip};
    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::project::RasterRecords;
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WmsRecord};
    use freemapper_adapter_api::registry::Registry;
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

    /// The ground of the LiDAR: the plane, 100 m higher, so that each pixel tells its source.
    fn lidar(e: f64, n: f64) -> f64 {
        plane(e, n) + 100.0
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

    /// One tile of a survey: its kind, its south-west corner and the heights where it has them.
    struct Sheet {
        name: &'static str,
        surface: bool,
        corner: (f64, f64),
        z: fn(f64, f64) -> Option<f64>,
    }

    /// The cells of the test tiles: 5 m, so that a kilometre is quick to write.
    const CELL: f64 = 5.0;
    const SIDE: u32 = 200;

    /// The ZIP of a survey at `url` and its index lines as survey `number`.
    fn survey(number: usize, year: u16, url: &str, sheets: &[Sheet]) -> (Vec<u8>, Vec<String>) {
        let texts: Vec<(String, String)> = sheets
            .iter()
            .map(|s| {
                let folder = if s.surface { "DSM_1m" } else { "DTM_1m" };
                let text = grid(s.corner, (SIDE, SIDE), CELL, |c, r| {
                    let e = s.corner.0 + (f64::from(c) + 0.5) * CELL;
                    let n = s.corner.1 + (f64::from(SIDE - r) - 0.5) * CELL;
                    (s.z)(e, n)
                });
                (format!("Survey/{folder}/{}.asc", s.name), text)
            })
            .collect();
        let members: Vec<(&str, &str, bool)> = texts
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str(), true))
            .collect();
        let (bytes, lines) = survey_zip(&members);
        let mut index = vec![format!("Z,{number},{year},1,{url}")];
        index.extend(lines.iter().map(|l| format!("{number}{}", &l[1..])));
        (bytes, index)
    }

    /// The Irish Grid corner of the kilometre square that holds `at`, and `dx`, `dy` squares on.
    fn square(at: LatLon, dx: f64, dy: f64) -> (f64, f64) {
        let p = to_irish_grid(at);
        (
            (p.easting / 1000.0).floor() * 1000.0 + dx * 1000.0,
            (p.northing / 1000.0).floor() * 1000.0 + dy * 1000.0,
        )
    }

    /// The nine kilometre squares around the gardens, terrain and surface, from survey 0.
    fn around(z: fn(f64, f64) -> Option<f64>, surface: fn(f64, f64) -> Option<f64>) -> Vec<Sheet> {
        const NAMES: [&str; 9] = ["A", "B", "C", "D", "E", "F", "G", "H", "I"];
        let mut sheets = Vec::new();
        for (i, (dx, dy)) in [-1.0, 0.0, 1.0]
            .into_iter()
            .flat_map(|dx| [-1.0, 0.0, 1.0].map(|dy| (dx, dy)))
            .enumerate()
        {
            sheets.push(Sheet {
                name: NAMES[i],
                surface: false,
                corner: square(BELFAST, dx, dy),
                z,
            });
            sheets.push(Sheet {
                name: NAMES[i],
                surface: true,
                corner: square(BELFAST, dx, dy),
                z: surface,
            });
        }
        sheets
    }

    fn terrain_with(index: Index) -> NorthernIrishTerrain {
        NorthernIrishTerrain::with(
            "northernireland",
            UrlPolicy::new(["dtm.example", "lidar.example"]).unwrap(),
            TerrainSources {
                dtm50: format!("{HOST}/dtm.zip"),
            },
            AROUND_BELFAST,
            index,
        )
    }

    fn terrain() -> NorthernIrishTerrain {
        terrain_with(Index::default())
    }

    /// A server of the 50 m DTM and of the given surveys, and the index of the surveys.
    fn served(surveys: &[(Vec<u8>, Vec<String>, &str)]) -> (Ranges, Index) {
        let fetcher = Ranges::default();
        fetcher
            .inner
            .insert(&format!("{HOST}/dtm.zip"), archive(AROUND_BELFAST));
        let mut lines = Vec::new();
        for (bytes, index, url) in surveys {
            fetcher.inner.insert(url, bytes.clone());
            lines.extend(index.iter().cloned());
        }
        // The surveys first, as the script writes them.
        lines.sort_by_key(|l| !l.starts_with('Z'));
        (fetcher, Index::parse(&lines.join("\n")).unwrap())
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

    struct Run<'a> {
        backend: &'a NorthernIrishTerrain,
        mode: FetchMode,
        skip_surface: bool,
    }

    impl Run<'_> {
        fn fetch(
            &self,
            fetcher: &dyn Fetcher,
            project: &mut TestProject,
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
                mode: self.mode,
                today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
                skip_surface: self.skip_surface,
                progress: &mut progress,
            };
            self.backend.fetch(&mut env, project, bbox)
        }
    }

    fn fetch(
        fetcher: &dyn Fetcher,
        project: &mut TestProject,
        mode: FetchMode,
        bbox: &BoundingBox,
        notes: &mut Vec<Note>,
    ) -> Result<(), AdapterError> {
        let backend = terrain();
        Run {
            backend: &backend,
            mode,
            skip_surface: false,
        }
        .fetch(fetcher, project, bbox, notes)
    }

    fn read(path: &Path) -> Raster<f32> {
        let bytes = fs::read(path).unwrap();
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

    fn stored(project: &TestProject) -> Raster<f32> {
        read(&project.dir.join(TERRAIN_PATH))
    }

    /// The Irish Grid position of the centre of pixel (`x`, `y`) of `grid`, worked out exactly.
    fn irish(grid: &GridSpec, x: u32, y: u32) -> ProjectedPoint {
        let at = ProjectedPoint {
            easting: grid.west + (f64::from(x) + 0.5) * grid.pixel_size,
            northing: grid.north - (f64::from(y) + 0.5) * grid.pixel_size,
        };
        to_irish_grid(Crs::Utm30.inverse(at).unwrap())
    }

    fn ids(notes: &[Note]) -> Vec<&str> {
        notes.iter().map(Note::id).collect()
    }

    fn whole_dtm_fetcher() -> Ranges {
        let fetcher = Ranges::default();
        fetcher
            .inner
            .insert(&format!("{HOST}/dtm.zip"), archive(AROUND_BELFAST));
        fetcher
    }

    #[test]
    fn without_lidar_the_heights_are_warped_from_the_50_m_dtm_with_the_warning() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = whole_dtm_fetcher();
        let bbox = area(BELFAST, 200.0);
        let mut notes = Vec::new();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        assert_eq!(
            ids(&notes),
            [
                "progress-model-read",
                "progress-downloaded",
                "warning-terrain-coarse-osni"
            ]
        );
        assert!(!ids(&notes).contains(&"warning-terrain-area-uncovered"));
        assert!(!ids(&notes).contains(&"warning-terrain-coarse-osni-share"));
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, PIXEL_METRES));
        // Each cell holds the plane where its centre lies in the Irish Grid.
        for (x, y) in [(0, 0), (40, 40), (79, 0), (13, 71)] {
            let irish = irish(&raster.grid, x, y);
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
        assert!(project.surface.is_none());
        assert_eq!(project.saved, 2);
        // The cache keeps the grid, not the archive.
        let cache = project.dir.join("cache").join(CACHE);
        assert_eq!(
            fs::metadata(cache.join(GRID)).unwrap().len(),
            AROUND_BELFAST.file_bytes()
        );
        assert!(!cache.join(ARCHIVE).exists());
        // A second map asks nothing.
        let before = fetcher.inner.calls.get();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        assert_eq!(fetcher.inner.calls.get(), before);
    }

    #[test]
    fn an_area_partly_beyond_the_heights_is_stored_with_a_warning_and_one_beyond_all_is_refused() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = whole_dtm_fetcher();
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
        let fetcher = whole_dtm_fetcher();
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
        assert!(fetcher.inner.calls.get() > 0);
        assert_eq!(
            fs::metadata(cache.join(GRID)).unwrap().len(),
            AROUND_BELFAST.file_bytes()
        );
    }

    #[test]
    fn a_broken_archive_is_refused_and_nothing_is_kept_in_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = Ranges::default();
        fetcher
            .inner
            .insert(&format!("{HOST}/dtm.zip"), b"no zip".to_vec());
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
    fn offline_the_cached_grid_is_used_and_the_warning_still_comes() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let fetcher = whole_dtm_fetcher();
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
        let fetched = project.terrain.as_ref().unwrap().fetched;
        project.terrain.as_mut().unwrap().fetched = fetched.pred_opt().unwrap();
        let asked = fetcher.inner.calls.get();
        let mut offline = Vec::new();
        fetch(
            &fetcher,
            &mut project,
            FetchMode::Offline,
            &bbox,
            &mut offline,
        )
        .unwrap();
        assert_eq!(fetcher.inner.calls.get(), asked);
        assert_eq!(
            ids(&offline),
            ["progress-model-read", "warning-terrain-coarse-osni"]
        );
        // Offline the record keeps the day of the download.
        assert_eq!(
            project.terrain.as_ref().unwrap().fetched,
            fetched.pred_opt().unwrap()
        );
        // Without the grid in the cache nothing is stored offline.
        fs::remove_file(project.dir.join("cache").join(CACHE).join(GRID)).unwrap();
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Offline,
            &bbox,
            &mut offline,
        );
        assert!(
            matches!(result, Err(AdapterError::Fetch(FetchError::NotStored { ref label, .. })) if label == LABEL),
            "{result:?}"
        );
        assert_eq!(fetcher.inner.calls.get(), asked);
    }

    const SURVEY: &str = "https://lidar.example/lagan_15_03_2010.zip";
    const NEWER: &str = "https://lidar.example/east-belfast_29_05_2013.zip";

    fn everywhere(e: f64, n: f64) -> Option<f64> {
        Some(lidar(e, n))
    }

    fn trees(e: f64, n: f64) -> Option<f64> {
        Some(lidar(e, n) + 7.0)
    }

    #[test]
    fn where_lidar_covers_the_map_the_heights_are_its_own_at_a_metre_and_the_dtm_is_not_needed() {
        let (bytes, lines) = survey(0, 2010, SURVEY, &around(everywhere, trees));
        let (fetcher, index) = served(&[(bytes, lines, SURVEY)]);
        let backend = terrain_with(index);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        project.surface = Some(WcsRecord {
            source: Some("old".into()),
            fetched: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            bbox: [0.0; 4],
            date: None,
        });
        let bbox = area(BELFAST, 200.0);
        let mut notes = Vec::new();
        let run = Run {
            backend: &backend,
            mode: FetchMode::Online,
            skip_surface: false,
        };
        run.fetch(&fetcher, &mut project, &bbox, &mut notes)
            .unwrap();
        assert_eq!(
            notes
                .iter()
                .map(|n| (n.id(), n.to_string()))
                .collect::<Vec<_>>()
                .len(),
            2,
            "{notes:?}"
        );
        assert!(
            notes[0].contains(LIDAR) && notes[1].contains(SURFACE),
            "{notes:?}"
        );
        // Only ranges of the survey: the 50 m DTM is not downloaded.
        assert!(fetcher.inner.log.borrow().is_empty());
        assert!(fetcher.asked.borrow().iter().all(|(url, _)| url == SURVEY));
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, LIDAR_PIXEL_METRES));
        let surface = read(&project.dir.join(SURFACE_RELPATH));
        assert_eq!(surface.grid, raster.grid);
        for (x, y) in [(0, 0), (200, 200), (399, 0), (17, 389)] {
            let at = irish(&raster.grid, x, y);
            let expected = lidar(at.easting, at.northing);
            assert!(
                (f64::from(raster.get(x, y)) - expected).abs() < 0.01,
                "{x} {y}: {} against {expected}",
                raster.get(x, y)
            );
            assert!(
                (f64::from(surface.get(x, y)) - expected - 7.0).abs() < 0.01,
                "{x} {y}: {}",
                surface.get(x, y)
            );
        }
        let terrain = project.terrain.as_ref().unwrap();
        assert_eq!(terrain.source.as_deref(), Some(LIDAR));
        let record = project.surface.as_ref().unwrap();
        assert_eq!(record.source.as_deref(), Some(SURFACE));
        assert!(record.covers(&bbox));
        assert_eq!(
            record.fetched,
            NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
        );
        assert_eq!(project.saved, 2);
        // The tiles stay in the cache: offline the same map asks nothing.
        let asked = fetcher.asked.borrow().len();
        let mut offline = Vec::new();
        Run {
            mode: FetchMode::Offline,
            ..run
        }
        .fetch(&fetcher, &mut project, &bbox, &mut offline)
        .unwrap();
        assert_eq!(fetcher.asked.borrow().len(), asked);
        assert_eq!(stored(&project).data, raster.data);
    }

    /// The LiDAR ends at an Irish Grid easting a little east of the gardens.
    fn west_half(e: f64, n: f64) -> Option<f64> {
        (e < to_irish_grid(BELFAST).easting + 50.0).then(|| lidar(e, n))
    }

    #[test]
    fn where_lidar_covers_part_of_the_map_the_rest_comes_from_the_dtm_and_its_share_is_named() {
        let (bytes, lines) = survey(0, 2010, SURVEY, &around(west_half, trees));
        let (fetcher, index) = served(&[(bytes, lines, SURVEY)]);
        let backend = terrain_with(index);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let bbox = area(BELFAST, 200.0);
        let mut notes = Vec::new();
        Run {
            backend: &backend,
            mode: FetchMode::Online,
            skip_surface: false,
        }
        .fetch(&fetcher, &mut project, &bbox, &mut notes)
        .unwrap();
        let raster = stored(&project);
        let surface = read(&project.dir.join(SURFACE_RELPATH));
        let (mut on_lidar, mut coarse) = (0, 0);
        for y in 0..raster.grid.height {
            for x in 0..raster.grid.width {
                let at = irish(&raster.grid, x, y);
                let z = f64::from(raster.get(x, y));
                if (z - lidar(at.easting, at.northing)).abs() < 0.05 {
                    on_lidar += 1;
                    assert!(!surface.get(x, y).is_nan(), "{x} {y}");
                } else {
                    assert!(
                        (z - plane(at.easting, at.northing)).abs() < 0.05,
                        "{x} {y}: {z}"
                    );
                    // No nDSM over the coarse heights.
                    assert!(surface.get(x, y).is_nan(), "{x} {y}");
                    coarse += 1;
                }
            }
        }
        let total = raster.data.len();
        assert!(
            on_lidar > total / 4 && coarse > total / 4,
            "{on_lidar} {coarse}"
        );
        let percent = format!("{:.1}", coarse as f64 * 100.0 / total as f64);
        let warning = notes
            .iter()
            .find(|n| n.id() == "warning-terrain-coarse-osni-share")
            .expect("the share is named");
        assert!(
            warning.contains(&format!("{percent} %")),
            "{percent}: {warning}"
        );
        assert!(!ids(&notes).contains(&"warning-terrain-coarse-osni"));
        assert!(!ids(&notes).contains(&"warning-terrain-area-uncovered"));
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(MIXED)
        );
    }

    #[test]
    fn the_newest_survey_wins_where_it_has_heights() {
        // The older survey has the ground 100 m up everywhere, the newer one 3 m above that in
        // its western half only.
        fn newer(e: f64, n: f64) -> Option<f64> {
            west_half(e, n).map(|z| z + 3.0)
        }
        let (old, old_lines) = survey(0, 2010, SURVEY, &around(everywhere, trees));
        let (new, new_lines) = survey(1, 2013, NEWER, &around(newer, |_, _| None));
        let (fetcher, index) = served(&[(old, old_lines, SURVEY), (new, new_lines, NEWER)]);
        let backend = terrain_with(index);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let bbox = area(BELFAST, 200.0);
        let mut notes = Vec::new();
        Run {
            backend: &backend,
            mode: FetchMode::Online,
            skip_surface: false,
        }
        .fetch(&fetcher, &mut project, &bbox, &mut notes)
        .unwrap();
        let raster = stored(&project);
        let surface = read(&project.dir.join(SURFACE_RELPATH));
        let (mut new_pixels, mut old_pixels) = (0, 0);
        for y in (0..raster.grid.height).step_by(7) {
            for x in (0..raster.grid.width).step_by(7) {
                let at = irish(&raster.grid, x, y);
                let ground = lidar(at.easting, at.northing);
                let z = f64::from(raster.get(x, y));
                if at.easting < to_irish_grid(BELFAST).easting + 40.0 {
                    assert!((z - ground - 3.0).abs() < 0.05, "{x} {y}: {z}");
                    new_pixels += 1;
                } else if at.easting > to_irish_grid(BELFAST).easting + 60.0 {
                    assert!((z - ground).abs() < 0.05, "{x} {y}: {z}");
                    old_pixels += 1;
                }
                // The surface of the old survey, the only one with a surface.
                assert!(
                    (f64::from(surface.get(x, y)) - ground - 7.0).abs() < 0.05,
                    "{x} {y}"
                );
            }
        }
        assert!(new_pixels > 100 && old_pixels > 100);
        assert_eq!(notes.len(), 2, "{notes:?}");
    }

    #[test]
    fn without_a_surface_tile_the_stored_surface_goes() {
        let sheets: Vec<Sheet> = around(everywhere, trees)
            .into_iter()
            .filter(|s| !s.surface)
            .collect();
        let (bytes, lines) = survey(0, 2010, SURVEY, &sheets);
        let (fetcher, index) = served(&[(bytes, lines, SURVEY)]);
        let backend = terrain_with(index);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let file = project.dir.join(SURFACE_RELPATH);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"old").unwrap();
        fs::write(file.with_extension("tfw"), b"old").unwrap();
        project.surface = Some(WcsRecord {
            source: Some(SURFACE.into()),
            fetched: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            bbox: [0.0; 4],
            date: None,
        });
        let mut notes = Vec::new();
        Run {
            backend: &backend,
            mode: FetchMode::Online,
            skip_surface: false,
        }
        .fetch(&fetcher, &mut project, &area(BELFAST, 200.0), &mut notes)
        .unwrap();
        assert!(project.surface.is_none());
        assert!(!file.exists() && !file.with_extension("tfw").exists());
        assert_eq!(ids(&notes), ["progress-model-read"]);
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(LIDAR)
        );
    }

    #[test]
    fn a_surface_that_fails_costs_a_warning_and_skip_surface_keeps_the_stored_one() {
        let (bytes, lines) = survey(0, 2010, SURVEY, &around(everywhere, trees));
        // The index names surface members the server does not have: the ZIP is cut short.
        let (fetcher, index) = served(&[(bytes, lines, SURVEY)]);
        let backend = terrain_with(index);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let bbox = area(BELFAST, 200.0);
        let mut notes = Vec::new();
        let run = Run {
            backend: &backend,
            mode: FetchMode::Online,
            skip_surface: false,
        };
        run.fetch(&fetcher, &mut project, &bbox, &mut notes)
            .unwrap();
        let surface = fs::read(project.dir.join(SURFACE_RELPATH)).unwrap();
        // Skipped, the stored surface stays.
        let mut skipped = Vec::new();
        let before = fetcher.asked.borrow().len();
        Run {
            skip_surface: true,
            ..run
        }
        .fetch(&fetcher, &mut project, &bbox, &mut skipped)
        .unwrap();
        assert_eq!(
            ids(&skipped),
            ["progress-model-read", "progress-surface-kept"]
        );
        assert_eq!(fetcher.asked.borrow().len(), before);
        // A surface tile that cannot be read: the terrain is stored, the surface kept.
        let cache = project.dir.join("cache").join(CACHE).join("lidar");
        for entry in fs::read_dir(cache.join("lagan_15_03_2010"))
            .unwrap()
            .flatten()
        {
            if entry.file_name().to_string_lossy().ends_with("-S.asc") {
                fs::remove_file(entry.path()).unwrap();
            }
        }
        fetcher
            .inner
            .responses
            .borrow_mut()
            .get_mut(SURVEY)
            .unwrap()
            .truncate(1000);
        let mut failed = Vec::new();
        run.fetch(&fetcher, &mut project, &bbox, &mut failed)
            .unwrap();
        assert_eq!(
            ids(&failed),
            [
                "progress-model-read",
                "progress-model-read",
                "warning-model-unavailable-kept"
            ]
        );
        assert_eq!(
            fs::read(project.dir.join(SURFACE_RELPATH)).unwrap(),
            surface
        );
        assert!(project.surface.is_some());
    }

    #[test]
    fn a_terrain_tile_that_cannot_be_read_fails_the_fetch() {
        let (bytes, lines) = survey(0, 2010, SURVEY, &around(everywhere, trees));
        let (fetcher, index) = served(&[(bytes[..1000].to_vec(), lines, SURVEY)]);
        let backend = terrain_with(index);
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path());
        let mut notes = Vec::new();
        let result = Run {
            backend: &backend,
            mode: FetchMode::Online,
            skip_surface: false,
        }
        .fetch(&fetcher, &mut project, &area(BELFAST, 200.0), &mut notes);
        assert!(result.is_err());
        assert!(project.terrain.is_none() && project.saved == 0);
    }

    #[test]
    fn the_pixel_positions_between_the_nodes_are_exact_to_a_millimetre() {
        let bbox = area(BELFAST, 300.0);
        let grid = GridSpec::covering(&bbox, 1.0);
        let positions = Positions::new(Crs::Utm30, grid);
        for (x, y) in [
            (0, 0),
            (15, 0),
            (16, 0),
            (17, 3),
            (599, 599),
            (300, 7),
            (5, 598),
            (233, 411),
        ] {
            let exact = irish(&grid, x, y);
            let at = positions.at(x, y).unwrap();
            assert!(
                (at.easting - exact.easting).abs() < 1e-3
                    && (at.northing - exact.northing).abs() < 1e-3,
                "{x} {y}: {at:?} against {exact:?}"
            );
        }
        // One node every 16 pixels and one beyond the last pixel, in both directions.
        assert_eq!((positions.columns, positions.nodes.len()), (39, 39 * 39));
        let small = Positions::new(
            Crs::Utm30,
            GridSpec {
                width: 16,
                height: 33,
                ..grid
            },
        );
        assert_eq!((small.columns, small.nodes.len()), (2, 2 * 4));
        // A grid of one pixel has a node beyond it.
        let one = GridSpec {
            width: 1,
            height: 1,
            ..grid
        };
        let exact = irish(&one, 0, 0);
        let at = Positions::new(Crs::Utm30, one).at(0, 0).unwrap();
        assert!((at.easting - exact.easting).abs() < 1e-6);
    }

    #[test]
    fn paint_fills_only_the_empty_pixels_from_the_first_source_that_has_a_height() {
        let grid = GridSpec {
            west: 0.0,
            north: 3.0,
            pixel_size: 1.0,
            width: 3,
            height: 3,
        };
        let positions = Positions {
            grid,
            nodes: vec![
                Some(ProjectedPoint {
                    easting: 0.5,
                    northing: 2.5,
                }),
                Some(ProjectedPoint {
                    easting: 16.5,
                    northing: 2.5,
                }),
                Some(ProjectedPoint {
                    easting: 0.5,
                    northing: -13.5,
                }),
                None,
            ],
            columns: 2,
        };
        let mut first = Raster::filled(grid, 1.0f32);
        first.set(1, 1, f32::NAN);
        let second = Raster::filled(grid, 2.0f32);
        let mut raster = Raster::filled(grid, f32::NAN);
        raster.set(0, 0, 9.0);
        // Every pixel lies between the first two nodes of each direction.
        let positions = Positions {
            nodes: vec![
                positions.nodes[0],
                positions.nodes[1],
                positions.nodes[2],
                positions.nodes[2],
            ],
            ..positions
        };
        let filled = paint(&mut raster, &positions, &[first, second]);
        assert_eq!(filled, 8);
        assert_eq!(raster.get(0, 0), 9.0);
        assert_eq!(raster.get(2, 0), 1.0);
        assert_eq!(raster.get(1, 1), 2.0);
        let missing = Positions {
            nodes: vec![None; 4],
            ..positions
        };
        let mut empty = Raster::filled(grid, f32::NAN);
        assert_eq!(paint(&mut empty, &missing, &[Raster::filled(grid, 1.0)]), 0);
        assert!(empty.data.iter().all(|z| z.is_nan()));
    }

    #[test]
    fn the_estimate_names_the_dtm_and_the_tiles_under_the_map_by_survey() {
        let (old, old_lines) = survey(0, 2010, SURVEY, &around(everywhere, trees));
        let (new, new_lines) = survey(1, 2013, NEWER, &around(everywhere, |_, _| None)[..2]);
        let (_, index) = served(&[(old, old_lines, SURVEY), (new, new_lines, NEWER)]);
        let backend = terrain_with(index);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let env = EstimateEnv { cache: &cache };
        let utm = area(BELFAST, 200.0);
        let centre = Crs::Utm33.forward(BELFAST);
        let area = EstimateArea {
            bbox_25833: BoundingBox {
                min_e: centre.easting - 200.0,
                min_n: centre.northing - 200.0,
                max_e: centre.easting + 200.0,
                max_n: centre.northing + 200.0,
            },
            map_bbox: utm,
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        };
        let items = backend.estimate(&area, &env);
        let what: Vec<&str> = items.iter().map(|i| i.what.as_str()).collect();
        // The gardens lie in square E of the nine; the map of 400 m may reach into others.
        assert_eq!(what[0], LABEL);
        assert_eq!(items[0].megabytes, ARCHIVE_MEGABYTES);
        assert!(
            what[1].starts_with(&format!("{LIDAR} 2010 (lagan_15_03_2010): ")),
            "{what:?}"
        );
        assert!(what[1].contains('E'), "{what:?}");
        assert!(
            what.iter()
                .any(|w| w.starts_with(&format!("{SURFACE} 2010 (lagan_15_03_2010): ")))
        );
        let index = &backend.index;
        let names = |survey: usize| {
            index
                .tiles
                .iter()
                .filter(|t| t.survey == survey && t.kind == Kind::Terrain)
                .collect::<Vec<_>>()
        };
        let touched: Vec<_> = index.touching(
            &irish_bounds(Crs::Utm30, &utm).unwrap().buffered(2.0),
            Kind::Terrain,
        );
        let old_touched: Vec<_> = touched.iter().filter(|t| t.survey == 0).collect();
        let bytes: u64 = old_touched.iter().map(|t| t.packed).sum();
        assert_eq!(items[1].megabytes, bytes as f64 / 1e6);
        assert_eq!(
            (items[1].part, items[1].store),
            (Part::Terrain, Store::Cache)
        );
        assert!(!items[1].cached);
        assert_eq!(names(0).len(), 9);
        // The newer survey holds square A only, west of the map: not named.
        assert!(!what.iter().any(|w| w.contains("east-belfast")), "{what:?}");
        let surface = items.iter().find(|i| i.what.starts_with(SURFACE)).unwrap();
        assert_eq!(surface.part, Part::Surface);
        // Cached tiles are cached, the 50 m grid by its length.
        let dir = cache.provider_dir(CACHE);
        for tile in old_touched {
            let file = tile.cache_file(&dir, &index.surveys[0]);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"x").unwrap();
        }
        fs::write(
            dir.join(GRID),
            vec![0u8; AROUND_BELFAST.file_bytes() as usize],
        )
        .unwrap();
        let items = backend.estimate(&area, &env);
        assert!(items[0].cached && items[1].cached);
        fs::write(dir.join(GRID), b"short").unwrap();
        assert!(!backend.estimate(&area, &env)[0].cached);
    }

    #[test]
    fn an_estimate_far_from_any_lidar_names_the_dtm_alone() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let env = EstimateEnv { cache: &cache };
        let bbox = area(BELFAST, 500.0);
        let area = EstimateArea {
            bbox_25833: bbox,
            map_bbox: bbox,
            today: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
        };
        let items = terrain().estimate(&area, &env);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].what, LABEL);
        assert_eq!(
            (items[0].part, items[0].store),
            (Part::Terrain, Store::Cache)
        );
        assert!(!items[0].cached);
    }

    #[test]
    fn each_terrain_has_its_credits() {
        assert_eq!(credits(LABEL), [CREDIT]);
        assert_eq!(credits(LIDAR), [LIDAR_CREDIT]);
        assert_eq!(credits(MIXED), [LIDAR_CREDIT, CREDIT]);
        assert!(credits("OS Terrain 50").is_empty());
    }

    #[test]
    fn the_derive_reads_the_stored_terrain_and_surface_and_no_orthophoto() {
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
        assert!(matches!(inputs.dsm, Some(Ok(HeightInput::Stored))));
        assert!(matches!(inputs.orthophoto, Ok(OrthophotoInput::Absent)));
        assert!(inputs.ndsm.is_empty() && inputs.outdated.is_empty());
    }
}
