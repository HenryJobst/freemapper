// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Finland from the National Land Survey (NLS): the terrain model of 2 m from the
//! file service and the orthophoto from the open tile service.
//!
//! The file service is an OGC API Processes service: a JSON request starts a job
//! (`korkeusmalli_2m_bbox`), the job is polled until it is `successful`, and its results name the
//! GeoTIFF to download. The model has 2 m cells in ETRS-TM35FIN, which is the zone 35 of the map,
//! and is read onto the 1 m grid of the area by bilinear interpolation. The orthophoto is the
//! layer `ortokuva` of the open WMTS in the tile matrix set `ETRS-TM35FIN`, whose zoom 15 has
//! 0.25 m pixels on the very grid of the map, so the tiles are cut and joined without a warp.
//! The addresses carry no key: the fetcher of [`crate::keyed`] adds it.

use std::collections::HashMap;
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, one_line, write_inside};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, ProviderInfo, RasterArea, RasterBackend, RasterKind,
    StoredRasters,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::BoundingBox;
use freemapper_sources::float_tiff::decode_float_tiff;
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::height_pieces::store_model;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    TERRAIN_RELPATH, fetch_orthophoto_with, height_record, warn_uncovered,
};
use image::RgbImage;

/// The id of the provider.
pub const PROVIDER: &str = "nls";

/// The host of the file service.
pub const FILES_HOST: &str = "avoin-paikkatieto.maanmittauslaitos.fi";
/// The host of the tile service.
pub const TILES_HOST: &str = "avoin-karttakuva.maanmittauslaitos.fi";

/// The file service (OGC API Processes).
pub const API: &str = "https://avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu/ogcproc/v1";
/// The process of the terrain model of 2 m by a box.
pub const PROCESS: &str = "korkeusmalli_2m_bbox";
/// The tiles of the orthophoto in the tile matrix set of the map.
pub const TILES: &str =
    "https://avoin-karttakuva.maanmittauslaitos.fi/avoin/wmts/1.0.0/ortokuva/default/ETRS-TM35FIN";

/// The service allows at most this area (km²) in one request.
const MAX_REQUEST_KM2: f64 = 100.0;
/// The seconds between two looks at a job, and the most looks (about five minutes).
pub(crate) const POLL_SECS: u64 = 2;
const POLL_MAX: u32 = 150;

/// A value below this is no height (the service writes -9999 for a cell without one).
const NO_DATA_BELOW: f32 = -1000.0;
/// The height of the cells the files hold, in metres.
const SOURCE_PIXEL_M: f64 = 2.0;
/// The margin of the request around the area: two cells of the source.
const MARGIN_M: f64 = 4.0;

/// The west edge and the north edge of the tile matrix set, in metres of ETRS-TM35FIN.
const MATRIX_WEST: f64 = -548_576.0;
const MATRIX_NORTH: f64 = 8_388_608.0;
/// The metres of a pixel at zoom 0; every zoom halves it.
const ZOOM0_M: f64 = 8192.0;
/// The sharpest zoom of the open service (0.25 m) and the coarsest one worth drawing from (2 m).
const MAX_ZOOM: u32 = 15;
const MIN_ZOOM: u32 = 12;
/// The most tiles one map area may need: a larger area is read at a coarser zoom, as the open
/// service is meant for small use.
const MAX_TILES: u64 = 1600;
/// The size of a tile, in pixels.
const TILE_PX: u32 = 256;
/// The quality of the JPEG that is written.
const JPEG_QUALITY: u8 = 90;

/// MB the file service sends per km² (0.63 MB/km², as it states).
pub const HEIGHT_MB_PER_KM2: f64 = 0.7;
/// MB of the orthophoto per km² at zoom 15 (a tile of 14 KB holds 4 096 m²).
pub const ORTHOPHOTO_MB_PER_KM2: f64 = 3.5;

/// The first and the last tile of a row or a column of tiles.
type Span = (u32, u32);

/// The error of a service that answered something else than asked.
pub(crate) fn refused(url: &str, message: impl Into<String>) -> FetchError {
    FetchError::Http {
        url: url.to_string(),
        message: message.into(),
    }
}

/// The box of the request: the area plus a margin of two cells, on even metres, so that the
/// interpolation has its neighbours at the edge.
pub fn request_box(bbox: &BoundingBox) -> [i64; 4] {
    let margin = MARGIN_M;
    let down = |v: f64| ((v - margin) / SOURCE_PIXEL_M).floor() as i64 * SOURCE_PIXEL_M as i64;
    let up = |v: f64| ((v + margin) / SOURCE_PIXEL_M).ceil() as i64 * SOURCE_PIXEL_M as i64;
    [
        down(bbox.min_e),
        down(bbox.min_n),
        up(bbox.max_e),
        up(bbox.max_n),
    ]
}

/// The body of the request that starts the job for `area`.
pub fn execution_body(area: [i64; 4]) -> String {
    format!(
        "{{\"id\":\"{PROCESS}\",\"inputs\":{{\"boundingBoxInput\":[{},{},{},{}],\
         \"fileFormatInput\":\"TIFF\"}}}}",
        area[0], area[1], area[2], area[3]
    )
}

pub(crate) fn json(url: &str, bytes: &[u8]) -> Result<serde_json::Value, FetchError> {
    serde_json::from_slice(bytes).map_err(|e| {
        refused(
            url,
            format!(
                "no JSON in the answer ({e}): {}",
                one_line(
                    &String::from_utf8_lossy(&bytes[..bytes.len().min(300)]),
                    300
                )
            ),
        )
    })
}

/// Starts the job for `area` and returns its id.
fn start_job(fetcher: &dyn Fetcher, area: [i64; 4]) -> Result<String, FetchError> {
    let url = format!("{API}/processes/{PROCESS}/execution");
    let answer = fetcher.post_json(&url, &execution_body(area))?;
    let value = json(&url, &answer)?;
    value
        .get("jobID")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| refused(&url, "the answer names no job"))
}

/// Waits until the job is `successful`; a `failed` or `dismissed` job is an error. A question
/// the service answers with a server error is asked again ([`get_with_retries`]): the job goes on
/// meanwhile, and giving it up would start it anew on the next run.
pub(crate) fn wait_for_job(
    fetcher: &dyn Fetcher,
    job: &str,
    pause: Duration,
) -> Result<(), FetchError> {
    let url = format!("{API}/jobs/{job}");
    for _ in 0..POLL_MAX {
        let value = get_with_retries(fetcher, &url, |bytes| json(&url, bytes))?;
        match value.get("status").and_then(serde_json::Value::as_str) {
            Some("successful") => return Ok(()),
            Some(status @ ("failed" | "dismissed")) => {
                let why = value
                    .get("statusMessage")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("no reason given");
                return Err(refused(&url, format!("the job {status}: {why}")));
            }
            _ => sleep(pause),
        }
    }
    Err(refused(&url, "the job did not finish in time"))
}

/// The address of the file the job made.
fn result_path(fetcher: &dyn Fetcher, job: &str) -> Result<String, FetchError> {
    let url = format!("{API}/jobs/{job}/results");
    let value = get_with_retries(fetcher, &url, |bytes| json(&url, bytes))?;
    value
        .get("results")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r.get("path").and_then(serde_json::Value::as_str))
        .next()
        .map(str::to_string)
        .ok_or_else(|| refused(&url, "the job made no file"))
}

/// The terrain model as the file service sends it: 2 m cells, NaN where it has no height.
pub fn decode_model(bytes: &[u8], url: &str) -> Result<Raster<f32>, FetchError> {
    let mut raster = decode_float_tiff(bytes).map_err(|e| {
        refused(
            url,
            format!(
                "no height model in the file ({e}): {}",
                one_line(
                    &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
                    200
                )
            ),
        )
    })?;
    if (raster.grid.pixel_size - SOURCE_PIXEL_M).abs() > 1.0e-6 {
        return Err(refused(
            url,
            format!(
                "cells of {} m instead of {SOURCE_PIXEL_M} m",
                raster.grid.pixel_size
            ),
        ));
    }
    for z in &mut raster.data {
        if !z.is_finite() || *z < NO_DATA_BELOW {
            *z = f32::NAN;
        }
    }
    Ok(raster)
}

/// `source` on `grid`, bilinear between the centres of the four cells around each point of the
/// grid. A neighbour without a height is left out of the mean, so the model ends at the data and
/// not a cell before it; a point farther than half a cell outside the source has none.
pub fn onto(source: &Raster<f32>, grid: GridSpec) -> Raster<f32> {
    let src = source.grid;
    let mut out = Raster::filled(grid, f32::NAN);
    let (w, h) = (i64::from(src.width), i64::from(src.height));
    for y in 0..grid.height {
        let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
        let v = (src.north - n) / src.pixel_size - 0.5;
        for x in 0..grid.width {
            let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
            let u = (e - src.west) / src.pixel_size - 0.5;
            if u < -0.5 || v < -0.5 || u > w as f64 - 0.5 || v > h as f64 - 0.5 {
                continue;
            }
            let (i0, j0) = (u.floor() as i64, v.floor() as i64);
            let (fu, fv) = (u - i0 as f64, v - j0 as f64);
            let mut sum = 0.0_f64;
            let mut weight = 0.0_f64;
            for (di, dj, wt) in [
                (0, 0, (1.0 - fu) * (1.0 - fv)),
                (1, 0, fu * (1.0 - fv)),
                (0, 1, (1.0 - fu) * fv),
                (1, 1, fu * fv),
            ] {
                let (i, j) = (i0 + di, j0 + dj);
                if i < 0 || j < 0 || i >= w || j >= h {
                    continue;
                }
                let z = source.get(i as u32, j as u32);
                if z.is_finite() && wt > 0.0 {
                    sum += f64::from(z) * wt;
                    weight += wt;
                }
            }
            if weight > 0.0 {
                out.set(x, y, (sum / weight) as f32);
            }
        }
    }
    out
}

/// The terrain model over `bbox` on the 1 m grid of the area. An area without any height is an
/// error.
pub fn read_model(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    pause: Duration,
) -> Result<Raster<f32>, FetchError> {
    let area = request_box(bbox);
    let km2 = (area[2] - area[0]) as f64 * (area[3] - area[1]) as f64 / 1.0e6;
    if km2 > MAX_REQUEST_KM2 {
        return Err(refused(
            API,
            format!(
                "the map area of {km2:.0} km² is more than the {MAX_REQUEST_KM2:.0} km² the file \
                 service answers at once"
            ),
        ));
    }
    let job = start_job(fetcher, area)?;
    wait_for_job(fetcher, &job, pause)?;
    let path = result_path(fetcher, &job)?;
    let bytes = get_with_retries(fetcher, &path, |bytes| Ok(bytes.to_vec()))?;
    let source = decode_model(&bytes, &path)?;
    let model = onto(&source, GridSpec::covering(bbox, 1.0));
    if model.data.iter().all(|z| z.is_nan()) {
        return Err(refused(
            &path,
            "the terrain model holds no height inside the map area; it covers Finland only",
        ));
    }
    Ok(model)
}

/// [`read_model`] written as a Float32 GeoTIFF `out` with its world file. Offline, the model
/// stored at `out` is kept when it covers the area.
pub fn fetch_model(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<HeightModel, FetchError> {
    let names = ("terrain model (NLS)", "NLS korkeusmalli 2 m");
    store_model(mode, names, bbox, root, out, || {
        read_model(fetcher, bbox, Duration::from_secs(POLL_SECS))
    })
}

/// The metres of a pixel at `zoom`.
fn pixel_m(zoom: u32) -> f64 {
    ZOOM0_M / f64::from(1u32 << zoom)
}

/// The address of a tile.
pub fn tile_url(zoom: u32, col: u32, row: u32) -> String {
    format!("{TILES}/{zoom}/{row}/{col}.jpg")
}

/// The tiles (column range, row range, inclusive) that cover `bbox` at `zoom`.
fn tile_range(bbox: &BoundingBox, zoom: u32) -> (Span, Span) {
    let side = pixel_m(zoom) * f64::from(TILE_PX);
    let col = |e: f64| ((e - MATRIX_WEST) / side).floor().max(0.0) as u32;
    let row = |n: f64| ((MATRIX_NORTH - n) / side).floor().max(0.0) as u32;
    (
        (col(bbox.min_e), col(bbox.max_e - 1.0e-6)),
        (row(bbox.max_n), row(bbox.min_n + 1.0e-6)),
    )
}

fn tile_count(cols: Span, rows: Span) -> u64 {
    u64::from(cols.1 - cols.0 + 1) * u64::from(rows.1 - rows.0 + 1)
}

/// The sharpest zoom at which the area needs at most [`MAX_TILES`] tiles.
fn zoom_for(bbox: &BoundingBox) -> Option<(u32, Span, Span)> {
    (MIN_ZOOM..=MAX_ZOOM).rev().find_map(|zoom| {
        let (cols, rows) = tile_range(bbox, zoom);
        (tile_count(cols, rows) <= MAX_TILES).then_some((zoom, cols, rows))
    })
}

/// A tile the service answers as a JPEG of the right size; one it lacks is `None`.
fn fetch_tile(fetcher: &dyn Fetcher, url: &str) -> Result<Option<RgbImage>, FetchError> {
    let answer = get_with_retries(fetcher, url, |bytes| {
        let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
            .map_err(|e| refused(url, format!("not a JPEG ({e})")))?;
        if (image.width(), image.height()) != (TILE_PX, TILE_PX) {
            return Err(refused(
                url,
                format!(
                    "{} × {} pixels instead of {TILE_PX} × {TILE_PX}",
                    image.width(),
                    image.height()
                ),
            ));
        }
        Ok(image.to_rgb8())
    });
    match answer {
        Ok(image) => Ok(Some(image)),
        Err(FetchError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The orthophoto of `bbox` as `out` (JPEG) with its world file, joined from the tiles of the
/// open service. The tile matrix set is the grid of the map, so no pixel is resampled. Where the
/// service lacks a tile the image is white; returned is the share of it, in thousandths.
pub fn download_orthophoto(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<u32, FetchError> {
    let (zoom, cols, rows) = zoom_for(bbox).ok_or_else(|| {
        refused(
            TILES,
            format!("the map area needs more than {MAX_TILES} tiles even at zoom {MIN_ZOOM}"),
        )
    })?;
    let pixel = pixel_m(zoom);
    let mut tiles: HashMap<(u32, u32), RgbImage> = HashMap::new();
    for row in rows.0..=rows.1 {
        for col in cols.0..=cols.1 {
            if let Some(image) = fetch_tile(fetcher, &tile_url(zoom, col, row))? {
                tiles.insert((col, row), image);
            }
        }
    }
    if tiles.is_empty() {
        return Err(refused(
            TILES,
            "the open service has no orthophoto tile inside the map area; it covers Finland only",
        ));
    }
    // The pixels of the cut, counted from the north-west corner of the tile matrix set.
    let px_west = ((bbox.min_e - MATRIX_WEST) / pixel + 1.0e-6).floor();
    let px_east = ((bbox.max_e - MATRIX_WEST) / pixel - 1.0e-6).ceil();
    let px_north = ((MATRIX_NORTH - bbox.max_n) / pixel + 1.0e-6).floor();
    let px_south = ((MATRIX_NORTH - bbox.min_n) / pixel - 1.0e-6).ceil();
    let (width, height) = ((px_east - px_west) as u32, (px_south - px_north) as u32);
    let mut image = RgbImage::from_pixel(width, height, image::Rgb([255; 3]));
    let mut white = 0_u64;
    for y in 0..height {
        let py = px_north as u32 + y;
        for x in 0..width {
            let px = px_west as u32 + x;
            if let Some(tile) = tiles.get(&(px / TILE_PX, py / TILE_PX)) {
                image.put_pixel(x, y, *tile.get_pixel(px % TILE_PX, py % TILE_PX));
            } else {
                white += 1;
            }
        }
    }
    let grid = GridSpec {
        west: MATRIX_WEST + px_west * pixel,
        north: MATRIX_NORTH - px_north * pixel,
        pixel_size: pixel,
        width,
        height,
    };
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            image.as_raw(),
            width,
            height,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| refused(TILES, e.to_string()))?;
    write_inside(root, out, &jpeg)?;
    write_inside(
        root,
        &out.with_extension("jgw"),
        grid.world_file().as_bytes(),
    )?;
    Ok((white * 1000 / (u64::from(width) * u64::from(height))) as u32)
}

/// The rasters of the NLS: requested for the area and stored in the project folder.
pub struct NlsRasters {
    info: ProviderInfo,
}

impl NlsRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "nls-korkeusmalli-2m".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for NlsRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for NlsRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The orthophoto first, then the terrain model (required). The NLS publishes no surface
    /// model, so none is asked for: `derive` takes the highest returns of the point clouds
    /// instead (ADR 0281).
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (fetcher, mode) = (env.fetcher, env.mode);
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        // The tiles name no flight date; a stored image is renewed after 30 days.
        let flight = || None;
        let white = std::cell::Cell::new(0);
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("WMTS", "NLS", &flight, None),
            &|fetcher, bbox, root, out| {
                white.set(download_orthophoto(fetcher, bbox, root, out)?);
                Ok(())
            },
        )?;
        if white.get() > 0 {
            (env.progress)(freemapper_adapter_api::note!(
                "warning-orthophoto-gaps",
                percent = format!("{:.1}", f64::from(white.get()) / 10.0)
            ));
        }
        let root = project.dir().to_path_buf();
        (env.progress)(freemapper_adapter_api::note!(
            "progress-model-read",
            model = freemapper_adapter_api::note::model("terrain model (NLS)")
        ));
        let found = fetch_model(fetcher, mode, bbox, &root, &root.join(TERRAIN_RELPATH))?;
        warn_uncovered(
            env.progress,
            "terrain model (NLS)",
            found.uncovered_permille,
        );
        let records = project.records();
        *records.terrain = Some(height_record(
            env.mode,
            env.today,
            bbox,
            &found,
            records.terrain,
        ));
        *records.surface = None;
        project.save()?;
        Ok(())
    }

    /// The area at the sizes the services answer: the model as Float32 on 1 m, the orthophoto
    /// as JPEG.
    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.map_bbox;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let item = |what: &str, per_km2: f64, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes: km2 * per_km2,
            cached: false,
            part,
            store: Store::Project,
        };
        vec![
            item("NLS terrain model (2 m)", HEIGHT_MB_PER_KM2, Part::Terrain),
            item("NLS orthophoto", ORTHOPHOTO_MB_PER_KM2, Part::Orthophoto),
        ]
    }

    /// Everything lies in the project folder, but the surface model: the NLS publishes none, so
    /// the highest returns of the point clouds stand for it (as in Sweden, ADR 0255); the nDSM
    /// is missing where the project records no point cloud.
    fn derive_inputs(
        &self,
        _env: &DeriveEnv<'_>,
        _stored: &StoredRasters<'_>,
        _area: &RasterArea,
    ) -> DeriveInputs {
        DeriveInputs {
            dsm: Some(Ok(HeightInput::PointClouds)),
            ..DeriveInputs::stored()
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freemapper_adapter_api::error::AdapterError;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::project::{RasterProject, RasterRecords};
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::Crs;
    use freemapper_sources::float_tiff::encode_float_geotiff;
    use std::path::PathBuf;

    /// 100 m in the suburb of Helsinki the service was probed at, whole metres of TM35FIN.
    pub(crate) fn area() -> BoundingBox {
        BoundingBox {
            min_e: 385_000.0,
            min_n: 6_672_000.0,
            max_e: 385_100.0,
            max_n: 6_672_100.0,
        }
    }

    /// The file of the service for `request_box(area())`: 2 m cells of a slope, with one cell
    /// without a height.
    fn model_file() -> Vec<u8> {
        let [w, s, e, n] = request_box(&area());
        let grid = GridSpec {
            west: w as f64,
            north: n as f64,
            pixel_size: 2.0,
            width: ((e - w) / 2) as u32,
            height: ((n - s) / 2) as u32,
        };
        let mut raster = Raster::filled(grid, 0.0_f32);
        for y in 0..grid.height {
            for x in 0..grid.width {
                raster.set(x, y, 10.0 + 0.5 * x as f32);
            }
        }
        raster.set(0, 0, -9999.0);
        encode_float_geotiff(&raster).unwrap()
    }

    fn insert_job(fetcher: &MapFetcher, status: &str) {
        fetcher.insert(
            &format!("{API}/processes/{PROCESS}/execution"),
            br#"{"jobID":"j1","status":"accepted"}"#.to_vec(),
        );
        fetcher.insert(
            &format!("{API}/jobs/j1"),
            format!(
                "{{\"jobID\":\"j1\",\"status\":\"{status}\",\"statusMessage\":\"no more room\"}}"
            )
            .into_bytes(),
        );
        fetcher.insert(
            &format!("{API}/jobs/j1/results"),
            br#"{"results":[{"path":"https://avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu/dl/v1/j1/korkeusmalli_2m.tif","format":"TIFF"},{"zipPath":"https://x.example/zip"}]}"#.to_vec(),
        );
    }

    const FILE: &str = "https://avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu/dl/v1/j1/korkeusmalli_2m.tif";

    /// A fetcher that answers a POST of JSON as the service does, and a GET from a map.
    struct JobFetcher(MapFetcher);

    impl Fetcher for JobFetcher {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.0.get(url)
        }

        fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
            assert!(url.ends_with("/execution"), "{url}");
            assert!(
                body.contains("\"boundingBoxInput\":[384996,6671996,385104,6672104]"),
                "{body}"
            );
            self.0.get(url)
        }
    }

    #[test]
    fn the_box_has_a_margin_of_two_cells_on_even_metres() {
        assert_eq!(
            request_box(&area()),
            [384_996, 6_671_996, 385_104, 6_672_104]
        );
        let odd = BoundingBox {
            min_e: 385_001.3,
            min_n: 6_672_000.0,
            max_e: 385_100.2,
            max_n: 6_672_099.9,
        };
        assert_eq!(request_box(&odd), [384_996, 6_671_996, 385_106, 6_672_104]);
    }

    #[test]
    fn the_body_names_the_process_the_box_and_the_format() {
        assert_eq!(
            execution_body([1, 2, 3, 4]),
            "{\"id\":\"korkeusmalli_2m_bbox\",\"inputs\":{\"boundingBoxInput\":[1,2,3,4],\
             \"fileFormatInput\":\"TIFF\"}}"
        );
    }

    #[test]
    fn the_model_is_read_through_a_job_and_lies_on_the_one_metre_grid() {
        let map = MapFetcher::default();
        insert_job(&map, "successful");
        map.insert(FILE, model_file());
        let model = read_model(&JobFetcher(map), &area(), Duration::ZERO).unwrap();
        assert_eq!(model.grid, GridSpec::covering(&area(), 1.0));
        assert_eq!((model.grid.width, model.grid.height), (100, 100));
        // The slope rises half a metre per 2 m cell, and the cell without a height is left out of
        // the mean, so no cell of the area is NaN.
        assert!(model.data.iter().all(|z| z.is_finite()));
        let west = model.get(0, 50);
        let east = model.get(99, 50);
        assert!(east > west, "{west} {east}");
        // Between two cell centres (x = 1 and 3 m) the height is the mean of the two.
        let (a, b, between) = (model.get(0, 0), model.get(1, 0), model.get(2, 0));
        assert!(between > a.min(b) - 1.0e-3, "{a} {b} {between}");
    }

    /// A fetcher whose first answer to each address of a job is a server error.
    pub(crate) struct Stumbling<F> {
        pub(crate) inner: F,
        pub(crate) asked: std::cell::RefCell<std::collections::HashSet<String>>,
    }

    impl<F: Fetcher> Fetcher for Stumbling<F> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            if url.contains("/jobs/") && self.asked.borrow_mut().insert(url.to_string()) {
                return Err(FetchError::Http {
                    url: url.to_string(),
                    message: "http status: 502".to_string(),
                });
            }
            self.inner.get(url)
        }

        fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
            self.inner.post_json(url, body)
        }
    }

    /// One server error while the job is asked for its state or its file does not lose the job:
    /// the question is asked again, as every other request of the adapter is.
    #[test]
    fn a_server_error_while_the_job_is_asked_does_not_lose_it() {
        let map = MapFetcher::default();
        insert_job(&map, "successful");
        map.insert(FILE, model_file());
        let fetcher = Stumbling {
            inner: JobFetcher(map),
            asked: Default::default(),
        };
        let model = read_model(&fetcher, &area(), Duration::ZERO).unwrap();
        assert_eq!(model.grid.pixel_size, 1.0);
        assert_eq!(fetcher.asked.borrow().len(), 2, "the state and the result");
    }

    #[test]
    fn a_failed_job_is_an_error_that_gives_the_reason() {
        let map = MapFetcher::default();
        insert_job(&map, "failed");
        let error = read_model(&JobFetcher(map), &area(), Duration::ZERO)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("failed") && error.contains("no more room"),
            "{error}"
        );
    }

    #[test]
    fn an_answer_without_a_job_or_without_a_file_is_an_error() {
        let map = MapFetcher::default();
        map.insert(
            &format!("{API}/processes/{PROCESS}/execution"),
            b"<html>maintenance</html>".to_vec(),
        );
        let error = read_model(&JobFetcher(map), &area(), Duration::ZERO)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("no JSON") && error.contains("maintenance"),
            "{error}"
        );
    }

    #[test]
    fn an_area_beyond_the_limit_of_the_service_is_refused_before_a_request() {
        let big = BoundingBox {
            min_e: 300_000.0,
            min_n: 6_600_000.0,
            max_e: 320_000.0,
            max_n: 6_620_000.0,
        };
        let error = read_model(&MapFetcher::default(), &big, Duration::ZERO)
            .unwrap_err()
            .to_string();
        assert!(error.contains("400 km²"), "{error}");
    }

    #[test]
    fn a_file_that_is_no_model_or_has_other_cells_is_an_error_that_says_so() {
        let error = decode_model(b"<html>nope</html>", "u")
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("no height model") && error.contains("nope"),
            "{error}"
        );
        let grid = GridSpec {
            west: 0.0,
            north: 4.0,
            pixel_size: 1.0,
            width: 4,
            height: 4,
        };
        let bytes = encode_float_geotiff(&Raster::filled(grid, 1.0_f32)).unwrap();
        let error = decode_model(&bytes, "u").unwrap_err().to_string();
        assert!(error.contains("cells of 1 m instead of 2 m"), "{error}");
    }

    #[test]
    fn what_the_service_marks_as_no_data_is_nan_and_interpolation_skips_it() {
        let source = decode_model(&model_file(), "u").unwrap();
        assert!(source.get(0, 0).is_nan());
        assert!(source.get(1, 1).is_finite());
        let on = onto(&source, GridSpec::covering(&area(), 1.0));
        assert!(on.data.iter().all(|z| z.is_finite()));
        // A grid wholly outside the source has no height.
        let far = GridSpec {
            west: 0.0,
            north: 100.0,
            pixel_size: 1.0,
            width: 10,
            height: 10,
        };
        assert!(onto(&source, far).data.iter().all(|z| z.is_nan()));
    }

    /// A source of 3 × 3 cells of 2 m whose height is `10 + 4 i + 8 j` at the centre of cell
    /// (`i`, `j`), counted from the north-west corner (0, 6).
    fn slope_source() -> Raster<f32> {
        let grid = GridSpec {
            west: 0.0,
            north: 6.0,
            pixel_size: 2.0,
            width: 3,
            height: 3,
        };
        let mut raster = Raster::filled(grid, 0.0_f32);
        for j in 0..3 {
            for i in 0..3 {
                raster.set(i, j, 10.0 + 4.0 * i as f32 + 8.0 * j as f32);
            }
        }
        raster
    }

    /// The 1 m grid whose centres are the whole metres -1 to 7 in both directions.
    fn wide_grid() -> GridSpec {
        GridSpec {
            west: -1.5,
            north: 7.5,
            pixel_size: 1.0,
            width: 9,
            height: 9,
        }
    }

    #[test]
    fn interpolation_is_exact_on_a_slope_and_ends_at_the_edge_of_the_data() {
        let on = onto(&slope_source(), wide_grid());
        for y in 0..9_u32 {
            for x in 0..9_u32 {
                let e = f64::from(x) - 1.0;
                let n = 7.0 - f64::from(y);
                let got = on.get(x, y);
                if !(0.0..=6.0).contains(&e) || !(0.0..=6.0).contains(&n) {
                    assert!(got.is_nan(), "({e}, {n}) is outside: {got}");
                    continue;
                }
                // Cell units; at the edge only the cells that exist count, so the height
                // stays that of the outermost centre.
                let u = (e / 2.0 - 0.5).clamp(0.0, 2.0);
                let v = ((6.0 - n) / 2.0 - 0.5).clamp(0.0, 2.0);
                let want = 10.0 + 4.0 * u + 8.0 * v;
                assert!(
                    (f64::from(got) - want).abs() < 1.0e-4,
                    "({e}, {n}): {got} {want}"
                );
            }
        }
    }

    #[test]
    fn a_half_metre_grid_ends_half_a_cell_beyond_the_data() {
        // Centres at -1.0, -0.75, … 7.0 in both directions.
        let grid = GridSpec {
            west: -1.125,
            north: 7.125,
            pixel_size: 0.25,
            width: 33,
            height: 33,
        };
        let on = onto(&slope_source(), grid);
        for y in 0..33_u32 {
            for x in 0..33_u32 {
                let e = -1.0 + 0.25 * f64::from(x);
                let n = 7.0 - 0.25 * f64::from(y);
                let got = on.get(x, y);
                if !(0.0..=6.0).contains(&e) || !(0.0..=6.0).contains(&n) {
                    assert!(got.is_nan(), "({e}, {n}) is outside: {got}");
                    continue;
                }
                let u = (e / 2.0 - 0.5).clamp(0.0, 2.0);
                let v = ((6.0 - n) / 2.0 - 0.5).clamp(0.0, 2.0);
                let want = 10.0 + 4.0 * u + 8.0 * v;
                assert!(
                    (f64::from(got) - want).abs() < 1.0e-4,
                    "({e}, {n}): {got} {want}"
                );
            }
        }
    }

    #[test]
    fn an_area_ending_on_a_tile_edge_needs_no_tile_beyond_it() {
        let side = 64.0;
        let bbox = BoundingBox {
            min_e: MATRIX_WEST + 14_587.0 * side,
            max_e: MATRIX_WEST + 14_588.0 * side,
            min_n: MATRIX_NORTH - 26_821.0 * side,
            max_n: MATRIX_NORTH - 26_820.0 * side,
        };
        assert_eq!(tile_range(&bbox, 15), ((14_587, 14_587), (26_820, 26_820)));
    }

    #[test]
    fn a_cell_without_a_height_is_left_out_of_the_mean_and_alone_it_gives_none() {
        let mut source = slope_source();
        source.set(1, 1, f32::NAN);
        let on = onto(&source, wide_grid());
        // At (2, 4) the four cells around weigh a quarter each: 10, 14, 18 and the missing 22.
        assert!((on.get(3, 3) - 14.0).abs() < 1.0e-4, "{}", on.get(3, 3));
        // At the centre of the cell without a height there is nothing to take.
        assert!(on.get(4, 4).is_nan());
    }

    #[test]
    fn tiles_are_counted_with_both_ends() {
        assert_eq!(tile_count((3, 5), (2, 2)), 3);
        assert_eq!(tile_count((3, 3), (7, 9)), 3);
        assert_eq!(tile_count((0, 1), (0, 1)), 4);
    }

    #[test]
    fn minus_one_thousand_is_a_height_and_below_it_is_none() {
        let grid = GridSpec {
            west: 0.0,
            north: 4.0,
            pixel_size: 2.0,
            width: 2,
            height: 2,
        };
        let mut raster = Raster::filled(grid, 5.0_f32);
        raster.set(0, 0, -1000.0);
        raster.set(1, 0, -1000.5);
        let source = decode_model(&encode_float_geotiff(&raster).unwrap(), "u").unwrap();
        assert_eq!(source.get(0, 0), -1000.0);
        assert!(source.get(1, 0).is_nan());
        assert_eq!(source.get(0, 1), 5.0);
    }

    #[test]
    fn an_area_of_exactly_the_limit_is_asked_and_one_beyond_it_is_not() {
        // The box has a margin of two cells (4 m) on each side: 9 992 m become 10 000 m, 100 km².
        let exact = BoundingBox {
            min_e: 300_000.0,
            min_n: 6_600_000.0,
            max_e: 309_992.0,
            max_n: 6_609_992.0,
        };
        let error = read_model(&MapFetcher::default(), &exact, Duration::ZERO)
            .unwrap_err()
            .to_string();
        assert!(!error.contains("km²"), "{error}");
    }

    #[test]
    fn the_model_is_stored_online_and_needed_offline() {
        let map = MapFetcher::default();
        insert_job(&map, "successful");
        map.insert(FILE, model_file());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("terrain.tif");
        let fetcher = JobFetcher(map);
        // Offline with nothing stored is an error.
        assert!(fetch_model(&fetcher, FetchMode::Offline, &area(), dir.path(), &out).is_err());
        fetch_model(&fetcher, FetchMode::Online, &area(), dir.path(), &out).unwrap();
        assert!(out.exists());
        fetch_model(&fetcher, FetchMode::Offline, &area(), dir.path(), &out).unwrap();
    }

    #[test]
    fn the_tile_grid_is_that_of_the_map_with_a_quarter_metre_at_zoom_15() {
        assert_eq!(pixel_m(15), 0.25);
        assert_eq!(pixel_m(14), 0.5);
        // Tiles of 64 m a side.
        let (cols, rows) = tile_range(&area(), 15);
        assert_eq!(cols, (14_587, 14_588));
        assert_eq!(rows, (26_820, 26_821));
        assert_eq!(
            tile_url(15, 14_587, 26_820),
            "https://avoin-karttakuva.maanmittauslaitos.fi/avoin/wmts/1.0.0/ortokuva/default/\
             ETRS-TM35FIN/15/26820/14587.jpg"
        );
        // A small area is read at the sharpest zoom, a large one at a coarser one.
        assert_eq!(zoom_for(&area()).unwrap().0, 15);
        let big = BoundingBox {
            min_e: 380_000.0,
            min_n: 6_670_000.0,
            max_e: 384_000.0,
            max_n: 6_674_000.0,
        };
        let zoom = zoom_for(&big).unwrap().0;
        assert!(zoom < 15, "{zoom}");
    }

    fn tile(rgb: [u8; 3]) -> Vec<u8> {
        let image = RgbImage::from_pixel(TILE_PX, TILE_PX, image::Rgb(rgb));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
            .encode(
                image.as_raw(),
                TILE_PX,
                TILE_PX,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        jpeg
    }

    #[test]
    fn the_orthophoto_is_cut_from_the_tiles_on_the_grid_of_the_map() {
        let fetcher = MapFetcher::default();
        let (cols, rows) = tile_range(&area(), 15);
        for row in rows.0..=rows.1 {
            for col in cols.0..=cols.1 {
                // The western tiles red, the eastern ones green; the northern ones blue added.
                let blue = if row == rows.0 { 250 } else { 0 };
                let rgb = if col == cols.0 {
                    [250, 0, blue]
                } else {
                    [0, 250, blue]
                };
                fetcher.insert(&tile_url(15, col, row), tile(rgb));
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("orthophoto.jpg");
        download_orthophoto(&fetcher, &area(), dir.path(), &out).unwrap();
        let image = image::open(&out).unwrap().to_rgb8();
        // 100 m at 0.25 m.
        assert_eq!((image.width(), image.height()), (400, 400));
        let world = std::fs::read_to_string(out.with_extension("jgw")).unwrap();
        let lines: Vec<f64> = world.lines().map(|l| l.trim().parse().unwrap()).collect();
        assert_eq!(lines[0], 0.25);
        // The centre of the first pixel is a half pixel inside the north-west corner of the area.
        assert!((lines[4] - (385_000.0 + 0.125)).abs() < 1.0e-6, "{lines:?}");
        assert!(
            (lines[5] - (6_672_100.0 - 0.125)).abs() < 1.0e-6,
            "{lines:?}"
        );
        // The boundary between the tile columns lies at 64 m * 14595 - 548576 = 385 504? it lies
        // where the matrix says: the left of it is red and the right of it green.
        let boundary = MATRIX_WEST + f64::from(cols.0 + 1) * 64.0;
        let x = ((boundary - 385_000.0) / 0.25) as u32;
        assert!(image.get_pixel(x - 2, 10)[0] > 200);
        assert!(image.get_pixel(x + 2, 10)[1] > 200);
        // The same holds for the rows: north of the boundary the tiles are blue, south of it not.
        let north = MATRIX_NORTH - f64::from(rows.0 + 1) * 64.0;
        let y = ((6_672_100.0 - north) / 0.25) as u32;
        assert!(image.get_pixel(10, y - 2)[2] > 200);
        assert!(image.get_pixel(10, y + 2)[2] < 50);
    }

    #[test]
    fn a_missing_tile_is_white_and_its_share_is_counted() {
        let fetcher = MapFetcher::default();
        let (cols, rows) = tile_range(&area(), 15);
        for row in rows.0..=rows.1 {
            fetcher.insert(&tile_url(15, cols.0, row), tile([250, 0, 0]));
        }
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("orthophoto.jpg");
        let white = download_orthophoto(&fetcher, &area(), dir.path(), &out).unwrap();
        let boundary = MATRIX_WEST + f64::from(cols.0 + 1) * 64.0;
        let expected = (385_100.0 - boundary) / 100.0 * 1000.0;
        assert!((f64::from(white) - expected).abs() <= 1.0, "{white}");
        let image = image::open(&out).unwrap().to_rgb8();
        assert!(image.get_pixel(399, 200).0.iter().all(|v| *v > 240));
        for col in cols.0..=cols.1 {
            for row in rows.0..=rows.1 {
                fetcher.insert(&tile_url(15, col, row), tile([250, 0, 0]));
            }
        }
        let whole = download_orthophoto(&fetcher, &area(), dir.path(), &out).unwrap();
        assert_eq!(whole, 0);
    }

    #[test]
    fn an_area_without_any_tile_is_an_error_that_names_the_country() {
        let dir = tempfile::tempdir().unwrap();
        let error = download_orthophoto(
            &MapFetcher::default(),
            &area(),
            dir.path(),
            &dir.path().join("o.jpg"),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("covers Finland only"), "{error}");
    }

    /// What a fetch leaves and says when the service has the orthophoto up to the column
    /// `last_col` (all of it without one).
    fn fetched(
        last_col: Option<u32>,
    ) -> (
        tempfile::TempDir,
        TestProject,
        Vec<freemapper_adapter_api::note::Note>,
    ) {
        use freemapper_adapter_api::cache::CacheDir;
        let map = MapFetcher::default();
        insert_job(&map, "successful");
        map.insert(FILE, model_file());
        let (cols, rows) = tile_range(&area(), 15);
        for row in rows.0..=rows.1 {
            for col in cols.0..=last_col.unwrap_or(cols.1) {
                map.insert(&tile_url(15, col, row), tile([10, 120, 10]));
            }
        }
        let fetcher = JobFetcher(map);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let mut project = TestProject {
            dir: scratch.path().to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            // A model of an earlier run does not stay: the project has none now.
            surface: Some(WcsRecord {
                source: None,
                fetched: today,
                bbox: [0.0; 4],
                date: None,
            }),
        };
        let regions = freemapper_adapter_api::registry::Registry::default();
        let lines = std::cell::RefCell::new(Vec::new());
        let mut progress = |note: freemapper_adapter_api::note::Note| lines.borrow_mut().push(note);
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today,
            skip_surface: false,
            progress: &mut progress,
        };
        NlsRasters::new()
            .fetch(&mut env, &mut project, &area())
            .unwrap();
        (scratch, project, lines.into_inner())
    }

    #[test]
    fn a_fetch_names_the_gaps_of_the_orthophoto() {
        let (_scratch, project, notes) = fetched(Some(tile_range(&area(), 15).0.0));
        assert!(project.orthophoto.is_some());
        assert!(
            notes.iter().any(|n| n.id() == "warning-orthophoto-gaps"),
            "{notes:?}"
        );
    }

    #[test]
    fn a_fetch_stores_the_terrain_and_asks_for_no_surface_model() {
        let (scratch, project, lines) = fetched(None);
        let lines = std::cell::RefCell::new(lines);
        assert!(scratch.path().join(TERRAIN_RELPATH).exists());
        assert!(project.terrain.as_ref().unwrap().covers(&area()));
        assert!(project.orthophoto.is_some());
        assert!(project.surface.is_none());
        assert!(
            lines
                .borrow()
                .iter()
                .all(|n| n.id() != "warning-terrain-area-uncovered")
        );
        // No warning about a missing surface model: the point clouds stand for it.
        assert!(
            lines
                .borrow()
                .iter()
                .all(|n| !format!("{n:?}").contains("warning")),
            "{:?}",
            lines.borrow()
        );
    }

    #[test]
    fn a_terrain_with_gaps_is_stored_with_a_warning() {
        use freemapper_adapter_api::cache::CacheDir;
        let map = MapFetcher::default();
        insert_job(&map, "successful");
        let mut model = decode_float_tiff(&model_file()).unwrap();
        for y in 0..model.grid.height / 2 {
            for x in 0..model.grid.width {
                model.set(x, y, -9999.0);
            }
        }
        map.insert(FILE, encode_float_geotiff(&model).unwrap());
        let (cols, rows) = tile_range(&area(), 15);
        for row in rows.0..=rows.1 {
            for col in cols.0..=cols.1 {
                map.insert(&tile_url(15, col, row), tile([10, 120, 10]));
            }
        }
        let fetcher = JobFetcher(map);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let mut project = TestProject {
            dir: scratch.path().to_path_buf(),
            tiles: Vec::new(),
            ndsm_tiles: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let regions = freemapper_adapter_api::registry::Registry::default();
        let lines = std::cell::RefCell::new(Vec::new());
        let mut progress = |note: freemapper_adapter_api::note::Note| lines.borrow_mut().push(note);
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today,
            skip_surface: false,
            progress: &mut progress,
        };
        NlsRasters::new()
            .fetch(&mut env, &mut project, &area())
            .unwrap();
        assert!(project.terrain.is_some());
        assert!(
            lines
                .borrow()
                .iter()
                .any(|n| n.id() == "warning-terrain-area-uncovered"),
            "{:?}",
            lines.borrow()
        );
    }

    #[test]
    fn the_surface_model_of_derive_is_the_point_clouds() {
        use freemapper_adapter_api::cache::CacheDir;
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let regions = freemapper_adapter_api::registry::Registry::default();
        let stored = StoredRasters {
            tiles: &[],
            ndsm_tiles: &[],
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let inputs = NlsRasters::new().derive_inputs(
            &DeriveEnv {
                regions: &regions,
                cache: &cache,
            },
            &stored,
            &RasterArea {
                bbox: area(),
                region_bbox: RegionBox::in_region_crs(area()),
            },
        );
        assert!(matches!(inputs.dsm, Some(Ok(HeightInput::PointClouds))));
        // The terrain and the orthophoto lie in the project folder.
        assert!(matches!(inputs.dtm, Ok(HeightInput::Stored)));
        assert!(matches!(
            inputs.orthophoto,
            Ok(freemapper_adapter_api::rasters::OrthophotoInput::Image)
        ));
    }

    #[test]
    fn the_estimate_counts_the_square_kilometres_of_the_area() {
        let bbox = BoundingBox {
            min_e: 380_000.0,
            min_n: 6_670_000.0,
            max_e: 382_000.0,
            max_n: 6_673_000.0,
        };
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().join("cache"));
        let items = NlsRasters::new().estimate(
            &EstimateArea {
                region_bbox: RegionBox::in_region_crs(bbox),
                map_bbox: bbox,
                today: chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        // 2 km × 3 km = 6 km².
        assert_eq!(items.len(), 2);
        let mb = |part: Part| items.iter().find(|i| i.part == part).unwrap().megabytes;
        assert!((mb(Part::Terrain) - 4.2).abs() < 1.0e-9);
        assert!((mb(Part::Orthophoto) - 21.0).abs() < 1.0e-9);
    }

    /// A project of a 100 m square in memory, for the tests of the adapter.
    pub(crate) struct TestProject {
        pub(crate) dir: PathBuf,
        pub(crate) tiles: Vec<TileRecord>,
        pub(crate) ndsm_tiles: Vec<NdsmRecord>,
        pub(crate) orthophoto: Option<WmsRecord>,
        pub(crate) terrain: Option<WcsRecord>,
        pub(crate) surface: Option<WcsRecord>,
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
            RegionBox::in_region_crs(area())
        }

        fn crs(&self) -> Crs {
            Crs::Utm35
        }
    }
}
