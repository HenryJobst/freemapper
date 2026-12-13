// SPDX-License-Identifier: AGPL-3.0-or-later

//! Conservative translation of OpenStreetMap way tags into ISMTBOM 2022 riding classes.

use crate::sources::osm::Tags;

use super::candidates::{number, value};

/// A survey line with no inferred riding class. This symbol stays off the training map too.
pub(super) const UNCERTAIN_PATH: &str = "996";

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

fn access_allows_inference(tags: &Tags, highway: &str) -> bool {
    let tag = |key| value(tags, key);
    let known_bicycle_access = matches!(tag("bicycle"), Some("yes" | "designated" | "permissive"));
    let restricted = tag("area") == Some("yes")
        || matches!(
            highway,
            "motorway" | "motorway_link" | "trunk" | "trunk_link" | "steps" | "road"
        )
        || tag("motorroad") == Some("yes")
        || (matches!(tag("junction"), Some("roundabout" | "circular"))
            && tag("oneway") != Some("no")
            && tag("oneway:bicycle") != Some("no"))
        || (matches!(tag("service"), Some("driveway" | "parking_aisle")) && !known_bicycle_access)
        || (matches!(highway, "footway" | "bridleway" | "pedestrian") && !known_bicycle_access)
        || (tag("bicycle").is_some() && !known_bicycle_access)
        || (tag("bicycle").is_none()
            && matches!(tag("access"), Some(access) if !matches!(access, "yes" | "designated" | "permissive")))
        || tags.iter().any(|(key, val)| match key.as_str() {
            "oneway" => tag("oneway:bicycle").is_none() && val != "no",
            "oneway:bicycle" => val != "no",
            "access:conditional"
            | "bicycle:conditional"
            | "bicycle:forward"
            | "bicycle:backward"
            | "mtb:scale:uphill"
            | "construction"
            | "seasonal"
            | "ford" => val != "no",
            _ => false,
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
            ) || key.starts_with("mtb:")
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
}
