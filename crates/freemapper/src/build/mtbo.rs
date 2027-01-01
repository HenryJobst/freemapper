// SPDX-License-Identifier: AGPL-3.0-or-later

//! Conservative translation of OpenStreetMap way tags into ISMTBOM 2022 riding classes.

use freemapper_adapter_api::codes;
use freemapper_adapter_api::tags;
use std::collections::HashMap;

use crate::measure::PaperMm;
use crate::sources::osm::{OsmFeature, Tags};

use super::candidates::{number, value};

/// A survey line with no inferred riding class. This symbol stays off the training map too.
pub(super) const UNCERTAIN_PATH: &str = codes::MTBO_PATH_TO_CHECK;

/// The one-way chevron (ISMTBOM 841), set on ways that may be ridden in one direction only.
pub(super) const ONE_WAY_CODE: &str = codes::ONE_WAY;

/// Distance of the first and last chevron from the end of the way. ADR 0259 sets it on paper:
/// it is where the chevron is put, no size of a symbol, so it does not grow with the symbols.
/// A way shorter than this gets no chevron.
const CHEVRON_INSET_MM: PaperMm = PaperMm(3.0);

/// PBF node evidence saved on a way for later export from the stored GeoJSON.
pub(super) const BARRIER_NODES: &str = tags::BARRIER_NODES_KEY;

/// Node barriers that could restrict cycling or require slowing down or dismounting.
pub(crate) fn barrier_needs_survey(tags: &[(String, String)]) -> bool {
    let Some(barrier) = value(tags, "barrier") else {
        return false;
    };
    matches!(
        barrier,
        "block"
            | "chain"
            | "cycle_barrier"
            | "full-height_turnstile"
            | "gate"
            | "kissing_gate"
            | "lift_gate"
            | "log"
            | "motorcycle_barrier"
            | "stile"
            | "swing_gate"
            | "turnstile"
    ) || value(tags, "locked") == Some("yes")
        || value(tags, "bicycle:physical").is_some_and(|physical| physical != "yes")
        || ["bicycle", "vehicle", "access"]
            .into_iter()
            .find_map(|key| value(tags, key))
            .is_some_and(|access| !open_access(access))
        || [
            "bicycle:conditional",
            "vehicle:conditional",
            "access:conditional",
        ]
        .into_iter()
        .any(|key| value(tags, key).is_some())
}

/// Attach the relevant barrier tags to ways referencing the same OSM node id.
pub(crate) fn mark_barrier_ways(features: &mut [OsmFeature], way_nodes: &HashMap<i64, Vec<i64>>) {
    let barriers: HashMap<_, _> = features
        .iter()
        .filter_map(|feature| {
            let id: i64 = feature.id.strip_prefix("node/")?.parse().ok()?;
            if !barrier_needs_survey(&feature.tags) {
                return None;
            }
            let tags = feature
                .tags
                .iter()
                .filter(|(key, _)| {
                    matches!(
                        key.as_str(),
                        "barrier"
                            | "cycle_barrier"
                            | "locked"
                            | "maxwidth"
                            | "maxwidth:physical"
                            | "bicycle"
                            | "bicycle:physical"
                            | "bicycle:conditional"
                            | "vehicle"
                            | "vehicle:conditional"
                            | "access"
                            | "access:conditional"
                    )
                })
                .map(|(key, value)| format!("{key}={value}"))
                .collect::<Vec<_>>()
                .join(", ");
            Some((id, format!("node/{id}: {tags}")))
        })
        .collect();
    for feature in features {
        let Some(id) = feature
            .id
            .strip_prefix("way/")
            .and_then(|id| id.parse().ok())
        else {
            continue;
        };
        let Some(refs) = way_nodes.get(&id) else {
            continue;
        };
        if highway(&feature.tags).is_none() {
            continue;
        }
        let mut linked: Vec<_> = refs
            .iter()
            .filter_map(|id| barriers.get(id).map(String::as_str))
            .collect();
        linked.sort_unstable();
        linked.dedup();
        if !linked.is_empty() {
            feature.tags.push((BARRIER_NODES.into(), linked.join("; ")));
            feature.tags.sort();
        }
    }
}

pub(super) fn highway(tags: &Tags) -> Option<&str> {
    let highway = value(tags, "highway")?;
    matches!(
        highway,
        "track"
            | "path"
            | "cycleway"
            | "bridleway"
            | "footway"
            | "steps"
            | "pedestrian"
            | "primary"
            | "secondary"
            | "tertiary"
            | "unclassified"
            | "residential"
            | "living_street"
            | "service"
            | "road"
            | "trunk"
            | "primary_link"
            | "secondary_link"
            | "tertiary_link"
            | "trunk_link"
            | "motorway"
            | "motorway_link"
    )
    .then_some(highway)
}

pub(super) fn open_access(value: &str) -> bool {
    matches!(value, "yes" | "designated" | "permissive")
}

/// The access families whose tags can restrict riding, most specific first.
const ACCESS_FAMILIES: [&str; 3] = ["bicycle", "vehicle", "access"];

/// Whether a lane list (`no|yes|designated`) leaves at least one lane open, `None` if a value
/// is not an access value.
fn lanes_open(lanes: &str) -> Option<bool> {
    let mut open = false;
    for lane in lanes.split('|') {
        match lane.trim() {
            "yes" | "designated" | "permissive" => open = true,
            "no" | "private" | "dismount" | "destination" | "customers" | "delivery" | "" => {}
            _ => return None,
        }
    }
    Some(open)
}

/// What the tags say about riding in each direction of the OSM way. Returns the notes to keep on
/// a drawn way (one-way, one direction only, conditional restriction), or `None` where the
/// access needs a survey decision: a direction that cannot be read, a condition without a
/// rule, or no direction left open. The notes name the direction of the OSM way, which the
/// drawn line follows only until a repair joins or reverses it; `freemapper:source_id` names
/// the way.
fn access_notes(tags: &Tags) -> Option<Vec<String>> {
    let mut open = [true, true]; // along, against the OSM way
    let mut notes = Vec::new();
    // One-way: the most specific key decides, `no` lifts a general one-way restriction.
    for (key, conditional) in [
        ("oneway:bicycle", "oneway:bicycle:conditional"),
        ("oneway:vehicle", "oneway:vehicle:conditional"),
        ("oneway", "oneway:conditional"),
    ] {
        if let Some(rule) = value(tags, conditional) {
            if !rule.contains('@') {
                return None;
            }
            notes.push(format!("{conditional}={rule}"));
        }
        if let Some(direction) = value(tags, key) {
            match direction {
                "no" => {}
                "yes" | "true" | "1" => open[1] = false,
                "-1" | "reverse" => open[0] = false,
                _ => return None,
            }
            break;
        }
        // Without a one-way tag a roundabout is one-way along the way.
        if key == "oneway" && matches!(value(tags, "junction"), Some("roundabout" | "circular")) {
            open[1] = false;
        }
    }
    // Restrictions by direction and by lane; the first family with a value for a direction
    // decides it, `mtb` can restrict as well.
    for (index, direction) in ["forward", "backward"].into_iter().enumerate() {
        let mut decided = false;
        for family in ACCESS_FAMILIES.into_iter().chain(["mtb"]) {
            for (key, lanes) in [
                (format!("{family}:{direction}"), false),
                (format!("{family}:lanes:{direction}"), true),
                (format!("{family}:lanes"), true),
            ] {
                let Some(found) = value(tags, &key) else {
                    continue;
                };
                let allowed = if lanes {
                    lanes_open(found)?
                } else {
                    open_access(found)
                };
                // The hierarchy: a more specific family that allows riding is not overruled.
                if family != "mtb" && decided {
                    continue;
                }
                if family != "mtb" {
                    decided = true;
                }
                if !allowed {
                    open[index] = false;
                }
            }
        }
    }
    // Conditional restrictions apply only at times or in conditions the map cannot show.
    for (key, rule) in tags {
        let Some((family, rest)) = key.split_once(':') else {
            continue;
        };
        if !(ACCESS_FAMILIES.contains(&family) || family == "mtb")
            || !(rest == "conditional" || rest.ends_with(":conditional"))
        {
            continue;
        }
        if !rule.contains('@') {
            return None;
        }
        notes.push(format!("{key}={rule}"));
    }
    match open {
        [false, false] => return None,
        [true, false] => notes.insert(0, "one direction only, along the OSM way".into()),
        [false, true] => notes.insert(0, "one direction only, against the OSM way".into()),
        [true, true] => {}
    }
    Some(notes)
}

fn access_allows_inference(tags: &Tags, highway: &str) -> bool {
    let tag = |key| value(tags, key);
    let known_bicycle_access = tag("bicycle").is_some_and(open_access);
    let access = ["bicycle", "vehicle", "access"].into_iter().find_map(tag);
    let restricted = tag(BARRIER_NODES).is_some()
        || tag("area") == Some("yes")
        || matches!(
            highway,
            "motorway" | "motorway_link" | "trunk" | "trunk_link" | "steps" | "road"
        )
        || tag("motorroad") == Some("yes")
        || access_notes(tags).is_none()
        || (matches!(tag("service"), Some("driveway" | "parking_aisle")) && !known_bicycle_access)
        || (matches!(highway, "footway" | "bridleway" | "pedestrian") && !known_bicycle_access)
        || access.is_some_and(|access| !open_access(access))
        // The mtb tag can describe suitability as well as legal access. It cannot grant access.
        || tag("mtb").is_some_and(|access| !open_access(access))
        || tag("bicycle:physical").is_some_and(|physical| physical != "yes")
        || tags.iter().any(|(key, val)| {
            matches!(
                key.as_str(),
                "mtb:scale:uphill" | "construction" | "seasonal" | "ford"
            ) && val != "no"
        });
    !restricted
}

fn is_wide(tags: &Tags, highway: &str) -> Option<bool> {
    if let Some(width) = value(tags, "width") {
        return Some(number(width)? >= 1.8);
    }
    match highway {
        "path" | "cycleway" | "bridleway" | "footway" => Some(false),
        "track" | "primary" | "secondary" | "tertiary" | "residential" | "unclassified"
        | "living_street" | "service" | "primary_link" | "secondary_link" | "tertiary_link" => {
            Some(true)
        }
        _ => None,
    }
}

/// Evidence for each class, from fast to very slow. Other explicit values need a survey.
type RideClasses = [&'static [&'static str]; 4];
const RIDE_TAGS: [(&str, RideClasses); 4] = [
    ("mtb:scale", [&["0"], &["1"], &["2"], &["3"]]),
    (
        "tracktype",
        [&["grade1"], &["grade2"], &["grade3"], &["grade4", "grade5"]],
    ),
    (
        "surface",
        [
            &["asphalt", "concrete", "paving_stones", "compacted"],
            &["fine_gravel", "gravel", "sett"],
            &[
                "ground",
                "earth",
                "dirt",
                "grass",
                "grass_paver",
                "pebblestone",
            ],
            &["sand", "mud", "rock", "cobblestone"],
        ],
    ),
    (
        "smoothness",
        [
            &["excellent", "good"],
            &["intermediate"],
            &["bad"],
            &["very_bad", "horrible"],
        ],
    ),
];

fn riding_speed(tags: &Tags) -> Option<usize> {
    let mut most_difficult = 0;
    let mut evidence = 0;
    for (key, classes) in RIDE_TAGS {
        let Some(tag) = value(tags, key) else {
            continue;
        };
        if key == "surface" && matches!(tag, "unpaved" | "paved") {
            continue;
        }
        most_difficult = most_difficult.max(classes.iter().position(|class| class.contains(&tag))?);
        evidence += 1;
    }
    // A broad claim of easy riding alone leaves the surface unconfirmed.
    if evidence == 1 && value(tags, "mtb:scale") == Some("0") {
        return None;
    }
    (evidence > 0).then_some(most_difficult)
}

/// Use the slowest class indicated by the available OSM tags and infer width from the way type
/// where the mapper gave no width.
pub(super) fn way_symbol(tags: &Tags, highway: &str) -> Option<&'static str> {
    if !access_allows_inference(tags, highway) {
        return None;
    }
    let wide = is_wide(tags, highway)?;
    let speed = riding_speed(tags)?;
    if speed == 0
        && wide
        && !matches!(
            highway,
            "track" | "path" | "cycleway" | "bridleway" | "footway" | "pedestrian"
        )
        && matches!(
            value(tags, "surface"),
            Some("asphalt" | "concrete" | "paving_stones")
        )
    {
        return Some(codes::WIDE_ROAD);
    }
    const RIDING: [[&str; 2]; 4] = [
        [codes::NARROW_PATH_FAST, codes::WIDE_TRACK_FAST],
        [codes::NARROW_PATH_MEDIUM, codes::WIDE_TRACK_MEDIUM],
        [codes::NARROW_PATH_SLOW, codes::WIDE_TRACK_SLOW],
        [codes::NARROW_PATH_VERY_SLOW, codes::WIDE_TRACK_VERY_SLOW],
    ];
    Some(RIDING[speed][usize::from(wide)])
}

/// Whether the ride is allowed along the OSM way only (`true`) or against it only (`false`);
/// `None` where both directions are open or the access needs a survey decision.
pub(super) fn one_way_along(tags: &Tags) -> Option<bool> {
    let notes = access_notes(tags)?;
    match notes.first()?.as_str() {
        "one direction only, along the OSM way" => Some(true),
        "one direction only, against the OSM way" => Some(false),
        _ => None,
    }
}

/// The direction of a one-way MTBO way drawn with `code` on the map: `None` for a way left for
/// survey, one without a riding highway, or one open both ways.
pub(super) fn one_way_ride(tags: &Tags, code: &str) -> Option<bool> {
    if code == UNCERTAIN_PATH || highway(tags).is_none() {
        return None;
    }
    one_way_along(tags)
}

/// The chevrons of a one-way way: one near each end (OSM splits ways at junctions, so these
/// are the places after a junction and before the next), one in the middle where the way is
/// too short for two. Each is a point with its rotation in radians, the chevron pointing the
/// way the ride goes. `coords` run along the OSM way, in 1/1000 mm on paper.
pub(super) fn one_way_marks(
    coords: &[crate::omap::MapCoord],
    along: bool,
) -> Vec<(crate::omap::MapCoord, f64)> {
    let points: Vec<(f64, f64)> = if along {
        coords
            .iter()
            .map(|c| (f64::from(c.x), f64::from(c.y)))
            .collect()
    } else {
        coords
            .iter()
            .rev()
            .map(|c| (f64::from(c.x), f64::from(c.y)))
            .collect()
    };
    let length: f64 = points
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum();
    let inset = CHEVRON_INSET_MM.map_units();
    let distances = if length < 3.0 * inset {
        if length < inset {
            return Vec::new();
        }
        vec![length / 2.0]
    } else {
        vec![inset, length - inset]
    };
    distances
        .into_iter()
        .filter_map(|target| {
            let mut walked = 0.0;
            for w in points.windows(2) {
                let segment = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
                // A zero-length segment never reaches the target: the walk would have ended before it.
                if walked + segment >= target {
                    let t = (target - walked) / segment;
                    let at = crate::omap::MapCoord::new(
                        (w[0].0 + t * (w[1].0 - w[0].0)).round() as i32,
                        (w[0].1 + t * (w[1].1 - w[0].1)).round() as i32,
                    );
                    // The symbol's apex points to -x; paper angles run counter-clockwise, map y down.
                    let heading = (w[0].1 - w[1].1).atan2(w[1].0 - w[0].0);
                    let turned = heading + std::f64::consts::PI;
                    let turned = if turned > std::f64::consts::PI {
                        turned - 2.0 * std::f64::consts::PI
                    } else {
                        turned
                    };
                    return Some((at, turned));
                }
                walked += segment;
            }
            None
        })
        .collect()
}

/// Keep the evidence needed to revisit the riding class or access in Mapper.
pub(super) fn way_tags(tags: &Tags) -> String {
    // A conditional restriction stays visible in its own tag; only the direction is derived.
    let notes: Vec<_> = access_notes(tags)
        .unwrap_or_default()
        .into_iter()
        .filter(|note| note.starts_with("one direction"))
        .collect();
    let notes = (!notes.is_empty()).then(|| format!("mtbo-access={}", notes.join(", ")));
    tags.iter()
        .filter(|(key, _)| {
            matches!(
                key.as_str(),
                "highway"
                    | "width"
                    | "surface"
                    | "tracktype"
                    | "smoothness"
                    | "area"
                    | "motorroad"
                    | "junction"
                    | "service"
                    | "seasonal"
                    | "ford"
                    | "construction"
                    | "oneway"
                    | "mtb"
                    | "vehicle"
            ) || key.starts_with("mtb:")
                || key.starts_with("vehicle:")
                || key.starts_with("bicycle")
                || key.starts_with("access")
                || key.starts_with("oneway:")
        })
        .map(|(key, val)| format!("{key}={val}"))
        .chain(notes)
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mtbo_checks_barrier_types_and_node_access() {
        type Case<'a> = (&'a [(&'a str, &'a str)], bool);
        let cases: &[Case<'_>] = &[
            (&[("bicycle", "no")], false),
            (&[("barrier", "gate"), ("bicycle", "yes")], true),
            (&[("barrier", "bollard")], false),
            (&[("barrier", "bollard"), ("locked", "yes")], true),
            (&[("barrier", "entrance"), ("bicycle:physical", "no")], true),
            (
                &[("barrier", "entrance"), ("bicycle:physical", "yes")],
                false,
            ),
            (&[("barrier", "entrance"), ("bicycle", "dismount")], true),
            (
                &[
                    ("barrier", "entrance"),
                    ("access", "no"),
                    ("bicycle", "yes"),
                ],
                false,
            ),
            (
                &[
                    ("barrier", "entrance"),
                    ("access:conditional", "no @ (wet)"),
                ],
                true,
            ),
        ];
        for &(tags, survey) in cases {
            let tags: Tags = tags
                .iter()
                .map(|&(key, value)| (key.into(), value.into()))
                .collect();
            assert_eq!(barrier_needs_survey(&tags), survey, "{tags:?}");
        }
    }

    #[test]
    fn mtbo_speed_and_width_use_the_least_favourable_evidence() {
        type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], Option<&'a str>);
        let cases: &[Case<'_>] = &[
            ("cycleway", &[("surface", "asphalt")], Some("816")),
            ("residential", &[("surface", "asphalt")], Some("502")),
            ("track", &[("tracktype", "grade2")], Some("817")),
            ("track", &[("tracktype", "grade4")], Some("821")),
            (
                "path",
                &[("mtb:scale", "2"), ("surface", "compacted")],
                Some("820"),
            ),
            (
                "path",
                &[("width", "1.8"), ("surface", "gravel")],
                Some("817"),
            ),
            (
                "path",
                &[("mtb:scale", "1"), ("smoothness", "very_bad")],
                Some("822"),
            ),
            ("path", &[("mtb:scale", "0")], None),
            ("track", &[("surface", "unpaved")], None),
            ("path", &[("surface", "compacted"), ("bicycle", "no")], None),
            (
                "path",
                &[
                    ("surface", "compacted"),
                    ("bicycle:conditional", "no @ (wet)"),
                ],
                Some("816"),
            ),
            ("footway", &[("surface", "compacted")], None),
            (
                "path",
                &[("surface", "compacted"), ("oneway", "yes")],
                Some("816"),
            ),
            (
                "path",
                &[
                    ("surface", "compacted"),
                    ("oneway", "yes"),
                    ("oneway:bicycle", "no"),
                ],
                Some("816"),
            ),
        ];
        for (way, tags, expected) in cases {
            let osm = tags
                .iter()
                .map(|(key, value)| ((*key).into(), (*value).into()))
                .collect();
            assert_eq!(way_symbol(&osm, way), *expected, "{way} {tags:?}");
        }
    }

    #[test]
    fn mtbo_only_draws_ways_with_no_applicable_access_warning() {
        type AccessCase<'a> = (&'a [(&'a str, &'a str)], bool);
        let cases: &[AccessCase<'_>] = &[
            (&[("vehicle", "private")], false),
            (&[("access", "no"), ("vehicle", "yes")], true),
            (&[("vehicle", "no"), ("bicycle", "designated")], true),
            (&[("vehicle", "yes"), ("bicycle", "dismount")], false),
            (&[("motor_vehicle", "no")], true),
            (&[("access", "no"), ("mtb", "yes")], false),
            (&[("bicycle", "yes"), ("mtb", "no")], false),
            (&[("bicycle", "yes"), ("bicycle:physical", "no")], false),
            (&[("motorroad", "yes")], false),
            (&[("motorroad", "no")], true),
            (&[("mtb:scale:uphill", "2")], false),
            (&[("construction", "yes")], false),
            (&[("seasonal", "yes")], false),
            (&[("ford", "yes")], false),
            (&[("ford", "no")], true),
            (&[("bicycle:forward", "no")], true),
            (
                &[("bicycle:forward", "no"), ("bicycle:backward", "no")],
                false,
            ),
            (&[("vehicle:backward", "no")], true),
            (&[("access:forward", "private")], true),
            (&[("vehicle:conditional", "no @ (wet)")], true),
            (&[("vehicle:conditional", "no")], false),
            (&[("bicycle:backward:conditional", "no @ (wet)")], true),
            (&[("bicycle:lanes:forward", "no|yes")], true),
            (&[("bicycle:lanes:forward", "no|no")], true),
            (
                &[
                    ("bicycle:lanes:forward", "no|no"),
                    ("bicycle:lanes:backward", "no"),
                ],
                false,
            ),
            (&[("bicycle:lanes:forward", "maybe")], false),
            (&[("oneway", "-1")], true),
            (&[("oneway", "reversible")], false),
            (&[("oneway:vehicle", "yes")], true),
            (&[("oneway:vehicle:conditional", "yes @ Su")], true),
            (&[("oneway:conditional", "yes @ Su")], true),
            (
                &[("oneway:conditional", "yes @ Su"), ("oneway:bicycle", "no")],
                true,
            ),
            (
                &[
                    ("oneway:bicycle:conditional", "yes @ Su"),
                    ("oneway:bicycle", "no"),
                ],
                true,
            ),
            (&[("junction", "roundabout")], true),
            (
                &[("junction", "roundabout"), ("oneway:bicycle", "no")],
                true,
            ),
        ];
        for &(restrictions, mapped) in cases {
            let tags = restrictions
                .iter()
                .copied()
                .chain([("surface", "compacted")])
                .map(|(key, value)| (key.into(), value.into()))
                .collect();
            assert_eq!(
                way_symbol(&tags, "track"),
                mapped.then_some("815"),
                "{tags:?}"
            );
        }
    }

    #[test]
    fn mtbo_names_direction_and_condition_on_a_drawn_way() {
        let notes = |tags: &[(&str, &str)]| {
            let tags: Tags = tags
                .iter()
                .map(|&(key, value)| (key.into(), value.into()))
                .collect();
            access_notes(&tags)
        };
        assert_eq!(notes(&[]), Some(vec![]));
        assert_eq!(
            notes(&[("oneway", "yes")]),
            Some(vec!["one direction only, along the OSM way".into()])
        );
        assert_eq!(
            notes(&[("oneway", "-1")]),
            Some(vec!["one direction only, against the OSM way".into()])
        );
        let along = Some(vec!["one direction only, along the OSM way".to_string()]);
        assert_eq!(notes(&[("junction", "roundabout")]), along);
        assert_eq!(
            notes(&[("junction", "roundabout"), ("oneway", "no")]),
            Some(vec![])
        );
        assert_eq!(
            notes(&[("bicycle:backward", "no")]),
            Some(vec!["one direction only, along the OSM way".into()])
        );
        // A more specific `bicycle` value is not overruled by `access`.
        assert_eq!(
            notes(&[("access:forward", "no"), ("bicycle:forward", "yes")]),
            Some(vec![])
        );
        assert_eq!(
            notes(&[("bicycle:conditional", "no @ (wet)")]),
            Some(vec!["bicycle:conditional=no @ (wet)".into()])
        );
        let tags: Tags = [("highway", "path"), ("oneway", "yes")]
            .iter()
            .map(|&(key, value)| (key.into(), value.into()))
            .collect();
        assert!(way_tags(&tags).contains("mtbo-access=one direction only, along the OSM way"));
    }

    #[test]
    fn one_way_chevrons_sit_near_both_ends_and_point_along_the_ride() {
        let line = [
            crate::omap::MapCoord::new(0, 0),
            crate::omap::MapCoord::new(20_000, 0),
        ];
        let along = one_way_marks(&line, true);
        assert_eq!(along.len(), 2);
        assert_eq!(along[0].0.x, 3_000);
        assert_eq!(along[1].0.x, 17_000);
        // The symbol's apex points to -x, so riding east needs a half turn.
        assert!((along[0].1 - std::f64::consts::PI).abs() < 1e-9);
        let against = one_way_marks(&line, false);
        assert!(against[0].1.abs() < 1e-9);
    }

    #[test]
    fn a_short_one_way_gets_one_chevron_and_a_tiny_one_none() {
        let line = |len| {
            [
                crate::omap::MapCoord::new(0, 0),
                crate::omap::MapCoord::new(len, 0),
            ]
        };
        assert_eq!(one_way_marks(&line(8_000), true).len(), 1);
        assert!(one_way_marks(&line(2_000), true).is_empty());
        // Exactly 9 mm still fits one chevron at each end.
        assert_eq!(one_way_marks(&line(9_000), true).len(), 2);
        // Exactly 3 mm is still long enough for one.
        assert_eq!(one_way_marks(&line(3_000), true).len(), 1);
    }

    #[test]
    fn the_direction_of_a_one_way_follows_the_tags() {
        let along: Tags = [("highway", "track"), ("oneway", "yes")]
            .iter()
            .map(|&(k, v)| (k.into(), v.into()))
            .collect();
        let against: Tags = [("highway", "track"), ("oneway", "-1")]
            .iter()
            .map(|&(k, v)| (k.into(), v.into()))
            .collect();
        let both: Tags = [("highway", "track")]
            .iter()
            .map(|&(k, v)| (k.into(), v.into()))
            .collect();
        assert_eq!(one_way_along(&along), Some(true));
        assert_eq!(one_way_along(&against), Some(false));
        assert_eq!(one_way_along(&both), None);
    }

    #[test]
    fn only_a_rideable_mtbo_way_gets_a_one_way_direction() {
        let tags = |pairs: &[(&str, &str)]| -> Tags {
            pairs.iter().map(|&(k, v)| (k.into(), v.into())).collect()
        };
        let track = tags(&[("highway", "track"), ("oneway", "yes")]);
        assert_eq!(one_way_ride(&track, "818"), Some(true));
        assert_eq!(one_way_ride(&track, UNCERTAIN_PATH), None);
        let fence = tags(&[("barrier", "fence"), ("oneway", "yes")]);
        assert_eq!(one_way_ride(&fence, "818"), None);
    }

    #[test]
    fn chevrons_follow_a_bent_way_that_does_not_start_at_the_origin() {
        let line = [
            crate::omap::MapCoord::new(1_000, 500),
            crate::omap::MapCoord::new(11_000, 500),
            crate::omap::MapCoord::new(11_000, 10_500),
        ];
        let marks = one_way_marks(&line, true);
        assert_eq!(marks.len(), 2);
        assert_eq!((marks[0].0.x, marks[0].0.y), (4_000, 500));
        // 17 mm in: 10 mm along the first leg, 7 mm up the second.
        assert_eq!((marks[1].0.x, marks[1].0.y), (11_000, 7_500));
    }

    #[test]
    fn only_access_keys_have_conditions_that_matter() {
        let tags = |key: &str| -> Tags { vec![(key.into(), "30 @ (wet)".into())] };
        assert_eq!(access_notes(&tags("maxspeed:conditional")), Some(vec![]));
        assert_eq!(
            access_notes(&tags("mtb:conditional")),
            Some(vec!["mtb:conditional=30 @ (wet)".into()])
        );
    }

    /// `surface=unpaved` says nothing about the class; the other tags still do.
    #[test]
    fn a_broad_surface_does_not_hide_the_other_evidence() {
        let tags: Tags = [("surface", "unpaved"), ("tracktype", "grade2")]
            .iter()
            .map(|&(k, v)| (k.into(), v.into()))
            .collect();
        assert_eq!(way_symbol(&tags, "track"), Some("817"));
    }

    #[test]
    fn a_chevron_of_a_ride_to_the_west_is_not_turned() {
        let line = [
            crate::omap::MapCoord::new(20_000, 500),
            crate::omap::MapCoord::new(0, 500),
        ];
        let marks = one_way_marks(&line, true);
        assert!(marks[0].1.abs() < 1e-9, "{marks:?}");
    }
}
