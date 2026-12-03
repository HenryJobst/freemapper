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
                if stride < valid_w || values.len() < stride * valid_h {
                    return Err("incomplete OSTN15 chunk".into());
                }
                let start = (plane * width * height + y * width + x) as usize;
                for row in 0..valid_h {
                    let dst = start + row * width as usize;
                    let src = row * stride;
                    offsets[dst..dst + valid_w].copy_from_slice(&values[src..src + valid_w]);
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
        let mut osgb = etrs89;
        for _ in 0..8 {
            let shift = self.shift_at(osgb)?;
            let next = LatLon {
                lat: etrs89.lat - shift.lat,
                lon: etrs89.lon - shift.lon,
            };
            if (next.lat - osgb.lat).abs().max((next.lon - osgb.lon).abs()) < 1e-11 {
                let (easting, northing) = NATIONAL_GRID.forward(next.lat, next.lon);
                return Some(ProjectedPoint { easting, northing });
            }
            osgb = next;
        }
        None
    }
}

#[cfg(test)]
mod tests {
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
}
