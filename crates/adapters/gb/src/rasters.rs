// SPDX-License-Identifier: AGPL-3.0-or-later

//! British bare-earth terrain, read in the National Grid and warped into the map's UTM zone.

use std::{fs, io::Cursor, path::Path};

use freemapper_adapter_api::cache::STALE_PART_AGE;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv, per_km2_item};
use freemapper_adapter_api::fetch::{
    FetchMode, Fetcher, download_with_retries, get_limited_with_retries,
};
use freemapper_adapter_api::fs::fresh_part_name;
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
use freemapper_sources::tiff_range::{read_blocks, read_layout};
use freemapper_sources::warp::{Resample, sample};
use geo::Contains;
use geo_types::{MultiPolygon, Point};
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
const ENGLISH: &str = "Environment Agency LiDAR DTM 1 m";
const WELSH: &str = "Welsh Government LiDAR DTM 1 m";
const SCOTTISH: &str = "Scottish Land LiDAR DTM 0.5 m";

#[derive(serde::Deserialize)]
pub(crate) struct TerrainSources {
    pub england_wcs: String,
    pub wales_cog: String,
    pub scotland_tile: String,
    pub terrain50: String,
    pub ostn15: String,
}

#[derive(Clone, Copy)]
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

    fn read(
        self,
        sources: &TerrainSources,
        fetcher: &dyn Fetcher,
        bounds: &BoundingBox,
        dir: &Path,
    ) -> Result<Raster<f32>, FetchError> {
        match self {
            Self::England => english_window(fetcher, &sources.england_wcs, bounds, dir),
            Self::Wales => cog_window(fetcher, [sources.wales_cog.clone()], bounds, self.pixel()),
            Self::Scotland => cog_window(
                fetcher,
                scottish_tiles(&sources.scotland_tile, bounds),
                bounds,
                self.pixel(),
            ),
        }
    }
}

pub(crate) struct BritishTerrain {
    provider: ProviderInfo,
    policy: UrlPolicy,
    sources: TerrainSources,
    england: MultiPolygon<f64>,
    wales: MultiPolygon<f64>,
}

impl BritishTerrain {
    pub(crate) fn new(
        id: &'static str,
        policy: UrlPolicy,
        sources: TerrainSources,
        england: MultiPolygon<f64>,
        wales: MultiPolygon<f64>,
    ) -> Self {
        Self {
            provider: ProviderInfo {
                id: AdapterId::built_in(id),
                cache_dir: Some(CACHE.into()),
                terrain_source: "British terrain model".into(),
                kind: RasterKind::PerArea,
            },
            policy,
            sources,
            england,
            wales,
        }
    }

    fn source(&self, bbox: &BoundingBox) -> Source {
        let centre = Point::new(
            (bbox.min_e + bbox.max_e) / 2.0,
            (bbox.min_n + bbox.max_n) / 2.0,
        );
        if self.england.contains(&centre) {
            Source::England
        } else if self.wales.contains(&centre) {
            Source::Wales
        } else {
            Source::Scotland
        }
    }
}

impl RasterBackend for BritishTerrain {
    fn provider(&self) -> &ProviderInfo {
        &self.provider
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let dir = env.cache.provider_dir(CACHE);
        let source = self.source(&area.bbox_25833);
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
        let source = self.source(&project.region_bbox());
        let fetcher = PolicyFetcher::new(env.fetcher, &self.policy);
        let cache = env.cache.provider_dir(CACHE);
        freemapper_fs::remove_stale_cache_parts(&cache, STALE_PART_AGE);
        let shift = cached(
            &fetcher,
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
        (env.progress)(note!("progress-model-read", model = model(source.label())));
        let native = source.read(&self.sources, &fetcher, &bounds.buffered(2.0), &cache)?;
        let mut raster = warp(&native, crs, bbox, &shift);
        let label = if raster.data.iter().any(|z| z.is_finite()) {
            source.label()
        } else {
            (env.progress)(note!("progress-model-read", model = model(COARSE)));
            let url = self.sources.terrain50.as_str();
            let native = cached(
                &fetcher,
                &cache.join(ARCHIVE),
                url,
                250_000_000,
                env.progress,
                |path| {
                    let file = fs::File::open(path).map_err(|e| FetchError::Io(path.into(), e))?;
                    let invalid = |e: terrain50::TerrainError| bad_data(url, e.to_string());
                    Terrain50::open(file)
                        .map_err(invalid)?
                        .read_window(&bounds.buffered(50.0))
                        .map_err(invalid)?
                        .ok_or_else(|| bad_data(url, "no terrain for the map area"))
                },
            )?;
            raster = warp(&native, crs, bbox, &shift);
            if !raster.data.iter().any(|z| z.is_finite()) {
                return Err(bad_data(url, "no terrain for the map area").into());
            }
            COARSE
        };
        let missing = raster.data.iter().filter(|z| !z.is_finite()).count();
        if missing > 0 {
            let percent = missing as f64 * 100.0 / raster.data.len() as f64;
            (env.progress)(note!(
                "warning-terrain-area-uncovered",
                model = model(label),
                percent = format!("{percent:.1}")
            ));
        }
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

pub(crate) fn credit(source: &str) -> Option<&'static str> {
    match source {
        ENGLISH => Some("© Environment Agency copyright and/or database right 2022"),
        WELSH => Some("Contains Welsh Government LiDAR data © Crown copyright"),
        SCOTTISH => {
            Some("Crown copyright Scottish Government © Crown copyright and database right (2025)")
        }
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
    progress: &mut dyn FnMut(freemapper_adapter_api::note::Note),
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

fn warp(native: &Raster<f32>, crs: Crs, bbox: &BoundingBox, shift: &Ostn15) -> Raster<f32> {
    let grid = GridSpec::covering(bbox, native.grid.pixel_size);
    let mut raster = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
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
            }
        }
    }
    raster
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

fn scottish_tiles(template: &str, bounds: &BoundingBox) -> Vec<String> {
    let indexes = |min: f64, max: f64| (min / 1000.0).floor() as u32..(max / 1000.0).ceil() as u32;
    let mut urls = Vec::new();
    for north in indexes(bounds.min_n, bounds.max_n) {
        for east in indexes(bounds.min_e, bounds.max_e) {
            if let Some(tile) = terrain50::kilometre_name(east * 1000, north * 1000) {
                urls.push(template.replace("{tile}", &tile.to_ascii_uppercase()));
            }
        }
    }
    urls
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
        if sheet.pixel_size != pixel {
            return Err(bad_data(&url, format!("expected {pixel} m cells")));
        }
        let indices = layout.blocks_under(bounds);
        let across = layout.blocks_across();
        for (index, values) in read_blocks(fetcher, &url, &layout, &indices)? {
            let x = index as u32 % across * layout.block_width;
            let y = index as u32 / across * layout.block_height;
            let block = GridSpec {
                west: sheet.west + f64::from(x) * pixel,
                north: sheet.north - f64::from(y) * pixel,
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
