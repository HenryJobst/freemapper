// SPDX-License-Identifier: AGPL-3.0-or-later

//! Float32 GeoTIFF height models: reading (ModelTiepoint and ModelPixelScale, strips or tiles,
//! with a lenient LZW fallback) and writing (with a world file, or with GeoTIFF tags for caching).

use std::path::Path;

use crate::crs::BoundingBox;
use crate::fetch::{FetchError, write_inside};
use crate::raster::{GridSpec, Raster};

/// A Float32 (or Float64) GeoTIFF (a WCS answer, a tile) as a raster; its grid comes from ModelTiepoint and
/// ModelPixelScale (the 25832 answers carry no GeoKeys). NoData (−9999) becomes `NaN`.
/// Striped and tiled (LVermGeo SH: 256 px tiles) TIFFs are read.
pub fn decode_float_tiff(bytes: &[u8]) -> Result<Raster<f32>, String> {
    decode_float_tiff_from(std::io::Cursor::new(bytes))
}

/// [`decode_float_tiff`] for an answer of a service nobody looked at before: besides −9999,
/// the value the file declares in the tag GDAL_NODATA (42113) and `nodata`, if given, become
/// `NaN` too. GeoServer marks cells without data with the largest float, others with 0.
pub fn decode_float_tiff_nodata(bytes: &[u8], nodata: Option<f32>) -> Result<Raster<f32>, String> {
    let declared = tiff::decoder::Decoder::new(std::io::Cursor::new(bytes))
        .ok()
        .and_then(|mut decoder| {
            decoder
                .get_tag_ascii_string(tiff::tags::Tag::GdalNodata)
                .ok()
        })
        .and_then(|text| text.trim().trim_end_matches('\0').parse::<f64>().ok())
        .map(|value| value as f32);
    let mut raster = decode_float_tiff(bytes)?;
    for value in [declared, nodata].into_iter().flatten() {
        for z in &mut raster.data {
            if *z == value {
                *z = f32::NAN;
            }
        }
    }
    Ok(raster)
}

/// [`decode_float_tiff`] from a reader, so a large file is never held as bytes besides its
/// pixels.
pub fn decode_float_tiff_from(
    reader: impl std::io::Read + std::io::Seek,
) -> Result<Raster<f32>, String> {
    use tiff::tags::Tag;
    let error = |e: tiff::TiffError| e.to_string();
    let mut decoder = tiff::decoder::Decoder::new(reader).map_err(error)?;
    let (width, height) = decoder.dimensions().map_err(error)?;
    let grid = geo_grid(&mut decoder, width, height)?;
    let values = match decoder.read_image() {
        Ok(tiff::decoder::DecodingResult::F32(values)) => values,
        // UrbIS (Brussels) answers in 64 bits; a height needs no more than 32.
        Ok(tiff::decoder::DecodingResult::F64(values)) => {
            values.into_iter().map(|z| z as f32).collect()
        }
        Ok(_) => return Err("height model is not 32-bit or 64-bit float".to_string()),
        // `tiff` 0.11.3 refuses some complete LZW chunks ("no lzw end code found", seen on
        // LVermGeo SH edge tiles); read those like libtiff does.
        Err(tiff::TiffError::IoError(e))
            if e.kind() == std::io::ErrorKind::UnexpectedEof
                && decoder
                    .find_tag_unsigned::<u16>(Tag::Compression)
                    .ok()
                    .flatten()
                    == Some(LZW) =>
        {
            lenient_lzw_values(&mut decoder, width, height)?
        }
        Err(e) => return Err(error(e)),
    };
    // A file with two bands gives twice the values, and each row would begin in another band.
    if values.len() as u64 != u64::from(width) * u64::from(height) {
        return Err(format!(
            "{} samples in an image of {width} x {height} px",
            values.len()
        ));
    }
    Ok(Raster {
        grid,
        data: values
            .into_iter()
            .map(|z| if z < NODATA_BELOW { f32::NAN } else { z })
            .collect(),
    })
}

/// The part of a Float32 (or Float64) GeoTIFF under `area` (in the CRS of the file), on the pixels
/// of the file; `None` when the area misses it. Only the strips or tiles under the area are read,
/// so the file may be far larger than memory.
pub fn decode_float_tiff_under(
    reader: impl std::io::Read + std::io::Seek,
    area: &BoundingBox,
) -> Result<Option<Raster<f32>>, String> {
    use tiff::decoder::DecodingResult;
    use tiff::tags::Tag;
    let error = |e: tiff::TiffError| e.to_string();
    let mut decoder = tiff::decoder::Decoder::new(reader).map_err(error)?;
    let (width, height) = decoder.dimensions().map_err(error)?;
    let whole = geo_grid(&mut decoder, width, height)?;
    let px = whole.pixel_size;
    // Pixels from the west or north edge; a float outside the range of u32 saturates.
    let first = |metres: f64| (metres / px).floor().max(0.0) as u32;
    let end = |metres: f64, size: u32| ((metres / px).ceil().max(0.0) as u32).min(size);
    let (left, right) = (
        first(area.min_e - whole.west),
        end(area.max_e - whole.west, width),
    );
    let (top, bottom) = (
        first(whole.north - area.max_n),
        end(whole.north - area.min_n, height),
    );
    if left >= right || top >= bottom {
        return Ok(None);
    }
    let grid = GridSpec {
        west: whole.west + f64::from(left) * px,
        north: whole.north - f64::from(top) * px,
        pixel_size: px,
        width: right - left,
        height: bottom - top,
    };
    if too_many_pixels(grid.width, grid.height) {
        return Err(format!("{} x {} px are too large", grid.width, grid.height));
    }
    let mut out = Raster::filled(grid, f32::NAN);
    // Copies the pixels of `values`, a block with its corner at (`x0`, `y0`), that lie in the part.
    let mut lay = |values: &[f32], x0: u32, y0: u32, w: u32, h: u32| {
        let (from, to) = (x0.max(left), (x0 + w).min(right));
        for y in y0.max(top)..(y0 + h).min(bottom) {
            for x in from..to {
                let z = values[(y - y0) as usize * w as usize + (x - x0) as usize];
                out.set(
                    x - left,
                    y - top,
                    if z < NODATA_BELOW { f32::NAN } else { z },
                );
            }
        }
    };
    let (block_w, block_h) = decoder.chunk_dimensions();
    if block_w == 0 || block_h == 0 {
        return Err(format!("blocks of {block_w} x {block_h} px"));
    }
    let across = width.div_ceil(block_w);
    for by in top / block_h..=(bottom - 1) / block_h {
        for bx in left / block_w..=(right - 1) / block_w {
            let index = by * across + bx;
            let (w, h) = decoder.chunk_data_dimensions(index);
            let values = match decoder.read_chunk(index) {
                Ok(DecodingResult::F32(values)) => values,
                Ok(DecodingResult::F64(values)) => values.into_iter().map(|z| z as f32).collect(),
                Ok(_) => return Err("height model is not 32-bit or 64-bit float".to_string()),
                // As in `decode_float_tiff_from`.
                Err(tiff::TiffError::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof
                        && decoder
                            .find_tag_unsigned::<u16>(Tag::Compression)
                            .ok()
                            .flatten()
                            == Some(LZW) =>
                {
                    let values = lenient_lzw_values(&mut decoder, width, height)?;
                    lay(&values, 0, 0, width, height);
                    return Ok(Some(out));
                }
                Err(e) => return Err(error(e)),
            };
            if values.len() != w as usize * h as usize {
                return Err(format!(
                    "{} samples in a block of {w} x {h} px",
                    values.len()
                ));
            }
            lay(&values, bx * block_w, by * block_h, w, h);
        }
    }
    Ok(Some(out))
}

/// The grid a GeoTIFF names: tiepoint and pixel scale, or the transformation matrix some servers
/// write instead (UrbIS). The tiepoint may name any pixel of the image. Pixels that are not
/// square and an image that is not north-up are refused: a raster here has one pixel size.
/// Where the GeoKeys say that a pixel is a point, the tiepoint is the centre of its pixel.
fn geo_grid<R: std::io::Read + std::io::Seek>(
    decoder: &mut tiff::decoder::Decoder<R>,
    width: u32,
    height: u32,
) -> Result<GridSpec, String> {
    use tiff::tags::Tag;
    let (scale, tiepoint) = match (
        decoder.get_tag_f64_vec(Tag::ModelPixelScaleTag),
        decoder.get_tag_f64_vec(Tag::ModelTiepointTag),
    ) {
        (Ok(scale), Ok(tiepoint)) => (scale, tiepoint),
        // The matrix as a scale and a tiepoint at the first pixel.
        _ => match decoder
            .get_tag_f64_vec(Tag::Unknown(MODEL_TRANSFORMATION))
            .ok()
            .as_deref()
        {
            Some(&[across, 0.0, 0.0, x, 0.0, down, 0.0, y, ..]) => {
                (vec![across, -down], vec![0.0, 0.0, 0.0, x, y])
            }
            _ => return Err("GeoTIFF without tiepoint or pixel scale".to_string()),
        },
    };
    // GTRasterTypeGeoKey 2 (RasterPixelIsPoint): the tiepoint is the centre of its pixel.
    let centre = if raster_is_points(decoder) { 0.5 } else { 0.0 };
    let (pixel, west, north) = corner(&scale, &tiepoint, centre)?;
    Ok(GridSpec {
        west,
        north,
        pixel_size: pixel,
        width,
        height,
    })
}

/// The pixel size and the north-west corner of an image from its ModelPixelScale and
/// ModelTiepoint. The tiepoint may name any pixel; `centre` is 0.5 where it names the centre of
/// that pixel and 0 where it names its corner.
pub(crate) fn corner(
    scale: &[f64],
    tiepoint: &[f64],
    centre: f64,
) -> Result<(f64, f64, f64), String> {
    let (&[across, down, ..], &[i, j, _, x, y, ..]) = (scale, tiepoint) else {
        return Err("GeoTIFF without tiepoint or pixel scale".to_string());
    };
    // A float written twice may differ in its last digits; another size differs by more.
    let square = across > 0.0 && (across - down).abs() <= across * 1e-9;
    if !square || ![i, j, x, y].iter().all(|v| v.is_finite()) {
        return Err(format!(
            "GeoTIFF with pixels of {across} x {down}, not square and north-up"
        ));
    }
    // Tiepoints may carry float noise (LGV: 564999.9999999999); round to millimetres.
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    Ok((
        across,
        mm(x - (i + centre) * across),
        mm(y + (j + centre) * across),
    ))
}

/// Whether the GeoKeys of the file name its raster type as points (GTRasterTypeGeoKey 1025
/// with the value 2). A file without the key holds areas.
fn raster_is_points<R: std::io::Read + std::io::Seek>(
    decoder: &mut tiff::decoder::Decoder<R>,
) -> bool {
    const RASTER_TYPE: u16 = 1025;
    const POINTS: u16 = 2;
    decoder
        .get_tag_u16_vec(tiff::tags::Tag::GeoKeyDirectoryTag)
        .ok()
        .and_then(|keys| {
            // A header of four shorts, then four shorts a key: id, location, count, value.
            keys.get(4..)?
                .as_chunks::<4>()
                .0
                .iter()
                .find(|key| key[0] == RASTER_TYPE && key[1] == 0)
                .map(|key| key[3] == POINTS)
        })
        .unwrap_or(false)
}

/// The grid of a GeoTIFF without its pixels, to tell which of many files lie under an area.
pub fn tiff_grid(reader: impl std::io::Read + std::io::Seek) -> Result<GridSpec, String> {
    let mut decoder = tiff::decoder::Decoder::new(reader).map_err(|e| e.to_string())?;
    let (width, height) = decoder.dimensions().map_err(|e| e.to_string())?;
    geo_grid(&mut decoder, width, height)
}

/// The GeoTIFF tag ModelTransformation.
const MODEL_TRANSFORMATION: u16 = 34264;

/// TIFF compression 5.
const LZW: u16 = 5;
/// Largest compressed chunk read by [`lenient_lzw_values`] (the `tiff` crate's default limit).
const MAX_CHUNK_BYTES: u64 = 128 * 1024 * 1024;
/// Largest image read by [`lenient_lzw_values`] (the `tiff` crate's default buffer limit).
const MAX_PIXELS: u64 = 256 * 1024 * 1024 / 4;

fn too_many_pixels(width: u32, height: u32) -> bool {
    u64::from(width) * u64::from(height) > MAX_PIXELS
}

/// The Float32 pixels of an LZW TIFF (strips or tiles, predictor 1, 2 or 3) read chunk by chunk
/// with `weezl` like libtiff does: a chunk's data ends at its end code or where it has given
/// all the chunk's bytes, whichever comes first. The chunks must cover the image, and each must
/// give exactly its size.
fn lenient_lzw_values<R: std::io::Read + std::io::Seek>(
    decoder: &mut tiff::decoder::Decoder<R>,
    width: u32,
    height: u32,
) -> Result<Vec<f32>, String> {
    use tiff::decoder::ChunkType;
    use tiff::tags::Tag;
    let error = |e: tiff::TiffError| e.to_string();
    let mut tag = |t: Tag, default: u16| {
        decoder
            .find_tag_unsigned::<u16>(t)
            .map(|v| v.unwrap_or(default))
            .map_err(error)
    };
    let (samples, bits, format, predictor) = (
        tag(Tag::SamplesPerPixel, 1)?,
        tag(Tag::BitsPerSample, 1)?,
        tag(Tag::SampleFormat, 1)?,
        tag(Tag::Predictor, 1)?,
    );
    if (samples, bits, format) != (1, 32, 3) {
        return Err(format!(
            "LZW: {samples} samples of {bits} bit (format {format}), not one Float32"
        ));
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(format!("{width} x {height} px are too large"));
    }
    let tiled = decoder.get_chunk_type() == ChunkType::Tile;
    let (offsets, counts) = if tiled {
        (Tag::TileOffsets, Tag::TileByteCounts)
    } else {
        (Tag::StripOffsets, Tag::StripByteCounts)
    };
    let offsets = decoder.get_tag_u64_vec(offsets).map_err(error)?;
    let counts = decoder.get_tag_u64_vec(counts).map_err(error)?;
    let (chunk_width, chunk_height) = decoder.chunk_dimensions();
    if chunk_width == 0 || chunk_height == 0 || (!tiled && chunk_width != width) {
        return Err(format!("LZW: chunks of {chunk_width} x {chunk_height} px"));
    }
    let (across, down) = (width.div_ceil(chunk_width), height.div_ceil(chunk_height));
    // The image rounded up to whole chunks: a hostile TileWidth/TileLength must not make one
    // chunk larger than the image may be. A strip holds at most the image's rows (and
    // RowsPerStrip = 2^32 - 1 is libtiff's "the whole image in one strip").
    let rows_per_chunk = if tiled {
        chunk_height
    } else {
        chunk_height.min(height)
    };
    let padded = u64::from(across)
        .checked_mul(u64::from(chunk_width))
        .zip(u64::from(down).checked_mul(u64::from(rows_per_chunk)))
        .and_then(|(w, h)| w.checked_mul(h));
    if !padded.is_some_and(|px| px <= MAX_PIXELS) {
        return Err(format!(
            "LZW: tiles of {chunk_width} x {chunk_height} px are too large"
        ));
    }
    let chunks = across as usize * down as usize;
    if offsets.len() != chunks || counts.len() != chunks {
        return Err(format!(
            "LZW: {} offsets and {} byte counts for {chunks} chunks of {width} x {height} px",
            offsets.len(),
            counts.len()
        ));
    }
    let file_len = decoder
        .inner()
        .seek(std::io::SeekFrom::End(0))
        .map_err(|e| format!("LZW: {e}"))?;
    let little = decoder.byte_order() == tiff::tags::ByteOrder::LittleEndian;
    let mut values = vec![f32::NAN; width as usize * height as usize];
    let mut compressed = Vec::new();
    for (i, (&offset, &count)) in offsets.iter().zip(&counts).enumerate() {
        let (cx, cy) = (i as u32 % across, i as u32 / across);
        // A tile is always whole; the last strip holds only the rows left.
        let rows = if tiled {
            chunk_height
        } else {
            chunk_height.min(height - cy * chunk_height)
        };
        if count > MAX_CHUNK_BYTES {
            return Err(format!("LZW chunk {i}: {count} bytes are too large"));
        }
        if !offset.checked_add(count).is_some_and(|end| end <= file_len) {
            return Err(format!(
                "LZW chunk {i}: {count} bytes at {offset} reach past the end of the file \
                 ({file_len} bytes)"
            ));
        }
        compressed.resize(count as usize, 0);
        let reader = decoder.inner();
        reader
            .seek(std::io::SeekFrom::Start(offset))
            .and_then(|_| reader.read_exact(&mut compressed))
            .map_err(|e| format!("LZW chunk {i}: {e}"))?;
        // Bounded by MAX_PIXELS above; checked all the same.
        let row_bytes = (chunk_width as usize)
            .checked_mul(4)
            .ok_or_else(|| format!("LZW chunk {i}: rows too large"))?;
        let expected = row_bytes
            .checked_mul(rows as usize)
            .ok_or_else(|| format!("LZW chunk {i}: too large"))?;
        let mut bytes =
            lzw_decode(&compressed, expected).map_err(|m| format!("LZW chunk {i}: {m}"))?;
        for (y, row) in bytes.chunks_exact_mut(row_bytes).enumerate() {
            let row =
                predicted_row(row, predictor, little).map_err(|m| format!("LZW chunk {i}: {m}"))?;
            let image_y = cy * chunk_height + y as u32;
            if image_y >= height {
                break;
            }
            let x0 = cx * chunk_width;
            let used = chunk_width.min(width - x0) as usize;
            let start = image_y as usize * width as usize + x0 as usize;
            values[start..start + used].copy_from_slice(&row[..used]);
        }
    }
    Ok(values)
}

/// One block of a tiled Float32 TIFF (`width` × `height` px, as stored, padding included):
/// `compressed` decoded (`compression` 5 LZW, 8 or 32946 Deflate), `predictor` undone, NoData as
/// `NaN`. For reading single blocks by range (`tiff_range`).
pub fn decode_block(
    compressed: &[u8],
    compression: u16,
    width: u32,
    height: u32,
    predictor: u16,
    little: bool,
) -> Result<Vec<f32>, String> {
    let row_bytes = (width as usize)
        .checked_mul(4)
        .filter(|_| u64::from(width) * u64::from(height) <= MAX_PIXELS)
        .ok_or_else(|| format!("a block of {width} x {height} px is too large"))?;
    let expected = row_bytes * height as usize;
    let mut bytes = decompress(compressed, compression, expected)?;
    let mut values = Vec::with_capacity(width as usize * height as usize);
    for row in bytes.chunks_exact_mut(row_bytes) {
        values.extend(
            predicted_row(row, predictor, little)?
                .into_iter()
                .map(|z| if z < NODATA_BELOW { f32::NAN } else { z }),
        );
    }
    Ok(values)
}

/// A block with TIFF compression `compression` (LZW or Deflate) as exactly `expected` bytes.
pub(crate) fn decompress(
    input: &[u8],
    compression: u16,
    expected: usize,
) -> Result<Vec<u8>, String> {
    match compression {
        5 => lzw_decode(input, expected),
        8 | 32946 => deflate_decode(input, expected),
        other => Err(format!("compression {other}")),
    }
}

/// The zlib stream `input` (TIFF compression 8, Adobe Deflate) as exactly `expected` bytes.
fn deflate_decode(input: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let out = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(input, expected)
        .map_err(|e| format!("Deflate: {:?}", e.status))?;
    if out.len() != expected {
        return Err(format!(
            "Deflate data for {} of {expected} bytes",
            out.len()
        ));
    }
    Ok(out)
}

/// The TIFF LZW data `input` (MSB first, 8 bit, early size switch) as exactly `expected` bytes,
/// stopping at the end code, at `expected` bytes or at the end of `input`.
fn lzw_decode(input: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut decoder =
        weezl::decode::Configuration::with_tiff_size_switch(weezl::BitOrder::Msb, 8).build();
    let mut out = vec![0; expected];
    let (mut read, mut written) = (0, 0);
    while written < expected {
        let result = decoder.decode_bytes(&input[read..], &mut out[written..]);
        read += result.consumed_in;
        written += result.consumed_out;
        match result.status {
            Ok(weezl::LzwStatus::Done | weezl::LzwStatus::NoProgress) => break,
            Ok(weezl::LzwStatus::Ok) if result.consumed_in + result.consumed_out == 0 => break,
            Ok(weezl::LzwStatus::Ok) => {}
            Err(e) => return Err(format!("LZW: {e}")),
        }
    }
    if written != expected {
        return Err(format!("LZW data for {written} of {expected} bytes"));
    }
    Ok(out)
}

/// One row of Float32 samples as stored (`little` endian) with `predictor` undone: 1 none,
/// 2 horizontal differencing of the 32-bit words, 3 the floating point predictor (byte
/// differencing over the row, the bytes of each sample in planes, most significant first).
fn predicted_row(row: &mut [u8], predictor: u16, little: bool) -> Result<Vec<f32>, String> {
    let word = |b: &[u8; 4]| {
        if little {
            u32::from_le_bytes(*b)
        } else {
            u32::from_be_bytes(*b)
        }
    };
    match predictor {
        1 => Ok(row
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_bits(word(b)))
            .collect()),
        2 => {
            let mut previous = 0u32;
            Ok(row
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| {
                    previous = previous.wrapping_add(word(b));
                    f32::from_bits(previous)
                })
                .collect())
        }
        3 => {
            for i in 1..row.len() {
                row[i] = row[i].wrapping_add(row[i - 1]);
            }
            let n = row.len() / 4;
            Ok((0..n)
                .map(|i| f32::from_be_bytes([row[i], row[n + i], row[2 * n + i], row[3 * n + i]]))
                .collect())
        }
        other => Err(format!("unknown predictor {other}")),
    }
}

/// LVermGeo (and others) mark cells without data with −9999.
const NODATA_BELOW: f32 = -9998.0;
/// Writes `raster` as a Float32 GeoTIFF `out` with its world file (`.tfw`); `source` names the
/// service in an error.
pub fn write_float_raster(
    raster: &Raster<f32>,
    root: &Path,
    out: &Path,
    source: &str,
) -> Result<(), FetchError> {
    let grid = raster.grid;
    let mut tiff = std::io::Cursor::new(Vec::new());
    tiff::encoder::TiffEncoder::new(&mut tiff)
        .and_then(|encoder| {
            encoder
                .with_compression(tiff::encoder::Compression::Lzw)
                .write_image::<tiff::encoder::colortype::Gray32Float>(
                grid.width,
                grid.height,
                &raster.data,
            )
        })
        .map_err(|e| FetchError::Http {
            url: source.to_string(),
            message: e.to_string(),
        })?;
    write_inside(root, out, tiff.get_ref())?;
    write_inside(
        root,
        &out.with_extension("tfw"),
        grid.world_file().as_bytes(),
    )?;
    Ok(())
}

/// The grid of the model [`write_float_raster`] stored at `out` (its world file and TIFF size).
pub fn stored_grid(out: &Path) -> Option<GridSpec> {
    let world = std::fs::read_to_string(out.with_extension("tfw")).ok()?;
    let file = std::fs::File::open(out).ok()?;
    let (width, height) = tiff::decoder::Decoder::new(std::io::BufReader::new(file))
        .ok()?
        .dimensions()
        .ok()?;
    GridSpec::from_world_file(&world, width, height).ok()
}

/// Offline: the model `label` stored at `out` must cover `area`, else the error asks for an
/// online fetch.
pub fn require_stored(out: &Path, area: &BoundingBox, label: &str) -> Result<(), FetchError> {
    let covers = stored_grid(out).is_some_and(|stored| {
        let s = stored.bounds();
        s.min_e <= area.min_e
            && s.min_n <= area.min_n
            && s.max_e >= area.max_e
            && s.max_n >= area.max_n
    });
    if covers {
        return Ok(());
    }
    Err(FetchError::NotStored {
        label: label.to_string(),
        path: out.to_path_buf(),
    })
}

/// The TIFF tag GDAL writes its metadata into, as XML.
const GDAL_METADATA: u16 = 42112;

/// The `<Item name="…">` of the tag GDAL_METADATA (42112) of a TIFF, such as the flight date
/// the LDBV writes into its tiles; `None` when the file is no TIFF or has no such item.
pub fn gdal_metadata_item(bytes: &[u8], name: &str) -> Option<String> {
    let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(bytes)).ok()?;
    let xml = decoder
        .get_tag_ascii_string(tiff::tags::Tag::Unknown(GDAL_METADATA))
        .ok()?;
    let item = &xml[xml.find(&format!("<Item name=\"{name}\""))?..];
    let value = &item[item.find('>')? + 1..];
    Some(value[..value.find("</Item>")?].trim().to_string())
}

/// `raster` as an LZW Float32 GeoTIFF with ModelPixelScale and ModelTiepoint, which
/// [`decode_float_tiff`] reads back (for caching; no world file).
pub fn encode_float_geotiff(raster: &Raster<f32>) -> Result<Vec<u8>, String> {
    encode_described_geotiff(raster, None)
}

/// [`encode_float_geotiff`] with `description` in the tag ImageDescription, which
/// [`tiff_description`] reads back without the pixels: a cache keeps a note about the file in
/// the file, so one rename writes both.
pub fn encode_described_geotiff(
    raster: &Raster<f32>,
    description: Option<&str>,
) -> Result<Vec<u8>, String> {
    use tiff::tags::Tag;
    let grid = raster.grid;
    let mut tiff = std::io::Cursor::new(Vec::new());
    let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff)
        .map_err(|e| e.to_string())?
        .with_compression(tiff::encoder::Compression::Lzw);
    let mut image = encoder
        .new_image::<tiff::encoder::colortype::Gray32Float>(grid.width, grid.height)
        .map_err(|e| e.to_string())?;
    image
        .encoder()
        .write_tag(
            Tag::ModelPixelScaleTag,
            &[grid.pixel_size, grid.pixel_size, 0.0][..],
        )
        .map_err(|e| e.to_string())?;
    image
        .encoder()
        .write_tag(
            Tag::ModelTiepointTag,
            &[0.0, 0.0, 0.0, grid.west, grid.north, 0.0][..],
        )
        .map_err(|e| e.to_string())?;
    if let Some(description) = description {
        image
            .encoder()
            .write_tag(Tag::ImageDescription, description)
            .map_err(|e| e.to_string())?;
    }
    image.write_data(&raster.data).map_err(|e| e.to_string())?;
    Ok(tiff.into_inner())
}

/// The ImageDescription of the TIFF file at `path`, read without its pixels: `Ok(None)` when it
/// has none, an error when the file is no TIFF.
pub fn tiff_description(path: &Path) -> Result<Option<String>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut decoder =
        tiff::decoder::Decoder::new(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
    decoder
        .get_tag_ascii_string(tiff::tags::Tag::ImageDescription)
        .map(Some)
        .or_else(|e| match e {
            tiff::TiffError::FormatError(tiff::TiffFormatError::RequiredTagNotFound(_)) => Ok(None),
            e => Err(e.to_string()),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of `width` × `height` px of 20 cm with its north-west corner at (655 000, 5 480 000).
    fn grid_of(width: u32, height: u32) -> GridSpec {
        GridSpec {
            west: 655_000.0,
            north: 5_480_000.0,
            pixel_size: 0.2,
            width,
            height,
        }
    }

    /// A 64-bit answer with a transformation matrix instead of tiepoint and pixel scale, as the
    /// GeoServer of UrbIS writes it, reads as the same raster in 32 bits.
    #[test]
    fn a_64_bit_answer_with_a_transformation_matrix_is_read() {
        use tiff::tags::Tag;
        let mut bytes = std::io::Cursor::new(Vec::new());
        {
            let mut encoder = tiff::encoder::TiffEncoder::new(&mut bytes).unwrap();
            let mut image = encoder
                .new_image::<tiff::encoder::colortype::Gray64Float>(3, 2)
                .unwrap();
            let matrix = [
                1.0, 0.0, 0.0, 149_000.0, 0.0, -1.0, 0.0, 170_800.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 1.0,
            ];
            image
                .encoder()
                .write_tag(Tag::Unknown(34264), &matrix[..])
                .unwrap();
            image
                .write_data(&[20.5, 21.0, 0.0, 22.25, 23.0, 24.0])
                .unwrap();
        }
        let bytes = bytes.into_inner();
        let grid = tiff_grid(std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(
            (grid.west, grid.north, grid.width, grid.height),
            (149_000.0, 170_800.0, 3, 2)
        );
        let raster = decode_float_tiff(&bytes).unwrap();
        assert_eq!(
            (raster.grid.west, raster.grid.north, raster.grid.pixel_size),
            (149_000.0, 170_800.0, 1.0)
        );
        assert_eq!((raster.grid.width, raster.grid.height), (3, 2));
        assert_eq!(raster.get(0, 0), 20.5);
        assert_eq!(raster.get(2, 1), 24.0);
    }

    /// A Float32 TIFF of 3 x 2 px that carries the tags `write` adds.
    fn tagged(write: impl Fn(&mut dyn FnMut(tiff::tags::Tag, Tagged))) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        {
            let mut encoder = tiff::encoder::TiffEncoder::new(&mut bytes).unwrap();
            let mut image = encoder
                .new_image::<tiff::encoder::colortype::Gray32Float>(3, 2)
                .unwrap();
            write(&mut |tag, value| match value {
                Tagged::Doubles(values) => image.encoder().write_tag(tag, values).unwrap(),
                Tagged::Shorts(values) => image.encoder().write_tag(tag, values).unwrap(),
            });
            image
                .write_data(&[20.5, 21.0, 0.0, 22.25, 23.0, 24.0])
                .unwrap();
        }
        bytes.into_inner()
    }

    enum Tagged {
        Doubles(&'static [f64]),
        Shorts(&'static [u16]),
    }

    /// The corner (west, north) and the pixel size `tiff_grid` reads from a file.
    fn corner_of(bytes: &[u8]) -> Result<(f64, f64, f64), String> {
        tiff_grid(std::io::Cursor::new(bytes)).map(|g| (g.west, g.north, g.pixel_size))
    }

    /// GitLab issue 37: the tiepoint was taken for the corner of the image whatever pixel it
    /// names, so a file tied at another pixel lay off by that many pixels.
    #[test]
    fn a_tiepoint_at_another_pixel_gives_the_same_corner() {
        use tiff::tags::Tag;
        let at_corner = tagged(|tag| {
            tag(Tag::ModelPixelScaleTag, Tagged::Doubles(&[2.0, 2.0, 0.0]));
            tag(
                Tag::ModelTiepointTag,
                Tagged::Doubles(&[0.0, 0.0, 0.0, 500_000.0, 5_600_000.0, 0.0]),
            );
        });
        assert_eq!(corner_of(&at_corner), Ok((500_000.0, 5_600_000.0, 2.0)));
        // The same image tied at its pixel (3, 2), its south-east corner.
        let at_end = tagged(|tag| {
            tag(Tag::ModelPixelScaleTag, Tagged::Doubles(&[2.0, 2.0, 0.0]));
            tag(
                Tag::ModelTiepointTag,
                Tagged::Doubles(&[3.0, 2.0, 0.0, 500_006.0, 5_599_996.0, 0.0]),
            );
        });
        assert_eq!(corner_of(&at_end), Ok((500_000.0, 5_600_000.0, 2.0)));
    }

    /// GitLab issue 37: only the scale across was read, so a file with other pixels down was
    /// read as square pixels and stretched.
    #[test]
    fn pixels_that_are_not_square_are_refused() {
        use tiff::tags::Tag;
        let tall = tagged(|tag| {
            tag(Tag::ModelPixelScaleTag, Tagged::Doubles(&[1.0, 2.0, 0.0]));
            tag(
                Tag::ModelTiepointTag,
                Tagged::Doubles(&[0.0, 0.0, 0.0, 500_000.0, 5_600_000.0, 0.0]),
            );
        });
        let error = corner_of(&tall).unwrap_err();
        assert!(error.contains("1 x 2"), "{error}");
        assert!(decode_float_tiff(&tall).is_err());
        // Float noise in one of the two is no other size.
        let noisy = tagged(|tag| {
            tag(
                Tag::ModelPixelScaleTag,
                Tagged::Doubles(&[1.0, 0.999_999_999_999_9, 0.0]),
            );
            tag(
                Tag::ModelTiepointTag,
                Tagged::Doubles(&[0.0, 0.0, 0.0, 500_000.0, 5_600_000.0, 0.0]),
            );
        });
        assert_eq!(corner_of(&noisy), Ok((500_000.0, 5_600_000.0, 1.0)));
        // A matrix whose rows down are another size, or that turns the image upside down.
        for matrix in [
            &[
                1.0, 0.0, 0.0, 149_000.0, 0.0, -2.0, 0.0, 170_800.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 1.0,
            ],
            &[
                1.0, 0.0, 0.0, 149_000.0, 0.0, 1.0, 0.0, 170_800.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 1.0,
            ],
        ] {
            let bytes = tagged(|tag| tag(Tag::Unknown(34264), Tagged::Doubles(matrix)));
            assert!(corner_of(&bytes).is_err(), "{matrix:?}");
        }
        for scale in [
            &[0.0, 0.0, 0.0],
            &[-1.0, -1.0, 0.0],
            &[f64::NAN, f64::NAN, 0.0],
        ] {
            let bytes = tagged(|tag| {
                tag(Tag::ModelPixelScaleTag, Tagged::Doubles(scale));
                tag(
                    Tag::ModelTiepointTag,
                    Tagged::Doubles(&[0.0, 0.0, 0.0, 500_000.0, 5_600_000.0, 0.0]),
                );
            });
            assert!(corner_of(&bytes).is_err(), "{scale:?}");
        }
    }

    /// GitLab issue 37: a file whose GeoKeys say that a pixel is a point (GTRasterType 2) ties
    /// the centre of its first pixel, so the image begins half a pixel before the tiepoint. The
    /// 2 m models of the CNIG are such files.
    #[test]
    fn a_file_of_points_begins_half_a_pixel_before_its_tiepoint() {
        use tiff::tags::Tag;
        const TIED: Tagged = Tagged::Doubles(&[0.0, 0.0, 0.0, 399_948.0, 4_539_488.0, 0.0]);
        let file = |keys: &'static [u16]| {
            tagged(move |tag| {
                tag(Tag::ModelPixelScaleTag, Tagged::Doubles(&[2.0, 2.0, 0.0]));
                tag(Tag::ModelTiepointTag, TIED);
                tag(Tag::GeoKeyDirectoryTag, Tagged::Shorts(keys));
            })
        };
        // The keys of a 2 m model of the CNIG, without those that point into other tags.
        let points = file(&[
            1, 1, 0, 4, 1024, 0, 1, 1, 1025, 0, 1, 2, 3072, 0, 1, 25830, 3076, 0, 1, 9001,
        ]);
        assert_eq!(corner_of(&points), Ok((399_947.0, 4_539_489.0, 2.0)));
        let raster = decode_float_tiff(&points).unwrap();
        assert_eq!(
            (raster.grid.west, raster.grid.north),
            (399_947.0, 4_539_489.0)
        );
        let areas = file(&[
            1, 1, 0, 4, 1024, 0, 1, 1, 1025, 0, 1, 1, 3072, 0, 1, 25830, 3076, 0, 1, 9001,
        ]);
        assert_eq!(corner_of(&areas), Ok((399_948.0, 4_539_488.0, 2.0)));
        // Keys that do not name the raster type, and a directory cut short: an area.
        let unnamed = file(&[1, 1, 0, 1, 3072, 0, 1, 25830]);
        assert_eq!(corner_of(&unnamed), Ok((399_948.0, 4_539_488.0, 2.0)));
        let cut = file(&[1, 1, 0, 4, 1024, 0, 1, 1, 1025, 0, 1]);
        assert_eq!(corner_of(&cut), Ok((399_948.0, 4_539_488.0, 2.0)));
    }

    /// Two floats a pixel, as a file with two bands has them.
    struct TwoFloats;

    impl tiff::encoder::colortype::ColorType for TwoFloats {
        type Inner = f32;
        const TIFF_VALUE: tiff::tags::PhotometricInterpretation =
            tiff::tags::PhotometricInterpretation::BlackIsZero;
        const BITS_PER_SAMPLE: &'static [u16] = &[32, 32];
        const SAMPLE_FORMAT: &'static [tiff::tags::SampleFormat] = &[
            tiff::tags::SampleFormat::IEEEFP,
            tiff::tags::SampleFormat::IEEEFP,
        ];

        fn horizontal_predict(row: &[f32], result: &mut Vec<f32>) {
            result.extend_from_slice(row);
        }
    }

    /// GitLab issue 37: the whole image was taken with as many values as the file gave. With
    /// two bands that is twice the pixels, and each row of the raster began in another band.
    #[test]
    fn a_file_with_more_values_than_pixels_is_refused() {
        use tiff::tags::Tag;
        let mut bytes = std::io::Cursor::new(Vec::new());
        {
            let mut encoder = tiff::encoder::TiffEncoder::new(&mut bytes).unwrap();
            let mut image = encoder.new_image::<TwoFloats>(3, 2).unwrap();
            image
                .encoder()
                .write_tag(Tag::ModelPixelScaleTag, &[1.0, 1.0, 0.0][..])
                .unwrap();
            image
                .encoder()
                .write_tag(
                    Tag::ModelTiepointTag,
                    &[0.0, 0.0, 0.0, 500_000.0, 5_600_000.0, 0.0][..],
                )
                .unwrap();
            image.write_data(&[1.0; 12]).unwrap();
        }
        let error = decode_float_tiff(&bytes.into_inner()).unwrap_err();
        assert!(error.contains("3 x 2"), "{error}");
    }

    /// Heights that differ in every pixel, with a NoData pixel.
    fn varied(grid: &GridSpec) -> Vec<f32> {
        let mut values: Vec<f32> = (0..grid.width * grid.height)
            .map(|i| 300.0 + (i % 97) as f32 * 0.37 + (i / grid.width) as f32 * 0.01)
            .collect();
        values[5] = -9999.0;
        values
    }

    #[test]
    fn a_block_decodes_like_the_whole_image() {
        use tiff::tags::Tag;
        for predictor in [1, 3] {
            let grid = grid_of(40, 24);
            let values = varied(&grid);
            let bytes = crate::testing::tiled_float_tiff(&grid, &values, 16, predictor, None);
            let whole = decode_float_tiff(&bytes).unwrap();
            let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&bytes)).unwrap();
            let offsets = decoder.get_tag_u64_vec(Tag::TileOffsets).unwrap();
            let counts = decoder.get_tag_u64_vec(Tag::TileByteCounts).unwrap();
            assert_eq!(offsets.len(), 3 * 2);
            for (i, (&offset, &count)) in offsets.iter().zip(&counts).enumerate() {
                let chunk = &bytes[offset as usize..(offset + count) as usize];
                let block = decode_block(chunk, 5, 16, 16, predictor, true).unwrap();
                assert_eq!(block.len(), 16 * 16);
                let (bx, by) = (i as u32 % 3, i as u32 / 3);
                for y in 0..16 {
                    for x in 0..16 {
                        let (px, py) = (bx * 16 + x, by * 16 + y);
                        if px >= grid.width || py >= grid.height {
                            continue;
                        }
                        let (a, b) = (block[(y * 16 + x) as usize], whole.get(px, py));
                        assert!(
                            a == b || (a.is_nan() && b.is_nan()),
                            "predictor {predictor}, block {i}, px ({px}, {py}): {a} != {b}"
                        );
                    }
                }
            }
            assert!(whole.get(5, 0).is_nan(), "NoData");
        }
    }

    /// Strips and tiles, at every edge: the part under an area is that part of the whole.
    #[test]
    fn the_part_under_an_area_is_that_part_of_the_whole_image() {
        let grid = grid_of(40, 24);
        let values = varied(&grid);
        let strips = encode_float_geotiff(&Raster {
            grid,
            data: values.clone(),
        })
        .unwrap();
        let tiles = crate::testing::tiled_float_tiff(&grid, &values, 16, 1, None);
        let px = grid.pixel_size;
        let area = |x0: f64, y0: f64, x1: f64, y1: f64| BoundingBox {
            min_e: grid.west + x0 * px,
            max_e: grid.west + x1 * px,
            min_n: grid.north - y1 * px,
            max_n: grid.north - y0 * px,
        };
        for bytes in [strips, tiles] {
            let whole = decode_float_tiff(&bytes).unwrap();
            for (asked, (left, top, width, height)) in [
                (area(3.5, 2.5, 18.5, 17.5), (3, 2, 16, 16)),
                (area(16.5, 16.5, 31.5, 23.5), (16, 16, 16, 8)),
                (area(-5.0, -5.0, 0.5, 0.5), (0, 0, 1, 1)),
                (area(39.5, 23.5, 90.0, 90.0), (39, 23, 1, 1)),
                (area(-9.0, -9.0, 90.0, 90.0), (0, 0, 40, 24)),
            ] {
                let part = decode_float_tiff_under(std::io::Cursor::new(&bytes), &asked)
                    .unwrap()
                    .unwrap();
                assert_eq!((part.grid.width, part.grid.height), (width, height));
                assert_eq!(part.grid.west, grid.west + f64::from(left) * px);
                assert_eq!(part.grid.north, grid.north - f64::from(top) * px);
                for y in 0..height {
                    for x in 0..width {
                        let (a, b) = (part.get(x, y), whole.get(left + x, top + y));
                        assert!(a == b || (a.is_nan() && b.is_nan()), "{x} {y}: {a} {b}");
                    }
                }
            }
            for beside in [
                area(40.5, 0.0, 50.0, 24.0),
                area(-9.0, 0.0, -0.5, 24.0),
                area(0.0, 24.5, 40.0, 30.0),
                area(0.0, -9.0, 40.0, -0.5),
            ] {
                let part = decode_float_tiff_under(std::io::Cursor::new(&bytes), &beside);
                assert!(part.unwrap().is_none());
            }
        }
        // The chunks the `tiff` crate refuses are read the lenient way here too.
        let whole = decode_float_tiff(LZW_NE).unwrap();
        let part = decode_float_tiff_under(std::io::Cursor::new(LZW_NE), &whole.grid.bounds())
            .unwrap()
            .unwrap();
        assert_eq!(part.grid, whole.grid);
        assert!(
            part.data
                .iter()
                .zip(&whole.data)
                .all(|(a, b)| a == b || (a.is_nan() && b.is_nan()))
        );
    }

    /// An image that ends with a block: the last row and column ask for no block beyond it.
    #[test]
    fn the_part_at_the_end_of_a_whole_number_of_blocks_is_read() {
        let grid = grid_of(32, 32);
        let bytes = crate::testing::tiled_float_tiff(&grid, &varied(&grid), 16, 1, None);
        let whole = decode_float_tiff(&bytes).unwrap();
        let part = decode_float_tiff_under(std::io::Cursor::new(&bytes), &grid.bounds())
            .unwrap()
            .unwrap();
        assert_eq!(part.get(31, 31), whole.get(31, 31));
    }

    /// Only LZW blocks have a second reader: a Deflate block that is cut off is an error as it is.
    #[test]
    fn a_cut_off_block_of_another_compression_is_no_matter_for_the_lzw_reader() {
        use tiff::tags::Tag;
        let grid = grid_of(40, 24);
        let mut bytes =
            crate::testing::tiled_float_tiff_with(&grid, &varied(&grid), 16, 1, None, 8);
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&bytes)).unwrap();
        let offsets: Vec<u8> = decoder
            .get_tag_u32_vec(Tag::TileOffsets)
            .unwrap()
            .iter()
            .flat_map(|offset| offset.to_le_bytes())
            .collect();
        let at = bytes
            .windows(offsets.len())
            .position(|window| window == offsets)
            .unwrap();
        bytes[at..at + 4].copy_from_slice(&0x7fff_0000_u32.to_le_bytes());
        let error =
            decode_float_tiff_under(std::io::Cursor::new(&bytes), &grid.bounds()).unwrap_err();
        assert!(!error.contains("LZW"), "{error}");
    }

    #[test]
    fn the_limit_of_pixels_holds_at_its_edge() {
        assert!(!too_many_pixels(8192, 8192));
        assert!(too_many_pixels(8193, 8192));
        assert!(!too_many_pixels(10, 10));
    }

    #[test]
    fn a_block_with_too_many_pixels_is_refused_before_it_is_read() {
        // 100 000 by 100 000 pixels: the sum is small, the product is not.
        for compression in [5, 8] {
            let error = decode_block(&[], compression, 100_000, 100_000, 1, true).unwrap_err();
            assert!(error.contains("too large"), "{error}");
        }
        // The largest block that is allowed gets as far as its data.
        let error = decode_block(&[], 8, 8192, 8192, 1, true).unwrap_err();
        assert!(!error.contains("too large"), "{error}");
    }

    #[test]
    fn a_deflate_block_decodes_like_the_whole_image() {
        use tiff::tags::Tag;
        for predictor in [1, 3] {
            let grid = grid_of(40, 24);
            let values = varied(&grid);
            let bytes =
                crate::testing::tiled_float_tiff_with(&grid, &values, 16, predictor, None, 8);
            let whole = decode_float_tiff(&bytes).unwrap();
            let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&bytes)).unwrap();
            let offsets = decoder.get_tag_u64_vec(Tag::TileOffsets).unwrap();
            let counts = decoder.get_tag_u64_vec(Tag::TileByteCounts).unwrap();
            assert_eq!(offsets.len(), 3 * 2);
            for (i, (&offset, &count)) in offsets.iter().zip(&counts).enumerate() {
                let chunk = &bytes[offset as usize..(offset + count) as usize];
                let block = decode_block(chunk, 8, 16, 16, predictor, true).unwrap();
                assert_eq!(block.len(), 16 * 16);
                let (bx, by) = (i as u32 % 3, i as u32 / 3);
                for y in 0..16 {
                    for x in 0..16 {
                        let (px, py) = (bx * 16 + x, by * 16 + y);
                        if px >= grid.width || py >= grid.height {
                            continue;
                        }
                        let (a, b) = (block[(y * 16 + x) as usize], whole.get(px, py));
                        assert!(
                            a == b || (a.is_nan() && b.is_nan()),
                            "predictor {predictor}, block {i}, px ({px}, {py}): {a} != {b}"
                        );
                    }
                }
            }
            assert!(whole.get(5, 0).is_nan(), "NoData");
        }
    }

    #[test]
    fn require_stored_needs_a_covering_model() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("dgm1.tif");
        let grid = GridSpec {
            west: 1000.0,
            north: 2000.0,
            pixel_size: 1.0,
            width: 10,
            height: 10,
        };
        let inside = BoundingBox {
            min_e: 1002.0,
            min_n: 1992.0,
            max_e: 1010.0,
            max_n: 2000.0,
        };
        let message = |e: FetchError| e.to_string();
        // Nothing stored yet.
        let err = message(require_stored(&out, &inside, "terrain model (X)").unwrap_err());
        // The path is a local file: the text names it as the stored model, not as a download.
        assert_eq!(
            err,
            format!(
                "no terrain model (X) stored for this map area: {} is missing, cannot be read or \
                 does not cover it; run `freemapper fetch` online first",
                out.display()
            )
        );
        write_float_raster(&Raster::filled(grid, 1.0), out.parent().unwrap(), &out, "x").unwrap();
        require_stored(&out, &inside, "terrain model (X)").unwrap();
        require_stored(&out, &grid.bounds(), "terrain model (X)").unwrap();
        // One metre beyond an edge is not covered.
        let beyond = BoundingBox {
            max_e: 1011.0,
            ..inside
        };
        let err = message(require_stored(&out, &beyond, "surface model (X)").unwrap_err());
        assert!(
            err.starts_with("no surface model (X) stored for this map area: "),
            "{err}"
        );
        assert!(!err.contains("download"), "{err}");
    }

    /// The north-east 488 x 300 m of the LVermGeo SH DGM1 tile 611/5970 (Lübeck), its 2 x 2
    /// LZW tiles of 256 px copied byte for byte. The `tiff` crate (0.11.3) refuses the upper
    /// right one, an edge tile of 232 data columns: reading row by row, the padding of its last
    /// row ends in "no lzw end code found" although the stream is complete (libtiff and a
    /// plain `weezl` decode reach its end code).
    const LZW_NE: &[u8] =
        include_bytes!("../../../tests/fixtures/schleswig-holstein-dgm1-lzw-ne.tif");

    #[test]
    fn lzw_chunks_without_end_code_decode() {
        // The crate alone fails on this crop, so the test needs the lenient path.
        let mut plain = tiff::decoder::Decoder::new(std::io::Cursor::new(LZW_NE)).unwrap();
        let err = plain.read_image().unwrap_err().to_string();
        assert!(err.contains("no lzw end code"), "{err}");

        let raster = decode_float_tiff(LZW_NE).unwrap();
        assert_eq!(
            raster.grid,
            GridSpec {
                west: 611_512.0,
                north: 5_971_000.0,
                pixel_size: 1.0,
                width: 488,
                height: 300,
            }
        );
        // Pillow (libtiff) on the full tile, at the same cells.
        for (x, y, z) in [
            (0, 0, 8.779_999_732_971_191),
            (487, 0, 5.909_999_847_412_109),
            (0, 299, 2.740_000_009_536_743),
            (100, 50, 5.5),
            (256, 255, 3.400_000_095_367_431_6),
            (487, 299, 3.400_000_095_367_431_6),
        ] {
            assert_eq!(raster.get(x, y), z as f32, "({x}, {y})");
        }
        let (mut sum, mut by_x, mut by_y) = (0.0, 0.0, 0.0);
        for y in 0..300 {
            for x in 0..488 {
                let z = f64::from(raster.get(x, y));
                sum += z;
                by_x += z * f64::from(x);
                by_y += z * f64::from(y);
            }
        }
        for (got, want) in [
            (sum, 613_968.827_340_841_3),
            (by_x, 143_868_192.343_950_03),
            (by_y, 81_677_328.628_171_92),
        ] {
            assert!((got - want).abs() < 1e-6 * want, "{got} vs {want}");
        }
    }

    #[test]
    fn lenient_lzw_reads_strips_with_horizontal_differencing() {
        use tiff::encoder::colortype::Gray32;
        use tiff::encoder::{Compression, Predictor, TiffEncoder};
        use tiff::tags::Tag;
        // LZW strips with predictor 2 (the bit patterns written as 32-bit words, the sample
        // format set to float afterwards, as in the HVBG test), several strips.
        let (width, height) = (700, 450);
        let heights: Vec<f32> = (0..width * height)
            .map(|i| 20.0 + (i % 997) as f32 * 0.37 - (i / 700) as f32 * 0.01)
            .collect();
        let words: Vec<u32> = heights.iter().map(|h| h.to_bits()).collect();
        let mut tiff = std::io::Cursor::new(Vec::new());
        {
            let mut encoder = TiffEncoder::new(&mut tiff)
                .unwrap()
                .with_compression(Compression::Lzw)
                .with_predictor(Predictor::Horizontal);
            let mut image = encoder.new_image::<Gray32>(width, height).unwrap();
            image.rows_per_strip(100).unwrap();
            image.write_data(&words).unwrap();
        }
        let mut bytes = tiff.into_inner();
        let ifd = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let count = usize::from(u16::from_le_bytes([bytes[ifd], bytes[ifd + 1]]));
        let entry = (0..count)
            .map(|i| ifd + 2 + 12 * i)
            .find(|&e| u16::from_le_bytes([bytes[e], bytes[e + 1]]) == 339)
            .unwrap();
        bytes[entry + 8..entry + 10].copy_from_slice(&3u16.to_le_bytes());
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&bytes)).unwrap();
        assert_eq!(decoder.get_tag_u64_vec(Tag::StripOffsets).unwrap().len(), 5);
        let lenient = lenient_lzw_values(&mut decoder, width, height).unwrap();
        assert_eq!(lenient, heights);
        // A chunk table that does not cover the image is refused.
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&bytes)).unwrap();
        let err = lenient_lzw_values(&mut decoder, width, height + 100).unwrap_err();
        assert!(err.contains("for 6 chunks"), "{err}");
        // A chunk shorter than its size is refused.
        assert!(
            lzw_decode(&[0x80, 0x00, 0x00], 4)
                .unwrap_err()
                .contains("of 4 bytes")
        );
    }

    /// A little-endian tiled Float32 LZW TIFF of `width` x `height` px with one tile of
    /// `tile_width` x `tile_length` px whose data is `data`.
    fn one_tile_tiff(
        width: u32,
        height: u32,
        tile_width: u32,
        tile_length: u32,
        data: &[u8],
    ) -> Vec<u8> {
        // (tag, type, value): type 3 SHORT, 4 LONG; every value fits the entry.
        let data_at = 8u32;
        let entries: [(u16, u16, u32); 11] = [
            (256, 4, width),
            (257, 4, height),
            (258, 3, 32),
            (259, 3, u32::from(LZW)),
            (262, 3, 1),
            (277, 3, 1),
            (322, 4, tile_width),
            (323, 4, tile_length),
            (324, 4, data_at),
            (325, 4, data.len() as u32),
            (339, 3, 3),
        ];
        let ifd = data_at + data.len() as u32;
        let mut bytes = b"II*\0".to_vec();
        bytes.extend(ifd.to_le_bytes());
        bytes.extend(data);
        bytes.extend((entries.len() as u16).to_le_bytes());
        for (tag, kind, value) in entries {
            bytes.extend(tag.to_le_bytes());
            bytes.extend(kind.to_le_bytes());
            bytes.extend(1u32.to_le_bytes());
            if kind == 3 {
                bytes.extend((value as u16).to_le_bytes());
                bytes.extend([0, 0]);
            } else {
                bytes.extend(value.to_le_bytes());
            }
        }
        bytes.extend(0u32.to_le_bytes());
        bytes
    }

    /// A little-endian striped Float32 LZW TIFF of `width` x `height` px in one strip `data`,
    /// declaring `rows_per_strip`.
    fn one_strip_tiff(
        width: u32,
        height: u32,
        rows_per_strip: u32,
        predictor: u16,
        data: &[u8],
    ) -> Vec<u8> {
        let data_at = 8u32;
        let entries: [(u16, u16, u32); 11] = [
            (256, 4, width),
            (257, 4, height),
            (258, 3, 32),
            (259, 3, u32::from(LZW)),
            (262, 3, 1),
            (273, 4, data_at),
            (277, 3, 1),
            (278, 4, rows_per_strip),
            (279, 4, data.len() as u32),
            (317, 3, u32::from(predictor)),
            (339, 3, 3),
        ];
        let ifd = data_at + data.len() as u32;
        let mut bytes = b"II*\0".to_vec();
        bytes.extend(ifd.to_le_bytes());
        bytes.extend(data);
        bytes.extend((entries.len() as u16).to_le_bytes());
        for (tag, kind, value) in entries {
            bytes.extend(tag.to_le_bytes());
            bytes.extend(kind.to_le_bytes());
            bytes.extend(1u32.to_le_bytes());
            if kind == 3 {
                bytes.extend((value as u16).to_le_bytes());
                bytes.extend([0, 0]);
            } else {
                bytes.extend(value.to_le_bytes());
            }
        }
        bytes.extend(0u32.to_le_bytes());
        bytes
    }

    #[test]
    fn lenient_lzw_reads_one_strip_of_rows_per_strip_max() {
        // libtiff's "the whole image in one strip": RowsPerStrip = 2^32 - 1.
        let (width, height) = (4, 2);
        let heights: Vec<f32> = (0..8).map(|i| 20.0 + i as f32 * 0.25).collect();
        let raw: Vec<u8> = heights.iter().flat_map(|h| h.to_le_bytes()).collect();
        let encoded = weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
            .encode(&raw)
            .unwrap();
        // The stream without its end code (9-bit codes here), as on the LVermGeo SH edge
        // tiles: the code bits up to the end code, the rest of the byte zero.
        let codes = encoded.len() * 8 / 9;
        let bits = (codes - 1) * 9;
        let mut data = encoded[..bits.div_ceil(8)].to_vec();
        if !bits.is_multiple_of(8) {
            *data.last_mut().unwrap() &= 0xFF << (8 - bits % 8);
        }
        let tiff = one_strip_tiff(width, height, u32::MAX, 1, &data);
        // The fallback itself (the `tiff` crate reads this small strip; it refuses some
        // complete chunks, as `lzw_chunks_without_end_code_decode` shows): the declared strip
        // height is not the size of the strip.
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&tiff)).unwrap();
        assert_eq!(decoder.chunk_dimensions(), (width, u32::MAX));
        assert_eq!(
            lenient_lzw_values(&mut decoder, width, height).unwrap(),
            heights
        );
    }

    #[test]
    fn lenient_lzw_refuses_oversized_tiles() {
        // A clear code and an end code: a few bytes that claim nothing.
        let data = [0x80, 0x00, 0x40, 0x40];
        let tiff = one_tile_tiff(16, 16, 16, 16, &data);
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&tiff)).unwrap();
        let err = lenient_lzw_values(&mut decoder, 16, 16).unwrap_err();
        assert!(err.contains("LZW data for"), "{err}");
        // One tile far larger than the image (16 GiB of pixels), and one whose size overflows.
        for side in [65_536, u32::MAX - 15] {
            let tiff = one_tile_tiff(256, 256, side, side, &data);
            let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&tiff)).unwrap();
            assert_eq!(decoder.chunk_dimensions(), (side, side));
            let err = lenient_lzw_values(&mut decoder, 256, 256).unwrap_err();
            assert!(
                err.contains("tiles of") && err.contains("too large"),
                "{err}"
            );
        }
        // A byte count beyond the end of the file is refused before it is allocated.
        let mut tiff = one_tile_tiff(16, 16, 16, 16, &data);
        let ifd = u32::from_le_bytes(tiff[4..8].try_into().unwrap()) as usize;
        let counts = ifd + 2 + 12 * 9 + 8;
        tiff[counts..counts + 4].copy_from_slice(&(100_000_000u32).to_le_bytes());
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&tiff)).unwrap();
        let err = lenient_lzw_values(&mut decoder, 16, 16).unwrap_err();
        assert!(err.contains("past the end of the file"), "{err}");
    }

    #[test]
    fn floating_point_predictor_rows_are_undone() {
        let values = [29.85_f32, -9999.0, 0.32, 16.98, f32::MAX];
        // Encode like libtiff: the bytes of each sample in planes (most significant first),
        // then byte differencing over the row.
        let n = values.len();
        let mut row = vec![0u8; 4 * n];
        for (i, v) in values.iter().enumerate() {
            for (plane, byte) in v.to_be_bytes().iter().enumerate() {
                row[plane * n + i] = *byte;
            }
        }
        for i in (1..row.len()).rev() {
            row[i] = row[i].wrapping_sub(row[i - 1]);
        }
        for little in [true, false] {
            assert_eq!(predicted_row(&mut row.clone(), 3, little).unwrap(), values);
        }
        assert!(predicted_row(&mut row, 4, true).is_err());
    }

    #[test]
    #[ignore = "needs the full Lübeck DGM1 tile in FREEMAPPER_LIVE_TILE"]
    fn full_lubeck_tile_decodes() {
        // The whole Lübeck DGM1 GeoTIFF of the INSPIRE ATOM directory that the `LZW_NE` crop
        // comes from, downloaded by hand.
        let Ok(path) = std::env::var("FREEMAPPER_LIVE_TILE") else {
            eprintln!("FREEMAPPER_LIVE_TILE is not set; skipped");
            return;
        };
        let raster = decode_float_tiff(&std::fs::read(path).unwrap()).unwrap();
        let (min, max) = raster
            .data
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &z| (lo.min(z), hi.max(z)));
        eprintln!("{:?}: {min} .. {max} m", raster.grid);
        assert_eq!((raster.grid.width, raster.grid.height), (1000, 1000));
        assert_eq!((min, max), (0.32, 16.98));
        assert!(raster.data.iter().all(|z| z.is_finite()));
    }

    /// A 2 × 2 Float32 TIFF, with the GDAL metadata `xml` if given.
    fn tiff_with_metadata(xml: Option<&str>) -> Vec<u8> {
        let mut tiff = std::io::Cursor::new(Vec::new());
        {
            let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff).unwrap();
            let mut image = encoder
                .new_image::<tiff::encoder::colortype::Gray32Float>(2, 2)
                .unwrap();
            if let Some(xml) = xml {
                image
                    .encoder()
                    .write_tag(tiff::tags::Tag::Unknown(42112), xml)
                    .unwrap();
            }
            image.write_data(&[1.0_f32, 2.0, 3.0, 4.0]).unwrap();
        }
        tiff.into_inner()
    }

    #[test]
    fn the_bildflug_item_is_read_from_the_gdal_metadata() {
        let xml = "<GDALMetadata>\n  <Item name=\"BILDFLUG_DATUM\">29.06.2024</Item>\n  \
                   <Item name=\"STATISTICS_MAXIMUM\" sample=\"0\">434.45</Item>\n</GDALMetadata>\n";
        let bytes = tiff_with_metadata(Some(xml));
        assert_eq!(
            gdal_metadata_item(&bytes, "BILDFLUG_DATUM").as_deref(),
            Some("29.06.2024")
        );
        assert_eq!(
            gdal_metadata_item(&bytes, "STATISTICS_MAXIMUM").as_deref(),
            Some("434.45")
        );
        assert_eq!(gdal_metadata_item(&bytes, "BILDFLUG_NUMMER"), None);
        assert_eq!(
            gdal_metadata_item(&tiff_with_metadata(None), "BILDFLUG_DATUM"),
            None
        );
        assert_eq!(gdal_metadata_item(b"<html>", "BILDFLUG_DATUM"), None);
    }
}
