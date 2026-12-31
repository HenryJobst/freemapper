// SPDX-License-Identifier: AGPL-3.0-or-later

//! "Open in Gratic" (ADR 0301): sends the map of a project to the map editor gratic.app, into the
//! account of the person, without a secret key. freemapper makes up a one-time code and the browser
//! opens a page of Gratic with the SHA-256 of it. Once the person has pressed "Accept" there, the
//! file goes out with the code itself. The rules: <https://gratic.app/partners#4-without-a-key>.
//! The file is the `.gratic` of [`freemapper::gratic`], with the candidate layers (ADR 0316); a
//! map that cannot be written as one goes as its `.omap`.
//!
//! Neither the code nor the link may be shown or logged: whoever opens the link first can take the
//! map into their own account. So neither type here derives `Debug`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use freemapper::gratic::NoPackage;
use freemapper::project::{ProjectFile, map_path};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::text::{Lang, TEXTS, v};
use crate::tiles::USER_AGENT;

const API: &str = "https://api.gratic.app";
const PAGE: &str = "https://my.gratic.app";

/// The largest Mapper file Gratic reads.
const MAX_MAP_BYTES: u64 = 13_000_000;
/// The longest map name Gratic takes, in characters.
const MAX_NAME_CHARS: usize = 200;
/// More than any answer of Gratic needs.
const MAX_ANSWER_BYTES: u64 = 256 * 1024;
/// The longest text of Gratic that is shown, in characters.
const MAX_MESSAGE_CHARS: usize = 500;
/// How often a file is sent again after an answer that allows it without naming a time.
const REPEATS: u32 = 2;

/// How long the steps wait. Tests use shorter times.
#[derive(Clone, Copy)]
struct Pace {
    /// Between two questions whether the person has accepted.
    ask_every: Duration,
    /// For the person to sign in and accept.
    person_has: Duration,
    /// For one file that has to be sent again.
    sending_has: Duration,
    /// The unit of `Retry-After`.
    second: Duration,
}

const PACE: Pace = Pace {
    ask_every: Duration::from_secs(2),
    person_has: Duration::from_secs(10 * 60),
    sending_has: Duration::from_secs(5 * 60),
    second: Duration::from_secs(1),
};

/// Where a transfer stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// The person has not accepted yet.
    Waiting,
    Sending,
    /// With what did not go, for the person, when not everything did.
    Done(Option<String>),
    /// With the reason, for the person.
    Failed(String),
    Cancelled,
}

impl Status {
    /// The name the page sees.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Status::Waiting => "waiting",
            Status::Sending => "sending",
            Status::Done(_) => "done",
            Status::Failed(_) => "failed",
            Status::Cancelled => "cancelled",
        }
    }

    fn active(&self) -> bool {
        matches!(self, Status::Waiting | Status::Sending)
    }
}

/// The one-time code of a transfer.
struct Code(String);

impl Code {
    fn new() -> Result<Self, String> {
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
        Ok(Self(URL_SAFE_NO_PAD.encode(bytes)))
    }

    /// The SHA-256 of the characters of the code, in lower-case hex: all the browser gets.
    fn in_link(&self) -> String {
        Sha256::digest(self.0.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

/// An answer of Gratic: the status, its JSON object and the seconds of `Retry-After`.
struct Answer {
    status: u16,
    said: Value,
    wait: Option<u32>,
}

impl Answer {
    fn error(&self) -> Option<String> {
        self.said["error"].as_str().map(shown)
    }
}

/// A text of the server as it may be shown: without control characters, of a bounded length.
fn shown(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(MAX_MESSAGE_CHARS)
        .collect()
}

/// What Gratic says about a code.
enum State {
    Waiting,
    /// With the reason when the last file was refused.
    Accepted(Option<String>),
    Received,
    /// This code or request will not get further.
    Over(String),
    /// Gratic asks to wait.
    Busy(u32),
    /// No answer, or one that is not from Gratic.
    Unknown,
}

/// The two addresses of Gratic a transfer calls.
#[derive(Clone)]
struct Service {
    agent: ureq::Agent,
    api: String,
}

impl Service {
    fn config() -> ureq::config::Config {
        ureq::Agent::config_builder()
            // The code goes to Gratic only.
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
    }

    /// One request; `None` without an answer of Gratic. The error of the request is dropped: there
    /// is nothing in it the person could act on.
    fn call(&self, code: &Code, name: Option<&str>, body: Option<&[u8]>) -> Option<Answer> {
        let bearer = format!("Bearer {}", code.0);
        let response = match body {
            None => self
                .agent
                .get(format!("{}/api/receive", self.api))
                .header("Authorization", &bearer)
                .header("User-Agent", USER_AGENT)
                .config()
                .timeout_global(Some(Duration::from_secs(30)))
                .build()
                .call(),
            Some(body) => self
                .agent
                .post(format!("{}/api/receive/map", self.api))
                .query_pairs(name.map(|name| ("name", name)))
                .header("Authorization", &bearer)
                .header("User-Agent", USER_AGENT)
                .header("Content-Type", "application/octet-stream")
                .config()
                .timeout_global(Some(Duration::from_secs(180)))
                .build()
                .send(body),
        };
        let mut response = response.ok()?;
        let wait = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse().ok());
        let bytes = response
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER_BYTES)
            .read_to_vec()
            .ok()?;
        // A proxy or the sign-in page of a network answers something else.
        let said: Value = serde_json::from_slice(&bytes).ok()?;
        (said["status"].is_string() || said["error"].is_string()).then(|| Answer {
            status: response.status().as_u16(),
            said,
            wait,
        })
    }

    fn ask(&self, code: &Code) -> State {
        let Some(answer) = self.call(code, None, None) else {
            return State::Unknown;
        };
        if answer.status != 200 {
            return match (answer.wait, answer.error()) {
                (Some(wait), _) => State::Busy(wait),
                (None, Some(error)) if answer.status < 500 => State::Over(error),
                _ => State::Unknown,
            };
        }
        match answer.said["status"].as_str() {
            Some("waiting") => State::Waiting,
            Some("accepted") => State::Accepted(answer.error()),
            Some("received") => State::Received,
            Some("closed") => State::Over(answer.error().unwrap_or_default()),
            _ => State::Unknown,
        }
    }
}

/// What became of a file whose answer got lost.
enum Became {
    Arrived,
    /// Gratic does not have it: it is to be sent again.
    Unsent,
    /// With the reason Gratic gives for the last file it refused.
    Refused(String),
    Over(Status),
}

/// One map on its way to Gratic.
struct Transfer {
    service: Service,
    code: Code,
    pace: Pace,
    dir: PathBuf,
    name: Option<String>,
    lang: Lang,
    status: Mutex<Status>,
    /// Called after every change of the status.
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Transfer {
    fn status(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn text(&self, id: &str) -> String {
        TEXTS.text(&self.lang, id, &[])
    }

    /// The words of Gratic, as such.
    fn refused(&self, message: &str) -> Status {
        Status::Failed(refusal(&self.lang, message))
    }

    /// Changes the status, unless the person has cancelled meanwhile.
    fn advance(&self, next: Status) -> bool {
        {
            let mut status = self.status();
            if !status.active() {
                return false;
            }
            *status = next;
        }
        (self.wake)();
        true
    }

    /// Whether the map is over the size of a Mapper file and does not pack either. Asked here,
    /// because packing takes seconds and the click must not wait for it.
    fn cannot_go(&self) -> Option<Status> {
        (too_large(&map_path(&self.dir)) && freemapper::gratic::package(&self.dir).is_err())
            .then(|| Status::Failed(self.text("cli-gratic-too-large")))
    }

    /// The `.omap` in place of a `.gratic` file Gratic refused with `message`, and the note.
    fn fall_back(&self, message: &str) -> Option<(Vec<u8>, Option<String>)> {
        let omap = read_map(&map_path(&self.dir), &self.lang).ok()?;
        let why = TEXTS.text(
            &self.lang,
            "cli-gratic-why-refused",
            &[("message", v(message))],
        );
        Some((omap, Some(only_base(&self.lang, Some(why)))))
    }

    fn run(&self) {
        if let Some(end) = self.cannot_go().or_else(|| self.wait_for_the_person()) {
            self.advance(end);
        } else if self.advance(Status::Sending) {
            let end = self.send();
            self.advance(end);
        }
    }

    /// Asks until the person has accepted (`None`); else how the transfer ended.
    fn wait_for_the_person(&self) -> Option<Status> {
        let until = Instant::now() + self.pace.person_has;
        loop {
            if !self.status().active() {
                return Some(Status::Cancelled);
            }
            let mut pause = self.pace.ask_every;
            let mut answered = true;
            match self.service.ask(&self.code) {
                State::Accepted(_) => return None,
                State::Received => return Some(Status::Done(None)),
                State::Over(message) => return Some(self.refused(&message)),
                State::Busy(wait) => pause = pause.max(self.pace.second * wait),
                State::Waiting => {}
                State::Unknown => answered = false,
            }
            if Instant::now() + pause >= until {
                return Some(Status::Failed(self.text(if answered {
                    "cli-gratic-not-accepted"
                } else {
                    "cli-gratic-no-answer"
                })));
            }
            std::thread::sleep(pause);
        }
    }

    /// Sends the file. The same file with the same code never makes a second map, so it can be
    /// sent again; after a lost answer Gratic is asked first what became of it.
    fn send(&self) -> Status {
        // Built now, so that it is the map as the person last saved it.
        let (mut map, mut note, mut packed) = match file_to_send(&self.dir, &self.lang) {
            Ok(file) => file,
            Err(message) => return Status::Failed(message),
        };
        let until = Instant::now() + self.pace.sending_has;
        let mut repeats = 0;
        let mut last = self.text("cli-gratic-no-answer");
        // Whether the `.omap` follows a refused `.gratic` file and may still be sent once more.
        let mut once_more = false;
        loop {
            let (refused, pause) =
                match self
                    .service
                    .call(&self.code, self.name.as_deref(), Some(&map))
                {
                    Some(answer) if matches!(answer.status, 200 | 201) => {
                        return Status::Done(note);
                    }
                    // Gratic takes another file after a refusal: the map goes as before.
                    Some(answer)
                        if packed && matches!(answer.status, 400 | 413 | 415 | 422 | 502) =>
                    {
                        (Some(answer.error().unwrap_or_default()), None)
                    }
                    Some(answer) => {
                        last = refusal(&self.lang, &answer.error().unwrap_or_default());
                        let pause = match answer.wait {
                            Some(wait) => self.pace.second * wait,
                            None if matches!(answer.status, 408 | 500) && repeats < REPEATS => {
                                repeats += 1;
                                self.pace.ask_every
                            }
                            None => return Status::Failed(last),
                        };
                        (None, Some(pause))
                    }
                    None => match self.what_became_of_it(until) {
                        Became::Arrived => return Status::Done(note),
                        Became::Unsent => (None, Some(self.pace.ask_every)),
                        Became::Refused(message) if packed => (Some(message), None),
                        // Gratic may still name the refusal of the file before this one. Sending
                        // the same file again never makes a second map.
                        Became::Refused(_) if once_more => {
                            once_more = false;
                            (None, Some(self.pace.ask_every))
                        }
                        Became::Refused(message) => return self.refused(&message),
                        Became::Over(end) => return end,
                    },
                };
            if let Some(message) = refused {
                let Some(fallback) = self.fall_back(&message) else {
                    return self.refused(&message);
                };
                (map, note) = fallback;
                packed = false;
                once_more = true;
                continue;
            }
            let pause = pause.unwrap_or(self.pace.ask_every);
            if Instant::now() + pause >= until {
                return Status::Failed(last);
            }
            std::thread::sleep(pause);
        }
    }

    /// Asks after a lost answer until Gratic says something.
    fn what_became_of_it(&self, until: Instant) -> Became {
        loop {
            let mut pause = self.pace.ask_every;
            match self.service.ask(&self.code) {
                State::Received => return Became::Arrived,
                State::Accepted(None) => return Became::Unsent,
                State::Accepted(Some(message)) => return Became::Refused(message),
                State::Over(message) => return Became::Over(self.refused(&message)),
                State::Busy(wait) => pause = pause.max(self.pace.second * wait),
                State::Waiting | State::Unknown => {}
            }
            if Instant::now() + pause >= until {
                return Became::Over(Status::Failed(self.text("cli-gratic-no-answer")));
            }
            std::thread::sleep(pause);
        }
    }
}

fn refusal(lang: &Lang, message: &str) -> String {
    TEXTS.text(lang, "cli-gratic-refused", &[("message", v(message))])
}

/// The note of a map that went as its `.omap`, with `why` when there is a reason to name.
fn only_base(lang: &Lang, why: Option<String>) -> String {
    let base = TEXTS.text(lang, "cli-gratic-only-base", &[]);
    match why {
        Some(why) => format!("{base} {why}"),
        None => base,
    }
}

/// What goes to Gratic for the project in `dir`, the note about what stays behind, and whether
/// it is the `.gratic` file; else it is the `.omap`.
fn file_to_send(dir: &Path, lang: &Lang) -> Result<(Vec<u8>, Option<String>, bool), String> {
    let package = match freemapper::gratic::package(dir) {
        Ok(package) => package,
        Err(why) => {
            let why = match why {
                NoPackage::Symbols => Some("cli-gratic-why-symbols"),
                NoPackage::Size => Some("cli-gratic-why-size"),
                NoPackage::Other => None,
            };
            let why = why.map(|id| TEXTS.text(lang, id, &[]));
            let map = read_map(&map_path(dir), lang)?;
            return Ok((map, Some(only_base(lang, why)), false));
        }
    };
    let note: Vec<String> = [
        ("cli-gratic-left-out", package.left_out),
        ("cli-gratic-broken", package.broken),
    ]
    .into_iter()
    .filter(|(_, layers)| !layers.is_empty())
    .map(|(id, layers)| TEXTS.text(lang, id, &[("layers", v(layers.join(", ")))]))
    .collect();
    let note = (!note.is_empty()).then(|| note.join(" "));
    Ok((package.bytes, note, true))
}

/// The bytes of the map at `path`, when Gratic can take them; else why not, in `lang`.
fn read_map(path: &Path, lang: &Lang) -> Result<Vec<u8>, String> {
    check_map(path, lang)?;
    std::fs::read(path).map_err(|e| TEXTS.text(lang, "cli-gratic-unreadable", &[("error", v(e))]))
}

fn check_map(path: &Path, lang: &Lang) -> Result<(), String> {
    match std::fs::metadata(path) {
        Ok(_) if too_large(path) => Err(TEXTS.text(lang, "cli-gratic-too-large", &[])),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(TEXTS.text(lang, "cli-gratic-no-map", &[]))
        }
        Err(e) => Err(TEXTS.text(lang, "cli-gratic-unreadable", &[("error", v(e))])),
    }
}

/// Whether the file at `path` is larger than a Mapper file Gratic reads.
fn too_large(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.len() > MAX_MAP_BYTES)
}

/// The name of the map in Gratic: the title of the project, else the name of its file.
fn map_name(project: &ProjectFile, map: &Path) -> Option<String> {
    let title = project.title.clone().unwrap_or_default();
    let title = if title.trim().is_empty() {
        map.file_stem()?.to_string_lossy().into_owned()
    } else {
        title
    };
    let name: String = title
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The way to Gratic of one area page or window: one transfer at a time.
pub(crate) struct Gratic {
    service: Service,
    pace: Pace,
    current: Mutex<Option<Arc<Transfer>>>,
}

impl Gratic {
    pub(crate) fn real() -> Self {
        Self::with(
            API,
            freemapper::fetch::guarded_agent(Service::config()),
            PACE,
        )
    }

    fn with(api: &str, agent: ureq::Agent, pace: Pace) -> Self {
        Self {
            service: Service {
                agent,
                api: api.to_string(),
            },
            pace,
            current: Mutex::new(None),
        }
    }

    fn current(&self) -> MutexGuard<'_, Option<Arc<Transfer>>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts to send the map of the project in `dir` and returns the link for the browser, which
    /// must not be shown or logged. The error is for the person, in `lang`.
    pub(crate) fn start(
        &self,
        dir: &Path,
        lang: &Lang,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<String, String> {
        let mut current = self.current();
        if current.as_ref().is_some_and(|t| t.status().active()) {
            return Err(TEXTS.text(lang, "cli-gratic-busy", &[]));
        }
        let map = map_path(dir);
        // Refused now rather than after the person accepted. A map that packs as `.gratic` may
        // be larger than the `.omap` Gratic takes: the worker finds that out.
        if !too_large(&map) {
            check_map(&map, lang)?;
        }
        let project = ProjectFile::load(dir).map_err(|e| crate::errors::message(&e, lang))?;
        let code = Code::new()
            .map_err(|e| TEXTS.text(lang, "cli-internal-error", &[("message", v(e))]))?;
        let link = format!("{PAGE}/receive?app=freemapper#{}", code.in_link());
        let transfer = Arc::new(Transfer {
            service: self.service.clone(),
            code,
            pace: self.pace,
            name: map_name(&project, &map),
            dir: dir.to_path_buf(),
            lang: lang.clone(),
            status: Mutex::new(Status::Waiting),
            wake,
        });
        let worker = Arc::clone(&transfer);
        std::thread::Builder::new()
            .name("gratic".to_string())
            .spawn(move || worker.run())
            .map_err(|e| TEXTS.text(lang, "cli-internal-error", &[("message", v(e))]))?;
        *current = Some(transfer);
        Ok(link)
    }

    /// Where the current or last transfer stands.
    pub(crate) fn status(&self) -> Option<Status> {
        self.current().as_ref().map(|t| t.status().clone())
    }

    /// Stops a transfer that waits for the person: nothing is sent. A file on its way cannot be
    /// called back.
    pub(crate) fn cancel(&self) -> bool {
        let Some(transfer) = self.current().clone() else {
            return false;
        };
        let mut status = transfer.status();
        let waiting = *status == Status::Waiting;
        if waiting {
            *status = Status::Cancelled;
        }
        waiting
    }

    /// Whether the file is on its way: the program must not end now.
    pub(crate) fn sending(&self) -> bool {
        self.status() == Some(Status::Sending)
    }
}

#[cfg(test)]
impl Gratic {
    /// Another server instead of Gratic, on this computer: its agent has no address check. Tests
    /// only, so no build that ships has such an agent.
    pub(crate) fn with_base(api: &str) -> Self {
        let pace = Pace {
            ask_every: Duration::from_millis(5),
            person_has: Duration::from_secs(5),
            sending_has: Duration::from_secs(5),
            second: Duration::from_millis(5),
        };
        Self::with(api, Service::config().into(), pace)
    }
}

#[cfg(test)]
pub(crate) mod tests;
