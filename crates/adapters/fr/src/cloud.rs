// SPDX-License-Identifier: AGPL-3.0-or-later

//! The laser point clouds of France: LiDAR HD of IGN, classified returns in 1 km tiles of 170 to
//! 300 MB (COPC, LAS 1.4, at least 10 pulses per m²), for the vegetation of forest maps (ADR
//! 0236). The tiles are in Lambert-93 and the engine reads only clouds in the CRS of the map, so
//! each tile is converted once into the UTM zone of the map (heights stay as they are, in the
//! system of the terrain model) and kept in the cache.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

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
use freemapper_georef::crs::{BoundingBox, Crs, LatLon, ProjectedPoint};
use serde_json::Value;

use crate::cadastre::WFS_URL;
use crate::lambert93::Lambert93;
use crate::rasters::PROVIDER;

/// The WFS layer that names the tiles.
pub const INDEX: &str = "IGNF_LIDAR-HD_METADONNEE:metadata";

/// The most tiles the index is asked for; no map comes near it.
const MAX_FEATURES: usize = 1000;

/// MB of a tile (174 MB measured; the point counts of its neighbours say up to 300 MB).
const MB_PER_TILE: f64 = 220.0;

/// The most a tile may have: nearly three times what the heaviest expected weighs.
const MAX_TILE_BYTES: u64 = 800 << 20;

/// The returns converted at a time.
const CHUNK_POINTS: u64 = 1 << 20;

/// The side of a tile in metres.
const TILE_M: f64 = 1000.0;

/// Classes of IGN that are no returns of what grows there: 64 permanent objects above the ground,
/// 66 virtual points, 67 other built things.
const LEFT_OUT: [u8; 3] = [64, 66, 67];

/// A tile by its north-west corner in km of Lambert-93.
type Cell = (u32, u32);

/// The point clouds of IGN for the maps of one UTM zone.
pub struct IgnClouds {
    info: PointCloudInfo,
    crs: Crs,
}

impl IgnClouds {
    pub fn new(crs: Crs) -> Self {
        Self {
            info: PointCloudInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: PROVIDER.to_string(),
                source: "ign-lidar-hd".to_string(),
                epsg: crs.epsg(),
                grid_km: 1,
                left_out: LEFT_OUT.to_vec(),
            },
            crs,
        }
    }

    /// The converted tiles of one zone.
    fn dir(&self, cache: &CacheDir, crs: Crs) -> PathBuf {
        cache
            .provider_dir(&self.info.cache_dir)
            .join("pointcloud")
            .join(crs.epsg().to_string())
    }
}

/// The box in Lambert-93 around the corners of `bbox` in `crs`.
fn in_lambert(crs: Crs, bbox: &BoundingBox) -> Option<BoundingBox> {
    let mut out = BoundingBox {
        min_e: f64::MAX,
        min_n: f64::MAX,
        max_e: f64::MIN,
        max_n: f64::MIN,
    };
    for (easting, northing) in [
        (bbox.min_e, bbox.min_n),
        (bbox.min_e, bbox.max_n),
        (bbox.max_e, bbox.min_n),
        (bbox.max_e, bbox.max_n),
    ] {
        let at = Lambert93::forward(crs.inverse(ProjectedPoint { easting, northing })?);
        out = BoundingBox {
            min_e: out.min_e.min(at.easting),
            min_n: out.min_n.min(at.northing),
            max_e: out.max_e.max(at.easting),
            max_n: out.max_n.max(at.northing),
        };
    }
    Some(out)
}

/// The cells that a box in Lambert-93 meets; none when there are more than the index names, so
/// that a box gone wrong cannot fill the memory.
fn cells_under(area: &BoundingBox) -> Vec<Cell> {
    let first = |m: f64| (m / TILE_M).floor() as u32;
    let end = |m: f64| (m / TILE_M).ceil() as u32;
    let easts = first(area.min_e)..end(area.max_e);
    // The corner that names a tile is its northern one.
    let norths = first(area.min_n) + 1..=end(area.max_n);
    if easts.len().saturating_mul(norths.clone().count()) > MAX_FEATURES {
        return Vec::new();
    }
    let mut cells = Vec::new();
    for east in easts {
        for north in norths.clone() {
            cells.push((east, north));
        }
    }
    cells
}

/// A tile of the index.
struct Listed {
    url: String,
    edition: String,
    acquired: Option<NaiveDate>,
}

/// The day of a value like `2024-03-07Z`.
fn day(value: &Value) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.as_str()?.get(..10)?, "%Y-%m-%d").ok()
}

/// The cell of a corner like `0677-6812`.
fn cell_of(corner: &str) -> Option<Cell> {
    let (east, north) = corner.split_once('-')?;
    Some((east.parse().ok()?, north.parse().ok()?))
}

/// The tiles the index names under `area` (a box in the CRS of the map), the newest edition of
/// each. The edition and the corner are read as a date and as numbers: both become a file name.
fn listed(
    env: &mut AdapterEnv<'_>,
    degrees: [f64; 4],
    cells: &[Cell],
) -> Result<BTreeMap<Cell, Listed>, FetchError> {
    let [west, south, east, north] = degrees;
    let url = format!(
        "{WFS_URL}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={INDEX}\
         &OUTPUTFORMAT=application/json&BBOX={west},{south},{east},{north},CRS:84\
         &COUNT={MAX_FEATURES}"
    );
    let refused = |message: String| FetchError::Http {
        url: url.clone(),
        message,
    };
    let body = env.fetcher.get(&url)?;
    let value: Value = serde_json::from_slice(&body)
        .map_err(|e| refused(format!("no GeoJSON in the answer ({e})")))?;
    let features = value
        .get("features")
        .and_then(Value::as_array)
        .ok_or_else(|| refused("the answer holds no list of features".to_string()))?;
    if features.len() >= MAX_FEATURES {
        return Err(refused("the answer names too many tiles".to_string()));
    }
    let mut tiles: BTreeMap<Cell, Listed> = BTreeMap::new();
    for properties in features.iter().filter_map(|f| f.get("properties")) {
        let Some(cell) = properties["coordonnees_nw"].as_str().and_then(cell_of) else {
            continue;
        };
        let (Some(edition), Some(link)) = (
            day(&properties["date_edition"]),
            properties["url_npl"].as_str(),
        ) else {
            continue;
        };
        let edition = edition.to_string();
        if cells.contains(&cell) && tiles.get(&cell).is_none_or(|t| t.edition < edition) {
            tiles.insert(
                cell,
                Listed {
                    url: link.to_string(),
                    edition,
                    acquired: day(&properties["date_debut_acquisition"]),
                },
            );
        }
    }
    Ok(tiles)
}

/// The degrees (west, south, east, north) around the corners of `bbox`.
fn degrees(crs: Crs, bbox: &BoundingBox) -> Option<[f64; 4]> {
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (easting, northing) in [
        (bbox.min_e, bbox.min_n),
        (bbox.min_e, bbox.max_n),
        (bbox.max_e, bbox.min_n),
        (bbox.max_e, bbox.max_n),
    ] {
        let LatLon { lat, lon } = crs.inverse(ProjectedPoint { easting, northing })?;
        out = [
            out[0].min(lon),
            out[1].min(lat),
            out[2].max(lon),
            out[3].max(lat),
        ];
    }
    Some(out)
}

/// Whether `name` can be a file name: digits, `-` and `_`.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn file_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.laz"))
}

/// Writes the returns of the file `from` (in Lambert-93) into the LAZ file `to` in `crs`: the
/// same returns with the same classes, echoes and times, their positions moved, their heights
/// kept. The extra bytes and the octree of the COPC file stay behind.
fn convert(from: &Path, to: &Path, crs: Crs) -> Result<(), String> {
    let mut reader = las::Reader::from_path(from).map_err(|e| e.to_string())?;
    let source = reader.header().clone();
    let bounds = source.bounds();
    let corners = [
        (bounds.min.x, bounds.min.y),
        (bounds.min.x, bounds.max.y),
        (bounds.max.x, bounds.min.y),
        (bounds.max.x, bounds.max.y),
    ]
    .map(|(easting, northing)| Lambert93 { easting, northing }.to_project(crs));
    let low = |f: fn(&ProjectedPoint) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
    let (west, south) = (low(|p| p.easting), low(|p| p.northing));
    let transform = |offset| las::Transform {
        scale: 0.01,
        offset,
    };
    let mut builder = las::Builder::from((1, 4));
    builder.point_format = las::point::Format {
        is_compressed: true,
        extra_bytes: 0,
        ..*source.point_format()
    };
    builder.transforms = las::Vector {
        // Whole metres below the lowest corner, so that no return is below the offset.
        x: transform((west - 10.0).floor()),
        y: transform((south - 10.0).floor()),
        z: source.transforms().z,
    };
    let header = builder.into_header().map_err(|e| e.to_string())?;
    let file = File::create(to).map_err(|e| e.to_string())?;
    let mut writer =
        las::Writer::new(std::io::BufWriter::new(file), header).map_err(|e| e.to_string())?;
    let result = move_returns(&mut reader, &source, &mut writer, crs);
    if result.is_err() {
        // A writer dropped half way finishes its chunk once more, which the compressor cannot do
        // after an error; the part file is deleted by the caller anyway.
        std::mem::forget(writer);
    }
    result
}

fn move_returns(
    reader: &mut las::Reader,
    source: &las::Header,
    writer: &mut las::Writer<std::io::BufWriter<File>>,
    crs: Crs,
) -> Result<(), String> {
    let mut chunk = las::PointDataBuilder::new().for_header(source).build();
    while reader
        .fill_points(CHUNK_POINTS, &mut chunk)
        .map_err(|e| e.to_string())?
        > 0
    {
        for point in chunk.points() {
            let mut point = point.map_err(|e| e.to_string())?;
            let moved = Lambert93 {
                easting: point.x,
                northing: point.y,
            }
            .to_project(crs);
            point.x = moved.easting;
            point.y = moved.northing;
            point.extra_bytes.clear();
            writer.write_point(point).map_err(|e| e.to_string())?;
        }
    }
    writer.close().map_err(|e| e.to_string())
}

/// The tile at `url` converted into `path`: downloaded and moved, through part files that are
/// gone afterwards, whatever came of it.
fn make(
    env: &mut AdapterEnv<'_>,
    url: &str,
    name: &str,
    path: &Path,
    crs: Crs,
) -> Result<(), FetchError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    let download = dir.join(format!("{name}.copc.part"));
    let laz = dir.join(format!("{name}.laz.part"));
    let result = env
        .fetcher
        .download_to(url, &download, MAX_TILE_BYTES, env.progress)
        .and_then(|()| {
            (env.progress)(freemapper_adapter_api::note!(
                "progress-model-read",
                model = freemapper_adapter_api::note::model(&format!(
                    "IGN point cloud {name} (to UTM)"
                ))
            ));
            convert(&download, &laz, crs).map_err(|message| FetchError::CorruptArchive {
                url: url.to_string(),
                message,
            })
        })
        .and_then(|()| {
            std::fs::rename(&laz, path).map_err(|e| FetchError::Io(path.to_path_buf(), e))
        });
    for part in [&download, &laz] {
        let _ = std::fs::remove_file(part);
    }
    result
}

/// The converted tiles in `dir` whose box meets `bbox`, the newest edition of each cell.
fn cached_tiles(dir: &Path, bbox: &BoundingBox) -> Vec<PointCloudTile> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?.strip_suffix(".laz")?;
            is_name(name).then(|| name.to_string())
        })
        .collect();
    names.sort();
    // The name is `<corner>_<edition>`: the last one of a corner is its newest.
    let newest: BTreeMap<&str, &str> = names
        .iter()
        .filter_map(|name| Some((name.split_once('_')?.0, name.as_str())))
        .collect();
    newest
        .into_values()
        .filter_map(|name| {
            let path = file_of(dir, name);
            let b = las::Reader::from_path(&path).ok()?.header().bounds();
            let meets = b.max.x >= bbox.min_e
                && b.min.x <= bbox.max_e
                && b.max.y >= bbox.min_n
                && b.min.y <= bbox.max_n;
            meets.then(|| PointCloudTile {
                record: PointCloudRecord {
                    tile: name.to_string(),
                    url: String::new(),
                    published: None,
                },
                path,
            })
        })
        .collect()
}

impl PointCloudBackend for IgnClouds {
    fn info(&self) -> &PointCloudInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
        let dir = self.dir(env.cache, self.crs);
        if env.mode == FetchMode::Offline {
            return Ok(cached_tiles(&dir, bbox));
        }
        let (Some(around), Some(lambert)) = (degrees(self.crs, bbox), in_lambert(self.crs, bbox))
        else {
            return Ok(Vec::new());
        };
        let mut fetched = Vec::new();
        for (cell, tile) in listed(env, around, &cells_under(&lambert))? {
            let name = format!("{:04}-{:04}_{}", cell.0, cell.1, tile.edition);
            let path = file_of(&dir, &name);
            let record = PointCloudRecord {
                tile: name.clone(),
                url: tile.url.clone(),
                published: tile.acquired,
            };
            if path.exists() {
                (env.progress)(freemapper_adapter_api::note!(
                    "progress-point-cloud-cached",
                    tile = &name
                ));
                fetched.push(PointCloudTile { record, path });
                continue;
            }
            (env.progress)(freemapper_adapter_api::note!(
                "progress-downloading",
                url = &tile.url
            ));
            match make(env, &tile.url, &name, &path, self.crs) {
                Ok(()) => fetched.push(PointCloudTile { record, path }),
                Err(FetchError::Cancelled) => return Err(FetchError::Cancelled.into()),
                // The vegetation is only a candidate: a tile that fails is left out.
                Err(e) => (env.progress)(freemapper_adapter_api::note!(
                    "warning-point-cloud-unavailable-skipped",
                    tile = &name,
                    reason = Arg::error(e)
                )),
            }
        }
        Ok(fetched)
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_name(&record.tile)
            .then(|| file_of(&self.dir(cache, self.crs), &record.tile))
            .filter(|path| path.exists())
    }

    /// Computed from the box in EPSG:25833, so that it holds for a map in any zone.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let Some(lambert) = in_lambert(Crs::Utm33, &area.bbox_25833) else {
            return Vec::new();
        };
        let centre = Crs::Utm33.inverse(ProjectedPoint {
            easting: (area.bbox_25833.min_e + area.bbox_25833.max_e) / 2.0,
            northing: (area.bbox_25833.min_n + area.bbox_25833.max_n) / 2.0,
        });
        // A converted tile of the cache that lies under the area is not downloaded again.
        let held = centre.map_or(0, |centre| {
            let dir = self.dir(env.cache, Crs::for_position(centre));
            cached_tiles(&dir, &area.map_bbox).len()
        });
        (0..cells_under(&lambert).len())
            .map(|n| EstimateItem {
                what: "IGN point cloud (LiDAR HD, 1 km tile)".to_string(),
                megabytes: MB_PER_TILE,
                cached: n < held,
                part: Part::PointCloud,
                store: Store::Cache,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;

    use super::*;

    const URL: &str = "https://data.geopf.fr/telechargement/new.copc.laz";

    /// Returns of the tile 0677-6812: x, y in Lambert-93, height and class.
    fn echoes() -> Vec<(f64, f64, f64, u8)> {
        (0..300)
            .map(|i| {
                (
                    677_010.0 + f64::from(i % 20) * 49.5,
                    6_811_010.0 + f64::from(i / 20) * 66.0,
                    80.0 + f64::from(i) * 0.03,
                    [2, 3, 64][i as usize % 3],
                )
            })
            .collect()
    }

    /// A LAZ file of LAS 1.4, point format 6, as IGN has them.
    fn laz_bytes() -> Vec<u8> {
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
            x: transform(677_000.0),
            y: transform(6_811_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        for (i, (x, y, z, class)) in echoes().into_iter().enumerate() {
            writer
                .write_point(las::Point {
                    x,
                    y,
                    z,
                    classification: las::point::Classification::new(class).unwrap(),
                    return_number: 7,
                    number_of_returns: 9,
                    gps_time: Some(1000.0 + i as f64),
                    ..las::Point::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        std::fs::read(&path).unwrap()
    }

    fn feature(corner: &str, edition: &str, url: &str) -> String {
        format!(
            r#"{{"type":"Feature","geometry":null,"properties":{{"coordonnees_nw":"{corner}",
            "date_edition":"{edition}Z","date_debut_acquisition":"2024-03-07Z","url_npl":"{url}"}}}}"#
        )
    }

    /// The index, answering every query with `features`.
    fn served(features: &[String]) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{WFS_URL}?"),
            format!(
                r#"{{"type":"FeatureCollection","features":[{}]}}"#,
                features.join(",")
            )
            .into_bytes(),
        );
        fetcher
    }

    /// The tile of the area in two editions and a tile far off.
    fn usual() -> MapFetcher {
        let old = "https://data.geopf.fr/old.copc.laz";
        let far = "https://data.geopf.fr/far.copc.laz";
        let fetcher = served(&[
            feature("0677-6812", "2023-05-01", old),
            feature("0677-6812", "2025-01-21", URL),
            feature("0677-6812", "2024-05-01", old),
            feature("0690-6812", "2025-01-21", far),
        ]);
        fetcher.insert(URL, laz_bytes());
        fetcher
    }

    /// 200 m by 200 m in UTM 31 in the middle of the tile 0677-6812.
    fn area() -> BoundingBox {
        let c = Lambert93 {
            easting: 677_500.0,
            northing: 6_811_500.0,
        }
        .to_project(Crs::Utm31);
        BoundingBox {
            min_e: c.easting - 100.0,
            min_n: c.northing - 100.0,
            max_e: c.easting + 100.0,
            max_n: c.northing + 100.0,
        }
    }

    fn fetch_with(
        fetcher: &MapFetcher,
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
                today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            IgnClouds::new(Crs::Utm31).fetch(&mut env, &area())
        };
        (result, notes)
    }

    #[test]
    fn the_box_and_the_cells_follow_the_corners_of_the_area() {
        let lambert = in_lambert(Crs::Utm31, &area()).unwrap();
        assert!(
            lambert.min_e > 677_390.0 && lambert.min_e <= 677_401.0,
            "{lambert:?}"
        );
        assert!(
            lambert.max_n >= 6_811_599.0 && lambert.max_n < 6_811_610.0,
            "{lambert:?}"
        );
        assert_eq!(cells_under(&lambert), [(677, 6812)]);
        let across = BoundingBox {
            min_e: 676_900.0,
            min_n: 6_811_900.0,
            max_e: 677_100.0,
            max_n: 6_812_100.0,
        };
        assert_eq!(
            cells_under(&across),
            [(676, 6812), (676, 6813), (677, 6812), (677, 6813)]
        );
        // A box that ends on the edge of a tile does not reach into the next one.
        let exact = BoundingBox {
            min_e: 677_000.0,
            min_n: 6_811_000.0,
            max_e: 678_000.0,
            max_n: 6_812_000.0,
        };
        assert_eq!(cells_under(&exact), [(677, 6812)]);
    }

    #[test]
    fn a_box_with_more_tiles_than_the_index_names_has_none() {
        let square = |km: f64| BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: km * 1000.0,
            max_n: 1000.0,
        };
        assert_eq!(cells_under(&square(1000.0)).len(), 1000);
        assert!(cells_under(&square(1001.0)).is_empty());
    }

    #[test]
    fn the_newest_edition_of_a_tile_under_the_area_is_converted_into_the_zone_of_the_map() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = usual();
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        let tiles = result.unwrap();
        assert_eq!(tiles.len(), 1, "{notes:?}");
        let tile = &tiles[0];
        assert_eq!(tile.record.tile, "0677-6812_2025-01-21");
        assert_eq!(tile.record.url, URL);
        assert_eq!(tile.record.published, NaiveDate::from_ymd_opt(2024, 3, 7));
        assert_eq!(
            tile.path,
            scratch
                .path()
                .join("ign/pointcloud/25831/0677-6812_2025-01-21.laz")
        );
        let query = fetcher.log.borrow()[0].clone();
        assert!(query.contains(&format!("TYPENAMES={INDEX}")), "{query}");
        assert!(query.ends_with(",CRS:84&COUNT=1000"), "{query}");

        let raw = std::fs::read(&tile.path).unwrap();
        assert_eq!(raw[104] & 0x80, 0x80, "not compressed: {}", raw[104]);
        let mut reader = las::Reader::from_path(&tile.path).unwrap();
        let header = reader.header().clone();
        let mut data = las::PointDataBuilder::new().for_header(&header).build();
        let mut points = Vec::new();
        while reader.fill_points(100_000, &mut data).unwrap() > 0 {
            points.extend(data.points().map(Result::unwrap));
        }
        assert_eq!(points.len(), 300);
        for (point, (x, y, z, class)) in points.iter().zip(echoes()) {
            let utm = Lambert93 {
                easting: x,
                northing: y,
            }
            .to_project(Crs::Utm31);
            assert!((point.x - utm.easting).abs() < 0.0101);
            assert!((point.y - utm.northing).abs() < 0.0101);
            assert!((point.z - z).abs() < 0.0101);
            assert_eq!(u8::from(point.classification), class);
            assert_eq!((point.return_number, point.number_of_returns), (7, 9));
        }
        let left: Vec<String> = std::fs::read_dir(tile.path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["0677-6812_2025-01-21.laz"]);

        // A second run takes it from the cache, and offline too, without a request.
        let calls = fetcher.log.borrow().len();
        let (again, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert_eq!(again.unwrap().len(), 1);
        assert!(
            notes.contains(&"progress-point-cloud-cached".to_string()),
            "{notes:?}"
        );
        assert_eq!(fetcher.log.borrow().len(), calls + 1, "only the index");
        let (offline, _) = fetch_with(&MapFetcher::default(), FetchMode::Offline, scratch.path());
        assert_eq!(offline.unwrap()[0].record.tile, "0677-6812_2025-01-21");
        let clouds = IgnClouds::new(Crs::Utm31);
        let cache = CacheDir::new(scratch.path().to_path_buf());
        assert_eq!(clouds.cached(&cache, &tile.record), Some(tile.path.clone()));
        let climbing = PointCloudRecord {
            tile: "../x".into(),
            ..tile.record.clone()
        };
        assert_eq!(clouds.cached(&cache, &climbing), None);
    }

    #[test]
    fn a_tile_that_fails_is_left_out_with_a_warning_and_leaves_nothing() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served(&[feature("0677-6812", "2025-01-21", URL)]);
        fetcher.insert(URL, b"no laser file".to_vec());
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert!(result.unwrap().is_empty());
        assert!(
            notes.contains(&"warning-point-cloud-unavailable-skipped".to_string()),
            "{notes:?}"
        );
        let dir = scratch.path().join("ign/pointcloud/25831");
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn a_name_the_server_makes_up_is_not_made_a_path_and_a_full_index_is_an_error() {
        let scratch = tempfile::tempdir().unwrap();
        for (corner, edition) in [("../../x-1", "2025-01-21"), ("0677-6812", "../x")] {
            let fetcher = served(&[feature(corner, edition, URL)]);
            let (result, _) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
            assert!(result.unwrap().is_empty());
            assert_eq!(fetcher.log.borrow().len(), 1, "only the index");
        }
        let many = vec![feature("0677-6812", "2025-01-21", URL); MAX_FEATURES];
        let (result, _) = fetch_with(&served(&many), FetchMode::Online, scratch.path());
        assert!(result.is_err());
    }

    #[test]
    fn the_estimate_counts_the_tiles_under_the_area_and_those_in_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let c = Lambert93 {
            easting: 677_500.0,
            northing: 6_811_500.0,
        }
        .to_project(Crs::Utm33);
        let estimated = EstimateArea {
            bbox_25833: BoundingBox {
                min_e: c.easting - 100.0,
                min_n: c.northing - 100.0,
                max_e: c.easting + 100.0,
                max_n: c.northing + 100.0,
            },
            map_bbox: area(),
            today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
        };
        let env = EstimateEnv { cache: &cache };
        let before = IgnClouds::new(Crs::Utm31).estimate(&estimated, &env);
        assert!(!before.is_empty() && before.len() <= 4);
        assert!(before.iter().all(|i| {
            !i.cached
                && i.megabytes == MB_PER_TILE
                && i.part == Part::PointCloud
                && i.store == Store::Cache
        }));
        let (result, _) = fetch_with(&usual(), FetchMode::Online, scratch.path());
        assert_eq!(result.unwrap().len(), 1);
        let after = IgnClouds::new(Crs::Utm31).estimate(&estimated, &env);
        assert_eq!(after.iter().filter(|i| i.cached).count(), 1);
    }

    #[test]
    fn a_file_name_holds_digits_and_dashes_only_and_is_short() {
        assert!(is_name("0677-6812_2025-01-21"));
        for name in ["", "..", "a", "0677/6812", &"1".repeat(41)] {
            assert!(!is_name(name), "{name}");
        }
    }

    #[test]
    fn the_index_is_asked_for_the_degrees_of_the_area_and_the_first_of_equal_editions_counts() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served(&[
            feature("0677-6812", "2025-01-21", URL),
            feature(
                "0677-6812",
                "2025-01-21",
                "https://data.geopf.fr/twin.copc.laz",
            ),
        ]);
        fetcher.insert(URL, laz_bytes());
        let (result, _) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert_eq!(result.unwrap()[0].record.url, URL);
        let query = fetcher.log.borrow()[0].clone();
        let bbox: Vec<f64> = query
            .split("&BBOX=")
            .nth(1)
            .unwrap()
            .split(',')
            .take(4)
            .map(|v| v.parse().unwrap())
            .collect();
        // 677 500, 6 811 500 in Lambert-93 is near 2.696 E, 48.404 N.
        assert!(
            bbox[0] > 2.69 && bbox[0] < bbox[2] && bbox[2] < 2.70,
            "{bbox:?}"
        );
        assert!(
            bbox[1] > 48.40 && bbox[1] < bbox[3] && bbox[3] < 48.41,
            "{bbox:?}"
        );
    }

    #[test]
    fn a_converted_tile_is_compressed_without_extra_bytes_and_offset_below_its_corner() {
        let scratch = tempfile::tempdir().unwrap();
        let (from, to) = (
            scratch.path().join("in.las"),
            scratch.path().join("out.laz"),
        );
        let mut builder = las::Builder::from((1, 4));
        builder.point_format = las::point::Format::new(6).unwrap();
        builder.point_format.extra_bytes = 2;
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(677_000.0),
            y: transform(6_811_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&from, builder.into_header().unwrap()).unwrap();
        for (x, y) in [(677_100.0, 6_811_100.0), (677_900.0, 6_811_900.0)] {
            writer
                .write_point(las::Point {
                    x,
                    y,
                    gps_time: Some(1.0),
                    extra_bytes: vec![1, 2],
                    ..las::Point::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        convert(&from, &to, Crs::Utm31).unwrap();
        // The file name decides nothing: the header says whether it is compressed.
        assert_eq!(std::fs::read(&to).unwrap()[104] & 0x80, 0x80);
        let header = las::Reader::from_path(&to).unwrap().header().clone();
        assert_eq!(header.point_format().extra_bytes, 0);
        let (bounds, transforms) = (header.bounds(), header.transforms());
        for (offset, low) in [
            (transforms.x.offset, bounds.min.x),
            (transforms.y.offset, bounds.min.y),
        ] {
            assert!(low - offset > 9.0 && low - offset < 13.0, "{offset} {low}");
        }
    }

    #[test]
    fn offline_only_the_tiles_that_meet_the_area_are_used() {
        let scratch = tempfile::tempdir().unwrap();
        let (result, _) = fetch_with(&usual(), FetchMode::Online, scratch.path());
        let path = result.unwrap()[0].path.clone();
        let dir = path.parent().unwrap();
        let b = las::Reader::from_path(&path).unwrap().header().bounds();
        let at = |min_e: f64, min_n: f64| BoundingBox {
            min_e,
            min_n,
            max_e: min_e + 10.0,
            max_n: min_n + 10.0,
        };
        let (e, n) = (b.min.x + 100.0, b.min.y + 100.0);
        assert_eq!(cached_tiles(dir, &at(e, n)).len(), 1);
        for outside in [
            at(b.min.x - 20.0, n),
            at(b.max.x + 10.0, n),
            at(e, b.min.y - 20.0),
            at(e, b.max.y + 10.0),
        ] {
            assert!(cached_tiles(dir, &outside).is_empty(), "{outside:?}");
        }
    }
}
