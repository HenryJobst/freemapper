// SPDX-License-Identifier: AGPL-3.0-or-later

//! The training level: the objects of the map and the visible candidates become the objects of
//! the training map, which is printed and run on without rework, so no drawn symbol may lie on
//! another or inside its gap (spec 2026-11-14, Part 3).
//!
//! The steps run in a fixed order, each on what the one before left:
//! 1. lines of one symbol that meet end to end are joined
//!    ([`join_lines`](crate::build::line_join::join_lines)), and an opening between walls and
//!    fences narrower than the norm's is widened to it
//!    (`widen_openings`); the carriageways of the street survey are
//!    drawn in the street areas and its kerb lines inside them go
//!    (`draw_carriageways`(carriageway::draw_carriageways));
//! 2. street furniture (531) on a paved area goes;
//! 3. open land of a park is reduced to its open ground where the tree cover shows trees
//!    (`open_ground`);
//! 4. inside olive green (520) only buildings, water, contours and the ways a runner can cross
//!    stay (`clear_olive`);
//! 5. what is alike is merged: two roads, railways or paths side by side become their middle,
//!    and on a forest map a path or tram in the gap zone of a road goes
//!    (`merge`); the line ends that touched a line before touch one after
//!    (`Junctions`), and the lines that meet end to end are joined again;
//! 6. a line that keeps no gap to an object it keeps apart from is shifted off it, by at most
//!    [`MAX_SHIFT_MM`] and only where that makes no new conflict (`shift_lines`);
//!    the line ends that touched a line before touch one after;
//! 7. a point symbol too close to a way, a building, water or another point is moved off
//!    (`move_points`);
//! 8. what keeps no gap to another object ([`conflicts`], the pairs that keep apart) gives way:
//!    it is cut out there, or dropped when more than half of it is in conflict;
//! 9. lines and areas below the norm's minimum size go; the ways that meet end to end are
//!    joined again, and a line end that touched a line before the merge and touches none now
//!    is drawn onto what is left of that line, when it is in reach, or counted as free.
//!
//! What a step drops is gone from the training map; nothing is tagged hidden. Lines of one
//! network that still run side by side are counted in the report.

mod carriageway;
mod junctions;
mod lines;
mod merge;
mod olive;
mod openings;
mod points;
mod shift;

use crate::build::geometry::distance_by_sqrt;
use freemapper_adapter_api::codes;
use freemapper_adapter_api::tags;
use freemapper_sources::land_class::LandClass;
use std::collections::{BTreeMap, BTreeSet};

use geo::{
    Area as _, BooleanOps as _, BoundingRect as _, Buffer as _, Contains as _, Intersects as _,
};
use geo_types::{Coord, MultiPolygon, Point, Polygon, Rect};

use crate::build::candidates::MIN_LINE_MM;
use crate::build::conflicts::{
    Class, Classes, Conflict, Footprints, Grade, PairMemo, Relation, TOLERANCE_MM, conflicts,
    gap_for, length_in_zones, meeting_points, rank, relation,
};
use crate::build::dedup::tag_holds;
use crate::build::geometry::{distance_to_segment_by_sqrt, object_polygon, xy};
use crate::build::line_cuts::cut_lines_at_ways;
use crate::build::line_join::{TOUCH_M, join_lines_keyed};
use crate::build::open_land::MIN_PIECE_SIDE_MM;
use crate::build::out_of_bounds::{area_object, short_side};
use crate::build::paved::HIDDEN_CARRIAGEWAY;
use crate::build::points::{
    FOREST, HIDDEN_KEY, PAVED_AREA_CODES, SCATTERED_TREES, in_map_units, projected,
};
use crate::derive::vegetation::{CELL_M, VegetationClass, majority, min_area_m2, outlines};
use crate::georef::Georeferencing;
use crate::map_kind::MapKind;
use crate::measure::{PaperMm, PaperMm2, SymbolMm, SymbolMm2, SymbolScale, map_units_per_metre};
use crate::omap::{MapObject, MapObjectKind, SymbolSet};
use crate::raster::{GridSpec, Raster};
use crate::render::geometry::{length, parts};
use crate::render::symbols::RenderSymbols;
use carriageway::draw_carriageways;
use junctions::Junctions;
use merge::merge;
use olive::clear_olive;
pub use olive::{OLIVE_EDGE_MM, WAY_STUB_MM};
use openings::widen_openings;
use points::move_points;
pub use points::{MAX_POINT_SHIFT_MM, MAX_SHIFT_MM};
use shift::shift_lines;

/// The give-way and merge steps stop after this many rounds; what is left then is in the report.
const MAX_ROUNDS: usize = 20;
/// Street furniture: the x of symbol 531, Prominent man-made feature.
const FURNITURE_CODE: &str = codes::PROMINENT_OBJECT;
/// The forest, white on the training map: the single trees in it are part of it.
const FOREST_CODE: &str = codes::FOREST;
/// The tree symbols (large and small) of the point trees.
const TREE_CODES: [&str; 2] = [codes::LARGE_TREE, codes::SMALL_TREE];
/// Open land, the only symbol `open_ground` reduces.
const OPEN_LAND_CODE: &str = codes::OPEN_LAND;
/// The land use of a park, green space or other recreation ground (`freemapper:nutzart` starts
/// with it).
const PARK_NUTZART: &str = LandClass::Recreation.name();
/// An OSM park or public garden (`freemapper:osm` holds one of them).
const OSM_PARKS: [&str; 2] = ["leisure=park", "leisure=garden"];
/// A cell of the tree cover with a smaller share of ground under trees is open ground.
pub(crate) const OPEN_BELOW_SHARE: f32 = 0.5;
/// The window of tree cover read round a park reaches this far past it, beyond the blur of the
/// outlines (three sigmas of 1.5 m and a cell), so that the open ground at the park's edge is
/// not cut by the window's edge.
const COVER_MARGIN_M: f64 = 8.0;
/// The tag of a piece of open ground: what the step did to it.
use freemapper_adapter_api::tags::GENERALIZED_KEY;
/// The value of [`GENERALIZED_KEY`] on a piece of open ground.
const TREE_COVER: &str = "tree cover";
/// ISOM 2017-2 and ISSprOM 2019-2, 532 Stairway: "Minimum length: 3 (graphical) steps". The
/// steps of 532 lie 0.5 mm apart in both bundled symbol sets (`segment_length`), so three steps
/// span 1.0 mm.
const STAIR_MIN_MM: SymbolMm = SymbolMm(1.0);
/// ISSprOM 2019-2, 401 Open land: "Minimum area: 0.5 mm² (footprint 8 m²)".
const OPEN_LAND_MIN_SPRINT: SymbolMm2 = SymbolMm2(0.5);
/// ISOM 2017-2, 401 Open land: "Minimum area: 0.55 mm x 0.55 mm (footprint 8 m x 8 m)".
const OPEN_LAND_MIN_FOREST: SymbolMm2 = SymbolMm2(0.55 * 0.55);
/// 403 Rough open land: ISSprOM 2019-2 "Minimum area: 1 mm² (footprint 16 m²)", ISOM 2017-2
/// "1 mm x 1 mm (footprint 15 m x 15m)".
const ROUGH_OPEN_LAND_MIN: SymbolMm2 = SymbolMm2(1.0);
/// The area symbols with a minimum area: open land (401 to 403), forest (405), the green
/// shades (406 to 410) and café seating (714).
const MIN_AREA_CODES: [&str; 10] = [
    codes::OPEN_LAND,
    codes::OPEN_LAND_SCATTERED_TREES,
    codes::ROUGH_OPEN_LAND,
    codes::FOREST,
    codes::SLOW_RUNNING,
    codes::SLOW_RUNNING_GOOD_VISIBILITY,
    codes::WALK,
    codes::WALK_GOOD_VISIBILITY,
    codes::DENSEST_VEGETATION,
    codes::TEMPORARY_CLOSED,
];

/// ISMTBOM 2022 Rev. 4 (§3.3.3 and the symbol pages): minimum width in mm and minimum area in
/// mm² at 1:15000 of the area symbols that exist under the same number in the ISOM and ISSprOM
/// sets. Symbols the revision gives only an "inside" width (301, 307), a rectangle (308) or a
/// line count (407) are not here.
const MTBO_AREA_MINIMA: [(&str, f64, f64); 13] = [
    (codes::SANDY_GROUND, 1.4, 16.0),
    (codes::BARE_ROCK, 0.3, 4.0),
    (codes::OPEN_LAND, 0.6, 2.0),
    (codes::OPEN_LAND_SCATTERED_TREES, 1.5, 4.0),
    (codes::ROUGH_OPEN_LAND, 0.6, 2.0),
    (codes::ROUGH_OPEN_LAND_SCATTERED_TREES, 0.6, 6.0),
    (codes::FOREST, 0.8, 2.0),
    (codes::SLOW_RUNNING, 0.8, 2.0),
    (codes::PAVED_AREA_BORDERED, 0.9, 2.0),
    (codes::NO_ENTRY_AREA, 1.0, 2.0),
    (codes::BUILDING, 1.0, 1.0),
    (codes::CANOPY, 1.0, 2.0),
    (codes::OUT_OF_BOUNDS, 2.0, 4.0),
];

/// What the training level did, for the summary line and the ADR.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TrainingReport {
    /// Objects that went into another by a join.
    pub joined: usize,
    /// Walls and fences shortened so that an opening between them is as wide as the norm's.
    pub openings_widened: usize,
    /// Carriageways of the street survey drawn as paved area, heavy traffic (501.11).
    pub carriageways: usize,
    /// Kerb lines of the street survey inside a street area that went.
    pub kerbs: usize,
    /// Objects dropped whole because they kept no gap.
    pub gave_way: usize,
    /// Objects cut where they kept no gap.
    pub cut: usize,
    /// Lines and areas below the norm's minimum size.
    pub too_small: usize,
    /// Open land of parks reduced to its open ground, or dropped where none is left.
    pub open_land_cut: usize,
    /// Street furniture on paved areas.
    pub furniture: usize,
    /// Single trees inside a forest area (405), which shows them.
    pub trees_in_forest: usize,
    /// Objects inside olive green that went or were cut.
    pub inside_olive: usize,
    /// Point symbols moved off ways, buildings, water and other points.
    pub points_moved: usize,
    /// Pairs of roads, railways or paths side by side that became one line.
    pub merged: usize,
    /// Paths and trams that went because they ran in the gap zone of a road (forest map).
    pub dropped_beside_roads: usize,
    /// Lines moved off what they kept no gap to, instead of being cut.
    pub shifted: usize,
    /// Line ends moved back onto the line they touched, or onto the line that replaced it.
    pub junctions_repaired: usize,
    /// Line ends that touched a line before the merge and touch none on the training map (the
    /// junctions are repaired once more after give way and the minimum sizes), in the order of
    /// the objects. Kept for the report only: nothing of them is written to the map.
    pub free_ends: Vec<FreeEnd>,
    /// Conflict length left, mm on paper, by grade, of the pairs of one network that the merge
    /// did not settle (lines of different classes side by side, stretches below the minimum).
    pub overlap_left: f64,
    pub gap_left: f64,
    /// MTBO building pairs whose passage is too narrow to show clearly.
    pub mtbo_building_gaps: usize,
    /// Dashed MTBO way sections left on the map below their symbol's minimum length.
    pub mtbo_short_ways: usize,
    /// Conflict length of the pairs that keep apart left, mm on paper: 0 unless the give-way
    /// step stopped at its last round.
    pub apart_left: f64,
}

impl TrainingReport {
    /// The free ends of ways (roads, paths, railways, stairways) that touched another way: each
    /// is a break of the way network on print.
    pub fn free_way_ends(&self) -> usize {
        self.free_ends.iter().filter(|e| e.between_ways).count()
    }

    /// The other free ends: of a way that touched only barriers, watercourses or earth banks, or
    /// of such a line. Mostly fair on print: the line the end touched was cut or dropped for a
    /// third object.
    pub fn free_other_ends(&self) -> usize {
        self.free_ends.len() - self.free_way_ends()
    }
}

/// A line end that touched another line before the training level merged, shifted and cut, and
/// touches none on the training map.
#[derive(Debug, Clone, PartialEq)]
pub struct FreeEnd {
    /// The line's source and id, as `freemapper:also` names them (`osm/way/1`), when it has an id.
    pub source_id: Option<String>,
    /// The code of the line's symbol on the training map.
    pub symbol: String,
    /// Where the end lies on the training map, mm on paper (x right, y down, as the map
    /// coordinates).
    pub at: (PaperMm, PaperMm),
    /// The source and id of each line it touched when it was recorded, sorted, those with an id.
    pub touched: Vec<String>,
    /// Whether it is the end of a way (road, path, railway, stairway) that touched another way.
    pub between_ways: bool,
}

/// The objects the training level starts from (spec 2026-11-14, Order): the map before the light
/// level (`build/light.rs`) and the candidates the training map draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrainingInput {
    /// The objects of the map before the light level.
    pub map: Vec<MapObject>,
    /// The candidates but the outline of the map area (the first candidate) and the hidden ones
    /// (`freemapper:hidden`). The hidden carriageways of the street survey are among them: only
    /// the training map draws them (`draw_carriageways` takes the tag off).
    pub candidates: Vec<MapObject>,
}

impl TrainingInput {
    /// The input of the training map placed as `map` and `candidates`.
    pub fn of(map: &[MapObject], candidates: &[MapObject]) -> Self {
        let shown = |o: &&MapObject| {
            !o.tags
                .iter()
                .any(|(k, v)| k == HIDDEN_KEY && v != HIDDEN_CARRIAGEWAY)
        };
        Self {
            map: map.to_vec(),
            candidates: candidates.iter().skip(1).filter(shown).cloned().collect(),
        }
    }

    /// The objects of the map, then the candidates.
    pub fn objects(&self) -> impl Iterator<Item = &MapObject> {
        self.map.iter().chain(&self.candidates)
    }
}

/// The objects of the training map from the objects of the map and the visible candidates.
/// `tree_cover` is the share of ground under trees per cell (`data/tree-cover.tif`), when there
/// is one.
pub fn train(
    objects: Vec<MapObject>,
    tree_cover: Option<&Raster<f32>>,
    kind: MapKind,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> (Vec<MapObject>, TrainingReport) {
    let classes = Classes::of(symbol_set);
    let mut objects = objects;
    if symbol_set.is_mtbo() {
        let uncertain = symbol_set.id_for_code(crate::build::mtbo::UNCERTAIN_PATH);
        objects.retain(|object| Some(object.symbol_id) != uncertain);
    }
    let mut report = TrainingReport {
        joined: join(&mut objects, &classes, georef, None).0,
        ..TrainingReport::default()
    };
    report.openings_widened = widen_openings(&mut objects, georef, symbol_set);
    let carriageways = draw_carriageways(&mut objects, kind, georef, symbol_set);
    report.carriageways = carriageways.drawn;
    report.kerbs = carriageways.kerbs;
    report.furniture = drop_furniture(&mut objects, symbol_set);
    report.trees_in_forest = drop_trees_in_forest(&mut objects, symbol_set);
    if let Some(tree_cover) = tree_cover {
        report.open_land_cut = open_ground(&mut objects, tree_cover, georef, symbol_set);
    }
    report.inside_olive = clear_olive(&mut objects, &classes, georef, symbol_set);
    let mut junctions = Junctions::record(&mut objects, &classes, georef);
    let merged = merge(&mut objects, &classes, kind, georef, symbol_set);
    junctions.attach(&merged.attached, &objects);
    let reach = MAX_SHIFT_MM.0 + gap_for(symbol_set, kind, georef.scale_denominator).0;
    // What is still free here is counted by the last repair below, which sees these ends again.
    (report.junctions_repaired, _) =
        junctions.repair(&mut objects, &merged.replaced_by, reach, georef);
    junctions::set_aside(&mut objects);
    report.merged = merged.merged;
    report.dropped_beside_roads = merged.dropped_beside_roads;
    report.cut += merged.cut;
    // A line that goes into another by a join names the key of the one it went into.
    let (joined, absorbed) = join(&mut objects, &classes, georef, Some(junctions::ASIDE_TAG));
    report.joined += joined;
    junctions.absorb(&absorbed);
    // The ends recorded before the merge are followed through every step that moves lines (by
    // their position, the join moves none), so that the last repair finds each by its key.
    let touch = junctions::touch_mm(georef);
    let within = reach + TOLERANCE_MM.0;
    junctions.follow(&objects, junctions::ASIDE_TAG, touch);
    let mut shifted = Junctions::record(&mut objects, &classes, georef);
    report.shifted = shift_lines(&mut objects, kind, georef, symbol_set);
    junctions.follow(&objects, junctions::ASIDE_TAG, within);
    // Its free ends are among those the last repair counts.
    let (repaired, _) = shifted.repair(&mut objects, &BTreeMap::new(), reach, georef);
    report.junctions_repaired += repaired;
    junctions.follow(&objects, junctions::ASIDE_TAG, within);
    report.points_moved = move_points(&mut objects, &classes, kind, georef, symbol_set);
    seating_to_walls(&mut objects, georef, symbol_set);
    // The move can put a tree back into the rim of a forest it stood just outside of.
    report.trees_in_forest += drop_trees_in_forest(&mut objects, symbol_set);
    let (gave_way, cut, mut cut_for) = give_way(&mut objects, &classes, kind, georef, symbol_set);
    report.gave_way = gave_way;
    report.cut += cut;
    // Give way cuts ends back by up to the gap: the last repair finds them where they lie now.
    junctions.follow(&objects, junctions::ASIDE_TAG, within);
    let linked = junctions.links(&objects, junctions::ASIDE_TAG, reach);
    report.too_small = drop_too_small(&mut objects, &classes, kind, georef, symbol_set, &linked);
    let (joined, absorbed) = join_ways(&mut objects, &classes, georef, junctions::ASIDE_TAG);
    report.joined += joined;
    junctions.absorb(&absorbed);
    // On real maps (Bautzen, Regensburg) a wall and a way keep too little gap only after the ways
    // were joined; give way looks once more at what is left.
    let (gave_way, cut, cut_again) = give_way(&mut objects, &classes, kind, georef, symbol_set);
    report.gave_way += gave_way;
    report.cut += cut;
    for (key, winners) in cut_again {
        cut_for.entry(key).or_default().extend(winners);
    }
    junctions.follow(&objects, junctions::ASIDE_TAG, within);
    // Once more over the ends recorded before the merge, after give way and the minimum sizes
    // have cut or dropped lines they touched: an end in reach of what is left of its line is
    // drawn onto it, and what stays free is counted.
    junctions::bring_back(&mut objects);
    let after = junctions::After {
        replaced_by: &merged.replaced_by,
        cut_for: &cut_for,
        rider_reach: &merged.rider_reach,
    };
    let (repaired, free) =
        junctions.repair_after_cuts(&mut objects, &after, reach, georef, kind, symbol_set);
    report.junctions_repaired += repaired;
    report.free_ends = free;
    (report.overlap_left, report.gap_left, report.apart_left) =
        left(&objects, kind, georef, symbol_set);
    if symbol_set.is_mtbo() {
        let scale = SymbolScale::drawn_with(symbol_set, georef.scale_denominator);
        report.mtbo_short_ways =
            mtbo_short_dashed_sections(&objects, symbol_set, junctions::touch_mm(georef));
        let refs: Vec<_> = objects.iter().collect();
        let buildings = Footprints::of_only(&refs, symbol_set, &[Class::Building]);
        report.mtbo_building_gaps =
            crate::build::conflicts::mtbo_building_gaps(&buildings, SymbolMm(1.0).on_paper(scale));
    }
    junctions::forget(&mut objects);
    debug_assert!(
        objects.iter().all(|o| o
            .tags
            .iter()
            .all(|(k, _)| k != junctions::JUNCTION_TAG && k != junctions::ASIDE_TAG)),
        "the junction keys never reach the map"
    );
    (objects, report)
}

/// The narrowest passage between two uncrossable features (ISSprOM 2019-2, minimum gaps).
const PASSAGE_MM: SymbolMm = SymbolMm(0.4);

/// A corner of café seating (714) closer than [`PASSAGE_MM`] to the outline of a building moves
/// onto it: nobody passes between a terrace and its house, so no gap may suggest it (ADR 0294).
// shortcut: corners only; a building corner beside the middle of a long side keeps its gap.
fn seating_to_walls(objects: &mut [MapObject], georef: &Georeferencing, symbol_set: &SymbolSet) {
    let Some(seating) = symbol_set.id_for_code(codes::TEMPORARY_CLOSED) else {
        return;
    };
    let reach = PASSAGE_MM
        .on_paper(SymbolScale::drawn_with(
            symbol_set,
            georef.scale_denominator,
        ))
        .map_units();
    let xy = |c: &crate::omap::MapCoord| (f64::from(c.x), f64::from(c.y));
    let walls: Vec<[(f64, f64); 2]> = objects
        .iter()
        .filter(|o| {
            symbol_set
                .code_for_id(o.symbol_id)
                .is_some_and(|code| code.split('.').next() == Some(codes::BUILDING))
        })
        .flat_map(|o| o.coords.windows(2).map(|w| [xy(&w[0]), xy(&w[1])]))
        .collect();
    for object in objects.iter_mut().filter(|o| o.symbol_id == seating) {
        for c in &mut object.coords {
            let p = xy(c);
            let nearest = walls
                .iter()
                .map(|&[a, b]| {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let along = (p.0 - a.0) * dx + (p.1 - a.1) * dy;
                    let t = (along / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
                    let on = (a.0 + t * dx, a.1 + t * dy);
                    (distance_by_sqrt(p, on), on)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((distance, on)) = nearest
                && distance < reach
            {
                (c.x, c.y) = (on.0.round() as i32, on.1.round() as i32);
            }
        }
    }
}

/// Step 1: the lines of the networks (stairways among them), of the water and of the landforms
/// that meet end to end are joined, until no join is left (one call joins one pair at a junction
/// of four ends). Returns how many objects went and, with `key` the name of a tag, the values of
/// that tag of each line that went and of the line it went into ([`join_lines_keyed`]).
fn join(
    objects: &mut Vec<MapObject>,
    classes: &Classes,
    georef: &Georeferencing,
    key: Option<&str>,
) -> (usize, Vec<(String, String)>) {
    let (ids, sided) = join_ids(classes);
    let mut joined = 0;
    let mut absorbed = Vec::new();
    loop {
        let (n, went) = join_lines_keyed(objects, &ids, &sided, georef, key);
        if n == 0 {
            return (joined, absorbed);
        }
        joined += n;
        absorbed.extend(went);
    }
}

/// The symbols whose lines [`join`] joins (the ways, stairways among them, the watercourses, the
/// earth banks, the barriers and the contours), and those of them never reversed: the lines with
/// a side (earth banks, cliffs, barriers).
pub(crate) fn join_ids(classes: &Classes) -> (Vec<u32>, Vec<u32>) {
    use Class::*;
    let ids_of = |of: &[Class]| -> Vec<u32> { of.iter().flat_map(|&c| classes.ids(c)).collect() };
    let ids = ids_of(&[
        Road,
        Path,
        Railway,
        Stairway,
        Watercourse,
        EarthBank,
        Barrier,
        Contour,
    ]);
    let sided = ids_of(&[EarthBank, Cliff, Barrier]);
    (ids, sided)
}

/// Step 2: a point of symbol 531 whose centre lies on a paved area goes; in a park it stays.
/// Returns how many went.
fn drop_furniture(objects: &mut Vec<MapObject>, symbol_set: &SymbolSet) -> usize {
    let Some(furniture) = symbol_set.id_for_code(FURNITURE_CODE) else {
        return 0;
    };
    let paved_ids: BTreeSet<u32> = PAVED_AREA_CODES
        .iter()
        .filter_map(|c| symbol_set.id_for_code(c))
        .collect();
    let paved: Vec<(Rect<f64>, Polygon<f64>)> = objects
        .iter()
        .filter(|o| paved_ids.contains(&o.symbol_id))
        .filter_map(object_polygon)
        .filter_map(|p| Some((p.bounding_rect()?, p)))
        .collect();
    let before = objects.len();
    objects.retain(|o| {
        let is_furniture = o.symbol_id == furniture && o.is_point();
        let Some(centre) = o.coords.first().filter(|_| is_furniture) else {
            return true;
        };
        let (x, y) = xy(centre);
        let centre = Point::new(x, y);
        !paved
            .iter()
            .any(|(frame, area)| frame.intersects(&centre) && area.intersects(&centre))
    });
    before - objects.len()
}

/// Step 2b: a tree point (417, 418) whose centre lies in a forest area (405) goes: the white forest
/// is the trees, and single ones in it read as open ground. A tree on open land stays. Returns how
/// many went.
fn drop_trees_in_forest(objects: &mut Vec<MapObject>, symbol_set: &SymbolSet) -> usize {
    let Some(forest) = symbol_set.id_for_code(FOREST_CODE) else {
        return 0;
    };
    let trees: BTreeSet<u32> = TREE_CODES
        .iter()
        .filter_map(|c| symbol_set.id_for_code(c))
        .collect();
    let areas: Vec<(Rect<f64>, Polygon<f64>)> = objects
        .iter()
        // The wood the photo model sees is a guess: no surveyed tree gives way to it.
        .filter(|o| o.symbol_id == forest && !is_photo_area(o))
        .filter_map(object_polygon)
        .filter_map(|p| Some((p.bounding_rect()?, p)))
        .collect();
    let before = objects.len();
    objects.retain(|o| {
        let is_tree = trees.contains(&o.symbol_id) && o.is_point();
        let Some(centre) = o.coords.first().filter(|_| is_tree) else {
            return true;
        };
        let (x, y) = xy(centre);
        let centre = Point::new(x, y);
        !areas
            .iter()
            .any(|(frame, area)| frame.intersects(&centre) && area.intersects(&centre))
    });
    before - objects.len()
}

/// Whether `object` is an area of the photo model (`build/photo_cover.rs`).
fn is_photo_area(object: &MapObject) -> bool {
    object.tags.iter().any(|(k, v)| {
        k == freemapper_contract::tags::SOURCE_KEY && v == crate::build::photo_cover::PHOTO_SOURCE
    })
}

/// Whether `object` is the open land of a park: from the land use of recreation grounds, or an
/// OSM park.
fn is_park(object: &MapObject) -> bool {
    object.tags.iter().any(|(k, v)| {
        (k == tags::NUTZART_KEY && v.starts_with(PARK_NUTZART))
            || (k == tags::OSM_KEY && OSM_PARKS.iter().any(|park| tag_holds(v, park)))
    })
}

/// Step 3: open land (401) of a park ([`is_park`]) keeps only its open ground: the cells of
/// `tree_cover` with a share below [`OPEN_BELOW_SHARE`] (and those it does not know), taken to
/// the vegetation's cells ([`open_mask`]), smoothed with [`majority`] and outlined as the
/// vegetation classes are. Pieces below the vegetation's
/// minimum area or with a short side under [`MIN_PIECE_SIDE_MM`] go; the rest keep the tags of
/// the object and get `freemapper:generalized=tree cover`. Where the trees take less than the
/// minimum area from it ([`open_pieces`]) the object stays as it is. Returns how many objects were reduced or dropped.
fn open_ground(
    objects: &mut Vec<MapObject>,
    tree_cover: &Raster<f32>,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> usize {
    let Some(open_land) = symbol_set.id_for_code(OPEN_LAND_CODE) else {
        return 0;
    };
    let scale = SymbolScale::drawn_with(symbol_set, georef.scale_denominator);
    let min_m2 = min_area_m2(scale);
    let min_side_m = MIN_PIECE_SIDE_MM.metres(scale);
    let mut reduced = 0;
    let before = std::mem::take(objects);
    for object in before {
        let pieces = (object.symbol_id == open_land && is_park(&object))
            .then(|| object_polygon(&object))
            .flatten()
            .and_then(|p| open_pieces(&projected(&p, georef), tree_cover, min_m2, min_side_m));
        let Some(pieces) = pieces else {
            objects.push(object);
            continue;
        };
        let mut tags = object.tags.clone();
        match tags.iter_mut().find(|(k, _)| k == GENERALIZED_KEY) {
            Some((_, v)) => {
                v.push_str("; ");
                v.push_str(TREE_COVER);
            }
            None => tags.push((GENERALIZED_KEY.to_string(), TREE_COVER.to_string())),
        }
        let drawn: Result<Vec<MapObject>, _> = pieces
            .iter()
            .map(|piece| area_object(piece, open_land, tags.clone(), georef))
            .collect();
        match drawn {
            Ok(drawn) => {
                objects.extend(drawn);
                reduced += 1;
            }
            Err(_) => objects.push(object),
        }
    }
    reduced
}

/// The open ground of the park `area` (map CRS), pieces below `min_m2` or with a short side
/// under `min_side_m` left out; `None` when the trees take less than `min_m2` from the park
/// shrunk by one cell of [`open_mask`]: the cells along its edge step across it, and the outline
/// of trees beside the park follows the steps.
fn open_pieces(
    area: &Polygon<f64>,
    tree_cover: &Raster<f32>,
    min_m2: f64,
    min_side_m: f64,
) -> Option<Vec<Polygon<f64>>> {
    let frame = area.bounding_rect()?;
    let open = majority(&open_mask(tree_cover, &frame));
    if open.data.iter().all(Option::is_some) {
        return None;
    }
    let ground = outlines(&open, VegetationClass::Open, min_m2);
    let pieces: Vec<Polygon<f64>> = MultiPolygon(vec![area.clone()])
        .intersection(&ground)
        .0
        .into_iter()
        .filter(|p| p.unsigned_area() >= min_m2 && short_side(p) >= min_side_m)
        .collect();
    let core = area.buffer(-open.grid.pixel_size);
    let lost = core
        .difference(&MultiPolygon(pieces.clone()))
        .unsigned_area();
    (lost >= min_m2).then_some(pieces)
}

/// The open ground round `frame` (map CRS) and [`COVER_MARGIN_M`] beyond it, on cells of the
/// vegetation's size ([`CELL_M`], aligned to `tree_cover`), the grid [`majority`] and
/// [`outlines`] are made for: a cell is open ground (`Some(Open)`) when at least half of the
/// cells of `tree_cover` in it are, that is have a share below [`OPEN_BELOW_SHARE`], an unknown
/// share (`NaN`) or lie outside the raster; else `None`.
fn open_mask(tree_cover: &Raster<f32>, frame: &Rect<f64>) -> Raster<Option<VegetationClass>> {
    let grid = tree_cover.grid;
    let k = (CELL_M / grid.pixel_size).round().max(1.0) as i64;
    let size = grid.pixel_size * k as f64;
    let col = |e: f64| ((e - grid.west) / size).floor() as i64;
    let row = |n: f64| ((grid.north - n) / size).floor() as i64;
    let (x0, x1) = (
        col(frame.min().x - COVER_MARGIN_M),
        col(frame.max().x + COVER_MARGIN_M) + 1,
    );
    let (y0, y1) = (
        row(frame.max().y + COVER_MARGIN_M),
        row(frame.min().y - COVER_MARGIN_M) + 1,
    );
    let window = GridSpec {
        west: grid.west + x0 as f64 * size,
        north: grid.north - y0 as f64 * size,
        pixel_size: size,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    };
    let (width, height) = (i64::from(grid.width), i64::from(grid.height));
    let open = |xx: i64, yy: i64| {
        if xx < 0 || yy < 0 || xx >= width || yy >= height {
            return true;
        }
        let share = tree_cover.get(xx as u32, yy as u32);
        share.is_nan() || share < OPEN_BELOW_SHARE
    };
    let mut mask = Raster::filled(window, Some(VegetationClass::Open));
    for y in 0..window.height {
        let fy = (y0 + i64::from(y)) * k;
        for x in 0..window.width {
            let fx = (x0 + i64::from(x)) * k;
            let open_cells = (fy..fy + k)
                .flat_map(|yy| (fx..fx + k).map(move |xx| (xx, yy)))
                .filter(|&(xx, yy)| open(xx, yy))
                .count() as i64;
            if 2 * open_cells < k * k {
                mask.set(x, y, None);
            }
        }
    }
    mask
}

/// Step 8: every object that keeps no gap to another object it must keep apart from gives way,
/// both grades (the training map keeps every gap). Losers go by ascending rank; a line with more
/// than half its length in conflict (the zones of all its winners together, a stretch near two
/// counted once), a point and an area go whole, any other line is cut where it is in conflict.
/// Walls and impassable fences ([`KEPT_BARRIER_CODES`]) are always cut, never dropped whole: a
/// missing barrier changes the route choice. Pieces below the minimum length go in either case.
/// A loser whose winner gives way itself in the round waits for the next round, which measures
/// again. Returns how many objects were dropped and how many cut, and by the junction keys set
/// aside (`junctions::set_aside`) the lines each line gave way to.
fn give_way(
    objects: &mut Vec<MapObject>,
    classes: &Classes,
    kind: MapKind,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> (
    usize,
    usize,
    BTreeMap<junctions::Key, BTreeSet<junctions::Key>>,
) {
    let scale_denominator = georef.scale_denominator;
    let scale = SymbolScale::drawn_with(symbol_set, scale_denominator);
    let gap = gap_for(symbol_set, kind, scale_denominator).0;
    let (mut dropped, mut cut) = (0, 0);
    let mut cut_for: BTreeMap<junctions::Key, BTreeSet<junctions::Key>> = BTreeMap::new();
    // Every round measures the map as it stands. The outlines are drawn once and the verdicts
    // on the pairs kept: a round draws only the pieces of what gave way in the round before
    // and measures only their pairs (GitLab issue 36). The result is the one of drawing and
    // measuring everything in every round.
    let symbols = RenderSymbols::from_set(symbol_set);
    let drawn_classes = Classes::of(symbol_set);
    let refs: Vec<&MapObject> = objects.iter().collect();
    let mut footprints = Footprints::with(&refs, &symbols, &drawn_classes);
    let mut memo = PairMemo::default();
    for _ in 0..MAX_ROUNDS {
        let found: Vec<Conflict> =
            memo.conflicts_where(&footprints, kind, scale_denominator, |r| {
                r == Relation::Apart
            });
        if found.is_empty() {
            break;
        }
        let mut by_loser: BTreeMap<usize, Vec<&Conflict>> = BTreeMap::new();
        for conflict in &found {
            by_loser.entry(conflict.loser).or_default().push(conflict);
        }
        // Ascending rank; of one rank the longer first.
        let mut order: Vec<usize> = by_loser.keys().copied().collect();
        order.sort_by(|&a, &b| {
            rank(footprints.class(a))
                .cmp(&rank(footprints.class(b)))
                .then(footprints.length(b).total_cmp(&footprints.length(a)))
                .then(a.cmp(&b))
        });
        // Winners first: a loser waits while one of its winners gives way itself, since that
        // winner may go and free it. With strict ranks and the shorter giving way some loser
        // has no such winner; should the tolerance of the tie-break make a ring of equals,
        // the first loser in the order is settled, so every round settles one.
        let mut ready: Vec<usize> = order
            .iter()
            .copied()
            .filter(|loser| {
                by_loser[loser]
                    .iter()
                    .all(|c| !by_loser.contains_key(&c.winner))
            })
            .collect();
        if ready.is_empty() {
            ready.extend(order.first());
        }
        let mut replaced: BTreeMap<usize, Vec<MapObject>> = BTreeMap::new();
        for loser in ready {
            let mine = &by_loser[&loser];
            let object = &objects[loser];
            let winners: Vec<usize> = mine.iter().map(|c| c.winner).collect();
            if let Some(key) = junctions::aside_key_of(object) {
                cut_for.entry(key).or_default().extend(
                    winners
                        .iter()
                        .filter_map(|&w| junctions::aside_key_of(&objects[w])),
                );
            }
            let total = footprints.length(loser);
            let mostly = || {
                let in_conflict = match mine.as_slice() {
                    [one] => one.length.0,
                    _ => length_in_zones(&footprints, loser, &winners, kind, scale_denominator),
                };
                in_conflict > total / 2.0 + TOLERANCE_MM.0
            };
            let pieces = if total <= 0.0 || (!is_kept_barrier(object, symbol_set) && mostly()) {
                Vec::new()
            } else {
                let min_m =
                    min_length(object, classes, symbol_set, scale).metres(scale_denominator);
                let pieces = cut_out(
                    object,
                    loser,
                    &winners,
                    &footprints,
                    gap,
                    min_m,
                    georef,
                    symbol_set,
                );
                // A cut that changes nothing would come back every round: the object goes, a
                // barrier too (the measure found a stretch the cut cannot reach).
                if pieces.len() == 1 && pieces[0] == *object {
                    Vec::new()
                } else {
                    let mut names: Vec<&str> = winners
                        .iter()
                        .map(|&w| class_name(footprints.class(w)))
                        .collect();
                    names.sort_unstable();
                    names.dedup();
                    let why = format!("{CUT_GAP_TO}{}", names.join(", "));
                    let mut pieces = pieces;
                    for piece in &mut pieces {
                        add_generalized(piece, &why);
                    }
                    pieces
                }
            };
            if pieces.is_empty() {
                dropped += 1;
            } else {
                cut += 1;
            }
            replaced.insert(loser, pieces);
        }
        // The pieces take the place of their object, so every index behind them shifts.
        let before = std::mem::take(objects);
        let mut next = footprints.pick(&[]);
        let mut places: Vec<Option<usize>> = Vec::with_capacity(before.len());
        for (i, object) in before.into_iter().enumerate() {
            match replaced.remove(&i) {
                Some(pieces) => {
                    places.push(None);
                    for piece in pieces {
                        next.push(&piece, &symbols, &drawn_classes);
                        objects.push(piece);
                    }
                }
                None => {
                    places.push(Some(next.push_from(&footprints, i)));
                    objects.push(object);
                }
            }
        }
        memo.moved(&places);
        footprints = next;
    }
    (dropped, cut, cut_for)
}

/// The beginning of the `freemapper:generalized` value of a piece cut by give way; the classes it
/// keeps the gap to follow.
const CUT_GAP_TO: &str = "cut: gap to ";

/// The name of `class` in the `freemapper:generalized` value of a cut piece.
pub(crate) fn class_name(class: Class) -> &'static str {
    match class {
        Class::Building => "building",
        Class::WaterArea => "water area",
        Class::BankLine => "bank line",
        Class::Railway => "railway",
        Class::Road => "road",
        Class::Path => "path",
        Class::Watercourse => "watercourse",
        Class::Stairway => "stairway",
        Class::Barrier => "barrier",
        Class::Cliff => "cliff",
        Class::EarthBank => "earth bank",
        Class::Contour => "contour",
        Class::Point => "point symbol",
        Class::OtherArea => "area",
        Class::Other => "other",
    }
}

/// Walls (513, passable or not, 515) and impassable fences (518): a runner meets them as they
/// are, so give way only cuts them where they keep no gap and never drops them whole.
const KEPT_BARRIER_CODES: [&str; 3] = [
    codes::FOREST_WALL,
    codes::IMPASSABLE_WALL,
    codes::IMPASSABLE_FENCE,
];

/// Whether `object` is one of [`KEPT_BARRIER_CODES`] (or a variant of it such as 513.2).
fn is_kept_barrier(object: &MapObject, symbol_set: &SymbolSet) -> bool {
    symbol_set
        .code_for_id(object.symbol_id)
        .and_then(|code| code.split('.').next())
        .is_some_and(|base| KEPT_BARRIER_CODES.contains(&base))
}

/// The pieces of the line `object` (index `loser` in `footprints`) outside the footprints of
/// `winners` grown by its half width and `gap` (mm on paper), except near the places where the
/// centre lines cross: there the drawing joins them, as the measure counts it. Pieces shorter than
/// `min_m` ground metres go.
#[allow(clippy::too_many_arguments)]
fn cut_out(
    object: &MapObject,
    loser: usize,
    winners: &[usize],
    footprints: &Footprints,
    gap: f64,
    min_m: f64,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> Vec<MapObject> {
    let Some(code) = symbol_set.code_for_id(object.symbol_id) else {
        return Vec::new();
    };
    // Beyond the measure's zone by the tolerance, so that the cut ends are clear of it.
    let grow = footprints.half_width(loser) + gap + TOLERANCE_MM.0;
    let ways: Vec<Polygon<f64>> = conflict_zones(loser, winners, footprints, grow, gap)
        .iter()
        .map(|p| projected(&in_map_units(p), georef))
        .collect();
    let mut pieces = vec![object.clone()];
    cut_lines_at_ways(&mut pieces, &[code], &ways, min_m, georef, symbol_set);
    pieces
}

/// The zones of the line `loser` of `footprints` round the footprints of `winners`, mm on paper:
/// each winner's footprint near the loser grown by `grow`, without the discs round the places
/// where the centre lines cross (the loser's and the winner's half width and `gap`): there the
/// drawing joins them, as the measure counts it.
pub(crate) fn conflict_zones(
    loser: usize,
    winners: &[usize],
    footprints: &Footprints,
    grow: f64,
    gap: f64,
) -> Vec<Polygon<f64>> {
    let centre = footprints.centre(loser);
    let Some(frame) = centre.bounding_rect() else {
        return Vec::new();
    };
    let margin = grow + 1.0;
    let around = Rect::new(
        Coord {
            x: frame.min().x - margin,
            y: frame.min().y - margin,
        },
        Coord {
            x: frame.max().x + margin,
            y: frame.max().y + margin,
        },
    )
    .to_polygon();
    let mut ways: Vec<Polygon<f64>> = Vec::new();
    for &winner in winners {
        let other = footprints.footprint(winner).intersection(&around);
        if other.0.is_empty() {
            continue;
        }
        let mut zone = other.buffer(grow);
        let radius = footprints.half_width(loser) + footprints.half_width(winner) + gap;
        for crossing in meeting_points(centre, footprints.centre(winner)) {
            zone = zone.difference(&Point(crossing).buffer(radius));
        }
        ways.extend(zone.0);
    }
    ways
}

/// The minimum length of the line `object` on paper: the norm's for stairs, the one the symbol
/// set gives, else [`MIN_LINE_MM`].
pub(crate) fn min_length(
    object: &MapObject,
    classes: &Classes,
    symbol_set: &SymbolSet,
    scale: SymbolScale,
) -> PaperMm {
    if classes.class(object.symbol_id) == Class::Stairway {
        return STAIR_MIN_MM.on_paper(scale);
    }
    symbol_set
        .minimum_length(object.symbol_id)
        .unwrap_or(MIN_LINE_MM)
}

/// Check the final geometry against the already enlarged minimum of each dashed riding symbol.
/// The junction repair can leave short pieces. A piece that joins other lines at both ends (within
/// `touch` mm) is a link of the network: the renderer draws it solid, its riding class stays true
/// and nothing is left to check, so it is not counted. A piece with a free end is.
fn mtbo_short_dashed_sections(objects: &[MapObject], symbol_set: &SymbolSet, touch: f64) -> usize {
    let minima: BTreeMap<_, _> = [
        codes::WIDE_TRACK_MEDIUM,
        codes::NARROW_PATH_MEDIUM,
        codes::WIDE_TRACK_SLOW,
        codes::NARROW_PATH_SLOW,
        codes::WIDE_TRACK_VERY_SLOW,
        codes::NARROW_PATH_VERY_SLOW,
    ]
    .into_iter()
    .filter_map(|code| {
        let id = symbol_set.id_for_code(code)?;
        Some((id, symbol_set.minimum_length(id)?))
    })
    .collect();
    let lines: Vec<Vec<Vec<(f64, f64)>>> = objects
        .iter()
        .map(|object| match object.kind {
            MapObjectKind::Path => parts(&object.coords)
                .into_iter()
                .filter(|part| part.points.len() >= 2)
                .map(|part| part.points)
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    let joins = |own: usize, end: (f64, f64)| {
        lines.iter().enumerate().any(|(i, other)| {
            i != own
                && other.iter().any(|points| {
                    points
                        .windows(2)
                        .any(|w| distance_to_segment_by_sqrt(end, w[0], w[1]) <= touch)
                })
        })
    };
    objects
        .iter()
        .enumerate()
        .filter_map(|(i, object)| minima.get(&object.symbol_id).map(|min| (i, object, min)))
        .map(|(i, object, min)| {
            parts(&object.coords)
                .iter()
                .filter(|part| length(&part.points) < min.0 - TOLERANCE_MM.0)
                .filter(|part| match (part.points.first(), part.points.last()) {
                    (Some(&first), Some(&last)) => !(joins(i, first) && joins(i, last)),
                    _ => true,
                })
                .count()
        })
        .sum()
}

/// The minimum areas (ground m²) of the area symbols of [`MIN_AREA_CODES`] by symbol id: the
/// values the build uses where it has them (402 and 405 as the point generalization, the green
/// shades as the vegetation areas), else the norm's of the map kind.
fn min_areas(kind: MapKind, symbol_set: &SymbolSet, scale: SymbolScale) -> BTreeMap<u32, f64> {
    let open_land = if kind == MapKind::Forest {
        OPEN_LAND_MIN_FOREST
    } else {
        OPEN_LAND_MIN_SPRINT
    };
    let mut areas = BTreeMap::new();
    for code in MIN_AREA_CODES {
        let min = match code {
            codes::OPEN_LAND => open_land.square_metres(scale),
            codes::OPEN_LAND_SCATTERED_TREES => SCATTERED_TREES.min_area_mm2.square_metres(scale),
            codes::ROUGH_OPEN_LAND => ROUGH_OPEN_LAND_MIN.square_metres(scale),
            codes::FOREST => FOREST.min_area_mm2.square_metres(scale),
            codes::TEMPORARY_CLOSED => SymbolMm2(0.25).square_metres(scale),
            _ => min_area_m2(scale),
        };
        if let Some(id) = symbol_set.id_for_code(code) {
            areas.entry(id).or_insert(min);
        }
    }
    if symbol_set.is_mtbo() {
        for (code, _, minimum) in MTBO_AREA_MINIMA {
            if let Some(id) = symbol_set.id_for_code(code) {
                areas.insert(id, SymbolMm2(minimum).square_metres(scale));
            }
        }
    }
    areas
}

/// The classes that count as one for [`drop_too_small`]: the ways of the network.
fn continues_class(class: Class) -> Class {
    match class {
        Class::Road | Class::Railway | Class::Stairway => Class::Path,
        other => other,
    }
}

/// The `freemapper:generalized` value of a stair below its minimum drawn as the way it lies in.
const STAIR_AS_PATH: &str = "stair below the minimum drawn as path";

/// Step 9: a line shorter than its minimum length goes unless an end continues (within
/// [`TOUCH_M`]) on another line that stays: of the network (roads, paths, railways and
/// stairways count as one) for a way, of its own class for any other line. A short line that
/// continues on a short line stays only when that one stays, so a chain of short pieces holds
/// when one of its ends meets a line long enough, and two short pieces do not keep each other.
/// A stairway below its minimum stays only when both ends continue on a road or path that
/// stays, or one of them does and the other lies on a paved area (501); it is then drawn with the symbol of the longest of them, its geometry and tags kept
/// and `freemapper:generalized` added, unless a barrier runs along it ([`barrier_along`]): then
/// it stays a stairway. A short stairway that does not goes, and what continued
/// only on it is judged again without it. An area of [`MIN_AREA_CODES`] below its minimum area
/// goes. Comparisons are tolerant by [`TOLERANCE_MM`]. Returns how many went.
fn drop_too_small(
    objects: &mut Vec<MapObject>,
    classes: &Classes,
    kind: MapKind,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
    linked: &[[Vec<usize>; 2]],
) -> usize {
    let TooSmall { gone, as_path } = too_small(
        objects,
        classes,
        kind,
        georef,
        symbol_set,
        &|_| true,
        linked,
    );
    for (i, symbol_id) in as_path {
        let object = &mut objects[i];
        object.symbol_id = symbol_id;
        add_generalized(object, STAIR_AS_PATH);
    }
    let before = objects.len();
    let mut flags = gone.into_iter();
    objects.retain(|_| !flags.next().unwrap_or(false));
    crate::build::gates::walls_for_short_fences(
        objects,
        symbol_set,
        SymbolScale::new(kind, georef.scale_denominator),
    );
    before - objects.len()
}

/// What [`too_small`] found.
pub(crate) struct TooSmall {
    /// Per object: whether it is below its minimum and goes.
    pub(crate) gone: Vec<bool>,
    /// The short stairways that stay, each with the symbol of the way it is drawn as.
    pub(crate) as_path: Vec<(usize, u32)>,
}

/// The objects of `objects` below the norm's minimum, by the rules of [`drop_too_small`], which
/// applies them; only the objects `considered` can be too small, the others are lines and areas
/// long and large enough. `linked` (empty, or one entry per object) names, by end, the ways a way
/// is linked to by a recorded junction (`Junctions::links`): they count as touching that end. A
/// short closed way linked to ways of at least two keys (`links` names one way per key for a
/// closed way) counts as touching them at both ends.
pub(crate) fn too_small(
    objects: &[MapObject],
    classes: &Classes,
    kind: MapKind,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
    considered: &dyn Fn(&MapObject) -> bool,
    linked: &[[Vec<usize>; 2]],
) -> TooSmall {
    let scale_denominator = georef.scale_denominator;
    let scale = SymbolScale::drawn_with(symbol_set, scale_denominator);
    let areas = min_areas(kind, symbol_set, scale);
    let widths: BTreeMap<u32, PaperMm> = if symbol_set.is_mtbo() {
        MTBO_AREA_MINIMA
            .into_iter()
            .filter_map(|(code, width, _)| {
                let id = symbol_set.id_for_code(code)?;
                Some((id, SymbolMm(width).on_paper(scale)))
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    let is_line = |o: &MapObject| {
        matches!(o.kind, MapObjectKind::Path) && o.coords.len() >= 2 && classes.is_line(o.symbol_id)
    };
    let drawn = |o: &MapObject| -> f64 { parts(&o.coords).iter().map(|p| length(&p.points)).sum() };
    // The pieces of one way (a fence cut at a gate, some of them drawn as walls) count as one
    // line: a piece is short only when the whole line is, so a stretch of a long fence stays on
    // the base map.
    let cut_key =
        |o: &MapObject| -> Option<String> { o.tag(tags::SOURCE_ID_KEY).map(str::to_string) };
    let mut whole: BTreeMap<String, f64> = BTreeMap::new();
    for o in objects.iter().filter(|o| is_line(o)) {
        if let Some(key) = cut_key(o) {
            *whole.entry(key).or_insert(0.0) += drawn(o);
        }
    }
    let length_of = |o: &MapObject| -> f64 {
        cut_key(o)
            .and_then(|key| whole.get(&key).copied())
            .unwrap_or_else(|| drawn(o))
    };
    let short: Vec<bool> = objects
        .iter()
        .map(|o| {
            considered(o)
                && is_line(o)
                && length_of(o) < min_length(o, classes, symbol_set, scale).0 - TOLERANCE_MM.0
        })
        .collect();
    let touch = TOUCH_M * map_units_per_metre(scale_denominator) + TOLERANCE_MM.map_units();
    // The lines each end of each short open line touches.
    let touched: Vec<[Vec<usize>; 2]> = (0..objects.len())
        .map(|i| {
            let object = &objects[i];
            if !short[i] {
                return [Vec::new(), Vec::new()];
            }
            let class = continues_class(classes.class(object.symbol_id));
            let alike = |j: usize| {
                j != i
                    && is_line(&objects[j])
                    && continues_class(classes.class(objects[j].symbol_id)) == class
            };
            let links = |last: bool| -> Vec<usize> {
                linked.get(i).map_or(Vec::new(), |l| {
                    l[usize::from(last)]
                        .iter()
                        .copied()
                        .filter(|&j| alike(j))
                        .collect()
                })
            };
            if object.is_loop() {
                // One way per key: two pieces of one line do not keep a ring.
                let links = links(false);
                return if links.len() >= 2 {
                    [links.clone(), links]
                } else {
                    [Vec::new(), Vec::new()]
                };
            }
            [false, true].map(|last| {
                let end = xy(&object.coords[if last { object.coords.len() - 1 } else { 0 }]);
                let mut near: Vec<usize> = (0..objects.len())
                    .filter(|&j| {
                        alike(j)
                            && objects[j].coords.windows(2).any(|w| {
                                distance_to_segment_by_sqrt(end, xy(&w[0]), xy(&w[1])) <= touch
                            })
                    })
                    .collect();
                near.extend(links(last));
                near.sort_unstable();
                near.dedup();
                near
            })
        })
        .collect();
    let is_stair = |i: usize| classes.class(objects[i].symbol_id) == Class::Stairway;
    let is_way = |j: usize| {
        matches!(
            classes.class(objects[j].symbol_id),
            Class::Road | Class::Path
        )
    };
    // The paved areas (501) that a short stairway may lead to. By the symbol type: 501 is an
    // area or a combined symbol, and 501.x are lines too. The type is looked up once per symbol.
    let paved_symbols: BTreeSet<u32> = objects
        .iter()
        .map(|o| o.symbol_id)
        .collect::<BTreeSet<u32>>()
        .into_iter()
        .filter(|&id| {
            symbol_set
                .code_for_id(id)
                .is_some_and(|code| code == codes::PAVED_AREA_BORDERED || code.starts_with("501."))
                && matches!(symbol_set.symbol_type(id), Some(4 | 16))
        })
        .collect();
    let paved: Vec<Polygon<f64>> = objects
        .iter()
        .filter(|o| paved_symbols.contains(&o.symbol_id))
        .filter_map(object_polygon)
        .collect();
    let on_paved = |end: (f64, f64)| {
        paved.iter().any(|area| {
            area.contains(&Point::new(end.0, end.1))
                || std::iter::once(area.exterior())
                    .chain(area.interiors())
                    .flat_map(|ring| ring.0.windows(2))
                    .any(|w| {
                        distance_to_segment_by_sqrt(end, (w[0].x, w[0].y), (w[1].x, w[1].y))
                            <= touch
                    })
        })
    };
    // The short stairways that go: found round by round, each round on what stays without them.
    let mut gone = vec![false; objects.len()];
    let stays = loop {
        // The short lines that stay: from the lines long enough along the short ones they touch,
        // until none is added.
        let mut stays: Vec<bool> = short.iter().map(|&s| !s).collect();
        loop {
            let mut added = false;
            for i in 0..objects.len() {
                if !stays[i] && !gone[i] && touched[i].iter().flatten().any(|&j| stays[j]) {
                    stays[i] = true;
                    added = true;
                }
            }
            if !added {
                break;
            }
        }
        let mut more = false;
        for i in (0..objects.len()).filter(|&i| short[i] && stays[i] && is_stair(i)) {
            let way = [0, 1].map(|end| touched[i][end].iter().any(|&j| stays[j] && is_way(j)));
            let coords = &objects[i].coords;
            let paved = [0, coords.len() - 1].map(|c| on_paved(xy(&coords[c])));
            let leads = (way[0] || way[1]) && (way[0] || paved[0]) && (way[1] || paved[1]);
            if !leads {
                gone[i] = true;
                more = true;
            }
        }
        if !more {
            break stays;
        }
    };
    // A short stairway that stays takes the symbol of the longest way at its ends (of two as
    // long, the earlier object).
    let as_path: Vec<(usize, u32)> = (0..objects.len())
        .filter(|&i| short[i] && stays[i] && is_stair(i))
        .filter_map(|i| {
            let way = touched[i]
                .iter()
                .flatten()
                .copied()
                .filter(|&j| stays[j] && is_way(j))
                .max_by(|&a, &b| {
                    drawn(&objects[a])
                        .total_cmp(&drawn(&objects[b]))
                        .then(b.cmp(&a))
                })?;
            Some((i, objects[way].symbol_id))
        })
        .filter(|&(i, symbol_id)| {
            !barrier_along(
                objects,
                i,
                symbol_id,
                classes,
                kind,
                scale_denominator,
                symbol_set,
            )
        })
        .collect();
    let tolerance_m = TOLERANCE_MM.metres(scale_denominator);
    let too_small: Vec<bool> = (0..objects.len())
        .map(|i| {
            let object = &objects[i];
            if short[i] {
                return !stays[i];
            }
            if !considered(object) {
                return false;
            }
            let Some(&min_m2) = areas.get(&object.symbol_id) else {
                return false;
            };
            let Some(polygon) = object_polygon(object) else {
                return false;
            };
            let area_m2 = PaperMm2(polygon.unsigned_area() / 1e6).square_metres(scale_denominator);
            // Tolerant on the side of the smallest square.
            let side = (min_m2.sqrt() - tolerance_m).max(0.0);
            area_m2 < side * side
                || widths.get(&object.symbol_id).is_some_and(|width| {
                    let inset = PaperMm((width.0 - TOLERANCE_MM.0) / 2.0).map_units();
                    polygon.buffer(-inset).0.is_empty()
                })
        })
        .collect();
    TooSmall {
        gone: too_small,
        as_path,
    }
}

/// Whether a barrier runs along the stairway `objects[stair]` so close that, drawn with the path
/// symbol `symbol_id`, the stairway would keep no gap to it: a stairway and a barrier may touch
/// (ISSprOM 2019-2, 532), a path and a barrier may not.
fn barrier_along(
    objects: &[MapObject],
    stair: usize,
    symbol_id: u32,
    classes: &Classes,
    kind: MapKind,
    scale_denominator: u32,
    symbol_set: &SymbolSet,
) -> bool {
    let as_path = MapObject {
        symbol_id,
        ..objects[stair].clone()
    };
    let frame = |o: &MapObject| -> Option<Rect<f64>> {
        let xs = o.coords.iter().map(|c| f64::from(c.x));
        let ys = o.coords.iter().map(|c| f64::from(c.y));
        Some(Rect::new(
            Coord {
                x: xs.clone().reduce(f64::min)?,
                y: ys.clone().reduce(f64::min)?,
            },
            Coord {
                x: xs.reduce(f64::max)?,
                y: ys.reduce(f64::max)?,
            },
        ))
    };
    let Some(own) = frame(&as_path) else {
        return false;
    };
    // Far enough for every symbol width and the gap.
    let reach = PaperMm(2.0).map_units();
    let mut near: Vec<&MapObject> = vec![&as_path];
    near.extend(objects.iter().enumerate().filter_map(|(j, o)| {
        let f = frame(o)?;
        let close = f.min().x <= own.max().x + reach
            && f.max().x >= own.min().x - reach
            && f.min().y <= own.max().y + reach
            && f.max().y >= own.min().y - reach;
        (j != stair && close && classes.class(o.symbol_id) == Class::Barrier).then_some(o)
    }));
    if near.len() == 1 {
        return false;
    }
    conflicts(&Footprints::of(&near, symbol_set), kind, scale_denominator)
        .iter()
        .any(|c| {
            (c.loser == 0 || c.winner == 0) && relation(c.classes.0, c.classes.1) == Relation::Apart
        })
}

/// Adds `value` to the `freemapper:generalized` tag of `object`.
pub(crate) fn add_generalized(object: &mut MapObject, value: &str) {
    match object.tags.iter_mut().find(|(k, _)| k == GENERALIZED_KEY) {
        Some((_, v)) => {
            v.push_str("; ");
            v.push_str(value);
        }
        None => object
            .tags
            .push((GENERALIZED_KEY.to_string(), value.to_string())),
    }
}

/// Step 9, last: the ways (roads, paths, stairways) that meet end to end are joined again, so a
/// stairway drawn as path joins the path it lies in. Returns how many objects went and the
/// values of the tag `key` of each line that went and of the line it went into, as [`join`].
fn join_ways(
    objects: &mut Vec<MapObject>,
    classes: &Classes,
    georef: &Georeferencing,
    key: &str,
) -> (usize, Vec<(String, String)>) {
    let ids: Vec<u32> = [Class::Road, Class::Path, Class::Stairway]
        .iter()
        .flat_map(|&c| classes.ids(c))
        .collect();
    let mut joined = 0;
    let mut absorbed = Vec::new();
    loop {
        let (n, went) = join_lines_keyed(objects, &ids, &[], georef, Some(key));
        if n == 0 {
            return (joined, absorbed);
        }
        joined += n;
        absorbed.extend(went);
    }
}

/// Step 10: the conflict length left on `objects`, mm on paper: overlap and gap of the pairs of
/// one network, and of the pairs that keep apart.
fn left(
    objects: &[MapObject],
    kind: MapKind,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> (f64, f64, f64) {
    let refs: Vec<&MapObject> = objects.iter().collect();
    let footprints = Footprints::of(&refs, symbol_set);
    conflicts(&footprints, kind, georef.scale_denominator)
        .iter()
        .fold((0.0, 0.0, 0.0), |(overlap, gap, apart), c| {
            let length = c.length.0;
            match (relation(c.classes.0, c.classes.1), c.grade) {
                (Relation::Apart, _) => (overlap, gap, apart + length),
                (_, Grade::Overlap) => (overlap + length, gap, apart),
                (_, Grade::Gap) => (overlap, gap + length, apart),
            }
        })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::build::conflicts::gap;
    use crate::crs::{Crs, ProjectedPoint};
    use crate::omap::{MapCoord, closed_ring};

    /// The scale of the tests: a forest map at 1:10 000, symbols at 150 %.
    pub(crate) const SCALE: u32 = 10_000;

    pub(crate) fn isom() -> SymbolSet {
        SymbolSet::isom_2017_2(MapKind::Forest.symbol_enlargement(SCALE))
    }

    pub(crate) fn georef_at(scale: u32) -> Georeferencing {
        let centre = Crs::Utm33
            .inverse(ProjectedPoint {
                easting: 392_400.0,
                northing: 5_820_400.0,
            })
            .unwrap();
        Georeferencing::new(centre, scale, "2026-11-08".parse().unwrap()).unwrap()
    }

    #[test]
    fn only_the_source_of_the_photo_model_makes_a_photo_area() {
        let area = |source: &str| MapObject {
            symbol_id: crate::omap::SymbolSet::issprom_2019()
                .id_for_code(codes::FOREST)
                .unwrap(),
            kind: MapObjectKind::Path,
            coords: Vec::new(),
            tags: vec![(
                freemapper_contract::tags::SOURCE_KEY.to_string(),
                source.to_string(),
            )],
        };
        assert!(super::is_photo_area(&area(
            crate::build::photo_cover::PHOTO_SOURCE
        )));
        assert!(!super::is_photo_area(&area("osm")));
    }

    #[test]
    fn cafe_seating_closes_a_gap_to_a_building_that_is_no_passage() {
        let set = MapKind::Sprint.symbol_set_for(crate::map_kind::Sport::Foot, 4000);
        let house = area(&set, codes::BUILDING, (0.0, 0.0), (10.0, 10.0));
        let near = area(&set, codes::TEMPORARY_CLOSED, (10.3, 2.0), (12.0, 4.0));
        let apart = area(&set, codes::TEMPORARY_CLOSED, (10.5, 6.0), (12.0, 8.0));
        let tiny = area(&set, codes::TEMPORARY_CLOSED, (20.0, 0.0), (20.4, 0.4));
        // 0.36 mm²: above the 0.25 mm² of 714, below the minimum of other areas.
        let small = area(&set, codes::TEMPORARY_CLOSED, (30.0, 0.0), (30.6, 0.6));
        let (objects, _) = train(
            vec![house, near, apart, tiny, small],
            None,
            MapKind::Sprint,
            &georef_at(4000),
            &set,
        );
        let mut left: Vec<i32> = of_code(&set, &objects, codes::TEMPORARY_CLOSED)
            .iter()
            .map(|o| o.coords.iter().map(|c| c.x).min().unwrap())
            .collect();
        left.sort_unstable();
        // 0.3 mm is less than the 0.4 mm of a passage: onto the wall. 0.5 mm stays, and an area
        // below 0.25 mm² goes.
        assert_eq!(left, [10_000, 10_500, 30_000]);
    }

    #[test]
    fn cafe_seating_snaps_onto_the_nearest_point_of_a_slanted_wall() {
        let set = MapKind::Sprint.symbol_set_for(crate::map_kind::Sport::Foot, 4000);
        let with = |code: &str, points: &[(f64, f64)]| {
            let mut object = area(&set, code, (0.0, 0.0), (1.0, 1.0));
            let ring: Vec<(i32, i32)> = points
                .iter()
                .map(|&p| {
                    let c = at(p);
                    (c.x, c.y)
                })
                .collect();
            object.coords = closed_ring(&ring);
            object
        };
        // The long wall runs from (1, 1) to (9, 7); the seating corners lie beside it.
        let house = with(codes::BUILDING, &[(1.0, 1.0), (9.0, 7.0), (1.0, 7.0)]);
        let seating = with(
            codes::TEMPORARY_CLOSED,
            &[
                (5.18, 3.76),   // 0.3 mm off the middle of the wall
                (3.3, 2.1),     // 0.5 mm off: a passage
                (8.308, 6.256), // 0.18 mm off the wall near its end
                (9.24, 7.18),   // 0.3 mm past the end at (9, 7)
                (0.6, 7.0),     // exactly 0.4 mm off the corner (1, 7)
            ],
        );
        let mut objects = vec![house, seating];
        seating_to_walls(&mut objects, &georef_at(4000), &set);
        let corners: Vec<(i32, i32)> = objects[1].coords[..5].iter().map(|c| (c.x, c.y)).collect();
        assert_eq!(
            corners,
            [
                (5000, 4000),
                (3300, 2100),
                (8200, 6400),
                (9000, 7000),
                (600, 7000),
            ]
        );
    }

    #[test]
    fn mtbo_training_checks_paths_and_buildings_at_the_enlarged_scale() {
        let kind = MapKind::Forest;
        let set = kind.symbol_set_for(crate::map_kind::Sport::Mtbo, SCALE);
        let objects = vec![
            line(&set, codes::WIDE_TRACK_FAST, &[(0.0, 0.0), (15.0, 0.0)]),
            line(&set, codes::WIDE_TRACK_FAST, &[(0.0, 1.45), (15.0, 1.45)]),
            line(&set, codes::WIDE_TRACK_MEDIUM, &[(0.0, 5.0), (7.0, 5.0)]),
            area(&set, codes::BUILDING, (0.0, 9.0), (2.0, 11.0)),
            area(&set, codes::BUILDING, (3.2, 9.0), (5.2, 11.0)),
            area(&set, codes::BUILDING, (8.0, 9.0), (9.0, 13.0)),
        ];
        let (trained, report) = train(objects, None, kind, &georef_at(SCALE), &set);
        assert_eq!(trained.len(), 4, "{report:?}");
        assert_eq!(report.too_small, 2);
        assert_eq!(report.merged, 0);
        assert!(report.gap_left > 0.0, "{report:?}");
        assert_eq!(report.mtbo_building_gaps, 1);
        assert_eq!(
            report.mtbo_short_ways, 0,
            "the isolated short way was dropped"
        );
    }

    #[test]
    fn mtbo_minimum_areas_follow_the_revision_for_every_listed_symbol() {
        let set = MapKind::Forest.symbol_set_for(crate::map_kind::Sport::Mtbo, 15_000);
        let scale = SymbolScale::drawn_with(&set, 15_000);
        let areas = min_areas(MapKind::Forest, &set, scale);
        for (code, _, minimum) in MTBO_AREA_MINIMA {
            let Some(id) = set.id_for_code(code) else {
                continue;
            };
            let want = SymbolMm2(minimum).square_metres(scale);
            assert!(
                (areas[&id] - want).abs() < 1e-9,
                "{code}: {} instead of {want}",
                areas[&id]
            );
        }
        // Forest 405 needs 2 mm² here, the foot norm's value differs.
        let forest = set.id_for_code(codes::FOREST).unwrap();
        assert!((areas[&forest] - SymbolMm2(2.0).square_metres(scale)).abs() < 1e-9);
    }

    #[test]
    fn mtbo_dashed_minimum_checks_each_section_at_its_printed_size() {
        for (scale, want) in [(15_000, 0), (10_000, 2)] {
            let set = MapKind::Forest.symbol_set_for(crate::map_kind::Sport::Mtbo, scale);
            let mut split = line(&set, codes::WIDE_TRACK_MEDIUM, &[(0.0, 0.0), (8.0, 0.0)]);
            split.coords[1].flags |= crate::omap::coord::FLAG_HOLE;
            split.coords.extend([at((0.0, 5.0)), at((10.0, 5.0))]);
            let objects = [
                split,
                // At the 2 μm tolerance of the 9.75 mm minimum at 1:10000.
                line(
                    &set,
                    codes::NARROW_PATH_MEDIUM,
                    &[(0.0, 10.0), (9.748, 10.0)],
                ),
                line(&set, codes::WIDE_TRACK_SLOW, &[(0.0, 15.0), (5.2, 15.0)]),
                line(
                    &set,
                    codes::WIDE_TRACK_VERY_SLOW,
                    &[(0.0, 20.0), (2.0, 20.0)],
                ),
                line(&set, codes::WIDE_TRACK_FAST, &[(0.0, 25.0), (1.0, 25.0)]),
            ];
            assert_eq!(
                mtbo_short_dashed_sections(&objects, &set, 0.05),
                want,
                "{scale}"
            );
        }
    }

    #[test]
    fn mtbo_short_dashed_section_joining_the_network_at_both_ends_is_no_finding() {
        let set = MapKind::Forest.symbol_set_for(crate::map_kind::Sport::Mtbo, 10_000);
        // 2 mm long, below the minimum of 819.
        let short = |x: f64| line(&set, codes::WIDE_TRACK_SLOW, &[(x, 0.0), (x + 2.0, 0.0)]);
        let wall = |x: f64| line(&set, codes::WIDE_TRACK_FAST, &[(x, -5.0), (x, 5.0)]);
        // Both ends on a line: a link, not counted.
        assert_eq!(
            mtbo_short_dashed_sections(&[short(0.0), wall(0.0), wall(2.0)], &set, 0.5),
            0
        );
        // One end free: counted.
        assert_eq!(
            mtbo_short_dashed_sections(&[short(0.0), wall(0.0)], &set, 0.5),
            1
        );
        // The line itself is no neighbour.
        assert_eq!(mtbo_short_dashed_sections(&[short(0.0)], &set, 0.5), 1);
        // An end exactly `touch` away joins, one a hair farther does not.
        assert_eq!(
            mtbo_short_dashed_sections(&[short(0.0), wall(-0.5), wall(2.5)], &set, 0.5),
            0
        );
        assert_eq!(
            mtbo_short_dashed_sections(&[short(0.0), wall(-0.5), wall(2.501)], &set, 0.5),
            1
        );
        assert_eq!(
            mtbo_short_dashed_sections(&[short(0.0), wall(-0.501), wall(2.0)], &set, 0.5),
            1
        );
    }

    fn at((x, y): (f64, f64)) -> MapCoord {
        MapCoord::new((x * 1000.0).round() as i32, (y * 1000.0).round() as i32)
    }

    /// A line `code` through `points` (paper mm, y down).
    pub(crate) fn line(set: &SymbolSet, code: &str, points: &[(f64, f64)]) -> MapObject {
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Path,
            coords: points.iter().map(|&p| at(p)).collect(),
            tags: Vec::new(),
        }
    }

    /// An area `code`: the rectangle from `min` to `max` (paper mm).
    pub(crate) fn area(set: &SymbolSet, code: &str, min: (f64, f64), max: (f64, f64)) -> MapObject {
        let ring: Vec<(i32, i32)> = [
            (min.0, min.1),
            (max.0, min.1),
            (max.0, max.1),
            (min.0, max.1),
        ]
        .iter()
        .map(|&p| {
            let c = at(p);
            (c.x, c.y)
        })
        .collect();
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Path,
            coords: closed_ring(&ring),
            tags: Vec::new(),
        }
    }

    pub(crate) fn point(set: &SymbolSet, code: &str, p: (f64, f64)) -> MapObject {
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Point { rotation_rad: 0.0 },
            coords: vec![at(p)],
            tags: Vec::new(),
        }
    }

    #[test]
    fn the_chevrons_of_a_one_way_way_stay_on_it_in_the_training_map() {
        let set = MapKind::Forest.symbol_set_for(crate::map_kind::Sport::Mtbo, 10_000);
        let chevron = |x: f64, rotation_rad: f64| {
            let mut o = point(&set, codes::ONE_WAY, (x, 0.0));
            o.kind = MapObjectKind::Point { rotation_rad };
            o
        };
        let objects = vec![
            line(&set, codes::WIDE_TRACK_MEDIUM, &[(0.0, 0.0), (40.0, 0.0)]),
            chevron(5.0, 0.0),
            chevron(35.0, 0.0),
        ];
        let (out, _) = train(objects, None, MapKind::Forest, &georef_at(10_000), &set);
        let id = set.id_for_code(codes::ONE_WAY).unwrap();
        let mut kept: Vec<_> = out.iter().filter(|o| o.symbol_id == id).collect();
        kept.sort_by_key(|o| o.coords[0].x);
        assert_eq!(kept.len(), 2, "both chevrons stay");
        assert_eq!(kept[0].coords[0], at((5.0, 0.0)), "and are not moved");
        assert_eq!(kept[1].coords[0], at((35.0, 0.0)));
    }

    #[test]
    fn the_training_input_is_the_filter_the_export_had() {
        use crate::build::cliffs::{GENERALIZED, ROCK};
        let set = isom();
        let hidden = |code: &str, value: &str| {
            let mut o = line(&set, code, &[(0.0, 0.0), (5.0, 0.0)]);
            o.tags.push((HIDDEN_KEY.to_string(), value.to_string()));
            o
        };
        let map = vec![line(&set, codes::FOOTPATH, &[(0.0, 0.0), (9.0, 0.0)])];
        let candidates = vec![
            area(&set, codes::NO_ENTRY_AREA, (0.0, 0.0), (1.0, 1.0)),
            line(&set, codes::EARTH_BANK, &[(0.0, 1.0), (5.0, 1.0)]),
            hidden(codes::IMPASSABLE_CLIFF, GENERALIZED),
            hidden(codes::SMALL_FOOTPATH, HIDDEN_CARRIAGEWAY),
            hidden(codes::FOOTPATH, codes::NO_ENTRY_AREA),
            hidden(codes::EARTH_BANK, ROCK),
        ];
        // The filter of `training_candidates` in `project/export.rs` before ADR 0157.
        let old: Vec<MapObject> = map
            .iter()
            .chain(candidates.iter().skip(1).filter(|o| {
                !o.tags
                    .iter()
                    .any(|(k, v)| k == HIDDEN_KEY && Some(v.as_str()) != Some(HIDDEN_CARRIAGEWAY))
            }))
            .cloned()
            .collect();
        let input = TrainingInput::of(&map, &candidates);
        assert_eq!(input.objects().cloned().collect::<Vec<_>>(), old);
        assert_eq!(input.map, map);
        assert_eq!(
            input.candidates,
            [candidates[1].clone(), candidates[3].clone()]
        );
    }

    fn run(set: &SymbolSet, objects: Vec<MapObject>) -> (Vec<MapObject>, TrainingReport) {
        train(objects, None, MapKind::Forest, &georef_at(SCALE), set)
    }

    pub(crate) fn of_code<'a>(
        set: &SymbolSet,
        objects: &'a [MapObject],
        code: &str,
    ) -> Vec<&'a MapObject> {
        let id = set.id_for_code(code).unwrap();
        objects.iter().filter(|o| o.symbol_id == id).collect()
    }

    /// Length of a line, mm on paper.
    pub(crate) fn length_mm(object: &MapObject) -> f64 {
        parts(&object.coords)
            .iter()
            .map(|p| length(&p.points))
            .sum()
    }

    pub(crate) fn half_width(set: &SymbolSet, code: &str) -> f64 {
        let object = line(set, code, &[(0.0, 0.0), (10.0, 0.0)]);
        Footprints::of(&[&object], set).half_width(0)
    }

    fn apart_left(set: &SymbolSet, objects: &[MapObject]) -> Vec<Conflict> {
        let refs: Vec<&MapObject> = objects.iter().collect();
        conflicts(&Footprints::of(&refs, set), MapKind::Forest, SCALE)
            .into_iter()
            .filter(|c| relation(c.classes.0, c.classes.1) == Relation::Apart)
            .collect()
    }

    #[test]
    fn an_earth_bank_on_a_stream_goes() {
        // On the stream's centre: 0.585 mm to move off it, more than the 0.5 mm a shift may.
        let set = isom();
        let stream = line(
            &set,
            codes::CROSSABLE_WATERCOURSE,
            &[(0.0, 0.0), (20.0, 0.0)],
        );
        let objects = vec![
            stream.clone(),
            line(&set, codes::EARTH_BANK, &[(0.0, 0.0), (20.0, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![stream]);
        assert_eq!(report.gave_way, 1, "{report:?}");
        assert_eq!((report.overlap_left, report.gap_left), (0.0, 0.0));
    }

    #[test]
    fn an_earth_bank_inside_the_gap_of_a_ditch_without_room_goes() {
        // A second ditch just beyond its gap on the other side: moved off the first, the bank
        // would come too close to the second, so it goes.
        let set = isom();
        let apart =
            half_width(&set, codes::MINOR_WATERCOURSE) + half_width(&set, codes::EARTH_BANK);
        let y = apart + 0.1;
        let beyond = y + apart + gap(MapKind::Forest, SCALE).0 + 0.01;
        let ditch = line(&set, codes::MINOR_WATERCOURSE, &[(0.0, 0.0), (20.0, 0.0)]);
        let other = line(
            &set,
            codes::MINOR_WATERCOURSE,
            &[(0.0, beyond), (20.0, beyond)],
        );
        let objects = vec![
            ditch.clone(),
            line(&set, codes::EARTH_BANK, &[(0.0, y), (20.0, y)]),
            other.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![ditch, other]);
        assert_eq!(report.shifted, 0, "{report:?}");
        assert_eq!(report.gave_way, 1, "{report:?}");
    }

    #[test]
    fn an_earth_bank_that_crosses_a_path_stays_whole() {
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(0.0, 10.0), (20.0, 10.0)]);
        let right = vec![
            path.clone(),
            line(&set, codes::EARTH_BANK, &[(10.0, 2.0), (10.0, 18.0)]),
        ];
        assert_eq!(run(&set, right.clone()).0, right);
        let (sin, cos) = 30f64.to_radians().sin_cos();
        let slant = vec![
            path,
            line(
                &set,
                codes::EARTH_BANK,
                &[
                    (10.0 - 8.0 * cos, 10.0 - 8.0 * sin),
                    (10.0 + 8.0 * cos, 10.0 + 8.0 * sin),
                ],
            ),
        ];
        assert_eq!(run(&set, slant.clone()).0, slant);
    }

    #[test]
    fn an_earth_bank_that_runs_into_a_path_is_cut() {
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(14.0, 0.0), (40.0, 0.0)]);
        let objects = vec![
            path.clone(),
            line(&set, codes::EARTH_BANK, &[(0.0, 0.0), (20.0, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        let banks = of_code(&set, &out, codes::EARTH_BANK);
        assert_eq!(banks.len(), 1, "{out:?}");
        assert!((length_mm(banks[0]) - 14.0).abs() < 1.0, "{out:?}");
        assert_eq!(report.cut, 1, "{report:?}");
        assert_eq!(report.gave_way, 0, "{report:?}");
        assert_eq!(of_code(&set, &out, codes::FOOTPATH), vec![&path]);
    }

    #[test]
    fn a_fence_on_a_path_goes_where_it_lies_on_it() {
        let set = isom();
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(12.0, 0.0), (40.0, 0.0)]),
            line(&set, codes::IMPASSABLE_FENCE, &[(0.0, 0.0), (20.0, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        let fences = of_code(&set, &out, codes::IMPASSABLE_FENCE);
        assert_eq!(fences.len(), 1, "{out:?}");
        assert!((length_mm(fences[0]) - 12.0).abs() < 1.0, "{out:?}");
        assert_eq!(report.cut, 1, "{report:?}");
        assert!(
            fences[0]
                .tags
                .contains(&(GENERALIZED_KEY.into(), "cut: gap to path".into())),
            "{:?}",
            fences[0].tags
        );
    }

    #[test]
    fn a_fence_between_a_path_and_a_ditch_is_cut_not_dropped() {
        // The path runs along the first 40 % of the fence, the ditch along the last 40 %, both
        // on it, too close to move it off: more than half of it is in conflict, but a barrier
        // is only cut where it is.
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(-10.0, 0.0), (16.0, 0.0)]);
        let ditch = line(&set, codes::MINOR_WATERCOURSE, &[(24.0, 0.0), (50.0, 0.0)]);
        let objects = vec![
            path.clone(),
            ditch.clone(),
            line(&set, codes::IMPASSABLE_FENCE, &[(0.0, 0.0), (40.0, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        let fences = of_code(&set, &out, codes::IMPASSABLE_FENCE);
        assert_eq!(fences.len(), 1, "{out:?}");
        let kept = length_mm(fences[0]);
        assert!((6.0..8.0).contains(&kept), "{kept}");
        assert_eq!((report.cut, report.gave_way), (1, 0), "{report:?}");
        assert_eq!(apart_left(&set, &out), Vec::new(), "{out:?}");
        assert_eq!(of_code(&set, &out, codes::FOOTPATH), vec![&path]);
        assert_eq!(of_code(&set, &out, codes::MINOR_WATERCOURSE), vec![&ditch]);
    }

    #[test]
    fn an_impassable_wall_mostly_on_a_path_keeps_its_free_part() {
        // The path runs on 70 % of it, too close to move it off; the impassable wall and fence
        // and the passable wall keep the 6 mm beyond.
        let set = isom();
        for code in [
            codes::IMPASSABLE_WALL,
            codes::IMPASSABLE_FENCE,
            codes::FOREST_WALL,
        ] {
            let objects = vec![
                line(&set, codes::FOOTPATH, &[(-10.0, 0.0), (14.0, 0.0)]),
                line(&set, code, &[(0.0, 0.0), (20.0, 0.0)]),
            ];
            let (out, report) = run(&set, objects);
            let walls = of_code(&set, &out, code);
            assert_eq!(walls.len(), 1, "{code}: {out:?}");
            let kept = length_mm(walls[0]);
            assert!((4.5..6.0).contains(&kept), "{code}: {kept}");
            assert_eq!((report.cut, report.gave_way), (1, 0), "{code}: {report:?}");
        }
    }

    #[test]
    fn an_earth_bank_between_two_paths_is_measured_once() {
        // Two paths along its first 30 %, one on each side: 30 % of it is in conflict, not 60 %,
        // so it is cut, not dropped.
        let set = isom();
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(-10.0, 0.3), (9.0, 0.3)]),
            line(&set, codes::FOOTPATH, &[(-10.0, -0.3), (9.0, -0.3)]),
            line(&set, codes::EARTH_BANK, &[(0.0, 0.0), (30.0, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        let banks = of_code(&set, &out, codes::EARTH_BANK);
        assert_eq!(banks.len(), 1, "{out:?}");
        assert!((length_mm(banks[0]) - 20.5).abs() < 1.0, "{out:?}");
        assert_eq!((report.cut, report.gave_way), (1, 0), "{report:?}");
    }

    #[test]
    fn of_two_earth_banks_inside_the_gap_the_shorter_goes() {
        let set = isom();
        // On the tick side of the long bank (its ticks point to +y): the short one runs through
        // them, in and out of their overlap zone.
        let y = 2.0 * half_width(&set, codes::EARTH_BANK) + 0.1;
        let long = line(&set, codes::EARTH_BANK, &[(0.0, 0.0), (20.0, 0.0)]);
        let objects = vec![
            line(&set, codes::EARTH_BANK, &[(2.0, y), (18.0, y)]),
            long.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![long]);
        assert_eq!(report.gave_way, 1, "{report:?}");
    }

    #[test]
    fn a_point_on_a_building_goes() {
        let set = isom();
        let building = area(&set, codes::BUILDING, (0.0, 0.0), (10.0, 10.0));
        let objects = vec![building.clone(), point(&set, codes::MONUMENT, (5.0, 5.0))];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![building]);
        assert_eq!(report.gave_way, 1, "{report:?}");
    }

    #[test]
    fn a_point_beside_it_stays() {
        let set = isom();
        let objects = vec![
            area(&set, codes::BUILDING, (0.0, 0.0), (10.0, 10.0)),
            point(&set, codes::MONUMENT, (5.0, 15.0)),
        ];
        let (out, report) = run(&set, objects.clone());
        assert_eq!(out, objects);
        assert_eq!(report, TrainingReport::default());
    }

    #[test]
    fn a_contour_runs_through_a_building_and_a_lake() {
        let set = isom();
        let objects = vec![
            area(&set, codes::BUILDING, (5.0, 0.0), (15.0, 10.0)),
            area(&set, codes::UNCROSSABLE_WATER, (25.0, 0.0), (35.0, 10.0)),
            line(&set, codes::CONTOUR, &[(0.0, 5.0), (40.0, 5.0)]),
        ];
        assert_eq!(run(&set, objects.clone()).0, objects);
    }

    #[test]
    fn a_contour_on_a_bank_on_a_stream_stays() {
        // The bank gives way to the stream first (both too deep in the other to move off); with
        // the bank gone the contour is free (a contour may lie on a stream), so it must not go
        // against the bank in the same round.
        let set = isom();
        let stream = line(
            &set,
            codes::CROSSABLE_WATERCOURSE,
            &[(0.0, 0.0), (20.0, 0.0)],
        );
        let contour = line(&set, codes::CONTOUR, &[(0.0, 0.1), (20.0, 0.1)]);
        let objects = vec![
            stream.clone(),
            line(&set, codes::EARTH_BANK, &[(0.0, 0.0), (20.0, 0.0)]),
            contour.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![stream, contour]);
        assert_eq!(report.gave_way, 1, "{report:?}");
    }

    #[test]
    fn a_lake_with_a_boathouse_stays_whole() {
        let set = isom();
        let objects = vec![
            area(&set, codes::UNCROSSABLE_WATER, (0.0, 0.0), (30.0, 20.0)),
            area(&set, codes::BUILDING, (28.0, 8.0), (32.0, 12.0)),
        ];
        let (out, report) = run(&set, objects.clone());
        assert_eq!(out, objects);
        assert_eq!(report, TrainingReport::default());
    }

    #[test]
    fn a_contour_on_an_earth_bank_goes() {
        let set = isom();
        let bank = line(&set, codes::EARTH_BANK, &[(0.0, 0.0), (20.0, 0.0)]);
        let objects = vec![
            bank.clone(),
            line(&set, codes::CONTOUR, &[(0.0, 0.1), (20.0, 0.1)]),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![bank]);
        assert_eq!(report.gave_way, 1, "{report:?}");
    }

    #[test]
    fn furniture_on_a_street_goes_and_in_the_park_stays() {
        let set = isom();
        let street = area(&set, codes::PAVED_AREA, (0.0, 0.0), (10.0, 10.0));
        let park = point(&set, codes::PROMINENT_OBJECT, (30.0, 30.0));
        let objects = vec![
            street.clone(),
            point(&set, codes::PROMINENT_OBJECT, (5.0, 5.0)),
            park.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![street, park]);
        assert_eq!(report.furniture, 1, "{report:?}");
    }

    #[test]
    fn single_trees_in_a_forest_go_and_on_open_land_stay() {
        let set = SymbolSet::issprom_2019();
        let forest = area(&set, codes::FOREST, (0.0, 0.0), (10.0, 10.0));
        let open = point(&set, codes::SMALL_TREE, (30.0, 30.0));
        let objects = vec![
            forest.clone(),
            point(&set, codes::SMALL_TREE, (5.0, 5.0)),
            point(&set, codes::LARGE_TREE, (7.0, 3.0)),
            open.clone(),
        ];
        let (out, report) = train(objects, None, MapKind::Sprint, &georef_at(4000), &set);
        assert_eq!(out, vec![forest, open]);
        assert_eq!(report.trees_in_forest, 2, "{report:?}");
    }

    #[test]
    fn a_tree_moved_into_the_rim_of_a_forest_goes() {
        let set = SymbolSet::issprom_2019();
        // The forest ends at x = 10 mm; a path along x = 10.4 mm and a second one 1.6 mm east of
        // it leave the tree standing on the first only the side of the forest to go to.
        let forest = area(&set, codes::FOREST, (0.0, 0.0), (10.0, 10.0));
        let objects = vec![
            forest,
            line(&set, codes::PAVED_PATH_1_4M, &[(10.4, -5.0), (10.4, 15.0)]),
            line(&set, codes::PAVED_PATH_1_4M, &[(12.0, -5.0), (12.0, 15.0)]),
            point(&set, codes::SMALL_TREE, (10.4, 5.0)),
        ];
        let (out, report) = train(objects, None, MapKind::Sprint, &georef_at(4000), &set);
        let trees = of_code(&set, &out, codes::SMALL_TREE);
        assert!(trees.is_empty(), "{trees:?} {report:?}");
    }

    /// The photo model's wood is a guess: the trees of a register or of OSM in it stay.
    #[test]
    fn a_tree_in_the_wood_of_the_photo_model_stays() {
        let set = SymbolSet::issprom_2019();
        let mut wood = area(&set, codes::FOREST, (0.0, 0.0), (10.0, 10.0));
        wood.tags.push((
            freemapper_contract::tags::SOURCE_KEY.to_string(),
            crate::build::photo_cover::PHOTO_SOURCE.to_string(),
        ));
        let objects = vec![wood, point(&set, codes::SMALL_TREE, (5.0, 5.0))];
        let (out, _) = train(objects, None, MapKind::Sprint, &georef_at(4000), &set);
        assert_eq!(of_code(&set, &out, codes::SMALL_TREE).len(), 1);
    }

    #[test]
    fn a_patch_of_open_land_below_the_minimum_goes() {
        // ISOM 401: 0.55 mm × 0.55 mm, at 150 % 0.83 mm × 0.83 mm.
        let set = isom();
        let objects = vec![area(&set, codes::OPEN_LAND, (0.0, 0.0), (0.7, 0.7))];
        let (out, report) = run(&set, objects);
        assert_eq!(out, Vec::new());
        assert_eq!(report.too_small, 1, "{report:?}");
    }

    #[test]
    fn a_patch_above_it_stays() {
        let set = isom();
        let objects = vec![area(&set, codes::OPEN_LAND, (0.0, 0.0), (0.9, 0.9))];
        let (out, report) = run(&set, objects.clone());
        assert_eq!(out, objects);
        assert_eq!(report.too_small, 0, "{report:?}");
    }

    #[test]
    fn a_stair_below_the_minimum_goes() {
        // Three steps span 1.0 mm, at 150 % 1.5 mm.
        let set = isom();
        let long = line(&set, codes::FOREST_STAIRWAY, &[(0.0, 10.0), (1.6, 10.0)]);
        let objects = vec![
            line(&set, codes::FOREST_STAIRWAY, &[(0.0, 0.0), (1.4, 0.0)]),
            long.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![long]);
        assert_eq!(report.too_small, 1, "{report:?}");
    }

    #[test]
    fn a_short_path_that_continues_stays() {
        // A 505 is at least 4.25 mm long, at 150 % 6.4 mm.
        let set = isom();
        let main = line(&set, codes::FOOTPATH, &[(0.0, 0.0), (20.0, 0.0)]);
        let spur = line(&set, codes::FOOTPATH, &[(10.0, 0.0), (10.0, 2.0)]);
        let alone = line(&set, codes::FOOTPATH, &[(0.0, 30.0), (2.0, 30.0)]);
        let (out, report) = run(&set, vec![main.clone(), spur.clone(), alone]);
        assert_eq!(out, vec![main, spur]);
        assert_eq!(report.too_small, 1, "{report:?}");
    }

    #[test]
    fn a_path_cut_by_steps_stays() {
        // Rathen: 505 – 532 – 505 – 532 – 505, every piece below its minimum (505 6.4 mm, 532
        // 1.5 mm at 150 %), the chain ending on a longer path at one end.
        let set = isom();
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(0.0, -10.0), (0.0, 10.0)]),
            line(&set, codes::FOOTPATH, &[(0.0, 0.0), (3.0, 0.0)]),
            line(&set, codes::FOREST_STAIRWAY, &[(3.0, 0.0), (4.2, 0.0)]),
            line(&set, codes::FOOTPATH, &[(4.2, 0.0), (7.2, 0.0)]),
            line(&set, codes::FOREST_STAIRWAY, &[(7.2, 0.0), (8.4, 0.0)]),
            line(&set, codes::FOOTPATH, &[(8.4, 0.0), (11.4, 0.0)]),
        ];
        let (out, report) = run(&set, objects.clone());
        // Every piece stays; the steps, too short to draw, are drawn as the path they lie in,
        // which then joins into one line.
        assert_eq!(out.len(), 2, "{out:?}");
        assert_eq!(out[0], objects[0]);
        assert_eq!(of_code(&set, &out, codes::FOOTPATH).len(), 2, "{out:?}");
        assert!((length_mm(&out[1]) - 11.4).abs() < 1e-9, "{out:?}");
        assert_eq!((report.too_small, report.joined), (0, 4), "{report:?}");
    }

    #[test]
    fn a_step_too_short_between_paths_becomes_path() {
        let set = isom();
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(0.0, 0.0), (10.0, 0.0)]),
            line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.3, 0.0)]),
            line(&set, codes::FOOTPATH, &[(10.3, 0.0), (20.0, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out.len(), 1, "{out:?}");
        assert_eq!(of_code(&set, &out, codes::FOOTPATH).len(), 1, "{out:?}");
        assert!((length_mm(&out[0]) - 20.0).abs() < 1e-9, "{out:?}");
        assert_eq!((report.too_small, report.joined), (0, 2), "{report:?}");
    }

    #[test]
    fn a_short_stair_along_a_fence_is_not_drawn_as_path() {
        // The fence runs along the stair and turns away before the paths: as a stair the two
        // may touch (ISSprOM 532), as a path they would keep no gap.
        let set = isom();
        let stair = line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (11.2, 0.0)]);
        let fence = line(
            &set,
            codes::IMPASSABLE_FENCE,
            &[(10.0, 5.0), (10.0, 0.3), (11.2, 0.3), (11.2, 5.0)],
        );
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(0.0, 0.0), (10.0, 0.0)]),
            stair.clone(),
            line(&set, codes::FOOTPATH, &[(11.2, 0.0), (20.0, 0.0)]),
            fence.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(
            of_code(&set, &out, codes::FOREST_STAIRWAY),
            vec![&stair],
            "{out:?}"
        );
        assert_eq!(
            of_code(&set, &out, codes::IMPASSABLE_FENCE),
            vec![&fence],
            "{out:?}"
        );
        assert_eq!(of_code(&set, &out, codes::FOOTPATH).len(), 2, "{out:?}");
        assert_eq!(report.apart_left, 0.0, "{report:?}");
    }

    #[test]
    fn a_short_stair_at_a_dead_end_goes() {
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(0.0, 0.0), (10.0, 0.0)]);
        let objects = vec![
            path.clone(),
            line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.3, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![path]);
        assert_eq!(report.too_small, 1, "{report:?}");
    }

    #[test]
    fn a_short_stair_from_a_path_to_a_paved_area_stays_as_path() {
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(0.0, 0.0), (10.0, 0.0)]);
        let stair = line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.6, 0.0)]);
        let paved = area(&set, codes::PAVED_AREA_BORDERED, (10.6, -5.0), (20.0, 5.0));
        let (out, report) = run(&set, vec![path, stair, paved]);
        assert_eq!(report.too_small, 0, "{report:?}");
        assert!(
            of_code(&set, &out, codes::FOREST_STAIRWAY).is_empty(),
            "{out:?}"
        );
        let end = out
            .iter()
            .filter(|o| o.symbol_id == set.id_for_code(codes::FOOTPATH).unwrap())
            .flat_map(|o| o.coords.iter())
            .any(|c| (c.x, c.y) == (at((10.6, 0.0)).x, at((10.6, 0.0)).y));
        assert!(end, "the way reaches the paved area: {out:?}");
    }

    #[test]
    fn a_short_stair_between_paved_areas_alone_goes() {
        // No way to take the symbol of: it stays below the minimum of a stairway.
        let set = isom();
        let objects = vec![
            area(&set, codes::PAVED_AREA_BORDERED, (0.0, -5.0), (10.0, 5.0)),
            line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.6, 0.0)]),
            area(&set, codes::PAVED_AREA_BORDERED, (10.6, -5.0), (20.0, 5.0)),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(report.too_small, 1, "{report:?}");
        assert!(
            of_code(&set, &out, codes::FOREST_STAIRWAY).is_empty(),
            "{out:?}"
        );
    }

    #[test]
    fn a_short_stair_from_a_path_to_an_area_that_is_not_paved_goes() {
        // Open land, the same way round as the paved case: only 501 counts.
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(0.0, 0.0), (10.0, 0.0)]);
        let stair = line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.6, 0.0)]);
        let open = area(&set, codes::OPEN_LAND, (10.6, -5.0), (20.0, 5.0));
        let (out, report) = run(&set, vec![path, stair, open]);
        assert_eq!(report.too_small, 1, "{report:?}");
        assert!(
            of_code(&set, &out, codes::FOREST_STAIRWAY).is_empty(),
            "{out:?}"
        );
    }

    #[test]
    fn a_short_stair_that_ends_short_of_a_paved_area_goes() {
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(0.0, 0.0), (10.0, 0.0)]);
        let stair = line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.6, 0.0)]);
        let paved = area(&set, codes::PAVED_AREA_BORDERED, (15.0, -5.0), (20.0, 5.0));
        let (out, report) = run(&set, vec![path, stair, paved]);
        assert_eq!(report.too_small, 1, "{report:?}");
        assert!(
            of_code(&set, &out, codes::FOREST_STAIRWAY).is_empty(),
            "{out:?}"
        );
    }

    #[test]
    fn a_short_stair_with_a_way_at_its_second_end_alone_goes() {
        let set = isom();
        let stair = line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.6, 0.0)]);
        let path = line(&set, codes::FOOTPATH, &[(10.6, 0.0), (20.0, 0.0)]);
        let (out, report) = run(&set, vec![stair, path]);
        assert_eq!(report.too_small, 1, "{report:?}");
        assert!(
            of_code(&set, &out, codes::FOREST_STAIRWAY).is_empty(),
            "{out:?}"
        );
    }

    #[test]
    fn a_short_stair_from_a_path_to_a_long_stair_alone_goes() {
        // The long stair stays, but it is no way to take the symbol of.
        let set = isom();
        let path = line(&set, codes::FOOTPATH, &[(0.0, 0.0), (10.0, 0.0)]);
        let stair = line(&set, codes::FOREST_STAIRWAY, &[(10.0, 0.0), (10.6, 0.0)]);
        let long = line(&set, codes::FOREST_STAIRWAY, &[(10.6, -5.0), (10.6, 5.0)]);
        let (out, report) = run(&set, vec![path, stair, long]);
        assert_eq!(report.too_small, 1, "{report:?}");
        assert_eq!(
            of_code(&set, &out, codes::FOREST_STAIRWAY).len(),
            1,
            "{out:?}"
        );
    }

    #[test]
    fn two_short_stairs_do_not_keep_each_other() {
        // The end of the second touches the middle of the first; no way that stays is near.
        let set = isom();
        let long = line(&set, codes::FOOTPATH, &[(0.0, 20.0), (20.0, 20.0)]);
        let objects = vec![
            line(&set, codes::FOREST_STAIRWAY, &[(0.0, 0.0), (0.4, 0.0)]),
            line(&set, codes::FOREST_STAIRWAY, &[(0.2, 0.0), (0.2, 0.4)]),
            long.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out, vec![long]);
        assert_eq!(report.too_small, 2, "{report:?}");
    }

    #[test]
    fn pieces_of_a_stair_are_joined_before_the_minimum() {
        let set = isom();
        let objects = vec![
            line(&set, codes::FOREST_STAIRWAY, &[(0.0, 0.0), (0.8, 0.0)]),
            line(&set, codes::FOREST_STAIRWAY, &[(0.8, 0.0), (1.6, 0.0)]),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out.len(), 1, "{out:?}");
        assert!((length_mm(&out[0]) - 1.6).abs() < 1e-9, "{out:?}");
        assert_eq!((report.joined, report.too_small), (1, 0), "{report:?}");
    }

    #[test]
    fn the_pieces_of_a_fence_are_joined_before_its_opening_is_widened() {
        // The piece before the opening is shorter than what the widening takes from that end.
        let set = SymbolSet::issprom_2019();
        let objects = vec![
            line(&set, codes::IMPASSABLE_FENCE, &[(0.0, 0.0), (10.0, 0.0)]),
            line(&set, codes::IMPASSABLE_FENCE, &[(10.0, 0.0), (10.2, 0.0)]),
            line(&set, codes::IMPASSABLE_FENCE, &[(10.6, 0.0), (20.0, 0.0)]),
        ];
        let (out, report) = train(objects, None, MapKind::Sprint, &georef_at(4000), &set);
        assert_eq!(out.len(), 2, "{out:?}");
        let opening = out[1].coords[0].x - out[0].coords[out[0].coords.len() - 1].x;
        assert!((opening - 1000).abs() <= 2, "{opening}: {out:?}");
        assert_eq!(report.joined, 1, "{report:?}");
    }

    #[test]
    fn a_fence_along_stairs_stays_whole() {
        let set = isom();
        let objects = vec![
            line(&set, codes::FOREST_STAIRWAY, &[(0.0, 0.0), (10.0, 0.0)]),
            line(&set, codes::IMPASSABLE_FENCE, &[(0.0, 0.3), (10.0, 0.3)]),
        ];
        let (out, report) = run(&set, objects.clone());
        assert_eq!(out, objects);
        assert_eq!(report, TrainingReport::default());
    }

    #[test]
    fn pieces_of_a_path_are_one_object_after() {
        let set = isom();
        let objects: Vec<MapObject> = (0..5)
            .map(|k| {
                let x = 4.0 * f64::from(k);
                line(&set, codes::FOOTPATH, &[(x, 0.0), (x + 4.0, 0.0)])
            })
            .collect();
        let (out, report) = run(&set, objects);
        assert_eq!(out.len(), 1, "{out:?}");
        assert!((length_mm(&out[0]) - 20.0).abs() < 1e-9);
        assert_eq!(report.joined, 4, "{report:?}");
    }

    #[test]
    fn carriageways_and_tracks_beyond_the_gap_are_left_alone() {
        let set = isom();
        let objects = vec![
            line(&set, codes::WIDE_ROAD, &[(0.0, 0.0), (30.0, 0.0)]),
            line(&set, codes::WIDE_ROAD, &[(0.0, 1.0), (30.0, 1.0)]),
            line(&set, codes::FOREST_RAILWAY, &[(0.0, 20.0), (30.0, 20.0)]),
            line(&set, codes::FOREST_RAILWAY, &[(0.0, 21.0), (30.0, 21.0)]),
        ];
        let (out, report) = run(&set, objects.clone());
        assert_eq!(out, objects);
        assert_eq!((report.gave_way, report.cut, report.joined), (0, 0, 0));
    }

    #[test]
    fn no_apart_conflict_is_left() {
        let set = isom();
        let objects = vec![
            line(&set, codes::MINOR_WATERCOURSE, &[(0.0, 0.0), (30.0, 0.0)]),
            line(
                &set,
                codes::EARTH_BANK,
                &[(-5.0, 0.2), (12.0, 0.2), (12.0, 15.0)],
            ),
            line(&set, codes::FOOTPATH, &[(0.0, 10.0), (40.0, 10.0)]),
            line(
                &set,
                codes::IMPASSABLE_FENCE,
                &[(20.0, 2.0), (20.0, 10.0), (35.0, 10.2)],
            ),
            area(&set, codes::BUILDING, (22.0, 12.0), (30.0, 20.0)),
            point(&set, codes::MONUMENT, (26.0, 16.0)),
            point(&set, codes::MONUMENT, (26.0, 11.0)),
            line(&set, codes::CONTOUR, &[(0.0, 20.5), (40.0, 20.5)]),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(apart_left(&set, &out), Vec::new(), "{out:?}");
        assert!(report.gave_way + report.cut > 0, "{report:?}");
        assert_eq!(report.apart_left, 0.0, "{report:?}");
    }

    /// The first code of `codes` the set has.
    fn first_code<'a>(set: &SymbolSet, codes: &[&'a str]) -> &'a str {
        codes
            .iter()
            .copied()
            .find(|c| set.id_for_code(c).is_some())
            .unwrap_or_else(|| panic!("none of {codes:?} in {}", set.name))
    }

    #[test]
    fn the_school_and_sprint_sets_do_not_fail() {
        // ISSprOM has no 502 to 505 and the school set no 104: give way runs on what they have.
        for (set, kind, scale) in [
            (SymbolSet::school_2019(), MapKind::Schoolyard, 1000),
            (SymbolSet::issprom_2019(), MapKind::Sprint, 4000),
        ] {
            let path = first_code(
                &set,
                &[
                    codes::FOOTPATH,
                    codes::UNPAVED_PATH_1_4M,
                    codes::PAVED_PATH_1_4M,
                ],
            );
            let fence = first_code(
                &set,
                &[
                    codes::IMPASSABLE_FENCE,
                    codes::FENCE,
                    codes::IMPASSABLE_WALL,
                ],
            );
            let mark = first_code(
                &set,
                &[
                    codes::MONUMENT,
                    codes::PROMINENT_OBJECT,
                    codes::PROMINENT_LINE,
                ],
            );
            let objects = vec![
                line(&set, path, &[(0.0, 0.0), (20.0, 0.0)]),
                line(&set, fence, &[(0.0, 0.1), (20.0, 0.1)]),
                area(&set, codes::BUILDING, (0.0, 5.0), (10.0, 10.0)),
                point(&set, mark, (5.0, 7.5)),
            ];
            let measured = |objects: &[MapObject]| -> usize {
                let refs: Vec<&MapObject> = objects.iter().collect();
                conflicts(&Footprints::of(&refs, &set), kind, scale)
                    .iter()
                    .filter(|c| relation(c.classes.0, c.classes.1) == Relation::Apart)
                    .count()
            };
            assert!(measured(&objects) >= 2, "{}", set.name);
            let (out, report) = train(objects, None, kind, &georef_at(scale), &set);
            assert_eq!(measured(&out), 0, "{}: {out:?}", set.name);
            assert_eq!(report.gave_way, 2, "{}: {report:?}", set.name);
            assert_eq!(report.apart_left, 0.0, "{}: {report:?}", set.name);
        }
    }

    /// `object` with one more tag.
    /// The end of the open line `object` (the last when `last`), mm on paper.
    fn end_mm(object: &MapObject, last: bool) -> (f64, f64) {
        let c = if last {
            object.coords[object.coords.len() - 1]
        } else {
            object.coords[0]
        };
        (f64::from(c.x) / 1000.0, f64::from(c.y) / 1000.0)
    }

    #[test]
    fn an_end_on_a_line_that_give_way_cuts_is_drawn_onto_what_is_left() {
        // A ditch runs on a fence over its middle: the fence would have to move more than
        // half a millimetre, so give way cuts it there. A path ends on the fence just inside
        // the stretch cut out; after the cut its end is drawn onto the end of the fence piece.
        let set = isom();
        let fence = line(&set, codes::IMPASSABLE_FENCE, &[(0.0, 0.0), (40.0, 0.0)]);
        let ditch = line(&set, codes::MINOR_WATERCOURSE, &[(10.0, 0.0), (30.0, 0.0)]);
        let (alone, _) = run(&set, vec![fence.clone(), ditch.clone()]);
        let pieces = of_code(&set, &alone, codes::IMPASSABLE_FENCE);
        let cut_at = pieces
            .iter()
            .map(|p| end_mm(p, true).0.max(end_mm(p, false).0))
            .filter(|&x| x < 20.0)
            .fold(f64::MIN, f64::max);
        assert!((9.0..10.0).contains(&cut_at), "{pieces:?}");
        let x = cut_at + 0.1;
        let path = line(&set, codes::FOOTPATH, &[(x, 10.0), (x, 0.0)]);
        let (out, report) = run(&set, vec![fence, ditch, path]);
        let paths = of_code(&set, &out, codes::FOOTPATH);
        assert_eq!(paths.len(), 1, "{out:?}");
        let end = end_mm(paths[0], true);
        assert!(
            (end.0 - cut_at).abs() < 0.01 && end.1.abs() < 0.01,
            "{end:?} onto the piece ending at {cut_at}: {out:?} {report:?}"
        );
        assert!(report.cut >= 1, "{report:?}");
        assert!(report.junctions_repaired >= 1, "{report:?}");
        assert_eq!(report.free_ends.len(), 0, "{report:?}");
    }

    #[test]
    fn an_end_whose_line_went_is_counted_free() {
        // An earth bank lies on a ditch over more than half its length: give way drops it, and
        // the path that ended on it beyond the ditch is left with a free end.
        let set = isom();
        let bank = tagged(
            line(&set, codes::EARTH_BANK, &[(0.0, 0.0), (20.0, 0.0)]),
            "freemapper:source_id",
            "bank",
        );
        let ditch = line(&set, codes::MINOR_WATERCOURSE, &[(0.0, 0.0), (12.0, 0.0)]);
        let path = tagged(
            tagged(
                line(&set, codes::FOOTPATH, &[(18.0, 10.0), (18.0, 0.0)]),
                "freemapper:source",
                "osm",
            ),
            "freemapper:source_id",
            "way/1",
        );
        let (out, report) = run(&set, vec![bank, ditch, path.clone()]);
        assert_eq!(
            of_code(&set, &out, codes::EARTH_BANK),
            Vec::<&MapObject>::new(),
            "{out:?}"
        );
        assert_eq!(of_code(&set, &out, codes::FOOTPATH), vec![&path]);
        assert_eq!(report.gave_way, 1, "{report:?}");
        // The report names it, and an end on an earth bank is no break of the way network.
        assert_eq!(
            report.free_ends,
            [FreeEnd {
                source_id: Some("osm/way/1".to_string()),
                symbol: codes::FOOTPATH.to_string(),
                at: (PaperMm(18.0), PaperMm(0.0)),
                touched: vec!["bank".to_string()],
                between_ways: false,
            }]
        );
        assert_eq!((report.free_way_ends(), report.free_other_ends()), (0, 1));
    }

    #[test]
    fn a_free_end_between_ways_is_counted_apart() {
        // The path ends on the middle of a path below its minimum length (6.375 mm for 505 at
        // 1:10 000) whose ends meet nothing: it goes, and the end is a break of the way network.
        let set = isom();
        let short = tagged(
            line(&set, codes::FOOTPATH, &[(0.0, 0.0), (4.0, 0.0)]),
            "freemapper:source_id",
            "t",
        );
        let path = line(&set, codes::FOOTPATH, &[(2.0, 10.0), (2.0, 0.0)]);
        let (out, report) = run(&set, vec![short, path.clone()]);
        assert_eq!(of_code(&set, &out, codes::FOOTPATH), [&path], "{out:?}");
        assert_eq!(
            (report.free_way_ends(), report.free_other_ends()),
            (1, 0),
            "{report:?}"
        );
        assert_eq!(report.free_ends[0].touched, ["t"]);
    }

    #[test]
    fn a_fence_below_three_millimetres_on_the_map_is_drawn_as_a_wall() {
        let set = isom();
        let fence = line(&set, codes::IMPASSABLE_FENCE, &[(0.0, 0.0), (0.0, 2.0)]);
        let long = line(&set, codes::IMPASSABLE_FENCE, &[(5.0, 0.0), (5.0, 30.0)]);
        let mut objects = vec![fence, long];
        crate::build::gates::walls_for_short_fences(
            &mut objects,
            &set,
            SymbolScale::new(MapKind::Forest, SCALE),
        );
        assert_eq!(
            objects[0].symbol_id,
            set.id_for_code(codes::IMPASSABLE_WALL).unwrap()
        );
        assert_eq!(
            objects[1].symbol_id,
            set.id_for_code(codes::IMPASSABLE_FENCE).unwrap()
        );
    }

    #[test]
    fn a_short_piece_of_a_long_fence_cut_at_a_gate_stays() {
        // A gate cut leaves a 2 mm stretch of a fence that is 30 mm long as a whole: the stretch
        // is judged with its whole fence and stays. The same 2 mm fence on its own goes.
        let set = isom();
        let classes = Classes::of(&set);
        let georef = georef_at(SCALE);
        let tagged = |mut o: MapObject| {
            o.tags = vec![("freemapper:source_id".to_string(), "way/1".to_string())];
            o
        };
        let stretch = tagged(line(
            &set,
            codes::IMPASSABLE_FENCE,
            &[(0.0, 0.0), (0.0, 2.0)],
        ));
        let rest = tagged(line(
            &set,
            codes::IMPASSABLE_FENCE,
            &[(0.0, 3.0), (0.0, 30.0)],
        ));
        let whole = too_small(
            &[stretch.clone(), rest],
            &classes,
            MapKind::Forest,
            &georef,
            &set,
            &|_| true,
            &[],
        );
        assert_eq!(whole.gone, vec![false, false]);
        let alone = too_small(
            &[stretch],
            &classes,
            MapKind::Forest,
            &georef,
            &set,
            &|_| true,
            &[],
        );
        assert_eq!(alone.gone, vec![true]);
    }

    #[test]
    fn a_short_piece_that_links_two_ways_stays_and_is_drawn_onto_them() {
        // A path piece of 2 mm (below 505's 6.375 mm) links two paths. Both are moved 0.3 mm off
        // its ends, as a shift does: by geometry alone it is a short line that meets nothing and
        // goes; its recorded junctions keep it, and the last repair draws its ends onto them.
        let set = isom();
        let classes = Classes::of(&set);
        let georef = georef_at(SCALE);
        let ways = [
            line(&set, codes::SMALL_FOOTPATH, &[(20.0, -20.0), (20.0, 0.0)]),
            line(&set, codes::FOOTPATH, &[(20.0, 0.0), (22.0, 0.0)]),
            line(&set, codes::SMALL_FOOTPATH, &[(22.0, 0.0), (22.0, 20.0)]),
        ];
        let reach = MAX_SHIFT_MM.0 + gap(MapKind::Forest, SCALE).0;
        for linked in [false, true] {
            let mut objects = ways.to_vec();
            let mut junctions = Junctions::record(&mut objects, &classes, &georef);
            objects[0].coords =
                line(&set, codes::SMALL_FOOTPATH, &[(19.7, -20.0), (19.7, 0.0)]).coords;
            objects[2].coords =
                line(&set, codes::SMALL_FOOTPATH, &[(22.3, 0.0), (22.3, 20.0)]).coords;
            junctions::set_aside(&mut objects);
            let links = if linked {
                junctions.links(&objects, junctions::ASIDE_TAG, reach)
            } else {
                Vec::new()
            };
            let gone = drop_too_small(
                &mut objects,
                &classes,
                MapKind::Forest,
                &georef,
                &set,
                &links,
            );
            if !linked {
                assert_eq!(gone, 1, "{objects:?}");
                continue;
            }
            assert_eq!(gone, 0, "{objects:?}");
            junctions::bring_back(&mut objects);
            let cut_for = BTreeMap::new();
            let none = BTreeMap::new();
            let after = junctions::After {
                replaced_by: &none,
                cut_for: &cut_for,
                rider_reach: &BTreeMap::new(),
            };
            let (repaired, free) = junctions.repair_after_cuts(
                &mut objects,
                &after,
                reach,
                &georef,
                MapKind::Forest,
                &set,
            );
            assert_eq!(free, [], "{objects:?}");
            assert!(repaired >= 2, "{repaired}");
            // Each junction meets again: the end of one drawn onto the other.
            assert_eq!(end_mm(&objects[0], true), end_mm(&objects[1], false));
            assert_eq!(end_mm(&objects[1], true), end_mm(&objects[2], false));
        }
    }

    #[test]
    fn a_ring_that_two_pieces_of_one_path_end_near_goes() {
        // A path ends on a ring of 0.3 mm; give way cut the path in the middle. Its two pieces
        // are one line: the ring links one way and goes. The piece far from the ring is no link.
        let set = isom();
        let classes = Classes::of(&set);
        let georef = georef_at(SCALE);
        let ring = line(
            &set,
            codes::FOOTPATH,
            &[
                (10.15, 0.0),
                (10.3, 0.0),
                (10.3, 0.3),
                (10.0, 0.3),
                (10.0, 0.0),
                (10.15, 0.0),
            ],
        );
        let mut objects = vec![
            line(&set, codes::FOOTPATH, &[(10.0, -20.0), (10.0, 0.0)]),
            ring,
        ];
        let mut junctions = Junctions::record(&mut objects, &classes, &georef);
        let path = objects.remove(0);
        let mut far = path.clone();
        far.coords = line(&set, codes::FOOTPATH, &[(10.0, -20.0), (10.0, -10.5)]).coords;
        let mut near = path;
        near.coords = line(&set, codes::FOOTPATH, &[(10.0, -9.5), (10.0, 0.0)]).coords;
        objects.extend([far, near]);
        let reach = MAX_SHIFT_MM.0 + gap(MapKind::Forest, SCALE).0;
        junctions.follow(&objects, junctions::JUNCTION_TAG, reach + TOLERANCE_MM.0);
        junctions::set_aside(&mut objects);
        let links = junctions.links(&objects, junctions::ASIDE_TAG, reach);
        assert_eq!(links[0], [vec![2], vec![2]], "{links:?}");
        let gone = drop_too_small(
            &mut objects,
            &classes,
            MapKind::Forest,
            &georef,
            &set,
            &links,
        );
        assert_eq!(gone, 1, "{objects:?}");
    }

    #[test]
    fn a_small_ring_that_links_two_paths_stays() {
        // Two paths end on a ring of 0.3 mm (its seam elsewhere, so no join takes it), far below
        // the minimum length: it stays while it links them, so their ends are not left free.
        let set = isom();
        let ring = line(
            &set,
            codes::FOOTPATH,
            &[
                (10.15, 0.0),
                (10.3, 0.0),
                (10.3, 0.3),
                (10.0, 0.3),
                (10.0, 0.0),
                (10.15, 0.0),
            ],
        );
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(10.0, -10.0), (10.0, 0.0)]),
            ring.clone(),
            line(&set, codes::FOOTPATH, &[(10.3, 10.3), (10.3, 0.3)]),
        ];
        let xy = |o: &MapObject| o.coords.iter().map(|c| (c.x, c.y)).collect::<Vec<_>>();
        let has_ring = |out: &[MapObject]| out.iter().any(|o| xy(o) == xy(&ring));
        let (out, report) = run(&set, objects);
        assert_eq!(report.free_ends, [], "{report:?}");
        assert!(has_ring(&out), "{out:?}");
        // A ring that one path ends on goes, as before.
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(10.0, -10.0), (10.0, 0.0)]),
            ring.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert!(!has_ring(&out), "{out:?}");
        assert_eq!(report.too_small, 1, "{report:?}");
    }

    pub(super) fn tagged(mut object: MapObject, key: &str, value: &str) -> MapObject {
        object.tags.push((key.to_string(), value.to_string()));
        object
    }

    /// A tree cover of 1 m cells over the paper rectangle from `min` to `max` (mm) and 20 m
    /// round it: `share` of the paper position (mm) of each cell centre.
    fn cover(
        georef: &Georeferencing,
        min: (f64, f64),
        max: (f64, f64),
        share: impl Fn(f64, f64) -> f32,
    ) -> Raster<f32> {
        let corners = [
            (min.0, min.1),
            (max.0, min.1),
            (max.0, max.1),
            (min.0, max.1),
        ]
        .map(|p| georef.map_to_projected(at(p)));
        let west = corners.iter().map(|p| p.easting).fold(f64::MAX, f64::min) - 20.0;
        let east = corners.iter().map(|p| p.easting).fold(f64::MIN, f64::max) + 20.0;
        let south = corners.iter().map(|p| p.northing).fold(f64::MAX, f64::min) - 20.0;
        let north = corners.iter().map(|p| p.northing).fold(f64::MIN, f64::max) + 20.0;
        let (west, north) = (west.floor(), north.ceil());
        let grid = GridSpec {
            west,
            north,
            pixel_size: 1.0,
            width: (east - west).ceil() as u32,
            height: (north - south).ceil() as u32,
        };
        let mut raster = Raster::filled(grid, 0.0f32);
        for y in 0..grid.height {
            for x in 0..grid.width {
                let centre = georef
                    .projected_to_map(ProjectedPoint {
                        easting: west + f64::from(x) + 0.5,
                        northing: north - f64::from(y) - 0.5,
                    })
                    .unwrap();
                let (x_mm, y_mm) = (f64::from(centre.x) / 1000.0, f64::from(centre.y) / 1000.0);
                raster.set(x, y, share(x_mm, y_mm));
            }
        }
        raster
    }

    fn run_with(
        set: &SymbolSet,
        objects: Vec<MapObject>,
        tree_cover: &Raster<f32>,
    ) -> (Vec<MapObject>, TrainingReport) {
        train(
            objects,
            Some(tree_cover),
            MapKind::Forest,
            &georef_at(SCALE),
            set,
        )
    }

    /// Area of an area object, mm² on paper.
    pub(super) fn area_mm2(object: &MapObject) -> f64 {
        object_polygon(object).unwrap().unsigned_area() / 1e6
    }

    /// The land use tag of a park, as `build/out_of_bounds.rs` writes it.
    const PARK: (&str, &str) = (
        "freemapper:nutzart",
        "Sport-, Freizeit- und Erholungsfläche / Park",
    );

    #[test]
    fn a_park_keeps_only_its_open_half() {
        // 10 mm on paper are 100 m at 1:10 000: trees on the west half, open ground on the east.
        let set = isom();
        let georef = georef_at(SCALE);
        let tree_cover = cover(&georef, (0.0, 0.0), (10.0, 10.0), |x, _| {
            if x < 5.0 { 1.0 } else { 0.0 }
        });
        for (key, value) in [PARK, ("freemapper:osm", "leisure=park; name=Stadtwald")] {
            let park = tagged(
                area(&set, codes::OPEN_LAND, (0.0, 0.0), (10.0, 10.0)),
                key,
                value,
            );
            let (out, report) = run_with(&set, vec![park], &tree_cover);
            assert_eq!(out.len(), 1, "{key}: {out:?}");
            let half = &out[0];
            assert_eq!(half.symbol_id, set.id_for_code(codes::OPEN_LAND).unwrap());
            assert!((area_mm2(half) - 50.0).abs() < 3.0, "{}", area_mm2(half));
            let west = half.coords.iter().map(|c| c.x).min().unwrap();
            assert!(west > 4_700, "{west}");
            assert!(half.tags.contains(&(key.to_string(), value.to_string())));
            assert!(
                half.tags
                    .contains(&("freemapper:generalized".into(), "tree cover".into())),
                "{:?}",
                half.tags
            );
            assert_eq!(report.open_land_cut, 1, "{report:?}");
        }
    }

    #[test]
    fn the_open_mask_has_the_cell_of_the_vegetation() {
        // 1 m cells of tree cover: open where x < 4 m; a 3 m cell is open when most of its
        // cells are.
        let grid = GridSpec {
            west: 0.0,
            north: 30.0,
            pixel_size: 1.0,
            width: 30,
            height: 30,
        };
        let mut tree_cover = Raster::filled(grid, 1.0f32);
        for y in 0..30 {
            for x in 0..4 {
                tree_cover.set(x, y, 0.0);
            }
        }
        let frame = Rect::new(Coord { x: 9.0, y: 9.0 }, Coord { x: 21.0, y: 21.0 });
        let mask = open_mask(&tree_cover, &frame);
        assert_eq!(mask.grid.pixel_size, CELL_M);
        // Aligned to the tree cover: the window starts on a 3 m step from its west edge.
        assert_eq!(mask.grid.west.rem_euclid(CELL_M), 0.0, "{:?}", mask.grid);
        let col = |e: f64| ((e - mask.grid.west) / CELL_M).floor() as u32;
        assert_eq!(mask.get(col(1.5), 5), Some(VegetationClass::Open));
        // 3 to 6 m: one open column of three.
        assert_eq!(mask.get(col(4.5), 5), None);
        assert_eq!(mask.get(col(10.5), 5), None);
    }

    #[test]
    fn a_meadow_of_another_use_is_left() {
        let set = isom();
        let georef = georef_at(SCALE);
        let tree_cover = cover(&georef, (0.0, 0.0), (10.0, 10.0), |_, _| 1.0);
        let meadow = tagged(
            area(&set, codes::OPEN_LAND, (0.0, 0.0), (10.0, 10.0)),
            "freemapper:nutzart",
            "Landwirtschaft / Grünland",
        );
        let rough = tagged(
            area(&set, codes::ROUGH_OPEN_LAND, (0.0, 0.0), (10.0, 10.0)),
            PARK.0,
            PARK.1,
        );
        let osm_meadow = tagged(
            area(&set, codes::OPEN_LAND, (0.0, 0.0), (10.0, 10.0)),
            "freemapper:osm",
            "landuse=meadow",
        );
        let objects = vec![meadow, rough, osm_meadow];
        let (out, report) = run_with(&set, objects.clone(), &tree_cover);
        assert_eq!(out, objects);
        assert_eq!(report.open_land_cut, 0, "{report:?}");
    }

    #[test]
    fn without_tree_cover_nothing_changes() {
        let set = isom();
        let park = tagged(
            area(&set, codes::OPEN_LAND, (0.0, 0.0), (10.0, 10.0)),
            PARK.0,
            PARK.1,
        );
        let (out, report) = run(&set, vec![park.clone()]);
        assert_eq!(out, vec![park]);
        assert_eq!(report, TrainingReport::default());
    }

    #[test]
    fn a_park_without_trees_stays_as_it_is() {
        let set = isom();
        let georef = georef_at(SCALE);
        let tree_cover = cover(&georef, (0.0, 0.0), (10.0, 10.0), |_, _| f32::NAN);
        let park = tagged(
            area(&set, codes::OPEN_LAND, (0.0, 0.0), (10.0, 10.0)),
            PARK.0,
            PARK.1,
        );
        let (out, report) = run_with(&set, vec![park.clone()], &tree_cover);
        assert_eq!(out, vec![park]);
        assert_eq!(report.open_land_cut, 0, "{report:?}");
    }

    #[test]
    fn trees_beside_a_park_leave_it_whole() {
        // Trees all round a park of 200 m × 200 m and none in it: the cells along its edge step
        // across it, which is no tree area. ISOM 1:10 000 and ISSprOM 1:4000.
        for (set, kind, scale, side) in [
            (isom(), MapKind::Forest, SCALE, 20.0),
            (SymbolSet::issprom_2019(), MapKind::Sprint, 4000, 50.0),
        ] {
            let georef = georef_at(scale);
            let inside = |v: f64| (0.0..=side).contains(&v);
            let tree_cover = cover(&georef, (0.0, 0.0), (side, side), |x, y| {
                if inside(x) && inside(y) { 0.0 } else { 1.0 }
            });
            let park = tagged(
                area(&set, codes::OPEN_LAND, (0.0, 0.0), (side, side)),
                PARK.0,
                PARK.1,
            );
            let (out, report) = train(vec![park.clone()], Some(&tree_cover), kind, &georef, &set);
            assert_eq!(out, vec![park], "{}", set.name);
            assert_eq!(report.open_land_cut, 0, "{}: {report:?}", set.name);
        }
    }

    #[test]
    fn a_glade_below_the_minimum_goes() {
        // A glade of 10 m × 10 m in a wooded park; 1.5 mm × 1.5 mm at 150 % are 506 m².
        let set = isom();
        let georef = georef_at(SCALE);
        let tree_cover = cover(&georef, (0.0, 0.0), (10.0, 10.0), |x, y| {
            if (4.5..5.5).contains(&x) && (4.5..5.5).contains(&y) {
                0.0
            } else {
                0.9
            }
        });
        let park = tagged(
            area(&set, codes::OPEN_LAND, (0.0, 0.0), (10.0, 10.0)),
            PARK.0,
            PARK.1,
        );
        let (out, report) = run_with(&set, vec![park], &tree_cover);
        assert_eq!(out, Vec::new());
        assert_eq!(report.open_land_cut, 1, "{report:?}");
        assert_eq!(report.too_small, 0, "{report:?}");
    }

    #[test]
    fn the_report_counts_what_is_left() {
        let set = isom();
        // Two paths side by side merge; a railway beside a road is left (not alike, no tram).
        let road = line(&set, codes::ROAD, &[(0.0, 10.0), (20.0, 10.0)]);
        let railway = line(&set, codes::FOREST_RAILWAY, &[(0.0, 10.6), (20.0, 10.6)]);
        let objects = vec![
            line(&set, codes::FOOTPATH, &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, codes::FOOTPATH, &[(0.0, 0.3), (20.0, 0.3)]),
            road.clone(),
            railway.clone(),
        ];
        let (out, report) = run(&set, objects);
        assert_eq!(out.len(), 3, "{out:?}");
        assert_eq!(&out[1..], [road, railway]);
        assert_eq!(report.merged, 1, "{report:?}");
        assert!(report.gap_left + report.overlap_left > 0.0, "{report:?}");
    }

    #[test]
    fn an_end_cut_back_by_the_reach_and_the_tolerance_is_still_followed() {
        // A fence and a path start at one point. A road runs beside the fence further on and
        // comes back with its end near that point, so give way cuts the fence there too: by
        // `y` + 0.671 mm. A repair reaches 0.725 mm (the shift and the gap) and 0.002 mm of
        // tolerance.
        let set = isom();
        let first_end = |y: f64| {
            let fence = line(&set, codes::IMPASSABLE_FENCE, &[(0.0, 0.0), (0.0, 30.0)]);
            let path = line(&set, codes::FOOTPATH, &[(0.0, 0.0), (20.0, 0.0)]);
            let road = line(
                &set,
                codes::ROAD,
                &[
                    (-0.05, 15.0),
                    (-0.05, 10.0),
                    (-10.0, 10.0),
                    (-10.0, y),
                    (-0.06, y),
                ],
            );
            let (out, report) = run(&set, vec![fence, path, road]);
            let end = of_code(&set, &out, codes::IMPASSABLE_FENCE)
                .iter()
                .map(|piece| end_mm(piece, false).1)
                .fold(f64::MAX, f64::min);
            (end, report.junctions_repaired)
        };
        // Cut back by 0.726 mm: followed, and drawn onto the path again.
        assert_eq!(first_end(0.055), (0.0, 1));
        // Cut back by 0.731 mm: beyond the reach.
        assert_eq!(first_end(0.06), (0.731, 0));
    }
}
