// SPDX-License-Identifier: AGPL-3.0-or-later

//! British bare-earth terrain, read in the National Grid and warped into the map's UTM zone.

use freemapper_adapter_api::geometry::RegionBox;
use std::{fs, io::Cursor, path::Path};

use freemapper_adapter_api::cache::STALE_PART_AGE;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv, per_km2_item};
use freemapper_adapter_api::fetch::{
    FetchMode, Fetcher, download_with_retries, get_limited_with_retries,
};
use freemapper_adapter_api::fs::fresh_part_name;
use freemapper_adapter_api::note;
use freemapper_adapter_api::note::{Arg, Note, model};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, OrthophotoInput, ProviderInfo, RasterArea, RasterBackend,
    RasterKind, StoredRasters,
};
use freemapper_adapter_api::records::{
    AdapterId, EstimateItem, Part, Store, WcsRecord, stored_bbox,
};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::{require_stored, write_float_raster};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{uncovered_permille, warn_uncovered};
use freemapper_sources::tiff_range::{read_blocks, read_layout};
use freemapper_sources::warp::{Resample, sample};
use geo::{Contains, Intersects};
use geo_types::{MultiPolygon, Point, Rect};
use tiff::{
    decoder::{Decoder, DecodingResult},
    tags::Tag,
};

use crate::ostn15::Ostn15;
use crate::terrain50::{self, Terrain50};

const COVERAGE: &str = "13787b9a-26a4-4775-8523-806d13af58fc__Lidar_Composite_Elevation_DTM_1m";
const CACHE: &str = "greatbritain";
const ARCHIVE: &str = "terrain50.zip";
const SHIFT_GRID: &str = "ostn15.tif";
const TERRAIN_PATH: &str = "data/dgm1.tif";
const COARSE: &str = "OS Terrain 50";
/// Between the two models of a mixed terrain.
const AND: &str = " and ";
const ENGLISH: &str = "Environment Agency LiDAR DTM 1 m";
const WELSH: &str = "Welsh Government LiDAR DTM 1 m";
const SCOTTISH: &str = "Scottish Public Sector LiDAR DTM";
/// What a project fetched before the phases were read names its Scottish terrain.
const SCOTTISH_NATIONAL: &str = "Scottish Land LiDAR DTM 0.5 m";

#[derive(serde::Deserialize)]
pub(crate) struct TerrainSources {
    pub england_wcs: String,
    pub wales_cog: String,
    /// The Scottish surveys, the newest first: a cell takes the first that has a height.
    pub scotland: Vec<Survey>,
    pub terrain50: String,
    pub ostn15: String,
}

/// One Scottish LiDAR survey of the remote sensing portal.
#[derive(serde::Deserialize)]
pub(crate) struct Survey {
    /// The address of a tile, with `{tile}` for its name.
    pub url: String,
    pub tile: Tiling,
    /// Cell size of its files, in metres.
    pub pixel: f64,
}

/// How a survey cuts its files and names them after the national grid.
#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tiling {
    /// `NT2573`.
    Kilometre,
    /// `NT27NE`: a quarter of a 10 km square.
    Quadrant,
    /// `NT27`.
    Ten,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    England,
    Wales,
    Scotland,
}

impl Source {
    fn label(self) -> &'static str {
        match self {
            Self::England => ENGLISH,
            Self::Wales => WELSH,
            Self::Scotland => SCOTTISH,
        }
    }

    fn pixel(self) -> f64 {
        match self {
            Self::Scotland => 0.5,
            Self::England | Self::Wales => 1.0,
        }
    }

    /// How many surveys it has to be asked for, one after the other.
    fn surveys(self, sources: &TerrainSources) -> usize {
        match self {
            Self::Scotland => sources.scotland.len(),
            Self::England | Self::Wales => 1,
        }
    }

    fn read(
        self,
        survey: usize,
        sources: &TerrainSources,
        fetcher: &dyn Fetcher,
        bounds: &BoundingBox,
        dir: &Path,
    ) -> Result<Raster<f32>, FetchError> {
        match self {
            Self::England => english_window(fetcher, &sources.england_wcs, bounds, dir),
            Self::Wales => cog_window(fetcher, [sources.wales_cog.clone()], bounds, self.pixel()),
            Self::Scotland => {
                let survey = &sources.scotland[survey];
                cog_window(
                    fetcher,
                    scottish_tiles(survey, bounds),
                    bounds,
                    survey.pixel,
                )
            }
        }
    }
}

pub(crate) struct BritishTerrain {
    provider: ProviderInfo,
    sources: TerrainSources,
    england: MultiPolygon<f64>,
    wales: MultiPolygon<f64>,
    scotland: MultiPolygon<f64>,
}

impl BritishTerrain {
    pub(crate) fn new(
        id: &'static str,
        sources: TerrainSources,
        england: MultiPolygon<f64>,
        wales: MultiPolygon<f64>,
        scotland: MultiPolygon<f64>,
    ) -> Self {
        Self {
            provider: ProviderInfo {
                id: AdapterId::built_in(id),
                cache_dir: Some(CACHE.into()),
                terrain_source: "British terrain model".into(),
                kind: RasterKind::PerArea,
            },
            sources,
            england,
            wales,
            scotland,
        }
    }

    /// The nation of the centre of the area: its model names the estimate and the cell size.
    fn source(&self, bbox: &RegionBox) -> Source {
        let centre = Point::new(
            (bbox.get().min_e + bbox.get().max_e) / 2.0,
            (bbox.get().min_n + bbox.get().max_n) / 2.0,
        );
        if self.england.contains(&centre) {
            Source::England
        } else if self.wales.contains(&centre) {
            Source::Wales
        } else {
            Source::Scotland
        }
    }

    /// The nations whose LiDAR the area is read from: that of its centre first, then every
    /// other the area touches. A map across a border has 1 m heights on both sides, each from
    /// its own nation; the 50 m model fills only what none of them has.
    fn sources(&self, bbox: &RegionBox) -> Vec<Source> {
        let first = self.source(bbox);
        let area = Rect::new(
            (bbox.get().min_e, bbox.get().min_n),
            (bbox.get().max_e, bbox.get().max_n),
        );
        let mut sources = vec![first];
        for (source, land) in [
            (Source::England, &self.england),
            (Source::Wales, &self.wales),
            (Source::Scotland, &self.scotland),
        ] {
            if source != first && land.intersects(&area) {
                sources.push(source);
            }
        }
        sources
    }

    /// Reads the surveys of `source` one after the other and hands each to `fill`, until `fill`
    /// says the raster is full.
    fn read_lidar(
        &self,
        source: Source,
        fetcher: &dyn Fetcher,
        bounds: &BoundingBox,
        cache: &Path,
        fill: &mut dyn FnMut(&Raster<f32>) -> bool,
    ) -> Result<(), FetchError> {
        for survey in 0..source.surveys(&self.sources) {
            let native = source.read(survey, &self.sources, fetcher, bounds, cache)?;
            if fill(&native) {
                break;
            }
        }
        Ok(())
    }
}

impl RasterBackend for BritishTerrain {
    fn provider(&self) -> &ProviderInfo {
        &self.provider
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let dir = env.cache.provider_dir(CACHE);
        let source = self.source(&area.region_bbox);
        vec![
            EstimateItem {
                what: "OSTN15 transformation grid".into(),
                megabytes: 3.1,
                cached: dir.join(SHIFT_GRID).is_file(),
                part: Part::Terrain,
                store: Store::Cache,
            },
            per_km2_item(
                &area.map_bbox,
                source.label(),
                4.0 / source.pixel().powi(2),
                Part::Terrain,
            ),
        ]
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let dir = project.dir().to_path_buf();
        let out = dir.join(TERRAIN_PATH);
        if env.mode == FetchMode::Offline {
            let records = project.records();
            if !records.terrain.as_ref().is_some_and(|r| r.covers(bbox)) {
                return Err(AdapterError::TerrainNotFetched);
            }
            return Ok(require_stored(&out, bbox, "British terrain model")?);
        }
        let nations = self.sources(&project.region_bbox());
        let fetcher = env.fetcher;
        let cache = env.cache.provider_dir(CACHE);
        freemapper_fs::remove_stale_cache_parts(&cache, STALE_PART_AGE);
        let shift = cached(
            fetcher,
            &cache.join(SHIFT_GRID),
            &self.sources.ostn15,
            8_000_000,
            env.progress,
            |path| {
                let bytes = fs::read(path).map_err(|e| FetchError::Io(path.into(), e))?;
                Ostn15::decode(&bytes).map_err(|e| bad_data(&self.sources.ostn15, e))
            },
        )?;
        let crs = project.crs();
        let bounds = national_bounds(crs, bbox, &shift).ok_or_else(|| {
            bad_data(
                &self.sources.ostn15,
                "the map area is outside the OSTN15 grid",
            )
        })?;
        let empty = |pixel| Raster::filled(GridSpec::covering(bbox, pixel), f32::NAN);
        let mut raster = empty(nations[0].pixel());
        let mut lidar = 0;
        let mut labels: Vec<&str> = Vec::new();
        for (rank, source) in nations.iter().enumerate() {
            if lidar == raster.data.len() {
                break;
            }
            (env.progress)(note!("progress-model-read", model = model(source.label())));
            let before = lidar;
            let read = self.read_lidar(
                *source,
                fetcher,
                &bounds.buffered(2.0),
                &cache,
                &mut |native| {
                    lidar += fill(&mut raster, native, crs, &shift);
                    lidar == raster.data.len()
                },
            );
            if lidar > before {
                labels.push(source.label());
            }
            match read {
                Ok(()) => {}
                // The nation of the centre must answer. A neighbour that does not leaves its
                // part to the coarse model, which says so below.
                Err(error) if rank > 0 && !matches!(error, FetchError::Cancelled) => {
                    (env.progress)(note!("warning-error", error = Arg::error(error)));
                }
                Err(error) => return Err(error.into()),
            }
        }
        let mut label = labels.join(AND);
        if lidar < raster.data.len() {
            (env.progress)(note!("progress-model-read", model = model(COARSE)));
            match self.coarse(fetcher, &cache, &bounds, env.progress) {
                Ok(native) => {
                    if lidar == 0 {
                        raster = empty(native.grid.pixel_size);
                    }
                    let coarse = fill(&mut raster, &native, crs, &shift);
                    if lidar + coarse == 0 {
                        let url = &self.sources.terrain50;
                        return Err(bad_data(url, "no terrain for the map area").into());
                    }
                    if coarse > 0 {
                        label = if lidar == 0 {
                            COARSE.to_string()
                        } else {
                            format!("{label}{AND}{COARSE}")
                        };
                        // Where neither has a height, that is said below.
                        let share = coarse as f64 * 100.0 / raster.data.len() as f64;
                        (env.progress)(note!(
                            "warning-terrain-coarse-terrain-fifty-share",
                            percent = format!("{:.1}", share.max(0.1))
                        ));
                    }
                }
                Err(FetchError::Cancelled) => return Err(FetchError::Cancelled.into()),
                // The LiDAR alone still makes a map; its gap is named below.
                Err(error) if lidar > 0 => {
                    (env.progress)(note!("warning-error", error = Arg::error(error)));
                }
                Err(error) => return Err(error.into()),
            }
        }
        let label = label.as_str();
        warn_uncovered(env.progress, label, uncovered_permille(&raster));
        write_float_raster(&raster, &dir, &out, label)?;
        let records = project.records();
        *records.terrain = Some(WcsRecord {
            source: Some(label.into()),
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

impl BritishTerrain {
    /// OS Terrain 50 around `bounds`, from the national archive in the cache.
    fn coarse(
        &self,
        fetcher: &dyn Fetcher,
        cache: &Path,
        bounds: &BoundingBox,
        progress: &mut dyn FnMut(Note),
    ) -> Result<Raster<f32>, FetchError> {
        let url = self.sources.terrain50.as_str();
        cached(
            fetcher,
            &cache.join(ARCHIVE),
            url,
            250_000_000,
            progress,
            |path| {
                let file = fs::File::open(path).map_err(|e| FetchError::Io(path.into(), e))?;
                let invalid = |e: terrain50::TerrainError| bad_data(url, e.to_string());
                Terrain50::open(file)
                    .map_err(invalid)?
                    .read_window(&bounds.buffered(50.0))
                    .map_err(invalid)?
                    .ok_or_else(|| bad_data(url, "no terrain for the map area"))
            },
        )
    }
}

/// The credits of the terrain recorded as `source`, one for each model in it.
pub(crate) fn credits(source: &str) -> Vec<&'static str> {
    source.split(AND).filter_map(credit).collect()
}

fn credit(source: &str) -> Option<&'static str> {
    match source {
        ENGLISH => Some("© Environment Agency copyright and/or database right 2022"),
        WELSH => Some("Contains Welsh Government LiDAR data © Crown copyright"),
        SCOTTISH | SCOTTISH_NATIONAL => Some(
            "Crown copyright Scottish Government, SEPA and Scottish Water © Crown copyright and database right (2025)",
        ),
        COARSE => Some("Contains OS data © Crown copyright and database right 2026"),
        _ => None,
    }
}

fn bad_data(url: &str, message: impl Into<String>) -> FetchError {
    FetchError::Http {
        url: url.into(),
        message: message.into(),
    }
}

fn cached<T>(
    fetcher: &dyn Fetcher,
    path: &Path,
    url: &str,
    limit: u64,
    progress: &mut dyn FnMut(Note),
    read: impl Fn(&Path) -> Result<T, FetchError>,
) -> Result<T, FetchError> {
    if path
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= limit)
    {
        return read(path);
    }
    let dir = path.parent().expect("cache file has a folder");
    fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.into(), e))?;
    let part = fresh_part_name(path);
    let result = (|| {
        download_with_retries(fetcher, url, &part, limit, progress)?;
        let value = read(&part)?;
        freemapper_fs::rename_cache_file(&part, path).map_err(|(p, e)| FetchError::Io(p, e))?;
        Ok(value)
    })();
    let _ = fs::remove_file(part);
    result
}

fn national_bounds(crs: Crs, bbox: &BoundingBox, shift: &Ostn15) -> Option<BoundingBox> {
    let mut bounds = BoundingBox {
        min_e: f64::INFINITY,
        min_n: f64::INFINITY,
        max_e: f64::NEG_INFINITY,
        max_n: f64::NEG_INFINITY,
    };
    for easting in [bbox.min_e, (bbox.min_e + bbox.max_e) / 2.0, bbox.max_e] {
        for northing in [bbox.min_n, (bbox.min_n + bbox.max_n) / 2.0, bbox.max_n] {
            let at = shift.to_national_grid(crs.inverse(ProjectedPoint { easting, northing })?)?;
            bounds.min_e = bounds.min_e.min(at.easting);
            bounds.max_e = bounds.max_e.max(at.easting);
            bounds.min_n = bounds.min_n.min(at.northing);
            bounds.max_n = bounds.max_n.max(at.northing);
        }
    }
    Some(bounds)
}

/// Fills the pixels of `raster` (in `crs`) that have no height yet from `native` (in the National
/// Grid) and returns how many got one.
fn fill(raster: &mut Raster<f32>, native: &Raster<f32>, crs: Crs, shift: &Ostn15) -> usize {
    let grid = raster.grid;
    let mut filled = 0;
    for y in 0..grid.height {
        for x in 0..grid.width {
            if raster.get(x, y).is_finite() {
                continue;
            }
            let at = ProjectedPoint {
                easting: grid.west + (f64::from(x) + 0.5) * grid.pixel_size,
                northing: grid.north - (f64::from(y) + 0.5) * grid.pixel_size,
            };
            if let Some(native_at) = crs.inverse(at).and_then(|at| shift.to_national_grid(at))
                && let Some(z) = sample(
                    native,
                    native_at.easting,
                    native_at.northing,
                    Resample::Bilinear,
                )
            {
                raster.set(x, y, z);
                filled += 1;
            }
        }
    }
    filled
}

fn english_window(
    fetcher: &dyn Fetcher,
    endpoint: &str,
    bounds: &BoundingBox,
    dir: &Path,
) -> Result<Raster<f32>, FetchError> {
    let bounds = bounds.snapped_outward(1.0);
    let url = format!(
        "{endpoint}?service=WCS&version=2.0.1&request=GetCoverage&coverageId={COVERAGE}&format=image%2Ftiff&subset=E%28{},{}%29&subset=N%28{},{}%29",
        bounds.min_e, bounds.max_e, bounds.min_n, bounds.max_n
    );
    let bytes = get_limited_with_retries(
        fetcher,
        &url,
        &fresh_part_name(&dir.join("england.tif")),
        100_000_000,
        |b| Ok(b.to_vec()),
    )?;
    let invalid = |e: tiff::TiffError| bad_data(endpoint, e.to_string());
    let mut image = Decoder::new(Cursor::new(&bytes)).map_err(invalid)?;
    let (width, height) = image.dimensions().map_err(invalid)?;
    let matrix = image
        .get_tag_f64_vec(Tag::ModelTransformationTag)
        .map_err(invalid)?;
    let keys = image
        .get_tag_u16_vec(Tag::GeoKeyDirectoryTag)
        .map_err(invalid)?;
    let [1.0, 0.0, _, west, 0.0, -1.0, _, north, ..] = matrix.as_slice() else {
        return Err(bad_data(
            endpoint,
            "expected a north-up raster with 1 m pixels",
        ));
    };
    if !west.is_finite()
        || !north.is_finite()
        || !keys
            .get(4..)
            .is_some_and(|keys| keys.as_chunks::<4>().0.contains(&[3072, 0, 1, 27700]))
    {
        return Err(bad_data(endpoint, "expected an EPSG:27700 coverage"));
    }
    let DecodingResult::F32(mut data) = image.read_image().map_err(invalid)? else {
        return Err(bad_data(endpoint, "expected a Float32 raster"));
    };
    if data.len() as u64 != u64::from(width) * u64::from(height) {
        return Err(bad_data(endpoint, "expected one elevation per cell"));
    }
    for z in &mut data {
        if *z < -1000.0 || !z.is_finite() {
            *z = f32::NAN;
        }
    }
    Ok(Raster {
        grid: GridSpec {
            west: *west,
            north: *north,
            pixel_size: 1.0,
            width,
            height,
        },
        data,
    })
}

/// The addresses of the tiles of `survey` under `bounds`.
fn scottish_tiles(survey: &Survey, bounds: &BoundingBox) -> Vec<String> {
    let side = match survey.tile {
        Tiling::Kilometre => 1000,
        Tiling::Quadrant => 5000,
        Tiling::Ten => 10_000,
    };
    let indexes = |min: f64, max: f64| {
        (min / f64::from(side)).floor() as u32..(max / f64::from(side)).ceil() as u32
    };
    let mut urls = Vec::new();
    for north in indexes(bounds.min_n, bounds.max_n) {
        for east in indexes(bounds.min_e, bounds.max_e) {
            if let Some(tile) = scottish_name(survey.tile, east * side, north * side) {
                urls.push(survey.url.replace("{tile}", &tile));
            }
        }
    }
    urls
}

/// The name of the tile whose south-west corner is `east`, `north` in metres of the national grid.
fn scottish_name(tiling: Tiling, east: u32, north: u32) -> Option<String> {
    let name = terrain50::kilometre_name(east, north)?.to_ascii_uppercase();
    // Two letters, then the two digits of the easting and the two of the northing.
    let ten = format!("{}{}{}", &name[..2], &name[2..3], &name[4..5]);
    Some(match tiling {
        Tiling::Kilometre => name,
        Tiling::Ten => ten,
        Tiling::Quadrant => {
            let ns = if north % 10_000 < 5000 { 'S' } else { 'N' };
            let ew = if east % 10_000 < 5000 { 'W' } else { 'E' };
            format!("{ten}{ns}{ew}")
        }
    })
}

/// How far the cells of a file may be off the stated size: the files of phase 1 state 0.999994 m.
/// 2^-13 m, exact as a number.
const PIXEL_TOLERANCE: f64 = 0.000_122_070_312_5;

/// How far a corner may be off the cell grid and still belong on it: phase 1 is some millimetres off.
/// 2^-6 m, exact as a number.
const CORNER_TOLERANCE: f64 = 0.015_625;

/// `v` on the grid of `pixel` cells where it is close to it, else as it is.
fn snapped(v: f64, pixel: f64) -> f64 {
    let on_grid = (v / pixel).round() * pixel;
    if (on_grid - v).abs() < CORNER_TOLERANCE {
        on_grid
    } else {
        v
    }
}

fn cog_window(
    fetcher: &dyn Fetcher,
    urls: impl IntoIterator<Item = String>,
    bounds: &BoundingBox,
    pixel: f64,
) -> Result<Raster<f32>, FetchError> {
    let mut window = Raster::filled(GridSpec::covering(bounds, pixel), f32::NAN);
    for url in urls {
        let layout = match read_layout(fetcher, &url) {
            Ok(Ok(layout)) => layout,
            Ok(Err(message)) => return Err(bad_data(&url, message)),
            Err(FetchError::NotFound(_)) => continue,
            Err(error) => return Err(error),
        };
        let sheet = layout.grid();
        if (sheet.pixel_size - pixel).abs() > PIXEL_TOLERANCE {
            return Err(bad_data(&url, format!("expected {pixel} m cells")));
        }
        let indices = layout.blocks_under(bounds);
        let across = layout.blocks_across();
        for (index, values) in read_blocks(fetcher, &url, &layout, &indices)? {
            let x = index as u32 % across * layout.block_width;
            let y = index as u32 / across * layout.block_height;
            let block = GridSpec {
                west: snapped(sheet.west, pixel) + f64::from(x) * pixel,
                north: snapped(sheet.north, pixel) - f64::from(y) * pixel,
                pixel_size: pixel,
                width: layout.block_width.min(sheet.width - x),
                height: layout.block_height.min(sheet.height - y),
            };
            window
                .paste_with(&block, |x, y| values[(y * layout.block_width + x) as usize])
                .map_err(|e| bad_data(&url, e.to_string()))?;
        }
    }
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ostn15::testing::Spec;
    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::project::RasterRecords;
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WmsRecord};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::LatLon;
    use freemapper_sources::testing::tiled_float_tiff_with;
    use geo_types::polygon;
    use std::io::Write;
    use std::path::PathBuf;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    const HOST: &str = "https://gb.example";

    fn sources() -> TerrainSources {
        TerrainSources {
            england_wcs: format!("{HOST}/wcs"),
            wales_cog: format!("{HOST}/wales.tif"),
            scotland: vec![
                Survey {
                    url: format!("{HOST}/scotland/{{tile}}.tif"),
                    tile: Tiling::Kilometre,
                    pixel: 0.5,
                },
                Survey {
                    url: format!("{HOST}/phase/{{tile}}.tif"),
                    tile: Tiling::Ten,
                    pixel: 1.0,
                },
            ],
            terrain50: format!("{HOST}/terrain50.zip"),
            ostn15: format!("{HOST}/ostn15.tif"),
        }
    }

    /// England is the box 100–200 east, Wales 300–400, Scotland 500–600, in the abstract
    /// coordinates of the borders.
    fn rectangle(min_e: f64, max_e: f64) -> MultiPolygon<f64> {
        MultiPolygon::new(vec![polygon![
            (x: min_e, y: 0.0),
            (x: max_e, y: 0.0),
            (x: max_e, y: 100.0),
            (x: min_e, y: 100.0),
        ]])
    }

    fn terrain() -> BritishTerrain {
        BritishTerrain::new(
            "greatbritain",
            sources(),
            rectangle(100.0, 200.0),
            rectangle(300.0, 400.0),
            rectangle(500.0, 600.0),
        )
    }

    fn region(min_e: f64, max_e: f64) -> BoundingBox {
        BoundingBox {
            min_e,
            min_n: 10.0,
            max_e,
            max_n: 90.0,
        }
    }

    #[test]
    fn every_nation_the_area_touches_is_asked_the_one_of_the_centre_first() {
        let terrain = terrain();
        assert_eq!(
            terrain.sources(&RegionBox::in_region_crs(region(120.0, 180.0))),
            [Source::England]
        );
        assert_eq!(
            terrain.sources(&RegionBox::in_region_crs(region(220.0, 420.0))),
            [Source::Wales]
        );
        assert_eq!(
            terrain.sources(&RegionBox::in_region_crs(region(60.0, 310.0))),
            [Source::England, Source::Wales]
        );
        assert_eq!(
            terrain.sources(&RegionBox::in_region_crs(region(150.0, 550.0))),
            [Source::Wales, Source::England, Source::Scotland]
        );
        // An area that touches Scotland and is centred between the nations.
        assert_eq!(
            terrain.sources(&RegionBox::in_region_crs(region(390.0, 510.0))),
            [Source::Scotland, Source::Wales]
        );
        // Off every nation the Scottish surveys are asked, as before.
        assert_eq!(
            terrain.sources(&RegionBox::in_region_crs(region(210.0, 290.0))),
            [Source::Scotland]
        );
    }

    #[test]
    fn the_country_of_the_centre_of_the_area_names_the_source() {
        let terrain = terrain();
        assert!(matches!(
            terrain.source(&RegionBox::in_region_crs(region(120.0, 180.0))),
            Source::England
        ));
        assert!(matches!(
            terrain.source(&RegionBox::in_region_crs(region(320.0, 380.0))),
            Source::Wales
        ));
        assert!(matches!(
            terrain.source(&RegionBox::in_region_crs(region(520.0, 580.0))),
            Source::Scotland
        ));
        // Only the centre counts: an area that reaches into Wales but is centred in England.
        assert!(matches!(
            terrain.source(&RegionBox::in_region_crs(region(110.0, 280.0))),
            Source::England
        ));
        // The northing counts as well.
        let high = BoundingBox {
            min_e: 120.0,
            min_n: 120.0,
            max_e: 180.0,
            max_n: 180.0,
        };
        assert!(matches!(
            terrain.source(&RegionBox::in_region_crs(high)),
            Source::Scotland
        ));
        let low = BoundingBox {
            min_e: 120.0,
            min_n: -100.0,
            max_e: 180.0,
            max_n: 160.0,
        };
        assert!(matches!(
            terrain.source(&RegionBox::in_region_crs(low)),
            Source::England
        ));
    }

    #[test]
    fn each_source_has_its_label_and_pixel() {
        assert_eq!(Source::England.label(), ENGLISH);
        assert_eq!(Source::Wales.label(), WELSH);
        assert_eq!(Source::Scotland.label(), SCOTTISH);
        assert_eq!(Source::England.pixel(), 1.0);
        assert_eq!(Source::Wales.pixel(), 1.0);
        assert_eq!(Source::Scotland.pixel(), 0.5);
    }

    #[test]
    fn the_credit_of_every_source_is_known_and_others_have_none() {
        for label in [ENGLISH, WELSH, SCOTTISH, COARSE] {
            assert_eq!(credits(label).len(), 1, "{label}");
        }
        assert!(credits("Somewhere else").is_empty());
        assert!(credits("").is_empty());
        assert!(credits(ENGLISH)[0].contains("Environment Agency"));
        assert!(credits(WELSH)[0].contains("Welsh Government"));
        assert!(credits(SCOTTISH)[0].contains("Scottish"));
        assert!(credits(COARSE)[0].contains("OS data"));
    }

    #[test]
    fn the_estimate_names_the_shift_grid_and_the_terrain_by_the_size_of_the_area() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let env = EstimateEnv { cache: &cache };
        let area = |region_bbox: RegionBox| EstimateArea {
            region_bbox,
            map_bbox: BoundingBox {
                min_e: 0.0,
                min_n: 0.0,
                max_e: 2000.0,
                max_n: 1000.0,
            },
            today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
        };
        let terrain = terrain();
        let items = terrain.estimate(&area(RegionBox::in_region_crs(region(120.0, 180.0))), &env);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].what, "OSTN15 transformation grid");
        assert_eq!(items[0].megabytes, 3.1);
        assert!(!items[0].cached);
        assert_eq!(
            (items[0].part, items[0].store),
            (Part::Terrain, Store::Cache)
        );
        // 2 km² at 4 MB per km² for a 1 m model.
        assert_eq!(items[1].what, ENGLISH);
        assert_eq!(items[1].megabytes, 8.0);
        assert_eq!(
            (items[1].part, items[1].store),
            (Part::Terrain, Store::Project)
        );
        assert_eq!(
            terrain.estimate(&area(RegionBox::in_region_crs(region(320.0, 380.0))), &env)[1]
                .megabytes,
            8.0
        );
        // A 0.5 m model has four times the cells.
        let scotland =
            terrain.estimate(&area(RegionBox::in_region_crs(region(520.0, 580.0))), &env);
        assert_eq!(scotland[1].what, SCOTTISH);
        assert_eq!(scotland[1].megabytes, 32.0);
        // The grid counts as cached once its file is there.
        let folder = cache.provider_dir(CACHE);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(SHIFT_GRID), b"x").unwrap();
        assert!(
            terrain.estimate(&area(RegionBox::in_region_crs(region(120.0, 180.0))), &env)[0].cached
        );
    }

    fn zip(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in members {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn ascii_tile(west: u32, south: u32, height: &str) -> Vec<u8> {
        format!(
            "ncols 200\nnrows 200\nxllcorner {west}\nyllcorner {south}\ncellsize 50\nnodata_value -9999\n{}",
            format!("{height} ").repeat(40_000)
        )
        .into_bytes()
    }

    /// A GeoTIFF in EPSG:27700 as the Environment Agency sends it.
    fn england_tiff(grid: &GridSpec, values: &[f32], matrix: [f64; 16], keys: &[u16]) -> Vec<u8> {
        let mut tiff = Cursor::new(Vec::new());
        {
            let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff).unwrap();
            let mut image = encoder
                .new_image::<tiff::encoder::colortype::Gray32Float>(grid.width, grid.height)
                .unwrap();
            image
                .encoder()
                .write_tag(Tag::ModelTransformationTag, &matrix[..])
                .unwrap();
            image
                .encoder()
                .write_tag(Tag::GeoKeyDirectoryTag, keys)
                .unwrap();
            image.write_data(values).unwrap();
        }
        tiff.into_inner()
    }

    const KEYS: [u16; 8] = [1, 1, 0, 1, 3072, 0, 1, 27700];

    fn matrix(west: f64, north: f64) -> [f64; 16] {
        [
            1.0, 0.0, 0.0, west, 0.0, -1.0, 0.0, north, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]
    }

    fn sheet(west: f64, north: f64, size: u32) -> GridSpec {
        GridSpec {
            west,
            north,
            pixel_size: 1.0,
            width: size,
            height: size,
        }
    }

    fn served_window(
        west: f64,
        north: f64,
        size: u32,
        matrix: [f64; 16],
        keys: &[u16],
    ) -> MapFetcher {
        let values = vec![5.0_f32; (size * size) as usize];
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{HOST}/wcs"),
            england_tiff(&sheet(west, north, size), &values, matrix, keys),
        );
        fetcher
    }

    fn english(fetcher: &MapFetcher) -> Result<Raster<f32>, FetchError> {
        let scratch = tempfile::tempdir().unwrap();
        let bounds = BoundingBox {
            min_e: 100.2,
            min_n: 200.2,
            max_e: 110.7,
            max_n: 209.9,
        };
        english_window(fetcher, &format!("{HOST}/wcs"), &bounds, scratch.path())
    }

    #[test]
    fn the_english_window_is_asked_for_the_outward_snapped_area() {
        let fetcher = served_window(100.0, 210.0, 12, matrix(100.0, 210.0), &KEYS);
        let window = english(&fetcher).unwrap();
        assert_eq!(window.grid, sheet(100.0, 210.0, 12));
        assert!(window.data.iter().all(|z| *z == 5.0));
        assert_eq!(
            fetcher.log.borrow().as_slice(),
            [format!(
                "{HOST}/wcs?service=WCS&version=2.0.1&request=GetCoverage&coverageId={COVERAGE}\
                 &format=image%2Ftiff&subset=E%28100,111%29&subset=N%28200,210%29"
            )]
        );
    }

    #[test]
    fn the_english_heights_below_a_kilometre_under_the_sea_or_not_finite_are_missing() {
        let mut values = vec![5.0_f32; 16];
        values[0] = -1000.0;
        values[1] = -1000.5;
        values[2] = f32::NAN;
        values[3] = f32::INFINITY;
        values[4] = -9999.0;
        values[5] = 0.0;
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{HOST}/wcs"),
            england_tiff(
                &sheet(100.0, 210.0, 4),
                &values,
                matrix(100.0, 210.0),
                &KEYS,
            ),
        );
        let window = english(&fetcher).unwrap();
        assert_eq!(window.data[0], -1000.0);
        assert!(window.data[1..5].iter().all(|z| z.is_nan()));
        assert_eq!(window.data[5], 0.0);
        assert_eq!(window.data[6], 5.0);
    }

    #[test]
    fn an_english_answer_must_say_it_is_a_north_up_raster_of_one_metre_in_epsg_27700() {
        let refused = |fetcher: MapFetcher| match english(&fetcher) {
            Err(FetchError::Http { message, .. }) => message,
            other => panic!("{other:?}"),
        };
        let mut matrices = Vec::new();
        for (i, wrong) in [(0, 2.0), (1, 0.5), (4, 0.5), (5, -2.0), (5, 1.0)] {
            let mut m = matrix(100.0, 210.0);
            m[i] = wrong;
            matrices.push(m);
        }
        for m in matrices {
            let fetcher = served_window(100.0, 210.0, 4, m, &KEYS);
            assert_eq!(
                refused(fetcher),
                "expected a north-up raster with 1 m pixels"
            );
        }
        let nan_west = matrix(f64::NAN, 210.0);
        let nan_north = matrix(100.0, f64::NAN);
        let other_crs = [1, 1, 0, 1, 3072, 0, 1, 4326];
        let other_key = [1, 1, 0, 1, 3073, 0, 1, 27700];
        let only_the_header = [1, 1, 0, 0];
        let cases: Vec<(MapFetcher, &str)> = vec![
            (served_window(100.0, 210.0, 4, nan_west, &KEYS), "west"),
            (served_window(100.0, 210.0, 4, nan_north, &KEYS), "north"),
            (
                served_window(100.0, 210.0, 4, matrix(100.0, 210.0), &other_crs),
                "crs",
            ),
            (
                served_window(100.0, 210.0, 4, matrix(100.0, 210.0), &other_key),
                "key",
            ),
            (
                served_window(100.0, 210.0, 4, matrix(100.0, 210.0), &only_the_header),
                "header",
            ),
        ];
        for (fetcher, what) in cases {
            assert_eq!(
                refused(fetcher),
                "expected an EPSG:27700 coverage",
                "{what}"
            );
        }
    }

    #[test]
    fn an_english_answer_that_is_not_a_float_raster_is_refused() {
        let fetcher = MapFetcher::default();
        let mut tiff = Cursor::new(Vec::new());
        {
            let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff).unwrap();
            let mut image = encoder
                .new_image::<tiff::encoder::colortype::Gray8>(4, 4)
                .unwrap();
            image
                .encoder()
                .write_tag(Tag::ModelTransformationTag, &matrix(100.0, 210.0)[..])
                .unwrap();
            image
                .encoder()
                .write_tag(Tag::GeoKeyDirectoryTag, &KEYS[..])
                .unwrap();
            image.write_data(&[0u8; 16]).unwrap();
        }
        fetcher.insert_prefix(&format!("{HOST}/wcs"), tiff.into_inner());
        match english(&fetcher) {
            Err(FetchError::Http { message, .. }) => {
                assert_eq!(message, "expected a Float32 raster")
            }
            other => panic!("{other:?}"),
        }
    }

    fn survey(url: &str, tile: Tiling) -> Survey {
        Survey {
            url: url.into(),
            tile,
            pixel: 1.0,
        }
    }

    #[test]
    fn the_older_surveys_name_their_tiles_by_ten_and_five_kilometre_squares() {
        let name = |tiling, east, north| scottish_name(tiling, east, north).unwrap();
        assert_eq!(name(Tiling::Kilometre, 325_000, 673_000), "NT2573");
        assert_eq!(name(Tiling::Ten, 320_000, 670_000), "NT27");
        assert_eq!(name(Tiling::Quadrant, 325_000, 675_000), "NT27NE");
        assert_eq!(name(Tiling::Quadrant, 320_000, 670_000), "NT27SW");
        assert_eq!(name(Tiling::Quadrant, 325_000, 670_000), "NT27SE");
        assert_eq!(name(Tiling::Quadrant, 320_000, 675_000), "NT27NW");
    }

    #[test]
    fn the_scottish_tiles_are_the_kilometre_squares_under_the_area() {
        let bounds = BoundingBox {
            min_e: 325_100.0,
            min_n: 673_900.0,
            max_e: 326_300.0,
            max_n: 674_100.0,
        };
        assert_eq!(
            scottish_tiles(&survey("t/{tile}.tif", Tiling::Kilometre), &bounds),
            [
                "t/NT2573.tif",
                "t/NT2673.tif",
                "t/NT2574.tif",
                "t/NT2674.tif"
            ]
        );
        // A square that is no multiple of a kilometre at the edge belongs to the area.
        let exact = BoundingBox {
            min_e: 325_000.0,
            min_n: 673_000.0,
            max_e: 326_000.0,
            max_n: 674_000.0,
        };
        assert_eq!(
            scottish_tiles(&survey("{tile}", Tiling::Kilometre), &exact),
            ["NT2573"]
        );
        // Outside the national grid there is no tile.
        let sea = BoundingBox {
            min_e: 900_000.0,
            min_n: 100_000.0,
            max_e: 900_500.0,
            max_n: 100_500.0,
        };
        assert!(scottish_tiles(&survey("{tile}", Tiling::Kilometre), &sea).is_empty());
    }

    fn cog(grid: &GridSpec, f: impl Fn(u32, u32) -> f32) -> Vec<u8> {
        let values: Vec<f32> = (0..grid.height)
            .flat_map(|y| (0..grid.width).map(move |x| (x, y)))
            .map(|(x, y)| f(x, y))
            .collect();
        tiled_float_tiff_with(grid, &values, 16, 1, None, 5)
    }

    #[test]
    fn a_window_is_put_together_from_the_blocks_of_the_tiles_under_it() {
        let grid = GridSpec {
            west: 1000.0,
            north: 2040.0,
            pixel_size: 1.0,
            width: 40,
            height: 30,
        };
        let value = |x: u32, y: u32| (x + 100 * y) as f32;
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/a.tif"), cog(&grid, value));
        let bounds = BoundingBox {
            min_e: 1000.0,
            min_n: 2010.0,
            max_e: 1040.0,
            max_n: 2040.0,
        };
        let window = cog_window(&fetcher, [format!("{HOST}/a.tif")], &bounds, 1.0).unwrap();
        assert_eq!(window.grid, GridSpec::covering(&bounds, 1.0));
        for y in 0..30 {
            for x in 0..40 {
                assert_eq!(window.get(x, y), value(x, y), "{x} {y}");
            }
        }
    }

    #[test]
    fn the_padding_of_the_last_blocks_of_a_sheet_does_not_cover_another_tile() {
        let sheet = |width, height| GridSpec {
            west: 1000.0,
            north: 2040.0,
            pixel_size: 1.0,
            width,
            height,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/wide.tif"), cog(&sheet(48, 48), |_, _| 7.0));
        fetcher.insert(
            &format!("{HOST}/narrow.tif"),
            cog(&sheet(40, 40), |_, _| 8.0),
        );
        let bounds = BoundingBox {
            min_e: 1000.0,
            min_n: 1992.0,
            max_e: 1048.0,
            max_n: 2040.0,
        };
        let urls = [format!("{HOST}/wide.tif"), format!("{HOST}/narrow.tif")];
        let window = cog_window(&fetcher, urls, &bounds, 1.0).unwrap();
        for y in 0..48 {
            for x in 0..48 {
                let narrow = x < 40 && y < 40;
                assert_eq!(window.get(x, y), if narrow { 8.0 } else { 7.0 }, "{x} {y}");
            }
        }
    }

    #[test]
    fn a_tile_that_does_not_exist_is_skipped_and_one_of_other_cells_is_refused() {
        let grid = GridSpec {
            west: 1000.0,
            north: 2040.0,
            pixel_size: 1.0,
            width: 40,
            height: 30,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/a.tif"), cog(&grid, |_, _| 7.0));
        let bounds = BoundingBox {
            min_e: 1000.0,
            min_n: 2010.0,
            max_e: 1040.0,
            max_n: 2040.0,
        };
        let urls = [format!("{HOST}/missing.tif"), format!("{HOST}/a.tif")];
        let window = cog_window(&fetcher, urls, &bounds, 1.0).unwrap();
        assert_eq!(window.get(0, 0), 7.0);
        let nothing = cog_window(&fetcher, [format!("{HOST}/missing.tif")], &bounds, 1.0).unwrap();
        assert!(nothing.data.iter().all(|z| z.is_nan()));
        match cog_window(&fetcher, [format!("{HOST}/a.tif")], &bounds, 0.5) {
            Err(FetchError::Http { message, .. }) => assert_eq!(message, "expected 0.5 m cells"),
            other => panic!("{other:?}"),
        }
        fetcher.insert(&format!("{HOST}/broken.tif"), b"not a tiff at all".to_vec());
        assert!(cog_window(&fetcher, [format!("{HOST}/broken.tif")], &bounds, 1.0).is_err());
    }

    #[test]
    fn a_corner_close_to_the_cell_grid_is_put_on_it_and_another_stays() {
        assert_eq!(snapped(1000.004, 0.5), 1000.0);
        assert_eq!(snapped(1000.496, 0.5), 1000.5);
        assert_eq!(snapped(2039.997, 1.0), 2040.0);
        assert_eq!(snapped(1000.25, 0.5), 1000.25);
        let edge = 1000.0 + CORNER_TOLERANCE;
        assert_eq!(snapped(edge, 0.5), edge);
    }

    #[test]
    fn cells_off_by_no_more_than_the_tolerance_are_read() {
        let grid = |pixel_size| GridSpec {
            west: 1000.0,
            north: 2040.0,
            pixel_size,
            width: 40,
            height: 30,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &format!("{HOST}/a.tif"),
            cog(&grid(1.0 + PIXEL_TOLERANCE), |_, _| 7.0),
        );
        let bounds = BoundingBox {
            min_e: 1000.0,
            min_n: 2010.0,
            max_e: 1040.0,
            max_n: 2040.0,
        };
        let window = cog_window(&fetcher, [format!("{HOST}/a.tif")], &bounds, 1.0).unwrap();
        assert_eq!(window.get(0, 0), 7.0);
    }

    /// A project folder with the records of the rasters.
    struct TestProject {
        dir: PathBuf,
        region: BoundingBox,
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

        fn region_bbox(&self) -> RegionBox {
            RegionBox::in_region_crs(self.region)
        }

        fn crs(&self) -> Crs {
            Crs::Utm30
        }
    }

    fn project(scratch: &Path, region: BoundingBox) -> TestProject {
        let dir = scratch.join("project");
        fs::create_dir_all(&dir).unwrap();
        TestProject {
            dir,
            region,
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
            saved: 0,
        }
    }

    /// A square of 100 m around the position in UTM zone 30.
    fn area_at(lat: f64, lon: f64) -> BoundingBox {
        let at = Crs::Utm30.forward(LatLon { lat, lon });
        BoundingBox {
            min_e: at.easting - 50.0,
            min_n: at.northing - 50.0,
            max_e: at.easting + 50.0,
            max_n: at.northing + 50.0,
        }
    }

    /// The shift grid: all offsets zero, 100 × 100 nodes of 0.01° from the corner.
    fn shift_grid(west: f64, north: f64) -> Vec<u8> {
        let mut spec = Spec::new(100, 100);
        spec.scale = vec![0.01, 0.01, 0.0];
        spec.tie = vec![0.0, 0.0, 0.0, west, north, 0.0];
        spec.lat = vec![0.0; 10_000];
        spec.lon = vec![0.0; 10_000];
        spec.bytes()
    }

    fn london() -> BoundingBox {
        area_at(51.5, -0.1)
    }

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()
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
            today: today(),
            skip_surface: false,
            progress: &mut progress,
        };
        terrain().fetch(&mut env, project, bbox)
    }

    /// The terrain model: a plane of 1 m per metre to the east and 2 m per metre to the north.
    fn plane(origin: (f64, f64), e: f64, n: f64) -> f32 {
        ((e - origin.0) + 2.0 * (n - origin.1)) as f32
    }

    fn stored(project: &TestProject) -> Raster<f32> {
        let path = project.dir.join("data/dgm1.tif");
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

    /// Where a cell of the stored raster lies in the National Grid.
    fn national(shift: &Ostn15, grid: &GridSpec, x: u32, y: u32) -> ProjectedPoint {
        let at = ProjectedPoint {
            easting: grid.west + (f64::from(x) + 0.5) * grid.pixel_size,
            northing: grid.north - (f64::from(y) + 0.5) * grid.pixel_size,
        };
        shift
            .to_national_grid(Crs::Utm30.inverse(at).unwrap())
            .unwrap()
    }

    const CORNER: (f64, f64) = (531_777.0, 179_407.0);

    fn english_london(west: f64) -> MapFetcher {
        let grid = sheet(west, CORNER.1 + 400.0, 400);
        let values: Vec<f32> = (0..400u32)
            .flat_map(|y| (0..400u32).map(move |x| (x, y)))
            .map(|(x, y)| {
                plane(
                    CORNER,
                    grid.west + f64::from(x) + 0.5,
                    grid.north - f64::from(y) - 0.5,
                )
            })
            .collect();
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/ostn15.tif"), shift_grid(-1.0, 52.0));
        fetcher.insert_prefix(
            &format!("{HOST}/wcs"),
            england_tiff(&grid, &values, matrix(grid.west, grid.north), &KEYS),
        );
        fetcher
    }

    #[test]
    fn an_english_area_is_warped_into_the_zone_of_the_map_and_recorded() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        project.surface = Some(WcsRecord {
            source: None,
            fetched: today(),
            bbox: [0.0; 4],
            date: None,
        });
        project.orthophoto = Some(WmsRecord {
            flight: None,
            flight_label: None,
            fetched: today(),
            bbox: [0.0; 4],
        });
        project.ndsm_tiles.push(NdsmRecord {
            tile: "t".into(),
            url: "u".into(),
            published: None,
        });
        let fetcher = english_london(CORNER.0);
        let mut notes = Vec::new();
        let bbox = london();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();

        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, 1.0));
        let shift = Ostn15::decode(&shift_grid(-1.0, 52.0)).unwrap();
        for (x, y) in [(0, 0), (50, 50), (99, 3), (7, 98), (100, 100)] {
            let at = national(&shift, &raster.grid, x, y);
            let z = raster.get(x, y);
            let expected = plane(CORNER, at.easting, at.northing);
            assert!((z - expected).abs() < 0.05, "{x} {y}: {z} {expected}");
        }
        let record = project.terrain.as_ref().unwrap();
        assert_eq!(record.source.as_deref(), Some(ENGLISH));
        assert_eq!(record.fetched, today());
        assert_eq!(record.bbox, stored_bbox(&bbox));
        assert_eq!(record.date, None);
        assert!(project.surface.is_none());
        assert!(project.orthophoto.is_none());
        assert!(project.ndsm_tiles.is_empty());
        assert!(project.tiles.is_empty());
        assert_eq!(project.saved, 1);
        assert!(
            notes
                .iter()
                .any(|n| n.id() == "progress-model-read" && n.contains(ENGLISH))
        );
        assert!(
            notes.iter().all(|n| !n.is_warning()),
            "{} notes",
            notes.len()
        );
        // The shift grid stays in the cache for the next run.
        assert!(
            project
                .dir
                .join("cache/greatbritain")
                .join(SHIFT_GRID)
                .is_file()
        );
        // Nothing of the downloads is left behind.
        let parts = fs::read_dir(project.dir.join("cache/greatbritain"))
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains("part")
            })
            .count();
        assert_eq!(parts, 0);
    }

    #[test]
    fn the_coarse_model_fills_what_the_lidar_leaves_open() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        // The LiDAR begins in the middle of the area.
        let fetcher = english_london(531_866.0);
        with_terrain50(&fetcher, "4242.5");
        let mut notes = Vec::new();
        let bbox = london();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, 1.0));
        assert!(raster.data.iter().all(|z| z.is_finite()));
        let coarse = raster.data.iter().filter(|z| **z == 4242.5).count();
        assert!(coarse > 0 && coarse < raster.data.len(), "{coarse}");
        let warnings: Vec<_> = notes.iter().filter(|n| n.is_warning()).collect();
        assert_eq!(warnings.len(), 1);
        assert_eq!(
            warnings[0].id(),
            "warning-terrain-coarse-terrain-fifty-share"
        );
        let percent = format!("{:.1}", coarse as f64 * 100.0 / raster.data.len() as f64);
        assert!(
            warnings[0].contains(&format!("{percent} % of")),
            "{percent}"
        );
        let source = project.terrain.as_ref().unwrap().source.clone().unwrap();
        assert_eq!(source, format!("{ENGLISH} and {COARSE}"));
        assert_eq!(credits(&source).len(), 2);
    }

    /// The Welsh model round the area of London, every cell `height` high.
    fn with_wales(fetcher: &MapFetcher, pixel: f64, height: f32) {
        let grid = GridSpec {
            west: CORNER.0 - 100.0,
            north: CORNER.1 + 400.0,
            pixel_size: pixel,
            width: 600,
            height: 600,
        };
        fetcher.insert(&format!("{HOST}/wales.tif"), cog(&grid, |_, _| height));
    }

    /// A map across the border of England and Wales (Chepstow, Hay-on-Wye): the LiDAR of the
    /// nation of its centre ends at the border, and the other nation has 1 m heights beyond it.
    /// Both are asked before the 50 m model.
    #[test]
    fn a_map_across_a_border_takes_the_lidar_of_both_nations() {
        let scratch = tempfile::tempdir().unwrap();
        // Centred in England, reaching into Wales.
        let mut project = project(scratch.path(), region(60.0, 310.0));
        // The English LiDAR begins in the middle of the area.
        let fetcher = english_london(531_866.0);
        with_wales(&fetcher, 1.0, 777.0);
        let mut notes = Vec::new();
        let bbox = london();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, 1.0));
        assert!(raster.data.iter().all(|z| z.is_finite()));
        let welsh = raster.data.iter().filter(|z| **z == 777.0).count();
        assert!(welsh > 0 && welsh < raster.data.len(), "{welsh}");
        // No coarse heights, so nothing to warn about, and both nations are credited.
        let warnings: Vec<_> = notes.iter().filter(|n| n.is_warning()).collect();
        assert!(warnings.is_empty(), "{} warnings", warnings.len());
        let source = project.terrain.as_ref().unwrap().source.clone().unwrap();
        assert_eq!(source, format!("{ENGLISH} and {WELSH}"));
        assert_eq!(credits(&source).len(), 2);
        for label in [ENGLISH, WELSH] {
            assert!(
                notes
                    .iter()
                    .any(|n| n.id() == "progress-model-read" && n.contains(label)),
                "{label}"
            );
        }
    }

    /// The neighbour's model cannot be read: its part falls to the 50 m model with a warning,
    /// and the map is still made.
    #[test]
    fn a_neighbouring_nation_that_cannot_be_read_leaves_its_part_to_the_coarse_model() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(60.0, 310.0));
        let fetcher = english_london(531_866.0);
        // Not the 1 m cells the Welsh model has.
        with_wales(&fetcher, 2.0, 777.0);
        with_terrain50(&fetcher, "4242.5");
        let mut notes = Vec::new();
        let bbox = london();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        assert!(raster.data.iter().all(|z| z.is_finite()));
        assert!(raster.data.iter().all(|z| *z != 777.0));
        let ids: Vec<_> = notes
            .iter()
            .filter(|n| n.is_warning())
            .map(|n| n.id())
            .collect();
        assert_eq!(
            ids,
            [
                "warning-error",
                "warning-terrain-coarse-terrain-fifty-share"
            ]
        );
        let source = project.terrain.as_ref().unwrap().source.clone().unwrap();
        assert_eq!(source, format!("{ENGLISH} and {COARSE}"));
    }

    /// The nation of the centre must answer: its failure is no reason to fall back to the 50 m
    /// model.
    #[test]
    fn the_nation_of_the_centre_that_cannot_be_read_fails_the_fetch() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/ostn15.tif"), shift_grid(-1.0, 52.0));
        fetcher.insert_prefix(&format!("{HOST}/wcs"), b"nothing".to_vec());
        with_terrain50(&fetcher, "4242.5");
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Online,
            &london(),
            &mut Vec::new(),
        );
        assert!(
            matches!(result, Err(AdapterError::Fetch(FetchError::Http { .. }))),
            "{result:?}"
        );
        assert!(project.terrain.is_none());
    }

    /// An area inside one nation asks no other: no request for the Welsh model.
    #[test]
    fn an_area_inside_one_nation_asks_no_other() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = english_london(531_866.0);
        with_wales(&fetcher, 1.0, 777.0);
        with_terrain50(&fetcher, "4242.5");
        let mut notes = Vec::new();
        fetch(
            &fetcher,
            &mut project,
            FetchMode::Online,
            &london(),
            &mut notes,
        )
        .unwrap();
        assert!(stored(&project).data.iter().all(|z| *z != 777.0));
        assert!(notes.iter().all(|n| !n.contains(WELSH)));
    }

    /// Beside the coast neither model has a height: that is a gap and no coarse share.
    #[test]
    fn a_coarse_model_without_heights_there_adds_nothing() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = english_london(531_866.0);
        with_terrain50(&fetcher, "-9999");
        let mut notes = Vec::new();
        let bbox = london();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let warnings: Vec<_> = notes.iter().filter(|n| n.is_warning()).collect();
        assert_eq!(
            warnings.iter().map(|n| n.id()).collect::<Vec<_>>(),
            ["warning-terrain-area-uncovered"]
        );
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(ENGLISH)
        );
    }

    #[test]
    fn without_the_coarse_model_the_lidar_stays_and_the_gap_is_warned_about() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = english_london(531_866.0);
        let mut notes = Vec::new();
        let bbox = london();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        let missing = raster.data.iter().filter(|z| z.is_nan()).count();
        assert!(missing > 0 && missing < raster.data.len());
        let percent = format!("{:.1}", missing as f64 * 100.0 / raster.data.len() as f64);
        let warnings: Vec<_> = notes.iter().filter(|n| n.is_warning()).collect();
        assert_eq!(
            warnings.iter().map(|n| n.id()).collect::<Vec<_>>(),
            ["warning-error", "warning-terrain-area-uncovered"]
        );
        assert!(warnings[1].contains(&format!("{ENGLISH} has no heights for {percent} % of")));
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(ENGLISH)
        );
    }

    fn with_terrain50(fetcher: &MapFetcher, height: &str) {
        let name = terrain50::tile_name(53, 17).unwrap();
        let inner = zip(&[(
            &format!("{}.asc", name.to_ascii_uppercase()),
            &ascii_tile(530_000, 170_000, height),
        )]);
        let outer = zip(&[(
            &format!("data/{}/{name}_OST50GRID_20260529.zip", &name[..2]),
            &inner,
        )]);
        fetcher.insert(&format!("{HOST}/terrain50.zip"), outer);
    }

    #[test]
    fn where_the_detailed_model_has_nothing_the_coarse_one_is_used() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        // The model lies elsewhere, so the window of the area is empty.
        let fetcher = english_london(900_000.0);
        with_terrain50(&fetcher, "42.5");
        let mut notes = Vec::new();
        let bbox = london();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, 50.0));
        assert!(raster.data.iter().all(|z| *z == 42.5), "{:?}", raster.data);
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(COARSE)
        );
        let read: Vec<_> = notes
            .iter()
            .filter(|n| n.id() == "progress-model-read")
            .collect();
        assert_eq!(read.len(), 2);
        assert!(read[0].contains(ENGLISH) && read[1].contains(COARSE));
        let warning = notes.iter().find(|n| n.is_warning()).unwrap();
        assert_eq!(warning.id(), "warning-terrain-coarse-terrain-fifty-share");
        assert!(warning.contains("100.0 % of"));
        // A cached archive is used without asking again.
        let cached = project.dir.join("cache/greatbritain").join(ARCHIVE);
        assert!(cached.is_file());
        let mut again = Vec::new();
        let before = fetcher.calls.get();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut again).unwrap();
        let asked = fetcher.log.borrow()[before..].to_vec();
        assert!(
            asked
                .iter()
                .all(|u| !u.contains("terrain50") && !u.contains("ostn15")),
            "{asked:?}"
        );
    }

    #[test]
    fn without_any_terrain_the_fetch_fails_and_stores_nothing() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = english_london(900_000.0);
        // The coarse archive has a tile elsewhere.
        let inner = zip(&[("TQ38.asc", &ascii_tile(530_000, 180_000, "42.5"))]);
        let outer = zip(&[("data/tq/tq38_OST50GRID_20260529.zip", &inner)]);
        fetcher.insert(&format!("{HOST}/terrain50.zip"), outer);
        let mut notes = Vec::new();
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Online,
            &london(),
            &mut notes,
        );
        assert!(matches!(result, Err(AdapterError::Fetch(_))), "{result:?}");
        assert!(project.terrain.is_none());
        assert_eq!(project.saved, 0);
    }

    #[test]
    fn an_area_outside_the_shift_grid_is_refused() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = english_london(CORNER.0);
        let mut notes = Vec::new();
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Online,
            &area_at(51.5, 0.5),
            &mut notes,
        );
        match result {
            Err(AdapterError::Fetch(FetchError::Http { message, .. })) => {
                assert_eq!(message, "the map area is outside the OSTN15 grid");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_shift_grid_that_cannot_be_read_is_refused_and_not_kept() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = english_london(CORNER.0);
        fetcher.insert(&format!("{HOST}/ostn15.tif"), b"nothing".to_vec());
        let mut notes = Vec::new();
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Online,
            &london(),
            &mut notes,
        );
        assert!(
            matches!(result, Err(AdapterError::Fetch(FetchError::Http { .. }))),
            "{result:?}"
        );
        assert!(
            !project
                .dir
                .join("cache/greatbritain")
                .join(SHIFT_GRID)
                .exists()
        );
    }

    #[test]
    fn a_cached_file_up_to_the_limit_is_read_and_a_larger_one_is_fetched_again() {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("cache/file.bin");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert("https://gb.example/file", b"fresh".to_vec());
        let read = |p: &Path| fs::read(p).map_err(|e| FetchError::Io(p.into(), e));
        let mut progress = |_: Note| {};
        fs::write(&path, b"12345").unwrap();
        let kept = cached(
            &fetcher,
            &path,
            "https://gb.example/file",
            5,
            &mut progress,
            read,
        )
        .unwrap();
        assert_eq!(kept, b"12345");
        assert_eq!(fetcher.calls.get(), 0);
        fs::write(&path, b"123456").unwrap();
        let again = cached(
            &fetcher,
            &path,
            "https://gb.example/file",
            5,
            &mut progress,
            read,
        )
        .unwrap();
        assert_eq!(again, b"fresh");
        assert_eq!(fs::read(&path).unwrap(), b"fresh");
    }

    #[test]
    fn offline_only_a_stored_area_that_covers_the_map_is_used() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(120.0, 180.0));
        let fetcher = english_london(CORNER.0);
        let bbox = london();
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
        fetch(
            &fetcher,
            &mut project,
            FetchMode::Offline,
            &bbox,
            &mut notes,
        )
        .unwrap();
        assert_eq!(fetcher.calls.get(), asked, "offline asks nothing");
        let bigger = BoundingBox {
            max_e: bbox.max_e + 10.0,
            ..bbox
        };
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Offline,
            &bigger,
            &mut notes,
        );
        assert!(
            matches!(result, Err(AdapterError::TerrainNotFetched)),
            "{result:?}"
        );
        // The record says it, but the file is gone.
        fs::remove_file(project.dir.join(TERRAIN_PATH)).unwrap();
        let result = fetch(
            &fetcher,
            &mut project,
            FetchMode::Offline,
            &bbox,
            &mut notes,
        );
        assert!(
            matches!(
                result,
                Err(AdapterError::Fetch(FetchError::NotStored { .. }))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn a_welsh_area_is_read_from_one_cog() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(320.0, 380.0));
        let bbox = area_at(51.48, -3.18);
        let shift = Ostn15::decode(&shift_grid(-3.5, 51.9)).unwrap();
        let at = shift
            .to_national_grid(
                Crs::Utm30
                    .inverse(ProjectedPoint {
                        easting: (bbox.min_e + bbox.max_e) / 2.0,
                        northing: (bbox.min_n + bbox.max_n) / 2.0,
                    })
                    .unwrap(),
            )
            .unwrap();
        let corner = ((at.easting - 200.0).floor(), (at.northing - 200.0).floor());
        let grid = GridSpec {
            west: corner.0,
            north: corner.1 + 400.0,
            pixel_size: 1.0,
            width: 400,
            height: 400,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/ostn15.tif"), shift_grid(-3.5, 51.9));
        fetcher.insert(
            &format!("{HOST}/wales.tif"),
            cog(&grid, |x, y| {
                plane(
                    corner,
                    grid.west + f64::from(x) + 0.5,
                    grid.north - f64::from(y) - 0.5,
                )
            }),
        );
        let mut notes = Vec::new();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        for (x, y) in [(0, 0), (50, 50), (100, 100)] {
            let p = national(&shift, &raster.grid, x, y);
            let expected = plane(corner, p.easting, p.northing);
            assert!((raster.get(x, y) - expected).abs() < 0.05, "{x} {y}");
        }
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(WELSH)
        );
    }

    #[test]
    fn a_scottish_area_is_read_from_the_tiles_under_it_at_half_a_metre() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(520.0, 580.0));
        let bbox = area_at(55.95, -3.19);
        let shift = Ostn15::decode(&shift_grid(-3.5, 56.2)).unwrap();
        let centre = shift
            .to_national_grid(
                Crs::Utm30
                    .inverse(ProjectedPoint {
                        easting: (bbox.min_e + bbox.max_e) / 2.0,
                        northing: (bbox.min_n + bbox.max_n) / 2.0,
                    })
                    .unwrap(),
            )
            .unwrap();
        let corner = (
            (centre.easting - 100.0).floor(),
            (centre.northing - 100.0).floor(),
        );
        let name = terrain50::kilometre_name(
            (centre.easting / 1000.0).floor() as u32 * 1000,
            (centre.northing / 1000.0).floor() as u32 * 1000,
        )
        .unwrap()
        .to_ascii_uppercase();
        // The tile holds a window of 200 m around the area, at half a metre; the other tiles
        // under the area do not exist.
        let grid = GridSpec {
            west: corner.0,
            north: corner.1 + 200.0,
            pixel_size: 0.5,
            width: 400,
            height: 400,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/ostn15.tif"), shift_grid(-3.5, 56.2));
        fetcher.insert(
            &format!("{HOST}/scotland/{name}.tif"),
            cog(&grid, |x, y| {
                plane(
                    corner,
                    grid.west + (f64::from(x) + 0.5) * 0.5,
                    grid.north - (f64::from(y) + 0.5) * 0.5,
                )
            }),
        );
        let mut notes = Vec::new();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, 0.5));
        for (x, y) in [(0, 0), (100, 100), (199, 199)] {
            let p = national(&shift, &raster.grid, x, y);
            let expected = plane(corner, p.easting, p.northing);
            assert!((raster.get(x, y) - expected).abs() < 0.05, "{x} {y}");
        }
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(SCOTTISH)
        );
        assert!(
            fetcher
                .log
                .borrow()
                .iter()
                .any(|u| u.ends_with(&format!("{name}.tif")))
        );
    }

    #[test]
    fn an_older_survey_fills_where_the_national_programme_has_no_tile() {
        let scratch = tempfile::tempdir().unwrap();
        let mut project = project(scratch.path(), region(520.0, 580.0));
        let bbox = area_at(55.95, -3.19);
        let shift = Ostn15::decode(&shift_grid(-3.5, 56.2)).unwrap();
        let centre = shift
            .to_national_grid(
                Crs::Utm30
                    .inverse(ProjectedPoint {
                        easting: (bbox.min_e + bbox.max_e) / 2.0,
                        northing: (bbox.min_n + bbox.max_n) / 2.0,
                    })
                    .unwrap(),
            )
            .unwrap();
        let corner = (
            (centre.easting - 100.0).floor(),
            (centre.northing - 100.0).floor(),
        );
        let ten = scottish_name(
            Tiling::Ten,
            (centre.easting / 1000.0).floor() as u32 * 1000,
            (centre.northing / 1000.0).floor() as u32 * 1000,
        )
        .unwrap();
        // A corner a few millimetres off the grid, as the files of phase 1 have it.
        let grid = GridSpec {
            west: corner.0 + 0.003,
            north: corner.1 + 200.0,
            pixel_size: 1.0,
            width: 200,
            height: 200,
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(&format!("{HOST}/ostn15.tif"), shift_grid(-3.5, 56.2));
        fetcher.insert(&format!("{HOST}/phase/{ten}.tif"), cog(&grid, |_, _| 42.0));
        let mut notes = Vec::new();
        fetch(&fetcher, &mut project, FetchMode::Online, &bbox, &mut notes).unwrap();
        let raster = stored(&project);
        assert_eq!(raster.grid, GridSpec::covering(&bbox, 0.5));
        assert!((raster.get(100, 100) - 42.0).abs() < 0.05);
        assert_eq!(
            project.terrain.as_ref().unwrap().source.as_deref(),
            Some(SCOTTISH)
        );
    }
}
