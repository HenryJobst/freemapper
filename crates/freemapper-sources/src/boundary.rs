// SPDX-License-Identifier: AGPL-3.0-or-later

//! The boundary of a country or state that is compiled into its adapter: GeoJSON in WGS 84,
//! projected into a check frame, by default that of Europe (EPSG:25833), in which the registry
//! compares them. A text that is no
//! such boundary is a fault of the program, so the functions panic.

use freemapper_adapter_api::geometry::Frame;
use freemapper_georef::crs::LatLon;
use geo::MapCoords;
use geo_types::{Coord, MultiPolygon};
use geojson::{Feature, GeoJson};

/// The MultiPolygon of an embedded feature, in the frame of Europe.
pub fn projected(feature: &Feature) -> MultiPolygon<f64> {
    projected_in(feature, Frame::Utm33)
}

/// The MultiPolygon of an embedded feature, in `frame`.
pub fn projected_in(feature: &Feature, frame: Frame) -> MultiPolygon<f64> {
    let crs = frame.crs();
    let geometry = feature.geometry.as_ref().expect("embedded geometry");
    let polygons = MultiPolygon::try_from(&geometry.value).expect("embedded multipolygon");
    polygons.map_coords(|c| {
        let p = crs.forward(LatLon { lat: c.y, lon: c.x });
        Coord {
            x: p.easting,
            y: p.northing,
        }
    })
}

/// [`projected`] for a text that is one feature.
pub fn projected_text(text: &str) -> MultiPolygon<f64> {
    projected_text_in(text, Frame::Utm33)
}

/// [`projected_in`] for a text that is one feature.
pub fn projected_text_in(text: &str, frame: Frame) -> MultiPolygon<f64> {
    match text.parse().expect("embedded boundary is GeoJSON") {
        GeoJson::Feature(feature) => projected_in(&feature, frame),
        _ => panic!("embedded boundary is a feature"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_boundary_can_be_held_in_the_frame_of_new_zealand() {
        let text = r#"{"type": "Feature", "properties": {}, "geometry": {"type": "MultiPolygon",
            "coordinates": [[[[173.0, -41.0], [173.1, -41.0], [173.0, -40.9], [173.0, -41.0]]]]}}"#;
        let ring = projected_text_in(text, Frame::Nztm2000)
            .0
            .remove(0)
            .exterior()
            .clone()
            .0;
        // 173° east is the middle meridian of NZTM2000.
        assert!((ring[0].x - 1_600_000.0).abs() < 1.0e-3, "{ring:?}");
        assert!((5_400_000.0..5_500_000.0).contains(&ring[0].y), "{ring:?}");
    }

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
