// SPDX-License-Identifier: AGPL-3.0-or-later

//! The area selection page: a local web server for one project folder. The user draws or picks the
//! map area in the browser; saving writes it to `freemapper.toml`.
//!
//! The server listens on 127.0.0.1 only. Every path starts with a random token, and requests for
//! another host name are refused, so other websites cannot reach it (also not by DNS rebinding).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use crate::errors::message;
use crate::estimate::estimate_json;
use crate::gratic::Gratic;
use crate::jobs::JobHub;
use crate::pipeline::RunOptions;
use crate::select_preview;
use crate::select_run;
use crate::select_run::{FolderOpener, PipelineRunner, Services};
use crate::text::{Lang, TEXTS, v};
use crate::tiles::{TileError, TileProxy};
use crate::update::session::{Refusal, UpdateSession};
use axum::Json;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Path as UrlPath, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use freemapper::area::MapArea;
use freemapper::build::content::{ContentSettings, Group, Place, Profile};
use freemapper::fetch::{Cache, HttpFetcher};
use freemapper::layers::{AreaPreview, add_photo_model, preview_area};
use freemapper::paper::{Orientation, PaperFormat, size_mm};
use freemapper::places::{find_places, lookup_url, place_area};
use freemapper::project::{
    MapKind, PaperFrame, PhotoVegetation, ProjectFile, Sport, SportScale, check_contour_interval,
    check_face_slope, check_paper_frames, check_steep_slope, init_project_for_sport, map_path,
    set_contour_interval, set_face_slope, set_map_area_with_content, set_open_sources_only,
    set_paper_frames, set_photo_vegetation, set_steep_slope,
};
pub use freemapper_web::open_browser;
use freemapper_web::{LocalServer, ServeOptions, embedded};
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Notify;

#[derive(RustEmbed)]
#[folder = "web/"]
pub(crate) struct Assets;

/// The content security policy of the page. Hosts can only be reached from this machine; the
/// page tells the user so. Images may come from the page itself and from the aerial photo
/// services the adapters name ([`preview_hosts`]), nothing else.
fn content_security_policy() -> &'static str {
    static POLICY: OnceLock<String> = OnceLock::new();
    POLICY.get_or_init(|| {
        format!(
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
             connect-src 'self'; img-src 'self' data: {}; frame-ancestors 'none'",
            preview_hosts().join(" ")
        )
    })
}

/// The origin (`https://host`) the page may load an aerial photo from, for a WMS at `wms`. Only
/// an `https` address with a plain host name has one: no port, no user, no other scheme, letters
/// of ASCII only. The origin goes into the content security policy as it is, so nothing that
/// could carry a second directive gets through.
pub(crate) fn preview_origin(wms: &str) -> Option<String> {
    let rest = wms.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let plain = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-']);
    plain.then(|| format!("https://{host}"))
}

/// The origins of the aerial photo services of the adapters, each once, in the order of the
/// registry.
fn preview_hosts() -> Vec<String> {
    let mut hosts: Vec<String> = Vec::new();
    for adapter in freemapper::adapters::registry().adapters() {
        let origin = adapter
            .info()
            .preview
            .as_ref()
            .and_then(|preview| preview_origin(&preview.wms));
        if let Some(origin) = origin
            && !hosts.contains(&origin)
        {
            hosts.push(origin);
        }
    }
    hosts
}

/// The regions freemapper supports, for the page: `[{ id, names: { en, de }, preview }]` in the
/// order of the registry. `preview` is the aerial photo of the region for the map (`wms`,
/// `layer`, `format`, `params`, `attribution`, `agency`), or null: also for a service the
/// content security policy does not let the page load ([`preview_origin`]), which would show a
/// white map without a word.
async fn adapters() -> Response {
    let list: Vec<Value> = freemapper::adapters::registry()
        .adapters()
        .map(|adapter| {
            let info = adapter.info();
            let preview = info
                .preview
                .as_ref()
                .filter(|preview| preview_origin(&preview.wms).is_some());
            json!({
                "id": info.id.as_str(),
                "names": crate::adapters::names_json(&info.names),
                "preview": preview.map(|preview| json!({
                    "wms": preview.wms,
                    "layer": preview.layer,
                    "format": preview.format,
                    "params": preview
                        .params
                        .iter()
                        .map(|(name, value)| (name.clone(), Value::from(value.as_str())))
                        .collect::<serde_json::Map<String, Value>>(),
                    "attribution": preview.attribution,
                    "agency": preview.agency,
                })),
            })
        })
        .collect();
    Json(list).into_response()
}

/// The outlines of what freemapper covers (ADR 0243), as `[longitude, latitude]` rings that follow
/// the even-odd rule: `{ covered, limited: [{ id, names, limit, rings }] }`.
async fn coverage() -> Response {
    // The first call unites the boundaries of every region: not on a request thread.
    let Ok(outlines) = tokio::task::spawn_blocking(freemapper::coverage::coverage).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let limited: Vec<Value> = outlines
        .limited
        .iter()
        .map(|region| {
            json!({
                "id": region.id,
                "names": crate::adapters::names_json(&region.names),
                "limit": region.limit.id(),
                "rings": region.rings,
            })
        })
        .collect();
    Json(json!({ "covered": outlines.covered, "limited": limited })).into_response()
}

/// Settings for a project the page creates (an existing project keeps its own).
#[derive(Debug, Clone)]
pub struct Defaults {
    pub kind: MapKind,
    pub sport: Sport,
    pub scale: Option<u32>,
    pub title: Option<String>,
    /// The page was opened by an AI agent: after "done" the user goes back to the agent.
    pub from_agent: bool,
    /// What the options of the run panel start with (the flags of `select`, ADR 0090). The
    /// browser stores nothing: its address changes with every start. `force` is always false.
    pub run: RunOptions,
}

pub(crate) struct AppState {
    pub(crate) dir: PathBuf,
    defaults: Defaults,
    pub(crate) cache: Cache,
    /// Saving is refused while a pipeline runs for the folder, because the pipeline would write
    /// its own copy of the project file back.
    pub(crate) hub: Arc<JobHub>,
    /// Saves one after the other.
    saving: tokio::sync::Mutex<()>,
    /// The OpenStreetMap base layer, fetched here with an identifying `User-Agent`.
    tiles: TileProxy,
    /// What a run does and how the folder is opened; replaced in tests.
    pub(crate) runner: Arc<dyn PipelineRunner>,
    pub(crate) opener: Arc<dyn FolderOpener>,
    /// The way to Gratic (ADR 0301).
    pub(crate) gratic: Arc<Gratic>,
    /// When the last status request was served, and the shortest gap between two.
    pub(crate) last_status: std::sync::Mutex<Option<std::time::Instant>>,
    pub(crate) status_gap: std::time::Duration,
    /// The cached build of the project and the newest live map image.
    pub(crate) map_images: crate::select_preview::MapImages,
    /// The update dialog (ADR 0239).
    update: Option<Arc<UpdateSession>>,
}

/// Largest request body of the page: a polygon of 5000 vertices is about 150 KB, and the shared
/// crate's default of 1 MiB leaves room for the places and options to come.
const MAX_BODY: usize = 1 << 20;

/// A running area selection page.
pub struct Selector {
    pub url: String,
    server: LocalServer,
    /// Set when the user presses "done".
    stopped: Arc<AtomicBool>,
}

impl Selector {
    /// Starts the page for `dir` on 127.0.0.1 (`port` 0 picks a free one).
    pub async fn start(
        dir: PathBuf,
        defaults: Defaults,
        cache: Cache,
        port: u16,
        hub: Option<Arc<JobHub>>,
    ) -> anyhow::Result<Self> {
        Self::start_with(dir, defaults, cache, port, hub, Services::real()).await
    }

    /// Like [`Selector::start`] with the parts that touch the network, the pipeline and the
    /// operating system given (tests pass stand-ins).
    pub(crate) async fn start_with(
        dir: PathBuf,
        defaults: Defaults,
        cache: Cache,
        port: u16,
        hub: Option<Arc<JobHub>>,
        services: Services,
    ) -> anyhow::Result<Self> {
        let state = Arc::new(AppState {
            dir,
            defaults,
            cache,
            hub: hub.unwrap_or_default(),
            saving: tokio::sync::Mutex::new(()),
            tiles: services.tiles,
            runner: services.runner,
            opener: services.opener,
            gratic: services.gratic,
            last_status: std::sync::Mutex::new(None),
            status_gap: services.status_gap,
            map_images: Default::default(),
            update: services.update,
        });
        let options = ServeOptions {
            port,
            strict_post: true,
            max_body: MAX_BODY,
            ..ServeOptions::new(content_security_policy())
        };
        let stopped = Arc::new(AtomicBool::new(false));
        let route_stopped = Arc::clone(&stopped);
        let server = freemapper_web::serve(
            |prefix, done| router(prefix, state, done, route_stopped),
            options,
        )
        .await
        .map_err(|e| match e {
            // A port the person named: say that the program finds one itself.
            freemapper_web::WebError::Bind {
                address,
                port,
                source,
            } if port != 0 => {
                anyhow::anyhow!(crate::text::text(
                    "cli-select-port-busy",
                    &[
                        ("address", v(address)),
                        ("port", v(port)),
                        ("error", v(source)),
                    ],
                ))
            }
            e => anyhow::anyhow!("{e}"),
        })?;
        Ok(Self {
            url: server.url.clone(),
            server,
            stopped,
        })
    }

    /// Whether the page still serves (the user has not pressed "done").
    pub fn is_running(&self) -> bool {
        !self.stopped.load(Ordering::SeqCst)
    }

    /// Waits until the user presses "done" on the page.
    pub async fn finished(self) -> anyhow::Result<()> {
        self.server.finished().await?;
        Ok(())
    }
}

/// The routes of the page below `prefix` (`/{token}`); the shared crate adds the guards.
/// "Done" notifies `done`, which stops the server.
fn router(
    prefix: &str,
    state: Arc<AppState>,
    done: Arc<Notify>,
    stopped: Arc<AtomicBool>,
) -> Router {
    Router::new()
        .route(&format!("{prefix}/"), get(index))
        .route(&format!("{prefix}/assets/{{*path}}"), get(asset))
        .route(
            &format!("{prefix}/tiles/osm/{{z}}/{{x}}/{{y}}"),
            get(osm_tile),
        )
        .route(&format!("{prefix}/api/texts"), get(texts))
        .route(&format!("{prefix}/api/adapters"), get(adapters))
        .route(&format!("{prefix}/api/coverage"), get(coverage))
        .route(&format!("{prefix}/api/project"), get(project))
        .route(&format!("{prefix}/api/update"), get(update_notice))
        .route(
            &format!("{prefix}/api/update/later"),
            post(update_later).layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(
            &format!("{prefix}/api/update/install"),
            post({
                let (done, stopped) = (Arc::clone(&done), Arc::clone(&stopped));
                move |state, headers| update_install(state, headers, done, stopped)
            })
            .layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(&format!("{prefix}/api/preview"), post(preview))
        .route(
            &format!("{prefix}/api/map-image"),
            get(select_preview::stored)
                .post(select_preview::live)
                .layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(
            &format!("{prefix}/api/map-image/state"),
            get(select_preview::stored_state),
        )
        .route(
            &format!("{prefix}/api/map-image/live/{{id}}"),
            get(select_preview::live_image),
        )
        .route(&format!("{prefix}/api/places"), get(places))
        .route(&format!("{prefix}/api/place"), get(place))
        .route(&format!("{prefix}/api/save"), post(save))
        .route(
            &format!("{prefix}/api/run"),
            post(select_run::run).layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(&format!("{prefix}/api/status"), get(select_run::status))
        .route(
            &format!("{prefix}/api/cancel"),
            post(select_run::cancel).layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(
            &format!("{prefix}/api/open-folder"),
            post(select_run::open_folder).layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(
            &format!("{prefix}/api/gratic"),
            get(select_run::gratic_status)
                .post(select_run::gratic_start)
                .layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(
            &format!("{prefix}/api/gratic/cancel"),
            post(select_run::gratic_cancel)
                .layer(DefaultBodyLimit::max(select_run::MAX_BODY_SMALL)),
        )
        .route(
            &format!("{prefix}/api/done"),
            post(
                move |State(state): State<Arc<AppState>>, headers: HeaderMap| async move {
                    // Closing now would still start the program again after the install.
                    if state.update.as_ref().is_some_and(|u| u.installing()) {
                        let busy = TEXTS.text(&page_lang(&headers), "cli-update-ui-busy", &[]);
                        return (StatusCode::CONFLICT, Json(json!({ "error": busy })))
                            .into_response();
                    }
                    // The file would not arrive.
                    if state.gratic.sending() {
                        let busy = TEXTS.text(&page_lang(&headers), "cli-gratic-closing", &[]);
                        return (StatusCode::CONFLICT, Json(json!({ "error": busy })))
                            .into_response();
                    }
                    // Without the page nobody could watch or cancel the run.
                    if let Some(job) = state
                        .hub
                        .current_for(&state.dir)
                        .filter(|_| state.hub.running_for(&state.dir))
                    {
                        let running = TEXTS.text(
                            &page_lang(&headers),
                            "cli-run-already-running",
                            &[("job", crate::text::v(job.job_id))],
                        );
                        return (StatusCode::CONFLICT, Json(json!({ "error": running })))
                            .into_response();
                    }
                    stopped.store(true, Ordering::SeqCst);
                    done.notify_one();
                    Json(json!({ "done": true })).into_response()
                },
            ),
        )
        .with_state(state)
}

/// A JSON error the page shows to the user.
fn bad_request(message: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": message.into() })),
    )
        .into_response()
}

/// The answer to a request whose task stopped unexpectedly, in the page's language.
fn internal_error(lang: &Lang, error: impl ToString) -> Response {
    bad_request(TEXTS.text(lang, "cli-internal-error", &[("message", v(error))]))
}

/// One tile of the OpenStreetMap base layer. The address is checked before anything is fetched.
async fn osm_tile(
    State(state): State<Arc<AppState>>,
    UrlPath((z, x, y)): UrlPath<(String, String, String)>,
) -> Response {
    match state.tiles.get(&z, &x, &y).await {
        Ok(tile) => {
            let max_age = tile.remaining.as_secs();
            let mut response =
                ([(header::CONTENT_TYPE, tile.content_type)], tile.bytes).into_response();
            if let Ok(value) = HeaderValue::from_str(&format!("private, max-age={max_age}")) {
                response.headers_mut().insert(header::CACHE_CONTROL, value);
            }
            response
        }
        Err(TileError::BadRequest(message)) => bad_request(message),
        Err(TileError::Upstream(message)) => {
            (StatusCode::BAD_GATEWAY, Json(json!({ "error": message }))).into_response()
        }
    }
}

async fn index() -> Response {
    embedded::<Assets>("index.html")
}

async fn asset(UrlPath(path): UrlPath<String>) -> Response {
    embedded::<Assets>(&path)
}

/// The page's language from the request's `Accept-Language`, unless `--lang` or the environment
/// named one (ADR 0092, core ADR 0030).
pub(crate) fn page_lang(headers: &HeaderMap) -> Lang {
    let accept = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok());
    crate::text::page_lang(accept)
}

/// Every word of the page: `{ "lang": "de" | "en", "texts": { id: text } }` (core ADR 0030).
async fn texts(headers: HeaderMap) -> Response {
    let lang = page_lang(&headers);
    Json(json!({ "lang": lang.code(), "texts": crate::text::page_texts(&lang) })).into_response()
}

fn kind_name(kind: MapKind) -> &'static str {
    kind.name()
}

fn parse_kind(kind: &str, lang: &Lang) -> Result<MapKind, String> {
    MapKind::from_name(kind)
        .ok_or_else(|| TEXTS.text(lang, "cli-save-unknown-kind", &[("kind", v(kind))]))
}

/// The saved project, if there is one; an error in `lang` when its file cannot be read.
pub(crate) fn saved_project(state: &AppState, lang: &Lang) -> Result<Option<ProjectFile>, String> {
    if !state.dir.join("freemapper.toml").exists() {
        return Ok(None);
    }
    ProjectFile::load(&state.dir)
        .map(Some)
        .map_err(|e| message(&e, lang))
}

/// The options of the run panel as the page starts them.
fn run_defaults_json(options: &RunOptions) -> Value {
    json!({
        "force": options.force,
        "offline": options.offline,
        "ocad": options.ocad,
        "pdf": options.pdf,
        "pdf_candidates": options.pdf_candidates,
        "training": options.training,
        "pdf_scale_bar": options.pdf_scale_bar,
        "pdf_sources": crate::pipeline::pdf_sources_name(options.pdf_sources),
        "permits": options.permits,
    })
}

/// The stored content settings (ADR 0100) as the page reads them, or null while the file has none.
fn content_json(content: Option<&ContentSettings>) -> Value {
    content.map_or(Value::Null, |c| {
        serde_json::to_value(c).unwrap_or(Value::Null)
    })
}

/// The profiles, groups and places the content section lists, by their names in `freemapper.toml`
/// and in the library's order. The page names them with its own texts (ADR 0101).
fn content_options_json() -> Value {
    json!({
        "profiles": Profile::ALL.map(Profile::name),
        "groups": Group::ALL.map(Group::name),
        "places": Place::ALL.map(Place::name),
    })
}

/// The `content` of a request: none when the page sends none (the stored settings stay or are
/// used), the sentence `refusal` in `lang` when it is not a valid choice.
pub(crate) fn content_of(
    body: &Value,
    lang: &Lang,
    refusal: &str,
) -> Result<Option<ContentSettings>, String> {
    match body.get("content") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|_| TEXTS.text(lang, refusal, &[])),
    }
}

/// The paper formats the page offers, smallest first, with their portrait sizes. They come from
/// the library, so that the frames on the page and in the export cannot differ.
fn paper_formats_json() -> Value {
    PaperFormat::ALL
        .into_iter()
        .map(|format| {
            let (width_mm, height_mm) = size_mm(format, Orientation::Portrait);
            json!({ "name": format.name(), "width_mm": width_mm, "height_mm": height_mm })
        })
        .collect()
}

/// The `paper_frames` of a save: none when the page sends none (the stored frames stay), the
/// list otherwise (`[]` removes them all). A list with an entry that is not a frame object of a
/// known format and orientation and a centre in EPSG:4326 is refused with a sentence in `lang`.
fn paper_frames_of(body: &Value, lang: &Lang) -> Result<Option<Vec<PaperFrame>>, String> {
    let value = match body.get("paper_frames") {
        None | Some(Value::Null) => return Ok(None),
        Some(value) => value,
    };
    let refusal = || TEXTS.text(lang, "cli-save-bad-paper-frames", &[]);
    // Serde also reads a struct from an array of its fields; the page sends objects only.
    let objects = value
        .as_array()
        .is_some_and(|entries| entries.iter().all(Value::is_object));
    if !objects {
        return Err(refusal());
    }
    let frames: Vec<PaperFrame> = serde_json::from_value(value.clone()).map_err(|_| refusal())?;
    check_paper_frames(&frames).map_err(|_| refusal())?;
    Ok(Some(frames))
}

/// The revision of `freemapper.toml` in `dir` (core ADR 0030), or `None` while there is none.
fn project_revision(dir: &Path) -> Option<String> {
    std::fs::read(dir.join("freemapper.toml"))
        .ok()
        .map(|bytes| freemapper_web::revision(&bytes))
}

/// The version of this program, as `freemapper --version` prints it (issue 285): the page and the
/// window show it, so that a report can say which version it ran with.
pub(crate) fn program_version() -> String {
    format!("freemapper {}", env!("CARGO_PKG_VERSION"))
}

/// An error text with the program version after it, for the places that show an error.
#[cfg(any(feature = "gui", test))]
pub(crate) fn with_version(error: &str) -> String {
    format!("{error} ({})", program_version())
}

async fn project(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    // Read before the project: should the file change in between, the page holds the older
    // revision, and its next save is refused instead of overwriting.
    let revision = project_revision(&state.dir);
    let saved = match saved_project(&state, &page_lang(&headers)) {
        Ok(saved) => saved,
        Err(e) => return bad_request(e),
    };
    let mut answer = match saved {
        Some(project) => json!({
            "exists": true,
            "dir": state.dir.to_string_lossy(),
            "kind": kind_name(project.map_kind),
            "sport": project.sport.name(),
            "scale": project.scale_denominator,
            "title": project.title,
            "buffer_m": project.buffer_m,
            "area": project.map_area,
            "source_id": project.map_area_source_id,
            "has_map": map_path(&state.dir).exists(),
            "max_side_m": freemapper::derive::max_area_side_m(),
            "from_agent": state.defaults.from_agent,
            "content": content_json(project.content.as_ref()),
            "contour_interval_m": project.contour_interval_m,
            "steep_slope_deg": project.steep_slope_deg,
            "face_slope_deg": project.face_slope_deg,
            "paper_frames": project.paper_frames,
            "open_sources_only": project.open_sources_only,
            "photo_vegetation": project.photo_vegetation,
        }),
        None => json!({
            "exists": false,
            "dir": state.dir.to_string_lossy(),
            "kind": kind_name(state.defaults.kind),
            "sport": state.defaults.sport.name(),
            "scale": state.defaults.scale.unwrap_or_else(|| state.defaults.sport.default_scale(state.defaults.kind)),
            "title": state.defaults.title,
            "buffer_m": state.defaults.kind.default_buffer_m(),
            "area": null,
            "source_id": null,
            "has_map": false,
            "max_side_m": freemapper::derive::max_area_side_m(),
            "from_agent": state.defaults.from_agent,
            "content": null,
            "contour_interval_m": null,
            "steep_slope_deg": null,
            "face_slope_deg": null,
            "paper_frames": [],
            "open_sources_only": false,
            "photo_vegetation": PhotoVegetation::Off,
        }),
    };
    answer["version"] = json!(program_version());
    answer["paper_formats"] = paper_formats_json();
    answer["content_options"] = content_options_json();
    answer["run_defaults"] = run_defaults_json(&state.defaults.run);
    answer["allowed_scales"] = MapKind::ALL
        .into_iter()
        .map(|kind| (kind.name().to_string(), json!(kind.allowed_scales())))
        .collect::<serde_json::Map<_, _>>()
        .into();
    // The range a kind may be drawn at, ends included; any scale in it outside `allowed_scales`
    // is unusual where the kind supports custom scales. The page asks for a confirmation (`accept_unusual_scale` in the save body).
    answer["scale_ranges"] = MapKind::ALL
        .into_iter()
        .map(|kind| {
            let range = kind.scale_range();
            (kind.name().to_string(), json!([range.start(), range.end()]))
        })
        .collect::<serde_json::Map<_, _>>()
        .into();
    answer["custom_scale_kinds"] = json!(
        MapKind::ALL
            .into_iter()
            .filter(|kind| kind.accepts_unusual_scales())
            .map(MapKind::name)
            .collect::<Vec<_>>()
    );
    answer["default_scales"] = Sport::ALL
        .into_iter()
        .map(|sport| {
            let scales = MapKind::ALL
                .into_iter()
                .map(|kind| (kind.name().to_string(), json!(sport.default_scale(kind))))
                .collect::<serde_json::Map<_, _>>();
            (sport.name().to_string(), Value::Object(scales))
        })
        .collect::<serde_json::Map<_, _>>()
        .into();
    answer["running"] = crate::select_run::running_json(&state);
    answer["revision"] = revision.map_or(Value::Null, Value::from);
    Json(answer).into_response()
}

/// The update notice of the page (spec 3.7): the newer version that the record of the daily check
/// holds, or null. Reads the record only and sends no request. A page of `freemapper select`
/// adds whether the check of this start still goes on, and what the update dialog shows.
async fn update_notice(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    use crate::update::background::{CheckContext, recorded_update};
    let ctx = CheckContext::of_command(Some(state.cache.root().to_path_buf()), false);
    // The record is a file in the cache; only a link to the release page reaches the page.
    let available = recorded_update(&ctx).map(|(version, notes)| {
        let notes = notes.starts_with("https://github.com/").then_some(notes);
        json!({ "version": version.to_string(), "notes": notes })
    });
    let mut answer = json!({ "available": available });
    if let Some(session) = &state.update {
        let lang = page_lang(&headers);
        answer["checking"] = json!(session.checking());
        answer["dialog"] = match session.offer().filter(|_| session.asks()) {
            None => Value::Null,
            Some(offer) => json!({
                "version": offer.version,
                "current": env!("CARGO_PKG_VERSION"),
                "notes": offer.notes,
                "blocked": offer.blocked.map(|why| why.text(&lang)),
                "running": state
                    .hub
                    .running_for(&state.dir)
                    .then(|| TEXTS.text(&lang, "cli-update-ui-run-going", &[])),
                "installing": session.installing(),
                "error": session.error(),
            }),
        };
    }
    Json(answer).into_response()
}

/// `POST api/update/later`: no dialog until the next start.
async fn update_later(State(state): State<Arc<AppState>>) -> Response {
    if let Some(session) = &state.update {
        session.later();
    }
    Json(json!({})).into_response()
}

/// `POST api/update/install`: installs the signed release, then stops the page, so that the
/// program starts again.
async fn update_install(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    done: Arc<Notify>,
    stopped: Arc<AtomicBool>,
) -> Response {
    let lang = page_lang(&headers);
    let refused = |id: &str| {
        let error = TEXTS.text(&lang, id, &[]);
        (StatusCode::CONFLICT, Json(json!({ "error": error }))).into_response()
    };
    let Some(session) = state.update.clone() else {
        return refused("cli-update-ui-none");
    };
    match session.begin(&state.hub) {
        Ok(()) => {}
        Err(Refusal::RunGoing) => return refused("cli-update-ui-run-going"),
        Err(Refusal::Installing) => return refused("cli-update-ui-busy"),
        Err(Refusal::NotOffered) => return refused("cli-update-ui-none"),
    }
    let hub = Arc::clone(&state.hub);
    // All of it on the blocking thread: a browser that goes away does not stop it half way.
    let installed = tokio::task::spawn_blocking(move || {
        let installed = session.perform(&hub);
        if installed.is_ok() {
            stopped.store(true, Ordering::SeqCst);
            done.notify_one();
        }
        installed
    })
    .await;
    match installed {
        Ok(Ok(())) => Json(json!({ "restarting": true })).into_response(),
        Ok(Err(error)) => {
            (StatusCode::BAD_GATEWAY, Json(json!({ "error": error }))).into_response()
        }
        Err(e) => internal_error(&lang, e),
    }
}

/// The map area in a request body: `area` (GeoJSON) and optionally `source_id` (`way/…`). The
/// error is in `lang`.
fn area_of(body: &Value, lang: &Lang) -> Result<MapArea, String> {
    let mut area =
        MapArea::from_geojson(&body["area"].to_string()).map_err(|e| message(&e, lang))?;
    area.validate().map_err(|e| message(&e, lang))?;
    if let Some(source_id) = body["source_id"].as_str() {
        lookup_url(source_id).map_err(|e| message(&e, lang))?;
        area.source_id = Some(source_id.to_string());
    }
    Ok(area)
}

fn preview_json(preview: &AreaPreview, cache: &Cache, dir: &Path, lang: &Lang) -> Value {
    let tiles: Vec<Value> = preview
        .tiles
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "corners": t.corners.iter().map(|c| [c.lat, c.lon]).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "tiles": tiles,
        "width_m": preview.width_m,
        "height_m": preview.height_m,
        "too_large": preview.too_large,
        "outside_coverage": preview.outside_coverage,
        "max_side_m": freemapper::derive::max_area_side_m(),
        "estimate": estimate_json(&preview.estimate, cache, dir, lang),
    })
}

/// The `photo_vegetation` of a request of the page; none when it names none.
fn photo_of(body: &Value, lang: &Lang) -> Result<Option<PhotoVegetation>, String> {
    let Some(value) = body.get("photo_vegetation") else {
        return Ok(None);
    };
    PhotoVegetation::deserialize(value).map(Some).map_err(|_| {
        TEXTS.text(
            lang,
            "cli-save-bad-photo-vegetation",
            &[("value", v(value))],
        )
    })
}

async fn preview(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let today = chrono::Local::now().date_naive();
    let lang = page_lang(&headers);
    let task_lang = lang.clone();
    // Validating a large outline takes a while: off the async workers.
    let answer = tokio::task::spawn_blocking(move || -> Result<Value, String> {
        let lang = task_lang;
        let area = area_of(&body, &lang)?;
        // An existing project keeps its buffer; a new one gets the buffer of the kind chosen
        // on the page.
        let saved = saved_project(&state, &lang)?;
        // The box of the page, saved or not; a request without it takes the saved setting.
        let open_sources = body["open_sources_only"]
            .as_bool()
            .unwrap_or_else(|| saved.as_ref().is_some_and(|p| p.open_sources_only));
        let photo = photo_of(&body, &lang)?
            .or_else(|| saved.as_ref().map(|p| p.photo_vegetation))
            .unwrap_or_default();
        let (kind, buffer_m) = match saved {
            Some(project) => (project.map_kind, project.buffer_m),
            None => {
                let kind = match body["kind"].as_str() {
                    Some(kind) => parse_kind(kind, &lang)?,
                    None => state.defaults.kind,
                };
                (kind, kind.default_buffer_m())
            }
        };
        let mut preview = preview_area(&area, buffer_m, &state.cache, today, open_sources);
        // The model is read on sprint maps only; an area that cannot be used downloads nothing.
        if photo != PhotoVegetation::Off
            && photo.check(kind).is_ok()
            && !preview.too_large
            && !preview.outside_coverage
        {
            add_photo_model(&mut preview.estimate, &state.cache);
        }
        Ok(preview_json(&preview, &state.cache, &state.dir, &lang))
    })
    .await;
    match answer {
        Ok(Ok(answer)) => Json(answer).into_response(),
        Ok(Err(e)) => bad_request(e),
        Err(e) => internal_error(&lang, e),
    }
}

#[derive(Deserialize)]
struct PlacesQuery {
    q: String,
}

async fn places(headers: HeaderMap, Query(query): Query<PlacesQuery>) -> Response {
    let lang = page_lang(&headers);
    crate::nominatim::wait_turn().await;
    let found =
        tokio::task::spawn_blocking(move || find_places(&HttpFetcher::new(), &query.q)).await;
    match found {
        Ok(Ok(places)) => Json(
            places
                .iter()
                .map(|p| {
                    json!({
                        "osm_id": p.osm_id,
                        "name": p.name,
                        "display_name": p.display_name,
                        "category": p.category,
                        "kind": p.kind,
                        "has_area": p.has_area,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Ok(Err(e)) => bad_request(message(&e, &lang)),
        Err(e) => internal_error(&lang, e),
    }
}

#[derive(Deserialize)]
struct PlaceQuery {
    osm_id: String,
}

async fn place(headers: HeaderMap, Query(query): Query<PlaceQuery>) -> Response {
    let lang = page_lang(&headers);
    crate::nominatim::wait_turn().await;
    let osm_id = query.osm_id.clone();
    let found =
        tokio::task::spawn_blocking(move || place_area(&HttpFetcher::new(), &query.osm_id, None))
            .await;
    match found {
        Ok(Ok(area)) => {
            Json(json!({ "area": area.to_geojson_value(), "source_id": osm_id })).into_response()
        }
        Ok(Err(e)) => bad_request(message(&e, &lang)),
        Err(e) => internal_error(&lang, e),
    }
}

async fn save(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    // The revision of freemapper.toml as the page read it (core ADR 0030); none before the file
    // exists.
    let seen = headers
        .get(freemapper_web::REVISION_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let lang = page_lang(&headers);
    if state.hub.running_for(&state.dir) {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": TEXTS.text(&lang, "cli-save-running", &[]) })),
        )
            .into_response();
    }
    let _saving = state.saving.lock().await;
    let task_state = Arc::clone(&state);
    let task_lang = lang.clone();
    let saved = tokio::task::spawn_blocking(move || -> Result<Value, SaveError> {
        let (state, lang) = (task_state, task_lang);
        // A folder that exists may be in use by a terminal or the MCP server; a new one cannot be.
        let _lock = if state.dir.is_dir() {
            Some(
                crate::lock::acquire(&state.dir, crate::lock::Who::Page)
                    .map_err(|e| SaveError::Locked(message(&e, &lang)))?,
            )
        } else {
            None
        };
        let dir = &state.dir;
        // Another window or program wrote the file since the page read it: write nothing. The
        // check comes under the folder lock, so no run of this program writes in between.
        if let Some(current) = project_revision(dir)
            && seen.as_deref() != Some(current.as_str())
        {
            return Err(SaveError::Stale(current));
        }
        let frames = paper_frames_of(&body, &lang).map_err(SaveError::Refused)?;
        let created = !dir.join("freemapper.toml").exists();
        // Frames without an area: only the frames change; area, kind, scale, title, content
        // and the terrain settings stay as they are. They need a project to belong to.
        let has_area = !matches!(body.get("area"), None | Some(Value::Null));
        if !has_area && let Some(frames) = &frames {
            if created {
                return Err(SaveError::Refused(TEXTS.text(
                    &lang,
                    "cli-save-paper-frames-no-project",
                    &[],
                )));
            }
            set_paper_frames(dir, frames).map_err(|e| message(&e, &lang))?;
            return Ok(saved_json(dir, false, false, false, true));
        }
        let content =
            content_of(&body, &lang, "cli-save-bad-content").map_err(SaveError::Refused)?;
        // `contour_interval_m`: absent keeps the setting, null goes back to the automatic choice.
        let contour = match body.get("contour_interval_m") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(value) => {
                let interval = value.as_f64().unwrap_or(f64::NAN);
                check_contour_interval(interval).map_err(|e| message(&e, &lang))?;
                Some(Some(interval))
            }
        };
        // `steep_slope_deg`: the same, absent keeps it, null goes back to the default.
        let steep = match body.get("steep_slope_deg") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(value) => {
                let slope = value.as_f64().unwrap_or(f64::NAN);
                check_steep_slope(slope).map_err(|e| message(&e, &lang))?;
                Some(Some(slope))
            }
        };
        // `face_slope_deg`: the same.
        let face = match body.get("face_slope_deg") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(value) => {
                let slope = value.as_f64().unwrap_or(f64::NAN);
                check_face_slope(slope).map_err(|e| message(&e, &lang))?;
                Some(Some(slope))
            }
        };
        // `open_sources_only`: absent keeps the setting.
        let open_sources = body.get("open_sources_only").and_then(Value::as_bool);
        // `photo_vegetation`: absent keeps the setting. A kind it is not made for is refused
        // before anything is written.
        let photo = photo_of(&body, &lang).map_err(SaveError::Refused)?;
        if let Some(value) = photo {
            let kind = match saved_project(&state, &lang)? {
                Some(project) => project.map_kind,
                None => match body["kind"].as_str() {
                    Some(kind) => parse_kind(kind, &lang)?,
                    None => state.defaults.kind,
                },
            };
            value.check(kind).map_err(|e| message(&e, &lang))?;
        }
        let area = area_of(&body, &lang)?;
        let mut zone_changed = false;
        let mut provider_changed = false;
        if created {
            let kind = match body["kind"].as_str() {
                Some(kind) => parse_kind(kind, &lang)?,
                None => state.defaults.kind,
            };
            let sport = match &body["sport"] {
                Value::Null => state.defaults.sport,
                value => value.as_str().and_then(Sport::from_name).ok_or_else(|| {
                    TEXTS.text(&lang, "error-project-unknown-sport", &[("sport", v(value))])
                })?,
            };
            // A scale that is there must be a whole number above 0; anything else is refused instead of
            // falling back to the default scale.
            let scale = match &body["scale"] {
                Value::Null => None,
                given => {
                    let s = given.as_u64().filter(|&s| s > 0).ok_or_else(|| {
                        let shown = given
                            .as_str()
                            .map_or_else(|| given.to_string(), str::to_string);
                        TEXTS.text(&lang, "error-project-invalid-scale", &[("scale", v(shown))])
                    })?;
                    Some(u32::try_from(s).map_err(|_| {
                        TEXTS.text(&lang, "cli-save-scale-too-large", &[("scale", v(s))])
                    })?)
                }
            }
            .or(state
                .defaults
                .scale
                .filter(|_| kind == state.defaults.kind && sport == state.defaults.sport));
            let title = body["title"]
                .as_str()
                .map(str::to_string)
                .or(state.defaults.title.clone());
            let today = chrono::Local::now().date_naive();
            // The page asks for the confirmation of an unusual scale and sends it in the body.
            let accept_unusual_scale = body["accept_unusual_scale"].as_bool().unwrap_or(false);
            init_project_for_sport(
                dir,
                &area,
                kind,
                sport,
                scale,
                accept_unusual_scale,
                today,
                title,
                content,
            )
            .map_err(|e| message(&e, &lang))?;
            crate::text::keep_map_language(dir);
        } else {
            let saved =
                set_map_area_with_content(dir, &area, content).map_err(|e| message(&e, &lang))?;
            zone_changed = saved.zone_changed;
            provider_changed = saved.provider_changed;
        }
        if let Some(interval) = contour {
            set_contour_interval(dir, interval).map_err(|e| message(&e, &lang))?;
        }
        if let Some(slope) = steep {
            set_steep_slope(dir, slope).map_err(|e| message(&e, &lang))?;
        }
        if let Some(slope) = face {
            set_face_slope(dir, slope).map_err(|e| message(&e, &lang))?;
        }
        if let Some(only) = open_sources {
            set_open_sources_only(dir, only).map_err(|e| message(&e, &lang))?;
        }
        if let Some(value) = photo {
            set_photo_vegetation(dir, value).map_err(|e| message(&e, &lang))?;
        }
        if let Some(frames) = &frames {
            set_paper_frames(dir, frames).map_err(|e| message(&e, &lang))?;
        }
        Ok(saved_json(
            dir,
            created,
            zone_changed,
            provider_changed,
            frames.is_some(),
        ))
    })
    .await;
    match saved {
        Ok(Ok(answer)) => Json(answer).into_response(),
        Ok(Err(SaveError::Locked(e))) => {
            (StatusCode::CONFLICT, Json(json!({ "error": e }))).into_response()
        }
        Ok(Err(SaveError::Stale(current))) => {
            freemapper_web::stale(&current, &TEXTS.text(&lang, "page-save-stale", &[]))
        }
        Ok(Err(SaveError::Refused(e))) => freemapper_web::refused(&e),
        Ok(Err(SaveError::Other(e))) => bad_request(e),
        Err(e) => internal_error(&lang, e),
    }
}

/// The answer to a save that went through.
fn saved_json(
    dir: &Path,
    created: bool,
    zone_changed: bool,
    provider_changed: bool,
    paper_frames_saved: bool,
) -> Value {
    json!({
        "saved": true,
        "created": created,
        // The new area lies in another UTM zone: what was fetched for the old one is dropped.
        "zone_changed": zone_changed,
        // Another provider serves the new area: its data is fetched again as well.
        "provider_changed": provider_changed,
        // The frames were written to freemapper.toml. The next export writes them as the
        // template templates/paper-frame.omap; a newly written map lists it, a kept map is
        // not changed.
        "paper_frames_saved": paper_frames_saved,
        "dir": dir.to_string_lossy(),
        "has_map": map_path(dir).exists(),
        // The page compares it with the revision it reads next: another one means that
        // another window or program wrote the file in between.
        "revision": project_revision(dir),
    })
}

/// Why a save did not happen.
enum SaveError {
    /// Another freemapper run holds the folder.
    Locked(String),
    /// The file changed since the page read it; its revision now.
    Stale(String),
    /// The content settings are not a valid choice (422).
    Refused(String),
    Other(String),
}

impl From<String> for SaveError {
    fn from(message: String) -> Self {
        SaveError::Other(message)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freemapper::project::init_project;

    #[tokio::test(flavor = "multi_thread")]
    async fn save_is_refused_while_a_pipeline_runs() {
        let dir = tempfile::tempdir().unwrap();
        let hub = Arc::new(JobHub::default());
        hub.register(&dir.path().join("p")).unwrap();
        let defaults = Defaults {
            kind: MapKind::Schoolyard,
            sport: Sport::Foot,
            scale: None,
            title: None,
            from_agent: true,
            run: RunOptions::default(),
        };
        let cache = Cache::new(dir.path().join("cache"));
        let selector = Selector::start(dir.path().join("p"), defaults, cache, 0, Some(hub))
            .await
            .unwrap();
        let url = format!("{}api/save", selector.url);
        let origin = origin_of(&selector.url);
        let (english, german) = tokio::task::spawn_blocking(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into();
            let area = r#"{"area":{"type":"Polygon","coordinates":[[[13.843,52.539],[13.846,52.539],[13.846,52.541],[13.843,52.539]]]}}"#;
            // The refusal comes in the page's language; nothing names one in a unit test.
            let save = |accept: &str| {
                let mut response = agent
                    .post(&url)
                    .header("Content-Type", "application/json")
                    .header("Origin", &origin)
                    .header("Accept-Language", accept)
                    .send(area)
                    .unwrap();
                let status = response.status().as_u16();
                (status, response.body_mut().read_to_string().unwrap())
            };
            (save("en-US,en"), save("de-DE,de;q=0.9"))
        })
        .await
        .unwrap();
        for ((status, text), expected) in [
            (english, "A run is going on for this project."),
            (german, "Für dieses Projekt läuft gerade ein Lauf"),
        ] {
            assert_eq!(status, 409, "{text}");
            assert!(text.contains(expected), "{text}");
        }
        assert!(!dir.path().join("p").exists());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn save_is_refused_while_another_process_holds_the_folder() {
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
        let date = chrono::NaiveDate::from_ymd_opt(2026, 11, 11).unwrap();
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
        let before = std::fs::read_to_string(project.join("freemapper.toml")).unwrap();
        let held = crate::lock::acquire(&project, crate::lock::Who::Cli).unwrap();
        let defaults = Defaults {
            kind: MapKind::Schoolyard,
            sport: Sport::Foot,
            scale: None,
            title: None,
            from_agent: false,
            run: RunOptions::default(),
        };
        let cache = Cache::new(dir.path().join("cache"));
        let selector = Selector::start(project.clone(), defaults, cache, 0, None)
            .await
            .unwrap();
        let url = format!("{}api/save", selector.url);
        let origin = origin_of(&selector.url);
        // The page names the revision of the file it read (core ADR 0030).
        let seen = freemapper_web::revision(before.as_bytes());
        let post = |url: String, origin: String, seen: String, accept: &str| {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into();
            let body = r#"{"area":{"type":"Polygon","coordinates":[[[13.843,52.539],[13.846,52.539],[13.846,52.541],[13.843,52.539]]]}}"#;
            let mut response = agent
                .post(&url)
                .header("Content-Type", "application/json")
                .header("Origin", &origin)
                .header(freemapper_web::REVISION_HEADER, &seen)
                .header("Accept-Language", accept)
                .send(body)
                .unwrap();
            (
                response.status().as_u16(),
                response.body_mut().read_to_string().unwrap(),
            )
        };
        let (u, o) = (url.clone(), origin.clone());
        let s = seen.clone();
        let (status, text) = tokio::task::spawn_blocking(move || post(u, o, s, "en"))
            .await
            .unwrap();
        assert_eq!(status, 409, "{text}");
        assert!(
            text.contains("another freemapper run is using this folder"),
            "{text}"
        );
        // In the page's language, also when the program's is another.
        let (u, o) = (url.clone(), origin.clone());
        let s = seen.clone();
        let (status, german) = tokio::task::spawn_blocking(move || post(u, o, s, "de-DE,de"))
            .await
            .unwrap();
        assert_eq!(status, 409, "{german}");
        assert!(
            german.contains("Ein anderer freemapper-Lauf verwendet diesen Ordner"),
            "{german}"
        );
        assert!(
            !text.contains(&dir.path().display().to_string()),
            "no path: {text}"
        );
        assert_eq!(
            std::fs::read_to_string(project.join("freemapper.toml")).unwrap(),
            before
        );
        // Let go, and the same save goes through; the page leaves no lock behind.
        drop(held);
        let (status, text) = tokio::task::spawn_blocking(move || post(url, origin, seen, "en"))
            .await
            .unwrap();
        assert_eq!(status, 200, "{text}");
        assert!(!project.join(crate::lock::LOCK_NAME).exists());
    }

    /// A stand-in for the tile server: answers every request with `status` and collects the
    /// request heads.
    struct StubTiles {
        base: String,
        heads: Arc<std::sync::Mutex<Vec<String>>>,
    }

    fn stub_tiles(status: u16, cache_control: &'static str) -> StubTiles {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let heads = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = Arc::clone(&heads);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                seen.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&buf[..n]).to_string());
                let body = b"\x89PNG-stub";
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: image/png\r\nCache-Control: {cache_control}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        StubTiles { base, heads }
    }

    async fn selector_with(tiles: TileProxy) -> (Selector, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let defaults = Defaults {
            kind: MapKind::Schoolyard,
            sport: Sport::Foot,
            scale: None,
            title: None,
            from_agent: false,
            run: RunOptions::default(),
        };
        let cache = Cache::new(dir.path().join("cache"));
        let selector = Selector::start_with(
            dir.path().join("p"),
            defaults,
            cache,
            0,
            None,
            Services {
                tiles,
                ..Services::real()
            },
        )
        .await
        .unwrap();
        (selector, dir)
    }

    /// Status, content type, cache control, content security policy and body of a GET.
    async fn get(url: String) -> (u16, String, String, String, Vec<u8>) {
        tokio::task::spawn_blocking(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into();
            let mut response = agent.get(&url).call().unwrap();
            let header = |name: &str| {
                response
                    .headers()
                    .get(name)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_string()
            };
            let content_type = header("content-type");
            let cache_control = header("cache-control");
            let csp = header("content-security-policy");
            let status = response.status().as_u16();
            let body = response.body_mut().read_to_vec().unwrap();
            (status, content_type, cache_control, csp, body)
        })
        .await
        .unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn tile_route_refuses_bad_addresses_without_asking_upstream() {
        let stub = stub_tiles(200, "max-age=3600");
        let (selector, _dir) = selector_with(TileProxy::with_base(&stub.base)).await;
        for path in [
            "tiles/osm/20/0/0.png",
            "tiles/osm/5/32/0.png",
            "tiles/osm/5/0/32.png",
            "tiles/osm/5/-1/0.png",
            "tiles/osm/5/0/0",
            "tiles/osm/5/0/0.jpg",
            "tiles/osm/x/0/0.png",
        ] {
            let (status, ..) = get(format!("{}{path}", selector.url)).await;
            assert_eq!(status, 400, "{path}");
        }
        assert!(stub.heads.lock().unwrap().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn tile_route_fetches_with_an_identifying_user_agent_and_caches() {
        let stub = stub_tiles(200, "public, max-age=3600");
        let (selector, _dir) = selector_with(TileProxy::with_base(&stub.base)).await;
        let url = format!("{}tiles/osm/5/17/10.png", selector.url);
        let (status, content_type, cache_control, _, body) = get(url.clone()).await;
        assert_eq!(status, 200);
        assert_eq!(content_type, "image/png");
        assert!(
            cache_control.starts_with("private, max-age="),
            "{cache_control}"
        );
        assert_eq!(body, b"\x89PNG-stub");
        // The second request comes from the cache.
        let (status, ..) = get(url).await;
        assert_eq!(status, 200);
        let heads = stub.heads.lock().unwrap();
        assert_eq!(heads.len(), 1, "{heads:?}");
        let head = heads[0].to_ascii_lowercase();
        assert!(head.starts_with("get /5/17/10.png "), "{head}");
        let agent = head
            .lines()
            .find_map(|l| l.strip_prefix("user-agent: "))
            .unwrap();
        assert!(agent.starts_with("freemapper/0."), "{agent}");
        assert!(
            agent.contains("https://github.com/henryjobst/freemapper"),
            "{agent}"
        );
        assert!(!head.contains('@'), "{head}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn tile_route_maps_an_upstream_refusal_to_502() {
        let stub = stub_tiles(403, "no-store");
        let (selector, _dir) = selector_with(TileProxy::with_base(&stub.base)).await;
        let (status, _, _, _, body) = get(format!("{}tiles/osm/5/17/10.png", selector.url)).await;
        assert_eq!(status, 502);
        let text = String::from_utf8(body).unwrap();
        assert!(text.contains("HTTP 403"), "{text}");
    }

    /// Only a plain `https` host becomes an origin of the content security policy.
    #[test]
    fn preview_origin_takes_plain_https_hosts_only() {
        for (wms, origin) in [
            (
                "https://isk.geobasis-bb.de/mapproxy/dop20c/service/wms",
                Some("https://isk.geobasis-bb.de"),
            ),
            (
                "https://geo4.service24.rlp.de",
                Some("https://geo4.service24.rlp.de"),
            ),
            ("https://Example.ORG/wms?x=1", Some("https://Example.ORG")),
            // No other scheme, no port, no user, no host at all.
            ("http://example.org/wms", None),
            ("https://example.org:8443/wms", None),
            ("https://user@example.org/wms", None),
            ("https:///wms", None),
            ("example.org/wms", None),
            ("", None),
            // Nothing that could end the directive or start another.
            ("https://example.org; script-src *", None),
            ("https://example.org evil.example/wms", None),
            ("https://exämple.org/wms", None),
            ("https://[::1]/wms", None),
            ("https://.example.org/wms", None),
            ("https://example.org./wms", None),
        ] {
            assert_eq!(preview_origin(wms).as_deref(), origin, "{wms:?}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn page_does_not_load_tiles_from_the_tile_server_directly() {
        let stub = stub_tiles(200, "max-age=60");
        let (selector, _dir) = selector_with(TileProxy::with_base(&stub.base)).await;
        let (_, _, _, csp, _) = get(selector.url.clone()).await;
        assert!(!csp.contains("tile.openstreetmap.org"), "{csp}");
        assert!(csp.contains("img-src 'self'"), "{csp}");
        let app = Assets::get("app.js").unwrap();
        let app = String::from_utf8_lossy(&app.data);
        assert!(!app.contains("https://tile.openstreetmap.org"));
        assert!(app.contains("tiles/osm/{z}/{x}/{y}.png"));
    }

    /// `http://127.0.0.1:<port>` of a page address.
    pub(crate) fn origin_of(url: &str) -> String {
        let rest = url.strip_prefix("http://").unwrap();
        format!("http://{}", rest.split('/').next().unwrap())
    }

    /// The page address with its token replaced by `token`.
    fn with_token(url: &str, token: &str) -> String {
        let old = url.trim_end_matches('/').rsplit('/').next().unwrap();
        url.replace(old, token)
    }

    /// Status, lower-cased header block and body of a raw request. `extra` are header lines;
    /// `Host` is added unless one of them sets it. Status 0: the answer was lost and the page
    /// no longer listens.
    pub(crate) fn raw(
        url: &str,
        method: &str,
        path: &str,
        extra: &[String],
        body: &str,
    ) -> (u16, String, String) {
        use std::io::{Read, Write};
        let host = url
            .strip_prefix("http://")
            .unwrap()
            .split('/')
            .next()
            .unwrap();
        let prefix = &url[url.find(host).unwrap() + host.len()..];
        let mut head = format!("{method} {prefix}{path} HTTP/1.1\r\n");
        if !extra
            .iter()
            .any(|h| h.to_ascii_lowercase().starts_with("host:"))
        {
            head.push_str(&format!("Host: {host}\r\n"));
        }
        for line in extra {
            head.push_str(line);
            head.push_str("\r\n");
        }
        head.push_str(&format!(
            "Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        ));
        // The server may answer 403 or 413 and close before it has read the body; Windows then
        // resets the connection and drops the answer, so an empty answer is asked for again.
        let mut answer = Vec::new();
        for attempt in 0..5 {
            let mut stream = match std::net::TcpStream::connect(host) {
                Ok(stream) => stream,
                // The request ended the page ("Done") and Windows dropped the answer with
                // the connection: nothing listens any more, and nothing is left to ask.
                Err(_) if attempt > 0 => return (0, String::new(), String::new()),
                Err(e) => panic!("{host}: {e}"),
            };
            stream.write_all(head.as_bytes()).unwrap();
            let _ = stream.write_all(body.as_bytes());
            answer.clear();
            let _ = stream.read_to_end(&mut answer);
            if !answer.is_empty() {
                break;
            }
        }
        let answer = String::from_utf8_lossy(&answer).to_string();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, head.to_ascii_lowercase(), body.to_string())
    }

    pub(crate) async fn request(
        url: &str,
        method: &'static str,
        path: &str,
        extra: Vec<String>,
        body: String,
    ) -> (u16, String, String) {
        let (url, path) = (url.to_string(), path.to_string());
        tokio::task::spawn_blocking(move || raw(&url, method, &path, &extra, &body))
            .await
            .unwrap()
    }

    pub(crate) fn json_post(origin: &str) -> Vec<String> {
        vec![
            format!("Origin: {origin}"),
            "Content-Type: application/json".to_string(),
        ]
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn every_embedded_asset_has_its_content_type_and_nosniff() {
        let (selector, _dir) = selector_with(TileProxy::new()).await;
        let mut seen = std::collections::BTreeSet::new();
        let mut paths: Vec<String> = Assets::iter().map(|p| p.to_string()).collect();
        paths.sort();
        assert!(paths.len() >= 11, "{paths:?}");
        for path in paths {
            let url = if path == "index.html" {
                String::new()
            } else {
                format!("assets/{path}")
            };
            let (status, head, body) =
                request(&selector.url, "GET", &url, vec![], String::new()).await;
            assert_eq!(status, 200, "{path}");
            assert!(!body.is_empty(), "{path}");
            assert!(
                head.contains("x-content-type-options: nosniff"),
                "{path}: {head}"
            );
            let content_type = head
                .lines()
                .find_map(|l| l.strip_prefix("content-type: "))
                .unwrap_or_else(|| panic!("{path}: no content type in {head}"))
                .to_string();
            let extension = path.rsplit_once('.').map_or("", |(_, e)| e);
            let expected = match extension {
                "html" => "text/html; charset=utf-8",
                "js" => "text/javascript; charset=utf-8",
                "css" => "text/css; charset=utf-8",
                "png" => "image/png",
                // No extension (the Leaflet licence): anything but a type a browser would run.
                _ => {
                    assert!(
                        !content_type.contains("html") && !content_type.contains("script"),
                        "{path}: {content_type}"
                    );
                    continue;
                }
            };
            assert_eq!(content_type, expected, "{path}");
            seen.insert(extension.to_string());
        }
        assert_eq!(seen.len(), 4, "{seen:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn asset_paths_cannot_leave_the_embedded_folder() {
        let (selector, _dir) = selector_with(TileProxy::new()).await;
        for path in [
            "assets/../Cargo.toml",
            "assets/%2e%2e/index.html",
            "assets/missing.js",
        ] {
            let (status, ..) = request(&selector.url, "GET", path, vec![], String::new()).await;
            assert!(status == 404 || status == 400, "{path}: {status}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn post_without_origin_is_refused() {
        let (selector, dir) = selector_with(TileProxy::new()).await;
        let extra = vec!["Content-Type: application/json".to_string()];
        let (status, ..) = request(&selector.url, "POST", "api/save", extra, "{}".into()).await;
        assert_eq!(status, 403);
        assert!(!dir.path().join("p").exists());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn post_with_a_form_content_type_is_refused() {
        let (selector, _dir) = selector_with(TileProxy::new()).await;
        let origin = origin_of(&selector.url);
        for content_type in ["text/plain", "application/x-www-form-urlencoded"] {
            let extra = vec![
                format!("Origin: {origin}"),
                format!("Content-Type: {content_type}"),
            ];
            let (status, ..) = request(&selector.url, "POST", "api/done", extra, "{}".into()).await;
            assert_eq!(status, 403, "{content_type}");
        }
        // Without a content type at all.
        let extra = vec![format!("Origin: {origin}")];
        let (status, ..) = request(&selector.url, "POST", "api/done", extra, String::new()).await;
        assert_eq!(status, 403);
        assert!(selector.is_running());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn post_with_a_foreign_origin_is_refused() {
        let (selector, _dir) = selector_with(TileProxy::new()).await;
        for origin in ["http://evil.example", "http://127.0.0.1:1", "null"] {
            let (status, ..) = request(
                &selector.url,
                "POST",
                "api/done",
                json_post(origin),
                "{}".into(),
            )
            .await;
            assert_eq!(status, 403, "{origin}");
        }
        assert!(selector.is_running());
    }

    /// Only the page's script kept "Done" from ending the page under a run (GitLab issue 33).
    #[tokio::test(flavor = "multi_thread")]
    async fn done_is_refused_while_a_run_goes_on_for_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("p");
        let hub = Arc::new(JobHub::default());
        let job = hub.register(&project).unwrap();
        let defaults = Defaults {
            kind: MapKind::Schoolyard,
            sport: Sport::Foot,
            scale: None,
            title: None,
            from_agent: false,
            run: RunOptions::default(),
        };
        let cache = Cache::new(dir.path().join("cache"));
        let selector = Selector::start(project, defaults, cache, 0, Some(Arc::clone(&hub)))
            .await
            .unwrap();
        let post = json_post(&origin_of(&selector.url));
        let (status, _, body) =
            request(&selector.url, "POST", "api/done", post.clone(), "{}".into()).await;
        assert_eq!(status, 409, "{body}");
        assert!(body.contains(&job), "{body}");
        assert!(selector.is_running());
        hub.run_registered(&job, Box::new(|_, _| Err("offline".into())));
        // The page ends with its answer. Windows can drop that answer with the connection
        // (status 0), so the state of the page counts.
        let (status, ..) = request(&selector.url, "POST", "api/done", post, "{}".into()).await;
        assert!(status == 200 || status == 0, "{status}");
        for _ in 0..100 {
            if !selector.is_running() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(!selector.is_running());
    }

    /// A project folder whose name is no UTF-8 (an old encoding on Linux) ended every request
    /// for the project in a panic (GitLab issue 34).
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn the_page_answers_for_a_folder_whose_name_is_no_utf_8() {
        use std::os::unix::ffi::OsStringExt as _;
        let dir = tempfile::tempdir().unwrap();
        let mut name = dir.path().join("caf").into_os_string().into_vec();
        name.push(0xe9);
        let project = PathBuf::from(std::ffi::OsString::from_vec(name));
        let defaults = Defaults {
            kind: MapKind::Schoolyard,
            sport: Sport::Foot,
            scale: None,
            title: None,
            from_agent: false,
            run: RunOptions::default(),
        };
        let cache = Cache::new(dir.path().join("cache"));
        let selector = Selector::start(project.clone(), defaults, cache, 0, None)
            .await
            .unwrap();
        let (status, _, body) =
            request(&selector.url, "GET", "api/project", vec![], String::new()).await;
        assert_eq!(status, 200, "{body}");
        let answer: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(answer["exists"], false);
        let shown = answer["dir"].as_str().unwrap();
        assert!(shown.ends_with("caf\u{fffd}"), "{shown}");
        // The answer to a save names the folder the same way.
        let saved = saved_json(&project, true, false, false, false);
        assert!(saved["dir"].as_str().unwrap().ends_with("caf\u{fffd}"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cross_site_fetch_metadata_is_refused_but_navigation_works() {
        let (selector, _dir) = selector_with(TileProxy::new()).await;
        let cross = vec!["Sec-Fetch-Site: cross-site".to_string()];
        let (status, ..) = request(&selector.url, "GET", "", cross, String::new()).await;
        assert_eq!(status, 403);
        let mut post = json_post(&origin_of(&selector.url));
        post.push("Sec-Fetch-Site: cross-site".into());
        let (status, ..) = request(&selector.url, "POST", "api/done", post, "{}".into()).await;
        assert_eq!(status, 403);
        // Typing the address into the browser (or `open`) sends `none`; the page's own
        // requests send `same-origin`.
        for site in ["none", "same-origin"] {
            let extra = vec![
                format!("Sec-Fetch-Site: {site}"),
                "Sec-Fetch-Mode: navigate".to_string(),
            ];
            let (status, ..) = request(&selector.url, "GET", "", extra, String::new()).await;
            assert_eq!(status, 200, "{site}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn requests_for_another_host_name_are_refused() {
        let (selector, _dir) = selector_with(TileProxy::new()).await;
        for host in [
            "evil.example",
            "evil.example:80",
            "127.0.0.1",
            "127.0.0.1:1",
        ] {
            let extra = vec![format!("Host: {host}")];
            let (status, ..) =
                request(&selector.url, "GET", "api/project", extra, String::new()).await;
            assert_eq!(status, 403, "{host}");
        }
        let origin = origin_of(&selector.url);
        let port = origin.rsplit(':').next().unwrap();
        let extra = vec![format!("Host: localhost:{port}")];
        let (status, ..) = request(&selector.url, "GET", "api/project", extra, String::new()).await;
        assert_eq!(status, 200);
        // A wrong token is a 404, not a page.
        let wrong = with_token(&selector.url, &"0".repeat(32));
        let (status, ..) = request(&wrong, "GET", "", vec![], String::new()).await;
        assert_eq!(status, 404);
    }

    /// "Done" is answered, and the server stops. The page does what this test does: it asks once
    /// and finishes whether the answer comes or not (`web/app.js`), because the server closes
    /// the connection as it stops, and Windows then resets it and may drop the answer. `raw`
    /// asks again when it gets none, and the server is gone by then, so it is not used here.
    #[tokio::test(flavor = "multi_thread")]
    async fn done_stops_the_server() {
        let (selector, _dir) = selector_with(TileProxy::new()).await;
        let origin = origin_of(&selector.url);
        let url = selector.url.clone();
        let answer = tokio::task::spawn_blocking(move || {
            use std::io::{Read, Write};
            let host = url
                .strip_prefix("http://")
                .unwrap()
                .split('/')
                .next()
                .unwrap();
            let prefix = &url[url.find(host).unwrap() + host.len()..];
            let body = "{}";
            let request = format!(
                "POST {prefix}api/done HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\n\
                 Content-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            );
            let mut stream = std::net::TcpStream::connect(host).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let mut answer = Vec::new();
            let _ = stream.read_to_end(&mut answer);
            String::from_utf8_lossy(&answer).to_string()
        })
        .await
        .unwrap();
        // An answer that comes is the right one; one that Windows drops does not fail the test.
        if !answer.is_empty() {
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
            assert!(answer.contains("\"done\":true"), "{answer}");
        }
        tokio::time::timeout(std::time::Duration::from_secs(10), selector.finished())
            .await
            .expect("the server stops after done")
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn tile_route_is_protected_like_the_rest() {
        let stub = stub_tiles(200, "max-age=3600");
        let (selector, _dir) = selector_with(TileProxy::with_base(&stub.base)).await;
        let path = "tiles/osm/5/17/10.png";
        let foreign = vec!["Host: evil.example".to_string()];
        let (status, ..) = request(&selector.url, "GET", path, foreign, String::new()).await;
        assert_eq!(status, 403);
        let cross = vec!["Sec-Fetch-Site: cross-site".to_string()];
        let (status, ..) = request(&selector.url, "GET", path, cross, String::new()).await;
        assert_eq!(status, 403);
        let wrong = with_token(&selector.url, &"1".repeat(32));
        let (status, ..) = request(&wrong, "GET", path, vec![], String::new()).await;
        assert_eq!(status, 404);
        assert!(stub.heads.lock().unwrap().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_polygon_of_5000_vertices_fits_the_body_limit() {
        let (selector, dir) = selector_with(TileProxy::new()).await;
        let mut ring: Vec<String> = (0..5000)
            .map(|i| {
                let a = f64::from(i) / 5000.0 * std::f64::consts::TAU;
                format!(
                    "[{:.7},{:.7}]",
                    13.8445 + 0.0006 * a.cos(),
                    52.5400 + 0.0004 * a.sin()
                )
            })
            .collect();
        ring.push(ring[0].clone());
        let body = format!(
            r#"{{"area":{{"type":"Polygon","coordinates":[[{}]]}}}}"#,
            ring.join(",")
        );
        assert!(
            body.len() > 100_000 && body.len() < 1 << 20,
            "{}",
            body.len()
        );
        let origin = origin_of(&selector.url);
        let (status, _, answer) = request(
            &selector.url,
            "POST",
            "api/save",
            json_post(&origin),
            body.clone(),
        )
        .await;
        assert_eq!(status, 200, "{answer}");
        assert!(dir.path().join("p").join("freemapper.toml").exists());
        // Above the limit the request is refused with 413, not read.
        let huge = format!("{body}{}", " ".repeat(1 << 20));
        let (status, ..) = request(
            &selector.url,
            "POST",
            "api/preview",
            json_post(&origin),
            huge,
        )
        .await;
        assert_eq!(status, 413);
    }

    /// A page for `defaults`, with the hub when given.
    async fn page_with(
        defaults: Defaults,
        hub: Option<Arc<JobHub>>,
    ) -> (Selector, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let selector = Selector::start(dir.path().join("p"), defaults, cache, 0, hub)
            .await
            .unwrap();
        (selector, dir)
    }

    fn plain_defaults() -> Defaults {
        Defaults {
            kind: MapKind::Schoolyard,
            sport: Sport::Foot,
            scale: None,
            title: None,
            from_agent: false,
            run: crate::pipeline::RunOptions::default(),
        }
    }

    async fn project_json(selector: &Selector) -> Value {
        let (status, _, body) =
            request(&selector.url, "GET", "api/project", vec![], String::new()).await;
        assert_eq!(status, 200, "{body}");
        serde_json::from_str(&body).unwrap()
    }

    #[test]
    fn an_error_text_ends_with_the_program_version() {
        assert_eq!(
            with_version("Kaputt."),
            format!("Kaputt. (freemapper {})", env!("CARGO_PKG_VERSION"))
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn project_answer_names_the_program_version() {
        let (selector, _dir) = page_with(plain_defaults(), None).await;
        let answer = project_json(&selector).await;
        assert_eq!(
            answer["version"],
            format!("freemapper {}", env!("CARGO_PKG_VERSION"))
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn project_answer_has_run_defaults() {
        let run = crate::pipeline::RunOptions {
            ocad: true,
            pdf: true,
            pdf_candidates: true,
            training: true,
            pdf_scale_bar: true,
            pdf_sources: freemapper::project::PdfSources::CreditOnly,
            offline: true,
            permits: true,
            ..Default::default()
        };
        let defaults = Defaults {
            run,
            ..plain_defaults()
        };
        let (selector, _dir) = page_with(defaults, None).await;
        let answer = project_json(&selector).await;
        assert_eq!(
            answer["run_defaults"],
            json!({
                "force": false,
                "offline": true,
                "ocad": true,
                "pdf": true,
                "pdf_candidates": true,
                "training": true,
                "pdf_scale_bar": true,
                "pdf_sources": "credit-only",
                "permits": true,
            })
        );
        // Without flags every option is off and the sources are automatic.
        let (selector, _dir) = page_with(plain_defaults(), None).await;
        let answer = project_json(&selector).await;
        assert_eq!(answer["run_defaults"]["pdf_sources"], "auto");
        assert_eq!(answer["run_defaults"]["pdf"], false);
        assert_eq!(answer["run_defaults"]["permits"], false);
        assert_eq!(answer["run_defaults"]["training"], false);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn allowed_scales_come_from_the_engine() {
        let (selector, _dir) = page_with(plain_defaults(), None).await;
        let answer = project_json(&selector).await;
        assert_eq!(
            answer["allowed_scales"],
            json!({
                "schoolyard": MapKind::Schoolyard.allowed_scales(),
                "sprint": MapKind::Sprint.allowed_scales(),
                "forest": MapKind::Forest.allowed_scales(),
            })
        );
        // The page selects the default, which is not the first entry for every kind.
        assert_eq!(
            answer["default_scales"],
            json!({
                "foot": { "schoolyard": 1000, "sprint": 4000, "forest": 15000 },
                "mtbo": { "schoolyard": 1000, "sprint": 4000, "forest": 15000 }
            })
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn scale_ranges_come_from_the_engine() {
        let (selector, _dir) = page_with(plain_defaults(), None).await;
        let answer = project_json(&selector).await;
        let range = |kind: MapKind| json!([kind.scale_range().start(), kind.scale_range().end()]);
        assert_eq!(
            answer["scale_ranges"],
            json!({
                "schoolyard": range(MapKind::Schoolyard),
                "sprint": range(MapKind::Sprint),
                "forest": range(MapKind::Forest),
            })
        );
        assert_eq!(answer["scale_ranges"]["sprint"], json!([500, 8000]));
        assert_eq!(answer["custom_scale_kinds"], json!(["sprint", "forest"]));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn running_is_null_without_a_job_and_describes_one_otherwise() {
        let hub = Arc::new(JobHub::default());
        let (selector, dir) = page_with(plain_defaults(), Some(Arc::clone(&hub))).await;
        let answer = project_json(&selector).await;
        assert!(answer["running"].is_null(), "{answer}");
        // A job of another project is not this page's run.
        let other = hub.register(&dir.path().join("other")).unwrap();
        assert!(project_json(&selector).await["running"].is_null());
        hub.cancel(&other);
        hub.run_registered(&other, Box::new(|_, _| Err("cancelled".to_string())));
        let id = hub.register(&dir.path().join("p")).unwrap();
        let answer = project_json(&selector).await;
        assert_eq!(answer["running"]["state"], "running", "{answer}");
        assert_eq!(answer["running"]["job_id"], id);
    }

    /// The scale of the flags holds for a project of the kind and sport of the flags only.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_scale_of_the_flags_holds_for_their_kind_and_sport_only() {
        let defaults = Defaults {
            kind: MapKind::Sprint,
            scale: Some(3000),
            ..plain_defaults()
        };
        for (kind, sport, scale) in [
            ("sprint", "foot", 3000),
            ("sprint", "mtbo", 4000),
            ("forest", "foot", 15000),
        ] {
            let (selector, dir) = page_with(defaults.clone(), None).await;
            let body = format!(
                r#"{{"area":{{"type":"Polygon","coordinates":[[[13.844,52.540],[13.846,52.540],[13.846,52.541],[13.844,52.541],[13.844,52.540]]]}},"kind":"{kind}","sport":"{sport}"}}"#
            );
            let origin = origin_of(&selector.url);
            let (status, _, answer) =
                request(&selector.url, "POST", "api/save", json_post(&origin), body).await;
            assert_eq!(status, 200, "{answer}");
            let project = freemapper::project::ProjectFile::load(&dir.path().join("p")).unwrap();
            assert_eq!(project.scale_denominator, scale, "{kind} {sport}");
        }
    }
}
