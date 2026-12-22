// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Dutch coordinate system RD New (EPSG:28992): the oblique stereographic projection on the
//! Bessel ellipsoid, with heights in NAP. The point clouds of the AHN are in it, the maps in UTM
//! 31. The step from the Bessel datum to ETRS89 is the Helmert transformation of EPSG
//! "Amersfoort to ETRS89 (8)", which is good to 0.25 m; the official RDNAPTRANS2018 adds a grid of
//! corrections that this code leaves out (ADR 0265). Against that grid it is off by 0.11 m at most
//! over the country, a tenth of a metre on a cell of 5 m that holds ten returns or more.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};
use std::sync::LazyLock;

use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};

/// A position in RD New: easting and northing in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RdNew {
    pub easting: f64,
    pub northing: f64,
}

const BESSEL: Ellipsoid = Ellipsoid {
    a: 6_377_397.155,
    inverse_flattening: 299.152_812_8,
};
const GRS80: Ellipsoid = Ellipsoid {
    a: 6_378_137.0,
    inverse_flattening: 298.257_222_101,
};

/// The origin of the projection: the tower of Amersfoort, 52°09'22.178" N, 5°23'15.500" E.
const ORIGIN_LAT: f64 = 52.156_160_555_555_6;
const ORIGIN_LON: f64 = 5.387_638_888_888_89;
const SCALE: f64 = 0.999_907_9;
const FALSE_EASTING: f64 = 155_000.0;
const FALSE_NORTHING: f64 = 463_000.0;

/// Bessel to ETRS89, coordinate-frame convention: metres, arc seconds and parts per million.
const SHIFT: [f64; 3] = [565.7381, 50.4018, 465.2904];
const TURN_ARCSEC: [f64; 3] = [
    0.395_025_981_036_064,
    -0.330_772_431_242_031,
    1.876_073_294_628_21,
];
const SCALE_PPM: f64 = 4.07244;

#[derive(Debug, Clone, Copy)]
struct Ellipsoid {
    a: f64,
    inverse_flattening: f64,
}

impl Ellipsoid {
    fn e2(self) -> f64 {
        let f = 1.0 / self.inverse_flattening;
        f * (2.0 - f)
    }

    /// The geocentric position of a point on the surface.
    fn cartesian(self, lat: f64, lon: f64) -> [f64; 3] {
        let e2 = self.e2();
        let n = self.a / (1.0 - e2 * lat.sin().powi(2)).sqrt();
        [
            n * lat.cos() * lon.cos(),
            n * lat.cos() * lon.sin(),
            n * (1.0 - e2) * lat.sin(),
        ]
    }

    /// The latitude and longitude of a geocentric position, by repeating the formula that gives
    /// the latitude until it stops changing.
    fn geodetic(self, [x, y, z]: [f64; 3]) -> (f64, f64) {
        let e2 = self.e2();
        let p = x.hypot(y);
        let mut lat = z.atan2(p * (1.0 - e2));
        for _ in 0..12 {
            let n = self.a / (1.0 - e2 * lat.sin().powi(2)).sqrt();
            let next = (z + e2 * n * lat.sin()).atan2(p);
            if (next - lat).abs() < 1e-14 {
                lat = next;
                break;
            }
            lat = next;
        }
        (lat, y.atan2(x))
    }
}

/// The Helmert transformation of a geocentric position, in the direction of `sign`: 1 for Bessel
/// to ETRS89, -1 back. The turns are tiny, so the inverse is the same formula with every
/// parameter negated (the error stays below a micrometre).
fn helmert([x, y, z]: [f64; 3], sign: f64) -> [f64; 3] {
    let arcsec = std::f64::consts::PI / 648_000.0;
    let [rx, ry, rz] = TURN_ARCSEC.map(|r| sign * r * arcsec);
    let s = 1.0 + sign * SCALE_PPM * 1e-6;
    [
        sign * SHIFT[0] + s * (x + rz * y - ry * z),
        sign * SHIFT[1] + s * (-rz * x + y + rx * z),
        sign * SHIFT[2] + s * (ry * x - rx * y + z),
    ]
}

/// The constants of the oblique stereographic projection on the sphere that the ellipsoid is first
/// mapped onto (the Gauss conformal sphere), as PROJ computes them for `+proj=sterea`.
struct Sterea {
    e: f64,
    c: f64,
    k: f64,
    radius: f64,
    sin_chi0: f64,
    cos_chi0: f64,
}

/// `((1 - x) / (1 + x))^power`.
fn ratio(x: f64, power: f64) -> f64 {
    ((1.0 - x) / (1.0 + x)).powf(power)
}

/// The constants of the projection, computed once: a map moves millions of returns.
static STEREA: LazyLock<Sterea> = LazyLock::new(Sterea::new);

impl Sterea {
    fn new() -> Self {
        let e2 = BESSEL.e2();
        let e = e2.sqrt();
        let lat0 = ORIGIN_LAT.to_radians();
        let (sin, cos) = lat0.sin_cos();
        let radius = (1.0 - e2).sqrt() / (1.0 - e2 * sin * sin);
        let c = (1.0 + e2 * cos.powi(4) / (1.0 - e2)).sqrt();
        let chi0 = (sin / c).asin();
        let k = (0.5 * chi0 + FRAC_PI_4).tan()
            / ((0.5 * lat0 + FRAC_PI_4).tan().powf(c) * ratio(e * sin, 0.5 * c * e));
        Self {
            e,
            c,
            k,
            radius: radius * BESSEL.a,
            sin_chi0: chi0.sin(),
            cos_chi0: chi0.cos(),
        }
    }

    fn forward(&self, lat: f64, lon: f64) -> (f64, f64) {
        let chi = 2.0
            * (self.k
                * (0.5 * lat + FRAC_PI_4).tan().powf(self.c)
                * ratio(self.e * lat.sin(), 0.5 * self.c * self.e))
            .atan()
            - FRAC_PI_2;
        let lam = self.c * (lon - ORIGIN_LON.to_radians());
        let (sin_chi, cos_chi) = chi.sin_cos();
        let k = SCALE * 2.0 * self.radius
            / (1.0 + self.sin_chi0 * sin_chi + self.cos_chi0 * cos_chi * lam.cos());
        (
            FALSE_EASTING + k * cos_chi * lam.sin(),
            FALSE_NORTHING + k * (self.cos_chi0 * sin_chi - self.sin_chi0 * cos_chi * lam.cos()),
        )
    }

    fn inverse(&self, easting: f64, northing: f64) -> (f64, f64) {
        let (x, y) = (easting - FALSE_EASTING, northing - FALSE_NORTHING);
        let rho = x.hypot(y);
        let (chi, lam) = if rho == 0.0 {
            (self.sin_chi0.asin(), 0.0)
        } else {
            let angle = 2.0 * rho.atan2(2.0 * self.radius * SCALE);
            let (sin_c, cos_c) = angle.sin_cos();
            (
                (cos_c * self.sin_chi0 + y * sin_c * self.cos_chi0 / rho).asin(),
                (x * sin_c).atan2(rho * self.cos_chi0 * cos_c - y * self.sin_chi0 * sin_c),
            )
        };
        let target = ((0.5 * chi + FRAC_PI_4).tan() / self.k).powf(1.0 / self.c);
        let mut lat = chi;
        for _ in 0..20 {
            let next = 2.0 * (target * ratio(self.e * lat.sin(), -0.5 * self.e)).atan() - FRAC_PI_2;
            let done = (next - lat).abs() < 1e-14;
            lat = next;
            if done {
                break;
            }
        }
        (lat, lam / self.c + ORIGIN_LON.to_radians())
    }
}

impl RdNew {
    /// The position of a point on the globe (ETRS89).
    pub fn forward(at: LatLon) -> Self {
        let from_etrs = GRS80.cartesian(at.lat.to_radians(), at.lon.to_radians());
        let (lat, lon) = BESSEL.geodetic(helmert(from_etrs, -1.0));
        let (easting, northing) = STEREA.forward(lat, lon);
        Self { easting, northing }
    }

    /// The point on the globe (ETRS89) of a position in RD New.
    pub fn inverse(self) -> LatLon {
        let (lat, lon) = STEREA.inverse(self.easting, self.northing);
        let etrs = helmert(BESSEL.cartesian(lat, lon), 1.0);
        let (lat, lon) = GRS80.geodetic(etrs);
        LatLon {
            lat: lat.to_degrees(),
            lon: lon.to_degrees(),
        }
    }

    /// The same position in the CRS of a map.
    pub fn to_project(self, crs: Crs) -> ProjectedPoint {
        crs.forward(self.inverse())
    }

    /// The position in RD New of a point in the CRS of a map; `None` where the CRS has no
    /// inverse for it.
    pub fn from_project(crs: Crs, at: ProjectedPoint) -> Option<Self> {
        crs.inverse(at).map(Self::forward)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Control points: RD, UTM 31 of the PROJ pipeline without grid (`+proj=sterea`, the Helmert
    /// of "Amersfoort to ETRS89 (8)", `+proj=utm +zone=31`), UTM 31 of RDNAPTRANS2018 with its
    /// grid (`cs2cs EPSG:28992 EPSG:25831`).
    const POINTS: [([f64; 2], [f64; 2], [f64; 2]); 6] = [
        (
            [155000.0, 463000.0],
            [663303.9281, 5780984.2990],
            [663303.9359, 5780984.3653],
        ),
        (
            [136687.0, 455782.0],
            [645238.5417, 5773168.1201],
            [645238.5152, 5773168.1069],
        ),
        (
            [121000.0, 487000.0],
            [628533.5392, 5803850.0288],
            [628533.4904, 5803850.0394],
        ),
        (
            [190000.0, 320000.0],
            [702948.4850, 5639192.7829],
            [702948.3767, 5639192.7076],
        ),
        (
            [100000.0, 400000.0],
            [610403.8126, 5716220.9768],
            [610403.8041, 5716220.9925],
        ),
        (
            [250000.0, 600000.0],
            [753714.3393, 5921090.2287],
            [753714.3283, 5921090.2800],
        ),
    ];

    #[test]
    fn rd_new_is_moved_into_utm_31_like_the_proj_pipeline_without_grid() {
        for (rd, expected, _) in POINTS {
            let at = RdNew {
                easting: rd[0],
                northing: rd[1],
            }
            .to_project(Crs::Utm31);
            assert!((at.easting - expected[0]).abs() < 0.003, "{rd:?}: {at:?}");
            assert!((at.northing - expected[1]).abs() < 0.003, "{rd:?}: {at:?}");
        }
    }

    #[test]
    fn the_grid_corrections_that_are_left_out_stay_below_two_decimetres() {
        for (rd, _, official) in POINTS {
            let at = RdNew {
                easting: rd[0],
                northing: rd[1],
            }
            .to_project(Crs::Utm31);
            assert!((at.easting - official[0]).abs() < 0.2, "{rd:?}: {at:?}");
            assert!((at.northing - official[1]).abs() < 0.2, "{rd:?}: {at:?}");
        }
    }

    #[test]
    fn the_way_back_from_utm_31_gives_the_same_position() {
        for (rd, expected, _) in POINTS {
            let back = RdNew::from_project(
                Crs::Utm31,
                ProjectedPoint {
                    easting: expected[0],
                    northing: expected[1],
                },
            )
            .unwrap();
            assert!((back.easting - rd[0]).abs() < 0.005, "{rd:?}: {back:?}");
            assert!((back.northing - rd[1]).abs() < 0.005, "{rd:?}: {back:?}");
        }
    }

    #[test]
    fn the_tower_of_amersfoort_is_the_origin() {
        let at = RdNew {
            easting: 155_000.0,
            northing: 463_000.0,
        }
        .inverse();
        // 52.155172° N, 5.387204° E in ETRS89: the origin is on the Bessel ellipsoid, 120 m of
        // the datum shift away from 52.156161° N, 5.387639° E.
        assert!((at.lat - 52.155_17).abs() < 2e-5, "{at:?}");
        assert!((at.lon - 5.387_20).abs() < 2e-5, "{at:?}");
    }
}
