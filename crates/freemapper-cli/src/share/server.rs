// SPDX-License-Identifier: AGPL-3.0-or-later

//! The two servers of a share and what they know together.

use std::fs::File;
use std::io::{Seek as _, Write as _};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use axum::body::{Body, HttpBody as _};
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use freemapper_web::{LocalServer, ServeOptions, WebError, embedded};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{Value, json};

use super::files::{has_extension, is_missing, project_id, shared_files, shared_paths};
use super::returns::{self, Action, FileOutcome, Kept, PROTOCOL, ReturnError};
use crate::errors::Localize as _;
use crate::select::page_lang;
use crate::select_run::strip_verbatim;
use crate::text::{Lang, TEXTS, lang, share_texts, v};

#[derive(RustEmbed)]
#[folder = "web-share/"]
pub(super) struct Assets;

const CSP: &str = "default-src 'self'; img-src 'self' data:; base-uri 'none'; \
                   form-action 'self'; frame-ancestors 'none'";

/// The port people get to know; the next free one when it is taken.
const PREFERRED_PORT: u16 = 8770;
const PORTS_TRIED: u16 = 20;

/// After so many wrong codes the exchange is locked until the next start.
const WRONG_CODES: u32 = 5;
/// How often a return that has to wait is tried again.
const RETRY: Duration = Duration::from_secs(2);
/// The most a request may send: a return of 1 GiB and what the ZIP adds.
const MAX_UPLOAD: u64 = (1 << 30) + (16 << 20);

/// A running share.
pub struct Share {
    pub tablet: LocalServer,
    pub desktop: LocalServer,
    pub state: Arc<ShareState>,
}

pub struct ShareState {
    dir: PathBuf,
    /// The name of the project folder.
    name: String,
    id: String,
    /// Six digits, exchanged for the token of the tablet's server.
    pub code: String,
    progress: Mutex<Progress>,
    /// Held while returns are applied, so they go in one after the other.
    applying: Mutex<()>,
}

#[derive(Default)]
struct Progress {
    wrong_codes: u32,
    /// When a tablet last asked for the list of files.
    connected: Option<String>,
    files_sent: usize,
    returns: Vec<Returned>,
}

struct Returned {
    name: String,
    time: String,
    /// What happened to its files, or why it still waits.
    result: Result<Vec<FileOutcome>, Arc<ReturnError>>,
}

impl Share {
    pub async fn start(dir: &Path, address: Ipv4Addr) -> anyhow::Result<Self> {
        let dir = std::fs::canonicalize(dir).with_context(|| dir.display().to_string())?;
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        let state = Arc::new(ShareState {
            name: name.into_owned(),
            id: project_id(&dir)?,
            code: six_digits()?,
            dir,
            progress: Mutex::default(),
            applying: Mutex::default(),
        });
        let tablet = listen(&state, address).await?;
        let (url, shown) = (tablet.url.clone(), tablet.address.to_string());
        let desktop = freemapper_web::serve(
            |prefix, _| desktop_routes(prefix, &state, &url, shown),
            ServeOptions {
                strict_post: true,
                ..ServeOptions::new(CSP)
            },
        )
        .await?;
        tokio::spawn(apply_when_free(Arc::clone(&state)));
        Ok(Self {
            tablet,
            desktop,
            state,
        })
    }
}

/// The tablet's server on the preferred port or the next free one.
async fn listen(state: &Arc<ShareState>, address: Ipv4Addr) -> Result<LocalServer, WebError> {
    let serve = |port| {
        let options = ServeOptions {
            address,
            port,
            ..ServeOptions::new(CSP)
        };
        freemapper_web::serve(|prefix, _| tablet_routes(prefix, state), options)
    };
    for port in PREFERRED_PORT..=PREFERRED_PORT + PORTS_TRIED {
        match serve(port).await {
            Err(WebError::Bind { .. }) => {}
            other => return other,
        }
    }
    // All of them are taken: whatever the system gives.
    serve(0).await
}

fn six_digits() -> anyhow::Result<String> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random source: {e}"))?;
    Ok(format!("{:06}", u64::from_le_bytes(bytes) % 1_000_000))
}

fn time_of_day() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

impl ShareState {
    fn progress(&self) -> MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies every kept return that is not applied yet, and says on the terminal what happened.
    fn apply_pending(&self) {
        let _one_at_a_time = self.applying.lock().unwrap_or_else(PoisonError::into_inner);
        // Once another run holds the project, the later returns wait for the same reason.
        let mut busy: Option<Arc<ReturnError>> = None;
        for kept in returns::pending(&self.dir) {
            let result = match &busy {
                Some(reason) => Err(Arc::clone(reason)),
                None => returns::apply(&self.dir, &kept).map_err(Arc::new),
            };
            if let Err(reason) = &result
                && matches!(**reason, ReturnError::Busy(_))
            {
                busy = Some(Arc::clone(reason));
            }
            self.record(&kept, result);
        }
    }

    /// Notes the result of `kept` and returns the lines it said on the terminal.
    fn record(
        &self,
        kept: &Kept,
        result: Result<Vec<FileOutcome>, Arc<ReturnError>>,
    ) -> Vec<String> {
        let returned = Returned {
            name: kept.name(),
            time: time_of_day(),
            result,
        };
        let mut progress = self.progress();
        let known = progress
            .returns
            .iter()
            .position(|r| r.name == returned.name);
        // A return that waits is tried every other second; its reason is said once.
        let said = if known.is_none() || returned.result.is_ok() {
            returned.lines(&lang())
        } else {
            Vec::new()
        };
        for line in &said {
            println!("{line}");
        }
        match known {
            Some(at) => progress.returns[at] = returned,
            None => progress.returns.push(returned),
        }
        said
    }

    /// The state of the return `name` for the tablet.
    fn answer(&self, name: &str, lang: &Lang) -> Option<Response> {
        let progress = self.progress();
        let returned = progress.returns.iter().find(|r| r.name == name)?;
        let mut answer = json!({
            "protocol": PROTOCOL,
            "return": returned.name,
            "time": returned.time,
            "lines": returned.lines(lang),
        });
        let status = match &returned.result {
            Ok(files) => {
                answer["state"] = json!("applied");
                answer["files"] = json!(files);
                StatusCode::OK
            }
            Err(_) => {
                answer["state"] = json!("waiting");
                StatusCode::ACCEPTED
            }
        };
        Some((status, Json(answer)).into_response())
    }
}

impl Returned {
    /// A sentence per file, or the one that says why the return waits.
    fn lines(&self, lang: &Lang) -> Vec<String> {
        match &self.result {
            Ok(files) => files.iter().map(|file| line(file, lang)).collect(),
            Err(reason) => vec![TEXTS.text(
                lang,
                "cli-share-waiting",
                &[
                    ("folder", v(format!("returns/{}", self.name))),
                    ("reason", v(reason.localize(lang))),
                ],
            )],
        }
    }

    fn replaced_map(&self) -> bool {
        self.result.as_ref().is_ok_and(|files| {
            files
                .iter()
                .any(|f| f.action == Action::Replaced && has_extension(&f.path, "omap"))
        })
    }
}

fn line(file: &FileOutcome, lang: &Lang) -> String {
    let id = match file.action {
        Action::Replaced => "cli-share-did-replace",
        Action::Beside | Action::Stored if file.unreadable => "cli-share-did-put-unreadable-beside",
        Action::Beside => "cli-share-did-put-beside",
        Action::Unchanged => "cli-share-did-nothing",
        Action::Stored => "cli-share-did-store",
    };
    let args = [("path", v(&file.path)), ("stored", v(&file.stored_as))];
    let line = TEXTS.text(lang, id, &args);
    match (file.added, file.gone) {
        (Some(added), Some(gone)) => {
            let args = [("added", v(added)), ("gone", v(gone))];
            let objects = TEXTS.text(lang, "cli-share-objects", &args);
            format!("{line} {objects}")
        }
        _ => line,
    }
}

async fn apply_when_free(state: Arc<ShareState>) {
    loop {
        let state = Arc::clone(&state);
        let _ = tokio::task::spawn_blocking(move || state.apply_pending()).await;
        tokio::time::sleep(RETRY).await;
    }
}

fn desktop_routes(prefix: &str, state: &Arc<ShareState>, url: &str, address: String) -> Router {
    let qr = qr_svg(url);
    let show = move |State(state): State<Arc<ShareState>>, headers: HeaderMap| async move {
        let lang = page_lang(&headers);
        let progress = state.progress();
        let returns: Vec<Value> = progress
            .returns
            .iter()
            .map(|r| {
                json!({ "time": r.time, "lines": r.lines(&lang), "replaced_map": r.replaced_map() })
            })
            .collect();
        Json(json!({
            "folder": strip_verbatim(&state.dir.display().to_string()),
            "address": address,
            "code": state.code,
            "locked": progress.wrong_codes >= WRONG_CODES,
            "connected": progress.connected,
            "files_sent": progress.files_sent,
            "returns": returns,
        }))
    };
    Router::new()
        .route(&format!("{prefix}/"), get(|| page("desktop.html")))
        .route(&format!("{prefix}/assets/{{*path}}"), get(asset))
        .route(&format!("{prefix}/api/texts"), get(texts))
        .route(&format!("{prefix}/api/state"), get(show))
        .route(
            &format!("{prefix}/qr.svg"),
            get(|| async move { ([(header::CONTENT_TYPE, "image/svg+xml")], qr) }),
        )
        .with_state(Arc::clone(state))
}

/// `url` as a QR code with the quiet zone of four modules around it.
fn qr_svg(url: &str) -> String {
    use std::fmt::Write as _;
    let Ok(code) = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium) else {
        return String::new();
    };
    let mut path = String::new();
    for y in 0..code.size() {
        for x in (0..code.size()).filter(|x| code.get_module(*x, y)) {
            let _ = write!(path, "M{},{}h1v1h-1z", x + 4, y + 4);
        }
    }
    let side = code.size() + 8;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" shape-rendering="crispEdges"><rect width="{side}" height="{side}" fill="#fff"/><path d="{path}"/></svg>"##
    )
}

/// `url` as a QR code for a terminal: two modules above each other share one character, always
/// dark on white, whatever colours the terminal has, with the quiet zone around it.
pub fn qr_terminal(url: &str) -> String {
    let Ok(code) = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium) else {
        return String::new();
    };
    let (from, to) = (-4, code.size() + 4);
    let mut lines = String::new();
    for y in (from..to).step_by(2) {
        lines.push_str("\x1b[38;5;16;48;5;231m");
        lines.extend((from..to).map(|x| {
            match (code.get_module(x, y), code.get_module(x, y + 1)) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            }
        }));
        lines.push_str("\x1b[0m\n");
    }
    lines
}

fn tablet_routes(prefix: &str, state: &Arc<ShareState>) -> Router {
    let token = prefix.trim_start_matches('/').to_owned();
    Router::new()
        // Known without the token: the page that asks for the code, and its files.
        .route("/", get(|| page("code.html")))
        .route("/assets/{*path}", get(asset))
        .route("/code-texts", get(texts))
        .route(
            "/code",
            post(move |state, headers, body| exchange(state, headers, body, token)),
        )
        .route(&format!("{prefix}/"), get(|| page("tablet.html")))
        .route(&format!("{prefix}/assets/{{*path}}"), get(asset))
        .route(&format!("{prefix}/api/texts"), get(texts))
        .route(&format!("{prefix}/info"), get(info))
        .route(&format!("{prefix}/file/{{*path}}"), get(file))
        .route(&format!("{prefix}/project.zip"), get(project_zip))
        .route(&format!("{prefix}/return"), post(take_return))
        .route(&format!("{prefix}/return/{{name}}"), get(return_state))
        .route(&format!("{prefix}/upload"), post(take_upload))
        .with_state(Arc::clone(state))
}

async fn page(name: &'static str) -> Response {
    embedded::<Assets>(name)
}

async fn asset(UrlPath(path): UrlPath<String>) -> Response {
    embedded::<Assets>(&path)
}

async fn texts(headers: HeaderMap) -> Response {
    let lang = page_lang(&headers);
    Json(json!({ "lang": lang.code(), "texts": share_texts(&lang) })).into_response()
}

fn refusal(status: StatusCode, code: &str, error: String) -> Response {
    (status, Json(json!({ "code": code, "error": error }))).into_response()
}

fn return_refusal(error: &ReturnError, lang: &Lang) -> Response {
    let status = match error {
        ReturnError::OtherProject => StatusCode::CONFLICT,
        ReturnError::TooLarge | ReturnError::TooMany => StatusCode::PAYLOAD_TOO_LARGE,
        ReturnError::Busy(_) | ReturnError::Failed(_) => StatusCode::INTERNAL_SERVER_ERROR,
        ReturnError::OtherProtocol(_) | ReturnError::NotAccepted(_) | ReturnError::Damaged(_) => {
            StatusCode::BAD_REQUEST
        }
    };
    refusal(status, error.code(), error.localize(lang))
}

fn failure(error: &anyhow::Error) -> Response {
    let message = crate::errors::message(error.as_ref(), &lang());
    refusal(StatusCode::INTERNAL_SERVER_ERROR, "failed", message)
}

/// Runs `work`, which reads or writes files, away from the tasks that answer requests.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    tokio::task::spawn_blocking(work).await?
}

#[derive(Deserialize)]
struct CodeBody {
    code: String,
}

async fn exchange(
    State(state): State<Arc<ShareState>>,
    headers: HeaderMap,
    Json(body): Json<CodeBody>,
    token: String,
) -> Response {
    let text = |id| TEXTS.text(&page_lang(&headers), id, &[]);
    let mut progress = state.progress();
    if progress.wrong_codes >= WRONG_CODES {
        let status = StatusCode::TOO_MANY_REQUESTS;
        return refusal(status, "locked", text("share-code-locked"));
    }
    if body.code != state.code {
        progress.wrong_codes += 1;
        return refusal(StatusCode::FORBIDDEN, "wrong", text("cli-share-code-wrong"));
    }
    Json(json!({ "token": token })).into_response()
}

async fn info(State(state): State<Arc<ShareState>>) -> Response {
    let dir = state.dir.clone();
    match blocking(move || shared_files(&dir)).await {
        Ok(files) => {
            state.progress().connected = Some(time_of_day());
            Json(json!({
                "protocol": PROTOCOL,
                "program": env!("CARGO_PKG_VERSION"),
                "project": { "id": state.id, "name": state.name },
                "files": files,
            }))
            .into_response()
        }
        Err(error) => failure(&error),
    }
}

async fn file(State(state): State<Arc<ShareState>>, UrlPath(path): UrlPath<String>) -> Response {
    let dir = state.dir.clone();
    // Only a path of the list is opened, so no `..` and no other file gets through.
    let opened = blocking(move || {
        if !shared_paths(&dir)?.contains(&path) {
            return Ok(None);
        }
        let full = dir.join(&path);
        let file = File::open(&full).with_context(|| full.display().to_string())?;
        Ok(Some(file))
    });
    match opened.await {
        Ok(Some(file)) => {
            state.progress().files_sent += 1;
            send(file, "application/octet-stream")
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => failure(&error),
    }
}

/// `file` as the body of an answer, with its length: a connection that breaks is seen as such.
fn send(file: File, content_type: &'static str) -> Response {
    let length = match file.metadata() {
        Ok(metadata) => metadata.len(),
        Err(error) => return failure(&error.into()),
    };
    let stream = tokio_util::io::ReaderStream::new(tokio::fs::File::from_std(file));
    let headers = [
        (header::CONTENT_TYPE, content_type.to_owned()),
        (header::CONTENT_LENGTH, length.to_string()),
    ];
    (headers, Body::from_stream(stream)).into_response()
}

async fn project_zip(State(state): State<Arc<ShareState>>) -> Response {
    let (dir, name) = (state.dir.clone(), state.name.clone());
    match blocking(move || zip_project(&dir, &name)).await {
        Ok((zip, files)) => {
            {
                let mut progress = state.progress();
                progress.connected = Some(time_of_day());
                progress.files_sent += files;
            }
            let mut response = send(zip, "application/zip");
            response.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                header::HeaderValue::from_static("attachment; filename=\"project.zip\""),
            );
            response
        }
        Err(error) => failure(&error),
    }
}

/// The shared files in one ZIP, below a folder with the name of the project, and their number.
fn zip_project(dir: &Path, name: &str) -> anyhow::Result<(File, usize)> {
    let paths = shared_paths(dir)?;
    let mut zip = zip::ZipWriter::new(tempfile::tempfile_in(dir)?);
    let mut sent = 0;
    for path in &paths {
        let full = dir.join(path);
        let Some(mut file) = open_listed(&full)? else {
            continue;
        };
        sent += 1;
        // The images are packed already.
        let method = if has_extension(path, "omap") {
            zip::CompressionMethod::Deflated
        } else {
            zip::CompressionMethod::Stored
        };
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(method)
            .large_file(needs_zip64(file.metadata()?.len()));
        zip.start_file(format!("{name}/{path}"), options)?;
        std::io::copy(&mut file, &mut zip)?;
    }
    let mut file = zip.finish()?;
    file.rewind()?;
    Ok((file, sent))
}

/// A file of the list, or `None` when it was taken away after it was listed.
fn open_listed(full: &Path) -> anyhow::Result<Option<File>> {
    match File::open(full).with_context(|| full.display().to_string()) {
        Err(e) if is_missing(&e) => Ok(None),
        file => Ok(Some(file?)),
    }
}

/// Whether a file of `length` bytes needs the large fields of ZIP64.
fn needs_zip64(length: u64) -> bool {
    length >= u64::from(u32::MAX)
}

async fn take_return(
    State(state): State<Arc<ShareState>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let id = state.id.clone();
    let keep = move |dir: &Path, zip| returns::keep(dir, &id, zip);
    take(state, &page_lang(&headers), body, keep).await
}

#[derive(Deserialize)]
struct UploadQuery {
    name: String,
}

async fn take_upload(
    State(state): State<Arc<ShareState>>,
    headers: HeaderMap,
    Query(query): Query<UploadQuery>,
    body: Body,
) -> Response {
    let id = state.id.clone();
    let keep = move |dir: &Path, content| returns::keep_file(dir, &id, &query.name, content);
    take(state, &page_lang(&headers), body, keep).await
}

/// Receives `body`, lets `keep` store it and applies what is pending. The answer comes after the
/// return is kept, so a tablet that got one may count its files as sent.
async fn take(
    state: Arc<ShareState>,
    lang: &Lang,
    body: Body,
    keep: impl FnOnce(&Path, File) -> Result<Kept, ReturnError> + Send + 'static,
) -> Response {
    let received = match receive(&state.dir, body, MAX_UPLOAD).await {
        Ok(received) => received,
        Err(error) => return return_refusal(&error, lang),
    };
    let work = Arc::clone(&state);
    let kept = blocking(move || {
        let kept = keep(&work.dir, received);
        if kept.is_ok() {
            work.apply_pending();
        }
        Ok(kept)
    });
    match kept.await {
        Ok(Ok(kept)) => state
            .answer(&kept.name(), lang)
            .unwrap_or_else(|| still_waiting(&kept)),
        Ok(Err(error)) => return_refusal(&error, lang),
        Err(error) => failure(&error),
    }
}

/// The answer for a kept return that could not be read again.
fn still_waiting(kept: &Kept) -> Response {
    let answer = json!({
        "protocol": PROTOCOL,
        "return": kept.name(),
        "state": "waiting",
        "time": time_of_day(),
        "lines": [],
    });
    (StatusCode::ACCEPTED, Json(answer)).into_response()
}

/// Writes `body` to a file without a name in the project folder, where there must be room for it
/// anyway. It is gone when the connection breaks.
async fn receive(dir: &Path, mut body: Body, limit: u64) -> Result<File, ReturnError> {
    let failed = |e: std::io::Error| ReturnError::Failed(format!("{}: {e}", dir.display()));
    let mut file = tempfile::tempfile_in(dir).map_err(failed)?;
    let mut size = 0;
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        let frame = frame.map_err(|e| ReturnError::Damaged(e.to_string()))?;
        let Ok(piece) = frame.into_data() else {
            continue;
        };
        size += piece.len() as u64;
        if size > limit {
            return Err(ReturnError::TooLarge);
        }
        file.write_all(&piece).map_err(failed)?;
    }
    file.rewind().map_err(failed)?;
    Ok(file)
}

async fn return_state(
    State(state): State<Arc<ShareState>>,
    headers: HeaderMap,
    UrlPath(name): UrlPath<String>,
) -> Response {
    state
        .answer(&name, &page_lang(&headers))
        .unwrap_or_else(|| StatusCode::NOT_FOUND.into_response())
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    fn file(path: &str, action: Action) -> FileOutcome {
        FileOutcome {
            path: path.to_owned(),
            action,
            stored_as: path.to_owned(),
            new_base: None,
            added: None,
            gone: None,
            unreadable: false,
        }
    }

    fn state(dir: &Path) -> Arc<ShareState> {
        Arc::new(ShareState {
            dir: dir.to_owned(),
            name: String::new(),
            id: String::new(),
            code: String::new(),
            progress: Mutex::default(),
            applying: Mutex::default(),
        })
    }

    fn kept() -> Kept {
        Kept {
            folder: PathBuf::from("returns/now"),
            header: returns::ReturnHeader {
                protocol: PROTOCOL,
                project_id: String::new(),
                bases: std::collections::BTreeMap::new(),
            },
            files: Vec::new(),
        }
    }

    #[tokio::test]
    async fn the_address_that_was_asked_for_is_the_one_listened_on() {
        let dir = tempfile::tempdir().expect("folder");
        // The server refuses "any" address, so it is not swapped for this computer alone.
        assert!(
            listen(&state(dir.path()), Ipv4Addr::UNSPECIFIED)
                .await
                .is_err()
        );
    }

    #[test]
    fn a_return_that_waits_is_said_once_and_its_result_when_it_is_in() {
        let dir = tempfile::tempdir().expect("folder");
        let state = state(dir.path());
        let waits = || Err(Arc::new(ReturnError::TooLarge));
        assert_eq!(state.record(&kept(), waits()).len(), 1);
        assert_eq!(state.record(&kept(), waits()).len(), 0);
        let done = Ok(vec![file("a.gpx", Action::Stored)]);
        assert_eq!(state.record(&kept(), done).len(), 1);
    }

    #[test]
    fn a_line_tells_an_unreadable_map_and_the_counted_objects() {
        let lang = Lang::english();
        for action in [Action::Beside, Action::Stored] {
            let mut outcome = file("a.omap", action);
            let readable = line(&outcome, &lang);
            outcome.unreadable = true;
            assert_ne!(line(&outcome, &lang), readable);
        }
        let mut outcome = file("a.omap", Action::Replaced);
        let plain = line(&outcome, &lang);
        (outcome.added, outcome.gone) = (Some(7), Some(3));
        let counted = line(&outcome, &lang);
        assert!(
            counted.starts_with(&plain) && counted.len() > plain.len(),
            "{counted}"
        );
        assert!(counted.contains('7') && counted.contains('3'), "{counted}");
    }

    #[test]
    fn a_failure_and_a_return_still_waiting_have_their_status() {
        let failed = failure(&anyhow::anyhow!("broken"));
        assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(still_waiting(&kept()).status(), StatusCode::ACCEPTED);
    }

    #[cfg(unix)]
    #[test]
    fn a_listed_file_that_cannot_be_opened_is_an_error() {
        let dir = tempfile::tempdir().expect("folder");
        std::fs::write(dir.path().join("a"), "a").expect("file");
        assert!(open_listed(&dir.path().join("a/b.omap")).is_err());
    }

    #[test]
    fn an_upload_may_be_a_gibibyte_and_what_the_zip_adds() {
        assert_eq!(MAX_UPLOAD, 1_090_519_040);
    }

    #[tokio::test]
    async fn an_upload_up_to_the_limit_is_kept_and_a_longer_one_refused() {
        let dir = tempfile::tempdir().expect("folder");
        let mut kept = String::new();
        receive(dir.path(), Body::from("12345"), 5)
            .await
            .expect("kept")
            .read_to_string(&mut kept)
            .expect("content");
        assert_eq!(kept, "12345");
        let refused = receive(dir.path(), Body::from("123456"), 5).await;
        assert!(matches!(refused, Err(ReturnError::TooLarge)), "{refused:?}");
    }

    #[test]
    fn the_time_of_day_is_hours_and_minutes() {
        let time = time_of_day();
        assert!(
            chrono::NaiveTime::parse_from_str(&time, "%H:%M").is_ok(),
            "{time}"
        );
    }

    #[test]
    fn only_a_map_that_was_replaced_counts_as_one() {
        let returned = |result| Returned {
            name: String::new(),
            time: String::new(),
            result,
        };
        for (path, action, expected) in [
            ("park.omap", Action::Replaced, true),
            ("park.omap", Action::Beside, false),
            ("track.gpx", Action::Replaced, false),
        ] {
            let files = vec![file(path, action)];
            assert_eq!(returned(Ok(files)).replaced_map(), expected, "{path}");
        }
        assert!(!returned(Err(Arc::new(ReturnError::TooLarge))).replaced_map());
    }

    #[test]
    fn the_qr_code_has_four_modules_of_quiet_zone_on_each_side() {
        let url = "http://192.168.178.23:8770/";
        let code = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium).expect("code");
        let side = code.size() + 8;
        let svg = qr_svg(url);
        assert!(
            svg.contains(&format!("viewBox=\"0 0 {side} {side}\"")),
            "{svg}"
        );
    }

    #[test]
    fn a_listed_file_that_is_gone_is_left_out() {
        let dir = tempfile::tempdir().expect("folder");
        let path = dir.path().join("a.omap");
        assert!(open_listed(&path).expect("gone").is_none());
        std::fs::write(&path, "a").expect("file");
        assert!(open_listed(&path).expect("there").is_some());
    }

    #[test]
    fn zip64_starts_where_the_old_length_field_ends() {
        assert!(!needs_zip64(u64::from(u32::MAX) - 1));
        assert!(needs_zip64(u64::from(u32::MAX)));
    }
}
