// SPDX-License-Identifier: AGPL-3.0-or-later

//! The terrain model of Wallonia (MNT 2021-2022 of the SPW, 50 cm, CC BY 4.0). The SPW shows it
//! as a map service that answers with a picture, not with heights, and hands the model out as
//! files only: by the area in the Géoportail, or as one ZIP per province of 12 to 56 GB that the
//! server cannot serve in parts. So the model is a download that a person makes: the files
//! (GeoTIFF in Lambert 72 or Lambert 2008) go into one folder of the cache, and a fetch reads
//! those under the map area, of each only the blocks there. A fetch without them stops and says which area to ask for.

use std::fs::File;
use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::error::FetchError;
use freemapper_georef::crs::{BoundingBox, Crs, LatLon, ProjectedPoint};
use freemapper_sources::float_tiff::{decode_float_tiff_under, tiff_grid};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::warp::{Resample, sample};

use crate::flanders::pieces;
use crate::lambert72::Lambert72;
use crate::lambert2008;

/// The name of the terrain model as the log and the record name it.
pub const TERRAIN_LABEL: &str = "terrain model (SPW MNT 2021-2022)";

/// The source of the terrain model as the record names it.
pub const TERRAIN_SOURCE: &str = "SPW MNT 2021-2022";

/// The catalogue record of the terrain model.
pub const CATALOGUE: &str =
    "https://geoportail.wallonie.be/catalogue/a004e570-99d6-4fe5-b83d-49b774409278.html";

/// What a map area may leave without a height before the files count as not covering it.
pub const MAX_MISSING: f64 = 0.01;

/// What a position may lie beyond the edge of a file and still be read, in metres: the rows of
/// the grids do not run alike.
const MARGIN_M: f64 = 3.0;

/// The folder the files go into, shared by all projects.
pub fn folder(cache: &CacheDir) -> PathBuf {
    cache.provider_dir("belgium").join("mnt-wallonia")
}

/// The projected system of a file of the SPW.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Frame {
    /// Belgian Lambert 72 (EPSG:31370): eastings below 300 000 m in Wallonia.
    Lambert72,
    /// Belgian Lambert 2008 (EPSG:3812): eastings above 400 000 m in Wallonia.
    Lambert2008,
}

impl Frame {
    /// The system a file's grid is in, told from its position: the two never overlap in
    /// Wallonia.
    fn of(grid: &GridSpec) -> Self {
        if grid.west < 350_000.0 {
            Self::Lambert72
        } else {
            Self::Lambert2008
        }
    }

    fn forward(self, at: LatLon) -> ProjectedPoint {
        match self {
            Self::Lambert72 => {
                let p = Lambert72::forward(at);
                ProjectedPoint {
                    easting: p.easting,
                    northing: p.northing,
                }
            }
            Self::Lambert2008 => lambert2008::forward(at),
        }
    }
}

/// A file of the folder: its path and where it lies.
#[derive(Debug, Clone)]
struct Source {
    path: PathBuf,
    frame: Frame,
    bounds: BoundingBox,
}

/// The GeoTIFF files in `folder` by name, and what is wrong with those that name no grid.
fn sources(folder: &Path) -> (Vec<Source>, Vec<String>) {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("tif") || e.eq_ignore_ascii_case("tiff"))
        })
        .collect();
    files.sort();
    let (mut found, mut broken) = (Vec::new(), Vec::new());
    for path in files {
        let grid = File::open(&path)
            .map_err(|e| e.to_string())
            .and_then(|file| tiff_grid(std::io::BufReader::new(file)));
        match grid {
            Ok(grid) => found.push(Source {
                frame: Frame::of(&grid),
                bounds: grid.bounds(),
                path,
            }),
            Err(e) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                broken.push(format!("{name} cannot be read ({e})"));
            }
        }
    }
    (found, broken)
}

/// The box of `grid` (in `crs`) in `frame`, with [`MARGIN_M`] around it. `None` when a point of
/// its edge has no position.
fn box_in(grid: &GridSpec, crs: Crs, frame: Frame) -> Option<BoundingBox> {
    let b = grid.bounds();
    let steps = |min: f64, max: f64| {
        let n = ((max - min) / 100.0).ceil().max(1.0) as u32;
        (0..=n).map(move |i| min + (max - min) * f64::from(i) / f64::from(n))
    };
    let mut hull: Option<BoundingBox> = None;
    let mut take = |easting: f64, northing: f64| -> Option<()> {
        let p = frame.forward(crs.inverse(ProjectedPoint { easting, northing })?);
        let h = hull.get_or_insert(BoundingBox {
            min_e: p.easting,
            min_n: p.northing,
            max_e: p.easting,
            max_n: p.northing,
        });
        h.min_e = h.min_e.min(p.easting);
        h.max_e = h.max_e.max(p.easting);
        h.min_n = h.min_n.min(p.northing);
        h.max_n = h.max_n.max(p.northing);
        Some(())
    };
    for e in steps(b.min_e, b.max_e) {
        take(e, b.min_n)?;
        take(e, b.max_n)?;
    }
    for n in steps(b.min_n, b.max_n) {
        take(b.min_e, n)?;
        take(b.max_e, n)?;
    }
    hull.map(|h| h.buffered(MARGIN_M))
}

fn overlaps(a: &BoundingBox, b: &BoundingBox) -> bool {
    a.min_e < b.max_e && a.max_e > b.min_e && a.min_n < b.max_n && a.max_n > b.min_n
}

/// The text that tells a person which files to get: the area in Lambert 2008 (rounded outward
/// to 100 m) and in degrees, the page, and the folder.
fn instructions(folder: &Path, grid: &GridSpec, crs: Crs, found: &str) -> String {
    let area = box_in(grid, crs, Frame::Lambert2008);
    let corners: Vec<LatLon> = {
        let b = grid.bounds();
        [(b.min_e, b.min_n), (b.max_e, b.max_n)]
            .into_iter()
            .filter_map(|(easting, northing)| crs.inverse(ProjectedPoint { easting, northing }))
            .collect()
    };
    let down = |v: f64| (v / 100.0).floor() * 100.0;
    let up = |v: f64| (v / 100.0).ceil() * 100.0;
    let metres = area.map_or_else(String::new, |a| {
        format!(
            "E {} to {} and N {} to {} in Belgian Lambert 2008 (EPSG:3812), ",
            down(a.min_e),
            up(a.max_e),
            down(a.min_n),
            up(a.max_n)
        )
    });
    let degrees = match corners.as_slice() {
        [sw, ne] => format!(
            "from {:.4}° N, {:.4}° E to {:.4}° N, {:.4}° E",
            sw.lat, sw.lon, ne.lat, ne.lon
        ),
        _ => String::new(),
    };
    format!(
        "{found}the {TERRAIN_LABEL} is a download that a person makes (freemapper cannot fetch \
         it: the SPW gives it out as files only). Get the GeoTIFF files of \"Relief de la \
         Wallonie - Modèle Numérique de Terrain (MNT) 2021-2022\" at {CATALOGUE} for the area \
         {metres}{degrees} (CC BY 4.0), put them into {} and run freemapper again. A file of \
         Lambert 72 or Lambert 2008 will do",
        folder.display()
    )
}

/// The terrain model over `bbox` (the CRS `crs` of the map) on the 1 m grid of the area, read from
/// the files in `folder`. A map area that no file covers is an error that says what to get.
pub fn read_terrain(
    folder: &Path,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Raster<f32>, FetchError> {
    let out = read_files(folder, bbox, crs)?;
    let missing = out.data.iter().filter(|z| z.is_nan()).count() as f64 / out.data.len() as f64;
    if missing > MAX_MISSING {
        return Err(incomplete(folder, bbox, crs, missing));
    }
    Ok(out)
}

/// The error for files that leave the share `missing` (0 to 1) of the Walloon part of the map area
/// without a height: it says what to get.
pub fn incomplete(folder: &Path, bbox: &BoundingBox, crs: Crs, missing: f64) -> FetchError {
    let found = format!(
        "The files in the folder leave {:.0} % of the map area without a height: ",
        missing * 100.0
    );
    FetchError::Http {
        url: CATALOGUE.to_string(),
        message: instructions(folder, &GridSpec::covering(bbox, 1.0), crs, &found),
    }
}

/// The heights the files hold over `bbox` on the 1 m grid of the area, `NaN` where none does. An
/// area that no file lies under is an error that says what to get; how much stays `NaN` is for
/// the caller to judge.
pub fn read_files(folder: &Path, bbox: &BoundingBox, crs: Crs) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let refused = |message: String| FetchError::Http {
        url: CATALOGUE.to_string(),
        message,
    };
    let (all, broken) = sources(folder);
    let mut rasters: Vec<(Frame, Raster<f32>)> = Vec::new();
    for source in &all {
        let Some(wanted) = box_in(&grid, crs, source.frame) else {
            continue;
        };
        if overlaps(&wanted, &source.bounds) {
            let file = File::open(&source.path)
                .map_err(|e| refused(format!("{}: {e}", source.path.display())))?;
            let raster = decode_float_tiff_under(std::io::BufReader::new(file), &wanted)
                .map_err(|e| refused(format!("{}: {e}", source.path.display())))?;
            rasters.extend(raster.map(|raster| (source.frame, raster)));
        }
    }
    if rasters.is_empty() {
        let found = if all.is_empty() {
            let broken: String = broken.iter().map(|b| format!(" ({b})")).collect();
            format!("No GeoTIFF file is in {}{broken}: ", folder.display())
        } else {
            format!(
                "None of the {} files in the folder lies under the map area: ",
                all.len()
            )
        };
        return Err(refused(instructions(folder, &grid, crs, &found)));
    }
    let mut out = Raster::filled(grid, f32::NAN);
    for piece in pieces(&grid) {
        let mut part = Raster::filled(piece, f32::NAN);
        for y in 0..piece.height {
            for x in 0..piece.width {
                let easting = piece.west + f64::from(x) + 0.5;
                let northing = piece.north - f64::from(y) - 0.5;
                let Some(at) = crs.inverse(ProjectedPoint { easting, northing }) else {
                    continue;
                };
                for (frame, raster) in &rasters {
                    let p = frame.forward(at);
                    if let Some(z) = sample(raster, p.easting, p.northing, Resample::Bilinear) {
                        part.set(x, y, z);
                        break;
                    }
                }
            }
        }
        out.paste(&part).map_err(|e| refused(e.to_string()))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_sources::float_tiff::encode_float_geotiff;

    /// Namur, the citadel.
    const NAMUR: LatLon = LatLon {
        lat: 50.4580,
        lon: 4.8560,
    };

    fn map_area(crs: Crs) -> BoundingBox {
        let c = crs.forward(NAMUR);
        BoundingBox {
            min_e: c.easting - 50.0,
            min_n: c.northing - 50.0,
            max_e: c.easting + 50.0,
            max_n: c.northing + 50.0,
        }
    }

    /// A file of 50 cm pixels that holds a plane, east 0.1 m per metre, south 0.06 m per metre, over the box `around` in
    /// `frame`.
    fn file(folder: &Path, name: &str, frame: Frame, around: f64) {
        let c = frame.forward(NAMUR);
        let west = (c.easting - around).floor();
        let north = (c.northing + around).ceil();
        let side = (2.0 * around / 0.5) as u32;
        let grid = GridSpec {
            west,
            north,
            pixel_size: 0.5,
            width: side,
            height: side,
        };
        let mut raster = Raster::filled(grid, 0.0_f32);
        for y in 0..side {
            for x in 0..side {
                raster.set(x, y, 150.0 + 0.05 * x as f32 - 0.03 * y as f32);
            }
        }
        std::fs::write(folder.join(name), encode_float_geotiff(&raster).unwrap()).unwrap();
    }

    #[test]
    fn a_file_in_lambert_2008_gives_the_heights_on_the_grid_of_the_map() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), "mnt-3812.tif", Frame::Lambert2008, 200.0);
        let raster = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31).unwrap();
        assert!(raster.data.iter().all(|z| !z.is_nan()));
        // Heights climb to the east.
        let (west, east) = (raster.get(10, 50), raster.get(90, 50));
        assert!(east > west + 3.0, "{west} {east}");
        assert!((150.0..175.0).contains(&west), "{west}");
    }

    #[test]
    fn a_file_in_lambert_72_does_the_same() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), "mnt-31370.tif", Frame::Lambert72, 200.0);
        let raster = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31).unwrap();
        assert!(raster.data.iter().all(|z| !z.is_nan()));
    }

    #[test]
    fn an_empty_folder_stops_with_the_area_to_get_and_the_folder() {
        let folder = tempfile::tempdir().unwrap();
        let error = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("No GeoTIFF file is in"), "{error}");
        assert!(
            error.contains(&folder.path().display().to_string()),
            "{error}"
        );
        assert!(error.contains("EPSG:3812"), "{error}");
        assert!(error.contains("50.45"), "{error}");
        assert!(error.contains("CC BY 4.0"), "{error}");
    }

    #[test]
    fn a_file_that_covers_only_a_part_of_the_area_is_not_enough() {
        let folder = tempfile::tempdir().unwrap();
        // 20 m around the centre: the area is 100 m wide.
        file(folder.path(), "small.tif", Frame::Lambert2008, 20.0);
        let error = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("without a height"), "{error}");
    }

    #[test]
    fn a_file_elsewhere_in_the_folder_is_not_read() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("notes.txt"), "no tiff").unwrap();
        std::fs::write(folder.path().join("broken.tif"), "no tiff either").unwrap();
        let error = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("No GeoTIFF file is in"), "{error}");
    }

    fn square(min_e: f64, min_n: f64, side: f64) -> BoundingBox {
        BoundingBox {
            min_e,
            min_n,
            max_e: min_e + side,
            max_n: min_n + side,
        }
    }

    #[test]
    fn boxes_overlap_only_where_they_share_ground() {
        let a = square(0.0, 0.0, 10.0);
        assert!(overlaps(&a, &square(5.0, 5.0, 10.0)));
        assert!(overlaps(&a, &square(-5.0, -5.0, 10.0)));
        assert!(overlaps(&a, &square(2.0, 2.0, 2.0)));
        // Touching along an edge is no overlap.
        assert!(!overlaps(&a, &square(10.0, 0.0, 10.0)));
        assert!(!overlaps(&a, &square(-10.0, 0.0, 10.0)));
        assert!(!overlaps(&a, &square(0.0, 10.0, 10.0)));
        assert!(!overlaps(&a, &square(0.0, -10.0, 10.0)));
        // Apart in one direction is enough to be apart.
        assert!(!overlaps(&a, &square(20.0, 5.0, 10.0)));
        assert!(!overlaps(&a, &square(5.0, 20.0, 10.0)));
        assert!(!overlaps(&a, &square(-20.0, 5.0, 10.0)));
        assert!(!overlaps(&a, &square(5.0, -20.0, 10.0)));
    }

    #[test]
    fn the_folder_is_the_one_of_belgium_in_the_cache() {
        let cache = CacheDir::new(PathBuf::from("/cache"));
        assert_eq!(folder(&cache), PathBuf::from("/cache/belgium/mnt-wallonia"));
    }

    #[test]
    fn the_system_of_a_file_is_told_from_where_its_west_edge_lies() {
        let at = |west: f64| {
            Frame::of(&GridSpec {
                west,
                north: 0.0,
                pixel_size: 1.0,
                width: 1,
                height: 1,
            })
        };
        assert_eq!(at(349_999.0), Frame::Lambert72);
        assert_eq!(at(350_000.0), Frame::Lambert2008);
    }

    #[test]
    fn the_heights_come_from_the_position_they_lie_at() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), "mnt.tif", Frame::Lambert2008, 200.0);
        let area = map_area(Crs::Utm31);
        let raster = read_terrain(folder.path(), &area, Crs::Utm31).unwrap();
        let tiff = tiff_grid(File::open(folder.path().join("mnt.tif")).unwrap()).unwrap();
        for (x, y) in [(5, 5), (50, 50), (95, 20), (20, 95)] {
            let e = raster.grid.west + (f64::from(x) + 0.5);
            let n = raster.grid.north - (f64::from(y) + 0.5);
            let at = Crs::Utm31
                .inverse(ProjectedPoint {
                    easting: e,
                    northing: n,
                })
                .unwrap();
            let p = Frame::Lambert2008.forward(at);
            let want = 150.0 + 0.05 * ((p.easting - tiff.west) / 0.5 - 0.5)
                - 0.03 * ((tiff.north - p.northing) / 0.5 - 0.5);
            let got = f64::from(raster.get(x, y));
            assert!((got - want).abs() < 0.02, "{x} {y}: {got} vs {want}");
        }
    }

    #[test]
    fn the_instructions_name_the_area_rounded_outward_in_both_systems() {
        let folder = tempfile::tempdir().unwrap();
        let area = map_area(Crs::Utm31);
        let error = read_terrain(folder.path(), &area, Crs::Utm31)
            .unwrap_err()
            .to_string();
        let grid = GridSpec::covering(&area, 1.0);
        let corners: Vec<ProjectedPoint> = [
            (grid.west, grid.north - f64::from(grid.height)),
            (grid.west + f64::from(grid.width), grid.north),
        ]
        .into_iter()
        .map(|(e, n)| {
            Frame::Lambert2008.forward(
                Crs::Utm31
                    .inverse(ProjectedPoint {
                        easting: e,
                        northing: n,
                    })
                    .unwrap(),
            )
        })
        .collect();
        let down = |v: f64| (v / 100.0).floor() * 100.0;
        let up = |v: f64| (v / 100.0).ceil() * 100.0;
        let e = format!(
            "E {} to {}",
            down(corners[0].easting - 3.0),
            up(corners[1].easting + 3.0)
        );
        assert!(error.contains(&e), "{e} in {error}");
        let sw = Crs::Utm31
            .inverse(ProjectedPoint {
                easting: grid.west,
                northing: grid.north - f64::from(grid.height),
            })
            .unwrap();
        assert!(
            error.contains(&format!("from {:.4}° N, {:.4}° E", sw.lat, sw.lon)),
            "{error}"
        );
    }

    #[test]
    fn a_small_hole_without_a_height_is_no_reason_to_stop() {
        let folder = tempfile::tempdir().unwrap();
        file(folder.path(), "mnt.tif", Frame::Lambert2008, 200.0);
        // Blank a patch of 6 m × 6 m around the middle: well under 1 % of the area.
        let path = folder.path().join("mnt.tif");
        let bytes = std::fs::read(&path).unwrap();
        let mut raster = freemapper_sources::float_tiff::decode_float_tiff(&bytes).unwrap();
        let (cx, cy) = (raster.grid.width / 2, raster.grid.height / 2);
        for y in cy - 6..cy + 6 {
            for x in cx - 6..cx + 6 {
                raster.set(x, y, -99_999.0);
            }
        }
        std::fs::write(&path, encode_float_geotiff(&raster).unwrap()).unwrap();
        let raster = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31).unwrap();
        let missing = raster.data.iter().filter(|z| z.is_nan()).count();
        assert!(
            missing > 0 && missing * 100 < raster.data.len(),
            "{missing}"
        );
    }

    /// A tiled GeoTIFF of `side` × `side` px of 50 cm around Namur in Lambert 2008, as large on
    /// paper as a province: every tile points at the same block, all of one height, except that
    /// the tiles farther than `sound_m` from the centre point past the end of the file.
    fn vast_file(path: &Path, side: u32, sound_m: f64) {
        const BLOCK: u32 = 256;
        let c = Frame::Lambert2008.forward(NAMUR);
        let half = f64::from(side) * 0.25;
        let (west, north) = ((c.easting - half).floor(), (c.northing + half).ceil());
        let across = side.div_ceil(BLOCK);
        let tiles = across * across;
        let block_bytes = BLOCK * BLOCK * 4;
        let mut tail: Vec<u8> = Vec::new();
        const ENTRIES: u16 = 12;
        let tail_at = 8 + 2 + u32::from(ENTRIES) * 12 + 4;
        let mut ifd: Vec<u8> = Vec::new();
        let mut entry = |tag: u16, kind: u16, count: u32, value: u32| {
            ifd.extend(tag.to_le_bytes());
            ifd.extend(kind.to_le_bytes());
            ifd.extend(count.to_le_bytes());
            ifd.extend(value.to_le_bytes());
        };
        let mut put = |bytes: Vec<u8>| {
            let at = tail_at + tail.len() as u32;
            tail.extend(bytes);
            at
        };
        let block = put(
            std::iter::repeat_n(172.0_f32.to_le_bytes(), (BLOCK * BLOCK) as usize)
                .flatten()
                .collect(),
        );
        let offset = |i: u32| {
            let middle = |i: u32| (f64::from(i * BLOCK + BLOCK / 2) * 0.5 - half).abs();
            if middle(i % across) < sound_m && middle(i / across) < sound_m {
                block
            } else {
                u32::MAX - block_bytes
            }
        };
        let offsets = put((0..tiles).flat_map(|i| offset(i).to_le_bytes()).collect());
        let counts = put((0..tiles).flat_map(|_| block_bytes.to_le_bytes()).collect());
        let doubles = |v: &[f64]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let scale = put(doubles(&[0.5, 0.5, 0.0]));
        let tie = put(doubles(&[0.0, 0.0, 0.0, west, north, 0.0]));
        entry(256, 4, 1, side);
        entry(257, 4, 1, side);
        entry(258, 3, 1, 32);
        entry(259, 3, 1, 1);
        entry(262, 3, 1, 1);
        entry(322, 4, 1, BLOCK);
        entry(323, 4, 1, BLOCK);
        entry(324, 4, tiles, offsets);
        entry(325, 4, tiles, counts);
        entry(339, 3, 1, 3);
        entry(33550, 12, 3, scale);
        entry(33922, 12, 6, tie);
        let mut file = b"II\x2a\0\x08\0\0\0".to_vec();
        file.extend(ENTRIES.to_le_bytes());
        file.extend(ifd);
        file.extend(0u32.to_le_bytes());
        file.extend(tail);
        std::fs::write(path, file).unwrap();
    }

    /// 40 000 × 40 000 px are 6.4 GB of heights. Only the blocks under the map are read: those
    /// farther than 300 m from its centre cannot be.
    #[test]
    fn a_file_far_larger_than_memory_is_read_under_the_map_only() {
        let folder = tempfile::tempdir().unwrap();
        vast_file(&folder.path().join("province.tif"), 40_000, 300.0);
        let raster = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31).unwrap();
        assert!(raster.data.iter().all(|z| *z == 172.0));
    }

    /// A file nobody can read must not pass for a missing one: the person did download it.
    #[test]
    fn a_file_that_cannot_be_read_is_named_in_the_error() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("half.tif"), "no tiff").unwrap();
        let error = read_terrain(folder.path(), &map_area(Crs::Utm31), Crs::Utm31)
            .unwrap_err()
            .to_string();
        assert!(error.contains("half.tif cannot be read"), "{error}");
        assert!(!error.contains("one per province"), "{error}");
    }
}
