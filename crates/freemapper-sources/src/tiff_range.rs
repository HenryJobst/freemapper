// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tiled TIFFs read by range (ADR 0141): the layout from the IFD, then single blocks, so a large
//! file is read only where an area needs it. Float32 height models, and 8-bit colour images
//! (RGB or RGB and infrared) with their overviews.

use crate::fetch::{ByteRange, FetchError, Fetcher, get_range_with_retries};
use crate::float_tiff::{decode_block, decompress};
use crate::raster::GridSpec;

/// Most entries an IFD may have; a DOM20 tile has 20.
const MAX_ENTRIES: u64 = 512;
/// Largest span of the arrays of an IFD read in one range; farther apart, each is read alone.
const ARRAYS_IN_ONE_RANGE: u64 = 1 << 20;
/// Largest array of an IFD read: the offsets of a million blocks.
const MAX_ARRAY_BYTES: u64 = 8 << 20;
/// The largest offset the layout accepts, for the directory, the arrays and the blocks: no file
/// is that long, and sums of two offsets or an offset and a length stay below `u64::MAX`.
const MAX_OFFSET: u64 = u64::MAX / 2;
/// Largest block read (the `tiff` crate's limit for a chunk).
const MAX_BLOCK_BYTES: u64 = 128 * 1024 * 1024;
/// Most pixels of a block of a colour image.
const MAX_COLOUR_PIXELS: u64 = 4096 * 4096;
/// Largest range of blocks read at once.
const MAX_RUN_BYTES: u64 = 16 * 1024 * 1024;

/// What the IFD of a tiled TIFF says: its size, its blocks and where they lie, its grid
/// and its GDAL metadata.
#[derive(Debug, Clone)]
pub struct TiledTiff {
    pub width: u32,
    pub height: u32,
    pub block_width: u32,
    pub block_height: u32,
    west: f64,
    north: f64,
    pixel: f64,
    metadata: Option<String>,
    offsets: Vec<u64>,
    counts: Vec<u64>,
    compression: u16,
    predictor: u16,
    little: bool,
    /// Samples per pixel: 1 for a height model, 3 or 4 for a colour image.
    samples: u16,
}

impl TiledTiff {
    /// Blocks in a row.
    pub fn blocks_across(&self) -> u32 {
        self.width.div_ceil(self.block_width)
    }

    /// All blocks, row by row.
    pub fn block_count(&self) -> usize {
        self.offsets.len()
    }

    /// The grid of the image, from ModelTiepoint and ModelPixelScale.
    pub fn grid(&self) -> GridSpec {
        GridSpec {
            west: self.west,
            north: self.north,
            pixel_size: self.pixel,
            width: self.width,
            height: self.height,
        }
    }

    /// The blocks that lie under `area` (in the CRS of the file), row by row; none when the area
    /// misses the image.
    pub fn blocks_under(&self, area: &crate::crs::BoundingBox) -> Vec<usize> {
        let bounds = self.grid().bounds();
        let overlaps = area.min_e < bounds.max_e
            && area.max_e > bounds.min_e
            && area.min_n < bounds.max_n
            && area.max_n > bounds.min_n;
        if !overlaps {
            return Vec::new();
        }
        let pixel = self.pixel;
        let across = self.blocks_across();
        let down = self.height.div_ceil(self.block_height);
        let column = |e: f64| {
            ((e - bounds.min_e) / (f64::from(self.block_width) * pixel))
                .floor()
                .clamp(0.0, f64::from(across - 1)) as u32
        };
        let row = |n: f64| {
            ((bounds.max_n - n) / (f64::from(self.block_height) * pixel))
                .floor()
                .clamp(0.0, f64::from(down - 1)) as u32
        };
        let (x0, x1) = (column(area.min_e), column(area.max_e - 1e-9));
        let (y0, y1) = (row(area.max_n), row(area.min_n + 1e-9));
        let mut blocks = Vec::new();
        for by in y0..=y1 {
            for bx in x0..=x1 {
                blocks.push((by * across + bx) as usize);
            }
        }
        blocks
    }

    /// The bytes of the blocks still to read for `blocks`.
    pub fn bytes_of(&self, blocks: &[usize]) -> u64 {
        blocks.iter().filter_map(|&i| self.counts.get(i)).sum()
    }

    /// An item of the GDAL metadata (tag 42112), such as `BILDFLUG_DATUM`.
    pub fn metadata_item(&self, name: &str) -> Option<String> {
        let xml = self.metadata.as_deref()?;
        let item = &xml[xml.find(&format!("<Item name=\"{name}\""))?..];
        let value = &item[item.find('>')? + 1..];
        Some(value[..value.find("</Item>")?].trim().to_string())
    }
}

/// One IFD entry: its tag, type, count, and the bytes of its value or offset (four in a classic
/// TIFF, eight in a BigTIFF; the shorter value is padded with zeros).
struct Entry {
    tag: u16,
    kind: u16,
    count: u64,
    value: [u8; 8],
}

/// The bytes of one value of a TIFF type, 0 for an unknown type.
fn type_size(kind: u16) -> u64 {
    match kind {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 => 4,
        5 | 10 | 12 | 16..=18 => 8,
        _ => 0,
    }
}

/// The layout of the tiled TIFF at `url`, read by range: its header, the count of its first IFD,
/// its entries, then the arrays it needs (block offsets and sizes, pixel scale, tiepoint, GDAL
/// metadata), in one range if they lie within 1 MB of each other. A classic TIFF and a BigTIFF
/// (the 50 km tiles of the BEV are one) are read alike. Anything but a tiled TIFF of one Float32
/// sample with LZW or Deflate is an error that names what the file has.
///
/// The outer error is a failed request; the inner one says what the file has instead, so the
/// caller can read the file another way.
pub fn read_layout(
    fetcher: &dyn Fetcher,
    url: &str,
) -> Result<Result<TiledTiff, String>, FetchError> {
    answer(layout(fetcher, url, Wanted::Height))
}

/// [`read_layout`] for an 8-bit colour image of three or four samples (the fourth, infrared, is
/// not read): the image itself at `level` 0, else its overview of that number, or the smallest
/// one the file has. The grid of an overview is that of the image with cells as much larger as
/// the overview is narrower.
pub fn read_colour_layout(
    fetcher: &dyn Fetcher,
    url: &str,
    level: u32,
) -> Result<Result<TiledTiff, String>, FetchError> {
    answer(layout(fetcher, url, Wanted::Colour { level }))
}

/// What a caller reads the file as.
#[derive(Clone, Copy)]
enum Wanted {
    Height,
    Colour { level: u32 },
}

fn answer(found: Result<TiledTiff, LayoutError>) -> Result<Result<TiledTiff, String>, FetchError> {
    match found {
        Ok(layout) => Ok(Ok(layout)),
        Err(LayoutError::Format(message)) => Ok(Err(message)),
        Err(LayoutError::Fetch(e)) => Err(e),
    }
}

/// Why [`layout`] failed: a request, or what the file has.
enum LayoutError {
    Fetch(FetchError),
    Format(String),
}

impl From<FetchError> for LayoutError {
    fn from(e: FetchError) -> Self {
        Self::Fetch(e)
    }
}

/// [`read_layout`] with one error type.
fn layout(fetcher: &dyn Fetcher, url: &str, wanted: Wanted) -> Result<TiledTiff, LayoutError> {
    let wrong = LayoutError::Format;
    let header = get_range_with_retries(fetcher, url, ByteRange::From { start: 0, len: 8 })?;
    let (little, big) = match &header[..4] {
        b"II*\0" => (true, false),
        b"MM\0*" => (false, false),
        b"II+\0" => (true, true),
        b"MM\0+" => (false, true),
        _ => return Err(wrong("not a TIFF".into())),
    };
    let u16_at = |b: &[u8], at: usize| {
        let pair = [b[at], b[at + 1]];
        if little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        }
    };
    let u32_at = |b: &[u8], at: usize| {
        let word = [b[at], b[at + 1], b[at + 2], b[at + 3]];
        if little {
            u32::from_le_bytes(word)
        } else {
            u32::from_be_bytes(word)
        }
    };
    let u64_at = |b: &[u8], at: usize| {
        let mut word = [0u8; 8];
        word.copy_from_slice(&b[at..at + 8]);
        if little {
            u64::from_le_bytes(word)
        } else {
            u64::from_be_bytes(word)
        }
    };
    // The bytes of an entry that hold its value: four in a classic TIFF, eight in a BigTIFF.
    let (first, count_len, entry_len) = if big {
        // The offset sits in the second half of the 16-byte header.
        if u16_at(&header, 4) != 8 {
            return Err(wrong("a BigTIFF with offsets of another size".into()));
        }
        let rest = get_range_with_retries(fetcher, url, ByteRange::From { start: 8, len: 8 })?;
        (u64_at(&rest, 0), 8, 20)
    } else {
        (u64::from(u32_at(&header, 4)), 2, 12)
    };
    let form = Form {
        little,
        big,
        count_len,
        entry_len,
    };
    let (mut found, mut next) = directory(fetcher, url, &form, first, wanted, true)?;
    if let Wanted::Colour { level } = wanted {
        // The overviews follow the image; they carry no grid of their own.
        let (west, north, pixel, width) = (found.west, found.north, found.pixel, found.width);
        for _ in 0..level {
            if next == 0 {
                break;
            }
            let (overview, after) = directory(fetcher, url, &form, next, wanted, false)?;
            found = TiledTiff {
                west,
                north,
                pixel: pixel * f64::from(width) / f64::from(overview.width),
                ..overview
            };
            next = after;
        }
    }
    Ok(found)
}

/// How the numbers of a file are written.
struct Form {
    little: bool,
    big: bool,
    count_len: u64,
    entry_len: usize,
}

/// The image directory at `ifd` and the offset of the one after it (0: none). Without `placed`
/// the directory needs no grid (an overview); its grid is then left at zero.
fn directory(
    fetcher: &dyn Fetcher,
    url: &str,
    form: &Form,
    ifd: u64,
    wanted: Wanted,
    placed: bool,
) -> Result<(TiledTiff, u64), LayoutError> {
    let wrong = LayoutError::Format;
    let &Form {
        little,
        big,
        count_len,
        entry_len,
    } = form;
    let u16_at = |b: &[u8], at: usize| {
        let pair = [b[at], b[at + 1]];
        if little {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        }
    };
    let u32_at = |b: &[u8], at: usize| {
        let word = [b[at], b[at + 1], b[at + 2], b[at + 3]];
        if little {
            u32::from_le_bytes(word)
        } else {
            u32::from_be_bytes(word)
        }
    };
    let u64_at = |b: &[u8], at: usize| {
        let mut word = [0u8; 8];
        word.copy_from_slice(&b[at..at + 8]);
        if little {
            u64::from_le_bytes(word)
        } else {
            u64::from_be_bytes(word)
        }
    };
    let inline = if big { 8 } else { 4 };
    if ifd > MAX_OFFSET {
        return Err(wrong(format!("an IFD at byte {ifd}, beyond any file")));
    }
    let count = get_range_with_retries(
        fetcher,
        url,
        ByteRange::From {
            start: ifd,
            len: count_len,
        },
    )?;
    let n = if big {
        u64_at(&count, 0)
    } else {
        u64::from(u16_at(&count, 0))
    };
    if n == 0 || n > MAX_ENTRIES {
        return Err(wrong(format!("an IFD of {n} entries")));
    }
    let raw = get_range_with_retries(
        fetcher,
        url,
        ByteRange::From {
            start: ifd + count_len,
            len: entry_len as u64 * n + inline as u64,
        },
    )?;
    let end = entry_len * n as usize;
    let next = raw.get(end..end + inline).map_or(0, |pointer| {
        if big {
            u64_at(pointer, 0)
        } else {
            u64::from(u32_at(pointer, 0))
        }
    });
    let entries: Vec<Entry> = raw[..end.min(raw.len())]
        .chunks_exact(entry_len)
        .map(|e| {
            let mut value = [0u8; 8];
            value[..inline].copy_from_slice(&e[entry_len - inline..]);
            Entry {
                tag: u16_at(e, 0),
                kind: u16_at(e, 2),
                count: if big {
                    u64_at(e, 4)
                } else {
                    u64::from(u32_at(e, 4))
                },
                value,
            }
        })
        .collect();
    let find = |tag: u16| entries.iter().find(|e| e.tag == tag);
    // A single SHORT or LONG value of an entry, or `default` without the entry.
    let single = |tag: u16, default: Option<u64>| -> Result<u64, LayoutError> {
        match find(tag) {
            Some(e) if e.count == 1 && e.kind == 3 => Ok(u64::from(u16_at(&e.value, 0))),
            Some(e) if e.count == 1 && e.kind == 4 => Ok(u64::from(u32_at(&e.value, 0))),
            Some(e) if e.count == 1 && e.kind == 16 => Ok(u64_at(&e.value, 0)),
            Some(e) => Err(wrong(format!(
                "tag {tag} of type {} with {} values",
                e.kind, e.count
            ))),
            None => default.ok_or_else(|| wrong(format!("no tag {tag}"))),
        }
    };
    let (width, height) = (single(256, None)?, single(257, None)?);
    if find(322).is_none() || find(324).is_none() {
        return Err(wrong(
            "not tiled (strips), which is not read by range".into(),
        ));
    }
    let (block_width, block_height) = (single(322, None)?, single(323, None)?);
    let samples = single(277, Some(1))?;
    // BitsPerSample holds one value per sample; the first stands for all of them.
    let bits = match find(258) {
        // As many as fit into the entry: the first one stands there.
        Some(e) if e.kind == 3 && e.count <= inline as u64 / 2 => u64::from(u16_at(&e.value, 0)),
        Some(e) if e.kind == 3 => {
            let at = if big {
                u64_at(&e.value, 0)
            } else {
                u64::from(u32_at(&e.value, 0))
            };
            if at > MAX_OFFSET {
                return Err(wrong(format!("tag 258 at byte {at}, beyond any file")));
            }
            let range = ByteRange::From { start: at, len: 2 };
            u64::from(u16_at(&get_range_with_retries(fetcher, url, range)?, 0))
        }
        _ => single(258, Some(1))?,
    };
    let format = match find(339) {
        Some(e) if e.count > 1 => 1,
        _ => single(339, Some(1))?,
    };
    match wanted {
        Wanted::Height if (samples, bits, format) != (1, 32, 3) => {
            return Err(wrong(format!(
                "{samples} samples of {bits} bit (format {format}), not one Float32"
            )));
        }
        Wanted::Colour { .. } if !(3..=4).contains(&samples) || bits != 8 || format != 1 => {
            return Err(wrong(format!(
                "{samples} samples of {bits} bit (format {format}), not three or four of 8 bit"
            )));
        }
        _ => {}
    }
    let compression = single(259, Some(1))?;
    if !matches!(compression, 5 | 8 | 32946) {
        return Err(wrong(format!(
            "compression {compression}, not LZW or Deflate"
        )));
    }
    if single(284, Some(1))? != 1 {
        return Err(wrong("planes stored apart".into()));
    }
    let predictor = single(317, Some(1))?;
    let highest = match wanted {
        Wanted::Height => 3,
        Wanted::Colour { .. } => 2,
    };
    if !(1..=highest).contains(&predictor) {
        return Err(wrong(format!("predictor {predictor}")));
    }
    let too_large = |v: u64| v == 0 || v > u64::from(u32::MAX);
    if too_large(width) || too_large(height) || too_large(block_width) || too_large(block_height) {
        return Err(wrong(format!(
            "{width} x {height} px in blocks of {block_width} x {block_height}"
        )));
    }
    // The values that lie outside their entries, read in one range where they lie close.
    let wanted = [324, 325, 33550, 33922, 42112];
    let outside: Vec<(u16, u64, u64)> = entries
        .iter()
        .filter(|e| wanted.contains(&e.tag))
        .filter_map(|e| {
            let len = type_size(e.kind).checked_mul(e.count)?;
            (len > inline as u64).then(|| {
                let at = if big {
                    u64_at(&e.value, 0)
                } else {
                    u64::from(u32_at(&e.value, 0))
                };
                (e.tag, at, len)
            })
        })
        .collect();
    if let Some((tag, _, len)) = outside.iter().find(|(_, _, len)| *len > MAX_ARRAY_BYTES) {
        return Err(wrong(format!("tag {tag} with {len} bytes")));
    }
    if let Some((tag, at, _)) = outside.iter().find(|(_, at, _)| *at > MAX_OFFSET) {
        return Err(wrong(format!("tag {tag} at byte {at}, beyond any file")));
    }
    let mut arrays: Vec<(u16, Vec<u8>)> = Vec::new();
    if let (Some(start), Some(end)) = (
        outside.iter().map(|(_, at, _)| *at).min(),
        outside.iter().map(|(_, at, len)| at + len).max(),
    ) {
        if end - start <= ARRAYS_IN_ONE_RANGE {
            let span = get_range_with_retries(
                fetcher,
                url,
                ByteRange::From {
                    start,
                    len: end - start,
                },
            )?;
            for (tag, at, len) in &outside {
                let from = (at - start) as usize;
                arrays.push((*tag, span[from..from + *len as usize].to_vec()));
            }
        } else {
            for (tag, at, len) in &outside {
                let bytes = get_range_with_retries(
                    fetcher,
                    url,
                    ByteRange::From {
                        start: *at,
                        len: *len,
                    },
                )?;
                arrays.push((*tag, bytes));
            }
        }
    }
    // The bytes of the values of `tag`: inside its entry or read above.
    let bytes_of = |tag: u16| -> Option<Vec<u8>> {
        let e = find(tag)?;
        match arrays.iter().find(|(t, _)| *t == tag) {
            Some((_, bytes)) => Some(bytes.clone()),
            None => {
                let len = (type_size(e.kind) * e.count).min(inline as u64) as usize;
                Some(e.value[..len].to_vec())
            }
        }
    };
    let integers = |tag: u16| -> Result<Vec<u64>, LayoutError> {
        let e = find(tag).ok_or_else(|| wrong(format!("no tag {tag}")))?;
        let bytes = bytes_of(tag).unwrap_or_default();
        match e.kind {
            3 => Ok(bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u64::from(u16_at(b, 0)))
                .collect()),
            4 => Ok(bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u64::from(u32_at(b, 0)))
                .collect()),
            16 => Ok(bytes
                .as_chunks::<8>()
                .0
                .iter()
                .map(|b| u64_at(b, 0))
                .collect()),
            kind => Err(wrong(format!("tag {tag} of type {kind}"))),
        }
    };
    let doubles = |tag: u16| -> Result<Vec<f64>, LayoutError> {
        let bytes = bytes_of(tag).ok_or_else(|| wrong(format!("no tag {tag}")))?;
        Ok(bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| {
                if little {
                    f64::from_le_bytes(*b)
                } else {
                    f64::from_be_bytes(*b)
                }
            })
            .collect())
    };
    let (offsets, counts) = (integers(324)?, integers(325)?);
    if let Some(i) = offsets
        .iter()
        .zip(&counts)
        .position(|(at, len)| *at > MAX_OFFSET || *len > MAX_OFFSET)
    {
        return Err(wrong(format!(
            "block {i} at byte {} with {} bytes, beyond any file",
            offsets[i], counts[i]
        )));
    }
    let blocks = width.div_ceil(block_width) * height.div_ceil(block_height);
    if offsets.len() as u64 != blocks || counts.len() as u64 != blocks {
        return Err(wrong(format!(
            "{} offsets and {} byte counts for {blocks} blocks",
            offsets.len(),
            counts.len()
        )));
    }
    let (pixel, west, north) = if placed {
        let (scale, tiepoint) = (doubles(33550)?, doubles(33922)?);
        // As `decode_float_tiff` does, but for the raster type: the GeoKeys are not read here,
        // so a file of points (GTRasterType 2) is taken as one of areas.
        match crate::float_tiff::corner(&scale, &tiepoint, 0.0) {
            Ok(corner) => corner,
            Err(message) => return Err(wrong(message)),
        }
    } else {
        (0.0, 0.0, 0.0)
    };
    let metadata = bytes_of(42112).map(|bytes| {
        String::from_utf8_lossy(&bytes)
            .trim_end_matches('\0')
            .to_string()
    });
    let found = TiledTiff {
        width: width as u32,
        height: height as u32,
        block_width: block_width as u32,
        block_height: block_height as u32,
        west,
        north,
        pixel,
        metadata,
        offsets,
        counts,
        compression: compression as u16,
        predictor: predictor as u16,
        little,
        samples: samples as u16,
    };
    Ok((found, next))
}

/// The pixels of `blocks` of the TIFF at `url` (each `block_width` × `block_height`, padding
/// included, NoData as `NaN`), sorted by block. Blocks that lie one after the other in the file
/// are read in one range.
pub fn read_blocks(
    fetcher: &dyn Fetcher,
    url: &str,
    layout: &TiledTiff,
    blocks: &[usize],
) -> Result<Vec<(usize, Vec<f32>)>, FetchError> {
    read_with(fetcher, url, layout, blocks, |chunk| {
        decode_block(
            chunk,
            layout.compression,
            layout.block_width,
            layout.block_height,
            layout.predictor,
            layout.little,
        )
    })
}

/// [`read_blocks`] for a colour image of [`read_colour_layout`]: the pixels of each block as red,
/// green and blue, three bytes a pixel.
pub fn read_colour_blocks(
    fetcher: &dyn Fetcher,
    url: &str,
    layout: &TiledTiff,
    blocks: &[usize],
) -> Result<Vec<(usize, Vec<u8>)>, FetchError> {
    read_with(fetcher, url, layout, blocks, |chunk| {
        decode_colour_block(chunk, layout)
    })
}

/// One Deflate or LZW block of 8-bit samples as red, green and blue.
fn decode_colour_block(compressed: &[u8], layout: &TiledTiff) -> Result<Vec<u8>, String> {
    let (width, height) = (layout.block_width, layout.block_height);
    let samples = usize::from(layout.samples);
    if u64::from(width) * u64::from(height) > MAX_COLOUR_PIXELS {
        return Err(format!("a block of {width} x {height} px is too large"));
    }
    let row_bytes = width as usize * samples;
    let mut bytes = decompress(compressed, layout.compression, row_bytes * height as usize)?;
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for row in bytes.chunks_exact_mut(row_bytes) {
        // The horizontal predictor: each sample holds the difference to the one a pixel before.
        if layout.predictor == 2 {
            for i in samples..row.len() {
                row[i] = row[i].wrapping_add(row[i - samples]);
            }
        }
        for pixel in row.chunks_exact(samples) {
            rgb.extend_from_slice(&pixel[..3]);
        }
    }
    Ok(rgb)
}

/// The blocks of `blocks`, read in runs and each decoded by `decode`.
fn read_with<T>(
    fetcher: &dyn Fetcher,
    url: &str,
    layout: &TiledTiff,
    blocks: &[usize],
    decode: impl Fn(&[u8]) -> Result<Vec<T>, String>,
) -> Result<Vec<(usize, Vec<T>)>, FetchError> {
    let wrong = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut wanted: Vec<usize> = blocks.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    if let Some(&i) = wanted.iter().find(|&&i| i >= layout.block_count()) {
        return Err(wrong(format!("no block {i} of {}", layout.block_count())));
    }
    if let Some(&i) = wanted.iter().find(|&&i| layout.counts[i] > MAX_BLOCK_BYTES) {
        return Err(wrong(format!(
            "block {i}: {} bytes are too large",
            layout.counts[i]
        )));
    }
    // Runs of blocks that follow each other in the file.
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for &i in &wanted {
        match runs.last_mut() {
            Some(run)
                if {
                    let last = *run.last().unwrap_or(&i);
                    let start = layout.offsets[run[0]];
                    layout.offsets[last] + layout.counts[last] == layout.offsets[i]
                        && layout.offsets[i] + layout.counts[i] - start <= MAX_RUN_BYTES
                } =>
            {
                run.push(i)
            }
            _ => runs.push(vec![i]),
        }
    }
    let mut out = Vec::with_capacity(wanted.len());
    for run in runs {
        let start = layout.offsets[run[0]];
        let end = run
            .iter()
            .map(|&i| layout.offsets[i] + layout.counts[i])
            .max()
            .unwrap_or(start);
        let bytes = get_range_with_retries(
            fetcher,
            url,
            ByteRange::From {
                start,
                len: end - start,
            },
        )?;
        for i in run {
            let from = (layout.offsets[i] - start) as usize;
            let chunk = &bytes[from..from + layout.counts[i] as usize];
            let values = decode(chunk).map_err(|m| wrong(format!("block {i}: {m}")))?;
            out.push((i, values));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::testing::{tiled_colour_tiff, tiled_float_tiff};
    use std::cell::RefCell;

    const URL: &str = "https://files.example.org/dom/32655_5479_20_DOM.tif";

    /// An image of `width` x `height` pixels of four samples that tell their place apart.
    fn colour_pixels(width: u32, height: u32) -> Vec<u8> {
        (0..height)
            .flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, 7, 200]))
            .collect()
    }

    fn colour_file() -> MapFetcher {
        let grid = GridSpec {
            west: 672_500.0,
            north: 6_582_500.0,
            pixel_size: 0.5,
            width: 8,
            height: 6,
        };
        let file = tiled_colour_tiff(
            &grid,
            4,
            4,
            &[(8, 6, colour_pixels(8, 6)), (4, 3, colour_pixels(4, 3))],
        );
        let fetcher = MapFetcher::default();
        fetcher.insert(URL, file);
        fetcher
    }

    #[test]
    fn a_colour_block_gives_red_green_and_blue_without_the_infrared() {
        let fetcher = colour_file();
        let layout = read_colour_layout(&fetcher, URL, 0).unwrap().unwrap();
        assert_eq!(
            (layout.width, layout.height, layout.grid().pixel_size),
            (8, 6, 0.5)
        );
        let blocks = read_colour_blocks(&fetcher, URL, &layout, &[1]).unwrap();
        let (index, rgb) = &blocks[0];
        assert_eq!(*index, 1);
        assert_eq!(rgb.len(), 4 * 4 * 3);
        // The first pixel of block 1 is column 4, row 0; the last of its first row column 7.
        assert_eq!(&rgb[..3], &[4, 0, 7]);
        assert_eq!(&rgb[9..12], &[7, 0, 7]);
    }

    #[test]
    fn an_overview_takes_the_place_of_the_image_with_larger_cells() {
        let fetcher = colour_file();
        let layout = read_colour_layout(&fetcher, URL, 1).unwrap().unwrap();
        let grid = layout.grid();
        assert_eq!((grid.width, grid.height, grid.pixel_size), (4, 3, 1.0));
        assert_eq!((grid.west, grid.north), (672_500.0, 6_582_500.0));
        // A level the file does not have gives the smallest one it has.
        let deepest = read_colour_layout(&fetcher, URL, 5).unwrap().unwrap();
        assert_eq!(deepest.width, 4);
    }

    #[test]
    fn a_colour_image_is_no_height_model_and_a_height_model_no_colour_image() {
        let fetcher = colour_file();
        let why = read_layout(&fetcher, URL).unwrap().unwrap_err();
        assert!(why.contains("not one Float32"), "{why}");
        let grid = GridSpec {
            west: 0.0,
            north: 4.0,
            pixel_size: 1.0,
            width: 4,
            height: 4,
        };
        let heights = MapFetcher::default();
        heights.insert(URL, tiled_float_tiff(&grid, &[1.0; 16], 4, 1, None));
        let why = read_colour_layout(&heights, URL, 0).unwrap().unwrap_err();
        assert!(why.contains("of 8 bit"), "{why}");
    }

    /// Records every range asked for.
    struct Counting<'a> {
        inner: &'a MapFetcher,
        asked: RefCell<Vec<ByteRange>>,
    }

    impl Fetcher for Counting<'_> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.inner.get(url)
        }

        fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.asked.borrow_mut().push(range);
            self.inner.get_range(url, range)
        }
    }

    /// A server that answers every range with the whole file.
    struct IgnoresRanges<'a>(&'a MapFetcher);

    impl Fetcher for IgnoresRanges<'_> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.0.get(url)
        }

        fn get_range(&self, url: &str, _: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.0.get(url)
        }
    }

    fn grid() -> GridSpec {
        GridSpec {
            west: 655_000.0,
            north: 5_480_000.0,
            pixel_size: 0.2,
            width: 40,
            height: 24,
        }
    }

    fn values(grid: &GridSpec) -> Vec<f32> {
        (0..grid.width * grid.height)
            .map(|i| 300.0 + (i % 89) as f32 * 0.5)
            .collect()
    }

    fn served(metadata: Option<&str>) -> MapFetcher {
        let fetcher = MapFetcher::default();
        let grid = grid();
        let bytes = crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, metadata);
        fetcher.insert(URL, bytes);
        fetcher
    }

    #[test]
    fn the_layout_is_read_from_the_end_of_the_file() {
        let metadata =
            "<GDALMetadata>\n  <Item name=\"BILDFLUG_DATUM\">13.06.2025</Item>\n</GDALMetadata>";
        let server = served(Some(metadata));
        let fetcher = Counting {
            inner: &server,
            asked: RefCell::new(Vec::new()),
        };
        let layout = read_layout(&fetcher, URL).unwrap().unwrap();
        assert_eq!((layout.width, layout.height), (40, 24));
        assert_eq!((layout.block_width, layout.block_height), (16, 16));
        assert_eq!((layout.blocks_across(), layout.block_count()), (3, 6));
        assert_eq!(layout.grid(), grid());
        assert_eq!(
            layout.metadata_item("BILDFLUG_DATUM").as_deref(),
            Some("13.06.2025")
        );
        // The header, the entry count, the entries and one range over the arrays.
        let asked = fetcher.asked.borrow();
        assert_eq!(asked.len(), 4, "{asked:?}");
        assert_eq!(asked[0], ByteRange::From { start: 0, len: 8 });
    }

    #[test]
    fn blocks_in_a_row_are_one_range() {
        let server = served(None);
        let layout = read_layout(&server, URL).unwrap().unwrap();
        let fetcher = Counting {
            inner: &server,
            asked: RefCell::new(Vec::new()),
        };
        // Blocks 0 and 1 lie one after the other; block 5 is the last of the next row.
        let blocks = read_blocks(&fetcher, URL, &layout, &[5, 1, 0]).unwrap();
        assert_eq!(fetcher.asked.borrow().len(), 2);
        let grid = grid();
        let values = values(&grid);
        assert_eq!(
            blocks.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            [0, 1, 5]
        );
        for (i, block) in &blocks {
            let (bx, by) = (*i as u32 % 3, *i as u32 / 3);
            for y in 0..16 {
                for x in 0..16 {
                    let (px, py) = (bx * 16 + x, by * 16 + y);
                    if px < grid.width && py < grid.height {
                        assert_eq!(
                            block[(y * 16 + x) as usize],
                            values[(py * grid.width + px) as usize]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn deflate_blocks_with_the_float_predictor_are_read() {
        let (grid, values) = (grid(), values(&grid()));
        let server = MapFetcher::default();
        let bytes = crate::testing::tiled_float_tiff_with(&grid, &values, 16, 3, None, 8);
        server.insert(URL, bytes);
        let layout = read_layout(&server, URL).unwrap().unwrap();
        let blocks = read_blocks(&server, URL, &layout, &[0, 4]).unwrap();
        assert_eq!(blocks.len(), 2);
        for (i, block) in &blocks {
            let (bx, by) = (*i as u32 % 3, *i as u32 / 3);
            for y in 0..16 {
                for x in 0..16 {
                    let (px, py) = (bx * 16 + x, by * 16 + y);
                    if px < grid.width && py < grid.height {
                        assert_eq!(
                            block[(y * 16 + x) as usize],
                            values[(py * grid.width + px) as usize]
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_strip_tiff_is_refused() {
        let server = MapFetcher::default();
        let grid = grid();
        server.insert(URL, crate::testing::geotiff(&grid, &values(&grid)));
        let error = read_layout(&server, URL).unwrap().unwrap_err();
        assert!(error.contains("not tiled"), "{error}");
    }

    #[test]
    fn an_ignored_range_is_an_error() {
        let server = served(None);
        let error = read_layout(&IgnoresRanges(&server), URL)
            .unwrap_err()
            .to_string();
        assert!(error.contains("asked for 8 bytes from byte 0"), "{error}");
    }

    /// The offset of the IFD entry of `tag` in a little-endian classic TIFF.
    fn entry_at(bytes: &[u8], tag: u16) -> usize {
        let ifd = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let n = u16::from_le_bytes(bytes[ifd..ifd + 2].try_into().unwrap()) as usize;
        (0..n)
            .map(|i| ifd + 2 + i * 12)
            .find(|at| u16::from_le_bytes(bytes[*at..*at + 2].try_into().unwrap()) == tag)
            .unwrap_or_else(|| panic!("no tag {tag}"))
    }

    /// The test file with the inline value of `tag` set to `value`.
    fn with_value(tag: u16, value: u32) -> MapFetcher {
        let grid = grid();
        let mut bytes = crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None);
        let at = entry_at(&bytes, tag);
        let kind = u16::from_le_bytes(bytes[at + 2..at + 4].try_into().unwrap());
        match kind {
            3 => bytes[at + 8..at + 10].copy_from_slice(&(value as u16).to_le_bytes()),
            4 => bytes[at + 8..at + 12].copy_from_slice(&value.to_le_bytes()),
            other => panic!("type {other}"),
        }
        let server = MapFetcher::default();
        server.insert(URL, bytes);
        server
    }

    /// The test file without the entry of `tag`: its number is one no reader knows.
    fn without(tag: u16) -> MapFetcher {
        let grid = grid();
        let mut bytes = crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None);
        let at = entry_at(&bytes, tag);
        bytes[at..at + 2].copy_from_slice(&60_000u16.to_le_bytes());
        let server = MapFetcher::default();
        server.insert(URL, bytes);
        server
    }

    /// A file the reader cannot read by range says what it has instead, so the caller can read
    /// it another way; one that is no TIFF at all says that.
    #[test]
    fn a_tiff_of_another_kind_is_refused_with_what_it_has() {
        let refused = |server: MapFetcher| read_layout(&server, URL).unwrap().unwrap_err();
        let cases: [(MapFetcher, &str); 12] = [
            (with_value(259, 1), "compression 1, not LZW"),
            (with_value(317, 4), "predictor 4"),
            (with_value(317, 0), "predictor 0"),
            (with_value(284, 2), "planes stored apart"),
            (with_value(258, 16), "1 samples of 16 bit (format 3)"),
            (with_value(339, 1), "1 samples of 32 bit (format 1)"),
            (with_value(277, 3), "3 samples of 32 bit"),
            (with_value(256, 0), "0 x 24 px in blocks of 16 x 16"),
            (with_value(323, 0), "40 x 24 px in blocks of 16 x 0"),
            // Taller than the blocks of the file say: more blocks than it has offsets for.
            (
                with_value(257, 48),
                "6 offsets and 6 byte counts for 9 blocks",
            ),
            (without(33922), "no tag 33922"),
            (without(256), "no tag 256"),
        ];
        for (server, expected) in cases {
            let error = refused(server);
            assert!(error.contains(expected), "{expected}: {error}");
        }
        // A tile table of the wrong type is named by its tag and type.
        assert!(refused(with_value_kind(324, 5)).contains("tag 324 of type 5"));
        // No tag of the block size at all, or an empty IFD.
        assert!(refused(without(322)).contains("not tiled"));
        let grid = grid();
        let mut bytes = crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None);
        let ifd = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        bytes[ifd..ifd + 2].copy_from_slice(&0u16.to_le_bytes());
        let server = MapFetcher::default();
        server.insert(URL, bytes.clone());
        assert!(refused(server).contains("an IFD of 0 entries"));
        // The header says what the file is.
        bytes[..4].copy_from_slice(b"GIF8");
        let server = MapFetcher::default();
        server.insert(URL, bytes.clone());
        let error = refused(server);
        assert!(error.contains("not a TIFF"), "{error}");
    }

    /// The blocks under an area: one block, two side by side, two on top of each other, all of
    /// them, and none for an area that misses the image or only touches its edge.
    #[test]
    fn the_blocks_under_an_area_are_those_it_touches() {
        let server = served(None);
        let layout = read_layout(&server, URL).unwrap().unwrap();
        // 3 blocks across, 2 down, each 3.2 m by 3.2 m; the image is 8 m by 4.8 m.
        let area = |min_e: f64, max_e: f64, min_n: f64, max_n: f64| crate::crs::BoundingBox {
            min_e,
            min_n,
            max_e,
            max_n,
        };
        let top = 5_480_000.0;
        assert_eq!(
            layout.blocks_under(&area(655_000.0, 655_008.0, top - 4.8, top)),
            [0, 1, 2, 3, 4, 5]
        );
        assert_eq!(
            layout.blocks_under(&area(655_000.5, 655_001.0, top - 1.0, top - 0.5)),
            [0]
        );
        assert_eq!(
            layout.blocks_under(&area(655_003.0, 655_003.5, top - 1.0, top - 0.5)),
            [0, 1]
        );
        assert_eq!(
            layout.blocks_under(&area(655_000.5, 655_001.0, top - 3.5, top - 2.5)),
            [0, 3]
        );
        assert_eq!(
            layout.blocks_under(&area(655_007.0, 655_007.5, top - 4.0, top - 3.9)),
            [5]
        );
        for outside in [
            area(655_008.0, 655_009.0, top - 4.8, top),
            area(654_990.0, 655_000.0, top - 4.8, top),
            area(655_000.0, 655_008.0, top, top + 1.0),
            area(655_000.0, 655_008.0, top - 6.0, top - 4.8),
        ] {
            assert!(layout.blocks_under(&outside).is_empty(), "{outside:?}");
        }
    }

    /// A BigTIFF is read like the classic file it was made from: the same layout, the same blocks.
    #[test]
    fn a_bigtiff_is_read_like_the_classic_file() {
        let grid = grid();
        let values = values(&grid);
        for compression in [5, 8] {
            let classic = MapFetcher::default();
            let bytes = crate::testing::tiled_float_tiff_with(
                &grid,
                &values,
                16,
                3,
                Some(
                    "<GDALMetadata><Item name=\"BILDFLUG_DATUM\">2023-09-15</Item></GDALMetadata>",
                ),
                compression,
            );
            classic.insert(URL, bytes.clone());
            let big = MapFetcher::default();
            big.insert(URL, crate::testing::to_bigtiff(&bytes));
            let (a, b) = (
                read_layout(&classic, URL).unwrap().unwrap(),
                read_layout(&big, URL).unwrap().unwrap(),
            );
            assert_eq!((a.width, a.height), (b.width, b.height));
            assert_eq!(a.grid().west.to_bits(), b.grid().west.to_bits());
            assert_eq!(a.block_count(), b.block_count());
            assert_eq!(
                b.metadata_item("BILDFLUG_DATUM").as_deref(),
                Some("2023-09-15")
            );
            let bits = |layout: &TiledTiff, server: &MapFetcher| -> Vec<(usize, Vec<u32>)> {
                read_blocks(server, URL, layout, &[0, 4, 5])
                    .unwrap()
                    .into_iter()
                    .map(|(i, v)| (i, v.into_iter().map(f32::to_bits).collect()))
                    .collect()
            };
            assert_eq!(bits(&a, &classic), bits(&b, &big));
        }
    }

    /// The offset of the entry of `tag` in a little-endian BigTIFF made by `to_bigtiff`.
    fn big_entry_at(bytes: &[u8], tag: u16) -> usize {
        let u64_at = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap()) as usize;
        let (ifd, n) = (u64_at(8), u64_at(u64_at(8)));
        (0..n)
            .map(|i| ifd + 8 + i * 20)
            .find(|at| u16::from_le_bytes(bytes[*at..*at + 2].try_into().unwrap()) == tag)
            .unwrap_or_else(|| panic!("no tag {tag}"))
    }

    /// A file that sends the reader beyond any file (a directory, an array or a block at an
    /// offset near `u64::MAX`) is refused with what it says, and does not overflow a sum or
    /// slice out of range.
    #[test]
    fn offsets_beyond_any_file_are_refused_and_do_not_overflow() {
        let grid = grid();
        let good = crate::testing::to_bigtiff(&crate::testing::tiled_float_tiff(
            &grid,
            &values(&grid),
            16,
            3,
            None,
        ));
        let refused = |bytes: Vec<u8>| {
            let server = MapFetcher::default();
            server.insert(URL, bytes);
            read_layout(&server, URL).unwrap().unwrap_err()
        };
        // The directory.
        for at in [u64::MAX, u64::MAX / 2 + 1, u64::MAX - 7] {
            let mut bytes = good.clone();
            bytes[8..16].copy_from_slice(&at.to_le_bytes());
            let error = refused(bytes);
            assert!(error.contains("beyond any file"), "{error}");
        }
        // An array (the pixel scale) that starts near the end of the address space: the sum of its
        // offset and its length would overflow.
        for at in [u64::MAX - 3, u64::MAX / 2 + 1] {
            let mut bytes = good.clone();
            let entry = big_entry_at(&bytes, 33550);
            bytes[entry + 12..entry + 20].copy_from_slice(&at.to_le_bytes());
            let error = refused(bytes);
            assert!(error.contains("tag 33550 at byte"), "{error}");
            assert!(error.contains("beyond any file"), "{error}");
        }
        // The offset of a block: the first, and the last of the six.
        for (block, at) in [(0usize, u64::MAX - 1), (5, u64::MAX / 2 + 1)] {
            let mut bytes = good.clone();
            let entry = big_entry_at(&bytes, 324);
            let array =
                u64::from_le_bytes(bytes[entry + 12..entry + 20].try_into().unwrap()) as usize;
            bytes[array + block * 8..array + block * 8 + 8].copy_from_slice(&at.to_le_bytes());
            let error = refused(bytes);
            assert!(
                error.contains(&format!("block {block} at byte {at}")),
                "{error}"
            );
            assert!(error.contains("beyond any file"), "{error}");
        }
        // The file as it was is still read.
        let server = MapFetcher::default();
        server.insert(URL, good);
        assert!(read_layout(&server, URL).unwrap().is_ok());
    }

    /// A BigTIFF that says it has offsets of another size is refused.
    #[test]
    fn a_bigtiff_with_offsets_of_another_size_is_refused() {
        let grid = grid();
        let mut bytes = crate::testing::to_bigtiff(&crate::testing::tiled_float_tiff(
            &grid,
            &values(&grid),
            16,
            3,
            None,
        ));
        bytes[4] = 4;
        let server = MapFetcher::default();
        server.insert(URL, bytes);
        let error = read_layout(&server, URL).unwrap().unwrap_err();
        assert!(error.contains("offsets of another size"), "{error}");
    }

    /// The test file with the type of the entry of `tag` changed to `kind`.
    fn with_value_kind(tag: u16, kind: u16) -> MapFetcher {
        let grid = grid();
        let mut bytes = crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None);
        let at = entry_at(&bytes, tag);
        bytes[at + 2..at + 4].copy_from_slice(&kind.to_le_bytes());
        let server = MapFetcher::default();
        server.insert(URL, bytes);
        server
    }

    /// Blocks that do not lie one after the other are read apart; a block the file does not
    /// have and a block that does not decode are errors that name the block; the predictor of
    /// the file decides how a row is undone.
    #[test]
    fn blocks_are_read_apart_checked_and_decoded_by_the_predictor() {
        let server = served(None);
        let layout = read_layout(&server, URL).unwrap().unwrap();
        let fetcher = Counting {
            inner: &server,
            asked: RefCell::new(Vec::new()),
        };
        // Blocks 0 and 2 have block 1 between them in the file.
        let blocks = read_blocks(&fetcher, URL, &layout, &[2, 0, 2]).unwrap();
        assert_eq!(fetcher.asked.borrow().len(), 2);
        assert_eq!(blocks.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 2]);
        let error = read_blocks(&server, URL, &layout, &[6]).unwrap_err();
        assert!(error.to_string().contains("no block 6 of 6"), "{error}");
        // A block of garbage is no LZW stream.
        let mut bytes = server.responses.borrow()[URL].clone();
        let start = layout.offsets[3] as usize;
        let end = start + layout.counts[3] as usize;
        bytes[start..end].fill(0xFF);
        let broken = MapFetcher::default();
        broken.insert(URL, bytes);
        let error = read_blocks(&broken, URL, &layout, &[3]).unwrap_err();
        assert!(error.to_string().contains("block 3:"), "{error}");
        assert!(read_blocks(&broken, URL, &layout, &[0, 1]).is_ok());
        // The file without a predictor gives the same pixels as the one with it.
        let grid = grid();
        let plain = MapFetcher::default();
        plain.insert(
            URL,
            crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 1, None),
        );
        let plain_layout = read_layout(&plain, URL).unwrap().unwrap();
        assert_eq!(plain_layout.predictor, 1);
        // NoData is NaN, which is never equal to itself: compare the bits.
        let bits = |blocks: Vec<(usize, Vec<f32>)>| -> Vec<(usize, Vec<u32>)> {
            blocks
                .into_iter()
                .map(|(i, b)| (i, b.into_iter().map(f32::to_bits).collect()))
                .collect()
        };
        let (plain_blocks, blocks) = (
            read_blocks(&plain, URL, &plain_layout, &[0, 4]).unwrap(),
            read_blocks(&server, URL, &layout, &[0, 4]).unwrap(),
        );
        assert!(
            plain_blocks[1].1.iter().any(|z| z.is_nan()),
            "block 4 has padding"
        );
        assert_eq!(bits(plain_blocks), bits(blocks));
    }

    /// A server that answers a range from one file and refuses one beyond its end (no retries).
    struct Ranged(Vec<u8>);

    impl Fetcher for Ranged {
        fn get(&self, _: &str) -> Result<Vec<u8>, FetchError> {
            Ok(self.0.clone())
        }

        fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
            match range {
                ByteRange::From { start, len } => start
                    .checked_add(len)
                    .filter(|end| *end <= self.0.len() as u64)
                    .map(|end| self.0[start as usize..end as usize].to_vec())
                    .ok_or_else(|| FetchError::NotFound(url.to_string())),
                ByteRange::Last(n) => {
                    let n = (n as usize).min(self.0.len());
                    Ok(self.0[self.0.len() - n..].to_vec())
                }
            }
        }
    }

    fn layout_of(bytes: Vec<u8>) -> Result<Result<TiledTiff, String>, FetchError> {
        read_layout(&Ranged(bytes), URL)
    }

    fn classic() -> Vec<u8> {
        let grid = grid();
        crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None)
    }

    /// A grid of one block of 16 × 16 pixels.
    fn one_block() -> Vec<u8> {
        let grid = GridSpec {
            width: 16,
            height: 16,
            ..grid()
        };
        crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None)
    }

    /// The error a file is refused with.
    fn refusal(bytes: Vec<u8>) -> String {
        layout_of(bytes).unwrap().unwrap_err()
    }

    fn set_u16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn set_u32(bytes: &mut [u8], at: usize, value: u32) {
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn set_u64(bytes: &mut [u8], at: usize, value: u64) {
        bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }

    /// A value of an entry is one value of a known type: another type, or several values, are
    /// refused with the tag, the type and the count.
    #[test]
    fn a_single_value_is_one_value_of_a_known_type() {
        // A RATIONAL where a SHORT or LONG belongs.
        for tag in [256, 322] {
            let mut bytes = classic();
            let at = entry_at(&bytes, tag);
            set_u16(&mut bytes, at + 2, 5);
            let error = refusal(bytes);
            assert!(
                error.contains(&format!("tag {tag} of type 5 with 1 values")),
                "{error}"
            );
        }
        // Two values: of a SHORT (322), of a LONG (256).
        for (tag, kind) in [(322, 3), (256, 4)] {
            let mut bytes = classic();
            let at = entry_at(&bytes, tag);
            set_u32(&mut bytes, at + 4, 2);
            let error = refusal(bytes);
            assert!(
                error.contains(&format!("tag {tag} of type {kind} with 2 values")),
                "{error}"
            );
        }
        // A LONG8 is one value of a BigTIFF; with two values it is refused.
        let big = crate::testing::to_bigtiff(&classic());
        let long8 = |count: u64| {
            let mut bytes = big.clone();
            let at = big_entry_at(&bytes, 256);
            set_u16(&mut bytes, at + 2, 16);
            set_u64(&mut bytes, at + 4, count);
            set_u64(&mut bytes, at + 12, 40);
            layout_of(bytes).unwrap()
        };
        assert_eq!(long8(1).unwrap().width, 40);
        let error = long8(2).unwrap_err();
        assert!(
            error.contains("tag 256 of type 16 with 2 values"),
            "{error}"
        );
    }

    /// An image or a block of no pixels, or of more than a `u32` holds, is refused; one of
    /// exactly `u32::MAX` pixels is not (it fails on its block count instead).
    #[test]
    fn the_size_of_the_image_is_checked_without_off_by_one() {
        let error = refusal(with_bytes(256, u32::MAX));
        assert!(
            error.contains("offsets and 6 byte counts for 536870912 blocks"),
            "{error}"
        );
        for (tag, expected) in [
            (322, "40 x 24 px in blocks of 0 x 16"),
            (257, "40 x 0 px in blocks of 16 x 16"),
        ] {
            let error = refusal(with_bytes(tag, 0));
            assert!(error.contains(expected), "{error}");
        }
        let mut big = crate::testing::to_bigtiff(&classic());
        let at = big_entry_at(&big, 256);
        set_u16(&mut big, at + 2, 16);
        set_u64(&mut big, at + 4, 1);
        set_u64(&mut big, at + 12, 1 << 33);
        let error = refusal(big);
        assert!(error.contains("8589934592 x 24 px"), "{error}");
    }

    /// The test file with the value of the inline entry `tag` set (as `with_value` does).
    fn with_bytes(tag: u16, value: u32) -> Vec<u8> {
        let mut bytes = classic();
        let at = entry_at(&bytes, tag);
        match u16::from_le_bytes(bytes[at + 2..at + 4].try_into().unwrap()) {
            3 => set_u16(&mut bytes, at + 8, value as u16),
            _ => set_u32(&mut bytes, at + 8, value),
        }
        bytes
    }

    /// An IFD may have 512 entries, not 513; and a directory at the largest accepted offset is
    /// read from there (and fails on the request, not on the offset).
    #[test]
    fn the_limits_of_the_directory_are_inclusive() {
        let ifd = |bytes: &[u8]| u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let mut bytes = classic();
        let at = ifd(&bytes);
        set_u16(&mut bytes, at, 512);
        assert!(
            layout_of(bytes.clone()).is_err(),
            "the request fails, the count passes"
        );
        set_u16(&mut bytes, at, 513);
        let error = refusal(bytes);
        assert!(error.contains("an IFD of 513 entries"), "{error}");
        let mut big = crate::testing::to_bigtiff(&classic());
        set_u64(&mut big, 8, MAX_OFFSET);
        assert!(layout_of(big).is_err());
    }

    /// An array of exactly the largest size is read (and fails on the request); one byte more is
    /// refused. An array at the largest offset is read from there.
    #[test]
    fn the_limits_of_the_arrays_are_inclusive() {
        let limit = (MAX_ARRAY_BYTES / 4) as u32;
        let mut bytes = classic();
        let at = entry_at(&bytes, 324);
        set_u32(&mut bytes, at + 4, limit);
        assert!(layout_of(bytes.clone()).is_err());
        set_u32(&mut bytes, at + 4, limit + 1);
        let error = refusal(bytes);
        assert!(error.contains("tag 324 with 8388612 bytes"), "{error}");
        let mut big = crate::testing::to_bigtiff(&classic());
        let at = big_entry_at(&big, 33550);
        set_u64(&mut big, at + 12, MAX_OFFSET);
        assert!(layout_of(big).is_err());
    }

    /// GitLab issue 37: as in `float_tiff`, the tiepoint was taken for the corner whatever
    /// pixel it names, and only the scale across was read.
    #[test]
    fn the_corner_follows_the_tied_pixel_and_pixels_must_be_square() {
        // The doubles of a tag of the classic file lie where its entry points.
        let doubles_at = |bytes: &[u8], tag: u16| {
            let entry = entry_at(bytes, tag);
            u32::from_le_bytes(bytes[entry + 8..entry + 12].try_into().unwrap()) as usize
        };
        let set = |bytes: &mut [u8], at: usize, value: f64| {
            bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
        };
        let corner = |bytes: Vec<u8>| {
            let grid = layout_of(bytes).unwrap().unwrap().grid();
            (grid.west, grid.north, grid.pixel_size)
        };
        assert_eq!(corner(classic()), (655_000.0, 5_480_000.0, 0.2));
        // The same image tied at its pixel (10, 5): 2 m east and 1 m south of the corner.
        let mut tied = classic();
        let tie = doubles_at(&tied, 33922);
        for (i, value) in [10.0, 5.0, 0.0, 655_002.0, 5_479_999.0]
            .into_iter()
            .enumerate()
        {
            set(&mut tied, tie + i * 8, value);
        }
        assert_eq!(corner(tied), (655_000.0, 5_480_000.0, 0.2));
        let mut tall = classic();
        let scale = doubles_at(&tall, 33550);
        set(&mut tall, scale + 8, 0.4);
        let error = refusal(tall);
        assert!(error.contains("0.2 x 0.4"), "{error}");
    }

    /// GitLab issue 37: the offset of a BitsPerSample that lies outside its entry was the one
    /// offset of the file without the limit, so the request for it added past the largest
    /// number.
    #[test]
    fn bits_per_sample_beyond_any_file_are_refused() {
        let with = |offset: u64| {
            let mut big = crate::testing::to_bigtiff(&classic());
            let at = big_entry_at(&big, 258);
            // Five values do not fit into the entry: its value is where they lie.
            set_u64(&mut big, at + 4, 5);
            set_u64(&mut big, at + 12, offset);
            layout_of(big)
        };
        for offset in [u64::MAX, u64::MAX - 1, MAX_OFFSET + 1] {
            let error = with(offset).unwrap().unwrap_err();
            assert_eq!(
                error,
                format!("tag 258 at byte {offset}, beyond any file"),
                "{offset}"
            );
        }
        // The largest offset is asked for, and the file ends before it.
        assert!(with(MAX_OFFSET).is_err());
    }

    /// The classic test file with the arrays of the layout moved behind `pad` zero bytes, and
    /// the last of them behind another two megabytes when `apart`.
    fn with_arrays_moved(pad: usize, apart: bool) -> Vec<u8> {
        let mut bytes = classic();
        let moved: Vec<(usize, Vec<u8>)> = [324u16, 325, 33550, 33922]
            .iter()
            .map(|&tag| {
                let at = entry_at(&bytes, tag);
                let kind = u16::from_le_bytes(bytes[at + 2..at + 4].try_into().unwrap());
                let count = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap());
                let from = u32::from_le_bytes(bytes[at + 8..at + 12].try_into().unwrap()) as usize;
                let len = (type_size(kind) * u64::from(count)) as usize;
                (at, bytes[from..from + len].to_vec())
            })
            .collect();
        bytes.resize(bytes.len() + pad, 0);
        for (i, (at, array)) in moved.iter().enumerate() {
            if apart && i == 3 {
                bytes.resize(bytes.len() + 2_000_000, 0);
            }
            let here = bytes.len() as u32;
            set_u32(&mut bytes, at + 8, here);
            bytes.extend(array);
        }
        bytes
    }

    /// Arrays within a megabyte of each other are read in one range, however far into the file
    /// they lie; arrays farther apart are read one by one.
    #[test]
    fn arrays_close_together_are_one_range_and_far_apart_are_not() {
        let asked = |bytes: Vec<u8>| {
            let server = MapFetcher::default();
            server.insert(URL, bytes);
            let fetcher = Counting {
                inner: &server,
                asked: RefCell::new(Vec::new()),
            };
            let layout = read_layout(&fetcher, URL).unwrap().unwrap();
            assert_eq!(layout.block_count(), 6);
            fetcher.asked.borrow().len()
        };
        assert_eq!(asked(with_arrays_moved(600_000, false)), 4);
        assert_eq!(asked(with_arrays_moved(600_000, true)), 7);
    }

    /// An entry of up to four bytes holds its values itself: two SHORT offsets, three bytes of
    /// text (the fourth byte is none of it), and a single block's offset and size.
    #[test]
    fn values_that_fit_in_their_entry_are_read_from_it() {
        // Two blocks, with the offsets and the sizes as two SHORT values each.
        let grid = GridSpec {
            width: 32,
            height: 16,
            ..grid()
        };
        let two = crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None);
        let expected = layout_of(two.clone()).unwrap().unwrap();
        let mut bytes = two;
        for (tag, values) in [(324, &expected.offsets), (325, &expected.counts)] {
            let at = entry_at(&bytes, tag);
            set_u16(&mut bytes, at + 2, 3);
            set_u32(&mut bytes, at + 4, 2);
            set_u16(&mut bytes, at + 8, values[0] as u16);
            set_u16(&mut bytes, at + 10, values[1] as u16);
        }
        let layout = layout_of(bytes).unwrap().unwrap();
        assert_eq!(layout.offsets, expected.offsets);
        assert_eq!(layout.counts, expected.counts);
        // The metadata is the three bytes the entry counts, not the fourth.
        let mut bytes = classic();
        let at = entry_at(&bytes, 262);
        set_u16(&mut bytes, at, 42112);
        set_u16(&mut bytes, at + 2, 2);
        set_u32(&mut bytes, at + 4, 3);
        bytes[at + 8..at + 12].copy_from_slice(b"ab\0X");
        assert_eq!(
            layout_of(bytes).unwrap().unwrap().metadata.as_deref(),
            Some("ab")
        );
    }

    /// One block: its offset and size are single values of exactly the size of an entry, in a
    /// classic TIFF (four bytes) and in a BigTIFF (eight).
    #[test]
    fn a_single_block_is_found_where_the_entry_says() {
        for bytes in [one_block(), crate::testing::to_bigtiff(&one_block())] {
            let layout = layout_of(bytes.clone()).unwrap().unwrap();
            assert_eq!(layout.block_count(), 1);
            let server = MapFetcher::default();
            server.insert(URL, bytes);
            let blocks = read_blocks(&server, URL, &layout, &[0]).unwrap();
            let grid = GridSpec {
                width: 16,
                height: 16,
                ..grid()
            };
            let values = values(&grid);
            assert_eq!(blocks[0].1.len(), values.len());
            assert_eq!(blocks[0].1, values);
        }
    }

    /// An offset or a size of a block may be the largest accepted one, not larger.
    #[test]
    fn a_block_at_the_largest_offset_is_accepted() {
        let big = crate::testing::to_bigtiff(&one_block());
        for tag in [324, 325] {
            let with = |value: u64| {
                let mut bytes = big.clone();
                let at = big_entry_at(&bytes, tag);
                set_u16(&mut bytes, at + 2, 16);
                set_u64(&mut bytes, at + 12, value);
                layout_of(bytes).unwrap()
            };
            let layout = with(MAX_OFFSET).unwrap();
            assert_eq!(layout.block_count(), 1);
            let error = with(MAX_OFFSET + 1).unwrap_err();
            assert!(error.contains("block 0 at byte"), "{error}");
        }
    }

    /// Offsets and sizes are as many as the blocks, each of them.
    #[test]
    fn offsets_and_sizes_are_as_many_as_the_blocks() {
        for (tag, expected) in [
            (324, "5 offsets and 6 byte counts for 6 blocks"),
            (325, "6 offsets and 5 byte counts for 6 blocks"),
        ] {
            let mut bytes = classic();
            let at = entry_at(&bytes, tag);
            set_u32(&mut bytes, at + 4, 5);
            let error = refusal(bytes);
            assert!(error.contains(expected), "{error}");
        }
    }

    /// The test file, byte-swapped to big-endian: header, IFD, entries and arrays (the blocks
    /// stay as they are, so it is good for the layout only). Reads a classic or a BigTIFF.
    fn to_big_endian(little: &[u8]) -> Vec<u8> {
        let big = little[2] == b'+';
        let read = |at: usize, n: usize| -> u64 {
            let mut word = [0u8; 8];
            word[..n].copy_from_slice(&little[at..at + n]);
            u64::from_le_bytes(word)
        };
        let mut out = little.to_vec();
        let mut swap = |at: usize, n: usize| out[at..at + n].reverse();
        let (offset_len, count_len, entry_len) = if big { (8, 8, 20) } else { (4, 2, 12) };
        let ifd = if big { read(8, 8) } else { read(4, 4) } as usize;
        if big {
            swap(4, 2);
            swap(8, 8);
        } else {
            swap(4, 4);
        }
        let n = read(ifd, count_len) as usize;
        swap(ifd, count_len);
        for i in 0..n {
            let at = ifd + count_len + i * entry_len;
            let kind = read(at + 2, 2) as u16;
            let count = read(at + 4, if big { 8 } else { 4 }) as usize;
            let size = type_size(kind).max(1) as usize;
            swap(at, 2);
            swap(at + 2, 2);
            swap(at + 4, if big { 8 } else { 4 });
            let value = at + 4 + if big { 8 } else { 4 };
            if size * count <= offset_len {
                for j in 0..count {
                    swap(value + j * size, size);
                }
            } else {
                let from = read(value, offset_len) as usize;
                swap(value, offset_len);
                for j in 0..count {
                    swap(from + j * size, size);
                }
            }
        }
        let magic = if big { b'+' } else { b'*' };
        out[..4].copy_from_slice(&[b'M', b'M', 0, magic]);
        out
    }

    /// A big-endian TIFF and BigTIFF are read like the little-endian file they were made from.
    #[test]
    fn a_big_endian_file_is_read_like_the_little_endian_one() {
        let grid = grid();
        let little = crate::testing::tiled_float_tiff(
            &grid,
            &values(&grid),
            16,
            3,
            Some("<GDALMetadata><Item name=\"BILDFLUG_DATUM\">2023-09-15</Item></GDALMetadata>"),
        );
        let expected = layout_of(little.clone()).unwrap().unwrap();
        assert!(expected.little);
        for bytes in [
            to_big_endian(&little),
            to_big_endian(&crate::testing::to_bigtiff(&little)),
        ] {
            let layout = layout_of(bytes).unwrap().unwrap();
            assert!(!layout.little);
            assert_eq!(
                (layout.width, layout.height),
                (expected.width, expected.height)
            );
            assert_eq!(layout.grid(), expected.grid());
            assert_eq!(layout.offsets.len(), expected.offsets.len());
            assert_eq!(layout.counts.len(), expected.counts.len());
            assert_eq!(
                layout.metadata_item("BILDFLUG_DATUM").as_deref(),
                Some("2023-09-15")
            );
        }
    }

    /// A SHORT above 255 survives the BigTIFF made from a classic file.
    #[test]
    fn a_bigtiff_keeps_the_short_values_above_255() {
        let grid = grid();
        let classic = crate::testing::tiled_float_tiff(&grid, &values(&grid), 256, 3, None);
        let layout = layout_of(crate::testing::to_bigtiff(&classic))
            .unwrap()
            .unwrap();
        assert_eq!((layout.block_width, layout.block_height), (256, 256));
    }

    /// The blocks under an area that ends on the edge of a block, or reaches past the image, with
    /// blocks of 8 m (all values exact in binary).
    #[test]
    fn the_blocks_under_an_area_are_clamped_and_end_on_block_edges() {
        let grid = GridSpec {
            west: 655_000.0,
            north: 5_480_000.0,
            pixel_size: 0.5,
            width: 40,
            height: 24,
        };
        let top = 5_480_000.0;
        let server = MapFetcher::default();
        server.insert(
            URL,
            crate::testing::tiled_float_tiff(&grid, &values(&grid), 16, 3, None),
        );
        let layout = read_layout(&server, URL).unwrap().unwrap();
        let area = |min_e: f64, max_e: f64, min_n: f64, max_n: f64| crate::crs::BoundingBox {
            min_e,
            min_n,
            max_e,
            max_n,
        };
        // Up to the edge of the first block, not into the next.
        assert_eq!(
            layout.blocks_under(&area(655_000.5, 655_008.0, top - 4.0, top - 1.0)),
            [0]
        );
        assert_eq!(
            layout.blocks_under(&area(655_000.5, 655_001.0, top - 8.0, top - 1.0)),
            [0]
        );
        // Past the image on every side: the blocks it has, no more.
        assert_eq!(
            layout.blocks_under(&area(654_000.0, 656_000.0, top - 100.0, top + 100.0)),
            [0, 1, 2, 3, 4, 5]
        );
    }

    /// The colour file with the entry of `tag` rewritten as `entry` (tag, type, count).
    fn colour_entry(tag: u16, entry: (u16, u16, u32), value: Option<u32>) -> MapFetcher {
        let mut bytes = colour_file().get(URL).unwrap();
        let at = entry_at(&bytes, tag);
        set_u16(&mut bytes, at, entry.0);
        set_u16(&mut bytes, at + 2, entry.1);
        set_u32(&mut bytes, at + 4, entry.2);
        if let Some(value) = value {
            set_u32(&mut bytes, at + 8, value);
        }
        let server = MapFetcher::default();
        server.insert(URL, bytes);
        server
    }

    #[test]
    fn bits_per_sample_of_another_type_are_refused() {
        let why = read_colour_layout(&colour_entry(258, (258, 4, 4), None), URL, 0)
            .unwrap()
            .unwrap_err();
        assert!(why.contains("tag 258 of type 4"), "{why}");
    }

    #[test]
    fn a_sample_format_for_each_sample_is_read_as_integers() {
        // The entry of the planar configuration becomes a sample format with four values.
        let layout = read_colour_layout(&colour_entry(284, (339, 3, 4), None), URL, 0)
            .unwrap()
            .map(|l| l.width);
        assert_eq!(layout, Ok(8));
    }

    #[test]
    fn a_colour_block_beyond_the_limit_is_refused_and_one_at_it_is_not() {
        let fetcher = colour_file();
        let mut layout = read_colour_layout(&fetcher, URL, 0).unwrap().unwrap();
        let mut why = |width, height| {
            (layout.block_width, layout.block_height) = (width, height);
            decode_colour_block(&[], &layout).unwrap_err()
        };
        assert!(!why(4096, 4096).contains("too large"));
        assert!(why(4096, 4097).contains("too large"));
    }

    #[test]
    fn every_block_of_a_colour_image_holds_its_own_pixels() {
        let fetcher = colour_file();
        let layout = read_colour_layout(&fetcher, URL, 0).unwrap().unwrap();
        for (index, rgb) in read_colour_blocks(&fetcher, URL, &layout, &[0, 1, 2, 3]).unwrap() {
            let (bx, by) = (index % 2, index / 2);
            for y in 0..4 {
                for x in 0..4 {
                    let (px, py) = (bx * 4 + x, by * 4 + y);
                    let want = if py < 6 {
                        [px as u8, py as u8, 7]
                    } else {
                        [0; 3]
                    };
                    let at = (y * 4 + x) * 3;
                    assert_eq!(&rgb[at..at + 3], &want, "block {index} ({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn colour_samples_of_another_number_size_or_format_are_refused() {
        for (fetcher, what) in [
            (colour_entry(277, (277, 3, 1), Some(5)), "5 samples"),
            (colour_entry(258, (258, 3, 1), Some(16)), "16 bit"),
            (colour_entry(284, (339, 3, 1), Some(3)), "format 3"),
        ] {
            let why = read_colour_layout(&fetcher, URL, 0).unwrap().unwrap_err();
            assert!(why.contains(what), "{why}");
        }
    }

    #[test]
    fn an_image_of_three_samples_that_ends_inside_a_block_is_read_and_padded() {
        let grid = GridSpec {
            west: 0.0,
            north: 5.0,
            pixel_size: 1.0,
            width: 6,
            height: 5,
        };
        let pixels: Vec<u8> = (0..5u8)
            .flat_map(|y| (0..6u8).flat_map(move |x| [x + 1, y + 1, 7]))
            .collect();
        let fetcher = MapFetcher::default();
        fetcher.insert(URL, tiled_colour_tiff(&grid, 3, 4, &[(6, 5, pixels)]));
        let layout = read_colour_layout(&fetcher, URL, 0).unwrap().unwrap();
        for (index, rgb) in read_colour_blocks(&fetcher, URL, &layout, &[0, 1, 2, 3]).unwrap() {
            for y in 0..4 {
                for x in 0..4 {
                    let (px, py) = (index % 2 * 4 + x, index / 2 * 4 + y);
                    let want = if px < 6 && py < 5 {
                        [px as u8 + 1, py as u8 + 1, 7]
                    } else {
                        [0; 3]
                    };
                    let at = (y * 4 + x) * 3;
                    assert_eq!(&rgb[at..at + 3], &want, "block {index} ({x}, {y})");
                }
            }
        }
    }
}
