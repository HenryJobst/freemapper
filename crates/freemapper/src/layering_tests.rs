// SPDX-License-Identifier: AGPL-3.0-or-later

//! Which modules of the engine may reach into which.

use std::path::Path;

/// The modules that make a map from data take what a map kind is from [`crate::map_kind`]. None
/// of them reaches up into `project`, which calls them.
#[test]
fn the_modules_below_the_project_do_not_reach_up_into_it() {
    fn visit(path: &Path, found: &mut Vec<String>) {
        if path.is_dir() {
            for entry in std::fs::read_dir(path).unwrap() {
                visit(&entry.unwrap().path(), found);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            for line in std::fs::read_to_string(path).unwrap().lines() {
                let code = line.trim_start();
                if !code.starts_with("//") && code.contains("project::") {
                    found.push(format!("{}: {code}", path.display()));
                }
            }
        }
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for below in [
        "build",
        "derive",
        "ocd",
        "render",
        "measure.rs",
        "sources/alkis_nas.rs",
        "map_kind.rs",
    ] {
        let path = source.join(below);
        if path.exists() {
            visit(&path, &mut found);
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
