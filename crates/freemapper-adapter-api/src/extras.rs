// SPDX-License-Identifier: AGPL-3.0-or-later

//! Extra sources a region may have beside rasters and ALKIS vereinfacht: a full ALKIS (NAS)
//! service and the tree cadastres of its cities, which an adapter names as data (the readers are
//! in `freemapper-sources`), and sets of layers an adapter fetches with code of its own
//! ([`ExtraSet`]).

use crate::geometry::RegionBox;
use std::borrow::Cow;
use std::path::Path;

use freemapper_contract::MapKind;
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use serde_json::Value;

use crate::error::FetchError;
use crate::fetch::Fetcher;
use crate::records::AdapterId;

/// A set of extra layers an adapter fetches with code of its own, such as the registers and
/// surveys of a city. The set says which layers there are and fetches them; the engine stores
/// them one file per layer under `data/<key>/`, keeps the file of a layer that could not be
/// fetched while it covers the area, removes what is no longer used and reads the layers back
/// for the rules that draw from them.
pub trait ExtraSet: Send + Sync {
    /// What the engine needs to store the layers and to report on them.
    fn info(&self) -> &ExtraSetInfo;

    /// The layers a map of `kind` uses, in the order they are fetched and read.
    fn layers(&self, kind: MapKind) -> Vec<ExtraLayerInfo>;

    /// Whether `key` is a layer of the set, for any map kind. The engine touches a file only
    /// under such a key.
    fn has(&self, key: &str) -> bool;

    /// The layers of `kind` for `region_bbox` (EPSG:25833), in the order of [`Self::layers`]. A
    /// layer that fails does not stop the others.
    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        region_bbox: &RegionBox,
        kind: MapKind,
    ) -> Vec<FetchedExtra>;

    /// How the engine draws the layers of the set; `None`: they are stored and drawn by nobody
    /// (Berlin's set, which the engine still draws by name, ADR 0149).
    fn drawing(&self) -> Option<&SetDrawing> {
        None
    }
}

/// A set's tagging of one feature of a stored layer: `(layer, feature)` → tags.
pub type FeatureTags = fn(&str, &Value) -> Vec<(String, String)>;

/// How the engine draws the layers of a set that brings its rules (ADR 0149).
#[derive(Debug, Clone)]
pub struct SetDrawing {
    /// The candidate rules, in the syntax of the engine's rule files. Their conditions name the
    /// tags `<tag_prefix>:<property>` of a feature and `<tag_prefix>:layer` (the layer's file).
    pub rules: &'static str,
    /// The prefix of the tags of the features, such as `hamburg`.
    pub tag_prefix: &'static str,
    /// The prefix of the source of the set's objects (`<prefix>/<layer>`); usually the set key.
    pub source_prefix: &'static str,
    /// The start of the id of a feature of the set: `<id_prefix>/<layer>/<feature id>`, which is
    /// the source id of an object whose feature has none of its own.
    pub id_prefix: &'static str,
    /// How the objects of the set rank in the duplicate step.
    pub rank: SetRank,
    /// The rank of the layers whose rank differs from `rank`: a file, or a prefix ending in `*`.
    pub layer_ranks: &'static [(&'static str, SetRank)],
    /// The layers named in the credit line when they drew objects: the file and its name there.
    pub credited_layers: &'static [(&'static str, &'static str)],
    /// Which of the set's points beat which others at the same place, in order; a point dropped
    /// by an earlier entry wins nothing later. The engine's own entries (the full ALKIS) follow.
    pub point_dedups: &'static [PointDedup],
    /// The tags of the set's features its candidates keep besides `<tag_prefix>:layer`, for the
    /// mapper (Berlin's survey codes).
    pub kept_tags: &'static [&'static str],
    /// The kind of control site (ADR 0074) a 531 point of a layer is: `(layer, kind)`. A feature
    /// may also name its kind in the property [`CONTROL_PROPERTY`].
    pub control_kinds: &'static [(&'static str, &'static str)],
    /// `(tag key, value)` of the set's fountain points, which stand in the basin the water draws.
    pub fountain_tags: &'static [(&'static str, &'static str)],
    /// `(tag key, value)` of the set's paved areas (501.5) that may win over a duplicate, such as
    /// surveyed bridge decks.
    pub winning_areas: &'static [(&'static str, &'static str)],
    /// `(tag key, value)` of the set's lines that give a point at the middle of their extent too,
    /// tagged `<tag_prefix>:point=middle`, for the rules that want a point (Berlin's surveyed
    /// benches, which are lines and control sites on a sprint map).
    pub line_middles: &'static [(&'static str, &'static str)],
    /// The layers whose lines lose their notches: small detours that leave the line and come
    /// back, such as a kerb run around a tree pit (Berlin's surveyed kerbs).
    pub notch_free_layers: &'static [&'static str],
    /// `(tag key, value)` of the set's roofs (522) that give way to a canopy of the cadastre they
    /// lie under, such as surveyed bus shelters.
    pub canopy_yielding: &'static [(&'static str, &'static str)],
    /// The areas of the set that are canopies (522 map objects, cut at the buildings like the
    /// canopies of the cadastre).
    pub canopy_areas: &'static [LayerKinds],
    /// The stair areas of the set that rank with the cadastre: a stair of the survey or of
    /// another set that lies on one gives way to it.
    pub cadastre_stairs: &'static [LayerKinds],
    /// The step edges of the set (lines across a flight of steps); parallel neighbours make a
    /// stair.
    pub step_edges: &'static [LayerKinds],
    /// The areas besides the buildings that a flat stair at them faces (monuments).
    pub facades: &'static [LayerKinds],
    /// The surveyed stairs of the set, tagged with their own date; they give way to the stairs
    /// of the cadastre.
    pub survey_stairs: &'static [LayerKinds],
    /// The surveyed areas cut out of the paved areas of the cadastre (green strips); 401
    /// candidates where no paving stays.
    pub paving_cuts: &'static [LayerKinds],
    /// The surveyed paved areas of the set: 501.5 candidates outside the traffic parcels of the
    /// cadastre.
    pub surveyed_paving: &'static [LayerKinds],
    /// `(tag key, value)` of the surveyed paving that is carriageway (hidden 501.11 candidates
    /// inside the street parcels, drawn on the training map).
    pub carriageway_tags: &'static [(&'static str, &'static str)],
    /// The layer name under which the set's rules get the building parts of the stored
    /// buildings (`Bauteil` with a `bauart`: passages, arcades).
    pub building_parts: Option<&'static str>,
    /// The set's layer that dates the stored buildings.
    pub footprint_dates: Option<FootprintDates>,
    /// The layers whose areas are stairs; the engine draws them as stairs, walking direction
    /// from the terrain, and lets a stair of the cadastre at the same place win.
    pub stair_layers: &'static [&'static str],
    /// The layers whose objects stay candidates on the base map whatever the content profile;
    /// the training map takes them, as it takes every candidate.
    pub candidate_layers: &'static [&'static str],
    /// The set's own tags of a feature of a stored layer (`layer`, `feature`); without one a
    /// feature gets `<tag_prefix>:layer` and `<tag_prefix>:<property>` for each text and number
    /// property.
    pub feature_tags: Option<FeatureTags>,
    /// Whether the engine fetches, records and draws the set through this drawing. `false`: the
    /// engine still draws the set by its own code and only reads these data (Berlin, until it
    /// moves onto the sets, docs/superpowers/specs/2026-11-15-berlin-onto-sets-design.md).
    pub generic: bool,
}

impl SetDrawing {
    /// The rank of the objects of the layer stored as `file`.
    pub fn rank_of(&self, file: &str) -> SetRank {
        self.layer_ranks
            .iter()
            .find(|(pattern, _)| match pattern.strip_suffix('*') {
                Some(prefix) => file.starts_with(prefix),
                None => file == *pattern,
            })
            .map_or(self.rank, |(_, rank)| *rank)
    }
}

/// How close two points must be to count as one object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DedupDistance {
    /// Ground metres.
    Metres(f64),
    /// Millimetres on paper, as what the printed map shows twice, but at least `at_least_m`
    /// ground metres: the positional error of the sources does not shrink with the scale.
    Paper { mm: f64, at_least_m: f64 },
}

/// A layer of a set that dates the stored buildings: `join` sets the date (`aktualit`) of each of
/// the buildings (first) from the layer's features (second).
#[derive(Debug, Clone)]
pub struct FootprintDates {
    /// The layer's stored file name.
    pub layer: &'static str,
    pub join: fn(&mut [Value], &[Value]),
}

/// The features of one layer of a set whose `field` holds one of `kinds`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerKinds {
    /// The layer's stored file name.
    pub layer: &'static str,
    /// The property that names the kind.
    pub field: &'static str,
    pub kinds: &'static [&'static str],
}

/// One kind of winning point of a set and the points that give way to it.
#[derive(Debug, Clone, PartialEq)]
pub struct PointDedup {
    /// `(tag key, value)` of the winners: a `freemapper:source` or a tag of the set's features
    /// (a value ending in `*` is a prefix).
    pub winner: (&'static str, &'static str),
    /// The symbol a winner must have; `None`: any.
    pub winner_code: Option<&'static str>,
    /// `(tag key, value, distance)` of the losers: an OSM rule (`freemapper:osm`, one of its
    /// `; `-separated parts; a value ending in `*` is a prefix) or a tag of the set's features.
    pub losers: &'static [(&'static str, &'static str, DedupDistance)],
}

/// The rank of a set's objects among the sources of the same object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetRank {
    /// A landscape model that ranks below OpenStreetMap, as the ATKIS Basis-DLM does (ADR 0135):
    /// its objects stay candidates under `balanced` and go where a higher rank has the same
    /// object (BDOT10k roads, ADR 0187).
    Landscape,
    /// A street survey, as Berlin's Straßenbefahrung.
    Survey,
    /// A cadastre.
    Cadastre,
    /// A register, such as a tree cadastre.
    Register,
}

/// The tag of a feature of a set that makes its 531 point a control site of this kind
/// (`bench`, `bollard`, `street_lamp`); the adapter writes it as the property `control`.
pub const CONTROL_PROPERTY: &str = "control";

/// The facts of an [`ExtraSet`].
#[derive(Debug, Clone, PartialEq)]
pub struct ExtraSetInfo {
    /// The key of the set; its layers are stored in the folder `data/<key>` of a project.
    pub key: &'static str,
    /// The CRS the features of the stored layers are in.
    pub crs: Crs,
    /// The field of the project file that older versions kept the set's records in; the engine
    /// reads and writes them there, so older and newer project files stay alike (Berlin:
    /// `berlin_layers`). `None`: they are under `extra_sets.<key>`.
    pub legacy_field: Option<&'static str>,
    pub notes: ExtraNotes,
    pub estimate: ExtraEstimate,
}

/// The message ids of a set. The messages about one layer
/// name it as `file`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraNotes {
    /// The catalog that holds the messages.
    pub catalog: crate::note::Messages,
    /// Offline, the area is in reach of the set, and nothing is stored.
    pub none_stored: &'static str,
    /// The area left the reach of the set and the stored layers go.
    pub removing: &'static str,
    pub download: &'static str,
    /// A layer was stored: `count` and `file`.
    pub features: &'static str,
    /// A layer failed and its stored file stays: `file` and `detail`.
    pub kept: &'static str,
    /// A layer failed and nothing of it is stored: `file` and `detail`.
    pub dropped: &'static str,
}

/// The item of a set in the download estimate.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtraEstimate {
    pub what: &'static str,
    pub megabytes_per_km2: f64,
}

/// One layer of an [`ExtraSet`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraLayerInfo {
    /// The name of the stored file without its extension.
    pub key: &'static str,
}

/// One layer as fetched; an empty list is a layer without objects in the area.
#[derive(Debug)]
pub struct FetchedExtra {
    pub key: &'static str,
    /// The features in the CRS of the set, or why the layer could not be fetched.
    pub features: Result<Vec<Value>, FetchError>,
}

/// A raster template an adapter fetches with code of its own: an image to lay under the map
/// while it is drawn, such as the official map of a city. The engine keeps it as
/// `templates/<key>.png` with its world file, fetches it for an area the region of the adapter
/// touches, keeps it while it covers the area and removes it otherwise. A template never fails
/// a fetch.
pub trait RasterTemplate: Send + Sync {
    fn info(&self) -> &RasterTemplateInfo;

    /// Writes the template over `bbox` (the map area with its buffer, in the CRS of the map)
    /// as the PNG `out` with its world file (`.pgw`) beside it, both below `root`, on the
    /// template grid of `bbox`.
    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &BoundingBox,
        root: &Path,
        out: &Path,
    ) -> Result<(), FetchError>;
}

/// The facts of a [`RasterTemplate`].
#[derive(Debug, Clone, PartialEq)]
pub struct RasterTemplateInfo {
    /// The key of the template; its file is `templates/<key>.png`.
    pub key: &'static str,
    /// The CRS the template is served in: a map in another CRS gets none.
    pub crs: Crs,
    /// The date of the dataset, recorded with the template, and what the record calls it.
    pub dataset_date: &'static str,
    pub dataset_label: &'static str,
    pub notes: TemplateNotes,
    pub estimate: ExtraEstimate,
}

/// The message ids of a template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateNotes {
    /// The catalog that holds the messages.
    pub catalog: crate::note::Messages,
    /// The stored template still covers the area.
    pub unchanged: &'static str,
    pub download: &'static str,
    /// The template could not be fetched: `detail`.
    pub unavailable: &'static str,
}

/// The AAA model a NAS service serves. The answers have one schema; what differs is what the
/// objects are worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NasModel {
    /// The cadastre (ALKIS): surveyed, to the decimetre.
    Alkis,
    /// The landscape model (ATKIS Basis-DLM): made for 1:25 000, to about 3 m (ADR 0135).
    BasisDlm,
}

impl NasModel {
    /// The files of the layers of the landscape model start with this.
    pub const DLM_PREFIX: &'static str = "dlm-";

    /// The model of the layer stored as `file`.
    pub fn of_layer(file: &str) -> Self {
        if file.starts_with(Self::DLM_PREFIX) {
            Self::BasisDlm
        } else {
            Self::Alkis
        }
    }
}

/// How a service writes its answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NasSchema {
    /// NAS: the AAA schema, the AdV types as elements (`AX_Turm`).
    Nas,
    /// The AdV Shape schema of the landscape model (Rhineland-Palatinate, ADR 0147): one type per
    /// theme and geometry (`Relief_REL01_P`), the AdV type in `objart_txt`, the codes under short
    /// names (`bwf` for `bauwerksfunktion`).
    Shape,
    /// The forest road network of a state forest administration as GeoJSON (Saarland, ADR 0155):
    /// one feature type, asked with `OUTPUTFORMAT=GEOJSON`, whose road class decides the AdV
    /// type and the codes the rules read. Only with the model `basis-dlm`, and the service names
    /// the feature type ([`NasService::type_name`]).
    ForestRoads,
}

/// A NAS WFS of one state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NasService {
    /// For messages, e.g. "LGB ALKIS (NAS)".
    pub name: Cow<'static, str>,
    pub url: Cow<'static, str>,
    /// The adapter of the state the service covers; it is asked only for areas that touch it.
    pub region: AdapterId,
    /// The CRS asked for and answered in.
    pub crs: Crs,
    /// Features per GetFeature (`COUNT`); the service has no paging.
    pub max_count: usize,
    /// The largest answer read; a larger one is stopped and asked again in quadrants.
    pub max_bytes: u64,
    /// The files of the NAS layers the service serves; `None`: all of them. A type the state
    /// does not serve answers an exception report, which would warn on every fetch.
    pub layers: Option<Cow<'static, [Cow<'static, str>]>>,
    /// The `NAMESPACES` parameter, for a server that wants the `adv` prefix declared.
    pub namespaces: Option<Cow<'static, str>>,
    /// The model the service serves; it is asked only for the layers of that model.
    pub model: NasModel,
    /// How its answers are written.
    pub schema: NasSchema,
    /// The one feature type of a service whose schema has no table of types
    /// ([`NasSchema::ForestRoads`]); `None` otherwise.
    pub type_name: Option<Cow<'static, str>>,
}

impl NasService {
    /// Whether the service serves the layer stored as `file`: a layer of its model, and one of
    /// its list where it has one.
    pub fn serves(&self, file: &str) -> bool {
        NasModel::of_layer(file) == self.model
            && self
                .layers
                .as_ref()
                .is_none_or(|files| files.iter().any(|served| served == file))
    }

    /// The GetFeature of `type_name` features in `bbox` (in [`NasService::crs`]), rounded
    /// outward, with `COUNT` = [`NasService::max_count`].
    pub fn get_feature_url(&self, type_name: &str, bbox: &BoundingBox) -> String {
        let epsg = self.crs.epsg();
        format!(
            "{}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}\
             &SRSNAME=urn:ogc:def:crs:EPSG::{epsg}&BBOX={},{},{},{},urn:ogc:def:crs:EPSG::{epsg}\
             &COUNT={}{}{}",
            self.url,
            bbox.min_e.floor(),
            bbox.min_n.floor(),
            bbox.max_e.ceil(),
            bbox.max_n.ceil(),
            self.max_count,
            self.namespaces
                .as_deref()
                .map(|n| format!("&NAMESPACES={n}"))
                .unwrap_or_default(),
            match self.schema {
                NasSchema::ForestRoads => "&OUTPUTFORMAT=GEOJSON",
                NasSchema::Nas | NasSchema::Shape => "",
            }
        )
    }
}

/// How a dataset is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeFormat {
    /// An OpenDataSoft `exports/geojson` endpoint, asked with `where=in_bbox(<geo_field>, …)` in
    /// WGS84 (no paging). The geometry is WGS84 too.
    OdsGeoJsonExport { geo_field: Cow<'static, str> },
    /// The items of an OGC API Features collection, asked with `bbox=<lon,lat,lon,lat>` in CRS84
    /// and up to 10 000 per page; further pages are the `next` links. The geometry is CRS84 too,
    /// a Point or a MultiPoint of one point (Hamburg, ADR 0065).
    OgcApiItems,
    /// One CSV file for the whole city, read whole and cut to the area (Lübeck, ADR 0065): a
    /// header row, `separator` between the values, no quoting, the position in the columns
    /// `x_field` and `y_field` in the CRS of the dataset, decimal commas or points.
    Csv {
        x_field: Cow<'static, str>,
        y_field: Cow<'static, str>,
        separator: char,
    },
    /// A WFS asked for `type_name` in the box of the area (in the CRS of the dataset) with
    /// `OUTPUTFORMAT=<output_format>` and up to 100 000 features (Leipzig, Kiel, ADR 0065). The
    /// answer is GeoJSON in the CRS its `crs` member names, or in lon/lat without one; an answer
    /// cut at the cap is refused.
    WfsGeoJson {
        type_name: Cow<'static, str>,
        output_format: Cow<'static, str>,
    },
}

impl TreeFormat {
    /// Features per page of [`TreeFormat::OgcApiItems`].
    pub const OGC_API_LIMIT: usize = 10_000;
    /// Features of one request of [`TreeFormat::WfsGeoJson`].
    pub const WFS_LIMIT: usize = 100_000;
}

/// The field names of a dataset (properties of the served features).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeFields {
    /// The kind of the point (`Laubbaum`, `Baumstumpf`).
    pub kind: Cow<'static, str>,
    /// The tree's number, the `freemapper:source_id`.
    pub id: Cow<'static, str>,
    /// The survey date (`2009-06-10T00:00:00+00:00`); some cadastres have none.
    pub date: Option<Cow<'static, str>>,
    pub species: Option<Cow<'static, str>>,
    /// The crown diameter in metres.
    pub crown: Option<Cow<'static, str>>,
    /// A field with a value for a tree that is gone, such as the date it was felled; such a
    /// tree is left out.
    pub gone: Option<Cow<'static, str>>,
}

/// One city's tree cadastre.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeDataset {
    /// The file name under `data/trees/` and the `freemapper:source` suffix (`trees/<id>`).
    pub id: Cow<'static, str>,
    /// For messages.
    pub name: Cow<'static, str>,
    /// The adapter of the state the city lies in; the dataset is asked only for areas that
    /// touch it.
    pub region: AdapterId,
    /// The CRS of `envelope`.
    pub crs: Crs,
    /// The data extent rounded outward: an area outside asks for nothing.
    pub envelope: BoundingBox,
    pub format: TreeFormat,
    /// The endpoints, whose points are merged (Potsdam serves 283 772 points in three datasets).
    pub endpoints: Cow<'static, [Cow<'static, str>]>,
    pub fields: TreeFields,
    /// Kinds that are no tree and are not stored.
    pub skipped_kinds: Cow<'static, [Cow<'static, str>]>,
    /// The line for the attribution once a tree of the dataset is drawn.
    pub attribution: Cow<'static, str>,
    /// The largest answer of one endpoint (bytes); a larger one fails the dataset.
    pub max_bytes: u64,
}

/// The request grows the area by this much (ground metres): a tree on its edge is in.
const REQUEST_MARGIN_M: f64 = 1.0;

/// The WGS84 envelope (lat_min, lon_min, lat_max, lon_max) of `region` grown by
/// [`REQUEST_MARGIN_M`], from points along its outline (the edges bend in WGS84).
fn wgs84_bbox(region: &RegionBox) -> Option<(f64, f64, f64, f64)> {
    const STEPS: u32 = 8;
    let frame = region.frame().crs();
    let bbox = region.get().buffered(REQUEST_MARGIN_M);
    let mut out: Option<(f64, f64, f64, f64)> = None;
    for i in 0..=STEPS {
        let t = f64::from(i) / f64::from(STEPS);
        let e = bbox.min_e + t * (bbox.max_e - bbox.min_e);
        let n = bbox.min_n + t * (bbox.max_n - bbox.min_n);
        for (easting, northing) in [
            (e, bbox.min_n),
            (e, bbox.max_n),
            (bbox.min_e, n),
            (bbox.max_e, n),
        ] {
            let p = frame.inverse(ProjectedPoint { easting, northing })?;
            out = Some(match out {
                None => (p.lat, p.lon, p.lat, p.lon),
                Some((a, b, c, d)) => (a.min(p.lat), b.min(p.lon), c.max(p.lat), d.max(p.lon)),
            });
        }
    }
    out
}

impl TreeDataset {
    /// The request for `endpoint` for the points in `region_bbox` (EPSG:25833, grown by 1 m).
    /// The box is asked as `lat_min,lon_min,lat_max,lon_max`. `None` for an area no position
    /// projects to.
    pub fn url(&self, endpoint: &str, region_bbox: &RegionBox) -> Option<String> {
        match &self.format {
            TreeFormat::Csv { .. } => return Some(endpoint.to_string()),
            TreeFormat::WfsGeoJson {
                type_name,
                output_format,
            } => {
                let bbox = crate::alkis::bbox_in(
                    &region_bbox.get().buffered(REQUEST_MARGIN_M),
                    region_bbox.frame().crs(),
                    self.crs,
                );
                let epsg = self.crs.epsg();
                let joint = if endpoint.contains('?') { '&' } else { '?' };
                return Some(format!(
                    "{endpoint}{joint}SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature\
                     &TYPENAMES={type_name}&SRSNAME=urn:ogc:def:crs:EPSG::{epsg}\
                     &BBOX={},{},{},{},urn:ogc:def:crs:EPSG::{epsg}&COUNT={}\
                     &OUTPUTFORMAT={output_format}",
                    bbox.min_e.floor(),
                    bbox.min_n.floor(),
                    bbox.max_e.ceil(),
                    bbox.max_n.ceil(),
                    TreeFormat::WFS_LIMIT
                ));
            }
            _ => {}
        }
        let (lat_min, lon_min, lat_max, lon_max) = wgs84_bbox(region_bbox)?;
        Some(match &self.format {
            TreeFormat::Csv { .. } | TreeFormat::WfsGeoJson { .. } => endpoint.to_string(),
            TreeFormat::OdsGeoJsonExport { geo_field } => format!(
                "{endpoint}?where=in_bbox({geo_field},{lat_min:.6},{lon_min:.6},{lat_max:.6},{lon_max:.6})"
            ),
            TreeFormat::OgcApiItems => format!(
                "{endpoint}?bbox={lon_min:.6},{lat_min:.6},{lon_max:.6},{lat_max:.6}&limit={}&f=json",
                TreeFormat::OGC_API_LIMIT
            ),
        })
    }
}
