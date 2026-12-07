// SPDX-License-Identifier: AGPL-3.0-or-later

//! ETRS89 positions in the Irish Grid (TM75, EPSG:29903).
//!
//! The datum shift is the seven-parameter transformation "TM75 to ETRS89 (2)" of the EPSG
//! registry, published by OSi and OSNI, in the position-vector convention and good to about
//! 1 m. It is applied backwards, from ETRS89 to TM75, as PROJ does with `+inv +proj=helmert`.

use freemapper_georef::crs::{LatLon, ProjectedPoint};
use freemapper_georef::tm::{Ellipsoid, GRS80, TransverseMercator};

/// The Airy Modified 1849 ellipsoid of TM75.
const AIRY_MODIFIED: Ellipsoid = Ellipsoid {
    a: 6_377_340.189,
    f: 1.0 / 299.324_964_6,
};

const IRISH_GRID: TransverseMercator = TransverseMercator {
    ellipsoid: AIRY_MODIFIED,
    lat0: 53.5,
    lon0: -8.0,
    k0: 1.000_035,
    false_easting: 200_000.0,
    false_northing: 250_000.0,
};

/// TM75 to ETRS89: translation in metres.
const SHIFT: [f64; 3] = [482.5, -130.6, 564.6];
/// TM75 to ETRS89: rotations in arc seconds, position-vector convention.
const ROTATION_SECONDS: [f64; 3] = [-1.042, -0.214, -0.631];
/// TM75 to ETRS89: scale in parts per million.
const SCALE_PPM: f64 = 8.15;

/// The Irish Grid position of an ETRS89 position on the ellipsoid.
pub(crate) fn to_irish_grid(p: LatLon) -> ProjectedPoint {
    let etrs = cartesian(GRS80, p);
    let tm75 = helmert_inverse(etrs);
    let at = geodetic(AIRY_MODIFIED, tm75);
    let (easting, northing) = IRISH_GRID.forward(at.lat, at.lon);
    ProjectedPoint { easting, northing }
}

fn cartesian(e: Ellipsoid, p: LatLon) -> [f64; 3] {
    let e2 = e.f * (2.0 - e.f);
    let (lat, lon) = (p.lat.to_radians(), p.lon.to_radians());
    let n = e.a / (1.0 - e2 * lat.sin().powi(2)).sqrt();
    [
        n * lat.cos() * lon.cos(),
        n * lat.cos() * lon.sin(),
        n * (1.0 - e2) * lat.sin(),
    ]
}

/// Latitude and longitude of a point near the surface by Bowring's formula, exact to far below
/// a millimetre within some kilometres of the ellipsoid; the height is dropped.
fn geodetic(e: Ellipsoid, [x, y, z]: [f64; 3]) -> LatLon {
    let e2 = e.f * (2.0 - e.f);
    let b = e.a * (1.0 - e.f);
    let second = e2 / (1.0 - e2);
    let p = x.hypot(y);
    let theta = (z * e.a).atan2(p * b);
    let lat = (z + second * b * theta.sin().powi(3)).atan2(p - e2 * e.a * theta.cos().powi(3));
    LatLon {
        lat: lat.to_degrees(),
        lon: y.atan2(x).to_degrees(),
    }
}

/// Undoes the position-vector Helmert transformation TM75 → ETRS89: subtracts the shift and
/// applies the transposed rotation and the inverse scale.
fn helmert_inverse([x, y, z]: [f64; 3]) -> [f64; 3] {
    let [rx, ry, rz] = ROTATION_SECONDS.map(|s| (s / 3600.0).to_radians());
    let scale = 1.0 + SCALE_PPM * 1e-6;
    let (dx, dy, dz) = (x - SHIFT[0], y - SHIFT[1], z - SHIFT[2]);
    // Position vector: R = [[1, -rz, ry], [rz, 1, -rx], [-ry, rx, 1]]; its inverse to first order
    // is the transpose.
    [
        (dx + rz * dy - ry * dz) / scale,
        (-rz * dx + dy + rx * dz) / scale,
        (ry * dx - rx * dy + dz) / scale,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference values from PROJ 9 (`cs2cs EPSG:4258 EPSG:29903`), which takes the same EPSG
    /// transformation when the TM75 shift grid is not installed.
    #[test]
    fn positions_match_proj() {
        for (lat, lon, easting, northing) in [
            // Belfast City Hall.
            (54.5966, -5.9301, 333_830.630_3, 374_009.599_3),
            // Derry.
            (54.9966, -7.3086, 244_298.613_4, 416_787.243_3),
            // Dublin.
            (53.3498, -6.2603, 315_900.561_8, 234_671.358_9),
            // Near Lough Neagh.
            (54.35, -6.65, 287_832.056_1, 345_428.756_4),
        ] {
            let at = to_irish_grid(LatLon { lat, lon });
            assert!(
                (at.easting - easting).abs() < 0.01 && (at.northing - northing).abs() < 0.01,
                "{lat} {lon}: {at:?}"
            );
        }
    }

    #[test]
    fn the_datum_shift_moves_a_position_by_tens_of_metres() {
        // Without the Helmert step the Irish Grid of an ETRS89 position lies about 50 m off.
        let p = LatLon {
            lat: 54.5966,
            lon: -5.9301,
        };
        let (e, n) = IRISH_GRID.forward(p.lat, p.lon);
        let shifted = to_irish_grid(p);
        let offset = (e - shifted.easting).hypot(n - shifted.northing);
        assert!((30.0..100.0).contains(&offset), "{offset}");
    }

    #[test]
    fn cartesian_and_geodetic_are_inverse() {
        for (lat, lon) in [
            (54.6, -6.9),
            (51.0, -10.0),
            (56.0, -5.0),
            (0.5, 30.0),
            (80.0, -170.0),
        ] {
            let p = LatLon { lat, lon };
            for e in [AIRY_MODIFIED, GRS80] {
                let back = geodetic(e, cartesian(e, p));
                assert!(
                    (back.lat - p.lat).abs() < 1e-11 && (back.lon - p.lon).abs() < 1e-11,
                    "{p:?}: {back:?}"
                );
            }
        }
    }
}
