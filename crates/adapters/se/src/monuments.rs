// SPDX-License-Identifier: AGPL-3.0-or-later

//! The source of the monuments in the permit notes of Sweden (ADR 0219): the register of ancient
//! monuments and other remains of cultural history (fornlämningar och övriga kulturhistoriska
//! lämningar) of the Swedish National Heritage Board (Riksantikvarieämbetet, RAÄ). The Board
//! publishes the register as one GeoPackage per municipality (5 to 10 MB), per county (60 to
//! 290 MB) and for the whole country (2.3 GB), without a login.
//!
//! The municipality files are the smallest unit. The map area gives no municipality, and no open
//! source of their borders needs no account, so the table `data/lamningar-cells.txt` says which
//! 5 km cells of EPSG:3006 each file holds a remain in (made by `data/make_lamningar_cells.py`
//! from the files themselves). The fetch asks the files whose cells meet the map box, keeps
//! them in the download cache while the server has no newer one, and reads the remains that
//! touch the map box. A remain in a cell without any remain at the time of the table is not
//! found; the source says so in its `gaps`.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, Wording,
};
use freemapper_georef::crs::{Crs, LatLon, ProjectedPoint, utm33_inverse};
use freemapper_sources::gpkg::{GeoPackage, Shape, Value as Cell, geometry};
use geo_types::{Geometry, Rect};
use serde_json::{Value, json};

/// The host of the downloads.
pub const RAA_HOST: &str = "pub.raa.se";

/// The credit: the product description (30 September 2025, section "Användningsvillkor") says
/// "Datasetet omfattas inte av upphovsrätt och är fritt att använda (Public Domain), men ange
/// gärna Riksantikvarieämbetet som källa", and asks for the source and the date where the
/// information is passed on (ADR 0219).
pub const CREDIT: &str = "Källa: Riksantikvarieämbetet (Public Domain)";

/// The folder of the municipality files.
pub(crate) const FOLDER: &str = "https://pub.raa.se/nedladdning/datauttag/lamningar_v1/kommun/";

/// The start of the name of a municipality file.
const FILE_PREFIX: &str = "lämningar_kommun_";

/// The cells of the table: municipality by municipality, as `make_lamningar_cells.py` writes them.
const CELLS: &str = include_str!("../data/lamningar-cells.txt");

/// The side of a cell of the table, in metres.
const CELL_M: f64 = 5000.0;

/// The most municipality files asked for one map; more is a box far larger than a map area.
const MAX_FILES: usize = 12;

/// The largest file read: 128 MiB (the largest municipality file is below 40 MB).
const MAX_BYTES: u64 = 134_217_728;

/// The key of the only layer.
const LAYER: &str = "lamningar";

/// The assessments the notes list: the register assigns "no assessment" to what is destroyed,
/// fully investigated, removed, wrongly registered, merged or unconfirmed, and "not a remain" to
/// natural formations that look like one.
const KINDS: [&str; 3] = [
    "Fornlämning",
    "Möjlig fornlämning",
    "Övrig kulturhistorisk lämning",
];

/// The registration status of a remain an archaeologist has confirmed on the spot; the register
/// gives the others (reported only, wrongly registered, merged into another) no assessment, and
/// the notes leave them out all the same.
const CONFIRMED: &str = "Bekräftad i fält";

/// The sources of the monuments of Sweden.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![Box::new(Lamningar {
        info: PermitSourceInfo {
            key: "lamningar",
            label: Wording {
                en: "Riksantikvarieämbetet",
                de: "Riksantikvarieämbetet",
            },
            what: Wording {
                en: "ancient monuments and other remains of cultural history",
                de: "Fornlämningar und andere Kulturdenkmale (Lämningar)",
            },
            credit: CREDIT,
            note: Some(
                "Beskrivningen är inte kvalitetssäkrad. Information kan saknas, vara felaktig \
                 eller inaktuell.",
            ),
            sampled: false,
            gaps: Some(Wording {
                en: "a remain in a 5 km square without any registered remain when the table of \
                     municipalities was made is not found; the register is not binding",
                de: "ein Fund in einem 5-km-Feld ohne gemeldeten Fund beim Anlegen der \
                     Gemeindetabelle fehlt; das Register ist nicht bindend",
            }),
            layers: &[LAYER],
            sections: &[PermitSection::Monuments],
            offices: None,
        },
    })]
}

/// The register of the Board.
struct Lamningar {
    info: PermitSourceInfo,
}

/// A box in EPSG:3006, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SwerefBox {
    min_e: f64,
    min_n: f64,
    max_e: f64,
    max_n: f64,
}

impl SwerefBox {
    /// The span of the four corners of `bbox` (WGS 84) in EPSG:3006.
    fn of(bbox: &Rect<f64>) -> Self {
        let corners = [
            (bbox.min().y, bbox.min().x),
            (bbox.min().y, bbox.max().x),
            (bbox.max().y, bbox.min().x),
            (bbox.max().y, bbox.max().x),
        ]
        .map(|(lat, lon)| Crs::Utm33.forward(LatLon { lat, lon }));
        let span = |f: fn(&ProjectedPoint) -> f64| {
            corners
                .iter()
                .map(f)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                })
        };
        let (min_e, max_e) = span(|p| p.easting);
        let (min_n, max_n) = span(|p| p.northing);
        Self {
            min_e,
            min_n,
            max_e,
            max_n,
        }
    }

    /// Whether the box of a shape, as its extent, meets this box.
    fn meets(&self, extent: [f64; 4]) -> bool {
        let [min_e, min_n, max_e, max_n] = extent;
        min_e <= self.max_e && max_e >= self.min_e && min_n <= self.max_n && max_n >= self.min_n
    }
}

/// The runs of cells of one municipality: easting cell, first and last northing cell.
type Runs = Vec<(i64, i64, i64)>;

/// The table: municipality name (the file name between the prefix and `.gpkg`, lower case) and
/// its cells.
fn table() -> &'static [(String, Runs)] {
    static TABLE: OnceLock<Vec<(String, Runs)>> = OnceLock::new();
    TABLE.get_or_init(|| parse_table(CELLS))
}

/// The lines of a table; a line that does not parse is left out (the table is part of the
/// program and tested).
fn parse_table(text: &str) -> Vec<(String, Runs)> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let (name, cells) = line.split_once('\t')?;
            let mut runs = Vec::new();
            for column in cells.split(';') {
                let (e, ns) = column.split_once(':')?;
                let e: i64 = e.parse().ok()?;
                for run in ns.split(',') {
                    let (first, last) = run.split_once('-').unwrap_or((run, run));
                    runs.push((e, first.parse().ok()?, last.parse().ok()?));
                }
            }
            Some((name.to_string(), runs))
        })
        .collect()
}

/// The municipalities whose cells meet `bbox`, in the order of the table.
fn municipalities(bbox: &SwerefBox) -> Vec<&'static str> {
    let cell = |v: f64| (v / CELL_M).floor() as i64;
    let (e0, e1) = (cell(bbox.min_e), cell(bbox.max_e));
    let (n0, n1) = (cell(bbox.min_n), cell(bbox.max_n));
    table()
        .iter()
        .filter(|(_, runs)| {
            runs.iter()
                .any(|&(e, first, last)| (e0..=e1).contains(&e) && first <= n1 && last >= n0)
        })
        .map(|(name, _)| name.as_str())
        .collect()
}

/// `Ok` for up to [`MAX_FILES`] municipalities, else the error that names the number.
fn within_limit(count: usize) -> Result<(), FetchError> {
    if count > MAX_FILES {
        return Err(FetchError::Http {
            url: FOLDER.to_string(),
            message: format!(
                "the map box meets {count} municipalities, more than the {MAX_FILES} freemapper reads"
            ),
        });
    }
    Ok(())
}

/// The address of the file of a municipality: the name with every byte outside the plain ASCII
/// letters and digits as `%XX`, as the server lists it.
fn file_url(name: &str) -> String {
    let file: String = format!("{FILE_PREFIX}{name}.gpkg")
        .bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' => (b as char).to_string(),
            other => format!("%{other:02x}"),
        })
        .collect();
    format!("{FOLDER}{file}")
}

/// The GeoPackage at `url`, from the cache folder `dir` when there is one and the server has no
/// newer one. The copies are named by the date of the server (`<file>-<YYYYMMDD>.gpkg`); a new
/// download replaces the older ones. Where the server gives no date, the newest copy is used.
fn bytes_of(
    fetcher: &dyn Fetcher,
    url: &str,
    part: &Path,
    dir: Option<&Path>,
) -> Result<Vec<u8>, FetchError> {
    let download = || {
        get_limited_with_retries(fetcher, url, part, MAX_BYTES, |bytes| {
            check(url, bytes).map(|()| bytes.to_vec())
        })
    };
    let Some(dir) = dir else {
        return download();
    };
    let stem = url
        .rsplit('/')
        .next()
        .unwrap_or("file")
        .trim_end_matches(".gpkg")
        .replace('%', "_");
    let copies = copies_of(dir, &stem);
    let read = |path: &Path| std::fs::read(path).map_err(|e| FetchError::Io(path.to_path_buf(), e));
    let name = match fetcher.last_modified(url) {
        Ok(Some(changed)) => format!("{stem}-{}.gpkg", changed.format("%Y%m%d")),
        _ => match copies.last() {
            Some(newest) => return read(newest),
            None => format!("{stem}-undated.gpkg"),
        },
    };
    let path = dir.join(&name);
    if path.exists() {
        return read(&path);
    }
    match download() {
        Ok(bytes) => {
            std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
            std::fs::write(&path, &bytes).map_err(|e| FetchError::Io(path.clone(), e))?;
            for older in copies.iter().filter(|c| **c != path) {
                let _ = std::fs::remove_file(older);
            }
            Ok(bytes)
        }
        Err(e) => copies.last().map_or(Err(e), |newest| read(newest)),
    }
}

/// The cached copies of `stem` in `dir`, oldest first.
fn copies_of(dir: &Path, stem: &str) -> Vec<PathBuf> {
    let prefix = format!("{stem}-");
    let mut copies: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".gpkg"))
        })
        .collect();
    copies.sort();
    copies
}

/// Whether `bytes` are a GeoPackage (an SQLite file): a maintenance page is HTML.
fn check(url: &str, bytes: &[u8]) -> Result<(), FetchError> {
    if bytes.starts_with(b"SQLite format 3\0") {
        Ok(())
    } else {
        Err(FetchError::Http {
            url: url.to_string(),
            message: "the answer is not a GeoPackage".to_string(),
        })
    }
}

/// What the notes read of a remain of the register.
struct Remain {
    assessment: &'static str,
    parts: Parts,
}

/// The shapes of a remain, in EPSG:3006 as the register has them: polygons win over lines and
/// lines over points, as the notes place one shape for each remain.
#[derive(Default)]
struct Parts {
    polygons: Vec<Vec<Vec<[f64; 2]>>>,
    lines: Vec<Vec<[f64; 2]>>,
    points: Vec<[f64; 2]>,
    touches: bool,
}

/// The extent of a list of positions, `None` when it is empty.
fn extent_of<'a>(positions: impl IntoIterator<Item = &'a [f64; 2]>) -> Option<[f64; 4]> {
    positions.into_iter().fold(None, |acc, p| {
        Some(match acc {
            None => [p[0], p[1], p[0], p[1]],
            Some([a, b, c, d]) => [a.min(p[0]), b.min(p[1]), c.max(p[0]), d.max(p[1])],
        })
    })
}

/// The remains of the GeoPackage `bytes` that touch `bbox`, as stored features in WGS 84.
fn read_file(
    url: &str,
    bytes: &[u8],
    bbox: &SwerefBox,
    seen: &mut HashSet<String>,
    out: &mut Vec<Value>,
) -> Result<(), FetchError> {
    let corrupt = |message: String| FetchError::CorruptArchive {
        url: url.to_string(),
        message,
    };
    let package = GeoPackage::open(bytes).map_err(corrupt)?;
    let mut remains: BTreeMap<String, Remain> = BTreeMap::new();
    let columns = package.columns("lamning").map_err(corrupt)?;
    let at = |name: &str| columns.iter().position(|c| c == name);
    let (Some(uuid), Some(assessment), Some(status)) = (
        at("uuid"),
        at("antikvariskbedomning"),
        at("aktualitetstatus"),
    ) else {
        return Err(corrupt(
            "the table `lamning` lacks a column it needs".into(),
        ));
    };
    package
        .rows("lamning", &mut |_, row| {
            if let (Cell::Text(uuid), Cell::Text(assessment), Cell::Text(status)) =
                (&row[uuid], &row[assessment], &row[status])
                && status.trim() == CONFIRMED
                && is_uuid(uuid)
                && let Some(kind) = KINDS.iter().find(|k| **k == assessment.trim())
            {
                remains.insert(
                    uuid.clone(),
                    Remain {
                        assessment: kind,
                        parts: Parts::default(),
                    },
                );
            }
            Ok(())
        })
        .map_err(corrupt)?;
    for table in ["point", "linestring", "polygon"] {
        let columns = package.columns(table).map_err(corrupt)?;
        let at = |name: &str| columns.iter().position(|c| c == name);
        let (Some(geom), Some(owner)) = (at("geometri"), at("lamning_uuid")) else {
            return Err(corrupt(format!(
                "the table `{table}` lacks a column it needs"
            )));
        };
        package
            .rows(table, &mut |_, row| {
                let (Cell::Blob(blob), Cell::Text(owner)) = (&row[geom], &row[owner]) else {
                    return Ok(());
                };
                let Some(remain) = remains.get_mut(owner) else {
                    return Ok(());
                };
                let Some(found) = geometry(blob)? else {
                    return Ok(());
                };
                if found.srs_id != 3006 {
                    // Read as empty, the file would say there are no monuments.
                    return Err(format!(
                        "a geometry of the table `{table}` is in the reference system {}, not \
                         3006 (SWEREF 99 TM)",
                        found.srs_id
                    ));
                }
                let parts = &mut remain.parts;
                match found.shape {
                    Shape::Points(points) => {
                        parts.touches |= extent_of(&points).is_some_and(|e| bbox.meets(e));
                        parts.points.extend(points);
                    }
                    Shape::Lines(lines) => {
                        for line in lines {
                            parts.touches |= extent_of(&line).is_some_and(|e| bbox.meets(e));
                            parts.lines.push(line);
                        }
                    }
                    Shape::Polygons(polygons) => {
                        for polygon in polygons {
                            parts.touches |=
                                extent_of(polygon.iter().flatten()).is_some_and(|e| bbox.meets(e));
                            parts.polygons.push(polygon);
                        }
                    }
                }
                Ok(())
            })
            .map_err(corrupt)?;
    }
    for (uuid, remain) in remains {
        if !remain.parts.touches || !seen.insert(uuid.clone()) {
            continue;
        }
        if let Some(geometry) = shape_json(&remain.parts) {
            out.push(json!({
                "type": "Feature",
                "geometry": geometry,
                "properties": { "uuid": uuid, "assessment": remain.assessment },
            }));
        }
    }
    Ok(())
}

/// Whether `text` can be the id of a remain: hexadecimal digits and dashes, which become part of
/// an address.
fn is_uuid(text: &str) -> bool {
    !text.is_empty() && text.len() <= 64 && text.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// A position of the register as longitude and latitude.
fn wgs84(position: &[f64; 2]) -> Option<[f64; 2]> {
    let at = utm33_inverse(ProjectedPoint {
        easting: position[0],
        northing: position[1],
    })?;
    Some([at.lon, at.lat])
}

/// The shape of a remain as GeoJSON in WGS 84, the polygons if there are any, else the lines,
/// else the points; `None` when no position converts.
fn shape_json(parts: &Parts) -> Option<Value> {
    let line = |line: &Vec<[f64; 2]>| -> Vec<[f64; 2]> { line.iter().filter_map(wgs84).collect() };
    if !parts.polygons.is_empty() {
        let polygons: Vec<Vec<Vec<[f64; 2]>>> = parts
            .polygons
            .iter()
            .map(|polygon| polygon.iter().map(line).filter(|r| r.len() >= 4).collect())
            .filter(|rings: &Vec<Vec<[f64; 2]>>| !rings.is_empty())
            .collect();
        return (!polygons.is_empty())
            .then(|| json!({ "type": "MultiPolygon", "coordinates": polygons }));
    }
    if !parts.lines.is_empty() {
        let lines: Vec<Vec<[f64; 2]>> = parts
            .lines
            .iter()
            .map(line)
            .filter(|l| l.len() >= 2)
            .collect();
        return (!lines.is_empty())
            .then(|| json!({ "type": "MultiLineString", "coordinates": lines }));
    }
    let points: Vec<[f64; 2]> = parts.points.iter().filter_map(wgs84).collect();
    (!points.is_empty()).then(|| json!({ "type": "MultiPoint", "coordinates": points }))
}

impl Lamningar {
    /// The remains of the municipalities that meet `bbox`, with the files kept in `dir`.
    fn read(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        dir: Option<&Path>,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let sweref = SwerefBox::of(bbox);
        let names = municipalities(&sweref);
        within_limit(names.len())?;
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for name in names {
            let url = file_url(name);
            let bytes = bytes_of(fetcher, &url, part, dir)?;
            read_file(&url, &bytes, &sweref, &mut seen, &mut out)?;
        }
        Ok(vec![out])
    }
}

impl PermitSource for Lamningar {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Se)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.read(fetcher, bbox, part, None)
    }

    fn fetch_cached(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        cache: &CacheDir,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.read(fetcher, bbox, part, Some(&cache.provider_dir("permits")))
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != LAYER {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|feature| {
                let properties = feature.get("properties")?;
                let assessment = properties.get("assessment")?.as_str()?;
                let uuid = properties.get("uuid")?.as_str()?;
                if !KINDS.contains(&assessment) || !is_uuid(uuid) {
                    return None;
                }
                let geometry =
                    serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone())
                        .ok()?;
                Some(PermitFinding {
                    kind: FindingKind::Monument {
                        kind: assessment.to_string(),
                        link: Some(format!("https://pub.raa.se/visa/objekt/lamning/{uuid}")),
                    },
                    geometry: Geometry::<f64>::try_from(geometry).ok()?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use freemapper_adapter_api::fetch::Fetcher;
    use geo_types::coord;

    use super::*;

    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/lamningar.gpkg");

    // The ids of the fixture (`make_lamningar.py`).
    const GRAVE: &str = "a0000001-0000-4000-8000-000000000000";
    const CAIRN: &str = "a0000002-0000-4000-8000-000000000000";
    const POSSIBLE: &str = "a0000003-0000-4000-8000-000000000000";
    const MILL: &str = "a0000004-0000-4000-8000-000000000000";
    const ROAD: &str = "a0000009-0000-4000-8000-000000000000";
    const FIELD: &str = "a000000a-0000-4000-8000-000000000000";
    const FAR: &str = "a0000008-0000-4000-8000-000000000000";

    /// The box of the fixture: 1.6 km around (385 000, 6 177 500) in EPSG:3006.
    fn around_fixture() -> Rect<f64> {
        let at = |e, n| {
            let p = utm33_inverse(ProjectedPoint {
                easting: e,
                northing: n,
            })
            .unwrap();
            coord! { x: p.lon, y: p.lat }
        };
        Rect::new(at(384_900.0, 6_177_400.0), at(385_400.0, 6_177_900.0))
    }

    fn sweref() -> SwerefBox {
        SwerefBox::of(&around_fixture())
    }

    /// A file whose geometries name another reference system than SWEREF 99 TM cannot be
    /// placed. It is refused as a file that does not read, so the notes say that the monuments
    /// are left out: a file read as empty would say there are none.
    #[test]
    fn a_file_in_another_reference_system_is_refused() {
        let (from, to) = (b"GP\x00\x01\xbe\x0b\x00\x00", b"GP\x00\x01\xcd\x0b\x00\x00");
        let mut bytes = FIXTURE.to_vec();
        let mut changed = 0;
        for i in 0..bytes.len() - from.len() {
            if &bytes[i..i + from.len()] == from {
                bytes[i..i + to.len()].copy_from_slice(to);
                changed += 1;
            }
        }
        assert!(changed > 0);
        let mut out = Vec::new();
        let error = read_file(
            "https://example.org/k.gpkg",
            &bytes,
            &sweref(),
            &mut HashSet::new(),
            &mut out,
        )
        .unwrap_err();
        assert!(
            matches!(error, FetchError::CorruptArchive { .. })
                && error.to_string().contains("reference system 3021")
                && error.to_string().contains("3006"),
            "{error}"
        );
        assert!(out.is_empty());
    }

    /// A fetcher that serves the fixture for every file and records what it was asked.
    struct Server {
        asked: RefCell<Vec<String>>,
        modified: Option<chrono::NaiveDate>,
    }

    impl Fetcher for Server {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            Ok(FIXTURE.to_vec())
        }

        fn last_modified(&self, _url: &str) -> Result<Option<chrono::NaiveDate>, FetchError> {
            Ok(self.modified)
        }
    }

    fn server(modified: Option<&str>) -> Server {
        Server {
            asked: RefCell::new(Vec::new()),
            modified: modified.map(|d| d.parse().unwrap()),
        }
    }

    fn read_fixture(bbox: &SwerefBox) -> Vec<Value> {
        let mut out = Vec::new();
        read_file(
            "https://pub.raa.se/x.gpkg",
            FIXTURE,
            bbox,
            &mut HashSet::new(),
            &mut out,
        )
        .unwrap();
        out
    }

    fn by_uuid(features: &[Value]) -> BTreeMap<String, Value> {
        features
            .iter()
            .map(|f| {
                (
                    f["properties"]["uuid"].as_str().unwrap().to_string(),
                    f.clone(),
                )
            })
            .collect()
    }

    #[test]
    fn the_table_of_the_program_parses_and_names_municipalities_with_cells() {
        let table = table();
        assert!(table.len() > 250, "{}", table.len());
        assert!(
            table
                .iter()
                .all(|(name, runs)| !name.is_empty() && !runs.is_empty())
        );
        let names: HashSet<&str> = table.iter().map(|(n, _)| n.as_str()).collect();
        for name in ["stockholm", "göteborg", "malmö", "östra_göinge", "dals-ed"] {
            assert!(names.contains(name), "{name}");
        }
    }

    #[test]
    fn a_line_of_the_table_gives_its_runs_and_a_bad_line_is_left_out() {
        let table = parse_table("# comment\nystad\t72:1214-1216,1220;73:1215\nbad line\n");
        assert_eq!(table.len(), 1);
        assert_eq!(table[0].0, "ystad");
        assert_eq!(
            table[0].1,
            [(72, 1214, 1216), (72, 1220, 1220), (73, 1215, 1215)]
        );
    }

    #[test]
    fn the_municipalities_of_a_box_are_those_whose_cells_it_meets() {
        // Stockholm Old Town lies in the municipality of Stockholm and in no far one.
        let stockholm = SwerefBox::of(&Rect::new(
            coord! { x: 18.06, y: 59.32 },
            coord! { x: 18.08, y: 59.33 },
        ));
        let names = municipalities(&stockholm);
        assert!(names.contains(&"stockholm"), "{names:?}");
        assert!(!names.contains(&"kiruna"), "{names:?}");
        assert!(names.len() <= MAX_FILES, "{names:?}");
        // A box in the sea off the coast of Norway meets no municipality.
        let none = SwerefBox::of(&Rect::new(
            coord! { x: 4.0, y: 62.0 },
            coord! { x: 4.1, y: 62.1 },
        ));
        assert!(municipalities(&none).is_empty());
    }

    #[test]
    fn the_address_of_a_file_percent_encodes_what_is_not_plain_ascii() {
        assert_eq!(
            file_url("östra_göinge"),
            "https://pub.raa.se/nedladdning/datauttag/lamningar_v1/kommun/\
             l%c3%a4mningar_kommun_%c3%b6stra_g%c3%b6inge.gpkg"
        );
        assert!(file_url("dals-ed").ends_with("_kommun_dals-ed.gpkg"));
    }

    #[test]
    fn it_keeps_the_three_assessments_and_leaves_out_the_rest() {
        let found = by_uuid(&read_fixture(&sweref()));
        let names: Vec<&str> = found.keys().map(String::as_str).collect();
        // The grave field, the cairn, the possible one, the mill (a part of it is on the map), the
        // hollow way (a line only) and the field (polygons only).
        assert_eq!(names, [GRAVE, CAIRN, POSSIBLE, MILL, ROAD, FIELD]);
        assert_eq!(found[CAIRN]["properties"]["assessment"], "Fornlämning");
        assert_eq!(
            found[POSSIBLE]["properties"]["assessment"],
            "Möjlig fornlämning"
        );
        assert_eq!(
            found[MILL]["properties"]["assessment"],
            "Övrig kulturhistorisk lämning"
        );
    }

    #[test]
    fn a_remain_has_one_shape_with_polygons_over_lines_over_points() {
        let found = by_uuid(&read_fixture(&sweref()));
        // The grave field has a line and two polygons: the polygons win, both parts are kept.
        assert_eq!(found[GRAVE]["geometry"]["type"], "MultiPolygon");
        assert_eq!(
            found[GRAVE]["geometry"]["coordinates"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(found[CAIRN]["geometry"]["type"], "MultiPoint");
        // The mill has a part far away; the remain is kept whole.
        assert_eq!(
            found[MILL]["geometry"]["coordinates"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        // A position is longitude first: Stockholm lies near 18° E, 59° N.
        let first = &found[CAIRN]["geometry"]["coordinates"][0];
        assert!((first[0].as_f64().unwrap() - 15.0).abs() < 5.0, "{first}");
        assert!((first[1].as_f64().unwrap() - 55.7).abs() < 2.0, "{first}");
    }

    #[test]
    fn only_remains_that_touch_the_box_are_kept() {
        let far = SwerefBox {
            min_e: 399_000.0,
            min_n: 6_189_000.0,
            max_e: 401_000.0,
            max_n: 6_191_000.0,
        };
        let found = by_uuid(&read_fixture(&far));
        // The far cairn and the far part of the mill, and nothing near the first box.
        assert_eq!(
            found.keys().map(String::as_str).collect::<Vec<_>>(),
            [MILL, FAR]
        );
        let empty = SwerefBox {
            min_e: 100_000.0,
            min_n: 6_000_000.0,
            max_e: 100_100.0,
            max_n: 6_000_100.0,
        };
        assert!(read_fixture(&empty).is_empty());
    }

    #[test]
    fn a_remain_is_listed_once_across_files() {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for _ in 0..2 {
            read_file(
                "https://pub.raa.se/x.gpkg",
                FIXTURE,
                &sweref(),
                &mut seen,
                &mut out,
            )
            .unwrap();
        }
        assert_eq!(out.len(), 6);
    }

    #[test]
    fn the_findings_are_monuments_by_assessment_with_a_link_to_the_register() {
        let source = sources().remove(0);
        let features = read_fixture(&sweref());
        let findings = source.findings(LAYER, &features);
        assert_eq!(findings.len(), 6);
        let kinds: Vec<(String, Option<String>)> = findings
            .iter()
            .map(|f| match &f.kind {
                FindingKind::Monument { kind, link } => (kind.clone(), link.clone()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert!(kinds.contains(&(
            "Fornlämning".to_string(),
            Some(format!("https://pub.raa.se/visa/objekt/lamning/{CAIRN}"))
        )));
        assert!(source.findings("other", &features).is_empty());
        // A stored feature with an assessment the notes do not list, or an id that is not one,
        // says nothing.
        let mut bad = features[0].clone();
        bad["properties"]["assessment"] = json!("Ingen antikvarisk bedömning");
        assert!(source.findings(LAYER, &[bad]).is_empty());
        let mut bad = features[0].clone();
        bad["properties"]["uuid"] = json!("x/../y");
        assert!(source.findings(LAYER, &[bad]).is_empty());
    }

    #[test]
    fn a_file_is_downloaded_once_and_kept_while_the_server_has_no_newer_one() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache");
        let part = dir.path().join("part");
        let url = file_url("stockholm");
        let first = server(Some("2026-11-30"));
        let bytes = bytes_of(&first, &url, &part, Some(&cache)).unwrap();
        assert_eq!(bytes, FIXTURE);
        assert_eq!(first.asked.borrow().len(), 1);
        // The same date: from the cache, no request.
        let again = bytes_of(&first, &url, &part, Some(&cache)).unwrap();
        assert_eq!(again, FIXTURE);
        assert_eq!(first.asked.borrow().len(), 1);
        // A newer date: downloaded, the older copy removed.
        let newer = server(Some("2026-12-01"));
        bytes_of(&newer, &url, &part, Some(&cache)).unwrap();
        assert_eq!(newer.asked.borrow().len(), 1);
        let names: Vec<String> = std::fs::read_dir(&cache)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(names[0].ends_with("-20261201.gpkg"), "{names:?}");
        // No date from the server: the newest copy is used.
        let undated = server(None);
        bytes_of(&undated, &url, &part, Some(&cache)).unwrap();
        assert!(undated.asked.borrow().is_empty());
    }

    #[test]
    fn an_answer_that_is_no_geopackage_is_refused() {
        struct Page;
        impl Fetcher for Page {
            fn get(&self, _url: &str) -> Result<Vec<u8>, FetchError> {
                Ok(b"<html>maintenance</html>".to_vec())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let err = bytes_of(
            &Page,
            "https://pub.raa.se/x.gpkg",
            &dir.path().join("part"),
            None,
        )
        .unwrap_err();
        assert!(err.to_string().contains("not a GeoPackage"), "{err}");
    }

    #[test]
    fn the_fetch_asks_the_files_of_the_cells_of_the_map_and_no_other() {
        let server = server(None);
        let dir = tempfile::tempdir().unwrap();
        let stockholm = Rect::new(coord! { x: 18.06, y: 59.32 }, coord! { x: 18.08, y: 59.33 });
        let source = sources().remove(0);
        let layers = source
            .fetch(&server, &stockholm, &dir.path().join("part"))
            .unwrap();
        // The fixture lies far from Stockholm: nothing touches the box, but the files were asked.
        assert!(layers[0].is_empty());
        let asked = server.asked.borrow();
        assert!(!asked.is_empty() && asked.len() <= MAX_FILES, "{asked:?}");
        assert!(
            asked
                .iter()
                .all(|u| u.starts_with(FOLDER) && u.ends_with(".gpkg")),
            "{asked:?}"
        );
        assert!(asked.iter().any(|u| u.ends_with("_kommun_stockholm.gpkg")));
    }

    #[test]
    fn a_box_over_too_many_municipalities_is_refused() {
        let server = server(None);
        let dir = tempfile::tempdir().unwrap();
        let sweden = Rect::new(coord! { x: 11.0, y: 55.0 }, coord! { x: 24.0, y: 69.0 });
        let err = sources()
            .remove(0)
            .fetch(&server, &sweden, &dir.path().join("part"))
            .unwrap_err();
        assert!(err.to_string().contains("municipalities"), "{err}");
        assert!(server.asked.borrow().is_empty());
    }

    #[test]
    fn the_limit_of_files_lets_twelve_municipalities_through_and_refuses_thirteen() {
        assert!(within_limit(0).is_ok());
        assert!(within_limit(MAX_FILES).is_ok());
        let err = within_limit(MAX_FILES + 1).unwrap_err();
        assert!(err.to_string().contains("meets 13 municipalities"), "{err}");
    }

    #[test]
    fn a_box_meets_a_shape_only_when_both_axes_overlap() {
        let bbox = SwerefBox {
            min_e: 100.0,
            min_n: 1000.0,
            max_e: 200.0,
            max_n: 1100.0,
        };
        assert!(bbox.meets([150.0, 1050.0, 160.0, 1060.0]));
        // Touching an edge counts.
        assert!(bbox.meets([200.0, 1100.0, 300.0, 1200.0]));
        assert!(bbox.meets([0.0, 900.0, 100.0, 1000.0]));
        // One axis overlaps and the other does not: east, west, north, south of the box.
        assert!(!bbox.meets([250.0, 1050.0, 260.0, 1060.0]));
        assert!(!bbox.meets([10.0, 1050.0, 20.0, 1060.0]));
        assert!(!bbox.meets([150.0, 1200.0, 160.0, 1300.0]));
        assert!(!bbox.meets([150.0, 900.0, 160.0, 950.0]));
    }

    #[test]
    fn the_cached_copies_of_a_file_are_those_with_its_name_and_the_suffix() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "x-20261129.gpkg",
            "x-20261130.gpkg",
            // The stem and a wrong suffix, another stem with the suffix, and the stem alone.
            "x-20261130.tmp",
            "y-20261130.gpkg",
            "x.gpkg",
        ] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let names: Vec<String> = copies_of(dir.path(), "x")
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["x-20261129.gpkg", "x-20261130.gpkg"]);
        assert!(copies_of(&dir.path().join("none"), "x").is_empty());
    }

    #[test]
    fn rings_and_lines_too_short_to_be_shapes_are_left_out() {
        let at = |e: f64| [e, 6_177_500.0];
        let parts = |polygons, lines, points| Parts {
            polygons,
            lines,
            points,
            touches: true,
        };
        // A ring of three positions is no ring; a polygon without a ring is dropped.
        let none = parts(vec![vec![vec![at(385_000.0); 3]]], vec![], vec![]);
        assert_eq!(shape_json(&none), None);
        let ring = vec![at(385_000.0), at(385_010.0), at(385_020.0), at(385_000.0)];
        let one = shape_json(&parts(
            vec![vec![ring.clone(), vec![at(1.0); 2]]],
            vec![],
            vec![],
        ))
        .unwrap();
        assert_eq!(one["type"], "MultiPolygon");
        // The short hole is dropped, the ring stays.
        assert_eq!(one["coordinates"][0].as_array().unwrap().len(), 1);
        // A line of one position is no line; of two, it is.
        assert_eq!(
            shape_json(&parts(vec![], vec![vec![at(385_000.0)]], vec![])),
            None
        );
        let line = shape_json(&parts(
            vec![],
            vec![vec![at(385_000.0)], vec![at(385_000.0), at(385_010.0)]],
            vec![],
        ))
        .unwrap();
        assert_eq!(line["type"], "MultiLineString");
        assert_eq!(line["coordinates"].as_array().unwrap().len(), 1);
        // Nothing at all says nothing.
        assert_eq!(shape_json(&parts(vec![], vec![], vec![])), None);
        let points = shape_json(&parts(vec![], vec![], vec![at(385_000.0)])).unwrap();
        assert_eq!(points["type"], "MultiPoint");
    }

    #[test]
    fn the_fetch_with_the_cache_reads_the_remains_and_keeps_the_files() {
        let server = server(Some("2026-11-30"));
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let source = sources().remove(0);
        let layers = source
            .fetch_cached(&server, &around_fixture(), &dir.path().join("part"), &cache)
            .unwrap();
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].len(), 6);
        let asked = server.asked.borrow().len();
        assert!(asked >= 1);
        // The files are in the cache: a second fetch asks nothing.
        let again = source
            .fetch_cached(&server, &around_fixture(), &dir.path().join("part"), &cache)
            .unwrap();
        assert_eq!(again, layers);
        assert_eq!(server.asked.borrow().len(), asked);
        // The plain fetch reads the same remains without a cache.
        let plain = source
            .fetch(&server, &around_fixture(), &dir.path().join("part"))
            .unwrap();
        assert_eq!(plain[0].len(), 6);
    }

    #[test]
    fn the_source_names_its_country_credit_and_layer() {
        let source = sources().remove(0);
        assert_eq!(source.country(), Some(Country::Se));
        assert_eq!(source.info().key, "lamningar");
        assert_eq!(
            source.info().credit,
            "Källa: Riksantikvarieämbetet (Public Domain)"
        );
        assert_eq!(source.info().layers, [LAYER]);
        assert_eq!(source.info().sections, [PermitSection::Monuments]);
        assert!(!source.info().sampled);
        assert!(source.info().gaps.is_some());
    }
}
