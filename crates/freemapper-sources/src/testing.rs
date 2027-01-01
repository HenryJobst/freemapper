// SPDX-License-Identifier: AGPL-3.0-or-later

//! Builders of test data for the readers: images and height rasters as the services send
//! them. Behind the feature `testing`.

/// A uniformly red JPEG.
pub fn red_jpeg(width: u32, height: u32) -> Vec<u8> {
    solid_jpeg(width, height, [255, 0, 0])
}

/// A JPEG of one colour.
pub fn solid_jpeg(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(width, height, image::Rgb(rgb));
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 95)
        .encode_image(&img)
        .unwrap();
    bytes
}

/// A 32-bit float LZW GeoTIFF body like DGM1 (without GeoKeys; the world file locates it).
pub fn dtm_tiff(width: u32, height: u32, values: &[f32]) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    tiff::encoder::TiffEncoder::new(&mut bytes)
        .unwrap()
        .with_compression(tiff::encoder::Compression::Lzw)
        .write_image::<tiff::encoder::colortype::Gray32Float>(width, height, values)
        .unwrap();
    bytes.into_inner()
}

/// A WCS `multipart/related` answer like LVermGeo's: a GML part, then a Float32 TIFF on
/// `grid` with ModelPixelScale and ModelTiepoint tags.
pub fn wcs_answer(grid: &crate::raster::GridSpec, values: &[f32]) -> Vec<u8> {
    let mut answer =
        b"--wcs\nContent-Type: text/xml\nContent-ID: GML-Part\n\n<coverage/>\n--wcs\nContent-Type: image/tiff\nContent-ID: 1.tif\n\n"
            .to_vec();
    answer.extend_from_slice(&geotiff(grid, values));
    answer.extend_from_slice(b"\n--wcs--\n");
    answer
}

/// A Float32 GeoTIFF on `grid` with ModelPixelScale and ModelTiepoint tags (no world file),
/// like the LVermGeo WCS answers and the LGV height model tiles.
pub fn geotiff(grid: &crate::raster::GridSpec, values: &[f32]) -> Vec<u8> {
    use tiff::tags::Tag;
    let mut tiff = std::io::Cursor::new(Vec::new());
    {
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff).unwrap();
        let mut image = encoder
            .new_image::<tiff::encoder::colortype::Gray32Float>(grid.width, grid.height)
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelPixelScaleTag,
                &[grid.pixel_size, grid.pixel_size, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0, 0.0, 0.0, grid.west, grid.north, 0.0][..],
            )
            .unwrap();
        image.write_data(values).unwrap();
    }
    tiff.into_inner()
}

/// A Float32 GeoTIFF on `grid` like [`geotiff`] that declares `nodata` in the tag GDAL_NODATA
/// (42113), like the answers of a GeoServer or a rasdaman WCS.
pub fn geotiff_with_nodata(
    grid: &crate::raster::GridSpec,
    values: &[f32],
    nodata: &str,
) -> Vec<u8> {
    use tiff::tags::Tag;
    let mut tiff = std::io::Cursor::new(Vec::new());
    {
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff).unwrap();
        let mut image = encoder
            .new_image::<tiff::encoder::colortype::Gray32Float>(grid.width, grid.height)
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelPixelScaleTag,
                &[grid.pixel_size, grid.pixel_size, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0, 0.0, 0.0, grid.west, grid.north, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(Tag::Unknown(42113), nodata)
            .unwrap();
        image.write_data(values).unwrap();
    }
    tiff.into_inner()
}

/// A Float32 GeoTIFF on `grid` like [`geotiff`], LZW-compressed and with the GDAL metadata
/// `metadata` (the XML of tag 42112), like the DOM20 tiles of the LDBV.
pub fn geotiff_with_metadata(
    grid: &crate::raster::GridSpec,
    values: &[f32],
    metadata: &str,
) -> Vec<u8> {
    use tiff::tags::Tag;
    let mut tiff = std::io::Cursor::new(Vec::new());
    {
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff)
            .unwrap()
            .with_compression(tiff::encoder::Compression::Lzw);
        let mut image = encoder
            .new_image::<tiff::encoder::colortype::Gray32Float>(grid.width, grid.height)
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelPixelScaleTag,
                &[grid.pixel_size, grid.pixel_size, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(
                Tag::ModelTiepointTag,
                &[0.0, 0.0, 0.0, grid.west, grid.north, 0.0][..],
            )
            .unwrap();
        image
            .encoder()
            .write_tag(Tag::Unknown(42112), metadata)
            .unwrap();
        image.write_data(values).unwrap();
    }
    tiff.into_inner()
}

/// A tiled Float32 TIFF as the LDBV writes its DOM20: little endian, LZW, `predictor` 1 or 3,
/// blocks of `block` × `block` px stored in row order, and the IFD with its arrays at the end of
/// the file. `metadata` goes into the GDAL metadata tag (42112) if given.
pub fn tiled_float_tiff(
    grid: &crate::raster::GridSpec,
    values: &[f32],
    block: u32,
    predictor: u16,
    metadata: Option<&str>,
) -> Vec<u8> {
    tiled_float_tiff_with(grid, values, block, predictor, metadata, 5)
}

/// [`tiled_float_tiff`] with the compression of the blocks: 5 LZW or 8 Deflate (zlib, as
/// Lantmäteriet writes its terrain model).
pub fn tiled_float_tiff_with(
    grid: &crate::raster::GridSpec,
    values: &[f32],
    block: u32,
    predictor: u16,
    metadata: Option<&str>,
    compression: u16,
) -> Vec<u8> {
    assert_eq!(values.len(), (grid.width * grid.height) as usize);
    let (across, down) = (grid.width.div_ceil(block), grid.height.div_ceil(block));
    let mut file = b"II*\0\0\0\0\0".to_vec();
    let (mut offsets, mut counts) = (Vec::new(), Vec::new());
    for by in 0..down {
        for bx in 0..across {
            let mut raw = Vec::with_capacity((block * block * 4) as usize);
            for y in 0..block {
                let mut row = Vec::with_capacity((block * 4) as usize);
                for x in 0..block {
                    let (px, py) = (bx * block + x, by * block + y);
                    let z = if px < grid.width && py < grid.height {
                        values[(py * grid.width + px) as usize]
                    } else {
                        -9999.0
                    };
                    row.push(z);
                }
                match predictor {
                    1 => row.iter().for_each(|z| raw.extend(z.to_le_bytes())),
                    3 => {
                        // The bytes of each sample in planes, most significant first, then
                        // differenced over the row.
                        let n = row.len();
                        let mut planes = vec![0u8; n * 4];
                        for (i, z) in row.iter().enumerate() {
                            for (plane, byte) in z.to_be_bytes().into_iter().enumerate() {
                                planes[plane * n + i] = byte;
                            }
                        }
                        for i in (1..planes.len()).rev() {
                            planes[i] = planes[i].wrapping_sub(planes[i - 1]);
                        }
                        raw.extend(planes);
                    }
                    other => panic!("predictor {other}"),
                }
            }
            let compressed = match compression {
                5 => weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
                    .encode(&raw)
                    .unwrap(),
                8 => miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6),
                other => panic!("compression {other}"),
            };
            offsets.push(file.len() as u32);
            counts.push(compressed.len() as u32);
            file.extend(compressed);
        }
    }
    if file.len() % 2 == 1 {
        file.push(0);
    }
    let ifd = file.len() as u32;
    file[4..8].copy_from_slice(&ifd.to_le_bytes());
    // (tag, type, count, inline value or out-of-line bytes)
    enum Value {
        Inline(u32),
        Out(Vec<u8>),
    }
    let longs = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let doubles = |v: &[f64]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let mut entries: Vec<(u16, u16, u32, Value)> = vec![
        (256, 4, 1, Value::Inline(grid.width)),
        (257, 4, 1, Value::Inline(grid.height)),
        (258, 3, 1, Value::Inline(32)),
        (259, 3, 1, Value::Inline(u32::from(compression))),
        (262, 3, 1, Value::Inline(1)),
        (277, 3, 1, Value::Inline(1)),
        (284, 3, 1, Value::Inline(1)),
        (317, 3, 1, Value::Inline(u32::from(predictor))),
        (322, 3, 1, Value::Inline(block)),
        (323, 3, 1, Value::Inline(block)),
        (324, 4, offsets.len() as u32, Value::Out(longs(&offsets))),
        (325, 4, counts.len() as u32, Value::Out(longs(&counts))),
        (339, 3, 1, Value::Inline(3)),
        (
            33550,
            12,
            3,
            Value::Out(doubles(&[grid.pixel_size, grid.pixel_size, 0.0])),
        ),
        (
            33922,
            12,
            6,
            Value::Out(doubles(&[0.0, 0.0, 0.0, grid.west, grid.north, 0.0])),
        ),
    ];
    if let Some(metadata) = metadata {
        let mut text = metadata.as_bytes().to_vec();
        text.push(0);
        entries.push((42112, 2, text.len() as u32, Value::Out(text)));
    }
    // A single offset or count fits in the entry itself.
    for entry in &mut entries {
        if let Value::Out(bytes) = &entry.3
            && bytes.len() <= 4
        {
            let mut word = [0u8; 4];
            word[..bytes.len()].copy_from_slice(bytes);
            entry.3 = Value::Inline(u32::from_le_bytes(word));
        }
    }
    let mut next = ifd + 2 + 12 * entries.len() as u32 + 4;
    let mut ifd_bytes = (entries.len() as u16).to_le_bytes().to_vec();
    let mut out_of_line: Vec<u8> = Vec::new();
    for (tag, kind, count, value) in &entries {
        ifd_bytes.extend(tag.to_le_bytes());
        ifd_bytes.extend(kind.to_le_bytes());
        ifd_bytes.extend(count.to_le_bytes());
        match value {
            Value::Inline(v) if *kind == 3 => {
                ifd_bytes.extend((*v as u16).to_le_bytes());
                ifd_bytes.extend([0, 0]);
            }
            Value::Inline(v) => ifd_bytes.extend(v.to_le_bytes()),
            Value::Out(bytes) => {
                ifd_bytes.extend(next.to_le_bytes());
                next += bytes.len() as u32;
                out_of_line.extend(bytes);
            }
        }
    }
    ifd_bytes.extend(0u32.to_le_bytes());
    file.extend(ifd_bytes);
    file.extend(out_of_line);
    file
}

/// The little-endian classic TIFF `classic` (as [`tiled_float_tiff_with`] writes it) as a BigTIFF
/// with the same blocks: the header grows by eight bytes, so every block moves by eight, and the
/// IFD is written again with 20-byte entries and the block offsets as LONG8, as the 50 km tiles
/// of the BEV carry them.
pub fn to_bigtiff(classic: &[u8]) -> Vec<u8> {
    let u16_at = |at: usize| u16::from_le_bytes(classic[at..at + 2].try_into().unwrap());
    let u32_at = |at: usize| u32::from_le_bytes(classic[at..at + 4].try_into().unwrap());
    let ifd = u32_at(4) as usize;
    let n = usize::from(u16_at(ifd));
    // The blocks and what lies between them keep their order, eight bytes later.
    let mut file = b"II+\0\x08\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    // The classic file pads its blocks to an even length, so the IFD of the BigTIFF is even too.
    file.extend_from_slice(&classic[8..ifd]);
    assert_eq!(
        file.len() % 2,
        0,
        "the classic file is padded to an even length"
    );
    let ifd_at = file.len() as u64;
    // (tag, type, count, the value when it fits in the entry, the bytes when it does not)
    type Entry = (u16, u16, u64, [u8; 8], Vec<u8>);
    let mut entries: Vec<Entry> = Vec::new();
    for i in 0..n {
        let at = ifd + 2 + 12 * i;
        let (tag, kind, count) = (u16_at(at), u16_at(at + 2), u64::from(u32_at(at + 4)));
        let size = match kind {
            3 => 2,
            4 => 4,
            12 => 8,
            _ => 1,
        };
        let len = size * count as usize;
        let mut bytes = if len <= 4 {
            classic[at + 8..at + 8 + len].to_vec()
        } else {
            let from = u32_at(at + 8) as usize;
            classic[from..from + len].to_vec()
        };
        let mut kind = kind;
        if tag == 324 {
            // The offsets of the blocks, moved by the longer header, as LONG8.
            kind = 16;
            bytes = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|b| (u64::from(u32::from_le_bytes(*b)) + 8).to_le_bytes())
                .collect();
        }
        let mut inline = [0u8; 8];
        if bytes.len() <= 8 {
            inline[..bytes.len()].copy_from_slice(&bytes);
            bytes.clear();
        }
        entries.push((tag, kind, count, inline, bytes));
    }
    let mut next = ifd_at + 8 + 20 * entries.len() as u64 + 8;
    let mut table = (entries.len() as u64).to_le_bytes().to_vec();
    let mut out_of_line: Vec<u8> = Vec::new();
    for (tag, kind, count, inline, bytes) in &entries {
        table.extend(tag.to_le_bytes());
        table.extend(kind.to_le_bytes());
        table.extend(count.to_le_bytes());
        if bytes.is_empty() {
            table.extend(inline);
        } else {
            table.extend(next.to_le_bytes());
            next += bytes.len() as u64;
            out_of_line.extend(bytes);
        }
    }
    table.extend(0u64.to_le_bytes());
    file.extend(table);
    file.extend(out_of_line);
    file[8..16].copy_from_slice(&ifd_at.to_le_bytes());
    file
}

/// A tiled 8-bit colour TIFF as Lantmäteriet writes its orthophoto: `samples` bytes a pixel,
/// Deflate, the horizontal predictor. The first of `levels` is the image on `grid` (its pixels row
/// by row), each further one an overview of the width and height it states.
pub fn tiled_colour_tiff(
    grid: &crate::raster::GridSpec,
    samples: u16,
    block: u32,
    levels: &[(u32, u32, Vec<u8>)],
) -> Vec<u8> {
    let mut file = b"II*\0\0\0\0\0".to_vec();
    // Where the pointer to the next directory is to be written.
    let mut link = 4;
    for (level, (width, height, pixels)) in levels.iter().enumerate() {
        let spp = usize::from(samples);
        assert_eq!(pixels.len(), (*width * *height) as usize * spp);
        let (mut offsets, mut counts) = (Vec::new(), Vec::new());
        for by in 0..height.div_ceil(block) {
            for bx in 0..width.div_ceil(block) {
                let mut raw = Vec::new();
                for y in 0..block {
                    let mut row = vec![0u8; block as usize * spp];
                    for x in 0..block {
                        let (px, py) = (bx * block + x, by * block + y);
                        if px < *width && py < *height {
                            let from = (py * width + px) as usize * spp;
                            let to = x as usize * spp;
                            row[to..to + spp].copy_from_slice(&pixels[from..from + spp]);
                        }
                    }
                    for i in (spp..row.len()).rev() {
                        row[i] = row[i].wrapping_sub(row[i - spp]);
                    }
                    raw.extend(row);
                }
                let compressed = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
                offsets.push(file.len() as u32);
                counts.push(compressed.len() as u32);
                file.extend(compressed);
            }
        }
        let mut long_array = |values: &[u32]| -> u32 {
            if values.len() == 1 {
                return values[0];
            }
            let at = file.len() as u32;
            file.extend(values.iter().flat_map(|v| v.to_le_bytes()));
            at
        };
        let n = offsets.len() as u32;
        let (offsets_at, counts_at) = (long_array(&offsets), long_array(&counts));
        let bits_at = file.len() as u32;
        file.extend((0..samples).flat_map(|_| 8u16.to_le_bytes()));
        // (tag, type, count, value or offset)
        let mut entries: Vec<(u16, u16, u32, u32)> = vec![
            (256, 4, 1, *width),
            (257, 4, 1, *height),
            (258, 3, u32::from(samples), bits_at),
            (259, 3, 1, 8),
            (262, 3, 1, 2),
            (277, 3, 1, u32::from(samples)),
            (284, 3, 1, 1),
            (317, 3, 1, 2),
            (322, 3, 1, block),
            (323, 3, 1, block),
            (324, 4, n, offsets_at),
            (325, 4, n, counts_at),
        ];
        if level == 0 {
            let mut double_array = |values: &[f64]| -> u32 {
                let at = file.len() as u32;
                file.extend(values.iter().flat_map(|v| v.to_le_bytes()));
                at
            };
            let scale = double_array(&[grid.pixel_size, grid.pixel_size, 0.0]);
            let tiepoint = double_array(&[0.0, 0.0, 0.0, grid.west, grid.north, 0.0]);
            entries.push((33550, 12, 3, scale));
            entries.push((33922, 12, 6, tiepoint));
        }
        let ifd = file.len() as u32;
        file[link..link + 4].copy_from_slice(&ifd.to_le_bytes());
        file.extend((entries.len() as u16).to_le_bytes());
        for (tag, kind, count, value) in entries {
            file.extend(tag.to_le_bytes());
            file.extend(kind.to_le_bytes());
            file.extend(count.to_le_bytes());
            file.extend(value.to_le_bytes());
        }
        link = file.len();
        file.extend(0u32.to_le_bytes());
    }
    file
}

/// A zip with the files of `entries`, by name.
pub fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write as _;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .expect("a file of the zip");
        zip.write_all(bytes).expect("its content");
    }
    zip.finish().expect("the zip").into_inner()
}
