// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a share offers: the maps of the project folder and the files of `templates/`.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use serde::Serialize;
use sha2::{Digest as _, Sha256};

/// Holds the random id of a project, below the project folder.
const ID_FILE: &str = "data/transfer-id";

/// One file a tablet may fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SharedFile {
    /// Below the project folder, with `/` on every system.
    pub path: String,
    pub size: u64,
    /// In lower-case hex.
    pub sha256: String,
}

/// The paths of the maps in `dir` and the files in its `templates` folder, sorted. Links, hidden
/// files and backups are left out, and so is a name that is not valid Unicode: no URL could name it.
pub fn shared_paths(dir: &Path) -> anyhow::Result<Vec<String>> {
    let mut found = file_names(dir)?;
    found.retain(|name| has_extension(name, "omap"));
    let templates = dir.join("templates");
    if templates.is_dir() && freemapper_fs::check_folder_inside(dir, &templates).is_ok() {
        let names = file_names(&templates)?;
        found.extend(names.into_iter().map(|name| format!("templates/{name}")));
    }
    found.sort();
    Ok(found)
}

/// [`shared_paths`] with the size and the hash of each file.
pub fn shared_files(dir: &Path) -> anyhow::Result<Vec<SharedFile>> {
    let mut files = Vec::new();
    for path in shared_paths(dir)? {
        files.extend(describe(dir, path)?);
    }
    Ok(files)
}

/// Whether `error` comes from a file that is not there.
pub(super) fn is_missing(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

/// The random id of the project in `dir`, 32 hex digits. The first call writes it; a file that
/// holds something else is replaced. One that cannot be read is an error: with a new id every tablet
/// that fetched the project before could no longer send back.
pub fn project_id(dir: &Path) -> anyhow::Result<String> {
    let path = dir.join(ID_FILE);
    match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(anyhow::Error::new(e).context(path.display().to_string())),
        Ok(stored) => {
            let stored = String::from_utf8_lossy(&stored);
            if freemapper_fs::check_source(dir, &path).is_ok() && is_id(stored.trim()) {
                return Ok(stored.trim().to_owned());
            }
        }
    }
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random source: {e}"))?;
    let id = hex(&bytes);
    freemapper_fs::write_inside(dir, &path, format!("{id}\n").as_bytes())
        .map_err(|(path, e)| anyhow::Error::new(e).context(path.display().to_string()))?;
    Ok(id)
}

/// The SHA-256 of the file `path` in lower-case hex, read in pieces.
pub fn sha256_of(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut piece = vec![0; 64 * 1024];
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(hex(&hash.finalize())),
            read => hash.update(&piece[..read]),
        }
    }
}

/// `None` when a map run or OOM took the file away after it was listed.
fn describe(dir: &Path, path: String) -> anyhow::Result<Option<SharedFile>> {
    let full: PathBuf = dir.join(&path);
    let read = || Ok::<_, std::io::Error>((std::fs::metadata(&full)?.len(), sha256_of(&full)?));
    match read().with_context(|| full.display().to_string()) {
        Err(e) if is_missing(&e) => Ok(None),
        read => {
            let (size, sha256) = read?;
            Ok(Some(SharedFile { path, size, sha256 }))
        }
    }
}

/// The names of the ordinary files in `folder` that may be shared.
fn file_names(folder: &Path) -> anyhow::Result<Vec<String>> {
    let entries = std::fs::read_dir(folder).with_context(|| folder.display().to_string())?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.with_context(|| folder.display().to_string())?;
        // `file_type` does not follow a link, so a link is no file here.
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        if let Ok(name) = entry.file_name().into_string()
            && !name.starts_with('.')
            && !is_backup(&name)
            // What a map run has not finished writing.
            && !has_extension(&name, "part")
        {
            names.push(name);
        }
    }
    Ok(names)
}

/// Whether `name` is a backup: `<file>.bak`, `<file>.bak.1` and so on.
fn is_backup(name: &str) -> bool {
    let stem = match name.rsplit_once('.') {
        Some((stem, number)) if number.bytes().all(|b| b.is_ascii_digit()) => stem,
        _ => name,
    };
    has_extension(stem, "bak")
}

pub(super) fn has_extension(name: &str, extension: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

fn is_id(text: &str) -> bool {
    text.len() == 32
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listed_path_that_cannot_be_read_is_an_error() {
        let dir = tempfile::tempdir().expect("folder");
        std::fs::create_dir(dir.path().join("a.omap")).expect("folder");
        assert!(describe(dir.path(), "a.omap".to_owned()).is_err());
    }

    #[test]
    fn numbered_backups_are_backups() {
        for backup in ["a.omap.bak", "a.omap.bak.1", "a.omap.BAK.12"] {
            assert!(is_backup(backup), "{backup}");
        }
        for other in ["a.omap", "a.bak.omap", "a.omap.1"] {
            assert!(!is_backup(other), "{other}");
        }
    }

    #[test]
    fn an_id_is_32_lower_case_hex_digits() {
        assert!(is_id("0123456789abcdef0123456789abcdef"));
        for other in [
            "0123456789abcdef0123456789abcde",
            "0123456789abcdef0123456789abcdeg",
            "0123456789ABCDEF0123456789ABCDEF",
        ] {
            assert!(!is_id(other), "{other}");
        }
    }

    fn put(dir: &Path, path: &str, content: &str) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, content).expect("file");
    }

    fn paths(dir: &Path) -> Vec<String> {
        let files = shared_files(dir).expect("files");
        files.into_iter().map(|file| file.path).collect()
    }

    #[test]
    fn maps_and_templates_are_shared_and_nothing_else() {
        let dir = tempfile::tempdir().expect("folder");
        for path in [
            "park.omap",
            "Größe 2.omap",
            "templates/slope.png",
            "templates/slope.pgw",
            "templates/candidates-paths.omap",
            // Not shared:
            "park.omap.bak",
            "park.omap.bak.1",
            "old.bak.omap.bak",
            ".hidden.omap",
            "park.pdf",
            "freemapper.toml",
            "data/buildings.omap",
            "returns/2026-12-28/park.omap",
            "templates/.DS_Store",
            "templates/slope.png.bak",
            "templates/slope.png.4711.0.part",
            "templates/more/deep.png",
        ] {
            put(dir.path(), path, path);
        }
        assert_eq!(
            paths(dir.path()),
            [
                "Größe 2.omap",
                "park.omap",
                "templates/candidates-paths.omap",
                "templates/slope.pgw",
                "templates/slope.png",
            ]
        );
    }

    #[test]
    fn a_file_carries_its_size_and_hash() {
        let dir = tempfile::tempdir().expect("folder");
        put(dir.path(), "a.omap", "abc");
        assert_eq!(
            shared_files(dir.path()).expect("files"),
            [SharedFile {
                path: "a.omap".to_owned(),
                size: 3,
                sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                    .to_owned(),
            }]
        );
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_shared() {
        let dir = tempfile::tempdir().expect("folder");
        let elsewhere = tempfile::tempdir().expect("folder");
        put(elsewhere.path(), "secret.omap", "secret");
        let link = |to: &Path, name: &str| {
            std::os::unix::fs::symlink(to, dir.path().join(name)).expect("link");
        };
        link(&elsewhere.path().join("secret.omap"), "link.omap");
        link(elsewhere.path(), "templates");
        assert!(paths(dir.path()).is_empty());
    }

    #[test]
    fn a_missing_project_folder_is_an_error() {
        let dir = tempfile::tempdir().expect("folder");
        assert!(shared_files(&dir.path().join("none")).is_err());
    }

    #[test]
    fn the_project_id_is_written_once() {
        let dir = tempfile::tempdir().expect("folder");
        let id = project_id(dir.path()).expect("id");
        assert!(is_id(&id), "{id}");
        assert_eq!(project_id(dir.path()).expect("id"), id);
        let stored = std::fs::read_to_string(dir.path().join(ID_FILE)).expect("file");
        assert_eq!(stored.trim(), id);

        let other = tempfile::tempdir().expect("folder");
        assert_ne!(project_id(other.path()).expect("id"), id);
    }

    #[test]
    fn a_project_id_that_cannot_be_read_is_not_replaced() {
        let dir = tempfile::tempdir().expect("folder");
        std::fs::create_dir_all(dir.path().join(ID_FILE)).expect("folder");
        assert!(project_id(dir.path()).is_err());
    }

    #[test]
    fn only_a_file_that_is_gone_is_missing() {
        let error = |kind| anyhow::Error::new(std::io::Error::from(kind)).context("park.omap");
        assert!(is_missing(&error(std::io::ErrorKind::NotFound)));
        assert!(!is_missing(&error(std::io::ErrorKind::PermissionDenied)));
    }

    #[test]
    fn a_listed_file_that_is_gone_is_not_described() {
        let dir = tempfile::tempdir().expect("folder");
        let gone = describe(dir.path(), "gone.omap".to_owned()).expect("no error");
        assert_eq!(gone, None);
    }

    /// Writing would succeed here, so only the refused read keeps the id.
    #[cfg(unix)]
    #[test]
    fn a_project_id_without_the_right_to_read_it_is_not_replaced() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("folder");
        let id = project_id(dir.path()).expect("id");
        let path = dir.path().join(ID_FILE);
        let mode = |mode| {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("mode");
        };
        mode(0o000);
        // Root reads it all the same.
        if std::fs::read(&path).is_err() {
            assert!(project_id(dir.path()).is_err());
        }
        mode(0o600);
        assert_eq!(project_id(dir.path()).expect("id"), id);
    }

    #[test]
    fn a_damaged_project_id_is_replaced() {
        let dir = tempfile::tempdir().expect("folder");
        put(dir.path(), ID_FILE, "../../etc");
        let id = project_id(dir.path()).expect("id");
        assert!(is_id(&id), "{id}");
        assert_eq!(project_id(dir.path()).expect("id"), id);
    }
}
