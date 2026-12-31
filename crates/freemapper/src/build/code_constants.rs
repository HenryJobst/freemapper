// SPDX-License-Identifier: AGPL-3.0-or-later

//! A check of the symbol codes the rule modules name as constants.
//!
//! A rule asks its symbol set for the id of a code and skips its work when the set has none: a
//! forest map has no hedge line, so the rule for hedges does nothing there. That makes a slip in
//! a code silent too: the rule is skipped on every map and nothing says so. The rule tables have
//! tests that their codes exist; this test holds the constants of the modules to the same. It
//! reads the sources, so a new constant is checked without being listed here.

use std::path::{Path, PathBuf};

use crate::map_kind::{MapKind, Sport};
use crate::omap::SymbolSet;

/// The symbol sets the program draws with: every map kind for each sport, with the line of the
/// paper frames.
fn drawn_sets() -> Vec<SymbolSet> {
    let mut sets = Vec::new();
    for (kind, scale) in [
        (MapKind::Schoolyard, 1000),
        (MapKind::Sprint, 4000),
        (MapKind::Forest, 15_000),
    ] {
        for sport in [Sport::Foot, Sport::Mtbo] {
            sets.push(kind.symbol_set_for(sport, scale).with_paper_frame_line());
        }
    }
    sets
}

/// Whether `text` has the form of a symbol code: three digits, then groups of a dot and digits
/// ("405", "501.10", "999.1.1").
fn is_code(text: &str) -> bool {
    let mut parts = text.split('.');
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    parts
        .next()
        .is_some_and(|first| first.len() == 3 && digits(first))
        && parts.all(digits)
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

/// The string literals in `text`, which has no escaped quotes.
fn literals(text: &str) -> Vec<&str> {
    text.split('"').skip(1).step_by(2).collect()
}

/// The code constants of `source` up to its tests: `(name, code)` for every string constant
/// that is a code, and for every member of a constant list of strings whose members are all
/// codes.
fn code_constants(source: &str) -> Vec<(String, String)> {
    let source = source.split("#[cfg(test)]\nmod tests").next().unwrap();
    let mut found = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find("const ") {
        rest = &rest[at + "const ".len()..];
        let Some((head, value)) = rest.split_once('=') else {
            break;
        };
        let Some((name, kind)) = head.split_once(':') else {
            continue;
        };
        if name.contains(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')) {
            continue;
        }
        let kind = kind.trim();
        let value = value.split(';').next().unwrap();
        // A list type has its own `;`, so the value of a list ends at the closing bracket.
        let codes: Vec<&str> = if kind == "&str" {
            literals(value)
        } else if kind.starts_with("[&str") || kind.starts_with("&[&str") {
            let list = rest.split_once("] =").map_or("", |(_, list)| list);
            literals(list.split(']').next().unwrap())
        } else {
            continue;
        };
        if !codes.is_empty() && codes.iter().all(|code| is_code(code)) {
            found.extend(
                codes
                    .iter()
                    .map(|code| (name.to_string(), code.to_string())),
            );
        }
    }
    found
}

#[test]
fn the_form_of_a_code_is_three_digits_and_groups_after_dots() {
    for code in ["405", "501.10", "999.1.1", "104.1"] {
        assert!(is_code(code), "{code}");
    }
    for other in ["1620", "40", "405.", "405.a", "", "osm", "4.05"] {
        assert!(!is_code(other), "{other}");
    }
}

#[test]
fn the_constants_of_a_source_are_found_with_their_lists() {
    let source = "const TREE: &str = \"417\";\n\
                  pub(crate) const OPEN_CODES: [&str; 2] = [\"401\",\n    \"403\"];\n\
                  const NAS_CODES: [&str; 2] = [\"1620\", \"1621\"];\n\
                  const SOURCE: &str = \"osm\";\n\
                  const WIDTH_MM: PaperMm = PaperMm(0.4);\n\
                  const SLICE: &[&str] = &[\"529\"];\n\
                  #[cfg(test)]\nmod tests {\n    const TYPO: &str = \"999\";\n}\n";
    let found = code_constants(source);
    let pairs: Vec<(&str, &str)> = found
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("TREE", "417"),
            ("OPEN_CODES", "401"),
            ("OPEN_CODES", "403"),
            ("SLICE", "529")
        ]
    );
}

/// Every code a rule module names as a constant is a symbol of at least one set the program
/// draws with. A code no set has means a rule that never runs.
#[test]
fn every_code_constant_of_the_rules_is_a_symbol_of_a_drawn_set() {
    let sets = drawn_sets();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src.join("build"), &mut files);
    rust_files(&src.join("derive"), &mut files);
    files.sort();
    let mut checked = 0;
    let mut unknown = Vec::new();
    for file in &files {
        let source = std::fs::read_to_string(file).unwrap();
        for (name, code) in code_constants(&source) {
            checked += 1;
            if !sets.iter().any(|set| set.id_for_code(&code).is_some()) {
                let file = file.strip_prefix(&src).unwrap().display();
                unknown.push(format!("{file}: {name} = \"{code}\""));
            }
        }
    }
    assert!(checked >= 150, "only {checked} code constants were found");
    assert!(
        unknown.is_empty(),
        "no drawn set has these codes:\n{}",
        unknown.join("\n")
    );
}
