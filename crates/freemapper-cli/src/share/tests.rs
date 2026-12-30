// SPDX-License-Identifier: AGPL-3.0-or-later

//! The pages of `freemapper share`: their texts and the rules of the suite. `tests/share.rs` speaks
//! to a running share.

use std::collections::BTreeSet;

use super::server::{Assets, qr_terminal};
use crate::text::{Lang, share_texts};

fn assets() -> Vec<(String, Vec<u8>)> {
    Assets::iter()
        .map(|name| {
            let data = Assets::get(&name).expect("an asset").data.into_owned();
            (name.into_owned(), data)
        })
        .collect()
}

#[test]
fn the_pages_follow_the_suite_rules() {
    let mut files = assets();
    files.extend(freemapper_web::suite_assets());
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, d)| (&**n, &**d)).collect();
    assert_eq!(freemapper_web::check_page_rules(&files, 300 * 1024), Ok(()));
}

#[test]
fn the_pages_use_every_text_and_no_unknown_one() {
    let known: BTreeSet<String> = share_texts(&Lang::english())
        .into_keys()
        .filter(|id| id.starts_with("share-"))
        .collect();
    let mut used = BTreeSet::new();
    for (name, data) in assets() {
        let text = String::from_utf8(data).expect("text");
        for quoted in text.split('"').filter(|part| part.starts_with("share-")) {
            assert!(known.contains(quoted), "{name}: {quoted}");
            used.insert(quoted.to_owned());
        }
    }
    assert_eq!(used, known);
}

#[test]
fn the_code_in_the_terminal_holds_every_module() {
    let url = "http://192.168.178.23:8770/0123456789abcdef0123456789abcdef/";
    let code = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium).expect("a code");
    let drawn = qr_terminal(url);
    let mut dark = BTreeSet::new();
    for (row, line) in (0..).zip(drawn.lines()) {
        let cells = line
            .strip_prefix("\x1b[38;5;16;48;5;231m")
            .and_then(|rest| rest.strip_suffix("\x1b[0m"))
            .expect("dark on white");
        assert_eq!(cells.chars().count(), code.size() as usize + 8);
        for (x, cell) in (-4..).zip(cells.chars()) {
            if matches!(cell, '█' | '▀') {
                dark.insert((x, 2 * row - 4));
            }
            if matches!(cell, '█' | '▄') {
                dark.insert((x, 2 * row - 3));
            }
        }
    }
    let side = 0..code.size();
    let expected: BTreeSet<(i32, i32)> = side
        .clone()
        .flat_map(|x| side.clone().map(move |y| (x, y)))
        .filter(|(x, y)| code.get_module(*x, *y))
        .collect();
    assert_eq!(dark, expected);
}

#[test]
fn the_page_is_opened_unless_no_browser_was_asked_for() {
    for no_browser in [false, true] {
        let mut opened = None;
        super::show_page("http://127.0.0.1:1/", no_browser, |url| {
            opened = Some(url.to_owned());
            Ok(())
        });
        assert_eq!(opened.is_some(), !no_browser);
    }
}
