// SPDX-License-Identifier: AGPL-3.0-or-later

//! The laser point clouds of the National Land Survey (ADR 0278). The file service hands them out
//! by map sheet of the 1:5000 sheet grid of ETRS-TM35FIN (3 km by 3 km, for example `L4134C1`):
//! one OGC API job names the sheets and answers with one LAZ file per sheet that has data. The
//! files are in ETRS-TM35FIN, which has the coordinates of zone 35 of ETRS89, so a map of the
//! adapter reads them as they are.

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::NaiveDate;
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries};
use freemapper_adapter_api::note::Arg;
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::cache_tiles;

use crate::rasters::{API, POLL_SECS, PROVIDER, json, refused, wait_for_job};

/// The process of the file service that hands out the laser data by map sheet.
pub const PROCESS: &str = "laserkeilausaineisto_05_karttalehti";
/// The folder of the downloads below the folder of the provider in the cache.
const DIR: &str = "pointcloud";
/// MB the service sends per km² (5.1 MB/km², as it states).
pub const MB_PER_KM2: f64 = 5.1;
/// The side of a sheet in metres.
const SHEET_M: f64 = 3000.0;
/// The most sheets the service gives in one job.
const MAX_SHEETS: usize = 100;
/// The most a sheet file may have: a sheet of dense city scanning has about 100 MB.
const MAX_LAZ_BYTES: u64 = 1 << 30;
/// The west edge and the south edge of the sheet grid, in metres of ETRS-TM35FIN.
const GRID_WEST: f64 = -76_000.0;
const GRID_SOUTH: f64 = 6_570_000.0;
/// The letters of the rows of 96 km from the south, as the sheet names have them (no O).
const ROWS: &[u8] = b"KLMNPQRSTUVWX";

/// The name of the 1:5000 sheet that holds the point `easting`, `northing`, or `None` outside the
/// sheet grid.
///
/// The name is the row letter (96 km), the column digit (192 km, from 2), then three digits that
/// halve the sheet each time in the order south-west, north-west, south-east, north-east
/// (96 km, 48 km, 24 km), then the letter of the sheet of 6 km inside the 24 km by 12 km sheet
/// (A to H, south to north, then west to east) and the last digit for the quarter of 3 km.
pub fn sheet_name(easting: f64, northing: f64) -> Option<String> {
    let (x, y) = (easting - GRID_WEST, northing - GRID_SOUTH);
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let row = *ROWS.get((y / 96_000.0).floor() as usize)?;
    let column = (x / 192_000.0).floor() as u32 + 2;
    if column > 9 {
        return None;
    }
    let (mut dx, mut dy) = (x % 192_000.0, y % 96_000.0);
    let (mut w, mut h) = (192_000.0, 96_000.0);
    let mut name = format!("{}{column}", row as char);
    for _ in 0..3 {
        name.push(char::from(b'0' + quarter(&mut dx, &mut dy, w, h)));
        w /= 2.0;
        h /= 2.0;
    }
    let letter = (dx / 6000.0).floor() as u8 * 2 + (dy / 6000.0).floor() as u8;
    name.push(char::from(b'A' + letter));
    let (mut dx, mut dy) = (dx % 6000.0, dy % 6000.0);
    name.push(char::from(b'0' + quarter(&mut dx, &mut dy, 6000.0, 6000.0)));
    Some(name)
}

/// The digit of the quarter of a `w` by `h` box that holds `dx`, `dy`, and the position inside
/// that quarter: 1 south-west, 2 north-west, 3 south-east, 4 north-east.
fn quarter(dx: &mut f64, dy: &mut f64, w: f64, h: f64) -> u8 {
    let east = *dx >= w / 2.0;
    let north = *dy >= h / 2.0;
    *dx -= if east { w / 2.0 } else { 0.0 };
    *dy -= if north { h / 2.0 } else { 0.0 };
    1 + 2 * u8::from(east) + u8::from(north)
}

/// Whether `name` is the name of a sheet: a row letter, seven characters in all. The name comes
/// from a server and is joined to a path.
fn is_sheet(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 7
        && ROWS.contains(&b[0])
        && b[1].is_ascii_digit()
        && b[2..5].iter().all(|c| (b'1'..=b'4').contains(c))
        && (b'A'..=b'H').contains(&b[5])
        && (b'1'..=b'4').contains(&b[6])
}

/// The sheets that meet `bbox`, from south-west to north-east (west to east in each row).
pub fn sheets_under(bbox: &BoundingBox) -> Vec<String> {
    let cell = |v: f64, from: f64| ((v - from) / SHEET_M).floor() as i64;
    let (west, east) = (cell(bbox.min_e, GRID_WEST), cell(bbox.max_e, GRID_WEST));
    let (south, north) = (cell(bbox.min_n, GRID_SOUTH), cell(bbox.max_n, GRID_SOUTH));
    let mut names = Vec::new();
    for j in south..=north {
        for i in west..=east {
            let centre = |k: i64, from: f64| from + (k as f64 + 0.5) * SHEET_M;
            if let Some(name) = sheet_name(centre(i, GRID_WEST), centre(j, GRID_SOUTH)) {
                names.push(name);
            }
        }
    }
    names
}

/// The body of the request for the newest laser data of `sheets`.
pub fn execution_body(sheets: &[String]) -> String {
    let names: Vec<String> = sheets.iter().map(|s| format!("\"{s}\"")).collect();
    format!(
        "{{\"id\":\"{PROCESS}\",\"inputs\":{{\"mapSheetInput\":[{}],\
         \"fileFormatInput\":\"LAZ\",\"dataSetInput\":\"Uusin\"}}}}",
        names.join(",")
    )
}

/// One file of a finished job: the sheet, where to get it and the day it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Offer {
    sheet: String,
    url: String,
    published: Option<NaiveDate>,
}

/// Whether `error` says that the job itself failed: the service has none of the sheets, or it has
/// a fault. It does not say which.
fn job_failed(error: &FetchError) -> bool {
    matches!(error, FetchError::Http { message, .. } if message.starts_with("the job failed"))
}

/// Starts the job for `sheets`, waits for it and returns the files it made. A sheet without data
/// is missing among them; when the service has none of the sheets, the job fails ([`job_failed`]).
fn offers(
    fetcher: &dyn Fetcher,
    sheets: &[String],
    pause: Duration,
) -> Result<Vec<Offer>, FetchError> {
    let url = format!("{API}/processes/{PROCESS}/execution");
    let answer = json(&url, &fetcher.post_json(&url, &execution_body(sheets))?)?;
    let job = answer
        .get("jobID")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| refused(&url, "the answer names no job"))?;
    wait_for_job(fetcher, job, pause)?;
    let results = format!("{API}/jobs/{job}/results");
    let value = get_with_retries(fetcher, &results, |bytes| json(&results, bytes))?;
    let mut offers = Vec::new();
    for result in value
        .get("results")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(path) = result.get("path").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let sheet = path
            .rsplit('/')
            .next()
            .and_then(|file| file.strip_suffix(".laz"))
            .unwrap_or_default();
        if !is_sheet(sheet) {
            continue;
        }
        let published = result
            .get("lastModified")
            .and_then(serde_json::Value::as_str)
            .and_then(|day| NaiveDate::parse_from_str(day.get(..10)?, "%Y-%m-%d").ok());
        offers.push(Offer {
            sheet: sheet.to_string(),
            url: path.to_string(),
            published,
        });
    }
    Ok(offers)
}

/// The point clouds of the NLS.
pub struct NlsClouds {
    info: PointCloudInfo,
}

impl NlsClouds {
    pub fn new() -> Self {
        Self {
            info: PointCloudInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: PROVIDER.to_string(),
                source: "nls-laserkeilaus".to_string(),
                // The maps of the adapter are in zone 35, the projection of the sheets.
                epsg: Crs::Utm35.epsg(),
                grid_km: 3,
                // Vegetation is class 3 to 5; buildings, water and noise `derive` leaves out for
                // every provider.
                left_out: Vec::new(),
            },
        }
    }

    fn dir(&self, cache: &CacheDir) -> PathBuf {
        cache.provider_dir(&self.info.cache_dir).join(DIR)
    }
}

impl Default for NlsClouds {
    fn default() -> Self {
        Self::new()
    }
}

fn file_of(dir: &Path, sheet: &str) -> PathBuf {
    dir.join(format!("{sheet}.laz"))
}

/// The day of the scan, kept beside the file: the file itself names none.
fn day_file(file: &Path) -> PathBuf {
    file.with_extension("day")
}

fn stored_day(file: &Path) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(
        std::fs::read_to_string(day_file(file)).ok()?.trim(),
        "%Y-%m-%d",
    )
    .ok()
}

/// The tile of `sheet` when its file is in `dir`.
fn cached_tile(dir: &Path, sheet: &str) -> Option<PointCloudTile> {
    let path = file_of(dir, sheet);
    path.is_file().then(|| PointCloudTile {
        record: PointCloudRecord {
            tile: sheet.to_string(),
            url: String::new(),
            published: stored_day(&path),
        },
        path,
    })
}

/// Whether the file at `path` starts as every LAS or LAZ file does; a maintenance page does not.
fn starts_as_las(path: &Path) -> bool {
    use std::io::Read as _;
    let mut start = [0; 4];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut start))
        .is_ok_and(|()| &start == b"LASF")
}

/// Downloads `offer` into `dir` through a part file that is gone afterwards, whatever came of it.
fn download(
    env: &mut AdapterEnv<'_>,
    dir: &Path,
    offer: &Offer,
) -> Result<PointCloudTile, FetchError> {
    std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    let path = file_of(dir, &offer.sheet);
    let part = cache_tiles::part_name(&path);
    let result = env
        .fetcher
        .download_to(&offer.url, &part, MAX_LAZ_BYTES, env.progress)
        .and_then(|()| {
            if !starts_as_las(&part) {
                return Err(refused(&offer.url, "the answer is no point cloud"));
            }
            std::fs::rename(&part, &path).map_err(|e| FetchError::Io(path.clone(), e))
        });
    let _ = std::fs::remove_file(&part);
    result?;
    if let Some(day) = offer.published {
        // Without the day the credit shows the day of the download; a failure here is no reason
        // to lose the tile.
        let _ = std::fs::write(day_file(&path), day.to_string());
    }
    Ok(PointCloudTile {
        record: PointCloudRecord {
            tile: offer.sheet.clone(),
            url: offer.url.clone(),
            published: offer.published,
        },
        path,
    })
}

impl PointCloudBackend for NlsClouds {
    fn info(&self) -> &PointCloudInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
        let dir = self.dir(env.cache);
        let sheets = sheets_under(bbox);
        let mut held: Vec<PointCloudTile> = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        for sheet in &sheets {
            match cached_tile(&dir, sheet) {
                Some(tile) => {
                    (env.progress)(freemapper_adapter_api::note!(
                        "progress-point-cloud-cached",
                        tile = sheet
                    ));
                    held.push(tile);
                }
                None => missing.push(sheet.clone()),
            }
        }
        if env.mode != FetchMode::Offline {
            for chunk in missing.chunks(MAX_SHEETS) {
                let found = match offers(env.fetcher, chunk, Duration::from_secs(POLL_SECS)) {
                    Err(error) if job_failed(&error) => {
                        for sheet in chunk {
                            (env.progress)(freemapper_adapter_api::note!(
                                "warning-point-cloud-unavailable-skipped",
                                tile = sheet,
                                reason = error.to_string()
                            ));
                        }
                        continue;
                    }
                    found => found?,
                };
                for sheet in chunk {
                    if !found.iter().any(|offer| offer.sheet == *sheet) {
                        (env.progress)(freemapper_adapter_api::note!(
                            "progress-point-cloud-not-published",
                            tile = sheet
                        ));
                    }
                }
                for offer in found {
                    (env.progress)(freemapper_adapter_api::note!(
                        "progress-downloading",
                        url = &offer.url
                    ));
                    match download(env, &dir, &offer) {
                        Ok(tile) => held.push(tile),
                        Err(FetchError::Cancelled) => return Err(FetchError::Cancelled.into()),
                        // The vegetation is only a candidate: a sheet that fails is left out.
                        Err(e) => (env.progress)(freemapper_adapter_api::note!(
                            "warning-point-cloud-unavailable-skipped",
                            tile = &offer.sheet,
                            reason = Arg::error(e)
                        )),
                    }
                }
            }
        }
        held.sort_by(|a, b| a.record.tile.cmp(&b.record.tile));
        Ok(held)
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_sheet(&record.tile)
            .then(|| file_of(&self.dir(cache), &record.tile))
            .filter(|path| path.is_file())
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let dir = self.dir(env.cache);
        sheets_under(&area.map_bbox)
            .iter()
            .map(|sheet| EstimateItem {
                what: format!("NLS laser point cloud (sheet {sheet}, 3 km by 3 km)"),
                megabytes: MB_PER_KM2 * (SHEET_M * SHEET_M / 1.0e6),
                cached: file_of(&dir, sheet).is_file(),
                part: Part::PointCloud,
                store: Store::Cache,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;

    /// Helsinki, in the sheet `L4134C1`.
    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 386_500.0,
            min_n: 6_680_500.0,
            max_e: 386_600.0,
            max_n: 6_680_600.0,
        }
    }

    #[test]
    fn a_point_has_the_name_of_its_sheet_in_the_grid_of_the_survey() {
        assert_eq!(
            sheet_name(386_500.0, 6_680_500.0).as_deref(),
            Some("L4134C1")
        );
        // The corners of the sheets, taken from the sheet index of the service.
        assert_eq!(
            sheet_name(357_500.0, 6_691_500.0).as_deref(),
            Some("L4141A1")
        );
        assert_eq!(
            sheet_name(357_500.0, 6_694_500.0).as_deref(),
            Some("L4141A2")
        );
        assert_eq!(
            sheet_name(360_500.0, 6_691_500.0).as_deref(),
            Some("L4141A3")
        );
        assert_eq!(
            sheet_name(360_500.0, 6_694_500.0).as_deref(),
            Some("L4141A4")
        );
        assert_eq!(
            sheet_name(357_500.0, 6_697_500.0).as_deref(),
            Some("L4141B1")
        );
        assert_eq!(
            sheet_name(363_500.0, 6_691_500.0).as_deref(),
            Some("L4141C1")
        );
        assert_eq!(
            sheet_name(378_500.0, 6_700_500.0).as_deref(),
            Some("L4141H4")
        );
        assert_eq!(
            sheet_name(21_500.0, 6_571_500.0).as_deref(),
            Some("K2311A1")
        );
        assert_eq!(
            sheet_name(24_500.0, 6_571_500.0).as_deref(),
            Some("K2311A3")
        );
    }

    #[test]
    fn a_point_beyond_the_grid_has_no_sheet() {
        assert_eq!(sheet_name(-76_001.0, 6_600_000.0), None);
        assert_eq!(sheet_name(100_000.0, 6_569_999.0), None);
        assert_eq!(sheet_name(100_000.0, 6_570_000.0 + 13.0 * 96_000.0), None);
        assert_eq!(sheet_name(-76_000.0 + 8.0 * 192_000.0, 6_600_000.0), None);
        // The corners of the grid still lie inside it.
        assert!(sheet_name(-76_000.0, 6_570_000.0).is_some());
        assert!(sheet_name(-76_000.0 + 8.0 * 192_000.0 - 1.0, 6_600_000.0).is_some());
    }

    #[test]
    fn the_sheets_under_an_area_are_all_those_it_meets_and_no_others() {
        assert_eq!(sheets_under(&area()), ["L4134C1"]);
        // One metre either side of a sheet edge (389 000 is 100 sheets from the west edge of the grid).
        let across = BoundingBox {
            min_e: 388_999.0,
            min_n: 6_680_500.0,
            max_e: 389_001.0,
            max_n: 6_680_600.0,
        };
        assert_eq!(sheets_under(&across).len(), 2);
        let wide = BoundingBox {
            min_e: 386_000.0,
            min_n: 6_680_000.0,
            max_e: 392_000.0,
            max_n: 6_686_000.0,
        };
        let all = sheets_under(&wide);
        assert_eq!(all.len(), 9);
        let mut unique = all.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), all.len());
        assert!(all.iter().all(|s| is_sheet(s)));
    }

    #[test]
    fn only_a_name_of_a_sheet_is_taken_from_the_service() {
        assert!(is_sheet("L4134C1"));
        assert!(is_sheet("K2311A1"));
        assert!(!is_sheet("L4134C"));
        assert!(!is_sheet("../etc/p"));
        assert!(!is_sheet("O4134C1"));
        assert!(!is_sheet("L4534C1"));
        assert!(!is_sheet("L4134I1"));
        assert!(!is_sheet("L4134C5"));
        assert!(!is_sheet("L413AC1"));
        assert!(!is_sheet("l4134c1"));
    }

    #[test]
    fn the_body_names_the_process_the_sheets_and_the_newest_data() {
        let body = execution_body(&["L4134C1".into(), "L4134C2".into()]);
        assert!(
            body.contains("\"id\":\"laserkeilausaineisto_05_karttalehti\""),
            "{body}"
        );
        assert!(
            body.contains("\"mapSheetInput\":[\"L4134C1\",\"L4134C2\"]"),
            "{body}"
        );
        assert!(body.contains("\"fileFormatInput\":\"LAZ\""), "{body}");
        assert!(body.contains("\"dataSetInput\":\"Uusin\""), "{body}");
        assert!(serde_json::from_str::<serde_json::Value>(&body).is_ok());
    }

    const FILE: &str =
        "https://avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu/dl/v1/j1/L4134C1.laz";

    /// A fetcher that answers the POST that starts a job and the GETs from a map.
    struct JobFetcher(MapFetcher);

    impl Fetcher for JobFetcher {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.0.get(url)
        }

        fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
            assert!(url.ends_with("/execution"), "{url}");
            assert!(body.contains("\"mapSheetInput\":[\"L4134C1\"]"), "{body}");
            self.0.get(url)
        }
    }

    fn served(status: &str, files: &str) -> JobFetcher {
        let map = MapFetcher::default();
        map.insert(
            &format!("{API}/processes/{PROCESS}/execution"),
            br#"{"jobID":"j1","status":"accepted"}"#.to_vec(),
        );
        map.insert(
            &format!("{API}/jobs/j1"),
            format!("{{\"status\":\"{status}\",\"statusMessage\":\"nothing found\"}}").into_bytes(),
        );
        map.insert(
            &format!("{API}/jobs/j1/results"),
            format!("{{\"results\":[{files}]}}").into_bytes(),
        );
        map.insert(FILE, b"LASF".to_vec());
        JobFetcher(map)
    }

    /// One server error while the job is asked for its state or its files does not lose the job.
    #[test]
    fn a_server_error_while_the_job_is_asked_does_not_lose_it() {
        let fetcher = crate::rasters::tests::Stumbling {
            inner: served("successful", &result("L4134C1")),
            asked: Default::default(),
        };
        let offers = offers(&fetcher, &["L4134C1".to_string()], Duration::ZERO).unwrap();
        assert_eq!(offers.len(), 1);
        assert_eq!(fetcher.asked.borrow().len(), 2, "the state and the result");
    }

    fn result(sheet: &str) -> String {
        format!(
            "{{\"path\":\"https://avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu/dl/v1/j1/{sheet}.laz\",\
             \"lastModified\":\"2020-09-29T05:54:10.208478Z\",\"format\":\"LAZ\"}}"
        )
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
                today: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            NlsClouds::new().fetch(&mut env, &area())
        };
        (result, notes)
    }

    #[test]
    fn a_sheet_is_requested_downloaded_and_kept_with_the_day_of_the_scan() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served("successful", &result("L4134C1"));
        let (tiles, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        let tiles = tiles.unwrap();
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].record.tile, "L4134C1");
        assert_eq!(tiles[0].record.url, FILE);
        assert_eq!(
            tiles[0].record.published,
            NaiveDate::from_ymd_opt(2020, 9, 29)
        );
        assert_eq!(std::fs::read(&tiles[0].path).unwrap(), b"LASF");
        assert!(!tiles[0].path.with_extension("laz.part").exists());
        assert!(
            notes.contains(&"progress-downloading".to_string()),
            "{notes:?}"
        );
        // The next run takes it from the cache and asks nothing.
        struct Nothing;
        impl Fetcher for Nothing {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                panic!("asked for {url}");
            }
        }
        let (again, notes) = fetch_with(&Nothing, FetchMode::Online, scratch.path());
        let again = again.unwrap();
        assert_eq!(again.len(), 1);
        assert_eq!(
            again[0].record.published,
            NaiveDate::from_ymd_opt(2020, 9, 29)
        );
        assert!(notes.contains(&"progress-point-cloud-cached".to_string()));
        let cache = CacheDir::new(scratch.path().to_path_buf());
        assert_eq!(
            NlsClouds::new().cached(&cache, &again[0].record),
            Some(again[0].path.clone())
        );
    }

    #[test]
    fn offline_only_the_cache_serves_and_nothing_is_asked() {
        let scratch = tempfile::tempdir().unwrap();
        struct Nothing;
        impl Fetcher for Nothing {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                panic!("asked for {url}");
            }
        }
        let (tiles, _) = fetch_with(&Nothing, FetchMode::Offline, scratch.path());
        assert!(tiles.unwrap().is_empty());
        fetch_with(
            &served("successful", &result("L4134C1")),
            FetchMode::Online,
            scratch.path(),
        )
        .0
        .unwrap();
        assert_eq!(
            fetch_with(&Nothing, FetchMode::Offline, scratch.path())
                .0
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn a_job_that_found_nothing_leaves_the_sheet_out_and_is_no_error() {
        let scratch = tempfile::tempdir().unwrap();
        let (tiles, notes) = fetch_with(&served("failed", ""), FetchMode::Online, scratch.path());
        assert!(tiles.unwrap().is_empty());
        // Whether the sheet has no data or the service a fault, the person learns of it.
        assert_eq!(notes, ["warning-point-cloud-unavailable-skipped"]);
        // A name the service made up is no sheet and leaves nothing on the disk.
        let (tiles, notes) = fetch_with(
            &served("successful", &result("../../x")),
            FetchMode::Online,
            scratch.path(),
        );
        assert!(tiles.unwrap().is_empty());
        assert_eq!(notes, ["progress-point-cloud-not-published"]);
    }

    #[test]
    fn a_job_that_cannot_be_polled_is_an_error_and_not_an_empty_answer() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served("successful", &result("L4134C1"));
        fetcher
            .0
            .failing
            .borrow_mut()
            .push(format!("{API}/jobs/j1"));
        let (tiles, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        // Only a failed job is passed over; anything else ends the run.
        assert!(tiles.is_err(), "{notes:?}");
        let error = offers(&fetcher, &["L4134C1".to_string()], Duration::ZERO);
        assert!(error.is_err(), "{error:?}");
    }

    #[test]
    fn a_sheet_that_cannot_be_downloaded_is_left_out_with_a_warning_and_leaves_nothing_behind() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served("successful", &result("L4134C1"));
        fetcher.0.failing.borrow_mut().push(FILE.to_string());
        let (tiles, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert!(tiles.unwrap().is_empty());
        assert!(
            notes.contains(&"warning-point-cloud-unavailable-skipped".to_string()),
            "{notes:?}"
        );
        let dir = scratch.path().join("nls").join(DIR);
        let left: Vec<_> = std::fs::read_dir(&dir)
            .map(|d| d.filter_map(Result::ok).collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_page_in_place_of_a_sheet_is_not_kept() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served("successful", &result("L4134C1"));
        fetcher.0.insert(FILE, b"<html>".to_vec());
        let (tiles, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert!(tiles.unwrap().is_empty());
        assert!(
            notes.contains(&"warning-point-cloud-unavailable-skipped".to_string()),
            "{notes:?}"
        );
        fetcher.0.insert(FILE, b"LASF".to_vec());
        let (tiles, _) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert_eq!(tiles.unwrap().len(), 1);
    }

    #[test]
    fn the_backend_says_what_it_gives() {
        let info = NlsClouds::new().info;
        assert_eq!(info.epsg, 25835);
        assert_eq!(info.grid_km, 3);
        assert_eq!(info.source, "nls-laserkeilaus");
        assert_eq!(info.id.as_str(), "nls");
        assert!(info.left_out.is_empty());
    }

    #[test]
    fn the_estimate_counts_the_sheets_under_the_area_and_those_in_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let estimate = |bbox: BoundingBox| {
            NlsClouds::new().estimate(
                &EstimateArea {
                    region_bbox: RegionBox::in_region_crs(bbox),
                    map_bbox: bbox,
                    today: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
                },
                &EstimateEnv { cache: &cache },
            )
        };
        let small = estimate(area());
        assert_eq!(small.len(), 1);
        assert!((small[0].megabytes - 45.9).abs() < 1e-9);
        assert!(!small[0].cached);
        assert_eq!(small[0].part, Part::PointCloud);
        assert_eq!(small[0].store, Store::Cache);
        assert!(small[0].what.contains("L4134C1"));
        fetch_with(
            &served("successful", &result("L4134C1")),
            FetchMode::Online,
            scratch.path(),
        )
        .0
        .unwrap();
        assert!(estimate(area())[0].cached);
    }

    #[test]
    fn what_another_run_left_at_a_part_name_does_not_stop_a_download() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served("successful", &result("L4134C1"));
        let first = fetch_with(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let path = first[0].path.clone();
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir_all(path.with_extension("laz.part")).unwrap();
        let (tiles, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert_eq!(tiles.unwrap().len(), 1, "{notes:?}");
    }
}
