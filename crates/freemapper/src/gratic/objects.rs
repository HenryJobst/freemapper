// SPDX-License-Identifier: AGPL-3.0-or-later

//! The objects of a map as objects of a `.gratic` layer.

use std::collections::HashMap;

use freemapper_omap::coord::{FLAG_CLOSE, FLAG_CURVE_START, FLAG_HOLE};
use freemapper_omap::{MapCoord, MapDocument, MapObject, MapObjectKind};
use serde_json::{Value, json};

use crate::crs::{Crs, LatLon};
use crate::georef::Georeferencing;

/// The objects of a map and the number of their nodes (a point or a text counts 1).
pub(crate) struct Objects {
    pub(crate) list: Vec<Value>,
    pub(crate) nodes: usize,
}

/// The objects of `map`; `None` when it cannot be placed (no projected CRS freemapper knows) or
/// holds an object whose symbol has no code, or one it shares with another symbol.
pub(crate) fn objects(map: &MapDocument) -> Option<Objects> {
    let georef = georeferencing(map)?;
    let (ref_x, ref_y) = map.georef.map_ref_mm;
    let at = |c: MapCoord| -> Option<(i64, i64)> {
        // `map_to_projected` takes the reference point at the origin of the map.
        let c = crate::omap::MapCoord::new(
            c.x - (ref_x * 1000.0).round() as i32,
            c.y - (ref_y * 1000.0).round() as i32,
        );
        let p = georef.crs().inverse(georef.map_to_projected(c))?;
        Some(((p.lon * 1e9).round() as i64, (p.lat * 1e9).round() as i64))
    };
    let mut built = Objects {
        list: Vec::new(),
        nodes: 0,
    };
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for (code, _) in map.symbol_set.codes() {
        *uses.entry(code).or_default() += 1;
    }
    // Looked up once per symbol: the type is read from the XML of the whole set.
    let mut symbols: HashMap<u32, (&str, Option<u32>)> = HashMap::new();
    for object in map.parts.iter().flat_map(|part| &part.objects) {
        let id = object.symbol_id;
        let (code, symbol_type) = match symbols.get(&id) {
            Some(known) => *known,
            None => {
                let code = map.symbol_set.code_of(id)?;
                if uses.get(code) != Some(&1) {
                    return None;
                }
                let known = (code, map.symbol_set.symbol_type(id));
                symbols.insert(id, known);
                known
            }
        };
        match &object.kind {
            MapObjectKind::Point { rotation_rad } => {
                let (x, y) = at(*object.coords.first()?)?;
                let point = json!({"kind": "point", "at": [x, y]});
                built.push(code, turned(point, *rotation_rad), 1);
            }
            MapObjectKind::Text {
                text, rotation_rad, ..
            } => {
                let (x, y) = at(*object.coords.first()?)?;
                let text = json!({"kind": "text", "at": [x, y], "text": text});
                built.push(code, turned(text, *rotation_rad), 1);
            }
            MapObjectKind::Path => built.path(code, symbol_type, object, &at)?,
        }
    }
    Some(built)
}

/// `object` with its rotation as Gratic writes it: degrees clockwise, left out when there is none.
fn turned(mut object: Value, rotation_rad: f64) -> Value {
    if rotation_rad != 0.0 {
        object["angle"] = json!(-rotation_rad.to_degrees());
    }
    object
}

pub(super) fn georeferencing(map: &MapDocument) -> Option<Georeferencing> {
    let spec = map.georef.crs_spec.as_deref()?;
    let number = |after: &str| -> Option<u32> {
        let rest = &spec[spec.find(after)? + after.len()..];
        rest.split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    };
    let lower = number("epsg:").or_else(|| number("EPSG:"));
    let epsg = lower.or_else(|| {
        (spec.contains("+proj=utm") && on_etrs89_or_wgs84(spec))
            .then(|| number("+zone="))?
            .map(|zone| 25800 + zone)
    })?;
    // Only a UTM zone: freemapper writes no map in another grid yet.
    Crs::from_epsg(epsg).and_then(Crs::utm_zone)?;
    let (easting, northing) = map.georef.ref_projected?;
    Some(Georeferencing {
        scale_denominator: map.georef.scale_denominator,
        epsg,
        ref_geographic: LatLon { lat: 0.0, lon: 0.0 },
        ref_projected: crate::crs::ProjectedPoint { easting, northing },
        declination_deg: map.georef.declination_deg,
        convergence_deg: map.georef.declination_deg - map.georef.grivation_deg,
        grid_scale_factor: map.georef.combined_scale_factor,
    })
}

/// Whether a PROJ.4 text lies on a datum that freemapper's UTM zones can stand for, north.
fn on_etrs89_or_wgs84(spec: &str) -> bool {
    let words: Vec<&str> = spec.split_whitespace().collect();
    let has = |word: &str| words.contains(&word);
    let shifted = words
        .iter()
        .filter_map(|word| word.strip_prefix("+towgs84="))
        .flat_map(|shift| shift.split(','))
        .any(|part| part.parse::<f64>() != Ok(0.0));
    (has("+datum=WGS84") || has("+ellps=GRS80") || has("+ellps=WGS84"))
        && !has("+south")
        && !shifted
}

/// A node of a ring with its Bézier handles, in map coordinates.
struct Node {
    at: MapCoord,
    into: Option<MapCoord>,
    out: Option<MapCoord>,
}

/// The rings of a path object and whether each is closed.
fn rings(coords: &[MapCoord]) -> Vec<(Vec<Node>, bool)> {
    let node = |at, into| Node {
        at,
        into,
        out: None,
    };
    let mut rings = Vec::new();
    let mut ring: Vec<Node> = Vec::new();
    let (mut i, mut into) = (0, None);
    while i < coords.len() {
        let c = coords[i];
        ring.push(node(c, into.take()));
        if c.flags & (FLAG_HOLE | FLAG_CLOSE) != 0 || i + 1 == coords.len() {
            let closed = c.flags & FLAG_CLOSE != 0;
            if closed && ring.len() > 1 {
                // The closing node repeats the first; the handle into it moves there.
                if let Some(last) = ring.pop() {
                    ring[0].into = last.into;
                }
            }
            rings.push((std::mem::take(&mut ring), closed));
            i += 1;
        } else if c.flags & FLAG_CURVE_START != 0 && i + 3 < coords.len() {
            if let Some(last) = ring.last_mut() {
                last.out = Some(coords[i + 1]);
            }
            into = Some(coords[i + 2]);
            i += 3;
        } else {
            i += 1;
        }
    }
    rings
}

/// Closes a line that returns to its start without saying so, as Gratic's own import does.
fn close_on_itself((nodes, closed): &mut (Vec<Node>, bool)) {
    let returns = nodes.len() > 3
        && nodes
            .first()
            .zip(nodes.last())
            .is_some_and(|(a, b)| (a.at.x, a.at.y) == (b.at.x, b.at.y));
    if !*closed && returns {
        if let Some(last) = nodes.pop() {
            nodes[0].into = last.into;
        }
        *closed = true;
    }
}

impl Objects {
    fn push(&mut self, code: &str, mut object: Value, nodes: usize) {
        object["id"] = json!(format!("o{}", self.list.len() + 1));
        object["code"] = json!(code);
        self.list.push(object);
        self.nodes += nodes;
    }

    fn path(
        &mut self,
        code: &str,
        symbol_type: Option<u32>,
        object: &MapObject,
        at: &impl Fn(MapCoord) -> Option<(i64, i64)>,
    ) -> Option<()> {
        let rings = rings(&object.coords);
        // An area takes its holes with it; a line's parts are lines of their own.
        let area = match symbol_type {
            Some(4) => true,
            Some(16) => rings.first().is_some_and(|(_, closed)| *closed),
            _ => false,
        };
        let written = |ring: &[Node]| -> Option<Vec<Value>> {
            ring.iter()
                .map(|node| {
                    let (x, y) = at(node.at)?;
                    let handle = |c: Option<MapCoord>| -> Option<Value> {
                        let Some(c) = c else {
                            return Some(Value::Null);
                        };
                        let (cx, cy) = at(c)?;
                        Some(json!([cx - x, cy - y]))
                    };
                    Some(if node.into.is_none() && node.out.is_none() {
                        json!([x, y])
                    } else {
                        json!([x, y, handle(node.into)?, handle(node.out)?])
                    })
                })
                .collect()
        };
        let nodes = |ring: &(Vec<Node>, bool)| ring.0.len();
        // Gratic takes no path without a ring; a line without one gives none below.
        if area && !rings.is_empty() {
            let count = rings.iter().map(nodes).sum();
            let all: Option<Vec<Vec<Value>>> = rings.iter().map(|(r, _)| written(r)).collect();
            self.push(
                code,
                json!({"kind": "path", "rings": all?, "closed": true}),
                count,
            );
        } else if !area {
            for mut ring in rings {
                close_on_itself(&mut ring);
                let line = written(&ring.0)?;
                let mut path = json!({"kind": "path", "rings": [line]});
                // Gratic takes `closed` only as true.
                if ring.1 {
                    path["closed"] = json!(true);
                }
                self.push(code, path, ring.0.len());
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::crs::{Crs, LatLon};

    const SCHOOL: LatLon = LatLon {
        lat: 52.5401,
        lon: 13.8442,
    };

    /// A map at 1:1000 around `objects`: symbol 0 a point, 1 a line, 2 an area, 3 a text.
    fn map(objects: &str, map_ref: &str, spec: &str) -> MapDocument {
        let p = Crs::Utm33.forward(SCHOOL);
        let (x, y) = (p.easting, p.northing);
        freemapper_omap::read::read_map(&format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<map xmlns="http://openorienteering.org/apps/mapper/xml/v2" version="9">
<georeferencing scale="1000" declination="0" grivation="0">{map_ref}<projected_crs id="EPSG"><spec language="PROJ.4">{spec}</spec><ref_point x="{x}" y="{y}"/></projected_crs></georeferencing>
<colors count="0"></colors>
<symbols count="4" id="Test"><symbol type="1" id="0" code="p" name="p"><point_symbol/></symbol><symbol type="2" id="1" code="l" name="l"><line_symbol/></symbol><symbol type="4" id="2" code="a" name="a"><area_symbol/></symbol><symbol type="8" id="3" code="t" name="t"><text_symbol/></symbol></symbols>
<parts count="1" current="0"><part name="p"><objects count="1">{objects}</objects></part></parts>
<templates count="0"/>
</map>"#
        ))
        .unwrap()
    }

    fn built(objects: &str) -> Vec<Value> {
        super::objects(&map(objects, "", "+init=epsg:25833"))
            .unwrap()
            .list
    }

    fn pair(v: &Value) -> (i64, i64) {
        (v[0].as_i64().unwrap(), v[1].as_i64().unwrap())
    }

    fn near(v: &Value, lon: f64, lat: f64) {
        let (x, y) = pair(v);
        assert!((x - (lon * 1e9).round() as i64).abs() <= 100, "{x} {lon}");
        assert!((y - (lat * 1e9).round() as i64).abs() <= 100, "{y} {lat}");
    }

    fn point(x: i32, y: i32) -> String {
        format!(r#"<object type="0" symbol="0"><coords count="1">{x} {y};</coords></object>"#)
    }

    #[test]
    fn a_position_is_in_wgs84() {
        let list = built(&point(0, 0));
        assert_eq!(list[0]["code"], "p");
        assert_eq!(list[0]["kind"], "point");
        assert_eq!(list[0]["id"], "o1");
        near(&list[0]["at"], SCHOOL.lon, SCHOOL.lat);
        // 10 mm on paper at 1:1000 are 10 m on the ground.
        let ground = Crs::Utm33.forward(SCHOOL);
        let east = Crs::Utm33
            .inverse(crate::crs::ProjectedPoint {
                easting: ground.easting + 10.0,
                northing: ground.northing,
            })
            .unwrap();
        near(&built(&point(10_000, 0))[0]["at"], east.lon, east.lat);
        // The reference point of the map is at 10 mm: a point there lies on the school.
        let shifted = super::objects(&map(
            &point(10_000, 0),
            r#"<ref_point x="10" y="0"/>"#,
            "+proj=utm +zone=33 +datum=WGS84",
        ))
        .unwrap();
        near(&shifted.list[0]["at"], SCHOOL.lon, SCHOOL.lat);
    }

    #[test]
    fn an_unknown_crs_or_symbol_gives_none() {
        assert!(super::objects(&map(&point(0, 0), "", "+proj=tmerc +lon_0=19")).is_none());
        let stray = r#"<object type="0" symbol="9"><coords count="1">0 0;</coords></object>"#;
        assert!(super::objects(&map(stray, "", "+init=epsg:25833")).is_none());
        // NZTM2000 is known to the shared library, but no map of freemapper is in it yet.
        assert!(super::objects(&map(&point(0, 0), "", "+init=epsg:2193")).is_none());
    }

    #[test]
    fn an_area_has_holes_and_no_closing_node() {
        let area = r#"<object type="1" symbol="2"><coords count="10">0 0;9000 0;9000 9000;0 9000;0 0 18;3000 3000;6000 3000;6000 6000;3000 6000;3000 3000 18;</coords></object>"#;
        let built = super::objects(&map(area, "", "+init=epsg:25833")).unwrap();
        let object = &built.list[0];
        assert_eq!(object["kind"], "path");
        assert_eq!(object["closed"], true);
        let rings = object["rings"].as_array().unwrap();
        assert_eq!(rings.len(), 2);
        assert_eq!(rings[0].as_array().unwrap().len(), 4);
        assert_eq!(rings[1].as_array().unwrap().len(), 4);
        assert_eq!(rings[0][0].as_array().unwrap().len(), 2);
        assert_eq!(built.nodes, 8);
    }

    #[test]
    fn a_curve_has_handles_as_offsets() {
        // A closed ring of one straight side and one curve back to the start.
        let area = r#"<object type="1" symbol="2"><coords count="5">0 0;9000 0 1;9000 3000;3000 9000;0 0 18;</coords></object>"#;
        let ring = built(area)[0]["rings"][0].clone();
        assert_eq!(ring.as_array().unwrap().len(), 2);
        let (first, second) = (&ring[0], &ring[1]);
        assert_eq!(
            first[3],
            Value::Null,
            "the straight side leaves the first node"
        );
        assert_eq!(second[2], Value::Null, "and enters the second");
        // The closing handle moved to the first node: its offset leads to 3000 9000.
        let control = &built(&point(3000, 9000))[0]["at"];
        let (x, y) = pair(first);
        let (dx, dy) = pair(&first[2]);
        let (cx, cy) = pair(control);
        assert!((x + dx - cx).abs() <= 1 && (y + dy - cy).abs() <= 1);
        let control = &built(&point(9000, 3000))[0]["at"];
        let (x, y) = pair(second);
        let (dx, dy) = pair(&second[3]);
        let (cx, cy) = pair(control);
        assert!((x + dx - cx).abs() <= 1 && (y + dy - cy).abs() <= 1);
    }

    #[test]
    fn the_parts_of_a_line_are_objects_of_their_own() {
        let line = r#"<object type="1" symbol="1"><coords count="7">0 0;1000 0 16;2000 0;3000 0;3000 1000;2000 1000;2000 0 18;</coords></object>"#;
        let list = built(line);
        assert_eq!(list.len(), 2);
        // Gratic takes `closed` only as true: an open line has none.
        assert!(list[0].get("closed").is_none());
        assert_eq!(list[0]["rings"][0].as_array().unwrap().len(), 2);
        assert_eq!(list[1]["closed"], true);
        assert_eq!(list[1]["rings"][0].as_array().unwrap().len(), 4);
        assert_eq!(list[1]["id"], "o2");
    }

    #[test]
    fn a_line_that_ends_where_it_starts_is_closed() {
        let line = r#"<object type="1" symbol="1"><coords count="4">0 0;1000 0;1000 1000;0 0;</coords></object>"#;
        let list = built(line);
        assert_eq!(list[0]["closed"], true);
        assert_eq!(list[0]["rings"][0].as_array().unwrap().len(), 3);
        // There and back again is no ring.
        let spur =
            r#"<object type="1" symbol="1"><coords count="3">0 0;1000 0;0 0;</coords></object>"#;
        assert!(built(spur)[0].get("closed").is_none());
    }

    #[test]
    fn only_a_utm_zone_on_the_datum_of_etrs89_or_wgs84_is_read() {
        let zone = |rest: &str| {
            let spec = format!("+proj=utm +zone=33 {rest}");
            super::objects(&map(&point(0, 0), "", &spec)).is_some()
        };
        assert!(zone(
            "+ellps=GRS80 +towgs84=0,0,0,0,0,0,0 +units=m +no_defs"
        ));
        assert!(zone("+datum=WGS84"));
        // ED50: the same numbers name a place some 200 m away.
        assert!(!zone("+ellps=intl +towgs84=-87,-98,-121"));
        assert!(!zone("+ellps=GRS80 +towgs84=-87,-98,-121"));
        assert!(!zone("+datum=WGS84 +south"));
    }

    /// OOM turns counter-clockwise in radians, Gratic clockwise in degrees.
    #[test]
    fn a_rotation_is_an_angle_clockwise_in_degrees() {
        let turned = r#"<object type="0" symbol="0" rotation="0.523599"><coords count="1">0 0;</coords></object>"#;
        let angle = built(turned)[0]["angle"].as_f64().unwrap();
        assert!((angle + 30.0).abs() < 0.001, "{angle}");
        let text = r#"<object type="4" symbol="3" rotation="-1.570796" h_align="0" v_align="0"><coords count="1">0 0;</coords><text>a</text></object>"#;
        let angle = built(text)[0]["angle"].as_f64().unwrap();
        assert!((angle - 90.0).abs() < 0.001, "{angle}");
        assert!(built(&point(0, 0))[0].get("angle").is_none());
    }

    /// Gratic takes no path without a ring.
    #[test]
    fn a_path_without_coordinates_is_left_out() {
        for symbol in [1, 2] {
            let empty = format!(
                r#"<object type="1" symbol="{symbol}"><coords count="0"></coords></object>"#
            );
            assert_eq!(built(&empty), Vec::<Value>::new(), "{symbol}");
        }
    }

    #[test]
    fn a_text_keeps_its_words() {
        let text = r#"<object type="4" symbol="3" h_align="1" v_align="2"><coords count="1">0 0;</coords><text>a &amp; b</text></object>"#;
        let list = built(text);
        assert_eq!(list[0]["kind"], "text");
        assert_eq!(list[0]["text"], json!("a & b"));
        near(&list[0]["at"], SCHOOL.lon, SCHOOL.lat);
    }
}
