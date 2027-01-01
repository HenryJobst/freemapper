// SPDX-License-Identifier: AGPL-3.0-or-later

//! The gap a road leaves in a view without paths (ADR 0160): the land use of the registers stops at the road
//! parcel, and the road symbol covers that strip on the full map. When a view takes the road away, the
//! neighbouring vegetation area closes it; the base map and the training map stay as they are.

use freemapper_adapter_api::codes;
use geo::{BooleanOps as _, Buffer as _, unary_union};
use geo_types::{Coord, LineString, MultiPolygon, Polygon};

use crate::build::geometry::object_polygon;
use crate::omap::model::closed_ring;
use crate::omap::{MapCoord, MapObject, MapObjectKind, SymbolSet};

/// Half the widest strip that is closed, in µm on paper.
const HALF_GAP: f64 = 1000.0;

/// The area symbols of vegetation and open land that may close a strip.
const FILLS: [&str; 12] = [
    codes::OPEN_LAND,
    codes::OPEN_LAND_SCATTERED_TREES,
    codes::ROUGH_OPEN_LAND,
    codes::ROUGH_OPEN_LAND_SCATTERED_TREES,
    codes::FOREST,
    codes::SLOW_RUNNING,
    codes::WALK,
    codes::DENSEST_VEGETATION,
    codes::CULTIVATED_LAND,
    codes::ORCHARD,
    codes::VINEYARD,
    codes::NO_ENTRY_AREA,
];

fn code_of<'a>(set: &'a SymbolSet, object: &MapObject) -> Option<&'a str> {
    set.code_for_id(object.symbol_id)
}

fn major(code: &str) -> &str {
    code.split('.').next().unwrap_or(code)
}

/// The areas that fill what the removed roads and paths of `removed` leave open between the areas `kept`:
/// only strips at most twice [`HALF_GAP`] wide, along a removed line.
pub(crate) fn fill_road_gaps(
    set: &SymbolSet,
    kept: &[&MapObject],
    removed: &[&MapObject],
) -> Vec<MapObject> {
    let roads: Vec<Polygon<f64>> = removed
        .iter()
        .filter(|o| {
            matches!(o.kind, MapObjectKind::Path)
                && code_of(set, o).is_some_and(|c| {
                    matches!(
                        major(c),
                        codes::WIDE_ROAD
                            | codes::ROAD
                            | codes::VEHICLE_TRACK
                            | codes::FOOTPATH
                            | codes::SMALL_FOOTPATH
                            | codes::INDISTINCT_PATH
                    )
                })
        })
        .flat_map(|o| line_of(o).buffer(2.0 * HALF_GAP).0)
        .collect();
    let areas: Vec<(&MapObject, Polygon<f64>)> = kept
        .iter()
        .filter(|o| code_of(set, o).is_some_and(|c| FILLS.contains(&major(c))))
        .filter_map(|o| Some((*o, object_polygon(o)?)))
        .collect();
    if roads.is_empty() || areas.is_empty() {
        return Vec::new();
    }
    let union = unary_union(areas.iter().map(|(_, p)| p));
    let mut gaps = union
        .buffer(HALF_GAP)
        .buffer(-HALF_GAP)
        .difference(&union)
        .intersection(&unary_union(&roads));
    let mut symbols: Vec<u32> = Vec::new();
    for (object, _) in &areas {
        if !symbols.contains(&object.symbol_id) {
            symbols.push(object.symbol_id);
        }
    }
    let mut fills = Vec::new();
    for symbol_id in symbols {
        let near = unary_union(
            areas
                .iter()
                .filter(|(o, _)| o.symbol_id == symbol_id)
                .map(|(_, p)| p),
        )
        .buffer(2.0 * HALF_GAP);
        let part: MultiPolygon<f64> = gaps.intersection(&near);
        gaps = gaps.difference(&part);
        fills.extend(part.0.iter().filter_map(|p| area(symbol_id, p)));
    }
    fills
}

fn line_of(object: &MapObject) -> LineString<f64> {
    object
        .coords
        .iter()
        .map(|c| Coord {
            x: f64::from(c.x),
            y: f64::from(c.y),
        })
        .collect()
}

/// The area object of `polygon` (µm); none for a sliver that rounds away.
fn area(symbol_id: u32, polygon: &Polygon<f64>) -> Option<MapObject> {
    let ring = |ring: &LineString<f64>| -> Vec<MapCoord> {
        #[expect(clippy::cast_possible_truncation, reason = "paper µm fit an i32")]
        let mut points: Vec<(i32, i32)> = ring
            .coords()
            .map(|c| (c.x.round() as i32, c.y.round() as i32))
            .collect();
        points.dedup();
        closed_ring(&points)
    };
    let mut coords = ring(polygon.exterior());
    if coords.len() < 4 {
        return None;
    }
    coords.extend(
        polygon
            .interiors()
            .iter()
            .map(ring)
            .filter(|r| r.len() >= 4)
            .flatten(),
    );
    Some(MapObject {
        symbol_id,
        kind: MapObjectKind::Path,
        coords,
        tags: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::Contains as _;
    use geo_types::Point;

    fn square(set: &SymbolSet, code: &str, x: (i32, i32), y: (i32, i32)) -> MapObject {
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Path,
            coords: closed_ring(&[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)]),
            tags: Vec::new(),
        }
    }

    fn road(set: &SymbolSet, code: &str, x: i32) -> MapObject {
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Path,
            coords: vec![MapCoord::new(x, 0), MapCoord::new(x, 20_000)],
            tags: Vec::new(),
        }
    }

    fn covers(fills: &[MapObject], x: f64, y: f64) -> bool {
        fills
            .iter()
            .filter_map(object_polygon)
            .any(|p| p.contains(&Point::new(x, y)))
    }

    #[test]
    fn the_strip_under_a_removed_road_is_closed_by_the_areas_beside_it() {
        let set = SymbolSet::isom_2017_2(1.0);
        let west = square(&set, "401", (0, 10_000), (0, 20_000));
        let east = square(&set, "401", (11_500, 20_000), (0, 20_000));
        let way = road(&set, "503", 10_700);
        let fills = fill_road_gaps(&set, &[&west, &east], &[&way]);
        assert!(covers(&fills, 10_750.0, 10_000.0), "{fills:?}");
        assert!(fills.iter().all(|f| f.symbol_id == west.symbol_id));
    }

    #[test]
    fn open_land_beside_forest_and_wide_gaps_stay_as_they_are() {
        let set = SymbolSet::isom_2017_2(1.0);
        let west = square(&set, "401", (0, 10_000), (0, 20_000));
        let way = road(&set, "503", 10_700);
        assert!(!covers(
            &fill_road_gaps(&set, &[&west], &[&way]),
            10_750.0,
            10_000.0
        ));
        let far = square(&set, "401", (14_000, 20_000), (0, 20_000));
        assert!(!covers(
            &fill_road_gaps(&set, &[&west, &far], &[&way]),
            12_000.0,
            10_000.0
        ));
        // A strip without a removed road is none of the view's business.
        let east = square(&set, "401", (11_500, 20_000), (0, 20_000));
        assert!(fill_road_gaps(&set, &[&west, &east], &[]).is_empty());
    }
}
