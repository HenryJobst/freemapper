// SPDX-License-Identifier: AGPL-3.0-or-later

//! PT-TM06 (ETRS89 / Portugal TM06, EPSG:3763), the grid of the terrain tiles, the orthophoto
//! and the land cover of the DGT.

use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};
use freemapper_georef::tm::{GRS80, TransverseMercator};

/// The EPSG code of PT-TM06.
pub const EPSG: u32 = 3763;

/// PT-TM06: Transverse Mercator on GRS80, latitude of origin 39°40'05.73" N, central meridian
/// 8°07'59.19" W, scale 1, no false easting or northing.
pub fn pt_tm06() -> TransverseMercator {
    TransverseMercator {
        ellipsoid: GRS80,
        lat0: 39.668_258_333_333_33,
        lon0: -8.133_108_333_333_334,
        k0: 1.0,
        false_easting: 0.0,
        false_northing: 0.0,
    }
}

/// A point of a map in `crs` in PT-TM06. Both grids are ETRS89, so there is no datum shift.
pub fn to_tm06(crs: Crs, easting: f64, northing: f64) -> Option<(f64, f64)> {
    let at = crs.inverse(ProjectedPoint { easting, northing })?;
    Some(pt_tm06().forward(at.lat, at.lon))
}

/// A point of PT-TM06 in the grid `crs` of a map; `None` when it has no position (the
/// inverse gives no latitude for a point that is not finite).
pub fn from_tm06(crs: Crs, x: f64, y: f64) -> Option<ProjectedPoint> {
    let (lat, lon) = pt_tm06().inverse(x, y);
    lat.is_finite().then(|| crs.forward(LatLon { lat, lon }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_georef::crs::{Crs, LatLon};

    /// The values of PROJ 9 (`cs2cs EPSG:4326 EPSG:3763`), 2026-12-07.
    const POINTS: [(&str, f64, f64, f64, f64); 3] = [
        ("Lisbon", 38.72, -9.14, -87_567.122_9, -104_793.555_4),
        ("Coimbra", 40.21, -8.42, -24_423.589_8, 60_190.930_2),
        ("Faro", 37.02, -7.93, 18_074.286_6, -293_945.452_9),
    ];

    #[test]
    fn pt_tm06_gives_the_coordinates_of_proj() {
        let tm = pt_tm06();
        for (name, lat, lon, e, n) in POINTS {
            let (x, y) = tm.forward(lat, lon);
            assert!(
                (x - e).abs() < 0.001 && (y - n).abs() < 0.001,
                "{name}: {x} {y}"
            );
            let (back_lat, back_lon) = tm.inverse(e, n);
            assert!(
                (back_lat - lat).abs() < 1e-8 && (back_lon - lon).abs() < 1e-8,
                "{name}: {back_lat} {back_lon}"
            );
        }
        let (x, y) = tm.forward(39.668_258_333_333_33, -8.133_108_333_333_334);
        assert!(x.abs() < 1e-6 && y.abs() < 1e-6, "{x} {y}");
    }

    #[test]
    fn a_point_of_utm_29_goes_to_pt_tm06_and_back() {
        let utm = Crs::Utm29.forward(LatLon {
            lat: 38.72,
            lon: -9.14,
        });
        let (x, y) = to_tm06(Crs::Utm29, utm.easting, utm.northing).unwrap();
        assert!((x + 87_567.122_9).abs() < 0.001 && (y + 104_793.555_4).abs() < 0.001);
        let back = from_tm06(Crs::Utm29, x, y).unwrap();
        assert!((back.easting - utm.easting).abs() < 1e-6);
        assert!((back.northing - utm.northing).abs() < 1e-6);
        assert!(from_tm06(Crs::Utm29, f64::NAN, 0.0).is_none());
    }
}
