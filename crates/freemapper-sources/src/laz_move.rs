// SPDX-License-Identifier: AGPL-3.0-or-later

//! Point clouds in the CRS of a country, converted into the CRS of the map: the engine reads only
//! clouds in that one, so an adapter converts each tile once and keeps it in the cache.

use std::fs::File;
use std::path::Path;

use freemapper_adapter_api::pointcloud::{PointCloudRecord, PointCloudTile};
use freemapper_georef::crs::{BoundingBox, ProjectedPoint};

/// The returns read at a time, so that a tile never lies in the memory as a whole.
const CHUNK_POINTS: u64 = 1 << 20;

/// The highest number of a return the header of a LAS 1.2 file can count (1.4 counts 15).
const MAX_RETURN_NUMBER: u8 = 5;

/// Writes the returns of the LAS or LAZ file `from` (told apart by the extension) into the LAZ
/// file `to`: the same returns with the same classes, echoes and times, their positions moved by
/// `project`, their heights kept.
pub fn convert(
    from: &Path,
    to: &Path,
    project: impl Fn(ProjectedPoint) -> ProjectedPoint,
) -> Result<(), String> {
    let mut reader = las::Reader::from_path(from).map_err(|e| e.to_string())?;
    let source = reader.header().clone();
    let bounds = source.bounds();
    // The box of the converted tile: the corners of the box of the source, moved.
    let corners = [
        (bounds.min.x, bounds.min.y),
        (bounds.min.x, bounds.max.y),
        (bounds.max.x, bounds.min.y),
        (bounds.max.x, bounds.max.y),
    ]
    .map(|(easting, northing)| project(ProjectedPoint { easting, northing }));
    let low = |f: fn(&ProjectedPoint) -> f64| corners.iter().map(f).fold(f64::INFINITY, f64::min);
    let (west, south) = (low(|p| p.easting), low(|p| p.northing));
    let transform = |scale: f64, offset: f64| las::Transform { scale, offset };
    // The formats 6 and up (LAS 1.4, as COPC files have them) do not fit a 1.2 header.
    let extended = source.point_format().is_extended;
    let mut builder = las::Builder::from((1, if extended { 4 } else { 2 }));
    // `Writer::from_path` decides on compression by the extension, which a part file does not
    // have, so the format says it and the writer is made from the file itself.
    builder.point_format = las::point::Format {
        is_compressed: true,
        ..*source.point_format()
    };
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
    let max_return = if extended { 15 } else { MAX_RETURN_NUMBER };
    let result = move_returns(&mut reader, &source, &mut writer, project, max_return);
    if result.is_err() {
        // A writer that is dropped half way finishes its chunk once more, which the compressor of
        // the `laz` crate cannot do after an error (it panics on a position below its start); the
        // part file is deleted by the caller anyway.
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
    project: impl Fn(ProjectedPoint) -> ProjectedPoint,
    max_return: u8,
) -> Result<(), String> {
    let mut chunk = las::PointDataBuilder::new().for_header(source).build();
    while reader
        .fill_points(CHUNK_POINTS, &mut chunk)
        .map_err(|e| e.to_string())?
        > 0
    {
        for point in chunk.points() {
            let mut point = point.map_err(|e| e.to_string())?;
            let moved = project(ProjectedPoint {
                easting: point.x,
                northing: point.y,
            });
            point.x = moved.easting;
            point.y = moved.northing;
            // Some files hold a sixth and a seventh return. `derive` asks only whether a return
            // was the only one.
            point.return_number = point.return_number.min(max_return);
            // `las` reads a near infrared of zero as none and then refuses to write the point.
            if writer.header().point_format().has_nir {
                point.nir.get_or_insert(0);
            }
            writer.write_point(point).map_err(|e| e.to_string())?;
        }
    }
    writer.close().map_err(|e| e.to_string())
}

/// Offline: the converted tiles in `dir` whose box meets `bbox`, by name. A file whose name is
/// none by `is_name`, or that cannot be read, is left out.
pub fn cached_tiles(
    dir: &Path,
    bbox: &BoundingBox,
    is_name: impl Fn(&str) -> bool,
) -> Vec<PointCloudTile> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A LAS file of returns at (x, y, number of the return).
    fn las_file(path: &Path, returns: &[(f64, f64, u8)]) {
        let mut builder = las::Builder::from((1, 2));
        builder.point_format = las::point::Format::new(1).unwrap();
        let mut writer = las::Writer::from_path(path, builder.into_header().unwrap()).unwrap();
        for &(x, y, number) in returns {
            writer
                .write_point(las::Point {
                    x,
                    y,
                    z: 7.5,
                    return_number: number,
                    number_of_returns: number,
                    gps_time: Some(1.0),
                    ..las::Point::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
    }

    /// `las` reads a near infrared value of zero as none, and its writer then refuses the point
    /// (point format 8, as the clouds of Estonia have it).
    #[test]
    fn a_return_without_near_infrared_light_is_moved_like_any_other() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("source.las");
        let mut builder = las::Builder::from((1, 4));
        builder.point_format = las::point::Format::new(8).unwrap();
        let mut writer = las::Writer::from_path(&from, builder.into_header().unwrap()).unwrap();
        writer
            .write_point(las::Point {
                return_number: 1,
                number_of_returns: 1,
                gps_time: Some(1.0),
                color: Some(las::Color::new(1, 2, 3)),
                nir: Some(0),
                ..las::Point::default()
            })
            .unwrap();
        writer.close().unwrap();
        convert(&from, &dir.path().join("a-1.laz"), |p| p).unwrap();
    }

    #[test]
    fn the_returns_are_moved_and_the_tile_is_found_again_by_its_box() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("source.las");
        las_file(&from, &[(100.0, 200.0, 1), (110.0, 220.0, 5)]);
        let to = dir.path().join("a-1.laz");
        convert(&from, &to, |p| ProjectedPoint {
            easting: p.easting + 1000.0,
            northing: p.northing + 5000.0,
        })
        .unwrap();
        let mut reader = las::Reader::from_path(&to).unwrap();
        assert!(reader.header().point_format().is_compressed);
        // Ten metres below the lowest corner of the moved box.
        let at = reader.header().transforms();
        assert_eq!((at.x.offset, at.y.offset), (1090.0, 5190.0));
        let header = reader.header().clone();
        let mut chunk = las::PointDataBuilder::new().for_header(&header).build();
        reader.fill_points(10, &mut chunk).unwrap();
        let points: Vec<_> = chunk.points().map(Result::unwrap).collect();
        assert_eq!(points.len(), 2);
        assert!((points[1].x - 1110.0).abs() < 0.006 && (points[1].y - 5220.0).abs() < 0.006);
        assert_eq!((points[1].z, points[1].return_number), (7.5, 5));

        let find = |min_e: f64, max_e: f64, named: bool| {
            let bbox = BoundingBox {
                min_e,
                min_n: 5210.0,
                max_e,
                max_n: 5300.0,
            };
            cached_tiles(dir.path(), &bbox, |_| named)
        };
        let found = find(1105.0, 1200.0, true);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].record.tile, "a-1");
        assert!(find(1111.0, 1200.0, true).is_empty());
        assert!(find(1105.0, 1200.0, false).is_empty());
    }
}
