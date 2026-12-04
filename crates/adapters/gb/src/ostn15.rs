// SPDX-License-Identifier: AGPL-3.0-or-later

//! Inverse lookup in the Ordnance Survey OSTN15 horizontal shift GeoTIFF.

use std::io::Cursor;

use freemapper_georef::crs::{LatLon, ProjectedPoint};
use freemapper_georef::tm::{Ellipsoid, TransverseMercator};
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;

const NATIONAL_GRID: TransverseMercator = TransverseMercator {
    ellipsoid: Ellipsoid {
        a: 6_377_563.396,
        f: 1.0 / 299.324_964_6,
    },
    lat0: 49.0,
    lon0: -2.0,
    k0: 0.999_601_271_7,
    false_easting: 400_000.0,
    false_northing: -100_000.0,
};

pub(crate) struct Ostn15 {
    west: f64,
    north: f64,
    dx: f64,
    dy: f64,
    width: usize,
    height: usize,
    offsets: Vec<f32>,
}

impl Ostn15 {
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let message = |e: tiff::TiffError| e.to_string();
        let mut image = Decoder::new(Cursor::new(bytes)).map_err(message)?;
        let (width, height) = image.dimensions().map_err(message)?;
        if width < 2 || height < 2 || u64::from(width) * u64::from(height) > 2_000_000 {
            return Err("invalid OSTN15 grid size".into());
        }
        let scale = image
            .get_tag_f64_vec(Tag::ModelPixelScaleTag)
            .map_err(message)?;
        let tie = image
            .get_tag_f64_vec(Tag::ModelTiepointTag)
            .map_err(message)?;
        let keys = image
            .get_tag_u16_vec(Tag::GeoKeyDirectoryTag)
            .map_err(message)?;
        let planar = image
            .get_tag_unsigned::<u16>(Tag::PlanarConfiguration)
            .map_err(message)?;
        let samples = image
            .get_tag_unsigned::<u16>(Tag::SamplesPerPixel)
            .map_err(message)?;
        let ([dx, dy, _], [0.0, 0.0, _, west, north, _]) = (scale.as_slice(), tie.as_slice())
        else {
            return Err("invalid OSTN15 georeferencing".into());
        };
        let has_key = |key, value| {
            keys.get(4..)
                .is_some_and(|keys| keys.as_chunks::<4>().0.contains(&[key, 0, 1, value]))
        };
        if !has_key(1025, 2)
            || !has_key(2048, 4277)
            || planar != 2
            || samples != 4
            || !west.is_finite()
            || !north.is_finite()
            || !dx.is_finite()
            || !dy.is_finite()
            || *dx <= 0.0
            || *dy <= 0.0
        {
            return Err("expected the planar OSTN15 grid in geographic OSGB36".into());
        }
        let (chunk_w, chunk_h) = image.chunk_dimensions();
        let across = width.div_ceil(chunk_w);
        let chunks = across * height.div_ceil(chunk_h);
        let count = match image.get_chunk_type() {
            tiff::decoder::ChunkType::Tile => image.tile_count(),
            tiff::decoder::ChunkType::Strip => image.strip_count(),
        }
        .map_err(message)?;
        if count != 4 * chunks {
            return Err("incomplete OSTN15 sample planes".into());
        }
        let mut offsets = vec![0.0; 2 * width as usize * height as usize];
        // Read one chunk at a time. The TIFF bulk reader miscalculates the output
        // buffer for a partial edge tile in a later plane of the published grid.
        for plane in 0..2 {
            for tile in 0..chunks {
                let index = plane * chunks + tile;
                let x = tile % across * chunk_w;
                let y = tile / across * chunk_h;
                let valid_w = chunk_w.min(width - x) as usize;
                let valid_h = chunk_h.min(height - y) as usize;
                let stride = image.chunk_data_dimensions(index).0 as usize;
                let DecodingResult::F32(values) = image.read_chunk(index).map_err(message)? else {
                    return Err("OSTN15 samples must be Float32".into());
                };
                let start = (plane * width * height + y * width + x) as usize;
                for row in 0..valid_h {
                    let dst = start + row * width as usize;
                    let src = row * stride;
                    let line = values
                        .get(src..src + valid_w)
                        .ok_or("incomplete OSTN15 chunk")?;
                    offsets[dst..dst + valid_w].copy_from_slice(line);
                }
            }
        }
        let width = width as usize;
        let height = height as usize;
        Ok(Self {
            west: *west,
            north: *north,
            dx: *dx,
            dy: *dy,
            width,
            height,
            offsets,
        })
    }

    fn shift_at(&self, at: LatLon) -> Option<LatLon> {
        let x = (at.lon - self.west) / self.dx;
        let y = (self.north - at.lat) / self.dy;
        if !(0.0..=(self.width - 1) as f64).contains(&x)
            || !(0.0..=(self.height - 1) as f64).contains(&y)
        {
            return None;
        }
        let col = (x as usize).min(self.width - 2);
        let row = (y as usize).min(self.height - 2);
        let tx = x - col as f64;
        let ty = y - row as f64;
        let at = row * self.width + col;
        let interpolate = |plane| {
            let at = at + plane * self.width * self.height;
            let top =
                f64::from(self.offsets[at]) * (1.0 - tx) + f64::from(self.offsets[at + 1]) * tx;
            let bottom = f64::from(self.offsets[at + self.width]) * (1.0 - tx)
                + f64::from(self.offsets[at + self.width + 1]) * tx;
            (top * (1.0 - ty) + bottom * ty) / 3600.0
        };
        let lat = interpolate(0);
        let lon = interpolate(1);
        (lat.abs() < 1.0 / 60.0 && lon.abs() < 1.0 / 60.0).then_some(LatLon { lat, lon })
    }

    /// The grid gives OSGB36 to ETRS89 offsets. Solve its inverse at the desired ETRS89 point.
    pub(crate) fn to_national_grid(&self, etrs89: LatLon) -> Option<ProjectedPoint> {
        self.invert(etrs89, 1e-11)
    }

    /// The inverse, taken as found once a step moves the position by less than `tolerance` degrees.
    fn invert(&self, etrs89: LatLon, tolerance: f64) -> Option<ProjectedPoint> {
        let mut osgb = etrs89;
        for _ in 0..8 {
            let shift = self.shift_at(osgb)?;
            let next = LatLon {
                lat: etrs89.lat - shift.lat,
                lon: etrs89.lon - shift.lon,
            };
            if (next.lat - osgb.lat).abs().max((next.lon - osgb.lon).abs()) < tolerance {
                let (easting, northing) = NATIONAL_GRID.forward(next.lat, next.lon);
                return Some(ProjectedPoint { easting, northing });
            }
            osgb = next;
        }
        None
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// What a TIFF of the OSTN15 kind says about itself; the defaults are a valid grid.
    pub(crate) struct Spec {
        pub width: u32,
        pub height: u32,
        pub rows_per_strip: u32,
        pub scale: Vec<f64>,
        pub tie: Vec<f64>,
        pub keys: Vec<u16>,
        pub planar: u16,
        pub samples: u16,
        /// The planes of the latitude and longitude offsets (row by row).
        pub lat: Vec<f32>,
        pub lon: Vec<f32>,
    }

    pub(crate) fn keys(model: u16, crs: u16) -> Vec<u16> {
        vec![1, 1, 0, 2, 1025, 0, 1, model, 2048, 0, 1, crs]
    }

    impl Spec {
        pub(crate) fn new(width: u32, height: u32) -> Self {
            let cells = (width * height) as usize;
            Self {
                width,
                height,
                rows_per_strip: height,
                scale: vec![0.5, 0.25, 0.0],
                tie: vec![0.0, 0.0, 0.0, -3.0, 52.0, 0.0],
                keys: keys(2, 4277),
                planar: 2,
                samples: 4,
                lat: (0..cells).map(|i| i as f32).collect(),
                lon: (0..cells).map(|i| 100.0 + i as f32).collect(),
            }
        }

        pub(crate) fn bytes(&self) -> Vec<u8> {
            let strips = self.height.div_ceil(self.rows_per_strip);
            let row = self.width as usize * 4;
            let zero = vec![0.0_f32; self.lat.len()];
            let mut data = Vec::new();
            let mut offsets = Vec::new();
            let mut sizes = Vec::new();
            let width = self.width as usize;
            for strip in 0..strips {
                let first = (strip * self.rows_per_strip) as usize;
                let last = ((strip + 1) * self.rows_per_strip).min(self.height) as usize;
                if self.planar == 1 {
                    // The four samples of a pixel side by side.
                    offsets.push(8 + data.len() as u32);
                    for i in first * width..last * width {
                        for value in [self.lat[i], self.lon[i], 0.0, 0.0] {
                            data.extend(value.to_le_bytes());
                        }
                    }
                    sizes.push(((last - first) * row * 4) as u32);
                }
            }
            for plane in [&self.lat, &self.lon, &zero, &zero]
                .into_iter()
                .take(usize::from(self.samples))
            {
                if self.planar == 1 {
                    break;
                }
                for strip in 0..strips {
                    let first = (strip * self.rows_per_strip) as usize;
                    let last = ((strip + 1) * self.rows_per_strip).min(self.height) as usize;
                    offsets.push(8 + data.len() as u32);
                    for value in &plane[first * width..last * width] {
                        data.extend(value.to_le_bytes());
                    }
                    sizes.push(((last - first) * row) as u32);
                }
            }
            let base = 8 + data.len() as u32;
            let mut extra: Vec<u8> = Vec::new();
            let mut entries: Vec<(u16, u16, u32, Vec<u8>)> = Vec::new();
            let shorts = |v: &[u16]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
            let longs = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
            let doubles = |v: &[f64]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
            let samples = usize::from(self.samples);
            entries.push((256, 4, 1, longs(&[self.width])));
            entries.push((257, 4, 1, longs(&[self.height])));
            entries.push((258, 3, samples as u32, shorts(&vec![32; samples])));
            entries.push((259, 3, 1, shorts(&[1])));
            entries.push((262, 3, 1, shorts(&[1])));
            entries.push((273, 4, offsets.len() as u32, longs(&offsets)));
            entries.push((277, 3, 1, shorts(&[self.samples])));
            entries.push((278, 4, 1, longs(&[self.rows_per_strip])));
            entries.push((279, 4, sizes.len() as u32, longs(&sizes)));
            entries.push((284, 3, 1, shorts(&[self.planar])));
            entries.push((339, 3, samples as u32, shorts(&vec![3; samples])));
            entries.push((33550, 12, self.scale.len() as u32, doubles(&self.scale)));
            entries.push((33922, 12, self.tie.len() as u32, doubles(&self.tie)));
            entries.push((34735, 3, self.keys.len() as u32, shorts(&self.keys)));
            let mut table = Vec::new();
            for (tag, kind, count, value) in &entries {
                table.extend(tag.to_le_bytes());
                table.extend(kind.to_le_bytes());
                table.extend(count.to_le_bytes());
                if value.len() <= 4 {
                    let mut inline = value.clone();
                    inline.resize(4, 0);
                    table.extend(inline);
                } else {
                    table.extend((base + extra.len() as u32).to_le_bytes());
                    extra.extend(value);
                }
            }
            let ifd = base + extra.len() as u32;
            let mut out = b"II*\0".to_vec();
            out.extend(ifd.to_le_bytes());
            out.extend(data);
            out.extend(extra);
            out.extend((entries.len() as u16).to_le_bytes());
            out.extend(table);
            out.extend(0_u32.to_le_bytes());
            out
        }

        pub(crate) fn refused(&self) -> String {
            match Ostn15::decode(&self.bytes()) {
                Ok(_) => panic!("the grid was accepted"),
                Err(message) => message,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn converts_etrs89_to_the_british_national_grid_at_london() {
        let grid = Ostn15::decode(include_bytes!("../tests/fixtures/ostn15-london.tif")).unwrap();
        let p = grid
            .to_national_grid(LatLon {
                lon: -0.1,
                lat: 51.5,
            })
            .expect("within OSTN15");
        // PROJ with the full OSTN15 grid, then Airy 1830 Transverse Mercator.
        assert!((p.easting - 531_977.531_642).abs() < 0.002, "{p:?}");
        assert!((p.northing - 179_606.720_422).abs() < 0.002, "{p:?}");
    }

    const NOT_A_GRID: &str = "expected the planar OSTN15 grid in geographic OSGB36";

    #[test]
    fn a_grid_is_read_plane_by_plane_in_the_order_of_its_rows() {
        let mut spec = Spec::new(3, 5);
        spec.rows_per_strip = 2;
        let grid = Ostn15::decode(&spec.bytes()).unwrap();
        assert_eq!((grid.width, grid.height), (3, 5));
        assert_eq!((grid.west, grid.north), (-3.0, 52.0));
        assert_eq!((grid.dx, grid.dy), (0.5, 0.25));
        let mut expected = spec.lat.clone();
        expected.extend(&spec.lon);
        assert_eq!(grid.offsets, expected);
    }

    #[test]
    fn a_grid_of_one_strip_is_read_like_one_of_many() {
        let one = Ostn15::decode(&Spec::new(4, 3).bytes()).unwrap();
        let mut spec = Spec::new(4, 3);
        spec.rows_per_strip = 1;
        let many = Ostn15::decode(&spec.bytes()).unwrap();
        assert_eq!(one.offsets, many.offsets);
        assert_eq!(one.offsets.len(), 24);
    }

    #[test]
    fn the_size_of_the_grid_is_limited_without_off_by_one() {
        assert_eq!(Spec::new(1, 5).refused(), "invalid OSTN15 grid size");
        assert_eq!(Spec::new(5, 1).refused(), "invalid OSTN15 grid size");
        assert!(Ostn15::decode(&Spec::new(2, 2).bytes()).is_ok());
        assert!(Ostn15::decode(&Spec::new(2000, 1000).bytes()).is_ok());
        assert_eq!(Spec::new(2000, 1001).refused(), "invalid OSTN15 grid size");
        // The product of the sides, not their sum.
        assert_eq!(
            Spec::new(1_000_001, 2).refused(),
            "invalid OSTN15 grid size"
        );
    }

    #[test]
    fn a_grid_must_say_where_it_lies() {
        let mut spec = Spec::new(3, 3);
        spec.scale = vec![0.5, 0.25];
        assert_eq!(spec.refused(), "invalid OSTN15 georeferencing");
        let mut spec = Spec::new(3, 3);
        spec.tie = vec![1.0, 0.0, 0.0, -3.0, 52.0, 0.0];
        assert_eq!(spec.refused(), "invalid OSTN15 georeferencing");
        let mut spec = Spec::new(3, 3);
        spec.tie = vec![0.0, 1.0, 0.0, -3.0, 52.0, 0.0];
        assert_eq!(spec.refused(), "invalid OSTN15 georeferencing");
    }

    #[test]
    fn every_fault_of_the_description_alone_refuses_the_grid() {
        type Fault = Box<dyn Fn(&mut Spec)>;
        let faults: Vec<(&str, Fault)> = vec![
            ("no raster type", Box::new(|s| s.keys = keys(1, 4277))),
            ("no OSGB36", Box::new(|s| s.keys = keys(2, 4326))),
            ("no keys", Box::new(|s| s.keys = Vec::new())),
            ("only the header", Box::new(|s| s.keys = vec![1, 1, 0, 0])),
            ("contiguous planes", Box::new(|s| s.planar = 1)),
            ("three samples", Box::new(|s| s.samples = 3)),
            ("west is not a number", Box::new(|s| s.tie[3] = f64::NAN)),
            ("north is infinite", Box::new(|s| s.tie[4] = f64::INFINITY)),
            ("dx is not a number", Box::new(|s| s.scale[0] = f64::NAN)),
            ("dy is infinite", Box::new(|s| s.scale[1] = f64::INFINITY)),
            ("dx is zero", Box::new(|s| s.scale[0] = 0.0)),
            ("dx is negative", Box::new(|s| s.scale[0] = -0.5)),
            ("dy is zero", Box::new(|s| s.scale[1] = 0.0)),
            ("dy is negative", Box::new(|s| s.scale[1] = -0.25)),
        ];
        for (name, fault) in faults {
            let mut spec = Spec::new(3, 3);
            fault(&mut spec);
            assert_eq!(spec.refused(), NOT_A_GRID, "{name}");
        }
    }

    #[test]
    fn a_grid_of_other_samples_than_floats_is_refused() {
        let mut bytes = Spec::new(3, 3).bytes();
        // SampleFormat (339) 3 = IEEE float; 1 = unsigned integer.
        let at = bytes
            .windows(12)
            .position(|w| w[..2] == 339_u16.to_le_bytes())
            .unwrap();
        let ifd = at + 8;
        let values = u32::from_le_bytes(bytes[ifd..ifd + 4].try_into().unwrap()) as usize;
        for sample in 0..4 {
            bytes[values + 2 * sample..values + 2 * sample + 2]
                .copy_from_slice(&1_u16.to_le_bytes());
        }
        assert!(Ostn15::decode(&bytes).is_err());
    }

    /// A grid of three by three nodes in steps of 0.5° and 0.25° whose offsets are the values
    /// `lat(col, row)` and `lon(col, row)` in arc seconds.
    fn grid(lat: impl Fn(usize, usize) -> f32, lon: impl Fn(usize, usize) -> f32) -> Ostn15 {
        let cells =
            |f: &dyn Fn(usize, usize) -> f32| (0..9).map(|i| f(i % 3, i / 3)).collect::<Vec<_>>();
        let mut offsets = cells(&lat);
        offsets.extend(cells(&lon));
        Ostn15 {
            west: -3.0,
            north: 52.0,
            dx: 0.5,
            dy: 0.25,
            width: 3,
            height: 3,
            offsets,
        }
    }

    fn at(grid: &Ostn15, x: f64, y: f64) -> Option<LatLon> {
        grid.shift_at(LatLon {
            lon: grid.west + x * grid.dx,
            lat: grid.north - y * grid.dy,
        })
    }

    fn corners(f: impl Fn(usize, usize) -> f32, x: f64, y: f64) -> f64 {
        let (col, row) = ((x as usize).min(1), (y as usize).min(1));
        let (tx, ty) = (x - col as f64, y - row as f64);
        let v = |c, r| f64::from(f(c, r));
        let top = v(col, row) * (1.0 - tx) + v(col + 1, row) * tx;
        let bottom = v(col, row + 1) * (1.0 - tx) + v(col + 1, row + 1) * tx;
        (top * (1.0 - ty) + bottom * ty) / 3600.0
    }

    fn lat_of(col: usize, row: usize) -> f32 {
        (col * col * 5 + row * 3 + col * row) as f32
    }

    fn lon_of(col: usize, row: usize) -> f32 {
        (col * 4 + row * row * 7 + 1) as f32
    }

    #[test]
    fn the_shift_is_interpolated_between_the_four_nodes() {
        let grid = grid(lat_of, lon_of);
        for (x, y) in [
            (0.0, 0.0),
            (0.3, 0.6),
            (1.0, 1.0),
            (1.3, 0.25),
            (0.75, 1.9),
            (1.5, 1.5),
        ] {
            let shift = at(&grid, x, y).unwrap();
            let (lat, lon) = (corners(lat_of, x, y), corners(lon_of, x, y));
            assert!((shift.lat - lat).abs() < 1e-12, "{x} {y}: {shift:?} {lat}");
            assert!((shift.lon - lon).abs() < 1e-12, "{x} {y}: {shift:?} {lon}");
        }
    }

    #[test]
    fn the_edges_of_the_grid_belong_to_it() {
        let grid = grid(lat_of, lon_of);
        for (x, y) in [(2.0, 2.0), (2.0, 0.0), (0.0, 2.0), (2.0, 1.2), (0.4, 2.0)] {
            let shift = at(&grid, x, y).expect("on the edge");
            assert!((shift.lat - corners(lat_of, x, y)).abs() < 1e-12, "{x} {y}");
            assert!((shift.lon - corners(lon_of, x, y)).abs() < 1e-12, "{x} {y}");
        }
        // The last node is the node itself, not the interpolation to a missing one.
        let corner = at(&grid, 2.0, 2.0).unwrap();
        assert!((corner.lat - f64::from(lat_of(2, 2)) / 3600.0).abs() < 1e-12);
        assert!((corner.lon - f64::from(lon_of(2, 2)) / 3600.0).abs() < 1e-12);
        for (x, y) in [(2.001, 1.0), (-0.001, 1.0), (1.0, 2.001), (1.0, -0.001)] {
            assert!(at(&grid, x, y).is_none(), "{x} {y}");
        }
    }

    #[test]
    fn an_offset_of_a_minute_of_arc_or_more_is_no_shift() {
        // Under 60 arc seconds in both directions it is one.
        assert!(at(&grid(|_, _| 59.0, |_, _| -59.0), 1.0, 1.0).is_some());
        // One direction too far is already too much.
        assert!(at(&grid(|_, _| 61.0, |_, _| 1.0), 1.0, 1.0).is_none());
        assert!(at(&grid(|_, _| 1.0, |_, _| 61.0), 1.0, 1.0).is_none());
        assert!(at(&grid(|_, _| -61.0, |_, _| 1.0), 1.0, 1.0).is_none());
        assert!(at(&grid(|_, _| 61.0, |_, _| 61.0), 1.0, 1.0).is_none());
    }

    #[test]
    fn a_constant_shift_is_taken_off_to_find_the_osgb36_position() {
        let grid = grid(|_, _| 10.8, |_, _| -7.2);
        let etrs89 = LatLon {
            lat: 51.8,
            lon: -2.5,
        };
        let found = grid.to_national_grid(etrs89).unwrap();
        let (easting, northing) =
            NATIONAL_GRID.forward(etrs89.lat - 10.8 / 3600.0, etrs89.lon + 7.2 / 3600.0);
        assert!((found.easting - easting).abs() < 1e-3, "{found:?}");
        assert!((found.northing - northing).abs() < 1e-3, "{found:?}");
    }

    #[test]
    fn a_position_outside_the_grid_has_no_national_grid_position() {
        let grid = grid(|_, _| 10.0, |_, _| 10.0);
        assert!(
            grid.to_national_grid(LatLon {
                lat: 40.0,
                lon: 10.0
            })
            .is_none()
        );
    }

    #[test]
    fn a_shift_that_changes_with_the_position_is_inverted_within_the_grid() {
        let grid = grid(lat_of, lon_of);
        let etrs89 = LatLon {
            lat: 51.6,
            lon: -2.1,
        };
        let found = grid.to_national_grid(etrs89).unwrap();
        // The OSGB36 position, shifted by the grid, lands on the ETRS89 one again.
        let (lat, lon) = (51.6, -2.1);
        let _ = (lat, lon);
        let back = NATIONAL_GRID.inverse(found.easting, found.northing);
        let shift = grid
            .shift_at(LatLon {
                lat: back.0,
                lon: back.1,
            })
            .unwrap();
        assert!(
            (back.0 + shift.lat - etrs89.lat).abs() < 1e-9,
            "{back:?} {shift:?}"
        );
        assert!(
            (back.1 + shift.lon - etrs89.lon).abs() < 1e-9,
            "{back:?} {shift:?}"
        );
    }

    #[test]
    fn the_last_node_of_a_larger_grid_is_the_node_itself() {
        // Not linear: a cell further in must not be extrapolated to the edge.
        let f = |col: usize, row: usize| (col * col + row * row) as f32;
        let mut grid = grid(f, f);
        grid.width = 5;
        grid.height = 6;
        let mut offsets: Vec<f32> = Vec::new();
        for _ in 0..2 {
            offsets.extend((0..30).map(|i| f(i % 5, i / 5)));
        }
        grid.offsets = offsets;
        for (x, y) in [(4.0, 5.0), (4.0, 0.0), (0.0, 5.0)] {
            let shift = at(&grid, x, y).unwrap();
            let node = f(x as usize, y as usize);
            assert!(
                (shift.lat - f64::from(node) / 3600.0).abs() < 1e-12,
                "{x} {y}"
            );
            assert!(
                (shift.lon - f64::from(node) / 3600.0).abs() < 1e-12,
                "{x} {y}"
            );
        }
    }

    #[test]
    fn a_shift_of_exactly_a_minute_of_arc_is_none() {
        assert!(at(&grid(|_, _| 60.0, |_, _| 0.0), 1.0, 1.0).is_none());
        assert!(at(&grid(|_, _| 0.0, |_, _| 60.0), 1.0, 1.0).is_none());
        assert!(at(&grid(|_, _| -60.0, |_, _| 0.0), 1.0, 1.0).is_none());
    }

    #[test]
    fn the_search_stops_when_a_step_is_smaller_than_the_tolerance_and_not_when_equal() {
        let grid = grid(lat_of, lon_of);
        let etrs89 = LatLon {
            lat: 51.6,
            lon: -2.1,
        };
        let step = |at: LatLon| {
            let shift = grid.shift_at(at).unwrap();
            LatLon {
                lat: etrs89.lat - shift.lat,
                lon: etrs89.lon - shift.lon,
            }
        };
        let first = step(etrs89);
        let second = step(first);
        let moved = (first.lat - etrs89.lat)
            .abs()
            .max((first.lon - etrs89.lon).abs());
        // The first step moves by exactly the tolerance: not yet found, so the second counts.
        let found = grid.invert(etrs89, moved).unwrap();
        let (easting, northing) = NATIONAL_GRID.forward(second.lat, second.lon);
        assert!((found.easting - easting).abs() < 1e-5, "{found:?}");
        assert!((found.northing - northing).abs() < 1e-5, "{found:?}");
        let (easting, northing) = NATIONAL_GRID.forward(first.lat, first.lon);
        assert!(
            (found.easting - easting).abs() > 1e-3 || (found.northing - northing).abs() > 1e-3,
            "the second step changes the point"
        );
    }
}
