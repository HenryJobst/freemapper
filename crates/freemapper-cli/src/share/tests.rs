// SPDX-License-Identifier: AGPL-3.0-or-later

//! The pages of `freemapper share`: their texts and the rules of the suite. `tests/share.rs` speaks
//! to a running share.

use std::collections::BTreeSet;

use super::server::Assets;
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
