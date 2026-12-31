// SPDX-License-Identifier: AGPL-3.0-or-later

//! Project folder and project file (`freemapper.toml`).

use crate::note::{Arg, Note, note};
pub use freemapper_adapter_api::error::{TERRAIN_TILES_MD, TileToDownload, TilesToDownload};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::credit::{AlkisUse, CreditLine, UsedSources, lines_with_licences};
use freemapper_adapter_api::records::AdapterId;
use serde::{Deserialize, Serialize};

use crate::adapters::{RegionAdapter, registry};
use crate::area::GeoBox;
use crate::area::{AreaError, MapArea};
use crate::build::buildings::building_objects;
use crate::build::candidates::Rules;
use crate::build::canopy::{CanopyInput, canopy_objects};
use crate::build::content::ContentSettings;
use crate::build::open_land::{BASE_PART, is_osm_forest, walkable_base};
use crate::build::peripheral::{MapLanguage, PaperRect, PeripheralInfo, info_block, is_scale_bar};
use crate::build::points::{GENERALIZATION_SOURCE, HIDDEN_KEY};
use crate::build::source_block;
use crate::build::stairs::NAS_STAIR_LAYER;
use crate::crs::{BoundingBox, Crs};
use crate::derive::contours::{
    contour_interval_for, contour_lines, contours_from_geojson, contours_to_geojson,
    gaussian_smooth, generalize, terrain_inside,
};
use crate::derive::landforms::{
    DEFAULT_FACE_SLOPE_DEG, FACE_SLOPE_RANGE_DEG, STEEP_SLOPE_RANGE_DEG, height_jumps,
    knolls_and_depressions, landforms_from_geojson, landforms_to_geojson, rock_faces,
    steep_gradient,
};
use crate::derive::ndsm::{NdsmSources, POINT_CELL_M, add_point_heights, fill_holes, write_ndsm};
use crate::derive::orthophoto::{build_orthophoto, build_orthophoto_from_image};
use crate::derive::photo_model::{PhotoModel, photo_cover};
use crate::derive::relief::{RELIEF_SPAN_M, local_relief, relief_shade};
use crate::derive::terrain::{
    hillshade, mosaic_dtm, read_float_raster, slope_deg, slope_shade, write_gray_png,
};
use crate::derive::vegetation::{
    BuildingMask, CELL_M as VEGETATION_CELL_M, CellCounts, DEFAULT_THRESHOLDS_PCT, Thresholds,
    vegetation_areas, vegetation_to_geojson,
};
use crate::derive::{DeriveError, MAX_RASTER_SIDE_PX, max_area_side_m};
use crate::fetch::Product;
use crate::fetch::{Cache, FetchError, FetchMode, Fetcher, write_inside};
use crate::georef::{GeorefError, Georeferencing};
use crate::measure::SymbolScale;
pub use crate::ocd::convert::OcdReport;
use crate::ocd::convert::{Background, WorldFile, map_to_ocd, map_to_ocd_full_set};
use crate::omap::{
    MapDocument, MapObject, MapPart, OmapError, SymbolSet, TemplateKind, TemplateRef, XmlFormat,
    write_map,
};
use crate::raster::{GridSpec, Raster};
use crate::sources::alkis::{FetchArea, LandUse, fetch_land_use_in, parse_land_use};
use crate::sources::alkis::{fetch_buildings_in, parse_building_features, parse_buildings};
use crate::sources::alkis_nas;
use crate::sources::osm::{
    OsmFeature, TagFilter, cached_extract_date, extracts_for, features_from_geojson,
    features_to_geojson, fetch_extract, read_extract_with_way_nodes,
};
use crate::sources::osm_buildings::{self, is_building as is_osm_building};
use crate::sources::photo_model;
use crate::sources::region::{
    no_buildings_warnings, overlaps_in, raster_provider, raster_region_in, terrain_source,
};
use crate::sources::trees;
use crate::space::{Part, SpacePlan};
use crate::tiles::TileId;
use freemapper_adapter_api::geometry::{
    ground_overlaps_in, ground_reaches_beyond_coverage_in, rectangle,
};
use freemapper_adapter_api::info::{Country, Coverage};

mod export;
mod extras;
pub use crate::build::light::LightReport;
pub use crate::build::training::{FreeEnd, TrainingReport};
pub use export::*;
pub(crate) use extras::ExtraSets;

pub const PROJECT_FILE_NAME: &str = freemapper_contract::tags::SIDECAR_FILE;

/// What a PDF page of the map can fail with (the font subsets of freemapper-core).
pub use freemapper_render::pdf::PdfError;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("{}", crate::space::io_error_text(.0, .1))]
    Io(PathBuf, std::io::Error),
    #[error("project already exists: {0}")]
    AlreadyExists(PathBuf),
    #[error("map already exists (it may contain your work); use --force to replace it: {0}")]
    MapExists(PathBuf),
    #[error("vegetation from the orthophoto is for sprint maps only")]
    PhotoVegetationKind(MapKind),
    #[error("invalid scale 1:{0}")]
    InvalidScale(u32),
    #[error("invalid contour interval {0} m; it must lie between 0.25 m and 100 m")]
    InvalidContourInterval(f64),
    #[error("invalid steepness threshold {0}°; it must lie between 15° and 80°")]
    InvalidSteepSlope(f64),
    #[error("invalid face threshold {0}°; it must lie between 55° and 85°")]
    InvalidFaceSlope(f64),
    #[error(
        "invalid green thresholds {0}; give three or five percentages from 1 to 100, such as \
         20,35,50 or 20,35,50,35,56, rising within the first three and within the last two"
    )]
    InvalidGreenThresholds(String),
    #[error("invalid paper frame centre lon {lon}, lat {lat}; it must be a place on Earth")]
    InvalidPaperFrameCentre { lon: f64, lat: f64 },
    #[error("scale 1:{scale} is not allowed for {kind} maps; use {}", scale_range_text(*min, *max, " to "))]
    ScaleNotAllowed {
        kind: &'static str,
        scale: u32,
        /// The smallest scale denominator of the kind.
        min: u32,
        /// The largest one; equal to `min` for a kind of one scale.
        max: u32,
    },
    /// A scale in the range of the kind but none of its usual ones, given without the
    /// confirmation ([`init_project`]).
    #[error(
        "scale 1:{scale} is not a usual scale for {kind} maps (the usual ones are {}), and files at this scale may lie outside the IOF norm; confirm the scale with --accept-unusual-scale (accept_unusual_scale in MCP) to use it",
        usual_scales_text(kind)
    )]
    UnusualScaleNotConfirmed { kind: &'static str, scale: u32 },
    #[error("invalid project file: {0}")]
    Toml(String),
    /// The project file names a provider or a region this program has no adapter for: it was
    /// made with adapters that are not installed here.
    #[error(
        "the project file names the adapter \"{0}\", which this freemapper does not have; a newer freemapper may bring it (`freemapper update`), or it comes from your adapter folder (`freemapper adapters list` shows it) or, with --adapters-from-project on the command line, from the folder `adapters` of the project (only for a project you trust)"
    )]
    UnknownAdapter(String),
    #[error(transparent)]
    Area(#[from] AreaError),
    #[error(transparent)]
    Georef(#[from] GeorefError),
    #[error(transparent)]
    Omap(#[from] OmapError),
    #[error(transparent)]
    Fetch(#[from] FetchError),
    #[error(transparent)]
    Derive(#[from] DeriveError),
    #[error("no tiles fetched yet; run `freemapper fetch` first")]
    NotFetched,
    /// The caller asked to stop (see [`run_project_cancellable`]); what was written before is
    /// whole, and the next run continues.
    #[error("cancelled")]
    Cancelled,
    /// What is wrong with a layer or a template, as a message of the catalog.
    #[error("{0}")]
    Layer(Note),
    #[error("OCAD export: {0}")]
    Ocd(#[from] crate::ocd::file::OcdBuildError),
    #[error("PDF: {0}")]
    Pdf(#[from] PdfError),
    #[error(
        "{}: image and world file do not match the map area; run `freemapper derive` again",
        .0.display()
    )]
    TemplateOutdated(PathBuf),
    #[error("the map area needs tiles {} that were not fetched; run `freemapper fetch`", tile_names(.0))]
    TilesOutdated(Vec<TileId>),
    #[error("no ALKIS buildings stored for this map area; run `freemapper fetch` online first")]
    BuildingsNotFetched,
    #[error("no orthophoto stored for this map area; run `freemapper fetch` online first")]
    OrthophotoNotFetched,
    #[error("no terrain model stored for this map area; run `freemapper fetch` online first")]
    TerrainNotFetched,
    #[error(
        "a forest map needs a terrain model, and this region has none yet; make a sprint or schoolyard map there, or wait until the state publishes heights"
    )]
    TerrainRequired,
    #[error("an MTBO map needs a terrain model, and this region has none yet")]
    MtboTerrainRequired,
    #[error(
        "the data of {name} need a login: set the environment variables {user_env} (the user name) and {password_env} (the password); the account must have ordered: {}",
        .products.join(", ")
    )]
    CredentialsMissing {
        name: String,
        user_env: String,
        password_env: String,
        products: Vec<String>,
    },
    #[error("the stored OSM candidates do not cover the map area; run `freemapper fetch`")]
    CandidatesOutdated,
    /// Terrain tiles the person downloads after logging in (Portugal).
    #[error("{0}")]
    TilesToDownload(Box<TilesToDownload>),
    #[error("{}: {message}; run `freemapper fetch` again", path.display())]
    StoredCandidates { path: PathBuf, message: String },
    #[error(transparent)]
    Osm(#[from] crate::sources::osm::OsmError),
    #[error(
        "map area plus buffer is {width_m:.0} × {height_m:.0} m, more than {:.0} m per side; reduce the map area or buffer_m in freemapper.toml",
        max_area_side_m()
    )]
    AreaTooLarge { width_m: f64, height_m: f64 },
    #[error(
        "the orthophoto of this map area would need about {need_mib} MiB to decode (at 0.2 m per pixel), more than the cap of {limit_mib} MiB; raise it with FREEMAPPER_MAX_IMAGE_MIB=<MiB> (0: no cap) or reduce the map area or buffer_m in freemapper.toml"
    )]
    OrthophotoTooLarge { need_mib: u64, limit_mib: u64 },
    #[error(
        "the map area lies outside the supported states ({}); freemapper has data sources for those only so far",
        crate::adapters::region_names("en").join(", ")
    )]
    OutsideCoverage,
    /// A map whose centre lies in a region without a cadastre (Poland) and whose area reaches into a
    /// region of another country: it would be made half from each.
    #[error(
        "the map area lies on both sides of a country border; maps across a border are not supported yet, so draw the area inside one country"
    )]
    AreaCrossesCountry,
    /// The permit notes of a map in a region without a cadastre (Poland): their services, their
    /// authorities and their law are German.
    #[error(
        "the permit notes are not available for this region yet: they ask German services and name German authorities"
    )]
    PermitsNotForRegion,
    #[error("{}: {message}; run `freemapper fetch` again", path.display())]
    StoredBuildings { path: PathBuf, message: String },
    /// A part the run needs does not fit on its volume.
    #[error("{0}")]
    NotEnoughSpace(crate::space::Shortfall),
}

/// What [`MapKind::check_scale`] says of a scale inside the range of the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleClass {
    /// One of [`MapKind::allowed_scales`], which a UI lists.
    Usual,
    /// Any other scale in [`MapKind::scale_range`]: drawn after a confirmation.
    Unusual,
}

/// Kind of orienteering map. The suite contract defines its scales (ADR 0095).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapKind {
    Schoolyard,
    Sprint,
    /// Forest map after ISOM 2017-2 (spec 2026-11-13).
    Forest,
}

pub use freemapper_contract::Sport;

/// What freemapper adds to the [`Sport`] of the contract: the default scale of a sport and kind.
pub trait SportScale {
    /// The default for one sport and kind can be overridden without changing either range.
    fn default_scale(self, kind: MapKind) -> u32;
}

impl SportScale for Sport {
    fn default_scale(self, kind: MapKind) -> u32 {
        let key = format!(
            "FREEMAPPER_DEFAULT_SCALE_{}_{}",
            self.name().to_ascii_uppercase(),
            kind.name().to_ascii_uppercase(),
        );
        std::env::var(key)
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|&value| kind.check_scale(value).is_ok())
            .unwrap_or_else(|| kind.default_scale())
    }
}

/// The usual scales of the kind named `kind` as the texts list them, `1:3000, 1:4000, 1:5000`; empty for
/// a name that is no kind.
pub fn usual_scales_text(kind: &str) -> String {
    MapKind::from_name(kind)
        .map(|kind| {
            kind.allowed_scales()
                .iter()
                .map(|scale| format!("1:{scale}"))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

fn scale_range_text(min: u32, max: u32, between: &str) -> String {
    if min == max {
        format!("1:{min}")
    } else {
        format!("1:{min}{between}1:{max}")
    }
}

impl MapKind {
    /// Every kind freemapper writes.
    pub const ALL: [MapKind; 3] = [Self::Schoolyard, Self::Sprint, Self::Forest];

    /// The equivalent kind in the shared suite contract.
    pub fn contract(self) -> freemapper_contract::MapKind {
        match self {
            Self::Schoolyard => freemapper_contract::MapKind::Schoolyard,
            Self::Sprint => freemapper_contract::MapKind::Sprint,
            Self::Forest => freemapper_contract::MapKind::Forest,
        }
    }

    /// The kind with this name, as `freemapper.toml` and the command line write it.
    pub fn from_name(name: &str) -> Option<MapKind> {
        MapKind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn default_scale(self) -> u32 {
        self.contract().base_scale()
    }

    /// The map scales a UI lists. For schoolyard this is the only valid scale.
    /// Sprint and forest also accept unusual scales after a confirmation.
    pub fn allowed_scales(self) -> &'static [u32] {
        self.contract().drawing_scales()
    }

    /// The lowest and highest denominators, both included.
    pub fn scale_range(self) -> RangeInclusive<u32> {
        self.contract().scale_range()
    }

    /// The lower-case name, as `freemapper.toml` and the command line write it.
    pub fn name(self) -> &'static str {
        self.contract().name()
    }

    /// Whether a scale between the listed scales can be entered.
    pub fn accepts_unusual_scales(self) -> bool {
        matches!(self, Self::Sprint | Self::Forest)
    }

    /// Whether this kind needs a terrain model and uses the automatic forest contour interval.
    pub fn uses_forest_terrain(self) -> bool {
        matches!(self, Self::Forest)
    }

    /// The range of the kind joined by `between`: `1:500 to 1:8000`, or `1:1000` for a kind of
    /// one scale.
    fn range_text(self, between: &str) -> String {
        let range = self.scale_range();
        scale_range_text(*range.start(), *range.end(), between)
    }

    /// Refuses 0 and a scale outside the range of the kind (which freemapper-print would refuse
    /// later), and says of any other whether it is a usual one.
    pub fn check_scale(self, scale: u32) -> Result<ScaleClass, ProjectError> {
        if scale == 0 {
            return Err(ProjectError::InvalidScale(scale));
        }
        if self.allowed_scales().contains(&scale) {
            return Ok(ScaleClass::Usual);
        }
        if self.accepts_unusual_scales() && self.scale_range().contains(&scale) {
            return Ok(ScaleClass::Unusual);
        }
        let range = self.scale_range();
        Err(ProjectError::ScaleNotAllowed {
            kind: self.name(),
            scale,
            min: *range.start(),
            max: *range.end(),
        })
    }

    /// A note for an allowed scale that has a catch, shown after `init`: sprint 1:5000 is not in
    /// the norm, and a file at an unusual scale may lie outside it (forest 1:5000 has a row there,
    /// sprint 1:2000 has none); the note lists the usual scales.
    pub fn scale_note(self, scale: u32) -> Option<Note> {
        if self == Self::Sprint && scale == 5000 {
            return Some(note!("note-scale-outside-norm"));
        }
        matches!(self.check_scale(scale), Ok(ScaleClass::Unusual)).then(|| {
            note!(
                "note-scale-unusual",
                scale = scale.to_string(),
                usual = usual_scales_text(self.name())
            )
        })
    }

    pub fn default_buffer_m(self) -> f64 {
        match self {
            Self::Schoolyard => 20.0,
            Self::Sprint => 50.0,
            Self::Forest => 100.0,
        }
    }

    /// The symbol set of the map kind at this scale with the sheet symbols; the sprint map also
    /// gets the walkable area (belaufbare Fläche, ADR 0069).
    pub fn symbol_set(self, scale: u32) -> SymbolSet {
        match self {
            Self::Schoolyard => SymbolSet::school_2019().with_sheet_symbols(),
            Self::Sprint => SymbolSet::issprom_2019_enlarged(self.symbol_enlargement(scale))
                .with_sheet_symbols()
                .with_walkable_area(),
            Self::Forest => {
                SymbolSet::isom_2017_2(self.symbol_enlargement(scale)).with_sheet_symbols()
            }
        }
    }

    /// The base symbols of this map kind with the route symbols for the chosen sport.
    pub fn symbol_set_for(self, sport: Sport, scale: u32) -> SymbolSet {
        match (sport, self) {
            (Sport::Foot, _) => self.symbol_set(scale),
            (Sport::Mtbo, Self::Forest) => {
                SymbolSet::ismtbom_2022(scale, if scale <= 10_000 { 1.5 } else { 1.0 })
                    .with_sheet_symbols()
            }
            (Sport::Mtbo, _) => self.symbol_set(scale).with_mtbo_routes(scale, 1.5),
        }
    }

    /// Enlargement of the norm's symbols at this scale: the school set draws ISSprOM 2019 at
    /// 125 %; sprint and forest maps take the factor of the suite contract
    /// ([`freemapper_contract::MapKind::symbol_enlargement`]), the base scale divided by the
    /// scale between 1.0 and 4.0: ISSprOM 2019 at 200 % for 1:2000, ISOM 2017-2 at 150 % for
    /// 1:10000 and 200 % for 1:7500.
    pub fn symbol_enlargement(self, scale: u32) -> f64 {
        match self {
            Self::Schoolyard => crate::omap::symbol_set::SCHOOL_SYMBOL_ENLARGEMENT,
            Self::Sprint | Self::Forest => self.contract().symbol_enlargement(scale),
        }
    }

    /// Slope at which the slope template turns black: school grounds are flat, so their ramp is
    /// steeper to show small banks and ramps.
    pub fn slope_black_deg(self) -> f32 {
        match self {
            Self::Schoolyard => 15.0,
            Self::Sprint | Self::Forest => 30.0,
        }
    }

    /// Gaussian smoothing of the DTM before tracing contours, in metres.
    pub fn contour_sigma_m(self) -> f64 {
        match self {
            Self::Schoolyard => 1.5,
            Self::Sprint => 2.0,
            Self::Forest => 3.0,
        }
    }

    /// Width of the mean the local relief template is measured against (`derive/relief.rs`).
    pub fn relief_sigma_m(self) -> f64 {
        match self {
            Self::Schoolyard => 3.0,
            Self::Sprint => 5.0,
            Self::Forest => 8.0,
        }
    }

    /// Smallest height of a knoll, depth of a depression or drop of a bank candidate
    /// (`derive/landforms.rs`).
    pub fn landform_min_height_m(self) -> f64 {
        match self {
            Self::Schoolyard => 0.5,
            Self::Sprint | Self::Forest => 1.0,
        }
    }

    /// Contour interval in metres (spec §4.4); a forest map in flat land halves it
    /// (`derive::contours::contour_interval_for`).
    pub fn contour_interval_m(self) -> f64 {
        match self {
            Self::Schoolyard => 1.0,
            Self::Sprint => 2.0,
            Self::Forest => 5.0,
        }
    }
}

/// A paper frame: a sheet of `format` and `orientation` centred on a point (EPSG:4326).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperFrame {
    pub format: crate::paper::PaperFormat,
    pub orientation: crate::paper::Orientation,
    pub lon: f64,
    pub lat: f64,
}

/// Vegetation estimated from the orthophoto with a model (#674).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhotoVegetation {
    /// Not estimated; nothing is downloaded for it.
    #[default]
    Off,
    /// A candidate layer of its own.
    Candidates,
    /// The candidate layer, and the training map takes it in.
    Training,
}

impl PhotoVegetation {
    fn is_off(&self) -> bool {
        *self == Self::Off
    }

    /// Refuses the setting on a map kind it is not made for; `off` suits every kind.
    pub fn check(self, kind: MapKind) -> Result<(), ProjectError> {
        if self.is_off() || kind == MapKind::Sprint {
            Ok(())
        } else {
            Err(ProjectError::PhotoVegetationKind(kind))
        }
    }
}

/// Contents of `freemapper.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub map_kind: MapKind,
    #[serde(default, skip_serializing_if = "is_foot")]
    pub sport: Sport,
    pub scale_denominator: u32,
    pub declination_date: NaiveDate,
    pub buffer_m: f64,
    /// Identifier of the object the map area was taken from, e.g. `way/992423119`.
    pub map_area_source_id: Option<String>,
    /// Map area as GeoJSON geometry in EPSG:4326.
    pub map_area: serde_json::Value,
    /// EPSG code of the map's CRS, selected by its region. Older projects default to 25833.
    #[serde(default = "default_crs")]
    pub crs: u32,
    /// Who serves the rasters, from the raster region (missing in older projects).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<AdapterId>,
    /// Map title for the peripheral information; the folder name when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Contour interval in metres; without it `derive` picks the one of the map kind and the
    /// relief (`derive::contours::contour_interval_for`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contour_interval_m: Option<f64>,
    /// Language of the texts on the map margin (scale line, credit lines); German without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_language: Option<MapLanguage>,
    /// Whether vegetation is estimated from the orthophoto, and where it goes (#674); sprint
    /// maps only.
    #[serde(default, skip_serializing_if = "PhotoVegetation::is_off")]
    pub photo_vegetation: PhotoVegetation,
    /// Slope angle in degrees from which a patch of the terrain counts as steep when `derive`
    /// looks for earth banks and cliffs; without it the default of about 27° holds
    /// (`derive::landforms::steep_gradient`, ADR 0198).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steep_slope_deg: Option<f64>,
    /// Slope angle in degrees from which the ground is a rock face (symbol 206) when `derive`
    /// looks for faces; without it the default of 70° holds
    /// (`derive::landforms::DEFAULT_FACE_SLOPE_DEG`, ADR 0200).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_slope_deg: Option<f64>,
    /// The percentages from which `derive` draws the green shades of the point clouds: 406, 408,
    /// 410 by the density between 0.8 and 3 m, then 407, 409 by the undergrowth; without them
    /// [`DEFAULT_THRESHOLDS_PCT`] holds (ADR 0240).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub green_thresholds_pct: Option<[f64; 5]>,
    /// Leaves out the sources that carry a restriction on publication, so that the map can be
    /// passed on (ADR 0292): Byggnad and Ortofoto in Sweden, the point clouds of Flanders.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open_sources_only: bool,
    /// Paper frames to print, set on the area page; none when absent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paper_frames: Vec<PaperFrame>,
    /// Tiles used by the last `fetch`.
    #[serde(default)]
    pub tiles: Vec<TileRecord>,
    /// The ALKIS buildings of the last online `fetch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buildings: Option<AlkisRecord>,
    /// The ALKIS land use of the last online `fetch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_use: Option<AlkisRecord>,
    /// The layers of the sets of extra layers of the last online `fetch` (ADR 0149), by set key,
    /// then by file name under `data/<set key>`; Berlin's are written as `berlin_layers`, the
    /// field older project files have (`ExtraSets`). A layer without objects in the area is
    /// recorded with count 0.
    #[serde(flatten)]
    pub extra_sets: ExtraSets,
    /// The NAS layers (full ALKIS) of the last online `fetch`, by file name under
    /// `NAS_LAYERS_DIR`; empty outside the states with a NAS service. A layer without objects
    /// in the area is recorded with count 0, and `latest_update` is the newest `beginnt`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nas_layers: BTreeMap<String, AlkisRecord>,
    /// The city tree cadastres of the last online `fetch`, by dataset id under
    /// `TREE_LAYERS_DIR`; empty outside the cities of the table. A dataset without trees in the
    /// area is recorded with count 0, and `latest_update` is the newest tree survey date.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tree_layers: BTreeMap<String, AlkisRecord>,
    /// The OSM extract the candidates were read from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub osm: Option<OsmRecord>,
    /// The orthophoto from a WMS or WCS (GeoSN, LVermGeo, LGV, HVBG, LVermGeo SH: WMS; LAiV M-V: WCS); LGB orthophotos are tiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orthophoto: Option<WmsRecord>,
    /// The Berlin K5 map (1:5000) written as a template at `K5_RELPATH`; `flight` is the K5
    /// dataset date. Berlin only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub k5: Option<WmsRecord>,
    /// The terrain model of a per-area provider (LVermGeo, LGV, HVBG, LVermGeo SH, LAiV M-V), at [`TERRAIN_RELPATH`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<WcsRecord>,
    /// The surface model of a per-area provider, at [`SURFACE_RELPATH`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<WcsRecord>,
    /// nDSM point clouds used by the last `fetch`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ndsm_tiles: Vec<NdsmRecord>,
    /// The point-cloud tiles of the last `fetch`, for the vegetation candidates (ADR 0105);
    /// empty where the state publishes none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub point_clouds: Vec<PointCloudRecord>,
    /// What goes straight onto the map and what stays a candidate (ADR 0100); the `balanced`
    /// profile when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<ContentSettings>,
    /// The contour interval of the last `derive` when it is not the map kind's (a contract key,
    /// `[contours] interval_m`: freemapper-print names it); absent otherwise (ADR 0116).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contours: Option<ContourRecord>,
}

/// The `[contours]` record of `freemapper.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ContourRecord {
    /// The interval the contours were traced at, in metres.
    pub interval_m: f64,
}

// The tile and raster records live in `freemapper-adapter-api` (ADR 0082); the old paths stay.
use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::pointcloud::{PointCloudBackend, PointCloudRecord};
use freemapper_adapter_api::project::{RasterProject, RasterRecords};
use freemapper_adapter_api::rasters::{
    DeriveEnv, HeightInput, OrthophotoInput, RasterArea, RasterBackend, StoredRasters,
};
// The steps of a raster fetch that name no state, and the files they write.
use freemapper_adapter_api::records::on_grid;
pub use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
#[cfg(test)]
use freemapper_sources::raster_fetch::UNDATED_ORTHOPHOTO_MAX_AGE_DAYS;
pub(crate) use freemapper_sources::raster_fetch::{
    SURFACE_RELPATH, TERRAIN_RELPATH, WMS_ORTHOPHOTO_RELPATH,
};

/// The grid the area of the OSM record is stored on, in degrees (about a millimetre).
const STORED_DEGREE: f64 = 1e-8;

/// `area` as the OSM record stores it.
fn stored_geo_box(area: &GeoBox) -> [f64; 4] {
    [area.min_lat, area.min_lon, area.max_lat, area.max_lon]
        .map(|value| on_grid(value, STORED_DEGREE))
}

/// Which OSM extract the stored candidates come from and the area they cover.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OsmRecord {
    /// Date of the Geofabrik extract.
    pub extract: NaiveDate,
    /// Geographic box read: min latitude, min longitude, max latitude, max longitude.
    pub area: [f64; 4],
    pub count: usize,
    /// The features hold the residential land, which only the photo model needs (#674).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub residential: bool,
}

impl OsmRecord {
    fn covers(&self, area: &GeoBox) -> bool {
        let [min_lat, min_lon, max_lat, max_lon] = self.area;
        min_lat <= area.min_lat + STORED_DEGREE
            && min_lon <= area.min_lon + STORED_DEGREE
            && max_lat >= area.max_lat - STORED_DEGREE
            && max_lon >= area.max_lon - STORED_DEGREE
    }
}

/// Which ALKIS buildings were fetched and how current they are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlkisRecord {
    /// Queried area in the map's CRS: min easting, min northing, max easting, max northing.
    pub bbox: [f64; 4],
    pub fetched: NaiveDate,
    /// Newest `aktualit` among the buildings.
    pub latest_update: Option<NaiveDate>,
    pub count: usize,
    /// The states whose services delivered objects (missing in projects fetched before Berlin).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<AdapterId>,
    /// The individual datasets when a region uses several building services.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub datasets: Vec<String>,
}

impl AlkisRecord {
    fn covers(&self, bbox: &BoundingBox) -> bool {
        let [min_e, min_n, max_e, max_n] = self.bbox;
        min_e <= bbox.min_e && min_n <= bbox.min_n && max_e >= bbox.max_e && max_n >= bbox.max_n
    }
}

fn is_foot(sport: &Sport) -> bool {
    *sport == Sport::Foot
}

impl ProjectFile {
    pub fn symbol_set(&self) -> SymbolSet {
        self.map_kind
            .symbol_set_for(self.sport, self.scale_denominator)
    }

    fn needs_terrain(&self) -> bool {
        self.map_kind.uses_forest_terrain() || self.sport == Sport::Mtbo
    }

    fn terrain_required(&self) -> ProjectError {
        match self.sport {
            Sport::Foot => ProjectError::TerrainRequired,
            Sport::Mtbo => ProjectError::MtboTerrainRequired,
        }
    }

    /// The project file in `dir`, without the entries [`ProjectFile::load_reporting`] warns
    /// about.
    pub fn load(dir: &Path) -> Result<Self, ProjectError> {
        Self::load_reporting(dir, &mut |_| {})
    }

    /// The project file in `dir`. Entries whose name would become part of a file path but is
    /// not one freemapper knows (a hand-edited or crafted file: `../../x`, `/etc/x`) are left out
    /// with a warning through `progress`; the rest of the project loads (ADR 0059).
    pub fn load_reporting(
        dir: &Path,
        progress: &mut dyn FnMut(Note),
    ) -> Result<Self, ProjectError> {
        let path = dir.join(PROJECT_FILE_NAME);
        let text = std::fs::read_to_string(&path).map_err(|e| ProjectError::Io(path, e))?;
        let mut project: Self = toml::from_str(&text)
            .or_else(|error| {
                // Projects created with the first MTBO preview used a combined map kind.
                let mut legacy: toml::Table = toml::from_str(&text).map_err(|_| error.clone())?;
                if legacy.get("map_kind").and_then(toml::Value::as_str) != Some("mtbo")
                    || legacy.contains_key("sport")
                {
                    return Err(error);
                }
                legacy.insert("map_kind".into(), toml::Value::String("forest".into()));
                legacy.insert("sport".into(), toml::Value::String("mtbo".into()));
                legacy.try_into()
            })
            .map_err(|e| ProjectError::Toml(e.to_string()))?;
        // A code no map has (a file written by hand) must not become zone 33 in `crs()`.
        if Crs::from_epsg(project.crs).is_none() {
            return Err(ProjectError::Toml(format!(
                "crs = {} is not the EPSG code of a map; a map has ETRS89 / UTM, 25828 to 25836. \
                 Remove the line and fetch again",
                project.crs
            )));
        }
        if let Some(interval) = project.contour_interval_m {
            check_contour_interval(interval)?;
        }
        if let Some(slope) = project.steep_slope_deg {
            check_steep_slope(slope)?;
        }
        if let Some(slope) = project.face_slope_deg {
            check_face_slope(slope)?;
        }
        if let Some(percent) = project.green_thresholds_pct {
            check_green_thresholds(percent)?;
        }
        project.check_adapters()?;
        project.drop_unknown_names(progress);
        if project
            .map_kind
            .check_scale(project.scale_denominator)
            .is_err()
        {
            // Loadable all the same: the file may be edited by hand, and print decides. The dash
            // reads in every language of the catalog.
            progress(note!(
                "warning-scale-not-allowed",
                scale = project.scale_denominator.to_string(),
                kind = project.map_kind.name(),
                allowed = project.map_kind.range_text("–")
            ));
        }
        Ok(project)
    }

    /// Fails when the file names a provider or a region the registry has no adapter for.
    fn check_adapters(&self) -> Result<(), ProjectError> {
        let known_provider = |id: &AdapterId| {
            registry()
                .adapters()
                .any(|adapter| adapter.info().provider == *id)
        };
        if let Some(provider) = self.provider.as_ref().filter(|id| !known_provider(id)) {
            return Err(ProjectError::UnknownAdapter(provider.to_string()));
        }
        let records = [&self.buildings, &self.land_use]
            .into_iter()
            .flatten()
            .chain(self.extra_sets.values().flat_map(BTreeMap::values))
            .chain(self.nas_layers.values())
            .chain(self.tree_layers.values());
        for region in records.flat_map(|record| &record.regions) {
            if registry().get(region.as_str()).is_none() {
                return Err(ProjectError::UnknownAdapter(region.to_string()));
            }
        }
        Ok(())
    }

    /// Leaves out the layer records of the sets, the NAS and the tree cadastres whose key is no
    /// plain file name or no layer of the table, each with a warning; a set's are named by the
    /// state of its adapter. The key is shown escaped, as it may hold control
    /// characters.
    fn drop_unknown_names(&mut self, progress: &mut dyn FnMut(Note)) {
        let mut keep = |what: &str, name_de: &str, key: &str, known: bool| {
            // The catalogs word the reason by this key.
            let reason = if !freemapper_fs::is_plain_name(key) {
                "name"
            } else if !known {
                "unknown"
            } else {
                return true;
            };
            progress(note!(
                "warning-layer-entry-ignored",
                what = what,
                german = name_de,
                key = format!("{key:?}"),
                reason = reason
            ));
            false
        };
        let sets = extras::drawn_sets(registry());
        self.extra_sets.retain(|set, layers| {
            let Some((adapter, drawn)) = sets.iter().find(|(_, s)| s.info().key == set) else {
                return keep("set", "", set, false);
            };
            let names = &adapter.info().names;
            let family = extras::of_set(*drawn);
            layers.retain(|key, _| keep(&names.en, &names.de, key, family.has(key)));
            true
        });
        self.nas_layers
            .retain(|key, _| keep("NAS", "", key, extras::NAS.has(key)));
        self.tree_layers
            .retain(|key, _| keep("tree", "", key, extras::TREES.has(key)));
    }

    /// The title without control characters, or the folder name of `dir` with each
    /// `-`/`_`-separated word capitalized and joined by `-` (`clara-zetkin-schule` →
    /// `Clara-Zetkin-Schule`), or `Karte` when neither gives a text.
    pub fn display_title(&self, dir: &Path) -> String {
        if let Some(title) = self.title.as_deref().and_then(clean_title) {
            return title;
        }
        let name = folder_name(dir).unwrap_or_default();
        let title = name
            .split(['-', '_'])
            .filter(|word| !word.is_empty())
            .map(|word| {
                let mut chars = word.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join("-");
        clean_title(&title).unwrap_or_else(|| DEFAULT_TITLE.to_string())
    }

    /// The map's CRS. A project read from its file has a code of a map ([`Self::load_reporting`]
    /// refuses another); zone 33 stands for a code set in memory that no map has.
    pub fn crs(&self) -> Crs {
        Crs::from_epsg(self.crs).unwrap_or(Crs::Utm33)
    }

    /// The stored map area, checked like a drawn one ([`MapArea::validate`]): a hand-edited or
    /// crafted project file with an empty, crossing or oversized outline is an error, not a
    /// panic further down.
    pub fn area(&self) -> Result<MapArea, ProjectError> {
        let area = MapArea::from_geojson(&self.map_area.to_string())?;
        area.validate()?;
        Ok(area)
    }

    /// Map area plus buffer in the map's CRS.
    pub fn bbox(&self) -> Result<BoundingBox, ProjectError> {
        let area = self.area()?;
        Ok(area.projected_bbox_in(self.crs()).buffered(self.buffer_m))
    }

    /// Map area plus buffer in EPSG:25833, where the region boundaries are.
    pub fn region_bbox(&self) -> Result<BoundingBox, ProjectError> {
        let area = self.area()?;
        Ok(area.projected_bbox().buffered(self.buffer_m))
    }

    /// The area the buildings and the land use are fetched for: the box that decides the regions
    /// and the map area plus buffer in the CRS of the map, as the rasters are asked for it.
    pub(crate) fn fetch_area(&self) -> Result<FetchArea, ProjectError> {
        Ok(FetchArea {
            region_bbox: self.region_bbox()?,
            crs: self.crs(),
            bbox: self.bbox()?,
        })
    }

    /// Whether the content settings ask for the vegetation areas, and so for the point clouds.
    pub fn wants_vegetation(&self) -> bool {
        self.content
            .as_ref()
            .is_none_or(ContentSettings::wants_vegetation)
    }

    /// Whether the fetch gets the photo model. The setting counts on sprint maps only, also
    /// in a file written by hand.
    pub fn wants_photo_model(&self) -> bool {
        self.photo_vegetation != PhotoVegetation::Off && self.map_kind == MapKind::Sprint
    }

    /// Forgets everything fetched for another CRS, and deletes the stored data of it.
    fn drop_fetched(&mut self, dir: &Path) {
        for relpath in [
            BUILDINGS_RELPATH,
            LAND_USE_RELPATH,
            OSM_CANDIDATES_RELPATH,
            WMS_ORTHOPHOTO_RELPATH,
            K5_RELPATH,
            TERRAIN_RELPATH,
            TERRAIN_MOSAIC_RELPATH,
            ROCK_SEEN_RELPATH,
            TREE_COVER_RELPATH,
            SURFACE_RELPATH,
            PHOTO_COVER_RELPATH,
        ] {
            let path = dir.join(relpath);
            for file in [
                path.clone(),
                path.with_extension("jgw"),
                path.with_extension("pgw"),
                path.with_extension("tfw"),
            ] {
                freemapper_fs::remove_inside(dir, &file);
            }
        }
        self.tiles.clear();
        self.ndsm_tiles.clear();
        self.point_clouds.clear();
        self.buildings = None;
        self.land_use = None;
        for (_, set) in extras::drawn_sets(registry()) {
            let family = extras::of_set(set);
            for key in self
                .extra_sets
                .get(set.info().key)
                .into_iter()
                .flat_map(BTreeMap::keys)
            {
                extras::remove(dir, &family, key);
            }
        }
        self.extra_sets.clear();
        for key in self.nas_layers.keys() {
            extras::remove(dir, &extras::NAS, key);
        }
        self.nas_layers.clear();
        for key in self.tree_layers.keys() {
            extras::remove(dir, &extras::TREES, key);
        }
        self.tree_layers.clear();
        self.osm = None;
        self.orthophoto = None;
        self.k5 = None;
        self.terrain = None;
        self.surface = None;
    }

    pub fn save(&self, dir: &Path) -> Result<(), ProjectError> {
        let path = dir.join(PROJECT_FILE_NAME);
        let text = toml::to_string(self).map_err(|e| ProjectError::Toml(e.to_string()))?;
        Ok(write_inside(dir, &path, text.as_bytes())?)
    }
}

/// Creates the project folder `dir` with a project file for `area`. Refuses to overwrite an
/// existing project file, and refuses an unusual scale ([`ScaleClass::Unusual`]) unless
/// `accept_unusual_scale` confirms it; either way before anything is written.
pub fn init_project(
    dir: &Path,
    area: &MapArea,
    map_kind: MapKind,
    scale_denominator: Option<u32>,
    accept_unusual_scale: bool,
    declination_date: NaiveDate,
    title: Option<String>,
) -> Result<ProjectFile, ProjectError> {
    init_project_with_content(
        dir,
        area,
        map_kind,
        scale_denominator,
        accept_unusual_scale,
        declination_date,
        title,
        None,
    )
}

/// [`init_project`] with the content settings (ADR 0100) in the same write.
// The arguments are the fields of the new project file; a struct for one call would only rename them.
#[allow(clippy::too_many_arguments)]
pub fn init_project_with_content(
    dir: &Path,
    area: &MapArea,
    map_kind: MapKind,
    scale_denominator: Option<u32>,
    accept_unusual_scale: bool,
    declination_date: NaiveDate,
    title: Option<String>,
    content: Option<ContentSettings>,
) -> Result<ProjectFile, ProjectError> {
    init_project_for_sport(
        dir,
        area,
        map_kind,
        Sport::Foot,
        scale_denominator,
        accept_unusual_scale,
        declination_date,
        title,
        content,
    )
}

/// Initializes a project with an independently selected map kind and sport.
#[allow(clippy::too_many_arguments)]
pub fn init_project_for_sport(
    dir: &Path,
    area: &MapArea,
    map_kind: MapKind,
    sport: Sport,
    scale_denominator: Option<u32>,
    accept_unusual_scale: bool,
    declination_date: NaiveDate,
    title: Option<String>,
    content: Option<ContentSettings>,
) -> Result<ProjectFile, ProjectError> {
    let explicit = scale_denominator.is_some();
    let scale_denominator = scale_denominator.unwrap_or_else(|| sport.default_scale(map_kind));
    if map_kind.check_scale(scale_denominator)? == ScaleClass::Unusual
        && explicit
        && !accept_unusual_scale
    {
        return Err(ProjectError::UnusualScaleNotConfirmed {
            kind: map_kind.name(),
            scale: scale_denominator,
        });
    }
    let path = dir.join(PROJECT_FILE_NAME);
    if path.exists() {
        return Err(ProjectError::AlreadyExists(path));
    }
    area.validate()?;
    let region_bbox = area.projected_bbox().buffered(map_kind.default_buffer_m());
    check_map_area(area, map_kind.default_buffer_m())?;
    let crs = map_crs(&region_bbox);
    let provider = raster_provider(&region_bbox);
    check_size(
        &area
            .projected_bbox_in(crs)
            .buffered(map_kind.default_buffer_m()),
    )?;
    std::fs::create_dir_all(dir).map_err(|e| ProjectError::Io(dir.to_path_buf(), e))?;
    let project = ProjectFile {
        map_kind,
        sport,
        scale_denominator,
        declination_date,
        buffer_m: map_kind.default_buffer_m(),
        crs: crs.epsg(),
        provider,
        map_area_source_id: area.source_id.clone(),
        map_area: area.to_geojson_value(),
        title: title.as_deref().and_then(clean_title),
        contour_interval_m: None,
        map_language: None,
        photo_vegetation: PhotoVegetation::Off,
        steep_slope_deg: None,
        face_slope_deg: None,
        green_thresholds_pct: None,
        open_sources_only: false,
        paper_frames: Vec::new(),
        contours: None,
        tiles: Vec::new(),
        buildings: None,
        land_use: None,
        extra_sets: ExtraSets::default(),
        nas_layers: BTreeMap::new(),
        tree_layers: BTreeMap::new(),
        osm: None,
        orthophoto: None,
        k5: None,
        terrain: None,
        surface: None,
        ndsm_tiles: Vec::new(),
        point_clouds: Vec::new(),
        content,
    };
    // Always write a title: the PDF, freemapper-print and freemapper-courseplan then read the
    // same one instead of each deriving its own from the folder name.
    let mut project = project;
    project.title = Some(project.display_title(dir));
    project.save(dir)?;
    Ok(project)
}

use crate::fetch::tile_names;

/// Partial template files older than this are left over from interrupted runs.
const STALE_TEMPLATE_PART_AGE: std::time::Duration = std::time::Duration::from_secs(3600);

/// Default largest side of map area plus buffer: [`MAX_RASTER_SIDE_PX`] orthophoto pixels of
/// 0.2 m. `FREEMAPPER_MAX_AREA_SIDE_M` changes it; see [`max_area_side_m`].
pub const MAX_AREA_SIDE_M: f64 = MAX_RASTER_SIDE_PX as f64 * 0.2;

/// Products fetched for every project, in this order.
pub(crate) const ORTHOPHOTO_RELPATH: &str = "templates/orthophoto.jpg";
pub(crate) const HILLSHADE_RELPATH: &str = "templates/hillshade.png";
pub(crate) const SLOPE_RELPATH: &str = "templates/slope.png";
pub(crate) const RELIEF_RELPATH: &str = "templates/relief.png";
pub(crate) const NDSM_RELPATH: &str = "templates/ndsm.png";
/// The Berlin K5 map (1:5000) as fetched; a template the mapper draws on, optional.
pub(crate) const K5_RELPATH: &str = "templates/k5.png";
/// The key of the raster template whose record the project file keeps in `k5` and whose file
/// is `K5_RELPATH`: the one template there is. A second one needs a field of its own.
pub(crate) const K5_TEMPLATE: &str = "k5";
/// The terrain mosaic of a tile provider (LGB, GeoSN) cut to the map area plus buffer, with its
/// world file. `derive` writes it for every map (ADR 0134): the export reads the walking direction
/// of stairs, the ticks of banks and the height of cliffs from it, offline and without the tile
/// cache.
pub(crate) const TERRAIN_MOSAIC_RELPATH: &str = "data/terrain.tif";
/// Where the orthophoto shows rock, per metre (forest and sprint maps; `derive/rock_seen.rs`).
pub(crate) const ROCK_SEEN_RELPATH: &str = "data/rock-seen.tif";
/// The share of ground under trees per metre, from the nDSM (`derive::ndsm::tree_cover`); where
/// derive has no nDSM there is none. The training map reads it for the open land of parks.
pub(crate) const TREE_COVER_RELPATH: &str = "data/tree-cover.tif";
/// What the photo model sees in cells of 2 m (`derive/photo_model.rs`): 0 nothing, 1 wood,
/// 2 open land, 3 vineyard. Only a sprint map with `photo_vegetation` has it (#674).
pub(crate) const PHOTO_COVER_RELPATH: &str = "data/photo-cover.tif";
/// Contour lines from `derive` (GeoJSON in the map's CRS), input of the export.
const CONTOURS_RELPATH: &str = "data/contours.geojson";
/// Knolls, depressions, banks and cliffs from `derive` (GeoJSON in the map's CRS), input of the
/// export.
const LANDFORMS_RELPATH: &str = "data/landforms.geojson";
/// The vegetation areas from the point clouds (ADR 0105), in the map's CRS.
const VEGETATION_RELPATH: &str = "data/vegetation.geojson";
/// OSM features matching the candidate rules (GeoJSON, EPSG:4326), input of the export.
const OSM_CANDIDATES_RELPATH: &str = "data/osm-candidates.geojson";
/// ALKIS land use around the map area (GeoJSON in the map's CRS), input of the export.
pub(crate) const LAND_USE_RELPATH: &str = "data/alkis-land-use.geojson";
/// Skipped ALKIS features listed in a progress message.
const SKIPPED_SHOWN: usize = 5;
/// Folder of the extra Berlin layers, one `<file>.geojson` per layer (GeoJSON as served, EPSG:25833).
#[cfg(test)]
pub(crate) const BERLIN_LAYERS_DIR: &str = "data/berlin";
/// Folder of the NAS layers (full ALKIS), one `<file>.geojson` per layer (GeoJSON in the map's CRS).
pub(crate) const NAS_LAYERS_DIR: &str = "data/alkis-nas";
/// Folder of the city tree cadastres, one `<dataset id>.geojson` per dataset (point features in
/// the map's CRS, `sources::trees`).
pub(crate) const TREE_LAYERS_DIR: &str = "data/trees";
/// ALKIS buildings around the map area, as fetched (GeoJSON in the map's CRS).
pub(crate) const BUILDINGS_RELPATH: &str = "data/alkis-buildings.geojson";

/// A project after a new map area was saved, with why the data fetched for the old area was
/// dropped, if it was.
#[derive(Debug)]
pub struct AreaSaved {
    pub project: ProjectFile,
    /// The new area lies in another UTM zone.
    pub zone_changed: bool,
    /// Another provider serves the new area, in the same zone or not.
    pub provider_changed: bool,
}

impl AreaSaved {
    /// Whether the fetched data was dropped: the next `fetch` loads it again for the new area.
    pub fn dropped_fetched(&self) -> bool {
        self.zone_changed || self.provider_changed
    }
}

/// Sets the map area of the project in `dir` (from the area selection page), keeping every other
/// setting. Data fetched for the old area is fetched again for the new one by the next `fetch`;
/// the result says whether it was dropped and why.
pub fn set_map_area(dir: &Path, area: &MapArea) -> Result<AreaSaved, ProjectError> {
    set_map_area_with_content(dir, area, None)
}

/// [`set_map_area`] that also stores `content` (ADR 0100) in the same write; `None` leaves the
/// saved settings as they are.
pub fn set_map_area_with_content(
    dir: &Path,
    area: &MapArea,
    content: Option<ContentSettings>,
) -> Result<AreaSaved, ProjectError> {
    area.validate()?;
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    // Projects saved before the provider was recorded: that of the old area.
    let old_provider = project
        .provider
        .clone()
        .or_else(|| project.region_bbox().ok().and_then(|b| raster_provider(&b)));
    project.map_area = area.to_geojson_value();
    project.map_area_source_id = area.source_id.clone();
    let region_bbox = project.region_bbox()?;
    check_map_area(area, project.buffer_m)?;
    // Data fetched in the other UTM zone cannot be compared with the new area: fetch it again.
    let crs = map_crs(&region_bbox);
    check_size(&area.projected_bbox_in(crs).buffered(project.buffer_m))?;
    // Another provider (in the same zone) serves other rasters: fetch them again too.
    let provider = raster_provider(&region_bbox);
    let provider_changed = old_provider.is_some() && old_provider != provider;
    let zone_changed = crs != project.crs();
    if zone_changed || provider_changed {
        project.crs = crs.epsg();
        project.drop_fetched(dir);
    }
    project.provider = provider;
    if content.is_some() {
        project.content = content;
    }
    project.save(dir)?;
    Ok(AreaSaved {
        project,
        zone_changed,
        provider_changed,
    })
}

/// Sets what goes straight onto the map and what stays a candidate (ADR 0100) for the project in
/// `dir`, keeping every other setting; `None` takes the project back to the default. The map is
/// written by the next `export`.
pub fn set_content(
    dir: &Path,
    content: Option<ContentSettings>,
) -> Result<ProjectFile, ProjectError> {
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    project.content = content;
    project.save(dir)?;
    Ok(project)
}

/// The contour intervals a project may ask for, in metres. A tiny one would trace more lines than
/// the memory holds.
const CONTOUR_INTERVAL_RANGE_M: std::ops::RangeInclusive<f64> = 0.25..=100.0;

/// Refuses a contour interval outside 0.25 to 100 m.
pub fn check_contour_interval(interval_m: f64) -> Result<(), ProjectError> {
    if CONTOUR_INTERVAL_RANGE_M.contains(&interval_m) {
        Ok(())
    } else {
        Err(ProjectError::InvalidContourInterval(interval_m))
    }
}

/// A contour interval as a person writes it: `auto` (the choice of `derive`, `None`) or metres
/// with a dot or a comma, such as `2,5`.
pub fn parse_contour_interval(text: &str) -> Result<Option<f64>, ProjectError> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let interval: f64 = text.replace(',', ".").parse().unwrap_or(f64::NAN);
    check_contour_interval(interval)?;
    Ok(Some(interval))
}

/// Sets the contour interval of the project in `dir`; `None` gives the choice back to `derive`
/// (the map kind's interval, 2.5 m in a flat forest). The next `derive` traces at it.
pub fn set_contour_interval(
    dir: &Path,
    interval_m: Option<f64>,
) -> Result<ProjectFile, ProjectError> {
    if let Some(interval) = interval_m {
        check_contour_interval(interval)?;
    }
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    if project.contour_interval_m != interval_m {
        project.contour_interval_m = interval_m;
        project.save(dir)?;
    }
    Ok(project)
}

/// Sets the language of the map margin in the project of `dir`; `None` gives back the default,
/// German. The next export writes the margin in it.
pub fn set_map_language(
    dir: &Path,
    language: Option<MapLanguage>,
) -> Result<ProjectFile, ProjectError> {
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    if project.map_language != language {
        project.map_language = language;
        project.save(dir)?;
    }
    Ok(project)
}

/// Sets whether vegetation is estimated from the orthophoto of the project in `dir`; refused for
/// other than sprint maps.
pub fn set_photo_vegetation(
    dir: &Path,
    value: PhotoVegetation,
) -> Result<ProjectFile, ProjectError> {
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    value.check(project.map_kind)?;
    if project.photo_vegetation != value {
        project.photo_vegetation = value;
        project.save(dir)?;
    }
    Ok(project)
}

/// Refuses a steep slope outside [`STEEP_SLOPE_RANGE_DEG`].
pub fn check_steep_slope(slope_deg: f64) -> Result<(), ProjectError> {
    if STEEP_SLOPE_RANGE_DEG.contains(&slope_deg) {
        Ok(())
    } else {
        Err(ProjectError::InvalidSteepSlope(slope_deg))
    }
}

/// A steep slope as a person writes it: `auto` (the default, `None`) or degrees with a dot or a
/// comma, such as `55`.
pub fn parse_steep_slope(text: &str) -> Result<Option<f64>, ProjectError> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let slope: f64 = text.replace(',', ".").parse().unwrap_or(f64::NAN);
    check_steep_slope(slope)?;
    Ok(Some(slope))
}

/// Sets the steep slope of the project in `dir`; `None` gives back the default. The next
/// `derive` looks for banks and cliffs with it.
pub fn set_steep_slope(dir: &Path, slope_deg: Option<f64>) -> Result<ProjectFile, ProjectError> {
    if let Some(slope) = slope_deg {
        check_steep_slope(slope)?;
    }
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    if project.steep_slope_deg != slope_deg {
        project.steep_slope_deg = slope_deg;
        project.save(dir)?;
    }
    Ok(project)
}

/// Sets the paper frames of the project in `dir`; an empty list removes the key.
pub fn set_paper_frames(dir: &Path, frames: &[PaperFrame]) -> Result<ProjectFile, ProjectError> {
    check_paper_frames(frames)?;
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    if project.paper_frames != frames {
        project.paper_frames = frames.to_vec();
        project.save(dir)?;
    }
    Ok(project)
}

/// Checks that every frame centre is a finite point in EPSG:4326, as [`set_paper_frames`] does
/// before it writes.
pub fn check_paper_frames(frames: &[PaperFrame]) -> Result<(), ProjectError> {
    for f in frames {
        let ok = f.lon.is_finite()
            && f.lat.is_finite()
            && (-180.0..=180.0).contains(&f.lon)
            && (-90.0..=90.0).contains(&f.lat);
        if !ok {
            return Err(ProjectError::InvalidPaperFrameCentre {
                lon: f.lon,
                lat: f.lat,
            });
        }
    }
    Ok(())
}

/// Refuses a face slope outside [`FACE_SLOPE_RANGE_DEG`].
pub fn check_face_slope(slope_deg: f64) -> Result<(), ProjectError> {
    if FACE_SLOPE_RANGE_DEG.contains(&slope_deg) {
        Ok(())
    } else {
        Err(ProjectError::InvalidFaceSlope(slope_deg))
    }
}

/// A face slope as a person writes it: `auto` (the default, `None`) or degrees with a dot or a
/// comma, such as `75`.
pub fn parse_face_slope(text: &str) -> Result<Option<f64>, ProjectError> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let slope: f64 = text.replace(',', ".").parse().unwrap_or(f64::NAN);
    check_face_slope(slope)?;
    Ok(Some(slope))
}

/// Sets the face slope of the project in `dir`; `None` gives back the default. The next
/// `derive` looks for rock faces with it.
pub fn set_face_slope(dir: &Path, slope_deg: Option<f64>) -> Result<ProjectFile, ProjectError> {
    if let Some(slope) = slope_deg {
        check_face_slope(slope)?;
    }
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    if project.face_slope_deg != slope_deg {
        project.face_slope_deg = slope_deg;
        project.save(dir)?;
    }
    Ok(project)
}

/// Refuses green thresholds outside 1 to 100 % or that do not rise.
pub fn check_green_thresholds(percent: [f64; 5]) -> Result<(), ProjectError> {
    let [slow, walk, impassable, under_slow, under_walk] = percent;
    if percent.iter().all(|p| (1.0..=100.0).contains(p))
        && slow < walk
        && walk < impassable
        && under_slow < under_walk
    {
        Ok(())
    } else {
        Err(ProjectError::InvalidGreenThresholds(
            percent.map(|p| p.to_string()).join(","),
        ))
    }
}

/// Green thresholds as a person writes them: `auto` (the defaults, `None`), the three
/// percentages of 406, 408 and 410, or those followed by the two of 407 and 409, separated by
/// commas, with a dot for decimals.
pub fn parse_green_thresholds(text: &str) -> Result<Option<[f64; 5]>, ProjectError> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let refused = || ProjectError::InvalidGreenThresholds(text.to_string());
    let numbers: Vec<f64> = text
        .split(',')
        .map(|n| n.trim().parse().map_err(|_| refused()))
        .collect::<Result<_, _>>()?;
    let mut percent = DEFAULT_THRESHOLDS_PCT;
    match numbers.len() {
        3 | 5 => percent[..numbers.len()].copy_from_slice(&numbers),
        _ => return Err(refused()),
    }
    check_green_thresholds(percent)?;
    Ok(Some(percent))
}

/// Sets the green thresholds of the project in `dir`; `None` gives back the defaults. The next
/// `derive` classifies the point clouds with them.
pub fn set_green_thresholds(
    dir: &Path,
    percent: Option<[f64; 5]>,
) -> Result<ProjectFile, ProjectError> {
    if let Some(percent) = percent {
        check_green_thresholds(percent)?;
    }
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    if project.green_thresholds_pct != percent {
        project.green_thresholds_pct = percent;
        project.save(dir)?;
    }
    Ok(project)
}

/// Leaves restricted sources out of the project in `dir`, or takes them again. The next `fetch`
/// acts on it.
pub fn set_open_sources_only(dir: &Path, only: bool) -> Result<ProjectFile, ProjectError> {
    let mut project = ProjectFile::load(dir)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    if project.open_sources_only != only {
        project.open_sources_only = only;
        project.save(dir)?;
    }
    Ok(project)
}

/// Whether the project leaves out the buildings of its region, because their source carries a
/// restriction on publication.
fn leaves_out_buildings(project: &ProjectFile, region_bbox: &BoundingBox) -> bool {
    project.open_sources_only
        && raster_region_in(registry(), region_bbox)
            .is_some_and(|adapter| adapter.buildings_restricted())
}

/// Whether the map in `dir` can hold objects from a source with a restriction on publication
/// (ADR 0292). The settings do not count: a kept map is older than they may be, and its buildings
/// do not say whether they come from the register. So every map of a region with a restricted
/// register can hold them. The vegetation from point clouds says so in the map and the candidate
/// layers, which go along. The raster templates do not.
pub fn map_may_hold_restricted_data(dir: &Path, project: &ProjectFile) -> bool {
    let Ok(region_bbox) = project.region_bbox() else {
        return true;
    };
    restricted_data_in(&region_bbox, || holds_point_cloud_vegetation(dir))
}

/// Whether the map in `dir` or one of its candidate layers holds vegetation from point clouds.
/// A file that cannot be read counts as one that does.
fn holds_point_cloud_vegetation(dir: &Path) -> bool {
    let key = crate::build::content::POINT_CLOUD_KEY.as_bytes();
    let holds = |path: &Path| {
        std::fs::read(path).map_or(true, |map| map.windows(key.len()).any(|part| part == key))
    };
    holds(&map_path(dir))
        || crate::gratic::candidate_relpaths()
            .map(|relpath| dir.join(relpath))
            .any(|path| path.exists() && holds(&path))
}

fn restricted_data_in(region_bbox: &BoundingBox, has_vegetation: impl Fn() -> bool) -> bool {
    raster_region_in(registry(), region_bbox).is_some_and(|adapter| {
        adapter.buildings_restricted() || (adapter.point_cloud_restricted() && has_vegetation())
    })
}

/// Whether the buildings of a map come from the OSM extract: its region has no register of them,
/// their service did not answer (`fell_back`), or the project leaves them out.
fn takes_osm_buildings(project: &ProjectFile, area: &FetchArea, fell_back: bool) -> bool {
    fell_back || buildings_from_osm(area) || leaves_out_buildings(project, &area.region_bbox)
}

/// Whether the project asks for point clouds it may have: it wants the vegetation, and a
/// project of open sources only gets none where they are restricted.
pub(crate) fn wants_point_clouds(project: &ProjectFile, region_bbox: &BoundingBox) -> bool {
    project.wants_vegetation()
        && !(project.open_sources_only
            && raster_region_in(registry(), region_bbox)
                .is_some_and(|adapter| adapter.point_cloud_restricted()))
}

/// Whether a map of `region_bbox` (EPSG:25833) is made from OSM alone: its region supplies
/// the OSM extracts and nothing else ([`Coverage::OsmOnly`]), so no raster is fetched or derived.
pub(crate) fn osm_only(region_bbox: &BoundingBox) -> bool {
    raster_region_in(registry(), region_bbox)
        .is_some_and(|adapter| adapter.info().coverage == Coverage::OsmOnly)
}

/// Whether the region of a map of `region_bbox` has no cadastre (ALKIS): the buildings and the
/// land use come from OSM alone. That holds for [`Coverage::OsmOnly`] and [`Coverage::Rasters`].
pub(crate) fn no_cadastre(region_bbox: &BoundingBox) -> bool {
    raster_region_in(registry(), region_bbox)
        .is_some_and(|adapter| adapter.info().coverage != Coverage::Full)
}

/// Whether the buildings of the region of the map of `area` come from OpenStreetMap
/// ([`RegionAdapter::buildings_from_osm_in`]).
pub(crate) fn buildings_from_osm(area: &FetchArea) -> bool {
    raster_region_in(registry(), &area.region_bbox)
        .is_some_and(|adapter| adapter.buildings_from_osm_in(area))
}

/// Whether the region of the map of `area` has no cadastre but a service of buildings of its
/// own for this area (Austria: Tirol, Vienna and the BEV, ADR 0223, 0228): its `AlkisSource::buildings` is
/// asked although the land use comes from OSM.
pub(crate) fn buildings_from_service_without_cadastre(area: &FetchArea) -> bool {
    raster_region_in(registry(), &area.region_bbox).is_some_and(|adapter| {
        adapter.info().coverage != Coverage::Full
            && adapter.alkis().is_some()
            && !adapter.buildings_from_osm_in(area)
    })
}

/// Whether the region of a map of `region_bbox` keeps the OSM buildings when the service of its
/// buildings does not answer ([`RegionAdapter::buildings_fall_back_to_osm`]).
pub(crate) fn buildings_fall_back_to_osm(region_bbox: &BoundingBox) -> bool {
    raster_region_in(registry(), region_bbox)
        .is_some_and(|adapter| adapter.buildings_fall_back_to_osm())
}

/// Whether `error` says that a service did not answer: no connection, a server error, an answer
/// that is too large, an address that does not exist, or (offline) nothing stored. A refusal of
/// the host policy, a full disk and a stop are not: they must reach the person as they are.
fn service_did_not_answer(error: &ProjectError) -> bool {
    matches!(
        error,
        ProjectError::Fetch(
            FetchError::Http { .. } | FetchError::NotFound(_) | FetchError::TooLarge { .. }
        ) | ProjectError::BuildingsNotFetched
    )
}

/// [`fetch_buildings_into`], and for a region that falls back to OSM
/// ([`buildings_fall_back_to_osm`]) a service that does not answer is a warning: the file of the
/// buildings stays as it is (an empty one if there is none), no record is returned, and the
/// second value is `true`, so that the fetch of the OSM extract keeps its buildings. Official
/// buildings stored for the area are kept instead (`previous`), and the second value is `false`.
fn fetch_buildings_or_fall_back(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    area: &FetchArea,
    mode: FetchMode,
    previous: Option<&AlkisRecord>,
    progress: &mut dyn FnMut(Note),
) -> Result<(Option<AlkisRecord>, bool), ProjectError> {
    match fetch_buildings_into(dir, fetcher, cache, area, mode, previous, progress) {
        Err(error)
            if buildings_fall_back_to_osm(&area.region_bbox) && service_did_not_answer(&error) =>
        {
            let path = dir.join(BUILDINGS_RELPATH);
            // The record of buildings from OSM names no region.
            if let Some(official) = previous.filter(|record| {
                !record.regions.is_empty() && record.covers(&area.bbox) && path.exists()
            }) {
                progress(note!(
                    "warning-buildings-service-down-kept",
                    cadastre = cadastre_name(&area.region_bbox),
                    error = error.to_string(),
                    fetched = official.fetched.to_string()
                ));
                return Ok((None, false));
            }
            progress(note!(
                "warning-buildings-service-down-osm",
                cadastre = cadastre_name(&area.region_bbox),
                error = error.to_string()
            ));
            if !path.exists() {
                write_inside(dir, &path, br#"{"features":[],"type":"FeatureCollection"}"#)?;
            }
            Ok((None, true))
        }
        other => Ok((other?, false)),
    }
}

/// The buildings of the register an earlier fetch stored leave the project; the fetch of the
/// OSM extract stores those of OSM in their place.
fn drop_restricted_buildings(
    dir: &Path,
    project: &mut ProjectFile,
    progress: &mut dyn FnMut(Note),
) -> Result<(), ProjectError> {
    progress(note!("warning-open-sources-buildings"));
    let path = dir.join(BUILDINGS_RELPATH);
    // The record of buildings from OSM names no region; those stay.
    let official = project
        .buildings
        .as_ref()
        .is_some_and(|record| !record.regions.is_empty());
    if official || !path.exists() {
        write_inside(dir, &path, br#"{"features":[],"type":"FeatureCollection"}"#)?;
        project.buildings = None;
        project.save(dir)?;
    }
    Ok(())
}

/// Stores the OSM buildings `features` as the buildings of the project in [`BUILDINGS_RELPATH`]
/// and returns their record. They have no register: the record names no region.
fn store_osm_buildings(
    dir: &Path,
    area: &FetchArea,
    features: &[OsmFeature],
    progress: &mut dyn FnMut(Note),
) -> Result<AlkisRecord, ProjectError> {
    let text = osm_buildings::buildings_geojson(features, area.crs);
    let parsed = parse_buildings(&text).map_err(FetchError::from)?;
    write_inside(dir, &dir.join(BUILDINGS_RELPATH), text.as_bytes())?;
    let count = parsed.buildings.len();
    progress(note!("progress-osm-buildings", count = count));
    let bbox = &area.bbox;
    Ok(AlkisRecord {
        datasets: Vec::new(),
        bbox: [
            bbox.min_e.floor(),
            bbox.min_n.floor(),
            bbox.max_e.ceil(),
            bbox.max_n.ceil(),
        ],
        fetched: crate::clock::today(),
        latest_update: None,
        count,
        regions: Vec::new(),
    })
}

/// Whether the region of a map of `region_bbox` lies outside Germany: what only German sources
/// can give (the permit notes) is not available there.
pub(crate) fn outside_germany(region_bbox: &BoundingBox) -> bool {
    raster_region_in(registry(), region_bbox)
        .is_some_and(|adapter| adapter.info().country != Country::De)
}

/// The name of the cadastre of the region of a map of `region_bbox`: ALKIS for the German
/// states, EGiB for Poland, RÚIAN for Czechia, Lantmäteriet for Sweden, swisstopo for Switzerland, BEV for Austria, INSPIRE for Spain, the DGT for Portugal, ETAK for Estonia. The progress lines and warnings of the cadastre
/// downloads name it.
pub(crate) fn cadastre_name(region_bbox: &BoundingBox) -> &'static str {
    match raster_region_in(registry(), region_bbox).map(|adapter| adapter.info().country) {
        Some(Country::Pl) => "EGiB",
        Some(Country::Cz) => "RÚIAN",
        // Its land cover; it has no buildings (they come from OpenStreetMap).
        Some(Country::Se) => "Lantmäteriet",
        // It has no cadastre in this stage: its buildings and land use come from OpenStreetMap.
        Some(Country::Ch) => "swisstopo",
        // No cadastre: the buildings come from the services of Tirol and Vienna, elsewhere from
        // the BEV (ADR 0223, 0228).
        Some(Country::At) => "BEV/Tirol/Wien",
        // No cadastre: the buildings and the land use come from OpenStreetMap.
        Some(Country::Gb | Country::GbNir | Country::It | Country::No) => "OpenStreetMap",
        // The buildings and the land use of the topographic database of the survey.
        Some(Country::Fi) => "Maanmittauslaitos",
        // The Estonian Topographic Database.
        Some(Country::Ee) => "ETAK",
        // The buildings and the land use of GeoDanmark Vektor.
        Some(Country::Dk) => "GeoDanmark",
        Some(Country::Fr) => "IGN",
        Some(Country::Es) => "INSPIRE",
        // The land cover COS of the DGT; the buildings come from OpenStreetMap.
        Some(Country::Pt) => "DGT",
        // The buildings of the BAG and the land use of the BGT, both from PDOK.
        Some(Country::Nl) => "BAG/BGT",
        // No cadastre yet: the buildings and the land use come from OpenStreetMap.
        Some(Country::Be) => "OpenStreetMap",
        Some(Country::De) | None => "ALKIS",
    }
}

/// The CRS of a map of `region_bbox` (EPSG:25833): that of its raster region.
pub(crate) fn map_crs(region_bbox: &BoundingBox) -> Crs {
    freemapper_adapter_api::geometry::map_crs_in(registry(), region_bbox)
}

fn default_crs() -> u32 {
    Crs::Utm33.epsg()
}

/// Refuses a map area plus buffer outside every supported region or across a border its
/// rasters end at. `bbox` is the box around the map in EPSG:25833, where the boundaries are; it
/// names the region. `ground` is what the map covers there ([`map_ground`]) and decides whether
/// the map crosses a border: far from 15° east the box holds corners the map does not cover.
/// The size is not judged here either, for the same reason (a square of 3900 m measures 5320 m
/// in the zone-33 box in Las Palmas): [`check_size`] takes the box in the map's CRS.
pub(crate) fn check_area(
    bbox: &BoundingBox,
    ground: &geo_types::Polygon<f64>,
) -> Result<(), ProjectError> {
    let Some(region) = raster_region_in(registry(), bbox) else {
        return Err(ProjectError::OutsideCoverage);
    };
    // A region without a cadastre cannot take the rasters and the cadastre of its neighbour, and
    // the same holds outside Germany: the rasters of a map are those of one country, and its
    // extracts end at its border, so an area that reaches over the border would be half made
    // (ADR 0164). A map centred in Germany with a strip abroad still gets its warning.
    if (region.info().coverage != Coverage::Full || region.info().country != Country::De)
        && (ground_reaches_beyond_coverage_in(registry(), ground)
            || registry().adapters().any(|other| {
                other.info().country != region.info().country && ground_overlaps_in(other, ground)
            }))
    {
        return Err(ProjectError::AreaCrossesCountry);
    }
    Ok(())
}

/// [`check_area`] for a map area and its buffer: the box around it in zone 33 and the ground of
/// the map, which is its box in the zone the map is drawn in.
pub(crate) fn check_map_area(area: &MapArea, buffer_m: f64) -> Result<(), ProjectError> {
    let region_bbox = area.projected_bbox().buffered(buffer_m);
    let crs = map_crs(&region_bbox);
    let ground = map_ground(&area.projected_bbox_in(crs).buffered(buffer_m), crs)
        .unwrap_or_else(|| rectangle(&region_bbox));
    check_area(&region_bbox, &ground)
}

/// The steps a side of the map box is turned into zone 33 in: a straight line of one zone is
/// a slight curve in another.
const GROUND_STEPS: u32 = 8;

/// The ground a map covers, in EPSG:25833: its box in the map's CRS (`map_bbox`, `crs`) turned
/// into zone 33, where the boundaries are. Far from 15° east this is a turned and stretched
/// rectangle, and the box around it in zone 33 holds corners the map does not cover. `None`
/// when a point of it has no place in zone 33.
pub(crate) fn map_ground(map_bbox: &BoundingBox, crs: Crs) -> Option<geo_types::Polygon<f64>> {
    use freemapper_georef::crs::ProjectedPoint;
    let corners = [
        (map_bbox.min_e, map_bbox.min_n),
        (map_bbox.max_e, map_bbox.min_n),
        (map_bbox.max_e, map_bbox.max_n),
        (map_bbox.min_e, map_bbox.max_n),
    ];
    let mut ring = Vec::new();
    for (i, from) in corners.iter().enumerate() {
        let to = corners[(i + 1) % corners.len()];
        for step in 0..GROUND_STEPS {
            let t = f64::from(step) / f64::from(GROUND_STEPS);
            let point = Crs::Utm33.reproject(
                crs,
                ProjectedPoint {
                    easting: from.0 + (to.0 - from.0) * t,
                    northing: from.1 + (to.1 - from.1) * t,
                },
            )?;
            ring.push(geo_types::coord! { x: point.easting, y: point.northing });
        }
    }
    Some(geo_types::Polygon::new(ring.into(), Vec::new()))
}

/// Whether a map in a region with a cadastre has part of its area on the ground of a region of
/// another country: the rasters of its own region end at the border. `ground` is what the map
/// covers ([`map_ground`]); the box around it names its home.
fn beside_another_country(region_bbox: &BoundingBox, ground: &geo_types::Polygon<f64>) -> bool {
    !no_cadastre(region_bbox)
        && raster_region_in(registry(), region_bbox).is_some_and(|home| {
            registry().adapters().any(|adapter| {
                adapter.info().country != home.info().country && ground_overlaps_in(adapter, ground)
            })
        })
}

/// Refuses a map area plus buffer larger than the templates can cover. `bbox` is in the map's
/// CRS, where the templates are built; the error names its sides, which are those of the map.
pub(crate) fn check_size(bbox: &BoundingBox) -> Result<(), ProjectError> {
    check_size_within(
        bbox,
        max_area_side_m(),
        crate::derive::orthophoto::image_limit_mib(),
    )
}

/// [`check_size`] with the longest side in metres and the decoding cap in MiB (`0`: none) given.
fn check_size_within(bbox: &BoundingBox, side_m: f64, limit_mib: u64) -> Result<(), ProjectError> {
    if bbox.width() > side_m || bbox.height() > side_m {
        return Err(ProjectError::AreaTooLarge {
            width_m: bbox.width(),
            height_m: bbox.height(),
        });
    }
    // At 0.2 m per pixel, 3 bytes each: the least an orthophoto needs, so a run fails here and
    // not after the download (#525).
    let need_mib = (bbox.width() * bbox.height() / (0.2 * 0.2) * 3.0 / (1024.0 * 1024.0)) as u64;
    if limit_mib > 0 && need_mib > limit_mib {
        return Err(ProjectError::OrthophotoTooLarge {
            need_mib,
            limit_mib,
        });
    }
    Ok(())
}

/// Fetches the tiles covering the map area plus buffer into `cache` and records them in the
/// project file. Warns through `progress` when a tile was republished since the last fetch.
pub fn fetch_project(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<ProjectFile, ProjectError> {
    fetch_project_cancellable(dir, fetcher, cache, mode, progress, &|| false)
}

/// [`fetch_project`] without the OSM extract: what the services of the adapters deliver for
/// the map area. The check of an adapter asks this; an extract has 50 to 500 MB and is the
/// same for every adapter of its region.
pub fn fetch_project_sources(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
) -> Result<ProjectFile, ProjectError> {
    fetch_project_parts(dir, fetcher, cache, mode, progress, &|| false, false)
}

/// A project file with its folder, as the raster fetch of an adapter sees it.
struct ProjectDir<'a> {
    dir: &'a Path,
    project: &'a mut ProjectFile,
    /// The map area plus buffer in EPSG:25833.
    region_bbox: BoundingBox,
}

impl RasterProject for ProjectDir<'_> {
    fn records(&mut self) -> RasterRecords<'_> {
        RasterRecords {
            tiles: &mut self.project.tiles,
            ndsm_tiles: &mut self.project.ndsm_tiles,
            orthophoto: &mut self.project.orthophoto,
            terrain: &mut self.project.terrain,
            surface: &mut self.project.surface,
        }
    }

    fn save(&mut self) -> Result<(), AdapterError> {
        // A failed write comes as a fetch error (`fetch::write_inside`). Whatever the save
        // fails with reaches the caller as the same error: nothing is lost, nothing panics.
        self.project.save(self.dir).map_err(|error| match error {
            ProjectError::Fetch(e) => AdapterError::Fetch(e),
            ProjectError::Io(path, e) => AdapterError::Io(path, e),
            ProjectError::Toml(message) => AdapterError::ProjectFile(message),
            other => AdapterError::Engine(Box::new(other)),
        })
    }

    fn dir(&self) -> &Path {
        self.dir
    }

    fn region_bbox(&self) -> BoundingBox {
        self.region_bbox
    }

    fn crs(&self) -> Crs {
        self.project.crs()
    }

    fn open_sources_only(&self) -> bool {
        self.project.open_sources_only
    }
}

/// Each error of a raster fetch is the engine's error it stands for, so the caller words it as
/// before.
impl From<AdapterError> for ProjectError {
    fn from(error: AdapterError) -> Self {
        match error {
            AdapterError::Fetch(e) => ProjectError::Fetch(e),
            AdapterError::Io(path, e) => ProjectError::Io(path, e),
            AdapterError::ProjectFile(message) => ProjectError::Toml(message),
            AdapterError::OrthophotoNotFetched => ProjectError::OrthophotoNotFetched,
            AdapterError::TerrainNotFetched => ProjectError::TerrainNotFetched,
            AdapterError::CredentialsMissing {
                name,
                user_env,
                password_env,
                products,
            } => ProjectError::CredentialsMissing {
                name,
                user_env,
                password_env,
                products,
            },
            AdapterError::TilesToDownload(tiles) => ProjectError::TilesToDownload(tiles),
            // The engine's own error, as it was; an error of another kind keeps its words.
            AdapterError::Engine(e) => match e.downcast::<ProjectError>() {
                Ok(own) => *own,
                Err(other) => ProjectError::Toml(other.to_string()),
            },
        }
    }
}

/// Stops with [`ProjectError::Cancelled`] when `cancelled` says so.
fn stop_if(cancelled: &dyn Fn() -> bool) -> Result<(), ProjectError> {
    if cancelled() {
        Err(ProjectError::Cancelled)
    } else {
        Ok(())
    }
}

/// [`fetch_project`] that asks `cancelled` before every request and after every part, and then
/// stops with [`ProjectError::Cancelled`]. Files are written whole (partial file, then rename)
/// and the project file only records parts that finished, so the next fetch continues.
pub fn fetch_project_cancellable(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
    cancelled: &dyn Fn() -> bool,
) -> Result<ProjectFile, ProjectError> {
    let guarded = crate::fetch::CancelCheck {
        inner: fetcher,
        cancelled,
    };
    // A failure after the stop was asked for is the stop (a refused request surfaces as many
    // kinds of error).
    fetch_project_parts(dir, &guarded, cache, mode, progress, cancelled, true).map_err(|e| {
        if cancelled() {
            ProjectError::Cancelled
        } else {
            e
        }
    })
}

/// `osm`: whether the OSM extract is fetched and read as well.
fn fetch_project_parts(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    progress: &mut dyn FnMut(Note),
    cancelled: &dyn Fn() -> bool,
    osm: bool,
) -> Result<ProjectFile, ProjectError> {
    stop_if(cancelled)?;
    let mut project = ProjectFile::load_reporting(dir, progress)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    let region_bbox = project.region_bbox()?;
    check_map_area(&project.area()?, project.buffer_m)?;
    // The stored CRS may be stale (written by hand, or by a version that only knew zone 33).
    let crs = map_crs(&region_bbox);
    if crs != project.crs() {
        progress(note!(
            "warning-other-zone",
            zone = crs.utm_zone().to_string(),
            epsg = crs.epsg().to_string()
        ));
        project.crs = crs.epsg();
        project.drop_fetched(dir);
        project.save(dir)?;
    }
    let provider = raster_provider(&region_bbox);
    if project.provider.is_some() && project.provider != provider {
        progress(note!("warning-other-state"));
        project.drop_fetched(dir);
        project.provider = provider.clone();
        project.save(dir)?;
    }
    project.provider = provider;
    let bbox = project.bbox()?;
    check_size(&bbox)?;
    // Part of the area on the ground of a region with OSM only has no terrain model or cadastre
    // either: a map centred next to Poland says so, as one that reaches beyond every region does.
    let ground = map_ground(&bbox, crs).unwrap_or_else(|| rectangle(&region_bbox));
    if beside_another_country(&region_bbox, &ground)
        || ground_reaches_beyond_coverage_in(registry(), &ground)
    {
        progress(note!("warning-beyond-coverage"));
    }
    // A forest map is made of the terrain: refuse it before anything is downloaded (ADR 0227).
    if project.needs_terrain()
        && (osm_only(&region_bbox) || !raster_backend(&region_bbox)?.has_terrain())
    {
        return Err(project.terrain_required());
    }
    // Offline nothing is downloaded, so nothing needs room.
    let plan = match mode {
        FetchMode::Online => check_space(dir, cache, &project, &region_bbox, &bbox, progress)?,
        FetchMode::Offline => None,
    };
    let skips = |part: Part| plan.as_ref().is_some_and(|plan| !plan.fits(part));
    let skip_surface = skips(Part::Surface);
    fetch_rasters_into(
        dir,
        fetcher,
        cache,
        mode,
        skip_surface,
        &mut project,
        region_bbox,
        &bbox,
        progress,
    )?;
    if osm_only(&region_bbox) {
        progress(note!("warning-no-terrain"));
        progress(note!("warning-no-orthophoto"));
    }
    stop_if(cancelled)?;
    project.save(dir)?;
    let area = project.fetch_area()?;
    let (buildings, osm_buildings) = if leaves_out_buildings(&project, &area.region_bbox) {
        drop_restricted_buildings(dir, &mut project, progress)?;
        (None, false)
    } else {
        let previous = project.buildings.as_ref();
        fetch_buildings_or_fall_back(dir, fetcher, cache, &area, mode, previous, progress)?
    };
    stop_if(cancelled)?;
    if let Some(record) = buildings {
        project.buildings = Some(record);
        project.save(dir)?;
    }
    let land_use = fetch_land_use_into(
        dir,
        fetcher,
        cache,
        &area,
        mode,
        project.land_use.as_ref(),
        progress,
    );
    stop_if(cancelled)?;
    if let Some(record) = land_use {
        project.land_use = record;
        project.save(dir)?;
    }
    // The sets of extra layers (ADR 0149), each in reach of an area its region touches.
    for (_, set) in extras::drawn_sets(registry()) {
        let key = set.info().key;
        let previous = project.extra_sets.get(key).cloned().unwrap_or_default();
        let records = extras::fetch_key_into(
            registry(),
            key,
            dir,
            fetcher,
            &area.region_bbox,
            project.map_kind,
            mode,
            skips(Part::ExtraSets),
            &previous,
            progress,
        );
        stop_if(cancelled)?;
        project.extra_sets.set(key, records);
        project.save(dir)?;
    }
    let nas_layers = fetch_nas_layers_into(
        dir,
        fetcher,
        &area,
        project.map_kind,
        mode,
        skips(Part::StateLayers),
        &project.nas_layers,
        progress,
    );
    stop_if(cancelled)?;
    project.nas_layers = nas_layers;
    project.save(dir)?;
    let tree_layers = fetch_tree_layers_into(
        dir,
        fetcher,
        &area,
        mode,
        skips(Part::StateLayers) || !fetches_tree_registers(project.map_kind),
        &project.tree_layers,
        progress,
    );
    stop_if(cancelled)?;
    project.tree_layers = tree_layers;
    project.save(dir)?;
    fetch_k5_into(
        dir,
        fetcher,
        mode,
        skips(Part::K5),
        &mut project,
        &area.region_bbox,
        &area.bbox,
        progress,
    );
    stop_if(cancelled)?;
    project.save(dir)?;
    fetch_point_clouds_into(
        fetcher,
        cache,
        mode,
        skips(Part::PointCloud),
        &mut project,
        &area,
        progress,
    );
    stop_if(cancelled)?;
    project.save(dir)?;
    if !osm {
        return Ok(project);
    }
    fetch_photo_model_into(
        &project,
        fetcher,
        cache,
        mode,
        skips(Part::PhotoModel),
        progress,
    );
    stop_if(cancelled)?;
    let skip_update = skips(Part::OsmUpdate);
    let (osm, building_features) = fetch_osm_into(
        dir,
        fetcher,
        cache,
        mode,
        skip_update,
        &project,
        osm_buildings,
        progress,
    )?;
    stop_if(cancelled)?;
    project.osm = Some(osm);
    // The buildings of a region without a register are the ones of the extract just read.
    if let Some(features) = building_features {
        project.buildings = Some(store_osm_buildings(dir, &area, &features, progress)?);
    }
    project.save(dir)?;
    Ok(project)
}

/// Marks in `estimate` what the project folder `dir` already holds for `bbox` (the map area plus
/// buffer in the map's CRS): the stored orthophoto, terrain and surface models of a per-area
/// provider are replaced in place ([`DownloadEstimate::in_place`](crate::layers::DownloadEstimate)),
/// and the orthophoto counts as cached, as the fetch reuses it while the flight date stays.
pub(crate) fn mark_stored(
    estimate: &mut crate::layers::DownloadEstimate,
    dir: &Path,
    project: &ProjectFile,
    bbox: &BoundingBox,
) {
    drop_sets_taking_nothing(&mut estimate.items, project.map_kind);
    let wcs = |record: &Option<WcsRecord>, relpath: &str| {
        record.as_ref().is_some_and(|r| r.covers(bbox)) && dir.join(relpath).exists()
    };
    let orthophoto = project.orthophoto.as_ref().is_some_and(|r| r.covers(bbox))
        && dir.join(WMS_ORTHOPHOTO_RELPATH).exists();
    for (part, stored) in [
        (Part::Terrain, wcs(&project.terrain, TERRAIN_RELPATH)),
        (Part::Orthophoto, orthophoto),
        (Part::Surface, wcs(&project.surface, SURFACE_RELPATH)),
    ] {
        if stored && !estimate.in_place.contains(&part) {
            estimate.in_place.push(part);
        }
    }
    let k5 = project.k5.as_ref().is_some_and(|r| r.covers(bbox)) && dir.join(K5_RELPATH).exists();
    // Stored layers count only when every record covers the area and its file is there: an
    // area moved within the state is downloaded again.
    let nas_layers = !project.nas_layers.is_empty()
        && project
            .nas_layers
            .iter()
            .all(|(key, record)| record.covers(bbox) && extras::is_stored(dir, &extras::NAS, key));
    let tree_layers = !project.tree_layers.is_empty()
        && project.tree_layers.iter().all(|(key, record)| {
            record.covers(bbox) && extras::is_stored(dir, &extras::TREES, key)
        });
    // The sets of extra layers, by the item of the estimate each has. Their records hold the
    // region box (EPSG:25833).
    let region_bbox = project.region_bbox().ok();
    let sets: Vec<(&str, bool)> = extras::drawn_sets(registry())
        .into_iter()
        .map(|(_, set)| {
            let family = extras::of_set(set);
            let stored = project
                .extra_sets
                .get(set.info().key)
                .is_some_and(|records| {
                    !records.is_empty()
                        && records.iter().all(|(key, record)| {
                            region_bbox
                                .as_ref()
                                .is_some_and(|region| record.covers(region))
                                && extras::is_stored(dir, &family, key)
                        })
                });
            (set.info().estimate.what, stored)
        })
        .collect();
    if orthophoto || k5 || nas_layers || tree_layers || sets.iter().any(|s| s.1) {
        for item in &mut estimate.items {
            let stored = match (item.part, item.what.as_str()) {
                (Part::Orthophoto, _) => orthophoto,
                (Part::K5, _) => k5,
                (Part::ExtraSets, what) => sets
                    .iter()
                    .find(|(item, _)| *item == what)
                    .is_some_and(|(_, stored)| *stored),
                (
                    Part::StateLayers,
                    crate::layers::NAS_LAYERS_ITEM | crate::layers::DLM_LAYERS_ITEM,
                ) => nas_layers,
                (Part::StateLayers, crate::layers::TREE_LAYERS_ITEM) => tree_layers,
                _ => false,
            };
            if stored && item.store == crate::space::Store::Project {
                item.cached = true;
            }
        }
    }
    // Counted from zero: the sum of nothing is -0.0, and an estimate with nothing left to
    // download says 0 MB.
    estimate.total_megabytes = estimate
        .items
        .iter()
        .filter(|i| !i.cached)
        .fold(0.0, |total, i| total + i.megabytes);
}

/// Leaves out of `items` the sets of extra layers that take no layer for a map of `kind` (a
/// forest map in Hamburg): they download nothing.
fn drop_sets_taking_nothing(items: &mut Vec<crate::layers::EstimateItem>, kind: MapKind) {
    let idle: Vec<&str> = registry()
        .adapters()
        .flat_map(|adapter| adapter.extras().iter())
        .filter(|set| set.layers(kind.contract()).is_empty())
        .map(|set| set.info().estimate.what)
        .collect();
    items.retain(|item| item.part != Part::ExtraSets || !idle.contains(&item.what.as_str()));
}

/// Checks the downloads of an online fetch against the free disk space ([`crate::space::plan`]):
/// fails when a part the run needs does not fit, and warns for each part left out. `None` when
/// the free space cannot be read; the fetch then goes on unchecked.
fn check_space(
    dir: &Path,
    cache: &Cache,
    project: &ProjectFile,
    region_bbox: &BoundingBox,
    bbox: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) -> Result<Option<SpacePlan>, ProjectError> {
    let today = crate::clock::today();
    let alkis_cached = dir.join(BUILDINGS_RELPATH).exists() && dir.join(LAND_USE_RELPATH).exists();
    let mut estimate = crate::layers::estimate_area(
        region_bbox,
        bbox,
        cache,
        today,
        alkis_cached,
        project.wants_vegetation(),
    );
    if project.open_sources_only {
        crate::layers::leave_out_restricted(&mut estimate, region_bbox);
    }
    if project.wants_photo_model() {
        estimate.items.extend(photo_model::estimate_item(cache));
    }
    mark_stored(&mut estimate, dir, project, bbox);
    let plan = match crate::space::plan(&estimate, cache.root(), dir, cache.disk_space()) {
        Ok(plan) => plan,
        Err((path, e)) => {
            progress(note!(
                "warning-disk-space-unreadable",
                path = path.display().to_string(),
                error = Arg::error(e)
            ));
            return Ok(None);
        }
    };
    if let Some(missing) = plan.missing() {
        return Err(ProjectError::NotEnoughSpace(missing.clone()));
    }
    for skipped in plan.skipped() {
        progress(note!("warning-error", error = Arg::error(skipped.clone())));
    }
    Ok(Some(plan))
}

/// The point-cloud backend of `project`, a map of `region_bbox`, as [`raster_backend`] finds
/// the region: `None` where the state publishes no point clouds, where the content settings do
/// not ask for the vegetation, and where the tiles are in another CRS than the map.
fn point_cloud_backend(
    project: &ProjectFile,
    region_bbox: &BoundingBox,
) -> Option<&'static dyn PointCloudBackend> {
    point_cloud_source(project, region_bbox).map(|(_, backend)| backend)
}

/// The classes the provider of the project's point clouds says are no vegetation
/// ([`PointCloudInfo::left_out`]); none without point clouds.
///
/// [`PointCloudInfo::left_out`]: freemapper_adapter_api::pointcloud::PointCloudInfo::left_out
fn left_out_classes(project: &ProjectFile, region_bbox: &BoundingBox) -> &'static [u8] {
    point_cloud_backend(project, region_bbox)
        .map_or(&[], |backend| backend.info().left_out.as_slice())
}

/// [`point_cloud_backend`] with the adapter it belongs to, whose hosts its requests are held to.
fn point_cloud_source(
    project: &ProjectFile,
    region_bbox: &BoundingBox,
) -> Option<(&'static dyn RegionAdapter, &'static dyn PointCloudBackend)> {
    let region = raster_region_in(registry(), region_bbox)?;
    let backend = region
        .point_cloud_in(project.crs())
        .filter(|_| wants_point_clouds(project, region_bbox))?;
    Some((region, backend))
}

/// The point-cloud tiles under `area.bbox` (the map area plus buffer in the map's CRS) for the
/// vegetation candidates (ADR 0105), recorded in `project` when [`point_cloud_backend`] gives a
/// backend; otherwise nothing is requested and the records go. Optional like the K5 map: a full
/// disk (`skip`) or a failed fetch keeps the recorded tiles that are still cached, the latter
/// with a warning.
fn fetch_point_clouds_into(
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    skip: bool,
    project: &mut ProjectFile,
    area: &FetchArea,
    progress: &mut dyn FnMut(Note),
) {
    let Some((region, backend)) = point_cloud_source(project, &area.region_bbox) else {
        // A choice that has no effect here: say so once rather than leave the map maker waiting.
        // Without a choice of the user's own there is nothing to say.
        if project
            .content
            .as_ref()
            .is_some_and(ContentSettings::chose_vegetation)
        {
            progress(note!("progress-no-point-clouds"));
        }
        project.point_clouds.clear();
        return;
    };
    let still_cached = |records: &[PointCloudRecord]| -> Vec<PointCloudRecord> {
        records
            .iter()
            .filter(|record| backend.cached(cache, record).is_some())
            .cloned()
            .collect()
    };
    if skip {
        project.point_clouds = still_cached(&project.point_clouds);
        return;
    }
    // Like every request for a state, only to the hosts its manifest declares.
    let fetched = crate::adapters::asking(region, fetcher, |fetcher| {
        let mut env = AdapterEnv {
            fetcher,
            regions: registry(),
            cache,
            mode,
            today: crate::clock::today(),
            skip_surface: false,
            progress: &mut *progress,
        };
        backend.fetch(&mut env, &area.bbox)
    });
    match fetched {
        Ok(tiles) => project.point_clouds = tiles.into_iter().map(|t| t.record).collect(),
        Err(e) => {
            progress(note!(
                "warning-point-clouds-unavailable",
                reason = Arg::error(e)
            ));
            project.point_clouds = still_cached(&project.point_clouds);
        }
    }
}

/// The photo model into the cache, for a project that asks for it. Without it the map comes
/// without the layer of the photo, so a failure is a warning.
fn fetch_photo_model_into(
    project: &ProjectFile,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    skip: bool,
    progress: &mut dyn FnMut(Note),
) {
    if !project.wants_photo_model() || skip {
        return;
    }
    let offline = mode == FetchMode::Offline;
    if let Err(e) = photo_model::fetch_model(cache, fetcher, offline, progress) {
        progress(note!(
            "warning-photo-model-unavailable",
            reason = Arg::error(e)
        ));
    }
}

/// The cached files of the recorded point-cloud tiles with their tile names, while
/// [`point_cloud_backend`] gives a backend. A tile no longer cached is left out with a warning.
fn point_cloud_files(
    project: &ProjectFile,
    region_bbox: &BoundingBox,
    cache: &Cache,
    progress: &mut dyn FnMut(Note),
) -> Vec<(String, PathBuf)> {
    let Some(backend) = point_cloud_backend(project, region_bbox) else {
        return Vec::new();
    };
    if project.point_clouds.is_empty() {
        // Chosen after the last fetch (on the page, with `export --content-set`): the point
        // clouds still have to be loaded.
        progress(note!("warning-point-clouds-not-fetched"));
        return Vec::new();
    }
    project
        .point_clouds
        .iter()
        .filter_map(|record| {
            let Some(path) = backend.cached(cache, record) else {
                progress(note!("warning-point-cloud-no-cached", tile = &record.tile));
                return None;
            };
            Some((record.tile.clone(), path))
        })
        .collect()
}

/// Fetches the rasters of `bbox` (the map area plus buffer in the CRS of the map) from the
/// raster region of `region_bbox` and records them in `project`; nothing for a region with OSM
/// only. With `skip_surface` the surface model is left out.
#[allow(clippy::too_many_arguments)]
fn fetch_rasters_into(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    mode: FetchMode,
    skip_surface: bool,
    project: &mut ProjectFile,
    region_bbox: BoundingBox,
    bbox: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) -> Result<(), ProjectError> {
    if osm_only(&region_bbox) {
        return Ok(());
    }
    let adapter =
        raster_region_in(registry(), &region_bbox).ok_or(ProjectError::OutsideCoverage)?;
    // A region whose data need a login says so before anything is requested; offline the
    // cache is read and no login is needed.
    if mode != FetchMode::Offline
        && let Some(spec) = adapter.auth()
    {
        crate::fetch::ensure_credentials(std::iter::once(spec), &crate::fetch::process_env)?;
    }
    let mut env = AdapterEnv {
        fetcher,
        regions: registry(),
        cache,
        mode,
        today: crate::clock::today(),
        skip_surface,
        progress,
    };
    let mut project = ProjectDir {
        dir,
        project,
        region_bbox,
    };
    crate::adapters::fetch_rasters(adapter, &mut env, &mut project, bbox)
        .ok_or(ProjectError::OutsideCoverage)??;
    Ok(())
}

/// The raster backend of a map of `region_bbox`: that of the region its centre lies in.
fn raster_backend(region_bbox: &BoundingBox) -> Result<&'static dyn RasterBackend, ProjectError> {
    raster_region_in(registry(), region_bbox)
        .and_then(|adapter| adapter.rasters())
        .ok_or(ProjectError::OutsideCoverage)
}

/// The raster template recorded in `k5` as the file `K5_RELPATH` (PNG and world file) over
/// `bbox`, the map area plus buffer in the map's CRS: the template of the adapter that has it
/// ([`extras::fetch_template_key_into`]). Optional like the extra layers: a failed request or a
/// full disk (`skip`) leaves the template out with a warning, never fails the fetch. A stored
/// template that covers the area (same grid, see `check_template`) is kept. Outside the region
/// of the adapter (`region_bbox`), and for a map in another CRS than the template is served in,
/// nothing is requested and an earlier template is removed. Offline the stored template stays,
/// and so it does in a run whose registry has no adapter with the template.
#[allow(clippy::too_many_arguments)]
fn fetch_k5_into(
    dir: &Path,
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    skip: bool,
    project: &mut ProjectFile,
    region_bbox: &BoundingBox,
    bbox: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) {
    let map_crs = project.crs();
    extras::fetch_template_key_into(
        registry(),
        K5_TEMPLATE,
        dir,
        fetcher,
        mode,
        skip,
        map_crs,
        region_bbox,
        bbox,
        &mut project.k5,
        progress,
    );
}

/// Reads the candidate features of the map area plus buffer from every OSM extract the area needs
/// ([`extracts_for`]: one per state, one per North Rhine-Westphalia government district) into
/// [`OSM_CANDIDATES_RELPATH`]; a feature in two extracts is kept once. Offline from the cached
/// extracts, and so is every extract with a cached copy when `skip_update` (no disk space for a
/// newer one).
#[allow(clippy::too_many_arguments)]
fn fetch_osm_into(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    skip_update: bool,
    project: &ProjectFile,
    osm_buildings: bool,
    progress: &mut dyn FnMut(Note),
) -> Result<(OsmRecord, Option<Vec<OsmFeature>>), ProjectError> {
    let area = project.area()?.geo_box(project.buffer_m);
    // A region without a register of buildings keeps the ones of the extract (ADR 0206), and so
    // does one whose service of buildings did not answer ([`fetch_buildings_or_fall_back`]).
    let buildings = takes_osm_buildings(project, &project.fetch_area()?, osm_buildings);
    let mut extracts = Vec::new();
    for source in extracts_for(&project.region_bbox()?, progress) {
        let mode = if skip_update && cached_extract_date(cache, &source).is_some() {
            FetchMode::Offline
        } else {
            mode
        };
        match fetch_extract(fetcher, cache, &source, mode, progress) {
            Ok(extract) => extracts.push((source, extract)),
            // Offline without an extract, stored candidates that cover the area are still good.
            Err(FetchError::OsmExtractMissing)
                if dir.join(OSM_CANDIDATES_RELPATH).exists()
                    && project.osm.as_ref().is_some_and(|r| r.covers(&area)) =>
            {
                let record = project.osm.clone().expect("checked above");
                progress(note!(
                    "warning-osm-extract-missing-kept",
                    date = record.extract.to_string()
                ));
                return Ok((record, None));
            }
            Err(e) => return Err(e.into()),
        }
    }
    let rules = Rules::embedded().with_sport(project.sport);
    let mtbo = project.sport == Sport::Mtbo;
    // The nodes that change a fence or wall or a way: barriers that need a survey (MTBO) and gates
    // open to the public, which open the fence on every map (issue #685).
    let survey_or_gate = |tags: &[(String, String)]| {
        (mtbo && crate::build::mtbo::barrier_needs_survey(tags))
            || crate::build::gates::open_gate(tags)
    };
    let barrier_nodes: Option<TagFilter<'_>> = Some(&survey_or_gate);
    let residential = project.wants_photo_model();
    let mut parts = Vec::new();
    for (source, extract) in &extracts {
        progress(note!(
            "progress-osm-extract-read",
            region = source.label(),
            date = extract.data_date.to_string()
        ));
        let wanted = |tags: &[(String, String)]| {
            keeps_osm_element(&rules, tags, project.map_kind, buildings, residential)
        };
        let mut selected =
            read_extract_with_way_nodes(&extract.path, &area, &wanted, barrier_nodes)?;
        if mtbo {
            crate::build::mtbo::mark_barrier_ways(&mut selected.features, &selected.way_nodes);
        }
        parts.push(selected.features);
    }
    let features = merge_features(parts);
    let building_features = buildings.then(|| {
        features
            .iter()
            .filter(|f| is_osm_building(&f.tags))
            .cloned()
            .collect::<Vec<OsmFeature>>()
    });
    // A building no rule asks for is no candidate.
    let features: Vec<OsmFeature> = features
        .into_iter()
        // Gates open to the public stay for the openings of the fences (issue #685); they make no object.
        .filter(|f| {
            keeps_osm_element(&rules, &f.tags, project.map_kind, false, residential)
                || crate::build::gates::open_gate(&f.tags)
        })
        .collect();
    let path = dir.join(OSM_CANDIDATES_RELPATH);
    write_inside(dir, &path, features_to_geojson(&features).as_bytes())?;
    progress(note!("progress-osm-candidates", count = features.len()));
    let extract_date = extracts
        .iter()
        .map(|(_, e)| e.data_date)
        .min()
        .expect("every map area touches a region");
    let record = OsmRecord {
        extract: extract_date,
        area: stored_geo_box(&area),
        count: features.len(),
        residential,
    };
    Ok((record, building_features))
}

/// Whether `tags` are those of residential land.
fn is_osm_residential(tags: &[(String, String)]) -> bool {
    tags.iter()
        .any(|(k, v)| k == "landuse" && v == "residential")
}

/// Whether the read of an OSM extract keeps an element with `tags`: the candidates of the rules,
/// for a sprint map the forest (no rule draws it, ADR 0294), for a region whose buildings come
/// from OSM the buildings (ADR 0206) and, for the photo model, the residential land (#674; no
/// rule draws it either).
fn keeps_osm_element(
    rules: &Rules,
    tags: &[(String, String)],
    kind: MapKind,
    buildings: bool,
    residential: bool,
) -> bool {
    rules.wants(tags, kind)
        || (kind == MapKind::Sprint && is_osm_forest(tags))
        || (buildings && is_osm_building(tags))
        || (residential && is_osm_residential(tags))
}

/// The features of several extracts, each OSM object once, nodes first, each kind by id.
fn merge_features(parts: Vec<Vec<OsmFeature>>) -> Vec<OsmFeature> {
    let mut seen = std::collections::HashSet::new();
    let mut features: Vec<OsmFeature> = parts
        .into_iter()
        .flatten()
        .filter(|f| seen.insert(f.id.clone()))
        .collect();
    let key = |f: &OsmFeature| {
        let (kind, id) = f.id.split_once('/').unwrap_or(("", "0"));
        (kind != "node", id.parse::<i64>().unwrap_or(0))
    };
    features.sort_by_key(key);
    features
}

/// The surroundings of an ALKIS fetch: the services are asked through the adapters.
fn alkis_env<'a>(
    fetcher: &'a dyn Fetcher,
    cache: &'a CacheDir,
    mode: FetchMode,
    progress: &'a mut dyn FnMut(Note),
) -> AdapterEnv<'a> {
    AdapterEnv {
        fetcher,
        regions: registry(),
        cache,
        mode,
        today: crate::clock::today(),
        skip_surface: false,
        progress,
    }
}

/// Downloads the ALKIS buildings in `bbox` to [`BUILDINGS_RELPATH`] and returns the new record;
/// the stored file is only replaced by an answer that parses. Offline, the stored file must
/// exist and, if recorded, cover `bbox`; nothing new is recorded then.
fn fetch_buildings_into(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    area: &FetchArea,
    mode: FetchMode,
    previous: Option<&AlkisRecord>,
    progress: &mut dyn FnMut(Note),
) -> Result<Option<AlkisRecord>, ProjectError> {
    let bbox = &area.bbox;
    let cadastre = cadastre_name(&area.region_bbox);
    let path = dir.join(BUILDINGS_RELPATH);
    // A region without a cadastre: an empty collection stands for no buildings, online and
    // offline alike, and no ALKIS line is shown. So does a region whose buildings come from
    // OSM; the fetch of the extract stores them (ADR 0206).
    if (no_cadastre(&area.region_bbox) && !buildings_from_service_without_cadastre(area))
        || buildings_from_osm(area)
    {
        if !path.exists() {
            write_inside(dir, &path, br#"{"features":[],"type":"FeatureCollection"}"#)?;
        }
        return Ok(None);
    }
    if mode == FetchMode::Offline {
        if previous.is_none() && path.exists() {
            progress(note!("warning-alkis-coverage-unknown", cadastre = cadastre));
        }
        let covered = previous.is_none_or(|record| record.covers(bbox));
        return if path.exists() && covered {
            Ok(None)
        } else {
            Err(ProjectError::BuildingsNotFetched)
        };
    }
    progress(note!(
        "progress-alkis-buildings-download",
        cadastre = cadastre
    ));
    let fetched = fetch_buildings_in(&mut alkis_env(fetcher, cache, mode, &mut *progress), area)?;
    let text = fetched.text;
    let parsed = parse_buildings(&text).map_err(FetchError::from)?;
    write_inside(dir, &path, text.as_bytes())?;
    let count = parsed.buildings.len();
    progress(note!(
        "progress-alkis-buildings",
        cadastre = cadastre,
        count = count
    ));
    if count == 0 {
        progress(note!("warning-alkis-no-buildings", cadastre = cadastre));
    }
    if !parsed.skipped.is_empty() {
        let shown = parsed.skipped.iter().take(SKIPPED_SHOWN).cloned();
        let more = parsed.skipped.len() > SKIPPED_SHOWN;
        progress(note!(
            "progress-alkis-skipped",
            cadastre = cadastre,
            count = parsed.skipped.len(),
            list = format!(
                "{}{}",
                shown.collect::<Vec<_>>().join("; "),
                if more { "; …" } else { "" }
            )
        ));
    }
    let record = AlkisRecord {
        datasets: parsed
            .buildings
            .iter()
            .filter_map(|b| {
                registry()
                    .adapters()
                    .find_map(|adapter| adapter.alkis_dataset(&b.oid))
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        bbox: [
            bbox.min_e.floor(),
            bbox.min_n.floor(),
            bbox.max_e.ceil(),
            bbox.max_n.ceil(),
        ],
        fetched: crate::clock::today(),
        latest_update: parsed.buildings.iter().filter_map(|b| b.updated).max(),
        count,
        regions: fetched.regions,
    };
    // Compare only the same area: a grown area brings in other buildings, not changed ones.
    if let Some(old) = previous.filter(|old| old.bbox == record.bbox) {
        let mut changes = Vec::new();
        if old.latest_update != record.latest_update
            && let (Some(a), Some(b)) = (old.latest_update, record.latest_update)
        {
            changes.push(format!("{a} → {b}"));
        }
        if old.count != record.count {
            changes.push(format!("{} → {} buildings", old.count, record.count));
        }
        if !changes.is_empty() {
            progress(note!(
                "warning-alkis-buildings-changed",
                cadastre = cadastre,
                changes = changes.join(", ")
            ));
        }
    }
    Ok(Some(record))
}

/// Downloads the ALKIS land use in `bbox` to [`LAND_USE_RELPATH`] and returns the new record
/// (`None`: leave the record as it is; `Some(None)`: drop it). Land use only gives candidates:
/// when the download fails, a stored file that still covers `bbox` stays, one that does not is
/// removed; each case is reported. Offline, nothing is downloaded.
fn fetch_land_use_into(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    area: &FetchArea,
    mode: FetchMode,
    previous: Option<&AlkisRecord>,
    progress: &mut dyn FnMut(Note),
) -> Option<Option<AlkisRecord>> {
    let bbox = &area.bbox;
    let cadastre = cadastre_name(&area.region_bbox);
    let path = dir.join(LAND_USE_RELPATH);
    // A region without a cadastre has none to be missing.
    if no_cadastre(&area.region_bbox) {
        return None;
    }
    if mode == FetchMode::Offline {
        if previous.is_none() || !path.exists() {
            progress(note!(
                "progress-alkis-no-land-use-stored",
                cadastre = cadastre
            ));
        }
        return None;
    }
    progress(note!(
        "progress-alkis-land-use-download",
        cadastre = cadastre
    ));
    let fetched = fetch_land_use_in(&mut alkis_env(fetcher, cache, mode, &mut *progress), area);
    let downloaded = fetched.and_then(|fetched| {
        let land_use = parse_land_use(&fetched.text).map_err(FetchError::from)?;
        write_inside(dir, &dir.join(LAND_USE_RELPATH), fetched.text.as_bytes())?;
        Ok((land_use, fetched.regions))
    });
    match downloaded {
        Ok((land_use, regions)) => {
            // In Poland the count also holds the parts BDOT10k filled in where EGiB had none.
            let source = if cadastre == "EGiB" {
                "EGiB/BDOT10k"
            } else {
                cadastre
            };
            progress(note!(
                "progress-alkis-land-use-parts",
                cadastre = source,
                count = land_use.len()
            ));
            Some(Some(AlkisRecord {
                datasets: Vec::new(),
                bbox: [
                    bbox.min_e.floor(),
                    bbox.min_n.floor(),
                    bbox.max_e.ceil(),
                    bbox.max_n.ceil(),
                ],
                fetched: crate::clock::today(),
                latest_update: land_use.iter().filter_map(|l| l.updated).max(),
                count: land_use.len(),
                regions,
            }))
        }
        Err(e) => match previous.filter(|_| path.exists()) {
            Some(record) if record.covers(bbox) => {
                progress(note!(
                    "warning-alkis-land-use-kept",
                    cadastre = cadastre,
                    error = Arg::error(e)
                ));
                None
            }
            Some(_) => {
                progress(note!(
                    "warning-alkis-land-use-removed",
                    cadastre = cadastre,
                    error = Arg::error(e)
                ));
                freemapper_fs::remove_inside(dir, &path);
                Some(None)
            }
            None => {
                progress(note!(
                    "warning-alkis-land-use-none",
                    cadastre = cadastre,
                    error = Arg::error(e)
                ));
                None
            }
        },
    }
}

/// Downloads the NAS layers (full ALKIS) of `kind` for `area` to `NAS_LAYERS_DIR` and returns
/// the records that replace `previous`, as `extras::fetch_set_into` does for a set's
/// layers: a layer that fails is a warning and never fails the fetch (a stored file that still
/// covers the area stays), a layer without objects is stored as an empty collection, outside the
/// states with a NAS service nothing is requested and stored layers of an earlier area are
/// removed. Offline, or when the disk plan left the state layers out (`skip`), nothing is
/// downloaded and `previous` stays.
#[allow(clippy::too_many_arguments)]
fn fetch_nas_layers_into(
    dir: &Path,
    fetcher: &dyn Fetcher,
    area: &FetchArea,
    kind: MapKind,
    mode: FetchMode,
    skip: bool,
    previous: &BTreeMap<String, AlkisRecord>,
    progress: &mut dyn FnMut(Note),
) -> BTreeMap<String, AlkisRecord> {
    let services = alkis_nas::nas_services_for(&area.region_bbox);
    let in_nas_state = !services.is_empty();
    extras::fetch_into(
        nas_family(&services, previous),
        dir,
        in_nas_state,
        mode,
        skip,
        &area.bbox,
        previous,
        progress,
        |part| {
            alkis_nas::fetch_nas_layers(fetcher, area, kind, part)
                .into_iter()
                .map(|fetched| extras::Fetched {
                    key: fetched.layer.file.to_string(),
                    features: fetched.features.map(|fetched| extras::Features {
                        features: fetched.features,
                        skipped: fetched.skipped,
                        regions: fetched.regions,
                    }),
                })
                .collect()
        },
    )
}

/// The notes of the NAS layers: those of the landscape model when every service of the area serves
/// it, or, in an area without a service, when every layer stored before is one of it.
fn nas_family(
    services: &[&alkis_nas::NasService],
    previous: &BTreeMap<String, AlkisRecord>,
) -> &'static extras::Family<'static> {
    let landscape = if services.is_empty() {
        !previous.is_empty()
            && previous
                .keys()
                .all(|key| alkis_nas::NasModel::of_layer(key) == alkis_nas::NasModel::BasisDlm)
    } else {
        services
            .iter()
            .all(|service| service.model == alkis_nas::NasModel::BasisDlm)
    };
    if landscape {
        &extras::DLM
    } else {
        &extras::NAS
    }
}

/// One stored NAS layer (full ALKIS).
#[derive(Debug, Clone)]
pub struct StoredNasLayer {
    pub layer: &'static alkis_nas::NasLayer,
    /// The features in the map's CRS, as [`alkis_nas::parse_nas_gml`] reads them (`oid`,
    /// `nas_type`, the codes, `beginnt`, `gehoert_zu`).
    pub features: Vec<serde_json::Value>,
    /// The fetch date, the currency of features without `beginnt`.
    pub fetched: NaiveDate,
}

/// The stored NAS layers of the map kind that cover the map area plus buffer, in table order. A
/// layer that was not fetched, is missing or does not cover the area is left out (optional
/// sources: `fetch` reports this, the export goes on without them). Empty outside the states
/// with a NAS service.
pub fn stored_nas_layers(
    dir: &Path,
    project: &ProjectFile,
) -> Result<Vec<StoredNasLayer>, ProjectError> {
    let bbox = project.bbox()?;
    let mut layers = Vec::new();
    for layer in alkis_nas::nas_layers(project.map_kind) {
        if let Some(stored) =
            extras::stored(&extras::NAS, dir, &project.nas_layers, &bbox, layer.file)?
        {
            layers.push(StoredNasLayer {
                layer,
                features: stored.features,
                fetched: stored.fetched,
            });
        }
    }
    Ok(layers)
}

/// Whether a map of `kind` uses the city tree cadastres; a forest map draws none of their trees.
fn fetches_tree_registers(kind: MapKind) -> bool {
    !kind.uses_forest_terrain()
}

/// Downloads the city tree cadastres for `area` to `TREE_LAYERS_DIR` and returns the records
/// that replace `previous`, as [`fetch_nas_layers_into`] does for the NAS layers: a dataset that
/// fails is a warning and never fails the fetch (a stored file that still covers the area
/// stays), a dataset without trees is stored as an empty collection, outside the envelopes of
/// the table nothing is requested and stored datasets of an earlier area are removed. Offline,
/// or when the disk plan left the state layers out (`skip`), nothing is downloaded and
/// `previous` stays.
fn fetch_tree_layers_into(
    dir: &Path,
    fetcher: &dyn Fetcher,
    area: &FetchArea,
    mode: FetchMode,
    skip: bool,
    previous: &BTreeMap<String, AlkisRecord>,
    progress: &mut dyn FnMut(Note),
) -> BTreeMap<String, AlkisRecord> {
    let in_city = !trees::tree_datasets_for(&area.region_bbox).is_empty();
    extras::fetch_into(
        &extras::TREES,
        dir,
        in_city,
        mode,
        skip,
        &area.bbox,
        previous,
        progress,
        |part| {
            trees::fetch_tree_layers(fetcher, area, part)
                .into_iter()
                .map(|fetched| extras::Fetched {
                    key: fetched.dataset.id.to_string(),
                    features: fetched.features.map(|fetched| extras::Features {
                        features: fetched.features,
                        skipped: fetched.skipped,
                        regions: fetched.regions,
                    }),
                })
                .collect()
        },
    )
}

/// One stored tree dataset.
#[derive(Debug, Clone)]
pub struct StoredTreeLayer {
    pub dataset: &'static trees::TreeDataset,
    /// The trees as [`trees::parse_trees`] stores them: points in the map's CRS with the
    /// `tree_*` properties.
    pub features: Vec<serde_json::Value>,
    /// The fetch date, the currency of a tree without `tree_date`.
    pub fetched: NaiveDate,
}

/// The stored tree datasets that cover the map area plus buffer, in table order. A dataset that
/// was not fetched, is missing or does not cover the area is left out (optional sources: `fetch`
/// reports this, the export goes on without them).
pub fn stored_tree_layers(
    dir: &Path,
    project: &ProjectFile,
) -> Result<Vec<StoredTreeLayer>, ProjectError> {
    let bbox = project.bbox()?;
    let mut layers = Vec::new();
    for dataset in trees::all_tree_datasets() {
        if let Some(stored) = extras::stored(
            &extras::TREES,
            dir,
            &project.tree_layers,
            &bbox,
            &dataset.id,
        )? {
            layers.push(StoredTreeLayer {
                dataset,
                features: stored.features,
                fetched: stored.fetched,
            });
        }
    }
    Ok(layers)
}

/// The stored layers of the sets that bring their rules (ADR 0149) that a map of the project's
/// kind takes and that cover the map area plus buffer. A layer that was not fetched, is missing
/// or does not cover the area is left out, as for Berlin's layers.
pub(crate) fn stored_set_layers(
    dir: &Path,
    project: &ProjectFile,
) -> Result<Vec<crate::build::sets::SetLayers>, ProjectError> {
    let region_bbox = project.region_bbox()?;
    let mut sets = Vec::new();
    for (_, set) in extras::drawn_sets(registry()) {
        let (Some(records), Some(drawing)) =
            (project.extra_sets.get(set.info().key), set.drawing())
        else {
            continue;
        };
        let family = extras::of_set(set);
        let mut layers = Vec::new();
        for layer in set.layers(project.map_kind.contract()) {
            if let Some(stored) = extras::stored(&family, dir, records, &region_bbox, layer.key)? {
                layers.push(crate::build::assembly::Layer {
                    name: layer.key.to_string(),
                    features: stored.features,
                    fetched: stored.fetched,
                });
            }
        }
        if !layers.is_empty() {
            sets.push(crate::build::sets::SetLayers {
                key: set.info().key,
                drawing,
                crs: set.info().crs,
                layers,
            });
        }
    }
    Ok(sets)
}

/// Whether a layer that gives stairs is stored: the stair terrain is read only then.
fn stair_layers_stored(sets: &[crate::build::sets::SetLayers], nas: &[StoredNasLayer]) -> bool {
    sets.iter().any(|set| {
        set.stair_layers().next().is_some()
            || set
                .layers
                .iter()
                .any(|l| crate::build::stairs::holds_stairs(set.drawing, &l.name))
    }) || nas.iter().any(|l| l.layer.file == NAS_STAIR_LAYER)
}

/// A raster the project may store, such as the terrain mosaic or the rock raster: none when the
/// file is not there. A file that is there and cannot be read (a derive that broke off, a
/// missing world file) is none too, and `warnings` gets a line that names it: the map built
/// without it is another map, and a person must learn that.
fn read_optional_raster(
    dir: &Path,
    relpath: &str,
    warnings: &mut Vec<Note>,
) -> Option<Raster<f32>> {
    let path = dir.join(relpath);
    if !path.exists() {
        return None;
    }
    match read_float_raster(&path) {
        Ok(raster) => Some(raster),
        Err(e) => {
            let note = note!(
                "warning-stored-raster-unreadable",
                path = relpath,
                error = Arg::error(e)
            );
            // One build reads the terrain twice (the stairs, the cliffs): one line for it.
            let text = note.to_string();
            if !warnings.iter().any(|told| told.to_string() == text) {
                warnings.push(note);
            }
            None
        }
    }
}

/// The terrain model for the stair direction, in the map's CRS: the stored DGM1 of a per-area
/// provider, else the mosaic `derive` wrote ([`TERRAIN_MOSAIC_RELPATH`]); none before `derive`,
/// and none with a warning when the file cannot be read ([`read_optional_raster`]). Stairs
/// outside it get the long axis (`freemapper:direction=guessed`).
fn stored_stair_terrain(
    dir: &Path,
    project: &ProjectFile,
    warnings: &mut Vec<Note>,
) -> Result<Option<Raster<f32>>, ProjectError> {
    let bbox = project.bbox()?;
    let per_area = project.terrain.as_ref().is_some_and(|r| r.covers(&bbox))
        && dir.join(TERRAIN_RELPATH).exists();
    let relpath = if per_area {
        TERRAIN_RELPATH
    } else {
        TERRAIN_MOSAIC_RELPATH
    };
    Ok(read_optional_raster(dir, relpath, warnings))
}

/// The stored ALKIS land use; none when it was not fetched or does not cover the map area plus
/// buffer (an optional source: `fetch` reports this, the export goes on without it).
fn stored_land_use(dir: &Path, project: &ProjectFile) -> Result<Vec<LandUse>, ProjectError> {
    let path = dir.join(LAND_USE_RELPATH);
    let Some(record) = project.land_use.as_ref().filter(|_| path.exists()) else {
        return Ok(Vec::new());
    };
    if !record.covers(&project.bbox()?) {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| ProjectError::Io(path.clone(), e))?;
    parse_land_use(&text).map_err(|e| ProjectError::StoredCandidates {
        path: path.clone(),
        message: e.to_string(),
    })
}

/// Writes the orthophoto template `orthophoto` from `input`. `Ok(false)`: the region has none, so
/// nothing was written and the map has no orthophoto template (a warning says so). An input that
/// is an error fails the derive, as it did before a region could have none.
fn derive_orthophoto(
    input: Result<OrthophotoInput, AdapterError>,
    record: Option<&WmsRecord>,
    bbox: &BoundingBox,
    dir: &Path,
    orthophoto: &Path,
    progress: &mut dyn FnMut(Note),
) -> Result<bool, ProjectError> {
    let input = input?;
    if !matches!(input, OrthophotoInput::Absent) {
        progress(note!("progress-writing", path = ORTHOPHOTO_RELPATH));
    }
    match input {
        OrthophotoInput::Tiles(tiles) => build_orthophoto(&tiles, bbox, dir, orthophoto)?,
        OrthophotoInput::Image => {
            let wms = dir.join(WMS_ORTHOPHOTO_RELPATH);
            if !wms.exists() || !record.is_some_and(|r| r.covers(bbox)) {
                return Err(ProjectError::OrthophotoNotFetched);
            }
            build_orthophoto_from_image(&wms, bbox, dir, orthophoto)?;
        }
        OrthophotoInput::Absent => {
            // A template of an earlier map area would show another place.
            for stale in [orthophoto.to_path_buf(), orthophoto.with_extension("jgw")] {
                freemapper_fs::remove_inside(dir, &stale);
            }
            progress(note!("warning-no-orthophoto"));
            return Ok(false);
        }
    }
    Ok(true)
}

/// Writes [`PHOTO_COVER_RELPATH`]: what the photo model at `model` sees on the orthophoto
/// template. Without a template or a model, or with one that does not run, a warning says so
/// and no raster is written; the caller has removed that of an earlier run.
fn derive_photo_cover(
    dir: &Path,
    bbox: &BoundingBox,
    orthophoto: Option<&Path>,
    model: Option<&Path>,
    expected_model: &Path,
    progress: &mut dyn FnMut(Note),
    cancelled: &dyn Fn() -> bool,
) -> Result<(), ProjectError> {
    let Some(orthophoto) = orthophoto else {
        progress(note!("warning-photo-no-orthophoto"));
        return Ok(());
    };
    let Some(model) = model else {
        progress(note!(
            "warning-photo-no-model",
            path = expected_model.display().to_string()
        ));
        return Ok(());
    };
    stop_if(cancelled)?;
    progress(note!("progress-writing", path = PHOTO_COVER_RELPATH));
    let world_path = orthophoto.with_extension("jgw");
    let world = std::fs::read_to_string(&world_path)
        .map_err(|e| ProjectError::Io(world_path.clone(), e))?;
    let cover = PhotoModel::load(model).and_then(|model| {
        let image = crate::derive::orthophoto::open_large_image(orthophoto)
            .map_err(DeriveError::Image)?
            .into_rgb8();
        let grid = GridSpec::from_world_file(&world, image.width(), image.height())?;
        photo_cover(&model, &image, &grid, bbox, progress, cancelled)
    });
    match cover {
        Ok(cover) => freemapper_sources::float_tiff::write_float_raster(
            &cover,
            dir,
            &dir.join(PHOTO_COVER_RELPATH),
            PHOTO_COVER_RELPATH,
        )?,
        Err(DeriveError::Cancelled) => return Err(ProjectError::Cancelled),
        Err(e @ DeriveError::Model(_)) => progress(note!(
            "warning-photo-model-unavailable",
            reason = Arg::error(e)
        )),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

/// Warns when the fetch kept the residential land for the photo model and OSM has none in the
/// map area: private gardens then pass for open land.
fn warn_without_residential_land(
    dir: &Path,
    project: &ProjectFile,
    progress: &mut dyn FnMut(Note),
) -> Result<(), ProjectError> {
    let path = dir.join(OSM_CANDIDATES_RELPATH);
    if !project.osm.as_ref().is_some_and(|r| r.residential) || !path.exists() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&path).map_err(|e| ProjectError::Io(path.clone(), e))?;
    let features = crate::sources::osm::features_from_geojson(&text).map_err(|e| {
        ProjectError::StoredCandidates {
            path: path.clone(),
            message: e.to_string(),
        }
    })?;
    if export::residential_land(&features, project.crs()).is_empty() {
        progress(note!("warning-photo-no-residential-area"));
    }
    Ok(())
}

/// The derive of a map whose region has OSM only: no template, and no forest map.
fn derive_without_rasters(kind: MapKind) -> Result<Vec<PathBuf>, ProjectError> {
    if kind.uses_forest_terrain() {
        return Err(ProjectError::TerrainRequired);
    }
    Ok(Vec::new())
}

/// Whether the run says that it chose a wider contour interval than the map kind's: only where it
/// chose from the terrain, not for coarse terrain or an interval of the project.
fn says_contours_are_steep(
    coarse_terrain: bool,
    set: Option<f64>,
    interval: f64,
    kind_interval: f64,
) -> bool {
    !coarse_terrain && set.is_none() && interval > kind_interval
}

/// Whether terrain of this cell size is fine enough to look for landforms in it.
fn shows_landforms(cell_size_m: f64) -> bool {
    cell_size_m < 50.0
}

/// Knolls, depressions, height jumps and rock faces of `dtm`; none from coarse terrain.
fn landform_candidates(
    project: &ProjectFile,
    dtm: &Raster<f32>,
    scale: SymbolScale,
) -> Vec<crate::derive::landforms::Landform> {
    let mut landforms = Vec::new();
    if shows_landforms(dtm.grid.pixel_size) {
        let min_height_m = project.map_kind.landform_min_height_m();
        landforms = knolls_and_depressions(dtm, scale, min_height_m);
        landforms.extend(height_jumps(
            dtm,
            scale,
            min_height_m,
            steep_gradient(project.steep_slope_deg),
        ));
        landforms.extend(rock_faces(
            dtm,
            scale,
            project.face_slope_deg.unwrap_or(DEFAULT_FACE_SLOPE_DEG),
        ));
    }
    landforms
}

/// Writes orthophoto, hillshade and slope templates from the fetched tiles and returns the
/// image paths.
pub fn derive_project(
    dir: &Path,
    cache: &Cache,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<PathBuf>, ProjectError> {
    derive_project_cancellable(dir, cache, progress, &|| false)
}

/// [`derive_project`] that asks `cancelled` before each template it writes. Every template is
/// written whole (partial file, then rename), so a stop leaves the finished ones and no
/// partial file; the next derive writes them all again.
pub fn derive_project_cancellable(
    dir: &Path,
    cache: &Cache,
    progress: &mut dyn FnMut(Note),
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<PathBuf>, ProjectError> {
    stop_if(cancelled)?;
    let mut project = ProjectFile::load_reporting(dir, progress)?;
    check_folders(dir, &WRITTEN_FOLDERS)?;
    // Removed before anything can fail or stop: a later step must not take the classes of an
    // earlier run, of another map area or of a setting since switched off, for current ones.
    let photo_cover_path = dir.join(PHOTO_COVER_RELPATH);
    for file in [photo_cover_path.with_extension("tfw"), photo_cover_path] {
        freemapper_fs::remove_inside(dir, &file);
    }
    // A region with OSM only has no raster to derive: the export draws the OSM objects.
    if osm_only(&project.region_bbox()?) {
        if project.sport == Sport::Mtbo {
            return Err(project.terrain_required());
        }
        if project.wants_photo_model() {
            progress(note!("warning-photo-no-orthophoto"));
        }
        return derive_without_rasters(project.map_kind);
    }
    if project.tiles.is_empty() && project.terrain.is_none() && project.orthophoto.is_none() {
        return Err(ProjectError::NotFetched);
    }
    let bbox = project.bbox()?;
    let region_bbox = project.region_bbox()?;
    let has_terrain = raster_backend(&region_bbox)?.has_terrain();
    if !has_terrain && project.needs_terrain() {
        return Err(project.terrain_required());
    }
    let inputs = raster_backend(&region_bbox)?.derive_inputs(
        &DeriveEnv {
            regions: registry(),
            cache,
        },
        &StoredRasters {
            tiles: &project.tiles,
            ndsm_tiles: &project.ndsm_tiles,
            orthophoto: project.orthophoto.as_ref(),
            terrain: project.terrain.as_ref(),
            surface: project.surface.as_ref(),
        },
        &RasterArea { bbox, region_bbox },
    );
    if !inputs.outdated.is_empty() {
        return Err(ProjectError::TilesOutdated(inputs.outdated));
    }

    crate::fsutil::remove_stale_parts_inside(dir, &dir.join("templates"), STALE_TEMPLATE_PART_AGE);
    let orthophoto = dir.join(ORTHOPHOTO_RELPATH);
    stop_if(cancelled)?;
    let has_orthophoto = derive_orthophoto(
        inputs.orthophoto,
        project.orthophoto.as_ref(),
        &bbox,
        dir,
        &orthophoto,
        progress,
    )?;
    // Where the orthophoto shows rock, for the cliffs of a forest or sprint map (ADR 0126).
    let rock_seen_path = dir.join(ROCK_SEEN_RELPATH);
    if has_orthophoto
        && has_terrain
        && matches!(project.map_kind, MapKind::Forest | MapKind::Sprint)
    {
        progress(note!("progress-writing", path = ROCK_SEEN_RELPATH));
        let world = std::fs::read_to_string(orthophoto.with_extension("jgw"))
            .map_err(|e| ProjectError::Io(orthophoto.with_extension("jgw"), e))?;
        let image = crate::derive::orthophoto::open_large_image(&orthophoto)
            .map_err(DeriveError::Image)?
            .into_rgb8();
        let grid = GridSpec::from_world_file(&world, image.width(), image.height())
            .map_err(DeriveError::from)?;
        let seen = crate::derive::rock_seen::rock_seen(&image, &grid);
        freemapper_sources::float_tiff::write_float_raster(
            &seen,
            dir,
            &rock_seen_path,
            ROCK_SEEN_RELPATH,
        )?;
    } else {
        freemapper_fs::remove_inside(dir, &rock_seen_path);
    }

    if project.wants_photo_model() {
        warn_without_residential_land(dir, &project, progress)?;
    }
    // Without the residential land of the fetch the areas would paint private gardens.
    let residential = project.osm.as_ref().is_some_and(|r| r.residential);
    if project.wants_photo_model() && !residential {
        progress(note!("warning-photo-no-residential"));
    } else if project.wants_photo_model() {
        derive_photo_cover(
            dir,
            &bbox,
            has_orthophoto.then_some(orthophoto.as_path()),
            photo_model::verified_model(cache).as_deref(),
            &photo_model::model_path(cache),
            progress,
            cancelled,
        )?;
    }

    if !has_terrain {
        return derive_without_terrain(
            &mut project,
            dir,
            has_orthophoto.then_some(orthophoto),
            progress,
        );
    }
    let stored_model = |record: &Option<WcsRecord>, relpath: &str| {
        record.as_ref().is_some_and(|r| r.covers(&bbox)) && dir.join(relpath).exists()
    };
    stop_if(cancelled)?;
    // A tile provider's terrain mosaic is only in the cache.
    let tile_provider = matches!(inputs.dtm, Ok(HeightInput::Tiles(_)));
    let dtm = if let HeightInput::Tiles(tiles) = inputs.dtm? {
        mosaic_dtm(&tiles, &bbox)?
    } else {
        if !stored_model(&project.terrain, TERRAIN_RELPATH) {
            return Err(ProjectError::TerrainNotFetched);
        }
        // Stored for the area of the last fetch: cut to the current one, as the tile mosaic is.
        let stored = read_float_raster(&dir.join(TERRAIN_RELPATH))?;
        let mut dtm = Raster::filled(GridSpec::covering(&bbox, stored.grid.pixel_size), f32::NAN);
        dtm.paste_with(&stored.grid, |x, y| stored.get(x, y))
            .map_err(DeriveError::from)?;
        dtm
    };
    // The export reads the terrain for the stair direction, the ticks of banks and the height of
    // the cliffs (`build/cliffs.rs`); a tile provider's mosaic is only in the cache, so it is kept
    // with the project (ADR 0126).
    let mosaic = dir.join(TERRAIN_MOSAIC_RELPATH);
    let keep_mosaic = tile_provider;
    if keep_mosaic {
        progress(note!("progress-writing", path = TERRAIN_MOSAIC_RELPATH));
        freemapper_sources::float_tiff::write_float_raster(
            &dtm,
            dir,
            &mosaic,
            TERRAIN_MOSAIC_RELPATH,
        )?;
    } else {
        for file in [mosaic.clone(), mosaic.with_extension("tfw")] {
            freemapper_fs::remove_inside(dir, &file);
        }
    }
    let hillshade_path = dir.join(HILLSHADE_RELPATH);
    progress(note!("progress-writing", path = HILLSHADE_RELPATH));
    stop_if(cancelled)?;
    write_gray_png(&hillshade(&dtm), dir, &hillshade_path)?;
    let slope_path = dir.join(SLOPE_RELPATH);
    progress(note!("progress-writing", path = SLOPE_RELPATH));
    stop_if(cancelled)?;
    let black_deg = project.map_kind.slope_black_deg();
    write_gray_png(&slope_shade(&slope_deg(&dtm), black_deg), dir, &slope_path)?;

    progress(note!("progress-writing", path = CONTOURS_RELPATH));
    stop_if(cancelled)?;
    let smoothed = gaussian_smooth(&dtm, project.map_kind.contour_sigma_m());
    let kind_interval = project.map_kind.contour_interval_m();
    let scale = SymbolScale::new(project.map_kind, project.scale_denominator);
    let coarse_terrain = dtm.grid.pixel_size >= 50.0;
    let interval = match project.contour_interval_m {
        Some(interval) => interval,
        None if coarse_terrain => 10.0,
        None if project.map_kind.uses_forest_terrain() => {
            let map_area = project.area()?.projected_polygon_in(project.crs());
            contour_interval_for(
                project.map_kind,
                &terrain_inside(&smoothed, &map_area),
                scale,
            )
        }
        None => kind_interval,
    };
    if says_contours_are_steep(
        coarse_terrain,
        project.contour_interval_m,
        interval,
        kind_interval,
    ) {
        progress(note!(
            "progress-contours-steep",
            interval = &interval.to_string(),
            default = &kind_interval.to_string()
        ));
    }
    let lines = generalize(contour_lines(&smoothed, interval), scale);
    let contours_path = dir.join(CONTOURS_RELPATH);
    // The interval is stored where it is not the kind's, so the export draws index contours and
    // names it right; the files of the other projects stay as they were.
    let stored_interval = (interval != kind_interval).then_some(interval);
    write_inside(
        dir,
        &contours_path,
        contours_to_geojson(&lines, stored_interval).as_bytes(),
    )?;
    // The sidecar names it for the suite; a project at the kind's interval keeps its file as it was.
    let record = stored_interval.map(|interval_m| ContourRecord { interval_m });
    if project.contours != record {
        project.contours = record;
        project.save(dir)?;
    }
    progress(note!("progress-writing", path = LANDFORMS_RELPATH));
    stop_if(cancelled)?;
    let landforms = landform_candidates(&project, &dtm, scale);
    let landforms_path = dir.join(LANDFORMS_RELPATH);
    write_inside(
        dir,
        &landforms_path,
        landforms_to_geojson(&landforms).as_bytes(),
    )?;
    // The vegetation candidates (ADR 0105), where the fetch recorded point clouds.
    let vegetation_path = dir.join(VEGETATION_RELPATH);
    let point_clouds = point_cloud_files(&project, &region_bbox, cache, progress);
    let vegetation = if point_clouds.is_empty() {
        freemapper_fs::remove_inside(dir, &vegetation_path);
        None
    } else {
        progress(note!("progress-writing", path = VEGETATION_RELPATH));
        // The point clouds do not tell walls from bushes: the returns at buildings are left out.
        // Without stored buildings (or with a damaged file, which the export reports) there is
        // no mask.
        let footprints = export::read_stored_buildings(dir)
            .ok()
            .flatten()
            .map_or_else(Vec::new, |b| b.all_footprints());
        let mask = BuildingMask::new(&footprints, &bbox);
        let left_out = left_out_classes(&project, &region_bbox);
        let mut counts = CellCounts::new(GridSpec::covering(&bbox, VEGETATION_CELL_M));
        for (tile, path) in &point_clouds {
            stop_if(cancelled)?;
            // A damaged file costs only its tile, not the whole derive.
            if let Err(e) = counts.add_tile(path, &dtm, Some(&mask), left_out) {
                progress(note!(
                    "warning-point-cloud-unreadable",
                    tile = tile,
                    error = Arg::error(e),
                    path = path.display().to_string()
                ));
            }
        }
        let areas = vegetation_areas(
            &counts.classes(
                &project
                    .green_thresholds_pct
                    .map_or_else(Thresholds::default, Thresholds::from_percent),
            ),
            scale,
        );
        write_inside(
            dir,
            &vegetation_path,
            vegetation_to_geojson(&areas).as_bytes(),
        )?;
        Some(vegetation_path)
    };
    // Last of the terrain templates: contours, landforms and vegetation name no area of their own,
    // so after a derive that stopped before them the export must find a template of the old area
    // (`check_template`).
    let relief_path = dir.join(RELIEF_RELPATH);
    progress(note!("progress-writing", path = RELIEF_RELPATH));
    stop_if(cancelled)?;
    let relief = local_relief(&dtm, project.map_kind.relief_sigma_m());
    write_gray_png(&relief_shade(&relief, RELIEF_SPAN_M), dir, &relief_path)?;

    let mut written = vec![hillshade_path, slope_path, relief_path];
    if has_orthophoto {
        written.insert(0, orthophoto);
    }
    if project.buildings.as_ref().is_some_and(|b| b.count == 0) {
        // A region whose buildings come from a service of their own says so when the area lies
        // on its ground and none is stored.
        for warning in no_buildings_warnings(&region_bbox) {
            progress(Note::new(warning));
        }
    }
    let dsm_recorded = match &inputs.dsm {
        Some(Ok(HeightInput::Stored)) => stored_model(&project.surface, SURFACE_RELPATH),
        Some(Ok(HeightInput::PointClouds)) => !point_clouds.is_empty(),
        Some(_) => true,
        None => false,
    };
    if project.ndsm_tiles.is_empty() && !dsm_recorded {
        progress(note!("progress-no-ndsm-recorded"));
    }
    let ndsm_files: Vec<PathBuf> = inputs
        .ndsm
        .into_iter()
        .filter_map(|record| {
            let Some(path) = record.path else {
                progress(note!(
                    "warning-ndsm-tile-invalid",
                    tile = format!("{:?}", record.tile)
                ));
                return None;
            };
            if !path.exists() {
                progress(note!("warning-ndsm-not-cached", tile = &record.tile));
                return None;
            }
            // A damaged cached file costs only its part of the template, not the whole derive.
            if let Err(e) = las::Reader::from_path(&path) {
                progress(note!(
                    "warning-ndsm-unreadable",
                    tile = &record.tile,
                    error = Arg::error(e),
                    path = path.display().to_string()
                ));
                return None;
            }
            Some(path)
        })
        .collect();
    let ndsm_path = dir.join(NDSM_RELPATH);
    let tree_cover_path = dir.join(TREE_COVER_RELPATH);
    stop_if(cancelled)?;
    let from_points = matches!(inputs.dsm, Some(Ok(HeightInput::PointClouds)));
    let dsm = if dsm_recorded && !from_points {
        let model = match inputs.dsm {
            Some(Ok(HeightInput::Tiles(tiles))) => {
                mosaic_dtm(&tiles, &bbox).map_err(ProjectError::from)
            }
            Some(Err(e)) => Err(ProjectError::from(e)),
            // `PointClouds` is read below, without a surface model.
            Some(Ok(HeightInput::Stored | HeightInput::PointClouds)) | None => {
                read_float_raster(&dir.join(SURFACE_RELPATH)).map_err(ProjectError::from)
            }
        };
        match model {
            Ok(dsm) => Some(dsm),
            Err(e) => {
                progress(note!("warning-surface-unusable", error = Arg::error(e)));
                None
            }
        }
    } else {
        None
    };
    let heights = if from_points && dsm_recorded {
        let mut heights = Raster::filled(GridSpec::covering(&bbox, POINT_CELL_M), f32::NAN);
        let left_out = left_out_classes(&project, &region_bbox);
        for (tile, path) in &point_clouds {
            stop_if(cancelled)?;
            if let Err(e) = add_point_heights(path, &dtm, left_out, &mut heights) {
                progress(note!(
                    "warning-point-cloud-unreadable",
                    tile = tile,
                    error = Arg::error(e),
                    path = path.display().to_string()
                ));
            }
        }
        Some(fill_holes(&heights))
    } else {
        None
    };
    if ndsm_files.is_empty() && dsm.is_none() && heights.is_none() {
        // An older nDSM template or tree cover would no longer match the map area: remove it.
        for stale in [
            ndsm_path.clone(),
            ndsm_path.with_extension("pgw"),
            tree_cover_path.clone(),
            tree_cover_path.with_extension("tfw"),
        ] {
            freemapper_fs::remove_inside(dir, &stale);
        }
    } else {
        progress(note!("progress-writing", path = NDSM_RELPATH));
        stop_if(cancelled)?;
        // Written band by band: the 0.2 m cells of the whole map are never held (a town of
        // 4 km x 4 km has 400 million).
        let cover = write_ndsm(
            &NdsmSources {
                tiles: &ndsm_files,
                surface: dsm.as_ref().map(|dsm| (dsm, &dtm)),
                heights: heights.as_ref(),
            },
            &bbox,
            dir,
            &ndsm_path,
        )?;
        // The surface model can be as large as the nDSM: freed before the next step.
        drop((dsm, heights));
        written.push(ndsm_path);
        // Where trees hide the ground, for the open land of parks on the training map.
        progress(note!("progress-writing", path = TREE_COVER_RELPATH));
        stop_if(cancelled)?;
        freemapper_sources::float_tiff::write_float_raster(
            &cover,
            dir,
            &tree_cover_path,
            TREE_COVER_RELPATH,
        )?;
    }
    written.push(contours_path);
    written.push(landforms_path);
    written.extend(vegetation);
    Ok(written)
}

/// What `derive` does for a region without a terrain model (ADR 0227): nothing that needs
/// heights is written, what an earlier derive wrote of it goes, and one warning says so. The
/// orthophoto is written already; the export draws the objects and lists the templates there are.
fn derive_without_terrain(
    project: &mut ProjectFile,
    dir: &Path,
    orthophoto: Option<PathBuf>,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<PathBuf>, ProjectError> {
    progress(note!("warning-no-terrain"));
    let png = |relpath: &str| dir.join(relpath);
    let mut stale = vec![
        png(HILLSHADE_RELPATH),
        png(SLOPE_RELPATH),
        png(RELIEF_RELPATH),
        png(CONTOURS_RELPATH),
        png(LANDFORMS_RELPATH),
        png(VEGETATION_RELPATH),
        png(NDSM_RELPATH),
        png(TREE_COVER_RELPATH),
        png(TERRAIN_MOSAIC_RELPATH),
    ];
    for path in [NDSM_RELPATH, TREE_COVER_RELPATH, TERRAIN_MOSAIC_RELPATH] {
        stale.push(png(path).with_extension(if path == NDSM_RELPATH { "pgw" } else { "tfw" }));
    }
    for path in &stale {
        freemapper_fs::remove_inside(dir, path);
    }
    if project.contours.take().is_some() {
        project.save(dir)?;
    }
    Ok(orthophoto.into_iter().collect())
}

/// Path of the project's map file: `<dir>/<dir name>.omap`.
pub fn map_path(dir: &Path) -> PathBuf {
    let name = folder_name(dir).unwrap_or_else(|| "map".to_string());
    dir.join(format!("{name}.omap"))
}

/// Name of the folder `dir`, also for paths like `.` that have no file name of their own.
fn folder_name(dir: &Path) -> Option<String> {
    let name = match dir.file_name() {
        Some(name) => name.to_owned(),
        // `.` or `x/..`: resolve the path, but only then, so a symlinked folder keeps its name.
        None => std::fs::canonicalize(dir).ok()?.file_name()?.to_owned(),
    };
    name.to_str().map(str::to_string)
}

/// Title for the peripheral information when neither title nor folder name gives one.
const DEFAULT_TITLE: &str = "Karte";

/// `title` trimmed and without control characters; `None` when nothing is left.
fn clean_title(title: &str) -> Option<String> {
    let cleaned: String = title.chars().filter(|c| !c.is_control()).collect();
    let cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    (!cleaned.is_empty()).then_some(cleaned)
}

/// What [`run_project`] did with the map file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapOutcome {
    Written(PathBuf),
    /// The map existed and `force` was not set, so it was left alone; the templates it
    /// references by path (images and candidates) were refreshed.
    Kept {
        map: PathBuf,
        /// The map names `templates/candidates.omap` of an older freemapper, which was refreshed
        /// with every candidate; the candidate layers were written beside it (ADR 0156).
        old_candidates: bool,
        references_images: bool,
        /// Buildings are stored for the project, but the kept map has none.
        missing_buildings: bool,
        /// ALKIS canopies (522 map objects) are stored for the project, but the kept map has
        /// none (it was written before them).
        missing_canopies: bool,
        /// The run wrote the paper frame template ([`PAPER_FRAME_RELPATH`]), and the kept map
        /// does not name it: the user opens it in OOM.
        paper_frames: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub templates: Vec<PathBuf>,
    pub map: MapOutcome,
    /// The preview written with the map (`<name>-preview.webp`); none when the map was kept, or
    /// when the preview failed (the run then warns, `warning-map-preview-failed`).
    pub preview: Option<PathBuf>,
    /// What the light level took off the base map (ADR 0157). Over a kept map the candidate
    /// layers hold these objects while the map still has them.
    pub light: LightReport,
}

/// The step [`run_project_steps`] is about to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStage {
    Fetch,
    Derive,
    Map,
}

/// Fetch, derive and export. An existing map is kept unless `force` is set, because it may
/// contain the mapper's work.
pub fn run_project(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    force: bool,
    progress: &mut dyn FnMut(Note),
) -> Result<RunOutcome, ProjectError> {
    run_project_steps(dir, fetcher, cache, mode, force, progress, &mut |_| {})
}

/// [`run_project`] that also says which step starts next, for a progress display.
pub fn run_project_steps(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    force: bool,
    progress: &mut dyn FnMut(Note),
    stage: &mut dyn FnMut(RunStage),
) -> Result<RunOutcome, ProjectError> {
    run_project_steps_cancellable(dir, fetcher, cache, mode, force, progress, stage, &|| false)
}

/// [`run_project`] that stops with [`ProjectError::Cancelled`] when `cancelled` says so: before
/// each step, at each part of the fetch and derive, and before each request. Whatever was
/// written before is whole, so the next run continues from there.
pub fn run_project_cancellable(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    force: bool,
    progress: &mut dyn FnMut(Note),
    cancelled: &dyn Fn() -> bool,
) -> Result<RunOutcome, ProjectError> {
    run_project_steps_cancellable(
        dir,
        fetcher,
        cache,
        mode,
        force,
        progress,
        &mut |_| {},
        cancelled,
    )
}

/// [`run_project_steps`] with the stop of [`run_project_cancellable`].
#[allow(clippy::too_many_arguments)]
pub fn run_project_steps_cancellable(
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    mode: FetchMode,
    force: bool,
    progress: &mut dyn FnMut(Note),
    stage: &mut dyn FnMut(RunStage),
    cancelled: &dyn Fn() -> bool,
) -> Result<RunOutcome, ProjectError> {
    stop_if(cancelled)?;
    stage(RunStage::Fetch);
    fetch_project_cancellable(dir, fetcher, cache, mode, progress, cancelled)?;
    stop_if(cancelled)?;
    stage(RunStage::Derive);
    let templates = derive_project_cancellable(dir, cache, progress, cancelled)?;
    stop_if(cancelled)?;
    stage(RunStage::Map);
    let existing = map_path(dir);
    let mut preview = None;
    let documents = starter_documents(dir)?;
    let light = documents.light().clone();
    // Once per run, from the documents the map step writes.
    for note in documents.data_notes() {
        progress(note.clone());
    }
    if let Some(note) = documents.paper_frame_note() {
        progress(note);
    }
    let map = if existing.exists() && !force {
        let text = std::fs::read_to_string(&existing)
            .map_err(|e| ProjectError::Io(existing.clone(), e))?;
        let old_candidates = text.contains(OLD_CANDIDATES_RELPATH);
        write_starter_project(dir, &documents, MapWrite::Keep { old_candidates })?;
        if kept_map_is_outdated(dir, &documents)? {
            progress(note!("warning-map-kept-outdated"));
        }
        if let Some(note) = kept_map_photo_note(&documents, &text) {
            progress(note);
        }
        MapOutcome::Kept {
            old_candidates,
            references_images: text.contains(ORTHOPHOTO_RELPATH),
            missing_buildings: map_lacks_buildings(dir, &text)?,
            missing_canopies: map_lacks_canopies(dir, &text)?,
            paper_frames: kept_map_lacks_paper_frames(&documents, &text),
            map: existing,
        }
    } else {
        // The preview goes with the map, from the same documents; never next to a kept map.
        let map = export_starter_project_from(dir, &documents, force)?;
        preview = export_map_preview_or_warn(dir, &documents, progress);
        MapOutcome::Written(map)
    };
    Ok(RunOutcome {
        templates,
        map,
        preview,
        light,
    })
}

/// Checks that a template image and its world file form the grid `derive` would write for
/// `bbox` now; a pair from different runs (crash between the two files, changed map area) fails.
fn check_template(image: &Path, bbox: &BoundingBox) -> Result<(), ProjectError> {
    let outdated = || ProjectError::TemplateOutdated(image.to_path_buf());
    let world_extension = match image.extension().and_then(|e| e.to_str()) {
        Some("jpg") => "jgw",
        _ => "pgw",
    };
    let world =
        std::fs::read_to_string(image.with_extension(world_extension)).map_err(|_| outdated())?;
    let (width, height) = image::image_dimensions(image).map_err(|_| outdated())?;
    let grid = GridSpec::from_world_file(&world, width, height).map_err(|_| outdated())?;
    let expected = GridSpec::covering(bbox, grid.pixel_size);
    let tolerance = grid.pixel_size / 100.0;
    let matches = (grid.width, grid.height) == (expected.width, expected.height)
        && (grid.west - expected.west).abs() < tolerance
        && (grid.north - expected.north).abs() < tolerance;
    if matches { Ok(()) } else { Err(outdated()) }
}

pub(crate) const OSM_ATTRIBUTION: &str = "© OpenStreetMap contributors, ODbL";
/// [`OSM_ATTRIBUTION`] for the German peripheral information.
const OSM_ATTRIBUTION_DE: &str = "© OpenStreetMap-Mitwirkende, ODbL";
/// The credit lines of the map margin in `language`: OpenStreetMap first, freemapper last.
fn margin_credits(language: MapLanguage) -> (&'static str, &'static str) {
    match language {
        MapLanguage::De => (OSM_ATTRIBUTION_DE, FREEMAPPER_CREDIT_DE),
        MapLanguage::En => (OSM_ATTRIBUTION, FREEMAPPER_CREDIT),
    }
}
/// [`FREEMAPPER_CREDIT`] for the German peripheral information.
const FREEMAPPER_CREDIT_DE: &str =
    concat!("Erstellt mit freemapper – ", env!("CARGO_PKG_REPOSITORY"));
/// Names the tool and where to get it, in every generated project.
const FREEMAPPER_CREDIT: &str = concat!("Created with freemapper – ", env!("CARGO_PKG_REPOSITORY"));

/// The registers whose points are among `objects`: the files of the Berlin registers
/// ([`BERLIN_REGISTERS`]) and the ids of the city tree cadastres (`trees::all_tree_datasets`). A
/// group area of the point generalization draws the sources of the trees it merged
/// (`freemapper:source_id` = `<source>/<source_id>; …`).
fn drawn_registers(objects: &[MapObject]) -> Vec<&'static str> {
    let tag = |o: &'_ MapObject, key: &str| {
        o.tags
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    let drawn = |source: String| {
        let prefix = format!("{source}/");
        objects
            .iter()
            .any(|o| match tag(o, "freemapper:source").as_deref() {
                Some(GENERALIZATION_SOURCE) => tag(o, "freemapper:source_id")
                    .is_some_and(|ids| ids.split("; ").any(|id| id.starts_with(&prefix))),
                Some(own) => own == source,
                None => false,
            })
    };
    let berlin = crate::build::sets::credited_layers()
        .filter(|(prefix, file)| drawn(format!("{prefix}/{file}")))
        .map(|(_, file)| file);
    let cities = trees::all_tree_datasets()
        .map(|d| d.id.as_ref())
        .filter(|id| drawn(format!("trees/{id}")));
    berlin.chain(cities).collect()
}

/// Attribution of every source the project uses, for the project notes: OpenStreetMap, then the
/// credit lines of the adapters with the licence texts they refer to. `registers` are the Berlin
/// registers and city tree cadastres that drew objects ([`drawn_registers`]).
fn attribution_lines(project: &ProjectFile, registers: &[&str]) -> Vec<String> {
    let mut lines = vec![OSM_ATTRIBUTION.to_string()];
    lines.extend(lines_with_licences(&credit_lines(project, registers)));
    lines
}

/// The credit lines of the data sources for the map sheet: those of [`attribution_lines`]
/// without OpenStreetMap and without the licence texts.
fn sheet_credit_lines(project: &ProjectFile, registers: &[&str]) -> Vec<String> {
    credit_lines(project, registers)
        .into_iter()
        .map(|credit| credit.text)
        .collect()
}

/// The credit lines of every adapter for what the project holds of it, in the order of the
/// registry.
fn credit_lines(project: &ProjectFile, registers: &[&str]) -> Vec<CreditLine> {
    let used = used_sources(project, registers);
    registry()
        .adapters()
        .flat_map(|adapter| adapter.attribution(&used))
        .collect()
}

/// What the project holds, as far as the credit lines depend on it.
fn used_sources<'a>(project: &'a ProjectFile, registers: &'a [&'a str]) -> UsedSources<'a> {
    let region_bbox = project.region_bbox().ok();
    UsedSources {
        crs: Some(project.crs()),
        raster_provider: region_bbox
            .as_ref()
            .and_then(|bbox| raster_region_in(registry(), bbox))
            .map(|adapter| adapter.info().provider.clone()),
        overlapped: region_bbox.as_ref().map_or_else(Vec::new, |bbox| {
            registry()
                .adapters()
                .filter(|adapter| overlaps_in(*adapter, bbox))
                .map(|adapter| adapter.info().id.clone())
                .collect()
        }),
        tiles: &project.tiles,
        orthophoto: project.orthophoto.as_ref(),
        terrain: project.terrain.as_ref(),
        surface: project.surface.as_ref(),
        alkis: alkis_records(project)
            .map(|record| AlkisUse {
                regions: record.regions.clone(),
                fetched: record.fetched,
            })
            .collect(),
        alkis_datasets: alkis_records(project)
            .flat_map(|record| {
                record
                    .datasets
                    .iter()
                    .map(|id| (id.as_str(), record.fetched))
            })
            .collect(),
        // The layers of every set: an adapter's credit asks for the names of its own.
        extra_layers: project
            .extra_sets
            .values()
            .flat_map(|records| records.iter())
            .map(|(file, record)| (file.as_str(), record.count))
            .collect(),
        extra_templates: project.k5.iter().map(|_| K5_TEMPLATE).collect(),
        drawn_registers: registers,
    }
}

/// The stored ALKIS records (buildings, land use).
fn alkis_records(project: &ProjectFile) -> impl Iterator<Item = &AlkisRecord> {
    [&project.buildings, &project.land_use]
        .into_iter()
        .flatten()
}

/// Folders that receive files under fixed names from code that is not given the project
/// folder (the downloads and the derived templates). `data/berlin` is checked per layer.
const WRITTEN_FOLDERS: [&str; 2] = ["data", "templates"];

/// Refuses a project whose `folders` lead out of the project folder `dir` through a link: the
/// files written there would land elsewhere.
fn check_folders(dir: &Path, folders: &[&str]) -> Result<(), ProjectError> {
    for folder in folders {
        crate::fsutil::check_folder_inside(dir, &dir.join(folder))
            .map_err(|(path, e)| ProjectError::Io(path, e))?;
    }
    Ok(())
}

/// The credit lines of a project as the attribution functions give them, for the golden net of
/// the adapter migration (`tests/adapters_golden.rs`). Test and `golden` feature only.
#[cfg(any(test, feature = "golden"))]
pub mod golden {
    use super::*;

    /// What the project of [`credits`] holds.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Held {
        /// The orthophoto, terrain and surface records, and one recorded tile for the tile
        /// providers.
        Rasters,
        /// The ALKIS buildings.
        Alkis,
        Both,
    }

    /// The credit lines of a project: those of `ATTRIBUTION.txt` and those of the map sheet.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Credits {
        pub notes: Vec<String>,
        pub sheet: Vec<String>,
    }

    /// The lines of `ATTRIBUTION.txt` that a project of `region` gets when everything it holds
    /// was fetched in `year`. `rasters` adds the orthophoto, terrain and surface records (and
    /// one recorded tile for the tile providers) to the ALKIS records. `lon` and `lat` place the
    /// map area (a 150 m square) inside the region.
    pub fn credit_lines(
        region: &AdapterId,
        lon: f64,
        lat: f64,
        year: i32,
        rasters: bool,
    ) -> Vec<String> {
        let held = if rasters { Held::Both } else { Held::Alkis };
        credits(region, lon, lat, year, held, &[]).notes
    }

    /// The credit lines that a project of `region` gets when everything it holds (`held`) was
    /// fetched in `year`. `lon` and `lat` place the map area (a 150 m square) inside the region.
    /// The ALKIS services of the states in `neighbours` delivered objects too (land use record).
    pub fn credits(
        region: &AdapterId,
        lon: f64,
        lat: f64,
        year: i32,
        held: Held,
        neighbours: &[AdapterId],
    ) -> Credits {
        let (dlon, dlat) = (0.001_1, 0.000_7);
        let ring = [
            [lon - dlon, lat - dlat],
            [lon + dlon, lat - dlat],
            [lon + dlon, lat + dlat],
            [lon - dlon, lat + dlat],
            [lon - dlon, lat - dlat],
        ];
        let date = NaiveDate::from_ymd_opt(year, 6, 15).expect("valid date");
        let mut project = ProjectFile {
            sport: Sport::Foot,
            map_kind: crate::project::MapKind::Sprint,
            scale_denominator: 4000,
            declination_date: date,
            buffer_m: 50.0,
            map_area_source_id: None,
            map_area: serde_json::json!({"type": "Polygon", "coordinates": [ring]}),
            crs: Crs::Utm33.epsg(),
            provider: None,
            title: None,
            contour_interval_m: None,
            map_language: None,
            photo_vegetation: PhotoVegetation::Off,
            steep_slope_deg: None,
            face_slope_deg: None,
            green_thresholds_pct: None,
            open_sources_only: false,
            paper_frames: Vec::new(),
            contours: None,
            tiles: Vec::new(),
            buildings: None,
            land_use: None,
            extra_sets: ExtraSets::default(),
            nas_layers: BTreeMap::new(),
            tree_layers: BTreeMap::new(),
            osm: None,
            orthophoto: None,
            k5: None,
            terrain: None,
            surface: None,
            ndsm_tiles: Vec::new(),
            point_clouds: Vec::new(),
            content: None,
        };
        let bbox = [0.0, 0.0, 1.0, 1.0];
        let alkis = |regions: Vec<AdapterId>| AlkisRecord {
            datasets: Vec::new(),
            bbox,
            fetched: date,
            latest_update: None,
            count: 1,
            regions,
        };
        if held != Held::Rasters {
            project.buildings = Some(alkis(vec![region.clone()]));
        }
        if !neighbours.is_empty() {
            project.land_use = Some(alkis(neighbours.to_vec()));
        }
        if held != Held::Alkis {
            project.orthophoto = Some(WmsRecord {
                flight: None,
                flight_label: None,
                fetched: date,
                bbox,
            });
            let wcs = WcsRecord {
                source: None,
                fetched: date,
                bbox,
                date: None,
            };
            project.terrain = Some(wcs.clone());
            project.surface = Some(wcs);
            let provider = registry()
                .get(region.as_str())
                .map(|adapter| adapter.info().provider.clone());
            let product = match provider.as_ref().map(AdapterId::as_str) {
                Some("geosn") => Some(Product::SaxonyDtm),
                Some("lgb") => Some(Product::Dtm),
                _ => None,
            };
            if let Some(product) = product {
                project.tiles.push(TileRecord {
                    product,
                    tile: "t".to_string(),
                    url: "https://example.invalid/t".to_string(),
                    currency: date,
                    published: date,
                });
            }
        }
        Credits {
            notes: attribution_lines(&project, &[]),
            sheet: sheet_credit_lines(&project, &[]),
        }
    }
}

#[cfg(test)]
mod host_tests;

#[cfg(test)]
mod tests {
    fn square(w: f64, h: f64) -> BoundingBox {
        BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: w,
            max_n: h,
        }
    }

    #[test]
    fn only_residential_land_is_residential() {
        let tags = |k: &str, v: &str| vec![(k.to_string(), v.to_string())];
        assert!(is_osm_residential(&tags("landuse", "residential")));
        assert!(!is_osm_residential(&tags("landuse", "forest")));
        assert!(!is_osm_residential(&tags("highway", "residential")));
    }

    #[test]
    fn the_side_limit_holds_at_the_edge_for_both_sides() {
        assert!(check_size_within(&square(4000.0, 100.0), 4000.0, 0).is_ok());
        assert!(check_size_within(&square(100.0, 4000.0), 4000.0, 0).is_ok());
        for (w, h) in [(4000.5, 100.0), (100.0, 4000.5)] {
            let err = check_size_within(&square(w, h), 4000.0, 0).unwrap_err();
            assert!(matches!(err, ProjectError::AreaTooLarge { .. }), "{err:?}");
        }
    }

    #[test]
    fn the_orthophoto_cap_holds_at_the_edge_and_zero_means_none() {
        // 1 km × 1 km at 0.2 m is 25 million pixels, 71 MiB.
        let area = square(1000.0, 1000.0);
        assert!(check_size_within(&area, 10_000.0, 71).is_ok());
        assert!(check_size_within(&area, 10_000.0, 0).is_ok());
        let err = check_size_within(&area, 10_000.0, 70).unwrap_err();
        assert!(
            matches!(
                err,
                ProjectError::OrthophotoTooLarge {
                    need_mib: 71,
                    limit_mib: 70
                }
            ),
            "{err:?}"
        );
    }

    const BEYOND_COVERAGE_WARNING: &str = "warning: part of the map area lies outside the supported states. It lies abroad or at sea. The states have no data there, so the orthophoto can be white and ALKIS gives no buildings or land use";

    use super::*;
    use freemapper_adapters_de::berlin;

    fn tags(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn osm_buildings_are_stored_with_a_record_of_the_area_and_the_count() {
        use crate::crs::LatLon;
        use crate::sources::osm::OsmGeometry;
        let dir = tempfile::tempdir().unwrap();
        let region = BoundingBox {
            min_e: 380_000.0,
            min_n: 6_170_000.0,
            max_e: 390_000.0,
            max_n: 6_180_000.0,
        };
        let area = FetchArea {
            region_bbox: region,
            crs: Crs::Utm33,
            bbox: BoundingBox {
                min_e: 385_000.4,
                min_n: 6_177_500.6,
                max_e: 385_200.2,
                max_n: 6_177_700.7,
            },
        };
        let at = |lat: f64, lon: f64| LatLon { lat, lon };
        let house = OsmFeature {
            id: "way/1".into(),
            tags: tags(&[("building", "house")]),
            geometry: OsmGeometry::Line(vec![
                at(59.0, 18.0),
                at(59.0, 18.001),
                at(59.001, 18.001),
                at(59.001, 18.0),
                at(59.0, 18.0),
            ]),
        };
        let mut lines = Vec::new();
        let record = store_osm_buildings(dir.path(), &area, &[house], &mut |note| {
            lines.push(note.id().to_string());
        })
        .unwrap();
        assert_eq!(record.count, 1);
        assert_eq!(
            record.bbox,
            [385_000.0, 6_177_500.0, 385_201.0, 6_177_701.0]
        );
        assert!(record.regions.is_empty() && record.latest_update.is_none());
        assert_eq!(lines, ["progress-osm-buildings"]);
        let text = std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).unwrap();
        assert!(text.contains("way/1") && text.contains("Gebäude"), "{text}");
    }

    #[test]
    fn a_sprint_map_reads_the_osm_forest() {
        let rules = Rules::embedded();
        for wood in [("landuse", "forest"), ("natural", "wood")] {
            let wood = [(wood.0.to_string(), wood.1.to_string())];
            assert!(keeps_osm_element(
                &rules,
                &wood,
                MapKind::Sprint,
                false,
                false
            ));
            // A schoolyard map has no use for it.
            assert!(!keeps_osm_element(
                &rules,
                &wood,
                MapKind::Schoolyard,
                false,
                false
            ));
        }
    }

    #[test]
    fn the_read_of_an_extract_keeps_buildings_only_for_a_region_whose_buildings_come_from_osm() {
        let rules = Rules::embedded();
        let kind = MapKind::Forest;
        let path = tags(&[("highway", "path")]);
        let house = tags(&[("building", "house")]);
        let none = tags(&[("building", "no")]);
        let other = tags(&[("foo", "bar")]);
        for buildings in [false, true] {
            assert!(
                keeps_osm_element(&rules, &path, kind, buildings, false),
                "a path is a candidate"
            );
            assert!(
                !keeps_osm_element(&rules, &other, kind, buildings, false),
                "no rule, no building"
            );
            assert!(
                !keeps_osm_element(&rules, &none, kind, buildings, false),
                "building=no"
            );
        }
        assert!(
            !keeps_osm_element(&rules, &house, kind, false, false),
            "the register has the buildings"
        );
        assert!(
            keeps_osm_element(&rules, &house, kind, true, false),
            "OSM has the buildings"
        );
    }

    #[test]
    fn a_region_without_an_orthophoto_writes_none_and_warns() {
        let dir = tempfile::tempdir().unwrap();
        let bbox = BoundingBox {
            min_e: 400_000.0,
            min_n: 6_600_000.0,
            max_e: 401_000.0,
            max_n: 6_601_000.0,
        };
        let mut lines = Vec::new();
        // One of an earlier map area.
        let stale = dir.path().join(ORTHOPHOTO_RELPATH);
        std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
        std::fs::write(&stale, b"jpeg").unwrap();
        std::fs::write(stale.with_extension("jgw"), b"world").unwrap();
        let written = derive_orthophoto(
            Ok(OrthophotoInput::Absent),
            None,
            &bbox,
            dir.path(),
            &dir.path().join(ORTHOPHOTO_RELPATH),
            &mut |note| lines.push(note.id().to_string()),
        )
        .unwrap();
        assert!(!written);
        assert!(!stale.exists() && !stale.with_extension("jgw").exists());
        assert_eq!(lines, ["warning-no-orthophoto"]);
    }

    #[test]
    fn a_failing_orthophoto_input_still_fails_the_derive() {
        let dir = tempfile::tempdir().unwrap();
        let bbox = BoundingBox {
            min_e: 400_000.0,
            min_n: 6_600_000.0,
            max_e: 401_000.0,
            max_n: 6_601_000.0,
        };
        let error = derive_orthophoto(
            Err(AdapterError::OrthophotoNotFetched),
            None,
            &bbox,
            dir.path(),
            &dir.path().join(ORTHOPHOTO_RELPATH),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(
            matches!(error, ProjectError::OrthophotoNotFetched),
            "{error}"
        );
    }

    /// [`extras::fetch_key_into`] for Berlin's set.
    #[allow(clippy::too_many_arguments)]
    fn fetch_berlin_layers_into(
        dir: &Path,
        fetcher: &dyn Fetcher,
        region_bbox: &BoundingBox,
        kind: MapKind,
        mode: FetchMode,
        skip: bool,
        previous: &BTreeMap<String, AlkisRecord>,
        progress: &mut dyn FnMut(Note),
    ) -> BTreeMap<String, AlkisRecord> {
        extras::fetch_key_into(
            registry(),
            "berlin",
            dir,
            fetcher,
            region_bbox,
            kind,
            mode,
            skip,
            previous,
            progress,
        )
    }
    /// Berlin's stored survey layers of green strips and paved surfaces.
    const GREEN_LAYER: &str = "sb-gruenflaeche";
    const SURFACE_LAYER: &str = "sb-flaechen";
    use crate::build::candidate_layers::CandidateLayer;
    use crate::crs::LatLon;
    use crate::fetch::TilePaths as _;
    use crate::omap::{MapCoord, MapObjectKind};
    #[allow(unused_imports)]
    use crate::sources::region::ids::{IdFacts as _, providers, regions};
    use crate::sources::region::raster_region;
    use chrono::Datelike as _;
    use freemapper_adapters_de::lgb::ProductTiles as _;
    use freemapper_adapters_de::states::credit::{
        BERLIN_ATTRIBUTION, GEOSN_ATTRIBUTION, MV_ATTRIBUTION, SH_ATTRIBUTION, tree_attribution,
    };

    #[test]
    fn set_map_area_keeps_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        init_project(
            dir.path(),
            &fixture_area(),
            MapKind::Sprint,
            None,
            false,
            date,
            Some("Vorstadt".into()),
        )
        .unwrap();
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/strausberg-vorstadt-sprint.geojson"
        ))
        .unwrap();
        let area = MapArea::from_geojson(&text).unwrap();
        let project = set_map_area(dir.path(), &area).unwrap().project;
        let loaded = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project, loaded);
        assert_eq!(loaded.map_area, area.to_geojson_value());
        assert_eq!(loaded.map_area_source_id, None);
        assert_eq!(loaded.title.as_deref(), Some("Vorstadt"));
        assert_eq!(loaded.map_kind, MapKind::Sprint);
        assert_eq!(loaded.declination_date, date);
    }

    fn bad_areas() -> Vec<(&'static str, String)> {
        let ring: Vec<String> = (0..=crate::area::MAX_CORNERS + 1)
            .map(|i| {
                let a = i as f64 / (crate::area::MAX_CORNERS + 1) as f64 * std::f64::consts::TAU;
                format!("[{},{}]", 13.84 + 0.002 * a.cos(), 52.54 + 0.001 * a.sin())
            })
            .collect();
        vec![
            (
                "bow-tie",
                r#"{"type":"Polygon","coordinates":[[[13.84,52.53],[13.85,52.54],[13.85,52.53],[13.84,52.54],[13.84,52.53]]]}"#.to_string(),
            ),
            (
                "too many corners",
                format!(
                    r#"{{"type":"Polygon","coordinates":[[{},{}]]}}"#,
                    ring.join(","),
                    ring[0]
                ),
            ),
        ]
    }

    #[test]
    fn init_checks_the_area_like_the_selection_page() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        for (what, text) in bad_areas() {
            let project = dir.path().join("p");
            let area = MapArea::from_geojson(&text).unwrap();
            let err = init_project(&project, &area, MapKind::Sprint, None, false, date, None)
                .unwrap_err();
            assert!(
                matches!(err, ProjectError::Area(AreaError::NotAnArea(_))),
                "{what}: {err:?}"
            );
            assert!(!project.exists(), "{what}");
        }
        // A polygon without any corner, built by hand, is an error too, not a panic.
        let empty = MapArea {
            polygon: geo_types::Polygon::new(geo_types::LineString::new(Vec::new()), Vec::new()),
            source_id: None,
        };
        let project = dir.path().join("empty");
        let err =
            init_project(&project, &empty, MapKind::Sprint, None, false, date, None).unwrap_err();
        assert!(matches!(err, ProjectError::Area(_)), "{err:?}");
    }

    #[test]
    fn a_stored_bad_area_is_an_error_when_used() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        for (what, text) in bad_areas() {
            let mut project = ProjectFile::load(dir.path()).unwrap();
            project.map_area = serde_json::from_str(&text).unwrap();
            project.save(dir.path()).unwrap();
            // The file still loads, so the area selection can replace the area.
            let project = ProjectFile::load(dir.path()).unwrap();
            assert!(project.area().is_err(), "{what}");
            assert!(project.bbox().is_err(), "{what}");
            assert!(project.region_bbox().is_err(), "{what}");
        }
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_area = serde_json::json!({"type":"Polygon","coordinates":[]});
        assert!(project.bbox().is_err());
    }

    #[test]
    fn init_refuses_a_scale_outside_the_range_of_the_kind() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let area = MapArea::from_geojson(
            r#"{"type":"Polygon","coordinates":[[[13.84,52.53],[13.85,52.53],[13.85,52.54],[13.84,52.54],[13.84,52.53]]]}"#,
        )
        .unwrap();
        assert_eq!(MapKind::Schoolyard.allowed_scales(), [1000]);
        assert_eq!(MapKind::Sprint.allowed_scales(), [3000, 4000, 5000]);
        for (kind, scale, hint) in [
            (MapKind::Schoolyard, 2000, "1:1000"),
            (MapKind::Schoolyard, 4000, "1:1000"),
            (MapKind::Sprint, 499, "1:500 to 1:8000"),
            (MapKind::Sprint, 8001, "1:500 to 1:8000"),
            (MapKind::Forest, 4999, "1:5000 to 1:25000"),
            (MapKind::Forest, 25001, "1:5000 to 1:25000"),
        ] {
            let project = dir.path().join(format!("p{scale}"));
            let err =
                init_project(&project, &area, kind, Some(scale), false, date, None).unwrap_err();
            assert!(
                matches!(err, ProjectError::ScaleNotAllowed { .. }),
                "{kind:?} {scale}: {err:?}"
            );
            assert!(err.to_string().contains(hint), "{err}");
            assert!(!project.exists());
        }
        for (kind, scale) in [
            (MapKind::Schoolyard, 1000),
            (MapKind::Sprint, 3000),
            (MapKind::Sprint, 4000),
            (MapKind::Sprint, 5000),
        ] {
            let project = dir.path().join(format!("ok{scale}"));
            let made = init_project(&project, &area, kind, Some(scale), false, date, None).unwrap();
            assert_eq!(made.scale_denominator, scale);
        }
        let err = init_project(
            &dir.path().join("zero"),
            &area,
            MapKind::Sprint,
            Some(0),
            false,
            date,
            None,
        )
        .unwrap_err();
        assert!(matches!(err, ProjectError::InvalidScale(0)), "{err:?}");
    }

    #[test]
    fn a_stored_scale_outside_the_table_loads_with_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.scale_denominator = 2000;
        project.save(dir.path()).unwrap();
        let mut warnings = Vec::new();
        let loaded =
            ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string())).unwrap();
        assert_eq!(loaded.scale_denominator, 2000);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].starts_with("warning: freemapper.toml: scale 1:2000")
                && warnings[0].contains("1:1000"),
            "{warnings:?}"
        );
        project.scale_denominator = 1000;
        project.save(dir.path()).unwrap();
        let mut warnings = Vec::new();
        ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string())).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn check_scale_accepts_the_range_and_classes_it() {
        for scale in [3000, 4000, 5000] {
            assert!(
                matches!(MapKind::Sprint.check_scale(scale), Ok(ScaleClass::Usual)),
                "sprint 1:{scale}"
            );
        }
        for scale in [2000, 8000] {
            assert!(
                matches!(MapKind::Sprint.check_scale(scale), Ok(ScaleClass::Unusual)),
                "sprint 1:{scale}"
            );
        }
        for scale in [499, 8001] {
            let err = MapKind::Sprint.check_scale(scale).unwrap_err();
            assert!(
                matches!(err, ProjectError::ScaleNotAllowed { .. }),
                "{err:?}"
            );
            let text = err.to_string();
            assert!(text.contains("1:500") && text.contains("1:8000"), "{text}");
        }
        for scale in [5000, 25000] {
            assert!(
                matches!(MapKind::Forest.check_scale(scale), Ok(ScaleClass::Unusual)),
                "forest 1:{scale}"
            );
        }
        for scale in [4999, 25001] {
            let err = MapKind::Forest.check_scale(scale).unwrap_err().to_string();
            assert!(err.contains("1:5000 to 1:25000"), "{err}");
        }
        assert!(matches!(
            MapKind::Schoolyard.check_scale(2000),
            Err(ProjectError::ScaleNotAllowed { .. })
        ));
        assert!(matches!(
            MapKind::Sprint.check_scale(0),
            Err(ProjectError::InvalidScale(0))
        ));
    }

    #[test]
    fn init_refuses_an_unusual_scale_without_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let project = dir.path().join("unusual");
        let err = init_project(
            &project,
            &fixture_area(),
            MapKind::Sprint,
            Some(2000),
            false,
            date,
            None,
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                ProjectError::UnusualScaleNotConfirmed {
                    kind: "sprint",
                    scale: 2000
                }
            ),
            "{err:?}"
        );
        assert!(!project.exists());
    }

    #[test]
    fn init_accepts_an_unusual_scale_with_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        for (kind, scale) in [(MapKind::Sprint, 2000), (MapKind::Forest, 25000)] {
            let project = dir.path().join(format!("{}-{scale}", kind.name()));
            let made = init_project(
                &project,
                &fixture_area(),
                kind,
                Some(scale),
                true,
                date,
                None,
            )
            .unwrap();
            assert_eq!(made.scale_denominator, scale);
            assert_eq!(
                ProjectFile::load(&project).unwrap().scale_denominator,
                scale
            );
        }
    }

    #[test]
    fn the_unusual_scale_texts_list_the_usual_scales_and_claim_no_symbol_change() {
        // Forest 1:5000 is a row of the standard and an unusual scale above the base keeps the symbols
        // at 100 %, so the texts say "may lie outside" and do not say that freemapper adapts symbols.
        let note = MapKind::Sprint.scale_note(2000).unwrap();
        let english = note.to_string();
        assert!(
            english.contains("(the usual ones are 1:3000, 1:4000, 1:5000)"),
            "{english}"
        );
        assert!(
            english.contains("may lie outside the IOF norm"),
            "{english}"
        );
        assert!(!english.contains("symbols"), "{english}");
        let de = crate::note::NOTES.parse_lang_arg("de").unwrap();
        let german = MapKind::Forest
            .scale_note(5000)
            .unwrap()
            .text(&de, &|e, _| e.to_string());
        assert!(
            german.contains("(gebräuchlich sind 1:7500, 1:10000, 1:15000)"),
            "{german}"
        );
        assert!(
            german.contains("womöglich außerhalb der IOF-Norm"),
            "{german}"
        );
        assert!(!german.contains("Symbole"), "{german}");
        let error = ProjectError::UnusualScaleNotConfirmed {
            kind: "forest",
            scale: 5000,
        }
        .to_string();
        assert!(
            error.contains("(the usual ones are 1:7500, 1:10000, 1:15000)"),
            "{error}"
        );
        assert!(error.contains("may lie outside the IOF norm"), "{error}");
        assert!(!error.contains("symbols"), "{error}");
    }

    #[test]
    fn scale_note_marks_an_unusual_scale() {
        let id = |kind: MapKind, scale| kind.scale_note(scale).map(|note| note.id());
        assert_eq!(id(MapKind::Sprint, 5000), Some("note-scale-outside-norm"));
        assert_eq!(id(MapKind::Sprint, 2000), Some("note-scale-unusual"));
        assert_eq!(id(MapKind::Forest, 25000), Some("note-scale-unusual"));
        assert_eq!(id(MapKind::Sprint, 4000), None);
        assert_eq!(id(MapKind::Sprint, 3000), None);
        assert_eq!(id(MapKind::Forest, 10000), None);
        assert_eq!(id(MapKind::Schoolyard, 1000), None);
    }

    /// Projects stored by an older version keep loading as they did.
    #[test]
    fn old_scales_load_without_a_warning() {
        for (kind, scale) in [
            (MapKind::Schoolyard, 1000),
            (MapKind::Sprint, 4000),
            (MapKind::Sprint, 5000),
            (MapKind::Forest, 7500),
            (MapKind::Forest, 10000),
            (MapKind::Forest, 15000),
        ] {
            let dir = tempfile::tempdir().unwrap();
            school_project(dir.path());
            let mut project = ProjectFile::load(dir.path()).unwrap();
            project.map_kind = kind;
            project.scale_denominator = scale;
            project.save(dir.path()).unwrap();
            let mut warnings = Vec::new();
            let loaded =
                ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string()))
                    .unwrap();
            assert_eq!(loaded.scale_denominator, scale);
            assert!(warnings.is_empty(), "{kind:?} 1:{scale}: {warnings:?}");
        }
    }

    /// The confirmation belongs to creating a project: a stored unusual scale loads quietly.
    #[test]
    fn a_stored_unusual_scale_loads_without_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Sprint;
        project.scale_denominator = 2000;
        project.save(dir.path()).unwrap();
        let mut warnings = Vec::new();
        ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string())).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn init_always_writes_a_title() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let area = MapArea::from_geojson(
            r#"{"type":"Polygon","coordinates":[[[13.84,52.53],[13.85,52.53],[13.85,52.54],[13.84,52.54],[13.84,52.53]]]}"#,
        )
        .unwrap();
        for (folder, given, expected) in [
            ("clara-zetkin-schule", None, "Clara-Zetkin-Schule"),
            (
                "kreuz",
                Some("Evangelisches Kreuzgymnasium"),
                "Evangelisches Kreuzgymnasium",
            ),
            ("alte_schule", Some("  \n "), "Alte-Schule"),
        ] {
            let project = dir.path().join(folder);
            let made = init_project(
                &project,
                &area,
                MapKind::Schoolyard,
                None,
                false,
                date,
                given.map(str::to_string),
            )
            .unwrap();
            assert_eq!(made.title.as_deref(), Some(expected), "{folder}");
            // The file holds it, so print and courseplan read the same title.
            let text = std::fs::read_to_string(project.join("freemapper.toml")).unwrap();
            assert!(text.contains(&format!("title = \"{expected}\"")), "{text}");
            assert_eq!(made.display_title(&project), expected);
        }
    }

    #[test]
    fn init_refuses_too_large_area() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("huge");
        let huge = MapArea::from_geojson(
            r#"{"type":"Polygon","coordinates":[[[13.7,52.5],[13.9,52.5],[13.9,52.6],[13.7,52.6],[13.7,52.5]]]}"#,
        )
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let err =
            init_project(&project, &huge, MapKind::Sprint, None, false, date, None).unwrap_err();
        assert!(matches!(err, ProjectError::AreaTooLarge { .. }), "{err:?}");
        assert!(!project.exists());
    }

    #[test]
    fn init_refuses_area_outside_lgb_data() {
        let dir = tempfile::tempdir().unwrap();
        // Luxembourg: no region has data there.
        let project = dir.path().join("luxembourg");
        let erfurt = MapArea::from_geojson(r#"{"type":"Polygon","coordinates":[[[6.13,49.61],[6.14,49.61],[6.14,49.62],[6.13,49.62],[6.13,49.61]]]}"#).unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let err =
            init_project(&project, &erfurt, MapKind::Sprint, None, false, date, None).unwrap_err();
        assert!(matches!(err, ProjectError::OutsideCoverage), "{err:?}");
        assert!(err.to_string().contains("Brandenburg"), "{err}");
        assert!(err.to_string().contains("Saxony-Anhalt"), "{err}");
        assert!(!project.exists());
    }

    /// The Latina August Hermann Francke in Halle as a map area (a 200 m square).
    fn latina_area() -> MapArea {
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: e,
                northing: n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(289_695.0, 5_706_967.0),
            corner(289_895.0, 5_706_967.0),
            corner(289_895.0, 5_707_167.0),
            corner(289_695.0, 5_707_167.0),
            corner(289_695.0, 5_706_967.0),
        ];
        MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn halle_project_is_in_zone_32() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project = init_project(
            dir.path(),
            &latina_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        let bbox = project.bbox().unwrap();
        assert!(
            (bbox.min_e + bbox.max_e) / 2.0 - 706_451.0 < 50.0,
            "{bbox:?}"
        );
        assert!(
            ((bbox.min_n + bbox.max_n) / 2.0 - 5_706_913.0).abs() < 50.0,
            "{bbox:?}"
        );
        let region = project.region_bbox().unwrap();
        assert!(
            ((region.min_e + region.max_e) / 2.0 - 289_795.0).abs() < 1.0,
            "{region:?}"
        );
        let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(text.contains("crs = 25832"), "{text}");
    }

    /// A schoolyard project at the Latina in Halle, served with synthetic LVermGeo data.
    fn halle_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project = init_project(
            dir.path(),
            &latina_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_saxony_anhalt(
            fetcher,
            &project.bbox().unwrap(),
        );
        (dir, cache_dir, cache)
    }

    /// A sprint project on the ground of `halle_school`, its setting written as a person might
    /// by hand into a project of `kind`.
    fn photo_project(
        fetcher: &MapFetcher,
        kind: MapKind,
        setting: PhotoVegetation,
    ) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let (dir, cache_dir, cache) = halle_school(fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = kind;
        project.scale_denominator = kind.allowed_scales()[0];
        project.photo_vegetation = setting;
        project.save(dir.path()).unwrap();
        (dir, cache_dir, cache)
    }

    fn model_asked(fetcher: &MapFetcher) -> bool {
        use crate::sources::photo_model::MODEL_URL;
        fetcher.log.borrow().iter().any(|url| url == MODEL_URL)
    }

    #[test]
    fn a_project_without_the_setting_asks_nothing() {
        for (kind, setting) in [
            (MapKind::Sprint, PhotoVegetation::Off),
            (MapKind::Schoolyard, PhotoVegetation::Candidates),
            (MapKind::Forest, PhotoVegetation::Training),
        ] {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = photo_project(&fetcher, kind, setting);
            fetch(dir.path(), &fetcher, &cache);
            assert!(!model_asked(&fetcher), "{kind:?} {setting:?}");
            let estimate =
                crate::layers::estimate_download(dir.path(), &cache, crate::clock::today())
                    .unwrap();
            assert!(estimate.items.iter().all(|i| i.part != Part::PhotoModel));
        }
    }

    #[test]
    fn a_missing_model_is_estimated_and_its_failure_is_a_warning() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) =
            photo_project(&fetcher, MapKind::Sprint, PhotoVegetation::Candidates);
        let estimate =
            crate::layers::estimate_download(dir.path(), &cache, crate::clock::today()).unwrap();
        assert!(
            estimate
                .items
                .iter()
                .any(|i| i.part == Part::PhotoModel && i.megabytes == 98.0 && !i.cached)
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(model_asked(&fetcher));
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: the aerial photo model is unavailable")),
            "{messages:?}"
        );
    }

    /// An orthophoto of one colour over `bbox`, as derive stores it.
    fn write_photo(dir: &Path, bbox: &BoundingBox, colour: [u8; 3]) -> PathBuf {
        let grid = GridSpec::covering(bbox, 0.2);
        let path = dir.join(ORTHOPHOTO_RELPATH);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(grid.width, grid.height, image::Rgb(colour))
            .save(&path)
            .unwrap();
        std::fs::write(path.with_extension("jgw"), grid.world_file()).unwrap();
        path
    }

    fn stale_cover(dir: &Path) -> [PathBuf; 2] {
        let cover = dir.join(PHOTO_COVER_RELPATH);
        std::fs::create_dir_all(cover.parent().unwrap()).unwrap();
        let files = [cover.clone(), cover.with_extension("tfw")];
        for file in &files {
            std::fs::write(file, b"old").unwrap();
        }
        files
    }

    /// Edges on even metres, so no cell of 2 m reaches beyond the photo.
    const SMALL: BoundingBox = BoundingBox {
        min_e: 706_400.0,
        min_n: 5_706_800.0,
        max_e: 706_448.0,
        max_n: 5_706_830.0,
    };

    const TINY_MODEL: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/tiny-photo-model.onnx"
    );

    #[test]
    fn the_photo_cover_is_written_in_cells_of_two_metres() {
        let dir = tempfile::tempdir().unwrap();
        let photo = write_photo(dir.path(), &SMALL, [0, 255, 0]);
        let mut notes = Vec::new();
        derive_photo_cover(
            dir.path(),
            &SMALL,
            Some(&photo),
            Some(Path::new(TINY_MODEL)),
            Path::new(TINY_MODEL),
            &mut |n| notes.push(n.to_string()),
            &|| false,
        )
        .unwrap();
        let cover = read_float_raster(&dir.path().join(PHOTO_COVER_RELPATH)).unwrap();
        assert_eq!(cover.grid, GridSpec::covering(&SMALL, 2.0));
        assert!(cover.data.iter().all(|&v| v == 2.0), "{:?}", cover.data);
        assert_eq!(
            notes,
            ["writing data/photo-cover.tif", "photo model: tile 1 of 1"]
        );
    }

    #[test]
    fn a_stop_leaves_no_photo_cover() {
        let dir = tempfile::tempdir().unwrap();
        let photo = write_photo(dir.path(), &SMALL, [0, 255, 0]);
        // Before the model is loaded, and between the tiles.
        for stop_at in [1, 2] {
            let asked = std::cell::Cell::new(0);
            let error = derive_photo_cover(
                dir.path(),
                &SMALL,
                Some(&photo),
                Some(Path::new(TINY_MODEL)),
                Path::new(TINY_MODEL),
                &mut |_| {},
                &|| {
                    asked.set(asked.get() + 1);
                    asked.get() >= stop_at
                },
            )
            .unwrap_err();
            assert!(matches!(error, ProjectError::Cancelled), "{error:?}");
            assert_eq!(asked.get(), stop_at);
            assert!(!dir.path().join(PHOTO_COVER_RELPATH).exists());
        }
    }

    #[test]
    fn without_an_orthophoto_the_run_warns_and_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let mut notes = Vec::new();
        derive_photo_cover(
            dir.path(),
            &SMALL,
            None,
            Some(Path::new(TINY_MODEL)),
            Path::new(TINY_MODEL),
            &mut |n| notes.push(n.to_string()),
            &|| false,
        )
        .unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("no orthophoto"), "{notes:?}");
        assert!(!dir.path().join(PHOTO_COVER_RELPATH).exists());
    }

    /// Without the model in the cache, or with a file of its length and other bytes, derive
    /// warns, writes the rest and leaves no raster of an earlier run. The damaged file goes, so
    /// the next online fetch loads the model again.
    #[test]
    fn without_the_model_the_run_warns_and_goes_on() {
        use crate::sources::photo_model::model_path;
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) =
            photo_project(&fetcher, MapKind::Sprint, PhotoVegetation::Candidates);
        fetch(dir.path(), &fetcher, &cache);
        let model = model_path(&cache);
        for damaged in [false, true] {
            if damaged {
                std::fs::create_dir_all(model.parent().unwrap()).unwrap();
                let file = std::fs::File::create(&model).unwrap();
                file.set_len(crate::sources::photo_model::SIZE).unwrap();
            }
            let stale = stale_cover(dir.path());
            let mut notes = Vec::new();
            let written =
                derive_project(dir.path(), &cache, &mut |n| notes.push(n.to_string())).unwrap();
            assert!(!written.is_empty());
            let warning = format!("{} is missing", model.display());
            assert!(notes.iter().any(|n| n.contains(&warning)), "{notes:?}");
            assert!(stale.iter().all(|f| !f.exists()));
            assert!(!model.exists(), "damaged: {damaged}");
        }
        // The next online fetch asks for the model again.
        fetcher.log.borrow_mut().clear();
        fetch(dir.path(), &fetcher, &cache);
        assert!(model_asked(&fetcher));
    }

    /// A model that does not load is a warning, not a failed run.
    #[test]
    fn a_model_that_does_not_load_is_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let photo = write_photo(dir.path(), &SMALL, [0, 255, 0]);
        let model = dir.path().join("broken.onnx");
        std::fs::write(&model, b"no model").unwrap();
        let mut notes = Vec::new();
        derive_photo_cover(
            dir.path(),
            &SMALL,
            Some(&photo),
            Some(&model),
            &model,
            &mut |n| notes.push(n.to_string()),
            &|| false,
        )
        .unwrap();
        assert!(
            notes
                .iter()
                .any(|n| n.contains("the aerial photo model is unavailable")),
            "{notes:?}"
        );
        assert!(!dir.path().join(PHOTO_COVER_RELPATH).exists());
    }

    #[test]
    fn switching_off_removes_the_raster() {
        for (kind, setting) in [
            (MapKind::Sprint, PhotoVegetation::Off),
            (MapKind::Forest, PhotoVegetation::Candidates),
        ] {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = photo_project(&fetcher, kind, setting);
            fetch(dir.path(), &fetcher, &cache);
            let stale = stale_cover(dir.path());
            let mut notes = Vec::new();
            derive_project(dir.path(), &cache, &mut |n| notes.push(n.to_string())).unwrap();
            assert!(stale.iter().all(|f| !f.exists()), "{kind:?}");
            let said = |n: &String| n.contains("photo model") || n.contains("photo-cover");
            assert!(!notes.iter().any(said), "{notes:?}");
        }
    }

    #[test]
    fn saxony_anhalt_project_fetches_lvermgeo_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.tiles.is_empty() && project.ndsm_tiles.is_empty());
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("29.04.2026")
        );
        assert!(project.terrain.is_some());
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("13.05.2024"));
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(project.buildings.unwrap().regions, [regions::SAXONY_ANHALT]);
        let foreign: Vec<String> = fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.contains("geobasis-bb") || u.contains("sachsen.de"))
            .cloned()
            .collect();
        assert!(foreign.is_empty(), "{foreign:?}");
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Saxony-Anhalt from 2026-11-06"),
            "{messages:?}"
        );
    }

    #[test]
    fn saxony_anhalt_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
        // The templates lie in zone 32.
        let world = std::fs::read_to_string(dir.path().join("templates/hillshade.pgw")).unwrap();
        let west: f64 = world.lines().nth(4).unwrap().parse().unwrap();
        assert!((700_000.0..710_000.0).contains(&west), "{world}");
    }

    #[test]
    fn saxony_anhalt_attribution_and_georeferencing() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let map = export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(
            attribution.contains("© GeoBasis-DE / LVermGeo ST 2026, dl-de/by-2-0, Daten geändert"),
            "{attribution}"
        );
        assert!(
            !attribution.contains("GeoSN") && !attribution.contains("GeoBasis-DE/LGB"),
            "{attribution}"
        );
        let xml = std::fs::read_to_string(map).unwrap();
        assert!(
            xml.contains("<parameter>25832</parameter>"),
            "georeferenced in zone 32"
        );
        let ocad = export_ocad(dir.path(), false).unwrap();
        let file = crate::ocd::read::read(&std::fs::read(&ocad.map).unwrap());
        let georef = &file.strings.iter().find(|s| s.kind == 1039).unwrap().text;
        assert!(georef.contains("\ti8007\t"), "{georef}");
    }

    /// A square of `side` metres along the EPSG:25833 axes around the Latina.
    fn latina_square(side: f64) -> MapArea {
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 289_795.0 + e,
                northing: 5_707_067.0 + n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let h = side / 2.0;
        let ring = [
            corner(-h, -h),
            corner(h, -h),
            corner(h, h),
            corner(-h, h),
            corner(-h, -h),
        ];
        MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn size_is_checked_in_the_map_crs() {
        // 3950 m along the zone-33 axes plus 2 × 20 m buffer fits in 25833, but the grids are
        // rotated by about 4.7°, so the zone-32 box is about 4300 m wide.
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let area = latina_square(3950.0);
        assert!(area.projected_bbox().buffered(20.0).width() <= MAX_AREA_SIDE_M);
        let err = init_project(
            &dir.path().join("big"),
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap_err();
        assert!(matches!(err, ProjectError::AreaTooLarge { .. }), "{err:?}");
    }

    #[test]
    fn stored_terrain_is_cut_to_the_current_area() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        // A smaller buffer: the stored DGM is larger than the new area.
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m = 5.0;
        project.save(dir.path()).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
    }

    #[test]
    fn fetch_adopts_the_crs_of_the_area() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        // As if written by hand or by an older version: the Halle area recorded as 25833.
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.crs = 25833;
        project.save(dir.path()).unwrap();
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: the map area lies in UTM zone 32")),
            "{messages:?}"
        );
    }

    #[test]
    fn border_project_in_zone_32_names_the_empty_side() {
        // Centre in Saxony-Anhalt 150 m from the Brandenburg border.
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: e,
                northing: n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let (e, n) = (311_932.0, 5_820_793.0);
        let ring = [
            corner(e - 100.0, n - 100.0),
            corner(e + 100.0, n - 100.0),
            corner(e + 100.0, n + 100.0),
            corner(e - 100.0, n + 100.0),
            corner(e - 100.0, n - 100.0),
        ];
        let area = MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project =
            init_project(dir.path(), &area, MapKind::Sprint, None, false, date, None).unwrap();
        let fetcher = MapFetcher::default();
        crate::fetch::test_support::serve_synthetic_saxony_anhalt(
            &fetcher,
            &project.bbox().unwrap(),
        );
        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            crate::sources::alkis::test_support::page(&[], None),
        );
        fetcher.insert_prefix(
            crate::sources::alkis::LAND_USE_ENDPOINT,
            crate::sources::alkis::test_support::page(&[], None),
        );
        fetcher.insert(
            crate::sources::osm::STATE_URL,
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            crate::sources::osm::EXTRACT_URL,
            std::fs::read(crate::fetch::test_support::OSM_FIXTURE).unwrap(),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("the map area reaches beyond the state border")),
            "{messages:?}"
        );
    }

    /// A 200 m square at the Gymnasium Eppendorf, Hamburg.
    fn eppendorf_area() -> MapArea {
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 168_078.0 + e,
                northing: 5_949_079.0 + n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-100.0, -100.0),
            corner(100.0, -100.0),
            corner(100.0, 100.0),
            corner(-100.0, 100.0),
            corner(-100.0, -100.0),
        ];
        MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap()
    }

    /// A schoolyard project at the Gymnasium Eppendorf, served with synthetic LGV data.
    fn eppendorf_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project = init_project(
            dir.path(),
            &eppendorf_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_hamburg(fetcher, &project.bbox().unwrap());
        (dir, cache_dir, cache)
    }

    #[test]
    fn hamburg_project_fetches_lgv_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.provider, Some(providers::LGV));
        assert!(project.tiles.is_empty());
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("19.03.2026")
        );
        assert!(project.terrain.is_some() && project.surface.is_some());
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(project.buildings.unwrap().regions, [regions::HAMBURG]);
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Hamburg from 2026-11-06"),
            "{messages:?}"
        );
        // The street tree cadastre (ADR 0065): its two pages, without a warning.
        assert!(
            !messages.iter().any(|m| m.starts_with("warning")),
            "{messages:?}"
        );
        let stored =
            std::fs::read_to_string(dir.path().join("data/trees/hamburg-strassenbaeume.geojson"))
                .unwrap();
        let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
        assert_eq!(stored["features"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn hamburg_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    #[test]
    fn hamburg_attribution() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(
            attribution.contains(
                "Freie und Hansestadt Hamburg, Landesbetrieb Geoinformation und Vermessung (LGV) 2026, dl-de/by-2-0, Daten geändert"
            ),
            "{attribution}"
        );
        assert!(
            !attribution.contains("LVermGeo") && !attribution.contains("GeoBasis-DE/LGB"),
            "{attribution}"
        );
    }

    /// A 200 m square at the Lessing-Gymnasium, Frankfurt am Main (25833 E 47838, N 5571740).
    fn frankfurt_area() -> MapArea {
        frankfurt_area_between(-100.0, 100.0)
    }

    /// A rectangle 200 m high around the Frankfurt school, from `west` to `east` metres off it
    /// (the school's tile ends 484 m east of it).
    fn frankfurt_area_between(west: f64, east: f64) -> MapArea {
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 47_838.0 + e,
                northing: 5_571_740.0 + n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(west, -100.0),
            corner(east, -100.0),
            corner(east, 100.0),
            corner(west, 100.0),
            corner(west, -100.0),
        ];
        MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap()
    }

    /// A schoolyard project at the Lessing-Gymnasium, served with synthetic HVBG data.
    fn frankfurt_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        frankfurt_school_of(fetcher, -100.0, 100.0)
    }

    fn frankfurt_school_of(
        fetcher: &MapFetcher,
        west: f64,
        east: f64,
    ) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            &frankfurt_area_between(west, east),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_hessen(fetcher, &project.bbox().unwrap());
        (dir, cache_dir, cache)
    }

    #[test]
    fn hessen_project_fetches_hvbg_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.provider, Some(providers::HVBG));
        assert!(project.tiles.is_empty());
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("19.08.2025")
        );
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2023-02-28"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2023-02-28"));
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(project.buildings.unwrap().regions, [regions::HESSEN]);
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Hesse from 2026-11-06"),
            "{messages:?}"
        );
        assert!(
            !messages.iter().any(|m| m.starts_with("warning")),
            "{messages:?}"
        );
        // The tree cadastre of Frankfurt am Main (ADR 0065), a CSV cut to the area.
        let stored =
            std::fs::read_to_string(dir.path().join("data/trees/frankfurt-main.geojson")).unwrap();
        let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
        assert_eq!(stored["features"].as_array().unwrap().len(), 1, "{stored}");
    }

    #[test]
    fn hessen_dom1_failure_keeps_a_covering_surface_and_drops_another() {
        use freemapper_adapters_de::hvbg::{self, Model};
        for shrink in [false, true] {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = frankfurt_school(&fetcher);
            fetch(dir.path(), &fetcher, &cache);
            if shrink {
                let mut project = ProjectFile::load(dir.path()).unwrap();
                project.surface.as_mut().unwrap().bbox[2] -= 50.0;
                project.save(dir.path()).unwrap();
            }
            // A fresh cache: the DOM1 must be read again, and its product tree fails.
            let cache_dir = tempfile::tempdir().unwrap();
            let cache = Cache::new(cache_dir.path().to_path_buf());
            fetcher
                .failing
                .borrow_mut()
                .push(hvbg::tree_url(hvbg::REST_URL, Model::Dom1));
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            let unavailable = format!("warning: {} unavailable", Model::Dom1.label());
            let warning = messages
                .iter()
                .find(|m| m.starts_with(&unavailable))
                .unwrap_or_else(|| panic!("{messages:?}"));
            if shrink {
                assert!(warning.ends_with("no nDSM template"), "{warning}");
                assert!(project.surface.is_none());
                assert!(!dir.path().join(SURFACE_RELPATH).exists());
            } else {
                assert!(
                    warning.contains("kept the surface model fetched on"),
                    "{warning}"
                );
                assert!(project.surface.is_some());
                assert!(dir.path().join(SURFACE_RELPATH).exists());
            }
        }
    }

    #[test]
    fn hessen_fetch_warns_about_unresolved_places() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school(&fetcher);
        // A second place of the metadata list that the Downloadcenter does not know.
        let bbox = ProjectFile::load(dir.path()).unwrap().bbox().unwrap();
        let tiles = crate::tiles::tiles_covering(&bbox);
        let mut rows: Vec<_> = tiles
            .iter()
            .map(|&t| {
                (
                    t,
                    44985,
                    "Frankfurt am Main",
                    "Kreisfreie Stadt Frankfurt am Main",
                )
            })
            .collect();
        rows.insert(0, (tiles[0], 44985, "Gemeindefreies Gebiet", "Nirgendwo"));
        fetcher.insert(
            freemapper_adapters_de::hvbg::test_support::METADATA_URL,
            freemapper_adapters_de::hvbg::test_support::metadata_xlsx(&rows),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        // Said once (not per model), and without claiming empty templates: the tiles came from
        // Frankfurt.
        let said: Vec<&String> = messages
            .iter()
            .filter(|m| m.contains("Gemeindefreies Gebiet"))
            .collect();
        assert_eq!(
            said,
            ["warning: the Downloadcenter has no file for \"Gemeindefreies Gebiet (Nirgendwo)\""],
            "{messages:?}"
        );
    }

    #[test]
    fn hessen_fetch_reports_an_unreadable_flight_date_once() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school_of(&fetcher, -40.0, 460.0);
        let bbox = ProjectFile::load(dir.path()).unwrap().bbox().unwrap();
        let tiles = crate::tiles::tiles_covering(&bbox);
        let rows: Vec<_> = tiles
            .iter()
            .enumerate()
            .map(|(i, &t)| {
                (
                    t,
                    if i == 0 { 0 } else { 44985 },
                    "Frankfurt am Main",
                    "Kreisfreie Stadt Frankfurt am Main",
                )
            })
            .collect();
        fetcher.insert(
            freemapper_adapters_de::hvbg::test_support::METADATA_URL,
            freemapper_adapters_de::hvbg::test_support::metadata_xlsx(&rows),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        let said = messages
            .iter()
            .filter(|m| m.starts_with("warning: the metadata list has no readable Bildflugdatum"))
            .count();
        assert_eq!(said, 1, "{messages:?}");
    }

    #[test]
    fn hessen_fetch_names_the_tiles_an_unresolved_place_left_empty() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school_of(&fetcher, -40.0, 460.0);
        let bbox = ProjectFile::load(dir.path()).unwrap().bbox().unwrap();
        let tiles = crate::tiles::tiles_covering(&bbox);
        // Nobody else holds the first tile.
        let mut rows = vec![(tiles[0], 44985, "Gemeindefreies Gebiet", "Nirgendwo")];
        rows.extend(tiles[1..].iter().map(|&t| {
            (
                t,
                44985,
                "Frankfurt am Main",
                "Kreisfreie Stadt Frankfurt am Main",
            )
        }));
        fetcher.insert(
            freemapper_adapters_de::hvbg::test_support::METADATA_URL,
            freemapper_adapters_de::hvbg::test_support::metadata_xlsx(&rows),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        let name = freemapper_adapters_de::lgv::tile_names(&tiles[..1]);
        assert!(
            messages.iter().any(|m| m.starts_with(
                "warning: the Downloadcenter has no file for \"Gemeindefreies Gebiet (Nirgendwo)\""
            ) && m.contains(&name)),
            "{messages:?}"
        );
    }

    #[test]
    fn hessen_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    /// A 200 m square at the Innerstädtisches Gymnasium, Rostock (25833 E 312157, N 5996317).
    fn rostock_area() -> MapArea {
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 312_157.0 + e,
                northing: 5_996_317.0 + n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-100.0, -100.0),
            corner(100.0, -100.0),
            corner(100.0, 100.0),
            corner(-100.0, 100.0),
            corner(-100.0, -100.0),
        ];
        MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap()
    }

    /// A 200 m square at the Coppernicus-Gymnasium, Norderstedt (25833 E 169108, N 5960473).
    fn norderstedt_area() -> MapArea {
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 169_108.0 + e,
                northing: 5_960_473.0 + n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-100.0, -100.0),
            corner(100.0, -100.0),
            corner(100.0, 100.0),
            corner(-100.0, 100.0),
            corner(-100.0, -100.0),
        ];
        MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap()
    }

    /// A schoolyard project at the Coppernicus-Gymnasium, served with synthetic SH data.
    fn norderstedt_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            &norderstedt_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_schleswig_holstein(
            fetcher,
            &project.bbox().unwrap(),
        );
        (dir, cache_dir, cache)
    }

    #[test]
    fn schleswig_holstein_project_fetches_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.provider, Some(providers::LVERM_GEO_SH));
        assert!(project.tiles.is_empty());
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("17.03.2025")
        );
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2022-03-10"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2023-04-07"));
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::SCHLESWIG_HOLSTEIN]
        );
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Schleswig-Holstein from 2026-11-06"),
            "{messages:?}"
        );
        // The surface model (2023) is older than the orthophoto (2025).
        assert!(
            messages.iter().any(|m| m
                == "warning: the surface model (bDOM 2023) is older than the orthophoto (2025); new buildings may be missing in the nDSM"),
            "{messages:?}"
        );
        assert_eq!(
            messages.iter().filter(|m| m.starts_with("warning")).count(),
            1,
            "{messages:?}"
        );
        // The tree cadastre of Norderstedt (ADR 0065), a WFS answering GeoJSON.
        let stored =
            std::fs::read_to_string(dir.path().join("data/trees/norderstedt.geojson")).unwrap();
        let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
        assert_eq!(stored["features"][0]["id"], "00005");
    }

    #[test]
    fn schleswig_holstein_bdom_failure_is_a_warning() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        fetcher.insert_prefix(
            &freemapper_adapters_de::lvermgeo_sh::overview_prefix(
                &freemapper_adapters_de::lvermgeo_sh::Addresses {
                    portal: freemapper_adapters_de::lvermgeo_sh::PORTAL.to_string(),
                    atom: freemapper_adapters_de::lvermgeo_sh::ATOM_DATA.to_string(),
                },
                freemapper_adapters_de::lvermgeo_sh::Product::Bdom,
            ),
            b"<html>maintenance</html>".to_vec(),
        );
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.terrain.is_some() && project.surface.is_none());
        assert!(
            messages.iter().any(|m| m
                .starts_with("warning: surface model (LVermGeo SH bDOM) unavailable")
                && m.ends_with("no nDSM template")),
            "{messages:?}"
        );
    }

    /// The SH school fetched online once, then again in `mode` with the bDOM unavailable
    /// (offline: its tiles gone from the cache; online: the tile list an error page and none
    /// kept); `shrink` makes the stored surface record one of a smaller (another) area first.
    fn refetch_with_bdom_failing(
        mode: FetchMode,
        shrink: bool,
    ) -> (tempfile::TempDir, ProjectFile, Vec<String>) {
        use freemapper_adapters_de::lvermgeo_sh::{Product, overview_prefix};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        assert!(dir.path().join(SURFACE_RELPATH).exists());
        if shrink {
            let mut project = ProjectFile::load(dir.path()).unwrap();
            project.surface.as_mut().unwrap().bbox[2] -= 50.0;
            project.save(dir.path()).unwrap();
        }
        let again = MapFetcher::default();
        let fetcher = match mode {
            FetchMode::Offline => {
                std::fs::remove_dir_all(cache.provider_dir("lvermgeo_sh").join("bdom")).unwrap();
                &again
            }
            FetchMode::Online => {
                for entry in
                    std::fs::read_dir(cache.provider_dir("lvermgeo_sh").join("overview")).unwrap()
                {
                    let path = entry.unwrap().path();
                    if path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("bdom_")
                    {
                        std::fs::remove_file(path).unwrap();
                    }
                }
                fetcher.insert_prefix(
                    &overview_prefix(
                        &freemapper_adapters_de::lvermgeo_sh::Addresses {
                            portal: freemapper_adapters_de::lvermgeo_sh::PORTAL.to_string(),
                            atom: freemapper_adapters_de::lvermgeo_sh::ATOM_DATA.to_string(),
                        },
                        Product::Bdom,
                    ),
                    b"<html>maintenance</html>".to_vec(),
                );
                &fetcher
            }
        };
        let mut messages = Vec::new();
        let project = fetch_project(dir.path(), fetcher, &cache, mode, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        // Derive needs a cache only for tile providers.
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        (dir, project, messages)
    }

    #[test]
    fn schleswig_holstein_bdom_failure_on_a_refetch_keeps_the_old_surface() {
        for mode in [FetchMode::Offline, FetchMode::Online] {
            let (dir, project, messages) = refetch_with_bdom_failing(mode, false);
            let surface = project.surface.as_ref().expect("the old surface record");
            let kept = format!("kept the surface model fetched on {}", surface.fetched);
            assert!(
                messages.iter().any(|m| m
                    .starts_with("warning: surface model (LVermGeo SH bDOM) unavailable")
                    && m.ends_with(&kept)),
                "{mode:?}: {messages:?}"
            );
            assert!(project.terrain.is_some());
            assert!(dir.path().join(SURFACE_RELPATH).exists(), "{mode:?}");
            assert!(dir.path().join(NDSM_RELPATH).exists(), "{mode:?}");
        }
    }

    #[test]
    fn schleswig_holstein_bdom_failure_drops_a_surface_of_another_area() {
        // Online the surface of another area goes ...
        let (dir, project, messages) = refetch_with_bdom_failing(FetchMode::Online, true);
        assert!(
            messages.iter().any(|m| m.ends_with("no nDSM template")),
            "{messages:?}"
        );
        assert!(project.terrain.is_some() && project.surface.is_none());
        assert!(!dir.path().join(SURFACE_RELPATH).exists());
        assert!(!dir.path().join(NDSM_RELPATH).exists());
        // ... offline nothing is deleted, but derive does not use it.
        let (dir, project, messages) = refetch_with_bdom_failing(FetchMode::Offline, true);
        assert!(
            messages.iter().any(|m| m.ends_with("no nDSM template")),
            "{messages:?}"
        );
        assert!(project.surface.is_some());
        assert!(dir.path().join(SURFACE_RELPATH).exists());
        assert!(!dir.path().join(NDSM_RELPATH).exists());
    }

    #[test]
    fn schleswig_holstein_ndsm_pipeline_handles_bdom_below_dgm1() {
        // A smoke test: the nDSM is transparent below 0.3 m, so the PNG cannot show the clamp at
        // 0 itself; that is pinned by `derive::ndsm::ndsm_from_bdom_minus_dtm`.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        let bbox = ProjectFile::load(dir.path()).unwrap().bbox().unwrap();
        // The bDOM 5 m below the DGM1 (a removed building, a lowered pit).
        crate::fetch::test_support::serve_schleswig_holstein_models_lifted(&fetcher, &bbox, -5.0);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(0.0));
    }

    #[test]
    fn other_states_attribution_has_no_licence_link() {
        for provider_fetch in 0..2 {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = if provider_fetch == 0 {
                eppendorf_school(&fetcher)
            } else {
                frankfurt_school(&fetcher)
            };
            fetch(dir.path(), &fetcher, &cache);
            derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
            export_starter_project(dir.path(), false).unwrap();
            let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
            assert!(
                !attribution.contains("creativecommons.org")
                    && !attribution.contains("LVermGeo SH")
                    && !attribution.contains("GeoBasis-DE/MV"),
                "{attribution}"
            );
        }
    }

    #[test]
    fn schleswig_holstein_border_map_reads_both_states_once() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // 25832 E 565500 / N 5948100 (Norderstedt), a box reaching into Hamburg-Langenhorn.
        let c = crate::crs::Crs::Utm33
            .reproject(
                crate::crs::Crs::Utm32,
                crate::crs::ProjectedPoint {
                    easting: 565_500.0,
                    northing: 5_948_100.0,
                },
            )
            .unwrap();
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: c.easting + e,
                northing: c.northing + n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-250.0, -450.0),
            corner(250.0, -450.0),
            corner(250.0, 50.0),
            corner(-250.0, 50.0),
            corner(-250.0, -450.0),
        ];
        let area = MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        let bbox = project.bbox().unwrap();
        crate::fetch::test_support::serve_synthetic_hamburg(&fetcher, &bbox);
        crate::fetch::test_support::serve_synthetic_schleswig_holstein(&fetcher, &bbox);
        // Geofabrik's extracts overlap at the border: both hold the same hydrants, one on the
        // Norderstedt side and one in Langenhorn.
        let at = |e: f64, n: f64| {
            crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: c.easting + e,
                northing: c.northing + n,
            })
            .unwrap()
        };
        let (north, south) = (at(0.0, 0.0), at(0.0, -400.0));
        let hydrant: &[(&str, &str)] = &[("emergency", "fire_hydrant")];
        let pbf = crate::fetch::test_support::osm_pbf(&[
            (101, north.lat, north.lon, hydrant),
            (102, south.lat, south.lon, hydrant),
        ]);
        for extract in [
            crate::sources::osm::extract_of("hamburg", 0),
            crate::sources::osm::extract_of("schleswigholstein", 0),
        ] {
            fetcher.insert(&extract.url(), pbf.clone());
        }
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        // The rasters come from the centre's provider (Schleswig-Holstein).
        assert_eq!(project.provider, Some(providers::LVERM_GEO_SH));
        assert!(project.orthophoto.is_some() && project.terrain.is_some());
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::HAMBURG, regions::SCHLESWIG_HOLSTEIN]
        );
        for extract in ["Hamburg", "Schleswig-Holstein"] {
            let line = format!("reading OSM extract {extract} from 2026-11-06");
            assert_eq!(
                messages.iter().filter(|m| **m == line).count(),
                1,
                "{messages:?}"
            );
        }
        let buildings = stored_buildings(dir.path()).unwrap();
        let oids: Vec<&str> = buildings.iter().map(|b| b.oid.as_str()).collect();
        assert!(oids.iter().any(|o| o.starts_with("DEHH")), "{oids:?}");
        assert!(oids.iter().any(|o| o.starts_with("DESH")), "{oids:?}");
        let unique: std::collections::HashSet<&&str> = oids.iter().collect();
        assert_eq!(unique.len(), oids.len(), "no duplicates: {oids:?}");
        // Each OSM candidate once, although both extracts hold it.
        let text = std::fs::read_to_string(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
        let ids: Vec<String> = crate::sources::osm::features_from_geojson(&text)
            .unwrap()
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, ["node/101", "node/102"]);
        assert_eq!(project.osm.unwrap().count, 2);
    }

    #[test]
    fn schleswig_holstein_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        // bDOM (terrain + 12 m) minus DGM1.
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    #[test]
    fn schleswig_holstein_attribution() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(
            attribution.contains("© GeoBasis-DE/LVermGeo SH/CC BY 4.0 (Quelle verändert)"),
            "{attribution}"
        );
        assert!(
            attribution.contains("https://creativecommons.org/licenses/by/4.0/"),
            "{attribution}"
        );
        assert!(
            !attribution.contains("HVBG")
                && !attribution.contains("GeoBasis-DE/LGB")
                && !attribution.contains("GeoBasis-DE/MV"),
            "{attribution}"
        );
    }

    #[test]
    fn schleswig_holstein_orthophoto_is_reused_while_the_flight_is_unchanged() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        let getmaps = |fetcher: &MapFetcher| {
            fetcher
                .log
                .borrow()
                .iter()
                .filter(|u| u.contains("WMS_SH_DOP20col_OpenGBD") && u.contains("REQUEST=GetMap"))
                .count()
        };
        fetch(dir.path(), &fetcher, &cache);
        assert_eq!(getmaps(&fetcher), 1);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(getmaps(&fetcher), 1);
        assert!(
            messages
                .iter()
                .any(|m| m == "orthophoto unchanged (flight 17.03.2025)"),
            "{messages:?}"
        );
    }

    #[test]
    fn offline_fetch_keeps_the_schleswig_holstein_record_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = norderstedt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let earlier = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        for record in [project.terrain.as_mut(), project.surface.as_mut()] {
            record.unwrap().fetched = earlier;
        }
        project.save(dir.path()).unwrap();
        let project = fetch_project(
            dir.path(),
            &MapFetcher::default(),
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.surface.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2022-03-10"));
    }

    #[test]
    fn hamburg_to_schleswig_holstein_drops_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let before = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(before.provider, Some(providers::LGV));
        assert!(before.terrain.is_some() && dir.path().join(SURFACE_RELPATH).exists());
        let project = set_map_area(dir.path(), &norderstedt_area())
            .unwrap()
            .project;
        assert_eq!(project.crs(), crate::crs::Crs::Utm32, "the same zone");
        assert_eq!(project.provider, Some(providers::LVERM_GEO_SH));
        assert!(project.terrain.is_none() && project.surface.is_none());
        assert!(project.orthophoto.is_none() && project.buildings.is_none());
        assert!(!dir.path().join(TERRAIN_RELPATH).exists());
        assert!(!dir.path().join(SURFACE_RELPATH).exists());
        assert!(!dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
    }

    #[test]
    fn hessen_attribution() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        let year = chrono::Local::now().year();
        assert!(
            attribution.contains(&format!(
                "Geobasisdaten © Hessische Verwaltung für Bodenmanagement und Geoinformation (HVBG) {year}, dl-de/zero-2-0, verändert"
            )),
            "{attribution}"
        );
        assert!(
            !attribution.contains("LVermGeo") && !attribution.contains("GeoBasis-DE/LGB"),
            "{attribution}"
        );
    }

    fn hessen_getmap_requests(fetcher: &MapFetcher) -> usize {
        fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.contains("ogc-free-images.ows") && u.contains("REQUEST=GetMap"))
            .count()
    }

    #[test]
    fn hessen_orthophoto_is_reused_while_the_flight_is_unchanged() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        assert_eq!(hessen_getmap_requests(&fetcher), 1);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(hessen_getmap_requests(&fetcher), 1);
        assert!(
            messages
                .iter()
                .any(|m| m == "orthophoto unchanged (flight 19.08.2025)"),
            "{messages:?}"
        );
        // A new flight is downloaded again.
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
                freemapper_adapters_de::hvbg::WMS.url
            ),
            b"bildflug = '02-06-2026'\n".to_vec(),
        );
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(hessen_getmap_requests(&fetcher), 2);
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("02.06.2026")
        );
    }

    #[test]
    fn offline_fetch_keeps_the_hvbg_record_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = frankfurt_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let earlier = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        for record in [project.terrain.as_mut(), project.surface.as_mut()] {
            record.unwrap().fetched = earlier;
        }
        project.save(dir.path()).unwrap();
        let project = fetch_project(
            dir.path(),
            &MapFetcher::default(),
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.surface.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2023-02-28"));
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("19.08.2025")
        );
        assert!(dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
    }

    #[test]
    fn provider_change_to_and_from_hesse_drops_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        assert!(dir.path().join(TERRAIN_RELPATH).exists());
        let project = set_map_area(dir.path(), &frankfurt_area()).unwrap().project;
        assert_eq!(project.provider, Some(providers::HVBG));
        assert!(project.terrain.is_none() && project.orthophoto.is_none());
        assert!(project.buildings.is_none());
        assert!(!dir.path().join(TERRAIN_RELPATH).exists());
        assert!(!dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());

        crate::fetch::test_support::serve_synthetic_hessen(&fetcher, &project.bbox().unwrap());
        fetch(dir.path(), &fetcher, &cache);
        let before = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(before.provider, Some(providers::HVBG));
        assert!(before.terrain.is_some() && dir.path().join(SURFACE_RELPATH).exists());
        let project = set_map_area(dir.path(), &eppendorf_area()).unwrap().project;
        assert_eq!(project.provider, Some(providers::LGV));
        assert!(project.terrain.is_none() && project.surface.is_none());
        assert!(project.orthophoto.is_none() && project.buildings.is_none());
        assert!(!dir.path().join(TERRAIN_RELPATH).exists());
        assert!(!dir.path().join(SURFACE_RELPATH).exists());
        assert!(!dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
    }

    #[test]
    fn provider_change_in_a_zone_drops_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let before = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(before.provider, Some(providers::LVERM_GEO));
        assert!(before.terrain.is_some());
        let saved = set_map_area(dir.path(), &eppendorf_area()).unwrap();
        assert!(saved.provider_changed && !saved.zone_changed, "{saved:?}");
        let project = saved.project;
        assert_eq!(project.crs(), crate::crs::Crs::Utm32, "the same zone");
        assert_eq!(project.provider, Some(providers::LGV));
        assert!(project.terrain.is_none() && project.orthophoto.is_none());
        assert!(project.buildings.is_none());
        assert!(!dir.path().join(TERRAIN_RELPATH).exists());
    }

    #[test]
    fn older_saxony_anhalt_project_moved_to_hamburg_drops_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        // Saved before projects recorded their provider.
        let mut older = ProjectFile::load(dir.path()).unwrap();
        older.provider = None;
        older.save(dir.path()).unwrap();
        let project = set_map_area(dir.path(), &eppendorf_area()).unwrap().project;
        assert!(project.terrain.is_none() && project.surface.is_none());
        assert!(!dir.path().join(SURFACE_RELPATH).exists());
    }

    #[test]
    fn provider_drop_is_saved_before_the_fetch() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = halle_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        // The map area edited by hand into Hamburg.
        let mut moved = ProjectFile::load(dir.path()).unwrap();
        moved.map_area = eppendorf_area().to_geojson_value();
        moved.save(dir.path()).unwrap();
        // Offline nothing of Hamburg is cached: the fetch fails after the drop.
        assert!(
            fetch_project(
                dir.path(),
                &MapFetcher::default(),
                &cache,
                FetchMode::Offline,
                &mut |_| {}
            )
            .is_err()
        );
        let after = ProjectFile::load(dir.path()).unwrap();
        assert!(after.terrain.is_none() && after.orthophoto.is_none());
    }

    #[test]
    fn offline_fetch_keeps_the_lgv_record_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let earlier = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        for record in [project.terrain.as_mut(), project.surface.as_mut()] {
            record.unwrap().fetched = earlier;
        }
        project.save(dir.path()).unwrap();
        let project = fetch_project(
            dir.path(),
            &MapFetcher::default(),
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.unwrap().fetched, earlier);
        assert_eq!(project.surface.unwrap().fetched, earlier);
    }

    /// The fetch for the check of an adapter brings what the services of the adapters deliver
    /// and leaves the OSM extract alone.
    #[test]
    fn the_sources_of_a_project_come_without_the_osm_extract() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        let project =
            fetch_project_sources(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {})
                .unwrap();
        assert!(project.orthophoto.is_some() && project.terrain.is_some());
        assert!(project.buildings.is_some() && project.land_use.is_some());
        assert!(project.osm.is_none());
        assert!(!dir.path().join(OSM_CANDIDATES_RELPATH).exists());
        let asked = fetcher.log.borrow();
        assert!(!asked.is_empty());
        assert!(
            asked.iter().all(|url| !url.contains("geofabrik")),
            "{asked:?}"
        );
        // The same project fetched whole reads the extract.
        drop(asked);
        assert!(fetch(dir.path(), &fetcher, &cache).0.osm.is_some());
    }

    #[test]
    fn brandenburg_project_stays_25833() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.crs(), crate::crs::Crs::Utm33);
        assert_eq!(project.bbox().unwrap(), project.region_bbox().unwrap());
    }

    #[test]
    fn moving_across_the_zone_line_drops_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let before = ProjectFile::load(dir.path()).unwrap();
        assert!(!before.tiles.is_empty() && before.buildings.is_some() && before.osm.is_some());
        let project = set_map_area(dir.path(), &latina_area()).unwrap().project;
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert!(project.tiles.is_empty() && project.ndsm_tiles.is_empty());
        assert!(project.buildings.is_none() && project.land_use.is_none());
        assert!(project.osm.is_none() && project.orthophoto.is_none());
        for relpath in [BUILDINGS_RELPATH, LAND_USE_RELPATH, OSM_CANDIDATES_RELPATH] {
            assert!(
                !dir.path().join(relpath).exists(),
                "{relpath} of the old zone"
            );
        }
        // Moving within a zone keeps them (they are checked against the new area on fetch).
        let back = set_map_area(dir.path(), &fixture_area()).unwrap().project;
        assert_eq!(back.crs(), crate::crs::Crs::Utm33);
    }

    /// A schoolyard project at the Innerstaedtisches Gymnasium in Rostock, served with
    /// synthetic MV data.
    fn rostock_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            &rostock_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_mecklenburg_vorpommern(
            fetcher,
            &project.bbox().unwrap(),
        );
        (dir, cache_dir, cache)
    }

    #[test]
    fn fixed_clock_dates_the_records() {
        // A day that is never today, so the test cannot pass by reading the system clock.
        let at = NaiveDate::from_ymd_opt(2020, 1, 2)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        crate::clock::with_fixed(at, || fetch(dir.path(), &fetcher, &cache));
        let stored = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let fetched: Vec<&str> = stored
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("fetched = "))
            .collect();
        assert!(fetched.len() >= 3, "{stored}");
        assert!(
            fetched
                .iter()
                .all(|line| *line == "fetched = \"2020-01-02\""),
            "{fetched:?}"
        );
    }

    /// The project file must be the same bytes on every system. A projected coordinate differs
    /// in its last digits with the maths library, so the areas of the records are stored on a
    /// grid, and a record still covers the area it was fetched for.
    #[test]
    fn stored_areas_are_on_a_grid() {
        use freemapper_adapter_api::records::{STORED_METRE, stored_bbox_covers};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        let bbox = project.bbox().unwrap();
        let gridded = |value: f64, step: f64| (on_grid(value, step) - value).abs() < step / 1e3;
        let wms = project.orthophoto.clone().unwrap();
        let terrain = project.terrain.clone().unwrap();
        let surface = project.surface.clone().unwrap();
        for stored in [wms.bbox, terrain.bbox, surface.bbox] {
            assert!(
                stored.iter().all(|v| gridded(*v, STORED_METRE)),
                "{stored:?}"
            );
        }
        assert!(wms.covers(&bbox) && terrain.covers(&bbox) && surface.covers(&bbox));
        let osm = project.osm.clone().unwrap();
        assert!(
            osm.area.iter().all(|v| gridded(*v, STORED_DEGREE)),
            "{:?}",
            osm.area
        );
        assert!(osm.covers(&project.area().unwrap().geo_box(project.buffer_m)));
        // The file shows no more digits than the grid has.
        assert_eq!(
            on_grid(5_816_416.924_000_4, STORED_METRE).to_string(),
            "5816416.924"
        );
        assert_eq!(
            on_grid(13.384_737_621, STORED_DEGREE).to_string(),
            "13.38473762"
        );
        // A record written before the grid, with every digit of the projection, still covers.
        let exact = [bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n];
        assert!(stored_bbox_covers(exact, &bbox));
        // One that ends a centimetre short does not.
        let short = [bbox.min_e + 0.01, bbox.min_n, bbox.max_e, bbox.max_n];
        assert!(!stored_bbox_covers(short, &bbox));
    }

    #[test]
    fn mv_project_fetches_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm33);
        assert_eq!(project.provider, Some(providers::LAIV_MV));
        assert!(project.tiles.is_empty());
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("14.08.2024")
        );
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2024-03-01"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2024-08-01"));
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::MECKLENBURG_VORPOMMERN]
        );
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Mecklenburg-Vorpommern from 2026-11-06"),
            "{messages:?}"
        );
        assert!(
            !messages.iter().any(|m| m.starts_with("warning")),
            "{messages:?}"
        );
    }

    #[test]
    fn mv_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        // DOM1 (terrain + 12 m) minus DGM1.
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    #[test]
    fn mv_contours_name_the_mv_terrain_model() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        // One contour line through the map area, whatever the synthetic terrain gives.
        let p = |de: f64| {
            let c = (312_157.0 + de, 5_996_317.0 + 10.0);
            (c.0, c.1)
        };
        let line = crate::derive::contours::ContourLine {
            height: 10.0,
            points: vec![p(-40.0), p(40.0)],
        };
        std::fs::write(
            dir.path().join(CONTOURS_RELPATH),
            crate::derive::contours::contours_to_geojson(&[line], None),
        )
        .unwrap();
        export_starter_project(dir.path(), true).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(
            candidates.contains(r#"<t k="freemapper:source">laiv-mv-dgm1</t>"#),
            "the contours come from the LAiV M-V DGM1"
        );
        assert!(!candidates.contains("lgb-dgm1"));
    }

    #[test]
    fn mv_attribution() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(
            attribution.contains("©GeoBasis-DE/MV/CC BY 4.0 (Quelle verändert)"),
            "{attribution}"
        );
        assert!(
            attribution.contains("https://creativecommons.org/licenses/by/4.0/"),
            "{attribution}"
        );
        assert!(
            !attribution.contains("LVermGeo SH") && !attribution.contains("GeoBasis-DE/LGB"),
            "{attribution}"
        );
    }

    #[test]
    fn mv_credit_and_licence_link_are_not_repeated_across_the_sh_border() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        let (mut project, _) = fetch(dir.path(), &fetcher, &cache);
        // Objects of both states were fetched (a map at the Luebeck bay).
        project.buildings.as_mut().unwrap().regions =
            vec![regions::SCHLESWIG_HOLSTEIN, regions::MECKLENBURG_VORPOMMERN];
        let lines = attribution_lines(&project, &[]);
        assert!(lines.iter().any(|l| l == MV_ATTRIBUTION), "{lines:?}");
        assert!(lines.iter().any(|l| l == SH_ATTRIBUTION), "{lines:?}");
        let links = lines
            .iter()
            .filter(|l| l.contains("creativecommons.org"))
            .count();
        assert_eq!(links, 1, "{lines:?}");
    }

    #[test]
    fn offline_without_a_tile_list_keeps_the_stored_mv_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        // A cache that lost the portal's tile lists.
        let empty_dir = tempfile::tempdir().unwrap();
        let empty = Cache::new(empty_dir.path().to_path_buf());
        let project = fetch_project(
            dir.path(),
            &MapFetcher::default(),
            &empty,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2024-03-01"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2024-08-01"));
    }

    #[test]
    fn mv_ndsm_clamps_a_surface_below_the_terrain() {
        // The nDSM is transparent below 0.3 m: the PNG shows the clamp as the colour of 0.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let mut surface = read_float_raster(&dir.path().join(TERRAIN_RELPATH)).unwrap();
        surface.data.iter_mut().for_each(|z| *z -= 5.0);
        freemapper_sources::float_tiff::write_float_raster(
            &surface,
            dir.path(),
            &dir.path().join(SURFACE_RELPATH),
            "test",
        )
        .unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(0.0));
    }

    #[test]
    fn mv_to_brandenburg_drops_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let before = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(before.provider, Some(providers::LAIV_MV));
        assert!(before.terrain.is_some() && dir.path().join(SURFACE_RELPATH).exists());
        let project = set_map_area(dir.path(), &fixture_area()).unwrap().project;
        assert_eq!(project.crs(), crate::crs::Crs::Utm33, "the same zone");
        assert_eq!(project.provider, Some(providers::LGB));
        assert!(project.terrain.is_none() && project.surface.is_none());
        assert!(project.orthophoto.is_none() && project.buildings.is_none());
        for relpath in [TERRAIN_RELPATH, SURFACE_RELPATH, WMS_ORTHOPHOTO_RELPATH] {
            assert!(!dir.path().join(relpath).exists(), "{relpath} of MV");
        }
    }

    #[test]
    fn mv_orthophoto_is_reused_while_the_flight_is_unchanged() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        let getcoverages = |fetcher: &MapFetcher| {
            fetcher
                .log
                .borrow()
                .iter()
                .filter(|u| u.contains("inspire_oi_dop_wcs") && u.contains("GetCoverage"))
                .count()
        };
        fetch(dir.path(), &fetcher, &cache);
        let first = getcoverages(&fetcher);
        assert!(first >= 1);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(getcoverages(&fetcher), first);
        assert!(
            messages
                .iter()
                .any(|m| m == "orthophoto unchanged (flight 14.08.2024)"),
            "{messages:?}"
        );
    }

    #[test]
    fn mv_orthophoto_without_any_flight_date_is_reused() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        // The portal lists no dop20 tile for the centre: no flight date, now or later.
        fetcher.insert_prefix(
            &format!(
                "{}?type[]=dop20&bbox=",
                freemapper_adapters_de::laiv_mv::OVERVIEW
            ),
            freemapper_adapters_de::laiv_mv::test_support::dop20_overview_answer(&[], "2024-08-14"),
        );
        let getcoverages = |fetcher: &MapFetcher| {
            fetcher
                .log
                .borrow()
                .iter()
                .filter(|u| u.contains("inspire_oi_dop_wcs") && u.contains("GetCoverage"))
                .count()
        };
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.orthophoto.as_ref().unwrap().flight, None);
        let first = getcoverages(&fetcher);
        assert!(first >= 1);
        let age = |days: i64| {
            let mut project = ProjectFile::load(dir.path()).unwrap();
            project.orthophoto.as_mut().unwrap().fetched =
                chrono::Local::now().date_naive() - chrono::Duration::days(days);
            project.save(dir.path()).unwrap();
        };
        // 29 days old: reused.
        age(29);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(getcoverages(&fetcher), first, "{messages:?}");
        assert!(
            messages.iter().any(|m| m == "orthophoto unchanged"),
            "{messages:?}"
        );
        // 31 days old: fetched again.
        age(31);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(getcoverages(&fetcher) > first, "{messages:?}");
    }

    #[test]
    fn offline_fetch_keeps_the_mv_record_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let earlier = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        for record in [project.terrain.as_mut(), project.surface.as_mut()] {
            record.unwrap().fetched = earlier;
        }
        project.save(dir.path()).unwrap();
        let project = fetch_project(
            dir.path(),
            &MapFetcher::default(),
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.surface.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2024-03-01"));
    }

    #[test]
    fn mv_border_map_masks_the_brandenburg_side() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // Brüssow: the MV tile row N 5918 exists, the row N 5916 (Brandenburg) does not. The
        // centre lies 100 m inside MV; the box reaches south into Brandenburg.
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 437_000.0 + e,
                northing: 5_918_700.0 + n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-100.0, -800.0),
            corner(100.0, -800.0),
            corner(100.0, 800.0),
            corner(-100.0, 800.0),
            corner(-100.0, -800.0),
        ];
        let area = MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        let bbox = project.bbox().unwrap();
        crate::fetch::test_support::serve_synthetic_mecklenburg_vorpommern(&fetcher, &bbox);
        // The Brandenburg side: one building, no land use, the Brandenburg OSM extract. Geofabrik's
        // extracts overlap at the border: both hold the same hydrants, one on each side.
        let bb_building = crate::sources::alkis::test_support::building_feature(
            "DEBBAL0100000001",
            "Gebäude",
            "Wohnhaus",
            [436_950.0, 5_917_950.0, 10.0],
        );
        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            crate::sources::alkis::test_support::page(&[bb_building], None),
        );
        let at = |n: f64| {
            crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 437_000.0,
                northing: n,
            })
            .unwrap()
        };
        let (north, south) = (at(5_919_000.0), at(5_918_100.0));
        let hydrant: &[(&str, &str)] = &[("emergency", "fire_hydrant")];
        let pbf = crate::fetch::test_support::osm_pbf(&[
            (101, north.lat, north.lon, hydrant),
            (102, south.lat, south.lon, hydrant),
        ]);
        fetcher.insert_prefix(
            crate::sources::alkis::LAND_USE_ENDPOINT,
            crate::sources::alkis::test_support::page(&[], None),
        );
        fetcher.insert(
            crate::sources::osm::STATE_URL,
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        for extract in [
            crate::sources::osm::extract_of("brandenburg", 0),
            crate::sources::osm::extract_of("mecklenburgvorpommern", 0),
        ] {
            fetcher.insert(&extract.url(), pbf.clone());
        }
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        // Both states' ALKIS, each OSM extract once, nothing twice.
        assert_eq!(
            project.buildings.as_ref().unwrap().regions,
            [regions::BRANDENBURG, regions::MECKLENBURG_VORPOMMERN]
        );
        for extract in ["Brandenburg", "Mecklenburg-Vorpommern"] {
            let line = format!("reading OSM extract {extract} from 2026-11-06");
            assert_eq!(
                messages.iter().filter(|m| **m == line).count(),
                1,
                "{messages:?}"
            );
        }
        let buildings = stored_buildings(dir.path()).unwrap();
        let oids: Vec<&str> = buildings.iter().map(|b| b.oid.as_str()).collect();
        assert!(oids.iter().any(|o| o.starts_with("DEBB")), "{oids:?}");
        assert!(oids.iter().any(|o| o.starts_with("DEMV")), "{oids:?}");
        let unique: std::collections::HashSet<&&str> = oids.iter().collect();
        assert_eq!(unique.len(), oids.len(), "no duplicates: {oids:?}");
        let text = std::fs::read_to_string(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
        let ids: Vec<String> = crate::sources::osm::features_from_geojson(&text)
            .unwrap()
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, ["node/101", "node/102"]);
        assert_eq!(project.osm.as_ref().unwrap().count, 2);
        // The rasters come from the centre's provider (MV).
        assert_eq!(project.provider, Some(providers::LAIV_MV));
        assert!(project.orthophoto.is_some() && project.terrain.is_some());
        assert!(
            messages.iter().any(|m| m.starts_with(
                "the map area reaches beyond the state border; beyond it the templates are empty wherever the LAiV M-V orthophoto and height models end"
            )),
            "{messages:?}"
        );
        for relpath in [TERRAIN_RELPATH, SURFACE_RELPATH] {
            let raster = read_float_raster(&dir.path().join(relpath)).unwrap();
            let (w, h) = (raster.grid.width, raster.grid.height);
            // North (MV) is a height, the Brandenburg side NaN: no cliff to zero.
            assert!(raster.get(w / 2, 5).is_finite(), "{relpath} north");
            assert!(raster.get(w / 2, h - 5).is_nan(), "{relpath} south");
            assert!(
                !(0..h).any(|y| raster.get(w / 2, y) == 0.0),
                "{relpath}: no zero cells"
            );
        }
    }

    #[test]
    fn brandenburg_to_mv_drops_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let before = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(before.provider, Some(providers::LGB));
        assert!(!before.tiles.is_empty() && before.buildings.is_some() && before.osm.is_some());
        let project = set_map_area(dir.path(), &rostock_area()).unwrap().project;
        assert_eq!(project.crs(), crate::crs::Crs::Utm33, "the same zone");
        assert_eq!(project.provider, Some(providers::LAIV_MV));
        assert!(project.tiles.is_empty() && project.ndsm_tiles.is_empty());
        assert!(project.buildings.is_none() && project.land_use.is_none());
        assert!(project.osm.is_none() && project.orthophoto.is_none());
        for relpath in [BUILDINGS_RELPATH, LAND_USE_RELPATH, OSM_CANDIDATES_RELPATH] {
            assert!(
                !dir.path().join(relpath).exists(),
                "{relpath} of Brandenburg"
            );
        }
    }

    #[test]
    fn init_accepts_saxony_and_its_east_edge() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        // Dresden, and Görlitz north (east of E 500 km, outside the old LGB box).
        for (name, lon, lat) in [("dresden", 13.818, 51.043), ("goerlitz", 15.0, 51.22)] {
            let area = MapArea::from_geojson(&format!(
                r#"{{"type":"Polygon","coordinates":[[[{lon},{lat}],[{},{lat}],[{},{}],[{lon},{}],[{lon},{lat}]]]}}"#,
                lon + 0.002,
                lon + 0.002,
                lat + 0.002,
                lat + 0.002
            ))
            .unwrap();
            init_project(
                &dir.path().join(name),
                &area,
                MapKind::Sprint,
                None,
                false,
                date,
                None,
            )
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    #[test]
    fn set_map_area_refuses_too_large() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        init_project(
            dir.path(),
            &fixture_area(),
            MapKind::Sprint,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        let before = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let huge = MapArea::from_geojson(
            r#"{"type":"Polygon","coordinates":[[[13.7,52.5],[13.9,52.5],[13.9,52.6],[13.7,52.6],[13.7,52.5]]]}"#,
        )
        .unwrap();
        let err = set_map_area(dir.path(), &huge).unwrap_err();
        assert!(matches!(err, ProjectError::AreaTooLarge { .. }), "{err:?}");
        let after = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert_eq!(before, after);
        assert!(set_map_area(tempfile::tempdir().unwrap().path(), &fixture_area()).is_err());
    }
    use crate::fetch::test_support::{MapFetcher, serve_synthetic_tile};

    #[test]
    fn map_kind_defaults() {
        assert_eq!(MapKind::Schoolyard.default_scale(), 1000);
        assert_eq!(MapKind::Sprint.default_scale(), 4000);
        assert_eq!(MapKind::Schoolyard.default_buffer_m(), 20.0);
        assert_eq!(MapKind::Sprint.default_buffer_m(), 50.0);
        assert_eq!(MapKind::Schoolyard.symbol_set(1000).symbol_count(), 195);
        // Sprint: the walkable area (990) after the sheet symbols.
        assert_eq!(MapKind::Sprint.symbol_set(4000).symbol_count(), 190);
    }

    #[test]
    fn slope_black_threshold_per_map_kind() {
        assert_eq!(MapKind::Schoolyard.slope_black_deg(), 15.0);
        assert_eq!(MapKind::Sprint.slope_black_deg(), 30.0);
    }

    #[test]
    fn forest_is_a_kind_with_the_isom_scales() {
        assert_eq!(MapKind::from_name("forest"), Some(MapKind::Forest));
        assert_eq!(MapKind::Forest.default_scale(), 15000);
        assert_eq!(MapKind::Forest.allowed_scales(), [7500, 10000, 15000]);
        assert_eq!(MapKind::Forest.symbol_enlargement(15000), 1.0);
        assert_eq!(MapKind::Forest.symbol_enlargement(10000), 1.5);
        assert_eq!(MapKind::Forest.symbol_enlargement(7500), 2.0);
        assert_eq!(MapKind::Schoolyard.symbol_enlargement(1000), 1.25);
        assert_eq!(MapKind::Sprint.symbol_enlargement(5000), 1.0);
        assert_eq!(MapKind::Forest.contour_interval_m(), 5.0);
        assert_eq!(MapKind::Forest.default_buffer_m(), 100.0);
        assert_eq!(MapKind::Forest.landform_min_height_m(), 1.0);
        let err = MapKind::Forest.check_scale(4000).unwrap_err().to_string();
        assert!(err.contains("1:5000 to 1:25000"), "{err}");
    }

    #[test]
    fn map_kind_sheet_values() {
        assert_eq!(MapKind::Schoolyard.symbol_enlargement(1000), 1.25);
        assert_eq!(MapKind::Sprint.symbol_enlargement(4000), 1.0);
        assert_eq!(MapKind::Schoolyard.contour_interval_m(), 1.0);
        assert_eq!(MapKind::Sprint.contour_interval_m(), 2.0);
        assert_eq!(
            MapKind::Schoolyard.symbol_set(1000).id_for_code("991"),
            Some(191)
        );
        assert_eq!(
            MapKind::Sprint.symbol_set(4000).id_for_code("991"),
            Some(185)
        );
    }

    #[test]
    fn content_is_written_only_when_set() {
        let dir = tempfile::tempdir().unwrap();
        init_project(
            dir.path(),
            &fixture_area(),
            MapKind::Sprint,
            None,
            false,
            NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
            None,
        )
        .unwrap();
        let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(!text.contains("[content]"), "{text}");
        let mut content = ContentSettings::default();
        content.set(
            crate::build::content::Group::Fences,
            Some(crate::build::content::Place::Off),
        );
        let saved = set_content(dir.path(), Some(content.clone())).unwrap();
        assert_eq!(saved.content, Some(content));
        let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(
            text.contains("[content]") && text.contains("fences = \"off\""),
            "{text}"
        );
        assert_eq!(set_content(dir.path(), None).unwrap().content, None);
    }

    fn frame(
        format: crate::paper::PaperFormat,
        orientation: crate::paper::Orientation,
        lon: f64,
        lat: f64,
    ) -> PaperFrame {
        PaperFrame {
            format,
            orientation,
            lon,
            lat,
        }
    }

    #[test]
    fn paper_frames_round_trip_in_the_toml() {
        use crate::paper::{Orientation, PaperFormat};
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let frames = vec![
            frame(PaperFormat::A4, Orientation::Landscape, 13.5, 52.5),
            frame(PaperFormat::A3, Orientation::Portrait, 13.6, 52.6),
        ];
        set_paper_frames(dir.path(), &frames).unwrap();
        let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(text.contains("format = \"A4\""), "{text}");
        assert!(text.contains("orientation = \"landscape\""), "{text}");
        assert!(text.contains("format = \"A3\""), "{text}");
        assert!(text.contains("orientation = \"portrait\""), "{text}");
        assert_eq!(ProjectFile::load(dir.path()).unwrap().paper_frames, frames);
    }

    #[test]
    fn an_older_file_without_paper_frames_loads_empty() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(!text.contains("paper_frames"), "{text}");
        assert!(
            ProjectFile::load(dir.path())
                .unwrap()
                .paper_frames
                .is_empty()
        );
    }

    #[test]
    fn set_paper_frames_rejects_a_non_finite_centre() {
        use crate::paper::{Orientation, PaperFormat};
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let before = std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        for (lon, lat) in [
            (f64::NAN, 52.0),
            (13.0, f64::INFINITY),
            (13.0, 90.5),
            (-180.5, 52.0),
        ] {
            let frames = [frame(PaperFormat::A4, Orientation::Landscape, lon, lat)];
            assert!(
                matches!(
                    set_paper_frames(dir.path(), &frames),
                    Err(ProjectError::InvalidPaperFrameCentre { .. })
                ),
                "{lon} {lat}"
            );
        }
        assert_eq!(
            std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap(),
            before
        );
    }

    #[test]
    fn set_paper_frames_with_an_empty_list_removes_the_key() {
        use crate::paper::{Orientation, PaperFormat};
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let before = std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let one = [frame(PaperFormat::A5, Orientation::Portrait, 13.5, 52.5)];
        set_paper_frames(dir.path(), &one).unwrap();
        let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(text.contains("paper_frames"), "{text}");
        set_paper_frames(dir.path(), &[]).unwrap();
        assert_eq!(
            std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap(),
            before
        );
    }

    #[test]
    fn project_fingerprint_ignores_paper_frames() {
        use crate::paper::{Orientation, PaperFormat};
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        let with_frames = ProjectFile {
            paper_frames: vec![frame(PaperFormat::A4, Orientation::Landscape, 13.5, 52.5)],
            ..project.clone()
        };
        assert_eq!(
            project_fingerprint(&with_frames).unwrap(),
            project_fingerprint(&project).unwrap()
        );
    }

    #[test]
    fn project_file_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let file = ProjectFile {
            sport: Sport::Foot,
            map_kind: MapKind::Schoolyard,
            scale_denominator: 1000,
            declination_date: NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
            buffer_m: 20.0,
            map_area_source_id: Some("way/992423119".to_string()),
            map_area: serde_json::json!({
                "type": "Polygon",
                "coordinates": [[[13.0, 52.0], [13.1, 52.0], [13.1, 52.1], [13.0, 52.0]]]
            }),
            crs: 25833,
            provider: Some(providers::LGB),
            title: Some("Clara-Zetkin-Schule".to_string()),
            contour_interval_m: None,
            map_language: None,
            photo_vegetation: PhotoVegetation::Off,
            steep_slope_deg: None,
            face_slope_deg: None,
            green_thresholds_pct: None,
            open_sources_only: false,
            paper_frames: Vec::new(),
            contours: None,
            tiles: vec![TileRecord {
                product: Product::Dtm,
                tile: "33421-5821".to_string(),
                url: "https://example.org/dgm.zip".to_string(),
                currency: NaiveDate::from_ymd_opt(2023, 5, 4).unwrap(),
                published: NaiveDate::from_ymd_opt(2026, 1, 26).unwrap(),
            }],
            buildings: Some(AlkisRecord {
                datasets: Vec::new(),
                bbox: [421_490.0, 5_821_580.0, 421_737.0, 5_821_897.0],
                fetched: NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
                latest_update: NaiveDate::from_ymd_opt(2023, 5, 4),
                count: 18,
                regions: vec![regions::BRANDENBURG],
            }),
            land_use: Some(AlkisRecord {
                datasets: Vec::new(),
                bbox: [421_490.0, 5_821_580.0, 421_737.0, 5_821_897.0],
                fetched: NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
                latest_update: NaiveDate::from_ymd_opt(2025, 9, 30),
                count: 24,
                regions: Vec::new(),
            }),
            extra_sets: ExtraSets::default(),
            nas_layers: BTreeMap::from([(
                "sonstiges-bauwerk".to_string(),
                AlkisRecord {
                    datasets: Vec::new(),
                    bbox: [421_490.0, 5_821_580.0, 421_737.0, 5_821_897.0],
                    fetched: NaiveDate::from_ymd_opt(2026, 11, 9).unwrap(),
                    latest_update: NaiveDate::from_ymd_opt(2020, 11, 24),
                    count: 4,
                    regions: vec![regions::BRANDENBURG],
                },
            )]),
            tree_layers: BTreeMap::from([(
                "potsdam".to_string(),
                AlkisRecord {
                    datasets: Vec::new(),
                    bbox: [366_200.0, 5_807_100.0, 367_100.0, 5_807_700.0],
                    fetched: NaiveDate::from_ymd_opt(2026, 11, 9).unwrap(),
                    latest_update: NaiveDate::from_ymd_opt(2026, 3, 2),
                    count: 3,
                    regions: vec![regions::BRANDENBURG],
                },
            )]),
            k5: None,
            osm: Some(OsmRecord {
                extract: NaiveDate::from_ymd_opt(2026, 11, 6).unwrap(),
                area: [52.5385, 13.8418, 52.5418, 13.8457],
                count: 7,
                residential: false,
            }),
            orthophoto: Some(WmsRecord {
                flight: Some("19.03. + 07.04.2024".to_string()),
                flight_label: None,
                fetched: NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
                bbox: [415_858.0, 5_655_635.0, 416_089.0, 5_655_854.0],
            }),
            terrain: Some(WcsRecord {
                source: None,
                fetched: NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
                bbox: [706_350.0, 5_706_800.0, 706_550.0, 5_707_000.0],
                date: None,
            }),
            surface: Some(WcsRecord {
                source: None,
                fetched: NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
                bbox: [706_350.0, 5_706_800.0, 706_550.0, 5_707_000.0],
                date: Some("13.05.2024".to_string()),
            }),
            ndsm_tiles: vec![NdsmRecord {
                tile: "33421-5821".to_string(),
                url: "https://example.org/ndom.laz".to_string(),
                published: NaiveDate::from_ymd_opt(2025, 3, 3),
            }],
            point_clouds: vec![PointCloudRecord {
                tile: "33421-5821".to_string(),
                url: "https://example.org/als.zip".to_string(),
                published: NaiveDate::from_ymd_opt(2024, 6, 12),
            }],
            content: Some({
                let mut c = ContentSettings::with_profile(crate::build::content::Profile::Full);
                c.set(
                    crate::build::content::Group::Walls,
                    Some(crate::build::content::Place::Candidates),
                );
                c
            }),
        };
        file.save(dir.path()).unwrap();
        assert!(dir.path().join(PROJECT_FILE_NAME).exists());
        assert_eq!(ProjectFile::load(dir.path()).unwrap(), file);
    }

    fn fixture_area() -> MapArea {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/clara-zetkin-schule.geojson"
        ))
        .unwrap();
        MapArea::from_geojson(&text).unwrap()
    }

    const SCHOOL_TILE: &str = "33421-5821";

    fn school_tile() -> crate::tiles::TileId {
        crate::tiles::TileId::parse(SCHOOL_TILE).unwrap()
    }

    fn school_project(dir: &Path) {
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        init_project(
            dir,
            &fixture_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
    }

    fn fetch(dir: &Path, fetcher: &MapFetcher, cache: &Cache) -> (ProjectFile, Vec<String>) {
        let mut messages = Vec::new();
        let project = fetch_project(dir, fetcher, cache, FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        (project, messages)
    }

    #[test]
    fn project_file_without_tiles_loads() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(PROJECT_FILE_NAME),
            r#"map_kind = "schoolyard"
scale_denominator = 1000
declination_date = "2026-11-07"
buffer_m = 20.0
map_area_source_id = "way/992423119"

[map_area]
type = "Polygon"
coordinates = [[[13.0, 52.0], [13.1, 52.0], [13.1, 52.1], [13.0, 52.0]]]
"#,
        )
        .unwrap();
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.tiles, []);
        assert_eq!(project.title, None);
        assert_eq!(project.buildings, None);
        assert_eq!(
            project.crs(),
            crate::crs::Crs::Utm33,
            "older projects are 25833"
        );
    }

    #[test]
    fn fetch_records_tiles() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");

        fetch(dir.path(), &fetcher, &cache);
        let tiles = ProjectFile::load(dir.path()).unwrap().tiles;
        assert_eq!(tiles.len(), 2);
        for (record, product) in tiles.iter().zip([Product::Orthophoto, Product::Dtm]) {
            assert_eq!(record.product, product);
            assert_eq!(record.tile, SCHOOL_TILE);
            assert_eq!(record.url, product.tile_url(school_tile()));
            assert_eq!(record.currency.to_string(), "2018-11-27");
            assert_eq!(record.published.to_string(), "2026-01-26");
        }
    }

    #[test]
    fn fetch_warns_on_upstream_change() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let (_, first) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !first.iter().any(|m| m.contains("changed upstream")),
            "{first:?}"
        );

        serve_synthetic_tile(&fetcher, school_tile(), "2026-06-01");
        let (_, second) = fetch(dir.path(), &fetcher, &cache);
        let warnings: Vec<_> = second
            .iter()
            .filter(|m| m.contains("changed upstream"))
            .collect();
        assert_eq!(warnings.len(), 2, "{second:?}");
        assert!(
            warnings[0].contains("2026-01-26 → 2026-06-01"),
            "{warnings:?}"
        );
    }

    #[test]
    fn derive_writes_three_templates() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetch(dir.path(), &fetcher, &cache);

        let written = derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let templates = dir.path().join("templates");
        assert_eq!(
            written,
            [
                templates.join("orthophoto.jpg"),
                templates.join("hillshade.png"),
                templates.join("slope.png"),
                templates.join("relief.png"),
                dir.path().join("data/contours.geojson"),
                dir.path().join("data/landforms.geojson"),
                dir.path().join(VEGETATION_RELPATH)
            ]
        );
        for file in ["orthophoto.jgw", "hillshade.pgw", "slope.pgw", "relief.pgw"] {
            assert!(templates.join(file).exists(), "{file} missing");
        }
    }

    /// The Carl-Zeiss-Gymnasium in Jena, in Thuringia.
    fn jena_project(dir: &Path, kind: MapKind) {
        let area = MapArea::from_geojson(
            r#"{"type":"Polygon","coordinates":[[[11.6075,50.9519],[11.6107,50.9519],[11.6107,50.9543],[11.6075,50.9543],[11.6075,50.9519]]]}"#,
        )
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        init_project(dir, &area, kind, None, false, date, None).unwrap();
    }

    /// What an earlier derive wrote of the heights goes when the region has none, and the stored
    /// interval of the contours with it.
    #[test]
    fn derive_without_terrain_removes_what_needs_heights() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.contours = Some(ContourRecord { interval_m: 5.0 });
        project.save(dir.path()).unwrap();
        let old = [
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            RELIEF_RELPATH,
            CONTOURS_RELPATH,
            LANDFORMS_RELPATH,
            VEGETATION_RELPATH,
            NDSM_RELPATH,
            TREE_COVER_RELPATH,
            TERRAIN_MOSAIC_RELPATH,
        ];
        for relpath in old {
            let path = dir.path().join(relpath);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"old").unwrap();
        }
        let sidecar = dir.path().join(NDSM_RELPATH).with_extension("pgw");
        std::fs::write(&sidecar, b"old").unwrap();
        let mut notes = Vec::new();
        let photo = dir.path().join(ORTHOPHOTO_RELPATH);
        let written =
            derive_without_terrain(&mut project, dir.path(), Some(photo.clone()), &mut |n| {
                notes.push(n.to_string())
            })
            .unwrap();
        assert_eq!(written, [photo]);
        for relpath in old {
            assert!(!dir.path().join(relpath).exists(), "{relpath}");
        }
        assert!(!sidecar.exists());
        assert!(
            notes.iter().any(|n| n.contains("no terrain model yet")),
            "{notes:?}"
        );
        assert_eq!(ProjectFile::load(dir.path()).unwrap().contours, None);
        // No orthophoto, no template.
        assert!(
            derive_without_terrain(&mut project, dir.path(), None, &mut |_| {})
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_region_with_osm_only_derives_nothing_and_no_forest_map() {
        let error = derive_without_rasters(MapKind::Forest).unwrap_err();
        assert!(matches!(error, ProjectError::TerrainRequired), "{error}");
        for kind in [MapKind::Sprint, MapKind::Schoolyard] {
            assert!(derive_without_rasters(kind).unwrap().is_empty());
        }
    }

    #[test]
    fn a_wider_contour_interval_is_said_only_where_the_terrain_chose_it() {
        assert!(says_contours_are_steep(false, None, 10.0, 5.0));
        assert!(!says_contours_are_steep(false, None, 5.0, 5.0));
        assert!(!says_contours_are_steep(false, None, 2.5, 5.0));
        assert!(!says_contours_are_steep(true, None, 10.0, 5.0));
        assert!(!says_contours_are_steep(false, Some(10.0), 10.0, 5.0));
        assert!(!says_contours_are_steep(true, Some(10.0), 10.0, 5.0));
    }

    #[test]
    fn landforms_are_sought_in_fine_terrain_and_not_in_coarse_terrain() {
        let dir = tempfile::tempdir().unwrap();
        jena_project(dir.path(), MapKind::Forest);
        let project = ProjectFile::load(dir.path()).unwrap();
        let scale = SymbolScale::new(project.map_kind, project.scale_denominator);
        // A knoll of 5 m in the middle of a flat square of 101 cells.
        let knoll = |pixel_size: f64| {
            let grid = GridSpec {
                west: 0.0,
                north: 101.0 * pixel_size,
                pixel_size,
                width: 101,
                height: 101,
            };
            let mut dtm = Raster::filled(grid, 0.0_f32);
            for y in 0..101 {
                for x in 0..101 {
                    let from_middle = (f64::from(x) - 50.0).hypot(f64::from(y) - 50.0);
                    dtm.set(x, y, (5.0 - from_middle * 0.5).max(0.0) as f32);
                }
            }
            dtm
        };
        assert!(!landform_candidates(&project, &knoll(1.0), scale).is_empty());
        assert!(landform_candidates(&project, &knoll(50.0), scale).is_empty());
        assert!(shows_landforms(49.9));
        assert!(!shows_landforms(50.0));
    }

    /// A project that has the orthophoto and no terrain model is fetched: derive does not say
    /// "not fetched" for it.
    #[test]
    fn derive_before_fetch_still_fails_without_any_raster() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        jena_project(dir.path(), MapKind::Sprint);
        let error = derive_project(dir.path(), &cache, &mut |_| {}).unwrap_err();
        assert!(matches!(error, ProjectError::NotFetched), "{error}");
    }

    /// The union of the candidate layer files of `dir`, as one text: what
    /// `templates/candidates.omap` held before the layers (ADR 0156).
    fn candidates_text(dir: &Path) -> String {
        CandidateLayer::ALL
            .iter()
            .map(|layer| std::fs::read_to_string(dir.join(layer.relpath())).unwrap())
            .collect()
    }

    /// The relative paths of the candidate layer files, in the order of the map's template list.
    fn candidate_layer_files() -> Vec<String> {
        CandidateLayer::ALL
            .iter()
            .map(|layer| layer.relpath().to_string())
            .collect()
    }

    fn templates_of(map: &str) -> Vec<String> {
        map.match_indices("<template type=")
            .map(|(i, _)| {
                let rel = i + map[i..].find("relpath=\"").unwrap() + "relpath=\"".len();
                map[rel..rel + map[rel..].find('"').unwrap()].to_string()
            })
            .collect()
    }

    #[test]
    fn export_without_rasters_has_only_candidates() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let map_path = export_starter_project(dir.path(), false).unwrap();
        // Every layer is written, also with nothing but the outline in it.
        for layer in CandidateLayer::ALL {
            assert!(dir.path().join(layer.relpath()).exists(), "{layer:?}");
        }
        let map = std::fs::read_to_string(map_path).unwrap();
        assert_eq!(templates_of(&map), candidate_layer_files());
        assert!(map.contains(r#"first_front_template="0""#));
        assert!(!map.contains("GeoBasis-DE/LGB"));
    }

    #[test]
    fn export_after_derive_references_images() {
        let dir = tempfile::tempdir().unwrap();
        let project_dir = dir.path().join("school");
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(&project_dir);
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetch(&project_dir, &fetcher, &cache);
        derive_project(&project_dir, &cache, &mut |_| {}).unwrap();

        let map_path = export_starter_project(&project_dir, false).unwrap();
        let map = std::fs::read_to_string(map_path).unwrap();
        let mut expected: Vec<String> = [
            "templates/orthophoto.jpg",
            "templates/hillshade.png",
            "templates/slope.png",
            "templates/relief.png",
        ]
        .map(String::from)
        .to_vec();
        expected.extend(candidate_layer_files());
        assert_eq!(templates_of(&map), expected);
        assert!(map.contains(r#"first_front_template="4""#), "{map}");
        // The raster templates as before; the candidate layers after them, hidden, at 0.7.
        assert!(
            map.contains(r#"<ref template="0" visible="true" opacity="1"/>"#),
            "{map}"
        );
        for i in 4..11 {
            assert!(
                map.contains(&format!(
                    r#"<ref template="{i}" visible="false" opacity="0.7"/>"#
                )),
                "{i}: {map}"
            );
        }
        assert!(map.contains(r#"type="TemplateImage""#));
        let lgb = "© GeoBasis-DE/LGB 2026, dl-de/by-2-0, Daten geändert";
        assert!(map.contains(lgb));
        let attribution = std::fs::read_to_string(project_dir.join("ATTRIBUTION.txt")).unwrap();
        assert!(
            attribution.contains(lgb) && attribution.contains("OpenStreetMap"),
            "{attribution}"
        );
    }

    fn run(dir: &Path, fetcher: &MapFetcher, cache: &Cache, force: bool) -> RunOutcome {
        run_project(dir, fetcher, cache, FetchMode::Online, force, &mut |_| {}).unwrap()
    }

    #[test]
    fn run_writes_map_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");

        let outcome = run(dir.path(), &fetcher, &cache, false);
        assert_eq!(
            outcome.templates.len(),
            7,
            "four images, the contours, the landforms and the vegetation"
        );
        assert_eq!(outcome.map, MapOutcome::Written(map_path(dir.path())));
    }

    /// Every file below `dir` whose name says it is a partial file.
    fn part_files(dir: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut open = vec![dir.to_path_buf()];
        while let Some(folder) = open.pop() {
            for entry in std::fs::read_dir(folder).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    open.push(path);
                } else if path.to_string_lossy().contains(".part") {
                    found.push(path);
                }
            }
        }
        found
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn cancel_before_fetch_returns_cancelled_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let before = names_in(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let error = run_project_cancellable(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Online,
            false,
            &mut |_| {},
            &|| true,
        )
        .unwrap_err();
        assert!(matches!(error, ProjectError::Cancelled), "{error}");
        assert_eq!(error.to_string(), "cancelled");
        assert_eq!(fetcher.calls.get(), 0, "no request after the flag is set");
        assert_eq!(names_in(dir.path()), before);
        assert!(names_in(cache_dir.path()).is_empty());
    }

    #[test]
    fn cancel_between_fetch_and_derive_leaves_no_part_files() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let flag = std::cell::Cell::new(false);
        let error = run_project_steps_cancellable(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Online,
            false,
            &mut |_| {},
            &mut |stage| flag.set(flag.get() || stage == RunStage::Derive),
            &|| flag.get(),
        )
        .unwrap_err();
        assert!(matches!(error, ProjectError::Cancelled), "{error}");
        assert!(
            part_files(dir.path()).is_empty(),
            "{:?}",
            part_files(dir.path())
        );
        assert!(part_files(cache_dir.path()).is_empty());
        let project = ProjectFile::load(dir.path()).unwrap();
        assert!(!project.tiles.is_empty(), "the fetch is kept");
        assert!(
            !dir.path().join(ORTHOPHOTO_RELPATH).exists(),
            "derive did not start"
        );
        assert!(!map_path(dir.path()).exists());
    }

    #[test]
    fn cancelled_project_runs_to_the_end_the_next_time() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        // Cancelled after the first request of the fetch, and again while deriving.
        let asked = &fetcher;
        run_project_cancellable(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Online,
            false,
            &mut |_| {},
            &|| asked.calls.get() >= 1,
        )
        .unwrap_err();
        let outcome = run(dir.path(), &fetcher, &cache, false);
        assert_eq!(outcome.map, MapOutcome::Written(map_path(dir.path())));
        assert_eq!(outcome.templates.len(), 7);
        assert!(part_files(dir.path()).is_empty());
    }

    #[test]
    fn cancel_in_the_middle_of_the_fetch_stops_before_the_next_request() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let error = fetch_project_cancellable(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Online,
            &mut |_| {},
            &|| fetcher.calls.get() >= 2,
        )
        .unwrap_err();
        assert!(matches!(error, ProjectError::Cancelled), "{error}");
        assert_eq!(
            fetcher.calls.get(),
            2,
            "the request after the flag is refused"
        );
        assert!(part_files(dir.path()).is_empty());
        assert!(part_files(cache_dir.path()).is_empty());
    }

    #[test]
    fn cancel_between_derive_steps_keeps_finished_templates_whole() {
        let fetcher = MapFetcher::default();
        let (dir, cache_dir, cache) = fetched_school(&fetcher);
        let flag = std::cell::Cell::new(false);
        let error = derive_project_cancellable(
            dir.path(),
            &cache,
            &mut |line| flag.set(flag.get() || line.to_string().contains("hillshade")),
            &|| flag.get(),
        )
        .unwrap_err();
        assert!(matches!(error, ProjectError::Cancelled), "{error}");
        assert!(part_files(dir.path()).is_empty());
        assert!(part_files(cache_dir.path()).is_empty());
        let orthophoto = dir.path().join(ORTHOPHOTO_RELPATH);
        assert!(std::fs::metadata(&orthophoto).unwrap().len() > 0);
        assert!(!dir.path().join(SLOPE_RELPATH).exists());
        // The next derive completes it.
        assert_eq!(
            derive_project(dir.path(), &cache, &mut |_| {})
                .unwrap()
                .len(),
            7
        );
    }

    /// Contours carry no area of their own, so a template written after them has to show that the
    /// derive for a new area did not finish.
    #[test]
    fn contours_of_the_old_area_do_not_reach_the_map_after_a_cancelled_derive() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        // Without the nDSM, the template that is written last.
        project.ndsm_tiles.clear();
        project.save(dir.path()).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m -= 10.0;
        project.save(dir.path()).unwrap();
        for step in [CONTOURS_RELPATH, LANDFORMS_RELPATH] {
            let flag = std::cell::Cell::new(false);
            let error = derive_project_cancellable(
                dir.path(),
                &cache,
                &mut |line| flag.set(flag.get() || line.to_string().contains(step)),
                &|| flag.get(),
            )
            .unwrap_err();
            assert!(matches!(error, ProjectError::Cancelled), "{error}");
            let result = export_starter_project(dir.path(), true);
            assert!(
                matches!(result, Err(ProjectError::TemplateOutdated(_))),
                "{step}: {result:?}"
            );
        }
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), true).unwrap();
    }

    /// The fetched and derived school project.
    fn derived_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir) {
        let (dir, cache_dir, cache) = fetched_school(fetcher);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        (dir, cache_dir)
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn candidates_pdf_draws_map_and_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let pdf_path = export_candidates_pdf(dir.path(), false, PdfSources::Auto).unwrap();
        assert!(
            pdf_path.to_string_lossy().ends_with("-candidates.pdf"),
            "{pdf_path:?}"
        );
        assert_eq!(pdf_path.extension().unwrap(), "pdf");
        let file = std::fs::read(&pdf_path).unwrap();
        assert!(file.starts_with(b"%PDF-"));
        let pdf = crate::render::pdf::content_of(&file);
        // Building fill (black 50 %, ISSprOM 2019-2), tartan pitch candidate (lower brown 50 %),
        // contours (brown), in the CMYK of IOF Printing and Colour Definitions Rev. 4.
        assert!(contains(&pdf, b"0 0 0 0.5 k"), "building");
        assert!(contains(&pdf, b"0.1 0.35 0.5 0 k"), "pitch");
        assert!(contains(&pdf, b"0.25 0.75 1 0 K"), "contours");
        // Texts are glyph ids of the embedded font; the table of the font reads them back.
        assert!(
            crate::render::pdf::shown_text(&file).contains("github.com/HenryJobst/freemapper"),
            "credit line on the sheet"
        );
    }

    /// The sprint project with its ways, derived: it has templates and a walkable area.
    fn derived_sprint(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir) {
        let (dir, cache_dir) = sprint_with_ways(fetcher);
        let cache = Cache::new(cache_dir.path().to_path_buf());
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        (dir, cache_dir)
    }

    /// Whether the map file `map` holds an object of `code`.
    fn omap_has_symbol(map: &str, set: &SymbolSet, code: &str) -> bool {
        let id = set.id_for_code(code).unwrap();
        map.contains(&format!(r#"symbol="{id}""#))
    }

    #[test]
    fn the_training_map_is_written_beside_the_map() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_sprint(&fetcher);
        let outcome = export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap();
        let stem = map_path(dir.path())
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(outcome.map, training_map_path(dir.path()));
        assert_eq!(outcome.pdf, training_pdf_path(dir.path()));
        assert_eq!(
            outcome.map,
            dir.path().join(format!("{stem}-training.omap"))
        );
        assert_eq!(outcome.pdf, dir.path().join(format!("{stem}-training.pdf")));
        assert_eq!(outcome.ocad, None);
        assert!(std::fs::read(&outcome.pdf).unwrap().starts_with(b"%PDF-"));
        let map = std::fs::read_to_string(&outcome.map).unwrap();
        let sidecar = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let violations = freemapper_contract::check(&map, &sidecar).unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
        // The raster templates of the map, but no candidates template.
        let templates = templates_of(&map);
        assert!(
            templates.contains(&ORTHOPHOTO_RELPATH.to_string()),
            "{templates:?}"
        );
        assert!(!templates.contains(&OLD_CANDIDATES_RELPATH.to_string()));
        for layer in CandidateLayer::ALL {
            assert!(
                !templates.contains(&layer.relpath().to_string()),
                "{layer:?}"
            );
        }
        assert!(!map.contains(r#"type="TemplateMap""#));
        // Walkable area, the trained objects and the sheet, each once, in the map's order.
        assert!(map.contains(r#"<parts count="3" current="1">"#));
        let base = map.find(r#"<part name="base">"#).unwrap();
        let default = map.find(r#"<part name="default part">"#).unwrap();
        let sheet = map.find(r#"<part name="peripheral information">"#).unwrap();
        assert!(base < default && default < sheet);
        assert_eq!(map.matches(r#"<part name="base">"#).count(), 1);
        assert_eq!(
            map.matches(r#"<t k="freemapper:source">base</t>"#).count(),
            1
        );
        // The sheet objects keep their source (ADR 0080).
        assert!(map[sheet..].contains(r#"<t k="freemapper:source">sheet</t>"#));
        // The map itself is not written by it.
        assert!(!map_path(dir.path()).exists());
    }

    #[test]
    fn the_training_map_takes_map_and_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_paving_and_fence(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        let set = &documents.map.symbol_set;
        let fence = set.id_for_code("518").unwrap();
        let in_part = |parts: &[MapPart]| {
            parts
                .iter()
                .flat_map(|p| &p.objects)
                .any(|o| o.symbol_id == fence)
        };
        // With `safe` (the tests' default) the OSM fence is a candidate.
        assert!(!in_part(&documents.map.parts));
        assert!(in_part(&documents.candidates.parts));
        let outcome = export_training_from(
            dir.path(),
            &documents,
            false,
            false,
            PdfSources::Auto,
            false,
        )
        .unwrap();
        let map = std::fs::read_to_string(&outcome.map).unwrap();
        assert!(omap_has_symbol(&map, set, "518"), "the candidate fence");
        assert!(omap_has_symbol(&map, set, "521"), "the building of the map");
    }

    #[test]
    fn a_training_view_leaves_out_its_symbols_and_keeps_the_frame() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_paving_and_fence(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        let set = &documents.map.symbol_set;
        let views = [
            crate::View::parse("no:518").unwrap(),
            crate::View::parse("brown-only").unwrap(),
        ];
        let written = export_training_views(
            dir.path(),
            &documents,
            &views,
            false,
            false,
            PdfSources::Auto,
            false,
        )
        .unwrap();
        assert_eq!(written.len(), 2);
        assert!(
            written[0]
                .map
                .to_string_lossy()
                .ends_with("-training-no-518.omap")
        );
        let without_fence = std::fs::read_to_string(&written[0].map).unwrap();
        assert!(!omap_has_symbol(&without_fence, set, "518"));
        assert!(
            omap_has_symbol(&without_fence, set, "521"),
            "the building stays"
        );
        let brown = std::fs::read_to_string(&written[1].map).unwrap();
        assert!(!omap_has_symbol(&brown, set, "521"));
        assert!(brown.contains(r#"<part name="peripheral information">"#));
        assert!(
            std::fs::read(&written[1].pdf)
                .unwrap()
                .starts_with(b"%PDF-")
        );
        // The training map itself is not written, and a view file stays unless `force`.
        assert!(!training_map_path(dir.path()).exists());
        let again = export_training_views(
            dir.path(),
            &documents,
            &views[..1],
            false,
            false,
            PdfSources::Auto,
            false,
        );
        assert!(matches!(again, Err(ProjectError::MapExists(_))));
    }

    /// The views belong together: when one cannot be replaced, the others stay as they are.
    #[test]
    fn a_training_view_that_cannot_be_replaced_leaves_the_others_alone() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_paving_and_fence(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        let views = ["no:518", "brown-only"].map(|v| crate::View::parse(v).unwrap());
        let [first, second] = views
            .each_ref()
            .map(|v| training_view_paths(dir.path(), v, false).map);
        std::fs::write(&first, "my first view").unwrap();
        // A folder in the place of the second map cannot be backed up.
        std::fs::create_dir(&second).unwrap();
        let export = || {
            export_training_views(
                dir.path(),
                &documents,
                &views,
                true,
                false,
                PdfSources::Auto,
                false,
            )
        };
        assert!(export().is_err());
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "my first view");
        std::fs::remove_dir(&second).unwrap();
        assert_eq!(export().unwrap().len(), 2);
        assert_ne!(std::fs::read_to_string(&first).unwrap(), "my first view");
    }

    #[test]
    fn an_existing_training_map_is_kept() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let first = export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap();
        std::fs::write(&first.map, "my work").unwrap();
        std::fs::write(&first.pdf, "old print").unwrap();
        let error = export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap_err();
        assert!(
            matches!(&error, ProjectError::MapExists(path) if *path == first.map),
            "{error}"
        );
        assert_eq!(std::fs::read_to_string(&first.map).unwrap(), "my work");
        assert_eq!(std::fs::read_to_string(&first.pdf).unwrap(), "old print");
        let forced = export_training(dir.path(), true, false, PdfSources::Auto, false).unwrap();
        assert_eq!(forced, first);
        let backup = dir.path().join(format!(
            "{}.bak",
            first.map.file_name().unwrap().to_string_lossy()
        ));
        assert!(backup.to_string_lossy().ends_with("-training.omap.bak"));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "my work");
        assert!(std::fs::read(&first.map).unwrap().starts_with(b"<?xml"));
        assert!(std::fs::read(&first.pdf).unwrap().starts_with(b"%PDF-"));
    }

    /// The map is what makes a later run keep the set, so it is not written without its PDF.
    #[test]
    fn a_failed_training_pdf_leaves_no_training_map() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        std::fs::create_dir(training_pdf_path(dir.path())).unwrap();
        assert!(export_training(dir.path(), false, false, PdfSources::Auto, false).is_err());
        assert!(!training_map_path(dir.path()).exists());
    }

    #[test]
    fn a_training_map_without_the_tree_cover_says_so() {
        let missing = |dir: &Path| {
            export_training(dir, true, false, PdfSources::Auto, false)
                .unwrap()
                .warnings
                .iter()
                .any(|n| n.id() == "warning-training-no-tree-cover")
        };
        // No nDSM, no tree cover: nothing to say.
        let fetcher = MapFetcher::default();
        let (school, _cache_dir) = derived_school(&fetcher);
        assert!(!school.path().join(NDSM_RELPATH).exists());
        assert!(!missing(school.path()));
        // An nDSM and its tree cover; then the tree cover gone, as after a derive of an older
        // freemapper.
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        assert!(!missing(dir.path()));
        std::fs::remove_file(dir.path().join(TREE_COVER_RELPATH)).unwrap();
        assert!(missing(dir.path()));
    }

    #[test]
    fn the_training_map_goes_to_ocad_on_request() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let name = map_path(dir.path())
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let ocd = dir.path().join("ocad").join(format!("{name}-training.ocd"));
        let without = export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap();
        assert_eq!(without.ocad, None);
        assert!(!ocd.exists());
        let with = export_training(dir.path(), true, false, PdfSources::Auto, true).unwrap();
        assert_eq!(with.ocad.as_ref(), Some(&ocd));
        let read = crate::ocd::read::read(&std::fs::read(&ocd).unwrap());
        assert!(read.objects.iter().any(|o| o.symbol == 521_000), "building");
        let backgrounds: Vec<&str> = read
            .strings
            .iter()
            .filter(|s| s.kind == 8)
            .map(|s| s.text.split('\t').next().unwrap())
            .collect();
        assert!(backgrounds.contains(&"orthophoto.jpg"), "{backgrounds:?}");
        assert!(
            !backgrounds.iter().any(|b| b.ends_with(".ocd")),
            "no candidates: {backgrounds:?}"
        );
        assert!(dir.path().join("ocad/orthophoto.jpg").exists());
        // An OCAD training map is kept as the OOM one: the check comes before anything is written.
        std::fs::remove_file(&with.map).unwrap();
        std::fs::write(&ocd, "my work").unwrap();
        let error = export_training(dir.path(), false, false, PdfSources::Auto, true).unwrap_err();
        assert!(
            matches!(&error, ProjectError::MapExists(path) if *path == ocd),
            "{error}"
        );
        assert!(!with.map.exists());
        assert_eq!(std::fs::read_to_string(&ocd).unwrap(), "my work");
        export_training(dir.path(), true, false, PdfSources::Auto, true).unwrap();
        let backup = ocd.with_extension("ocd.bak");
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "my work");
        assert!(with.map.exists());
    }

    #[test]
    fn a_fresh_training_export_writes_the_map_and_the_ocad_file() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let outcome = export_training(dir.path(), false, false, PdfSources::Auto, true).unwrap();
        let ocd = outcome.ocad.clone().expect("an OCAD file");
        assert!(std::fs::read(&outcome.map).unwrap().starts_with(b"<?xml"));
        assert!(std::fs::read(&outcome.pdf).unwrap().starts_with(b"%PDF-"));
        assert!(
            !crate::ocd::read::read(&std::fs::read(&ocd).unwrap())
                .objects
                .is_empty()
        );
        assert!(outcome.warnings.is_empty(), "{:?}", outcome.warnings);
        assert!(!outcome.map.with_extension("omap.bak").exists());
        assert!(!ocd.with_extension("ocd.bak").exists());
    }

    #[test]
    fn a_training_export_keeps_both_existing_files() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let first = export_training(dir.path(), false, false, PdfSources::Auto, true).unwrap();
        let ocd = first.ocad.clone().unwrap();
        std::fs::write(&first.map, "my map").unwrap();
        std::fs::write(&ocd, "my ocad map").unwrap();
        std::fs::write(&first.pdf, "old print").unwrap();
        let error = export_training(dir.path(), false, false, PdfSources::Auto, true).unwrap_err();
        assert!(
            matches!(&error, ProjectError::MapExists(path) if *path == first.map),
            "{error}"
        );
        assert_eq!(std::fs::read_to_string(&first.map).unwrap(), "my map");
        assert_eq!(std::fs::read_to_string(&ocd).unwrap(), "my ocad map");
        assert_eq!(std::fs::read_to_string(&first.pdf).unwrap(), "old print");
        assert!(!first.map.with_extension("omap.bak").exists());
        assert!(!ocd.with_extension("ocd.bak").exists());
    }

    #[test]
    fn a_training_export_that_fails_to_build_writes_nothing() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        // The world file of a template breaks after the documents were built: the OCAD map
        // cannot be built.
        std::fs::write(
            dir.path().join("templates/hillshade.pgw"),
            "not a world file",
        )
        .unwrap();
        let error =
            export_training_from(dir.path(), &documents, false, false, PdfSources::Auto, true)
                .unwrap_err();
        assert!(matches!(error, ProjectError::Layer(_)), "{error}");
        assert!(!training_map_path(dir.path()).exists());
        assert!(!training_pdf_path(dir.path()).exists());
        assert!(!dir.path().join(OCAD_DIR).exists());
    }

    #[cfg(unix)]
    #[test]
    fn the_training_ocad_export_reports_a_template_it_leaves_out() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let outside = tempfile::tempdir().unwrap();
        // A valid image that lives outside the project, linked in as the hillshade.
        let template = dir.path().join(HILLSHADE_RELPATH);
        let elsewhere = outside.path().join("hillshade.png");
        std::fs::rename(&template, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &template).unwrap();
        let outcome = export_training(dir.path(), false, false, PdfSources::Auto, true).unwrap();
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
        assert!(
            outcome.warnings[0].is_warning()
                && outcome.warnings[0].contains(crate::fsutil::NOT_COPIED),
            "{:?}",
            outcome.warnings
        );
        let ocad = dir.path().join(OCAD_DIR);
        assert!(!ocad.join("hillshade.png").exists());
        assert!(
            ocad.join("slope.png").exists(),
            "the other templates are copied"
        );
        // Without OCAD output there is nothing to leave out.
        let without = export_training(dir.path(), true, false, PdfSources::Auto, false).unwrap();
        assert!(without.warnings.is_empty());
    }

    #[test]
    fn the_candidates_pdf_is_the_map_level_again() {
        use crate::derive::landforms::{Landform, LandformKind, landforms_to_geojson};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Forest;
        project.scale_denominator = 10000;
        project.save(dir.path()).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        // A rock step of 4 m across the middle of the map area, and a cliff along it: on the map
        // (3 m), not at the training level (5 m).
        let terrain_path = [TERRAIN_RELPATH, TERRAIN_MOSAIC_RELPATH]
            .into_iter()
            .map(|relpath| dir.path().join(relpath))
            .find(|path| path.exists())
            .expect("a terrain");
        let mut terrain = read_float_raster(&terrain_path).unwrap();
        let georef = starter_documents(dir.path()).unwrap().map.georef;
        let (e0, n0) = (georef.ref_projected.easting, georef.ref_projected.northing);
        let grid = terrain.grid;
        for (i, z) in terrain.data.iter_mut().enumerate() {
            let row = (i / grid.width as usize) as f64;
            let northing = grid.north - (row + 0.5) * grid.pixel_size;
            *z = if northing > n0 { 104.0 } else { 100.0 };
        }
        freemapper_sources::float_tiff::write_float_raster(
            &terrain,
            dir.path(),
            &terrain_path,
            "test",
        )
        .unwrap();
        std::fs::write(
            dir.path().join(LANDFORMS_RELPATH),
            landforms_to_geojson(&[Landform {
                kind: LandformKind::Cliff,
                points: vec![(e0 - 60.0, n0), (e0 + 60.0, n0)],
                rotation_deg: 0.0,
                height_m: 4.0,
            }]),
        )
        .unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        let set = &documents.map.symbol_set;
        let cliff = set.id_for_code("201").unwrap();
        let (drawn, _) = pdf_objects(&documents, true);
        assert!(drawn.iter().any(|o| o.symbol_id == cliff), "the 4 m cliff");
        // The training map generalizes the rock: the cliff goes there.
        let training = export_training_from(
            dir.path(),
            &documents,
            false,
            false,
            PdfSources::Auto,
            false,
        )
        .unwrap();
        let map = std::fs::read_to_string(&training.map).unwrap();
        assert!(!omap_has_symbol(&map, set, "201"));
        // The check print draws the map and every candidate as they are.
        let written =
            export_candidates_pdf_from(dir.path(), &documents, false, PdfSources::Auto).unwrap();
        let project = ProjectFile::load(dir.path()).unwrap();
        let expected = pdf_bytes(
            dir.path(),
            &project,
            &documents,
            &documents.info,
            &drawn,
            false,
            PdfSources::Auto,
        )
        .unwrap();
        assert!(std::fs::read(&written).unwrap() == expected);
    }

    #[test]
    fn candidates_pdf_takes_all_but_the_outline() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        let (map, sheet) = pdf_objects(&documents, true);
        let outline = &documents.candidates.parts[0].objects[0];
        assert!(!map.iter().any(|o| std::ptr::eq(*o, outline)));
        let candidates = documents.candidates.parts[0].objects.len() - 1;
        let own = documents
            .map
            .parts
            .iter()
            .filter(|p| p.name != SHEET_PART)
            .map(|p| p.objects.len())
            .sum::<usize>();
        assert_eq!(map.len(), own + candidates);
        assert!(!sheet.is_empty());
    }

    #[test]
    fn map_pdf_leaves_out_the_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        let (with, sheet_with) = pdf_objects(&documents, true);
        let (without, sheet_without) = pdf_objects(&documents, false);
        let own = documents
            .map
            .parts
            .iter()
            .filter(|p| p.name != SHEET_PART)
            .map(|p| p.objects.len())
            .sum::<usize>();
        assert_eq!(without.len(), own);
        assert!(with.len() > without.len());
        assert_eq!(sheet_with, sheet_without, "same sheet in both");
        let map_pdf = export_pdf(dir.path(), false, PdfSources::Auto).unwrap();
        let cand_pdf = export_candidates_pdf(dir.path(), false, PdfSources::Auto).unwrap();
        assert_ne!(map_pdf, cand_pdf);
        assert_eq!(map_pdf.extension().unwrap(), "pdf");
        let a = crate::render::pdf::content_of(&std::fs::read(&map_pdf).unwrap());
        let b = crate::render::pdf::content_of(&std::fs::read(&cand_pdf).unwrap());
        assert_ne!(a, b);
        assert!(a.len() < b.len(), "the candidates add drawing operators");
        assert!(
            crate::render::pdf::shown_text(&std::fs::read(&map_pdf).unwrap())
                .contains("github.com/HenryJobst/freemapper"),
            "sheet is complete"
        );
        // The tartan pitch is a candidate: only the candidates PDF paints it.
        assert!(!contains(&a, b"0.1 0.35 0.5 0 k"));
        assert!(contains(&b, b"0.1 0.35 0.5 0 k"));
    }

    #[test]
    fn map_preview_is_a_webp_of_the_map_area_with_its_content_record() {
        use crate::build::content::{Group, Place, Profile};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let mut content = ContentSettings::with_profile(Profile::Full);
        content.set(Group::Fences, Some(Place::Off));
        let project = set_content(dir.path(), Some(content.clone())).unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        assert_eq!(documents.content_settings, content);

        let path = export_map_preview_from(dir.path(), &documents).unwrap();
        assert_eq!(path, map_preview_path(dir.path()));
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let stem = map_path(dir.path())
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(name, format!("{stem}-preview.webp"));
        let bytes = std::fs::read(&path).unwrap();
        let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::WebP)
            .unwrap()
            .to_rgba8();
        let rect = PaperRect::of_bbox(&project.bbox().unwrap(), &documents.map.georef).unwrap();
        let clip = crate::render::pdf::PaperBox {
            min: (
                f64::from(rect.min_x) / 1000.0,
                f64::from(rect.min_y) / 1000.0,
            ),
            max: (
                f64::from(rect.max_x) / 1000.0,
                f64::from(rect.max_y) / 1000.0,
            ),
        };
        let px_per_mm = crate::render::raster::preview_px_per_mm(&clip);
        let expected = (
            (clip.max.0 - clip.min.0) * px_per_mm,
            (clip.max.1 - clip.min.1) * px_per_mm,
        );
        assert!(
            (f64::from(image.width()) - expected.0).abs() <= 1.0
                && (f64::from(image.height()) - expected.1).abs() <= 1.0,
            "{:?} for {expected:?}",
            image.dimensions()
        );
        assert!(expected.0.max(expected.1) <= 2049.0);
        let white = image
            .pixels()
            .filter(|p| p.0 == [255, 255, 255, 255])
            .count();
        assert!(
            white > 0 && white < image.pixels().count(),
            "something is drawn"
        );

        let record = read_map_preview_record(dir.path()).expect("record");
        assert_eq!(record.content, content);
        assert_eq!(
            record.fingerprint,
            project_fingerprint(&ProjectFile::load(dir.path()).unwrap()).unwrap()
        );
        assert!(dir.path().join("data/map-preview.json").exists());
    }

    #[test]
    fn project_fingerprint_counts_only_what_decides_the_build() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        let fingerprint = project_fingerprint(&project).unwrap();
        assert_eq!(fingerprint.len(), 64);
        assert!(fingerprint.chars().all(|c| c.is_ascii_hexdigit()));
        let with_content = ProjectFile {
            content: Some(ContentSettings::with_profile(
                crate::build::content::Profile::Safe,
            )),
            ..project.clone()
        };
        assert_eq!(project_fingerprint(&with_content).unwrap(), fingerprint);
        // The records of a fetch: every online fetch dates them anew.
        let day = NaiveDate::from_ymd_opt(2026, 11, 13).unwrap();
        let record = AlkisRecord {
            datasets: Vec::new(),
            bbox: [0.0, 0.0, 1.0, 1.0],
            fetched: day,
            latest_update: None,
            count: 3,
            regions: Vec::new(),
        };
        let fetched = ProjectFile {
            tiles: vec![TileRecord {
                product: Product::Dtm,
                tile: "33421-5821".into(),
                url: "https://example.org/t.zip".into(),
                currency: day,
                published: day,
            }],
            buildings: Some(record.clone()),
            land_use: Some(record.clone()),
            extra_sets: ExtraSets(BTreeMap::from([(
                "berlin".to_string(),
                BTreeMap::from([("a.geojson".to_string(), record.clone())]),
            )])),
            nas_layers: BTreeMap::from([("b.geojson".to_string(), record.clone())]),
            tree_layers: BTreeMap::from([("c".to_string(), record)]),
            osm: Some(OsmRecord {
                extract: day,
                area: [52.0, 13.0, 52.1, 13.1],
                count: 7,
                residential: false,
            }),
            ..project.clone()
        };
        assert_eq!(project_fingerprint(&fetched).unwrap(), fingerprint);
        // The title is drawn on the sheet only, never in the preview.
        for title in ["Clara-Zetkin-Schule", "Another title"] {
            let title = Some(title.to_string());
            assert_ne!(project.title, title);
            let other_title = ProjectFile {
                title,
                ..project.clone()
            };
            assert_eq!(project_fingerprint(&other_title).unwrap(), fingerprint);
        }
        let other_area = ProjectFile {
            map_area: serde_json::json!({
                "type": "Polygon",
                "coordinates": [[[13.0, 52.0], [13.001, 52.0], [13.001, 52.001], [13.0, 52.0]]]
            }),
            ..project.clone()
        };
        assert_ne!(project_fingerprint(&other_area).unwrap(), fingerprint);
        let other_scale = ProjectFile {
            scale_denominator: 2000,
            ..project.clone()
        };
        assert_ne!(project_fingerprint(&other_scale).unwrap(), fingerprint);
        // Every other field that decides the build counts too.
        let changed = [
            ProjectFile {
                map_kind: MapKind::Sprint,
                ..project.clone()
            },
            ProjectFile {
                declination_date: NaiveDate::from_ymd_opt(2020, 1, 1).unwrap(),
                ..project.clone()
            },
            ProjectFile {
                buffer_m: project.buffer_m + 5.0,
                ..project.clone()
            },
            ProjectFile {
                map_area_source_id: Some("way/1".into()),
                ..project.clone()
            },
            ProjectFile {
                crs: 25832,
                ..project.clone()
            },
            ProjectFile {
                provider: Some(AdapterId::built_in("hvbg")),
                ..project.clone()
            },
        ];
        for other in changed {
            assert_ne!(
                project_fingerprint(&other).unwrap(),
                fingerprint,
                "{other:?}"
            );
        }
    }

    #[test]
    fn run_writes_the_preview_only_with_the_map() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let preview = map_preview_path(dir.path());
        // The map export alone writes no preview (the golden net hashes its files).
        let map = export_starter_project(dir.path(), false).unwrap();
        assert!(!preview.exists());
        std::fs::write(&map, "edited in OOM").unwrap();
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");

        let kept = run(dir.path(), &fetcher, &cache, false);
        assert!(matches!(kept.map, MapOutcome::Kept { .. }));
        assert_eq!(kept.preview, None);
        assert!(!preview.exists(), "a kept map gets no preview");
        assert!(read_map_preview_record(dir.path()).is_none());

        let written = run(dir.path(), &fetcher, &cache, true);
        assert_eq!(written.preview.as_ref(), Some(&preview));
        assert!(preview.exists());
        let written = read_map_preview_record(dir.path()).expect("record");
        assert_eq!(
            written.content,
            ContentSettings::with_profile(crate::build::content::Profile::Safe),
            "the settings the test build places with"
        );

        // Another content and the map kept: the record still names the settings of its export.
        let off = ContentSettings::with_profile(crate::build::content::Profile::Full);
        set_content(dir.path(), Some(off)).unwrap();
        let before = std::fs::read(&preview).unwrap();
        run(dir.path(), &fetcher, &cache, false);
        assert_eq!(std::fs::read(&preview).unwrap(), before);
        assert_eq!(read_map_preview_record(dir.path()), Some(written));
    }

    #[test]
    fn a_failed_preview_leaves_no_preview_of_the_old_map() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        run(dir.path(), &fetcher, &cache, true);
        assert!(read_map_preview_record(dir.path()).is_some());
        let map = map_path(dir.path());
        std::fs::write(&map, "edited in OOM").unwrap();
        // The next preview cannot be written: a folder stands where the image goes.
        let preview = map_preview_path(dir.path());
        std::fs::remove_file(&preview).unwrap();
        std::fs::create_dir(&preview).unwrap();
        std::fs::write(preview.join("keep"), "").unwrap();

        // The map is written, so the run ends well and says that the preview is missing.
        let mut notes = Vec::new();
        let outcome = run_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Online,
            true,
            &mut |note| notes.push(note),
        )
        .unwrap();
        assert_eq!(outcome.map, MapOutcome::Written(map.clone()));
        assert_eq!(outcome.preview, None);
        let warnings: Vec<String> = notes
            .iter()
            .filter(|n| n.is_warning())
            .map(ToString::to_string)
            .collect();
        assert!(
            warnings
                .iter()
                .any(|w| w.starts_with("warning: the map is written, but its preview is missing: ")),
            "{warnings:?}"
        );
        assert_ne!(
            std::fs::read_to_string(&map).unwrap(),
            "edited in OOM",
            "the map was replaced"
        );
        // No preview of any map; the record alone says what the new map was written for.
        assert_eq!(stored_map_preview_record(dir.path()), None);
        assert_eq!(read_map_preview(dir.path()), None);
        assert!(read_map_preview_record(dir.path()).is_some());
    }

    /// The day after the export, a run that keeps the map fetches again and dates the records
    /// anew: the preview still belongs to the saved project, so live previews go on. A new area
    /// does not fit it.
    #[test]
    fn a_kept_map_on_a_later_day_keeps_its_preview_fresh() {
        let at = |day| {
            NaiveDate::from_ymd_opt(2026, 11, day)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap()
        };
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        let file = dir.path().join(PROJECT_FILE_NAME);
        let fresh = || {
            let record = stored_map_preview_record(dir.path()).expect("a stored preview");
            record.fingerprint
                == project_fingerprint(&ProjectFile::load(dir.path()).unwrap()).unwrap()
        };
        let exported = crate::clock::with_fixed(at(12), || run(dir.path(), &fetcher, &cache, true));
        assert!(exported.preview.is_some());
        assert!(fresh());
        let before = std::fs::read_to_string(&file).unwrap();

        let kept = crate::clock::with_fixed(at(13), || run(dir.path(), &fetcher, &cache, false));
        assert!(matches!(kept.map, MapOutcome::Kept { .. }));
        assert_ne!(
            std::fs::read_to_string(&file).unwrap(),
            before,
            "the fetch dated its records anew"
        );
        assert!(fresh(), "a later fetch keeps the preview fresh");
        // A fetch alone on yet another day, too.
        crate::clock::with_fixed(at(14), || fetch(dir.path(), &fetcher, &cache));
        assert!(fresh());

        set_map_area(dir.path(), &fixture_area()).unwrap();
        assert!(!fresh(), "another area needs a run that replaces the map");
    }

    /// A project file whose `crs` is no EPSG code of a map (written by hand) is refused when it
    /// is read. Before, `derive` and `export` built such a project in zone 33 without a word.
    #[test]
    fn a_crs_that_no_map_has_is_refused_when_the_project_is_read() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let file = dir.path().join(PROJECT_FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("crs = 25833"), "{text}");
        std::fs::write(&file, text.replace("crs = 25833", "crs = 31467")).unwrap();
        let Err(ProjectError::Toml(message)) = ProjectFile::load(dir.path()) else {
            panic!("EPSG:31467 was read as the CRS of a map");
        };
        assert!(
            message.contains("crs = 31467") && message.contains("25828 to 25836"),
            "{message}"
        );
        // A code of a map reads, also another zone than the one of the area: `fetch` corrects it.
        std::fs::write(&file, text.replace("crs = 25833", "crs = 25832")).unwrap();
        assert_eq!(ProjectFile::load(dir.path()).unwrap().crs(), Crs::Utm32);
    }

    /// A preview that fails leaves the record of what the map was written for, so the warning of
    /// a kept map that no longer fits still comes; the folder then has a record and no preview.
    #[test]
    fn a_failed_preview_still_records_what_the_map_was_written_for() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        // A folder with a file in it where the preview goes: the image cannot be written.
        let image = map_preview_path(dir.path());
        std::fs::create_dir_all(&image).unwrap();
        std::fs::write(image.join("x"), b"x").unwrap();
        let notes = |force: bool| {
            let mut notes = Vec::new();
            run_project(
                dir.path(),
                &fetcher,
                &cache,
                FetchMode::Online,
                force,
                &mut |n| notes.push(n),
            )
            .unwrap();
            let count = |id: &str| notes.iter().filter(|n| n.id() == id).count();
            (
                count("warning-map-preview-failed"),
                count("warning-map-kept-outdated"),
            )
        };
        assert_eq!(
            notes(false),
            (1, 0),
            "the map is written, its preview is not"
        );
        assert_eq!(stored_map_preview_record(dir.path()), None, "no preview");
        assert_eq!(read_map_preview(dir.path()), None);
        assert_eq!(notes(false), (0, 0), "nothing changed");
        let full = ContentSettings::with_profile(crate::build::content::Profile::Full);
        set_content(dir.path(), Some(full)).unwrap();
        assert_eq!(notes(false), (0, 1), "other content than the kept map has");
        assert_eq!(notes(true), (1, 0), "the map is replaced");
        assert_eq!(notes(false), (0, 0), "and fits again");
    }

    /// The candidate layers of a run follow the project, a kept map does not: after a change of
    /// the content, a setting or the area an object may stand in neither (ADR 0157), and the run
    /// says so until the map is replaced. A fetch on a later day changes nothing.
    #[test]
    fn a_run_warns_when_the_kept_map_was_written_for_other_settings() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        let warned = |force: bool| {
            let mut notes = Vec::new();
            run_project(
                dir.path(),
                &fetcher,
                &cache,
                FetchMode::Online,
                force,
                &mut |n| notes.push(n),
            )
            .unwrap();
            notes
                .iter()
                .filter(|n| n.id() == "warning-map-kept-outdated")
                .count()
        };
        assert_eq!(warned(false), 0, "the map is written");
        assert_eq!(warned(false), 0, "nothing changed");
        let full = ContentSettings::with_profile(crate::build::content::Profile::Full);
        set_content(dir.path(), Some(full)).unwrap();
        assert_eq!(warned(false), 1, "other content");
        assert_eq!(warned(false), 1, "still not in the map");
        assert_eq!(warned(true), 0, "the map is replaced");
        assert_eq!(warned(false), 0, "and fits again");
        set_contour_interval(dir.path(), Some(1.0)).unwrap();
        assert_eq!(warned(false), 1, "another setting");
        assert_eq!(warned(true), 0);
        // The map area without one corner: its rectangle, and so the served data, stay the same.
        let mut triangle = rostock_area();
        triangle.polygon.exterior_mut(|ring| {
            ring.0.remove(2);
        });
        set_map_area(dir.path(), &triangle).unwrap();
        assert_eq!(warned(false), 1, "another area");
        // Without a record (an older freemapper) nothing is known.
        std::fs::remove_file(dir.path().join("data/map-preview.json")).unwrap();
        assert_eq!(warned(false), 0);
    }

    /// The stored preview and its record are read only as files of the project folder: a link
    /// in their place, or a linked `data/` folder, is no preview.
    #[cfg(unix)]
    #[test]
    fn a_linked_preview_or_record_is_no_preview() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        export_map_preview_from(dir.path(), &documents).unwrap();
        let image = map_preview_path(dir.path());
        let record = dir.path().join("data/map-preview.json");
        assert!(stored_map_preview_record(dir.path()).is_some());
        assert_eq!(
            read_map_preview(dir.path()),
            Some(std::fs::read(&image).unwrap())
        );
        let outside = tempfile::tempdir().unwrap();
        let elsewhere = |name: &str, from: &Path| {
            let target = outside.path().join(name);
            std::fs::rename(from, &target).unwrap();
            std::os::unix::fs::symlink(&target, from).unwrap();
            target
        };

        // The image is a link to a file elsewhere.
        let target = elsewhere("image.webp", &image);
        assert!(read_map_preview_record(dir.path()).is_some());
        assert_eq!(stored_map_preview_record(dir.path()), None);
        assert_eq!(read_map_preview(dir.path()), None);
        std::fs::remove_file(&image).unwrap();
        std::fs::rename(&target, &image).unwrap();
        assert!(read_map_preview(dir.path()).is_some());

        // The record is a link.
        let target = elsewhere("record.json", &record);
        assert_eq!(read_map_preview_record(dir.path()), None);
        assert_eq!(read_map_preview(dir.path()), None);
        std::fs::remove_file(&record).unwrap();
        std::fs::rename(&target, &record).unwrap();
        assert!(read_map_preview(dir.path()).is_some());

        // The whole `data/` folder lies elsewhere.
        let data = dir.path().join("data");
        elsewhere("data", &data);
        assert_eq!(read_map_preview_record(dir.path()), None);
        assert_eq!(stored_map_preview_record(dir.path()), None);
        assert_eq!(read_map_preview(dir.path()), None);
    }

    /// The bytes of the map and of the candidates map as written to the `.omap` files.
    fn omap_bytes(documents: &StarterDocuments) -> (Vec<u8>, Vec<u8>) {
        let bytes = |doc: &MapDocument| {
            let mut out = Vec::new();
            write_map(doc, &mut out, XmlFormat::Compact).unwrap();
            out
        };
        (bytes(&documents.map), bytes(&documents.candidates))
    }

    /// A sprint project with the school building, a carriageway (on the map) and a way (a
    /// candidate) of the land use, and an OSM fence, a track and a path.
    fn sprint_with_paving_and_fence(
        fetcher: &MapFetcher,
    ) -> (tempfile::TempDir, tempfile::TempDir) {
        let (dir, cache_dir) = sprint_with_ways(fetcher);
        store_traffic_areas(dir.path());
        let c = fixture_area().centroid();
        let at = |dlat: f64, dlon: f64| LatLon {
            lat: c.lat + dlat,
            lon: c.lon + dlon,
        };
        let way = |id: &str, tags: &[(&str, &str)], points: Vec<LatLon>| {
            crate::sources::osm::OsmFeature {
                id: id.to_string(),
                tags: tags
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                geometry: crate::sources::osm::OsmGeometry::Line(points),
            }
        };
        let features = [
            way(
                "way/1",
                &[("highway", "track"), ("surface", "gravel")],
                vec![at(0.0, 0.0), at(0.0003, 0.0003)],
            ),
            way(
                "way/2",
                &[("highway", "path")],
                vec![at(0.0, 0.0), at(0.0003, 0.0003)],
            ),
            way(
                "way/3",
                &[("barrier", "fence")],
                vec![at(-0.0002, -0.0003), at(-0.0002, 0.0003)],
            ),
        ];
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&features),
        )
        .unwrap();
        (dir, cache_dir)
    }

    #[test]
    fn placing_the_built_project_gives_the_starter_documents() {
        use crate::build::content::Profile;
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_paving_and_fence(&fetcher);
        let content = ContentSettings::with_profile(Profile::Balanced);
        set_content(dir.path(), Some(content.clone())).unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        // What the fixture holds: a building, paving with its border, a fence.
        let set = MapKind::Sprint.symbol_set(4000);
        let all: Vec<&MapObject> = documents
            .map
            .parts
            .iter()
            .chain(&documents.candidates.parts)
            .flat_map(|p| &p.objects)
            .collect();
        let has = |code: &str| {
            let id = set.id_for_code(code).unwrap();
            all.iter().any(|o| o.symbol_id == id)
        };
        assert!(has("521") && has("501.5") && has("518"));
        let edge = set.id_for_code("501.1").unwrap();
        assert!(all.iter().any(|o| {
            o.symbol_id == edge
                && o.tags
                    .iter()
                    .any(|(k, v)| k == "freemapper:source" && v == GENERALIZATION_SOURCE)
        }));

        let built = build_project(dir.path()).unwrap();
        assert_eq!(
            built.fingerprint(),
            project_fingerprint(&ProjectFile::load(dir.path()).unwrap()).unwrap()
        );
        let placed = place(&built, &content).unwrap();
        assert!(omap_bytes(&placed) == omap_bytes(&documents), "same files");
        assert_eq!(placed.attribution_text, documents.attribution_text);
        assert_eq!(placed.content, documents.content);
        assert_eq!(placed.info, documents.info);
        assert_eq!(placed.content_settings, content);
    }

    #[test]
    fn the_built_project_is_placed_by_any_content_settings() {
        use crate::build::content::{Group, Place, Profile};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_paving_and_fence(&fetcher);
        let built = build_project(dir.path()).unwrap();
        let map_part = |d: &StarterDocuments| {
            d.map
                .parts
                .iter()
                .find(|p| p.name == "default part")
                .unwrap()
                .objects
                .len()
        };
        let with = |profile, group: Option<(Group, Place)>| {
            let mut settings = ContentSettings::with_profile(profile);
            if let Some((group, place)) = group {
                settings.set(group, Some(place));
            }
            settings
        };
        // The build computed the borders for the project's own settings (`safe` in tests).
        assert_eq!(built.borders_computed(), 1);
        let walls_off = with(Profile::Safe, Some((Group::Walls, Place::Off)));
        for settings in [ContentSettings::with_profile(Profile::Safe), walls_off] {
            place(&built, &settings).unwrap();
            assert_eq!(
                built.borders_computed(),
                1,
                "{settings:?} has the same streets"
            );
        }
        let streets_off = with(Profile::Safe, Some((Group::Streets, Place::Off)));
        place(&built, &streets_off).unwrap();
        assert_eq!(built.borders_computed(), 2);
        place(&built, &streets_off).unwrap();
        assert_eq!(built.borders_computed(), 2, "computed once per input");
        let safe = place(&built, &ContentSettings::with_profile(Profile::Safe)).unwrap();
        let full = place(&built, &ContentSettings::with_profile(Profile::Full)).unwrap();
        assert_ne!(map_part(&safe), map_part(&full));

        // Each placement equals a build from scratch with those settings saved, also where the
        // streets move (their borders are computed again) and when asked twice.
        for settings in [
            with(Profile::Balanced, None),
            with(Profile::Full, None),
            with(Profile::Balanced, Some((Group::Streets, Place::Off))),
            with(Profile::Safe, Some((Group::Streets, Place::Candidates))),
            with(Profile::Full, Some((Group::Fences, Place::Off))),
            with(Profile::Safe, None),
            with(Profile::Full, None),
        ] {
            set_content(dir.path(), Some(settings.clone())).unwrap();
            let fresh = starter_documents(dir.path()).unwrap();
            let placed = place(&built, &settings).unwrap();
            assert!(omap_bytes(&placed) == omap_bytes(&fresh), "{settings:?}");
            assert_eq!(placed.content_settings, settings);
        }
    }

    /// Whether the PDF shows `text`.
    fn pdf_shows(pdf: &std::path::Path, text: &str) -> bool {
        crate::render::pdf::shown_text(&std::fs::read(pdf).unwrap()).contains(text)
    }

    #[test]
    fn pdf_source_block_follows_the_mode_and_the_credit_stays() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let full_list = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).ok();
        let credit = "freemapper";
        for scale_bar in [false, true] {
            for sources in [PdfSources::Auto, PdfSources::Full, PdfSources::CreditOnly] {
                for candidates in [false, true] {
                    let path = if candidates {
                        export_candidates_pdf(dir.path(), scale_bar, sources).unwrap()
                    } else {
                        export_pdf(dir.path(), scale_bar, sources).unwrap()
                    };
                    // The credit line with the repository URL is in every mode.
                    assert!(pdf_shows(&path, "Erstellt mit freemapper"), "{sources:?}");
                    assert!(
                        pdf_shows(&path, env!("CARGO_PKG_REPOSITORY")),
                        "{sources:?}"
                    );
                    assert!(pdf_shows(&path, credit));
                    // The title block stays.
                    assert!(pdf_shows(&path, "stab 1:"), "{sources:?}");
                    // Only the data sources go in credit-only.
                    assert_eq!(
                        pdf_shows(&path, "ODbL"),
                        sources != PdfSources::CreditOnly,
                        "{sources:?}"
                    );
                }
            }
        }
        // ATTRIBUTION.txt is not touched by any PDF mode.
        let after = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).ok();
        assert_eq!(full_list, after);
    }

    #[test]
    fn attribution_file_is_complete_whatever_the_pdf_shows() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        export_starter_project(dir.path(), true).unwrap();
        let before = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(before.contains("ODbL"));
        export_pdf(dir.path(), false, PdfSources::CreditOnly).unwrap();
        let after = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert_eq!(before, after);
        assert!(after.contains(FREEMAPPER_CREDIT));
    }

    #[test]
    fn pdf_attribution_modes_keep_the_credit_line_last() {
        let content = PaperRect {
            min_x: 0,
            min_y: 0,
            max_x: 150_000,
            max_y: 100_000,
        };
        let mut lines: Vec<String> = (0..7)
            .map(|i| format!("Geoportal Berlin / Quelle {i}, dl-de/zero-2-0"))
            .collect();
        lines.insert(0, OSM_ATTRIBUTION_DE.to_string());
        lines.push(FREEMAPPER_CREDIT_DE.to_string());
        let credit = || Some(FREEMAPPER_CREDIT_DE.to_string());
        let full = pdf_attribution(&lines, &content, PdfSources::Full, MapLanguage::De);
        assert_eq!(full, lines);
        let only = pdf_attribution(&lines, &content, PdfSources::CreditOnly, MapLanguage::De);
        assert_eq!(only, [FREEMAPPER_CREDIT_DE]);
        let auto = pdf_attribution(&lines, &content, PdfSources::Auto, MapLanguage::De);
        assert!(auto.len() < lines.len());
        assert_eq!(auto.first().map(String::as_str), Some(OSM_ATTRIBUTION_DE));
        assert_eq!(auto.last().cloned(), credit());
        // A list that already fits is unchanged.
        let short = vec![
            OSM_ATTRIBUTION_DE.to_string(),
            FREEMAPPER_CREDIT_DE.to_string(),
        ];
        assert_eq!(
            pdf_attribution(&short, &content, PdfSources::Auto, MapLanguage::De),
            short
        );
        // A sheet without the credit line gets the German one; an English one stays as it is.
        let bare = vec!["© Quelle".to_string()];
        assert_eq!(
            pdf_attribution(&bare, &content, PdfSources::Full, MapLanguage::De),
            ["© Quelle", FREEMAPPER_CREDIT_DE]
        );
        let english = vec!["© Source".to_string(), FREEMAPPER_CREDIT.to_string()];
        assert_eq!(
            pdf_attribution(&english, &content, PdfSources::Full, MapLanguage::En),
            english
        );
        assert_eq!(
            pdf_attribution(&english, &content, PdfSources::CreditOnly, MapLanguage::En),
            [FREEMAPPER_CREDIT]
        );
        // A sheet of an English map without the credit line gets the English one, and the words
        // the shortened block adds are English.
        assert_eq!(
            pdf_attribution(&bare, &content, PdfSources::Full, MapLanguage::En),
            ["© Quelle", FREEMAPPER_CREDIT]
        );
        let mut long = lines.clone();
        long.pop();
        long.push(FREEMAPPER_CREDIT.to_string());
        let block = pdf_attribution(&long, &content, PdfSources::Auto, MapLanguage::En).join("\n");
        assert!(
            block.contains("Geoportal Berlin (dl-de/zero-2-0): Quelle 0"),
            "{block}"
        );
        assert!(!block.contains("Quellen"), "{block}");
    }

    #[test]
    fn scale_bar_is_off_in_the_pdf_unless_asked() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let file = |bar: bool| {
            let path = export_pdf(dir.path(), bar, PdfSources::Auto).unwrap();
            std::fs::read(path).unwrap()
        };
        let (without, with) = (file(false), file(true));
        assert!(
            crate::render::pdf::content_of(&with).len()
                > crate::render::pdf::content_of(&without).len(),
            "the bar adds drawing operators"
        );
        // The scale number in the title block stays in both.
        assert!(crate::render::pdf::shown_text(&without).contains("stab 1:"));
        assert!(crate::render::pdf::shown_text(&with).contains("stab 1:"));
        // The OOM map keeps the bar.
        let documents = starter_documents(dir.path()).unwrap();
        assert!(
            documents
                .map
                .parts
                .iter()
                .flat_map(|p| &p.objects)
                .any(is_scale_bar)
        );
    }

    #[test]
    fn pdf_names_sit_next_to_each_other() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let plain = pdf_path(dir.path(), false);
        let cand = pdf_path(dir.path(), true);
        assert_eq!(plain.parent(), cand.parent());
        let stem = plain.file_stem().unwrap().to_string_lossy().into_owned();
        assert_eq!(
            cand.file_name().unwrap().to_string_lossy(),
            format!("{stem}-candidates.pdf")
        );
    }

    #[test]
    fn pdf_without_data_still_has_the_sheet() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let file = std::fs::read(export_pdf(dir.path(), false, PdfSources::Auto).unwrap()).unwrap();
        assert!(contains(&file, b"/MediaBox"));
        assert!(
            contains(&crate::render::pdf::content_of(&file), b"Tj"),
            "sheet texts"
        );
    }

    #[test]
    fn export_ocad_writes_map_candidates_and_images() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let outcome = export_ocad(dir.path(), false).unwrap();
        let name = map_path(dir.path())
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let ocad = dir.path().join("ocad");
        assert_eq!(outcome.map, ocad.join(format!("{name}.ocd")));
        assert!(!outcome.kept);
        for file in [
            "orthophoto.jpg",
            "orthophoto.jgw",
            "hillshade.png",
            "hillshade.pgw",
            "slope.png",
        ] {
            assert!(ocad.join(file).exists(), "{file}");
        }
        let map = crate::ocd::read::read(&std::fs::read(&outcome.map).unwrap());
        assert!(map.objects.iter().any(|o| o.symbol == 521_000), "building");
        let backgrounds: Vec<&str> = map
            .strings
            .iter()
            .filter(|s| s.kind == 8)
            .map(|s| s.text.split('\t').next().unwrap())
            .collect();
        assert!(backgrounds.contains(&"orthophoto.jpg"), "{backgrounds:?}");
        // One hidden background map per candidate layer, after the images, in their order.
        let layers: Vec<String> = CandidateLayer::ALL
            .iter()
            .map(|layer| format!("{name}-candidates-{}.ocd", layer.name()))
            .collect();
        assert_eq!(
            backgrounds[backgrounds.len() - CandidateLayer::ALL.len()..],
            layers,
            "{backgrounds:?}"
        );
        assert!(!backgrounds.contains(&format!("{name}-candidates.ocd").as_str()));
        for layer in &layers {
            let string = map
                .strings
                .iter()
                .find(|s| s.kind == 8 && s.text.starts_with(layer.as_str()))
                .unwrap();
            assert_eq!(string.text, format!("{layer}\ts0\tr1"));
        }
        assert_eq!(
            outcome.candidates,
            layers.iter().map(|l| ocad.join(l)).collect::<Vec<_>>()
        );
        let notes = &map.strings.iter().find(|s| s.kind == 1061).unwrap().text;
        assert!(
            notes.contains("github.com/HenryJobst/freemapper"),
            "{notes}"
        );
        let objects: usize = outcome
            .candidates
            .iter()
            .map(|path| {
                crate::ocd::read::read(&std::fs::read(path).unwrap())
                    .objects
                    .len()
            })
            .sum();
        assert!(objects > 7, "more than the outline in each layer");
        assert!(outcome.objects > 0);
    }

    #[test]
    fn export_ocad_counts_what_the_candidate_layers_lose() {
        use crate::sources::osm::{OsmFeature, OsmGeometry, features_to_geojson};
        let (dir, _cache_dir) = derived_school(&MapFetcher::default());
        let before = export_ocad(dir.path(), false).unwrap().skipped;
        // Water without an area: OCAD does not take it.
        let centre = fixture_area().centroid();
        let line = [0.0, 0.0001, 0.0001, 0.0].map(|d| LatLon {
            lat: centre.lat + d,
            ..centre
        });
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            features_to_geojson(&[OsmFeature {
                id: "way/1".into(),
                tags: vec![("natural".into(), "water".into())],
                geometry: OsmGeometry::Line(line.to_vec()),
            }]),
        )
        .unwrap();
        let after = export_ocad(dir.path(), true).unwrap().skipped;
        assert_eq!((before, after), (0, 1));
    }

    /// Adds a vereinfacht carport and a passage, 10 m east of the first stored building, to the
    /// stored buildings of a fetched project: the way every state but Berlin stores them.
    fn add_state_structures(dir: &Path) {
        let path = dir.join(BUILDINGS_RELPATH);
        let mut collection: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let points: Vec<(f64, f64)> = collection["features"][0]["geometry"]["coordinates"]
            .to_string()
            .trim_matches(['[', ']'])
            .split("],[")
            .map(|p| {
                let (e, n) = p.split_once(',').unwrap();
                (e.parse().unwrap(), n.parse().unwrap())
            })
            .collect();
        let east = points.iter().map(|p| p.0).fold(f64::MIN, f64::max);
        let north = points.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        let square = |id: &str, kind: &str, function: &str, offset: f64| {
            let (e, n) = (east + offset, north);
            serde_json::json!({
                "type": "Feature", "id": id,
                "geometry": {"type": "MultiPolygon", "coordinates": [[[
                    [e, n], [e + 6.0, n], [e + 6.0, n + 6.0], [e, n + 6.0], [e, n]]]]},
                "properties": {"oid": id, "aktualit": "2024-04-22T07:00:00Z",
                               "gebnutzbez": kind, "funktion": function}})
        };
        let features = collection["features"].as_array_mut().unwrap();
        features.push(square(
            "DEBBAL0000CARPORT",
            "Sonstiges Bauwerk oder sonstige Einrichtung",
            "Carport",
            10.0,
        ));
        features.push(square(
            "DEBBAL00PASSAGE",
            "Bauteil",
            "Durchfahrt im Gebäude",
            20.0,
        ));
        std::fs::write(path, collection.to_string()).unwrap();
    }

    #[test]
    fn ocad_export_has_state_canopies() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        add_state_structures(dir.path());
        let outcome = export_ocad(dir.path(), true).unwrap();
        let map = crate::ocd::read::read(&std::fs::read(&outcome.map).unwrap());
        assert!(map.objects.iter().any(|o| o.symbol == 521_000), "building");
        assert_eq!(
            map.objects.iter().filter(|o| o.symbol == 522_000).count(),
            1,
            "the carport is a map object"
        );
        // The passage is a candidate, in both OCAD and OOM, in the layer of the paths.
        let paths = &outcome.candidates[4];
        assert!(paths.to_string_lossy().ends_with("-candidates-paths.ocd"));
        let candidates = crate::ocd::read::read(&std::fs::read(paths).unwrap());
        assert_eq!(
            candidates
                .objects
                .iter()
                .filter(|o| o.symbol == 522_000)
                .count(),
            1,
            "the passage is a candidate"
        );
        let documents = starter_documents(dir.path()).unwrap();
        let set = MapKind::Schoolyard.symbol_set(1000);
        let sources: Vec<(String, String)> = documents
            .map
            .parts
            .iter()
            .flat_map(|p| &p.objects)
            .filter(|o| Some(o.symbol_id) == set.id_for_code("522"))
            .flat_map(|o| o.tags.clone())
            .filter(|(k, _)| k == "freemapper:source" || k == "freemapper:currency")
            .collect();
        assert_eq!(
            sources,
            [
                ("freemapper:source".to_string(), "alkis".to_string()),
                ("freemapper:currency".to_string(), "2024-04-22".to_string()),
            ]
        );
    }

    #[test]
    fn kept_map_without_state_canopies_is_reported() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        add_state_structures(dir.path());
        // A map from before the canopies: it has the ALKIS buildings, but no 522.
        let map = map_path(dir.path());
        std::fs::write(
            &map,
            format!("edited in OOM {ALKIS_SOURCE_TAG} {ORTHOPHOTO_RELPATH}"),
        )
        .unwrap();
        let run = |force: bool| {
            run_project(
                dir.path(),
                &fetcher,
                &cache,
                FetchMode::Offline,
                force,
                &mut |_| {},
            )
            .unwrap()
            .map
        };
        assert!(matches!(
            run(false),
            MapOutcome::Kept {
                missing_buildings: false,
                missing_canopies: true,
                ..
            }
        ));
        // Written again with force, the map has them.
        assert_eq!(run(true), MapOutcome::Written(map.clone()));
        assert!(matches!(
            run(false),
            MapOutcome::Kept {
                missing_canopies: false,
                ..
            }
        ));
    }

    #[test]
    fn export_ocad_names_files_in_ascii() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Straußberg Schule");
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        init_project(
            &dir,
            &fixture_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        let outcome = export_ocad(&dir, false).unwrap();
        assert_eq!(outcome.map.file_name().unwrap(), "Straussberg Schule.ocd");
        assert_eq!(
            outcome.candidates[0].file_name().unwrap(),
            "Straussberg Schule-candidates-terrain.ocd"
        );
        let map = crate::ocd::read::read(&std::fs::read(&outcome.map).unwrap());
        let background = map.strings.iter().find(|s| s.kind == 8).unwrap();
        assert_eq!(
            background.text,
            "Straussberg Schule-candidates-terrain.ocd\ts0\tr1"
        );
    }

    #[test]
    fn export_ocad_keeps_an_edited_ocd() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let first = export_ocad(dir.path(), false).unwrap();
        std::fs::write(&first.map, "edited in OCAD").unwrap();
        let kept = export_ocad(dir.path(), false).unwrap();
        assert!(kept.kept);
        assert_eq!(
            std::fs::read_to_string(&kept.map).unwrap(),
            "edited in OCAD"
        );
        assert!(kept.candidates.iter().all(|path| path.exists()));
        let replaced = export_ocad(dir.path(), true).unwrap();
        assert!(!replaced.kept);
        let backup = replaced.map.with_extension("ocd.bak");
        assert_eq!(std::fs::read_to_string(backup).unwrap(), "edited in OCAD");
        assert_eq!(&std::fs::read(&replaced.map).unwrap()[0..2], &[0xAD, 0x0C]);
    }

    #[test]
    fn run_keeps_the_map_but_rewrites_the_candidates() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let map = export_starter_project(dir.path(), false).unwrap();
        std::fs::write(&map, "edited in OOM").unwrap();
        for layer in CandidateLayer::ALL {
            std::fs::write(dir.path().join(layer.relpath()), "of the old area").unwrap();
        }
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let outcome = run(dir.path(), &fetcher, &cache, false);
        assert!(matches!(
            outcome.map,
            MapOutcome::Kept {
                old_candidates: false,
                ..
            }
        ));
        assert_eq!(std::fs::read_to_string(&map).unwrap(), "edited in OOM");
        let text = candidates_text(dir.path());
        assert_eq!(
            text.matches("way/992423119").count(),
            CandidateLayer::ALL.len(),
            "outline of the current area in every layer"
        );
        assert!(text.contains("way/1028507308"), "OSM candidates");
        // A kept map that does not name the old candidates template does not get it.
        assert!(!dir.path().join(OLD_CANDIDATES_RELPATH).exists());
    }

    #[test]
    fn a_kept_map_of_an_older_version_gets_its_candidates_template_refreshed() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let map = export_starter_project(dir.path(), false).unwrap();
        // A map of 0.23.0 names the one candidates template.
        let edited = r#"edited in OOM <template relpath="templates/candidates.omap">"#;
        std::fs::write(&map, edited).unwrap();
        let old = dir.path().join(OLD_CANDIDATES_RELPATH);
        std::fs::write(&old, "candidates of the old area").unwrap();
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let outcome = run(dir.path(), &fetcher, &cache, false);
        assert!(matches!(
            outcome.map,
            MapOutcome::Kept {
                old_candidates: true,
                ..
            }
        ));
        assert_eq!(std::fs::read_to_string(&map).unwrap(), edited);
        // The old file holds every candidate, the layers stand beside it.
        let documents = starter_documents(dir.path()).unwrap();
        assert_eq!(
            std::fs::read(&old).unwrap(),
            crate::project::export::document_bytes(&documents.candidates).unwrap()
        );
        let text = std::fs::read_to_string(&old).unwrap();
        assert!(text.contains("way/1028507308"), "OSM candidates");
        assert!(candidates_text(dir.path()).contains("way/1028507308"));
        // --force replaces the map and takes the old file away with it.
        run(dir.path(), &fetcher, &cache, true);
        assert!(!old.exists());
        assert!(map.with_extension("omap.bak").exists());
        let written = std::fs::read_to_string(&map).unwrap();
        assert!(!written.contains(OLD_CANDIDATES_RELPATH));
        assert!(written.contains(CandidateLayer::Terrain.relpath()));
    }

    /// Writes the OCAD map of `dir` as 0.23.0 did: with `<name>-candidates.ocd` as its one
    /// candidates background map, and that file beside it. Returns the map and the old file.
    fn ocad_map_of_0_23(dir: &Path) -> (PathBuf, PathBuf) {
        let first = export_ocad(dir, true).unwrap();
        let stem = first
            .map
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let old_name = format!("{stem}-candidates.ocd");
        let documents = starter_documents(dir).unwrap();
        let (bytes, _) = map_to_ocd(
            &documents.map,
            MapKind::Schoolyard,
            &[Background::Map {
                file_name: old_name.clone(),
                visible: true,
            }],
        )
        .unwrap();
        std::fs::write(&first.map, bytes).unwrap();
        let old = first.map.with_file_name(old_name);
        std::fs::write(&old, "candidates of 0.23.0").unwrap();
        (first.map, old)
    }

    /// The number of objects of the OCAD file `path`.
    fn ocd_objects(path: &Path) -> usize {
        crate::ocd::read::read(&std::fs::read(path).unwrap())
            .objects
            .len()
    }

    #[test]
    fn a_kept_ocad_map_that_names_the_old_candidates_file_gets_it_refreshed() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let (map, old) = ocad_map_of_0_23(dir.path());
        let before = std::fs::read(&map).unwrap();
        let kept = export_ocad(dir.path(), false).unwrap();
        assert!(kept.kept && kept.old_candidates);
        assert_eq!(std::fs::read(&map).unwrap(), before, "the map is kept");
        // The old file holds every candidate: the outline once, the layers have it in every layer.
        let layers: usize = kept.candidates.iter().map(|p| ocd_objects(p)).sum();
        assert_eq!(ocd_objects(&old) + CandidateLayer::ALL.len() - 1, layers);
    }

    #[test]
    fn a_kept_ocad_map_that_does_not_name_it_leaves_the_old_file_alone() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let first = export_ocad(dir.path(), false).unwrap();
        assert!(!first.old_candidates);
        let old = first.map.with_file_name(format!(
            "{}-candidates.ocd",
            first.map.file_stem().unwrap().to_string_lossy()
        ));
        // The kept map lists the layers; a stray old file is not written, and no note comes.
        let kept = export_ocad(dir.path(), false).unwrap();
        assert!(kept.kept && !kept.old_candidates);
        assert!(!old.exists());
        std::fs::write(&old, "stray").unwrap();
        let kept = export_ocad(dir.path(), false).unwrap();
        assert!(!kept.old_candidates);
        assert_eq!(std::fs::read_to_string(&old).unwrap(), "stray");
        // A map that is no OCD file names nothing.
        std::fs::write(&kept.map, "edited in OCAD").unwrap();
        assert!(!export_ocad(dir.path(), false).unwrap().old_candidates);
    }

    #[test]
    fn force_removes_the_old_candidates_files_and_a_restored_backup_heals() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let (map, old_ocd) = ocad_map_of_0_23(dir.path());
        let replaced = export_ocad(dir.path(), true).unwrap();
        assert!(!replaced.kept && !replaced.old_candidates);
        assert!(!old_ocd.exists());
        // The user restores the backup of the old map: the next run fills its candidates again.
        let backup = map.with_extension("ocd.bak");
        std::fs::copy(&backup, &map).unwrap();
        let healed = export_ocad(dir.path(), false).unwrap();
        assert!(healed.kept && healed.old_candidates);
        assert!(ocd_objects(&old_ocd) > 1);

        let old = dir.path().join(OLD_CANDIDATES_RELPATH);
        std::fs::write(&old, "candidates of 0.23.0").unwrap();
        export_starter_project(dir.path(), true).unwrap();
        assert!(!old.exists());
        for layer in CandidateLayer::ALL {
            assert!(dir.path().join(layer.relpath()).exists(), "{layer:?}");
        }
    }

    /// An A4 portrait frame on the centre of the map area of `dir`.
    fn frame_on_the_area(dir: &Path) -> PaperFrame {
        use crate::paper::{Orientation, PaperFormat};
        let centre = ProjectFile::load(dir).unwrap().area().unwrap().centroid();
        frame(
            PaperFormat::A4,
            Orientation::Portrait,
            centre.lon,
            centre.lat,
        )
    }

    /// Whether `bytes` is well-formed XML to its end.
    fn well_formed(bytes: &[u8]) -> bool {
        let mut reader = quick_xml::Reader::from_reader(bytes);
        let mut buf = Vec::new();
        loop {
            match reader.read_event_into(&mut buf) {
                Ok(quick_xml::events::Event::Eof) => return true,
                Ok(_) => buf.clear(),
                Err(_) => return false,
            }
        }
    }

    /// Every file under `dir` with its bytes, by its path relative to `dir`.
    fn files_of(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut folders = vec![dir.to_path_buf()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let bytes = std::fs::read(&path).unwrap();
                    files.insert(path.strip_prefix(dir).unwrap().to_path_buf(), bytes);
                }
            }
        }
        files
    }

    #[test]
    fn export_writes_the_paper_frame_template_and_the_new_map_names_it() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        set_paper_frames(dir.path(), &[frame_on_the_area(dir.path())]).unwrap();
        let map = export_starter_project(dir.path(), false).unwrap();
        let file = dir.path().join(PAPER_FRAME_RELPATH);
        let bytes = std::fs::read(&file).unwrap();
        assert!(well_formed(&bytes), "the template parses as XML");
        let text = String::from_utf8(bytes).unwrap();
        assert!(
            text.contains(r#"<t k="freemapper:source">paper-frame</t>"#),
            "{text}"
        );
        assert!(text.contains(r#"<t k="freemapper:paper">A4</t>"#));
        // The map names it after the candidate layers, hidden, at the opacity of a layer.
        let written = std::fs::read_to_string(&map).unwrap();
        let named = templates_of(&written);
        let mut expected = candidate_layer_files();
        expected.push(PAPER_FRAME_RELPATH.to_string());
        assert_eq!(named[named.len() - expected.len()..], expected, "{named:?}");
        let last = written.rfind("<ref template=").unwrap();
        assert!(
            written[last..].starts_with(&format!(
                r#"<ref template="{}" visible="false" opacity="0.7"/>"#,
                named.len() - 1
            )),
            "{}",
            &written[last..]
        );
        let documents = starter_documents(dir.path()).unwrap();
        let reference = documents.map.templates.last().unwrap();
        assert_eq!(reference.kind, TemplateKind::Map);
        assert!(!reference.visible && !reference.behind_map);
        assert_eq!(reference.opacity, CANDIDATE_LAYER_OPACITY);
        // The frame document shares the georeferencing of the candidates.
        let frames = documents.paper_frames.as_ref().unwrap();
        assert_eq!(frames.georef, documents.candidates.georef);
        assert_eq!(frames.parts[0].objects.len(), 1);
        assert!(documents.paper_frame_note().is_none());
    }

    #[test]
    fn the_written_paper_frame_template_passes_the_contract() {
        use crate::paper::{Orientation, PaperFormat};
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let centre = ProjectFile::load(dir.path())
            .unwrap()
            .area()
            .unwrap()
            .centroid();
        // As in the contract's fixture `paper-frames`: an A4 portrait and an A5 landscape frame.
        let frames = [
            frame(
                PaperFormat::A4,
                Orientation::Portrait,
                centre.lon,
                centre.lat,
            ),
            frame(
                PaperFormat::A5,
                Orientation::Landscape,
                centre.lon + 0.001,
                centre.lat,
            ),
        ];
        set_paper_frames(dir.path(), &frames).unwrap();
        let map = export_starter_project(dir.path(), false).unwrap();
        let map_xml = std::fs::read_to_string(&map).unwrap();
        let sidecar = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let frames_xml =
            std::fs::read_to_string(dir.path().join(freemapper_contract::tags::PAPER_FRAME_FILE))
                .unwrap();
        let violations = freemapper_contract::check_paper_frames(&frames_xml, &map_xml).unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
        let violations = freemapper_contract::check(&map_xml, &sidecar).unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
        // The template passes for no map: the rule NoPaperFrameInMap catches it.
        let as_map = freemapper_contract::check(&frames_xml, &sidecar).unwrap();
        assert!(
            as_map
                .iter()
                .any(|v| v.rule == freemapper_contract::Rule::NoPaperFrameInMap),
            "{as_map:#?}"
        );
    }

    #[test]
    fn export_without_frames_writes_no_template_and_the_map_names_none() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let map = export_starter_project(dir.path(), false).unwrap();
        assert!(!dir.path().join(PAPER_FRAME_RELPATH).exists());
        let written = std::fs::read_to_string(&map).unwrap();
        assert!(!written.contains("paper-frame"), "{written}");
        let documents = starter_documents(dir.path()).unwrap();
        assert!(documents.paper_frames.is_none());
        assert!(
            !documents
                .map
                .templates
                .iter()
                .any(|t| t.relpath == PAPER_FRAME_RELPATH)
        );
    }

    #[test]
    fn export_removes_a_stale_paper_frame_template() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        set_paper_frames(dir.path(), &[frame_on_the_area(dir.path())]).unwrap();
        let map = export_starter_project(dir.path(), false).unwrap();
        let file = dir.path().join(PAPER_FRAME_RELPATH);
        assert!(file.exists());
        // The frames are taken away: the next export takes the file and the reference away.
        set_paper_frames(dir.path(), &[]).unwrap();
        export_starter_project(dir.path(), true).unwrap();
        assert!(!file.exists());
        assert!(
            !std::fs::read_to_string(&map)
                .unwrap()
                .contains("paper-frame")
        );
        // A kept map loses the file too, and stays as it is.
        std::fs::write(&file, "frames of before").unwrap();
        let before = std::fs::read(&map).unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        write_starter_project(
            dir.path(),
            &documents,
            MapWrite::Keep {
                old_candidates: false,
            },
        )
        .unwrap();
        assert!(!file.exists());
        assert_eq!(std::fs::read(&map).unwrap(), before);
    }

    #[test]
    fn a_kept_map_stays_byte_identical_when_frames_are_added_and_the_file_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let first = run(dir.path(), &fetcher, &cache, false);
        assert!(matches!(first.map, MapOutcome::Written(_)));
        let map = map_path(dir.path());
        let before = std::fs::read(&map).unwrap();
        set_paper_frames(dir.path(), &[frame_on_the_area(dir.path())]).unwrap();
        let outcome = run(dir.path(), &fetcher, &cache, false);
        assert!(
            matches!(
                outcome.map,
                MapOutcome::Kept {
                    paper_frames: true,
                    ..
                }
            ),
            "{:?}",
            outcome.map
        );
        assert_eq!(
            std::fs::read(&map).unwrap(),
            before,
            "the map is not edited"
        );
        assert!(dir.path().join(PAPER_FRAME_RELPATH).exists());
        // A kept map that names the template already needs no word on it.
        let named = format!(r#"edited in OOM <template relpath="{PAPER_FRAME_RELPATH}">"#);
        std::fs::write(&map, &named).unwrap();
        let outcome = run(dir.path(), &fetcher, &cache, false);
        assert!(matches!(
            outcome.map,
            MapOutcome::Kept {
                paper_frames: false,
                ..
            }
        ));
        assert_eq!(std::fs::read_to_string(&map).unwrap(), named);
    }

    /// A derived sprint project with the setting `setting` and a photo cover that sees wood on
    /// the whole map area.
    fn photo_sprint(
        fetcher: &MapFetcher,
        setting: PhotoVegetation,
    ) -> (tempfile::TempDir, tempfile::TempDir) {
        let (dir, cache_dir) = derived_sprint(fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.photo_vegetation = setting;
        // As a fetch with the setting on records it.
        project.osm.as_mut().unwrap().residential = true;
        project.save(dir.path()).unwrap();
        write_cover(dir.path());
        (dir, cache_dir)
    }

    /// A photo cover that sees wood on the whole map area plus buffer.
    fn write_cover(dir: &Path) {
        let bbox = ProjectFile::load(dir).unwrap().bbox().unwrap();
        freemapper_sources::float_tiff::write_float_raster(
            &Raster::filled(GridSpec::covering(&bbox, 2.0), 1.0f32),
            dir,
            &dir.join(PHOTO_COVER_RELPATH),
            PHOTO_COVER_RELPATH,
        )
        .unwrap();
    }

    fn set_photo(dir: &Path, setting: PhotoVegetation) {
        set_photo_vegetation(dir, setting).unwrap();
    }

    fn from_photo(object: &MapObject) -> bool {
        object.tags.iter().any(|(_, v)| v == "photo-model")
    }

    #[test]
    fn off_leaves_the_map_documents_unchanged() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Off);
        let with_raster = starter_documents(dir.path()).unwrap();
        std::fs::remove_file(dir.path().join(PHOTO_COVER_RELPATH)).unwrap();
        let without = starter_documents(dir.path()).unwrap();
        assert!(with_raster.photo.is_empty());
        for (a, b) in [
            (&with_raster.map, &without.map),
            (&with_raster.candidates, &without.candidates),
        ] {
            assert_eq!(document_bytes(a).unwrap(), document_bytes(b).unwrap());
        }
        assert_eq!(with_raster.attribution_text, without.attribution_text);
        assert!(!with_raster.training.objects().any(from_photo));
    }

    #[test]
    fn the_photo_layer_is_written_named_and_removed_again() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Candidates);
        let layer = dir.path().join(PHOTO_LAYER_RELPATH);
        let credit = "Vegetation estimated from the orthophoto with a model of IGN";
        let attribution = || std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        let listed = || {
            crate::layers::list_layers(dir.path())
                .iter()
                .any(|l| l.name == "photo")
        };

        let documents = starter_documents(dir.path()).unwrap();
        assert!(!documents.photo.is_empty() && documents.photo.iter().all(from_photo));
        // The check print draws them, the map does not.
        assert!(pdf_objects(&documents, true).0.into_iter().any(from_photo));
        assert!(!pdf_objects(&documents, false).0.into_iter().any(from_photo));
        let map = export_starter_project_from(dir.path(), &documents, true).unwrap();
        let ocad = export_ocad_from(dir.path(), &documents, true).unwrap();
        let map_xml = std::fs::read_to_string(&map).unwrap();
        let sidecar = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let violations = freemapper_contract::check(&map_xml, &sidecar).unwrap();
        assert!(violations.is_empty(), "{violations:#?}");
        let mut expected = candidate_layer_files();
        expected.push(PHOTO_LAYER_RELPATH.to_string());
        let named = templates_of(&map_xml);
        assert_eq!(named[named.len() - expected.len()..], expected, "{named:?}");
        assert!(!map_xml.contains("photo-model"), "never on the base map");
        let text = std::fs::read_to_string(&layer).unwrap();
        let notes = |xml: &str| xml.split("</notes>").next().unwrap().to_string();
        assert!(notes(&text).contains(credit), "{}", notes(&text));
        // The outline of the map area first.
        let outline = text.find(">osm</t>").unwrap();
        assert!(outline < text.find(">photo-model</t>").unwrap());
        assert!(attribution().contains(credit));
        assert!(listed());
        let ocd = ocad
            .candidates
            .iter()
            .find(|p| p.to_string_lossy().ends_with("-candidates-photo.ocd"))
            .unwrap()
            .clone();
        assert!(ocd.exists());
        // A map written before does not name the layer.
        assert!(kept_map_photo_note(&documents, "<map/>").is_some());
        assert!(kept_map_photo_note(&documents, &map_xml).is_none());

        // Switched off: the raster of the last derive stays, the layer goes.
        set_photo(dir.path(), PhotoVegetation::Off);
        let map = export_starter_project(dir.path(), true).unwrap();
        assert!(dir.path().join(PHOTO_COVER_RELPATH).exists());
        assert!(!layer.exists() && !ocd.exists());
        assert!(
            !templates_of(&std::fs::read_to_string(map).unwrap())
                .contains(&PHOTO_LAYER_RELPATH.to_string())
        );
        assert!(!attribution().contains(credit));
        assert!(!listed());
    }

    #[test]
    fn only_training_puts_them_on_the_training_map() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Candidates);
        let on_training = || {
            export_training(dir.path(), true, false, PdfSources::Auto, false).unwrap();
            let map = std::fs::read_to_string(training_map_path(dir.path())).unwrap();
            let notes = map.split("</notes>").next().unwrap();
            let credited = notes.contains("a model of IGN (FLAIR, Etalab 2.0)");
            assert_eq!(credited, map.contains("photo-model"), "{notes}");
            map.contains("photo-model")
        };
        assert!(!on_training());
        set_photo(dir.path(), PhotoVegetation::Training);
        assert!(on_training());
    }

    /// The licence of the model (Etalab 2.0) asks for its credit where its areas are shown. The
    /// sheet of the training map and its PDF carry the line; the base map, which has no such
    /// area, does not.
    #[test]
    fn the_sheet_of_a_training_map_with_photo_areas_names_the_model() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Training);
        let documents = starter_documents(dir.path()).unwrap();
        let line = photo_margin_credit(documents.info.language);
        assert!(line.contains("IGN (FLAIR, Etalab 2.0)"), "{line}");
        assert!(!documents.info.attribution.iter().any(|l| l == line));
        // The line stands before that of freemapper, which stays last.
        let texts = training_info(&documents);
        let lines = &texts.attribution;
        assert_eq!(lines[lines.len() - 2], line, "{lines:?}");
        assert_eq!(lines.last(), documents.info.attribution.last());
        assert_eq!(lines.len(), documents.info.attribution.len() + 1);

        let written = export_training_from(
            dir.path(),
            &documents,
            false,
            false,
            PdfSources::Auto,
            false,
        )
        .unwrap();
        let map = std::fs::read_to_string(&written.map).unwrap();
        let after_notes = map.split("</notes>").nth(1).unwrap();
        assert!(after_notes.contains(line), "the sheet of the training map");
        let base = std::fs::read_to_string(map_path(dir.path())).unwrap_or_default();
        assert!(!base.contains(line));
        // The PDF is the one with the line, not the one with the sheet of the base map.
        let project = ProjectFile::load(dir.path()).unwrap();
        let (built, _, _) = build_training(dir.path(), &project, &documents);
        let drawn: Vec<&MapObject> = built
            .parts
            .iter()
            .filter(|p| p.name != SHEET_PART)
            .flat_map(|p| &p.objects)
            .collect();
        let pdf = |texts: &PeripheralInfo| {
            pdf_bytes(
                dir.path(),
                &project,
                &documents,
                texts,
                &drawn,
                false,
                PdfSources::Auto,
            )
            .unwrap()
        };
        assert!(pdf(&texts) != pdf(&documents.info));
        assert!(std::fs::read(&written.pdf).unwrap() == pdf(&texts));

        // As candidates only, the areas are not on the training map: no line.
        set_photo(dir.path(), PhotoVegetation::Candidates);
        let documents = starter_documents(dir.path()).unwrap();
        assert_eq!(training_info(&documents), documents.info);
    }

    /// Without residential land in OSM private gardens pass for open land: derive says so, once.
    #[test]
    fn derive_warns_when_the_map_area_has_no_residential_land() {
        let warned = |setting, residential, stored: bool| {
            let (dir, cache_dir) = fetched_residential(setting, residential);
            if !stored {
                std::fs::remove_file(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
            }
            let cache = Cache::new(cache_dir.path().to_path_buf());
            let mut notes = Vec::new();
            derive_project(dir.path(), &cache, &mut |n| notes.push(n.to_string())).unwrap();
            notes
                .iter()
                .filter(|n| n.contains("no residential land in this map area"))
                .count()
        };
        assert_eq!(warned(PhotoVegetation::Candidates, false, true), 1);
        assert_eq!(warned(PhotoVegetation::Candidates, true, true), 0);
        assert_eq!(warned(PhotoVegetation::Off, false, true), 0);
        assert_eq!(warned(PhotoVegetation::Candidates, false, false), 0);
    }

    /// The record says the fetch kept the residential land, but the file with it is gone.
    #[test]
    fn without_the_stored_osm_file_the_photo_draws_nothing() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Candidates);
        assert!(!starter_documents(dir.path()).unwrap().photo.is_empty());
        std::fs::remove_file(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
        assert!(starter_documents(dir.path()).unwrap().photo.is_empty());
    }

    /// The corners `(west, south, east, north)`, in degrees from the centre of the map area, as
    /// the nodes of a pbf with ids from `id`.
    fn ring_nodes(id: i64, corners: [f64; 4]) -> Vec<(i64, f64, f64)> {
        let c = fixture_area().centroid();
        let [w, s, e, n] = corners;
        [(s, w), (s, e), (n, e), (n, w)]
            .iter()
            .enumerate()
            .map(|(i, (lat, lon))| (id + i as i64, c.lat + lat, c.lon + lon))
            .collect()
    }

    const RESIDENTIAL_WAY: [f64; 4] = [-0.0012, -0.0008, -0.0002, 0.0008];
    const RESIDENTIAL_RELATION: [f64; 4] = [0.0002, -0.0008, 0.0012, 0.0008];
    const RELATION_HOLE: [f64; 4] = [0.0005, -0.0003, 0.0009, 0.0003];

    /// A sprint project with `setting`, fetched from an OSM extract with one path and, with
    /// `residential`, residential land as a closed way and as a relation with a hole.
    fn fetched_residential(
        setting: PhotoVegetation,
        residential: bool,
    ) -> (tempfile::TempDir, tempfile::TempDir) {
        use crate::fetch::test_support::osm_pbf_with;
        use crate::sources::osm::{EXTRACT_URL, STATE_URL};
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Sprint;
        project.scale_denominator = 4000;
        project.photo_vegetation = setting;
        project.save(dir.path()).unwrap();

        let nodes: Vec<(i64, f64, f64)> = [
            ring_nodes(1, RESIDENTIAL_WAY),
            ring_nodes(11, RESIDENTIAL_RELATION),
            ring_nodes(21, RELATION_HOLE),
            ring_nodes(31, [-0.0001, -0.0001, 0.0001, 0.0001]),
        ]
        .concat();
        let nodes: Vec<crate::fetch::test_support::PbfNode<'_>> = nodes
            .iter()
            .map(|&(id, lat, lon)| (id, lat, lon, &[] as &[(&str, &str)]))
            .collect();
        let path: &[(&str, &str)] = &[("highway", "path")];
        let land: &[(&str, &str)] = &[("landuse", "residential")];
        let relation: &[(&str, &str)] = &[("type", "multipolygon"), ("landuse", "residential")];
        let mut ways: Vec<crate::fetch::test_support::PbfWay<'_>> = vec![(100, &[31, 32], path)];
        let mut relations: Vec<crate::fetch::test_support::PbfRelation<'_>> = Vec::new();
        if residential {
            ways.push((101, &[1, 2, 3, 4, 1], land));
            ways.push((102, &[11, 12, 13, 14, 11], &[]));
            ways.push((103, &[21, 22, 23, 24, 21], &[]));
            relations.push((201, &[(102, "outer"), (103, "inner")], relation));
        }
        fetcher.insert(STATE_URL, b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec());
        fetcher.insert(EXTRACT_URL, osm_pbf_with(&nodes, &ways, &relations));
        fetch(dir.path(), &fetcher, &cache);
        (dir, cache_dir)
    }

    fn stored_osm_ids(dir: &Path) -> Vec<String> {
        let text = std::fs::read_to_string(dir.join(OSM_CANDIDATES_RELPATH)).unwrap();
        crate::sources::osm::features_from_geojson(&text)
            .unwrap()
            .into_iter()
            .map(|f| f.id)
            .collect()
    }

    /// The square metres of `corners` that the photo areas of `documents` paint.
    fn painted_m2(dir: &Path, documents: &StarterDocuments, corners: [f64; 4]) -> f64 {
        use geo::{Area as _, BooleanOps as _};
        let crs = ProjectFile::load(dir).unwrap().crs();
        let georef = &documents.map.georef;
        let ring: Vec<(f64, f64)> = ring_nodes(1, corners)
            .iter()
            .map(|&(_, lat, lon)| {
                let p = crs.forward(LatLon { lat, lon });
                (p.easting, p.northing)
            })
            .collect();
        let area = geo_types::Polygon::new(ring.into(), vec![]);
        documents
            .photo
            .iter()
            .filter_map(crate::build::geometry::object_polygon)
            .map(|polygon| {
                use geo::MapCoords as _;
                let painted = polygon.map_coords(|c| {
                    let p =
                        georef.map_to_projected(crate::omap::MapCoord::new(c.x as i32, c.y as i32));
                    geo_types::coord! { x: p.easting, y: p.northing }
                });
                painted.intersection(&area).unsigned_area()
            })
            .sum()
    }

    #[test]
    fn a_fetch_keeps_the_residential_land_for_the_photo_and_it_stays_unpainted() {
        let (dir, _cache_dir) = fetched_residential(PhotoVegetation::Candidates, true);
        assert_eq!(
            stored_osm_ids(dir.path()),
            ["way/100", "way/101", "relation/201"]
        );
        write_cover(dir.path());
        let documents = starter_documents(dir.path()).unwrap();
        for corners in [RESIDENTIAL_WAY, [0.0002, -0.0008, 0.0005, 0.0008]] {
            let over = painted_m2(dir.path(), &documents, corners);
            assert!(over < 5.0, "{over}");
        }
        // The hole of the relation is no residential land.
        assert!(painted_m2(dir.path(), &documents, RELATION_HOLE) > 500.0);
    }

    #[test]
    fn the_residential_land_is_kept_only_for_the_photo_and_draws_nothing() {
        let (off, _a) = fetched_residential(PhotoVegetation::Off, true);
        let (plain, _b) = fetched_residential(PhotoVegetation::Off, false);
        let stored = |dir: &Path| std::fs::read(dir.join(OSM_CANDIDATES_RELPATH)).unwrap();
        assert_eq!(stored(off.path()), stored(plain.path()));
        assert_eq!(stored_osm_ids(off.path()), ["way/100"]);
        let toml = std::fs::read_to_string(off.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(!toml.contains("residential"), "{toml}");
        // With the setting on and no raster yet, the map and the candidates are the same.
        let (on, _c) = fetched_residential(PhotoVegetation::Candidates, true);
        let (on, off) = (
            starter_documents(on.path()).unwrap(),
            starter_documents(off.path()).unwrap(),
        );
        let objects = |d: &MapDocument| {
            d.parts
                .iter()
                .filter(|p| p.name != SHEET_PART)
                .flat_map(|p| p.objects.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(objects(&on.map), objects(&off.map));
        assert_eq!(objects(&on.candidates), objects(&off.candidates));
    }

    /// Switched on after the fetch, the stored OSM data lack the residential land: no private
    /// garden may be painted, so derive says to fetch again and the export draws nothing.
    #[test]
    fn without_the_residential_land_of_a_fetch_the_photo_draws_nothing() {
        let (dir, cache_dir) = fetched_residential(PhotoVegetation::Off, true);
        set_photo(dir.path(), PhotoVegetation::Candidates);
        write_cover(dir.path());
        assert!(starter_documents(dir.path()).unwrap().photo.is_empty());
        let mut notes = Vec::new();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        derive_project(dir.path(), &cache, &mut |n| notes.push(n.to_string())).unwrap();
        assert!(
            notes.iter().any(|n| n.contains("residential land")),
            "{notes:?}"
        );
        assert!(!dir.path().join(PHOTO_COVER_RELPATH).exists());
    }

    /// An export over a kept map writes model areas; `ATTRIBUTION.txt` must name their model.
    #[test]
    fn the_photo_layer_beside_a_kept_map_is_credited() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Candidates);
        let file = dir.path().join("ATTRIBUTION.txt");
        std::fs::write(&file, "my own line\n").unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        write_photo_layer(dir.path(), &documents).unwrap();
        write_photo_layer(dir.path(), &documents).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, format!("my own line\n\n{PHOTO_ATTRIBUTION}\n"));
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_attribution_is_replaced_and_its_target_neither_read_into_it_nor_written() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Candidates);
        let outside = tempfile::tempdir().unwrap();
        let victim = victim(outside.path());
        let file = dir.path().join("ATTRIBUTION.txt");
        let _ = std::fs::remove_file(&file);
        std::os::unix::fs::symlink(&victim, &file).unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        write_photo_layer(dir.path(), &documents).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
        assert!(is_regular_file(&file));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("precious"), "{text}");
        assert!(text.contains(PHOTO_ATTRIBUTION), "{text}");
        assert!(text.contains(FREEMAPPER_CREDIT), "{text}");
    }

    #[test]
    fn an_unreadable_tree_cover_stops_the_photo_areas() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = photo_sprint(&fetcher, PhotoVegetation::Candidates);
        std::fs::write(dir.path().join(TREE_COVER_RELPATH), "broken").unwrap();
        assert!(starter_documents(dir.path()).is_err());
        set_photo(dir.path(), PhotoVegetation::Off);
        assert!(starter_documents(dir.path()).is_ok());
    }

    /// A raster of the project that is there and cannot be read (a derive that broke off) is
    /// not a missing one: the map is built without it, and a warning names the file. Before,
    /// a cut-off rock raster gave another map without a line: no cliff counted as seen in the
    /// orthophoto, and without the terrain no cliff had a height.
    #[test]
    fn a_stored_raster_that_cannot_be_read_is_told() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_sprint(&fetcher);
        let notes =
            |dir: &Path| -> Vec<Note> { starter_documents(dir).unwrap().data_notes().to_vec() };
        assert!(notes(dir.path()).is_empty(), "{:?}", notes(dir.path()));
        for relpath in [ROCK_SEEN_RELPATH, TERRAIN_MOSAIC_RELPATH] {
            let path = dir.path().join(relpath);
            let kept = std::fs::read(&path).ok();
            // A file that is not there is no warning.
            let _ = std::fs::remove_file(&path);
            assert!(notes(dir.path()).is_empty(), "{relpath}");
            std::fs::write(&path, b"II*\0 cut off").unwrap();
            let found = notes(dir.path());
            assert_eq!(found.len(), 1, "{relpath}: {found:?}");
            let text = found[0].to_string();
            assert!(found[0].is_warning(), "{text}");
            assert!(
                text.contains(relpath) && text.contains("cannot be read"),
                "{text}"
            );
            match kept {
                Some(bytes) => std::fs::write(&path, bytes).unwrap(),
                None => std::fs::remove_file(&path).unwrap(),
            }
        }
    }

    /// The training map reads the tree cover: a file that cannot be read is told there.
    #[test]
    fn a_tree_cover_that_cannot_be_read_is_told_by_the_training_map() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_sprint(&fetcher);
        std::fs::write(dir.path().join(TREE_COVER_RELPATH), b"II*\0 cut off").unwrap();
        let outcome = export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap();
        let told: Vec<String> = outcome
            .warnings
            .iter()
            .map(|n| n.to_string())
            .filter(|t| t.contains(TREE_COVER_RELPATH) && t.contains("cannot be read"))
            .collect();
        assert_eq!(told.len(), 1, "{:?}", outcome.warnings);
    }

    #[test]
    fn list_layers_names_paper_frame_only_when_the_file_exists() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let names = |dir: &Path| -> Vec<&'static str> {
            crate::layers::list_layers(dir)
                .iter()
                .map(|l| l.name)
                .collect()
        };
        let without = names(dir.path());
        assert!(!without.contains(&"paper-frame"), "{without:?}");
        set_paper_frames(dir.path(), &[frame_on_the_area(dir.path())]).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let with = names(dir.path());
        // After the candidate layers; every other layer keeps its name and order.
        let at = with.iter().position(|n| *n == "paper-frame").unwrap();
        assert_eq!(with[at - 1], "candidates-out-of-bounds", "{with:?}");
        let mut rest = with.clone();
        rest.remove(at);
        assert_eq!(rest, without);
        let layer = &crate::layers::list_layers(dir.path())[at];
        assert!(layer.ready);
        assert_eq!(
            layer.file,
            dir.path().join(PAPER_FRAME_RELPATH).display().to_string()
        );
    }

    #[test]
    fn a_frame_change_does_not_change_the_data_or_templates_other_than_its_own() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        export_starter_project(dir.path(), false).unwrap();
        let fingerprint = project_fingerprint(&ProjectFile::load(dir.path()).unwrap()).unwrap();
        let before = files_of(dir.path());
        set_paper_frames(dir.path(), &[frame_on_the_area(dir.path())]).unwrap();
        export_starter_project(dir.path(), true).unwrap();
        let after = files_of(dir.path());
        assert_eq!(
            project_fingerprint(&ProjectFile::load(dir.path()).unwrap()).unwrap(),
            fingerprint
        );
        let map = map_path(dir.path());
        let map = map.strip_prefix(dir.path()).unwrap();
        let changed: Vec<&PathBuf> = before
            .iter()
            .filter(|(path, bytes)| after.get(*path) != Some(bytes))
            .map(|(path, _)| path)
            .collect();
        let mut expected = [PathBuf::from(PROJECT_FILE_NAME), map.to_path_buf()];
        expected.sort();
        assert_eq!(changed, expected.iter().collect::<Vec<_>>());
        let added: Vec<&PathBuf> = after.keys().filter(|p| !before.contains_key(*p)).collect();
        let backup = map.with_extension("omap.bak");
        let mut expected = [PathBuf::from(PAPER_FRAME_RELPATH), backup];
        expected.sort();
        assert_eq!(added, expected.iter().collect::<Vec<_>>());
    }

    #[test]
    fn ocad_export_leaves_the_paper_frame_out_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let without = export_ocad(dir.path(), false).unwrap();
        assert!(
            !without
                .warnings
                .iter()
                .any(|n| n.id() == "warning-ocad-no-paper-frames"),
            "{:?}",
            without.warnings
        );
        set_paper_frames(dir.path(), &[frame_on_the_area(dir.path())]).unwrap();
        let outcome = export_ocad(dir.path(), true).unwrap();
        let notes: Vec<&Note> = outcome
            .warnings
            .iter()
            .filter(|n| n.id() == "warning-ocad-no-paper-frames")
            .collect();
        assert_eq!(notes.len(), 1, "{:?}", outcome.warnings);
        let map = crate::ocd::read::read(&std::fs::read(&outcome.map).unwrap());
        assert!(
            !map.strings
                .iter()
                .any(|s| s.kind == 8 && s.text.contains("paper-frame")),
            "no background map of the frames"
        );
        for entry in std::fs::read_dir(dir.path().join(OCAD_DIR)).unwrap() {
            let name = entry.unwrap().file_name();
            assert!(!name.to_string_lossy().contains("paper-frame"), "{name:?}");
        }
    }

    #[test]
    fn a_frame_beyond_the_range_of_oom_is_left_out_with_one_warning_per_run() {
        use crate::paper::{Orientation, PaperFormat};
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let near = frame_on_the_area(dir.path());
        // Some thousand kilometres south: beyond the 32-bit coordinates of OOM at 1:1000.
        let far = frame(PaperFormat::A3, Orientation::Landscape, near.lon, -60.0);
        set_paper_frames(dir.path(), &[near, far]).unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        assert_eq!(
            documents.paper_frames.as_ref().unwrap().parts[0]
                .objects
                .len(),
            1
        );
        let note = documents.paper_frame_note().unwrap();
        assert!(note.is_warning());
        assert_eq!(note.id(), "warning-paper-frames-left-out");
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let mut notes = Vec::new();
        run_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Online,
            false,
            &mut |n| notes.push(n),
        )
        .unwrap();
        let left_out = notes
            .iter()
            .filter(|n| n.id() == "warning-paper-frames-left-out")
            .count();
        assert_eq!(left_out, 1, "{notes:?}");
    }

    #[test]
    fn the_layers_together_hold_every_candidate_once() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let documents = starter_documents(dir.path()).unwrap();
        let candidates = &documents.candidates.parts[0].objects;
        assert!(candidates.len() > 2, "{}", candidates.len());
        let layers = documents.candidate_layers();
        let mut union: Vec<&MapObject> = Vec::new();
        for (_, doc) in &layers {
            let objects = &doc.parts[0].objects;
            assert_eq!(objects.first(), candidates.first(), "the outline first");
            union.extend(objects.iter().skip(1));
        }
        assert_eq!(union.len(), candidates.len() - 1);
        for object in &candidates[1..] {
            let at = union.iter().position(|o| *o == object).unwrap();
            union.remove(at);
        }
        // The files are the layer documents.
        export_starter_project(dir.path(), true).unwrap();
        for (layer, doc) in &layers {
            assert_eq!(
                std::fs::read(dir.path().join(layer.relpath())).unwrap(),
                crate::project::export::document_bytes(doc).unwrap(),
                "{layer:?}"
            );
        }
    }

    #[test]
    fn run_keeps_existing_map_and_refreshes_templates() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let map = export_starter_project(dir.path(), false).unwrap();
        std::fs::write(&map, "edited in OOM").unwrap();
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");

        let outcome = run(dir.path(), &fetcher, &cache, false);
        assert_eq!(
            outcome.map,
            MapOutcome::Kept {
                map: map.clone(),
                old_candidates: false,
                references_images: false,
                missing_buildings: true,
                missing_canopies: false,
                paper_frames: false,
            }
        );
        assert_eq!(std::fs::read_to_string(&map).unwrap(), "edited in OOM");
        assert!(dir.path().join(ORTHOPHOTO_RELPATH).exists());

        let replaced = run(dir.path(), &fetcher, &cache, true);
        assert_eq!(replaced.map, MapOutcome::Written(map.clone()));
        let again = run(dir.path(), &fetcher, &cache, false);
        assert_eq!(
            again.map,
            MapOutcome::Kept {
                map,
                old_candidates: false,
                references_images: true,
                missing_buildings: false,
                missing_canopies: false,
                paper_frames: false,
            }
        );
    }

    #[test]
    fn run_does_not_hint_when_there_are_no_buildings_to_add() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            crate::sources::alkis::test_support::page(&[], None),
        );
        run(dir.path(), &fetcher, &cache, false);
        let again = run(dir.path(), &fetcher, &cache, false);
        assert!(
            matches!(
                again.map,
                MapOutcome::Kept {
                    missing_buildings: false,
                    ..
                }
            ),
            "{:?}",
            again.map
        );
    }

    #[test]
    fn export_refuses_buildings_that_do_not_cover_the_area() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m += 40.0;
        project.save(dir.path()).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let err = export_starter_project(dir.path(), false).unwrap_err();
        assert!(matches!(err, ProjectError::BuildingsNotFetched), "{err:?}");
    }

    #[test]
    fn oversized_area_is_refused_before_downloading() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m = 2_500.0;
        project.save(dir.path()).unwrap();
        let fetcher = MapFetcher::default();
        let err = fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {})
            .unwrap_err();
        assert!(matches!(err, ProjectError::AreaTooLarge { .. }), "{err:?}");
        assert!(err.to_string().contains("buffer_m"), "{err}");
        assert_eq!(fetcher.calls.get(), 0);
    }

    fn fetched_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        serve_synthetic_tile(fetcher, school_tile(), "2026-01-26");
        fetch(dir.path(), fetcher, &cache);
        (dir, cache_dir, cache)
    }

    /// Writes the fixture of the CLI tests that run offline (`crates/freemapper-cli/tests/
    /// fixtures/offline-school/`): the fetched synthetic school project and its cache. Run it
    /// again when the layout of the project or the cache changes: `cargo test -p freemapper
    /// --lib write_the_offline_cli_fixture -- --ignored`.
    #[test]
    #[ignore = "a tool for the fixture of the CLI tests, not a test"]
    fn write_the_offline_cli_fixture() {
        fn copy_tree(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap().flatten() {
                let target = to.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    copy_tree(&entry.path(), &target);
                } else {
                    std::fs::copy(entry.path(), target).unwrap();
                }
            }
        }
        let out = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../freemapper-cli/tests/fixtures/offline-school");
        let _ = std::fs::remove_dir_all(&out);
        let fetcher = MapFetcher::default();
        let (dir, cache_dir, _cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.title = Some("Offline school".to_string());
        project.save(dir.path()).unwrap();
        copy_tree(dir.path(), &out.join("project"));
        copy_tree(cache_dir.path(), &out.join("cache"));
    }

    /// `cache` on one volume (with the project folder) that is `short` bytes too small for the
    /// next fetch of the project in `dir`: its downloads, the files derived from them and the
    /// reserve.
    fn cache_short_of(dir: &Path, cache: &Cache, short: u64) -> Cache {
        cache_short_of_kept(dir, cache, short, |_| true)
    }

    /// Runs `f` on a day on which the OSM extract of the fixtures (state of 2026-11-06) is still
    /// current. The tests whose outcome depends on whether that extract is due for an update
    /// run on it; on the real day they began to fail a week after the fixture was made.
    fn while_the_extract_is_current<R>(f: impl FnOnce() -> R) -> R {
        let at = NaiveDate::from_ymd_opt(2026, 11, 8)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        crate::clock::with_fixed(at, f)
    }

    /// [`cache_short_of`] the parts `kept` says: the others do not fit at all.
    fn cache_short_of_kept(
        dir: &Path,
        cache: &Cache,
        short: u64,
        kept: impl Fn(Part) -> bool,
    ) -> Cache {
        use crate::space::test_support::FixedSpace;
        let today = crate::clock::today();
        let mut estimate = crate::layers::estimate_download(dir, cache, today).unwrap();
        estimate.items.retain(|item| kept(item.part));
        let roomy = FixedSpace::everywhere("disk", u64::MAX / 2);
        let needed = crate::space::plan(&estimate, cache.root(), dir, &roomy)
            .unwrap()
            .volumes[0]
            .needed;
        let available = crate::space::RESERVE_BYTES + needed - short;
        cache
            .clone()
            .with_disk_space(std::sync::Arc::new(FixedSpace::everywhere(
                "disk", available,
            )))
    }

    /// A Brandenburg school project served with LGB tiles and the nDSM point cloud.
    fn strausberg_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        serve_synthetic_tile(fetcher, school_tile(), "2026-01-26");
        crate::fetch::test_support::serve_synthetic_ndsm(fetcher, school_tile());
        (dir, cache_dir, cache)
    }

    /// The raster fetch of every provider gets `skip_surface` the same way (through the
    /// environment of the fetch): on a disk without room for the surface model it asks for
    /// nothing of it, says so, and records none.
    #[test]
    fn skip_surface_reaches_every_backend() {
        type School = fn(&MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache);
        let providers: [(AdapterId, School); 10] = [
            (providers::LGB, strausberg_school),
            (providers::GEO_SN, dresden_school),
            (providers::LVERM_GEO, halle_school),
            (providers::LGV, eppendorf_school),
            (providers::HVBG, frankfurt_school),
            (providers::LVERM_GEO_SH, norderstedt_school),
            (providers::LAIV_MV, rostock_school),
            (providers::GEOBASIS_NRW, koeln_school),
            (providers::LGLN, hannover_school),
            (providers::LVERM_GEO_RP, koblenz_school),
        ];
        for (provider, school) in providers {
            // With room for everything: the requests of a whole fetch.
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = school(&fetcher);
            let (whole, _) = fetch(dir.path(), &fetcher, &cache);
            assert_eq!(whole.provider, Some(provider.clone()));
            let all: Vec<String> = fetcher.log.borrow().clone();
            // One byte short: the surface model is the first part to go after the point clouds.
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = school(&fetcher);
            let cache = cache_short_of_kept(dir.path(), &cache, 1, |p| p != Part::PointCloud);
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            assert!(
                messages
                    .iter()
                    .any(|m| m.starts_with("warning: freemapper skips the surface model")),
                "{provider:?}: {messages:?}"
            );
            let asked: Vec<String> = fetcher.log.borrow().clone();
            let extra: Vec<&String> = asked.iter().filter(|url| !all.contains(url)).collect();
            assert!(extra.is_empty(), "{provider:?} asked for more: {extra:?}");
            let left_out = all.iter().filter(|url| !asked.contains(url)).count();
            assert!(
                left_out > 0,
                "{provider:?} still asked for the surface model"
            );
            assert!(project.surface.is_none(), "{provider:?}");
            assert!(project.ndsm_tiles.is_empty(), "{provider:?}");
            assert!(
                !project
                    .tiles
                    .iter()
                    .any(|r| matches!(r.product, Product::ImageDsm | Product::SaxonyDsm)),
                "{provider:?}"
            );
            // What the run needs is there.
            assert!(
                project.orthophoto.is_some()
                    || project
                        .tiles
                        .iter()
                        .any(|r| r.product == Product::Orthophoto),
                "{provider:?}"
            );
        }
    }

    /// The checkpoint of a raster fetch writes the project file. When that fails (a folder that
    /// is gone, a full disk, a link that leads out of the project), the fetch ends with the same
    /// error as before the raster fetch took a `RasterProject`.
    #[test]
    fn a_failed_save_in_a_raster_fetch_is_the_write_error() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let region_bbox = project.region_bbox().unwrap();
        let gone = dir.path().join("gone");
        let direct = project.save(&gone).unwrap_err();
        let mut in_dir = ProjectDir {
            dir: &gone,
            project: &mut project,
            region_bbox,
        };
        let through = ProjectError::from(RasterProject::save(&mut in_dir).unwrap_err());
        assert!(
            matches!(through, ProjectError::Fetch(FetchError::Io(..))),
            "{through:?}"
        );
        assert_eq!(through.to_string(), direct.to_string());
    }

    /// The raster fetch ends with an `AdapterError`; the engine turns it back into the error it
    /// stands for, with the same words, so the caller words it as before.
    #[test]
    fn adapter_errors_map_back_to_the_same_project_error() {
        let io = |kind| std::io::Error::from(kind);
        let cases: Vec<(AdapterError, ProjectError)> = vec![
            (
                AdapterError::Fetch(FetchError::NotFound("https://example.invalid/x".into())),
                ProjectError::Fetch(FetchError::NotFound("https://example.invalid/x".into())),
            ),
            (
                AdapterError::Fetch(FetchError::Cancelled),
                ProjectError::Fetch(FetchError::Cancelled),
            ),
            (
                AdapterError::Io(
                    PathBuf::from("data/dgm1.tif"),
                    io(std::io::ErrorKind::NotFound),
                ),
                ProjectError::Io(
                    PathBuf::from("data/dgm1.tif"),
                    io(std::io::ErrorKind::NotFound),
                ),
            ),
            (
                AdapterError::Io(
                    PathBuf::from("data/dgm1.tif"),
                    io(std::io::ErrorKind::StorageFull),
                ),
                ProjectError::Io(
                    PathBuf::from("data/dgm1.tif"),
                    io(std::io::ErrorKind::StorageFull),
                ),
            ),
            (
                AdapterError::ProjectFile("missing field".into()),
                ProjectError::Toml("missing field".into()),
            ),
            (
                AdapterError::OrthophotoNotFetched,
                ProjectError::OrthophotoNotFetched,
            ),
            (
                AdapterError::TerrainNotFetched,
                ProjectError::TerrainNotFetched,
            ),
            (
                AdapterError::Engine(Box::new(ProjectError::NotFetched)),
                ProjectError::NotFetched,
            ),
        ];
        for (adapter, expected) in cases {
            let words = adapter.to_string();
            let back = ProjectError::from(adapter);
            assert_eq!(
                std::mem::discriminant(&back),
                std::mem::discriminant(&expected),
                "{back:?}"
            );
            assert_eq!(back.to_string(), expected.to_string());
            assert_eq!(words, expected.to_string());
            if let (ProjectError::Fetch(back), ProjectError::Fetch(expected)) = (&back, &expected) {
                assert_eq!(
                    std::mem::discriminant(back),
                    std::mem::discriminant(expected)
                );
            }
        }
    }

    #[test]
    fn the_vegetation_is_as_old_as_its_oldest_tile() {
        let record = |tile: &str, published: Option<&str>| PointCloudRecord {
            tile: tile.to_string(),
            url: String::new(),
            published: published.map(|day| day.parse().unwrap()),
        };
        // A lot flown in 2021 beside one made in 2018, and a tile that names no day.
        let tiles = [
            record("32655-5479", Some("2021-12-20")),
            record("32656-5479", Some("2018-08-08")),
            record("32657-5479", None),
        ];
        assert_eq!(
            export::vegetation_currency(&tiles),
            "2018-08-08".parse().ok()
        );
        assert_eq!(export::vegetation_currency(&tiles[2..]), None);
        assert_eq!(export::vegetation_currency(&[]), None);
    }

    #[test]
    fn derive_leaves_out_the_classes_the_provider_of_the_point_clouds_names() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 14).unwrap();
        let classes = |e: f64, n: f64, vegetation: bool| {
            let dir = tempfile::tempdir().unwrap();
            let area = utm32_area_at(e, n, 100.0);
            init_project(
                dir.path(),
                &area,
                MapKind::Schoolyard,
                None,
                false,
                date,
                None,
            )
            .unwrap();
            if !vegetation {
                refuse_vegetation(dir.path());
            }
            let project = ProjectFile::load(dir.path()).unwrap();
            left_out_classes(&project, &project.region_bbox().unwrap()).to_vec()
        };
        // The Schmausenbuck in Bavaria: cellar exits and synthetic ground.
        assert_eq!(classes(655_700.0, 5_479_700.0, true), [22, 23]);
        // Cologne: Geobasis NRW names no class of its own.
        assert!(classes(354_700.0, 5_642_650.0, true).is_empty());
        // With the vegetation off no point clouds are read.
        assert!(classes(655_700.0, 5_479_700.0, false).is_empty());
    }

    /// A state without point clouds: nothing is asked for, no vegetation file, and a line only
    /// when the vegetation is chosen.
    #[test]
    fn a_state_without_point_clouds_has_no_vegetation_step() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = dresden_school(&fetcher);
        let (project, mut messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.point_clouds.is_empty());
        assert!(
            !fetcher.log.borrow().iter().any(|url| url.contains("/als/")),
            "{:?}",
            fetcher.log.borrow()
        );
        derive_project(dir.path(), &cache, &mut |m| messages.push(m.to_string())).unwrap();
        assert!(!dir.path().join(VEGETATION_RELPATH).exists());
        assert!(
            !messages
                .iter()
                .any(|m| m.contains("laser point cloud") || m.contains("vegetation")),
            "{messages:?}"
        );
        // Chosen there, the vegetation cannot come: the fetch says so once.
        want_vegetation(dir.path());
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        let said = messages
            .iter()
            .filter(|m| m.contains("no laser point clouds for the vegetation here yet"))
            .count();
        assert_eq!(said, 1, "{messages:?}");
    }

    #[test]
    fn parts_that_do_not_fit_are_skipped_with_a_warning() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        want_vegetation(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        crate::fetch::test_support::serve_synthetic_ndsm(&fetcher, school_tile());
        // The point clouds go first; one byte short of the rest, the surface model goes too.
        let cache = cache_short_of_kept(
            dir.path(),
            &Cache::new(cache_dir.path().to_path_buf()),
            1,
            |part| part != Part::PointCloud,
        );
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m.starts_with(
                "warning: freemapper skips the laser point clouds for the vegetation candidates"
            )),
            "{messages:?}"
        );
        assert!(project.point_clouds.is_empty());
        let warning = messages
            .iter()
            .find(|m| {
                m.starts_with("warning: freemapper skips the surface model for the nDSM template for lack of disk space. It needs ")
            })
            .unwrap_or_else(|| panic!("{messages:?}"));
        assert!(
            warning.contains(&format!("but {} has only ", cache_dir.path().display()))
                && warning.ends_with(
                    " free beyond the 1.0 GB reserve. Free some space and run `freemapper fetch` again"
                ),
            "{warning}"
        );
        // Nothing of the surface model was downloaded, and no bDOM stands in for it.
        let ndsm_url = freemapper_adapters_de::lgb::ndsm_tile_url(school_tile());
        assert!(!fetcher.log.borrow().contains(&ndsm_url));
        assert!(!cache.has_ndsm(school_tile()));
        assert!(project.ndsm_tiles.is_empty());
        assert!(!project.tiles.iter().any(|r| r.product == Product::ImageDsm));
        // The parts the run needs are all there.
        assert!(
            project
                .tiles
                .iter()
                .any(|r| r.product == Product::Orthophoto)
        );
        assert!(project.tiles.iter().any(|r| r.product == Product::Dtm));
        assert!(project.osm.is_some() && project.buildings.is_some());
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(!dir.path().join(NDSM_RELPATH).exists());
    }

    #[test]
    fn fetch_with_just_enough_space_skips_nothing() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        crate::fetch::test_support::serve_synthetic_ndsm(&fetcher, school_tile());
        let cache = cache_short_of(dir.path(), &Cache::new(cache_dir.path().to_path_buf()), 0);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !messages.iter().any(|m| m.contains("disk space")),
            "{messages:?}"
        );
        assert_eq!(project.ndsm_tiles.len(), 1);
    }

    #[test]
    fn required_part_that_does_not_fit_stops_the_fetch_before_downloading() {
        use crate::space::test_support::FixedSpace;
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let space = FixedSpace::everywhere("disk", crate::space::RESERVE_BYTES + (1 << 20));
        let cache =
            Cache::new(cache_dir.path().to_path_buf()).with_disk_space(std::sync::Arc::new(space));
        let err = fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {})
            .unwrap_err();
        assert!(matches!(err, ProjectError::NotEnoughSpace(_)), "{err:?}");
        assert!(
            err.to_string()
                .starts_with("not enough disk space for the ALKIS and OSM map data. It needs "),
            "{err}"
        );
        assert_eq!(fetcher.calls.get(), 0);
        // Offline nothing is downloaded, so nothing is checked.
        let offline = fetch_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(
            !matches!(offline, ProjectError::NotEnoughSpace(_)),
            "{offline:?}"
        );
    }

    #[test]
    fn skipped_osm_update_keeps_the_cached_extract() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        // The cached extract is a month old, so the next fetch would download a newer one.
        let osm_dir = cache.osm_dir();
        let cached = std::fs::read_dir(&osm_dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.to_string_lossy().ends_with(".osm.pbf"))
            .unwrap();
        let name = cached.file_name().unwrap().to_string_lossy().to_string();
        let old = osm_dir.join(name.replace("2026-11-06", "2026-10-01"));
        assert_ne!(old, cached);
        std::fs::rename(&cached, &old).unwrap();
        let cache = cache_short_of(dir.path(), &cache, 1);
        fetcher.log.borrow_mut().clear();
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m.starts_with(
                "warning: freemapper skips the update of the cached OSM extract for lack of disk space. It needs "
            )),
            "{messages:?}"
        );
        let log = fetcher.log.borrow();
        assert!(
            !log.iter()
                .any(|u| u == crate::sources::osm::EXTRACT_URL
                    || u == crate::sources::osm::STATE_URL),
            "{log:?}"
        );
        assert!(old.exists());
        assert!(project.osm.is_some());
    }

    #[test]
    fn skipped_surface_model_keeps_the_stored_one() {
        while_the_extract_is_current(|| {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = halle_school(&fetcher);
            let (before, _) = fetch(dir.path(), &fetcher, &cache);
            let stored = before.surface.clone().expect("a surface model");
            let cache = cache_short_of(dir.path(), &cache, 1);
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            assert!(
                messages
                    .iter()
                    .any(|m| m.starts_with("warning: freemapper skips the surface model")),
                "{messages:?}"
            );
            let kept = format!(
                "freemapper keeps the surface model fetched on {} for the nDSM template",
                stored.fetched
            );
            assert!(messages.contains(&kept), "{messages:?}");
            assert_eq!(project.surface, Some(stored));
            assert!(dir.path().join(SURFACE_RELPATH).exists());
        });
    }

    #[test]
    fn skipped_surface_model_keeps_the_cached_geosn_tiles() {
        while_the_extract_is_current(|| {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = dresden_school(&fetcher);
            let (before, _) = fetch(dir.path(), &fetcher, &cache);
            let dsm: Vec<TileRecord> = before
                .tiles
                .iter()
                .filter(|r| r.product == Product::SaxonyDsm)
                .cloned()
                .collect();
            assert_eq!(dsm.len(), 2, "{:?}", before.tiles);
            // One surface tile is gone from the cache; the other stays.
            let path = |r: &TileRecord| {
                cache.tile_path(
                    Product::SaxonyDsm,
                    TileId::parse(&r.tile).unwrap(),
                    r.published,
                )
            };
            std::fs::remove_file(path(&dsm[0])).unwrap();
            let cache = cache_short_of(dir.path(), &cache, 1);
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            assert!(
                messages
                    .iter()
                    .any(|m| m.starts_with("warning: freemapper skips the surface model")),
                "{messages:?}"
            );
            let kept = format!(
                "freemapper keeps the cached surface model of tile {} for the nDSM template",
                dsm[1].tile
            );
            assert!(messages.contains(&kept), "{messages:?}");
            assert!(!path(&dsm[0]).exists());
            let now: Vec<&TileRecord> = project
                .tiles
                .iter()
                .filter(|r| r.product == Product::SaxonyDsm)
                .collect();
            assert_eq!(now, [&dsm[1]]);
        });
    }

    #[test]
    fn skipped_surface_model_of_hamburg_keeps_the_stored_one() {
        while_the_extract_is_current(|| {
            use freemapper_adapters_de::lgv::Model;
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
            let (before, _) = fetch(dir.path(), &fetcher, &cache);
            let stored = before.surface.clone().expect("a surface model");
            // The bDOM tiles are no longer cached, so the next fetch would read them again.
            let bdom = Model::Bdom.tile_cache_file(
                &cache,
                TileId::parse("33000-5000").unwrap(),
                Model::Bdom.archive_url(),
            );
            let bdom_dir = bdom.parent().unwrap();
            std::fs::remove_dir_all(bdom_dir).unwrap();
            let cache = cache_short_of(dir.path(), &cache, 1);
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            assert!(
                messages
                    .iter()
                    .any(|m| m.starts_with("warning: freemapper skips the surface model")),
                "{messages:?}"
            );
            let kept = format!(
                "freemapper keeps the surface model fetched on {} for the nDSM template",
                stored.fetched
            );
            assert!(messages.contains(&kept), "{messages:?}");
            assert!(!bdom_dir.exists());
            assert_eq!(project.surface, Some(stored));
            assert!(dir.path().join(SURFACE_RELPATH).exists());
        });
    }

    /// Hamburg reads the surface model for the area. When that fails, a stored one that covers
    /// the area stays and the warning says so; one of another area goes with its file.
    #[test]
    fn hamburg_bdom_failure_keeps_a_covering_surface_and_drops_another() {
        use freemapper_adapters_de::lgv::Model;
        for shrink in [false, true] {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
            fetch(dir.path(), &fetcher, &cache);
            if shrink {
                let mut project = ProjectFile::load(dir.path()).unwrap();
                project.surface.as_mut().unwrap().bbox[2] -= 50.0;
                project.save(dir.path()).unwrap();
            }
            // A fresh cache: the bDOM must be read again, and its archive fails.
            let cache_dir = tempfile::tempdir().unwrap();
            let cache = Cache::new(cache_dir.path().to_path_buf());
            fetcher
                .failing
                .borrow_mut()
                .push(Model::Bdom.archive_url().to_string());
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            let unavailable = format!("warning: {} unavailable", Model::Bdom.label());
            let warning = messages
                .iter()
                .find(|m| m.starts_with(&unavailable))
                .unwrap_or_else(|| panic!("{messages:?}"));
            if shrink {
                assert!(warning.ends_with("no nDSM template"), "{warning}");
                assert!(project.surface.is_none());
                assert!(!dir.path().join(SURFACE_RELPATH).exists());
            } else {
                assert!(
                    warning.contains("kept the surface model fetched on"),
                    "{warning}"
                );
                assert!(project.surface.is_some());
                assert!(dir.path().join(SURFACE_RELPATH).exists());
            }
        }
    }

    /// With everything of the area fetched nothing is left to download: 0 MB, not the -0.0
    /// that the sum of nothing is.
    #[test]
    fn an_estimate_with_everything_fetched_totals_zero() {
        while_the_extract_is_current(|| {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = strausberg_school(&fetcher);
            fetch(dir.path(), &fetcher, &cache);
            let today = crate::clock::today();
            let estimate = crate::layers::estimate_download(dir.path(), &cache, today).unwrap();
            assert!(
                estimate.items.iter().all(|i| i.cached),
                "{:?}",
                estimate.items
            );
            assert_eq!(estimate.total_megabytes.to_string(), "0");
        });
    }

    #[test]
    fn stored_files_of_the_area_count_in_place() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rostock_school(&fetcher);
        let today = chrono::Local::now().date_naive();
        let before = crate::layers::estimate_download(dir.path(), &cache, today).unwrap();
        assert!(before.in_place.is_empty(), "{:?}", before.in_place);
        fetch(dir.path(), &fetcher, &cache);
        let after = crate::layers::estimate_download(dir.path(), &cache, today).unwrap();
        assert_eq!(
            after.in_place,
            [Part::Terrain, Part::Orthophoto, Part::Surface]
        );
        // The stored orthophoto is reused while its flight date stays; the height models are
        // requested again.
        let orthophoto = after
            .items
            .iter()
            .find(|i| i.part == Part::Orthophoto)
            .unwrap();
        assert!(orthophoto.cached, "{orthophoto:?}");
        let terrain = after
            .items
            .iter()
            .find(|i| i.part == Part::Terrain)
            .unwrap();
        assert!(!terrain.cached, "{terrain:?}");
    }

    #[test]
    fn skipped_surface_model_of_an_area_provider_keeps_the_stored_one() {
        while_the_extract_is_current(|| {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = rostock_school(&fetcher);
            let (before, _) = fetch(dir.path(), &fetcher, &cache);
            let stored = before.surface.clone().expect("a surface model");
            let cache = cache_short_of(dir.path(), &cache, 1);
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            assert!(
                messages
                    .iter()
                    .any(|m| m.starts_with("warning: freemapper skips the surface model")),
                "{messages:?}"
            );
            assert!(
                !messages
                    .iter()
                    .any(|m| m.starts_with("reading the") && m.contains("DOM")),
                "{messages:?}"
            );
            let kept = format!(
                "freemapper keeps the surface model fetched on {} for the nDSM template",
                stored.fetched
            );
            assert!(messages.contains(&kept), "{messages:?}");
            assert_eq!(project.surface, Some(stored));
            assert!(dir.path().join(SURFACE_RELPATH).exists());
        });
    }

    /// A schoolyard project around the Helene-Haeusler-Schule, Berlin-Prenzlauer Berg (tile
    /// 33392-5820), served with LGB rasters and the Berlin ALKIS fixtures.
    fn berlin_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: e,
                northing: n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(392_750.0, 5_820_800.0),
            corner(392_850.0, 5_820_800.0),
            corner(392_850.0, 5_820_900.0),
            corner(392_750.0, 5_820_900.0),
            corner(392_750.0, 5_820_800.0),
        ];
        let area = MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        init_project(
            dir.path(),
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        let tile = crate::tiles::TileId::parse("33392-5820").unwrap();
        serve_synthetic_tile(fetcher, tile, "2026-01-26");
        fetcher.insert_prefix(
            freemapper_adapters_de::berlin::BUILDINGS_SERVICE,
            freemapper_adapters_de::berlin::test_support::BUILDINGS
                .as_bytes()
                .to_vec(),
        );
        fetcher.insert_prefix(
            freemapper_adapters_de::berlin::LAND_USE_SERVICE,
            freemapper_adapters_de::berlin::test_support::LAND_USE
                .as_bytes()
                .to_vec(),
        );
        serve_k5(fetcher, &ProjectFile::load(dir.path()).unwrap());
        (dir, cache_dir, cache)
    }

    /// A schoolyard project around the Evangelisches Kreuzgymnasium Dresden (straddling the 2 km
    /// tile edge E 416 000), served with synthetic GeoSN data.
    fn dresden_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: e,
                northing: n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(415_878.0, 5_655_655.0),
            corner(416_069.0, 5_655_655.0),
            corner(416_069.0, 5_655_834.0),
            corner(415_878.0, 5_655_834.0),
            corner(415_878.0, 5_655_655.0),
        ];
        let area = MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_saxony(fetcher, &project.bbox().unwrap());
        (dir, cache_dir, cache)
    }

    #[test]
    fn saxony_project_fetches_geosn_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = dresden_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        let products: Vec<(Product, &str)> = project
            .tiles
            .iter()
            .map(|r| (r.product, r.tile.as_str()))
            .collect();
        assert_eq!(
            products,
            [
                (Product::SaxonyDtm, "33414-5654"),
                (Product::SaxonyDtm, "33416-5654"),
                (Product::SaxonyDsm, "33414-5654"),
                (Product::SaxonyDsm, "33416-5654"),
            ]
        );
        assert!(project.ndsm_tiles.is_empty());
        let orthophoto = project.orthophoto.clone().expect("WMS orthophoto recorded");
        assert_eq!(orthophoto.flight.as_deref(), Some("19.03. + 07.04.2024"));
        assert!(dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
        assert_eq!(project.buildings.as_ref().unwrap().count, 3);
        assert_eq!(project.buildings.unwrap().regions, [regions::SAXONY]);
        assert_eq!(project.land_use.unwrap().regions, [regions::SAXONY]);
        assert!(
            messages.iter().any(|m| m == "3 ALKIS buildings"),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Saxony from 2026-11-06"),
            "{messages:?}"
        );
        assert!(
            !messages.iter().any(|m| m.contains("geobasis-bb")),
            "{messages:?}"
        );
    }

    #[test]
    fn saxony_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = dresden_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        let ortho = image::open(dir.path().join(ORTHOPHOTO_RELPATH))
            .unwrap()
            .to_rgb8();
        let centre = ortho.get_pixel(ortho.width() / 2, ortho.height() / 2).0;
        assert!(centre[1] > 150 && centre[0] < 60, "{centre:?}");
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    #[test]
    fn saxony_attribution_names_geosn() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = dresden_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(attribution.contains(GEOSN_ATTRIBUTION), "{attribution}");
        assert!(!attribution.contains("GeoBasis-DE/LGB"), "{attribution}");
        let project = ProjectFile::load(dir.path()).unwrap();
        assert!(attribution_lines(&project, &[]).contains(&GEOSN_ATTRIBUTION.to_string()));
    }

    #[test]
    fn brandenburg_project_is_unchanged() {
        let fetcher = MapFetcher::default();
        let (dir, cache_dir, cache) = fetched_school(&fetcher);
        let foreign = fetcher
            .log
            .borrow()
            .iter()
            .filter(|url| url.contains("sachsen") || url.contains("berlin.de"))
            .cloned()
            .collect::<Vec<_>>();
        assert!(foreign.is_empty(), "{foreign:?}");
        assert!(
            cache
                .tile_path(Product::Dtm, school_tile(), "2026-01-26".parse().unwrap())
                .starts_with(cache_dir.path().join("lgb"))
        );
        assert!(
            cache
                .osm_dir()
                .join("brandenburg_2026-11-06.osm.pbf")
                .exists()
        );
        let project = ProjectFile::load(dir.path()).unwrap();
        assert!(project.orthophoto.is_none());
        assert!(
            project
                .tiles
                .iter()
                .all(|r| r.product.provider() == freemapper_adapters_de::lgb::TileProvider::Lgb)
        );
        assert!(
            !attribution_lines(&project, &[])
                .iter()
                .any(|l| l.contains("GeoSN"))
        );
    }

    #[test]
    fn unchanged_wms_orthophoto_is_reused() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = dresden_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        fetcher.log.borrow_mut().clear();
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !fetcher
                .log
                .borrow()
                .iter()
                .any(|url| url.contains("REQUEST=GetMap")),
            "{:?}",
            fetcher.log.borrow()
        );
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("orthophoto unchanged")),
            "{messages:?}"
        );
    }

    #[test]
    fn moving_to_brandenburg_removes_the_wms_orthophoto() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = dresden_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        assert!(dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
        set_map_area(dir.path(), &fixture_area()).unwrap();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetch(dir.path(), &fetcher, &cache);
        assert!(!dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
        assert!(
            !dir.path()
                .join(WMS_ORTHOPHOTO_RELPATH)
                .with_extension("jgw")
                .exists()
        );
        assert!(ProjectFile::load(dir.path()).unwrap().orthophoto.is_none());
    }

    #[test]
    fn border_area_skips_tiles_outside_the_raster_region() {
        // Centre in Brandenburg; the 1 km tile south of it lies in Saxony and LGB does not
        // publish it.
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let corner = |e: f64, n: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: e,
                northing: n,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(410_400.0, 5_691_020.0),
            corner(410_600.0, 5_691_020.0),
            corner(410_600.0, 5_691_250.0),
            corner(410_400.0, 5_691_250.0),
            corner(410_400.0, 5_691_020.0),
        ];
        let area = MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project =
            init_project(dir.path(), &area, MapKind::Sprint, None, false, date, None).unwrap();
        assert!(crate::tiles::tiles_covering(&project.bbox().unwrap()).len() > 1);
        let fetcher = MapFetcher::default();
        let tile = crate::tiles::TileId::parse("33410-5691").unwrap();
        serve_synthetic_tile(&fetcher, tile, "2026-01-26");
        // Saxon ALKIS and the Saxony extract (empty answers are fine here).
        fetcher.insert_prefix(
            &freemapper_sources::wfs::GEOSN.url,
            include_bytes!("../../../tests/fixtures/saxony-empty.gml").to_vec(),
        );
        let saxony = crate::sources::osm::extract_of("saxony", 0);
        fetcher.insert(
            &saxony.state_url(),
            b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
        );
        fetcher.insert(
            &saxony.url(),
            std::fs::read(crate::fetch::test_support::OSM_FIXTURE).unwrap(),
        );
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        let tiles: Vec<&str> = project.tiles.iter().map(|r| r.tile.as_str()).collect();
        assert_eq!(tiles, ["33410-5691", "33410-5691"], "{messages:?}");
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
    }

    #[test]
    fn offline_saxony_uses_the_stored_orthophoto() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = dresden_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let offline = MapFetcher::default();
        let project = fetch_project(
            dir.path(),
            &offline,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert!(project.orthophoto.is_some());
        assert_eq!(offline.calls.get(), 0);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
    }

    /// A rectangle `half` metres each way around the EPSG:25832 point `(e, n)`, as a map area.
    fn utm32_area_at(e: f64, n: f64, half: f64) -> MapArea {
        let corner = |de: f64, dn: f64| {
            let p = crate::crs::Crs::Utm32
                .inverse(crate::crs::ProjectedPoint {
                    easting: e + de,
                    northing: n + dn,
                })
                .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-half, -half),
            corner(half, -half),
            corner(half, half),
            corner(-half, half),
            corner(-half, -half),
        ];
        MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap()
    }

    /// A schoolyard project of `area`, served with synthetic Geobasis NRW data: the rasters,
    /// the NRW ALKIS fixtures (and the Hesse ones) and every OSM extract the area needs.
    fn nrw_project_of(
        fetcher: &MapFetcher,
        area: &MapArea,
    ) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_nrw(fetcher, &project.bbox().unwrap());
        // The double serves no point clouds.
        refuse_vegetation(dir.path());
        use freemapper_sources::wfs::{self as alkis_wfs, test_support as fixtures};
        for (service, buildings, land_use) in [
            (
                alkis_wfs::GEOBASIS_NRW,
                fixtures::NRW_BUILDINGS,
                fixtures::NRW_LAND_USE,
            ),
            (
                alkis_wfs::HVBG,
                fixtures::HE_BUILDINGS,
                fixtures::HE_LAND_USE,
            ),
        ] {
            for (type_name, body) in [
                (service.buildings_type, buildings),
                (service.land_use_type, land_use),
            ] {
                fetcher.insert_prefix(
                    &format!(
                        "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                        service.url
                    ),
                    body.as_bytes().to_vec(),
                );
            }
        }
        for extract in
            crate::sources::osm::extracts_for(&project.region_bbox().unwrap(), &mut |_| {})
        {
            fetcher.insert(
                &extract.state_url(),
                b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
            );
            fetcher.insert(
                &extract.url(),
                std::fs::read(crate::fetch::test_support::OSM_FIXTURE).expect("OSM fixture"),
            );
        }
        (dir, cache_dir, cache)
    }

    /// The Hildegard-von-Bingen-Gymnasium, Köln (25832 E 354700 / N 5642650), 200 m square.
    fn koeln_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        nrw_project_of(fetcher, &utm32_area_at(354_700.0, 5_642_650.0, 100.0))
    }

    #[test]
    fn nrw_project_fetches_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.provider, Some(providers::GEOBASIS_NRW));
        assert!(project.tiles.is_empty() && project.ndsm_tiles.is_empty());
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("11.05.2025")
        );
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2022-02-12"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2022-02-12"));
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::NORDRHEIN_WESTFALEN]
        );
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract North Rhine-Westphalia, Köln from 2026-11-06"),
            "{messages:?}"
        );
        assert!(
            !messages.iter().any(|m| m.starts_with("warning")),
            "{messages:?}"
        );
        // The tree cadastre of Köln (ADR 0065): metres without a CRS name.
        let stored = std::fs::read_to_string(dir.path().join("data/trees/koeln.geojson")).unwrap();
        let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
        let tree = &stored["features"][0]["geometry"]["coordinates"];
        assert!(tree[0].as_f64().unwrap() > 300_000.0, "{stored}");
    }

    #[test]
    fn nrw_dom1_failure_keeps_the_project_without_an_ndsm() {
        use freemapper_adapters_de::geobasis_nrw::{Model, meta_url};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        fetcher.failing.borrow_mut().push(meta_url(Model::Dom1));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.terrain.is_some() && project.surface.is_none());
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: surface model (Geobasis NRW DOM1) unavailable")),
            "{messages:?}"
        );
        assert!(!dir.path().join(SURFACE_RELPATH).exists());
    }

    #[test]
    fn nrw_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    /// Serves the NRW point-cloud index and one tile under the Cologne school: dense bushes 1.6 m
    /// above the synthetic terrain on 30 m × 30 m west of the school.
    fn serve_nrw_point_cloud(fetcher: &MapFetcher) {
        use freemapper_adapters_de::nrw_3dm::{INDEX_URL, tile_url};
        use las::point::Classification;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.laz");
        let mut builder = las::Builder::from((1, 4));
        builder.point_format.is_compressed = true;
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(300_000.0),
            y: transform(5_600_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        // The terrain of `serve_synthetic_nrw` rises 0.01 m per metre east from 20 m at the tile's
        // west edge.
        let terrain = |e: f64| 20.0 + (e - 354_000.0) * 0.01;
        for i in 0..60 {
            for j in 0..60 {
                let (e, n) = (
                    354_660.25 + f64::from(i) * 0.5,
                    5_642_610.25 + f64::from(j) * 0.5,
                );
                let ground = (i + j) % 10 == 0;
                writer
                    .write_point(las::Point {
                        x: e,
                        y: n,
                        z: terrain(e) + if ground { 0.0 } else { 1.6 },
                        classification: if ground {
                            Classification::Ground
                        } else {
                            Classification::new(20).unwrap()
                        },
                        number_of_returns: 2,
                        return_number: 2,
                        ..Default::default()
                    })
                    .unwrap();
            }
        }
        writer.close().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let name = "3dm_32_354_5642_1_nw.laz";
        fetcher.insert(
            INDEX_URL,
            serde_json::json!({"datasets": [{"files": [
                {"name": name, "size": bytes.len().to_string(), "timestamp": "2023-07-19T07:30:49"}
            ]}]})
            .to_string()
            .into_bytes(),
        );
        fetcher.insert(&tile_url(name), bytes);
    }

    #[test]
    fn nrw_vegetation_comes_from_its_own_point_clouds_in_zone_32() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        serve_nrw_point_cloud(&fetcher);
        want_vegetation(dir.path());
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.point_clouds.len(), 1);
        assert_eq!(project.point_clouds[0].tile, "32354-5642");
        assert_eq!(project.point_clouds[0].published, "2023-07-19".parse().ok());
        assert!(
            !fetcher
                .log
                .borrow()
                .iter()
                .any(|u| u.contains("geobasis-bb")),
            "no Brandenburg point cloud for a map in zone 32"
        );
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let codes = vegetation_codes(dir.path());
        assert!(
            codes.iter().any(|(c, e, n)| c == "410"
                && (354_660.0..354_690.0).contains(e)
                && (5_642_610.0..5_642_640.0).contains(n)),
            "{codes:?}"
        );
    }

    #[test]
    fn nrw_attribution() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        let year = chrono::Local::now().year();
        let line =
            format!("Geobasisdaten © Geobasis NRW (Bezirksregierung Köln) {year}, dl-de/zero-2-0");
        // dl-de/zero asks for no note of changes.
        assert!(
            attribution.lines().any(|l| l.trim() == line),
            "{attribution}"
        );
        for other in ["HVBG", "LVermGeo", "GeoBasis-DE", "CC BY", "Hamburg"] {
            assert!(!attribution.contains(other), "{other} in {attribution}");
        }
    }

    #[test]
    fn aachen_project_with_negative_eastings_fetches_and_derives() {
        let fetcher = MapFetcher::default();
        // Aachen cathedral, 25833 E -128141 / N 5662838.
        let c = crate::crs::Crs::Utm32
            .reproject(
                crate::crs::Crs::Utm33,
                crate::crs::ProjectedPoint {
                    easting: -128_141.0,
                    northing: 5_662_838.0,
                },
            )
            .unwrap();
        let (dir, _cache_dir, cache) =
            nrw_project_of(&fetcher, &utm32_area_at(c.easting, c.northing, 100.0));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.region_bbox().unwrap().max_e < 0.0);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.provider, Some(providers::GEOBASIS_NRW));
        assert!(project.orthophoto.is_some() && project.terrain.is_some());
        assert!(project.surface.is_some() && project.buildings.is_some());
        assert!(
            !messages.iter().any(|m| m.starts_with("warning")),
            "{messages:?}"
        );
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(dir.path().join(NDSM_RELPATH).exists());
    }

    #[test]
    fn nrw_project_at_the_hesse_border_takes_rasters_from_the_centre() {
        let fetcher = MapFetcher::default();
        // 25833 E 115329 / N 5735651 is on the border, 1 km south of where Niedersachsen joins; the
        // centre is 150 m inside NRW.
        let c = crate::crs::Crs::Utm32
            .reproject(
                crate::crs::Crs::Utm33,
                crate::crs::ProjectedPoint {
                    easting: 115_329.0 - 150.0,
                    northing: 5_735_651.0,
                },
            )
            .unwrap();
        let (dir, _cache_dir, cache) =
            nrw_project_of(&fetcher, &utm32_area_at(c.easting, c.northing, 300.0));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.provider, Some(providers::GEOBASIS_NRW));
        assert!(project.orthophoto.is_some() && project.terrain.is_some());
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::HESSEN, regions::NORDRHEIN_WESTFALEN]
        );
        {
            let log = fetcher.log.borrow();
            for service in [
                freemapper_sources::wfs::HVBG.url,
                freemapper_sources::wfs::GEOBASIS_NRW.url,
            ] {
                assert!(log.iter().any(|u| u.starts_with(&*service)), "{service}");
            }
            // The rasters come from NRW alone.
            // Neither the orthophoto WMS nor the Downloadcenter of Hesse is asked (its ALKIS
            // WFS, on www.gds.hessen.de, is).
            for host in ["https://www.gds-srv.hessen.de", "https://gds.hessen.de"] {
                assert!(!log.iter().any(|u| u.starts_with(host)), "{host}");
            }
        }
        assert!(
            messages
                .iter()
                .any(|m| m.contains("reaches beyond the state border")),
            "{messages:?}"
        );
        // Both neighbours are supported states: nothing lies outside them.
        assert!(
            !messages.iter().any(|m| m == BEYOND_COVERAGE_WARNING),
            "{messages:?}"
        );
        for label in ["Hesse", "North Rhine-Westphalia"] {
            let reading: Vec<&String> = messages
                .iter()
                .filter(|m| m.starts_with(&format!("reading OSM extract {label}")))
                .collect();
            assert_eq!(reading.len(), 1, "{label}: {messages:?}");
        }
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
    }

    fn nrw_getmap_requests(fetcher: &MapFetcher) -> usize {
        fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.contains("wms_nw_dop") && u.contains("REQUEST=GetMap"))
            .count()
    }

    #[test]
    fn nrw_orthophoto_is_reused_while_the_flight_is_unchanged() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        assert_eq!(nrw_getmap_requests(&fetcher), 1);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(nrw_getmap_requests(&fetcher), 1);
        assert!(
            messages
                .iter()
                .any(|m| m == "orthophoto unchanged (flight 11.05.2025)"),
            "{messages:?}"
        );
        // A new flight is downloaded again.
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
                freemapper_adapters_de::geobasis_nrw::WMS.url
            ),
            b"Layer 'nw_dop_utm_info'\n    Bildflugdatum = '02.06.2027'\n".to_vec(),
        );
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(nrw_getmap_requests(&fetcher), 2);
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("02.06.2027")
        );
    }

    #[test]
    fn a_failed_flight_date_query_keeps_the_recent_orthophoto_and_its_date() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        assert_eq!(nrw_getmap_requests(&fetcher), 1);
        // The date query now fails.
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
                freemapper_adapters_de::geobasis_nrw::WMS.url
            ),
            b"<ServiceExceptionReport/>".to_vec(),
        );
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(nrw_getmap_requests(&fetcher), 1, "{messages:?}");
        assert_eq!(
            project.orthophoto.as_ref().unwrap().flight.as_deref(),
            Some("11.05.2025")
        );
        // Older than the limit: downloaded again, now without a date.
        let mut stored = ProjectFile::load(dir.path()).unwrap();
        stored.orthophoto.as_mut().unwrap().fetched = chrono::Local::now().date_naive()
            - chrono::Duration::days(UNDATED_ORTHOPHOTO_MAX_AGE_DAYS);
        stored.save(dir.path()).unwrap();
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(nrw_getmap_requests(&fetcher), 2);
        assert_eq!(project.orthophoto.unwrap().flight, None);
    }

    #[test]
    fn nrw_xml_wms_answer_is_an_error() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        let photo = crate::raster::GridSpec::covering(
            &ProjectFile::load(dir.path()).unwrap().bbox().unwrap(),
            crate::sources::wms::ORTHOPHOTO_PIXEL_M,
        );
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<ServiceExceptionReport version="1.3.0"><ServiceException code="InvalidDimensionValue">
msWMSLoadGetMapParams(): WMS server error. Image size out of range, WIDTH and HEIGHT must be between 1 and 5000 pixels.
</ServiceException></ServiceExceptionReport>"#;
        for (_, url) in
            crate::sources::wms::pieces(&freemapper_adapters_de::geobasis_nrw::WMS, &photo)
        {
            fetcher.insert(&url, xml.to_vec());
        }
        let error = fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(error.contains("Image size out of range"), "{error}");
        assert!(ProjectFile::load(dir.path()).unwrap().orthophoto.is_none());
    }

    #[test]
    fn offline_fetch_keeps_the_nrw_record_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koeln_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let earlier = NaiveDate::from_ymd_opt(2026, 1, 2).unwrap();
        for record in [project.terrain.as_mut(), project.surface.as_mut()] {
            record.unwrap().fetched = earlier;
        }
        project.save(dir.path()).unwrap();
        let offline = MapFetcher::default();
        let project = fetch_project(
            dir.path(),
            &offline,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.surface.as_ref().unwrap().fetched, earlier);
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2022-02-12"));
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("11.05.2025")
        );
        assert_eq!(offline.calls.get(), 0);
        assert!(dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
    }

    /// A schoolyard project of `area`, served with synthetic LGLN data: the rasters, the
    /// Niedersachsen ALKIS fixtures (and the Hamburg ones) and every OSM extract the area needs.
    fn ni_project_of(
        fetcher: &MapFetcher,
        area: &MapArea,
    ) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_lgln(fetcher, &project.bbox().unwrap());
        use freemapper_sources::wfs::{LGLN, test_support as fixtures};
        for (type_name, body) in [
            (LGLN.buildings_type, fixtures::NI_BUILDINGS),
            (LGLN.land_use_type, fixtures::NI_LAND_USE),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                    LGLN.url
                ),
                body.as_bytes().to_vec(),
            );
        }
        use freemapper_adapters_de::lgv;
        fetcher.insert_prefix(
            lgv::BUILDINGS_ENDPOINT,
            lgv::test_support::BUILDINGS.as_bytes().to_vec(),
        );
        fetcher.insert_prefix(
            lgv::LAND_USE_ENDPOINT,
            lgv::test_support::LAND_USE.as_bytes().to_vec(),
        );
        for extract in
            crate::sources::osm::extracts_for(&project.region_bbox().unwrap(), &mut |_| {})
        {
            fetcher.insert(
                &extract.state_url(),
                b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
            );
            fetcher.insert(
                &extract.url(),
                std::fs::read(crate::fetch::test_support::OSM_FIXTURE).expect("OSM fixture"),
            );
        }
        (dir, cache_dir, cache)
    }

    /// The Kaiser-Wilhelm- und Ratsgymnasium, Hannover (25832 E 551900 / N 5803300), 200 m square.
    fn hannover_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        ni_project_of(fetcher, &utm32_area_at(551_900.0, 5_803_300.0, 100.0))
    }

    /// The warning of the synthetic LGLN data: DOM1 of 2016, orthophoto of 2025.
    const NI_DOM_AGE_WARNING: &str = "warning: the surface model (LGLN DOM1) is from 18.04.2016, the orthophoto from 06.03.2025. The nDSM may lack newer buildings and trees.";

    #[test]
    fn ni_project_fetches_products() {
        use freemapper_adapters_de::lgln;
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.provider, Some(providers::LGLN));
        assert!(project.tiles.is_empty() && project.ndsm_tiles.is_empty());
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("06.03.2025")
        );
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2016-04-18"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2016-04-18"));
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(project.buildings.unwrap().regions, [regions::NIEDERSACHSEN]);
        {
            let log = fetcher.log.borrow();
            let getmap: Vec<&String> = log
                .iter()
                .filter(|u| u.starts_with(&*lgln::WMS.url) && u.contains("REQUEST=GetMap"))
                .collect();
            assert_eq!(getmap.len(), 1, "{log:?}");
            assert!(
                getmap[0].contains("LAYERS=ni_dop20&") && getmap[0].contains("CRS=EPSG:25832&"),
                "{}",
                getmap[0]
            );
            for (model, coverage) in [
                (lgln::Model::Dgm1, "ni_dgm1"),
                (lgln::Model::Dom1, "ni_dom1"),
            ] {
                assert!(
                    log.iter()
                        .any(|u| u.starts_with(&*model.wcs().url) && u.contains(coverage)),
                    "{coverage}: {log:?}"
                );
            }
            // One DOP search gives both the flight date and the leaf state.
            let dop = log.iter().filter(|u| u.starts_with(lgln::DOP_STAC)).count();
            assert_eq!(dop, 1, "{log:?}");
        }
        assert!(
            messages
                .iter()
                .any(|m| m == "the orthophoto was flown on 06.03.2025, with the trees bare"),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Lower Saxony from 2026-11-06"),
            "{messages:?}"
        );
        // The DOM1 of 2016 is the one warning.
        let warnings: Vec<&String> = messages
            .iter()
            .filter(|m| m.starts_with("warning"))
            .collect();
        assert_eq!(warnings, [NI_DOM_AGE_WARNING], "{messages:?}");
    }

    #[test]
    fn dom_older_than_dop_is_warned() {
        use freemapper_adapters_de::lgln::{self, test_support::stac_page};
        // The synthetic DOM1 (18.04.2016) is nine years older than the orthophoto (06.03.2025).
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m == NI_DOM_AGE_WARNING),
            "{messages:?}"
        );
        // A DOM1 two years older or less, or newer, is close enough: no warning.
        for dom in [
            "2023-03-06T00:00:00Z",
            "2024-05-01T00:00:00Z",
            "2026-01-10T00:00:00Z",
        ] {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir, cache) = hannover_school(&fetcher);
            fetcher.insert_prefix(lgln::DOM_STAC, stac_page(&[("dom", dom)], None));
            let (project, messages) = fetch(dir.path(), &fetcher, &cache);
            assert_eq!(
                project.surface.unwrap().date.as_deref(),
                Some(&dom[..10]),
                "{dom}"
            );
            assert!(
                !messages.iter().any(|m| m.starts_with("warning")),
                "{dom}: {messages:?}"
            );
        }
        // Just over two years: warned.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetcher.insert_prefix(
            lgln::DOM_STAC,
            stac_page(&[("dom", "2023-03-05T00:00:00Z")], None),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m
                == "warning: the surface model (LGLN DOM1) is from 05.03.2023, the orthophoto from 06.03.2025. The nDSM may lack newer buildings and trees."),
            "{messages:?}"
        );
        // Without a DOM1 date there is nothing to compare.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetcher.insert_prefix(lgln::DOM_STAC, stac_page(&[], None));
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !messages.iter().any(|m| m.contains("is from")),
            "{messages:?}"
        );
    }

    #[test]
    fn ni_flight_date_lookup_failures_are_warned() {
        use freemapper_adapters_de::lgln::{self, test_support::stac_page};
        let dop_searches = |fetcher: &MapFetcher| {
            fetcher
                .log
                .borrow()
                .iter()
                .filter(|u| u.starts_with(lgln::DOP_STAC))
                .count()
        };
        let warnings = |messages: &[String]| -> Vec<String> {
            messages
                .iter()
                .filter(|m| m.starts_with("warning"))
                .cloned()
                .collect()
        };
        // No orthophoto at the centre: no flight date, and nothing to compare the DOM1 with.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetcher.insert_prefix(lgln::DOP_STAC, stac_page(&[], None));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.orthophoto.unwrap().flight, None);
        assert_eq!(
            warnings(&messages),
            [
                "warning: orthophoto (LGLN WMS): no flight date, the STAC lists no image at the centre of the map area"
            ],
            "{messages:?}"
        );
        // A refused search (HTTP 400 is not retried) on a new project: no flight date either.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetcher
            .refusing
            .borrow_mut()
            .push(lgln::DOP_STAC.to_string());
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.orthophoto.unwrap().flight, None);
        assert_eq!(dop_searches(&fetcher), 1);
        let found = warnings(&messages);
        assert_eq!(found.len(), 1, "{messages:?}");
        assert!(
            found[0].starts_with(
                "warning: orthophoto (LGLN WMS): no flight date, the STAC search gave no usable answer ("
            ),
            "{messages:?}"
        );
        // A failed search later: the stored orthophoto stays with its flight date, and every
        // line says so.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        fetcher
            .refusing
            .borrow_mut()
            .push(lgln::DOP_STAC.to_string());
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("06.03.2025")
        );
        assert_eq!(dop_searches(&fetcher), 2, "one search per fetch");
        assert!(
            !messages.iter().any(|m| m.contains("no flight date")),
            "{messages:?}"
        );
        let kept: Vec<&String> = messages
            .iter()
            .filter(|m| {
                m.starts_with(
                    "warning: orthophoto (LGLN WMS): the STAC search gave no usable answer (",
                )
            })
            .collect();
        assert_eq!(kept.len(), 1, "{messages:?}");
        assert!(
            kept[0].ends_with("; kept the stored orthophoto and its flight date 06.03.2025"),
            "{}",
            kept[0]
        );
        for line in [
            "orthophoto unchanged (flight 06.03.2025)",
            "the orthophoto was flown on 06.03.2025, with the trees bare",
        ] {
            assert!(messages.iter().any(|m| m == line), "{line}: {messages:?}");
        }
        let getmap = fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.starts_with(&*lgln::WMS.url) && u.contains("REQUEST=GetMap"))
            .count();
        assert_eq!(getmap, 1);
        // An empty answer later keeps the stored orthophoto the same way.
        fetcher.refusing.borrow_mut().clear();
        fetcher.insert_prefix(lgln::DOP_STAC, stac_page(&[], None));
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m
                == "warning: orthophoto (LGLN WMS): the STAC lists no image at the centre of the map area; kept the stored orthophoto and its flight date 06.03.2025"),
            "{messages:?}"
        );
    }

    /// Stuhr-Brinkum on the border to Bremen-Huchting (tile 32 485 5876, 44 % Bremen): the
    /// rasters come from Lower Saxony, where the centre lies; buildings, land use and the
    /// layers of the full ALKIS are asked from Bremen as well. Until Bremen became a region
    /// this area got the warning of a part outside the supported states.
    #[test]
    fn ni_area_reaching_into_bremen_asks_both_states() {
        use freemapper_adapters_de::geobremen;
        let area = utm32_area_at(485_500.0, 5_876_500.0, 300.0);
        assert_eq!(
            raster_region(&area.projected_bbox()),
            Some(regions::NIEDERSACHSEN)
        );
        let fetcher = MapFetcher::default();
        // The full ALKIS of Bremen answers every type with no object.
        fetcher.insert_prefix(
            geobremen::ALKIS_URL,
            freemapper_sources::nas::test_support::EMPTY
                .as_bytes()
                .to_vec(),
        );
        let (dir, _cache_dir, cache) = ni_project_of(&fetcher, &area);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.provider, Some(providers::LGLN));
        assert!(
            !messages.iter().any(|m| m == BEYOND_COVERAGE_WARNING),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m.contains("reaches beyond the state border")),
            "{messages:?}"
        );
        let asked = fetcher.log.borrow();
        for type_name in [
            "adv:AX_Gebaeude",
            "adv:AX_Platz",
            "adv:AX_Vegetationsmerkmal",
        ] {
            let wanted = format!(
                "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                geobremen::ALKIS_URL
            );
            assert!(
                asked.iter().any(|url| url.starts_with(&wanted)),
                "{type_name}"
            );
        }
    }

    #[test]
    fn ni_area_reaching_into_the_netherlands_asks_both_countries() {
        use freemapper_adapters_nl::cadastre::BAG_WFS;
        use freemapper_adapters_nl::topography::BGT_API;
        // The border of Lower Saxony to the Netherlands in the Emsland: a 600 m area whose centre
        // lies 150 m inside Niedersachsen.
        let (e, n) = (354_145.0, 5_835_409.0);
        assert_eq!(
            raster_region(&utm32_area_at(e, n, 300.0).projected_bbox()),
            Some(regions::NIEDERSACHSEN)
        );
        let fetcher = MapFetcher::default();
        // PDOK answers every request with no object.
        fetcher.insert_prefix(
            BAG_WFS,
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
        fetcher.insert_prefix(
            BGT_API,
            br#"{"type":"FeatureCollection","features":[],"links":[]}"#.to_vec(),
        );
        let (dir, _cache_dir, cache) = ni_project_of(&fetcher, &utm32_area_at(e, n, 300.0));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        // The rasters are those of Lower Saxony and end at the border, as at the border to
        // Poland: the strip of another country gets the warning once, even though the Netherlands
        // are a region. The cadastre and OSM come from both.
        assert_eq!(project.provider, Some(providers::LGLN));
        assert_eq!(
            messages
                .iter()
                .filter(|m| m.as_str() == BEYOND_COVERAGE_WARNING)
                .count(),
            1,
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m.contains("reaches beyond the state border")),
            "{messages:?}"
        );
        // The strip abroad is asked in the CRS of the map: the buildings of the BAG and the
        // three collections of the BGT.
        let asked = fetcher.log.borrow();
        assert!(
            asked
                .iter()
                .any(|url| url.starts_with(BAG_WFS) && url.contains("srsName=EPSG:25832")),
            "{asked:?}"
        );
        for collection in ["begroeidterreindeel", "onbegroeidterreindeel", "waterdeel"] {
            let wanted = format!("{BGT_API}/collections/{collection}/items?");
            assert!(
                asked.iter().any(|url| url.starts_with(&wanted)),
                "{collection}"
            );
        }
        drop(asked);
        // Fully inside Niedersachsen: no such warning.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !messages.iter().any(|m| m == BEYOND_COVERAGE_WARNING),
            "{messages:?}"
        );
    }

    #[test]
    fn ni_leaf_on_flight_is_reported() {
        use freemapper_adapters_de::lgln::{self, test_support::stac_page};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetcher.insert_prefix(
            lgln::DOP_STAC,
            stac_page(&[("dop", "2024-08-12T00:00:00Z")], None),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m
                == "the orthophoto was flown on 12.08.2024, with the trees in leaf; their crowns hide what lies below them"),
            "{messages:?}"
        );
    }

    #[test]
    fn ni_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        // DOM1 (terrain + 12 m) minus DGM1.
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    #[test]
    fn ni_attribution() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        let year = chrono::Local::now().year();
        let line = format!("© GeoBasis-DE/LGLN {year}, Daten geändert, CC BY 4.0");
        assert!(
            attribution.lines().any(|l| l.trim() == line),
            "{attribution}"
        );
        assert_eq!(
            attribution
                .matches("https://creativecommons.org/licenses/by/4.0/")
                .count(),
            1,
            "{attribution}"
        );
        for other in [
            "HVBG",
            "LVermGeo",
            "Geobasis NRW",
            "GeoBasis-DE/MV",
            "LGB",
            "Hamburg",
        ] {
            assert!(!attribution.contains(other), "{other} in {attribution}");
        }
        // The map's credits name LGLN too.
        let lines = attribution_lines(&project, &[]);
        assert!(lines.contains(&line), "{lines:?}");
        let map = std::fs::read_to_string(map_path(dir.path())).unwrap();
        assert!(map.contains(&line), "the map credits lack {line}");
    }

    #[test]
    fn ni_credit_and_licence_link_are_not_repeated_across_the_sh_border() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        let (mut project, _) = fetch(dir.path(), &fetcher, &cache);
        // Objects of both states were fetched (a map on the Elbe).
        project.buildings.as_mut().unwrap().regions =
            vec![regions::SCHLESWIG_HOLSTEIN, regions::NIEDERSACHSEN];
        let lines = attribution_lines(&project, &[]);
        assert!(lines.iter().any(|l| l == SH_ATTRIBUTION), "{lines:?}");
        assert!(
            lines.iter().any(|l| l.starts_with("© GeoBasis-DE/LGLN ")),
            "{lines:?}"
        );
        let links = lines
            .iter()
            .filter(|l| l.contains("creativecommons.org"))
            .count();
        assert_eq!(links, 1, "{lines:?}");
    }

    #[test]
    fn ni_project_at_the_hamburg_border_takes_rasters_from_the_centre() {
        use crate::sources::region::regions_for;
        // Walk south from Hamburg-Harburg (25832 E 553000 / N 5926000) to the first 600 m area
        // whose centre lies in Niedersachsen while it still reaches into Hamburg.
        let (e, n) = (0..60)
            .map(|step| (553_000.0, 5_926_000.0 - f64::from(step) * 100.0))
            .find(|&(e, n)| {
                let area = utm32_area_at(e, n, 300.0);
                let bbox = area.projected_bbox();
                raster_region(&bbox) == Some(regions::NIEDERSACHSEN)
                    && regions_for(&bbox).contains(&regions::HAMBURG)
            })
            .expect("a border area south of Harburg");
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = ni_project_of(&fetcher, &utm32_area_at(e, n, 300.0));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.provider, Some(providers::LGLN));
        assert!(project.orthophoto.is_some() && project.terrain.is_some());
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::HAMBURG, regions::NIEDERSACHSEN]
        );
        {
            let log = fetcher.log.borrow();
            for service in [
                freemapper_adapters_de::lgv::BUILDINGS_ENDPOINT,
                &freemapper_sources::wfs::LGLN.url,
            ] {
                assert!(log.iter().any(|u| u.starts_with(&*service)), "{service}");
            }
            // The rasters come from Niedersachsen alone.
            for lgv_raster in ["geodienste.hamburg.de", "daten-hamburg.de"] {
                assert!(
                    !log.iter().any(|u| u.contains(lgv_raster)),
                    "{lgv_raster}: {log:?}"
                );
            }
        }
        // LGLN's orthophoto and height models also cover this Hamburg corner (live run), so the
        // line must not promise empty templates there.
        assert!(
            messages.iter().any(|m| m
                == "the map area reaches beyond the state border; beyond it the templates are empty wherever the LGLN orthophoto and height models end. ALKIS and OSM come from both states"),
            "{messages:?}"
        );
        assert!(
            !messages.iter().any(|m| m.contains("stay empty beyond it")),
            "{messages:?}"
        );
        // Both neighbours are supported states: nothing lies outside them.
        assert!(
            !messages.iter().any(|m| m == BEYOND_COVERAGE_WARNING),
            "{messages:?}"
        );
        for label in ["Hamburg", "Lower Saxony"] {
            let reading = messages
                .iter()
                .filter(|m| m.starts_with(&format!("reading OSM extract {label} ")))
                .count();
            assert_eq!(reading, 1, "{label}: {messages:?}");
        }
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
    }

    #[test]
    fn offline_fetch_keeps_the_ni_record_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = hannover_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let offline = MapFetcher::default();
        let project = fetch_project(
            dir.path(),
            &offline,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2016-04-18"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2016-04-18"));
        assert_eq!(
            project.orthophoto.unwrap().flight.as_deref(),
            Some("06.03.2025")
        );
        assert_eq!(offline.calls.get(), 0);
    }

    /// A schoolyard project of `area`, served with synthetic LVermGeo RP data: the rasters, the
    /// RP ALKIS fixtures (and the Hesse ones) and every OSM extract the area needs.
    fn rp_project_of(
        fetcher: &MapFetcher,
        area: &MapArea,
    ) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        crate::fetch::test_support::serve_synthetic_rp(fetcher, &project.bbox().unwrap());
        use freemapper_sources::wfs::{self as alkis_wfs, test_support as fixtures};
        for (service, buildings, land_use) in [
            (
                alkis_wfs::LVERMGEO_RP,
                fixtures::RP_BUILDINGS,
                fixtures::RP_LAND_USE,
            ),
            (
                alkis_wfs::HVBG,
                fixtures::HE_BUILDINGS,
                fixtures::HE_LAND_USE,
            ),
        ] {
            for (type_name, body) in [
                (service.buildings_type, buildings),
                (service.land_use_type, land_use),
            ] {
                fetcher.insert_prefix(
                    &format!(
                        "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&",
                        service.url
                    ),
                    body.as_bytes().to_vec(),
                );
            }
        }
        // The landscape model in the Shape schema (ADR 0147).
        crate::fetch::test_support::serve_empty_nas(
            fetcher,
            &["https://geo5.service24.rlp.de/wfs/basisdlm_shape_rp.fcgi"],
        );
        for extract in
            crate::sources::osm::extracts_for(&project.region_bbox().unwrap(), &mut |_| {})
        {
            fetcher.insert(
                &extract.state_url(),
                b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
            );
            fetcher.insert(
                &extract.url(),
                std::fs::read(crate::fetch::test_support::OSM_FIXTURE).expect("OSM fixture"),
            );
        }
        (dir, cache_dir, cache)
    }

    /// The Görres-Gymnasium, Koblenz (25832 E 400360 / N 5579556, 25833 E -26154), 200 m square.
    fn koblenz_school(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        rp_project_of(fetcher, &utm32_area_at(400_360.0, 5_579_556.0, 100.0))
    }

    #[test]
    fn rp_project_fetches_products() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koblenz_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        // Koblenz lies west of the 25833 false easting: the region box is negative.
        assert!(project.region_bbox().unwrap().max_e < 0.0);
        assert_eq!(project.crs(), crate::crs::Crs::Utm32);
        assert_eq!(project.provider, Some(providers::LVERM_GEO_RP));
        assert!(project.tiles.is_empty() && project.ndsm_tiles.is_empty());
        let orthophoto = project.orthophoto.unwrap();
        assert_eq!(orthophoto.flight.as_deref(), Some("25.08.2025"));
        // The date is the block's `erstellung`, and the record says so.
        assert_eq!(
            orthophoto.flight_label.as_deref(),
            Some("Aktualität (Erstellung)")
        );
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2024-04-06"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2024-04-06"));
        for relpath in [WMS_ORTHOPHOTO_RELPATH, TERRAIN_RELPATH, SURFACE_RELPATH] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::RHEINLAND_PFALZ]
        );
        {
            let log = fetcher.log.borrow();
            // The orthophoto and the tiles come from the origin hosts, never the registry proxy.
            assert!(
                log.iter().any(|u| u.starts_with(
                    "https://geo4.service24.rlp.de/wms/rp_dop20.fcgi?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap"
                )),
                "{log:?}"
            );
            assert!(
                log.iter()
                    .any(|u| u.starts_with("https://geobasis-rlp.de/data/dom1/current/tif/")),
                "{log:?}"
            );
            assert!(
                !log.iter().any(|u| u.contains("geoportal.rlp.de")),
                "{log:?}"
            );
        }
        // The record keeps the label in freemapper.toml.
        let toml = std::fs::read_to_string(dir.path().join("freemapper.toml")).unwrap();
        assert!(
            toml.contains("flight_label = \"Aktualität (Erstellung)\""),
            "{toml}"
        );
        assert!(
            messages
                .iter()
                .any(|m| m == "reading OSM extract Rhineland-Palatinate from 2026-11-06"),
            "{messages:?}"
        );
        assert!(
            !messages.iter().any(|m| m.starts_with("warning")),
            "{messages:?}"
        );
    }

    fn rp_getmap_requests(fetcher: &MapFetcher) -> usize {
        fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.contains("rp_dop20.fcgi") && u.contains("REQUEST=GetMap"))
            .count()
    }

    #[test]
    fn rp_orthophoto_is_reused_while_the_flight_is_unchanged() {
        use freemapper_adapters_de::lvermgeo_rp::WMS;
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koblenz_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        assert_eq!(rp_getmap_requests(&fetcher), 1);
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(rp_getmap_requests(&fetcher), 1);
        assert!(
            messages
                .iter()
                .any(|m| m == "orthophoto unchanged (date of creation 25.08.2025)"),
            "{messages:?}"
        );
        // A new flight is downloaded again.
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
                WMS.url
            ),
            b"Layer 'metadaten'\n    erstellung = '12.06.2027'\n".to_vec(),
        );
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(rp_getmap_requests(&fetcher), 2);
        let orthophoto = project.orthophoto.unwrap();
        assert_eq!(orthophoto.flight.as_deref(), Some("12.06.2027"));
        assert_eq!(
            orthophoto.flight_label.as_deref(),
            Some("Aktualität (Erstellung)")
        );
        // The date query fails: the recent image is kept with its date and label.
        fetcher.insert_prefix(
            &format!(
                "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo",
                WMS.url
            ),
            b"<ServiceExceptionReport/>".to_vec(),
        );
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(rp_getmap_requests(&fetcher), 2, "{messages:?}");
        let orthophoto = project.orthophoto.unwrap();
        assert_eq!(orthophoto.flight.as_deref(), Some("12.06.2027"));
        assert_eq!(
            orthophoto.flight_label.as_deref(),
            Some("Aktualität (Erstellung)")
        );
        assert!(
            messages
                .iter()
                .any(|m| m == "orthophoto unchanged (date of creation 12.06.2027)"),
            "{messages:?}"
        );
        // An old image is downloaded again without a date, and the label goes as well.
        let mut stored = ProjectFile::load(dir.path()).unwrap();
        stored.orthophoto.as_mut().unwrap().fetched = chrono::Local::now().date_naive()
            - chrono::Duration::days(UNDATED_ORTHOPHOTO_MAX_AGE_DAYS);
        stored.save(dir.path()).unwrap();
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(rp_getmap_requests(&fetcher), 3);
        let orthophoto = project.orthophoto.unwrap();
        assert_eq!((orthophoto.flight, orthophoto.flight_label), (None, None));
    }

    #[test]
    fn rp_derive_writes_all_templates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koblenz_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        for relpath in [
            ORTHOPHOTO_RELPATH,
            HILLSHADE_RELPATH,
            SLOPE_RELPATH,
            NDSM_RELPATH,
            CONTOURS_RELPATH,
        ] {
            assert!(dir.path().join(relpath).exists(), "{relpath}");
        }
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    #[test]
    fn rp_attribution() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koblenz_school(&fetcher);
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        let year = chrono::Local::now().year();
        // The open-data page's form: no blank before the year.
        let line = format!(
            "©GeoBasis-DE / LVermGeoRP{year}, dl-de/by-2-0, www.lvermgeo.rlp.de [Daten bearbeitet]"
        );
        assert!(
            attribution.lines().any(|l| l.trim() == line),
            "{attribution}"
        );
        // The licence note, with the licence's proper name.
        let licence = "Lizenz dl-de/by-2-0 (Datenlizenz Deutschland – Namensnennung – Version 2.0): https://www.govdata.de/dl-de/by-2-0";
        assert!(
            attribution.lines().any(|l| l.trim() == licence),
            "{attribution}"
        );
        for other in [
            "HVBG",
            "LVermGeo ST",
            "LVermGeo SH",
            "Geobasis NRW",
            "LGLN",
            "CC BY",
            "Hamburg",
        ] {
            assert!(!attribution.contains(other), "{other} in {attribution}");
        }
        // The map's credits name LVermGeo RP too.
        let lines = attribution_lines(&project, &[]);
        assert!(lines.contains(&line), "{lines:?}");
        let map = std::fs::read_to_string(map_path(dir.path())).unwrap();
        assert!(map.contains(&line), "the map credits lack {line}");
    }

    #[test]
    fn rp_project_at_the_hesse_border_takes_rasters_from_the_centre() {
        use crate::sources::region::regions_for;
        // The Hesse border probe (tile 32 447 5540, 43 % RP, Mainz-Neustadt / Rhine /
        // Wiesbaden-Amöneburg): walk west from the tile centre to the first 600 m area whose
        // centre lies in Rhineland-Palatinate while it still reaches into Hesse.
        let (e, n) = (0..40)
            .map(|step| (447_500.0 - f64::from(step) * 50.0, 5_540_500.0))
            .find(|&(e, n)| {
                let bbox = utm32_area_at(e, n, 300.0).projected_bbox();
                raster_region(&bbox) == Some(regions::RHEINLAND_PFALZ)
                    && regions_for(&bbox).contains(&regions::HESSEN)
            })
            .expect("a border area at Mainz");
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = rp_project_of(&fetcher, &utm32_area_at(e, n, 300.0));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.provider, Some(providers::LVERM_GEO_RP));
        assert!(project.orthophoto.is_some() && project.terrain.is_some());
        assert!(project.surface.is_some());
        assert_eq!(
            project.buildings.unwrap().regions,
            [regions::HESSEN, regions::RHEINLAND_PFALZ]
        );
        {
            let log = fetcher.log.borrow();
            for service in [
                freemapper_sources::wfs::HVBG.url,
                freemapper_sources::wfs::LVERMGEO_RP.url,
            ] {
                assert!(log.iter().any(|u| u.starts_with(&*service)), "{service}");
            }
            // The rasters come from Rhineland-Palatinate alone. Neither the orthophoto WMS nor
            // the Downloadcenter of Hesse is asked (its ALKIS WFS, on www.gds.hessen.de, is).
            for host in ["https://www.gds-srv.hessen.de", "https://gds.hessen.de"] {
                assert!(!log.iter().any(|u| u.starts_with(host)), "{host}");
            }
        }
        // The RP WMS is white across the Rhine while the DGM1/DOM1 tiles reach over it: the line
        // promises empty templates only where each product ends.
        assert!(
            messages.iter().any(|m| m
                == "the map area reaches beyond the state border; beyond it the templates are empty wherever the LVermGeo RP orthophoto and height models end. ALKIS and OSM come from both states"),
            "{messages:?}"
        );
        // Both sides are supported states: nothing lies outside them.
        assert!(
            !messages.iter().any(|m| m == BEYOND_COVERAGE_WARNING),
            "{messages:?}"
        );
        for label in ["Hesse", "Rhineland-Palatinate"] {
            let reading = messages
                .iter()
                .filter(|m| m.starts_with(&format!("reading OSM extract {label} ")))
                .count();
            assert_eq!(reading, 1, "{label}: {messages:?}");
        }
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
    }

    #[test]
    fn offline_fetch_keeps_the_rp_record_dates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = koblenz_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let offline = MapFetcher::default();
        let project = fetch_project(
            dir.path(),
            &offline,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(project.terrain.unwrap().date.as_deref(), Some("2024-04-06"));
        assert_eq!(project.surface.unwrap().date.as_deref(), Some("2024-04-06"));
        let orthophoto = project.orthophoto.unwrap();
        assert_eq!(orthophoto.flight.as_deref(), Some("25.08.2025"));
        assert_eq!(
            orthophoto.flight_label.as_deref(),
            Some("Aktualität (Erstellung)")
        );
        assert_eq!(offline.calls.get(), 0);
    }

    #[test]
    fn regbez_border_reads_two_extracts() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // Koeln-Worringen on the Koeln / Duesseldorf (Dormagen) district border, 25833
        // E -70550 / N 5689830: the centre lies in the Koeln extract only, the 1 km box reaches
        // into Duesseldorf's.
        let (ce, cn) = (-70_550.0, 5_689_830.0);
        let at = |e: f64, n: f64| {
            crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: ce + e,
                northing: cn + n,
            })
            .unwrap()
        };
        let corner = |e: f64, n: f64| {
            let p = at(e, n);
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-480.0, -480.0),
            corner(480.0, -480.0),
            corner(480.0, 480.0),
            corner(-480.0, 480.0),
            corner(-480.0, -480.0),
        ];
        let area = MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        assert_eq!(project.crs(), Crs::Utm32);
        let koeln = crate::sources::osm::extract_of("nordrheinwestfalen", 3);
        let duesseldorf = crate::sources::osm::extract_of("nordrheinwestfalen", 2);
        let centre = BoundingBox {
            min_e: ce,
            min_n: cn,
            max_e: ce,
            max_n: cn,
        };
        assert_eq!(
            crate::sources::osm::extracts_for(&centre, &mut |_| {}),
            std::slice::from_ref(&koeln)
        );
        assert_eq!(
            crate::sources::osm::extracts_for(&project.region_bbox().unwrap(), &mut |_| {}),
            [duesseldorf.clone(), koeln.clone()]
        );
        // Geofabrik's district extracts overlap at the border: both hold the same two hydrants.
        let (south, north) = (at(0.0, -300.0), at(0.0, 300.0));
        let hydrant: &[(&str, &str)] = &[("emergency", "fire_hydrant")];
        let pbf = crate::fetch::test_support::osm_pbf(&[
            (201, south.lat, south.lon, hydrant),
            (202, north.lat, north.lon, hydrant),
        ]);
        for extract in [koeln, duesseldorf] {
            fetcher.insert(
                &extract.state_url(),
                b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec(),
            );
            fetcher.insert(&extract.url(), pbf.clone());
        }
        crate::fetch::test_support::serve_synthetic_nrw(&fetcher, &project.bbox().unwrap());
        // No ALKIS objects in this box.
        fetcher.insert_prefix(
            &freemapper_sources::wfs::GEOBASIS_NRW.url,
            br#"<?xml version="1.0" encoding="utf-8"?><wfs:FeatureCollection numberReturned="0" numberMatched="0" xmlns:wfs="http://www.opengis.net/wfs/2.0"/>"#.to_vec(),
        );
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.provider, Some(providers::GEOBASIS_NRW));
        for extract in ["Düsseldorf", "Köln"] {
            let line =
                format!("reading OSM extract North Rhine-Westphalia, {extract} from 2026-11-06");
            assert_eq!(
                messages.iter().filter(|m| **m == line).count(),
                1,
                "{messages:?}"
            );
        }
        let mut cached: Vec<String> = std::fs::read_dir(cache.osm_dir())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        cached.sort();
        assert_eq!(
            cached,
            [
                "nrw-duesseldorf_2026-11-06.osm.pbf",
                "nrw-koeln_2026-11-06.osm.pbf"
            ]
        );
        // Each OSM candidate once, although both extracts hold it.
        let text = std::fs::read_to_string(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
        let ids: Vec<String> = crate::sources::osm::features_from_geojson(&text)
            .unwrap()
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, ["node/201", "node/202"]);
        assert_eq!(project.osm.unwrap().count, 2);
    }

    #[test]
    fn merged_extracts_keep_each_feature_once() {
        let feature = |id: &str| OsmFeature {
            id: id.to_string(),
            tags: vec![("barrier".to_string(), "fence".to_string())],
            geometry: crate::sources::osm::OsmGeometry::Point(crate::crs::LatLon {
                lat: 51.5,
                lon: 14.0,
            }),
        };
        let brandenburg = vec![feature("node/5"), feature("way/7"), feature("way/30")];
        let saxony = vec![feature("node/2"), feature("node/5"), feature("way/7")];
        let ids: Vec<String> = merge_features(vec![brandenburg, saxony])
            .into_iter()
            .map(|f| f.id)
            .collect();
        assert_eq!(ids, ["node/2", "node/5", "way/7", "way/30"]);
    }

    /// Serves the extra Berlin layer fixtures for exactly `bbox` (an empty answer for the types
    /// without a fixture).
    fn serve_berlin_layers(fetcher: &MapFetcher, bbox: &BoundingBox) {
        use freemapper_adapters_de::berlin::{EXTRA_LAYERS, test_support::answer, wfs_url};
        for layer in &EXTRA_LAYERS {
            for t in layer.types {
                fetcher.insert(
                    &wfs_url(layer.service, t.name, bbox),
                    answer(t.name).as_bytes().to_vec(),
                );
            }
        }
    }

    /// The stored buildings of `berlin_school` plus one passage part inside the map area.
    fn add_passage_part(dir: &Path) {
        let path = dir.join(BUILDINGS_RELPATH);
        let mut collection: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let ring = [
            [392_790.0, 5_820_840.0],
            [392_800.0, 5_820_840.0],
            [392_800.0, 5_820_850.0],
            [392_790.0, 5_820_850.0],
            [392_790.0, 5_820_840.0],
        ];
        collection["features"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "type": "Feature", "id": "DEBE00PASSAGE",
                "geometry": {"type": "MultiPolygon", "coordinates": [[ring]]},
                "properties": {"oid": "DEBE00PASSAGE", "gebnutzbez": "Bauteil",
                               "bauart": "Durchfahrt im Gebäude"}
            }));
        std::fs::write(path, collection.to_string()).unwrap();
    }

    /// The Berlin candidates (symbol code, source tag) of the starter documents.
    fn berlin_candidates(dir: &Path) -> Vec<(String, String)> {
        let documents = starter_documents(dir).unwrap();
        let set = MapKind::Schoolyard.symbol_set(1000);
        let code = |id| {
            ["515", "522"]
                .into_iter()
                .find(|c| set.id_for_code(c) == Some(id))
        };
        documents
            .candidates
            .parts
            .iter()
            .flat_map(|p| &p.objects)
            .filter_map(|o| {
                let source = o.tags.iter().find(|(k, _)| k == "freemapper:source")?;
                source.1.starts_with("geoportal-berlin/").then(|| {
                    (
                        code(o.symbol_id).unwrap_or("other").to_string(),
                        source.1.clone(),
                    )
                })
            })
            .collect()
    }

    /// The objects of the map and the candidates of the project in `dir` whose source starts with
    /// `prefix`, by symbol code (of `codes`, else `other`) and source.
    fn sourced_objects(dir: &Path, prefix: &str, codes: &[&str]) -> Vec<(String, String)> {
        let documents = starter_documents(dir).unwrap();
        let set = MapKind::Schoolyard.symbol_set(1000);
        let code = |id| {
            codes
                .iter()
                .find(|c| set.id_for_code(c) == Some(id))
                .copied()
        };
        [&documents.map, &documents.candidates]
            .into_iter()
            .flat_map(|document| &document.parts)
            .flat_map(|p| &p.objects)
            .filter_map(|o| {
                let source = o.tags.iter().find(|(k, _)| k == "freemapper:source")?;
                source.1.starts_with(prefix).then(|| {
                    (
                        code(o.symbol_id).unwrap_or("other").to_string(),
                        source.1.clone(),
                    )
                })
            })
            .collect()
    }

    /// A stored set counts as stored in the estimate: its records hold the region box
    /// (EPSG:25833), not the map's box, which in Hamburg is zone 32.
    #[test]
    fn a_stored_feinkartierung_counts_in_the_estimate() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        let estimate =
            crate::layers::estimate_download(dir.path(), &cache, crate::clock::today()).unwrap();
        let item = estimate
            .items
            .iter()
            .find(|i| i.what.starts_with("Hamburg Feinkartierung"))
            .unwrap();
        assert!(item.cached, "{item:?}");
    }

    /// A set that takes no layer for the map kind is no item of the estimate.
    #[test]
    fn a_set_without_layers_for_the_kind_is_no_item() {
        let item = |what: &str| crate::layers::EstimateItem {
            what: what.to_string(),
            megabytes: 6.0,
            cached: false,
            part: Part::ExtraSets,
            store: crate::space::Store::Project,
        };
        let what = "Hamburg Feinkartierung (street space and public green)";
        for (kind, kept) in [(MapKind::Forest, 0), (MapKind::Sprint, 1)] {
            let mut items = vec![item(what)];
            drop_sets_taking_nothing(&mut items, kind);
            assert_eq!(items.len(), kept, "{kind:?}");
        }
    }

    /// A set that brings its rules (ADR 0149): Hamburg's Feinkartierung is fetched, recorded and
    /// drawn through its own rules, its stair areas as stairs.
    #[test]
    fn the_feinkartierung_is_drawn_by_its_own_rules() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = eppendorf_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        let records = &project.extra_sets["lgv-feinkartierung"];
        assert_eq!(records.len(), 7, "{records:?}");
        assert!(
            !messages.iter().any(|m| m.starts_with("warning")),
            "{messages:?}"
        );
        let bbox = project.bbox().unwrap();
        let (e, n) = (
            (bbox.min_e + bbox.max_e) / 2.0,
            (bbox.min_n + bbox.max_n) / 2.0,
        );
        let write = |file: &str, feature: serde_json::Value| {
            std::fs::write(
                dir.path()
                    .join(format!("data/lgv-feinkartierung/{file}.geojson")),
                serde_json::json!({"type": "FeatureCollection", "features": [feature]}).to_string(),
            )
            .unwrap();
        };
        write(
            "fk-strasse-linien",
            serde_json::json!({"type": "Feature",
                "geometry": {"type": "LineString", "coordinates": [[e - 20.0, n], [e + 20.0, n]]},
                "properties": {"inhalt": "Geländer"}}),
        );
        write(
            "fk-strasse-punkte",
            serde_json::json!({"type": "Feature",
                "geometry": {"type": "Point", "coordinates": [e, n + 10.0]},
                "properties": {"inhalt": "Bank", "control": "bench"}}),
        );
        write(
            "fk-treppen",
            serde_json::json!({"type": "Feature",
                "geometry": {"type": "Polygon", "coordinates": [[[e - 3.0, n - 20.0], [e + 3.0, n - 20.0],
                    [e + 3.0, n - 12.0], [e - 3.0, n - 12.0], [e - 3.0, n - 20.0]]]},
                "properties": {"nutzung": "Treppe"}}),
        );
        write(
            "fk-strasse-gruen",
            serde_json::json!({"type": "Feature",
                "geometry": {"type": "Polygon", "coordinates": [[[e + 10.0, n - 20.0], [e + 30.0, n - 20.0],
                    [e + 30.0, n - 12.0], [e + 10.0, n - 12.0], [e + 10.0, n - 20.0]]]},
                "properties": {"nutzung": "Grünfläche", "inhalt": "Grasfläche, Wiese"}}),
        );
        let found = sourced_objects(
            dir.path(),
            "lgv-feinkartierung/",
            &["401", "518", "543", "532.6", "532.7", "532.8", "532.9"],
        );
        // The green of the street space is a candidate (ADR 0149).
        assert!(
            found.contains(&("401".into(), "lgv-feinkartierung/fk-strasse-gruen".into())),
            "{found:?}"
        );
        assert!(
            found.contains(&("518".into(), "lgv-feinkartierung/fk-strasse-linien".into())),
            "{found:?}"
        );
        assert!(
            found.contains(&("543".into(), "lgv-feinkartierung/fk-strasse-punkte".into())),
            "{found:?}"
        );
        assert!(
            found.iter().any(|(code, source)| code.starts_with("532.")
                && source == "lgv-feinkartierung/fk-treppen"),
            "{found:?}"
        );
        // The kind of control site stays on the point, so that it beats an OSM one nearby.
        let documents = starter_documents(dir.path()).unwrap();
        let bench = documents
            .candidates
            .parts
            .iter()
            .flat_map(|p| &p.objects)
            .find(|o| {
                o.tags
                    .contains(&("hamburg:layer".into(), "fk-strasse-punkte".into()))
            })
            .expect("the surveyed bench is a candidate");
        assert!(
            bench
                .tags
                .contains(&("hamburg:control".into(), "bench".into())),
            "{:?}",
            bench.tags
        );
    }

    #[test]
    fn stored_berlin_layers_and_passages_reach_the_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        fetch(dir.path(), &fetcher, &cache);
        // One wall line inside the map area replaces the layer's contents.
        let wall = serde_json::json!({"type": "FeatureCollection", "features": [{
            "type": "Feature", "id": "bauwerkelinien.1",
            "geometry": {"type": "MultiLineString",
                "coordinates": [[[392_770.0, 5_820_830.0], [392_830.0, 5_820_830.0]]]},
            "properties": {"bezbwf": "Mauer", "uuid": "DEBE00WALL"}}]});
        std::fs::write(
            dir.path().join("data/berlin/bauwerke-linien.geojson"),
            wall.to_string(),
        )
        .unwrap();
        add_passage_part(dir.path());
        let found = berlin_candidates(dir.path());
        assert!(
            found.contains(&("515".into(), "geoportal-berlin/bauwerke-linien".into())),
            "{found:?}"
        );
        assert!(
            found.contains(&("522".into(), "geoportal-berlin/building-parts".into())),
            "{found:?}"
        );
    }

    #[test]
    fn survey_railing_along_an_alkis_fence_is_named_by_it() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        fetch(dir.path(), &fetcher, &cache);
        let line = |id: &str, n: f64, props: serde_json::Value| {
            serde_json::json!({
                "type": "Feature", "id": id,
                "geometry": {"type": "MultiLineString",
                    "coordinates": [[[392_770.0, n], [392_830.0, n]]]},
                "properties": props})
        };
        let write = |file: &str, features: Vec<serde_json::Value>| {
            std::fs::write(
                dir.path().join(format!("data/berlin/{file}.geojson")),
                serde_json::json!({"type": "FeatureCollection", "features": features}).to_string(),
            )
            .unwrap();
        };
        write(
            "bauwerke-linien",
            vec![line(
                "bauwerkelinien.1",
                5_820_830.0,
                serde_json::json!({"bezbwf": "Zaun", "uuid": "DEBE00FENCE"}),
            )],
        );
        // One railing 0.7 m beside the fence (the same object), one 8 m away.
        let railing = |id: &str, n: f64| {
            line(
                &format!("bf_gelaender.{id}"),
                n,
                serde_json::json!({"gis_id": format!("Li_2015-05-02_{id}"),
                    "freemapper:layer": "bf_gelaender", "survey_date": "2015-05-02"}),
            )
        };
        write(
            "sb-gelaender",
            vec![railing("1", 5_820_830.7), railing("2", 5_820_838.0)],
        );
        let documents = starter_documents(dir.path()).unwrap();
        let set = MapKind::Schoolyard.symbol_set(1000);
        let fences: Vec<&MapObject> = documents.candidates.parts[0]
            .objects
            .iter()
            .filter(|o| Some(o.symbol_id) == set.id_for_code("518"))
            .collect();
        let tag = |o: &MapObject, key: &str| {
            o.tags
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let ids: Vec<_> = fences
            .iter()
            .filter_map(|o| tag(o, "freemapper:source_id"))
            .collect();
        assert_eq!(ids, ["DEBE00FENCE", "Li_2015-05-02_2"], "{fences:?}");
        assert_eq!(
            tag(fences[0], "freemapper:also").as_deref(),
            Some("geoportal-berlin/sb-gelaender/Li_2015-05-02_1")
        );
        assert_eq!(
            tag(fences[1], "freemapper:currency").as_deref(),
            Some("2015-05-02")
        );
    }

    /// Serves a K5 map for the template area of a Berlin project (the pieces `fetch_k5` asks for).
    fn serve_k5(fetcher: &MapFetcher, project: &ProjectFile) {
        let grid = GridSpec::covering(
            &project.bbox().unwrap(),
            freemapper_adapters_de::berlin::K5_PIXEL_M,
        );
        for (piece, url) in freemapper_adapters_de::berlin::k5_pieces(&grid) {
            let mut png = Vec::new();
            image::RgbImage::from_pixel(piece.width, piece.height, image::Rgb([230, 220, 200]))
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .unwrap();
            fetcher.insert(&url, png);
        }
    }

    #[test]
    fn berlin_plus_attribution_lines() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        serve_berlin_layers(&fetcher, &project.region_bbox().unwrap());
        serve_k5(&fetcher, &project);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !messages
                .iter()
                .any(|m| m.contains("K5") && m.contains("warning")),
            "{messages:?}"
        );
        // The K5 template and its world file; the project record keeps the dataset date.
        assert!(dir.path().join(K5_RELPATH).exists());
        assert!(dir.path().join("templates/k5.pgw").exists());
        assert_eq!(
            project.k5.as_ref().unwrap().flight.as_deref(),
            Some("2026-01-02")
        );
        let lines = attribution_lines(&project, &[]);
        for line in [
            BERLIN_ATTRIBUTION,
            "Geoportal Berlin / Karte 1:5000 von Berlin (K5), dl-de/zero-2-0",
            "Geoportal Berlin / Baumbestand Berlin, dl-de/zero-2-0",
        ] {
            assert!(lines.contains(&line.to_string()), "{line}: {lines:?}");
        }
        // The starter map lists the K5 template, hidden behind the map.
        let documents = starter_documents(dir.path()).unwrap();
        let k5 = documents
            .map
            .templates
            .iter()
            .find(|t| t.relpath == K5_RELPATH)
            .expect("K5 template in the map");
        assert!(k5.georeferenced && k5.behind_map && !k5.visible);
        assert!(documents.map.notes.contains("Karte 1:5000 von Berlin"));

        // Without the K5 map (the service fails) and without trees there are neither lines.
        let mut bare = project.clone();
        bare.k5 = None;
        for file in ["strassenbaeume", "anlagenbaeume"] {
            bare.extra_sets
                .get_mut("berlin")
                .unwrap()
                .get_mut(file)
                .unwrap()
                .count = 0;
        }
        let lines = attribution_lines(&bare, &[]);
        assert!(lines.contains(&BERLIN_ATTRIBUTION.to_string()));
        assert!(
            !lines
                .iter()
                .any(|l| l.contains("K5") || l.contains("Baumbestand")),
            "{lines:?}"
        );
    }

    #[test]
    fn berlin_plus_2_attribution_lines() {
        const SURVEY: &str =
            "Geoportal Berlin / Straßenbefahrung 2014, dl-de/zero-2-0, Daten geändert";
        const REGISTERS: &str = "Geoportal Berlin / Öffentliche Beleuchtung, Zierbrunnen, Trinkwasserbrunnen, dl-de/zero-2-0";
        const HEIGHTS: &str = "Geoportal Berlin / Gebäudehöhen (Umweltatlas), dl-de/zero-2-0";
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        serve_berlin_layers(&fetcher, &project.region_bbox().unwrap());
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        let all = ["beleuchtung", "zierbrunnen", "trinkwasserbrunnen"];
        let lines = attribution_lines(&project, &all);
        for line in [SURVEY, REGISTERS, HEIGHTS] {
            assert!(lines.contains(&line.to_string()), "{line}: {lines:?}");
        }
        // A layer without features contributes nothing: no line for it.
        let without = |files: &[&str]| {
            let mut bare = project.clone();
            for file in files {
                bare.extra_sets
                    .get_mut("berlin")
                    .unwrap()
                    .get_mut(*file)
                    .unwrap()
                    .count = 0;
            }
            attribution_lines(&bare, &all)
        };
        // A register is named only when it drew objects, each on its own.
        let lines = attribution_lines(&project, &[]);
        assert!(
            !lines.iter().any(|l| l.contains("Zierbrunnen")),
            "{lines:?}"
        );
        assert!(lines.contains(&SURVEY.to_string()) && lines.contains(&HEIGHTS.to_string()));
        let lines = attribution_lines(&project, &["trinkwasserbrunnen", "beleuchtung"]);
        assert!(
            lines.contains(
                &"Geoportal Berlin / Öffentliche Beleuchtung, Trinkwasserbrunnen, dl-de/zero-2-0"
                    .to_string()
            ),
            "{lines:?}"
        );
        let lines = without(&["gebaeudehoehen"]);
        assert!(!lines.contains(&HEIGHTS.to_string()), "{lines:?}");
        let survey_files: Vec<&str> = project
            .extra_sets
            .records("berlin")
            .keys()
            .map(String::as_str)
            .filter(|f| f.starts_with("sb-"))
            .collect();
        let lines = without(&survey_files);
        assert!(!lines.contains(&SURVEY.to_string()), "{lines:?}");
    }

    #[test]
    fn register_attribution_names_only_the_registers_that_drew_objects() {
        const FOUNTAINS: &str = "Geoportal Berlin / Zierbrunnen, dl-de/zero-2-0";
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        serve_berlin_layers(&fetcher, &project.region_bbox().unwrap());
        fetch(dir.path(), &fetcher, &cache);
        // Stored register files: lamps and drinking fountains without a point, one ornamental
        // fountain in the map area.
        let store = |file: &str, points: &[(&str, (f64, f64))]| {
            let features: Vec<serde_json::Value> = points
                .iter()
                .map(|(layer, (e, n))| {
                    serde_json::json!({
                        "type": "Feature", "id": format!("{layer}.1"),
                        "geometry": {"type": "Point", "coordinates": [e, n]},
                        "properties": {"id": "1", freemapper_adapters_de::berlin::TYPE_KEY: layer}
                    })
                })
                .collect();
            let layer = serde_json::json!({"type": "FeatureCollection", "features": features});
            std::fs::write(layer_path(dir.path(), file), layer.to_string()).unwrap();
        };
        store("beleuchtung", &[]);
        store("trinkwasserbrunnen", &[]);
        store(
            "zierbrunnen",
            &[("bez_zierbrunnen", (392_800.0, 5_820_850.0))],
        );
        let documents = starter_documents(dir.path()).unwrap();
        for text in [&documents.attribution_text, &documents.map.notes] {
            assert!(text.contains(FOUNTAINS), "{text}");
            assert!(
                !text.contains("Beleuchtung") && !text.contains("Trinkwasserbrunnen"),
                "{text}"
            );
        }
        let sheet: Vec<&str> = documents
            .map
            .parts
            .iter()
            .flat_map(|p| &p.objects)
            .filter_map(|o| match &o.kind {
                MapObjectKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(sheet.iter().any(|t| t.contains(FOUNTAINS)), "{sheet:?}");
        // A register point far outside the map area draws nothing: no register line.
        store(
            "zierbrunnen",
            &[("bez_zierbrunnen", (393_400.0, 5_821_500.0))],
        );
        let documents = starter_documents(dir.path()).unwrap();
        assert!(
            !documents.attribution_text.contains("Zierbrunnen"),
            "{}",
            documents.attribution_text
        );
    }

    #[test]
    fn stored_berlin_buildings_take_the_footprint_date_of_the_height_layer() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        serve_berlin_layers(&fetcher, &project.region_bbox().unwrap());
        fetch(dir.path(), &fetcher, &cache);
        let dates = |dir: &Path| -> Vec<Option<NaiveDate>> {
            let stored = read_stored_buildings(dir).unwrap().unwrap();
            let gym = stored
                .buildings
                .iter()
                .find(|b| b.oid == "DEBE03YY600004AR");
            assert!(gym.is_some());
            stored.buildings.iter().map(|b| b.updated).collect()
        };
        // The height fixture is for another place: no building matches.
        assert!(dates(dir.path()).iter().all(Option::is_none));
        // A height feature of the school gymnasium gives its footprint date; the others stay.
        let path = layer_path(dir.path(), "gebaeudehoehen");
        let heights = serde_json::json!({"type": "FeatureCollection", "features": [{
            "type": "Feature", "id": "gebaeudehoehen.1", "geometry": null,
            "properties": {"gml_id": "DEBE03YY600004AR", "grundrissaktualitaet": "2015-08-27"}
        }]});
        std::fs::write(&path, heights.to_string()).unwrap();
        let stored = read_stored_buildings(dir.path()).unwrap().unwrap();
        let dated: Vec<_> = stored
            .buildings
            .iter()
            .filter(|b| b.updated.is_some())
            .map(|b| (b.oid.as_str(), b.updated))
            .collect();
        assert_eq!(dated, [("DEBE03YY600004AR", "2015-08-27".parse().ok())]);
        // Without the layer file the buildings are undated again.
        std::fs::remove_file(&path).unwrap();
        assert!(dates(dir.path()).iter().all(Option::is_none));
    }

    #[test]
    fn failing_k5_is_a_warning_and_tree_candidates_are_deduplicated() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        serve_berlin_layers(&fetcher, &project.region_bbox().unwrap());
        // The K5 service fails: the fetch goes on, the template is left out.
        let grid = GridSpec::covering(
            &project.bbox().unwrap(),
            freemapper_adapters_de::berlin::K5_PIXEL_M,
        );
        for (_, url) in freemapper_adapters_de::berlin::k5_pieces(&grid) {
            fetcher.failing.borrow_mut().push(url);
        }
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.k5.is_none());
        assert!(!dir.path().join(K5_RELPATH).exists());
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: the K5 map template is unavailable")),
            "{messages:?}"
        );
        assert!(
            !attribution_lines(&project, &[])
                .iter()
                .any(|l| l.contains("K5"))
        );

        // One cadastre tree with a 12 m crown inside the map area; OSM has a tree 1 m from it
        // (the same tree) and one 6 m away.
        let tree = serde_json::json!({"type": "FeatureCollection", "features": [{
            "type": "Feature", "id": "strassenbaeume.1",
            "geometry": {"type": "Point", "coordinates": [392_800.0, 5_820_850.0]},
            "properties": {"gisid": "TREE1", "art_bot": "Tilia cordata", "kronedurch": 12}}]});
        std::fs::write(
            dir.path().join("data/berlin/strassenbaeume.geojson"),
            tree.to_string(),
        )
        .unwrap();
        let osm_tree = |id: &str, de: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 392_800.0 + de,
                northing: 5_820_850.0,
            })
            .unwrap();
            OsmFeature {
                id: id.to_string(),
                tags: vec![("natural".to_string(), "tree".to_string())],
                geometry: crate::sources::osm::OsmGeometry::Point(p),
            }
        };
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&[
                osm_tree("node/1", 1.0),
                osm_tree("node/2", 6.0),
            ]),
        )
        .unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        let set = MapKind::Schoolyard.symbol_set(1000);
        let objects: Vec<&MapObject> = documents
            .candidates
            .parts
            .iter()
            .flat_map(|p| &p.objects)
            .collect();
        let tag = |o: &MapObject, key: &str| {
            o.tags
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let osm_ids: Vec<_> = objects
            .iter()
            .filter(|o| tag(o, "freemapper:source").as_deref() == Some("osm"))
            .filter_map(|o| tag(o, "freemapper:source_id"))
            .collect();
        assert_eq!(osm_ids, ["node/2"]);
        let large = objects
            .iter()
            .find(|o| {
                tag(o, "freemapper:source").as_deref() == Some("geoportal-berlin/strassenbaeume")
            })
            .expect("the cadastre tree");
        assert_eq!(Some(large.symbol_id), set.id_for_code("417"));
        assert_eq!(
            tag(large, "freemapper:baum").as_deref(),
            Some("Tilia cordata, Krone 12 m")
        );
    }

    #[test]
    fn berlin_canopies_are_map_objects_and_stairs_get_the_derived_terrain() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        fetch(dir.path(), &fetcher, &cache);
        let area = |id: &str, kind: &str, (e, n): (f64, f64), (w, h): (f64, f64)| {
            serde_json::json!({
                "type": "Feature", "id": format!("bauwerkeflaechen.{id}"),
                "geometry": {"type": "MultiPolygon", "coordinates": [[[
                    [e, n], [e + w, n], [e + w, n + h], [e, n + h], [e, n]]]]},
                "properties": {"uuid": id, "bezbwf": kind}})
        };
        let layer = serde_json::json!({"type": "FeatureCollection", "features": [
            area("DEBE00ROOF", "Überdachung", (392_760.0, 5_820_860.0), (6.0, 4.0)),
            area("DEBE00STEP", "Treppe", (392_760.0, 5_820_835.0), (6.0, 3.0)),
        ]});
        std::fs::write(
            dir.path().join("data/berlin/bauwerke-flaechen.geojson"),
            layer.to_string(),
        )
        .unwrap();
        let source = |o: &MapObject| {
            o.tags
                .iter()
                .find(|(k, _)| k == "freemapper:source")
                .map(|(_, v)| v.clone())
        };
        let set = MapKind::Schoolyard.symbol_set(1000);
        let stairs = |documents: &StarterDocuments| -> Vec<MapObject> {
            documents.candidates.parts[0]
                .objects
                .iter()
                // 3 m wide at 1:1000 × 1.25: the widest footprint.
                .filter(|o| Some(o.symbol_id) == set.id_for_code("532.9"))
                .cloned()
                .collect()
        };
        let documents = starter_documents(dir.path()).unwrap();
        let canopies: Vec<&MapObject> = documents
            .map
            .parts
            .iter()
            .find(|p| p.name == "default part")
            .unwrap()
            .objects
            .iter()
            .filter(|o| Some(o.symbol_id) == set.id_for_code("522"))
            .collect();
        assert_eq!(canopies.len(), 1);
        assert_eq!(
            source(canopies[0]).as_deref(),
            Some("geoportal-berlin/bauwerke-flaechen")
        );
        // Before `derive` there is no terrain: the short axis, guessed. Then the stair is 6 m
        // wide, more than 3 × 1.25 m: four parallel lines.
        let guessed = ("freemapper:direction".to_string(), "guessed".to_string());
        let wide = ("freemapper:size".to_string(), "wide".to_string());
        let before = stairs(&documents);
        assert_eq!(before.len(), 4);
        assert!(
            before
                .iter()
                .all(|o| o.tags.contains(&guessed) && o.tags.contains(&wide))
        );

        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(dir.path().join(TERRAIN_MOSAIC_RELPATH).exists());
        // The synthetic DGM rises 0.1 m per metre to the east: 0.6 m along the stair.
        let after = stairs(&starter_documents(dir.path()).unwrap());
        assert_eq!(after.len(), 1);
        assert!(!after[0].tags.contains(&guessed), "{:?}", after[0].tags);
        assert!(!after[0].tags.contains(&wide));
        assert!(
            after[0].coords[1].x > after[0].coords[0].x,
            "uphill to the east"
        );

        // Without stair areas (the surveyed ones included) `derive` keeps the terrain all the
        // same: the banks and cliffs follow it (ADR 0126).
        std::fs::write(
            dir.path().join("data/berlin/sb-treppe.geojson"),
            r#"{"type":"FeatureCollection","features":[]}"#,
        )
        .unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(dir.path().join(TERRAIN_MOSAIC_RELPATH).exists());
    }

    #[test]
    fn terrain_written_for_nas_stairs_without_edge() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        // The Berlin layers have no stairs; the stored NAS layer has one stair area.
        let nas = |with_edge: bool| {
            let (e, n) = (392_760.0, 5_820_835.0);
            let mut features = vec![serde_json::json!({
                "type": "Feature", "id": "DEMVHR030000STEP",
                "geometry": {"type": "Polygon", "coordinates": [[
                    [e, n], [e + 6.0, n], [e + 6.0, n + 3.0], [e, n + 3.0], [e, n]]]},
                "properties": {"oid": "DEMVHR030000STEP", "nas_type":
                    "AX_SonstigesBauwerkOderSonstigeEinrichtung", "bauwerksfunktion": "1620"}
            })];
            if with_edge {
                features.push(serde_json::json!({
                    "type": "Feature", "id": "DEMVHR030000EDGE",
                    "geometry": {"type": "LineString", "coordinates": [[e, n], [e + 6.0, n]]},
                    "properties": {"oid": "DEMVHR030000EDGE", "nas_type":
                        "AX_SonstigesBauwerkOderSonstigeEinrichtung", "bauwerksfunktion": "1630",
                        "gehoert_zu": "DEMVHR030000STEP"}
                }));
            }
            serde_json::json!({"type": "FeatureCollection", "features": features}).to_string()
        };
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.extra_sets.remove("berlin");
        project.nas_layers.insert(
            "sonstiges-bauwerk".to_string(),
            AlkisRecord {
                datasets: Vec::new(),
                bbox: [0.0, 0.0, 1e9, 1e9],
                fetched: NaiveDate::from_ymd_opt(2026, 11, 9).unwrap(),
                latest_update: None,
                count: 1,
                regions: Vec::new(),
            },
        );
        project.save(dir.path()).unwrap();
        let layer = dir.path().join("data/alkis-nas/sonstiges-bauwerk.geojson");
        std::fs::create_dir_all(layer.parent().unwrap()).unwrap();
        std::fs::write(&layer, nas(false)).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(dir.path().join(TERRAIN_MOSAIC_RELPATH).exists());
        // With its bottom edge too: `derive` keeps the terrain of a tile provider for every map.
        std::fs::write(&layer, nas(true)).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(dir.path().join(TERRAIN_MOSAIC_RELPATH).exists());
    }

    #[test]
    fn step_edges_of_the_stored_lines_become_one_stair() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        fetch(dir.path(), &fetcher, &cache);
        // Three step edges of one flight (one of them twice) and nothing else in the layer.
        let edge = |id: &str, n: f64| {
            serde_json::json!({
                "type": "Feature", "id": format!("bauwerkelinien.{id}"),
                "geometry": {"type": "MultiLineString", "coordinates": [[
                    [392_760.0, n], [392_763.0, n]]]},
                "properties": {"uuid": id, "bezbwf": "Freitreppe"}})
        };
        let n = 5_820_835.0;
        let layer = serde_json::json!({"type": "FeatureCollection", "features": [
            edge("E0", n), edge("E1", n + 0.3), edge("E1bis", n + 0.3), edge("E2", n + 0.6)]});
        std::fs::write(
            dir.path().join("data/berlin/bauwerke-linien.geojson"),
            layer.to_string(),
        )
        .unwrap();
        let set = MapKind::Schoolyard.symbol_set(1000);
        let stairs: Vec<MapObject> = starter_documents(dir.path()).unwrap().candidates.parts[0]
            .objects
            .iter()
            .filter(|o| {
                o.tags.contains(&(
                    "freemapper:source".to_string(),
                    "geoportal-berlin/bauwerke-linien".to_string(),
                ))
            })
            .cloned()
            .collect();
        assert_eq!(stairs.len(), 1, "{stairs:?}");
        // 3 m wide at 1:1000 × 1.25: the widest footprint, not yet wide.
        assert_eq!(Some(stairs[0].symbol_id), set.id_for_code("532.9"));
        // Across the edges: about north-south (the map is turned to magnetic north), 0.6 m on
        // the ground = 0.6 mm on paper.
        let [a, b] = [stairs[0].coords[0], stairs[0].coords[1]];
        let (dx, dy) = (f64::from(b.x - a.x), f64::from(b.y - a.y));
        assert!(dx.abs() < 0.2 * dy.abs(), "{a:?} → {b:?}");
        assert!((dx.hypot(dy) - 600.0).abs() < 10.0, "{a:?} → {b:?}");
    }

    #[test]
    fn osm_fence_along_an_alkis_fence_is_dropped_in_the_export() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        fetch(dir.path(), &fetcher, &cache);
        let (e, n) = (392_760.0, 5_820_835.0);
        let layer = serde_json::json!({"type": "FeatureCollection", "features": [{
            "type": "Feature", "id": "bauwerkelinien.Z",
            "geometry": {"type": "LineString", "coordinates": [[e, n], [e + 30.0, n]]},
            "properties": {"uuid": "DEBE00ZAUN", "bezbwf": "Zaun"}}]});
        std::fs::write(
            dir.path().join("data/berlin/bauwerke-linien.geojson"),
            layer.to_string(),
        )
        .unwrap();
        // OSM has the same fence 1 m off, and another one 10 m away.
        let fence = |id: &str, dn: f64| {
            let p = |de: f64| {
                crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                    easting: e + de,
                    northing: n + dn,
                })
                .unwrap()
            };
            OsmFeature {
                id: id.to_string(),
                tags: vec![("barrier".to_string(), "fence".to_string())],
                geometry: crate::sources::osm::OsmGeometry::Line(vec![p(0.0), p(30.0)]),
            }
        };
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&[fence("way/1", 1.0), fence("way/2", 10.0)]),
        )
        .unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        let tag = |o: &MapObject, key: &str| {
            o.tags
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let objects: Vec<&MapObject> = documents
            .candidates
            .parts
            .iter()
            .flat_map(|p| &p.objects)
            .collect();
        let osm_ids: Vec<_> = objects
            .iter()
            .filter(|o| tag(o, "freemapper:source").as_deref() == Some("osm"))
            .filter_map(|o| tag(o, "freemapper:source_id"))
            .collect();
        assert_eq!(osm_ids, ["way/2"]);
        let alkis = objects
            .iter()
            .find(|o| tag(o, "freemapper:source_id").as_deref() == Some("DEBE00ZAUN"))
            .expect("the ALKIS fence");
        assert_eq!(tag(alkis, "freemapper:also").as_deref(), Some("osm/way/1"));
    }

    #[test]
    fn nas_fence_beats_the_osm_fence_in_the_export() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _cache) = fetched_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        assert!(project.nas_layers.contains_key("sonstiges-bauwerk"));
        let bbox = project.bbox().unwrap();
        let (e, n) = (
            (bbox.min_e + bbox.max_e) / 2.0,
            (bbox.min_n + bbox.max_n) / 2.0,
        );
        // A stored NAS fence (map CRS) in the middle of the map, cut into two segments.
        let segment = |id: &str, from: f64, to: f64| {
            serde_json::json!({"type": "Feature", "id": id,
                "geometry": {"type": "LineString", "coordinates": [[e + from, n], [e + to, n]]},
                "properties": {"oid": id, "nas_type": "AX_SonstigesBauwerkOderSonstigeEinrichtung",
                    "beginnt": "2019-05-06", "bauwerksfunktion": "1740"}})
        };
        let layer = serde_json::json!({"type": "FeatureCollection", "features": [
            segment("DEBBAL00ZAUN1", 0.0, 2.0), segment("DEBBAL00ZAUN2", 2.0, 30.0)]});
        std::fs::write(
            dir.path().join("data/alkis-nas/sonstiges-bauwerk.geojson"),
            layer.to_string(),
        )
        .unwrap();
        // OSM has the same fence 1 m off, and another one 10 m away.
        let fence = |id: &str, dn: f64| {
            let p = |de: f64| {
                crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                    easting: e + de,
                    northing: n + dn,
                })
                .unwrap()
            };
            OsmFeature {
                id: id.to_string(),
                tags: vec![("barrier".to_string(), "fence".to_string())],
                geometry: crate::sources::osm::OsmGeometry::Line(vec![p(0.0), p(30.0)]),
            }
        };
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&[fence("way/1", 1.0), fence("way/2", 10.0)]),
        )
        .unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        let tag = |o: &MapObject, key: &str| {
            o.tags
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let objects: Vec<&MapObject> = documents
            .candidates
            .parts
            .iter()
            .flat_map(|p| &p.objects)
            .collect();
        let osm_ids: Vec<_> = objects
            .iter()
            .filter(|o| tag(o, "freemapper:source").as_deref() == Some("osm"))
            .filter_map(|o| tag(o, "freemapper:source_id"))
            .filter(|id| id == "way/1" || id == "way/2")
            .collect();
        assert_eq!(osm_ids, ["way/2"]);
        let nas: Vec<&&MapObject> = objects
            .iter()
            .filter(|o| {
                tag(o, "freemapper:source").as_deref() == Some("alkis-nas/sonstiges-bauwerk")
            })
            .collect();
        assert_eq!(nas.len(), 1, "the two segments are one fence");
        assert_eq!(
            Some(nas[0].symbol_id),
            project
                .map_kind
                .symbol_set(project.scale_denominator)
                .id_for_code("518")
        );
        assert_eq!(tag(nas[0], "freemapper:alkis").as_deref(), Some("Zaun"));
        assert_eq!(
            tag(nas[0], "freemapper:currency").as_deref(),
            Some("2019-05-06")
        );
        assert_eq!(
            tag(nas[0], "freemapper:also").as_deref(),
            Some("alkis-nas/sonstiges-bauwerk/DEBBAL00ZAUN2; osm/way/1")
        );
    }

    #[test]
    fn run_says_when_the_kept_map_lacks_the_canopies() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        fetch(dir.path(), &fetcher, &cache);
        let roof = serde_json::json!({"type": "FeatureCollection", "features": [{
            "type": "Feature", "id": "bauwerkeflaechen.DEBE00ROOF",
            "geometry": {"type": "MultiPolygon", "coordinates": [[[
                [392_760.0, 5_820_860.0], [392_766.0, 5_820_860.0], [392_766.0, 5_820_864.0],
                [392_760.0, 5_820_864.0], [392_760.0, 5_820_860.0]]]]},
            "properties": {"uuid": "DEBE00ROOF", "bezbwf": "Überdachung"}}]});
        std::fs::write(
            dir.path().join("data/berlin/bauwerke-flaechen.geojson"),
            roof.to_string(),
        )
        .unwrap();
        // A map from before the canopies: it has the ALKIS buildings, but no 522.
        let map = map_path(dir.path());
        std::fs::write(
            &map,
            format!("edited in OOM {ALKIS_SOURCE_TAG} {ORTHOPHOTO_RELPATH}"),
        )
        .unwrap();
        let run = |force: bool| {
            run_project(
                dir.path(),
                &fetcher,
                &cache,
                FetchMode::Offline,
                force,
                &mut |_| {},
            )
            .unwrap()
            .map
        };
        assert_eq!(
            run(false),
            MapOutcome::Kept {
                map: map.clone(),
                old_candidates: false,
                references_images: true,
                missing_buildings: false,
                missing_canopies: true,
                paper_frames: false,
            }
        );
        // Written again with force, the map has them.
        assert_eq!(run(true), MapOutcome::Written(map.clone()));
        assert!(matches!(
            run(false),
            MapOutcome::Kept {
                missing_canopies: false,
                ..
            }
        ));
    }

    #[test]
    fn passages_survive_without_any_extra_layer() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        // Every extra layer is gone, the buildings still carry the parts.
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        std::fs::remove_dir_all(dir.path().join("data/berlin")).unwrap();
        assert!(stored_set_layers(dir.path(), &project).unwrap().is_empty());
        add_passage_part(dir.path());
        let found = berlin_candidates(dir.path());
        assert_eq!(
            found,
            [(
                "522".to_string(),
                "geoportal-berlin/building-parts".to_string()
            )]
        );
    }

    #[test]
    fn berlin_layers_left_out_for_lack_of_space_keep_the_stored_ones() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert!(!project.extra_sets.records("berlin").is_empty());
        let calls = fetcher.calls.get();
        let mut messages = Vec::new();
        // The disk plan left the layers out: no request, the stored layers stay.
        let records = fetch_berlin_layers_into(
            dir.path(),
            &fetcher,
            &region_bbox,
            project.map_kind,
            FetchMode::Online,
            true,
            project.extra_sets.records("berlin"),
            &mut |m: Note| messages.push(m.to_string()),
        );
        assert_eq!(fetcher.calls.get(), calls);
        assert_eq!(&records, project.extra_sets.records("berlin"));
        assert!(
            dir.path()
                .join("data/berlin/bauwerke-flaechen.geojson")
                .exists()
        );
    }

    #[test]
    fn berlin_layers_are_stored_and_recorded() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);

        // Schoolyard map: the plus-1 layers (relief is for sprint maps), the survey layers of
        // both kinds and the schoolyard ones; an empty layer is stored too.
        let files: Vec<&str> = project
            .extra_sets
            .records("berlin")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            files,
            [
                "anlagenbaeume",
                "bauwerke-flaechen",
                "bauwerke-linien",
                "beleuchtung",
                "gebaeudehoehen",
                "sb-gelaender",
                "sb-mauer",
                "sb-moebel",
                "sb-objekte",
                "sb-treppe",
                "strassenbaeume",
                "trinkwasserbrunnen",
                "vegetation-linien",
                "zierbrunnen"
            ]
        );
        // Three lamps in operation of four, four railings of two types, three stairs.
        let counts: Vec<usize> = project
            .extra_sets
            .records("berlin")
            .values()
            .map(|r| r.count)
            .collect();
        assert_eq!(counts, [4, 10, 8, 3, 4, 4, 0, 0, 0, 3, 4, 0, 0, 3]);
        assert!(
            dir.path()
                .join("data/berlin/vegetation-linien.geojson")
                .exists()
        );
        assert!(!dir.path().join("data/berlin/relief.geojson").exists());
        assert!(
            !messages.iter().any(|m| m.contains("warning: Berlin")),
            "{messages:?}"
        );

        let stored = stored_set_layers(dir.path(), &project).unwrap();
        let sizes: Vec<(&str, usize)> = stored
            .iter()
            .flat_map(|set| set.layers.iter())
            .map(|l| (l.name.as_str(), l.features.len()))
            .collect();
        assert_eq!(
            sizes,
            [
                ("bauwerke-flaechen", 10),
                ("bauwerke-linien", 8),
                ("vegetation-linien", 0),
                ("strassenbaeume", 4),
                ("anlagenbaeume", 4),
                ("sb-treppe", 3),
                ("sb-mauer", 0),
                ("sb-gelaender", 4),
                ("sb-moebel", 0),
                ("sb-objekte", 0),
                ("beleuchtung", 3),
                ("zierbrunnen", 3),
                ("trinkwasserbrunnen", 0),
                ("gebaeudehoehen", 4)
            ]
        );
        // The stored survey features carry their type and survey date.
        let railings = stored
            .iter()
            .flat_map(|set| set.layers.iter())
            .find(|l| l.name == "sb-gelaender")
            .unwrap();
        assert_eq!(
            railings.features[0]["properties"]["freemapper:layer"],
            "bf_gelaender"
        );
        assert_eq!(
            railings.features[0]["properties"]["survey_date"],
            "2015-05-02"
        );
        // The records survive the project file.
        assert_eq!(ProjectFile::load(dir.path()).unwrap(), project);
    }

    #[test]
    fn failing_berlin_layer_is_a_warning() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        let lines = &freemapper_adapters_de::berlin::EXTRA_LAYERS[1];
        fetcher
            .failing
            .borrow_mut()
            .push(freemapper_adapters_de::berlin::wfs_url(
                lines.service,
                lines.types[0].name,
                &region_bbox,
            ));
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !project
                .extra_sets
                .records("berlin")
                .contains_key("bauwerke-linien")
        );
        assert!(
            project
                .extra_sets
                .records("berlin")
                .contains_key("bauwerke-flaechen")
        );
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: Berlin bauwerke-linien unavailable")),
            "{messages:?}"
        );
        assert!(
            !dir.path()
                .join("data/berlin/bauwerke-linien.geojson")
                .exists()
        );
    }

    #[test]
    fn brandenburg_project_makes_no_berlin_layer_request() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.extra_sets.records("berlin").is_empty());
        assert!(!dir.path().join(BERLIN_LAYERS_DIR).exists());
        assert!(
            !fetcher
                .log
                .borrow()
                .iter()
                .any(|url| url.contains("gdi.berlin.de/services/wfs/baumbestand")
                    || url.contains("bauwerke")),
            "no Berlin request outside Berlin"
        );
        assert!(stored_set_layers(dir.path(), &project).unwrap().is_empty());
    }

    #[test]
    fn nas_exception_report_skips_the_layer() {
        use crate::sources::alkis_nas::{LGB_NAS, test_support};
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        // Every other NAS layer is empty there.
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let bbox = ProjectFile::load(dir.path()).unwrap().bbox().unwrap();
        let url = |type_name: &str| LGB_NAS.get_feature_url(type_name, &bbox);
        let serve = |type_name: &str, answer: &str| {
            fetcher.insert(&url(type_name), answer.as_bytes().to_vec());
        };
        const WALLS: &str = "adv:AX_SonstigesBauwerkOderSonstigeEinrichtung";
        const HEDGES: &str = "adv:AX_Vegetationsmerkmal";
        serve(WALLS, test_support::SONSTIGES_BAUWERK);
        serve(HEDGES, test_support::EXCEPTION);
        let calls = fetcher.log.borrow().len();
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);

        // Schoolyard map: four layers asked once each; the hedges answer an exception report,
        // which is not asked again, and the layer is left out with a warning.
        let asked: Vec<String> = fetcher.log.borrow()[calls..]
            .iter()
            .filter(|u| u.starts_with(&*LGB_NAS.url))
            .cloned()
            .collect();
        assert_eq!(asked.len(), 4, "{asked:?}");
        let files: Vec<&str> = project.nas_layers.keys().map(String::as_str).collect();
        assert_eq!(
            files,
            [
                "bauwerk-gewaesser",
                "sonstiges-bauwerk",
                "untergeordnetes-gewaesser"
            ]
        );
        let warning = messages
            .iter()
            .find(|m| m.starts_with("warning: ALKIS NAS vegetationsmerkmal unavailable ("))
            .unwrap_or_else(|| panic!("{messages:?}"));
        assert!(
            warning.contains("InvalidParameterValue: no geometry property")
                && warning.ends_with("; layer skipped"),
            "{warning}"
        );
        let walls = &project.nas_layers["sonstiges-bauwerk"];
        assert_eq!(walls.count, 5);
        assert_eq!(walls.latest_update, NaiveDate::from_ymd_opt(2013, 1, 29));
        assert_eq!(walls.regions, [regions::BRANDENBURG]);
        let stored =
            std::fs::read_to_string(dir.path().join("data/alkis-nas/sonstiges-bauwerk.geojson"))
                .unwrap();
        assert_eq!(
            freemapper_sources::layer_file::parse_layer(&stored)
                .unwrap()
                .len(),
            5
        );
        assert!(
            !dir.path()
                .join("data/alkis-nas/vegetationsmerkmal.geojson")
                .exists()
        );
        assert_eq!(ProjectFile::load(dir.path()).unwrap(), project);

        // Next time the walls fail and the hedges answer: the stored walls stay.
        serve(WALLS, test_support::EXCEPTION);
        serve(HEDGES, test_support::VEGETATION);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m
                .starts_with("warning: ALKIS NAS sonstiges-bauwerk unavailable (")
                && m.ends_with("; keeping the stored layer")),
            "{messages:?}"
        );
        assert_eq!(project.nas_layers["sonstiges-bauwerk"], *walls);
        assert_eq!(project.nas_layers["vegetationsmerkmal"].count, 3);
        assert_eq!(project.nas_layers.len(), 4);

        // Offline nothing is asked and every stored layer stays.
        let calls = fetcher.log.borrow().len();
        let mut messages = Vec::new();
        let offline = fetch_project(dir.path(), &fetcher, &cache, FetchMode::Offline, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert_eq!(offline.nas_layers, project.nas_layers);
        assert!(
            !fetcher.log.borrow()[calls..]
                .iter()
                .any(|u| u.starts_with(&*LGB_NAS.url))
        );
        assert!(
            dir.path()
                .join("data/alkis-nas/vegetationsmerkmal.geojson")
                .exists()
        );
    }

    #[test]
    fn leaving_berlin_deletes_stored_layers_only_online() {
        let dir = tempfile::tempdir().unwrap();
        let path = layer_path(dir.path(), "relief");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"{}").unwrap();
        let record = AlkisRecord {
            datasets: Vec::new(),
            bbox: [0.0; 4],
            fetched: NaiveDate::from_ymd_opt(2026, 11, 8).unwrap(),
            latest_update: None,
            count: 0,
            regions: vec![regions::BERLIN],
        };
        let previous = BTreeMap::from([("relief".to_string(), record)]);
        // Strausberg, Brandenburg.
        let away = BoundingBox {
            min_e: 421_490.0,
            min_n: 5_821_580.0,
            max_e: 421_736.0,
            max_n: 5_821_896.0,
        };
        let fetcher = MapFetcher::default();
        let mut messages = Vec::new();
        let mut progress = |m: Note| messages.push(m.to_string());
        let kept = fetch_berlin_layers_into(
            dir.path(),
            &fetcher,
            &away,
            MapKind::Sprint,
            FetchMode::Offline,
            false,
            &previous,
            &mut progress,
        );
        assert_eq!(kept, previous, "offline never forgets stored layers");
        assert!(path.exists());
        let kept = fetch_berlin_layers_into(
            dir.path(),
            &fetcher,
            &away,
            MapKind::Sprint,
            FetchMode::Online,
            false,
            &previous,
            &mut progress,
        );
        assert!(kept.is_empty());
        assert!(!path.exists());
        assert_eq!(fetcher.calls.get(), 0);
        assert_eq!(
            messages,
            ["removing the stored Berlin layers: the map area is no longer near Berlin"]
        );
    }

    /// Path of the stored extra Berlin layer `file` of the table.
    fn layer_path(dir: &Path, file: &str) -> PathBuf {
        assert!(
            berlin::EXTRA_LAYERS.iter().any(|layer| layer.file == file),
            "a layer of the table"
        );
        dir.join(BERLIN_LAYERS_DIR).join(format!("{file}.geojson"))
    }

    /// Removes a file a test put outside its temporary folder, also when the test fails.
    struct RemovedAtEnd(PathBuf);

    impl Drop for RemovedAtEnd {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// A Berlin layer record under `key`, as a crafted project file would hold it.
    fn layer_record_toml(key: &str) -> String {
        // TOML spells NUL `\u0000`, Rust `\0`.
        let key = format!("{key:?}").replace(r"\0", r"\u0000");
        format!(
            "\n[berlin_layers.{key}]\nbbox = [0.0, 0.0, 1.0, 1.0]\nfetched = \"2026-11-08\"\ncount = 1\n"
        )
    }

    fn some_layer_record() -> AlkisRecord {
        AlkisRecord {
            datasets: Vec::new(),
            bbox: [0.0; 4],
            fetched: NaiveDate::from_ymd_opt(2026, 11, 8).unwrap(),
            latest_update: None,
            count: 0,
            regions: vec![regions::BERLIN],
        }
    }

    const IGNORED_LAYER_WARNING: &str = "warning: freemapper.toml: ignored the Berlin layer entry";

    /// A layer entry a set does not have is named by the state of the set (ADR 0149).
    #[test]
    fn an_unknown_layer_entry_of_a_set_names_its_state() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _cache) = berlin_school(&fetcher);
        let file = dir.path().join(PROJECT_FILE_NAME);
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str(
            "\n[extra_sets.lgv-feinkartierung.no-such-layer]\nbbox = [0.0, 0.0, 1.0, 1.0]\n\
             fetched = \"2026-11-08\"\ncount = 1\n",
        );
        std::fs::write(&file, text).unwrap();
        let mut warnings = Vec::new();
        ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string())).unwrap();
        assert!(
            warnings.iter().any(|w| w
                .starts_with("warning: freemapper.toml: ignored the Hamburg layer entry")),
            "{warnings:?}"
        );
    }

    /// Berlin's records are a set like the others in memory (`extra_sets["berlin"]`) and keep the
    /// field of older project files on disk, `[berlin_layers.*]` (ADR 0149).
    #[test]
    fn berlins_records_are_a_set_kept_as_berlin_layers_on_disk() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _cache) = berlin_school(&fetcher);
        let file = dir.path().join(PROJECT_FILE_NAME);
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str(&layer_record_toml("bauwerke-flaechen"));
        std::fs::write(&file, text).unwrap();
        let project = ProjectFile::load(dir.path()).unwrap();
        assert!(
            project
                .extra_sets
                .get("berlin")
                .is_some_and(|layers| layers.contains_key("bauwerke-flaechen")),
            "{:?}",
            project.extra_sets
        );
        project.save(dir.path()).unwrap();
        let saved = std::fs::read_to_string(&file).unwrap();
        assert!(
            saved.contains("[berlin_layers.bauwerke-flaechen]"),
            "{saved}"
        );
        assert!(!saved.contains("extra_sets"), "{saved}");
    }

    #[test]
    fn berlin_layer_keys_never_delete_files_outside_the_layers_folder() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        // `../../evil` leads to the project folder itself, three steps up out of it.
        let inside = dir.path().join("evil.geojson");
        std::fs::write(&inside, b"{}").unwrap();
        let name = format!("{}-evil", dir.path().file_name().unwrap().to_str().unwrap());
        let outside = dir.path().parent().unwrap().join(format!("{name}.geojson"));
        std::fs::write(&outside, b"{}").unwrap();
        let _outside = RemovedAtEnd(outside.clone());
        let file = dir.path().join(PROJECT_FILE_NAME);
        let mut text = std::fs::read_to_string(&file).unwrap();
        text.push_str(&layer_record_toml("../../evil"));
        text.push_str(&layer_record_toml(&format!("../../../{name}")));
        std::fs::write(&file, text).unwrap();
        // The layers folder exists, so the system would resolve the `..`.
        std::fs::create_dir_all(dir.path().join(BERLIN_LAYERS_DIR)).unwrap();

        let (project, messages) = fetch(dir.path(), &fetcher, &cache);

        assert!(outside.exists(), "the file outside the project is kept");
        assert!(inside.exists(), "the file in the project folder is kept");
        let warnings: Vec<&String> = messages
            .iter()
            .filter(|m| m.starts_with(IGNORED_LAYER_WARNING))
            .collect();
        assert_eq!(warnings.len(), 2, "{messages:?}");
        assert!(
            warnings.iter().any(|w| w.contains(r#""../../evil""#)),
            "{warnings:?}"
        );
        assert!(
            project
                .extra_sets
                .records("berlin")
                .keys()
                .all(|k| !k.contains(".."))
        );
        let saved = ProjectFile::load(dir.path()).unwrap();
        assert!(
            saved
                .extra_sets
                .records("berlin")
                .keys()
                .all(|k| !k.contains(".."))
        );
        assert!(
            saved
                .extra_sets
                .records("berlin")
                .contains_key("bauwerke-flaechen")
        );
    }

    #[test]
    fn stored_layers_count_as_downloaded_only_where_they_cover() {
        let today = chrono::Local::now().date_naive();
        let item = |dir: &Path, cache: &Cache, what: &str| {
            crate::layers::estimate_download(dir, cache, today)
                .unwrap()
                .items
                .into_iter()
                .find(|i| i.what == what)
                .unwrap_or_else(|| panic!("{what}"))
        };
        let moved = |records: &mut BTreeMap<String, AlkisRecord>| {
            for record in records.values_mut() {
                record.bbox = [0.0, 0.0, 1.0, 1.0];
            }
        };
        // Brandenburg: the NAS layers of the fetch cover the area; moved elsewhere, they do not.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let nas = crate::layers::NAS_LAYERS_ITEM;
        assert!(item(dir.path(), &cache, nas).cached);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        assert!(!project.nas_layers.is_empty());
        moved(&mut project.nas_layers);
        project.save(dir.path()).unwrap();
        assert!(!item(dir.path(), &cache, nas).cached);
        // The same for the Berlin layers.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        serve_berlin_layers(&fetcher, &region_bbox);
        fetch(dir.path(), &fetcher, &cache);
        let berlin = "Berlin ALKIS structures, tree cadastre, street survey and point layers";
        assert!(item(dir.path(), &cache, berlin).cached);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        moved(project.extra_sets.get_mut("berlin").unwrap());
        project.save(dir.path()).unwrap();
        assert!(!item(dir.path(), &cache, berlin).cached);
    }

    #[cfg(unix)]
    #[test]
    fn nas_part_file_link_is_not_followed() {
        use crate::sources::alkis_nas::{LGB_NAS, test_support};
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let bbox = ProjectFile::load(dir.path()).unwrap().bbox().unwrap();
        fetcher.insert(
            &LGB_NAS.get_feature_url("adv:AX_SonstigesBauwerkOderSonstigeEinrichtung", &bbox),
            test_support::SONSTIGES_BAUWERK.as_bytes().to_vec(),
        );
        // A part file of the old fixed name that is a link to a file outside the project.
        let outside = tempfile::tempdir().unwrap();
        let victim = outside.path().join("victim.geojson");
        std::fs::write(&victim, b"secret").unwrap();
        let layers = dir.path().join(NAS_LAYERS_DIR);
        std::fs::create_dir_all(&layers).unwrap();
        std::os::unix::fs::symlink(&victim, layers.join("answer.gml.part")).unwrap();
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(std::fs::read(&victim).unwrap(), b"secret");
        assert_eq!(project.nas_layers["sonstiges-bauwerk"].count, 5);
        // The downloads used fresh names of their own, removed after each answer; the link is
        // not freemapper's and stays.
        let parts: Vec<String> = std::fs::read_dir(&layers)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".part"))
            .collect();
        assert_eq!(parts, ["answer.gml.part"]);
    }

    #[cfg(unix)]
    #[test]
    fn nas_stale_parts_behind_a_linked_folder_survive() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        // The NAS folder is a link to a folder outside the project that holds an old part file.
        let outside = tempfile::tempdir().unwrap();
        let victim = outside.path().join("x.part");
        let file = std::fs::File::create(&victim).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(86_400))
            .unwrap();
        drop(file);
        std::fs::create_dir_all(dir.path().join("data")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join(NAS_LAYERS_DIR)).unwrap();
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            victim.exists(),
            "the part file outside the project was removed"
        );
        assert!(project.nas_layers.is_empty());
        assert!(
            messages
                .iter()
                .any(|m| m.contains("leads out of the project folder")),
            "{messages:?}"
        );
    }

    /// An area in Łódź: Poland has a cadastre (EGiB), so an online fetch of the buildings and of
    /// the land use asks its service, once each, and stores what comes back.
    #[test]
    fn online_fetch_in_poland_asks_the_cadastre_of_gugik() {
        let area = FetchArea::new(
            BoundingBox {
                min_e: 806_500.0,
                min_n: 5_737_500.0,
                max_e: 807_500.0,
                max_n: 5_738_500.0,
            },
            Crs::Utm34,
        );
        assert!(!no_cadastre(&area.region_bbox) && outside_germany(&area.region_bbox));
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://mapy.geoportal.gov.pl/wss/service/PZGIK/EGIB/WFS/UslugaZbiorcza",
            br#"<wfs:FeatureCollection xmlns:wfs="w"></wfs:FeatureCollection>"#.to_vec(),
        );
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(cache_dir.path().to_path_buf());
        let dir = tempfile::tempdir().unwrap();
        let mut lines = Vec::new();
        let mut progress = |note: Note| lines.push(note.to_string());
        let record = fetch_buildings_into(
            dir.path(),
            &fetcher,
            &cache,
            &area,
            FetchMode::Online,
            None,
            &mut progress,
        )
        .unwrap();
        let land_use = fetch_land_use_into(
            dir.path(),
            &fetcher,
            &cache,
            &area,
            FetchMode::Online,
            None,
            &mut progress,
        );
        assert!(record.is_some() && land_use.is_some());
        // The lines name the cadastre of Poland, not the German one.
        assert!(
            lines
                .iter()
                .any(|l| l.contains("downloading EGiB buildings")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("downloading EGiB land use")),
            "{lines:?}"
        );
        assert!(lines.iter().all(|l| !l.contains("ALKIS")), "{lines:?}");
        // The stand-in answers with nothing, so the BDOT10k fallback asks its index as well; the
        // cadastre requests are the ones this test is about.
        let log = fetcher.log.borrow();
        let egib: Vec<_> = log.iter().filter(|u| u.contains("/EGIB/WFS/")).collect();
        // An empty first answer is asked twice more before it counts as a gap.
        assert_eq!(egib.len(), 6, "{log:?}");
        assert!(
            egib[..3].iter().all(|u| u.contains("TYPENAMES=ms:budynki")),
            "{log:?}"
        );
        assert!(
            egib[3..].iter().all(|u| u.contains("TYPENAMES=ms:dzialki")),
            "{log:?}"
        );
        assert!(dir.path().join(BUILDINGS_RELPATH).exists());
    }

    /// Innsbruck lies well inside Tirol: an online fetch of the buildings of a map there asks the
    /// roofs of the state, although Austria has no cadastre, and stores their footprints.
    /// Salzburg has no such service: the BEV is asked (ADR 0223, 0228).
    #[test]
    fn online_fetch_in_tirol_asks_the_roofs_of_the_state_and_in_salzburg_the_bev() {
        let run = |region: BoundingBox, crs: Crs, answer: String| {
            let area = FetchArea::new(region, crs);
            let fetcher = MapFetcher::default();
            fetcher.insert_prefix(
                "https://dservices3.arcgis.com/",
                answer.clone().into_bytes(),
            );
            fetcher.insert_prefix("https://data.bev.gv.at/", answer.into_bytes());
            let cache_dir = tempfile::tempdir().unwrap();
            let cache = CacheDir::new(cache_dir.path().to_path_buf());
            let dir = tempfile::tempdir().unwrap();
            let mut lines = Vec::new();
            let mut progress = |note: Note| lines.push(note.to_string());
            let record = fetch_buildings_into(
                dir.path(),
                &fetcher,
                &cache,
                &area,
                FetchMode::Online,
                None,
                &mut progress,
            )
            .unwrap();
            let stored = std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).unwrap();
            let log = fetcher.log.borrow().clone();
            (record, stored, log, lines)
        };
        let innsbruck = Crs::Utm32.forward(LatLon {
            lat: 47.2692,
            lon: 11.4041,
        });
        let (e, n) = (innsbruck.easting, innsbruck.northing);
        // Two roofs of one house that touch: one building in the store.
        let roof = |x: f64| {
            format!(
                r#"{{"type":"Feature","geometry":{{"type":"Polygon","coordinates":[[[{x},{n}],[{x},{n2}],[{x2},{n2}],[{x2},{n}],[{x},{n}]]]}},"properties":{{"OBJECTID":1}}}}"#,
                n2 = n + 10.0,
                x2 = x + 10.0
            )
        };
        let answer = format!(
            r#"{{"type":"FeatureCollection","features":[{},{}]}}"#,
            roof(e),
            roof(e + 10.0)
        );
        let tirol = lon_lat_box(11.4000, 47.2670, 11.4080, 47.2715);
        let (record, stored, log, lines) = run(tirol, Crs::Utm32, answer.clone());
        assert!(record.is_some());
        assert_eq!(log.len(), 1, "{log:?}");
        assert!(log[0].contains("srsName=EPSG:25832"), "{log:?}");
        assert_eq!(stored.matches("ATTI").count(), 2, "{stored}");
        assert!(
            lines
                .iter()
                .any(|l| l.contains("downloading BEV/Tirol/Wien buildings")),
            "{lines:?}"
        );
        // Salzburg: the BEV is asked, and its footprints are stored.
        let salzburg = lon_lat_box(13.0500, 47.7990, 13.0600, 47.8040);
        let (record, stored, log, _) = run(salzburg, Crs::Utm33, answer);
        assert!(record.is_some());
        assert_eq!(log.len(), 1, "{log:?}");
        assert!(log[0].contains("BEVdataDLM"), "{log:?}");
        assert!(!stored.contains("ATTI"), "{stored}");
        assert_eq!(stored.matches("ATBV").count(), 2, "{stored}");
    }
    /// The progress lines of the cadastre downloads say ALKIS for a map in Germany, EGiB for
    /// one in Poland and RÚIAN for one in Czechia; the same message ids serve both.
    #[test]
    fn the_cadastre_lines_name_the_cadastre_of_the_region() {
        let berlin = lon_lat_box(13.370, 52.510, 13.380, 52.516);
        let lodz = lon_lat_box(19.450, 51.760, 19.460, 51.766);
        assert_eq!(cadastre_name(&berlin), "ALKIS");
        assert_eq!(cadastre_name(&lodz), "EGiB");
        let prague = lon_lat_box(14.419, 50.086, 14.4245, 50.089);
        assert_eq!(cadastre_name(&prague), "RÚIAN");
        let utrecht = lon_lat_box(5.119, 52.089, 5.124, 52.092);
        assert_eq!(cadastre_name(&utrecht), "BAG/BGT");
        let line = |bbox: &BoundingBox| {
            note!(
                "progress-alkis-buildings",
                cadastre = cadastre_name(bbox),
                count = 3
            )
            .to_string()
        };
        assert_eq!(line(&berlin), "3 ALKIS buildings");
        assert_eq!(line(&lodz), "3 EGiB buildings");
    }

    /// Offline, the lines about a stored file name the cadastre of the region and follow what
    /// is stored: no file, a file without a record, and a file with a record that covers the area.
    #[test]
    fn offline_cadastre_lines_follow_the_stored_file() {
        let cases = [
            // (area, the cadastre named in the lines)
            (
                FetchArea::new(
                    BoundingBox {
                        min_e: 806_500.0,
                        min_n: 5_737_500.0,
                        max_e: 807_500.0,
                        max_n: 5_738_500.0,
                    },
                    Crs::Utm34,
                ),
                "EGiB",
            ),
            (
                FetchArea::new(lon_lat_box(13.370, 52.510, 13.380, 52.516), Crs::Utm33),
                "ALKIS",
            ),
        ];
        for (area, cadastre) in cases {
            let covering = AlkisRecord {
                datasets: Vec::new(),
                bbox: [
                    area.bbox.min_e.floor() - 10.0,
                    area.bbox.min_n.floor() - 10.0,
                    area.bbox.max_e.ceil() + 10.0,
                    area.bbox.max_n.ceil() + 10.0,
                ],
                fetched: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
                latest_update: None,
                count: 0,
                regions: Vec::new(),
            };
            let fetcher = MapFetcher::default();
            let cache_dir = tempfile::tempdir().unwrap();
            let cache = CacheDir::new(cache_dir.path().to_path_buf());
            let unknown = format!("{cadastre} buildings coverage unknown");
            let no_land_use = format!("no {cadastre} land use stored");
            // (file stored, record) -> (coverage warning, land use line)
            for (stored, record, warns, says) in [
                (false, None, false, true),
                (true, None, true, true),
                (true, Some(&covering), false, false),
            ] {
                let dir = tempfile::tempdir().unwrap();
                if stored {
                    for relpath in [BUILDINGS_RELPATH, LAND_USE_RELPATH] {
                        let file = dir.path().join(relpath);
                        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                        std::fs::write(file, r#"{"features":[],"type":"FeatureCollection"}"#)
                            .unwrap();
                    }
                }
                let mut lines = Vec::new();
                let mut progress = |note: Note| lines.push(note.to_string());
                let _ = fetch_buildings_into(
                    dir.path(),
                    &fetcher,
                    &cache,
                    &area,
                    FetchMode::Offline,
                    record,
                    &mut progress,
                );
                let _ = fetch_land_use_into(
                    dir.path(),
                    &fetcher,
                    &cache,
                    &area,
                    FetchMode::Offline,
                    record,
                    &mut progress,
                );
                let case = format!(
                    "{cadastre} stored={stored} record={}: {lines:?}",
                    record.is_some()
                );
                assert_eq!(lines.iter().any(|l| l.contains(&unknown)), warns, "{case}");
                assert_eq!(
                    lines.iter().any(|l| l.contains(&no_land_use)),
                    says,
                    "{case}"
                );
            }
        }
    }

    /// The projected box (EPSG:25833) of a lon/lat rectangle, as `check_area` gets it.
    /// Only a service that does not answer makes the buildings fall back to OSM: a refusal of
    /// the host policy, a full disk and a stop reach the person as they are.
    #[test]
    fn only_a_service_that_does_not_answer_is_a_reason_to_fall_back_to_osm() {
        let http = FetchError::Http {
            url: "https://example.org/".into(),
            message: "HTTP 503".into(),
        };
        assert!(service_did_not_answer(&ProjectError::Fetch(http)));
        assert!(service_did_not_answer(&ProjectError::Fetch(
            FetchError::NotFound("https://example.org/".into())
        )));
        assert!(service_did_not_answer(&ProjectError::Fetch(
            FetchError::TooLarge {
                url: "https://example.org/".into(),
                limit_mb: 1,
            }
        )));
        assert!(service_did_not_answer(&ProjectError::BuildingsNotFetched));
        assert!(!service_did_not_answer(&ProjectError::Cancelled));
        assert!(!service_did_not_answer(&ProjectError::Fetch(
            FetchError::Cancelled
        )));
        assert!(!service_did_not_answer(&ProjectError::Io(
            PathBuf::from("x"),
            std::io::Error::other("disk full"),
        )));
    }

    /// Austria falls back to the OSM buildings; a German state does not.
    #[test]
    fn only_austria_falls_back_to_osm_buildings() {
        assert!(buildings_fall_back_to_osm(&lon_lat_box(
            13.0500, 47.7990, 13.0600, 47.8040
        )));
        assert!(!buildings_fall_back_to_osm(&lon_lat_box(
            13.370, 52.510, 13.380, 52.516
        )));
    }

    /// A service of buildings that does not answer is a warning in Austria, and the buildings of
    /// the OSM extract stand in (ADR 0228); the same failure in Germany is an error.
    #[test]
    fn a_service_of_buildings_that_does_not_answer_falls_back_to_osm_in_austria_only() {
        let run = |region: BoundingBox, crs: Crs, mode: FetchMode| {
            let area = FetchArea::new(region, crs);
            // Nothing is served: every request fails.
            let fetcher = MapFetcher::default();
            let cache_dir = tempfile::tempdir().unwrap();
            let cache = CacheDir::new(cache_dir.path().to_path_buf());
            let dir = tempfile::tempdir().unwrap();
            let mut lines = Vec::new();
            let mut progress = |note: Note| lines.push(note.to_string());
            let result = fetch_buildings_or_fall_back(
                dir.path(),
                &fetcher,
                &cache,
                &area,
                mode,
                None,
                &mut progress,
            );
            let stored = std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).ok();
            (result, stored, lines)
        };
        let salzburg = lon_lat_box(13.0500, 47.7990, 13.0600, 47.8040);
        let (result, stored, lines) = run(salzburg, Crs::Utm33, FetchMode::Online);
        let (record, osm) = result.unwrap();
        assert!(record.is_none());
        assert!(osm, "the OSM buildings stand in");
        assert_eq!(
            stored.as_deref(),
            Some(r#"{"features":[],"type":"FeatureCollection"}"#)
        );
        assert!(
            lines
                .iter()
                .any(|l| l.contains("buildings could not be read")
                    && l.contains("come from OpenStreetMap")),
            "{lines:?}"
        );
        // Offline with nothing stored: the same.
        let (result, _, lines) = run(salzburg, Crs::Utm33, FetchMode::Offline);
        assert!(result.unwrap().1);
        assert!(
            lines.iter().any(|l| l.contains("come from OpenStreetMap")),
            "{lines:?}"
        );
        // A German state keeps the error.
        let berlin = lon_lat_box(13.370, 52.510, 13.380, 52.516);
        let (result, _, lines) = run(berlin, Crs::Utm33, FetchMode::Online);
        assert!(result.is_err());
        assert!(
            lines.iter().all(|l| !l.contains("come from OpenStreetMap")),
            "{lines:?}"
        );
    }

    /// Official buildings stored for the same area are better than those of OSM.
    #[test]
    fn stored_official_buildings_outlast_a_service_that_does_not_answer() {
        let area = FetchArea::new(lon_lat_box(13.0500, 47.7990, 13.0600, 47.8040), Crs::Utm33);
        let run = |regions: Vec<AdapterId>, grown: f64| {
            let record = AlkisRecord {
                datasets: Vec::new(),
                bbox: [
                    area.bbox.min_e + grown,
                    area.bbox.min_n,
                    area.bbox.max_e,
                    area.bbox.max_n,
                ],
                fetched: "2026-12-01".parse().unwrap(),
                latest_update: None,
                count: 1,
                regions,
            };
            let cache_dir = tempfile::tempdir().unwrap();
            let cache = CacheDir::new(cache_dir.path().to_path_buf());
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(BUILDINGS_RELPATH);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "official").unwrap();
            let mut ids = Vec::new();
            let (new, osm) = fetch_buildings_or_fall_back(
                dir.path(),
                &MapFetcher::default(),
                &cache,
                &area,
                FetchMode::Online,
                Some(&record),
                &mut |note| ids.push(note.id().to_string()),
            )
            .unwrap();
            assert!(new.is_none());
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "official");
            (osm, ids)
        };
        let austria = || vec![AdapterId::built_in("austria")];
        let (osm, ids) = run(austria(), 0.0);
        assert!(!osm, "the stored buildings stay");
        assert_eq!(ids.last().unwrap(), "warning-buildings-service-down-kept");
        // Stored for a smaller area, or taken from OSM before: OSM stands in.
        for (regions, grown) in [(austria(), 5.0), (Vec::new(), 0.0)] {
            let (osm, ids) = run(regions, grown);
            assert!(osm);
            assert_eq!(ids.last().unwrap(), "warning-buildings-service-down-osm");
        }
    }

    /// The area of the two tests below, at Salzburg.
    fn salzburg() -> FetchArea {
        FetchArea::new(lon_lat_box(13.0500, 47.7990, 13.0600, 47.8040), Crs::Utm33)
    }

    /// Fetches one house of the BEV, whose id carries no prefix of its region, into `dir`.
    fn fetch_a_house_of_the_bev(
        dir: &Path,
        cache: &CacheDir,
        area: &FetchArea,
    ) -> (Option<AlkisRecord>, bool) {
        let (e, n) = (
            (area.bbox.min_e + area.bbox.max_e) / 2.0,
            (area.bbox.min_n + area.bbox.max_n) / 2.0,
        );
        let house = serde_json::json!({
            "type": "Feature",
            "id": "BWK_8100_BAUWERK_F.1",
            "geometry": {"type": "Polygon", "coordinates": [[
                [e, n], [e + 10.0, n], [e + 10.0, n + 10.0], [e, n + 10.0], [e, n]
            ]]},
            "properties": {"OBJECTID": 1, "DEL_FLAG": "Nein"}
        });
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://data.bev.gv.at/",
            serde_json::json!({"type": "FeatureCollection", "features": [house]})
                .to_string()
                .into_bytes(),
        );
        fetch_buildings_or_fall_back(
            dir,
            &fetcher,
            cache,
            area,
            FetchMode::Online,
            None,
            &mut |_: Note| {},
        )
        .unwrap()
    }

    /// The record names the region whose service gave the buildings, also where their ids carry
    /// no prefix of the region (Austria). By it the stored official buildings are told from those
    /// of OSM when the service does not answer on a later run.
    #[test]
    fn buildings_of_a_register_without_an_id_prefix_name_their_region_and_outlast_an_outage() {
        let area = salzburg();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(cache_dir.path().to_path_buf());
        let dir = tempfile::tempdir().unwrap();
        let (record, osm) = fetch_a_house_of_the_bev(dir.path(), &cache, &area);
        let record = record.unwrap();
        assert!(!osm);
        assert_eq!(record.count, 1);
        assert_eq!(record.regions, [AdapterId::built_in("austria")]);
        // The service is down on the next run: the buildings of the register stay.
        let stored = std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).unwrap();
        let mut ids = Vec::new();
        let (new, osm) = fetch_buildings_or_fall_back(
            dir.path(),
            &MapFetcher::default(),
            &cache,
            &area,
            FetchMode::Online,
            Some(&record),
            &mut |note| ids.push(note.id().to_string()),
        )
        .unwrap();
        assert!(new.is_none());
        assert!(!osm, "the stored buildings stay");
        assert_eq!(ids.last().unwrap(), "warning-buildings-service-down-kept");
        assert_eq!(
            std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).unwrap(),
            stored
        );
    }

    /// With only open sources the buildings of a register leave the project. They are told by
    /// the regions of their record, so this holds for a register without an id prefix too.
    #[test]
    fn open_sources_only_drops_the_buildings_of_a_register_without_an_id_prefix() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(cache_dir.path().to_path_buf());
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let (record, _) = fetch_a_house_of_the_bev(dir.path(), &cache, &salzburg());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buildings = record;
        assert!(project.buildings.is_some());
        drop_restricted_buildings(dir.path(), &mut project, &mut |_| {}).unwrap();
        assert!(project.buildings.is_none());
        let stored = std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).unwrap();
        assert!(!stored.contains("BWK_8100_BAUWERK_F.1"), "{stored}");
    }

    /// A service that answers is no reason to ask OSM for the buildings.
    #[test]
    fn a_service_of_buildings_that_answers_does_not_make_osm_stand_in() {
        let area = FetchArea::new(lon_lat_box(13.0500, 47.7990, 13.0600, 47.8040), Crs::Utm33);
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://data.bev.gv.at/",
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(cache_dir.path().to_path_buf());
        let dir = tempfile::tempdir().unwrap();
        let mut progress = |_: Note| {};
        let (record, osm) = fetch_buildings_or_fall_back(
            dir.path(),
            &fetcher,
            &cache,
            &area,
            FetchMode::Online,
            None,
            &mut progress,
        )
        .unwrap();
        assert!(record.is_some());
        assert!(!osm);
    }

    /// [`check_area`] for a box in zone 33 that is the ground of its map.
    fn check_box(bbox: &BoundingBox) -> Result<(), ProjectError> {
        check_area(bbox, &rectangle(bbox))
    }

    fn lon_lat_box(west: f64, south: f64, east: f64, north: f64) -> BoundingBox {
        let text = format!(
            r#"{{"type":"Feature","properties":{{}},"geometry":{{"type":"Polygon","coordinates":[[[{west},{south}],[{east},{south}],[{east},{north}],[{west},{north}],[{west},{south}]]]}}}}"#
        );
        MapArea::from_geojson(&text).unwrap().projected_bbox()
    }

    /// A square map area of `side` metres around a place, with its sides along the grid of the
    /// zone its map is drawn in.
    pub(super) fn square_in_its_zone(lat: f64, lon: f64, side: f64) -> MapArea {
        use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint};
        let at = Crs::Utm33.forward(LatLon { lat, lon });
        let crs = map_crs(&BoundingBox {
            min_e: at.easting - 100.0,
            min_n: at.northing - 100.0,
            max_e: at.easting + 100.0,
            max_n: at.northing + 100.0,
        });
        let centre = crs.forward(LatLon { lat, lon });
        let half = side / 2.0;
        let corner = |de: f64, dn: f64| {
            let p = crs
                .inverse(ProjectedPoint {
                    easting: centre.easting + de * half,
                    northing: centre.northing + dn * half,
                })
                .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let ring = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
            corner(-1.0, -1.0),
        ]
        .join(",");
        MapArea::from_geojson(&format!(r#"{{"type":"Polygon","coordinates":[[{ring}]]}}"#)).unwrap()
    }

    /// The limit of 4000 m per side holds in the zone the map is drawn in, everywhere. Before,
    /// the area was also measured in zone 33, where a square far from 15° east is turned and
    /// stretched: 3900 m in Madrid measured about 4770 m there and was refused.
    #[test]
    fn an_area_below_the_limit_is_accepted_far_from_zone_33() {
        let mut refused = Vec::new();
        for (name, lat, lon) in [
            ("Stockholm", 59.33, 18.07),
            ("Madrid", 40.42, -3.70),
            ("Porto", 41.15, -8.61),
            ("Edinburgh", 55.95, -3.19),
            ("Las Palmas", 28.10, -15.43),
        ] {
            // 3800 m and the buffer of a sprint map on both sides: 3900 m.
            let area = square_in_its_zone(lat, lon, 3800.0);
            let buffer = MapKind::Sprint.default_buffer_m();
            let region_bbox = area.projected_bbox().buffered(buffer);
            let map_bbox = area
                .projected_bbox_in(map_crs(&region_bbox))
                .buffered(buffer);
            assert!(
                (map_bbox.width() - 3900.0).abs() < 1.0 && (map_bbox.height() - 3900.0).abs() < 1.0,
                "{name}: {map_bbox:?}"
            );
            let checked = check_box(&region_bbox).and_then(|()| check_size(&map_bbox));
            if let Err(e) = checked {
                refused.push(format!(
                    "{name} ({:.0} m in zone 33): {e}",
                    region_bbox.width()
                ));
            }
        }
        assert!(refused.is_empty(), "{}", refused.join("\n"));
    }

    /// A project in Madrid is made at 3900 m and refused at 4200 m, and the refusal names the
    /// sides of the map, 4200 m, not those of the box in zone 33 (5100 m).
    #[test]
    fn a_project_far_from_zone_33_is_measured_on_its_own_grid() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let fits = square_in_its_zone(40.42, -3.70, 3800.0);
        init_project(
            &dir.path().join("fits"),
            &fits,
            MapKind::Sprint,
            None,
            false,
            date,
            None,
        )
        .unwrap_or_else(|e| panic!("{e}"));

        let large = square_in_its_zone(40.42, -3.70, 4100.0);
        let project = dir.path().join("large");
        let err =
            init_project(&project, &large, MapKind::Sprint, None, false, date, None).unwrap_err();
        let ProjectError::AreaTooLarge { width_m, height_m } = err else {
            panic!("{err:?}");
        };
        assert!((width_m - 4200.0).abs() < 1.0, "{width_m}");
        assert!((height_m - 4200.0).abs() < 1.0, "{height_m}");
        assert!(!project.exists());
    }

    /// A map of 3900 m east of Elvas in Portugal ends 327 m short of Spain. In zone 33 the box
    /// around it reaches over the border, and the map was refused for ground it does not cover.
    /// Its own ground decides. A map moved 600 m further east does lie on Spain and is refused.
    #[test]
    fn a_map_beside_a_border_far_from_zone_33_is_judged_by_its_own_ground() {
        use geo::{Distance as _, Euclidean};
        let spain = registry()
            .adapters()
            .find(|a| a.info().id.as_str() == "spain")
            .unwrap();
        let buffer = MapKind::Sprint.default_buffer_m();
        let area = square_in_its_zone(38.868, -7.100, 3800.0);
        let region_bbox = area.projected_bbox().buffered(buffer);
        let crs = map_crs(&region_bbox);
        let ground = map_ground(&area.projected_bbox_in(crs).buffered(buffer), crs).unwrap();
        let gap = Euclidean.distance(&ground, spain.boundary());
        assert!((250.0..400.0).contains(&gap), "{gap}");
        assert!(overlaps_in(spain, &region_bbox));
        check_map_area(&area, buffer).unwrap_or_else(|e| panic!("{e}"));

        let across = square_in_its_zone(38.868, -7.093, 3800.0);
        let err = check_map_area(&across, buffer).unwrap_err();
        assert!(matches!(err, ProjectError::AreaCrossesCountry), "{err:?}");
    }

    /// In zone 33 the ground of a map is its box, so nothing changes there; in another zone it
    /// is that box turned, with the same corners as the map area.
    #[test]
    fn the_ground_of_a_map_is_its_box_turned_into_zone_33() {
        use freemapper_georef::crs::Crs;
        use geo::Area as _;
        let bbox = BoundingBox {
            min_e: 400_000.0,
            min_n: 5_800_000.0,
            max_e: 403_900.0,
            max_n: 5_803_900.0,
        };
        let same = map_ground(&bbox, Crs::Utm33).unwrap();
        assert!((same.unsigned_area() - 3900.0 * 3900.0).abs() < 1e-3);
        assert_eq!(same.exterior().0.len(), 4 * GROUND_STEPS as usize + 1);

        let area = square_in_its_zone(41.15, -8.61, 3900.0);
        let crs = map_crs(&area.projected_bbox());
        assert_eq!(crs, Crs::Utm29);
        let ground = map_ground(&area.projected_bbox_in(crs), crs).unwrap();
        // The box around it in zone 33 is the one the regions are judged by; the ground fills
        // about three fifths of it.
        let around = area.projected_bbox();
        let share = ground.unsigned_area() / (around.width() * around.height());
        assert!((0.55..0.65).contains(&share), "{share}");
    }

    /// The outline of France is simplified: towns a few kilometres from its border stay areas
    /// of one country on both sides.
    #[test]
    fn towns_beside_the_french_border_lie_in_one_country() {
        use freemapper_georef::crs::{Crs, LatLon};
        for (name, lat, lon, adapter) in [
            ("Geneva", 46.204, 6.143, "switzerland"),
            ("Basel", 47.558, 7.588, "switzerland"),
            ("Kehl", 48.573, 7.815, "badenwuerttemberg"),
            ("Saarbrücken", 49.234, 6.996, "saarland"),
            ("Strasbourg", 48.582, 7.750, "france"),
            ("Menton", 43.776, 7.500, "france"),
            ("Lille", 50.637, 3.063, "france"),
            ("Ferney-Voltaire", 46.256, 6.108, "france"),
            ("Divonne-les-Bains", 46.357, 6.141, "france"),
            ("Saint-Julien-en-Genevois", 46.144, 6.082, "france"),
            ("Hégenheim", 47.562, 7.524, "france"),
        ] {
            let at = Crs::Utm33.forward(LatLon { lat, lon });
            let bbox = BoundingBox {
                min_e: at.easting - 300.0,
                min_n: at.northing - 300.0,
                max_e: at.easting + 300.0,
                max_n: at.northing + 300.0,
            };
            check_box(&bbox).unwrap_or_else(|e| panic!("{name}: {e}"));
            let region = raster_region_in(registry(), &bbox).unwrap();
            assert_eq!(region.info().id.as_str(), adapter, "{name}");
            let others: Vec<&str> = registry()
                .adapters()
                .filter(|a| a.info().country != region.info().country && overlaps_in(*a, &bbox))
                .map(|a| a.info().id.as_str())
                .collect();
            assert!(others.is_empty(), "{name}: {others:?}");
        }
    }

    /// An area wholly in Poland is accepted: Poland's own adapter overlaps it, and neighbours do
    /// not count against it (ADR 0164).
    #[test]
    fn check_area_accepts_an_area_wholly_in_poland() {
        assert!(check_box(&lon_lat_box(19.450, 51.760, 19.460, 51.766)).is_ok());
        assert!(check_box(&lon_lat_box(14.566, 52.346, 14.580, 52.352)).is_ok());
    }

    /// The sea belongs to the Swedish boundary (ADR 0034): the coast of Natural Earth 1:10 m is
    /// too coarse to tell a quay or an island from the water. The land borders stay where they are.
    #[test]
    fn check_area_accepts_the_swedish_coast() {
        for (name, lon, lat) in [
            ("Djurgården, on the water", 18.115, 59.326),
            ("Vaxholm", 18.350, 59.402),
            ("Sandhamn", 18.910, 59.288),
            ("Styrsö", 11.790, 57.615),
            ("Marstrand", 11.580, 57.886),
            ("Karlskrona", 15.586, 56.161),
            ("Luleå", 22.156, 65.584),
        ] {
            let bbox = lon_lat_box(lon, lat, lon + 0.006, lat + 0.003);
            check_box(&bbox).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
        // Tornio in Finland, a few kilometres behind the land border. Halden in Norway lies in a
        // supported country since ADR 0273.
        let (lon, lat) = (24.150, 65.848);
        let bbox = lon_lat_box(lon, lat, lon + 0.006, lat + 0.003);
        assert!(check_box(&bbox).is_err(), "{lon} {lat}");
        let halden = lon_lat_box(11.385, 59.122, 11.391, 59.125);
        check_box(&halden).unwrap_or_else(|e| panic!("Halden: {e}"));
    }

    /// The sea around Great Britain belongs to the nearest of its three countries: quays and
    /// islands stay inside the coarse coast of Natural Earth.
    #[test]
    fn check_area_accepts_the_british_coast() {
        for (name, lon, lat) in [
            ("Brighton", -0.140, 50.820),
            ("Penzance", -5.537, 50.117),
            ("St Mary's, Scilly", -6.313, 49.915),
            ("Tenby", -4.700, 51.672),
            ("Stornoway", -6.388, 58.208),
            // Northern Ireland and France keep their own ground across the water.
            ("Bangor", -5.670, 54.664),
            ("Rathlin", -6.195, 55.292),
            ("Calais", 1.850, 50.962),
        ] {
            let bbox = lon_lat_box(lon, lat, lon + 0.004, lat + 0.002);
            check_box(&bbox).unwrap_or_else(|e| panic!("{name}: {e}"));
        }
    }

    /// Over the Olza at Cieszyn the box reaches into Czechia, which no adapter covers: refused,
    /// and so is the strip of Frankfurt (Oder) beside Słubice, which another country's adapter
    /// covers.
    #[test]
    fn check_area_refuses_an_area_over_a_border_of_poland() {
        for (west, south, east, north) in [
            (18.620, 49.746, 18.650, 49.752),
            (14.550, 52.346, 14.580, 52.352),
        ] {
            let result = check_box(&lon_lat_box(west, south, east, north));
            assert!(
                matches!(result, Err(ProjectError::AreaCrossesCountry)),
                "{result:?}"
            );
        }
    }

    /// [`beside_another_country`] for a box in zone 33 that is the ground of its map.
    fn box_beside_another_country(bbox: &BoundingBox) -> bool {
        beside_another_country(bbox, &rectangle(bbox))
    }

    /// A map centred in Germany with a strip of Poland is beside a region of another country; one
    /// in Poland, or far from it, is not.
    #[test]
    fn beside_another_country_tells_the_strip_of_a_neighbour() {
        assert!(box_beside_another_country(&lon_lat_box(
            14.520, 52.340, 14.570, 52.346
        )));
        assert!(!box_beside_another_country(&lon_lat_box(
            19.450, 51.760, 19.460, 51.766
        )));
        assert!(!box_beside_another_country(&lon_lat_box(
            13.370, 52.510, 13.380, 52.516
        )));
    }

    /// A map of 3900 m at Gangelt in North Rhine-Westphalia ends 179 m short of the Netherlands.
    /// It is drawn in zone 32, and the box around it in zone 33 reaches over the border; the
    /// map does not, so it is not beside another country. Moved 400 m west it is.
    #[test]
    fn a_german_map_in_zone_32_is_beside_a_neighbour_only_with_its_own_ground() {
        use geo::{Distance as _, Euclidean};
        let netherlands = registry()
            .adapters()
            .find(|a| a.info().id.as_str() == "netherlands")
            .unwrap();
        let buffer = MapKind::Sprint.default_buffer_m();
        let placed = |lon: f64| {
            let area = square_in_its_zone(51.050, lon, 3800.0);
            let region_bbox = area.projected_bbox().buffered(buffer);
            let crs = map_crs(&region_bbox);
            let ground = map_ground(&area.projected_bbox_in(crs).buffered(buffer), crs).unwrap();
            (region_bbox, ground)
        };
        let (region_bbox, ground) = placed(6.010);
        let gap = Euclidean.distance(&ground, netherlands.boundary());
        assert!((120.0..250.0).contains(&gap), "{gap}");
        assert!(overlaps_in(netherlands, &region_bbox));
        assert!(!beside_another_country(&region_bbox, &ground));
        let (region_bbox, ground) = placed(6.004);
        assert!(beside_another_country(&region_bbox, &ground));
    }

    /// The Sanssouci area (Potsdam) as a fetch area, where the tree fixture stands.
    fn sanssouci_area() -> FetchArea {
        FetchArea::new(
            BoundingBox {
                min_e: 366_200.0,
                min_n: 5_807_100.0,
                max_e: 367_100.0,
                max_n: 5_807_700.0,
            },
            Crs::Utm33,
        )
    }

    fn serve_potsdam_trees(fetcher: &MapFetcher) {
        use crate::sources::trees::{POTSDAM, test_support};
        fetcher.insert_prefix(
            &POTSDAM.endpoints[0],
            test_support::POTSDAM.as_bytes().to_vec(),
        );
        for endpoint in &POTSDAM.endpoints[1..] {
            fetcher.insert_prefix(
                endpoint,
                br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
            );
        }
    }

    #[test]
    fn tree_layers_are_fetched_stored_and_kept() {
        let fetcher = MapFetcher::default();
        serve_potsdam_trees(&fetcher);
        let dir = tempfile::tempdir().unwrap();
        let mut messages = Vec::new();
        let records = fetch_tree_layers_into(
            dir.path(),
            &fetcher,
            &sanssouci_area(),
            FetchMode::Online,
            false,
            &BTreeMap::new(),
            &mut |m| messages.push(m.to_string()),
        );
        assert_eq!(fetcher.calls.get(), 3, "{messages:?}");
        let record = &records["potsdam"];
        assert_eq!(record.count, 3);
        assert_eq!(record.latest_update, NaiveDate::from_ymd_opt(2009, 6, 10));
        assert_eq!(record.regions, [regions::BRANDENBURG]);
        assert_eq!(
            record.bbox,
            [366_200.0, 5_807_100.0, 367_100.0, 5_807_700.0]
        );
        let stored =
            std::fs::read_to_string(dir.path().join("data/trees/potsdam.geojson")).unwrap();
        assert_eq!(
            freemapper_sources::layer_file::parse_layer(&stored)
                .unwrap()
                .len(),
            3
        );

        // The endpoints fail next time: the stored file stays, with a warning.
        let failing = MapFetcher::default();
        let kept = fetch_tree_layers_into(
            dir.path(),
            &failing,
            &sanssouci_area(),
            FetchMode::Online,
            false,
            &records,
            &mut |m| messages.push(m.to_string()),
        );
        assert_eq!(kept, records);
        assert!(
            messages.iter().any(
                |m| m.starts_with("warning: potsdam tree cadastre unavailable (")
                    && m.ends_with("; keeping the stored one")
            ),
            "{messages:?}"
        );
        // Offline asks nothing and keeps it too; with the disk plan against it, so does online.
        let calls = fetcher.calls.get();
        for (mode, skip) in [(FetchMode::Offline, false), (FetchMode::Online, true)] {
            let same = fetch_tree_layers_into(
                dir.path(),
                &fetcher,
                &sanssouci_area(),
                mode,
                skip,
                &records,
                &mut |_| {},
            );
            assert_eq!(same, records);
        }
        assert_eq!(fetcher.calls.get(), calls);

        // The area leaves Potsdam: nothing is asked and the file goes.
        let strausberg = FetchArea::new(
            BoundingBox {
                min_e: 421_000.0,
                min_n: 5_821_000.0,
                max_e: 422_500.0,
                max_n: 5_822_000.0,
            },
            Crs::Utm33,
        );
        let none = fetch_tree_layers_into(
            dir.path(),
            &fetcher,
            &strausberg,
            FetchMode::Online,
            false,
            &records,
            &mut |_| {},
        );
        assert!(none.is_empty());
        assert_eq!(fetcher.calls.get(), calls);
        assert!(!dir.path().join("data/trees/potsdam.geojson").exists());
    }

    #[test]
    fn tree_layer_keys_never_name_paths() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let victim = dir.path().join("victim.geojson");
        std::fs::write(&victim, b"{}").unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let far = elsewhere.path().join("victim.geojson");
        std::fs::write(&far, b"{}").unwrap();
        let far_key = far.with_extension("").display().to_string();
        let unsafe_keys = ["../../victim", far_key.as_str(), "no-such-city"];
        let file = dir.path().join(PROJECT_FILE_NAME);
        let mut text = std::fs::read_to_string(&file).unwrap();
        for key in unsafe_keys {
            text.push_str(&format!(
                "\n[tree_layers.{key:?}]\nbbox = [0.0, 0.0, 1.0, 1.0]\nfetched = \"2026-11-08\"\ncount = 1\n"
            ));
        }
        std::fs::write(&file, text).unwrap();
        let mut warnings = Vec::new();
        let mut project =
            ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string())).unwrap();
        assert!(project.tree_layers.is_empty(), "{:?}", project.tree_layers);
        assert_eq!(
            warnings
                .iter()
                .filter(|w| w.starts_with("warning: freemapper.toml: ignored the tree layer entry"))
                .count(),
            3,
            "{warnings:?}"
        );
        // Forgetting the fetched data deletes only datasets of the table.
        project.tree_layers = unsafe_keys
            .iter()
            .map(|k| (k.to_string(), some_layer_record()))
            .collect();
        project.drop_fetched(dir.path());
        assert!(project.tree_layers.is_empty());
        assert!(victim.exists(), "the file in the project folder is kept");
        assert!(far.exists(), "the file outside the project is kept");
    }

    #[test]
    fn hidden_candidates_stay_out_of_the_candidates_pdf() {
        use crate::build::points::test_support::fixture;
        let f = fixture(MapKind::Sprint);
        let outline = f.rect("520", (0.0, 0.0), (1.0, 1.0));
        let mut hidden = f.tree("418", "osm", "node/1", (0.0, 0.0), None);
        hidden.tags.push((HIDDEN_KEY.into(), "520".into()));
        let shown = f.tree("418", "osm", "node/2", (10.0, 0.0), None);
        let document = |objects: Vec<MapObject>| MapDocument {
            notes: String::new(),
            georef: f.georef.clone(),
            symbol_set: f.set.clone(),
            parts: vec![MapPart {
                name: "candidates".into(),
                objects,
            }],
            templates: Vec::new(),
        };
        let documents = StarterDocuments {
            map: document(Vec::new()),
            candidates: document(vec![outline, hidden.clone(), shown.clone()]),
            attribution_text: String::new(),
            content: PaperRect {
                min_x: 0,
                min_y: 0,
                max_x: 1,
                max_y: 1,
            },
            info: PeripheralInfo {
                language: MapLanguage::De,
                title: String::new(),
                scale_denominator: 1000,
                contour_interval_m: Some(5.0),
                attribution: Vec::new(),
            },
            content_settings: ContentSettings::default(),
            data_notes: Vec::new(),
            light: Default::default(),
            training: Default::default(),
            paper_frames: None,
            paper_frames_left_out: 0,
            photo: Vec::new(),
            gate_fences: Vec::new(),
        };
        let (map, _) = pdf_objects(&documents, true);
        assert_eq!(map, [&shown]);
        // The candidates map keeps it.
        assert!(documents.candidates.parts[0].objects.contains(&hidden));
    }

    #[test]
    fn a_hidden_carriageway_reaches_only_the_training_map() {
        use crate::build::paved::HIDDEN_CARRIAGEWAY;
        use crate::build::points::test_support::fixture;
        let f = fixture(MapKind::Sprint);
        let outline = f.rect("520", (0.0, 0.0), (1.0, 1.0));
        let outline_copy = outline.clone();
        let mut street = f.rect("501.5", (0.0, 0.0), (40.0, 12.0));
        street
            .tags
            .push(("freemapper:nutzart".into(), "Straßenverkehr".into()));
        let mut carriageway = f.rect("501.11", (0.0, 3.0), (40.0, 6.0));
        carriageway
            .tags
            .push((HIDDEN_KEY.into(), HIDDEN_CARRIAGEWAY.into()));
        let mut under_olive = f.tree("418", "osm", "node/1", (0.0, 0.0), None);
        under_olive.tags.push((HIDDEN_KEY.into(), "520".into()));
        let document = |name: &str, objects: Vec<MapObject>| MapDocument {
            notes: String::new(),
            georef: f.georef.clone(),
            symbol_set: f.set.clone(),
            parts: vec![MapPart {
                name: name.into(),
                objects,
            }],
            templates: Vec::new(),
        };
        let documents = StarterDocuments {
            map: document("default part", vec![street.clone()]),
            candidates: document(
                "candidates",
                vec![outline, carriageway.clone(), under_olive.clone()],
            ),
            attribution_text: String::new(),
            content: PaperRect {
                min_x: 0,
                min_y: 0,
                max_x: 1,
                max_y: 1,
            },
            info: PeripheralInfo {
                language: MapLanguage::De,
                title: String::new(),
                scale_denominator: 4000,
                contour_interval_m: Some(5.0),
                attribution: Vec::new(),
            },
            content_settings: ContentSettings::default(),
            data_notes: Vec::new(),
            light: Default::default(),
            training: crate::build::training::TrainingInput::of(
                &[street.clone()],
                &[outline_copy, carriageway.clone(), under_olive.clone()],
            ),
            paper_frames: None,
            paper_frames_left_out: 0,
            photo: Vec::new(),
            gate_fences: Vec::new(),
        };
        // Neither the map nor the check print draws it.
        let (check_print, _) = pdf_objects(&documents, true);
        assert_eq!(check_print, [&street]);
        let (map, _) = pdf_objects(&documents, false);
        assert_eq!(map, [&street]);
        // The training level gets it, and only it of the hidden candidates.
        let input: Vec<MapObject> = documents.training.objects().cloned().collect();
        assert_eq!(input, [street.clone(), carriageway.clone()]);
        let (trained, report) =
            crate::build::training::train(input, None, MapKind::Sprint, &f.georef, &f.set);
        assert_eq!(report.carriageways, 1);
        let heavy = f.set.id_for_code("501.11").unwrap();
        let drawn: Vec<&MapObject> = trained.iter().filter(|o| o.symbol_id == heavy).collect();
        assert_eq!(drawn.len(), 1);
        assert!(drawn[0].tags.iter().all(|(k, _)| k != HIDDEN_KEY));
    }

    #[test]
    fn generalized_area_provenance_and_attribution() {
        use crate::build::points::test_support::{fixture, ids};
        const POTSDAM: &str = "Landeshauptstadt Potsdam / Bäume der Stadtkarte, dl-de/zero-2-0";
        let f = fixture(MapKind::Sprint);
        let mut trees = f.grid("trees/potsdam", (3, 3), 3.5, 6.0);
        for (i, tree) in trees.iter_mut().enumerate() {
            let date = format!("2024-05-{:02}", 9 - i);
            tree.tags
                .iter_mut()
                .find(|(k, _)| k == "freemapper:currency")
                .unwrap()
                .1 = date;
        }
        let found = f.run_open(trees, vec![], &[], &[], &[]);
        assert!(ids(&found.candidates).is_empty());
        assert_eq!(found.areas.len(), 1);
        let tags: Vec<(&str, &str)> = found.areas[0]
            .tags
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let merged: Vec<String> = (0..9).map(|i| format!("trees/potsdam/t{i:02}")).collect();
        assert_eq!(tags.len(), 4, "{tags:?}");
        assert_eq!(tags[0], ("freemapper:source", "generalization"));
        assert_eq!(
            tags[1],
            ("freemapper:source_id", merged.join("; ").as_str())
        );
        assert_eq!(tags[2], ("freemapper:currency", "2024-05-01"));
        assert_eq!(tags[3].0, "freemapper:generalized");
        assert!(tags[3].1.starts_with("9 trees, cover "), "{tags:?}");
        // The Potsdam trees are drawn only inside the area: the Potsdam line is still given.
        let drawn = drawn_registers(&found.areas);
        assert_eq!(drawn, ["potsdam"]);
        assert!(tree_attribution(&drawn).contains(&POTSDAM.to_string()));
        // A source is named by the source of an entry, not by any prefix of it.
        let mut other = found.areas[0].clone();
        other.tags[1].1 = "trees/potsdamer/1; osm/node/1".into();
        assert!(drawn_registers(&[other]).is_empty());
    }

    #[test]
    fn potsdam_attribution_only_when_drawn() {
        const POTSDAM: &str = "Landeshauptstadt Potsdam / Bäume der Stadtkarte, dl-de/zero-2-0";
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        // Nothing drawn: no line, even for a project whose tree file has trees.
        let mut stored = project.clone();
        stored
            .tree_layers
            .insert("potsdam".into(), some_layer_record());
        assert!(!attribution_lines(&stored, &[]).contains(&POTSDAM.to_string()));
        assert!(!attribution_lines(&project, &[]).contains(&POTSDAM.to_string()));
        // A Berlin register that drew objects is not the tree cadastre.
        assert!(!attribution_lines(&project, &["zierbrunnen"]).contains(&POTSDAM.to_string()));
        // Drawn: the object's source names the dataset.
        let object = |source: &str| MapObject {
            symbol_id: 0,
            kind: MapObjectKind::Point { rotation_rad: 0.0 },
            coords: vec![MapCoord::new(0, 0)],
            tags: vec![("freemapper:source".into(), source.into())],
        };
        assert!(drawn_registers(&[object("trees/other"), object("osm")]).is_empty());
        let drawn = drawn_registers(&[object("osm"), object("trees/potsdam")]);
        assert_eq!(drawn, ["potsdam"]);
        let lines = attribution_lines(&project, &drawn);
        assert_eq!(
            lines.iter().filter(|l| *l == POTSDAM).count(),
            1,
            "{lines:?}"
        );
    }

    #[test]
    fn nas_layer_keys_never_name_paths() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        // `../../victim` leads to the project folder itself; an absolute key replaces the path.
        let victim = dir.path().join("victim.geojson");
        std::fs::write(&victim, b"{}").unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let far = elsewhere.path().join("victim.geojson");
        std::fs::write(&far, b"{}").unwrap();
        let far_key = far.with_extension("").display().to_string();
        let unsafe_keys = ["../../victim", far_key.as_str(), "no-such-layer"];
        let file = dir.path().join(PROJECT_FILE_NAME);
        let mut text = std::fs::read_to_string(&file).unwrap();
        for key in unsafe_keys {
            text.push_str(&format!(
                "\n[nas_layers.{key:?}]\nbbox = [0.0, 0.0, 1.0, 1.0]\nfetched = \"2026-11-08\"\ncount = 1\n"
            ));
        }
        std::fs::write(&file, text).unwrap();

        // Loading drops them with a warning each.
        let mut warnings = Vec::new();
        let project =
            ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string())).unwrap();
        assert!(
            project
                .nas_layers
                .keys()
                .all(|k| alkis_nas::NAS_LAYERS.iter().any(|l| l.file == k)),
            "{:?}",
            project.nas_layers
        );
        let ignored: Vec<&String> = warnings
            .iter()
            .filter(|w| w.starts_with("warning: freemapper.toml: ignored the NAS layer entry"))
            .collect();
        assert_eq!(ignored.len(), 3, "{warnings:?}");

        // An online fetch, the cleanup of a state left, and forgetting the fetched data delete
        // only layers of the table.
        fetch(dir.path(), &fetcher, &cache);
        let previous: BTreeMap<String, AlkisRecord> = unsafe_keys
            .iter()
            .chain(&["sonstiges-bauwerk"])
            .map(|k| (k.to_string(), some_layer_record()))
            .collect();
        let strausberg = FetchArea::new(project.region_bbox().unwrap(), Crs::Utm33);
        let mitte = BoundingBox {
            min_e: 392_000.0,
            min_n: 5_820_000.0,
            max_e: 393_500.0,
            max_n: 5_821_000.0,
        };
        for area in [strausberg, FetchArea::new(mitte, Crs::Utm33)] {
            fetch_nas_layers_into(
                dir.path(),
                &fetcher,
                &area,
                MapKind::Sprint,
                FetchMode::Online,
                false,
                &previous,
                &mut |_| {},
            );
        }
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.nas_layers = previous;
        project.drop_fetched(dir.path());
        assert!(project.nas_layers.is_empty());
        assert!(victim.exists(), "the file in the project folder is kept");
        assert!(far.exists(), "the file outside the project is kept");
    }

    #[test]
    fn leaving_berlin_deletes_only_known_layers() {
        let dir = tempfile::tempdir().unwrap();
        let relief = layer_path(dir.path(), "relief");
        std::fs::create_dir_all(relief.parent().unwrap()).unwrap();
        std::fs::write(&relief, b"{}").unwrap();
        let victim = dir.path().join("evil.geojson");
        std::fs::write(&victim, b"{}").unwrap();
        let previous = BTreeMap::from([
            ("relief".to_string(), some_layer_record()),
            ("../../evil".to_string(), some_layer_record()),
        ]);
        // Strausberg, Brandenburg.
        let away = BoundingBox {
            min_e: 421_490.0,
            min_n: 5_821_580.0,
            max_e: 421_736.0,
            max_n: 5_821_896.0,
        };
        let kept = fetch_berlin_layers_into(
            dir.path(),
            &MapFetcher::default(),
            &away,
            MapKind::Sprint,
            FetchMode::Online,
            false,
            &previous,
            &mut |_| {},
        );
        assert!(kept.is_empty());
        assert!(!relief.exists());
        assert!(victim.exists());
    }

    #[test]
    fn forgetting_fetched_data_deletes_only_known_layers() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _cache) = berlin_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let relief = layer_path(dir.path(), "relief");
        std::fs::create_dir_all(relief.parent().unwrap()).unwrap();
        std::fs::write(&relief, b"{}").unwrap();
        let victim = dir.path().join("evil.geojson");
        std::fs::write(&victim, b"{}").unwrap();
        for key in ["relief", "../../evil"] {
            project
                .extra_sets
                .entry("berlin".to_string())
                .or_default()
                .insert(key.to_string(), some_layer_record());
        }
        project.drop_fetched(dir.path());
        assert!(project.extra_sets.records("berlin").is_empty());
        assert!(!relief.exists());
        assert!(victim.exists());
    }

    #[test]
    fn project_file_with_unsafe_layer_keys_loads_without_them() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _cache) = berlin_school(&fetcher);
        let file = dir.path().join(PROJECT_FILE_NAME);
        let mut text = std::fs::read_to_string(&file).unwrap();
        let keys = [
            "relief",
            "../../evil",
            "/etc/evil",
            "a/b",
            r"a\b",
            "C:evil",
            "..",
            "nul\u{0}x",
            "no-such-layer",
        ];
        for key in keys {
            text.push_str(&layer_record_toml(key));
        }
        std::fs::write(&file, text).unwrap();
        let mut warnings = Vec::new();
        let project =
            ProjectFile::load_reporting(dir.path(), &mut |m| warnings.push(m.to_string())).unwrap();
        assert_eq!(
            project
                .extra_sets
                .records("berlin")
                .keys()
                .collect::<Vec<_>>(),
            ["relief"]
        );
        assert_eq!(warnings.len(), keys.len() - 1, "{warnings:?}");
        assert!(
            warnings
                .iter()
                .all(|w| w.starts_with(IGNORED_LAYER_WARNING)),
            "{warnings:?}"
        );
        assert!(
            warnings.iter().any(|w| w.contains(r#""nul\0x""#)),
            "control characters are shown escaped: {warnings:?}"
        );
        // `load` drops them too, silently.
        assert_eq!(ProjectFile::load(dir.path()).unwrap(), project);
    }

    #[cfg(unix)]
    #[test]
    fn layers_folder_leading_out_of_the_project_is_left_alone() {
        let outside = tempfile::tempdir().unwrap();
        let relief = outside.path().join("relief.geojson");
        std::fs::write(&relief, b"{}").unwrap();
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let region_bbox = ProjectFile::load(dir.path())
            .unwrap()
            .region_bbox()
            .unwrap();
        std::fs::create_dir_all(dir.path().join("data")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join(BERLIN_LAYERS_DIR)).unwrap();

        // No layer is written through the link.
        serve_berlin_layers(&fetcher, &region_bbox);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        let written: Vec<_> = std::fs::read_dir(outside.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(written, ["relief.geojson"], "{messages:?}");
        assert!(project.extra_sets.records("berlin").is_empty());
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: Berlin bauwerke-flaechen unavailable")),
            "{messages:?}"
        );

        // No layer is deleted through it.
        let previous = BTreeMap::from([("relief".to_string(), some_layer_record())]);
        let away = BoundingBox {
            min_e: 421_490.0,
            min_n: 5_821_580.0,
            max_e: 421_736.0,
            max_n: 5_821_896.0,
        };
        fetch_berlin_layers_into(
            dir.path(),
            &fetcher,
            &away,
            MapKind::Sprint,
            FetchMode::Online,
            false,
            &previous,
            &mut |_| {},
        );
        assert!(relief.exists());
    }

    #[test]
    fn berlin_project_gets_buildings() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.iter().any(|m| m == "4 ALKIS buildings"),
            "{messages:?}"
        );
        assert!(
            messages.iter().any(|m| m == "6 ALKIS land use parts"),
            "{messages:?}"
        );
        assert_eq!(project.buildings.unwrap().count, 4);
        let text = std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).unwrap();
        let parsed = crate::sources::alkis::parse_buildings(&text).unwrap();
        assert!(parsed.buildings.iter().all(|b| b.oid.starts_with("DEBE")));
    }

    #[test]
    fn attribution_names_geoportal_berlin() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        let lgb = "© GeoBasis-DE/LGB 2026, dl-de/by-2-0; © Geoportal Berlin, dl-de/zero-2-0, Daten geändert";
        assert!(attribution.contains(lgb), "{attribution}");
        assert!(attribution.contains(BERLIN_ATTRIBUTION), "{attribution}");
        let documents = starter_documents(dir.path()).unwrap();
        let sheet_texts: Vec<&str> = documents
            .map
            .parts
            .iter()
            .filter(|p| p.name == SHEET_PART)
            .flat_map(|p| &p.objects)
            .filter_map(|o| match &o.kind {
                crate::omap::model::MapObjectKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(sheet_texts.contains(&BERLIN_ATTRIBUTION), "{sheet_texts:?}");
        assert!(sheet_texts.contains(&lgb), "{sheet_texts:?}");

        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(!attribution.contains("Geoportal Berlin"), "{attribution}");
    }

    #[test]
    fn missing_ndom_falls_back_to_bdom() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let tile = crate::tiles::TileId::parse("33392-5820").unwrap();
        crate::fetch::test_support::serve_synthetic_bdom(&fetcher, tile, "2026-09-10");
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages
                .iter()
                .any(|m| m == "nDSM of tile 33392-5820 from the surface model (bDOM)"),
            "{messages:?}"
        );
        assert!(
            project
                .tiles
                .iter()
                .any(|r| r.product == Product::ImageDsm && r.tile == "33392-5820")
        );
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let png = image::open(dir.path().join(NDSM_RELPATH))
            .unwrap()
            .to_rgba8();
        let centre = png.get_pixel(png.width() / 2, png.height() / 2).0;
        assert_eq!(centre, crate::derive::ndsm::colour(12.0));
    }

    #[test]
    fn unavailable_bdom_only_warns() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let (project, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: surface model (bDOM) unavailable")),
            "{messages:?}"
        );
        assert!(!project.tiles.iter().any(|r| r.product == Product::ImageDsm));
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(!dir.path().join(NDSM_RELPATH).exists());
    }

    #[test]
    fn alkis_records_name_their_regions() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert_eq!(project.buildings.unwrap().regions, [regions::BERLIN]);
        assert_eq!(project.land_use.unwrap().regions, [regions::BERLIN]);

        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.buildings.unwrap().regions, [regions::BRANDENBURG]);
    }

    #[test]
    fn berlin_alkis_line_needs_berlin_objects() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        assert!(
            !attribution_lines(&project, &[])
                .iter()
                .any(|l| l.contains("Berlin"))
        );
        project.buildings.as_mut().unwrap().regions = vec![regions::BRANDENBURG, regions::BERLIN];
        assert!(attribution_lines(&project, &[]).contains(&BERLIN_ATTRIBUTION.to_string()));
    }

    #[test]
    fn republished_bdom_warns() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let tile = crate::tiles::TileId::parse("33392-5820").unwrap();
        crate::fetch::test_support::serve_synthetic_bdom(&fetcher, tile, "2026-09-10");
        fetch(dir.path(), &fetcher, &cache);
        crate::fetch::test_support::serve_synthetic_bdom(&fetcher, tile, "2026-10-01");
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.contains(
                &"warning: ImageDsm tile 33392-5820 changed upstream (2026-09-10 → 2026-10-01)"
                    .to_string()
            ),
            "{messages:?}"
        );
    }

    #[test]
    fn empty_berlin_buildings_hint_to_refetch() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        fetcher.insert_prefix(
            freemapper_adapters_de::berlin::BUILDINGS_SERVICE,
            crate::sources::alkis::test_support::page(&[], None),
        );
        fetch(dir.path(), &fetcher, &cache);
        let mut messages = Vec::new();
        derive_project(dir.path(), &cache, &mut |m| messages.push(m.to_string())).unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: no ALKIS buildings stored for this area")),
            "{messages:?}"
        );
    }

    #[test]
    fn empty_alkis_warns() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            crate::sources::alkis::test_support::page(&[], None),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: no ALKIS buildings found")),
            "{messages:?}"
        );
    }

    #[test]
    fn fetch_stores_buildings() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let text = std::fs::read_to_string(dir.path().join(BUILDINGS_RELPATH)).unwrap();
        let parsed = crate::sources::alkis::parse_buildings(&text).unwrap();
        assert_eq!(parsed.buildings.len(), 1);
    }

    #[test]
    fn failed_alkis_fetch_keeps_stored_buildings() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let stored = std::fs::read(dir.path().join(BUILDINGS_RELPATH)).unwrap();
        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            b"<html>maintenance</html>".to_vec(),
        );
        let err = fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {})
            .unwrap_err();
        assert!(
            matches!(err, ProjectError::Fetch(FetchError::Alkis(_))),
            "{err:?}"
        );
        assert_eq!(
            std::fs::read(dir.path().join(BUILDINGS_RELPATH)).unwrap(),
            stored
        );
    }

    #[test]
    fn alkis_failure_after_republished_tile_keeps_project_derivable() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        serve_synthetic_tile(&fetcher, school_tile(), "2026-06-01");
        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            b"<html>maintenance</html>".to_vec(),
        );
        let err = fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {})
            .unwrap_err();
        assert!(
            matches!(err, ProjectError::Fetch(FetchError::Alkis(_))),
            "{err:?}"
        );
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
    }

    #[test]
    fn offline_fetch_uses_stored_buildings() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let before = fetcher.calls.get();
        fetch_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetcher.calls.get(), before, "offline makes no requests");

        std::fs::remove_file(dir.path().join(BUILDINGS_RELPATH)).unwrap();
        let err = fetch_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, ProjectError::BuildingsNotFetched), "{err:?}");
    }

    #[test]
    fn corrupt_stored_buildings_name_the_file() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        std::fs::write(dir.path().join(BUILDINGS_RELPATH), "{ broken").unwrap();
        let err = export_starter_project(dir.path(), false).unwrap_err();
        assert!(
            matches!(err, ProjectError::StoredBuildings { .. }),
            "{err:?}"
        );
        let message = err.to_string();
        assert!(
            message.contains("alkis-buildings.geojson") && message.contains("freemapper fetch"),
            "{message}"
        );
    }

    #[test]
    fn fetch_records_buildings() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let project = ProjectFile::load(dir.path()).unwrap();
        let record = project.buildings.clone().expect("buildings recorded");
        assert_eq!(record.count, 1);
        assert_eq!(record.latest_update, "2023-05-04".parse().ok());
        let bbox = project.bbox().unwrap();
        assert!(
            record.bbox[0] <= bbox.min_e && record.bbox[3] >= bbox.max_n,
            "{record:?}"
        );

        let newer = crate::sources::alkis::test_support::building_feature(
            "DEBBAL0100000001",
            "Gebäude",
            "Allgemein bildende Schule",
            crate::fetch::test_support::SCHOOL_BUILDING,
        )
        .replace("2023-05-04", "2024-01-01");
        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            crate::sources::alkis::test_support::page(&[newer], None),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.contains(
                &"warning: ALKIS buildings changed upstream (2023-05-04 → 2024-01-01)".to_string()
            ),
            "{messages:?}"
        );

        fetcher.insert_prefix(
            crate::sources::alkis::BUILDINGS_ENDPOINT,
            crate::sources::alkis::test_support::page(
                &[
                    crate::sources::alkis::test_support::building_feature(
                        "DEBBAL0100000001",
                        "Gebäude",
                        "Allgemein bildende Schule",
                        crate::fetch::test_support::SCHOOL_BUILDING,
                    )
                    .replace("2023-05-04", "2024-01-01"),
                    crate::sources::alkis::test_support::building_feature(
                        "DEBBAL0100000002",
                        "Gebäude",
                        "Schuppen",
                        [421_620.0, 5_821_740.0, 3.0],
                    )
                    .replace("2023-05-04", "2024-01-01"),
                ],
                None,
            ),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.contains(
                &"warning: ALKIS buildings changed upstream (1 → 2 buildings)".to_string()
            ),
            "{messages:?}"
        );

        let mut grown = ProjectFile::load(dir.path()).unwrap();
        grown.buffer_m += 100.0;
        grown.save(dir.path()).unwrap();
        let err = fetch_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, ProjectError::BuildingsNotFetched), "{err:?}");

        // A grown area changes the newest date only because more buildings come into range.
        let (_, after_growth) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            !after_growth.iter().any(|m| m.contains("changed upstream")),
            "{after_growth:?}"
        );
    }

    #[test]
    fn offline_without_buildings_record_warns() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buildings = None;
        project.save(dir.path()).unwrap();
        let mut messages = Vec::new();
        fetch_project(dir.path(), &fetcher, &cache, FetchMode::Offline, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: ALKIS buildings coverage unknown")),
            "{messages:?}"
        );
    }

    #[test]
    fn fetch_stores_osm_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let text = std::fs::read_to_string(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
        let features = crate::sources::osm::features_from_geojson(&text).unwrap();
        assert!(
            features.iter().any(|f| f.id == "way/1028507308"),
            "tartan pitch"
        );
        assert!(
            !features.iter().any(|f| f.id == "node/9669755236"),
            "the underground hydrant is not wanted"
        );
        let record = ProjectFile::load(dir.path())
            .unwrap()
            .osm
            .expect("OSM recorded");
        assert_eq!(record.extract.to_string(), "2026-11-06");
        assert_eq!(record.count, features.len());
    }

    #[test]
    fn export_adds_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        // The tartan pitch lies on the school grounds; the hydrant stands 63 m away in the street,
        // beyond the 20 m buffer.
        assert!(candidates.contains(r#"<t k="freemapper:source_id">way/1028507308</t>"#));
        assert!(!candidates.contains("node/9669755236"));
        assert!(candidates.contains(r#"<t k="freemapper:currency">2026-11-06</t>"#));
        let pitch_symbol = MapKind::Schoolyard
            .symbol_set(1000)
            .id_for_code("501.10")
            .unwrap();
        assert!(candidates.contains(&format!(r#"<object type="1" symbol="{pitch_symbol}""#)));
    }

    /// The fetched school project as a sprint map, with two stored OSM ways across the area:
    /// way/1 an unpaved track (a map object), way/2 a path without surface (a candidate).
    fn sprint_with_ways(fetcher: &MapFetcher) -> (tempfile::TempDir, tempfile::TempDir) {
        let (dir, cache_dir, _) = fetched_school(fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Sprint;
        project.scale_denominator = 4000;
        project.save(dir.path()).unwrap();
        let c = fixture_area().centroid();
        let points = vec![
            c,
            LatLon {
                lat: c.lat + 0.0003,
                lon: c.lon + 0.0003,
            },
        ];
        let way = |id: &str, tags: &[(&str, &str)]| crate::sources::osm::OsmFeature {
            id: id.to_string(),
            tags: tags
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            geometry: crate::sources::osm::OsmGeometry::Line(points.clone()),
        };
        let features = [
            way("way/1", &[("highway", "track"), ("surface", "gravel")]),
            way("way/2", &[("highway", "path")]),
        ];
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&features),
        )
        .unwrap();
        (dir, cache_dir)
    }

    /// A forest project at 1:10000 over the school fixture with these OSM ways (two points each
    /// from the centre of the map area) and no land use.
    fn forest_with_ways(
        fetcher: &MapFetcher,
        ways: &[(&str, &[(&str, &str)])],
    ) -> (tempfile::TempDir, tempfile::TempDir) {
        use crate::sources::alkis::test_support::page;
        let (dir, cache_dir, _) = fetched_school(fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Forest;
        project.scale_denominator = 10000;
        project.save(dir.path()).unwrap();
        let c = fixture_area().centroid();
        let points = vec![
            c,
            LatLon {
                lat: c.lat + 0.0003,
                lon: c.lon + 0.0003,
            },
        ];
        let features: Vec<_> = ways
            .iter()
            .map(|(id, tags)| crate::sources::osm::OsmFeature {
                id: id.to_string(),
                tags: tags
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                geometry: crate::sources::osm::OsmGeometry::Line(points.clone()),
            })
            .collect();
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&features),
        )
        .unwrap();
        std::fs::write(dir.path().join(LAND_USE_RELPATH), page(&[], None)).unwrap();
        (dir, cache_dir)
    }

    #[test]
    fn an_explicit_interval_wins_and_zero_is_refused() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Forest;
        project.scale_denominator = 10000;
        project.save(dir.path()).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let stored = || {
            let text = std::fs::read_to_string(dir.path().join(CONTOURS_RELPATH)).unwrap();
            crate::derive::contours::contours_from_geojson(&text).unwrap()
        };
        // The synthetic terrain rises 1 m in 10 m: hilly, 5 m, the forest interval (not stored).
        let (lines, interval) = stored();
        assert_eq!(interval, None);
        assert!(!lines.is_empty());
        assert!(lines.iter().all(|l| (l.height / 5.0).fract() == 0.0));
        assert_eq!(ProjectFile::load(dir.path()).unwrap().contours, None);
        project.contour_interval_m = Some(2.5);
        project.save(dir.path()).unwrap();
        assert!(
            std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME))
                .unwrap()
                .contains("contour_interval_m = 2.5")
        );
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let (lines, interval) = stored();
        assert_eq!(interval, Some(2.5), "the project's interval wins");
        assert!(lines.iter().any(|l| (l.height / 5.0).fract() != 0.0));
        // The suite reads the traced interval from the sidecar (`[contours] interval_m`).
        let sidecar = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(
            sidecar.contains("[contours]\ninterval_m = 2.5"),
            "{sidecar}"
        );
        assert_eq!(
            ProjectFile::load(dir.path()).unwrap().contours,
            Some(ContourRecord { interval_m: 2.5 })
        );
        let read = freemapper_contract::Sidecar::parse(&sidecar).unwrap();
        assert_eq!(read.contour_interval_m(), Some(2.5));
        for bad in ["0.0", "-2.5", "nan", "1e-9", "100.5"] {
            let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME))
                .unwrap()
                .replace(
                    "contour_interval_m = 2.5",
                    &format!("contour_interval_m = {bad}"),
                );
            std::fs::write(dir.path().join(PROJECT_FILE_NAME), text).unwrap();
            let err = ProjectFile::load(dir.path()).unwrap_err();
            assert!(
                matches!(err, ProjectError::InvalidContourInterval(_)),
                "{bad}: {err:?}"
            );
            let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME))
                .unwrap()
                .replace(
                    &format!("contour_interval_m = {bad}"),
                    "contour_interval_m = 2.5",
                );
            std::fs::write(dir.path().join(PROJECT_FILE_NAME), text).unwrap();
        }
    }

    #[test]
    fn the_steepness_threshold_is_read_checked_and_set() {
        assert_eq!(parse_steep_slope("auto").unwrap(), None);
        assert_eq!(parse_steep_slope(" 55,5 ").unwrap(), Some(55.5));
        assert_eq!(parse_steep_slope("60").unwrap(), Some(60.0));
        for bad in ["0", "14.9", "80.1", "-5", "steep", "nan", ""] {
            assert!(parse_steep_slope(bad).is_err(), "{bad}");
        }
        assert!(check_steep_slope(15.0).is_ok() && check_steep_slope(80.0).is_ok());
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = set_steep_slope(dir.path(), Some(55.0)).unwrap();
        assert_eq!(project.steep_slope_deg, Some(55.0));
        assert_eq!(
            ProjectFile::load(dir.path()).unwrap().steep_slope_deg,
            Some(55.0)
        );
        assert!(matches!(
            set_steep_slope(dir.path(), Some(5.0)),
            Err(ProjectError::InvalidSteepSlope(_))
        ));
        // A bad value in the file is refused on load.
        let file = dir.path().join(PROJECT_FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            text.replace("steep_slope_deg = 55.0", "steep_slope_deg = 5.0"),
        )
        .unwrap();
        assert!(matches!(
            ProjectFile::load(dir.path()).unwrap_err(),
            ProjectError::InvalidSteepSlope(_)
        ));
        std::fs::write(&file, text).unwrap();
        set_steep_slope(dir.path(), None).unwrap();
        assert_eq!(ProjectFile::load(dir.path()).unwrap().steep_slope_deg, None);
        assert!(
            !std::fs::read_to_string(&file)
                .unwrap()
                .contains("steep_slope_deg")
        );
    }

    #[test]
    fn green_thresholds_are_three_or_five_rising_percentages() {
        assert_eq!(parse_green_thresholds(" AUTO ").unwrap(), None);
        assert_eq!(
            parse_green_thresholds("10, 20.5,30").unwrap(),
            Some([10.0, 20.5, 30.0, 35.0, 56.0])
        );
        assert_eq!(
            parse_green_thresholds("1,2,100,40,60").unwrap(),
            Some([1.0, 2.0, 100.0, 40.0, 60.0])
        );
        for bad in [
            "",
            "20",
            "20,35",
            "20,35,50,35",
            "20,35,50,35,56,60",
            "x,35,50",
            "0.5,35,50",
            "20,35,101",
            "35,35,50",
            "20,50,50",
            "20,35,50,56,56",
        ] {
            assert!(parse_green_thresholds(bad).is_err(), "{bad}");
        }

        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let percent = Some([10.0, 20.0, 30.0, 35.0, 56.0]);
        set_green_thresholds(dir.path(), percent).unwrap();
        assert_eq!(
            ProjectFile::load(dir.path()).unwrap().green_thresholds_pct,
            percent
        );
        assert!(set_green_thresholds(dir.path(), Some([5.0; 5])).is_err());
        let path = dir.path().join("freemapper.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replace("20.0", "90.0")).unwrap();
        assert!(matches!(
            ProjectFile::load(dir.path()),
            Err(ProjectError::InvalidGreenThresholds(_))
        ));
        std::fs::write(&path, text).unwrap();
        set_green_thresholds(dir.path(), None).unwrap();
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("green_thresholds")
        );
    }

    #[test]
    fn the_face_threshold_is_read_checked_and_set() {
        assert_eq!(parse_face_slope("auto").unwrap(), None);
        assert_eq!(parse_face_slope(" AUTO ").unwrap(), None);
        assert_eq!(parse_face_slope(" 72,5 ").unwrap(), Some(72.5));
        assert_eq!(parse_face_slope("75").unwrap(), Some(75.0));
        for bad in ["0", "54.9", "85.1", "-5", "steep", "nan", ""] {
            assert!(parse_face_slope(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_face_slope("55").unwrap(), Some(55.0));
        assert_eq!(parse_face_slope("85").unwrap(), Some(85.0));
        assert!(check_face_slope(55.0).is_ok() && check_face_slope(85.0).is_ok());
        assert!(check_face_slope(54.99).is_err() && check_face_slope(85.01).is_err());
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = set_face_slope(dir.path(), Some(75.0)).unwrap();
        assert_eq!(project.face_slope_deg, Some(75.0));
        assert_eq!(
            ProjectFile::load(dir.path()).unwrap().face_slope_deg,
            Some(75.0)
        );
        assert!(matches!(
            set_face_slope(dir.path(), Some(5.0)),
            Err(ProjectError::InvalidFaceSlope(_))
        ));
        assert!(matches!(
            set_face_slope(dir.path(), Some(90.0)),
            Err(ProjectError::InvalidFaceSlope(_))
        ));
        // A bad value in the file is refused on load.
        let file = dir.path().join(PROJECT_FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            text.replace("face_slope_deg = 75.0", "face_slope_deg = 5.0"),
        )
        .unwrap();
        assert!(matches!(
            ProjectFile::load(dir.path()).unwrap_err(),
            ProjectError::InvalidFaceSlope(_)
        ));
        std::fs::write(&file, text).unwrap();
        set_face_slope(dir.path(), None).unwrap();
        assert_eq!(ProjectFile::load(dir.path()).unwrap().face_slope_deg, None);
        assert!(
            !std::fs::read_to_string(&file)
                .unwrap()
                .contains("face_slope_deg")
        );
    }

    #[test]
    fn the_face_threshold_counts_for_the_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        let other = ProjectFile {
            face_slope_deg: Some(75.0),
            green_thresholds_pct: None,
            open_sources_only: false,
            ..project.clone()
        };
        assert_ne!(
            project_fingerprint(&project).unwrap(),
            project_fingerprint(&other).unwrap()
        );
    }

    #[test]
    fn the_steepness_threshold_counts_for_the_fingerprint() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        let steeper = ProjectFile {
            steep_slope_deg: Some(55.0),
            ..project.clone()
        };
        assert_ne!(
            project_fingerprint(&project).unwrap(),
            project_fingerprint(&steeper).unwrap()
        );
    }

    /// Lines without a stored interval were traced at the kind's: the margin names that, also
    /// when `freemapper.toml` was changed after the derive.
    #[test]
    fn the_margin_names_the_interval_the_lines_were_traced_at() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = forest_with_ways(&fetcher, &[]);
        std::fs::write(
            dir.path().join(CONTOURS_RELPATH),
            crate::derive::contours::contours_to_geojson(&[], None),
        )
        .unwrap();
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.contour_interval_m = Some(2.5);
        project.save(dir.path()).unwrap();
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        assert!(
            map.contains("Äquidistanz 5 m"),
            "the lines are at the forest's 5 m"
        );
    }

    #[test]
    fn symbol_enlargement_follows_the_contract() {
        assert_eq!(MapKind::Sprint.symbol_enlargement(2000), 2.0);
        assert_eq!(MapKind::Sprint.symbol_enlargement(500), 4.0);
        assert_eq!(MapKind::Sprint.symbol_enlargement(8000), 1.0);
        assert_eq!(MapKind::Forest.symbol_enlargement(5000), 3.0);
        assert_eq!(MapKind::Forest.symbol_enlargement(25000), 1.0);
        assert_eq!(MapKind::Schoolyard.symbol_enlargement(1000), 1.25);
        let sprint = MapKind::Sprint.symbol_set(2000);
        assert_eq!(sprint.enlargement(), 2.0);
        assert_eq!(sprint.scale_denominator, 2000);
        // The sprint set keeps the sheet symbols and the walkable area.
        assert!(sprint.id_for_code("991").is_some());
        assert!(
            sprint
                .id_for_code(crate::omap::symbol_set::WALKABLE_AREA_CODE)
                .is_some()
        );
    }

    /// The line width of the first symbol with `code` in map XML.
    fn line_width_of(xml: &str, code: &str) -> f64 {
        let at = xml
            .find(&format!(r#" code="{code}""#))
            .unwrap_or_else(|| panic!("no symbol {code}"));
        let rest = &xml[at..];
        let start = rest.find(r#" line_width=""#).unwrap() + r#" line_width=""#.len();
        let end = start + rest[start..].find('"').unwrap();
        rest[start..end].parse().unwrap()
    }

    /// Sprint at 1:500 and 1:8000 and forest at 1:5000 and 1:25000 build, with the scale in the
    /// georeferencing and the symbols enlarged as the contract says.
    #[test]
    fn build_runs_at_the_ends_of_the_range() {
        let fetcher = MapFetcher::default();
        let issprom = SymbolSet::issprom_2019();
        let isom = SymbolSet::isom_2017_2(1.0);
        for (kind, scale, code, base) in [
            (MapKind::Sprint, 500, "505.1", &issprom),
            (MapKind::Sprint, 8000, "505.1", &issprom),
            (MapKind::Forest, 5000, "505", &isom),
            (MapKind::Forest, 25000, "505", &isom),
        ] {
            let (dir, _cache_dir) = match kind {
                MapKind::Forest => forest_with_ways(&fetcher, &[]),
                _ => sprint_with_ways(&fetcher),
            };
            let mut project = ProjectFile::load(dir.path()).unwrap();
            project.scale_denominator = scale;
            project.save(dir.path()).unwrap();
            let map = std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap())
                .unwrap();
            assert!(
                map.contains(&format!(r#"<georeferencing scale="{scale}""#)),
                "{kind:?} 1:{scale}"
            );
            let enlargement = kind.contract().symbol_enlargement(scale);
            assert_eq!(
                line_width_of(&map, code),
                (line_width_of(&base.symbols_xml, code) * enlargement).round(),
                "{kind:?} 1:{scale}"
            );
        }
    }

    #[test]
    fn a_forest_project_fetches_no_tree_registers() {
        assert!(fetches_tree_registers(MapKind::Sprint));
        assert!(fetches_tree_registers(MapKind::Schoolyard));
        assert!(!fetches_tree_registers(MapKind::Forest));
    }

    #[test]
    fn open_sources_only_is_saved_and_kept_out_of_a_default_project() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let file = dir.path().join(PROJECT_FILE_NAME);
        set_open_sources_only(dir.path(), true).unwrap();
        assert!(ProjectFile::load(dir.path()).unwrap().open_sources_only);
        set_open_sources_only(dir.path(), false).unwrap();
        let text = std::fs::read_to_string(file).unwrap();
        assert!(!text.contains("open_sources_only"), "{text}");
    }

    #[test]
    fn open_sources_only_leaves_out_the_restricted_sources_of_their_region() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let sweden = lon_lat_box(18.06, 59.32, 18.08, 59.33);
        let flanders = lon_lat_box(3.72, 51.05, 3.73, 51.06);
        let germany = project.region_bbox().unwrap();
        assert!(!leaves_out_buildings(&project, &sweden));
        assert!(wants_point_clouds(&project, &flanders));
        project.open_sources_only = true;
        assert!(leaves_out_buildings(&project, &sweden));
        assert!(!leaves_out_buildings(&project, &germany));
        assert!(!wants_point_clouds(&project, &flanders));
        assert!(wants_point_clouds(&project, &sweden));
        // What a map can hold does not depend on the switch: the map may be older.
        assert!(restricted_data_in(&sweden, || false));
        assert!(restricted_data_in(&flanders, || true));
        assert!(!restricted_data_in(&flanders, || false));
        assert!(!restricted_data_in(&germany, || true));
        // What a raster backend is told.
        for only in [true, false] {
            project.open_sources_only = only;
            let in_dir = ProjectDir {
                dir: dir.path(),
                project: &mut project,
                region_bbox: sweden,
            };
            assert_eq!(RasterProject::open_sources_only(&in_dir), only);
        }
    }

    #[test]
    fn point_cloud_vegetation_in_a_candidate_layer_is_found() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        assert!(holds_point_cloud_vegetation(dir.path()), "no readable map");
        std::fs::write(map_path(dir.path()), "<map/>").unwrap();
        assert!(!holds_point_cloud_vegetation(dir.path()));
        let layer = dir
            .path()
            .join("templates/candidates-laser-vegetation.omap");
        std::fs::create_dir_all(layer.parent().unwrap()).unwrap();
        std::fs::write(&layer, "<map/>").unwrap();
        assert!(!holds_point_cloud_vegetation(dir.path()));
        std::fs::write(&layer, crate::build::content::POINT_CLOUD_KEY).unwrap();
        assert!(holds_point_cloud_vegetation(dir.path()));
    }

    #[test]
    fn the_extract_gives_the_buildings_a_register_does_not() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let germany = project.region_bbox().unwrap();
        let sweden = lon_lat_box(18.06, 59.32, 18.08, 59.33);
        let (germany, sweden) = (
            FetchArea::new(germany, Crs::Utm33),
            FetchArea::new(sweden, Crs::Utm33),
        );
        assert!(!takes_osm_buildings(&project, &germany, false));
        assert!(takes_osm_buildings(&project, &germany, true));
        assert!(!takes_osm_buildings(&project, &sweden, false));
        project.open_sources_only = true;
        assert!(takes_osm_buildings(&project, &sweden, false));
    }

    #[test]
    fn open_sources_only_leaves_out_restricted_point_clouds() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let flanders = lon_lat_box(3.72, 51.04, 3.73, 51.05);
        let today = "2026-11-07".parse().unwrap();
        let mut estimate =
            crate::layers::estimate_area(&flanders, &flanders, &cache, today, false, true);
        // The adapter names them only when the person asked for them.
        let mut clouds = estimate.items[0].clone();
        clouds.part = Part::PointCloud;
        estimate.items.push(clouds);
        crate::layers::leave_out_restricted(&mut estimate, &flanders);
        let left = estimate.items.iter().any(|i| i.part == Part::PointCloud);
        assert!(!left, "{:?}", estimate.items);
    }

    #[test]
    fn open_sources_only_names_only_the_land_use_of_a_restricted_register() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        let sweden = lon_lat_box(18.06, 59.32, 18.08, 59.33);
        let today = "2026-11-07".parse().unwrap();
        let mut estimate =
            crate::layers::estimate_area(&sweden, &sweden, &cache, today, false, true);
        let name = cadastre_name(&sweden);
        let both = format!("{name} buildings and land use");
        let land_use = format!("{name} land use");
        let has = |estimate: &crate::layers::DownloadEstimate, what: &str| {
            estimate.items.iter().any(|item| item.what == what)
        };
        assert!(has(&estimate, &both), "{:?}", estimate.items);
        let others: Vec<String> = estimate
            .items
            .iter()
            .filter(|i| i.what != both && !matches!(i.part, Part::Orthophoto))
            .map(|i| i.what.clone())
            .collect();
        crate::layers::leave_out_restricted(&mut estimate, &sweden);
        assert!(has(&estimate, &land_use), "{:?}", estimate.items);
        assert!(!has(&estimate, &both));
        for what in others {
            assert!(has(&estimate, &what), "{what}");
        }
    }

    /// The credit lines read the boxes of the records in the CRS of the project: Austria tells
    /// the service of its buildings by it.
    #[test]
    fn the_credit_lines_know_the_crs_of_the_project() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(used_sources(&project, &[]).crs, Some(project.crs()));
    }

    #[test]
    fn the_buildings_of_a_register_are_dropped_and_those_of_osm_stay() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let path = dir.path().join(BUILDINGS_RELPATH);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for (regions, kept) in [(vec!["sweden".parse().unwrap()], false), (Vec::new(), true)] {
            std::fs::write(&path, b"buildings").unwrap();
            project.buildings = Some(AlkisRecord {
                regions,
                fetched: crate::clock::today(),
                latest_update: None,
                count: 1,
                bbox: [0.0, 0.0, 1.0, 1.0],
                datasets: Vec::new(),
            });
            drop_restricted_buildings(dir.path(), &mut project, &mut |_| {}).unwrap();
            assert_eq!(project.buildings.is_some(), kept);
            assert_eq!(std::fs::read(&path).unwrap() == b"buildings", kept);
        }
    }

    #[test]
    fn the_map_language_is_saved_and_kept_out_of_a_default_project() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        assert_eq!(ProjectFile::load(dir.path()).unwrap().map_language, None);
        set_map_language(dir.path(), Some(MapLanguage::En)).unwrap();
        let loaded = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(loaded.map_language, Some(MapLanguage::En));
        let text = std::fs::read_to_string(dir.path().join("freemapper.toml")).unwrap();
        assert!(text.contains("map_language = \"en\""), "{text}");
        let english = project_fingerprint(&loaded).unwrap();
        set_map_language(dir.path(), None).unwrap();
        let german = ProjectFile::load(dir.path()).unwrap();
        assert_ne!(project_fingerprint(&german).unwrap(), english);
        let text = std::fs::read_to_string(dir.path().join("freemapper.toml")).unwrap();
        assert!(!text.contains("map_language"), "{text}");
    }

    #[test]
    fn the_photo_setting_is_saved_and_kept_out_of_a_default_project() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Sprint;
        project.save(dir.path()).unwrap();
        let file = dir.path().join("freemapper.toml");
        let default_text = std::fs::read_to_string(&file).unwrap();
        assert!(!default_text.contains("photo_vegetation"), "{default_text}");
        let off = project_fingerprint(&ProjectFile::load(dir.path()).unwrap()).unwrap();
        set_photo_vegetation(dir.path(), PhotoVegetation::Candidates).unwrap();
        let loaded = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(loaded.photo_vegetation, PhotoVegetation::Candidates);
        assert_ne!(project_fingerprint(&loaded).unwrap(), off);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("photo_vegetation = \"candidates\""), "{text}");
        set_photo_vegetation(dir.path(), PhotoVegetation::Off).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), default_text);
    }

    #[test]
    fn a_forest_map_refuses_the_photo_setting() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Forest;
        project.save(dir.path()).unwrap();
        let file = dir.path().join("freemapper.toml");
        let before = std::fs::read_to_string(&file).unwrap();
        for value in [PhotoVegetation::Candidates, PhotoVegetation::Training] {
            let refused = set_photo_vegetation(dir.path(), value);
            assert!(
                matches!(
                    refused,
                    Err(ProjectError::PhotoVegetationKind(MapKind::Forest))
                ),
                "{value:?}"
            );
        }
        set_photo_vegetation(dir.path(), PhotoVegetation::Off).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    }

    #[test]
    fn the_contour_interval_is_read_and_set() {
        assert_eq!(parse_contour_interval("auto").unwrap(), None);
        assert_eq!(parse_contour_interval(" 2,5 ").unwrap(), Some(2.5));
        assert_eq!(parse_contour_interval("5").unwrap(), Some(5.0));
        assert_eq!(parse_contour_interval("0.25").unwrap(), Some(0.25));
        assert_eq!(parse_contour_interval("100").unwrap(), Some(100.0));
        for bad in ["0", "0.24", "100.5", "-1", "nan", "inf", "fünf", ""] {
            assert!(parse_contour_interval(bad).is_err(), "{bad}");
        }
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let before = std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let project = set_contour_interval(dir.path(), Some(2.5)).unwrap();
        assert_eq!(project.contour_interval_m, Some(2.5));
        assert_eq!(
            ProjectFile::load(dir.path()).unwrap().contour_interval_m,
            Some(2.5)
        );
        assert!(matches!(
            set_contour_interval(dir.path(), Some(0.0)),
            Err(ProjectError::InvalidContourInterval(_))
        ));
        // Back to the automatic choice: the file is as before.
        set_contour_interval(dir.path(), None).unwrap();
        assert_eq!(
            std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap(),
            before
        );
    }

    #[test]
    fn a_project_file_without_the_key_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let before = std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.contour_interval_m, None);
        project.save(dir.path()).unwrap();
        assert_eq!(
            std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap(),
            before
        );
    }

    #[test]
    fn index_contours_every_fifth_at_2_5_m() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = forest_with_ways(&fetcher, &[]);
        let c = fixture_area().centroid();
        let crs = ProjectFile::load(dir.path()).unwrap().crs();
        let p = crs.forward(c);
        let lines: Vec<_> = [12.5, 15.0, 25.0]
            .iter()
            .enumerate()
            .map(|(i, height)| crate::derive::contours::ContourLine {
                height: *height,
                points: vec![
                    (p.easting - 40.0, p.northing + 10.0 * i as f64),
                    (p.easting + 40.0, p.northing + 10.0 * i as f64),
                ],
            })
            .collect();
        std::fs::write(
            dir.path().join(CONTOURS_RELPATH),
            crate::derive::contours::contours_to_geojson(&lines, Some(2.5)),
        )
        .unwrap();
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        assert!(map.contains("Äquidistanz 2,5 m"), "the margin names 2.5 m");
        let candidates = candidates_text(dir.path());
        let set = MapKind::Forest.symbol_set(10000);
        let (contour, index) = (
            set.id_for_code("101").unwrap(),
            set.id_for_code("102").unwrap(),
        );
        let symbol_of = |height: &str| {
            let tag = format!(r#"<t k="freemapper:height">{height}</t>"#);
            let at = candidates.find(&tag).unwrap_or_else(|| panic!("{height}"));
            let open = candidates[..at].rfind("<object ").unwrap();
            let symbol = &candidates[open..at];
            if symbol.contains(&format!(r#"symbol="{index}""#)) {
                "index"
            } else if symbol.contains(&format!(r#"symbol="{contour}""#)) {
                "contour"
            } else {
                "other"
            }
        };
        assert_eq!(symbol_of("12.5"), "index");
        assert_eq!(symbol_of("15"), "contour");
        assert_eq!(symbol_of("25"), "index");
    }

    #[test]
    fn mtbo_project_routes_uncertain_ways_to_paths_and_keeps_them_out_of_training() {
        for kind in MapKind::ALL {
            let fetcher = MapFetcher::default();
            let (dir, _cache_dir) = forest_with_ways(
                &fetcher,
                &[
                    (
                        "way/220001",
                        &[("highway", "track"), ("tracktype", "grade1")],
                    ),
                    ("way/220002", &[("highway", "path")]),
                    (
                        "way/220003",
                        &[
                            ("highway", "track"),
                            ("surface", "compacted"),
                            ("vehicle", "no"),
                        ],
                    ),
                    (
                        "way/220004",
                        &[
                            ("highway", "track"),
                            ("surface", "compacted"),
                            ("bicycle:forward", "no"),
                            ("bicycle:backward", "no"),
                        ],
                    ),
                ],
            );
            let mut project = ProjectFile::load(dir.path()).unwrap();
            project.map_kind = kind;
            project.scale_denominator = kind.default_scale();
            project.sport = Sport::Mtbo;
            project.content = Some(ContentSettings::with_profile(
                crate::build::content::Profile::Full,
            ));
            project.save(dir.path()).unwrap();

            let map = std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap())
                .unwrap();
            assert!(map.contains(r#"id="ISMTBOM 2022""#));
            assert!(map.contains("way/220001"));
            let paths = std::fs::read_to_string(dir.path().join("templates/candidates-paths.omap"))
                .unwrap();
            let training =
                export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap();
            assert!(
                training
                    .warnings
                    .iter()
                    .all(|note| note.id() != "warning-training-mtbo-short-ways")
            );
            let training_map = std::fs::read_to_string(training.map).unwrap();
            assert!(training_map.contains("way/220001"));
            for id in ["way/220002", "way/220003", "way/220004"] {
                assert!(!map.contains(id), "{id} in the base map");
                assert!(paths.contains(id), "{id} missing from the paths candidates");
                assert!(!training_map.contains(id), "{id} in the training map");
            }
            assert!(paths.contains("vehicle=no"));
            assert!(paths.contains("bicycle:forward=no"));
            assert!(std::fs::read(training.pdf).unwrap().starts_with(b"%PDF-"));
        }
    }

    #[test]
    fn mtbo_ways_with_barrier_nodes_go_to_survey() {
        use crate::fetch::test_support::osm_pbf_with;
        use crate::sources::osm::{EXTRACT_URL, STATE_URL};

        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.sport = Sport::Mtbo;
        project.content = Some(ContentSettings::with_profile(
            crate::build::content::Profile::Full,
        ));
        project.save(dir.path()).unwrap();

        let LatLon { lat, lon } = fixture_area().centroid();
        let track = &[("highway", "track"), ("surface", "compacted")];
        let pbf = osm_pbf_with(
            &[
                (1, lat - 0.00015, lon, &[]),
                (
                    2,
                    lat,
                    lon,
                    &[("barrier", "cycle_barrier"), ("bicycle", "yes")],
                ),
                (3, lat + 0.00015, lon, &[]),
                // This other way has a distinct node at the same position as the barrier.
                (4, lat, lon, &[]),
                (5, lat, lon + 0.0003, &[]),
                (
                    6,
                    lat + 0.00015,
                    lon + 0.0003,
                    &[("barrier", "bollard"), ("bicycle", "no")],
                ),
                (
                    7,
                    lat - 0.00015,
                    lon + 0.0003,
                    &[("barrier", "entrance"), ("bicycle", "yes")],
                ),
            ],
            &[
                (220001, &[1, 2, 3], track),
                (220002, &[4, 5, 7], track),
                (220003, &[5, 6], track),
            ],
            &[],
        );
        fetcher.insert(STATE_URL, b"timestamp=2026-11-06T21\\:21\\:21Z\n".to_vec());
        fetcher.insert(EXTRACT_URL, pbf);
        fetch(dir.path(), &fetcher, &cache);

        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        let paths =
            std::fs::read_to_string(dir.path().join("templates/candidates-paths.omap")).unwrap();
        let training = export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap();
        let training_map = std::fs::read_to_string(training.map).unwrap();
        for id in ["way/220001", "way/220003"] {
            assert!(!map.contains(id), "{id} in the base map");
            assert!(paths.contains(id), "{id} missing from the paths candidates");
            assert!(!training_map.contains(id), "{id} in the training map");
        }
        assert!(paths.contains("node/2: barrier=cycle_barrier"));
        assert!(paths.contains("node/6: barrier=bollard"));
        assert!(paths.contains("bicycle=no"));
        assert!(map.contains("way/220002"));
        assert!(training_map.contains("way/220002"));
        assert!(!paths.contains("way/220002"));
    }

    #[test]
    fn mtbo_export_warns_about_a_short_dashed_way_kept_at_a_junction() {
        use crate::sources::osm::{OsmFeature, OsmGeometry, features_to_geojson};

        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = forest_with_ways(&fetcher, &[]);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.sport = Sport::Mtbo;
        project.save(dir.path()).unwrap();

        let junction = fixture_area().centroid();
        let way = |id: &str, surface: &str, start: LatLon, end: LatLon| OsmFeature {
            id: id.into(),
            tags: vec![
                ("highway".into(), "track".into()),
                ("surface".into(), surface.into()),
            ],
            geometry: OsmGeometry::Line(vec![start, end]),
        };
        let east = |point: LatLon| LatLon {
            lon: point.lon + 0.00015,
            ..point
        };
        let north = LatLon {
            lat: junction.lat + 0.00030,
            ..junction
        };
        std::fs::write(
            dir.path().join(OSM_CANDIDATES_RELPATH),
            features_to_geojson(&[
                way("way/220001", "compacted", junction, north),
                way("way/220002", "gravel", junction, east(junction)),
                way("way/220003", "gravel", east(north), east(east(north))),
            ]),
        )
        .unwrap();

        let training = export_training(dir.path(), false, false, PdfSources::Auto, false).unwrap();
        let map = std::fs::read_to_string(training.map).unwrap();
        assert!(map.contains("way/220002"), "preserve the junction");
        assert!(!map.contains("way/220003"), "omit the isolated short way");
        assert!(
            training
                .warnings
                .contains(&note!("warning-training-mtbo-short-ways", count = "1")),
            "{:?}",
            training.warnings
        );
    }

    #[test]
    fn legacy_mtbo_project_loads_as_a_forest_map_for_mtbo() {
        let dir = tempfile::tempdir().unwrap();
        let area = fixture_area();
        init_project(
            dir.path(),
            &area,
            MapKind::Forest,
            Some(10000),
            false,
            "2026-12-13".parse().unwrap(),
            None,
        )
        .unwrap();
        let file = dir.path().join(PROJECT_FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap().replacen(
            "map_kind = \"forest\"",
            "map_kind = \"mtbo\"",
            1,
        );
        std::fs::write(&file, text).unwrap();
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.map_kind, MapKind::Forest);
        assert_eq!(project.sport, Sport::Mtbo);
        assert_eq!(project.scale_denominator, 10000);
    }

    #[test]
    fn mtbo_symbols_are_available_for_every_map_kind() {
        for (kind, scale) in [
            (MapKind::Schoolyard, 1000),
            (MapKind::Sprint, 4000),
            (MapKind::Forest, 15000),
        ] {
            assert_eq!(kind.check_scale(scale).unwrap(), ScaleClass::Usual);
            let set = kind.symbol_set_for(Sport::Mtbo, scale);
            assert!(set.is_mtbo());
            assert_eq!(set.scale_denominator, scale);
            for code in [
                "502", "502.1", "601", "815", "822", "823", "824", "825.1", "825.2", "826", "827",
                "830", "841", "717", "718", "719", "996",
            ] {
                assert!(set.id_for_code(code).is_some(), "{kind:?}: {code}");
            }
            assert!(!kind.symbol_set(scale).is_mtbo());
            // The orange of the permitted-to-ride symbols is a colour of the set, behind all others.
            let colours: usize = set
                .colors_xml
                .split(r#"<colors count=""#)
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .and_then(|count| count.parse().ok())
                .unwrap();
            assert!(set.colors_xml.contains("Orange for riding permission"));
            let orange = set.symbols_xml.split(r#"code="824""#).nth(1).unwrap();
            let used: usize = orange
                .split(r#"inner_color=""#)
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .and_then(|index| index.parse().ok())
                .unwrap();
            assert!(used < colours, "{kind:?}: colour {used} of {colours}");
        }
    }

    #[test]
    fn a_forest_map_without_paths_or_land_use_is_written() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = forest_with_ways(&fetcher, &[]);
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        assert!(map.contains(r#"id="ISOM 2017-2""#), "the ISOM set");
        assert!(map.contains(r#"<georeferencing scale="10000""#));
        assert!(!map.contains(r#" code="990""#), "no walkable area");
        let candidates = candidates_text(dir.path());
        assert!(candidates.contains(r#"id="ISOM 2017-2""#));
    }

    #[test]
    fn a_forest_map_draws_the_osm_paths_in_isom_classes() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = forest_with_ways(
            &fetcher,
            &[
                ("way/1", &[("highway", "path")]),
                ("way/2", &[("highway", "track"), ("tracktype", "grade1")]),
                ("way/3", &[("highway", "footway"), ("footway", "sidewalk")]),
            ],
        );
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        let set = MapKind::Forest.symbol_set(10000);
        for code in ["506", "504"] {
            let id = set.id_for_code(code).unwrap();
            assert!(
                map.contains(&format!(r#"<object type="1" symbol="{id}""#)),
                "{code}"
            );
        }
        assert!(map.contains(r#"<t k="freemapper:source_id">way/1</t>"#));
        assert!(!map.contains("way/3"), "a sidewalk is left out");
        let candidates = candidates_text(dir.path());
        assert!(!candidates.contains("way/3"));
    }

    /// Replaces the stored land use with one carriageway (`Straßenverkehr`) and one way (`Weg`)
    /// next to the school building.
    fn store_traffic_areas(dir: &Path) {
        use crate::sources::alkis::test_support::{land_use_feature, page};
        let land_use = [
            land_use_feature(
                "DEBBAL0100000030",
                "Straßenverkehr",
                None,
                [421_560.0, 5_821_690.0, 30.0],
            ),
            land_use_feature(
                "DEBBAL0100000031",
                "Weg",
                None,
                [421_620.0, 5_821_690.0, 30.0],
            ),
        ];
        std::fs::write(dir.join(LAND_USE_RELPATH), page(&land_use, None)).unwrap();
    }

    #[test]
    fn export_adds_paved_areas_to_sprint_map() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_ways(&fetcher);
        store_traffic_areas(dir.path());
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        let paved = MapKind::Sprint
            .symbol_set(4000)
            .id_for_code("501.5")
            .unwrap();
        assert!(map.contains(r#"<t k="freemapper:source_id">DEBBAL0100000030</t>"#));
        assert!(map.contains(&format!(r#"<object type="1" symbol="{paved}""#)));
        assert!(!map.contains("DEBBAL0100000031"), "Weg is a candidate");
        let candidates = candidates_text(dir.path());
        assert!(candidates.contains(r#"<t k="freemapper:source_id">DEBBAL0100000031</t>"#));
    }

    #[test]
    fn berlin_sprint_export_cuts_survey_green_and_adds_survey_paving() {
        use crate::sources::alkis::test_support::{land_use_feature, page};
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = berlin_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.map_kind = MapKind::Sprint;
        project.scale_denominator = 4000;
        project.save(dir.path()).unwrap();
        serve_berlin_layers(&fetcher, &project.region_bbox().unwrap());
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            project
                .extra_sets
                .records("berlin")
                .contains_key(GREEN_LAYER)
        );
        assert!(
            project
                .extra_sets
                .records("berlin")
                .contains_key(SURFACE_LAYER)
        );
        // A 40 m street parcel; a 10 m green inside it, a sidewalk north of it.
        let street = land_use_feature(
            "DEBE00STRASSE",
            "Straßenverkehr",
            None,
            [392_760.0, 5_820_810.0, 40.0],
        );
        std::fs::write(dir.path().join(LAND_USE_RELPATH), page(&[street], None)).unwrap();
        let area = |layer: &str, gis_id: &str, (e, n): (f64, f64), (w, h): (f64, f64)| {
            serde_json::json!({
                "type": "Feature", "id": format!("{layer}.1"),
                "geometry": {"type": "Polygon", "coordinates": [[
                    [e, n], [e + w, n], [e + w, n + h], [e, n + h], [e, n]]]},
                "properties": {"freemapper:layer": layer, "gis_id": gis_id,
                    "survey_date": "2015-04-16"}})
        };
        for (file, feature) in [
            (
                GREEN_LAYER,
                area(
                    "ce_gruenflaeche",
                    "Fl_20150416_1",
                    (392_775.0, 5_820_825.0),
                    (10.0, 10.0),
                ),
            ),
            (
                SURFACE_LAYER,
                area(
                    "cl_gehweg",
                    "Fl_20150416_2",
                    (392_770.0, 5_820_850.0),
                    (20.0, 6.0),
                ),
            ),
        ] {
            let layer = serde_json::json!({"type": "FeatureCollection", "features": [feature]});
            std::fs::write(layer_path(dir.path(), file), layer.to_string()).unwrap();
        }
        let documents = starter_documents(dir.path()).unwrap();
        let tag = |o: &MapObject, key: &str| {
            o.tags
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let street = documents
            .map
            .parts
            .iter()
            .find(|p| p.name == "default part")
            .unwrap()
            .objects
            .iter()
            .find(|o| tag(o, "freemapper:source_id").as_deref() == Some("DEBE00STRASSE"))
            .expect("the street");
        assert_eq!(
            tag(street, "freemapper:cut_ids").as_deref(),
            Some("Fl_20150416_1")
        );
        let sidewalk = documents.candidates.parts[0]
            .objects
            .iter()
            .find(|o| tag(o, "freemapper:source_id").as_deref() == Some("Fl_20150416_2"))
            .expect("the sidewalk candidate");
        assert_eq!(
            tag(sidewalk, "freemapper:currency").as_deref(),
            Some("2015-04-16")
        );
    }

    /// One 30 m lake parcel in the stored land use, and two OSM ponds as closed ways: one inside
    /// the lake, one clear of it.
    fn store_lake_and_ponds(dir: &Path) {
        use crate::sources::alkis::test_support::{land_use_feature, page};
        let lake = land_use_feature(
            "DEBBAL0100000040",
            "Stehendes Gewässer",
            None,
            [421_560.0, 5_821_690.0, 30.0],
        );
        std::fs::write(dir.join(LAND_USE_RELPATH), page(&[lake], None)).unwrap();
        let pond = |id: &str, e: f64, n: f64| crate::sources::osm::OsmFeature {
            id: id.to_string(),
            tags: [("natural".to_string(), "water".to_string())]
                .into_iter()
                .collect(),
            geometry: crate::sources::osm::OsmGeometry::Line(
                [
                    (0.0, 0.0),
                    (10.0, 0.0),
                    (10.0, 10.0),
                    (0.0, 10.0),
                    (0.0, 0.0),
                ]
                .into_iter()
                .map(|(de, dn)| lat_lon_at(e + de, n + dn))
                .collect(),
            ),
        };
        let features = [
            pond("way/10", 421_570.0, 5_821_700.0),
            pond("way/11", 421_620.0, 5_821_700.0),
        ];
        std::fs::write(
            dir.join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&features),
        )
        .unwrap();
    }

    #[test]
    fn export_adds_water_to_both_map_kinds() {
        let fetcher = MapFetcher::default();
        for kind in [MapKind::Sprint, MapKind::Schoolyard] {
            let (dir, _cache_dir) = sprint_with_ways(&fetcher);
            let mut project = ProjectFile::load(dir.path()).unwrap();
            project.map_kind = kind;
            project.scale_denominator = if kind == MapKind::Sprint { 4000 } else { 1000 };
            project.save(dir.path()).unwrap();
            store_lake_and_ponds(dir.path());
            let map = std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap())
                .unwrap();
            let set = kind.symbol_set(kind.default_scale());
            let (fill, bank) = (
                set.id_for_code("301.1").unwrap(),
                set.id_for_code("301.6").unwrap(),
            );
            assert_eq!(symbols_of(&map, "DEBBAL0100000040").len(), 2, "{kind:?}");
            assert!(map.contains(&format!(r#"symbol="{fill}""#)), "{kind:?}");
            assert!(map.contains(&format!(r#"symbol="{bank}""#)), "{kind:?}");
            let candidates = candidates_text(dir.path());
            let pond = set.id_for_code("301").unwrap();
            assert_eq!(
                symbols_of(&candidates, "way/10"),
                Vec::<u32>::new(),
                "{kind:?}: the pond inside the lake is dropped"
            );
            assert_eq!(symbols_of(&candidates, "way/11"), [pond], "{kind:?}");
        }
    }

    #[test]
    fn osm_pond_without_alkis_water_stays_a_candidate() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_ways(&fetcher);
        store_lake_and_ponds(dir.path());
        // No water parcel: the same ponds, nothing to drop them.
        store_traffic_areas(dir.path());
        let candidates = {
            export_starter_project(dir.path(), false).unwrap();
            candidates_text(dir.path())
        };
        let pond = MapKind::Sprint.symbol_set(4000).id_for_code("301").unwrap();
        assert_eq!(symbols_of(&candidates, "way/10"), [pond]);
        assert_eq!(symbols_of(&candidates, "way/11"), [pond]);
    }

    #[test]
    fn the_default_content_puts_an_osm_pond_on_the_map() {
        // ADR 0100: `balanced` takes OpenStreetMap water; `safe` (what the other export tests
        // run with) leaves the pond among the candidates.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_ways(&fetcher);
        store_lake_and_ponds(dir.path());
        store_traffic_areas(dir.path());
        set_content(
            dir.path(),
            Some(ContentSettings::with_profile(
                crate::build::content::Profile::Balanced,
            )),
        )
        .unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let map = std::fs::read_to_string(map_path(dir.path())).unwrap();
        let candidates = candidates_text(dir.path());
        let pond = MapKind::Sprint.symbol_set(4000).id_for_code("301").unwrap();
        assert_eq!(symbols_of(&map, "way/10"), [pond]);
        assert!(symbols_of(&candidates, "way/10").is_empty());
    }

    #[test]
    fn schoolyard_export_paves_its_own_streets_only() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        store_traffic_areas(dir.path());
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        // ADR 0207: the street parcel on the school's land is a paved area, the other one is not.
        let paved = MapKind::Schoolyard
            .symbol_set(1000)
            .id_for_code("501.5")
            .unwrap();
        assert_eq!(symbols_of(&map, "DEBBAL0100000030"), [paved]);
        assert!(!map.contains("DEBBAL0100000031"));
        // On the schoolyard map the way parcel is out of bounds (520), not a paved candidate.
        let candidates = candidates_text(dir.path());
        let out_of_bounds = MapKind::Schoolyard
            .symbol_set(1000)
            .id_for_code("520")
            .unwrap();
        assert_eq!(symbols_of(&candidates, "DEBBAL0100000031"), [out_of_bounds]);
    }

    /// The symbol ids of the objects tagged with `source_id` in an OOM file.
    fn symbols_of(omap: &str, source_id: &str) -> Vec<u32> {
        omap.split("<object ")
            .skip(1)
            .filter(|o| o.contains(&format!(r#"<t k="freemapper:source_id">{source_id}</t>"#)))
            .map(|o| {
                let start = o.find(r#"symbol=""#).unwrap() + 8;
                o[start..].split('"').next().unwrap().parse().unwrap()
            })
            .collect()
    }

    /// The geographic position of an EPSG:25833 point (iterating the forward projection).
    fn lat_lon_at(easting: f64, northing: f64) -> LatLon {
        let mut p = fixture_area().centroid();
        for _ in 0..6 {
            let q = crate::crs::utm33_forward(p);
            p.lat += (northing - q.northing) / 111_200.0;
            p.lon += (easting - q.easting) / (111_200.0 * p.lat.to_radians().cos());
        }
        p
    }

    #[test]
    fn export_puts_unpaved_paths_into_the_sprint_map() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_ways(&fetcher);
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        let track = MapKind::Sprint
            .symbol_set(4000)
            .id_for_code("505.2")
            .unwrap();
        assert!(map.contains(r#"<t k="freemapper:source_id">way/1</t>"#));
        assert!(map.contains(&format!(r#"<object type="1" symbol="{track}""#)));
        assert!(!map.contains("way/2"));
    }

    /// A firm-gravel footway from the open into the Straßenverkehr square (421 560–421 590 E,
    /// 5 821 690–720 N): east to west along 5 821 705 N from 421 520 E to 421 575 E.
    fn firm_footway_into_the_street(dir: &Path) {
        let way = crate::sources::osm::OsmFeature {
            id: "way/5".to_string(),
            tags: vec![
                ("highway".to_string(), "footway".to_string()),
                ("surface".to_string(), "compacted".to_string()),
            ],
            geometry: crate::sources::osm::OsmGeometry::Line(vec![
                lat_lon_at(421_520.0, 5_821_705.0),
                lat_lon_at(421_575.0, 5_821_705.0),
            ]),
        };
        std::fs::write(
            dir.join(OSM_CANDIDATES_RELPATH),
            crate::sources::osm::features_to_geojson(&[way]),
        )
        .unwrap();
    }

    #[test]
    fn export_draws_a_firm_gravel_footway_as_a_paved_line_map_object() {
        // ADR 0079: surface=compacted is hard gravel, 501.6, a map object (ADR 0073 had made it
        // a candidate), and no longer in the candidates.
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_ways(&fetcher);
        firm_footway_into_the_street(dir.path());
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        let firm = MapKind::Sprint
            .symbol_set(4000)
            .id_for_code("501.6")
            .unwrap();
        assert_eq!(symbols_of(&map, "way/5"), [firm]);
        let candidates = candidates_text(dir.path());
        assert!(!candidates.contains("way/5<"));
    }

    #[test]
    fn export_puts_paths_without_surface_into_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_ways(&fetcher);
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(candidates.contains(r#"<t k="freemapper:source_id">way/2</t>"#));
        assert!(!candidates.contains("way/1<"));
    }

    #[test]
    fn export_without_osm_candidates_still_works() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        std::fs::remove_file(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(!candidates.contains("way/1028507308"), "no OSM candidates");
        assert!(candidates.contains("way/992423119"), "outline stays");
    }

    #[test]
    fn corrupt_stored_candidates_name_the_file() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        std::fs::write(dir.path().join(OSM_CANDIDATES_RELPATH), "{ broken").unwrap();
        let message = export_starter_project(dir.path(), false)
            .unwrap_err()
            .to_string();
        assert!(
            message.contains("osm-candidates.geojson") && message.contains("freemapper fetch"),
            "{message}"
        );
    }

    #[test]
    fn offline_without_extract_keeps_stored_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        for entry in std::fs::read_dir(cache.osm_dir()).unwrap().flatten() {
            std::fs::remove_file(entry.path()).unwrap();
        }
        let mut messages = Vec::new();
        fetch_project(dir.path(), &fetcher, &cache, FetchMode::Offline, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: no OSM extract cached")),
            "{messages:?}"
        );
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(candidates.contains("way/1028507308"));
    }

    #[test]
    fn offline_fetch_reads_cached_extract() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        std::fs::remove_file(dir.path().join(OSM_CANDIDATES_RELPATH)).unwrap();
        let calls = fetcher.calls.get();
        fetch_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetcher.calls.get(), calls);
        assert!(dir.path().join(OSM_CANDIDATES_RELPATH).exists());
    }

    #[test]
    fn export_refuses_candidates_not_covering_the_area() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m += 10.0;
        project.buildings = None;
        project.save(dir.path()).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let err = export_starter_project(dir.path(), false).unwrap_err();
        assert!(matches!(err, ProjectError::CandidatesOutdated), "{err:?}");
        assert!(err.to_string().contains("freemapper fetch"), "{err}");
    }

    #[test]
    fn fetch_stores_land_use() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let text = std::fs::read_to_string(dir.path().join(LAND_USE_RELPATH)).unwrap();
        assert_eq!(
            crate::sources::alkis::parse_land_use(&text).unwrap().len(),
            2
        );
        let record = ProjectFile::load(dir.path())
            .unwrap()
            .land_use
            .expect("recorded");
        assert_eq!(record.count, 2);
    }

    #[test]
    fn export_adds_out_of_bounds_candidates() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(candidates.contains(r#"<t k="freemapper:source_id">DEBBAL0100000011</t>"#));
        assert!(
            !candidates.contains("DEBBAL0100000010"),
            "the school's own land"
        );
        let id = MapKind::Schoolyard
            .symbol_set(1000)
            .id_for_code("520")
            .unwrap();
        assert!(candidates.contains(&format!(r#"<object type="1" symbol="{id}">"#)));
        let map = std::fs::read_to_string(map_path(dir.path())).unwrap();
        assert!(
            !map.contains("alkis-nutzung"),
            "private land stays a template"
        );
    }

    #[test]
    fn export_without_land_use_still_works() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        std::fs::remove_file(dir.path().join(LAND_USE_RELPATH)).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(!candidates.contains("alkis-nutzung"));
    }

    #[test]
    fn stale_land_use_record_is_skipped_in_export() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.land_use.as_mut().unwrap().bbox[2] -= 50.0;
        project.save(dir.path()).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(!candidates.contains("alkis-nutzung"));
    }

    #[test]
    fn failed_land_use_fetch_after_area_change_drops_the_record() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m += 10.0;
        project.save(dir.path()).unwrap();
        fetcher.insert_prefix(
            crate::sources::alkis::LAND_USE_ENDPOINT,
            b"<html>maintenance</html>".to_vec(),
        );
        let mut messages = Vec::new();
        fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert!(ProjectFile::load(dir.path()).unwrap().land_use.is_none());
        assert!(!dir.path().join(LAND_USE_RELPATH).exists());
        assert!(
            messages
                .iter()
                .any(|m| m.contains("no longer covers the map area")),
            "{messages:?}"
        );
    }

    #[test]
    fn offline_fetch_leaves_land_use_alone() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let stored = std::fs::read(dir.path().join(LAND_USE_RELPATH)).unwrap();
        let calls = fetcher.calls.get();
        fetch_project(
            dir.path(),
            &fetcher,
            &cache,
            FetchMode::Offline,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(fetcher.calls.get(), calls);
        assert_eq!(
            std::fs::read(dir.path().join(LAND_USE_RELPATH)).unwrap(),
            stored
        );
        assert!(ProjectFile::load(dir.path()).unwrap().land_use.is_some());
    }

    #[test]
    fn first_land_use_failure_does_not_claim_a_stored_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetcher.insert_prefix(
            crate::sources::alkis::LAND_USE_ENDPOINT,
            b"<html>maintenance</html>".to_vec(),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        let warning = messages
            .iter()
            .find(|m| m.starts_with("warning: ALKIS land use unavailable"))
            .expect("warning");
        assert!(!warning.contains("keeping"), "{warning}");
    }

    #[test]
    fn failed_land_use_fetch_keeps_stored_file() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let stored = std::fs::read(dir.path().join(LAND_USE_RELPATH)).unwrap();
        fetcher.insert_prefix(
            crate::sources::alkis::LAND_USE_ENDPOINT,
            b"<html>maintenance</html>".to_vec(),
        );
        let mut messages = Vec::new();
        fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert_eq!(
            std::fs::read(dir.path().join(LAND_USE_RELPATH)).unwrap(),
            stored
        );
        assert!(
            messages
                .iter()
                .any(|m| m.starts_with("warning: ALKIS land use unavailable")),
            "{messages:?}"
        );
    }

    #[test]
    fn export_includes_buildings() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, _) = fetched_school(&fetcher);
        let map_path = export_starter_project(dir.path(), false).unwrap();
        let map = std::fs::read_to_string(map_path).unwrap();
        let parts = map.find("<parts ").unwrap();
        assert_eq!(
            map[parts..]
                .matches(r#"<t k="freemapper:source">alkis</t>"#)
                .count(),
            1
        );
    }

    #[test]
    fn export_without_buildings_has_empty_map() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let map_path = export_starter_project(dir.path(), false).unwrap();
        let map = std::fs::read_to_string(map_path).unwrap();
        assert!(!map.contains("alkis"));
    }

    #[test]
    fn project_without_title_loads() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        // A new project has a title (ADR 0086); older ones have none and still load.
        assert!(project.title.is_some());
        project.title = None;
        project.save(dir.path()).unwrap();
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.title, None);
        let text = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        assert!(!text.contains("title"), "{text}");
    }

    #[test]
    fn display_title_from_folder_name() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.title = None;
        let folder = Path::new("/maps/clara-zetkin-schule");
        assert_eq!(project.display_title(folder), "Clara-Zetkin-Schule");
        assert_eq!(
            project.display_title(Path::new("/maps/sport_park")),
            "Sport-Park"
        );
        project.title = Some("Clara-Zetkin-Schule Strausberg".to_string());
        assert_eq!(
            project.display_title(folder),
            "Clara-Zetkin-Schule Strausberg"
        );
    }

    #[test]
    fn empty_title_falls_back_to_folder_name() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project = init_project(
            dir.path(),
            &fixture_area(),
            MapKind::Schoolyard,
            None,
            false,
            date,
            Some("  ".to_string()),
        )
        .unwrap();
        // The blank title is not kept; the folder name stands in and is written.
        assert_eq!(
            project.title.as_deref(),
            Some(project.display_title(dir.path()).as_str())
        );
        let mut untitled = project.clone();
        untitled.title = None;
        assert_eq!(untitled.display_title(Path::new("/maps/--")), "Karte");
        let mut titled = project.clone();
        titled.title = Some("Schule\u{7} Nord".to_string());
        assert_eq!(titled.display_title(Path::new("/maps/x")), "Schule Nord");
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_project_keeps_its_own_name() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("abc123");
        school_project(&real);
        let link = dir.path().join("clara-zetkin-schule");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let mut project = ProjectFile::load(&link).unwrap();
        project.title = None;
        assert_eq!(project.display_title(&link), "Clara-Zetkin-Schule");
        assert_eq!(
            map_path(&link).file_name().unwrap(),
            "clara-zetkin-schule.omap"
        );
    }

    #[test]
    fn display_title_of_dot_uses_the_real_folder() {
        let dir = tempfile::tempdir().unwrap();
        let project_dir = dir.path().join("clara-zetkin-schule");
        school_project(&project_dir);
        let mut project = ProjectFile::load(&project_dir).unwrap();
        project.title = None;
        // Like `.` from inside the folder: the path has no file name of its own.
        std::fs::create_dir(project_dir.join("x")).unwrap();
        let unnamed = project_dir.join("x").join("..");
        assert_eq!(unnamed.file_name(), None);
        let title = project.display_title(&unnamed);
        let map = map_path(&unnamed);
        assert_eq!(title, "Clara-Zetkin-Schule");
        assert_eq!(map.file_name().unwrap(), "clara-zetkin-schule.omap");
    }

    #[test]
    fn export_sprint_project() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        init_project(
            dir.path(),
            &fixture_area(),
            MapKind::Sprint,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        assert!(map.contains("<text>Maßstab 1:4000 · Äquidistanz 2 m</text>"));
        assert!(
            map.contains(r#"<coords count="2">30000 "#),
            "north line at 30 mm"
        );
        assert!(!map.contains(r#"<coords count="2">37500 "#));
        // The walkable area: its own part first, one 990 area tagged as the base; the mapper
        // draws into the default part (ADR 0069).
        let base = map
            .find(r#"<part name="base"><objects count="1">"#)
            .unwrap();
        let default = map.find(r#"<part name="default part">"#).unwrap();
        assert!(base < default);
        assert!(map.contains(r#"<parts count="3" current="1">"#));
        assert!(map[base..default].contains(r#"<t k="freemapper:source">base</t>"#));
        let documents = starter_documents(dir.path()).unwrap();
        let base = &documents.map.parts[0];
        assert_eq!(base.name, "base");
        assert_eq!(
            Some(base.objects[0].symbol_id),
            documents.map.symbol_set.id_for_code("990")
        );
        // It is drawn in the check print.
        let (drawn, _) = pdf_objects(&documents, true);
        assert!(drawn.iter().any(|o| std::ptr::eq(*o, &base.objects[0])));
    }

    #[test]
    fn schoolyard_has_no_walkable_area() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let documents = starter_documents(dir.path()).unwrap();
        assert!(documents.map.parts.iter().all(|p| p.name != "base"));
        assert_eq!(documents.map.symbol_set.id_for_code("990"), None);
    }

    #[test]
    fn export_has_one_peripheral_part() {
        let dir = tempfile::tempdir().unwrap();
        let project_dir = dir.path().join("clara-zetkin-schule");
        school_project(&project_dir);
        export_starter_project(&project_dir, false).unwrap();
        let map =
            std::fs::read_to_string(export_starter_project(&project_dir, true).unwrap()).unwrap();
        assert_eq!(
            map.matches(r#"<part name="peripheral information">"#)
                .count(),
            1
        );
        assert!(map.contains("<text>Clara-Zetkin-Schule</text>"));
        assert!(map.contains(
            "<text>Erstellt mit freemapper – https://github.com/HenryJobst/freemapper</text>"
        ));
        assert!(map.contains("<text>© OpenStreetMap-Mitwirkende, ODbL</text>"));
        assert!(
            map.contains(FREEMAPPER_CREDIT),
            "notes keep the English credit"
        );
        assert!(map.contains("<text>Maßstab 1:1000 · Äquidistanz 1 m</text>"));
        let default = map.find(r#"<part name="default part">"#).unwrap();
        let sheet = map.find(r#"<part name="peripheral information">"#).unwrap();
        assert!(default < sheet, "buildings part first");
    }

    #[test]
    fn north_lines_are_in_the_map_part() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let documents = starter_documents(dir.path()).unwrap();
        let north_line = documents.map.symbol_set.id_for_code("601");
        let is_north_line = |o: &MapObject| Some(o.symbol_id) == north_line;
        let part = |name: &str| documents.map.parts.iter().find(|p| p.name == name).unwrap();
        let lines: Vec<&MapObject> = part("default part")
            .objects
            .iter()
            .filter(|o| is_north_line(o))
            .collect();
        assert!(!lines.is_empty());
        for line in lines {
            assert_eq!(
                line.tags,
                [("freemapper:source".to_string(), "north-lines".to_string())]
            );
        }
        assert!(!part(SHEET_PART).objects.iter().any(is_north_line));
        // The check print clips them to the content and paints them first within their colour,
        // so walls and fences of the same black lie on top.
        let (map, sheet) = pdf_objects(&documents, true);
        let first_other = map.iter().position(|o| !is_north_line(o));
        let last_line = map.iter().rposition(|o| is_north_line(o)).unwrap();
        assert!(first_other.is_none_or(|i| last_line < i), "{first_other:?}");
        assert!(!sheet.iter().any(|o| is_north_line(o)));
    }

    #[test]
    fn info_block_stays_on_the_sheet() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let documents = starter_documents(dir.path()).unwrap();
        let set = &documents.map.symbol_set;
        let sheet_ids: Vec<Option<u32>> = ["991", "992", "993", "994"]
            .iter()
            .map(|code| set.id_for_code(code))
            .collect();
        let sheet = documents
            .map
            .parts
            .iter()
            .find(|p| p.name == SHEET_PART)
            .unwrap();
        assert!(!sheet.objects.is_empty());
        for o in &sheet.objects {
            assert!(sheet_ids.contains(&Some(o.symbol_id)), "{o:?}");
            let mut expected = vec![("freemapper:source".to_string(), "sheet".to_string())];
            if is_scale_bar(o) {
                expected.push(("freemapper:sheet".to_string(), "scale-bar".to_string()));
            }
            assert_eq!(o.tags, expected);
            assert!(
                !o.tags.iter().any(|(_, v)| v == "scale-bar") || is_scale_bar(o),
                "{o:?}"
            );
        }
        // The stable contract with freemapper-print and freemapper-courseplan: no object
        // anywhere carries the source `scale-bar`.
        for o in documents.map.parts.iter().flat_map(|p| &p.objects) {
            assert!(
                !o.tags
                    .iter()
                    .any(|(k, v)| k == "freemapper:source" && v == "scale-bar"),
                "{o:?}"
            );
        }
        let bars = sheet.objects.iter().filter(|o| is_scale_bar(o)).count();
        assert!(bars > 1, "bar line, ticks and labels are all tagged");
    }

    #[test]
    fn export_names_freemapper_and_its_repository() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let map_path = export_starter_project(dir.path(), false).unwrap();
        let map = std::fs::read_to_string(map_path).unwrap();
        let credit = "Created with freemapper – https://github.com/HenryJobst/freemapper";
        assert!(map.contains(credit), "map notes");
        let candidates = candidates_text(dir.path());
        assert!(candidates.contains(credit), "candidates notes");
        let attribution = std::fs::read_to_string(dir.path().join("ATTRIBUTION.txt")).unwrap();
        assert!(attribution.contains(credit), "{attribution}");
    }

    #[test]
    fn derive_detects_stale_tile_records() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m = 600.0;
        project.save(dir.path()).unwrap();
        let err = derive_project(dir.path(), &cache, &mut |_| {}).unwrap_err();
        assert!(matches!(err, ProjectError::TilesOutdated(_)), "{err:?}");
        assert!(err.to_string().contains("freemapper fetch"), "{err}");
    }

    #[test]
    fn derived_images_leave_no_partial_files() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let leftovers: Vec<_> = std::fs::read_dir(dir.path().join("templates"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn fetch_not_covered_leaves_project_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let before = std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        let fetcher = MapFetcher::default();
        let elsewhere = crate::tiles::TileId::parse("33999-5999").unwrap();
        serve_synthetic_tile(&fetcher, elsewhere, "2026-01-26");
        let err = fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {})
            .unwrap_err();
        assert!(
            matches!(err, ProjectError::Fetch(FetchError::TilesNotCovered(_))),
            "{err:?}"
        );
        assert_eq!(
            std::fs::read(dir.path().join(PROJECT_FILE_NAME)).unwrap(),
            before
        );
    }

    #[test]
    fn export_detects_template_not_matching_the_area() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), false).unwrap();

        // A world file of another run, e.g. after a crash between image and world file.
        let world = dir.path().join("templates/hillshade.pgw");
        let shifted = std::fs::read_to_string(&world)
            .unwrap()
            .replacen("421", "420", 1);
        std::fs::write(&world, shifted).unwrap();
        let err = export_starter_project(dir.path(), true).unwrap_err();
        assert!(matches!(err, ProjectError::TemplateOutdated(_)), "{err:?}");
        let message = err.to_string();
        assert!(
            message.contains("hillshade.png") && message.contains("freemapper derive"),
            "{message}"
        );

        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        export_starter_project(dir.path(), true).unwrap();
    }

    fn derived_school_with_ndsm() -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let fetcher = MapFetcher::default();
        crate::fetch::test_support::serve_synthetic_ndsm(&fetcher, school_tile());
        let (dir, cache_dir, cache) = fetched_school(&fetcher);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        (dir, cache_dir, cache)
    }

    #[test]
    fn derive_writes_contours_and_ndsm() {
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        let text = std::fs::read_to_string(dir.path().join(CONTOURS_RELPATH)).unwrap();
        let (lines, _) = crate::derive::contours::contours_from_geojson(&text).unwrap();
        assert!(lines.len() >= 10, "{} contour lines", lines.len());
        assert!(
            lines.iter().all(|l| l.height.fract() == 0.0),
            "1 m interval"
        );
        assert!(dir.path().join(NDSM_RELPATH).exists());
        assert!(dir.path().join("templates/ndsm.pgw").exists());
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.ndsm_tiles.len(), 1);
        assert_eq!(project.ndsm_tiles[0].published, "2025-03-03".parse().ok());
    }

    #[test]
    fn derive_writes_the_tree_cover_where_there_is_an_ndsm() {
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        let path = dir.path().join(TREE_COVER_RELPATH);
        assert!(path.with_extension("tfw").exists());
        let cover = read_float_raster(&path).unwrap();
        assert_eq!(cover.grid.pixel_size, 1.0);
        assert!(
            cover
                .data
                .iter()
                .all(|v| v.is_nan() || (0.0..=1.0).contains(v)),
            "a share"
        );
        // The synthetic hedge is 2 m high: no tree, but known; elsewhere the nDSM has no data.
        let (x, y) = (
            ((421_610.1 - cover.grid.west) / cover.grid.pixel_size) as u32,
            ((cover.grid.north - 5_821_660.0) / cover.grid.pixel_size) as u32,
        );
        assert_eq!(cover.get(x, y), 0.0);
        assert!(cover.get(x + 3, y).is_nan());
    }

    #[test]
    fn derive_writes_no_tree_cover_without_an_ndsm() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        let path = dir.path().join(TREE_COVER_RELPATH);
        // One of an earlier area would no longer match the map area.
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"old").unwrap();
        std::fs::write(path.with_extension("tfw"), b"old").unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(!path.exists());
        assert!(!path.with_extension("tfw").exists());
    }

    /// Sends the vegetation of the project in `dir` to the candidates, as `--content-set
    /// vegetation=candidates` does.
    fn want_vegetation(dir: &Path) {
        let mut project = ProjectFile::load(dir).unwrap();
        let mut content = project.content.clone().unwrap_or_default();
        content.set(
            crate::build::content::Group::Vegetation,
            Some(crate::build::content::Place::Candidates),
        );
        project.content = Some(content);
        project.save(dir).unwrap();
    }

    /// Switches the vegetation of the project in `dir` off, as `--content-set vegetation=off` does.
    fn refuse_vegetation(dir: &Path) {
        let mut project = ProjectFile::load(dir).unwrap();
        let mut content = project.content.clone().unwrap_or_default();
        content.set(
            crate::build::content::Group::Vegetation,
            Some(crate::build::content::Place::Off),
        );
        project.content = Some(content);
        project.save(dir).unwrap();
    }

    /// The school, fetched and derived with the vegetation chosen.
    fn derived_school_with_vegetation() -> (tempfile::TempDir, tempfile::TempDir, Cache) {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        want_vegetation(dir.path());
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetch(dir.path(), &fetcher, &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        (dir, cache_dir, cache)
    }

    /// The codes of `data/vegetation.geojson` with the centre of their first outline.
    fn vegetation_codes(dir: &Path) -> Vec<(String, f64, f64)> {
        let text = std::fs::read_to_string(dir.join(VEGETATION_RELPATH)).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        json["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let ring = f["geometry"]["coordinates"][0][0].as_array().unwrap();
                let mean = |k: usize| {
                    ring.iter().map(|c| c[k].as_f64().unwrap()).sum::<f64>() / ring.len() as f64
                };
                (
                    f["properties"]["code"].as_str().unwrap().to_string(),
                    mean(0),
                    mean(1),
                )
            })
            .collect()
    }

    #[test]
    fn derive_writes_vegetation_from_the_point_clouds() {
        use crate::fetch::test_support::{SCHOOL_LAWN, SCHOOL_THICKET};
        let (dir, _cache_dir, _) = derived_school_with_vegetation();
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.point_clouds.len(), 1);
        assert_eq!(project.point_clouds[0].tile, "33421-5821");
        assert_eq!(project.point_clouds[0].published, "2024-06-12".parse().ok());
        let codes = vegetation_codes(dir.path());
        let inside = |[w, s, side]: [f64; 3], e: f64, n: f64| {
            (w..w + side).contains(&e) && (s..s + side).contains(&n)
        };
        assert!(
            codes
                .iter()
                .any(|(c, e, n)| c == "410" && inside(SCHOOL_THICKET, *e, *n)),
            "{codes:?}"
        );
        assert!(
            codes
                .iter()
                .any(|(c, e, n)| c == "401" && inside(SCHOOL_LAWN, *e, *n)),
            "{codes:?}"
        );
        // The export puts them among the candidates, and on the map when the group says so.
        export_starter_project(dir.path(), false).unwrap();
        let count = |text: &str| {
            text.matches(r#"<t k="freemapper:point-cloud">lgb-als</t>"#)
                .count()
        };
        let tagged = |path: &Path| count(&std::fs::read_to_string(path).unwrap());
        assert!(count(&candidates_text(dir.path())) >= 2);
        // The vegetation layer holds them.
        assert!(tagged(&dir.path().join(CandidateLayer::LaserVegetation.relpath())) >= 2);
        assert_eq!(tagged(&map_path(dir.path())), 0);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.content.as_mut().unwrap().set(
            crate::build::content::Group::Vegetation,
            Some(crate::build::content::Place::Map),
        );
        project.save(dir.path()).unwrap();
        export_starter_project(dir.path(), true).unwrap();
        assert_eq!(count(&candidates_text(dir.path())), 0);
        assert!(tagged(&map_path(dir.path())) >= 2);
    }

    #[test]
    fn vegetation_goes_with_the_point_cloud_records() {
        let (dir, _cache_dir, cache) = derived_school_with_vegetation();
        assert!(dir.path().join(VEGETATION_RELPATH).exists());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.point_clouds.clear();
        project.save(dir.path()).unwrap();
        let mut messages = Vec::new();
        derive_project(dir.path(), &cache, &mut |m| messages.push(m.to_string())).unwrap();
        assert!(!dir.path().join(VEGETATION_RELPATH).exists());
        assert_eq!(
            derive_project(dir.path(), &cache, &mut |_| {})
                .unwrap()
                .len(),
            6,
            "no vegetation among the written files"
        );
        // The choice is still made: derive says the point clouds have to be fetched.
        assert!(
            messages
                .iter()
                .any(|m| m.contains("no point clouds are loaded; run `freemapper fetch`")),
            "{messages:?}"
        );
    }

    #[test]
    fn a_point_cloud_record_with_a_path_as_tile_reads_nothing() {
        let (dir, _cache_dir, cache) = derived_school_with_vegetation();
        let mut project = ProjectFile::load(dir.path()).unwrap();
        // A tampered project file pointing outside the cache.
        project.point_clouds[0].tile = "../../../../etc/passwd".to_string();
        project.save(dir.path()).unwrap();
        let mut messages = Vec::new();
        derive_project(dir.path(), &cache, &mut |m| messages.push(m.to_string())).unwrap();
        assert!(!dir.path().join(VEGETATION_RELPATH).exists());
        assert!(
            messages
                .iter()
                .any(|m| m.contains("no cached point cloud for tile ../../../../etc/passwd")),
            "{messages:?}"
        );
    }

    #[test]
    fn with_the_vegetation_off_no_point_cloud_is_fetched_or_read() {
        let (dir, _cache_dir, cache) = derived_school_with_vegetation();
        assert!(dir.path().join(VEGETATION_RELPATH).exists());
        refuse_vegetation(dir.path());
        let estimate =
            crate::layers::estimate_download(dir.path(), &cache, crate::clock::today()).unwrap();
        assert!(
            !estimate.items.iter().any(|i| i.part == Part::PointCloud),
            "{:?}",
            estimate.items
        );
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        let (project, _) = fetch(dir.path(), &fetcher, &cache);
        assert!(project.point_clouds.is_empty());
        assert!(
            !fetcher
                .log
                .borrow()
                .iter()
                .any(|url| url.contains("laserscan") || url.contains("/als/")),
            "{:?}",
            fetcher.log.borrow()
        );
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        assert!(!dir.path().join(VEGETATION_RELPATH).exists());
    }

    #[test]
    fn vegetation_candidates_stay_near_the_area_and_leave_buildings_water_paving_and_the_park() {
        use crate::build::geometry::object_polygon;
        use crate::build::out_of_bounds::area_object;
        use crate::derive::vegetation::{VegetationClass, vegetation_to_geojson};
        use geo::Area as _;
        use geo_types::{LineString, MultiPolygon, Polygon};
        let (dir, _cache_dir, _) = derived_school_with_vegetation();
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let georef = Georeferencing::new_in(
            project.crs(),
            project.area().unwrap().centroid(),
            project.scale_denominator,
            project.declination_date,
        )
        .unwrap();
        let symbol_set = project.symbol_set();
        let rect = |w: f64, s: f64, width: f64, height: f64| {
            Polygon::new(
                LineString::from(vec![
                    (w, s),
                    (w + width, s),
                    (w + width, s + height),
                    (w, s + height),
                    (w, s),
                ]),
                vec![],
            )
        };
        std::fs::write(
            dir.path().join(VEGETATION_RELPATH),
            vegetation_to_geojson(&[
                (
                    VegetationClass::Impassable,
                    MultiPolygon(vec![rect(421_595.0, 5_821_720.0, 30.0, 30.0)]),
                ),
                (
                    VegetationClass::Open,
                    MultiPolygon(vec![rect(421_570.0, 5_821_680.0, 20.0, 20.0)]),
                ),
                // A thicket 800 m east, far beyond the map area and its buffer.
                (
                    VegetationClass::Walk,
                    MultiPolygon(vec![rect(422_400.0, 5_821_700.0, 20.0, 20.0)]),
                ),
            ]),
        )
        .unwrap();
        let building = rect(421_605.0, 5_821_730.0, 10.0, 10.0);
        let water = MultiPolygon(vec![rect(421_615.0, 5_821_720.0, 10.0, 5.0)]);
        // A park the map already has, over the west half of the lawn.
        let park = area_object(
            &rect(421_570.0, 5_821_680.0, 10.0, 20.0),
            symbol_set.id_for_code("401").unwrap(),
            Vec::new(),
            &georef,
        )
        .unwrap();
        // A car park along the north edge of the thicket.
        let paved = area_object(
            &rect(421_595.0, 5_821_745.0, 30.0, 5.0),
            symbol_set.id_for_code("501.5").unwrap(),
            Vec::new(),
            &georef,
        )
        .unwrap();
        let map_objects = [park, paved];
        let build = |project: &ProjectFile| {
            let Some(vegetation) = export::read_stored_vegetation(dir.path(), project).unwrap()
            else {
                return Vec::new();
            };
            crate::build::vegetation::vegetation_objects(
                &vegetation,
                std::slice::from_ref(&building),
                &water,
                &map_objects,
                &project.area().unwrap().projected_polygon_in(project.crs()),
                project.buffer_m,
                &georef,
                &symbol_set,
            )
            .unwrap()
        };
        let objects = build(&project);
        // Map units are micrometres on paper.
        let m2_per_unit = (f64::from(project.scale_denominator) / 1e6).powi(2);
        let area_of = |code: &str| -> f64 {
            objects
                .iter()
                .filter(|o| o.symbol_id == symbol_set.id_for_code(code).unwrap())
                .filter_map(object_polygon)
                .map(|p| p.unsigned_area() * m2_per_unit)
                .sum()
        };
        assert!((area_of("410") - 600.0).abs() < 2.0, "{}", area_of("410"));
        assert!((area_of("401") - 200.0).abs() < 2.0, "{}", area_of("401"));
        assert_eq!(area_of("408"), 0.0, "nothing beyond the buffer");
        let tags = &objects[0].tags;
        for (key, value) in [
            ("freemapper:source", "lgb-als"),
            ("freemapper:point-cloud", "lgb-als"),
            ("freemapper:currency", "2024-06-12"),
        ] {
            assert!(
                tags.iter().any(|(k, v)| k == key && v == value),
                "{key}: {tags:?}"
            );
        }
        // With the group off there are none.
        let mut off = crate::build::content::ContentSettings::default();
        off.set(
            crate::build::content::Group::Vegetation,
            Some(crate::build::content::Place::Off),
        );
        project.content = Some(off);
        assert!(build(&project).is_empty());
    }

    #[test]
    fn a_failing_point_cloud_service_keeps_the_cached_tiles() {
        let (dir, _cache_dir, cache) = derived_school_with_vegetation();
        let fetcher = MapFetcher::default();
        crate::fetch::test_support::serve_synthetic_ndsm(&fetcher, school_tile());
        crate::fetch::test_support::serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        fetcher
            .failing
            .borrow_mut()
            .push(freemapper_adapters_de::lgb_als::ALS_CURRENCY_CSV.to_string());
        let mut messages = Vec::new();
        fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |m| {
            messages.push(m.to_string())
        })
        .unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("the laser point clouds are unavailable")),
            "{messages:?}"
        );
        let project = ProjectFile::load(dir.path()).unwrap();
        assert_eq!(project.point_clouds.len(), 1, "the cached tile stays");
    }

    #[test]
    fn ndsm_record_with_a_path_as_tile_is_ignored() {
        let (dir, _cache_dir, cache) = derived_school_with_ndsm();
        let outside = dir.path().join("outside.laz");
        std::fs::copy(
            cache.ndsm_path(school_tile(), "2025-03-03".parse().ok()),
            &outside,
        )
        .unwrap();
        std::fs::remove_file(dir.path().join(NDSM_RELPATH)).unwrap();
        let mut project = ProjectFile::load(dir.path()).unwrap();
        // A tampered project file pointing outside the cache.
        project.ndsm_tiles[0].tile =
            format!("../../../../{}", outside.with_extension("").display());
        project.ndsm_tiles[0].published = None;
        project.save(dir.path()).unwrap();
        let mut messages = Vec::new();
        derive_project(dir.path(), &cache, &mut |m| messages.push(m.to_string())).unwrap();
        assert!(
            !dir.path().join(NDSM_RELPATH).exists(),
            "nothing read outside the cache"
        );
        assert!(
            messages.iter().any(|m| m.contains("invalid nDSM tile")),
            "{messages:?}"
        );
    }

    #[test]
    fn export_adds_contour_candidates() {
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(candidates.contains(r#"<t k="freemapper:source">lgb-dgm1</t>"#));
        let set = MapKind::Schoolyard.symbol_set(1000);
        for code in ["101", "102"] {
            let id = set.id_for_code(code).unwrap();
            assert!(
                candidates.contains(&format!(r#"<object type="1" symbol="{id}">"#)),
                "{code}"
            );
        }
    }

    #[test]
    fn export_references_ndsm_template() {
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        assert!(map.contains(r#"relpath="templates/ndsm.png""#));
        let ndsm_ref = map
            .split("<ref ")
            .nth(4)
            .expect("fourth template ref is the nDSM");
        assert!(
            ndsm_ref.starts_with(r#"template="3" visible="false" opacity="0.6""#),
            "{ndsm_ref}"
        );
        assert!(
            map.contains(r#"first_front_template="5""#),
            "five rasters behind the map"
        );
    }

    #[test]
    fn stale_ndsm_template_is_removed_when_no_ndsm_is_available() {
        let (dir, _cache_dir, cache) = derived_school_with_ndsm();
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.ndsm_tiles.clear();
        project.save(dir.path()).unwrap();
        let mut messages = Vec::new();
        derive_project(dir.path(), &cache, &mut |m| messages.push(m.to_string())).unwrap();
        assert!(!dir.path().join(NDSM_RELPATH).exists());
        assert!(!dir.path().join("templates/ndsm.pgw").exists());
        assert!(
            messages.iter().any(|m| m.contains("no nDSM recorded")),
            "{messages:?}"
        );
        export_starter_project(dir.path(), true).unwrap();
    }

    #[test]
    fn contours_inside_buildings_and_far_away_are_left_out() {
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        let mut lines = vec![
            // A ring on the synthetic school building (10 m square at 421 605 / 5 821 730).
            crate::derive::contours::ContourLine {
                height: 61.0,
                points: vec![
                    (421_606.0, 5_821_731.0),
                    (421_614.0, 5_821_731.0),
                    (421_614.0, 5_821_739.0),
                    (421_606.0, 5_821_739.0),
                    (421_606.0, 5_821_731.0),
                ],
            },
            // A line 500 m away, beyond map area and buffer.
            crate::derive::contours::ContourLine {
                height: 62.0,
                points: vec![(422_200.0, 5_821_700.0), (422_210.0, 5_821_700.0)],
            },
        ];
        let kept_line = crate::derive::contours::ContourLine {
            height: 63.0,
            points: vec![(421_600.0, 5_821_700.0), (421_640.0, 5_821_700.0)],
        };
        lines.push(kept_line);
        std::fs::write(
            dir.path().join(CONTOURS_RELPATH),
            crate::derive::contours::contours_to_geojson(&lines, None),
        )
        .unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        let heights: Vec<&str> = candidates
            .match_indices(r#"<t k="freemapper:height">"#)
            .map(|(i, m)| {
                let rest = &candidates[i + m.len()..];
                &rest[..rest.find('<').unwrap()]
            })
            .collect();
        assert_eq!(heights, ["63"]);
    }

    #[test]
    fn landforms_become_candidates_but_not_on_buildings_or_far_away() {
        use crate::derive::landforms::{Landform, LandformKind, landforms_to_geojson};
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        assert!(dir.path().join(LANDFORMS_RELPATH).exists());
        let point = |kind, p: (f64, f64), height_m| Landform {
            kind,
            points: vec![p],
            rotation_deg: if kind == LandformKind::ElongatedKnoll {
                90.0
            } else {
                0.0
            },
            height_m,
        };
        let forms = [
            point(LandformKind::Knoll, (421_620.0, 5_821_700.0), 1.1),
            point(LandformKind::ElongatedKnoll, (421_630.0, 5_821_712.0), 1.2),
            point(LandformKind::Depression, (421_625.0, 5_821_690.0), 1.3),
            Landform {
                kind: LandformKind::Bank,
                points: vec![(421_600.0, 5_821_680.0), (421_640.0, 5_821_680.0)],
                rotation_deg: 0.0,
                height_m: 1.4,
            },
            // On the synthetic school building (10 m square at 421 605 / 5 821 730).
            point(LandformKind::Knoll, (421_610.0, 5_821_735.0), 1.5),
            // 500 m away, beyond map area and buffer.
            point(LandformKind::Knoll, (422_200.0, 5_821_700.0), 1.6),
        ];
        std::fs::write(
            dir.path().join(LANDFORMS_RELPATH),
            landforms_to_geojson(&forms),
        )
        .unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        // Contour heights are whole metres; the landforms carry one decimal.
        let heights: Vec<&str> = candidates
            .match_indices(r#"<t k="freemapper:height">"#)
            .map(|(i, m)| {
                let rest = &candidates[i + m.len()..];
                &rest[..rest.find('<').unwrap()]
            })
            .filter(|h| h.contains('.'))
            .collect();
        assert_eq!(heights, ["1.1", "1.2", "1.3", "1.4"]);
        let symbol_set = ProjectFile::load(dir.path())
            .unwrap()
            .map_kind
            .symbol_set(4000);
        for (code, object_type) in [("109", 0), ("110", 0), ("111", 0), ("104", 1)] {
            let id = symbol_set.id_for_code(code).unwrap();
            let start = format!(r#"<object type="{object_type}" symbol="{id}""#);
            assert!(candidates.contains(&start), "{code}");
        }
        // The elongated knoll runs north–south, as symbol 110 does unturned: it turns only by the
        // grivation (a few degrees), not by a quarter.
        let id_110 = symbol_set.id_for_code("110").unwrap();
        let start = format!(r#"<object type="0" symbol="{id_110}" rotation=""#);
        let at = candidates.find(&start).unwrap() + start.len();
        let rotation: f64 = candidates[at..at + candidates[at..].find('"').unwrap()]
            .parse()
            .unwrap();
        assert!(rotation.abs() < 0.2, "{rotation}");
        // The map itself stays without them.
        let map = std::fs::read_to_string(map_path(dir.path())).unwrap();
        assert!(!map.contains(">1.1<"));
        // The terrain model has no source rank: `balanced` leaves the bank and the knoll
        // candidates. They are the group `landforms` whatever their symbol: `slopes` set to the
        // map (the ALKIS and OSM banks) leaves them, `landforms` set to the map moves them.
        use crate::build::content::{Group, Place, Profile};
        let mut content = ContentSettings::with_profile(Profile::Balanced);
        let on_map = |dir: &Path| {
            export_starter_project(dir, true).unwrap();
            let map = std::fs::read_to_string(map_path(dir)).unwrap();
            (map.contains(">1.4<"), map.contains(">1.1<"))
        };
        set_content(dir.path(), Some(content.clone())).unwrap();
        assert_eq!(on_map(dir.path()), (false, false));
        content.set(Group::Slopes, Some(Place::Map));
        set_content(dir.path(), Some(content.clone())).unwrap();
        assert_eq!(on_map(dir.path()), (false, false));
        content.set(Group::Landforms, Some(Place::Map));
        set_content(dir.path(), Some(content)).unwrap();
        assert_eq!(on_map(dir.path()), (true, true));
    }

    #[test]
    fn contours_stop_at_water() {
        use crate::derive::contours::ContourLine;
        use crate::sources::alkis::test_support::{land_use_feature, page};
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        // A 30 m lake: 421 560–590 E, 5 821 690–720 N.
        let lake = land_use_feature(
            "DEBBAL0100000040",
            "Stehendes Gewässer",
            None,
            [421_560.0, 5_821_690.0, 30.0],
        );
        std::fs::write(dir.path().join(LAND_USE_RELPATH), page(&[lake], None)).unwrap();
        let lines = [
            // Across the lake, with a vertex in the water.
            ContourLine {
                height: 63.0,
                points: vec![
                    (421_540.0, 5_821_705.0),
                    (421_575.0, 5_821_705.0),
                    (421_640.0, 5_821_705.0),
                ],
            },
            // A ring inside the lake.
            ContourLine {
                height: 64.0,
                points: vec![
                    (421_570.0, 5_821_700.0),
                    (421_580.0, 5_821_700.0),
                    (421_580.0, 5_821_710.0),
                    (421_570.0, 5_821_710.0),
                    (421_570.0, 5_821_700.0),
                ],
            },
        ];
        std::fs::write(
            dir.path().join(CONTOURS_RELPATH),
            crate::derive::contours::contours_to_geojson(&lines, None),
        )
        .unwrap();
        let documents = starter_documents(dir.path()).unwrap();
        let georef = &documents.candidates.georef;
        let contours: Vec<&MapObject> = documents.candidates.parts[0]
            .objects
            .iter()
            .filter(|o| o.tags.iter().any(|(k, _)| k == "freemapper:height"))
            .collect();
        let heights: Vec<&str> = contours
            .iter()
            .flat_map(|o| o.tags.iter().filter(|(k, _)| k == "freemapper:height"))
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(heights, ["63", "63"], "two pieces, no ring in the lake");
        for contour in contours {
            for c in &contour.coords {
                let e = georef.map_to_projected(*c).easting;
                assert!(!(421_560.1..421_589.9).contains(&e), "{e} in the lake");
            }
        }
        // The check print paints the same candidates.
        let (map, _) = pdf_objects(&documents, true);
        let painted = map
            .iter()
            .filter(|o| o.tags.iter().any(|(k, _)| k == "freemapper:height"))
            .count();
        assert_eq!(painted, 2);
    }

    #[test]
    fn republished_ndsm_tile_warns() {
        let fetcher = MapFetcher::default();
        crate::fetch::test_support::serve_synthetic_ndsm(&fetcher, school_tile());
        let (dir, _cache_dir, cache) = fetched_school(&fetcher);
        fetcher.set_modified(
            &freemapper_adapters_de::lgb::ndsm_tile_url(school_tile()),
            "2026-09-01".parse().unwrap(),
        );
        let (_, messages) = fetch(dir.path(), &fetcher, &cache);
        assert!(
            messages.contains(
                &"warning: nDSM tile 33421-5821 changed upstream (2025-03-03 → 2026-09-01)"
                    .to_string()
            ),
            "{messages:?}"
        );
    }

    #[test]
    fn unreadable_cached_ndsm_is_skipped() {
        let (dir, _cache_dir, cache) = derived_school_with_ndsm();
        let cached = cache.ndsm_path(school_tile(), "2025-03-03".parse().ok());
        std::fs::write(&cached, b"LASF broken").unwrap();
        let mut messages = Vec::new();
        derive_project(dir.path(), &cache, &mut |m| messages.push(m.to_string())).unwrap();
        assert!(
            messages.iter().any(|m| m.contains("unreadable")),
            "{messages:?}"
        );
        assert!(!dir.path().join(NDSM_RELPATH).exists());
    }

    #[test]
    fn export_without_contours_still_works() {
        let (dir, _cache_dir, _) = derived_school_with_ndsm();
        std::fs::remove_file(dir.path().join(CONTOURS_RELPATH)).unwrap();
        export_starter_project(dir.path(), false).unwrap();
        let candidates = candidates_text(dir.path());
        assert!(!candidates.contains("lgb-dgm1"));
    }

    #[test]
    fn derive_before_fetch_fails() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let err = derive_project(
            dir.path(),
            &Cache::new(cache_dir.path().to_path_buf()),
            &mut |_| {},
        )
        .unwrap_err();
        assert!(matches!(err, ProjectError::NotFetched), "{err:?}");
        assert!(err.to_string().contains("freemapper fetch"), "{err}");
    }

    #[test]
    fn init_rejects_scale_zero() {
        let dir = tempfile::tempdir().unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let result = init_project(
            dir.path(),
            &fixture_area(),
            MapKind::Schoolyard,
            Some(0),
            false,
            date,
            None,
        );
        assert!(
            matches!(result, Err(ProjectError::InvalidScale(0))),
            "{result:?}"
        );
        assert!(!dir.path().join(PROJECT_FILE_NAME).exists());
    }

    #[test]
    fn outline_maps_back_onto_area_vertices() {
        let dir = tempfile::tempdir().unwrap();
        let area = fixture_area();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Schoolyard,
            None,
            false,
            date,
            None,
        )
        .unwrap();
        let georef = Georeferencing::new(area.centroid(), 1000, date).unwrap();
        let outline = crate::build::assembly::map_area_outline(
            &area,
            project.map_area_source_id.as_deref(),
            &georef,
            &MapKind::Schoolyard.symbol_set(1000),
        )
        .unwrap();

        let vertices: Vec<_> = area.polygon.exterior().points().collect();
        assert_eq!(outline.coords.len(), vertices.len());
        for (coord, vertex) in outline.coords.iter().zip(&vertices) {
            let expected = crate::crs::utm33_forward(LatLon {
                lat: vertex.y(),
                lon: vertex.x(),
            });
            let back = georef.map_to_projected(*coord);
            // 1 µm on paper is 1 mm on the ground at 1:1000.
            assert!(
                (back.easting - expected.easting).abs() < 0.002,
                "{back:?} vs {expected:?}"
            );
            assert!(
                (back.northing - expected.northing).abs() < 0.002,
                "{back:?} vs {expected:?}"
            );
        }
        let keys: Vec<&str> = outline.tags.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["freemapper:source", "freemapper:source_id"]);
        // Regression pin: the first vertex, south-west of the centroid on paper.
        assert_eq!(
            (outline.coords[0].x, outline.coords[0].y),
            (-46_668, 142_622)
        );
    }

    /// A file outside the project, the target of a link in a shared project folder.
    #[cfg(unix)]
    fn victim(outside: &Path) -> PathBuf {
        let victim = outside.join("victim.txt");
        std::fs::write(&victim, "precious").unwrap();
        victim
    }

    #[cfg(unix)]
    fn is_regular_file(path: &Path) -> bool {
        std::fs::symlink_metadata(path)
            .unwrap()
            .file_type()
            .is_file()
    }

    #[cfg(unix)]
    #[test]
    fn run_replaces_a_linked_attribution_instead_of_following_it() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        export_starter_project(dir.path(), false).unwrap();
        let victim = victim(outside.path());
        let attribution = dir.path().join("ATTRIBUTION.txt");
        std::fs::remove_file(&attribution).unwrap();
        std::os::unix::fs::symlink(&victim, &attribution).unwrap();
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        run(dir.path(), &fetcher, &cache, false);
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
        assert!(is_regular_file(&attribution));
        assert!(
            std::fs::read_to_string(&attribution)
                .unwrap()
                .contains("github.com/HenryJobst/freemapper")
        );
    }

    /// The backup `backup` that was set aside as number `n`.
    fn older_backup(backup: &Path, n: usize) -> PathBuf {
        PathBuf::from(format!("{}.{n}", backup.display()))
    }

    #[test]
    fn a_second_forced_export_keeps_the_backup_of_the_edited_map() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let map = export_starter_project(dir.path(), false).unwrap();
        let backup = map.with_extension("omap.bak");
        std::fs::write(&map, "edited in OOM").unwrap();
        export_starter_project(dir.path(), true).unwrap();
        let generated = std::fs::read(&map).unwrap();
        export_starter_project(dir.path(), true).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), generated);
        let first = older_backup(&backup, 1);
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "edited in OOM");
        // The same map again is no new backup.
        export_starter_project(dir.path(), true).unwrap();
        assert!(!older_backup(&backup, 2).exists());
        // A later edit gets a number of its own and leaves the first one alone.
        std::fs::write(&map, "edited again").unwrap();
        export_starter_project(dir.path(), true).unwrap();
        export_starter_project(dir.path(), true).unwrap();
        assert_eq!(std::fs::read_to_string(&first).unwrap(), "edited in OOM");
        assert_eq!(std::fs::read(older_backup(&backup, 2)).unwrap(), generated);
        assert_eq!(
            std::fs::read_to_string(older_backup(&backup, 3)).unwrap(),
            "edited again"
        );
    }

    #[test]
    fn a_second_forced_ocad_export_keeps_the_backup_of_the_edited_map() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let map = export_ocad(dir.path(), false).unwrap().map;
        let backup = map.with_extension("ocd.bak");
        std::fs::write(&map, "edited in OCAD").unwrap();
        export_ocad(dir.path(), true).unwrap();
        export_ocad(dir.path(), true).unwrap();
        assert_eq!(
            std::fs::read_to_string(older_backup(&backup, 1)).unwrap(),
            "edited in OCAD"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_map_is_refused_before_its_backup_moves() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let map = export_starter_project(dir.path(), false).unwrap();
        let backup = map.with_extension("omap.bak");
        std::fs::write(&backup, "edited in OOM").unwrap();
        std::fs::remove_file(&map).unwrap();
        std::os::unix::fs::symlink(victim(outside.path()), &map).unwrap();
        export_starter_project(dir.path(), true).unwrap_err();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "edited in OOM");
        assert!(!older_backup(&backup, 1).exists());
    }

    #[cfg(unix)]
    #[test]
    fn forced_run_replaces_a_linked_map_backup_instead_of_following_it() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let map = export_starter_project(dir.path(), false).unwrap();
        std::fs::write(&map, "edited in OOM").unwrap();
        let victim = victim(outside.path());
        let backup = map.with_extension("omap.bak");
        std::os::unix::fs::symlink(&victim, &backup).unwrap();
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        run(dir.path(), &fetcher, &cache, true);
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
        assert!(is_regular_file(&backup));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "edited in OOM");
    }

    #[cfg(unix)]
    #[test]
    fn forced_ocad_export_replaces_a_linked_backup_instead_of_following_it() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let outside = tempfile::tempdir().unwrap();
        let first = export_ocad(dir.path(), false).unwrap();
        std::fs::write(&first.map, "edited in OCAD").unwrap();
        let victim = victim(outside.path());
        let backup = first.map.with_extension("ocd.bak");
        std::os::unix::fs::symlink(&victim, &backup).unwrap();
        export_ocad(dir.path(), true).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
        assert!(is_regular_file(&backup));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "edited in OCAD");
    }

    #[cfg(unix)]
    #[test]
    fn ocad_export_writes_nothing_into_a_linked_ocad_folder() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join(OCAD_DIR)).unwrap();
        let error = export_ocad(dir.path(), false).unwrap_err().to_string();
        assert!(
            error.contains("a link leads out of the project folder"),
            "{error}"
        );
        let written: Vec<_> = std::fs::read_dir(outside.path()).unwrap().collect();
        assert!(written.is_empty(), "{written:?}");
    }

    #[cfg(unix)]
    #[test]
    fn ocad_export_replaces_a_linked_image_copy_instead_of_following_it() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let outside = tempfile::tempdir().unwrap();
        let victim = victim(outside.path());
        let copy = dir.path().join(OCAD_DIR).join("hillshade.png");
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&victim, &copy).unwrap();
        export_ocad(dir.path(), false).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
        assert!(is_regular_file(&copy));
        assert_eq!(
            std::fs::read(&copy).unwrap(),
            std::fs::read(dir.path().join(HILLSHADE_RELPATH)).unwrap()
        );
    }

    #[cfg(unix)]
    #[test]
    fn run_replaces_a_linked_template_instead_of_following_it() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let victim = victim(outside.path());
        let template = dir.path().join(HILLSHADE_RELPATH);
        std::fs::create_dir_all(template.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&victim, &template).unwrap();
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
        run(dir.path(), &fetcher, &cache, false);
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
        assert!(is_regular_file(&template));
    }

    #[cfg(unix)]
    #[test]
    fn linked_templates_and_data_folders_get_nothing() {
        for folder in ["templates", "data"] {
            let dir = tempfile::tempdir().unwrap();
            let outside = tempfile::tempdir().unwrap();
            let cache_dir = tempfile::tempdir().unwrap();
            let cache = Cache::new(cache_dir.path().to_path_buf());
            school_project(dir.path());
            std::os::unix::fs::symlink(outside.path(), dir.path().join(folder)).unwrap();
            let fetcher = MapFetcher::default();
            serve_synthetic_tile(&fetcher, school_tile(), "2026-01-26");
            let error = run_project(
                dir.path(),
                &fetcher,
                &cache,
                FetchMode::Online,
                false,
                &mut |_| {},
            )
            .unwrap_err()
            .to_string();
            assert!(
                error.contains("a link leads out of the project folder"),
                "{folder}: {error}"
            );
            let written: Vec<_> = std::fs::read_dir(outside.path()).unwrap().collect();
            assert!(written.is_empty(), "{folder}: {written:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn saving_replaces_a_linked_project_file_instead_of_following_it() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let project = ProjectFile::load(dir.path()).unwrap();
        let file = dir.path().join(PROJECT_FILE_NAME);
        let victim = outside.path().join("victim.toml");
        std::fs::rename(&file, &victim).unwrap();
        std::os::unix::fs::symlink(&victim, &file).unwrap();
        let before = std::fs::read_to_string(&victim).unwrap();
        project.save(dir.path()).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), before);
        assert!(is_regular_file(&file));
    }

    #[cfg(unix)]
    #[test]
    fn ocad_export_copies_no_linked_template() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let outside = tempfile::tempdir().unwrap();
        // A valid image, so the map still lists it; it lives outside the project.
        let template = dir.path().join(HILLSHADE_RELPATH);
        let secret = outside.path().join("secret.png");
        std::fs::rename(&template, &secret).unwrap();
        std::os::unix::fs::symlink(&secret, &template).unwrap();
        let outcome = export_ocad(dir.path(), false).unwrap();
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
        assert!(
            outcome.warnings[0].is_warning()
                && outcome.warnings[0].contains(crate::fsutil::NOT_COPIED),
            "{:?}",
            outcome.warnings
        );
        let ocad = dir.path().join(OCAD_DIR);
        assert!(!ocad.join("hillshade.png").exists());
        assert!(ocad.join("slope.png").exists(), "the other templates stay");
        let map = crate::ocd::read::read(&std::fs::read(&outcome.map).unwrap());
        assert!(
            !map.strings
                .iter()
                .any(|s| s.kind == 8 && s.text.starts_with("hillshade.png"))
        );
    }

    #[test]
    fn ocad_backgrounds_leave_out_a_template_outside_the_project() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("project");
        let ocad = dir.join(OCAD_DIR);
        std::fs::create_dir_all(&ocad).unwrap();
        std::fs::write(root.path().join("secret.png"), "secret").unwrap();
        std::fs::write(root.path().join("secret.pgw"), "1\n0\n0\n-1\n0\n0\n").unwrap();
        let template = TemplateRef {
            kind: TemplateKind::Image,
            relpath: "../secret.png".to_string(),
            georeferenced: true,
            crs_spec: None,
            visible: true,
            opacity: 1.0,
            behind_map: true,
        };
        let (backgrounds, warnings) = copy_backgrounds(&dir, &ocad, &[template]).unwrap();
        assert!(backgrounds.is_empty());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("secret.png"), "{warnings:?}");
        let copied: Vec<_> = std::fs::read_dir(&ocad).unwrap().collect();
        assert!(copied.is_empty(), "{copied:?}");
    }

    #[cfg(unix)]
    #[test]
    fn writers_refuse_a_folder_swapped_for_a_link_during_a_run() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let dir = dir.path();
        school_project(dir);
        // The folders were normal when the run checked them, then became links.
        for folder in ["data", "templates"] {
            std::os::unix::fs::symlink(outside.path(), dir.join(folder)).unwrap();
        }
        let grid = GridSpec::covering(
            &BoundingBox {
                min_e: 0.0,
                min_n: 0.0,
                max_e: 4.0,
                max_n: 4.0,
            },
            1.0,
        );
        let refused = |e: String| {
            assert!(e.contains(crate::fsutil::OUTSIDE_PROJECT), "{e}");
        };
        refused(
            freemapper_sources::float_tiff::write_float_raster(
                &Raster::filled(grid, 1.0),
                dir,
                &dir.join(TERRAIN_RELPATH),
                "x",
            )
            .unwrap_err()
            .to_string(),
        );
        refused(
            write_gray_png(
                &Raster::filled(grid, Some(1)),
                dir,
                &dir.join(HILLSHADE_RELPATH),
            )
            .unwrap_err()
            .to_string(),
        );
        refused(
            write_ndsm(
                &NdsmSources {
                    tiles: &[],
                    surface: None,
                    heights: None,
                },
                &grid.bounds(),
                dir,
                &dir.join(NDSM_RELPATH),
            )
            .unwrap_err()
            .to_string(),
        );
        refused(
            write_inside(dir, &dir.join(BUILDINGS_RELPATH), b"{}")
                .unwrap_err()
                .to_string(),
        );
        let written: Vec<_> = std::fs::read_dir(outside.path()).unwrap().collect();
        assert!(written.is_empty(), "{written:?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_map_is_not_copied_into_its_backup() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let map = map_path(dir.path());
        let secret = victim(outside.path());
        std::os::unix::fs::symlink(&secret, &map).unwrap();
        let error = export_starter_project(dir.path(), true)
            .unwrap_err()
            .to_string();
        assert!(
            error.ends_with(&format!("{}; {LINKED_MAP_HINT}", crate::fsutil::NOT_COPIED)),
            "{error}"
        );
        assert!(!map.with_extension("omap.bak").exists());
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "precious");
    }

    #[test]
    fn outputs_from_one_build_equal_those_of_separate_builds() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = sprint_with_ways(&fetcher);
        let dir = dir.path();
        let outputs = |written: [PathBuf; 4]| -> Vec<Vec<u8>> {
            written
                .iter()
                .chain(&CandidateLayer::ALL.map(|layer| dir.join(layer.relpath())))
                .chain([&dir.join("ATTRIBUTION.txt")])
                .map(|path| std::fs::read(path).unwrap())
                .collect()
        };
        let sources = PdfSources::Auto;
        let separate = outputs([
            export_starter_project(dir, true).unwrap(),
            export_ocad(dir, true).unwrap().map,
            export_pdf(dir, true, sources).unwrap(),
            export_candidates_pdf(dir, true, sources).unwrap(),
        ]);
        let documents = starter_documents(dir).unwrap();
        let shared = outputs([
            export_starter_project_from(dir, &documents, true).unwrap(),
            export_ocad_from(dir, &documents, true).unwrap().map,
            export_pdf_from(dir, &documents, true, sources).unwrap(),
            export_candidates_pdf_from(dir, &documents, true, sources).unwrap(),
        ]);
        assert_eq!(separate.len(), 4 + CandidateLayer::ALL.len() + 1);
        for (index, (one, other)) in separate.iter().zip(&shared).enumerate() {
            assert!(!one.is_empty(), "output {index}");
            assert!(one == other, "output {index} differs");
        }
    }

    /// freemapper writes exactly the kinds the contract says it writes, under the contract's names
    /// and at the contract's scales (ADR 0095). A kind added on one side only fails here.
    #[test]
    fn contract_kinds_are_the_kinds_of_the_suite() {
        let written: Vec<_> = freemapper_contract::MapKind::ALL
            .into_iter()
            .filter(|kind| kind.is_written_by_freemapper())
            .collect();
        let mut ours: Vec<_> = MapKind::ALL.into_iter().map(MapKind::contract).collect();
        ours.sort();
        let mut theirs = written.clone();
        theirs.sort();
        assert_eq!(ours, theirs);
        for kind in MapKind::ALL.into_iter() {
            assert_eq!(MapKind::from_name(kind.name()), Some(kind));
            // What serde writes into freemapper.toml is the contract's name.
            let written = serde_json::to_value(kind).unwrap();
            assert_eq!(written, kind.contract().name());
            assert_eq!(kind.allowed_scales(), kind.contract().drawing_scales());
            assert!(kind.allowed_scales().contains(&kind.default_scale()));
            for scale in kind.allowed_scales() {
                assert!(
                    kind.check_scale(*scale).is_ok(),
                    "{} 1:{scale}",
                    kind.name()
                );
            }
        }
        assert_eq!(MapKind::from_name("park"), None);
        assert_eq!(PROJECT_FILE_NAME, "freemapper.toml");
    }

    /// The fixtures of the suite contract in freemapper-core (crate `freemapper-contract`): the
    /// map kind a fixture is built from, and its name there.
    const CONTRACT_FIXTURES: [(MapKind, &str); 2] = [
        (MapKind::Schoolyard, "schoolyard-1000"),
        (MapKind::Sprint, "sprint-4000"),
    ];

    /// Map XML and sidecar text of an exported project of `kind`, as freemapper-print and
    /// freemapper-courseplan read them.
    fn contract_project(kind: MapKind) -> (String, String) {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = match kind {
            MapKind::Schoolyard => derived_school(&fetcher),
            MapKind::Sprint => sprint_with_ways(&fetcher),
            MapKind::Forest => {
                unreachable!("core has no contract fixture of this kind yet")
            }
        };
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.title = Some("Clara-Zetkin-Schule".to_string());
        project.save(dir.path()).unwrap();
        let map =
            std::fs::read_to_string(export_starter_project(dir.path(), false).unwrap()).unwrap();
        let sidecar = std::fs::read_to_string(dir.path().join(PROJECT_FILE_NAME)).unwrap();
        (map, sidecar)
    }

    /// The contract's reader takes kind, title, scale and CRS from a project file as written.
    #[test]
    fn contract_sidecar_reader_reads_a_written_project_file() {
        for (kind, name) in CONTRACT_FIXTURES {
            let (_map, sidecar) = contract_project(kind);
            let read = freemapper_contract::Sidecar::parse(&sidecar).unwrap();
            assert_eq!(read.map_kind.known(), Some(kind.contract()), "{name}");
            assert_eq!(read.scale_denominator, Some(kind.default_scale()), "{name}");
            assert_eq!(read.title(), Some("Clara-Zetkin-Schule"), "{name}");
            assert!(matches!(read.crs, Some(25832 | 25833)), "{name}");
        }
    }

    #[test]
    fn contract_output_breaks_no_rule() {
        for (kind, name) in CONTRACT_FIXTURES {
            let (map, sidecar) = contract_project(kind);
            let violations = freemapper_contract::check(&map, &sidecar).unwrap();
            assert!(violations.is_empty(), "{name}: {violations:#?}");
        }
    }

    #[test]
    fn contract_vocabulary_matches_the_fixture() {
        for (kind, name) in CONTRACT_FIXTURES {
            let (map, sidecar) = contract_project(kind);
            let written = freemapper_contract::Vocabulary::of(&map, &sidecar).unwrap();
            let agreed = freemapper_contract::fixture(name).unwrap().vocabulary();
            let differences = written.differences(&agreed);
            assert!(
                differences.is_empty(),
                "{name}: {differences:#?}\nA change to these words is a change to the suite \
                 contract: refresh the fixtures in freemapper-core first (core ADR 0018)."
            );
        }
    }

    /// Writes map, sidecar, vocabulary and census of every fixture into
    /// `$FREEMAPPER_CONTRACT_OUT/<name>/`. Run by hand when the contract changes:
    /// `FREEMAPPER_CONTRACT_OUT=<freemapper-core>/crates/freemapper-contract/fixtures/v1
    /// cargo test -p freemapper contract_write_fixtures -- --ignored`
    #[test]
    #[ignore = "writes the fixtures of freemapper-core; run by hand"]
    fn contract_write_fixtures() {
        let out = PathBuf::from(
            std::env::var_os("FREEMAPPER_CONTRACT_OUT")
                .expect("FREEMAPPER_CONTRACT_OUT names the folder fixtures/v1 in freemapper-core"),
        );
        for (kind, name) in CONTRACT_FIXTURES {
            let (map, sidecar) = contract_project(kind);
            let vocabulary = freemapper_contract::Vocabulary::of(&map, &sidecar).unwrap();
            let census = freemapper_contract::census(&map).unwrap();
            let dir = out.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("map.omap"), map).unwrap();
            std::fs::write(dir.join(PROJECT_FILE_NAME), sidecar).unwrap();
            std::fs::write(dir.join("vocabulary.toml"), vocabulary.to_toml()).unwrap();
            std::fs::write(dir.join("census.toml"), toml::to_string(&census).unwrap()).unwrap();
        }
    }

    fn record() -> AlkisRecord {
        AlkisRecord {
            datasets: Vec::new(),
            bbox: [0.0, 0.0, 1.0, 1.0],
            fetched: NaiveDate::from_ymd_opt(2026, 11, 15).unwrap(),
            latest_update: None,
            count: 1,
            regions: Vec::new(),
        }
    }

    #[test]
    fn layers_of_the_landscape_model_are_removed_as_such() {
        let previous: BTreeMap<String, AlkisRecord> = [
            ("dlm-bauwerk".to_string(), record()),
            ("dlm-turm".to_string(), record()),
        ]
        .into();
        assert_eq!(
            nas_family(&[], &previous).notes.removing,
            "progress-dlm-removing"
        );
        let alkis: BTreeMap<String, AlkisRecord> = [("bauwerke".to_string(), record())].into();
        assert_eq!(
            nas_family(&[], &alkis).notes.removing,
            "progress-nas-removing"
        );
    }

    /// Only the old combined kind `mtbo` is read as another one.
    #[test]
    fn an_unknown_map_kind_is_not_taken_for_the_old_mtbo_one() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let file = dir.path().join(PROJECT_FILE_NAME);
        let text = std::fs::read_to_string(&file).unwrap().replacen(
            "map_kind = \"schoolyard\"",
            "map_kind = \"bogus\"",
            1,
        );
        assert!(text.contains("bogus"), "{text}");
        std::fs::write(&file, text).unwrap();
        assert!(matches!(
            ProjectFile::load(dir.path()),
            Err(ProjectError::Toml(_))
        ));
    }

    #[test]
    fn the_ocad_export_counts_what_a_candidate_layer_leaves_out() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let mut documents = starter_documents(dir.path()).unwrap();
        let before = export::export_ocad_from(dir.path(), &documents, true).unwrap();
        let symbol_id = documents
            .candidates
            .symbol_set
            .id_for_code("505.1")
            .unwrap();
        let line = |coords| MapObject {
            symbol_id,
            kind: MapObjectKind::Path,
            coords,
            tags: Vec::new(),
        };
        // A line of no length, which OCAD cannot take, and a line with a part of no length.
        let flat = line(vec![MapCoord::new(0, 0), MapCoord::new(0, 0)]);
        let mut holed = vec![MapCoord::new(0, 0), MapCoord::new(5_000, 0)];
        holed[1].flags = crate::omap::coord::FLAG_HOLE;
        holed.extend([MapCoord::new(0, 2_000), MapCoord::new(0, 2_000)]);
        documents.candidates.parts[0]
            .objects
            .extend([flat, line(holed)]);
        let after = export::export_ocad_from(dir.path(), &documents, true).unwrap();
        assert_eq!(after.skipped, before.skipped + 1);
        assert_eq!(after.dropped_parts, before.dropped_parts + 1);
    }

    #[test]
    fn the_mtbo_training_map_warns_about_narrow_gaps_only_where_there_are_some() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = forest_with_ways(&fetcher, &[]);
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.sport = Sport::Mtbo;
        project.save(dir.path()).unwrap();
        let mut documents = starter_documents(dir.path()).unwrap();
        let set = documents.map.symbol_set.clone();
        let path = |code: &str, coords: Vec<MapCoord>| MapObject {
            symbol_id: set.id_for_code(code).unwrap(),
            kind: MapObjectKind::Path,
            coords,
            tags: Vec::new(),
        };
        let way = |y: i32| path("815", vec![MapCoord::new(0, y), MapCoord::new(15_000, y)]);
        let building = |from: i32| {
            path(
                "521",
                crate::omap::closed_ring(&[
                    (from, 9_000),
                    (from + 2_000, 9_000),
                    (from + 2_000, 11_000),
                    (from, 11_000),
                ]),
            )
        };
        let mut warnings = |objects: Vec<MapObject>| {
            documents.training.map = objects;
            documents.training.candidates = Vec::new();
            export::export_training_from(
                dir.path(),
                &documents,
                true,
                false,
                PdfSources::Auto,
                false,
            )
            .unwrap()
            .warnings
            .iter()
            .map(|note| note.id())
            .filter(|id| id.contains("training-mtbo"))
            .collect::<Vec<_>>()
        };
        assert_eq!(warnings(vec![way(0)]), Vec::<&str>::new());
        assert_eq!(
            warnings(vec![way(0), way(1_450), building(0), building(3_200)]),
            [
                "warning-training-mtbo-way-gaps",
                "warning-training-mtbo-building-gaps"
            ]
        );
    }

    /// A forest map draws no register trees, so only the other kinds read the stored ones.
    #[test]
    fn the_stored_trees_are_read_for_every_map_but_a_forest_one() {
        let fetcher = MapFetcher::default();
        let (dir, _cache_dir) = derived_school(&fetcher);
        let file = dir.path().join("data/trees/potsdam.geojson");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "no GeoJSON").unwrap();
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let record = AlkisRecord {
            bbox: [0.0, 0.0, 1e7, 1e7],
            fetched: "2026-11-08".parse().unwrap(),
            latest_update: None,
            count: 1,
            regions: Vec::new(),
            datasets: Vec::new(),
        };
        project.tree_layers.insert("potsdam".to_string(), record);
        project.save(dir.path()).unwrap();
        assert!(matches!(
            starter_documents(dir.path()),
            Err(ProjectError::StoredCandidates { .. })
        ));

        project.map_kind = MapKind::Forest;
        project.scale_denominator = MapKind::Forest.default_scale();
        project.save(dir.path()).unwrap();
        if let Err(error) = starter_documents(dir.path()) {
            panic!("{error}");
        }
    }

    #[test]
    fn own_templates_are_known_by_their_path() {
        for own in [
            "templates/orthophoto.jpg",
            "templates/orthophoto.jgw",
            "templates/Hillshade.PNG",
            "templates/slope.pgw",
            "templates/relief.png",
            "templates/ndsm.png",
            "templates/k5.png",
            "templates/candidates.omap",
            "templates/candidates-paths.omap",
            "templates/paper-frame.omap",
        ] {
            assert!(is_own_template(own), "{own}");
        }
        for other in [
            "park.omap",
            "slope.png",
            "templates/note.png",
            "templates/slope-2.png",
            "templates/candidates.gpx",
            "candidates-paths.omap",
        ] {
            assert!(!is_own_template(other), "{other}");
        }
    }

    #[test]
    fn a_file_is_backed_up_under_its_whole_name() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("track.gpx");
        for content in ["one", "two"] {
            std::fs::write(&file, content).unwrap();
            back_up_file(dir.path(), &file).unwrap();
        }
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert_eq!(read("track.gpx.bak"), "two");
        assert_eq!(read("track.gpx.bak.1"), "one");
    }
}
