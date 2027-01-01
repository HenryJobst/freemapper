// SPDX-License-Identifier: AGPL-3.0-or-later

//! The laser point clouds of Trentino, for the vegetation (ADR 0327): the same flight as the
//! height models, one LAZ file per 500 m (about 10 MB). They already lie in ETRS89 / UTM 32N,
//! the CRS of the map, so a file is kept in the cache as it comes. Its points say when they were
//! measured (winter, without leaves, as the thresholds of `derive` expect).

use std::io::Read as _;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate};
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::cache_tiles::{self, Failed, Listed};

use crate::tn_rasters::{FILES, PROVIDER, sheet_name, sheets_under};

/// MB of one file.
const MB_PER_SHEET: f64 = 10.0;
/// The most a file may have.
const MAX_LAZ_BYTES: u64 = 100 << 20;
/// Seconds from the start of 1970 to the start of GPS time.
const GPS_EPOCH: i64 = 315_964_800;
/// Seconds GPS time ran ahead of UTC at the time of the flight.
const LEAP_SECONDS: i64 = 16;
/// LAS stores GPS time less this many seconds ("adjusted standard time").
const GPS_ADJUSTMENT: f64 = 1.0e9;

/// The address of the point cloud of a sheet.
pub fn file_url(sheet: &str) -> String {
    format!("{FILES}/2014_lidar_laz/{sheet}.laz")
}

/// The point clouds of the province.
pub struct PatClouds {
    info: PointCloudInfo,
}

impl PatClouds {
    pub fn new() -> Self {
        Self {
            info: PointCloudInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: PROVIDER.to_string(),
                source: "pat-als".to_string(),
                epsg: Crs::Utm32.epsg(),
                // The files are 500 m a side; the key counts whole km and no code of the
                // engine reads it for a cloud.
                grid_km: 1,
                // Class 1 holds what grows there, and buildings, water and noise `derive`
                // leaves out for every provider.
                left_out: Vec::new(),
            },
        }
    }

    fn file_of(&self, cache: &CacheDir, sheet: &str) -> PathBuf {
        cache
            .provider_dir(&self.info.cache_dir)
            .join("pointcloud")
            .join(format!("{sheet}.laz"))
    }
}

impl Default for PatClouds {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether `name` is a sheet name: `5h` and nine digits. It is joined to a path.
fn is_sheet(name: &str) -> bool {
    name.strip_prefix("5h")
        .is_some_and(|digits| digits.len() == 9 && digits.bytes().all(|b| b.is_ascii_digit()))
}

/// The day the first point of `path` was measured; `None` where the file does not say.
fn flight_day(path: &Path) -> Option<NaiveDate> {
    let mut reader = las::Reader::from_path(path).ok()?;
    if !reader.header().gps_time_type().is_standard() {
        return None;
    }
    let first = reader.read_points(1).ok()?;
    let time = first.points().next()?.ok()?.gps_time? + GPS_ADJUSTMENT;
    let unix = time as i64 + GPS_EPOCH - LEAP_SECONDS;
    Some(DateTime::from_timestamp(unix, 0)?.date_naive())
}

/// The file of `url` downloaded into `path`, through a part file that is gone afterwards.
fn download(env: &mut AdapterEnv<'_>, url: &str, path: &Path) -> Result<(), FetchError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    let part = cache_tiles::part_name(path);
    let result = env
        .fetcher
        .download_to(url, &part, MAX_LAZ_BYTES, env.progress)
        .and_then(|()| {
            let mut start = [0; 4];
            let las = std::fs::File::open(&part)
                .and_then(|mut file| file.read_exact(&mut start))
                .is_ok_and(|()| &start == b"LASF");
            if !las {
                return Err(FetchError::Http {
                    url: url.to_string(),
                    message: "the answer is no point cloud".to_string(),
                });
            }
            std::fs::rename(&part, path).map_err(|e| FetchError::Io(path.to_path_buf(), e))
        });
    let _ = std::fs::remove_file(&part);
    result
}

impl PointCloudBackend for PatClouds {
    fn info(&self) -> &PointCloudInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
        let listed: Vec<Listed> = sheets_under(bbox)
            .into_iter()
            .map(|(east, north)| {
                let sheet = sheet_name(east, north);
                Listed::new(&sheet, file_url(&sheet), None)
            })
            .collect();
        let cache = env.cache;
        let dir = cache.provider_dir(&self.info.cache_dir).join("pointcloud");
        let mut tiles = cache_tiles::fetch_tiles(
            env,
            &dir,
            &listed,
            |_, sheet| self.file_of(cache, &sheet.id),
            |env, sheet, path| {
                download(env, &sheet.url, path).map_err(|e| match e {
                    FetchError::NotFound(_) => Failed::NotPublished,
                    e => e.into(),
                })
            },
        )?;
        // The day of the flight stands in the file itself.
        for tile in &mut tiles {
            tile.record.published = flight_day(&tile.path);
        }
        Ok(tiles)
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_sheet(&record.tile)
            .then(|| self.file_of(cache, &record.tile))
            .filter(|path| path.is_file())
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        sheets_under(&area.map_bbox)
            .into_iter()
            .map(|(east, north)| {
                let sheet = sheet_name(east, north);
                EstimateItem {
                    what: format!(
                        "Provincia autonoma di Trento laser point cloud (sheet {sheet}, 500 m by 500 m)"
                    ),
                    megabytes: MB_PER_SHEET,
                    cached: self.file_of(env.cache, &sheet).is_file(),
                    part: Part::PointCloud,
                    store: Store::Cache,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::with_cache;
    use freemapper_adapter_api::testing::MapFetcher;

    /// 2013-12-12 as LAS stores GPS time.
    const WINTER_2013: f64 = 70_891_359.0;

    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 612_450.0,
            min_n: 5_092_000.0,
            max_e: 612_550.0,
            max_n: 5_092_100.0,
        }
    }

    fn laz_bytes() -> Vec<u8> {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("tile.laz");
        let mut builder = las::Builder::from((1, 2));
        builder.point_format = las::point::Format::new(1).unwrap();
        builder.gps_time_type = las::GpsTimeType::Standard;
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(612_000.0),
            y: transform(5_092_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        writer
            .write_point(las::Point {
                x: 612_010.0,
                y: 5_092_010.0,
                z: 200.0,
                classification: las::point::Classification::new(2).unwrap(),
                return_number: 1,
                number_of_returns: 1,
                gps_time: Some(WINTER_2013),
                ..las::Point::default()
            })
            .unwrap();
        writer.close().unwrap();
        std::fs::read(&path).unwrap()
    }

    fn fetch(fetcher: &MapFetcher, cache: &CacheDir) -> (Vec<PointCloudTile>, Vec<String>) {
        with_cache(fetcher, cache, |env| {
            PatClouds::new().fetch(env, &area()).unwrap()
        })
    }

    #[test]
    fn a_name_that_is_no_sheet_is_not_joined_to_a_path() {
        assert!(is_sheet("5h612550920"));
        for name in ["", "5h", "5h6125509200", "../../x", "5h61255092a"] {
            assert!(!is_sheet(name), "{name}");
        }
    }

    #[test]
    fn the_files_under_the_area_are_kept_and_a_missing_one_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&file_url("5h612050920"), laz_bytes());
        let (tiles, notes) = fetch(&fetcher, &cache);
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].record.tile, "5h612050920");
        assert_eq!(
            tiles[0].record.published,
            NaiveDate::from_ymd_opt(2013, 12, 12)
        );
        assert!(
            notes
                .iter()
                .any(|n| n == "progress-point-cloud-not-published"),
            "{notes:?}"
        );
        assert_eq!(
            PatClouds::new().cached(&cache, &tiles[0].record),
            Some(tiles[0].path.clone())
        );
        // From the cache: only the missing sheet is asked again.
        let again = MapFetcher::default();
        assert_eq!(fetch(&again, &cache).0.len(), 1);
        assert_eq!(again.log.borrow().len(), 1);
    }

    #[test]
    fn a_web_page_instead_of_a_cloud_is_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&file_url("5h612050920"), b"<html>busy</html>".to_vec());
        let (tiles, notes) = fetch(&fetcher, &cache);
        assert!(tiles.is_empty());
        assert!(
            notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped"),
            "{notes:?}"
        );
        let folder = cache.provider_dir(PROVIDER).join("pointcloud");
        assert_eq!(std::fs::read_dir(folder).unwrap().count(), 0);
    }

    #[test]
    fn what_another_run_left_at_a_part_name_does_not_stop_a_download() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let tile = PatClouds::new().file_of(&cache, "5h612050920");
        std::fs::create_dir_all(tile.with_extension("laz.part")).unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert(&file_url("5h612050920"), laz_bytes());
        let (tiles, notes) = fetch(&fetcher, &cache);
        assert_eq!(tiles.len(), 1, "{notes:?}");
    }

    #[test]
    fn a_folder_at_the_place_of_a_tile_is_not_a_cached_tile() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let clouds = PatClouds::new();
        std::fs::create_dir_all(clouds.file_of(&cache, "5h612050920")).unwrap();
        let record = PointCloudRecord {
            tile: "5h612050920".to_string(),
            url: String::new(),
            published: None,
        };
        assert!(clouds.cached(&cache, &record).is_none());
    }
}
