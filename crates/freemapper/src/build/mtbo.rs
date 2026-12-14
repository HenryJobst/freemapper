// SPDX-License-Identifier: AGPL-3.0-or-later

//! Conservative translation of OpenStreetMap way tags into ISMTBOM 2022 riding classes.

use std::collections::HashMap;

use crate::sources::osm::{OsmFeature, Tags};

use super::candidates::{number, value};

/// A survey line with no inferred riding class. This symbol stays off the training map too.
pub(super) const UNCERTAIN_PATH: &str = "996";

/// PBF node evidence saved on a way for later export from the stored GeoJSON.
pub(super) const BARRIER_NODES: &str = "freemapper:mtbo:barrier-nodes";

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

fn open_access(value: &str) -> bool {
    matches!(value, "yes" | "designated" | "permissive")
}

fn direction_needs_survey(tags: &Tags) -> bool {
    for (key, conditional) in [
        ("oneway:bicycle", "oneway:bicycle:conditional"),
        ("oneway:vehicle", "oneway:vehicle:conditional"),
        ("oneway", "oneway:conditional"),
    ] {
        if value(tags, conditional).is_some() {
            return true;
        }
        if let Some(direction) = value(tags, key) {
            return direction != "no";
        }
    }
    matches!(value(tags, "junction"), Some("roundabout" | "circular"))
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
        || direction_needs_survey(tags)
        || (matches!(tag("service"), Some("driveway" | "parking_aisle")) && !known_bicycle_access)
        || (matches!(highway, "footway" | "bridleway" | "pedestrian") && !known_bicycle_access)
        || access.is_some_and(|access| !open_access(access))
        // The mtb tag can describe suitability as well as legal access. It cannot grant access.
        || tag("mtb").is_some_and(|access| !open_access(access))
        || tag("bicycle:physical").is_some_and(|physical| physical != "yes")
        || tags.iter().any(|(key, val)| match key.as_str() {
            "mtb:scale:uphill" | "construction" | "seasonal" | "ford" => val != "no",
            // These tags need a survey decision before the way can be drawn for both directions.
            _ => matches!(
                key.split_once(':'),
                Some((
                    "access" | "vehicle" | "bicycle" | "mtb",
                    "forward"
                        | "backward"
                        | "conditional"
                        | "forward:conditional"
                        | "backward:conditional"
                        | "lanes"
                        | "lanes:forward"
                        | "lanes:backward"
                        | "lanes:conditional"
                        | "lanes:forward:conditional"
                        | "lanes:backward:conditional"
                ))
            ),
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
        return Some("502");
    }
    const RIDING: [[&str; 2]; 4] = [
        ["816", "815"],
        ["818", "817"],
        ["820", "819"],
        ["822", "821"],
    ];
    Some(RIDING[speed][usize::from(wide)])
}

/// Keep the evidence needed to revisit the riding class or access in Mapper.
pub(super) fn way_tags(tags: &Tags) -> String {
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
                None,
            ),
            ("footway", &[("surface", "compacted")], None),
            ("path", &[("surface", "compacted"), ("oneway", "yes")], None),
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
            (&[("bicycle:forward", "no")], false),
            (&[("vehicle:backward", "no")], false),
            (&[("access:forward", "private")], false),
            (&[("vehicle:conditional", "no @ (wet)")], false),
            (&[("bicycle:backward:conditional", "no @ (wet)")], false),
            (&[("bicycle:lanes:forward", "no|yes")], false),
            (&[("oneway", "-1")], false),
            (&[("oneway:vehicle", "yes")], false),
            (&[("oneway:vehicle:conditional", "yes @ Su")], false),
            (&[("oneway:conditional", "yes @ Su")], false),
            (
                &[("oneway:conditional", "yes @ Su"), ("oneway:bicycle", "no")],
                true,
            ),
            (
                &[
                    ("oneway:bicycle:conditional", "yes @ Su"),
                    ("oneway:bicycle", "no"),
                ],
                false,
            ),
            (&[("junction", "roundabout")], false),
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
}
