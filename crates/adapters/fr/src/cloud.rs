// SPDX-License-Identifier: AGPL-3.0-or-later

//! The laser point clouds of France: LiDAR HD of IGN, classified returns in 1 km tiles of 170 to
//! 300 MB (COPC, LAS 1.4, at least 10 pulses per m²), for the vegetation of forest maps (ADR
//! 0236). The tiles are in Lambert-93 and the engine reads only clouds in the CRS of the map, so
//! each part is converted once into the UTM zone of the map (heights stay as they are, in the
//! system of the terrain model) and kept in the cache. Of a tile only the octree nodes under the
//! map are downloaded, with byte ranges (ADR 0238).

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, get_with_retries};
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon, ProjectedPoint};
use freemapper_sources::cache_tiles;
use serde_json::Value;

use crate::cadastre::WFS_URL;
use crate::lambert93::Lambert93;
use crate::rasters::PROVIDER;
use crate::remote::{BLOCK, Remote};

/// The WFS layer that names the tiles.
pub const INDEX: &str = "IGNF_LIDAR-HD_METADONNEE:metadata";

/// The most tiles the index is asked for; no map comes near it.
const MAX_FEATURES: usize = 1000;

/// MB of a tile (174 MB measured; the point counts of its neighbours say up to 300 MB).
const MB_PER_TILE: f64 = 220.0;

/// The most a tile may have: nearly three times what the heaviest expected weighs.
const MAX_TILE_BYTES: u64 = 800 << 20;

/// The share of a tile that is downloaded at least: the coarse nodes of the octree cover all of it.
const LEAST_SHARE: f64 = 0.05;

/// The parts a side of a tile is cut into for the window that is read of it: 100 m each.
const PARTS: u32 = 10;

/// Metres read beyond the area, for the corners that the move into the zone bends.
const MARGIN_M: f64 = 10.0;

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
    /// The bytes asked of the server at a time.
    block: u64,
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
            block: BLOCK,
        }
    }

    /// The UTM zone these clouds are converted into.
    pub(crate) fn crs(&self) -> Crs {
        self.crs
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

/// The part of a tile that is read, in [`PARTS`] of its side from its south-west corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    west: u32,
    south: u32,
    east: u32,
    north: u32,
}

impl Window {
    const WHOLE: Window = Window {
        west: 0,
        south: 0,
        east: PARTS,
        north: PARTS,
    };

    /// The part of the tile `cell` that a box in Lambert-93 needs; none when it misses the tile.
    fn of(cell: Cell, area: &BoundingBox) -> Option<Window> {
        let west = f64::from(cell.0) * TILE_M;
        let south = f64::from(cell.1) * TILE_M - TILE_M;
        let part = TILE_M / f64::from(PARTS);
        let within = |parts: f64| parts.clamp(0.0, f64::from(PARTS)) as u32;
        let low = |m: f64, edge: f64| within(((m - MARGIN_M - edge) / part).floor());
        let high = |m: f64, edge: f64| within(((m + MARGIN_M - edge) / part).ceil());
        let window = Window {
            west: low(area.min_e, west),
            south: low(area.min_n, south),
            east: high(area.max_e, west),
            north: high(area.max_n, south),
        };
        (window.west < window.east && window.south < window.north).then_some(window)
    }

    fn contains(&self, other: &Window) -> bool {
        self.west <= other.west
            && self.south <= other.south
            && self.east >= other.east
            && self.north >= other.north
    }

    fn meets(&self, other: &Window) -> bool {
        self.west < other.east
            && other.west < self.east
            && self.south < other.north
            && other.south < self.north
    }

    /// The share of the tile.
    fn share(&self) -> f64 {
        f64::from((self.east - self.west) * (self.north - self.south)) / f64::from(PARTS * PARTS)
    }

    /// The window in Lambert-93.
    fn bounds(&self, cell: Cell) -> BoundingBox {
        let west = f64::from(cell.0) * TILE_M;
        let south = f64::from(cell.1) * TILE_M - TILE_M;
        let part = TILE_M / f64::from(PARTS);
        BoundingBox {
            min_e: west + f64::from(self.west) * part,
            min_n: south + f64::from(self.south) * part,
            max_e: west + f64::from(self.east) * part,
            max_n: south + f64::from(self.north) * part,
        }
    }

    /// The name of the file that holds this window: `<corner>_<edition>`, followed by
    /// `_<west>-<south>-<east>-<north>` when it is not the whole tile.
    fn name(&self, cell: Cell, edition: &str) -> String {
        let name = format!("{:04}-{:04}_{edition}", cell.0, cell.1);
        match *self {
            Window::WHOLE => name,
            Window {
                west,
                south,
                east,
                north,
            } => format!("{name}_{west}-{south}-{east}-{north}"),
        }
    }
}

/// A converted file of the cache, by its name.
struct Held {
    name: String,
    cell: Cell,
    edition: String,
    window: Window,
}

/// What a file name says; none for a name that is not one of [`Window::name`].
fn held(name: &str) -> Option<Held> {
    if !is_name(name) {
        return None;
    }
    let mut parts = name.split('_');
    let (cell, edition) = (cell_of(parts.next()?)?, parts.next()?);
    let window = match parts.next() {
        None => Window::WHOLE,
        Some(numbers) => {
            let numbers: Vec<u32> = numbers.split('-').filter_map(|n| n.parse().ok()).collect();
            let [west, south, east, north] = numbers[..] else {
                return None;
            };
            Window {
                west,
                south,
                east,
                north,
            }
        }
    };
    Some(Held {
        name: name.to_string(),
        cell,
        edition: edition.to_string(),
        window,
    })
}

/// The converted files in `dir`.
fn files(dir: &Path) -> Vec<Held> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<Held> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| held(entry.file_name().to_str()?.strip_suffix(".laz")?))
        .collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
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
    let body = get_with_retries(env.fetcher, &url, |body| Ok(body.to_vec()))?;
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
        && name.len() <= 48
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn file_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.laz"))
}

/// Writes the returns of the window `window` of the tile `from` (in Lambert-93) into the LAZ
/// file `to` in `crs`: the same returns with the same classes, echoes and times, their positions
/// moved, their heights kept. The extra bytes and the octree of the COPC file stay behind.
fn convert<R: Read + Seek>(
    from: R,
    to: &Path,
    crs: Crs,
    window: &BoundingBox,
) -> Result<(), String> {
    let mut reader = las::CopcReader::new(from).map_err(|e| e.to_string())?;
    let source = reader.header().clone();
    let info = source
        .copc_info_vlr()
        .ok_or_else(|| "no COPC file".to_string())?;
    let corners = [
        (window.min_e, window.min_n),
        (window.min_e, window.max_n),
        (window.max_e, window.min_n),
        (window.max_e, window.max_n),
    ]
    .map(|(easting, northing)| Lambert93 { easting, northing }.to_project(crs));
    let low = |f: fn(&ProjectedPoint) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
    let (west, south) = (low(|p| p.easting), low(|p| p.northing));
    let transform = |offset| las::Transform {
        scale: 0.01,
        offset,
    };
    let mut builder = las::Builder::from((1, 4));
    // `CopcReader` takes only compressed files, so the format of the source is compressed and
    // stays so; a test pins the flag in the written header.
    builder.point_format = las::point::Format {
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
    // The nodes of the octree that reach into the window, in the order they lie in the file.
    let reached = las::Bounds {
        min: las::Vector {
            x: window.min_e,
            y: window.min_n,
            z: f64::MIN,
        },
        max: las::Vector {
            x: window.max_e,
            y: window.max_n,
            z: f64::MAX,
        },
    };
    let mut nodes: Vec<_> = reader
        .hierarchy_entries()
        .filter(|node| node.key.bounds(&info).intersect(&reached))
        .collect();
    nodes.sort_by_key(|node| node.offset);
    let file = File::create(to).map_err(|e| e.to_string())?;
    let mut writer =
        las::Writer::new(std::io::BufWriter::new(file), header).map_err(|e| e.to_string())?;
    let result = move_returns(&mut reader, &nodes, &mut writer, crs, window);
    if result.is_err() {
        // A writer dropped half way finishes its chunk once more, which the compressor cannot do
        // after an error; the part file is deleted by the caller anyway.
        std::mem::forget(writer);
    }
    result
}

fn move_returns<R: Read + Seek>(
    reader: &mut las::CopcReader<'_, R>,
    nodes: &[las::copc::Entry],
    writer: &mut las::Writer<std::io::BufWriter<File>>,
    crs: Crs,
    window: &BoundingBox,
) -> Result<(), String> {
    for node in nodes {
        for point in reader.read_entry(node).map_err(|e| e.to_string())?.points() {
            let mut point = point.map_err(|e| e.to_string())?;
            if point.x < window.min_e
                || point.x > window.max_e
                || point.y < window.min_n
                || point.y > window.max_n
            {
                continue;
            }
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

/// The converted tiles of `dir` that a box in Lambert-93 meets: of each cell the newest edition,
/// of that a file that holds what the box needs, else the one that holds the most. A file that
/// holds nothing of what the box needs is none.
fn cached_tiles(dir: &Path, area: &BoundingBox) -> Vec<PointCloudTile> {
    let mut best: BTreeMap<Cell, ((String, bool, u32), String)> = BTreeMap::new();
    for file in files(dir) {
        let needed = Window::of(file.cell, area).filter(|needed| file.window.meets(needed));
        let Some(needed) = needed else {
            continue;
        };
        let (w, n) = (&file.window, file.window.contains(&needed));
        let parts = w.east.saturating_sub(w.west) * w.north.saturating_sub(w.south);
        let rank = (file.edition, n, parts);
        if best.get(&file.cell).is_none_or(|(held, _)| *held < rank) {
            best.insert(file.cell, (rank, file.name));
        }
    }
    best.into_values()
        .map(|(_, name)| PointCloudTile {
            path: file_of(dir, &name),
            record: PointCloudRecord {
                tile: name,
                url: String::new(),
                published: None,
            },
        })
        .collect()
}

impl IgnClouds {
    /// The window `window` of the tile at `url`, converted into `path` through a part file that
    /// is gone afterwards, whatever came of it.
    fn make(
        &self,
        env: &mut AdapterEnv<'_>,
        url: &str,
        path: &Path,
        window: &BoundingBox,
    ) -> Result<(), FetchError> {
        let dir = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
        let part = cache_tiles::part_name(path);
        let failed = RefCell::new(None);
        let result = Remote::open(env.fetcher, url, MAX_TILE_BYTES, self.block, &failed)
            .and_then(|tile| {
                convert(tile, &part, self.crs, window).map_err(|message| {
                    failed
                        .borrow_mut()
                        .take()
                        .unwrap_or_else(|| FetchError::CorruptArchive {
                            url: url.to_string(),
                            message,
                        })
                })
            })
            .and_then(|()| {
                std::fs::rename(&part, path).map_err(|e| FetchError::Io(path.to_path_buf(), e))
            });
        let _ = std::fs::remove_file(&part);
        result
    }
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
        let (Some(around), Some(lambert)) = (degrees(self.crs, bbox), in_lambert(self.crs, bbox))
        else {
            return Ok(Vec::new());
        };
        if env.mode == FetchMode::Offline {
            return Ok(cached_tiles(&dir, &lambert));
        }
        let mut tiles = Vec::new();
        // The part of its tile each file is made of.
        let mut windows = HashMap::new();
        for (cell, tile) in listed(env, around, &cells_under(&lambert))? {
            let Some(window) = Window::of(cell, &lambert) else {
                continue;
            };
            // A file that holds more of the tile than the map needs serves it as well.
            let kept = files(&dir).into_iter().find(|f| {
                f.cell == cell && f.edition == tile.edition && f.window.contains(&window)
            });
            let name = kept.map_or_else(|| window.name(cell, &tile.edition), |f| f.name);
            windows.insert(name.clone(), window.bounds(cell));
            tiles.push(cache_tiles::Listed::new(name, &tile.url, tile.acquired));
        }
        cache_tiles::fetch_tiles(
            env,
            &dir,
            &tiles,
            |dir, tile| file_of(dir, &tile.id),
            |env, tile, path| {
                (env.progress)(freemapper_adapter_api::note!(
                    "progress-model-read",
                    model = freemapper_adapter_api::note::model(&format!(
                        "IGN point cloud {} (to UTM)",
                        tile.id
                    ))
                ));
                Ok(self.make(env, &tile.url, path, &windows[&tile.id])?)
            },
        )
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_name(&record.tile)
            .then(|| file_of(&self.dir(cache, self.crs), &record.tile))
            .and_then(|path| cache_tiles::cached_tile(&path))
    }

    /// Computed from the box in EPSG:25833, so that it holds for a map in any zone.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let Some(lambert) = in_lambert(Crs::Utm33, &area.region_bbox.get()) else {
            return Vec::new();
        };
        let centre = Crs::Utm33.inverse(ProjectedPoint {
            easting: (area.region_bbox.get().min_e + area.region_bbox.get().max_e) / 2.0,
            northing: (area.region_bbox.get().min_n + area.region_bbox.get().max_n) / 2.0,
        });
        // The part of a tile that the cache already holds is not downloaded again.
        let zone = centre.map(Crs::for_position);
        let kept = zone.map_or_else(Vec::new, |zone| files(&self.dir(env.cache, zone)));
        let map = zone.and_then(|zone| in_lambert(zone, &area.map_bbox));
        cells_under(&lambert)
            .into_iter()
            .map(|cell| {
                let window = map.as_ref().and_then(|map| Window::of(cell, map));
                EstimateItem {
                    what: "IGN point cloud (LiDAR HD, 1 km tile)".to_string(),
                    megabytes: MB_PER_TILE * window.map_or(1.0, |w| w.share().max(LEAST_SHARE)),
                    cached: window.is_some_and(|needed| {
                        kept.iter()
                            .any(|f| f.cell == cell && f.window.contains(&needed))
                    }),
                    part: Part::PointCloud,
                    store: Store::Cache,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::fetch::{ByteRange, Fetcher};
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use laz::record::RecordCompressor;

    use super::*;

    /// A fetcher that notes the ranges it is asked for.
    struct Asked<'a> {
        inner: &'a MapFetcher,
        ranges: RefCell<Vec<std::ops::Range<u64>>>,
    }

    impl Fetcher for Asked<'_> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.inner.get(url)
        }

        fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
            if let ByteRange::From { start, len } = range {
                self.ranges.borrow_mut().push(start..start + len);
            }
            self.inner.get_range(url, range)
        }
    }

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

    /// A node of the octree: level, column, row and the returns it holds.
    type Node = (i32, i32, i32, Vec<usize>);

    /// The returns spread over the root and the four quadrants under it.
    fn nodes() -> Vec<Node> {
        let mut nodes = vec![(0, 0, 0, Vec::new())];
        nodes.extend([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| (1, x, y, Vec::new())));
        for (i, (x, y, ..)) in echoes().into_iter().enumerate() {
            let node = if i % 5 == 0 {
                0
            } else {
                1 + usize::from(x >= 677_500.0) + 2 * usize::from(y >= 6_811_500.0)
            };
            nodes[node].3.push(i);
        }
        nodes
    }

    /// A return of point format 6 with `extra` bytes behind it.
    fn record(i: usize, extra: u16) -> Vec<u8> {
        let (x, y, z, class) = echoes()[i];
        let mut record = Vec::new();
        for v in [x - 677_000.0, y - 6_811_000.0, z] {
            record.extend(((v * 100.0).round() as i32).to_le_bytes());
        }
        record.extend(0_u16.to_le_bytes());
        // Return 7 of 9, no flags, the class, no user data, no angle, source 0.
        record.extend([0x97, 0, class, 0, 0, 0, 0, 0]);
        record.extend((1000.0 + i as f64).to_le_bytes());
        record.extend((0..extra).map(|b| b as u8));
        record
    }

    /// A COPC tile of the octree [`nodes`] as IGN has them (LAS 1.4, point format 6), and where
    /// the chunk of each node lies in it.
    fn copc(extra: u16) -> (Vec<u8>, Vec<std::ops::Range<u64>>) {
        let laz = laz::LazVlrBuilder::default()
            .with_point_format(6, extra)
            .unwrap()
            .with_variable_chunk_size()
            .build();
        let mut laszip = Vec::new();
        laz.write_to(&mut laszip).unwrap();
        let vlr = |user: &str, id: u16, length: usize| {
            let mut head = vec![0; 54];
            head[2..2 + user.len()].copy_from_slice(user.as_bytes());
            head[18..20].copy_from_slice(&id.to_le_bytes());
            head[20..22].copy_from_slice(&(length as u16).to_le_bytes());
            head
        };
        let start = 375 + 54 + 160 + 54 + laszip.len();

        let mut chunks = Vec::new();
        let mut lies = Vec::new();
        let mut entries = Vec::new();
        for (level, x, y, returns) in nodes() {
            let mut compressor = laz::record::LayeredPointRecordCompressor::new(Vec::new());
            compressor.set_fields_from(laz.items()).unwrap();
            for &i in &returns {
                compressor.compress_next(&record(i, extra)).unwrap();
            }
            compressor.done().unwrap();
            let chunk = compressor.into_inner();
            let at = (start + chunks.len()) as u64;
            lies.push(at..at + chunk.len() as u64);
            for v in [level, x, y, 0] {
                entries.extend(v.to_le_bytes());
            }
            entries.extend(at.to_le_bytes());
            entries.extend((chunk.len() as i32).to_le_bytes());
            entries.extend((returns.len() as i32).to_le_bytes());
            chunks.extend(chunk);
        }
        let behind = start + chunks.len();

        let mut header = vec![0; 375];
        header[..4].copy_from_slice(b"LASF");
        header[24..26].copy_from_slice(&[1, 4]);
        header[94..96].copy_from_slice(&375_u16.to_le_bytes());
        header[96..100].copy_from_slice(&(start as u32).to_le_bytes());
        header[100..104].copy_from_slice(&2_u32.to_le_bytes());
        header[104] = 6 | 0x80;
        header[105..107].copy_from_slice(&(30 + extra).to_le_bytes());
        let doubles = [
            // Scales, offsets, then the highest and lowest of x, y and z.
            [0.01_f64, 0.01, 0.01, 677_000.0, 6_811_000.0, 0.0].as_slice(),
            &[677_951.0, 677_010.0, 6_811_935.0, 6_811_010.0, 90.0, 80.0],
        ]
        .concat();
        for (i, v) in doubles.into_iter().enumerate() {
            header[131 + 8 * i..139 + 8 * i].copy_from_slice(&v.to_le_bytes());
        }
        header[235..243].copy_from_slice(&(behind as u64).to_le_bytes());
        header[243..247].copy_from_slice(&1_u32.to_le_bytes());
        header[247..255].copy_from_slice(&300_u64.to_le_bytes());

        let mut file = header;
        file.extend(vlr("copc", 1, 160));
        let mut info = Vec::new();
        // The centre and half the side of the octree, the spacing, the root page of the
        // hierarchy.
        for v in [677_500.0, 6_811_500.0, 500.0, 500.0, 10.0_f64] {
            info.extend(v.to_le_bytes());
        }
        info.extend((behind as u64 + 60).to_le_bytes());
        info.extend((entries.len() as u64).to_le_bytes());
        info.resize(160, 0);
        file.extend(info);
        file.extend(vlr("laszip encoded", 22204, laszip.len()));
        file.extend(laszip);
        file.extend(chunks);
        let mut evlr = vec![0; 60];
        evlr[2..6].copy_from_slice(b"copc");
        evlr[18..20].copy_from_slice(&1000_u16.to_le_bytes());
        evlr[20..28].copy_from_slice(&(entries.len() as u64).to_le_bytes());
        file.extend(evlr);
        file.extend(entries);
        (file, lies)
    }

    fn laz_bytes() -> Vec<u8> {
        copc(0).0
    }

    /// The returns of a converted file by their number (their time less 1000).
    fn converted(path: &Path) -> BTreeMap<usize, las::Point> {
        let mut reader = las::Reader::from_path(path).unwrap();
        let header = reader.header().clone();
        let mut data = las::PointDataBuilder::new().for_header(&header).build();
        let mut points = BTreeMap::new();
        while reader.fill_points(100_000, &mut data).unwrap() > 0 {
            for point in data.points().map(Result::unwrap) {
                points.insert((point.gps_time.unwrap() - 1000.0) as usize, point);
            }
        }
        points
    }

    /// The numbers of the returns inside a box in Lambert-93.
    fn inside(area: &BoundingBox) -> Vec<usize> {
        echoes()
            .into_iter()
            .enumerate()
            .filter(|(_, (x, y, ..))| {
                (area.min_e..=area.max_e).contains(x) && (area.min_n..=area.max_n).contains(y)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// The window of [`area`] in Lambert-93.
    const WINDOW: BoundingBox = BoundingBox {
        min_e: 677_300.0,
        min_n: 6_811_300.0,
        max_e: 677_700.0,
        max_n: 6_811_700.0,
    };

    const NAME: &str = "0677-6812_2025-01-21_3-3-7-7";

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
    fn the_part_under_the_area_of_the_newest_edition_is_converted_into_the_zone_of_the_map() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = usual();
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        let tiles = result.unwrap();
        assert_eq!(tiles.len(), 1, "{notes:?}");
        let tile = &tiles[0];
        assert_eq!(tile.record.tile, NAME);
        assert_eq!(tile.record.url, URL);
        assert_eq!(tile.record.published, NaiveDate::from_ymd_opt(2024, 3, 7));
        assert_eq!(
            tile.path,
            scratch
                .path()
                .join(format!("ign/pointcloud/25831/{NAME}.laz"))
        );
        let query = fetcher.log.borrow()[0].clone();
        assert!(query.contains(&format!("TYPENAMES={INDEX}")), "{query}");
        assert!(query.ends_with(",CRS:84&COUNT=1000"), "{query}");

        let raw = std::fs::read(&tile.path).unwrap();
        assert_eq!(raw[104] & 0x80, 0x80, "not compressed: {}", raw[104]);
        let points = converted(&tile.path);
        let expected = inside(&WINDOW);
        assert!(expected.len() > 20 && expected.len() < 100);
        assert_eq!(points.keys().copied().collect::<Vec<_>>(), expected);
        for (i, point) in &points {
            let (x, y, z, class) = echoes()[*i];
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
        assert_eq!(left, [format!("{NAME}.laz")]);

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
        assert_eq!(offline.unwrap()[0].record.tile, NAME);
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
    fn the_nodes_of_the_octree_outside_the_area_are_not_asked_for() {
        let scratch = tempfile::tempdir().unwrap();
        let (bytes, lies) = copc(0);
        let fetcher = served(&[]);
        fetcher.insert(URL, bytes);
        let asked = Asked {
            inner: &fetcher,
            ranges: RefCell::new(Vec::new()),
        };
        let failed = RefCell::new(None);
        // Blocks of 64 bytes show which parts are read.
        let tile = Remote::open(&asked, URL, MAX_TILE_BYTES, 64, &failed).unwrap();
        let corner = BoundingBox {
            min_e: 677_000.0,
            min_n: 6_811_000.0,
            max_e: 677_300.0,
            max_n: 6_811_300.0,
        };
        let to = scratch.path().join("out.laz");
        convert(tile, &to, Crs::Utm31, &corner).unwrap();
        assert_eq!(
            converted(&to).keys().copied().collect::<Vec<_>>(),
            inside(&corner)
        );
        let read = |node: &std::ops::Range<u64>| {
            let ranges = asked.ranges.borrow();
            // The blocks that lie in the node as a whole.
            ranges
                .iter()
                .any(|r| r.start >= node.start && r.end <= node.end)
        };
        assert!(read(&lies[0]) && read(&lies[1]), "root and south-west");
        for far in &lies[2..] {
            assert!(!read(far), "{far:?}");
        }
    }

    #[test]
    fn a_window_is_cut_in_hundreds_of_metres_and_names_its_file() {
        let area = |min_e: f64, min_n: f64, max_e: f64, max_n: f64| BoundingBox {
            min_e,
            min_n,
            max_e,
            max_n,
        };
        let cell = (677, 6812);
        let of = |a: BoundingBox| Window::of(cell, &a).map(|w| w.name(cell, "2025-01-21"));
        assert_eq!(
            of(area(677_395.0, 6_811_395.0, 677_605.0, 6_811_605.0)).unwrap(),
            NAME
        );
        // The margin of 10 m reaches into the next part.
        assert_eq!(
            of(area(677_405.0, 6_811_411.0, 677_595.0, 6_811_589.0)).unwrap(),
            "0677-6812_2025-01-21_3-4-7-6"
        );
        assert_eq!(
            of(area(676_000.0, 6_810_000.0, 679_000.0, 6_813_000.0)).unwrap(),
            "0677-6812_2025-01-21"
        );
        assert_eq!(
            of(area(678_020.0, 6_811_000.0, 678_100.0, 6_812_000.0)),
            None
        );
        assert_eq!(
            of(area(677_000.0, 6_810_000.0, 678_000.0, 6_810_980.0)),
            None
        );
        let window = held(NAME).unwrap().window;
        assert_eq!(window.bounds(cell), WINDOW);
        assert_eq!(window.share(), 0.16);
        assert_eq!(held("0677-6812_2025-01-21").unwrap().window, Window::WHOLE);
        assert!(held("0677-6812_2025-01-21_3-3-7").is_none());
        assert!(held("0677-6812").is_none());
        for smaller in ["x_x_4-3-7-7", "x_x_3-4-7-7", "x_x_3-3-6-7", "x_x_3-3-7-6"] {
            let numbers = smaller.rsplit('_').next().unwrap();
            let other = held(&format!("0677-6812_2025-01-21_{numbers}"))
                .unwrap()
                .window;
            assert!(window.contains(&other) && !other.contains(&window));
        }
    }

    #[test]
    fn returns_on_the_edges_of_the_window_are_kept() {
        let scratch = tempfile::tempdir().unwrap();
        let to = scratch.path().join("out.laz");
        // The first and third column and the first and third row of the returns.
        let edges = BoundingBox {
            min_e: 677_010.0,
            min_n: 6_811_010.0,
            max_e: 677_109.0,
            max_n: 6_811_142.0,
        };
        convert(std::io::Cursor::new(copc(0).0), &to, Crs::Utm31, &edges).unwrap();
        let kept: Vec<usize> = converted(&to).keys().copied().collect();
        assert_eq!(kept, [0, 1, 2, 20, 21, 22, 40, 41, 42]);
    }

    #[test]
    fn offline_the_larger_part_counts_by_its_area_and_the_first_of_equals_stays() {
        let needs = BoundingBox {
            min_e: 677_395.0,
            min_n: 6_811_395.0,
            max_e: 677_605.0,
            max_n: 6_811_605.0,
        };
        for (names, best) in [
            // 9 parts in a strip against 16 in a square.
            (["3-0-4-9", "2-2-6-6"], "2-2-6-6"),
            (["3-3-5-5", "5-5-7-7"], "3-3-5-5"),
        ] {
            let scratch = tempfile::tempdir().unwrap();
            for window in names {
                let name = format!("0677-6812_2025-01-21_{window}");
                std::fs::write(file_of(scratch.path(), &name), b"kept").unwrap();
            }
            let chosen = cached_tiles(scratch.path(), &needs);
            assert_eq!(
                chosen[0].record.tile,
                format!("0677-6812_2025-01-21_{best}")
            );
        }
    }

    #[test]
    fn windows_that_only_touch_do_not_meet() {
        let window = |west, south, east, north| Window {
            west,
            south,
            east,
            north,
        };
        let middle = window(3, 3, 7, 7);
        assert!(middle.meets(&window(6, 6, 9, 9)) && window(6, 6, 9, 9).meets(&middle));
        for beside in [
            window(7, 3, 9, 7),
            window(1, 3, 3, 7),
            window(3, 7, 7, 9),
            window(3, 1, 7, 3),
        ] {
            assert!(
                !middle.meets(&beside) && !beside.meets(&middle),
                "{beside:?}"
            );
        }
    }

    #[test]
    fn a_larger_part_in_the_cache_serves_and_a_smaller_one_does_not() {
        for (kept, serves) in [
            ("0677-6812_2025-01-21", true),
            ("0677-6812_2025-01-21_2-2-8-8", true),
            ("0677-6812_2025-01-21_4-3-7-7", false),
            ("0677-6812_2023-05-01", false),
        ] {
            let scratch = tempfile::tempdir().unwrap();
            let dir = scratch.path().join("ign/pointcloud/25831");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(file_of(&dir, kept), b"kept").unwrap();
            let (result, _) = fetch_with(&usual(), FetchMode::Online, scratch.path());
            let name = result.unwrap()[0].record.tile.clone();
            assert_eq!(name, if serves { kept } else { NAME }, "{kept}");
        }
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
            region_bbox: RegionBox::in_region_crs(BoundingBox {
                min_e: c.easting - 100.0,
                min_n: c.northing - 100.0,
                max_e: c.easting + 100.0,
                max_n: c.northing + 100.0,
            }),
            map_bbox: area(),
            today: NaiveDate::from_ymd_opt(2026, 12, 4).unwrap(),
        };
        let env = EstimateEnv { cache: &cache };
        // Another tile, and a part of this one that the map does not need, serve nothing.
        let dir = scratch.path().join("ign/pointcloud/25831");
        std::fs::create_dir_all(&dir).unwrap();
        for other in ["0690-6812_2025-01-21", "0677-6812_2025-01-21_0-0-1-1"] {
            std::fs::write(file_of(&dir, other), b"kept").unwrap();
        }
        let before = IgnClouds::new(Crs::Utm31).estimate(&estimated, &env);
        assert!(!before.is_empty() && before.len() <= 4);
        // 16 hundredths of the tile of the map; the other cells of the box of the estimate are
        // not under the map.
        assert!(
            before
                .iter()
                .any(|i| (i.megabytes - MB_PER_TILE * 0.16).abs() < 0.001),
            "{before:?}"
        );
        assert!(
            before
                .iter()
                .all(|i| { !i.cached && i.part == Part::PointCloud && i.store == Store::Cache })
        );
        let (result, _) = fetch_with(&usual(), FetchMode::Online, scratch.path());
        assert_eq!(result.unwrap().len(), 1);
        let after = IgnClouds::new(Crs::Utm31).estimate(&estimated, &env);
        assert_eq!(after.iter().filter(|i| i.cached).count(), 1);
    }

    #[test]
    fn a_file_name_holds_digits_and_dashes_only_and_is_short() {
        assert!(is_name("0677-6812_2025-01-21"));
        for name in ["", "..", "a", "0677/6812", &"1".repeat(49)] {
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
        let to = scratch.path().join("out.laz");
        let whole = Window::WHOLE.bounds((677, 6812));
        convert(std::io::Cursor::new(copc(2).0), &to, Crs::Utm31, &whole).unwrap();
        assert_eq!(converted(&to).len(), 300);
        // The file name decides nothing: the header says whether it is compressed.
        assert_eq!(std::fs::read(&to).unwrap()[104] & 0x80, 0x80);
        let header = las::Reader::from_path(&to).unwrap().header().clone();
        assert_eq!(header.point_format().extra_bytes, 0);
        let (bounds, transforms) = (header.bounds(), header.transforms());
        for (offset, low) in [
            (transforms.x.offset, bounds.min.x),
            (transforms.y.offset, bounds.min.y),
        ] {
            assert!(low - offset > 9.0 && low - offset < 40.0, "{offset} {low}");
        }
    }

    #[test]
    fn offline_the_newest_edition_that_holds_the_most_of_what_is_needed_is_used() {
        let scratch = tempfile::tempdir().unwrap();
        let dir = scratch.path();
        let chosen = || -> Vec<String> {
            let needs = BoundingBox {
                min_e: 677_395.0,
                min_n: 6_811_395.0,
                max_e: 677_605.0,
                max_n: 6_811_605.0,
            };
            cached_tiles(dir, &needs)
                .into_iter()
                .map(|t| t.record.tile)
                .collect()
        };
        assert!(chosen().is_empty());
        for (name, best) in [
            // Another tile, and a part of this one that the area does not need.
            ("0690-6812_2025-01-21", None),
            ("0677-6812_2023-05-01_0-0-2-2", None),
            (
                "0677-6812_2023-05-01_3-3-4-4",
                Some("0677-6812_2023-05-01_3-3-4-4"),
            ),
            (
                "0677-6812_2023-05-01_3-3-5-5",
                Some("0677-6812_2023-05-01_3-3-5-5"),
            ),
            (
                "0677-6812_2023-05-01_3-3-7-7",
                Some("0677-6812_2023-05-01_3-3-7-7"),
            ),
            // Any file of a newer edition goes before.
            (
                "0677-6812_2025-01-21_3-3-4-4",
                Some("0677-6812_2025-01-21_3-3-4-4"),
            ),
        ] {
            std::fs::write(file_of(dir, name), b"kept").unwrap();
            assert_eq!(chosen(), best.into_iter().collect::<Vec<_>>(), "{name}");
        }
    }

    #[test]
    fn what_another_run_left_at_a_part_name_does_not_stop_a_download() {
        let scratch = tempfile::tempdir().unwrap();
        let dir = scratch.path().join("ign/pointcloud/25831");
        std::fs::create_dir_all(dir.join(format!("{}.laz.part", NAME))).unwrap();
        let (result, notes) = fetch_with(&usual(), FetchMode::Online, scratch.path());
        assert_eq!(result.unwrap().len(), 1, "{notes:?}");
    }

    #[test]
    fn a_folder_at_the_place_of_a_tile_is_not_a_cached_tile() {
        let scratch = tempfile::tempdir().unwrap();
        let dir = scratch.path().join("ign/pointcloud/25831");
        std::fs::create_dir_all(dir.join(format!("{}.laz", NAME))).unwrap();
        let record = freemapper_adapter_api::pointcloud::PointCloudRecord {
            tile: NAME.to_string(),
            url: String::new(),
            published: None,
        };
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().to_path_buf());
        assert!(IgnClouds::new(Crs::Utm31).cached(&cache, &record).is_none());
    }

    #[test]
    fn a_tile_index_that_fails_once_is_asked_again() {
        struct Once<'a>(&'a MapFetcher, std::cell::Cell<bool>);
        impl Fetcher for Once<'_> {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                if self.1.replace(false) {
                    return Err(FetchError::Http {
                        url: url.to_string(),
                        message: "http status: 503".to_string(),
                    });
                }
                self.0.get(url)
            }
            fn get_range(
                &self,
                url: &str,
                range: freemapper_adapter_api::fetch::ByteRange,
            ) -> Result<Vec<u8>, FetchError> {
                self.0.get_range(url, range)
            }
            fn download_to(
                &self,
                url: &str,
                path: &std::path::Path,
                max_bytes: u64,
                progress: &mut dyn FnMut(Note),
            ) -> Result<(), FetchError> {
                self.0.download_to(url, path, max_bytes, progress)
            }
        }
        let scratch = tempfile::tempdir().unwrap();
        let inner = usual();
        let fetcher = Once(&inner, std::cell::Cell::new(true));
        let (result, notes) = fetch_with(&fetcher, FetchMode::Online, scratch.path());
        assert_eq!(result.unwrap().len(), 1, "{notes:?}");
    }
}
