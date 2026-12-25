// SPDX-License-Identifier: AGPL-3.0-or-later

//! The boundary of a country or state that is compiled into its adapter: GeoJSON in WGS 84,
//! projected to EPSG:25833, the CRS in which the registry compares all of them. A text that is no
//! such boundary is a fault of the program, so the functions panic.

use freemapper_georef::crs::{Crs, LatLon};
use geo::MapCoords;
use geo_types::{Coord, MultiPolygon};
use geojson::{Feature, GeoJson};

/// The MultiPolygon of an embedded feature.
pub fn projected(feature: &Feature) -> MultiPolygon<f64> {
    let geometry = feature.geometry.as_ref().expect("embedded geometry");
    let polygons = MultiPolygon::try_from(&geometry.value).expect("embedded multipolygon");
    polygons.map_coords(|c| {
        let p = Crs::Utm33.forward(LatLon { lat: c.y, lon: c.x });
        Coord {
            x: p.easting,
            y: p.northing,
        }
    })
}

/// [`projected`] for a text that is one feature.
pub fn projected_text(text: &str) -> MultiPolygon<f64> {
    match text.parse().expect("embedded boundary is GeoJSON") {
        GeoJson::Feature(feature) => projected(&feature),
        _ => panic!("embedded boundary is a feature"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_embedded_boundary_lands_in_utm_33() {
        let text = r#"{"type": "Feature", "properties": {}, "geometry": {"type": "MultiPolygon",
            "coordinates": [[[[15.0, 50.0], [15.1, 50.0], [15.0, 50.1], [15.0, 50.0]]]]}}"#;
        let ring = projected_text(text).0.remove(0).exterior().clone().0;
        // 15° east is the middle meridian of the zone.
        assert!((ring[0].x - 500_000.0).abs() < 1.0e-3, "{ring:?}");
        assert!((5_530_000.0..5_550_000.0).contains(&ring[0].y), "{ring:?}");
        assert!(ring[1].x > ring[0].x && ring[2].y > ring[0].y);
    }
}
