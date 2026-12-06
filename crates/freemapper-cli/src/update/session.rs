// SPDX-License-Identifier: AGPL-3.0-or-later

//! The update dialog of the area page and the window (ADR 0239): the daily check of this start,
//! what the dialog offers, the install through the verified path of `freemapper update`, and what
//! the restart needs.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use freemapper_update::{
    Outcome, ProcessRunner, UpdateError, UpdateSource, check_for_update, exe_path, install,
};

use super::background::{
    BackgroundCheck, CheckContext, Report, recorded_newer, start_background_check,
};
use super::command::{describe, shown};
use super::{freemapper_app, update_source};
use crate::jobs::JobHub;
use crate::text::{Lang, TEXTS, v};

/// Why this program cannot install the offered version itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    /// Built from source.
    Source,
    /// The release must be installed by hand: this version or newer.
    Manual(String),
    /// The program folder cannot be written.
    NotWritable(PathBuf),
}

impl Blocked {
    pub fn text(&self, lang: &Lang) -> String {
        match self {
            Blocked::Source => TEXTS.text(lang, "cli-update-ui-source", &[]),
            Blocked::Manual(needed) => {
                TEXTS.text(lang, "cli-update-ui-manual", &[("needed", v(needed))])
            }
            Blocked::NotWritable(folder) => TEXTS.text(
                lang,
                "cli-update-ui-not-writable",
                &[("path", v(shown(folder)))],
            ),
        }
    }
}

/// A newer version, as the dialog offers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    /// The release notes, only when it is a link to GitHub.
    pub notes: Option<String>,
    pub blocked: Option<Blocked>,
}

/// The install, and what must be known before it. Tests pass a stand-in.
pub trait Installer: Send + Sync {
    /// The program folder, when it cannot be written.
    fn unwritable(&self) -> Option<PathBuf>;
    /// Installs the newest release; the path of the program to start again.
    fn install(&self) -> Result<PathBuf, UpdateError>;
}

/// The install of `freemapper update`: signed manifest, checked download, swap.
pub struct RealInstaller {
    /// The running program.
    exe: Option<PathBuf>,
}

impl RealInstaller {
    pub fn new() -> Self {
        Self {
            exe: exe_path().ok(),
        }
    }
}

impl Installer for RealInstaller {
    fn unwritable(&self) -> Option<PathBuf> {
        unwritable_folder(self.exe.as_deref()?)
    }

    fn install(&self) -> Result<PathBuf, UpdateError> {
        // The path from before the swap: on Linux the running program's own path names the
        // previous version afterwards.
        let exe = exe_path()?;
        let app = freemapper_app();
        let source = update_source();
        let outcome = check_for_update(&app, &source as &dyn UpdateSource, None)?;
        install(&app, &source, &ProcessRunner::new(app.name), &exe, &outcome)?;
        Ok(exe)
    }
}

/// The folder of `exe`, when no file can be made there.
fn unwritable_folder(exe: &Path) -> Option<PathBuf> {
    let folder = exe.parent()?;
    let probe = folder.join(format!("freemapper.update-probe-ui-{}", std::process::id()));
    match freemapper_fs::create_new_file(&probe) {
        Ok(file) => {
            drop(file);
            let _ = std::fs::remove_file(&probe);
            None
        }
        Err(e) => matches!(
            e.kind(),
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem
        )
        .then(|| folder.to_path_buf()),
    }
}

/// Why an install does not start.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A map run is going on.
    RunGoing,
    /// An install is going on or done.
    Installing,
    /// Nothing is offered, or this program cannot install it.
    NotOffered,
}

type Waker = Box<dyn Fn() + Send>;

#[derive(Default)]
struct State {
    checking: bool,
    offer: Option<Offer>,
    dismissed: bool,
    installing: bool,
    installed: Option<PathBuf>,
    cancel_restart: bool,
    error: Option<String>,
    waker: Option<Waker>,
}

impl State {
    fn wake(&self) {
        if let Some(wake) = &self.waker {
            wake();
        }
    }
}

type Settled = Option<(BackgroundCheck, Result<Outcome, UpdateError>)>;

/// One UI's session with the updater, from its start to its end.
pub struct UpdateSession {
    state: Mutex<State>,
    installer: Box<dyn Installer>,
    check: Mutex<Option<JoinHandle<Settled>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What to offer: the newer version in the record of the check, under the rules of the check
/// (`CI`, `--offline`, mode `off`). A build from source reads the record too, to say why it
/// cannot install; it never checks itself.
fn offer_of(
    ctx: &CheckContext,
    manual: Option<String>,
    unwritable: impl FnOnce() -> Option<PathBuf>,
) -> Option<Offer> {
    let (version, notes) = recorded_newer(ctx)?;
    let blocked = if !ctx.release {
        Some(Blocked::Source)
    } else if let Some(needed) = manual {
        Some(Blocked::Manual(needed))
    } else {
        unwritable().map(Blocked::NotWritable)
    };
    Some(Offer {
        version: version.to_string(),
        notes: Some(notes).filter(|n| n.starts_with("https://github.com/")),
        blocked,
    })
}

impl UpdateSession {
    /// Starts the daily check when one is due; the offer is there once it has answered.
    pub fn start(ctx: CheckContext, installer: Box<dyn Installer>) -> Arc<Self> {
        let check = start_background_check(&ctx);
        let session = Arc::new(Self {
            state: Mutex::default(),
            installer,
            check: Mutex::new(None),
        });
        let Some(check) = check else {
            let offer = offer_of(&ctx, None, || session.installer.unwritable());
            lock(&session.state).offer = offer;
            return session;
        };
        lock(&session.state).checking = true;
        let task = Arc::clone(&session);
        let thread = std::thread::spawn(move || {
            let result = check.settle();
            let manual = match &result {
                Some(Err(UpdateError::TooOldToSelfUpdate { needed, .. })) => {
                    Some(needed.to_string())
                }
                _ => None,
            };
            let offer = offer_of(&ctx, manual, || task.installer.unwritable());
            let mut state = lock(&task.state);
            state.checking = false;
            state.offer = offer;
            state.wake();
            drop(state);
            result.map(|result| (check, result))
        });
        *lock(&session.check) = Some(thread);
        session
    }

    /// Called when the check or an install ends.
    #[cfg(any(feature = "gui", test))]
    pub fn set_waker(&self, wake: impl Fn() + Send + 'static) {
        lock(&self.state).waker = Some(Box::new(wake));
    }

    /// Whether the check of this start is still going on.
    pub fn checking(&self) -> bool {
        lock(&self.state).checking
    }

    /// The newer version, if one is known.
    pub fn offer(&self) -> Option<Offer> {
        lock(&self.state).offer.clone()
    }

    /// Whether the dialog should be open: there is an offer, and nobody chose "later".
    pub fn asks(&self) -> bool {
        let state = lock(&self.state);
        state.offer.is_some() && !state.dismissed
    }

    /// "Later": no dialog until the next start.
    pub fn later(&self) {
        lock(&self.state).dismissed = true;
    }

    /// Whether an install goes on, or is done and the restart is due.
    pub fn installing(&self) -> bool {
        lock(&self.state).installing
    }

    /// The error of the last install that failed.
    pub fn error(&self) -> Option<String> {
        lock(&self.state).error.clone()
    }

    /// Claims the install: refused during a map run, and from now on no run starts in `hub`.
    /// [`Self::perform`] must follow.
    pub fn begin(&self, hub: &JobHub) -> Result<(), Refusal> {
        let mut state = lock(&self.state);
        if state.installing {
            return Err(Refusal::Installing);
        }
        if !matches!(&state.offer, Some(Offer { blocked: None, .. })) {
            return Err(Refusal::NotOffered);
        }
        if !hub.freeze() {
            return Err(Refusal::RunGoing);
        }
        state.installing = true;
        state.error = None;
        Ok(())
    }

    /// Installs (blocking). On success [`Self::restart_exe`] names the program; a failure is
    /// returned, kept for the dialog, and lets runs start again.
    pub fn perform(&self, hub: &JobHub) -> Result<(), String> {
        let installed = self.installer.install();
        let mut state = lock(&self.state);
        let answer = match installed {
            Ok(exe) => {
                state.installed = Some(exe);
                Ok(())
            }
            Err(error) => {
                hub.thaw();
                state.installing = false;
                let blocked = match &error {
                    UpdateError::TooOldToSelfUpdate { needed, .. } => {
                        Some(Blocked::Manual(needed.to_string()))
                    }
                    UpdateError::NotWritable(folder) => Some(Blocked::NotWritable(folder.clone())),
                    _ => None,
                };
                if let Some(offer) = &mut state.offer
                    && blocked.is_some()
                {
                    offer.blocked = blocked;
                }
                let message = describe(&error);
                state.error = Some(message.clone());
                Err(message)
            }
        };
        state.wake();
        answer
    }

    /// The user stopped the program (Ctrl-C): it is not started again.
    pub fn cancel_restart(&self) {
        lock(&self.state).cancel_restart = true;
    }

    /// The program to start again, after an install that succeeded.
    pub fn restart_exe(&self) -> Option<PathBuf> {
        let state = lock(&self.state);
        state.installed.clone().filter(|_| !state.cancel_restart)
    }

    /// What the check has to say after the UI closed, as after any command (spec 3.3, 3.4).
    pub fn finish(&self, command_ok: bool) -> Option<Report> {
        if lock(&self.state).installed.is_some() {
            return None;
        }
        let thread = lock(&self.check).take()?;
        let (check, result) = thread.join().ok()??;
        check.report(result, command_ok)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use freemapper_update::{CheckRecord, Mode, RecordResult, save_record};

    use super::*;

    const NOTES: &str = "https://github.com/HenryJobst/freemapper/releases/tag/v99.0.0";

    /// Counts installs; fails when `fail` is set.
    #[derive(Default)]
    pub(crate) struct FakeInstaller {
        pub(crate) calls: Arc<AtomicUsize>,
        pub(crate) fail: bool,
        pub(crate) unwritable: Option<PathBuf>,
        /// The error of the install, when it should fail in another way than `fail`.
        pub(crate) error: Option<fn() -> UpdateError>,
    }

    impl Installer for FakeInstaller {
        fn unwritable(&self) -> Option<PathBuf> {
            self.unwritable.clone()
        }

        fn install(&self) -> Result<PathBuf, UpdateError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Some(error) = self.error {
                return Err(error());
            }
            if self.fail {
                Err(UpdateError::Download("503".into()))
            } else {
                Ok(PathBuf::from("/bin/freemapper"))
            }
        }
    }

    /// A source that must not be asked for anything but fails if it is.
    struct NoSource;

    impl UpdateSource for NoSource {
        fn get(&self, url: &str, _max: u64) -> Result<Vec<u8>, UpdateError> {
            Err(UpdateError::Download(url.to_string()))
        }

        fn download_to(
            &self,
            url: &str,
            _size: u64,
            _file: &mut std::fs::File,
        ) -> Result<(), UpdateError> {
            panic!("no download: {url}")
        }
    }

    /// A context whose cache holds a fresh record of `version`, so no check is due.
    pub(crate) fn recorded(cache: &Path, version: &str) -> CheckContext {
        let record = CheckRecord {
            at: 1_800_000_000,
            by: freemapper_app().current,
            result: RecordResult::Available {
                version: version.parse().unwrap(),
                notes: NOTES.into(),
            },
        };
        save_record(&cache.join("update-check.json"), &record).unwrap();
        CheckContext {
            cache_dir: Some(cache.to_path_buf()),
            offline: false,
            ci: false,
            mode: Mode::Notify,
            release: true,
            now: 1_800_000_000,
            source: Arc::new(NoSource),
        }
    }

    /// A session that offers 99.0.0, installing with `installer`.
    pub(crate) fn offering(installer: FakeInstaller) -> Arc<UpdateSession> {
        let cache = tempfile::tempdir().unwrap();
        UpdateSession::start(recorded(cache.path(), "99.0.0"), Box::new(installer))
    }

    #[test]
    fn the_offer_follows_the_rules_of_the_check() {
        let cache = tempfile::tempdir().unwrap();
        let ctx = || recorded(cache.path(), "99.0.0");
        let none = || None;
        assert_eq!(
            offer_of(&ctx(), None, none),
            Some(Offer {
                version: "99.0.0".into(),
                notes: Some(NOTES.into()),
                blocked: None,
            })
        );
        for silent in [
            CheckContext { ci: true, ..ctx() },
            CheckContext {
                offline: true,
                ..ctx()
            },
            CheckContext {
                mode: Mode::Off,
                ..ctx()
            },
        ] {
            assert_eq!(offer_of(&silent, None, none), None);
        }
        let current = recorded(cache.path(), env!("CARGO_PKG_VERSION"));
        assert_eq!(offer_of(&current, None, none), None);
    }

    #[test]
    fn the_offer_says_why_it_cannot_install() {
        let cache = tempfile::tempdir().unwrap();
        let ctx = || recorded(cache.path(), "99.0.0");
        let folder = PathBuf::from("/opt/f");
        let blocked = |ctx: CheckContext, manual: Option<&str>| {
            offer_of(&ctx, manual.map(String::from), || Some(folder.clone()))
                .unwrap()
                .blocked
        };
        let source = CheckContext {
            release: false,
            ..ctx()
        };
        assert_eq!(blocked(source, Some("98.0.0")), Some(Blocked::Source));
        assert_eq!(
            blocked(ctx(), Some("98.0.0")),
            Some(Blocked::Manual("98.0.0".into()))
        );
        assert_eq!(
            blocked(ctx(), None),
            Some(Blocked::NotWritable(folder.clone()))
        );
        let english = Lang::english();
        assert!(Blocked::Source.text(&english).contains("git pull"));
        let manual = Blocked::Manual("98.0.0".into()).text(&english);
        assert!(manual.contains("98.0.0"), "{manual}");
        let unwritable = Blocked::NotWritable(folder).text(&english);
        assert!(unwritable.contains("/opt/f"), "{unwritable}");
    }

    #[test]
    fn an_install_waits_for_the_run_and_stops_new_ones() {
        let calls = Arc::new(AtomicUsize::new(0));
        let session = offering(FakeInstaller {
            calls: Arc::clone(&calls),
            ..Default::default()
        });
        let hub = JobHub::default();
        let job = hub.register(Path::new("/p")).unwrap();
        assert_eq!(session.begin(&hub), Err(Refusal::RunGoing));
        assert!(!session.installing());
        assert!(!hub.frozen());
        hub.run_registered(&job, Box::new(|_, _| Err("done".into())));
        assert_eq!(session.begin(&hub), Ok(()));
        assert!(session.installing());
        assert_eq!(session.begin(&hub), Err(Refusal::Installing));
        assert!(hub.register(Path::new("/p")).is_err());
        assert_eq!(session.restart_exe(), None);
        assert_eq!(session.perform(&hub), Ok(()));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(session.restart_exe(), Some("/bin/freemapper".into()));
        // Runs stay refused until the restart.
        assert!(hub.register(Path::new("/p")).is_err());
        session.cancel_restart();
        assert_eq!(session.restart_exe(), None);
    }

    #[test]
    fn a_failed_install_leaves_the_ui_usable() {
        let session = offering(FakeInstaller {
            fail: true,
            ..Default::default()
        });
        let hub = JobHub::default();
        session.begin(&hub).unwrap();
        let error = session.perform(&hub).unwrap_err();
        assert!(error.contains("503"), "{error}");
        assert_eq!(session.error(), Some(error));
        assert!(!session.installing());
        assert_eq!(session.restart_exe(), None);
        assert!(hub.register(Path::new("/p")).is_ok());
        assert!(session.asks());
        // A second try starts without the old error.
        session.begin(&JobHub::default()).unwrap();
        assert_eq!(session.error(), None);
    }

    #[test]
    fn nothing_is_installed_that_is_not_offered() {
        let session = offering(FakeInstaller {
            unwritable: Some("/opt/f".into()),
            ..Default::default()
        });
        let hub = JobHub::default();
        assert_eq!(session.begin(&hub), Err(Refusal::NotOffered));
        assert!(hub.register(Path::new("/p")).is_ok());
    }

    #[test]
    fn later_closes_the_question_until_the_next_start() {
        let session = offering(FakeInstaller::default());
        assert!(session.asks());
        session.later();
        assert!(!session.asks());
        assert!(session.offer().is_some());
    }

    #[test]
    fn a_due_check_makes_the_offer_in_the_same_session() {
        struct Fixture;
        impl UpdateSource for Fixture {
            fn get(&self, url: &str, _max: u64) -> Result<Vec<u8>, UpdateError> {
                Ok(if url.ends_with(".minisig") {
                    include_bytes!("../../tests/fixtures/update/manifest-99.json.minisig").to_vec()
                } else {
                    include_bytes!("../../tests/fixtures/update/manifest-99.json").to_vec()
                })
            }

            fn download_to(
                &self,
                url: &str,
                _size: u64,
                _file: &mut std::fs::File,
            ) -> Result<(), UpdateError> {
                panic!("the check downloads nothing: {url}")
            }
        }
        let cache = tempfile::tempdir().unwrap();
        let ctx = CheckContext {
            cache_dir: Some(cache.path().to_path_buf()),
            offline: false,
            ci: false,
            mode: Mode::Notify,
            release: true,
            now: 1_800_000_000,
            source: Arc::new(Fixture),
        };
        let session = UpdateSession::start(ctx, Box::new(FakeInstaller::default()));
        let report = session.finish(true);
        assert!(matches!(report, Some(Report::Notice(_))), "{report:?}");
        assert!(!session.checking());
        assert_eq!(session.offer().unwrap().version, "99.0.0");
    }

    #[test]
    fn the_check_is_going_on_until_the_source_has_answered() {
        struct Held(Mutex<std::sync::mpsc::Receiver<()>>);
        impl UpdateSource for Held {
            fn get(&self, url: &str, _max: u64) -> Result<Vec<u8>, UpdateError> {
                // The answer waits for the test to let it go.
                lock(&self.0).recv().unwrap();
                Ok(if url.ends_with(".minisig") {
                    include_bytes!("../../tests/fixtures/update/manifest-99.json.minisig").to_vec()
                } else {
                    include_bytes!("../../tests/fixtures/update/manifest-99.json").to_vec()
                })
            }

            fn download_to(
                &self,
                url: &str,
                _size: u64,
                _file: &mut std::fs::File,
            ) -> Result<(), UpdateError> {
                panic!("the check downloads nothing: {url}")
            }
        }
        let (release, held) = std::sync::mpsc::channel();
        let cache = tempfile::tempdir().unwrap();
        let ctx = CheckContext {
            cache_dir: Some(cache.path().to_path_buf()),
            offline: false,
            ci: false,
            mode: Mode::Notify,
            release: true,
            now: 1_800_000_000,
            source: Arc::new(Held(Mutex::new(held))),
        };
        let session = UpdateSession::start(ctx, Box::new(FakeInstaller::default()));
        assert!(session.checking());
        assert!(session.offer().is_none());
        // Two answers: the manifest and its signature.
        release.send(()).unwrap();
        release.send(()).unwrap();
        session.finish(true);
        assert!(!session.checking());
        assert!(session.offer().is_some());
    }

    #[test]
    fn an_install_into_a_locked_folder_says_so_in_the_offer() {
        let session = offering(FakeInstaller {
            error: Some(|| UpdateError::NotWritable(PathBuf::from("/opt/f"))),
            ..Default::default()
        });
        let hub = JobHub::default();
        session.begin(&hub).unwrap();
        session.perform(&hub).unwrap_err();
        let blocked = session.offer().unwrap().blocked;
        assert_eq!(blocked, Some(Blocked::NotWritable("/opt/f".into())));
        assert_eq!(session.begin(&hub), Err(Refusal::NotOffered));
    }

    #[test]
    fn an_install_of_a_release_that_needs_a_manual_one_says_so_in_the_offer() {
        let session = offering(FakeInstaller {
            error: Some(|| UpdateError::TooOldToSelfUpdate {
                needed: "98.0.0".parse().unwrap(),
                version: "99.0.0".parse().unwrap(),
                notes: NOTES.into(),
            }),
            ..Default::default()
        });
        let hub = JobHub::default();
        session.begin(&hub).unwrap();
        session.perform(&hub).unwrap_err();
        let blocked = session.offer().unwrap().blocked;
        assert_eq!(blocked, Some(Blocked::Manual("98.0.0".into())));
    }

    #[test]
    fn a_check_that_finds_a_manual_release_says_so_in_the_offer() {
        struct Manual;
        impl UpdateSource for Manual {
            fn get(&self, url: &str, _max: u64) -> Result<Vec<u8>, UpdateError> {
                Ok(if url.ends_with(".minisig") {
                    include_bytes!("../../tests/fixtures/update/manifest-99-manual.json.minisig")
                        .to_vec()
                } else {
                    include_bytes!("../../tests/fixtures/update/manifest-99-manual.json").to_vec()
                })
            }

            fn download_to(
                &self,
                url: &str,
                _size: u64,
                _file: &mut std::fs::File,
            ) -> Result<(), UpdateError> {
                panic!("the check downloads nothing: {url}")
            }
        }
        let cache = tempfile::tempdir().unwrap();
        let ctx = CheckContext {
            cache_dir: Some(cache.path().to_path_buf()),
            offline: false,
            ci: false,
            mode: Mode::Notify,
            release: true,
            now: 1_800_000_000,
            source: Arc::new(Manual),
        };
        let session = UpdateSession::start(ctx, Box::new(FakeInstaller::default()));
        session.finish(true);
        let blocked = session.offer().unwrap().blocked;
        assert!(matches!(blocked, Some(Blocked::Manual(_))), "{blocked:?}");
    }

    #[test]
    fn the_end_of_an_install_wakes_the_ui() {
        let session = offering(FakeInstaller::default());
        let woken = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&woken);
        session.set_waker(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        let hub = JobHub::default();
        session.begin(&hub).unwrap();
        session.perform(&hub).unwrap();
        assert_eq!(woken.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_writable_folder_is_not_reported() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(unwritable_folder(&dir.path().join("freemapper")), None);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_folder_is_reported() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let set = |mode| {
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(mode)).unwrap()
        };
        set(0o555);
        let installer = RealInstaller {
            exe: Some(dir.path().join("freemapper")),
        };
        let found = installer.unwritable();
        set(0o755);
        assert_eq!(found, Some(dir.path().to_path_buf()));
    }
}
