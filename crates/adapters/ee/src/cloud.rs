// SPDX-License-Identifier: AGPL-3.0-or-later

//! The laser point clouds of the Board (ADR 0312), for the vegetation: the newest flight of
//! spring (`tava`, without leaves, as the thresholds of `derive` expect) of each sheet of 1 km.
//! The files are LAZ in L-EST97 with heights in EH2000, as the terrain model has them. The engine
//! reads only clouds in the CRS of the map, so each tile is converted once into UTM 35 and kept in
//! the cache as `{sheet}_{year}.laz`, the day of the flight beside it.

use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate};
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, get_with_retries};
use freemapper_adapter_api::note::Arg;
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::cache_tiles;
use freemapper_sources::laz_move;

use crate::lest;
use crate::rasters::{PROVIDER, area_in_lest, refused};
use crate::sheets::{
    PORTAL_HOST, Product, cloud_file, file_url, list_url, newest_cloud, sheets_under,
};

/// The folder of the converted tiles below the folder of the provider in the cache.
const DIR: &str = "pointcloud";
/// MB of a sheet of 1 km (22 to 62 MB in a sample of 14 sheets of the whole country).
const MB_PER_SHEET: f64 = 40.0;
/// The most a sheet file may have.
const MAX_LAZ_BYTES: u64 = 300 << 20;
/// Seconds from the start of 1970 to the start of GPS time.
const GPS_EPOCH: i64 = 315_964_800;
/// Seconds GPS time runs ahead of UTC.
const LEAP_SECONDS: i64 = 18;
/// LAS stores GPS time less this many seconds ("adjusted standard time").
const GPS_ADJUSTMENT: f64 = 1.0e9;

/// The point clouds of the Board.
pub struct MaaametClouds {
    info: PointCloudInfo,
}

impl MaaametClouds {
    pub fn new() -> Self {
        Self {
            info: PointCloudInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: PROVIDER.to_string(),
                source: "maaamet-als".to_string(),
                epsg: Crs::Utm35.epsg(),
                grid_km: 1,
                // Class 5 is vegetation from 0.8 m up, class 1 holds what is lower; buildings,
                // water, bridges and noise `derive` leaves out for every provider.
                left_out: Vec::new(),
            },
        }
    }

    fn dir(&self, cache: &CacheDir) -> PathBuf {
        cache.provider_dir(&self.info.cache_dir).join(DIR)
    }
}

impl Default for MaaametClouds {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether `name` is `{sheet}_{year}`: digits, one `_`, four digits. It is joined to a path.
fn is_name(name: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    name.split_once('_')
        .is_some_and(|(sheet, year)| digits(sheet) && year.len() == 4 && digits(year))
}

fn file_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.laz"))
}

/// The day of the flight, kept beside the converted file, which does not say it.
fn day_file(file: &Path) -> PathBuf {
    file.with_extension("day")
}

fn tile(path: PathBuf, name: String, url: String) -> PointCloudTile {
    let published = std::fs::read_to_string(day_file(&path))
        .ok()
        .and_then(|day| NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d").ok());
    PointCloudTile {
        record: PointCloudRecord {
            tile: name,
            url,
            published,
        },
        path,
    }
}

/// The newest converted tile of `sheet` in `dir`.
fn cached_tile(dir: &Path, sheet: &str) -> Option<PointCloudTile> {
    let name = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let name = name.strip_suffix(".laz")?;
            (is_name(name) && name.split_once('_')?.0 == sheet).then(|| name.to_string())
        })
        .max()?;
    Some(tile(file_of(dir, &name), name, String::new()))
}

/// The day the first return of `path` was measured; `None` where the file counts seconds of a
/// week (which name no day) or does not say.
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

/// The position in UTM 35 of a point in L-EST97.
fn to_project(at: ProjectedPoint) -> ProjectedPoint {
    Crs::Utm35.forward(lest::inverse(at))
}

/// The tile of `url` converted into `path`: downloaded and moved, through part files that are
/// gone afterwards, whatever came of it.
fn make(env: &mut AdapterEnv<'_>, url: &str, path: &Path) -> Result<(), FetchError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    let source = cache_tiles::part_name(&path.with_extension("src.laz"));
    let part = cache_tiles::part_name(path);
    let result = env
        .fetcher
        .download_to(url, &source, MAX_LAZ_BYTES, env.progress)
        .and_then(|()| {
            // The portal answers errors with a web page and status 200.
            if !starts_as_las(&source) {
                return Err(refused(url, "the answer is no point cloud"));
            }
            laz_move::convert(&source, &part, to_project).map_err(|message| {
                FetchError::CorruptArchive {
                    url: url.to_string(),
                    message,
                }
            })?;
            if let Some(day) = flight_day(&source) {
                // Without the day the credit shows the day of the download; a failure here is
                // no reason to lose the tile.
                let _ = std::fs::write(day_file(path), day.to_string());
            }
            std::fs::rename(&part, path).map_err(|e| FetchError::Io(path.to_path_buf(), e))
        });
    for leftover in [&source, &part] {
        let _ = std::fs::remove_file(leftover);
    }
    result
}

fn starts_as_las(path: &Path) -> bool {
    use std::io::Read as _;
    let mut start = [0; 4];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut start))
        .is_ok_and(|()| &start == b"LASF")
}

/// The sheets of 1 km under `bbox` (in UTM 35).
fn sheets_of(bbox: &BoundingBox) -> Option<Vec<String>> {
    let lest_area = area_in_lest(Crs::Utm35, bbox)?;
    Some(
        sheets_under(&lest_area, 1)
            .into_iter()
            .map(|s| s.0)
            .collect(),
    )
}

impl PointCloudBackend for MaaametClouds {
    fn info(&self) -> &PointCloudInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
        let dir = self.dir(env.cache);
        let sheets = sheets_of(bbox)
            .ok_or_else(|| refused(PORTAL_HOST, "the map area has no position in L-EST97"))?;
        let mut tiles = Vec::new();
        for sheet in &sheets {
            if let Some(held) = cached_tile(&dir, sheet) {
                (env.progress)(freemapper_adapter_api::note!(
                    "progress-point-cloud-cached",
                    tile = sheet.as_str()
                ));
                tiles.push(held);
                continue;
            }
            if env.mode == FetchMode::Offline {
                continue;
            }
            // A list that cannot be read is no list without tiles: the run ends.
            let list = list_url(Product::PointCloud, sheet);
            let page = get_with_retries(env.fetcher, &list, |bytes| Ok(bytes.to_vec()))?;
            let Some(year) =
                newest_cloud(&page, sheet).map_err(|message| refused(&list, message))?
            else {
                (env.progress)(freemapper_adapter_api::note!(
                    "progress-point-cloud-not-published",
                    tile = sheet.as_str()
                ));
                continue;
            };
            let url = file_url(Product::PointCloud, sheet, &cloud_file(sheet, year));
            let name = format!("{sheet}_{year}");
            let path = file_of(&dir, &name);
            (env.progress)(freemapper_adapter_api::note!(
                "progress-downloading",
                url = &url
            ));
            match make(env, &url, &path) {
                Ok(()) => tiles.push(tile(path, name, url)),
                Err(FetchError::Cancelled) => return Err(FetchError::Cancelled.into()),
                // The vegetation is only a candidate: a tile that fails is left out.
                Err(e) => (env.progress)(freemapper_adapter_api::note!(
                    "warning-point-cloud-unavailable-skipped",
                    tile = sheet.as_str(),
                    reason = Arg::error(e)
                )),
            }
        }
        Ok(tiles)
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_name(&record.tile)
            .then(|| file_of(&self.dir(cache), &record.tile))
            .filter(|path| path.is_file())
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let dir = self.dir(env.cache);
        sheets_of(&area.map_bbox)
            .unwrap_or_default()
            .iter()
            .map(|sheet| EstimateItem {
                what: format!("Maa- ja Ruumiamet laser point cloud (sheet {sheet}, 1 km by 1 km)"),
                megabytes: MB_PER_SHEET,
                cached: cached_tile(&dir, sheet).is_some(),
                part: Part::PointCloud,
                store: Store::Cache,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::fetch::Fetcher;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;

    /// Tartu, in the middle of the sheet 474659.
    const EAST: f64 = 659_500.0;
    const NORTH: f64 = 6_474_500.0;
    /// 2023-04-20 as LAS stores GPS time.
    const SPRING_2023: f64 = 366_033_515.0;

    /// 10 m around the point, in UTM 35.
    fn area() -> BoundingBox {
        let c = to_project(ProjectedPoint {
            easting: EAST,
            northing: NORTH,
        });
        BoundingBox {
            min_e: c.easting - 10.0,
            min_n: c.northing - 10.0,
            max_e: c.easting + 10.0,
            max_n: c.northing + 10.0,
        }
    }

    /// A LAZ file as the portal has them: LAS 1.4 with standard GPS time, in L-EST97.
    fn laz_bytes() -> Vec<u8> {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("tile.laz");
        let mut builder = las::Builder::from((1, 4));
        builder.point_format = las::point::Format::new(8).unwrap();
        builder.gps_time_type = las::GpsTimeType::Standard;
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(659_000.0),
            y: transform(6_474_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        for (class, height) in [(2, 40.0), (5, 52.5)] {
            writer
                .write_point(las::Point {
                    x: EAST,
                    y: NORTH,
                    z: height,
                    classification: las::point::Classification::new(class).unwrap(),
                    return_number: 1,
                    number_of_returns: 1,
                    gps_time: Some(SPRING_2023),
                    color: Some(las::Color::new(0, 0, 0)),
                    nir: Some(0),
                    ..las::Point::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        std::fs::read(&path).unwrap()
    }

    fn list() -> String {
        list_url(Product::PointCloud, "474659")
    }

    fn file() -> String {
        file_url(Product::PointCloud, "474659", "474659_2023_tava.laz")
    }

    fn served(file_bytes: Vec<u8>) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &list(),
            br#"<ul class="list-unstyled"><li><a href="x?f=474659_2019_tava.laz&amp;p=1">a</a></li>
                <li><a href="x?f=474659_2023_tava.laz&amp;p=1">b</a></li></ul>"#
                .to_vec(),
        );
        fetcher.insert(&file(), file_bytes);
        fetcher
    }

    /// Any request is a failure.
    struct Nothing;
    impl Fetcher for Nothing {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            panic!("asked for {url}");
        }
    }

    fn fetch_with(
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        cache: &Path,
    ) -> (Result<Vec<PointCloudTile>, AdapterError>, Vec<String>) {
        let cache = CacheDir::new(cache.to_path_buf());
        let regions = Registry::new();
        let mut notes = Vec::new();
        let result = {
            let mut progress = |n: Note| notes.push(n.id().to_string());
            let mut env = AdapterEnv {
                fetcher,
                regions: &regions,
                cache: &cache,
                mode,
                today: NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            MaaametClouds::new().fetch(&mut env, &area())
        };
        (result, notes)
    }

    fn left_in(cache: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(cache.join(PROVIDER).join(DIR))
            .map(|d| {
                d.filter_map(Result::ok)
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn the_newest_spring_flight_is_converted_into_utm_35_and_kept_with_the_day_of_the_flight() {
        let scratch = tempfile::tempdir().unwrap();
        let (tiles, notes) = fetch_with(&served(laz_bytes()), FetchMode::Online, scratch.path());
        let tiles = tiles.unwrap();
        assert_eq!(tiles.len(), 1, "{notes:?}");
        assert_eq!(tiles[0].record.tile, "474659_2023");
        assert_eq!(tiles[0].record.url, file());
        assert_eq!(
            tiles[0].record.published,
            NaiveDate::from_ymd_opt(2023, 4, 20)
        );
        assert_eq!(
            left_in(scratch.path()),
            ["474659_2023.day", "474659_2023.laz"]
        );
        let mut reader = las::Reader::from_path(&tiles[0].path).unwrap();
        let first = reader.read_points(1).unwrap();
        let moved = first.points().next().unwrap().unwrap();
        let expected = to_project(ProjectedPoint {
            easting: EAST,
            northing: NORTH,
        });
        assert!((moved.x - expected.easting).abs() < 0.006, "{moved:?}");
        assert!((moved.y - expected.northing).abs() < 0.006, "{moved:?}");
        assert!((moved.z - 40.0).abs() < 0.006);
        // The next run takes it from the cache and asks nothing, online or offline.
        for mode in [FetchMode::Online, FetchMode::Offline] {
            let (again, notes) = fetch_with(&Nothing, mode, scratch.path());
            let again = again.unwrap();
            assert_eq!(again[0].record.published, tiles[0].record.published);
            assert_eq!(notes, ["progress-point-cloud-cached"]);
        }
        let cache = CacheDir::new(scratch.path().to_path_buf());
        assert_eq!(
            MaaametClouds::new().cached(&cache, &tiles[0].record),
            Some(tiles[0].path.clone())
        );
    }

    #[test]
    fn offline_without_a_tile_in_the_cache_nothing_is_asked() {
        let scratch = tempfile::tempdir().unwrap();
        let (tiles, _) = fetch_with(&Nothing, FetchMode::Offline, scratch.path());
        assert!(tiles.unwrap().is_empty());
    }

    #[test]
    fn a_sheet_without_laser_points_is_left_out_and_a_list_that_cannot_be_read_ends_the_run() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served(laz_bytes());
        fetcher.insert(&list(), b"<h3>Laser</h3>File not found".to_vec());
        let (tiles, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert!(tiles.unwrap().is_empty());
        assert_eq!(notes, ["progress-point-cloud-not-published"]);
        fetcher.insert(&list(), b"<html>Maintenance</html>".to_vec());
        let (result, _) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert!(result.is_err());
        fetcher.failing.borrow_mut().push(list());
        let (result, _) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert!(result.is_err());
    }

    #[test]
    fn a_page_in_place_of_a_sheet_or_a_broken_file_is_left_out_and_leaves_nothing_behind() {
        for body in [b"<html>".to_vec(), b"LASF and no more".to_vec()] {
            let scratch = tempfile::tempdir().unwrap();
            let (tiles, notes) = fetch_with(&served(body), FetchMode::Online, scratch.path());
            assert!(tiles.unwrap().is_empty());
            assert!(
                notes.contains(&"warning-point-cloud-unavailable-skipped".to_string()),
                "{notes:?}"
            );
            assert!(left_in(scratch.path()).is_empty());
        }
    }

    #[test]
    fn only_a_sheet_and_a_year_name_a_file_of_the_cache() {
        assert!(is_name("474659_2023"));
        for name in ["474659", "474659_23", "../x_2023", "474659_../x", "_2023"] {
            assert!(!is_name(name), "{name}");
        }
    }

    #[test]
    fn the_estimate_counts_the_sheets_under_the_area_and_those_in_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let estimate = || {
            MaaametClouds::new().estimate(
                &EstimateArea {
                    region_bbox: RegionBox::in_region_crs(area()),
                    map_bbox: area(),
                    today: NaiveDate::from_ymd_opt(2026, 12, 30).unwrap(),
                },
                &EstimateEnv { cache: &cache },
            )
        };
        let items = estimate();
        assert_eq!(items.len(), 1);
        assert!((items[0].megabytes - MB_PER_SHEET).abs() < 1e-9);
        assert!(!items[0].cached);
        assert_eq!(
            (items[0].part, items[0].store),
            (Part::PointCloud, Store::Cache)
        );
        assert!(items[0].what.contains("474659"));
        fetch_with(&served(laz_bytes()), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        assert!(estimate()[0].cached);
    }

    #[test]
    fn what_another_run_left_at_a_part_name_does_not_stop_a_download() {
        let scratch = tempfile::tempdir().unwrap();
        let first = fetch_with(&served(laz_bytes()), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let path = first[0].path.clone();
        std::fs::remove_file(&path).unwrap();
        for part in ["laz.part", "src.laz"] {
            std::fs::create_dir_all(path.with_extension(part)).unwrap();
        }
        let (tiles, notes) = fetch_with(&served(laz_bytes()), FetchMode::Online, scratch.path());
        assert_eq!(tiles.unwrap().len(), 1, "{notes:?}");
    }
}
