// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Trentino from the province: the terrain and surface model of the LiDAR flight of
//! 2014 as ASCII grids of 0.5 m, one file per 500 m (8 MB, not compressed), and the orthophoto of
//! 2015 from its WMS (ADR 0325). The files are kept in the cache at 1 m. A file name follows from
//! its south-west corner in ETRS89 / UTM 32N, so there is no index to ask; where no file is, the
//! server answers 404.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, write_cache_file};
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::asc::read_asc;
use freemapper_sources::float_tiff::{decode_float_tiff, encode_float_geotiff, require_stored};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_wms_orthophoto, write_heights,
};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

/// The id of the provider.
pub const PROVIDER: &str = "pat";

/// The download folders of the province.
pub const FILES: &str = "https://siatservices.provincia.tn.it/stemdata";

/// The WMS with the orthophoto of 2015.
pub const WMS: &str = "https://siat.provincia.tn.it/geoserver/wms";

/// The side of a file in metres.
const SHEET_M: i64 = 500;
/// MB of one file, as it is downloaded.
const SHEET_MB: f64 = 8.0;
/// MB of the orthophoto per km², as it is downloaded.
const ORTHOPHOTO_MB_PER_KM2: f64 = 8.0;

/// A model of the province.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Terrain,
    Surface,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "terrain model (Provincia autonoma di Trento DTM 2014)",
            Self::Surface => "surface model (Provincia autonoma di Trento DSM 2014)",
        }
    }

    /// The folder in the cache.
    fn dir(self) -> &'static str {
        match self {
            Self::Terrain => "dtm",
            Self::Surface => "dsm",
        }
    }
}

fn refused(url: &str, message: impl Into<String>) -> FetchError {
    FetchError::Http {
        url: url.to_string(),
        message: message.into(),
    }
}

/// The name of the sheet with the south-west corner `(east, north)`.
pub fn sheet_name(east: i64, north: i64) -> String {
    format!("5h{:04}{:05}", east / 100, north / 100)
}

/// The south-west corners of the sheets under `bbox`.
pub fn sheets_under(bbox: &BoundingBox) -> Vec<(i64, i64)> {
    let from = |v: f64| (v / SHEET_M as f64).floor() as i64;
    let to = |v: f64| (v / SHEET_M as f64).ceil() as i64;
    (from(bbox.min_n)..to(bbox.max_n))
        .flat_map(|n| (from(bbox.min_e)..to(bbox.max_e)).map(move |e| (e * SHEET_M, n * SHEET_M)))
        .collect()
}

/// The address of a sheet.
pub fn file_url(model: Model, sheet: &str) -> String {
    let (folder, suffix) = match model {
        Model::Terrain => ("2014_lidar_dtm_asc", "DTM"),
        Model::Surface => ("2014_lidar_dsmfirst_asc", "DSMFirst"),
    };
    format!("{FILES}/{folder}/{sheet}_{suffix}.asc")
}

/// A file of 0.5 m cells as cells of 1 m: the mean of the cells with a height.
fn at_one_metre(fine: &Raster<f32>) -> Raster<f32> {
    let grid = GridSpec {
        pixel_size: fine.grid.pixel_size * 2.0,
        width: fine.grid.width / 2,
        height: fine.grid.height / 2,
        ..fine.grid
    };
    let mut out = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let (sum, count) = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .into_iter()
                .map(|(dx, dy)| fine.get(2 * x + dx, 2 * y + dy))
                .filter(|z| z.is_finite())
                .fold((0.0, 0u8), |(sum, count), z| (sum + z, count + 1));
            if count > 0 {
                out.set(x, y, sum / f32::from(count));
            }
        }
    }
    out
}

/// Where a sheet is kept in the cache.
fn cache_path(cache: &CacheDir, model: Model, sheet: &str) -> PathBuf {
    cache
        .provider_dir(PROVIDER)
        .join(model.dir())
        .join(format!("{sheet}.tif"))
}

/// One sheet at 1 m, from the cache or downloaded into it; `None` where the province has none.
fn read_sheet(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    model: Model,
    sheet: &str,
    progress: &mut dyn FnMut(Note),
) -> Result<Option<Raster<f32>>, FetchError> {
    let path = cache_path(cache, model, sheet);
    if let Ok(bytes) = std::fs::read(&path) {
        return decode_float_tiff(&bytes).map(Some).map_err(|e| {
            let _ = std::fs::remove_file(&path);
            refused(FILES, format!("a damaged file in the cache, removed: {e}"))
        });
    }
    let url = file_url(model, sheet);
    progress(freemapper_adapter_api::note!(
        "progress-model-read",
        model = freemapper_adapter_api::note::model(&format!("{} {sheet}", model.label()))
    ));
    let read = get_with_retries(fetcher, &url, |bytes| {
        Ok(read_asc(bytes).map_err(|e| refused(&url, format!("not a height model: {e}"))))
    });
    let fine = match read {
        Ok(fine) => fine?,
        Err(FetchError::NotFound(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    let coarse = at_one_metre(&fine);
    let bytes = encode_float_geotiff(&coarse).map_err(|e| refused(&url, e.to_string()))?;
    write_cache_file(&path, &bytes)?;
    Ok(Some(coarse))
}

/// The heights of `model` over `bbox` on its 1 m grid, NaN where no file has a height.
pub fn read_model(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    model: Model,
    bbox: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) -> Result<Raster<f32>, FetchError> {
    let mut all = Raster::filled(GridSpec::covering(bbox, 1.0), f32::NAN);
    for (east, north) in sheets_under(bbox) {
        let Some(sheet) = read_sheet(fetcher, cache, model, &sheet_name(east, north), progress)?
        else {
            continue;
        };
        all.paste(&sheet)
            .map_err(|e| refused(FILES, e.to_string()))?;
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(refused(
            FILES,
            format!(
                "no {} for the map area: the province has no file there",
                match model {
                    Model::Terrain => "terrain model",
                    Model::Surface => "surface model",
                }
            ),
        ));
    }
    Ok(all)
}

/// The rasters of the province.
pub struct PatRasters {
    info: ProviderInfo,
}

impl PatRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "pat-dtm".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for PatRasters {
    fn default() -> Self {
        Self::new()
    }
}

/// The orthophoto of the province.
fn orthophoto() -> OrthophotoSource {
    OrthophotoSource::Wms(WmsService {
        url: Cow::Borrowed(WMS),
        layer: Cow::Borrowed("stem:ecw-rgb-2015"),
        crs: Crs::Utm32,
        extra: Cow::Borrowed(""),
        max_px: 2048,
    })
}

impl RasterBackend for PatRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The orthophoto, then the terrain model (required) and the surface model.
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (fetcher, mode, cache) = (env.fetcher, env.mode, env.cache);
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        fetch_wms_orthophoto(
            env,
            project,
            bbox,
            (
                &orthophoto(),
                "Provincia autonoma di Trento",
                &|| Some("2015".to_string()),
                None,
            ),
        )?;
        let root = project.dir().to_path_buf();
        fetch_area_heights(
            env,
            project,
            bbox,
            Within::MapArea,
            (Model::Terrain.label(), Model::Surface.label()),
            &mut |surface, out: &Path, progress: &mut dyn FnMut(Note)| {
                let model = if surface {
                    Model::Surface
                } else {
                    Model::Terrain
                };
                if mode == FetchMode::Offline {
                    let grid = GridSpec::covering(bbox, 1.0);
                    require_stored(out, &grid.bounds(), model.label())?;
                    return Ok(HeightModel::default());
                }
                let heights = read_model(fetcher, cache, model, bbox, progress)?;
                write_heights(&heights, &root, out, model.label())
            },
            &mut |_, _, _, _| {},
        )
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.map_bbox;
        let sheets = sheets_under(b);
        let model = |what: &str, model: Model, part| {
            let missing = sheets
                .iter()
                .filter(|(e, n)| !cache_path(env.cache, model, &sheet_name(*e, *n)).exists())
                .count();
            EstimateItem {
                what: what.to_string(),
                megabytes: (missing.max(1) as f64) * SHEET_MB,
                cached: missing == 0,
                part,
                store: Store::Cache,
            }
        };
        vec![
            model(
                "Provincia autonoma di Trento terrain model (DTM)",
                Model::Terrain,
                Part::Terrain,
            ),
            EstimateItem {
                what: "Provincia autonoma di Trento orthophoto".to_string(),
                megabytes: b.width() * b.height() / 1.0e6 * ORTHOPHOTO_MB_PER_KM2,
                cached: false,
                part: Part::Orthophoto,
                store: Store::Project,
            },
            model(
                "Provincia autonoma di Trento surface model (DSM)",
                Model::Surface,
                Part::Surface,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;

    /// A file of the province: 1000 x 1000 cells of 0.5 m, all of height `z`.
    fn asc(east: i64, north: i64, z: f32) -> Vec<u8> {
        let mut text = format!(
            "NCOLS 1000\nNROWS 1000\nXLLCENTER {east}.25\nYLLCENTER {north}.25\nCELLSIZE 0.5\n\
             NODATA_VALUE -9999.0\n"
        );
        let row = format!("{z} ").repeat(1000);
        for _ in 0..1000 {
            text.push_str(&row);
            text.push('\n');
        }
        text.into_bytes()
    }

    fn cache() -> (tempfile::TempDir, CacheDir) {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        (dir, cache)
    }

    /// 100 m across the border of two sheets.
    fn across() -> BoundingBox {
        BoundingBox {
            min_e: 612_450.0,
            min_n: 5_092_000.0,
            max_e: 612_550.0,
            max_n: 5_092_100.0,
        }
    }

    #[test]
    fn the_name_of_a_sheet_follows_from_its_corner() {
        assert_eq!(sheet_name(612_500, 5_092_000), "5h612550920");
        assert_eq!(
            file_url(Model::Terrain, "5h612550920"),
            "https://siatservices.provincia.tn.it/stemdata/2014_lidar_dtm_asc/5h612550920_DTM.asc"
        );
        assert_eq!(
            file_url(Model::Surface, "5h612550920"),
            "https://siatservices.provincia.tn.it/stemdata/2014_lidar_dsmfirst_asc/5h612550920_DSMFirst.asc"
        );
    }

    #[test]
    fn the_sheets_under_a_box_do_not_include_the_ones_it_only_touches() {
        assert_eq!(
            sheets_under(&across()),
            [(612_000, 5_092_000), (612_500, 5_092_000)]
        );
    }

    #[test]
    fn a_cell_of_one_metre_is_the_mean_of_its_cells_with_a_height() {
        let fine = Raster {
            grid: GridSpec {
                west: 0.0,
                north: 1.0,
                pixel_size: 0.5,
                width: 4,
                height: 2,
            },
            data: vec![
                1.0,
                3.0,
                f32::NAN,
                f32::NAN,
                5.0,
                f32::NAN,
                f32::NAN,
                f32::NAN,
            ],
        };
        let coarse = at_one_metre(&fine);
        assert_eq!((coarse.grid.width, coarse.grid.height), (2, 1));
        assert_eq!(coarse.get(0, 0), 3.0);
        assert!(coarse.get(1, 0).is_nan());
    }

    #[test]
    fn a_missing_sheet_leaves_a_gap_and_a_read_one_stays_in_the_cache() {
        let (_dir, cache) = cache();
        let fetcher = MapFetcher::default();
        let url = file_url(Model::Terrain, &sheet_name(612_000, 5_092_000));
        fetcher.insert(&url, asc(612_000, 5_092_000, 200.0));
        let read = |f: &MapFetcher| read_model(f, &cache, Model::Terrain, &across(), &mut |_| {});
        let heights = read(&fetcher).unwrap();
        assert_eq!(heights.get(0, 0), 200.0);
        assert!(heights.get(99, 0).is_nan());
        let again = MapFetcher::default();
        assert_eq!(read(&again).unwrap().get(0, 0), 200.0);
        // Only the missing sheet was asked again.
        assert_eq!(again.log.borrow().len(), 1);
    }

    #[test]
    fn an_area_without_any_sheet_is_an_error() {
        let (_dir, cache) = cache();
        let error = read_model(
            &MapFetcher::default(),
            &cache,
            Model::Terrain,
            &across(),
            &mut |_| {},
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("no terrain model"), "{error}");
    }
}
