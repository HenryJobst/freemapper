// SPDX-License-Identifier: AGPL-3.0-or-later

//! The engine and the German adapters name a symbol code by its constant in
//! [`freemapper_adapter_api::codes`], and every constant is a symbol of the sets the program
//! draws with.

use std::path::{Path, PathBuf};

use freemapper_adapter_api::codes;

const SYMBOL_FILES: [&str; 8] = [
    include_str!("../../../../assets/symbol-sets/ISSprOM 2019_4000.omap"),
    include_str!("../../../../assets/symbol-sets/ISOM 2017-2_15000.omap"),
    include_str!("../../../../assets/symbol-sets/school-2019-additions.xml"),
    include_str!("../../../../assets/symbol-sets/ismtbom-additions.xml"),
    include_str!("../../../../assets/symbol-sets/ismtbom-riding-additions.xml"),
    include_str!("../../../../assets/symbol-sets/walkable-area-additions.xml"),
    include_str!("../../../../assets/symbol-sets/sheet-additions.xml"),
    include_str!("../../../../assets/symbol-sets/paper-frame-additions.xml"),
];

/// The names the symbol files give the symbol `code`.
fn names_of(code: &str) -> Vec<&'static str> {
    let attribute = format!(" code=\"{code}\" name=\"");
    SYMBOL_FILES
        .iter()
        .flat_map(|file| {
            file.match_indices(&attribute).map(|(at, _)| {
                let rest = &file[at + attribute.len()..];
                rest[..rest.find('"').unwrap()].trim()
            })
        })
        .collect()
}

#[test]
fn every_code_constant_is_the_symbol_it_says() {
    let wrong: Vec<String> = codes::ALL
        .iter()
        .filter(|(_, code, symbol)| !names_of(code).contains(symbol))
        .map(|(name, code, symbol)| {
            format!(
                "{name} = {code}: \"{symbol}\" is not in {:?}",
                names_of(code)
            )
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_code_has_one_constant() {
    let mut seen = std::collections::BTreeSet::new();
    for (name, code, _) in codes::ALL {
        assert!(seen.insert(code), "{name}: {code} has a constant already");
    }
}

/// The Rust files below `dir`.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The string literals of `line` that have the form of a symbol code. An XML attribute
/// (`code="501.5"`) is text of a symbol set, not a code of the program.
fn code_literals(line: &str) -> impl Iterator<Item = &str> {
    let mut before = "";
    line.split('"').enumerate().filter_map(move |(i, part)| {
        if i % 2 == 0 {
            before = part;
            return None;
        }
        let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
        let mut groups = part.split('.');
        let code = groups.next().is_some_and(|g| g.len() == 3 && digits(g)) && groups.all(digits);
        (code && !before.ends_with('=')).then_some(part)
    })
}

#[test]
fn a_code_literal_is_told_from_other_text() {
    let found: Vec<&str> = code_literals(r#"["405", "osm", "1620", x = "501.10"]"#).collect();
    assert_eq!(found, ["405", "501.10"]);
    assert_eq!(code_literals(r##"r#" code="501.5""#"##).count(), 0);
}

#[test]
fn the_program_writes_no_symbol_code_as_a_literal() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    rust_files(&crates.join("freemapper/src"), &mut files);
    rust_files(&crates.join("adapters/de/src"), &mut files);
    files.sort();
    let mut found = Vec::new();
    for file in files {
        // Whole files that are only built for tests.
        if file.ends_with("tests.rs")
            || file.ends_with("build/berlin.rs")
            || file.ends_with("omap/code_guard.rs")
        {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        // The tests keep their numbers: they check the constants from outside.
        let production = source
            .split("\n#[cfg(test)]\nmod ")
            .next()
            .unwrap_or_default();
        for (number, line) in production.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for code in code_literals(line) {
                found.push(format!("{}:{}: {code}", file.display(), number + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} literals:\n{}",
        found.len(),
        found.join("\n")
    );
}
