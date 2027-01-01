// SPDX-License-Identifier: AGPL-3.0-or-later

//! An area cut into pieces, to ask for the part of it near a line.
//!
//! A line is clipped against an area in a time that grows with the vertices of the area. The
//! steps that clip every line of a map against one area of the whole map (the paved area of a
//! city, the footprints of all its buildings) grew with the square of the map that way: a town
//! of 4 km × 4 km spent 90 s of the 110 s of its base map there (GitLab issue 36).

use geo::{BooleanOps, BoundingRect, CoordsIter, Intersects};
use geo_types::{MultiPolygon, Polygon, Rect, coord};

/// A part with at most this many vertices is not cut again.
const LEAF_VERTICES: usize = 2_000;
/// A part with no side longer than this is not cut again, however many vertices it has.
const LEAF_SIDE_M: f64 = 25.0;
/// No part is cut more often than this: the bound of the recursion, far beyond what a map of
/// a few kilometres needs to reach [`LEAF_SIDE_M`].
const MAX_CUTS: u32 = 24;

/// An area whose polygons do not overlap, cut into parts of few vertices.
pub(crate) struct NearArea {
    parts: Vec<Part>,
}

/// The pieces of the area inside `bounds`.
struct Part {
    bounds: Rect<f64>,
    pieces: Vec<(Rect<f64>, Polygon<f64>)>,
}

impl NearArea {
    /// `area` cut along the middle of its bounds, again and again, until each part is small.
    /// The polygons of `area` must not overlap (a union).
    pub(crate) fn new(area: &MultiPolygon<f64>) -> Self {
        let pieces: Vec<_> = area
            .0
            .iter()
            .filter_map(|polygon| Some((polygon.bounding_rect()?, polygon.clone())))
            .collect();
        let mut parts = Vec::new();
        if let Some(bounds) = area.bounding_rect() {
            cut(pieces, bounds, MAX_CUTS, &mut parts);
        }
        Self { parts }
    }

    /// The pieces of the area that can reach into `bounds`. Inside `bounds` they cover what the
    /// area covers, and they do not overlap.
    pub(crate) fn near(&self, bounds: Rect<f64>) -> MultiPolygon<f64> {
        MultiPolygon(
            self.parts
                .iter()
                .filter(|part| part.bounds.intersects(&bounds))
                .flat_map(|part| &part.pieces)
                .filter(|(own, _)| own.intersects(&bounds))
                .map(|(_, polygon)| polygon.clone())
                .collect(),
        )
    }
}

/// Cuts `pieces`, which lie in `bounds`, in two along the middle of the longer side of
/// `bounds` until a part is small, and adds the parts to `parts`. A piece on one side of the
/// cut stays whole; only one across it is cut.
fn cut(
    pieces: Vec<(Rect<f64>, Polygon<f64>)>,
    bounds: Rect<f64>,
    cuts_left: u32,
    parts: &mut Vec<Part>,
) {
    if pieces.is_empty() {
        return;
    }
    let count: usize = pieces.iter().map(|(_, p)| p.coords_count()).sum();
    let small = bounds.width().max(bounds.height()) <= LEAF_SIDE_M;
    if count <= LEAF_VERTICES || small || cuts_left == 0 {
        parts.push(Part { bounds, pieces });
        return;
    }
    let (min, max) = (bounds.min(), bounds.max());
    let (low, high) = if bounds.width() >= bounds.height() {
        let middle = (min.x + max.x) / 2.0;
        (
            Rect::new(min, coord! { x: middle, y: max.y }),
            Rect::new(coord! { x: middle, y: min.y }, max),
        )
    } else {
        let middle = (min.y + max.y) / 2.0;
        (
            Rect::new(min, coord! { x: max.x, y: middle }),
            Rect::new(coord! { x: min.x, y: middle }, max),
        )
    };
    let mut sides = [Vec::new(), Vec::new()];
    for (own, polygon) in pieces {
        // The bounds of a piece lie in `bounds`, so a piece is in one half or across the cut.
        let within = |half: Rect<f64>| {
            own.min().x >= half.min().x
                && own.min().y >= half.min().y
                && own.max().x <= half.max().x
                && own.max().y <= half.max().y
        };
        if within(low) {
            sides[0].push((own, polygon));
        } else if within(high) {
            sides[1].push((own, polygon));
        } else {
            let whole = MultiPolygon(vec![polygon]);
            for (side, half) in sides.iter_mut().zip([low, high]) {
                let inside = whole.intersection(&MultiPolygon(vec![half.to_polygon()]));
                side.extend(
                    inside
                        .0
                        .into_iter()
                        .filter_map(|piece| Some((piece.bounding_rect()?, piece))),
                );
            }
        }
    }
    let [in_low, in_high] = sides;
    cut(in_low, low, cuts_left - 1, parts);
    cut(in_high, high, cuts_left - 1, parts);
}

#[cfg(test)]
mod tests {
    use geo::{Area, Euclidean, Length};
    use geo_types::{LineString, MultiLineString};

    use super::*;

    fn rect(min: (f64, f64), max: (f64, f64)) -> Rect<f64> {
        Rect::new(coord! { x: min.0, y: min.1 }, coord! { x: max.0, y: max.1 })
    }

    /// A town in small: one street network of 40 × 40 blocks as a single polygon with a hole
    /// per block (6 m streets, 100 m apart), and a house of 20 m in every block.
    fn town() -> MultiPolygon<f64> {
        let side = 40.0 * 100.0 + 6.0;
        let ring = |x: f64, y: f64, w: f64| {
            LineString::from(vec![(x, y), (x + w, y), (x + w, y + w), (x, y + w), (x, y)])
        };
        let mut holes = Vec::new();
        let mut houses = Vec::new();
        for i in 0..40 {
            for j in 0..40 {
                let (x, y) = (f64::from(i) * 100.0 + 6.0, f64::from(j) * 100.0 + 6.0);
                holes.push(ring(x, y, 94.0));
                houses.push(Polygon::new(ring(x + 30.0, y + 30.0, 20.0), Vec::new()));
            }
        }
        let mut polygons = vec![Polygon::new(ring(0.0, 0.0, side), holes)];
        polygons.extend(houses);
        MultiPolygon(polygons)
    }

    fn vertices_of(area: &MultiPolygon<f64>) -> usize {
        area.coords_count()
    }

    #[test]
    fn the_part_near_a_block_is_a_small_share_of_the_town() {
        // The street network is one polygon, so its bounds do not tell what is near: uncut,
        // half of the vertices of the town would be near every block.
        let town = town();
        let near = NearArea::new(&town).near(rect((1000.0, 1000.0), (1100.0, 1100.0)));
        assert!(!near.0.is_empty());
        assert!(
            vertices_of(&near) * 4 < vertices_of(&town),
            "{} of {}",
            vertices_of(&near),
            vertices_of(&town)
        );
    }

    #[test]
    fn inside_a_box_the_pieces_cover_what_the_area_covers() {
        let town = town();
        let area = NearArea::new(&town);
        for (min, max) in [
            ((1000.0, 1000.0), (1100.0, 1100.0)),
            ((-50.0, -50.0), (333.0, 77.0)),
            ((1950.0, 1950.0), (2060.0, 2060.0)),
            ((0.0, 0.0), (4006.0, 4006.0)),
        ] {
            let bounds = MultiPolygon(vec![rect(min, max).to_polygon()]);
            let whole = town.intersection(&bounds).unsigned_area();
            let near = area.near(rect(min, max));
            let pieces: f64 = near
                .0
                .iter()
                .map(|piece| {
                    MultiPolygon(vec![piece.clone()])
                        .intersection(&bounds)
                        .unsigned_area()
                })
                .sum();
            assert!(
                (whole - pieces).abs() < 1e-3,
                "{min:?}: {whole} and {pieces}"
            );
        }
    }

    /// A line across the cuts is clipped against the pieces as against the whole area: the
    /// cuts inside the area leave no trace.
    #[test]
    fn a_line_is_clipped_against_the_pieces_as_against_the_whole() {
        let town = town();
        let area = NearArea::new(&town);
        for (from, to) in [
            ((-20.0, 13.0), (4100.0, 3777.0)),
            ((1500.0, 3.0), (2700.0, 3.0)),
            ((2003.0, 100.0), (2003.0, 3900.0)),
            ((640.0, 640.0), (660.0, 660.0)),
        ] {
            let line = LineString::from(vec![from, to]);
            let bounds = line.bounding_rect().unwrap();
            let lines = MultiLineString(vec![line]);
            for invert in [true, false] {
                let whole = town.clip(&lines, invert);
                let near = area.near(bounds).clip(&lines, invert);
                assert_eq!(near.0.len(), whole.0.len(), "{from:?} {invert}");
                let length = |lines: &MultiLineString<f64>| -> f64 {
                    lines.0.iter().map(|l| Euclidean.length(l)).sum()
                };
                assert!(
                    (length(&near) - length(&whole)).abs() < 1e-3,
                    "{from:?} {invert}: {} and {}",
                    length(&near),
                    length(&whole)
                );
            }
        }
    }

    #[test]
    fn an_empty_area_has_nothing_near() {
        let area = NearArea::new(&MultiPolygon(Vec::new()));
        assert!(area.near(rect((0.0, 0.0), (10.0, 10.0))).0.is_empty());
        // Beside the town there is nothing of it.
        let beside = rect((5000.0, 5000.0), (5010.0, 5010.0));
        assert!(NearArea::new(&town()).near(beside).0.is_empty());
    }

    /// A rectangle of `width` × `height` with `along` vertices on its lower and on its upper side,
    /// every second one a metre inward, so that a cut drops none of them as being on a line.
    fn dense(width: f64, height: f64, along: u32) -> Polygon<f64> {
        let x = |i: u32| width * f64::from(i) / f64::from(along - 1);
        let inward = |i: u32| f64::from(i % 2);
        let ring: Vec<(f64, f64)> = (0..along)
            .map(|i| (x(i), inward(i)))
            .chain((0..along).rev().map(|i| (x(i), height - inward(i))))
            .collect();
        Polygon::new(LineString::from(ring), Vec::new())
    }

    #[test]
    fn a_cut_halves_the_longer_side_and_counts_against_the_bound() {
        // Each half still has far more than the vertices of a leaf, so only the bound of one
        // cut ends it.
        let area = dense(400.0, 100.0, 5_000);
        let bounds = rect((0.0, 0.0), (400.0, 100.0));
        let mut parts = Vec::new();
        cut(vec![(bounds, area)], bounds, 1, &mut parts);
        let found: Vec<Rect<f64>> = parts.iter().map(|part| part.bounds).collect();
        assert_eq!(
            found,
            [
                rect((0.0, 0.0), (200.0, 100.0)),
                rect((200.0, 0.0), (400.0, 100.0))
            ]
        );
    }
}
