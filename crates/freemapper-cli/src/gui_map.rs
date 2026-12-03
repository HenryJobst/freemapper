// SPDX-License-Identifier: AGPL-3.0-or-later

//! The map of the native window: Web Mercator view, tiles on screen and the rectangle the user
//! drags to choose the area. No drawing in here, so all of it runs in tests without a window.

use std::f64::consts::PI;

use freemapper::area::MapArea;

/// Edge of a map tile in pixels at its own zoom level.
pub(crate) const TILE: f64 = 256.0;
pub(crate) const MIN_ZOOM: i32 = 2;
pub(crate) const MAX_ZOOM: i32 = 18;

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

pub(crate) fn world_to_lonlat(point: World, zoom: i32) -> (f64, f64) {
    let size = world_size(zoom);
    (
        point.0 / size * 360.0 - 180.0,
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
    }

    /// The view that shows `bounds` as large as the viewport of `size` pixels allows.
    pub(crate) fn fit(bounds: LonLatBox, size: (f64, f64)) -> Self {
        let zoom = (MIN_ZOOM..=MAX_ZOOM)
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
    // Corners that come from a map lie in range, so reading them cannot fail.
    Ok(MapArea::from_geojson(&geojson.to_string()).expect("a rectangle is a polygon"))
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
    selection: Option<LonLatBox>,
    saved: Option<LonLatBox>,
}

impl MapState {
    pub(crate) fn new(view: View, saved: Option<LonLatBox>) -> Self {
        Self {
            view,
            gesture: Gesture::Idle,
            live: None,
            selection: None,
            saved,
        }
    }

    /// The pointer goes down: a rectangle starts with `select`, the map is dragged otherwise.
    pub(crate) fn press(&mut self, at: (f64, f64), select: bool) {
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
        self.gesture = Gesture::Idle;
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
        self.view.zoom_by(delta, at);
        self.gesture = Gesture::Idle;
        self.live = None;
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
    }

    /// Forgets the chosen rectangle.
    pub(crate) fn clear(&mut self) {
        self.live = None;
        self.selection = None;
    }

    /// The area was saved: the chosen rectangle is the saved one now.
    pub(crate) fn saved_now(&mut self) {
        if let Some(chosen) = self.selection.take() {
            self.saved = Some(chosen);
        }
        self.live = None;
    }

    pub(crate) fn dragging(&self) -> bool {
        self.gesture != Gesture::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
