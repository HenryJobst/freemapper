// SPDX-License-Identifier: AGPL-3.0-or-later

//! The Swiss coordinate system LV95 (EPSG:2056), by the approximate formulas of swisstopo
//! ("Näherungslösungen für die direkte Transformation CH1903+ ⇔ WGS 84", 2016). They are good to
//! about 0.3 m across the country (the inverse, used only to find tiles, to about 2 m) (checked against the service `reframe` of swisstopo at seven
//! places, see the tests); the map is made for a scale where that is below a pixel of the print.
//! The tiles of swisstopo are in LV95, the project is in UTM 32.

use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};

/// A position in LV95: easting and northing in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lv95 {
    pub easting: f64,
    pub northing: f64,
}

impl Lv95 {
    /// The position of a point on the globe (WGS 84, ETRS89 alike at this accuracy).
    pub fn forward(at: LatLon) -> Self {
        let phi = (at.lat * 3600.0 - 169_028.66) / 10_000.0;
        let lambda = (at.lon * 3600.0 - 26_782.5) / 10_000.0;
        Self {
            easting: 2_600_072.37 + 211_455.93 * lambda
                - 10_938.51 * lambda * phi
                - 0.36 * lambda * phi * phi
                - 44.54 * lambda.powi(3),
            northing: 1_200_147.07
                + 308_807.95 * phi
                + 3_745.25 * lambda * lambda
                + 76.63 * phi * phi
                - 194.56 * lambda * lambda * phi
                + 119.79 * phi.powi(3),
        }
    }

    /// The point on the globe of a position in LV95.
    pub fn inverse(self) -> LatLon {
        let y = (self.easting - 2_600_000.0) / 1_000_000.0;
        let x = (self.northing - 1_200_000.0) / 1_000_000.0;
        let lambda = 2.677_909_4 + 4.728_982 * y + 0.791_484 * y * x + 0.1306 * y * x * x
            - 0.0436 * y.powi(3);
        let phi = 16.902_389_2 + 3.238_272 * x
            - 0.270_978 * y * y
            - 0.002_528 * x * x
            - 0.0447 * y * y * x
            - 0.0140 * x.powi(3);
        LatLon {
            lat: phi * 100.0 / 36.0,
            lon: lambda * 100.0 / 36.0,
        }
    }

    /// The point on the globe that [`Lv95::forward`] leads to this position, to a millimetre:
    /// the inverse polynomials are good to 2 m only, so their residual is corrected twice. For
    /// the outlines of land cover, whose boundaries must meet those of the other data.
    pub fn inverse_accurate(self) -> LatLon {
        let target = self.inverse();
        let mut at = target;
        for _ in 0..2 {
            let back = Self::forward(at).inverse();
            at = LatLon {
                lat: at.lat + (target.lat - back.lat),
                lon: at.lon + (target.lon - back.lon),
            };
        }
        at
    }

    /// The position of this LV95 point in the project grid of `crs`, to the accuracy of
    /// [`Lv95::inverse_accurate`]: what a point of a laser scan in LV95 is in the map.
    pub fn to_project(self, crs: Crs) -> ProjectedPoint {
        crs.forward(self.inverse_accurate())
    }

    /// The LV95 position of a point of the project grid in `crs`; `None` when the point has no
    /// position on the globe.
    pub fn of_project(crs: Crs, easting: f64, northing: f64) -> Option<Self> {
        crs.inverse(ProjectedPoint { easting, northing })
            .map(Self::forward)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Places with the LV95 position `reframe` of swisstopo gave on 2026-11-29 for
    /// (lat, lon) in degrees: easting, northing.
    const REFERENCE: [(&str, f64, f64, f64, f64); 7] = [
        ("Bern", 46.9511, 7.4386, 2_599_997.527, 1_200_001.905),
        ("Zürich", 47.3769, 8.5417, 2_683_303.887, 1_247_925.616),
        ("Genève", 46.2044, 6.1432, 2_500_016.011, 1_117_821.059),
        ("Lugano", 46.0037, 8.9511, 2_717_161.185, 1_095_811.538),
        ("Basel", 47.5596, 7.5886, 2_611_287.831, 1_267_664.835),
        ("Chur", 46.8508, 9.5320, 2_759_638.180, 1_190_980.839),
        ("Müstair", 46.6300, 10.4500, 2_830_556.870, 1_168_730.866),
    ];

    #[test]
    fn the_formulas_agree_with_swisstopo_within_half_a_metre() {
        for (name, lat, lon, e, n) in REFERENCE {
            let p = Lv95::forward(LatLon { lat, lon });
            assert!((p.easting - e).abs() < 0.5, "{name}: E {}", p.easting - e);
            assert!((p.northing - n).abs() < 0.5, "{name}: N {}", p.northing - n);
        }
    }

    /// The formula as written, to a millimetre: places where the cross terms count, computed with
    /// the coefficients of swisstopo. The reference above only tests the formulas against
    /// swisstopo to half a metre, which the smallest terms stay below.
    #[test]
    fn the_formula_gives_the_values_of_the_published_coefficients() {
        for (name, lat, lon, e, n) in [
            ("Genève", 46.2044, 6.1432, 2_500_016.171, 1_117_821.018),
            ("Lugano", 46.0037, 8.9511, 2_717_160.930, 1_095_811.446),
            ("Müstair", 46.63, 10.45, 2_830_556.952, 1_168_731.183),
            ("Basel", 47.5596, 7.5886, 2_611_287.857, 1_267_664.969),
        ] {
            let p = Lv95::forward(LatLon { lat, lon });
            assert!((p.easting - e).abs() < 1e-3, "{name}: E {}", p.easting - e);
            assert!(
                (p.northing - n).abs() < 1e-3,
                "{name}: N {}",
                p.northing - n
            );
        }
    }

    #[test]
    fn the_inverse_leads_back_within_two_metres() {
        for (name, lat, lon, _, _) in REFERENCE {
            let back = Lv95::forward(LatLon { lat, lon }).inverse();
            // The two polynomials are no exact inverses of each other: up to 1.8 m at Genève.
            // One degree of latitude is 111 km, one of longitude about 76 km here.
            assert!((back.lat - lat).abs() * 111_000.0 < 2.5, "{name} lat");
            assert!((back.lon - lon).abs() * 76_000.0 < 2.5, "{name} lon");
        }
    }

    #[test]
    fn the_inverse_of_a_swisstopo_position_is_the_place_within_ten_metres() {
        // The places of the table are given to four decimals of a degree, about 10 m.
        for (name, lat, lon, e, n) in REFERENCE {
            let back = Lv95 {
                easting: e,
                northing: n,
            }
            .inverse();
            assert!((back.lat - lat).abs() * 111_000.0 < 10.0, "{name} lat");
            assert!((back.lon - lon).abs() * 76_000.0 < 10.0, "{name} lon");
        }
    }

    #[test]
    fn the_accurate_inverse_leads_back_to_the_millimetre() {
        for (name, lat, lon, e, n) in REFERENCE {
            let at = Lv95 {
                easting: e,
                northing: n,
            }
            .inverse_accurate();
            let again = Lv95::forward(at);
            assert!(
                (again.easting - e).abs() < 0.001,
                "{name}: E {}",
                again.easting - e
            );
            assert!(
                (again.northing - n).abs() < 0.001,
                "{name}: N {}",
                again.northing - n
            );
            // And it is the same place as the table says, to the ten metres it is given in.
            assert!((at.lat - lat).abs() * 111_000.0 < 10.0, "{name} lat");
            assert!((at.lon - lon).abs() * 76_000.0 < 10.0, "{name} lon");
        }
    }

    #[test]
    fn a_point_in_lv95_is_found_in_the_utm_grid_and_back() {
        for (name, lat, lon, e, n) in REFERENCE {
            let utm = Lv95 {
                easting: e,
                northing: n,
            }
            .to_project(Crs::Utm32);
            // The same place as the table says, to the ten metres it is given in.
            let table = Crs::Utm32.forward(LatLon { lat, lon });
            assert!((utm.easting - table.easting).abs() < 10.0, "{name} E");
            assert!((utm.northing - table.northing).abs() < 10.0, "{name} N");
            // And back to the millimetre.
            let again = Lv95::of_project(Crs::Utm32, utm.easting, utm.northing).unwrap();
            assert!(
                (again.easting - e).abs() < 0.001,
                "{name}: {}",
                again.easting - e
            );
            assert!(
                (again.northing - n).abs() < 0.001,
                "{name}: {}",
                again.northing - n
            );
        }
    }

    #[test]
    fn a_point_of_the_utm_grid_is_found_in_lv95() {
        // Bern in UTM 32.
        let utm = Crs::Utm32.forward(LatLon {
            lat: 46.9511,
            lon: 7.4386,
        });
        let p = Lv95::of_project(Crs::Utm32, utm.easting, utm.northing).unwrap();
        assert!((p.easting - 2_599_997.5).abs() < 0.5);
        assert!((p.northing - 1_200_001.9).abs() < 0.5);
    }
}
