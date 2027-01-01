// SPDX-License-Identifier: AGPL-3.0-or-later

//! The land cover and the buildings of Switzerland from swissTLM3D (ADR 0209, ADR 0211): the
//! layers `TLM_BODENBEDECKUNG` and `TLM_GEBAEUDE_FOOTPRINT` of the national download, a zip of
//! 3.6 GB with the Shapefiles of the whole country. Each layer is cut into an eastern and a
//! western half of 0.4 to 0.6 GB packed and 1 to 1.5 GB unpacked (the table of the buildings
//! 1.2 GB), without a spatial index. So a map reads the header of each half by range (its
//! extent), unpacks the halves its area touches once into the cache, and reads them record by
//! record, keeping the polygons that meet the area. The land cover classes become the land use
//! classes (`nutzart`) the map already draws: woods, scrub, marsh and water; rock, scree and
//! boulders become bare ground of three kinds, which the engine draws as candidates (ADR 0210).
//! The buildings become ALKIS buildings and canopies.

use std::collections::{BTreeSet, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher};
use freemapper_adapter_api::note::{Arg, Note};
use freemapper_adapter_api::records::{EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
use freemapper_sources::shapefile::{self, Polygon};
use freemapper_sources::stac;
use freemapper_sources::zip_range::{self, Member};
use geo::orient::{Direction, Orient};
use geo::{Area, BoundingRect, Contains, InteriorPoint};
use geo_types::{LineString, MultiPolygon};
use serde_json::{Value, json};

use crate::lv95::Lv95;
use crate::rasters::{PROVIDER, STAC_API, area_in_lv95};

/// The collection of swissTLM3D.
pub const TLM_COLLECTION: &str = "ch.swisstopo.swisstlm3d";

/// Where the catalogue is asked for the releases: Switzerland and its surroundings.
const SWITZERLAND_BOX: [f64; 4] = [5.9, 45.7, 10.6, 47.9];

/// The two halves of the land cover, by the end of the name of their files.
const HALVES: [&str; 2] = ["ost", "west"];

/// The bytes of the header of a Shapefile.
const HEADER_BYTES: usize = 100;

/// The land use class (`nutzart`) of the bare ground that carries rock, scree and boulders.
pub const BARE_GROUND: &str = "Unland/Vegetationslose Fläche";
/// The kinds (`bez`) of that bare ground: the engine reads these three words (ADR 0210).
pub const ROCK: &str = "Fels";
pub const SCREE: &str = "Lockergestein";
pub const BOULDERS: &str = "Felsblöcke";

/// The classes of `OBJEKTART`, the land use class (`nutzart`) each one stands for and its kind
/// (`bez`). A class `locker` is the same ground with loose tree cover. Rock, scree and boulders
/// are bare ground of three kinds that the engine draws as terrain candidates (ADR 0210).
const CLASSES: [(&str, &str, Option<&str>); 13] = [
    ("Wald", "Wald", None),
    ("Gebueschwald", "Wald", None),
    ("Wald offen", "Wald", None),
    ("Gehoelzflaeche", "Gehölz", None),
    ("Stehende Gewaesser", "Stehendes Gewässer", None),
    ("Fliessgewaesser", "Fließgewässer", None),
    ("Feuchtgebiet", "Sumpf", None),
    ("Fels", BARE_GROUND, Some(ROCK)),
    ("Fels locker", BARE_GROUND, Some(ROCK)),
    ("Lockergestein", BARE_GROUND, Some(SCREE)),
    ("Lockergestein locker", BARE_GROUND, Some(SCREE)),
    ("Felsbloecke", BARE_GROUND, Some(BOULDERS)),
    ("Felsbloecke locker", BARE_GROUND, Some(BOULDERS)),
];

/// The classes that have no land use class and are left out without a word: glaciers and snow
/// (no symbol of the maps has them, ADR 0210).
const LEFT_OUT: [&str; 2] = ["Gletscher", "Schneefeld Toteis"];

/// The land use class and the kind of a class of swissTLM3D.
fn nutzart(objektart: &str) -> Option<(&'static str, Option<&'static str>)> {
    CLASSES
        .iter()
        .find(|(class, _, _)| *class == objektart)
        .map(|(_, nutzart, bez)| (*nutzart, *bez))
}

/// The land cover of swissTLM3D as the land use of a map area. The engine puts the fetcher
/// behind the policy of the adapter before it asks (ADR 0322).
pub struct TlmLandCover;

/// The newest release of swissTLM3D: its id and the address of its Shapefile archive.
fn newest_release(fetcher: &dyn Fetcher) -> Result<(String, String), FetchError> {
    let items = stac::search(fetcher, STAC_API, TLM_COLLECTION, SWITZERLAND_BOX, 100)?;
    items
        .iter()
        .filter_map(|item| {
            let (_, asset) = item
                .assets
                .iter()
                .find(|(name, _)| name.ends_with(".shp.zip"))?;
            Some((item.datetime.clone(), item.id.clone(), asset.href.clone()))
        })
        .max()
        .map(|(_, id, href)| (id, href))
        .ok_or_else(|| FetchError::Http {
            url: STAC_API.to_string(),
            message: "the catalogue lists no Shapefile archive of swissTLM3D".to_string(),
        })
}

/// A release id from the catalogue as the name of a folder of the cache: letters, digits and
/// `_.-` only, and not `.` or `..`. The id comes from a server and is joined to a path.
fn folder_of(release: &str) -> Result<String, FetchError> {
    let plain = !release.is_empty()
        && release != "."
        && release != ".."
        && release
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b));
    if plain {
        Ok(release.to_string())
    } else {
        Err(FetchError::Http {
            url: STAC_API.to_string(),
            message: format!("`{release}` is not the name of a release of swissTLM3D"),
        })
    }
}

/// A layer of swissTLM3D that is read: each comes in an eastern and a western half.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    /// `TLM_BODENBEDECKUNG`: woods, water, rock and the like.
    LandCover,
    /// `TLM_GEBAEUDE_FOOTPRINT`: the footprints of buildings and similar structures.
    Buildings,
}

impl Layer {
    /// The name of the files of `half` in the archive, lower case and without the extension.
    fn stem(self, half: &str) -> String {
        match self {
            Self::LandCover => format!("swisstlm3d_tlm_bodenbedeckung_{half}"),
            Self::Buildings => format!("swisstlm3d_tlm_gebaeude_footprint_{half}"),
        }
    }

    /// The start of the names of the files in the cache.
    fn file(self) -> &'static str {
        match self {
            Self::LandCover => "bodenbedeckung",
            Self::Buildings => "gebaeude",
        }
    }

    /// What the layer is called in messages.
    fn label(self) -> &'static str {
        match self {
            Self::LandCover => "land cover",
            Self::Buildings => "buildings",
        }
    }
}

/// The member of the archive for `half` of `layer` and the extension `ext` (`shp` or `dbf`).
fn member_of<'a>(
    members: &'a [Member],
    url: &str,
    layer: Layer,
    half: &str,
    ext: &str,
) -> Result<&'a Member, FetchError> {
    let wanted = format!("{}.{ext}", layer.stem(half));
    zip_range::find_member(members, |name| name == wanted).ok_or_else(|| {
        zip_range::refused(
            url,
            format!("the archive has no file `{wanted}` (a layer of another name)"),
        )
    })
}

/// Whether `file` holds exactly `bytes` bytes: the unpacked size of its member, which
/// [`zip_range::stream_member`] checked against the CRC when it wrote the file.
fn is_unpacked(file: &Path, bytes: u64) -> bool {
    std::fs::metadata(file).is_ok_and(|m| m.len() == bytes)
}

/// The first bytes of a file.
fn head_of(file: &Path) -> Option<Vec<u8>> {
    let mut head = Vec::new();
    File::open(file)
        .ok()?
        .take(HEADER_BYTES as u64)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

fn overlaps(a: &BoundingBox, b: &BoundingBox) -> bool {
    a.min_e <= b.max_e && a.max_e >= b.min_e && a.min_n <= b.max_n && a.max_n >= b.min_n
}

/// The files of the halves that the area touches, and the release they belong to. Online the
/// archive is asked for its members; offline the newest release in the cache is used.
struct Plan {
    url: String,
    /// The folder of the release in the cache.
    dir: PathBuf,
    /// The half, its Shapefile and table as members of the archive.
    halves: Vec<(&'static str, Member, Member)>,
}

/// The newest release folder in `root`, by its name.
fn newest_cached(root: &Path) -> Option<PathBuf> {
    std::fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .max_by_key(|entry| entry.file_name())
        .map(|entry| entry.path())
}

fn corrupt(file: &Path, message: String) -> FetchError {
    FetchError::CorruptArchive {
        url: file.display().to_string(),
        message,
    }
}

/// The records of `layer` in the halves that touch `lv95`, with the classes as they are written.
fn read_halves(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    root: &Path,
    layer: Layer,
    lv95: &BoundingBox,
    progress: &mut dyn FnMut(Note),
) -> Result<Vec<shapefile::ShapeRecord>, FetchError> {
    let mut found = Vec::new();
    let plan = match mode {
        FetchMode::Online => {
            let (release, url) = newest_release(fetcher)?;
            let members = zip_range::read_members(fetcher, &url)?;
            let mut halves = Vec::new();
            for half in HALVES {
                halves.push((
                    half,
                    member_of(&members, &url, layer, half, "shp")?.clone(),
                    member_of(&members, &url, layer, half, "dbf")?.clone(),
                ));
            }
            Some(Plan {
                url,
                dir: root.join(folder_of(&release)?),
                halves,
            })
        }
        FetchMode::Offline => None,
    };
    let dir = match &plan {
        Some(plan) => plan.dir.clone(),
        None => newest_cached(root).ok_or_else(|| FetchError::NotStored {
            label: format!("{} (swisstopo swissTLM3D)", layer.label()),
            path: root.to_path_buf(),
        })?,
    };
    for half in HALVES {
        let (shp, dbf) = (
            dir.join(format!("{}_{half}.shp", layer.file())),
            dir.join(format!("{}_{half}.dbf", layer.file())),
        );
        let members = plan
            .as_ref()
            .and_then(|p| p.halves.iter().find(|(h, _, _)| *h == half));
        let cached = match members {
            Some((_, shp_member, _)) => is_unpacked(&shp, shp_member.uncompressed()),
            None => shp.exists() && dbf.exists(),
        };
        // The extent of the half: from the file when it is unpacked, else from the archive, and
        // kept in a small file of its own, so that an offline run knows which half an area
        // needs when the half is not unpacked.
        let kept = dir.join(format!("{}_{half}.head", layer.file()));
        let head = match (members, cached) {
            (_, true) => head_of(&shp),
            (Some((_, shp_member, _)), false) => plan
                .as_ref()
                .and_then(|p| {
                    zip_range::read_member_head(fetcher, &p.url, shp_member, HEADER_BYTES).ok()
                })
                .inspect(|head| {
                    // Only a convenience for later runs: a failure to write it costs nothing.
                    let _ =
                        std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&kept, head));
                }),
            (None, false) => head_of(&kept),
        };
        let extent =
            head.as_deref()
                .and_then(shapefile::header_box)
                .ok_or_else(|| match members {
                    Some(_) => FetchError::Http {
                        url: shp.display().to_string(),
                        message: format!("the header of the {} file cannot be read", layer.label()),
                    },
                    None => FetchError::NotStored {
                        label: format!("{} (swisstopo swissTLM3D)", layer.label()),
                        path: shp.clone(),
                    },
                })?;
        if !overlaps(&extent, lv95) {
            continue;
        }
        if plan.is_none() && !cached {
            return Err(FetchError::NotStored {
                label: format!("{} (swisstopo swissTLM3D)", layer.label()),
                path: shp,
            });
        }
        progress(freemapper_adapter_api::note!(
            "progress-model-read",
            model = freemapper_adapter_api::note::model(&format!(
                "swisstopo swissTLM3D {} ({})",
                layer.label(),
                half.to_uppercase()
            ))
        ));
        // The table of a release is up to 1.2 GB unpacked: streamed to the cache like the
        // Shapefile, not read as a small member.
        if let (Some(plan), Some((_, shp_member, dbf_member))) = (&plan, members) {
            std::fs::create_dir_all(&dir).map_err(|e| FetchError::Io(dir.clone(), e))?;
            if !is_unpacked(&dbf, dbf_member.uncompressed()) {
                zip_range::stream_member(fetcher, &plan.url, dbf_member, &dbf, progress)?;
            }
            if !cached {
                zip_range::stream_member(fetcher, &plan.url, shp_member, &shp, progress)?;
            }
        }
        // Neither file is read as a whole: the Shapefile record by record, the table (up to
        // 1.2 GB for the buildings) row by row for the records that are kept.
        let table = File::open(&dbf).map_err(|e| FetchError::Io(dbf.clone(), e))?;
        let file = File::open(&shp).map_err(|e| FetchError::Io(shp.clone(), e))?;
        let records =
            shapefile::polygons_in_reader(BufReader::with_capacity(4 << 20, file), table, lv95)
                .map_err(|message| corrupt(&shp, message))?;
        found.extend(records);
    }
    Ok(found)
}

/// MB of the download of the larger half of the land cover and of the buildings, packed with
/// the table (590 + 13 MB and 428 + 65 MB in the release of 2026-02); the half is chosen by the
/// area.
const LAND_COVER_MB: f64 = 600.0;
const BUILDINGS_MB: f64 = 490.0;

/// The estimate items of the two layers: the larger half of each, unless the cache holds it.
pub fn estimate_items(cache: &freemapper_adapter_api::cache::CacheDir) -> Vec<EstimateItem> {
    let root = cache.provider_dir(PROVIDER).join("tlm3d");
    let item = |layer: Layer, what: &str, megabytes: f64| EstimateItem {
        what: what.to_string(),
        megabytes,
        cached: newest_cached(&root).is_some_and(|dir| {
            HALVES
                .iter()
                .any(|half| dir.join(format!("{}_{half}.shp", layer.file())).exists())
        }),
        part: Part::MapData,
        store: Store::Cache,
    };
    vec![
        item(
            Layer::LandCover,
            "swisstopo land cover (swissTLM3D)",
            LAND_COVER_MB,
        ),
        item(
            Layer::Buildings,
            "swisstopo buildings (swissTLM3D)",
            BUILDINGS_MB,
        ),
    ]
}

/// A ring of LV95 positions as a ring in the CRS of the map.
fn project_ring(ring: &[[f64; 2]], crs: Crs) -> Vec<[f64; 2]> {
    ring.iter()
        .map(|&[easting, northing]| {
            let at: LatLon = Lv95 { easting, northing }.inverse_accurate();
            let p = crs.forward(at);
            [p.easting, p.northing]
        })
        .collect()
}

/// The GeoJSON geometry of the polygons of a record, in the CRS of the map.
fn geometry(polygons: &[Polygon], crs: Crs) -> Value {
    let projected: Vec<Vec<Vec<[f64; 2]>>> = polygons
        .iter()
        .map(|polygon| polygon.iter().map(|ring| project_ring(ring, crs)).collect())
        .collect();
    match projected.as_slice() {
        [one] => json!({ "type": "Polygon", "coordinates": one }),
        many => json!({ "type": "MultiPolygon", "coordinates": many }),
    }
}

/// The land use features of `records`, and the classes that have no land use class and are not
/// left out on purpose.
fn features(records: &[shapefile::ShapeRecord], crs: Crs) -> (Vec<Value>, Vec<String>) {
    let (mut out, mut unknown, mut seen) = (Vec::new(), BTreeSet::new(), HashSet::new());
    for record in records {
        let class = record.fields.get("OBJEKTART").map_or("", String::as_str);
        let Some((nutzart, bez)) = nutzart(class) else {
            if !LEFT_OUT.contains(&class) {
                unknown.insert(class.to_string());
            }
            continue;
        };
        let oid = record.fields.get("UUID").cloned().unwrap_or_default();
        if !oid.is_empty() && !seen.insert(oid.clone()) {
            continue;
        }
        out.push(json!({
            "type": "Feature",
            "id": oid,
            "geometry": geometry(&record.polygons, crs),
            "properties": { "oid": oid, "nutzart": nutzart, "bez": bez },
        }));
    }
    (out, unknown.into_iter().collect())
}

/// `gebnutzbez` of a building and of a structure that is none (ALKIS words, which the engine
/// reads).
const BUILDING: &str = "Gebäude";
const STRUCTURE: &str = "Sonstiges Bauwerk oder sonstige Einrichtung";
/// `funktion` of a roof on posts, which the engine draws as a canopy.
const CANOPY: &str = "Überdachung";

/// The classes of `OBJEKTART` of the buildings that are buildings.
const BUILDING_CLASSES: [&str; 7] = [
    "Gebaeude",
    "Hochhaus",
    "Sakrales Gebaeude",
    "Kapelle",
    "Turm",
    "Sakraler Turm",
    "Treibhaus",
];

/// The classes that are canopies: open buildings and roofs on posts.
const CANOPY_CLASSES: [&str; 2] = ["Offenes Gebaeude", "Flugdach"];

/// The classes that are left out without a word: tanks, large walls (the map draws walls from
/// its own sources), buildings under construction, covers over roads (`Einhausung`) and
/// underground buildings, which the engine does not draw.
const STRUCTURES_LEFT_OUT: [&str; 5] = [
    "Lagertank",
    "Mauer gross",
    "Im Bau",
    "Einhausung",
    "Unterirdisches Gebaeude",
];

/// The day of a date as the table writes it (`20251017`) as `2025-10-17`.
fn day(text: &str) -> Option<String> {
    let digits: &[u8] = text.as_bytes();
    (digits.len() == 8 && digits.iter().all(u8::is_ascii_digit))
        .then(|| format!("{}-{}-{}", &text[..4], &text[4..6], &text[6..]))
}

/// A building of the table with its outline in the CRS of the map.
struct Footprint {
    oid: String,
    kind: &'static str,
    function: String,
    changed: Option<String>,
    shape: MultiPolygon<f64>,
}

/// The polygons of a record as polygons of the map in the CRS `crs`, outer ring first.
fn polygons_of(polygons: &[Polygon], crs: Crs) -> MultiPolygon<f64> {
    MultiPolygon(
        polygons
            .iter()
            .filter_map(|polygon| {
                let mut rings = polygon.iter().map(|ring| {
                    LineString::from(
                        project_ring(ring, crs)
                            .into_iter()
                            .map(|[x, y]| (x, y))
                            .collect::<Vec<_>>(),
                    )
                });
                let outer = rings.next()?;
                Some(geo_types::Polygon::new(outer, rings.collect()))
            })
            .collect(),
    )
}

/// The ring of a map polygon as GeoJSON positions.
fn ring_json(ring: &LineString<f64>) -> Value {
    Value::Array(ring.coords().map(|c| json!([c.x, c.y])).collect())
}

/// The footprints of swissTLM3D lie over each other: the outline of a roof over the one of a
/// lower part, a building over the arcade it stands on (in the old town of Bern a fifth of the
/// area is counted twice). Drawn one by one they darken where they overlap and show their edges.
/// So the footprints of one kind that overlap or touch are one area: the union of each kind, as
/// polygons with their holes. An area keeps what the largest footprint inside it says (oid, use,
/// day of the change), the footprints being taken in the order of their oids so that the result
/// does not depend on the order of the file.
fn dissolve(mut footprints: Vec<Footprint>) -> Vec<Value> {
    footprints.sort_by(|a, b| a.oid.cmp(&b.oid));
    let mut out = Vec::new();
    for kind in [BUILDING, STRUCTURE] {
        let members: Vec<&Footprint> = footprints.iter().filter(|f| f.kind == kind).collect();
        let polygons: Vec<geo_types::Polygon<f64>> = members
            .iter()
            .flat_map(|m| m.shape.0.iter().map(|p| p.orient(Direction::Default)))
            .collect();
        // A point inside each footprint, and its area: who gives a merged area its name.
        let inside: Vec<(Option<geo_types::Point<f64>>, f64)> = members
            .iter()
            .map(|m| (m.shape.interior_point(), m.shape.unsigned_area()))
            .collect();
        for merged in geo::unary_union(polygons.iter()).0 {
            let Some(rect) = merged.bounding_rect() else {
                continue;
            };
            let mut home: Option<(usize, f64)> = None;
            for (i, (point, area)) in inside.iter().enumerate() {
                let Some(point) = point else { continue };
                if rect.contains(point)
                    && merged.contains(point)
                    && home.is_none_or(|(_, best)| *area > best)
                {
                    home = Some((i, *area));
                }
            }
            let Some((i, _)) = home else { continue };
            let member = members[i];
            let mut properties = json!({
                "oid": member.oid,
                "gebnutzbez": member.kind,
                "funktion": member.function,
            });
            if let Some(changed) = &member.changed {
                properties["aktualit"] = json!(changed);
            }
            let rings: Vec<Value> = std::iter::once(merged.exterior())
                .chain(merged.interiors())
                .map(ring_json)
                .collect();
            out.push(json!({
                "type": "Feature",
                "id": member.oid,
                "geometry": { "type": "Polygon", "coordinates": rings },
                "properties": properties,
            }));
        }
    }
    out
}

/// The building features of `records`, in the schema of the ALKIS buildings (overlapping
/// footprints dissolved, see [`dissolve`]), and the classes that are new.
fn building_features(records: &[shapefile::ShapeRecord], crs: Crs) -> (Vec<Value>, Vec<String>) {
    let (mut footprints, mut unknown, mut seen) = (Vec::new(), BTreeSet::new(), HashSet::new());
    for record in records {
        let class = record.fields.get("OBJEKTART").map_or("", String::as_str);
        let (kind, function) = if BUILDING_CLASSES.contains(&class) {
            // The use of the building where the table names one, else its class.
            let use_ = record.fields.get("NUTZUNG").map_or(class, String::as_str);
            (BUILDING, use_)
        } else if CANOPY_CLASSES.contains(&class) {
            (STRUCTURE, CANOPY)
        } else {
            if !STRUCTURES_LEFT_OUT.contains(&class) {
                unknown.insert(class.to_string());
            }
            continue;
        };
        let Some(oid) = record.fields.get("UUID").filter(|oid| !oid.is_empty()) else {
            continue;
        };
        if !seen.insert(oid.clone()) {
            continue;
        }
        footprints.push(Footprint {
            oid: oid.clone(),
            kind,
            function: function.to_string(),
            changed: record.fields.get("DATUM_AEND").and_then(|d| day(d)),
            shape: polygons_of(&record.polygons, crs),
        });
    }
    (dissolve(footprints), unknown.into_iter().collect())
}

impl TlmLandCover {
    /// The records of `layer` that meet the map area, and the folder of the cache they came from.
    fn records(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
        layer: Layer,
    ) -> Result<Vec<shapefile::ShapeRecord>, FetchError> {
        let root = env.cache.provider_dir(PROVIDER).join("tlm3d");
        let lv95 = area_in_lv95(area.crs, &area.bbox).ok_or_else(|| FetchError::Http {
            url: STAC_API.to_string(),
            message: "the map area has no position in LV95".to_string(),
        })?;
        read_halves(env.fetcher, env.mode, &root, layer, &lv95, env.progress)
    }
}

/// Names the classes of a release that this stage knows nothing of, once each.
fn warn_about(unknown: Vec<String>, progress: &mut dyn FnMut(Note)) {
    for class in unknown {
        progress(freemapper_adapter_api::note!(
            "warning-error",
            error = Arg::error(std::io::Error::other(format!(
                "the class `{class}` of swissTLM3D has no use on the map and is left out"
            )))
        ));
    }
}

impl AlkisSource for TlmLandCover {
    /// The footprints of swissTLM3D: buildings, and canopies where a building is open.
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let records = self.records(env, area, Layer::Buildings)?;
        let (features, unknown) = building_features(&records, area.crs);
        warn_about(unknown, env.progress);
        Ok(AlkisPart {
            features,
            crs: area.crs,
        })
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let records = self.records(env, area, Layer::LandCover)?;
        let (features, unknown) = features(&records, area.crs);
        warn_about(unknown, env.progress);
        Ok(AlkisPart {
            features,
            crs: area.crs,
        })
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::geometry::RegionBox;
    use std::cell::Cell;
    use std::collections::BTreeMap;

    use chrono::NaiveDate;
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::fetch::ByteRange;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::shapefile::test_support::{Entry, shape_files};
    use freemapper_sources::zip_range::test_support::archive;

    use super::*;
    use crate::rasters::testing::area;
    use crate::switzerland::Switzerland;

    const ZIP: &str = "https://data.geo.admin.ch/tlm/swisstlm3d_2022-03_2056_5728.shp.zip";
    const OLD_ZIP: &str = "https://data.geo.admin.ch/tlm/swisstlm3d_2021-04_2056_5728.shp.zip";

    type Ring = Vec<[f64; 2]>;

    /// A square with the corner (`x`, `y`), clockwise as an outer ring is.
    fn square(x: f64, y: f64, side: f64) -> Ring {
        vec![
            [x, y],
            [x, y + side],
            [x + side, y + side],
            [x + side, y],
            [x, y],
        ]
    }

    fn hole(x: f64, y: f64, side: f64) -> Ring {
        let mut ring = square(x, y, side);
        ring.reverse();
        ring
    }

    /// A Shapefile and its table for the records (class, id, rings), with the box of the file
    /// in the header as swisstopo writes it: the box of `extent`.
    fn files(records: &[(&str, &str, Vec<Ring>)], extent: [f64; 4]) -> (Vec<u8>, Vec<u8>) {
        let fields: Vec<[(&str, &str); 2]> = records
            .iter()
            .map(|(class, id, _)| [("OBJEKTART", *class), ("UUID", *id)])
            .collect();
        type Entry<'a> = (&'a [(&'a str, &'a str)], &'a [Ring]);
        let entries: Vec<Entry> = records
            .iter()
            .zip(&fields)
            .map(|((_, _, rings), f)| (f.as_slice(), rings.as_slice()))
            .collect();
        let (mut shp, dbf) = shape_files(&entries);
        for (i, v) in extent.iter().enumerate() {
            shp[36 + 8 * i..44 + 8 * i].copy_from_slice(&v.to_le_bytes());
        }
        (shp, dbf)
    }

    /// The east half: land cover around Bern, with a class of each kind. The first four records
    /// meet the area of `area()`, the others do not or are left out.
    fn east() -> (Vec<u8>, Vec<u8>) {
        files(
            &[
                (
                    "Wald",
                    "u-wald",
                    vec![square(2_599_980.0, 1_199_980.0, 20.0)],
                ),
                (
                    "Gehoelzflaeche",
                    "u-gehoelz",
                    vec![
                        square(2_600_005.0, 1_199_990.0, 30.0),
                        hole(2_600_010.0, 1_199_995.0, 5.0),
                    ],
                ),
                (
                    "Feuchtgebiet",
                    "u-sumpf",
                    vec![
                        square(2_600_010.0, 1_200_010.0, 5.0),
                        square(2_599_960.0, 1_200_020.0, 5.0),
                    ],
                ),
                (
                    "Stehende Gewaesser",
                    "u-see",
                    vec![square(2_599_990.0, 1_200_020.0, 8.0)],
                ),
                (
                    "Fliessgewaesser",
                    "u-bach",
                    vec![square(2_600_020.0, 1_200_020.0, 4.0)],
                ),
                (
                    "Fels",
                    "u-fels",
                    vec![square(2_599_985.0, 1_199_985.0, 4.0)],
                ),
                (
                    "Lockergestein locker",
                    "u-schutt",
                    vec![square(2_599_970.0, 1_199_970.0, 5.0)],
                ),
                (
                    "Felsbloecke",
                    "u-bloecke",
                    vec![square(2_599_975.0, 1_199_965.0, 5.0)],
                ),
                (
                    "Fels locker",
                    "u-fels-locker",
                    vec![square(2_599_965.0, 1_199_965.0, 4.0)],
                ),
                (
                    "Gletscher",
                    "u-eis",
                    vec![square(2_599_990.0, 1_199_990.0, 4.0)],
                ),
                (
                    "Seltsam",
                    "u-seltsam",
                    vec![square(2_599_995.0, 1_199_995.0, 4.0)],
                ),
                (
                    "Wald",
                    "u-fern",
                    vec![square(2_601_500.0, 1_201_500.0, 20.0)],
                ),
            ],
            [2_599_000.0, 1_199_000.0, 2_601_999.0, 1_201_999.0],
        )
    }

    /// The west half: far away, except where `reach` says its header box reaches.
    fn west(reach: bool) -> (Vec<u8>, Vec<u8>) {
        let extent = if reach {
            [2_480_000.0, 1_100_000.0, 2_600_020.0, 1_200_030.0]
        } else {
            [2_480_000.0, 1_100_000.0, 2_598_999.0, 1_200_000.0]
        };
        files(
            &[
                (
                    "Wald",
                    "u-west",
                    vec![square(2_490_000.0, 1_110_000.0, 20.0)],
                ),
                // The same area as in the east: a record that two halves deliver once.
                (
                    "Wald",
                    "u-wald",
                    vec![square(2_599_980.0, 1_199_980.0, 20.0)],
                ),
            ],
            extent,
        )
    }

    /// The east half of the buildings: one of each kind the adapter knows, inside the area,
    /// and a building far away. `NUTZUNG` and `DATUM_AEND` where a record has them.
    fn east_buildings() -> (Vec<u8>, Vec<u8>) {
        building_files(
            &[
                (
                    "Gebaeude",
                    "b-haus",
                    "",
                    "20251017",
                    square(2_599_980.0, 1_199_980.0, 10.0),
                ),
                (
                    "Hochhaus",
                    "b-park",
                    "Parkhaus",
                    "20240101",
                    square(2_599_995.0, 1_199_980.0, 10.0),
                ),
                (
                    "Offenes Gebaeude",
                    "b-offen",
                    "",
                    "",
                    square(2_600_010.0, 1_199_980.0, 6.0),
                ),
                (
                    "Flugdach",
                    "b-dach",
                    "",
                    "20230303",
                    square(2_600_020.0, 1_199_980.0, 6.0),
                ),
                (
                    "Lagertank",
                    "b-tank",
                    "",
                    "",
                    square(2_599_980.0, 1_199_995.0, 5.0),
                ),
                (
                    "Mauer gross",
                    "b-mauer",
                    "",
                    "",
                    square(2_599_990.0, 1_199_995.0, 5.0),
                ),
                (
                    "Im Bau",
                    "b-bau",
                    "",
                    "",
                    square(2_599_999.0, 1_199_995.0, 5.0),
                ),
                (
                    "Seltsam",
                    "b-seltsam",
                    "",
                    "",
                    square(2_600_008.0, 1_199_995.0, 5.0),
                ),
                (
                    "Gebaeude",
                    "b-fern",
                    "",
                    "",
                    square(2_601_500.0, 1_201_500.0, 10.0),
                ),
            ],
            [2_599_000.0, 1_199_000.0, 2_601_999.0, 1_201_999.0],
        )
    }

    /// The west half of the buildings: far away, with one building that the east half has too.
    fn west_buildings(reach: bool) -> (Vec<u8>, Vec<u8>) {
        let extent = if reach {
            [2_480_000.0, 1_100_000.0, 2_600_020.0, 1_200_030.0]
        } else {
            [2_480_000.0, 1_100_000.0, 2_598_999.0, 1_200_000.0]
        };
        building_files(
            &[
                (
                    "Gebaeude",
                    "b-west",
                    "",
                    "",
                    square(2_490_000.0, 1_110_000.0, 10.0),
                ),
                (
                    "Gebaeude",
                    "b-haus",
                    "",
                    "20251017",
                    square(2_599_980.0, 1_199_980.0, 10.0),
                ),
            ],
            extent,
        )
    }

    /// A Shapefile and its table of buildings (class, id, use, day of the change, outline) with
    /// the box of the header set to `extent`.
    fn building_files(
        records: &[(&str, &str, &str, &str, Ring)],
        extent: [f64; 4],
    ) -> (Vec<u8>, Vec<u8>) {
        let fields: Vec<[(&str, &str); 4]> = records
            .iter()
            .map(|(class, id, use_, changed, _)| {
                [
                    ("OBJEKTART", *class),
                    ("UUID", *id),
                    ("NUTZUNG", *use_),
                    ("DATUM_AEND", *changed),
                ]
            })
            .collect();
        let rings: Vec<[Ring; 1]> = records.iter().map(|r| [r.4.clone()]).collect();
        let entries: Vec<Entry<'_>> = fields
            .iter()
            .zip(&rings)
            .map(|(f, r)| (f.as_slice(), r.as_slice()))
            .collect();
        let (mut shp, dbf) = shape_files(&entries);
        for (i, v) in extent.iter().enumerate() {
            shp[36 + 8 * i..44 + 8 * i].copy_from_slice(&v.to_le_bytes());
        }
        (shp, dbf)
    }

    fn zip_of(west_reaches: bool) -> Vec<u8> {
        let (east_shp, east_dbf) = east();
        let (west_shp, west_dbf) = west(west_reaches);
        let (east_b_shp, east_b_dbf) = east_buildings();
        let (west_b_shp, west_b_dbf) = west_buildings(west_reaches);
        archive(&[
            (
                "TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_OST.shp",
                east_shp,
                true,
            ),
            (
                "TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_OST.dbf",
                east_dbf,
                true,
            ),
            (
                "TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_WEST.shp",
                west_shp,
                true,
            ),
            (
                "TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_WEST.dbf",
                west_dbf,
                true,
            ),
            (
                "TLM_BAUTEN/swissTLM3D_TLM_GEBAEUDE_FOOTPRINT_OST.shp",
                east_b_shp,
                true,
            ),
            (
                "TLM_BAUTEN/swissTLM3D_TLM_GEBAEUDE_FOOTPRINT_OST.dbf",
                east_b_dbf,
                true,
            ),
            (
                "TLM_BAUTEN/swissTLM3D_TLM_GEBAEUDE_FOOTPRINT_WEST.shp",
                west_b_shp,
                true,
            ),
            (
                "TLM_BAUTEN/swissTLM3D_TLM_GEBAEUDE_FOOTPRINT_WEST.dbf",
                west_b_dbf,
                true,
            ),
            (
                "TLM_AREALE/swissTLM3D_TLM_NUTZUNGSAREAL.shp",
                vec![1; 300],
                true,
            ),
        ])
    }

    fn catalogue(items: &[(&str, &str, &str)]) -> Vec<u8> {
        let features: Vec<String> = items
            .iter()
            .map(|(id, datetime, href)| {
                format!(
                    r#"{{"id":"{id}","collection":"x","properties":{{"datetime":"{datetime}"}},
                    "assets":{{"{id}_2056_5728.gdb.zip":{{"href":"https://data.geo.admin.ch/{id}.gdb.zip"}},
                    "{id}_2056_5728.shp.zip":{{"href":"{href}"}}}}}}"#
                )
            })
            .collect();
        format!(
            r#"{{"type":"FeatureCollection","features":[{}],"links":[]}}"#,
            features.join(",")
        )
        .into_bytes()
    }

    /// The services: the catalogue with an older release (not served) listed after the newer,
    /// and the archive of the newer.
    fn served(west_reaches: bool) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={TLM_COLLECTION}"),
            catalogue(&[
                ("swisstlm3d_2022-03", "2022-03-01T00:00:00Z", ZIP),
                ("swisstlm3d_2021-04", "2021-04-01T00:00:00Z", OLD_ZIP),
            ]),
        );
        fetcher.insert(ZIP, zip_of(west_reaches));
        fetcher
    }

    /// Counts the ranges that are asked for.
    struct Counting<'a> {
        inner: &'a MapFetcher,
        ranges: Cell<u32>,
    }

    impl Fetcher for Counting<'_> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.inner.get(url)
        }

        fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.ranges.set(self.ranges.get() + 1);
            self.inner.get_range(url, range)
        }
    }

    fn adapter() -> Switzerland {
        Switzerland::new(&[])
    }

    fn fetch_area() -> FetchArea {
        FetchArea {
            region_bbox: RegionBox::in_region_crs(area()),
            crs: Crs::Utm32,
            bbox: area(),
        }
    }

    /// One fetch of the land use of `area()`: the result and the ids of the notes.
    fn land_use(
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        cache: &Path,
    ) -> (Result<AlkisPart, AdapterError>, Vec<String>) {
        fetch_part(Layer::LandCover, fetcher, mode, cache)
    }

    /// The same for the buildings.
    fn buildings(
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        cache: &Path,
    ) -> (Result<AlkisPart, AdapterError>, Vec<String>) {
        fetch_part(Layer::Buildings, fetcher, mode, cache)
    }

    fn fetch_part(
        layer: Layer,
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        cache: &Path,
    ) -> (Result<AlkisPart, AdapterError>, Vec<String>) {
        let cache = CacheDir::new(cache.to_path_buf());
        let regions = Registry::new();
        let mut notes = Vec::new();
        let result = {
            let mut progress = |n: Note| notes.push(n.id().to_string());
            let adapter = adapter();
            // The fetcher as the engine hands it to the adapter: behind the hosts of its policy.
            let fetcher = freemapper_adapter_api::testing::held(&adapter, fetcher);
            let mut env = AdapterEnv {
                fetcher: &fetcher,
                regions: &regions,
                cache: &cache,
                mode,
                today: NaiveDate::from_ymd_opt(2026, 11, 29).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            let area = fetch_area();
            match layer {
                Layer::LandCover => adapter.alkis_source().land_use(&mut env, &area),
                Layer::Buildings => adapter.alkis_source().buildings(&mut env, &area),
            }
        };
        (result, notes)
    }

    impl Switzerland {
        fn alkis_source(&self) -> &dyn AlkisSource {
            use freemapper_adapter_api::adapter::RegionAdapter;
            self.alkis().expect("the land cover")
        }
    }

    fn nutzarten(part: &AlkisPart) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = part
            .features
            .iter()
            .map(|f| {
                (
                    f["properties"]["oid"].as_str().unwrap().to_string(),
                    f["properties"]["nutzart"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        out.sort();
        out
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_string(), b.to_string())
    }

    #[test]
    fn the_classes_become_land_use_and_rock_scree_and_boulders_bare_ground_and_ice_is_left_out() {
        let scratch = tempfile::tempdir().unwrap();
        let (part, notes) = land_use(&served(false), FetchMode::Online, scratch.path());
        let part = part.unwrap();
        assert_eq!(part.crs, Crs::Utm32);
        assert_eq!(
            nutzarten(&part),
            [
                pair("u-bach", "Fließgewässer"),
                pair("u-bloecke", BARE_GROUND),
                pair("u-fels", BARE_GROUND),
                pair("u-fels-locker", BARE_GROUND),
                pair("u-gehoelz", "Gehölz"),
                pair("u-schutt", BARE_GROUND),
                pair("u-see", "Stehendes Gewässer"),
                pair("u-sumpf", "Sumpf"),
                pair("u-wald", "Wald"),
            ]
        );
        // The three kinds of bare ground say what they are; the other classes say nothing.
        let kind = |id: &str| {
            part.features
                .iter()
                .find(|f| f["properties"]["oid"] == id)
                .unwrap()["properties"]["bez"]
                .clone()
        };
        assert_eq!(kind("u-fels"), "Fels");
        assert_eq!(kind("u-fels-locker"), "Fels");
        assert_eq!(kind("u-schutt"), "Lockergestein");
        assert_eq!(kind("u-bloecke"), "Felsblöcke");
        assert!(kind("u-wald").is_null() && kind("u-sumpf").is_null());
        // The unknown class is named once; ice is left out without a word.
        assert_eq!(
            notes.iter().filter(|n| *n == "warning-error").count(),
            1,
            "{notes:?}"
        );
        // One half of the country was read, and told so.
        assert_eq!(
            notes.iter().filter(|n| *n == "progress-model-read").count(),
            1
        );
    }

    #[test]
    fn the_outlines_are_in_the_map_crs_where_the_other_data_are() {
        let scratch = tempfile::tempdir().unwrap();
        let (part, _) = land_use(&served(false), FetchMode::Online, scratch.path());
        let part = part.unwrap();
        let wald = part
            .features
            .iter()
            .find(|f| f["properties"]["oid"] == "u-wald")
            .unwrap();
        assert_eq!(wald["geometry"]["type"], "Polygon");
        let ring = wald["geometry"]["coordinates"][0].as_array().unwrap();
        assert_eq!(ring.len(), 5);
        // The first corner of the square at (2 599 980, 1 199 980) in LV95.
        let expected = Crs::Utm32.forward(
            Lv95 {
                easting: 2_599_980.0,
                northing: 1_199_980.0,
            }
            .inverse_accurate(),
        );
        let first = &ring[0];
        assert!((first[0].as_f64().unwrap() - expected.easting).abs() < 1e-6);
        assert!((first[1].as_f64().unwrap() - expected.northing).abs() < 1e-6);
        // It lies where the area is: the observatory of Bern is 5 m away from that corner.
        let bbox = area();
        assert!(expected.easting > bbox.min_e && expected.easting < bbox.max_e);
        assert!(expected.northing > bbox.min_n && expected.northing < bbox.max_n);
    }

    #[test]
    fn a_hole_stays_a_hole_and_two_outer_rings_are_a_multipolygon() {
        let scratch = tempfile::tempdir().unwrap();
        let (part, _) = land_use(&served(false), FetchMode::Online, scratch.path());
        let part = part.unwrap();
        let find = |id: &str| {
            part.features
                .iter()
                .find(|f| f["properties"]["oid"] == id)
                .unwrap()
                .clone()
        };
        let gehoelz = find("u-gehoelz");
        assert_eq!(gehoelz["geometry"]["type"], "Polygon");
        assert_eq!(
            gehoelz["geometry"]["coordinates"].as_array().unwrap().len(),
            2
        );
        let sumpf = find("u-sumpf");
        assert_eq!(sumpf["geometry"]["type"], "MultiPolygon");
        assert_eq!(
            sumpf["geometry"]["coordinates"].as_array().unwrap().len(),
            2
        );
    }

    #[test]
    fn only_the_half_the_area_touches_is_unpacked_into_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        land_use(&served(false), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let release = scratch.path().join("swisstopo/tlm3d/swisstlm3d_2022-03");
        assert!(release.join("bodenbedeckung_ost.shp").exists());
        assert!(release.join("bodenbedeckung_ost.dbf").exists());
        assert!(!release.join("bodenbedeckung_west.shp").exists());
    }

    #[test]
    fn two_halves_that_touch_the_area_are_read_and_a_record_in_both_is_kept_once() {
        let scratch = tempfile::tempdir().unwrap();
        let (part, notes) = land_use(&served(true), FetchMode::Online, scratch.path());
        let part = part.unwrap();
        assert_eq!(
            notes.iter().filter(|n| *n == "progress-model-read").count(),
            2
        );
        let walds: Vec<_> = nutzarten(&part)
            .into_iter()
            .filter(|(_, n)| n == "Wald")
            .collect();
        assert_eq!(walds, [pair("u-wald", "Wald")]);
        assert!(
            scratch
                .path()
                .join("swisstopo/tlm3d/swisstlm3d_2022-03/bodenbedeckung_west.shp")
                .exists()
        );
    }

    #[test]
    fn a_second_fetch_reads_the_cache_and_asks_the_archive_for_far_less() {
        let scratch = tempfile::tempdir().unwrap();
        let inner = served(false);
        let first = Counting {
            inner: &inner,
            ranges: Cell::new(0),
        };
        let a = land_use(&first, FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let second = Counting {
            inner: &inner,
            ranges: Cell::new(0),
        };
        let b = land_use(&second, FetchMode::Online, scratch.path())
            .0
            .unwrap();
        assert_eq!(nutzarten(&a), nutzarten(&b));
        // The header of the east half and its unpacking are not asked for again.
        assert!(
            second.ranges.get() + 2 <= first.ranges.get(),
            "{} against {}",
            second.ranges.get(),
            first.ranges.get()
        );
    }

    #[test]
    fn a_file_in_the_cache_of_another_size_is_unpacked_again() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served(false);
        let first = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let shp = scratch
            .path()
            .join("swisstopo/tlm3d/swisstlm3d_2022-03/bodenbedeckung_ost.shp");
        std::fs::write(&shp, b"cut").unwrap();
        let again = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap();
        assert_eq!(nutzarten(&first), nutzarten(&again));
        assert!(std::fs::metadata(&shp).unwrap().len() > 100);
    }

    #[test]
    fn a_table_in_the_cache_of_another_size_is_unpacked_again_and_read_from_the_file() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = served(false);
        let first = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let dbf = scratch
            .path()
            .join("swisstopo/tlm3d/swisstlm3d_2022-03/bodenbedeckung_ost.dbf");
        let size = std::fs::metadata(&dbf).unwrap().len();
        std::fs::write(&dbf, b"cut").unwrap();
        let again = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap();
        assert_eq!(nutzarten(&first), nutzarten(&again));
        assert_eq!(std::fs::metadata(&dbf).unwrap().len(), size);
    }

    /// A fetcher that has nothing: an offline run must not ask it.
    struct Nothing;

    impl Fetcher for Nothing {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            panic!("asked for {url}");
        }
    }

    #[test]
    fn offline_the_cache_is_read_without_a_request_and_without_it_the_run_is_refused() {
        let scratch = tempfile::tempdir().unwrap();
        let (refused, _) = land_use(&Nothing, FetchMode::Offline, scratch.path());
        let text = refused.unwrap_err().to_string();
        assert!(text.contains("swissTLM3D"), "{text}");
        let online = land_use(&served(false), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let (offline, notes) = land_use(&Nothing, FetchMode::Offline, scratch.path());
        assert_eq!(nutzarten(&offline.unwrap()), nutzarten(&online));
        assert_eq!(
            notes.iter().filter(|n| *n == "progress-model-read").count(),
            1
        );
    }

    #[test]
    fn offline_a_half_that_is_not_unpacked_is_skipped_when_the_area_misses_it_and_named_when_not() {
        let scratch = tempfile::tempdir().unwrap();
        let release = scratch.path().join("swisstopo/tlm3d/swisstlm3d_2022-03");
        // The area misses the west half: its header was kept, so offline it is skipped.
        land_use(&served(false), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        assert!(release.join("bodenbedeckung_west.head").exists());
        assert!(
            land_use(&Nothing, FetchMode::Offline, scratch.path())
                .0
                .is_ok()
        );
        // The area touches it, and its file is gone: the file is named.
        let other = tempfile::tempdir().unwrap();
        land_use(&served(true), FetchMode::Online, other.path())
            .0
            .unwrap();
        let west = other
            .path()
            .join("swisstopo/tlm3d/swisstlm3d_2022-03/bodenbedeckung_west.shp");
        std::fs::remove_file(&west).unwrap();
        let (result, _) = land_use(&Nothing, FetchMode::Offline, other.path());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("bodenbedeckung_west")
        );
        // Without the kept header of an unpacked half there is nothing to decide with.
        std::fs::remove_file(west.with_extension("head")).unwrap();
        let (result, _) = land_use(&Nothing, FetchMode::Offline, other.path());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("bodenbedeckung_west")
        );
    }

    #[test]
    fn offline_a_half_with_its_file_but_without_its_table_is_not_stored() {
        let scratch = tempfile::tempdir().unwrap();
        land_use(&served(false), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let dbf = scratch
            .path()
            .join("swisstopo/tlm3d/swisstlm3d_2022-03/bodenbedeckung_ost.dbf");
        std::fs::remove_file(&dbf).unwrap();
        let (result, _) = land_use(&Nothing, FetchMode::Offline, scratch.path());
        // The refusal of a run that has not got what it needs, not a failed read of a file.
        let text = result.unwrap_err().to_string();
        assert!(
            text.contains("swissTLM3D") && text.contains("bodenbedeckung_ost.shp"),
            "{text}"
        );
    }

    #[test]
    fn an_archive_without_the_layer_or_a_catalogue_without_an_archive_is_an_error() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={TLM_COLLECTION}"),
            catalogue(&[("swisstlm3d_2022-03", "2022-03-01T00:00:00Z", ZIP)]),
        );
        fetcher.insert(ZIP, archive(&[("TLM_BB/other.shp", vec![1; 400], true)]));
        let error = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("no file `swisstlm3d_tlm_bodenbedeckung_ost.shp`"),
            "{error}"
        );
        let none = MapFetcher::default();
        none.insert_prefix(
            &format!("{STAC_API}/search?collections={TLM_COLLECTION}"),
            br#"{"type":"FeatureCollection","features":[
                {"id":"swisstlm3d_2022-03","collection":"x","properties":{},"assets":{}}],"links":[]}"#
                .to_vec(),
        );
        let error = land_use(&none, FetchMode::Online, scratch.path())
            .0
            .unwrap_err()
            .to_string();
        assert!(error.contains("no Shapefile archive"), "{error}");
    }

    #[test]
    fn a_file_that_is_no_shapefile_is_an_error_that_names_it() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={TLM_COLLECTION}"),
            catalogue(&[("swisstlm3d_2022-03", "2022-03-01T00:00:00Z", ZIP)]),
        );
        let (_, dbf) = east();
        fetcher.insert(
            ZIP,
            archive(&[
                (
                    "TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_OST.shp",
                    b"<html>not a shapefile at all</html>".to_vec(),
                    true,
                ),
                (
                    "TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_OST.dbf",
                    dbf.clone(),
                    true,
                ),
                (
                    "TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_WEST.shp",
                    b"<html>not a shapefile at all</html>".to_vec(),
                    true,
                ),
                ("TLM_BB/swissTLM3D_TLM_BODENBEDECKUNG_WEST.dbf", dbf, true),
            ]),
        );
        let error = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap_err()
            .to_string();
        assert!(error.contains("header of the land cover file"), "{error}");
    }

    #[test]
    fn the_hosts_of_the_policy_are_all_the_fetch_may_ask() {
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={TLM_COLLECTION}"),
            catalogue(&[(
                "swisstlm3d_2022-03",
                "2022-03-01T00:00:00Z",
                "https://example.org/swisstlm3d.shp.zip",
            )]),
        );
        let error = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap_err()
            .to_string();
        assert!(error.contains("example.org"), "{error}");
    }

    fn properties_of<'a>(part: &'a AlkisPart, id: &str) -> &'a Value {
        &part
            .features
            .iter()
            .find(|f| f["properties"]["oid"] == id)
            .unwrap_or_else(|| panic!("no feature {id}"))["properties"]
    }

    #[test]
    fn the_buildings_are_buildings_and_canopies_in_the_schema_of_the_cadastre() {
        let scratch = tempfile::tempdir().unwrap();
        let (part, notes) = buildings(&served(false), FetchMode::Online, scratch.path());
        let part = part.unwrap();
        assert_eq!(part.crs, Crs::Utm32);
        let mut ids: Vec<&str> = part
            .features
            .iter()
            .map(|f| f["properties"]["oid"].as_str().unwrap())
            .collect();
        ids.sort_unstable();
        assert_eq!(ids, ["b-dach", "b-haus", "b-offen", "b-park"]);
        // A building says what it is for, where the table names a use; else its class.
        let house = properties_of(&part, "b-haus");
        assert_eq!(house["gebnutzbez"], "Gebäude");
        assert_eq!(house["funktion"], "Gebaeude");
        assert_eq!(house["aktualit"], "2025-10-17");
        assert_eq!(properties_of(&part, "b-park")["funktion"], "Parkhaus");
        assert_eq!(properties_of(&part, "b-park")["aktualit"], "2024-01-01");
        // Open buildings and roofs on posts are canopies, as the engine reads them.
        for id in ["b-offen", "b-dach"] {
            assert_eq!(
                properties_of(&part, id)["gebnutzbez"],
                "Sonstiges Bauwerk oder sonstige Einrichtung",
                "{id}"
            );
            assert_eq!(properties_of(&part, id)["funktion"], "Überdachung", "{id}");
        }
        // Without a day of change there is no `aktualit`.
        assert!(properties_of(&part, "b-offen").get("aktualit").is_none());
        // The class that is new is named once; tanks, walls and sites are left out in silence.
        assert_eq!(
            notes.iter().filter(|n| *n == "warning-error").count(),
            1,
            "{notes:?}"
        );
        assert_eq!(
            notes.iter().filter(|n| *n == "progress-model-read").count(),
            1
        );
    }

    #[test]
    fn the_buildings_of_two_halves_are_kept_once_and_cached_apart_from_the_land_cover() {
        let scratch = tempfile::tempdir().unwrap();
        let (part, notes) = buildings(&served(true), FetchMode::Online, scratch.path());
        let part = part.unwrap();
        assert_eq!(
            notes.iter().filter(|n| *n == "progress-model-read").count(),
            2
        );
        let houses = part
            .features
            .iter()
            .filter(|f| f["properties"]["oid"] == "b-haus")
            .count();
        assert_eq!(houses, 1);
        let release = scratch.path().join("swisstopo/tlm3d/swisstlm3d_2022-03");
        for half in ["ost", "west"] {
            for ext in ["shp", "dbf", "head"] {
                assert!(
                    release.join(format!("gebaeude_{half}.{ext}")).exists(),
                    "{half} {ext}"
                );
            }
        }
        // The land cover was not asked for, so none of its files is there.
        assert!(!release.join("bodenbedeckung_ost.shp").exists());
        // And the land cover is unpacked beside the buildings when it is asked for.
        land_use(&served(true), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        assert!(release.join("bodenbedeckung_ost.shp").exists());
        assert!(release.join("gebaeude_ost.shp").exists());
    }

    #[test]
    fn offline_the_buildings_come_from_the_cache_alone() {
        let scratch = tempfile::tempdir().unwrap();
        let online = buildings(&served(false), FetchMode::Online, scratch.path())
            .0
            .unwrap();
        let (offline, _) = buildings(&Nothing, FetchMode::Offline, scratch.path());
        assert_eq!(offline.unwrap().features.len(), online.features.len());
        // The land cover was never unpacked: offline it is refused, by its name.
        let (refused, _) = land_use(&Nothing, FetchMode::Offline, scratch.path());
        let text = refused.unwrap_err().to_string();
        assert!(
            text.contains("land cover") && text.contains("bodenbedeckung_ost.shp"),
            "{text}"
        );
    }

    #[test]
    fn every_class_of_a_building_is_a_building_a_canopy_or_left_out() {
        let record = |class: &str, use_: Option<&str>, id: Option<&str>, changed: Option<&str>| {
            let mut fields = BTreeMap::from([("OBJEKTART".to_string(), class.to_string())]);
            for (name, value) in [("NUTZUNG", use_), ("UUID", id), ("DATUM_AEND", changed)] {
                if let Some(value) = value {
                    fields.insert(name.to_string(), value.to_string());
                }
            }
            shapefile::ShapeRecord {
                fields,
                polygons: vec![vec![square(2_600_000.0, 1_200_000.0, 10.0)]],
            }
        };
        for (n, class) in BUILDING_CLASSES.iter().enumerate() {
            let id = format!("id-{n}");
            let (features, unknown) =
                building_features(&[record(class, None, Some(&id), None)], Crs::Utm32);
            assert!(unknown.is_empty(), "{class}");
            assert_eq!(
                features[0]["properties"]["gebnutzbez"], "Gebäude",
                "{class}"
            );
            assert_eq!(features[0]["properties"]["funktion"], *class, "{class}");
        }
        for class in CANOPY_CLASSES {
            let (features, _) =
                building_features(&[record(class, None, Some("c"), None)], Crs::Utm32);
            assert_eq!(
                features[0]["properties"]["funktion"], "Überdachung",
                "{class}"
            );
        }
        for class in STRUCTURES_LEFT_OUT {
            let (features, unknown) =
                building_features(&[record(class, None, Some("x"), None)], Crs::Utm32);
            assert!(features.is_empty() && unknown.is_empty(), "{class}");
        }
        // A new class is named once however often it comes; a record without an id is dropped,
        // one with the same id as another comes once; a day that is no day is left out.
        let (features, unknown) = building_features(
            &[
                record("Neu", None, Some("n1"), None),
                record("Neu", None, Some("n2"), None),
                record("Gebaeude", None, None, None),
                record("Gebaeude", None, Some(""), None),
                record("Gebaeude", None, Some("d"), Some("kaputt")),
                record("Gebaeude", None, Some("d"), Some("20250101")),
            ],
            Crs::Utm32,
        );
        assert_eq!(unknown, ["Neu"]);
        assert_eq!(features.len(), 1);
        assert!(features[0]["properties"].get("aktualit").is_none());
    }

    /// A building record: its class, id, use, day of the change and a square at (`x`, `y`) of
    /// `side` metres in LV95 near Bern.
    fn building(
        class: &str,
        id: &str,
        (use_, changed): (&str, &str),
        (x, y, side): (f64, f64, f64),
    ) -> shapefile::ShapeRecord {
        shapefile::ShapeRecord {
            fields: BTreeMap::from([
                ("OBJEKTART".to_string(), class.to_string()),
                ("UUID".to_string(), id.to_string()),
                ("NUTZUNG".to_string(), use_.to_string()),
                ("DATUM_AEND".to_string(), changed.to_string()),
            ]),
            polygons: vec![vec![square(2_600_000.0 + x, 1_200_000.0 + y, side)]],
        }
    }

    /// The area of the polygon a feature holds: its outer ring less its holes (shoelace).
    fn area_of(feature: &Value) -> f64 {
        let rings = feature["geometry"]["coordinates"].as_array().unwrap();
        rings
            .iter()
            .enumerate()
            .map(|(i, ring)| {
                let points: Vec<(f64, f64)> = ring
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap()))
                    .collect();
                let twice: f64 = points
                    .windows(2)
                    .map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1)
                    .sum();
                let area = twice.abs() / 2.0;
                if i == 0 { area } else { -area }
            })
            .sum()
    }

    fn features_of(records: &[shapefile::ShapeRecord]) -> Vec<Value> {
        building_features(records, Crs::Utm32).0
    }

    #[test]
    fn footprints_that_overlap_are_one_area_and_are_counted_once() {
        // Two squares of 10 m by 10 m that overlap by 5 m by 10 m: 150 m² together, not 200.
        let found = features_of(&[
            building("Gebaeude", "a", ("", ""), (0.0, 0.0, 10.0)),
            building("Gebaeude", "b", ("", ""), (5.0, 0.0, 10.0)),
        ]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["geometry"]["type"], "Polygon");
        assert!(
            (area_of(&found[0]) - 150.0).abs() < 1.5,
            "{}",
            area_of(&found[0])
        );
        // One footprint over another: the smaller one adds nothing.
        let nested = features_of(&[
            building("Gebaeude", "a", ("", ""), (0.0, 0.0, 20.0)),
            building("Gebaeude", "b", ("", ""), (5.0, 5.0, 5.0)),
        ]);
        assert_eq!(nested.len(), 1);
        assert!(
            (area_of(&nested[0]) - 400.0).abs() < 4.0,
            "{}",
            area_of(&nested[0])
        );
    }

    #[test]
    fn footprints_that_touch_are_one_area_and_those_apart_are_not() {
        let touching = features_of(&[
            building("Gebaeude", "a", ("", ""), (0.0, 0.0, 10.0)),
            building("Gebaeude", "b", ("", ""), (10.0, 0.0, 10.0)),
        ]);
        assert_eq!(touching.len(), 1);
        assert!((area_of(&touching[0]) - 200.0).abs() < 2.0);
        let apart = features_of(&[
            building("Gebaeude", "a", ("", ""), (0.0, 0.0, 10.0)),
            building("Gebaeude", "b", ("", ""), (12.0, 0.0, 10.0)),
        ]);
        assert_eq!(apart.len(), 2);
    }

    #[test]
    fn a_block_of_buildings_is_one_area_and_a_courtyard_is_its_hole() {
        // Nine squares in three rows of three.
        let found = features_of(&[
            building("Gebaeude", "south", ("", ""), (0.0, 0.0, 10.0)),
            building("Gebaeude", "east", ("", ""), (10.0, 0.0, 10.0)),
            building("Gebaeude", "north", ("", ""), (10.0, 10.0, 10.0)),
            building("Gebaeude", "north-west", ("", ""), (0.0, 20.0, 10.0)),
            building("Gebaeude", "north-mid", ("", ""), (10.0, 20.0, 10.0)),
            building("Gebaeude", "west-mid", ("", ""), (20.0, 20.0, 10.0)),
            building("Gebaeude", "e1", ("", ""), (20.0, 10.0, 10.0)),
            building("Gebaeude", "e2", ("", ""), (20.0, 0.0, 10.0)),
            building("Gebaeude", "w1", ("", ""), (0.0, 10.0, 10.0)),
        ]);
        // All nine touch their neighbours: one area, with no yard.
        assert_eq!(found.len(), 1);
        assert!((area_of(&found[0]) - 900.0).abs() < 9.0);
        // Without the square in the middle: eight squares around a yard.
        let yard = features_of(&[
            building("Gebaeude", "a", ("", ""), (0.0, 0.0, 10.0)),
            building("Gebaeude", "b", ("", ""), (10.0, 0.0, 10.0)),
            building("Gebaeude", "c", ("", ""), (20.0, 0.0, 10.0)),
            building("Gebaeude", "d", ("", ""), (0.0, 10.0, 10.0)),
            building("Gebaeude", "e", ("", ""), (20.0, 10.0, 10.0)),
            building("Gebaeude", "f", ("", ""), (0.0, 20.0, 10.0)),
            building("Gebaeude", "g", ("", ""), (10.0, 20.0, 10.0)),
            building("Gebaeude", "h", ("", ""), (20.0, 20.0, 10.0)),
        ]);
        assert_eq!(yard.len(), 1);
        assert_eq!(
            yard[0]["geometry"]["coordinates"].as_array().unwrap().len(),
            2
        );
        assert!(
            (area_of(&yard[0]) - 800.0).abs() < 8.0,
            "{}",
            area_of(&yard[0])
        );
    }

    #[test]
    fn a_canopy_over_a_building_stays_a_canopy_beside_it() {
        let found = features_of(&[
            building("Gebaeude", "house", ("", ""), (0.0, 0.0, 10.0)),
            building("Flugdach", "roof", ("", ""), (5.0, 0.0, 10.0)),
        ]);
        assert_eq!(found.len(), 2);
        let kinds: Vec<&str> = found
            .iter()
            .map(|f| f["properties"]["gebnutzbez"].as_str().unwrap())
            .collect();
        assert_eq!(
            kinds,
            ["Gebäude", "Sonstiges Bauwerk oder sonstige Einrichtung"]
        );
        // Each keeps its own area: the canopy is not cut by the building, the engine does that.
        assert!((area_of(&found[0]) - 100.0).abs() < 1.0);
        assert!((area_of(&found[1]) - 100.0).abs() < 1.0);
    }

    #[test]
    fn a_merged_area_is_named_by_its_largest_footprint_whatever_the_order_of_the_file() {
        let records = [
            building("Gebaeude", "a-small", ("", "20200101"), (0.0, 0.0, 6.0)),
            building(
                "Hochhaus",
                "z-large",
                ("Parkhaus", "20250101"),
                (4.0, 0.0, 20.0),
            ),
            building("Gebaeude", "m-middle", ("", "20230101"), (20.0, 0.0, 8.0)),
        ];
        let found = features_of(&records);
        assert_eq!(found.len(), 1);
        let properties = &found[0]["properties"];
        assert_eq!(properties["oid"], "z-large");
        assert_eq!(properties["funktion"], "Parkhaus");
        assert_eq!(properties["aktualit"], "2025-01-01");
        assert_eq!(found[0]["id"], "z-large");
        // The same in the other direction: nothing depends on the order of the records.
        let mut reversed = records.to_vec();
        reversed.reverse();
        assert_eq!(features_of(&reversed), found);
        // Two footprints of exactly the same area (the same outline twice): the first oid names it.
        let tie = features_of(&[
            building("Gebaeude", "b", ("", ""), (0.0, 0.0, 10.0)),
            building("Gebaeude", "a", ("", ""), (0.0, 0.0, 10.0)),
        ]);
        assert_eq!(tie.len(), 1);
        assert_eq!(tie[0]["properties"]["oid"], "a");
    }

    #[test]
    fn the_day_of_a_table_is_written_as_an_iso_date_or_not_at_all() {
        assert_eq!(day("20251017").as_deref(), Some("2025-10-17"));
        assert_eq!(day("2025101"), None);
        assert_eq!(day("202510170"), None);
        assert_eq!(day("2025-10-"), None);
        assert_eq!(day(""), None);
    }

    #[test]
    fn the_estimate_is_the_larger_half_until_a_release_is_in_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let items = estimate_items(&cache);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].megabytes, 600.0);
        assert_eq!(items[1].megabytes, 490.0);
        assert!(items[0].what.contains("land cover") && items[1].what.contains("buildings"));
        for item in &items {
            assert!(!item.cached);
            assert_eq!(item.part, Part::MapData);
            assert_eq!(item.store, Store::Cache);
            assert!(item.what.contains("swissTLM3D"));
        }
        // A release folder without a file does not count; a file of one layer counts for it only.
        let release = scratch.path().join("swisstopo/tlm3d/swisstlm3d_2022-03");
        std::fs::create_dir_all(&release).unwrap();
        assert!(estimate_items(&cache).iter().all(|i| !i.cached));
        std::fs::write(release.join("bodenbedeckung_west.shp"), b"x").unwrap();
        let cached: Vec<bool> = estimate_items(&cache).iter().map(|i| i.cached).collect();
        assert_eq!(cached, [true, false]);
        std::fs::write(release.join("gebaeude_ost.shp"), b"x").unwrap();
        let cached: Vec<bool> = estimate_items(&cache).iter().map(|i| i.cached).collect();
        assert_eq!(cached, [true, true]);
    }

    #[test]
    fn the_newest_release_folder_of_the_cache_is_the_one_read_offline() {
        let scratch = tempfile::tempdir().unwrap();
        for release in [
            "swisstlm3d_2021-04",
            "swisstlm3d_2022-03",
            "swisstlm3d_2020-03",
        ] {
            std::fs::create_dir_all(scratch.path().join(release)).unwrap();
        }
        std::fs::write(scratch.path().join("zz-a-file"), b"x").unwrap();
        assert_eq!(
            newest_cached(scratch.path()).unwrap(),
            scratch.path().join("swisstlm3d_2022-03")
        );
        assert!(newest_cached(&scratch.path().join("none")).is_none());
    }

    #[test]
    fn a_release_id_that_is_no_folder_name_is_refused_before_it_is_joined_to_a_path() {
        for good in ["swisstlm3d_2026-02", "a", "v1.2_x-3"] {
            assert_eq!(folder_of(good).unwrap(), good);
        }
        for bad in [
            "",
            ".",
            "..",
            "../x",
            "a/b",
            "a\\b",
            "x y",
            "é",
            "/abs",
            "..\\..\\x",
        ] {
            let error = folder_of(bad).unwrap_err().to_string();
            assert!(
                error.contains("not the name of a release"),
                "{bad}: {error}"
            );
        }
        // The same through a catalogue that names one.
        let scratch = tempfile::tempdir().unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC_API}/search?collections={TLM_COLLECTION}"),
            catalogue(&[("../../escape", "2022-03-01T00:00:00Z", ZIP)]),
        );
        fetcher.insert(ZIP, zip_of(false));
        let error = land_use(&fetcher, FetchMode::Online, scratch.path())
            .0
            .unwrap_err()
            .to_string();
        assert!(error.contains("not the name of a release"), "{error}");
        assert!(!scratch.path().join("escape").exists());
    }

    #[test]
    fn a_class_that_is_new_is_named_and_one_that_is_left_out_on_purpose_is_not() {
        let record = |class: &str, id: &str| shapefile::ShapeRecord {
            fields: BTreeMap::from([
                ("OBJEKTART".to_string(), class.to_string()),
                ("UUID".to_string(), id.to_string()),
            ]),
            polygons: vec![vec![square(2_600_000.0, 1_200_000.0, 10.0)]],
        };
        let (features, unknown) = features(
            &[
                record("Seltsam", "a"),
                record("Gletscher", "b"),
                record("Schneefeld Toteis", "c"),
                record("Anders", "d"),
                record("Seltsam", "e"),
                record("Wald", "f"),
            ],
            Crs::Utm32,
        );
        assert_eq!(unknown, ["Anders", "Seltsam"]);
        assert_eq!(features.len(), 1);
    }

    #[test]
    fn records_without_an_id_are_kept_and_records_with_the_same_id_once() {
        let record = |id: &str| shapefile::ShapeRecord {
            fields: BTreeMap::from([
                ("OBJEKTART".to_string(), "Wald".to_string()),
                ("UUID".to_string(), id.to_string()),
            ]),
            polygons: vec![vec![square(2_600_000.0, 1_200_000.0, 10.0)]],
        };
        let (kept, _) = features(
            &[
                record(""),
                record(""),
                record("x"),
                record("x"),
                record("y"),
            ],
            Crs::Utm32,
        );
        assert_eq!(kept.len(), 4);
    }

    #[test]
    fn the_land_use_names_are_those_of_the_classes_the_engine_draws() {
        let plain = |nutzart| Some((nutzart, None));
        assert_eq!(nutzart("Wald"), plain("Wald"));
        assert_eq!(nutzart("Gebueschwald"), plain("Wald"));
        assert_eq!(nutzart("Wald offen"), plain("Wald"));
        assert_eq!(nutzart("Gehoelzflaeche"), plain("Gehölz"));
        assert_eq!(nutzart("Stehende Gewaesser"), plain("Stehendes Gewässer"));
        assert_eq!(nutzart("Fliessgewaesser"), plain("Fließgewässer"));
        assert_eq!(nutzart("Feuchtgebiet"), plain("Sumpf"));
        let bare = |kind| Some((BARE_GROUND, Some(kind)));
        assert_eq!(nutzart("Fels"), bare("Fels"));
        assert_eq!(nutzart("Fels locker"), bare("Fels"));
        assert_eq!(nutzart("Lockergestein"), bare("Lockergestein"));
        assert_eq!(nutzart("Lockergestein locker"), bare("Lockergestein"));
        assert_eq!(nutzart("Felsbloecke"), bare("Felsblöcke"));
        assert_eq!(nutzart("Felsbloecke locker"), bare("Felsblöcke"));
        for left_out in LEFT_OUT {
            assert_eq!(nutzart(left_out), None, "{left_out}");
        }
        assert_eq!(LEFT_OUT, ["Gletscher", "Schneefeld Toteis"]);
        assert_eq!(nutzart(""), None);
    }
}
