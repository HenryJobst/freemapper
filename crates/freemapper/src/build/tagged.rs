// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tagged features for the candidate rules: GeoJSON features (a point, lines or polygons in a
//! projected CRS) as [`OsmFeature`]s. The tags are the caller's (`berlin:*` for Geoportal Berlin,
//! `alkis:*` for the state cadastres), so an OSM rule can never match them.

use freemapper_adapter_api::tags;
use geo::{BoundingRect as _, Centroid as _, InteriorPoint as _};
use serde_json::Value;

use crate::crs::{Crs, LatLon, ProjectedPoint};
use crate::sources::osm::{OsmFeature, OsmGeometry};

/// A monument area with a side longer than this is tagged `freemapper:size=large`: the mapper
/// can draw its outline instead of the 526 point.
const LARGE_MONUMENT_M: f64 = 3.0;

/// Where the point of a polygon lies, for the rules that draw a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PointOn {
    /// The centroid (Geoportal Berlin, the vereinfacht passages); it can lie off a bent area.
    Centroid,
    /// A point on the surface (full ALKIS: the Brandenburg monuments are areas).
    Surface,
}

/// `alkis:geom` of a GeoJSON feature: `point`, `line` or `area`; `None` for another geometry.
pub(crate) fn geom(feature: &Value) -> Option<&'static str> {
    match feature["geometry"]["type"].as_str()? {
        "Point" | "MultiPoint" => Some("point"),
        "LineString" | "MultiLineString" => Some("line"),
        "Polygon" | "MultiPolygon" => Some("area"),
        _ => None,
    }
}

pub(crate) fn position(c: &Value) -> Option<(f64, f64)> {
    Some((c.get(0)?.as_f64()?, c.get(1)?.as_f64()?))
}

pub(crate) fn latlon(crs: Crs, (easting, northing): (f64, f64)) -> Option<LatLon> {
    crs.inverse(ProjectedPoint { easting, northing })
}

fn line_of(crs: Crs, coordinates: &Value) -> Option<Vec<LatLon>> {
    coordinates
        .as_array()?
        .iter()
        .map(|c| position(c).and_then(|p| latlon(crs, p)))
        .collect()
}

/// One point of a GeoJSON position in `from`, in `to` (no reprojection when they are the same).
fn moved(c: &Value, from: Crs, to: Crs) -> Option<(f64, f64)> {
    let (easting, northing) = position(c)?;
    let p = to.reproject(from, ProjectedPoint { easting, northing })?;
    Some((p.easting, p.northing))
}

/// The polygons of an area feature (Polygon or MultiPolygon, holes kept) in `from`, in `to`.
/// Empty for other geometries. The canopy and stair builders read areas with it, which need the
/// area itself and not a rule's line or point.
pub(crate) fn polygons_in(feature: &Value, from: Crs, to: Crs) -> Vec<geo_types::Polygon<f64>> {
    let ring = |coordinates: &Value| -> Option<geo_types::LineString<f64>> {
        let points: Option<Vec<(f64, f64)>> = coordinates
            .as_array()?
            .iter()
            .map(|c| moved(c, from, to))
            .collect();
        Some(geo_types::LineString::from(points?))
    };
    let polygon = |rings: &Value| -> Option<geo_types::Polygon<f64>> {
        let mut rings = rings.as_array()?.iter().map(ring);
        let exterior = rings.next()??;
        Some(geo_types::Polygon::new(
            exterior,
            rings.collect::<Option<_>>()?,
        ))
    };
    let coordinates = &feature["geometry"]["coordinates"];
    match feature["geometry"]["type"].as_str() {
        Some("Polygon") => polygon(coordinates).into_iter().collect(),
        Some("MultiPolygon") => coordinates
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(polygon)
            .collect(),
        _ => Vec::new(),
    }
}

/// The lines of a line feature (LineString or MultiLineString, one per part) in `from`, in `to`.
/// Empty for other geometries.
pub(crate) fn lines_in(feature: &Value, from: Crs, to: Crs) -> Vec<geo_types::LineString<f64>> {
    let line = |coordinates: &Value| -> Option<geo_types::LineString<f64>> {
        let points: Option<Vec<(f64, f64)>> = coordinates
            .as_array()?
            .iter()
            .map(|c| moved(c, from, to))
            .collect();
        Some(geo_types::LineString::from(points?))
    };
    let coordinates = &feature["geometry"]["coordinates"];
    match feature["geometry"]["type"].as_str() {
        Some("LineString") => line(coordinates).into_iter().collect(),
        Some("MultiLineString") => coordinates
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(line)
            .collect(),
        _ => Vec::new(),
    }
}

/// The exterior ring of a polygon as a closed line (holes are dropped: candidates only) and a
/// point at `point_on`. A ring longer than [`LARGE_MONUMENT_M`] sets `large`.
fn polygon_parts(
    crs: Crs,
    rings: &Value,
    point_on: PointOn,
) -> Option<(Vec<LatLon>, LatLon, bool)> {
    let exterior = rings.get(0)?.as_array()?;
    let points: Vec<(f64, f64)> = exterior.iter().filter_map(position).collect();
    let polygon = geo_types::Polygon::new(geo_types::LineString::from(points.clone()), Vec::new());
    let centroid = match point_on {
        PointOn::Centroid => polygon.centroid()?,
        PointOn::Surface => polygon.interior_point()?,
    };
    let rect = polygon.bounding_rect()?;
    let large = rect.width().max(rect.height()) > LARGE_MONUMENT_M;
    let ring = points
        .iter()
        .map(|p| latlon(crs, *p))
        .collect::<Option<_>>()?;
    Some((ring, latlon(crs, (centroid.x(), centroid.y()))?, large))
}

/// The tagged features of one layer, ready for the rules: a point stays a point, each part of a
/// MultiLineString is a line, each polygon is its exterior as a closed line plus a point at
/// `point_on` (a rule picks one by its `draw`). `crs` is the CRS of the coordinates. Id:
/// `<id_prefix>/<feature id>`; `tags` gives the tags of a feature.
pub(crate) fn tagged_features(
    id_prefix: &str,
    features: &[Value],
    crs: Crs,
    point_on: PointOn,
    tags: impl Fn(&Value) -> Vec<(String, String)>,
) -> Vec<OsmFeature> {
    let mut out = Vec::new();
    for feature in features {
        let id = format!("{id_prefix}/{}", feature["id"].as_str().unwrap_or_default());
        let tags = tags(feature);
        let coordinates = &feature["geometry"]["coordinates"];
        let mut push = |tags: Vec<(String, String)>, geometry| {
            out.push(OsmFeature {
                id: id.clone(),
                tags,
                geometry,
            });
        };
        let polygon = |rings: &Value, push: &mut dyn FnMut(Vec<(String, String)>, OsmGeometry)| {
            let Some((ring, centre, large)) = polygon_parts(crs, rings, point_on) else {
                return;
            };
            let mut point_tags = tags.clone();
            if large {
                point_tags.push((tags::SIZE_KEY.to_string(), "large".to_string()));
                point_tags.sort();
            }
            push(tags.clone(), OsmGeometry::Line(ring));
            push(point_tags, OsmGeometry::Point(centre));
        };
        match feature["geometry"]["type"].as_str() {
            Some("Point") => {
                if let Some(p) = position(coordinates).and_then(|p| latlon(crs, p)) {
                    push(tags.clone(), OsmGeometry::Point(p));
                }
            }
            Some("LineString") => {
                if let Some(line) = line_of(crs, coordinates) {
                    push(tags.clone(), OsmGeometry::Line(line));
                }
            }
            Some("MultiLineString") => {
                for line in coordinates.as_array().into_iter().flatten() {
                    if let Some(line) = line_of(crs, line) {
                        push(tags.clone(), OsmGeometry::Line(line));
                    }
                }
            }
            Some("Polygon") => polygon(coordinates, &mut push),
            Some("MultiPolygon") => {
                for rings in coordinates.as_array().into_iter().flatten() {
                    polygon(rings, &mut push);
                }
            }
            _ => {}
        }
    }
    out
}
