// SPDX-License-Identifier: AGPL-3.0-or-later

//! The live preview of the native window: the picture of the map objects with content settings
//! that are not saved yet, computed from the build of the project (`select_preview::compute`, the
//! computation of the area page). It runs on a thread of its own, one request at a time; of the
//! requests that come while it computes, only the newest is computed, as on the page.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use freemapper::build::content::ContentSettings;

use crate::gui_tiles::Picture;

/// What the thread answers.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// The picture for `content`.
    Image {
        content: ContentSettings,
        picture: Arc<Picture>,
    },
    /// No preview could be computed; why, in the user's language.
    Refused(String),
}

/// Computes the preview for some content settings.
pub(crate) type Compute = Box<dyn FnMut(&ContentSettings) -> Result<Picture, String> + Send>;

/// What wakes the window when an answer is there.
type Wake = Arc<dyn Fn() + Send + Sync>;

pub(crate) struct LiveWorker {
    ask: Option<Sender<ContentSettings>>,
    answers: Receiver<Answer>,
    wake: Arc<Mutex<Option<Wake>>>,
}

impl LiveWorker {
    /// Starts the thread with `compute`. It ends when the worker is dropped.
    pub(crate) fn start(mut compute: Compute) -> Self {
        let (ask, requests) = mpsc::channel::<ContentSettings>();
        let (reply, answers) = mpsc::channel();
        let wake: Arc<Mutex<Option<Wake>>> = Arc::default();
        let waking = Arc::clone(&wake);
        std::thread::spawn(move || {
            while let Ok(mut latest) = requests.recv() {
                // Only the newest of what came meanwhile counts.
                while let Ok(newer) = requests.try_recv() {
                    latest = newer;
                }
                let answer = match compute(&latest) {
                    Ok(picture) => Answer::Image {
                        content: latest,
                        picture: Arc::new(picture),
                    },
                    Err(why) => Answer::Refused(why),
                };
                if reply.send(answer).is_err() {
                    return;
                }
                let wake = waking
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                if let Some(wake) = wake {
                    wake();
                }
            }
        });
        Self {
            ask: Some(ask),
            answers,
            wake,
        }
    }

    /// The preview of the project in `dir` as the area page computes it. `running` says whether a
    /// run of this program uses the folder.
    pub(crate) fn real(
        dir: std::path::PathBuf,
        lang: crate::text::Lang,
        running: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Self {
        use crate::select_preview::{Builds, Refusal, compute};
        let mut builds = Builds::default();
        let unreadable = unreadable(&lang);
        Self::start(Box::new(move |content| {
            let computed = compute(&dir, &mut builds, Some(content.clone()), &lang, &*running)
                .map_err(|refusal| match refusal {
                    Refusal::Conflict(why) | Refusal::Failed(why) => why,
                })?;
            crate::gui_preview::decode(&computed.webp).ok_or_else(|| unreadable.clone())
        }))
    }

    /// Tells the window to redraw when an answer arrives.
    pub(crate) fn set_wake(&self, wake: Wake) {
        *self
            .wake
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(wake);
    }

    /// Asks for the preview with `content`.
    pub(crate) fn ask(&self, content: ContentSettings) {
        if let Some(ask) = &self.ask {
            let _ = ask.send(content);
        }
    }

    /// The newest answer there is, if any; older ones are dropped.
    pub(crate) fn newest(&self) -> Option<Answer> {
        self.answers.try_iter().last()
    }
}

/// What the window says when the preview picture cannot be decoded.
fn unreadable(lang: &crate::text::Lang) -> String {
    crate::text::TEXTS.text(lang, "cli-map-image-unreadable", &[])
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use freemapper::build::content::Profile;

    use super::*;

    /// What the window says when the preview picture cannot be decoded is a text of the catalog.
    #[test]
    fn an_unreadable_preview_is_said_in_the_language_of_the_window() {
        let german = crate::text::TEXTS.parse_lang_arg("de").unwrap();
        let english = crate::text::TEXTS.parse_lang_arg("en").unwrap();
        assert_eq!(
            unreadable(&english),
            "The preview picture could not be read."
        );
        assert_eq!(
            unreadable(&german),
            "Das Vorschaubild ließ sich nicht lesen."
        );
    }

    fn content(profile: Profile) -> ContentSettings {
        ContentSettings::with_profile(profile)
    }

    fn picture() -> Picture {
        Picture {
            width: 1,
            height: 1,
            rgba: vec![1, 2, 3, 255],
        }
    }

    fn wait_for_answer(worker: &LiveWorker) -> Answer {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(answer) = worker.newest() {
                return answer;
            }
            assert!(Instant::now() < deadline, "no answer");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn the_asked_content_comes_back_with_its_picture() {
        let worker = LiveWorker::start(Box::new(|_| Ok(picture())));

        worker.ask(content(Profile::Full));

        match wait_for_answer(&worker) {
            Answer::Image {
                content: c,
                picture,
            } => {
                assert_eq!(c, content(Profile::Full));
                assert_eq!(picture.rgba, [1, 2, 3, 255]);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_refusal_comes_back_with_its_reason() {
        let worker = LiveWorker::start(Box::new(|_| Err("a run goes on".to_string())));

        worker.ask(content(Profile::Safe));

        assert_eq!(
            wait_for_answer(&worker),
            Answer::Refused("a run goes on".to_string())
        );
    }

    #[test]
    fn of_the_requests_that_come_while_it_computes_only_the_newest_is_computed() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let started = Arc::new(AtomicBool::new(false));
        let open = Arc::new(AtomicBool::new(false));
        let (l, s, o) = (Arc::clone(&log), Arc::clone(&started), Arc::clone(&open));
        let worker = LiveWorker::start(Box::new(move |c| {
            l.lock().unwrap().push(c.profile);
            s.store(true, Ordering::SeqCst);
            while !o.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(picture())
        }));

        worker.ask(content(Profile::Safe));
        while !started.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        worker.ask(content(Profile::Balanced));
        worker.ask(content(Profile::Full));
        open.store(true, Ordering::SeqCst);

        // Wait for the answer of the last request.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if log.lock().unwrap().len() == 2 {
                break;
            }
            assert!(Instant::now() < deadline, "{:?}", log.lock().unwrap());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(*log.lock().unwrap(), [Profile::Safe, Profile::Full]);
    }

    #[test]
    fn the_window_is_woken_when_an_answer_is_there() {
        let worker = LiveWorker::start(Box::new(|_| Ok(picture())));
        let woken = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&woken);
        worker.set_wake(Arc::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }));

        worker.ask(content(Profile::Safe));
        wait_for_answer(&worker);

        let deadline = Instant::now() + Duration::from_secs(5);
        while woken.load(Ordering::SeqCst) == 0 {
            assert!(Instant::now() < deadline, "never woken");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn without_a_request_there_is_no_answer() {
        let worker = LiveWorker::start(Box::new(|_| Ok(picture())));
        std::thread::sleep(Duration::from_millis(30));
        assert!(worker.newest().is_none());
    }

    #[test]
    fn dropping_the_worker_ends_its_thread() {
        let alive = Arc::new(());
        let held = Arc::clone(&alive);
        let worker = LiveWorker::start(Box::new(move |_| {
            let _ = &held;
            Ok(picture())
        }));
        assert_eq!(Arc::strong_count(&alive), 2);

        drop(worker);

        let deadline = Instant::now() + Duration::from_secs(5);
        while Arc::strong_count(&alive) > 1 {
            assert!(Instant::now() < deadline, "the thread still runs");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
