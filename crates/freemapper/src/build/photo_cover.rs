// SPDX-License-Identifier: AGPL-3.0-or-later

//! The vegetation the photo model sees on the orthophoto, as area objects (#674). It only fills
//! the gaps: where the map or a candidate layer has an area, on residential land and, for open
//! land, where the height model shows trees, the photo adds nothing.

use geo::MapCoords as _;
use geo_types::{Coord, Polygon};

use crate::build::geometry::object_polygon;
use crate::build::out_of_bounds::area_object;
use crate::build::training::OPEN_BELOW_SHARE;
use crate::derive::vegetation::{VegetationClass, outlines};
use crate::georef::Georeferencing;
use crate::omap::{MapCoord, MapObject, SymbolSet};
use crate::raster::{GridSpec, Raster};

/// The source tag of the objects of the photo model.
pub const PHOTO_SOURCE: &str = "photo-model";

/// The smallest patch on the ground.
const MIN_AREA_M2: f64 = 100.0;

/// The values of the class raster (`derive/photo_model.rs`: wood, open land, vineyard) and the
/// ISSprOM symbols they become.
const CLASSES: [(u8, &str); 3] = [(1, "405"), (2, "401"), (3, "414")];
const OPEN: u8 = 2;

/// The areas of `cover` (cells in the projected CRS). `known` are the objects of the map and of
/// the candidate layers: their areas, but for the walkable base fill, are cut out. `residential`
/// and `tree_cover` (share of ground under trees) are in the projected CRS too. An area whose
/// coordinates OOM cannot hold is left out.
pub fn photo_objects(
    cover: &Raster<u8>,
    known: &[MapObject],
    residential: &[Polygon<f64>],
    tree_cover: Option<&Raster<f32>>,
    georef: &Georeferencing,
    symbols: &SymbolSet,
) -> Vec<MapObject> {
    let grid = cover.grid;
    let mut taken = vec![false; cover.data.len()];
    for object in known {
        let base_fill = object.tags.iter().any(|(k, v)| {
            k == freemapper_contract::tags::SOURCE_KEY && v == crate::build::open_land::BASE_SOURCE
        });
        if base_fill || !symbols.draws_area(object.symbol_id) {
            continue;
        }
        if let Some(polygon) = object_polygon(object) {
            let projected = polygon.map_coords(|c| {
                let p =
                    georef.map_to_projected(MapCoord::new(c.x.round() as i32, c.y.round() as i32));
                Coord {
                    x: p.easting,
                    y: p.northing,
                }
            });
            fill(&mut taken, grid, &projected);
        }
    }
    for polygon in residential {
        fill(&mut taken, grid, polygon);
    }

    let mut objects = Vec::new();
    for (value, code) in CLASSES {
        let Some(symbol_id) = symbols.id_for_code(code) else {
            continue;
        };
        let mut mask = Raster::filled(grid, None);
        for (i, (&class, &taken)) in cover.data.iter().zip(&taken).enumerate() {
            let (x, y) = (i as u32 % grid.width, i as u32 / grid.width);
            if class == value
                && !taken
                && !(value == OPEN && tree_cover.is_some_and(|t| under_trees(t, grid, x, y)))
            {
                mask.set(x, y, Some(VegetationClass::Open));
            }
        }
        let tags = vec![(
            freemapper_contract::tags::SOURCE_KEY.to_string(),
            PHOTO_SOURCE.to_string(),
        )];
        objects.extend(
            outlines(&mask, VegetationClass::Open, MIN_AREA_M2)
                .0
                .iter()
                .filter_map(|p| area_object(p, symbol_id, tags.clone(), georef).ok()),
        );
    }
    objects
}

/// Sets the cells of `grid` whose centre lies in `polygon` (even-odd over its rings), row by row.
fn fill(taken: &mut [bool], grid: GridSpec, polygon: &Polygon<f64>) {
    let rings = || std::iter::once(polygon.exterior()).chain(polygon.interiors());
    let (mut south, mut north) = (f64::INFINITY, f64::NEG_INFINITY);
    for c in polygon.exterior().coords() {
        (south, north) = (south.min(c.y), north.max(c.y));
    }
    let row = |n: f64| ((grid.north - n) / grid.pixel_size).floor();
    let first = row(north).max(0.0) as u32;
    let last = (row(south) + 1.0).clamp(0.0, f64::from(grid.height)) as u32;
    let mut crossings = Vec::new();
    for y in first..last {
        let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
        crossings.clear();
        for line in rings().flat_map(|r| r.lines()) {
            let (a, b) = (line.start, line.end);
            if (a.y > n) != (b.y > n) {
                crossings.push(a.x + (n - a.y) / (b.y - a.y) * (b.x - a.x));
            }
        }
        crossings.sort_by(f64::total_cmp);
        for &[from, to] in crossings.as_chunks::<2>().0 {
            // The first and one past the last column with its centre between the crossings.
            let column = |e: f64| {
                ((e - grid.west) / grid.pixel_size - 0.5)
                    .ceil()
                    .clamp(0.0, f64::from(grid.width)) as u32
            };
            for x in column(from)..column(to) {
                taken[(y * grid.width + x) as usize] = true;
            }
        }
    }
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
    use crate::project::MapKind;
    use geo::Area as _;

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
}
