// SPDX-License-Identifier: AGPL-3.0-or-later

//! `freemapper mcp`: the MCP server on stdio, so an AI agent can make a map for a non-technical
//! user. The tools are thin wrappers over the library; the pipeline runs as a job the agent polls.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base64::Engine;
use freemapper::area::MapArea;
use freemapper::build::content::ContentSettings;
use freemapper::fetch::{Cache, HttpFetcher};
use freemapper::layers::{
    LayerRole, estimate_download, list_layers, manual_raster_downloads, preview_png,
};
use freemapper::places::{find_places, place_area};
use freemapper::project::{
    MapKind, PhotoVegetation, ProjectFile, Sport, check_contour_interval, check_face_slope,
    check_steep_slope, init_project_for_sport, parse_green_thresholds, set_content,
    set_contour_interval, set_face_slope, set_green_thresholds, set_map_language,
    set_open_sources_only, set_photo_vegetation, set_steep_slope,
};
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt, tool, tool_handler, tool_router,
};
use serde::Deserialize;

use crate::estimate::estimate_json;
use crate::jobs::{JobHub, folder_key};
use crate::pipeline::{self, describe};
use crate::select::{Defaults, Selector, open_browser};
use crate::text::{text as t, v};
use crate::update::background::{CheckContext, check_for_server};
use crate::update::command::{check_for_mcp, install_for_mcp};
use crate::update::release_build;
use serde_json::{Value, json};

/// Longest side of a preview image in pixels.
const PREVIEW_PX: u32 = 800;

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct FindPlace {
    /// Name of the school or place, e.g. "Clara-Zetkin-Schule Strausberg".
    query: String,
}

/// Saves the contour interval a call asks for (`0`: the automatic choice); nothing without one.
fn save_contour_interval(dir: &std::path::Path, asked: Option<f64>) -> Result<(), String> {
    let Some(asked) = asked else {
        return Ok(());
    };
    let interval = (asked != 0.0).then_some(asked);
    set_contour_interval(dir, interval).map_err(|e| describe(&e))?;
    Ok(())
}

/// Saves the steep slope a call asks for (`0`: the default); nothing without one.
fn save_steep_slope(dir: &std::path::Path, asked: Option<f64>) -> Result<(), String> {
    let Some(asked) = asked else {
        return Ok(());
    };
    let slope = (asked != 0.0).then_some(asked);
    set_steep_slope(dir, slope).map_err(|e| describe(&e))?;
    Ok(())
}

/// Saves the green thresholds a call asks for (`auto`: the defaults); nothing without them.
fn save_green_thresholds(dir: &std::path::Path, asked: Option<&str>) -> Result<(), String> {
    let Some(asked) = asked else {
        return Ok(());
    };
    let percent = parse_green_thresholds(asked).map_err(|e| describe(&e))?;
    set_green_thresholds(dir, percent).map_err(|e| describe(&e))?;
    Ok(())
}

fn add_manual_rasters(answer: &mut Value, files: Vec<Value>, megabytes: f64) {
    if !files.is_empty() {
        answer["manual_rasters"] = json!({"files": files, "megabytes": megabytes});
    }
}

/// Saves the face slope a call asks for (`0`: the default); nothing without one.
fn save_face_slope(dir: &std::path::Path, asked: Option<f64>) -> Result<(), String> {
    let Some(asked) = asked else {
        return Ok(());
    };
    let slope = (asked != 0.0).then_some(asked);
    set_face_slope(dir, slope).map_err(|e| describe(&e))?;
    Ok(())
}

/// The content setting a call asks for on top of `existing`; an error is the sentence for the user.
fn content_request(
    profile: Option<&str>,
    sets: &[String],
    existing: Option<&ContentSettings>,
) -> Result<Option<ContentSettings>, String> {
    ContentSettings::from_request(profile, sets, existing)
        .map_err(|detail| t("mcp-error-content", &[("detail", v(detail))]))
}

/// Saves the content setting a call asks for in the project of `dir` (nothing when it asks for
/// none); an error is the sentence for the user.
fn save_content(
    dir: &std::path::Path,
    profile: Option<&str>,
    sets: &[String],
) -> Result<(), String> {
    let existing = ProjectFile::load(dir).map_err(|e| describe(&e))?;
    let settings = content_request(profile, sets, existing.content.as_ref())?;
    if settings.is_some() {
        set_content(dir, settings).map_err(|e| describe(&e))?;
    }
    Ok(())
}

/// The settings of the project file a call asks to change.
struct Settings {
    content: Option<String>,
    content_set: Vec<String>,
    contour_interval: Option<f64>,
    steep_slope: Option<f64>,
    face_slope: Option<f64>,
    green_thresholds: Option<String>,
    map_language: Option<MapLanguageParam>,
    open_sources_only: Option<bool>,
    photo_vegetation: Option<PhotoVegetationParam>,
}

/// Where vegetation estimated from the orthophoto goes, as a tool asks for it.
#[derive(Clone, Copy, Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum PhotoVegetationParam {
    Off,
    Candidates,
    Training,
}

impl From<PhotoVegetationParam> for PhotoVegetation {
    fn from(param: PhotoVegetationParam) -> Self {
        match param {
            PhotoVegetationParam::Off => Self::Off,
            PhotoVegetationParam::Candidates => Self::Candidates,
            PhotoVegetationParam::Training => Self::Training,
        }
    }
}

/// The language of the map margin as a tool asks for it.
#[derive(Clone, Copy, Deserialize, rmcp::schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum MapLanguageParam {
    De,
    En,
}

impl From<MapLanguageParam> for freemapper::build::peripheral::MapLanguage {
    fn from(param: MapLanguageParam) -> Self {
        match param {
            MapLanguageParam::De => Self::De,
            MapLanguageParam::En => Self::En,
        }
    }
}

impl Settings {
    /// Refuses a value [`Self::save`] would refuse, before anything is written; an error is the
    /// sentence for the user.
    fn check(&self, kind: MapKind) -> Result<(), String> {
        let given = |value: Option<f64>| value.filter(|v| *v != 0.0);
        if let Some(asked) = self.photo_vegetation {
            PhotoVegetation::from(asked)
                .check(kind)
                .map_err(|e| describe(&e))?;
        }
        content_request(self.content.as_deref(), &self.content_set, None)?;
        given(self.contour_interval)
            .map_or(Ok(()), check_contour_interval)
            .and_then(|()| given(self.steep_slope).map_or(Ok(()), check_steep_slope))
            .and_then(|()| given(self.face_slope).map_or(Ok(()), check_face_slope))
            .map_err(|e| describe(&e))?;
        if let Some(asked) = &self.green_thresholds {
            parse_green_thresholds(asked).map_err(|e| describe(&e))?;
        }
        Ok(())
    }

    /// Saves them in the project of `dir`.
    fn save(&self, dir: &std::path::Path) -> Result<(), String> {
        save_content(dir, self.content.as_deref(), &self.content_set)?;
        save_contour_interval(dir, self.contour_interval)?;
        save_steep_slope(dir, self.steep_slope)?;
        save_face_slope(dir, self.face_slope)?;
        save_green_thresholds(dir, self.green_thresholds.as_deref())?;
        if let Some(language) = self.map_language {
            set_map_language(dir, Some(language.into())).map_err(|e| describe(&e))?;
        }
        if let Some(only) = self.open_sources_only {
            set_open_sources_only(dir, only).map_err(|e| describe(&e))?;
        }
        if let Some(asked) = self.photo_vegetation {
            set_photo_vegetation(dir, asked.into()).map_err(|e| describe(&e))?;
        }
        Ok(())
    }
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct CreateProject {
    /// New project folder (absolute path or starting with ~).
    dir: String,
    /// OSM object of the map area from find_place, e.g. "way/992423119".
    osm_id: Option<String>,
    /// Instead of osm_id: a GeoJSON file with the map area polygon (EPSG:4326).
    geojson: Option<String>,
    /// With osm_id: which part of an area of several separate parts to use (1 is the largest).
    part: Option<usize>,
    /// "schoolyard" (default, 1:1000), "sprint" (1:4000) or "forest" (1:15000).
    kind: Option<String>,
    /// Orienteering sport: "foot" (default) or "mtbo".
    sport: Option<String>,
    /// Scale denominator: schoolyard 1000; sprint 500–8000 (usual 3000, 4000, 5000; default
    /// 4000); forest 5000–25000 (usual 7500, 10000, 15000; default 15000). Any other scale in the
    /// range is refused unless accept_unusual_scale is true.
    scale: Option<u32>,
    /// Confirms a scale that is not a usual one for the map kind (files at it may lie outside the
    /// IOF norm). Without it such a scale is refused with an error. Default false.
    accept_unusual_scale: Option<bool>,
    /// Map title for the peripheral information (default: the folder name).
    title: Option<String>,
    /// What goes straight onto the map: "safe", "balanced" (default) or "full". Saved in the
    /// project. balanced puts the objects of the cadastre and the registers on the map, full puts
    /// everything on it.
    content: Option<String>,
    /// Groups sent somewhere else than the profile says, as "group=place" with place map,
    /// candidates or off, e.g. "walls=map". Groups: walls, fences, hedges, slopes, stairs, trees,
    /// water-features, monuments, furniture, passages, contours, landforms, vegetation,
    /// out-of-bounds, paths, streets.
    content_set: Option<Vec<String>>,
    /// Contour interval in metres, e.g. 2.5; 0 goes back to the automatic choice (the map
    /// kind's; a forest map gets 2.5 m in flat land and 10 m in steep land). Saved in the
    /// project; the next derive traces the contours at it.
    contour_interval: Option<f64>,
    /// Slope angle in degrees from which the terrain counts as steep when earth banks and cliffs
    /// are looked for, e.g. 55; 0 goes back to the default of 27°. Raise it (55 to 65) in rock
    /// towns and gorges, where almost every slope is steep and banks and cliffs run together
    /// into one patch. Saved in the project; the next derive looks for banks and cliffs with it.
    steep_slope: Option<f64>,
    /// Slope angle in degrees from which the ground is a rock face (black area, symbol 206),
    /// e.g. 75; 0 goes back to the default of 70°. 65 gives more and larger faces, also on
    /// steep slopes; 75 keeps only true walls. Saved in the project; the next derive looks for
    /// rock faces with it.
    face_slope: Option<f64>,
    /// Percentages from which the point clouds give green vegetation, e.g. "20,35,50" (406, 408,
    /// 410) or "20,35,50,35,56" (with 407 and 409); "auto" goes back to these defaults. Lower
    /// values give more green. Saved in the project; the next derive classifies with them.
    green_thresholds: Option<String>,
    /// Language of the texts on the map margin (scale line, credit lines): "de" or "en". Without
    /// it a new project takes the language of the program. Saved in the project; the next
    /// export writes the margin in it.
    map_language: Option<MapLanguageParam>,
    /// Use only sources without a restriction on publication, so that the map can be passed on:
    /// in Sweden without Byggnad and Ortofoto, in Flanders without the point clouds. Saved in the
    /// project. Default: the project's setting, else false.
    open_sources_only: Option<bool>,
    /// Estimate vegetation from the orthophoto with a model, for sprint maps only: "candidates"
    /// puts it on a candidate layer, "training" also on the training map, "off" leaves it out.
    /// Saved in the project. Default: the project's setting, else off. Ask the person before you
    /// turn it on.
    photo_vegetation: Option<PhotoVegetationParam>,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct ProjectDir {
    /// Project folder (absolute path or starting with ~).
    dir: String,
}

// The parameter descriptions carry `<name>` as a placeholder, which the MCP schema shows as
// written and the catalog keeps; rustdoc would read it as an HTML tag.
#[allow(rustdoc::invalid_html_tags)]
#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct StartPipeline {
    /// Project folder (absolute path or starting with ~).
    dir: String,
    /// Replace an existing map file and keep the old one as .omap.bak. Default false.
    force: Option<bool>,
    /// Use the download cache only, without network access. Default false.
    offline: Option<bool>,
    /// Also write an OCAD starting point into the folder ocad/ (OCAD 12 format, for users who
    /// edit in OCAD). Default false.
    ocad: Option<bool>,
    /// Also write <name>.pdf, the map ready to print (the map objects only, no candidates).
    /// Default false.
    pdf: Option<bool>,
    /// Also write <name>-candidates.pdf, the check print: the map with every candidate, true to
    /// position (check them in the terrain). Default false.
    pdf_candidates: Option<bool>,
    /// Also write the training map <name>-training.omap and its PDF <name>-training.pdf: the map
    /// and every candidate, cleaned up to be printed as they are; with ocad also
    /// ocad/<name>-training.ocd. An existing training map is kept unless force is true. Default
    /// false.
    training: Option<bool>,
    /// With training: also write the training map without what a view leaves out, one file set per entry:
    /// "no-paths", "brown-only", "no-north-lines", or a list such as "no:505,506" or "only:101,102",
    /// combined with +. The files are <name>-training-<view>.omap and its PDF.
    training_views: Option<Vec<String>>,
    /// Draw the scale bar on the PDFs. Default false (German maps usually have none; the scale
    /// number stays in the title block).
    pdf_scale_bar: Option<bool>,
    /// Source lines on the PDFs: "auto" (default; the full list, shortened only when it takes
    /// more than 5 lines), "full" (never shortened) or "credit-only" (only the freemapper credit
    /// line; ODbL and dl-de/by-2-0 then require naming the sources when the map is passed on).
    /// ATTRIBUTION.txt always lists every source.
    pdf_sources: Option<String>,
    /// Change what goes straight onto the map before the run: "safe", "balanced" or "full".
    /// Saved in the project. Default: the project's setting, else balanced.
    content: Option<String>,
    /// Groups sent somewhere else than the profile says, as "group=place" with place map,
    /// candidates or off, e.g. "fences=candidates". Saved in the project.
    content_set: Option<Vec<String>>,
    /// Contour interval in metres, e.g. 2.5; 0 goes back to the automatic choice (the map
    /// kind's; a forest map gets 2.5 m in flat land and 10 m in steep land). Saved in the
    /// project; the next derive traces the contours at it.
    contour_interval: Option<f64>,
    /// Slope angle in degrees from which the terrain counts as steep when earth banks and cliffs
    /// are looked for, e.g. 55; 0 goes back to the default of 27°. Raise it (55 to 65) in rock
    /// towns and gorges, where almost every slope is steep and banks and cliffs run together
    /// into one patch. Saved in the project; the next derive looks for banks and cliffs with it.
    steep_slope: Option<f64>,
    /// Slope angle in degrees from which the ground is a rock face (black area, symbol 206),
    /// e.g. 75; 0 goes back to the default of 70°. 65 gives more and larger faces, also on
    /// steep slopes; 75 keeps only true walls. Saved in the project; the next derive looks for
    /// rock faces with it.
    face_slope: Option<f64>,
    /// Percentages from which the point clouds give green vegetation, e.g. "20,35,50" (406, 408,
    /// 410) or "20,35,50,35,56" (with 407 and 409); "auto" goes back to these defaults. Lower
    /// values give more green. Saved in the project; the next derive classifies with them.
    green_thresholds: Option<String>,
    /// Language of the texts on the map margin (scale line, credit lines): "de" or "en". Without
    /// it a new project takes the language of the program. Saved in the project; the next
    /// export writes the margin in it.
    map_language: Option<MapLanguageParam>,
    /// Use only sources without a restriction on publication, so that the map can be passed on:
    /// in Sweden without Byggnad and Ortofoto, in Flanders without the point clouds. Saved in the
    /// project. Default: the project's setting, else false.
    open_sources_only: Option<bool>,
    /// Estimate vegetation from the orthophoto with a model, for sprint maps only: "candidates"
    /// puts it on a candidate layer, "training" also on the training map, "off" leaves it out.
    /// Saved in the project. Default: the project's setting, else off. Ask the person before you
    /// turn it on.
    photo_vegetation: Option<PhotoVegetationParam>,
    /// Also write the permit notes (permits.md and permits.json) after the map: administrative
    /// units, protected areas and who runs the land. A failure there is a warning, not a failed
    /// job. Default false.
    permits: Option<bool>,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct PermitsForArea {
    /// Project folder (absolute path or starting with ~).
    dir: String,
    /// Read only the data stored in the project by an earlier run, without network access.
    /// Default false.
    offline: Option<bool>,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct ProjectStatus {
    /// Job id from start_pipeline or permits_for_area, e.g. "job-1".
    job_id: String,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct OpenAreaSelector {
    /// Project folder (absolute path or starting with ~); created when the user saves.
    dir: String,
    /// Map kind of a new project: "schoolyard" (default, 1:1000), "sprint" (1:4000) or "forest" (1:15000).
    kind: Option<String>,
    /// Orienteering sport: "foot" (default) or "mtbo".
    sport: Option<String>,
    /// Scale denominator of a new project: schoolyard 1000; sprint 500–8000 (usual 3000, 4000,
    /// 5000; default 4000); forest 5000–25000 (usual 7500, 10000, 15000; default 15000); the page
    /// asks the user to confirm any other scale.
    scale: Option<u32>,
    /// Map title of a new project.
    title: Option<String>,
    /// Also open the page in the default browser of this computer. Default true.
    open_browser: Option<bool>,
    /// The run panel starts with "cache only, no network" ticked. Default false.
    offline: Option<bool>,
    /// The run panel starts with the OCAD starter project ticked. Default false.
    ocad: Option<bool>,
    /// The run panel starts with the printable PDF ticked. Default false.
    pdf: Option<bool>,
    /// The run panel starts with the check print (every candidate) ticked. Default false.
    pdf_candidates: Option<bool>,
    /// The run panel starts with the training map ticked. Default false.
    training: Option<bool>,
    /// The run panel starts with the scale bar on the PDFs ticked. Default false.
    pdf_scale_bar: Option<bool>,
    /// Source lines on the PDFs the panel starts with: "auto" (default), "full" or
    /// "credit-only", as for start_pipeline.
    pdf_sources: Option<String>,
    /// The run panel starts with the permit notes ticked. Default false.
    permits: Option<bool>,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct PreviewLayer {
    /// Project folder (absolute path or starting with ~).
    dir: String,
    /// "map", "orthophoto", "hillshade", "slope", "relief", "ndsm" or "k5" (Berlin only).
    layer: String,
}

#[derive(Deserialize, rmcp::schemars::JsonSchema)]
struct InstallUpdate {
    /// true once the person agreed to install the newer version; without it nothing is
    /// installed.
    #[serde(default)]
    confirm: bool,
}

/// The note about a newer version for the person (spec 3.7): the daily check sets it, and one
/// tool result of the server process carries it.
#[derive(Default)]
enum UpdateNote {
    /// The check has not found a newer version (yet).
    #[default]
    Unknown,
    Known(String),
    /// An update tool runs; no result carries the note meanwhile, also not during a long
    /// install. What the check finds waits here.
    Held(Option<String>),
    /// A tool result carried it, or an update tool gave the news itself.
    Given,
}

impl UpdateNote {
    fn know(&mut self, note: String) {
        match self {
            UpdateNote::Unknown => *self = UpdateNote::Known(note),
            UpdateNote::Held(held @ None) => *held = Some(note),
            _ => {}
        }
    }

    /// The note, the first time it is asked for after it became known.
    fn take(&mut self) -> Option<String> {
        if !matches!(self, UpdateNote::Known(_)) {
            return None;
        }
        match std::mem::replace(self, UpdateNote::Given) {
            UpdateNote::Known(note) => Some(note),
            _ => None,
        }
    }

    /// An update tool starts.
    fn hold(&mut self) {
        match self {
            UpdateNote::Unknown => *self = UpdateNote::Held(None),
            UpdateNote::Known(note) => {
                let note = std::mem::take(note);
                *self = UpdateNote::Held(Some(note));
            }
            UpdateNote::Held(_) | UpdateNote::Given => {}
        }
    }

    /// An update tool ended. Its answer gave the news, unless it failed: then the state is the
    /// one before the tool, plus what the check found meanwhile.
    fn release(&mut self, failed: bool) {
        if !failed {
            *self = UpdateNote::Given;
        } else if let UpdateNote::Held(held) = self {
            let held = held.take();
            *self = held.map_or(UpdateNote::Unknown, UpdateNote::Known);
        }
    }
}

#[derive(Clone)]
pub struct FreemapperServer {
    tool_router: ToolRouter<Self>,
    cache: Cache,
    jobs: Arc<JobHub>,
    /// Area selection pages by [`folder_key`], one per folder.
    selectors: Arc<tokio::sync::Mutex<HashMap<PathBuf, Selector>>>,
    update_note: Arc<Mutex<UpdateNote>>,
    /// What the server found about the adapter folders at its start, for the first tool result.
    adapter_note: Arc<Mutex<Option<String>>>,
}

/// The id of a tool's description in the catalog.
fn tool_id(tool: &str) -> String {
    format!("mcp-tool-{}", tool.replace('_', "-"))
}

/// The ids a parameter's description is looked up under, the tool's own first; the second is
/// for a parameter that reads the same in every tool.
fn param_ids(tool: &str, param: &str) -> [String; 2] {
    let param = param.replace('_', "-");
    [
        format!("mcp-param-{}-{param}", tool.replace('_', "-")),
        format!("mcp-param-{param}"),
    ]
}

/// The descriptions of the parameters in a tool's input schema, by parameter name.
fn param_descriptions(schema: &mut serde_json::Map<String, Value>) -> Vec<(String, &mut Value)> {
    let Some(Value::Object(properties)) = schema.get_mut("properties") else {
        return Vec::new();
    };
    properties
        .iter_mut()
        .filter_map(|(name, property)| {
            let description = property.as_object_mut()?.get_mut("description")?;
            Some((name.clone(), description))
        })
        .collect()
}

/// Replaces the descriptions of the tools and their parameters by the catalog's texts in
/// `lang`. The macros hold the English texts; a test compares them with the English catalog.
fn localize_router(router: &mut ToolRouter<FreemapperServer>, lang: &crate::text::Lang) {
    let english = crate::text::TEXTS.message_ids("en");
    let text = |id: &str| crate::text::TEXTS.text(lang, id, &[]);
    for (name, route) in &mut router.map {
        if english.contains(&tool_id(name)) {
            route.attr.description = Some(text(&tool_id(name)).into());
        }
        let mut schema = (*route.attr.input_schema).clone();
        for (param, description) in param_descriptions(&mut schema) {
            if let Some(id) = param_ids(name, &param)
                .iter()
                .find(|id| english.contains(*id))
            {
                *description = Value::String(text(id));
            }
        }
        route.attr.input_schema = Arc::new(schema);
    }
}

/// A tool result with one text block.
fn text(text: impl Into<String>) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![ContentBlock::text(text)]))
}

/// A tool error the agent can relay to the user.
fn failure(message: impl Into<String>) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::error(vec![ContentBlock::text(message)]))
}

/// Resolves a path from the agent: absolute, or `~/…` (`~\…`) inside the home folder.
/// Relative paths are refused because the server's working folder is unknown to the agent; the
/// home folder itself is refused because a project would litter it.
fn resolve(path: &str) -> Result<PathBuf, String> {
    let path = path.trim();
    let home = dirs::home_dir();
    let resolved = if path == "~" || path.starts_with("~/") || path.starts_with("~\\") {
        let home = home.clone().ok_or_else(|| t("mcp-error-no-home", &[]))?;
        home.join(path[1..].trim_start_matches(['/', '\\']))
    } else {
        PathBuf::from(path)
    };
    if !resolved.is_absolute() {
        return Err(t(
            "mcp-error-relative-path",
            &[("path", v(format!("{path:?}")))],
        ));
    }
    // `~/..` and `x/..` name a folder by a detour; the folder is what counts.
    let resolved = without_dots(&resolved);
    if home.is_some_and(|home| without_dots(&home) == resolved) {
        return Err(t(
            "mcp-error-home-folder",
            &[("path", v(format!("{path:?}")))],
        ));
    }
    Ok(resolved)
}

/// The most a file with a map area may hold. An area of 4 km with a corner every metre stays
/// far below it.
const MAX_AREA_FILE_BYTES: u64 = 4 << 20;

/// The text of the file `path` with a map area. Only a regular file is opened and no more than
/// [`MAX_AREA_FILE_BYTES`] are read: the path comes from the agent, and a device or a pipe
/// would be read without end.
fn read_area_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read as _;
    let refuse = |what: &str| std::io::Error::new(std::io::ErrorKind::InvalidInput, what);
    if !std::fs::metadata(path)?.is_file() {
        return Err(refuse("not a regular file"));
    }
    let file = std::fs::File::open(path)?;
    // The file that was opened, not only the one that was looked at.
    if !file.metadata()?.is_file() {
        return Err(refuse("not a regular file"));
    }
    let mut text = String::new();
    file.take(MAX_AREA_FILE_BYTES + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > MAX_AREA_FILE_BYTES {
        return Err(refuse("larger than 4 MiB"));
    }
    Ok(text)
}

/// `path` without its `.` and `..` parts, by its text alone (links are not followed). `..` at
/// the root stays at the root.
fn without_dots(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                plain.pop();
            }
            other => plain.push(other),
        }
    }
    plain
}

/// The folder of an existing project.
fn project_dir(path: &str) -> Result<PathBuf, String> {
    let dir = resolve(path)?;
    if !dir.join(freemapper::project::PROJECT_FILE_NAME).is_file() {
        return Err(t("mcp-error-no-project", &[("path", v(dir.display()))]));
    }
    Ok(dir)
}

fn map_kind(kind: Option<&str>) -> Result<MapKind, String> {
    let Some(name) = kind else {
        return Ok(MapKind::Schoolyard);
    };
    MapKind::from_name(name).ok_or_else(|| {
        t(
            "mcp-error-unknown-kind",
            &[("kind", v(format!("{name:?}")))],
        )
    })
}

fn map_sport(sport: Option<&str>) -> Result<Sport, String> {
    match sport {
        None => Ok(Sport::Foot),
        Some(name) => Sport::from_name(name)
            .ok_or_else(|| t("error-project-unknown-sport", &[("sport", v(name))])),
    }
}

fn role_name(role: LayerRole) -> &'static str {
    match role {
        LayerRole::Map => "map",
        LayerRole::Candidates => "candidates",
        LayerRole::Template => "template",
    }
}

/// Runs blocking library code off the async runtime.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| t("cli-internal-error", &[("message", v(e))]))?
}

#[tool_router]
impl FreemapperServer {
    pub fn new(cache: Cache) -> Self {
        let mut tool_router = Self::tool_router();
        localize_router(&mut tool_router, &crate::text::lang());
        Self {
            tool_router,
            cache,
            jobs: Arc::default(),
            selectors: Arc::default(),
            update_note: Arc::default(),
            adapter_note: Arc::default(),
        }
    }

    /// Passes `lines` (the warnings about the adapter folders, see [`crate::adapters::install`])
    /// on with the first tool result, as one note for the person.
    fn tell_about_adapters(&self, lines: &[String]) {
        if lines.is_empty() {
            return;
        }
        *self.adapter_note.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(t("mcp-adapter-note", &[("lines", v(lines.join("\n")))]));
    }

    /// Starts the daily check (spec 3.7) of the cache folder; what it finds waits for the next
    /// tool result.
    fn start_update_check(&self) {
        let note = Arc::clone(&self.update_note);
        let ctx = CheckContext::of_command(Some(self.cache.root().to_path_buf()), false);
        check_for_server(&ctx, move |text| {
            note.lock().unwrap_or_else(|e| e.into_inner()).know(text);
        });
    }

    fn update_note(&self) -> std::sync::MutexGuard<'_, UpdateNote> {
        self.update_note.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[tool(
        description = "Search a school, park or other place by name (OpenStreetMap Nominatim). \
                       Returns up to 5 matches, areas first; only matches with has_area can be a \
                       map area. An empty list means nothing was found."
    )]
    async fn find_place(
        &self,
        Parameters(req): Parameters<FindPlace>,
    ) -> Result<CallToolResult, McpError> {
        crate::nominatim::wait_turn().await;
        let places = blocking(move || {
            find_places(&HttpFetcher::new(), &req.query).map_err(|e| describe(&e))
        })
        .await;
        match places {
            Ok(places) => {
                let places: Vec<Value> = places.iter().map(crate::find::place_json).collect();
                text(Value::from(places).to_string())
            }
            Err(e) => failure(e),
        }
    }

    #[tool(
        description = "Create a project folder for a map area. Give osm_id (from find_place) or a \
                       GeoJSON file. kind is schoolyard (1:1000, default), sprint (1:4000) or forest (1:15000). sport is foot (default) or mtbo."
    )]
    async fn create_project(
        &self,
        Parameters(req): Parameters<CreateProject>,
    ) -> Result<CallToolResult, McpError> {
        let dir = match resolve(&req.dir) {
            Ok(dir) => dir,
            Err(e) => return failure(e),
        };
        let kind = match map_kind(req.kind.as_deref()) {
            Ok(kind) => kind,
            Err(e) => return failure(e),
        };
        let sport = match map_sport(req.sport.as_deref()) {
            Ok(sport) => sport,
            Err(error) => return failure(error),
        };
        let part = req.part;
        let area = match (req.osm_id, req.geojson) {
            (Some(osm_id), None) => {
                crate::nominatim::wait_turn().await;
                blocking(move || {
                    place_area(&HttpFetcher::new(), &osm_id, part).map_err(|e| describe(&e))
                })
                .await
            }
            (None, Some(geojson)) => {
                blocking(move || {
                    let path = resolve(&geojson)?;
                    let text = read_area_file(&path).map_err(|e| {
                        t(
                            "mcp-error-reading",
                            &[("path", v(path.display())), ("error", v(e))],
                        )
                    })?;
                    let area = MapArea::from_geojson(&text).map_err(|e| describe(&e))?;
                    area.validate().map_err(|e| describe(&e))?;
                    Ok(area)
                })
                .await
            }
            _ => Err(t("mcp-error-one-area-source", &[])),
        };
        let area = match area {
            Ok(area) => area,
            Err(e) => return failure(e),
        };
        let settings = Settings {
            content: req.content,
            content_set: req.content_set.unwrap_or_default(),
            contour_interval: req.contour_interval,
            steep_slope: req.steep_slope,
            face_slope: req.face_slope,
            green_thresholds: req.green_thresholds,
            map_language: req.map_language,
            open_sources_only: req.open_sources_only,
            photo_vegetation: req.photo_vegetation,
        };
        if let Err(e) = settings.check(kind) {
            return failure(e);
        }
        let today = chrono::Local::now().date_naive();
        match init_project_for_sport(
            &dir,
            &area,
            kind,
            sport,
            req.scale,
            req.accept_unusual_scale.unwrap_or(false),
            today,
            req.title,
            None,
        ) {
            Ok(project) => {
                crate::text::keep_map_language(&dir);
                if let Err(e) = settings.save(&dir) {
                    return failure(e);
                }
                let kind = kind.name();
                let args = [
                    ("path", v(dir.display())),
                    ("area", v(area.source_id.as_deref().unwrap_or_default())),
                    ("kind", v(kind)),
                    ("scale", v(project.scale_denominator)),
                ];
                let created = if area.source_id.is_some() {
                    t("mcp-created-project", &args)
                } else {
                    t("mcp-created-project-given-area", &args)
                };
                let note = project
                    .map_kind
                    .scale_note(project.scale_denominator)
                    .map_or_else(String::new, |note| format!(" {}", pipeline::line(&note)));
                text(format!("{created}{note}"))
            }
            Err(e) => failure(describe(&e)),
        }
    }

    #[tool(
        description = "What start_pipeline will download for a project: the tiles, each download \
                       with its size in MB, whether it is cached and whether it fits on the disk, \
                       the MB still to download, and under disk the free space of the cache and \
                       project volumes with messages for what does not fit (tell the user). \
                       It also lists optional raster files the user can download manually."
    )]
    async fn estimate_download(
        &self,
        Parameters(req): Parameters<ProjectDir>,
    ) -> Result<CallToolResult, McpError> {
        let cache = self.cache.clone();
        let estimate = blocking(move || {
            let dir = project_dir(&req.dir)?;
            let today = chrono::Local::now().date_naive();
            let estimate = estimate_download(&dir, &cache, today).map_err(|e| describe(&e))?;
            let mut answer = estimate_json(&estimate, &cache, &dir, &crate::text::lang());
            let fetcher = HttpFetcher::with_timeout(std::time::Duration::from_secs(8));
            match manual_raster_downloads(&dir, &cache, &fetcher) {
                Ok(files) => {
                    let megabytes: f64 = files.iter().map(|file| file.megabytes).sum();
                    let files: Vec<_> = files
                        .into_iter()
                        .map(|file| {
                            json!({
                                "name": file.name,
                                "page": file.page,
                                "folder": file.folder.to_string_lossy(),
                                "megabytes": file.megabytes,
                            })
                        })
                        .collect();
                    add_manual_rasters(&mut answer, files, megabytes);
                }
                Err(error) => answer["manual_raster_error"] = json!(describe(&error)),
            }
            Ok(answer)
        })
        .await;
        match estimate {
            Ok(estimate) => text(estimate.to_string()),
            Err(e) => failure(e),
        }
    }

    #[tool(
        description = "Download the data, compute the templates and write the starter project \
                       (fetch, derive, export). Runs in the background and returns a job_id; poll \
                       project_status. One pipeline runs at a time. It keeps an existing map unless force \
                       is true."
    )]
    async fn start_pipeline(
        &self,
        Parameters(req): Parameters<StartPipeline>,
    ) -> Result<CallToolResult, McpError> {
        let dir = match project_dir(&req.dir) {
            Ok(dir) => dir,
            Err(e) => return failure(e),
        };
        let kind = match ProjectFile::load(&dir) {
            Ok(project) => project.map_kind,
            Err(e) => return failure(describe(&e)),
        };
        let page_open = self
            .selectors
            .lock()
            .await
            .get(&folder_key(&dir))
            .is_some_and(Selector::is_running);
        if page_open {
            return failure(t("mcp-error-page-open", &[]));
        }
        let settings = Settings {
            content: req.content,
            content_set: req.content_set.unwrap_or_default(),
            contour_interval: req.contour_interval,
            steep_slope: req.steep_slope,
            face_slope: req.face_slope,
            green_thresholds: req.green_thresholds,
            map_language: req.map_language,
            open_sources_only: req.open_sources_only,
            photo_vegetation: req.photo_vegetation,
        };
        if let Err(e) = settings.check(kind) {
            return failure(e);
        }
        let options = match pipeline::parse(
            pipeline::RunRequest {
                force: req.force,
                offline: req.offline,
                ocad: req.ocad,
                pdf: req.pdf,
                pdf_candidates: req.pdf_candidates,
                training: req.training,
                training_views: req.training_views,
                pdf_scale_bar: req.pdf_scale_bar,
                pdf_sources: req.pdf_sources,
                permits: req.permits,
            },
            &crate::text::lang(),
        ) {
            Ok(options) => options,
            Err(e) => return failure(e),
        };
        // Held for as long as the job runs (the closure owns it), also against a terminal.
        let lock = match crate::lock::acquire(&dir, crate::lock::Who::Mcp) {
            Ok(lock) => lock,
            Err(e) => return failure(e.to_string()),
        };
        let cache = self.cache.clone();
        let job_dir = dir.clone();
        let started = self.jobs.start(
            &dir,
            Box::new(move |control, progress| {
                let _lock = lock;
                // Only now: a call that was refused changes no setting.
                settings.save(&job_dir)?;
                pipeline::run(
                    &job_dir,
                    &options,
                    &cache,
                    &freemapper::fetch::project_fetcher(&freemapper::fetch::process_env),
                    control,
                    progress,
                )
                .map_err(|e| describe(e.as_ref()))
            }),
        );
        let id = match started {
            Ok(id) => id,
            Err(e) => return failure(e),
        };
        text(json!({ "job_id": id, "dir": dir, "state": "running" }).to_string())
    }

    #[tool(
        description = "Make the permit notes of a project: the administrative units of the map \
                       area, the protected areas in it and who runs the land there, with the \
                       authorities to ask; a hint, not legal advice. Writes permits.md and \
                       permits.json into the folder. Runs in the background and returns a \
                       job_id; poll project_status, whose answer carries the text of permits.md \
                       as permits_md when the job is finished. One job runs at a time."
    )]
    async fn permits_for_area(
        &self,
        Parameters(req): Parameters<PermitsForArea>,
    ) -> Result<CallToolResult, McpError> {
        let dir = match project_dir(&req.dir) {
            Ok(dir) => dir,
            Err(e) => return failure(e),
        };
        if let Err(e) = ProjectFile::load(&dir) {
            return failure(describe(&e));
        }
        let page_open = self
            .selectors
            .lock()
            .await
            .get(&folder_key(&dir))
            .is_some_and(Selector::is_running);
        if page_open {
            return failure(t("mcp-error-page-open", &[]));
        }
        // Held for as long as the job runs (the closure owns it), also against a terminal.
        let lock = match crate::lock::acquire(&dir, crate::lock::Who::Mcp) {
            Ok(lock) => lock,
            Err(e) => return failure(e.to_string()),
        };
        let offline = req.offline.unwrap_or(false);
        let cache = self.cache.clone();
        let job_dir = dir.clone();
        let started = self.jobs.start(
            &dir,
            Box::new(move |control, progress| {
                let _lock = lock;
                pipeline::permits_job(
                    &job_dir,
                    offline,
                    &cache,
                    &HttpFetcher::new(),
                    control,
                    progress,
                )
                .map_err(|e| describe(e.as_ref()))
            }),
        );
        let id = match started {
            Ok(id) => id,
            Err(e) => return failure(e),
        };
        text(
            json!({
                "job_id": id,
                "dir": dir,
                "state": "running",
                "next": t("mcp-permits-next", &[]),
            })
            .to_string(),
        )
    }

    #[tool(
        description = "State of a job of start_pipeline or permits_for_area: running, finished, \
                       failed or cancelled, the last progress lines, warnings, the files \
                       written, and the result or the error. A finished permits_for_area job \
                       also carries the text of permits.md as permits_md."
    )]
    async fn project_status(
        &self,
        Parameters(req): Parameters<ProjectStatus>,
    ) -> Result<CallToolResult, McpError> {
        match self.jobs.status(&req.job_id, 0) {
            Some(status) => text(status.to_json().to_string()),
            None => failure(t(
                "mcp-error-no-job",
                &[("job", v(format!("{:?}", req.job_id)))],
            )),
        }
    }

    #[tool(
        description = "The layers of a project: the map, the nine candidate layers, the paper frames \
                       (paper-frame, only when frames were kept on the area page) and the raster \
                       templates, each with its file, whether it is made yet and which step makes it."
    )]
    async fn list_layers(
        &self,
        Parameters(req): Parameters<ProjectDir>,
    ) -> Result<CallToolResult, McpError> {
        let dir = match project_dir(&req.dir) {
            Ok(dir) => dir,
            Err(e) => return failure(e),
        };
        let layers: Vec<Value> = list_layers(&dir)
            .iter()
            .map(|l| {
                json!({
                    "name": l.name,
                    "file": l.file,
                    "role": role_name(l.role),
                    "ready": l.ready,
                    "made_by": l.made_by,
                    "description": l.description,
                })
            })
            .collect();
        text(Value::from(layers).to_string())
    }

    #[tool(
        description = "Open a page in the browser where the user draws the map area (rectangle \
                       or polygon) or picks a place, sees the tiles and the download size, and \
                       saves it; saving creates the project folder or changes its area. Returns \
                       the URL to give the user. The page runs until the user presses Done; \
                       calling again for the same folder returns the same URL."
    )]
    async fn open_area_selector(
        &self,
        Parameters(req): Parameters<OpenAreaSelector>,
    ) -> Result<CallToolResult, McpError> {
        let dir = match resolve(&req.dir) {
            Ok(dir) => dir,
            Err(e) => return failure(e),
        };
        let kind = match map_kind(req.kind.as_deref()) {
            Ok(kind) => kind,
            Err(e) => return failure(e),
        };
        let sport = match map_sport(req.sport.as_deref()) {
            Ok(sport) => sport,
            Err(error) => return failure(error),
        };
        let run = match pipeline::parse(
            pipeline::RunRequest {
                offline: req.offline,
                ocad: req.ocad,
                pdf: req.pdf,
                pdf_candidates: req.pdf_candidates,
                training: req.training,
                training_views: None,
                pdf_scale_bar: req.pdf_scale_bar,
                pdf_sources: req.pdf_sources,
                permits: req.permits,
                ..Default::default()
            },
            &crate::text::lang(),
        ) {
            Ok(run) => run,
            Err(e) => return failure(e),
        };
        let key = folder_key(&dir);
        let mut selectors = self.selectors.lock().await;
        selectors.retain(|_, selector| selector.is_running());
        let (url, note) = match selectors.get(&key) {
            Some(selector) => (selector.url.clone(), Some(t("mcp-page-already-open", &[]))),
            None => {
                let defaults = Defaults {
                    kind,
                    sport,
                    scale: req.scale,
                    title: req.title,
                    from_agent: true,
                    run,
                };
                let hub = Arc::clone(&self.jobs);
                let started =
                    Selector::start(dir.clone(), defaults, self.cache.clone(), 0, Some(hub)).await;
                let selector = match started {
                    Ok(selector) => selector,
                    Err(e) => return failure(t("mcp-error-page-start", &[("error", v(e))])),
                };
                let url = selector.url.clone();
                selectors.insert(key, selector);
                (url, None)
            }
        };
        drop(selectors);
        let opened = req.open_browser.unwrap_or(true) && open_browser(&url).is_ok();
        text(
            json!({
                "url": url,
                "dir": dir,
                "opened_browser": opened,
                "note": note,
                "next": t("mcp-page-next", &[]),
            })
            .to_string(),
        )
    }

    #[tool(
        description = "A PNG preview (at most 800 px) of a layer: map (the image of the map \
                       objects that the last run wrote, without the candidates), or a raster \
                       template: orthophoto, hillshade, slope, relief, ndsm, or k5 in Berlin."
    )]
    async fn preview_layer(
        &self,
        Parameters(req): Parameters<PreviewLayer>,
    ) -> Result<CallToolResult, McpError> {
        let layer = req.layer.clone();
        let png = blocking(move || {
            let dir = project_dir(&req.dir)?;
            preview_png(&dir, &req.layer, PREVIEW_PX).map_err(|e| describe(&e))
        })
        .await;
        match png {
            Ok(png) => Ok(CallToolResult::success(vec![
                ContentBlock::text(t("mcp-preview-of", &[("layer", v(layer))])),
                ContentBlock::image(
                    base64::engine::general_purpose::STANDARD.encode(png),
                    "image/png",
                ),
            ])),
            Err(e) => failure(e),
        }
    }

    #[tool(
        description = "Whether a newer freemapper release exists: its version, release date, \
                       release notes and download size, or that this one is up to date. Installs \
                       nothing."
    )]
    async fn check_update(&self) -> Result<CallToolResult, McpError> {
        if !release_build() {
            return text(t("update-source-build", &[]));
        }
        match blocking(check_for_mcp).await {
            Ok(report) => text(report),
            Err(e) => failure(e),
        }
    }

    #[tool(
        description = "Install the newest freemapper release over this program. Call it only \
                       after the person agreed, with confirm true. The new version applies once \
                       the assistant restarts the freemapper server."
    )]
    async fn install_update(
        &self,
        Parameters(req): Parameters<InstallUpdate>,
    ) -> Result<CallToolResult, McpError> {
        if !release_build() {
            return text(t("update-source-build", &[]));
        }
        if !req.confirm {
            return failure(t("update-mcp-needs-confirm", &[]));
        }
        match blocking(install_for_mcp).await {
            Ok(report) => text(report),
            Err(e) => failure(e),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for FreemapperServer {
    /// The router's call, plus the note about a newer version on the one result that carries it.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let update_tool = matches!(request.name.as_ref(), "check_update" | "install_update");
        if update_tool {
            self.update_note().hold();
        }
        let response = self
            .tool_router
            .call(ToolCallContext::new(self, request, context))
            .await;
        if update_tool {
            let failed = match &response {
                Ok(CallToolResponse::Complete(result)) => result.is_error == Some(true),
                Ok(_) => false,
                Err(_) => true,
            };
            self.update_note().release(failed);
        }
        let mut response = response?;
        if let CallToolResponse::Complete(result) = &mut response
            && let Some(note) = self
                .adapter_note
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
        {
            result.content.push(ContentBlock::text(note));
        }
        if !update_tool
            && let CallToolResponse::Complete(result) = &mut response
            && let Some(note) = self.update_note().take()
        {
            result.content.push(ContentBlock::text(note));
        }
        Ok(response)
    }

    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("freemapper", env!("CARGO_PKG_VERSION")))
            .with_instructions(crate::text::text(
                "mcp-instructions",
                &[(
                    "states",
                    crate::text::v(crate::text::states_in_a_sentence(&crate::text::lang())),
                )],
            ))
    }
}

/// Serves MCP on stdin/stdout until the client disconnects.
/// `adapter_lines`: what the adapter folders had to say at the start.
pub async fn serve(cache: Cache, adapter_lines: Vec<String>) -> anyhow::Result<()> {
    // Before the first tool call: a signal never finds a run it cannot stop.
    let mut stop = crate::stop::StopSignals::new()?;
    let server = FreemapperServer::new(cache);
    server.tell_about_adapters(&adapter_lines);
    server.start_update_check();
    let jobs = Arc::clone(&server.jobs);
    let service = server.serve(rmcp::transport::stdio()).await?;
    let signal = tokio::select! {
        ended = service.waiting() => {
            ended?;
            None
        }
        signal = stop.recv() => Some(signal),
    };
    // The client is gone, so nobody can ask for a run that still goes on: it is stopped. One
    // that does not end in time is left behind with its lock freed, or the process would stay
    // until the run ends and hold the folder (ADR 0314).
    crate::stop::stop_runs(&jobs).await;
    if signal.is_some() || !jobs.idle() {
        crate::lock::release_all();
        std::process::exit(signal.map_or(0, crate::stop::Signal::exit_code));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_language_of_a_call_is_saved_in_the_project() {
        use freemapper::build::peripheral::MapLanguage;
        use freemapper::project::{MapKind, ProjectFile, init_project};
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
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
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
        let settings = |map_language| Settings {
            content: None,
            content_set: Vec::new(),
            contour_interval: None,
            steep_slope: None,
            face_slope: None,
            green_thresholds: None,
            map_language,
            open_sources_only: None,
            photo_vegetation: None,
        };
        settings(None).save(&project).unwrap();
        assert_eq!(ProjectFile::load(&project).unwrap().map_language, None);
        settings(Some(MapLanguageParam::En)).save(&project).unwrap();
        assert_eq!(
            ProjectFile::load(&project).unwrap().map_language,
            Some(MapLanguage::En)
        );
        settings(Some(MapLanguageParam::De)).save(&project).unwrap();
        assert_eq!(
            ProjectFile::load(&project).unwrap().map_language,
            Some(MapLanguage::De)
        );
        assert_eq!(MapLanguage::from(MapLanguageParam::En), MapLanguage::En);
    }

    #[test]
    fn the_photo_vegetation_of_a_call_is_saved_in_the_project() {
        use freemapper::project::{MapKind, PhotoVegetation, ProjectFile, init_project};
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
        let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        init_project(&project, &area, MapKind::Sprint, None, false, date, None).unwrap();
        let settings = |photo_vegetation| Settings {
            content: None,
            content_set: Vec::new(),
            contour_interval: None,
            steep_slope: None,
            face_slope: None,
            green_thresholds: None,
            map_language: None,
            open_sources_only: None,
            photo_vegetation,
        };
        let saved = || ProjectFile::load(&project).unwrap().photo_vegetation;
        settings(None).save(&project).unwrap();
        assert_eq!(saved(), PhotoVegetation::Off);
        settings(Some(PhotoVegetationParam::Candidates))
            .save(&project)
            .unwrap();
        assert_eq!(saved(), PhotoVegetation::Candidates);
        settings(Some(PhotoVegetationParam::Training))
            .save(&project)
            .unwrap();
        assert_eq!(saved(), PhotoVegetation::Training);
        settings(Some(PhotoVegetationParam::Off))
            .save(&project)
            .unwrap();
        assert_eq!(saved(), PhotoVegetation::Off);
        // Refused before anything is written, so a new project is not left behind.
        let asked = settings(Some(PhotoVegetationParam::Candidates));
        assert!(asked.check(MapKind::Sprint).is_ok());
        assert!(asked.check(MapKind::Forest).is_err());
        assert!(
            settings(Some(PhotoVegetationParam::Off))
                .check(MapKind::Forest)
                .is_ok()
        );
    }

    /// Every tool and parameter description of the macros: the ids and the English text.
    fn described() -> Vec<([String; 2], String)> {
        let mut out = Vec::new();
        let mut router = FreemapperServer::tool_router();
        let mut names: Vec<String> = router.map.keys().map(ToString::to_string).collect();
        names.sort();
        for name in names {
            let route = router.map.get_mut(name.as_str()).unwrap();
            let description = route.attr.description.clone().unwrap_or_default();
            out.push(([tool_id(&name), tool_id(&name)], description.to_string()));
            let mut schema = (*route.attr.input_schema).clone();
            for (param, description) in param_descriptions(&mut schema) {
                let text = description.as_str().unwrap_or_default().to_owned();
                out.push((param_ids(&name, &param), text));
            }
        }
        out
    }

    #[test]
    fn the_english_descriptions_equal_the_catalog() {
        let english = crate::text::TEXTS.message_ids("en");
        for (ids, text) in described() {
            let id = ids
                .iter()
                .find(|id| english.contains(*id))
                .unwrap_or_else(|| panic!("no text for {} in the catalog", ids[0]));
            let catalog = crate::text::TEXTS.text(&crate::text::Lang::english(), id, &[]);
            // A doc comment keeps its line breaks; the catalog has one line.
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(catalog, text, "{id}");
        }
    }

    #[test]
    fn every_description_in_the_catalog_belongs_to_a_tool_or_a_parameter() {
        let reachable: std::collections::BTreeSet<String> =
            described().into_iter().flat_map(|(ids, _)| ids).collect();
        for id in crate::text::TEXTS.message_ids("en") {
            if id.starts_with("mcp-tool-") || id.starts_with("mcp-param-") {
                assert!(reachable.contains(&id), "{id} names no tool or parameter");
            }
        }
    }

    #[test]
    fn the_tools_are_described_in_german() {
        let german = crate::text::TEXTS.parse_lang_arg("de").unwrap();
        let mut router = FreemapperServer::tool_router();
        localize_router(&mut router, &german);
        let route = router.map.get("find_place").unwrap();
        let description = route.attr.description.clone().unwrap();
        assert!(
            description.contains("OpenStreetMap Nominatim"),
            "{description}"
        );
        assert!(description.starts_with("Sucht"), "{description}");
        let schema = Value::Object((*route.attr.input_schema).clone());
        let query = schema["properties"]["query"]["description"]
            .as_str()
            .unwrap();
        assert!(query.starts_with("Name der Schule"), "{query}");
    }

    /// Prints the English catalog entries from the macros: `cargo test -p freemapper-cli
    /// print_the_english_descriptions -- --ignored --nocapture`.
    #[test]
    #[ignore = "a tool for the catalog, not a test"]
    fn print_the_english_descriptions() {
        let all = described();
        let mut texts: HashMap<String, std::collections::BTreeSet<String>> = HashMap::new();
        let mut uses: HashMap<String, usize> = HashMap::new();
        for (ids, text) in &all {
            texts
                .entry(ids[1].clone())
                .or_default()
                .insert(text.clone());
            *uses.entry(ids[1].clone()).or_default() += 1;
        }
        let mut printed = std::collections::BTreeSet::new();
        for (ids, text) in &all {
            let shared = ids[0] != ids[1] && texts[&ids[1]].len() == 1 && uses[&ids[1]] > 1;
            let id = if shared { &ids[1] } else { &ids[0] };
            if printed.insert(id.clone()) {
                println!("{id} = {text}");
            }
        }
    }

    #[test]
    fn the_update_note_is_given_once() {
        let mut note = UpdateNote::default();
        assert_eq!(note.take(), None);
        note.know("newer".into());
        assert_eq!(note.take(), Some("newer".into()));
        assert_eq!(note.take(), None);
        // Once given, a later check adds nothing.
        note.know("again".into());
        assert_eq!(note.take(), None);
    }

    #[test]
    fn an_update_tool_holds_the_note_and_gives_it_back_when_it_fails() {
        // Known before a failed update tool: known after it.
        let mut note = UpdateNote::Known("newer".into());
        note.hold();
        assert_eq!(note.take(), None);
        note.release(true);
        assert_eq!(note.take(), Some("newer".into()));
        // Unknown before, found while the tool ran, the tool failed: known now.
        let mut note = UpdateNote::default();
        note.hold();
        note.know("found".into());
        assert_eq!(note.take(), None);
        note.release(true);
        assert_eq!(note.take(), Some("found".into()));
        // Unknown before and after a failed tool: still waiting for the check.
        let mut note = UpdateNote::default();
        note.hold();
        note.release(true);
        note.know("later".into());
        assert_eq!(note.take(), Some("later".into()));
        // An update tool that answered gave the news: no note follows.
        let mut note = UpdateNote::Known("newer".into());
        note.hold();
        note.release(false);
        note.know("again".into());
        assert_eq!(note.take(), None);
    }

    #[test]
    fn project_dir_needs_a_project() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("school");
        let err = project_dir(project.to_str().unwrap()).unwrap_err();
        assert!(err.contains("create_project"), "{err}");
        std::fs::create_dir(&project).unwrap();
        std::fs::write(project.join("freemapper.toml"), "").unwrap();
        assert_eq!(project_dir(project.to_str().unwrap()).unwrap(), project);
    }

    #[test]
    fn empty_manual_raster_estimates_are_left_out_but_nonempty_ones_are_attached() {
        let mut answer = json!({"estimate": []});
        add_manual_rasters(&mut answer, Vec::new(), 0.0);
        assert!(answer.get("manual_rasters").is_none());

        add_manual_rasters(&mut answer, vec![json!({"name": "terrain.tif"})], 12.5);
        assert_eq!(
            answer["manual_rasters"],
            json!({"files": [{"name": "terrain.tif"}], "megabytes": 12.5})
        );
    }

    /// One job runs at a time: a call refused because another project's job runs changes nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_busy_server_refuses_a_pipeline_before_it_saves_the_settings() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path().join("p");
        let text = include_str!("../../../tests/fixtures/clara-zetkin-schule.geojson");
        init_project_for_sport(
            &project,
            &MapArea::from_geojson(text).unwrap(),
            MapKind::Schoolyard,
            Sport::Foot,
            None,
            false,
            chrono::NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
            None,
            None,
        )
        .unwrap();
        let file = project.join("freemapper.toml");
        let before = std::fs::read_to_string(&file).unwrap();
        let server = FreemapperServer::new(Cache::new(root.path().join("cache")));
        let (end, ended) = std::sync::mpsc::channel::<()>();
        server
            .jobs
            .start(
                &root.path().join("other"),
                Box::new(move |_, _| {
                    let _ = ended.recv();
                    Err("over".into())
                }),
            )
            .unwrap();
        let request = serde_json::from_value(
            json!({ "dir": project, "offline": true, "content": "full", "contour_interval": 1.0 }),
        )
        .unwrap();
        let answer = server.start_pipeline(Parameters(request)).await.unwrap();
        assert_eq!(answer.is_error, Some(true), "{answer:?}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        assert!(!project.join(crate::lock::LOCK_NAME).exists());
        drop(end);
    }

    #[test]
    fn paths_must_be_absolute_or_home() {
        assert!(resolve("projects/school").unwrap_err().contains("relative"));
        let home = dirs::home_dir().unwrap();
        assert_eq!(resolve("~/maps/x").unwrap(), home.join("maps/x"));
        assert_eq!(resolve("~\\maps").unwrap(), home.join("maps"));
        assert!(resolve("~").unwrap_err().contains("home folder itself"));
        let absolute = std::env::temp_dir().join("x");
        assert_eq!(resolve(absolute.to_str().unwrap()).unwrap(), absolute);
    }

    /// The home folder is refused however the path gets there: `.` and `..` are taken out of
    /// the path before it is compared.
    #[test]
    fn a_path_that_ends_in_the_home_folder_is_refused() {
        let home = dirs::home_dir().unwrap();
        let name = home.file_name().unwrap().to_str().unwrap();
        for path in [
            format!("~/../{name}"),
            "~/maps/..".to_string(),
            "~/.".to_string(),
            format!("~/maps/../../{name}/"),
            format!("{}/maps/..", home.display()),
        ] {
            let error = resolve(&path).unwrap_err();
            assert!(error.contains("home folder itself"), "{path}: {error}");
        }
        // What only passes through it is the folder it names.
        assert_eq!(resolve("~/maps/../school").unwrap(), home.join("school"));
        assert_eq!(resolve("~/./maps").unwrap(), home.join("maps"));
    }

    /// A file with a map area is a regular file of a few hundred KiB at most: a device, a
    /// folder or a file beyond the limit is not read.
    #[test]
    fn only_a_regular_file_of_limited_size_is_read_as_a_map_area() {
        let root = tempfile::tempdir().unwrap();
        let small = root.path().join("area.geojson");
        std::fs::write(&small, "{}").unwrap();
        assert_eq!(read_area_file(&small).unwrap(), "{}");

        let limit = usize::try_from(MAX_AREA_FILE_BYTES).unwrap();
        let full = root.path().join("full.geojson");
        std::fs::write(&full, " ".repeat(limit)).unwrap();
        assert_eq!(read_area_file(&full).unwrap().len(), limit);
        let large = root.path().join("large.geojson");
        std::fs::write(&large, " ".repeat(limit + 1)).unwrap();
        let error = read_area_file(&large).unwrap_err().to_string();
        assert_eq!(error, "larger than 4 MiB");

        let error = read_area_file(root.path()).unwrap_err().to_string();
        assert_eq!(error, "not a regular file");
        #[cfg(unix)]
        {
            let error = read_area_file(Path::new("/dev/zero"))
                .unwrap_err()
                .to_string();
            assert_eq!(error, "not a regular file");
        }
        assert!(read_area_file(&root.path().join("missing.geojson")).is_err());
    }

    /// `project_status` can answer every state a job has, also `cancelled` (the area page
    /// cancels a run): its description names each, in every language.
    #[test]
    fn the_description_of_project_status_names_every_state() {
        use crate::jobs::JobState;
        for code in [
            "cs", "da", "de", "en", "es", "et", "fi", "fr", "hu", "it", "lt", "lv", "nb", "nl",
            "pl", "pt", "ru", "sk", "sl", "sv", "uk",
        ] {
            let lang = crate::text::TEXTS.parse_lang_arg(code).unwrap();
            let description = crate::text::TEXTS.text(&lang, "mcp-tool-project-status", &[]);
            for state in [
                JobState::Running,
                JobState::Finished,
                JobState::Failed,
                JobState::Cancelled,
            ] {
                assert!(
                    description.contains(state.name()),
                    "{code}: {} is missing in {description}",
                    state.name()
                );
            }
        }
    }

    #[test]
    fn the_sport_of_a_call_is_taken_or_refused() {
        use freemapper::project::Sport;
        assert_eq!(map_sport(None), Ok(Sport::Foot));
        assert_eq!(map_sport(Some("mtbo")), Ok(Sport::Mtbo));
        assert!(map_sport(Some("ski")).unwrap_err().contains("ski"));
    }
}
