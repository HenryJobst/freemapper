// SPDX-License-Identifier: AGPL-3.0-or-later

//! Geometry of map objects that several build modules share.

use crate::omap::{MapCoord, MapObject, MapObjectKind};

/// A map coordinate as a pair of numbers.
pub(crate) fn xy(c: &MapCoord) -> (f64, f64) {
    (f64::from(c.x), f64::from(c.y))
}

/// The distance from `p` to the segment from `a` to `b`.
pub(crate) fn distance_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// The area of a map object in map coordinates: the first closed run of coordinates is the
/// exterior, the others are holes. `None` for a point or a line too short for a ring.
pub(crate) fn object_polygon(object: &MapObject) -> Option<geo_types::Polygon<f64>> {
    if !matches!(object.kind, MapObjectKind::Path) {
        return None;
    }
    let mut rings = object.rings().filter(|ring| ring.len() >= 3).map(|ring| {
        ring.iter()
            .map(|c| (f64::from(c.x), f64::from(c.y)))
            .collect::<Vec<_>>()
            .into()
    });
    Some(geo_types::Polygon::new(rings.next()?, rings.collect()))
}
