// SPDX-License-Identifier: AGPL-3.0-or-later

//! The point clouds of the AHN for the vegetation of a map (ADR 0265). They lie on `basisdata.nl`
//! as Potree octrees (see [`crate::potree`]) in RD New; of each only the nodes under the map are
//! read, with byte ranges, and written as LAZ tiles of 1 km in UTM 31, the CRS of every Dutch map.

use std::collections::HashSet;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{
    ByteRange, FetchMode, Fetcher, get_range_with_retries, get_with_retries,
};
use freemapper_adapter_api::note::Arg;
use freemapper_adapter_api::pointcloud::{
    PointCloudBackend, PointCloudInfo, PointCloudRecord, PointCloudTile,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::cache_tiles;

use crate::potree::{self, Echo, Entry, Metadata, Window as Cloud};
use crate::rd::RdNew;

/// Where the octrees lie: one folder per cloud (`AHN5/pointclouds/metadata.json`, ...).
pub const BASE: &str = "https://basisdata.nl/hwh-ahn/AHN_POTREE";

/// The clouds, newest first: AHN5 (flown from 2020 on, so far in the west), then AHN4 (2014 to 2019)
/// in its northern and southern half. Each square of 100 m takes the first that was flown there.
const DATASETS: [&str; 3] = ["AHN5", "AHN4_N", "AHN4_S"];

/// A node whose cell is no wider than this holds the full density of the flight, the coarser ones
/// only a thinned sample that covers the whole country: where the area has none, the cloud has no
/// flight there.
const DETAIL_CELL_M: f64 = 200.0;

/// Classes of the AHN that are no returns of what grows there: 14 overhead cables, 26 civil
/// structures (bridges, viaducts, locks). The buildings (6) and the water (9) `derive` leaves
/// out for every provider; vegetation is not classified and lies in 1.
const LEFT_OUT: [u8; 2] = [14, 26];

/// MB read per km² of map: 271 MB for the 0.48 km² of the old town of Utrecht, where the nodes are
/// read with [`GAP`] of lost bytes between them (85 MB are the nodes themselves; open land has
/// fewer). Of this, about 40 MB per km² stay in the cache as LAZ.
const MB_PER_KM2: f64 = 560.0;

/// Nodes of one octree whose bytes lie closer than this in `octree.bin` are read with one
/// request: at 10 MB/s a gap of 256 KB costs a quarter of the 0.1 s that a request costs.
const GAP: u64 = 256 << 10;

/// The most bytes one request reads.
const MAX_READ: u64 = 16 << 20;

/// The most bytes of nodes a map may read: no map comes near it, a box gone wrong would.
const MAX_BYTES: u64 = 3 << 30;

/// How the name of a file starts. One file holds the returns of every cloud its tile needs; the
/// files of a single cloud (`ahn5-…`) of an earlier build may lack a part and are not read.
const FILES: &str = "ahn";

/// The side of a tile in metres, and the parts a side is cut into for the window that is read.
const TILE_M: f64 = 1000.0;
const PARTS: u32 = 10;

/// Metres read beyond the area.
const MARGIN_M: f64 = 10.0;

/// The point clouds of the AHN.
pub struct AhnClouds {
    info: PointCloudInfo,
}

impl AhnClouds {
    pub fn new() -> Self {
        Self {
            info: PointCloudInfo {
                id: AdapterId::built_in(crate::rasters::PROVIDER),
                cache_dir: "ahn".to_string(),
                source: "ahn-als".to_string(),
                epsg: Crs::Utm31.epsg(),
                grid_km: 1,
                left_out: LEFT_OUT.to_vec(),
            },
        }
    }

    fn dir(&self, cache: &CacheDir) -> PathBuf {
        cache
            .provider_dir(&self.info.cache_dir)
            .join("pointcloud")
            .join(Crs::Utm31.epsg().to_string())
    }
}

impl Default for AhnClouds {
    fn default() -> Self {
        Self::new()
    }
}

/// A tile by the kilometres of its south-west corner in UTM 31.
type Cell = (u32, u32);

/// A part of a tile (100 m) by its south-west corner in UTM 31, counted in parts.
type Square = (u32, u32);

fn square_of(at: &ProjectedPoint) -> Square {
    let index = |m: f64| (m * f64::from(PARTS) / TILE_M).floor() as u32;
    (index(at.easting), index(at.northing))
}

/// The part of a tile that is read, in [`PARTS`] of its side from its south-west corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Parts {
    west: u32,
    south: u32,
    east: u32,
    north: u32,
}

impl Parts {
    /// The parts of `cell` that `area` needs, the margin included; `None` where it needs none.
    fn of(cell: Cell, area: &BoundingBox) -> Option<Self> {
        let part = TILE_M / f64::from(PARTS);
        let origin = (f64::from(cell.0) * TILE_M, f64::from(cell.1) * TILE_M);
        let low = |m: f64, o: f64| {
            ((m - MARGIN_M - o) / part)
                .floor()
                .clamp(0.0, f64::from(PARTS))
        };
        let high = |m: f64, o: f64| {
            ((m + MARGIN_M - o) / part)
                .ceil()
                .clamp(0.0, f64::from(PARTS))
        };
        let this = Self {
            west: low(area.min_e, origin.0) as u32,
            south: low(area.min_n, origin.1) as u32,
            east: high(area.max_e, origin.0) as u32,
            north: high(area.max_n, origin.1) as u32,
        };
        (this.east > this.west && this.north > this.south).then_some(this)
    }

    fn contains(&self, other: &Self) -> bool {
        self.west <= other.west
            && self.south <= other.south
            && self.east >= other.east
            && self.north >= other.north
    }

    fn share(&self) -> f64 {
        f64::from((self.east - self.west) * (self.north - self.south)) / f64::from(PARTS * PARTS)
    }

    fn bounds(&self, cell: Cell) -> BoundingBox {
        let part = TILE_M / f64::from(PARTS);
        let at = |c: u32, p: u32| f64::from(c) * TILE_M + f64::from(p) * part;
        BoundingBox {
            min_e: at(cell.0, self.west),
            min_n: at(cell.1, self.south),
            max_e: at(cell.0, self.east),
            max_n: at(cell.1, self.north),
        }
    }

    fn name(&self, cell: Cell) -> String {
        format!(
            "{FILES}-{}-{}-w{}s{}e{}n{}",
            cell.0, cell.1, self.west, self.south, self.east, self.north
        )
    }

    /// The squares of `cell` in this part.
    fn squares(&self, cell: Cell) -> impl Iterator<Item = Square> + use<> {
        let (rows, corner) = (self.south..self.north, (cell.0 * PARTS, cell.1 * PARTS));
        (self.west..self.east)
            .flat_map(move |x| rows.clone().map(move |y| (corner.0 + x, corner.1 + y)))
    }
}

/// A converted tile in the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Held {
    name: String,
    cell: Cell,
    part: Parts,
}

/// Reads `ahn-640-5772-w0s3e10n7` back into its parts.
fn held(name: &str) -> Option<Held> {
    let mut fields = name.splitn(4, '-');
    if fields.next()? != FILES {
        return None;
    }
    let cell = (fields.next()?.parse().ok()?, fields.next()?.parse().ok()?);
    let window = fields.next()?;
    let number = |from: char, to: Option<char>| -> Option<u32> {
        let rest = window.split_once(from)?.1;
        let digits = to.map_or(rest, |t| rest.split(t).next().unwrap_or(""));
        digits.parse().ok()
    };
    let part = Parts {
        west: number('w', Some('s'))?,
        south: number('s', Some('e'))?,
        east: number('e', Some('n'))?,
        north: number('n', None)?,
    };
    (part.west < part.east && part.south < part.north && part.east <= PARTS && part.north <= PARTS)
        .then(|| Held {
            name: name.to_string(),
            cell,
            part,
        })
}

/// Only the canonical spelling passes: the name is built again from its parts
/// and must equal the input, so no `/`, `..` or stray text can reach a path.
fn is_name(name: &str) -> bool {
    name.len() <= 64 && held(name).is_some_and(|h| h.part.name(h.cell) == name)
}

fn files(dir: &Path) -> Vec<Held> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    read.flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            held(name.strip_suffix(".laz")?)
        })
        .collect()
}

fn file_of(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.laz"))
}

/// The tiles that a map needs, of each cell the part that `area` meets.
fn cells_under(area: &BoundingBox) -> Vec<(Cell, Parts)> {
    let first = |m: f64| ((m - MARGIN_M) / TILE_M).floor().max(0.0) as u32;
    let last = |m: f64| ((m + MARGIN_M) / TILE_M).floor().max(0.0) as u32;
    let mut cells = Vec::new();
    for east in first(area.min_e)..=last(area.max_e) {
        for north in first(area.min_n)..=last(area.max_n) {
            if let Some(part) = Parts::of((east, north), area) {
                cells.push(((east, north), part));
            }
        }
    }
    cells
}

/// The box in RD New around the corners of `area` (in UTM 31).
fn in_rd(area: &BoundingBox) -> Option<Cloud> {
    let mut out = Cloud {
        min_x: f64::MAX,
        min_y: f64::MAX,
        max_x: f64::MIN,
        max_y: f64::MIN,
    };
    for (easting, northing) in [
        (area.min_e, area.min_n),
        (area.min_e, area.max_n),
        (area.max_e, area.min_n),
        (area.max_e, area.max_n),
    ] {
        let at = RdNew::from_project(Crs::Utm31, ProjectedPoint { easting, northing })?;
        out.min_x = out.min_x.min(at.easting);
        out.min_y = out.min_y.min(at.northing);
        out.max_x = out.max_x.max(at.easting);
        out.max_y = out.max_y.max(at.northing);
    }
    Some(out)
}

fn url(dataset: &str, file: &str) -> String {
    format!("{BASE}/{dataset}/pointclouds/{file}")
}

fn corrupt(url: &str, message: String) -> FetchError {
    FetchError::CorruptArchive {
        url: url.to_string(),
        message,
    }
}

/// An octree: the cloud, its metadata, the squares it fills and the nodes it has there.
struct Octree {
    dataset: &'static str,
    metadata: Metadata,
    nodes: Vec<Entry>,
    squares: HashSet<Square>,
}

/// The cloud `dataset` with its nodes under `window`; `None` when the server does not have it.
fn open(
    fetcher: &dyn Fetcher,
    dataset: &'static str,
    window: &Cloud,
) -> Result<Option<Octree>, FetchError> {
    let meta_url = url(dataset, "metadata.json");
    let metadata = match get_with_retries(fetcher, &meta_url, |bytes| {
        Metadata::parse(bytes).map_err(|m| corrupt(&meta_url, m))
    }) {
        Ok(metadata) => metadata,
        Err(FetchError::NotFound(_)) => return Ok(None),
        Err(e) => return Err(e),
    };
    let hierarchy = url(dataset, "hierarchy.bin");
    let first = get_range_with_retries(
        fetcher,
        &hierarchy,
        ByteRange::From {
            start: 0,
            len: metadata.first_chunk,
        },
    )?;
    let failed = std::cell::RefCell::new(None);
    let nodes = potree::nodes_in(&metadata, &first, window, &mut |start, len| {
        get_range_with_retries(fetcher, &hierarchy, ByteRange::From { start, len }).map_err(|e| {
            let message = e.to_string();
            *failed.borrow_mut() = Some(e);
            message
        })
    });
    match nodes {
        Ok(nodes) => Ok(Some(Octree {
            dataset,
            metadata,
            nodes,
            squares: HashSet::new(),
        })),
        Err(message) => Err(failed
            .into_inner()
            .unwrap_or_else(|| corrupt(&hierarchy, message))),
    }
}

/// The smallest box around all of `boxes`.
fn around<'a>(boxes: impl Iterator<Item = &'a Cloud>) -> Option<Cloud> {
    boxes.copied().reduce(|a, b| Cloud {
        min_x: a.min_x.min(b.min_x),
        min_y: a.min_y.min(b.min_y),
        max_x: a.max_x.max(b.max_x),
        max_y: a.max_y.max(b.max_y),
    })
}

/// Whether the cloud was flown over the middle of `square`, or (`touching`) over any of it.
fn flown(nodes: &[Entry], square: &Cloud, touching: bool) -> bool {
    let (x, y) = (
        f64::midpoint(square.min_x, square.max_x),
        f64::midpoint(square.min_y, square.max_y),
    );
    let seen = if touching {
        *square
    } else {
        Cloud {
            min_x: x,
            min_y: y,
            max_x: x,
            max_y: y,
        }
    };
    nodes
        .iter()
        .any(|node| node.side <= DETAIL_CELL_M && node.meets(&seen))
}

/// The clouds that fill the tiles `needed`: each square goes to the newest one that was flown over
/// its middle, else to the newest one that has anything there (a shore). A square of open water
/// goes to none. An older cloud is asked only where the newer ones leave a square open.
fn octrees(fetcher: &dyn Fetcher, needed: &[(Cell, Parts)]) -> Result<Vec<Octree>, FetchError> {
    let side = TILE_M / f64::from(PARTS);
    let mut open_squares: Vec<(Square, Cloud)> = needed
        .iter()
        .flat_map(|(cell, part)| part.squares(*cell))
        .filter_map(|square| {
            let (min_e, min_n) = (f64::from(square.0) * side, f64::from(square.1) * side);
            let bounds = BoundingBox {
                min_e,
                min_n,
                max_e: min_e + side,
                max_n: min_n + side,
            };
            Some((square, in_rd(&bounds)?))
        })
        .collect();
    let windows: std::collections::HashMap<Square, Cloud> = open_squares.iter().copied().collect();
    let mut found: Vec<Octree> = Vec::new();
    for dataset in DATASETS {
        let Some(window) = around(open_squares.iter().map(|(_, window)| window)) else {
            break;
        };
        let Some(mut octree) = open(fetcher, dataset, &window)? else {
            continue;
        };
        open_squares.retain(|(square, window)| {
            let taken = flown(&octree.nodes, window, false);
            if taken {
                octree.squares.insert(*square);
            }
            !taken
        });
        found.push(octree);
    }
    for (square, window) in open_squares {
        if let Some(octree) = found.iter_mut().find(|o| flown(&o.nodes, &window, true)) {
            octree.squares.insert(square);
        }
    }
    found.retain(|octree| !octree.squares.is_empty());
    for octree in &mut found {
        let squares = &octree.squares;
        octree
            .nodes
            .retain(|node| squares.iter().any(|square| node.meets(&windows[square])));
    }
    Ok(found)
}

/// One tile being written.
struct Sink {
    cell: Cell,
    bounds: BoundingBox,
    part: PathBuf,
    path: PathBuf,
    writer: las::Writer<BufWriter<File>>,
}

fn header(cell: Cell) -> Result<las::Header, String> {
    let transform = |offset| las::Transform {
        scale: 0.01,
        offset,
    };
    let mut builder = las::Builder::from((1, 2));
    builder.point_format = las::point::Format {
        is_compressed: true,
        ..las::point::Format::new(0).map_err(|e| e.to_string())?
    };
    builder.transforms = las::Vector {
        x: transform(f64::from(cell.0) * TILE_M - 100.0),
        y: transform(f64::from(cell.1) * TILE_M - 100.0),
        z: transform(0.0),
    };
    builder.into_header().map_err(|e| e.to_string())
}

impl Sink {
    fn create(dir: &Path, name: &str, cell: Cell, bounds: BoundingBox) -> Result<Self, FetchError> {
        std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
        let path = file_of(dir, name);
        let part = cache_tiles::part_name(&path);
        let file = File::create(&part).map_err(|e| FetchError::Io(part.clone(), e))?;
        let writer = las::Writer::new(
            BufWriter::new(file),
            header(cell).map_err(|m| corrupt(&path.display().to_string(), m))?,
        )
        .map_err(|e| corrupt(&path.display().to_string(), e.to_string()))?;
        Ok(Self {
            cell,
            bounds,
            part,
            path,
            writer,
        })
    }

    fn holds(&self, e: f64, n: f64) -> bool {
        (self.bounds.min_e..self.bounds.max_e).contains(&e)
            && (self.bounds.min_n..self.bounds.max_n).contains(&n)
    }

    fn write(&mut self, at: ProjectedPoint, echo: &Echo) -> Result<(), String> {
        let class = if echo.class <= 31 { echo.class } else { 1 };
        self.writer
            .write_point(las::Point {
                x: at.easting,
                y: at.northing,
                z: echo.z,
                return_number: echo.return_number.clamp(1, 5),
                number_of_returns: echo.number_of_returns.clamp(1, 5),
                classification: las::point::Classification::new(class)
                    .map_err(|e| e.to_string())?,
                ..las::Point::default()
            })
            .map_err(|e| e.to_string())
    }
}

/// The requests that read `nodes` (sorted by offset): start, end and the nodes each holds.
fn groups(nodes: &[Entry]) -> Vec<(u64, u64, std::ops::Range<usize>)> {
    let mut out: Vec<(u64, u64, std::ops::Range<usize>)> = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        let end = node.offset + node.size;
        match out.last_mut() {
            Some((from, to, members))
                if node.offset <= *to + GAP && end.max(*to) - *from <= MAX_READ =>
            {
                *to = (*to).max(end);
                members.end = i + 1;
            }
            _ => out.push((node.offset, end, i..i + 1)),
        }
    }
    out
}

impl AhnClouds {
    /// Writes the tiles `needed` and returns their names, then the cells no cloud covers.
    fn make(
        &self,
        env: &mut AdapterEnv<'_>,
        dir: &Path,
        needed: &[(Cell, Parts)],
    ) -> Result<(Vec<String>, Vec<Cell>), FetchError> {
        let octrees = octrees(env.fetcher, needed)?;
        let total: u64 = octrees.iter().flat_map(|o| &o.nodes).map(|n| n.size).sum();
        if total > MAX_BYTES {
            return Err(corrupt(
                BASE,
                format!("the nodes under the map are {} MB", total >> 20),
            ));
        }
        // A tile without a return is not stored: it would pass for a complete one.
        let (covered, bare): (Vec<_>, Vec<_>) = needed.iter().partition(|(cell, part)| {
            part.squares(*cell)
                .any(|square| octrees.iter().any(|o| o.squares.contains(&square)))
        });
        let mut sinks = Vec::new();
        for (cell, part) in &covered {
            sinks.push(Sink::create(
                dir,
                &part.name(*cell),
                *cell,
                part.bounds(*cell),
            )?);
        }
        let result = octrees.iter().try_for_each(|octree| {
            (env.progress)(freemapper_adapter_api::note!(
                "progress-downloading",
                url = &url(octree.dataset, "octree.bin")
            ));
            (env.progress)(freemapper_adapter_api::note!(
                "progress-model-read",
                model = freemapper_adapter_api::note::model(&format!(
                    "AHN point cloud {} ({} nodes, {} MB, to UTM)",
                    octree.dataset,
                    octree.nodes.len(),
                    octree.nodes.iter().map(|n| n.size).sum::<u64>() >> 20
                ))
            ));
            self.read_nodes(env.fetcher, octree, &mut sinks)
        });
        let result = result.and_then(|()| {
            for sink in &mut sinks {
                sink.writer
                    .close()
                    .map_err(|e| corrupt(&sink.path.display().to_string(), e.to_string()))?;
                std::fs::rename(&sink.part, &sink.path)
                    .map_err(|e| FetchError::Io(sink.path.clone(), e))?;
            }
            Ok(())
        });
        if result.is_err() {
            for sink in &sinks {
                // A writer dropped half way finishes its chunk once more, which the compressor
                // cannot do after an error; the part file is deleted anyway.
                let _ = std::fs::remove_file(&sink.part);
            }
            std::mem::forget(sinks);
        }
        result?;
        Ok((
            covered
                .iter()
                .map(|(cell, part)| part.name(*cell))
                .collect(),
            bare.iter().map(|(cell, _)| *cell).collect(),
        ))
    }

    fn read_nodes(
        &self,
        fetcher: &dyn Fetcher,
        octree: &Octree,
        sinks: &mut [Sink],
    ) -> Result<(), FetchError> {
        let octree_url = url(octree.dataset, "octree.bin");
        let groups = groups(&octree.nodes);
        let ranges: Vec<_> = groups
            .iter()
            .map(|(from, to, _)| ByteRange::From {
                start: *from,
                len: to - from,
            })
            .collect();
        fetcher.get_ranges(&octree_url, &ranges, &mut |i, block| {
            let (from, _, members) = &groups[i];
            for node in &octree.nodes[members.clone()] {
                let start = (node.offset - from) as usize;
                let bytes = block
                    .get(start..start + node.size as usize)
                    .ok_or_else(|| {
                        corrupt(&octree_url, "a node lies outside its block".to_string())
                    })?;
                let echoes = potree::decode_node(bytes, node.points, &octree.metadata)
                    .map_err(|m| corrupt(&octree_url, m))?;
                for echo in echoes {
                    let at = RdNew {
                        easting: echo.x,
                        northing: echo.y,
                    }
                    .to_project(Crs::Utm31);
                    if !octree.squares.contains(&square_of(&at)) {
                        continue;
                    }
                    if let Some(sink) = sinks.iter_mut().find(|s| s.holds(at.easting, at.northing))
                    {
                        sink.write(at, &echo).map_err(|m| {
                            corrupt(&octree_url, format!("{m} (tile {:?})", sink.cell))
                        })?;
                    }
                }
            }
            Ok(())
        })
    }
}

/// The converted tiles of `dir` that `needed` meets: of each cell the file that holds what the
/// map needs.
fn cached_tiles(dir: &Path, needed: &[(Cell, Parts)]) -> Vec<PointCloudTile> {
    let mut all = files(dir);
    all.sort_by(|a, b| a.name.cmp(&b.name));
    let mut tiles = Vec::new();
    for (cell, part) in needed {
        let hit = all
            .iter()
            .find(|f| f.cell == *cell && f.part.contains(part))
            .or_else(|| {
                // Else the file that holds the most of it.
                all.iter()
                    .filter(|f| f.cell == *cell)
                    .max_by(|a, b| a.part.share().total_cmp(&b.part.share()))
            });
        if let Some(f) = hit {
            tiles.push(tile_of(dir, &f.name));
        }
    }
    tiles
}

fn tile_of(dir: &Path, name: &str) -> PointCloudTile {
    PointCloudTile {
        path: file_of(dir, name),
        record: PointCloudRecord {
            tile: name.to_string(),
            url: BASE.to_string(),
            published: None,
        },
    }
}

impl PointCloudBackend for AhnClouds {
    fn info(&self) -> &PointCloudInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        bbox: &BoundingBox,
    ) -> Result<Vec<PointCloudTile>, AdapterError> {
        let dir = self.dir(env.cache);
        let needed = cells_under(bbox);
        if env.mode == FetchMode::Offline {
            return Ok(cached_tiles(&dir, &needed));
        }
        // A file that holds more of the tile than the map needs serves it as well.
        let (kept, missing): (Vec<_>, Vec<_>) = needed.iter().copied().partition(|(cell, part)| {
            files(&dir)
                .iter()
                .any(|f| f.cell == *cell && f.part.contains(part))
        });
        let mut tiles = cached_tiles(&dir, &kept);
        for tile in &tiles {
            (env.progress)(freemapper_adapter_api::note!(
                "progress-point-cloud-cached",
                tile = &tile.record.tile
            ));
        }
        if !missing.is_empty() {
            match self.make(env, &dir, &missing) {
                Ok((names, bare)) => {
                    tiles.extend(names.iter().map(|name| tile_of(&dir, name)));
                    if !bare.is_empty() {
                        let bare: Vec<_> = bare.iter().map(|(e, n)| format!("{e}-{n}")).collect();
                        (env.progress)(freemapper_adapter_api::note!(
                            "warning-point-cloud-unavailable-skipped",
                            tile = format!("AHN {}", bare.join(", ")),
                            reason = Arg::Text("no AHN point cloud has returns there".to_string())
                        ));
                    }
                }
                Err(FetchError::Cancelled) => return Err(FetchError::Cancelled.into()),
                // The vegetation is only a candidate: a cloud that fails is left out.
                Err(e) => (env.progress)(freemapper_adapter_api::note!(
                    "warning-point-cloud-unavailable-skipped",
                    tile = "AHN",
                    reason = Arg::error(e)
                )),
            }
        }
        tiles.sort_by(|a, b| a.record.tile.cmp(&b.record.tile));
        Ok(tiles)
    }

    fn cached(&self, cache: &CacheDir, record: &PointCloudRecord) -> Option<PathBuf> {
        is_name(&record.tile)
            .then(|| file_of(&self.dir(cache), &record.tile))
            .and_then(|path| cache_tiles::cached_tile(&path))
    }

    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let kept = files(&self.dir(env.cache));
        cells_under(&area.map_bbox)
            .into_iter()
            .map(|(cell, part)| EstimateItem {
                what: "AHN point cloud (1 km tile)".to_string(),
                megabytes: MB_PER_KM2 * part.share(),
                cached: kept
                    .iter()
                    .any(|f| f.cell == cell && f.part.contains(&part)),
                part: Part::PointCloud,
                store: Store::Cache,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;

    use super::*;

    const METADATA: &[u8] = include_bytes!("../tests/fixtures/ahn5-metadata.json");
    const NODE: &[u8] = include_bytes!("../tests/fixtures/ahn5-node-r0460446404463.br");

    /// Bytes in front of the node in `octree.bin`, so that no offset is 0.
    const LEAD: u64 = 1000;

    /// The path from the root of the octree to the leaf of the fixture.
    const PATH: [u8; 13] = [0, 4, 6, 0, 4, 4, 6, 4, 0, 4, 4, 6, 3];

    fn entry(kind: u8, mask: u8, points: u32, offset: u64, size: u64) -> Vec<u8> {
        let mut bytes = vec![kind, mask];
        bytes.extend(points.to_le_bytes());
        bytes.extend(offset.to_le_bytes());
        bytes.extend(size.to_le_bytes());
        bytes
    }

    /// `hierarchy.bin` of a chain of nodes down to the leaf, padded to the first chunk.
    fn hierarchy(deep: bool) -> Vec<u8> {
        let mut bytes = Vec::new();
        if deep {
            for digit in PATH {
                bytes.extend(entry(0, 1 << digit, 0, 0, 0));
            }
            bytes.extend(entry(1, 0, 4354, LEAD, NODE.len() as u64));
        } else {
            bytes.extend(entry(1, 0, 10, LEAD, NODE.len() as u64));
        }
        bytes.resize(4268, 0);
        bytes
    }

    /// A cloud that holds the leaf (`deep`) or only the coarse root.
    fn serve(fetcher: &MapFetcher, dataset: &str, deep: bool) {
        fetcher.insert(&url(dataset, "metadata.json"), METADATA.to_vec());
        fetcher.insert(&url(dataset, "hierarchy.bin"), hierarchy(deep));
        let mut octree = vec![7; LEAD as usize];
        octree.extend_from_slice(NODE);
        fetcher.insert(&url(dataset, "octree.bin"), octree);
    }

    /// 100 m around the leaf, which lies at 645 240 / 5 773 170 in UTM 31.
    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 645_190.0,
            min_n: 5_773_120.0,
            max_e: 645_290.0,
            max_n: 5_773_220.0,
        }
    }

    struct Run {
        tiles: Vec<PointCloudTile>,
        notes: Vec<String>,
    }

    fn fetch(fetcher: &MapFetcher, cache: &CacheDir, mode: FetchMode) -> Run {
        fetch_at(fetcher, cache, mode, &area())
    }

    fn fetch_at(
        fetcher: &MapFetcher,
        cache: &CacheDir,
        mode: FetchMode,
        area: &BoundingBox,
    ) -> Run {
        let regions = Registry::default();
        let mut notes = Vec::new();
        let mut progress = |n: Note| notes.push(n.id().to_string());
        let mut env = AdapterEnv {
            fetcher,
            regions: &regions,
            cache,
            mode,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let tiles = AhnClouds::new().fetch(&mut env, area).unwrap();
        Run { tiles, notes }
    }

    fn read(path: &Path) -> Vec<las::Point> {
        let mut reader = las::Reader::from_path(path).unwrap();
        let mut data = las::PointDataBuilder::new()
            .for_header(reader.header())
            .build();
        let mut points = Vec::new();
        while reader.fill_points(100_000, &mut data).unwrap() > 0 {
            points.extend(data.points().map(Result::unwrap));
        }
        points
    }

    fn scratch() -> (tempfile::TempDir, CacheDir) {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        (dir, cache)
    }

    #[test]
    fn the_nodes_under_a_map_become_a_tile_of_utm_31_with_their_classes_and_echoes() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        let run = fetch(&fetcher, &cache, FetchMode::Online);
        assert_eq!(run.tiles.len(), 1, "{:?}", run.notes);
        let tile = &run.tiles[0];
        assert_eq!(tile.record.tile, "ahn-645-5773-w1s1e3n3");
        assert_eq!(tile.record.url, BASE);
        assert_eq!(tile.record.published, None);
        let points = read(&tile.path);
        // Every return of the leaf lies in the 100 m, so every one is written.
        assert_eq!(points.len(), 4354);
        let class = |c: u8| {
            points
                .iter()
                .filter(|p| u8::from(p.classification) == c)
                .count()
        };
        assert_eq!((class(1), class(2), class(6)), (269, 1069, 3016));
        assert_eq!(
            points.iter().filter(|p| p.number_of_returns == 1).count(),
            3988
        );
        assert_eq!(points.iter().filter(|p| p.return_number == 2).count(), 232);
        // The first return of the node at RD 136 681.941 / 455 782.331 lies where the way from RD
        // to UTM 31 puts it, to the centimetre of the file.
        let at = RdNew {
            easting: 136_681.941,
            northing: 455_782.331,
        }
        .to_project(Crs::Utm31);
        assert!(
            points
                .iter()
                .any(|p| (p.x - at.easting).abs() < 0.011 && (p.y - at.northing).abs() < 0.011),
            "{at:?}"
        );
        assert!(points.iter().all(|p| (-1.0..60.0).contains(&p.z)));
        let area = area();
        assert!(points.iter().all(|p| {
            (area.min_e - MARGIN_M..=area.max_e + MARGIN_M).contains(&p.x)
                && (area.min_n - MARGIN_M..=area.max_n + MARGIN_M).contains(&p.y)
        }));
        assert!(run.notes.iter().any(|n| n == "progress-model-read"));
        // No part file stays behind.
        let left: Vec<_> = std::fs::read_dir(tile.path.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["ahn-645-5773-w1s1e3n3.laz"]);
    }

    #[test]
    fn a_tile_that_is_in_the_cache_is_not_downloaded_again_and_offline_finds_it() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        let first = fetch(&fetcher, &cache, FetchMode::Online);
        // A fetcher that knows nothing: any request would fail the map.
        let silent = MapFetcher::default();
        let again = fetch(&silent, &cache, FetchMode::Online);
        assert_eq!(again.tiles, first.tiles);
        assert!(
            again
                .notes
                .iter()
                .any(|n| n == "progress-point-cloud-cached")
        );
        let offline = fetch(&silent, &cache, FetchMode::Offline);
        assert_eq!(offline.tiles, first.tiles);
        let backend = AhnClouds::new();
        assert_eq!(
            backend.cached(&cache, &first.tiles[0].record),
            Some(first.tiles[0].path.clone())
        );
        // A name that leaves the folder is no tile.
        let mut record = first.tiles[0].record.clone();
        record.tile = "../x".to_string();
        assert_eq!(backend.cached(&cache, &record), None);
    }

    #[test]
    fn where_ahn5_has_not_been_flown_the_map_takes_ahn4() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        // AHN5 has only the coarse sample there, AHN4 north the leaf.
        serve(&fetcher, "AHN5", false);
        serve(&fetcher, "AHN4_N", true);
        let run = fetch(&fetcher, &cache, FetchMode::Online);
        assert_eq!(run.tiles.len(), 1, "{:?}", run.notes);
        assert!(asked(&fetcher, "AHN4_N", "octree.bin"));
        assert!(!asked(&fetcher, "AHN5", "octree.bin"));
        assert_eq!(read(&run.tiles[0].path).len(), 4354);
    }

    /// As [`serve`] with the leaf, but the whole cloud lies `east` metres further east.
    fn serve_shifted(fetcher: &MapFetcher, dataset: &str, east: u32) {
        serve(fetcher, dataset, true);
        let metadata = String::from_utf8(METADATA.to_vec())
            .unwrap()
            .replace("[56501.035", &format!("[{}.035", 56_501 + east))
            .replace("[240696.54", &format!("[{}.54", 240_696 + east));
        fetcher.insert(&url(dataset, "metadata.json"), metadata.into_bytes());
    }

    fn asked(fetcher: &MapFetcher, dataset: &str, file: &str) -> bool {
        fetcher.log.borrow().contains(&url(dataset, file))
    }

    #[test]
    fn a_map_across_two_flights_has_the_returns_of_both() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        // AHN5 was flown 400 m east of the leaf, AHN4 over the leaf itself.
        serve_shifted(&fetcher, "AHN5", 400);
        serve(&fetcher, "AHN4_N", true);
        let wide = BoundingBox {
            max_e: 645_690.0,
            ..area()
        };
        let run = fetch_at(&fetcher, &cache, FetchMode::Online, &wide);
        assert_eq!(run.tiles.len(), 1, "{:?}", run.notes);
        let points = read(&run.tiles[0].path);
        let east = points.iter().filter(|p| p.x > 645_440.0).count();
        assert_eq!((points.len() - east, east), (4354, 4354));
    }

    #[test]
    fn where_two_flights_lie_over_each_other_only_the_newer_counts() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        serve(&fetcher, "AHN4_N", true);
        let run = fetch(&fetcher, &cache, FetchMode::Online);
        assert_eq!(read(&run.tiles[0].path).len(), 4354);
        assert!(!asked(&fetcher, "AHN4_N", "octree.bin"));
    }

    #[test]
    fn a_tile_no_flight_covers_is_named_and_not_stored() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        let wide = BoundingBox {
            max_e: 646_300.0,
            ..area()
        };
        let run = fetch_at(&fetcher, &cache, FetchMode::Online, &wide);
        assert_eq!(run.tiles.len(), 1, "{:?}", run.notes);
        assert!(run.tiles[0].record.tile.contains("-645-5773-"));
        assert!(
            run.notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped"),
            "{:?}",
            run.notes
        );
        let stored = std::fs::read_dir(AhnClouds::new().dir(&cache)).unwrap();
        assert_eq!(stored.count(), 1);
    }

    /// Files of one flight, from before a map could hold two, may lack a side of the tile.
    #[test]
    fn a_file_of_a_single_flight_is_read_again() {
        let (_dir, cache) = scratch();
        let dir = AhnClouds::new().dir(&cache);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ahn5-645-5773-w1s1e3n3.laz"), b"half").unwrap();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        let run = fetch(&fetcher, &cache, FetchMode::Online);
        assert!(asked(&fetcher, "AHN5", "octree.bin"));
        assert_eq!(read(&run.tiles[0].path).len(), 4354);
        assert_ne!(run.tiles[0].record.tile, "ahn5-645-5773-w1s1e3n3");
    }

    #[test]
    fn a_map_that_no_cloud_covers_gets_a_warning_and_no_tile() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        for dataset in DATASETS {
            serve(&fetcher, dataset, false);
        }
        let run = fetch(&fetcher, &cache, FetchMode::Online);
        assert!(run.tiles.is_empty());
        assert!(
            run.notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped")
        );
        // Nothing at all served: the same.
        let (_dir, cache) = scratch();
        let run = fetch(&MapFetcher::default(), &cache, FetchMode::Online);
        assert!(run.tiles.is_empty());
    }

    #[test]
    fn a_node_that_does_not_unpack_leaves_no_tile_and_no_part_file() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        let mut broken = NODE.to_vec();
        broken[3000] ^= 0xff;
        broken[3001] ^= 0xff;
        broken.truncate(20_000);
        broken.resize(NODE.len(), 7);
        fetcher.insert(&url("AHN5", "octree.bin"), broken);
        let run = fetch(&fetcher, &cache, FetchMode::Online);
        assert!(run.tiles.is_empty());
        assert!(
            run.notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped")
        );
        let dir = AhnClouds::new().dir(&cache);
        let left: Vec<_> = std::fs::read_dir(&dir)
            .map(|d| d.flatten().collect())
            .unwrap_or_default();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn the_estimate_counts_the_kilometres_of_the_map_and_knows_what_is_cached() {
        let (_dir, cache) = scratch();
        let backend = AhnClouds::new();
        let area = EstimateArea {
            region_bbox: RegionBox::in_region_crs(area()),
            map_bbox: area(),
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
        };
        let env = EstimateEnv { cache: &cache };
        let items = backend.estimate(&area, &env);
        assert_eq!(items.len(), 1);
        // 120 m of the area and margin: 2 × 2 parts of 100 m.
        assert!(
            (items[0].megabytes - MB_PER_KM2 * 0.04).abs() < 1e-9,
            "{items:?}"
        );
        assert!(!items[0].cached);
        assert_eq!(items[0].part, Part::PointCloud);
        assert_eq!(items[0].store, Store::Cache);
        // Over two tiles: two items.
        let wide = BoundingBox {
            max_e: 646_100.0,
            ..area.map_bbox
        };
        let items = backend.estimate(
            &EstimateArea {
                map_bbox: wide,
                ..area
            },
            &env,
        );
        assert_eq!(items.len(), 2);
        // Held after a run.
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        fetch(&fetcher, &cache, FetchMode::Online);
        let items = backend.estimate(&area, &env);
        assert!(items[0].cached);
        // The file of one part of a tile does not hold a larger part of it, nor another tile.
        let items = backend.estimate(
            &EstimateArea {
                map_bbox: wide,
                ..area
            },
            &env,
        );
        assert_eq!(
            items.iter().map(|i| i.cached).collect::<Vec<_>>(),
            [false, false]
        );
    }

    #[test]
    fn the_names_of_tiles_read_back_and_the_parts_cover_the_margin() {
        let part = Parts::of((645, 5773), &area()).unwrap();
        assert_eq!(
            part,
            Parts {
                west: 1,
                south: 1,
                east: 3,
                north: 3
            }
        );
        assert_eq!(part.bounds((645, 5773)).min_e, 645_100.0);
        let name = part.name((645, 5773));
        let back = held(&name).unwrap();
        assert_eq!((back.cell, back.part), ((645, 5773), part));
        for bad in [
            "",
            "ahn",
            "ahn-1-2",
            "ahn5-645-5773-w1s1e3n3",
            "ahn-1-2-w0s0e0n0",
            "ahn-1-2-w0s0e11n3",
            "ahn-x-2-w0s0e1n1",
        ] {
            assert!(held(bad).is_none(), "{bad}");
        }
        assert!(is_name("ahn-645-5773-w1s1e3n3"));
        assert!(!is_name("ahn-645-5773-w1s1e3n3.laz"));
        // Text in front of the window, separators and signs are no tile names.
        for bad in [
            "ahn-1-2-../../x/w0s3e10n7",
            "ahn-1-2-x/w0s3e10n7",
            "ahn-+1-2-w0s3e10n7",
            "ahn-1-2-w0s3e10n7/..",
            "AHN-1-2-w0s3e10n7",
        ] {
            assert!(!is_name(bad), "{bad}");
        }
        // A cell the map does not reach needs nothing.
        assert!(Parts::of((646, 5773), &area()).is_none());
    }

    #[test]
    fn a_square_is_flown_by_its_middle_or_by_any_of_it() {
        let square = Cloud {
            min_x: 1000.0,
            min_y: 2000.0,
            max_x: 1100.0,
            max_y: 2100.0,
        };
        let at = |x: f64, y: f64, side: f64| {
            let root = Metadata::parse(METADATA).unwrap().root();
            [Entry {
                min: [x, y],
                side,
                ..root
            }]
        };
        // Middle and edge, each way to miss it, and a node of the coarse sample.
        for (node, middle, any) in [
            (at(1040.0, 2040.0, 20.0), true, true),
            (at(1000.0, 2000.0, 40.0), false, true),
            (at(1060.0, 2040.0, 20.0), false, true),
            (at(1040.0, 2060.0, 20.0), false, true),
            (at(1200.0, 2040.0, 20.0), false, false),
            (at(1000.0, 2000.0, DETAIL_CELL_M), true, true),
            (at(1000.0, 2000.0, DETAIL_CELL_M + 1.0), false, false),
        ] {
            assert_eq!(flown(&node, &square, false), middle, "{node:?}");
            assert_eq!(flown(&node, &square, true), any, "{node:?}");
        }
    }

    #[test]
    fn a_square_is_counted_from_its_south_west_corner() {
        let at = |easting, northing| square_of(&ProjectedPoint { easting, northing });
        assert_eq!(at(645_100.0, 5_773_199.9), (6451, 57_731));
        assert_eq!(at(645_099.9, 5_773_200.0), (6450, 57_732));
        let squares: Vec<_> = parts(1, 2, 3, 3).squares((645, 5773)).collect();
        assert_eq!(squares, [(6451, 57_732), (6452, 57_732)]);
    }

    fn node(offset: u64, size: u64) -> Entry {
        Entry {
            offset,
            size,
            points: 1,
            ..Metadata::parse(METADATA).unwrap().root()
        }
    }

    #[test]
    fn nodes_that_lie_close_together_are_read_with_one_request() {
        let nodes = [
            node(1_000, 100),
            node(1_150, 100),
            node(1_250 + GAP, 50),
            node(1_300 + 3 * GAP, 10),
            // Inside the one before: no gap, no growth.
            node(1_300 + 3 * GAP + 2, 4),
        ];
        let read = groups(&nodes);
        assert_eq!(
            read,
            [
                (1_000, 1_300 + GAP, 0..3),
                (1_300 + 3 * GAP, 1_310 + 3 * GAP, 3..5)
            ]
        );
        assert!(groups(&[]).is_empty());
        // A group never grows past the cap, however close the nodes lie.
        let long: Vec<_> = (0..40).map(|i| node(i * (1 << 20), 1 << 20)).collect();
        let read = groups(&long);
        assert!(read.len() >= 3);
        assert!(read.iter().all(|(from, to, _)| to - from <= MAX_READ));
        assert_eq!(read.iter().map(|(_, _, r)| r.len()).sum::<usize>(), 40);
    }

    #[test]
    fn a_pulse_with_more_than_five_echoes_is_written_as_the_fifth() {
        // LAS 1.2 knows five echoes per pulse; the AHN has up to seven.
        let (dir, _cache) = scratch();
        let bounds = BoundingBox {
            min_e: 645_000.0,
            min_n: 5_773_000.0,
            max_e: 646_000.0,
            max_n: 5_774_000.0,
        };
        let mut sink =
            Sink::create(dir.path(), "ahn-645-5773-w0s0e10n10", (645, 5773), bounds).unwrap();
        let echo = |return_number, number_of_returns| Echo {
            x: 0.0,
            y: 0.0,
            z: 4.0,
            class: 1,
            return_number,
            number_of_returns,
        };
        let at = ProjectedPoint {
            easting: 645_500.0,
            northing: 5_773_500.0,
        };
        for (number, of) in [(1, 1), (6, 7), (7, 7), (0, 0)] {
            sink.write(at, &echo(number, of)).unwrap();
        }
        sink.writer.close().unwrap();
        std::fs::rename(&sink.part, &sink.path).unwrap();
        let echoes: Vec<_> = read(&sink.path)
            .iter()
            .map(|p| (p.return_number, p.number_of_returns))
            .collect();
        assert_eq!(echoes, [(1, 1), (5, 5), (5, 5), (1, 1)]);
        assert!(read(&sink.path).iter().all(|p| (p.z - 4.0).abs() < 0.011));
    }

    #[test]
    fn the_box_of_a_map_is_found_again_in_rd_new() {
        assert!(cells_under(&area()).len() == 1);
        let rd = in_rd(&area()).unwrap();
        assert!((rd.min_x - 136_600.0).abs() < 200.0 && (rd.min_y - 455_700.0).abs() < 200.0);
    }

    fn parts(west: u32, south: u32, east: u32, north: u32) -> Parts {
        Parts {
            west,
            south,
            east,
            north,
        }
    }

    fn square(min_e: f64, max_e: f64, min_n: f64, max_n: f64) -> BoundingBox {
        BoundingBox {
            min_e,
            min_n,
            max_e,
            max_n,
        }
    }

    #[test]
    fn the_parts_of_a_tile_reach_the_margin_and_a_map_beside_it_needs_none() {
        let cell = (645, 5773);
        // 10 m of margin each way, rounded out to parts of 100 m.
        assert_eq!(
            Parts::of(
                cell,
                &square(645_190.0, 645_295.0, 5_773_120.0, 5_773_220.0)
            ),
            Some(parts(1, 1, 4, 3))
        );
        assert_eq!(
            Parts::of(
                cell,
                &square(645_190.0, 645_290.0, 5_773_120.0, 5_773_295.0)
            ),
            Some(parts(1, 1, 3, 4))
        );
        // Wholly west, wholly south, wholly east and wholly north of the tile.
        for beside in [
            square(640_000.0, 640_100.0, 5_773_100.0, 5_773_200.0),
            square(645_100.0, 645_200.0, 5_770_000.0, 5_770_100.0),
            square(650_000.0, 650_100.0, 5_773_100.0, 5_773_200.0),
            square(645_100.0, 645_200.0, 5_780_000.0, 5_780_100.0),
        ] {
            assert_eq!(Parts::of(cell, &beside), None, "{beside:?}");
        }
    }

    #[test]
    fn a_part_holds_another_only_when_it_reaches_beyond_it_on_every_side() {
        let held = parts(2, 2, 8, 8);
        assert!(held.contains(&held));
        assert!(held.contains(&parts(3, 3, 7, 7)));
        // Each side alone falls short.
        for short in [
            parts(1, 3, 7, 7),
            parts(3, 1, 7, 7),
            parts(3, 3, 9, 7),
            parts(3, 3, 7, 9),
        ] {
            assert!(!held.contains(&short), "{short:?}");
        }
        assert!(!held.contains(&parts(0, 0, 10, 10)));
        assert!((parts(0, 0, 5, 2).share() - 0.1).abs() < 1e-12);
        assert!((parts(0, 0, 10, 10).share() - 1.0).abs() < 1e-12);
        assert!((parts(3, 4, 7, 9).share() - 0.2).abs() < 1e-12);
    }

    #[test]
    fn a_name_needs_a_part_with_an_inside() {
        for bad in [
            "ahn-645-5773-w3s0e3n5",
            "ahn-645-5773-w0s3e5n3",
            "ahn-645-5773-w0s0e11n5",
            "ahn-645-5773-w0s0e5n11",
        ] {
            assert!(held(bad).is_none(), "{bad}");
        }
        assert!(held("ahn-645-5773-w0s0e1n1").is_some());
        assert!(held("ahn-645-5773-w9s9e10n10").is_some());
    }

    #[test]
    fn the_tiles_of_a_map_include_a_neighbour_that_only_its_margin_reaches() {
        let cells = |area: BoundingBox| -> Vec<Cell> {
            cells_under(&area).into_iter().map(|(c, _)| c).collect()
        };
        // 5 m from the tile 645 to the east: its margin of 10 m reaches over the edge.
        assert_eq!(
            cells(square(646_005.0, 646_100.0, 5_773_100.0, 5_773_200.0)),
            [(645, 5773), (646, 5773)]
        );
        // And from the other side.
        assert_eq!(
            cells(square(644_900.0, 644_995.0, 5_773_100.0, 5_773_200.0)),
            [(644, 5773), (645, 5773)]
        );
        assert_eq!(
            cells(square(645_100.0, 645_200.0, 5_773_100.0, 5_773_200.0)),
            [(645, 5773)]
        );
        assert_eq!(
            cells(square(645_100.0, 645_200.0, 5_773_905.0, 5_774_100.0)),
            [(645, 5773), (645, 5774)]
        );
    }

    #[test]
    fn the_window_in_rd_new_reaches_every_corner() {
        let area = square(645_100.0, 645_700.0, 5_773_100.0, 5_773_500.0);
        let window = in_rd(&area).unwrap();
        let corners: Vec<RdNew> = [
            (area.min_e, area.min_n),
            (area.min_e, area.max_n),
            (area.max_e, area.min_n),
            (area.max_e, area.max_n),
        ]
        .into_iter()
        .map(|(easting, northing)| {
            RdNew::from_project(Crs::Utm31, ProjectedPoint { easting, northing }).unwrap()
        })
        .collect();
        let low = |f: fn(&RdNew) -> f64| corners.iter().map(f).fold(f64::MAX, f64::min);
        let high = |f: fn(&RdNew) -> f64| corners.iter().map(f).fold(f64::MIN, f64::max);
        assert!((window.min_x - low(|c| c.easting)).abs() < 1e-9);
        assert!((window.min_y - low(|c| c.northing)).abs() < 1e-9);
        assert!((window.max_x - high(|c| c.easting)).abs() < 1e-9);
        assert!((window.max_y - high(|c| c.northing)).abs() < 1e-9);
    }

    #[test]
    fn a_tile_is_laz_in_centimetres_from_100_m_before_its_corner() {
        let header = header((645, 5773)).unwrap();
        assert!(header.point_format().is_compressed);
        let transforms = header.transforms();
        assert_eq!(transforms.x.offset, 644_900.0);
        assert_eq!(transforms.y.offset, 5_772_900.0);
        assert_eq!(transforms.z.offset, 0.0);
        assert_eq!(transforms.x.scale, 0.01);
    }

    #[test]
    fn a_tile_takes_the_points_inside_its_box_and_not_those_on_the_upper_edge() {
        let (dir, _cache) = scratch();
        let sink = Sink::create(
            dir.path(),
            "ahn-645-5773-w0s0e10n10",
            (645, 5773),
            square(645_100.0, 645_200.0, 5_773_100.0, 5_773_200.0),
        )
        .unwrap();
        assert!(sink.holds(645_150.0, 5_773_150.0));
        assert!(sink.holds(645_100.0, 5_773_100.0));
        for (e, n) in [
            (645_250.0, 5_773_150.0),
            (645_050.0, 5_773_150.0),
            (645_150.0, 5_773_250.0),
            (645_150.0, 5_773_050.0),
            (645_200.0, 5_773_150.0),
            (645_150.0, 5_773_200.0),
        ] {
            assert!(!sink.holds(e, n), "{e} {n}");
        }
    }

    #[test]
    fn a_read_ends_at_the_cap_however_close_the_nodes_lie() {
        // 40 nodes of 1 MB, one after the other: 16 MB at most in one request.
        let long: Vec<_> = (0..40).map(|i| node(i * (1 << 20), 1 << 20)).collect();
        assert_eq!(
            groups(&long),
            [
                (0, 16 << 20, 0..16),
                (16 << 20, 32 << 20, 16..32),
                (32 << 20, 40 << 20, 32..40)
            ]
        );
    }

    fn files_named(names: &[&str]) -> (tempfile::TempDir, Vec<PointCloudTile>, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        for name in names {
            std::fs::write(dir.path().join(format!("{name}.laz")), b"").unwrap();
        }
        let path = dir.path().to_path_buf();
        (dir, Vec::new(), path)
    }

    fn names(tiles: &[PointCloudTile]) -> Vec<&str> {
        tiles.iter().map(|t| t.record.tile.as_str()).collect()
    }

    #[test]
    fn a_cached_tile_is_of_the_cell_and_holds_the_part_the_map_needs() {
        let (_guard, _, dir) = files_named(&[
            "ahn-644-5773-w0s0e10n10",
            "ahn-645-5773-w0s0e10n10",
            "ahn4_n-645-5773-w0s0e10n10",
            "ahn5-645-5773-w0s0e10n10",
        ]);
        let needed = [((645, 5773), parts(2, 2, 5, 5))];
        assert_eq!(
            names(&cached_tiles(&dir, &needed)),
            ["ahn-645-5773-w0s0e10n10"]
        );
    }

    #[test]
    fn where_no_file_holds_the_part_the_one_with_most_of_it_is_taken() {
        let (_guard, _, dir) = files_named(&[
            "ahn-644-5773-w0s0e10n10",
            "ahn-645-5773-w0s0e3n3",
            "ahn-645-5773-w5s5e10n10",
        ]);
        let needed = [((645, 5773), parts(0, 0, 10, 10))];
        assert_eq!(
            names(&cached_tiles(&dir, &needed)),
            ["ahn-645-5773-w5s5e10n10"]
        );
        // A cell without any file gets none.
        assert!(cached_tiles(&dir, &[((700, 5773), parts(0, 0, 10, 10))]).is_empty());
    }

    #[test]
    fn a_larger_part_of_a_tile_is_downloaded_even_when_a_smaller_one_is_cached() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        fetch(&fetcher, &cache, FetchMode::Online);
        // The same tile, a part that the cached file does not hold, and a fetcher that has no cloud.
        let silent = MapFetcher::default();
        let wide = square(645_100.0, 645_500.0, 5_773_100.0, 5_773_500.0);
        let run = fetch_at(&silent, &cache, FetchMode::Online, &wide);
        assert!(run.tiles.is_empty(), "{:?}", run.tiles);
        assert!(
            run.notes
                .iter()
                .any(|n| n == "warning-point-cloud-unavailable-skipped")
        );
    }

    #[test]
    fn nodes_are_read_from_where_they_lie_in_the_file() {
        // The fixture puts the leaf after 1000 bytes: the offsets in a block are relative to it.
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        let run = fetch(&fetcher, &cache, FetchMode::Online);
        assert_eq!(run.tiles.len(), 1, "{:?}", run.notes);
        assert_eq!(read(&run.tiles[0].path).len(), 4354);
    }

    #[test]
    fn a_folder_or_a_leftover_at_a_name_does_not_pass_for_a_tile_or_stop_one() {
        let (_dir, cache) = scratch();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "AHN5", true);
        let first = fetch(&fetcher, &cache, FetchMode::Online);
        let tile = &first.tiles[0];
        std::fs::remove_file(&tile.path).unwrap();
        std::fs::create_dir_all(tile.path.with_extension("laz.part")).unwrap();
        let again = fetch(&fetcher, &cache, FetchMode::Online);
        assert_eq!(again.tiles.len(), 1, "{:?}", again.notes);
        std::fs::remove_file(&tile.path).unwrap();
        std::fs::create_dir_all(&tile.path).unwrap();
        assert!(AhnClouds::new().cached(&cache, &tile.record).is_none());
    }

    /// `inner`, but the first request for `url` fails with a server error.
    struct FailsOnce {
        inner: MapFetcher,
        url: String,
        left: std::cell::Cell<bool>,
    }

    impl Fetcher for FailsOnce {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            if url == self.url && self.left.replace(false) {
                return Err(FetchError::Http {
                    url: url.to_string(),
                    message: "http status: 503".to_string(),
                });
            }
            self.inner.get(url)
        }

        fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.inner.get_range(url, range)
        }

        fn download_to(
            &self,
            url: &str,
            path: &Path,
            max_bytes: u64,
            progress: &mut dyn FnMut(Note),
        ) -> Result<(), FetchError> {
            self.inner.download_to(url, path, max_bytes, progress)
        }
    }

    #[test]
    fn the_metadata_of_a_cloud_that_fails_once_is_asked_again() {
        let inner = MapFetcher::default();
        serve(&inner, "AHN5", true);
        let fetcher = FailsOnce {
            inner,
            url: url("AHN5", "metadata.json"),
            left: std::cell::Cell::new(true),
        };
        let octree = open(&fetcher, "AHN5", &in_rd(&area()).unwrap()).unwrap();
        assert!(octree.is_some());
    }
}
