// SPDX-License-Identifier: AGPL-3.0-or-later

//! The map of the native window: Web Mercator view, tiles on screen and the rectangle the user
//! drags to choose the area. No drawing in here, so all of it runs in tests without a window.

use cpui::Rect;
use std::f64::consts::PI;

use freemapper::area::MapArea;

/// Edge of a map tile in pixels at its own zoom level.
pub(crate) const TILE: f64 = 256.0;
pub(crate) const MIN_ZOOM: i32 = 2;
/// The deepest zoom of the map, which the aerial photos reach.
pub(crate) const MAX_ZOOM: i32 = 20;
/// OpenStreetMap has no tiles beyond this.
pub(crate) const OSM_MAX_ZOOM: i32 = 19;

/// A point in "world pixels" of one zoom level: the whole world is `TILE * 2^zoom` wide.
pub(crate) type World = (f64, f64);

/// A rectangle in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LonLatBox {
    pub west: f64,
    pub north: f64,
    pub east: f64,
    pub south: f64,
}

/// The width of the world in world pixels at `zoom`.
fn world_size(zoom: i32) -> f64 {
    TILE * f64::from(1_u32 << zoom)
}

pub(crate) fn lonlat_to_world(lon: f64, lat: f64, zoom: i32) -> World {
    let size = world_size(zoom);
    let sin = lat.to_radians().sin();
    (
        (lon + 180.0) / 360.0 * size,
        (0.5 - ((1.0 + sin) / (1.0 - sin)).ln() / (4.0 * PI)) * size,
    )
}

/// The degrees of a world pixel. The tiles repeat to the east and the west; a point on a
/// repeated world is the same place as on the first, so its longitude lies within ±180°.
pub(crate) fn world_to_lonlat(point: World, zoom: i32) -> (f64, f64) {
    let size = world_size(zoom);
    (
        (point.0 / size * 360.0).rem_euclid(360.0) - 180.0,
        (PI * (1.0 - 2.0 * point.1 / size))
            .sinh()
            .atan()
            .to_degrees(),
    )
}

/// What part of the world the map shows: a zoom level and the world pixel in its middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct View {
    pub zoom: i32,
    pub center: World,
}

/// A tile to draw: its address (the x already wrapped around the antimeridian) and its column
/// before the wrap, which says where on the screen it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TileAt {
    pub z: i32,
    pub x: i64,
    pub y: i64,
    pub left: i64,
}

impl View {
    pub(crate) fn at(lon: f64, lat: f64, zoom: i32) -> Self {
        Self {
            zoom,
            center: lonlat_to_world(lon, lat, zoom),
        }
    }

    /// The point of the view that lies at `offset` pixels from the middle of a viewport.
    pub(crate) fn world_at(&self, offset: (f64, f64)) -> World {
        (self.center.0 + offset.0, self.center.1 + offset.1)
    }

    /// Moves the map with the pointer: the picture follows the drag.
    pub(crate) fn pan(&mut self, dragged: (f64, f64)) {
        self.center = (self.center.0 - dragged.0, self.center.1 - dragged.1);
        self.stay_on_the_world();
    }

    /// Brings the middle back onto the first world after a move across the antimeridian: the
    /// picture is the same, and what is drawn in the middle of the window has its own degrees.
    fn stay_on_the_world(&mut self) {
        self.center.0 = self.center.0.rem_euclid(world_size(self.zoom));
    }

    /// One zoom level in or out, keeping the point at `anchor` (pixels from the middle of the
    /// viewport) where it is.
    pub(crate) fn zoom_by(&mut self, delta: i32, anchor: (f64, f64)) {
        let zoom = (self.zoom + delta).clamp(MIN_ZOOM, MAX_ZOOM);
        if zoom == self.zoom {
            return;
        }
        // World pixels double with every level, so the point under the anchor scales with them.
        let k = 2_f64.powi(zoom - self.zoom);
        let point = self.world_at(anchor);
        self.center = (point.0 * k - anchor.0, point.1 * k - anchor.1);
        self.zoom = zoom;
        self.stay_on_the_world();
    }

    /// The view that shows `bounds` as large as the viewport of `size` pixels allows.
    pub(crate) fn fit(bounds: LonLatBox, size: (f64, f64)) -> Self {
        let zoom = (MIN_ZOOM..=OSM_MAX_ZOOM)
            .rev()
            .find(|&zoom| {
                let (w, n) = lonlat_to_world(bounds.west, bounds.north, zoom);
                let (e, s) = lonlat_to_world(bounds.east, bounds.south, zoom);
                e - w <= size.0 && s - n <= size.1
            })
            .unwrap_or(MIN_ZOOM);
        let (w, n) = lonlat_to_world(bounds.west, bounds.north, zoom);
        let (e, s) = lonlat_to_world(bounds.east, bounds.south, zoom);
        Self {
            zoom,
            center: ((w + e) / 2.0, (n + s) / 2.0),
        }
    }

    /// The tiles that cover a viewport of `size` pixels, drawn at `detail` zoom levels deeper
    /// (a high-resolution screen loads sharper tiles).
    pub(crate) fn tiles(&self, size: (f64, f64), detail: i32) -> Vec<TileAt> {
        let z = (self.zoom + detail).min(MAX_ZOOM + 1);
        let factor = 2_f64.powi(z - self.zoom);
        let per_axis = 1_i64 << z;
        let span = |from: f64, length: f64| {
            let start = (from - length / 2.0) * factor;
            let end = start + length * factor;
            (
                (start / TILE).floor() as i64,
                (end / TILE).ceil() as i64 - 1,
            )
        };
        let (x0, x1) = span(self.center.0, size.0);
        let (y0, y1) = span(self.center.1, size.1);
        let mut tiles = Vec::new();
        for y in y0.max(0)..=y1.min(per_axis - 1) {
            for left in x0..=x1 {
                tiles.push(TileAt {
                    z,
                    x: left.rem_euclid(per_axis),
                    y,
                    left,
                });
            }
        }
        tiles
    }
}

/// Why a dragged rectangle is no area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flat {
    /// Both corners lie on one line.
    NoSize,
    /// A corner lies beyond ±180° or ±90°.
    OffTheWorld,
}

/// The rectangle between two points of the view, in degrees.
pub(crate) fn dragged_box(view: &View, from: World, to: World) -> LonLatBox {
    let (west, north) = world_to_lonlat((from.0.min(to.0), from.1.min(to.1)), view.zoom);
    let (east, south) = world_to_lonlat((from.0.max(to.0), from.1.max(to.1)), view.zoom);
    LonLatBox {
        west,
        north,
        east,
        south,
    }
}

/// The map area of a rectangle.
pub(crate) fn area_of(bounds: LonLatBox) -> Result<MapArea, Flat> {
    if bounds.east - bounds.west <= 1e-9 || bounds.north - bounds.south <= 1e-9 {
        return Err(Flat::NoSize);
    }
    let LonLatBox {
        west,
        north,
        east,
        south,
    } = bounds;
    let geojson = serde_json::json!({
        "type": "Polygon",
        "coordinates": [[[west, north], [east, north], [east, south], [west, south], [west, north]]],
    });
    // Corners beyond ±180° or ±90° are no place on the map.
    MapArea::from_geojson(&geojson.to_string()).map_err(|_| Flat::OffTheWorld)
}

/// The rectangle that encloses the saved area.
pub(crate) fn box_of(area: &MapArea) -> LonLatBox {
    let mut bounds = LonLatBox {
        west: f64::MAX,
        north: f64::MIN,
        east: f64::MIN,
        south: f64::MAX,
    };
    for corner in area.polygon.exterior().coords() {
        bounds.west = bounds.west.min(corner.x);
        bounds.east = bounds.east.max(corner.x);
        bounds.south = bounds.south.min(corner.y);
        bounds.north = bounds.north.max(corner.y);
    }
    bounds
}

/// A pointer that moves less than this many pixels between press and release clicked.
pub(crate) const CLICK_SLOP: f64 = 4.0;
/// A click this close to a corner of the polygon (in pixels) is a click on that corner.
pub(crate) const CORNER_REACH: f64 = 8.0;

/// What a click on the map did to the polygon being drawn.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PolygonClick {
    Added,
    /// The corners as a ring of (longitude, latitude), not closed.
    Closed(Vec<(f64, f64)>),
}

/// The map area of a ring of (longitude, latitude) corners, not closed.
pub(crate) fn area_of_ring(ring: &[(f64, f64)]) -> Result<MapArea, freemapper::area::AreaError> {
    let mut closed: Vec<[f64; 2]> = ring.iter().map(|&(lon, lat)| [lon, lat]).collect();
    if let Some(first) = closed.first().copied() {
        closed.push(first);
    }
    let geojson = serde_json::json!({ "type": "Polygon", "coordinates": [closed] });
    let area = MapArea::from_geojson(&geojson.to_string())?;
    area.validate()?;
    Ok(area)
}

/// What a key does to the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyMove {
    Left,
    Right,
    Up,
    Down,
    ZoomIn,
    ZoomOut,
}

/// Pixels an arrow key moves the map.
pub(crate) const KEY_STEP: f64 = 96.0;

/// What the pointer is doing on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Gesture {
    Idle,
    Pan { last: (f64, f64) },
    Select { from: World },
}

/// The map as the user handles it: what it shows, the rectangle being dragged, the one chosen and
/// the one saved. Positions are pixels from the middle of the map's viewport.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapState {
    pub(crate) view: View,
    gesture: Gesture,
    live: Option<LonLatBox>,
    /// The deepest zoom of the layer shown.
    max_zoom: i32,
    selection: Option<LonLatBox>,
    saved: Option<LonLatBox>,
    /// Where the pointer was last, and how far it went since the press.
    last: (f64, f64),
    travelled: f64,
    clicked: Option<(f64, f64)>,
    /// The first corner of a rectangle that waits for its second.
    anchor: Option<World>,
    /// The corners of the polygon being drawn, as (longitude, latitude).
    corners: Vec<(f64, f64)>,
    /// The outline of the chosen area when it is no rectangle.
    outline: Option<Vec<(f64, f64)>>,
    /// The corners of the saved area.
    saved_outline: Vec<(f64, f64)>,
    /// Where the pointer is while a polygon is drawn.
    pointer: Option<(f64, f64)>,
}

impl MapState {
    pub(crate) fn new(view: View, saved: Option<LonLatBox>) -> Self {
        Self {
            view,
            gesture: Gesture::Idle,
            live: None,
            max_zoom: OSM_MAX_ZOOM,
            selection: None,
            saved,
            last: (0.0, 0.0),
            travelled: 0.0,
            clicked: None,
            anchor: None,
            corners: Vec::new(),
            outline: None,
            saved_outline: Vec::new(),
            pointer: None,
        }
    }

    /// The pointer goes down: a rectangle starts with `select`, the map is dragged otherwise.
    pub(crate) fn press(&mut self, at: (f64, f64), select: bool) {
        self.last = at;
        self.travelled = 0.0;
        self.gesture = if select {
            Gesture::Select {
                from: self.view.world_at(at),
            }
        } else {
            Gesture::Pan { last: at }
        };
    }

    /// The pointer moves with the button down.
    pub(crate) fn moved(&mut self, at: (f64, f64)) {
        if self.gesture == Gesture::Idle {
            return;
        }
        self.travelled += (at.0 - self.last.0).hypot(at.1 - self.last.1);
        self.last = at;
        match self.gesture {
            Gesture::Idle => {}
            Gesture::Pan { last } => {
                self.view.pan((at.0 - last.0, at.1 - last.1));
                self.gesture = Gesture::Pan { last: at };
            }
            Gesture::Select { from } => {
                self.live = Some(dragged_box(&self.view, from, self.view.world_at(at)));
            }
        }
    }

    /// The button goes up. Returns the rectangle when this ended one that is an area.
    pub(crate) fn release(&mut self) -> Option<LonLatBox> {
        let ended = matches!(self.gesture, Gesture::Select { .. });
        let pressed = self.gesture != Gesture::Idle;
        self.gesture = Gesture::Idle;
        if pressed && self.travelled < CLICK_SLOP {
            self.live = None;
            self.clicked = Some(self.last);
            return None;
        }
        if !ended {
            return None;
        }
        let live = self.live.take()?;
        area_of(live).ok()?;
        self.selection = Some(live);
        Some(live)
    }

    /// One zoom level in or out around `at`.
    pub(crate) fn zoom(&mut self, delta: i32, at: (f64, f64)) {
        self.view
            .zoom_by(delta.min(self.max_zoom - self.view.zoom), at);
        self.gesture = Gesture::Idle;
        self.live = None;
    }

    pub(crate) fn max_zoom(&self) -> i32 {
        self.max_zoom
    }

    /// Another layer is shown: zooms out when it has no tiles this deep.
    pub(crate) fn set_max_zoom(&mut self, max_zoom: i32) {
        self.max_zoom = max_zoom;
        self.view
            .zoom_by((max_zoom - self.view.zoom).min(0), (0.0, 0.0));
    }

    /// The rectangle to draw as the chosen one: the one being dragged, else the last one chosen.
    pub(crate) fn chosen(&self) -> Option<LonLatBox> {
        self.live.or(self.selection)
    }

    pub(crate) fn saved(&self) -> Option<LonLatBox> {
        self.saved
    }

    /// Takes `bounds` as the chosen rectangle.
    pub(crate) fn select(&mut self, bounds: LonLatBox) {
        self.live = None;
        self.selection = Some(bounds);
        self.outline = None;
    }

    /// The rectangle being dragged right now.
    pub(crate) fn dragged(&self) -> Option<LonLatBox> {
        self.live
    }

    /// The corners of the saved area.
    pub(crate) fn saved_outline(&self) -> &[(f64, f64)] {
        &self.saved_outline
    }

    /// From the last corner of the polygon to the pointer.
    pub(crate) fn rubber_band(&self) -> Option<((f64, f64), (f64, f64))> {
        Some((*self.corners.last()?, self.pointer?))
    }

    /// Forgets the chosen rectangle.
    pub(crate) fn clear(&mut self) {
        self.live = None;
        self.selection = None;
        self.outline = None;
    }

    /// The area was saved: the chosen rectangle is the saved one now.
    /// Takes the area that the file holds now.
    pub(crate) fn set_saved(&mut self, saved: Option<&MapArea>) {
        self.saved = saved.map(box_of);
        self.saved_outline = saved.map_or_else(Vec::new, |area| {
            let mut ring: Vec<(f64, f64)> = area
                .polygon
                .exterior()
                .coords()
                .map(|c| (c.x, c.y))
                .collect();
            ring.pop(); // the ring comes closed
            ring
        });
    }

    pub(crate) fn saved_now(&mut self) {
        if let Some(chosen) = self.selection.take() {
            self.saved = Some(chosen);
        }
        self.live = None;
        self.outline = None;
    }

    /// A key moves the map by a step or zooms around the middle.
    pub(crate) fn step(&mut self, step: KeyMove) {
        let moved = |dx: f64, dy: f64| (dx, dy);
        match step {
            KeyMove::Left => self.view.pan(moved(KEY_STEP, 0.0)),
            KeyMove::Right => self.view.pan(moved(-KEY_STEP, 0.0)),
            KeyMove::Up => self.view.pan(moved(0.0, KEY_STEP)),
            KeyMove::Down => self.view.pan(moved(0.0, -KEY_STEP)),
            KeyMove::ZoomIn => self.zoom(1, (0.0, 0.0)),
            KeyMove::ZoomOut => self.zoom(-1, (0.0, 0.0)),
        }
    }

    /// The click that the last press and release made, once.
    pub(crate) fn take_click(&mut self) -> Option<(f64, f64)> {
        self.clicked.take()
    }

    /// A click with the rectangle tool: the first sets a corner, the second the opposite one.
    pub(crate) fn rectangle_click(&mut self, at: (f64, f64)) -> Option<LonLatBox> {
        let corner = self.view.world_at(at);
        let Some(first) = self.anchor.take() else {
            self.anchor = Some(corner);
            return None;
        };
        self.live = None;
        let bounds = dragged_box(&self.view, first, corner);
        area_of(bounds).ok()?;
        self.select(bounds);
        Some(bounds)
    }

    /// The pointer moves without a button: a rectangle that waits for its second corner follows,
    /// and so does the line from the last corner of a polygon.
    pub(crate) fn hover(&mut self, at: (f64, f64)) {
        self.pointer = Some(world_to_lonlat(self.view.world_at(at), self.view.zoom));
        if let Some(first) = self.anchor {
            self.live = Some(dragged_box(&self.view, first, self.view.world_at(at)));
        }
    }

    /// A click with the polygon tool.
    pub(crate) fn polygon_click(&mut self, at: (f64, f64)) -> PolygonClick {
        let point = self.view.world_at(at);
        if self.corners.len() >= 3 {
            let near = |&(lon, lat): &(f64, f64)| {
                let (x, y) = lonlat_to_world(lon, lat, self.view.zoom);
                (x - point.0).hypot(y - point.1) <= CORNER_REACH
            };
            if self.corners.first().is_some_and(near) || self.corners.last().is_some_and(near) {
                return PolygonClick::Closed(std::mem::take(&mut self.corners));
            }
        }
        self.corners.push(world_to_lonlat(point, self.view.zoom));
        PolygonClick::Added
    }

    /// The corners of the polygon being drawn.
    pub(crate) fn corners(&self) -> &[(f64, f64)] {
        &self.corners
    }

    /// Closes the polygon being drawn, when it has three corners.
    pub(crate) fn finish_polygon(&mut self) -> Option<Vec<(f64, f64)>> {
        (self.corners.len() >= 3).then(|| std::mem::take(&mut self.corners))
    }

    pub(crate) fn undo_corner(&mut self) {
        self.corners.pop();
    }

    /// Drops the polygon and the first corner of a rectangle that are being drawn.
    pub(crate) fn cancel_drawing(&mut self) {
        self.corners.clear();
        self.anchor = None;
        self.live = None;
        self.pointer = None;
    }

    /// Takes a ring as the chosen area; its outline is drawn instead of the box.
    pub(crate) fn select_ring(&mut self, ring: Vec<(f64, f64)>, bounds: LonLatBox) {
        self.select(bounds);
        self.outline = Some(ring);
    }

    /// The outline of the chosen area when it is no rectangle.
    pub(crate) fn outline(&self) -> Option<&[(f64, f64)]> {
        self.outline.as_deref()
    }

    pub(crate) fn dragging(&self) -> bool {
        self.gesture != Gesture::Idle
    }

    /// Whether the map is being moved (and no rectangle is being dragged).
    pub(crate) fn panning(&self) -> bool {
        matches!(self.gesture, Gesture::Pan { .. })
    }
}

/// Radius of the sphere of Web Mercator, in metres.
const EARTH_RADIUS_M: f64 = 6_378_137.0;

/// The corners (lon, lat) of a north-up rectangle of `width_m` × `height_m` on the ground around
/// `centre`, south-west first and then counter-clockwise: south-east, north-east, north-west. The
/// map stretches distances by 1/cos(lat), so the ground size is divided by it. Only for the
/// screen: the export computes the exact frame in the map's own CRS.
pub(crate) fn frame_corners(centre: (f64, f64), width_m: f64, height_m: f64) -> [(f64, f64); 4] {
    let (lon, lat) = (centre.0.to_radians(), centre.1.to_radians());
    let x = EARTH_RADIUS_M * lon;
    let y = EARTH_RADIUS_M * (PI / 4.0 + lat / 2.0).tan().ln();
    let (dx, dy) = (width_m / 2.0 / lat.cos(), height_m / 2.0 / lat.cos());
    let corner = |px: f64, py: f64| {
        (
            (px / EARTH_RADIUS_M).to_degrees(),
            (2.0 * (py / EARTH_RADIUS_M).exp().atan() - PI / 2.0).to_degrees(),
        )
    };
    [
        corner(x - dx, y - dy),
        corner(x + dx, y - dy),
        corner(x + dx, y + dy),
        corner(x - dx, y + dy),
    ]
}

/// A paper frame held by the pointer: where in the frame it was taken, so that the frame does
/// not jump to the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FrameGrab {
    /// Pointer minus frame centre, in world pixels of the zoom level of the press.
    offset: World,
}

impl FrameGrab {
    /// Takes the frame with `corners` and `centre` when the press at `at` (pixels from the middle
    /// of the viewport) lies inside it.
    pub(crate) fn start(
        view: &View,
        corners: &[(f64, f64); 4],
        centre: (f64, f64),
        at: (f64, f64),
    ) -> Option<Self> {
        let point = view.world_at(at);
        let ring: Vec<World> = corners
            .iter()
            .map(|&(lon, lat)| lonlat_to_world(lon, lat, view.zoom))
            .collect();
        let inside = {
            let (min_x, max_x) = (ring[0].0.min(ring[2].0), ring[0].0.max(ring[2].0));
            let (min_y, max_y) = (ring[0].1.min(ring[2].1), ring[0].1.max(ring[2].1));
            (min_x..=max_x).contains(&point.0) && (min_y..=max_y).contains(&point.1)
        };
        inside.then(|| {
            let middle = lonlat_to_world(centre.0, centre.1, view.zoom);
            Self {
                offset: (point.0 - middle.0, point.1 - middle.1),
            }
        })
    }

    /// The centre (lon, lat) of the frame while the pointer is at `at`.
    pub(crate) fn centre(&self, view: &View, at: (f64, f64)) -> (f64, f64) {
        let point = view.world_at(at);
        world_to_lonlat(
            (point.0 - self.offset.0, point.1 - self.offset.1),
            view.zoom,
        )
    }
}

/// The parts of `map` inside (or, without `inside`, outside) the closed `rings` by the even-odd
/// rule, as rectangles in rows of `row` pixels.
pub(crate) fn spans(rings: &[Vec<(f32, f32)>], map: Rect, row: f32, inside: bool) -> Vec<Rect> {
    let rows = (map.h / row).ceil().max(0.0) as usize;
    let middle = |i: usize| map.y + (i as f32 + 0.5) * row;
    let mut crossings = vec![Vec::new(); rows];
    for ring in rings {
        for (&(ax, ay), &(bx, by)) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            // The rows whose middle the edge passes.
            let first = first_row_at_or_after(map.y, row, ay.min(by));
            for (i, crossing) in crossings.iter_mut().enumerate().skip(first) {
                let y = middle(i);
                if y >= ay.max(by) {
                    break;
                }
                if edge_crosses_row(ay, by, y) {
                    crossing.push(ax + (y - ay) / (by - ay) * (bx - ax));
                }
            }
        }
    }
    let (left, right) = (map.x, map.x + map.w);
    let mut out = Vec::new();
    for (i, mut crossing) in crossings.into_iter().enumerate() {
        crossing.sort_by(f32::total_cmp);
        if !inside {
            crossing.insert(0, left);
            crossing.push(right);
        }
        let y = map.y + i as f32 * row;
        let height = row.min(map.y + map.h - y);
        for pair in crossing.as_chunks::<2>().0 {
            let (from, to) = (pair[0].clamp(left, right), pair[1].clamp(left, right));
            if to > from {
                out.push(Rect::new(from, y, to - from, height));
            }
        }
    }
    out
}

/// First row whose middle is not above `edge_y`; used to avoid scanning earlier rows.
fn first_row_at_or_after(map_y: f32, row: f32, edge_y: f32) -> usize {
    ((edge_y - map_y) / row - 0.5).ceil().max(0.0) as usize
}

/// Whether an edge crosses a row's middle under the even-odd rule's half-open boundary convention.
fn edge_crosses_row(ay: f32, by: f32, row_y: f32) -> bool {
    (ay > row_y) != (by > row_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_fill_the_inside_or_the_outside_of_rings_row_by_row() {
        let square = |a: f32, b: f32| vec![(a, a), (b, a), (b, b), (a, b)];
        // A square with a hole, in a map of 10 by 10.
        let rings = [square(2.0, 8.0), square(4.0, 6.0)];
        let map = Rect::new(0.0, 0.0, 10.0, 10.0);
        let row = |inside: bool, y: f32| -> Vec<(f32, f32)> {
            spans(&rings, map, 2.0, inside)
                .iter()
                .filter(|r| r.y == y)
                .map(|r| (r.x, r.x + r.w))
                .collect()
        };
        assert_eq!(row(true, 0.0), []);
        assert_eq!(row(true, 2.0), [(2.0, 8.0)]);
        assert_eq!(row(true, 4.0), [(2.0, 4.0), (6.0, 8.0)]);
        assert_eq!(row(false, 0.0), [(0.0, 10.0)]);
        assert_eq!(row(false, 4.0), [(0.0, 2.0), (4.0, 6.0), (8.0, 10.0)]);
    }

    #[test]
    fn spans_start_at_the_first_row_an_edge_passes_in_a_map_that_is_not_at_the_top() {
        let rings = [vec![
            (12.0, 106.0),
            (18.0, 106.0),
            (18.0, 108.0),
            (12.0, 108.0),
        ]];
        let map = Rect::new(10.0, 100.0, 10.0, 10.0);
        assert_eq!(
            spans(&rings, map, 2.0, true),
            [Rect::new(12.0, 106.0, 6.0, 2.0)]
        );
    }

    #[test]
    fn spans_skip_rows_before_each_edge() {
        assert_eq!(first_row_at_or_after(100.0, 2.0, 106.0), 3);
    }

    #[test]
    fn an_edge_crosses_only_rows_in_its_half_open_y_range() {
        for (start, end) in [(2.0, 5.0), (5.0, 2.0)] {
            assert!(!edge_crosses_row(start, end, 1.5));
            assert!(edge_crosses_row(start, end, 2.0));
            assert!(edge_crosses_row(start, end, 3.5));
            assert!(!edge_crosses_row(start, end, 5.0));
        }
        assert!(!edge_crosses_row(3.0, 3.0, 3.0));
    }

    #[test]
    fn spans_use_half_open_edges_when_a_row_middle_lies_on_a_boundary() {
        let rings = [vec![(2.0, 1.5), (8.0, 1.5), (8.0, 4.5), (2.0, 4.5)]];
        let map = Rect::new(0.0, 0.0, 10.0, 6.0);

        assert_eq!(
            spans(&rings, map, 1.0, true),
            [
                Rect::new(2.0, 1.0, 6.0, 1.0),
                Rect::new(2.0, 2.0, 6.0, 1.0),
                Rect::new(2.0, 3.0, 6.0, 1.0),
            ]
        );
    }

    #[test]
    fn spans_follow_a_slanted_edge() {
        // The edge from the top left to the bottom right corner runs at x = y.
        let rings = [vec![(0.0, 0.0), (10.0, 10.0), (0.0, 10.0)]];
        let map = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(
            spans(&rings, map, 2.0, true),
            [
                Rect::new(0.0, 0.0, 1.0, 2.0),
                Rect::new(0.0, 2.0, 3.0, 2.0),
                Rect::new(0.0, 4.0, 5.0, 2.0),
                Rect::new(0.0, 6.0, 7.0, 2.0),
                Rect::new(0.0, 8.0, 9.0, 2.0),
            ]
        );
        // The same edge shifted to x = y + 1, so that no coordinate is zero.
        let shifted = [vec![(3.0, 2.0), (9.0, 8.0), (3.0, 8.0)]];
        assert_eq!(
            spans(&shifted, map, 2.0, true),
            [
                Rect::new(3.0, 2.0, 1.0, 2.0),
                Rect::new(3.0, 4.0, 3.0, 2.0),
                Rect::new(3.0, 6.0, 5.0, 2.0),
            ]
        );
    }

    #[test]
    fn spans_stay_inside_a_map_that_the_rings_reach_beyond() {
        let rings = [vec![
            (-50.0, -50.0),
            (50.0, -50.0),
            (50.0, 50.0),
            (-50.0, 50.0),
        ]];
        let map = Rect::new(5.0, 5.0, 10.0, 3.0);
        // The last row is cut to the map.
        assert_eq!(
            spans(&rings, map, 2.0, true),
            [
                Rect::new(5.0, 5.0, 10.0, 2.0),
                Rect::new(5.0, 7.0, 10.0, 1.0)
            ]
        );
        assert_eq!(spans(&rings, map, 2.0, false), []);
    }

    /// Ground distance in metres between two lon/lat points (haversine).
    fn ground_m(a: (f64, f64), b: (f64, f64)) -> f64 {
        let (la, lb) = (a.1.to_radians(), b.1.to_radians());
        let (dlat, dlon) = (lb - la, (b.0 - a.0).to_radians());
        let h = (dlat / 2.0).sin().powi(2) + la.cos() * lb.cos() * (dlon / 2.0).sin().powi(2);
        2.0 * 6_371_008.8 * h.sqrt().asin()
    }

    #[test]
    fn a_frame_has_the_ground_size_of_its_sheet() {
        // A4 landscape at 1:5000.
        let c = frame_corners((13.4, 52.5), 1485.0, 1050.0);
        let (width, height) = (ground_m(c[0], c[1]), ground_m(c[0], c[3]));
        assert!((width - 1485.0).abs() < 7.0, "{width}");
        assert!((height - 1050.0).abs() < 5.0, "{height}");
    }

    #[test]
    fn the_corners_run_south_west_south_east_north_east_north_west() {
        let c = frame_corners((13.4, 52.5), 1000.0, 800.0);
        assert!(c[0].0 < c[1].0 && c[0].1 < c[3].1, "{c:?}");
        assert!(c[0].1 == c[1].1 && c[1].0 == c[2].0 && c[2].1 == c[3].1 && c[3].0 == c[0].0);
    }

    #[test]
    fn a_frame_lies_around_its_centre_on_the_screen() {
        let c = frame_corners((13.4, 52.5), 1000.0, 800.0);
        let at = |p: (f64, f64)| lonlat_to_world(p.0, p.1, 14);
        let (sw, ne, mid) = (at(c[0]), at(c[2]), at((13.4, 52.5)));
        assert!(((sw.0 + ne.0) / 2.0 - mid.0).abs() < 1e-6);
        assert!(((sw.1 + ne.1) / 2.0 - mid.1).abs() < 1e-6);
    }

    #[test]
    fn a_press_inside_the_frame_grabs_it_and_outside_does_not() {
        let view = View::at(13.4, 52.5, 14);
        let centre = (13.4, 52.5);
        let corners = frame_corners(centre, 1000.0, 800.0);
        assert!(FrameGrab::start(&view, &corners, centre, (5.0, 5.0)).is_some());
        assert!(FrameGrab::start(&view, &corners, centre, (900.0, 0.0)).is_none());
    }

    #[test]
    fn dragging_a_frame_keeps_the_grabbed_point_under_the_pointer() {
        let view = View::at(13.4, 52.5, 14);
        let centre = (13.4, 52.5);
        let corners = frame_corners(centre, 1000.0, 800.0);
        let grab = FrameGrab::start(&view, &corners, centre, (20.0, -10.0)).unwrap();

        // Pointer still at the press: the centre has not moved.
        let same = grab.centre(&view, (20.0, -10.0));
        assert!((same.0 - centre.0).abs() < 1e-9 && (same.1 - centre.1).abs() < 1e-9);

        // Pointer 50 px to the right and 30 px down: the centre moves by the same pixels.
        let moved = grab.centre(&view, (70.0, 20.0));
        let (a, b) = (
            lonlat_to_world(centre.0, centre.1, 14),
            lonlat_to_world(moved.0, moved.1, 14),
        );
        assert!((b.0 - a.0 - 50.0).abs() < 1e-6 && (b.1 - a.1 - 30.0).abs() < 1e-6);
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn world_pixels_and_degrees_convert_back_and_forth() {
        for (lon, lat, zoom) in [(13.4, 52.52, 10), (-122.4, 37.8, 14), (0.0, 0.0, 2)] {
            let (x, y) = lonlat_to_world(lon, lat, zoom);
            let (lon2, lat2) = world_to_lonlat((x, y), zoom);
            assert!(close(lon, lon2) && close(lat, lat2), "{lon} {lat} {zoom}");
        }
    }

    #[test]
    fn berlin_lies_in_the_known_tile() {
        // The tile of the Brandenburg Gate at zoom 10 is 550/335.
        let (x, y) = lonlat_to_world(13.3777, 52.5163, 10);
        assert_eq!(((x / TILE) as i64, (y / TILE) as i64), (550, 335));
    }

    #[test]
    fn the_equator_and_the_meridian_are_the_middle_of_the_world() {
        let (x, y) = lonlat_to_world(0.0, 0.0, 3);
        assert!(close(x, TILE * 4.0) && close(y, TILE * 4.0));
    }

    #[test]
    fn dragging_moves_the_picture_with_the_pointer() {
        let mut view = View::at(13.4, 52.52, 10);
        let before = view.center;
        view.pan((30.0, -10.0));
        assert!(close(view.center.0, before.0 - 30.0));
        assert!(close(view.center.1, before.1 + 10.0));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let mut view = View::at(13.4, 52.52, 10);
        let anchor = (120.0, -80.0);
        let (lon, lat) = world_to_lonlat(view.world_at(anchor), view.zoom);
        view.zoom_by(1, anchor);
        assert_eq!(view.zoom, 11);
        let (lon2, lat2) = world_to_lonlat(view.world_at(anchor), view.zoom);
        assert!(close(lon, lon2) && close(lat, lat2));
        view.zoom_by(-2, anchor);
        assert_eq!(view.zoom, 9);
        let (lon3, lat3) = world_to_lonlat(view.world_at(anchor), view.zoom);
        assert!(close(lon, lon3) && close(lat, lat3));
    }

    #[test]
    fn the_zoom_stays_between_its_limits() {
        let mut view = View::at(13.4, 52.52, MAX_ZOOM);
        view.zoom_by(1, (0.0, 0.0));
        assert_eq!(view.zoom, MAX_ZOOM);
        let mut view = View::at(13.4, 52.52, MIN_ZOOM);
        view.zoom_by(-1, (0.0, 0.0));
        assert_eq!(view.zoom, MIN_ZOOM);
    }

    #[test]
    fn a_viewport_of_one_tile_on_a_tile_shows_that_tile_only() {
        let view = View {
            zoom: 5,
            center: (TILE * 10.5, TILE * 12.5),
        };
        let tiles = view.tiles((TILE, TILE), 0);
        assert_eq!(
            tiles,
            vec![TileAt {
                z: 5,
                x: 10,
                y: 12,
                left: 10
            }]
        );
    }

    #[test]
    fn a_larger_viewport_shows_the_neighbours_too() {
        let view = View {
            zoom: 5,
            center: (TILE * 10.5, TILE * 12.5),
        };
        // 600 px wide reaches 172 px beyond each side: one tile more on each side.
        let tiles = view.tiles((600.0, TILE), 0);
        let xs: Vec<i64> = tiles.iter().map(|t| t.x).collect();
        assert_eq!(xs, vec![9, 10, 11]);
    }

    #[test]
    fn tiles_beyond_the_poles_are_not_asked_for() {
        let view = View {
            zoom: 2,
            center: (TILE * 2.0, 10.0),
        };
        let tiles = view.tiles((TILE * 2.0, TILE * 2.0), 0);
        assert!(tiles.iter().all(|t| (0..4).contains(&t.y)), "{tiles:?}");
    }

    #[test]
    fn tiles_wrap_around_the_antimeridian() {
        let view = View {
            zoom: 2,
            center: (5.0, TILE * 2.0),
        };
        let tiles = view.tiles((TILE, TILE), 0);
        let xs: Vec<(i64, i64)> = tiles.iter().map(|t| (t.left, t.x)).collect();
        assert!(xs.contains(&(-1, 3)), "{xs:?}");
        assert!(xs.contains(&(0, 0)), "{xs:?}");
    }

    #[test]
    fn a_sharp_screen_asks_for_tiles_one_level_deeper() {
        let view = View {
            zoom: 5,
            center: (TILE * 10.5, TILE * 12.5),
        };
        let tiles = view.tiles((TILE, TILE), 1);
        assert!(tiles.iter().all(|t| t.z == 6));
        // The 256 px of the viewport are 2x2 tiles of half the size.
        assert!(tiles.len() >= 4, "{tiles:?}");
    }

    #[test]
    fn fit_shows_the_whole_box_and_not_much_more() {
        let bounds = LonLatBox {
            west: 13.0,
            north: 52.6,
            east: 13.1,
            south: 52.5,
        };
        let view = View::fit(bounds, (800.0, 600.0));
        let (w, n) = lonlat_to_world(bounds.west, bounds.north, view.zoom);
        let (e, s) = lonlat_to_world(bounds.east, bounds.south, view.zoom);
        assert!(e - w <= 800.0 && s - n <= 600.0, "does not fit");
        let (e2, s2) = lonlat_to_world(bounds.east, bounds.south, view.zoom + 1);
        let (w2, n2) = lonlat_to_world(bounds.west, bounds.north, view.zoom + 1);
        assert!(
            (e2 - w2 > 800.0 || s2 - n2 > 600.0) || view.zoom == MAX_ZOOM,
            "one level deeper would fit too"
        );
        let (lon, lat) = world_to_lonlat(view.center, view.zoom);
        assert!(close(lon, 13.05) && (lat - 52.55).abs() < 0.01);
    }

    #[test]
    fn a_dragged_box_is_the_same_whichever_corner_comes_first() {
        let view = View::at(13.4, 52.52, 12);
        let (a, b) = (view.world_at((-50.0, -30.0)), view.world_at((70.0, 40.0)));
        let one = dragged_box(&view, a, b);
        let other = dragged_box(&view, b, a);
        assert_eq!(one, other);
        assert!(one.west < one.east && one.south < one.north);
    }

    #[test]
    fn a_box_becomes_an_area_that_is_valid_and_comes_back() {
        let bounds = LonLatBox {
            west: 13.30,
            north: 52.55,
            east: 13.35,
            south: 52.50,
        };
        let area = area_of(bounds).expect("an area");
        area.validate().expect("valid");
        let back = box_of(&area);
        assert!(close(back.west, 13.30) && close(back.east, 13.35));
        assert!(close(back.north, 52.55) && close(back.south, 52.50));
        assert_eq!(area.source_id, None);
    }

    /// The tiles repeat beyond ±180°, and the view followed them: a rectangle drawn on the
    /// second Europe had longitudes beyond 180 and ended the window in a panic (GitLab
    /// issue 34).
    #[test]
    fn a_rectangle_on_a_repeated_world_is_an_area_of_the_real_one() {
        let zoom = 12;
        let (x, y) = lonlat_to_world(13.3, 52.5, zoom);
        for turns in [-2.0, 1.0, 3.0] {
            let view = View {
                zoom,
                center: (x + turns * world_size(zoom), y),
            };
            let bounds = dragged_box(
                &view,
                view.world_at((-50.0, -50.0)),
                view.world_at((50.0, 50.0)),
            );
            let area = area_of(bounds).expect("an area");
            area.validate().expect("valid");
            assert!(
                bounds.west < 13.3 && 13.3 < bounds.east,
                "{turns}: {bounds:?}"
            );
            assert!(bounds.east - bounds.west < 0.1, "{turns}: {bounds:?}");
        }
    }

    #[test]
    fn the_view_stays_on_the_one_world_however_far_it_is_moved() {
        let zoom = 3;
        let start = View::at(13.3, 52.5, zoom);
        let mut view = start;
        // Once around the world to the east, in steps, and twice to the west in one.
        for _ in 0..4 {
            view.pan((-world_size(zoom) / 4.0, 0.0));
        }
        assert!((view.center.0 - start.center.0).abs() < 1e-6, "{view:?}");
        view.pan((2.0 * world_size(zoom), 0.0));
        assert!((view.center.0 - start.center.0).abs() < 1e-6, "{view:?}");
        // Zooming at the edge of a wide window keeps the middle on the world too.
        let mut edge = View::at(179.9, 0.0, zoom);
        edge.zoom_by(1, (-900.0, 0.0));
        assert!(
            (0.0..world_size(edge.zoom)).contains(&edge.center.0),
            "{edge:?}"
        );
    }

    /// A box that reaches across the antimeridian or lies off the world is no area; it used to
    /// be a panic.
    #[test]
    fn a_box_off_the_world_is_no_area_and_no_panic() {
        let beyond = LonLatBox {
            west: 373.30,
            north: 52.55,
            east: 373.35,
            south: 52.50,
        };
        assert_eq!(area_of(beyond).unwrap_err(), Flat::OffTheWorld);
    }

    #[test]
    fn a_box_without_size_is_no_area() {
        let line = LonLatBox {
            west: 13.3,
            north: 52.5,
            east: 13.3,
            south: 52.4,
        };
        assert_eq!(area_of(line).unwrap_err(), Flat::NoSize);
    }
    fn state() -> MapState {
        MapState::new(View::at(13.4, 52.52, 12), None)
    }

    #[test]
    fn dragging_the_map_moves_it_with_the_pointer() {
        let mut map = state();
        let before = map.view.center;
        map.press((100.0, 100.0), false);
        map.moved((130.0, 90.0));
        map.moved((140.0, 90.0));
        assert!(map.dragging());
        assert_eq!(map.release(), None);
        assert!(close(map.view.center.0, before.0 - 40.0));
        assert!(close(map.view.center.1, before.1 + 10.0));
        assert!(!map.dragging());
    }

    #[test]
    fn dragging_with_the_rectangle_tool_chooses_an_area() {
        let mut map = state();
        let view = map.view;
        map.press((-50.0, -30.0), true);
        map.moved((70.0, 40.0));
        let live = map.chosen().expect("the rectangle grows with the pointer");
        let done = map.release().expect("an area");

        let want = dragged_box(
            &view,
            view.world_at((-50.0, -30.0)),
            view.world_at((70.0, 40.0)),
        );
        assert_eq!(live, want);
        assert_eq!(done, want);
        assert_eq!(map.chosen(), Some(want));
        // The map itself did not move.
        assert_eq!(map.view, view);
    }

    #[test]
    fn a_click_with_the_rectangle_tool_keeps_the_chosen_area() {
        let mut map = state();
        map.press((-50.0, -30.0), true);
        map.moved((70.0, 40.0));
        let chosen = map.release();

        map.press((10.0, 10.0), true);
        let again = map.release();

        assert_eq!(again, None);
        assert_eq!(map.chosen(), chosen);
    }

    #[test]
    fn a_release_without_a_press_does_nothing() {
        let mut map = state();
        let before = map.clone();
        assert_eq!(map.release(), None);
        map.moved((5.0, 5.0));
        assert_eq!(map, before);
    }

    #[test]
    fn zooming_stops_a_drag_and_keeps_the_point_under_the_pointer() {
        let mut map = state();
        map.press((0.0, 0.0), false);
        let at = (60.0, 20.0);
        let (lon, lat) = world_to_lonlat(map.view.world_at(at), map.view.zoom);
        map.zoom(1, at);
        let (lon2, lat2) = world_to_lonlat(map.view.world_at(at), map.view.zoom);
        assert_eq!(map.view.zoom, 13);
        assert!(close(lon, lon2) && close(lat, lat2));
        assert!(!map.dragging());
    }

    #[test]
    fn the_saved_area_and_the_chosen_one_are_kept_apart() {
        let saved = LonLatBox {
            west: 13.0,
            north: 52.6,
            east: 13.1,
            south: 52.5,
        };
        let mut map = MapState::new(View::at(13.05, 52.55, 12), Some(saved));
        assert_eq!(map.saved(), Some(saved));
        assert_eq!(map.chosen(), None);

        map.press((-20.0, -20.0), true);
        map.moved((20.0, 20.0));
        let chosen = map.release().unwrap();
        assert_eq!(map.saved(), Some(saved));

        map.saved_now();
        assert_eq!(map.saved(), Some(chosen));
        assert_eq!(map.chosen(), None);
    }

    #[test]
    fn clearing_forgets_the_chosen_area_only() {
        let saved = LonLatBox {
            west: 13.0,
            north: 52.6,
            east: 13.1,
            south: 52.5,
        };
        let mut map = MapState::new(View::at(13.05, 52.55, 12), Some(saved));
        map.press((-20.0, -20.0), true);
        map.moved((20.0, 20.0));
        map.release();
        map.clear();
        assert_eq!(map.chosen(), None);
        assert_eq!(map.saved(), Some(saved));
    }

    #[test]
    fn an_arrow_key_moves_the_view_by_a_step_in_its_direction() {
        let mut map = state();
        let start = map.view.center;
        map.step(KeyMove::Right);
        assert!(close(map.view.center.0, start.0 + KEY_STEP) && close(map.view.center.1, start.1));
        map.step(KeyMove::Down);
        map.step(KeyMove::Left);
        map.step(KeyMove::Left);
        map.step(KeyMove::Up);
        map.step(KeyMove::Up);
        assert!(close(map.view.center.0, start.0 - KEY_STEP));
        assert!(close(map.view.center.1, start.1 - KEY_STEP));
    }

    #[test]
    fn plus_and_minus_zoom_around_the_middle() {
        let mut map = state();
        let middle = world_to_lonlat(map.view.center, map.view.zoom);
        map.step(KeyMove::ZoomIn);
        assert_eq!(map.view.zoom, 13);
        let after = world_to_lonlat(map.view.center, map.view.zoom);
        assert!(close(middle.0, after.0) && close(middle.1, after.1));
        map.step(KeyMove::ZoomOut);
        map.step(KeyMove::ZoomOut);
        assert_eq!(map.view.zoom, 11);
    }

    fn triangle() -> Vec<(f64, f64)> {
        vec![(13.30, 52.50), (13.34, 52.50), (13.32, 52.53)]
    }

    #[test]
    fn a_ring_of_corners_becomes_a_valid_area() {
        let area = area_of_ring(&triangle()).expect("an area");
        area.validate().unwrap();
        let bounds = box_of(&area);
        assert!(close(bounds.west, 13.30) && close(bounds.east, 13.34));
    }

    #[test]
    fn two_corners_and_crossing_edges_are_no_area() {
        assert!(area_of_ring(&[(13.30, 52.50), (13.34, 52.50)]).is_err());
        let bow_tie = [
            (13.30, 52.50),
            (13.34, 52.53),
            (13.34, 52.50),
            (13.30, 52.53),
        ];
        assert!(area_of_ring(&bow_tie).is_err());
    }

    #[test]
    fn a_press_and_release_in_place_is_a_click_once() {
        let mut map = state();
        map.press((30.0, 40.0), false);
        map.moved((31.0, 41.0));
        map.release();
        assert_eq!(map.take_click(), Some((31.0, 41.0)));
        assert_eq!(map.take_click(), None);
    }

    #[test]
    fn a_drag_is_no_click() {
        let mut map = state();
        map.press((30.0, 40.0), false);
        map.moved((60.0, 40.0));
        map.release();
        assert_eq!(map.take_click(), None);
    }

    #[test]
    fn a_click_with_the_rectangle_tool_that_does_not_move_leaves_no_tiny_rectangle() {
        let mut map = state();
        map.press((30.0, 40.0), true);
        map.moved((31.0, 40.0));
        assert_eq!(map.release(), None);
        assert_eq!(map.chosen(), None);
        assert!(map.take_click().is_some());
    }

    #[test]
    fn two_clicks_make_a_rectangle_and_the_pointer_in_between_shows_it() {
        let mut map = state();
        assert_eq!(map.rectangle_click((-50.0, -30.0)), None);
        map.hover((70.0, 40.0));
        let live = map.chosen().expect("the rectangle follows the pointer");
        let done = map.rectangle_click((70.0, 40.0)).expect("an area");
        assert_eq!(live, done);
        assert_eq!(map.chosen(), Some(done));
        // A new rectangle starts with a new first corner.
        assert_eq!(map.rectangle_click((0.0, 0.0)), None);
    }

    #[test]
    fn a_second_click_on_the_first_corner_makes_no_rectangle() {
        let mut map = state();
        map.rectangle_click((10.0, 10.0));
        assert_eq!(map.rectangle_click((10.0, 10.0)), None);
        assert_eq!(map.chosen(), None);
    }

    #[test]
    fn clicks_add_corners_and_a_click_on_the_first_closes_the_polygon() {
        let mut map = state();
        assert_eq!(map.polygon_click((-50.0, 50.0)), PolygonClick::Added);
        assert_eq!(map.polygon_click((50.0, 50.0)), PolygonClick::Added);
        // Two corners are no polygon yet: a click on the first adds a third corner.
        assert_eq!(map.polygon_click((-50.0, 50.0)), PolygonClick::Added);
        assert_eq!(map.corners().len(), 3);
        match map.polygon_click((-47.0, 52.0)) {
            PolygonClick::Closed(ring) => assert_eq!(ring.len(), 3),
            other => panic!("{other:?}"),
        }
        assert!(map.corners().is_empty());
    }

    #[test]
    fn a_polygon_is_closed_by_a_click_on_its_last_corner_too() {
        let mut map = state();
        map.polygon_click((-50.0, 50.0));
        map.polygon_click((50.0, 50.0));
        map.polygon_click((0.0, -50.0));
        assert!(matches!(
            map.polygon_click((1.0, -49.0)),
            PolygonClick::Closed(_)
        ));
    }

    #[test]
    fn corners_come_off_again_and_drawing_can_be_cancelled() {
        let mut map = state();
        map.polygon_click((-50.0, 50.0));
        map.polygon_click((50.0, 50.0));
        map.undo_corner();
        assert_eq!(map.corners().len(), 1);
        map.rectangle_click((5.0, 5.0));
        map.cancel_drawing();
        assert!(map.corners().is_empty());
        assert_eq!(
            map.rectangle_click((5.0, 5.0)),
            None,
            "the first corner was dropped"
        );
    }

    #[test]
    fn a_polygon_with_fewer_than_three_corners_is_not_finished() {
        let mut map = state();
        map.polygon_click((-50.0, 50.0));
        map.polygon_click((50.0, 50.0));
        assert_eq!(map.finish_polygon(), None);
        map.polygon_click((0.0, -50.0));
        assert_eq!(map.finish_polygon().map(|r| r.len()), Some(3));
        assert!(map.corners().is_empty());
    }

    #[test]
    fn a_chosen_ring_shows_its_outline_until_something_else_is_chosen() {
        let mut map = state();
        let ring = triangle();
        let bounds = box_of(&area_of_ring(&ring).unwrap());
        map.select_ring(ring.clone(), bounds);
        assert_eq!(map.chosen(), Some(bounds));
        assert_eq!(map.outline(), Some(ring.as_slice()));
        map.select(bounds);
        assert_eq!(map.outline(), None);
        map.select_ring(ring, bounds);
        map.clear();
        assert_eq!(map.outline(), None);
    }
}
