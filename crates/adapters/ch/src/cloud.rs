// SPDX-License-Identifier: AGPL-3.0-or-later

//! The laser point clouds of Switzerland: swissSURFACE3D, classified returns in 1 km tiles of
//! about 140 MB (LAS 1.2 in a zip, 13 returns per m², classes 2 ground, 3 vegetation, 6
//! buildings), for the vegetation of forest maps (ADR 0213). The tiles are in LV95 and the engine
//! reads only clouds in the CRS of the map, so each tile is converted once: unpacked, every
//! return moved into UTM 32 (heights stay as they are, in the same system as swissALTI3D) and
//! kept in the cache as a LAZ file of its own, where `derive` finds it like any other tile.

use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::note::Arg;
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::cache_tiles::{self, Listed};
use freemapper_sources::laz_move;
use freemapper_sources::stac;

use crate::lv95::Lv95;
use crate::rasters::{PROVIDER, STAC_API, area_in_lv95, cell, degrees, newest_per_cell};

/// The collection of the point clouds of swissSURFACE3D.
pub const COLLECTION: &str = "ch.swisstopo.swisssurface3d";

/// The folder of the converted tiles below the cache folder of the provider.
const DIR: &str = "pointcloud";

/// MB of a tile of 1 km² in the zip (138 MB and 148 MB measured in Bern and in the Alps).
const MB_PER_KM2: f64 = 140.0;

/// The most a zip may have: about four times what the heaviest seen weighs.
const MAX_ZIP_BYTES: u64 = 600 << 20;

/// The most a laser file may have unpacked.
const MAX_LAS_BYTES: u64 = 2 << 30;

/// The side of a tile in metres.
const TILE_M: f64 = 1000.0;

/// The point clouds of swisstopo.
pub struct SwisstopoClouds {
    info: PointCloudInfo,
}

impl SwisstopoClouds {
    pub fn new() -> Self {
        Self {
            info: PointCloudInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: PROVIDER.to_string(),
                source: "swisstopo-swisssurface3d".to_string(),
                // The converted tiles are in UTM 32, the CRS of every map in Switzerland.
                epsg: Crs::Utm32.epsg(),
                grid_km: 1,
                // Class 3 holds all vegetation; 6 (buildings) and the rest `derive` leaves out
                // for every provider.
                left_out: Vec::new(),
            },
        }
    }

    fn dir(&self, cache: &CacheDir) -> PathBuf {
        cache.provider_dir(&self.info.cache_dir).join(DIR)
    }
}

impl Default for SwisstopoClouds {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether `id` is a name that can be a file name: letters, digits and `_-`, as the ids of the
/// catalogue are. The id comes from a server and is joined to a path.
fn is_name(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Of the tiles of a cell the one of the newest flight, as the online search picks it
/// ([`newest_per_cell`]). The id names the flight year before the cell
/// (`swisssurface3d_2023_2599-1198`), so the greatest id of a cell is its newest flight.
fn newest_flights(tiles: Vec<PointCloudTile>) -> Vec<PointCloudTile> {
    let cell = |tile: &PointCloudTile| tile.record.tile.rsplit('_').next().map(str::to_string);
    let mut chosen: Vec<PointCloudTile> = Vec::new();
    for tile in tiles {
        match chosen.iter_mut().find(|held| cell(held) == cell(&tile)) {
            Some(held) if tile.record.tile > held.record.tile => *held = tile,
            Some(_) => {}
            None => chosen.push(tile),
        }
    }
    chosen
}

fn file_of(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.laz"))
}

/// Unpacks the first `.las` of the zip `zip` into the file `out`, which may hold `max` bytes at
/// most (the part file is deleted by the caller when it was more).
fn unpack(zip: &Path, out: &Path, max: u64) -> Result<(), String> {
    let file = File::open(zip).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).map_err(|e| e.to_string())?;
        if !member
            .name()
            .is_ok_and(|name| name.to_lowercase().ends_with(".las"))
        {
            continue;
        }
        let mut target = File::create(out).map_err(|e| e.to_string())?;
        let mut limited = std::io::Read::take(&mut member, max + 1);
        let bytes = std::io::copy(&mut limited, &mut target).map_err(|e| e.to_string())?;
        target.flush().map_err(|e| e.to_string())?;
        if bytes > max {
            return Err("the laser file in the zip is too large".to_string());
        }
        return Ok(());
    }
    Err("the zip holds no laser file".to_string())
}

/// Writes the returns of the LAS file `from` (in LV95) into the LAZ file `to` in UTM 32: the
/// same returns with the same classes, echoes and times, their positions moved, their heights
/// kept.
fn convert(from: &Path, to: &Path) -> Result<(), String> {
    laz_move::convert(from, to, |p| {
        Lv95 {
            easting: p.easting,
            northing: p.northing,
        }
        .to_project(Crs::Utm32)
    })
}

/// The tile `id` converted into `path`: downloaded, unpacked and moved, through part files that
/// are gone afterwards, whatever came of it.
fn make(env: &mut AdapterEnv<'_>, url: &str, id: &str, path: &Path) -> Result<(), FetchError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    // The flights since 2024 come as COPC (LAZ), the older ones as LAS in a zip.
    let zipped = url.ends_with(".zip");
    let zip = cache_tiles::part_name(&dir.join(format!("{id}.zip")));
    let las_file = cache_tiles::part_name(&dir.join(format!("{id}.las")));
    let laz = cache_tiles::part_name(path);
    let corrupt = |message: String| FetchError::CorruptArchive {
        url: url.to_string(),
        message,
    };
    let source = if zipped { &zip } else { &las_file };
    let result = env
        .fetcher
        .download_to(url, source, MAX_ZIP_BYTES, env.progress)
        .and_then(|()| {
            if !zipped {
                return Ok(());
            }
            unpack(&zip, &las_file, MAX_LAS_BYTES).map_err(corrupt)
        })
        .and_then(|()| {
            // The download is gone before the long step, which needs the room.
            let _ = std::fs::remove_file(&zip);
            (env.progress)(freemapper_adapter_api::note!(
                "progress-model-read",
                model = freemapper_adapter_api::note::model(&format!(
                    "swisstopo point cloud {id} (to UTM 32)"
                ))
            ));
            convert(&las_file, &laz).map_err(corrupt)
        })
        .and_then(|()| {
            std::fs::rename(&laz, path).map_err(|e| FetchError::Io(path.to_path_buf(), e))
        });
    for part in [&zip, &las_file, &laz] {
        let _ = std::fs::remove_file(part);
    }
    result
}

impl PointCloudBackend for SwisstopoClouds {
    fn info(&self) -> &PointCloudInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
        let dir = self.dir(env.cache);
        if env.mode == freemapper_adapter_api::fetch::FetchMode::Offline {
            return Ok(newest_flights(laz_move::cached_tiles(&dir, bbox, is_name)));
        }
        let Some(lv95) = area_in_lv95(Crs::Utm32, bbox) else {
            return Ok(Vec::new());
        };
        let items = newest_per_cell(stac::search(
            env.fetcher,
            STAC_API,
            COLLECTION,
            degrees(&lv95),
            100,
        )?);
        let mut tiles = Vec::new();
        for item in &items {
            let id = item.id.as_str();
            let Some(asset) = [".copc.laz", ".las.zip"].iter().find_map(|kind| {
                item.assets
                    .iter()
                    .find(|(name, _)| name.ends_with(kind))
                    .map(|(_, asset)| asset)
            }) else {
                (env.progress)(freemapper_adapter_api::note!(
                    "warning-point-cloud-unavailable-skipped",
                    tile = cell(item),
                    reason = Arg::error(FetchError::CorruptArchive {
                        url: format!("{STAC_API}/collections/{COLLECTION}/items/{id}"),
                        message: "no laser file in a format freemapper reads".to_string(),
                    })
                ));
                continue;
            };
            if !is_name(id) {
                continue;
            }
            tiles.push(Listed {
                id: id.to_string(),
                label: cell(item).to_string(),
                url: asset.href.clone(),
                published: item
                    .datetime
                    .as_deref()
                    .and_then(|day| NaiveDate::parse_from_str(day.get(..10)?, "%Y-%m-%d").ok()),
            });
        }
        cache_tiles::fetch_tiles(
            env,
            &dir,
            &tiles,
            |dir, tile| file_of(dir, &tile.id),
            |env, tile, path| Ok(make(env, &tile.url, &tile.id, path)?),
        )
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_name(&record.tile)
            .then(|| file_of(&self.dir(cache), &record.tile))
            .and_then(|path| cache_tiles::cached_tile(&path))
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let Some(lv95) = area_in_lv95(Crs::Utm32, &area.map_bbox) else {
            return Vec::new();
        };
        let cells = |from: f64, to: f64| {
            ((to / TILE_M).floor() - (from / TILE_M).floor() + 1.0).max(1.0) as usize
        };
        let count = cells(lv95.min_e, lv95.max_e) * cells(lv95.min_n, lv95.max_n);
        // A converted tile of the cache that lies under the area is not downloaded again.
        let held = newest_flights(laz_move::cached_tiles(
            &self.dir(env.cache),
            &area.map_bbox,
            is_name,
        ))
        .len();
        (0..count)
            .map(|n| EstimateItem {
                what: "swisstopo point cloud (swissSURFACE3D, 1 km tile)".to_string(),
                megabytes: MB_PER_KM2,
                cached: n < held,
                part: Part::PointCloud,
                store: Store::Cache,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::geometry::RegionBox;

    use chrono::NaiveDate;
    use freemapper_adapter_api::fetch::{FetchMode, Fetcher};
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;

    use super::*;

    const ID: &str = "swisssurface3d_2023_2599-1198";
    const URL: &str = "https://data.geo.admin.ch/tile-2599-1198.las.zip";

    /// A returns of the tile 2599-1198: position in LV95, height, class and echoes.
    struct Echo {
        x: f64,
        y: f64,
        z: f64,
        class: u8,
        number: u8,
        of: u8,
    }

    fn echoes() -> Vec<Echo> {
        (0..300)
            .map(|i| Echo {
                x: 2_599_010.0 + f64::from(i % 20) * 49.5,
                y: 1_198_010.0 + f64::from(i / 20) * 66.0,
                z: 560.0 + f64::from(i) * 0.03,
                class: [2, 3, 6][i as usize % 3],
                number: [1, 1, 2][i as usize % 3],
                of: [1, 2, 2][i as usize % 3],
            })
            .collect()
    }

    /// The bytes of a LAS file of `echoes` in LV95 as swisstopo has them (format 1), written as
    /// LAS `version`: 1.2 as the files are, 1.4 to hold return numbers that a 1.2 header cannot.
    fn las_bytes(version: (u8, u8), echoes: &[Echo]) -> Vec<u8> {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("tile.las");
        let mut builder = las::Builder::from(version);
        builder.point_format = las::point::Format::new(1).unwrap();
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(2_599_000.0),
            y: transform(1_198_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        for (i, e) in echoes.iter().enumerate() {
            writer
                .write_point(las::Point {
                    x: e.x,
                    y: e.y,
                    z: e.z,
                    classification: las::point::Classification::new(e.class).unwrap(),
                    return_number: e.number,
                    number_of_returns: e.of,
                    gps_time: Some(1000.0 + i as f64),
                    ..las::Point::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        std::fs::read(&path).unwrap()
    }

    /// The bytes of a zip with `content` in a member called `name`.
    fn zip_of(name: &str, content: &[u8]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content).unwrap();
        zip.finish().unwrap().into_inner()
    }

    /// The bytes of a zip with a LAS 1.2 file of `echoes` in it.
    fn zipped(name: &str, echoes: &[Echo]) -> Vec<u8> {
        zip_of(name, &las_bytes((1, 2), echoes))
    }

    fn item(id: &str, datetime: &str, href: &str) -> String {
        format!(
            r#"{{"id":"{id}","collection":"x","properties":{{"datetime":"{datetime}"}},
            "assets":{{"{id}_2056_5728.las.zip":{{"href":"{href}"}}}}}}"#
        )
    }

    fn catalogue(items: &[String]) -> Vec<u8> {
        format!(
            r#"{{"type":"FeatureCollection","features":[{}],"links":[]}}"#,
            items.join(",")
        )
        .into_bytes()
    }

    /// The services: the catalogue with the tile and an older flight of it (listed second, never
    /// read), and the zip of the tile when `with_zip`.
    fn served(with_zip: bool) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={COLLECTION}"),
            catalogue(&[
                item(ID, "2023-01-01T00:00:00Z", URL),
                item(
                    "swisssurface3d_2019_2599-1198",
                    "2019-01-01T00:00:00Z",
                    "https://data.geo.admin.ch/older.las.zip",
                ),
            ]),
        );
        if with_zip {
            fetcher.insert(URL, zipped("2599_1198.las", &echoes()));
        }
        fetcher
    }

    /// An area of 200 m by 200 m in UTM 32 in the middle of the tile 2599-1198: LV95
    /// 2 599 400 to 2 599 600 and 1 198 400 to 1 198 600.
    fn area() -> BoundingBox {
        let c = Lv95 {
            easting: 2_599_500.0,
            northing: 1_198_500.0,
        }
        .to_project(Crs::Utm32);
        BoundingBox {
            min_e: c.easting - 100.0,
            min_n: c.northing - 100.0,
            max_e: c.easting + 100.0,
            max_n: c.northing + 100.0,
        }
    }

    fn fetch_with(
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        cache: &Path,
        bbox: &BoundingBox,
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
                today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            SwisstopoClouds::new().fetch(&mut env, bbox)
        };
        (result, notes)
    }

    fn read(path: &Path) -> (las::Header, Vec<las::Point>) {
        let mut reader = las::Reader::from_path(path).unwrap();
        let header = reader.header().clone();
        let mut data = las::PointDataBuilder::new().for_header(&header).build();
        let mut points = Vec::new();
        while reader.fill_points(100_000, &mut data).unwrap() > 0 {
            points.extend(data.points().map(Result::unwrap));
        }
        (header, points)
    }

    #[test]
    fn a_tile_is_downloaded_unpacked_and_converted_into_utm_32_with_all_it_had() {
        let scratch = tempfile::tempdir().unwrap();
        let (result, notes) = fetch_with(&served(true), FetchMode::Online, scratch.path(), &area());
        let tiles = result.unwrap();
        assert_eq!(tiles.len(), 1, "{notes:?}");
        let tile = &tiles[0];
        assert_eq!(tile.record.tile, ID);
        assert_eq!(tile.record.url, URL);
        assert_eq!(tile.record.published, NaiveDate::from_ymd_opt(2023, 1, 1));
        assert_eq!(
            tile.path,
            scratch
                .path()
                .join("swisstopo/pointcloud/swisssurface3d_2023_2599-1198.laz")
        );
        let (header, points) = read(&tile.path);
        // LAZ: the high bit of the point format in the header of the file says so.
        let raw = std::fs::read(&tile.path).unwrap();
        assert_eq!(raw[104] & 0x80, 0x80, "not compressed: {}", raw[104]);
        assert_eq!(points.len(), 300);
        for (point, echo) in points.iter().zip(echoes()) {
            let utm = Lv95 {
                easting: echo.x,
                northing: echo.y,
            }
            .to_project(Crs::Utm32);
            assert!(
                (point.x - utm.easting).abs() < 0.0101,
                "{} {}",
                point.x,
                utm.easting
            );
            assert!((point.y - utm.northing).abs() < 0.0101);
            assert!((point.z - echo.z).abs() < 0.0101);
            assert_eq!(u8::from(point.classification), echo.class);
            assert_eq!(
                (point.return_number, point.number_of_returns),
                (echo.number, echo.of)
            );
        }
        assert_eq!(points[7].gps_time, Some(1007.0));
        // The box in the header is the box of the moved returns, in the CRS of the map.
        let moved: Vec<_> = echoes()
            .iter()
            .map(|e| {
                Lv95 {
                    easting: e.x,
                    northing: e.y,
                }
                .to_project(Crs::Utm32)
            })
            .collect();
        let extreme = |f: fn(&freemapper_georef::crs::ProjectedPoint) -> f64, high: bool| {
            let values = moved.iter().map(f);
            if high {
                values.fold(f64::NEG_INFINITY, f64::max)
            } else {
                values.fold(f64::INFINITY, f64::min)
            }
        };
        let bounds = header.bounds();
        assert!((bounds.min.x - extreme(|p| p.easting, false)).abs() < 0.0101);
        assert!((bounds.max.x - extreme(|p| p.easting, true)).abs() < 0.0101);
        assert!((bounds.min.y - extreme(|p| p.northing, false)).abs() < 0.0101);
        assert!((bounds.max.y - extreme(|p| p.northing, true)).abs() < 0.0101);
        // Heights are the heights that were.
        assert!((bounds.min.z - 560.0).abs() < 0.0101 && (bounds.max.z - 568.97).abs() < 0.0101);
        // The offsets are whole metres 10 to 11 m below the lowest corner, so no return lies below.
        for (offset, low) in [
            (header.transforms().x.offset, bounds.min.x),
            (header.transforms().y.offset, bounds.min.y),
        ] {
            assert!(low - offset > 9.0 && low - offset < 12.0, "{offset} {low}");
        }
        // The parts of the work are gone.
        let left: Vec<String> = std::fs::read_dir(tile.path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["swisssurface3d_2023_2599-1198.laz"]);
    }

    #[test]
    fn returns_numbered_above_five_are_kept_as_five_because_a_las_1_2_header_cannot_count_more() {
        // Files of swisstopo hold returns 6 and 7 although they say LAS 1.2; a 1.4 file stands
        // in for them here.
        let mut many = echoes();
        for (i, e) in many.iter_mut().enumerate().take(30) {
            e.number = [6, 7, 5][i % 3];
            e.of = 7;
        }
        let scratch = tempfile::tempdir().unwrap();
        let (from, to) = (
            scratch.path().join("in.las"),
            scratch.path().join("out.laz"),
        );
        std::fs::write(&from, las_bytes((1, 4), &many)).unwrap();
        convert(&from, &to).unwrap();
        let (header, points) = read(&to);
        assert_eq!((header.version().major, header.version().minor), (1, 2));
        assert_eq!(points.len(), 300);
        for (i, (point, echo)) in points.iter().zip(&many).enumerate() {
            assert_eq!(point.return_number, echo.number.min(5), "{i}");
            // The number of returns is not touched: 7 is a number a 1.2 file can hold.
            assert_eq!(point.number_of_returns, echo.of, "{i}");
        }
        assert_eq!(points[0].return_number, 5);
        assert_eq!(points[1].return_number, 5);
        assert_eq!(points[2].return_number, 5);
        assert_eq!(points[3].return_number, 5);
    }

    #[test]
    fn a_laser_file_that_ends_inside_its_returns_is_an_error_and_never_a_panic() {
        let scratch = tempfile::tempdir().unwrap();
        let whole = las_bytes((1, 2), &echoes());
        let (from, to) = (
            scratch.path().join("in.las"),
            scratch.path().join("out.laz"),
        );
        std::fs::write(&from, &whole[..whole.len() - 1000]).unwrap();
        let error = convert(&from, &to).unwrap_err();
        assert!(!error.is_empty());
        // Nor a file that is no laser file, nor one that is not there.
        std::fs::write(&from, b"not a laser file at all").unwrap();
        assert!(convert(&from, &to).is_err());
        assert!(convert(&scratch.path().join("missing.las"), &to).is_err());
        // The same through a fetch: the zip holds the cut file, the tile is left out.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={COLLECTION}"),
            catalogue(&[item(ID, "2023-01-01T00:00:00Z", URL)]),
        );
        fetcher.insert(URL, zip_of("2599_1198.las", &whole[..whole.len() - 1000]));
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path(), &area());
        assert!(result.unwrap().is_empty());
        assert!(notes.contains(&"warning-point-cloud-unavailable-skipped".to_string()));
        let left = std::fs::read_dir(scratch.path().join("swisstopo/pointcloud"))
            .map(|d| d.count())
            .unwrap_or(0);
        assert_eq!(left, 0);
    }

    #[test]
    fn a_laser_file_may_have_the_size_of_the_limit_and_not_one_byte_more() {
        let scratch = tempfile::tempdir().unwrap();
        let zip = scratch.path().join("t.zip");
        std::fs::write(&zip, zip_of("a.las", &[7u8; 100])).unwrap();
        let out = scratch.path().join("a.las");
        assert_eq!(unpack(&zip, &out, 100), Ok(()));
        assert_eq!(std::fs::read(&out).unwrap().len(), 100);
        let error = unpack(&zip, &out, 99).unwrap_err();
        assert!(error.contains("too large"), "{error}");
        assert_eq!(unpack(&zip, &out, 101), Ok(()));
    }

    /// The cache can hold two flights of a cell: swisstopo flew it again, and an online run
    /// fetched the new flight beside the old one. Offline gives the newest alone, as online does;
    /// both together would count every return of the cell twice.
    #[test]
    fn offline_gives_the_newest_flight_of_a_cell_alone() {
        let scratch = tempfile::tempdir().unwrap();
        fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        struct Nothing;
        impl Fetcher for Nothing {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                panic!("asked for {url}");
            }
        }
        let (first, _) = fetch_with(&Nothing, FetchMode::Offline, scratch.path(), &area());
        let held = first.unwrap().remove(0);
        let (year, cell) = (
            ID.split('_').nth(1).unwrap(),
            ID.rsplit('_').next().unwrap(),
        );
        let older = ID.replace(year, "2001");
        let newer = ID.replace(year, "2999");
        assert!(older.ends_with(cell) && newer.ends_with(cell));
        for id in [&older, &newer] {
            std::fs::copy(&held.path, held.path.with_file_name(format!("{id}.laz"))).unwrap();
        }
        let (offline, _) = fetch_with(&Nothing, FetchMode::Offline, scratch.path(), &area());
        let ids: Vec<String> = offline
            .unwrap()
            .into_iter()
            .map(|tile| tile.record.tile)
            .collect();
        assert_eq!(ids, [newer]);
    }

    #[test]
    fn a_tile_in_the_cache_is_not_downloaded_again_and_offline_the_cache_alone_serves() {
        let scratch = tempfile::tempdir().unwrap();
        fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        // The catalogue answers, the zip does not exist any more: the tile is in the cache.
        let (again, notes) = fetch_with(&served(false), FetchMode::Online, scratch.path(), &area());
        assert_eq!(again.unwrap().len(), 1);
        assert!(
            notes.contains(&"progress-point-cloud-cached".to_string()),
            "{notes:?}"
        );
        assert!(!notes.contains(&"progress-downloading".to_string()));
        // Offline nothing is asked at all.
        struct Nothing;
        impl Fetcher for Nothing {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                panic!("asked for {url}");
            }
        }
        let (offline, _) = fetch_with(&Nothing, FetchMode::Offline, scratch.path(), &area());
        let tiles = offline.unwrap();
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].record.tile, ID);
        // A box far from the tile gets none.
        let far = BoundingBox {
            min_e: 700_000.0,
            max_e: 700_100.0,
            ..area()
        };
        assert!(
            fetch_with(&Nothing, FetchMode::Offline, scratch.path(), &far)
                .0
                .unwrap()
                .is_empty()
        );
        // And a cache that has nothing gets none.
        let empty = tempfile::tempdir().unwrap();
        assert!(
            fetch_with(&Nothing, FetchMode::Offline, empty.path(), &area())
                .0
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_tile_that_cannot_be_read_is_left_out_with_a_warning_and_leaves_nothing_behind() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={COLLECTION}"),
            catalogue(&[
                item("swisssurface3d_2023_2599-1198", "2023-01-01T00:00:00Z", URL),
                item(
                    "swisssurface3d_2023_2600-1198",
                    "2023-01-01T00:00:00Z",
                    "https://data.geo.admin.ch/bad.las.zip",
                ),
                item(
                    "swisssurface3d_2023_2601-1198",
                    "2023-01-01T00:00:00Z",
                    "https://data.geo.admin.ch/text.las.zip",
                ),
                item(
                    "swisssurface3d_2023_2602-1198",
                    "2023-01-01T00:00:00Z",
                    "https://example.org/foreign.las.zip",
                ),
            ]),
        );
        fetcher.insert(URL, zipped("2599_1198.las", &echoes()));
        fetcher.insert(
            "https://data.geo.admin.ch/bad.las.zip",
            b"this is no zip".to_vec(),
        );
        let mut text = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        text.start_file("readme.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        text.write_all(b"no laser data here").unwrap();
        fetcher.insert(
            "https://data.geo.admin.ch/text.las.zip",
            text.finish().unwrap().into_inner(),
        );
        let wide = BoundingBox {
            max_e: area().max_e + 3000.0,
            ..area()
        };
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path(), &wide);
        let tiles = result.unwrap();
        assert_eq!(tiles.len(), 1, "{notes:?}");
        assert_eq!(tiles[0].record.tile, ID);
        assert_eq!(
            notes
                .iter()
                .filter(|n| *n == "warning-point-cloud-unavailable-skipped")
                .count(),
            3,
            "{notes:?}"
        );
        let left: Vec<String> = std::fs::read_dir(scratch.path().join("swisstopo/pointcloud"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["swisssurface3d_2023_2599-1198.laz"]);
    }

    /// An item whose only asset is `{id}_2056_5728.{kind}`.
    fn item_of(id: &str, kind: &str, href: &str) -> String {
        item(id, "2024-01-01T00:00:00Z", href).replace("las.zip\":", &format!("{kind}\":"))
    }

    /// The returns as the flights of 2024 have them: LAZ 1.4 of format 6.
    fn copc_bytes(echoes: &[Echo]) -> Vec<u8> {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("tile.laz");
        let mut builder = las::Builder::from((1, 4));
        builder.point_format = las::point::Format::new(6).unwrap();
        builder.point_format.is_compressed = true;
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(2_599_000.0),
            y: transform(1_198_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        for e in echoes {
            writer
                .write_point(las::Point {
                    x: e.x,
                    y: e.y,
                    z: e.z,
                    classification: las::point::Classification::new(e.class).unwrap(),
                    return_number: e.number,
                    number_of_returns: e.of,
                    gps_time: Some(1.0),
                    ..Default::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        std::fs::read(&path).unwrap()
    }

    #[test]
    fn a_tile_of_a_newer_flight_comes_as_a_copc_file() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        let url = "https://data.geo.admin.ch/tile-2599-1198.copc.laz";
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={COLLECTION}"),
            catalogue(&[item_of(ID, "copc.laz", url)]),
        );
        let mut returns = echoes();
        returns[0].number = 7;
        returns[0].of = 9;
        fetcher.insert(url, copc_bytes(&returns));
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path(), &area());
        let tiles = result.unwrap();
        assert_eq!(tiles.len(), 1, "{notes:?}");
        let (header, points) = read(&tiles[0].path);
        assert_eq!((header.version().major, header.version().minor), (1, 4));
        assert_eq!(points.len(), returns.len());
        // Format 6 counts up to 15 returns: nothing is clamped.
        assert_eq!(points[0].return_number, 7);
    }

    #[test]
    fn a_tile_in_a_format_that_cannot_be_read_is_named_in_a_warning() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={COLLECTION}"),
            catalogue(&[item_of(ID, "xyz.zip", URL)]),
        );
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path(), &area());
        assert!(result.unwrap().is_empty());
        assert_eq!(notes, ["warning-point-cloud-unavailable-skipped"]);
    }

    #[test]
    fn a_name_from_the_catalogue_is_a_file_name_or_the_tile_is_left_out() {
        for good in ["swisssurface3d_2023_2599-1198", "a", "A-b_9"] {
            assert!(is_name(good), "{good}");
        }
        for bad in ["", "../x", "a/b", "a\\b", "a.b", "é", " ", &"x".repeat(81)] {
            assert!(!is_name(bad), "{bad}");
        }
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={COLLECTION}"),
            catalogue(&[item("../../escape", "2023-01-01T00:00:00Z", URL)]),
        );
        fetcher.insert(URL, zipped("2599_1198.las", &echoes()));
        let (result, _) = fetch_with(&fetcher, FetchMode::Online, scratch.path(), &area());
        assert!(result.unwrap().is_empty());
        assert!(!scratch.path().join("escape.laz").exists());
        // The same for what the cache is asked for.
        let backend = SwisstopoClouds::new();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let record = |tile: &str| PointCloudRecord {
            tile: tile.to_string(),
            url: String::new(),
            published: None,
        };
        assert!(backend.cached(&cache, &record("../x")).is_none());
        assert!(backend.cached(&cache, &record(ID)).is_none());
        fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        assert!(
            backend
                .cached(&cache, &record(ID))
                .is_some_and(|p| p.exists())
        );
    }

    #[test]
    fn the_backend_says_what_it_gives_and_a_tile_beside_the_area_is_not_asked_for() {
        let info = SwisstopoClouds::new().info;
        assert_eq!(info.epsg, 25832);
        assert_eq!(info.grid_km, 1);
        assert_eq!(info.source, "swisstopo-swisssurface3d");
        assert_eq!(info.id.as_str(), "swisstopo");
        assert!(info.left_out.is_empty());
        // A box in the sea of nowhere has no position in LV95: nothing is asked.
        let nowhere = BoundingBox {
            min_e: 1.0e12,
            min_n: 1.0e12,
            max_e: 1.0e12 + 10.0,
            max_n: 1.0e12 + 10.0,
        };
        struct Nothing;
        impl Fetcher for Nothing {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                panic!("asked for {url}");
            }
        }
        let scratch = tempfile::tempdir().unwrap();
        assert!(
            fetch_with(&Nothing, FetchMode::Online, scratch.path(), &nowhere)
                .0
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn the_estimate_counts_the_tiles_under_the_area_and_those_in_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let estimate = |bbox: BoundingBox| {
            SwisstopoClouds::new().estimate(
                &EstimateArea {
                    region_bbox: RegionBox::in_region_crs(bbox),
                    map_bbox: bbox,
                    today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
                },
                &EstimateEnv { cache: &cache },
            )
        };
        // 200 m by 200 m inside one tile of LV95: one tile of 140 MB, stored in the cache, as a
        // point cloud.
        let small = estimate(area());
        assert_eq!(small.len(), 1);
        for item in &small {
            assert_eq!(item.megabytes, 140.0);
            assert!(!item.cached);
            assert_eq!(item.part, Part::PointCloud);
            assert_eq!(item.store, Store::Cache);
            assert!(item.what.contains("swissSURFACE3D"));
        }
        // 3.2 km by 1.2 km: four or five tiles from west to east, two or three from south to north.
        let wide = estimate(BoundingBox {
            max_e: area().min_e + 3200.0,
            max_n: area().min_n + 1200.0,
            ..area()
        });
        assert!((8..=15).contains(&wide.len()), "{}", wide.len());
        assert!(wide.len() > small.len());
        // A tile that lies under the area is cached, once it was fetched.
        fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        let held = estimate(area());
        assert_eq!(held.len(), 1);
        assert!(held[0].cached);
        // An area without a position in LV95 has no tiles.
        assert!(
            estimate(BoundingBox {
                min_e: 1.0e12,
                min_n: 1.0e12,
                max_e: 1.0e12 + 10.0,
                max_n: 1.0e12 + 10.0,
            })
            .is_empty()
        );
    }

    #[test]
    fn what_another_run_left_at_a_part_name_does_not_stop_a_download() {
        let scratch = tempfile::tempdir().unwrap();
        let dir = scratch.path().join("swisstopo/pointcloud");
        std::fs::create_dir_all(dir.join(format!("{}.laz.part", ID))).unwrap();
        let (result, notes) = fetch_with(&served(true), FetchMode::Online, scratch.path(), &area());
        assert_eq!(result.unwrap().len(), 1, "{notes:?}");
    }

    #[test]
    fn a_folder_at_the_place_of_a_tile_is_not_a_cached_tile() {
        let scratch = tempfile::tempdir().unwrap();
        let dir = scratch.path().join("swisstopo/pointcloud");
        std::fs::create_dir_all(dir.join(format!("{}.laz", ID))).unwrap();
        let record = freemapper_adapter_api::pointcloud::PointCloudRecord {
            tile: ID.to_string(),
            url: String::new(),
            published: None,
        };
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().to_path_buf());
        assert!(SwisstopoClouds::new().cached(&cache, &record).is_none());
    }
}
