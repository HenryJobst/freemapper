// SPDX-License-Identifier: AGPL-3.0-or-later

//! Geometry of map objects that several build modules share.

use crate::omap::{MapCoord, MapObject, MapObjectKind};
use geo_types::Coord;

/// A map coordinate as a pair of numbers.
pub(crate) fn xy(c: &MapCoord) -> (f64, f64) {
    (f64::from(c.x), f64::from(c.y))
}

/// The distance from `a` to `b`.
pub(crate) fn distance(a: impl Into<Coord<f64>>, b: impl Into<Coord<f64>>) -> f64 {
    let d = b.into() - a.into();
    d.x.hypot(d.y)
}

/// [`distance`] by `sqrt`, which every system rounds alike; `hypot` differs between them. The
/// training map takes this one.
pub(crate) fn distance_by_sqrt(a: impl Into<Coord<f64>>, b: impl Into<Coord<f64>>) -> f64 {
    let d = b.into() - a.into();
    (d.x * d.x + d.y * d.y).sqrt()
}

fn sum_of_steps<P: Into<Coord<f64>>>(
    points: impl IntoIterator<Item = P>,
    step: impl Fn(Coord<f64>, Coord<f64>) -> f64,
) -> f64 {
    let mut points = points.into_iter().map(Into::into);
    let Some(mut last) = points.next() else {
        return 0.0;
    };
    points
        .map(|point| step(std::mem::replace(&mut last, point), point))
        .sum()
}

/// The length of the line through `points`.
pub(crate) fn line_length<P: Into<Coord<f64>>>(points: impl IntoIterator<Item = P>) -> f64 {
    sum_of_steps(points, distance)
}

/// [`line_length`] by `sqrt`.
pub(crate) fn line_length_by_sqrt<P: Into<Coord<f64>>>(points: impl IntoIterator<Item = P>) -> f64 {
    sum_of_steps(points, distance_by_sqrt)
}

fn nearest_segment<P: Into<Coord<f64>>>(
    p: (f64, f64),
    points: impl IntoIterator<Item = P>,
    to_segment: impl Fn((f64, f64), (f64, f64), (f64, f64)) -> f64,
) -> f64 {
    let mut points = points.into_iter().map(Into::into);
    let Some(mut last) = points.next() else {
        return f64::INFINITY;
    };
    points
        .map(|point| {
            let from = std::mem::replace(&mut last, point);
            to_segment(p, from.x_y(), point.x_y())
        })
        .fold(f64::INFINITY, f64::min)
}

/// The distance from `p` to the line through `points`; infinite without a segment.
pub(crate) fn distance_to_line<P: Into<Coord<f64>>>(
    p: (f64, f64),
    points: impl IntoIterator<Item = P>,
) -> f64 {
    nearest_segment(p, points, distance_to_segment)
}

/// [`distance_to_line`] by `sqrt`.
pub(crate) fn distance_to_line_by_sqrt<P: Into<Coord<f64>>>(
    p: (f64, f64),
    points: impl IntoIterator<Item = P>,
) -> f64 {
    nearest_segment(p, points, distance_to_segment_by_sqrt)
}

/// [`distance_to_segment`] by `sqrt`.
pub(crate) fn distance_to_segment_by_sqrt(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    distance_by_sqrt(nearest_on_segment(p, a, b), p)
}

/// The point of the segment from `a` to `b` nearest to `p`.
fn nearest_on_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length2 = dx * dx + dy * dy;
    let t = if length2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a.0 + t * dx, a.1 + t * dy)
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

#[cfg(test)]
mod tests {
    use super::*;

    const BENT: [(f64, f64); 3] = [(0.0, 0.0), (3.0, 4.0), (3.0, 10.0)];

    #[test]
    fn distances_and_lengths() {
        assert_eq!(distance((0.0, 0.0), (3.0, 4.0)), 5.0);
        assert_eq!(distance_by_sqrt((0.0, 0.0), (3.0, 4.0)), 5.0);
        assert_eq!(line_length(BENT), 11.0);
        assert_eq!(line_length_by_sqrt(BENT), 11.0);
        assert_eq!(line_length([(1.0, 1.0)]), 0.0);
    }

    #[test]
    fn the_distance_to_a_line_is_that_to_its_nearest_segment() {
        assert_eq!(distance_to_line((6.0, 7.0), BENT), 3.0);
        assert_eq!(distance_to_line_by_sqrt((6.0, 7.0), BENT), 3.0);
        assert_eq!(distance_to_line((0.0, 0.0), [(1.0, 1.0)]), f64::INFINITY);
        assert_eq!(
            distance_to_segment_by_sqrt((0.0, 2.0), (-1.0, 0.0), (1.0, 0.0)),
            2.0
        );
    }

    /// The training map is the same on every system: `sqrt` rounds alike everywhere, `hypot`
    /// does not.
    #[test]
    fn the_training_map_takes_no_hypot() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/build/training");
        let mut read = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let source = std::fs::read_to_string(&path).unwrap();
            for name in [".hypot(", "distance_to_segment("] {
                assert!(!source.contains(name), "{name} in {}", path.display());
            }
            read += 1;
        }
        assert!(read > 5);
    }
}
