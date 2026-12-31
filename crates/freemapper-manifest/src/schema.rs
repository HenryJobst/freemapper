// SPDX-License-Identifier: AGPL-3.0-or-later

//! The tables and keys of format 1 as the TOML parser reads them: every table refuses a key it
//! does not know, and every value keeps its place in the file for the findings of the
//! validator. Which keys belong to which `kind` is the validator's part.

use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Spanned;

pub(crate) type Text = Spanned<String>;
pub(crate) type Params = BTreeMap<String, Text>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Raw {
    /// Checked before this struct is read.
    #[serde(rename = "format")]
    pub _format: i64,
    pub adapter: RawAdapter,
    pub net: RawNet,
    pub boundary: RawBoundary,
    #[serde(default)]
    pub osm: RawOsm,
    pub attribution: RawAttribution,
    pub alkis: Option<RawAlkis>,
    pub orthophoto: Option<RawRaster>,
    pub terrain: Option<RawRaster>,
    pub surface: Option<RawRaster>,
    pub point_cloud: Option<RawPointCloud>,
    #[serde(default)]
    pub extra: RawExtra,
    #[serde(default)]
    pub permits: RawPermits,
    pub preview: Option<RawPreview>,
    pub auth: Option<RawAuth>,
    #[serde(default)]
    pub estimate: RawEstimate,
}

/// `[auth]`: where Basic credentials go and where they come from.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAuth {
    pub host: Text,
    pub user_env: Text,
    pub password_env: Text,
    pub products: Vec<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAdapter {
    pub id: Text,
    pub provider: Option<Text>,
    pub revision: Spanned<i64>,
    pub min_freemapper: Text,
    pub crs: Spanned<i64>,
    pub object_id_prefix: Option<Text>,
    pub names: RawNames,
    pub agency: Option<Text>,
    #[serde(default)]
    pub maintainers: Vec<Text>,
    pub last_verified: Option<Text>,
    pub licence_of_manifest: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawNames {
    pub en: Text,
    pub de: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawNet {
    pub hosts: Vec<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBoundary {
    pub file: Text,
    pub crs: Spanned<i64>,
    pub simplify_m: Option<Spanned<f64>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawOsm {
    #[serde(default)]
    pub extract: Vec<RawExtract>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawExtract {
    pub geofabrik: Text,
    pub megabytes: Spanned<f64>,
    pub label: Text,
    pub boundary: Option<Text>,
    pub cache_prefix: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAttribution {
    pub licence: Text,
    pub licence_text: Option<Text>,
    pub text: Text,
    pub year: Option<Text>,
    pub short: Option<Text>,
    pub note: Option<Text>,
}

/// `[alkis]`: the keys of both kinds.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawAlkis {
    pub kind: Text,
    pub crs: Option<Spanned<i64>>,
    pub name: Option<Text>,
    pub url: Option<Text>,
    pub buildings_type: Option<Text>,
    pub land_use_type: Option<Text>,
    pub square_bez: Option<Text>,
    pub sorted: Option<Spanned<bool>>,
    pub buildings: Option<Text>,
    pub land_use: Option<Text>,
    pub normalise: Option<Text>,
    pub fallback: Option<RawFallback>,
    pub stac: Option<Text>,
    pub collection: Option<Text>,
}

/// `[alkis.fallback]`: a WFS.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawFallback {
    pub kind: Option<Text>,
    pub name: Option<Text>,
    pub url: Text,
    pub buildings_type: Text,
    pub land_use_type: Text,
    pub square_bez: Option<Text>,
}

/// `[orthophoto]`, `[terrain]` and `[surface]`: the keys of all their kinds.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawRaster {
    pub kind: Option<Text>,
    pub backend: Option<Text>,
    pub label: Option<Text>,
    pub url: Option<Text>,
    pub layer: Option<Text>,
    pub coverage: Option<Text>,
    pub crs: Option<Spanned<i64>>,
    pub params: Option<Spanned<Params>>,
    pub endpoints: Option<Spanned<Params>>,
    pub max_px: Option<Spanned<i64>>,
    pub multipart: Option<Spanned<bool>>,
    pub envelope: Option<Spanned<Vec<f64>>>,
    pub max_m: Option<Spanned<f64>>,
    pub nodata: Option<Spanned<f64>>,
    pub date: Option<Spanned<RawDate>>,
    pub source_label: Option<Text>,
}

/// `[point_cloud]`: where the LAZ tiles of the vegetation come from.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPointCloud {
    pub kind: Text,
    pub url: Text,
    pub index_url: Option<Text>,
}

/// `date` of a raster table: the keys of all date kinds.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDate {
    pub kind: Option<Text>,
    pub url: Option<Text>,
    pub layer: Option<Text>,
    pub field: Option<Text>,
    pub format: Option<Text>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawExtra {
    #[serde(default)]
    pub nas: Vec<RawNas>,
    #[serde(default)]
    pub trees: Vec<RawTrees>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawNas {
    pub name: Text,
    pub url: Text,
    pub crs: Option<Spanned<i64>>,
    pub max_count: Spanned<i64>,
    pub max_bytes: Spanned<i64>,
    pub layers: Option<Vec<Text>>,
    pub namespaces: Option<Text>,
    pub model: Option<Text>,
    pub schema: Option<Text>,
    pub type_name: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTrees {
    pub id: Text,
    pub name: Text,
    pub crs: Option<Spanned<i64>>,
    pub envelope: Spanned<Vec<f64>>,
    pub format: Text,
    pub geo_field: Option<Text>,
    pub x_field: Option<Text>,
    pub type_name: Option<Text>,
    pub output_format: Option<Text>,
    pub y_field: Option<Text>,
    pub separator: Option<Text>,
    pub endpoints: Vec<Text>,
    pub fields: RawTreeFields,
    #[serde(default)]
    pub skipped_kinds: Vec<Text>,
    pub attribution: Text,
    pub max_bytes: Spanned<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTreeFields {
    pub kind: Text,
    pub id: Text,
    pub date: Option<Text>,
    pub species: Option<Text>,
    pub crown: Option<Text>,
    pub gone: Option<Text>,
}

/// `[permits]`: the sources of the permit notes the adapter declares.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPermits {
    #[serde(default)]
    pub wfs: Vec<RawPermitWfs>,
    /// `[[permits.shapefile]]`: the same keys, but a zip instead of a service.
    #[serde(default)]
    pub shapefile: Vec<RawPermitWfs>,
    /// `[[permits.geojson]]`: the same keys, but one GeoJSON file for the state instead of a
    /// service.
    #[serde(default)]
    pub geojson: Vec<RawPermitWfs>,
    /// `[[permits.arcgis]]`: an ArcGIS REST map service; a layer's `type_name` is its number.
    #[serde(default)]
    pub arcgis: Vec<RawPermitWfs>,
    /// `[[permits.getfeatureinfo]]`: a WMS asked at points; every layer names its service.
    #[serde(default)]
    pub getfeatureinfo: Vec<RawPermitWfs>,
}

/// `[[permits.wfs]]`: a WFS service read by a table of its layers.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPermitWfs {
    pub key: Text,
    pub label: RawWording,
    pub what: RawWording,
    pub credit: Text,
    pub gaps: Option<RawWording>,
    pub sections: Vec<Text>,
    pub url: Option<Text>,
    pub output_format: Option<Text>,
    /// A shapefile's CRS.
    pub crs: Option<Spanned<i64>>,
    pub gml: Option<Spanned<bool>>,
    pub feature_info: Option<Spanned<bool>>,
    pub native_crs: Option<Spanned<i64>>,
    pub offices: Option<Text>,
    pub note: Option<Text>,
    pub layers: Vec<RawPermitLayer>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawWording {
    pub en: Text,
    pub de: Text,
}

/// `[[permits.wfs.layers]]`: the keys of all readings.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPermitLayer {
    pub key: Text,
    pub type_name: Option<Text>,
    pub reading: Text,
    pub name: Option<Text>,
    pub zone: Option<Text>,
    pub citation: Option<Text>,
    pub planned_attribute: Option<Text>,
    pub planned_value: Option<Text>,
    pub function: Option<Text>,
    pub administration: Option<Text>,
    pub prefix: Option<Text>,
    pub office: Option<Text>,
    pub owner: Option<Text>,
    pub object: Option<Text>,
    pub only_attribute: Option<Text>,
    pub only_values: Option<Vec<Text>>,
    pub monument: Option<Text>,
    pub kind_from: Option<Text>,
    pub link_attribute: Option<Text>,
    pub link_prefix: Option<Text>,
    pub administration_attribute: Option<Text>,
    pub fallback: Option<Text>,
    pub district_attribute: Option<Text>,
    pub districts: Option<Vec<Text>>,
    pub unit_attribute: Option<Text>,
    pub unit_prefix: Option<Text>,
    pub authority: Option<Text>,
    pub planned_label: Option<Text>,
    pub name_form: Option<Text>,
    pub dedication: Option<Text>,
    pub owner_attribute: Option<Text>,
    pub owners: Option<Vec<Text>>,
    pub point_names: Option<Vec<Text>>,
    pub office_unless: Option<Text>,
    pub office_exceptions: Option<Vec<RawOfficeException>>,
    pub office_renames: Option<Vec<RawOfficeRename>>,
    pub office_after: Option<Text>,
    pub unit_after: Option<Text>,
    /// A source asked at points: the WMS, its layers and whether they do not overlap.
    pub url: Option<Text>,
    pub wms_layers: Option<Text>,
    pub one: Option<Spanned<bool>>,
    pub code_attribute: Option<Text>,
    pub codes: Option<Vec<RawCode>>,
    pub water_prefix: Option<Text>,
    pub water_length: Option<Spanned<i64>>,
    pub zone_after: Option<Text>,
}

/// A code of a forest function.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawCode {
    pub code: Text,
    pub function: Text,
    pub label: Option<Text>,
}

/// A start of a forest office's name and the name it stands for.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawOfficeRename {
    pub starts_with: Text,
    pub name: Text,
}

/// A name of a forest office and the prefix it gets instead of the usual one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawOfficeException {
    pub name: Text,
    pub prefix: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawPreview {
    pub wms: Text,
    pub layer: Text,
    pub format: Text,
    pub params: Option<Spanned<Params>>,
    pub attribution: Text,
    pub agency: Text,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawEstimate {
    pub orthophoto_mb_per_km2: Option<Spanned<f64>>,
    pub terrain_mb_per_km2: Option<Spanned<f64>>,
    pub surface_mb_per_km2: Option<Spanned<f64>>,
}
