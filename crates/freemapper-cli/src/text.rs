// SPDX-License-Identifier: AGPL-3.0-or-later

//! Program texts from Fluent files (ADR 0092).
//!
//! The program independent part (languages, lookup with English fallback, language detection,
//! catalog checks) is `freemapper-text` of freemapper-core. This file holds the embedded catalogs
//! and the language of this run.
//!
//! Every text lives in `i18n/<language>/freemapper.ftl`. English is the reference and the
//! fallback: a message missing in another language is taken from English, and a message missing
//! everywhere comes back as its id.
//!
//! The language is the first of these that names an available language: `--lang`,
//! `FREEMAPPER_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANG`; else English. Only the language part
//! counts (`de`, `de-DE` and `de_DE.UTF-8` all mean German). A `--lang` value that names no
//! available language is a usage error.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use freemapper_text::Catalog;
pub use freemapper_text::{FluentValue, Lang};

/// The English catalog, the reference.
const ENGLISH: &str = include_str!("../i18n/en/freemapper.ftl");

/// The embedded catalogs: language code and file content. English comes first.
pub static TEXTS: Catalog = Catalog::new(&[
    ("en", ENGLISH),
    ("de", include_str!("../i18n/de/freemapper.ftl")),
    ("pl", include_str!("../i18n/pl/freemapper.ftl")),
    ("cs", include_str!("../i18n/cs/freemapper.ftl")),
    ("nl", include_str!("../i18n/nl/freemapper.ftl")),
    ("da", include_str!("../i18n/da/freemapper.ftl")),
    ("fr", include_str!("../i18n/fr/freemapper.ftl")),
    ("sv", include_str!("../i18n/sv/freemapper.ftl")),
    ("nb", include_str!("../i18n/nb/freemapper.ftl")),
    ("fi", include_str!("../i18n/fi/freemapper.ftl")),
    ("sk", include_str!("../i18n/sk/freemapper.ftl")),
    ("et", include_str!("../i18n/et/freemapper.ftl")),
    ("it", include_str!("../i18n/it/freemapper.ftl")),
    ("sl", include_str!("../i18n/sl/freemapper.ftl")),
    ("hu", include_str!("../i18n/hu/freemapper.ftl")),
    ("lt", include_str!("../i18n/lt/freemapper.ftl")),
    ("lv", include_str!("../i18n/lv/freemapper.ftl")),
    ("es", include_str!("../i18n/es/freemapper.ftl")),
    ("pt", include_str!("../i18n/pt/freemapper.ftl")),
    ("ru", include_str!("../i18n/ru/freemapper.ftl")),
    ("uk", include_str!("../i18n/uk/freemapper.ftl")),
]);

/// The language of this run, set once at start.
static LANG: OnceLock<Lang> = OnceLock::new();

/// Whether `--lang` or the environment named the language of this run; else it is English
/// because nothing said otherwise.
static NAMED: OnceLock<bool> = OnceLock::new();

/// The variables that can name the language, in the suite's order.
const LANG_VARIABLES: [&str; 4] = ["FREEMAPPER_LANG", "LC_ALL", "LC_MESSAGES", "LANG"];

/// Whether `arg` or one of the variables read by `env` names a language with texts.
fn names_a_lang(arg: Option<&str>, env: &dyn Fn(&str) -> Option<String>) -> bool {
    arg.is_some()
        || LANG_VARIABLES
            .iter()
            .filter_map(|name| env(name))
            .any(|value| TEXTS.parse_lang_arg(&value).is_ok())
}

/// Sets the language of this run from `--lang` (`arg`) and the environment. A `--lang` value
/// that names no available language is an error, worded in the language the environment gives.
pub fn set_lang(arg: Option<&str>) -> Result<(), String> {
    let env = |name: &str| std::env::var(name).ok();
    let lang = match arg {
        Some(value) => TEXTS.parse_lang_arg(value).map_err(|available| {
            let available: Vec<String> = available.iter().map(Lang::code).collect();
            TEXTS.text(
                &TEXTS.detect_lang(None, &env),
                "cli-lang-unknown",
                &[
                    ("value", FluentValue::from(value.to_owned())),
                    ("available", FluentValue::from(available.join(", "))),
                ],
            )
        })?,
        None => TEXTS.detect_lang(None, &env),
    };
    // A second call keeps the first language; the program calls this once.
    let _ = LANG.set(lang);
    let _ = NAMED.set(names_a_lang(arg, &env));
    Ok(())
}

/// The text `id` in the language the environment gives: for what is said before the language of
/// the run is set, the prefix of the error about an unknown `--lang` value.
pub fn env_text(id: &str) -> String {
    let env = |name: &str| std::env::var(name).ok();
    TEXTS.text(&TEXTS.detect_lang(None, &env), id, &[])
}

/// The language of this run; English before [`set_lang`].
pub fn lang() -> Lang {
    LANG.get().cloned().unwrap_or_else(Lang::english)
}

/// The language of this run when `--lang` or the environment named it. The selection page takes
/// it over; without one it follows the browser ([`page_lang`]).
pub fn named_lang() -> Option<Lang> {
    NAMED.get().copied().unwrap_or(false).then(lang)
}

/// The language of the area page's texts (core ADR 0030, the rule of ADR 0092): the language
/// `--lang` or the environment named ([`named_lang`]), else the browser's from `accept_language`,
/// else English.
pub fn page_lang(accept_language: Option<&str>) -> Lang {
    let fixed = named_lang().map(|lang| lang.code());
    let code = freemapper_web::texts_language(fixed.as_deref(), accept_language);
    TEXTS
        .parse_lang_arg(code)
        .unwrap_or_else(|_| Lang::english())
}

/// The area page's messages (`page-*`) and those of the suite's page modules (`suite-*`) in
/// `lang`, for `api/texts` (ADR 0096). A value stays as `{ $name }` in the text; the page fills it
/// in. These messages have no selectors, so every variable is such a placeholder.
pub fn page_texts(lang: &Lang) -> BTreeMap<String, String> {
    texts_for_a_page(lang, &["page-", "suite-"])
}

/// The messages of the pages of `freemapper share` (`share-*`), like [`page_texts`].
pub fn share_texts(lang: &Lang) -> BTreeMap<String, String> {
    texts_for_a_page(lang, &["share-", "suite-"])
}

fn texts_for_a_page(lang: &Lang, families: &[&str]) -> BTreeMap<String, String> {
    TEXTS
        .message_ids("en")
        .into_iter()
        .filter(|id| families.iter().any(|family| id.starts_with(family)))
        .map(|id| {
            let names = variables_of(ENGLISH, &id);
            let placeholders: Vec<(&str, FluentValue)> = names
                .iter()
                .map(|name| (name.as_str(), v(format!("{{ ${name} }}"))))
                .collect();
            let text = TEXTS.text(lang, &id, &placeholders);
            (id, text)
        })
        .collect()
}

/// The variables (`$name`) of the message `id` in the Fluent `source`: its first line and the
/// indented lines after it.
fn variables_of(source: &str, id: &str) -> Vec<String> {
    let mut lines = source.lines().skip_while(|line| {
        line.split_once('=')
            .is_none_or(|(name, _)| name.trim_end() != id || name.starts_with(' '))
    });
    let mut message = lines.next().unwrap_or_default().to_owned();
    for line in lines.take_while(|line| line.starts_with(' ')) {
        message.push_str(line);
    }
    let mut names = Vec::new();
    for (at, _) in message.match_indices('$') {
        let name: String = message[at + 1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .collect();
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The text `id` in the language of this run.
pub fn text(id: &str, args: &[(&str, FluentValue)]) -> String {
    TEXTS.text(&lang(), id, args)
}

/// The names of the supported states in `lang`, in the order of the registry and joined by
/// commas: for a list in parentheses.
pub fn states(lang: &Lang) -> String {
    freemapper::adapters::region_names(&lang.code()).join(", ")
}

/// [`states`] for the middle of a sentence: the last name follows the word for "and". Only the
/// regions with official geodata of their own: the sentence says whose geodata freemapper uses.
pub fn states_in_a_sentence(lang: &Lang) -> String {
    let names = freemapper::adapters::region_names_with_geodata(&lang.code());
    match names.split_last() {
        Some((last, first)) if !first.is_empty() => TEXTS.text(
            lang,
            "cli-list-and",
            &[("first", v(first.join(", "))), ("last", v(last))],
        ),
        _ => names.join(", "),
    }
}

/// `body` as a warning line in the language of this run, with the prefix every warning of the
/// program has ("warning: …"), from the engine's catalog (`note-warning`).
pub fn warning(body: &str) -> String {
    freemapper::note::NOTES.text(&lang(), "note-warning", &[("text", v(body))])
}

/// A path, a name or another text as a message variable.
pub fn v(value: impl ToString) -> FluentValue<'static> {
    FluentValue::from(value.to_string())
}

/// A count as a message variable; the catalogs pick singular or plural by it.
pub fn n(count: usize) -> FluentValue<'static> {
    FluentValue::from(count)
}

/// Writes the language of this run into a new project as its map margin language, German for
/// German and English for every other language, unless the project has one already (`--map-language`).
pub fn keep_map_language(dir: &std::path::Path) {
    use freemapper::build::peripheral::MapLanguage;
    let Ok(project) = freemapper::project::ProjectFile::load(dir) else {
        return;
    };
    if project.map_language.is_some() {
        return;
    }
    let language = if lang().code() == "de" {
        MapLanguage::De
    } else {
        MapLanguage::En
    };
    // A failure here leaves the German default of a project without the key.
    let _ = freemapper::project::set_map_language(dir, Some(language));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_project_takes_the_program_language_for_its_margin_unless_it_has_one() {
        use freemapper::build::peripheral::MapLanguage;
        use freemapper::project::{MapKind, ProjectFile, init_project, set_map_language};
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("p");
        let area = freemapper::area::MapArea::from_geojson(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/clara-zetkin-schule.geojson"
            ))
            .unwrap(),
        )
        .unwrap();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        init_project(
            &project,
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        assert_eq!(ProjectFile::load(&project).unwrap().map_language, None);
        // The suite runs in English: every language but German gives an English margin.
        keep_map_language(&project);
        assert_eq!(
            ProjectFile::load(&project).unwrap().map_language,
            Some(MapLanguage::En)
        );
        // A language the person chose stays.
        set_map_language(&project, Some(MapLanguage::De)).unwrap();
        keep_map_language(&project);
        assert_eq!(
            ProjectFile::load(&project).unwrap().map_language,
            Some(MapLanguage::De)
        );
    }

    fn de() -> Lang {
        TEXTS.parse_lang_arg("de").unwrap()
    }

    #[test]
    fn the_catalogs_are_complete_and_use_the_same_variables() {
        let sample = [
            ("path", v("a/b")),
            ("count", n(2)),
            ("skipped", n(1)),
            ("dropped", n(3)),
            ("name", v("n")),
            // A paper format on the area page ("A4 portrait").
            ("format", v("A4")),
            ("id", v("way/1")),
            ("query", v("q")),
            ("error", v("e")),
            ("value", v("fr")),
            ("available", v("en, de")),
            ("time", v("14:02")),
            ("who", v("the terminal")),
            ("job", v("job-1")),
            ("messages", v("m")),
            ("program", v("open")),
            ("files", v("a.omap")),
            ("councils", v("Cardiff / Caerdydd")),
            ("message", v("m")),
            ("attempts", n(3)),
            ("scale", v(4000)),
            ("kind", v("k")),
            ("sport", v("s")),
            ("allowed", v("1:4000")),
            ("min", v(500)),
            ("tiles", v("33421-5821")),
            ("width", v(1)),
            ("height", v(1)),
            ("limit", v(1)),
            ("part", v("p")),
            ("needed", v("1 MB")),
            ("left", v("1 MB")),
            ("reserve", v("1 GB")),
            ("url", v("u")),
            ("product", v("p")),
            ("status", v(404)),
            ("detail", v("d")),
            ("reason", v("r")),
            // The signed list of corrections of addresses (`corrections.rs`).
            ("issued", v("2026-11-27")),
            ("applied", v("2")),
            ("offered", v("2026-11-20")),
            ("stored", v("2026-11-27")),
            ("hosts", v("geo.example.org")),
            ("folder", v("/adapters/x")),
            ("finding", v("f")),
            ("others", v("berlin")),
            ("capability", v("rasters")),
            ("host", v("cdn.example.net")),
            (
                "findings",
                v("manifest.toml:3: adapter.id: not a name [manifest.id]"),
            ),
            ("file", v("/config/freemapper/allowed-hosts.toml")),
            ("from", v("")),
            ("adapters", v("brandenburg, berlin")),
            ("layers", n(6)),
            ("source", v("built in")),
            ("revision", v(1)),
            ("checked", v("2026-11-12")),
            ("target", v("https://x.example.org/y: r")),
            ("label", v("l")),
            ("range", v("0-1")),
            ("line", v(1)),
            ("parts", v(2)),
            ("lat", v(1)),
            ("lon", v(1)),
            ("date", v("2026-01-01")),
            ("easting", v(1)),
            ("northing", v(1)),
            ("symbol", v(1)),
            ("arg", v("--x")),
            ("job", v("job-1")),
            ("area", v("way/1")),
            ("layer", v("ndsm")),
            ("args", v("<DIR>")),
            ("values", v("a, b")),
            ("other", v("--y")),
            ("new", v("0.12.0")),
            ("old", v("0.11.0")),
            ("released", v("2026-11-20")),
            (
                "notes",
                v("https://github.com/HenryJobst/freemapper/releases/tag/v0.12.0"),
            ),
            ("size", v("11.8")),
            ("version", v("0.12.0")),
            ("mode", v("notify")),
            ("platform", v("linux-riscv")),
            (
                "page",
                v("https://github.com/HenryJobst/freemapper/releases/latest"),
            ),
            // The area page's patterns (`page-*`); the page fills them in itself.
            ("n", n(2)),
            ("names", v("33421-5821, 33421-5822")),
            ("mb", v(350)),
            ("volumes", v("1 GB free, about 350 MB needed")),
            ("free", v("1 GB")),
            ("max", v(1500)),
            ("dir", v("/p")),
            ("index", v(1)),
            ("total", v(3)),
            // An invalid contour interval in freemapper.toml.
            ("interval", v(0.0)),
            ("slope", v(0.0)),
            // The content setting (`--content`).
            ("summary", v("balanced, walls=map")),
            ("detail", v("unknown profile `huge`")),
            // `freemapper find`.
            ("category", v("amenity")),
            ("place", v("Strausberg")),
            // The supported states, from the registry.
            ("states", v("Brandenburg, Berlin")),
            ("first", v("Brandenburg")),
            ("last", v("Berlin")),
            ("state", v("Brandenburg/Berlin")),
            ("agency", v("LGB")),
            ("adapter", v("czfoo")),
            // The training map (`pipeline.rs`).
            ("map", v("/p/p-training.omap")),
            ("pdf", v("/p/p-training.pdf")),
            ("joined", n(3)),
            ("shifted", n(2)),
            // The line ends left free (`cli-training-free-ends`).
            ("ways", n(2)),
            ("others", n(1)),
            ("length", v("12.3")),
            // The permit notes (`permits.rs`, `errors.rs`).
            ("missing", v("bfn: HTTP 503")),
            ("level", v("land")),
            ("share", v("100 %")),
            ("percent", v(100)),
            ("year", v(2024)),
            ("title", v("Verordnung")),
            ("class", v("4")),
            ("code", v("0805")),
            ("operator", v("Stadt Buckow")),
            ("roles", v("both")),
            ("objects", v("`leisure=park`")),
            ("kreisfrei", v("no")),
            ("kreis", v("Landkreis Märkisch-Oderland")),
            ("amt", v("Amt Märkische Schweiz")),
            ("gemeinde", v("Buckow")),
            ("gmina", v("gmina miejska Słubice")),
            ("orp", v("ORP Broumov")),
            ("text", v("Alte Eichen")),
            ("district", v("Friedrichshain-Kreuzberg")),
            ("owner", v("Land Berlin")),
            ("rest", v("yes")),
            ("unnamed", v("no")),
            ("dedication", v("gewidmet")),
            ("office", v("Oberförsterei Barnim")),
            ("administration", v("Landesbetrieb Forst Brandenburg")),
            ("units", v("Revier Werneuchen")),
            ("offices", v("hamburg")),
            ("class", v("bundesstrasse")),
            ("refs", v("B 1, B 5")),
            ("inner", v("no")),
            ("zone", v("Schutzzone III")),
            ("authority", v("Landratsamt Ludwigsburg")),
            ("links", v("yes")),
            ("known", v("no")),
            ("user_env", v("FREEMAPPER_LM_USER")),
            ("password_env", v("FREEMAPPER_LM_PASSWORD")),
            ("products", v("Markhöjdmodell Nedladdning, Marktäcke")),
            ("view", v("no-paths")),
            ("given", v("50,35,20")),
            (
                "gaps",
                v("Die Stadt Potsdam führt ihre Denkmalliste selbst"),
            ),
            ("names", v("von hoher Bedeutung")),
            ("communes", v("Fontainebleau, Avon")),
            ("municipalities", v("Utrecht, De Bilt")),
            ("public", v("yes")),
            ("language", v("en")),
            (
                "note",
                v("Nur diese amtlichen analogen Karten sind rechtsverbindlich."),
            ),
            ("current", v("0.33.0")),
            ("usual", v("1:3000, 1:4000, 1:5000")),
            // What `freemapper share` says.
            ("address", v("192.168.178.23:8770")),
            ("port", v("8770")),
            ("added", v(3)),
            ("gone", v(1)),
            // The adapter warnings the MCP server passes on.
            (
                "lines",
                v("warning: the adapter in /a/broken is left out: …"),
            ),
        ];
        assert_eq!(TEXTS.problems(&sample), Vec::<String>::new());
    }

    /// The id families the Rust code names: `page-` for the area page's sentences the server
    /// writes (a stale save), the others as in `i18n/README.md`.
    const PREFIXES: [&str; 7] = [
        "cli-", "error-", "word-", "mcp-", "update-", "page-", "share-",
    ];

    #[test]
    fn every_id_used_in_the_code_exists() {
        let english = TEXTS.message_ids("en");
        for source in [
            include_str!("main.rs"),
            include_str!("text.rs"),
            include_str!("lock.rs"),
            include_str!("select.rs"),
            include_str!("select_run.rs"),
            include_str!("adapters.rs"),
            include_str!("adapter_check.rs"),
            include_str!("hosts.rs"),
            include_str!("select_preview.rs"),
            include_str!("errors.rs"),
            include_str!("find.rs"),
            include_str!("gratic.rs"),
            include_str!("gui_live.rs"),
            include_str!("pipeline.rs"),
            include_str!("permits.rs"),
            include_str!("estimate.rs"),
            include_str!("help.rs"),
            include_str!("mcp.rs"),
            include_str!("jobs.rs"),
            include_str!("update/mod.rs"),
            include_str!("update/background.rs"),
            include_str!("update/command.rs"),
            include_str!("update/session.rs"),
            include_str!("update/source.rs"),
            include_str!("sources.rs"),
            include_str!("share/mod.rs"),
            include_str!("share/network.rs"),
            include_str!("share/returns.rs"),
            include_str!("share/server.rs"),
            include_str!("corrections.rs"),
            include_str!("terrain_tiles.rs"),
        ] {
            for id in freemapper_text::ids_in_source(source, &PREFIXES) {
                assert!(english.contains(&id), "{id} is used but not in the catalog");
            }
        }
        // The window's file has single items for tests among its code, where `ids_in_source`
        // would stop reading.
        let window = include_str!("gui.rs").replace("    #[cfg(test)]", "");
        let window = freemapper_text::ids_in_source(&window, &PREFIXES);
        for id in &window {
            assert!(english.contains(id), "{id} is used but not in the catalog");
        }
        // And nothing is left over.
        let used: std::collections::BTreeSet<String> = [
            include_str!("main.rs"),
            include_str!("text.rs"),
            include_str!("lock.rs"),
            include_str!("select.rs"),
            include_str!("select_run.rs"),
            include_str!("adapters.rs"),
            include_str!("adapter_check.rs"),
            include_str!("hosts.rs"),
            include_str!("select_preview.rs"),
            include_str!("errors.rs"),
            include_str!("find.rs"),
            include_str!("gratic.rs"),
            include_str!("gui_live.rs"),
            include_str!("pipeline.rs"),
            include_str!("permits.rs"),
            include_str!("estimate.rs"),
            include_str!("help.rs"),
            include_str!("mcp.rs"),
            include_str!("jobs.rs"),
            include_str!("update/mod.rs"),
            include_str!("update/background.rs"),
            include_str!("update/command.rs"),
            include_str!("update/session.rs"),
            include_str!("update/source.rs"),
            include_str!("sources.rs"),
            include_str!("share/mod.rs"),
            include_str!("share/network.rs"),
            include_str!("share/returns.rs"),
            include_str!("share/server.rs"),
            include_str!("corrections.rs"),
            include_str!("terrain_tiles.rs"),
        ]
        .iter()
        .flat_map(|source| freemapper_text::ids_in_source(source, &PREFIXES))
        .chain(window)
        .collect();
        // The help and the MCP descriptions are looked up by name; `help.rs` and `mcp.rs` test
        // those. The area page's texts are used by its scripts; `select_page.rs` tests those.
        // `share/tests.rs` does the same for the pages of `freemapper share`.
        // The texts of the permit notes are partly named by the engine's hints; `permits.rs`
        // tests those.
        for id in english.iter().filter(|id| {
            ![
                "help-",
                "mcp-tool-",
                "mcp-param-",
                "page-",
                "share-",
                "suite-",
                "permits-",
            ]
            .iter()
            .any(|p| id.starts_with(p))
        }) {
            assert!(used.contains(id), "{id} is in the catalog but not used");
        }
    }

    /// The lists of the supported states read as the fixed lists read before they came from
    /// the registry.
    #[test]
    fn the_state_lists_include_great_britain_france_spain_northern_ireland_and_portugal() {
        let (english, german) = (Lang::english(), de());
        assert_eq!(
            states(&english),
            "Brandenburg, Berlin, Saxony, Saxony-Anhalt, Hamburg, Hesse, Schleswig-Holstein, \
             Mecklenburg-Vorpommern, North Rhine-Westphalia, Lower Saxony, Rhineland-Palatinate, \
             Saarland, Baden-Württemberg, Bremen, Bavaria, Thuringia, Poland, Czechia, Sweden, Switzerland, Austria, Great Britain, France, Spain, Northern Ireland, Portugal, Netherlands, Belgium, Denmark, Norway, Finland, Emilia-Romagna, Estonia"
        );
        assert_eq!(
            states_in_a_sentence(&english),
            "Brandenburg, Berlin, Saxony, Saxony-Anhalt, Hamburg, Hesse, Schleswig-Holstein, \
             Mecklenburg-Vorpommern, North Rhine-Westphalia, Lower Saxony, Rhineland-Palatinate, \
             Saarland, Baden-Württemberg, Bremen, Bavaria, Thuringia, Poland, Czechia, Sweden, Switzerland, Austria, Great Britain, France, Spain, Northern Ireland, Portugal, Netherlands, Belgium, Denmark, Norway, Finland, Emilia-Romagna and Estonia"
        );
        assert_eq!(
            states_in_a_sentence(&german),
            "Brandenburg, Berlin, Sachsen, Sachsen-Anhalt, Hamburg, Hessen, Schleswig-Holstein, \
             Mecklenburg-Vorpommern, Nordrhein-Westfalen, Niedersachsen, Rheinland-Pfalz, \
             Saarland, Baden-Württemberg, Bremen, Bayern, Thüringen, Polen, Tschechien, Schweden, Schweiz, Österreich, Großbritannien, Frankreich, Spanien, Nordirland, Portugal, Niederlande, Belgien, Dänemark, Norwegen, Finnland, Emilia-Romagna und Estland"
        );
        let instructions = TEXTS.text(
            &english,
            "mcp-instructions",
            &[("states", v(states_in_a_sentence(&english)))],
        );
        assert!(
            instructions.contains("geodata of Brandenburg, Berlin, Saxony,")
                && instructions.contains(
                    "Poland, Czechia, Sweden, Switzerland, Austria, Great Britain, France, Spain, Northern Ireland, Portugal, Netherlands, Belgium, Denmark, Norway, Finland, Emilia-Romagna and Estonia, and from OSM"
                ),
            "{instructions}"
        );
    }

    #[test]
    fn german_and_english_differ_and_fill_in_variables() {
        let args = [("path", v("karte.omap"))];
        assert_eq!(
            TEXTS.text(&Lang::english(), "cli-wrote", &args),
            "Wrote karte.omap"
        );
        assert_eq!(
            TEXTS.text(&de(), "cli-wrote", &args),
            "karte.omap geschrieben"
        );
    }

    #[test]
    fn counts_pick_singular_and_plural() {
        let one = [("count", n(1))];
        let two = [("count", n(2))];
        assert_eq!(
            TEXTS.text(&Lang::english(), "cli-fetched-tiles", &one),
            "Fetched 1 tile"
        );
        assert_eq!(
            TEXTS.text(&Lang::english(), "cli-fetched-tiles", &two),
            "Fetched 2 tiles"
        );
        assert_eq!(
            TEXTS.text(&de(), "cli-fetched-tiles", &one),
            "1 Kachel geladen"
        );
        assert_eq!(
            TEXTS.text(&de(), "cli-fetched-tiles", &two),
            "2 Kacheln geladen"
        );
    }

    #[test]
    fn page_texts_keep_their_placeholders_for_the_page() {
        let english = page_texts(&Lang::english());
        assert_eq!(
            english["page-size"],
            "Size with buffer: { $width } × { $height } m"
        );
        assert_eq!(
            english["page-step-line"],
            "Step { $index } of { $total }: { $label }"
        );
        assert_eq!(english["suite-banner-dismiss"], "Dismiss");
        let german = page_texts(&de());
        assert_eq!(german["page-tiles-one"], "{ $n } Kachel: { $names }");
        assert_eq!(german["page-tiles-other"], "{ $n } Kacheln: { $names }");
        assert_eq!(german["page-next"], r#"Weiter: freemapper run "{ $dir }""#);
        // Only the page's families, and every message of them.
        assert!(
            english
                .keys()
                .all(|id| id.starts_with("page-") || id.starts_with("suite-"))
        );
        assert_eq!(english.len(), german.len());
        assert!(english.contains_key("page-save-stale"));
    }

    #[test]
    fn variables_are_read_from_the_message_only() {
        let source = "a = x { $one }\n    and { $two }\nb = { $three }\nab = { $four }\n";
        assert_eq!(variables_of(source, "a"), ["one", "two"]);
        assert_eq!(variables_of(source, "ab"), ["four"]);
        assert!(variables_of(source, "c").is_empty());
    }

    #[test]
    fn the_language_comes_from_the_environment_in_the_suite_order() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| (*v).to_owned())
            }
        };
        let code = |pairs| TEXTS.detect_lang(None, &env(pairs)).code();
        assert_eq!(code(&[]), "en");
        assert_eq!(code(&[("LANG", "de_DE.UTF-8")]), "de");
        assert_eq!(
            code(&[("FREEMAPPER_LANG", "en"), ("LANG", "de_DE.UTF-8")]),
            "en"
        );
        // A language without texts passes to the next source.
        assert_eq!(code(&[("FREEMAPPER_LANG", "ja"), ("LANG", "de_AT")]), "de");
        assert_eq!(code(&[("LANG", "C")]), "en");
        assert!(TEXTS.parse_lang_arg("ja").is_err());
        assert_eq!(TEXTS.parse_lang_arg("DE").unwrap().code(), "de");
        // English by default is not a named language; English by `LANG` is.
        let named = |pairs| names_a_lang(None, &env(pairs));
        assert!(!named(&[]));
        assert!(!named(&[("LANG", "C")]));
        assert!(!named(&[("LANG", "ja_JP.UTF-8")]));
        assert!(named(&[("LANG", "en_US.UTF-8")]));
        assert!(named(&[("FREEMAPPER_LANG", "de")]));
        assert!(names_a_lang(Some("en"), &env(&[])));
    }

    #[test]
    fn pl_is_chosen_by_lang_arg_and_by_system_language() {
        assert_eq!(TEXTS.parse_lang_arg("pl").unwrap().code(), "pl");
        assert_eq!(TEXTS.parse_lang_arg("PL").unwrap().code(), "pl");
        let env = |name: &str| (name == "LANG").then(|| "pl_PL.UTF-8".to_owned());
        assert_eq!(TEXTS.detect_lang(None, &env).code(), "pl");
        // Others still fall back to English.
        let env = |name: &str| (name == "LANG").then(|| "ja_JP.UTF-8".to_owned());
        assert_eq!(TEXTS.detect_lang(None, &env).code(), "en");
    }
}
