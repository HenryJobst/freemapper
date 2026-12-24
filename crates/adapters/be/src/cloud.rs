// SPDX-License-Identifier: AGPL-3.0-or-later

//! The laser point clouds of Flanders (DHMV II, Digitaal Vlaanderen), for the vegetation of
//! forest maps. The open LiDAR portal lists its tiles in a WFS: strips of single flights cut at
//! 500 m, LAZ files of about 15 MB, in Lambert 72 with the heights of the DHMV II. Their classes
//! are only 1 (not classified, which holds the vegetation and the buildings), 2 (ground) and 9
//! (water); `derive` takes what stands above the ground and leaves the buildings out with the
//! footprints of the cadastre. The engine reads only clouds in the CRS of the map, so each tile is
//! converted once into UTM 31 and kept in the cache as a LAZ file of its own, heights as they are.
//!
//! Wallonia gives its point clouds only as ZIPs of a province and Brussels as ZIPs of 1.7 GB per
//! tile, so those regions have none (`docs/regions/belgium-reference.md`).

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::NaiveDate;
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::FetchMode;
use freemapper_adapter_api::note::Arg;
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use serde_json::Value;

use crate::lambert72::Lambert72;
use crate::rasters::{PROVIDER, Regions, Territory};

/// The WFS of the tile index of the open LiDAR portal.
pub const INDEX: &str = "https://remotesensing.vlaanderen.be/services/openlidar/wfs";

/// The folder the files of the index lie under.
pub const DOWNLOAD: &str = "https://remotesensing.vlaanderen.be/download/openlidar/";

/// The layer of the tiles of the DHMV II.
const LAYER: &str = "openlidar:LiDAR_DHMV_II_LAZtiles";

/// The folder of the converted tiles below the cache folder of the provider.
const DIR: &str = "pointcloud";

/// The most tiles one answer of the index holds.
const MAX_FEATURES: usize = 2000;

/// The most a tile may weigh as it is downloaded: about five times what the heaviest seen
/// (15 MB for 2.7 million returns) weighs.
const MAX_TILE_BYTES: u64 = 100 << 20;

/// MB of a cell of 500 m: two flight strips of about 15 MB lie over most of it.
const MB_PER_CELL: f64 = 30.0;

/// The side of a cell of the index in metres.
const CELL_M: f64 = 500.0;

/// What the box of the area is widened by when the index is asked, in metres.
const MARGIN_M: f64 = 10.0;

/// The highest return number the header of a LAS 1.2 file can count.
const MAX_RETURN_NUMBER: u8 = 5;

/// The returns converted at a time.
const CHUNK_POINTS: u64 = 1 << 20;

/// The point clouds of Flanders.
pub struct FlandersClouds {
    info: PointCloudInfo,
    regions: Arc<Regions>,
}

impl FlandersClouds {
    pub fn new(regions: Arc<Regions>) -> Self {
        Self {
            info: PointCloudInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: PROVIDER.to_string(),
                source: "dhmv-ii-laz".to_string(),
                // The converted tiles are in UTM 31, the CRS of every map in Belgium.
                epsg: Crs::Utm31.epsg(),
                grid_km: 1,
                left_out: Vec::new(),
            },
            regions,
        }
    }

    fn dir(&self, cache: &CacheDir) -> PathBuf {
        cache.provider_dir(&self.info.cache_dir).join(DIR)
    }

    /// Whether the middle of `bbox` (UTM 31) lies in Flanders, the only region with clouds.
    fn in_flanders(&self, bbox: &BoundingBox) -> bool {
        self.regions.at(
            (bbox.min_e + bbox.max_e) / 2.0,
            (bbox.min_n + bbox.max_n) / 2.0,
        ) == Some(Territory::Flanders)
    }
}

/// Whether `id` is a name that can be a file name: letters, digits and `_-`, as the names of the
/// index are. The name comes from a server and is joined to a path.
fn is_name(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn file_of(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.laz"))
}

/// The box of `bbox` (UTM 31) in Lambert 72, widened by [`MARGIN_M`]: the corners moved, which
/// holds the area because it is small against the country.
fn in_lambert(bbox: &BoundingBox) -> Option<BoundingBox> {
    let mut out: Option<BoundingBox> = None;
    for (easting, northing) in [
        (bbox.min_e, bbox.min_n),
        (bbox.min_e, bbox.max_n),
        (bbox.max_e, bbox.min_n),
        (bbox.max_e, bbox.max_n),
    ] {
        let p = Crs::Utm31
            .inverse(ProjectedPoint { easting, northing })
            .map(Lambert72::forward)?;
        out = Some(match out {
            None => BoundingBox {
                min_e: p.easting,
                min_n: p.northing,
                max_e: p.easting,
                max_n: p.northing,
            },
            Some(b) => BoundingBox {
                min_e: b.min_e.min(p.easting),
                min_n: b.min_n.min(p.northing),
                max_e: b.max_e.max(p.easting),
                max_n: b.max_n.max(p.northing),
            },
        });
    }
    out.map(|b| BoundingBox {
        min_e: b.min_e - MARGIN_M,
        min_n: b.min_n - MARGIN_M,
        max_e: b.max_e + MARGIN_M,
        max_n: b.max_n + MARGIN_M,
    })
}

/// The request of the tiles that meet `b` (Lambert 72).
fn request(b: &BoundingBox) -> String {
    format!(
        "{INDEX}?service=WFS&version=2.0.0&request=GetFeature&typeNames={LAYER}\
         &outputFormat=application/json&srsName=EPSG:31370&count={MAX_FEATURES}\
         &bbox={},{},{},{},EPSG:31370",
        b.min_e, b.min_n, b.max_e, b.max_n
    )
}

/// One tile of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Listed {
    /// The name of the file without its ending: unique, as it holds the flight and the corner.
    id: String,
    url: String,
    day: Option<NaiveDate>,
}

/// The tiles of an answer of the index, by name, without a tile twice.
fn listed(body: &[u8]) -> Option<Vec<Listed>> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let mut tiles: Vec<Listed> = value
        .get("features")?
        .as_array()?
        .iter()
        .filter_map(|feature| {
            let properties = feature.get("properties")?;
            let location = properties.get("tile_location")?.as_str()?;
            let file = location.strip_suffix(".laz")?;
            let id = file.rsplit('/').next()?;
            // A location with `..` or a colon could leave the folder of the downloads.
            if !is_name(id) || location.split('/').any(|part| part == "..") {
                return None;
            }
            let day = properties
                .get("tile_date")
                .and_then(Value::as_str)
                .and_then(|d| NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok());
            Some(Listed {
                id: id.to_string(),
                url: format!("{DOWNLOAD}{location}"),
                day,
            })
        })
        .collect();
    tiles.sort_by(|a, b| a.id.cmp(&b.id));
    tiles.dedup_by(|a, b| a.id == b.id);
    Some(tiles)
}

/// Writes the returns of the LAZ file `from` (Lambert 72) into the LAZ file `to` in UTM 31: the
/// same returns with the same classes, echoes and times, their positions moved, their heights
/// kept.
fn convert(from: &Path, to: &Path) -> Result<(), String> {
    let mut reader = las::Reader::from_path(from).map_err(|e| e.to_string())?;
    let source = reader.header().clone();
    let bounds = source.bounds();
    // The box of the converted tile: the corners of the box in Lambert 72, moved.
    let corners = [
        (bounds.min.x, bounds.min.y),
        (bounds.min.x, bounds.max.y),
        (bounds.max.x, bounds.min.y),
        (bounds.max.x, bounds.max.y),
    ]
    .map(|(easting, northing)| Lambert72 { easting, northing }.to_project(Crs::Utm31));
    let low = |f: fn(&ProjectedPoint) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
    let (west, south) = (low(|p| p.easting), low(|p| p.northing));
    let transform = |scale: f64, offset: f64| las::Transform { scale, offset };
    let mut builder = las::Builder::from((1, 2));
    // The format of the source, which is a LAZ file, so the file written is compressed too.
    // `Writer::from_path` decides on compression by the extension, which a part file does not
    // have, so the writer is made from the file itself.
    builder.point_format = *source.point_format();
    builder.transforms = las::Vector {
        // Whole metres below the lowest corner, so that no return is below the offset.
        x: transform(0.01, (west - 10.0).floor()),
        y: transform(0.01, (south - 10.0).floor()),
        z: source.transforms().z,
    };
    let header = builder.into_header().map_err(|e| e.to_string())?;
    let file = File::create(to).map_err(|e| e.to_string())?;
    let mut writer =
        las::Writer::new(std::io::BufWriter::new(file), header).map_err(|e| e.to_string())?;
    let result = move_returns(&mut reader, &source, &mut writer);
    if result.is_err() {
        // A writer dropped half way finishes its chunk once more, which the compressor of the
        // `laz` crate cannot do after an error; the caller deletes the part file anyway.
        std::mem::forget(writer);
    }
    result
}

/// Reads the returns of `reader` chunk by chunk and writes them moved into `writer`, then closes
/// the writer.
fn move_returns(
    reader: &mut las::Reader,
    source: &las::Header,
    writer: &mut las::Writer<std::io::BufWriter<File>>,
) -> Result<(), String> {
    let mut chunk = las::PointDataBuilder::new().for_header(source).build();
    while reader
        .fill_points(CHUNK_POINTS, &mut chunk)
        .map_err(|e| e.to_string())?
        > 0
    {
        for point in chunk.points() {
            let mut point = point.map_err(|e| e.to_string())?;
            let moved = Lambert72 {
                easting: point.x,
                northing: point.y,
            }
            .to_project(Crs::Utm31);
            point.x = moved.easting;
            point.y = moved.northing;
            // The header of a LAS 1.2 file counts five returns at most. `derive` asks only
            // whether a return was the only one.
            point.return_number = point.return_number.min(MAX_RETURN_NUMBER);
            point.number_of_returns = point.number_of_returns.min(MAX_RETURN_NUMBER);
            writer.write_point(point).map_err(|e| e.to_string())?;
        }
    }
    writer.close().map_err(|e| e.to_string())
}

/// The tile `id` converted into `path`: downloaded and moved, through part files that are gone
/// afterwards, whatever came of it.
fn make(env: &mut AdapterEnv<'_>, url: &str, id: &str, path: &Path) -> Result<(), FetchError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    // The source keeps `.laz` at its end: the reader decides on the decompression by it.
    let source = dir.join(format!("{id}.src.laz"));
    let part = dir.join(format!("{id}.laz.part"));
    let corrupt = |message: String| FetchError::CorruptArchive {
        url: url.to_string(),
        message,
    };
    let result = env
        .fetcher
        .download_to(url, &source, MAX_TILE_BYTES, env.progress)
        .and_then(|()| {
            (env.progress)(freemapper_adapter_api::note!(
                "progress-model-read",
                model = freemapper_adapter_api::note::model(&format!(
                    "Flanders point cloud {id} (to UTM 31)"
                ))
            ));
            convert(&source, &part).map_err(corrupt)
        })
        .and_then(|()| {
            std::fs::rename(&part, path).map_err(|e| FetchError::Io(path.to_path_buf(), e))
        });
    for leftover in [&source, &part] {
        let _ = std::fs::remove_file(leftover);
    }
    result
}

/// Offline: the converted tiles in `dir` whose box meets `bbox`.
fn cached_tiles(dir: &Path, bbox: &BoundingBox) -> Vec<PointCloudTile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut tiles: Vec<PointCloudTile> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let id = path
                .file_name()?
                .to_str()?
                .strip_suffix(".laz")?
                .to_string();
            if !is_name(&id) {
                return None;
            }
            let b = las::Reader::from_path(&path).ok()?.header().bounds();
            let meets = b.max.x >= bbox.min_e
                && b.min.x <= bbox.max_e
                && b.max.y >= bbox.min_n
                && b.min.y <= bbox.max_n;
            meets.then(|| PointCloudTile {
                record: PointCloudRecord {
                    tile: id,
                    url: String::new(),
                    published: None,
                },
                path,
            })
        })
        .collect();
    tiles.sort_by(|a, b| a.record.tile.cmp(&b.record.tile));
    tiles
}

impl PointCloudBackend for FlandersClouds {
    fn info(&self) -> &PointCloudInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
        if !self.in_flanders(bbox) {
            return Ok(Vec::new());
        }
        let dir = self.dir(env.cache);
        if env.mode == FetchMode::Offline {
            return Ok(cached_tiles(&dir, bbox));
        }
        let Some(lambert) = in_lambert(bbox) else {
            return Ok(Vec::new());
        };
        let body = env.fetcher.get(&request(&lambert))?;
        let Some(tiles) = listed(&body) else {
            return Err(FetchError::CorruptArchive {
                url: INDEX.to_string(),
                message: "the tile index of the point clouds is not a list of tiles".to_string(),
            }
            .into());
        };
        let mut fetched = Vec::new();
        for tile in &tiles {
            let path = file_of(&dir, &tile.id);
            let record = PointCloudRecord {
                tile: tile.id.clone(),
                url: tile.url.clone(),
                published: tile.day,
            };
            if path.exists() {
                (env.progress)(freemapper_adapter_api::note!(
                    "progress-point-cloud-cached",
                    tile = &tile.id
                ));
                fetched.push(PointCloudTile { record, path });
                continue;
            }
            (env.progress)(freemapper_adapter_api::note!(
                "progress-downloading",
                url = &tile.url
            ));
            match make(env, &tile.url, &tile.id, &path) {
                Ok(()) => fetched.push(PointCloudTile { record, path }),
                Err(FetchError::Cancelled) => return Err(FetchError::Cancelled.into()),
                // The vegetation is only a candidate: a tile that fails is left out.
                Err(e) => (env.progress)(freemapper_adapter_api::note!(
                    "warning-point-cloud-unavailable-skipped",
                    tile = &tile.id,
                    reason = Arg::error(e)
                )),
            }
        }
        Ok(fetched)
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_name(&record.tile)
            .then(|| file_of(&self.dir(cache), &record.tile))
            .filter(|path| path.exists())
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        if !self.in_flanders(&area.map_bbox) {
            return Vec::new();
        }
        let cells = |from: f64, to: f64| {
            ((to / CELL_M).floor() - (from / CELL_M).floor() + 1.0).max(1.0) as usize
        };
        let Some(b) = in_lambert(&area.map_bbox) else {
            return Vec::new();
        };
        let count = cells(b.min_e, b.max_e) * cells(b.min_n, b.max_n);
        // A converted tile of the cache that lies under the area is not downloaded again; two
        // strips make a cell.
        let held = cached_tiles(&self.dir(env.cache), &area.map_bbox).len() / 2;
        (0..count)
            .map(|n| EstimateItem {
                what: "Flanders point cloud (DHMV II, 500 m cell)".to_string(),
                megabytes: MB_PER_CELL,
                cached: n < held,
                part: Part::PointCloud,
                store: Store::Cache,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::fetch::Fetcher;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::LatLon;

    use super::*;

    const ID: &str = "LiDAR_DHMV_2_P2_ATL12213_ES_20150308_13044_2_173000_174000";
    const LOCATION: &str = "LiDAR_DHMV_2_V2/P2/ATL12213/LiDAR_DHMV_2_P2_ATL12213_ES_20150308_13044_2/Tiles/LiDAR_DHMV_2_P2_ATL12213_ES_20150308_13044_2_173000_174000.laz";

    /// A return of the tile: position in Lambert 72, height, class and echoes.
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
                x: 173_010.0 + f64::from(i % 20) * 24.5,
                y: 174_010.0 + f64::from(i / 20) * 31.0,
                z: 20.0 + f64::from(i) * 0.03,
                class: [1, 2, 9][i as usize % 3],
                number: [1, 1, 2][i as usize % 3],
                of: [1, 2, 7][i as usize % 3],
            })
            .collect()
    }

    /// The bytes of a LAZ file of `echoes` in Lambert 72 as the portal has them (LAS 1.4, format 3).
    fn laz_bytes(echoes: &[Echo]) -> Vec<u8> {
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("tile.laz");
        let mut builder = las::Builder::from((1, 4));
        builder.point_format = las::point::Format::new(3).unwrap();
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(173_000.0),
            y: transform(174_000.0),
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
                    color: Some(las::Color::new(0, 0, 0)),
                    ..las::Point::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        std::fs::read(&path).unwrap()
    }

    fn url(location: &str) -> String {
        format!("{DOWNLOAD}{location}")
    }

    fn feature(location: &str, date: &str) -> String {
        format!(
            r#"{{"type":"Feature","properties":{{"tile_location":"{location}","tile_date":"{date}"}}}}"#
        )
    }

    fn index(features: &[String]) -> Vec<u8> {
        format!(
            r#"{{"type":"FeatureCollection","features":[{}]}}"#,
            features.join(",")
        )
        .into_bytes()
    }

    /// The services: the index with the tile, and the tile when `with_file`.
    fn served(with_file: bool) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{INDEX}?"),
            index(&[feature(LOCATION, "2015-03-08Z")]),
        );
        if with_file {
            fetcher.insert(&url(LOCATION), laz_bytes(&echoes()));
        }
        fetcher
    }

    /// An area of 100 m by 100 m in UTM 31 in the middle of Leuven, Flanders.
    fn area() -> BoundingBox {
        let c = Crs::Utm31.forward(LatLon {
            lat: 50.8785,
            lon: 4.7005,
        });
        BoundingBox {
            min_e: c.easting - 50.0,
            min_n: c.northing - 50.0,
            max_e: c.easting + 50.0,
            max_n: c.northing + 50.0,
        }
    }

    fn clouds() -> FlandersClouds {
        FlandersClouds::new(Arc::new(crate::belgium::test_regions()))
    }

    fn fetch_with(
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        cache: &Path,
        bbox: &BoundingBox,
    ) -> (Result<Vec<PointCloudTile>, AdapterError>, Vec<String>) {
        fetch_through(&clouds(), fetcher, mode, cache, bbox)
    }

    fn fetch_through(
        backend: &dyn PointCloudBackend,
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
                today: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            backend.fetch(&mut env, bbox)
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
    fn a_tile_is_downloaded_and_converted_into_utm_31_with_all_it_had() {
        let scratch = tempfile::tempdir().unwrap();
        let (result, notes) = fetch_with(&served(true), FetchMode::Online, scratch.path(), &area());
        let tiles = result.unwrap();
        assert_eq!(tiles.len(), 1, "{notes:?}");
        let tile = &tiles[0];
        assert_eq!(tile.record.tile, ID);
        assert_eq!(tile.record.url, url(LOCATION));
        assert_eq!(tile.record.published, NaiveDate::from_ymd_opt(2015, 3, 8));
        assert_eq!(
            tile.path,
            scratch
                .path()
                .join("belgium/pointcloud")
                .join(format!("{ID}.laz"))
        );
        let (header, points) = read(&tile.path);
        // LAZ: the high bit of the point format in the header of the file says so.
        let raw = std::fs::read(&tile.path).unwrap();
        assert_eq!(raw[104] & 0x80, 0x80, "not compressed: {}", raw[104]);
        assert_eq!(points.len(), 300);
        let mut moved_all = Vec::new();
        for (point, echo) in points.iter().zip(echoes()) {
            let utm = Lambert72 {
                easting: echo.x,
                northing: echo.y,
            }
            .to_project(Crs::Utm31);
            assert!((point.x - utm.easting).abs() < 0.0101, "{}", point.x);
            assert!((point.y - utm.northing).abs() < 0.0101, "{}", point.y);
            assert!((point.z - echo.z).abs() < 0.0101);
            assert_eq!(u8::from(point.classification), echo.class);
            // A header of LAS 1.2 counts five returns: the 7 of the file is 5.
            assert_eq!(point.return_number, echo.number);
            assert_eq!(point.number_of_returns, echo.of.min(5));
            moved_all.push(utm);
        }
        assert_eq!(points[7].gps_time, Some(1007.0));
        // The box in the header is the box of the moved returns, in the CRS of the map.
        let bounds = header.bounds();
        let east =
            |f: fn(f64, f64) -> f64, start: f64| moved_all.iter().map(|p| p.easting).fold(start, f);
        // The offset of the file lies 10 to a few tens of metres below the lowest return.
        let (ox, oy) = (header.transforms().x.offset, header.transforms().y.offset);
        assert!(
            (9.9..60.0).contains(&(bounds.min.x - ox)),
            "{ox} {bounds:?}"
        );
        assert!(
            (9.9..60.0).contains(&(bounds.min.y - oy)),
            "{oy} {bounds:?}"
        );
        assert!((bounds.min.x - east(f64::min, f64::INFINITY)).abs() < 0.0101);
        assert!((bounds.max.x - east(f64::max, f64::NEG_INFINITY)).abs() < 0.0101);
        assert!(
            notes.iter().any(|n| n == "progress-downloading"),
            "{notes:?}"
        );
        // No part file stays behind.
        let names: Vec<_> = std::fs::read_dir(scratch.path().join("belgium/pointcloud"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, vec![format!("{ID}.laz")]);
    }

    #[test]
    fn the_index_is_asked_for_the_box_in_lambert_72_with_a_margin() {
        let b = in_lambert(&area()).unwrap();
        // 100 m of the map are 100 m in Lambert 72 within a few metres, plus the margin twice.
        assert!((120.0..130.0).contains(&b.width()), "{b:?}");
        assert!((120.0..130.0).contains(&b.height()), "{b:?}");
        // Leuven lies at 173 km east and 174 km north.
        assert!((172_900.0..173_800.0).contains(&b.min_e), "{b:?}");
        assert!((173_800.0..174_600.0).contains(&b.min_n), "{b:?}");
        let r = request(&b);
        assert!(r.starts_with(INDEX), "{r}");
        assert!(
            r.contains("typeNames=openlidar:LiDAR_DHMV_II_LAZtiles"),
            "{r}"
        );
        assert!(
            r.contains(&format!(
                "&bbox={},{},{},{},EPSG:31370",
                b.min_e, b.min_n, b.max_e, b.max_n
            )),
            "{r}"
        );
    }

    #[test]
    fn the_tiles_of_the_index_are_listed_by_name_without_duplicates_and_odd_names() {
        let body = index(&[
            feature("a/b/Tile_2.laz", "2015-03-09Z"),
            feature("a/b/Tile_1.laz", "2015-03-08Z"),
            feature("a/b/Tile_1.laz", "2015-03-08Z"),
            feature("a/b/Tile 3.laz", "2015-03-08Z"),
            feature("a/../b/Tile_4.laz", "2015-03-08Z"),
            feature("a/b/Tile_5.txt", "2015-03-08Z"),
            feature("a/b/Tile_6.laz", "not a day"),
        ]);
        let tiles = listed(&body).unwrap();
        let ids: Vec<_> = tiles.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["Tile_1", "Tile_2", "Tile_6"]);
        assert_eq!(tiles[0].url, format!("{DOWNLOAD}a/b/Tile_1.laz"));
        assert_eq!(tiles[0].day, NaiveDate::from_ymd_opt(2015, 3, 8));
        assert_eq!(tiles[2].day, None);
        assert!(listed(b"<html>").is_none());
        assert!(listed(br#"{"features":3}"#).is_none());
    }

    #[test]
    fn a_name_is_letters_digits_and_two_signs_up_to_160_characters() {
        assert!(is_name("Tile_1-a"));
        assert!(!is_name(""));
        assert!(!is_name("a b"));
        assert!(!is_name("a.b"));
        assert!(!is_name("a/b"));
        assert!(is_name(&"a".repeat(160)));
        assert!(!is_name(&"a".repeat(161)));
    }

    #[test]
    fn a_tile_that_is_cached_is_not_downloaded_again() {
        let scratch = tempfile::tempdir().unwrap();
        fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        let (result, notes) =
            fetch_with(&served(false), FetchMode::Online, scratch.path(), &area());
        assert_eq!(result.unwrap().len(), 1);
        assert_eq!(notes, vec!["progress-point-cloud-cached"]);
    }

    #[test]
    fn a_tile_that_fails_is_left_out_with_a_warning_and_leaves_no_file() {
        let scratch = tempfile::tempdir().unwrap();
        let (result, notes) =
            fetch_with(&served(false), FetchMode::Online, scratch.path(), &area());
        assert!(result.unwrap().is_empty());
        assert!(
            notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped"),
            "{notes:?}"
        );
        let dir = scratch.path().join("belgium/pointcloud");
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
        // A file that is no point cloud is the same.
        let fetcher = served(false);
        fetcher.insert(&url(LOCATION), b"<html>no</html>".to_vec());
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path(), &area());
        assert!(result.unwrap().is_empty());
        assert!(
            notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped"),
            "{notes:?}"
        );
    }

    #[test]
    fn an_index_that_is_no_list_of_tiles_is_an_error() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&format!("{INDEX}?"), b"<html>maintenance</html>".to_vec());
        let (result, _) = fetch_with(&fetcher, FetchMode::Online, scratch.path(), &area());
        assert!(result.is_err());
    }

    #[test]
    fn offline_the_converted_tiles_under_the_area_are_used() {
        let scratch = tempfile::tempdir().unwrap();
        let online = fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        // The service is not asked offline: an empty fetcher would fail.
        let nothing = MapFetcher::default();
        let (offline, _) = fetch_with(&nothing, FetchMode::Offline, scratch.path(), &area());
        let offline = offline.unwrap();
        assert_eq!(offline.len(), 1);
        assert_eq!(offline[0].path, online[0].path);
        assert_eq!(offline[0].record.tile, ID);
        // A tile that lies elsewhere is not used.
        let far = BoundingBox {
            min_e: area().min_e + 20_000.0,
            max_e: area().max_e + 20_000.0,
            ..area()
        };
        let (elsewhere, _) = fetch_with(&nothing, FetchMode::Offline, scratch.path(), &far);
        assert!(elsewhere.unwrap().is_empty());
    }

    #[test]
    fn only_flanders_has_point_clouds() {
        let scratch = tempfile::tempdir().unwrap();
        // Brussels and Wallonia: the index is not asked (an empty fetcher would fail).
        for (lat, lon) in [(50.847, 4.357), (50.467, 4.867)] {
            let c = Crs::Utm31.forward(LatLon { lat, lon });
            let bbox = BoundingBox {
                min_e: c.easting - 50.0,
                min_n: c.northing - 50.0,
                max_e: c.easting + 50.0,
                max_n: c.northing + 50.0,
            };
            let (result, notes) = fetch_with(
                &MapFetcher::default(),
                FetchMode::Online,
                scratch.path(),
                &bbox,
            );
            assert!(result.unwrap().is_empty(), "{lat}");
            assert!(notes.is_empty());
            let cache = CacheDir::new(scratch.path().to_path_buf());
            let estimate = clouds().estimate(
                &EstimateArea {
                    bbox_25833: bbox,
                    map_bbox: bbox,
                    today: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
                },
                &EstimateEnv { cache: &cache },
            );
            assert!(estimate.is_empty());
        }
    }

    #[test]
    fn the_estimate_counts_the_cells_of_500_m_and_knows_what_the_cache_holds() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let estimate = |bbox: BoundingBox| {
            clouds().estimate(
                &EstimateArea {
                    bbox_25833: bbox,
                    map_bbox: bbox,
                    today: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
                },
                &EstimateEnv { cache: &cache },
            )
        };
        // 100 m by 100 m at 173 km east and 174 km north: inside one cell (a corner may touch
        // the next), two flight strips of 15 MB.
        let small = estimate(area());
        assert!((1..=4).contains(&small.len()), "{}", small.len());
        for item in &small {
            assert_eq!(item.megabytes, 30.0);
            assert!(!item.cached);
            assert_eq!(item.part, Part::PointCloud);
            assert_eq!(item.store, Store::Cache);
            assert!(item.what.contains("DHMV II"));
        }
        // 2 km by 1 km: four or five cells from west to east, two or three from south to north.
        let wide = estimate(BoundingBox {
            max_e: area().min_e + 2000.0,
            max_n: area().min_n + 1000.0,
            ..area()
        });
        let cells =
            |from: f64, to: f64| ((to / 500.0).floor() - (from / 500.0).floor()) as usize + 1;
        let b = in_lambert(&BoundingBox {
            max_e: area().min_e + 2000.0,
            max_n: area().min_n + 1000.0,
            ..area()
        })
        .unwrap();
        assert_eq!(
            wide.len(),
            cells(b.min_e, b.max_e) * cells(b.min_n, b.max_n)
        );
        assert!((8..=15).contains(&wide.len()), "{}", wide.len());
        // Two cached strips are one cell that is not downloaded again.
        fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        let held = estimate(area());
        assert_eq!(
            held.iter().filter(|i| i.cached).count(),
            0,
            "one strip is half a cell"
        );
        let dir = scratch.path().join("belgium/pointcloud");
        std::fs::copy(
            dir.join(format!("{ID}.laz")),
            dir.join(format!("{ID}_second.laz")),
        )
        .unwrap();
        let held = estimate(area());
        assert_eq!(held.iter().filter(|i| i.cached).count(), 1);
    }

    #[test]
    fn the_cache_gives_a_recorded_tile_back_by_a_safe_name_only() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        fetch_with(&served(true), FetchMode::Online, scratch.path(), &area())
            .0
            .unwrap();
        let record = |tile: &str| PointCloudRecord {
            tile: tile.to_string(),
            url: String::new(),
            published: None,
        };
        let c = clouds();
        assert!(c.cached(&cache, &record(ID)).is_some());
        assert!(c.cached(&cache, &record("Tile_other")).is_none());
        assert!(c.cached(&cache, &record("../x")).is_none());
        let info = c.info();
        assert_eq!(
            (info.source.as_str(), info.epsg, info.grid_km),
            ("dhmv-ii-laz", 25831, 1)
        );
        assert!(info.left_out.is_empty());
    }

    #[test]
    fn the_adapter_hands_out_the_clouds_through_its_host_policy() {
        use freemapper_adapter_api::adapter::RegionAdapter;
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let be = crate::belgium::Belgium::new(&[]);
        let backend = be.point_cloud().expect("Belgium has point clouds");
        assert_eq!(backend.info().source, "dhmv-ii-laz");
        let (result, notes) = fetch_through(
            backend,
            &served(true),
            FetchMode::Online,
            scratch.path(),
            &area(),
        );
        assert_eq!(result.unwrap().len(), 1, "{notes:?}");
        let record = |tile: &str| PointCloudRecord {
            tile: tile.to_string(),
            url: String::new(),
            published: None,
        };
        assert!(backend.cached(&cache, &record(ID)).is_some());
        assert!(backend.cached(&cache, &record("Tile_other")).is_none());
        let estimate = backend.estimate(
            &EstimateArea {
                bbox_25833: area(),
                map_bbox: area(),
                today: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
            },
            &EstimateEnv { cache: &cache },
        );
        assert!(!estimate.is_empty());
        assert!(estimate.iter().all(|i| i.part == Part::PointCloud));
    }
}
