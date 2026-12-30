// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Estonian coordinate system L-EST97 (EPSG:3301): a Lambert conformal conic projection with
//! the standard parallels 59°20' and 58° on the GRS 80 ellipsoid, tied to ETRS89, so no datum
//! shift lies between it and the UTM zones of the maps. All data of the Land and Spatial
//! Development Board are in it.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};

/// The eccentricity of GRS 80.
const E: f64 = 0.081_819_191_042_815_8;
/// The semi-major axis of GRS 80.
const A: f64 = 6_378_137.0;
/// The standard parallels, the latitude of origin (57°31'03.19415") and the central meridian,
/// degrees.
const PARALLELS: (f64, f64) = (59.333_333_333_333_336, 58.0);
const ORIGIN_LAT: f64 = 57.517_553_930_555_56;
const MERIDIAN: f64 = 24.0;
const FALSE_EASTING: f64 = 500_000.0;
const FALSE_NORTHING: f64 = 6_375_000.0;

/// The radius of the parallel at `phi` over the semi-major axis.
fn m(phi: f64) -> f64 {
    phi.cos() / (1.0 - (E * phi.sin()).powi(2)).sqrt()
}

/// `t` of the projection at `phi`.
fn t(phi: f64) -> f64 {
    let s = E * phi.sin();
    (FRAC_PI_4 - phi / 2.0).tan() / ((1.0 - s) / (1.0 + s)).powf(E / 2.0)
}

/// The cone: its exponent, its factor and the radius of the latitude of origin.
struct Cone {
    n: f64,
    f: f64,
    origin: f64,
}

impl Cone {
    fn new() -> Self {
        let (one, two) = (PARALLELS.0.to_radians(), PARALLELS.1.to_radians());
        let n = (m(one).ln() - m(two).ln()) / (t(one).ln() - t(two).ln());
        let f = m(one) / (n * t(one).powf(n));
        let origin = A * f * t(ORIGIN_LAT.to_radians()).powf(n);
        Self { n, f, origin }
    }
}

/// The position of `at` in L-EST97.
pub fn forward(at: LatLon) -> ProjectedPoint {
    let cone = Cone::new();
    let radius = A * cone.f * t(at.lat.to_radians()).powf(cone.n);
    let angle = cone.n * (at.lon - MERIDIAN).to_radians();
    ProjectedPoint {
        easting: FALSE_EASTING + radius * angle.sin(),
        northing: FALSE_NORTHING + cone.origin - radius * angle.cos(),
    }
}

/// The point on the globe of a position in L-EST97.
pub fn inverse(at: ProjectedPoint) -> LatLon {
    let cone = Cone::new();
    let x = at.easting - FALSE_EASTING;
    let y = cone.origin - (at.northing - FALSE_NORTHING);
    let t = (x.hypot(y) / (A * cone.f)).powf(1.0 / cone.n);
    let mut lat = FRAC_PI_2 - 2.0 * t.atan();
    // The latitude converges to nanometres in a few rounds.
    for _ in 0..8 {
        let s = E * lat.sin();
        lat = FRAC_PI_2 - 2.0 * (t * ((1.0 - s) / (1.0 + s)).powf(E / 2.0)).atan();
    }
    LatLon {
        lat: lat.to_degrees(),
        lon: MERIDIAN + (x.atan2(y) / cone.n).to_degrees(),
    }
}

/// The position in L-EST97 of a point of the CRS `crs` of a map; `None` where it has none.
pub fn of_project(crs: Crs, easting: f64, northing: f64) -> Option<ProjectedPoint> {
    crs.inverse(ProjectedPoint { easting, northing })
        .map(forward)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Corners of buildings of ETAK, which the WFS of the Board gives in EPSG:3301, EPSG:4326
    /// and EPSG:25835 alike (Tallinn, Pärnu, Saaremaa, Tartu and Võru): easting, northing,
    /// longitude, latitude, UTM easting, UTM northing.
    const REFERENCE: [[f64; 6]; 5] = [
        [
            542_720.071,
            6_590_286.164,
            24.753_084_32,
            59.448_222_96,
            372_606.969_779,
            6_592_115.190_230,
        ],
        [
            530_495.004,
            6_474_023.953,
            24.521_648_94,
            58.405_561_84,
            355_187.003_476,
            6_476_532.446_326,
        ],
        [
            415_619.519,
            6_468_272.724,
            22.558_890_29,
            58.346_850_92,
            240_149.771_770,
            6_475_906.510_731,
        ],
        [
            659_213.104,
            6_474_272.314,
            26.722_238_59,
            58.379_845_63,
            483_755.995_978,
            6_471_034.344_253,
        ],
        [
            681_516.738,
            6_412_402.102,
            27.054_940_33,
            57.816_239_25,
            503_264.098_981,
            6_408_253.124_553,
        ],
    ];

    #[test]
    fn a_position_lands_where_the_server_of_the_board_puts_it() {
        for [e, n, lon, lat, ..] in REFERENCE {
            let got = forward(LatLon { lat, lon });
            assert!((got.easting - e).abs() < 0.01, "{got:?} {e}");
            assert!((got.northing - n).abs() < 0.01, "{got:?} {n}");
        }
    }

    #[test]
    fn a_position_in_lest_leads_back_to_the_globe() {
        for [e, n, lon, lat, ..] in REFERENCE {
            let got = inverse(ProjectedPoint {
                easting: e,
                northing: n,
            });
            // 1e-7 degrees are about a centimetre.
            assert!((got.lat - lat).abs() < 2e-7, "{got:?} {lat}");
            assert!((got.lon - lon).abs() < 2e-7, "{got:?} {lon}");
        }
    }

    #[test]
    fn a_point_of_a_map_in_utm_35_lands_where_the_server_puts_it() {
        for [e, n, _, _, utm_e, utm_n] in REFERENCE {
            let got = of_project(Crs::Utm35, utm_e, utm_n).unwrap();
            assert!((got.easting - e).abs() < 0.01, "{got:?} {e}");
            assert!((got.northing - n).abs() < 0.01, "{got:?} {n}");
        }
    }
}
