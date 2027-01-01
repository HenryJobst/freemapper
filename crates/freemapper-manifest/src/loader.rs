// SPDX-License-Identifier: AGPL-3.0-or-later

//! Adapters from folders: the user's own (`<config>/freemapper/adapters/<id>/`) and, when the
//! person asks for them, those of a project (`<project>/adapters/<id>/`).
//!
//! A folder is untrusted input. Nothing in it replaces an adapter the program has, a link is
//! not followed, and a folder with a defect is left out with its findings while the others
//! load. The adapters that load ask their declared hosts and no other.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::NaiveDate;
use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::registry::Registry;

use crate::adapter::{AdapterFiles, ManifestAdapter, Parse};
use crate::boundary::MAX_BOUNDARY_BYTES;
use crate::error::ManifestError;
use crate::model::{HeightModel, Manifest, Orthophoto, Version};
use crate::{MANIFEST_FILE, MAX_MANIFEST_BYTES};

/// The most files the folder of an adapter may hold.
pub const MAX_FILES: usize = 64;

/// Where a folder of adapters comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The folder of the user, loaded always: the person put the files there.
    User,
    /// The folder of a project, loaded only when the person asks: a project that was passed on
    /// must not bring a source along.
    Project,
}

/// A folder that holds one folder per adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterDir {
    pub path: PathBuf,
    pub origin: Origin,
}

/// An adapter that was loaded from a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub id: String,
    pub origin: Origin,
    pub folder: PathBuf,
    pub revision: u32,
    /// The hosts the adapter may ask.
    pub hosts: Vec<String>,
    pub last_verified: Option<NaiveDate>,
    /// The adapters loaded before it on whose ground it lies: a map there gets the objects of
    /// both.
    pub overlaps: Vec<String>,
    /// Whether it took the place of the built-in adapter with its id (ADR 0188).
    pub replaces_built_in: bool,
}

/// What is wrong with the folder of an adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterWarning {
    pub folder: PathBuf,
    /// Whether the adapter was left out; `false`: it loaded, and the findings are for the
    /// person to know.
    pub skipped: bool,
    pub findings: Vec<ManifestError>,
}

/// The files of an adapter folder, read as text: plain names, no links, at most 2 MiB each.
pub struct FolderFiles {
    dir: PathBuf,
}

impl FolderFiles {
    pub fn new(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }
}

impl AdapterFiles for FolderFiles {
    fn read(&self, name: &str) -> Result<Cow<'static, str>, String> {
        if !freemapper_fs::is_plain_name(name) {
            return Err("not a plain file name".to_string());
        }
        let path = self.dir.join(name);
        let file = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if !file.is_file() {
            return Err("not a file of its own (a link is not followed)".to_string());
        }
        if file.len() > MAX_BOUNDARY_BYTES as u64 {
            return Err(format!(
                "the file has {} bytes; a file of an adapter has at most {MAX_BOUNDARY_BYTES}",
                file.len()
            ));
        }
        std::fs::read_to_string(&path)
            .map(Cow::Owned)
            .map_err(|e| e.to_string())
    }
}

fn finding(code: &'static str, path: &Path, message: impl Into<String>) -> ManifestError {
    ManifestError {
        code,
        path: path.to_path_buf(),
        line: 0,
        key: String::new(),
        message: message.into(),
    }
}

/// Loads the adapters of `dirs` into `registry`, each folder of adapters in the order of the
/// names of its folders, after the adapters the registry holds. `running` is the version of
/// this freemapper. A folder of adapters that does not exist is no finding.
///
/// Findings beside those of the manifest and its boundary files: `adapter.folder` (a link, a
/// name that is no id, too many files), `adapter.needs-newer`, `adapter.duplicate` (the id is
/// taken by an adapter that is not built in, or a built-in one a folder replaced already),
/// `adapter.provider-shared`, and, for an adapter that loads, `adapter.rules-not-read` and
/// `adapter.replaces-built-in`.
pub fn load_dirs(
    registry: &mut Registry,
    dirs: &[AdapterDir],
    running: Version,
) -> (Vec<Loaded>, Vec<AdapterWarning>) {
    let (mut loaded, mut warnings) = (Vec::new(), Vec::new());
    for dir in dirs {
        let Ok(kind) = std::fs::symlink_metadata(&dir.path) else {
            continue;
        };
        if !kind.is_dir() {
            warnings.push(AdapterWarning {
                folder: dir.path.clone(),
                skipped: true,
                findings: vec![finding(
                    "adapter.folder",
                    &dir.path,
                    "not a folder of its own (a link is not followed)",
                )],
            });
            continue;
        }
        let mut entries: Vec<PathBuf> = match std::fs::read_dir(&dir.path) {
            Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
            Err(e) => {
                warnings.push(AdapterWarning {
                    folder: dir.path.clone(),
                    skipped: true,
                    findings: vec![finding("adapter.folder", &dir.path, e.to_string())],
                });
                continue;
            }
        };
        entries.sort();
        for folder in entries {
            // A plain file beside the folders (a note, a `.DS_Store`) is nobody's adapter, and
            // neither is what starts with a dot (`.git`, the folder of a sync tool).
            let is_file = std::fs::symlink_metadata(&folder).is_ok_and(|kind| kind.is_file());
            let hidden = folder
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'));
            if is_file || hidden {
                continue;
            }
            match load_folder(registry, &folder, dir.origin, running) {
                Ok((adapter, notes)) => {
                    if !notes.is_empty() {
                        warnings.push(AdapterWarning {
                            folder: folder.clone(),
                            skipped: false,
                            findings: notes,
                        });
                    }
                    loaded.push(adapter);
                }
                Err(findings) => warnings.push(AdapterWarning {
                    folder,
                    skipped: true,
                    findings,
                }),
            }
        }
    }
    (loaded, warnings)
}

/// Loads the adapter of `folder` into `registry`; the findings of an adapter that loads, or
/// those that keep it out.
pub fn load_folder(
    registry: &mut Registry,
    folder: &Path,
    origin: Origin,
    running: Version,
) -> Result<(Loaded, Vec<ManifestError>), Vec<ManifestError>> {
    load_folder_beside(registry, folder, origin, running, None)
}

/// [`load_folder`] for a registry that does not hold the adapters of the program (the check
/// of one folder): `built_in` holds them, and the adapter is made as it would be beside
/// them, with the code of the built-in adapter whose id it has (ADR 0317).
pub fn load_folder_beside(
    registry: &mut Registry,
    folder: &Path,
    origin: Origin,
    running: Version,
    built_in: Option<&Registry>,
) -> Result<(Loaded, Vec<ManifestError>), Vec<ManifestError>> {
    let one = |code, message: String| vec![finding(code, folder, message)];
    let kind =
        std::fs::symlink_metadata(folder).map_err(|e| one("adapter.folder", e.to_string()))?;
    if !kind.is_dir() {
        return Err(one(
            "adapter.folder",
            "not a folder of its own (a link is not followed)".to_string(),
        ));
    }
    let files: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|e| one("adapter.folder", e.to_string()))?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    if files.len() > MAX_FILES {
        return Err(one(
            "adapter.folder",
            format!(
                "the folder holds {} files; the folder of an adapter holds at most {MAX_FILES}",
                files.len()
            ),
        ));
    }
    let path = folder.join(MANIFEST_FILE);
    let missing = |why: String| vec![finding("manifest.file-missing", &path, why)];
    let file = std::fs::symlink_metadata(&path).map_err(|e| missing(e.to_string()))?;
    if !file.is_file() {
        return Err(missing(
            "not a file of its own (a link is not followed)".to_string(),
        ));
    }
    if file.len() > MAX_MANIFEST_BYTES as u64 {
        return Err(vec![finding(
            "manifest.too-large",
            &path,
            format!(
                "the manifest has {} bytes; a manifest has at most {MAX_MANIFEST_BYTES}",
                file.len()
            ),
        )]);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| missing(e.to_string()))?;
    // A manifest written for a newer freemapper may use keys this one does not know. It is
    // told by the version it asks for, before the strict schema calls its keys unknown.
    if let Some(needed) = min_freemapper_of(&text).filter(|needed| *needed > running) {
        let id = folder.file_name().unwrap_or_default().to_string_lossy();
        return Err(vec![needs_newer(&path, &id, needed, running)]);
    }
    let manifest = crate::parse(&text, folder)?;
    check_fit(registry, &manifest, &path, running, origin)?;
    let mut entry = Loaded {
        id: manifest.adapter.id.clone(),
        origin,
        folder: folder.to_path_buf(),
        revision: manifest.adapter.revision,
        hosts: manifest.hosts.clone(),
        last_verified: manifest.adapter.last_verified,
        overlaps: Vec::new(),
        replaces_built_in: origin == Origin::User && registry.is_builtin(&manifest.adapter.id),
    };
    let adapter = ManifestAdapter::new(manifest, &FolderFiles::new(folder), Parse::Now, registry)
        .map_err(|findings| {
            // The files of a folder are named by their place on the disk.
            findings
                .into_iter()
                .map(|mut found| {
                    if let Some(name) = found.path.file_name() {
                        found.path = folder.join(name);
                    }
                    // The adapter is built from the manifest as data, which has no lines.
                    if found.line == 0 && found.path == path {
                        found.line = line_of_key(&text, &found.key);
                    }
                    found
                })
                .collect::<Vec<_>>()
        })?
        .asking_declared_hosts_only();
    // The folder of a person changes what the manifest declares. What is code of the built-in
    // adapter it replaces stays: that adapter builds itself again around the new manifest.
    let replaced = match built_in {
        Some(built_in) if origin == Origin::User => built_in.get(&entry.id),
        _ if entry.replaces_built_in => registry.get(&entry.id),
        _ => None,
    };
    let adapter: Arc<dyn RegionAdapter> = match replaced {
        Some(replaced) => match replaced.rebuilt_around(Box::new(adapter)) {
            Ok(rebuilt) => rebuilt,
            Err(given) => Arc::new(
                *given
                    .downcast::<ManifestAdapter>()
                    .expect("an adapter hands back what it was given"),
            ),
        },
        None => Arc::new(adapter),
    };
    entry.overlaps = sharing_ground(registry, adapter.as_ref());
    let mut notes = Vec::new();
    if entry.replaces_built_in {
        let replaced = registry
            .replace(adapter)
            .map_err(|taken| one("adapter.duplicate", taken.to_string()))?;
        notes.push(finding(
            "adapter.replaces-built-in",
            &folder.join(MANIFEST_FILE),
            format!(
                "this adapter replaces the adapter {} that is built into freemapper; only what its \
                 manifest declares changes (addresses that sit in the program's code stay as they \
                 are), the credit and the licence in the manifest are now yours to keep right, and \
                 a newer freemapper that changes the built-in one does not reach this region until \
                 the folder is removed",
                entry.id
            ),
        ));
        let built_in = replaced.declared().map_or(0, |declared| declared.revision);
        if built_in > entry.revision {
            notes.push(finding(
                "adapter.replacement-outdated",
                &folder.join(MANIFEST_FILE),
                format!(
                    "the built-in adapter {} is at revision {built_in}, this replacement at {}; \
                     export the built-in one again (`freemapper adapters export {}`) and carry \
                     your changes over",
                    entry.id, entry.revision, entry.id
                ),
            ));
        }
    } else {
        registry
            .add(adapter)
            .map_err(|taken| one("adapter.duplicate", taken.to_string()))?;
    }
    if files
        .iter()
        .any(|file| file.file_name().is_some_and(|name| name == "rules.toml"))
    {
        notes.push(finding(
            "adapter.rules-not-read",
            &folder.join("rules.toml"),
            "this freemapper does not read the rules of an adapter; the adapter loads without them",
        ));
    }
    Ok((entry, notes))
}

/// Two regions share ground when their common area is more than this share of the smaller of
/// the two. Neighbours whose borders were simplified apart overlap by a strip that stays below
/// it; the largest common area of two built-in states is 0.55 % (the mouth of the Elbe, which
/// the boundaries of Lower Saxony and Schleswig-Holstein both hold).
const SHARED_GROUND: f64 = 0.01;

/// The adapters of `registry` on whose ground `adapter` lies, or which lie on its ground: the
/// two have more than `SHARED_GROUND` of the smaller one in common. Two neighbours whose
/// simplified borders cross are not among them.
pub fn sharing_ground(registry: &Registry, adapter: &dyn RegionAdapter) -> Vec<String> {
    use geo::{Area, BooleanOps};
    let bounds = adapter.bounds();
    registry
        .adapters()
        // An adapter that replaces a built-in one does not share ground with its predecessor.
        .filter(|other| other.info().id != adapter.info().id)
        // Boundaries of two check frames cannot be compared.
        .filter(|other| other.frame() == adapter.frame())
        .filter(|other| {
            // The box first: the boundary of an adapter far away is not even parsed.
            let theirs = other.bounds();
            let apart = theirs.max_e < bounds.min_e
                || bounds.max_e < theirs.min_e
                || theirs.max_n < bounds.min_n
                || bounds.max_n < theirs.min_n;
            if apart {
                return false;
            }
            let (mine, theirs) = (adapter.boundary(), other.boundary());
            let smaller = mine.unsigned_area().min(theirs.unsigned_area());
            smaller > 0.0 && mine.intersection(theirs).unsigned_area() > SHARED_GROUND * smaller
        })
        .map(|other| other.info().id.to_string())
        .collect()
}

/// The line (from 1) of the key `key` (`orthophoto.backend`) in the manifest `text`: the line
/// that sets it, else the line of the header of its table, else 0. Tables written inline are
/// not looked into.
pub(crate) fn line_of_key(text: &str, key: &str) -> usize {
    let (table, name) = key.rsplit_once('.').unwrap_or((key, ""));
    // The key may be a table itself (`permits.wfs`).
    let is_header = |line: &str, table: &str| {
        let line = line.trim();
        line == format!("[{table}]") || line == format!("[[{table}]]")
    };
    let mut header = 0;
    let mut inside = false;
    for (index, line) in text.lines().enumerate() {
        if is_header(line, key) {
            return index + 1;
        }
        if line.trim_start().starts_with('[') {
            inside = is_header(line, table);
            if inside && header == 0 {
                header = index + 1;
            }
        } else if inside
            && !name.is_empty()
            && line
                .trim_start()
                .strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        {
            return index + 1;
        }
    }
    header
}

/// `[adapter] min_freemapper` of a manifest, read without the schema; `None` when the text is
/// no TOML or has no such version.
fn min_freemapper_of(text: &str) -> Option<Version> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let table: toml::Table = toml::from_str(text).ok()?;
    Version::parse(table.get("adapter")?.get("min_freemapper")?.as_str()?)
}

fn needs_newer(path: &Path, id: &str, needed: Version, running: Version) -> ManifestError {
    finding(
        "adapter.needs-newer",
        path,
        format!("adapter {id} needs freemapper {needed} or newer (this is {running})"),
    )
}

/// Whether the adapter of `manifest` fits beside those of `registry` and this freemapper.
fn check_fit(
    registry: &Registry,
    manifest: &Manifest,
    path: &Path,
    running: Version,
    origin: Origin,
) -> Result<(), Vec<ManifestError>> {
    let id = &manifest.adapter.id;
    if manifest.adapter.min_freemapper > running {
        return Err(vec![needs_newer(
            path,
            id,
            manifest.adapter.min_freemapper,
            running,
        )]);
    }
    // `[auth]` sends a password to a host the manifest names, and a folder is not trusted with
    // that: only the adapters built into the program declare it.
    if manifest.auth.is_some() {
        return Err(vec![ManifestError {
            key: "auth".to_string(),
            ..finding(
                "manifest.auth-builtin-only",
                path,
                "`[auth]` is for the adapters built into freemapper; an adapter from a folder cannot send credentials",
            )
        }]);
    }
    // The adapter folder of the person may take the place of a built-in adapter (ADR 0188),
    // once. The folder of a project may not: it can come from someone else, and the person
    // passed only the flag for more adapters, not for other sources of a state. Any other id
    // that is taken stays taken.
    let replaceable = origin == Origin::User && registry.is_builtin(id);
    if registry.get(id).is_some() && !replaceable {
        return Err(vec![finding(
            "adapter.duplicate",
            path,
            format!(
                "an adapter with the id {id} exists already; the adapter folder of a person \
                 replaces a built-in one, once, and nothing else replaces an adapter"
            ),
        )]);
    }
    match provider_shared(registry, manifest, path) {
        Some(shared) => Err(vec![shared]),
        None => Ok(()),
    }
}

/// The finding `adapter.provider-shared` when `manifest` declares its rasters as services under
/// the provider of an adapter of `registry`. Two adapters with one provider share its cache
/// folder and its record in the project file. That is right for a backend they both name, and
/// wrong for services of its own.
pub(crate) fn provider_shared(
    registry: &Registry,
    manifest: &Manifest,
    path: &Path,
) -> Option<ManifestError> {
    let declares_services = matches!(
        manifest.orthophoto,
        Some(Orthophoto::Wms { .. } | Orthophoto::Wcs { .. })
    ) || matches!(manifest.terrain, Some(HeightModel::Wcs { .. }));
    let provider = &manifest.adapter.provider;
    (declares_services
        && registry
            .adapters()
            .any(|other| other.info().provider.as_str() == provider))
    .then(|| {
        finding(
            "adapter.provider-shared",
            path,
            format!(
                "the provider {provider} belongs to another adapter; an adapter that declares its \
                 rasters as services is its own provider"
            ),
        )
    })
}
