// SPDX-License-Identifier: AGPL-3.0-or-later

//! The European equal-area system ETRS89-extended / LAEA Europe (EPSG:3035): the Lambert
//! azimuthal equal-area projection on the GRS 80 ellipsoid, centred on 52° N 10° E, with a false
//! easting of 4 321 000 m and a false northing of 3 210 000 m (EPSG method 9820, Snyder 1987,
//! formulas 24-1 to 24-35). The height tiles of the BEV are in it. The project is in UTM 32 or 33;
//! the map is made in the project's system, the tiles are read in this one.
//!
//! ETRS89 and WGS 84 differ by centimetres, below the pixel of any map this makes.

use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};

/// The semi-major axis of GRS 80, in metres.
const A: f64 = 6_378_137.0;
/// The first eccentricity squared of GRS 80.
const E2: f64 = 0.006_694_380_022_900_787;
/// The latitude of origin, in degrees.
const LAT0: f64 = 52.0;
/// The longitude of origin, in degrees.
const LON0: f64 = 10.0;
/// The false easting, in metres.
const FALSE_E: f64 = 4_321_000.0;
/// The false northing, in metres.
const FALSE_N: f64 = 3_210_000.0;

/// A position in EPSG:3035: easting and northing in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Laea {
    pub easting: f64,
    pub northing: f64,
}

/// The authalic function q of a latitude (Snyder 3-12).
fn q(phi: f64) -> f64 {
    let e = E2.sqrt();
    let s = phi.sin();
    (1.0 - E2) * (s / (1.0 - E2 * s * s) - ((1.0 - e * s) / (1.0 + e * s)).ln() / (2.0 * e))
}

/// The constants of the projection.
struct Constants {
    /// The authalic latitude of the origin.
    beta0: f64,
    /// The radius of the authalic sphere.
    rq: f64,
    /// Snyder's D.
    d: f64,
    /// q at the pole.
    qp: f64,
}

fn constants() -> Constants {
    let phi0 = LAT0.to_radians();
    let qp = q(std::f64::consts::FRAC_PI_2);
    let beta0 = (q(phi0) / qp).asin();
    let rq = A * (qp / 2.0).sqrt();
    let m0 = phi0.cos() / (1.0 - E2 * phi0.sin().powi(2)).sqrt();
    Constants {
        beta0,
        rq,
        d: A * m0 / (rq * beta0.cos()),
        qp,
    }
}

impl Laea {
    /// The position of a point on the globe.
    pub fn forward(at: LatLon) -> Self {
        let c = constants();
        let phi = at.lat.to_radians();
        let dlon = (at.lon - LON0).to_radians();
        let beta = (q(phi) / c.qp).asin();
        let b = c.rq
            * (2.0 / (1.0 + c.beta0.sin() * beta.sin() + c.beta0.cos() * beta.cos() * dlon.cos()))
                .sqrt();
        Self {
            easting: FALSE_E + b * c.d * beta.cos() * dlon.sin(),
            northing: FALSE_N
                + (b / c.d)
                    * (c.beta0.cos() * beta.sin() - c.beta0.sin() * beta.cos() * dlon.cos()),
        }
    }

    /// The point on the globe of a position.
    pub fn inverse(self) -> LatLon {
        let c = constants();
        let (x, y) = (self.easting - FALSE_E, self.northing - FALSE_N);
        let rho = ((x / c.d).powi(2) + (c.d * y).powi(2)).sqrt();
        if rho < 1e-9 {
            return LatLon {
                lat: LAT0,
                lon: LON0,
            };
        }
        let ce = 2.0 * (rho / (2.0 * c.rq)).asin();
        let beta = (ce.cos() * c.beta0.sin() + c.d * y * ce.sin() * c.beta0.cos() / rho).asin();
        let lambda = LON0.to_radians()
            + (x * ce.sin()).atan2(
                c.d * rho * c.beta0.cos() * ce.cos() - c.d * c.d * y * c.beta0.sin() * ce.sin(),
            );
        // The geodetic latitude from the authalic one (Snyder 3-18).
        let (e4, e6) = (E2 * E2, E2 * E2 * E2);
        let phi = beta
            + (E2 / 3.0 + 31.0 * e4 / 180.0 + 517.0 * e6 / 5040.0) * (2.0 * beta).sin()
            + (23.0 * e4 / 360.0 + 251.0 * e6 / 3780.0) * (4.0 * beta).sin()
            + (761.0 * e6 / 45_360.0) * (6.0 * beta).sin();
        LatLon {
            lat: phi.to_degrees(),
            lon: lambda.to_degrees(),
        }
    }

    /// The EPSG:3035 position of a point of the project grid in `crs`; `None` when the point has
    /// no position on the globe.
    pub fn of_project(crs: Crs, easting: f64, northing: f64) -> Option<Self> {
        crs.inverse(ProjectedPoint { easting, northing })
            .map(Self::forward)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example of the EPSG guidance note 7-2 for the method 9820 with the parameters
    /// of EPSG:3035: 50° N 5° E lies at 3 962 799.45 m, 2 999 718.85 m.
    #[test]
    fn the_example_of_the_epsg_guidance_gives_the_published_position() {
        let p = Laea::forward(LatLon {
            lat: 50.0,
            lon: 5.0,
        });
        assert!((p.easting - 3_962_799.45).abs() < 0.01, "{p:?}");
        assert!((p.northing - 2_999_718.85).abs() < 0.01, "{p:?}");
    }

    /// The origin lies at the false easting and northing.
    #[test]
    fn the_origin_lies_at_the_false_origin() {
        let p = Laea::forward(LatLon {
            lat: 52.0,
            lon: 10.0,
        });
        assert!((p.easting - 4_321_000.0).abs() < 1e-6, "{p:?}");
        assert!((p.northing - 3_210_000.0).abs() < 1e-6, "{p:?}");
        let back = p.inverse();
        assert!((back.lat - 52.0).abs() < 1e-9 && (back.lon - 10.0).abs() < 1e-9);
    }

    /// Places in Austria go to the tiles of the BEV and back to a millimetre.
    #[test]
    fn places_in_austria_go_there_and_back() {
        for (name, lat, lon) in [
            ("Wien", 48.2082, 16.3738),
            ("Bregenz", 47.5031, 9.7471),
            ("Innsbruck", 47.2692, 11.4041),
            ("Villach", 46.6103, 13.8558),
            ("Salzburg", 47.8095, 13.0550),
            ("Gmünd", 48.7694, 14.9806),
        ] {
            let at = LatLon { lat, lon };
            let back = Laea::forward(at).inverse();
            // 1e-8° is about a millimetre.
            assert!(
                (back.lat - lat).abs() < 1e-8,
                "{name}: lat {}",
                back.lat - lat
            );
            assert!(
                (back.lon - lon).abs() < 1e-8,
                "{name}: lon {}",
                back.lon - lon
            );
        }
    }

    /// Vienna lies in the tile of the BEV that starts at 4 750 000 m and 2 800 000 m, and
    /// Bregenz in the one of 4 300 000 m and 2 700 000 m.
    #[test]
    fn vienna_and_bregenz_lie_in_the_tiles_of_the_bev() {
        let vienna = Laea::forward(LatLon {
            lat: 48.2082,
            lon: 16.3738,
        });
        assert_eq!(
            (
                (vienna.easting / 50_000.0).floor(),
                (vienna.northing / 50_000.0).floor()
            ),
            (95.0, 56.0),
            "{vienna:?}"
        );
        let bregenz = Laea::forward(LatLon {
            lat: 47.5031,
            lon: 9.7471,
        });
        assert_eq!(
            (
                (bregenz.easting / 50_000.0).floor(),
                (bregenz.northing / 50_000.0).floor()
            ),
            (86.0, 54.0),
            "{bregenz:?}"
        );
    }

    /// A point of the UTM 33 grid goes to the same position as the point on the globe.
    #[test]
    fn a_point_of_the_project_grid_has_a_position() {
        let at = LatLon {
            lat: 48.2082,
            lon: 16.3738,
        };
        let utm = Crs::Utm33.forward(at);
        let p = Laea::of_project(Crs::Utm33, utm.easting, utm.northing).unwrap();
        let direct = Laea::forward(at);
        assert!((p.easting - direct.easting).abs() < 0.01);
        assert!((p.northing - direct.northing).abs() < 0.01);
    }
}
