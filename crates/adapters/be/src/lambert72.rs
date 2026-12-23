// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Belgian coordinate system Lambert 72 (EPSG:31370): the Lambert conformal conic projection
//! with two standard parallels on the International ellipsoid of 1924, tied to the datum BD72. The
//! height models of Flanders are in it, the maps in UTM. BD72 reaches ETRS89 by a Helmert
//! transformation (EPSG:15935); the official grid shift (NTv2) is better; the Helmert step stays within
//! 0.13 m of the server of Flanders at four places across the region, which a 1 m height model
//! does not show.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};

/// A position in Lambert 72: easting and northing in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lambert72 {
    pub easting: f64,
    pub northing: f64,
}

impl Lambert72 {
    /// The position of a point on the globe (ETRS89).
    pub fn forward(at: LatLon) -> Self {
        let (lat, lon) = from_etrs89(at.lat.to_radians(), at.lon.to_radians());
        let cone = Cone::new();
        let radius = cone.radius(lat);
        let angle = cone.n * (lon - MERIDIAN.to_radians());
        Self {
            easting: FALSE_EASTING + radius * angle.sin(),
            northing: FALSE_NORTHING - radius * angle.cos(),
        }
    }

    /// The same position in the CRS of a map.
    pub fn to_project(self, crs: Crs) -> ProjectedPoint {
        crs.forward(self.inverse())
    }

    /// The point on the globe (ETRS89) of a position in Lambert 72.
    pub fn inverse(self) -> LatLon {
        let cone = Cone::new();
        let x = self.easting - FALSE_EASTING;
        let y = FALSE_NORTHING - self.northing;
        let isometric = -(x.hypot(y) / cone.c).ln() / cone.n;
        let mut lat = 0.0_f64;
        for _ in 0..10 {
            let es = E * lat.sin();
            lat = 2.0 * (isometric.exp() * ((1.0 + es) / (1.0 - es)).powf(E / 2.0)).atan()
                - FRAC_PI_2;
        }
        let lon = MERIDIAN.to_radians() + x.atan2(y) / cone.n;
        let (lat, lon) = to_etrs89(lat, lon);
        LatLon {
            lat: lat.to_degrees(),
            lon: lon.to_degrees(),
        }
    }
}

/// The International ellipsoid of 1924 (Hayford): semi-major axis and eccentricity.
const A: f64 = 6_378_388.0;
const E: f64 = 0.081_991_889_979_032_58;
/// The semi-major axis and the squared eccentricity of GRS80, the ellipsoid of ETRS89.
const A_GRS80: f64 = 6_378_137.0;
const E2_GRS80: f64 = 0.006_694_380_022_900_787;

/// The standard parallels, the latitude of origin (the pole) and the central meridian, degrees.
const PARALLELS: (f64, f64) = (51.166_667_233_3, 49.833_333_9);
const MERIDIAN: f64 = 4.367_486_666_67;

/// The coordinates of the origin. The origin is the pole, whose parallel has radius 0.
const FALSE_EASTING: f64 = 150_000.013;
const FALSE_NORTHING: f64 = 5_400_088.438;

/// BD72 to ETRS89 (position vector, as `+towgs84` of PROJ): metres, arc seconds, parts per million.
const SHIFT: [f64; 7] = [
    -106.868_6, 52.297_8, -103.723_9, 0.336_6, -0.457, 1.842_2, -1.274_7,
];

struct Cone {
    n: f64,
    c: f64,
}

impl Cone {
    fn new() -> Self {
        let m = |lat: f64| lat.cos() / (1.0 - (E * lat.sin()).powi(2)).sqrt();
        let (one, two) = (PARALLELS.0.to_radians(), PARALLELS.1.to_radians());
        let n = (m(one) / m(two)).ln() / (isometric(two) - isometric(one));
        let c = A * m(one) / n * (n * isometric(one)).exp();
        Self { n, c }
    }

    fn radius(&self, lat: f64) -> f64 {
        self.c * (-self.n * isometric(lat)).exp()
    }
}

fn isometric(lat: f64) -> f64 {
    let es = E * lat.sin();
    (FRAC_PI_4 + lat / 2.0).tan().ln() - E / 2.0 * ((1.0 + es) / (1.0 - es)).ln()
}

fn to_cartesian(a: f64, e2: f64, lat: f64, lon: f64) -> [f64; 3] {
    let n = a / (1.0 - e2 * lat.sin().powi(2)).sqrt();
    [
        n * lat.cos() * lon.cos(),
        n * lat.cos() * lon.sin(),
        n * (1.0 - e2) * lat.sin(),
    ]
}

fn to_geodetic(a: f64, e2: f64, [x, y, z]: [f64; 3]) -> (f64, f64) {
    let p = x.hypot(y);
    let mut lat = z.atan2(p * (1.0 - e2));
    for _ in 0..10 {
        let n = a / (1.0 - e2 * lat.sin().powi(2)).sqrt();
        lat = (z + e2 * n * lat.sin()).atan2(p);
    }
    (lat, y.atan2(x))
}

/// The Helmert transformation, forwards or backwards, with the
/// parameters; small rotations make the backward step its negation to well below a millimetre.
fn helmert([x, y, z]: [f64; 3], forwards: bool) -> [f64; 3] {
    let arc = std::f64::consts::PI / 180.0 / 3600.0;
    let [tx, ty, tz, rx, ry, rz, ds] = SHIFT.map(|v| if forwards { v } else { -v });
    let (rx, ry, rz) = (rx * arc, ry * arc, rz * arc);
    let s = 1.0 + ds * 1.0e-6;
    [
        tx + s * (x - rz * y + ry * z),
        ty + s * (rz * x + y - rx * z),
        tz + s * (-ry * x + rx * y + z),
    ]
}

/// ETRS89 (GRS80) to BD72 (Hayford), radians.
fn from_etrs89(lat: f64, lon: f64) -> (f64, f64) {
    let moved = helmert(to_cartesian(A_GRS80, E2_GRS80, lat, lon), false);
    to_geodetic(A, E * E, moved)
}

/// BD72 (Hayford) to ETRS89 (GRS80), radians.
fn to_etrs89(lat: f64, lon: f64) -> (f64, f64) {
    let moved = helmert(to_cartesian(A, E * E, lat, lon), true);
    to_geodetic(A_GRS80, E2_GRS80, moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Building corners of the GRB, which the WFS of Flanders gives in Lambert 72 and, converted
    /// by the server, in UTM 31: easting, northing, UTM easting, UTM northing.
    const REFERENCE: [(f64, f64, f64, f64); 4] = [
        (
            173_287.485_083,
            174_306.250_235,
            619_570.777_235,
            5_637_707.029_998,
        ),
        (
            60_113.442_957,
            200_289.567_949,
            505_971.161_225,
            5_661_584.050_398,
        ),
        (
            230_231.638_979,
            179_893.359_871,
            676_395.947_074,
            5_644_351.283_539,
        ),
        (
            140_047.939_844,
            200_101.110_029,
            585_866.401_516,
            5_662_874.249_657,
        ),
    ];

    #[test]
    fn a_position_moves_to_utm_as_the_server_of_flanders_moves_it() {
        for (easting, northing, east, north) in REFERENCE {
            let got = Lambert72 { easting, northing }.to_project(Crs::Utm31);
            assert!((got.easting - east).abs() < 0.2, "{got:?} {east}");
            assert!((got.northing - north).abs() < 0.2, "{got:?} {north}");
        }
    }

    #[test]
    fn the_helmert_step_shifts_by_the_vector_and_scales_by_the_ppm() {
        // On the x axis the rotations only move y and z; x gets the shift and the scale.
        let [x, ..] = helmert([4_000_000.0, 0.0, 0.0], true);
        assert!(
            (x - (-106.868_6 + 4_000_000.0 * (1.0 - 1.274_7e-6))).abs() < 1e-6,
            "{x}"
        );
        let [x, ..] = helmert([4_000_000.0, 0.0, 0.0], false);
        assert!(
            (x - (106.868_6 + 4_000_000.0 * (1.0 + 1.274_7e-6))).abs() < 1e-6,
            "{x}"
        );
    }

    #[test]
    fn forward_leads_back_from_the_globe() {
        for (easting, northing, ..) in REFERENCE {
            let back = Lambert72::forward(Lambert72 { easting, northing }.inverse());
            assert!((back.easting - easting).abs() < 0.001, "{back:?}");
            assert!((back.northing - northing).abs() < 0.001, "{back:?}");
        }
    }
}
