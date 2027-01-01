// SPDX-License-Identifier: AGPL-3.0-or-later

//! The vegetation the photo model sees on the orthophoto, as area objects (#674). It only fills
//! the gaps: where the map or a candidate layer has an area, on residential land and, for open
//! land, where the height model shows trees, the photo adds nothing.

use freemapper_adapter_api::codes;
use geo::algorithm::bool_ops::FillRule;
use geo::orient::Direction;
use geo::{
    Area as _, BooleanOps as _, BoundingRect as _, Intersects as _, MapCoords as _, Orient as _,
};
use geo_types::{Coord, MultiPolygon, Polygon, Rect};

use crate::build::geometry::object_polygon;
use crate::build::out_of_bounds::area_object;
use crate::build::training::OPEN_BELOW_SHARE;
use crate::derive::vegetation::{VegetationClass, outlines_with_holes};
use crate::georef::Georeferencing;
use crate::omap::{MapCoord, MapObject, SymbolSet};
use crate::raster::{GridSpec, Raster};

/// The source tag of the objects of the photo model.
pub const PHOTO_SOURCE: &str = "photo-model";

/// The smallest patch on the ground.
const MIN_AREA_M2: f64 = 100.0;

/// The values of the class raster (`derive/photo_model.rs`: wood, open land, vineyard) and the
/// ISSprOM symbols they become.
const CLASSES: [(u8, &str); 3] = [
    (1, codes::FOREST),
    (2, codes::OPEN_LAND),
    (3, codes::VINEYARD),
];
const OPEN: u8 = 2;

/// The areas of `cover` (cells in the projected CRS). `known` are the objects of the map and of
/// the candidate layers: their areas, but for the walkable base fill, are cut out of the outlines,
/// however small. `residential` and `tree_cover` (share of ground under trees) are in the
/// projected CRS too. An area whose coordinates OOM cannot hold is left out.
pub fn photo_objects(
    cover: &Raster<u8>,
    known: &[MapObject],
    residential: &[Polygon<f64>],
    tree_cover: Option<&Raster<f32>>,
    georef: &Georeferencing,
    symbols: &SymbolSet,
) -> Vec<MapObject> {
    let grid = cover.grid;
    let mut taken: Vec<Polygon<f64>> = known
        .iter()
        .filter(|object| {
            let base_fill = object.tags.iter().any(|(k, v)| {
                k == freemapper_contract::tags::SOURCE_KEY
                    && v == crate::build::open_land::BASE_SOURCE
            });
            !base_fill && symbols.draws_area(object.symbol_id)
        })
        .filter_map(object_polygon)
        .map(|polygon| {
            polygon.map_coords(|c| {
                let p =
                    georef.map_to_projected(MapCoord::new(c.x.round() as i32, c.y.round() as i32));
                Coord {
                    x: p.easting,
                    y: p.northing,
                }
            })
        })
        .collect();
    taken.extend_from_slice(residential);
    // The union reads holes by their winding, which map objects and OSM rings do not keep, and
    // drops a lobe of a ring that crosses itself unless that ring is filled by itself first.
    let taken: Vec<Polygon<f64>> = taken
        .iter()
        .flat_map(|polygon| {
            polygon
                .orient(Direction::Default)
                .union_with_fill_rule(&MultiPolygon::<f64>(Vec::new()), FillRule::NonZero)
        })
        .collect();
    let taken: Vec<(Rect<f64>, Polygon<f64>)> = geo::unary_union(&taken)
        .0
        .into_iter()
        .filter_map(|p| Some((p.bounding_rect()?, p)))
        .collect();

    let mut objects = Vec::new();
    for (value, code) in CLASSES {
        let Some(symbol_id) = symbols.id_for_code(code) else {
            continue;
        };
        let mut mask = Raster::filled(grid, None);
        for (i, &class) in cover.data.iter().enumerate() {
            let (x, y) = (i as u32 % grid.width, i as u32 / grid.width);
            if class == value
                && !(value == OPEN && tree_cover.is_some_and(|t| under_trees(t, grid, x, y)))
            {
                mask.set(x, y, Some(VegetationClass::Open));
            }
        }
        let tags = vec![(
            freemapper_contract::tags::SOURCE_KEY.to_string(),
            PHOTO_SOURCE.to_string(),
        )];
        // Every hole stays: the smallest area is that of a patch.
        for patch in outlines_with_holes(&mask, VegetationClass::Open, MIN_AREA_M2, 0.0) {
            let Some(frame) = patch.bounding_rect() else {
                continue;
            };
            let near: Vec<Polygon<f64>> = taken
                .iter()
                .filter(|(b, _)| b.intersects(&frame))
                .map(|(_, p)| p.clone())
                .collect();
            let left = MultiPolygon(vec![patch]).difference(&MultiPolygon(near));
            objects.extend(
                left.0
                    .iter()
                    .filter(|piece| piece.unsigned_area() >= MIN_AREA_M2)
                    .filter_map(|p| area_object(p, symbol_id, tags.clone(), georef).ok()),
            );
        }
    }
    objects
}

/// Whether the cell `x`, `y` of `grid` is under trees: more than half of the cells of
/// `tree_cover` with their centre in it have trees. Unknown cells count as open.
fn under_trees(tree_cover: &Raster<f32>, grid: GridSpec, x: u32, y: u32) -> bool {
    let t = tree_cover.grid;
    let west = grid.west + f64::from(x) * grid.pixel_size;
    let north = grid.north - f64::from(y) * grid.pixel_size;
    // The cells of `tree_cover` from the first with its centre past `from` to the last before.
    let range = |from: f64, cells: u32| {
        let at = |v: f64| (v / t.pixel_size - 0.5).ceil().clamp(0.0, f64::from(cells)) as u32;
        at(from)..at(from + grid.pixel_size)
    };
    let (mut trees, mut all) = (0, 0);
    for ty in range(t.north - north, t.height) {
        for tx in range(west - t.west, t.width) {
            let share = tree_cover.get(tx, ty);
            trees += u32::from(share >= OPEN_BELOW_SHARE);
            all += 1;
        }
    }
    2 * trees > all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::open_land::walkable_base;
    use crate::build::peripheral::PaperRect;
    use crate::build::points::test_support::{Fixture, fixture};
    use crate::crs::ProjectedPoint;
    use crate::map_kind::MapKind;

    /// A cover of 100 × 100 cells of 2 m whose north-west corner is the reference point.
    fn cover(f: &Fixture, class_of: impl Fn(u32, u32) -> u8) -> Raster<u8> {
        let p = f.georef.ref_projected;
        let grid = GridSpec {
            west: p.easting,
            north: p.northing,
            pixel_size: 2.0,
            width: 100,
            height: 100,
        };
        let mut cover = Raster::filled(grid, 0u8);
        for y in 0..100 {
            for x in 0..100 {
                cover.set(x, y, class_of(x, y));
            }
        }
        cover
    }

    /// A patch of `side` cells of `class` 20 cells in from the north-west corner.
    fn patch(f: &Fixture, class: u8, side: u32) -> Raster<u8> {
        cover(f, |x, y| {
            let inside = |v| (20..20 + side).contains(&v);
            if inside(x) && inside(y) { class } else { 0 }
        })
    }

    /// The square of the projected CRS `east`, `south` metres from the reference point.
    fn square(f: &Fixture, (east, south): (f64, f64), side: f64) -> Polygon<f64> {
        let p = f.georef.ref_projected;
        let (w, n) = (p.easting + east, p.northing - south);
        Polygon::new(
            vec![(w, n), (w + side, n), (w + side, n - side), (w, n - side)].into(),
            vec![],
        )
    }

    fn known(f: &Fixture, code: &str, area: &Polygon<f64>) -> MapObject {
        area_object(area, f.id(code), Vec::new(), &f.georef).unwrap()
    }

    fn run(f: &Fixture, cover: &Raster<u8>, known: &[MapObject]) -> Vec<MapObject> {
        photo_objects(cover, known, &[], None, &f.georef, &f.set)
    }

    fn area_m2(f: &Fixture, o: &MapObject) -> f64 {
        object_polygon(o)
            .unwrap()
            .map_coords(|c| {
                let p: ProjectedPoint = f
                    .georef
                    .map_to_projected(MapCoord::new(c.x as i32, c.y as i32));
                Coord {
                    x: p.easting,
                    y: p.northing,
                }
            })
            .unsigned_area()
    }

    #[test]
    fn a_wood_patch_becomes_405_with_the_photo_source() {
        let f = fixture(MapKind::Sprint);
        for (class, code) in [(1, "405"), (2, "401"), (3, "414")] {
            let objects = run(&f, &patch(&f, class, 20), &[]);
            assert_eq!(objects.len(), 1, "{code}");
            assert_eq!(objects[0].symbol_id, f.id(code));
            assert!(
                objects[0]
                    .tags
                    .contains(&("freemapper:source".to_string(), "photo-model".to_string()))
            );
            // 40 m × 40 m, the corners rounded.
            let area = area_m2(&f, &objects[0]);
            assert!((1400.0..1620.0).contains(&area), "{area}");
        }
    }

    #[test]
    fn where_an_area_is_known_the_photo_adds_nothing() {
        let f = fixture(MapKind::Sprint);
        let cover = patch(&f, 1, 20);
        let all = known(&f, "401", &square(&f, (30.0, 30.0), 60.0));
        assert_eq!(run(&f, &cover, &[all]), []);
        // Half of the patch: the other half stays.
        let half = known(&f, "520", &square(&f, (60.0, 30.0), 60.0));
        let left = run(&f, &cover, &[half]);
        assert_eq!(left.len(), 1);
        let area = area_m2(&f, &left[0]);
        assert!((700.0..830.0).contains(&area), "{area}");
        let over = overlap_m2(&f, &left, &square(&f, (60.0, 30.0), 60.0));
        assert!(over < 1.0, "{over}");
        // The walkable base fill lies under everything, and a closed line is no area.
        let content = PaperRect {
            min_x: -100_000,
            min_y: -100_000,
            max_x: 100_000,
            max_y: 100_000,
        };
        let base = walkable_base(&content, MapKind::Sprint, &f.set).unwrap();
        let fence = known(&f, "518", &square(&f, (30.0, 30.0), 60.0));
        assert_eq!(run(&f, &cover, &[base, fence]).len(), 1);
    }

    #[test]
    fn nothing_inside_residential_land() {
        let f = fixture(MapKind::Sprint);
        let residential = [square(&f, (30.0, 30.0), 60.0)];
        for class in 1..=3 {
            let cover = patch(&f, class, 20);
            let objects = photo_objects(&cover, &[], &residential, None, &f.georef, &f.set);
            assert_eq!(objects, [], "{class}");
        }
    }

    /// A ring that crosses itself holds both of its lobes, whatever their winding.
    #[test]
    fn both_lobes_of_a_self_crossing_residential_ring_stay_unpainted() {
        let f = fixture(MapKind::Sprint);
        let p = f.georef.ref_projected;
        let at = |east: f64, south: f64| (p.easting + east, p.northing - south);
        // A figure eight of 20 m: two triangles of 100 m² that meet in the middle.
        let ring = vec![
            at(50.0, 50.0),
            at(70.0, 70.0),
            at(70.0, 50.0),
            at(50.0, 70.0),
        ];
        let residential = [Polygon::new(ring.into(), vec![])];
        let cover = patch(&f, 1, 30);
        let objects = photo_objects(&cover, &[], &residential, None, &f.georef, &f.set);
        assert!(!objects.is_empty());
        let middle = at(60.0, 60.0);
        for side in [at(50.0, 50.0).0, at(70.0, 50.0).0] {
            let lobe = Polygon::new(
                vec![(side, at(0.0, 50.0).1), middle, (side, at(0.0, 70.0).1)].into(),
                vec![],
            );
            assert_eq!(lobe.unsigned_area(), 100.0);
            let over = overlap_m2(&f, &objects, &lobe);
            assert!(over < 1.0, "{over}");
        }
    }

    #[test]
    fn trees_of_the_height_model_keep_open_land_out() {
        let f = fixture(MapKind::Sprint);
        let p = f.georef.ref_projected;
        // Cells of 1 m over the whole cover, all under trees.
        let grid = GridSpec {
            west: p.easting,
            north: p.northing,
            pixel_size: 1.0,
            width: 200,
            height: 200,
        };
        let trees = Raster::filled(grid, 1.0f32);
        let run = |class| {
            let cover = patch(&f, class, 20);
            photo_objects(&cover, &[], &[], Some(&trees), &f.georef, &f.set).len()
        };
        assert_eq!(run(2), 0);
        // The wood stays: nothing else draws it from the height model.
        assert_eq!(run(1), 1);
        assert_eq!(run(3), 1);
    }

    /// The ground of `area` (projected CRS) that `objects` paint, in square metres.
    fn overlap_m2(f: &Fixture, objects: &[MapObject], area: &Polygon<f64>) -> f64 {
        objects
            .iter()
            .map(|o| {
                let painted = object_polygon(o).unwrap().map_coords(|c| {
                    let p = f
                        .georef
                        .map_to_projected(MapCoord::new(c.x as i32, c.y as i32));
                    Coord {
                        x: p.easting,
                        y: p.northing,
                    }
                });
                painted.intersection(area).unsigned_area()
            })
            .sum()
    }

    /// A shed or a pool of 36 m² in a wood: the smallest area of the photo is that of a patch,
    /// not of a hole.
    #[test]
    fn a_small_known_or_residential_area_inside_wood_stays_free() {
        let f = fixture(MapKind::Sprint);
        let shed = square(&f, (57.0, 57.0), 6.0);
        let cover = patch(&f, 1, 30);
        let with_known = run(&f, &cover, &[known(&f, "521", &shed)]);
        let residential = [shed.clone()];
        let with_residential = photo_objects(&cover, &[], &residential, None, &f.georef, &f.set);
        for objects in [with_known, with_residential] {
            assert!(!objects.is_empty());
            let over = overlap_m2(&f, &objects, &shed);
            assert!(over < 1.0, "{over}");
        }
    }

    #[test]
    fn a_small_clearing_of_the_model_stays_open() {
        let f = fixture(MapKind::Sprint);
        // 8 m × 8 m without a class in 60 m × 60 m of wood.
        let cover = cover(&f, |x, y| {
            let inside = |v, from, to| (from..to).contains(&v);
            let patch = inside(x, 20, 50) && inside(y, 20, 50);
            let clearing = inside(x, 32, 36) && inside(y, 32, 36);
            u8::from(patch && !clearing)
        });
        let objects = run(&f, &cover, &[]);
        let middle = square(&f, (66.0, 66.0), 4.0);
        let over = overlap_m2(&f, &objects, &middle);
        assert!(over < 1.0, "{over}");
    }

    #[test]
    fn patches_below_100_m2_are_left() {
        let f = fixture(MapKind::Sprint);
        // 8 m × 8 m and 12 m × 12 m.
        assert_eq!(run(&f, &patch(&f, 1, 4), &[]), []);
        assert_eq!(run(&f, &patch(&f, 1, 6), &[]).len(), 1);
    }

    #[test]
    fn a_hole_of_a_known_polygon_stays_open() {
        let f = fixture(MapKind::Sprint);
        let outer = square(&f, (20.0, 20.0), 80.0);
        let hole = square(&f, (50.0, 50.0), 20.0);
        let ring = Polygon::new(outer.exterior().clone(), vec![hole.exterior().clone()]);
        let objects = run(&f, &patch(&f, 1, 20), &[known(&f, "401", &ring)]);
        assert_eq!(objects.len(), 1);
        let area = area_m2(&f, &objects[0]);
        assert!((300.0..420.0).contains(&area), "{area}");
    }

    #[test]
    fn a_cell_is_under_trees_when_more_than_half_of_it_is() {
        // Cells of 2 m, 4 m east of where the tree cover of 0.5 m cells begins.
        let grid = GridSpec {
            west: 1004.0,
            north: 2000.0,
            pixel_size: 2.0,
            width: 3,
            height: 4,
        };
        // The cell 1, 3 holds the columns 12 to 15 and the rows 12 to 15.
        let cover = |trees: u32| {
            let mut cover = Raster::filled(
                GridSpec {
                    west: 1000.0,
                    north: 2000.0,
                    pixel_size: 0.5,
                    width: 20,
                    height: 20,
                },
                0.0_f32,
            );
            for i in 0..trees {
                cover.set(12 + i % 4, 12 + i / 4, 1.0);
            }
            cover
        };
        assert!(under_trees(&cover(9), grid, 1, 3));
        assert!(!under_trees(&cover(8), grid, 1, 3));
        // Where the tree cover ends, nothing is known.
        assert!(!under_trees(&cover(0), grid, 1, 9));
    }
}
