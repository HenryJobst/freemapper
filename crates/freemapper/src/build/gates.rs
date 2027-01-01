// SPDX-License-Identifier: AGPL-3.0-or-later

//! A gate open to the public in a fence or wall is a way through: the map draws an opening there
//! (issue #685), not a closed fence.
//!
//! OpenStreetMap puts a gate as a node on the fence line (`barrier=gate`, `access=yes`). The nodes of open
//! gates are read with the extract; every fence and wall (515, 518) from any source within reach of one is cut
//! there. The opening is the norm's minimum of 1.0 mm on paper (ISSprOM 2019-2 §3.3, ADR 0068, ADR 0153), centred
//! on the gate. ADR 0298.

use crate::georef::{GeorefError, Georeferencing};
use crate::measure::{SymbolMm, SymbolScale};
use crate::omap::{MapCoord, MapObject, MapObjectKind};
use crate::sources::osm::{OsmFeature, OsmGeometry};

use super::mtbo::open_access;

/// The opening of a fence or wall at a gate, on paper (ISSprOM 2019-2 §3.3).
pub(super) const OPENING_MM: SymbolMm = SymbolMm(1.0);

/// How far a gate may lie from a fence or wall and still open it, on paper. A gate node is set
/// on the fence in OpenStreetMap; the other sources (ALKIS) may lie a few metres off.
pub(super) const REACH_MM: SymbolMm = SymbolMm(2.0);

/// The tag of the whole fence kept beside a fence cut at a gate (its line without the opening).
pub(crate) const GATE_FENCE_KEY: &str = "freemapper:gate-fence";

/// The shortest impassable fence on paper (ISSprOM 2019-2, 518: "Minimum length (isolated): 3 mm").
/// A shorter fence is presented with the impassable wall (515), which the norm names for it.
pub(super) const FENCE_MIN_MM: SymbolMm = SymbolMm(3.0);

/// Whether a node is a gate that the public may pass: a gate, lift gate or swing gate that is not
/// locked and whose `access` (or, without one, `foot`) is open. A gate with conditions stays closed
/// on the map, as the sport maps keep it.
pub(crate) fn open_gate(tags: &[(String, String)]) -> bool {
    let value = |key: &str| tags.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let Some(barrier) = value("barrier") else {
        return false;
    };
    if !matches!(barrier, "gate" | "lift_gate" | "swing_gate") {
        return false;
    }
    if value("locked") == Some("yes") || value("access:conditional").is_some() {
        return false;
    }
    match (value("access"), value("foot")) {
        (Some(access), _) => open_access(access),
        (None, Some(foot)) => open_access(foot),
        (None, None) => false,
    }
}

/// The map positions of the open gates among the OpenStreetMap features (gate nodes, see
/// `read_extract_with_way_nodes`).
pub(crate) fn open_gate_maps(
    features: &[OsmFeature],
    georef: &Georeferencing,
) -> Result<Vec<(f64, f64)>, GeorefError> {
    let mut gates = Vec::new();
    for feature in features.iter().filter(|f| open_gate(&f.tags)) {
        if let OsmGeometry::Point(p) = &feature.geometry {
            let c = georef.geographic_to_map(*p)?;
            gates.push((f64::from(c.x), f64::from(c.y)));
        }
    }
    Ok(gates)
}

/// Cuts every fence and wall (`fence_ids`, a line on the map) that lies within reach of an open
/// gate, from any source: the opening is centred on the gate. The pieces that stay are kept, even
/// the short ones: a stub of a few tenths of a millimetre is left to the later generalization,
/// which moves what is below the norm's minimum among the candidates. Other objects stay as they are.
///
/// Returns the objects for the map and, for each fence that was cut, its whole line as it was
/// before the cut ([`GATE_FENCE_KEY`]): the candidates of the layer of fences without an opening,
/// so that a gate that is shut at times can be closed on the map by hand.
pub(crate) fn open_fences(
    objects: Vec<MapObject>,
    barriers: Barriers,
    gates: &[(f64, f64)],
    scale: SymbolScale,
) -> (Vec<MapObject>, Vec<MapObject>) {
    if gates.is_empty() {
        return (objects, Vec::new());
    }
    let mut whole = Vec::new();
    let fence_ids = [barriers.fence, barriers.wall];
    let opening = OPENING_MM.map_units(scale);
    let reach = REACH_MM.map_units(scale);
    let shortest = FENCE_MIN_MM.map_units(scale);
    let mut out = Vec::with_capacity(objects.len());
    for object in objects {
        if !fence_ids.contains(&object.symbol_id) || !matches!(object.kind, MapObjectKind::Path) {
            out.push(object);
            continue;
        }
        let points: Vec<(f64, f64)> = object
            .coords
            .iter()
            .map(|c| (f64::from(c.x), f64::from(c.y)))
            .collect();
        let near: Vec<(f64, f64)> = gates
            .iter()
            .copied()
            .filter(|&gate| distance_to_line(&points, gate) <= reach)
            .collect();
        if near.is_empty() {
            out.push(object);
            continue;
        }
        let mut uncut = object.clone();
        uncut
            .tags
            .push((GATE_FENCE_KEY.to_string(), "whole".to_string()));
        whole.push(uncut);
        let mut pieces = cut_at_gates(&object.coords, &near, opening);
        // A closed ring starts and ends at one vertex: a stretch that runs over that vertex is one
        // piece, not two stubs. The ends are compared by position: `closed_ring` gives the last
        // point the hole and close flags, so the two never compare equal as `MapCoord`s.
        let closed = object.coords.len() > 2
            && matches!(
                (object.coords.first(), object.coords.last()),
                (Some(a), Some(b)) if (a.x, a.y) == (b.x, b.y)
            );
        if closed && pieces.len() >= 2 {
            let head = pieces.remove(0);
            if let Some(tail) = pieces.last_mut() {
                tail.extend(head.into_iter().skip(1));
            }
        }
        for piece in pieces {
            // A fence stretch below 3 mm would not be drawn: the norm shows it as a wall.
            let symbol_id =
                if object.symbol_id == barriers.fence && polyline_length(&piece) < shortest {
                    barriers.wall
                } else {
                    object.symbol_id
                };
            out.push(MapObject {
                coords: piece,
                symbol_id,
                ..object.clone()
            });
        }
    }
    (out, whole)
}

/// Presents every impassable fence (518) on the map that is below the norm's 3 mm as the wall
/// (515): a fence that short would not be drawn. Pieces the generalization keeps because their
/// whole fence is long reach here too.
pub(crate) fn walls_for_short_fences(
    objects: &mut [MapObject],
    symbol_set: &crate::omap::SymbolSet,
    scale: SymbolScale,
) {
    let (Some(fence), Some(wall)) = (symbol_set.id_for_code("518"), symbol_set.id_for_code("515"))
    else {
        return;
    };
    let shortest = FENCE_MIN_MM.map_units(scale);
    for object in objects
        .iter_mut()
        .filter(|o| o.symbol_id == fence && matches!(o.kind, MapObjectKind::Path))
    {
        if polyline_length(&object.coords) < shortest {
            object.symbol_id = wall;
        }
    }
}

/// The symbol ids of the barriers a gate opens: the impassable fence (518) and wall (515).
#[derive(Clone, Copy)]
pub(crate) struct Barriers {
    pub(crate) fence: u32,
    pub(crate) wall: u32,
}

/// The length of a polyline in map units.
fn polyline_length(points: &[MapCoord]) -> f64 {
    points
        .windows(2)
        .map(|w| {
            let (dx, dy) = (f64::from(w[1].x - w[0].x), f64::from(w[1].y - w[0].y));
            dx.hypot(dy)
        })
        .sum()
}

/// The distance from a point to the nearest point of a polyline.
fn distance_to_line(points: &[(f64, f64)], p: (f64, f64)) -> f64 {
    points
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (a.0 + t * dx - p.0).hypot(a.1 + t * dy - p.1)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Cuts the line at each gate: the part within `opening / 2` of the gate along the line goes.
/// The gate is taken where it lies nearest to the line. Pieces that stay are returned in
/// order; a piece of no length is left out.
pub(crate) fn cut_at_gates(
    line: &[MapCoord],
    gates: &[(f64, f64)],
    opening: f64,
) -> Vec<Vec<MapCoord>> {
    if line.len() < 2 {
        return vec![line.to_vec()];
    }
    let xy = |c: &MapCoord| (f64::from(c.x), f64::from(c.y));
    let points: Vec<(f64, f64)> = line.iter().map(xy).collect();
    // Arc length at each vertex.
    let mut arc = vec![0.0];
    for w in points.windows(2) {
        let last = *arc.last().unwrap_or(&0.0);
        arc.push(last + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1));
    }
    let total = *arc.last().unwrap_or(&0.0);
    // Where each gate lies along the line: the nearest point of the nearest segment.
    let mut gaps: Vec<(f64, f64)> = Vec::new();
    for &(gx, gy) in gates {
        let mut best: Option<(f64, f64)> = None;
        for (i, w) in points.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((gx - a.0) * dx + (gy - a.1) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (px, py) = (a.0 + t * dx, a.1 + t * dy);
            let distance = (px - gx).hypot(py - gy);
            let along = arc[i] + t * (arc[i + 1] - arc[i]);
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, along));
            }
        }
        if let Some((_, along)) = best {
            gaps.push((along - opening / 2.0, along + opening / 2.0));
        }
    }
    // Merge the gaps that overlap, so that the kept parts never double back.
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (start, end) in gaps {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    // The kept stretches between the gaps.
    let mut keep: Vec<(f64, f64)> = Vec::new();
    let mut from = 0.0;
    for (start, end) in merged {
        if start > from {
            keep.push((from, start.min(total)));
        }
        from = from.max(end);
    }
    if from < total {
        keep.push((from, total));
    }
    keep.into_iter()
        .filter(|(a, b)| b > a)
        .map(|(a, b)| stretch(line, &arc, &points, a, b))
        .filter(|piece| piece.len() >= 2)
        .collect()
}

/// The part of the line between two arc lengths, with its own vertices inside them.
fn stretch(
    line: &[MapCoord],
    arc: &[f64],
    points: &[(f64, f64)],
    from: f64,
    to: f64,
) -> Vec<MapCoord> {
    let at = |s: f64| -> MapCoord {
        let i = arc
            .windows(2)
            .position(|w| s <= w[1])
            .unwrap_or(points.len() - 2);
        let (a, b) = (points[i], points[i + 1]);
        let span = arc[i + 1] - arc[i];
        let t = if span > 0.0 { (s - arc[i]) / span } else { 0.0 };
        MapCoord::new(
            (a.0 + t * (b.0 - a.0)).round() as i32,
            (a.1 + t * (b.1 - a.1)).round() as i32,
        )
    };
    let mut out = vec![at(from)];
    for (k, &s) in arc.iter().enumerate() {
        if s > from && s < to {
            out.push(line[k]);
        }
    }
    out.push(at(to));
    out.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(i32, i32)]) -> Vec<MapCoord> {
        points.iter().map(|&(x, y)| MapCoord::new(x, y)).collect()
    }

    fn ends(pieces: &[Vec<MapCoord>]) -> Vec<((i32, i32), (i32, i32))> {
        pieces
            .iter()
            .map(|p| {
                let (a, b) = (p.first().unwrap(), p.last().unwrap());
                ((a.x, a.y), (b.x, b.y))
            })
            .collect()
    }

    #[test]
    fn a_gate_in_the_middle_leaves_two_pieces_apart_by_the_opening() {
        let fence = line(&[(0, 0), (10_000, 0)]);
        let pieces = cut_at_gates(&fence, &[(5_000.0, 0.0)], 1_000.0);
        assert_eq!(
            ends(&pieces),
            vec![((0, 0), (4_500, 0)), ((5_500, 0), (10_000, 0))]
        );
    }

    #[test]
    fn a_gate_at_the_end_leaves_the_other_piece_only() {
        let fence = line(&[(0, 0), (10_000, 0)]);
        let pieces = cut_at_gates(&fence, &[(0.0, 0.0)], 1_000.0);
        assert_eq!(ends(&pieces), vec![((500, 0), (10_000, 0))]);
    }

    #[test]
    fn the_gate_is_taken_where_it_lies_on_a_corner() {
        // An L: the gate sits on the second leg, 2 000 units up from the corner.
        let fence = line(&[(0, 0), (4_000, 0), (4_000, 4_000)]);
        let pieces = cut_at_gates(&fence, &[(4_000.0, 2_000.0)], 1_000.0);
        assert_eq!(
            ends(&pieces),
            vec![((0, 0), (4_000, 1_500)), ((4_000, 2_500), (4_000, 4_000))]
        );
    }

    #[test]
    fn two_gates_close_together_make_one_opening() {
        let fence = line(&[(0, 0), (10_000, 0)]);
        let pieces = cut_at_gates(&fence, &[(5_000.0, 0.0), (5_300.0, 0.0)], 1_000.0);
        assert_eq!(
            ends(&pieces),
            vec![((0, 0), (4_500, 0)), ((5_800, 0), (10_000, 0))]
        );
    }

    #[test]
    fn a_gate_off_the_line_is_taken_at_its_nearest_point() {
        let fence = line(&[(0, 0), (10_000, 0)]);
        let pieces = cut_at_gates(&fence, &[(5_000.0, 300.0)], 1_000.0);
        assert_eq!(pieces.len(), 2);
    }

    #[test]
    fn no_gate_leaves_the_line_whole() {
        let fence = line(&[(0, 0), (10_000, 0)]);
        assert_eq!(cut_at_gates(&fence, &[], 1_000.0), vec![fence]);
    }

    #[test]
    fn the_inner_vertices_stay_on_their_side() {
        let fence = line(&[(0, 0), (4_000, 0), (8_000, 0)]);
        let pieces = cut_at_gates(&fence, &[(6_000.0, 0.0)], 1_000.0);
        assert_eq!(
            ends(&pieces),
            vec![((0, 0), (5_500, 0)), ((6_500, 0), (8_000, 0))]
        );
        assert_eq!(
            pieces[0].len(),
            3,
            "the corner at 4 000 stays with the first piece"
        );
    }

    fn round(v: f64) -> i32 {
        v.round() as i32
    }

    const FENCES: Barriers = Barriers { fence: 7, wall: 8 };

    fn fence(id: u32, points: &[(i32, i32)]) -> MapObject {
        MapObject {
            symbol_id: id,
            kind: MapObjectKind::Path,
            coords: line(points),
            tags: Vec::new(),
        }
    }

    #[test]
    fn a_fence_from_any_source_opens_at_a_gate_in_reach() {
        // A 1:1000 sprint map enlarges the symbols four times.
        let scale = SymbolScale::new(crate::map_kind::MapKind::Sprint, 1000);
        let opening = OPENING_MM.map_units(scale);
        let alkis = fence(7, &[(0, 0), (40_000, 0)]);
        // The gate lies 1 mm on paper off the line, within reach.
        let gate = (20_000.0, 1_000.0);
        let (cut, _) = open_fences(vec![alkis], FENCES, &[gate], scale);
        assert_eq!(cut.len(), 2, "one piece on each side of the gate");
        let first = cut[0].coords.last().unwrap();
        let second = cut[1].coords.first().unwrap();
        let apart = f64::from(second.x - first.x).hypot(f64::from(second.y - first.y));
        assert!(
            (apart - opening).abs() < 3.0,
            "opening {apart}, norm {opening}"
        );
    }

    #[test]
    fn a_stretch_below_three_millimetres_is_drawn_as_a_wall() {
        // Each side of the gate is 1.5 mm of fence on paper (the shorter one is below 3 mm): the
        // norm draws it with the impassable wall, so it shows on the base map.
        let scale = SymbolScale::new(crate::map_kind::MapKind::Sprint, 4000);
        let shortest = FENCE_MIN_MM.map_units(scale);
        let half = OPENING_MM.map_units(scale) / 2.0 + 0.5 * shortest;
        let (cut, _) = open_fences(
            vec![fence(7, &[(0, 0), (round(2.0 * half), 0)])],
            FENCES,
            &[(half, 0.0)],
            scale,
        );
        assert_eq!(cut.len(), 2);
        assert!(
            cut.iter().all(|o| o.symbol_id == 8),
            "the stretches are walls"
        );
    }

    #[test]
    fn a_stretch_of_three_millimetres_or_more_stays_a_fence() {
        let scale = SymbolScale::new(crate::map_kind::MapKind::Sprint, 4000);
        let shortest = FENCE_MIN_MM.map_units(scale);
        let half = OPENING_MM.map_units(scale) / 2.0 + 1.5 * shortest;
        let (cut, _) = open_fences(
            vec![fence(7, &[(0, 0), (round(2.0 * half), 0)])],
            FENCES,
            &[(half, 0.0)],
            scale,
        );
        assert!(
            cut.iter().all(|o| o.symbol_id == 7),
            "the stretches stay fences"
        );
    }

    #[test]
    fn a_gate_out_of_reach_leaves_the_fence_whole() {
        let scale = SymbolScale::new(crate::map_kind::MapKind::Sprint, 1000);
        let (cut, _) = open_fences(
            vec![fence(7, &[(0, 0), (40_000, 0)])],
            FENCES,
            &[(20_000.0, 50_000.0)],
            scale,
        );
        assert_eq!(cut.len(), 1);
    }

    #[test]
    fn other_objects_keep_their_order_and_shape() {
        let scale = SymbolScale::new(crate::map_kind::MapKind::Sprint, 1000);
        let track = fence(9, &[(0, 0), (40_000, 0)]);
        let (cut, _) = open_fences(
            vec![track.clone(), fence(7, &[(0, 0), (40_000, 0)])],
            FENCES,
            &[(20_000.0, 0.0)],
            scale,
        );
        assert_eq!(cut[0], track, "a path that is no fence stays as it was");
        assert_eq!(cut.len(), 3);
    }

    #[test]
    fn a_closed_ring_cut_near_its_start_stays_one_piece() {
        // The ring of a fence round a pitch: the gate lies 1 mm off its closing side, close to the
        // start vertex, so the stretch that runs over the start vertex is one piece with the rest.
        let scale = SymbolScale::new(crate::map_kind::MapKind::Sprint, 4000);
        // As `osm_objects` builds it: `closed_ring` repeats the first point with the hole and
        // close flags, so the two ends differ in their flags.
        let ring = MapObject {
            coords: crate::omap::closed_ring(&[
                (22_004, 4_130),
                (24_952, 4_033),
                (25_177, 10_987),
                (25_186, 11_299),
                (25_196, 11_597),
                (22_248, 11_691),
                (22_004, 4_130),
            ]),
            ..fence(137, &[])
        };
        assert_ne!(ring.coords.first(), ring.coords.last());
        let before: f64 = ring
            .coords
            .windows(2)
            .map(|w| f64::from(w[1].x - w[0].x).hypot(f64::from(w[1].y - w[0].y)))
            .sum();
        let (cut, _) = open_fences(
            vec![ring],
            Barriers {
                fence: 137,
                wall: 138,
            },
            &[(21_837.0, 5_090.0)],
            scale,
        );
        assert_eq!(cut.len(), 1, "one open piece, the gap in the closing side");
        let after: f64 = cut[0]
            .coords
            .windows(2)
            .map(|w| f64::from(w[1].x - w[0].x).hypot(f64::from(w[1].y - w[0].y)))
            .sum();
        let opening = OPENING_MM.map_units(scale);
        assert!(
            (before - after - opening).abs() < 50.0,
            "the gap is the opening: {}",
            before - after
        );
    }

    #[test]
    fn an_open_gate_needs_an_open_access() {
        let tags = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect()
        };
        assert!(open_gate(&tags(&[("barrier", "gate"), ("access", "yes")])));
        assert!(open_gate(&tags(&[
            ("barrier", "gate"),
            ("access", "permissive")
        ])));
        assert!(open_gate(&tags(&[("barrier", "gate"), ("foot", "yes")])));
        assert!(!open_gate(&tags(&[
            ("barrier", "gate"),
            ("access", "private")
        ])));
        assert!(!open_gate(&tags(&[("barrier", "gate")])));
        assert!(!open_gate(&tags(&[
            ("barrier", "gate"),
            ("access", "yes"),
            ("locked", "yes")
        ])));
        assert!(!open_gate(&tags(&[
            ("barrier", "fence"),
            ("access", "yes")
        ])));
    }

    #[test]
    fn the_open_gate_nodes_are_taken_at_their_map_positions() {
        let georef = Georeferencing::new(
            crate::crs::LatLon {
                lat: 52.58,
                lon: 13.88,
            },
            4000,
            "2026-11-08".parse().unwrap(),
        )
        .unwrap();
        let place = crate::crs::LatLon {
            lat: 52.581,
            lon: 13.882,
        };
        let feature = |access: &str, geometry: OsmGeometry| OsmFeature {
            id: "node/1".to_string(),
            tags: vec![
                ("access".to_string(), access.to_string()),
                ("barrier".to_string(), "gate".to_string()),
            ],
            geometry,
        };
        let gates = open_gate_maps(
            &[
                feature("private", OsmGeometry::Point(place)),
                feature("yes", OsmGeometry::Point(place)),
            ],
            &georef,
        )
        .unwrap();
        let at = georef.geographic_to_map(place).unwrap();
        assert!(at.x > 10_000 && at.y < -10_000, "{at:?}");
        assert_eq!(gates, [(f64::from(at.x), f64::from(at.y))]);
    }

    #[test]
    fn a_fence_of_exactly_three_millimetres_stays_a_fence() {
        let set = crate::omap::SymbolSet::issprom_2019();
        let scale = SymbolScale::new(crate::map_kind::MapKind::Sprint, 4000);
        let (fence_id, wall_id) = (
            set.id_for_code("518").unwrap(),
            set.id_for_code("515").unwrap(),
        );
        let shortest = FENCE_MIN_MM.map_units(scale);
        assert_eq!(shortest.fract(), 0.0);
        let length = shortest as i32;
        let mut objects = [
            fence(fence_id, &[(0, 0), (length, 0)]),
            fence(fence_id, &[(0, 0), (length - 1, 0)]),
        ];
        walls_for_short_fences(&mut objects, &set, scale);
        assert_eq!(objects[0].symbol_id, fence_id);
        assert_eq!(objects[1].symbol_id, wall_id);
    }

    #[test]
    fn the_distance_to_a_slanted_line_is_the_one_to_its_foot_point() {
        // The segment runs 6 to the right and 8 up; the point lies 5 to the side of its middle.
        let line = [(3.0, 5.0), (9.0, 13.0)];
        let distance = distance_to_line(&line, (2.0, 12.0));
        assert!((distance - 5.0).abs() < 1e-12, "{distance}");
    }

    #[test]
    fn a_gate_on_the_first_leg_is_not_taken_at_the_corner() {
        let fence = line(&[(0, 0), (10_000, 0), (10_000, 10_000)]);
        let pieces = cut_at_gates(&fence, &[(5_000.0, 0.0)], 1_000.0);
        assert_eq!(
            ends(&pieces),
            vec![((0, 0), (4_500, 0)), ((5_500, 0), (10_000, 10_000))]
        );
    }

    #[test]
    fn a_doubled_first_vertex_does_not_keep_the_gate_shut() {
        let fence = line(&[(1_000, 2_000), (1_000, 2_000), (11_000, 2_000)]);
        let pieces = cut_at_gates(&fence, &[(6_000.0, 2_000.0)], 1_000.0);
        assert_eq!(
            ends(&pieces),
            vec![
                ((1_000, 2_000), (5_500, 2_000)),
                ((6_500, 2_000), (11_000, 2_000))
            ]
        );
    }

    #[test]
    fn two_gates_far_apart_make_two_openings() {
        let fence = line(&[(0, 0), (10_000, 0)]);
        let pieces = cut_at_gates(&fence, &[(3_000.0, 0.0), (7_000.0, 0.0)], 1_000.0);
        assert_eq!(
            ends(&pieces),
            vec![
                ((0, 0), (2_500, 0)),
                ((3_500, 0), (6_500, 0)),
                ((7_500, 0), (10_000, 0))
            ]
        );
    }

    #[test]
    fn an_end_a_rounding_error_past_the_line_is_on_its_last_segment() {
        let fence = line(&[(0, 0), (1_000, 0)]);
        let piece = stretch(
            &fence,
            &[0.0, 1_000.0],
            &[(0.0, 0.0), (1_000.0, 0.0)],
            500.0,
            1_000.000_001,
        );
        assert_eq!(piece, line(&[(500, 0), (1_000, 0)]));
    }
}
