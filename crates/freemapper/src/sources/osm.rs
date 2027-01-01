// SPDX-License-Identifier: AGPL-3.0-or-later

//! OpenStreetMap data (ODbL) from the Geofabrik extracts: one per state, and one per government
//! district (Regierungsbezirk) in North Rhine-Westphalia.

use crate::note::{Arg, Note, note};
use freemapper_adapter_api::geometry::RegionBox;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::fetch::{download_with_retries, get_patiently};
use freemapper_adapter_api::fs::fresh_part_name;
use freemapper_adapter_api::info::OsmExtractInfo;
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use freemapper_adapter_api::records::AdapterId;
use rayon::iter::{ParallelBridge, ParallelIterator};

use crate::adapters::{RegionAdapter, Registry, registry};
use crate::area::GeoBox;
use crate::crs::LatLon;
use crate::fetch::{Cache, FetchError, FetchMode, Fetcher};
use crate::sources::region::{regions_for_in, within_margin};

/// OSM tags as key/value pairs, sorted by key.
pub type Tags = Vec<(String, String)>;

/// Decides which tagged elements to read; called from several threads.
pub type TagFilter<'a> = &'a (dyn Fn(&[(String, String)]) -> bool + Sync);

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("OSM data: {message}")]
pub struct OsmError {
    pub message: String,
}

fn osm_error(message: impl std::fmt::Display) -> OsmError {
    OsmError {
        message: message.to_string(),
    }
}

/// Geometry of an OSM feature; a closed way is a line whose last point repeats the first.
#[derive(Debug, Clone, PartialEq)]
pub enum OsmGeometry {
    Point(LatLon),
    Line(Vec<LatLon>),
    /// The polygons of a multipolygon relation, each with its holes.
    Area(Vec<OsmPolygon>),
}

/// A polygon of a multipolygon relation: closed rings whose last point repeats the first.
#[derive(Debug, Clone, PartialEq)]
pub struct OsmPolygon {
    pub outer: Vec<LatLon>,
    pub holes: Vec<Vec<LatLon>>,
}

/// A tagged node or way, or a multipolygon relation.
#[derive(Debug, Clone, PartialEq)]
pub struct OsmFeature {
    /// `node/<id>`, `way/<id>` or `relation/<id>`.
    pub id: String,
    pub tags: Tags,
    pub geometry: OsmGeometry,
}

fn sorted_tags<'a>(tags: impl Iterator<Item = (&'a str, &'a str)>) -> Tags {
    let mut tags: Tags = tags.map(|(k, v)| (k.to_string(), v.to_string())).collect();
    tags.sort();
    tags
}

/// How far round the area a node still counts for the choice of the ways to read, in degrees
/// (about 11 km of latitude): a way with a segment across the area has a node this near it, unless
/// the segment is longer than that.
const WAYS_REACH_DEGREES: f64 = 0.1;

/// Where a blob of an extract lies and what a later pass can find in it. The ways and the
/// positions of their nodes are read from the few blobs that can hold them instead of the whole
/// extract, which of a country takes minutes to unpack.
struct BlobIndex {
    offset: osmpbf::ByteOffset,
    ways: bool,
    /// The lowest and the highest node id.
    node_ids: Option<(i64, i64)>,
}

/// What `map` finds in the blobs at `offsets`, read in parallel and in no order.
fn read_blobs<T: Send>(
    path: &Path,
    offsets: Vec<osmpbf::ByteOffset>,
    map: impl Fn(osmpbf::Element<'_>) -> Option<T> + Sync,
) -> Result<Vec<T>, OsmError> {
    let mut reader = osmpbf::BlobReader::seekable_from_path(path).map_err(in_file(path))?;
    offsets
        .into_iter()
        .map(move |offset| reader.blob_from_offset(offset))
        .par_bridge()
        .map(|blob| match blob?.decode()? {
            osmpbf::BlobDecode::OsmData(block) => {
                Ok(block.elements().filter_map(&map).collect::<Vec<T>>())
            }
            _ => Ok(Vec::new()),
        })
        .try_reduce(Vec::new, |mut all, more| {
            all.extend(more);
            Ok(all)
        })
        .map_err(|e: osmpbf::Error| in_file(path)(e))
}

/// The ways of the area: a wanted way with a node in `inside` (the nodes near the area), and every
/// way of `members`, which can reach round the area without a node in it. A country holds millions
/// of buildings; only those of the area are kept.
fn read_ways(
    path: &Path,
    blobs: &[BlobIndex],
    members: &std::collections::HashSet<i64>,
    inside: &std::collections::HashSet<i64>,
    wanted: TagFilter<'_>,
) -> Result<Vec<(i64, Tags, Vec<i64>)>, OsmError> {
    let offsets = blobs.iter().filter(|b| b.ways).map(|b| b.offset).collect();
    read_blobs(path, offsets, |element| {
        let osmpbf::Element::Way(w) = element else {
            return None;
        };
        let member = members.contains(&w.id());
        // Most ways lie far off: nothing is copied from them.
        if !member && !w.refs().any(|r| inside.contains(&r)) {
            return None;
        }
        let tags = sorted_tags(w.tags());
        (member || (!tags.is_empty() && wanted(&tags))).then(|| (w.id(), tags, w.refs().collect()))
    })
}

/// The positions of nodes by id, as a sorted table. A map of a country's multipolygons holds
/// millions of nodes: the table takes 24 bytes each, where a hash map built from the list of
/// what was found took that list and up to twice its own size while it grew.
#[derive(Debug, Default)]
struct Coords(Vec<(i64, LatLon)>);

impl Coords {
    fn get(&self, id: &i64) -> Option<&LatLon> {
        let at = self.0.binary_search_by_key(id, |(node, _)| *node).ok()?;
        Some(&self.0[at].1)
    }
}

/// The positions of the nodes of `ways`, also those outside the area.
fn read_coords(
    path: &Path,
    blobs: &[BlobIndex],
    ways: &[(i64, Tags, Vec<i64>)],
) -> Result<Coords, OsmError> {
    use osmpbf::Element;
    let mut needed: Vec<i64> = ways
        .iter()
        .flat_map(|(_, _, refs)| refs.iter().copied())
        .collect();
    needed.sort_unstable();
    needed.dedup();
    let offsets = blobs
        .iter()
        .filter(|b| {
            b.node_ids.is_some_and(|(low, high)| {
                needed
                    .get(needed.partition_point(|&id| id < low))
                    .is_some_and(|&id| id <= high)
            })
        })
        .map(|b| b.offset)
        .collect();
    let at = |id: i64, lat: f64, lon: f64| {
        needed
            .binary_search(&id)
            .is_ok()
            .then_some((id, LatLon { lat, lon }))
    };
    let mut found = read_blobs(path, offsets, |element| match element {
        Element::Node(n) => at(n.id(), n.lat(), n.lon()),
        Element::DenseNode(n) => at(n.id(), n.lat(), n.lon()),
        _ => None,
    })?;
    // A node an extract holds twice counts once, as in a map by id.
    found.sort_unstable_by_key(|(id, _)| *id);
    found.dedup_by_key(|(id, _)| *id);
    found.shrink_to_fit();
    Ok(Coords(found))
}

/// The area with the margin in which a node makes its way a candidate to read.
fn ways_reach(area: &GeoBox) -> GeoBox {
    GeoBox {
        min_lat: area.min_lat - WAYS_REACH_DEGREES,
        min_lon: area.min_lon - WAYS_REACH_DEGREES,
        max_lat: area.max_lat + WAYS_REACH_DEGREES,
        max_lon: area.max_lon + WAYS_REACH_DEGREES,
    }
}

/// What the first read keeps of a node: the node itself when it is wanted, and its id when it
/// lies inside `reach`, which holds the area.
fn scanned_node<'a>(
    id: i64,
    lat: f64,
    lon: f64,
    tags: impl Iterator<Item = (&'a str, &'a str)>,
    wanted_node: &dyn Fn(i64, f64, f64, Tags) -> Option<(i64, OsmFeature)>,
    reach: &GeoBox,
) -> (Vec<(i64, OsmFeature)>, Vec<Relation>, Vec<i64>) {
    if !reach.contains(LatLon { lat, lon }) {
        return Default::default();
    }
    (
        wanted_node(id, lat, lon, sorted_tags(tags))
            .into_iter()
            .collect(),
        Vec::new(),
        vec![id],
    )
}

/// A `type=multipolygon` relation whose tags are wanted: its way members and their roles.
struct Relation {
    id: i64,
    tags: Tags,
    /// (way id, is an inner ring); an empty role counts as outer.
    members: Vec<(i64, bool)>,
}

/// The tagged nodes inside `area`, the tagged ways that touch it or are an area round it and the
/// multipolygon relations touching it, for which `wanted` holds. Ways and relations keep all
/// their nodes, also those outside `area`. A relation takes the tags of the relation itself; its member ways need
/// none. An outer way whose tags the relation repeats (old-style tagging) is left out, so the
/// area is not drawn twice. Nodes come first, then ways and relations by id.
pub fn read_extract(
    path: &Path,
    area: &GeoBox,
    wanted: TagFilter<'_>,
) -> Result<Vec<OsmFeature>, OsmError> {
    Ok(read_extract_with_way_nodes(path, area, wanted, None)?.features)
}

/// The selected features and, on request, their way-to-node references.
pub(crate) struct SelectedExtract {
    pub features: Vec<OsmFeature>,
    pub way_nodes: HashMap<i64, Vec<i64>>,
}

/// With an extra node filter, also return the references of the selected ways.
pub(crate) fn read_extract_with_way_nodes(
    path: &Path,
    area: &GeoBox,
    wanted: TagFilter<'_>,
    extra_nodes: Option<TagFilter<'_>>,
) -> Result<SelectedExtract, OsmError> {
    use osmpbf::{Element, RelMemberType};
    let node_wanted =
        |tags: &[(String, String)]| wanted(tags) || extra_nodes.is_some_and(|filter| filter(tags));
    let node = |id: i64, lat: f64, lon: f64, tags: Tags| -> Option<(i64, OsmFeature)> {
        let p = LatLon { lat, lon };
        (!tags.is_empty() && area.contains(p) && node_wanted(&tags)).then(|| {
            (
                id,
                OsmFeature {
                    id: format!("node/{id}"),
                    tags,
                    geometry: OsmGeometry::Point(p),
                },
            )
        })
    };
    let relation = |r: &osmpbf::Relation<'_>| -> Option<Relation> {
        let tags = sorted_tags(r.tags());
        if !tags.iter().any(|(k, v)| k == "type" && v == "multipolygon") || !wanted(&tags) {
            return None;
        }
        let members = r
            .members()
            .filter(|m| m.member_type == RelMemberType::Way)
            .map(|m| (m.member_id, m.role().unwrap_or("") == "inner"))
            .collect();
        Some(Relation {
            id: r.id(),
            tags,
            members,
        })
    };
    let reach = ways_reach(area);
    let scanned = |element: Element<'_>| match element {
        Element::Node(n) => scanned_node(n.id(), n.lat(), n.lon(), n.tags(), &node, &reach),
        Element::DenseNode(n) => scanned_node(n.id(), n.lat(), n.lon(), n.tags(), &node, &reach),
        Element::Relation(r) => (Vec::new(), relation(&r).into_iter().collect(), Vec::new()),
        Element::Way(_) => Default::default(),
    };
    type Scan = (
        Vec<(i64, OsmFeature)>,
        Vec<Relation>,
        Vec<i64>,
        Vec<BlobIndex>,
    );
    fn join(mut all: Scan, more: Scan) -> Scan {
        all.0.extend(more.0);
        all.1.extend(more.1);
        all.2.extend(more.2);
        all.3.extend(more.3);
        all
    }
    let (mut nodes, mut relations, inside, blobs) = osmpbf::BlobReader::seekable_from_path(path)
        .map_err(in_file(path))?
        .par_bridge()
        .map(|blob| {
            let blob = blob?;
            let mut scan = Scan::default();
            if let osmpbf::BlobDecode::OsmData(block) = blob.decode()? {
                let mut ways = false;
                let mut node_ids: Option<(i64, i64)> = None;
                for element in block.elements() {
                    let node_id = match &element {
                        Element::Node(n) => Some(n.id()),
                        Element::DenseNode(n) => Some(n.id()),
                        Element::Way(_) => {
                            ways = true;
                            None
                        }
                        Element::Relation(_) => None,
                    };
                    if let Some(id) = node_id {
                        let (low, high) = node_ids.unwrap_or((id, id));
                        node_ids = Some((low.min(id), high.max(id)));
                    }
                    let (more_nodes, more_relations, more_inside) = scanned(element);
                    scan.0.extend(more_nodes);
                    scan.1.extend(more_relations);
                    scan.2.extend(more_inside);
                }
                scan.3.extend(blob.offset().map(|offset| BlobIndex {
                    offset,
                    ways,
                    node_ids,
                }));
            }
            Ok(scan)
        })
        .try_reduce(Scan::default, |a, b| Ok(join(a, b)))
        .map_err(|e: osmpbf::Error| in_file(path)(e))?;
    nodes.sort_by_key(|(id, _)| *id);
    relations.sort_by_key(|r| r.id);

    let members: std::collections::HashSet<i64> = relations
        .iter()
        .flat_map(|r| r.members.iter().map(|(way, _)| *way))
        .collect();
    let inside: std::collections::HashSet<i64> = inside.into_iter().collect();
    let mut ways = read_ways(path, &blobs, &members, &inside, wanted)?;
    let coords = read_coords(path, &blobs, &ways)?;
    ways.sort_by_key(|(id, _, _)| *id);

    // Relations first: which outer ways they draw already.
    let by_id: std::collections::HashMap<i64, &Vec<i64>> =
        ways.iter().map(|(id, _, refs)| (*id, refs)).collect();
    let mut drawn: Vec<OsmFeature> = Vec::new();
    // Outer member ways and the tags of the relation that draws them.
    let mut covered: std::collections::HashMap<i64, Vec<&Tags>> = std::collections::HashMap::new();
    for relation in &relations {
        let segments = |inner: bool| -> Vec<Vec<(i64, LatLon)>> {
            relation
                .members
                .iter()
                .filter(|(_, is_inner)| *is_inner == inner)
                .filter_map(|(way, _)| by_id.get(way))
                .filter_map(|refs| {
                    refs.iter()
                        .map(|r| coords.get(r).map(|p| (*r, *p)))
                        .collect()
                })
                .collect()
        };
        let (polygons, unclosed) = assemble_polygons(segments(false), segments(true));
        if cfg!(debug_assertions) && unclosed > 0 {
            eprintln!(
                "relation/{}: {unclosed} ring(s) not closed, dropped",
                relation.id
            );
        }
        let polygons: Vec<OsmPolygon> = polygons
            .into_iter()
            .filter(|p| touches_polygon(p, area))
            .collect();
        if polygons.is_empty() {
            continue;
        }
        for (way, inner) in &relation.members {
            if !inner {
                covered.entry(*way).or_default().push(&relation.tags);
            }
        }
        drawn.push(OsmFeature {
            id: format!("relation/{}", relation.id),
            tags: relation.tags.clone(),
            geometry: OsmGeometry::Area(polygons),
        });
    }

    let mut features: Vec<OsmFeature> = nodes.into_iter().map(|(_, f)| f).collect();
    let mut way_nodes = HashMap::new();
    for (id, tags, refs) in ways {
        if tags.is_empty() || !wanted(&tags) {
            continue;
        }
        // The relation draws this outer way already when it repeats all the way's tags.
        if covered
            .get(&id)
            .is_some_and(|rels| rels.iter().any(|rel| tags.iter().all(|t| rel.contains(t))))
        {
            continue;
        }
        let points: Option<Vec<LatLon>> = refs.iter().map(|r| coords.get(r).copied()).collect();
        let reaches = |points: &Vec<LatLon>| {
            touches(points, area) || (is_area(points, &tags) && surrounds(points, area))
        };
        if let Some(points) = points.filter(reaches) {
            if extra_nodes.is_some() {
                way_nodes.insert(id, refs);
            }
            features.push(OsmFeature {
                id: format!("way/{id}"),
                tags,
                geometry: OsmGeometry::Line(points),
            });
        }
    }
    features.extend(drawn);
    Ok(SelectedExtract {
        features,
        way_nodes,
    })
}

/// Closed rings from way segments (node id and position): segments that share an end node are
/// chained, in either direction, until the ring closes. Returns the rings and the number of
/// chains that did not close.
fn stitch_rings(mut segments: Vec<Vec<(i64, LatLon)>>) -> (Vec<Vec<LatLon>>, usize) {
    let mut rings = Vec::new();
    let mut unclosed = 0;
    segments.retain(|s| s.len() >= 2);
    // Closed ways are rings already; the others must not chain onto them.
    let (closed, open): (Vec<_>, Vec<_>) = segments
        .into_iter()
        .partition(|s| s.len() >= 4 && s[0].0 == s[s.len() - 1].0);
    rings.extend(
        closed
            .into_iter()
            .map(|s| s.into_iter().map(|p| p.1).collect()),
    );
    let mut segments = open;
    while let Some(mut chain) = segments.pop() {
        let mut reversed = false;
        while chain.first().map(|p| p.0) != chain.last().map(|p| p.0) {
            let tail = chain[chain.len() - 1].0;
            let next = segments
                .iter()
                .position(|s| s[0].0 == tail || s[s.len() - 1].0 == tail);
            match next {
                Some(i) => {
                    let mut more = segments.swap_remove(i);
                    if more[0].0 != tail {
                        more.reverse();
                    }
                    chain.extend(more.into_iter().skip(1));
                }
                // Dead end: try the other end of the chain once.
                None if !reversed => {
                    chain.reverse();
                    reversed = true;
                }
                None => break,
            }
        }
        if chain.len() >= 4 && chain.first().map(|p| p.0) == chain.last().map(|p| p.0) {
            rings.push(chain.into_iter().map(|p| p.1).collect());
        } else {
            unclosed += 1;
        }
    }
    (rings, unclosed)
}

/// The polygons of a relation from its outer and inner segments: each inner ring goes to the
/// smallest outer ring that contains it; an inner ring in no outer ring is dropped. Also returns
/// the number of unclosed chains.
fn assemble_polygons(
    outer: Vec<Vec<(i64, LatLon)>>,
    inner: Vec<Vec<(i64, LatLon)>>,
) -> (Vec<OsmPolygon>, usize) {
    use geo::{Area as _, Contains as _};
    let (outer, open_outer) = stitch_rings(outer);
    let (inner, open_inner) = stitch_rings(inner);
    let polygon = |ring: &[LatLon]| {
        geo_types::Polygon::new(
            geo_types::LineString::from(ring.iter().map(|p| (p.lon, p.lat)).collect::<Vec<_>>()),
            Vec::new(),
        )
    };
    let shapes: Vec<geo_types::Polygon<f64>> = outer.iter().map(|r| polygon(r)).collect();
    let mut polygons: Vec<OsmPolygon> = outer
        .into_iter()
        .map(|outer| OsmPolygon {
            outer,
            holes: Vec::new(),
        })
        .collect();
    for hole in inner {
        let probe = geo_types::Point::new(hole[0].lon, hole[0].lat);
        let owner = shapes
            .iter()
            .enumerate()
            .filter(|(_, shape)| shape.contains(&probe))
            .min_by(|a, b| a.1.unsigned_area().total_cmp(&b.1.unsigned_area()))
            .map(|(i, _)| i);
        if let Some(i) = owner {
            polygons[i].holes.push(hole);
        }
    }
    (polygons, open_outer + open_inner)
}

/// Whether a polygon has a vertex or segment in `area`, or contains it (a lake or forest
/// around the whole area has no vertex there).
fn touches_polygon(polygon: &OsmPolygon, area: &GeoBox) -> bool {
    touches(&polygon.outer, area) || surrounds(&polygon.outer, area)
}

/// Whether the closed `ring`, which does not cross the edge of `area`, contains it.
fn surrounds(ring: &[LatLon], area: &GeoBox) -> bool {
    use geo::Contains as _;
    let shape = geo_types::Polygon::new(
        geo_types::LineString::from(ring.iter().map(|p| (p.lon, p.lat)).collect::<Vec<_>>()),
        Vec::new(),
    );
    shape.contains(&geo_types::Point::new(area.min_lon, area.min_lat))
}

/// The keys that make a closed way an area.
const AREA_KEYS: [&str; 10] = [
    "amenity", "boundary", "building", "historic", "landuse", "leisure", "military", "natural",
    "tourism", "water",
];

/// Whether a way is an area by its shape and its tags: a road or a fence round the map is closed
/// too. `area=yes` and `area=no` decide where they are set.
fn is_area(points: &[LatLon], tags: &[(String, String)]) -> bool {
    let has = |key: &str| tags.iter().any(|(k, _)| k == key);
    let closed = points.len() >= 4 && points.first() == points.last();
    closed
        && match tags.iter().find(|(k, _)| k == "area") {
            Some((_, value)) => value == "yes",
            None => {
                !has("highway")
                    && !has("railway")
                    && !tags.iter().any(|(k, v)| k == "natural" && v == "coastline")
                    && AREA_KEYS.into_iter().any(has)
            }
        }
}

/// Error converter naming the extract file.
fn in_file<E: std::fmt::Display>(path: &Path) -> impl Fn(E) -> OsmError + '_ {
    move |e| osm_error(format!("{}: {e}", path.display()))
}

/// Whether a way with these points has a vertex inside `area` or a segment crossing it.
fn touches(points: &[LatLon], area: &GeoBox) -> bool {
    use geo::Intersects as _;
    let rect = geo_types::Rect::new(
        geo_types::coord! { x: area.min_lon, y: area.min_lat },
        geo_types::coord! { x: area.max_lon, y: area.max_lat },
    );
    points.iter().any(|p| area.contains(*p))
        || points.windows(2).any(|w| {
            geo_types::Line::new(
                geo_types::coord! { x: w[0].lon, y: w[0].lat },
                geo_types::coord! { x: w[1].lon, y: w[1].lat },
            )
            .intersects(&rect)
        })
}

/// The features as a GeoJSON FeatureCollection (tags as properties).
pub fn features_to_geojson(features: &[OsmFeature]) -> String {
    let features: Vec<serde_json::Value> = features
        .iter()
        .map(|f| {
            let geometry = match &f.geometry {
                OsmGeometry::Point(p) => {
                    serde_json::json!({ "type": "Point", "coordinates": [p.lon, p.lat] })
                }
                OsmGeometry::Line(points) => serde_json::json!({
                    "type": "LineString",
                    "coordinates": points.iter().map(|p| [p.lon, p.lat]).collect::<Vec<_>>()
                }),
                OsmGeometry::Area(polygons) => {
                    let ring = |r: &Vec<LatLon>| r.iter().map(|p| [p.lon, p.lat]).collect::<Vec<_>>();
                    serde_json::json!({
                        "type": "MultiPolygon",
                        "coordinates": polygons
                            .iter()
                            .map(|polygon| std::iter::once(&polygon.outer)
                                .chain(&polygon.holes)
                                .map(ring)
                                .collect::<Vec<_>>())
                            .collect::<Vec<_>>()
                    })
                }
            };
            let properties: serde_json::Map<String, serde_json::Value> = f
                .tags
                .iter()
                .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                .collect();
            serde_json::json!({ "type": "Feature", "id": f.id, "properties": properties, "geometry": geometry })
        })
        .collect();
    serde_json::json!({ "type": "FeatureCollection", "features": features }).to_string()
}

/// Reads features written by [`features_to_geojson`].
pub fn features_from_geojson(text: &str) -> Result<Vec<OsmFeature>, OsmError> {
    let collection: serde_json::Value = serde_json::from_str(text).map_err(osm_error)?;
    let features = collection["features"]
        .as_array()
        .ok_or_else(|| osm_error("no features"))?;
    let point = |c: &serde_json::Value| -> Option<LatLon> {
        Some(LatLon {
            lon: c.get(0)?.as_f64()?,
            lat: c.get(1)?.as_f64()?,
        })
    };
    features
        .iter()
        .map(|f| {
            let id = f["id"]
                .as_str()
                .ok_or_else(|| osm_error("feature without id"))?;
            let bad = || osm_error(format!("{id}: invalid geometry"));
            let coordinates = &f["geometry"]["coordinates"];
            let geometry = match f["geometry"]["type"].as_str() {
                Some("Point") => OsmGeometry::Point(point(coordinates).ok_or_else(bad)?),
                Some("LineString") => OsmGeometry::Line(
                    coordinates
                        .as_array()
                        .ok_or_else(bad)?
                        .iter()
                        .map(|c| point(c).ok_or_else(bad))
                        .collect::<Result<_, _>>()?,
                ),
                Some("MultiPolygon") => {
                    let ring = |c: &serde_json::Value| -> Result<Vec<LatLon>, OsmError> {
                        c.as_array()
                            .ok_or_else(bad)?
                            .iter()
                            .map(|c| point(c).ok_or_else(bad))
                            .collect()
                    };
                    let mut polygons = Vec::new();
                    for polygon in coordinates.as_array().ok_or_else(bad)? {
                        let mut rings = polygon.as_array().ok_or_else(bad)?.iter().map(ring);
                        polygons.push(OsmPolygon {
                            outer: rings.next().ok_or_else(bad)??,
                            holes: rings.collect::<Result<_, _>>()?,
                        });
                    }
                    OsmGeometry::Area(polygons)
                }
                _ => return Err(bad()),
            };
            let mut tags: Tags = f["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect();
            tags.sort();
            Ok(OsmFeature {
                id: id.to_string(),
                tags,
                geometry,
            })
        })
        .collect()
}

/// The Brandenburg extract; it holds Berlin too.
pub const EXTRACT_URL: &str =
    "https://download.geofabrik.de/europe/germany/brandenburg/brandenburg-latest.osm.pbf";
pub const STATE_URL: &str =
    "https://download.geofabrik.de/europe/germany/brandenburg/updates/state.txt";
/// A cached extract this much older than Geofabrik's state is still used.
pub(crate) const MAX_EXTRACT_AGE_DAYS: i64 = 7;
const EXTRACT_SUFFIX: &str = ".osm.pbf";

/// An OSM extract of Geofabrik a map reads: one of the extracts the adapter of a region names
/// (`RegionInfo::osm`).
#[derive(Debug, Clone)]
pub struct ExtractRef {
    /// The adapter that names the extract.
    pub adapter: AdapterId,
    /// Its place in the adapter's list.
    pub index: usize,
    info: OsmExtractInfo,
}

/// Two refs are the same when they name the same extract, whichever adapter lists it (Berlin
/// reads the extract of Brandenburg).
impl PartialEq for ExtractRef {
    fn eq(&self, other: &Self) -> bool {
        self.info.geofabrik_path == other.info.geofabrik_path
    }
}

impl Eq for ExtractRef {}

impl ExtractRef {
    fn new(adapter: &dyn RegionAdapter, index: usize) -> Option<Self> {
        let info = adapter.info();
        Some(Self {
            adapter: info.id.clone(),
            index,
            info: info.osm.get(index)?.clone(),
        })
    }

    /// The extract `index` of the adapter `id` in the registry of the process.
    pub fn of(id: &str, index: usize) -> Option<Self> {
        Self::new(registry().get(id)?, index)
    }

    pub fn url(&self) -> String {
        self.info.url()
    }

    pub fn state_url(&self) -> String {
        self.info.state_url()
    }

    /// Start of the cache file name, `<prefix><date>.osm.pbf`.
    pub(crate) fn prefix(&self) -> &str {
        &self.info.prefix
    }

    /// Rough download size in MB.
    pub fn megabytes(&self) -> f64 {
        self.info.megabytes
    }

    pub fn label(&self) -> &str {
        &self.info.label
    }
}

/// The extracts a map of `bbox` (EPSG:25833) reads, each once: those of every adapter of
/// `registry` the area touches. An adapter with one extract gives that one; one with several
/// (the government districts of North Rhine-Westphalia) those whose boundary lies within the
/// region margin of the area (two or more on a district border). Warnings go to `progress`.
pub fn extracts_for_in(
    registry: &Registry,
    bbox: &RegionBox,
    progress: &mut dyn FnMut(Note),
) -> Vec<ExtractRef> {
    let mut extracts: Vec<ExtractRef> = Vec::new();
    for adapter in regions_for_in(registry, bbox) {
        for index in extract_indices(adapter, bbox, progress) {
            if let Some(extract) = ExtractRef::new(adapter, index)
                && !extracts.contains(&extract)
            {
                extracts.push(extract);
            }
        }
    }
    extracts
}

/// The extracts a map of `bbox` (EPSG:25833) reads, from the registry of the process.
pub fn extracts_for(bbox: &RegionBox, progress: &mut dyn FnMut(Note)) -> Vec<ExtractRef> {
    extracts_for_in(registry(), bbox, progress)
}

/// Which extracts of `adapter` a map of `bbox` reads. With several, those whose boundary lies
/// within the margin of `bbox`, and any without a boundary. The boundaries cover the region with
/// its margin; should an area at its edge still miss them all, the nearest extract is read.
fn extract_indices(
    adapter: &dyn RegionAdapter,
    bbox: &RegionBox,
    progress: &mut dyn FnMut(Note),
) -> Vec<usize> {
    let count = adapter.info().osm.len();
    if count <= 1 {
        return (0..count).collect();
    }
    let near: Vec<usize> = (0..count)
        .filter(|&index| {
            adapter
                .extract_boundary(index)
                .is_none_or(|boundary| within_margin(boundary, bbox))
        })
        .collect();
    if !near.is_empty() {
        return near;
    }
    let nearest = nearest_extract(adapter, bbox);
    if let Some(index) = nearest {
        let label = adapter.info().osm[index].label.as_str();
        progress(adapter.osm_extract_fallback_note(label));
    }
    nearest.into_iter().collect()
}

/// The extract of `adapter` whose boundary is nearest to `bbox`.
fn nearest_extract(adapter: &dyn RegionAdapter, bbox: &RegionBox) -> Option<usize> {
    let bbox = &bbox.get();
    use geo::{Distance as _, Euclidean};
    let rect = geo_types::Rect::new(
        geo_types::coord! { x: bbox.min_e, y: bbox.min_n },
        geo_types::coord! { x: bbox.max_e, y: bbox.max_n },
    )
    .to_polygon();
    (0..adapter.info().osm.len())
        .filter_map(|index| {
            let boundary = adapter.extract_boundary(index)?;
            Some((index, Euclidean.distance(boundary, &rect)))
        })
        .filter(|(_, distance)| distance.is_finite())
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

/// Largest OSM extract downloaded: the largest state extract is about 350 MB.
const MAX_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Partial downloads older than this are left over from interrupted runs.
const STALE_PART_AGE: std::time::Duration = std::time::Duration::from_secs(3600);
/// An extract a run took from the cache within this time may still be read by that run, so a
/// newer extract does not remove it yet.
const IN_USE: std::time::Duration = std::time::Duration::from_secs(3600);

/// A cached extract and the date of its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extract {
    pub path: PathBuf,
    /// Date of Geofabrik's state when downloaded; names the cache file.
    pub date: NaiveDate,
    /// Date of the data: the replication timestamp in the file header, else `date`.
    pub data_date: NaiveDate,
}

/// Date of the `timestamp=` line in a Geofabrik `state.txt`.
pub fn parse_state_date(text: &str) -> Option<NaiveDate> {
    let value = text
        .lines()
        .find_map(|line| line.strip_prefix("timestamp="))?;
    value.get(..10)?.parse().ok()
}

/// Date of the newest cached OSM extract (Geofabrik's state when downloaded).
pub fn cached_extract_date(cache: &Cache, source: &ExtractRef) -> Option<NaiveDate> {
    cached_extracts(cache, source).first().map(|e| e.date)
}

/// Cached extracts, newest first.
pub(crate) fn cached_extracts(cache: &Cache, source: &ExtractRef) -> Vec<Extract> {
    let mut extracts: Vec<Extract> = std::fs::read_dir(cache.osm_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let date = name
                .strip_prefix(source.prefix())?
                .strip_suffix(EXTRACT_SUFFIX)?
                .parse()
                .ok()?;
            let path = entry.path();
            Some(Extract {
                data_date: check_pbf(&path, &source.url())
                    .ok()
                    .flatten()
                    .unwrap_or(date),
                path,
                date,
            })
        })
        .collect();
    extracts.sort_by_key(|e| std::cmp::Reverse(e.date));
    extracts
}

/// Makes the extract of `source` available in `cache`. Online, the state is checked on every
/// call and the extract (a few hundred MB) downloaded only when the cached one is more than
/// `MAX_EXTRACT_AGE_DAYS` older; offline, the newest cached extract is used.
pub fn fetch_extract(
    fetcher: &dyn Fetcher,
    cache: &Cache,
    source: &ExtractRef,
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Extract, FetchError> {
    freemapper_fs::remove_stale_cache_parts(&cache.osm_dir(), STALE_PART_AGE);
    let extract = usable_extract(fetcher, cache, source, mode, progress)?;
    // The run reads the extract from now on: another run that downloads a newer one leaves it
    // for a while, and this one removes the older ones nobody reads any more.
    mark_in_use(&extract.path);
    for older in cached_extracts(cache, source)
        .into_iter()
        .filter(|e| e.date < extract.date && !in_use(&e.path))
    {
        let _ = std::fs::remove_file(older.path);
    }
    Ok(extract)
}

/// The newest cached extract of `source` for a run that reads it without asking Geofabrik (the
/// permit notes), marked as in use like one [`fetch_extract`] returns.
pub(crate) fn newest_cached_extract(cache: &Cache, source: &ExtractRef) -> Option<Extract> {
    let extract = cached_extracts(cache, source).into_iter().next()?;
    mark_in_use(&extract.path);
    Some(extract)
}

/// Notes that a run reads the extract at `path` from now on: its modification time is the time
/// of its last use (its date is in its name). A cache that cannot be written is no error.
fn mark_in_use(path: &Path) {
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        let _ = file.set_modified(crate::clock::now());
    }
}

/// Whether a run took the extract at `path` within [`IN_USE`] and may still read it.
fn in_use(path: &Path) -> bool {
    crate::clock::age_of(path).is_some_and(|ago| ago < IN_USE)
}

/// The cached extracts of `source` that are whole, newest first. A damaged one (cut off by a
/// download that another run interrupted, or by the disk) is removed with a warning: it would
/// be read without its last ways and relations, or fail every run until it is a week old.
fn whole_extracts(
    cache: &Cache,
    source: &ExtractRef,
    progress: &mut dyn FnMut(Note),
) -> Vec<Extract> {
    cached_extracts(cache, source)
        .into_iter()
        .filter(|extract| match walk_pbf(&extract.path) {
            Ok(()) => true,
            Err(message) => {
                progress(note!(
                    "warning-osm-extract-damaged",
                    file = extract.path.display().to_string(),
                    error = message
                ));
                let _ = std::fs::remove_file(&extract.path);
                false
            }
        })
        .collect()
}

/// The extract [`fetch_extract`] returns.
fn usable_extract(
    fetcher: &dyn Fetcher,
    cache: &Cache,
    source: &ExtractRef,
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<Extract, FetchError> {
    let newest = whole_extracts(cache, source, progress).into_iter().next();
    if mode == FetchMode::Offline {
        return newest.ok_or(FetchError::OsmExtractMissing);
    }
    match refresh_extract(fetcher, cache, source, newest.clone(), progress) {
        Ok(extract) => Ok(extract),
        // Geofabrik unreachable, a portal page or a broken download: a cached extract is better
        // than no candidates.
        Err(e) => match newest {
            Some(cached) if e.is_disk_full() => {
                progress(note!(
                    "warning-osm-disk-full-cached",
                    date = cached.data_date.to_string()
                ));
                Ok(cached)
            }
            Some(cached) => {
                progress(note!(
                    "warning-osm-geofabrik-unavailable",
                    error = Arg::error(e),
                    date = cached.data_date.to_string()
                ));
                Ok(cached)
            }
            None => Err(e),
        },
    }
}

/// The online part of [`fetch_extract`]: checks the state and downloads a newer extract.
fn refresh_extract(
    fetcher: &dyn Fetcher,
    cache: &Cache,
    source: &ExtractRef,
    newest: Option<Extract>,
    progress: &mut dyn FnMut(Note),
) -> Result<Extract, FetchError> {
    // The extract belongs to no adapter: whatever `fetcher` is, the requests and their
    // redirects stay on the core hosts (ADR 0106).
    let policy = UrlPolicy::core();
    let fetcher: &dyn Fetcher = &PolicyFetcher::new(fetcher, &policy);
    // Geofabrik answers 503 now and then under load or while it writes new extracts; both requests
    // go through the retrying helpers of the fetch layer (#219).
    let date = get_patiently(fetcher, &source.state_url(), |state| {
        parse_state_date(&String::from_utf8_lossy(state)).ok_or_else(|| FetchError::Http {
            url: source.state_url(),
            message: "no timestamp in the state file".to_string(),
        })
    })?;
    if let Some(cached) = newest.filter(|e| (date - e.date).num_days() <= MAX_EXTRACT_AGE_DAYS) {
        progress(note!(
            "progress-osm-extract-cached",
            region = source.label(),
            date = cached.date.to_string()
        ));
        return Ok(cached);
    }
    progress(note!(
        "progress-osm-extract-download",
        url = source.url(),
        megabytes = source.megabytes().to_string()
    ));
    let path = cache
        .osm_dir()
        .join(format!("{}{date}{EXTRACT_SUFFIX}", source.prefix()));
    // A partial file of its own: another run that downloads the same extract neither writes
    // into this one nor gives it the final name while it grows.
    let part = fresh_part_name(&path);
    let result = download_with_retries(fetcher, &source.url(), &part, MAX_EXTRACT_BYTES, progress)
        .and_then(|()| check_pbf(&part, &source.url()))
        .and_then(|date| {
            walk_pbf(&part)
                .map(|()| date)
                .map_err(|message| FetchError::CorruptExtract {
                    url: source.url(),
                    message,
                })
        });
    let header_date = match result {
        Ok(header_date) => header_date,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    freemapper_fs::rename_cache_file(&part, &path).map_err(|(path, e)| FetchError::Io(path, e))?;
    Ok(Extract {
        path,
        date,
        data_date: header_date.unwrap_or(date),
    })
}

/// Walks the blocks of the extract at `path` by their headers, without unpacking them, and says
/// what is wrong when the file does not end with the end of a block: a download that ended
/// early starts like a whole extract, and a reader would take it for one without its last
/// blocks.
fn walk_pbf(path: &Path) -> Result<(), String> {
    let length = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let mut blocks = osmpbf::BlobReader::seekable_from_path(path).map_err(|e| e.to_string())?;
    let mut end = 0;
    while let Some(header) = blocks.next_header_skip_blob() {
        header.map_err(|e| e.to_string())?;
        // The reader has skipped the block; skipping past the end of a file is no error.
        end = blocks
            .seek_raw(std::io::SeekFrom::Current(0))
            .map_err(|e| e.to_string())?;
        if end > length {
            break;
        }
    }
    if end == length {
        Ok(())
    } else {
        Err(format!(
            "the file has {length} bytes, its blocks end at byte {end}"
        ))
    }
}

/// Checks that `path`, downloaded from `url`, starts with an OSM PBF header block and returns the
/// date of its replication timestamp, if it has one.
fn check_pbf(path: &Path, url: &str) -> Result<Option<NaiveDate>, FetchError> {
    let corrupt = |message: String| FetchError::CorruptExtract {
        url: url.to_string(),
        message,
    };
    let mut blobs = osmpbf::BlobReader::from_path(path).map_err(|e| corrupt(e.to_string()))?;
    let first = blobs
        .next()
        .ok_or_else(|| corrupt("empty file".to_string()))?
        .map_err(|e| corrupt(e.to_string()))?;
    match first.decode().map_err(|e| corrupt(e.to_string()))? {
        osmpbf::BlobDecode::OsmHeader(header) => Ok(header
            .osmosis_replication_timestamp()
            .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
            .map(|time| time.date_naive())),
        _ => Err(corrupt("no OSM header".to_string())),
    }
}

/// Facts about the extracts of a region, for the golden net of the adapter migration
/// (`tests/adapters_golden.rs`). Test and `golden` feature only.
#[cfg(any(test, feature = "golden"))]
pub mod golden {
    use super::*;

    /// One Geofabrik extract as the code states it.
    #[derive(Debug, Clone, PartialEq, serde::Serialize)]
    pub struct OsmFacts {
        pub url: String,
        pub state_url: String,
        pub prefix: String,
        pub megabytes: f64,
        pub label: String,
    }

    /// The extracts `region` reads, as [`extracts_for`] maps them (North Rhine-Westphalia: all
    /// five government districts).
    pub fn extracts_of(region: &AdapterId) -> Vec<OsmFacts> {
        registry()
            .get(region.as_str())
            .expect("the built-in states are in the registry")
            .info()
            .osm
            .iter()
            .map(|extract| OsmFacts {
                url: extract.url(),
                state_url: extract.state_url(),
                prefix: extract.prefix.clone(),
                megabytes: extract.megabytes,
                label: extract.label.clone(),
            })
            .collect()
    }
}

/// The extract `index` of the built-in adapter `id`, for tests.
#[cfg(test)]
pub(crate) fn extract_of(id: &str, index: usize) -> ExtractRef {
    ExtractRef::of(id, index).unwrap_or_else(|| panic!("no extract {index} of {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crs::BoundingBox;
    use crate::fetch::test_support::MapFetcher;
    #[allow(unused_imports)]
    use crate::sources::region::ids::{IdFacts as _, regions};
    use freemapper_adapter_api::geometry::RegionBox;

    pub(crate) const FIXTURE_PBF: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/strausberg-school.osm.pbf"
    );

    fn state(date: &str) -> Vec<u8> {
        format!(
            "# original OSM minutely replication sequence number 7361559\ntimestamp={date}T21\\:21\\:21Z\nsequenceNumber=4956\n"
        )
        .into_bytes()
    }

    fn serve(fetcher: &MapFetcher, date: &str) {
        fetcher.insert(STATE_URL, state(date));
        fetcher.insert(EXTRACT_URL, std::fs::read(FIXTURE_PBF).unwrap());
    }

    fn online(fetcher: &MapFetcher, cache: &Cache) -> Result<Extract, FetchError> {
        fetch_extract(
            fetcher,
            cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |_| {},
        )
    }

    /// The ways of the fixture with their tags and nodes.
    /// Every blob of the fixture, as if each could hold anything.
    fn fixture_blobs() -> Vec<BlobIndex> {
        osmpbf::BlobReader::seekable_from_path(FIXTURE_PBF)
            .unwrap()
            .filter_map(|blob| blob.unwrap().offset())
            .map(|offset| BlobIndex {
                offset,
                ways: true,
                node_ids: Some((i64::MIN, i64::MAX)),
            })
            .collect()
    }

    fn fixture_ways() -> Vec<(i64, Tags, Vec<i64>)> {
        let mut ways = Vec::new();
        osmpbf::ElementReader::from_path(FIXTURE_PBF)
            .unwrap()
            .for_each(|e| {
                if let osmpbf::Element::Way(w) = e {
                    ways.push((w.id(), sorted_tags(w.tags()), w.refs().collect()));
                }
            })
            .unwrap();
        ways
    }

    #[test]
    fn only_the_ways_with_a_node_in_the_area_are_read() {
        let everything = |_: &[(String, String)]| true;
        let ways = fixture_ways();
        let (id, _, refs) = ways
            .iter()
            .find(|(_, tags, refs)| !tags.is_empty() && refs.len() > 1)
            .expect("the fixture has a tagged way");
        let none = std::collections::HashSet::new();
        let path = Path::new(FIXTURE_PBF);
        assert!(
            read_ways(path, &fixture_blobs(), &none, &none, &everything)
                .unwrap()
                .is_empty()
        );
        let inside = std::collections::HashSet::from([refs[0]]);
        let read = read_ways(path, &fixture_blobs(), &none, &inside, &everything).unwrap();
        assert!(read.iter().any(|(read_id, _, _)| read_id == id));
        assert!(read.iter().all(|(_, _, r)| r.contains(&refs[0])));
        assert!(read.len() < ways.len());
        // A tagged way in the area that is not wanted is left out.
        let nothing = |_: &[(String, String)]| false;
        let unwanted = read_ways(path, &fixture_blobs(), &none, &inside, &nothing).unwrap();
        assert!(unwanted.is_empty());
    }

    #[test]
    fn a_member_way_is_read_without_a_node_in_the_area() {
        let nothing = |_: &[(String, String)]| false;
        let ways = fixture_ways();
        let (id, _, _) = ways[0].clone();
        let none = std::collections::HashSet::new();
        let members = std::collections::HashSet::from([id]);
        let read = read_ways(
            Path::new(FIXTURE_PBF),
            &fixture_blobs(),
            &members,
            &none,
            &nothing,
        )
        .unwrap();
        assert_eq!(read.iter().map(|(i, _, _)| *i).collect::<Vec<_>>(), [id]);
    }

    #[test]
    fn the_positions_of_the_nodes_of_the_ways_are_read_and_no_others() {
        let ways: Vec<_> = fixture_ways().into_iter().take(1).collect();
        let coords = read_coords(Path::new(FIXTURE_PBF), &fixture_blobs(), &ways).unwrap();
        let wanted: std::collections::HashSet<i64> = ways[0].2.iter().copied().collect();
        assert_eq!(
            coords
                .0
                .iter()
                .map(|(id, _)| *id)
                .collect::<std::collections::HashSet<_>>(),
            wanted
        );
        // Every node is found by its id, and no other id is.
        assert!(wanted.iter().all(|id| coords.get(id).is_some()));
        assert!(coords.get(&(wanted.iter().max().unwrap() + 1)).is_none());
        assert!(
            read_coords(Path::new(FIXTURE_PBF), &fixture_blobs(), &[])
                .unwrap()
                .0
                .is_empty()
        );
    }

    #[test]
    fn the_reach_of_the_ways_is_the_area_with_a_margin_on_every_side() {
        let area = GeoBox {
            min_lat: 52.0,
            min_lon: 13.0,
            max_lat: 52.5,
            max_lon: 13.5,
        };
        let reach = ways_reach(&area);
        assert_eq!(
            (reach.min_lat, reach.min_lon, reach.max_lat, reach.max_lon),
            (51.9, 12.9, 52.6, 13.6)
        );
    }

    #[test]
    fn saxony_extract_is_cached_beside_brandenburg() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let saxony = extract_of("saxony", 0);
        assert_eq!(
            saxony.url(),
            "https://download.geofabrik.de/europe/germany/sachsen/sachsen-latest.osm.pbf"
        );
        assert_eq!(
            saxony.state_url(),
            "https://download.geofabrik.de/europe/germany/sachsen/updates/state.txt"
        );
        fetcher.insert(&saxony.state_url(), state("2026-11-06"));
        fetcher.insert(&saxony.url(), std::fs::read(FIXTURE_PBF).unwrap());
        online(&fetcher, &cache).unwrap();
        let mut messages = Vec::new();
        fetch_extract(&fetcher, &cache, &saxony, FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert_eq!(
            extracts(&cache),
            [
                "brandenburg_2026-11-06.osm.pbf",
                "sachsen_2026-11-06.osm.pbf"
            ]
        );
        assert!(
            messages
                .iter()
                .any(|m| m.contains("sachsen-latest.osm.pbf (about 270 MB)")),
            "{messages:?}"
        );
        assert_eq!(
            cached_extract_date(&cache, &saxony),
            "2026-11-06".parse().ok()
        );
        // Berlin (Mitte) reads the Brandenburg extract.
        let mitte = BoundingBox {
            min_e: 390_500.0,
            min_n: 5_819_500.0,
            max_e: 391_500.0,
            max_n: 5_820_500.0,
        };
        assert_eq!(
            extracts_for(&RegionBox::in_region_crs(mitte), &mut |_| {}),
            [extract_of("brandenburg", 0)]
        );
    }

    #[test]
    fn hamburg_extract_urls() {
        let hamburg = extract_of("hamburg", 0);
        assert_eq!(
            hamburg.url(),
            "https://download.geofabrik.de/europe/germany/hamburg/hamburg-latest.osm.pbf"
        );
        assert_eq!(
            hamburg.state_url(),
            "https://download.geofabrik.de/europe/germany/hamburg/updates/state.txt"
        );
        assert_eq!(hamburg.label(), "Hamburg");
    }

    #[test]
    fn hessen_extract_urls() {
        let hessen = extract_of("hessen", 0);
        assert_eq!(
            hessen.url(),
            "https://download.geofabrik.de/europe/germany/hessen/hessen-latest.osm.pbf"
        );
        assert_eq!(
            hessen.state_url(),
            "https://download.geofabrik.de/europe/germany/hessen/updates/state.txt"
        );
        assert_eq!(hessen.label(), "Hesse");
        assert_eq!(hessen.megabytes(), 348.0);
    }

    #[test]
    fn schleswig_holstein_extract_urls() {
        let sh = extract_of("schleswigholstein", 0);
        assert_eq!(
            sh.url(),
            "https://download.geofabrik.de/europe/germany/schleswig-holstein/schleswig-holstein-latest.osm.pbf"
        );
        assert_eq!(
            sh.state_url(),
            "https://download.geofabrik.de/europe/germany/schleswig-holstein/updates/state.txt"
        );
        assert_eq!(sh.label(), "Schleswig-Holstein");
        assert_eq!(sh.megabytes(), 159.0);
    }

    #[test]
    fn mv_extract_urls() {
        let mv = extract_of("mecklenburgvorpommern", 0);
        assert_eq!(
            mv.url(),
            "https://download.geofabrik.de/europe/germany/mecklenburg-vorpommern/mecklenburg-vorpommern-latest.osm.pbf"
        );
        assert_eq!(
            mv.state_url(),
            "https://download.geofabrik.de/europe/germany/mecklenburg-vorpommern/updates/state.txt"
        );
        assert_eq!(mv.label(), "Mecklenburg-Vorpommern");
        assert_eq!(mv.megabytes(), 128.8);
    }

    #[test]
    fn ni_extract_urls() {
        let ni = extract_of("niedersachsen", 0);
        assert_eq!(
            ni.url(),
            "https://download.geofabrik.de/europe/germany/niedersachsen/niedersachsen-latest.osm.pbf"
        );
        assert_eq!(
            ni.state_url(),
            "https://download.geofabrik.de/europe/germany/niedersachsen/updates/state.txt"
        );
        assert_eq!(ni.label(), "Lower Saxony");
        assert_eq!(ni.megabytes(), 510.0);
        // Hannover: the one state extract.
        let p = crate::crs::utm33_forward(crate::crs::LatLon {
            lat: 52.3749,
            lon: 9.7428,
        });
        let hannover = BoundingBox {
            min_e: p.easting - 200.0,
            min_n: p.northing - 200.0,
            max_e: p.easting + 200.0,
            max_n: p.northing + 200.0,
        };
        assert_eq!(
            extracts_for(&RegionBox::in_region_crs(hannover), &mut |_| {}),
            [ni]
        );
    }

    #[test]
    fn rp_extract_urls() {
        let rp = extract_of("rheinlandpfalz", 0);
        assert_eq!(
            rp.url(),
            "https://download.geofabrik.de/europe/germany/rheinland-pfalz/rheinland-pfalz-latest.osm.pbf"
        );
        assert_eq!(
            rp.state_url(),
            "https://download.geofabrik.de/europe/germany/rheinland-pfalz/updates/state.txt"
        );
        assert_eq!(rp.label(), "Rhineland-Palatinate");
        assert_eq!(rp.megabytes(), 275.0);
        // Koblenz: the one state extract.
        let p = crate::crs::utm33_forward(crate::crs::LatLon {
            lat: 50.35964,
            lon: 7.59917,
        });
        let koblenz = BoundingBox {
            min_e: p.easting - 200.0,
            min_n: p.northing - 200.0,
            max_e: p.easting + 200.0,
            max_n: p.northing + 200.0,
        };
        assert_eq!(
            extracts_for(&RegionBox::in_region_crs(koblenz), &mut |_| {}),
            [rp]
        );
    }

    #[test]
    fn nrw_extracts_by_regierungsbezirk() {
        // Hildegard-von-Bingen-Gymnasium Koeln (25833 E -66680 / N 5671681): Koeln only.
        let school = BoundingBox {
            min_e: -66_880.0,
            min_n: 5_671_481.0,
            max_e: -66_480.0,
            max_n: 5_671_881.0,
        };
        let koeln = extract_of("nordrheinwestfalen", 3);
        assert_eq!(
            extracts_for(&RegionBox::in_region_crs(school), &mut |_| {}),
            std::slice::from_ref(&koeln)
        );
        assert_eq!(
            koeln.url(),
            "https://download.geofabrik.de/europe/germany/nordrhein-westfalen/koeln-regbez/koeln-regbez-latest.osm.pbf"
        );
        assert_eq!(
            koeln.state_url(),
            "https://download.geofabrik.de/europe/germany/nordrhein-westfalen/koeln-regbez/updates/state.txt"
        );
        assert_eq!(koeln.label(), "North Rhine-Westphalia, Köln");
        assert_eq!(koeln.megabytes(), 225.2);
        for (district, slug) in [
            (0, "arnsberg"),
            (1, "detmold"),
            (2, "duesseldorf"),
            (3, "koeln"),
            (4, "muenster"),
        ] {
            let source = extract_of("nordrheinwestfalen", district);
            let base = format!(
                "https://download.geofabrik.de/europe/germany/nordrhein-westfalen/{slug}-regbez"
            );
            assert_eq!(source.url(), format!("{base}/{slug}-regbez-latest.osm.pbf"));
            assert_eq!(source.state_url(), format!("{base}/updates/state.txt"));
            assert_eq!(source.prefix(), format!("nrw-{slug}_"));
        }
        // Places well inside the other four districts read only their own extract.
        // City centres of Arnsberg, Bielefeld, Duesseldorf and Muenster (25833).
        for (e, n, district) in [
            (17_721.0, 5_716_725.0, 0),
            (56_406.0, 5_783_147.0, 1),
            (-73_850.0, 5_707_053.0, 2),
            (-6_319.0, 5_782_536.0, 4),
        ] {
            let bbox = BoundingBox {
                min_e: e - 200.0,
                min_n: n - 200.0,
                max_e: e + 200.0,
                max_n: n + 200.0,
            };
            assert_eq!(
                extracts_for(&RegionBox::in_region_crs(bbox), &mut |_| {}),
                [extract_of("nordrheinwestfalen", district)],
                "{e} {n}"
            );
        }
        // The extract is cached as nrw-koeln_<date>.osm.pbf.
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(&koeln.state_url(), state("2026-11-06"));
        fetcher.insert(&koeln.url(), std::fs::read(FIXTURE_PBF).unwrap());
        let mut messages = Vec::new();
        fetch_extract(&fetcher, &cache, &koeln, FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert_eq!(extracts(&cache), ["nrw-koeln_2026-11-06.osm.pbf"]);
        assert!(
            messages
                .iter()
                .any(|m| m.contains("koeln-regbez-latest.osm.pbf (about 225.2 MB)")),
            "{messages:?}"
        );
        assert_eq!(
            cached_extract_date(&cache, &koeln),
            "2026-11-06".parse().ok()
        );
        // A neighbouring district's cache file is not taken for Koeln's.
        let detmold = extract_of("nordrheinwestfalen", 1);
        assert_eq!(cached_extract_date(&cache, &detmold), None);
    }

    #[test]
    fn nearest_district_backs_up_the_margin() {
        // 7 km into Belgium west of Aachen: no boundary within the margin, Koeln is nearest.
        let belgium = BoundingBox {
            min_e: -135_721.0,
            min_n: 5_662_943.0,
            max_e: -135_321.0,
            max_n: 5_663_343.0,
        };
        let nrw = registry().get("nordrheinwestfalen").unwrap();
        assert!((0..5).all(|i| !within_margin(
            nrw.extract_boundary(i).unwrap(),
            &RegionBox::in_region_crs(belgium)
        )));
        assert_eq!(
            nearest_extract(nrw, &RegionBox::in_region_crs(belgium)),
            Some(3)
        );
    }

    #[test]
    fn state_border_sliver_falls_back_to_the_nearest_district() {
        // In the Eifel on the Rhineland-Palatinate border, 25833 E -83909 / N 5619611: the region
        // margin reaches a sliver where the state boundary pokes about 30 m past Geofabrik's Koeln
        // poly, but no district boundary is within the margin. The nearest district is read, with
        // a warning.
        let sliver = BoundingBox {
            min_e: -83_909.0,
            min_n: 5_619_611.0,
            max_e: -83_909.0,
            max_n: 5_619_611.0,
        };
        // Rhineland-Palatinate lies on the other side of that border, so it is read too.
        assert_eq!(
            crate::sources::region::regions_for(&RegionBox::in_region_crs(sliver)),
            [
                crate::sources::region::ids::regions::NORDRHEIN_WESTFALEN,
                crate::sources::region::ids::regions::RHEINLAND_PFALZ
            ]
        );
        let nrw = registry().get("nordrheinwestfalen").unwrap();
        assert!((0..5).all(|i| !within_margin(
            nrw.extract_boundary(i).unwrap(),
            &RegionBox::in_region_crs(sliver)
        )));
        let mut messages = Vec::new();
        assert_eq!(
            extracts_for(&RegionBox::in_region_crs(sliver), &mut |m| messages
                .push(m.to_string())),
            [
                extract_of("nordrheinwestfalen", 3),
                extract_of("rheinlandpfalz", 0)
            ]
        );
        assert_eq!(
            messages,
            [
                "warning: no North Rhine-Westphalia district extract within 100 m of the area; \
              reading the nearest, North Rhine-Westphalia, Köln"
            ]
        );
        // Inside a district no warning is given.
        let mut quiet = Vec::new();
        let school = BoundingBox {
            min_e: -66_680.0,
            min_n: 5_671_681.0,
            max_e: -66_680.0,
            max_n: 5_671_681.0,
        };
        extracts_for(&RegionBox::in_region_crs(school), &mut |m| {
            quiet.push(m.to_string())
        });
        assert!(quiet.is_empty(), "{quiet:?}");
    }

    #[test]
    fn nrw_district_border_reads_two_extracts_with_the_old_warning() {
        // Koeln-Worringen on the Koeln / Duesseldorf district border (25833 E -70550 /
        // N 5689830): a 1 km box reaches both extracts, in the order the adapter lists them.
        let border = BoundingBox {
            min_e: -71_050.0,
            min_n: 5_689_330.0,
            max_e: -70_050.0,
            max_n: 5_690_330.0,
        };
        let mut messages = Vec::new();
        let read = extracts_for_in(registry(), &RegionBox::in_region_crs(border), &mut |m| {
            messages.push(m.to_string())
        });
        assert_eq!(
            read,
            [
                extract_of("nordrheinwestfalen", 2),
                extract_of("nordrheinwestfalen", 3)
            ]
        );
        assert_eq!(
            read.iter()
                .map(|e| (e.adapter.as_str(), e.index))
                .collect::<Vec<_>>(),
            [("nordrheinwestfalen", 2), ("nordrheinwestfalen", 3)]
        );
        assert!(messages.is_empty(), "{messages:?}");
        // Where no district boundary is within the margin, the warning names the nearest.
        let sliver = BoundingBox {
            min_e: -83_909.0,
            min_n: 5_619_611.0,
            max_e: -83_909.0,
            max_n: 5_619_611.0,
        };
        extracts_for_in(registry(), &RegionBox::in_region_crs(sliver), &mut |m| {
            messages.push(m.to_string())
        });
        assert_eq!(
            messages,
            [
                "warning: no North Rhine-Westphalia district extract within 100 m of the area; \
              reading the nearest, North Rhine-Westphalia, Köln"
            ]
        );
    }

    /// A square region for [`extracts_for_in`]: `extracts` extracts, each with the boundary
    /// `far`, which lies nowhere near the region.
    struct Square {
        info: freemapper_adapter_api::info::RegionInfo,
        boundary: geo_types::MultiPolygon<f64>,
        far: geo_types::MultiPolygon<f64>,
    }

    impl RegionAdapter for Square {
        fn info(&self) -> &freemapper_adapter_api::info::RegionInfo {
            &self.info
        }

        fn boundary(&self) -> &geo_types::MultiPolygon<f64> {
            &self.boundary
        }

        fn extract_boundary(&self, _index: usize) -> Option<&geo_types::MultiPolygon<f64>> {
            Some(&self.far)
        }

        fn alkis(&self) -> Option<&dyn freemapper_adapter_api::alkis::AlkisSource> {
            None
        }

        fn rasters(&self) -> Option<&dyn freemapper_adapter_api::rasters::RasterBackend> {
            None
        }

        fn attribution(
            &self,
            _used: &freemapper_adapter_api::credit::UsedSources<'_>,
        ) -> Vec<freemapper_adapter_api::credit::CreditLine> {
            Vec::new()
        }

        fn estimate(
            &self,
            _area: &freemapper_adapter_api::estimate::EstimateArea,
            _env: &freemapper_adapter_api::estimate::EstimateEnv<'_>,
        ) -> Vec<freemapper_adapter_api::records::EstimateItem> {
            Vec::new()
        }
    }

    fn square(extracts: usize) -> Registry {
        let rect = |min: f64, max: f64| {
            geo_types::MultiPolygon(vec![
                geo_types::Rect::new(
                    geo_types::coord! { x: min, y: min },
                    geo_types::coord! { x: max, y: max },
                )
                .to_polygon(),
            ])
        };
        let mut registry = Registry::new();
        registry
            .add(std::sync::Arc::new(Square {
                info: freemapper_adapter_api::info::RegionInfo {
                    id: AdapterId::built_in("square"),
                    provider: AdapterId::built_in("squares"),
                    names: freemapper_adapter_api::info::Names {
                        en: "Square".to_string(),
                        de: "Quadrat".to_string(),
                        pl: None,
                        cs: None,
                        fr: None,
                        it: None,
                    },
                    crs: crate::crs::Crs::Utm33,
                    country: freemapper_adapter_api::info::Country::De,
                    coverage: freemapper_adapter_api::info::Coverage::Full,
                    object_id_prefix: None,
                    osm: (0..extracts)
                        .map(|i| OsmExtractInfo {
                            geofabrik_path: format!("europe/square/part-{i}"),
                            megabytes: 1.0,
                            label: format!("Square, part {i}"),
                            prefix: format!("square-{i}_"),
                        })
                        .collect(),
                    credit_short: None,
                    preview: None,
                },
                boundary: rect(0.0, 10_000.0),
                far: rect(900_000.0, 910_000.0),
            }))
            .unwrap();
        registry
    }

    #[test]
    fn single_extract_regions_ignore_boundaries() {
        let inside = BoundingBox {
            min_e: 4_000.0,
            min_n: 4_000.0,
            max_e: 5_000.0,
            max_n: 5_000.0,
        };
        // One extract: read whatever its boundary says, without a warning.
        let mut messages = Vec::new();
        let read = extracts_for_in(&square(1), &RegionBox::in_region_crs(inside), &mut |m| {
            messages.push(m.to_string())
        });
        assert_eq!(
            read.iter().map(|e| e.url()).collect::<Vec<_>>(),
            ["https://download.geofabrik.de/europe/square/part-0/part-0-latest.osm.pbf"]
        );
        assert_eq!((read[0].adapter.as_str(), read[0].index), ("square", 0));
        assert!(messages.is_empty(), "{messages:?}");
        // Several extracts: the boundaries decide, here the nearest with the warning.
        let read = extracts_for_in(&square(2), &RegionBox::in_region_crs(inside), &mut |m| {
            messages.push(m.to_string())
        });
        assert_eq!(read.len(), 1);
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert_eq!(
            messages,
            [
                "warning: no OSM extract within 100 m of the area; reading the nearest, Square, part 0"
            ]
        );
        // Outside the region nothing is read.
        let outside = BoundingBox {
            min_e: 500_000.0,
            min_n: 500_000.0,
            max_e: 501_000.0,
            max_n: 501_000.0,
        };
        assert!(
            extracts_for_in(&square(1), &RegionBox::in_region_crs(outside), &mut |_| {}).is_empty()
        );
    }

    #[test]
    fn corrupt_district_extract_names_its_url() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        let koeln = extract_of("nordrheinwestfalen", 3);
        fetcher.insert(&koeln.state_url(), state("2026-11-06"));
        fetcher.insert(&koeln.url(), b"<html>portal</html>".to_vec());
        let err =
            fetch_extract(&fetcher, &cache, &koeln, FetchMode::Online, &mut |_| {}).unwrap_err();
        let text = err.to_string();
        assert!(
            text.contains("koeln-regbez-latest.osm.pbf is not a complete OSM extract"),
            "{text}"
        );
        assert!(!text.contains("brandenburg"), "{text}");
        assert!(extracts(&cache).is_empty(), "{:?}", extracts(&cache));
    }

    fn extracts(cache: &Cache) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(cache.osm_dir())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn school_box() -> GeoBox {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/clara-zetkin-schule.geojson"
        ))
        .unwrap();
        crate::area::MapArea::from_geojson(&text)
            .unwrap()
            .geo_box(20.0)
    }

    fn has(tags: &[(String, String)], key: &str, value: &str) -> bool {
        tags.iter().any(|(k, v)| k == key && v == value)
    }

    fn candidates_wanted(tags: &[(String, String)]) -> bool {
        has(tags, "emergency", "fire_hydrant")
            || has(tags, "amenity", "bench")
            || has(tags, "leisure", "pitch")
    }

    fn read_school(wanted: TagFilter<'_>) -> Vec<OsmFeature> {
        read_extract(Path::new(FIXTURE_PBF), &school_box(), wanted).unwrap()
    }

    #[test]
    fn fixture_has_school_hydrant() {
        let features = read_school(&candidates_wanted);
        let hydrant = features
            .iter()
            .find(|f| f.id == "node/9669755236")
            .expect("hydrant");
        let OsmGeometry::Point(p) = &hydrant.geometry else {
            panic!("{hydrant:?}")
        };
        assert!(
            (p.lat - 52.5396417).abs() < 1e-6 && (p.lon - 13.845286).abs() < 1e-6,
            "{p:?}"
        );
    }

    #[test]
    fn fixture_benches_as_nodes_and_ways() {
        // The bench ways stand in the wood north-west of the school: use the whole fixture box.
        let fixture_box = GeoBox {
            min_lat: 52.5378,
            min_lon: 13.8405,
            max_lat: 52.5425,
            max_lon: 13.8470,
        };
        let features =
            read_extract(Path::new(FIXTURE_PBF), &fixture_box, &candidates_wanted).unwrap();
        let bench = |id: &str| features.iter().find(|f| f.id == id);
        assert!(matches!(
            bench("node/9105117049").map(|f| &f.geometry),
            Some(OsmGeometry::Point(_))
        ));
        let way = bench("way/1274507364").expect("bench way");
        assert!(
            matches!(&way.geometry, OsmGeometry::Line(points) if points.len() == 2),
            "{way:?}"
        );
        let pitch = bench("way/1028507308").expect("pitch");
        let OsmGeometry::Line(ring) = &pitch.geometry else {
            panic!("{pitch:?}")
        };
        assert_eq!(ring.len(), 5);
        assert_eq!(ring.first(), ring.last(), "closed way");
    }

    #[test]
    fn way_crossing_the_box_is_complete() {
        let area = school_box();
        let outside = |p: &crate::crs::LatLon| {
            p.lat < area.min_lat
                || p.lat > area.max_lat
                || p.lon < area.min_lon
                || p.lon > area.max_lon
        };
        let roads =
            read_school(&|tags: &[(String, String)]| tags.iter().any(|(k, _)| k == "highway"));
        let crossing = roads.iter().find(|f| match &f.geometry {
            OsmGeometry::Line(points) => points.iter().any(outside) && !points.iter().all(outside),
            OsmGeometry::Point(_) | OsmGeometry::Area(_) => false,
        });
        assert!(
            crossing.is_some(),
            "a road leaving the box keeps its outer nodes"
        );
    }

    #[test]
    fn untagged_or_unwanted_elements_are_left_out() {
        let features = read_school(&candidates_wanted);
        assert!(
            features.iter().all(|f| candidates_wanted(&f.tags)),
            "{features:?}"
        );
        assert!(
            !features.iter().any(|f| f.id == "node/12293219862"),
            "lamp not wanted"
        );
    }

    #[test]
    fn geojson_roundtrip() {
        let features = read_school(&candidates_wanted);
        let back = features_from_geojson(&features_to_geojson(&features)).unwrap();
        assert_eq!(back, features);
    }

    /// Corners of a 0.01 degree square (1-4) and a hole inside it (5-8).
    const SQUARE: [(i64, f64, f64); 8] = [
        (1, 0.0, 0.0),
        (2, 0.0, 0.01),
        (3, 0.01, 0.01),
        (4, 0.01, 0.0),
        (5, 0.004, 0.004),
        (6, 0.004, 0.006),
        (7, 0.006, 0.006),
        (8, 0.006, 0.004),
    ];

    const PARK: &[(&str, &str)] = &[("type", "multipolygon"), ("leisure", "park")];

    fn square_box(min: f64, max: f64) -> GeoBox {
        GeoBox {
            min_lat: min,
            min_lon: min,
            max_lat: max,
            max_lon: max,
        }
    }

    /// Reads a synthetic extract of the square nodes plus these ways and relations.
    fn read_relations(
        ways: &[crate::fetch::test_support::PbfWay<'_>],
        relations: &[crate::fetch::test_support::PbfRelation<'_>],
        area: &GeoBox,
    ) -> Vec<OsmFeature> {
        let nodes: Vec<_> = SQUARE
            .iter()
            .map(|&(id, lat, lon)| (id, lat, lon, &[][..]))
            .collect();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("relations.osm.pbf");
        std::fs::write(
            &path,
            crate::fetch::test_support::osm_pbf_with(&nodes, ways, relations),
        )
        .unwrap();
        let wanted = |tags: &[(String, String)]| {
            has(tags, "leisure", "park")
                || has(tags, "building", "yes")
                || tags.iter().any(|(k, _)| k == "highway")
        };
        read_extract(&path, area, &wanted).unwrap()
    }

    fn areas(features: &[OsmFeature]) -> Vec<&[OsmPolygon]> {
        features
            .iter()
            .filter_map(|f| match &f.geometry {
                OsmGeometry::Area(p) => Some(p.as_slice()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn relation_with_one_outer_way_is_an_area() {
        let features = read_relations(
            &[(10, &[1, 2, 3, 4, 1], &[])],
            &[(100, &[(10, "outer")], PARK)],
            &square_box(-0.001, 0.011),
        );
        assert_eq!(features.len(), 1, "{features:?}");
        assert_eq!(features[0].id, "relation/100");
        let polygons = areas(&features);
        assert_eq!(polygons[0].len(), 1);
        assert_eq!(polygons[0][0].outer.len(), 5);
        assert_eq!(polygons[0][0].outer[0], polygons[0][0].outer[4]);
        assert!(polygons[0][0].holes.is_empty());
    }

    #[test]
    fn ways_in_mixed_direction_make_one_ring() {
        // Three segments: 1-2, 3-2 (reversed), 3-4-1; an empty role counts as outer.
        let features = read_relations(
            &[
                (11, &[1, 2], &[]),
                (12, &[3, 2], &[]),
                (13, &[3, 4, 1], &[]),
            ],
            &[(100, &[(11, ""), (12, "outer"), (13, "outer")], PARK)],
            &square_box(-0.001, 0.011),
        );
        let polygons = areas(&features);
        assert_eq!(polygons.len(), 1, "{features:?}");
        let ring = &polygons[0][0].outer;
        assert_eq!(ring.len(), 5);
        assert_eq!(ring[0], ring[4]);
        let at = |lat: f64, lon: f64| ring.iter().any(|p| p.lat == lat && p.lon == lon);
        assert!(at(0.0, 0.0) && at(0.0, 0.01) && at(0.01, 0.01) && at(0.01, 0.0));
    }

    #[test]
    fn inner_ring_becomes_a_hole() {
        let features = read_relations(
            &[(10, &[1, 2, 3, 4, 1], &[]), (14, &[5, 6, 7, 8, 5], &[])],
            &[(100, &[(10, "outer"), (14, "inner")], PARK)],
            &square_box(-0.001, 0.011),
        );
        let polygons = areas(&features);
        assert_eq!(polygons[0].len(), 1);
        assert_eq!(polygons[0][0].holes.len(), 1);
        assert_eq!(polygons[0][0].holes[0].len(), 5);
        // The untagged inner way is no feature of its own.
        assert_eq!(features.len(), 1);
    }

    #[test]
    fn relation_partly_in_the_box_keeps_all_nodes() {
        let relations: &[crate::fetch::test_support::PbfRelation<'_>] =
            &[(100, &[(10, "outer")], PARK)];
        let ways: &[crate::fetch::test_support::PbfWay<'_>] = &[(10, &[1, 2, 3, 4, 1], &[])];
        // The box holds only the corner (0, 0).
        let corner = read_relations(ways, relations, &square_box(-0.001, 0.001));
        assert_eq!(areas(&corner)[0][0].outer.len(), 5);
        // A box inside the park has no vertex of the ring and no crossing.
        let inside = read_relations(ways, relations, &square_box(0.002, 0.003));
        assert_eq!(inside.len(), 1, "{inside:?}");
        // A box outside it finds nothing.
        assert!(read_relations(ways, relations, &square_box(0.02, 0.03)).is_empty());
    }

    /// A map inside a park has no vertex of the park and no edge across it; a road round the
    /// map looks the same and is no area.
    #[test]
    fn a_closed_way_round_the_box_is_read_when_it_is_an_area() {
        let found = |refs: &[i64], tags: &[(&str, &str)], min: f64, max: f64| {
            read_relations(&[(10, refs, tags)], &[], &square_box(min, max)).len()
        };
        let ring = [1, 2, 3, 4, 1];
        assert_eq!(found(&ring, &[("leisure", "park")], 0.002, 0.003), 1);
        let square = [("highway", "pedestrian"), ("area", "yes")];
        assert_eq!(found(&ring, &square, 0.002, 0.003), 1);
        for road in [
            &[("highway", "residential")][..],
            &[("highway", "footway"), ("leisure", "park")],
            &[("leisure", "park"), ("area", "no")],
        ] {
            assert_eq!(found(&ring, road, 0.002, 0.003), 0, "{road:?}");
        }
        // Not closed, or beside the box.
        assert_eq!(
            found(&[1, 2, 3, 4], &[("leisure", "park")], 0.002, 0.003),
            0
        );
        assert_eq!(found(&ring, &[("leisure", "park")], 0.02, 0.03), 0);
    }

    #[test]
    fn a_closed_coastline_or_railway_is_no_area() {
        let p = |lat, lon| LatLon { lat, lon };
        let ring = [p(0.0, 0.0), p(0.0, 1.0), p(1.0, 1.0), p(0.0, 0.0)];
        let area = |t: &[(&str, &str)]| is_area(&ring, &sorted_tags(t.iter().copied()));
        assert!(area(&[("natural", "wood")]));
        assert!(!area(&[("natural", "coastline")]));
        assert!(!area(&[("railway", "tram"), ("historic", "yes")]));
        assert!(!area(&[("barrier", "fence")]));
    }

    #[test]
    fn unclosed_ring_is_dropped() {
        let features = read_relations(
            &[(11, &[1, 2], &[]), (12, &[2, 3], &[])],
            &[(100, &[(11, "outer"), (12, "outer")], PARK)],
            &square_box(-0.001, 0.011),
        );
        assert!(features.is_empty(), "{features:?}");
    }

    #[test]
    fn unclosed_inner_ring_leaves_the_outer_ring() {
        let features = read_relations(
            &[(10, &[1, 2, 3, 4, 1], &[]), (14, &[5, 6, 7], &[])],
            &[(100, &[(10, "outer"), (14, "inner")], PARK)],
            &square_box(-0.001, 0.011),
        );
        assert!(areas(&features)[0][0].holes.is_empty());
    }

    #[test]
    fn outer_way_with_the_relations_tags_is_not_drawn_twice() {
        let tags: &[(&str, &str)] = &[("leisure", "park")];
        let features = read_relations(
            &[
                (10, &[1, 2, 3, 4, 1], tags),
                // Another tag the relation does not repeat: stays its own feature.
                (15, &[1, 2], &[("leisure", "park"), ("highway", "footway")]),
            ],
            &[(100, &[(10, "outer"), (15, "outer")], PARK)],
            &square_box(-0.001, 0.011),
        );
        let mut ids: Vec<_> = features.iter().map(|f| f.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["relation/100", "way/15"]);
    }

    #[test]
    fn old_style_tagging_stays_a_way() {
        // The relation has no tags of its own: the tagged outer way is the feature.
        let features = read_relations(
            &[
                (10, &[1, 2, 3, 4, 1], &[("leisure", "park")]),
                (14, &[5, 6, 7, 8, 5], &[]),
            ],
            &[(
                100,
                &[(10, "outer"), (14, "inner")],
                &[("type", "multipolygon")],
            )],
            &square_box(-0.001, 0.011),
        );
        assert_eq!(features.len(), 1, "{features:?}");
        assert_eq!(features[0].id, "way/10");
        assert!(matches!(features[0].geometry, OsmGeometry::Line(_)));
    }

    #[test]
    fn other_relation_types_are_not_read() {
        let features = read_relations(
            &[(10, &[1, 2, 3, 4, 1], &[])],
            &[(
                100,
                &[(10, "outer")],
                &[("type", "boundary"), ("leisure", "park")],
            )],
            &square_box(-0.001, 0.011),
        );
        assert!(features.is_empty(), "{features:?}");
    }

    #[test]
    fn area_geojson_roundtrip_keeps_holes() {
        let features = read_relations(
            &[(10, &[1, 2, 3, 4, 1], &[]), (14, &[5, 6, 7, 8, 5], &[])],
            &[(100, &[(10, "outer"), (14, "inner")], PARK)],
            &square_box(-0.001, 0.011),
        );
        let back = features_from_geojson(&features_to_geojson(&features)).unwrap();
        assert_eq!(back, features);
        assert_eq!(areas(&back)[0][0].holes.len(), 1);
    }

    #[test]
    #[ignore = "reads the cached Brandenburg extract; prints relation features"]
    fn live_relations_in_examples() {
        let cache = Cache::default_location().unwrap();
        let extract = fetch_extract(
            &crate::fetch::HttpFetcher::new(),
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        let rules = crate::build::candidates::Rules::embedded();
        for (name, b) in [
            (
                "viktoriapark",
                [
                    52.48485591088753,
                    13.374361443212369,
                    52.49114408911247,
                    13.387638556787632,
                ],
            ),
            (
                "sanssouci",
                [
                    52.39985591088753,
                    13.03063804492504,
                    52.406144089112466,
                    13.045361955074961,
                ],
            ),
        ] {
            let area = GeoBox {
                min_lat: b[0],
                min_lon: b[1],
                max_lat: b[2],
                max_lon: b[3],
            };
            let features = read_extract(&extract.path, &area, &|t| {
                rules.wants(t, crate::project::MapKind::Sprint)
            })
            .unwrap();
            let relations: Vec<_> = features
                .iter()
                .filter(|f| f.id.starts_with("relation/"))
                .collect();
            eprintln!(
                "{name}: {} features, {} relations",
                features.len(),
                relations.len()
            );
            for r in relations {
                let n = match &r.geometry {
                    OsmGeometry::Area(p) => {
                        (p.len(), p.iter().map(|x| x.holes.len()).sum::<usize>())
                    }
                    _ => (0, 0),
                };
                eprintln!(
                    "  {} {:?} polygons/holes {:?}",
                    r.id,
                    r.tags
                        .iter()
                        .filter(|(k, _)| k != "type")
                        .take(4)
                        .collect::<Vec<_>>(),
                    n
                );
            }
        }
    }

    #[test]
    #[ignore = "network; downloads about 300 MB unless cached"]
    fn live_osm_extract() {
        let cache = Cache::default_location().unwrap();
        let fetcher = crate::fetch::HttpFetcher::new();
        let extract = fetch_extract(
            &fetcher,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |m| eprintln!("{m}"),
        )
        .unwrap();
        let features = read_extract(&extract.path, &school_box(), &candidates_wanted).unwrap();
        assert!(
            features.iter().any(|f| f.id == "way/1028507308"),
            "school pitch"
        );
    }

    #[test]
    fn state_date_parses() {
        let text = String::from_utf8(state("2026-11-06")).unwrap();
        assert_eq!(parse_state_date(&text), "2026-11-06".parse().ok());
        assert_eq!(parse_state_date("sequenceNumber=1"), None);
    }

    #[test]
    fn extract_downloaded_then_reused() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let first = online(&fetcher, &cache).unwrap();
        assert_eq!(first.date.to_string(), "2026-11-06");
        assert_eq!(extracts(&cache), ["brandenburg_2026-11-06.osm.pbf"]);
        assert_eq!(fetcher.calls.get(), 2);
        let again = online(&fetcher, &cache).unwrap();
        assert_eq!(again, first);
        assert_eq!(fetcher.calls.get(), 3, "only the state is fetched again");
    }

    #[test]
    fn extract_within_seven_days_is_reused() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-01");
        online(&fetcher, &cache).unwrap();
        fetcher.insert(STATE_URL, state("2026-11-08"));
        let extract = online(&fetcher, &cache).unwrap();
        assert_eq!(extract.date.to_string(), "2026-11-01");
        assert_eq!(extracts(&cache), ["brandenburg_2026-11-01.osm.pbf"]);
    }

    #[test]
    fn older_extract_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-10-01");
        let old = online(&fetcher, &cache).unwrap();
        // No run has read the old extract for hours.
        used(&old.path, std::time::Duration::from_secs(3 * 3600));
        fetcher.insert(STATE_URL, state("2026-11-06"));
        let extract = online(&fetcher, &cache).unwrap();
        assert_eq!(extract.date.to_string(), "2026-11-06");
        assert_eq!(extracts(&cache), ["brandenburg_2026-11-06.osm.pbf"]);
    }

    /// Serves like `MapFetcher`, but the first `refusals` requests of each kind meet a 503, as Geofabrik
    /// answers under load (#219).
    struct Busy<'a> {
        inner: &'a MapFetcher,
        gets: std::cell::Cell<u32>,
        downloads: std::cell::Cell<u32>,
        refusals: u32,
    }

    impl Busy<'_> {
        fn unavailable(url: &str) -> FetchError {
            FetchError::Http {
                url: url.to_string(),
                message: "http status: 503".to_string(),
            }
        }
    }

    impl Fetcher for Busy<'_> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.gets.set(self.gets.get() + 1);
            if self.gets.get() <= self.refusals {
                return Err(Self::unavailable(url));
            }
            self.inner.get(url)
        }

        fn download_to(
            &self,
            url: &str,
            path: &Path,
            max_bytes: u64,
            progress: &mut dyn FnMut(Note),
        ) -> Result<(), FetchError> {
            self.downloads.set(self.downloads.get() + 1);
            if self.downloads.get() <= self.refusals {
                return Err(Self::unavailable(url));
            }
            self.inner.download_to(url, path, max_bytes, progress)
        }
    }

    #[test]
    fn a_busy_server_is_asked_again_for_the_state_file_and_the_extract() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let busy = Busy {
            inner: &fetcher,
            gets: 0.into(),
            downloads: 0.into(),
            refusals: 2,
        };
        let extract = fetch_extract(
            &busy,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(extract.date.to_string(), "2026-11-06");
        assert_eq!((busy.gets.get(), busy.downloads.get()), (3, 3));
    }

    #[test]
    fn a_server_that_stays_busy_fails_after_the_attempts() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let busy = Busy {
            inner: &fetcher,
            gets: 0.into(),
            downloads: 0.into(),
            refusals: 99,
        };
        let err = fetch_extract(
            &busy,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(err.to_string().contains("503"), "{err}");
        assert_eq!(busy.gets.get(), freemapper_adapter_api::fetch::ATTEMPTS);
    }

    /// Serves like `MapFetcher`, but every download into a file meets a full disk.
    struct FullDisk<'a>(&'a MapFetcher);

    impl Fetcher for FullDisk<'_> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.0.get(url)
        }

        fn download_to(
            &self,
            _url: &str,
            path: &Path,
            _max_bytes: u64,
            _progress: &mut dyn FnMut(Note),
        ) -> Result<(), FetchError> {
            Err(FetchError::Io(
                path.to_path_buf(),
                std::io::Error::from(std::io::ErrorKind::StorageFull),
            ))
        }
    }

    #[test]
    fn full_disk_keeps_the_cached_extract_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-10-01");
        let cached = online(&fetcher, &cache).unwrap();
        fetcher.insert(STATE_URL, state("2026-11-06"));
        let mut messages = Vec::new();
        let extract = fetch_extract(
            &FullDisk(&fetcher),
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |m| messages.push(m.to_string()),
        )
        .unwrap();
        assert_eq!(extract, cached);
        let expected = format!(
            "warning: the disk is full, so freemapper uses the cached OSM extract from {}. Free some space and run `freemapper fetch` again for a newer one",
            cached.data_date
        );
        assert!(messages.contains(&expected), "{messages:?}");
        assert_eq!(extracts(&cache), ["brandenburg_2026-10-01.osm.pbf"]);
    }

    #[test]
    fn unreachable_state_uses_cached_extract() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let cached = online(&fetcher, &cache).unwrap();
        fetcher.failing.borrow_mut().push(STATE_URL.to_string());
        let mut messages = Vec::new();
        let extract = fetch_extract(
            &fetcher,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |m| messages.push(m.to_string()),
        )
        .unwrap();
        assert_eq!(extract, cached);
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: Geofabrik unavailable")),
            "{messages:?}"
        );
        // Without a cached extract the error stands.
        let empty = Cache::new(dir.path().join("empty"));
        assert!(
            fetch_extract(
                &fetcher,
                &empty,
                &extract_of("brandenburg", 0),
                FetchMode::Online,
                &mut |_| {}
            )
            .is_err()
        );
    }

    #[test]
    fn state_without_timestamp_or_failed_download_use_cached_extract() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-10-01");
        let cached = online(&fetcher, &cache).unwrap();
        // A captive portal answers the state request.
        fetcher.insert(STATE_URL, b"<html>login</html>".to_vec());
        assert_eq!(online(&fetcher, &cache).unwrap(), cached);
        // A newer extract exists, but its download fails.
        fetcher.insert(STATE_URL, state("2026-11-06"));
        fetcher.failing.borrow_mut().push(EXTRACT_URL.to_string());
        let mut messages = Vec::new();
        let extract = fetch_extract(
            &fetcher,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |m| messages.push(m.to_string()),
        )
        .unwrap();
        assert_eq!(extract, cached);
        assert!(
            messages.iter().any(|m| m.starts_with("warning: ")),
            "{messages:?}"
        );
    }

    #[test]
    fn offline_uses_newest_extract() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let online_extract = online(&fetcher, &cache).unwrap();
        let calls = fetcher.calls.get();
        let offline = fetch_extract(
            &fetcher,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(offline, online_extract);
        assert_eq!(fetcher.calls.get(), calls);
    }

    #[test]
    fn offline_without_extract_fails() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let err = fetch_extract(
            &MapFetcher::default(),
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, FetchError::OsmExtractMissing), "{err:?}");
        assert!(err.to_string().contains("freemapper fetch"), "{err}");
    }

    #[test]
    fn way_segment_crossing_the_box_counts() {
        let area = GeoBox {
            min_lat: 52.0,
            min_lon: 13.0,
            max_lat: 52.1,
            max_lon: 13.1,
        };
        let p = |lat, lon| LatLon { lat, lon };
        // A straight fence passing through the box, both vertices outside it.
        assert!(touches(&[p(52.05, 12.9), p(52.05, 13.2)], &area));
        assert!(touches(&[p(52.05, 13.05), p(52.5, 13.5)], &area));
        assert!(!touches(&[p(52.2, 12.9), p(52.2, 13.2)], &area));
    }

    #[test]
    fn extract_date_comes_from_the_header() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        // Geofabrik's state is a few days older than the file's own header (2026-11-06).
        serve(&fetcher, "2026-11-03");
        let extract = online(&fetcher, &cache).unwrap();
        assert_eq!(
            extract.date.to_string(),
            "2026-11-03",
            "cache key from the state"
        );
        assert_eq!(
            extract.data_date.to_string(),
            "2026-11-06",
            "currency from the header"
        );
        let cached = online(&fetcher, &cache).unwrap();
        assert_eq!(cached.data_date, extract.data_date);
    }

    #[test]
    fn stale_partial_extract_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        std::fs::create_dir_all(cache.osm_dir()).unwrap();
        let stale = cache.osm_dir().join("brandenburg_2026-10-01.osm.pbf.part");
        std::fs::write(&stale, b"partial").unwrap();
        let file = std::fs::File::options().write(true).open(&stale).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(7200))
            .unwrap();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        online(&fetcher, &cache).unwrap();
        assert!(!stale.exists());
    }

    #[test]
    fn download_reports_its_size() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let mut messages = Vec::new();
        fetch_extract(
            &fetcher,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |m| messages.push(m.to_string()),
        )
        .unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("downloaded ") && m.ends_with(" MB")),
            "{messages:?}"
        );
    }

    /// A second run that downloads the same extract while the first is half way, as two
    /// terminals do that start a first map in one country.
    struct Interleaved<'a> {
        cache: &'a Cache,
        /// The partial files the downloads were given, in the order they began.
        parts: std::cell::RefCell<Vec<PathBuf>>,
        /// What the second run returned.
        second: std::cell::RefCell<Option<Result<Extract, FetchError>>>,
    }

    impl Fetcher for Interleaved<'_> {
        fn get(&self, _url: &str) -> Result<Vec<u8>, FetchError> {
            Ok(state("2026-11-06"))
        }

        fn download_to(
            &self,
            _url: &str,
            path: &Path,
            _max_bytes: u64,
            _progress: &mut dyn FnMut(Note),
        ) -> Result<(), FetchError> {
            use std::io::Write as _;
            let io = |e| FetchError::Io(path.to_path_buf(), e);
            let bytes = std::fs::read(FIXTURE_PBF).unwrap();
            let (head, tail) = bytes.split_at(bytes.len() / 2);
            let first = self.parts.borrow().is_empty();
            self.parts.borrow_mut().push(path.to_path_buf());
            // As the real download does: the folder is made, and a file of this name is
            // removed first.
            std::fs::create_dir_all(path.parent().unwrap()).map_err(io)?;
            freemapper_fs::create_new_file(path)
                .and_then(|mut file| file.write_all(head))
                .map_err(io)?;
            if first {
                let second = fetch_extract(
                    self,
                    self.cache,
                    &extract_of("brandenburg", 0),
                    FetchMode::Online,
                    &mut |_| {},
                );
                *self.second.borrow_mut() = Some(second);
            }
            std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(path)
                .and_then(|mut file| file.write_all(tail))
                .map_err(io)
        }
    }

    #[test]
    fn two_downloads_of_one_extract_do_not_share_a_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = Interleaved {
            cache: &cache,
            parts: Default::default(),
            second: Default::default(),
        };
        let first = fetch_extract(
            &fetcher,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Online,
            &mut |_| {},
        );
        let parts = fetcher.parts.borrow();
        assert_eq!(parts.len(), 2, "{parts:?} {:?}", fetcher.second.borrow());
        assert_ne!(parts[0], parts[1], "each download has its own partial file");
        let second = fetcher.second.borrow_mut().take().unwrap();
        let (first, second) = (first.unwrap(), second.unwrap());
        assert_eq!(first.path, second.path);
        assert_eq!(extracts(&cache), ["brandenburg_2026-11-06.osm.pbf"]);
        assert_eq!(
            std::fs::read(&first.path).unwrap(),
            std::fs::read(FIXTURE_PBF).unwrap()
        );
    }

    /// The fixture cut `from_end` bytes before its end, or with `extra` bytes after it.
    fn cut_fixture(from_end: usize, extra: &[u8]) -> Vec<u8> {
        let mut bytes = std::fs::read(FIXTURE_PBF).unwrap();
        bytes.truncate(bytes.len() - from_end);
        bytes.extend_from_slice(extra);
        bytes
    }

    /// A download that ends early starts like an extract, so the first block alone does not
    /// tell: the whole file is walked before it gets its name.
    #[test]
    fn a_cut_extract_never_gets_its_name() {
        let whole = std::fs::read(FIXTURE_PBF).unwrap().len();
        for (name, bytes) in [
            ("ends inside its last block", cut_fixture(10, b"")),
            ("ends in the middle", cut_fixture(whole / 2, b"")),
            ("ends inside a block header", cut_fixture(0, b"\0\0")),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let cache = Cache::new(dir.path().to_path_buf());
            let fetcher = MapFetcher::default();
            fetcher.insert(STATE_URL, state("2026-11-06"));
            fetcher.insert(EXTRACT_URL, bytes);
            let err = online(&fetcher, &cache).unwrap_err();
            assert!(
                matches!(err, FetchError::CorruptExtract { .. }),
                "{name}: {err:?}"
            );
            assert!(
                extracts(&cache).is_empty(),
                "{name}: {:?}",
                extracts(&cache)
            );
        }
    }

    /// A damaged extract in the cache (cut by a run of an older version) does not hold up its
    /// region until it is a week old: the run says so, removes it and downloads a new one.
    #[test]
    fn a_damaged_cached_extract_is_removed_and_downloaded_again() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        std::fs::create_dir_all(cache.osm_dir()).unwrap();
        let damaged = cache.osm_dir().join("brandenburg_2026-11-05.osm.pbf");
        std::fs::write(&damaged, cut_fixture(10, b"")).unwrap();
        // Offline there is no other one: the run says what it removed and that none is left.
        let mut lines = Vec::new();
        let err = fetch_extract(
            &MapFetcher::default(),
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Offline,
            &mut |note| lines.push((note.id().to_string(), note.to_string())),
        )
        .unwrap_err();
        assert!(matches!(err, FetchError::OsmExtractMissing), "{err:?}");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!(lines[0].0, "warning-osm-extract-damaged");
        assert!(
            lines[0].1.contains("brandenburg_2026-11-05.osm.pbf"),
            "{}",
            lines[0].1
        );
        assert!(!damaged.exists());

        std::fs::write(&damaged, cut_fixture(10, b"")).unwrap();
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-11-06");
        let extract = online(&fetcher, &cache).unwrap();
        assert_eq!(extract.date.to_string(), "2026-11-06");
        assert_eq!(extracts(&cache), ["brandenburg_2026-11-06.osm.pbf"]);
    }

    /// Sets the time of the last use of `path` to `ago` before now.
    fn used(path: &Path, ago: std::time::Duration) {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(crate::clock::now() - ago)
            .unwrap();
    }

    /// Another run may be reading the older extract: one a run took within the last hour stays
    /// when a newer one arrives, and goes with a later run.
    #[test]
    fn an_older_extract_in_use_outlasts_a_newer_one() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        serve(&fetcher, "2026-10-01");
        let old = online(&fetcher, &cache).unwrap();
        used(&old.path, std::time::Duration::from_secs(3 * 3600));
        // A run takes the extract from the cache, which counts as a use.
        let taken = fetch_extract(
            &fetcher,
            &cache,
            &extract_of("brandenburg", 0),
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(taken.path, old.path);
        fetcher.insert(STATE_URL, state("2026-11-06"));
        let new = online(&fetcher, &cache).unwrap();
        assert_eq!(new.date.to_string(), "2026-11-06");
        assert_eq!(
            extracts(&cache),
            [
                "brandenburg_2026-10-01.osm.pbf",
                "brandenburg_2026-11-06.osm.pbf"
            ]
        );
        // Hours later nobody reads the older one any more: the next run removes it.
        used(&old.path, std::time::Duration::from_secs(3 * 3600));
        let again = online(&fetcher, &cache).unwrap();
        assert_eq!(again.path, new.path);
        assert_eq!(extracts(&cache), ["brandenburg_2026-11-06.osm.pbf"]);
    }

    #[test]
    fn corrupt_extract_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let broken = dir.path().join("brandenburg_2026-11-06.osm.pbf");
        std::fs::write(&broken, b"not a pbf").unwrap();
        let err = read_extract(&broken, &school_box(), &candidates_wanted).unwrap_err();
        assert!(
            err.to_string().contains("brandenburg_2026-11-06.osm.pbf"),
            "{err}"
        );
    }

    #[test]
    fn failed_download_leaves_no_extract() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert(STATE_URL, state("2026-11-06"));
        fetcher.insert(EXTRACT_URL, b"<html>not a pbf</html>".to_vec());
        let err = online(&fetcher, &cache).unwrap_err();
        assert!(matches!(err, FetchError::CorruptExtract { .. }), "{err:?}");
        assert!(extracts(&cache).is_empty(), "{:?}", extracts(&cache));
    }

    /// A way is read only when it has tags and they are wanted.
    #[test]
    fn a_way_needs_tags_and_the_filter_has_to_want_them() {
        use crate::fetch::test_support::osm_pbf_with;

        let pbf = osm_pbf_with(
            &[(1, 52.5, 13.3, &[]), (2, 52.5001, 13.3001, &[])],
            &[
                (10, &[1, 2], &[("highway", "path")]),
                (11, &[1, 2], &[("barrier", "fence")]),
                (12, &[1, 2], &[]),
            ],
            // Members of a relation are read too, whatever their own tags say.
            &[(
                20,
                &[(11, "outer"), (12, "outer")],
                &[("type", "multipolygon")],
            )],
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ways.osm.pbf");
        std::fs::write(&path, pbf).unwrap();
        let area = crate::area::GeoBox {
            min_lat: 52.0,
            min_lon: 13.0,
            max_lat: 53.0,
            max_lon: 14.0,
        };
        // The filter takes the paths, the relation and, to show that a way without tags never
        // gets in, the empty list.
        let wanted = |tags: &[(String, String)]| {
            tags.iter()
                .all(|(key, _)| key == "highway" || key == "type")
        };
        let ids: Vec<String> = read_extract(&path, &area, &wanted)
            .unwrap()
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, ["way/10"]);
    }

    /// The later passes read only the blobs that can hold what they look for: a way and its
    /// nodes spread over several blobs still come out whole, also the node far outside the area.
    #[test]
    fn a_way_over_several_blobs_keeps_every_node() {
        use crate::fetch::test_support::osm_pbf_with;

        let mut pbf = osm_pbf_with(&[(1, 52.5, 13.3, &[])], &[], &[]);
        pbf.extend(osm_pbf_with(&[(50, 10.0, 10.0, &[])], &[], &[]));
        pbf.extend(osm_pbf_with(&[(900, 0.0, 0.0, &[])], &[], &[]));
        pbf.extend(osm_pbf_with(
            &[],
            &[(10, &[1, 900], &[("highway", "path")])],
            &[],
        ));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blobs.osm.pbf");
        std::fs::write(&path, pbf).unwrap();
        let area = GeoBox {
            min_lat: 52.0,
            min_lon: 13.0,
            max_lat: 53.0,
            max_lon: 14.0,
        };
        let features = read_extract(&path, &area, &|_| true).unwrap();
        assert_eq!(features.len(), 1);
        assert_eq!(
            features[0].geometry,
            OsmGeometry::Line(vec![
                LatLon {
                    lat: 52.5,
                    lon: 13.3
                },
                LatLon { lat: 0.0, lon: 0.0 },
            ])
        );
    }
}
