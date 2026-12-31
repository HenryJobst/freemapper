// SPDX-License-Identifier: AGPL-3.0-or-later

use std::io::Read;
use std::path::PathBuf;

use serde_json::Value;

use super::*;
use crate::area::MapArea;
use crate::build::peripheral::MapLanguage;
use crate::omap::symbol_set::SymbolSet;
use crate::project::{MapKind, init_project, map_path, set_map_language};

/// A sprint map at 1:4000 with the point objects `codes`, each with a number of its own.
fn omap(codes: &[&str]) -> String {
    let set: SymbolSet = MapKind::Sprint.symbol_set(4000);
    let objects: String = codes
        .iter()
        .enumerate()
        .map(|(n, code)| {
            let id = set.id_for_code(code).unwrap_or(9999);
            format!(
                r#"<object type="0" symbol="{id}"><coords count="1">{n}000 0;</coords></object>"#
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<map xmlns="http://openorienteering.org/apps/mapper/xml/v2" version="9">
<georeferencing scale="4000" declination="5.33" grivation="3.5"><projected_crs id="EPSG"><spec language="PROJ.4">+init=epsg:25833</spec><ref_point x="421612" y="5821735"/></projected_crs></georeferencing>
{}
<barrier>{}<parts count="1" current="0"><part name="p"><objects count="{}">{objects}</objects></part></parts><templates count="0"/><view>{}</view></barrier>
</map>"#,
        set.colors_xml,
        set.symbols_xml,
        codes.len(),
        set.grid_xml
    )
}

/// A project folder with `files`, each as `(path, codes)`.
fn project(files: &[(&str, &[&str])]) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("p");
    std::fs::create_dir_all(dir.join("templates")).unwrap();
    for (path, codes) in files {
        let path = if *path == "map" {
            map_path(&dir)
        } else {
            dir.join(path)
        };
        std::fs::write(path, omap(codes)).unwrap();
    }
    (root, dir)
}

fn json_of(package: &Package) -> (String, Value) {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&package.bytes)).unwrap();
    assert_eq!(zip.len(), 1);
    let mut file = zip.by_name("gratic.json").unwrap();
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    let value = serde_json::from_str(&text).unwrap();
    (text, value)
}

fn layer_names(value: &Value) -> Vec<&str> {
    value["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect()
}

const PATHS: &str = "templates/candidates-paths.omap";
const TERRAIN: &str = "templates/candidates-terrain.omap";

#[test]
fn the_map_and_each_candidate_layer_are_layers() {
    let (_root, dir) = project(&[
        ("map", &["526"]),
        (PATHS, &["526", "526"]),
        (TERRAIN, &["526"]),
        ("templates/candidates-photo.omap", &["526"]),
    ]);
    let built = package(&dir).unwrap();
    assert!(built.left_out.is_empty() && built.broken.is_empty());
    let (text, value) = json_of(&built);
    assert_eq!(value["format"], "gratic");
    assert_eq!(value["version"], 2);
    assert!(text.find("\"classifiers\"").unwrap() < text.find("\"layers\"").unwrap());
    assert_eq!(value["project"]["scale"], 4000);
    assert_eq!(value["project"]["crs"], "EPSG:25833");
    assert_eq!(value["project"]["declination"], 5.33);
    assert_eq!(
        layer_names(&value),
        [
            "Luftbild",
            "Karte",
            "Kandidaten: Gelände",
            "Kandidaten: Wege",
            "Kandidaten: Vegetation (Luftbild)"
        ]
    );
    let layers = value["layers"].as_array().unwrap();
    assert_eq!(layers[0]["type"], "tiles");
    assert_eq!(layers[0]["source"], "esri-imagery");
    for (i, layer) in layers.iter().enumerate().skip(1) {
        assert_eq!(layer["type"], "vector");
        assert_eq!(layer["hidden"].as_bool().unwrap_or(false), i > 1, "{i}");
        let classifier = layer["classifier"].as_str().unwrap();
        let symbols = &value["classifiers"][classifier]["embedded"]["symbols"];
        for object in layer["objects"].as_array().unwrap() {
            assert!(symbols.get(object["code"].as_str().unwrap()).is_some());
        }
    }
    assert_eq!(layers[3]["objects"].as_array().unwrap().len(), 2);
    let ids: std::collections::BTreeSet<&str> =
        layers.iter().map(|l| l["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), layers.len());
}

#[test]
fn the_layers_are_named_in_the_map_language() {
    let (_root, dir) = project(&[]);
    let area = MapArea::from_geojson(
        r#"{"type":"Polygon","coordinates":[[[13.84,52.54],[13.845,52.54],[13.845,52.543],[13.84,52.54]]]}"#,
    )
    .unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
    init_project(&dir, &area, MapKind::Sprint, None, false, date, None).unwrap();
    set_map_language(&dir, Some(MapLanguage::En)).unwrap();
    std::fs::write(map_path(&dir), omap(&["526"])).unwrap();
    std::fs::write(dir.join(PATHS), omap(&["526"])).unwrap();
    let (_, value) = json_of(&package(&dir).unwrap());
    assert_eq!(layer_names(&value), ["Aerial", "Map", "Candidates: paths"]);
}

#[test]
fn an_empty_or_missing_layer_is_left_out() {
    let (_root, dir) = project(&[("map", &["526"]), (PATHS, &[])]);
    let built = package(&dir).unwrap();
    assert!(built.left_out.is_empty() && built.broken.is_empty());
    assert_eq!(layer_names(&json_of(&built).1), ["Luftbild", "Karte"]);
}

#[test]
fn a_broken_candidate_file_is_named() {
    let (_root, dir) = project(&[("map", &["526"]), (TERRAIN, &["not a symbol"])]);
    std::fs::write(dir.join(PATHS), "<map").unwrap();
    let built = package(&dir).unwrap();
    assert_eq!(built.broken, ["Kandidaten: Gelände", "Kandidaten: Wege"]);
    assert_eq!(layer_names(&json_of(&built).1), ["Luftbild", "Karte"]);
}

#[test]
fn a_map_that_cannot_be_written_gives_none() {
    // A symbol freemapper does not know, as one added in OOM.
    let (_root, dir) = project(&[("map", &["526"])]);
    let map = std::fs::read_to_string(map_path(&dir)).unwrap();
    std::fs::write(
        map_path(&dir),
        map.replace(r#"code="526""#, r#"code="526.9""#),
    )
    .unwrap();
    assert!(package(&dir).is_err());
    // No map, or no map file at all.
    std::fs::write(map_path(&dir), "<map").unwrap();
    assert!(package(&dir).is_err());
    std::fs::remove_file(map_path(&dir)).unwrap();
    assert!(package(&dir).is_err());
}

#[test]
fn an_old_candidates_file_is_one_layer() {
    let (_root, dir) = project(&[("map", &["526"]), ("templates/candidates.omap", &["526"])]);
    let value = json_of(&package(&dir).unwrap()).1;
    assert_eq!(layer_names(&value), ["Luftbild", "Karte", "Kandidaten"]);
}

#[test]
fn over_the_limits_the_largest_layers_go_first() {
    let (_root, dir) = project(&[
        ("map", &["526"]),
        (TERRAIN, &["526"]),
        (PATHS, &["526", "526", "526"]),
    ]);
    for limits in [
        Limits {
            objects: 2,
            ..Limits::GRATIC
        },
        Limits {
            nodes: 2,
            ..Limits::GRATIC
        },
    ] {
        let built = package_within(&dir, limits).unwrap();
        assert_eq!(built.left_out, ["Kandidaten: Wege"]);
        assert_eq!(
            layer_names(&json_of(&built).1),
            ["Luftbild", "Karte", "Kandidaten: Gelände"]
        );
    }
    let whole = json_of(&package(&dir).unwrap()).0.len();
    let built = package_within(
        &dir,
        Limits {
            unpacked: whole - 1,
            ..Limits::GRATIC
        },
    )
    .unwrap();
    assert_eq!(built.left_out, ["Kandidaten: Wege"]);
    let zipped = package(&dir).unwrap().bytes.len();
    let built = package_within(
        &dir,
        Limits {
            zipped: zipped - 1,
            ..Limits::GRATIC
        },
    )
    .unwrap();
    assert_eq!(built.left_out, ["Kandidaten: Wege"]);
}

#[test]
fn a_base_map_over_the_limits_gives_none() {
    let (_root, dir) = project(&[("map", &["526", "526"])]);
    assert!(
        package_within(
            &dir,
            Limits {
                objects: 1,
                ..Limits::GRATIC
            }
        )
        .is_err()
    );
}

#[test]
fn the_embedded_set_has_the_scale_of_the_map() {
    let (_root, dir) = project(&[("map", &["526"])]);
    let map = std::fs::read_to_string(map_path(&dir)).unwrap();
    std::fs::write(
        map_path(&dir),
        map.replace(r#"scale="4000""#, r#"scale="3000""#),
    )
    .unwrap();
    let value = json_of(&package(&dir).unwrap()).1;
    assert_eq!(value["classifiers"]["set"]["embedded"]["scale"], 3000);
}

/// A symbol duplicated in OOM keeps its number, so the template cannot tell the two apart.
#[test]
fn two_symbols_with_one_code_give_none() {
    let (_root, dir) = project(&[("map", &["526"])]);
    let map = std::fs::read_to_string(map_path(&dir)).unwrap();
    assert_eq!(map.matches(r#" code="527""#).count(), 1);
    std::fs::write(
        map_path(&dir),
        map.replace(r#" code="527""#, r#" code="526""#),
    )
    .unwrap();
    assert!(package(&dir).is_err());
}

/// A kept map of an older freemapper names `candidates.omap`, which a run then refills with
/// what the layers hold.
#[test]
fn the_old_candidates_file_beside_the_layers_is_not_sent_twice() {
    let (_root, dir) = project(&[
        ("map", &["526"]),
        (PATHS, &["526"]),
        ("templates/candidates.omap", &["526"]),
    ]);
    let value = json_of(&package(&dir).unwrap()).1;
    assert_eq!(
        layer_names(&value),
        ["Luftbild", "Karte", "Kandidaten: Wege"]
    );
}

/// Gratic refused a real transfer without it, also with `?name=` in the request.
#[test]
fn the_document_names_the_map() {
    let (_root, dir) = project(&[("map", &["526"])]);
    assert_eq!(json_of(&package(&dir).unwrap()).1["name"], "p");
    let area = MapArea::from_geojson(
        r#"{"type":"Polygon","coordinates":[[[13.84,52.54],[13.845,52.54],[13.845,52.543],[13.84,52.54]]]}"#,
    )
    .unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
    let (_root, dir) = project(&[]);
    let title = Some("Ü".repeat(300));
    init_project(&dir, &area, MapKind::Sprint, None, false, date, title).unwrap();
    std::fs::write(map_path(&dir), omap(&["526"])).unwrap();
    assert_eq!(json_of(&package(&dir).unwrap()).1["name"], "Ü".repeat(200));
}

/// The contour may be gone when a person deletes the unused symbols in OOM.
#[test]
fn a_map_without_the_contour_symbol_still_packs() {
    let (_root, dir) = project(&[("map", &["526"])]);
    let whole = json_of(&package(&dir).unwrap()).1;
    let map = std::fs::read_to_string(map_path(&dir)).unwrap();
    std::fs::write(
        map_path(&dir),
        map.replace(r#"code="101""#, r#"code="101.9""#),
    )
    .unwrap();
    let without = json_of(&package(&dir).unwrap()).1;
    let width = |value: &Value| {
        value["classifiers"]["set"]["embedded"]["symbols"]["101"]["line_width"]
            .as_f64()
            .unwrap()
    };
    assert!((width(&whole) - width(&without)).abs() < 0.005);
}

#[test]
fn why_there_is_no_file_is_told() {
    let (_root, dir) = project(&[("map", &["526", "526"])]);
    let one = Limits {
        objects: 1,
        ..Limits::GRATIC
    };
    assert!(matches!(package_within(&dir, one), Err(NoPackage::Size)));
    let map = std::fs::read_to_string(map_path(&dir)).unwrap();
    std::fs::write(
        map_path(&dir),
        map.replace(r#"code="526""#, r#"code="526.9""#),
    )
    .unwrap();
    assert!(matches!(package(&dir), Err(NoPackage::Symbols)));
    std::fs::write(map_path(&dir), "<map").unwrap();
    assert!(matches!(package(&dir), Err(NoPackage::Other)));
}
