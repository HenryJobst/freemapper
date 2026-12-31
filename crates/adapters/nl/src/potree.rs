// SPDX-License-Identifier: AGPL-3.0-or-later

//! The octrees of the AHN point clouds, in the format of Potree 2.0 (PotreeConverter): a
//! `metadata.json`, a `hierarchy.bin` that lists the nodes and an `octree.bin` that holds their
//! points, which a reader takes node by node with byte ranges. The AHN packs each node with
//! Brotli (`"encoding": "BROTLI"`); inside, the position of a point is a 128-bit Morton code and
//! every other attribute is one array over all points of the node (ADR 0265).

use std::io::Read;

use serde_json::Value;

/// The bytes of one entry of `hierarchy.bin`.
const ENTRY_BYTES: usize = 22;

/// The most nodes a reader lists for one map, so that a box gone wrong cannot fill the memory.
pub const MAX_NODES: usize = 400_000;

/// The most bytes a node may unpack to, per point.
const MAX_POINT_BYTES: u64 = 64;

/// The most bytes one node or one chunk of the hierarchy may span in a file: a hostile or broken
/// listing cannot ask for more (the reader of `cloud.rs` reads at most the same in one request).
pub const MAX_ENTRY_BYTES: u64 = 16 << 20;

/// The most bytes one node may unpack to. A node claims its size in the listing, so the claim is
/// held to a bound before the reader gives it memory or lets the decoder run to it.
const MAX_NODE_BYTES: u64 = 256 << 20;

/// The most chunks of the hierarchy a reader follows for one map.
pub const MAX_CHUNKS: usize = 5_000;

/// The most bytes of the hierarchy a reader takes in for one map.
const MAX_HIERARCHY_BYTES: u64 = 256 << 20;

/// The deepest cell a reader follows (the name of a cell has one digit per level).
const MAX_DEPTH: usize = 32;

/// The octree of one point cloud.
#[derive(Debug, Clone, PartialEq)]
pub struct Metadata {
    /// The lowest corner of the root cube, in the CRS of the cloud.
    pub min: [f64; 3],
    /// The side of the root cube.
    pub side: f64,
    /// Scale and offset of the integer positions.
    pub scale: [f64; 3],
    pub offset: [f64; 3],
    /// The bytes at the start of `hierarchy.bin` that hold the root and its nearest nodes.
    pub first_chunk: u64,
    /// The attributes of a point, in the order they lie in a node: name and bytes per point.
    pub attributes: Vec<(String, usize)>,
}

fn numbers<const N: usize>(value: &Value, what: &str) -> Result<[f64; N], String> {
    let list = value
        .as_array()
        .filter(|list| list.len() == N)
        .ok_or_else(|| format!("no {what} in the metadata"))?;
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(list) {
        *slot = item
            .as_f64()
            .ok_or_else(|| format!("{what} of the metadata is no number"))?;
    }
    Ok(out)
}

impl Metadata {
    /// The metadata of a cloud of the AHN, from its `metadata.json`.
    pub fn parse(json: &[u8]) -> Result<Self, String> {
        let value: Value =
            serde_json::from_slice(json).map_err(|e| format!("no metadata ({e})"))?;
        if value["version"].as_str() != Some("2.0") {
            return Err("not a Potree 2.0 point cloud".to_string());
        }
        if value["encoding"].as_str() != Some("BROTLI") {
            return Err("the nodes of the point cloud are not packed with Brotli".to_string());
        }
        let bounds = &value["boundingBox"];
        let min = numbers::<3>(&bounds["min"], "box")?;
        let max = numbers::<3>(&bounds["max"], "box")?;
        let side = max[0] - min[0];
        if !(side.is_finite() && side > 0.0) {
            return Err("the box of the point cloud is empty".to_string());
        }
        let first_chunk = value["hierarchy"]["firstChunkSize"]
            .as_u64()
            .filter(|n| (ENTRY_BYTES as u64..=MAX_ENTRY_BYTES).contains(n))
            .ok_or("no first chunk of the hierarchy in the metadata, or one larger than a chunk can be")?;
        let attributes = value["attributes"]
            .as_array()
            .ok_or("no attributes in the metadata")?
            .iter()
            .map(|a| {
                let name = a["name"].as_str().ok_or("an attribute has no name")?;
                let size = a["size"]
                    .as_u64()
                    .filter(|size| (1..=MAX_POINT_BYTES).contains(size))
                    .ok_or("an attribute has no size or one larger than a point can be")?;
                Ok((name.to_string(), size as usize))
            })
            .collect::<Result<Vec<_>, &str>>()?;
        if attributes.first().map(|(n, _)| n.as_str()) != Some("position") {
            return Err("the position is not the first attribute".to_string());
        }
        for name in ["classification", "return number", "number of returns"] {
            if !attributes.iter().any(|(n, s)| n == name && *s == 1) {
                return Err(format!("the point cloud has no attribute `{name}`"));
            }
        }
        Ok(Self {
            min,
            side,
            scale: numbers::<3>(&value["scale"], "scale")?,
            offset: numbers::<3>(&value["offset"], "offset")?,
            first_chunk,
            attributes,
        })
    }

    /// The root node: its box and no data yet.
    pub fn root(&self) -> Entry {
        Entry {
            name: "r".to_string(),
            kind: Kind::Normal,
            mask: 0,
            points: 0,
            offset: 0,
            size: 0,
            min: [self.min[0], self.min[1]],
            side: self.side,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A node with points (also a leaf).
    Normal,
    /// A node whose entry points into `hierarchy.bin` at a chunk that lists the nodes below it.
    Proxy,
}

/// One node of the octree.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// `r` for the root, then one digit (0 to 7) for each level: the index of the child.
    pub name: String,
    pub kind: Kind,
    /// The bit `i` says that child `i` exists.
    pub mask: u8,
    /// The points of a node; the nodes of a chunk for a proxy.
    pub points: u32,
    /// Where the points of the node lie in `octree.bin`, or the chunk in `hierarchy.bin`.
    pub offset: u64,
    pub size: u64,
    /// The south-west corner and the side of its cell (north-up, in the CRS of the cloud).
    pub min: [f64; 2],
    pub side: f64,
}

/// A box in the CRS of the cloud.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Window {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        (self.min_x..=self.max_x).contains(&x) && (self.min_y..=self.max_y).contains(&y)
    }
}

impl Entry {
    /// Whether the cell of the node meets `window`.
    pub fn meets(&self, window: &Window) -> bool {
        self.min[0] <= window.max_x
            && self.min[0] + self.side >= window.min_x
            && self.min[1] <= window.max_y
            && self.min[1] + self.side >= window.min_y
    }

    /// The cell of child `index`: the bits of the index are z (1), y (2) and x (4).
    fn child(&self, index: u8) -> Self {
        let half = self.side / 2.0;
        Self {
            name: format!("{}{index}", self.name),
            kind: Kind::Normal,
            mask: 0,
            points: 0,
            offset: 0,
            size: 0,
            min: [
                self.min[0] + if index & 4 != 0 { half } else { 0.0 },
                self.min[1] + if index & 2 != 0 { half } else { 0.0 },
            ],
            side: half,
        }
    }
}

/// The nodes listed in a chunk of `hierarchy.bin`, breadth first, the first being `root` (a proxy
/// of the chunk above it, or the root of the octree).
pub fn parse_chunk(bytes: &[u8], root: &Entry) -> Result<Vec<Entry>, String> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(ENTRY_BYTES) {
        return Err("a chunk of the hierarchy has a broken size".to_string());
    }
    let count = bytes.len() / ENTRY_BYTES;
    let mut nodes: Vec<Entry> = Vec::with_capacity(count);
    nodes.push(root.clone());
    let mut at = 0;
    while at < nodes.len() {
        if at >= count {
            return Err("the hierarchy lists fewer nodes than its masks name".to_string());
        }
        let record = &bytes[at * ENTRY_BYTES..(at + 1) * ENTRY_BYTES];
        let number = |from: usize, to: usize| {
            let mut le = [0; 8];
            le[..to - from].copy_from_slice(&record[from..to]);
            u64::from_le_bytes(le)
        };
        let kind = match record[0] {
            2 => Kind::Proxy,
            0 | 1 => Kind::Normal,
            other => return Err(format!("a node of the hierarchy has the type {other}")),
        };
        let node = &mut nodes[at];
        node.kind = kind;
        node.mask = record[1];
        node.points = number(2, 6) as u32;
        node.offset = number(6, 14);
        node.size = number(14, 22);
        if node.size > MAX_ENTRY_BYTES || node.offset.checked_add(node.size).is_none() {
            return Err("a node of the hierarchy reaches beyond what a file can hold".to_string());
        }
        if kind == Kind::Normal && nodes[at].mask != 0 {
            // Checked here and not after the chunk: one chunk can chain hundreds of thousands of
            // entries, and each name is a copy of its parent's with one more digit.
            if nodes[at].name.len() > MAX_DEPTH {
                return Err("the hierarchy is deeper than a point cloud can be".to_string());
            }
            let parent = nodes[at].clone();
            for index in 0..8 {
                if parent.mask & (1 << index) != 0 {
                    nodes.push(parent.child(index));
                }
            }
        }
        at += 1;
        if nodes.len() > count {
            return Err("the hierarchy lists fewer nodes than its masks name".to_string());
        }
    }
    Ok(nodes)
}

/// The nodes with points whose cell meets `window`, in the order of `octree.bin`. `chunk` reads
/// `size` bytes of `hierarchy.bin` from `offset`; the first chunk is `first`.
pub fn nodes_in(
    metadata: &Metadata,
    first: &[u8],
    window: &Window,
    chunk: &mut dyn FnMut(u64, u64) -> Result<Vec<u8>, String>,
) -> Result<Vec<Entry>, String> {
    let mut found = Vec::new();
    let mut chunks = 0;
    let mut hierarchy_bytes = first.len() as u64;
    let mut open = vec![parse_chunk(first, &metadata.root())?];
    while let Some(list) = open.pop() {
        for node in list {
            if !node.meets(window) {
                continue;
            }
            if node.kind == Kind::Proxy {
                chunks += 1;
                hierarchy_bytes = hierarchy_bytes.saturating_add(node.size);
                if chunks > MAX_CHUNKS || hierarchy_bytes > MAX_HIERARCHY_BYTES {
                    return Err("the hierarchy is larger than a map can hold".to_string());
                }
                let bytes = chunk(node.offset, node.size)?;
                let mut below = parse_chunk(&bytes, &node)?;
                if below[0].kind == Kind::Proxy {
                    return Err("a chunk of the hierarchy starts with a proxy".to_string());
                }
                below.shrink_to_fit();
                open.push(below);
            } else if node.points > 0 {
                found.push(node);
            }
            if found.len() > MAX_NODES {
                return Err("the map area meets more nodes than a map can hold".to_string());
            }
        }
    }
    found.sort_by_key(|node| node.offset);
    Ok(found)
}

/// One return of a laser pulse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Echo {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub class: u8,
    pub return_number: u8,
    pub number_of_returns: u8,
}

/// The bits of `code` at every third position from `shift`, as a number: the inverse of
/// interleaving three coordinates into a Morton code.
fn gather(code: u64, shift: u32) -> u32 {
    let mut out = 0;
    for k in 0..16 {
        out |= (((code >> (3 * k + shift)) & 1) as u32) << k;
    }
    out
}

/// The returns of a node of `points` points that `bytes` (packed with Brotli) holds.
pub fn decode_node(bytes: &[u8], points: u32, metadata: &Metadata) -> Result<Vec<Echo>, String> {
    let n = points as usize;
    let per_point: usize = metadata
        .attributes
        .iter()
        .map(|(name, size)| if name == "position" { 16 } else { *size })
        .try_fold(0usize, usize::checked_add)
        .ok_or("a node of the point cloud is larger than it can be")?;
    // Behind the last byte of a node an attribute of no bytes would read one that is not there.
    if metadata.attributes.iter().any(|(_, size)| *size == 0) {
        return Err("an attribute of the point cloud has no bytes".to_string());
    }
    let expected = n as u64 * per_point as u64;
    if per_point as u64 > MAX_POINT_BYTES || expected > MAX_NODE_BYTES {
        return Err("a node of the point cloud is larger than it can be".to_string());
    }
    // Reserve what a real node needs; a larger one grows with the bytes that really arrive.
    let mut data = Vec::with_capacity(expected.min(MAX_ENTRY_BYTES) as usize);
    brotli_decompressor::Decompressor::new(bytes, 1 << 16)
        .take(expected + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("a node of the point cloud does not unpack ({e})"))?;
    if data.len() as u64 != expected {
        return Err(format!(
            "a node of {points} points unpacks to {} bytes instead of {expected}",
            data.len()
        ));
    }
    let mut echoes = vec![
        Echo {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            class: 0,
            return_number: 0,
            number_of_returns: 0,
        };
        n
    ];
    let mut at = 0;
    for (name, size) in &metadata.attributes {
        if name == "position" {
            for (j, echo) in echoes.iter_mut().enumerate() {
                let word = |from: usize| {
                    let mut le = [0; 8];
                    le.copy_from_slice(&data[at + j * 16 + from..at + j * 16 + from + 8]);
                    u64::from_le_bytes(le)
                };
                // The second half holds the low bits (16 per coordinate), the first the high ones.
                let (high, low) = (word(0), word(8));
                let int = |shift: u32| {
                    u64::from(gather(low, shift)) | u64::from(gather(high, shift)) << 16
                };
                echo.x = int(0) as f64 * metadata.scale[0] + metadata.offset[0];
                echo.y = int(1) as f64 * metadata.scale[1] + metadata.offset[1];
                echo.z = int(2) as f64 * metadata.scale[2] + metadata.offset[2];
            }
            at += n * 16;
            continue;
        }
        for (j, echo) in echoes.iter_mut().enumerate() {
            let byte = data[at + j * size];
            match name.as_str() {
                "classification" => echo.class = byte,
                "return number" => echo.return_number = byte,
                "number of returns" => echo.number_of_returns = byte,
                _ => {}
            }
        }
        at += n * size;
    }
    Ok(echoes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const METADATA: &[u8] = include_bytes!("../tests/fixtures/ahn5-metadata.json");
    /// The leaf `r0460446404463` of AHN5 over the old town of Utrecht: 4354 returns.
    const NODE: &[u8] = include_bytes!("../tests/fixtures/ahn5-node-r0460446404463.br");

    fn metadata() -> Metadata {
        Metadata::parse(METADATA).unwrap()
    }

    /// The cell of a node by its name, walked down from the root.
    fn cell(name: &str) -> Entry {
        name.bytes()
            .skip(1)
            .fold(metadata().root(), |node, digit| node.child(digit - b'0'))
    }

    #[test]
    fn the_metadata_names_the_cube_the_scale_and_the_attributes() {
        let m = metadata();
        for (got, want) in m.min.iter().zip([56_501.035, 431_250.001, -20.112]) {
            assert!((got - want).abs() < 1e-9, "{got} {want}");
        }
        assert!((m.side - 184_195.505).abs() < 1e-6, "{}", m.side);
        assert_eq!(m.scale, [0.001; 3]);
        assert_eq!(m.first_chunk, 4268);
        let names: Vec<_> = m.attributes.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "position",
                "intensity",
                "return number",
                "number of returns",
                "classification",
                "point source id"
            ]
        );
    }

    #[test]
    fn a_cloud_that_is_not_brotli_or_lacks_the_classes_is_refused() {
        let text = String::from_utf8(METADATA.to_vec()).unwrap();
        for (from, to, message) in [
            ("\"BROTLI\"", "\"DEFAULT\"", "Brotli"),
            ("\"2.0\"", "\"1.7\"", "Potree 2.0"),
            ("\"classification\"", "\"klasse\"", "classification"),
        ] {
            let error = Metadata::parse(text.replacen(from, to, 1).as_bytes()).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
        assert!(
            Metadata::parse(b"<html>")
                .unwrap_err()
                .contains("no metadata")
        );
    }

    #[test]
    fn the_children_of_a_cell_are_numbered_z_then_y_then_x() {
        let root = Entry {
            min: [0.0, 0.0],
            side: 8.0,
            ..metadata().root()
        };
        assert_eq!(root.child(0).min, [0.0, 0.0]);
        assert_eq!(root.child(1).min, [0.0, 0.0]);
        assert_eq!(root.child(2).min, [0.0, 4.0]);
        assert_eq!(root.child(4).min, [4.0, 0.0]);
        assert_eq!(root.child(7).min, [4.0, 4.0]);
        assert_eq!(root.child(7).side, 4.0);
        assert_eq!(root.child(5).name, "r5");
    }

    /// An entry of `hierarchy.bin`.
    fn entry(kind: u8, mask: u8, points: u32, offset: u64, size: u64) -> Vec<u8> {
        let mut bytes = vec![kind, mask];
        bytes.extend(points.to_le_bytes());
        bytes.extend(offset.to_le_bytes());
        bytes.extend(size.to_le_bytes());
        bytes
    }

    #[test]
    fn a_chunk_lists_its_nodes_breadth_first_and_proxies_lead_to_the_next_chunk() {
        let m = metadata();
        // r with the children r0 and r4; r4 is a proxy; r0 has the child r06.
        let first: Vec<u8> = [
            entry(0, 0b0001_0001, 10, 100, 5),
            entry(0, 0b0100_0000, 20, 200, 6),
            entry(2, 0, 2, 5000, 44),
            entry(1, 0, 30, 300, 7),
        ]
        .concat();
        let nodes = parse_chunk(&first, &m.root()).unwrap();
        let names: Vec<_> = nodes.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["r", "r0", "r4", "r06"]);
        assert_eq!(nodes[2].kind, Kind::Proxy);
        assert_eq!(
            (nodes[3].points, nodes[3].offset, nodes[3].size),
            (30, 300, 7)
        );

        // The proxy chunk: r4 itself and its child r45.
        let proxy: Vec<u8> = [entry(0, 0b0010_0000, 40, 400, 8), entry(1, 0, 50, 500, 9)].concat();
        let window = Window {
            min_x: m.min[0] + m.side * 0.75,
            min_y: m.min[1] + 1.0,
            max_x: m.min[0] + m.side * 0.8,
            max_y: m.min[1] + 2.0,
        };
        let mut asked = Vec::new();
        let found = nodes_in(&m, &first, &window, &mut |offset, size| {
            asked.push((offset, size));
            Ok(proxy.clone())
        })
        .unwrap();
        assert_eq!(asked, [(5000, 44)]);
        let names: Vec<_> = found.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["r", "r4", "r45"]);
        // In the order of the file.
        assert!(found.windows(2).all(|w| w[0].offset <= w[1].offset));
        // A window over the other half asks for no proxy.
        let west = Window {
            max_x: m.min[0] + 1.0,
            min_x: m.min[0],
            ..window
        };
        let found = nodes_in(&m, &first, &west, &mut |_, _| panic!("no chunk")).unwrap();
        let names: Vec<_> = found.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["r", "r0"]);
    }

    #[test]
    fn a_broken_hierarchy_is_an_error_and_not_a_hang() {
        let m = metadata();
        assert!(parse_chunk(&[], &m.root()).is_err());
        assert!(parse_chunk(&[0; 23], &m.root()).is_err());
        // The mask names a child that the chunk does not list.
        let short = entry(0, 0xff, 1, 0, 1);
        assert!(
            parse_chunk(&short, &m.root())
                .unwrap_err()
                .contains("fewer")
        );
        let odd = entry(7, 0, 1, 0, 1);
        assert!(parse_chunk(&odd, &m.root()).unwrap_err().contains("type 7"));
    }

    /// GitLab issue 37: the metadata allowed an attribute of no bytes. Behind the last byte of
    /// a node the reader then took a byte that is not there, which is a panic.
    #[test]
    fn an_attribute_of_no_bytes_is_refused() {
        let text = String::from_utf8(METADATA.to_vec()).unwrap();
        // The intensity: two bytes that the reader does not use.
        let empty = text.replacen("\"size\": 2,", "\"size\": 0,", 1);
        assert_ne!(
            empty, text,
            "the fixture has no attribute of size 2 in this spelling"
        );
        let error = Metadata::parse(empty.as_bytes()).unwrap_err();
        assert!(error.contains("no size"), "{error}");
        // A reader given such metadata another way refuses the node.
        assert_eq!(decode_node(NODE, 4354, &metadata()).unwrap().len(), 4354);
        let mut last = metadata();
        last.attributes.push(("empty".to_string(), 0));
        let error = decode_node(NODE, 4354, &last).unwrap_err();
        assert!(error.contains("no bytes"), "{error}");
    }

    #[test]
    fn an_attribute_larger_than_a_point_can_be_is_refused() {
        let text = String::from_utf8(METADATA.to_vec()).unwrap();
        let huge = text.replacen("\"size\": 1,", "\"size\": 18446744073709551615,", 1);
        assert_ne!(
            huge, text,
            "the fixture has no attribute of size 1 in this spelling"
        );
        let error = Metadata::parse(huge.as_bytes()).unwrap_err();
        assert!(error.contains("larger"), "{error}");
    }

    #[test]
    fn an_entry_that_reads_past_the_file_or_beyond_the_cap_is_refused() {
        let m = metadata();
        let wraps = entry(1, 0, 1, u64::MAX - 3, 8);
        assert!(
            parse_chunk(&wraps, &m.root())
                .unwrap_err()
                .contains("beyond")
        );
        let big = entry(1, 0, 1, 0, MAX_ENTRY_BYTES + 1);
        assert!(parse_chunk(&big, &m.root()).unwrap_err().contains("beyond"));
        let fine = entry(1, 0, 1, 0, MAX_ENTRY_BYTES);
        assert!(parse_chunk(&fine, &m.root()).is_ok());
    }

    #[test]
    fn a_chain_of_children_inside_one_chunk_stops_at_the_depth_cap() {
        let m = metadata();
        // 100 000 entries, each naming one child: the names would reach 100 000 digits.
        let chain: Vec<u8> = (0..100_000)
            .flat_map(|_| entry(0, 0b0000_0001, 0, 0, 1))
            .collect();
        let error = parse_chunk(&chain, &m.root()).unwrap_err();
        assert!(error.contains("deeper"), "{error}");
    }

    #[test]
    fn a_hierarchy_of_endless_proxies_stops_at_the_cap() {
        let m = metadata();
        // The root lists one child, r0, that is a proxy; its chunk lists a proxy r00 again, and so on.
        let first: Vec<u8> = [entry(0, 0b0000_0001, 0, 0, 1), entry(2, 0, 1, 10, 44)].concat();
        let chunk = [entry(0, 0b0000_0001, 0, 0, 1), entry(2, 0, 1, 10, 44)].concat();
        let window = Window {
            min_x: m.min[0],
            min_y: m.min[1],
            max_x: m.min[0] + 1.0,
            max_y: m.min[1] + 1.0,
        };
        let mut asked = 0;
        let error = nodes_in(&m, &first, &window, &mut |_, _| {
            asked += 1;
            Ok(chunk.clone())
        })
        .unwrap_err();
        assert!(error.contains("hierarchy"), "{error}");
        assert!(asked <= MAX_CHUNKS, "{asked}");
    }

    #[test]
    fn a_chain_right_at_the_depth_cap_is_still_read() {
        let m = metadata();
        // Entry i is named with i + 1 characters; 32 entries with a child, then a leaf of 33.
        let mut chain: Vec<u8> = (0..MAX_DEPTH)
            .flat_map(|_| entry(0, 0b0000_0001, 0, 0, 1))
            .collect();
        chain.extend(entry(0, 0, 1, 0, 1));
        assert_eq!(parse_chunk(&chain, &m.root()).unwrap().len(), MAX_DEPTH + 1);
        // One more entry with a child and the chain is too deep.
        let mut deeper: Vec<u8> = (0..=MAX_DEPTH)
            .flat_map(|_| entry(0, 0b0000_0001, 0, 0, 1))
            .collect();
        deeper.extend(entry(0, 0, 1, 0, 1));
        assert!(
            parse_chunk(&deeper, &m.root())
                .unwrap_err()
                .contains("deeper")
        );
    }

    /// A window over the whole cube.
    fn whole(m: &Metadata) -> Window {
        Window {
            min_x: m.min[0],
            min_y: m.min[1],
            max_x: m.min[0] + m.side,
            max_y: m.min[1] + m.side,
        }
    }

    /// Asks every proxy of a tree five levels deep where each chunk lists eight proxies of
    /// `size` bytes (the offset of a proxy counts the levels below it); answers an error after
    /// 20 000 questions so that a missing cap cannot run away.
    fn ask_wide(size: u64) -> (usize, String) {
        let m = metadata();
        let eight = |level: u64| {
            if level == 0 {
                return entry(0, 0, 1, 0, 1);
            }
            let mut list = entry(0, 0xff, 0, 0, 1);
            for _ in 0..8 {
                list.extend(entry(2, 0, 1, level - 1, size));
            }
            list
        };
        let first = eight(5);
        let mut asked = 0;
        let error = nodes_in(&m, &first, &whole(&m), &mut |level, _| {
            asked += 1;
            if asked > 20_000 {
                return Err("test stop".to_string());
            }
            Ok(eight(level))
        })
        .unwrap_err();
        (asked, error)
    }

    #[test]
    fn the_number_of_chunks_is_capped_exactly() {
        let (asked, error) = ask_wide(44);
        assert_eq!(asked, MAX_CHUNKS);
        assert!(error.contains("larger"), "{error}");
    }

    #[test]
    fn the_bytes_of_the_hierarchy_are_capped() {
        let (asked, error) = ask_wide(MAX_ENTRY_BYTES);
        // The sixteenth chunk, with the bytes of the first, would pass the cap.
        assert_eq!(asked, (MAX_HIERARCHY_BYTES / MAX_ENTRY_BYTES) as usize - 1);
        assert!(error.contains("larger"), "{error}");
    }

    #[test]
    fn a_node_of_the_ahn_unpacks_to_its_returns_inside_its_cell() {
        let m = metadata();
        let echoes = decode_node(NODE, 4354, &m).unwrap();
        assert_eq!(echoes.len(), 4354);
        // The cell of the node from its name: 22.5 m south-west of the old town of Utrecht.
        let node = cell("r0460446404463");
        assert!((node.side - 22.48).abs() < 0.01, "{}", node.side);
        for echo in &echoes {
            assert!(
                echo.x >= node.min[0] - 1e-3
                    && echo.x <= node.min[0] + node.side + 1e-3
                    && echo.y >= node.min[1] - 1e-3
                    && echo.y <= node.min[1] + node.side + 1e-3,
                "{echo:?} outside {node:?}"
            );
            assert!((-1.0..60.0).contains(&echo.z), "{echo:?}");
        }
        let first = echoes[0];
        assert!((first.x - 136_681.941).abs() < 1e-6 && (first.y - 455_782.331).abs() < 1e-6);
        assert!((first.z - 5.754).abs() < 1e-6, "{first:?}");
        assert_eq!(
            (first.class, first.return_number, first.number_of_returns),
            (2, 1, 1)
        );
        let count = |class: u8| echoes.iter().filter(|e| e.class == class).count();
        assert_eq!((count(1), count(2), count(6)), (269, 1069, 3016));
        assert_eq!(echoes.iter().filter(|e| e.return_number == 2).count(), 232);
        assert_eq!(
            echoes.iter().filter(|e| e.number_of_returns == 1).count(),
            3988
        );
    }

    #[test]
    fn a_node_with_the_wrong_number_of_points_or_broken_bytes_is_an_error() {
        let m = metadata();
        let error = decode_node(NODE, 4000, &m).unwrap_err();
        assert!(error.contains("unpacks"), "{error}");
        assert!(decode_node(NODE, 5000, &m).is_err());
        assert!(decode_node(&NODE[..1000], 4354, &m).is_err());
        assert!(decode_node(b"not brotli at all", 10, &m).is_err());
    }

    #[test]
    fn a_window_holds_a_point_only_when_both_coordinates_are_inside() {
        let window = Window {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 10.0,
            max_y: 10.0,
        };
        assert!(window.contains(5.0, 5.0));
        assert!(window.contains(0.0, 10.0));
        assert!(!window.contains(15.0, 5.0));
        assert!(!window.contains(5.0, 15.0));
        assert!(!window.contains(-1.0, 5.0));
        assert!(!window.contains(15.0, 15.0));
    }

    #[test]
    fn a_cell_that_ends_west_of_the_window_does_not_meet_it() {
        // The root cell spans x 56 501 to 240 696 and y 431 250 to 615 445.
        let root = metadata().root();
        let window = |min_x, max_x, min_y, max_y| Window {
            min_x,
            min_y,
            max_x,
            max_y,
        };
        assert!(root.meets(&window(100_000.0, 200_000.0, 500_000.0, 600_000.0)));
        assert!(!root.meets(&window(300_000.0, 400_000.0, 450_000.0, 500_000.0)));
        assert!(!root.meets(&window(100_000.0, 200_000.0, 700_000.0, 800_000.0)));
        assert!(!root.meets(&window(0.0, 50_000.0, 500_000.0, 600_000.0)));
        assert!(!root.meets(&window(100_000.0, 200_000.0, 0.0, 400_000.0)));
    }

    #[test]
    fn a_cube_without_a_positive_side_is_refused() {
        let with_max_x = |x: f64| {
            let mut value: Value = serde_json::from_slice(METADATA).unwrap();
            value["boundingBox"]["max"][0] = serde_json::json!(x);
            serde_json::to_vec(&value).unwrap()
        };
        assert!(Metadata::parse(&with_max_x(240_696.54)).is_ok());
        for x in [56_501.035, 1.0] {
            let error = Metadata::parse(&with_max_x(x)).unwrap_err();
            assert!(error.contains("empty"), "{error}");
        }
    }

    #[test]
    fn a_first_chunk_larger_than_a_chunk_can_be_is_refused() {
        let with_chunk = |n: u64| {
            let mut value: Value = serde_json::from_slice(METADATA).unwrap();
            value["hierarchy"]["firstChunkSize"] = serde_json::json!(n);
            serde_json::to_vec(&value).unwrap()
        };
        assert!(Metadata::parse(&with_chunk(MAX_ENTRY_BYTES)).is_ok());
        assert!(Metadata::parse(&with_chunk(ENTRY_BYTES as u64)).is_ok());
        for n in [MAX_ENTRY_BYTES + 1, ENTRY_BYTES as u64 - 1, u64::MAX] {
            let error = Metadata::parse(&with_chunk(n)).unwrap_err();
            assert!(error.contains("first chunk"), "{error}");
        }
    }

    #[test]
    fn a_node_that_cannot_hold_what_it_claims_is_refused_before_anything_is_allocated() {
        let mut wide = metadata();
        wide.attributes.push(("extra".to_string(), 100));
        let error = decode_node(NODE, 10, &wide).unwrap_err();
        assert!(error.contains("larger than it can be"), "{error}");
        let error = decode_node(NODE, u32::MAX, &metadata()).unwrap_err();
        assert!(error.contains("larger than it can be"), "{error}");
        // The bound holds at its edge: a node of exactly the most bytes passes the size check.
        let per_point = 16 + 2 + 1 + 1;
        let mut fit = metadata();
        fit.attributes = vec![("position".to_string(), 16), ("rest".to_string(), 4)];
        let points = (MAX_NODE_BYTES / per_point) as u32;
        let error = decode_node(b"x", points, &fit).unwrap_err();
        assert!(!error.contains("larger"), "{error}");
        let error = decode_node(b"x", points + 1, &fit).unwrap_err();
        assert!(error.contains("larger than it can be"), "{error}");
        // A node of the right size is not refused for its size.
        let error = decode_node(b"x", 10, &metadata()).unwrap_err();
        assert!(!error.contains("larger"), "{error}");
    }
}
