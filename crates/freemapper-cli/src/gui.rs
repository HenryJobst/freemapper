// SPDX-License-Identifier: AGPL-3.0-or-later

//! The native window of `freemapper gui`: the run panel of the selection page without a browser.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::Duration;

use cpui::{App, Color, Font, Frame, Rect, Sizing, Stroke, Ui};
use freemapper::area::MapArea;
use freemapper::build::content::{ContentSettings, Group, Place, Profile};
use freemapper::coverage::{Limit, Outlines, Ring};
use freemapper::fetch::Cache;
use freemapper::layers::{add_photo_model, preview_area};
use freemapper::paper::{Orientation, PaperFormat, ground_size_m};
use freemapper::project::{
    MapKind, PaperFrame, PdfSources, PhotoVegetation, ProjectError, ProjectFile, ScaleClass, Sport,
    SportScale, check_contour_interval, check_face_slope, check_paper_frames, check_steep_slope,
    init_project_for_sport, map_may_hold_restricted_data, map_path, set_content,
    set_contour_interval, set_face_slope, set_map_area_with_content, set_open_sources_only,
    set_paper_frames, set_photo_vegetation, set_steep_slope, usual_scales_text,
};

use crate::estimate::estimate_json;
use crate::gratic::{Gratic, Status};
use crate::gui_aerial::{AerialLayer, PreviewInfo, WmsSource, all_layers};
use crate::gui_map::{
    FrameGrab, KeyMove, LonLatBox, MAX_ZOOM, MapState, OSM_MAX_ZOOM, PolygonClick, TILE, View,
    area_of, area_of_ring, box_of, frame_corners, lonlat_to_world, spans, world_to_lonlat,
};
use crate::gui_places::{Nominatim, PlaceFinder, PlaceHit};
use crate::gui_preview::{self, Preview};
use crate::gui_tiles::{Basemap, ProxySource, TileSource, TileState};
use crate::jobs::{JobHub, JobId, JobState, JobStatus};
use crate::lock::{Who, acquire};
use crate::pipeline::{ResultFile, RunOptions, Step, describe};
use crate::select_run::{
    FolderOpener, LinkOpener, PipelineRunner, RealLinkOpener, RealOpener, RealRunner, safe_link,
};
use crate::text::{Lang, TEXTS, v};
use crate::update::session::{Blocked, UpdateSession};

/// A point of the window as the map sees it: counted from the middle of its area.
fn from_the_middle(rect: &Rect, (x, y): (f32, f32)) -> (f64, f64) {
    (
        f64::from(x - rect.x - rect.w / 2.0),
        f64::from(y - rect.y - rect.h / 2.0),
    )
}

/// `bytes` in the unit that fits, with one decimal from kilobytes on.
/// Every language of the program but English writes a decimal comma.
fn decimal(lang: &Lang, number: &str) -> String {
    if lang.0.language.as_str() == "en" {
        number.to_string()
    } else {
        number.replace('.', ",")
    }
}

pub(crate) fn human_size(lang: &Lang, bytes: u64) -> String {
    const UNITS: [&str; 3] = ["KB", "MB", "GB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    decimal(lang, &format!("{value:.1} {}", UNITS[unit]))
}

/// A file of the result as the page lists it: path, kind and size.
/// Where the source code lives; the footer of the panel links to it, as the page does.
const OSM_COPYRIGHT_URL: &str = "https://www.openstreetmap.org/copyright";
const SOURCE_URL: &str = "https://github.com/HenryJobst/freemapper";

/// The files a run wrote, one line each; a run that wrote none says so.
pub(crate) fn result_lines(lang: &Lang, files: &[ResultFile]) -> Vec<String> {
    if files.is_empty() {
        return vec![TEXTS.text(lang, "page-no-files", &[])];
    }
    files.iter().map(|file| file_line(lang, file)).collect()
}

pub(crate) fn file_line(lang: &Lang, file: &ResultFile) -> String {
    let kind = TEXTS.text(lang, &format!("page-file-kind-{}", file.kind), &[]);
    TEXTS.text(
        lang,
        "page-file-line",
        &[
            ("path", v(&file.relative_path)),
            ("kind", v(kind)),
            ("size", v(human_size(lang, file.bytes))),
        ],
    )
}

/// "Step 2 of 3: Computing templates".
pub(crate) fn step_line(lang: &Lang, step: Step, index: u8, total: u8) -> String {
    let label = TEXTS.text(lang, &format!("page-{}", step.label_key()), &[]);
    TEXTS.text(
        lang,
        "page-step-line",
        &[
            ("index", v(index)),
            ("total", v(total)),
            ("label", v(label)),
        ],
    )
}

/// The saved project as the window's head shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Summary {
    pub(crate) title: String,
    pub(crate) kind: &'static str,
    pub(crate) scale: u32,
}

/// What a start tells the window besides "it runs".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Started {
    /// "Replace the existing map" was ticked, but there is no map: nothing to replace.
    pub(crate) force_ignored: bool,
}

/// The views of the training map the panel asks for: the ticked presets and one typed view.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ViewChoice {
    pub(crate) no_paths: bool,
    pub(crate) brown_only: bool,
    pub(crate) no_north_lines: bool,
    pub(crate) custom: String,
}

impl ViewChoice {
    /// The views as a run takes them: the ticked presets, then the typed one. Without paths and
    /// brown only are for forest maps; on the other kinds they are left out, as on the page.
    pub(crate) fn texts(&self, forest: bool) -> Vec<String> {
        let mut texts = Vec::new();
        if forest && self.no_paths {
            texts.push("no-paths".to_string());
        }
        if forest && self.brown_only {
            texts.push("brown-only".to_string());
        }
        if self.no_north_lines {
            texts.push("no-north-lines".to_string());
        }
        let typed = self.custom.trim();
        if !typed.is_empty() {
            texts.push(typed.to_string());
        }
        texts
    }
}

/// Whether the run writes a PDF, which the scale bar and the sources are about.
fn with_pdf(options: &RunOptions) -> bool {
    options.pdf || options.pdf_candidates || options.training
}

/// The hints under the options of the run panel: which of them need a PDF, and what the credit
/// only choice means. Each is the id of a text.
pub(crate) fn option_hints(options: &RunOptions) -> Vec<&'static str> {
    if !with_pdf(options) {
        return vec!["page-need-pdf"];
    }
    if options.pdf_sources == PdfSources::CreditOnly {
        return vec!["page-warn-credit-only"];
    }
    Vec::new()
}

/// What a chosen area would mean for the project.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AreaCheck {
    /// Size with the project's buffer, in metres.
    pub(crate) width_m: f64,
    pub(crate) height_m: f64,
    /// The data tiles it needs, as named on the page.
    pub(crate) tiles: Vec<String>,
    /// The outlines of those tiles as (longitude, latitude) corners, for drawing.
    pub(crate) outlines: Vec<[(f64, f64); 4]>,
    /// What a run would still download.
    pub(crate) megabytes: f64,
    /// Why the area cannot be used, in the user's language.
    pub(crate) problem: Option<String>,
    /// The parts a run would download, one line each on the page.
    pub(crate) items: Vec<DownloadItem>,
    /// The free space of the volumes, and what a run needs there.
    pub(crate) disk: Option<String>,
    /// What does not fit on the disk, or why the disk cannot be read.
    pub(crate) no_room: Option<String>,
    /// A run would stop because the data does not fit on the disk.
    pub(crate) disk_stops: bool,
}

/// One part of a download: what it is, its size, and whether it is cached or fits on the disk.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DownloadItem {
    pub(crate) what: String,
    pub(crate) megabytes: f64,
    pub(crate) cached: bool,
    pub(crate) fits: bool,
}

/// The page says its content choice "is saved with the area". The window saves it with its own
/// Save button, so the window drops that last sentence.
fn without_last_sentence(text: &str) -> String {
    let text = text.trim_end();
    let body = text.strip_suffix('.').unwrap_or(text);
    match body.rfind(". ") {
        Some(at) => text[..=at].to_string(),
        None => text.to_string(),
    }
}

/// `350 MB` or `1.5 GB`: megabytes rounded up, from a thousand on in gigabytes.
fn megabytes_text(lang: &Lang, mb: f64) -> String {
    if mb < 1024.0 {
        format!("{} MB", mb.ceil())
    } else {
        decimal(lang, &format!("{:.1} GB", mb / 1024.0))
    }
}

/// The disk line and the notice of the `disk` part of an estimate (`estimate_json`).
fn disk_texts(disk: &serde_json::Value, lang: &Lang) -> (Option<String>, Option<String>) {
    if let Some(error) = disk["error"].as_str() {
        return (
            None,
            Some(TEXTS.text(lang, "page-disk-unknown", &[("error", v(error))])),
        );
    }
    let volumes = disk["volumes"].as_array().cloned().unwrap_or_default();
    let named = volumes.len() > 1;
    let described: Vec<String> = volumes
        .iter()
        .map(|volume| {
            let holds_cache = volume["holds"]
                .as_array()
                .is_some_and(|h| h.iter().any(|x| x == "cache"));
            let text = TEXTS.text(
                lang,
                "page-disk-volume",
                &[
                    (
                        "free",
                        v(megabytes_text(
                            lang,
                            volume["free_megabytes"].as_f64().unwrap_or(0.0),
                        )),
                    ),
                    (
                        "needed",
                        v(megabytes_text(
                            lang,
                            volume["needed_megabytes"].as_f64().unwrap_or(0.0),
                        )),
                    ),
                ],
            );
            if named {
                let place = TEXTS.text(
                    lang,
                    if holds_cache {
                        "page-cache-volume"
                    } else {
                        "page-project-volume"
                    },
                    &[],
                );
                format!("{place}: {text}")
            } else {
                text
            }
        })
        .collect();
    let line = (!described.is_empty())
        .then(|| TEXTS.text(lang, "page-disk", &[("volumes", v(described.join("; ")))]));
    let messages: Vec<&str> = disk["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let notice = (!messages.is_empty()).then(|| {
        let reserve = megabytes_text(lang, disk["reserve_megabytes"].as_f64().unwrap_or(0.0));
        let head = TEXTS.text(
            lang,
            if disk["stops"] == true {
                "page-no-room-stop"
            } else {
                "page-no-room-skip"
            },
            &[("reserve", v(reserve))],
        );
        format!("{head}\n{}", messages.join("\n"))
    });
    (line, notice)
}

/// What a new project gets, chosen in the window before the area is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub(crate) kind: MapKind,
    pub(crate) sport: Sport,
    pub(crate) scale: u32,
    pub(crate) title: String,
    /// The person confirmed the unusual scale of the draft.
    pub(crate) accept_unusual_scale: bool,
    /// The entry "other scale" is chosen: `scale` comes from `other_text`.
    pub(crate) other: bool,
    /// What the number field of "other scale" holds.
    pub(crate) other_text: String,
}

/// What a save did besides writing.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Saved {
    /// The area lies in another UTM zone: the data is fetched again by the next run.
    pub(crate) zone_changed: bool,
    /// Another provider serves the new area: the data is fetched again by the next run.
    pub(crate) provider_changed: bool,
    /// The kept paper frames are others than before.
    pub(crate) frames_changed: bool,
}

/// The values a terrain list offers: `base`, and `stored` when the list lacks it, in order. A value
/// that another program wrote stays selectable, as on the page.
fn choices(base: &[f64], stored: Option<f64>) -> Vec<f64> {
    let mut list = base.to_vec();
    if let Some(value) = stored
        && !list.contains(&value)
    {
        list.push(value);
    }
    list.sort_by(f64::total_cmp);
    list
}

/// The key of a terrain choice in a list: 0 is the automatic one, a value is stored in tenths.
fn key_of(value: Option<f64>) -> i64 {
    value.map_or(0, |v| (v * 10.0).round() as i64)
}

fn value_of(key: i64) -> Option<f64> {
    (key != 0).then(|| key as f64 / 10.0)
}

/// The terrain settings of a project: what `derive` traces and looks for. `None` is the automatic
/// choice of each. With them the switches for open sources only and for the photo model, which are
/// saved the same way.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Terrain {
    pub(crate) contour: Option<f64>,
    pub(crate) steep: Option<f64>,
    pub(crate) face: Option<f64>,
    pub(crate) open_sources: bool,
    /// Kept while the kind of a new project is one the switch does not serve.
    pub(crate) photo: PhotoVegetation,
}

impl Terrain {
    /// Whether what a run of the area downloads differs from that with `other`.
    fn changes_download(&self, other: &Self) -> bool {
        self.open_sources != other.open_sources || self.photo != other.photo
    }
}

impl Terrain {
    /// The settings stored in the project of `dir`; the automatic ones without a project.
    fn stored(dir: &Path) -> Self {
        ProjectFile::load(dir).map_or_else(
            |_| Self::default(),
            |project| Self {
                contour: project.contour_interval_m,
                steep: project.steep_slope_deg,
                face: project.face_slope_deg,
                open_sources: project.open_sources_only,
                photo: project.photo_vegetation,
            },
        )
    }
}

/// Makes the tile source of an aerial photo service.
type SourceMaker = Arc<dyn Fn(&PreviewInfo) -> Arc<dyn TileSource> + Send + Sync>;

/// What the window knows and does, apart from drawing it.
pub(crate) struct Model {
    dir: PathBuf,
    cache: Cache,
    lang: Lang,
    hub: Arc<JobHub>,
    runner: Arc<dyn PipelineRunner>,
    options: RunOptions,
    views: ViewChoice,
    draft: Draft,
    /// Another program wrote the file; only a save of the user's own settles that.
    conflict: bool,
    job_id: Option<JobId>,
    job: Option<JobStatus>,
    since: usize,
    lines: Vec<String>,
    /// The revision of `freemapper.toml` as the window last read or wrote it (core ADR 0030);
    /// `None` while the folder has no project.
    seen: Option<String>,
    /// The terrain settings as the window edits them, and as the file holds them.
    terrain: Terrain,
    stored_terrain: Terrain,
    /// What goes onto the map, as the window edits it, and as the file holds it.
    content: ContentSettings,
    stored_content: ContentSettings,
    /// The kept paper frames, as the window edits them, and as the file holds them.
    frames: Vec<PaperFrame>,
    stored_frames: Vec<PaperFrame>,
}

/// The revision of `freemapper.toml` in `dir`, or `None` while there is none.
fn project_revision(dir: &Path) -> Option<String> {
    std::fs::read(dir.join("freemapper.toml"))
        .ok()
        .map(|bytes| freemapper_web::revision(&bytes))
}

impl Model {
    pub(crate) fn new(
        dir: PathBuf,
        cache: Cache,
        lang: Lang,
        hub: Arc<JobHub>,
        runner: Arc<dyn PipelineRunner>,
    ) -> Self {
        // The system opens only a full path, and a name like `.` has no title.
        let dir = std::path::absolute(&dir).unwrap_or(dir);
        let stored_terrain = Terrain::stored(&dir);
        let project = ProjectFile::load(&dir).ok();
        let stored_content = project
            .as_ref()
            .and_then(|project| project.content.clone())
            .unwrap_or_default();
        let stored_frames = project.map(|p| p.paper_frames).unwrap_or_default();
        Self {
            frames: stored_frames.clone(),
            stored_frames,
            content: stored_content.clone(),
            stored_content,
            terrain: stored_terrain,
            stored_terrain,
            seen: project_revision(&dir),
            dir,
            cache,
            lang,
            hub,
            runner,
            options: RunOptions::default(),
            views: ViewChoice::default(),
            draft: Draft {
                kind: MapKind::Schoolyard,
                sport: Sport::Foot,
                scale: Sport::Foot.default_scale(MapKind::Schoolyard),
                title: String::new(),
                accept_unusual_scale: false,
                other: false,
                other_text: String::new(),
            },
            conflict: false,
            job_id: None,
            job: None,
            since: 0,
            lines: Vec::new(),
        }
    }

    /// The saved project of the folder; `None` while there is none, the error in the user's
    /// language when the file cannot be read.
    pub(crate) fn project(&self) -> Result<Option<Summary>, String> {
        if !self.dir.join("freemapper.toml").exists() {
            return Ok(None);
        }
        let project =
            ProjectFile::load(&self.dir).map_err(|e| crate::errors::message(&e, &self.lang))?;
        let folder = self
            .dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        Ok(Some(Summary {
            title: project.title.or(folder).unwrap_or_default(),
            kind: project.map_kind.name(),
            scale: project.scale_denominator,
        }))
    }

    /// The map area of the saved project.
    pub(crate) fn saved_area(&self) -> Option<MapArea> {
        ProjectFile::load(&self.dir).ok()?.area().ok()
    }

    /// What a new project would get; only used while the folder has no project.
    pub(crate) fn draft(&self) -> &Draft {
        &self.draft
    }

    /// Chooses the map kind of a new project; its default scale comes with it.
    pub(crate) fn set_draft_kind(&mut self, kind: MapKind) {
        self.draft.kind = kind;
        self.choose_draft_default();
    }

    fn set_draft_sport(&mut self, sport: Sport) {
        self.draft.sport = sport;
        self.choose_draft_default();
    }

    fn choose_draft_default(&mut self) {
        let scale = self.draft.sport.default_scale(self.draft.kind);
        self.choose_draft_scale(scale);
        self.draft.accept_unusual_scale =
            matches!(self.draft.kind.check_scale(scale), Ok(ScaleClass::Unusual));
    }

    /// Chooses a scale of the list; the usual ones need no confirmation.
    pub(crate) fn choose_draft_scale(&mut self, scale: u32) {
        let draft = &mut self.draft;
        draft.scale = scale;
        draft.other = false;
        draft.accept_unusual_scale = false;
    }

    /// Chooses "other scale": the number field starts with the scale shown so far.
    pub(crate) fn choose_draft_other(&mut self) {
        let draft = &mut self.draft;
        draft.other = true;
        draft.other_text = draft.scale.to_string();
        draft.accept_unusual_scale = false;
    }

    /// Takes what the number field of "other scale" holds; anything but a number is scale 0,
    /// which no kind allows. A confirmation belongs to the scale it was given for.
    pub(crate) fn set_draft_other_text(&mut self, text: &str) {
        let draft = &mut self.draft;
        if draft.other_text != text {
            draft.accept_unusual_scale = false;
        }
        draft.other_text = text.to_string();
        draft.scale = text.trim().parse().unwrap_or(0);
    }

    /// Whether the draft's scale is one the kind may be drawn at, and a confirmed one when it is
    /// unusual: the window saves a new project only then.
    pub(crate) fn draft_scale_ready(&self) -> bool {
        match self.draft.kind.check_scale(self.draft.scale) {
            Ok(ScaleClass::Usual) => true,
            Ok(ScaleClass::Unusual) => self.draft.accept_unusual_scale,
            Err(_) => false,
        }
    }

    /// Whether the draft's scale needs the confirmation that has not been given yet.
    pub(crate) fn draft_scale_unconfirmed(&self) -> bool {
        matches!(
            self.draft.kind.check_scale(self.draft.scale),
            Ok(ScaleClass::Unusual)
        ) && !self.draft.accept_unusual_scale
    }

    pub(crate) fn draft_mut(&mut self) -> &mut Draft {
        &mut self.draft
    }

    /// Writes a new project with the draft's kind, scale and title around `area`.
    pub(crate) fn create_project(&mut self, area: &MapArea) -> Result<(), String> {
        let lang = &self.lang;
        // A folder that exists may be in use by a terminal; a new one cannot be.
        let _lock = if self.dir.is_dir() {
            Some(acquire(&self.dir, Who::Page).map_err(|e| crate::errors::message(&e, lang))?)
        } else {
            None
        };
        let draft = &self.draft;
        // The unusual scale was confirmed in the window (a box, as on the area page); asking again
        // here would be a second question. Without it the refusal is the notice of the page, not
        // the command-line wording of the library error.
        if self.draft_scale_unconfirmed() {
            let range = draft.kind.scale_range();
            return Err(TEXTS.text(
                lang,
                "page-scale-unusual-notice",
                &[
                    ("min", v(*range.start())),
                    ("max", v(*range.end())),
                    ("usual", v(usual_scales_text(draft.kind.name()))),
                ],
            ));
        }
        let title = Some(draft.title.trim().to_string()).filter(|t| !t.is_empty());
        let today = chrono::Local::now().date_naive();
        init_project_for_sport(
            &self.dir,
            area,
            draft.kind,
            draft.sport,
            Some(draft.scale),
            draft.accept_unusual_scale,
            today,
            title,
            Some(self.content.clone()).filter(|c| *c != ContentSettings::default()),
        )
        .map_err(|e| crate::errors::message(&e, lang))?;
        crate::text::keep_map_language(&self.dir);
        let lang = self.lang.clone();
        self.write_terrain()
            .map_err(|e| crate::errors::message(&e, &lang))?;
        self.seen = project_revision(&self.dir);
        Ok(())
    }

    /// The terrain settings as the window edits them.
    pub(crate) fn terrain(&self) -> Terrain {
        self.terrain
    }

    pub(crate) fn terrain_mut(&mut self) -> &mut Terrain {
        &mut self.terrain
    }

    /// Whether the edited terrain settings differ from the ones in the file.
    pub(crate) fn terrain_changed(&self) -> bool {
        self.terrain != self.stored_terrain
    }

    /// Writes the edited terrain settings that differ from the stored ones.
    fn write_terrain(&mut self) -> Result<(), ProjectError> {
        let (mut new, old) = (self.terrain, self.stored_terrain);
        // A choice made for a sprint map is hidden on another kind: drop it, do not refuse.
        if new.photo != old.photo && new.photo.check(self.map_kind()).is_err() {
            new.photo = old.photo;
            self.terrain.photo = old.photo;
        }
        if new.contour != old.contour {
            set_contour_interval(&self.dir, new.contour)?;
        }
        if new.steep != old.steep {
            set_steep_slope(&self.dir, new.steep)?;
        }
        if new.face != old.face {
            set_face_slope(&self.dir, new.face)?;
        }
        if new.open_sources != old.open_sources {
            set_open_sources_only(&self.dir, new.open_sources)?;
        }
        if new.photo != old.photo {
            set_photo_vegetation(&self.dir, new.photo)?;
        }
        self.stored_terrain = new;
        if self.frames != self.stored_frames {
            set_paper_frames(&self.dir, &self.frames)?;
            self.stored_frames = self.frames.clone();
        }
        if self.content != self.stored_content {
            // The default is the absence of the table, as `freemapper content` leaves it.
            let content = Some(self.content.clone()).filter(|c| *c != ContentSettings::default());
            set_content(&self.dir, content)?;
            self.stored_content = self.content.clone();
        }
        Ok(())
    }

    /// What goes onto the map, as the window edits it.
    pub(crate) fn content(&self) -> &ContentSettings {
        &self.content
    }

    pub(crate) fn content_mut(&mut self) -> &mut ContentSettings {
        &mut self.content
    }

    /// Whether the terrain settings or the content settings differ from the ones in the file.
    pub(crate) fn settings_changed(&self) -> bool {
        self.terrain_changed()
            || self.content != self.stored_content
            || self.frames != self.stored_frames
    }

    /// The kept paper frames, in the order they were kept.
    pub(crate) fn frames(&self) -> &[PaperFrame] {
        &self.frames
    }

    pub(crate) fn keep_frame(&mut self, frame: PaperFrame) {
        self.frames.push(frame);
    }

    /// Takes the kept frame at `index` away; a number past the end changes nothing.
    pub(crate) fn remove_frame(&mut self, index: usize) {
        if index < self.frames.len() {
            self.frames.remove(index);
        }
    }

    /// The scale a frame is drawn at: the one of the saved project, or of a new one.
    pub(crate) fn scale(&self) -> u32 {
        ProjectFile::load(&self.dir).map_or(self.draft.scale, |p| p.scale_denominator)
    }

    /// The folder lock for a write into the project, or why nothing may be written.
    fn lock_for_writing(&mut self) -> Result<impl Drop + use<>, String> {
        if !self.dir.join("freemapper.toml").exists() {
            return Err(TEXTS.text(&self.lang, "cli-run-no-project", &[]));
        }
        if self.hub.running_for(&self.dir) {
            return Err(TEXTS.text(&self.lang, "cli-save-running", &[]));
        }
        let lock =
            acquire(&self.dir, Who::Page).map_err(|e| crate::errors::message(&e, &self.lang))?;
        // Another program wrote the file since the window read it: write nothing, take over what
        // the user has not touched, and wait for a deliberate save. The check comes under the
        // folder lock, so no run of this program writes in between.
        let current = project_revision(&self.dir);
        if current != self.seen {
            self.seen = current;
            self.conflict = true;
            self.reload();
            return Err(TEXTS.text(&self.lang, "page-save-stale", &[]));
        }
        Ok(lock)
    }

    /// Writes the kept frames alone, at once, as the page does for a saved project. Area and
    /// settings stay as the file has them, and a pending change from outside stays pending.
    pub(crate) fn save_frames(&mut self) -> Result<(), String> {
        let _lock = self.lock_for_writing()?;
        set_paper_frames(&self.dir, &self.frames)
            .map_err(|e| crate::errors::message(&e, &self.lang))?;
        self.stored_frames = self.frames.clone();
        self.seen = project_revision(&self.dir);
        Ok(())
    }

    /// Writes `area`, when there is one, and the edited settings and frames into the project.
    /// Refused while a run goes on, while another program holds the folder, and when the file
    /// changed since it was read; the refusal is a text for the user.
    pub(crate) fn save(&mut self, area: Option<&MapArea>) -> Result<Saved, String> {
        let _lock = self.lock_for_writing()?;
        // Check everything before writing any, so that a refusal leaves the file as it was.
        let t = self.terrain;
        let valid = t
            .contour
            .map_or(Ok(()), check_contour_interval)
            .and(t.steep.map_or(Ok(()), check_steep_slope))
            .and(t.face.map_or(Ok(()), check_face_slope))
            .and(check_paper_frames(&self.frames));
        valid.map_err(|e| crate::errors::message(&e, &self.lang))?;
        let mut saved = Saved {
            frames_changed: self.frames != self.stored_frames,
            ..Saved::default()
        };
        if let Some(area) = area {
            let written = set_map_area_with_content(&self.dir, area, None)
                .map_err(|e| crate::errors::message(&e, &self.lang))?;
            saved.zone_changed = written.zone_changed;
            saved.provider_changed = written.provider_changed;
        }
        self.write_terrain()
            .map_err(|e| crate::errors::message(&e, &self.lang))?;
        self.seen = project_revision(&self.dir);
        self.conflict = false;
        Ok(saved)
    }

    /// Takes the file's settings and frames wherever the user has not changed them here.
    fn reload(&mut self) {
        let Ok(project) = ProjectFile::load(&self.dir) else {
            return;
        };
        let terrain = Terrain::stored(&self.dir);
        if self.terrain == self.stored_terrain {
            self.terrain = terrain;
        }
        self.stored_terrain = terrain;
        let content = project.content.unwrap_or_default();
        if self.content == self.stored_content {
            self.content = content.clone();
        }
        self.stored_content = content;
        if self.frames == self.stored_frames {
            self.frames = project.paper_frames.clone();
        }
        self.stored_frames = project.paper_frames;
    }

    /// Takes the file as it is now: after a run of this window wrote it, or once it can be read
    /// again. Edited values stay, and a pending change from outside stays pending.
    fn take_file(&mut self) {
        self.seen = project_revision(&self.dir);
        self.reload();
    }

    /// Whether a change from outside still waits for the user's own save.
    pub(crate) fn conflict(&self) -> bool {
        self.conflict
    }

    /// `save` of the settings alone; says whether the frames changed.
    #[cfg(test)]
    pub(crate) fn save_terrain(&mut self) -> Result<bool, String> {
        self.save(None).map(|saved| saved.frames_changed)
    }

    /// What `area` would mean for the project, with its buffer.
    pub(crate) fn check_area(&self, area: &MapArea) -> AreaCheck {
        let none = |problem: String| AreaCheck {
            width_m: 0.0,
            height_m: 0.0,
            tiles: Vec::new(),
            outlines: Vec::new(),
            megabytes: 0.0,
            problem: Some(problem),
            items: Vec::new(),
            disk: None,
            no_room: None,
            disk_stops: false,
        };
        // A folder without a project: the kind a new one would get, and its buffer.
        let (kind, buffer_m) = if self.dir.join("freemapper.toml").exists() {
            match ProjectFile::load(&self.dir) {
                Ok(project) => (project.map_kind, project.buffer_m),
                Err(e) => return none(crate::errors::message(&e, &self.lang)),
            }
        } else {
            (self.draft.kind, self.draft.kind.default_buffer_m())
        };
        let today = chrono::Local::now().date_naive();
        let mut preview = preview_area(
            area,
            buffer_m,
            &self.cache,
            today,
            self.terrain.open_sources,
        );
        let photo = self.terrain.photo;
        if photo != PhotoVegetation::Off && photo.check(kind).is_ok() {
            add_photo_model(&mut preview.estimate, &self.cache);
        }
        let problem = if preview.outside_coverage {
            Some(ProjectError::OutsideCoverage)
        } else if preview.too_large {
            Some(ProjectError::AreaTooLarge {
                width_m: preview.width_m,
                height_m: preview.height_m,
            })
        } else {
            None
        };
        // An area that cannot be used lists no download, as on the page.
        let estimate = problem
            .is_none()
            .then(|| estimate_json(&preview.estimate, &self.cache, &self.dir, &self.lang));
        let items = estimate
            .as_ref()
            .and_then(|e| e["items"].as_array())
            .into_iter()
            .flatten()
            .map(|item| DownloadItem {
                what: item["what"].as_str().unwrap_or_default().to_string(),
                megabytes: item["megabytes"].as_f64().unwrap_or(0.0),
                cached: item["cached"] == true,
                fits: item["fits"] != false,
            })
            .collect();
        let (disk, no_room) = estimate
            .as_ref()
            .map_or((None, None), |e| disk_texts(&e["disk"], &self.lang));
        AreaCheck {
            items,
            disk,
            no_room,
            disk_stops: estimate
                .as_ref()
                .is_some_and(|e| e["disk"]["stops"] == true),
            width_m: preview.width_m,
            height_m: preview.height_m,
            tiles: preview.tiles.iter().map(|t| t.name.clone()).collect(),
            outlines: preview
                .tiles
                .iter()
                .map(|t| t.corners.map(|c| (c.lon, c.lat)))
                .collect(),
            megabytes: preview.estimate.total_megabytes,
            problem: problem.map(|e| crate::errors::message(&e, &self.lang)),
        }
    }

    /// `save` with an area.
    #[cfg(test)]
    pub(crate) fn save_area(&mut self, area: &MapArea) -> Result<Saved, String> {
        self.save(Some(area))
    }

    /// The views of the training map, as the window edits them.
    pub(crate) fn views_mut(&mut self) -> &mut ViewChoice {
        &mut self.views
    }

    /// Whether the map is a forest map (a new project: the kind it would get).
    pub(crate) fn is_forest(&self) -> bool {
        self.map_kind() == MapKind::Forest
    }

    /// The kind of the saved project, or the one a new project would get.
    fn map_kind(&self) -> MapKind {
        ProjectFile::load(&self.dir).map_or(self.draft.kind, |p| p.map_kind)
    }

    /// The options of the run panel, as the window edits them.
    pub(crate) fn options_mut(&mut self) -> &mut RunOptions {
        &mut self.options
    }

    /// The run of this folder, as last polled.
    pub(crate) fn job(&self) -> Option<&JobStatus> {
        self.job.as_ref()
    }

    /// The progress lines of the run so far.
    pub(crate) fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Starts a run with the chosen options; the refusal is a text for the user.
    pub(crate) fn start(&mut self) -> Result<Started, String> {
        if !self.dir.join("freemapper.toml").exists() {
            return Err(TEXTS.text(&self.lang, "cli-run-no-project", &[]));
        }
        let mut options = self.options.clone();
        // `force` replaces an existing map; without one there is nothing to replace.
        let force_ignored = options.force && !map_path(&self.dir).exists();
        if force_ignored {
            options.force = false;
        }
        options.training_views = if options.training {
            crate::pipeline::parse_views(&self.views.texts(self.is_forest()), &self.lang)?
        } else {
            Vec::new()
        };
        if !options.offline {
            self.check_disk()?;
        }
        // Held for as long as the run goes on, also against a terminal or an agent.
        let lock =
            acquire(&self.dir, Who::Page).map_err(|e| crate::errors::message(&e, &self.lang))?;
        let id = self.hub.register(&self.dir)?;
        let (hub, dir, cache) = (Arc::clone(&self.hub), self.dir.clone(), self.cache.clone());
        let (runner, job_id) = (Arc::clone(&self.runner), id.clone());
        std::thread::spawn(move || {
            hub.run_registered(
                &job_id,
                Box::new(move |control, progress| {
                    let _lock = lock;
                    runner
                        .run(&dir, &options, &cache, control, progress)
                        .map_err(|e| describe(e.as_ref()))
                }),
            );
        });
        self.job_id = Some(id);
        self.since = 0;
        self.lines.clear();
        self.poll();
        Ok(Started { force_ignored })
    }

    /// The engine checks the disk again before it downloads; this answers before the job exists.
    fn check_disk(&self) -> Result<(), String> {
        let project =
            ProjectFile::load(&self.dir).map_err(|e| crate::errors::message(&e, &self.lang))?;
        let Ok(area) = project.area() else {
            return Ok(()); // the run itself reports a broken area
        };
        let today = chrono::Local::now().date_naive();
        let mut preview = preview_area(
            &area,
            project.buffer_m,
            &self.cache,
            today,
            project.open_sources_only,
        );
        if project.wants_photo_model() {
            add_photo_model(&mut preview.estimate, &self.cache);
        }
        let estimate = estimate_json(&preview.estimate, &self.cache, &self.dir, &self.lang);
        if estimate["disk"]["stops"] != true {
            return Ok(());
        }
        let messages: Vec<&str> = estimate["disk"]["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .collect();
        Err(TEXTS.text(
            &self.lang,
            "cli-run-disk-stops",
            &[("messages", v(messages.join("; ")))],
        ))
    }

    /// Asks the running run to stop; it ends at the next point it looks at the flag.
    pub(crate) fn cancel(&mut self) {
        if let Some(id) = &self.job_id {
            self.hub.cancel(id);
        }
    }

    /// Takes over what the run reported since the last call.
    pub(crate) fn poll(&mut self) {
        let Some(id) = &self.job_id else { return };
        if let Some(status) = self.hub.status(id, self.since) {
            self.since = status.next;
            self.lines.extend(status.lines.iter().cloned());
            self.job = Some(status);
        }
    }
}

/// What a click or a drag on the map does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tool {
    Move,
    Rectangle,
    Polygon,
}

/// The window: the model and what only the drawing needs.
/// A newer version that an earlier check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UpdateNotice {
    pub(crate) version: String,
    /// The link to its release notes, only when it is one of GitHub's.
    pub(crate) notes: Option<String>,
}

/// The notice for what the record of the update check holds.
pub(crate) fn update_notice_of<V: std::fmt::Display>(
    found: Option<(V, String)>,
) -> Option<UpdateNotice> {
    found.map(|(version, notes)| UpdateNotice {
        version: version.to_string(),
        notes: Some(notes).filter(|n| n.starts_with("https://github.com/")),
    })
}

/// What the live preview of the window knows: what it asked for, and what came back.
#[derive(Default)]
struct LiveState {
    asked: Option<ContentSettings>,
    shown: Option<(ContentSettings, Arc<crate::gui_tiles::Picture>)>,
    refusal: Option<String>,
}

/// The paper frame being placed on the map: chosen in the panel, moved with the pointer.
struct Placing {
    format: Option<PaperFormat>,
    orientation: Orientation,
    /// Where the frame is (lon, lat); none while no format is chosen.
    centre: Option<(f64, f64)>,
    /// The pointer holds the frame.
    grab: Option<FrameGrab>,
}

/// The size of the preview picture on the panel: as large as 420 by 560 allows, in its own shape.
fn preview_box(width: u32, height: u32) -> (f32, f32) {
    let ratio = height as f32 / width as f32;
    let wide = 420.0_f32.min(560.0 / ratio);
    (wide, wide * ratio)
}

/// Where a text of `width` starts so that `x` is its middle.
fn left_of_centred(x: f32, width: f32) -> f32 {
    x - width / 2.0
}

/// Where the name of a region goes on the screen: the middle of the area it spans, and only
/// where that is wide enough to hold the name.
fn label_spot(west_east: (f32, f32), north_south: (f32, f32), width: f32) -> Option<(f32, f32)> {
    (width <= west_east.1 - west_east.0).then(|| {
        (
            left_of_centred((west_east.0 + west_east.1) / 2.0, width),
            (north_south.0 + north_south.1) / 2.0,
        )
    })
}

/// Characters of a log line that surely fit the box, for the slider's range.
const LOG_COLUMNS: usize = 45;

pub(crate) struct Window {
    model: Model,
    opener: Arc<dyn FolderOpener>,
    links: Arc<dyn LinkOpener>,
    /// The way to Gratic (ADR 0301), and what is to be said when a transfer did not start.
    gratic: Arc<Gratic>,
    gratic_refusal: Option<String>,
    /// Whether the map can hold data with a restriction on publication, for the open dialog.
    gratic_restricted: bool,
    summary: Result<Option<Summary>, String>,
    /// Said by the last start or by the file manager; shown under the buttons.
    notice: Option<String>,
    cancelling: bool,
    was_running: bool,
    /// The control that gets the keyboard focus in the next frame: a run starts or ends.
    focus: Option<Focus>,
    /// Lets the redraw timer of a run stop.
    ticker: Option<Arc<AtomicBool>>,
    map: MapState,
    /// The tiles of each layer: OpenStreetMap first, then the aerial photos, each started when
    /// first chosen.
    bases: Vec<Option<Basemap>>,
    /// The aerial photos the map can show, and how a source for one is made.
    layers: Vec<AerialLayer>,
    aerial_source: SourceMaker,
    /// The layer shown: 0 is OpenStreetMap, n the aerial photo `layers[n - 1]`.
    layer: usize,
    /// What freemapper covers (ADR 0243), once the thread that makes it is done.
    outlines: Arc<OnceLock<&'static Outlines>>,
    show_coverage: bool,
    /// The outlines are made once the window can be woken: only the real window asks for them.
    load_coverage: bool,
    /// What a tile that arrives does, for the layers started later.
    on_arrival: Option<Arc<dyn Fn() + Send + Sync>>,
    /// What a click or a drag on the map does.
    tool: Tool,
    finder: Arc<dyn PlaceFinder>,
    /// The text of the place search, its hits, and whether a search has answered yet.
    query: String,
    hits: Vec<PlaceHit>,
    searched: bool,
    search_rx: Option<mpsc::Receiver<Result<Vec<PlaceHit>, String>>>,
    lookup_rx: Option<mpsc::Receiver<Result<MapArea, String>>>,
    /// The size of the map as last drawn.
    viewport: (f64, f64),
    /// Wakes the window when a search or a tile has answered.
    redraw: Arc<dyn Fn() + Send + Sync>,
    /// The chosen rectangle as an area, with what it would mean for the project.
    chosen: Option<(MapArea, AreaCheck)>,
    /// What saving the area said: the text, or the refusal.
    area_notice: Option<Result<String, String>>,
    /// Makes the map's drawing area draw again: counts what changed on the map.
    revision: u64,
    /// Tiles that arrived, counted by the loading threads, and how many of them the window saw.
    arrived: Arc<AtomicU64>,
    seen: u64,
    /// The loading threads know whom to wake.
    attached: bool,
    last_wheel: Duration,
    placing: Placing,
    /// Whether long lines of the run's log wrap; else the log scrolls sideways.
    log_wrap: bool,
    /// The first character shown of each line while the log does not wrap.
    log_column: usize,
    update: Option<UpdateNotice>,
    /// The update dialog (ADR 0239), and whether it was opened.
    session: Option<Arc<UpdateSession>>,
    update_asked: bool,
    /// The picture of the map objects that the last export wrote.
    preview: Preview,
    /// "Clear" took the saved area off the map: there is no area to run with.
    cleared: bool,
    /// A text field had the focus in the last frame: it keeps Esc and Backspace.
    typing: bool,
    /// Why the last search or the last place did not come.
    search_error: Option<String>,
    /// The names of the places that were picked, by their id.
    place_names: Vec<(String, String)>,
    /// What the saved area needs: shown while no other one is chosen.
    saved_check: Option<(MapArea, AreaCheck)>,
    /// The preview with content settings that are not saved yet, and its state.
    live: crate::gui_live::LiveWorker,
    live_state: LiveState,
}

impl Window {
    pub(crate) fn new(
        model: Model,
        opener: Arc<dyn FolderOpener>,
        tiles: Arc<dyn TileSource>,
        finder: Arc<dyn PlaceFinder>,
    ) -> Self {
        let summary = model.project();
        let area = model.saved_area();
        let saved = area.as_ref().map(box_of);
        // The saved area fills about two thirds of a first guess of the map's size.
        let view = saved.map_or_else(
            || View::at(13.4, 52.52, 9),
            |bounds| View::fit(bounds, (380.0, 380.0)),
        );
        let live = {
            let (hub, dir) = (Arc::clone(&model.hub), model.dir.clone());
            crate::gui_live::LiveWorker::real(
                model.dir.clone(),
                model.lang.clone(),
                Arc::new(move || hub.running_for(&dir)),
            )
        };
        let mut window = Self {
            live,
            cleared: false,
            typing: false,
            search_error: None,
            place_names: Vec::new(),
            saved_check: None,
            live_state: LiveState::default(),
            preview: gui_preview::load(&model.dir),
            model,
            opener,
            links: Arc::new(RealLinkOpener),
            gratic: Arc::new(Gratic::real()),
            gratic_refusal: None,
            gratic_restricted: false,
            summary,
            notice: None,
            cancelling: false,
            was_running: false,
            focus: None,
            ticker: None,
            map: {
                let mut map = MapState::new(view, saved);
                map.set_saved(area.as_ref());
                map
            },
            bases: vec![Some(Basemap::new(tiles))],
            layers: Vec::new(),
            aerial_source: Arc::new(|_| unreachable!("no aerial layer is offered")),
            layer: 0,
            on_arrival: None,
            tool: Tool::Move,
            finder,
            query: String::new(),
            hits: Vec::new(),
            searched: false,
            search_rx: None,
            lookup_rx: None,
            viewport: (700.0, 600.0),
            redraw: Arc::new(|| {}),
            chosen: None,
            area_notice: None,
            revision: 1,
            arrived: Arc::new(AtomicU64::new(0)),
            seen: 0,
            attached: false,
            last_wheel: Duration::ZERO,
            log_wrap: true,
            log_column: 0,
            outlines: Arc::default(),
            show_coverage: true,
            load_coverage: false,
            update: None,
            session: None,
            update_asked: false,
            placing: Placing {
                format: None,
                orientation: Orientation::Landscape,
                centre: None,
                grab: None,
            },
        };
        window.check_saved();
        window
    }

    /// Offers the aerial photos `layers` besides OpenStreetMap; `source` makes the tiles of one.
    /// Replaces how links are opened; tests pass a stand-in.
    #[cfg(test)]
    pub(crate) fn with_links(mut self, links: Arc<dyn LinkOpener>) -> Self {
        self.links = links;
        self
    }

    /// The button that sends the map to Gratic, once there is a map.
    fn gratic_button(&mut self, ui: &mut Ui<'_>) {
        if !map_path(&self.model.dir).exists() {
            return;
        }
        let status = self.gratic.status();
        let failed = self.gratic_refusal.is_some() || matches!(status, Some(Status::Failed(_)));
        let label = self.text(if failed {
            "page-gratic-retry"
        } else {
            "page-gratic-open"
        });
        let busy = self.running() || matches!(status, Some(Status::Waiting | Status::Sending));
        if ui.button(label).disabled(busy).clicked() {
            self.gratic_restricted = ProjectFile::load(&self.model.dir)
                .is_ok_and(|project| map_may_hold_restricted_data(&self.model.dir, &project));
            ui.open_dialog("gratic");
        }
    }

    /// How the transfer to Gratic goes.
    fn gratic_view(&mut self, ui: &mut Ui<'_>) {
        if let Some(refusal) = &self.gratic_refusal {
            ui.alert(refusal).danger();
            return;
        }
        match self.gratic.status() {
            Some(Status::Waiting) => {
                ui.row().gap(8).children(|ui| {
                    ui.text(self.text("page-gratic-waiting"));
                    if ui.button(self.text("page-run-cancel")).clicked() {
                        self.gratic.cancel();
                    }
                });
            }
            Some(Status::Sending) => {
                ui.text(self.text("page-gratic-sending"));
            }
            Some(Status::Done(note)) => {
                let mut text = self.text("page-gratic-done").to_string();
                if let Some(note) = note {
                    text = format!("{text} {note}");
                }
                ui.alert(text);
            }
            Some(Status::Failed(message)) => {
                ui.alert(message).danger();
            }
            Some(Status::Cancelled) | None => {}
        }
    }

    /// Says what will be sent, and warns when the map can hold restricted data.
    fn gratic_dialog(&mut self, ui: &mut Ui<'_>) {
        let (mut go, mut close) = (false, false);
        ui.dialog("gratic")
            .title(self.text("page-gratic-title"))
            .children(|ui| {
                ui.column().gap(12).w(420).children(|ui| {
                    ui.text(self.text("page-gratic-text")).w_fill();
                    if self.gratic_restricted {
                        ui.alert(self.text("page-gratic-restricted")).warning();
                    }
                    ui.row().gap(8).children(|ui| {
                        close = ui.button(self.text("page-run-cancel")).clicked();
                        go = ui
                            .button(self.text("page-gratic-continue"))
                            .primary()
                            .clicked();
                    });
                });
            });
        if go || close {
            ui.close_dialog("gratic");
        }
        if go {
            self.start_gratic();
        }
    }

    /// Starts the transfer and opens Gratic in the browser. The link is a secret: when it cannot
    /// be opened, the transfer ends and the link is not shown.
    fn start_gratic(&mut self) {
        let started =
            self.gratic
                .start(&self.model.dir, &self.model.lang, Arc::clone(&self.redraw));
        self.gratic_refusal = match started {
            Ok(link) if safe_link(&link) && self.links.open(&link).is_ok() => None,
            Ok(_) => {
                self.gratic.cancel();
                Some(self.text("page-gratic-no-browser"))
            }
            Err(refusal) => Some(refusal),
        };
    }

    /// Opens a link in the browser. A link that is not a plain `https` address is not passed on,
    /// and one the system cannot open is shown, so that it can be copied.
    fn open_link(&mut self, url: &str) {
        if !safe_link(url) || self.links.open(url).is_err() {
            self.notice = Some(url.to_string());
        }
    }

    pub(crate) fn with_coverage(mut self) -> Self {
        self.load_coverage = true;
        self
    }

    pub(crate) fn with_aerial(mut self, layers: Vec<AerialLayer>, source: SourceMaker) -> Self {
        self.bases.resize_with(layers.len() + 1, || None);
        self.layers = layers;
        self.aerial_source = source;
        self
    }

    /// The names of the layers to choose from, OpenStreetMap first.
    fn layer_names(&self) -> Vec<String> {
        let mut names = vec![self.text("page-layer-osm")];
        names.extend(self.layers.iter().map(|l| l.name.clone()));
        names
    }

    /// The credit of the layer shown.
    fn attribution(&self) -> String {
        match self.layer.checked_sub(1).and_then(|i| self.layers.get(i)) {
            Some(layer) => {
                use chrono::Datelike as _;
                crate::gui_aerial::attribution(&layer.preview, chrono::Local::now().year())
            }
            None => "© OpenStreetMap contributors".to_string(),
        }
    }

    /// Shows layer `index` (0 is OpenStreetMap). Its tiles are asked for from now on, and not
    /// before; a number that is no layer changes nothing.
    fn select_layer(&mut self, index: usize) {
        if index > self.layers.len() {
            return;
        }
        if self.bases[index].is_none() {
            let preview = &self.layers[index - 1].preview;
            let base = Basemap::new((self.aerial_source)(preview));
            if let Some(on_arrival) = &self.on_arrival {
                base.on_arrival(Arc::clone(on_arrival));
            }
            self.bases[index] = Some(base);
        }
        self.layer = index;
        self.map
            .set_max_zoom(if index == 0 { OSM_MAX_ZOOM } else { MAX_ZOOM });
        self.revision += 1;
    }

    /// The tiles of the layer shown.
    fn basemap(&self) -> &Basemap {
        self.bases[self.layer]
            .as_ref()
            .expect("the layer shown has its tiles")
    }

    /// Reads the stored preview again: after a run, or after the project changed.
    fn reload_preview(&mut self) {
        self.preview = gui_preview::load(&self.model.dir);
        self.live_state = LiveState::default();
        self.revision += 1;
    }

    /// Uses another worker for the live preview.
    #[cfg(test)]
    pub(crate) fn with_live(mut self, live: crate::gui_live::LiveWorker) -> Self {
        self.live = live;
        self
    }

    /// The content settings the live preview is wanted for: when the stored preview fits the
    /// project, no run goes on, and the settings on the screen are not the ones it shows.
    fn wants_live(&self) -> Option<ContentSettings> {
        match &self.preview {
            Preview::Stored {
                fresh: true,
                content,
                ..
            } if !self.running()
                && self.chosen.is_none()
                && !self.cleared
                && self.model.content() != content =>
            {
                Some(self.model.content().clone())
            }
            _ => None,
        }
    }

    /// Takes in what the live worker answered, and asks for the settings on the screen when
    /// they are new.
    fn update_live(&mut self) {
        match self.live.newest() {
            Some(crate::gui_live::Answer::Image { content, picture }) => {
                if self.live_state.asked.as_ref() == Some(&content) {
                    self.live_state.refusal = None;
                }
                self.live_state.shown = Some((content, picture));
                self.revision += 1;
            }
            Some(crate::gui_live::Answer::Refused(why)) => {
                self.live_state.refusal = Some(why);
                self.revision += 1;
            }
            None => {}
        }
        match self.wants_live() {
            Some(content) => {
                if self.live_state.asked.as_ref() != Some(&content) {
                    self.live.ask(content.clone());
                    self.live_state.asked = Some(content);
                    self.live_state.refusal = None;
                    self.revision += 1;
                    (self.redraw)();
                }
            }
            None => self.live_state = LiveState::default(),
        }
    }

    /// Whether the live preview is asked for and not here yet.
    fn live_computing(&self) -> bool {
        let state = &self.live_state;
        state.asked.is_some()
            && state.refusal.is_none()
            && state.shown.as_ref().map(|(content, _)| content) != state.asked.as_ref()
    }

    /// The picture to show: the live preview when it is wanted and one has come, else the stored
    /// one.
    fn preview_picture(&self) -> Option<Arc<crate::gui_tiles::Picture>> {
        if self.wants_live().is_some()
            && let Some((_, picture)) = &self.live_state.shown
        {
            return Some(Arc::clone(picture));
        }
        match &self.preview {
            Preview::Stored { picture, .. } => Some(Arc::clone(picture)),
            Preview::None => None,
        }
    }

    /// What to say about the preview: whether it is there, whether it still fits, and whether it
    /// shows settings that are not saved.
    fn preview_text(&self) -> String {
        // The picture is of the saved area: a chosen one that is not saved yet has none.
        if matches!(self.preview, Preview::Stored { .. })
            && self
                .chosen
                .as_ref()
                .is_some_and(|(area, _)| self.model.saved_area().as_ref() != Some(area))
        {
            return self.text("page-preview-area-unsaved");
        }
        if let Preview::Stored { fresh: true, .. } = &self.preview {
            if self.running() {
                return self.text("page-preview-run");
            }
            if let Some(wanted) = self.wants_live() {
                if let Some(why) = &self.live_state.refusal {
                    return why.clone();
                }
                return match &self.live_state.shown {
                    Some((content, _)) if *content == wanted => {
                        self.text(if wanted == self.model.stored_content {
                            "page-preview-live-saved"
                        } else {
                            "page-preview-live"
                        })
                    }
                    _ => self.text("page-preview-computing"),
                };
            }
        }
        self.text(match &self.preview {
            Preview::Stored { fresh: true, .. } => "page-preview-stored",
            Preview::Stored { fresh: false, .. } => "page-preview-stale",
            Preview::None if map_path(&self.model.dir).exists() => "page-preview-later",
            Preview::None => "page-preview-none",
        })
    }

    /// Where the chosen area comes from: a place of OpenStreetMap, by name when the search still
    /// lists it, or drawn by hand.
    fn source_text(&self, area: &MapArea) -> String {
        let Some(id) = &area.source_id else {
            return self.text("page-source-drawn");
        };
        let name = self
            .place_names
            .iter()
            .find(|(picked, _)| picked == id)
            .map_or(id.as_str(), |(_, name)| name.as_str());
        TEXTS.text(&self.model.lang, "page-source-osm", &[("name", v(name))])
    }

    /// The preview section of the panel: what it is, and the picture.
    fn preview_section(&mut self, ui: &mut Ui<'_>) {
        // Open at the start, like on the page; a click closes it to save room.
        let title = self.text("page-preview-heading");
        ui.collapsible(title).default_open(true).children(|ui| {
            ui.text(self.preview_text()).muted().text_sm();
            if let Some(picture) = self.preview_picture() {
                let (width, height) = preview_box(picture.width, picture.height);
                ui.custom_area(1, Sizing::Fixed(width), Sizing::Fixed(height))
                    .revision(self.revision)
                    .aria_label(self.text("page-preview-alt"));
                if ui.button(self.text("page-preview-open")).clicked() {
                    self.open_preview();
                }
            }
        });
    }

    /// Opens the stored map preview full size in the program the system uses for pictures. Does
    /// nothing while there is no stored picture.
    fn open_preview(&mut self) {
        let path = freemapper::project::map_preview_path(&self.model.dir);
        if !path.exists() {
            return;
        }
        if let Err(message) = self.opener.open(&path, &self.model.lang) {
            self.notice = Some(TEXTS.text(
                &self.model.lang,
                "page-open-failed",
                &[
                    ("message", v(message)),
                    ("dir", v(self.model.dir.display())),
                ],
            ));
        }
    }

    /// Tells the window of a newer version; it shows the notice at the top of the panel.
    pub(crate) fn set_update(&mut self, notice: Option<UpdateNotice>) {
        self.update = notice;
        self.revision += 1;
    }

    /// The sentence of the update notice, with the command that updates.
    fn update_text(&self) -> Option<String> {
        let notice = self.update.as_ref()?;
        let said = TEXTS.text(
            &self.model.lang,
            "page-update-available",
            &[("version", v(&notice.version))],
        );
        Some(format!("{said} freemapper update."))
    }

    /// The session whose offer the window shows in its notice and its dialog.
    pub(crate) fn set_session(&mut self, session: Arc<UpdateSession>) {
        self.session = Some(session);
    }

    /// The notice follows the check of this start. A build from source has the dialog only: the
    /// notice names `freemapper update`, which it does not have.
    fn sync_update(&mut self) {
        let Some(offer) = self.session.as_ref().and_then(|s| s.offer()) else {
            return;
        };
        if offer.blocked != Some(Blocked::Source) {
            let notice = update_notice_of(Some((offer.version, offer.notes.unwrap_or_default())));
            if self.update != notice {
                self.set_update(notice);
            }
        }
    }

    /// The dialog that offers the newer version: "update now" installs it and closes the window,
    /// "later" (also Escape) keeps it closed until the next start.
    fn update_dialog(&mut self, ui: &mut Ui<'_>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if session.restart_exe().is_some() {
            ui.quit();
            return;
        }
        let Some(offer) = session.offer().filter(|_| session.asks()) else {
            return;
        };
        if !self.update_asked {
            self.update_asked = true;
            ui.open_dialog("update");
        }
        let installing = session.installing();
        let running = self.running();
        let lang = self.model.lang.clone();
        let title = self.text("page-update-title");
        let versions = TEXTS.text(
            &lang,
            "page-update-offer",
            &[
                ("version", v(&offer.version)),
                ("current", v(env!("CARGO_PKG_VERSION"))),
            ],
        );
        let (mut now, mut later, mut notes) = (false, false, false);
        ui.dialog("update").title(title).children(|ui| {
            ui.column().gap(12).w(420).children(|ui| {
                ui.text(&versions).w_fill();
                match &offer.blocked {
                    Some(why) => {
                        ui.alert(why.text(&lang)).warning();
                    }
                    None => {
                        ui.text(self.text("page-update-restart-note")).w_fill();
                    }
                }
                if installing {
                    ui.text(self.text("page-update-installing")).muted();
                } else if running && offer.blocked.is_none() {
                    ui.text(TEXTS.text(&lang, "cli-update-ui-run-going", &[]))
                        .muted()
                        .w_fill();
                }
                if let Some(error) = session.error() {
                    ui.alert(error).danger();
                }
                if offer.notes.is_some() {
                    let label = self.text("page-update-notes");
                    notes = ui
                        .rich_text(|t| {
                            t.link(&label, 1_u8);
                        })
                        .clicked_key()
                        .is_some();
                }
                ui.row().gap(8).children(|ui| {
                    later = ui
                        .button(self.text("page-update-later"))
                        .disabled(installing)
                        .clicked();
                    if offer.blocked.is_none() {
                        now = ui
                            .button(self.text("page-update-now"))
                            .primary()
                            .disabled(installing || running)
                            .clicked();
                    }
                });
            });
        });
        if notes && let Some(link) = &offer.notes {
            self.open_link(link);
        }
        if now && session.begin(&self.model.hub).is_ok() {
            let hub = Arc::clone(&self.model.hub);
            // The session wakes the window when it is done.
            std::thread::spawn(move || {
                let _ = session.perform(&hub);
            });
        } else if later {
            session.later();
            ui.close_dialog("update");
        } else if !ui.is_dialog_open("update") {
            // Escape or a click beside it: "later", but not in the middle of an install.
            if installing {
                ui.open_dialog("update");
            } else {
                session.later();
            }
        }
    }

    /// Takes the kept frame at `index` away.
    fn delete_frame(&mut self, index: usize) {
        self.model.remove_frame(index);
        self.frames_changed();
    }

    /// A saved project takes its frames at once; a new one gets them with its area.
    fn frames_changed(&mut self) {
        self.revision += 1;
        if !self.model.dir.join("freemapper.toml").exists() {
            return;
        }
        let result = self.model.save_frames();
        if result.is_err() {
            self.show_the_file();
        }
        self.area_notice = Some(result.map(|()| self.text("page-paper-saved")));
    }

    /// After a refusal: another program may have changed what the window shows.
    fn show_the_file(&mut self) {
        self.summary = self.model.project();
        self.reload_preview();
        if self.model.conflict() {
            self.map.set_saved(self.model.saved_area().as_ref());
            self.cleared = false;
        }
        self.check_saved();
    }

    /// Chooses the format of the frame to place; `None` takes the frame from the map. A new frame
    /// starts on the chosen area, or else in the middle of the map.
    fn pick_format(&mut self, format: Option<PaperFormat>) {
        self.placing.format = format;
        self.placing.grab = None;
        if format.is_none() {
            self.placing.centre = None;
        } else if self.placing.centre.is_none() {
            let area = self
                .map
                .chosen()
                .or_else(|| self.described().map(|(area, _)| box_of(area)));
            self.placing.centre = Some(match area {
                Some(b) => ((b.west + b.east) / 2.0, (b.north + b.south) / 2.0),
                None => world_to_lonlat(self.map.view.center, self.map.view.zoom),
            });
            self.show_placed();
        }
        self.revision += 1;
    }

    /// A new frame larger than the view would take every drag: zooms out until there is room
    /// around it.
    fn show_placed(&mut self) {
        let Some(corners) = self.placed_corners() else {
            return;
        };
        let view = self.map.view;
        let (width, height) = self.viewport;
        let inside = corners.iter().all(|&(lon, lat)| {
            let (x, y) = lonlat_to_world(lon, lat, view.zoom);
            (x - view.center.0).abs() <= width / 2.0 && (y - view.center.1).abs() <= height / 2.0
        });
        if inside {
            return;
        }
        let bounds = corners.iter().fold(
            LonLatBox {
                west: corners[0].0,
                east: corners[0].0,
                south: corners[0].1,
                north: corners[0].1,
            },
            |b, &(lon, lat)| LonLatBox {
                west: b.west.min(lon),
                east: b.east.max(lon),
                south: b.south.min(lat),
                north: b.north.max(lat),
            },
        );
        self.map.view = View::fit(bounds, (width * 0.8, height * 0.8));
    }

    /// The frame being placed, as it would be kept.
    fn placed_frame(&self) -> Option<PaperFrame> {
        let (format, (lon, lat)) = (self.placing.format?, self.placing.centre?);
        Some(PaperFrame {
            format,
            orientation: self.placing.orientation,
            lon,
            lat,
        })
    }

    /// The corners of `frame` at the scale of the project.
    fn corners_of(&self, frame: &PaperFrame) -> [(f64, f64); 4] {
        let (w, h) = ground_size_m(frame.format, frame.orientation, self.model.scale());
        frame_corners((frame.lon, frame.lat), w, h)
    }

    fn placed_corners(&self) -> Option<[(f64, f64); 4]> {
        self.placed_frame().map(|frame| self.corners_of(&frame))
    }

    /// What a press at `at` (pixels from the middle of the map) would take of the frame being
    /// placed.
    fn frame_at(&self, at: (f64, f64)) -> Option<FrameGrab> {
        let (frame, corners) = (self.placed_frame()?, self.placed_corners()?);
        FrameGrab::start(&self.map.view, &corners, (frame.lon, frame.lat), at)
    }

    /// A press at `at` (pixels from the middle of the map): whether it took the frame.
    fn frame_press(&mut self, at: (f64, f64)) -> bool {
        self.placing.grab = self.frame_at(at);
        self.placing.grab.is_some()
    }

    /// The pointer over the map: a hand while the map moves, the cross of the drawing tools, and
    /// the four arrows over the frame that can be moved.
    fn map_cursor(
        &self,
        area: &cpui::Response,
        pointer: Option<(f32, f32)>,
    ) -> Option<cpui::CursorIcon> {
        use cpui::CursorIcon;
        if self.map.panning() {
            return Some(CursorIcon::Grabbing);
        }
        if self.placing.grab.is_some() {
            return Some(CursorIcon::Move);
        }
        if !area.hovered() {
            return None;
        }
        if self.tool != Tool::Move {
            return Some(CursorIcon::Crosshair);
        }
        let (x, y) = pointer?;
        let rect = area.rect();
        let at = from_the_middle(&rect, (x, y));
        (!self.running() && self.frame_at(at).is_some()).then_some(CursorIcon::Move)
    }

    /// The pointer moved to `at` while it holds the frame.
    fn frame_drag(&mut self, at: (f64, f64)) {
        if let Some(grab) = self.placing.grab {
            self.placing.centre = Some(grab.centre(&self.map.view, at));
            self.revision += 1;
        }
    }

    fn frame_release(&mut self) {
        self.placing.grab = None;
        self.revision += 1;
    }

    /// Keeps the frame on the map for the next save; the format stays chosen, for another one.
    fn keep_placed(&mut self) {
        if let Some(frame) = self.placed_frame() {
            self.model.keep_frame(frame);
            self.frames_changed();
        }
    }

    /// The area the user has chosen on the map and what it would mean.
    #[cfg(test)]
    pub(crate) fn check(&self) -> Option<&AreaCheck> {
        self.chosen.as_ref().map(|(_, check)| check)
    }

    /// What saving the area said last.
    #[cfg(test)]
    pub(crate) fn area_notice(&self) -> Option<&Result<String, String>> {
        self.area_notice.as_ref()
    }

    /// Looks again at what the saved area needs; the file or the cache may have changed.
    fn check_saved(&mut self) {
        let area = self.model.saved_area().filter(|_| !self.cleared);
        self.saved_check = area.map(|area| {
            let check = self.model.check_area(&area);
            (area, check)
        });
    }

    /// The area the panel and the map describe: the chosen one, else the saved one.
    fn described(&self) -> Option<&(MapArea, AreaCheck)> {
        self.chosen.as_ref().or(self.saved_check.as_ref())
    }

    /// The file that could not be read is repaired: shows it.
    fn read_again(&mut self) {
        self.model.take_file();
        self.summary = self.model.project();
        self.map.set_saved(self.model.saved_area().as_ref());
        self.cleared = false;
        self.area_notice = None;
        self.check_saved();
        self.reload_preview();
    }

    /// The user ended a rectangle on the map.
    fn choose(&mut self, bounds: LonLatBox) {
        let Ok(area) = area_of(bounds) else { return };
        self.tool = Tool::Move;
        self.map.select(bounds);
        self.set_choice(area);
    }

    /// The user closed a polygon on the map.
    fn choose_ring(&mut self, ring: Vec<(f64, f64)>) {
        self.tool = Tool::Move;
        match area_of_ring(&ring) {
            Ok(area) => {
                self.map.select_ring(ring, box_of(&area));
                self.set_choice(area);
            }
            Err(e) => {
                self.area_notice = Some(Err(crate::errors::message(&e, &self.model.lang)));
            }
        }
    }

    /// A place from the search: its outline is the chosen area and the map goes there.
    fn choose_place(&mut self, area: MapArea) {
        let mut ring: Vec<(f64, f64)> = area
            .polygon
            .exterior()
            .coords()
            .map(|c| (c.x, c.y))
            .collect();
        ring.pop(); // the ring comes closed
        let bounds = box_of(&area);
        self.map.select_ring(ring, bounds);
        self.map.view = View::fit(bounds, (self.viewport.0 * 0.7, self.viewport.1 * 0.7));
        self.set_choice(area);
    }

    fn set_choice(&mut self, area: MapArea) {
        let check = self.model.check_area(&area);
        self.chosen = Some((area, check));
        self.cleared = false;
        self.area_notice = None;
        self.revision += 1;
    }

    /// Takes the area off the map, the chosen one and the saved one. The file stays.
    fn clear_choice(&mut self) {
        self.cancel_drawing();
        self.tool = Tool::Move;
        self.map.clear();
        self.cleared = self.map.saved().is_some() || self.cleared;
        self.map.set_saved(None);
        self.chosen = None;
        self.saved_check = None;
        self.area_notice = None;
        self.search_error = None;
    }

    /// A click on the map, in pixels from its middle, with the tool that is on.
    fn map_click(&mut self, at: (f64, f64)) {
        match self.tool {
            Tool::Move => {}
            Tool::Rectangle => {
                if let Some(bounds) = self.map.rectangle_click(at) {
                    self.choose(bounds);
                }
            }
            Tool::Polygon => {
                if let PolygonClick::Closed(ring) = self.map.polygon_click(at) {
                    self.choose_ring(ring);
                }
            }
        }
    }

    /// Searches the places for the text in the search box, in the background.
    fn search(&mut self) {
        let query = self.query.trim().to_string();
        if query.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (finder, redraw) = (Arc::clone(&self.finder), Arc::clone(&self.redraw));
        std::thread::spawn(move || {
            let _ = tx.send(finder.find(&query));
            redraw();
        });
        self.search_rx = Some(rx);
        self.searched = false;
        self.search_error = None;
    }

    /// Takes what the background search and lookup have answered.
    fn poll_places(&mut self) {
        if let Some(rx) = &self.search_rx {
            match rx.try_recv() {
                Ok(answer) => {
                    self.search_rx = None;
                    match answer {
                        Ok(hits) => {
                            self.searched = true;
                            self.hits = hits;
                        }
                        Err(e) => {
                            self.hits.clear();
                            self.search_error = Some(e);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.search_rx = None,
            }
        }
        if let Some(rx) = &self.lookup_rx {
            match rx.try_recv() {
                Ok(answer) => {
                    self.lookup_rx = None;
                    match answer {
                        Ok(area) => self.choose_place(area),
                        Err(e) => self.search_error = Some(e),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.lookup_rx = None,
            }
        }
    }

    /// Takes the place `index` of the hits as the area, in the background.
    fn pick_place(&mut self, index: usize) {
        if self.running() {
            return;
        }
        let Some(hit) = self.hits.get(index).filter(|hit| hit.has_area) else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let (finder, redraw) = (Arc::clone(&self.finder), Arc::clone(&self.redraw));
        let osm_id = hit.osm_id.clone();
        let name = if hit.name.is_empty() {
            &hit.display_name
        } else {
            &hit.name
        };
        self.place_names.push((osm_id.clone(), name.clone()));
        std::thread::spawn(move || {
            let _ = tx.send(finder.area(&osm_id));
            redraw();
        });
        self.lookup_rx = Some(rx);
        self.search_error = None;
    }

    /// Closes the polygon being drawn.
    fn finish_polygon(&mut self) {
        if let Some(ring) = self.map.finish_polygon() {
            self.choose_ring(ring);
        }
    }

    /// Esc: drops what is being drawn.
    fn cancel_drawing(&mut self) {
        self.map.cancel_drawing();
    }

    fn can_save(&self) -> bool {
        if self.running() {
            return false;
        }
        let new_project = !self.model.dir.join("freemapper.toml").exists();
        match &self.chosen {
            // A new project also needs a scale of its kind's range, confirmed when unusual.
            Some((_, check)) => {
                check.problem.is_none() && (!new_project || self.model.draft_scale_ready())
            }
            // Like on the page: a saved project can be saved again, changed or not.
            None => {
                self.model.dir.join("freemapper.toml").exists()
                    && (self
                        .saved_check
                        .as_ref()
                        .is_some_and(|(_, c)| c.problem.is_none())
                        || self.model.settings_changed()
                        || self.model.conflict())
            }
        }
    }

    /// Saves what the screen shows: the chosen area, the settings and the frames. Says whether
    /// that worked.
    fn save(&mut self) -> bool {
        let area = self.chosen.as_ref().map(|(area, _)| area.clone());
        let exists = self.model.dir.join("freemapper.toml").exists();
        if area.is_none() && !self.model.settings_changed() && !self.model.conflict() {
            return true;
        }
        let result = match &area {
            Some(area) if !exists => self.model.create_project(area).map(|()| Saved::default()),
            _ => self.model.save(area.as_ref()),
        };
        let worked = result.is_ok();
        if worked {
            self.chosen = None;
            self.map.saved_now();
            if area.is_some() {
                self.map.set_saved(self.model.saved_area().as_ref());
            }
            self.cleared &= area.is_none();
            self.check_saved();
            self.summary = self.model.project();
            self.reload_preview();
        } else {
            self.show_the_file();
        }
        self.area_notice = Some(result.map(|saved| {
            self.text(if saved.zone_changed {
                "page-zone-changed"
            } else if saved.provider_changed {
                "page-provider-changed"
            } else if area.is_none() && saved.frames_changed {
                "page-paper-saved"
            } else {
                "page-saved"
            })
        }));
        worked
    }

    /// The one save button, and what the last save said.
    fn save_button(&mut self, ui: &mut Ui<'_>) {
        let save = ui
            .button(self.text("page-save"))
            .primary()
            .disabled(!self.can_save());
        if save.clicked() {
            let unchanged =
                self.chosen.is_none() && !self.model.settings_changed() && !self.model.conflict();
            if unchanged {
                // Nothing to write: the file is as the screen shows it.
                self.area_notice = Some(Ok(self.text("page-saved")));
            } else {
                self.save();
            }
        }
        match self.area_notice.clone() {
            Some(Ok(said)) => {
                ui.alert(said);
            }
            Some(Err(refusal)) => {
                ui.alert(crate::select::with_version(&refusal)).danger();
            }
            None => {}
        }
        if map_path(&self.model.dir).exists() {
            ui.text(self.text("page-has-map")).muted().text_sm();
        }
    }

    fn running(&self) -> bool {
        self.model
            .job()
            .is_some_and(|job| job.state == JobState::Running)
    }

    fn text(&self, id: &str) -> String {
        TEXTS.text(&self.model.lang, id, &[])
    }

    fn start(&mut self, waker: &cpui::Waker) {
        // The run reads the file: save first. After a change from outside only the user saves.
        if self.model.conflict() || !self.save() {
            self.notice = Some(self.text("page-save-failed"));
            return;
        }
        match self.model.start() {
            Ok(started) => {
                let _ = started; // `force_ignored` needs no word: the run simply makes the map
                self.notice = None;
                self.cancelling = false;
                self.was_running = true;
                self.focus = Some(Focus::Cancel);
                // The window redraws on events only; while a run goes on it asks for a frame
                // a few times a second to show the new lines.
                let stop = Arc::new(AtomicBool::new(false));
                let (flag, waker) = (Arc::clone(&stop), waker.clone());
                std::thread::spawn(move || {
                    while !flag.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(150));
                        waker.wake();
                    }
                    waker.wake();
                });
                self.ticker = Some(stop);
            }
            Err(refusal) => self.notice = Some(refusal),
        }
    }

    /// Why a run cannot start now, or none when it can: there is no area, it cannot be used, or
    /// its data does not fit on the disk. Other refusals (a bad view, a running job) come with the
    /// start itself.
    fn start_reason(&self) -> Option<String> {
        let Some((_, check)) = self.described() else {
            return Some(self.text("page-why-no-area"));
        };
        check.problem.clone().or_else(|| {
            (check.disk_stops && !self.model.options.offline).then(|| self.text("page-why-disk"))
        })
    }

    /// The panel's options. Disabled while a run goes on.
    fn options(&mut self, ui: &mut Ui<'_>) {
        let running = self.running();
        let labels: Vec<String> = [
            "page-opt-ocad",
            "page-opt-pdf",
            "page-opt-pdf-candidates",
            "page-opt-training",
            "page-opt-scale-bar",
            "page-opt-sources",
            "page-sources-auto",
            "page-sources-full",
            "page-sources-credit-only",
            "page-opt-offline",
            "page-opt-permits",
            "page-opt-force",
        ]
        .iter()
        .map(|id| self.text(id))
        .collect();
        let helps: Vec<String> = [
            "page-help-ocad",
            "page-help-pdf",
            "page-help-training",
            "page-help-scale-bar",
            "page-help-force",
            "page-help-permits",
            "page-views-heading",
            "page-view-no-paths",
            "page-view-brown-only",
            "page-view-no-north-lines",
            "page-view-custom",
            "page-help-views",
            "page-help-views-forest",
        ]
        .iter()
        .map(|id| self.text(id))
        .collect();
        let forest = self.model.is_forest();
        let hints: Vec<String> = option_hints(self.model.options_mut())
            .into_iter()
            .map(|id| self.text(id))
            .collect();
        let o = self.model.options_mut();
        ui.checkbox(&mut o.ocad, &labels[0]).disabled(running);
        ui.text(&helps[0]).muted().text_sm();
        ui.checkbox(&mut o.pdf, &labels[1]).disabled(running);
        ui.text(&helps[1]).muted().text_sm();
        ui.checkbox(&mut o.pdf_candidates, &labels[2])
            .disabled(running);
        ui.checkbox(&mut o.training, &labels[3]).disabled(running);
        ui.text(&helps[2]).muted().text_sm();
        if o.training {
            let views = self.model.views_mut();
            ui.text(&helps[6]).muted();
            // Only forest maps take these two; elsewhere the choice is kept but not shown.
            for (choice, label) in [
                (&mut views.no_paths, &helps[7]),
                (&mut views.brown_only, &helps[8]),
            ] {
                let mut shown = forest && *choice;
                ui.checkbox(&mut shown, label).disabled(running || !forest);
                if forest {
                    *choice = shown;
                }
            }
            ui.checkbox(&mut views.no_north_lines, &helps[9])
                .disabled(running);
            ui.row().gap(8).children(|ui| {
                ui.text(&helps[10]);
                let field = ui
                    .text_input(&mut views.custom)
                    .placeholder("no:505,506")
                    .disabled(running)
                    .response();
                self.typing |= field.focused();
            });
            ui.text(&helps[11]).muted().text_sm();
            if !forest {
                ui.text(&helps[12]).muted().text_sm();
            }
        }
        let o = self.model.options_mut();
        let off = running || !with_pdf(o);
        ui.checkbox(&mut o.pdf_scale_bar, &labels[4]).disabled(off);
        ui.text(&helps[3]).muted().text_sm();
        ui.row().gap(8).children(|ui| {
            ui.text(&labels[5]);
            let choices = [
                (PdfSources::Auto, labels[6].as_str()),
                (PdfSources::Full, labels[7].as_str()),
                (PdfSources::CreditOnly, labels[8].as_str()),
            ];
            ui.select(&mut o.pdf_sources, &choices).disabled(off);
        });
        for hint in &hints {
            ui.text(hint).muted().text_sm();
        }
        ui.checkbox(&mut o.offline, &labels[9]).disabled(running);
        ui.checkbox(&mut o.permits, &labels[10]).disabled(running);
        ui.text(&helps[5]).muted().text_sm();
        if map_path(&self.model.dir).exists() {
            let o = self.model.options_mut();
            ui.checkbox(&mut o.force, &labels[11]).disabled(running);
            ui.text(&helps[4]).muted().text_sm();
        }
    }

    /// The progress of the run and what it wrote.
    fn run_view(&mut self, ui: &mut Ui<'_>) {
        let lang = self.model.lang.clone();
        let Some(job) = self.model.job() else { return };
        let (state, phase) = (job.state, job.phase);
        // No share of the whole: the steps take very different times.
        match phase {
            Some((step, index, total)) => {
                ui.text(step_line(&lang, step, index, total));
            }
            None if state == JobState::Running => {
                ui.text(self.text("page-starting"));
            }
            None => {}
        }
        if state == JobState::Running {
            ui.spinner();
        }
        let label = self.text("page-log-label");
        ui.text(label).muted();
        let wrap_label = self.text("cli-gui-log-wrap");
        ui.checkbox(&mut self.log_wrap, wrap_label);
        let (wrap, column) = (self.log_wrap, self.log_column);
        let longest = self.model.lines().iter().map(|l| l.chars().count()).max();
        // How far the lines can be moved aside: until the end of the longest one shows.
        let reach = longest.unwrap_or(0).saturating_sub(LOG_COLUMNS);
        let column = column.min(reach);
        let lines = self.model.lines();
        // The width is given: without it the box grows with its longest line.
        ui.scroll()
            .w_fill()
            .h(160)
            .stick_to_end()
            .bordered()
            .p(8)
            .children(|ui| {
                for line in lines {
                    if wrap {
                        // Takes the box's width, so that a word longer than that breaks too.
                        ui.text(line).mono().text_sm().w_fill();
                    } else {
                        let from = line
                            .char_indices()
                            .nth(column)
                            .map_or(line.len(), |(i, _)| i);
                        ui.text(&line[from..]).mono().text_sm().truncate().w_fill();
                    }
                }
            });
        self.log_column = column;
        // The area rolls one way only, and a second one around it would hide a bar.
        if !wrap && reach > 0 {
            ui.slider(&mut self.log_column, 0..=reach);
        }
        let Some(job) = self.model.job() else { return };
        match job.state {
            JobState::Running => {}
            JobState::Finished => {
                ui.heading(self.text("page-result-title-done"));
                ui.text(self.text("page-result-done"));
                if let Some(report) = &job.report {
                    ui.text(self.text("page-where-files"));
                    ui.text(self.model.dir.display()).muted().text_sm().w_fill();
                    for line in result_lines(&lang, &report.files) {
                        ui.text(line).mono().text_sm();
                    }
                    if report.kept_map {
                        ui.alert(self.text("page-kept-map"));
                    }
                    if report.kept_training {
                        ui.alert(self.text("page-kept-training"));
                    }
                }
            }
            JobState::Failed => {
                ui.heading(self.text("page-result-title-failed"));
                let error = job.error.clone().unwrap_or_default();
                ui.alert(crate::select::with_version(&TEXTS.text(
                    &lang,
                    "page-result-failed",
                    &[("error", v(error))],
                )))
                .danger();
                ui.text(self.text("page-result-failed-kept")).muted();
            }
            JobState::Cancelled => {
                ui.heading(self.text("page-result-title-cancelled"));
                ui.text(self.text("page-result-cancelled")).muted();
                ui.text(self.text("page-no-files")).muted();
            }
        }
        if !job.warnings.is_empty() {
            ui.heading(self.text("page-warnings-heading"));
            for warning in &job.warnings {
                ui.alert(warning).warning();
            }
        }
    }
}

/// From this zoom on the coverage is hidden, as on the area page.
const COVERAGE_HIDDEN_FROM: i32 = 12;
/// The height of the rows the coverage is filled in: the canvas fills rectangles only.
const COVERAGE_ROW: f32 = 2.0;

impl Window {
    /// Lets the loading threads wake the window when a tile has arrived.
    fn attach(&mut self, waker: &cpui::Waker) {
        if self.attached {
            return;
        }
        self.attached = true;
        let (arrived, wake) = (Arc::clone(&self.arrived), waker.clone());
        let on_arrival: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            arrived.fetch_add(1, Ordering::Relaxed);
            wake.wake();
        });
        for base in self.bases.iter().flatten() {
            base.on_arrival(Arc::clone(&on_arrival));
        }
        self.on_arrival = Some(on_arrival);
        let wake = waker.clone();
        self.redraw = Arc::new(move || wake.wake());
        self.live.set_wake(Arc::clone(&self.redraw));
        if self.load_coverage {
            self.load_outlines();
        }
    }

    /// Makes the outlines on a thread: the first call takes a while.
    fn load_outlines(&self) {
        let (outlines, arrived, wake) = (
            Arc::clone(&self.outlines),
            Arc::clone(&self.arrived),
            Arc::clone(&self.redraw),
        );
        std::thread::spawn(move || {
            let _ = outlines.set(freemapper::coverage::coverage());
            arrived.fetch_add(1, Ordering::Relaxed);
            wake();
        });
    }

    /// The pointer on the map: drag to move it, drag with the rectangle tool (or Shift) to
    /// choose an area, wheel to zoom.
    fn map_input(&mut self, ui: &mut Ui<'_>, area: &cpui::Response) {
        let input = ui.input();
        let (pressed, released, down, shift) =
            (input.pressed, input.released, input.down, input.shift);
        let (scroll, pointer) = (input.scroll, input.pointer);
        let (input_keys, input_text) = (input.keys.clone(), input.text.clone());
        let rect = area.rect();
        // Not just inside the rectangle: a dialog or an open list may lie over the map.
        let inside = area.hovered();
        if let Some((x, y)) = pointer {
            let at = from_the_middle(&rect, (x, y));
            if pressed && inside && !self.map.dragging() {
                // With no drawing tool on, a press on the frame being placed moves the frame.
                // A run locks area and frames; the map still moves.
                let free = !self.running();
                if !(free && self.tool == Tool::Move && self.frame_press(at)) {
                    self.map
                        .press(at, free && (shift || self.tool == Tool::Rectangle));
                }
            }
            if inside && area.double_clicked() && self.tool == Tool::Move {
                self.map.zoom(1, at);
                self.revision += 1;
            }
            if self.placing.grab.is_some() && down {
                self.frame_drag(at);
                ui.grab(area); // keep the pointer when it leaves the map
            }
            if inside && !down && self.tool != Tool::Move {
                self.map.hover(at);
                self.revision += 1;
            }
            if down && self.map.dragging() {
                self.map.moved(at);
                self.revision += 1;
            }
            if self.map.dragging() {
                ui.grab(area); // keep the pointer when it leaves the map
            }
            if inside && scroll != 0.0 {
                // One zoom level per wheel burst; a trackpad sends many small events.
                let now = ui.elapsed();
                if now.saturating_sub(self.last_wheel) > Duration::from_millis(120) {
                    self.last_wheel = now;
                    self.map.zoom(if scroll > 0.0 { 1 } else { -1 }, at);
                    self.revision += 1;
                }
            }
        }
        use cpui::Key;
        // Esc and Backspace belong to the drawing wherever the focus is, but in a text field.
        if !std::mem::take(&mut self.typing) && self.tool != Tool::Move {
            for key in &input_keys {
                match key {
                    Key::Escape => {
                        self.cancel_drawing();
                        self.tool = Tool::Move;
                        self.revision += 1;
                    }
                    Key::Backspace if self.tool == Tool::Polygon => {
                        self.map.undo_corner();
                        self.revision += 1;
                    }
                    _ => {}
                }
            }
        }
        if area.focused() {
            for key in &input_keys {
                let step = match key {
                    Key::Left => KeyMove::Left,
                    Key::Right => KeyMove::Right,
                    Key::Up => KeyMove::Up,
                    Key::Down => KeyMove::Down,
                    _ => continue,
                };
                self.map.step(step);
                self.revision += 1;
            }
            for typed in input_text.chars() {
                let step = match typed {
                    '+' | '=' => KeyMove::ZoomIn,
                    '-' | '−' => KeyMove::ZoomOut,
                    _ => continue,
                };
                self.map.step(step);
                self.revision += 1;
            }
        }
        if self.placing.grab.is_some() && (released || !down) {
            self.frame_release();
        }
        if (released || !down) && self.map.dragging() {
            if let Some(bounds) = self.map.release() {
                self.choose(bounds);
            }
            if let Some(at) = self.map.take_click() {
                self.map_click(at);
            }
            self.revision += 1;
        }
    }

    /// The map with its tool bar.
    fn map_view(&mut self, ui: &mut Ui<'_>) {
        let arrived = self.arrived.load(Ordering::Relaxed);
        if arrived != self.seen {
            self.seen = arrived;
            self.revision += 1;
        }
        // Wraps: a toolbar that cannot get narrower pushes the panel out of the window.
        ui.row()
            .flex_wrap()
            .w_fill()
            .px(12)
            .py(8)
            .gap(8)
            .children(|ui| {
                if ui.button("−").clicked() {
                    self.map.zoom(-1, (0.0, 0.0));
                    self.revision += 1;
                }
                if ui.button("+").clicked() {
                    self.map.zoom(1, (0.0, 0.0));
                    self.revision += 1;
                }
                for (tool, id) in [
                    (Tool::Rectangle, "page-rectangle"),
                    (Tool::Polygon, "page-polygon"),
                ] {
                    let on = self.tool == tool;
                    let button = ui.button(self.text(id)).disabled(self.running());
                    if (if on { button.primary() } else { button }).clicked() {
                        self.cancel_drawing();
                        self.tool = if on { Tool::Move } else { tool };
                        self.revision += 1;
                    }
                }
                // There from the start of the polygon tool: a button that appears between two
                // corners could wrap the toolbar and move the map under the pointer.
                if self.tool == Tool::Polygon
                    && ui
                        .button(self.text("page-finish-polygon"))
                        .disabled(self.map.corners().len() < 3)
                        .clicked()
                {
                    self.finish_polygon();
                    self.revision += 1;
                }
                if ui
                    .button(self.text("page-clear"))
                    .disabled(self.running())
                    .clicked()
                {
                    self.clear_choice();
                    self.revision += 1;
                }
                if !self.layers.is_empty() {
                    let names: Vec<(usize, String)> =
                        self.layer_names().into_iter().enumerate().collect();
                    let mut shown = self.layer;
                    ui.select(&mut shown, &names);
                    if shown != self.layer {
                        self.select_layer(shown);
                    }
                }
                let label = self.text("page-coverage-layer");
                if ui.checkbox(&mut self.show_coverage, &label).changed() {
                    self.revision += 1;
                }
                ui.spacer();
                let credit = self.attribution();
                if self.layer == 0 {
                    let clicked = ui
                        .rich_text(|t| {
                            t.link(&credit, 1_u8);
                        })
                        .clicked_key();
                    if clicked.is_some() {
                        self.open_link(OSM_COPYRIGHT_URL);
                    }
                } else {
                    ui.text(credit).muted().text_sm();
                }
            });
        let hint = match self.tool {
            Tool::Move => "page-hint-idle",
            Tool::Rectangle => "page-hint-rectangle",
            Tool::Polygon => "page-hint-polygon",
        };
        ui.row().w_fill().px(12).children(|ui| {
            ui.text(self.text(hint)).muted().text_sm();
        });
        let area = ui
            .custom_area(0, Sizing::FILL, Sizing::FILL)
            .opaque()
            .focusable()
            .revision(self.revision)
            .aria_label(self.text("page-layer-osm"))
            .response();
        self.map_input(ui, &area);
        let pointer = ui.input().pointer;
        if let Some(cursor) = self.map_cursor(&area, pointer) {
            ui.set_cursor(cursor);
        }
    }

    /// The place search: a box, the hits, and what is going on.
    fn place_search(&mut self, ui: &mut Ui<'_>) {
        ui.text(self.text("page-pick")).muted();
        let placeholder = self.text("page-query-placeholder");
        let field = ui
            .text_input(&mut self.query)
            .placeholder(placeholder)
            .response();
        self.typing |= field.focused();
        let submitted = field.submitted();
        let busy = self.search_rx.is_some();
        if (ui
            .button(self.text("page-search-button"))
            .disabled(busy)
            .clicked()
            || submitted)
            && !busy
        {
            self.search();
        }
        if let Some(why) = &self.search_error {
            ui.alert(crate::select::with_version(why)).danger();
        }
        if busy || self.lookup_rx.is_some() {
            ui.text(self.text("page-searching")).muted();
        } else if self.searched && self.hits.is_empty() {
            ui.text(self.text("page-no-results")).muted();
        }
        for index in 0..self.hits.len() {
            let hit = self.hits[index].clone();
            if hit.has_area {
                // A link, not a button: a button never gets narrower than its label, so a
                // long place name ran out of the panel; a link wraps.
                let clicked = ui
                    .rich_text(|t| {
                        t.link(&hit.display_name, 1_u8);
                    })
                    .w_fill()
                    .clicked_key();
                if clicked.is_some() {
                    self.pick_place(index);
                }
            } else {
                ui.text(format_args!(
                    "{} ({})",
                    hit.display_name,
                    self.text("page-point-only")
                ))
                .muted()
                .text_sm();
            }
        }
    }

    /// Kind, scale and title of a project that does not exist yet.
    fn draft_fields(&mut self, ui: &mut Ui<'_>) {
        let kinds = [
            (MapKind::Schoolyard, self.text("page-schoolyard")),
            (MapKind::Sprint, self.text("page-sprint")),
            (MapKind::Forest, self.text("page-forest")),
        ];
        ui.text(self.text("page-kind")).muted();
        let mut kind = self.model.draft().kind;
        ui.select(&mut kind, &kinds);
        if kind != self.model.draft().kind {
            self.model.set_draft_kind(kind);
            self.recheck();
        }
        ui.text(self.text("page-sport")).muted();
        let sports = [
            (Sport::Foot, self.text("page-foot")),
            (Sport::Mtbo, self.text("page-mtbo")),
        ];
        let mut sport = self.model.draft().sport;
        ui.select(&mut sport, &sports);
        if sport != self.model.draft().sport {
            self.model.set_draft_sport(sport);
            self.revision += 1;
        }
        ui.text(self.text("page-scale")).muted();
        // The entry "other scale" is 0 in the list: no kind has that scale.
        const OTHER: u32 = 0;
        let range = kind.scale_range();
        let mut scales: Vec<(u32, String)> = kind
            .allowed_scales()
            .iter()
            .map(|&s| (s, s.to_string()))
            .collect();
        let default = sport.default_scale(kind);
        if !kind.allowed_scales().contains(&default) {
            scales.push((default, default.to_string()));
        }
        if kind.accepts_unusual_scales() {
            scales.push((OTHER, self.text("page-scale-other")));
        }
        let draft = self.model.draft();
        let mut shown = if draft.other { OTHER } else { draft.scale };
        let before = shown;
        ui.select(&mut shown, &scales);
        if shown != before {
            if shown == OTHER {
                self.model.choose_draft_other();
            } else {
                self.model.choose_draft_scale(shown);
                if shown == default && !kind.allowed_scales().contains(&default) {
                    self.model.draft_mut().accept_unusual_scale = true;
                }
            }
            self.revision += 1; // the frames on the map have another size
        }
        if self.model.draft().other {
            let mut text = self.model.draft().other_text.clone();
            let field = ui.text_input(&mut text).response();
            self.typing |= field.focused();
            if text != self.model.draft().other_text {
                self.model.set_draft_other_text(&text);
                self.revision += 1;
            }
            let notice = TEXTS.text(
                &self.model.lang,
                "page-scale-unusual-notice",
                &[
                    ("min", v(*range.start())),
                    ("max", v(*range.end())),
                    ("usual", v(usual_scales_text(kind.name()))),
                ],
            );
            ui.text(notice).muted().text_sm();
            // Only an unusual scale of the range asks; one outside it cannot be saved at all.
            if matches!(
                kind.check_scale(self.model.draft().scale),
                Ok(ScaleClass::Unusual)
            ) {
                let label = self.text("page-scale-confirm");
                let mut accepted = self.model.draft().accept_unusual_scale;
                ui.checkbox(&mut accepted, &label);
                self.model.draft_mut().accept_unusual_scale = accepted;
            }
        }
        ui.text(self.text("page-map-title")).muted();
        let title = ui.text_input(&mut self.model.draft_mut().title).response();
        self.typing |= title.focused();
    }

    /// Kind, scale and title of the saved project: shown, but fixed.
    fn fixed_fields(&self, ui: &mut Ui<'_>, summary: &Summary) {
        ui.text(self.text("page-kind")).muted();
        let kind = self.text(&format!("page-{}", summary.kind));
        ui.select(&mut 0, &[(0, kind)]).disabled(true);
        ui.text(self.text("page-scale")).muted();
        let scale = summary.scale.to_string();
        ui.select(&mut summary.scale.clone(), &[(summary.scale, scale)])
            .disabled(true);
        ui.text(self.text("page-map-title")).muted();
        ui.text_input(&mut summary.title.clone()).disabled(true);
        ui.text(self.text("page-settings-fixed")).muted().text_sm();
    }

    /// The contour interval and the two slope thresholds.
    fn terrain_fields(&mut self, ui: &mut Ui<'_>) {
        let lang = self.model.lang.clone();
        let degrees = |d: f64| decimal(&lang, &format!("{d}°"));
        let metres = |m: f64| decimal(&lang, &format!("{m} m"));
        let mut terrain = self.model.terrain();
        let pick = |ui: &mut Ui<'_>,
                    label: String,
                    auto: String,
                    value: &mut Option<f64>,
                    base: &[f64],
                    show: &dyn Fn(f64) -> String| {
            ui.text(label).muted();
            let mut options = vec![(0_i64, auto)];
            options.extend(
                choices(base, *value)
                    .into_iter()
                    .map(|v| (key_of(Some(v)), show(v))),
            );
            let mut key = key_of(*value);
            ui.select(&mut key, &options);
            *value = value_of(key);
        };
        pick(
            ui,
            self.text("page-contour-interval"),
            self.text("page-contour-auto"),
            &mut terrain.contour,
            &[1.0, 2.0, 2.5, 5.0],
            &metres,
        );
        pick(
            ui,
            self.text("page-steep-slope"),
            self.text("page-steep-slope-auto"),
            &mut terrain.steep,
            &[45.0, 55.0, 65.0],
            &degrees,
        );
        ui.text(self.text("page-steep-slope-hint"))
            .muted()
            .text_sm();
        pick(
            ui,
            self.text("page-face-slope"),
            self.text("page-face-slope-auto"),
            &mut terrain.face,
            &[65.0, 75.0],
            &degrees,
        );
        ui.text(self.text("page-face-slope-hint")).muted().text_sm();
        let label = self.text("page-open-sources");
        ui.checkbox(&mut terrain.open_sources, &label);
        ui.text(self.text("page-open-sources-hint"))
            .muted()
            .text_sm();
        self.photo_field(ui, &mut terrain.photo);
        let download_changed = terrain.changes_download(&self.model.terrain());
        *self.model.terrain_mut() = terrain;
        if download_changed {
            // The download of the area depends on it.
            self.check_saved();
            if let Some((area, _)) = self.chosen.take() {
                let check = self.model.check_area(&area);
                self.chosen = Some((area, check));
            }
            self.revision += 1;
        }
    }

    /// Vegetation from the orthophoto: for sprint maps; another kind shows "off" and keeps
    /// `value`.
    fn photo_field(&self, ui: &mut Ui<'_>, value: &mut PhotoVegetation) {
        let options = [
            (PhotoVegetation::Off, self.text("page-photo-off")),
            (
                PhotoVegetation::Candidates,
                self.text("page-photo-candidates"),
            ),
            (PhotoVegetation::Training, self.text("page-photo-training")),
        ];
        let sprint = self.model.map_kind() == MapKind::Sprint;
        let mut shown = if sprint { *value } else { PhotoVegetation::Off };
        ui.text(self.text("page-photo")).muted();
        ui.select(&mut shown, &options).disabled(!sprint);
        if sprint {
            *value = shown;
        }
        ui.text(self.text("page-photo-hint")).muted().text_sm();
    }

    /// The paper frames: the format and orientation of the one being placed, the kept ones.
    fn frame_fields(&mut self, ui: &mut Ui<'_>) {
        ui.text(self.text("page-paper-format")).muted();
        let mut formats = vec![(None, self.text("page-paper-none"))];
        formats.extend(
            PaperFormat::ALL
                .into_iter()
                .map(|f| (Some(f), f.name().to_string())),
        );
        let mut format = self.placing.format;
        ui.select(&mut format, &formats);
        if format != self.placing.format {
            self.pick_format(format);
        }
        if format.is_some() {
            ui.text(self.text("page-paper-orientation")).muted();
            let orientations = [
                (Orientation::Landscape, self.text("page-paper-landscape")),
                (Orientation::Portrait, self.text("page-paper-portrait")),
            ];
            let mut orientation = self.placing.orientation;
            ui.select(&mut orientation, &orientations);
            if orientation != self.placing.orientation {
                self.placing.orientation = orientation;
                self.revision += 1;
            }
            if ui.button(self.text("page-paper-keep")).clicked() {
                self.keep_placed();
            }
        }
        let mut delete = None;
        for (index, kept) in self.model.frames().iter().enumerate() {
            let name = TEXTS.text(
                &self.model.lang,
                match kept.orientation {
                    Orientation::Landscape => "page-paper-name-landscape",
                    Orientation::Portrait => "page-paper-name-portrait",
                },
                &[("format", v(kept.format.name()))],
            );
            ui.row().gap(8).children(|ui| {
                ui.text(name);
                if ui.button(self.text("page-paper-delete")).clicked() {
                    delete = Some(index);
                }
            });
        }
        if let Some(index) = delete {
            self.delete_frame(index);
        }
        ui.text(self.text("page-paper-help")).muted().text_sm();
    }

    /// What goes onto the map: the profile, and for each group the place it goes to.
    fn content_fields(&mut self, ui: &mut Ui<'_>) {
        ui.text(without_last_sentence(&self.text("page-content-help")))
            .muted()
            .text_sm();
        ui.text(self.text("page-content-profile-legend")).muted();
        let profiles = [
            (Profile::Safe, self.text("page-content-profile-safe")),
            (
                Profile::Balanced,
                self.text("page-content-profile-balanced"),
            ),
            (Profile::Full, self.text("page-content-profile-full")),
        ];
        let mut profile = self.model.content().profile;
        ui.select(&mut profile, &profiles);
        self.model.content_mut().profile = profile;
        for (profile, _) in &profiles {
            ui.text(self.text(&format!("page-content-profile-{}-hint", profile.name())))
                .muted()
                .text_sm();
        }
        ui.text(self.text("page-content-groups-legend")).muted();
        ui.text(self.text("page-content-groups-help"))
            .muted()
            .text_sm();
        let places = [
            (None, self.text("page-content-place-profile")),
            (Some(Place::Map), self.text("page-content-place-map")),
            (
                Some(Place::Candidates),
                self.text("page-content-place-candidates"),
            ),
            (Some(Place::Off), self.text("page-content-place-off")),
        ];
        for group in Group::ALL {
            ui.text(self.text(&format!("page-content-group-{}", group.name())));
            let mut place = self.model.content().choice(group);
            ui.select(&mut place, &places);
            self.model.content_mut().set(group, place);
        }
    }

    /// The paper frames, the terrain and the content settings. A run locks them.
    fn settings_block(&mut self, ui: &mut Ui<'_>) {
        // Sections that open on a click: the whole list would push the run far down the panel.
        let (frames, terrain, content) = (
            self.text("page-paper-format"),
            self.text("cli-gui-terrain-heading"),
            self.text("page-content-heading"),
        );
        let running = self.running();
        ui.collapsible(frames).children(|ui| {
            ui.column()
                .gap(8)
                .w_fill()
                .disabled(running)
                .children(|ui| self.frame_fields(ui))
        });
        ui.collapsible(terrain).children(|ui| {
            ui.column()
                .gap(8)
                .w_fill()
                .disabled(running)
                .children(|ui| self.terrain_fields(ui))
        });
        ui.collapsible(content).children(|ui| {
            ui.column()
                .gap(8)
                .w_fill()
                .disabled(running)
                .children(|ui| self.content_fields(ui))
        });
    }

    /// The kind of a new project sets the buffer: check the chosen area again.
    fn recheck(&mut self) {
        if let Some((area, _)) = self.chosen.clone() {
            self.set_choice(area);
        }
    }

    /// The area part of the panel: what the chosen rectangle would mean, and the save.
    fn area_section(&mut self, ui: &mut Ui<'_>) {
        let running = self.running();
        ui.column()
            .gap(8)
            .w_fill()
            .disabled(running)
            .children(|ui| self.place_search(ui));
        let Some((area, check)) = self.described().cloned() else {
            return;
        };
        ui.text(self.source_text(&area)).muted().text_sm();
        let size = TEXTS.text(
            &self.model.lang,
            "page-size",
            &[
                ("width", v(format!("{:.0}", check.width_m))),
                ("height", v(format!("{:.0}", check.height_m))),
            ],
        );
        // An unreadable project leaves no size to name.
        if check.width_m > 0.0 {
            ui.text(size);
        }
        if let Some(problem) = &check.problem {
            ui.alert(crate::select::with_version(problem)).danger();
        } else {
            let lang = &self.model.lang;
            ui.text(TEXTS.text(
                lang,
                if check.tiles.len() == 1 {
                    "page-tiles-one"
                } else {
                    "page-tiles-other"
                },
                &[
                    ("n", v(check.tiles.len())),
                    ("names", v(check.tiles.join(", "))),
                ],
            ));
            ui.text(if check.megabytes > 0.0 {
                TEXTS.text(
                    lang,
                    "page-download",
                    &[("mb", v(format!("{:.0}", check.megabytes.ceil())))],
                )
            } else {
                self.text("page-download-none")
            })
            .muted();
            if !check.items.is_empty() {
                let lang = self.model.lang.clone();
                let title = self.text("page-download-details");
                let (cached, no_room) = (self.text("page-cached"), self.text("page-no-room"));
                ui.collapsible(title).children(|ui| {
                    ui.column().gap(4).w_fill().children(|ui| {
                        for item in &check.items {
                            let note = if item.cached {
                                format!(" ({cached})")
                            } else if !item.fits {
                                format!(" ({no_room})")
                            } else {
                                String::new()
                            };
                            let size = megabytes_text(&lang, item.megabytes);
                            let line = ui.text(format!("{}: {size}{note}", item.what));
                            if !item.cached && !item.fits {
                                line.text_color(Color::hex(0x00b9_1c1c)).text_sm();
                            } else {
                                line.muted().text_sm();
                            }
                        }
                    });
                });
            }
            if let Some(disk) = &check.disk {
                ui.text(disk).muted().text_sm();
            }
            if let Some(no_room) = &check.no_room {
                ui.alert(no_room).warning();
            }
        }
    }

    /// Darkens what is not covered, and marks and names the regions that have less.
    fn paint_coverage(
        &self,
        frame: &mut Frame<'_>,
        rect: Rect,
        outlines: &Outlines,
        to_screen: &dyn Fn((f64, f64)) -> (f32, f32),
    ) {
        let zoom = self.map.view.zoom;
        let project = |rings: &[Ring]| -> Vec<Vec<(f32, f32)>> {
            rings
                .iter()
                .map(|ring| {
                    ring.iter()
                        .map(|&(lon, lat)| to_screen(lonlat_to_world(lon, lat, zoom)))
                        .collect()
                })
                .collect()
        };
        let dark = Color::hex(0x001e_293b).alpha(0.25);
        for area in spans(&project(&outlines.covered), rect, COVERAGE_ROW, false) {
            frame.rect(area, dark);
        }
        let font = Font::ui(12.0);
        for region in &outlines.limited {
            let rings = project(&region.rings);
            let amber = Color::hex(0x00f5_9e0b).alpha(0.12);
            for area in spans(&rings, rect, COVERAGE_ROW, true) {
                frame.rect(area, amber);
            }
            let mut west_east = (f32::INFINITY, f32::NEG_INFINITY);
            let mut north_south = (f32::INFINITY, f32::NEG_INFINITY);
            for ring in &rings {
                let edges: Vec<Stroke> = ring
                    .iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(|(a, b)| Stroke::Line(a.0, a.1, b.0, b.1))
                    .collect();
                frame.stroke(&edges, 1.0, Color::hex(0x00b4_5309), rect);
                for &(x, y) in ring {
                    west_east = (west_east.0.min(x), west_east.1.max(x));
                    north_south = (north_south.0.min(y), north_south.1.max(y));
                }
            }
            let limit = self.text(match region.limit {
                Limit::NoTerrain => "page-coverage-terrain",
                Limit::NoCadastre => "page-coverage-cadastre",
                Limit::OsmOnly => "page-coverage-osm",
            });
            let name = region.names.in_lang(&self.model.lang.code());
            let label = format!("{name}: {limit}");
            let width = frame.measure(font, &label);
            if let Some(at) = label_spot(west_east, north_south, width) {
                frame.text(font, at, &label, Color::hex(0x0078_350f), rect);
            }
        }
    }

    fn paint_map(&mut self, frame: &mut Frame<'_>, rect: Rect) {
        self.viewport = (f64::from(rect.w), f64::from(rect.h));
        let view = self.map.view;
        // A sharp screen loads the next zoom level so the tiles stay crisp.
        let detail = i32::from(frame.scale() >= 1.5 && view.zoom < self.map.max_zoom());
        let factor = f64::from(1_u32 << detail);
        let tile_px = (TILE / factor) as f32;
        frame.rect(rect, Color::hex(0x00e5_e3df));
        self.basemap().prune(view.zoom + detail);
        let middle = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        let to_screen = |world: (f64, f64)| {
            (
                middle.0 + (world.0 - view.center.0) as f32,
                middle.1 + (world.1 - view.center.1) as f32,
            )
        };
        let size = (f64::from(rect.w), f64::from(rect.h));
        frame.within(rect, |frame| {
            for tile in view.tiles(size, detail) {
                let (x, y) = to_screen((
                    tile.left as f64 * TILE / factor,
                    tile.y as f64 * TILE / factor,
                ));
                let at = Rect::new(x, y, tile_px, tile_px);
                match self.basemap().tile((tile.z, tile.x, tile.y)) {
                    TileState::Ready(p) => {
                        frame.pixels_scaled(at, p.width, p.height, &p.rgba, rect)
                    }
                    _ if tile.z > 0 => {
                        // Until it is here: the tile one level up, enlarged to this one's place.
                        let parent = (tile.z - 1, tile.x / 2, tile.y / 2);
                        if let TileState::Ready(p) = self.basemap().tile(parent) {
                            let origin = Rect::new(
                                at.x - (tile.x % 2) as f32 * tile_px,
                                at.y - (tile.y % 2) as f32 * tile_px,
                                tile_px * 2.0,
                                tile_px * 2.0,
                            );
                            frame.pixels_scaled(
                                origin,
                                p.width,
                                p.height,
                                &p.rgba,
                                at.intersect(rect),
                            );
                        }
                    }
                    _ => {}
                }
            }
        });
        if self.show_coverage
            && view.zoom < COVERAGE_HIDDEN_FROM
            && let Some(outlines) = self.outlines.get()
        {
            self.paint_coverage(frame, rect, outlines, &to_screen);
        }
        let outline = |frame: &mut Frame<'_>, bounds: LonLatBox, colour: Color, fill: f32| {
            let (west, north) = to_screen(lonlat_to_world(bounds.west, bounds.north, view.zoom));
            let (east, south) = to_screen(lonlat_to_world(bounds.east, bounds.south, view.zoom));
            if fill > 0.0 {
                frame.rect(
                    Rect::new(west, north, east - west, south - north).intersect(rect),
                    colour.alpha(fill),
                );
            }
            let edges = [
                Stroke::Line(west, north, east, north),
                Stroke::Line(east, north, east, south),
                Stroke::Line(east, south, west, south),
                Stroke::Line(west, south, west, north),
            ];
            frame.stroke(&edges, 2.0, colour, rect);
        };
        let ring_edges = |ring: &[(f64, f64)]| -> Vec<Stroke> {
            let point = |i: usize| {
                let (lon, lat) = ring[i % ring.len()];
                to_screen(lonlat_to_world(lon, lat, view.zoom))
            };
            (0..ring.len())
                .map(|i| {
                    let (a, b) = (point(i), point(i + 1));
                    Stroke::Line(a.0, a.1, b.0, b.1)
                })
                .collect()
        };
        let saved = ring_edges(self.map.saved_outline());
        frame.stroke(&saved, 2.0, Color::hex(0x0016_a34a), rect);
        if let Some((_, check)) = self.described() {
            for corners in &check.outlines {
                let edge = |a: (f64, f64), b: (f64, f64)| {
                    let (x1, y1) = to_screen(lonlat_to_world(a.0, a.1, view.zoom));
                    let (x2, y2) = to_screen(lonlat_to_world(b.0, b.1, view.zoom));
                    Stroke::Line(x1, y1, x2, y2)
                };
                let edges: Vec<Stroke> = (0..4)
                    .map(|i| edge(corners[i], corners[(i + 1) % 4]))
                    .collect();
                frame.stroke(&edges, 1.0, Color::hex(0x0094_a3b8), rect);
            }
            let font = Font::ui(12.0);
            for (corners, name) in check.outlines.iter().zip(&check.tiles) {
                let middle = (
                    corners.iter().map(|c| c.0).sum::<f64>() / 4.0,
                    corners.iter().map(|c| c.1).sum::<f64>() / 4.0,
                );
                let (x, y) = to_screen(lonlat_to_world(middle.0, middle.1, view.zoom));
                let width = frame.measure(font, name);
                let at = (left_of_centred(x, width), y);
                frame.text(font, at, name, Color::hex(0x0047_5569), rect);
            }
        }
        let on_screen = |corners: &[(f64, f64); 4]| {
            corners.map(|(lon, lat)| to_screen(lonlat_to_world(lon, lat, view.zoom)))
        };
        let around = |points: [(f32, f32); 4]| -> Vec<Stroke> {
            (0..4)
                .map(|i| {
                    let (a, b) = (points[i], points[(i + 1) % 4]);
                    Stroke::Line(a.0, a.1, b.0, b.1)
                })
                .collect()
        };
        // The kept paper frames, thin; the one being placed, strong and lightly filled.
        for kept in self.model.frames() {
            let edges = around(on_screen(&self.corners_of(kept)));
            frame.stroke(&edges, 1.5, Color::hex(0x009a_8ab4), rect);
        }
        if let Some(corners) = self.placed_corners() {
            let points = on_screen(&corners);
            let (west, north) = (points[0].0.min(points[2].0), points[0].1.min(points[2].1));
            let (east, south) = (points[0].0.max(points[2].0), points[0].1.max(points[2].1));
            let purple = Color::hex(0x007a_3ec8);
            frame.rect(
                Rect::new(west, north, east - west, south - north).intersect(rect),
                purple.alpha(0.08),
            );
            frame.stroke(&around(points), 3.0, purple, rect);
        }
        let accent = Color::hex(0x0025_63eb);
        if let Some(dragged) = self.map.dragged() {
            outline(frame, dragged, accent, 0.18);
        } else if let Some(ring) = self.map.outline() {
            frame.stroke(&ring_edges(ring), 2.0, accent, rect);
        } else if let Some(chosen) = self.map.chosen() {
            outline(frame, chosen, accent, 0.18);
        }
        // The polygon being drawn: its corners and the edges between them.
        let drawn: Vec<(f32, f32)> = self
            .map
            .corners()
            .iter()
            .map(|&(lon, lat)| to_screen(lonlat_to_world(lon, lat, view.zoom)))
            .collect();
        let edges: Vec<Stroke> = drawn
            .windows(2)
            .map(|w| Stroke::Line(w[0].0, w[0].1, w[1].0, w[1].1))
            .collect();
        frame.stroke(&edges, 2.0, accent, rect);
        if let Some((from, to)) = self.map.rubber_band() {
            let (a, b) = (
                to_screen(lonlat_to_world(from.0, from.1, view.zoom)),
                to_screen(lonlat_to_world(to.0, to.1, view.zoom)),
            );
            frame.stroke(&[Stroke::Line(a.0, a.1, b.0, b.1)], 1.0, accent, rect);
        }
        for (x, y) in drawn {
            frame.rect(Rect::new(x - 3.0, y - 3.0, 6.0, 6.0), accent);
        }
    }
}

impl App for Window {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.model.poll();
        let running = self.running();
        if self.was_running && !running {
            self.was_running = false;
            self.focus = Some(Focus::Folder);
            self.notice = None;
            // The run noted in the file what it fetched; that is no change from outside.
            self.model.take_file();
            // The run filled the cache.
            self.check_saved();
            self.summary = self.model.project();
            self.reload_preview();
            if let Some(stop) = self.ticker.take() {
                stop.store(true, Ordering::Relaxed);
            }
        }
        if self.summary.is_err() && self.model.project().is_ok() {
            self.read_again();
        }
        if running {
            self.tool = Tool::Move;
            self.cancel_drawing();
        }
        let waker = ui.waker();
        self.attach(&waker);
        self.poll_places();
        self.update_live();
        if let Some(session) = &self.session {
            let waker = waker.clone();
            session.set_waker(move || waker.wake());
        }
        self.sync_update();
        ui.row().w_fill().h_fill().children(|ui| {
            ui.column()
                .w_fill()
                .h_fill()
                .children(|ui| self.map_view(ui));
            ui.scroll().w(460).h_fill().p(20).children(|ui| {
                ui.column().gap(12).w_fill().children(|ui| {
                    if let Some(text) = self.update_text() {
                        ui.alert(text);
                        if let Some(link) = self.update.as_ref().and_then(|u| u.notes.clone()) {
                            let label = self.text("page-update-notes");
                            let clicked = ui
                                .rich_text(|t| {
                                    t.link(&label, 1_u8);
                                })
                                .clicked_key();
                            if clicked.is_some() {
                                self.open_link(&link);
                            }
                        }
                    }
                    match self.summary.clone() {
                        Err(error) => {
                            ui.alert(crate::select::with_version(&error)).danger();
                            return;
                        }
                        Ok(None) => {
                            ui.text(self.model.dir.display()).muted().text_sm().w_fill();
                        }
                        Ok(Some(summary)) => {
                            ui.heading(&summary.title);
                            // Takes the panel's width, so that a path without spaces breaks too.
                            ui.text(self.model.dir.display()).muted().text_sm().w_fill();
                        }
                    }
                    ui.separator();
                    ui.heading(self.text("page-summary"));
                    self.area_section(ui);
                    ui.separator();
                    ui.heading(self.text("page-settings"));
                    match self.summary.clone() {
                        Ok(Some(summary)) => self.fixed_fields(ui, &summary),
                        _ => self.draft_fields(ui),
                    }
                    self.settings_block(ui);
                    self.save_button(ui);
                    ui.separator();
                    ui.heading(self.text("page-run-heading"));
                    self.options(ui);

                    ui.row().gap(8).children(|ui| {
                        if running {
                            let label = self.text(if self.cancelling {
                                "page-run-cancelling"
                            } else {
                                "page-run-cancel"
                            });
                            let cancel = ui.button(label).disabled(self.cancelling).response();
                            if self.focus == Some(Focus::Cancel) {
                                self.focus = None;
                                ui.focus(&cancel);
                            }
                            if cancel.clicked() {
                                self.cancelling = true;
                                self.model.cancel();
                            }
                        } else {
                            let again = self.model.job().is_some();
                            let label = self.text(if again {
                                "page-run-again"
                            } else {
                                "page-run-start"
                            });
                            let blocked = self.start_reason();
                            if ui
                                .button(label)
                                .primary()
                                .disabled(blocked.is_some())
                                .clicked()
                            {
                                if self.model.options_mut().force
                                    && map_path(&self.model.dir).exists()
                                {
                                    ui.open_dialog("force");
                                } else {
                                    self.start(&waker);
                                }
                            }
                        }
                        let ended =
                            (self.model.job()).is_some_and(|job| job.state != JobState::Running);
                        let folder =
                            ended.then(|| ui.button(self.text("page-open-folder")).response());
                        if let Some(folder) = &folder
                            && self.focus == Some(Focus::Folder)
                        {
                            self.focus = None;
                            ui.focus(folder);
                        }
                        if folder.is_some_and(|folder| folder.clicked()) {
                            self.notice =
                                Some(match self.opener.open(&self.model.dir, &self.model.lang) {
                                    Ok(()) => self.text("page-opened-folder"),
                                    Err(message) => TEXTS.text(
                                        &self.model.lang,
                                        "page-open-failed",
                                        &[
                                            ("message", v(message)),
                                            ("dir", v(self.model.dir.display())),
                                        ],
                                    ),
                                });
                        }
                        self.gratic_button(ui);
                    });
                    self.gratic_view(ui);
                    if let Some(reason) = self.start_reason().filter(|_| !running) {
                        ui.text(reason).muted().text_sm();
                    }
                    if let Some(notice) = &self.notice {
                        if *notice == self.text("page-opened-folder") {
                            ui.alert(notice);
                        } else if *notice == self.text("cli-gui-close-running") {
                            ui.alert(notice).warning();
                        } else {
                            ui.alert(crate::select::with_version(notice)).danger();
                        }
                    }
                    self.run_view(ui);
                    ui.separator();
                    self.preview_section(ui);
                });
                ui.row().gap(8).p(8).children(|ui| {
                    ui.text(crate::select::program_version()).muted().text_sm();
                    let label = self.text("page-source");
                    let clicked = ui
                        .rich_text(|t| {
                            t.link(&label, 1_u8);
                        })
                        .clicked_key();
                    if clicked.is_some() {
                        self.open_link(SOURCE_URL);
                    }
                });
            });
        });
        // A choice made in this frame is asked for now, not at the next event.
        self.update_live();
        if ui
            .alert_dialog("force", self.text("page-force-title"))
            .description(self.text("page-force-text"))
            .cancel(self.text("page-force-cancel"))
            .confirm(self.text("page-force-confirm"))
            .danger()
            .confirmed()
        {
            self.start(&waker);
        }
        self.gratic_dialog(ui);
        self.update_dialog(ui);
    }

    fn close_requested(&mut self, _window: cpui::Window) -> bool {
        // The run goes on in this program: closing would break it off.
        if self.running() {
            self.notice = Some(self.text("cli-gui-close-running"));
            return false;
        }
        // The file would not arrive.
        if self.gratic.sending() {
            self.notice = Some(self.text("cli-gratic-closing"));
            return false;
        }
        // Closing now would end an install half way.
        !self
            .session
            .as_ref()
            .is_some_and(|s| s.installing() && s.restart_exe().is_none())
    }

    fn paint(&mut self, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
        if tag == 1 {
            if let Some(picture) = self.preview_picture() {
                // The picture fits the box, whole, with the box's aspect from its size.
                frame.pixels_scaled(rect, picture.width, picture.height, &picture.rgba, rect);
                // The picture is of the settings before: it fades until the new one is here.
                if self.live_computing() {
                    frame.rect(rect, Color::hex(0x00ff_ffff).alpha(0.55));
                }
            }
        } else {
            self.paint_map(frame, rect);
        }
    }
}

/// What gets the keyboard focus when a run starts or ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Cancel,
    Folder,
}

/// Opens the window for `dir` and returns when it is closed.
pub(crate) fn run(
    dir: PathBuf,
    cache: Cache,
    lang: Lang,
    session: Option<Arc<UpdateSession>>,
) -> anyhow::Result<()> {
    let lang_for_layers = lang.clone();
    let model = Model::new(
        dir,
        cache,
        lang.clone(),
        Arc::new(JobHub::default()),
        Arc::new(RealRunner),
    );
    let tiles = ProxySource::new()?;
    let finder = Nominatim::new(lang);
    let mut window = Window::new(
        model,
        Arc::new(RealOpener),
        Arc::new(tiles),
        Arc::new(finder),
    )
    .with_coverage()
    .with_aerial(
        all_layers(&lang_for_layers),
        Arc::new(|preview: &PreviewInfo| {
            Arc::new(WmsSource::real(preview.clone())) as Arc<dyn TileSource>
        }),
    );
    if let Some(session) = session {
        window.set_session(session);
    }
    cpui::run(cpui::Options::new("freemapper").size(1180, 780), window)
        .map_err(|e| anyhow::anyhow!("{e}"))
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::update::session::tests::{FakeInstaller, offering};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use freemapper::area::MapArea;
    use freemapper::build::content::{ContentSettings, Group, Place, Profile};
    use freemapper::fetch::Cache;
    use freemapper::paper::{Orientation, PaperFormat};
    use freemapper::project::{MapKind, PaperFrame, PhotoVegetation, init_project};

    use super::*;
    use crate::gui_map::OSM_MAX_ZOOM;
    use crate::jobs::{JobHub, JobState};
    use crate::pipeline::{Event, ResultFile, RunControl, RunOptions, RunReport, Step};
    use crate::select_run::FolderOpener;
    use crate::text::{Lang, TEXTS};

    /// A run that reports one step, one line and a result at once.
    struct QuickRunner;

    impl PipelineRunner for QuickRunner {
        fn run(
            &self,
            _dir: &Path,
            _options: &RunOptions,
            _cache: &Cache,
            _control: &RunControl,
            progress: &mut dyn FnMut(Event),
        ) -> Result<RunReport, anyhow::Error> {
            progress(Event::Phase {
                step: Step::Fetch,
                index: 1,
                total: 3,
            });
            progress(Event::Line("fetching tiles"));
            Ok(RunReport {
                summary: "quick done".to_string(),
                warnings: Vec::new(),
                files: vec![ResultFile {
                    kind: "map",
                    relative_path: "p.omap".to_string(),
                    bytes: 10,
                }],
                kept_map: false,
                kept_training: false,
                permits_md: None,
            })
        }
    }

    /// A quick run that remembers the options it got.
    struct RecordingRunner(Mutex<Vec<RunOptions>>);

    impl PipelineRunner for RecordingRunner {
        fn run(
            &self,
            dir: &Path,
            options: &RunOptions,
            cache: &Cache,
            control: &RunControl,
            progress: &mut dyn FnMut(Event),
        ) -> Result<RunReport, anyhow::Error> {
            self.0.lock().unwrap().push(options.clone());
            QuickRunner.run(dir, options, cache, control, progress)
        }
    }

    /// A run that goes on until the test lets it end or the run is cancelled.
    #[derive(Default)]
    struct GatedRunner {
        release: AtomicBool,
    }

    impl PipelineRunner for GatedRunner {
        fn run(
            &self,
            dir: &Path,
            options: &RunOptions,
            cache: &Cache,
            control: &RunControl,
            progress: &mut dyn FnMut(Event),
        ) -> Result<RunReport, anyhow::Error> {
            while !self.release.load(Ordering::SeqCst) {
                if control.is_cancelled() {
                    return Err(anyhow::anyhow!("cancelled"));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            QuickRunner.run(dir, options, cache, control, progress)
        }
    }

    #[derive(Debug)]
    struct Tiny;

    impl freemapper::space::DiskSpace for Tiny {
        fn volume(&self, _path: &Path) -> std::io::Result<freemapper::space::Volume> {
            Ok(freemapper::space::Volume {
                id: "tiny".to_string(),
                available: 1 << 20,
            })
        }
    }

    fn model_on_a_tiny_disk(dir: &Path, root: &Path, runner: Arc<dyn PipelineRunner>) -> Model {
        let cache = Cache::new(root.join("cache")).with_disk_space(Arc::new(Tiny));
        Model::new(
            dir.to_path_buf(),
            cache,
            Lang::english(),
            Arc::new(JobHub::default()),
            runner,
        )
    }

    fn model_in(dir: &Path, cache: &Path) -> Model {
        model_with(dir, cache, Arc::new(crate::select_run::RealRunner))
    }

    fn model_with(dir: &Path, cache: &Path, runner: Arc<dyn PipelineRunner>) -> Model {
        Model::new(
            dir.to_path_buf(),
            Cache::new(cache.to_path_buf()),
            Lang::english(),
            Arc::new(JobHub::default()),
            runner,
        )
    }

    /// A folder with a saved project, and the root that holds it.
    pub(crate) fn saved_project() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("p");
        let area = MapArea::from_geojson(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures/clara-zetkin-schule.geojson"
            ))
            .unwrap(),
        )
        .unwrap();
        let date = chrono::NaiveDate::from_ymd_opt(2026, 11, 11).unwrap();
        init_project(&dir, &area, MapKind::Schoolyard, None, false, date, None).unwrap();
        (root, dir)
    }

    /// Polls until the run is over; fails after ten seconds.
    fn finish(model: &mut Model) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            model.poll();
            if model.job().is_some_and(|j| j.state != JobState::Running) {
                return;
            }
            assert!(Instant::now() < deadline, "the run did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// An opener that remembers what it was asked to open.
    struct RecordingOpener(Mutex<Vec<PathBuf>>, Option<String>);

    impl FolderOpener for RecordingOpener {
        fn open(&self, path: &Path, _lang: &Lang) -> Result<(), String> {
            self.0.lock().unwrap().push(path.to_path_buf());
            self.1.clone().map_or(Ok(()), Err)
        }
    }

    fn window_with_opener(model: Model, opener: Arc<RecordingOpener>) -> Window {
        Window::new(model, opener, Arc::new(NoTiles), Arc::new(school_places()))
    }

    /// A link opener that remembers the links it was asked to open.
    struct RecordingLinks(Mutex<Vec<String>>, bool);

    impl crate::select_run::LinkOpener for RecordingLinks {
        fn open(&self, url: &str) -> Result<(), ()> {
            self.0.lock().unwrap().push(url.to_string());
            if self.1 { Ok(()) } else { Err(()) }
        }
    }

    #[test]
    fn the_download_depends_on_open_sources_and_on_the_photo_model() {
        let before = Terrain::default();
        assert!(!before.changes_download(&before));
        let open_sources = Terrain {
            open_sources: true,
            ..before
        };
        assert!(open_sources.changes_download(&before));
        let photo = Terrain {
            photo: PhotoVegetation::Training,
            ..before
        };
        assert!(photo.changes_download(&before));
    }

    #[test]
    fn a_clicked_link_goes_to_the_system() {
        let (_root, window) = empty_window();
        let links = Arc::new(RecordingLinks(Mutex::new(Vec::new()), true));
        let mut window = window.with_links(links.clone());

        window.open_link("https://github.com/HenryJobst/freemapper");

        assert_eq!(
            *links.0.lock().unwrap(),
            ["https://github.com/HenryJobst/freemapper"]
        );
        assert!(window.notice.is_none());
    }

    #[test]
    fn a_link_that_cannot_be_opened_is_shown_so_it_can_be_copied() {
        let (_root, window) = empty_window();
        let links = Arc::new(RecordingLinks(Mutex::new(Vec::new()), false));
        let mut window = window.with_links(links);

        window.open_link("https://github.com/HenryJobst/freemapper");

        assert_eq!(
            window.notice.as_deref(),
            Some("https://github.com/HenryJobst/freemapper")
        );
    }

    #[test]
    fn a_link_that_is_not_safe_never_reaches_the_system() {
        let (_root, window) = empty_window();
        let links = Arc::new(RecordingLinks(Mutex::new(Vec::new()), true));
        let mut window = window.with_links(links.clone());

        window.open_link("file:///etc/passwd");

        assert!(links.0.lock().unwrap().is_empty());
    }

    #[test]
    fn the_source_line_names_the_place_or_says_the_area_is_drawn() {
        let (_root, mut window) = empty_window();
        let mut area = boxed(13.30, 52.52, 13.32, 52.50);
        assert_eq!(window.source_text(&area), window.text("page-source-drawn"));

        area.source_id = Some("way/42".to_string());
        assert!(window.source_text(&area).contains("way/42"));

        window.place_names = vec![("way/42".to_string(), "Schulhof".to_string())];
        let said = window.source_text(&area);
        assert!(
            said.contains("Schulhof") && !said.contains("way/42"),
            "{said}"
        );
    }

    #[test]
    fn a_chosen_area_that_is_not_saved_says_the_preview_shows_the_old_one() {
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        assert_ne!(
            window.preview_text(),
            window.text("page-preview-area-unsaved")
        );

        window.choose(LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        });

        assert_eq!(
            window.preview_text(),
            window.text("page-preview-area-unsaved")
        );
    }

    #[test]
    fn a_run_without_files_says_so() {
        let lang = TEXTS.parse_lang_arg("de").unwrap();
        assert_eq!(
            result_lines(&lang, &[]),
            [TEXTS.text(&lang, "page-no-files", &[])]
        );
    }

    #[test]
    fn open_preview_hands_the_stored_picture_to_the_opener() {
        let (root, dir) = saved_project();
        green_preview(&dir, "anything");
        let opener = Arc::new(RecordingOpener(Mutex::new(Vec::new()), None));
        let mut window =
            window_with_opener(model_in(&dir, &root.path().join("cache")), opener.clone());

        window.open_preview();

        assert_eq!(
            *opener.0.lock().unwrap(),
            [freemapper::project::map_preview_path(&dir)]
        );
        assert!(window.notice.is_none());
    }

    #[test]
    fn open_preview_without_a_stored_picture_opens_nothing() {
        let (root, dir) = saved_project();
        let opener = Arc::new(RecordingOpener(Mutex::new(Vec::new()), None));
        let mut window =
            window_with_opener(model_in(&dir, &root.path().join("cache")), opener.clone());

        window.open_preview();

        assert!(opener.0.lock().unwrap().is_empty());
    }

    #[test]
    fn open_preview_tells_when_the_opener_fails() {
        let (root, dir) = saved_project();
        green_preview(&dir, "anything");
        let opener = Arc::new(RecordingOpener(
            Mutex::new(Vec::new()),
            Some("kein Programm".to_string()),
        ));
        let mut window = window_with_opener(model_in(&dir, &root.path().join("cache")), opener);

        window.open_preview();

        assert!(window.notice.as_deref().unwrap().contains("kein Programm"));
    }

    #[test]
    fn the_panel_with_the_training_map_and_its_views_draws() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        let before = histogram_of(&mut window);

        window.model.options_mut().training = true;
        let after = histogram_of(&mut window);

        assert_ne!(before, after, "the views did not change the picture");
    }

    #[test]
    fn the_ticked_views_and_the_typed_one_become_the_texts_of_the_run() {
        let choice = ViewChoice {
            no_paths: true,
            brown_only: true,
            no_north_lines: true,
            custom: " no:505,506 ".to_string(),
        };
        assert_eq!(
            choice.texts(true),
            ["no-paths", "brown-only", "no-north-lines", "no:505,506"]
        );
        assert_eq!(ViewChoice::default().texts(true), Vec::<String>::new());
    }

    #[test]
    fn without_paths_and_brown_only_are_left_out_on_other_maps_than_forest() {
        let choice = ViewChoice {
            no_paths: true,
            brown_only: true,
            no_north_lines: true,
            custom: String::new(),
        };
        assert_eq!(choice.texts(false), ["no-north-lines"]);
    }

    #[test]
    fn the_views_reach_the_runner_only_with_the_training_map() {
        let (root, dir) = saved_project();
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());
        model.views_mut().no_north_lines = true;

        model.options_mut().training = false;
        model.start().unwrap();
        finish(&mut model);
        model.options_mut().training = true;
        model.start().unwrap();
        finish(&mut model);

        let seen = runner.0.lock().unwrap();
        assert!(seen[0].training_views.is_empty());
        assert_eq!(seen[1].training_views.len(), 1);
    }

    #[test]
    fn a_view_that_does_not_parse_refuses_the_start_with_its_message() {
        let (root, dir) = saved_project();
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());
        model.options_mut().training = true;
        model.views_mut().custom = "no:abc".to_string();

        let refusal = model.start().unwrap_err();

        assert!(refusal.contains("abc"), "{refusal}");
        assert!(runner.0.lock().unwrap().is_empty());
    }

    #[test]
    fn the_scale_bar_and_sources_hint_at_the_pdf_they_need() {
        let mut options = RunOptions::default();
        assert_eq!(option_hints(&options), ["page-need-pdf"]);
        options.pdf = true;
        assert!(option_hints(&options).is_empty());
        options.pdf_sources = PdfSources::CreditOnly;
        assert_eq!(option_hints(&options), ["page-warn-credit-only"]);
        options.pdf = false;
        options.pdf_candidates = true;
        assert_eq!(option_hints(&options), ["page-warn-credit-only"]);
    }

    #[test]
    fn a_window_without_an_area_says_why_it_cannot_start() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("new");
        std::fs::create_dir_all(&dir).unwrap();
        let window = window_for(model_in(&dir, &root.path().join("cache")));
        assert_eq!(window.start_reason(), Some(window.text("page-why-no-area")));

        let (root, dir) = saved_project();
        let window = window_for(model_in(&dir, &root.path().join("cache")));
        assert_eq!(window.start_reason(), None);
    }

    #[test]
    fn saving_paper_frames_is_reported_so_the_window_can_tell_about_the_template() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        assert!(!model.save_terrain().unwrap());

        model.keep_frame(frame(PaperFormat::A4, 13.84, 52.53));
        assert!(model.save_terrain().unwrap());
        assert!(!model.save_terrain().unwrap());
    }

    #[test]
    fn the_content_help_in_the_window_does_not_claim_to_be_saved_with_the_area() {
        let de = TEXTS.text(
            &TEXTS.parse_lang_arg("de").unwrap(),
            "page-content-help",
            &[],
        );
        let cut = without_last_sentence(&de);
        assert!(!cut.contains("Gebiet gespeichert"), "{cut}");
        assert!(cut.ends_with("geht dem Profil vor."), "{cut}");
        assert_eq!(without_last_sentence("Nur ein Satz."), "Nur ein Satz.");
    }

    #[test]
    fn start_without_a_saved_project_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let mut model = model_in(&root.path().join("p"), &root.path().join("cache"));

        let refusal = model.start().unwrap_err();

        assert_eq!(
            refusal,
            TEXTS.text(&Lang::english(), "cli-run-no-project", &[])
        );
        assert!(model.job().is_none());
    }

    #[test]
    fn a_started_run_reports_its_lines_and_its_result() {
        let (root, dir) = saved_project();
        let mut model = model_with(&dir, &root.path().join("cache"), Arc::new(QuickRunner));

        model.start().unwrap();
        finish(&mut model);

        let job = model.job().unwrap();
        assert_eq!(job.state, JobState::Finished);
        assert_eq!(job.report.as_ref().unwrap().summary, "quick done");
        assert_eq!(model.lines(), ["fetching tiles"]);
    }

    #[test]
    fn the_chosen_options_reach_the_run() {
        let (root, dir) = saved_project();
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());

        model.options_mut().ocad = true;
        model.options_mut().pdf = true;
        model.start().unwrap();
        finish(&mut model);

        let seen = runner.0.lock().unwrap();
        assert!(seen[0].ocad && seen[0].pdf && !seen[0].offline);
    }

    #[test]
    fn force_is_dropped_while_no_map_exists() {
        let (root, dir) = saved_project();
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());

        model.options_mut().force = true;
        let started = model.start().unwrap();
        finish(&mut model);

        assert!(started.force_ignored);
        assert!(!runner.0.lock().unwrap()[0].force);
    }

    #[test]
    fn force_stays_when_a_map_exists() {
        let (root, dir) = saved_project();
        std::fs::write(freemapper::project::map_path(&dir), "<map/>").unwrap();
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());

        model.options_mut().force = true;
        let started = model.start().unwrap();
        finish(&mut model);

        assert!(!started.force_ignored);
        assert!(runner.0.lock().unwrap()[0].force);
    }

    /// A box of the given corners as an area.
    fn boxed(west: f64, north: f64, east: f64, south: f64) -> MapArea {
        crate::gui_map::area_of(crate::gui_map::LonLatBox {
            west,
            north,
            east,
            south,
        })
        .unwrap()
    }

    /// The area of the project, as the model reads it back.
    fn saved_box(model: &Model) -> crate::gui_map::LonLatBox {
        crate::gui_map::box_of(&model.saved_area().expect("a saved area"))
    }

    #[test]
    fn the_saved_area_is_the_one_of_the_project() {
        let (root, dir) = saved_project();
        let model = model_in(&dir, &root.path().join("cache"));
        let bounds = saved_box(&model);
        // The Clara-Zetkin school lies east of Berlin, in Brandenburg.
        assert!((13.8..13.9).contains(&bounds.west), "{bounds:?}");
        assert!((52.5..52.6).contains(&bounds.north), "{bounds:?}");
        assert!(bounds.west < bounds.east && bounds.south < bounds.north);
    }

    #[test]
    fn a_folder_without_a_project_has_no_area() {
        let root = tempfile::tempdir().unwrap();
        let model = model_in(root.path(), &root.path().join("cache"));
        assert!(model.saved_area().is_none());
    }

    #[test]
    fn an_area_in_berlin_is_checked_with_its_size_and_tiles() {
        let (root, dir) = saved_project();
        let model = model_in(&dir, &root.path().join("cache"));

        let check = model.check_area(&boxed(13.30, 52.52, 13.32, 52.50));

        assert_eq!(check.problem, None);
        // About 1.3 km by 2.2 km, plus the buffer on every side.
        assert!((1_300.0..4_500.0).contains(&check.width_m), "{check:?}");
        assert!((2_200.0..5_500.0).contains(&check.height_m), "{check:?}");
        assert!(!check.tiles.is_empty(), "{check:?}");
        assert!(check.megabytes > 0.0, "{check:?}");
        // Every tile has its four corners, near the area (a tile is 1 or 2 km wide).
        assert_eq!(check.outlines.len(), check.tiles.len());
        for corners in &check.outlines {
            assert!(
                corners
                    .iter()
                    .all(|(lon, lat)| (lon - 13.31).abs() < 0.1 && (lat - 52.51).abs() < 0.1)
            );
        }
    }

    #[test]
    fn an_area_that_is_too_large_says_so() {
        let (root, dir) = saved_project();
        let model = model_in(&dir, &root.path().join("cache"));

        let check = model.check_area(&boxed(12.0, 53.0, 14.0, 52.0));

        let problem = check.problem.expect("a problem");
        assert!(problem.contains("more than"), "{problem}");
        assert!(check.tiles.is_empty());
    }

    #[test]
    fn an_area_outside_the_supported_states_says_so() {
        let (root, dir) = saved_project();
        let model = model_in(&dir, &root.path().join("cache"));

        let check = model.check_area(&boxed(19.03, 47.51, 19.05, 47.49));

        let problem = check.problem.expect("a problem");
        assert!(
            problem.contains("outside the supported states"),
            "{problem}"
        );
    }

    #[test]
    fn a_saved_area_replaces_the_one_of_the_project() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));

        model.save_area(&boxed(13.30, 52.52, 13.32, 52.50)).unwrap();

        let bounds = saved_box(&model);
        assert!((bounds.west - 13.30).abs() < 1e-6 && (bounds.east - 13.32).abs() < 1e-6);
        assert!((bounds.north - 52.52).abs() < 1e-6 && (bounds.south - 52.50).abs() < 1e-6);
        // The rest of the project stays.
        assert_eq!(model.project().unwrap().unwrap().title, "P");
    }

    #[test]
    fn an_area_next_door_keeps_the_fetched_data() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));

        let saved = model.save_area(&boxed(13.84, 52.54, 13.85, 52.53)).unwrap();

        assert!(!saved.zone_changed && !saved.provider_changed, "{saved:?}");
    }

    #[test]
    fn an_area_in_another_utm_zone_says_that_the_data_is_fetched_again() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));

        // Mainz lies in zone 32, the project in zone 33.
        let saved = model.save_area(&boxed(8.26, 50.00, 8.28, 49.98)).unwrap();

        assert!(saved.zone_changed, "{saved:?}");
    }

    #[test]
    fn saving_is_refused_while_a_run_goes_on() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let before = saved_box(&model);
        model.start().unwrap();

        let refusal = model
            .save_area(&boxed(13.30, 52.52, 13.32, 52.50))
            .unwrap_err();

        assert!(refusal.contains("A run is going on"), "{refusal}");
        runner.release.store(true, Ordering::SeqCst);
        finish(&mut model);
        assert_eq!(saved_box(&model), before);
    }

    #[test]
    fn saving_is_refused_while_another_process_holds_the_folder() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        let before = saved_box(&model);
        let _held = crate::lock::acquire(&dir, crate::lock::Who::Cli).unwrap();

        let refusal = model
            .save_area(&boxed(13.30, 52.52, 13.32, 52.50))
            .unwrap_err();

        assert!(
            refusal.contains("another freemapper run is using this folder"),
            "{refusal}"
        );
        assert_eq!(saved_box(&model), before);
    }

    #[test]
    fn an_area_outside_the_supported_states_is_not_saved() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        let before = saved_box(&model);

        let refusal = model
            .save_area(&boxed(19.03, 47.51, 19.05, 47.49))
            .unwrap_err();

        assert!(
            refusal.contains("outside the supported states"),
            "{refusal}"
        );
        assert_eq!(saved_box(&model), before);
    }

    #[test]
    fn saving_without_a_project_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let mut model = model_in(root.path(), &root.path().join("cache"));

        let refusal = model
            .save_area(&boxed(13.30, 52.52, 13.32, 52.50))
            .unwrap_err();

        assert!(refusal.contains("no saved project"), "{refusal}");
    }

    #[test]
    fn saving_is_refused_when_another_program_changed_the_project_since_it_was_read() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        // Another program writes freemapper.toml after the window read it.
        set_map_area_with_content(&dir, &boxed(13.84, 52.54, 13.85, 52.53), None).unwrap();
        let theirs = saved_box(&model);

        let refusal = model
            .save_area(&boxed(13.30, 52.52, 13.32, 52.50))
            .unwrap_err();

        assert!(refusal.contains("changed in another window"), "{refusal}");
        assert_eq!(saved_box(&model), theirs, "their area must stay");
    }

    #[test]
    fn after_a_stale_refusal_the_next_save_goes_through() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        set_map_area_with_content(&dir, &boxed(13.84, 52.54, 13.85, 52.53), None).unwrap();
        let _ = model.save_area(&boxed(13.30, 52.52, 13.32, 52.50));

        model.save_area(&boxed(13.30, 52.52, 13.32, 52.50)).unwrap();

        let bounds = saved_box(&model);
        assert!((bounds.west - 13.30).abs() < 1e-6, "{bounds:?}");
    }

    #[test]
    fn two_saves_in_a_row_are_not_taken_for_a_foreign_change() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));

        model.save_area(&boxed(13.30, 52.52, 13.32, 52.50)).unwrap();
        model.save_area(&boxed(13.84, 52.54, 13.85, 52.53)).unwrap();
    }

    fn stored_terrain(dir: &Path) -> (Option<f64>, Option<f64>, Option<f64>) {
        let project = freemapper::project::ProjectFile::load(dir).unwrap();
        (
            project.contour_interval_m,
            project.steep_slope_deg,
            project.face_slope_deg,
        )
    }

    /// A saved sprint project.
    fn sprint_project() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("sprint");
        let date = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let area = boxed(THERE.0, THERE.1, THERE.2, THERE.3);
        init_project(&dir, &area, MapKind::Sprint, None, false, date, None).unwrap();
        (root, dir)
    }

    fn stored_photo(dir: &Path) -> PhotoVegetation {
        ProjectFile::load(dir).unwrap().photo_vegetation
    }

    #[test]
    fn the_photo_setting_of_the_project_is_taken_and_a_change_saved() {
        let (root, dir) = sprint_project();
        freemapper::project::set_photo_vegetation(&dir, PhotoVegetation::Candidates).unwrap();
        let mut model = model_in(&dir, &root.path().join("cache"));
        assert_eq!(model.terrain().photo, PhotoVegetation::Candidates);

        model.terrain_mut().photo = PhotoVegetation::Training;
        assert!(model.terrain_changed());
        model.save_terrain().unwrap();
        assert_eq!(stored_photo(&dir), PhotoVegetation::Training);

        model.terrain_mut().photo = PhotoVegetation::Off;
        model.save_terrain().unwrap();
        assert_eq!(stored_photo(&dir), PhotoVegetation::Off);
    }

    #[test]
    fn a_hidden_photo_choice_is_not_written_into_a_new_forest_map() {
        let (root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Sprint);
        window.model.terrain_mut().photo = PhotoVegetation::Training;
        window.model.set_draft_kind(MapKind::Forest);
        window.choose(there());

        assert!(window.save(), "{:?}", window.area_notice());

        let dir = root.path().join("new");
        assert_eq!(stored_photo(&dir), PhotoVegetation::Off);
        assert!(!window.model.settings_changed());
    }

    #[test]
    fn the_photo_choice_stays_while_the_kind_is_switched_back_and_forth() {
        let (root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Sprint);
        window.model.terrain_mut().photo = PhotoVegetation::Candidates;
        window.model.set_draft_kind(MapKind::Schoolyard);
        window.model.set_draft_kind(MapKind::Sprint);
        window.choose(there());

        assert!(window.save(), "{:?}", window.area_notice());

        let dir = root.path().join("new");
        assert_eq!(stored_photo(&dir), PhotoVegetation::Candidates);
    }

    #[test]
    fn a_hand_written_photo_value_of_another_kind_stays_through_a_save() {
        let (root, dir) = saved_project();
        let path = dir.join("freemapper.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("photo_vegetation = \"training\"\n{text}")).unwrap();
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.terrain_mut().contour = Some(2.0);

        model.save_terrain().unwrap();

        assert_eq!(stored_photo(&dir), PhotoVegetation::Training);
    }

    #[test]
    fn the_download_of_an_area_counts_the_photo_model_on_sprint_maps_only() {
        let (_root, mut window) = window_without_project();
        let area = boxed(THERE.0, THERE.1, THERE.2, THERE.3);
        for (kind, extra) in [(MapKind::Sprint, 98.0), (MapKind::Forest, 0.0)] {
            window.model.set_draft_kind(kind);
            window.model.terrain_mut().photo = PhotoVegetation::Off;
            let off = window.model.check_area(&area).megabytes;
            window.model.terrain_mut().photo = PhotoVegetation::Candidates;
            let on = window.model.check_area(&area).megabytes;
            assert!((on - off - extra).abs() < 1e-6, "{kind:?}: {on} - {off}");
        }
    }

    #[test]
    fn the_photo_list_shows_off_and_is_disabled_on_other_kinds_than_sprint() {
        let (_root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Sprint);
        window.model.terrain_mut().photo = PhotoVegetation::Candidates;
        let mut driven = Driven::new(window);
        click_text(&mut driven, "cli-gui-terrain-heading");
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(10));
            driven.frame();
        }
        let off = driven.window.text("page-photo-off");
        let candidates = driven.window.text("page-photo-candidates");
        let hint = driven.window.text("page-photo-hint");
        assert!(driven.named(&hint).is_some());
        assert!(!driven.named(&candidates).unwrap().is_disabled());
        assert!(driven.named(&off).is_none());

        driven.window.model.set_draft_kind(MapKind::Forest);
        driven.frame();

        assert!(driven.named(&candidates).is_none());
        assert!(driven.named(&off).unwrap().is_disabled());
        let kept = driven.window.model.terrain().photo;
        assert_eq!(kept, PhotoVegetation::Candidates);
    }

    #[test]
    fn the_terrain_settings_are_the_ones_of_the_project() {
        let (root, dir) = saved_project();
        freemapper::project::set_contour_interval(&dir, Some(5.0)).unwrap();
        freemapper::project::set_steep_slope(&dir, Some(55.0)).unwrap();

        let model = model_in(&dir, &root.path().join("cache"));

        let terrain = model.terrain();
        assert_eq!(terrain.contour, Some(5.0));
        assert_eq!(terrain.steep, Some(55.0));
        assert_eq!(terrain.face, None);
    }

    #[test]
    fn saving_the_terrain_writes_all_three_settings() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        *model.terrain_mut() = Terrain {
            contour: Some(2.5),
            steep: Some(65.0),
            face: Some(75.0),
            open_sources: true,
            photo: PhotoVegetation::Off,
        };

        model.save_terrain().unwrap();

        assert_eq!(stored_terrain(&dir), (Some(2.5), Some(65.0), Some(75.0)));
        assert!(ProjectFile::load(&dir).unwrap().open_sources_only);
    }

    #[test]
    fn automatic_takes_a_stored_setting_back() {
        let (root, dir) = saved_project();
        freemapper::project::set_contour_interval(&dir, Some(5.0)).unwrap();
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.terrain_mut().contour = None;

        model.save_terrain().unwrap();

        assert_eq!(stored_terrain(&dir).0, None);
    }

    #[test]
    fn a_threshold_out_of_range_is_refused_and_nothing_is_written() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.terrain_mut().contour = Some(5.0);
        model.terrain_mut().steep = Some(10.0);

        let refusal = model.save_terrain().unwrap_err();

        assert!(!refusal.is_empty());
        assert_eq!(stored_terrain(&dir), (None, None, None));
    }

    #[test]
    fn saving_the_terrain_is_refused_when_another_program_changed_the_project() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        freemapper::project::set_contour_interval(&dir, Some(1.0)).unwrap();
        model.terrain_mut().contour = Some(5.0);

        let refusal = model.save_terrain().unwrap_err();

        assert!(refusal.contains("changed in another window"), "{refusal}");
        assert_eq!(stored_terrain(&dir).0, Some(1.0), "their setting must stay");
    }

    #[test]
    fn saving_the_terrain_is_refused_while_a_run_goes_on() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());
        model.start().unwrap();
        model.terrain_mut().contour = Some(5.0);

        let refusal = model.save_terrain().unwrap_err();

        assert!(refusal.contains("A run is going on"), "{refusal}");
        runner.release.store(true, Ordering::SeqCst);
        finish(&mut model);
        assert_eq!(stored_terrain(&dir).0, None);
    }

    #[test]
    fn saving_the_terrain_without_a_project_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let mut model = model_in(root.path(), &root.path().join("cache"));

        let refusal = model.save_terrain().unwrap_err();

        assert!(refusal.contains("no saved project"), "{refusal}");
    }

    #[test]
    fn a_new_project_gets_the_terrain_chosen_before() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("neu");
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.terrain_mut().contour = Some(2.0);
        model.terrain_mut().face = Some(65.0);

        model
            .create_project(&boxed(13.30, 52.52, 13.32, 52.50))
            .unwrap();

        assert_eq!(stored_terrain(&dir), (Some(2.0), None, Some(65.0)));
    }

    #[test]
    fn the_terrain_counts_as_changed_only_when_it_differs_from_the_file() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        assert!(!model.terrain_changed());

        model.terrain_mut().steep = Some(55.0);
        assert!(model.terrain_changed());

        model.save_terrain().unwrap();
        assert!(!model.terrain_changed());
    }

    #[test]
    fn the_choices_keep_a_stored_value_that_the_list_does_not_offer() {
        assert_eq!(choices(&[1.0, 2.0, 2.5, 5.0], None), [1.0, 2.0, 2.5, 5.0]);
        assert_eq!(
            choices(&[45.0, 55.0, 65.0], Some(60.0)),
            [45.0, 55.0, 60.0, 65.0]
        );
        assert_eq!(choices(&[65.0, 75.0], Some(75.0)), [65.0, 75.0]);
    }

    #[test]
    fn a_choice_converts_to_a_key_and_back() {
        assert_eq!(key_of(None), 0);
        assert_eq!(value_of(key_of(Some(2.5))), Some(2.5));
        assert_eq!(value_of(key_of(Some(27.0))), Some(27.0));
        assert_eq!(value_of(0), None);
    }

    #[test]
    fn the_window_draws_the_terrain_choices_of_a_saved_project() {
        let (root, dir) = saved_project();
        freemapper::project::set_steep_slope(&dir, Some(60.0)).unwrap();
        let model = model_with(&dir, &root.path().join("cache"), Arc::new(QuickRunner));

        assert!(colours_drawn(&mut window_for(model)) > 8);
    }

    fn stored_content(dir: &Path) -> Option<ContentSettings> {
        freemapper::project::ProjectFile::load(dir).unwrap().content
    }

    #[test]
    fn the_content_settings_are_the_ones_of_the_project() {
        let (root, dir) = saved_project();
        let mut stored = ContentSettings::with_profile(Profile::Full);
        stored.set(Group::Walls, Some(Place::Off));
        freemapper::project::set_content(&dir, Some(stored.clone())).unwrap();

        let model = model_in(&dir, &root.path().join("cache"));

        assert_eq!(model.content(), &stored);
    }

    #[test]
    fn a_project_without_content_settings_shows_the_balanced_profile() {
        let (root, dir) = saved_project();

        let model = model_in(&dir, &root.path().join("cache"));

        assert_eq!(model.content().profile, Profile::Balanced);
        assert!(!model.settings_changed());
    }

    #[test]
    fn saving_writes_the_profile_and_the_group_choices() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.content_mut().profile = Profile::Safe;
        model.content_mut().set(Group::Trees, Some(Place::Map));
        assert!(model.settings_changed());

        model.save_terrain().unwrap();

        let stored = stored_content(&dir).unwrap();
        assert_eq!(stored.profile, Profile::Safe);
        assert_eq!(stored.choice(Group::Trees), Some(Place::Map));
        assert!(!model.settings_changed());
    }

    #[test]
    fn going_back_to_the_default_removes_the_content_table() {
        let (root, dir) = saved_project();
        freemapper::project::set_content(&dir, Some(ContentSettings::with_profile(Profile::Full)))
            .unwrap();
        let mut model = model_in(&dir, &root.path().join("cache"));
        *model.content_mut() = ContentSettings::default();

        model.save_terrain().unwrap();

        assert_eq!(stored_content(&dir), None);
    }

    #[test]
    fn saving_the_content_is_refused_when_another_program_changed_the_project() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        freemapper::project::set_content(&dir, Some(ContentSettings::with_profile(Profile::Full)))
            .unwrap();
        model.content_mut().profile = Profile::Safe;

        let refusal = model.save_terrain().unwrap_err();

        assert!(refusal.contains("changed in another window"), "{refusal}");
        assert_eq!(stored_content(&dir).unwrap().profile, Profile::Full);
    }

    #[test]
    fn a_new_project_gets_the_content_chosen_before() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("neu");
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.content_mut().profile = Profile::Full;
        model
            .content_mut()
            .set(Group::Fences, Some(Place::Candidates));

        model
            .create_project(&boxed(13.30, 52.52, 13.32, 52.50))
            .unwrap();

        let stored = stored_content(&dir).unwrap();
        assert_eq!(stored.profile, Profile::Full);
        assert_eq!(stored.choice(Group::Fences), Some(Place::Candidates));
    }

    fn frame(format: PaperFormat, lon: f64, lat: f64) -> PaperFrame {
        PaperFrame {
            format,
            orientation: Orientation::Landscape,
            lon,
            lat,
        }
    }

    fn stored_frames(dir: &Path) -> Vec<PaperFrame> {
        freemapper::project::ProjectFile::load(dir)
            .unwrap()
            .paper_frames
    }

    #[test]
    fn the_frames_are_the_ones_of_the_project() {
        let (root, dir) = saved_project();
        let kept = [frame(PaperFormat::A4, 13.84, 52.53)];
        freemapper::project::set_paper_frames(&dir, &kept).unwrap();

        let model = model_in(&dir, &root.path().join("cache"));

        assert_eq!(model.frames(), kept);
    }

    #[test]
    fn a_kept_frame_is_saved_with_the_settings_and_a_deleted_one_goes() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.keep_frame(frame(PaperFormat::A4, 13.84, 52.53));
        model.keep_frame(frame(PaperFormat::A5, 13.85, 52.52));
        assert!(model.settings_changed());

        model.save_terrain().unwrap();
        assert_eq!(stored_frames(&dir).len(), 2);
        assert!(!model.settings_changed());

        model.remove_frame(0);
        model.save_terrain().unwrap();
        assert_eq!(stored_frames(&dir), [frame(PaperFormat::A5, 13.85, 52.52)]);
    }

    #[test]
    fn removing_a_frame_that_is_not_there_does_nothing() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));

        model.remove_frame(3);

        assert!(model.frames().is_empty());
    }

    #[test]
    fn a_frame_centre_outside_the_globe_is_refused_and_nothing_is_written() {
        let (root, dir) = saved_project();
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.keep_frame(frame(PaperFormat::A4, 13.84, 95.0));
        model.terrain_mut().contour = Some(5.0);

        assert!(model.save_terrain().is_err());

        assert!(stored_frames(&dir).is_empty());
        assert_eq!(stored_terrain(&dir).0, None);
    }

    #[test]
    fn a_new_project_gets_the_frames_kept_before() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("neu");
        let mut model = model_in(&dir, &root.path().join("cache"));
        model.keep_frame(frame(PaperFormat::A3, 13.31, 52.51));

        model
            .create_project(&boxed(13.30, 52.52, 13.32, 52.50))
            .unwrap();

        assert_eq!(stored_frames(&dir), [frame(PaperFormat::A3, 13.31, 52.51)]);
    }

    #[test]
    fn the_frame_scale_is_the_one_of_the_project_or_of_the_draft() {
        let (root, dir) = saved_project();
        let saved = model_in(&dir, &root.path().join("cache"));
        assert_eq!(
            saved.scale(),
            freemapper::project::ProjectFile::load(&dir)
                .unwrap()
                .scale_denominator
        );

        let empty = tempfile::tempdir().unwrap();
        let mut draft = model_in(empty.path(), &root.path().join("cache"));
        draft.set_draft_kind(MapKind::Forest);
        assert_eq!(draft.scale(), MapKind::Forest.default_scale());
    }

    fn empty_window() -> (tempfile::TempDir, Window) {
        let root = tempfile::tempdir().unwrap();
        let model = model_in(root.path(), &root.path().join("cache"));
        let mut window = window_for(model);
        window.map.view = View::at(13.4, 52.52, 15);
        (root, window)
    }

    #[test]
    fn without_a_format_there_is_no_frame_to_place() {
        let (_root, mut window) = empty_window();
        window.pick_format(None);
        assert_eq!(window.placed_frame(), None);
        assert_eq!(window.placed_corners(), None);
    }

    #[test]
    fn a_chosen_format_puts_the_frame_in_the_middle_of_the_map() {
        let (_root, mut window) = empty_window();

        window.pick_format(Some(PaperFormat::A4));

        let placed = window.placed_frame().unwrap();
        assert_eq!(placed.format, PaperFormat::A4);
        assert!((placed.lon - 13.4).abs() < 1e-6 && (placed.lat - 52.52).abs() < 1e-6);
    }

    #[test]
    fn the_frame_goes_on_the_chosen_area_when_there_is_one() {
        let (_root, mut window) = empty_window();
        window.choose(LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        });

        window.pick_format(Some(PaperFormat::A5));

        let placed = window.placed_frame().unwrap();
        assert!((placed.lon - 13.31).abs() < 1e-6, "{placed:?}");
        assert!((placed.lat - 52.51).abs() < 0.01, "{placed:?}");
    }

    #[test]
    fn the_frame_has_the_ground_size_of_the_sheet_at_the_scale_of_the_project() {
        let (_root, mut window) = empty_window();
        window.pick_format(Some(PaperFormat::A4));
        let scale = f64::from(window.model.scale());

        let c = window.placed_corners().unwrap();
        let width = (c[1].0 - c[0].0).to_radians() * 6_371_008.8 * 52.52_f64.to_radians().cos();

        // A4 landscape is 297 mm wide.
        assert!(
            (width - 0.297 * scale).abs() < 0.01 * 0.297 * scale,
            "{width}"
        );
    }

    #[test]
    fn a_press_inside_the_frame_takes_it_and_dragging_moves_it() {
        let (_root, mut window) = empty_window();
        window.pick_format(Some(PaperFormat::A4));
        let before = window.placed_frame().unwrap();

        assert!(window.frame_press((5.0, 5.0)));
        window.frame_drag((55.0, 5.0));
        window.frame_release();

        let after = window.placed_frame().unwrap();
        assert!(after.lon > before.lon, "{before:?} {after:?}");
        assert!((after.lat - before.lat).abs() < 1e-9);
        // Let go: the frame stays where it is.
        window.frame_drag((300.0, 300.0));
        assert_eq!(window.placed_frame().unwrap(), after);
    }

    #[test]
    fn a_press_beside_the_frame_does_not_take_it() {
        let (_root, mut window) = empty_window();
        window.pick_format(Some(PaperFormat::A6));

        assert!(!window.frame_press((2000.0, 2000.0)));
    }

    #[test]
    fn keeping_the_frame_hands_it_to_the_model_and_keeps_the_format() {
        let (_root, mut window) = empty_window();
        window.pick_format(Some(PaperFormat::A4));
        let placed = window.placed_frame().unwrap();

        window.keep_placed();

        assert_eq!(window.model.frames(), [placed]);
        assert!(window.placed_frame().is_some());
    }

    #[test]
    fn keeping_without_a_format_does_nothing() {
        let (_root, mut window) = empty_window();

        window.keep_placed();

        assert!(window.model.frames().is_empty());
    }

    #[test]
    fn the_window_draws_the_frames_on_the_map() {
        let (root, dir) = saved_project();
        freemapper::project::set_paper_frames(&dir, &[frame(PaperFormat::A4, 13.84, 52.53)])
            .unwrap();
        let model = model_with(&dir, &root.path().join("cache"), Arc::new(QuickRunner));
        let mut window = window_for(model);
        window.pick_format(Some(PaperFormat::A3));

        assert!(colours_drawn(&mut window) > 8);
    }

    #[test]
    fn no_recorded_update_means_no_notice() {
        assert_eq!(update_notice_of(None::<(String, String)>), None);
    }

    #[test]
    fn a_recorded_update_carries_its_version_and_a_github_link() {
        let notice = update_notice_of(Some((
            "0.32.0".to_string(),
            "https://github.com/o/r/releases/tag/v0.32.0".to_string(),
        )))
        .unwrap();
        assert_eq!(notice.version, "0.32.0");
        assert_eq!(
            notice.notes.as_deref(),
            Some("https://github.com/o/r/releases/tag/v0.32.0")
        );
    }

    #[test]
    fn a_link_that_is_not_github_is_left_out() {
        let notice = update_notice_of(Some((
            "0.32.0".to_string(),
            "https://evil.example/x".to_string(),
        )))
        .unwrap();
        assert_eq!(notice.notes, None);
    }

    #[test]
    fn the_window_says_that_an_update_is_there() {
        let (_root, mut window) = empty_window();
        let plain = colours_drawn(&mut window);
        window.set_update(update_notice_of(Some(("9.9.9".to_string(), String::new()))));
        assert!(window.update_text().unwrap().contains("9.9.9"));
        assert!(colours_drawn(&mut window) >= plain);
    }

    /// A saved project in a driven window whose session offers 99.0.0.
    fn updating_window(
        installer: FakeInstaller,
    ) -> (tempfile::TempDir, Arc<UpdateSession>, Driven) {
        let (root, dir) = saved_project();
        let model = model_with(&dir, &root.path().join("cache"), Arc::new(QuickRunner));
        let mut window = window_for(model);
        let session = offering(installer);
        window.set_session(Arc::clone(&session));
        let mut driven = Driven::new(window);
        driven.frame();
        (root, session, driven)
    }

    #[test]
    fn later_closes_the_update_dialog_for_this_start() {
        let installer = FakeInstaller::default();
        let calls = Arc::clone(&installer.calls);
        let (_root, session, mut driven) = updating_window(installer);
        assert!(driven.window.update_text().unwrap().contains("99.0.0"));
        click_text(&mut driven, "page-update-later");
        assert!(!session.asks());
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        driven.frame();
        let label = driven.window.text("page-update-now");
        assert!(driven.named(&label).is_none());
    }

    #[test]
    fn update_now_installs_for_the_restart() {
        let installer = FakeInstaller::default();
        let calls = Arc::clone(&installer.calls);
        let (_root, session, mut driven) = updating_window(installer);
        click_text(&mut driven, "page-update-now");
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while session.restart_exe().is_none() {
            assert!(std::time::Instant::now() < deadline, "no install");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(cpui::App::close_requested(
            &mut driven.window,
            cpui::Window::MAIN
        ));
    }

    #[test]
    fn a_map_run_locks_update_now() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut window = window_for(model);
        window.set_session(offering(FakeInstaller::default()));
        let mut driven = Driven::new(window);
        driven.frame();
        let label = driven.window.text("page-update-now");
        assert!(!driven.named(&label).unwrap().is_disabled());

        let going = driven.window.text("cli-update-ui-run-going");
        assert!(driven.named(&going).is_none());
        driven.window.model.start().unwrap();
        driven.frame();

        assert!(driven.named(&label).unwrap().is_disabled());
        assert!(driven.named(&going).is_some());
        runner.release.store(true, Ordering::SeqCst);
        finish(&mut driven.window.model);
    }

    #[test]
    fn a_dialog_that_cannot_install_does_not_speak_of_the_run() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut window = window_for(model);
        window.set_session(offering(FakeInstaller {
            unwritable: Some("/opt/f".into()),
            ..Default::default()
        }));
        let mut driven = Driven::new(window);
        driven.window.model.start().unwrap();
        driven.frame();
        driven.frame();

        let going = driven.window.text("cli-update-ui-run-going");
        assert!(driven.named(&going).is_none());
        runner.release.store(true, Ordering::SeqCst);
        finish(&mut driven.window.model);
    }

    #[test]
    fn the_window_stays_open_during_an_install() {
        let (_root, session, mut driven) = updating_window(FakeInstaller::default());
        let mut close = || cpui::App::close_requested(&mut driven.window, cpui::Window::MAIN);
        assert!(close());
        session.begin(&JobHub::default()).unwrap();
        assert!(!close());
    }

    #[test]
    fn megabytes_read_as_gigabytes_from_a_thousand_on() {
        assert_eq!(megabytes_text(&Lang::english(), 350.2), "351 MB");
        assert_eq!(megabytes_text(&Lang::english(), 1536.0), "1.5 GB");
    }

    #[test]
    fn the_disk_line_names_free_and_needed_space() {
        let disk = serde_json::json!({
            "reserve_megabytes": 1024,
            "volumes": [{ "holds": ["cache"], "free_megabytes": 5000, "needed_megabytes": 300 }],
            "messages": [],
            "stops": false,
        });

        let (line, notice) = disk_texts(&disk, &Lang::english());

        assert_eq!(
            line.as_deref(),
            Some("Disk space: 4.9 GB free, about 300 MB needed")
        );
        assert_eq!(notice, None);
    }

    #[test]
    fn two_volumes_are_named() {
        let disk = serde_json::json!({
            "reserve_megabytes": 1024,
            "volumes": [
                { "holds": ["cache"], "free_megabytes": 5000, "needed_megabytes": 300 },
                { "holds": ["project"], "free_megabytes": 100, "needed_megabytes": 20 },
            ],
            "messages": [],
            "stops": false,
        });

        let (line, _) = disk_texts(&disk, &Lang::english());

        let line = line.unwrap();
        assert!(line.contains("cache: 4.9 GB free"), "{line}");
        assert!(line.contains("project folder: 100 MB free"), "{line}");
    }

    #[test]
    fn a_stop_and_a_skip_say_different_things_and_list_the_parts() {
        let mut disk = serde_json::json!({
            "reserve_megabytes": 1024,
            "volumes": [],
            "messages": ["no room for the orthophoto", "no room for the nDSM"],
            "stops": true,
        });
        let (_, stop) = disk_texts(&disk, &Lang::english());
        disk["stops"] = serde_json::json!(false);
        let (_, skip) = disk_texts(&disk, &Lang::english());

        let (stop, skip) = (stop.unwrap(), skip.unwrap());
        assert!(stop.contains("Not enough disk space") && skip.contains("Not everything fits"));
        assert!(stop.contains("no room for the orthophoto"), "{stop}");
        assert!(stop.contains("no room for the nDSM"), "{stop}");
        assert!(stop.contains("1.0 GB"), "{stop}");
    }

    #[test]
    fn an_unreadable_disk_says_so_and_shows_no_line() {
        let disk = serde_json::json!({ "error": "no such volume" });

        let (line, notice) = disk_texts(&disk, &Lang::english());

        assert_eq!(line, None);
        assert!(notice.unwrap().contains("no such volume"));
    }

    #[test]
    fn the_check_lists_what_is_downloaded() {
        let (root, dir) = saved_project();
        let model = model_in(&dir, &root.path().join("cache"));
        let area = model.saved_area().unwrap();

        let check = model.check_area(&area);

        assert!(!check.items.is_empty(), "{check:?}");
        assert!(check.items.iter().all(|i| !i.what.is_empty()));
        assert!(check.items.iter().any(|i| !i.cached && i.megabytes > 0.0));
        assert!(check.disk.is_some(), "{check:?}");
    }

    #[test]
    fn on_a_tiny_disk_the_parts_that_do_not_fit_are_marked() {
        let (root, dir) = saved_project();
        let model = model_on_a_tiny_disk(&dir, root.path(), Arc::new(QuickRunner));
        let area = model.saved_area().unwrap();

        let check = model.check_area(&area);

        assert!(
            check.items.iter().any(|i| !i.cached && !i.fits),
            "{check:?}"
        );
        assert!(check.no_room.is_some(), "{check:?}");
    }

    /// How many pixels each colour of a frame of the window fills.
    fn histogram_of(window: &mut Window) -> std::collections::HashMap<u32, usize> {
        let mut target = cpui::Offscreen::new(1180.0, 2600.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        ctx.frame(&mut target, window);
        let mut counts = std::collections::HashMap::new();
        for pixel in target.snapshot().pixels.iter() {
            *counts.entry(*pixel).or_insert(0_usize) += 1;
        }
        counts
    }

    fn green_preview(dir: &Path, fingerprint: &str) {
        let image = image::RgbaImage::from_pixel(400, 300, image::Rgba([10, 200, 30, 255]));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::WebP,
            )
            .unwrap();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(freemapper::project::map_preview_path(dir), bytes).unwrap();
        let record = freemapper::project::MapPreviewRecord {
            fingerprint: fingerprint.to_string(),
            content: ContentSettings::default(),
        };
        std::fs::write(
            dir.join("data/map-preview.json"),
            serde_json::to_vec(&record).unwrap(),
        )
        .unwrap();
    }

    fn fingerprint_of(dir: &Path) -> String {
        freemapper::project::project_fingerprint(
            &freemapper::project::ProjectFile::load(dir).unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn the_window_shows_the_stored_preview() {
        let (root, dir) = saved_project();
        let mut plain = window_for(model_in(&dir, &root.path().join("cache")));
        let before = histogram_of(&mut plain);
        green_preview(&dir, &fingerprint_of(&dir));

        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        let after = histogram_of(&mut window);

        let new_colour = after
            .iter()
            .any(|(colour, n)| !before.contains_key(colour) && *n > 100_000);
        assert!(new_colour, "the picture is not on the screen");
        assert_eq!(window.preview_text(), "As generated last.");
    }

    #[test]
    fn a_stale_preview_says_so() {
        let (root, dir) = saved_project();
        green_preview(&dir, "another fingerprint");

        let window = window_for(model_in(&dir, &root.path().join("cache")));

        assert!(
            window
                .preview_text()
                .contains("changed since the map was generated")
        );
    }

    #[test]
    fn without_a_map_the_preview_says_that_none_exists() {
        let (root, dir) = saved_project();

        let window = window_for(model_in(&dir, &root.path().join("cache")));

        assert_eq!(window.preview_text(), "No map generated yet.");
    }

    #[test]
    fn a_map_without_a_preview_says_it_comes_with_the_next_run() {
        let (root, dir) = saved_project();
        std::fs::write(freemapper::project::map_path(&dir), b"<map/>").unwrap();

        let window = window_for(model_in(&dir, &root.path().join("cache")));

        assert!(window.preview_text().contains("no preview yet"));
    }

    #[test]
    fn the_preview_is_loaded_again_when_a_run_ends() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        assert_eq!(window.preview_text(), "No map generated yet.");

        green_preview(&dir, &fingerprint_of(&dir));
        window.reload_preview();

        assert_eq!(window.preview_text(), "As generated last.");
    }

    /// Serves a blue tile for every address, and counts the requests.
    struct BlueTiles(Arc<Mutex<usize>>);

    impl TileSource for BlueTiles {
        fn fetch(&self, _key: crate::gui_tiles::Key) -> Option<Vec<u8>> {
            *self.0.lock().unwrap() += 1;
            let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 250, 255]));
            let mut bytes = Vec::new();
            image
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    image::ImageFormat::Png,
                )
                .unwrap();
            Some(bytes)
        }
    }

    fn aerial_layer(name: &str) -> crate::gui_aerial::AerialLayer {
        crate::gui_aerial::AerialLayer {
            name: name.to_string(),
            preview: crate::gui_aerial::PreviewInfo {
                wms: "https://example.org/wms".to_string(),
                layer: "dop".to_string(),
                format: "image/png".to_string(),
                params: Vec::new(),
                attribution: "© Agency {year}".to_string(),
                agency: "AG".to_string(),
            },
        }
    }

    fn window_with_aerial(requests: Arc<Mutex<usize>>) -> (tempfile::TempDir, Window) {
        let root = tempfile::tempdir().unwrap();
        let model = model_in(root.path(), &root.path().join("cache"));
        let window = window_for(model).with_aerial(
            vec![aerial_layer("Aerial photo Test (AG)")],
            Arc::new(move |_| Arc::new(BlueTiles(Arc::clone(&requests)))),
        );
        (root, window)
    }

    #[test]
    fn without_aerial_layers_the_map_has_only_openstreetmap() {
        let (_root, window) = empty_window();
        assert_eq!(window.layer_names(), ["OpenStreetMap"]);
        assert_eq!(window.attribution(), "© OpenStreetMap contributors");
    }

    #[test]
    fn the_aerial_layers_are_offered_after_openstreetmap() {
        let (_root, window) = window_with_aerial(Arc::default());
        assert_eq!(
            window.layer_names(),
            ["OpenStreetMap", "Aerial photo Test (AG)"]
        );
    }

    #[test]
    fn nothing_is_asked_of_an_aerial_service_until_it_is_chosen() {
        let requests = Arc::new(Mutex::new(0));
        let (_root, mut window) = window_with_aerial(Arc::clone(&requests));

        let _ = histogram_of(&mut window);
        std::thread::sleep(Duration::from_millis(100));

        assert_eq!(*requests.lock().unwrap(), 0);
    }

    #[test]
    fn choosing_an_aerial_layer_shows_its_tiles_and_its_credit() {
        let requests = Arc::new(Mutex::new(0));
        let (_root, mut window) = window_with_aerial(Arc::clone(&requests));
        let before = histogram_of(&mut window);

        window.select_layer(1);
        assert!(
            window.attribution().starts_with("© Agency 20"),
            "{}",
            window.attribution()
        );

        // Every round draws a whole window of 1180 x 2600 pixels in software; with the other
        // tests running beside it a round takes seconds, so the wait is generous. It ends as
        // soon as the tiles show.
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            let after = histogram_of(&mut window);
            let blue = after
                .iter()
                .any(|(colour, n)| !before.contains_key(colour) && *n > 100_000);
            if blue {
                break;
            }
            assert!(Instant::now() < deadline, "the aerial tiles never showed");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(*requests.lock().unwrap() > 0);
    }

    #[test]
    fn a_layer_number_that_does_not_exist_changes_nothing() {
        let (_root, mut window) = window_with_aerial(Arc::default());
        window.select_layer(7);
        assert_eq!(window.attribution(), "© OpenStreetMap contributors");
    }

    #[test]
    fn going_back_to_openstreetmap_restores_its_credit() {
        let (_root, mut window) = window_with_aerial(Arc::default());
        window.select_layer(1);
        window.select_layer(0);
        assert_eq!(window.attribution(), "© OpenStreetMap contributors");
    }

    /// A live worker that answers with a picture whose first pixel byte is the number of the
    /// profile, and logs what it was asked.
    fn fake_live(
        log: Arc<Mutex<Vec<Profile>>>,
        gate: Option<Arc<AtomicBool>>,
    ) -> crate::gui_live::LiveWorker {
        crate::gui_live::LiveWorker::start(Box::new(move |c| {
            log.lock().unwrap().push(c.profile);
            while gate.as_ref().is_some_and(|g| !g.load(Ordering::SeqCst)) {
                std::thread::sleep(Duration::from_millis(2));
            }
            let mark = match c.profile {
                Profile::Safe => 1,
                Profile::Balanced => 2,
                Profile::Full => 3,
            };
            Ok(crate::gui_tiles::Picture {
                width: 1,
                height: 1,
                rgba: vec![mark, 0, 0, 255],
            })
        }))
    }

    /// A window over a project with a fresh stored preview (placed with the default content).
    fn window_with_preview(log: Arc<Mutex<Vec<Profile>>>) -> (tempfile::TempDir, PathBuf, Window) {
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let window =
            window_for(model_in(&dir, &root.path().join("cache"))).with_live(fake_live(log, None));
        (root, dir, window)
    }

    /// Runs the live update until the answer to the last request is in.
    fn settle_live(window: &mut Window) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            window.update_live();
            if !window.live_computing() {
                return;
            }
            assert!(Instant::now() < deadline, "the live preview never came");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn nothing_is_computed_while_the_settings_are_the_ones_of_the_stored_preview() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (_root, _dir, mut window) = window_with_preview(Arc::clone(&log));

        window.update_live();
        std::thread::sleep(Duration::from_millis(50));

        assert!(log.lock().unwrap().is_empty());
        assert_eq!(window.preview_text(), "As generated last.");
    }

    #[test]
    fn changed_content_settings_ask_for_a_live_preview_and_show_it() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (_root, _dir, mut window) = window_with_preview(Arc::clone(&log));
        window.model.content_mut().profile = Profile::Full;

        settle_live(&mut window);

        assert_eq!(*log.lock().unwrap(), [Profile::Full]);
        assert_eq!(
            window.preview_text(),
            "With the settings on this page, not saved yet."
        );
        assert_eq!(window.preview_picture().unwrap().rgba[0], 3);
    }

    #[test]
    fn the_same_settings_are_asked_for_once() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (_root, _dir, mut window) = window_with_preview(Arc::clone(&log));
        window.model.content_mut().profile = Profile::Full;

        settle_live(&mut window);
        window.update_live();
        window.update_live();
        std::thread::sleep(Duration::from_millis(50));

        assert_eq!(log.lock().unwrap().len(), 1);
    }

    #[test]
    fn while_it_computes_the_page_says_so_and_keeps_the_picture() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let gate = Arc::new(AtomicBool::new(false));
        let (_root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let mut window = window_for(model_in(&dir, &_root.path().join("cache")))
            .with_live(fake_live(log, Some(Arc::clone(&gate))));
        let stored = window.preview_picture().unwrap();
        window.model.content_mut().profile = Profile::Full;

        window.update_live();

        assert_eq!(window.preview_text(), "Computing …");
        assert_eq!(window.preview_picture().unwrap(), stored);
        gate.store(true, Ordering::SeqCst);
    }

    #[test]
    fn the_old_picture_fades_while_a_new_one_is_computed() {
        let gate = Arc::new(AtomicBool::new(false));
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let mut window = window_for(model_in(&dir, &root.path().join("cache")))
            .with_live(fake_live(Arc::default(), Some(Arc::clone(&gate))));
        let before = histogram_of(&mut window);
        let picture = before
            .iter()
            .filter(|(_, n)| (20_000..180_000).contains(*n))
            .max_by_key(|(_, n)| **n)
            .map(|(colour, _)| *colour)
            .expect("the stored picture");

        window.model.content_mut().profile = Profile::Full;
        window.update_live();
        let while_computing = histogram_of(&mut window);
        gate.store(true, Ordering::SeqCst);

        assert!(
            while_computing.get(&picture).copied().unwrap_or(0) < 1_000,
            "the picture is not faded"
        );
    }

    #[test]
    fn the_preview_section_closes_on_a_click_and_opens_again() {
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let mut driven = Driven::new(window_for(model_in(&dir, &root.path().join("cache"))));
        assert!(
            shown(&driven, "page-preview-open").is_some(),
            "at the start"
        );

        click_text(&mut driven, "page-preview-heading");
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(10));
            driven.frame();
        }
        assert!(shown(&driven, "page-preview-open").is_none(), "closed");

        click_text(&mut driven, "page-preview-heading");
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(10));
            driven.frame();
        }
        assert!(shown(&driven, "page-preview-open").is_some(), "open again");
    }

    /// The pointer shape over the middle of the map.
    fn cursor_over_the_map(driven: &mut Driven) -> cpui::CursorIcon {
        let bounds = shown(driven, "page-layer-osm").unwrap().bounds().unwrap();
        driven.ctx.input.pointer = Some((
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        ));
        driven.frame();
        driven.frame();
        driven.cursor
    }

    /// Moves the map so that the frame being placed lies in the middle of it.
    fn centre_on_frame(driven: &mut Driven) {
        let (lon, lat) = driven.window.placing.centre.unwrap();
        driven.window.map.view = View::at(lon, lat, 15);
        driven.frame();
    }

    #[test]
    fn a_point_is_counted_from_the_middle_of_the_map_area() {
        let rect = Rect {
            x: 100.0,
            y: 40.0,
            w: 300.0,
            h: 200.0,
        };
        assert_eq!(from_the_middle(&rect, (250.0, 140.0)), (0.0, 0.0));
        assert_eq!(from_the_middle(&rect, (260.0, 130.0)), (10.0, -10.0));
    }

    #[test]
    fn the_pointer_over_the_map_follows_the_tool() {
        use cpui::CursorIcon;
        let (_root, _dir, _runner, mut driven) = driven_project();
        assert_eq!(cursor_over_the_map(&mut driven), CursorIcon::Default);

        driven.window.tool = Tool::Rectangle;
        assert_eq!(cursor_over_the_map(&mut driven), CursorIcon::Crosshair);

        driven.window.tool = Tool::Polygon;
        assert_eq!(cursor_over_the_map(&mut driven), CursorIcon::Crosshair);

        // Beside the map, over the panel, the pointer stays an arrow.
        let map = shown(&driven, "page-layer-osm").unwrap().bounds().unwrap();
        assert!(map.x1 < 1000.0, "{map:?}");
        driven.ctx.input.pointer = Some((1000.0, 300.0));
        driven.frame();
        driven.frame();
        assert_eq!(driven.cursor, CursorIcon::Default);
    }

    #[test]
    fn the_pointer_is_a_closed_hand_while_the_map_moves_and_not_while_a_rectangle_is_drawn() {
        use cpui::CursorIcon;
        let (_root, _dir, _runner, mut driven) = driven_project();
        cursor_over_the_map(&mut driven);
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.pressed = false;
        driven.frame();
        assert!(driven.window.map.panning());
        assert_eq!(driven.cursor, CursorIcon::Grabbing);

        driven.ctx.input.released = true;
        driven.ctx.input.down = false;
        driven.frame();
        driven.window.tool = Tool::Rectangle;
        cursor_over_the_map(&mut driven);
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.pressed = false;
        driven.frame();
        assert!(driven.window.map.dragging() && !driven.window.map.panning());
        assert_eq!(driven.cursor, CursorIcon::Crosshair);
    }

    #[test]
    fn the_pointer_shows_the_frame_that_can_be_moved() {
        use cpui::CursorIcon;
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.pick_format(Some(PaperFormat::A2));
        centre_on_frame(&mut driven);
        assert_eq!(cursor_over_the_map(&mut driven), CursorIcon::Move);

        // Held by a drag, wherever the pointer is.
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.pressed = false;
        assert!(driven.window.placing.grab.is_some());
        driven.ctx.input.pointer = Some((5.0, 5.0));
        driven.frame();
        assert_eq!(driven.cursor, CursorIcon::Move);
        driven.ctx.input.released = true;
        driven.ctx.input.down = false;
        driven.frame();
        driven.ctx.input.released = false;
        assert!(driven.window.placing.grab.is_none());

        // Not with a drawing tool on: the cross, and not while a run locks the frames.
        driven.window.tool = Tool::Rectangle;
        assert_eq!(cursor_over_the_map(&mut driven), CursorIcon::Crosshair);
    }

    #[test]
    fn a_running_run_locks_the_frame_and_so_its_pointer() {
        use cpui::CursorIcon;
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut driven = Driven::new(window_for(model));
        driven.window.pick_format(Some(PaperFormat::A2));
        centre_on_frame(&mut driven);
        assert_eq!(cursor_over_the_map(&mut driven), CursorIcon::Move);

        driven.window.start(&cpui::Waker::new(|| {}));

        assert_eq!(cursor_over_the_map(&mut driven), CursorIcon::Default);
        runner.release.store(true, Ordering::SeqCst);
    }

    #[test]
    fn a_running_run_keeps_asking_for_frames() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut window = window_for(model);
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&wakes);

        window.start(&cpui::Waker::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        }));

        let deadline = Instant::now() + Duration::from_secs(10);
        while wakes.load(Ordering::SeqCst) < 3 {
            assert!(Instant::now() < deadline, "the window was woken once only");
            std::thread::sleep(Duration::from_millis(20));
        }
        runner.release.store(true, Ordering::SeqCst);
    }

    /// The name of the control that has the keyboard focus.
    fn focused_name(driven: &Driven) -> Option<String> {
        let tree = driven.ctx.accessibility();
        let focus = tree.focus;
        tree.nodes
            .into_iter()
            .find(|(id, _)| *id == focus)
            .and_then(|(_, node)| node.label().map(str::to_string))
    }

    #[test]
    fn the_focus_goes_to_cancel_when_a_run_starts_and_to_the_folder_when_it_ends() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut driven = Driven::new(window_for(model));

        // Not by a click on the button: that would leave the focus where the button was.
        assert_eq!(focused_name(&driven), None);
        driven.window.start(&cpui::Waker::new(|| {}));
        driven.frame();
        driven.frame();
        assert_eq!(
            focused_name(&driven),
            Some(driven.window.text("page-run-cancel"))
        );
        // Once only: what the user focuses next keeps the focus.
        click_text(&mut driven, "cli-gui-log-wrap");
        driven.frame();
        driven.frame();
        assert_eq!(
            focused_name(&driven),
            Some(driven.window.text("cli-gui-log-wrap"))
        );

        runner.release.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + Duration::from_secs(10);
        while driven.window.running() {
            assert!(Instant::now() < deadline, "the run did not end");
            std::thread::sleep(Duration::from_millis(10));
            driven.frame();
        }
        driven.frame();
        driven.frame();
        assert_eq!(
            focused_name(&driven),
            Some(driven.window.text("page-open-folder"))
        );
        click_text(&mut driven, "cli-gui-log-wrap");
        driven.frame();
        driven.frame();
        assert_ne!(
            focused_name(&driven),
            Some(driven.window.text("page-open-folder"))
        );
    }

    #[test]
    fn going_back_to_the_stored_settings_shows_the_stored_picture_again() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (_root, _dir, mut window) = window_with_preview(log);
        let stored = window.preview_picture().unwrap();
        window.model.content_mut().profile = Profile::Full;
        settle_live(&mut window);

        window.model.content_mut().profile = Profile::Balanced;
        window.update_live();

        assert_eq!(window.preview_text(), "As generated last.");
        assert_eq!(window.preview_picture().unwrap(), stored);
    }

    #[test]
    fn settings_that_are_saved_but_not_generated_say_so() {
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        freemapper::project::set_content(&dir, Some(ContentSettings::with_profile(Profile::Full)))
            .unwrap();
        // Saving content does not change what the fingerprint counts.
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut window =
            window_for(model_in(&dir, &root.path().join("cache"))).with_live(fake_live(log, None));

        settle_live(&mut window);

        assert_eq!(
            window.preview_text(),
            "With the saved settings, not generated in a run yet."
        );
    }

    #[test]
    fn a_preview_that_does_not_fit_the_project_is_not_computed_again() {
        let (root, dir) = saved_project();
        green_preview(&dir, "another fingerprint");
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut window = window_for(model_in(&dir, &root.path().join("cache")))
            .with_live(fake_live(Arc::clone(&log), None));
        window.model.content_mut().profile = Profile::Full;

        window.update_live();
        std::thread::sleep(Duration::from_millis(50));

        assert!(log.lock().unwrap().is_empty());
        assert!(
            window
                .preview_text()
                .contains("changed since the map was generated")
        );
    }

    #[test]
    fn nothing_is_computed_while_a_run_goes_on() {
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let runner = Arc::new(GatedRunner::default());
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());
        model.start().unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut window = window_for(model).with_live(fake_live(Arc::clone(&log), None));
        window.model.content_mut().profile = Profile::Full;

        window.update_live();
        std::thread::sleep(Duration::from_millis(50));

        assert!(log.lock().unwrap().is_empty());
        assert!(
            window
                .preview_text()
                .contains("updates the image when the run ends")
        );
        runner.release.store(true, Ordering::SeqCst);
    }

    #[test]
    fn a_refusal_is_shown_in_place_of_the_picture_text() {
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let worker = crate::gui_live::LiveWorker::start(Box::new(|_| {
            Err("another program uses this folder".to_string())
        }));
        let mut window = window_for(model_in(&dir, &root.path().join("cache"))).with_live(worker);
        window.model.content_mut().profile = Profile::Full;

        settle_live(&mut window);

        assert_eq!(window.preview_text(), "another program uses this folder");
    }

    #[test]
    fn after_a_run_the_live_state_starts_over() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (_root, _dir, mut window) = window_with_preview(log);
        window.model.content_mut().profile = Profile::Full;
        settle_live(&mut window);

        window.reload_preview();
        window.model.content_mut().profile = Profile::Balanced;
        window.update_live();

        assert_eq!(window.preview_text(), "As generated last.");
    }

    #[test]
    fn the_folder_is_locked_while_the_run_goes_on() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let mut model = model_with(&dir, &root.path().join("cache"), runner.clone());

        model.start().unwrap();
        let during = crate::lock::acquire(&dir, crate::lock::Who::Cli);
        runner.release.store(true, Ordering::SeqCst);
        finish(&mut model);
        let after = crate::lock::acquire(&dir, crate::lock::Who::Cli);

        assert!(
            during.is_err(),
            "a terminal run must wait for the window's run"
        );
        assert!(after.is_ok(), "the lock goes with the run");
    }

    #[test]
    fn a_running_run_can_be_cancelled() {
        let (root, dir) = saved_project();
        let mut model = model_with(
            &dir,
            &root.path().join("cache"),
            Arc::new(GatedRunner::default()),
        );

        model.start().unwrap();
        model.cancel();
        finish(&mut model);

        assert_eq!(model.job().unwrap().state, JobState::Cancelled);
    }

    #[test]
    fn start_is_refused_while_another_process_holds_the_folder() {
        let (root, dir) = saved_project();
        let held = crate::lock::acquire(&dir, crate::lock::Who::Cli).unwrap();
        let mut model = model_with(&dir, &root.path().join("cache"), Arc::new(QuickRunner));

        let refusal = model.start().unwrap_err();

        assert!(
            refusal.contains("another freemapper run is using this folder"),
            "{refusal}"
        );
        assert!(refusal.contains("the terminal"), "{refusal}");
        drop(held);
        assert!(model.job().is_none());
    }

    #[test]
    fn start_is_refused_when_the_disk_cannot_hold_the_download() {
        let (root, dir) = saved_project();
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let mut model = model_on_a_tiny_disk(&dir, root.path(), runner.clone());

        let refusal = model.start().unwrap_err();

        assert!(refusal.contains("disk space"), "{refusal}");
        assert!(model.job().is_none());
        assert!(runner.0.lock().unwrap().is_empty());
        assert!(
            !dir.join(crate::lock::LOCK_NAME).exists(),
            "no lock for a run that never starts"
        );
    }

    #[test]
    fn offline_the_disk_does_not_stop_the_run() {
        let (root, dir) = saved_project();
        let mut model = model_on_a_tiny_disk(&dir, root.path(), Arc::new(QuickRunner));

        model.options_mut().offline = true;
        model.start().unwrap();
        finish(&mut model);

        assert_eq!(model.job().unwrap().state, JobState::Finished);
    }

    #[test]
    fn sizes_are_shown_in_the_unit_that_fits() {
        assert_eq!(human_size(&Lang::english(), 10), "10 B");
        assert_eq!(human_size(&Lang::english(), 1536), "1.5 KB");
        assert_eq!(human_size(&Lang::english(), 5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn a_result_file_reads_like_on_the_page() {
        let file = ResultFile {
            kind: "map",
            relative_path: "p.omap".to_string(),
            bytes: 10,
        };
        assert_eq!(file_line(&Lang::english(), &file), "p.omap (map, 10 B)");
    }

    #[test]
    fn a_step_reads_like_on_the_page() {
        let line = step_line(&Lang::english(), Step::Derive, 2, 3);
        assert_eq!(line, "Step 2 of 3: Computing templates");
    }

    #[test]
    fn the_summary_names_title_kind_and_scale() {
        let (root, dir) = saved_project();
        let model = model_in(&dir, &root.path().join("cache"));

        let summary = model.project().unwrap().unwrap();

        assert_eq!(summary.title, "P"); // `init_project` derives the title from the folder name
        assert_eq!(summary.kind, "schoolyard");
        assert_eq!(summary.scale, 1000);
    }

    #[test]
    fn no_project_file_is_no_summary_and_a_broken_one_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("p");
        std::fs::create_dir_all(&dir).unwrap();
        let model = model_in(&dir, &root.path().join("cache"));
        assert_eq!(model.project(), Ok(None));

        std::fs::write(dir.join("freemapper.toml"), "this is = not [valid").unwrap();
        assert!(model.project().is_err());
    }

    /// The number of different colours in a frame of the window: a blank frame has one.
    fn colours_drawn(window: &mut Window) -> usize {
        let mut target = cpui::Offscreen::new(560.0, 760.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        ctx.frame(&mut target, window);
        let mut seen = std::collections::HashSet::new();
        seen.extend(target.snapshot().pixels.iter().copied());
        seen.len()
    }

    /// Tiles that never come: no test asks the network.
    struct NoTiles;

    impl TileSource for NoTiles {
        fn fetch(&self, _key: crate::gui_tiles::Key) -> Option<Vec<u8>> {
            None
        }
    }

    /// Places from a list; a search for "fail" fails.
    struct FakePlaces {
        hits: Vec<PlaceHit>,
        area: MapArea,
    }

    impl PlaceFinder for FakePlaces {
        fn find(&self, query: &str) -> Result<Vec<PlaceHit>, String> {
            match query {
                "fail" => Err("Nominatim does not answer".to_string()),
                "nothing" => Ok(Vec::new()),
                _ => Ok(self.hits.clone()),
            }
        }

        fn area(&self, _osm_id: &str) -> Result<MapArea, String> {
            Ok(self.area.clone())
        }
    }

    fn school_places() -> FakePlaces {
        let hit = |id: &str, area: bool| PlaceHit {
            osm_id: id.to_string(),
            name: "School".to_string(),
            display_name: format!("School, {id}"),
            has_area: area,
        };
        FakePlaces {
            hits: vec![hit("way/1", true), hit("node/2", false)],
            area: crate::gui_map::area_of_ring(&[(13.30, 52.50), (13.34, 52.50), (13.32, 52.53)])
                .unwrap(),
        }
    }

    fn window_for(model: Model) -> Window {
        Window::new(
            model,
            Arc::new(FakeOpener),
            Arc::new(NoTiles),
            Arc::new(school_places()),
        )
    }

    /// Waits for the background search or lookup to answer.
    fn settle(window: &mut Window) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            window.poll_places();
            if window.search_rx.is_none() && window.lookup_rx.is_none() {
                return;
            }
            assert!(Instant::now() < deadline, "the places did not answer");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A window over a folder that has no project yet.
    fn window_without_project() -> (tempfile::TempDir, Window) {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("new");
        let window = window_for(model_in(&dir, &root.path().join("cache")));
        (root, window)
    }

    /// The colours of the pixels in one column of a frame of the window.
    fn column_colours(window: &mut Window, x: u32) -> std::collections::HashSet<u32> {
        let mut target = cpui::Offscreen::new(1100.0, 2600.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        ctx.frame(&mut target, window);
        let snapshot = target.snapshot();
        (0..snapshot.height)
            .map(|y| snapshot.pixels[(y * snapshot.width + x) as usize])
            .collect()
    }

    /// The frame of the window at its starting size.
    fn frame_of(window: &mut Window) -> Vec<u32> {
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        ctx.frame(&mut target, window);
        ctx.frame(&mut target, window);
        target.snapshot().pixels.to_vec()
    }

    /// The panel's part of such a frame: its 460 pixels at the right.
    fn panel_of(frame: &[u32]) -> Vec<&[u32]> {
        frame.chunks(1180).map(|row| &row[720..]).collect()
    }

    /// A window drawn off screen, operated through what it tells assistive technology.
    struct Driven {
        target: cpui::Offscreen,
        ctx: cpui::Context,
        window: Window,
        /// The pointer shape the last frame asked for.
        cursor: cpui::CursorIcon,
    }

    impl Driven {
        fn new(window: Window) -> Driven {
            let mut driven = Driven {
                target: cpui::Offscreen::new(1180.0, 3200.0, 1.0).unwrap(),
                ctx: cpui::Context::new(cpui::Theme::light()),
                window,
                cursor: cpui::CursorIcon::Default,
            };
            driven.frame();
            driven
        }

        fn frame(&mut self) {
            self.cursor = self.ctx.frame(&mut self.target, &mut self.window).cursor;
        }

        /// Tiles arrive from their threads at any time and redraw the map as well: stops counting
        /// them, so that only what the test does raises the revision.
        fn ignore_tiles(&mut self) {
            self.window.arrived = Arc::default();
            self.window.seen = 0;
        }

        fn find(
            &self,
            wanted: impl Fn(&cpui::accesskit::Node) -> bool,
        ) -> Option<cpui::accesskit::Node> {
            let tree = self.ctx.accessibility();
            tree.nodes.into_iter().map(|(_, n)| n).find(|n| wanted(n))
        }

        fn named(&self, name: &str) -> Option<cpui::accesskit::Node> {
            self.find(|n| n.label() == Some(name) || n.value() == Some(name))
        }

        fn click(&mut self, name: &str) {
            let node = self.named(name).unwrap_or_else(|| panic!("no {name}"));
            let at = node.bounds().unwrap();
            self.ctx.input.pointer = Some((
                ((at.x0 + at.x1) / 2.0) as f32,
                ((at.y0 + at.y1) / 2.0) as f32,
            ));
            self.frame();
            self.ctx.input.pressed = true;
            self.ctx.input.down = true;
            self.frame();
            self.ctx.input.released = true;
            self.ctx.input.down = false;
            self.frame();
        }
    }

    const THERE: (f64, f64, f64, f64) = (13.30, 52.52, 13.32, 52.50);

    fn there() -> crate::gui_map::LonLatBox {
        crate::gui_map::box_of(&boxed(THERE.0, THERE.1, THERE.2, THERE.3))
    }

    /// A saved project in a driven window, and the options of every run it starts.
    fn driven_project() -> (tempfile::TempDir, PathBuf, Arc<RecordingRunner>, Driven) {
        let (root, dir) = saved_project();
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let driven = Driven::new(window_for(model));
        (root, dir, runner, driven)
    }

    fn click_text(driven: &mut Driven, id: &str) {
        let label = driven.window.text(id);
        driven.click(&label);
    }

    /// The download of the area depends on it, so the view is drawn anew.
    #[test]
    fn switching_the_open_sources_redraws() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.choose(there());
        driven.frame();
        click_text(&mut driven, "cli-gui-terrain-heading");
        driven.ignore_tiles();
        let before = driven.window.revision;

        // The section slides open: clicked too early, the box is not yet where it says.
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(20));
            driven.frame();
        }
        click_text(&mut driven, "page-open-sources");

        assert!(driven.window.model.terrain().open_sources);
        assert!(driven.window.revision > before);
    }

    #[test]
    fn a_run_saves_the_chosen_area_and_settings_first() {
        let (_root, dir, runner, mut driven) = driven_project();
        driven.window.choose(there());
        driven.window.model.terrain_mut().contour = Some(2.0);
        driven.frame();

        click_text(&mut driven, "page-run-start");
        finish(&mut driven.window.model);

        let saved = saved_box(&driven.window.model);
        assert!((saved.west - THERE.0).abs() < 1e-6, "{saved:?}");
        assert_eq!(stored_terrain(&dir).0, Some(2.0));
        assert_eq!(runner.0.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_run_does_not_start_over_a_change_from_outside() {
        let (_root, dir, runner, mut driven) = driven_project();
        driven.window.model.terrain_mut().contour = Some(2.0);
        set_map_area_with_content(&dir, &boxed(13.84, 52.54, 13.85, 52.53), None).unwrap();
        driven.frame();

        // Twice: only a click on "Save" settles the conflict.
        click_text(&mut driven, "page-run-start");
        click_text(&mut driven, "page-run-start");

        assert!(driven.window.model.job().is_none());
        assert!(runner.0.lock().unwrap().is_empty());
        assert_eq!(stored_terrain(&dir).0, None);

        click_text(&mut driven, "page-save");
        click_text(&mut driven, "page-run-start");
        finish(&mut driven.window.model);
        assert_eq!(runner.0.lock().unwrap().len(), 1);
    }

    /// Shift off: presses on the map, moves and lets go.
    fn drag_map(driven: &mut Driven) {
        driven.ctx.input.pointer = Some((200.0, 300.0));
        driven.frame();
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.pointer = Some((320.0, 420.0));
        driven.frame();
        driven.ctx.input.released = true;
        driven.ctx.input.down = false;
        driven.frame();
    }

    #[test]
    fn a_drag_with_the_rectangle_tool_chooses_an_area_and_a_drag_without_does_not() {
        let (_root, _dir, _runner, mut driven) = driven_project();

        drag_map(&mut driven);
        assert!(driven.window.chosen.is_none());

        driven.window.tool = Tool::Rectangle;
        drag_map(&mut driven);
        assert!(driven.window.chosen.is_some());
    }

    #[test]
    fn without_a_tool_a_drag_on_the_frame_moves_the_frame_and_not_the_map() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.pick_format(Some(PaperFormat::ALL[0]));
        driven.frame();
        let (centre, map) = (driven.window.placing.centre, driven.window.map.view.center);
        // The frame was placed in the middle of the map.
        let node = driven.named("OpenStreetMap").unwrap().bounds().unwrap();
        let (x, y) = (
            ((node.x0 + node.x1) / 2.0) as f32,
            ((node.y0 + node.y1) / 2.0) as f32,
        );
        driven.ctx.input.pointer = Some((x, y));
        driven.frame();
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.pointer = Some((x + 60.0, y + 40.0));
        driven.frame();
        driven.ctx.input.released = true;
        driven.ctx.input.down = false;
        driven.frame();

        assert_ne!(driven.window.placing.centre, centre);
        assert_eq!(driven.window.map.view.center, map);
    }

    #[test]
    fn saving_the_settings_alone_does_not_speak_of_paper_frames() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.model.terrain_mut().contour = Some(2.0);

        driven.window.save();

        let said = driven.window.text("page-saved");
        assert_eq!(driven.window.area_notice(), Some(&Ok(said)));
    }

    #[test]
    fn an_unchanged_project_can_be_saved_again_like_on_the_page() {
        let (_root, dir, _runner, mut driven) = driven_project();
        let before = std::fs::read(dir.join("freemapper.toml")).unwrap();
        let save = driven.window.text("page-save");
        assert!(!driven.named(&save).unwrap().is_disabled());

        click_text(&mut driven, "page-save");

        let said = driven.window.text("page-saved");
        assert_eq!(driven.window.area_notice(), Some(&Ok(said)));
        assert_eq!(std::fs::read(dir.join("freemapper.toml")).unwrap(), before);
    }

    #[test]
    fn a_project_without_an_area_has_nothing_to_save_until_it_is_changed() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        click_text(&mut driven, "page-clear");
        let save = driven.window.text("page-save");
        assert!(driven.named(&save).unwrap().is_disabled());

        driven.window.model.terrain_mut().contour = Some(2.0);
        driven.frame();

        assert!(!driven.named(&save).unwrap().is_disabled());
    }

    #[test]
    fn the_title_map_is_not_the_name_of_a_section_as_well() {
        let (_root, _dir, _runner, driven) = driven_project();
        let map = driven.window.text("page-settings");
        let count = driven
            .ctx
            .accessibility()
            .nodes
            .into_iter()
            .filter(|(_, n)| n.label() == Some(map.as_str()) || n.value() == Some(map.as_str()))
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn the_map_shows_the_area_that_another_program_saved() {
        let (_root, dir, _runner, mut driven) = driven_project();
        set_map_area_with_content(&dir, &boxed(13.84, 52.54, 13.85, 52.53), None).unwrap();
        driven.window.model.terrain_mut().contour = Some(2.0);
        driven.frame();

        click_text(&mut driven, "page-save");

        let saved = driven.window.map.saved().unwrap();
        assert!((saved.east - 13.85).abs() < 1e-6, "{saved:?}");
    }

    #[test]
    fn the_sections_open_with_their_fields() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        let inside = ["page-paper-help", "page-content-profile-legend"];
        for id in inside {
            let label = driven.window.text(id);
            assert!(driven.named(&label).is_none(), "{id} before");
        }

        // The sections open over a few frames and move what is below them.
        for header in ["page-paper-format", "page-content-heading"] {
            click_text(&mut driven, header);
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(10));
                driven.frame();
            }
        }

        for id in inside {
            let label = driven.window.text(id);
            assert!(driven.named(&label).is_some(), "{id}");
        }
    }

    #[test]
    fn a_saved_polygon_is_shown_with_its_own_outline() {
        let (root, dir) = saved_project();
        let ring = [(13.30, 52.50), (13.32, 52.50), (13.31, 52.52)];
        set_map_area_with_content(&dir, &area_of_ring(&ring).unwrap(), None).unwrap();

        let window = window_for(model_in(&dir, &root.path().join("cache")));

        assert_eq!(window.map.saved_outline().len(), 3);
    }

    #[test]
    fn saving_a_polygon_shows_its_outline_as_the_saved_one() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven
            .window
            .choose_ring(vec![(13.30, 52.50), (13.32, 52.50), (13.31, 52.52)]);

        driven.window.save();

        assert_eq!(driven.window.map.saved_outline().len(), 3);
    }

    #[test]
    fn the_tool_turns_off_once_an_area_is_drawn() {
        let (_root, mut window) = window_without_project();
        window.tool = Tool::Rectangle;
        window.map_click((-30.0, -20.0));
        assert!(window.tool == Tool::Rectangle);
        window.map_click((30.0, 20.0));
        assert!(window.tool == Tool::Move);

        window.tool = Tool::Polygon;
        for at in [(-40.0, 40.0), (40.0, 40.0), (0.0, -40.0)] {
            window.map_click(at);
        }
        window.finish_polygon();
        assert!(window.tool == Tool::Move);
    }

    #[test]
    fn a_second_click_on_the_third_corner_closes_the_polygon() {
        let (_root, mut window) = window_without_project();
        window.tool = Tool::Polygon;
        for at in [(-40.0, 40.0), (40.0, 40.0), (0.0, -40.0), (0.0, -40.0)] {
            window.map_click(at);
        }
        assert_eq!(window.map.outline().map(<[_]>::len), Some(3));
    }

    #[test]
    fn a_line_follows_the_pointer_from_the_last_corner() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.window.tool = Tool::Polygon;
        driven.window.map_click((-40.0, 40.0));
        assert!(driven.window.map.rubber_band().is_none());

        driven.ctx.input.pointer = Some((200.0, 300.0));
        driven.frame();
        driven.frame();

        let (from, to) = driven.window.map.rubber_band().expect("a line");
        assert_eq!(from, driven.window.map.corners()[0]);
        assert_ne!(from, to);
        driven.window.cancel_drawing();
        assert!(driven.window.map.rubber_band().is_none());
    }

    #[test]
    fn clear_removes_the_saved_area_from_the_map_and_stops_the_run() {
        let (_root, dir, _runner, mut driven) = driven_project();

        click_text(&mut driven, "page-clear");
        driven.frame();

        assert!(driven.window.map.saved().is_none());
        assert_eq!(
            driven.window.start_reason(),
            Some(driven.window.text("page-why-no-area"))
        );
        assert!(
            ProjectFile::load(&dir).unwrap().area().is_ok(),
            "the file stays"
        );

        driven.window.choose(there());
        assert_eq!(driven.window.start_reason(), None);
    }

    #[test]
    fn escape_and_backspace_work_without_the_map_having_the_focus() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.window.tool = Tool::Polygon;
        driven.window.map_click((-40.0, 40.0));
        driven.window.map_click((40.0, 40.0));

        driven.ignore_tiles();
        let revision = driven.window.revision;
        driven.ctx.input.keys.push(cpui::Key::Backspace);
        driven.frame();
        assert_eq!(driven.window.map.corners().len(), 1);
        assert!(driven.window.revision > revision, "Backspace");

        driven.ignore_tiles();
        let revision = driven.window.revision;
        driven.ctx.input.keys.push(cpui::Key::Escape);
        driven.frame();
        assert!(driven.window.map.corners().is_empty());
        assert!(driven.window.tool == Tool::Move);
        assert!(driven.window.revision > revision, "Escape");
    }

    #[test]
    fn backspace_in_the_search_box_leaves_the_polygon_alone() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.window.tool = Tool::Polygon;
        driven.window.map_click((-40.0, 40.0));
        driven.frame();
        let input = driven
            .find(|n| n.role() == cpui::accesskit::Role::TextInput)
            .expect("the search box");
        let at = input.bounds().unwrap();
        driven.ctx.input.pointer = Some(((at.x0 + 5.0) as f32, (at.y0 + 5.0) as f32));
        driven.frame();
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.released = true;
        driven.ctx.input.down = false;
        driven.frame();

        driven.ctx.input.keys.push(cpui::Key::Backspace);
        driven.frame();

        assert_eq!(driven.window.map.corners().len(), 1);
    }

    #[test]
    fn backspace_in_the_field_for_own_views_leaves_the_polygon_alone() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.tool = Tool::Polygon;
        driven.window.map_click((-40.0, 40.0));
        driven.window.model.options_mut().training = true;
        driven.window.model.views_mut().custom = "no:505".to_string();
        driven.frame();
        let field = driven
            .find(|n| n.role() == cpui::accesskit::Role::TextInput && n.value() == Some("no:505"))
            .expect("the field for own views");
        let at = field.bounds().unwrap();
        driven.ctx.input.pointer = Some(((at.x0 + 5.0) as f32, (at.y0 + 5.0) as f32));
        driven.frame();
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.released = true;
        driven.ctx.input.down = false;
        driven.frame();

        driven.ctx.input.keys.push(cpui::Key::Backspace);
        driven.frame();

        assert_eq!(driven.window.map.corners().len(), 1);
    }

    #[test]
    fn the_line_stays_when_the_pointer_leaves_the_map() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.window.tool = Tool::Polygon;
        driven.window.map_click((-40.0, 40.0));
        driven.ctx.input.pointer = Some((200.0, 300.0));
        driven.frame();
        driven.frame();
        let line = driven.window.map.rubber_band();
        assert!(line.is_some());

        // Over the panel.
        driven.ctx.input.pointer = Some((1000.0, 300.0));
        driven.frame();
        driven.frame();

        assert_eq!(driven.window.map.rubber_band(), line);
    }

    #[test]
    fn a_new_project_asks_for_kind_scale_and_title() {
        let (_root, window) = window_without_project();
        let driven = Driven::new(window);

        for id in ["page-kind", "page-scale", "page-map-title"] {
            let label = driven.window.text(id);
            assert!(driven.named(&label).is_some(), "{id}");
        }
    }

    #[test]
    fn every_side_of_the_saved_polygon_is_drawn() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        // No side lies on the rectangle around the polygon.
        let ring = [
            (13.30, 52.51),
            (13.31, 52.52),
            (13.32, 52.51),
            (13.31, 52.50),
        ];
        let polygon = area_of_ring(&ring).unwrap();
        let rectangle = boxed(THERE.0, THERE.1, THERE.2, THERE.3);
        let mut draw = |area: &MapArea| {
            window.map.set_saved(Some(area));
            window.map.view = View::at(13.31, 52.51, 14);
            window.revision += 1;
            window.arrived = Arc::default();
            window.seen = 0;
            let mut target = cpui::Offscreen::new(1100.0, 760.0, 1.0).unwrap();
            let mut ctx = cpui::Context::new(cpui::Theme::light());
            ctx.frame(&mut target, &mut window);
            target.snapshot().pixels.to_vec()
        };

        let with = draw(&polygon);
        let without = draw(&rectangle);

        // Four sides of some 220 pixels, two pixels wide: one side alone stays far below.
        // The green of the saved area, which only the outline of the polygon adds here.
        let green = without
            .iter()
            .zip(&with)
            .filter(|(a, b)| a != b && **b == 0xff16_a34a)
            .count();
        assert!(green > 500, "{green}");
    }

    #[test]
    fn the_map_darkens_what_is_not_covered_until_the_box_is_unticked() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.ignore_tiles();
        driven
            .window
            .outlines
            .set(freemapper::coverage::coverage())
            .unwrap();
        // Brussels, which no region covers.
        let brussels = |window: &mut Window, zoom: i32| {
            window.map.view.zoom = zoom;
            window.map.view.center = crate::gui_map::lonlat_to_world(4.35, 50.85, zoom);
            window.revision += 1;
        };
        let changed = |driven: &mut Driven, zoom: i32| {
            brussels(&mut driven.window, zoom);
            driven.frame();
            let with = driven.target.snapshot().pixels.to_vec();
            click_text(driven, "page-coverage-layer");
            brussels(&mut driven.window, zoom);
            driven.frame();
            let without = driven.target.snapshot().pixels.to_vec();
            click_text(driven, "page-coverage-layer");
            with.iter().zip(&without).filter(|(a, b)| a != b).count()
        };

        assert!(changed(&mut driven, 9) > 100_000);
        // Up to the last zoom level before the limit it is drawn, from the limit on it is not.
        assert!(changed(&mut driven, COVERAGE_HIDDEN_FROM - 1) > 100_000);
        assert!(changed(&mut driven, COVERAGE_HIDDEN_FROM) < 5_000);
        // Close up the map is clear again: only the checkbox itself changes.
        assert!(changed(&mut driven, 14) < 5_000);
    }

    #[test]
    fn a_region_is_named_in_its_middle_where_the_name_fits() {
        let (across, down) = ((100.0, 300.0), (50.0, 150.0));
        assert_eq!(label_spot(across, down, 100.0), Some((150.0, 100.0)));
        assert!(label_spot(across, down, 200.0).is_some(), "just fits");
        assert_eq!(label_spot(across, down, 201.0), None);
    }

    #[test]
    fn ticking_the_coverage_box_draws_the_map_again() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.frame();
        let before = driven.window.revision;

        click_text(&mut driven, "page-coverage-layer");

        assert!(driven.window.revision > before);
    }

    #[test]
    fn a_window_with_coverage_makes_the_outlines_once_it_can_be_woken() {
        let (_root, window) = window_with_aerial(Arc::default());
        let mut driven = Driven::new(window.with_coverage());
        for _ in 0..600 {
            if driven.window.outlines.get().is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        driven.frame();

        assert!(driven.window.outlines.get().is_some());
    }

    /// The nodes whose text is `id`'s.
    fn shown(driven: &Driven, id: &str) -> Option<cpui::accesskit::Node> {
        let label = driven.window.text(id);
        driven.named(&label)
    }

    fn top_of(driven: &Driven, id: &str) -> f64 {
        shown(driven, id)
            .unwrap_or_else(|| panic!("no {id}"))
            .bounds()
            .unwrap()
            .y0
    }

    #[test]
    fn an_opened_project_shows_what_its_saved_area_needs() {
        let (_root, _dir, _runner, driven) = driven_project();

        assert!(shown(&driven, "page-download-details").is_some());
    }

    #[test]
    fn clear_removes_the_summary_of_the_saved_area() {
        let (_root, _dir, _runner, mut driven) = driven_project();

        driven.window.clear_choice();
        driven.frame();

        assert!(shown(&driven, "page-download-details").is_none());
    }

    #[test]
    fn scale_bar_and_sources_are_shown_but_off_without_a_print() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        let o = driven.window.model.options_mut();
        (o.pdf, o.pdf_candidates, o.training) = (false, false, false);
        driven.frame();

        let bar = shown(&driven, "page-opt-scale-bar").expect("the scale bar");
        assert!(bar.is_disabled());

        driven.window.model.options_mut().training = true;
        driven.frame();

        let bar = shown(&driven, "page-opt-scale-bar").expect("the scale bar");
        assert!(!bar.is_disabled());
        assert!(shown(&driven, "page-need-pdf").is_none());
    }

    #[test]
    fn a_saved_project_shows_kind_scale_and_title_as_fixed() {
        let (_root, _dir, _runner, driven) = driven_project();

        for id in [
            "page-kind",
            "page-scale",
            "page-map-title",
            "page-settings-fixed",
        ] {
            assert!(shown(&driven, id).is_some(), "{id}");
        }
        assert!(shown(&driven, "page-schoolyard").is_some());
    }

    #[test]
    fn replacing_the_map_is_offered_only_when_there_is_one() {
        let (_root, dir, _runner, mut driven) = driven_project();
        assert!(shown(&driven, "page-opt-force").is_none());

        let map = map_path(&dir);
        std::fs::create_dir_all(map.parent().unwrap()).unwrap();
        std::fs::write(map, "").unwrap();
        driven.frame();

        assert!(shown(&driven, "page-opt-force").is_some());
    }

    #[test]
    fn a_full_disk_stops_the_start_unless_offline() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven
            .window
            .saved_check
            .as_mut()
            .expect("the saved area")
            .1
            .disk_stops = true;

        assert_eq!(
            driven.window.start_reason(),
            Some(driven.window.text("page-why-disk"))
        );

        driven.window.model.options_mut().offline = true;
        assert_eq!(driven.window.start_reason(), None);
    }

    #[test]
    fn a_cancelled_run_says_that_there_are_no_files() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner);
        let mut driven = Driven::new(window_for(model));

        driven.window.model.start().unwrap();
        driven.window.model.cancel();
        finish(&mut driven.window.model);
        driven.frame();

        assert!(shown(&driven, "page-no-files").is_some());
    }

    #[test]
    fn the_preview_comes_after_the_run() {
        let (_root, _dir, _runner, driven) = driven_project();

        let summary = top_of(&driven, "page-summary");
        let run = top_of(&driven, "page-run-heading");
        let preview = top_of(&driven, "page-preview-heading");

        assert!(summary < run && run < preview, "{summary} {run} {preview}");
    }

    /// A run during which the project file gets a line, as a fetch writes its record.
    struct WritingRunner;

    impl PipelineRunner for WritingRunner {
        fn run(
            &self,
            dir: &Path,
            options: &RunOptions,
            cache: &Cache,
            control: &RunControl,
            progress: &mut dyn FnMut(Event),
        ) -> Result<RunReport, anyhow::Error> {
            let path = dir.join("freemapper.toml");
            let written = std::fs::read_to_string(&path)? + "\n# written by the run\n";
            std::fs::write(path, written)?;
            QuickRunner.run(dir, options, cache, control, progress)
        }
    }

    #[test]
    fn what_the_run_writes_is_no_change_from_outside() {
        let (root, dir) = saved_project();
        let model = model_with(&dir, &root.path().join("cache"), Arc::new(WritingRunner));
        let mut driven = Driven::new(window_for(model));
        click_text(&mut driven, "page-run-start");
        finish(&mut driven.window.model);
        driven.frame();

        driven.window.model.terrain_mut().contour = Some(2.0);

        assert!(driven.window.save());
        assert!(!driven.window.model.conflict());
        assert_eq!(stored_terrain(&dir).0, Some(2.0));
    }

    #[test]
    fn a_folder_given_by_a_relative_path_is_opened_by_its_full_one() {
        let root = tempfile::tempdir().unwrap();
        let model = model_in(Path::new("some/project"), &root.path().join("cache"));

        assert!(model.dir.is_absolute(), "{}", model.dir.display());
        assert!(model.dir.ends_with("some/project"));
    }

    #[test]
    fn the_window_stays_open_while_a_run_goes_on_and_says_why() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut driven = Driven::new(window_for(model));
        driven.window.model.start().unwrap();
        driven.frame();

        assert!(!cpui::App::close_requested(
            &mut driven.window,
            cpui::Window::MAIN
        ));
        driven.frame();
        assert!(shown(&driven, "cli-gui-close-running").is_some());

        runner.release.store(true, Ordering::SeqCst);
        finish(&mut driven.window.model);
        assert!(cpui::App::close_requested(
            &mut driven.window,
            cpui::Window::MAIN
        ));
    }

    #[test]
    fn what_changes_the_map_asks_for_a_new_drawing() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        let before = driven.window.revision;

        driven.window.choose_place(area_of(there()).unwrap());
        assert!(driven.window.revision > before, "a chosen place");

        driven.window.tool = Tool::Polygon;
        driven.window.map_click((-40.0, 40.0));
        driven.frame();
        // A tile that arrives raises the revision too.
        std::thread::sleep(Duration::from_millis(100));
        driven.frame();
        driven.ignore_tiles();
        let before = driven.window.revision;
        click_text(&mut driven, "page-polygon");
        assert!(driven.window.revision > before, "a tool turned off");
    }

    #[test]
    fn another_scale_asks_for_a_new_drawing() {
        let (_root, mut window) = window_without_project();
        // A kind with several scales.
        window.model.set_draft_kind(MapKind::Forest);
        let mut driven = Driven::new(window);
        let kind = driven.window.model.draft().kind;
        let now = driven.window.model.draft().scale;
        let other = *kind.allowed_scales().iter().find(|&&s| s != now).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        driven.frame();
        driven.ignore_tiles();
        let before = driven.window.revision;

        driven.click(&now.to_string());
        driven.frame();
        driven.click(&other.to_string());
        driven.frame();

        assert_eq!(driven.window.model.draft().scale, other);
        assert!(driven.window.revision > before);
    }

    #[test]
    fn a_file_that_is_repaired_is_read_again() {
        let (_root, dir, _runner, mut driven) = driven_project();
        let path = dir.join("freemapper.toml");
        let good = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, "broken = [").unwrap();
        driven.window.model.terrain_mut().contour = Some(2.0);
        assert!(!driven.window.save());
        driven.frame();
        assert!(shown(&driven, "page-run-start").is_none());

        std::fs::write(&path, good).unwrap();
        driven.ignore_tiles();
        let before = driven.window.revision;
        driven.frame();
        driven.frame();

        assert!(shown(&driven, "page-run-start").is_some());
        assert!(driven.window.revision > before, "the map is drawn again");
        // The edited value stayed, and only a click on "Save" writes it.
        assert!(driven.window.model.conflict());
        click_text(&mut driven, "page-save");
        assert_eq!(stored_terrain(&dir).0, Some(2.0));
    }

    #[test]
    fn a_new_project_shows_its_folder_the_run_and_the_preview() {
        let (_root, window) = window_without_project();
        let driven = Driven::new(window);

        for id in ["page-run-heading", "page-run-start", "page-preview-heading"] {
            assert!(shown(&driven, id).is_some(), "{id}");
        }
        let dir = driven.window.model.dir.display().to_string();
        assert!(driven.named(&dir).is_some(), "the folder");
    }

    #[test]
    fn a_run_of_a_new_project_creates_it_first() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("new");
        let runner = Arc::new(RecordingRunner(Mutex::new(Vec::new())));
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut driven = Driven::new(window_for(model));
        driven.window.choose(there());
        driven.frame();

        click_text(&mut driven, "page-run-start");
        finish(&mut driven.window.model);

        assert!(dir.join("freemapper.toml").exists());
        assert_eq!(runner.0.lock().unwrap().len(), 1);
    }

    fn settle_places(driven: &mut Driven) {
        settle(&mut driven.window);
        driven.frame();
    }

    #[test]
    fn a_failed_search_says_why_and_not_that_nothing_was_found() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.window.query = "fail".to_string();
        driven.window.search();
        settle_places(&mut driven);

        assert!(shown(&driven, "page-no-results").is_none());
        let why = driven.find(|n| {
            n.label()
                .or(n.value())
                .is_some_and(|t| t.contains("Nominatim does not answer"))
        });
        assert!(why.is_some());

        driven.window.query = "nothing".to_string();
        driven.window.search();
        settle_places(&mut driven);
        assert!(shown(&driven, "page-no-results").is_some());
        assert_eq!(driven.window.search_error, None);
    }

    #[test]
    fn a_place_that_is_being_loaded_is_announced() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        let (_tx, rx) = std::sync::mpsc::channel();
        driven.window.lookup_rx = Some(rx);
        driven.frame();

        assert!(shown(&driven, "page-searching").is_some());
    }

    #[test]
    fn a_rectangle_being_dragged_is_drawn_over_a_chosen_outline() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven
            .window
            .choose_ring(vec![(13.30, 52.50), (13.32, 52.50), (13.31, 52.52)]);
        driven.window.map.view = View::at(13.31, 52.51, 12);
        driven.window.tool = Tool::Rectangle;
        driven.window.revision += 1;
        driven.frame();
        driven.ignore_tiles();
        let before = driven.target.snapshot().pixels.to_vec();

        driven.ctx.input.pointer = Some((60.0, 200.0));
        driven.frame();
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.pointer = Some((300.0, 420.0));
        driven.frame();

        // A point inside the dragged rectangle, away from the polygon and the toolbar.
        let at = 230 * 1180 + 80;
        assert_ne!(driven.target.snapshot().pixels[at], before[at]);
    }

    #[test]
    fn a_new_frame_starts_on_the_saved_area_and_is_wholly_in_view() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        let saved = saved_box(&driven.window.model);
        driven.window.map.view = View::at(2.0, 48.0, 18);

        driven.window.pick_format(Some(PaperFormat::A2));

        let (lon, lat) = driven.window.placing.centre.unwrap();
        assert!((lon - (saved.west + saved.east) / 2.0).abs() < 1e-9);
        assert!((lat - (saved.south + saved.north) / 2.0).abs() < 1e-9);
        let view = driven.window.map.view;
        let (width, height) = driven.window.viewport;
        for (lon, lat) in driven.window.placed_corners().unwrap() {
            let (x, y) = lonlat_to_world(lon, lat, view.zoom);
            assert!((x - view.center.0).abs() <= width / 2.0, "{x}");
            assert!((y - view.center.1).abs() <= height / 2.0, "{y}");
        }
    }

    #[test]
    fn no_live_picture_while_another_area_is_not_saved() {
        let (root, dir) = saved_project();
        green_preview(&dir, &fingerprint_of(&dir));
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        window.model.content_mut().profile = Profile::Full;
        assert!(window.wants_live().is_some());

        window.choose(there());
        assert!(window.wants_live().is_none());

        window.clear_choice();
        assert!(window.wants_live().is_none());
    }

    #[test]
    fn a_picture_keeps_its_shape_in_the_preview_box() {
        assert_eq!(preview_box(800, 400), (420.0, 210.0));
        assert_eq!(preview_box(400, 1600), (140.0, 560.0));
    }

    #[test]
    fn the_scale_bar_has_its_help() {
        let (_root, _dir, _runner, driven) = driven_project();

        assert!(shown(&driven, "page-help-scale-bar").is_some());
    }

    #[test]
    fn a_run_that_has_no_step_yet_says_that_it_starts() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut driven = Driven::new(window_for(model));
        driven.window.model.start().unwrap();
        driven.frame();

        assert!(shown(&driven, "page-starting").is_some());
        runner.release.store(true, Ordering::SeqCst);
        finish(&mut driven.window.model);
    }

    #[test]
    fn a_finished_run_says_so_and_names_the_folder() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        click_text(&mut driven, "page-run-start");
        finish(&mut driven.window.model);
        driven.frame();

        assert!(shown(&driven, "page-result-done").is_some());
        let dir = driven.window.model.dir.display().to_string();
        let tree = driven.ctx.accessibility();
        let named = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.label().or(n.value()) == Some(dir.as_str()))
            .count();
        assert_eq!(named, 2, "at the top and above the files");
    }

    /// The corners of the frame being placed, as pixels from the middle of the map.
    fn placed_on_screen(window: &Window) -> Vec<(f64, f64)> {
        let view = window.map.view;
        window
            .placed_corners()
            .unwrap()
            .iter()
            .map(|&(lon, lat)| {
                let (x, y) = lonlat_to_world(lon, lat, view.zoom);
                (x - view.center.0, y - view.center.1)
            })
            .collect()
    }

    #[test]
    fn a_frame_beside_the_view_is_brought_into_it() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        let saved = saved_box(&driven.window.model);
        let middle = (saved.south + saved.north) / 2.0;
        driven.window.viewport = (900.0, 900.0);
        // As high as the area, but far to the east.
        driven.window.map.view = View::at(saved.east + 0.1, middle, 16);

        driven.window.pick_format(Some(PaperFormat::A4));

        for (x, y) in placed_on_screen(&driven.window) {
            assert!(x.abs() <= 450.0 && y.abs() <= 450.0, "{x} {y}");
        }
    }

    /// A frame that sticks out of the view by less than the size of the view is still brought in:
    /// the test of "inside" compares with half the view, not with twice it.
    fn a_frame_a_little_beyond_the_view_is_brought_into_it(viewport: (f64, f64), along_x: bool) {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.viewport = viewport;
        driven.window.pick_format(Some(PaperFormat::A6));
        let placed = driven.window.placed_frame().unwrap();
        // A zoom at which the frame is well inside the view, with room to push it aside.
        let mut zoom = 16;
        let reach = loop {
            driven.window.map.view = View::at(placed.lon, placed.lat, zoom);
            let reach = placed_on_screen(&driven.window)
                .iter()
                .fold((0.0_f64, 0.0_f64), |r, &(x, y)| {
                    (r.0.max(x.abs()), r.1.max(y.abs()))
                });
            if reach.0 < viewport.0 / 4.0 && reach.1 < viewport.1 / 4.0 {
                break reach;
            }
            zoom -= 1;
            assert!(zoom > 2, "{reach:?}");
        };
        // Pushed so far that the far corners lie 50 pixels beyond half the view, which is
        // still less than twice the view.
        if along_x {
            driven.window.map.view.center.0 += viewport.0 / 2.0 + 50.0 - reach.0;
        } else {
            driven.window.map.view.center.1 += viewport.1 / 2.0 + 50.0 - reach.1;
        }
        assert!(
            placed_on_screen(&driven.window)
                .iter()
                .any(|&(x, y)| { x.abs() > viewport.0 / 2.0 || y.abs() > viewport.1 / 2.0 }),
            "the frame has to start outside the view"
        );

        driven.window.show_placed();

        for (x, y) in placed_on_screen(&driven.window) {
            assert!(
                x.abs() <= viewport.0 / 2.0 && y.abs() <= viewport.1 / 2.0,
                "{x} {y}"
            );
        }
    }

    #[test]
    fn a_frame_a_little_beyond_the_width_of_the_view_is_brought_into_it() {
        a_frame_a_little_beyond_the_view_is_brought_into_it((500.0, 900.0), true);
    }

    #[test]
    fn a_frame_a_little_beyond_the_height_of_the_view_is_brought_into_it() {
        a_frame_a_little_beyond_the_view_is_brought_into_it((900.0, 500.0), false);
    }

    #[test]
    fn a_frame_that_is_too_large_gets_room_around_it_both_ways() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        let saved = saved_box(&driven.window.model);
        let centre = (
            (saved.west + saved.east) / 2.0,
            (saved.south + saved.north) / 2.0,
        );
        driven.window.viewport = (4000.0, 4000.0);
        driven.window.map.view = View::at(centre.0, centre.1, 17);
        driven.window.pick_format(Some(PaperFormat::A2));
        let reach = |window: &Window| {
            placed_on_screen(window)
                .iter()
                .fold((0.0_f64, 0.0_f64), |r, &(x, y)| {
                    (r.0.max(x.abs()), r.1.max(y.abs()))
                })
        };
        let (half_width, half_height) = reach(&driven.window);

        // A view that is just a tenth wider, or higher, than the frame.
        for size in [
            (4000.0, half_height * 2.2),
            (half_width * 2.2, 4000.0),
            (half_width * 1.8, 4000.0),
        ] {
            driven.window.viewport = size;
            driven.window.map.view = View::at(centre.0 + 1.0, centre.1, 17);
            driven.window.show_placed();

            let (x, y) = reach(&driven.window);
            assert!(x <= size.0 * 0.4 && y <= size.1 * 0.4, "{size:?}: {x} {y}");
        }
    }

    #[test]
    fn only_a_running_run_turns_the_waiting_sign() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut driven = Driven::new(window_for(model));
        let turning = |driven: &Driven| {
            driven
                .find(|n| n.role() == cpui::accesskit::Role::ProgressIndicator)
                .is_some()
        };
        driven.window.model.start().unwrap();
        driven.frame();
        assert!(turning(&driven));

        runner.release.store(true, Ordering::SeqCst);
        finish(&mut driven.window.model);
        driven.frame();
        assert!(!turning(&driven));
    }

    #[test]
    fn a_frame_above_the_view_is_brought_into_it() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        let saved = saved_box(&driven.window.model);
        let middle = (saved.west + saved.east) / 2.0;
        driven.window.viewport = (900.0, 900.0);
        // As far east as the area, but far to the south.
        driven.window.map.view = View::at(middle, saved.south - 0.1, 16);

        driven.window.pick_format(Some(PaperFormat::A4));

        for (x, y) in placed_on_screen(&driven.window) {
            assert!(x.abs() <= 450.0 && y.abs() <= 450.0, "{x} {y}");
        }
    }

    #[test]
    fn a_frame_that_fits_leaves_the_view_alone() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        let saved = saved_box(&driven.window.model);
        driven.window.viewport = (900.0, 900.0);
        let view = View::at(
            (saved.west + saved.east) / 2.0,
            (saved.south + saved.north) / 2.0,
            16,
        );
        driven.window.map.view = view;

        driven.window.pick_format(Some(PaperFormat::A4));

        assert_eq!(driven.window.map.view.zoom, view.zoom);
        assert_eq!(driven.window.map.view.center, view.center);
    }

    #[test]
    fn a_run_that_ended_before_its_first_step_does_not_say_that_it_starts() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner);
        let mut driven = Driven::new(window_for(model));
        driven.window.model.start().unwrap();
        driven.window.model.cancel();
        finish(&mut driven.window.model);
        driven.frame();

        assert!(shown(&driven, "page-starting").is_none());
    }

    fn contains(driven: &Driven, part: &str) -> bool {
        driven
            .find(|n| n.label().or(n.value()).is_some_and(|t| t.contains(part)))
            .is_some()
    }

    #[test]
    fn an_area_that_is_too_large_still_shows_its_size() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven
            .window
            .choose(crate::gui_map::box_of(&boxed(13.0, 52.8, 13.6, 52.4)));
        driven.frame();

        assert!(driven.window.check().unwrap().problem.is_some());
        assert!(contains(&driven, "Size with buffer"));
    }

    #[test]
    fn an_existing_map_is_noted_without_a_usable_area_too() {
        let (_root, dir, _runner, mut driven) = driven_project();
        let map = map_path(&dir);
        std::fs::create_dir_all(map.parent().unwrap()).unwrap();
        std::fs::write(map, "").unwrap();
        driven.window.clear_choice();
        driven.frame();

        assert!(shown(&driven, "page-has-map").is_some());
    }

    #[test]
    fn a_chosen_place_keeps_its_name_after_another_search() {
        let (_root, mut window) = window_without_project();
        window.query = "school".to_string();
        window.search();
        settle(&mut window);
        window.pick_place(0);
        settle(&mut window);
        window.query = "nothing".to_string();
        window.search();
        settle(&mut window);

        let mut area = window.chosen.as_ref().unwrap().0.clone();
        area.source_id = Some("way/1".to_string());

        assert!(window.source_text(&area).contains("School"));
    }

    #[test]
    fn openstreetmap_zooms_to_19_and_an_aerial_photo_to_20() {
        let (_root, mut window) = window_with_aerial(Arc::default());
        window.map.view = View::at(13.4, 52.5, 17);
        let zoom_in = |window: &mut Window| {
            for _ in 0..5 {
                window.map.zoom(1, (0.0, 0.0));
            }
            window.map.view.zoom
        };
        assert_eq!(zoom_in(&mut window), 19);

        window.select_layer(1);
        assert_eq!(zoom_in(&mut window), 20);

        window.select_layer(0);
        assert_eq!(window.map.view.zoom, 19);
    }

    #[test]
    fn a_double_click_on_the_map_zooms_in() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        let before = driven.window.map.view.zoom;
        driven.ctx.input.pointer = Some((200.0, 300.0));
        driven.frame();
        for _ in 0..2 {
            driven.ctx.input.pressed = true;
            driven.ctx.input.down = true;
            driven.frame();
            driven.ctx.input.released = true;
            driven.ctx.input.down = false;
            driven.frame();
        }

        assert_eq!(driven.window.map.view.zoom, before + 1);
    }

    #[test]
    fn the_credit_of_openstreetmap_is_a_link_to_its_copyright_page() {
        let (_root, window) = window_without_project();
        let links = Arc::new(RecordingLinks(Mutex::new(Vec::new()), true));
        let mut driven = Driven::new(window.with_links(links.clone()));

        driven.click("© OpenStreetMap contributors");

        assert_eq!(
            links.0.lock().unwrap().as_slice(),
            ["https://www.openstreetmap.org/copyright"]
        );
    }

    #[test]
    fn numbers_have_a_decimal_comma_except_in_english() {
        let german = Lang("de".parse().unwrap());
        assert_eq!(decimal(&german, "2.5 m"), "2,5 m");
        assert_eq!(decimal(&Lang::english(), "2.5 m"), "2.5 m");
        assert_eq!(human_size(&german, 1536), "1,5 KB");
        assert_eq!(megabytes_text(&german, 1536.0), "1,5 GB");
    }

    #[test]
    fn every_profile_has_its_hint_in_the_section() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        click_text(&mut driven, "page-content-heading");
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(10));
            driven.frame();
        }

        for name in ["safe", "balanced", "full"] {
            let id = format!("page-content-profile-{name}-hint");
            assert!(shown(&driven, &id).is_some(), "{name}");
        }
    }

    #[test]
    fn the_forest_views_are_shown_but_off_on_other_maps() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.model.options_mut().training = true;
        driven.window.model.views_mut().no_paths = true;
        driven.frame();

        for id in ["page-view-no-paths", "page-view-brown-only"] {
            assert!(shown(&driven, id).expect(id).is_disabled(), "{id}");
        }
        assert!(
            !shown(&driven, "page-view-no-north-lines")
                .unwrap()
                .is_disabled()
        );
        assert!(driven.window.model.views.no_paths, "the choice is kept");
    }

    #[test]
    fn the_forest_views_are_off_and_explained_on_other_maps() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        driven.window.model.options_mut().training = true;
        driven.window.model.views_mut().no_paths = true;
        driven.window.model.views_mut().brown_only = true;
        driven.frame();

        // The kept choice is not shown as made, and the page says why.
        for id in ["page-view-no-paths", "page-view-brown-only"] {
            let node = shown(&driven, id).expect(id);
            assert_ne!(node.toggled(), Some(cpui::accesskit::Toggled::True), "{id}");
        }
        assert!(shown(&driven, "page-help-views-forest").is_some());
    }

    #[test]
    fn the_forest_views_are_on_offer_and_need_no_excuse_on_a_forest_map() {
        let (_root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Forest);
        window.model.options_mut().training = true;
        window.model.views_mut().no_paths = true;
        let mut driven = Driven::new(window);
        driven.frame();

        let no_paths = shown(&driven, "page-view-no-paths").unwrap();
        assert!(!no_paths.is_disabled());
        assert_eq!(no_paths.toggled(), Some(cpui::accesskit::Toggled::True));
        let brown_only = shown(&driven, "page-view-brown-only").unwrap();
        assert_eq!(brown_only.toggled(), Some(cpui::accesskit::Toggled::False));
        assert!(shown(&driven, "page-help-views-forest").is_none());
    }

    #[test]
    fn clear_is_always_there_and_takes_the_message_away() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.window.area_notice = Some(Err("old".to_string()));
        driven.frame();

        click_text(&mut driven, "page-clear");

        assert_eq!(driven.window.area_notice, None);
    }

    #[test]
    fn a_centred_text_starts_half_its_width_before_the_middle() {
        assert!((left_of_centred(100.0, 40.0) - 80.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_data_tiles_carry_their_names_on_the_map() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        window.choose(there());
        window.map.view = View::fit(there(), (380.0, 380.0));
        let mut draw = |name: &str| {
            let (_, check) = window.chosen.as_mut().unwrap();
            check.tiles = vec![name.to_string(); check.outlines.len()];
            // Far out, so that the middle of the tile is on the screen.
            window.map.view = View::at(13.31, 52.51, 11);
            window.revision += 1;
            let mut target = cpui::Offscreen::new(1100.0, 760.0, 1.0).unwrap();
            let mut ctx = cpui::Context::new(cpui::Theme::light());
            window.arrived = Arc::default();
            window.seen = 0;
            ctx.frame(&mut target, &mut window);
            // The map only: the panel lists the names too.
            let pixels = &target.snapshot().pixels;
            pixels
                .chunks(1100)
                .skip(100)
                .flat_map(|row| row[..600].to_vec())
                .collect::<Vec<_>>()
        };

        assert!(draw("MMMMMM") != draw("iiiiii"));
    }

    #[test]
    fn one_button_saves_the_area_the_settings_and_the_frames() {
        let (_root, dir, _runner, mut driven) = driven_project();
        driven.window.choose(there());
        driven.window.model.terrain_mut().contour = Some(2.0);
        driven
            .window
            .model
            .keep_frame(frame(PaperFormat::ALL[0], 13.31, 52.51));
        driven.frame();
        let save = driven.window.text("page-save");
        let tree = driven.ctx.accessibility();
        let buttons = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.label() == Some(save.as_str()))
            .count();
        assert_eq!(buttons, 1);

        driven.click(&save);

        let saved = saved_box(&driven.window.model);
        assert!((saved.west - THERE.0).abs() < 1e-6, "{saved:?}");
        assert_eq!(stored_terrain(&dir).0, Some(2.0));
        assert_eq!(stored_frames(&dir).len(), 1);
    }

    #[test]
    fn a_run_locks_the_tools_the_search_and_the_map() {
        let (root, dir) = saved_project();
        let runner = Arc::new(GatedRunner::default());
        let model = model_with(&dir, &root.path().join("cache"), runner.clone());
        let mut driven = Driven::new(window_for(model));
        driven.window.tool = Tool::Rectangle;
        driven.window.model.start().unwrap();
        driven.frame();

        for id in ["page-rectangle", "page-polygon", "page-search-button"] {
            let label = driven.window.text(id);
            assert!(driven.named(&label).unwrap().is_disabled(), "{id}");
        }
        assert_eq!(driven.window.tool, Tool::Move);

        // Shift and drag chooses an area at other times.
        driven.ctx.input.shift = true;
        driven.ctx.input.pointer = Some((200.0, 300.0));
        driven.frame();
        driven.ctx.input.pressed = true;
        driven.ctx.input.down = true;
        driven.frame();
        driven.ctx.input.pointer = Some((320.0, 420.0));
        driven.frame();
        driven.ctx.input.released = true;
        driven.ctx.input.down = false;
        driven.frame();
        assert!(driven.window.chosen.is_none());

        runner.release.store(true, Ordering::SeqCst);
        finish(&mut driven.window.model);
    }

    /// Another program sets the content profile and the contour interval.
    fn change_from_outside(dir: &Path) {
        freemapper::project::set_content(
            dir,
            Some(ContentSettings {
                profile: Profile::Full,
                ..ContentSettings::default()
            }),
        )
        .unwrap();
        freemapper::project::set_contour_interval(dir, Some(5.0)).unwrap();
    }

    #[test]
    fn after_a_change_from_outside_the_untouched_fields_show_the_file() {
        let (_root, dir, _runner, mut driven) = driven_project();
        driven
            .window
            .model
            .keep_frame(frame(PaperFormat::ALL[0], 13.31, 52.51));
        change_from_outside(&dir);
        driven.frame();

        click_text(&mut driven, "page-save");

        let model = &driven.window.model;
        assert_eq!(model.content().profile, Profile::Full);
        assert_eq!(model.terrain().contour, Some(5.0));
        assert_eq!(model.frames().len(), 1, "a change made here stays");
        assert!(stored_frames(&dir).is_empty(), "and is not written yet");
    }

    #[test]
    fn a_saved_project_keeps_and_deletes_frames_at_once_and_alone() {
        let (_root, dir, _runner, mut driven) = driven_project();
        driven.window.model.terrain_mut().contour = Some(2.0);
        driven.window.pick_format(Some(PaperFormat::ALL[0]));

        driven.window.keep_placed();

        assert_eq!(stored_frames(&dir).len(), 1);
        assert_eq!(stored_terrain(&dir).0, None, "the settings wait for Save");
        let said = driven.window.text("page-paper-saved");
        assert_eq!(driven.window.area_notice(), Some(&Ok(said)));

        let revision = driven.window.revision;
        driven.window.delete_frame(0);

        assert!(stored_frames(&dir).is_empty());
        assert!(driven.window.revision > revision, "the map is drawn again");
    }

    #[test]
    fn a_frame_is_not_written_over_a_change_from_outside() {
        let (_root, dir, _runner, mut driven) = driven_project();
        change_from_outside(&dir);
        driven.window.pick_format(Some(PaperFormat::ALL[0]));

        driven.window.keep_placed();

        assert!(stored_frames(&dir).is_empty());
        assert_eq!(driven.window.model.frames().len(), 1, "it stays on the map");
        assert!(driven.window.model.conflict());
        assert!(matches!(driven.window.area_notice(), Some(Err(_))));
    }

    #[test]
    fn the_zoom_buttons_zoom_and_redraw_the_map() {
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.ignore_tiles();
        for (name, step) in [("−", -1), ("+", 1)] {
            let (zoom, revision) = (driven.window.map.view.zoom, driven.window.revision);

            driven.click(name);

            assert_eq!(driven.window.map.view.zoom, zoom + step, "{name}");
            assert_eq!(driven.window.revision, revision + 1, "{name}");
        }
    }

    #[test]
    fn a_tool_button_turns_its_tool_on_and_off() {
        let (_root, window) = window_without_project();
        let rectangle = window.text("page-rectangle");
        let finish = window.text("page-finish-polygon");
        let mut driven = Driven::new(window);

        driven.click(&rectangle);
        assert!(driven.window.tool == Tool::Rectangle);
        assert!(driven.named(&finish).is_none());
        driven.click(&rectangle);
        assert!(driven.window.tool == Tool::Move);
    }

    #[test]
    fn finish_polygon_closes_from_three_corners_and_clear_drops_it() {
        let (_root, window) = window_without_project();
        let polygon = window.text("page-polygon");
        let finish = window.text("page-finish-polygon");
        let mut driven = Driven::new(window);
        driven.ignore_tiles();
        driven.click(&polygon);
        driven.window.map_click((-40.0, 40.0));
        driven.window.map_click((40.0, 40.0));
        driven.frame();
        assert!(driven.named(&finish).unwrap().is_disabled());
        driven.window.map_click((0.0, -40.0));
        driven.frame();
        assert!(!driven.named(&finish).unwrap().is_disabled());

        let revision = driven.window.revision;
        driven.click(&finish);
        assert!(driven.window.chosen.is_some());
        assert!(driven.window.revision > revision);
        driven.frame();
        assert!(driven.window.chosen.is_some(), "dropped without a click");

        let revision = driven.window.revision;
        let clear = driven.window.text("page-clear");
        driven.click(&clear);
        assert!(driven.window.chosen.is_none());
        assert!(driven.window.revision > revision);
    }

    #[test]
    fn the_layer_choice_changes_the_map_shown() {
        let (_root, window) = window_with_aerial(Arc::default());
        let mut driven = Driven::new(window);

        driven.click("OpenStreetMap");
        driven.click("Aerial photo Test (AG)");

        assert_eq!(driven.window.layer, 1);
    }

    #[test]
    fn the_log_has_a_slider_only_for_long_lines_without_wrapping() {
        let slider = |runner: Arc<dyn PipelineRunner>, wrap: bool| {
            let (root, dir) = saved_project();
            let cache = root.path().join("cache");
            let mut window = window_for(model_with(&dir, &cache, runner));
            window.log_wrap = wrap;
            window.model.start().unwrap();
            finish(&mut window.model);
            Driven::new(window)
                .find(|n| n.role() == cpui::accesskit::Role::Slider)
                .is_some()
        };

        assert!(slider(Arc::new(LongLineRunner), false));
        assert!(!slider(Arc::new(LongLineRunner), true));
        assert!(!slider(Arc::new(QuickRunner), false));
    }

    /// The window with the question about replacing the map in front of it.
    struct Asking(Window, bool);

    impl cpui::App for Asking {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            if std::mem::take(&mut self.1) {
                ui.open_dialog("force");
            }
            cpui::App::ui(&mut self.0, ui);
        }
    }

    /// The zoom after the wheel turned over the map, with the dialog open or not.
    fn zoom_after_wheel(dialog: bool) -> (i32, i32) {
        let (_root, window) = window_without_project();
        let mut app = Asking(window, dialog);
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        ctx.frame(&mut target, &mut app);
        ctx.input.pointer = Some((100.0, 650.0));
        ctx.frame(&mut target, &mut app);
        let before = app.0.map.view.zoom;
        std::thread::sleep(Duration::from_millis(200));
        ctx.input.scroll = 10.0;
        ctx.frame(&mut target, &mut app);
        (before, app.0.map.view.zoom)
    }

    #[test]
    fn the_wheel_zooms_the_map() {
        let (before, after) = zoom_after_wheel(false);

        assert_ne!(after, before);
    }

    #[test]
    fn the_wheel_leaves_the_map_behind_a_dialog_alone() {
        let (before, after) = zoom_after_wheel(true);

        assert_eq!(after, before);
    }

    /// A window as in a state with an aerial photo: the toolbar has the layer choice.
    /// German, with its longer labels, as in the window where the panel was cut off.
    fn window_with_layers() -> (tempfile::TempDir, Window) {
        let (root, mut window) = window_with_aerial(Arc::default());
        window.model.lang = Lang("de".parse().unwrap());
        (root, window)
    }

    #[test]
    fn drawing_a_polygon_leaves_the_panel_where_it_is() {
        let (_root, mut idle) = window_with_layers();
        let (_root2, mut drawing) = window_with_layers();
        // The panel names the folder.
        drawing.model.dir = idle.model.dir.clone();
        drawing.tool = Tool::Polygon;
        for at in [(-40.0, 40.0), (40.0, 40.0), (0.0, -40.0)] {
            drawing.map_click(at);
        }

        let same = panel_of(&frame_of(&mut idle)) == panel_of(&frame_of(&mut drawing));

        assert!(same, "the toolbar pushed the panel aside");
    }

    #[test]
    fn the_third_corner_does_not_move_the_map() {
        let (_root, mut window) = window_with_layers();
        window.tool = Tool::Polygon;
        window.map_click((-40.0, 40.0));
        window.map_click((40.0, 40.0));
        frame_of(&mut window);
        let before = window.viewport;
        window.map_click((0.0, -40.0));
        frame_of(&mut window);

        assert_eq!(window.viewport, before);
    }

    /// A run that reports one long line without a space in it.
    struct LongLineRunner;

    impl PipelineRunner for LongLineRunner {
        fn run(
            &self,
            dir: &Path,
            options: &RunOptions,
            cache: &Cache,
            control: &RunControl,
            progress: &mut dyn FnMut(Event),
        ) -> Result<RunReport, anyhow::Error> {
            progress(Event::Line(
                &"https://example.org/a-very-long-address/".repeat(6),
            ));
            QuickRunner.run(dir, options, cache, control, progress)
        }
    }

    #[test]
    fn a_long_log_line_stays_inside_the_panel_wrapped_or_not() {
        let (_root, mut empty) = window_without_project();
        let beside = column_colours(&mut empty, 1088);
        for wrap in [true, false] {
            let (root, dir) = saved_project();
            let cache = root.path().join("cache");
            let mut window = window_for(model_with(&dir, &cache, Arc::new(LongLineRunner)));
            window.log_wrap = wrap;
            window.model.start().unwrap();
            finish(&mut window.model);
            assert!(window.model.lines().iter().any(|l| l.len() > 200));

            let colours = column_colours(&mut window, 1088);

            assert!(
                colours.is_subset(&beside),
                "wrap {wrap}: the log reaches the panel's edge: {colours:?} vs {beside:?}"
            );
        }
    }

    #[test]
    fn the_log_looks_different_without_wrapping() {
        let (root, dir) = saved_project();
        let cache = root.path().join("cache");
        let mut window = window_for(model_with(&dir, &cache, Arc::new(LongLineRunner)));
        window.model.start().unwrap();
        finish(&mut window.model);
        // The same window twice: two projects would differ in their paths alone.
        let mut frame = |wrap| {
            window.log_wrap = wrap;
            let mut target = cpui::Offscreen::new(1100.0, 2600.0, 1.0).unwrap();
            let mut ctx = cpui::Context::new(cpui::Theme::light());
            ctx.frame(&mut target, &mut window);
            ctx.frame(&mut target, &mut window);
            target.snapshot().pixels.to_vec()
        };

        assert!(frame(true) == frame(true), "the frame itself is not stable");
        assert!(frame(true) != frame(false), "the switch changes nothing");
    }

    /// A run that reports the line it was given.
    struct OneLineRunner(String);

    impl PipelineRunner for OneLineRunner {
        fn run(
            &self,
            dir: &Path,
            options: &RunOptions,
            cache: &Cache,
            control: &RunControl,
            progress: &mut dyn FnMut(Event),
        ) -> Result<RunReport, anyhow::Error> {
            progress(Event::Line(&self.0));
            QuickRunner.run(dir, options, cache, control, progress)
        }
    }

    #[test]
    fn a_wrapped_log_line_shows_its_end() {
        let (root, dir) = saved_project();
        let cache = root.path().join("cache");
        // Two lines that differ only far beyond the box, shown by the same window.
        let frame = |window: &mut Window, tail: &str| {
            let line = format!("https://example.org/{}{tail}", "a".repeat(120));
            window.model = model_with(&dir, &cache, Arc::new(OneLineRunner(line)));
            window.model.start().unwrap();
            finish(&mut window.model);
            let mut target = cpui::Offscreen::new(1100.0, 2600.0, 1.0).unwrap();
            let mut ctx = cpui::Context::new(cpui::Theme::light());
            ctx.frame(&mut target, window);
            ctx.frame(&mut target, window);
            target.snapshot().pixels.to_vec()
        };
        let mut window = window_for(model_in(&dir, &cache));

        let same = frame(&mut window, "mmmm") == frame(&mut window, "iiii");

        assert!(!same, "the end of the line is cut off");
    }

    #[test]
    fn the_slider_brings_the_end_of_a_line_into_view() {
        let (root, dir) = saved_project();
        let cache = root.path().join("cache");
        let frame = |window: &mut Window, tail: &str, column: usize| {
            let line = format!("https://example.org/{}{tail}", "a".repeat(120));
            window.model = model_with(&dir, &cache, Arc::new(OneLineRunner(line)));
            window.model.start().unwrap();
            finish(&mut window.model);
            window.log_column = column;
            let mut target = cpui::Offscreen::new(1100.0, 2600.0, 1.0).unwrap();
            let mut ctx = cpui::Context::new(cpui::Theme::light());
            ctx.frame(&mut target, window);
            ctx.frame(&mut target, window);
            target.snapshot().pixels.to_vec()
        };
        let mut window = window_for(model_in(&dir, &cache));
        window.log_wrap = false;

        // Unmoved, the tails are out of sight; moved to the end, they show. A column beyond
        // the end is brought back to it.
        assert!(frame(&mut window, "mmmm", 0) == frame(&mut window, "iiii", 0));
        assert!(frame(&mut window, "mmmm", 9999) != frame(&mut window, "iiii", 9999));
        assert!(window.log_column < 144, "{}", window.log_column);
    }

    #[test]
    fn a_long_project_path_shows_its_end() {
        let (_root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &dir.join("cache")));
        // The same window with two folders that differ only far beyond the panel.
        let mut frame = |tail: &str| {
            window.model.dir = PathBuf::from(format!("/{}{tail}", "a".repeat(120)));
            let mut target = cpui::Offscreen::new(1100.0, 900.0, 1.0).unwrap();
            let mut ctx = cpui::Context::new(cpui::Theme::light());
            ctx.frame(&mut target, &mut window);
            ctx.frame(&mut target, &mut window);
            target.snapshot().pixels.to_vec()
        };

        assert!(
            frame("mmmm") != frame("iiii"),
            "the end of the path is cut off"
        );
    }

    #[test]
    fn a_long_place_name_does_not_run_out_of_the_panel() {
        let hit = |name: &str| PlaceHit {
            osm_id: "way/1".to_string(),
            name: "Dresden".to_string(),
            display_name: name.to_string(),
            has_area: true,
        };
        let (_root, mut short) = window_without_project();
        short.hits = vec![hit("Dresden")];
        short.searched = true;
        let (_root2, mut long) = window_without_project();
        long.hits = vec![hit(
            "Dresden, Weakley County, West Tennessee, Tennessee, Vereinigte Staaten von Amerika, Nordamerika",
        )];
        long.searched = true;

        // Right of the panel's padding, where only the background may be.
        let beside = column_colours(&mut short, 1088);
        let colours = column_colours(&mut long, 1088);

        assert!(
            colours.is_subset(&beside),
            "the long name's button reaches the panel's edge: {colours:?} vs {beside:?}"
        );
    }

    #[test]
    fn a_search_lists_the_places_it_found() {
        let (_root, mut window) = window_without_project();
        window.query = "school".to_string();
        window.search();
        settle(&mut window);
        assert_eq!(window.hits.len(), 2);
        assert!(window.searched);
    }

    #[test]
    fn a_search_that_finds_nothing_says_it_was_made() {
        let (_root, mut window) = window_without_project();
        window.query = "nothing".to_string();
        window.search();
        settle(&mut window);
        assert!(window.hits.is_empty() && window.searched);
    }

    #[test]
    fn a_search_that_fails_says_why() {
        let (_root, mut window) = window_without_project();
        window.query = "fail".to_string();
        window.search();
        settle(&mut window);
        assert_eq!(
            window.search_error.as_deref(),
            Some("Nominatim does not answer")
        );
    }

    #[test]
    fn an_empty_search_asks_nobody() {
        let (_root, mut window) = window_without_project();
        window.query = "   ".to_string();
        window.search();
        assert!(window.search_rx.is_none() && !window.searched);
    }

    #[test]
    fn a_picked_place_becomes_the_chosen_area_with_its_outline() {
        let (_root, mut window) = window_without_project();
        window.query = "school".to_string();
        window.search();
        settle(&mut window);

        window.pick_place(0);
        settle(&mut window);

        assert!(window.check().is_some());
        assert_eq!(window.map.outline().map(<[_]>::len), Some(3));
        // The map moved to the place.
        let (lon, _) =
            crate::gui_map::world_to_lonlat(window.map.view.center, window.map.view.zoom);
        assert!((lon - 13.32).abs() < 0.05, "{lon}");
    }

    #[test]
    fn a_place_that_is_a_point_cannot_be_picked() {
        let (_root, mut window) = window_without_project();
        window.query = "school".to_string();
        window.search();
        settle(&mut window);

        window.pick_place(1);

        assert!(window.lookup_rx.is_none() && window.check().is_none());
    }

    #[test]
    fn two_clicks_with_the_rectangle_tool_choose_an_area() {
        let (_root, mut window) = window_without_project();
        window.tool = Tool::Rectangle;
        window.map_click((-30.0, -20.0));
        assert!(window.check().is_none());
        window.map_click((30.0, 20.0));
        assert!(window.check().is_some());
    }

    #[test]
    fn clicks_with_the_polygon_tool_draw_and_close_an_area() {
        let (_root, mut window) = window_without_project();
        window.tool = Tool::Polygon;
        window.map_click((-40.0, 40.0));
        window.map_click((40.0, 40.0));
        window.map_click((0.0, -40.0));
        window.finish_polygon();
        assert!(window.check().is_some());
        assert_eq!(window.map.outline().map(<[_]>::len), Some(3));
    }

    #[test]
    fn a_polygon_whose_edges_cross_says_so_and_is_not_chosen() {
        let (_root, mut window) = window_without_project();
        window.tool = Tool::Polygon;
        for at in [(-40.0, 40.0), (40.0, -40.0), (40.0, 40.0), (-40.0, -40.0)] {
            window.map_click(at);
        }
        window.finish_polygon();
        assert!(window.check().is_none());
        assert!(matches!(window.area_notice(), Some(Err(_))));
    }

    #[test]
    fn escape_drops_the_corners_drawn_so_far() {
        let (_root, mut window) = window_without_project();
        window.tool = Tool::Polygon;
        window.map_click((-40.0, 40.0));
        window.map_click((40.0, 40.0));
        window.cancel_drawing();
        assert!(window.map.corners().is_empty());
    }

    #[test]
    fn a_new_project_is_written_with_the_chosen_kind_scale_and_title() {
        let (_root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Sprint);
        window.model.draft_mut().title = "Altstadt".to_string();
        window.choose(LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        });

        window.save();

        assert_eq!(
            window.area_notice(),
            Some(&Ok("Saved to freemapper.toml.".to_string()))
        );
        let summary = window.model.project().unwrap().expect("a project now");
        assert_eq!(
            (summary.title.as_str(), summary.kind, summary.scale),
            ("Altstadt", "sprint", 4000)
        );
        assert!(matches!(window.summary, Ok(Some(_))), "the panel shows it");
    }

    /// The draft of a sprint map at an unusual scale: the area the tests save it around.
    fn sprint_area() -> LonLatBox {
        LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        }
    }

    #[test]
    fn an_unusual_draft_scale_stays_unconfirmed_until_the_box_is_set() {
        let (root, mut window) = window_without_project();
        let toml = root.path().join("new/freemapper.toml");
        window.model.set_draft_kind(MapKind::Sprint);
        assert!(window.model.draft_scale_ready(), "the default is usual");

        window.model.choose_draft_other();
        window.model.set_draft_other_text("2000");
        assert_eq!(window.model.draft().scale, 2000);
        assert!(!window.model.draft_scale_ready());
        window.choose(sprint_area());
        assert!(!window.can_save(), "the save waits for the confirmation");
        // A save that does not go through the button (a run saves first) is refused as well, with
        // the notice and without writing.
        assert!(!window.save());
        let Some(Err(refusal)) = window.area_notice() else {
            panic!("no refusal: {:?}", window.area_notice());
        };
        assert!(
            refusal.contains("1:500") && refusal.contains("1:8000"),
            "{refusal}"
        );
        assert!(!toml.exists());

        window.model.draft_mut().accept_unusual_scale = true;
        assert!(window.model.draft_scale_ready());
        assert!(window.can_save());
        assert!(window.save());
        let summary = window.model.project().unwrap().expect("a project now");
        assert_eq!(summary.scale, 2000);
        assert!(
            std::fs::read_to_string(toml)
                .unwrap()
                .contains("scale_denominator = 2000")
        );
    }

    #[test]
    fn the_confirmation_belongs_to_one_scale_and_a_scale_outside_the_range_never_passes() {
        let (_root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Sprint);
        window.model.choose_draft_other();
        window.model.set_draft_other_text("2000");
        window.model.draft_mut().accept_unusual_scale = true;
        // Another number takes the confirmation back, and so does another kind.
        window.model.set_draft_other_text("2500");
        assert!(!window.model.draft().accept_unusual_scale);
        window.model.draft_mut().accept_unusual_scale = true;
        window.model.set_draft_kind(MapKind::Forest);
        assert!(!window.model.draft().accept_unusual_scale);
        assert!(
            window.model.draft_scale_ready(),
            "the usual default of forest"
        );
        // A scale of the range that is a usual one needs nothing; the others outside never pass.
        window.model.set_draft_kind(MapKind::Sprint);
        window.model.choose_draft_other();
        for (text, ready) in [
            ("4000", true),
            ("8001", false),
            ("499", false),
            ("", false),
            ("x", false),
        ] {
            window.model.set_draft_other_text(text);
            window.model.draft_mut().accept_unusual_scale = true;
            assert_eq!(window.model.draft_scale_ready(), ready, "{text}");
        }
        // A usual entry of the list leaves "other" and the confirmation.
        window.model.choose_draft_scale(5000);
        assert!(!window.model.draft().accept_unusual_scale);
        assert_eq!(window.model.draft().scale, 5000);
    }

    #[test]
    fn the_window_asks_for_the_confirmation_of_an_other_scale() {
        let (_root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Sprint);
        window.model.choose_draft_other();
        window.model.set_draft_other_text("2000");
        let mut driven = Driven::new(window);
        driven.frame();
        let args = [
            ("min", v(500)),
            ("max", v(8000)),
            ("usual", v("1:3000, 1:4000, 1:5000")),
        ];
        let notice = TEXTS.text(
            &driven.window.model.lang,
            "page-scale-unusual-notice",
            &args,
        );
        assert!(driven.named(&notice).is_some(), "the notice");
        // It names the usual scales and does not claim that freemapper adapts the symbols.
        assert!(notice.contains("1:3000, 1:4000, 1:5000"), "{notice}");
        assert!(notice.contains("IOF"), "{notice}");
        assert!(!notice.contains("symbols"), "{notice}");
        let german = TEXTS.text(
            &TEXTS.parse_lang_arg("de").unwrap(),
            "page-scale-unusual-notice",
            &args,
        );
        assert!(
            german.contains("üblich sind 1:3000, 1:4000, 1:5000"),
            "{german}"
        );
        assert!(
            german.contains("womöglich außerhalb der IOF-Norm"),
            "{german}"
        );
        assert!(!german.contains("Zeichen"), "{german}");
        let confirm = driven.window.text("page-scale-confirm");
        assert!(driven.named(&confirm).is_some(), "the box");
        // A usual scale shows neither.
        driven.window.model.choose_draft_scale(4000);
        driven.frame();
        assert!(driven.named(&notice).is_none());
        assert!(driven.named(&confirm).is_none());
    }

    #[test]
    fn the_draft_takes_the_default_scale_of_its_kind() {
        let (_root, mut window) = window_without_project();
        window.model.set_draft_kind(MapKind::Forest);
        assert_eq!(window.model.draft().scale, 15_000);
    }

    #[test]
    fn a_scale_the_kind_does_not_allow_is_refused_and_nothing_is_written() {
        let (root, mut window) = window_without_project();
        window.model.draft_mut().scale = 123;
        window.choose(LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        });

        window.save();

        assert!(matches!(window.area_notice(), Some(Err(_))));
        assert!(!root.path().join("new/freemapper.toml").exists());
    }

    #[test]
    fn a_new_project_outside_the_supported_states_is_refused() {
        let (root, mut window) = window_without_project();
        window.choose(LonLatBox {
            west: 19.03,
            north: 47.51,
            east: 19.05,
            south: 47.49,
        });
        window.save();
        assert!(matches!(window.area_notice(), Some(Err(_))));
        assert!(!root.path().join("new/freemapper.toml").exists());
    }

    #[test]
    fn the_buffer_of_a_new_project_comes_from_its_kind() {
        let (_root, mut window) = window_without_project();
        let area = LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        };
        window.choose(area);
        let schoolyard = window.check().unwrap().width_m;
        window.model.set_draft_kind(MapKind::Forest);
        window.choose(area);
        let forest = window.check().unwrap().width_m;
        assert!(forest > schoolyard, "{forest} {schoolyard}");
    }

    #[test]
    fn a_chosen_rectangle_is_checked_and_waits_for_the_save() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));

        window.choose(LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        });

        let check = window.check().expect("a check");
        assert_eq!(check.problem, None);
        assert!(!check.tiles.is_empty());
        // Nothing is written before the user saves.
        assert!((saved_box(&window.model).west - 13.84).abs() < 0.1);
    }

    #[test]
    fn a_chosen_rectangle_outside_the_supported_states_shows_why_it_cannot_be_saved() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));

        window.choose(LonLatBox {
            west: 19.03,
            north: 47.51,
            east: 19.05,
            south: 47.49,
        });

        let problem = window.check().and_then(|c| c.problem.clone());
        assert!(problem.unwrap().contains("outside the supported states"));
        window.save();
        assert!(matches!(window.area_notice(), Some(Err(_))));
        assert!((saved_box(&window.model).west - 13.84).abs() < 0.1);
    }

    #[test]
    fn saving_the_chosen_area_writes_the_project_and_says_so() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        let chosen = LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        };
        window.choose(chosen);

        window.save();

        assert_eq!(
            window.area_notice(),
            Some(&Ok("Saved to freemapper.toml.".to_string()))
        );
        assert!((saved_box(&window.model).west - 13.30).abs() < 1e-6);
        // The rectangle is the saved area now, and nothing waits for a save.
        assert!(window.check().is_none());
        assert_eq!(window.map.chosen(), None);
        assert!((window.map.saved().unwrap().west - 13.30).abs() < 1e-6);
    }

    #[test]
    fn a_save_that_moves_the_area_to_another_zone_says_the_data_is_fetched_again() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        window.choose(LonLatBox {
            west: 8.26,
            north: 50.00,
            east: 8.28,
            south: 49.98,
        });

        window.save();

        let said = window.area_notice().cloned().unwrap().unwrap();
        assert!(said.contains("another UTM zone"), "{said}");
    }

    #[test]
    fn a_refused_save_says_why_and_keeps_the_rectangle() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        window.choose(LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        });
        let _held = crate::lock::acquire(&dir, crate::lock::Who::Cli).unwrap();

        window.save();

        let refusal = window.area_notice().cloned().unwrap().unwrap_err();
        assert!(refusal.contains("another freemapper run"), "{refusal}");
        assert!(window.check().is_some(), "the choice stays for another try");
    }

    #[test]
    fn saving_without_a_chosen_rectangle_does_nothing() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        window.save();
        assert!(window.area_notice().is_none());
    }

    #[test]
    fn clearing_forgets_the_rectangle_and_its_check() {
        let (root, dir) = saved_project();
        let mut window = window_for(model_in(&dir, &root.path().join("cache")));
        window.choose(LonLatBox {
            west: 13.30,
            north: 52.52,
            east: 13.32,
            south: 52.50,
        });

        window.clear_choice();

        assert!(window.check().is_none());
        assert_eq!(window.map.chosen(), None);
    }

    /// The pixel that fills most of a frame.
    fn background_of(window: &mut Window) -> (u32, usize) {
        let mut target = cpui::Offscreen::new(1100.0, 760.0, 1.0).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        ctx.frame(&mut target, window);
        let mut counts = std::collections::HashMap::new();
        for pixel in target.snapshot().pixels.iter() {
            *counts.entry(*pixel).or_insert(0_usize) += 1;
        }
        counts.into_iter().max_by_key(|(_, n)| *n).unwrap()
    }

    /// Remembers the zoom level of every tile it is asked for.
    struct AskedZooms(Arc<Mutex<Vec<i32>>>);

    impl TileSource for AskedZooms {
        fn fetch(&self, key: crate::gui_tiles::Key) -> Option<Vec<u8>> {
            self.0.lock().unwrap().push(key.0);
            None
        }
    }

    /// The deepest level a screen of `scale` asks for while the map is at `zoom`.
    fn deepest_asked(scale: f32, zoom: i32) -> i32 {
        let root = tempfile::tempdir().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let model = model_in(&root.path().join("new"), &root.path().join("cache"));
        let mut window = Window::new(
            model,
            Arc::new(FakeOpener),
            Arc::new(AskedZooms(Arc::clone(&asked))),
            Arc::new(school_places()),
        );
        window.map.view.zoom = zoom;
        let mut target = cpui::Offscreen::new(1180.0, 780.0, scale).unwrap();
        let mut ctx = cpui::Context::new(cpui::Theme::light());
        ctx.frame(&mut target, &mut window);
        assert_eq!(window.map.view.zoom, zoom);

        let deadline = Instant::now() + Duration::from_secs(10);
        while asked.lock().unwrap().len() < window.basemap().len() {
            assert!(Instant::now() < deadline, "not every tile was asked for");
            std::thread::sleep(Duration::from_millis(5));
        }
        let deepest = asked.lock().unwrap().iter().copied().max();
        deepest.expect("no tile was asked for")
    }

    #[test]
    fn a_sharp_screen_loads_one_level_deeper_where_there_is_one() {
        assert_eq!(deepest_asked(1.0, 10), 10);
        assert_eq!(deepest_asked(1.5, 10), 11);
        assert_eq!(deepest_asked(2.0, OSM_MAX_ZOOM), OSM_MAX_ZOOM);
    }

    #[test]
    fn an_unreadable_project_names_no_page_size() {
        let (_root, dir, _runner, mut driven) = driven_project();
        std::fs::write(dir.join("freemapper.toml"), "not = [toml").unwrap();
        driven.window.choose(there());
        driven.frame();

        let check = driven.window.check().unwrap();
        assert!(check.problem.is_some(), "{check:?}");
        let size = TEXTS.text(
            &driven.window.model.lang,
            "page-size",
            &[
                ("width", v("0".to_string())),
                ("height", v("0".to_string())),
            ],
        );
        assert!(driven.named(&size).is_none());
    }

    #[test]
    fn the_opened_folder_is_a_plain_notice_without_the_version() {
        let (_root, _dir, _runner, mut driven) = driven_project();
        click_text(&mut driven, "page-run-start");
        finish(&mut driven.window.model);
        driven.frame();

        click_text(&mut driven, "page-open-folder");

        assert!(shown(&driven, "page-opened-folder").is_some());
    }

    /// A driven window with a map, and a stand-in for Gratic and for the browser.
    fn gratic_window(
        asked: &[crate::gratic::tests::Reply],
        browser: bool,
    ) -> (
        tempfile::TempDir,
        crate::gratic::tests::Stub,
        Arc<RecordingLinks>,
        Driven,
    ) {
        let (root, dir, _runner, mut driven) = driven_project();
        std::fs::write(map_path(&dir), "<map/>").unwrap();
        let stub = crate::gratic::tests::Stub::new(asked, &[crate::gratic::tests::MADE]);
        let links = Arc::new(RecordingLinks(Mutex::new(Vec::new()), browser));
        driven.window.links = links.clone();
        driven.window.gratic = Arc::new(Gratic::with_base(&stub.base));
        driven.frame();
        (root, stub, links, driven)
    }

    #[test]
    fn the_window_sends_the_map_to_gratic_after_the_dialog() {
        use crate::gratic::tests::{ACCEPTED, WAITING, until};
        let (_root, stub, links, mut driven) = gratic_window(&[WAITING, ACCEPTED], true);

        click_text(&mut driven, "page-gratic-open");
        driven.frame();
        assert!(shown(&driven, "page-gratic-text").is_some());
        assert!(shown(&driven, "page-gratic-restricted").is_none());
        assert!(links.0.lock().unwrap().is_empty(), "only after the dialog");
        click_text(&mut driven, "page-gratic-continue");
        until(&driven.window.gratic, |status| {
            matches!(status, Status::Done(_))
        });
        driven.frame();

        assert_eq!(links.0.lock().unwrap().len(), 1);
        // "<map/>" is no map to write as `.gratic`: it goes as it is, and the window says so.
        let said = format!(
            "{} {}",
            driven.window.text("page-gratic-done"),
            driven.window.text("cli-gratic-only-base")
        );
        assert!(driven.named(&said).is_some(), "{said}");
        assert_eq!(stub.seen.lock().unwrap().last().unwrap().body, b"<map/>");
    }

    #[test]
    fn a_link_to_gratic_that_does_not_open_is_never_shown() {
        use crate::gratic::tests::WAITING;
        let (_root, _stub, links, mut driven) = gratic_window(&[WAITING], false);

        driven.window.start_gratic();
        driven.frame();

        let link = links.0.lock().unwrap()[0].clone();
        assert!(
            driven
                .find(|n| {
                    [n.label(), n.value()]
                        .into_iter()
                        .flatten()
                        .any(|text| text.contains(&link))
                })
                .is_none()
        );
        assert!(driven.window.notice.is_none());
        assert!(shown(&driven, "page-gratic-no-browser").is_some());
        assert_eq!(driven.window.gratic.status(), Some(Status::Cancelled));
        assert!(shown(&driven, "page-gratic-retry").is_some());
    }

    #[test]
    fn the_window_waits_for_the_person_and_can_cancel() {
        use crate::gratic::tests::WAITING;
        let (_root, _stub, _links, mut driven) = gratic_window(&[WAITING], true);

        driven.window.start_gratic();
        driven.frame();
        assert!(shown(&driven, "page-gratic-waiting").is_some());
        click_text(&mut driven, "page-run-cancel");
        driven.frame();

        assert!(shown(&driven, "page-gratic-waiting").is_none());
        assert_eq!(driven.window.gratic.status(), Some(Status::Cancelled));
    }

    #[test]
    fn there_is_no_way_to_gratic_without_a_map() {
        let (_root, _dir, _runner, driven) = driven_project();
        assert!(shown(&driven, "page-gratic-open").is_none());
    }

    /// Serves a red tile for every address.
    struct RedTiles;

    impl TileSource for RedTiles {
        fn fetch(&self, _key: crate::gui_tiles::Key) -> Option<Vec<u8>> {
            let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([250, 0, 0, 255]));
            let mut bytes = Vec::new();
            image
                .write_to(
                    &mut std::io::Cursor::new(&mut bytes),
                    image::ImageFormat::Png,
                )
                .unwrap();
            Some(bytes)
        }
    }

    #[test]
    fn the_map_shows_the_tiles_once_they_have_arrived() {
        let (root, dir) = saved_project();
        let mut window = Window::new(
            model_in(&dir, &root.path().join("cache")),
            Arc::new(FakeOpener),
            Arc::new(RedTiles),
            Arc::new(school_places()),
        );
        let (before, _) = background_of(&mut window);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let (after, n) = background_of(&mut window);
            if after != before && n > 100_000 {
                return;
            }
            assert!(Instant::now() < deadline, "the tiles never showed");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    struct FakeOpener;

    impl FolderOpener for FakeOpener {
        fn open(&self, _dir: &Path, _lang: &Lang) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn the_window_draws_for_a_folder_without_a_project() {
        let root = tempfile::tempdir().unwrap();
        let model = model_with(
            &root.path().join("p"),
            &root.path().join("cache"),
            Arc::new(QuickRunner),
        );
        assert!(colours_drawn(&mut window_for(model)) > 8);
    }

    #[test]
    fn the_window_draws_the_panel_of_a_saved_project() {
        let (root, dir) = saved_project();
        let model = model_with(&dir, &root.path().join("cache"), Arc::new(QuickRunner));
        assert!(colours_drawn(&mut window_for(model)) > 8);
    }

    #[test]
    fn the_window_draws_the_result_of_a_finished_run() {
        let (root, dir) = saved_project();
        let mut model = model_with(&dir, &root.path().join("cache"), Arc::new(QuickRunner));
        model.start().unwrap();
        finish(&mut model);
        assert!(colours_drawn(&mut window_for(model)) > 8);
    }

    /// The default scale of a sport can be one the kind does not list (an environment variable
    /// names it): the list offers it, and choosing it confirms it.
    #[test]
    fn the_sport_of_a_new_project_brings_its_default_scale() {
        const KEY: &str = "FREEMAPPER_DEFAULT_SCALE_MTBO_SPRINT";
        const NAME: &str = "gui::tests::the_sport_of_a_new_project_brings_its_default_scale";
        if std::env::var_os(KEY).is_none() {
            // The variable is set for a process of its own.
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args([NAME, "--exact"])
                .env(KEY, "5500")
                .output()
                .unwrap();
            let out = String::from_utf8_lossy(&child.stdout);
            assert!(child.status.success(), "{out}");
            assert!(out.contains("1 passed"), "{out}");
            return;
        }
        let (_root, window) = window_without_project();
        let mut driven = Driven::new(window);
        driven.ignore_tiles();
        driven.window.model.set_draft_kind(MapKind::Sprint);
        driven.frame();
        let before = driven.window.revision;
        let foot = driven.window.text("page-foot");
        let mtbo = driven.window.text("page-mtbo");
        driven.click(&foot);
        driven.click(&mtbo);
        assert_eq!(driven.window.model.draft().sport, Sport::Mtbo);
        assert_eq!(driven.window.model.draft().scale, 5500);
        assert!(
            driven.window.revision > before,
            "the frames are drawn again"
        );
        driven.click("5500");
        driven.click("4000");
        assert_eq!(driven.window.model.draft().scale, 4000);
        assert!(!driven.window.model.draft().accept_unusual_scale);
        driven.click("4000");
        driven.click("5500");
        assert_eq!(driven.window.model.draft().scale, 5500);
        assert!(driven.window.model.draft().accept_unusual_scale);
    }
}
