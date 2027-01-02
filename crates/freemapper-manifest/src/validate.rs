// SPDX-License-Identifier: AGPL-3.0-or-later

//! The validator: from the tables as parsed to a checked [`Manifest`], or to the findings.
//!
//! Every value is checked against a closed list, a range or a pattern, and every URL against
//! the policy and the declared hosts. The validator goes on after a finding, so one run names
//! all of them.

use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::extras::{NasModel, NasSchema, TreeFormat};
use freemapper_adapter_api::permits::{
    DeclaredCode, DeclaredLayer, DeclaredOfficeRules, DeclaredQuery, DeclaredReading,
    DeclaredWaterCodes, DeclaredWfs, DeclaredWording, DistrictOffices, ForestFunctionKind,
    PermitSection, ProtectedObjectKind,
};
use freemapper_adapter_api::policy;
use freemapper_adapter_api::rasters::RasterConfig;
use freemapper_georef::crs::Crs;
use freemapper_sources::nas::NAS_LAYERS;
use toml::Spanned;

use crate::error::ManifestError;
use crate::model::{
    Adapter, Alkis, Attribution, Auth, Boundary, BoundaryCrs, DateFormat, DateSource, Estimate,
    HeightModel, Licence, Manifest, Names, Nas, Normalise, Orthophoto, OsmExtract, PointCloud,
    PointCloudKind, Preview, TreeFields, Trees, Version, Wfs,
};
use crate::schema::{
    Params, Raw, RawAdapter, RawAlkis, RawAttribution, RawAuth, RawBoundary, RawCode, RawDate,
    RawEstimate, RawExtract, RawNas, RawPermitLayer, RawPermitWfs, RawPointCloud, RawPreview,
    RawRaster, RawTrees, RawWording, Text,
};
use crate::{FORMAT, MANIFEST_FILE, MAX_MANIFEST_BYTES, MAX_URLS};

/// The largest answer a manifest may allow one request, in bytes: the cap of the NAS reader.
pub const MAX_ANSWER_BYTES: i64 = 256 * 1024 * 1024;

/// The request parameters a service table may not set: the readers set them.
const RESERVED_PARAMS: [&str; 14] = [
    "service",
    "version",
    "request",
    "layers",
    "styles",
    "crs",
    "srs",
    "bbox",
    "width",
    "height",
    "format",
    "coverageid",
    "subset",
    "query_layers",
];

pub(crate) fn parse(text: &str, folder: &Path) -> Result<Manifest, Vec<ManifestError>> {
    let path = folder.join(MANIFEST_FILE);
    if text.len() > MAX_MANIFEST_BYTES {
        return Err(vec![ManifestError {
            code: "manifest.too-large",
            path,
            line: 0,
            key: String::new(),
            message: format!(
                "the manifest has {} bytes; a manifest has at most {MAX_MANIFEST_BYTES}",
                text.len()
            ),
        }]);
    }
    // Editors on Windows write a byte order mark; it is no part of the text.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut check = Check {
        text,
        path,
        findings: Vec::new(),
        hosts: None,
        urls: 0,
    };
    let table: toml::Table = match toml::from_str(text) {
        Ok(table) => table,
        Err(error) => return Err(vec![check.of_parser(&error)]),
    };
    if let Err(message) = format_of(&table) {
        let line = text
            .lines()
            .position(|line| line.trim_start().starts_with("format"))
            .map_or(0, |index| index + 1);
        return Err(vec![check.finding(
            "manifest.format",
            line,
            "format",
            message,
        )]);
    }
    let raw: Raw = match toml::from_str(text) {
        Ok(raw) => raw,
        Err(error) => return Err(vec![check.of_parser(&error)]),
    };
    let manifest = check.manifest(&raw, folder);
    let mut findings = check.findings;
    // In the order of the file; findings without a place first.
    findings.sort_by_key(|finding| finding.line);
    match manifest {
        Some(manifest) if findings.is_empty() => Ok(manifest),
        _ => Err(findings),
    }
}

/// Whether the file says a format this program reads.
fn format_of(table: &toml::Table) -> Result<(), String> {
    match table.get("format") {
        Some(toml::Value::Integer(FORMAT)) => Ok(()),
        Some(toml::Value::Integer(other)) => Err(format!(
            "this freemapper reads format {FORMAT}, not format {other}"
        )),
        Some(_) => Err(format!("`format` is the number {FORMAT}")),
        None => Err(format!(
            "the manifest does not start with `format = {FORMAT}`"
        )),
    }
}

fn is_id(text: &str) -> bool {
    let bytes = text.as_bytes();
    (2..=32).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// A lower-case name with hyphens: of a backend, a cache file, a tree cadastre, a label.
fn is_slug(text: &str, max: usize) -> bool {
    let bytes = text.as_bytes();
    (1..=max).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// The raster backends whose `[orthophoto]` may state the address of the WMS they ask (issue
/// #273): `url`, `layer` and `max_px`. The code of the backend keeps everything else.
pub const TAKES_ADDRESSES: [&str; 11] = [
    "geosn",
    "hvbg",
    "lvermgeo-rp",
    "lgl-bw",
    "lvermgeo-sh",
    "lvgl",
    "geobasis-nrw",
    "ldbv",
    "lgln",
    "lgv",
    "tlbg",
];

/// The raster backends whose `[orthophoto]` states more addresses (`endpoints`), with the names
/// each asks for (issue #273). The code of the backend keeps what it does with them.
pub const TAKES_ENDPOINTS: [(&str, &[&str]); 15] = [
    ("lgv", &["metadata", "dgm1", "bdom"]),
    ("geobasis-nrw", &["hm"]),
    (
        "lgln",
        &["dop-stac", "dgm-stac", "dom-stac", "dgm-wcs", "dom-wcs"],
    ),
    ("laiv-mv", &["overview", "dop-wcs", "dgm-wcs", "dom-wcs"]),
    ("geobremen", &["wms", "files"]),
    ("lgb", &["data", "currency"]),
    ("lantmateriet", &["stac-hojd", "stac-vektor", "stac-bild"]),
    ("lgl-bw", &["flights", "files"]),
    ("lvgl", &["share"]),
    ("lvermgeo-rp", &["tile-list", "data"]),
    ("hvbg", &["rest"]),
    ("lvermgeo-sh", &["portal", "atom"]),
    ("geosn", &["index", "dgm1", "dom1"]),
    ("ldbv", &["files"]),
    ("tlbg", &["files"]),
];

/// The names of the addresses the raster backend `backend` asks; none for a backend not in
/// [`TAKES_ENDPOINTS`].
fn endpoint_names(backend: &str) -> &'static [&'static str] {
    TAKES_ENDPOINTS
        .iter()
        .find(|(name, _)| *name == backend)
        .map_or(&[], |(_, names)| *names)
}

/// The name of a layer or a coverage of a service.
fn is_layer(text: &str) -> bool {
    (1..=100).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b))
}

/// The name of a field.
fn is_field(text: &str) -> bool {
    let bytes = text.as_bytes();
    // Single spaces inside a name, as CSV headers have them (`ETRS 89 Rechtswert`).
    (1..=60).contains(&bytes.len())
        && (bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        && !text.ends_with(' ')
        && !text.contains("  ")
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"_.- ".contains(b))
}

/// A feature type, with or without a prefix (`ave:GebaeudeBauwerk`). It goes into the address
/// of a request as it is, so its parts are names of fields without a space.
fn is_type_name(text: &str) -> bool {
    let part = |part: &str| !part.contains(' ') && is_field(part);
    let mut parts = text.split(':');
    let (first, second) = (parts.next(), parts.next());
    parts.next().is_none() && first.is_some_and(part) && second.is_none_or(part)
}

/// The kinds of a permit source table.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PermitKind {
    /// `[[permits.wfs]]`.
    Wfs,
    /// `[[permits.shapefile]]`.
    Shapefile,
    /// `[[permits.geojson]]`.
    GeoJson,
    /// `[[permits.arcgis]]`.
    Arcgis,
    /// `[[permits.getfeatureinfo]]`.
    Points,
}

impl PermitKind {
    fn table(self) -> &'static str {
        match self {
            PermitKind::Wfs => "permits.wfs",
            PermitKind::Shapefile => "permits.shapefile",
            PermitKind::GeoJson => "permits.geojson",
            PermitKind::Arcgis => "permits.arcgis",
            PermitKind::Points => "permits.getfeatureinfo",
        }
    }

    fn noun(self) -> &'static str {
        match self {
            PermitKind::Wfs => "WFS source",
            PermitKind::Shapefile => "shapefile source",
            PermitKind::GeoJson => "GeoJSON source",
            PermitKind::Arcgis => "map service source",
            PermitKind::Points => "source asked at points",
        }
    }
}

/// A feature type of a permit service: [`is_type_name`], and letters such as `ä` in the name
/// (`ps:Flächennaturdenkmale`); the request writes them percent-encoded.
fn is_permit_type_name(text: &str) -> bool {
    let part = |part: &str| {
        let mut chars = part.chars();
        (1..=60).contains(&part.chars().count())
            && chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
    };
    let mut parts = text.split(':');
    let (first, second) = (parts.next(), parts.next());
    parts.next().is_none() && first.is_some_and(part) && second.is_none_or(part)
}

/// A path of an extract on the Geofabrik server (`europe/germany/hessen`).
fn is_geofabrik_path(text: &str) -> bool {
    let segments: Vec<&str> = text.split('/').collect();
    text.len() <= 120
        && (1..=6).contains(&segments.len())
        && segments.iter().all(|segment| {
            !segment.is_empty()
                && !segment.starts_with('-')
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// A plain file name in the adapter folder with the ending `.geojson`.
fn is_geojson_name(text: &str) -> bool {
    freemapper_fs::is_plain_name(text)
        && text.len() <= 64
        && text.ends_with(".geojson")
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// What goes into the `NAMESPACES` parameter of a NAS request.
fn is_namespaces(text: &str) -> bool {
    (1..=300).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:/(),=-".contains(&b))
}

struct Check<'a> {
    /// The manifest, without a byte order mark.
    text: &'a str,
    path: PathBuf,
    findings: Vec<ManifestError>,
    /// `[net] hosts` in lower case; `None` while the list itself has a finding.
    hosts: Option<Vec<String>>,
    /// The URLs seen so far.
    urls: usize,
}

impl Check<'_> {
    fn finding(
        &self,
        code: &'static str,
        line: usize,
        key: &str,
        message: String,
    ) -> ManifestError {
        ManifestError {
            code,
            path: self.path.clone(),
            line,
            key: key.to_string(),
            message,
        }
    }

    /// The line of the byte `at`, from 1.
    fn line(&self, at: usize) -> usize {
        let before = &self.text.as_bytes()[..at.min(self.text.len())];
        before.iter().filter(|b| **b == b'\n').count() + 1
    }

    fn fail(
        &mut self,
        code: &'static str,
        at: &Range<usize>,
        key: &str,
        message: impl Into<String>,
    ) {
        let finding = self.finding(code, self.line(at.start), key, message.into());
        self.findings.push(finding);
    }

    /// A finding about the manifest as a whole.
    fn fail_whole(&mut self, code: &'static str, key: &str, message: impl Into<String>) {
        let finding = self.finding(code, 0, key, message.into());
        self.findings.push(finding);
    }

    /// The finding for an error of the TOML parser or of the schema.
    fn of_parser(&self, error: &toml::de::Error) -> ManifestError {
        let message = error.message();
        let named = || message.split('`').nth(1).unwrap_or_default().to_string();
        let line = error.span().map_or(0, |span| self.line(span.start));
        // The key at the start of the line, where the parser names none.
        let key_of_line = || {
            let text = self.text.lines().nth(line.saturating_sub(1)).unwrap_or("");
            match text.split_once('=') {
                Some((key, _)) if line > 0 => key.trim().to_string(),
                _ => String::new(),
            }
        };
        let (code, key) = if message.starts_with("unknown field") {
            ("manifest.unknown-key", named())
        } else if message.starts_with("missing field") {
            ("manifest.missing-key", named())
        } else if message.starts_with("invalid type") || message.starts_with("invalid value") {
            ("manifest.type", key_of_line())
        } else {
            ("manifest.syntax", String::new())
        };
        self.finding(code, line, &key, message.to_string())
    }

    /// A text without control characters, of 1 to `max` characters.
    fn text(&mut self, value: &Text, key: &str, code: &'static str, max: usize) -> Option<String> {
        let text = value.get_ref();
        let problem = if text.trim().is_empty() {
            "is empty".to_string()
        } else if text.chars().count() > max {
            format!("has more than {max} characters")
        } else if text.chars().any(char::is_control) {
            "has a line break or another control character".to_string()
        } else {
            return Some(text.clone());
        };
        self.fail(code, &value.span(), key, format!("the text {problem}"));
        None
    }

    fn optional_text(
        &mut self,
        value: Option<&Text>,
        key: &str,
        code: &'static str,
        max: usize,
    ) -> Option<Option<String>> {
        match value {
            Some(value) => self.text(value, key, code, max).map(Some),
            None => Some(None),
        }
    }

    /// A value that `rule` accepts; `expected` says in words what that is.
    fn matching(
        &mut self,
        value: &Text,
        key: &str,
        code: &'static str,
        rule: impl Fn(&str) -> bool,
        expected: &str,
    ) -> Option<String> {
        let text = value.get_ref();
        if rule(text) {
            return Some(text.clone());
        }
        let shown: String = text.chars().filter(|c| !c.is_control()).take(60).collect();
        self.fail(
            code,
            &value.span(),
            key,
            format!("`{shown}` is not {expected}"),
        );
        None
    }

    /// A URL the policy accepts, without a query, on a declared host. It counts.
    fn url(&mut self, value: &Text, key: &str) -> Option<String> {
        self.url_with(value, key, false)
    }

    /// [`Self::url`]; with `query` the address may carry a fixed query that selects the service on
    /// the server (`?mapfile=glb`), of plain `name=value` pairs.
    fn url_with(&mut self, value: &Text, key: &str, query: bool) -> Option<String> {
        self.urls += 1;
        if self.urls == MAX_URLS + 1 {
            self.fail(
                "manifest.too-many-urls",
                &value.span(),
                key,
                format!("a manifest holds at most {MAX_URLS} URLs"),
            );
        }
        let url = value.get_ref();
        let host = match policy::host_of(url) {
            Ok(host) => host,
            Err(refused) => {
                self.fail(refused.code, &value.span(), key, refused.to_string());
                return None;
            }
        };
        let plain_query = |text: &str| {
            text.split_once('?').is_none_or(|(_, q)| {
                !q.is_empty()
                    && q.split('&').all(|pair| {
                        pair.split_once('=').is_some_and(|(name, value)| {
                            !name.is_empty()
                                && name.chars().chain(value.chars()).all(|c| {
                                    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
                                })
                        })
                    })
            })
        };
        let refused = if query {
            url.contains('#') || !plain_query(url)
        } else {
            url.contains(['?', '#'])
        };
        if refused {
            let shown = url.split(['?', '#']).next().unwrap_or_default();
            self.fail(
                "policy.url",
                &value.span(),
                key,
                format!("{shown}: a query or a fragment; request parameters belong in `params`"),
            );
            return None;
        }
        if self
            .hosts
            .as_ref()
            .is_some_and(|hosts| !hosts.contains(&host))
        {
            self.fail(
                "policy.host-not-declared",
                &value.span(),
                key,
                format!("{url}: the host {host} is not in `[net] hosts`"),
            );
            return None;
        }
        Some(url.clone())
    }

    fn crs(&mut self, value: &Spanned<i64>, key: &str) -> Option<Crs> {
        // The program knows more zones than a manifest may name: a map from a manifest lies
        // where zone 32 or 33 fits, other zones need an adapter with code.
        let crs = u32::try_from(*value.get_ref())
            .ok()
            .and_then(Crs::from_epsg)
            .filter(|crs| matches!(crs, Crs::Utm32 | Crs::Utm33));
        if crs.is_none() {
            self.fail(
                "manifest.crs",
                &value.span(),
                key,
                format!(
                    "EPSG:{} is not a CRS of a map; a map is in EPSG:25832 or EPSG:25833",
                    value.get_ref()
                ),
            );
        }
        crs
    }

    /// The CRS of a service: the one it names, else the one of the adapter.
    fn service_crs(
        &mut self,
        value: Option<&Spanned<i64>>,
        key: &str,
        adapter: Option<Crs>,
    ) -> Option<Crs> {
        match value {
            Some(value) => self.crs(value, key),
            None => adapter,
        }
    }

    fn number(&mut self, value: &Spanned<f64>, key: &str, range: Range<f64>) -> Option<f64> {
        let number = *value.get_ref();
        // The range is open at its start and closed at its end: a size is more than nothing.
        if number.is_finite() && number > range.start && number <= range.end {
            return Some(number);
        }
        self.fail(
            "manifest.value",
            &value.span(),
            key,
            format!(
                "{number} is not a number above {} and up to {}",
                range.start, range.end
            ),
        );
        None
    }

    fn integer(&mut self, value: &Spanned<i64>, key: &str, min: i64, max: i64) -> Option<i64> {
        let number = *value.get_ref();
        if (min..=max).contains(&number) {
            return Some(number);
        }
        self.fail(
            "manifest.value",
            &value.span(),
            key,
            format!("{number} is not a whole number from {min} to {max}"),
        );
        None
    }

    /// `[min_e, min_n, max_e, max_n]`.
    fn envelope(&mut self, value: &Spanned<Vec<f64>>, key: &str) -> Option<[f64; 4]> {
        match value.get_ref()[..] {
            [min_e, min_n, max_e, max_n]
                if [min_e, min_n, max_e, max_n].iter().all(|v| v.is_finite())
                    && min_e < max_e
                    && min_n < max_n =>
            {
                Some([min_e, min_n, max_e, max_n])
            }
            _ => {
                self.fail(
                    "manifest.value",
                    &value.span(),
                    key,
                    "an extent is `[min_e, min_n, max_e, max_n]` with each minimum below its maximum",
                );
                None
            }
        }
    }

    /// The addresses `[orthophoto]` of a backend states besides the WMS (issue #273), by the names
    /// the backend gives them: each a https address on a host of `[net] hosts`, without a query.
    fn endpoints(
        &mut self,
        value: Option<&Spanned<Params>>,
        table: &str,
        names: &[&str],
    ) -> Option<std::collections::BTreeMap<String, String>> {
        let mut found = std::collections::BTreeMap::new();
        let Some(table_value) = value else {
            return Some(found);
        };
        let mut fine = true;
        for (name, url) in table_value.get_ref() {
            let key = format!("{table}.endpoints.{name}");
            if !names.contains(&name.as_str()) {
                self.fail(
                    "manifest.unknown-key",
                    &url.span(),
                    &key,
                    format!(
                        "not an address of this backend; it asks {}",
                        names.join(", ")
                    ),
                );
                fine = false;
            } else if let Some(url) = self.url(url, &key) {
                found.insert(name.clone(), url);
            } else {
                fine = false;
            }
        }
        fine.then_some(found)
    }

    /// More parameters of a request, by name. The readers encode the values.
    fn params(
        &mut self,
        value: Option<&Spanned<Params>>,
        key: &str,
    ) -> Option<Vec<(String, String)>> {
        let Some(table) = value else {
            return Some(Vec::new());
        };
        let mut params = Vec::new();
        let mut fine = table.get_ref().len() <= 16;
        if !fine {
            self.fail(
                "manifest.params",
                &table.span(),
                key,
                "more than 16 parameters",
            );
        }
        for (name, value) in table.get_ref() {
            let key = format!("{key}.{name}");
            let name_fits = (1..=40).contains(&name.len())
                && name.as_bytes()[0].is_ascii_alphabetic()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.:-".contains(&b));
            if !name_fits {
                self.fail(
                    "manifest.params",
                    &value.span(),
                    &key,
                    "the name of a parameter has letters, digits and `_.:-`",
                );
                fine = false;
            } else if RESERVED_PARAMS.contains(&name.to_ascii_lowercase().as_str()) {
                self.fail(
                    "manifest.params",
                    &value.span(),
                    &key,
                    format!("freemapper sets `{name}` itself"),
                );
                fine = false;
            } else if let Some(text) = self.text(value, &key, "manifest.params", 200) {
                params.push((name.clone(), text));
            } else {
                fine = false;
            }
        }
        fine.then_some(params)
    }

    /// A key that does not belong to the `kind` of its table.
    fn absent<T>(&mut self, value: Option<&Spanned<T>>, key: &str, kind: &str) -> Option<()> {
        match value {
            Some(value) => {
                self.fail(
                    "manifest.unknown-key",
                    &value.span(),
                    key,
                    format!("not a key of {kind}"),
                );
                None
            }
            None => Some(()),
        }
    }

    /// A key that the `kind` of its table needs; a missing one is reported at `anchor`.
    fn required<'v, T>(
        &mut self,
        value: Option<&'v Spanned<T>>,
        anchor: &Range<usize>,
        key: &str,
        kind: &str,
    ) -> Option<&'v Spanned<T>> {
        if value.is_none() {
            self.fail(
                "manifest.missing-key",
                anchor,
                key,
                format!("{kind} needs this key"),
            );
        }
        value
    }

    fn manifest(&mut self, raw: &Raw, folder: &Path) -> Option<Manifest> {
        let hosts = self.hosts(&raw.net.hosts);
        self.hosts = hosts.clone();
        let adapter = self.adapter(&raw.adapter, folder);
        let crs = adapter.as_ref().map(|adapter| adapter.crs);
        let english = adapter.as_ref().map(|adapter| adapter.names.en.clone());
        let boundary = self.boundary(&raw.boundary);
        let osm = self.extracts(&raw.osm.extract);
        let attribution = self.attribution(&raw.attribution);
        let alkis = match &raw.alkis {
            Some(alkis) => self.alkis(alkis, crs, english.as_deref()).map(Some),
            None => Some(None),
        };
        let orthophoto = match &raw.orthophoto {
            Some(table) => self.orthophoto(table, crs, english.as_deref()).map(Some),
            None => Some(None),
        };
        let terrain = match &raw.terrain {
            Some(table) => self
                .height_model(
                    table,
                    "terrain",
                    english.as_deref(),
                    raw.orthophoto.is_none(),
                )
                .map(Some),
            None => Some(None),
        };
        let surface = match &raw.surface {
            Some(table) => self
                .height_model(table, "surface", english.as_deref(), false)
                .map(Some),
            None => Some(None),
        };
        let point_cloud = match &raw.point_cloud {
            Some(table) => self.point_cloud(table).map(Some),
            None => Some(None),
        };
        let nas = self.nas_services(&raw.extra.nas, crs);
        let trees = self.tree_cadastres(&raw.extra.trees, crs);
        let permits = self.permit_sources(
            &raw.permits.wfs,
            &raw.permits.shapefile,
            &raw.permits.geojson,
            &raw.permits.arcgis,
            &raw.permits.getfeatureinfo,
        );
        let preview = match &raw.preview {
            Some(preview) => self.preview(preview).map(Some),
            None => Some(None),
        };
        let auth = match &raw.auth {
            Some(auth) => self.auth(auth).map(Some),
            None => Some(None),
        };
        let estimate = self.estimate(&raw.estimate);
        if let (Some(orthophoto), Some(terrain), Some(surface)) = (&orthophoto, &terrain, &surface)
        {
            self.rasters_fit(orthophoto.as_ref(), terrain.as_ref(), surface.as_ref());
        }
        if raw.alkis.is_none() && raw.orthophoto.is_none() {
            self.fail_whole(
                "manifest.empty",
                "",
                "an adapter has `[alkis]`, `[orthophoto]` or both",
            );
        }
        Some(Manifest {
            adapter: adapter?,
            hosts: hosts?,
            boundary: boundary?,
            osm: osm?,
            attribution: attribution?,
            alkis: alkis?,
            orthophoto: orthophoto?,
            terrain: terrain?,
            surface: surface?,
            point_cloud: point_cloud?,
            nas: nas?,
            trees: trees?,
            permits: permits?,
            preview: preview?,
            auth: auth?,
            estimate: estimate?,
        })
    }

    /// The raster tables as a whole: an orthophoto and a terrain model, with or without a
    /// surface model, all of them services or all of them one backend. A backend fetches the
    /// three together, so a table cannot go its own way.
    fn rasters_fit(
        &mut self,
        orthophoto: Option<&Orthophoto>,
        terrain: Option<&HeightModel>,
        surface: Option<&HeightModel>,
    ) {
        if orthophoto.is_none() && terrain.is_none() && surface.is_none() {
            return;
        }
        // A terrain model alone (a region without an orthophoto): the surface model, if any,
        // is of the same backend.
        if let (None, Some(terrain)) = (orthophoto, terrain) {
            let backend = |model: &HeightModel| match model {
                HeightModel::Backend { name, .. } => Some(name.clone()),
                HeightModel::Wcs { .. } => None,
            };
            if surface.is_some_and(|surface| backend(surface) != backend(terrain)) {
                self.fail_whole(
                    "manifest.rasters",
                    "terrain",
                    "the raster tables are all services, or they all name the same backend",
                );
            }
            return;
        }
        let (Some(orthophoto), Some(terrain)) = (orthophoto, terrain) else {
            self.fail_whole(
                "manifest.rasters",
                if terrain.is_none() { "terrain" } else { "orthophoto" },
                "an adapter with rasters has `[terrain]`, with or without `[orthophoto]`; `[surface]` may follow",
            );
            return;
        };
        // The backend each table names; `None` for a service.
        let of_model = |model: &HeightModel| match model {
            HeightModel::Backend { name, .. } => Some(name.clone()),
            HeightModel::Wcs { .. } => None,
        };
        let first = match orthophoto {
            Orthophoto::Backend { name, .. } => Some(name.clone()),
            Orthophoto::Wms { .. } | Orthophoto::Wcs { .. } => None,
        };
        let others = [Some(terrain), surface].into_iter().flatten().map(of_model);
        if others.into_iter().any(|backend| backend != first) {
            self.fail_whole(
                "manifest.rasters",
                "terrain",
                "the raster tables are all services, or they all name the same backend",
            );
        }
    }

    /// `[net] hosts`: DNS names, in lower case, each once.
    fn hosts(&mut self, entries: &[Text]) -> Option<Vec<String>> {
        let mut hosts = Vec::new();
        let mut fine = true;
        if entries.len() > 32 {
            self.fail(
                "manifest.value",
                &entries[32].span(),
                "net.hosts",
                "more than 32 hosts",
            );
            fine = false;
        }
        for entry in entries {
            match policy::dns_name(entry.get_ref()) {
                Ok(host) if hosts.contains(&host) => {}
                Ok(host) => hosts.push(host),
                Err(refused) => {
                    self.fail(
                        refused.code,
                        &entry.span(),
                        "net.hosts",
                        refused.to_string(),
                    );
                    fine = false;
                }
            }
        }
        fine.then_some(hosts)
    }

    fn adapter(&mut self, raw: &RawAdapter, folder: &Path) -> Option<Adapter> {
        let pattern = "an id: a lower-case letter, then 1 to 31 lower-case letters or digits";
        let id = self.matching(&raw.id, "adapter.id", "manifest.id", is_id, pattern);
        if let (Some(id), Some(name)) = (&id, folder.file_name())
            && name.to_string_lossy() != *id
        {
            self.fail(
                "manifest.id",
                &raw.id.span(),
                "adapter.id",
                format!(
                    "the folder is called `{}`; the folder of an adapter has the name of its id",
                    name.to_string_lossy()
                ),
            );
        }
        let provider = match &raw.provider {
            Some(provider) => {
                self.matching(provider, "adapter.provider", "manifest.id", is_id, pattern)
            }
            None => id.clone(),
        };
        let revision = self.integer(&raw.revision, "adapter.revision", 1, i64::from(u32::MAX));
        let min_freemapper = Version::parse(raw.min_freemapper.get_ref());
        if min_freemapper.is_none() {
            self.fail(
                "manifest.min-freemapper",
                &raw.min_freemapper.span(),
                "adapter.min_freemapper",
                "a version is three numbers, as in `0.13.0`",
            );
        }
        let crs = self.crs(&raw.crs, "adapter.crs");
        let en = self.text(&raw.names.en, "adapter.names.en", "manifest.names", 80);
        let de = match &raw.names.de {
            Some(de) => self.text(de, "adapter.names.de", "manifest.names", 80),
            None => en.clone(),
        };
        let object_id_prefix = match &raw.object_id_prefix {
            Some(prefix) => self
                .matching(
                    prefix,
                    "adapter.object_id_prefix",
                    "manifest.value",
                    |text| {
                        (2..=12).contains(&text.len())
                            && text.as_bytes()[0].is_ascii_uppercase()
                            && text
                                .bytes()
                                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                    },
                    "the start of an object id: 2 to 12 capital letters or digits",
                )
                .map(Some),
            None => Some(None),
        };
        let mut maintainers = Some(Vec::new());
        if raw.maintainers.len() > 8 {
            self.fail(
                "manifest.value",
                &raw.maintainers[8].span(),
                "adapter.maintainers",
                "more than 8 maintainers",
            );
            maintainers = None;
        }
        for entry in &raw.maintainers {
            let text = self.text(entry, "adapter.maintainers", "manifest.value", 100);
            maintainers = maintainers.zip(text).map(|(mut all, text)| {
                all.push(text);
                all
            });
        }
        let last_verified = match &raw.last_verified {
            Some(date) => {
                let parsed = NaiveDate::parse_from_str(date.get_ref(), "%Y-%m-%d").ok();
                if parsed.is_none() {
                    self.fail(
                        "manifest.value",
                        &date.span(),
                        "adapter.last_verified",
                        "a date is written as in `2026-11-12`",
                    );
                }
                parsed.map(Some)
            }
            None => Some(None),
        };
        let agency = match &raw.agency {
            Some(agency) => self.text(agency, "adapter.agency", "manifest.value", 40),
            None => en.clone(),
        };
        let licence_of_manifest = self.optional_text(
            raw.licence_of_manifest.as_ref(),
            "adapter.licence_of_manifest",
            "manifest.value",
            100,
        );
        Some(Adapter {
            id: id?,
            provider: provider?,
            revision: u32::try_from(revision?).ok()?,
            min_freemapper: min_freemapper?,
            names: Names { en: en?, de: de? },
            agency: agency?,
            crs: crs?,
            object_id_prefix: object_id_prefix?,
            maintainers: maintainers?,
            last_verified: last_verified?,
            licence_of_manifest: licence_of_manifest?,
        })
    }

    fn file(&mut self, value: &Text, key: &str) -> Option<String> {
        self.matching(
            value,
            key,
            "manifest.file-name",
            is_geojson_name,
            "a plain file name in the folder of the adapter that ends in `.geojson`",
        )
    }

    fn boundary(&mut self, raw: &RawBoundary) -> Option<Boundary> {
        let file = self.file(&raw.file, "boundary.file");
        let crs = match raw.crs.get_ref() {
            4326 => Some(BoundaryCrs::Wgs84),
            25833 => Some(BoundaryCrs::Utm33),
            other => {
                self.fail(
                    "manifest.crs",
                    &raw.crs.span(),
                    "boundary.crs",
                    format!("a boundary is in EPSG:4326 or EPSG:25833, not in EPSG:{other}"),
                );
                None
            }
        };
        let simplify_m = match &raw.simplify_m {
            // Zero says the boundary is not simplified.
            Some(value) if *value.get_ref() == 0.0 => Some(0.0),
            Some(value) => self.number(value, "boundary.simplify_m", 0.0..1000.0),
            None => Some(25.0),
        };
        Some(Boundary {
            file: file?,
            crs: crs?,
            simplify_m: simplify_m?,
        })
    }

    fn extracts(&mut self, raw: &[RawExtract]) -> Option<Vec<OsmExtract>> {
        if raw.is_empty() {
            self.fail_whole(
                "manifest.osm",
                "osm.extract",
                "an adapter names at least one `[[osm.extract]]`",
            );
            return None;
        }
        let mut fine = true;
        if raw.len() > 16 {
            self.fail(
                "manifest.osm",
                &raw[16].geofabrik.span(),
                "osm.extract",
                "more than 16 extracts",
            );
            fine = false;
        }
        // With several extracts each says where it lies; the first without a boundary is named.
        if raw.len() > 1
            && let Some(extract) = raw.iter().find(|extract| extract.boundary.is_none())
        {
            self.fail(
                "manifest.osm",
                &extract.geofabrik.span(),
                "osm.extract.boundary",
                "an adapter with several extracts gives each its boundary file",
            );
            fine = false;
        }
        let mut extracts: Vec<OsmExtract> = Vec::new();
        for extract in raw {
            let geofabrik = self.matching(
                &extract.geofabrik,
                "osm.extract.geofabrik",
                "manifest.geofabrik",
                is_geofabrik_path,
                "a path of an extract on download.geofabrik.de, as in `europe/germany/hessen`",
            );
            let megabytes =
                self.number(&extract.megabytes, "osm.extract.megabytes", 0.0..100_000.0);
            let label = self.text(&extract.label, "osm.extract.label", "manifest.value", 80);
            let boundary = match &extract.boundary {
                Some(file) => self.file(file, "osm.extract.boundary").map(Some),
                None => Some(None),
            };
            let cache_prefix = match &extract.cache_prefix {
                Some(prefix) => self.matching(
                    prefix,
                    "osm.extract.cache_prefix",
                    "manifest.value",
                    |text| is_slug(text, 40),
                    "the start of a file name: lower-case letters, digits and hyphens",
                ),
                // The last part of the path: `hessen` of `europe/germany/hessen`.
                None => geofabrik
                    .as_deref()
                    .and_then(|path| path.rsplit('/').next())
                    .map(str::to_string),
            };
            let built = (|| {
                Some(OsmExtract {
                    geofabrik: geofabrik?,
                    megabytes: megabytes?,
                    label: label?,
                    boundary: boundary?,
                    cache_prefix: cache_prefix?,
                })
            })();
            match built {
                Some(built) => {
                    if extracts
                        .iter()
                        .any(|other| other.cache_prefix == built.cache_prefix)
                    {
                        self.fail(
                            "manifest.osm",
                            &extract.geofabrik.span(),
                            "osm.extract.cache_prefix",
                            format!(
                                "two extracts would share the cache file `{}_…`",
                                built.cache_prefix
                            ),
                        );
                        fine = false;
                    }
                    extracts.push(built);
                }
                None => fine = false,
            }
        }
        fine.then_some(extracts)
    }

    /// A credit: one line, with `{year}` at most once and no other placeholder.
    fn credit(&mut self, value: &Text, key: &str, max: usize) -> Option<String> {
        let text = self.text(value, key, "manifest.attribution", max)?;
        let rest = text.replacen("{year}", "", 1);
        if rest.contains(['{', '}']) {
            self.fail(
                "manifest.attribution",
                &value.span(),
                key,
                "a credit has `{year}` at most once and no other placeholder",
            );
            return None;
        }
        Some(text)
    }

    fn attribution(&mut self, raw: &RawAttribution) -> Option<Attribution> {
        let licence = Licence::from_id(raw.licence.get_ref());
        if licence.is_none() {
            let known: Vec<&str> = Licence::ALL.iter().map(|licence| licence.id()).collect();
            self.fail(
                "manifest.licence",
                &raw.licence.span(),
                "attribution.licence",
                format!("a licence is one of {}", known.join(", ")),
            );
        }
        let licence_text = match (&raw.licence_text, licence) {
            (Some(text), Some(Licence::Other)) => self
                .text(text, "attribution.licence_text", "manifest.licence", 2000)
                .map(Some),
            (None, Some(Licence::Other)) => {
                self.fail(
                    "manifest.licence",
                    &raw.licence.span(),
                    "attribution.licence_text",
                    "the licence `other` needs `licence_text`",
                );
                None
            }
            (Some(text), Some(_)) => {
                self.fail(
                    "manifest.licence",
                    &text.span(),
                    "attribution.licence_text",
                    "`licence_text` belongs to the licence `other` only",
                );
                None
            }
            _ => Some(None),
        };
        let text = self.credit(&raw.text, "attribution.text", 400);
        let year = raw
            .year
            .as_ref()
            .filter(|year| *year.get_ref() != "newest-fetch");
        if let Some(year) = year {
            self.fail(
                "manifest.value",
                &year.span(),
                "attribution.year",
                "`year` is `newest-fetch`: the year of the newest fetch",
            );
        }
        let short = self.optional_text(
            raw.short.as_ref(),
            "attribution.short",
            "manifest.attribution",
            60,
        );
        let note = self.optional_text(
            raw.note.as_ref(),
            "attribution.note",
            "manifest.attribution",
            400,
        );
        if year.is_some() {
            return None;
        }
        Some(Attribution {
            licence: licence?,
            licence_text: licence_text?,
            text: text?,
            short: short?,
            note: note?,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn wfs(
        &mut self,
        table: &str,
        name: Option<&Text>,
        default_name: Option<String>,
        url: Option<&Text>,
        buildings_type: Option<&Text>,
        land_use_type: Option<&Text>,
        square_bez: Option<&Text>,
        sorted: bool,
        crs: Option<Crs>,
    ) -> Option<Wfs> {
        let name = match name {
            Some(name) => self.text(name, &format!("{table}.name"), "manifest.value", 80),
            None => default_name,
        };
        // A key that is missing was named by the caller; the others are still checked.
        let url = url.and_then(|url| self.url(url, &format!("{table}.url")));
        let type_name = "the name of a feature type, as in `ave:GebaeudeBauwerk`";
        let buildings_type = buildings_type.and_then(|name| {
            self.matching(
                name,
                &format!("{table}.buildings_type"),
                "manifest.value",
                is_type_name,
                type_name,
            )
        });
        let land_use_type = land_use_type.and_then(|name| {
            self.matching(
                name,
                &format!("{table}.land_use_type"),
                "manifest.value",
                is_type_name,
                type_name,
            )
        });
        let square_bez = self.optional_text(
            square_bez,
            &format!("{table}.square_bez"),
            "manifest.value",
            100,
        );
        Some(Wfs {
            name: name?,
            url: url?,
            buildings_type: buildings_type?,
            land_use_type: land_use_type?,
            crs: crs?,
            square_bez: square_bez?,
            sorted,
            normalise: Normalise::Lgb,
        })
    }

    /// The preset of `alkis.normalise`; `lgb` where the key is left out.
    fn normalise_preset(&mut self, raw: Option<&Spanned<String>>) -> Option<Normalise> {
        let Some(preset) = raw else {
            return Some(Normalise::Lgb);
        };
        let normalise = Normalise::from_id(preset.get_ref());
        if normalise.is_none() {
            self.fail(
                "manifest.normalise",
                &preset.span(),
                "alkis.normalise",
                "a preset is `lgb`, `hamburg-ascii` or `thuringia-ascii`",
            );
        }
        normalise
    }

    fn alkis(
        &mut self,
        raw: &RawAlkis,
        adapter: Option<Crs>,
        english: Option<&str>,
    ) -> Option<Alkis> {
        let at = raw.kind.span();
        let crs = self.service_crs(raw.crs.as_ref(), "alkis.crs", adapter);
        match raw.kind.get_ref().as_str() {
            "wfs" => {
                let kind = "kind `wfs`";
                let fine = [
                    self.absent(raw.buildings.as_ref(), "alkis.buildings", kind),
                    self.absent(raw.land_use.as_ref(), "alkis.land_use", kind),
                    self.absent(
                        raw.fallback.as_ref().map(|fallback| &fallback.url),
                        "alkis.fallback",
                        kind,
                    ),
                    self.absent(raw.stac.as_ref(), "alkis.stac", kind),
                    self.absent(raw.collection.as_ref(), "alkis.collection", kind),
                ]
                .iter()
                .all(Option::is_some);
                let url = self.required(raw.url.as_ref(), &at, "alkis.url", kind);
                let buildings = self.required(
                    raw.buildings_type.as_ref(),
                    &at,
                    "alkis.buildings_type",
                    kind,
                );
                let land_use =
                    self.required(raw.land_use_type.as_ref(), &at, "alkis.land_use_type", kind);
                let wfs = self.wfs(
                    "alkis",
                    raw.name.as_ref(),
                    english.map(|name| format!("{name} ALKIS")),
                    url,
                    buildings,
                    land_use,
                    raw.square_bez.as_ref(),
                    raw.sorted.as_ref().is_none_or(|sorted| *sorted.get_ref()),
                    crs,
                );
                let normalise = self.normalise_preset(raw.normalise.as_ref());
                fine.then_some(Alkis::Wfs(Wfs {
                    normalise: normalise?,
                    ..wfs?
                }))
            }
            "ogc-api-features" => {
                let kind = "kind `ogc-api-features`";
                let fine = [
                    self.absent(raw.name.as_ref(), "alkis.name", kind),
                    self.absent(raw.url.as_ref(), "alkis.url", kind),
                    self.absent(raw.buildings_type.as_ref(), "alkis.buildings_type", kind),
                    self.absent(raw.land_use_type.as_ref(), "alkis.land_use_type", kind),
                    self.absent(raw.square_bez.as_ref(), "alkis.square_bez", kind),
                    self.absent(raw.sorted.as_ref(), "alkis.sorted", kind),
                    self.absent(raw.stac.as_ref(), "alkis.stac", kind),
                    self.absent(raw.collection.as_ref(), "alkis.collection", kind),
                ]
                .iter()
                .all(Option::is_some);
                let buildings = self
                    .required(raw.buildings.as_ref(), &at, "alkis.buildings", kind)
                    .and_then(|url| self.url(url, "alkis.buildings"));
                let land_use = self
                    .required(raw.land_use.as_ref(), &at, "alkis.land_use", kind)
                    .and_then(|url| self.url(url, "alkis.land_use"));
                let normalise = self.normalise_preset(raw.normalise.as_ref());
                let fallback = match &raw.fallback {
                    Some(fallback) => {
                        let kind = fallback
                            .kind
                            .as_ref()
                            .filter(|kind| *kind.get_ref() != "wfs");
                        if let Some(kind) = kind {
                            self.fail(
                                "manifest.kind",
                                &kind.span(),
                                "alkis.fallback.kind",
                                "a fallback is a `wfs`",
                            );
                        }
                        self.wfs(
                            "alkis.fallback",
                            fallback.name.as_ref(),
                            english.map(|name| format!("{name} ALKIS (WFS)")),
                            Some(&fallback.url),
                            Some(&fallback.buildings_type),
                            Some(&fallback.land_use_type),
                            fallback.square_bez.as_ref(),
                            true,
                            crs,
                        )
                        .filter(|_| kind.is_none())
                        .map(Some)
                    }
                    None => Some(None),
                };
                fine.then_some(Alkis::OgcApi {
                    buildings: buildings?,
                    land_use: land_use?,
                    crs: crs?,
                    normalise: normalise?,
                    fallback: fallback?,
                })
            }
            "stac-gpkg" => {
                let kind = "kind `stac-gpkg`";
                let fine = [
                    self.absent(raw.name.as_ref(), "alkis.name", kind),
                    self.absent(raw.url.as_ref(), "alkis.url", kind),
                    self.absent(raw.buildings_type.as_ref(), "alkis.buildings_type", kind),
                    self.absent(raw.land_use_type.as_ref(), "alkis.land_use_type", kind),
                    self.absent(raw.square_bez.as_ref(), "alkis.square_bez", kind),
                    self.absent(raw.sorted.as_ref(), "alkis.sorted", kind),
                    self.absent(raw.buildings.as_ref(), "alkis.buildings", kind),
                    self.absent(raw.land_use.as_ref(), "alkis.land_use", kind),
                    self.absent(raw.normalise.as_ref(), "alkis.normalise", kind),
                    self.absent(raw.crs.as_ref(), "alkis.crs", kind),
                    self.absent(
                        raw.fallback.as_ref().map(|fallback| &fallback.url),
                        "alkis.fallback",
                        kind,
                    ),
                ]
                .iter()
                .all(Option::is_some);
                let stac = self
                    .required(raw.stac.as_ref(), &at, "alkis.stac", kind)
                    .and_then(|url| self.url(url, "alkis.stac"));
                let collection = self
                    .required(raw.collection.as_ref(), &at, "alkis.collection", kind)
                    .and_then(|name| {
                        self.matching(
                            name,
                            "alkis.collection",
                            "manifest.value",
                            |text| {
                                (1..=64).contains(&text.len())
                                    && text
                                        .bytes()
                                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                            },
                            "the name of a collection: letters, digits, `_` and `-`",
                        )
                    });
                fine.then_some(Alkis::StacGpkg {
                    stac: stac?,
                    collection: collection?,
                })
            }
            _ => {
                self.fail(
                    "manifest.kind",
                    &at,
                    "alkis.kind",
                    "ALKIS comes from a `wfs`, from `ogc-api-features` or from `stac-gpkg`",
                );
                None
            }
        }
    }

    /// What a table with `kind` and `backend` is: a kind of `kinds`, or the backend `Err(name)`.
    fn kind_of<'v>(
        &mut self,
        kind: Option<&'v Text>,
        backend: Option<&Text>,
        table: &str,
        code: &'static str,
        kinds: &[&str],
    ) -> Option<Result<&'v Text, String>> {
        let name = "the name of a backend: lower-case letters, digits and hyphens";
        match (kind, backend) {
            (Some(kind), Some(_)) if kind.get_ref() != "backend" => {
                self.fail(
                    code,
                    &kind.span(),
                    &format!("{table}.kind"),
                    format!(
                        "a `backend` does the whole of this table; `kind = \"{}\"` contradicts it",
                        kind.get_ref()
                    ),
                );
                None
            }
            (_, Some(backend)) => self
                .matching(
                    backend,
                    &format!("{table}.backend"),
                    "manifest.value",
                    |text| text.len() >= 2 && is_slug(text, 32),
                    name,
                )
                .map(Err),
            (Some(kind), None) if kind.get_ref() == "backend" => {
                self.fail(
                    "manifest.missing-key",
                    &kind.span(),
                    &format!("{table}.backend"),
                    "kind `backend` needs the name of the backend",
                );
                None
            }
            (Some(kind), None) if kinds.contains(&kind.get_ref().as_str()) => Some(Ok(kind)),
            (Some(kind), None) => {
                self.fail(
                    code,
                    &kind.span(),
                    &format!("{table}.kind"),
                    format!("the kind is one of {}, backend", kinds.join(", ")),
                );
                None
            }
            (None, None) => {
                self.fail_whole(
                    "manifest.missing-key",
                    &format!("{table}.kind"),
                    "the table says its `kind` or names a `backend`",
                );
                None
            }
        }
    }

    /// What a raster of the table `table` is called: its `label`, else `default`.
    fn label(&mut self, raw: &RawRaster, table: &str, default: Option<String>) -> Option<String> {
        match &raw.label {
            Some(label) => self.text(label, &format!("{table}.label"), "manifest.value", 80),
            None => default,
        }
    }

    /// The keys of a raster table that `kind` does not have.
    fn absent_of_raster(
        &mut self,
        raw: &RawRaster,
        table: &str,
        kind: &str,
        keys: &[&str],
    ) -> bool {
        let mut fine = true;
        for key in keys {
            let full = format!("{table}.{key}");
            let absent = match *key {
                "label" => self.absent(raw.label.as_ref(), &full, kind),
                "url" => self.absent(raw.url.as_ref(), &full, kind),
                "layer" => self.absent(raw.layer.as_ref(), &full, kind),
                "coverage" => self.absent(raw.coverage.as_ref(), &full, kind),
                "crs" => self.absent(raw.crs.as_ref(), &full, kind),
                "params" => self.absent(raw.params.as_ref(), &full, kind),
                "endpoints" => self.absent(raw.endpoints.as_ref(), &full, kind),
                "max_px" => self.absent(raw.max_px.as_ref(), &full, kind),
                "multipart" => self.absent(raw.multipart.as_ref(), &full, kind),
                "envelope" => self.absent(raw.envelope.as_ref(), &full, kind),
                "max_m" => self.absent(raw.max_m.as_ref(), &full, kind),
                "nodata" => self.absent(raw.nodata.as_ref(), &full, kind),
                "date" => self.absent(raw.date.as_ref(), &full, kind),
                "source_label" => self.absent(raw.source_label.as_ref(), &full, kind),
                other => unreachable!("{other} is no key of a raster table"),
            };
            fine &= absent.is_some();
        }
        fine
    }

    fn orthophoto(
        &mut self,
        raw: &RawRaster,
        adapter: Option<Crs>,
        english: Option<&str>,
    ) -> Option<Orthophoto> {
        let table = "orthophoto";
        let kind = match self.kind_of(
            raw.kind.as_ref(),
            raw.backend.as_ref(),
            table,
            "manifest.kind",
            &["wms", "wcs"],
        )? {
            Ok(kind) => kind,
            Err(name) => {
                let takes = TAKES_ADDRESSES.contains(&name.as_str());
                let mut absent = vec![
                    "label",
                    "coverage",
                    "crs",
                    "params",
                    "multipart",
                    "envelope",
                    "max_m",
                    "nodata",
                    "date",
                    "source_label",
                ];
                if !takes {
                    absent.extend(["url", "layer", "max_px"]);
                }
                let names = endpoint_names(&name);
                if names.is_empty() {
                    absent.push("endpoints");
                }
                let fine = self.absent_of_raster(raw, table, "a backend", &absent);
                let mut config = RasterConfig::default();
                if takes {
                    if let Some(url) = raw.url.as_ref() {
                        config.url = self.url(url, "orthophoto.url");
                    }
                    if let Some(layer) = raw.layer.as_ref() {
                        config.layer = self.matching(
                            layer,
                            "orthophoto.layer",
                            "manifest.value",
                            is_layer,
                            "the name of a layer: letters, digits and `_.:-`",
                        );
                    }
                    if let Some(value) = raw.max_px.as_ref() {
                        config.max_px = self
                            .integer(value, "orthophoto.max_px", 256, 10_000)
                            .and_then(|value| u32::try_from(value).ok());
                    }
                }
                // A backend that asks no endpoint has had its `endpoints` refused above; a name
                // refused here is a finding, which fails the manifest.
                if !names.is_empty() {
                    config.endpoints = self
                        .endpoints(raw.endpoints.as_ref(), "orthophoto", names)
                        .unwrap_or_default();
                }
                return fine.then_some(Orthophoto::Backend { name, config });
            }
        };
        let at = kind.span();
        let wms = kind.get_ref() == "wms";
        let kind = if wms { "kind `wms`" } else { "kind `wcs`" };
        let mut fine = self.absent_of_raster(
            raw,
            table,
            kind,
            &[
                "multipart",
                "envelope",
                "max_m",
                "nodata",
                "source_label",
                "endpoints",
            ],
        );
        let other = if wms { "coverage" } else { "layer" };
        fine &= self.absent_of_raster(raw, table, kind, &[other]);
        if !wms {
            fine &= self.absent_of_raster(raw, table, kind, &["params"]);
        }
        let url = self
            .required(raw.url.as_ref(), &at, "orthophoto.url", kind)
            .and_then(|url| self.url(url, "orthophoto.url"));
        let named = if wms { &raw.layer } else { &raw.coverage };
        let key = format!("{table}.{}", if wms { "layer" } else { "coverage" });
        let named = self
            .required(named.as_ref(), &at, &key, kind)
            .and_then(|name| {
                self.matching(
                    name,
                    &key,
                    "manifest.value",
                    is_layer,
                    "the name of a layer: letters, digits and `_.:-`",
                )
            });
        let crs = self.service_crs(raw.crs.as_ref(), "orthophoto.crs", adapter);
        let params = self.params(raw.params.as_ref(), "orthophoto.params");
        let service = if wms { "WMS" } else { "WCS" };
        let label = self.label(
            raw,
            table,
            english.map(|name| format!("orthophoto ({name} {service})")),
        );
        let max_px = self
            .required(raw.max_px.as_ref(), &at, "orthophoto.max_px", kind)
            .and_then(|value| self.integer(value, "orthophoto.max_px", 256, 10_000))
            .and_then(|value| u32::try_from(value).ok());
        let date = self.date(raw.date.as_ref(), table, wms);
        if !fine {
            return None;
        }
        Some(if wms {
            Orthophoto::Wms {
                label: label?,
                url: url?,
                layer: named?,
                crs: crs?,
                params: params?,
                max_px: max_px?,
                date: date?,
            }
        } else {
            Orthophoto::Wcs {
                label: label?,
                url: url?,
                coverage: named?,
                crs: crs?,
                max_px: max_px?,
                date: date?,
            }
        })
    }

    /// `[terrain]` or `[surface]`.
    fn height_model(
        &mut self,
        raw: &RawRaster,
        table: &str,
        english: Option<&str>,
        own_endpoints: bool,
    ) -> Option<HeightModel> {
        let kind = match self.kind_of(
            raw.kind.as_ref(),
            raw.backend.as_ref(),
            table,
            "manifest.kind",
            &["wcs"],
        )? {
            Ok(kind) => kind,
            Err(name) => {
                // A terrain model without an orthophoto states the endpoints of its backend.
                let names = if own_endpoints && table == "terrain" {
                    endpoint_names(&name)
                } else {
                    &[]
                };
                let mut absent = vec![
                    "label",
                    "url",
                    "layer",
                    "coverage",
                    "crs",
                    "params",
                    "max_px",
                    "multipart",
                    "envelope",
                    "max_m",
                    "nodata",
                    "date",
                    "source_label",
                ];
                if names.is_empty() {
                    absent.push("endpoints");
                }
                let fine = self.absent_of_raster(raw, table, "a backend", &absent);
                let mut config = RasterConfig::default();
                if !names.is_empty() {
                    config.endpoints = self
                        .endpoints(raw.endpoints.as_ref(), table, names)
                        .unwrap_or_default();
                }
                return fine.then_some(HeightModel::Backend { name, config });
            }
        };
        let at = kind.span();
        let kind = "kind `wcs` of a height model";
        let mut fine =
            self.absent_of_raster(raw, table, kind, &["layer", "crs", "max_px", "endpoints"]);
        if table != "terrain" {
            fine &= self.absent_of_raster(raw, table, "this table", &["source_label"]);
        }
        let key = |name: &str| format!("{table}.{name}");
        let url = self
            .required(raw.url.as_ref(), &at, &key("url"), kind)
            .and_then(|url| self.url(url, &key("url")));
        let coverage = self
            .required(raw.coverage.as_ref(), &at, &key("coverage"), kind)
            .and_then(|name| {
                self.matching(
                    name,
                    &key("coverage"),
                    "manifest.value",
                    is_layer,
                    "the name of a coverage: letters, digits and `_.:-`",
                )
            });
        let params = self.params(raw.params.as_ref(), &key("params"));
        let label = self.label(
            raw,
            table,
            english.map(|name| format!("{table} model ({name} WCS)")),
        );
        let envelope = self
            .required(raw.envelope.as_ref(), &at, &key("envelope"), kind)
            .and_then(|value| self.envelope(value, &key("envelope")));
        let max_m = self
            .required(raw.max_m.as_ref(), &at, &key("max_m"), kind)
            .and_then(|value| self.number(value, &key("max_m"), 99.0..20_000.0));
        let nodata = match raw.nodata.as_ref() {
            Some(value) if value.get_ref().is_finite() => Some(Some(*value.get_ref() as f32)),
            Some(value) => {
                self.fail(
                    "manifest.value",
                    &value.span(),
                    &key("nodata"),
                    "the value of the cells without data is a number".to_string(),
                );
                None
            }
            None => Some(None),
        };
        let date = self.date(raw.date.as_ref(), table, false);
        let source_label = match raw.source_label.as_ref().filter(|_| table == "terrain") {
            Some(label) => self
                .matching(
                    label,
                    &key("source_label"),
                    "manifest.value",
                    |text| text.len() >= 2 && is_slug(text, 40),
                    "a label: lower-case letters, digits and hyphens",
                )
                .map(Some),
            None => Some(None),
        };
        fine.then_some(HeightModel::Wcs {
            label: label?,
            url: url?,
            coverage: coverage?,
            params: params?,
            multipart: raw.multipart.as_ref().is_some_and(|value| *value.get_ref()),
            envelope: envelope?,
            max_m: max_m?,
            nodata: nodata?,
            date: date?,
            source_label: source_label?,
        })
    }

    /// `date` of the raster table `table`; `wms` says whether the table is a WMS, which alone
    /// can be asked for feature info.
    fn date(
        &mut self,
        raw: Option<&Spanned<RawDate>>,
        table: &str,
        wms: bool,
    ) -> Option<DateSource> {
        let Some(raw) = raw else {
            return Some(DateSource::None);
        };
        let table = format!("{table}.date");
        let at = raw.span();
        let raw = raw.get_ref();
        let key = |name: &str| format!("{table}.{name}");
        let kinds = ["none", "wfs-geojson", "stac-newest", "wms-featureinfo"];
        let Some(kind) = raw.kind.as_ref() else {
            // A table without `kind` has a place, unlike a missing table.
            self.fail(
                "manifest.missing-key",
                &at,
                &key("kind"),
                "a date lookup says its `kind`",
            );
            return None;
        };
        if !kinds.contains(&kind.get_ref().as_str()) {
            self.fail(
                "manifest.date-kind",
                &kind.span(),
                &key("kind"),
                format!("the kind of a date lookup is one of {}", kinds.join(", ")),
            );
            return None;
        }
        let at = kind.span();
        let name = kind.get_ref().as_str();
        let of_kind = format!("kind `{name}`");
        let of_kind = of_kind.as_str();
        // Which of url, layer, field and format the kind has.
        let (has_url, has_layer, has_field, has_format) = match name {
            "wfs-geojson" => (true, true, true, true),
            "stac-newest" => (true, false, false, false),
            "wms-featureinfo" => (false, true, true, false),
            _ => (false, false, false, false),
        };
        if name == "wms-featureinfo" && !wms {
            self.fail(
                "manifest.date-kind",
                &at,
                &key("kind"),
                "`wms-featureinfo` asks the WMS of an orthophoto of kind `wms`",
            );
            return None;
        }
        let mut fine = true;
        let mut pick = |check: &mut Self, value: Option<&Text>, has: bool, name: &str| {
            if has {
                check.required(value, &at, &key(name), of_kind).cloned()
            } else {
                fine &= check.absent(value, &key(name), of_kind).is_some();
                None
            }
        };
        let url = pick(self, raw.url.as_ref(), has_url, "url");
        let layer = pick(self, raw.layer.as_ref(), has_layer, "layer");
        let field = pick(self, raw.field.as_ref(), has_field, "field");
        let format = pick(self, raw.format.as_ref(), has_format, "format");
        let url = url.and_then(|url| self.url(&url, &key("url")));
        let layer = layer.and_then(|layer| {
            let (rule, expected): (fn(&str) -> bool, _) = if name == "wfs-geojson" {
                (is_type_name, "the name of a feature type")
            } else {
                (is_layer, "the name of a layer: letters, digits and `_.:-`")
            };
            self.matching(&layer, &key("layer"), "manifest.value", rule, expected)
        });
        let field = field.and_then(|field| {
            self.matching(
                &field,
                &key("field"),
                "manifest.value",
                is_field,
                "the name of a field",
            )
        });
        let format = format.and_then(|format| match format.get_ref().as_str() {
            "DD.MM.YYYY" => Some(DateFormat::DayMonthYear),
            "YYYY-MM-DD" => Some(DateFormat::Iso),
            _ => {
                self.fail(
                    "manifest.value",
                    &format.span(),
                    &key("format"),
                    "a date format is `DD.MM.YYYY` or `YYYY-MM-DD`",
                );
                None
            }
        });
        if !fine {
            return None;
        }
        Some(match name {
            "wfs-geojson" => DateSource::WfsGeoJson {
                url: url?,
                layer: layer?,
                field: field?,
                format: format?,
            },
            "stac-newest" => DateSource::StacNewest { url: url? },
            "wms-featureinfo" => DateSource::WmsFeatureInfo {
                layer: layer?,
                field: field?,
            },
            _ => DateSource::None,
        })
    }

    fn nas_services(&mut self, raw: &[RawNas], adapter: Option<Crs>) -> Option<Vec<Nas>> {
        let mut fine = true;
        let mut models_seen: Vec<NasModel> = Vec::new();
        let mut services = Vec::new();
        for service in raw {
            let name = self.text(&service.name, "extra.nas.name", "manifest.value", 80);
            let url = self.url(&service.url, "extra.nas.url");
            let crs = self.service_crs(service.crs.as_ref(), "extra.nas.crs", adapter);
            let max_count = self.integer(&service.max_count, "extra.nas.max_count", 1, 1_000_000);
            let max_bytes = self.integer(
                &service.max_bytes,
                "extra.nas.max_bytes",
                1,
                MAX_ANSWER_BYTES,
            );
            let model = match &service.model {
                Some(model) => self
                    .matching(
                        model,
                        "extra.nas.model",
                        "manifest.value",
                        |text| matches!(text, "alkis" | "basis-dlm"),
                        "a model: `alkis` or `basis-dlm`",
                    )
                    .map(|model| match model.as_str() {
                        "basis-dlm" => NasModel::BasisDlm,
                        _ => NasModel::Alkis,
                    }),
                None => Some(NasModel::Alkis),
            };
            // A layer of the other model would never be asked for.
            let served = model.unwrap_or(NasModel::Alkis);
            // A state may serve its cadastre and its landscape model (Hesse), each once.
            if models_seen.contains(&served) {
                self.fail(
                    "manifest.value",
                    &service.name.span(),
                    "extra.nas",
                    "a region has one NAS service per model; this is a second one of its model",
                );
                fine = false;
            }
            models_seen.push(served);
            let of_model = |file: &str| NasModel::of_layer(file) == served;
            let mut layers = Some(Vec::new());
            for layer in service.layers.iter().flatten() {
                let layer = self.matching(
                    layer,
                    "extra.nas.layers",
                    "manifest.value",
                    |text| of_model(text) && NAS_LAYERS.iter().any(|known| known.file == text),
                    &format!(
                        "a NAS layer of the model; its layers are {}",
                        NAS_LAYERS
                            .iter()
                            .map(|known| known.file)
                            .filter(|file| of_model(file))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
                layers = layers.zip(layer).map(|(mut all, layer)| {
                    all.push(layer);
                    all
                });
            }
            // The Shape schema is known for the landscape model only (ADR 0147).
            let schema = match &service.schema {
                Some(schema) => self
                    .matching(
                        schema,
                        "extra.nas.schema",
                        "manifest.value",
                        |text| match text {
                            "nas" => true,
                            "shape" | "forest-roads" => served == NasModel::BasisDlm,
                            _ => false,
                        },
                        "a schema: `nas`, or `shape` or `forest-roads` for a service of the \
                         model `basis-dlm`",
                    )
                    .map(|schema| match schema.as_str() {
                        "shape" => NasSchema::Shape,
                        "forest-roads" => NasSchema::ForestRoads,
                        _ => NasSchema::Nas,
                    }),
                None => Some(NasSchema::Nas),
            };
            // The one feature type of the forest road network (ADR 0155), and only there.
            let type_name = match (&service.type_name, schema) {
                (Some(type_name), Some(NasSchema::ForestRoads)) => self
                    .matching(
                        type_name,
                        "extra.nas.type_name",
                        "manifest.value",
                        is_type_name,
                        "the name of a feature type, as in `Forstwirtschaft:Forstwegenetz`",
                    )
                    .map(Some),
                (None, Some(NasSchema::ForestRoads)) => {
                    self.fail(
                        "manifest.missing-key",
                        &service.name.span(),
                        "extra.nas.type_name",
                        "the schema `forest-roads` needs the feature type of the road network",
                    );
                    None
                }
                (Some(type_name), Some(_)) => {
                    self.fail(
                        "manifest.value",
                        &type_name.span(),
                        "extra.nas.type_name",
                        "a feature type is for the schema `forest-roads` only",
                    );
                    None
                }
                (None, Some(_)) => Some(None),
                // The schema has its finding already.
                (_, None) => None,
            };
            let namespaces = match &service.namespaces {
                Some(namespaces) => self
                    .matching(
                        namespaces,
                        "extra.nas.namespaces",
                        "manifest.value",
                        is_namespaces,
                        "a list of namespaces: letters, digits and `_.:/(),=-`",
                    )
                    .map(Some),
                None => Some(None),
            };
            let built = (|| {
                Some(Nas {
                    name: name?,
                    url: url?,
                    crs: crs?,
                    max_count: u32::try_from(max_count?).ok()?,
                    max_bytes: u64::try_from(max_bytes?).ok()?,
                    layers: match &service.layers {
                        Some(_) => Some(layers.clone()?),
                        None => None,
                    },
                    namespaces: namespaces?,
                    model: model?,
                    schema: schema?,
                    type_name: type_name?,
                })
            })();
            match built {
                Some(built) => services.push(built),
                None => fine = false,
            }
        }
        fine.then_some(services)
    }

    /// The format of a tree cadastre with the position fields it needs (ADR 0065): the export
    /// asks the position by a field, an OGC API collection has it in the geometry, a CSV file in
    /// two columns. A position key the format does not use is refused.
    fn tree_format(&mut self, trees: &RawTrees) -> Option<TreeFormat> {
        let format = trees.format.get_ref().as_str();
        let keys: [(&str, &Option<Text>, bool); 6] = [
            (
                "geo_field",
                &trees.geo_field,
                format == "ods-geojson-export",
            ),
            ("x_field", &trees.x_field, format == "csv"),
            ("y_field", &trees.y_field, format == "csv"),
            ("separator", &trees.separator, format == "csv"),
            ("type_name", &trees.type_name, format == "wfs-geojson"),
            (
                "output_format",
                &trees.output_format,
                format == "wfs-geojson",
            ),
        ];
        if !matches!(
            format,
            "ods-geojson-export" | "ogc-api" | "csv" | "wfs-geojson"
        ) {
            self.fail(
                "manifest.kind",
                &trees.format.span(),
                "extra.trees.format",
                "a tree cadastre is read as `ods-geojson-export`, `ogc-api`, `csv` or `wfs-geojson`",
            );
            return None;
        }
        let mut fine = true;
        for (key, value, needed) in keys {
            match (value, needed) {
                (None, true) => {
                    self.fail(
                        "manifest.value",
                        &trees.format.span(),
                        &format!("extra.trees.{key}"),
                        format!("the format `{format}` needs `{key}`"),
                    );
                    fine = false;
                }
                (Some(value), false) => {
                    self.fail(
                        "manifest.value",
                        &value.span(),
                        &format!("extra.trees.{key}"),
                        format!("the format `{format}` has no `{key}`"),
                    );
                    fine = false;
                }
                _ => {}
            }
        }
        if !fine {
            return None;
        }
        let field = |check: &mut Self, value: &Option<Text>, key: &str| {
            check.matching(
                value.as_ref()?,
                &format!("extra.trees.{key}"),
                "manifest.value",
                is_field,
                "the name of a field",
            )
        };
        Some(match format {
            "ods-geojson-export" => TreeFormat::OdsGeoJsonExport {
                geo_field: Cow::Owned(field(self, &trees.geo_field, "geo_field")?),
            },
            "ogc-api" => TreeFormat::OgcApiItems,
            "wfs-geojson" => {
                let type_name = self.matching(
                    trees.type_name.as_ref()?,
                    "extra.trees.type_name",
                    "manifest.value",
                    |text| !text.contains(' ') && is_field(text.replace(':', "_").as_str()),
                    "a feature type, such as `OpenData:Baeume`",
                );
                let output_format = self.matching(
                    trees.output_format.as_ref()?,
                    "extra.trees.output_format",
                    "manifest.value",
                    |text| {
                        (1..=40).contains(&text.len())
                            && text
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"/+-.;=".contains(&b))
                    },
                    "an output format, such as `application/json` or `GEOJSON`",
                );
                TreeFormat::WfsGeoJson {
                    type_name: Cow::Owned(type_name?),
                    output_format: Cow::Owned(output_format?),
                }
            }
            _ => {
                let x_field = field(self, &trees.x_field, "x_field");
                let y_field = field(self, &trees.y_field, "y_field");
                let separator = self
                    .matching(
                        trees.separator.as_ref()?,
                        "extra.trees.separator",
                        "manifest.value",
                        |text| text.chars().count() == 1 && !text.contains(['"', '\n']),
                        "one character, such as `;` or `,`",
                    )
                    .and_then(|text| text.chars().next());
                TreeFormat::Csv {
                    x_field: Cow::Owned(x_field?),
                    y_field: Cow::Owned(y_field?),
                    separator: separator?,
                }
            }
        })
    }

    fn tree_cadastres(&mut self, raw: &[RawTrees], adapter: Option<Crs>) -> Option<Vec<Trees>> {
        let mut fine = true;
        if raw.len() > 32 {
            self.fail(
                "manifest.value",
                &raw[32].id.span(),
                "extra.trees",
                "more than 32 tree cadastres",
            );
            fine = false;
        }
        let mut cadastres: Vec<Trees> = Vec::new();
        for trees in raw {
            let id = self.matching(
                &trees.id,
                "extra.trees.id",
                "manifest.value",
                |text| text.len() >= 2 && is_slug(text, 32),
                "the id of a tree cadastre: lower-case letters, digits and hyphens",
            );
            let name = self.text(&trees.name, "extra.trees.name", "manifest.value", 80);
            let crs = self.service_crs(trees.crs.as_ref(), "extra.trees.crs", adapter);
            let envelope = self.envelope(&trees.envelope, "extra.trees.envelope");
            let field = "the name of a field";
            let format = self.tree_format(trees);
            let mut endpoints = Some(Vec::new());
            if !(1..=8).contains(&trees.endpoints.len()) {
                self.fail(
                    "manifest.value",
                    &trees.id.span(),
                    "extra.trees.endpoints",
                    "a tree cadastre has 1 to 8 endpoints",
                );
                endpoints = None;
            }
            for endpoint in &trees.endpoints {
                let url = self.url(endpoint, "extra.trees.endpoints");
                endpoints = endpoints.zip(url).map(|(mut all, url)| {
                    all.push(url);
                    all
                });
            }
            let name_of = |check: &mut Self, value: &Text, key: &str| {
                check.matching(
                    value,
                    &format!("extra.trees.fields.{key}"),
                    "manifest.value",
                    is_field,
                    field,
                )
            };
            let kind = name_of(self, &trees.fields.kind, "kind");
            let tree_id = name_of(self, &trees.fields.id, "id");
            let date = match &trees.fields.date {
                Some(date) => name_of(self, date, "date").map(Some),
                None => Some(None),
            };
            let species = match &trees.fields.species {
                Some(species) => name_of(self, species, "species").map(Some),
                None => Some(None),
            };
            let crown = match &trees.fields.crown {
                Some(crown) => name_of(self, crown, "crown").map(Some),
                None => Some(None),
            };
            let gone = match &trees.fields.gone {
                Some(gone) => name_of(self, gone, "gone").map(Some),
                None => Some(None),
            };
            let mut skipped_kinds = Some(Vec::new());
            if trees.skipped_kinds.len() > 16 {
                self.fail(
                    "manifest.value",
                    &trees.skipped_kinds[16].span(),
                    "extra.trees.skipped_kinds",
                    "more than 16 kinds",
                );
                skipped_kinds = None;
            }
            for kind in &trees.skipped_kinds {
                let kind = self.text(kind, "extra.trees.skipped_kinds", "manifest.value", 80);
                skipped_kinds = skipped_kinds.zip(kind).map(|(mut all, kind)| {
                    all.push(kind);
                    all
                });
            }
            let attribution = self.credit(&trees.attribution, "extra.trees.attribution", 400);
            let max_bytes = self.integer(
                &trees.max_bytes,
                "extra.trees.max_bytes",
                1,
                MAX_ANSWER_BYTES,
            );
            let built = (|| {
                Some(Trees {
                    id: id?,
                    name: name?,
                    crs: crs?,
                    envelope: envelope?,
                    format: format?,
                    endpoints: endpoints?,
                    fields: TreeFields {
                        kind: kind?,
                        id: tree_id?,
                        date: date?,
                        species: species?,
                        crown: crown?,
                        gone: gone?,
                    },
                    skipped_kinds: skipped_kinds?,
                    attribution: attribution?,
                    max_bytes: u64::try_from(max_bytes?).ok()?,
                })
            })();
            match built {
                Some(built) => {
                    if cadastres.iter().any(|other| other.id == built.id) {
                        self.fail(
                            "manifest.value",
                            &trees.id.span(),
                            "extra.trees.id",
                            format!("two tree cadastres have the id `{}`", built.id),
                        );
                        fine = false;
                    }
                    cadastres.push(built);
                }
                None => fine = false,
            }
        }
        fine.then_some(cadastres)
    }

    /// `[[permits.wfs]]`, `[[permits.shapefile]]`, `[[permits.geojson]]` and
    /// `[[permits.getfeatureinfo]]`: the sources of the permit notes (issue #273). A shapefile
    /// source has the keys of a WFS one, but `url` is a zip, `crs` the CRS of its positions and
    /// its one layer has no feature type; it has no `output_format`, `gml`, `native_crs` or
    /// `offices`. A GeoJSON source is the same with one GeoJSON file as `url`. A source asked at points has no `url`
    /// either: every layer names its WMS (`url`, `wms_layers`, `one`) and has no feature type.
    fn permit_sources(
        &mut self,
        wfs: &[RawPermitWfs],
        shapefiles: &[RawPermitWfs],
        geojson: &[RawPermitWfs],
        arcgis: &[RawPermitWfs],
        points: &[RawPermitWfs],
    ) -> Option<Vec<DeclaredWfs>> {
        let mut fine = true;
        let all: Vec<(&RawPermitWfs, PermitKind)> = wfs
            .iter()
            .map(|source| (source, PermitKind::Wfs))
            .chain(
                shapefiles
                    .iter()
                    .map(|source| (source, PermitKind::Shapefile)),
            )
            .chain(geojson.iter().map(|source| (source, PermitKind::GeoJson)))
            .chain(arcgis.iter().map(|source| (source, PermitKind::Arcgis)))
            .chain(points.iter().map(|source| (source, PermitKind::Points)))
            .collect();
        if all.len() > 12 {
            self.fail(
                "manifest.value",
                &all[12].0.key.span(),
                "permits.wfs",
                "more than 12 permit sources",
            );
            fine = false;
        }
        let mut sources: Vec<DeclaredWfs> = Vec::new();
        for (source, kind) in all {
            let shapefile = kind == PermitKind::Shapefile;
            let geojson = kind == PermitKind::GeoJson;
            // A file of the whole state: one layer, a CRS of its own, no service keys.
            let single = shapefile || geojson;
            let points = kind == PermitKind::Points;
            // A map service that answers in WGS 84: no output format, GML or CRS to name.
            let rest = kind == PermitKind::Arcgis;
            let table = kind.table();
            let key = self.matching(
                &source.key,
                &format!("{table}.key"),
                "manifest.value",
                |text| is_slug(text, 40),
                "the key of a permit source: lower-case letters, digits and hyphens",
            );
            if let Some(key) = &key
                && sources.iter().any(|other| &other.key == key)
            {
                self.fail(
                    "manifest.value",
                    &source.key.span(),
                    &format!("{table}.key"),
                    format!("the key {key} is used by two permit sources"),
                );
                fine = false;
            }
            let label = self.wording(&source.label, &format!("{table}.label"), 200);
            let what = self.wording(&source.what, &format!("{table}.what"), 300);
            let gaps = match &source.gaps {
                Some(gaps) => self.wording(gaps, &format!("{table}.gaps"), 400).map(Some),
                None => Some(None),
            };
            let credit = self.text(
                &source.credit,
                &format!("{table}.credit"),
                "manifest.attribution",
                400,
            );
            let url = match (&source.url, points) {
                (Some(url), false) => self.url_with(url, &format!("{table}.url"), !single && !rest),
                (None, false) => {
                    self.fail(
                        "manifest.missing-key",
                        &source.key.span(),
                        "url",
                        format!("a {} needs `url`", kind.noun()),
                    );
                    None
                }
                (None, true) => Some(String::new()),
                (Some(url), true) => {
                    self.fail(
                        "manifest.unknown-key",
                        &url.span(),
                        "url",
                        "a source asked at points has no key `url`; its layers have one",
                    );
                    None
                }
            };
            let (output_format, native_crs, offices, gml) = if single || points || rest {
                let foreign = [
                    ("output_format", source.output_format.is_some()),
                    ("gml", source.gml.is_some()),
                    ("feature_info", source.feature_info.is_some()),
                    ("native_crs", source.native_crs.is_some()),
                    ("offices", source.offices.is_some()),
                    ("crs", (points || rest) && source.crs.is_some()),
                ];
                let mut clean = true;
                for (name, present) in foreign {
                    if present {
                        self.fail(
                            "manifest.unknown-key",
                            &source.key.span(),
                            name,
                            format!("a {} has no key `{name}`", kind.noun()),
                        );
                        clean = false;
                    }
                }
                if points || rest {
                    (
                        clean.then(String::new),
                        clean.then_some(None),
                        clean.then_some(None),
                        clean.then_some(false),
                    )
                } else {
                    let crs = match &source.crs {
                        Some(crs) => self
                            .crs(crs, &format!("{table}.crs"))
                            .map(|crs| Some(crs.epsg())),
                        None => {
                            self.fail(
                                "manifest.missing-key",
                                &source.key.span(),
                                "crs",
                                format!("a {} needs `crs`", kind.noun()),
                            );
                            None
                        }
                    };
                    (
                        clean.then(String::new),
                        crs,
                        clean.then_some(None),
                        clean.then_some(false),
                    )
                }
            } else {
                if source.crs.is_some() {
                    self.fail(
                        "manifest.unknown-key",
                        &source.key.span(),
                        "crs",
                        "a WFS source has no key `crs`; it has `native_crs`",
                    );
                    fine = false;
                }
                let output_format = match &source.output_format {
                    Some(format) => {
                        self.text(format, "permits.wfs.output_format", "manifest.value", 100)
                    }
                    None => {
                        self.fail(
                            "manifest.missing-key",
                            &source.key.span(),
                            "output_format",
                            "a WFS source needs `output_format`",
                        );
                        None
                    }
                };
                let native_crs = match &source.native_crs {
                    Some(crs) => self
                        .crs(crs, "permits.wfs.native_crs")
                        .map(|crs| Some(crs.epsg())),
                    None => Some(None),
                };
                let offices = match &source.offices {
                    Some(value) => self
                        .kebab::<DistrictOffices>(value, "permits.wfs.offices")
                        .map(Some),
                    None => Some(None),
                };
                let gml = source.gml.as_ref().is_some_and(|gml| *gml.get_ref());
                if source.feature_info.is_some() && (gml || source.native_crs.is_some()) {
                    self.fail(
                        "manifest.unknown-key",
                        &source.key.span(),
                        "feature_info",
                        "a source with `feature_info` has no `gml` or `native_crs`",
                    );
                    fine = false;
                }
                (output_format, native_crs, offices, Some(gml))
            };
            let note = match &source.note {
                Some(value) => self
                    .text(value, &format!("{table}.note"), "manifest.value", 600)
                    .map(Some),
                None => Some(None),
            };
            let mut sections = Some(Vec::new());
            if source.sections.is_empty() {
                self.fail(
                    "manifest.value",
                    &source.key.span(),
                    &format!("{table}.sections"),
                    "a permit source fills at least one section of the notes",
                );
                sections = None;
            }
            for section in &source.sections {
                let kind = self.kebab::<PermitSection>(section, &format!("{table}.sections"));
                sections = sections.zip(kind).map(|(mut all, kind)| {
                    all.push(kind);
                    all
                });
            }
            let mut layers = Some(Vec::new());
            let allowed = if single { 1..=1 } else { 1..=8 };
            if !allowed.contains(&source.layers.len()) {
                self.fail(
                    "manifest.value",
                    &source.key.span(),
                    &format!("{table}.layers"),
                    if single {
                        "a source that is one file has exactly one layer"
                    } else {
                        "a permit source has 1 to 8 layers"
                    },
                );
                layers = None;
            }
            for layer in &source.layers {
                let one = self.permit_layer(layer, kind);
                if let (Some(all), Some(one)) = (&layers, &one)
                    && all.iter().any(|other: &DeclaredLayer| other.key == one.key)
                {
                    self.fail(
                        "manifest.value",
                        &layer.key.span(),
                        "permits.wfs.layers.key",
                        format!("the key {} is used by two layers of one source", one.key),
                    );
                    layers = None;
                    continue;
                }
                layers = layers.zip(one).map(|(mut all, one)| {
                    all.push(one);
                    all
                });
            }
            match (
                key,
                label,
                what,
                gaps,
                credit,
                url,
                output_format,
                native_crs,
                offices,
                gml,
                note,
                sections,
                layers,
            ) {
                (
                    Some(key),
                    Some(label),
                    Some(what),
                    Some(gaps),
                    Some(credit),
                    Some(url),
                    Some(output_format),
                    Some(native_crs),
                    Some(offices),
                    Some(gml),
                    Some(note),
                    Some(sections),
                    Some(layers),
                ) => sources.push(DeclaredWfs {
                    key,
                    label,
                    what,
                    credit,
                    gaps,
                    sections,
                    url,
                    output_format,
                    shapefile,
                    geojson,
                    arcgis: rest,
                    getfeatureinfo: points,
                    feature_info: source.feature_info.as_ref().is_some_and(|f| *f.get_ref()),
                    gml,
                    native_crs,
                    offices,
                    note,
                    layers,
                }),
                _ => fine = false,
            }
        }
        fine.then_some(sources)
    }

    fn wording(&mut self, raw: &RawWording, key: &str, longest: usize) -> Option<DeclaredWording> {
        let en = self.text(&raw.en, &format!("{key}.en"), "manifest.value", longest);
        let de = self.text(&raw.de, &format!("{key}.de"), "manifest.value", longest);
        Some(DeclaredWording { en: en?, de: de? })
    }

    /// The finding for a value that is none of the names this freemapper knows.
    fn unknown_name(&mut self, value: &Text, key: &str) {
        let shown: String = value
            .get_ref()
            .chars()
            .filter(|c| !c.is_control())
            .take(60)
            .collect();
        self.fail(
            "manifest.value",
            &value.span(),
            key,
            format!("`{shown}` is not a name this freemapper knows"),
        );
    }

    /// A value of an enumeration the program knows by its kebab-case name.
    fn kebab<T: serde::de::DeserializeOwned>(&mut self, value: &Text, key: &str) -> Option<T> {
        let named = T::deserialize(
            serde::de::value::StrDeserializer::<serde::de::value::Error>::new(value.get_ref()),
        );
        match named {
            Ok(kind) => Some(kind),
            Err(_) => {
                self.unknown_name(value, key);
                None
            }
        }
    }

    fn attribute(&mut self, value: &Text, key: &str) -> Option<String> {
        self.matching(
            value,
            key,
            "manifest.value",
            is_field,
            "the name of an attribute of the service",
        )
    }

    fn optional_attribute(&mut self, value: Option<&Text>, key: &str) -> Option<Option<String>> {
        match value {
            Some(value) => self.attribute(value, key).map(Some),
            None => Some(None),
        }
    }

    /// A key a reading needs.
    fn needed<'v>(
        &mut self,
        value: Option<&'v Text>,
        layer: &RawPermitLayer,
        key: &str,
    ) -> Option<&'v Text> {
        if value.is_none() {
            self.fail(
                "manifest.missing-key",
                &layer.reading.span(),
                key,
                format!("the reading `{}` needs `{key}`", layer.reading.get_ref()),
            );
        }
        value
    }

    /// The keys of `layer` that do not belong to its reading, as findings.
    fn foreign(&mut self, layer: &RawPermitLayer, allowed: &[&str]) -> bool {
        let given: [(&str, bool); 32] = [
            ("name", layer.name.is_some()),
            ("zone", layer.zone.is_some()),
            ("citation", layer.citation.is_some()),
            ("planned_attribute", layer.planned_attribute.is_some()),
            ("planned_value", layer.planned_value.is_some()),
            ("function", layer.function.is_some()),
            ("administration", layer.administration.is_some()),
            ("prefix", layer.prefix.is_some()),
            ("office", layer.office.is_some()),
            ("owner", layer.owner.is_some()),
            ("object", layer.object.is_some()),
            (
                "only_attribute",
                layer.only_attribute.is_some() || layer.only_values.is_some(),
            ),
            ("monument", layer.monument.is_some()),
            ("kind_from", layer.kind_from.is_some()),
            (
                "administration_attribute",
                layer.administration_attribute.is_some(),
            ),
            ("fallback", layer.fallback.is_some()),
            (
                "unit_attribute",
                layer.unit_attribute.is_some() || layer.unit_prefix.is_some(),
            ),
            ("authority", layer.authority.is_some()),
            ("planned_label", layer.planned_label.is_some()),
            ("name_form", layer.name_form.is_some()),
            ("dedication", layer.dedication.is_some()),
            (
                "owner_attribute",
                layer.owner_attribute.is_some() || layer.owners.is_some(),
            ),
            ("point_names", layer.point_names.is_some()),
            ("office_unless", layer.office_unless.is_some()),
            ("office_exceptions", layer.office_exceptions.is_some()),
            ("office_renames", layer.office_renames.is_some()),
            ("office_after", layer.office_after.is_some()),
            ("unit_after", layer.unit_after.is_some()),
            (
                "code_attribute",
                layer.code_attribute.is_some() || layer.codes.is_some(),
            ),
            (
                "water_prefix",
                layer.water_prefix.is_some()
                    || layer.water_length.is_some()
                    || layer.zone_after.is_some(),
            ),
            (
                "district_attribute",
                layer.district_attribute.is_some() || layer.districts.is_some(),
            ),
            (
                "link_attribute",
                layer.link_attribute.is_some() || layer.link_prefix.is_some(),
            ),
        ];
        let mut clean = true;
        for (name, present) in given {
            if present && !allowed.contains(&name) {
                self.fail(
                    "manifest.unknown-key",
                    &layer.reading.span(),
                    name,
                    format!(
                        "the reading `{}` has no key `{name}`",
                        layer.reading.get_ref()
                    ),
                );
                clean = false;
            }
        }
        clean
    }

    /// `office_unless` and `office_exceptions` of a layer.
    fn office_rules(&mut self, layer: &RawPermitLayer) -> Option<DeclaredOfficeRules> {
        let k = "permits.wfs.layers";
        let unless = match &layer.office_unless {
            Some(text) => self
                .text(text, &format!("{k}.office_unless"), "manifest.value", 60)
                .map(Some),
            None => Some(None),
        };
        let mut exceptions = Some(Vec::new());
        if let Some(list) = &layer.office_exceptions {
            if (1..=4).contains(&list.len()) {
                for exception in list {
                    let name = self.text(
                        &exception.name,
                        &format!("{k}.office_exceptions"),
                        "manifest.value",
                        100,
                    );
                    let prefix = self.text(
                        &exception.prefix,
                        &format!("{k}.office_exceptions"),
                        "manifest.value",
                        100,
                    );
                    exceptions = exceptions.zip(name.zip(prefix)).map(|(mut all, pair)| {
                        all.push(pair);
                        all
                    });
                }
            } else {
                self.fail(
                    "manifest.value",
                    &layer.reading.span(),
                    "office_exceptions",
                    "`office_exceptions` names 1 to 4 offices",
                );
                exceptions = None;
            }
        }
        let mut renames = Some(Vec::new());
        if let Some(list) = &layer.office_renames {
            if (1..=2).contains(&list.len()) {
                for rename in list {
                    let start = self.text(
                        &rename.starts_with,
                        &format!("{k}.office_renames"),
                        "manifest.value",
                        60,
                    );
                    let name = self.text(
                        &rename.name,
                        &format!("{k}.office_renames"),
                        "manifest.value",
                        100,
                    );
                    renames = renames.zip(start.zip(name)).map(|(mut all, pair)| {
                        all.push(pair);
                        all
                    });
                }
            } else {
                self.fail(
                    "manifest.value",
                    &layer.reading.span(),
                    "office_renames",
                    "`office_renames` names 1 or 2 offices",
                );
                renames = None;
            }
        }
        Some(DeclaredOfficeRules {
            renames: renames?,
            unless: unless?,
            exceptions: exceptions?,
        })
    }

    /// One entry of `codes`.
    fn function_code(&mut self, entry: &RawCode) -> Option<DeclaredCode> {
        let k = "permits.wfs.layers.codes";
        let code = self.text(&entry.code, &format!("{k}.code"), "manifest.value", 20);
        let kind = self.kebab::<ForestFunctionKind>(&entry.function, &format!("{k}.function"));
        let label = match &entry.label {
            Some(label) => self
                .text(label, &format!("{k}.label"), "manifest.value", 100)
                .map(Some),
            None => Some(None),
        };
        Some(DeclaredCode {
            code: code?,
            kind: kind?,
            label: label?,
        })
    }

    /// `url`, `wms_layers` and `one` of a layer of a source asked at points; no other layer has
    /// them.
    fn permit_query(
        &mut self,
        layer: &RawPermitLayer,
        points: bool,
    ) -> Option<Option<DeclaredQuery>> {
        if !points {
            let mut clean = true;
            for (name, present) in [
                ("url", layer.url.is_some()),
                ("wms_layers", layer.wms_layers.is_some()),
                ("one", layer.one.is_some()),
            ] {
                if present {
                    self.fail(
                        "manifest.unknown-key",
                        &layer.key.span(),
                        name,
                        format!("only a layer of a source asked at points has `{name}`"),
                    );
                    clean = false;
                }
            }
            return clean.then_some(None);
        }
        let url = match &layer.url {
            Some(url) => self.url_with(url, "permits.getfeatureinfo.layers.url", false),
            None => {
                self.fail(
                    "manifest.missing-key",
                    &layer.key.span(),
                    "url",
                    "a layer of a source asked at points needs `url`",
                );
                None
            }
        };
        let layers = match &layer.wms_layers {
            Some(layers) => self.matching(
                layers,
                "permits.getfeatureinfo.layers.wms_layers",
                "manifest.value",
                |text| {
                    text.len() <= 200
                        && text.split(',').count() <= 24
                        && text.split(',').all(is_layer)
                },
                "up to 24 names of layers of the WMS, separated by commas",
            ),
            None => {
                self.fail(
                    "manifest.missing-key",
                    &layer.key.span(),
                    "wms_layers",
                    "a layer of a source asked at points needs `wms_layers`",
                );
                None
            }
        };
        let one = layer.one.as_ref().is_some_and(|one| *one.get_ref());
        Some(Some(DeclaredQuery {
            url: url?,
            layers: layers?,
            one,
        }))
    }

    fn permit_layer(&mut self, layer: &RawPermitLayer, kind: PermitKind) -> Option<DeclaredLayer> {
        let points = kind == PermitKind::Points;
        let key = self.matching(
            &layer.key,
            "permits.wfs.layers.key",
            "manifest.value",
            |text| is_slug(text, 40),
            "the key of a layer: lower-case letters, digits and hyphens",
        );
        let arcgis = kind == PermitKind::Arcgis;
        let type_name = match (
            &layer.type_name,
            !matches!(kind, PermitKind::Wfs | PermitKind::Arcgis),
        ) {
            (Some(name), false) if arcgis => self.matching(
                name,
                "permits.arcgis.layers.type_name",
                "manifest.value",
                |text| (1..=4).contains(&text.len()) && text.chars().all(|c| c.is_ascii_digit()),
                "the number of the layer in the map service",
            ),
            (Some(name), false) => self.matching(
                name,
                "permits.wfs.layers.type_name",
                "manifest.value",
                is_permit_type_name,
                "a feature type, with or without a prefix",
            ),
            (None, false) => {
                self.fail(
                    "manifest.missing-key",
                    &layer.key.span(),
                    "type_name",
                    format!("a layer of a {} needs `type_name`", kind.noun()),
                );
                None
            }
            (None, true) => Some(String::new()),
            (Some(name), true) => {
                self.fail(
                    "manifest.unknown-key",
                    &name.span(),
                    "type_name",
                    format!("the layer of a {} has no feature type", kind.noun()),
                );
                None
            }
        };
        let query = self.permit_query(layer, points);
        let k = "permits.wfs.layers";
        let reading = match layer.reading.get_ref().as_str() {
            "water" => {
                let clean = self.foreign(
                    layer,
                    &[
                        "name",
                        "zone",
                        "citation",
                        "planned_attribute",
                        "planned_value",
                        "planned_label",
                        "authority",
                        "name_form",
                    ],
                );
                let planned_label = match &layer.planned_label {
                    Some(_) if layer.planned_attribute.is_none() => {
                        self.fail(
                            "manifest.missing-key",
                            &layer.reading.span(),
                            "planned_attribute",
                            "`planned_label` needs `planned_attribute` and `planned_value`",
                        );
                        None
                    }
                    Some(label) => self
                        .text(label, &format!("{k}.planned_label"), "manifest.value", 60)
                        .map(Some),
                    None => Some(None),
                };
                let authority =
                    self.optional_attribute(layer.authority.as_ref(), &format!("{k}.authority"));
                let register_names = match &layer.name_form {
                    None => Some(false),
                    Some(form) if form.get_ref() == "register" => Some(true),
                    Some(form) => {
                        self.fail(
                            "manifest.value",
                            &form.span(),
                            &format!("{k}.name_form"),
                            "the only form of a name is `register`",
                        );
                        None
                    }
                };
                let name = self
                    .needed(layer.name.as_ref(), layer, "name")
                    .and_then(|v| self.attribute(v, &format!("{k}.name")));
                let zone = self
                    .needed(layer.zone.as_ref(), layer, "zone")
                    .and_then(|v| self.attribute(v, &format!("{k}.zone")));
                let citation =
                    self.optional_attribute(layer.citation.as_ref(), &format!("{k}.citation"));
                let planned = match (&layer.planned_attribute, &layer.planned_value) {
                    (None, None) => Some(None),
                    (Some(attribute), Some(value)) => {
                        let attribute =
                            self.attribute(attribute, &format!("{k}.planned_attribute"));
                        let value =
                            self.text(value, &format!("{k}.planned_value"), "manifest.value", 100);
                        attribute.zip(value).map(Some)
                    }
                    _ => {
                        self.fail(
                            "manifest.missing-key",
                            &layer.reading.span(),
                            "planned_attribute",
                            "`planned_attribute` and `planned_value` come together",
                        );
                        None
                    }
                };
                match (
                    clean,
                    name,
                    zone,
                    citation,
                    planned,
                    planned_label,
                    authority,
                    register_names,
                ) {
                    (
                        true,
                        Some(name),
                        Some(zone),
                        Some(citation),
                        Some(planned),
                        Some(planned_label),
                        Some(authority),
                        Some(register_names),
                    ) => Some(DeclaredReading::Water {
                        name,
                        zone,
                        citation,
                        planned,
                        planned_label,
                        authority,
                        register_names,
                    }),
                    _ => None,
                }
            }
            "function" => {
                let clean = self.foreign(layer, &["function", "name"]);
                let kind = self
                    .needed(layer.function.as_ref(), layer, "function")
                    .and_then(|v| self.kebab::<ForestFunctionKind>(v, &format!("{k}.function")));
                let name = self.optional_attribute(layer.name.as_ref(), &format!("{k}.name"));
                match (clean, kind, name) {
                    (true, Some(kind), Some(name)) => {
                        Some(DeclaredReading::Function { kind, name })
                    }
                    _ => None,
                }
            }
            reading @ ("unit" | "state-forest") => {
                let clean = if reading == "unit" {
                    self.foreign(
                        layer,
                        &[
                            "administration",
                            "administration_attribute",
                            "prefix",
                            "office",
                            "unit_attribute",
                            "office_unless",
                            "office_exceptions",
                            "office_renames",
                            "office_after",
                            "unit_after",
                        ],
                    )
                } else {
                    self.foreign(
                        layer,
                        &[
                            "owner",
                            "prefix",
                            "office",
                            "office_unless",
                            "office_exceptions",
                            "office_renames",
                        ],
                    )
                };
                let rules = self.office_rules(layer);
                let (label_key, label) = if reading == "unit" {
                    ("administration", layer.administration.as_ref())
                } else {
                    ("owner", layer.owner.as_ref())
                };
                let label = self
                    .needed(label, layer, label_key)
                    .and_then(|v| self.text(v, &format!("{k}.{label_key}"), "manifest.value", 100));
                let prefix = self
                    .needed(layer.prefix.as_ref(), layer, "prefix")
                    .and_then(|v| self.text(v, &format!("{k}.prefix"), "manifest.value", 100));
                let office = self
                    .needed(layer.office.as_ref(), layer, "office")
                    .and_then(|v| self.attribute(v, &format!("{k}.office")));
                let unit = match (&layer.unit_attribute, &layer.unit_prefix) {
                    (None, None) => Some(None),
                    (Some(attribute), Some(prefix)) => {
                        let attribute = self.attribute(attribute, &format!("{k}.unit_attribute"));
                        let prefix =
                            self.text(prefix, &format!("{k}.unit_prefix"), "manifest.value", 100);
                        attribute.zip(prefix).map(Some)
                    }
                    _ => {
                        self.fail(
                            "manifest.missing-key",
                            &layer.reading.span(),
                            "unit_attribute",
                            "`unit_attribute` and `unit_prefix` come together",
                        );
                        None
                    }
                };
                let administration_from = self.optional_attribute(
                    layer.administration_attribute.as_ref(),
                    &format!("{k}.administration_attribute"),
                );
                // A marker may be a space, which `text` refuses as empty.
                let mut marker = |value: &Option<Text>, name: &str| match value {
                    Some(v) if (1..=40).contains(&v.get_ref().chars().count()) => {
                        Some(Some(v.get_ref().clone()))
                    }
                    Some(v) => {
                        self.fail(
                            "manifest.value",
                            &v.span(),
                            &format!("{k}.{name}"),
                            "a marker has 1 to 40 characters",
                        );
                        None
                    }
                    None => Some(None),
                };
                let office_after = marker(&layer.office_after, "office_after");
                let unit_after = marker(&layer.unit_after, "unit_after");
                let markers = office_after.zip(unit_after);
                match (
                    clean,
                    label,
                    prefix,
                    office,
                    administration_from,
                    unit,
                    rules,
                    markers,
                ) {
                    (
                        true,
                        Some(label),
                        Some(prefix),
                        Some(office),
                        Some(administration_from),
                        Some(unit),
                        Some(rules),
                        Some((office_after, unit_after)),
                    ) if reading == "unit" => Some(DeclaredReading::Unit {
                        administration: label,
                        administration_from,
                        prefix,
                        office,
                        office_after,
                        unit_after,
                        unit,
                        rules,
                    }),
                    (true, Some(label), Some(prefix), Some(office), _, _, Some(rules), _) => {
                        Some(DeclaredReading::StateForest {
                            owner: label,
                            prefix,
                            office,
                            rules,
                        })
                    }
                    _ => None,
                }
            }
            "district" => {
                let clean = self.foreign(layer, &["name"]);
                let name = self
                    .needed(layer.name.as_ref(), layer, "name")
                    .and_then(|v| self.attribute(v, &format!("{k}.name")));
                match (clean, name) {
                    (true, Some(name)) => Some(DeclaredReading::District { name }),
                    _ => None,
                }
            }
            "green-space" => {
                let clean = self.foreign(
                    layer,
                    &[
                        "name",
                        "fallback",
                        "district_attribute",
                        "dedication",
                        "name_form",
                    ],
                );
                let park_names = match &layer.name_form {
                    None => Some(false),
                    Some(form) if form.get_ref() == "park" => Some(true),
                    Some(form) => {
                        self.fail(
                            "manifest.value",
                            &form.span(),
                            &format!("{k}.name_form"),
                            "the only form of a green space's name is `park`",
                        );
                        None
                    }
                };
                let dedication =
                    self.optional_attribute(layer.dedication.as_ref(), &format!("{k}.dedication"));
                let name = self
                    .needed(layer.name.as_ref(), layer, "name")
                    .and_then(|v| self.attribute(v, &format!("{k}.name")));
                let fallback =
                    self.optional_attribute(layer.fallback.as_ref(), &format!("{k}.fallback"));
                let district = match (&layer.district_attribute, &layer.districts) {
                    (None, None) => Some(None),
                    (Some(attribute), None) => self
                        .attribute(attribute, &format!("{k}.district_attribute"))
                        .map(|attribute| Some((attribute, Vec::new()))),
                    (Some(attribute), Some(names)) if (1..=16).contains(&names.len()) => {
                        let attribute =
                            self.attribute(attribute, &format!("{k}.district_attribute"));
                        let mut all = Some(Vec::new());
                        for name in names {
                            let name =
                                self.text(name, &format!("{k}.districts"), "manifest.value", 100);
                            all = all.zip(name).map(|(mut all, name)| {
                                all.push(name);
                                all
                            });
                        }
                        attribute.zip(all).map(Some)
                    }
                    _ => {
                        self.fail(
                            "manifest.value",
                            &layer.reading.span(),
                            "district_attribute",
                            "`districts` comes with `district_attribute` and holds 1 to 16 names",
                        );
                        None
                    }
                };
                match (clean, name, fallback, district, dedication, park_names) {
                    (
                        true,
                        Some(name),
                        Some(fallback),
                        Some(district),
                        Some(dedication),
                        Some(park_names),
                    ) => Some(DeclaredReading::GreenSpace {
                        name,
                        fallback,
                        district,
                        dedication,
                        park_names,
                    }),
                    _ => None,
                }
            }
            "playground" => {
                let clean = self.foreign(layer, &[]);
                clean.then_some(DeclaredReading::Playground)
            }
            "owner" => {
                let clean = self.foreign(layer, &["owner_attribute"]);
                let owner = self
                    .needed(layer.owner_attribute.as_ref(), layer, "owner_attribute")
                    .and_then(|v| self.attribute(v, &format!("{k}.owner_attribute")));
                let mut named = Some(Vec::new());
                match &layer.owners {
                    Some(names) if (1..=8).contains(&names.len()) => {
                        for name in names {
                            let name =
                                self.text(name, &format!("{k}.owners"), "manifest.value", 100);
                            named = named.zip(name).map(|(mut all, name)| {
                                all.push(name);
                                all
                            });
                        }
                    }
                    _ => {
                        self.fail(
                            "manifest.value",
                            &layer.reading.span(),
                            "owners",
                            "`owners` names 1 to 8 owners",
                        );
                        named = None;
                    }
                }
                match (clean, owner, named) {
                    (true, Some(owner), Some(named)) => {
                        Some(DeclaredReading::Owner { owner, named })
                    }
                    _ => None,
                }
            }
            "object" => {
                let clean = self.foreign(
                    layer,
                    &[
                        "object",
                        "name",
                        "citation",
                        "only_attribute",
                        "point_names",
                    ],
                );
                let mut point_names = Some(Vec::new());
                if let Some(names) = &layer.point_names {
                    if (1..=4).contains(&names.len()) {
                        for name in names {
                            let name = self.attribute(name, &format!("{k}.point_names"));
                            point_names = point_names.zip(name).map(|(mut all, name)| {
                                all.push(name);
                                all
                            });
                        }
                    } else {
                        self.fail(
                            "manifest.value",
                            &layer.reading.span(),
                            "point_names",
                            "`point_names` names 1 to 4 attributes",
                        );
                        point_names = None;
                    }
                }
                let kind = self
                    .needed(layer.object.as_ref(), layer, "object")
                    .and_then(|v| {
                        let kind = ProtectedObjectKind::national(v.get_ref());
                        if kind.is_none() {
                            self.unknown_name(v, &format!("{k}.object"));
                        }
                        kind
                    });
                let name = self.optional_attribute(layer.name.as_ref(), &format!("{k}.name"));
                let citation =
                    self.optional_attribute(layer.citation.as_ref(), &format!("{k}.citation"));
                let only = match (&layer.only_attribute, &layer.only_values) {
                    (None, None) => Some(None),
                    (Some(attribute), Some(values)) if (1..=8).contains(&values.len()) => {
                        let attribute = self.attribute(attribute, &format!("{k}.only_attribute"));
                        let mut all = Some(Vec::new());
                        for value in values {
                            let value = self.text(
                                value,
                                &format!("{k}.only_values"),
                                "manifest.value",
                                100,
                            );
                            all = all.zip(value).map(|(mut all, value)| {
                                all.push(value);
                                all
                            });
                        }
                        attribute.zip(all).map(Some)
                    }
                    _ => {
                        self.fail(
                            "manifest.value",
                            &layer.reading.span(),
                            "only_attribute",
                            "`only_attribute` comes with 1 to 8 `only_values`",
                        );
                        None
                    }
                };
                match (clean, kind, name, citation, only, point_names) {
                    (
                        true,
                        Some(kind),
                        Some(name),
                        Some(citation),
                        Some(only),
                        Some(point_names),
                    ) => Some(DeclaredReading::Object {
                        kind,
                        name,
                        citation,
                        only,
                        point_names,
                    }),
                    _ => None,
                }
            }
            "monument" => {
                let clean = self.foreign(layer, &["monument", "kind_from", "link_attribute"]);
                let kind = self
                    .needed(layer.monument.as_ref(), layer, "monument")
                    .and_then(|v| self.text(v, &format!("{k}.monument"), "manifest.value", 100));
                let kind_from =
                    self.optional_attribute(layer.kind_from.as_ref(), &format!("{k}.kind_from"));
                let link = match (&layer.link_attribute, &layer.link_prefix) {
                    (None, None) => Some(None),
                    (Some(attribute), Some(prefix)) => {
                        let attribute = self.attribute(attribute, &format!("{k}.link_attribute"));
                        let prefix =
                            self.text(prefix, &format!("{k}.link_prefix"), "manifest.value", 200);
                        attribute.zip(prefix).map(Some)
                    }
                    _ => {
                        self.fail(
                            "manifest.missing-key",
                            &layer.reading.span(),
                            "link_attribute",
                            "`link_attribute` and `link_prefix` come together",
                        );
                        None
                    }
                };
                match (clean, kind, kind_from, link) {
                    (true, Some(kind), Some(kind_from), Some(link)) => {
                        Some(DeclaredReading::Monument {
                            kind,
                            kind_from,
                            link,
                        })
                    }
                    _ => None,
                }
            }
            "function-code" => {
                let clean = self.foreign(
                    layer,
                    &[
                        "code_attribute",
                        "name",
                        "codes",
                        "water_prefix",
                        "water_length",
                        "zone",
                        "zone_after",
                    ],
                );
                let code = self
                    .needed(layer.code_attribute.as_ref(), layer, "code_attribute")
                    .and_then(|v| self.attribute(v, &format!("{k}.code_attribute")));
                let name = self.optional_attribute(layer.name.as_ref(), &format!("{k}.name"));
                let mut codes = Some(Vec::new());
                match &layer.codes {
                    Some(list) if (1..=8).contains(&list.len()) => {
                        for entry in list {
                            let one = self.function_code(entry);
                            codes = codes.zip(one).map(|(mut all, one)| {
                                all.push(one);
                                all
                            });
                        }
                    }
                    _ => {
                        self.fail(
                            "manifest.value",
                            &layer.reading.span(),
                            "codes",
                            "`codes` names 1 to 8 codes",
                        );
                        codes = None;
                    }
                }
                let water = match (
                    &layer.water_prefix,
                    &layer.water_length,
                    &layer.zone,
                    &layer.zone_after,
                ) {
                    (None, None, None, None) => Some(None),
                    (Some(prefix), Some(length), Some(zone), Some(after)) => {
                        let prefix =
                            self.text(prefix, &format!("{k}.water_prefix"), "manifest.value", 20);
                        let length = self.integer(length, &format!("{k}.water_length"), 1, 20);
                        let zone = self.attribute(zone, &format!("{k}.zone"));
                        let after =
                            self.text(after, &format!("{k}.zone_after"), "manifest.value", 20);
                        match (prefix, length, zone, after) {
                            (Some(prefix), Some(length), Some(zone), Some(after)) => {
                                Some(Some(DeclaredWaterCodes {
                                    prefix,
                                    length: length as usize,
                                    zone,
                                    after,
                                }))
                            }
                            _ => None,
                        }
                    }
                    _ => {
                        self.fail(
                            "manifest.missing-key",
                            &layer.reading.span(),
                            "water_prefix",
                            "`water_prefix`, `water_length`, `zone` and `zone_after` come together",
                        );
                        None
                    }
                };
                match (clean, code, name, codes, water) {
                    (true, Some(code), Some(name), Some(codes), Some(water)) => {
                        Some(DeclaredReading::FunctionCode {
                            code,
                            name,
                            codes,
                            water,
                        })
                    }
                    _ => None,
                }
            }
            other => {
                let shown: String = other.chars().filter(|c| !c.is_control()).take(40).collect();
                self.fail(
                    "manifest.value",
                    &layer.reading.span(),
                    "permits.wfs.layers.reading",
                    format!(
                        "`{shown}` is no reading; the readings are water, function, unit, \
                         state-forest, district, green-space, playground, owner, object, monument and \
                         function-code"
                    ),
                );
                None
            }
        };
        Some(DeclaredLayer {
            key: key?,
            type_name: type_name?,
            query: query?,
            reading: reading?,
        })
    }

    /// `[point_cloud]`: a kind, the folder of the tiles and, for the kinds that read one, the
    /// index file. Both addresses lie on declared hosts and carry no query.
    fn point_cloud(&mut self, raw: &RawPointCloud) -> Option<PointCloud> {
        let kind = PointCloudKind::ALL
            .into_iter()
            .find(|kind| kind.name() == raw.kind.get_ref());
        if kind.is_none() {
            self.fail(
                "manifest.value",
                &raw.kind.span(),
                "point_cloud.kind",
                format!(
                    "`{}` is not one of {}",
                    raw.kind
                        .get_ref()
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(40)
                        .collect::<String>(),
                    PointCloudKind::ALL
                        .map(|kind| format!("`{}`", kind.name()))
                        .join(", ")
                ),
            );
        }
        let url = self.url(&raw.url, "point_cloud.url");
        if let Some(url) = &url
            && url.ends_with('/')
        {
            self.fail(
                "manifest.value",
                &raw.url.span(),
                "point_cloud.url",
                "the folder has no trailing slash".to_string(),
            );
            return None;
        }
        let index_url = match (kind, raw.index_url.as_ref()) {
            (Some(kind), Some(index)) if kind.has_index() => {
                self.url(index, "point_cloud.index_url").map(Some)
            }
            (Some(kind), None) if kind.has_index() => {
                self.fail(
                    "manifest.missing-key",
                    &raw.kind.span(),
                    "point_cloud.index_url",
                    format!("`{}` needs this key", kind.name()),
                );
                None
            }
            (Some(kind), Some(index)) => {
                self.fail(
                    "manifest.unknown-key",
                    &index.span(),
                    "point_cloud.index_url",
                    format!("not a key of `{}`", kind.name()),
                );
                None
            }
            (_, None) => Some(None),
            (None, Some(_)) => None,
        };
        Some(PointCloud {
            kind: kind?,
            url: url?,
            index_url: index_url?,
        })
    }

    /// `[auth]`: a declared host and two variables named `FREEMAPPER_…`, so that no manifest
    /// reads another variable of the person's environment.
    fn auth(&mut self, raw: &RawAuth) -> Option<Auth> {
        let host = raw.host.get_ref().to_ascii_lowercase();
        let declared = self
            .hosts
            .as_ref()
            .is_none_or(|hosts| hosts.contains(&host));
        let host = if declared {
            Some(host)
        } else {
            self.fail(
                "manifest.auth-host",
                &raw.host.span(),
                "auth.host",
                format!("the host {host} is not in `[net] hosts`"),
            );
            None
        };
        let variable = |text: &str| {
            text.strip_prefix("FREEMAPPER_").is_some_and(|rest| {
                (1..=40).contains(&rest.len())
                    && rest
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            })
        };
        let expected = "a variable name: `FREEMAPPER_` and 1 to 40 capitals, digits or `_`";
        let user_env = self.matching(
            &raw.user_env,
            "auth.user_env",
            "manifest.value",
            variable,
            expected,
        );
        let password_env = self.matching(
            &raw.password_env,
            "auth.password_env",
            "manifest.value",
            variable,
            expected,
        );
        let mut products = Vec::new();
        let mut fine = true;
        if !(1..=6).contains(&raw.products.len()) {
            self.fail_whole("manifest.value", "auth.products", "name 1 to 6 products");
            fine = false;
        }
        for product in raw.products.iter().take(6) {
            match self.text(product, "auth.products", "manifest.value", 80) {
                Some(product) => products.push(product),
                None => fine = false,
            }
        }
        Some(Auth {
            host: host?,
            user_env: user_env?,
            password_env: password_env?,
            products: fine.then_some(products)?,
        })
    }

    fn preview(&mut self, raw: &RawPreview) -> Option<Preview> {
        let wms = self.url(&raw.wms, "preview.wms");
        let layer = self.matching(
            &raw.layer,
            "preview.layer",
            "manifest.value",
            is_layer,
            "the name of a layer: letters, digits and `_.:-`",
        );
        let format = self.matching(
            &raw.format,
            "preview.format",
            "manifest.value",
            |text| ["image/png", "image/jpeg"].contains(&text),
            "`image/png` or `image/jpeg`",
        );
        let params = self.params(raw.params.as_ref(), "preview.params");
        let attribution = self.credit(&raw.attribution, "preview.attribution", 200);
        let agency = self.text(&raw.agency, "preview.agency", "manifest.value", 40);
        Some(Preview {
            wms: wms?,
            layer: layer?,
            format: format?,
            params: params?,
            attribution: attribution?,
            agency: agency?,
        })
    }

    fn estimate(&mut self, raw: &RawEstimate) -> Option<Estimate> {
        let size = |check: &mut Self, value: Option<&Spanned<f64>>, key: &str| match value {
            Some(value) => check
                .number(value, &format!("estimate.{key}"), 0.0..10_000.0)
                .map(Some),
            None => Some(None),
        };
        let orthophoto = size(
            self,
            raw.orthophoto_mb_per_km2.as_ref(),
            "orthophoto_mb_per_km2",
        );
        let terrain = size(self, raw.terrain_mb_per_km2.as_ref(), "terrain_mb_per_km2");
        let surface = size(self, raw.surface_mb_per_km2.as_ref(), "surface_mb_per_km2");
        Some(Estimate {
            orthophoto_mb_per_km2: orthophoto?,
            terrain_mb_per_km2: terrain?,
            surface_mb_per_km2: surface?,
        })
    }
}
