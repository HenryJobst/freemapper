// SPDX-License-Identifier: AGPL-3.0-or-later

//! Belgian Lambert 2008 (EPSG:3812) from WGS 84 / ETRS89: the CRS the SPW publishes the terrain
//! model of Wallonia in (and the one the engine knows nothing of). A Lambert conformal conic with
//! two standard parallels on the GRS 80 ellipsoid; ETRS89 and WGS 84 differ by less than a metre
//! here, which the SPW itself neglects, so no datum shift is applied.

use freemapper_georef::crs::{LatLon, ProjectedPoint};

/// The semi-major axis of GRS 80.
const A: f64 = 6_378_137.0;
/// The first eccentricity of GRS 80.
const E: f64 = 0.081_819_191_042_815_8;
/// The standard parallels, the latitude of origin and the central meridian, degrees.
const PARALLEL_1: f64 = 49.833_333_333_333_336;
const PARALLEL_2: f64 = 51.166_666_666_666_664;
const ORIGIN_LAT: f64 = 50.797_815;
const MERIDIAN: f64 = 4.359_215_833_333_333;
const FALSE_EASTING: f64 = 649_328.0;
const FALSE_NORTHING: f64 = 665_262.0;

/// `m` of the projection: the radius of the parallel at `phi` over the semi-major axis.
fn m(phi: f64) -> f64 {
    phi.cos() / (1.0 - E * E * phi.sin().powi(2)).sqrt()
}

/// `t` of the projection at `phi`.
fn t(phi: f64) -> f64 {
    let s = E * phi.sin();
    (std::f64::consts::FRAC_PI_4 - phi / 2.0).tan() / ((1.0 - s) / (1.0 + s)).powf(E / 2.0)
}

/// The position of `at` in Lambert 2008.
pub fn forward(at: LatLon) -> ProjectedPoint {
    let (phi1, phi2, phi0) = (
        PARALLEL_1.to_radians(),
        PARALLEL_2.to_radians(),
        ORIGIN_LAT.to_radians(),
    );
    let n = (m(phi1).ln() - m(phi2).ln()) / (t(phi1).ln() - t(phi2).ln());
    let f = m(phi1) / (n * t(phi1).powf(n));
    let rho = |phi: f64| A * f * t(phi).powf(n);
    let theta = n * (at.lon - MERIDIAN).to_radians();
    let r = rho(at.lat.to_radians());
    ProjectedPoint {
        easting: FALSE_EASTING + r * theta.sin(),
        northing: FALSE_NORTHING + rho(phi0) - r * theta.cos(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Corners of buildings of the PICC, which the SPW service gives in WGS 84 and in Lambert
    /// 2008 alike (four places across Wallonia).
    #[test]
    fn four_points_of_the_picc_land_where_the_service_puts_them() {
        for (lat, lon, easting, northing) in [
            (
                50.46745673661241,
                4.868983237788385,
                685_517.838_5,
                628_639.102_9,
            ),
            (
                50.448221534371385,
                3.9933614559181208,
                623_344.315_9,
                626_439.348_2,
            ),
            (
                50.65581961920687,
                5.595680303967824,
                736_755.879_0,
                650_194.898_3,
            ),
            (
                50.07403647556583,
                4.606014131587505,
                666_994.465_9,
                584_784.930_8,
            ),
        ] {
            let p = forward(LatLon { lat, lon });
            assert!(
                (p.easting - easting).abs() < 0.05,
                "{} vs {easting}",
                p.easting
            );
            assert!(
                (p.northing - northing).abs() < 0.05,
                "{} vs {northing}",
                p.northing
            );
        }
    }

    #[test]
    fn the_origin_of_the_projection_is_its_false_origin() {
        let p = forward(LatLon {
            lat: ORIGIN_LAT,
            lon: MERIDIAN,
        });
        assert!((p.easting - FALSE_EASTING).abs() < 1e-6);
        assert!((p.northing - FALSE_NORTHING).abs() < 1e-6);
    }
}
