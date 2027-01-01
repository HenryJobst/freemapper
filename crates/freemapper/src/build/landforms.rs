// SPDX-License-Identifier: AGPL-3.0-or-later

//! Landform candidates from the landforms of `derive` (ADR 0104).

use freemapper_adapter_api::codes;
use freemapper_adapter_api::tags;
use freemapper_sources::land_class::{LandClass, land_class};
use geo::{
    BoundingRect, Contains as _, Distance as _, InterpolateLine as _, Length as _, MapCoords as _,
};
use geo_types::{LineString, MultiPolygon, Point, Polygon, Rect};

use crate::build::content::LANDFORM_KEY;
use crate::crs::ProjectedPoint;
use crate::derive::landforms::{Landform, LandformKind};
use crate::georef::{GeorefError, Georeferencing};
use crate::measure::{SymbolMm, SymbolScale};
use crate::omap::coord::MapCoord;
use crate::omap::{MapObject, MapObjectKind, SymbolSet, closed_ring};
use crate::sources::alkis::LandUse;

/// ISSprOM symbols of the landform candidates (`derive/landforms.rs`).
const LANDFORM_CODES: [(LandformKind, &str); 6] = [
    (LandformKind::Knoll, codes::SMALL_KNOLL),
    (LandformKind::ElongatedKnoll, codes::ELONGATED_KNOLL),
    (LandformKind::Depression, codes::SMALL_DEPRESSION),
    (LandformKind::Bank, codes::EARTH_BANK),
    (LandformKind::Cliff, codes::IMPASSABLE_CLIFF),
    (LandformKind::RockFace, codes::GIGANTIC_BOULDER),
];
/// A knoll on bare rock is a rock tower or a block, not a knoll of the ground: a boulder (204) from 1 m
/// on, a large boulder (205) from 2 m on (ISOM 2017-2). Bare rock is the symbol 214 of the
/// objects drawn so far, which OpenStreetMap gives as `natural=bare_rock` (ADR 0199).
const BARE_ROCK_CODE: &str = codes::BARE_ROCK;
const BOULDER_CODE: &str = codes::BOULDER;
const LARGE_BOULDER_CODE: &str = codes::LARGE_BOULDER;
/// Boulders closer than their symbols allow (0.4 mm wide and 0.15 mm between symbols, centre to
/// centre) cannot be drawn singly: three or more in a chain are a boulder cluster (207). The
/// room is that of the symbols, so it grows with them (ADR 0118).
const BOULDER_CLUSTER_CODE: &str = codes::BOULDER_CLUSTER;
const BOULDER_GAP_MM: SymbolMm = SymbolMm(0.55);
const BOULDER_CLUSTER_MIN: usize = 3;
const BOULDER_MIN_HEIGHT_M: f64 = 1.0;
const LARGE_BOULDER_MIN_HEIGHT_M: f64 = 2.0;
/// Lines already drawn that a bank or cliff from the terrain would only repeat: earth banks and
/// walls, cliffs, walls and fences.
const DRAWN_JUMP_CODES: [&str; 9] = [
    codes::EARTH_BANK,
    codes::EARTH_BANK_VERY_HIGH,
    codes::SMALL_EARTH_WALL,
    codes::IMPASSABLE_CLIFF,
    codes::PASSABLE_WALL,
    codes::RETAINED_WALL,
    codes::IMPASSABLE_WALL,
    codes::FENCE,
    codes::IMPASSABLE_FENCE,
];
/// A cliff along roads and buildings is offered as an impassable wall: it is mostly a retaining
/// wall, and an earth bank would show something impassable as passable.
const RETAINING_WALL_CODE: &str = codes::IMPASSABLE_WALL;
/// A landform this close to a building, or a bank this close to the water or to a drawn line,
/// is left out (ground metres): DGM1 is interpolated under buildings, and a wall or shore
/// already shows the jump.
const LANDFORM_CLEARANCE_M: f64 = 2.0;
/// A depression this close to a building is a light well, a basement stair or a hollow DGM1
/// makes between houses, not a hollow of the ground (ground metres).
const DEPRESSION_CLEARANCE_M: f64 = 8.0;
/// ALKIS land use where a knoll or depression is a heap, a garden mound, a courtyard or a ramp
/// rather than a form of the ground: built land, allotments and traffic areas. Schools and other
/// land of `Fläche besonderer funktionaler Prägung` stay open, because schoolyard maps lie there.
const BUILT_LAND_USE: [LandClass; 3] = [
    LandClass::Residential,
    LandClass::Mixed,
    LandClass::Industry,
];
const TRAFFIC_LAND_USE: [LandClass; 6] = [
    LandClass::Road,
    LandClass::Way,
    LandClass::Square,
    LandClass::Railway,
    LandClass::AirTraffic,
    LandClass::Shipping,
];
/// A cliff that runs mostly this close to a traffic area, or to a building, is a retaining wall
/// more often than a cliff: it is offered as [`RETAINING_WALL_CODE`] (ground metres).
const CLIFF_TRAFFIC_M: f64 = 3.0;
const CLIFF_BUILDING_M: f64 = 5.0;

/// The landforms of `derive`, with the terrain model they come from: its source and the newest
/// currency of its tiles, as tag values.
pub struct Landforms {
    pub forms: Vec<Landform>,
    pub source: String,
    pub currency: Option<String>,
}

/// Geometries with their bounding boxes. The exact distance to every building of a town, metre by
/// metre along every bank, takes minutes, so the boxes pick the few that can be near.
struct Boxed<'a, G>(Vec<(Option<Rect<f64>>, &'a G)>);

impl<'a, G: BoundingRect<f64>> Boxed<'a, G> {
    fn new(items: impl IntoIterator<Item = &'a G>) -> Self {
        Self(
            items
                .into_iter()
                .map(|g| (g.bounding_rect().into(), g))
                .collect(),
        )
    }

    /// Every geometry that may lie within `metres` of something inside `bounds`, and a few more.
    /// One without a box is always among them.
    fn near(&self, bounds: Option<Rect<f64>>, metres: f64) -> Vec<&'a G> {
        // The rounding of the exact distance must not lose a geometry at the limit.
        let reach = metres + 0.01;
        self.0
            .iter()
            .filter(|(own, _)| match (own, &bounds) {
                (Some(a), Some(b)) => {
                    a.min().x - reach <= b.max().x
                        && b.min().x - reach <= a.max().x
                        && a.min().y - reach <= b.max().y
                        && b.min().y - reach <= a.max().y
                }
                _ => true,
            })
            .map(|(_, g)| *g)
            .collect()
    }
}

/// Whether most of `line`, sampled every metre, is `near`.
fn mostly(line: &LineString<f64>, near: impl Fn(&Point<f64>) -> bool) -> bool {
    let samples = (geo::Euclidean.length(line) / 1.0).ceil().max(1.0) as usize;
    let close = (0..=samples)
        .filter_map(|k| geo::Euclidean.point_at_ratio_from_start(line, k as f64 / samples as f64))
        .filter(|p| near(p))
        .count();
    2 * close > samples + 1
}

/// Candidate objects for `landforms` (knolls 109, 110, depressions 111, banks 104, cliffs 201,
/// retaining walls 515) within `buffer_m` of `map_area`, each tagged [`LANDFORM_KEY`] so the
/// content settings place them as the group `landforms`. `drawn` are the objects of the map and
/// of the candidates map so far.
#[allow(clippy::too_many_arguments)]
pub fn landform_objects(
    landforms: &Landforms,
    footprints: &[Polygon<f64>],
    land_use: &[LandUse],
    water: &MultiPolygon<f64>,
    drawn: &[&MapObject],
    map_area: &Polygon<f64>,
    buffer_m: f64,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> Result<Vec<MapObject>, GeorefError> {
    let Landforms {
        forms,
        source,
        currency,
    } = landforms;
    let jump_ids: Vec<u32> = DRAWN_JUMP_CODES
        .iter()
        .filter_map(|c| symbol_set.id_for_code(c))
        .collect();
    let drawn_lines: Vec<geo_types::LineString<f64>> = drawn
        .iter()
        .filter(|o| jump_ids.contains(&o.symbol_id) && matches!(o.kind, MapObjectKind::Path))
        .map(|o| {
            o.coords
                .iter()
                .map(|c| {
                    let p = georef.map_to_projected(*c);
                    (p.easting, p.northing)
                })
                .collect::<Vec<_>>()
                .into()
        })
        .collect();
    // The bare rock drawn so far, in projected metres.
    let rock: Vec<Polygon<f64>> = symbol_set
        .id_for_code(BARE_ROCK_CODE)
        .map(|id| {
            drawn
                .iter()
                .filter(|o| o.symbol_id == id)
                .filter_map(|o| crate::build::geometry::object_polygon(o))
                .map(|polygon| {
                    polygon.map_coords(|c| {
                        let p = georef.map_to_projected(MapCoord::new(c.x as i32, c.y as i32));
                        geo_types::Coord {
                            x: p.easting,
                            y: p.northing,
                        }
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let land = |keep: &dyn Fn(&LandUse) -> bool| -> Vec<&geo_types::MultiPolygon<f64>> {
        land_use
            .iter()
            .filter(|l| keep(l))
            .map(|l| &l.footprint)
            .collect()
    };
    let built = land(&|l| {
        land_class(l).is_some_and(|c| BUILT_LAND_USE.contains(&c))
            || land_class(l).is_some_and(|c| TRAFFIC_LAND_USE.contains(&c))
            || l.bez.as_deref() == Some(crate::build::out_of_bounds::ALLOTMENT_BEZ)
    });
    let built = Boxed::new(built);
    let traffic = Boxed::new(land(&|l| {
        land_class(l).is_some_and(|c| TRAFFIC_LAND_USE.contains(&c))
    }));
    let buildings = Boxed::new(footprints);
    let water = Boxed::new(water);
    let drawn_lines = Boxed::new(&drawn_lines);
    let near_building = |p: &Point<f64>, metres: f64| {
        buildings
            .near(p.bounding_rect().into(), metres)
            .iter()
            .any(|f| geo::Euclidean.distance(p, *f) <= metres)
    };
    // A bank at the edge of a building says nothing about the ground.
    let along_buildings = |line: &LineString<f64>| {
        let buildings = buildings.near(line.bounding_rect(), LANDFORM_CLEARANCE_M);
        mostly(line, |p| {
            buildings
                .iter()
                .any(|f| geo::Euclidean.distance(p, *f) <= LANDFORM_CLEARANCE_M)
        })
    };
    // A bank is a repeat when most of it lies along a drawn line or the water.
    let repeats = |line: &LineString<f64>| {
        let water = water.near(line.bounding_rect(), LANDFORM_CLEARANCE_M);
        let lines = drawn_lines.near(line.bounding_rect(), LANDFORM_CLEARANCE_M);
        mostly(line, |p| {
            water
                .iter()
                .any(|w| geo::Euclidean.distance(p, *w) <= LANDFORM_CLEARANCE_M)
                || lines
                    .iter()
                    .any(|l| geo::Euclidean.distance(p, *l) <= LANDFORM_CLEARANCE_M)
        })
    };
    let along_roads = |line: &LineString<f64>| {
        let traffic = traffic.near(line.bounding_rect(), CLIFF_TRAFFIC_M);
        let buildings = buildings.near(line.bounding_rect(), CLIFF_BUILDING_M);
        mostly(line, |p| {
            traffic
                .iter()
                .any(|t| geo::Euclidean.distance(p, *t) <= CLIFF_TRAFFIC_M)
                || buildings
                    .iter()
                    .any(|f| geo::Euclidean.distance(p, *f) <= CLIFF_BUILDING_M)
        })
    };
    // The rock faces: a bank or cliff that runs along them is the edge of the black area.
    let faces: Vec<Polygon<f64>> = forms
        .iter()
        .filter(|f| f.kind.is_area())
        .map(|f| Polygon::new(f.points.clone().into(), vec![]))
        .collect();
    let faces = Boxed::new(&faces);
    let in_a_face = |line: &LineString<f64>| {
        let faces = faces.near(line.bounding_rect(), LANDFORM_CLEARANCE_M);
        mostly(line, |p| {
            faces
                .iter()
                .any(|f| geo::Euclidean.distance(p, *f) <= LANDFORM_CLEARANCE_M)
        })
    };
    let mut objects = Vec::new();
    // The boulders of bare rock, as (point, height, object): they may become clusters.
    let mut boulders: Vec<((f64, f64), f64, MapObject)> = Vec::new();
    for form in forms {
        let landform = form.kind;
        let Some(mut code) = LANDFORM_CODES
            .iter()
            .find(|(k, _)| *k == landform)
            .map(|(_, code)| *code)
        else {
            continue;
        };
        if landform == LandformKind::Cliff
            && along_roads(&geo_types::LineString::from(form.points.clone()))
        {
            code = RETAINING_WALL_CODE;
        }
        // A knoll on bare rock is a block or a tower of rock.
        if matches!(landform, LandformKind::Knoll | LandformKind::ElongatedKnoll)
            && form.height_m >= BOULDER_MIN_HEIGHT_M
            && rock
                .iter()
                .any(|r| r.contains(&geo_types::Point::from(form.points[0])))
        {
            let boulder = if form.height_m >= LARGE_BOULDER_MIN_HEIGHT_M {
                LARGE_BOULDER_CODE
            } else {
                BOULDER_CODE
            };
            if symbol_set.id_for_code(boulder).is_some() {
                code = boulder;
            }
        }
        let Some(symbol_id) = symbol_set.id_for_code(code) else {
            continue;
        };
        let geometry: geo_types::Geometry<f64> = if form.kind.is_point() {
            geo_types::Point::from(form.points[0]).into()
        } else if form.kind.is_area() {
            geo_types::Polygon::new(form.points.clone().into(), vec![]).into()
        } else {
            geo_types::LineString::from(form.points.clone()).into()
        };
        if geo::Euclidean.distance(&geometry, map_area) > buffer_m {
            continue;
        }
        match &geometry {
            geo_types::Geometry::Point(p) if near_building(p, LANDFORM_CLEARANCE_M) => continue,
            // A line goes only when most of it is at a building: a terrace bank may end there.
            geo_types::Geometry::LineString(l) if along_buildings(l) => continue,
            geo_types::Geometry::Point(p)
                if water
                    .near(p.bounding_rect().into(), 0.0)
                    .iter()
                    .any(|w| geo::Euclidean.distance(p, *w) == 0.0) =>
            {
                continue;
            }
            geo_types::Geometry::Point(p)
                if built
                    .near(p.bounding_rect().into(), 0.0)
                    .iter()
                    .any(|b| b.contains(p)) =>
            {
                continue;
            }
            geo_types::Geometry::Point(p)
                if landform == LandformKind::Depression
                    && near_building(p, DEPRESSION_CLEARANCE_M) =>
            {
                continue;
            }
            geo_types::Geometry::LineString(l) if repeats(l) || in_a_face(l) => continue,
            _ => {}
        }
        let coords: Vec<MapCoord> = form
            .points
            .iter()
            .map(|(e, n)| {
                georef
                    .projected_to_map(ProjectedPoint {
                        easting: *e,
                        northing: *n,
                    })
                    .map(|c| MapCoord::new(c.x, c.y))
            })
            .collect::<Result<_, _>>()?;
        let coords = if form.kind.is_area() {
            let ring: Vec<(i32, i32)> = coords.iter().map(|c| (c.x, c.y)).collect();
            closed_ring(&ring)
        } else {
            coords
        };
        let kind = if form.kind.is_point() {
            // The rotation on paper: the direction of the knoll, turned by the grivation.
            let (e, n) = form.points[0];
            let r = form.rotation_deg.to_radians();
            let ahead = georef.projected_to_map(ProjectedPoint {
                easting: e + r.cos(),
                northing: n + r.sin(),
            })?;
            // Symbol 110 is long along its own y axis, so it turns a quarter less than its axis.
            let rotation_rad =
                if form.kind == LandformKind::ElongatedKnoll && code == codes::ELONGATED_KNOLL {
                    f64::from(coords[0].y - ahead.y).atan2(f64::from(ahead.x - coords[0].x))
                        - std::f64::consts::FRAC_PI_2
                } else {
                    0.0
                };
            MapObjectKind::Point { rotation_rad }
        } else {
            MapObjectKind::Path
        };
        let mut tags = vec![
            (tags::SOURCE_KEY.to_string(), source.clone()),
            (
                tags::HEIGHT_KEY.to_string(),
                format!("{:.1}", form.height_m),
            ),
            (LANDFORM_KEY.to_string(), form.kind.name().to_string()),
        ];
        if let Some(currency) = currency {
            tags.push((tags::CURRENCY_KEY.to_string(), currency.clone()));
        }
        let object = MapObject {
            symbol_id,
            kind,
            coords,
            tags,
        };
        if code == BOULDER_CODE || code == LARGE_BOULDER_CODE {
            boulders.push((form.points[0], form.height_m, object));
        } else {
            objects.push(object);
        }
    }
    objects.extend(boulders_and_clusters(
        boulders,
        georef,
        symbol_set,
        source,
        currency.as_deref(),
    )?);
    Ok(objects)
}

/// The boulders as they are, except that boulders closer together than their symbols allow
/// ([`BOULDER_GAP_MM`] of the symbols), three or more in a chain, become one boulder cluster (207) at
/// their centre, as high as the highest of them. Without the symbol they stay single.
fn boulders_and_clusters(
    boulders: Vec<((f64, f64), f64, MapObject)>,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
    source: &str,
    currency: Option<&str>,
) -> Result<Vec<MapObject>, GeorefError> {
    let Some(cluster_id) = symbol_set.id_for_code(BOULDER_CLUSTER_CODE) else {
        return Ok(boulders.into_iter().map(|(_, _, o)| o).collect());
    };
    let scale = SymbolScale::drawn_with(symbol_set, georef.scale_denominator);
    let gap_m = BOULDER_GAP_MM.on_paper(scale).0 * georef.metres_per_map_mm();
    // The chains of boulders: each boulder joins the group of every one within `gap_m`.
    let mut group: Vec<usize> = (0..boulders.len()).collect();
    for i in 0..boulders.len() {
        for j in 0..i {
            let ((e1, n1), (e2, n2)) = (boulders[i].0, boulders[j].0);
            if (e1 - e2).hypot(n1 - n2) <= gap_m {
                let (from, to) = (group[i], group[j]);
                for g in group.iter_mut().filter(|g| **g == from) {
                    *g = to;
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut done = vec![false; boulders.len()];
    for first in 0..boulders.len() {
        if done[first] {
            continue;
        }
        let members: Vec<usize> = (first..boulders.len())
            .filter(|&k| group[k] == group[first])
            .collect();
        for &k in &members {
            done[k] = true;
        }
        if members.len() < BOULDER_CLUSTER_MIN {
            out.extend(members.iter().map(|&k| boulders[k].2.clone()));
            continue;
        }
        let count = members.len() as f64;
        let (e, n) = members.iter().fold((0.0, 0.0), |(e, n), &k| {
            (e + boulders[k].0.0 / count, n + boulders[k].0.1 / count)
        });
        let height = members.iter().map(|&k| boulders[k].1).fold(0.0, f64::max);
        let at = georef.projected_to_map(ProjectedPoint {
            easting: e,
            northing: n,
        })?;
        let mut tags = vec![
            (tags::SOURCE_KEY.to_string(), source.to_string()),
            (tags::HEIGHT_KEY.to_string(), format!("{height:.1}")),
            (
                LANDFORM_KEY.to_string(),
                LandformKind::Knoll.name().to_string(),
            ),
            (tags::BOULDERS_KEY.to_string(), members.len().to_string()),
        ];
        if let Some(currency) = currency {
            tags.push((tags::CURRENCY_KEY.to_string(), currency.to_string()));
        }
        out.push(MapObject {
            symbol_id: cluster_id,
            kind: MapObjectKind::Point { rotation_rad: 0.0 },
            coords: vec![MapCoord::new(at.x, at.y)],
            tags,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64) -> Polygon<f64> {
        Rect::new((x, y), (x + 10.0, y + 10.0)).to_polygon()
    }

    /// The four squares lie exactly 2 m left, right, below and above the line.
    #[test]
    fn the_boxes_keep_everything_in_reach_and_drop_the_rest() {
        let line = LineString::from(vec![(0.0, 0.0), (20.0, 20.0)]);
        let reached = [
            square(-12.0, 5.0),
            square(22.0, 5.0),
            square(5.0, -12.0),
            square(5.0, 22.0),
        ];
        let away = [
            square(-12.1, 5.0),
            square(22.1, 5.0),
            square(5.0, -12.1),
            square(5.0, 22.1),
        ];
        let boxed = Boxed::new(reached.iter().chain(&away));
        let near = boxed.near(line.bounding_rect(), 2.0);
        assert_eq!(near, reached.iter().collect::<Vec<_>>());
    }

    #[test]
    fn a_geometry_without_a_box_is_always_checked() {
        let empty = Polygon::new(LineString::new(vec![]), vec![]);
        let point = Point::new(0.0, 0.0);
        let boxed = Boxed::new([&empty]);
        assert_eq!(boxed.near(point.bounding_rect().into(), 1.0), [&empty]);
    }

    /// A line that is near for exactly half of its samples is not mostly near.
    #[test]
    fn mostly_is_more_than_half() {
        let line = LineString::from(vec![(0.0, 0.0), (9.0, 0.0)]);
        // Ten samples, at 0, 1, …, 9.
        assert!(!mostly(&line, |p| p.x() < 4.5));
        assert!(mostly(&line, |p| p.x() < 5.5));
    }

    #[test]
    fn a_knoll_in_the_water_goes_and_one_beside_it_stays() {
        let centre = crate::crs::LatLon {
            lat: 52.5786,
            lon: 13.8810,
        };
        let georef = Georeferencing::new(centre, 15_000, "2026-11-08".parse().unwrap()).unwrap();
        let at = georef.map_to_projected(MapCoord::new(0, 0));
        let (e, n) = (at.easting, at.northing);
        let knoll = |dx: f64, dy: f64| Landform {
            kind: LandformKind::Knoll,
            points: vec![(e + dx, n + dy)],
            rotation_deg: 0.0,
            height_m: 1.5,
        };
        // The box of the triangle holds both knolls, the triangle only the first.
        let water = MultiPolygon::from(Polygon::new(
            vec![(e, n), (e + 100.0, n), (e, n + 100.0)].into(),
            vec![],
        ));
        let set = SymbolSet::isom_2017_2(1.0);
        let area = Rect::new((e - 200.0, n - 200.0), (e + 200.0, n + 200.0)).to_polygon();
        let drawn = |water: &MultiPolygon<f64>| {
            let landforms = Landforms {
                forms: vec![knoll(20.0, 20.0), knoll(80.0, 80.0)],
                source: "x".to_string(),
                currency: None,
            };
            landform_objects(&landforms, &[], &[], water, &[], &area, 0.0, &georef, &set).unwrap()
        };
        assert_eq!(drawn(&MultiPolygon::new(vec![])).len(), 2);
        let kept = drawn(&water);
        assert_eq!(kept.len(), 1);
        let found = georef.map_to_projected(kept[0].coords[0]);
        assert!((found.easting - e - 80.0).abs() < 1.0, "{found:?}");
    }

    /// Three boulders in a row, `apart` metres from one to the next, on a forest map at
    /// `denominator` whose symbols are drawn `enlargement` times as large: the symbols they
    /// come out as.
    fn boulder_row(apart: f64, denominator: u32, enlargement: f64) -> Vec<u32> {
        let centre = crate::crs::LatLon {
            lat: 52.5786,
            lon: 13.8810,
        };
        let georef =
            Georeferencing::new(centre, denominator, "2026-11-08".parse().unwrap()).unwrap();
        let set = SymbolSet::isom_2017_2(enlargement);
        let at = georef.map_to_projected(MapCoord::new(0, 0));
        let boulders = (0..3)
            .map(|k| {
                let (e, n) = (at.easting + f64::from(k) * apart, at.northing);
                let object = MapObject {
                    symbol_id: set.id_for_code(BOULDER_CODE).unwrap(),
                    kind: MapObjectKind::Point { rotation_rad: 0.0 },
                    coords: vec![MapCoord::new(k, 0)],
                    tags: Vec::new(),
                };
                ((e, n), 1.2, object)
            })
            .collect();
        boulders_and_clusters(boulders, &georef, &set, "x", None)
            .unwrap()
            .iter()
            .map(|o| o.symbol_id)
            .collect()
    }

    /// The boulder symbols need 0.55 mm from centre to centre at 100 %. That is 8.25 m at
    /// 1:15000, and 8.25 m at 1:10000 too, where the symbols are drawn at 150 %: the same
    /// boulders are a cluster on both maps.
    #[test]
    fn the_room_of_the_boulder_symbols_grows_with_them() {
        let set = SymbolSet::isom_2017_2(1.0);
        let (single, cluster) = (
            set.id_for_code(BOULDER_CODE).unwrap(),
            set.id_for_code(BOULDER_CLUSTER_CODE).unwrap(),
        );
        for (denominator, enlargement) in [(15_000, 1.0), (10_000, 1.5), (7_500, 2.0)] {
            assert_eq!(
                boulder_row(7.0, denominator, enlargement),
                [cluster],
                "7 m apart at 1:{denominator}"
            );
            assert_eq!(
                boulder_row(9.0, denominator, enlargement),
                [single; 3],
                "9 m apart at 1:{denominator}"
            );
        }
    }

    /// A bank along the shore repeats the drawn water; one far from it stays.
    #[test]
    fn a_bank_along_the_water_goes_and_one_away_from_it_stays() {
        let centre = crate::crs::LatLon {
            lat: 52.5786,
            lon: 13.8810,
        };
        let georef = Georeferencing::new(centre, 15_000, "2026-11-08".parse().unwrap()).unwrap();
        let at = georef.map_to_projected(MapCoord::new(0, 0));
        let (e, n) = (at.easting, at.northing);
        let bank = |dy: f64| Landform {
            kind: LandformKind::Bank,
            points: vec![(e, n + dy), (e + 60.0, n + dy)],
            rotation_deg: 0.0,
            height_m: 1.5,
        };
        let water =
            MultiPolygon::from(Rect::new((e - 10.0, n - 30.0), (e + 70.0, n - 1.0)).to_polygon());
        let set = SymbolSet::isom_2017_2(1.0);
        let area = Rect::new((e - 200.0, n - 200.0), (e + 200.0, n + 200.0)).to_polygon();
        let landforms = Landforms {
            forms: vec![bank(0.0), bank(80.0)],
            source: "x".to_string(),
            currency: None,
        };
        let kept =
            landform_objects(&landforms, &[], &[], &water, &[], &area, 0.0, &georef, &set).unwrap();
        assert_eq!(kept.len(), 1);
        let found = georef.map_to_projected(kept[0].coords[0]);
        assert!((found.northing - n - 80.0).abs() < 1.0, "{found:?}");
    }
}
