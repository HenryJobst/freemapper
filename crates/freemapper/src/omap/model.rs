// SPDX-License-Identifier: AGPL-3.0-or-later

//! In-memory model of an OOM map document.

use super::coord::{FLAG_CLOSE, FLAG_HOLE, MapCoord};
use super::symbol_set::SymbolSet;
use crate::georef::Georeferencing;

#[derive(Debug, Clone, PartialEq)]
pub enum MapObjectKind {
    Point {
        rotation_rad: f64,
    },
    Path,
    /// Text at a single anchor; alignments as in OOM (`h_align` 0 left, 1 centre, 2 right;
    /// `v_align` 0 baseline, 1 top, 2 centre, 3 bottom).
    Text {
        text: String,
        h_align: u8,
        v_align: u8,
    },
}

/// A single map object with symbol, geometry and tags.
#[derive(Debug, Clone, PartialEq)]
pub struct MapObject {
    pub symbol_id: u32,
    pub kind: MapObjectKind,
    pub coords: Vec<MapCoord>,
    pub tags: Vec<(String, String)>,
}

impl MapObject {
    /// Whether the last coordinate carries the close flag, which is what closes a path in OOM.
    pub fn is_closed(&self) -> bool {
        self.coords
            .last()
            .is_some_and(|c| c.flags & FLAG_CLOSE != 0)
    }

    /// Whether the first and the last coordinate lie on each other, closed or not.
    pub fn ends_meet(&self) -> bool {
        match self.coords.as_slice() {
            [first, .., last] => (first.x, first.y) == (last.x, last.y),
            _ => false,
        }
    }

    /// A closed line: closed in OOM's sense, or ending where it starts.
    pub fn is_loop(&self) -> bool {
        self.is_closed() || self.ends_meet()
    }

    /// The runs of coordinates that each end at a close flag; what follows the last one is a run
    /// of its own.
    pub fn rings(&self) -> impl Iterator<Item = &[MapCoord]> {
        self.coords.split_inclusive(|c| c.flags & FLAG_CLOSE != 0)
    }

    pub fn is_point(&self) -> bool {
        matches!(self.kind, MapObjectKind::Point { .. })
    }

    /// The value of the first tag with `key`.
    pub fn tag(&self, key: &str) -> Option<&str> {
        self.tags
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Whether any tag is `key` with `value`; a key may stand more than once.
    pub fn has_tag(&self, key: &str, value: &str) -> bool {
        self.tags.iter().any(|(k, v)| k == key && v == value)
    }
}

/// A group of map objects (OOM part).
#[derive(Debug, Clone, PartialEq)]
pub struct MapPart {
    pub name: String,
    pub objects: Vec<MapObject>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateKind {
    /// Raster image located by a world file (`TemplateImage`).
    Image,
    Gdal,
    Ogr,
    Map,
}

/// Reference to a template file, relative to the map file.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateRef {
    pub kind: TemplateKind,
    pub relpath: String,
    pub georeferenced: bool,
    pub crs_spec: Option<String>,
    pub visible: bool,
    pub opacity: f32,
    /// Drawn below the map objects (rasters) rather than above them.
    pub behind_map: bool,
}

/// A complete OOM map document.
#[derive(Debug, Clone, PartialEq)]
pub struct MapDocument {
    pub notes: String,
    pub georef: Georeferencing,
    pub symbol_set: SymbolSet,
    pub parts: Vec<MapPart>,
    pub templates: Vec<TemplateRef>,
}

/// Builds one closed ring: drops a duplicate closing input point, then repeats the first point
/// with the hole and close flags (18), as OOM expects for every ring of an area.
pub fn closed_ring(points: &[(i32, i32)]) -> Vec<MapCoord> {
    let mut ring: Vec<MapCoord> = points.iter().map(|&(x, y)| MapCoord::new(x, y)).collect();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    if let Some(&first) = ring.first() {
        ring.push(MapCoord {
            flags: FLAG_HOLE | FLAG_CLOSE,
            ..first
        });
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(coords: Vec<MapCoord>) -> MapObject {
        MapObject {
            symbol_id: 1,
            kind: MapObjectKind::Path,
            coords,
            tags: vec![("freemapper:source".into(), "osm".into())],
        }
    }

    #[test]
    fn a_path_is_closed_by_the_flag_of_its_last_coordinate() {
        let ring = closed_ring(&[(0, 0), (10, 0), (10, 10)]);
        assert!(path(ring.clone()).is_closed());
        assert!(path(ring.clone()).ends_meet());

        // Closed by the flag alone, as a ring read from elsewhere may be.
        let mut flagged = vec![
            MapCoord::new(0, 0),
            MapCoord::new(10, 0),
            MapCoord::new(10, 10),
        ];
        flagged[2].flags = FLAG_CLOSE;
        assert!(path(flagged.clone()).is_closed());
        assert!(!path(flagged).ends_meet());

        // Ends that meet without the flag are a line in OOM.
        let met: Vec<MapCoord> = ring.iter().map(|c| MapCoord::new(c.x, c.y)).collect();
        assert!(!path(met.clone()).is_closed());
        assert!(path(met.clone()).ends_meet());
        assert!(path(met).is_loop());
        assert!(path(ring).is_loop());

        for short in [vec![], vec![MapCoord::new(0, 0)]] {
            assert!(!path(short.clone()).is_closed());
            assert!(!path(short).ends_meet());
        }
    }

    #[test]
    fn rings_end_at_the_close_flag() {
        let mut coords = closed_ring(&[(0, 0), (10, 0), (10, 10)]);
        coords.extend(closed_ring(&[(2, 2), (4, 2), (4, 4)]));
        coords.push(MapCoord::new(7, 7));
        let object = path(coords);
        let lengths: Vec<usize> = object.rings().map(<[MapCoord]>::len).collect();
        assert_eq!(lengths, [4, 4, 1]);
        assert_eq!(path(vec![]).rings().count(), 0);
    }

    #[test]
    fn a_tag_is_read_by_its_key() {
        let object = path(vec![]);
        assert_eq!(object.tag("freemapper:source"), Some("osm"));
        assert_eq!(object.tag("osm"), None);
        assert!(object.has_tag("freemapper:source", "osm"));
        assert!(!object.has_tag("freemapper:source", "alkis"));
        assert!(!object.is_point());
    }
}
