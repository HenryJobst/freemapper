// SPDX-License-Identifier: AGPL-3.0-or-later

//! Shapefiles in a zip for a whole region (ADR 0131): the download, the copy kept in the shared
//! cache (ADR 0132) and the records whose box meets the map box. A table without a `.cpg` in
//! Latin-1 keeps its umlauts (the shapefile reader falls back to it).

use std::io::Read as _;
use std::path::Path;

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::clock;
use geo_types::Rect;
use serde_json::Value;

use crate::crs::{BoundingBox, Crs, LatLon, ProjectedPoint};
use crate::fetch::{FetchError, Fetcher, get_limited_with_retries, write_cache_file};
use crate::shapefile::{ShapeRecord, polygons_in};

/// The largest zip read; the largest one used is NRW's water protection areas (15 MB).
const MAX_ZIP: u64 = 50 * 1024 * 1024;

/// The largest file read out of the zip; the largest is the table of NRW's Staatswald (18 MB).
const MAX_ENTRY: u64 = 100 * 1024 * 1024;

/// How far around the map box records are kept, in metres: a record whose box only nearly
/// meets it costs nothing, one cut off would be missing.
const MARGIN_M: f64 = 50.0;

/// The records of the zip at `url` (one shapefile in `crs`) whose box meets the map box `bbox`
/// (WGS 84, x = longitude). A download that is no such zip is an error with the URL.
pub fn shape_records(
    fetcher: &dyn Fetcher,
    url: &str,
    crs: Crs,
    bbox: &Rect<f64>,
    part: &Path,
) -> Result<Vec<ShapeRecord>, FetchError> {
    let cut = map_box(bbox, crs);
    get_limited_with_retries(fetcher, url, part, MAX_ZIP, |bytes| {
        records_in(bytes, &cut).map_err(|message| FetchError::Http {
            url: url.to_string(),
            message,
        })
    })
}

/// [`shape_records`] with the zip kept in `cache`.
pub fn cached_shape_records(
    fetcher: &dyn Fetcher,
    url: &str,
    crs: Crs,
    bbox: &Rect<f64>,
    part: &Path,
    cache: &CacheDir,
) -> Result<Vec<ShapeRecord>, FetchError> {
    let bytes = current_zip(fetcher, url, part, &cache.provider_dir(CACHE_FOLDER))?;
    records_in(&bytes, &map_box(bbox, crs)).map_err(|message| FetchError::Http {
        url: url.to_string(),
        message,
    })
}

/// The cache folder of these files.
const CACHE_FOLDER: &str = "permits";

/// How long a copy the server gives no date for is used before it is fetched again.
const UNDATED_FOR: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);

/// The bytes of the zip at `url`, from the copy in `dir` when the server has no newer one
/// ([`current_file`]).
pub fn current_zip(
    fetcher: &dyn Fetcher,
    url: &str,
    part: &Path,
    dir: &Path,
) -> Result<Vec<u8>, FetchError> {
    current_file(fetcher, url, part, dir, "zip", MAX_ZIP, |bytes| {
        zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map(|_| ())
            .map_err(|e| format!("not a zip: {e}"))
    })
}

/// The bytes of the file at `url`, from the copy in `dir` when the server has no newer one.
/// The copies are named `<host>-<file>-<YYYYMMDD>.<ext>` by the server's date, or `…-undated`
/// when it gives none; a new download replaces the older copies. A download of more than
/// `max_bytes`, or one `check` refuses, keeps the cached copy in use where there is one.
pub fn current_file(
    fetcher: &dyn Fetcher,
    url: &str,
    part: &Path,
    dir: &Path,
    ext: &str,
    max_bytes: u64,
    check: impl Fn(&[u8]) -> Result<(), String>,
) -> Result<Vec<u8>, FetchError> {
    let stem = cache_stem(url, ext);
    let copies = cached_copies(dir, &stem, ext);
    let read = |path: &Path| std::fs::read(path).map_err(|e| FetchError::Io(path.to_path_buf(), e));
    let name = match fetcher.last_modified(url) {
        Ok(Some(changed)) => format!("{stem}-{}.{ext}", changed.format("%Y%m%d")),
        Ok(None) => {
            let undated = dir.join(format!("{stem}-undated.{ext}"));
            if clock::age_of(&undated).is_some_and(|age| age < UNDATED_FOR) {
                return read(&undated);
            }
            format!("{stem}-undated.{ext}")
        }
        // The server cannot be asked for the date: a copy, however old, is better than none;
        // without one the download is tried all the same, as some servers answer no HEAD.
        Err(_) => match copies.last() {
            Some(path) => return read(path),
            None => format!("{stem}-undated.{ext}"),
        },
    };
    let path = dir.join(&name);
    if path.exists() {
        return read(&path);
    }
    let fresh = get_limited_with_retries(fetcher, url, part, max_bytes, |bytes| {
        check(bytes)
            .map(|()| bytes.to_vec())
            .map_err(|message| FetchError::Http {
                url: url.to_string(),
                message,
            })
    });
    match fresh {
        Ok(bytes) => {
            write_cache_file(&path, &bytes)?;
            for older in copies.iter().filter(|c| **c != path) {
                let _ = std::fs::remove_file(older);
            }
            Ok(bytes)
        }
        Err(e) => copies.last().map_or(Err(e), |path| read(path)),
    }
}

/// The name of the copies of `url`: its host and file name, with only letters, digits, `-`
/// and `_` (anything else becomes `_`), so that nothing of the URL becomes a path.
fn cache_stem(url: &str, ext: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split('/').next().unwrap_or_default();
    let file = rest.rsplit('/').next().unwrap_or_default();
    let file = file.strip_suffix(&format!(".{ext}")).unwrap_or(file);
    format!("{host}-{file}")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The cached copies of `stem` in `dir`, oldest first (by the date in their name; an undated
/// one last).
fn cached_copies(dir: &Path, stem: &str, ext: &str) -> Vec<std::path::PathBuf> {
    let prefix = format!("{stem}-");
    let suffix = format!(".{ext}");
    let mut copies: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(&suffix))
        })
        .collect();
    copies.sort();
    copies
}

/// The map box (WGS 84, x = longitude) in `crs`, with [`MARGIN_M`] around it.
fn map_box(bbox: &Rect<f64>, crs: Crs) -> BoundingBox {
    let corners = [
        (bbox.min().y, bbox.min().x),
        (bbox.min().y, bbox.max().x),
        (bbox.max().y, bbox.min().x),
        (bbox.max().y, bbox.max().x),
    ]
    .map(|(lat, lon)| crs.forward(LatLon { lat, lon }));
    let fold = |pick: fn(f64, f64) -> f64, start: f64, axis: fn(&ProjectedPoint) -> f64| {
        corners.iter().map(axis).fold(start, pick)
    };
    BoundingBox {
        min_e: fold(f64::min, f64::INFINITY, |p| p.easting) - MARGIN_M,
        min_n: fold(f64::min, f64::INFINITY, |p| p.northing) - MARGIN_M,
        max_e: fold(f64::max, f64::NEG_INFINITY, |p| p.easting) + MARGIN_M,
        max_n: fold(f64::max, f64::NEG_INFINITY, |p| p.northing) + MARGIN_M,
    }
}

/// The records of the one `.shp` and `.dbf` in the zip `bytes` whose box meets `cut`.
fn records_in(bytes: &[u8], cut: &BoundingBox) -> Result<Vec<ShapeRecord>, String> {
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("not a zip: {e}"))?;
    let mut entry = |extension: &str| -> Result<Vec<u8>, String> {
        let index = (0..zip.len())
            .find(|&i| {
                zip.by_index_raw(i).is_ok_and(|f| {
                    f.name()
                        .is_ok_and(|n| n.to_ascii_lowercase().ends_with(extension))
                })
            })
            .ok_or_else(|| format!("the zip has no {extension} file"))?;
        let mut content = Vec::new();
        // A file larger than any of the states' is cut off and then refused below, so a
        // packed bomb never fills the memory.
        zip.by_index(index)
            .map_err(|e| e.to_string())?
            .take(MAX_ENTRY + 1)
            .read_to_end(&mut content)
            .map_err(|e| e.to_string())?;
        if content.len() as u64 > MAX_ENTRY {
            return Err(format!(
                "the {extension} file is larger than {MAX_ENTRY} bytes"
            ));
        }
        Ok(content)
    };
    let shp = entry(".shp")?;
    let dbf = entry(".dbf")?;
    polygons_in(&shp, &dbf, cut)
}

/// A record as a GeoJSON feature with the fields of `kept` and its polygons in `crs` as
/// longitude, latitude; `None` when a position cannot be converted.
pub fn record_feature(record: &ShapeRecord, kept: &[&str], crs: Crs) -> Option<Value> {
    let properties: serde_json::Map<String, Value> = kept
        .iter()
        .filter_map(|key| {
            let value = record.fields.get(*key)?;
            Some((key.to_string(), Value::String(value.clone())))
        })
        .collect();
    let mut polygons = Vec::with_capacity(record.polygons.len());
    for polygon in &record.polygons {
        let mut rings = Vec::with_capacity(polygon.len());
        for ring in polygon {
            let mut positions = Vec::with_capacity(ring.len());
            for &[easting, northing] in ring {
                let p = crs.inverse(ProjectedPoint { easting, northing })?;
                positions.push(serde_json::json!([p.lon, p.lat]));
            }
            rings.push(Value::Array(positions));
        }
        polygons.push(Value::Array(rings));
    }
    Some(serde_json::json!({
        "type": "Feature",
        "geometry": { "type": "MultiPolygon", "coordinates": polygons },
        "properties": properties,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cache_name_is_made_of_plain_characters() {
        assert_eq!(
            cache_stem(
                "https://www.opengeodata.nrw.de/a/b/Wasserschutzgebiete-NRW_EPSG25832_Shape.zip",
                "zip"
            ),
            "www_opengeodata_nrw_de-Wasserschutzgebiete-NRW_EPSG25832_Shape"
        );
        assert_eq!(
            cache_stem("https://x.de/../../etc/passwd", "zip"),
            "x_de-passwd"
        );
        assert_eq!(
            cache_stem("https://opendata.example/download/liste.geojson", "geojson"),
            "opendata_example-liste"
        );
    }
}
