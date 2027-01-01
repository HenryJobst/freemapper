// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where drawn symbols come too close: the yardstick of a readable map.
//!
//! Every object is drawn as the renderer draws it (`render/draw.rs`) and becomes its footprint on
//! paper. Two objects whose classes may not lie on each other ([`relation`]) are in conflict where
//! the centre line of the one that gives way runs inside the footprint of the other (an overlap),
//! or closer to it than the gap between two line symbols (ISSprOM §3.3, [`LINE_GAP_MM`]). Where
//! two centre lines cross or meet at [`MIN_CROSSING_DEG`] or more there is no conflict: a crossing
//! is drawn that way. Nothing is changed here; the training level reads the conflicts and joins,
//! cuts or drops objects.

use freemapper_adapter_api::codes;
use std::collections::HashMap;
use std::sync::Arc;

use geo::algorithm::buffer::{BufferStyle, LineCap};
use geo::line_intersection::{LineIntersection, line_intersection};
use geo::{
    BooleanOps as _, BoundingRect as _, Buffer as _, Distance as _, Euclidean, Intersects as _,
    Length as _,
};
use geo_types::{Coord, Line, LineString, MultiLineString, MultiPolygon, Point, Polygon, Rect};
use rayon::prelude::*;

use crate::build::barriers::BARRIER_SYMBOLS;
use crate::build::content::PATH_CODES;
use crate::build::line_cuts::CONTOUR_CODES;
use crate::build::symbol_measures::LINE_GAP_MM;
use crate::map_kind::MapKind;
use crate::measure::{PaperMm, SymbolScale};
use crate::omap::{MapObject, MapObjectKind, SymbolSet};
use crate::render::draw::{Shape, primitives};
use crate::render::geometry::{Part, Pt, parts};
use crate::render::symbols::RenderSymbols;

/// A stretch of a centre line in conflict counts from this length on paper.
pub const MIN_CONFLICT: PaperMm = PaperMm(1.0);
/// Comparisons at a threshold are tolerant by 2 map units.
pub const TOLERANCE_MM: PaperMm = PaperMm(0.002);
/// The side of a cell of the grid that finds the pairs (mm on paper).
const CELL_MM: PaperMm = PaperMm(10.0);
/// A point of a stroke this close to the centre line lies on it (mm on paper).
const ON_LINE_MM: PaperMm = PaperMm(1e-6);
/// Two centre lines cross from this angle on; a flatter meeting is measured as running side by
/// side, so two digitisations of one feature that zigzag across each other do not escape.
pub const MIN_CROSSING_DEG: f64 = 20.0;
/// sin 20°, written out so every system compares alike.
const MIN_CROSSING_SIN: f64 = 0.342_020_143_325_668_7;
/// Two line ends 1 map unit apart are one point (mm on paper).
const SAME_POINT_MM: PaperMm = PaperMm(0.001);
/// A fork is measured as if its lines parted at no less than 20°.
const MIN_FORK_SIN: f64 = MIN_CROSSING_SIN;
/// The footprint of the other object is cut to this much around the one that gives way before
/// it is grown (mm on paper, beyond the growth itself).
const LOCAL_MARGIN_MM: PaperMm = PaperMm(1.0);

/// What a symbol is for the conflict measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    Building,
    WaterArea,
    BankLine,
    Railway,
    Road,
    Path,
    Watercourse,
    Stairway,
    Barrier,
    Cliff,
    EarthBank,
    Contour,
    Point,
    /// An area symbol outside the table: ways pass under and over it (522 canopies, 501 paved
    /// areas).
    OtherArea,
    Other,
}

impl Class {
    /// Every class, in the order of the declaration.
    pub const ALL: [Class; 15] = [
        Class::Building,
        Class::WaterArea,
        Class::BankLine,
        Class::Railway,
        Class::Road,
        Class::Path,
        Class::Watercourse,
        Class::Stairway,
        Class::Barrier,
        Class::Cliff,
        Class::EarthBank,
        Class::Contour,
        Class::Point,
        Class::OtherArea,
        Class::Other,
    ];
}

/// How two classes may lie to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// They may lie on each other: no conflict.
    Free,
    /// They belong to one network: where they lie side by side they are joined.
    Joined,
    /// They keep the gap between them.
    Apart,
}

/// How close the one that gives way comes to the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    /// The one that gives way lies on the other.
    Overlap,
    /// It lies closer to the other than the gap.
    Gap,
}

/// Where one object comes too close to another; a pair yields at most one.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    /// Index of the object that gives way (lower rank; same rank: the shorter) and of the other.
    pub loser: usize,
    pub winner: usize,
    pub classes: (Class, Class),
    /// [`Grade::Overlap`] when the loser's stretches inside the overlap zone alone reach
    /// [`MIN_CONFLICT`], else [`Grade::Gap`].
    pub grade: Grade,
    /// Length of the loser's centre line in the whole zone (overlap and gap), mm on paper (0 for
    /// areas and points).
    pub length: PaperMm,
}

/// The classes by symbol code, first row first: a later row of the same symbol is ignored (on a
/// forest map 501.8 and 505.2 are roads by their alias, before the path codes come).
fn class_rows() -> Vec<(&'static str, Class)> {
    use Class::*;
    let mut rows: Vec<(&str, Class)> = vec![(codes::BUILDING, Building)];
    // 301 and 301.1 are also the codes of the water areas of `build/water.rs`.
    rows.extend(
        [
            codes::UNCROSSABLE_WATER,
            codes::UNCROSSABLE_WATER_FILL,
            codes::CROSSABLE_WATER,
        ]
        .map(|c| (c, WaterArea)),
    );
    rows.extend([codes::FOREST_WATER_BANK, codes::WATER_BANK].map(|c| (c, BankLine)));
    rows.extend([codes::FOREST_RAILWAY, codes::RAILWAY, codes::TRAMWAY].map(|c| (c, Railway)));
    rows.extend([codes::WIDE_ROAD, codes::ROAD, codes::VEHICLE_TRACK].map(|c| (c, Road)));
    rows.extend(
        [
            codes::FOOTPATH,
            codes::SMALL_FOOTPATH,
            codes::INDISTINCT_PATH,
        ]
        .map(|c| (c, Path)),
    );
    rows.extend(PATH_CODES.iter().map(|&c| (c, Path)));
    rows.extend(
        [
            codes::CROSSABLE_WATERCOURSE,
            codes::SMALL_WATERCOURSE,
            codes::MINOR_WATERCOURSE,
        ]
        .map(|c| (c, Watercourse)),
    );
    rows.extend(
        [
            codes::FOREST_STAIRWAY,
            codes::STAIRWAY_1_6M,
            codes::STAIRWAY_2M,
            codes::STAIRWAY_3M,
            codes::STAIRWAY_4M,
        ]
        .map(|c| (c, Stairway)),
    );
    rows.extend(
        [
            codes::FOREST_WALL,
            codes::IMPASSABLE_WALL,
            codes::FENCE,
            codes::IMPASSABLE_FENCE,
        ]
        .map(|c| (c, Barrier)),
    );
    rows.extend(BARRIER_SYMBOLS.iter().map(|&(c, _, _)| (c, Barrier)));
    // The one-way chevron of an MTBO way lies on its own way by design (ISMTBOM 841, ADR 0259): it
    // is in no conflict, and the training map neither drops nor moves it.
    rows.push((codes::ONE_WAY, Other));
    rows.extend([codes::IMPASSABLE_CLIFF, codes::PASSABLE_ROCK_FACE].map(|c| (c, Cliff)));
    rows.extend([codes::EARTH_BANK, codes::EARTH_BANK_VERY_HIGH].map(|c| (c, EarthBank)));
    rows.extend(CONTOUR_CODES.map(|c| (c, Contour)));
    rows
}

/// OOM symbol types (`SymbolSet::symbol_type`).
const POINT_TYPE: u32 = 1;
const LINE_TYPE: u32 = 2;
const AREA_TYPE: u32 = 4;
const COMBINED_TYPE: u32 = 16;

/// The classes of the symbols of a set: symbol id → class.
pub struct Classes {
    classes: HashMap<u32, Class>,
    /// The OOM type of every top-level symbol.
    types: HashMap<u32, u32>,
    mtbo_gap: Option<PaperMm>,
}

impl Classes {
    pub fn of(symbol_set: &SymbolSet) -> Self {
        let types: HashMap<u32, u32> = (0..=symbol_set.max_id())
            .filter_map(|id| Some((id, symbol_set.symbol_type(id)?)))
            .collect();
        let mut classes = HashMap::new();
        for (code, class) in class_rows() {
            if let Some(id) = symbol_set.id_for_code(code) {
                classes.entry(id).or_insert(class);
            }
        }
        for (&id, &kind) in &types {
            classes.entry(id).or_insert(match kind {
                POINT_TYPE => Class::Point,
                AREA_TYPE => Class::OtherArea,
                _ => Class::Other,
            });
        }
        Self {
            classes,
            types,
            mtbo_gap: mtbo_gap(symbol_set),
        }
    }

    pub fn class(&self, symbol_id: u32) -> Class {
        self.classes
            .get(&symbol_id)
            .copied()
            .unwrap_or(Class::Other)
    }

    /// The ids of the line and area symbols of `class` in this set.
    pub fn ids(&self, class: Class) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .classes
            .iter()
            .filter(|&(id, &c)| {
                c == class
                    && matches!(
                        self.types.get(id),
                        Some(&(LINE_TYPE | AREA_TYPE | COMBINED_TYPE))
                    )
            })
            .map(|(&id, _)| id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Whether an object of `symbol_id` drawn along a path is a line: its centre line counts.
    pub fn is_line(&self, symbol_id: u32) -> bool {
        use Class::*;
        match self.class(symbol_id) {
            BankLine | Railway | Road | Path | Watercourse | Stairway | Barrier | Cliff
            | EarthBank | Contour => true,
            Building | WaterArea | OtherArea | Point => false,
            Other => self.types.get(&symbol_id) == Some(&LINE_TYPE),
        }
    }
}

/// One object as the measure sees it.
struct Footprint {
    class: Class,
    footprint: MultiPolygon<f64>,
    /// Empty for areas and points.
    centre: MultiLineString<f64>,
    half_width: f64,
    length: f64,
    bounds: Option<Rect<f64>>,
}

/// Per object: its class, its centre lines and its drawn footprint, in paper mm (y down). The
/// footprints are shared: a set picked from another, or one with an object drawn again, builds
/// only what is new.
#[derive(Clone)]
pub struct Footprints {
    items: Vec<Arc<Footprint>>,
    mtbo_gap: Option<PaperMm>,
}

impl Footprints {
    pub fn of(objects: &[&MapObject], symbol_set: &SymbolSet) -> Self {
        let symbols = RenderSymbols::from_set(symbol_set);
        let classes = Classes::of(symbol_set);
        Self::with(objects, &symbols, &classes)
    }

    /// As [`of`](Self::of), with the symbols and classes of the set already read: for a caller
    /// that measures many small sets of objects.
    pub fn with(objects: &[&MapObject], symbols: &RenderSymbols, classes: &Classes) -> Self {
        // Each outline is drawn from its object alone, so they are drawn side by side; the
        // order of the result is the order of the objects.
        let items = objects
            .par_iter()
            .map(|object| Arc::new(footprint(object, symbols, classes)))
            .collect();
        Self {
            items,
            mtbo_gap: classes.mtbo_gap,
        }
    }

    /// As [`of`](Self::of) for the objects of the classes `only`; every other object is left
    /// undrawn, of class [`Class::Other`], so it is in no conflict. The verdict on a pair of the
    /// objects drawn is the one [`of`](Self::of) gives: a caller that reads only the conflicts
    /// among these classes saves drawing and measuring the rest.
    pub fn of_only(objects: &[&MapObject], symbol_set: &SymbolSet, only: &[Class]) -> Self {
        let symbols = RenderSymbols::from_set(symbol_set);
        let classes = Classes::of(symbol_set);
        let undrawn = Arc::new(Footprint {
            class: Class::Other,
            footprint: MultiPolygon::new(Vec::new()),
            centre: MultiLineString(Vec::new()),
            half_width: 0.0,
            length: 0.0,
            bounds: None,
        });
        let items = objects
            .par_iter()
            .map(|object| {
                if only.contains(&classes.class(object.symbol_id)) {
                    Arc::new(footprint(object, &symbols, &classes))
                } else {
                    Arc::clone(&undrawn)
                }
            })
            .collect();
        Self {
            items,
            mtbo_gap: classes.mtbo_gap,
        }
    }

    /// The footprints of the objects `indices` of this set, in that order, as
    /// [`with`](Self::with) builds them for those objects: nothing is drawn again.
    pub fn pick(&self, indices: &[usize]) -> Self {
        Self {
            mtbo_gap: self.mtbo_gap,
            items: indices
                .iter()
                .map(|&i| Arc::clone(&self.items[i]))
                .collect(),
        }
    }

    /// The object `i` drawn again as `object`, as [`with`](Self::with) draws it.
    pub fn redraw(
        &mut self,
        i: usize,
        object: &MapObject,
        symbols: &RenderSymbols,
        classes: &Classes,
    ) {
        self.items[i] = Arc::new(footprint(object, symbols, classes));
    }

    /// Adds `object` at the end, drawn as [`with`](Self::with) draws it; returns its index.
    pub fn push(
        &mut self,
        object: &MapObject,
        symbols: &RenderSymbols,
        classes: &Classes,
    ) -> usize {
        self.items
            .push(Arc::new(footprint(object, symbols, classes)));
        self.items.len() - 1
    }

    /// Adds the object `j` of `other` at the end, with the footprint it has there: nothing is
    /// drawn. Returns its index.
    pub(crate) fn push_from(&mut self, other: &Footprints, j: usize) -> usize {
        self.items.push(Arc::clone(&other.items[j]));
        self.items.len() - 1
    }

    /// The object `i` is no longer drawn: of class [`Class::Other`], it is in no conflict.
    pub fn undraw(&mut self, i: usize) {
        self.items[i] = Arc::new(Footprint {
            class: Class::Other,
            footprint: MultiPolygon::new(Vec::new()),
            centre: MultiLineString(Vec::new()),
            half_width: 0.0,
            length: 0.0,
            bounds: None,
        });
    }

    /// The object `i` takes the footprint of the object `j` of `other`.
    pub fn adopt(&mut self, i: usize, other: &Footprints, j: usize) {
        self.items[i] = Arc::clone(&other.items[j]);
    }

    fn gap(&self, kind: MapKind, scale: u32) -> PaperMm {
        self.mtbo_gap.unwrap_or_else(|| gap(kind, scale))
    }

    pub fn class(&self, i: usize) -> Class {
        self.items[i].class
    }

    pub fn footprint(&self, i: usize) -> &MultiPolygon<f64> {
        &self.items[i].footprint
    }

    /// The centre lines of a line object, mm on paper; empty for areas and points.
    pub fn centre(&self, i: usize) -> &MultiLineString<f64> {
        &self.items[i].centre
    }

    /// Half the width of the stroke along the centre line of a line object; 0 for others.
    pub fn half_width(&self, i: usize) -> f64 {
        self.items[i].half_width
    }

    /// Length of the centre line, mm on paper; 0 for areas and points.
    pub fn length(&self, i: usize) -> f64 {
        self.items[i].length
    }
}

/// The area a stroke along `path` of half width `half` covers, ends cut straight. A closed path
/// runs on over its first segment, so that its start is joined like every other corner.
fn stroke_area(path: &[Pt], closed: bool, half: f64) -> MultiPolygon<f64> {
    let mut coords: Vec<Coord<f64>> = path.iter().map(|&(x, y)| Coord { x, y }).collect();
    if closed && coords.len() > 2 {
        if coords.first() != coords.last() {
            coords.push(coords[0]);
        }
        coords.push(coords[1]);
    }
    LineString(coords).buffer_with_style(BufferStyle::new(half).line_cap(LineCap::Butt))
}

/// The union of `shapes`, merged pairwise.
fn union_all(mut shapes: Vec<MultiPolygon<f64>>) -> MultiPolygon<f64> {
    while shapes.len() > 1 {
        shapes = shapes
            .chunks(2)
            .map(|pair| match pair {
                [a, b] => a.union(b),
                [a] => a.clone(),
                _ => unreachable!("chunks of two"),
            })
            .collect();
    }
    shapes
        .pop()
        .unwrap_or_else(|| MultiPolygon::new(Vec::new()))
}

fn footprint(object: &MapObject, symbols: &RenderSymbols, classes: &Classes) -> Footprint {
    let class = classes.class(object.symbol_id);
    let drawn = primitives(object, symbols);
    let is_line = matches!(object.kind, MapObjectKind::Path) && classes.is_line(object.symbol_id);
    let pieces: Vec<Part> = if is_line {
        parts(&object.coords)
            .into_iter()
            .filter(|p| p.points.len() >= 2)
            .collect()
    } else {
        Vec::new()
    };
    let centre = MultiLineString(
        pieces
            .iter()
            .map(|p| p.points.iter().map(|&(x, y)| Coord { x, y }).collect())
            .collect(),
    );
    let mut half_width: f64 = 0.0;
    let mut shapes = Vec::new();
    for primitive in &drawn {
        match &primitive.shape {
            Shape::Stroke {
                path,
                closed,
                width,
                ..
            } => {
                let half = width / 2.0;
                if is_line
                    && half > half_width
                    && path.iter().all(|&(x, y)| {
                        Euclidean.distance(&centre, &Point::new(x, y)) <= ON_LINE_MM.0
                    })
                {
                    half_width = half;
                }
                shapes.push(stroke_area(path, *closed, half));
            }
            Shape::Fill { rings } => {
                let mut rings = rings.iter().filter(|r| r.len() > 2).map(|r| {
                    LineString(r.iter().map(|&(x, y)| Coord { x, y }).collect::<Vec<_>>())
                });
                if let Some(exterior) = rings.next() {
                    // Even-odd, as the renderer fills: a union resolves the rings.
                    let fill = Polygon::new(exterior, rings.collect());
                    shapes.push(fill.union(&MultiPolygon::new(Vec::new())));
                }
            }
            Shape::Text { .. } => {}
        }
    }
    if half_width > 0.0 {
        // The centre line closes the gaps between the dashes.
        for part in &pieces {
            shapes.push(stroke_area(&part.points, part.closed, half_width));
        }
    }
    let footprint = union_all(shapes);
    let length = centre.iter().map(|l| Euclidean.length(l)).sum();
    let bounds = footprint.bounding_rect();
    Footprint {
        class,
        footprint,
        centre,
        half_width,
        length,
        bounds,
    }
}

/// The rank of a class: where two meet, the higher one stays.
pub fn rank(class: Class) -> u8 {
    use Class::*;
    match class {
        Building => 9,
        WaterArea | BankLine => 8,
        Railway => 7,
        Road => 6,
        Path => 5,
        Watercourse | Stairway => 4,
        Barrier | Cliff => 3,
        EarthBank => 2,
        Contour => 1,
        Point | OtherArea | Other => 0,
    }
}

/// How symbols of the classes `a` and `b` may lie to each other; symmetric.
pub fn relation(a: Class, b: Class) -> Relation {
    use Class::*;
    match (a, b) {
        (OtherArea | Other, _) | (_, OtherArea | Other) => Relation::Free,
        // Contours run through buildings (ISSprOM 2019-2, 101): only landforms keep them apart.
        (Contour, EarthBank | Cliff) | (EarthBank | Cliff, Contour) => Relation::Apart,
        (Contour, _) | (_, Contour) => Relation::Free,
        (Road | Path | Railway | Stairway, Road | Path | Railway | Stairway) => Relation::Joined,
        (Watercourse, Watercourse | WaterArea | BankLine) | (WaterArea | BankLine, Watercourse) => {
            Relation::Joined
        }
        (WaterArea, BankLine) | (BankLine, WaterArea) => Relation::Free,
        // Bridges, and a network is never cut by a building: at forest scale a road at its
        // minimum width touches the houses along it.
        (Road | Path | Railway, WaterArea | BankLine | Building)
        | (WaterArea | BankLine | Building, Road | Path | Railway) => Relation::Free,
        // A building stands on the shore or over the water like a bridge: both are drawn, the
        // water under the building's outline.
        (Building, WaterArea | BankLine) | (WaterArea | BankLine, Building) => Relation::Free,
        // ISSprOM 2019-2, 532: a stairway between impassable objects may drop its border lines,
        // so a railing, wall or fence along a stair is drawn with it.
        (Barrier, Stairway) | (Stairway, Barrier) => Relation::Free,
        (Building, Building) | (WaterArea, WaterArea) | (BankLine, BankLine) | (Cliff, Cliff) => {
            Relation::Free
        }
        _ => Relation::Apart,
    }
}

/// The gap between two line symbols on the sheet of a map of `kind` at `scale_denominator`.
pub fn gap(kind: MapKind, scale_denominator: u32) -> PaperMm {
    LINE_GAP_MM.on_paper(SymbolScale::new(kind, scale_denominator))
}

fn mtbo_gap(symbols: &SymbolSet) -> Option<PaperMm> {
    symbols
        .is_mtbo()
        .then(|| PaperMm(0.5 * symbols.enlargement()))
}

pub(super) fn gap_for(symbols: &SymbolSet, kind: MapKind, scale: u32) -> PaperMm {
    mtbo_gap(symbols).unwrap_or_else(|| gap(kind, scale))
}

/// Where the drawn symbols of `footprints` come too close: at most one [`Conflict`] per pair, in
/// the order of the pairs.
pub fn conflicts(footprints: &Footprints, kind: MapKind, scale_denominator: u32) -> Vec<Conflict> {
    conflicts_where(footprints, kind, scale_denominator, |_| true)
}

/// The conflicts of [`conflicts`] of the pairs whose [`relation`] `keep` holds; the others are
/// not measured.
pub fn conflicts_where(
    footprints: &Footprints,
    kind: MapKind,
    scale_denominator: u32,
    keep: impl Fn(Relation) -> bool,
) -> Vec<Conflict> {
    let gap = footprints.gap(kind, scale_denominator).0;
    let items = &footprints.items;
    // The verdict on a pair is a function of its two outlines, so the pairs are measured side
    // by side; the order of the result is the order of the pairs.
    let kept: Vec<(usize, usize)> = pairs(items, gap)
        .into_iter()
        .filter(|&(a, b)| keep(relation(items[a].class, items[b].class)))
        .collect();
    kept.into_par_iter()
        .filter_map(|(a, b)| pair_conflict(items, a, b, gap))
        .collect()
}

/// Building pairs with a visible gap narrower than the 1 mm ISMTBOM passage minimum.
pub(super) fn mtbo_building_gaps(footprints: &Footprints, minimum: PaperMm) -> usize {
    let buildings = &footprints.items;
    pairs(buildings, minimum.0)
        .into_iter()
        .filter(|&(a, b)| {
            let distance = Euclidean.distance(&buildings[a].footprint, &buildings[b].footprint);
            distance > TOLERANCE_MM.0 && distance < minimum.0 - TOLERANCE_MM.0
        })
        .count()
}

/// The pairs `a` < `b` of `items` whose bounding boxes, grown by the gap, share a cell of a
/// uniform grid, sorted.
fn pairs(items: &[Arc<Footprint>], gap: f64) -> Vec<(usize, usize)> {
    let cell = |v: f64| (v / CELL_MM.0).floor() as i64;
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        if matches!(item.class, Class::OtherArea | Class::Other) {
            continue;
        }
        let Some(b) = item.bounds else { continue };
        for x in cell(b.min().x - gap)..=cell(b.max().x + gap) {
            for y in cell(b.min().y - gap)..=cell(b.max().y + gap) {
                grid.entry((x, y)).or_default().push(i);
            }
        }
    }
    let mut pairs: Vec<(usize, usize)> = grid
        .values()
        .flat_map(|ids| {
            ids.iter()
                .enumerate()
                .flat_map(|(k, &a)| ids[k + 1..].iter().map(move |&b| (a.min(b), a.max(b))))
        })
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// [`conflicts`] for a caller that measures one set again and again while a few of its objects
/// change: the verdict on each pair is kept until one of the two objects is
/// [`forgotten`](Self::forget), so only the pairs of what changed are measured again. The
/// result is the one [`conflicts`] gives.
///
/// The memo keys each verdict by the indices of the two objects, so the caller must keep two
/// promises between calls: the indices name the same objects (nothing is inserted, removed or
/// reordered), and every object drawn anew, moved or changed is passed to
/// [`forget`](Self::forget) before the next call. Each verdict is a function of the two
/// footprints alone, so nothing else makes one stale.
#[derive(Default)]
pub(crate) struct PairMemo {
    verdicts: HashMap<(usize, usize), Option<Conflict>>,
}

impl PairMemo {
    /// The conflicts of `footprints` of the pairs whose [`relation`] `keep` holds, as
    /// [`conflicts_where`] finds them.
    pub(crate) fn conflicts_where(
        &mut self,
        footprints: &Footprints,
        kind: MapKind,
        scale_denominator: u32,
        keep: impl Fn(Relation) -> bool,
    ) -> Vec<Conflict> {
        let gap = footprints.gap(kind, scale_denominator).0;
        let items = &footprints.items;
        let kept: Vec<(usize, usize)> = pairs(items, gap)
            .into_iter()
            .filter(|&(a, b)| keep(relation(items[a].class, items[b].class)))
            .collect();
        // The pairs without a verdict are measured side by side.
        let measured: Vec<((usize, usize), Option<Conflict>)> = kept
            .par_iter()
            .filter(|pair| !self.verdicts.contains_key(pair))
            .map(|&(a, b)| ((a, b), pair_conflict(items, a, b, gap)))
            .collect();
        self.verdicts.extend(measured);
        kept.iter()
            .filter_map(|pair| self.verdicts[pair].clone())
            .collect()
    }

    /// The objects have new indices: `places[i]` is the new index of the object that had the
    /// index `i`, `None` for one that is gone. The objects that stay keep their order. The
    /// verdicts on the pairs of those that stay are kept; an object that is new at an index
    /// has none.
    pub(crate) fn moved(&mut self, places: &[Option<usize>]) {
        let place = |i: usize| places.get(i).copied().flatten();
        self.verdicts = std::mem::take(&mut self.verdicts)
            .into_iter()
            .filter_map(|((a, b), verdict)| {
                let (new_a, new_b) = (place(a)?, place(b)?);
                let verdict = verdict.map(|conflict| Conflict {
                    loser: if conflict.loser == a { new_a } else { new_b },
                    winner: if conflict.winner == a { new_a } else { new_b },
                    ..conflict
                });
                Some(((new_a, new_b), verdict))
            })
            .collect();
    }

    /// The objects `changed` are drawn anew: their pairs are measured again.
    pub(crate) fn forget(&mut self, changed: &std::collections::BTreeSet<usize>) {
        if !changed.is_empty() {
            self.verdicts
                .retain(|(a, b), _| !changed.contains(a) && !changed.contains(b));
        }
    }
}

/// The conflicts of the object `i` with every other object of `footprints`, as [`conflicts`]
/// finds them, in the order of the other objects.
pub fn conflicts_of(
    footprints: &Footprints,
    i: usize,
    kind: MapKind,
    scale_denominator: u32,
) -> Vec<Conflict> {
    let gap = footprints.gap(kind, scale_denominator).0;
    let items = &footprints.items;
    if matches!(items[i].class, Class::OtherArea | Class::Other) {
        return Vec::new();
    }
    (0..items.len())
        .filter(|&j| j != i && !matches!(items[j].class, Class::OtherArea | Class::Other))
        .filter_map(|j| pair_conflict(items, i.min(j), i.max(j), gap))
        .collect()
}

/// The conflict of the objects `i` and `j` of `footprints` as [`conflicts_of`] finds it for the
/// object 0 of a set that holds `i` first and `j` later: the object 0 of the result is `i`, the
/// object 1 is `j`.
pub fn conflict_of_first(
    footprints: &Footprints,
    i: usize,
    j: usize,
    kind: MapKind,
    scale_denominator: u32,
) -> Option<Conflict> {
    let gap = footprints.gap(kind, scale_denominator).0;
    let items = [
        Arc::clone(&footprints.items[i]),
        Arc::clone(&footprints.items[j]),
    ];
    if items
        .iter()
        .any(|item| matches!(item.class, Class::OtherArea | Class::Other))
    {
        return None;
    }
    pair_conflict(&items, 0, 1, gap)
}

/// The conflict of the pair `a` < `b` of `items`, if any.
fn pair_conflict(items: &[Arc<Footprint>], a: usize, b: usize, gap: f64) -> Option<Conflict> {
    let (fa, fb) = (&items[a], &items[b]);
    if relation(fa.class, fb.class) == Relation::Free {
        return None;
    }
    let (ba, bb) = (fa.bounds?, fb.bounds?);
    if ba.min().x - gap > bb.max().x
        || bb.min().x - gap > ba.max().x
        || ba.min().y - gap > bb.max().y
        || bb.min().y - gap > ba.max().y
    {
        return None;
    }
    // The lower rank gives way; of the same rank the shorter, of the same length (within the
    // tolerance) the later.
    let b_loses = match rank(fb.class).cmp(&rank(fa.class)) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Greater => false,
        std::cmp::Ordering::Equal => fb.length <= fa.length + TOLERANCE_MM.0,
    };
    let (loser, winner) = if b_loses { (b, a) } else { (a, b) };
    let (grade, length) = measure(&items[loser], &items[winner], gap)?;
    Some(Conflict {
        loser,
        winner,
        classes: (items[loser].class, items[winner].class),
        grade,
        length: PaperMm(length),
    })
}

/// The footprint of `winner` cut to the surroundings of `loser`, as far as the measure reaches;
/// `None` when nothing of it is there.
fn local(loser: &Footprint, winner: &Footprint, gap: f64) -> Option<MultiPolygon<f64>> {
    let bounds = loser.bounds?;
    let grow = loser.half_width + gap + LOCAL_MARGIN_MM.0;
    let around = Rect::new(
        Coord {
            x: bounds.min().x - grow,
            y: bounds.min().y - grow,
        },
        Coord {
            x: bounds.max().x + grow,
            y: bounds.max().y + grow,
        },
    )
    .to_polygon();
    let other = winner.footprint.intersection(&around);
    (!other.0.is_empty()).then_some(other)
}

/// The discs round the places where the centre lines of `loser` and `winner` cross or meet: the
/// drawing joins them there as it must.
fn crossings(loser: &Footprint, winner: &Footprint, gap: f64) -> Vec<MultiPolygon<f64>> {
    let radius = loser.half_width + winner.half_width + gap;
    let mut discs: Vec<MultiPolygon<f64>> = meeting_points(&loser.centre, &winner.centre)
        .into_iter()
        .map(|c| Point(c).buffer(radius))
        .collect();
    discs.extend(
        shared_ends(&loser.centre, &winner.centre, radius)
            .into_iter()
            .map(|(c, reach)| Point(c).buffer(reach)),
    );
    discs
}

/// The conflict of `loser` with `winner`, if any: its grade and length (mm on paper). A pair
/// yields at most one conflict. A line is judged over its whole zone (overlap and gap together),
/// so that a centre line that runs through ticks, in and out of the overlap in pieces shorter
/// than [`MIN_CONFLICT`], is not lost; it is an overlap when its stretches inside the overlap
/// zone alone reach [`MIN_CONFLICT`].
fn measure(loser: &Footprint, winner: &Footprint, gap: f64) -> Option<(Grade, f64)> {
    let other = local(loser, winner, gap)?;
    let grown = |by: f64| other.buffer(by);
    if loser.centre.0.is_empty() || loser.length <= 0.0 {
        // An area or a point: does its footprint reach into the other, or closer than the gap?
        if grown(-TOLERANCE_MM.0).intersects(&loser.footprint) {
            return Some((Grade::Overlap, 0.0));
        }
        let near = grown(gap - TOLERANCE_MM.0).intersects(&loser.footprint);
        return near.then_some((Grade::Gap, 0.0));
    }
    let overlap_zone = grown(loser.half_width - TOLERANCE_MM.0);
    let gap_zone = grown(loser.half_width + gap - TOLERANCE_MM.0);
    let crossings = crossings(loser, winner, gap);
    let centre = if crossings.is_empty() {
        loser.centre.clone()
    } else {
        union_all(crossings).clip(&loser.centre, true)
    };
    let whole = counted(&gap_zone.clip(&centre, false))?;
    let grade = match counted(&overlap_zone.clip(&centre, false)) {
        Some(_) => Grade::Overlap,
        None => Grade::Gap,
    };
    Some((grade, whole))
}

/// The length of the centre line of the line `loser` (mm on paper) in the zones of all `winners`
/// together, each zone as `measure` draws it (the winner's footprint grown by the loser's half
/// width and the gap, without the discs where the centre lines cross): a stretch near two winners
/// counts once. Stretches below [`MIN_CONFLICT`] do not count; 0 for areas and points.
pub fn length_in_zones(
    footprints: &Footprints,
    loser: usize,
    winners: &[usize],
    kind: MapKind,
    scale_denominator: u32,
) -> f64 {
    let gap = footprints.gap(kind, scale_denominator).0;
    let items = &footprints.items;
    let lose = &items[loser];
    if lose.centre.0.is_empty() || lose.length <= 0.0 {
        return 0.0;
    }
    let zones: Vec<MultiPolygon<f64>> = winners
        .iter()
        .filter_map(|&w| {
            let winner = &items[w];
            let zone = local(lose, winner, gap)?.buffer(lose.half_width + gap - TOLERANCE_MM.0);
            let crossings = crossings(lose, winner, gap);
            Some(if crossings.is_empty() {
                zone
            } else {
                zone.difference(&union_all(crossings))
            })
        })
        .collect();
    if zones.is_empty() {
        return 0.0;
    }
    counted(&union_all(zones).clip(&lose.centre, false)).unwrap_or(0.0)
}

/// The total length of the stretches of `pieces` from [`MIN_CONFLICT`] on, if any.
fn counted(pieces: &MultiLineString<f64>) -> Option<f64> {
    let total: f64 = stretches(pieces)
        .into_iter()
        .filter(|&l| l > MIN_CONFLICT.0 + TOLERANCE_MM.0)
        .sum();
    (total > 0.0).then_some(total)
}

/// The lengths of the stretches `pieces` form: pieces that share an end are one stretch.
fn stretches(pieces: &MultiLineString<f64>) -> Vec<f64> {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let key = |c: &Coord<f64>| ((c.x * 1e6).round() as i64, (c.y * 1e6).round() as i64);
    let mut parent: Vec<usize> = (0..pieces.0.len()).collect();
    let mut ends: HashMap<(i64, i64), usize> = HashMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        for end in [piece.0.first(), piece.0.last()].into_iter().flatten() {
            let other = *ends.entry(key(end)).or_insert(i);
            let (a, b) = (root(&mut parent, i), root(&mut parent, other));
            parent[a] = b;
        }
    }
    let mut lengths: HashMap<usize, f64> = HashMap::new();
    for (i, piece) in pieces.iter().enumerate() {
        *lengths.entry(root(&mut parent, i)).or_default() += Euclidean.length(piece);
    }
    let mut lengths: Vec<f64> = lengths.into_values().collect();
    lengths.sort_by(f64::total_cmp);
    lengths
}

/// The points where an end of the one centre line lies on the other: a junction of two ways.
/// Their footprints overlap or come too close along the first stretch, until the lines have
/// parted by `separation`; that stretch belongs to the junction as drawn, it is no conflict.
/// Each point comes with the reach of the stretch: the distance at which lines that leave on one
/// side have parted, for at most 20° of angle (3 times `separation`), so that a long parallel
/// run that happens to start at a junction still counts.
fn shared_ends(
    a: &MultiLineString<f64>,
    b: &MultiLineString<f64>,
    separation: f64,
) -> Vec<(Coord<f64>, f64)> {
    let mut found = Vec::new();
    ends_on(a, b, separation, &mut found);
    ends_on(b, a, separation, &mut found);
    found
}

/// The ends of `from` that lie on `on`, see [`shared_ends`].
fn ends_on(
    from: &MultiLineString<f64>,
    on: &MultiLineString<f64>,
    separation: f64,
    found: &mut Vec<(Coord<f64>, f64)>,
) {
    for line in from {
        let points = &line.0;
        let mut ends = Vec::new();
        if let [first, second, ..] = points.as_slice() {
            ends.push((*first, *second - *first));
        }
        if let [.., second, last] = points.as_slice() {
            ends.push((*last, *second - *last));
        }
        for (at, da) in ends {
            for segment in on.iter().flat_map(|l| l.lines()) {
                if Euclidean.distance(&segment, &Point(at)) > SAME_POINT_MM.0 {
                    continue;
                }
                // The directions in which the other line leaves the point.
                let leaves = |to: Coord<f64>| (to - at).x.hypot((to - at).y) > SAME_POINT_MM.0;
                let mut directions = Vec::new();
                if leaves(segment.end) {
                    directions.push(segment.end - at);
                }
                if leaves(segment.start) {
                    directions.push(segment.start - at);
                }
                // An end in the middle of a segment is a junction from 20° on; flatter, the lines
                // run side by side.
                let inside = directions.len() == 2;
                for db in directions {
                    let lengths = (da.x.hypot(da.y)) * (db.x.hypot(db.y));
                    if lengths <= 0.0 {
                        continue;
                    }
                    let cos = ((da.x * db.x + da.y * db.y) / lengths).clamp(-1.0, 1.0);
                    let sin = (1.0 - cos * cos).sqrt();
                    if inside && sin < MIN_CROSSING_SIN {
                        continue;
                    }
                    // Lines that leave in opposite directions part at once: the footprints
                    // need no more than `separation`.
                    let reach = if cos > 0.0 {
                        separation / sin.max(MIN_FORK_SIN)
                    } else {
                        separation
                    };
                    found.push((at, reach));
                }
            }
        }
    }
}

/// The points where the centre lines `a` and `b` cross or meet at [`MIN_CROSSING_DEG`] or more;
/// lines that run on each other or meet flatter do not meet there: they run side by side.
pub fn meeting_points(a: &MultiLineString<f64>, b: &MultiLineString<f64>) -> Vec<Coord<f64>> {
    let (Some(frame_a), Some(frame_b)) = (a.bounding_rect(), b.bounding_rect()) else {
        return Vec::new();
    };
    let near = |line: &Line<f64>, frame: &Rect<f64>| line.bounding_rect().intersects(frame);
    let lines_b: Vec<Line<f64>> = b
        .iter()
        .flat_map(|l| l.lines())
        .filter(|l| near(l, &frame_a))
        .collect();
    let mut points = Vec::new();
    for la in a
        .iter()
        .flat_map(|l| l.lines())
        .filter(|l| near(l, &frame_b))
    {
        for &lb in &lines_b {
            let (da, db) = (la.delta(), lb.delta());
            let cross = da.x * db.y - da.y * db.x;
            // sin² of the angle between the two segments, without a library function.
            let lengths2 = (da.x * da.x + da.y * da.y) * (db.x * db.x + db.y * db.y);
            if cross * cross < MIN_CROSSING_SIN * MIN_CROSSING_SIN * lengths2 {
                continue;
            }
            if let Some(LineIntersection::SinglePoint { intersection, .. }) =
                line_intersection(la, lb)
            {
                points.push(intersection);
            }
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omap::{MapCoord, MapObjectKind, closed_ring};

    /// The scale of the tests: a forest map at 1:10 000, symbols at 150 %.
    const SCALE: u32 = 10_000;

    fn isom() -> SymbolSet {
        SymbolSet::isom_2017_2(MapKind::Forest.symbol_enlargement(SCALE))
    }

    fn at((x, y): (f64, f64)) -> MapCoord {
        MapCoord::new((x * 1000.0).round() as i32, (y * 1000.0).round() as i32)
    }

    /// A line `code` through `points` (paper mm, y down).
    fn line(set: &SymbolSet, code: &str, points: &[(f64, f64)]) -> MapObject {
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Path,
            coords: points.iter().map(|&p| at(p)).collect(),
            tags: Vec::new(),
        }
    }

    /// An area `code`: the rectangle from `min` to `max` (paper mm).
    fn area(set: &SymbolSet, code: &str, min: (f64, f64), max: (f64, f64)) -> MapObject {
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

    fn point(set: &SymbolSet, code: &str, p: (f64, f64)) -> MapObject {
        MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Point { rotation_rad: 0.0 },
            coords: vec![at(p)],
            tags: Vec::new(),
        }
    }

    fn measure(set: &SymbolSet, objects: &[MapObject]) -> Vec<Conflict> {
        let objects: Vec<&MapObject> = objects.iter().collect();
        conflicts(&Footprints::of(&objects, set), MapKind::Forest, SCALE)
    }

    fn half_width(set: &SymbolSet, code: &str) -> f64 {
        let object = line(set, code, &[(0.0, 0.0), (10.0, 0.0)]);
        Footprints::of(&[&object], set).half_width(0)
    }

    #[test]
    fn a_stroke_of_a_symbol_that_is_no_line_gives_no_half_width() {
        // The power line is drawn with a stroke along its path, but is not a line of the classes.
        assert_eq!(half_width(&isom(), "511"), 0.0);
    }

    #[test]
    fn an_earth_bank_on_a_ditch_is_an_overlap() {
        let set = isom();
        let objects = [
            line(&set, "306", &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, "104", &[(0.0, 0.2), (20.0, 0.2)]),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].loser, found[0].winner), (1, 0));
        assert_eq!(found[0].classes, (Class::EarthBank, Class::Watercourse));
        assert_eq!(found[0].grade, Grade::Overlap);
        assert!((found[0].length.0 - 20.0).abs() < 1.0, "{found:?}");
    }

    #[test]
    fn a_stretch_near_two_winners_counts_once() {
        // A fence between two paths that run along its first 12 mm on both sides: each pair
        // measures 12 mm, the two together 12 mm, not 24.
        let set = isom();
        let objects = [
            line(&set, "518", &[(0.0, 0.0), (30.0, 0.0)]),
            line(&set, "505", &[(-10.0, 0.3), (12.0, 0.3)]),
            line(&set, "505", &[(-10.0, -0.3), (12.0, -0.3)]),
        ];
        let refs: Vec<&MapObject> = objects.iter().collect();
        let footprints = Footprints::of(&refs, &set);
        let found: Vec<Conflict> = conflicts(&footprints, MapKind::Forest, SCALE)
            .into_iter()
            .filter(|c| c.loser == 0)
            .collect();
        assert_eq!(found.len(), 2, "{found:?}");
        let sum: f64 = found.iter().map(|c| c.length.0).sum();
        let union = length_in_zones(&footprints, 0, &[1, 2], MapKind::Forest, SCALE);
        assert!((sum - 2.0 * union).abs() < 0.1, "{sum} {union}");
        assert!((union - 12.5).abs() < 1.0, "{union}");
    }

    #[test]
    fn an_earth_bank_beside_a_ditch_is_a_gap() {
        let set = isom();
        let reach = half_width(&set, "306") + half_width(&set, "104");
        let beside = |apart: f64| {
            let y = reach + apart;
            measure(
                &set,
                &[
                    line(&set, "306", &[(0.0, 0.0), (20.0, 0.0)]),
                    line(&set, "104", &[(0.0, y), (20.0, y)]),
                ],
            )
        };
        let found = beside(0.1);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].loser, 1);
        assert_eq!(found[0].grade, Grade::Gap);
        assert!((found[0].length.0 - 20.0).abs() < 1.0, "{found:?}");
        assert_eq!(beside(1.0), Vec::new());
    }

    #[test]
    fn two_paths_that_cross_are_no_conflict() {
        let set = isom();
        let objects = [
            line(&set, "505", &[(0.0, 10.0), (20.0, 10.0)]),
            line(&set, "505", &[(10.0, 0.0), (10.0, 20.0)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    /// A path that leaves the point (0, 0) towards (`len`, 0) and one at `deg` degrees to it.
    fn fork(set: &SymbolSet, deg: f64, len: f64) -> [MapObject; 2] {
        let rad = deg.to_radians();
        [
            line(set, "505", &[(0.0, 0.0), (len, 0.0)]),
            line(
                set,
                "505",
                &[(0.0, 0.0), (len * rad.cos(), len * rad.sin())],
            ),
        ]
    }

    #[test]
    fn the_first_stretch_of_a_fork_is_part_of_the_junction() {
        let set = isom();
        // 22°: the footprints touch for a short stretch only, which the junction explains.
        assert_eq!(measure(&set, &fork(&set, 22.0, 12.0)), Vec::new());
    }

    #[test]
    fn a_long_run_that_starts_at_a_fork_still_counts() {
        let set = isom();
        let found = measure(&set, &fork(&set, 2.0, 30.0));
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].length.0 > 10.0, "{found:?}");
    }

    /// Two paths that cross at `deg` degrees in (10, 0), each 20 mm long.
    fn crossing(set: &SymbolSet, deg: f64) -> [MapObject; 2] {
        let rad = deg.to_radians();
        let (dx, dy) = (10.0 * rad.cos(), 10.0 * rad.sin());
        [
            line(set, "505", &[(0.0, 0.0), (20.0, 0.0)]),
            line(set, "505", &[(10.0 - dx, -dy), (10.0 + dx, dy)]),
        ]
    }

    #[test]
    fn paths_that_cross_at_a_flat_angle_are_no_conflict() {
        let set = isom();
        // 25°: the footprints overlap for a long stretch round the crossing, which the drawing
        // joins there as it must: the whole disc round the crossing is no conflict.
        assert_eq!(measure(&set, &crossing(&set, 25.0)), Vec::new());
    }

    /// A path through the junction `at` and one that ends there at `deg` degrees to it, both moved
    /// by `turn` degrees and `by`; with `reversed` the second one runs towards the junction.
    fn junction(
        set: &SymbolSet,
        deg: f64,
        turn: f64,
        by: (f64, f64),
        reversed: bool,
    ) -> [MapObject; 2] {
        let place = |(x, y): (f64, f64)| {
            let (sin, cos) = turn.to_radians().sin_cos();
            (by.0 + x * cos - y * sin, by.1 + x * sin + y * cos)
        };
        let rad = deg.to_radians();
        let mut branch = [(10.0, 0.0), (10.0 + 10.0 * rad.cos(), 10.0 * rad.sin())].map(place);
        if reversed {
            branch.reverse();
        }
        [
            line(set, "505", &[place((0.0, 0.0)), place((20.0, 0.0))]),
            line(set, "505", &branch),
        ]
    }

    #[test]
    fn a_flat_junction_in_the_middle_of_a_path_is_part_of_the_junction() {
        let set = isom();
        // 21°: from 20° on an end in the middle of a segment is a junction, not a run beside it;
        // wherever the junction lies and whichever way the branch runs. 159° is the same junction
        // seen from the other leg of the path.
        for deg in [21.0, 159.0] {
            for (turn, by) in [
                (0.0, (0.0, 0.0)),
                (37.0, (5.0, 7.0)),
                (-120.0, (30.0, 40.0)),
            ] {
                for reversed in [false, true] {
                    let objects = junction(&set, deg, turn, by, reversed);
                    assert_eq!(
                        measure(&set, &objects),
                        Vec::new(),
                        "{deg}°, turn {turn}, by {by:?}, reversed {reversed}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_fork_at_a_corner_of_the_other_path_is_part_of_the_junction() {
        let set = isom();
        // The branch leaves the corner of a path at 16° to its second leg; the leg that ends in the
        // corner does not count as a direction, so the junction keeps its disc.
        let place = |(x, y): (f64, f64)| {
            let (sin, cos) = 37.0_f64.to_radians().sin_cos();
            (5.0 + x * cos - y * sin, 7.0 + x * sin + y * cos)
        };
        let rad = 16.0_f64.to_radians();
        let objects = [
            line(
                &set,
                "505",
                &[place((0.0, 0.0)), place((10.0, 0.0)), place((20.0, 0.0))],
            ),
            line(
                &set,
                "505",
                &[
                    place((10.0, 0.0)),
                    place((10.0 + 10.0 * rad.cos(), 10.0 * rad.sin())),
                ],
            ),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn an_end_one_map_unit_off_the_path_still_is_the_junction() {
        let set = isom();
        // The end lies 0.001 mm beside the other line: the same point (a map unit is 0.001 mm).
        let rad = 21.0_f64.to_radians();
        let objects = [
            line(&set, "505", &[(0.0, 0.0), (20.0, 0.0)]),
            line(
                &set,
                "505",
                &[(10.0, 0.001), (10.0 + 10.0 * rad.cos(), 10.0 * rad.sin())],
            ),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_fork_flatter_than_20_degrees_is_measured_as_if_it_parted_at_20() {
        let set = isom();
        // 16°: lines that leave the point in one direction need the gap over sin 20° to part.
        assert_eq!(measure(&set, &fork(&set, 16.0, 30.0)), Vec::new());
    }

    #[test]
    fn a_line_that_goes_on_is_no_fork() {
        let set = isom();
        // Two lines that end at one point and leave it in opposite directions are one way; a
        // third beside the first, from the same point, would be the fork.
        let objects = [
            line(&set, "505", &[(0.0, 0.0), (10.0, 0.0)]),
            line(&set, "505", &[(0.0, 0.0), (-10.0, 0.0)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn two_paths_side_by_side_are() {
        let set = isom();
        let objects = [
            line(&set, "505", &[(0.0, 0.0), (10.0, 0.0)]),
            line(&set, "505", &[(-1.0, 0.3), (11.0, 0.3)]),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        // Of the same rank the shorter gives way.
        assert_eq!((found[0].loser, found[0].winner), (0, 1));
        assert_eq!(found[0].classes, (Class::Path, Class::Path));
        assert!((found[0].length.0 - 10.0).abs() < 1.0, "{found:?}");
    }

    #[test]
    fn a_dashed_path_has_no_holes() {
        let set = isom();
        let objects = [
            line(&set, "505", &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, "518", &[(5.0, 0.0), (15.0, 0.0)]),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].loser, found[0].winner), (1, 0));
        assert_eq!(found[0].classes, (Class::Barrier, Class::Path));
        assert!((found[0].length.0 - 10.0).abs() < 1.0, "{found:?}");
    }

    #[test]
    fn a_path_over_water_is_free() {
        let set = isom();
        let objects = [
            area(&set, "301", (5.0, 0.0), (15.0, 10.0)),
            line(&set, "505", &[(0.0, 5.0), (20.0, 5.0)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_contour_under_a_path_is_free() {
        let set = isom();
        let objects = [
            line(&set, "505", &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, "101", &[(0.0, 0.1), (20.0, 0.1)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_contour_through_a_building_is_free() {
        // ISSprOM 2019-2, 101: contours run through all symbols, also Building (521).
        let set = isom();
        let objects = [
            area(&set, "521", (5.0, 0.0), (15.0, 10.0)),
            line(&set, "101", &[(0.0, 5.0), (20.0, 5.0)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_contour_on_an_earth_bank_is_an_overlap() {
        let set = isom();
        let objects = [
            line(&set, "104", &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, "101", &[(0.0, 0.1), (20.0, 0.1)]),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].classes, (Class::Contour, Class::EarthBank));
        assert_eq!(found[0].grade, Grade::Overlap);
    }

    #[test]
    fn a_line_through_the_ticks_of_an_earth_bank_is_one_conflict() {
        // The ticks of the 104 point to +y, 0.75 mm apart. A contour along them lies in the
        // overlap zone of each tick and in the gap zone between them, in pieces shorter than
        // 1 mm: judged over the whole zone it is one conflict along its whole length. (A ditch or
        // a path outranks the bank, so there the bank's centre line is measured instead.)
        let set = isom();
        let objects = [
            line(&set, "104", &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, "101", &[(2.0, 0.37), (18.0, 0.37)]),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].loser, found[0].winner), (1, 0));
        assert_eq!(found[0].classes, (Class::Contour, Class::EarthBank));
        assert!((found[0].length.0 - 16.0).abs() < 1.0, "{found:?}");
    }

    #[test]
    fn lengths_within_the_tolerance_are_equal() {
        // The later path is longer by one map unit: of equals the later gives way.
        let set = isom();
        let objects = [
            line(&set, "505", &[(0.0, 0.0), (10.0, 0.0)]),
            line(&set, "505", &[(0.0, 0.3), (10.001, 0.3)]),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].loser, found[0].winner), (1, 0));
    }

    #[test]
    fn a_fence_zigzagging_along_a_path_is_one_conflict() {
        // Two digitisations of one feature: the fence crosses the path every 2 mm at under 6°.
        let set = isom();
        let zigzag: Vec<(f64, f64)> = (0..=10)
            .map(|k| (2.0 * f64::from(k), if k % 2 == 0 { -0.1 } else { 0.1 }))
            .collect();
        let objects = [
            line(&set, "505", &[(-5.0, 0.0), (25.0, 0.0)]),
            line(&set, "518", &zigzag),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].loser, found[0].winner), (1, 0));
        assert_eq!(found[0].grade, Grade::Overlap);
        assert!((found[0].length.0 - 20.0).abs() < 1.0, "{found:?}");
    }

    #[test]
    fn a_ditch_that_crosses_a_path_is_no_conflict() {
        let set = isom();
        let right = [
            line(&set, "505", &[(0.0, 10.0), (20.0, 10.0)]),
            line(&set, "306", &[(10.0, 0.0), (10.0, 20.0)]),
        ];
        assert_eq!(measure(&set, &right), Vec::new());
        let (sin, cos) = 30f64.to_radians().sin_cos();
        let slant = [
            line(&set, "505", &[(0.0, 10.0), (20.0, 10.0)]),
            line(
                &set,
                "306",
                &[
                    (10.0 - 8.0 * cos, 10.0 - 8.0 * sin),
                    (10.0 + 8.0 * cos, 10.0 + 8.0 * sin),
                ],
            ),
        ];
        assert_eq!(measure(&set, &slant), Vec::new());
    }

    #[test]
    fn a_building_on_the_shore_is_free() {
        // A boathouse over the edge of a lake, a house on a bank line: both are drawn.
        let set = isom();
        let objects = [
            area(&set, "301", (0.0, 0.0), (30.0, 20.0)),
            area(&set, "521", (28.0, 8.0), (32.0, 12.0)),
            line(&set, "301.4", &[(0.0, 30.0), (30.0, 30.0)]),
            area(&set, "521", (10.0, 30.1), (15.0, 35.0)),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_road_along_a_house_is_free() {
        let set = isom();
        let objects = [
            area(&set, "521", (5.0, 0.0), (15.0, 5.0)),
            line(&set, "503", &[(0.0, 5.1), (20.0, 5.1)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_fence_along_a_stair_is_free() {
        let set = isom();
        assert_eq!(relation(Class::Barrier, Class::Stairway), Relation::Free);
        let objects = [
            line(&set, "532", &[(0.0, 0.0), (10.0, 0.0)]),
            line(&set, "518", &[(0.0, 0.3), (10.0, 0.3)]),
            line(&set, "515", &[(0.0, -0.3), (10.0, -0.3)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn row_houses_are_free() {
        let set = isom();
        let objects = [
            area(&set, "521", (0.0, 0.0), (5.0, 5.0)),
            area(&set, "521", (5.0, 0.0), (10.0, 5.0)),
            area(&set, "521", (10.05, 0.0), (15.0, 5.0)),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_path_under_a_canopy_is_free() {
        let set = isom();
        let objects = [
            area(&set, "522", (5.0, 0.0), (15.0, 10.0)),
            line(&set, "505", &[(0.0, 5.0), (20.0, 5.0)]),
        ];
        assert_eq!(measure(&set, &objects), Vec::new());
    }

    #[test]
    fn a_point_on_a_building_is_an_overlap() {
        let set = isom();
        let objects = [
            area(&set, "521", (0.0, 0.0), (10.0, 10.0)),
            point(&set, "526", (5.0, 5.0)),
        ];
        let found = measure(&set, &objects);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].loser, found[0].winner), (1, 0));
        assert_eq!(found[0].classes, (Class::Point, Class::Building));
        assert_eq!(found[0].grade, Grade::Overlap);
        assert_eq!(found[0].length, PaperMm(0.0));
    }

    #[test]
    fn the_verdict_at_the_gap_is_tolerant() {
        let set = isom();
        let gap = gap(MapKind::Forest, SCALE).0;
        // Centre lines this far apart (map units) leave their stroke edges exactly `gap` apart.
        let apart = (half_width(&set, "306") + half_width(&set, "104") + gap) * 1000.0;
        assert!(
            (apart - apart.round()).abs() < 1e-6,
            "{apart}: whole map units"
        );
        let beside = |shift: f64| {
            let y = (apart.round() + shift) / 1000.0;
            measure(
                &set,
                &[
                    line(&set, "306", &[(0.0, 0.0), (20.0, 0.0)]),
                    line(&set, "104", &[(0.0, y), (20.0, y)]),
                ],
            )
        };
        for shift in [-1.0, 0.0, 1.0] {
            assert_eq!(beside(shift), Vec::new(), "shift {shift}");
        }
        // Beyond the tolerance it is a gap again.
        let closer = beside(-3.0);
        assert_eq!(closer.len(), 1, "{closer:?}");
        assert_eq!(closer[0].grade, Grade::Gap);
    }

    #[test]
    fn the_classes_follow_the_aliases() {
        let set = isom();
        let classes = Classes::of(&set);
        let class = |code: &str| classes.class(set.id_for_code(code).unwrap());
        assert_eq!(class("501.8"), Class::Road);
        assert_eq!(class("501.6"), Class::Path);
        let set = SymbolSet::issprom_2019();
        let classes = Classes::of(&set);
        let class = |code: &str| classes.class(set.id_for_code(code).unwrap());
        assert_eq!(class("501.6"), Class::Path);
        assert_eq!(class("501.8"), Class::Path);
        assert_eq!(class("532.6"), Class::Stairway);
        assert_eq!(class("509.1"), Class::Railway);
        assert_eq!(class("301.6"), Class::BankLine);
        assert!(
            classes
                .ids(Class::Path)
                .contains(&set.id_for_code("501.6").unwrap())
        );
    }

    #[test]
    fn a_set_without_the_code_gives_no_conflict() {
        let set = SymbolSet::school_2019();
        let none: Vec<&MapObject> = Vec::new();
        let footprints = Footprints::of(&none, &set);
        assert_eq!(
            conflicts(&footprints, MapKind::Schoolyard, 1000),
            Vec::new()
        );
        let unknown = |symbol_id: u32, x: f64| MapObject {
            symbol_id,
            kind: MapObjectKind::Path,
            coords: vec![at((x, 0.0)), at((x + 10.0, 0.0))],
            tags: Vec::new(),
        };
        let objects = [unknown(9999, 0.0), unknown(9999, 0.0), unknown(9998, 0.1)];
        let objects: Vec<&MapObject> = objects.iter().collect();
        let footprints = Footprints::of(&objects, &set);
        assert_eq!(footprints.class(0), Class::Other);
        assert_eq!(
            conflicts(&footprints, MapKind::Schoolyard, 1000),
            Vec::new()
        );
    }

    #[test]
    fn the_relation_is_symmetric() {
        for a in Class::ALL {
            for b in Class::ALL {
                assert_eq!(relation(a, b), relation(b, a), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_mtbo_gap_is_half_a_millimetre_enlarged_with_the_symbols() {
        let set = SymbolSet::ismtbom_2022(10_000, 1.5);
        assert_eq!(gap_for(&set, MapKind::Forest, 10_000), PaperMm(0.75));
    }

    /// Two buildings side by side, the second `gap` mm right of the first.
    fn buildings_apart(gap: f64) -> Footprints {
        let building = |from: f64, to: f64| {
            let footprint = MultiPolygon::from(Rect::new((from, 0.0), (to, 1.0)).to_polygon());
            Arc::new(Footprint {
                class: Class::Building,
                bounds: footprint.bounding_rect(),
                footprint,
                centre: MultiLineString(Vec::new()),
                half_width: 0.0,
                length: 0.0,
            })
        };
        Footprints {
            items: vec![building(-1.0, 0.0), building(gap, gap + 1.0)],
            mtbo_gap: None,
        }
    }

    #[test]
    fn a_building_gap_counts_between_touching_and_the_passage_minimum() {
        let count =
            |gap: f64, minimum: f64| mtbo_building_gaps(&buildings_apart(gap), PaperMm(minimum));
        // Touching and overlapping walls are no passage.
        assert_eq!(count(0.0, 1.0), 0);
        assert_eq!(count(TOLERANCE_MM.0, 1.0), 0);
        assert_eq!(count(0.5, 1.0), 1);
        // Within the tolerance of the minimum the passage is wide enough.
        assert_eq!(count(0.999, 1.0), 0);
        assert_eq!(count(1.5, 1.0), 0);
        // Exactly the tolerance below the minimum.
        let minimum = 1.0;
        assert_eq!(count(minimum - TOLERANCE_MM.0, minimum), 0);
    }

    #[test]
    fn the_conflicts_of_one_object_are_those_of_the_set_that_name_it() {
        let set = isom();
        let objects = [
            line(&set, "505", &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, "505", &[(0.0, 0.4), (20.0, 0.4)]),
            line(&set, "505", &[(0.0, 30.0), (20.0, 30.0)]),
        ];
        let objects: Vec<&MapObject> = objects.iter().collect();
        let footprints = Footprints::of(&objects, &set);
        let all = conflicts(&footprints, MapKind::Forest, SCALE);
        assert_eq!(all.len(), 1, "{all:?}");
        for i in [0, 1] {
            assert_eq!(conflicts_of(&footprints, i, MapKind::Forest, SCALE), all);
        }
        assert!(conflicts_of(&footprints, 2, MapKind::Forest, SCALE).is_empty());
    }

    /// A step that replaces objects by their pieces shifts every index behind them. The memo
    /// follows: it answers for the new indices what a fresh measure answers, and measures only
    /// the pairs of what is new (GitLab issue 36).
    #[test]
    fn a_memo_follows_objects_that_got_new_indices() {
        let set = isom();
        let symbols = RenderSymbols::from_set(&set);
        let classes = Classes::of(&set);
        // Two pairs of paths side by side, and a path between them in the list that goes.
        let before = [
            line(&set, "505", &[(0.0, 0.0), (20.0, 0.0)]),
            line(&set, "505", &[(0.0, 0.4), (20.0, 0.4)]),
            line(&set, "505", &[(0.0, 60.0), (20.0, 60.0)]),
            line(&set, "505", &[(0.0, 30.0), (25.0, 30.0)]),
            line(&set, "505", &[(0.0, 30.4), (25.0, 30.4)]),
        ];
        let refs: Vec<&MapObject> = before.iter().collect();
        let old = Footprints::of(&refs, &set);
        let mut memo = PairMemo::default();
        let any = |_: Relation| true;
        let first = memo.conflicts_where(&old, MapKind::Forest, SCALE, any);
        assert_eq!(first.len(), 2, "{first:?}");
        let measured = memo.verdicts.len();

        // The object 2 gives way to two pieces, which lie beside nothing.
        let pieces = [
            line(&set, "505", &[(0.0, 60.0), (8.0, 60.0)]),
            line(&set, "505", &[(12.0, 60.0), (20.0, 60.0)]),
        ];
        let mut new = old.pick(&[]);
        let mut places = Vec::new();
        for i in 0..before.len() {
            if i == 2 {
                places.push(None);
                for piece in &pieces {
                    new.push(piece, &symbols, &classes);
                }
            } else {
                places.push(Some(new.push_from(&old, i)));
            }
        }
        assert_eq!(places, [Some(0), Some(1), None, Some(4), Some(5)]);
        memo.moved(&places);
        // The verdicts on the pairs of the four that stay are kept under their new indices.
        assert!(
            memo.verdicts.contains_key(&(4, 5)),
            "{:?}",
            memo.verdicts.keys()
        );
        assert!(memo.verdicts.keys().all(|&(a, b)| a != 2 && b != 3));
        let fresh = conflicts_where(&new, MapKind::Forest, SCALE, any);
        assert_eq!(fresh.len(), 2);
        assert_eq!(fresh[1].loser.max(fresh[1].winner), 5);
        assert_eq!(
            memo.conflicts_where(&new, MapKind::Forest, SCALE, any),
            fresh
        );
        assert!(memo.verdicts.len() >= measured);
    }
}
