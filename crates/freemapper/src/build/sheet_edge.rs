// SPDX-License-Identifier: AGPL-3.0-or-later

//! Areas end at the edge of the sheet (ADR 0296): a building, a canopy or a lake that reaches
//! beyond the map content on paper is cut there, as the PDF shows it.

use std::collections::HashMap;

use geo::{BooleanOps as _, BoundingRect as _};
use geo_types::{Coord, Polygon, Rect};

use crate::build::geometry::object_polygon;
use crate::build::peripheral::PaperRect;
use crate::omap::coord::{FLAG_CLOSE, FLAG_CURVE_START};
use crate::omap::{MapObject, MapObjectKind, SymbolSet, closed_ring};

/// Cuts the area objects of `objects` at `sheet`. One that falls into several pieces becomes as
/// many objects with its tags, one wholly outside goes. Points, lines and every area that lies
/// inside stay as they are.
pub fn cut_at_sheet_edge(
    objects: Vec<MapObject>,
    sheet: &PaperRect,
    symbol_set: &SymbolSet,
) -> Vec<MapObject> {
    let sheet = Rect::new(
        Coord {
            x: f64::from(sheet.min_x),
            y: f64::from(sheet.min_y),
        },
        Coord {
            x: f64::from(sheet.max_x),
            y: f64::from(sheet.max_y),
        },
    );
    let window = sheet.to_polygon();
    let mut areas: HashMap<u32, bool> = HashMap::new();
    let mut cut = Vec::with_capacity(objects.len());
    for object in objects {
        let reaches_out = object.coords.iter().any(|c| {
            let (x, y) = (f64::from(c.x), f64::from(c.y));
            x < sheet.min().x || x > sheet.max().x || y < sheet.min().y || y > sheet.max().y
        });
        let is_area = reaches_out
            && is_plain_ring(&object)
            && *areas
                .entry(object.symbol_id)
                .or_insert_with(|| symbol_set.draws_area(object.symbol_id));
        match object_polygon(&object).filter(|_| is_area) {
            Some(polygon) => cut.extend(
                polygon
                    .intersection(&window)
                    .0
                    .iter()
                    .filter(|piece| has_extent(piece))
                    .map(|piece| MapObject {
                        coords: ring_coords(piece),
                        ..object.clone()
                    }),
            ),
            None => cut.push(object),
        }
    }
    cut
}

/// A closed path without curves: its coordinates are the corners of the area.
fn is_plain_ring(object: &MapObject) -> bool {
    matches!(object.kind, MapObjectKind::Path)
        && object
            .coords
            .last()
            .is_some_and(|c| c.flags & FLAG_CLOSE != 0)
        && object
            .coords
            .iter()
            .all(|c| c.flags & FLAG_CURVE_START == 0)
}

/// The piece is more than a line on the map's grid of 1 µm.
fn has_extent(piece: &Polygon<f64>) -> bool {
    piece
        .bounding_rect()
        .is_some_and(|r| r.width() >= 1.0 && r.height() >= 1.0)
}

#[allow(clippy::cast_possible_truncation)] // the corners lie on the sheet
fn ring_coords(polygon: &Polygon<f64>) -> Vec<crate::omap::MapCoord> {
    std::iter::once(polygon.exterior())
        .chain(polygon.interiors())
        .flat_map(|ring| {
            let points: Vec<(i32, i32)> = ring
                .coords()
                .map(|c| (c.x.round() as i32, c.y.round() as i32))
                .collect();
            closed_ring(&points)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omap::MapCoord;
    use geo::Area as _;

    const SHEET: PaperRect = PaperRect {
        min_x: 0,
        min_y: 0,
        max_x: 1000,
        max_y: 800,
    };

    fn object(set: &SymbolSet, code: &str, coords: Vec<MapCoord>) -> MapObject {
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Path,
            coords,
            tags: vec![("freemapper:source_id".to_string(), "a".to_string())],
        }
    }

    fn bounds(o: &MapObject) -> (i32, i32, i32, i32) {
        let (xs, ys) = (
            || o.coords.iter().map(|c| c.x),
            || o.coords.iter().map(|c| c.y),
        );
        (
            xs().min().unwrap(),
            ys().min().unwrap(),
            xs().max().unwrap(),
            ys().max().unwrap(),
        )
    }

    fn cut(set: &SymbolSet, o: MapObject) -> Vec<MapObject> {
        cut_at_sheet_edge(vec![o], &SHEET, set)
    }

    #[test]
    fn buildings_canopies_and_lakes_end_at_the_sheet_edge() {
        let set = SymbolSet::issprom_2019();
        let ring = || closed_ring(&[(900, 100), (5000, 100), (5000, 300), (900, 300)]);
        for code in ["521", "522", "301", "405"] {
            let o = object(&set, code, ring());
            let pieces = cut(&set, o.clone());
            assert_eq!(pieces.len(), 1, "{code}");
            assert_eq!(bounds(&pieces[0]), (900, 100, 1000, 300), "{code}");
            assert_eq!(pieces[0].tags, o.tags, "{code}");
            assert_eq!(pieces[0].symbol_id, o.symbol_id, "{code}");
        }
    }

    #[test]
    fn every_side_of_the_sheet_cuts() {
        let set = SymbolSet::issprom_2019();
        let o = object(
            &set,
            "521",
            closed_ring(&[(-50, -50), (1100, -50), (1100, 900), (-50, 900)]),
        );
        assert_eq!(bounds(&cut(&set, o)[0]), (0, 0, 1000, 800));
    }

    #[test]
    fn what_lies_inside_or_on_the_edge_stays_as_it_is() {
        let set = SymbolSet::issprom_2019();
        let o = object(
            &set,
            "521",
            closed_ring(&[(0, 0), (1000, 0), (1000, 800), (0, 800)]),
        );
        assert_eq!(cut(&set, o.clone()), vec![o]);
    }

    #[test]
    fn a_building_with_two_wings_becomes_two_and_one_outside_goes() {
        let set = SymbolSet::issprom_2019();
        // A U open to the sheet: only the ends of its wings lie on it.
        let u = [
            (900, 100),
            (1200, 100),
            (1200, 500),
            (900, 500),
            (900, 400),
            (1100, 400),
            (1100, 200),
            (900, 200),
        ];
        assert_eq!(cut(&set, object(&set, "521", closed_ring(&u))).len(), 2);
        let outside = closed_ring(&[(1000, 100), (1200, 100), (1200, 200), (1000, 200)]);
        assert_eq!(cut(&set, object(&set, "521", outside)), vec![]);
    }

    #[test]
    fn a_courtyard_stays_open() {
        let set = SymbolSet::issprom_2019();
        let mut coords = closed_ring(&[(500, 100), (1500, 100), (1500, 700), (500, 700)]);
        coords.extend(closed_ring(&[
            (600, 200),
            (600, 600),
            (800, 600),
            (800, 200),
        ]));
        let pieces = cut(&set, object(&set, "521", coords));
        assert_eq!(pieces.len(), 1);
        let area = object_polygon(&pieces[0]).unwrap().unsigned_area();
        assert!(
            (area - (500.0 * 600.0 - 200.0 * 400.0)).abs() < 1.0,
            "{area}"
        );
    }

    #[test]
    fn lines_and_curves_are_not_cut() {
        let set = SymbolSet::issprom_2019();
        let ring = closed_ring(&[(900, 100), (1200, 100), (1200, 300), (900, 300)]);
        // A closed fence and a closed railway (a combined symbol of two lines).
        for code in ["518", "509.1"] {
            let o = object(&set, code, ring.clone());
            assert_eq!(cut(&set, o.clone()), vec![o], "{code}");
        }
        let mut curved = ring.clone();
        curved[0].flags |= FLAG_CURVE_START;
        let o = object(&set, "521", curved);
        assert_eq!(cut(&set, o.clone()), vec![o]);
    }

    #[test]
    fn a_piece_that_is_only_a_line_has_no_extent() {
        let piece = |width: f64, height: f64| {
            let corners = vec![(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)];
            Polygon::new(corners.into(), vec![])
        };
        assert!(has_extent(&piece(1.0, 1.0)));
        assert!(!has_extent(&piece(0.0, 10.0)));
        assert!(!has_extent(&piece(10.0, 0.0)));
    }
}
