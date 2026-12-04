// SPDX-License-Identifier: AGPL-3.0-or-later

//! The French coordinate system Lambert-93 (EPSG:2154): the Lambert conformal conic projection
//! with two standard parallels on GRS80. The point clouds of IGN are in it, the maps in UTM.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};

/// A position in Lambert-93: easting and northing in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lambert93 {
    pub easting: f64,
    pub northing: f64,
}

impl Lambert93 {
    /// The position of a point on the globe (ETRS89, RGF93 alike).
    pub fn forward(at: LatLon) -> Self {
        let cone = Cone::new();
        let radius = cone.radius(at.lat.to_radians());
        let angle = cone.n * (at.lon - MERIDIAN).to_radians();
        Self {
            easting: FALSE_EASTING + radius * angle.sin(),
            northing: FALSE_NORTHING + cone.origin - radius * angle.cos(),
        }
    }

    /// The same position in the CRS of a map.
    pub fn to_project(self, crs: Crs) -> ProjectedPoint {
        crs.forward(self.inverse())
    }

    /// The point on the globe of a position in Lambert-93.
    pub fn inverse(self) -> LatLon {
        let cone = Cone::new();
        let x = self.easting - FALSE_EASTING;
        let y = cone.origin - (self.northing - FALSE_NORTHING);
        let isometric = -(x.hypot(y) / cone.c).ln() / cone.n;
        // The latitude of an isometric latitude, by repeating the formula that gives it: each
        // round shrinks the error by the square of the eccentricity.
        let mut lat = 2.0 * isometric.exp().atan() - FRAC_PI_2;
        for _ in 0..8 {
            let es = E * lat.sin();
            lat = 2.0 * (isometric.exp() * ((1.0 + es) / (1.0 - es)).powf(E / 2.0)).atan()
                - FRAC_PI_2;
        }
        LatLon {
            lat: lat.to_degrees(),
            lon: MERIDIAN + (x.atan2(y) / cone.n).to_degrees(),
        }
    }
}

/// The semi-major axis and the eccentricity of GRS80.
const A: f64 = 6_378_137.0;
const E: f64 = 0.081_819_191_042_815_8;

/// The standard parallels, the latitude of origin and the central meridian, in degrees.
const PARALLELS: (f64, f64) = (49.0, 44.0);
const ORIGIN: f64 = 46.5;
const MERIDIAN: f64 = 3.0;

/// The coordinates of the origin.
const FALSE_EASTING: f64 = 700_000.0;
const FALSE_NORTHING: f64 = 6_600_000.0;

/// The constants of the cone.
struct Cone {
    n: f64,
    c: f64,
    origin: f64,
}

impl Cone {
    fn new() -> Self {
        let m = |lat: f64| lat.cos() / (1.0 - (E * lat.sin()).powi(2)).sqrt();
        let (one, two) = (PARALLELS.0.to_radians(), PARALLELS.1.to_radians());
        let n = (m(one) / m(two)).ln() / (isometric(two) - isometric(one));
        let c = A * m(one) / n * (n * isometric(one)).exp();
        let origin = c * (-n * isometric(ORIGIN.to_radians())).exp();
        Self { n, c, origin }
    }

    /// The radius of the parallel `lat` (radians) on the map.
    fn radius(&self, lat: f64) -> f64 {
        self.c * (-self.n * isometric(lat)).exp()
    }
}

/// The isometric latitude of a latitude in radians.
fn isometric(lat: f64) -> f64 {
    let es = E * lat.sin();
    (FRAC_PI_4 + lat / 2.0).tan().ln() - E / 2.0 * ((1.0 + es) / (1.0 - es)).ln()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lambert-93 and the same place in a UTM zone, as `cs2cs` of PROJ gives them.
    const REFERENCE: [(f64, f64, Crs, f64, f64); 7] = [
        (
            700_000.0,
            6_600_000.0,
            Crs::Utm31,
            500_000.000,
            5_149_603.362,
        ),
        (
            677_000.0,
            6_812_000.0,
            Crs::Utm31,
            476_999.925,
            5_361_682.987,
        ),
        (
            147_000.0,
            6_837_000.0,
            Crs::Utm31,
            -53_644.044,
            5_387_566.351,
        ),
        (
            147_000.0,
            6_837_000.0,
            Crs::Utm30,
            390_294.480,
            5_361_523.276,
        ),
        (
            1_050_000.0,
            6_860_000.0,
            Crs::Utm32,
            409_048.064,
            5_399_857.291,
        ),
        (
            1_200_000.0,
            6_100_000.0,
            Crs::Utm32,
            500_902.770,
            4_630_846.826,
        ),
        (
            1_050_000.0,
            6_860_000.0,
            Crs::Utm31,
            850_085.004,
            5_410_069.808,
        ),
    ];

    #[test]
    fn a_position_moves_to_utm_as_proj_moves_it() {
        for (easting, northing, crs, east, north) in REFERENCE {
            let got = Lambert93 { easting, northing }.to_project(crs);
            assert!((got.easting - east).abs() < 0.01, "{got:?} {east}");
            assert!((got.northing - north).abs() < 0.01, "{got:?} {north}");
        }
    }

    #[test]
    fn forward_leads_back_from_the_globe() {
        for (easting, northing, ..) in REFERENCE {
            let back = Lambert93::forward(Lambert93 { easting, northing }.inverse());
            assert!((back.easting - easting).abs() < 0.001, "{back:?}");
            assert!((back.northing - northing).abs() < 0.001, "{back:?}");
        }
    }
}
