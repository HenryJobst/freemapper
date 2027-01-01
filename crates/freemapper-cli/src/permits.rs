// SPDX-License-Identifier: AGPL-3.0-or-later

//! The permit notes as Markdown (`permits.md`, ADR 0117), and the command that fetches and
//! writes them: `freemapper permits`, `run --permits` and, later, the MCP tool.
//!
//! The engine assembles the notes (`freemapper::permits`); this file words them in the language
//! of the run. Every text is in the catalog under `permits-*`; the hints are stored in
//! `permits.json` as their catalog id with arguments.

use std::path::{Path, PathBuf};

use freemapper::fetch::{Cache, Fetcher};
use freemapper::note::{NOTES, Note};
use freemapper::permits::fetch::fetch_inputs;
use freemapper::permits::notes::{
    AdminEntry, AdminLevel, Hint, OperatorEntry, OperatorRole, OsmEntry, PermitNotes,
    ProtectedEntry, Share, SourceStatus, hint_key,
};
use freemapper::permits::regional::{
    AdminUnitEntry, AdminUnitLevel, ForestFunctionEntry, ForestUnitEntry, GreenSpaceEntry,
    PermitSection, ProtectedObjectEntry, ProtectedObjectKind, RegionalNotes, RegionalStatus,
    RegisterMonuments, StateForestEntry, WaterProtectionEntry, Words,
};
use freemapper::permits::store::{PERMITS_JSON, PERMITS_MD, write_permit_files};
use freemapper::project::ProjectFile;

use crate::lock::{self, Who};
use crate::text::{FluentValue, Lang, TEXTS};

/// What writing the permit notes left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermitsWritten {
    /// `permits.md`.
    pub markdown: PathBuf,
    /// `permits.json`.
    pub json: PathBuf,
    /// Warning lines in the language of the run for the sources an offline run found missing;
    /// online, the fetch says that itself while it works.
    pub warnings: Vec<String>,
}

/// Takes the lock of the project folder `dir` for `who`, then [`write_permits`]. A folder that
/// does not exist is left to the project file, which reports its usual error.
pub fn run_permits(
    dir: &Path,
    offline: bool,
    cache: &Cache,
    fetcher: &dyn Fetcher,
    who: Who,
    lang: &Lang,
    progress: &mut dyn FnMut(Note),
) -> anyhow::Result<PermitsWritten> {
    let _lock = match dir.is_dir() {
        // The command line lets go of the lock on Ctrl+C too.
        true if who == Who::Cli => Some(lock::acquire_for_command(dir, who)?),
        true => Some(lock::acquire(dir, who)?),
        false => None,
    };
    write_permits(dir, offline, cache, fetcher, lang, progress)
}

/// Fetches the inputs (or reads the stored ones `offline`), writes `permits.json` and
/// `permits.md` into the project folder `dir`, without taking the folder lock: the caller holds
/// it ([`run_permits`], or the run the notes belong to).
pub fn write_permits(
    dir: &Path,
    offline: bool,
    cache: &Cache,
    fetcher: &dyn Fetcher,
    lang: &Lang,
    progress: &mut dyn FnMut(Note),
) -> anyhow::Result<PermitsWritten> {
    let project = ProjectFile::load(dir)?;
    let inputs = fetch_inputs(&project, dir, fetcher, cache, offline, progress)?;
    let notes = write_permit_files(
        dir,
        &project,
        &inputs,
        freemapper::clock::today(),
        &|notes| render_markdown(notes, lang),
    )?;
    let markdown = dir.join(PERMITS_MD);
    let warnings = if offline {
        left_out(&notes, lang)
    } else {
        Vec::new()
    };
    Ok(PermitsWritten {
        markdown,
        json: dir.join(PERMITS_JSON),
        warnings,
    })
}

/// A warning line for each source the notes had to leave out.
fn left_out(notes: &PermitNotes, lang: &Lang) -> Vec<String> {
    let regional = notes
        .regional
        .iter()
        .flat_map(|r| &r.sources)
        .map(|r| (regional_name(lang, r), &r.status));
    notes
        .sources
        .iter()
        .map(|s| (source_name(lang, &s.id), s))
        .chain(regional)
        .filter(|(_, s)| s.state != "read")
        .map(|(name, s)| {
            let reason = match &s.reason {
                Some(reason) if s.state == "unreachable" => reason.clone(),
                _ => t(lang, "cli-permits-not-read", &[]),
            };
            let body = t(
                lang,
                "cli-permits-source-left-out",
                &[("source", name.into()), ("reason", reason.into())],
            );
            NOTES.text(lang, "note-warning", &[("text", body.into())])
        })
        .collect()
}

fn t(lang: &Lang, id: &str, args: &[(&str, FluentValue)]) -> String {
    TEXTS.text(lang, id, args)
}

fn arg(value: impl ToString) -> FluentValue<'static> {
    FluentValue::from(value.to_string())
}

/// Text from the data (a name, a title, the reason a server gave) with the characters that
/// Markdown would read as markup escaped, and line breaks as spaces: it stays on its line and
/// cannot start a list item or a rule. A leading `-` or `+` is escaped too, since a name can
/// open a list line.
fn md(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.chars().enumerate() {
        if c == '\r' || c == '\n' {
            out.push(' ');
            continue;
        }
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '|' | '#'
        ) || (i == 0 && matches!(c, '-' | '+'))
        {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A table cell of a trusted text (a credit line): only the column bar is escaped.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\r', '\n'], " ")
}

/// A link from the data: an autolink when it is a plain web address.
fn link(url: &str) -> String {
    let plain = (url.starts_with("https://") || url.starts_with("http://"))
        && !url.contains(|c: char| c.is_whitespace() || c == '<' || c == '>');
    if plain { format!("<{url}>") } else { md(url) }
}

/// A number with `decimals` decimals in the way of `lang` (a decimal comma in German and Polish).
fn decimal(lang: &Lang, value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if matches!(lang.code().as_str(), "de" | "pl") {
        text.replace('.', ",")
    } else {
        text
    }
}

/// A share of the map area: whole percent, "< 1 %" below one.
fn share_text(lang: &Lang, percent: f64) -> String {
    if percent < 1.0 {
        t(lang, "permits-share-below-one", &[])
    } else {
        t(
            lang,
            "permits-share",
            &[("percent", arg(percent.round() as i64))],
        )
    }
}

/// The serde name of a level or kind (`gemeinde`, `naturschutzgebiet`): the selector of its word.
fn serde_name(key: impl serde::Serialize) -> String {
    match serde_json::to_value(key) {
        Ok(serde_json::Value::String(name)) => name,
        _ => String::new(),
    }
}

/// The short name of a source (`vg250`, `bfn`, `osm`).
fn source_name(lang: &Lang, id: &str) -> String {
    t(lang, "permits-source", &[("source", arg(id))])
}

/// The status of the source `id`, if the notes have one.
fn status<'a>(notes: &'a PermitNotes, id: &str) -> Option<&'a SourceStatus> {
    notes.sources.iter().find(|s| s.id == id)
}

fn was_read(notes: &PermitNotes, id: &str) -> bool {
    status(notes, id).is_some_and(|s| s.state == "read")
}

/// The block of a section whose source gave nothing.
fn not_read(lang: &Lang, id: &str) -> String {
    t(
        lang,
        "permits-section-not-read",
        &[("source", arg(source_name(lang, id)))],
    )
}

/// `kind name`, or the name alone.
fn unit_name(unit: &AdminEntry) -> String {
    format!("{} {}", unit.kind.trim(), unit.name.trim())
        .trim()
        .to_string()
}

fn admin_line(lang: &Lang, s: &Share<AdminEntry>) -> String {
    let level = t(
        lang,
        "permits-level",
        &[("level", arg(serde_name(s.item.level)))],
    );
    format!(
        "- {}",
        t(
            lang,
            "permits-admin-line",
            &[
                ("level", arg(level)),
                ("name", arg(md(&unit_name(&s.item)))),
                ("share", arg(share_text(lang, s.percent))),
            ],
        )
    )
}

/// The entries of a section and, below them, those that only touch the edge.
fn with_edge<T>(
    lang: &Lang,
    entries: &[Share<T>],
    line: impl Fn(&Share<T>) -> String,
    edge_note: Option<String>,
) -> Vec<String> {
    let (edge, main): (Vec<&Share<T>>, Vec<&Share<T>>) = entries.iter().partition(|s| s.at_edge);
    let mut blocks = Vec::new();
    if !main.is_empty() {
        blocks.push(main.iter().map(|s| line(s)).collect::<Vec<_>>().join("\n"));
    }
    if !edge.is_empty() {
        blocks.push(t(lang, "permits-at-edge", &[]));
        blocks.push(edge.iter().map(|s| line(s)).collect::<Vec<_>>().join("\n"));
        blocks.extend(edge_note);
    }
    blocks
}

fn protected_lines(lang: &Lang, s: &Share<ProtectedEntry>) -> String {
    let p = &s.item;
    let kind = t(lang, "permits-kind", &[("kind", arg(serde_name(p.kind)))]);
    let mut lines = vec![format!(
        "- {}",
        t(
            lang,
            "permits-protected-line",
            &[
                ("kind", arg(kind)),
                ("name", arg(md(&p.name))),
                ("share", arg(share_text(lang, s.percent))),
            ],
        )
    )];
    let mut sub = |id: &str, name: &str, value: String| {
        lines.push(format!("  - {}", t(lang, id, &[(name, arg(value))])));
    };
    if let Some(date) = p.legal_date {
        sub("permits-protected-date", "date", date.to_string());
    }
    if let Some(title) = p.legal_title.as_deref().filter(|t| !t.trim().is_empty()) {
        sub("permits-protected-title", "title", md(title));
    }
    if let Some(url) = p.legal_link.as_deref().filter(|u| !u.trim().is_empty()) {
        sub("permits-protected-link", "url", link(url.trim()));
    }
    if let Some(url) = p.site_link.as_deref().filter(|u| !u.trim().is_empty()) {
        sub("permits-protected-site-link", "url", link(url.trim()));
    }
    if let Some(year) = p.year {
        sub("permits-protected-year", "year", year.to_string());
    }
    lines.join("\n")
}

fn osm_lines(lang: &Lang, s: &Share<OsmEntry>) -> String {
    let o = &s.item;
    let kind = match (&o.protection_title, &o.protect_class) {
        (Some(title), _) if !title.trim().is_empty() => md(title),
        (_, Some(class)) if !class.trim().is_empty() => t(
            lang,
            "permits-osm-protect-class",
            &[("class", arg(md(class)))],
        ),
        _ => format!("`{}`", o.object.replace('`', "")),
    };
    let name = match o.name.as_deref().filter(|n| !n.trim().is_empty()) {
        Some(name) => t(lang, "permits-quoted", &[("text", arg(md(name)))]),
        None => t(lang, "permits-osm-unnamed", &[]),
    };
    let mut lines = vec![format!(
        "- {}",
        t(
            lang,
            "permits-osm-line",
            &[
                ("kind", arg(kind)),
                ("name", arg(name)),
                ("share", arg(share_text(lang, s.percent))),
                ("id", arg(md(&o.osm_id))),
            ],
        )
    )];
    if let Some(operator) = o.operator.as_deref().filter(|n| !n.trim().is_empty()) {
        lines.push(format!(
            "  - {}",
            t(
                lang,
                "permits-osm-operator",
                &[("operator", arg(md(operator)))]
            )
        ));
    }
    lines.join("\n")
}

fn operator_line(lang: &Lang, o: &OperatorEntry) -> String {
    let roles = match (
        o.roles.contains(&OperatorRole::Operator),
        o.roles.contains(&OperatorRole::Owner),
    ) {
        (true, true) => "both",
        (false, true) => "owner",
        _ => "operator",
    };
    let objects: Vec<String> = o
        .objects
        .iter()
        .map(|object| format!("`{}`", object.replace('`', "")))
        .collect();
    format!(
        "- {}",
        t(
            lang,
            "permits-operator-line",
            &[
                ("name", arg(md(&o.name))),
                ("roles", arg(roles)),
                ("objects", arg(objects.join(", "))),
            ],
        )
    )
}

/// A hint in words. The nature authority without a Kreis and the order office without an Amt
/// pick the general variant of their text; a Landkreis is named with its kind.
fn hint_text(lang: &Lang, notes: &PermitNotes, hint: &Hint) -> String {
    let mut args: Vec<(String, String)> =
        hint.args.iter().map(|(k, v)| (k.clone(), md(v))).collect();
    let has = |args: &[(String, String)], name: &str| args.iter().any(|(k, _)| k == name);
    if hint.key == hint_key::MONUMENT_LOWER_AUTHORITY && !has(&args, "gemeinde") {
        args.push(("gemeinde".into(), "none".into()));
    }
    if hint.key == hint_key::MONUMENT_LOWER_AUTHORITY && !has(&args, "known") {
        args.push(("known".into(), "yes".into()));
    }
    if [
        hint_key::NATURE_AUTHORITY,
        hint_key::MONUMENT_LOWER_AUTHORITY,
        hint_key::NATURE_OBJECT_LOWER_AUTHORITY,
    ]
    .contains(&hint.key.as_str())
    {
        if !has(&args, "kreisfrei") {
            args.push(("kreisfrei".into(), "unknown".into()));
        }
        let kreisfrei = hint.args.get("kreisfrei").map(String::as_str);
        if let (Some("no"), Some(name)) = (kreisfrei, hint.args.get("kreis"))
            && let Some(kreis) = notes
                .admin
                .iter()
                .map(|s| &s.item)
                .find(|u| u.level == AdminLevel::Kreis && &u.name == name)
        {
            for (k, v) in &mut args {
                if k == "kreis" {
                    *v = md(&unit_name(kreis));
                }
            }
        }
    }
    if hint.key == hint_key::ORDER_OFFICE && !has(&args, "amt") {
        args.push(("amt".into(), "none".into()));
    }
    if hint.key == hint_key::OWNERS_UNKNOWN && !has(&args, "rest") {
        args.push(("rest".into(), "no".into()));
    }
    if [
        hint_key::DISTRICT_OFFICE,
        hint_key::MONUMENT_AUTHORITY,
        hint_key::NATURE_OBJECT_AUTHORITY,
    ]
    .contains(&hint.key.as_str())
        && !has(&args, "offices")
    {
        args.push(("offices".into(), "berlin".into()));
    }
    if hint.key == hint_key::WATER_PROTECTION && !has(&args, "name") {
        args.push(("name".into(), t(lang, "permits-osm-unnamed", &[])));
    }
    if hint.key == hint_key::WATER_PROTECTION && !has(&args, "authority") {
        args.push(("authority".into(), "none".into()));
    }
    if hint.key == hint_key::BIOTOPE && !has(&args, "names") {
        args.push(("names".into(), "none".into()));
    }
    if hint.key == hint_key::FOREST_FUNCTION && !has(&args, "names") {
        args.push(("names".into(), "none".into()));
    }
    if hint.key == hint_key::FOREST_OFFICE && !has(&args, "units") {
        args.push(("units".into(), "none".into()));
    }
    if (hint.key == hint_key::FOREST_OWNER || hint.key == hint_key::FOREST_OWNER_PL)
        && !has(&args, "office")
    {
        args.push(("office".into(), "unknown".into()));
    }
    if (hint.key == hint_key::FOREST_OWNER_CZ || hint.key == hint_key::MONUMENTS_CZ)
        && !has(&args, "orp")
    {
        args.push(("orp".into(), "none".into()));
    }
    if hint.key == hint_key::GMINA_NATURE_PL && !has(&args, "gmina") {
        args.push(("gmina".into(), "none".into()));
    }
    if hint.key == hint_key::STATE_FOREST && !has(&args, "office") {
        args.push(("office".into(), "none".into()));
    }
    if hint.key == hint_key::OWNER_SHARE || hint.key == hint_key::STATE_FOREST {
        if hint.key == hint_key::OWNER_SHARE && !has(&args, "unnamed") {
            args.push(("unnamed".into(), "no".into()));
        }
        let percent = hint.args.get("percent").and_then(|p| p.parse::<f64>().ok());
        args.retain(|(k, _)| k != "percent");
        args.push(("share".into(), share_text(lang, percent.unwrap_or(0.0))));
    }
    let count = if GMINA_HINTS.contains(&hint.key.as_str()) {
        gmina_list(lang, &mut args)
    } else {
        None
    };
    let args: Vec<(&str, FluentValue)> = args
        .iter()
        .map(|(k, v)| match count {
            Some(n) if k == "count" => (k.as_str(), FluentValue::from(n)),
            _ => (k.as_str(), arg(v)),
        })
        .collect();
    t(lang, &hint.key, &args)
}

/// The hints that name the municipalities of the map area: the Polish gminas (ADR 0183, 0193)
/// and the Czech obce (ADR 0201).
const GMINA_HINTS: [&str; 4] = [
    hint_key::GMINA_NATURE_PL,
    hint_key::GMINA_ROADS_PL,
    hint_key::GMINA_LAND_PL,
    hint_key::ROADS_CZ,
];

/// Writes the list of gminas of a Polish hint into its `gmina` arg: each name with its share
/// where the notes hold one share per name. Sets `count` to the number of gminas of the map
/// area (also for notes files from before ADR 0193, which hold the names only) and returns it as a number for the
/// plural selector; `None` where the hint names no gmina.
fn gmina_list(lang: &Lang, args: &mut Vec<(String, String)>) -> Option<i64> {
    let value = |args: &[(String, String)], name: &str| -> Option<String> {
        args.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone())
    };
    let names = value(args, "gmina").filter(|g| g != "none")?;
    let names: Vec<&str> = names.split(", ").collect();
    let shares: Vec<f64> = value(args, "shares")
        .map(|s| s.split(',').filter_map(|p| p.trim().parse().ok()).collect())
        .unwrap_or_default();
    let list: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(i, name)| match shares.get(i) {
            Some(percent) if shares.len() == names.len() => {
                format!("{name} ({})", share_text(lang, *percent))
            }
            _ => (*name).to_string(),
        })
        .collect();
    let count = names.len() as i64;
    set_arg(args, "gmina", list.join(", "));
    set_arg(args, "count", count.to_string());
    Some(count)
}

/// Sets the arg `name` in place, or appends it where it is missing, so a name never occurs twice.
/// The other args stay as they are.
fn set_arg(args: &mut Vec<(String, String)>, name: &str, value: String) {
    match args.iter_mut().find(|(k, _)| k == name) {
        Some((_, v)) => *v = value,
        None => args.push((name.into(), value)),
    }
}

fn sources_table(lang: &Lang, notes: &PermitNotes) -> String {
    let mut rows = vec![
        format!(
            "| {} | {} | {} |",
            t(lang, "permits-column-source", &[]),
            t(lang, "permits-column-state", &[]),
            t(lang, "permits-column-credit", &[])
        ),
        "|---|---|---|".to_string(),
    ];
    for s in &notes.sources {
        let what = t(lang, "permits-source-what", &[("source", arg(&s.id))]);
        let state = match (s.state.as_str(), s.fetched) {
            ("read", Some(date)) if s.id == "osm" => {
                t(lang, "permits-state-read-osm", &[("date", arg(date))])
            }
            ("read", Some(date)) => t(lang, "permits-state-read", &[("date", arg(date))]),
            ("unreachable", _) => t(
                lang,
                "permits-state-unreachable",
                &[("reason", arg(md(s.reason.as_deref().unwrap_or_default())))],
            ),
            _ => t(lang, "permits-state-not-read", &[]),
        };
        let credit = match &s.credit {
            Some(credit) => credit.clone(),
            None => t(lang, "permits-no-credit", &[]),
        };
        rows.push(format!(
            "| {}: {} | {} | {} |",
            cell(&source_name(lang, &s.id)),
            cell(&what),
            // The reason in it is escaped already; the catalog text has no bar.
            state,
            cell(&credit)
        ));
    }
    rows.extend(regional_rows(lang, notes));
    rows.join("\n")
}

/// A text of the notes in `lang`.
fn words<'a>(lang: &Lang, words: &'a Words) -> &'a str {
    if lang.code() == "de" {
        &words.de
    } else {
        &words.en
    }
}

/// The name of a regional source in a warning: its publisher and what it holds.
fn regional_name(lang: &Lang, r: &RegionalStatus) -> String {
    format!(
        "{}: {}",
        words(lang, &r.source.label),
        words(lang, &r.source.what)
    )
}

/// The state of one source in the table.
fn state_text(lang: &Lang, s: &SourceStatus) -> String {
    match (s.state.as_str(), s.fetched) {
        ("read", Some(date)) => t(lang, "permits-state-read", &[("date", arg(date))]),
        ("unreachable", _) => t(
            lang,
            "permits-state-unreachable",
            &[("reason", arg(md(s.reason.as_deref().unwrap_or_default())))],
        ),
        _ => t(lang, "permits-state-not-read", &[]),
    }
}

/// One row per publisher and credit of the regional sources: the sources of one portal share
/// a line, and a source that was not read is named in it.
fn regional_rows(lang: &Lang, notes: &PermitNotes) -> Vec<String> {
    let mut groups: Vec<(String, String, Vec<&RegionalStatus>)> = Vec::new();
    for r in notes.regional.iter().flat_map(|r| &r.sources) {
        let label = words(lang, &r.source.label).to_string();
        match groups
            .iter_mut()
            .find(|(l, c, _)| *l == label && *c == r.source.credit)
        {
            Some((_, _, members)) => members.push(r),
            None => groups.push((label, r.source.credit.clone(), vec![r])),
        }
    }
    groups
        .into_iter()
        .map(|(label, credit, members)| {
            let what: Vec<String> = members
                .iter()
                .map(|m| md(words(lang, &m.source.what)))
                .collect();
            let states: Vec<String> = members
                .iter()
                .map(|m| state_text(lang, &m.status))
                .collect();
            let state = if states.iter().all(|s| *s == states[0]) {
                states[0].clone()
            } else {
                members
                    .iter()
                    .zip(&states)
                    .map(|(m, s)| format!("{}: {s}", md(words(lang, &m.source.what))))
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            // The credit as the engine filled it in for a read source, with the year of the
            // fetch in place of `{year}`.
            let credit = match members.iter().find(|m| m.status.state == "read") {
                Some(m) => cell(m.status.credit.as_deref().unwrap_or(&credit)),
                None => t(lang, "permits-no-credit", &[]),
            };
            format!(
                "| {}: {} | {} | {} |",
                cell(&md(&label)),
                cell(&what.join(", ")),
                state,
                credit
            )
        })
        .collect()
}

/// The notes of the publishers on what their data are worth, verbatim, below the table.
fn regional_source_notes(lang: &Lang, notes: &PermitNotes) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for r in notes.regional.iter().flat_map(|r| &r.sources) {
        if let Some(note) = r
            .source
            .note
            .as_deref()
            .filter(|_| r.status.state == "read")
        {
            let line = t(
                lang,
                "permits-source-note",
                &[
                    ("source", arg(md(&regional_name(lang, r)))),
                    ("note", arg(md(note))),
                ],
            );
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
    }
    lines
}

/// The publisher of the sources of a regional part, for its headings.
fn regional_label(lang: &Lang, part: &RegionalNotes) -> String {
    part.sources
        .first()
        .map(|r| md(words(lang, &r.source.label)))
        .unwrap_or_default()
}

fn green_space_line(lang: &Lang, s: &Share<GreenSpaceEntry>) -> String {
    let g = &s.item;
    let name = if g.name.trim().is_empty() {
        t(lang, "permits-osm-unnamed", &[])
    } else {
        t(lang, "permits-quoted", &[("text", arg(md(&g.name)))])
    };
    let mut details = Vec::new();
    if let Some(district) = &g.district {
        details.push(t(
            lang,
            "permits-green-space-district",
            &[("district", arg(md(district)))],
        ));
    }
    if let Some(dedication) = &g.dedication {
        details.push(t(
            lang,
            "permits-green-space-dedication",
            &[("dedication", arg(md(dedication)))],
        ));
    }
    let name = if details.is_empty() {
        name
    } else {
        format!("{name} ({})", details.join("; "))
    };
    format!(
        "- {}",
        t(
            lang,
            "permits-share-line",
            &[
                ("name", arg(name)),
                ("share", arg(share_text(lang, s.percent))),
            ],
        )
    )
}

/// "województwo lubuskie (TERYT 08): 100 %" (ADR 0181).
fn admin_unit_line(lang: &Lang, adapter: &str, s: &Share<AdminUnitEntry>) -> String {
    let u = &s.item;
    // The code is that of RÚIAN in Czechia (ADR 0201), the number of the Federal Statistical Office
    // (BFS) for a municipality and the abbreviation for a canton in Switzerland (ADR 0222), else
    // the Polish TERYT.
    let (code_text, code) = match adapter {
        "cesko" => ("permits-admin-unit-code-ruian", u.code.clone()),
        "switzerland" if u.level == AdminUnitLevel::Municipality => {
            ("permits-admin-unit-code-ch", format!("BFS {}", u.code))
        }
        "switzerland" => ("permits-admin-unit-code-ch", u.code.clone()),
        "greatbritain" | "northernireland" => {
            ("permits-admin-unit-code-ch", format!("ONS {}", u.code))
        }
        "france" => ("permits-admin-unit-code-ch", format!("INSEE {}", u.code)),
        // The code of the CBS (PV26, GM0344) names its own register.
        "netherlands" => ("permits-admin-unit-code-ch", format!("CBS {}", u.code)),
        // The number of a municipality (kommunenummer) or of a county (fylkesnummer).
        "norway" if u.level == AdminUnitLevel::Municipality => (
            "permits-admin-unit-code-ch",
            format!("kommunenr. {}", u.code),
        ),
        "norway" => (
            "permits-admin-unit-code-ch",
            format!("fylkesnr. {}", u.code),
        ),
        "estonia" => ("permits-admin-unit-code-ch", format!("EHAK {}", u.code)),
        _ => ("permits-admin-unit-code", u.code.clone()),
    };
    // A district of Switzerland has a name and no number (ADR 0223).
    let name = if code.is_empty() {
        md(&u.name)
    } else {
        t(
            lang,
            code_text,
            &[("name", arg(md(&u.name))), ("code", arg(md(&code)))],
        )
    };
    format!(
        "- {}",
        t(
            lang,
            "permits-share-line",
            &[
                ("name", arg(name)),
                ("share", arg(share_text(lang, s.percent)))
            ],
        )
    )
}

/// "Oberförsterei Barnim, Revier Werneuchen (Landesbetrieb Forst Brandenburg): 60 %".
fn forest_unit_line(lang: &Lang, s: &Share<ForestUnitEntry>) -> String {
    let u = &s.item;
    let mut name = md(&u.office);
    if let Some(unit) = &u.unit {
        name = format!("{name}, {}", md(unit));
    }
    let name = format!("{name} ({})", md(&u.administration));
    format!(
        "- {}",
        t(
            lang,
            "permits-share-line",
            &[
                ("name", arg(name)),
                ("share", arg(share_text(lang, s.percent)))
            ],
        )
    )
}

/// "Bundesland Nordrhein-Westfalen (in charge: Regionalforstamt Rhein-Sieg-Erft): 12 %".
fn state_forest_line(lang: &Lang, s: &Share<StateForestEntry>) -> String {
    let f = &s.item;
    let name = match &f.office {
        Some(office) => format!(
            "{} ({})",
            md(&f.owner),
            t(
                lang,
                "permits-state-forest-office",
                &[("office", arg(md(office)))]
            )
        ),
        None => md(&f.owner),
    };
    format!(
        "- {}",
        t(
            lang,
            "permits-share-line",
            &[
                ("name", arg(name)),
                ("share", arg(share_text(lang, s.percent)))
            ],
        )
    )
}

/// "„Baursberg“, Schutzzone III: 12 %".
fn water_line(lang: &Lang, s: &Share<WaterProtectionEntry>) -> String {
    let w = &s.item;
    let mut name = match &w.name {
        Some(name) => t(lang, "permits-quoted", &[("text", arg(md(name)))]),
        None => t(lang, "permits-osm-unnamed", &[]),
    };
    if let Some(zone) = &w.zone {
        name = format!(
            "{name}, {}",
            t(lang, "permits-water-zone", &[("zone", arg(md(zone)))])
        );
    }
    if let Some(authority) = &w.authority {
        let in_charge = t(
            lang,
            "permits-state-forest-office",
            &[("office", arg(md(authority)))],
        );
        name = format!("{name} ({in_charge})");
    }
    format!(
        "- {}",
        t(
            lang,
            "permits-share-line",
            &[
                ("name", arg(name)),
                ("share", arg(share_text(lang, s.percent)))
            ],
        )
    )
}

/// "Erholungswald (von hoher Bedeutung): 30 %".
fn forest_function_line(lang: &Lang, s: &Share<ForestFunctionEntry>) -> String {
    let f = &s.item;
    let mut name = t(
        lang,
        "permits-forest-function-kind",
        &[("kind", arg(serde_name(f.kind)))],
    );
    if let Some(detail) = &f.name {
        name = format!("{name} ({})", md(detail));
    }
    format!(
        "- {}",
        t(
            lang,
            "permits-share-line",
            &[
                ("name", arg(name)),
                ("share", arg(share_text(lang, s.percent)))
            ],
        )
    )
}

fn object_kind(lang: &Lang, kind: ProtectedObjectKind) -> String {
    t(
        lang,
        "permits-object-kind",
        &[("kind", arg(serde_name(kind)))],
    )
}

fn object_line(lang: &Lang, o: &ProtectedObjectEntry) -> String {
    let mut text = object_kind(lang, o.kind);
    if let Some(name) = o.name.as_deref().filter(|n| !n.trim().is_empty()) {
        text = format!(
            "{text} {}",
            t(lang, "permits-quoted", &[("text", arg(md(name)))])
        );
    }
    match o.percent {
        Some(percent) => format!("- {text}, {}", share_text(lang, percent)),
        None if o.count > 1 => format!(
            "- {text}, {}",
            t(lang, "permits-object-count", &[("count", arg(o.count))])
        ),
        None => format!("- {text}"),
    }
}

/// The sections of one regional part; a section whose source was not read is left out.
/// The texts of a register of monuments without positions (ADR 0184, ADR 0190).
struct RegisterIds {
    heading: &'static str,
    none: &'static str,
    total: &'static str,
    left: &'static str,
}

const REGISTER_MONUMENT_IDS: RegisterIds = RegisterIds {
    heading: "permits-section-register-monuments",
    none: "permits-none-register-monuments",
    total: "permits-register-monuments-total",
    left: "permits-register-monuments-left",
};

const REGISTER_ARCHAEOLOGY_IDS: RegisterIds = RegisterIds {
    heading: "permits-section-register-archaeology",
    none: "permits-none-register-archaeology",
    total: "permits-register-archaeology-total",
    left: "permits-register-archaeology-left",
};

/// The list of the names of a register and the sentence on the monuments left without a name
/// line, each when there is something to say.
fn register_names(lang: &Lang, register: &RegisterMonuments, left_id: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let lines: Vec<String> = register
        .names
        .iter()
        .map(|n| {
            format!(
                "- {}",
                t(
                    lang,
                    "permits-count-line",
                    &[("name", arg(md(&n.name))), ("count", arg(n.count))],
                )
            )
        })
        .collect();
    if !lines.is_empty() {
        blocks.push(lines.join("\n"));
    }
    if register.left > 0 {
        blocks.push(t(lang, left_id, &[("count", arg(register.left))]));
    }
    blocks
}

fn regional_blocks(lang: &Lang, part: &RegionalNotes) -> Vec<String> {
    // The sources that fill a section, by their labels in order; the first source of the
    // adapter when none names it.
    let section_label = |section: PermitSection| {
        let mut labels: Vec<String> = Vec::new();
        for s in part
            .sources
            .iter()
            .filter(|s| s.source.sections.contains(&section))
        {
            let label = md(words(lang, &s.source.label));
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        if labels.is_empty() {
            regional_label(lang, part)
        } else {
            labels.join(" / ")
        }
    };
    // The sources of a section that were not read, by name.
    let unread = |section: PermitSection| {
        let names: Vec<String> = part
            .sources
            .iter()
            .filter(|s| s.source.sections.contains(&section) && s.status.state != "read")
            .map(|s| md(&regional_name(lang, s)))
            .collect();
        names.join(", ")
    };
    let title = |section: PermitSection, id: &str| {
        let source = section_label(section);
        format!("## {}", t(lang, id, &[("source", arg(&source))]))
    };
    // A section some of whose sources were read names the others below its heading: it may
    // lack their entries (ADR 0120, addendum).
    let heading = |section: PermitSection, id: &str| {
        let missing = unread(section);
        if missing.is_empty() {
            return title(section, id);
        }
        format!(
            "{}\n\n{}",
            title(section, id),
            t(
                lang,
                "permits-section-incomplete",
                &[("source", arg(&missing))]
            )
        )
    };
    // Sources asked at points cannot say that a section is empty (ADR 0139); one source with
    // areas for it can (ADR 0142).
    let sampled = |section: PermitSection| {
        let mut filling = part
            .sources
            .iter()
            .filter(|s| s.source.sections.contains(&section))
            .peekable();
        filling.peek().is_some() && filling.all(|s| s.source.sampled)
    };
    let none = |section: PermitSection, id: &str| {
        let id = if sampled(section) {
            "permits-none-sampled"
        } else {
            id
        };
        t(lang, id, &[("source", arg(section_label(section)))])
    };
    let mut blocks = Vec::new();
    if let Some(units) = &part.admin_units {
        blocks.push(heading(
            PermitSection::AdminUnits,
            "permits-section-admin-units",
        ));
        if units.is_empty() {
            blocks.push(none(PermitSection::AdminUnits, "permits-none-admin-units"));
        } else {
            blocks.extend(with_edge(
                lang,
                units,
                |s| admin_unit_line(lang, &part.adapter, s),
                None,
            ));
        }
    }
    if let Some(districts) = &part.districts {
        blocks.push(heading(
            PermitSection::Districts,
            "permits-section-districts",
        ));
        if districts.is_empty() {
            blocks.push(none(PermitSection::Districts, "permits-none-districts"));
        } else {
            blocks.extend(with_edge(
                lang,
                districts,
                |s| {
                    format!(
                        "- {}",
                        t(
                            lang,
                            "permits-share-line",
                            &[
                                ("name", arg(md(&s.item.name))),
                                ("share", arg(share_text(lang, s.percent))),
                            ],
                        )
                    )
                },
                None,
            ));
        }
    }
    if let Some(green) = &part.green_spaces {
        blocks.push(heading(
            PermitSection::GreenSpaces,
            "permits-section-green-spaces",
        ));
        if green.entries.is_empty() {
            blocks.push(none(
                PermitSection::GreenSpaces,
                "permits-none-green-spaces",
            ));
        } else {
            blocks.extend(with_edge(
                lang,
                &green.entries,
                |s| green_space_line(lang, s),
                None,
            ));
        }
        blocks.push(match green.playgrounds {
            0 => t(lang, "permits-playgrounds-none", &[]),
            1 => t(lang, "permits-playgrounds-one", &[]),
            n => t(lang, "permits-playgrounds-many", &[("count", arg(n))]),
        });
    }
    if let Some(owners) = &part.owners {
        blocks.push(heading(PermitSection::Owners, "permits-section-owners"));
        if owners.is_empty() {
            blocks.push(none(PermitSection::Owners, "permits-none-owners"));
        } else {
            let lines: Vec<String> = owners
                .iter()
                .map(|s| {
                    let name = match &s.item.owner {
                        Some(owner) => md(owner),
                        None => t(lang, "permits-owner-other", &[]),
                    };
                    format!(
                        "- {}",
                        t(
                            lang,
                            "permits-share-line",
                            &[
                                ("name", arg(name)),
                                ("share", arg(share_text(lang, s.percent))),
                            ],
                        )
                    )
                })
                .collect();
            blocks.push(lines.join("\n"));
            blocks.push(t(lang, "permits-owners-rest", &[]));
        }
    }
    if let Some(monuments) = &part.monuments {
        blocks.push(heading(
            PermitSection::Monuments,
            "permits-section-monuments",
        ));
        if monuments.total == 0 {
            blocks.push(none(PermitSection::Monuments, "permits-none-monuments"));
        } else {
            let links = monuments.groups.iter().any(|g| !g.links.is_empty());
            blocks.push(t(
                lang,
                "permits-monuments-total",
                &[
                    ("count", arg(monuments.total)),
                    ("links", arg(if links { "yes" } else { "no" })),
                ],
            ));
            let mut lines = Vec::new();
            for group in &monuments.groups {
                lines.push(format!(
                    "- {}",
                    t(
                        lang,
                        "permits-count-line",
                        &[("name", arg(md(&group.kind))), ("count", arg(group.count))],
                    )
                ));
                for url in &group.links {
                    lines.push(format!("  - {}", link(url)));
                }
            }
            blocks.push(lines.join("\n"));
            if monuments.links_left > 0 {
                blocks.push(t(
                    lang,
                    "permits-monuments-links-left",
                    &[("count", arg(monuments.links_left))],
                ));
            }
        }
    }
    for (register, section, ids) in [
        (
            &part.register_monuments,
            PermitSection::MonumentRegister,
            REGISTER_MONUMENT_IDS,
        ),
        (
            &part.register_archaeology,
            PermitSection::ArchaeologyRegister,
            REGISTER_ARCHAEOLOGY_IDS,
        ),
    ] {
        let Some(register) = register else { continue };
        blocks.push(heading(section, ids.heading));
        if register.total == 0 {
            blocks.push(none(section, ids.none));
        } else {
            blocks.push(t(lang, ids.total, &[("count", arg(register.total))]));
            blocks.extend(register_names(lang, register, ids.left));
        }
    }
    if let Some(history) = &part.register_history {
        let section = PermitSection::HistoryRegister;
        blocks.push(heading(section, "permits-section-register-history"));
        if history.in_area.total == 0 && history.nearby.total == 0 {
            blocks.push(none(section, "permits-none-register-history"));
        }
        for (register, total) in [
            (&history.in_area, "permits-register-history-in-area"),
            (&history.nearby, "permits-register-history-nearby"),
        ] {
            if register.total > 0 {
                blocks.push(t(lang, total, &[("count", arg(register.total))]));
                blocks.extend(register_names(
                    lang,
                    register,
                    "permits-register-history-left",
                ));
            }
        }
    }
    if let Some(objects) = &part.protected_objects {
        blocks.push(heading(
            PermitSection::ProtectedObjects,
            "permits-section-protected-objects",
        ));
        if objects.is_empty() {
            blocks.push(none(
                PermitSection::ProtectedObjects,
                "permits-none-protected-objects",
            ));
        } else {
            let lines: Vec<String> = objects.iter().map(|o| object_line(lang, o)).collect();
            blocks.push(lines.join("\n"));
            let mut citations: Vec<&str> = Vec::new();
            for c in objects.iter().filter_map(|o| o.citation.as_deref()) {
                if !citations.contains(&c) {
                    citations.push(c);
                }
            }
            if !citations.is_empty() {
                blocks.push(t(lang, "permits-object-citations", &[]));
                // An act given as the address of its text is a link (ADR 0146).
                let lines: Vec<String> =
                    citations.iter().map(|c| format!("- {}", link(c))).collect();
                blocks.push(lines.join("\n"));
            }
        }
    }
    if let Some(units) = &part.forest_units {
        blocks.push(heading(
            PermitSection::ForestUnits,
            "permits-section-forest-units",
        ));
        if units.is_empty() {
            blocks.push(none(
                PermitSection::ForestUnits,
                "permits-none-forest-units",
            ));
        } else {
            blocks.extend(with_edge(lang, units, |s| forest_unit_line(lang, s), None));
            blocks.push(t(lang, "permits-forest-units-reach", &[]));
        }
    }
    if let Some(water) = &part.water_protection {
        blocks.push(heading(
            PermitSection::WaterProtection,
            "permits-section-water-protection",
        ));
        if water.is_empty() {
            blocks.push(none(
                PermitSection::WaterProtection,
                "permits-none-water-protection",
            ));
        } else {
            blocks.extend(with_edge(lang, water, |s| water_line(lang, s), None));
        }
    }
    if let Some(functions) = &part.forest_functions {
        blocks.push(heading(
            PermitSection::ForestFunctions,
            "permits-section-forest-functions",
        ));
        if functions.is_empty() {
            blocks.push(none(
                PermitSection::ForestFunctions,
                "permits-none-forest-functions",
            ));
        } else {
            blocks.extend(with_edge(
                lang,
                functions,
                |s| forest_function_line(lang, s),
                None,
            ));
        }
    }
    if let Some(forest) = &part.state_forest {
        blocks.push(heading(
            PermitSection::StateForest,
            "permits-section-state-forest",
        ));
        if forest.is_empty() {
            blocks.push(none(
                PermitSection::StateForest,
                "permits-none-state-forest",
            ));
        } else {
            blocks.extend(with_edge(
                lang,
                forest,
                |s| state_forest_line(lang, s),
                None,
            ));
        }
    }
    // A section none of whose sources was read: its heading, and the sentence in place of its
    // entries.
    for (section, id, present) in [
        (
            PermitSection::AdminUnits,
            "permits-section-admin-units",
            part.admin_units.is_some(),
        ),
        (
            PermitSection::Districts,
            "permits-section-districts",
            part.districts.is_some(),
        ),
        (
            PermitSection::GreenSpaces,
            "permits-section-green-spaces",
            part.green_spaces.is_some(),
        ),
        (
            PermitSection::Owners,
            "permits-section-owners",
            part.owners.is_some(),
        ),
        (
            PermitSection::Monuments,
            "permits-section-monuments",
            part.monuments.is_some(),
        ),
        (
            PermitSection::MonumentRegister,
            REGISTER_MONUMENT_IDS.heading,
            part.register_monuments.is_some(),
        ),
        (
            PermitSection::ArchaeologyRegister,
            REGISTER_ARCHAEOLOGY_IDS.heading,
            part.register_archaeology.is_some(),
        ),
        (
            PermitSection::HistoryRegister,
            "permits-section-register-history",
            part.register_history.is_some(),
        ),
        (
            PermitSection::ProtectedObjects,
            "permits-section-protected-objects",
            part.protected_objects.is_some(),
        ),
        (
            PermitSection::ForestUnits,
            "permits-section-forest-units",
            part.forest_units.is_some(),
        ),
        (
            PermitSection::WaterProtection,
            "permits-section-water-protection",
            part.water_protection.is_some(),
        ),
        (
            PermitSection::ForestFunctions,
            "permits-section-forest-functions",
            part.forest_functions.is_some(),
        ),
        (
            PermitSection::StateForest,
            "permits-section-state-forest",
            part.state_forest.is_some(),
        ),
    ] {
        let missing = unread(section);
        if !present && !missing.is_empty() {
            blocks.push(title(section, id));
            blocks.push(t(
                lang,
                "permits-section-not-read",
                &[("source", arg(&missing))],
            ));
        }
    }
    for (source, gaps) in part
        .sources
        .iter()
        .filter_map(|s| Some((&s.source, s.source.gaps.as_ref()?)))
    {
        let label = md(words(lang, &source.label));
        blocks.push(t(
            lang,
            "permits-gaps",
            &[
                ("source", arg(&label)),
                ("gaps", arg(md(words(lang, gaps)))),
            ],
        ));
    }
    for sampled in part.sources.iter().filter(|s| s.source.sampled) {
        let label = md(words(lang, &sampled.source.label));
        blocks.push(t(lang, "permits-sampled", &[("source", arg(&label))]));
    }
    blocks
}

/// The notes as Markdown in `lang`. The disclaimer is the first paragraph after the title.
pub fn render_markdown(notes: &PermitNotes, lang: &Lang) -> String {
    let heading = |id: &str| format!("## {}", t(lang, id, &[]));
    let kind = notes.map_kind.name();
    // Notes of a region without the German national sources (Poland, ADR 0175) have no status
    // for VG250 and the BfN: they name neither, nor the German units, authorities and roads.
    let national = status(notes, "vg250").is_some();
    let mut blocks = vec![
        format!("# {}", t(lang, "permits-title", &[])),
        t(
            lang,
            if national {
                "permits-disclaimer"
            } else {
                "permits-disclaimer-regional"
            },
            &[],
        ),
    ];
    if national {
        blocks.push(t(lang, "permits-bfn-merge", &[]));
    }
    blocks.push(t(
        lang,
        "permits-created",
        &[
            ("date", arg(notes.created)),
            ("kind", arg(kind)),
            ("area", arg(decimal(lang, notes.area_m2 / 10_000.0, 1))),
        ],
    ));

    if national {
        blocks.push(heading("permits-section-admin"));
        if !was_read(notes, "vg250") {
            blocks.push(not_read(lang, "vg250"));
        } else if notes.admin.is_empty() {
            blocks.push(t(lang, "permits-none-admin", &[]));
        } else {
            blocks.extend(with_edge(
                lang,
                &notes.admin,
                |s| admin_line(lang, s),
                Some(t(lang, "permits-at-edge-generalised", &[])),
            ));
        }
    }

    for part in &notes.regional {
        blocks.extend(regional_blocks(lang, part));
    }

    if national {
        blocks.push(heading("permits-section-protected"));
        if !was_read(notes, "bfn") {
            blocks.push(not_read(lang, "bfn"));
        } else if notes.protected.is_empty() {
            blocks.push(t(lang, "permits-none-protected", &[]));
        } else {
            blocks.extend(with_edge(
                lang,
                &notes.protected,
                |s| protected_lines(lang, s),
                None,
            ));
        }
    }

    let osm = was_read(notes, "osm");
    if national {
        blocks.push(heading("permits-section-osm-protected"));
        if !osm {
            blocks.push(not_read(lang, "osm"));
        } else {
            if notes.osm_protected.is_empty() {
                blocks.push(t(lang, "permits-none-osm-protected", &[]));
            } else {
                blocks.extend(with_edge(
                    lang,
                    &notes.osm_protected,
                    |s| osm_lines(lang, s),
                    None,
                ));
            }
            blocks.push(t(lang, "permits-osm-boundary-gap", &[]));
        }
    }

    blocks.push(heading("permits-section-operators"));
    if !osm {
        blocks.push(not_read(lang, "osm"));
    } else {
        if notes.operators.is_empty() {
            blocks.push(t(lang, "permits-none-operators", &[]));
        } else {
            let lines: Vec<String> = notes
                .operators
                .iter()
                .map(|o| operator_line(lang, o))
                .collect();
            blocks.push(lines.join("\n"));
        }
    }

    // The classified roads (ADR 0133), from the same extract; their classes are German.
    if national {
        blocks.push(heading("permits-section-roads"));
        if !osm {
            blocks.push(not_read(lang, "osm"));
        } else if notes.roads.is_empty() {
            blocks.push(t(lang, "permits-none-roads", &[]));
        } else {
            let lines: Vec<String> = notes
                .roads
                .iter()
                .map(|r| {
                    format!(
                        "- {}",
                        t(
                            lang,
                            "permits-road-line",
                            &[
                                ("class", arg(serde_name(r.class))),
                                ("refs", arg(md(&r.refs.join(", ")))),
                            ],
                        )
                    )
                })
                .collect();
            blocks.push(lines.join("\n"));
        }
    }

    blocks.push(heading("permits-section-hints"));
    if notes.hints.is_empty() {
        blocks.push(t(lang, "permits-none-hints", &[]));
    } else {
        let lines: Vec<String> = notes
            .hints
            .iter()
            .map(|h| format!("- {}", hint_text(lang, notes, h)))
            .collect();
        blocks.push(lines.join("\n"));
    }

    blocks.push(heading("permits-section-sources"));
    blocks.push(sources_table(lang, notes));
    blocks.extend(regional_source_notes(lang, notes));

    let mut text = blocks.join("\n\n");
    text.push('\n');
    text
}

/// The `permits-*` ids this file uses: the literals of the code above the tests, and the hints
/// the engine stores.
#[cfg(test)]
fn used_ids() -> Vec<String> {
    // The scan stops at the first `#[cfg(test)]`, this function.
    let mut ids = freemapper_text::ids_in_source(include_str!("permits.rs"), &["permits-"]);
    ids.extend(
        [
            hint_key::CITY_STATE,
            hint_key::NATURE_AUTHORITY,
            hint_key::NATIONAL_PARK,
            hint_key::NSG_PATHS,
            hint_key::NATURA2000,
            hint_key::ORDER_OFFICE,
            hint_key::PARK_OPERATOR,
            hint_key::SCHOOL_OPERATOR,
            hint_key::DISTRICT_OFFICE,
            hint_key::MONUMENT_AUTHORITY,
            hint_key::MONUMENT_LOWER_AUTHORITY,
            hint_key::NATURE_OBJECT_AUTHORITY,
            hint_key::NATURE_OBJECT_LOWER_AUTHORITY,
            hint_key::BIOTOPE,
            hint_key::OWNER_SHARE,
            hint_key::OWNERS_UNKNOWN,
            hint_key::FOREST_OFFICE,
            hint_key::FOREST_OWNER,
            hint_key::STATE_FOREST,
            hint_key::WATER_PROTECTION,
            hint_key::FOREST_FUNCTION,
            hint_key::ROAD_CLASS,
            hint_key::PROTECTED_AREAS_PL,
            hint_key::FOREST_OWNER_PL,
            hint_key::GMINA_NATURE_PL,
            hint_key::GMINA_ROADS_PL,
            hint_key::GMINA_LAND_PL,
            hint_key::MONUMENT_REGISTER_PL,
            hint_key::ARCHAEOLOGY_REGISTER_PL,
            hint_key::HISTORY_REGISTER_PL,
            hint_key::PROTECTED_AREAS_CZ,
            hint_key::MONUMENTS_CZ,
            hint_key::FOREST_OWNER_CZ,
            hint_key::ROADS_CZ,
            hint_key::PROTECTED_AREAS_SE,
            hint_key::PROTECTED_AREAS_AT,
            hint_key::MONUMENTS_AT,
            hint_key::PROTECTED_AREAS_FR,
            hint_key::FOREST_FR,
            hint_key::MONUMENTS_FR,
            hint_key::COMMUNES_FR,
            hint_key::PROTECTED_AREAS_DK,
            hint_key::MONUMENTS_DK,
            hint_key::FOREST_DK,
            hint_key::PROTECTED_AREAS_BE,
            hint_key::MONUMENTS_BE,
            hint_key::FOREST_BE,
            hint_key::PROTECTED_AREAS_EE,
            hint_key::MONUMENTS_EE,
            hint_key::FOREST_EE,
            hint_key::MUNICIPALITIES_EE,
            hint_key::PROTECTED_AREAS_TN,
            hint_key::FOREST_TN,
            hint_key::MONUMENTS_TN,
            hint_key::MUNICIPALITIES_TN,
            hint_key::PROTECTED_AREAS_FI,
            hint_key::MONUMENTS_FI,
            hint_key::FOREST_FI,
            hint_key::PROTECTED_AREAS_NO,
            hint_key::MONUMENTS_NO,
            hint_key::FOREST_NO,
            hint_key::PROTECTED_AREAS_NL,
            hint_key::MONUMENTS_NL,
            hint_key::FOREST_NL,
            hint_key::MUNICIPALITIES_NL,
            hint_key::COUNCILS_GB,
            hint_key::PROTECTED_SITES_NI,
            hint_key::FOREST_NI,
            hint_key::MONUMENTS_NI,
            hint_key::PROTECTED_AREAS_CH,
            hint_key::FOREST_CH,
            hint_key::MONUMENTS_SE,
        ]
        .map(String::from),
    );
    ids.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_decimal_comma_holds_for_german_and_polish_only() {
        let lang = |code| TEXTS.parse_lang_arg(code).unwrap();
        assert_eq!(decimal(&lang("de"), 1.25, 1), "1,2");
        assert_eq!(decimal(&lang("pl"), 1.26, 1), "1,3");
        assert_eq!(decimal(&lang("en"), 1.26, 1), "1.3");
    }
    use crate::text::TEXTS;
    use chrono::NaiveDate;
    use freemapper::permits::notes::{
        AdminEntry, AdminLevel, Hint, OperatorEntry, OperatorRole, OsmEntry, ProtectedEntry,
        ProtectedKind, Share, SourceStatus, hint_key,
    };
    use freemapper::project::MapKind;

    fn de() -> Lang {
        TEXTS.parse_lang_arg("de").unwrap()
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    const BKG: &str = "© BKG (2026) dl-de/by-2-0, Datenquellen: \
        https://sg.geodatenzentrum.de/web_public/gdz/datenquellen/datenquellen_vg_nuts.pdf";
    const BFN: &str = "© Bundesamt für Naturschutz (BfN) (2026), Schutzgebiete in Deutschland; \
        Nutzungsbestimmungen für die Bereitstellung von Geodaten des Bundes (GeoNutzV). Nicht für \
        Planungszwecke geeignet.";
    const OSM: &str = "© OpenStreetMap contributors, ODbL";

    fn share<T>(item: T, percent: f64) -> Share<T> {
        Share {
            item,
            percent,
            at_edge: percent < 0.5,
        }
    }

    fn admin(level: AdminLevel, kind: &str, name: &str, percent: f64) -> Share<AdminEntry> {
        share(
            AdminEntry {
                level,
                name: name.into(),
                kind: kind.into(),
                ags: String::new(),
                ars: String::new(),
            },
            percent,
        )
    }

    fn protected(kind: ProtectedKind, name: &str, percent: f64) -> Share<ProtectedEntry> {
        share(
            ProtectedEntry {
                kind,
                name: name.into(),
                legal_date: None,
                legal_title: None,
                legal_link: None,
                site_link: None,
                year: Some(2024),
            },
            percent,
        )
    }

    fn hint(key: &str, args: &[(&str, &str)]) -> Hint {
        Hint {
            key: key.into(),
            args: args
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    fn source(id: &str, fetched: NaiveDate, credit: &str) -> SourceStatus {
        SourceStatus {
            id: id.into(),
            state: "read".into(),
            fetched: Some(fetched),
            reason: None,
            credit: Some(credit.into()),
        }
    }

    /// A sprint map at Buckow (Märkische Schweiz): every section has entries, one Gemeinde
    /// only touches the edge.
    pub(crate) fn buckow() -> PermitNotes {
        let mut nsg = protected(ProtectedKind::Naturschutzgebiet, "Buckower Kessel", 42.4);
        nsg.item.legal_date = Some(date(1966, 8, 1));
        nsg.item.legal_title =
            Some("Verordnung über das Naturschutzgebiet „Buckower Kessel“".into());
        nsg.item.legal_link =
            Some("https://bravors.brandenburg.de/verordnungen/nsg_buckower_kessel".into());
        PermitNotes {
            schema: 1,
            created: date(2026, 11, 13),
            map_kind: MapKind::Sprint,
            area_m2: 412_345.0,
            admin: vec![
                admin(AdminLevel::Land, "Land", "Brandenburg", 100.0),
                admin(AdminLevel::Kreis, "Landkreis", "Märkisch-Oderland", 100.0),
                admin(
                    AdminLevel::Verwaltungsgemeinschaft,
                    "Amt",
                    "Märkische Schweiz",
                    100.0,
                ),
                admin(
                    AdminLevel::Gemeinde,
                    "Stadt",
                    "Buckow (Märkische Schweiz)",
                    99.7,
                ),
                admin(AdminLevel::Gemeinde, "Gemeinde", "Waldsieversdorf", 0.3),
            ],
            protected: vec![
                nsg,
                protected(ProtectedKind::Ffh, "Buckower Kessel", 42.6),
                protected(
                    ProtectedKind::Landschaftsschutzgebiet,
                    "Märkische Schweiz",
                    100.0,
                ),
                protected(ProtectedKind::Naturpark, "Märkische Schweiz", 100.0),
            ],
            osm_protected: vec![share(
                OsmEntry {
                    osm_id: "way/123".into(),
                    object: "boundary=protected_area".into(),
                    name: Some("Alte Eichen".into()),
                    operator: Some("Stadt Buckow".into()),
                    protect_class: Some("4".into()),
                    protection_title: Some("Geschützter Landschaftsbestandteil".into()),
                },
                0.7,
            )],
            operators: vec![
                OperatorEntry {
                    name: "Evangelische Kirchengemeinde Buckow".into(),
                    roles: vec![OperatorRole::Owner],
                    objects: vec!["amenity=place_of_worship".into()],
                },
                OperatorEntry {
                    name: "Stadt Buckow".into(),
                    roles: vec![OperatorRole::Operator, OperatorRole::Owner],
                    objects: vec!["leisure=park".into(), "leisure=pitch".into()],
                },
            ],
            roads: Vec::new(),
            hints: vec![
                hint(
                    hint_key::NATURE_AUTHORITY,
                    &[("kreis", "Märkisch-Oderland"), ("kreisfrei", "no")],
                ),
                hint(hint_key::NSG_PATHS, &[]),
                hint(hint_key::NATURA2000, &[]),
                hint(
                    hint_key::ORDER_OFFICE,
                    &[
                        ("amt", "Amt Märkische Schweiz"),
                        ("gemeinde", "Buckow (Märkische Schweiz)"),
                    ],
                ),
                hint(hint_key::PARK_OPERATOR, &[("operator", "Stadt Buckow")]),
                hint(hint_key::OWNERS_UNKNOWN, &[]),
            ],
            sources: vec![
                source("vg250", date(2026, 11, 13), BKG),
                source("bfn", date(2026, 11, 13), BFN),
                source("osm", date(2026, 11, 6), OSM),
            ],
            regional: Vec::new(),
        }
    }

    /// The live answer for Sanssouci (Task 5): Potsdam, no protected area, the SPSG.
    pub(crate) fn sanssouci() -> PermitNotes {
        PermitNotes {
            schema: 1,
            created: date(2026, 11, 13),
            map_kind: MapKind::Sprint,
            area_m2: 1_032_000.0,
            admin: vec![
                admin(AdminLevel::Land, "Land", "Brandenburg", 100.0),
                admin(AdminLevel::Kreis, "Kreisfreie Stadt", "Potsdam", 100.0),
                admin(AdminLevel::Gemeinde, "Stadt", "Potsdam", 100.0),
            ],
            protected: vec![],
            osm_protected: vec![],
            operators: vec![OperatorEntry {
                name: "Stiftung Preußische Schlösser und Gärten Berlin-Brandenburg".into(),
                roles: vec![OperatorRole::Operator],
                objects: vec!["historic=building".into(), "leisure=park".into()],
            }],
            roads: Vec::new(),
            hints: vec![
                hint(hint_key::ORDER_OFFICE, &[("gemeinde", "Potsdam")]),
                hint(
                    hint_key::PARK_OPERATOR,
                    &[(
                        "operator",
                        "Stiftung Preußische Schlösser und Gärten Berlin-Brandenburg",
                    )],
                ),
                hint(hint_key::OWNERS_UNKNOWN, &[]),
            ],
            sources: vec![
                source("vg250", date(2026, 11, 13), BKG),
                source("bfn", date(2026, 11, 13), BFN),
                source("osm", date(2026, 11, 6), OSM),
            ],
            regional: Vec::new(),
        }
    }

    const LICENCE: &str = "Für die Nutzung der Daten ist die Datenlizenz Deutschland - Zero - \
        Version 2.0 anzuwenden. Die Lizenz ist über https://www.govdata.de/dl-de/zero-2-0 abrufbar.";
    const ANALOGUE: &str = "Nur diese amtlichen analogen Karten sind rechtsverbindlich.";

    fn regional_status(key: &str, what: &str, note: Option<&str>) -> RegionalStatus {
        RegionalStatus {
            source: freemapper::permits::regional::RegionalSource {
                key: key.into(),
                label: Words {
                    en: "Geoportal Berlin".into(),
                    de: "Geoportal Berlin".into(),
                },
                what: Words {
                    en: what.into(),
                    de: what.into(),
                },
                credit: LICENCE.into(),
                note: note.map(str::to_string),
                sampled: false,
                gaps: None,
                sections: Vec::new(),
                offices: None,
                country: None,
            },
            status: SourceStatus {
                id: key.into(),
                ..source(key, date(2026, 11, 13), LICENCE)
            },
        }
    }

    /// A sprint map at the Viktoriapark, Berlin, as the fixtures of the Geoportal Berlin give
    /// it: two Bezirke, the park, land of the Land Berlin and of the Bund, monuments and trees.
    pub(crate) fn viktoriapark() -> PermitNotes {
        use freemapper::permits::regional::{
            DistrictEntry, GreenSpaces, MonumentGroup, Monuments, OwnerEntry,
        };
        let green = |name: &str, district: &str, percent: f64| {
            share(
                GreenSpaceEntry {
                    name: name.into(),
                    district: Some(district.into()),
                    dedication: Some("gewidmet".into()),
                },
                percent,
            )
        };
        let tree = |name: &str, count: usize| ProtectedObjectEntry {
            kind: ProtectedObjectKind::NaturalMonument,
            name: Some(name.into()),
            citation: Some(
                "Verordnung zum Schutz von Naturdenkmalen in Berlin vom 20.05.2021 (GVBl.S. 536)"
                    .into(),
            ),
            count,
            percent: None,
            at_edge: false,
        };
        let links = |n: usize, from: u32| -> Vec<String> {
            (0..n as u32)
                .map(|i| {
                    format!(
                        "https://denkmaldatenbank.berlin.de/daobj.php?obj_dok_nr={:08}",
                        9_030_000 + from + i
                    )
                })
                .collect()
        };
        PermitNotes {
            schema: 1,
            created: date(2026, 11, 13),
            map_kind: MapKind::Sprint,
            area_m2: 664_000.0,
            admin: vec![
                admin(AdminLevel::Land, "Land", "Berlin", 100.0),
                admin(AdminLevel::Kreis, "Kreisfreie Stadt", "Berlin", 100.0),
                admin(AdminLevel::Gemeinde, "Stadt", "Berlin", 100.0),
            ],
            protected: vec![],
            osm_protected: vec![],
            operators: vec![],
            roads: Vec::new(),
            hints: vec![
                hint(
                    hint_key::DISTRICT_OFFICE,
                    &[("district", "Friedrichshain-Kreuzberg")],
                ),
                hint(
                    hint_key::DISTRICT_OFFICE,
                    &[("district", "Tempelhof-Schöneberg")],
                ),
                hint(
                    hint_key::MONUMENT_AUTHORITY,
                    &[("district", "Friedrichshain-Kreuzberg")],
                ),
                hint(
                    hint_key::NATURE_OBJECT_AUTHORITY,
                    &[("district", "Friedrichshain-Kreuzberg")],
                ),
                hint(
                    hint_key::OWNER_SHARE,
                    &[("owner", "Land Berlin"), ("percent", "41.3")],
                ),
                hint(
                    hint_key::OWNER_SHARE,
                    &[("owner", "Bundesrepublik Deutschland"), ("percent", "0.4")],
                ),
                hint(hint_key::OWNERS_UNKNOWN, &[("rest", "yes")]),
            ],
            sources: vec![
                source("vg250", date(2026, 11, 13), BKG),
                source("bfn", date(2026, 11, 13), BFN),
                source("osm", date(2026, 11, 6), OSM),
            ],
            regional: vec![RegionalNotes {
                adapter: "berlin".into(),
                districts: Some(vec![
                    share(
                        DistrictEntry {
                            name: "Friedrichshain-Kreuzberg".into(),
                        },
                        86.0,
                    ),
                    share(
                        DistrictEntry {
                            name: "Tempelhof-Schöneberg".into(),
                        },
                        14.0,
                    ),
                ]),
                green_spaces: Some(GreenSpaces {
                    entries: vec![
                        green("Viktoriapark", "Friedrichshain-Kreuzberg", 18.7),
                        green("Dora-Duncker-Park", "Tempelhof-Schöneberg", 3.1),
                        green("Mehringdamm 90", "Friedrichshain-Kreuzberg", 0.3),
                    ],
                    playgrounds: 4,
                }),
                owners: Some(vec![
                    share(
                        OwnerEntry {
                            owner: Some("Land Berlin".into()),
                        },
                        41.3,
                    ),
                    share(
                        OwnerEntry {
                            owner: Some("Bundesrepublik Deutschland".into()),
                        },
                        0.4,
                    ),
                ]),
                monuments: Some(Monuments {
                    total: 42,
                    groups: vec![
                        MonumentGroup {
                            kind: "Baudenkmal".into(),
                            count: 29,
                            links: links(7, 0),
                        },
                        MonumentGroup {
                            kind: "Gesamtanlage".into(),
                            count: 8,
                            links: links(8, 100),
                        },
                        MonumentGroup {
                            kind: "Ensemble".into(),
                            count: 4,
                            links: links(4, 200),
                        },
                        MonumentGroup {
                            kind: "Gartendenkmal".into(),
                            count: 1,
                            links: vec![
                                "https://denkmaldatenbank.berlin.de/daobj.php?obj_dok_nr=09046157"
                                    .into(),
                            ],
                        },
                    ],
                    links_left: 22,
                }),
                protected_objects: Some(vec![
                    tree("Ahornblättrige Platane", 3),
                    tree("Amerikanischer Zürgelbaum", 3),
                    tree("Gewöhnliche Rosskastanie", 1),
                    tree("Weisse Maulbeere", 1),
                ]),
                forest_units: None,
                state_forest: None,
                water_protection: None,
                forest_functions: None,
                admin_units: None,
                register_monuments: None,
                register_archaeology: None,
                register_history: None,
                sources: vec![
                    regional_status("bezirke", "Bezirksgrenzen (ALKIS Berlin)", None),
                    regional_status("gruenanlagen", "Grünanlagenbestand", None),
                    regional_status("liegenschaftsplan", "Liegenschaftsplan", None),
                    regional_status("denkmale", "Denkmale (Denkmalkarte)", None),
                    regional_status(
                        "schutzgebiete",
                        "Schutzobjekte nach Naturschutzrecht",
                        Some(ANALOGUE),
                    ),
                ],
            }],
        }
    }

    /// A forest hint without its `office` falls back to the text for an unknown office, and no
    /// other hint takes that fallback: a state forest without an office reads "none".
    #[test]
    fn the_office_of_a_forest_hint_falls_back_per_key() {
        let notes = viktoriapark();
        let en = Lang::english();
        let text = |key: &str, args: &[(&str, &str)]| hint_text(&en, &notes, &hint(key, args));
        for key in [hint_key::FOREST_OWNER, hint_key::FOREST_OWNER_PL] {
            let unknown = text(key, &[]);
            assert!(
                unknown.contains("not name the forest office")
                    || unknown.contains("name no forest"),
                "{key}: {unknown}"
            );
            assert_eq!(unknown, text(key, &[("office", "unknown")]));
            assert_ne!(unknown, text(key, &[("office", "known")]));
        }
        let state = text(
            hint_key::STATE_FOREST,
            &[("owner", "Land X"), ("percent", "12")],
        );
        assert!(!state.contains("In charge"), "{state}");
        assert!(!state.contains("unknown"), "{state}");
        assert_eq!(
            state,
            text(
                hint_key::STATE_FOREST,
                &[("owner", "Land X"), ("percent", "12"), ("office", "none")]
            )
        );
    }

    /// A nature hint of a gmina without the gmina reads the text for "none" and leaves no
    /// placeholder behind; a hint that names its gmina does not.
    #[test]
    fn the_nature_hint_of_a_gmina_without_one_falls_back_to_none() {
        let notes = viktoriapark();
        for code in ["en", "de", "pl"] {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = |args: &[(&str, &str)]| {
                hint_text(&lang, &notes, &hint(hint_key::GMINA_NATURE_PL, args))
            };
            let bare = text(&[]);
            assert_eq!(bare, text(&[("gmina", "none")]), "{code}");
            assert!(!bare.contains("$gmina"), "{code}: {bare}");
            assert_ne!(bare, text(&[("gmina", "Słubice")]), "{code}");
        }
    }

    /// A section one of whose sources was not read keeps its entries and names that source; a
    /// section none of whose sources was read says so in its place (ADR 0120, addendum).
    #[test]
    fn a_section_names_the_source_that_was_not_read() {
        let down = |mut status: RegionalStatus, section: PermitSection| {
            status.source.sections = vec![section];
            status.status.state = "unreachable".into();
            status.status.fetched = None;
            status.status.reason = Some("timed out".into());
            status
        };
        let mut notes = viktoriapark();
        let part = &mut notes.regional[0];
        for source in &mut part.sources {
            source.source.sections = match source.source.key.as_str() {
                "schutzgebiete" => vec![PermitSection::ProtectedObjects],
                "denkmale" => vec![PermitSection::Monuments],
                _ => Vec::new(),
            };
        }
        let whole = render_markdown(&notes, &de());
        assert!(!whole.contains("unvollständig"), "{whole}");

        let part = &mut notes.regional[0];
        part.sources.push(down(
            regional_status("wald", "Wald des Landes", None),
            PermitSection::ProtectedObjects,
        ));
        let monuments = part
            .sources
            .iter()
            .position(|s| s.source.key == "denkmale")
            .unwrap();
        part.sources[monuments] = down(part.sources[monuments].clone(), PermitSection::Monuments);
        part.monuments = None;
        let text = render_markdown(&notes, &de());
        // The trees of the source that was read stay, and the section names the other one.
        assert!(text.contains("Ahornblättrige Platane"), "{text}");
        assert!(
            text.contains(
                "Die Daten von Geoportal Berlin: Wald des Landes wurden nicht gelesen. Der \
                 Abschnitt kann deshalb unvollständig sein."
            ),
            "{text}"
        );
        // The monuments have a heading and the sentence in place of their entries.
        assert!(text.contains("## Denkmale (Geoportal Berlin)"), "{text}");
        assert!(
            text.contains(
                "Die Daten von Geoportal Berlin: Denkmale (Denkmalkarte) wurden nicht gelesen."
            ),
            "{text}"
        );
        let english = render_markdown(&notes, &Lang::english());
        assert!(
            english.contains(
                "The data of Geoportal Berlin: Wald des Landes were not read, so this section may \
                 lack entries."
            ),
            "{english}"
        );
    }

    #[test]
    fn polish_notes_leave_out_the_german_sections_and_names() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_PL, &[]),
            hint(hint_key::FOREST_OWNER_PL, &[("office", "unknown")]),
        ];
        for lang in [de(), Lang::english()] {
            let text = render_markdown(&notes, &lang);
            for forbidden in [
                "VG250",
                "BfN",
                "Bundesamt für Naturschutz",
                "Bezirk",
                "Gemeinde",
                "Kreis",
                "Grundbuchamt",
                "Ordnungsamt",
            ] {
                assert!(!text.contains(forbidden), "{forbidden}\n{text}");
            }
        }
        let text = render_markdown(&notes, &Lang::english());
        assert!(text.contains("Regional Directorate for Environmental Protection"));
        assert!(text.contains("State Forests"), "{text}");
    }

    /// The hints that name the gmina fill its name in every language, and the nature hint reads
    /// on without one (ADR 0183).
    #[test]
    fn the_gmina_hints_name_the_gmina_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        let gmina = [("gmina", "gmina miejska Słubice")];
        for code in [
            "en", "de", "pl", "cs", "da", "es", "et", "fi", "fr", "hu", "it", "lt", "lv", "nb",
            "nl", "pt", "ru", "sk", "sl", "sv", "uk",
        ] {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            for key in [
                hint_key::GMINA_NATURE_PL,
                hint_key::GMINA_ROADS_PL,
                hint_key::GMINA_LAND_PL,
            ] {
                notes.hints = vec![hint(key, &gmina)];
                let text = render_markdown(&notes, &lang);
                assert!(text.contains("Słubice"), "{code} {key}\n{text}");
                assert!(!text.contains("{ $"), "{code} {key}\n{text}");
            }
            notes.hints = vec![hint(hint_key::MONUMENT_REGISTER_PL, &[])];
            let text = render_markdown(&notes, &lang);
            assert!(
                !text.contains("{ $") && text.contains("36"),
                "{code}\n{text}"
            );
            notes.hints = vec![hint(hint_key::ARCHAEOLOGY_REGISTER_PL, &[])];
            let text = render_markdown(&notes, &lang);
            assert!(
                !text.contains("{ $") && text.contains("36") && text.contains("zabytk"),
                "{code}\n{text}"
            );
            notes.hints = vec![hint(hint_key::HISTORY_REGISTER_PL, &[])];
            let text = render_markdown(&notes, &lang);
            assert!(
                !text.contains("{ $")
                    && text.contains("Pomnik")
                    && text.contains("15")
                    && text.contains("36"),
                "{code}\n{text}"
            );
            notes.hints = vec![hint(hint_key::GMINA_NATURE_PL, &[])];
            let text = render_markdown(&notes, &lang);
            assert!(
                !text.contains("{ $") && !text.contains("none"),
                "{code}\n{text}"
            );
        }
        notes.hints = vec![hint(hint_key::GMINA_ROADS_PL, &gmina)];
        let text = render_markdown(&notes, &Lang::english());
        assert!(text.contains("art. 65 of the Road Traffic Act"), "{text}");
        assert!(
            text.contains("starosta for powiat and gmina roads"),
            "{text}"
        );
    }

    const ALL_LANGUAGES: [&str; 21] = [
        "en", "de", "pl", "cs", "da", "es", "et", "fi", "fr", "hu", "it", "lt", "lv", "nb", "nl",
        "pt", "ru", "sk", "sl", "sv", "uk",
    ];

    /// The Czech hints quote their law in every language, fill the districts and the
    /// municipalities and read on without the districts (ADR 0201).
    #[test]
    fn the_czech_hints_quote_their_law_and_name_the_districts_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        let orp = [("orp", "ORP Broumov, ORP Náchod")];
        let roads = [
            ("gmina", "obec Adršpach, obec Teplice nad Metují"),
            ("shares", "70.0,30.0"),
            ("count", "2"),
        ];
        type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);
        let cases: [Case; 4] = [
            (hint_key::PROTECTED_AREAS_CZ, &[], "114/1992"),
            (hint_key::MONUMENTS_CZ, &orp, "20/1987"),
            (hint_key::FOREST_OWNER_CZ, &orp, "289/1995"),
            (hint_key::ROADS_CZ, &roads, "13/1997"),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            for (key, args, law) in cases {
                notes.hints = vec![hint(key, args)];
                let text = render_markdown(&notes, &lang);
                assert!(text.contains(law), "{code} {key}\n{text}");
                assert!(
                    !text.contains("{ $") && !text.contains('$'),
                    "{code} {key}\n{text}"
                );
                assert!(text.contains("§"), "{code} {key}\n{text}");
            }
            // The districts are named where the hint has them, and the hint reads on without.
            for key in [hint_key::MONUMENTS_CZ, hint_key::FOREST_OWNER_CZ] {
                notes.hints = vec![hint(key, &orp)];
                let with = render_markdown(&notes, &lang);
                assert!(
                    with.contains("ORP Broumov, ORP Náchod"),
                    "{code} {key}\n{with}"
                );
                notes.hints = vec![hint(key, &[])];
                let without = render_markdown(&notes, &lang);
                assert!(!without.contains("ORP"), "{code} {key}\n{without}");
                assert!(!without.contains("none"), "{code} {key}\n{without}");
                // No placeholder is left over where the districts are missing.
                assert!(
                    !without.contains('$') && !without.contains("()"),
                    "{code} {key}\n{without}"
                );
                assert_ne!(with, without, "{code} {key}");
            }
            // Both municipalities come with their share.
            notes.hints = vec![hint(hint_key::ROADS_CZ, &roads)];
            let text = render_markdown(&notes, &lang);
            let first = format!("obec Adršpach ({})", share_text(&lang, 70.0));
            let second = format!("obec Teplice nad Metují ({})", share_text(&lang, 30.0));
            assert!(
                text.contains(&first) && text.contains(&second),
                "{code}\n{text}"
            );
        }
        notes.hints = vec![hint(hint_key::FOREST_OWNER_CZ, &orp)];
        let text = render_markdown(&notes, &Lang::english());
        assert!(text.contains("§ 20 odst. 5"), "{text}");
        assert!(text.contains("30 days"), "{text}");
    }

    /// Each kind of protected object of Czechia has a label of its own in every language, with
    /// the Czech term; none falls through to the label of an area with special rules.
    #[test]
    fn every_czech_kind_has_a_label_in_every_language() {
        let terms = [
            (ProtectedObjectKind::NationalParkCz, "národní park"),
            (
                ProtectedObjectKind::ProtectedLandscapeAreaCz,
                "chráněná krajinná oblast",
            ),
            (
                ProtectedObjectKind::NationalNatureReserve,
                "národní přírodní rezervace",
            ),
            (
                ProtectedObjectKind::NationalNatureMonument,
                "národní přírodní památka",
            ),
            (ProtectedObjectKind::NatureReserveCz, "přírodní rezervace"),
            (ProtectedObjectKind::NatureMonumentCz, "přírodní památka"),
            (ProtectedObjectKind::ProtectiveZoneCz, "ochranné pásmo"),
            (ProtectedObjectKind::NatureZoneCz, "zóna ochrany přírody"),
            (
                ProtectedObjectKind::Natura2000HabitatsCz,
                "evropsky významná lokalita",
            ),
            (ProtectedObjectKind::Natura2000BirdsCz, "ptačí oblast"),
            (ProtectedObjectKind::MemorialTree, "památný strom"),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let fallback = object_kind(&lang, ProtectedObjectKind::SpecialRules);
            let mut seen = vec![fallback.clone()];
            for (kind, term) in terms {
                let label = object_kind(&lang, kind);
                // Czech writes its own term without a bracket, so the term is only in the
                // other languages' labels.
                if code != "cs" {
                    assert!(
                        label.to_lowercase().contains(term),
                        "{code} {kind:?}: {label}"
                    );
                }
                assert!(!seen.contains(&label), "{code} {kind:?}: {label}");
                seen.push(label);
            }
        }
    }

    /// Each kind of protected object of Sweden has a label of its own in every language, with the
    /// Swedish term; none falls through to the label of an area with special rules.
    #[test]
    fn every_swedish_kind_has_a_label_in_every_language() {
        let terms = [
            (ProtectedObjectKind::NationalParkSe, "nationalpark"),
            (ProtectedObjectKind::NatureReserveSe, "naturreservat"),
            (ProtectedObjectKind::CultureReserveSe, "kulturreservat"),
            (ProtectedObjectKind::NatureMonumentSe, "naturminne"),
            (
                ProtectedObjectKind::BiotopeProtectionSe,
                "biotopskyddsområde",
            ),
            (
                ProtectedObjectKind::AnimalPlantProtectionSe,
                "djur- och växtskyddsområde",
            ),
            (
                ProtectedObjectKind::LandscapeImageProtectionSe,
                "landskapsbildsskyddsområde",
            ),
            (
                ProtectedObjectKind::WaterProtectionAreaSe,
                "vattenskyddsområde",
            ),
            (ProtectedObjectKind::InterimBanSe, "interimistiskt förbud"),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let fallback = object_kind(&lang, ProtectedObjectKind::SpecialRules);
            let mut seen = vec![fallback];
            for (kind, term) in terms {
                let label = object_kind(&lang, kind);
                // Swedish writes its own term without a bracket.
                if code != "sv" {
                    assert!(
                        label.to_lowercase().contains(term),
                        "{code} {kind:?}: {label}"
                    );
                }
                assert!(!seen.contains(&label), "{code} {kind:?}: {label}");
                seen.push(label);
            }
        }
    }

    /// The Swedish hint on monuments quotes the Heritage Conservation Act in every language.
    #[test]
    fn the_swedish_monument_hint_quotes_the_heritage_conservation_act_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![hint(hint_key::MONUMENTS_SE, &[])];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            for needle in [
                "1988:950",
                "2 kap. 6 §",
                "2 kap. 2 § ",
                "fornlämningsområde",
            ] {
                assert!(text.contains(needle), "{code} {needle}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
        }
    }

    /// The Swedish hint quotes the Environmental Code in every language and leaves no placeholder.
    #[test]
    fn the_swedish_hint_quotes_the_environmental_code_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![hint(hint_key::PROTECTED_AREAS_SE, &[])];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            assert!(text.contains("1998:808"), "{code}\n{text}");
            assert!(text.contains("7 kap. 5, 9"), "{code}\n{text}");
            assert!(text.contains("allemansrätten"), "{code}\n{text}");
            assert!(text.contains('§'), "{code}\n{text}");
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
        }
    }

    /// Each kind of protected object of Switzerland has a label of its own in every language, with
    /// the German term; none falls through to the label of an area with special rules.
    #[test]
    fn every_swiss_kind_has_a_label_in_every_language() {
        let terms = [
            (ProtectedObjectKind::NationalParkCh, "nationalpark"),
            (ProtectedObjectKind::NatureParkCh, "naturpark"),
            (ProtectedObjectKind::FederalInventoryCh, "bundesinventar"),
            (ProtectedObjectKind::GameReserveCh, "jagdbanngebiet"),
            (ProtectedObjectKind::ForestReserveCh, "waldreservat"),
            (ProtectedObjectKind::EmeraldSiteCh, "smaragd-gebiet"),
            (ProtectedObjectKind::WildlifeQuietZoneCh, "wildruhezone"),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let fallback = object_kind(&lang, ProtectedObjectKind::SpecialRules);
            let mut seen = vec![fallback];
            for (kind, term) in terms {
                let label = object_kind(&lang, kind);
                // German writes its own terms without a bracket; the others name the German term.
                if code != "de" {
                    assert!(
                        label.to_lowercase().contains(term),
                        "{code} {kind:?}: {label}"
                    );
                }
                assert!(!seen.contains(&label), "{code} {kind:?}: {label}");
                seen.push(label);
            }
        }
    }

    /// The French hints on monuments and communes name the codes and the offices in every
    /// language, give the communes and leave no placeholder.
    #[test]
    fn the_french_hints_on_monuments_and_communes_say_what_they_cover_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::MONUMENTS_FR, &[]),
            hint(
                hint_key::COMMUNES_FR,
                &[("communes", "Fontainebleau, Avon")],
            ),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            for term in [
                "Mérimée",
                "L. 632-2",
                "L. 341-1",
                "ABF",
                "UDAP",
                "Fontainebleau, Avon",
                "Code du sport",
            ] {
                assert!(text.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
        }
    }

    /// The Danish hints name the acts and the authorities in every language, leave no placeholder,
    /// and the Natura 2000 area has a label of its own in every language (ADR 0273).
    #[test]
    fn the_danish_hints_name_the_rules_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_DK, &[]),
            hint(hint_key::FOREST_DK, &[]),
            hint(hint_key::MONUMENTS_DK, &[]),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            let lower = text.to_lowercase();
            for term in [
                "naturstyrelsen",
                "museumsloven",
                "skovloven",
                "slots- og kulturstyrelsen",
            ] {
                assert!(lower.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
            let label = object_kind(&lang, ProtectedObjectKind::Natura2000Dk);
            assert!(label.contains("Natura 2000"), "{code}: {label}");
            assert_ne!(
                label,
                object_kind(&lang, ProtectedObjectKind::SpecialRules),
                "{code}"
            );
        }
    }

    /// The Finnish hints name the acts and the authorities in every language, leave no
    /// placeholder, and the two Finnish kinds have labels of their own in every language
    /// (ADR 0279).
    #[test]
    fn the_finnish_hints_name_the_rules_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_FI, &[]),
            hint(hint_key::FOREST_FI, &[]),
            hint(hint_key::MONUMENTS_FI, &[]),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            let lower = text.to_lowercase();
            for term in [
                "luonnonsuojelulaki",
                "metsähallitus",
                "muinaismuistolaki",
                "museovirasto",
                "jokamiehenoikeus",
            ] {
                assert!(lower.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
            let natura = object_kind(&lang, ProtectedObjectKind::Natura2000Fi);
            let reserve = object_kind(&lang, ProtectedObjectKind::ProtectedAreaFi);
            assert!(natura.contains("Natura 2000"), "{code}: {natura}");
            assert!(
                reserve.to_lowercase().contains("luonnonsuojelualue"),
                "{code}: {reserve}"
            );
            assert_ne!(
                natura,
                object_kind(&lang, ProtectedObjectKind::SpecialRules),
                "{code}"
            );
            assert_ne!(natura, reserve, "{code}");
        }
    }

    /// The Belgian hints name the acts and the authorities in every language, leave no
    /// placeholder, and the two Belgian kinds have labels of their own in every language
    /// (ADR 0285).
    #[test]
    fn the_belgian_hints_name_the_rules_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_BE, &[]),
            hint(hint_key::FOREST_BE, &[]),
            hint(hint_key::MONUMENTS_BE, &[]),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            let lower = text.to_lowercase();
            for term in [
                "natuur en bos",
                "bruxelles environnement",
                "dnf",
                "onroerend erfgoed",
                "urban.brussels",
                "awap",
            ] {
                assert!(lower.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
            let natura = object_kind(&lang, ProtectedObjectKind::Natura2000Be);
            let reserve = object_kind(&lang, ProtectedObjectKind::ProtectedAreaBe);
            assert!(natura.contains("Natura 2000"), "{code}: {natura}");
            assert!(
                reserve.to_lowercase().contains("natuurreservaat"),
                "{code}: {reserve}"
            );
            assert_ne!(
                natura,
                object_kind(&lang, ProtectedObjectKind::SpecialRules),
                "{code}"
            );
            assert_ne!(natura, reserve, "{code}");
        }
    }

    /// The Estonian hints name the acts and the authorities in every language, leave no
    /// placeholder, and the two Estonian kinds have labels of their own (ADR 0323).
    #[test]
    fn the_estonian_hints_name_the_rules_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_EE, &[]),
            hint(hint_key::FOREST_EE, &[]),
            hint(hint_key::MONUMENTS_EE, &[]),
            hint(
                hint_key::MUNICIPALITIES_EE,
                &[("municipalities", "Põlva vald")],
            ),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            let lower = text.to_lowercase();
            for term in [
                "looduskaitseseadus",
                "keskkonnaamet",
                "muinsuskaitseseadus",
                "muinsuskaitseamet",
                "igaüheõigus",
                "rmk",
                "põlva vald",
            ] {
                assert!(lower.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
            let natura = object_kind(&lang, ProtectedObjectKind::Natura2000Ee);
            let reserve = object_kind(&lang, ProtectedObjectKind::ProtectedAreaEe);
            assert!(natura.contains("loodusala"), "{code}: {natura}");
            assert!(
                reserve.to_lowercase().contains("kaitseala"),
                "{code}: {reserve}"
            );
            assert_ne!(natura, reserve, "{code}");
        }
    }

    /// The hints of Trentino name the acts and the authorities in every language, leave no
    /// placeholder, and the three kinds of Trentino have labels of their own (ADR 0334).
    #[test]
    fn the_hints_of_trentino_name_the_rules_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_TN, &[]),
            hint(hint_key::FOREST_TN, &[]),
            hint(hint_key::MONUMENTS_TN, &[]),
            hint(hint_key::MUNICIPALITIES_TN, &[("municipalities", "ARCO")]),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            let lower = text.to_lowercase();
            for term in [
                "11/2007",
                "42/2004",
                "soprintendenza",
                "asuc",
                "stazione forestale",
                "comune",
                "arco",
            ] {
                assert!(lower.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
            let labels = [
                ProtectedObjectKind::Natura2000It,
                ProtectedObjectKind::ParkTn,
                ProtectedObjectKind::ReserveTn,
            ]
            .map(|kind| object_kind(&lang, kind));
            assert!(labels[0].contains("ZSC"), "{code}: {labels:?}");
            assert_ne!(labels[1], labels[2], "{code}");
            assert!(labels[2] != labels[0], "{code}");
        }
    }

    /// The Norwegian hints name the acts and the authorities in every language, leave no
    /// placeholder, and the protected area has a label of its own in every language (ADR 0275).
    #[test]
    fn the_norwegian_hints_name_the_rules_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_NO, &[]),
            hint(hint_key::FOREST_NO, &[]),
            hint(hint_key::MONUMENTS_NO, &[]),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            let lower = text.to_lowercase();
            for term in [
                "naturmangfoldloven",
                "statsforvalteren",
                "kulturminneloven",
                "riksantikvaren",
                "friluftsloven",
            ] {
                assert!(lower.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
            let label = object_kind(&lang, ProtectedObjectKind::ProtectedAreaNo);
            assert!(label.contains("verneområde"), "{code}: {label}");
            assert_ne!(
                label,
                object_kind(&lang, ProtectedObjectKind::SpecialRules),
                "{code}"
            );
        }
    }

    /// The Dutch hints name the act and the permits in every language, give the municipalities and
    /// leave no placeholder; the Natura 2000 area has a label of its own in every language.
    #[test]
    fn the_dutch_hints_name_the_rules_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_NL, &[]),
            hint(hint_key::FOREST_NL, &[]),
            hint(hint_key::MONUMENTS_NL, &[]),
            hint(
                hint_key::MUNICIPALITIES_NL,
                &[("municipalities", "Utrecht, De Bilt")],
            ),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            for term in [
                "Omgevingswet",
                "omgevingsvergunning",
                "Staatsbosbeheer",
                "Utrecht, De Bilt",
                "evenementenvergunning",
            ] {
                assert!(text.contains(term), "{code} {term}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
            let label = object_kind(&lang, ProtectedObjectKind::Natura2000Nl);
            assert!(label.contains("Natura 2000"), "{code}: {label}");
            assert_ne!(
                label,
                object_kind(&lang, ProtectedObjectKind::SpecialRules),
                "{code}"
            );
        }
    }

    /// The Swiss hints quote the federal acts in every language and leave no placeholder.
    #[test]
    fn the_swiss_hints_quote_the_federal_acts_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![
            hint(hint_key::PROTECTED_AREAS_CH, &[]),
            hint(hint_key::FOREST_CH, &[]),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            // The systematic numbers of the acts (SR in German, RS in French, Italian and
            // Portuguese) stand in every language, the abbreviations of the acts do not.
            for number in ["451", "922.0", "921.0"] {
                assert!(text.contains(number), "{code} {number}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
        }
    }

    /// Each kind of protected object of Austria has a label of its own in every language, with
    /// the German term; none falls through to the label of an area with special rules.
    #[test]
    fn every_austrian_kind_has_a_label_in_every_language() {
        let terms = [
            (ProtectedObjectKind::NationalParkAt, "nationalpark"),
            (ProtectedObjectKind::NatureReserveAt, "naturschutzgebiet"),
            (
                ProtectedObjectKind::EuropeanProtectedAreaAt,
                "europaschutzgebiet",
            ),
            (
                ProtectedObjectKind::LandscapeProtectionAt,
                "landschaftsschutzgebiet",
            ),
            (
                ProtectedObjectKind::ProtectedLandscapePartAt,
                "landschaftsteil",
            ),
            (ProtectedObjectKind::NatureParkAt, "naturpark"),
            (ProtectedObjectKind::BiosphereReserveAt, "biosphärenpark"),
            (ProtectedObjectKind::OtherProtectedAreaAt, "schutzgebiet"),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let fallback = object_kind(&lang, ProtectedObjectKind::SpecialRules);
            let mut seen = vec![fallback];
            for (kind, term) in terms {
                let label = object_kind(&lang, kind);
                // German writes its own term without a bracket.
                if code != "de" {
                    assert!(
                        label.to_lowercase().contains(term),
                        "{code} {kind:?}: {label}"
                    );
                }
                assert!(!seen.contains(&label), "{code} {kind:?}: {label}");
                seen.push(label);
            }
        }
    }

    /// The Austrian hint names the state acts and the authorities in every language and leaves no
    /// placeholder.
    #[test]
    fn the_austrian_hint_names_the_state_acts_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        notes.hints = vec![hint(hint_key::PROTECTED_AREAS_AT, &[])];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let text = render_markdown(&notes, &lang);
            if code != "de" {
                assert!(text.contains("Naturschutzgesetz"), "{code}\n{text}");
                assert!(text.contains("Bezirksverwaltungsbehörde"), "{code}\n{text}");
                assert!(text.contains("Landesregierung"), "{code}\n{text}");
            }
            assert!(
                !text.contains('$') && !text.contains("{ "),
                "{code}\n{text}"
            );
        }
    }

    /// Each kind of protected object of France has a label of its own in every language, with
    /// the French term; none falls through to the label of an area with special rules.
    #[test]
    fn every_french_kind_has_a_label_in_every_language() {
        let terms = [
            (ProtectedObjectKind::NationalParkFr, "parc national"),
            (
                ProtectedObjectKind::NationalNatureReserveFr,
                "réserve naturelle nationale",
            ),
            (
                ProtectedObjectKind::RegionalNatureReserveFr,
                "réserve naturelle régionale",
            ),
            (
                ProtectedObjectKind::Natura2000HabitatsFr,
                "zone spéciale de conservation",
            ),
            (
                ProtectedObjectKind::Natura2000BirdsFr,
                "zone de protection spéciale",
            ),
            (ProtectedObjectKind::Znieff1Fr, "znieff"),
            (ProtectedObjectKind::Znieff2Fr, "znieff"),
            (
                ProtectedObjectKind::BiotopeOrderFr,
                "arrêté de protection de biotope",
            ),
            (
                ProtectedObjectKind::RegionalNatureParkFr,
                "parc naturel régional",
            ),
            (
                ProtectedObjectKind::CoastalConservatoryFr,
                "conservatoire du littoral",
            ),
            (
                ProtectedObjectKind::BiologicalReserveFr,
                "réserve biologique",
            ),
            (ProtectedObjectKind::StateForestFr, "forêt domaniale"),
            (ProtectedObjectKind::PublicForestFr, "régime forestier"),
        ];
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let fallback = object_kind(&lang, ProtectedObjectKind::SpecialRules);
            let mut seen = vec![fallback];
            for (kind, term) in terms {
                let label = object_kind(&lang, kind);
                // French writes its own terms, the other languages name the French term.
                if code != "fr" {
                    assert!(
                        label.to_lowercase().contains(term),
                        "{code} {kind:?}: {label}"
                    );
                }
                assert!(!seen.contains(&label), "{code} {kind:?}: {label}");
                seen.push(label);
            }
        }
    }

    /// The French hints on protected areas and forest name the codes and the ONF in every
    /// language, with and without a public forest, and leave no placeholder.
    #[test]
    fn the_french_hints_name_the_codes_and_the_onf_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        for public in [true, false] {
            notes.hints = vec![
                hint(hint_key::PROTECTED_AREAS_FR, &[]),
                if public {
                    hint(hint_key::FOREST_FR, &[("public", "yes")])
                } else {
                    hint(hint_key::FOREST_FR, &[])
                },
            ];
            for code in ALL_LANGUAGES {
                let lang = TEXTS.parse_lang_arg(code).unwrap();
                let text = render_markdown(&notes, &lang);
                for term in [
                    "L. 331-1",
                    "L. 332-1",
                    "R. 411-15",
                    "L. 414-4",
                    "ZNIEFF",
                    "ONF",
                ] {
                    assert!(text.contains(term), "{code} {term}\n{text}");
                }
                assert_eq!(
                    text.to_lowercase().contains("mairie"),
                    public,
                    "{code} public={public}\n{text}"
                );
                assert!(
                    !text.contains('$') && !text.contains("{ "),
                    "{code}\n{text}"
                );
            }
        }
    }

    /// The code of an administrative unit is that of RÚIAN in Czechia and the TERYT elsewhere.
    #[test]
    fn the_code_of_an_administrative_unit_names_its_register() {
        let unit = share(
            AdminUnitEntry {
                level: AdminUnitLevel::Municipality,
                name: "obec Adršpach".into(),
                code: "547786".into(),
            },
            100.0,
        );
        for code in ALL_LANGUAGES {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            let czech = admin_unit_line(&lang, "cesko", &unit);
            assert!(
                czech.contains("obec Adršpach (RÚIAN 547786)"),
                "{code}: {czech}"
            );
            let polish = admin_unit_line(&lang, "polska", &unit);
            assert!(polish.contains("(TERYT 547786)"), "{code}: {polish}");
            let dutch = admin_unit_line(&lang, "netherlands", &unit);
            assert!(dutch.contains("(CBS 547786)"), "{code}: {dutch}");
            assert!(!dutch.contains("TERYT"), "{code}: {dutch}");
            // Norway: the number of a municipality and that of a county.
            let norwegian = admin_unit_line(&lang, "norway", &unit);
            assert!(
                norwegian.contains("(kommunenr. 547786)"),
                "{code}: {norwegian}"
            );
            let county = share(
                AdminUnitEntry {
                    level: AdminUnitLevel::Region,
                    name: "Oslo".into(),
                    code: "03".into(),
                },
                100.0,
            );
            let norwegian = admin_unit_line(&lang, "norway", &county);
            assert!(
                norwegian.contains("Oslo (fylkesnr. 03)") && !norwegian.contains("TERYT"),
                "{code}: {norwegian}"
            );
            // Estonia: the code of the classification of its units, EHAK.
            let estonian = admin_unit_line(&lang, "estonia", &unit);
            assert!(
                estonian.contains("(EHAK 547786)") && !estonian.contains("TERYT"),
                "{code}: {estonian}"
            );
            // Switzerland: the BFS number of a municipality and the abbreviation of a canton.
            let swiss = admin_unit_line(&lang, "switzerland", &unit);
            assert!(swiss.contains("(BFS 547786)"), "{code}: {swiss}");
            let canton = share(
                AdminUnitEntry {
                    level: AdminUnitLevel::Region,
                    name: "Kanton: Bern".into(),
                    code: "BE".into(),
                },
                100.0,
            );
            let swiss = admin_unit_line(&lang, "switzerland", &canton);
            assert!(swiss.contains("Kanton: Bern (BE)"), "{code}: {swiss}");
            assert!(
                !swiss.contains("BFS") && !swiss.contains("TERYT"),
                "{code}: {swiss}"
            );
            // Great Britain: the code of the Office for National Statistics, for every level.
            let british = share(
                AdminUnitEntry {
                    level: AdminUnitLevel::AuthorityDistrict,
                    name: "Cardiff / Caerdydd".into(),
                    code: "W06000015".into(),
                },
                100.0,
            );
            let line = admin_unit_line(&lang, "greatbritain", &british);
            assert!(
                line.contains("Cardiff / Caerdydd (ONS W06000015)"),
                "{code}: {line}"
            );
            // Northern Ireland: the same register.
            let belfast = share(
                AdminUnitEntry {
                    level: AdminUnitLevel::AuthorityDistrict,
                    name: "Belfast".into(),
                    code: "N09000003".into(),
                },
                100.0,
            );
            let line = admin_unit_line(&lang, "northernireland", &belfast);
            assert!(line.contains("Belfast (ONS N09000003)"), "{code}: {line}");
            // France: the INSEE code of the commune, the department and the region.
            let french = admin_unit_line(&lang, "france", &unit);
            assert!(
                french.contains("obec Adršpach (INSEE 547786)"),
                "{code}: {french}"
            );
            // A district has no number, so the line holds the name only.
            let district = share(
                AdminUnitEntry {
                    level: AdminUnitLevel::County,
                    name: "Bezirk: Bern-Mittelland".into(),
                    code: String::new(),
                },
                100.0,
            );
            let swiss = admin_unit_line(&lang, "switzerland", &district);
            assert!(
                swiss.contains("Bezirk: Bern-Mittelland") && !swiss.contains("()"),
                "{code}: {swiss}"
            );
        }
    }

    /// Several gminas (ADR 0193): every language has its own plural wording, every gmina is
    /// named with its share, and a notes file from before the shares (names only) still reads.
    #[test]
    fn the_gmina_hints_read_in_the_plural_for_several_gminas_in_every_language() {
        let mut notes = viktoriapark();
        notes.admin.clear();
        notes.regional.clear();
        notes.sources.retain(|s| s.id == "osm");
        let one = [("gmina", "gmina A"), ("shares", "100.0"), ("count", "1")];
        let two = [
            ("gmina", "gmina A, gmina B"),
            ("shares", "70.0,0.4"),
            ("count", "2"),
        ];
        let names: Vec<String> = (1..=12).map(|i| format!("gmina {i:02}")).collect();
        let joined = names.join(", ");
        let shares = ["8.0"; 12].join(",");
        let twelve = [
            ("gmina", joined.as_str()),
            ("shares", shares.as_str()),
            ("count", "12"),
        ];
        for code in [
            "en", "de", "pl", "cs", "da", "es", "et", "fi", "fr", "hu", "it", "lt", "lv", "nb",
            "nl", "pt", "ru", "sk", "sl", "sv", "uk",
        ] {
            let lang = TEXTS.parse_lang_arg(code).unwrap();
            for key in [
                hint_key::GMINA_NATURE_PL,
                hint_key::GMINA_ROADS_PL,
                hint_key::GMINA_LAND_PL,
            ] {
                let render = |args: &[(&str, &str)]| hint_text(&lang, &notes, &hint(key, args));
                let single = render(&one);
                let several = render(&two);
                assert_ne!(single, several, "{code} {key}");
                assert!(single.contains("gmina A"), "{code} {key}");
                assert!(!single.contains("gmina B"), "{code} {key}");
                let listed = format!(
                    "gmina A ({}), gmina B ({})",
                    share_text(&lang, 70.0),
                    share_text(&lang, 0.4)
                );
                assert!(several.contains(&listed), "{code} {key}\n{several}");
                for text in [&single, &several] {
                    assert!(
                        !text.contains("{ $") && !text.contains("$count"),
                        "{code} {key}"
                    );
                }
                // Names only, as the notes of before: the singular text, no shares.
                let old = render(&[("gmina", "gmina A")]);
                assert!(
                    old.contains("gmina A") && !old.contains('%'),
                    "{code} {key}"
                );
                let full = format!("gmina A ({})", share_text(&lang, 100.0));
                assert_eq!(old.replace("gmina A", ""), single.replace(&full, ""));
                let all = render(&twelve);
                for name in &names {
                    assert!(
                        all.contains(&format!("{name} ({})", share_text(&lang, 8.0))),
                        "{code} {key} {name}"
                    );
                }
                assert!(all.find("gmina 01").unwrap() < all.find("gmina 12").unwrap());
            }
        }
        let en = Lang::english();
        // The singular wording needs the number: one gmina reads "the gmina", not "each".
        notes.hints = vec![hint(hint_key::GMINA_ROADS_PL, &one)];
        let text = render_markdown(&notes, &en);
        assert!(
            text.contains("of the gmina (gmina A (100%)); the manager decides"),
            "{text}"
        );
        // Shares that do not fit the names (a damaged file) are left out, the names stay.
        let odd = [
            ("gmina", "gmina A, gmina B"),
            ("shares", "70.0"),
            ("count", "2"),
        ];
        notes.hints = vec![hint(hint_key::GMINA_ROADS_PL, &odd)];
        let text = render_markdown(&notes, &en);
        assert!(
            text.contains("each of the gminas (gmina A, gmina B)"),
            "{text}"
        );
        notes.hints = vec![hint(hint_key::GMINA_ROADS_PL, &two)];
        let text = render_markdown(&notes, &en);
        assert!(
            text.contains(
                "of each of the gminas (gmina A (70%), gmina B (< 1%)); each manager decides"
            ),
            "{text}"
        );
    }

    #[test]
    fn berlin_sections_follow_the_administrative_units() {
        let text = render_markdown(&viktoriapark(), &de());
        let at = |needle: &str| {
            text.find(needle)
                .unwrap_or_else(|| panic!("{needle}\n{text}"))
        };
        assert!(at("## Verwaltung") < at("## Bezirke (Geoportal Berlin)"));
        assert!(at("## Bezirke (Geoportal Berlin)") < at("## Grünanlagen (Geoportal Berlin)"));
        assert!(at("## Denkmale (Geoportal Berlin)") < at("## Schutzgebiete (BfN)"));
        assert!(
            text.contains("- Friedrichshain-Kreuzberg: 86 %\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "- „Viktoriapark“ (Bezirk Friedrichshain-Kreuzberg; Widmung: gewidmet): 19 %\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("Im Kartengebiet liegen 4 öffentliche Spielplätze."),
            "{text}"
        );
        assert!(
            text.contains("- Land Berlin: 41 %\n- Bundesrepublik Deutschland: < 1 %\n"),
            "{text}"
        );
        assert!(text.contains("- Gartendenkmal: 1\n  - <https://denkmaldatenbank.berlin.de/daobj.php?obj_dok_nr=09046157>"), "{text}");
        assert!(text.contains("Weitere 22 Einträge"), "{text}");
        assert!(
            text.contains("- Naturdenkmal „Ahornblättrige Platane“, 3 Objekte\n"),
            "{text}"
        );
        assert_eq!(
            text.matches("Verordnung zum Schutz von Naturdenkmalen")
                .count(),
            1
        );
        // The hints name the Bezirksamt and the owners.
        assert!(
            text.contains("des Bezirksamts Friedrichshain-Kreuzberg zuständig."),
            "{text}"
        );
        assert!(
            text.contains("gehören 41 % des Kartengebiets dem Eigentümer „Land Berlin“."),
            "{text}"
        );
        assert!(
            text.contains(
                "Die Eigentümer der übrigen Flächen sind aus offenen Daten nicht bestimmbar."
            ),
            "{text}"
        );
        assert!(
            !text.contains("Den Bezirk bestimmen diese Hinweise noch nicht"),
            "{text}"
        );
    }

    /// Owners the source does not name share one line and one hint, without a name (review
    /// finding 8).
    #[test]
    fn other_public_owners_have_one_line_without_a_name() {
        use freemapper::permits::regional::OwnerEntry;
        let mut notes = viktoriapark();
        notes.regional[0]
            .owners
            .as_mut()
            .unwrap()
            .push(share(OwnerEntry { owner: None }, 2.0));
        notes.hints.insert(
            6,
            hint(
                hint_key::OWNER_SHARE,
                &[("unnamed", "yes"), ("percent", "2.0")],
            ),
        );
        let text = render_markdown(&notes, &de());
        assert!(
            text.contains(
                "- Land Berlin: 41 %\n- Bundesrepublik Deutschland: < 1 %\n- Andere öffentliche Eigentümer: 2 %\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("gehören 2 % des Kartengebiets anderen öffentlichen Eigentümern."),
            "{text}"
        );
        assert!(
            text.contains("gehören 41 % des Kartengebiets dem Eigentümer „Land Berlin“."),
            "{text}"
        );
        let text = render_markdown(&notes, &Lang::english());
        assert!(text.contains("- Other public owners: 2%\n"), "{text}");
        assert!(
            text.contains("2% of the map area belongs to other public owners."),
            "{text}"
        );
    }

    /// The forest office, its units and the state forest, and their hints on a forest map
    /// (ADR 0124).
    #[test]
    fn forest_offices_and_state_forest_are_written() {
        use freemapper::permits::regional::{ForestUnitEntry, StateForestEntry};
        let mut notes = viktoriapark();
        notes.map_kind = MapKind::Forest;
        notes.regional[0].forest_units = Some(vec![
            share(
                ForestUnitEntry {
                    administration: "Berliner Forsten".into(),
                    office: "Forstamt Grunewald".into(),
                    unit: Some("Revier Dachsberg".into()),
                },
                72.0,
            ),
            share(
                ForestUnitEntry {
                    administration: "Berliner Forsten".into(),
                    office: "Forstamt Grunewald".into(),
                    unit: None,
                },
                3.0,
            ),
        ]);
        notes.regional[0].state_forest = Some(vec![share(
            StateForestEntry {
                owner: "Land Berlin".into(),
                office: Some("Forstamt Grunewald".into()),
            },
            12.0,
        )]);
        notes.hints = vec![
            hint(
                hint_key::FOREST_OFFICE,
                &[
                    ("office", "Forstamt Grunewald"),
                    ("administration", "Berliner Forsten"),
                    ("units", "Revier Dachsberg"),
                ],
            ),
            hint(hint_key::FOREST_OWNER, &[("office", "known")]),
            hint(
                hint_key::STATE_FOREST,
                &[
                    ("owner", "Land Berlin"),
                    ("percent", "12.0"),
                    ("office", "Forstamt Grunewald"),
                ],
            ),
            hint(hint_key::FOREST_OWNER, &[]),
        ];
        let text = render_markdown(&notes, &de());
        for wanted in [
            "## Forstverwaltung (Geoportal Berlin)",
            "- Forstamt Grunewald, Revier Dachsberg (Berliner Forsten): 72 %\n- Forstamt Grunewald (Berliner Forsten): 3 %",
            "Ihr Bereich kann auch Siedlungen und Felder umfassen.",
            "## Staatswald (Geoportal Berlin)",
            "- Land Berlin (zuständig: Forstamt Grunewald): 12 %",
            "Zuständige Forstdienststelle für den Wald im Kartengebiet: Forstamt Grunewald (Berliner Forsten), Revier Dachsberg.",
            "Wem der Wald gehört, kann meist die Forstdienststelle sagen.",
            "sind 12 % des Kartengebiets Staatswald des Eigentümers „Land Berlin“. Zuständig: Forstamt Grunewald.",
            "Welche Forstdienststelle hier zuständig ist, bestimmen diese Hinweise nicht",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
        let text = render_markdown(&notes, &Lang::english());
        for wanted in [
            "## Forest administration (Geoportal Berlin)",
            "- Forstamt Grunewald, Revier Dachsberg (Berliner Forsten): 72%",
            "- Land Berlin (in charge: Forstamt Grunewald): 12%",
            "12% of the map area is state forest of the owner \"Land Berlin\". In charge: Forstamt Grunewald.",
            "These notes do not name the forest office in charge here",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
    }

    /// A source asked at points says that its shares are estimates and does not claim an
    /// empty section as fact (ADR 0139).
    #[test]
    fn a_source_asked_at_points_says_so() {
        use freemapper::permits::regional::{ForestFunctionEntry, ForestFunctionKind};
        let mut notes = viktoriapark();
        notes.regional[0].sources[0].source.sampled = true;
        notes.regional[0].sources[0].source.sections = vec![
            PermitSection::WaterProtection,
            PermitSection::ForestFunctions,
        ];
        notes.regional[0].water_protection = Some(Vec::new());
        notes.regional[0].forest_functions = Some(vec![share(
            ForestFunctionEntry {
                kind: ForestFunctionKind::Protected,
                name: Some("Bodenschutzwald".into()),
            },
            58.0,
        )]);
        let text = render_markdown(&notes, &de());
        for wanted in [
            "## Wasserschutzgebiete (Geoportal Berlin)\n\nAn den abgefragten Punkten nennt Geoportal Berlin hierzu nichts.\n\n",
            "- Bannwald oder Schutzwald (Bodenschutzwald): 58 %",
            "Geoportal Berlin gibt nur für einzelne Punkte Auskunft. freemapper hat an einem Raster von Punkten über der Karte gefragt: Die Anteile sind geschätzt, und was zwischen den Punkten liegt, kann fehlen.",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
        assert!(
            !text.contains("liegt im Kartengebiet kein Wasserschutzgebiet"),
            "{text}"
        );
        let english = render_markdown(&notes, &Lang::english());
        assert!(
            english.contains("At the points asked, Geoportal Berlin names nothing here."),
            "{english}"
        );
    }

    /// A section a source with areas fills as well says plainly that it is empty (ADR 0142).
    #[test]
    fn an_area_source_beside_one_asked_at_points_says_none() {
        let mut notes = viktoriapark();
        let mut points = notes.regional[0].sources[0].clone();
        points.source.sampled = true;
        points.source.sections = vec![PermitSection::WaterProtection];
        let mut areas = points.clone();
        areas.source.sampled = false;
        areas.source.label = Words {
            en: "Bundesanstalt für Gewässerkunde".into(),
            de: "Bundesanstalt für Gewässerkunde".into(),
        };
        notes.regional[0].sources = vec![points, areas];
        notes.regional[0].water_protection = Some(Vec::new());
        let text = render_markdown(&notes, &de());
        // Each section names the sources that fill it.
        assert!(
            text.contains("## Wasserschutzgebiete (Geoportal Berlin / Bundesanstalt für Gewässerkunde)\n\nLaut Geoportal Berlin / Bundesanstalt für Gewässerkunde liegt im Kartengebiet kein Wasserschutzgebiet."),
            "{text}"
        );
        assert!(!text.contains("An den abgefragten Punkten"), "{text}");
    }

    /// A regional credit with the year of the fetch shows the year, not the placeholder.
    #[test]
    fn a_regional_credit_names_the_year_of_the_fetch() {
        let mut notes = viktoriapark();
        let source = &mut notes.regional[0].sources[0];
        source.source.credit = "© GDI-SL ({year})".into();
        source.status.credit = Some("© GDI-SL (2026)".into());
        let text = render_markdown(&notes, &de());
        assert!(text.contains("© GDI-SL (2026)"), "{text}");
        assert!(!text.contains("{year}"), "{text}");
    }

    /// The water authority a source names stands in the line and in the hint (ADR 0143).
    #[test]
    fn the_water_authority_is_named() {
        use freemapper::permits::regional::WaterProtectionEntry;
        let mut notes = viktoriapark();
        notes.regional[0].water_protection = Some(vec![share(
            WaterProtectionEntry {
                name: Some("Ditzingen".into()),
                zone: Some("Zone IIIB".into()),
                citation: None,
                authority: Some("Landratsamt Ludwigsburg".into()),
            },
            12.0,
        )]);
        notes.hints = vec![
            hint(
                hint_key::WATER_PROTECTION,
                &[
                    ("inner", "no"),
                    ("name", "Ditzingen"),
                    ("zone", "Zone IIIB"),
                    ("authority", "Landratsamt Ludwigsburg"),
                ],
            ),
            hint(hint_key::WATER_PROTECTION, &[("inner", "unknown")]),
        ];
        let text = render_markdown(&notes, &de());
        for wanted in [
            "- „Ditzingen“, Zone IIIB (zuständig: Landratsamt Ludwigsburg): 12 %",
            "was die Verordnung erlaubt, sagt die untere Wasserbehörde (Landratsamt Ludwigsburg).",
            "In den Zonen I und II sind Veranstaltungen meist ausgeschlossen; fragen Sie die untere Wasserbehörde.",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
        let english = render_markdown(&notes, &Lang::english());
        assert!(
            english.contains("(in charge: Landratsamt Ludwigsburg)"),
            "{english}"
        );
    }

    /// The lower monument authority in words: a Landkreis with the Gemeinde, a kreisfreie
    /// Stadt itself, no Kreis at all (ADR 0144).
    #[test]
    fn the_lower_monument_authority_is_written() {
        let mut notes = viktoriapark();
        notes.hints = vec![
            hint(
                hint_key::MONUMENT_LOWER_AUTHORITY,
                &[
                    ("kreis", "Potsdam-Mittelmark"),
                    ("kreisfrei", "no"),
                    ("gemeinde", "Werder (Havel)"),
                ],
            ),
            hint(
                hint_key::MONUMENT_LOWER_AUTHORITY,
                &[("kreis", "Potsdam"), ("kreisfrei", "yes")],
            ),
            hint(hint_key::MONUMENT_LOWER_AUTHORITY, &[]),
        ];
        let text = render_markdown(&notes, &de());
        for wanted in [
            "Im Kartengebiet liegen Denkmale. Ob ein Lauf sie berührt, etwa mit einem Posten an einem Denkmal oder einer Strecke durch eine geschützte Anlage, klärt die untere Denkmalschutzbehörde, meist der Potsdam-Mittelmark; in manchen Bundesländern ist es die Gemeinde Werder (Havel).",
            "klärt die untere Denkmalschutzbehörde. Hier ist das die Stadt Potsdam selbst.",
            "klärt die untere Denkmalschutzbehörde (meist der Landkreis oder die kreisfreie Stadt, in manchen Bundesländern die Gemeinde).",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
        let english = render_markdown(&notes, &Lang::english());
        assert!(
            english.contains("the lower monument authority (untere Denkmalschutzbehörde)"),
            "{english}"
        );
    }

    /// Monuments without links do not speak of links; a source with gaps says where its data
    /// are missing (ADR 0144).
    #[test]
    fn monuments_without_links_and_a_source_with_gaps() {
        use freemapper::permits::regional::{MonumentGroup, Monuments};
        let mut notes = viktoriapark();
        notes.regional[0].sources[0].source.gaps = Some(Words {
            en: "the city of Potsdam keeps its own list".into(),
            de: "Die Stadt Potsdam führt ihre Denkmalliste selbst".into(),
        });
        notes.regional[0].monuments = Some(Monuments {
            total: 3,
            groups: vec![MonumentGroup {
                kind: "Kulturdenkmal".into(),
                count: 3,
                links: Vec::new(),
            }],
            links_left: 0,
        });
        let text = render_markdown(&notes, &de());
        assert!(
            text.contains("Denkmale ganz oder zum Teil im Kartengebiet: 3.\n"),
            "{text}"
        );
        assert!(!text.contains("Die Links führen"), "{text}");
        assert!(!text.contains("ohne Link nur gezählt"), "{text}");
        assert!(
            text.contains("Der Bestand von Geoportal Berlin ist nicht vollständig: Die Stadt Potsdam führt ihre Denkmalliste selbst."),
            "{text}"
        );
    }

    /// The two registers without positions (ADR 0184, 0190) say "none" only at a total of zero,
    /// and name the monuments left without a name line only when there are some.
    #[test]
    fn registers_say_none_at_zero_and_the_rest_only_when_there_is_one() {
        use freemapper::permits::regional::{RegisterMonumentName, RegisterMonuments};
        let register = |total: usize, left: usize| {
            Some(RegisterMonuments {
                total,
                names: vec![RegisterMonumentName {
                    name: "Kościół".into(),
                    count: 1,
                }],
                left,
            })
        };
        let render = |monuments, archaeology| {
            let mut notes = viktoriapark();
            notes.regional[0].register_monuments = monuments;
            notes.regional[0].register_archaeology = archaeology;
            render_markdown(&notes, &Lang::english())
        };
        let none_m = "no registered monument lies in the rectangle";
        let none_a = "no registered archaeological monument lies in the rectangle";
        let total_m = "Registered monuments in the rectangle around the map area: 7.";
        let total_a =
            "Registered archaeological monuments in the rectangle around the map area: 4.";
        let left = "more are only counted here, without their names.";

        // No total: the "none" sentence, no total, no names, no rest.
        let text = render(register(0, 0), register(0, 0));
        assert!(text.contains(none_m), "{text}");
        assert!(text.contains(none_a), "{text}");
        assert!(!text.contains("Registered "), "{text}");
        assert!(!text.contains("Kościół"), "{text}");
        assert!(!text.contains(left), "{text}");

        // A total with nothing left: total and names, no "none", no rest.
        let text = render(register(7, 0), register(4, 0));
        assert!(text.contains(total_m), "{text}");
        assert!(text.contains(total_a), "{text}");
        assert!(!text.contains(none_m) && !text.contains(none_a), "{text}");
        assert!(text.contains("- Kościół"), "{text}");
        assert!(!text.contains(left), "{text}");

        // The registers do not lean on each other: one with a rest, one without, and back.
        let text = render(register(7, 1), register(4, 0));
        assert_eq!(text.matches(left).count(), 1, "{text}");
        assert!(text.contains("1 more are only counted"), "{text}");
        let monuments_at = text.find(total_m).unwrap();
        let archaeology_at = text.find(total_a).unwrap();
        let left_at = text.find(left).unwrap();
        assert!(monuments_at < left_at && left_at < archaeology_at, "{text}");

        let text = render(register(7, 0), register(4, 3));
        assert_eq!(text.matches(left).count(), 1, "{text}");
        assert!(text.contains("3 more are only counted"), "{text}");
        assert!(text.find(total_a).unwrap() < text.find(left).unwrap());

        // One register absent leaves the other alone.
        let text = render(None, register(0, 0));
        assert!(text.contains(none_a) && !text.contains(none_m), "{text}");
    }

    /// The monuments of history (ADR 0191): "none" only when both lists are empty, each list with
    /// its own sentence, names and rest, and the rest sentence only when something is left.
    #[test]
    fn monuments_of_history_say_what_lies_in_the_area_and_what_only_near_it() {
        use freemapper::permits::regional::{
            RegisterHistory, RegisterMonumentName, RegisterMonuments,
        };
        let list = |total: usize, left: usize, name: &str| RegisterMonuments {
            total,
            names: if name.is_empty() {
                Vec::new()
            } else {
                vec![RegisterMonumentName {
                    name: name.into(),
                    count: total - left,
                }]
            },
            left,
        };
        let render = |in_area, nearby| {
            let mut notes = viktoriapark();
            notes.regional[0].register_history = Some(RegisterHistory { in_area, nearby });
            render_markdown(&notes, &Lang::english())
        };
        let none = "no monument of history lies in the rectangle";
        let in_area = "Monuments of history in the map area: ";
        let nearby = "Further monuments of history in the rectangle around the map area, but not in the map area: ";
        let left = "more are only counted here, without their names.";

        let text = render(list(0, 0, ""), list(0, 0, ""));
        assert!(text.contains(none), "{text}");
        assert!(text.contains("## Monuments of history ("), "{text}");
        assert!(!text.contains(in_area) && !text.contains(nearby), "{text}");

        // Only the rectangle: its sentence, its names, no "none", no area sentence.
        let text = render(list(0, 0, ""), list(2, 0, "Kopiec"));
        assert!(text.contains(&format!("{nearby}2.")), "{text}");
        assert!(text.contains("- Kopiec"), "{text}");
        assert!(!text.contains(none) && !text.contains(in_area), "{text}");
        assert!(!text.contains(left), "{text}");

        // Only the area.
        let text = render(list(3, 0, "Wawel"), list(0, 0, ""));
        assert!(text.contains(&format!("{in_area}3.")), "{text}");
        assert!(!text.contains(none) && !text.contains(nearby), "{text}");

        // Both, each with a rest of its own, in this order.
        let text = render(list(4, 1, "Wawel"), list(2, 0, "Kopiec"));
        assert_eq!(text.matches(left).count(), 1, "{text}");
        assert!(text.contains("1 more are only counted"), "{text}");
        let (a, w, l, n, k) = (
            text.find(in_area).unwrap(),
            text.find("- Wawel").unwrap(),
            text.find(left).unwrap(),
            text.find(nearby).unwrap(),
            text.find("- Kopiec").unwrap(),
        );
        assert!(a < w && w < l && l < n && n < k, "{text}");
        let text = render(list(4, 0, "Wawel"), list(5, 5, ""));
        assert!(text.contains("5 more are only counted"), "{text}");
        assert!(!text.contains("- Kopiec"), "{text}");
        assert_eq!(text.matches(left).count(), 1, "{text}");

        // A Polish and a German text exist for the same sentences.
        let mut notes = viktoriapark();
        notes.regional[0].register_history = Some(RegisterHistory {
            in_area: list(3, 0, "Wawel"),
            nearby: list(0, 0, ""),
        });
        let text = render_markdown(&notes, &de());
        assert!(
            text.contains("Denkmäler der Geschichte im Kartengebiet: 3."),
            "{text}"
        );
    }

    /// Biotopes and the lower nature authority for protected objects in words (ADR 0146).
    #[test]
    fn biotopes_and_the_lower_nature_authority_are_written() {
        use freemapper::permits::regional::ProtectedObjectEntry;
        let mut notes = viktoriapark();
        notes.regional[0].protected_objects = Some(vec![ProtectedObjectEntry {
            kind: ProtectedObjectKind::Biotope,
            name: Some("Kleingewässer".into()),
            citation: None,
            count: 2,
            percent: Some(20.0),
            at_edge: false,
        }]);
        notes.hints = vec![
            hint(
                hint_key::NATURE_OBJECT_LOWER_AUTHORITY,
                &[("kreis", "Märkisch-Oderland"), ("kreisfrei", "no")],
            ),
            hint(
                hint_key::BIOTOPE,
                &[("names", "Kleingewässer, Trockenrasen")],
            ),
            hint(hint_key::BIOTOPE, &[]),
        ];
        let text = render_markdown(&notes, &de());
        for wanted in [
            "- Geschütztes Biotop „Kleingewässer“, 20 %",
            "Für Naturdenkmale, geschützte Landschaftsbestandteile und geschützte Biotope im Kartengebiet ist die untere Naturschutzbehörde zuständig (meist der Märkisch-Oderland).",
            "Im Kartengebiet liegen gesetzlich geschützte Biotope (Kleingewässer, Trockenrasen). Was sie zerstören oder erheblich beeinträchtigen kann, ist verboten (§ 30 BNatSchG). Legen Sie Posten und Bahnen außerhalb, oder fragen Sie die untere Naturschutzbehörde.",
            "Im Kartengebiet liegen gesetzlich geschützte Biotope. Was sie",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
        let english = render_markdown(&notes, &Lang::english());
        assert!(english.contains("Legally protected biotope"), "{english}");
    }

    /// An act given as an address is a link, not escaped text (ADR 0146).
    #[test]
    fn an_act_given_as_an_address_is_a_link() {
        use freemapper::permits::regional::ProtectedObjectEntry;
        let mut notes = viktoriapark();
        notes.regional[0].protected_objects = Some(vec![ProtectedObjectEntry {
            kind: ProtectedObjectKind::NaturalMonument,
            name: Some("Platane Saarlouis".into()),
            citation: Some("http://www.example.org/ND_Saarlouis/VO_1993-043.pdf".into()),
            count: 1,
            percent: None,
            at_edge: false,
        }]);
        let text = render_markdown(&notes, &de());
        assert!(
            text.contains("- <http://www.example.org/ND_Saarlouis/VO_1993-043.pdf>"),
            "{text}"
        );
    }

    /// Hamburg's offices, the water protection zones and the forest functions in words
    /// (ADR 0129).
    #[test]
    fn hamburg_water_and_forest_functions_are_written() {
        use freemapper::permits::regional::{
            ForestFunctionEntry, ForestFunctionKind, WaterProtectionEntry,
        };
        let mut notes = viktoriapark();
        notes.regional[0].water_protection = Some(vec![share(
            WaterProtectionEntry {
                name: Some("Baursberg".into()),
                zone: Some("Schutzzone III".into()),
                citation: None,
                authority: None,
            },
            12.0,
        )]);
        notes.regional[0].forest_functions = Some(vec![share(
            ForestFunctionEntry {
                kind: ForestFunctionKind::Recreation,
                name: Some("von hoher Bedeutung".into()),
            },
            30.0,
        )]);
        notes.hints = vec![
            hint(
                hint_key::DISTRICT_OFFICE,
                &[("district", "Altona"), ("offices", "hamburg")],
            ),
            hint(hint_key::MONUMENT_AUTHORITY, &[("offices", "hamburg")]),
            hint(hint_key::DISTRICT_OFFICE, &[("district", "Mitte")]),
            hint(
                hint_key::WATER_PROTECTION,
                &[
                    ("inner", "no"),
                    ("name", "Baursberg"),
                    ("zone", "Schutzzone III"),
                ],
            ),
            hint(hint_key::WATER_PROTECTION, &[("inner", "unknown")]),
            hint(
                hint_key::FOREST_FUNCTION,
                &[("kind", "recreation"), ("names", "von hoher Bedeutung")],
            ),
            hint(hint_key::FOREST_FUNCTION, &[("kind", "closed")]),
        ];
        let text = render_markdown(&notes, &de());
        for wanted in [
            "## Wasserschutzgebiete (Geoportal Berlin)",
            "- „Baursberg“, Schutzzone III: 12 %",
            "## Waldfunktionen und Schutzwald (Geoportal Berlin)",
            "- Erholungswald (von hoher Bedeutung): 30 %",
            "ist meist das Bezirksamt Altona zuständig, dort das Fachamt Management des öffentlichen Raumes.",
            "Für die Denkmale im Kartengebiet ist das Denkmalschutzamt Hamburg zuständig.",
            "das Straßen- und Grünflächenamt des Bezirksamts Mitte",
            "Im Kartengebiet liegt die Schutzzone III des Wasserschutzgebiets „Baursberg“. Dort sind Veranstaltungen meist möglich",
            "Im Kartengebiet liegt das Wasserschutzgebiet „ohne Namen“. Welche Schutzzone es ist, sagen die Daten nicht.",
            "Im Kartengebiet liegt Erholungswald (von hoher Bedeutung). Für Veranstaltungen dort fragen Sie die Forstbehörde.",
            "Im Kartengebiet liegt eine Waldfläche, die nicht betreten werden darf. Lassen Sie sie aus dem Lauf heraus.",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
        let text = render_markdown(&notes, &Lang::english());
        for wanted in [
            "- Recreation forest (Erholungswald) (von hoher Bedeutung): 30%",
            "the Denkmalschutzamt Hamburg (monument office) is in charge.",
            "Recreation forest (Erholungswald) lies in the map area (von hoher Bedeutung).",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
    }

    /// The classified roads and their hints in words (ADR 0133).
    #[test]
    fn classified_roads_are_written() {
        use freemapper::permits::notes::RoadEntry;
        use freemapper::permits::osm::RoadClass;
        let mut notes = viktoriapark();
        notes.roads = vec![RoadEntry {
            class: RoadClass::Bundesstrasse,
            refs: vec!["B 96".into()],
        }];
        notes.hints = vec![hint(
            hint_key::ROAD_CLASS,
            &[("class", "bundesstrasse"), ("refs", "B 96")],
        )];
        let text = render_markdown(&notes, &de());
        for wanted in [
            "## Klassifizierte Straßen laut OpenStreetMap",
            "- Bundesstraße: B 96",
            "Durch das Kartengebiet führt die Bundesstraße B 96. Eine Sperrung oder eine Querung mit Streckenposten ordnet die Straßenverkehrsbehörde an",
        ] {
            assert!(text.contains(wanted), "{wanted}\n{text}");
        }
        notes.roads.clear();
        let text = render_markdown(&notes, &Lang::english());
        assert!(text.contains("no Autobahn and no Bundes-"), "{text}");
    }

    #[test]
    fn the_geoportal_has_one_line_with_its_licence_verbatim() {
        for lang in [de(), Lang::english()] {
            let text = render_markdown(&viktoriapark(), &lang);
            let rows: Vec<&str> = text
                .lines()
                .filter(|l| l.starts_with("| Geoportal Berlin:"))
                .collect();
            assert_eq!(rows.len(), 1, "{text}");
            assert!(rows[0].contains(LICENCE), "{}", rows[0]);
            assert_eq!(column_bars(rows[0]), 4, "{}", rows[0]);
            assert!(
                rows[0].contains("Bezirksgrenzen (ALKIS Berlin), Grünanlagenbestand"),
                "{}",
                rows[0]
            );
            assert!(text.contains(ANALOGUE), "{text}");
        }
        // A service that was down is named in the line, and its section drops.
        let mut notes = viktoriapark();
        notes.regional[0].monuments = None;
        notes.regional[0].sources[3].status = SourceStatus {
            id: "denkmale".into(),
            state: "unreachable".into(),
            fetched: None,
            reason: Some("HTTP 503".into()),
            credit: None,
        };
        let text = render_markdown(&notes, &de());
        assert!(!text.contains("## Denkmale"), "{text}");
        assert!(
            text.contains("Denkmale (Denkmalkarte): nicht erreichbar (HTTP 503)"),
            "{text}"
        );
        assert!(
            text.contains("Bezirksgrenzen (ALKIS Berlin): gelesen, abgerufen am 2026-11-13"),
            "{text}"
        );
    }

    #[test]
    fn berlin_names_cannot_break_the_markdown() {
        let mut notes = viktoriapark();
        let part = &mut notes.regional[0];
        part.districts.as_mut().unwrap()[0].item.name = "A | *B*\n- fake".into();
        part.protected_objects.as_mut().unwrap()[0].citation = Some("[x](y) <b>".into());
        part.monuments.as_mut().unwrap().groups[0].kind = "# Kind".into();
        let text = render_markdown(&notes, &Lang::english());
        assert!(text.contains(r"- A \| \*B\* - fake: 86%"), "{text}");
        assert!(text.contains(r"- \[x\](y) \<b\>"), "{text}");
        assert!(text.contains(r"- \# Kind: 29"), "{text}");
        for line in text.lines() {
            assert!(!line.trim_start().starts_with("- fake"), "{line}");
        }
        assert!(!text.contains('—'), "{text}");
        assert!(!render_markdown(&viktoriapark(), &de()).contains('—'));
    }

    #[test]
    fn markdown_starts_with_the_disclaimer() {
        for lang in [Lang::english(), de()] {
            let text = render_markdown(&buckow(), &lang);
            let title = TEXTS.text(&lang, "permits-title", &[]);
            let disclaimer = TEXTS.text(&lang, "permits-disclaimer", &[]);
            assert!(
                text.starts_with(&format!("# {title}\n\n{disclaimer}\n\n")),
                "{text}"
            );
        }
        let german = render_markdown(&buckow(), &de());
        assert!(german.starts_with(
            "# Hinweise zu Genehmigungen\n\nHinweis, keine Rechtsauskunft. Maßgeblich sind die \
             zuständigen Behörden."
        ));
        let english = render_markdown(&buckow(), &Lang::english());
        assert!(english.starts_with("# Permit notes\n\nA hint, not legal advice."));
    }

    #[test]
    fn no_protected_area_is_said() {
        for (lang, said) in [
            (
                Lang::english(),
                "## Protected areas (BfN)\n\nAccording to the BfN, no protected area lies in the map area.\n",
            ),
            (
                de(),
                "## Schutzgebiete (BfN)\n\nIm Kartengebiet liegt laut BfN kein Schutzgebiet.\n",
            ),
        ] {
            let text = render_markdown(&sanssouci(), &lang);
            assert!(text.contains(said), "{text}");
        }
        // Each empty section says so in words.
        let text = render_markdown(&sanssouci(), &de());
        assert!(
            text.contains("OpenStreetMap nennt im Kartengebiet kein Schutzgebiet, das das BfN nicht schon führt."),
            "{text}"
        );
    }

    #[test]
    fn the_bfn_line_is_verbatim() {
        for lang in [Lang::english(), de()] {
            let text = render_markdown(&buckow(), &lang);
            assert!(text.contains(BFN), "{text}");
            // The disclaimer quotes the BfN in its own words, in every language.
            let disclaimer = text.split("\n\n").nth(1).unwrap();
            assert!(
                disclaimer.contains("Nicht für Planungszwecke geeignet."),
                "{disclaimer}"
            );
        }
        let english = render_markdown(&buckow(), &Lang::english());
        assert!(
            english.contains("(BfN: merged once a year, \"Nicht für Planungszwecke geeignet.\"")
        );
    }

    #[test]
    fn a_source_that_was_down_is_named() {
        let mut notes = buckow();
        notes.protected.clear();
        notes.sources[1] = SourceStatus {
            id: "bfn".into(),
            state: "unreachable".into(),
            fetched: None,
            reason: Some("HTTP 503 Service Unavailable".into()),
            credit: None,
        };
        notes.osm_protected.clear();
        notes.operators.clear();
        notes.sources[2] = SourceStatus {
            id: "osm".into(),
            state: "not-read".into(),
            fetched: None,
            reason: None,
            credit: None,
        };
        let text = render_markdown(&notes, &Lang::english());
        assert!(
            text.contains("| BfN: Protected areas in Germany of the BfN | not reachable (HTTP 503 Service Unavailable) | not used |"),
            "{text}"
        );
        assert!(
            text.contains("| OpenStreetMap: OpenStreetMap, from the extract freemapper keeps in its cache | not read | not used |"),
            "{text}"
        );
        // The empty sections do not claim there is nothing.
        assert!(
            text.contains(
                "## Protected areas (BfN)\n\nThe data of BfN were not read, so this section is empty, although there may be entries.\n"
            ),
            "{text}"
        );
        assert!(!text.contains("no protected area lies"), "{text}");
        assert!(!text.contains("names no operator"), "{text}");
        let german = render_markdown(&notes, &de());
        assert!(
            german.contains("| BfN: Schutzgebiete in Deutschland des BfN | nicht erreichbar (HTTP 503 Service Unavailable) | nicht verwendet |"),
            "{german}"
        );
    }

    #[test]
    fn shares_have_no_decimals_and_the_edge_has_its_own_lines() {
        let text = render_markdown(&buckow(), &de());
        assert!(
            text.contains("- Bundesland: Land Brandenburg, 100 %\n"),
            "{text}"
        );
        assert!(
            text.contains("- Gemeinde: Stadt Buckow (Märkische Schweiz), 100 %\n"),
            "{text}"
        );
        assert!(
            text.contains("Am Rand berührt (weniger als 0,5 % des Kartengebiets):\n\n- Gemeinde: Gemeinde Waldsieversdorf, < 1 %\n"),
            "{text}"
        );
        assert!(text.contains("„Alte Eichen“"), "{text}");
        assert!(
            text.contains("„Alte Eichen“, < 1 % (OSM way/123)"),
            "{text}"
        );
        let english = render_markdown(&buckow(), &Lang::english());
        assert!(
            english.contains("- State: Land Brandenburg, 100%\n"),
            "{english}"
        );
        assert!(
            english.contains("(less than 0.5% of the map area)"),
            "{english}"
        );
        assert!(
            english.contains("Nature reserve (Naturschutzgebiet) \"Buckower Kessel\", 42%"),
            "{english}"
        );
        assert!(english.contains("(41.2 ha)"), "{english}");
        assert!(render_markdown(&buckow(), &de()).contains("(41,2 ha)"));
    }

    #[test]
    fn the_hints_name_the_units() {
        let text = render_markdown(&buckow(), &de());
        assert!(
            text.contains("Schutzgebiete betreffen die untere Naturschutzbehörde (meist der Landkreis Märkisch-Oderland)."),
            "{text}"
        );
        assert!(
            text.contains("ist meist das Ordnungsamt zuständig: Amt Märkische Schweiz, für die Gemeinde Buckow (Märkische Schweiz)."),
            "{text}"
        );
        let potsdam = render_markdown(&sanssouci(), &de());
        assert!(
            potsdam.contains("ist meist das Ordnungsamt der Gemeinde Potsdam zuständig."),
            "{potsdam}"
        );
        // Without VG250 the nature authority stays general (ruling 2).
        let mut notes = buckow();
        notes.hints[0] = hint(hint_key::NATURE_AUTHORITY, &[]);
        let text = render_markdown(&notes, &de());
        assert!(
            text.contains(
                "die zuständige untere Naturschutzbehörde (meist Landkreis oder kreisfreie Stadt)"
            ),
            "{text}"
        );
        // A kreisfreie Stadt is its own authority.
        notes.hints[0] = hint(
            hint_key::NATURE_AUTHORITY,
            &[("kreis", "Potsdam"), ("kreisfrei", "yes")],
        );
        let text = render_markdown(&notes, &Lang::english());
        assert!(
            text.contains("Here that is the city of Potsdam itself."),
            "{text}"
        );
    }

    #[test]
    fn the_osm_protected_section_says_what_can_be_missing() {
        for lang in [Lang::english(), de()] {
            let text = render_markdown(&sanssouci(), &lang);
            let gap = TEXTS.text(&lang, "permits-osm-boundary-gap", &[]);
            assert_eq!(text.matches(&gap).count(), 1, "{text}");
            // The extract reader keeps multipolygon relations only.
            assert!(gap.contains("`type=boundary`"), "{gap}");
        }
    }

    #[test]
    fn names_from_the_data_cannot_break_the_markdown() {
        let mut notes = sanssouci();
        notes.operators[0].name = "A | B *C* [x](y)".into();
        let text = render_markdown(&notes, &Lang::english());
        assert!(text.contains(r"A \| B \*C\* \[x\](y)"), "{text}");
    }

    #[test]
    fn a_forest_map_is_named_as_such() {
        let mut notes = buckow();
        notes.map_kind = MapKind::Forest;
        let german = render_markdown(&notes, &de());
        assert!(
            german.contains("für das Kartengebiet einer Waldkarte (41,2 ha)."),
            "{german}"
        );
        let english = render_markdown(&notes, &Lang::english());
        assert!(
            english.contains("for the map area of a forest map (41.2 ha)."),
            "{english}"
        );
    }

    /// The column bars of a table row that Markdown reads as bars (not escaped).
    fn column_bars(row: &str) -> usize {
        let mut bars = 0;
        let mut escaped = false;
        for c in row.chars() {
            if c == '|' && !escaped {
                bars += 1;
            }
            escaped = c == '\\' && !escaped;
        }
        bars
    }

    /// The reason of a failure can be text of the server (an OGC exception, a redirect
    /// target).
    #[test]
    fn a_failure_reason_stays_one_cell_of_plain_text() {
        let mut notes = buckow();
        notes.protected.clear();
        notes.sources[1] = SourceStatus {
            id: "bfn".into(),
            state: "unreachable".into(),
            fetched: None,
            reason: Some("a | b <b>bold</b>\r\nnext [x](y)".into()),
            credit: None,
        };
        for lang in [Lang::english(), de()] {
            let text = render_markdown(&notes, &lang);
            let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("| BfN:")).collect();
            assert_eq!(rows.len(), 1, "{text}");
            assert_eq!(column_bars(rows[0]), 4, "{}", rows[0]);
            assert!(
                rows[0].contains(r"a \| b \<b\>bold\</b\>  next \[x\](y)"),
                "{}",
                rows[0]
            );
            assert!(!text.contains("<b>") && !text.contains("[x](y)"), "{text}");
        }
    }

    #[test]
    fn a_newline_in_a_name_starts_no_list_item() {
        let mut notes = buckow();
        notes.osm_protected[0].item.name = Some("Alte Eichen\n- fake".into());
        notes.operators[0].name = "Kirche\r\n- fake\n\n---".into();
        notes.operators[1].name = "- fake".into();
        for lang in [Lang::english(), de()] {
            let text = render_markdown(&notes, &lang);
            for line in text.lines() {
                let line = line.trim_start();
                assert!(!line.starts_with("- fake"), "{line}");
                assert!(!line.starts_with("- - "), "{line}");
                assert_ne!(line, "---", "{text}");
            }
            assert!(text.contains("Alte Eichen - fake"), "{text}");
        }
    }

    #[test]
    fn a_natura2000_page_is_no_legal_text() {
        let mut notes = buckow();
        notes.protected[1].item.site_link = Some("https://natura2000.example/DE3450301".into());
        let german = render_markdown(&notes, &de());
        assert!(
            german.contains(
                "  - Gebietsseite (Natura 2000): <https://natura2000.example/DE3450301>\n"
            ),
            "{german}"
        );
        let english = render_markdown(&notes, &Lang::english());
        assert!(
            english
                .contains("  - Site page (Natura 2000): <https://natura2000.example/DE3450301>\n"),
            "{english}"
        );
        // Only the NSG has a legal text.
        assert_eq!(english.matches("Legal text:").count(), 1, "{english}");
        assert_eq!(german.matches("Rechtstext:").count(), 1, "{german}");
    }

    #[test]
    fn no_em_dash_in_the_texts() {
        for lang in [Lang::english(), de()] {
            for notes in [buckow(), sanssouci()] {
                let text = render_markdown(&notes, &lang);
                assert!(!text.contains('—'), "{text}");
            }
        }
    }

    /// The `permits-*` messages are used by this file, and the hints of the engine have a text.
    #[test]
    fn every_permits_text_is_used() {
        let english = TEXTS.message_ids("en");
        let used = used_ids();
        for id in &used {
            assert!(english.contains(id), "{id} is used but not in the catalog");
        }
        for id in english.iter().filter(|id| id.starts_with("permits-")) {
            assert!(used.contains(id), "{id} is in the catalog but not used");
        }
        for key in [
            hint_key::CITY_STATE,
            hint_key::NATURE_AUTHORITY,
            hint_key::NATIONAL_PARK,
            hint_key::NSG_PATHS,
            hint_key::NATURA2000,
            hint_key::ORDER_OFFICE,
            hint_key::PARK_OPERATOR,
            hint_key::SCHOOL_OPERATOR,
            hint_key::DISTRICT_OFFICE,
            hint_key::MONUMENT_AUTHORITY,
            hint_key::NATURE_OBJECT_AUTHORITY,
            hint_key::OWNER_SHARE,
            hint_key::OWNERS_UNKNOWN,
        ] {
            assert!(english.contains(key), "{key}");
        }
    }

    /// Prints the two samples of the report: `cargo test -p freemapper-cli
    /// print_the_sample_notes -- --ignored --nocapture`.
    #[test]
    #[ignore = "a tool for the report, not a test"]
    fn print_the_sample_notes() {
        for lang in [de(), Lang::english()] {
            println!("{}\n-----", render_markdown(&buckow(), &lang));
        }
        for lang in [de(), Lang::english()] {
            println!("{}\n-----", render_markdown(&viktoriapark(), &lang));
        }
    }
}
