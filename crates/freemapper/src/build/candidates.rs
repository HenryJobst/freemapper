// SPDX-License-Identifier: AGPL-3.0-or-later

//! OSM features → candidate objects for the candidates template map (spec §4.5).

use freemapper_adapter_api::codes;
use freemapper_adapter_api::tags;
use std::collections::HashMap;

use chrono::NaiveDate;
use geo::{BooleanOps as _, BoundingRect as _, Distance as _, Euclidean, Length as _};
use serde::Deserialize;

use crate::build::control_sites::CONTROL_KEY;
use crate::build::line_join::TOUCH_M;
use crate::crs::{LatLon, ProjectedPoint};
use crate::georef::{GeorefError, Georeferencing};
use crate::map_kind::{MapKind, Sport};
use crate::measure::{PaperMm, SymbolMm, SymbolScale};
use crate::omap::{MapCoord, MapObject, MapObjectKind, SymbolSet, closed_ring};
use crate::sources::osm::{OsmFeature, OsmGeometry, OsmPolygon, Tags};

const EMBEDDED_RULES: &str = include_str!("../../../../assets/rules/osm-candidates.toml");
const STATE_RULES: &str = include_str!("../../../../assets/rules/state-candidates.toml");
/// Areas are cut this far beyond the map area and its buffer. OCAD draws only up to 2 m of paper
/// from the origin and loses an area with one point beyond; the cut, which a symbol with an outline
/// draws as a shore, stays clear of the map.
const AREA_CUT_MM: PaperMm = PaperMm(100.0);
/// Line pieces shorter than this on paper are left over from clipping at the buffer edge.
pub(crate) const MIN_LINE_MM: PaperMm = PaperMm(1.0);

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("invalid candidate rules: {0}")]
pub struct RulesError(String);

/// How a matched feature is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Draw {
    Point,
    /// A node drawn as a horizontal line of this length on paper (mm).
    ShortLine(f64),
    Line,
    /// A way drawn as an area: a strip along it of this width on the ground (metres), or of its
    /// `width` tag (see `CORRIDOR_WIDTH_RANGE_M`).
    Corridor(f64),
    Area,
}

/// Where a matched feature goes: the candidates template map or the map itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    #[default]
    Candidates,
    Map,
}

/// The symbol a feature becomes.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub code: String,
    pub draw: Draw,
    pub target: Target,
    /// The tags the rule matched, `k=v; k=v`.
    pub matched: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DrawKind {
    Point,
    Line,
    Area,
}

#[derive(Debug, Deserialize)]
struct RuleFile {
    rule: Vec<RuleEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleEntry {
    when: Vec<String>,
    draw: DrawKind,
    point_as_short_line_mm: Option<f64>,
    corridor_m: Option<f64>,
    #[serde(default)]
    target: Target,
    schoolyard: Option<String>,
    sprint: Option<String>,
    /// The ISOM code of a forest map, [`SKIP`] to leave the feature out; without it a forest
    /// map takes the sprint code (the ISOM set answers it through its aliases).
    forest: Option<String>,
}

#[derive(Debug, Clone)]
enum Test {
    /// `key=a|b`; `None` for `*`.
    Values(Option<Vec<String>>),
    /// `key<number`: the value is a number below this.
    Below(f64),
    /// `key>=number`: the value is a number of at least this.
    AtLeast(f64),
}

#[derive(Debug, Clone)]
struct Condition {
    key: String,
    test: Test,
    /// `key!=value`: holds when the tag is absent or has none of the values.
    negated: bool,
}

#[derive(Debug, Clone)]
struct Rule {
    when: Vec<Condition>,
    draw: DrawKind,
    point_as_short_line_mm: Option<f64>,
    corridor_m: Option<f64>,
    target: Target,
    schoolyard: Option<String>,
    sprint: Option<String>,
    /// The ISOM code of a forest map, [`SKIP`] to leave the feature out; without it a forest
    /// map takes the sprint code (the ISOM set answers it through its aliases).
    forest: Option<String>,
}

/// The `forest` value of a rule that matches and draws nothing: the feature is left out of a
/// forest map, later rules are not asked.
const SKIP: &str = "-";

impl Rule {
    /// The code of this rule for `kind`, `None` when the rule does not take part.
    fn code_for(&self, kind: MapKind) -> Option<&String> {
        match kind {
            MapKind::Schoolyard => self.schoolyard.as_ref(),
            MapKind::Sprint => self.sprint.as_ref(),
            MapKind::Forest => self.forest.as_ref().or(self.sprint.as_ref()),
        }
    }
}

/// Candidate rules: OSM tags → symbol codes per map kind.
#[derive(Debug, Clone)]
pub struct Rules {
    rules: Vec<Rule>,
    osm: bool,
    sport: Sport,
}

pub(super) fn value<'a>(tags: &'a [(String, String)], key: &str) -> Option<&'a str> {
    tags.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// A tag value as a positive number: `1.2`, `1,2`, `1.2 m`.
pub(super) fn number(value: &str) -> Option<f64> {
    let value = value.trim();
    let value = value.strip_suffix('m').unwrap_or(value).trim_end();
    let n: f64 = value.replace(',', ".").parse().ok()?;
    (n.is_finite() && n > 0.0).then_some(n)
}

impl Condition {
    fn holds(&self, tags: &Tags) -> bool {
        let matches = match (value(tags, &self.key), &self.test) {
            (Some(_), Test::Values(None)) => true,
            (Some(v), Test::Values(Some(values))) => values.iter().any(|allowed| {
                // `Mauerkante*` is a prefix (only the Berlin rules use it).
                allowed == v || allowed.strip_suffix('*').is_some_and(|p| v.starts_with(p))
            }),
            (Some(v), Test::Below(limit)) => number(v).is_some_and(|n| n < *limit),
            // A list (`110000;380000`) holds when one of its values does.
            (Some(v), Test::AtLeast(limit)) => v.split(';').filter_map(number).any(|n| n >= *limit),
            (None, _) => false,
        };
        matches != self.negated
    }
}

impl Rules {
    /// The rules shipped with freemapper (`assets/rules/osm-candidates.toml`).
    pub fn embedded() -> Self {
        Self {
            osm: true,
            ..Self::from_toml(EMBEDDED_RULES).expect("embedded candidate rules are valid")
        }
    }

    /// The Geoportal Berlin rules, which Berlin's set brings (ADR 0149): `berlin:*` tags only.
    pub fn berlin() -> Self {
        let rules = crate::build::sets::drawing_of_source("geoportal-berlin/")
            .map_or("", |drawing| drawing.rules);
        Self::from_toml(rules).expect("Berlin's rules are valid")
    }

    /// The BDOT10k rules, which the roads set of Poland brings (ADR 0187): `bdot:*` tags only.
    pub fn bdot() -> Self {
        let rules =
            crate::build::sets::drawing_of_source("bdot10k/").map_or("", |drawing| drawing.rules);
        Self::from_toml(rules).expect("the BDOT10k rules are valid")
    }

    /// The ALKIS vereinfacht rules (`assets/rules/state-candidates.toml`): `alkis:*` tags only.
    pub fn states() -> Self {
        Self::from_toml(STATE_RULES).expect("embedded state rules are valid")
    }

    pub fn from_toml(text: &str) -> Result<Self, RulesError> {
        let file: RuleFile = toml::from_str(text).map_err(|e| RulesError(e.to_string()))?;
        file.rule
            .into_iter()
            .map(|entry| {
                let when = entry
                    .when
                    .iter()
                    .map(|condition| {
                        // A comparison key is a plain tag name: `name=a>=b` is a value match and
                        // `a|b>=c` (a value list as key) is rejected below.
                        let compare = if let Some((key, limit)) = condition
                            .split_once(">=")
                            .filter(|(key, _)| !key.contains(['=', '|']))
                        {
                            Some((key, limit, Test::AtLeast as fn(f64) -> Test))
                        } else if !condition.contains('=') {
                            condition
                                .split_once('<')
                                .map(|(key, limit)| (key, limit, Test::Below as fn(f64) -> Test))
                        } else {
                            None
                        };
                        if let Some((key, limit, test)) = compare {
                            let limit = number(limit).ok_or_else(|| {
                                RulesError(format!(
                                    "condition {condition:?}: {limit:?} is no number"
                                ))
                            })?;
                            return Ok(Condition {
                                key: key.to_string(),
                                test: test(limit),
                                negated: false,
                            });
                        }
                        let (key, values) = condition.split_once('=').ok_or_else(|| {
                            RulesError(format!("condition {condition:?} lacks `=` or `<`"))
                        })?;
                        let (key, negated) = match key.strip_suffix('!') {
                            Some(key) => (key, true),
                            None => (key, false),
                        };
                        if key.contains(['<', '>']) {
                            return Err(RulesError(format!(
                                "condition {condition:?}: only `key<number` and `key>=number` compare"
                            )));
                        }
                        if values != "*" && values.split('|').any(|v| v.is_empty() || v == "*") {
                            return Err(RulesError(format!(
                                "condition {condition:?}: a value list has an empty or bare `*` entry"
                            )));
                        }
                        Ok(Condition {
                            key: key.to_string(),
                            test: Test::Values(
                                (values != "*")
                                    .then(|| values.split('|').map(str::to_string).collect()),
                            ),
                            negated,
                        })
                    })
                    .collect::<Result<Vec<_>, RulesError>>()?;
                let problem = if !when.iter().any(|c| !c.negated) {
                    Some("needs a condition that is not negated")
                } else if entry.schoolyard.is_none()
                    && entry.sprint.is_none()
                    && entry.forest.is_none()
                {
                    Some("has no symbol for any map kind")
                } else if entry.point_as_short_line_mm.is_some() && entry.draw != DrawKind::Line {
                    Some("point_as_short_line_mm needs draw = \"line\"")
                } else if entry.corridor_m.is_some() && entry.draw != DrawKind::Line {
                    Some("corridor_m needs draw = \"line\"")
                } else if entry.corridor_m.is_some_and(|w| !(w.is_finite() && w > 0.0)) {
                    Some("corridor_m must be a positive number")
                } else if entry.corridor_m.is_some() && entry.point_as_short_line_mm.is_some() {
                    Some("corridor_m and point_as_short_line_mm exclude each other")
                } else {
                    None
                };
                if let Some(problem) = problem {
                    return Err(RulesError(format!("rule {:?} {problem}", entry.when)));
                }
                Ok(Rule {
                    when,
                    draw: entry.draw,
                    point_as_short_line_mm: entry.point_as_short_line_mm,
                    corridor_m: entry.corridor_m,
                    target: entry.target,
                    schoolyard: entry.schoolyard,
                    sprint: entry.sprint,
                    forest: entry.forest,
                })
            })
            .collect::<Result<_, _>>()
            .map(|rules| Self { rules, osm: false, sport: Sport::Foot })
    }

    /// The symbol codes the rules draw on a map of `kind`.
    #[cfg(test)]
    pub(crate) fn codes(&self, kind: MapKind) -> Vec<String> {
        self.rules
            .iter()
            .filter_map(|r| r.code_for(kind).cloned())
            .filter(|code| code != SKIP)
            .collect()
    }

    /// The symbol codes of the rules drawn as points, both map kinds.
    #[cfg(test)]
    pub(crate) fn point_codes(&self) -> Vec<String> {
        self.rules
            .iter()
            .filter(|r| r.draw == DrawKind::Point)
            .flat_map(|r| [r.schoolyard.clone(), r.sprint.clone(), r.forest.clone()])
            .flatten()
            .filter(|code| code != SKIP)
            .collect()
    }

    pub(crate) fn with_sport(mut self, sport: Sport) -> Self {
        self.sport = sport;
        self
    }

    /// Whether a rule with a symbol for `kind` holds for `tags` (used to filter the extract).
    pub fn wants(&self, tags: &[(String, String)], kind: MapKind) -> bool {
        let tags = tags.to_vec();
        if self.osm && self.sport == Sport::Mtbo && super::mtbo::highway(&tags).is_some() {
            return true;
        }
        self.rules
            .iter()
            .filter(|r| r.code_for(kind).is_some())
            .any(|r| r.when.iter().all(|c| c.holds(&tags)))
    }

    /// The symbol of the first rule with a symbol for `kind` whose conditions and geometry match;
    /// `None` when no rule matches.
    pub fn symbol_for(&self, tags: &Tags, geometry: &OsmGeometry, kind: MapKind) -> Option<Match> {
        self.symbol_for_sport(tags, geometry, kind, self.sport)
    }

    fn symbol_for_sport(
        &self,
        tags: &Tags,
        geometry: &OsmGeometry,
        kind: MapKind,
        sport: Sport,
    ) -> Option<Match> {
        let closed =
            matches!(geometry, OsmGeometry::Line(p) if p.len() > 3 && p.first() == p.last());
        if self.osm
            && sport == Sport::Mtbo
            && matches!(geometry, OsmGeometry::Line(_))
            && let Some(highway) = super::mtbo::highway(tags)
        {
            let code = super::mtbo::way_symbol(tags, highway);
            return Some(Match {
                code: code.unwrap_or(super::mtbo::UNCERTAIN_PATH).to_string(),
                draw: Draw::Line,
                target: if code.is_some() {
                    Target::Map
                } else {
                    Target::Candidates
                },
                matched: super::mtbo::way_tags(tags),
            });
        }
        let rule = self.rules.iter().find_map(|rule| {
            // A rule without a symbol for this map kind does not take part (as in `wants`).
            if rule.code_for(kind).is_none() || !rule.when.iter().all(|c| c.holds(tags)) {
                return None;
            }
            let draw = match (rule.draw, geometry) {
                (DrawKind::Point, OsmGeometry::Point(_)) => Draw::Point,
                (DrawKind::Line, OsmGeometry::Line(_)) => match rule.corridor_m {
                    Some(width) => Draw::Corridor(width),
                    None => Draw::Line,
                },
                (DrawKind::Line, OsmGeometry::Point(_)) => {
                    Draw::ShortLine(rule.point_as_short_line_mm?)
                }
                (DrawKind::Area, OsmGeometry::Line(_)) if closed => Draw::Area,
                (DrawKind::Area, OsmGeometry::Area(_)) => Draw::Area,
                _ => return None,
            };
            Some((rule, draw))
        })?;
        let (rule, draw) = rule;
        let code = rule.code_for(kind).filter(|code| *code != SKIP)?.clone();
        let matched = rule
            .when
            .iter()
            .filter_map(|c| Some(format!("{}={}", c.key, value(tags, &c.key)?)))
            .collect::<Vec<_>>()
            .join("; ");
        // Other datasets describe foot or motor access. Keep those lines available for survey.
        let uncertain = sport == Sport::Mtbo
            && matches!(draw, Draw::Line)
            && super::content::PATH_CODES.contains(&code.as_str());
        Some(Match {
            code: if uncertain {
                super::mtbo::UNCERTAIN_PATH.into()
            } else {
                code
            },
            draw,
            target: if uncertain {
                Target::Candidates
            } else {
                rule.target
            },
            matched,
        })
    }
}

fn symbol_sport(set: &SymbolSet) -> Sport {
    if set.is_mtbo() {
        Sport::Mtbo
    } else {
        Sport::Foot
    }
}

/// Clipping a ring also cuts it at one of its corners, where nothing ends: the two pieces that
/// meet there become one again.
fn join_at_the_ring_start(pieces: &mut Vec<geo_types::LineString<f64>>) {
    let meet = (0..pieces.len())
        .flat_map(|a| (0..pieces.len()).map(move |b| (a, b)))
        .find(|&(a, b)| a != b && pieces[a].0.last() == pieces[b].0.first());
    if let Some((a, b)) = meet {
        let rest = std::mem::replace(&mut pieces[b], geo_types::LineString(Vec::new()));
        pieces[a].0.extend(rest.0.into_iter().skip(1));
        pieces.remove(b);
    }
}

/// Objects for the features within `buffer_m` of `map_area` (EPSG:25833) whose rule has `target`,
/// tagged with their provenance (`source`: `osm`, `geoportal-berlin/<layer>`) and `currency`.
/// Features from other sources carry `freemapper:*` tags (their `freemapper:source_id`, …) that
/// the objects take over; an OSM feature cannot set them.
#[allow(clippy::too_many_arguments)]
pub fn osm_objects(
    features: &[OsmFeature],
    rules: &Rules,
    target: Target,
    kind: MapKind,
    map_area: &geo_types::Polygon<f64>,
    buffer_m: f64,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
    source: &str,
    currency: NaiveDate,
) -> Result<Vec<MapObject>, GeorefError> {
    let projected = |p: &LatLon| {
        let q = georef.crs().forward(*p);
        geo_types::coord! { x: q.easting, y: q.northing }
    };
    let to_map = |p: &LatLon| -> Result<MapCoord, GeorefError> { georef.geographic_to_map(*p) };
    let projected_polygon = |polygon: &OsmPolygon| {
        let ring =
            |points: &Vec<LatLon>| geo_types::LineString(points.iter().map(projected).collect());
        geo_types::Polygon::new(
            ring(&polygon.outer),
            polygon.holes.iter().map(ring).collect(),
        )
    };
    // Lines are clipped to the map area's bounding box plus buffer, like the land use objects, so
    // they never reach into the peripheral information.
    let clip = map_area.bounding_rect().map(|r| {
        geo_types::Rect::new(
            geo_types::coord! { x: r.min().x - buffer_m, y: r.min().y - buffer_m },
            geo_types::coord! { x: r.max().x + buffer_m, y: r.max().y + buffer_m },
        )
    });
    let area_window = map_area.bounding_rect().map(|r| {
        let margin = buffer_m + AREA_CUT_MM.metres(georef.scale_denominator);
        geo_types::Rect::new(
            geo_types::coord! { x: r.min().x - margin, y: r.min().y - margin },
            geo_types::coord! { x: r.max().x + margin, y: r.max().y + margin },
        )
    });
    // The objects of an area: itself, or its pieces in the window when it reaches beyond.
    let area_pieces =
        |polygon: &geo_types::Polygon<f64>| -> Result<Vec<(MapObjectKind, Vec<MapCoord>)>, GeorefError> {
            use geo::Contains as _;
            let beyond = area_window.filter(|window| {
                polygon.bounding_rect().is_some_and(|r| !window.contains(&r))
            });
            let cut = match beyond {
                Some(window) => polygon.intersection(&window.to_polygon()).0,
                None => vec![polygon.clone()],
            };
            cut.iter()
                .map(|polygon| {
                    let coords = polygon_coords(polygon, georef)?;
                    Ok((MapObjectKind::Path, coords))
                })
                .collect()
        };
    let min_length = MIN_LINE_MM.metres(georef.scale_denominator);
    let scale = SymbolScale::new(kind, georef.scale_denominator);
    let mut objects = Vec::new();
    // The cadastre cuts a wall into short segments; the length limit holds for the whole wall.
    let joined;
    let features = if source == tags::SOURCE_OSM {
        features
    } else {
        joined = join_touching_lines(features, rules, target, kind, symbol_set, georef, source);
        &joined
    };
    let sport = symbol_sport(symbol_set);
    let projected_line =
        |points: &[LatLon]| geo_types::LineString(points.iter().map(projected).collect());
    let leaves_clip = |line: &geo_types::LineString<f64>| {
        clip.is_some_and(|clip| {
            line.coords().any(|c| {
                c.x < clip.min().x || c.x > clip.max().x || c.y < clip.min().y || c.y > clip.max().y
            })
        })
    };
    // What of a line lies inside the clip.
    let inside = |line: geo_types::LineString<f64>| -> Vec<geo_types::LineString<f64>> {
        match clip.filter(|_| leaves_clip(&line)) {
            Some(clip) => {
                let ring = line.is_closed();
                let mut pieces = clip
                    .to_polygon()
                    .clip(&geo_types::MultiLineString(vec![line]), false)
                    .0;
                if ring {
                    join_at_the_ring_start(&mut pieces);
                }
                pieces
            }
            None => vec![line],
        }
    };
    // The pieces of the lines whose symbol has a minimum length in the norm. It holds for the
    // whole line on the map: OSM starts a new way at every bridge.
    let limited: Vec<LimitedPiece> = features
        .iter()
        .enumerate()
        .filter_map(|(feature, f)| match &f.geometry {
            OsmGeometry::Line(points) => {
                let found = rules.symbol_for_sport(&f.tags, &f.geometry, kind, sport)?;
                let min = norm_min_line_mm(&found.code).filter(|_| found.draw == Draw::Line)?;
                let min_m = min.metres(scale);
                Some(
                    inside(projected_line(points))
                        .into_iter()
                        .map(move |line| LimitedPiece {
                            feature,
                            code: found.code.clone(),
                            min_m,
                            line,
                        }),
                )
            }
            _ => None,
        })
        .flatten()
        .collect();
    let mut too_short: HashMap<usize, Vec<bool>> = HashMap::new();
    for (piece, run) in limited.iter().zip(run_lengths(&limited)) {
        too_short
            .entry(piece.feature)
            .or_default()
            .push(run < piece.min_m);
    }
    for (index, feature) in features.iter().enumerate() {
        let Some(found) = rules
            .symbol_for_sport(&feature.tags, &feature.geometry, kind, sport)
            .filter(|found| found.target == target)
        else {
            continue;
        };
        let Some(symbol_id) = symbol_set.id_for_code(&found.code) else {
            continue;
        };
        let distance = match &feature.geometry {
            OsmGeometry::Point(p) => Euclidean.distance(&geo_types::Point(projected(p)), map_area),
            // The edge of an area round the whole map is far away.
            OsmGeometry::Line(points) if found.draw == Draw::Area => Euclidean.distance(
                &geo_types::Polygon::new(points.iter().map(projected).collect(), Vec::new()),
                map_area,
            ),
            OsmGeometry::Line(points) => Euclidean.distance(
                &geo_types::LineString(points.iter().map(projected).collect()),
                map_area,
            ),
            OsmGeometry::Area(polygons) => polygons
                .iter()
                .map(|polygon| Euclidean.distance(&projected_polygon(polygon), map_area))
                .fold(f64::INFINITY, f64::min),
        };
        if distance > buffer_m {
            continue;
        }
        let too_short = too_short.get(&index);
        // A stairway runs uphill; OSM's `incline=down` counts along the way.
        let downhill = (found.code == codes::FOREST_STAIRWAY || found.code.starts_with("532."))
            && value(&feature.tags, "incline") == Some("down");
        let pieces = match (&feature.geometry, found.draw) {
            (OsmGeometry::Line(_), Draw::Line)
                if too_short.is_some_and(|pieces| pieces.iter().all(|short| *short)) =>
            {
                continue;
            }
            (OsmGeometry::Line(points), Draw::Line) if leaves_clip(&projected_line(points)) => {
                let mut pieces = Vec::new();
                for (at, piece) in inside(projected_line(points)).into_iter().enumerate() {
                    if Euclidean.length(&piece) < min_length
                        || too_short.is_some_and(|pieces| pieces[at])
                    {
                        continue;
                    }
                    let mut coords = piece
                        .coords()
                        .map(|c| {
                            georef.projected_to_map(ProjectedPoint {
                                easting: c.x,
                                northing: c.y,
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?;
                    if downhill {
                        coords.reverse();
                    }
                    pieces.push((MapObjectKind::Path, coords));
                }
                pieces
            }
            (OsmGeometry::Point(p), Draw::Point) => {
                vec![(MapObjectKind::Point { rotation_rad: 0.0 }, vec![to_map(p)?])]
            }
            (OsmGeometry::Point(p), Draw::ShortLine(mm)) => {
                let c = to_map(p)?;
                let half = (mm * 500.0).round() as i32;
                vec![(
                    MapObjectKind::Path,
                    vec![
                        MapCoord::new(c.x - half, c.y),
                        MapCoord::new(c.x + half, c.y),
                    ],
                )]
            }
            // A cadastre or survey line shorter than 1 mm on paper is not worth a candidate (the
            // clipped pieces above are held to the same limit).
            (OsmGeometry::Line(points), Draw::Line)
                if source != tags::SOURCE_OSM
                    && Euclidean.length(&geo_types::LineString(
                        points.iter().map(projected).collect(),
                    )) < min_length =>
            {
                continue;
            }
            (OsmGeometry::Line(points), Draw::Line) => {
                let mut coords = points.iter().map(to_map).collect::<Result<Vec<_>, _>>()?;
                if downhill {
                    coords.reverse();
                }
                let closed = coords.len() > 3 && coords.first() == coords.last();
                let coords = if closed {
                    // A ring (fence or hedge around a yard) stays closed in OOM.
                    closed_ring(&coords.iter().map(|c| (c.x, c.y)).collect::<Vec<_>>())
                } else {
                    coords
                };
                vec![(MapObjectKind::Path, coords)]
            }
            (OsmGeometry::Line(points), Draw::Corridor(default_width)) => {
                let width = value(&feature.tags, "width")
                    .and_then(number)
                    .unwrap_or(default_width)
                    .clamp(CORRIDOR_WIDTH_RANGE_M.0, CORRIDOR_WIDTH_RANGE_M.1);
                let line: Vec<_> = points.iter().map(projected).collect();
                let mut pieces = Vec::new();
                for polygon in corridor(&line, width) {
                    pieces.push((MapObjectKind::Path, polygon_coords(&polygon, georef)?));
                }
                pieces
            }
            // One object per polygon, the outer ring first, then its holes.
            (OsmGeometry::Line(points), Draw::Area) => area_pieces(&geo_types::Polygon::new(
                points.iter().map(projected).collect(),
                Vec::new(),
            ))?,
            (OsmGeometry::Area(polygons), Draw::Area) => {
                let mut pieces = Vec::new();
                for polygon in polygons {
                    pieces.extend(area_pieces(&projected_polygon(polygon))?);
                }
                pieces
            }
            _ => continue,
        };
        let own = |key: &str| {
            (source != tags::SOURCE_OSM)
                .then(|| value(&feature.tags, key))
                .flatten()
                .map(str::to_string)
        };
        let mut tags = vec![
            (tags::SOURCE_KEY.to_string(), source.to_string()),
            (
                tags::SOURCE_ID_KEY.to_string(),
                own(tags::SOURCE_ID_KEY).unwrap_or_else(|| feature.id.clone()),
            ),
        ];
        if source == tags::SOURCE_OSM {
            tags.push((tags::OSM_KEY.to_string(), found.matched));
        }
        if found.code == super::mtbo::UNCERTAIN_PATH {
            tags.push((super::content::CANDIDATE_ONLY_KEY.into(), "yes".into()));
            if let Some(barriers) = value(&feature.tags, super::mtbo::BARRIER_NODES) {
                tags.push((super::mtbo::BARRIER_NODES.into(), barriers.into()));
            }
        }
        // Whether a tap stands out enough to be drawn shows only on site: a sprint map keeps
        // drinking water off the base map.
        if kind == MapKind::Sprint && found.code == codes::WATER_FEATURE {
            tags.push((super::content::CANDIDATE_ONLY_KEY.into(), "yes".into()));
        }
        // A feature with a date of its own (Straßenbefahrung) is as old as that.
        tags.push((
            tags::CURRENCY_KEY.to_string(),
            own(tags::CURRENCY_KEY).unwrap_or_else(|| currency.to_string()),
        ));
        // The layer tag of every set first, then the engine's tags, then the tags a set keeps
        // besides (ADR 0149).
        let set_layers: Vec<String> = crate::build::sets::all_drawings()
            .map(|d| format!("{}:layer", d.tag_prefix))
            .collect();
        let set_tags: Vec<&str> = crate::build::sets::all_drawings()
            .flat_map(|d| d.kept_tags.iter().copied())
            .collect();
        for key in set_layers
            .iter()
            .map(String::as_str)
            .chain([
                "alkis:type",
                "tree:dataset",
                tags::ALSO_KEY,
                tags::ALKIS_KEY,
                tags::SIZE_KEY,
                tags::BAUM_KEY,
                tags::CROWN_KEY,
                tags::CURRENCY_GUESSED_KEY,
            ])
            .chain(set_tags.iter().copied())
        {
            if let Some(v) = own(key) {
                tags.push((key.to_string(), v));
            }
        }
        // A control site (ADR 0074) names its kind for the course planner.
        if source == tags::SOURCE_OSM
            && matches!(kind, MapKind::Sprint | MapKind::Forest)
            && let Some(site) = if found.code == CONTROL_CODE {
                control_kind(&feature.tags)
            } else if TOWER_CODES.contains(&found.code.as_str()) {
                tower_kind(&feature.tags)
            } else {
                None
            }
        {
            tags.push((CONTROL_KEY.to_string(), site.to_string()));
        }
        // A control site of a set names its kind by its layer or in `<prefix>:control`, which its
        // adapter writes (ADR 0077, 0149).
        if matches!(kind, MapKind::Sprint | MapKind::Forest)
            && found.code == CONTROL_CODE
            && let Some(drawing) = crate::build::sets::drawing_of_source(source)
            && let Some(site) = set_control_kind(drawing, &feature.tags)
        {
            tags.push((CONTROL_KEY.to_string(), site.to_string()));
        }
        // An OSM tree may give its crown diameter (metres) for the point generalization.
        if source == tags::SOURCE_OSM
            && let Some(crown) = value(&feature.tags, "diameter_crown").and_then(number)
        {
            tags.push((tags::CROWN_KEY.to_string(), crown.to_string()));
        }
        // A one-way ride gets its chevrons (ISMTBOM 841, ADR 0259).
        if source == tags::SOURCE_OSM
            && let Some(along) = super::mtbo::one_way_ride(&feature.tags, &found.code)
            && let Some(chevron_id) = symbol_set.id_for_code(super::mtbo::ONE_WAY_CODE)
        {
            for (_, coords) in pieces
                .iter()
                .filter(|(kind, _)| matches!(kind, MapObjectKind::Path))
            {
                for (at, rotation_rad) in super::mtbo::one_way_marks(coords, along) {
                    objects.push(MapObject {
                        symbol_id: chevron_id,
                        kind: MapObjectKind::Point { rotation_rad },
                        coords: vec![at],
                        tags: tags.clone(),
                    });
                }
            }
        }
        for (kind, coords) in pieces {
            objects.push(MapObject {
                symbol_id,
                kind,
                coords,
                tags: tags.clone(),
            });
        }
    }
    Ok(objects)
}

/// The map coordinates of a polygon in the map's CRS: the outer ring, then its holes.
fn polygon_coords(
    polygon: &geo_types::Polygon<f64>,
    georef: &Georeferencing,
) -> Result<Vec<MapCoord>, GeorefError> {
    let mut coords = Vec::new();
    for ring in std::iter::once(polygon.exterior()).chain(polygon.interiors()) {
        let ring = ring
            .coords()
            .map(|c| {
                georef
                    .projected_to_map(ProjectedPoint {
                        easting: c.x,
                        northing: c.y,
                    })
                    .map(|c| (c.x, c.y))
            })
            .collect::<Result<Vec<_>, _>>()?;
        coords.extend(closed_ring(&ring));
    }
    Ok(coords)
}

/// The minimum length on paper (mm) that ISSprOM 4.5 sets for a line symbol of the OSM rules:
/// 509.1 railway 4 mm, 510 and 511 power lines 3.75 mm, 528 prominent line feature 2.2 mm, 529
/// prominent uncrossable line feature 3 mm. A shorter line is not drawn unless it continues in others
/// ([`run_lengths`]): the norm means an isolated one.
fn norm_min_line_mm(code: &str) -> Option<SymbolMm> {
    let mm = match code {
        codes::RAILWAY => 4.0,
        codes::POWER_LINE | codes::MAJOR_POWER_LINE => 3.75,
        codes::PROMINENT_LINE => 2.2,
        codes::IMPASSABLE_LINE => 3.0,
        _ => return None,
    };
    Some(SymbolMm(mm))
}

/// A piece of a line inside the map whose symbol has a minimum length ([`norm_min_line_mm`]).
struct LimitedPiece {
    /// The index of its feature.
    feature: usize,
    code: String,
    /// The minimum length in metres on the ground.
    min_m: f64,
    line: geo_types::LineString<f64>,
}

/// Per piece, the length in metres of the whole line it belongs to: the pieces of one symbol
/// that an end of one joins to another, at its end or along it.
fn run_lengths(pieces: &[LimitedPiece]) -> Vec<f64> {
    let boxes: Vec<_> = pieces.iter().map(|p| p.line.bounding_rect()).collect();
    let apart = |a: usize, b: usize| match (boxes[a], boxes[b]) {
        (Some(a), Some(b)) => {
            a.min().x > b.max().x + TOUCH_M
                || b.min().x > a.max().x + TOUCH_M
                || a.min().y > b.max().y + TOUCH_M
                || b.min().y > a.max().y + TOUCH_M
        }
        _ => true,
    };
    let ends_on = |a: usize, b: usize| {
        let ends = &pieces[a].line.0;
        [ends.first(), ends.last()]
            .into_iter()
            .flatten()
            .any(|c| Euclidean.distance(&geo_types::Point::from(*c), &pieces[b].line) <= TOUCH_M)
    };
    // Every piece starts as a line of its own; pieces that meet take one number.
    let mut run: Vec<usize> = (0..pieces.len()).collect();
    for a in 0..pieces.len() {
        for b in 0..a {
            if run[a] != run[b]
                && pieces[a].code == pieces[b].code
                && !apart(a, b)
                && (ends_on(a, b) || ends_on(b, a))
            {
                let (from, to) = (run[a], run[b]);
                run.iter_mut().filter(|r| **r == from).for_each(|r| *r = to);
            }
        }
    }
    let mut lengths = vec![0.0; pieces.len()];
    for (piece, run) in pieces.iter().zip(&run) {
        lengths[*run] += Euclidean.length(&piece.line);
    }
    run.iter().map(|run| lengths[*run]).collect()
}

/// The symbol of the control sites ([`control_kind`]): 531 prominent man-made feature, x.
const CONTROL_CODE: &str = codes::PROMINENT_OBJECT;

/// The kind of control site an OSM object is, from its tags: street furniture that a course
/// setter can use as a control location.
fn control_kind(tags: &Tags) -> Option<&'static str> {
    [
        ("barrier", "bollard", "bollard"),
        ("highway", "street_lamp", "street_lamp"),
        ("amenity", "waste_basket", "waste_basket"),
        ("amenity", "bicycle_parking", "bicycle_parking"),
        ("amenity", "bench", "bench"),
    ]
    .into_iter()
    .find_map(|(key, v, kind)| (value(tags, key) == Some(v)).then_some(kind))
}

/// The symbols of towers and masts, 524 high tower and 525 small tower (ADR 0083).
const TOWER_CODES: [&str; 2] = [codes::HIGH_TOWER, codes::SMALL_TOWER];

/// The kind of control site a tower, mast or pylon is, from its tags. The drawing of the tower
/// does not say the kind, and a radio mast and a chimney are told apart on the ground.
fn tower_kind(tags: &Tags) -> Option<&'static str> {
    if value(tags, "power") == Some("tower") {
        return Some("pylon");
    }
    match value(tags, "man_made")? {
        "mast" | "communications_tower" => Some("mast"),
        "tower" => Some("tower"),
        "chimney" => Some("chimney"),
        "water_tower" => Some("water_tower"),
        "lighthouse" => Some("lighthouse"),
        _ => None,
    }
}

/// The kind of control site a feature of the set of `drawing` is: by its layer
/// (`SetDrawing::control_kinds`) or by the kind it names itself.
fn set_control_kind(
    drawing: &freemapper_adapter_api::extras::SetDrawing,
    tags: &Tags,
) -> Option<String> {
    let prefix = drawing.tag_prefix;
    if let Some(layer) = value(tags, &format!("{prefix}:layer"))
        && let Some((_, kind)) = drawing.control_kinds.iter().find(|(l, _)| *l == layer)
    {
        return Some(kind.to_string());
    }
    value(
        tags,
        &format!(
            "{prefix}:{}",
            freemapper_adapter_api::extras::CONTROL_PROPERTY
        ),
    )
    .map(str::to_string)
}

/// The full width of a [`Draw::Corridor`] on the ground (metres) is held within these limits: a
/// `width` tag below the lower one still leaves the 1 m footprint of the norm's smallest area
/// (ISSprOM 520, 522: minimum width 0.25 mm at 1:4000), and an absurd one the upper one.
pub(crate) const CORRIDOR_WIDTH_RANGE_M: (f64, f64) = (1.5, 12.0);

/// The strip along `points` (projected, metres) of the full width `width_m`, ends cut straight so
/// that it stops where the way ends (a passage ends at the street).
fn corridor(points: &[geo_types::Coord<f64>], width_m: f64) -> geo_types::MultiPolygon<f64> {
    use geo::Buffer as _;
    use geo::algorithm::buffer::{BufferStyle, LineCap};
    let style = BufferStyle::new(width_m / 2.0).line_cap(LineCap::Butt);
    geo_types::LineString(points.to_vec()).buffer_with_style(style)
}

/// Segments whose ends are within this distance (ground metres) touch.
const JOIN_TOUCH_M: f64 = 0.1;
/// Segments join when the bend between them is at most about 30 degrees (the cosine).
const JOIN_MIN_COS: f64 = 0.866;

/// Line symbols whose drawing has a side (ticks on the lower side), so their direction matters.
const SIDED_CODES: [&str; 3] = [
    codes::EARTH_BANK,
    codes::IMPASSABLE_CLIFF,
    codes::RETAINED_WALL,
];
/// NAS codes of an edge, whose direction says on which side the object lies: wall edges,
/// retaining wall edges and hedge edges (right and left).
const SIDED_EDGES: [(&str, &[&str]); 2] = [
    ("alkis:bauwerksfunktion", &["1701", "1702", "1721", "1722"]),
    ("alkis:bewuchs", &["1101", "1102"]),
];

/// The side of a line feature drawn with `code`: `None` when its direction says nothing (it may
/// be reversed), else its NAS edge code (`""` without one). Lines with a side join only lines
/// with the same side, and only the same way round.
fn line_side(tags: &Tags, code: &str) -> Option<String> {
    let edge = SIDED_EDGES.iter().find_map(|(key, codes)| {
        value(tags, key)
            .filter(|v| codes.contains(v))
            .map(str::to_string)
    });
    edge.or_else(|| SIDED_CODES.contains(&code).then(String::new))
}

/// Chains the line features that the rules draw as lines with the same symbol and touch end to
/// end (within [`JOIN_TOUCH_M`], bend up to about 30 degrees) into one line each. A line with a
/// side ([`line_side`]) is never turned round and joins only lines with the same side, so a
/// later tick side stays right. The chain keeps the tags of its first segment and names the
/// other segments in `freemapper:also` (`<source>/<source_id>`). A chain of dated segments (the
/// survey) is as old as its oldest segment, and guessed when one of them is. Other features,
/// and lines that no rule draws as lines, are passed on unchanged.
fn join_touching_lines(
    features: &[OsmFeature],
    rules: &Rules,
    target: Target,
    kind: MapKind,
    symbol_set: &SymbolSet,
    georef: &Georeferencing,
    source: &str,
) -> Vec<OsmFeature> {
    let projected = |p: &LatLon| {
        let q = georef.crs().forward(*p);
        (q.easting, q.northing)
    };
    // The symbol and the side of each segment that is a plain open line.
    let (symbols, sides): (Vec<Option<u32>>, Vec<Option<String>>) = features
        .iter()
        .map(|f| {
            let OsmGeometry::Line(points) = &f.geometry else {
                return (None, None);
            };
            if points.len() < 2 || points.first() == points.last() {
                return (None, None);
            }
            let Some(found) = rules
                .symbol_for_sport(&f.tags, &f.geometry, kind, symbol_sport(symbol_set))
                .filter(|m| m.target == target && matches!(m.draw, Draw::Line))
            else {
                return (None, None);
            };
            (
                symbol_set.id_for_code(&found.code),
                line_side(&f.tags, &found.code),
            )
        })
        .unzip();
    let cell = |(x, y): (f64, f64)| {
        (
            (x / JOIN_TOUCH_M).floor() as i64,
            (y / JOIN_TOUCH_M).floor() as i64,
        )
    };
    // The ends of the segments by symbol and cell: (segment, is the last point).
    let mut ends: HashMap<(u32, i64, i64), Vec<(usize, bool)>> = HashMap::new();
    for (i, f) in features.iter().enumerate() {
        let (Some(symbol), OsmGeometry::Line(points)) = (symbols[i], &f.geometry) else {
            continue;
        };
        for (at_end, p) in [(false, points[0]), (true, points[points.len() - 1])] {
            let (cx, cy) = cell(projected(&p));
            ends.entry((symbol, cx, cy)).or_default().push((i, at_end));
        }
    }
    // The unused segment that continues `chain` (whose first segment is `first`) at its last
    // point, as (index, reversed). A chain that is `turned` grows at its start: there a segment
    // with a side must end where the chain starts.
    let next = |chain: &[LatLon], used: &[bool], symbol: u32, first: usize, turned: bool| {
        let last = projected(chain.last()?);
        let before = projected(&chain[chain.len() - 2]);
        let heading = (last.0 - before.0, last.1 - before.1);
        let (cx, cy) = cell(last);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &(j, at_end) in ends.get(&(symbol, cx + dx, cy + dy)).into_iter().flatten() {
                    let OsmGeometry::Line(points) = &features[j].geometry else {
                        continue;
                    };
                    let (touching, second) = if at_end {
                        (points[points.len() - 1], points[points.len() - 2])
                    } else {
                        (points[0], points[1])
                    };
                    let (t, s) = (projected(&touching), projected(&second));
                    if used[j] || (t.0 - last.0).hypot(t.1 - last.1) > JOIN_TOUCH_M {
                        continue;
                    }
                    if sides[j] != sides[first] || (sides[j].is_some() && at_end != turned) {
                        continue;
                    }
                    let out = (s.0 - t.0, s.1 - t.1);
                    let norm = heading.0.hypot(heading.1) * out.0.hypot(out.1);
                    if norm > 0.0 && (heading.0 * out.0 + heading.1 * out.1) / norm >= JOIN_MIN_COS
                    {
                        return Some((j, at_end));
                    }
                }
            }
        }
        None::<(usize, bool)>
    };
    let mut used = vec![false; features.len()];
    let mut out = Vec::with_capacity(features.len());
    for (i, f) in features.iter().enumerate() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let (Some(symbol), OsmGeometry::Line(points)) = (symbols[i], &f.geometry) else {
            out.push(f.clone());
            continue;
        };
        let mut chain = points.clone();
        let mut members = vec![i];
        // Grow at the end, turn the chain round, grow at the other end.
        for turned in [false, true] {
            while let Some((j, reversed)) = next(&chain, &used, symbol, i, turned) {
                used[j] = true;
                members.push(j);
                let OsmGeometry::Line(more) = &features[j].geometry else {
                    unreachable!("indexed as a line");
                };
                let more: Vec<LatLon> = if reversed {
                    more.iter().rev().copied().collect()
                } else {
                    more.clone()
                };
                chain.extend(more.into_iter().skip(1));
            }
            chain.reverse();
        }
        out.push(OsmFeature {
            id: f.id.clone(),
            tags: chain_tags(features, &members, source),
            geometry: OsmGeometry::Line(chain),
        });
    }
    out
}

/// The tags of a chain of `members` (indices into `features`, the first one first): those of
/// the first segment, the others named in `freemapper:also`, the oldest `freemapper:currency` of
/// the segments and `freemapper:currency_guessed=yes` when one of them is guessed.
fn chain_tags(features: &[OsmFeature], members: &[usize], source: &str) -> Tags {
    let first = &features[members[0]];
    let mut tags = first.tags.clone();
    if members.len() == 1 {
        return tags;
    }
    for &j in &members[1..] {
        let other = &features[j];
        let id = value(&other.tags, tags::SOURCE_ID_KEY).unwrap_or(&other.id);
        crate::build::dedup::add_also(&mut tags, &format!("{source}/{id}"));
    }
    let segments = || members.iter().map(|&j| &features[j].tags);
    let oldest = segments()
        .filter_map(|t| value(t, tags::CURRENCY_KEY)?.parse::<NaiveDate>().ok())
        .min();
    if let Some(oldest) = oldest {
        tags.retain(|(k, _)| k != tags::CURRENCY_KEY);
        tags.push((tags::CURRENCY_KEY.to_string(), oldest.to_string()));
    }
    let guessed = segments().any(|t| value(t, tags::CURRENCY_GUESSED_KEY) == Some("yes"));
    if guessed && value(&tags, tags::CURRENCY_GUESSED_KEY).is_none() {
        tags.push((tags::CURRENCY_GUESSED_KEY.to_string(), "yes".to_string()));
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crs::LatLon;
    use crate::omap::coord::{FLAG_CLOSE, FLAG_HOLE};

    fn tags(pairs: &[(&str, &str)]) -> Tags {
        let mut tags: Tags = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        tags.sort();
        tags
    }

    const SCHOOL: LatLon = LatLon {
        lat: 52.54024,
        lon: 13.84434,
    };

    fn at(dlat: f64, dlon: f64) -> LatLon {
        LatLon {
            lat: SCHOOL.lat + dlat,
            lon: SCHOOL.lon + dlon,
        }
    }

    fn point(id: &str, t: &[(&str, &str)]) -> OsmFeature {
        OsmFeature {
            id: id.to_string(),
            tags: tags(t),
            geometry: OsmGeometry::Point(SCHOOL),
        }
    }

    fn line(id: &str, t: &[(&str, &str)], points: Vec<LatLon>) -> OsmFeature {
        OsmFeature {
            id: id.to_string(),
            tags: tags(t),
            geometry: OsmGeometry::Line(points),
        }
    }

    fn square() -> Vec<LatLon> {
        let d = 0.0002;
        vec![at(0.0, 0.0), at(0.0, d), at(d, d), at(d, 0.0), at(0.0, 0.0)]
    }

    struct Fixture {
        georef: Georeferencing,
        area: geo_types::Polygon<f64>,
    }

    fn fixture() -> Fixture {
        let date = "2026-11-07".parse().unwrap();
        let georef = Georeferencing::new(SCHOOL, 1000, date).unwrap();
        let (e, n) = (georef.ref_projected.easting, georef.ref_projected.northing);
        let ring = vec![
            (e - 60.0, n - 60.0),
            (e + 60.0, n - 60.0),
            (e + 60.0, n + 60.0),
            (e - 60.0, n + 60.0),
            (e - 60.0, n - 60.0),
        ];
        Fixture {
            georef,
            area: geo_types::Polygon::new(ring.into(), vec![]),
        }
    }

    fn objects(features: &[OsmFeature], kind: MapKind) -> (Vec<MapObject>, SymbolSet) {
        objects_of(features, kind, Target::Candidates)
    }

    fn objects_of(
        features: &[OsmFeature],
        kind: MapKind,
        target: Target,
    ) -> (Vec<MapObject>, SymbolSet) {
        let f = fixture();
        let set = kind.symbol_set(kind.default_scale());
        let currency = "2026-11-06".parse().unwrap();
        let objects = osm_objects(
            features,
            &Rules::embedded(),
            target,
            kind,
            &f.area,
            20.0,
            &f.georef,
            &set,
            "osm",
            currency,
        )
        .unwrap();
        (objects, set)
    }

    /// A one-way MTBO track on the map gets chevrons; the same way left for survey gets none.
    #[test]
    fn a_one_way_mtbo_track_gets_chevrons() {
        let f = fixture();
        let set = SymbolSet::ismtbom_2022(15000, 1.0);
        let run = |t: &[(&str, &str)]| {
            osm_objects(
                &[line("way/5", t, vec![at(0.0, -0.0006), at(0.0, 0.0006)])],
                &Rules::embedded(),
                Target::Map,
                MapKind::Forest,
                &f.area,
                20.0,
                &f.georef,
                &set,
                "osm",
                "2026-11-06".parse().unwrap(),
            )
            .unwrap()
        };
        let chevron = set.id_for_code("841").unwrap();
        let count =
            |objects: &[MapObject]| objects.iter().filter(|o| o.symbol_id == chevron).count();
        let ridden = run(&[
            ("highway", "track"),
            ("surface", "gravel"),
            ("width", "3"),
            ("oneway", "yes"),
        ]);
        assert!(count(&ridden) >= 1, "{ridden:?}");
        let both_ways = run(&[("highway", "track"), ("surface", "gravel"), ("width", "3")]);
        assert_eq!(count(&both_ways), 0);
    }

    /// A forest stairway (ISOM 532) runs uphill as the sprint one does.
    #[test]
    fn forest_stairs_tagged_down_are_turned_round() {
        let stairs = line(
            "way/9",
            &[("highway", "steps"), ("incline", "down")],
            vec![at(0.0, 0.0), at(0.0002, 0.0002)],
        );
        let (sprint, _) = objects_of(
            std::slice::from_ref(&stairs),
            MapKind::Sprint,
            Target::Candidates,
        );
        let (forest, _) = objects_of(&[stairs], MapKind::Forest, Target::Map);
        assert_eq!(sprint.len(), 1);
        assert_eq!(forest.len(), 1);
        assert_eq!(forest[0].coords, sprint[0].coords);
    }

    #[test]
    fn short_cadastre_segments_of_one_wall_are_joined() {
        // Three 2 m wall segments end to end at 1:4000, where 1 mm on paper is 4 m: each alone is
        // too short, the 6 m wall is not. A segment beside them that does not touch, a bend of
        // 90 degrees and a segment of another symbol stay apart.
        let date = "2026-11-07".parse().unwrap();
        let georef = Georeferencing::new(SCHOOL, 4000, date).unwrap();
        let (e, n) = (georef.ref_projected.easting, georef.ref_projected.northing);
        let area = geo_types::Polygon::new(
            vec![
                (e - 60.0, n - 60.0),
                (e + 60.0, n - 60.0),
                (e + 60.0, n + 60.0),
                (e - 60.0, n + 60.0),
                (e - 60.0, n - 60.0),
            ]
            .into(),
            vec![],
        );
        let step = 2.0 * 1.475e-5; // 2 m of longitude
        let segment = |id: &str, name: &str, from: f64, to: f64, dlat: f64| {
            line(
                id,
                &[("berlin:layer", "bauwerke-linien"), ("berlin:bezbwf", name)],
                vec![at(dlat, from * step), at(dlat, to * step)],
            )
        };
        let features = [
            // Out of order and one reversed: the chain does not depend on the file order.
            segment("b", "Mauer", 1.0, 2.0, 0.0),
            segment("a", "Mauer", 0.0, 1.0, 0.0),
            segment("c", "Mauer", 3.0, 2.0, 0.0),
            // Far away, 2 m long: dropped.
            segment("lone", "Mauer", 0.0, 1.0, 0.0002),
            // Touches the end of the wall at a right angle: not the same wall, 2 m, dropped.
            line(
                "bend",
                &[
                    ("berlin:layer", "bauwerke-linien"),
                    ("berlin:bezbwf", "Mauer"),
                ],
                vec![at(0.0, 3.0 * step), at(1.8e-5, 3.0 * step)],
            ),
        ];
        let set = MapKind::Sprint.symbol_set(4000);
        let found = osm_objects(
            &features,
            &Rules::berlin(),
            Target::Candidates,
            MapKind::Sprint,
            &area,
            20.0,
            &georef,
            &set,
            "geoportal-berlin/bauwerke-linien",
            "2026-11-06".parse().unwrap(),
        )
        .unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].coords.len(), 4);
    }

    #[test]
    fn joined_survey_line_names_all_segments_and_the_oldest_date() {
        // A survey wall of three 2 m pieces surveyed on different days, one with a guessed date.
        let date = "2026-11-07".parse().unwrap();
        let georef = Georeferencing::new(SCHOOL, 4000, date).unwrap();
        let (e, n) = (georef.ref_projected.easting, georef.ref_projected.northing);
        let area = geo_types::Polygon::new(
            vec![
                (e - 60.0, n - 60.0),
                (e + 60.0, n - 60.0),
                (e + 60.0, n + 60.0),
                (e - 60.0, n + 60.0),
                (e - 60.0, n - 60.0),
            ]
            .into(),
            vec![],
        );
        let step = 2.0 * 1.475e-5; // 2 m of longitude
        let piece = |id: &str, currency: &str, guessed: bool, from: f64, to: f64| {
            let mut t = vec![
                ("berlin:layer", "bh_mauer"),
                ("freemapper:source_id", id),
                ("freemapper:currency", currency),
            ];
            if guessed {
                t.push(("freemapper:currency_guessed", "yes"));
            }
            line(id, &t, vec![at(0.0, from * step), at(0.0, to * step)])
        };
        let features = [
            piece("Li_20150413_1", "2015-04-13", false, 0.0, 1.0),
            piece("Li_20141006_2", "2014-10-06", false, 1.0, 2.0),
            piece("Li_x_3", "2014-01-01", true, 2.0, 3.0),
        ];
        let set = MapKind::Sprint.symbol_set(4000);
        let joined = |features: &[OsmFeature]| {
            osm_objects(
                features,
                &Rules::berlin(),
                Target::Candidates,
                MapKind::Sprint,
                &area,
                20.0,
                &georef,
                &set,
                "geoportal-berlin/sb-mauer",
                "2026-11-06".parse().unwrap(),
            )
            .unwrap()
        };
        let found = joined(&features);
        assert_eq!(found.len(), 1, "{found:?}");
        let tag = |key: &str| value(&found[0].tags, key).map(str::to_string);
        assert_eq!(
            tag("freemapper:source_id").as_deref(),
            Some("Li_20150413_1")
        );
        let also = tag("freemapper:also").expect("the other segments are named");
        let mut also: Vec<&str> = also.split("; ").collect();
        also.sort();
        assert_eq!(
            also,
            [
                "geoportal-berlin/sb-mauer/Li_20141006_2",
                "geoportal-berlin/sb-mauer/Li_x_3"
            ]
        );
        // The oldest date stands for the line; one guessed piece marks it as guessed.
        assert_eq!(tag("freemapper:currency").as_deref(), Some("2014-01-01"));
        assert_eq!(tag("freemapper:currency_guessed").as_deref(), Some("yes"));
        // Only real dates: the oldest, no flag.
        let features = [
            piece("Li_20150413_1", "2015-04-13", false, 0.0, 1.0),
            piece("Li_20141006_2", "2014-10-06", false, 1.0, 2.0),
            piece("Li_20150502_3", "2015-05-02", false, 2.0, 3.0),
        ];
        let found = joined(&features);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            value(&found[0].tags, "freemapper:currency"),
            Some("2014-10-06")
        );
        assert_eq!(value(&found[0].tags, "freemapper:currency_guessed"), None);
    }

    /// A forest map draws the sprint rules through the aliases of the ISOM set: every sprint code
    /// has an ISOM symbol or is left out on purpose.
    #[test]
    fn every_code_freemapper_draws_has_an_isom_answer() {
        let isom = MapKind::Forest.symbol_set(15000);
        for rule in Rules::embedded()
            .rules
            .iter()
            .chain(&Rules::berlin().rules)
            .chain(&Rules::states().rules)
        {
            if let Some(code) = &rule.sprint {
                assert!(
                    isom.id_for_code(code).is_some() || isom.leaves_out(code),
                    "{code} has no ISOM answer"
                );
            }
        }
    }

    #[test]
    fn embedded_rule_codes_exist_in_the_symbol_sets() {
        for rule in Rules::embedded()
            .rules
            .iter()
            .chain(&Rules::berlin().rules)
            .chain(&Rules::states().rules)
            .chain(&Rules::bdot().rules)
        {
            for (code, kind) in [
                (&rule.schoolyard, MapKind::Schoolyard),
                (&rule.sprint, MapKind::Sprint),
                (&rule.forest, MapKind::Forest),
            ] {
                if let Some(code) = code.as_ref().filter(|code| *code != SKIP) {
                    assert!(
                        kind.symbol_set(kind.default_scale())
                            .id_for_code(code)
                            .is_some(),
                        "{code} in {kind:?}"
                    );
                }
            }
        }
    }

    /// The BDOT10k roads and paths of a forest map (ADR 0187): the class and the surface give
    /// the ISOM class, as the OSM rules do for a road, a track and a path.
    #[test]
    fn bdot_roads_and_paths_follow_the_isom_classes() {
        let rules = Rules::bdot();
        let code = |layer: &str, pairs: &[(&str, &str)], kind: MapKind| {
            let mut all = vec![("bdot:layer", layer)];
            all.extend_from_slice(pairs);
            rules
                .symbol_for(&tags(&all), &way(), kind)
                .map(|m| (m.code, m.target))
        };
        let road = |pairs: &[(&str, &str)]| code("bdot-drogi", pairs, MapKind::Forest);
        let some = |c: &str| Some((c.to_string(), Target::Candidates));
        for class in [
            "autostrada",
            "droga główna ruchu przyśpieszonego",
            "droga główna",
            "droga zbiorcza",
        ] {
            let tags = [
                ("bdot:klasaDrogi", class),
                ("bdot:materialNawierzchni", "masa bitumiczna"),
            ];
            assert_eq!(road(&tags), some("502"), "{class}");
        }
        let local = |material: &'static str, width: Option<&'static str>| {
            let mut t = vec![
                ("bdot:klasaDrogi", "droga lokalna"),
                ("bdot:materialNawierzchni", material),
            ];
            t.extend(width.map(|w| ("bdot:szerokosc", w)));
            road(&t)
        };
        assert_eq!(local("masa bitumiczna", Some("6")), some("502"));
        assert_eq!(local("masa bitumiczna", Some("4.5")), some("503"));
        assert_eq!(local("kostka prefabrykowana", None), some("503"));
        assert_eq!(local("żwir", None), some("504"));
        assert_eq!(local("grunt naturalny", None), some("504"));
        let internal = |material: &'static str| {
            road(&[
                ("bdot:klasaDrogi", "droga wewnętrzna"),
                ("bdot:materialNawierzchni", material),
            ])
        };
        assert_eq!(internal("grunt naturalny"), some("505"));
        assert_eq!(internal("tłuczeń"), some("504"));
        assert_eq!(internal("płyty betonowe"), some("503"));
        // A material the rules do not name draws nothing.
        assert_eq!(internal("drewno"), None);
        let way = |kind: &str| code("bdot-sciezki", &[("bdot:rodzaj", kind)], MapKind::Forest);
        assert_eq!(way("ścieżka"), some("506"));
        assert_eq!(way("droga dla rowerów"), some("505"));
        assert_eq!(way("aleja lub pasaż"), some("505"));
        // Only a forest map takes the layers.
        let tags = [("bdot:klasaDrogi", "droga lokalna")];
        assert_eq!(code("bdot-drogi", &tags, MapKind::Sprint), None);
        assert_eq!(code("bdot-drogi", &tags, MapKind::Schoolyard), None);
    }

    #[test]
    fn bare_star_in_a_value_list_is_rejected() {
        for list in ["a|*", "*|a", "a||b"] {
            let toml =
                format!("[[rule]]\nwhen = [\"k={list}\"]\ndraw = \"line\"\nsprint = \"515\"");
            assert!(Rules::from_toml(&toml).is_err(), "{list}");
        }
    }

    #[test]
    fn trailing_star_is_a_prefix() {
        let rules = Rules::from_toml(
            "[[rule]]\nwhen = [\"name=Wall*|Fence\"]\ndraw = \"line\"\nsprint = \"515\"",
        )
        .unwrap();
        for (name, expected) in [
            ("Wall", true),
            ("Wall, left", true),
            ("Fence", true),
            ("Fenced", false),
            ("Hall", false),
        ] {
            assert_eq!(
                rules.wants(&tags(&[("name", name)]), MapKind::Sprint),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn rules_parse_and_first_match_wins() {
        let rules = Rules::from_toml(
            r#"
            [[rule]]
            when = ["amenity=bench"]
            draw = "point"
            schoolyard = "543"
            [[rule]]
            when = ["amenity=*"]
            draw = "point"
            schoolyard = "531"
            "#,
        )
        .unwrap();
        let bench = OsmGeometry::Point(SCHOOL);
        let found = rules.symbol_for(&tags(&[("amenity", "bench")]), &bench, MapKind::Schoolyard);
        assert_eq!(found.map(|m| m.code), Some("543".to_string()));
        let other = rules.symbol_for(
            &tags(&[("amenity", "toilets")]),
            &bench,
            MapKind::Schoolyard,
        );
        assert_eq!(other.map(|m| m.code), Some("531".to_string()));
        assert!(Rules::from_toml("[[rule]]\nwhen = [\"amenity\"]\ndraw = \"point\"").is_err());
        assert!(Rules::embedded().wants(&tags(&[("barrier", "fence")]), MapKind::Schoolyard));
        assert!(!Rules::embedded().wants(&tags(&[("building", "yes")]), MapKind::Sprint));
    }

    fn way() -> OsmGeometry {
        OsmGeometry::Line(vec![at(0.0, 0.0), at(0.0005, 0.0005)])
    }

    #[test]
    fn an_uncertain_mtbo_way_keeps_the_tags_needed_for_review() {
        let tags = tags(&[
            ("highway", "track"),
            ("surface", "gravel"),
            ("width", "2"),
            ("access:conditional", "no @ (wet)"),
            ("bicycle:forward", "yes"),
            ("mtb:scale:uphill", "2"),
            ("oneway:bicycle", "no"),
            ("name", "Forest Track"),
        ]);
        let found = Rules::embedded()
            .with_sport(Sport::Mtbo)
            .symbol_for(&tags, &way(), MapKind::Forest)
            .unwrap();

        assert_eq!(found.target, Target::Candidates);
        assert_eq!(
            found.matched,
            "access:conditional=no @ (wet); bicycle:forward=yes; highway=track; mtb:scale:uphill=2; oneway:bicycle=no; surface=gravel; width=2"
        );
    }

    /// Code and layer of the forest symbol for a way, or a closed way, with these tags.
    fn forest_symbol(t: &[(&str, &str)], closed: bool) -> Option<(String, Target)> {
        let geometry = if closed {
            OsmGeometry::Line(vec![
                at(0.0, 0.0),
                at(0.0005, 0.0),
                at(0.0005, 0.0005),
                at(0.0, 0.0),
            ])
        } else {
            way()
        };
        Rules::embedded()
            .symbol_for(&tags(t), &geometry, MapKind::Forest)
            .map(|m| (m.code, m.target))
    }

    #[test]
    fn forest_paths_follow_the_isom_classes() {
        let path = |t: &[(&str, &str)]| forest_symbol(t, false);
        let map = |code: &str| Some((code.to_string(), Target::Map));
        assert_eq!(path(&[("highway", "tertiary")]), map("502"));
        assert_eq!(path(&[("highway", "primary_link")]), map("502"));
        assert_eq!(
            path(&[("highway", "residential"), ("width", "6")]),
            map("502")
        );
        assert_eq!(path(&[("highway", "residential")]), map("503"));
        assert_eq!(
            path(&[("highway", "service"), ("surface", "asphalt")]),
            map("503")
        );
        assert_eq!(
            path(&[("highway", "service"), ("surface", "gravel")]),
            map("504")
        );
        assert_eq!(
            path(&[("highway", "track"), ("tracktype", "grade1")]),
            map("504")
        );
        assert_eq!(
            path(&[("highway", "track"), ("tracktype", "grade2")]),
            map("504")
        );
        assert_eq!(path(&[("highway", "track"), ("width", "3.5")]), map("504"));
        assert_eq!(
            path(&[("highway", "track"), ("tracktype", "grade4")]),
            map("505")
        );
        assert_eq!(path(&[("highway", "track")]), map("505"));
        assert_eq!(path(&[("highway", "path"), ("width", "2")]), map("505"));
        assert_eq!(
            path(&[("highway", "footway"), ("surface", "compacted")]),
            map("505")
        );
        assert_eq!(path(&[("highway", "cycleway")]), map("505"));
        assert_eq!(path(&[("highway", "path")]), map("506"));
        assert_eq!(
            path(&[("highway", "bridleway"), ("surface", "ground")]),
            map("506")
        );
        assert_eq!(
            path(&[("highway", "path"), ("trail_visibility", "bad")]),
            map("507")
        );
        assert_eq!(
            path(&[("highway", "path"), ("informal", "yes")]),
            map("507")
        );
        // ISOM 2017-2 has a stairway (532), as ISSprOM.
        assert_eq!(path(&[("highway", "steps")]), map("532"));
        // A private way stays a path on a forest map (spec 2026-11-13), not a 520 strip.
        assert_eq!(
            path(&[("highway", "path"), ("access", "private")]),
            map("506")
        );
        assert_eq!(path(&[("highway", "track"), ("access", "no")]), map("505"));
        // What ISOM does not draw at 1:15000.
        assert_eq!(
            path(&[("highway", "footway"), ("footway", "sidewalk")]),
            None
        );
        assert_eq!(
            path(&[("highway", "footway"), ("footway", "crossing")]),
            None
        );
        assert_eq!(
            path(&[("highway", "cycleway"), ("cycleway", "sidewalk")]),
            None
        );
        assert_eq!(
            path(&[("highway", "service"), ("service", "driveway")]),
            None
        );
        assert_eq!(
            path(&[("highway", "service"), ("service", "parking_aisle")]),
            None
        );
        // An area tag is no line.
        assert_eq!(path(&[("natural", "scrub")]), None);
        let tree = |t: &[(&str, &str)]| {
            Rules::embedded()
                .symbol_for(&tags(t), &OsmGeometry::Point(at(0.0, 0.0)), MapKind::Forest)
                .map(|m| m.code)
        };
        assert_eq!(tree(&[("natural", "tree")]), None);
        // Street furniture and lamps are left out (spec 2026-11-13); a mast stays a tower.
        for furniture in [
            ("amenity", "bench"),
            ("barrier", "bollard"),
            ("amenity", "waste_basket"),
            ("amenity", "bicycle_parking"),
            ("highway", "street_lamp"),
        ] {
            assert_eq!(tree(&[furniture]), None, "{furniture:?}");
        }
        assert_eq!(
            tree(&[("man_made", "mast"), ("height", "25")]),
            Some("524".into())
        );
        assert_eq!(
            tree(&[("natural", "tree"), ("denotation", "natural_monument")]),
            Some("417".into())
        );
    }

    #[test]
    fn forest_rules_from_the_mapper_osm_tables() {
        let area = |t: &[(&str, &str)]| forest_symbol(t, true);
        let candidate = |code: &str| Some((code.to_string(), Target::Candidates));
        assert_eq!(area(&[("natural", "wetland")]), candidate("308"));
        assert_eq!(
            area(&[("natural", "wetland"), ("intermittent", "yes")]),
            candidate("310")
        );
        assert_eq!(
            area(&[("natural", "wetland"), ("foot", "impassable")]),
            candidate("307.1")
        );
        assert_eq!(area(&[("natural", "bare_rock")]), candidate("214"));
        assert_eq!(area(&[("natural", "scree")]), candidate("210"));
        assert_eq!(area(&[("natural", "dune")]), candidate("213"));
        assert_eq!(
            area(&[("natural", "beach"), ("surface", "sand")]),
            candidate("213")
        );
        assert_eq!(area(&[("natural", "beach")]), None);
        assert_eq!(area(&[("landuse", "orchard")]), candidate("413"));
        assert_eq!(area(&[("landuse", "vineyard")]), candidate("414"));
        assert_eq!(
            forest_symbol(&[("man_made", "cutline")], false),
            candidate("508")
        );
        let node = |t: &[(&str, &str)], kind| {
            Rules::embedded()
                .symbol_for(&tags(t), &OsmGeometry::Point(at(0.0, 0.0)), kind)
                .map(|m| m.code)
        };
        for (tag, forest, sprint) in [
            (("amenity", "hunting_stand"), "525", "525"),
            (("amenity", "feeding_place"), "527", "527"),
            (("amenity", "watering_place"), "313", "313"),
            (("natural", "cave_entrance"), "203.2", "203.1"),
            (("natural", "stone"), "205", "205"),
            (("natural", "bush"), "418", "418"),
        ] {
            assert_eq!(
                node(&[tag], MapKind::Forest),
                Some(forest.into()),
                "{tag:?}"
            );
            assert_eq!(
                node(&[tag], MapKind::Sprint),
                Some(sprint.into()),
                "{tag:?}"
            );
        }
    }

    #[test]
    fn forest_land_cover_is_open_land_heath_and_scrub() {
        let area = |t: &[(&str, &str)]| forest_symbol(t, true);
        let candidate = |code: &str| Some((code.to_string(), Target::Candidates));
        assert_eq!(area(&[("landuse", "meadow")]), candidate("401"));
        assert_eq!(area(&[("natural", "grassland")]), candidate("401"));
        assert_eq!(area(&[("natural", "heath")]), candidate("403"));
        assert_eq!(area(&[("landuse", "clearing")]), candidate("403"));
        assert_eq!(area(&[("natural", "scrub")]), candidate("406"));
        assert_eq!(
            area(&[("natural", "scrub"), ("density", "dense")]),
            candidate("408")
        );
        assert_eq!(
            area(&[("landcover", "scrub"), ("density", "dense")]),
            candidate("408")
        );
        // The forest is the white paper; a park is no open land on a forest map.
        assert_eq!(area(&[("landuse", "forest")]), None);
        assert_eq!(area(&[("natural", "wood")]), None);
        assert_eq!(area(&[("leisure", "park")]), None);
    }

    /// The forest rules come first in the file; sprint and schoolyard skip them.
    #[test]
    fn sprint_and_schoolyard_rules_do_not_change() {
        assert_eq!(
            sprint_way(&[("highway", "track"), ("tracktype", "grade4")]),
            Some(("505.2".into(), Target::Candidates))
        );
        assert_eq!(
            sprint_way(&[("highway", "path"), ("access", "private")]),
            Some(("520".into(), Target::Candidates))
        );
        assert_eq!(sprint_way(&[("highway", "steps")]).unwrap().0, "532.6");
        assert_eq!(
            sprint_way(&[("highway", "footway"), ("footway", "sidewalk")]),
            None
        );
        let rules = Rules::embedded();
        let ring = OsmGeometry::Line(vec![
            at(0.0, 0.0),
            at(0.0005, 0.0),
            at(0.0005, 0.0005),
            at(0.0, 0.0),
        ]);
        for kind in [MapKind::Sprint, MapKind::Schoolyard] {
            assert_eq!(
                rules
                    .symbol_for(&tags(&[("natural", "scrub")]), &ring, kind)
                    .map(|m| m.code),
                (kind == MapKind::Sprint).then(|| "406".to_string())
            );
            assert_eq!(
                rules
                    .symbol_for(&tags(&[("leisure", "park")]), &ring, kind)
                    .map(|m| m.code),
                Some("401".into())
            );
        }
    }

    /// Code and layer of the sprint symbol for a way with these tags.
    fn sprint_way(t: &[(&str, &str)]) -> Option<(String, Target)> {
        Rules::embedded()
            .symbol_for(&tags(t), &way(), MapKind::Sprint)
            .map(|m| (m.code, m.target))
    }

    #[test]
    fn width_below_is_numeric() {
        let rules = Rules::from_toml(
            "[[rule]]\nwhen = [\"highway=path\", \"width<1.5\"]\ndraw = \"line\"\nsprint = \"506\"",
        )
        .unwrap();
        for (width, holds) in [
            ("1.2", true),
            ("1,2 m", true),
            ("1.2m", true),
            ("2", false),
            ("1.5", false),
            ("narrow", false),
        ] {
            let found = rules.symbol_for(
                &tags(&[("highway", "path"), ("width", width)]),
                &way(),
                MapKind::Sprint,
            );
            assert_eq!(found.is_some(), holds, "width={width}");
        }
        let found = rules.symbol_for(&tags(&[("highway", "path")]), &way(), MapKind::Sprint);
        assert!(found.is_none(), "no width tag");
        assert!(
            Rules::from_toml("[[rule]]\nwhen = [\"width<x\"]\ndraw = \"line\"\nsprint = \"506\"")
                .is_err()
        );
    }

    #[test]
    fn unpaved_track_is_a_map_object() {
        let track = sprint_way(&[("highway", "track"), ("surface", "gravel")]);
        assert_eq!(track, Some(("505.2".to_string(), Target::Map)));
        let path = sprint_way(&[("highway", "footway"), ("surface", "dirt")]);
        assert_eq!(path, Some(("505.1".to_string(), Target::Map)));
    }

    #[test]
    fn narrow_or_faint_path_is_506() {
        let narrow = sprint_way(&[("highway", "track"), ("surface", "ground"), ("width", "1")]);
        assert_eq!(narrow, Some(("506".to_string(), Target::Map)));
        let faint = sprint_way(&[
            ("highway", "path"),
            ("surface", "earth"),
            ("trail_visibility", "bad"),
        ]);
        assert_eq!(faint, Some(("506".to_string(), Target::Map)));
    }

    #[test]
    fn sidewalks_and_crossings_are_dropped() {
        let sidewalk = sprint_way(&[
            ("highway", "footway"),
            ("footway", "sidewalk"),
            ("surface", "gravel"),
        ]);
        assert_eq!(sidewalk, None);
        let crossing = sprint_way(&[("highway", "footway"), ("footway", "crossing")]);
        assert_eq!(crossing, None);
    }

    #[test]
    fn paved_ways_are_paved_lines_by_width() {
        // ISSprOM 4.5, 501: asphalt, tiles and concrete are firm surfaces (ADR 0098), like hard
        // gravel (ADR 0079): 501.6 to 501.9 by footprint, as map objects.
        for (extra, code) in [
            (&[("highway", "path"), ("surface", "asphalt")][..], "501.6"),
            (
                &[("highway", "footway"), ("surface", "paving_stones")],
                "501.6",
            ),
            (
                &[("highway", "footway"), ("surface", "sett"), ("width", "2")],
                "501.7",
            ),
            (
                &[("highway", "path"), ("surface", "concrete"), ("width", "3")],
                "501.8",
            ),
            (
                &[("highway", "track"), ("surface", "asphalt"), ("width", "4")],
                "501.9",
            ),
            (&[("highway", "track"), ("surface", "asphalt")], "501.7"),
        ] {
            assert_eq!(
                sprint_way(extra),
                Some((code.to_string(), Target::Map)),
                "{extra:?}"
            );
        }
        // A paved service way is a wider line: 3 m without a width.
        assert_eq!(
            sprint_way(&[("highway", "service"), ("surface", "sett")]),
            Some(("501.8".to_string(), Target::Map))
        );
        assert_eq!(
            sprint_way(&[
                ("highway", "service"),
                ("surface", "asphalt"),
                ("width", "4")
            ]),
            Some(("501.9".to_string(), Target::Map))
        );
        // A street keeps no rule: the traffic areas show it.
        assert_eq!(
            sprint_way(&[("highway", "residential"), ("surface", "asphalt")]),
            None
        );
    }

    #[test]
    fn osm_stairs_are_stairway_candidates_by_width() {
        // ISSprOM 4.5, 532 (ADR 0109): the footprint follows the width, the stair is a candidate.
        for (extra, code) in [
            (&[("highway", "steps")][..], "532.6"),
            (&[("highway", "steps"), ("width", "2")], "532.7"),
            (&[("highway", "steps"), ("width", "3")], "532.8"),
            (&[("highway", "steps"), ("width", "5")], "532.9"),
        ] {
            assert_eq!(
                sprint_way(extra),
                Some((code.to_string(), Target::Candidates)),
                "{extra:?}"
            );
        }
        // Closed, covered, underground and indoor stairs are no stairway.
        for extra in [
            &[("highway", "steps"), ("access", "private")][..],
            &[("highway", "steps"), ("covered", "yes")],
            &[("highway", "steps"), ("tunnel", "yes")],
            &[("highway", "steps"), ("indoor", "yes")],
        ] {
            let found = sprint_way(extra);
            assert!(
                found
                    .as_ref()
                    .is_none_or(|(code, _)| !code.starts_with("532")),
                "{extra:?}: {found:?}"
            );
        }
    }

    #[test]
    fn path_without_surface_is_a_candidate() {
        let path = sprint_way(&[("highway", "path")]);
        assert_eq!(path, Some(("505.1".to_string(), Target::Candidates)));
        assert!(Rules::embedded().wants(&tags(&[("highway", "track")]), MapKind::Sprint));
    }

    #[test]
    fn schoolyard_wants_highways() {
        let track = tags(&[("highway", "track"), ("surface", "gravel")]);
        assert!(Rules::embedded().wants(&track, MapKind::Schoolyard));
        assert!(Rules::embedded().wants(&track, MapKind::Sprint));
    }

    #[test]
    fn indoor_and_area_ways_are_candidates() {
        for extra in [("indoor", "yes"), ("area", "yes")] {
            let found = sprint_way(&[("highway", "footway"), ("surface", "fine_gravel"), extra]);
            assert_eq!(
                found,
                Some(("505.1".to_string(), Target::Candidates)),
                "{extra:?}"
            );
        }
    }

    #[test]
    fn building_passages_and_arcades_are_522_candidates() {
        // ISSprOM 4.5, 522 canopy: "passages, gangways, courts"; ADR 0072. Paved or not, a
        // passage decides routes, so the surface does not matter.
        let passages: [&[(&str, &str)]; 6] = [
            &[("highway", "footway"), ("tunnel", "building_passage")],
            &[
                ("highway", "service"),
                ("tunnel", "building_passage"),
                ("surface", "asphalt"),
            ],
            &[
                ("highway", "footway"),
                ("tunnel", "building_passage"),
                ("surface", "paving_stones"),
            ],
            &[("highway", "footway"), ("covered", "yes")],
            &[("highway", "pedestrian"), ("covered", "arcade")],
            &[
                ("highway", "footway"),
                ("covered", "yes"),
                ("surface", "fine_gravel"),
            ],
        ];
        for tags in passages {
            let found = Rules::embedded().symbol_for(&self::tags(tags), &way(), MapKind::Sprint);
            let found = found.unwrap_or_else(|| panic!("{tags:?}"));
            assert_eq!(found.code, "522", "{tags:?}");
            assert_eq!(found.target, Target::Candidates, "{tags:?}");
            assert!(matches!(found.draw, Draw::Corridor(_)), "{tags:?}");
        }
        // A real tunnel, an indoor way and a ring are no passage.
        for extra in [("tunnel", "yes"), ("indoor", "yes"), ("area", "yes")] {
            let found = sprint_way(&[("highway", "footway"), ("covered", "yes"), extra]);
            assert_ne!(found.map(|f| f.0), Some("522".to_string()), "{extra:?}");
        }
        // A water tunnel under a building is no passage.
        assert_eq!(
            sprint_way(&[("waterway", "stream"), ("tunnel", "building_passage")]),
            None
        );
    }

    #[test]
    fn passage_corridor_has_the_width_of_the_way() {
        let passage = |extra: &[(&str, &str)]| {
            let mut t = vec![("highway", "footway"), ("tunnel", "building_passage")];
            t.extend_from_slice(extra);
            // 6.8 m long, ends cut straight: the area is length times width.
            let way = line("way/9", &t, vec![at(0.0, 0.0), at(0.0, 0.0001)]);
            let (found, set) = objects(&[way], MapKind::Sprint);
            assert_eq!(found.len(), 1);
            assert_eq!(Some(found[0].symbol_id), set.id_for_code("522"));
            let last = found[0].coords.last().unwrap();
            assert_eq!(last.flags, FLAG_HOLE | FLAG_CLOSE);
            let c = &found[0].coords;
            let twice: f64 = (0..c.len())
                .map(|i| {
                    let (a, b) = (&c[i], &c[(i + 1) % c.len()]);
                    f64::from(a.x) * f64::from(b.y) - f64::from(b.x) * f64::from(a.y)
                })
                .sum();
            // Map units are 1/1000 mm; the fixture scale is 1:1000, so 1 m is 1e3 units.
            twice.abs() / 2.0 / 1e6
        };
        let default = passage(&[]);
        assert!((default - 6.8 * 3.0).abs() < 2.0, "{default}");
        let wide = passage(&[("width", "5")]);
        assert!((wide - 6.8 * 5.0).abs() < 2.5, "{wide}");
        // A width below the minimum of a 520/522 stays at the minimum.
        let tiny = passage(&[("width", "0.2")]);
        assert!(tiny > 6.8 * 1.0, "{tiny}");
    }

    fn corridor_520(t: &[(&str, &str)]) -> bool {
        Rules::embedded()
            .symbol_for(&tags(t), &way(), MapKind::Sprint)
            .is_some_and(|m| {
                m.code == "520"
                    && m.target == Target::Candidates
                    && matches!(m.draw, Draw::Corridor(_))
            })
    }

    #[test]
    fn private_and_closed_ways_are_520_not_paths() {
        // ISSprOM 4.5, 520: "An area that shall not be entered such as a private area".
        for t in [
            &[("highway", "footway"), ("access", "private")][..],
            &[("highway", "service"), ("access", "no")],
            &[
                ("highway", "path"),
                ("access", "private"),
                ("surface", "dirt"),
            ],
            &[
                ("highway", "track"),
                ("access", "private"),
                ("surface", "gravel"),
            ],
            &[("highway", "pedestrian"), ("access", "private")],
            &[("highway", "steps"), ("access", "no")],
            &[("highway", "footway"), ("foot", "no")],
            &[
                ("highway", "path"),
                ("foot", "private"),
                ("surface", "ground"),
            ],
            &[("highway", "service"), ("foot", "private")],
        ] {
            assert!(corridor_520(t), "{t:?}");
        }
    }

    #[test]
    fn foot_access_overrides_a_closed_way() {
        for foot in ["yes", "permissive", "designated"] {
            let t = [
                ("highway", "footway"),
                ("access", "private"),
                ("foot", foot),
            ];
            assert!(!corridor_520(&t), "foot={foot}");
        }
        // The unpaved path stays a map object then.
        let found = sprint_way(&[
            ("highway", "path"),
            ("access", "private"),
            ("foot", "yes"),
            ("surface", "dirt"),
        ]);
        assert_eq!(found, Some(("505.1".to_string(), Target::Map)));
    }

    #[test]
    fn other_access_values_and_cycleways_stay_as_they_are() {
        // `destination`, `customers` and `permit` let a visitor in; a cycleway with foot=no is a
        // paved road a runner can cross.
        for t in [
            &[("highway", "service"), ("access", "destination")][..],
            &[("highway", "footway"), ("access", "customers")],
            &[("highway", "cycleway"), ("foot", "no")],
            &[("highway", "service"), ("foot", "no")],
        ] {
            assert!(!corridor_520(t), "{t:?}");
        }
    }

    #[test]
    fn private_areas_are_520() {
        for t in [
            &[("landuse", "residential"), ("access", "private")][..],
            &[("landuse", "garages"), ("access", "no")],
            &[("leisure", "garden"), ("access", "private")],
            &[
                ("leisure", "pitch"),
                ("surface", "tartan"),
                ("access", "private"),
            ],
            &[("amenity", "parking"), ("access", "private")],
            &[("amenity", "school"), ("access", "no")],
        ] {
            assert_eq!(
                sprint_code(t, &ring()).map(|c| c.0),
                Some("520".to_string()),
                "{t:?}"
            );
        }
        // Public ones, permissive ones and water keep their rules.
        assert_eq!(
            sprint_code(&[("leisure", "park"), ("access", "yes")], &ring()).map(|c| c.0),
            Some("401".to_string())
        );
        assert_eq!(
            sprint_code(&[("leisure", "park"), ("access", "permissive")], &ring()).map(|c| c.0),
            Some("401".to_string())
        );
        assert_eq!(
            sprint_code(
                &[("leisure", "swimming_pool"), ("access", "private")],
                &ring()
            )
            .map(|c| c.0),
            Some("301".to_string())
        );
        assert_eq!(
            sprint_code(&[("landuse", "grass"), ("access", "private")], &ring()).map(|c| c.0),
            Some("520".to_string())
        );
    }

    /// #231: only real closures become candidates (ADR 0214). A military area and a prison are
    /// 709 on a sprint map, 520.2 and 520 on a forest map; shut commercial land is 520 on both;
    /// residential, commercial and industrial land alone is nothing.
    #[test]
    fn closed_ground_is_a_candidate_and_open_land_use_is_not() {
        let code = |t: &[(&str, &str)], kind: MapKind| {
            Rules::embedded()
                .symbol_for(&tags(t), &OsmGeometry::Area(vec![]), kind)
                .map(|m| m.code)
        };
        let some = |c: &str| Some(c.to_string());
        for (t, sprint, forest) in [
            (&[("landuse", "military")][..], "709", "520.2"),
            (&[("landuse", "military"), ("access", "no")], "709", "520.2"),
            (&[("amenity", "prison")], "709", "520"),
            (
                &[("landuse", "commercial"), ("access", "private")],
                "520",
                "520",
            ),
            (&[("landuse", "industrial"), ("access", "no")], "520", "520"),
        ] {
            assert_eq!(code(t, MapKind::Sprint), some(sprint), "{t:?}");
            assert_eq!(code(t, MapKind::Forest), some(forest), "{t:?}");
        }
        for t in [
            &[("landuse", "residential")][..],
            &[("landuse", "commercial")],
            &[("landuse", "industrial")],
            &[("landuse", "commercial"), ("access", "yes")],
        ] {
            assert_eq!(code(t, MapKind::Sprint), None, "{t:?}");
            assert_eq!(code(t, MapKind::Forest), None, "{t:?}");
        }
        // A schoolyard map has no use for them.
        assert_eq!(code(&[("landuse", "military")], MapKind::Schoolyard), None);
    }

    #[test]
    fn private_areas_are_not_schoolyard_symbols() {
        let found = Rules::embedded().symbol_for(
            &tags(&[
                ("leisure", "pitch"),
                ("surface", "tartan"),
                ("access", "private"),
            ]),
            &ring(),
            MapKind::Schoolyard,
        );
        assert_eq!(found.map(|m| m.code), Some("501.10".to_string()));
    }

    #[test]
    fn firm_gravel_is_a_paved_line_by_width() {
        // ISSprOM 4.5, 501: a paved area has "a firm surface such as asphalt, hard gravel"; 505 is
        // "without a smooth, hard surface". Compacted and fine gravel are firm: 501.6 to 501.9 by
        // footprint (1.4, 2, 3, 4 m), as a map object (ADR 0079; ADR 0073 made them candidates).
        for (extra, code) in [
            (
                &[("highway", "footway"), ("surface", "compacted")][..],
                "501.6",
            ),
            (&[("highway", "path"), ("surface", "fine_gravel")], "501.6"),
            (
                &[
                    ("highway", "footway"),
                    ("surface", "compacted"),
                    ("width", "2.5"),
                ],
                "501.7",
            ),
            (&[("highway", "track"), ("surface", "compacted")], "501.7"),
            (
                &[
                    ("highway", "footway"),
                    ("surface", "compacted"),
                    ("width", "3"),
                ],
                "501.8",
            ),
            (
                &[
                    ("highway", "bridleway"),
                    ("surface", "fine_gravel"),
                    ("width", "4,5"),
                ],
                "501.9",
            ),
            (
                &[
                    ("highway", "footway"),
                    ("surface", "compacted"),
                    ("width", "1.2"),
                ],
                "501.6",
            ),
        ] {
            assert_eq!(
                sprint_way(extra),
                Some((code.to_string(), Target::Map)),
                "{extra:?}"
            );
        }
        // Loose gravel is unpaved; wide unpaved ways are 505.2.
        assert_eq!(
            sprint_way(&[("highway", "footway"), ("surface", "gravel")]),
            Some(("505.1".to_string(), Target::Map))
        );
        assert_eq!(
            sprint_way(&[("highway", "path"), ("surface", "dirt"), ("width", "3")]),
            Some(("505.2".to_string(), Target::Map))
        );
    }

    #[test]
    fn track_type_decides_a_track_without_surface() {
        // grade1 is paved, grade2 mostly firm, grade3 to grade5 unpaved.
        assert_eq!(
            sprint_way(&[("highway", "track"), ("tracktype", "grade1")]),
            None
        );
        assert_eq!(
            sprint_way(&[("highway", "track"), ("tracktype", "grade2")]),
            Some(("501.7".to_string(), Target::Map))
        );
        for grade in ["grade3", "grade4", "grade5"] {
            assert_eq!(
                sprint_way(&[("highway", "track"), ("tracktype", grade)]),
                Some(("505.2".to_string(), Target::Candidates)),
                "{grade}"
            );
        }
        // A surface tag beats the grade.
        assert_eq!(
            sprint_way(&[
                ("highway", "track"),
                ("tracktype", "grade1"),
                ("surface", "dirt")
            ]),
            Some(("505.2".to_string(), Target::Map))
        );
    }

    #[test]
    fn unknown_unpaved_surface_is_a_candidate() {
        let found = sprint_way(&[("highway", "path"), ("surface", "pebblestone")]);
        assert_eq!(found, Some(("505.1".to_string(), Target::Candidates)));
        let paved = sprint_way(&[("highway", "path"), ("surface", "paving_stones")]);
        assert_eq!(paved, Some(("501.6".to_string(), Target::Map)));
        // A paved surface that has no line symbol (a wooden boardwalk) stays out.
        assert_eq!(
            sprint_way(&[("highway", "path"), ("surface", "wood")]),
            None
        );
    }

    #[test]
    fn unpaved_street_is_a_candidate() {
        let found = sprint_way(&[("highway", "residential"), ("surface", "sand")]);
        assert_eq!(found, Some(("505.2".to_string(), Target::Candidates)));
        assert_eq!(
            sprint_way(&[("highway", "residential"), ("surface", "asphalt")]),
            None
        );
    }

    #[test]
    fn nonsense_widths_do_not_count() {
        for width in ["-1", "0", "-inf", "inf", "NaN"] {
            let found = sprint_way(&[("highway", "path"), ("surface", "dirt"), ("width", width)]);
            assert_eq!(
                found,
                Some(("505.1".to_string(), Target::Map)),
                "width={width}"
            );
        }
    }

    #[test]
    fn comparison_keys_are_rejected() {
        for condition in ["width<=1.5", "width>2", "width>=", "width>=wide"] {
            let toml =
                format!("[[rule]]\nwhen = [\"{condition}\"]\ndraw = \"line\"\nsprint = \"506\"");
            assert!(Rules::from_toml(&toml).is_err(), "{condition}");
        }
        // `key>=number` compares, like `key<number`.
        let toml = "[[rule]]\nwhen = [\"width>=2\"]\ndraw = \"line\"\nsprint = \"506\"";
        let rules = Rules::from_toml(toml).unwrap();
        let line = OsmGeometry::Line(vec![
            LatLon {
                lat: 52.5,
                lon: 13.4,
            },
            LatLon {
                lat: 52.5,
                lon: 13.401,
            },
        ]);
        let width = |w: &str| vec![("width".to_string(), w.to_string())];
        assert!(
            rules
                .symbol_for(&width("2"), &line, MapKind::Sprint)
                .is_some()
        );
        assert!(
            rules
                .symbol_for(&width("1.9"), &line, MapKind::Sprint)
                .is_none()
        );
    }

    #[test]
    fn value_lists_with_greater_equal_stay_string_matches() {
        // `name=a>=b` is the value `a>=b`, not a comparison.
        let toml = "[[rule]]\nwhen = [\"name=a>=b\"]\ndraw = \"line\"\nsprint = \"506\"";
        let rules = Rules::from_toml(toml).unwrap();
        let line = OsmGeometry::Line(vec![
            LatLon {
                lat: 52.5,
                lon: 13.4,
            },
            LatLon {
                lat: 52.5,
                lon: 13.401,
            },
        ]);
        let name = |v: &str| vec![("name".to_string(), v.to_string())];
        assert!(
            rules
                .symbol_for(&name("a>=b"), &line, MapKind::Sprint)
                .is_some()
        );
        assert!(
            rules
                .symbol_for(&name("9"), &line, MapKind::Sprint)
                .is_none()
        );
        // A value list as the key of a comparison is an error.
        let toml = "[[rule]]\nwhen = [\"a|b>=2\"]\ndraw = \"line\"\nsprint = \"506\"";
        assert!(Rules::from_toml(toml).is_err());
    }

    /// ADR 0109: the line of a stairway runs uphill, also where the map edge cuts it.
    #[test]
    fn a_stairway_cut_at_the_map_edge_still_runs_uphill() {
        let first_x = |tags: &[(&str, &str)]| {
            let stairs = line("way/9", tags, vec![at(0.0, 0.0), at(0.0, 0.0074)]);
            let (objects, _) = objects_of(&[stairs], MapKind::Forest, Target::Map);
            assert_eq!(objects.len(), 1);
            let xs: Vec<i32> = objects[0].coords.iter().map(|c| c.x).collect();
            (xs[0], *xs.last().unwrap())
        };
        let (from, to) = first_x(&[("highway", "steps"), ("incline", "up")]);
        assert!(from < to, "up: along the way, {from} {to}");
        let down = first_x(&[("highway", "steps"), ("incline", "down")]);
        assert_eq!(down, (to, from));
    }

    /// The map edge cuts a fence round a large yard; where OSM starts the ring is no cut.
    #[test]
    fn a_ring_cut_at_the_map_edge_is_not_cut_at_its_first_point() {
        let ring = |start: usize| {
            let corners = [
                at(-0.0002, 0.0002),
                at(-0.0002, 0.0074),
                at(0.0002, 0.0074),
                at(0.0002, 0.0002),
            ];
            let points = (0..=4).map(|i| corners[(start + i) % 4]).collect();
            let fence = line("way/8", &[("barrier", "fence")], points);
            let (objects, _) = objects_of(&[fence], MapKind::Sprint, Target::Candidates);
            objects.iter().map(|o| o.coords.len()).collect::<Vec<_>>()
        };
        assert_eq!(ring(1), [4], "starts outside");
        assert_eq!(ring(0), [4], "starts inside");
        assert_eq!(ring(3), [4], "starts inside, at the other corner");
    }

    #[test]
    fn lines_are_clipped_to_the_map_area_and_buffer() {
        let f = fixture();
        // From the centre 500 m east: clipped at 60 m (area) + 20 m (buffer).
        let track = line(
            "way/9",
            &[("highway", "track"), ("surface", "gravel")],
            vec![SCHOOL, at(0.0, 0.0074)],
        );
        let set = MapKind::Sprint.symbol_set(4000);
        let currency = "2026-11-06".parse().unwrap();
        let objects = osm_objects(
            &[track],
            &Rules::embedded(),
            Target::Map,
            MapKind::Sprint,
            &f.area,
            20.0,
            &f.georef,
            &set,
            "osm",
            currency,
        )
        .unwrap();
        assert_eq!(objects.len(), 1);
        let (e, n) = (
            f.georef.ref_projected.easting,
            f.georef.ref_projected.northing,
        );
        for c in &objects[0].coords {
            let p = f.georef.map_to_projected(*c);
            assert!(
                (p.easting - e).abs() <= 80.1 && (p.northing - n).abs() <= 80.1,
                "{p:?}"
            );
        }
        let last = f
            .georef
            .map_to_projected(*objects[0].coords.last().unwrap());
        assert!((last.easting - e - 80.0).abs() < 0.5, "{last:?}");
    }

    #[test]
    fn schoolyard_ways_follow_the_sprint_rules() {
        // A way with a known surface is a map object, one without a surface a candidate (#334).
        let schoolyard_way = |t: &[(&str, &str)]| {
            Rules::embedded()
                .symbol_for(&tags(t), &way(), MapKind::Schoolyard)
                .map(|m| (m.code, m.target))
        };
        for (t, expected) in [
            (
                vec![("highway", "track"), ("surface", "gravel")],
                Some(("505.2".to_string(), Target::Map)),
            ),
            (
                vec![("highway", "footway"), ("surface", "asphalt")],
                Some(("501.6".to_string(), Target::Map)),
            ),
            (
                vec![("highway", "path"), ("surface", "grass")],
                Some(("505.1".to_string(), Target::Map)),
            ),
            (
                vec![("highway", "path")],
                Some(("505.1".to_string(), Target::Candidates)),
            ),
        ] {
            assert_eq!(schoolyard_way(&t), expected, "{t:?}");
            if let Some((code, _)) = &expected {
                // The same way on a sprint map has the same target.
                let sprint = sprint_way(&t).unwrap();
                assert_eq!(sprint.1, expected.as_ref().unwrap().1, "{t:?} {code}");
            }
        }
    }

    #[test]
    fn schoolyard_footprint_widths_are_scaled() {
        // 1:1000 at 125 % draws a footprint 0.3125 times as wide as 1:4000: the limits scale.
        let found = |width: &str| {
            Rules::embedded()
                .symbol_for(
                    &tags(&[
                        ("highway", "footway"),
                        ("surface", "asphalt"),
                        ("width", width),
                    ]),
                    &way(),
                    MapKind::Schoolyard,
                )
                .map(|m| m.code)
        };
        for (width, code) in [
            ("0.5", "501.6"),
            ("0.7", "501.7"),
            ("1", "501.8"),
            ("1.3", "501.9"),
            ("3", "501.9"),
        ] {
            assert_eq!(found(width).as_deref(), Some(code), "{width} m");
        }
        let steps = |width: &str| {
            Rules::embedded()
                .symbol_for(
                    &tags(&[("highway", "steps"), ("width", width)]),
                    &way(),
                    MapKind::Schoolyard,
                )
                .map(|m| m.code)
        };
        for (width, code) in [("0.5", "532.6"), ("0.9", "532.8"), ("1.2", "532.9")] {
            assert_eq!(steps(width).as_deref(), Some(code), "{width} m");
        }
    }

    #[test]
    fn value_alternatives_and_wildcard() {
        let rules = Rules::embedded();
        let ring = OsmGeometry::Line(square());
        let asphalt = tags(&[("leisure", "track"), ("surface", "asphalt")]);
        let found = rules
            .symbol_for(&asphalt, &ring, MapKind::Schoolyard)
            .unwrap();
        assert_eq!((found.code.as_str(), found.draw), ("501.10", Draw::Area));
        let sand = tags(&[("leisure", "pitch"), ("surface", "sand")]);
        assert_eq!(rules.symbol_for(&sand, &ring, MapKind::Schoolyard), None);
        let slide = OsmGeometry::Point(SCHOOL);
        let found = rules
            .symbol_for(
                &tags(&[("playground", "slide")]),
                &slide,
                MapKind::Schoolyard,
            )
            .unwrap();
        assert_eq!(found.draw, Draw::ShortLine(1.8));
    }

    #[test]
    fn school_only_rules_skip_sprint() {
        let hydrant = point("node/1", &[("emergency", "fire_hydrant")]);
        assert!(
            objects(std::slice::from_ref(&hydrant), MapKind::Sprint)
                .0
                .is_empty()
        );
        assert_eq!(objects(&[hydrant], MapKind::Schoolyard).0.len(), 1);
    }

    #[test]
    fn hydrant_becomes_321_point() {
        let (objects, set) = objects(
            &[point("node/9669755236", &[("emergency", "fire_hydrant")])],
            MapKind::Schoolyard,
        );
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("321"));
        assert!(objects[0].is_point());
        assert_eq!(objects[0].coords.len(), 1);
    }

    #[test]
    fn bench_node_becomes_short_line() {
        let (objects, set) = objects(
            &[point("node/1", &[("amenity", "bench")])],
            MapKind::Schoolyard,
        );
        let bench = &objects[0];
        assert_eq!(Some(bench.symbol_id), set.id_for_code("543"));
        assert_eq!(bench.kind, MapObjectKind::Path);
        assert_eq!(bench.coords.len(), 2);
        assert_eq!(
            bench.coords[1].x - bench.coords[0].x,
            1500,
            "1.5 mm on paper"
        );
        assert_eq!(bench.coords[0].y, bench.coords[1].y);
    }

    #[test]
    fn control_sites_are_531_points_with_their_kind() {
        // ISSprOM 4.5, 531: "a man-made feature which is significant or prominent. The
        // definition of the symbol must be given on the map." ADR 0074.
        for (tag, kind) in [
            (("barrier", "bollard"), "bollard"),
            (("highway", "street_lamp"), "street_lamp"),
            (("amenity", "waste_basket"), "waste_basket"),
            (("amenity", "bicycle_parking"), "bicycle_parking"),
            (("amenity", "bench"), "bench"),
        ] {
            let (found, set) = objects(&[point("node/1", &[tag])], MapKind::Sprint);
            assert_eq!(found.len(), 1, "{tag:?}");
            assert_eq!(Some(found[0].symbol_id), set.id_for_code("531"), "{tag:?}");
            assert!(found[0].is_point());
            assert_eq!(value(&found[0].tags, "freemapper:control"), Some(kind));
        }
    }

    #[test]
    fn control_sites_are_candidates_only_and_not_for_the_schoolyard() {
        let rules = Rules::embedded();
        let point_geometry = OsmGeometry::Point(SCHOOL);
        for tag in [
            ("barrier", "bollard"),
            ("highway", "street_lamp"),
            ("amenity", "waste_basket"),
            ("amenity", "bicycle_parking"),
            ("amenity", "bench"),
        ] {
            let found = rules
                .symbol_for(&tags(&[tag]), &point_geometry, MapKind::Sprint)
                .unwrap();
            assert_eq!(found.target, Target::Candidates, "{tag:?}");
        }
        // The schoolyard keeps its own symbols, and a bollard is none there.
        let lamp = rules.symbol_for(
            &tags(&[("highway", "street_lamp")]),
            &point_geometry,
            MapKind::Schoolyard,
        );
        assert_eq!(lamp.map(|m| m.code), Some("545".to_string()));
        let bench = rules.symbol_for(
            &tags(&[("amenity", "bench")]),
            &point_geometry,
            MapKind::Schoolyard,
        );
        assert_eq!(
            bench.map(|m| (m.code, m.draw)),
            Some(("543".to_string(), Draw::ShortLine(1.5)))
        );
        assert!(!rules.wants(&tags(&[("barrier", "bollard")]), MapKind::Schoolyard));
        let (found, _) = objects(
            &[point("node/2", &[("amenity", "bench")])],
            MapKind::Schoolyard,
        );
        assert_eq!(value(&found[0].tags, "freemapper:control"), None);
    }

    #[test]
    fn drinking_water_is_a_prominent_water_feature_on_both_maps() {
        // The same symbol as the Berlin drinking-fountain register and survey give (ADR 0077).
        let rules = Rules::embedded();
        let point_geometry = OsmGeometry::Point(SCHOOL);
        for kind in [MapKind::Sprint, MapKind::Schoolyard] {
            let found = rules
                .symbol_for(
                    &tags(&[("amenity", "drinking_water")]),
                    &point_geometry,
                    kind,
                )
                .unwrap();
            assert_eq!(found.code, "313");
            assert_eq!(found.target, Target::Candidates);
        }
    }

    #[test]
    fn a_bollard_or_bench_way_is_no_control_site() {
        let rules = Rules::embedded();
        for tag in [("barrier", "bollard"), ("amenity", "bench")] {
            let found = rules.symbol_for(&tags(&[tag]), &way(), MapKind::Sprint);
            assert_eq!(found, None, "{tag:?}");
        }
    }

    #[test]
    fn stolpersteine_and_plaques_are_no_memorial_points() {
        // ISSprOM 4.5, 526: a memorial "that is obvious". A Stolperstein is flush with the
        // pavement and a plaque hangs on a wall: neither is seen from a distance (ADR 0075).
        let rules = Rules::embedded();
        let node = OsmGeometry::Point(SCHOOL);
        for t in [
            &[("historic", "memorial"), ("memorial", "stolperstein")][..],
            &[("historic", "memorial"), ("memorial", "stolperschwelle")],
            &[("historic", "memorial"), ("memorial", "plaque")],
            &[("historic", "memorial"), ("memorial", "plate")],
            &[("historic", "memorial"), ("memorial", "ground_plaque")],
            &[("historic", "memorial"), ("memorial:type", "stolperstein")],
            &[("historic", "memorial"), ("memorial", "bench")],
            &[("historic", "memorial"), ("memorial", "ghost_bike")],
            &[("historic", "memorial"), ("memorial", "mural")],
            &[("historic", "memorial"), ("memorial", "tree")],
        ] {
            assert!(!rules.wants(&tags(t), MapKind::Sprint), "{t:?}");
            assert_eq!(rules.symbol_for(&tags(t), &node, MapKind::Sprint), None);
        }
    }

    #[test]
    fn obvious_memorials_are_526_candidates() {
        let rules = Rules::embedded();
        let node = OsmGeometry::Point(SCHOOL);
        for t in [
            &[("historic", "memorial")][..],
            &[("historic", "memorial"), ("memorial", "statue")],
            &[("historic", "memorial"), ("memorial", "stele")],
            &[("historic", "memorial"), ("memorial", "war_memorial")],
            &[("historic", "monument")],
            &[("historic", "wayside_cross")],
            &[("historic", "boundary_stone")],
        ] {
            let found = rules.symbol_for(&tags(t), &node, MapKind::Sprint).unwrap();
            assert_eq!(found.code, "526", "{t:?}");
            assert_eq!(found.target, Target::Candidates, "{t:?}");
            assert_eq!(found.draw, Draw::Point, "{t:?}");
        }
        // Not for the schoolyard, and not for a way.
        let t = tags(&[("historic", "memorial")]);
        assert_eq!(rules.symbol_for(&t, &node, MapKind::Schoolyard), None);
        assert_eq!(rules.symbol_for(&t, &way(), MapKind::Sprint), None);
    }

    #[test]
    fn closed_fence_becomes_a_closed_line() {
        let ring = line("way/5", &[("barrier", "fence")], square());
        let (objects, _) = objects(&[ring], MapKind::Sprint);
        assert_eq!(objects[0].coords.len(), 5);
        assert_eq!(objects[0].coords[4].flags, FLAG_HOLE | FLAG_CLOSE);
    }

    #[test]
    fn underground_hydrant_is_not_a_candidate() {
        let mut hydrant = point(
            "node/9669755236",
            &[
                ("emergency", "fire_hydrant"),
                ("fire_hydrant:type", "underground"),
            ],
        );
        assert!(
            objects(std::slice::from_ref(&hydrant), MapKind::Schoolyard)
                .0
                .is_empty()
        );
        hydrant.tags = tags(&[
            ("emergency", "fire_hydrant"),
            ("fire_hydrant:type", "pillar"),
        ]);
        assert_eq!(objects(&[hydrant], MapKind::Schoolyard).0.len(), 1);
    }

    #[test]
    fn invalid_rules_are_rejected() {
        let rule = |body: &str| Rules::from_toml(&format!("[[rule]]\n{body}"));
        assert!(
            rule("when = []\ndraw = \"point\"\nsprint = \"418\"").is_err(),
            "empty when"
        );
        assert!(
            rule("when = [\"natural=tree\"]\ndraw = \"point\"").is_err(),
            "no symbol"
        );
        assert!(
            rule("when = [\"natural=tree\"]\ndraw = \"point\"\npoint_as_short_line_mm = 1.0\nsprint = \"418\"").is_err(),
            "short line on a point rule"
        );
        assert!(
            rule("when = [\"a!=b\"]\ndraw = \"point\"\nsprint = \"418\"").is_err(),
            "only negated"
        );
        assert!(rule("when = [\"a=*\", \"b!=c\"]\ndraw = \"point\"\nsprint = \"418\"").is_ok());
    }

    #[test]
    fn embedded_rule_symbols_fit_their_draw_kind() {
        for rule in Rules::embedded()
            .rules
            .iter()
            .chain(&Rules::berlin().rules)
            .chain(&Rules::states().rules)
        {
            for (code, kind) in [
                (rule.schoolyard.as_ref(), MapKind::Schoolyard),
                (rule.sprint.as_ref(), MapKind::Sprint),
                (rule.code_for(MapKind::Forest), MapKind::Forest),
            ] {
                let set = kind.symbol_set(kind.default_scale());
                let Some(code) = code.filter(|code| *code != SKIP && !set.leaves_out(code)) else {
                    continue;
                };
                let symbol_type = set.symbol_type(set.id_for_code(code).unwrap());
                let fits: &[u32] = match rule.draw {
                    DrawKind::Point => &[1],
                    DrawKind::Line if rule.corridor_m.is_some() => &[4, 16],
                    DrawKind::Line => &[2, 16],
                    DrawKind::Area => &[4, 16],
                };
                assert!(
                    symbol_type.is_some_and(|t| fits.contains(&t)),
                    "{code}: type {symbol_type:?} for {:?}",
                    rule.draw
                );
            }
        }
    }

    #[test]
    fn fence_becomes_518_line() {
        let fence = line(
            "way/2",
            &[("barrier", "fence")],
            vec![at(0.0, 0.0), at(0.0001, 0.0002)],
        );
        let (objects, set) = objects(&[fence], MapKind::Sprint);
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("518"));
        assert_eq!(objects[0].coords.len(), 2);
        assert!(objects[0].coords.iter().all(|c| c.flags == 0));
    }

    #[test]
    fn tartan_pitch_becomes_501_10_area() {
        let pitch = line(
            "way/3",
            &[("leisure", "pitch"), ("surface", "tartan")],
            square(),
        );
        let (objects, set) = objects(&[pitch], MapKind::Schoolyard);
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("501.10"));
        assert_eq!(objects[0].coords.len(), 5);
        assert_eq!(objects[0].coords[4].flags, FLAG_HOLE | FLAG_CLOSE);
    }

    #[test]
    fn relation_area_keeps_its_hole() {
        let d = 0.0002;
        let hole = vec![
            at(0.25 * d, 0.25 * d),
            at(0.25 * d, 0.75 * d),
            at(0.75 * d, 0.75 * d),
            at(0.75 * d, 0.25 * d),
            at(0.25 * d, 0.25 * d),
        ];
        let pitch = OsmFeature {
            id: "relation/7".to_string(),
            tags: tags(&[("leisure", "pitch"), ("surface", "tartan")]),
            geometry: OsmGeometry::Area(vec![OsmPolygon {
                outer: square(),
                holes: vec![hole],
            }]),
        };
        let (objects, set) = objects(&[pitch], MapKind::Schoolyard);
        assert_eq!(objects.len(), 1);
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("501.10"));
        assert_eq!(objects[0].coords.len(), 10);
        assert_eq!(objects[0].coords[4].flags, FLAG_HOLE | FLAG_CLOSE);
        assert_eq!(objects[0].coords[9].flags, FLAG_HOLE | FLAG_CLOSE);
        let polygon = crate::build::geometry::object_polygon(&objects[0]).unwrap();
        assert_eq!(polygon.interiors().len(), 1);
        assert!(
            objects[0]
                .tags
                .contains(&("freemapper:source_id".to_string(), "relation/7".to_string()))
        );
    }

    #[test]
    fn unclosed_area_way_is_skipped() {
        let mut open = square();
        open.pop();
        let pitch = line(
            "way/3",
            &[("leisure", "pitch"), ("surface", "tartan")],
            open,
        );
        assert!(objects(&[pitch], MapKind::Schoolyard).0.is_empty());
    }

    #[test]
    fn features_outside_buffer_are_skipped() {
        let mut far = point("node/4", &[("natural", "tree")]);
        // 60 m area half-width + 20 m buffer: 0.0015° of longitude are about 100 m.
        far.geometry = OsmGeometry::Point(at(0.0, 0.0015));
        let mut near = far.clone();
        near.geometry = OsmGeometry::Point(at(0.0, 0.0010));
        assert!(objects(&[far], MapKind::Sprint).0.is_empty());
        assert_eq!(objects(&[near], MapKind::Sprint).0.len(), 1);
    }

    /// The edge of a lake round the whole map is far away, the lake is not.
    #[test]
    fn an_area_round_the_whole_map_is_drawn() {
        let round = |t: &[(&str, &str)]| {
            let d = 0.01;
            let corners = [(-d, -d), (-d, d), (d, d), (d, -d), (-d, -d)];
            let ring = corners.iter().map(|&(lat, lon)| at(lat, lon)).collect();
            objects(&[line("way/8", t, ring)], MapKind::Schoolyard)
                .0
                .len()
        };
        assert_eq!(round(&[("natural", "water")]), 1);
        assert_eq!(round(&[("barrier", "fence")]), 0);
    }

    /// OCAD draws up to 2 m of paper from the origin, 2 km at 1:1000: a lake of 5 km is cut.
    #[test]
    fn a_huge_area_is_cut_beyond_the_map_and_keeps_its_hole() {
        let ring = |d: f64| -> Vec<LatLon> {
            [(-d, -d), (-d, d), (d, d), (d, -d), (-d, -d)]
                .iter()
                .map(|&(lat, lon)| at(lat, lon))
                .collect()
        };
        let water: &[(&str, &str)] = &[("natural", "water")];
        let extent = |o: &MapObject| o.coords.iter().map(|c| c.x.abs().max(c.y.abs())).max();
        let lake = |d: f64| OsmFeature {
            geometry: OsmGeometry::Area(vec![OsmPolygon {
                outer: ring(d),
                holes: vec![ring(0.0001)],
            }]),
            ..line("relation/9", water, Vec::new())
        };
        let (found, set) = objects(&[lake(0.05)], MapKind::Schoolyard);
        assert_eq!(found.len(), 1);
        assert_eq!(Some(found[0].symbol_id), set.id_for_code("301"));
        let polygon = crate::build::geometry::object_polygon(&found[0]).unwrap();
        assert_eq!(polygon.interiors().len(), 1);
        // The map and its buffer end at 80 mm, the cut lies 100 mm beyond.
        let cut = extent(&found[0]).unwrap();
        assert!((180_000..200_000).contains(&cut), "{cut}");
        let (way, _) = objects(&[line("way/9", water, ring(0.05))], MapKind::Schoolyard);
        assert_eq!(extent(&way[0]), Some(cut));
        // A lake that ends before the cut keeps its shore, about 110 m from the centre.
        let (near, _) = objects(&[lake(0.001)], MapKind::Schoolyard);
        assert_eq!(near[0].coords.len(), 10);
        let shore = extent(&near[0]).unwrap();
        assert!((110_000..120_000).contains(&shore), "{shore}");
    }

    #[test]
    fn osm_tree_crown_is_tagged() {
        let crown = |tags: &[(&str, &str)]| {
            let (objects, _) = objects(&[point("node/5", tags)], MapKind::Sprint);
            objects[0].tag("freemapper:crown_m").map(str::to_string)
        };
        let tree = ("natural", "tree");
        assert_eq!(
            crown(&[tree, ("diameter_crown", "7.5")]).as_deref(),
            Some("7.5")
        );
        assert_eq!(
            crown(&[tree, ("diameter_crown", "6 m")]).as_deref(),
            Some("6")
        );
        assert_eq!(crown(&[tree]), None);
        assert_eq!(crown(&[tree, ("diameter_crown", "large")]), None);
        // An OSM feature cannot set the freemapper tags.
        assert_eq!(crown(&[tree, ("freemapper:crown_m", "20")]), None);
    }

    #[test]
    fn candidate_tags_carry_provenance() {
        let pitch = line(
            "way/1028507308",
            &[
                ("leisure", "pitch"),
                ("sport", "multi"),
                ("surface", "tartan"),
            ],
            square(),
        );
        let (objects, _) = objects(&[pitch], MapKind::Schoolyard);
        let tags: Vec<(&str, &str)> = objects[0]
            .tags
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        assert_eq!(
            tags,
            [
                ("freemapper:source", "osm"),
                ("freemapper:source_id", "way/1028507308"),
                ("freemapper:osm", "leisure=pitch; surface=tartan"),
                ("freemapper:currency", "2026-11-06")
            ]
        );
    }

    fn sprint_code(t: &[(&str, &str)], geometry: &OsmGeometry) -> Option<(String, Draw)> {
        Rules::embedded()
            .symbol_for(&tags(t), geometry, MapKind::Sprint)
            .map(|m| (m.code, m.draw))
    }

    fn ring() -> OsmGeometry {
        OsmGeometry::Line(square())
    }

    /// Land cover a sprint map takes from OSM as candidates, private ground first (#672).
    #[test]
    fn sprint_land_cover_is_open_land_scrub_and_cultivated_land() {
        let code = |t: &[(&str, &str)]| sprint_code(t, &ring()).map(|c| c.0);
        for (t, expected) in [
            (&[("natural", "grassland")][..], "401"),
            (&[("leisure", "garden"), ("garden:type", "public")], "401"),
            (&[("leisure", "garden"), ("access", "yes")], "401"),
            (&[("leisure", "garden"), ("access", "private")], "520"),
            (&[("landuse", "cemetery")], "401"),
            (&[("amenity", "grave_yard")], "401"),
            (&[("landuse", "cemetery"), ("access", "private")], "520"),
            (&[("amenity", "grave_yard"), ("access", "no")], "520"),
            (&[("natural", "heath")], "403"),
            (&[("landuse", "clearing")], "403"),
            (&[("natural", "scrub")], "406"),
            (&[("natural", "scrub"), ("density", "dense")], "408"),
            (&[("landcover", "scrub"), ("density", "dense")], "408"),
            (&[("landuse", "farmland")], "412"),
            (&[("landuse", "farmland"), ("access", "private")], "520"),
        ] {
            assert_eq!(code(t), Some(expected.to_string()), "{t:?}");
            let school = sprint_school_code(t);
            let garden = t[0] == ("leisure", "garden");
            let cemetery = matches!(t[0].1, "cemetery" | "grave_yard");
            assert!(
                school.is_none() || expected == "520" || garden || cemetery,
                "{t:?} {school:?}"
            );
        }
    }

    /// Areas with a symbol of their own that no rule named (#672).
    #[test]
    fn drinking_water_stays_a_candidate_on_a_sprint_map() {
        let tap = point("node/1", &[("amenity", "drinking_water")]);
        for (kind, stays) in [(MapKind::Sprint, true), (MapKind::Schoolyard, false)] {
            let (found, _) = objects(std::slice::from_ref(&tap), kind);
            assert_eq!(
                found[0]
                    .tag(crate::build::content::CANDIDATE_ONLY_KEY)
                    .is_some(),
                stays,
                "{kind:?}"
            );
        }
    }

    #[test]
    fn sprint_parking_playground_and_cafe_seating_are_candidates() {
        for (t, expected) in [
            (&[("leisure", "outdoor_seating")][..], Some("714")),
            (&[("amenity", "parking")], Some("501.10")),
            (
                &[("amenity", "parking"), ("parking", "surface")],
                Some("501.10"),
            ),
            (&[("amenity", "parking"), ("parking", "underground")], None),
            (
                &[("amenity", "parking"), ("access", "private")],
                Some("520"),
            ),
            (&[("leisure", "playground")], Some("401")),
            (
                &[("leisure", "playground"), ("surface", "sand")],
                Some("213"),
            ),
            (
                &[("leisure", "playground"), ("surface", "asphalt")],
                Some("501.10"),
            ),
            (
                &[("leisure", "playground"), ("surface", "grass")],
                Some("401"),
            ),
        ] {
            let code = sprint_code(t, &ring()).map(|c| c.0);
            assert_eq!(code.as_deref(), expected, "{t:?}");
        }
    }

    fn sprint_school_code(t: &[(&str, &str)]) -> Option<String> {
        Rules::embedded()
            .symbol_for(&tags(t), &ring(), MapKind::Schoolyard)
            .map(|m| m.code)
    }

    #[test]
    fn water_tags_are_stored() {
        let rules = Rules::embedded();
        for kind in [MapKind::Schoolyard, MapKind::Sprint] {
            for t in [
                &[("natural", "water")][..],
                &[("waterway", "riverbank")],
                &[("landuse", "reservoir")],
                &[("landuse", "basin")],
                &[("leisure", "swimming_pool")],
                &[("amenity", "fountain")],
                &[("man_made", "water_well")],
                &[("natural", "spring")],
                &[("waterway", "stream")],
                &[("waterway", "drain")],
                &[("waterway", "ditch")],
            ] {
                assert!(rules.wants(&tags(t), kind), "{t:?} {kind:?}");
            }
        }
        // Drinking water is 313 on both maps (ADR 0077), bridges are sprint only.
        let drinking = tags(&[("amenity", "drinking_water")]);
        assert!(rules.wants(&drinking, MapKind::Schoolyard));
        assert!(rules.wants(&drinking, MapKind::Sprint));
        let bridge = tags(&[("man_made", "bridge")]);
        assert!(rules.wants(&bridge, MapKind::Sprint));
        assert!(!rules.wants(&bridge, MapKind::Schoolyard));
        // Rivers and canals are lines of the centre only: no rule.
        assert!(!rules.wants(&tags(&[("waterway", "river")]), MapKind::Sprint));
    }

    #[test]
    fn water_areas_are_candidates() {
        for t in [
            &[("natural", "water"), ("water", "pond")][..],
            &[("waterway", "riverbank")],
            &[("landuse", "reservoir")],
            &[("landuse", "basin")],
            &[("leisure", "swimming_pool")],
            &[("amenity", "fountain")],
        ] {
            assert_eq!(
                sprint_code(t, &ring()),
                Some(("301".to_string(), Draw::Area)),
                "{t:?}"
            );
        }
        // A retention basin is dry most of the time.
        assert_eq!(
            sprint_code(&[("landuse", "basin"), ("basin", "retention")], &ring()),
            None
        );
        // A covered or tunnelled water body is not on the surface.
        assert_eq!(
            sprint_code(&[("natural", "water"), ("covered", "yes")], &ring()),
            None
        );
        assert_eq!(
            sprint_code(&[("natural", "water"), ("tunnel", "culvert")], &ring()),
            None
        );
        // An unclosed way is no area.
        assert_eq!(sprint_code(&[("natural", "water")], &way()), None);
        let (objects, set) = objects(
            &[line("w1", &[("natural", "water")], square())],
            MapKind::Sprint,
        );
        assert_eq!(objects.len(), 1);
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("301"));
    }

    #[test]
    fn indoor_pools_are_skipped() {
        for extra in [
            ("indoor", "yes"),
            ("covered", "yes"),
            ("location", "indoor"),
            ("location", "underground"),
            ("location", "roof"),
        ] {
            assert_eq!(
                sprint_code(&[("leisure", "swimming_pool"), extra], &ring()),
                None,
                "{extra:?}"
            );
        }
        assert_eq!(
            sprint_code(
                &[("leisure", "swimming_pool"), ("access", "private")],
                &ring()
            ),
            Some(("301".to_string(), Draw::Area))
        );
    }

    #[test]
    fn streams_and_ditches_are_lines() {
        let l = way();
        let code = |t: &[(&str, &str)]| sprint_code(t, &l).map(|(c, _)| c);
        assert_eq!(code(&[("waterway", "stream")]), Some("305".into()));
        assert_eq!(code(&[("waterway", "drain")]), Some("305".into()));
        assert_eq!(code(&[("waterway", "ditch")]), Some("306".into()));
        // A stream that falls dry is a ditch.
        assert_eq!(
            code(&[("waterway", "stream"), ("intermittent", "yes")]),
            Some("306".into())
        );
        let (objects, set) = objects(
            &[line(
                "s1",
                &[("waterway", "stream")],
                vec![at(0.0, 0.0), at(0.0004, 0.0004)],
            )],
            MapKind::Schoolyard,
        );
        assert_eq!(objects.len(), 1);
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("305"));
    }

    #[test]
    fn stream_tagged_tunnel_no_is_kept() {
        let l = way();
        let code = |t: &[(&str, &str)]| sprint_code(t, &l).map(|(c, _)| c);
        assert_eq!(
            code(&[("waterway", "stream"), ("tunnel", "no")]),
            Some("305".into())
        );
        assert_eq!(
            code(&[("waterway", "ditch"), ("tunnel", "no")]),
            Some("306".into())
        );
        assert_eq!(
            sprint_code(&[("natural", "water"), ("tunnel", "no")], &ring()),
            Some(("301".to_string(), Draw::Area))
        );
    }

    #[test]
    fn culverts_are_skipped() {
        let l = way();
        for t in ["culvert", "yes", "flooded", "building_passage", "canal"] {
            for waterway in ["stream", "drain", "ditch"] {
                assert_eq!(
                    sprint_code(&[("waterway", waterway), ("tunnel", t)], &l),
                    None,
                    "{waterway} {t}"
                );
            }
        }
    }

    #[test]
    fn fountain_node_is_a_small_fountain() {
        let p = OsmGeometry::Point(SCHOOL);
        assert_eq!(
            sprint_code(&[("amenity", "fountain")], &p),
            Some(("311".to_string(), Draw::Point))
        );
        assert_eq!(
            sprint_code(&[("man_made", "water_well")], &p),
            Some(("311".to_string(), Draw::Point))
        );
        assert_eq!(
            sprint_code(&[("natural", "spring")], &p),
            Some(("312".to_string(), Draw::Point))
        );
        let drinking = [("amenity", "drinking_water")];
        assert_eq!(
            Rules::embedded()
                .symbol_for(&tags(&drinking), &p, MapKind::Schoolyard)
                .map(|m| m.code),
            Some("313".to_string())
        );
        assert_eq!(
            sprint_code(&drinking, &p),
            Some(("313".to_string(), Draw::Point))
        );
        // The basin of a fountain drawn as an area stays 301.
        assert_eq!(
            sprint_code(&[("amenity", "fountain")], &ring()),
            Some(("301".to_string(), Draw::Area))
        );
        let (objects, set) = objects(&[point("f1", &[("amenity", "fountain")])], MapKind::Sprint);
        assert_eq!(objects.len(), 1);
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("311"));
    }

    #[test]
    fn river_centre_lines_are_not_candidates() {
        let l = way();
        for waterway in ["river", "canal", "tidal_channel"] {
            for kind in [MapKind::Sprint, MapKind::Schoolyard] {
                assert!(
                    Rules::embedded()
                        .symbol_for(&tags(&[("waterway", waterway)]), &l, kind)
                        .is_none(),
                    "{waterway}"
                );
            }
        }
    }

    #[test]
    fn bridges_are_paved_candidates() {
        assert_eq!(
            sprint_code(&[("man_made", "bridge")], &ring()),
            Some(("501.5".to_string(), Draw::Area))
        );
        // Not on the schoolyard map, and not as a line.
        assert!(
            Rules::embedded()
                .symbol_for(
                    &tags(&[("man_made", "bridge")]),
                    &ring(),
                    MapKind::Schoolyard
                )
                .is_none()
        );
        assert_eq!(sprint_code(&[("man_made", "bridge")], &way()), None);
        let (objects, set) = objects(
            &[line("b1", &[("man_made", "bridge")], square())],
            MapKind::Sprint,
        );
        assert_eq!(objects.len(), 1);
        assert_eq!(Some(objects[0].symbol_id), set.id_for_code("501.5"));
    }

    #[test]
    fn overhead_power_lines_are_510_and_major_ones_511_candidates() {
        // ISSprOM 4.5, 510 "Power line, cableway or ski lift"; 511 "Major power line" (ADR 0083).
        let l = way();
        let code = |t: &[(&str, &str)]| sprint_code(t, &l);
        let line = |c: &str| Some((c.to_string(), Draw::Line));
        assert_eq!(code(&[("power", "line")]), line("510"));
        assert_eq!(code(&[("power", "minor_line")]), line("510"));
        assert_eq!(
            code(&[("power", "line"), ("voltage", "20000")]),
            line("510")
        );
        assert_eq!(
            code(&[("power", "line"), ("voltage", "110000")]),
            line("511")
        );
        assert_eq!(
            code(&[("power", "line"), ("voltage", "110000;380000")]),
            line("511")
        );
        assert_eq!(
            code(&[("power", "cable"), ("location", "overhead")]),
            line("510")
        );
        // Underground, underwater and station internals are no lines on the ground.
        assert_eq!(code(&[("power", "cable")]), None);
        for hidden in [
            [("power", "line"), ("location", "underground")],
            [("power", "line"), ("location", "underwater")],
            [("power", "minor_line"), ("location", "underground")],
            [("power", "line"), ("tunnel", "yes")],
            [("power", "line"), ("line", "busbar")],
            [("power", "line"), ("line", "bay")],
        ] {
            assert_eq!(code(&hidden), None, "{hidden:?}");
        }
        assert!(
            Rules::embedded()
                .symbol_for(&tags(&[("power", "line")]), &l, MapKind::Schoolyard)
                .is_none()
        );
        let found = Rules::embedded()
            .symbol_for(&tags(&[("power", "line")]), &l, MapKind::Sprint)
            .unwrap();
        assert_eq!(found.target, Target::Candidates);
    }

    #[test]
    fn railways_are_509_1_map_objects_and_trams_candidates() {
        // ISSprOM 4.5, 509.1 Railway and 509.2 Tramway (ADR 0093).
        let code = |t: &[(&str, &str)]| sprint_way(t);
        let map = |c: &str| Some((c.to_string(), Target::Map));
        let candidate = |c: &str| Some((c.to_string(), Target::Candidates));
        for track in ["rail", "light_rail", "narrow_gauge"] {
            assert_eq!(code(&[("railway", track)]), map("509.1"), "{track}");
            assert_eq!(
                code(&[("railway", track), ("bridge", "yes"), ("layer", "1")]),
                map("509.1"),
                "{track} on a bridge"
            );
        }
        for service in ["siding", "yard", "spur"] {
            assert_eq!(
                code(&[("railway", "rail"), ("service", service)]),
                map("509.1"),
                "{service}"
            );
        }
        assert_eq!(code(&[("railway", "rail"), ("service", "crossover")]), None);
        // Not on the ground, not in use or not built: no line.
        for hidden in [
            [("railway", "rail"), ("tunnel", "yes")],
            [("railway", "light_rail"), ("tunnel", "building_passage")],
            [("railway", "rail"), ("tunnel", "culvert")],
            [("railway", "disused"), ("service", "siding")],
            [("railway", "abandoned"), ("name", "x")],
            [("railway", "razed"), ("name", "x")],
            [("railway", "proposed"), ("name", "x")],
            [("railway", "construction"), ("name", "x")],
            [("railway", "tram"), ("tunnel", "yes")],
            [("railway", "subway"), ("tunnel", "yes")],
            [("railway", "platform"), ("name", "x")],
        ] {
            assert_eq!(code(&hidden), None, "{hidden:?}");
        }
        // The norm: trams "are generally not represented"; a subway is below ground unless the
        // viaduct says otherwise.
        assert_eq!(code(&[("railway", "tram")]), candidate("509.2"));
        assert_eq!(code(&[("railway", "subway")]), candidate("509.1"));
        assert_eq!(
            code(&[("railway", "subway"), ("bridge", "yes")]),
            map("509.1")
        );
        assert!(
            Rules::embedded()
                .symbol_for(&tags(&[("railway", "rail")]), &way(), MapKind::Schoolyard)
                .is_none()
        );
    }

    #[test]
    fn above_ground_pipelines_are_528_or_529_candidates() {
        // ISSprOM 4.5, 528 prominent line feature "a low pipeline", 529 prominent uncrossable line
        // feature "a high pipeline" (ADR 0083).
        let l = way();
        let code = |t: &[(&str, &str)]| sprint_code(t, &l);
        let line = |c: &str| Some((c.to_string(), Draw::Line));
        let pipe = ("man_made", "pipeline");
        assert_eq!(code(&[pipe, ("location", "overground")]), line("528"));
        assert_eq!(code(&[pipe, ("location", "surface")]), line("528"));
        assert_eq!(code(&[pipe, ("location", "overhead")]), line("529"));
        assert_eq!(
            code(&[pipe, ("location", "overground"), ("height", "2")]),
            line("529")
        );
        // Without a location a pipeline is taken to be buried, as is every other one.
        assert_eq!(code(&[pipe]), None);
        for location in ["underground", "underwater"] {
            assert_eq!(code(&[pipe, ("location", location)]), None, "{location}");
        }
        assert_eq!(
            code(&[pipe, ("location", "overground"), ("tunnel", "yes")]),
            None
        );
    }

    #[test]
    fn towers_and_masts_are_524_or_525_points_with_their_kind() {
        // ISSprOM 4.5, 524 "A high tower or large pylon", 525 "An obvious small tower, platform
        // or seat" (ADR 0083). Candidates, with a control kind as the street furniture has.
        let p = OsmGeometry::Point(SCHOOL);
        let code = |t: &[(&str, &str)]| sprint_code(t, &p).map(|(c, _)| c);
        let big = |c: &str| Some(c.to_string());
        for (tag, symbol, kind) in [
            (("power", "tower"), "524", "pylon"),
            (("man_made", "communications_tower"), "524", "mast"),
            (("man_made", "mast"), "524", "mast"),
            (("man_made", "chimney"), "524", "chimney"),
            (("man_made", "water_tower"), "524", "water_tower"),
            (("man_made", "lighthouse"), "524", "lighthouse"),
            (("man_made", "tower"), "524", "tower"),
        ] {
            assert_eq!(code(&[tag]), big(symbol), "{tag:?}");
            let (found, set) = objects(&[point("node/1", &[tag])], MapKind::Sprint);
            assert_eq!(found.len(), 1, "{tag:?}");
            assert_eq!(Some(found[0].symbol_id), set.id_for_code(symbol));
            assert_eq!(value(&found[0].tags, "freemapper:control"), Some(kind));
        }
        // Small towers, observation platforms and short masts are 525.
        assert_eq!(code(&[("man_made", "tower"), ("height", "12")]), big("525"));
        assert_eq!(
            code(&[("man_made", "tower"), ("tower:type", "observation")]),
            big("525")
        );
        assert_eq!(
            code(&[("man_made", "mast"), ("height", "12 m")]),
            big("525")
        );
        assert_eq!(code(&[("man_made", "mast"), ("height", "40")]), big("524"));
        // A mast under 10 m (a sign, a lamp, a flag) is no tower.
        assert_eq!(code(&[("man_made", "mast"), ("height", "3")]), None);
        assert_eq!(code(&[("man_made", "mast"), ("height", "tall")]), None);
        // A pole is part of the bars of the 510 line and no feature of its own.
        assert_eq!(code(&[("power", "pole")]), None);
        // Only nodes: a tower drawn as an outline is a building of the cadastre.
        assert_eq!(sprint_code(&[("man_made", "tower")], &ring()), None);
        // Candidates only, and the schoolyard keeps its mast (544) and gets no tower.
        let rules = Rules::embedded();
        let found = rules
            .symbol_for(&tags(&[("man_made", "chimney")]), &p, MapKind::Sprint)
            .unwrap();
        assert_eq!(found.target, Target::Candidates);
        let school = |t: &[(&str, &str)]| {
            rules
                .symbol_for(&tags(t), &p, MapKind::Schoolyard)
                .map(|m| m.code)
        };
        assert_eq!(school(&[("man_made", "mast")]), Some("544".to_string()));
        assert_eq!(
            school(&[("man_made", "mast"), ("height", "8")]),
            Some("544".to_string())
        );
        assert_eq!(school(&[("man_made", "chimney")]), None);
        let (found, _) = objects(
            &[point("node/2", &[("man_made", "mast")])],
            MapKind::Schoolyard,
        );
        assert_eq!(value(&found[0].tags, "freemapper:control"), None);
    }

    #[test]
    fn power_lines_and_pipelines_below_the_norm_length_are_left_out() {
        // 510 and 511: 3.75 mm, 528: 2.2 mm, 529: 3 mm. The fixture is at 1:1000, where the
        // sprint symbols are at 400 %: 15, 8.8 and 12 m.
        let metres = |m: f64| vec![at(0.0, 0.0), at(m / 111_195.0, 0.0)];
        let kept = |t: &[(&str, &str)], m: f64| {
            objects(&[line("w1", t, metres(m))], MapKind::Sprint)
                .0
                .len()
        };
        assert_eq!(kept(&[("power", "line")], 14.0), 0);
        assert_eq!(kept(&[("power", "line")], 16.0), 1);
        let low = [("man_made", "pipeline"), ("location", "overground")];
        assert_eq!(kept(&low, 8.0), 0);
        assert_eq!(kept(&low, 9.5), 1);
        let high = [("man_made", "pipeline"), ("location", "overhead")];
        assert_eq!(kept(&high, 11.0), 0);
        assert_eq!(kept(&high, 13.0), 1);
    }

    #[test]
    fn a_railway_below_the_norm_length_is_left_out() {
        // 509.1: minimum length (isolated) two dashes, 4 mm of the norm; 16 m at 1:1000, where
        // the sprint symbols are at 400 %.
        let metres = |m: f64| vec![at(0.0, 0.0), at(m / 111_195.0, 0.0)];
        let kept = |m: f64| {
            let rail = [("railway", "rail")];
            objects_of(
                &[line("w1", &rail, metres(m))],
                MapKind::Sprint,
                Target::Map,
            )
            .0
            .len()
        };
        assert_eq!(kept(15.0), 0);
        assert_eq!(kept(17.0), 1);
    }

    /// The norm's minimum length holds for an isolated line: OSM cuts one track into ways at
    /// every bridge, and such a piece is no line of its own.
    #[test]
    fn a_short_piece_of_a_longer_railway_stays() {
        let north = |m: f64| at(m / 111_195.0, 0.0);
        // The railways from one of the metres to the next, one way each; 16 m is the minimum.
        let kept = |ways: &[&[f64]]| {
            let ways: Vec<OsmFeature> = ways
                .iter()
                .map(|way| {
                    let points = way.iter().copied().map(north).collect();
                    line("w", &[("railway", "rail")], points)
                })
                .collect();
            objects_of(&ways, MapKind::Sprint, Target::Map).0.len()
        };
        assert_eq!(kept(&[&[-50.0, 0.0], &[0.0, 12.0], &[12.0, 50.0]]), 3);
        // Short pieces count together: 14 m are too short, 21 m are not.
        assert_eq!(kept(&[&[0.0, 7.0], &[7.0, 14.0]]), 0);
        assert_eq!(kept(&[&[0.0, 7.0], &[14.0, 21.0], &[7.0, 14.0]]), 3);
        // A gap of 1 m is a gap.
        assert_eq!(kept(&[&[0.0, 12.0], &[13.0, 50.0]]), 1);
        // The map ends 80 m from its centre. What a way has inside goes with the next one, but
        // what lies outside does not count.
        assert_eq!(kept(&[&[-120.0, -68.0], &[-68.0, 0.0]]), 2);
        assert_eq!(kept(&[&[-120.0, -68.0]]), 0);
        assert_eq!(kept(&[&[-68.0, -72.0], &[-120.0, -72.0]]), 0);
    }

    #[test]
    fn a_short_siding_stays_at_its_railway_but_not_at_a_power_line() {
        let siding = line(
            "w1",
            &[("railway", "rail")],
            vec![at(0.0, 0.0), at(0.0, 0.00015)],
        );
        // The siding, 10 m long, leaves the other line at a vertex in its middle.
        let through = vec![at(-0.0005, 0.0), at(0.0, 0.0), at(0.0005, 0.0)];
        let kept = |other: (&str, &str)| {
            let other = line("w2", &[other], through.clone());
            let features = [siding.clone(), other];
            let (found, set) = objects_of(&features, MapKind::Sprint, Target::Map);
            let railway = set.id_for_code("509.1");
            found
                .iter()
                .filter(|o| Some(o.symbol_id) == railway)
                .count()
        };
        assert_eq!(kept(("railway", "rail")), 2);
        assert_eq!(kept(("power", "line")), 0);
    }

    #[test]
    fn water_is_a_schoolyard_symbol_too() {
        let found = |t: &[(&str, &str)], g: &OsmGeometry| {
            Rules::embedded()
                .symbol_for(&tags(t), g, MapKind::Schoolyard)
                .map(|m| (m.code, m.draw))
        };
        assert_eq!(
            found(&[("natural", "water")], &ring()),
            Some(("301".to_string(), Draw::Area))
        );
        assert_eq!(
            found(&[("amenity", "fountain")], &OsmGeometry::Point(SCHOOL)),
            Some(("311".to_string(), Draw::Point))
        );
        let (objects, set) = objects(
            &[
                line("w1", &[("natural", "water")], square()),
                point("f1", &[("amenity", "fountain")]),
            ],
            MapKind::Schoolyard,
        );
        let ids: Vec<_> = objects.iter().map(|o| Some(o.symbol_id)).collect();
        assert_eq!(ids, vec![set.id_for_code("301"), set.id_for_code("311")]);
    }

    #[test]
    fn mtbo_rules_want_every_riding_highway() {
        let mtbo = Rules::embedded().with_sport(Sport::Mtbo);
        // No rule of the file takes a road drawn as an area; MTBO needs it all the same.
        let trunk_road = tags(&[("highway", "road"), ("area", "yes")]);
        assert!(mtbo.wants(&trunk_road, MapKind::Forest));
        assert!(!Rules::embedded().wants(&trunk_road, MapKind::Forest));
        assert!(!mtbo.wants(&tags(&[("name", "x")]), MapKind::Forest));
    }

    /// Lines exactly [`TOUCH_M`] apart, the upper one first, are one run.
    #[test]
    fn pieces_exactly_the_touch_distance_apart_are_one_run() {
        let piece = |y: f64| LimitedPiece {
            feature: 0,
            code: "528".to_string(),
            min_m: 1.0,
            line: vec![(0.0, y), (10.0, y)].into(),
        };
        assert_eq!(run_lengths(&[piece(TOUCH_M), piece(0.0)]), [20.0, 20.0]);
    }
}
