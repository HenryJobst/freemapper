// SPDX-License-Identifier: AGPL-3.0-or-later

//! One run per project folder across processes (ADR 0090, closing the gap named in ADR 0009).
//!
//! `<project>/.freemapper-run.lock` is created exclusively by whoever starts a run, a fetch, a
//! derive, an export or an area save. The holder touches the file every 2 seconds; a lock
//! nobody touched for 60 seconds is stale. After the computer slept, the lock of a run that goes
//! on looks stale as well, so whoever finds a stale one waits for the next touch before taking it
//! over. There is no check whether a process with the stored id still lives: that needs `unsafe`
//! or a platform crate, and a crashed holder costs at most one minute and that wait. A lock of the
//! system (`File::try_lock`) is no help: on Windows it keeps others from reading the file, and
//! some network drives have none.
//!
//! The file holds `{pid, started, who}` and nothing else (no path, no user name). The lock path
//! is fixed; no request names it. A lock path that is a link is replaced, never followed, and a
//! project folder whose own path leads out through a link is refused (`freemapper-fs` checks).
//!
//! The claim is `OpenOptions::create_new`, not `freemapper_fs::create_new_file`: that one
//! removes an existing entry first (it is made for downloads), which would steal a live lock.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::errors::Localize;
use crate::text::{FluentValue, Lang, TEXTS, v};

/// The lock file in the project folder.
pub const LOCK_NAME: &str = ".freemapper-run.lock";

/// A lock nobody touched for this long is stale.
pub const STALE_AFTER: Duration = Duration::from_secs(60);

/// How often the holder touches the file.
pub const HEARTBEAT: Duration = Duration::from_secs(2);

/// How often a claim is tried again after a stale lock was removed or a rival was faster.
const ATTEMPTS: usize = 4;

/// The most the lock file may hold; a longer file is not ours.
const MAX_CONTENT_BYTES: u64 = 4096;

/// Who holds a lock; named in the message of the one who is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    /// A command in a terminal.
    Cli,
    /// The MCP server (an AI agent).
    Mcp,
    /// The area selection page.
    Page,
}

impl Who {
    fn code(self) -> &'static str {
        match self {
            Who::Cli => "cli",
            Who::Mcp => "mcp",
            Who::Page => "page",
        }
    }
}

#[derive(Debug)]
pub enum LockError {
    /// Another run holds the folder. `who` is `cli`, `mcp`, `page` or `unknown`.
    Held { who: String, since_seconds: u64 },
    /// Something other than a lock file is in the way and could not be removed.
    Stuck,
    /// The system's message.
    Io(String),
}

impl Localize for LockError {
    fn localize(&self, lang: &Lang) -> String {
        let text = |id: &str, args: &[(&str, FluentValue)]| TEXTS.text(lang, id, args);
        match self {
            LockError::Held { who, since_seconds } => {
                let started = chrono::Local::now()
                    - chrono::Duration::seconds(i64::try_from(*since_seconds).unwrap_or(i64::MAX));
                let who = match who.as_str() {
                    "cli" => text("cli-lock-who-cli", &[]),
                    "mcp" => text("cli-lock-who-mcp", &[]),
                    "page" => text("cli-lock-who-page", &[]),
                    _ => text("cli-lock-who-unknown", &[]),
                };
                text(
                    "cli-lock-held",
                    &[("time", v(started.format("%H:%M"))), ("who", v(who))],
                )
            }
            LockError::Stuck => text(
                "cli-lock-failed",
                &[("error", v(text("cli-lock-stuck", &[])))],
            ),
            LockError::Io(error) => text("cli-lock-failed", &[("error", v(error))]),
        }
    }
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.localize(&crate::text::lang()))
    }
}

impl std::error::Error for LockError {}

fn io_error(error: impl std::fmt::Display) -> LockError {
    LockError::Io(error.to_string())
}

/// What the lock file says.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Content {
    pid: u32,
    /// Unix seconds.
    started: u64,
    who: String,
}

fn unix_seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The lock of a project folder; released when dropped.
#[derive(Debug)]
pub struct FolderLock {
    path: PathBuf,
    /// The text written into the file; tells our file from a successor's.
    content: String,
    file: Option<std::fs::File>,
    stop: Option<mpsc::Sender<()>>,
    beat: Option<JoinHandle<()>>,
}

/// Releases a lock by hand (a stop signal), only while the file is still ours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Releaser {
    path: PathBuf,
    content: String,
}

impl Releaser {
    pub fn release(&self) {
        let ours = std::fs::symlink_metadata(&self.path).is_ok_and(|m| m.is_file())
            && read_limited(&self.path).is_some_and(|c| c == self.content);
        if ours {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

impl FolderLock {
    pub fn releaser(&self) -> Releaser {
        Releaser {
            path: self.path.clone(),
            content: self.content.clone(),
        }
    }
}

/// The locks a process holds, so that a process that must end at once can free them: a run on
/// another thread owns its lock, and `std::process::exit` runs no destructor.
#[derive(Debug, Default)]
struct Held(std::sync::Mutex<Vec<Releaser>>);

impl Held {
    const fn new() -> Self {
        Self(std::sync::Mutex::new(Vec::new()))
    }

    fn list(&self) -> std::sync::MutexGuard<'_, Vec<Releaser>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn add(&self, releaser: Releaser) {
        self.list().push(releaser);
    }

    fn remove(&self, releaser: &Releaser) {
        self.list().retain(|held| held != releaser);
    }

    #[cfg(test)]
    fn holds(&self, releaser: &Releaser) -> bool {
        self.list().contains(releaser)
    }

    fn release_all(&self) {
        for releaser in self.list().drain(..) {
            releaser.release();
        }
    }
}

/// The locks of this process.
static HELD: Held = Held::new();

/// Frees every folder lock this process holds. For a process that ends at once
/// (`std::process::exit` after a stop signal); the guards stay where they are and find their
/// files gone.
pub fn release_all() {
    HELD.release_all();
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        HELD.remove(&self.releaser());
        drop(self.stop.take());
        if let Some(beat) = self.beat.take() {
            let _ = beat.join();
        }
        drop(self.file.take());
        self.releaser().release();
    }
}

/// The text of the regular file `path`, if it is short.
fn read_limited(path: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MAX_CONTENT_BYTES)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Takes the lock of the project folder `dir` for `who`.
pub fn acquire(dir: &Path, who: Who) -> Result<FolderLock, LockError> {
    acquire_with(dir, who, &SystemTime::now, HEARTBEAT)
}

/// Takes the lock for a command that a stop signal ends (Ctrl+C, SIGTERM, SIGHUP): the lock
/// file goes away then too, so the next start does not wait out the minute of a stale lock. The
/// process listens for the signals before it takes the lock.
pub fn acquire_for_command(dir: &Path, who: Who) -> Result<FolderLock, LockError> {
    crate::stop::exit_on_stop_signal();
    acquire(dir, who)
}

/// Whether another run holds the lock of `dir`, without taking it: a reader that must not keep
/// a run from starting looks only. A stale lock or something that is no lock file counts as free,
/// as [`acquire`] would take its place.
pub fn check_free(dir: &Path) -> Result<(), LockError> {
    match inspect(&dir.join(LOCK_NAME), &SystemTime::now)? {
        Seen::Live { who, since_seconds } => Err(LockError::Held { who, since_seconds }),
        Seen::Gone | Seen::Junk | Seen::Stale => Ok(()),
    }
}

/// What is at the lock path.
enum Seen {
    Gone,
    /// A link, a folder or the like: not a lock file.
    Junk,
    Live {
        who: String,
        since_seconds: u64,
    },
    Stale,
}

fn inspect(path: &Path, now: &dyn Fn() -> SystemTime) -> Result<Seen, LockError> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Seen::Gone),
        Err(e) => return Err(io_error(e)),
    };
    if !meta.is_file() {
        return Ok(Seen::Junk);
    }
    let modified = meta.modified().map_err(io_error)?;
    let now = now();
    // A time in the future (clocks differ a little) is fresh up to the stale limit.
    let stale = match now.duration_since(modified) {
        Ok(age) => age > STALE_AFTER,
        Err(ahead) => ahead.duration() > STALE_AFTER,
    };
    if stale {
        return Ok(Seen::Stale);
    }
    let untouched = now.duration_since(modified).unwrap_or_default();
    let content: Option<Content> =
        read_limited(path).and_then(|text| serde_json::from_str(&text).ok());
    Ok(match content {
        Some(c) if matches!(c.who.as_str(), "cli" | "mcp" | "page") => Seen::Live {
            since_seconds: unix_seconds(now).saturating_sub(c.started),
            who: c.who,
        },
        _ => Seen::Live {
            who: "unknown".into(),
            since_seconds: untouched.as_secs(),
        },
    })
}

/// Whether the holder of the stale lock `path` touches it, or gives it back, within two and a half
/// heartbeats: it lives, and the computer has only slept.
fn stirs(path: &Path, heartbeat: Duration) -> bool {
    let touched = || std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let before = touched();
    let step = heartbeat / 10;
    (0..25).any(|_| {
        std::thread::sleep(step);
        touched() != before
    })
}

/// Takes what lies at the lock path `path` and is no living lock out of the way. A look and a
/// removal are two steps, and between them another start can take the stale lock over: the
/// removal would then take the fresh lock of a living run. So the file is moved aside, which
/// takes whatever lies there in that instant, and looked at under its new name. A living lock
/// goes back to its place; everything else is deleted.
///
/// Three starts in the same instant can still end with two runs: the place of the lock moved
/// aside is free until it is back.
fn clear(dir: &Path, path: &Path, now: &dyn Fn() -> SystemTime) -> Result<(), LockError> {
    static ASIDE: AtomicU64 = AtomicU64::new(0);
    let aside = dir.join(format!(
        "{LOCK_NAME}.{}-{}.stale",
        std::process::id(),
        ASIDE.fetch_add(1, Ordering::Relaxed)
    ));
    match std::fs::rename(path, &aside) {
        Ok(()) => {}
        // Another start was faster.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        // The folder takes no second name: the removal in place, as good as it gets there.
        Err(_) => {
            freemapper_fs::remove_inside(dir, path);
            return Ok(());
        }
    }
    let seen = inspect(&aside, now);
    if matches!(seen, Ok(Seen::Live { .. })) {
        // A link does not replace a lock a third start wrote meanwhile; a file system without
        // links gets the move back when the place is free.
        if std::fs::hard_link(&aside, path).is_err() && std::fs::symlink_metadata(path).is_err() {
            let _ = std::fs::rename(&aside, path);
        }
    }
    freemapper_fs::remove_inside(dir, &aside);
    if std::fs::symlink_metadata(&aside).is_ok() && std::fs::symlink_metadata(path).is_err() {
        // What cannot be deleted (a folder) keeps its place, and the start reports it.
        let _ = std::fs::rename(&aside, path);
    }
    seen.map(|_| ())
}

/// [`acquire`] with the clock that judges staleness and the heartbeat interval injected.
fn acquire_with(
    dir: &Path,
    who: Who,
    now: &dyn Fn() -> SystemTime,
    heartbeat: Duration,
) -> Result<FolderLock, LockError> {
    let path = dir.join(LOCK_NAME);
    freemapper_fs::check_inside(dir, &path).map_err(|(_, e)| io_error(e))?;
    let content = serde_json::to_string(&Content {
        pid: std::process::id(),
        started: unix_seconds(now()),
        who: who.code().to_string(),
    })
    .map_err(io_error)?;
    let mut last = None;
    for _ in 0..ATTEMPTS {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                if let Err(e) = file
                    .write_all(content.as_bytes())
                    .and_then(|()| file.flush())
                {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(io_error(e));
                }
                return Ok(guard(path, content, file, heartbeat));
            }
            // Windows reports a file that is about to be deleted as denied; either way something
            // is there, and the next look says what.
            Err(e)
                if e.kind() == std::io::ErrorKind::AlreadyExists
                    || std::fs::symlink_metadata(&path).is_ok() => {}
            Err(e) => return Err(io_error(e)),
        }
        match inspect(&path, now)? {
            Seen::Gone => {}
            Seen::Live { who, since_seconds } => {
                return Err(LockError::Held { who, since_seconds });
            }
            Seen::Stale if stirs(&path, heartbeat) => {}
            Seen::Junk | Seen::Stale => {
                // Look again right before removing: the holder may have touched it meanwhile.
                if !matches!(inspect(&path, now)?, Seen::Live { .. }) {
                    clear(dir, &path, now)?;
                    if std::fs::symlink_metadata(&path).is_ok() {
                        last = Some(LockError::Stuck);
                    }
                }
            }
        }
    }
    Err(last.unwrap_or(LockError::Stuck))
}

/// Starts the heartbeat for the lock that `file` holds.
fn guard(path: PathBuf, content: String, file: std::fs::File, heartbeat: Duration) -> FolderLock {
    let (stop, wait) = mpsc::channel::<()>();
    let beat = file.try_clone().ok().and_then(|touch| {
        std::thread::Builder::new()
            .name("lock-heartbeat".into())
            .spawn(move || {
                // Ends when the guard drops its sender.
                while let Err(mpsc::RecvTimeoutError::Timeout) = wait.recv_timeout(heartbeat) {
                    let _ = touch.set_modified(SystemTime::now());
                }
            })
            .ok()
    });
    let lock = FolderLock {
        path,
        content,
        file: Some(file),
        stop: Some(stop),
        beat,
    };
    HELD.add(lock.releaser());
    lock
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lock_path(dir: &Path) -> PathBuf {
        dir.join(LOCK_NAME)
    }

    fn modified(path: &Path) -> SystemTime {
        std::fs::metadata(path).unwrap().modified().unwrap()
    }

    /// The lock file of another process (a crashed one leaves exactly this), written by hand so
    /// that no handle of ours keeps it open; Windows would keep a deleted file around then.
    fn foreign_lock(dir: &Path, who: &str) {
        let started = unix_seconds(SystemTime::now());
        std::fs::write(
            lock_path(dir),
            format!(r#"{{"pid":1,"started":{started},"who":"{who}"}}"#),
        )
        .unwrap();
    }

    fn age_it(path: &Path, seconds: u64) {
        let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(seconds))
            .unwrap();
    }

    #[test]
    fn the_locks_held_are_freed_at_once_and_a_dropped_one_is_forgotten() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let first = acquire(a.path(), Who::Cli).unwrap();
        let second = acquire(b.path(), Who::Cli).unwrap();
        // A list of its own: the one of the process holds the locks of the other tests.
        let held = Held::default();
        held.add(first.releaser());
        held.add(second.releaser());
        held.remove(&second.releaser());
        held.release_all();
        assert!(!lock_path(a.path()).exists());
        assert!(lock_path(b.path()).exists());
        // Freed once: a later lock of the same folder is not touched.
        drop(first);
        let again = acquire(a.path(), Who::Cli).unwrap();
        held.release_all();
        assert!(lock_path(a.path()).exists());
        drop(again);
    }

    #[test]
    fn the_process_knows_a_lock_for_as_long_as_it_is_held() {
        let dir = tempfile::tempdir().unwrap();
        let lock = acquire(dir.path(), Who::Cli).unwrap();
        let releaser = lock.releaser();
        assert!(HELD.holds(&releaser));
        drop(lock);
        assert!(!HELD.holds(&releaser));
    }

    #[test]
    fn second_acquire_is_refused_with_who_and_time() {
        let dir = tempfile::tempdir().unwrap();
        let _first = acquire(dir.path(), Who::Mcp).unwrap();
        let error = acquire(dir.path(), Who::Cli).unwrap_err();
        let LockError::Held { who, since_seconds } = &error else {
            panic!("{error:?}");
        };
        assert_eq!(who, "mcp");
        assert!(*since_seconds < 5);
        // Stable wording for the English tests.
        let message = error.to_string();
        assert!(
            message.starts_with("another freemapper run is using this folder (since "),
            "{message}"
        );
        assert!(message.contains("by an AI agent (MCP)"), "{message}");
        assert!(
            message.ends_with("Wait for it or stop it first."),
            "{message}"
        );
        assert!(
            !message.contains(&dir.path().display().to_string()),
            "no path in the message: {message}"
        );
    }

    #[test]
    fn check_free_looks_without_taking() {
        let dir = tempfile::tempdir().unwrap();
        check_free(dir.path()).unwrap();
        assert!(!lock_path(dir.path()).exists());
        let held = acquire(dir.path(), Who::Cli).unwrap();
        let error = check_free(dir.path()).unwrap_err();
        assert!(
            matches!(&error, LockError::Held { who, .. } if who == "cli"),
            "{error:?}"
        );
        drop(held);
        check_free(dir.path()).unwrap();
        // A lock left by a crashed run counts as free and stays where it is for `acquire`.
        foreign_lock(dir.path(), "mcp");
        assert!(check_free(dir.path()).is_err());
        age_it(&lock_path(dir.path()), STALE_AFTER.as_secs() + 5);
        check_free(dir.path()).unwrap();
        assert!(lock_path(dir.path()).exists());
    }

    #[test]
    fn the_file_holds_pid_start_and_who_only() {
        let dir = tempfile::tempdir().unwrap();
        let _lock = acquire(dir.path(), Who::Page).unwrap();
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(lock_path(dir.path())).unwrap()).unwrap();
        let keys: Vec<&String> = value.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["pid", "started", "who"]);
        assert_eq!(value["who"], "page");
        assert_eq!(value["pid"], std::process::id());
    }

    #[test]
    fn stale_lock_is_taken_over() {
        let dir = tempfile::tempdir().unwrap();
        foreign_lock(dir.path(), "cli"); // a crashed holder: the file stays
        age_it(&lock_path(dir.path()), 61);
        let beat = Duration::from_millis(20);
        let second = acquire_with(dir.path(), Who::Mcp, &SystemTime::now, beat).unwrap();
        assert!(
            std::fs::read_to_string(lock_path(dir.path()))
                .unwrap()
                .contains("\"mcp\"")
        );
        drop(second);
        assert!(!lock_path(dir.path()).exists());
    }

    /// Two starts find the same stale lock. The other one takes it over in the instant between
    /// this one's last look and its removal: what lies at the path then is the fresh lock of a
    /// living run, and this start must not remove it and run beside it.
    #[test]
    fn a_lock_another_run_took_over_meanwhile_is_not_removed() {
        let dir = tempfile::tempdir().unwrap();
        foreign_lock(dir.path(), "cli");
        age_it(&lock_path(dir.path()), 61);
        // The clock is read once for the start time and then at each look, after the file was
        // looked at. Its third reading is the last look before the removal: there the other
        // start replaces the stale lock by its own.
        let looks = std::cell::Cell::new(0);
        let now = || {
            looks.set(looks.get() + 1);
            if looks.get() == 3 {
                std::fs::remove_file(lock_path(dir.path())).unwrap();
                foreign_lock(dir.path(), "page");
            }
            SystemTime::now()
        };
        let second = acquire_with(dir.path(), Who::Mcp, &now, Duration::from_millis(20));
        assert!(
            matches!(&second, Err(LockError::Held { who, .. }) if who == "page"),
            "{:?}",
            second.as_ref().err()
        );
        let left = std::fs::read_to_string(lock_path(dir.path())).unwrap();
        assert!(left.contains("\"page\""), "{left}");
        // Nothing of the look aside stays in the folder.
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [LOCK_NAME]);
    }

    #[test]
    fn staleness_follows_the_injected_clock() {
        let dir = tempfile::tempdir().unwrap();
        foreign_lock(dir.path(), "cli");
        let written = modified(&lock_path(dir.path()));
        let at = |seconds: u64| move || written + Duration::from_secs(seconds);
        let refused = acquire_with(dir.path(), Who::Mcp, &at(59), HEARTBEAT);
        assert!(matches!(refused, Err(LockError::Held { .. })));
        let taken = acquire_with(dir.path(), Who::Mcp, &at(61), Duration::from_millis(20));
        assert!(taken.is_ok());
    }

    #[test]
    fn a_lock_from_the_far_future_is_stale_too() {
        let dir = tempfile::tempdir().unwrap();
        foreign_lock(dir.path(), "cli");
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(lock_path(dir.path()))
            .unwrap();
        file.set_modified(SystemTime::now() + Duration::from_secs(3600))
            .unwrap();
        drop(file);
        assert!(
            acquire_with(
                dir.path(),
                Who::Mcp,
                &SystemTime::now,
                Duration::from_millis(20)
            )
            .is_ok()
        );
    }

    #[test]
    fn garbled_content_still_refuses_while_fresh() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(lock_path(dir.path()), "not json").unwrap();
        match acquire(dir.path(), Who::Cli) {
            Err(LockError::Held { who, .. }) => assert_eq!(who, "unknown"),
            other => panic!("{other:?}"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn lock_that_is_a_symlink_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let victim = outside.path().join("victim.txt");
        std::fs::write(&victim, "precious").unwrap();
        std::os::unix::fs::symlink(&victim, lock_path(dir.path())).unwrap();
        let lock = acquire(dir.path(), Who::Cli).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
        let meta = std::fs::symlink_metadata(lock_path(dir.path())).unwrap();
        assert!(meta.is_file(), "the link is replaced by a regular file");
        drop(lock);
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    }

    #[cfg(unix)]
    #[test]
    fn dangling_symlink_is_replaced_too() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("not-there");
        std::os::unix::fs::symlink(&target, lock_path(dir.path())).unwrap();
        let _lock = acquire(dir.path(), Who::Cli).unwrap();
        assert!(!target.exists(), "nothing created through the link");
    }

    #[cfg(unix)]
    #[test]
    fn a_project_folder_that_is_a_link_still_works() {
        // The project folder itself may be a link (the user chose it); a folder inside that
        // leads away is not the lock's business. The lock sits directly in `dir`.
        let outside = tempfile::tempdir().unwrap();
        let holder = tempfile::tempdir().unwrap();
        let link = holder.path().join("project");
        std::os::unix::fs::symlink(outside.path(), &link).unwrap();
        let lock = acquire(&link, Who::Cli).unwrap();
        assert!(outside.path().join(LOCK_NAME).exists());
        drop(lock);
        assert!(!outside.path().join(LOCK_NAME).exists());
    }

    #[test]
    fn drop_removes_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let lock = acquire(dir.path(), Who::Cli).unwrap();
        assert!(lock_path(dir.path()).exists());
        drop(lock);
        assert!(!lock_path(dir.path()).exists());
        // And the folder can be locked again.
        drop(acquire(dir.path(), Who::Cli).unwrap());
    }

    #[test]
    fn panic_in_the_holder_releases_the_lock() {
        let dir = tempfile::tempdir().unwrap();
        let outcome = std::panic::catch_unwind(|| {
            let _lock = acquire(dir.path(), Who::Mcp).unwrap();
            panic!("the run failed badly");
        });
        assert!(outcome.is_err());
        assert!(!lock_path(dir.path()).exists());
        assert!(acquire(dir.path(), Who::Cli).is_ok());
    }

    #[test]
    fn heartbeat_keeps_the_lock_fresh() {
        let dir = tempfile::tempdir().unwrap();
        let lock = acquire_with(
            dir.path(),
            Who::Cli,
            &SystemTime::now,
            Duration::from_millis(50),
        )
        .unwrap();
        age_it(&lock_path(dir.path()), 45);
        std::thread::sleep(Duration::from_millis(400));
        let age = SystemTime::now()
            .duration_since(modified(&lock_path(dir.path())))
            .unwrap_or_default();
        assert!(age < Duration::from_secs(5), "touched again: {age:?}");
        drop(lock);
    }

    /// After the computer slept the file looks abandoned until the holder touches it again.
    #[test]
    fn a_holder_that_slept_keeps_its_lock() {
        let dir = tempfile::tempdir().unwrap();
        let beat = Duration::from_millis(400);
        let held = acquire_with(dir.path(), Who::Cli, &SystemTime::now, beat).unwrap();
        age_it(&lock_path(dir.path()), 3600);
        let rival = acquire_with(dir.path(), Who::Mcp, &SystemTime::now, beat);
        assert!(
            matches!(&rival, Err(LockError::Held { who, .. }) if who == "cli"),
            "{rival:?}"
        );
        assert_eq!(read_limited(&lock_path(dir.path())).unwrap(), held.content);
    }

    #[test]
    fn a_missing_folder_is_an_error_not_a_panic() {
        let dir = tempfile::tempdir().unwrap();
        let error = acquire(&dir.path().join("nope"), Who::Cli).unwrap_err();
        assert!(matches!(error, LockError::Io(_)), "{error:?}");
    }

    #[test]
    fn releasing_by_hand_removes_only_our_own_file() {
        let dir = tempfile::tempdir().unwrap();
        let lock = acquire(dir.path(), Who::Cli).unwrap();
        let releaser = lock.releaser();
        drop(lock);
        assert!(!lock_path(dir.path()).exists());
        // Someone else holds it now; the old releaser leaves it alone.
        foreign_lock(dir.path(), "mcp");
        releaser.release();
        assert!(lock_path(dir.path()).exists());
    }
}
