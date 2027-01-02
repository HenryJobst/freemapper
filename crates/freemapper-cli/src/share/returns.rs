// SPDX-License-Identifier: AGPL-3.0-or-later

//! What comes back from the tablet: every return is kept unchanged in `returns/<date-time>/` first
//! and then applied to the project. freemapper never deletes a kept return.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use freemapper_omap::{MapDocument, MapObject};
use serde::{Deserialize, Serialize};

use super::files::{has_extension, sha256_of};
use crate::errors::Localize;
use crate::lock::{self, LockError, Who};
use crate::text::{FluentValue, Lang, TEXTS, v};

/// The version of the protocol between tablet and desktop.
pub const PROTOCOL: u32 = 1;
/// The most a return may hold once unpacked.
const MAX_BYTES: u64 = 1 << 30;
/// The most files a return may hold. A project has some dozen.
const MAX_FILES: usize = 1000;
/// The most `return.json` may hold.
const MAX_HEADER_BYTES: u64 = 1 << 20;

const RETURNS_DIR: &str = "returns";
const HEADER_FILE: &str = "return.json";
/// Written when a return is applied; a kept return without it is pending.
const APPLIED_FILE: &str = "applied.json";
/// What happened to the first files of a return whose others could not be applied yet.
const BEGUN_FILE: &str = "begun.json";

/// World files besides, these are the files a tablet may send back.
const ACCEPTED: [&str; 8] = ["omap", "xmap", "ocd", "gpx", "png", "jpg", "pgw", "jgw"];

/// The `return.json` of a return.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturnHeader {
    pub protocol: u32,
    pub project_id: String,
    /// The SHA-256 a file had when the tablet fetched it, by its path. A file without one is
    /// never put over another.
    #[serde(default)]
    pub bases: BTreeMap<String, String>,
}

/// What happened to a returned file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    /// It took the place of the desktop's file, which is kept as a backup.
    Replaced,
    /// It lies beside the desktop's file under another name.
    Beside,
    /// The project held the same already.
    Unchanged,
    /// The project had no file of that name.
    Stored,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileOutcome {
    /// As the tablet named it.
    pub path: String,
    pub action: Action,
    /// Where the content lies now, below the project folder.
    pub stored_as: String,
    /// The SHA-256 the tablet sends as the base next time; none when the desktop's file is
    /// another one, so the old base stays.
    pub new_base: Option<String>,
    /// Map objects the returned map has and the desktop's had not. An edited object counts here
    /// and in `gone`. None where there are no two maps to compare.
    pub added: Option<usize>,
    pub gone: Option<usize>,
    /// The file has the name of a map but cannot be read as one.
    pub unreadable: bool,
}

/// A return in its folder below `returns/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub folder: PathBuf,
    pub header: ReturnHeader,
    /// The paths of the returned files, sorted.
    pub files: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ReturnError {
    #[error("the return belongs to another project")]
    OtherProject,
    #[error("the return uses version {0} of the transfer, this program version {PROTOCOL}")]
    OtherProtocol(u32),
    #[error("{0} is not accepted from the tablet")]
    NotAccepted(String),
    #[error("the return is larger than 1 GiB")]
    TooLarge,
    #[error("the return holds more than {MAX_FILES} files")]
    TooMany,
    #[error("the return arrived damaged: {0}")]
    Damaged(String),
    /// Another run holds the project; the return stays pending.
    #[error(transparent)]
    Busy(LockError),
    #[error("{0}")]
    Failed(String),
}

impl Kept {
    /// The name of its folder, which stands for the return in the protocol.
    pub fn name(&self) -> String {
        let name = self.folder.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

impl ReturnError {
    /// The error's name in the protocol.
    pub fn code(&self) -> &'static str {
        match self {
            Self::OtherProject => "other-project",
            Self::OtherProtocol(_) => "other-protocol",
            Self::NotAccepted(_) => "not-accepted",
            // The app knows no name of its own for it; the text says what is too much.
            Self::TooLarge | Self::TooMany => "too-large",
            Self::Damaged(_) => "damaged",
            Self::Busy(_) => "busy",
            Self::Failed(_) => "failed",
        }
    }
}

impl Localize for ReturnError {
    fn localize(&self, lang: &Lang) -> String {
        let text = |id: &str, args: &[(&str, FluentValue)]| TEXTS.text(lang, id, args);
        match self {
            Self::OtherProject => text("cli-share-other-project", &[]),
            Self::OtherProtocol(theirs) => {
                let id = if *theirs > PROTOCOL {
                    "cli-share-update-desktop"
                } else {
                    "cli-share-update-app"
                };
                text(id, &[])
            }
            Self::NotAccepted(name) => text("cli-share-not-accepted", &[("name", v(name))]),
            Self::TooLarge => text("cli-share-too-large", &[]),
            Self::TooMany => text("cli-share-too-many-files", &[("count", v(MAX_FILES))]),
            Self::Damaged(error) => text("cli-share-damaged", &[("error", v(error))]),
            Self::Busy(error) => error.localize(lang),
            Self::Failed(error) => error.clone(),
        }
    }
}

fn failed(path: &Path, error: impl std::fmt::Display) -> ReturnError {
    ReturnError::Failed(format!("{}: {error}", path.display()))
}

fn refused((path, error): (PathBuf, std::io::Error)) -> ReturnError {
    failed(&path, error)
}

fn damaged(error: impl std::fmt::Display) -> ReturnError {
    ReturnError::Damaged(error.to_string())
}

/// Checks the ZIP file `zip` and unpacks it into a new folder of `returns/` in the project `dir`
/// with the random id `id`. The folder gets its name only when everything is on the disk; a refused return leaves nothing.
pub fn keep(dir: &Path, id: &str, zip: File) -> Result<Kept, ReturnError> {
    keep_at_most(dir, id, zip, MAX_BYTES)
}

fn keep_at_most(dir: &Path, id: &str, zip: File, max_bytes: u64) -> Result<Kept, ReturnError> {
    let mut zip = zip::ZipArchive::new(zip).map_err(damaged)?;
    let header = read_header(&mut zip)?;
    if header.protocol != PROTOCOL {
        return Err(ReturnError::OtherProtocol(header.protocol));
    }
    if header.project_id != id {
        return Err(ReturnError::OtherProject);
    }
    // The header besides, so many entries are no project: nothing of them is looked at.
    if zip.len() > MAX_FILES + 1 {
        return Err(ReturnError::TooMany);
    }

    // Every name is checked before the first byte is written.
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut declared = 0_u64;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(damaged)?;
        let name = entry.name().map_err(damaged)?.into_owned();
        if name == HEADER_FILE {
            continue;
        }
        // Two names that differ in case only are one file on macOS and Windows.
        if !entry.is_file() || !is_accepted(&name) || !seen.insert(name.to_lowercase()) {
            return Err(ReturnError::NotAccepted(name));
        }
        declared = declared.saturating_add(entry.size());
        entries.push((index, name));
    }
    if declared > max_bytes {
        return Err(ReturnError::TooLarge);
    }

    let mut unfinished = Unfinished::new(dir, max_bytes)?;
    for (index, name) in entries {
        let mut entry = zip.by_index(index).map_err(damaged)?;
        unfinished.add(name, &mut entry)?;
    }
    unfinished.finish(header)
}

/// Keeps one file `name` that came without the app, so without a base: it never replaces another.
pub fn keep_file(dir: &Path, id: &str, name: &str, mut content: File) -> Result<Kept, ReturnError> {
    if !is_accepted(name) {
        return Err(ReturnError::NotAccepted(name.to_owned()));
    }
    let header = ReturnHeader {
        protocol: PROTOCOL,
        project_id: id.to_owned(),
        bases: BTreeMap::new(),
    };
    let mut unfinished = Unfinished::new(dir, MAX_BYTES)?;
    unfinished.add(name.to_owned(), &mut content)?;
    unfinished.finish(header)
}

/// A return on its way to the disk. Dropped before [`Unfinished::finish`], it leaves nothing.
struct Unfinished<'a> {
    dir: &'a Path,
    returns: PathBuf,
    folder: tempfile::TempDir,
    files: Vec<String>,
    /// How many bytes it may still take.
    left: u64,
}

impl<'a> Unfinished<'a> {
    fn new(dir: &'a Path, max_bytes: u64) -> Result<Self, ReturnError> {
        let returns = dir.join(RETURNS_DIR);
        freemapper_fs::check_folder_inside(dir, &returns).map_err(refused)?;
        std::fs::create_dir_all(&returns).map_err(|e| failed(&returns, e))?;
        let folder = tempfile::Builder::new()
            .prefix(".unfinished-")
            .tempdir_in(&returns)
            .map_err(|e| failed(&returns, e))?;
        Ok(Self {
            dir,
            returns,
            folder,
            files: Vec::new(),
            left: max_bytes,
        })
    }

    /// Adds the file `name`, which [`is_accepted`].
    fn add(&mut self, name: String, content: &mut impl Read) -> Result<(), ReturnError> {
        self.left -= unpack(content, &self.folder.path().join(&name), self.left)?;
        self.files.push(name);
        Ok(())
    }

    fn finish(mut self, header: ReturnHeader) -> Result<Kept, ReturnError> {
        let text = serde_json::to_vec_pretty(&header).map_err(damaged)?;
        let header_path = self.folder.path().join(HEADER_FILE);
        freemapper_fs::write_inside(self.dir, &header_path, &text).map_err(refused)?;
        let folder = self.returns.join(free_name(&self.returns, &now(), ""));
        std::fs::rename(self.folder.path(), &folder).map_err(|e| failed(&folder, e))?;
        // The folder has another name now, so there is nothing left to remove.
        let _ = self.folder.keep();
        for folder in [&*folder.join("templates"), &folder, &self.returns, self.dir] {
            sync_folder(folder);
        }
        self.files.sort();
        Ok(Kept {
            folder,
            header,
            files: self.files,
        })
    }
}

/// Brings the names in `folder` to the disk, so that a power cut does not take a kept return away.
/// Not every file system can do that, and Windows has no such call, so a failure does not count:
/// the answer only says whether it was done.
fn sync_folder(folder: &Path) -> bool {
    #[cfg(unix)]
    return File::open(folder).and_then(|f| f.sync_all()).is_ok();
    #[cfg(not(unix))]
    {
        let _ = folder;
        false
    }
}

fn read_header(zip: &mut zip::ZipArchive<File>) -> Result<ReturnHeader, ReturnError> {
    let entry = zip.by_name(HEADER_FILE).map_err(damaged)?;
    let mut text = Vec::new();
    entry
        .take(MAX_HEADER_BYTES)
        .read_to_end(&mut text)
        .map_err(damaged)?;
    // A newer version may have other fields, so its number is read on its own first.
    #[derive(Deserialize)]
    struct Version {
        protocol: u32,
    }
    let version: Version = serde_json::from_slice(&text).map_err(damaged)?;
    if version.protocol != PROTOCOL {
        return Err(ReturnError::OtherProtocol(version.protocol));
    }
    serde_json::from_slice(&text).map_err(damaged)
}

/// Writes `entry` to the new file `path` and flushes it to the disk. The size in the ZIP can lie, so
/// the bytes are counted.
fn unpack(entry: &mut impl Read, path: &Path, left: u64) -> Result<u64, ReturnError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| failed(folder, e))?;
    }
    let mut file = File::create_new(path).map_err(|e| failed(path, e))?;
    let mut piece = vec![0; 64 * 1024];
    let mut written = 0;
    loop {
        let read = entry.read(&mut piece).map_err(damaged)?;
        if read == 0 {
            break;
        }
        written += read as u64;
        if written > left {
            return Err(ReturnError::TooLarge);
        }
        file.write_all(&piece[..read])
            .map_err(|e| failed(path, e))?;
    }
    file.sync_all().map_err(|e| failed(path, e))?;
    Ok(written)
}

/// Whether a tablet may send the file `path`: a map, a track, an image or a world file right in the
/// project folder or in `templates/`.
fn is_accepted(path: &str) -> bool {
    let name = path.strip_prefix("templates/").unwrap_or(path);
    freemapper_fs::is_plain_name(name)
        && !name.starts_with('.')
        && ACCEPTED.iter().any(|e| has_extension(name, e))
}

/// The kept returns of the project that are not applied yet, oldest first.
pub fn pending(dir: &Path) -> Vec<Kept> {
    let returns = dir.join(RETURNS_DIR);
    if freemapper_fs::check_folder_inside(dir, &returns).is_err() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(&returns) else {
        return Vec::new();
    };
    let mut kept: Vec<Kept> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .filter(|folder| !folder.join(APPLIED_FILE).exists())
        .filter_map(load)
        .collect();
    kept.sort_by(|a, b| a.folder.cmp(&b.folder));
    kept
}

fn load(folder: PathBuf) -> Option<Kept> {
    let header = serde_json::from_slice(&std::fs::read(folder.join(HEADER_FILE)).ok()?).ok()?;
    let mut files = Vec::new();
    for prefix in ["", "templates/"] {
        let Ok(entries) = std::fs::read_dir(folder.join(prefix)) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            if entry.file_type().is_ok_and(|kind| kind.is_file())
                && let Ok(name) = entry.file_name().into_string()
            {
                files.push(format!("{prefix}{name}"));
            }
        }
    }
    files.retain(|path| is_accepted(path));
    files.sort();
    Some(Kept {
        folder,
        header,
        files,
    })
}

/// Brings the kept return into the project `dir`. It can be called again after a failure: what is
/// in the project already is [`Action::Unchanged`] then.
pub fn apply(dir: &Path, kept: &Kept) -> Result<Vec<FileOutcome>, ReturnError> {
    let _lock = lock::acquire(dir, Who::Cli).map_err(|e| match e {
        LockError::Held { .. } => ReturnError::Busy(e),
        LockError::Stuck | LockError::Io(_) => ReturnError::Failed(e.to_string()),
    })?;
    let time = now();
    let begun = kept.folder.join(BEGUN_FILE);
    let mut outcomes: Vec<FileOutcome> = std::fs::read(&begun)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default();
    let write = |path: &Path, outcomes: &[FileOutcome]| {
        let text = serde_json::to_vec_pretty(outcomes).map_err(damaged)?;
        freemapper_fs::write_inside(dir, path, &text).map_err(refused)
    };
    let mut failure = None;
    for path in &kept.files {
        if outcomes.iter().any(|done| done.path == *path) {
            continue;
        }
        match apply_file(dir, kept, path, &time) {
            Ok(outcome) => {
                outcomes.push(outcome);
                // The next try would find the file in its place and could no longer say that it
                // replaced a map. Without this note that is all that is lost.
                if kept.files.len() > 1 {
                    let _ = write(&begun, &outcomes);
                }
            }
            Err(error) => failure = failure.or(Some(error)),
        }
    }
    if let Some(error) = failure {
        return Err(error);
    }
    outcomes.sort_by(|a, b| a.path.cmp(&b.path));
    write(&kept.folder.join(APPLIED_FILE), &outcomes)?;
    let _ = std::fs::remove_file(&begun);
    Ok(outcomes)
}

/// Reads the returned map `path`. The reader takes the end of the file for the end of the map, so a
/// map that OOM could not write to its end would pass as one with fewer objects.
fn read_whole_map(path: &Path) -> Option<MapDocument> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(64))).ok()?;
    let mut end = Vec::new();
    file.read_to_end(&mut end).ok()?;
    if !end.trim_ascii_end().ends_with(b"</map>") {
        return None;
    }
    freemapper_omap::read::read_map_file(path).ok()
}

/// Backs up `target` and says whether it still has the SHA-256 `hash` it had when it was compared:
/// OOM may have saved it meanwhile, and then nothing may replace it.
fn back_up_if_unchanged(dir: &Path, target: &Path, hash: &str) -> Result<bool, ReturnError> {
    freemapper::project::back_up_file(dir, target)
        .map_err(|e| ReturnError::Failed(e.to_string()))?;
    let mut backup = target.as_os_str().to_owned();
    backup.push(".bak");
    for path in [Path::new(&backup), target] {
        if sha256_of(path).map_err(|e| failed(path, e))? != hash {
            return Ok(false);
        }
    }
    Ok(true)
}

fn apply_file(dir: &Path, kept: &Kept, path: &str, time: &str) -> Result<FileOutcome, ReturnError> {
    let from = kept.folder.join(path);
    let target = dir.join(path);
    let sent = sha256_of(&from).map_err(|e| failed(&from, e))?;
    let current = current_of(&target)?;
    let is_map = has_extension(path, "omap") || has_extension(path, "xmap");
    let returned = is_map.then(|| read_whole_map(&from)).flatten();
    let unreadable = is_map && returned.is_none();
    let mut outcome = FileOutcome {
        path: path.to_owned(),
        action: Action::Unchanged,
        stored_as: path.to_owned(),
        new_base: Some(sent.clone()),
        added: None,
        gone: None,
        unreadable,
    };
    if matches!(&current, Current::File(hash) if *hash == sent) {
        return Ok(outcome);
    }
    if let Some(returned) = &returned
        && matches!(current, Current::File(_))
        && let Ok(before) = freemapper_omap::read::read_map_file(&target)
    {
        let (added, gone) = differences(&before, returned);
        outcome.added = Some(added);
        outcome.gone = Some(gone);
    }

    let own = freemapper::project::is_own_template(path);
    let is_base = |hash: &str| {
        let base = kept.header.bases.get(path);
        base.is_some_and(|base| base.eq_ignore_ascii_case(hash))
    };
    let copy = |to: &Path| freemapper_fs::copy_inside(dir, &from, to).map_err(refused);
    let replaces = match &current {
        Current::File(hash) if !own && !unreadable && is_base(hash) => {
            back_up_if_unchanged(dir, &target, hash)?
        }
        _ => false,
    };
    match current {
        Current::Missing if !own => {
            copy(&target)?;
            outcome.action = Action::Stored;
        }
        Current::File(_) if replaces => {
            copy(&target)?;
            outcome.action = Action::Replaced;
        }
        _ => {
            outcome.new_base = None;
            if let Some(same) = beside_already(dir, path, &sent) {
                outcome.stored_as = same;
            } else {
                let (start, end) = beside_parts(path);
                outcome.stored_as = free_name(dir, &format!("{start}{time}"), &end);
                copy(&dir.join(&outcome.stored_as))?;
                outcome.action = Action::Beside;
            }
        }
    }
    Ok(outcome)
}

/// What the project has under the name of a returned file.
enum Current {
    Missing,
    /// A file with this SHA-256.
    File(String),
    /// A link or a folder, which nothing replaces.
    Other,
}

fn current_of(target: &Path) -> Result<Current, ReturnError> {
    Ok(match std::fs::symlink_metadata(target) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Current::Missing,
        Err(e) => return Err(failed(target, e)),
        Ok(found) if found.is_file() => {
            Current::File(sha256_of(target).map_err(|e| failed(target, e))?)
        }
        Ok(_) => Current::Other,
    })
}

/// `path` as the start and the end of the names its copies beside it get.
fn beside_parts(path: &str) -> (String, String) {
    let (stem, extension) = path.rsplit_once('.').unwrap_or((path, ""));
    (format!("{stem}-tablet-"), format!(".{extension}"))
}

/// A copy an earlier return left beside `path` with the content `hash`, if there is one: the tablet
/// sends a return again when the answer got lost.
fn beside_already(dir: &Path, path: &str, hash: &str) -> Option<String> {
    let (start, end) = beside_parts(path);
    let folder = if path.starts_with("templates/") {
        "templates/"
    } else {
        ""
    };
    std::fs::read_dir(dir.join(folder))
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| Some(format!("{folder}{}", entry.file_name().to_str()?)))
        .filter(|name| name.starts_with(&start) && name.ends_with(&end))
        .find(|name| sha256_of(&dir.join(name)).is_ok_and(|found| found == hash))
}

/// How many objects of `after` are not in `before`, and the other way round. Objects are the same
/// when symbol number, kind, coordinates and tags are; their order and part do not matter.
/// Of a tag key that stands twice only the last value counts, because OOM keeps only that one when
/// it saves a map; maps written before #775 have such keys.
fn differences(before: &MapDocument, after: &MapDocument) -> (usize, usize) {
    let mut balance: HashMap<String, i64> = HashMap::new();
    for (map, step) in [(after, 1), (before, -1)] {
        for object in map.parts.iter().flat_map(|part| &part.objects) {
            *balance.entry(key(map, object)).or_default() += step;
        }
    }
    let added: i64 = balance.values().map(|n| (*n).max(0)).sum();
    let gone: i64 = balance.values().map(|n| (*n).min(0)).sum();
    let count = |many: u64| usize::try_from(many).unwrap_or(usize::MAX);
    (count(added.unsigned_abs()), count(gone.unsigned_abs()))
}

fn key(map: &MapDocument, object: &MapObject) -> String {
    let tags: BTreeMap<_, _> = object
        .tags
        .iter()
        .map(|(key, value)| (key, value))
        .collect();
    let code = map.symbol_set.code_of(object.symbol_id);
    format!("{code:?} {:?} {:?} {tags:?}", object.kind, object.coords)
}

/// The local time as it stands in the names of folders and files.
fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d-%H%M%S").to_string()
}

/// The first name of `<start><end>`, `<start>-2<end>` and so on that nothing in `folder` has.
fn free_name(folder: &Path, start: &str, end: &str) -> String {
    let numbered = (2..).map(|number| format!("{start}-{number}{end}"));
    std::iter::once(format!("{start}{end}"))
        .chain(numbered)
        .find(|name| std::fs::symlink_metadata(folder.join(name)).is_err())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::files::project_id;
    use super::*;
    use zip::write::SimpleFileOptions;

    /// A map with a line of symbol 101 at each of `places`.
    fn map(places: &[i32]) -> String {
        let objects: String = places
            .iter()
            .map(|x| {
                format!(
                    r#"<object type="1" symbol="0"><coords count="2">{x} 0;{x} 9;</coords></object>"#
                )
            })
            .collect();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<map xmlns="http://openorienteering.org/apps/mapper/xml/v2" version="9"><notes></notes>
<georeferencing scale="4000"></georeferencing>
<colors count="1"><color priority="0" name="Brown" c="0" m="0.5" y="1" k="0" opacity="1"/></colors>
<barrier version="6" required="0.6.0">
<symbols count="1" id="ISSprOM"><symbol type="2" id="0" code="101" name="Contour"><line_symbol color="0" line_width="140"/></symbol></symbols>
<parts count="1" current="0"><part name="map"><objects count="{}">{objects}</objects></part></parts>
</barrier></map>"#,
            places.len()
        )
    }

    struct Project {
        dir: tempfile::TempDir,
    }

    impl Project {
        fn new(files: &[(&str, &str)]) -> Self {
            let project = Self {
                dir: tempfile::tempdir().expect("folder"),
            };
            for (path, content) in files {
                project.put(path, content);
            }
            project
        }

        fn dir(&self) -> &Path {
            self.dir.path()
        }

        fn id(&self) -> String {
            project_id(self.dir()).expect("id")
        }

        fn put(&self, path: &str, content: &str) {
            let path = self.dir().join(path);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
            std::fs::write(path, content).expect("file");
        }

        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.dir().join(path)).expect("file")
        }

        /// The names in the folder `path`, sorted.
        fn names(&self, path: &str) -> Vec<String> {
            let Ok(entries) = std::fs::read_dir(self.dir().join(path)) else {
                return Vec::new();
            };
            let mut names: Vec<String> = entries
                .map(|e| e.expect("entry").file_name().into_string().expect("name"))
                .collect();
            names.sort();
            names
        }

        /// The header of a tablet that fetched the project as it is now.
        fn header(&self) -> ReturnHeader {
            let files = super::super::files::shared_files(self.dir()).expect("files");
            ReturnHeader {
                protocol: PROTOCOL,
                project_id: self.id(),
                bases: files.into_iter().map(|f| (f.path, f.sha256)).collect(),
            }
        }

        fn send(&self, header: &ReturnHeader, files: &[(&str, &str)]) -> Vec<FileOutcome> {
            let kept = keep(self.dir(), &self.id(), zip_of(header, files)).expect("kept");
            apply(self.dir(), &kept).expect("applied")
        }

        /// The one file sent back, after it was fetched and `on_desktop` happened.
        fn send_one(&self, path: &str, content: &str, on_desktop: impl Fn()) -> FileOutcome {
            let header = self.header();
            on_desktop();
            let mut outcomes = self.send(&header, &[(path, content)]);
            assert_eq!(outcomes.len(), 1);
            outcomes.remove(0)
        }
    }

    fn zip_bytes(header: &ReturnHeader, files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let header = serde_json::to_string(header).expect("json");
        for (name, content) in [(HEADER_FILE, header.as_str())].iter().chain(files) {
            zip.start_file(*name, SimpleFileOptions::default())
                .expect("entry");
            zip.write_all(content.as_bytes()).expect("content");
        }
        zip.finish().expect("zip").into_inner()
    }

    fn file_of(bytes: &[u8]) -> File {
        let mut file = tempfile::tempfile().expect("file");
        file.write_all(bytes).expect("bytes");
        file.rewind().expect("start");
        file
    }

    fn zip_of(header: &ReturnHeader, files: &[(&str, &str)]) -> File {
        file_of(&zip_bytes(header, files))
    }

    #[test]
    fn a_return_of_another_version_says_which_side_to_update() {
        let lang = Lang::english();
        let says = |theirs| ReturnError::OtherProtocol(theirs).localize(&lang);
        let desktop = TEXTS.text(&lang, "cli-share-update-desktop", &[]);
        let app = TEXTS.text(&lang, "cli-share-update-app", &[]);
        assert_eq!(says(PROTOCOL + 1), desktop);
        assert_eq!(says(PROTOCOL), app);
        assert_eq!(says(0), app);
    }

    #[test]
    fn the_files_of_a_return_share_its_limit() {
        let project = Project::new(&[]);
        let mut unfinished = Unfinished::new(project.dir(), 6).expect("folder");
        let add = |unfinished: &mut Unfinished, name: &str| {
            unfinished.add(name.to_owned(), &mut &b"four"[..])
        };
        add(&mut unfinished, "a.gpx").expect("fits");
        let refused = add(&mut unfinished, "b.gpx");
        assert!(matches!(refused, Err(ReturnError::TooLarge)), "{refused:?}");
    }

    #[test]
    fn a_return_of_one_file_leaves_no_note_of_its_start() {
        let project = Project::new(&[]);
        let header = project.header();
        let zip = zip_of(&header, &[("a.gpx", "track")]);
        let kept = keep(project.dir(), &project.id(), zip).expect("kept");
        // The result cannot be written, so a note of the start would stay.
        std::fs::create_dir(kept.folder.join(APPLIED_FILE)).expect("folder");
        apply(project.dir(), &kept).expect_err("no result");
        assert!(!kept.folder.join(BEGUN_FILE).exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_cannot_be_looked_at_is_not_a_missing_one() {
        let project = Project::new(&[("templates", "a file")]);
        assert!(current_of(&project.dir().join("templates/a.gpx")).is_err());
    }

    #[test]
    fn the_time_in_names_has_date_and_seconds() {
        let time = now();
        let parsed = chrono::NaiveDateTime::parse_from_str(&time, "%Y-%m-%d-%H%M%S");
        assert!(parsed.is_ok(), "{time}");
    }

    #[test]
    fn a_return_is_kept_unchanged_before_anything_else() {
        let project = Project::new(&[("park.omap", "old")]);
        let header = project.header();
        let sent = [("Größe 2.gpx", "track"), ("templates/note.png", "image")];
        let kept = keep(project.dir(), &project.id(), zip_of(&header, &sent)).expect("kept");
        assert_eq!(kept.files, ["Größe 2.gpx", "templates/note.png"]);
        assert_eq!(kept.folder.parent(), Some(&*project.dir().join("returns")));
        for (path, content) in sent {
            assert_eq!(
                std::fs::read_to_string(kept.folder.join(path)).expect("file"),
                content
            );
            assert!(!project.dir().join(path).exists(), "{path}");
        }
        assert_eq!(pending(project.dir()), std::slice::from_ref(&kept));

        let second = keep(project.dir(), &project.id(), zip_of(&header, &sent)).expect("kept");
        assert_ne!(second.folder, kept.folder);
        assert_eq!(pending(project.dir()).len(), 2);

        apply(project.dir(), &kept).expect("applied");
        assert_eq!(pending(project.dir()), [second]);
        assert!(kept.folder.join("Größe 2.gpx").exists(), "still kept");
    }

    #[test]
    fn a_file_from_the_browser_never_replaces_one() {
        let project = Project::new(&[("park.omap", &map(&[1]))]);
        let kept = keep_file(
            project.dir(),
            &project.id(),
            "park.omap",
            file_of(map(&[2]).as_bytes()),
        );
        let outcomes = apply(project.dir(), &kept.expect("kept")).expect("applied");
        assert_eq!(outcomes[0].action, Action::Beside);
        assert_eq!(project.read("park.omap"), map(&[1]));
        assert!(matches!(
            keep_file(project.dir(), &project.id(), "../park.omap", file_of(b"")),
            Err(ReturnError::NotAccepted(_))
        ));
    }

    #[test]
    fn a_return_for_another_project_or_version_is_refused() {
        let project = Project::new(&[]);
        let refused = |header: &ReturnHeader| {
            let error = keep(
                project.dir(),
                &project.id(),
                zip_of(header, &[("a.gpx", "a")]),
            )
            .expect_err("error");
            assert_eq!(project.names("returns"), Vec::<String>::new());
            error
        };
        let mut header = project.header();
        header.project_id = "0".repeat(32);
        assert!(matches!(refused(&header), ReturnError::OtherProject));
        header.protocol = 2;
        assert!(matches!(refused(&header), ReturnError::OtherProtocol(2)));
    }

    #[test]
    fn only_maps_tracks_and_images_in_their_places_are_accepted() {
        let project = Project::new(&[]);
        let header = project.header();
        for path in [
            "../x.omap",
            "templates/../../x.omap",
            "/tmp/x.omap",
            "C:/x.omap",
            "templates\\x.omap",
            "freemapper.toml",
            "data/x.png",
            "templates/deep/x.png",
            "returns/x.omap",
            ".hidden.omap",
            "x.omap.bak",
            "templates/",
        ] {
            let error = keep(
                project.dir(),
                &project.id(),
                zip_of(&header, &[("good.gpx", ""), (path, "")]),
            )
            .expect_err(path);
            assert!(
                matches!(&error, ReturnError::NotAccepted(name) if name == path),
                "{path}: {error}"
            );
        }
        let twice = zip_of(&header, &[("a.gpx", "1"), ("A.gpx", "2")]);
        assert!(matches!(
            keep(project.dir(), &project.id(), twice),
            Err(ReturnError::NotAccepted(_))
        ));
        assert_eq!(project.names("returns"), Vec::<String>::new());
    }

    #[test]
    fn a_link_in_the_zip_is_refused() {
        let project = Project::new(&[]);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file(HEADER_FILE, SimpleFileOptions::default())
            .expect("entry");
        let header = serde_json::to_vec(&project.header()).expect("json");
        zip.write_all(&header).expect("content");
        zip.add_symlink("x.omap", "/etc/passwd", SimpleFileOptions::default())
            .expect("link");
        let bytes = zip.finish().expect("zip").into_inner();
        assert!(matches!(
            keep(project.dir(), &project.id(), file_of(&bytes)),
            Err(ReturnError::NotAccepted(name)) if name == "x.omap"
        ));
    }

    #[test]
    fn a_return_over_the_limit_is_refused() {
        assert_eq!(MAX_BYTES, 1024 * 1024 * 1024);
        let project = Project::new(&[]);
        let header = project.header();
        let files = [("a.gpx", "12345"), ("b.gpx", "12345")];
        let send = |max| keep_at_most(project.dir(), &project.id(), zip_of(&header, &files), max);
        assert!(matches!(send(9), Err(ReturnError::TooLarge)));
        assert_eq!(project.names("returns"), Vec::<String>::new());
        assert!(send(10).is_ok());
    }

    /// A device with the token cannot make the desktop write a folder of a hundred thousand
    /// empty files: the count is judged before the folder of the return exists.
    #[test]
    fn a_return_of_too_many_files_is_refused_before_anything_is_written() {
        assert_eq!(MAX_FILES, 1000);
        let project = Project::new(&[]);
        let header = project.header();
        let names: Vec<String> = (0..=MAX_FILES).map(|i| format!("t{i}.gpx")).collect();
        let files: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "")).collect();
        let send = |files| keep(project.dir(), &project.id(), zip_of(&header, files));
        let error = send(&files).expect_err("refused");
        assert!(matches!(error, ReturnError::TooMany), "{error}");
        assert_eq!(error.code(), "too-large");
        assert_eq!(
            error.localize(&Lang::english()),
            "more than 1000 files cannot be sent back at once"
        );
        assert!(!project.dir().join(RETURNS_DIR).exists());
        // As many as the limit are taken.
        assert_eq!(
            send(&files[..MAX_FILES]).expect("kept").files.len(),
            MAX_FILES
        );
    }

    #[test]
    fn the_bytes_are_counted_whatever_the_zip_says() {
        let folder = tempfile::tempdir().expect("folder");
        let unpacked = |name: &str, left| {
            unpack(&mut &b"12345"[..], &folder.path().join(name), left).map_err(|e| e.to_string())
        };
        assert_eq!(unpacked("a", 5), Ok(5));
        assert_eq!(unpacked("b", 4), Err(ReturnError::TooLarge.to_string()));
    }

    #[test]
    fn a_damaged_return_leaves_nothing() {
        let project = Project::new(&[]);
        let bytes = zip_bytes(
            &project.header(),
            &[("a.gpx", "some track"), ("b.gpx", "b")],
        );
        let refused = |bytes: &[u8]| {
            let error = keep(project.dir(), &project.id(), file_of(bytes)).expect_err("error");
            assert!(matches!(error, ReturnError::Damaged(_)), "{error}");
            assert_eq!(project.names("returns"), Vec::<String>::new());
        };
        refused(b"");
        refused(&bytes[..bytes.len() / 2]);
        // A byte of the content is another one: the checksum no longer fits.
        let mut flipped = bytes.clone();
        let content = bytes
            .windows(5)
            .position(|w| w == b"a.gpx")
            .expect("the entry")
            + 5;
        flipped[content] ^= 0x55;
        refused(&flipped);

        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("a.gpx", SimpleFileOptions::default())
            .expect("entry");
        refused(&zip.finish().expect("zip").into_inner());
    }

    #[test]
    fn an_untouched_map_is_replaced_and_backed_up() {
        let project = Project::new(&[("park.omap", &map(&[1, 2]))]);
        let outcome = project.send_one("park.omap", &map(&[1, 2, 3]), || {});
        assert_eq!(outcome.action, Action::Replaced);
        assert_eq!(outcome.stored_as, "park.omap");
        assert_eq!((outcome.added, outcome.gone), (Some(1), Some(0)));
        assert!(!outcome.unreadable);
        assert_eq!(project.read("park.omap"), map(&[1, 2, 3]));
        assert_eq!(project.read("park.omap.bak"), map(&[1, 2]));
        let hash = sha256_of(&project.dir().join("park.omap")).expect("hash");
        assert_eq!(outcome.new_base.as_deref(), Some(hash.as_str()));

        // The new base makes a second return of the day work.
        let mut header = project.header();
        header.bases.insert("park.omap".to_owned(), hash);
        let second = project.send(&header, &[("park.omap", &map(&[1, 3]))]);
        assert_eq!(second[0].action, Action::Replaced);
        assert_eq!((second[0].added, second[0].gone), (Some(0), Some(1)));
        assert_eq!(project.read("park.omap.bak"), map(&[1, 2, 3]));
        assert_eq!(project.read("park.omap.bak.1"), map(&[1, 2]));
    }

    #[test]
    fn a_map_changed_on_the_desktop_stays_and_the_other_lies_beside() {
        let project = Project::new(&[("park.omap", &map(&[1]))]);
        let on_desktop = || project.put("park.omap", &map(&[1, 5]));
        let outcome = project.send_one("park.omap", &map(&[1, 9]), on_desktop);
        assert_eq!(outcome.action, Action::Beside);
        assert!(outcome.stored_as.starts_with("park-tablet-"));
        assert!(outcome.stored_as.ends_with(".omap"));
        assert_eq!(outcome.new_base, None);
        assert_eq!((outcome.added, outcome.gone), (Some(1), Some(1)));
        assert_eq!(project.read("park.omap"), map(&[1, 5]));
        assert_eq!(project.read(&outcome.stored_as), map(&[1, 9]));
    }

    #[test]
    fn a_file_without_a_base_lies_beside() {
        let project = Project::new(&[("park.omap", &map(&[1]))]);
        let mut header = project.header();
        header.bases.clear();
        let outcomes = project.send(&header, &[("park.omap", &map(&[2]))]);
        assert_eq!(outcomes[0].action, Action::Beside);
        assert_eq!(project.read("park.omap"), map(&[1]));
    }

    #[test]
    fn a_folder_under_the_name_of_a_file_is_not_replaced() {
        let project = Project::new(&[("track.gpx/inside", "x")]);
        let outcomes = project.send(&project.header(), &[("track.gpx", "track")]);
        assert_eq!(outcomes[0].action, Action::Beside);
        assert_eq!(project.read("track.gpx/inside"), "x");
    }

    #[test]
    fn a_free_name_is_counted_up() {
        let project = Project::new(&[("a.gpx", ""), ("a-2.gpx", "")]);
        assert_eq!(free_name(project.dir(), "a", ".gpx"), "a-3.gpx");
        assert_eq!(free_name(project.dir(), "b", ".gpx"), "b.gpx");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_is_brought_to_the_disk() {
        let dir = tempfile::tempdir().expect("folder");
        assert!(sync_folder(dir.path()));
        assert!(!sync_folder(&dir.path().join("none")));
    }

    #[test]
    fn a_new_file_is_stored_and_a_known_one_is_left() {
        let project = Project::new(&[("same.gpx", "same")]);
        let sent = [("same.gpx", "same"), ("templates/new.gpx", "new")];
        let outcomes = project.send(&project.header(), &sent);
        assert_eq!(outcomes[0].action, Action::Unchanged);
        assert_eq!(outcomes[1].action, Action::Stored);
        assert!(outcomes.iter().all(|o| o.new_base.is_some()));
        assert_eq!(project.read("templates/new.gpx"), "new");
        assert!(!project.dir().join("same.gpx.bak").exists());
    }

    #[test]
    fn files_freemapper_writes_are_never_replaced() {
        let own = [
            "templates/candidates-paths.omap",
            "templates/orthophoto.jpg",
            "templates/slope.pgw",
        ];
        let files: Vec<_> = own.iter().map(|path| (*path, "old")).collect();
        let project = Project::new(&files);
        let mut sent: Vec<_> = own.iter().map(|path| (*path, "tablet")).collect();
        // Not there now, but the next run could write it.
        sent.push(("templates/paper-frame.omap", "tablet"));
        for outcome in project.send(&project.header(), &sent) {
            assert_eq!(outcome.action, Action::Beside, "{}", outcome.path);
            assert_eq!(project.read(&outcome.stored_as), "tablet");
        }
        for path in own {
            assert_eq!(project.read(path), "old");
        }
        assert!(!project.dir().join("templates/paper-frame.omap").exists());
    }

    #[test]
    fn a_map_nobody_can_read_replaces_nothing() {
        let project = Project::new(&[("park.omap", &map(&[1]))]);
        // The second one ends between two tags, as when the tablet was full while OOM saved.
        let whole = map(&[1, 2]);
        let cut = &whole[..whole.find("</object>").expect("an object") + "</object>".len()];
        for content in ["<map", cut] {
            let outcome = project.send_one("park.omap", content, || {});
            assert_eq!(outcome.action, Action::Beside);
            assert!(outcome.unreadable);
            assert_eq!((outcome.added, outcome.gone), (None, None));
            assert_eq!(project.read("park.omap"), map(&[1]));
        }
        let outcome = project.send_one("park.omap", &format!("{whole}\n"), || {});
        assert_eq!(outcome.action, Action::Replaced);
    }

    #[test]
    fn a_map_saved_during_the_comparison_is_not_replaced() {
        let project = Project::new(&[("park.omap", "saved meanwhile")]);
        let target = project.dir().join("park.omap");
        let now = sha256_of(&target).expect("hash");
        let unchanged = |hash| back_up_if_unchanged(project.dir(), &target, hash).expect("backup");
        assert!(unchanged(&now));
        assert!(!unchanged("the hash of the comparison"));
    }

    #[test]
    fn what_was_done_before_a_failure_is_still_told_after_it() {
        let project = Project::new(&[("park.omap", &map(&[1]))]);
        let header = project.header();
        // A file where the folder belongs: the second file cannot be stored.
        project.put("templates", "in the way");
        let sent = [
            ("park.omap", &*map(&[2])),
            ("templates/a.png", "a"),
            ("z.gpx", "z"),
        ];
        let kept = keep(project.dir(), &project.id(), zip_of(&header, &sent)).expect("kept");
        assert!(matches!(
            apply(project.dir(), &kept),
            Err(ReturnError::Failed(_))
        ));
        assert_eq!(project.read("park.omap"), map(&[2]));
        assert_eq!(project.read("z.gpx"), "z", "the others do not wait for it");
        std::fs::remove_file(project.dir().join("templates")).expect("removed");
        let again = pending(project.dir());
        assert_eq!(again, std::slice::from_ref(&kept));
        let outcomes = apply(project.dir(), &again[0]).expect("applied");
        let actions: Vec<_> = outcomes.iter().map(|o| (&*o.path, o.action)).collect();
        assert_eq!(
            actions,
            [
                ("park.omap", Action::Replaced),
                ("templates/a.png", Action::Stored),
                ("z.gpx", Action::Stored),
            ]
        );
        assert!(pending(project.dir()).is_empty());
        assert!(!kept.folder.join(BEGUN_FILE).exists());
    }

    #[test]
    fn the_same_return_twice_changes_nothing() {
        let project = Project::new(&[("a.omap", &map(&[1])), ("b.omap", &map(&[1]))]);
        let header = project.header();
        project.put("b.omap", &map(&[1, 2]));
        let sent = [("a.omap", &*map(&[3])), ("b.omap", &*map(&[3]))];
        let first = project.send(&header, &sent);
        assert_eq!(first[0].action, Action::Replaced);
        assert_eq!(first[1].action, Action::Beside);
        let names = project.names("");
        let second = project.send(&header, &sent);
        assert!(second.iter().all(|o| o.action == Action::Unchanged));
        assert_eq!(second[0].new_base, first[0].new_base);
        assert_eq!(second[1].stored_as, first[1].stored_as);
        assert_eq!(second[1].new_base, None);
        assert_eq!(project.names(""), names);
    }

    #[test]
    fn a_return_waits_while_a_run_holds_the_project() {
        let project = Project::new(&[]);
        let kept = keep(
            project.dir(),
            &project.id(),
            zip_of(&project.header(), &[("a.gpx", "a")]),
        )
        .expect("kept");
        let lock = lock::acquire(project.dir(), Who::Mcp).expect("lock");
        assert!(matches!(
            apply(project.dir(), &kept),
            Err(ReturnError::Busy(_))
        ));
        assert_eq!(pending(project.dir()), std::slice::from_ref(&kept));
        assert!(!project.dir().join("a.gpx").exists());
        drop(lock);
        assert_eq!(
            apply(project.dir(), &kept).expect("applied")[0].action,
            Action::Stored
        );
        assert!(pending(project.dir()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_project_is_not_followed() {
        let elsewhere = tempfile::tempdir().expect("folder");
        std::fs::write(elsewhere.path().join("x.gpx"), "theirs").expect("file");
        let project = Project::new(&[]);
        std::os::unix::fs::symlink(elsewhere.path().join("x.gpx"), project.dir().join("x.gpx"))
            .expect("link");
        let outcomes = project.send(&project.header(), &[("x.gpx", "mine")]);
        assert_eq!(outcomes[0].action, Action::Beside);
        let theirs = std::fs::read_to_string(elsewhere.path().join("x.gpx")).expect("file");
        assert_eq!(theirs, "theirs");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_returns_folder_is_refused() {
        let elsewhere = tempfile::tempdir().expect("folder");
        let project = Project::new(&[]);
        std::os::unix::fs::symlink(elsewhere.path(), project.dir().join("returns")).expect("link");
        assert!(matches!(
            keep(
                project.dir(),
                &project.id(),
                zip_of(&project.header(), &[("a.gpx", "a")])
            ),
            Err(ReturnError::Failed(_))
        ));
        assert_eq!(
            std::fs::read_dir(elsewhere.path()).expect("list").count(),
            0
        );
    }

    #[test]
    fn objects_compare_by_symbol_place_and_tags() {
        let read = |xml: &str| freemapper_omap::read::read_map(xml).expect("map");
        let differ = |a: &str, b: &str| differences(&read(a), &read(b));
        assert_eq!(differ(&map(&[1, 2]), &map(&[2, 1])), (0, 0));
        assert_eq!(differ(&map(&[1, 1]), &map(&[1])), (0, 1));
        assert_eq!(differ(&map(&[1]), &map(&[1, 1, 1])), (2, 0));
        let other_symbol = map(&[1]).replace(r#"code="101""#, r#"code="102""#);
        assert_eq!(differ(&map(&[1]), &other_symbol), (1, 1));
        let tagged = map(&[1]).replace("<coords", r#"<tags><t k="name">x</t></tags><coords"#);
        assert_eq!(differ(&map(&[1]), &tagged), (1, 1));
    }

    /// OOM keeps one value per tag key when it saves a map, the last one. freemapper up to 0.42.0
    /// wrote some keys twice on one object; such an object has not changed (#775).
    #[test]
    fn a_tag_key_that_stood_twice_is_no_change_after_oom_saved_the_map() {
        let read = |xml: &str| freemapper_omap::read::read_map(xml).expect("map");
        let tagged = |tags: &str| {
            read(&map(&[1]).replace("<coords", &format!("<tags>{tags}</tags><coords")))
        };
        let twice = tagged(r#"<t k="a">1</t><t k="b">x</t><t k="a">2</t>"#);
        assert_eq!(
            differences(&twice, &tagged(r#"<t k="a">2</t><t k="b">x</t>"#)),
            (0, 0)
        );
        assert_eq!(
            differences(&twice, &tagged(r#"<t k="a">3</t><t k="b">x</t>"#)),
            (1, 1)
        );
    }
}
