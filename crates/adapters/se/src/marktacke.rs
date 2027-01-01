// SPDX-License-Identifier: AGPL-3.0-or-later

//! The land cover of Lantmäteriet (Marktäcke): one GeoPackage per municipality in a zip file,
//! found through the STAC API of the vector products. The classes of the table `mark` become the
//! land use classes (`nutzart`) the map already draws. The buildings come the same way from the
//! product Byggnad, one GeoPackage per municipality with the table `byggnad` (ADR 0254).

use std::collections::{BTreeMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::account;
use chrono::NaiveDate;
use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::FetchMode;
use freemapper_adapter_api::note::{Arg, Note};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::cache_tiles;
use freemapper_sources::gpkg::{GeoPackage, Shape, Value, geometry};
use freemapper_sources::stac;
use serde_json::{Value as Json, json};

use crate::stac_terrain::{PROVIDER, degrees};

/// The table of the land cover and the columns the source reads.
const TABLE: &str = "mark";

/// The tables with areas: the land cover, and the wetland that lies on top of it. A file without
/// the second one is read all the same.
const TABLES: [&str; 2] = [TABLE, "sankmark"];

/// The EPSG code the GeoPackage states for its geometries.
const SRS: i32 = 3006;

/// The product a person orders for the download, named when the server refuses it.
const ORDER: &str = "Marktäcke";

/// The product of the buildings, named when the server refuses it.
const BUILDINGS_ORDER: &str = "Byggnad";

/// The collection of the buildings in the vector catalogue, the folder of its cache and the table
/// of the GeoPackage.
const BUILDINGS: &str = "byggnader";
const BUILDINGS_CACHE: &str = "byggnad";
const BUILDINGS_TABLE: &str = "byggnad";

/// The largest zip file taken, and the largest GeoPackage read out of it, in bytes: a big
/// municipality is a few hundred MB, and the file is read whole.
const MAX_ZIP_BYTES: u64 = 600 << 20;
const MAX_GPKG_BYTES: u64 = 1 << 30;

/// The classes of the land cover and the land use class each stands for.
const RULES: &str = include_str!("../rules/marktacke.toml");

/// The classes that are left out on purpose and not named: they say nothing a land use class can.
fn ignored() -> HashSet<String> {
    let table: toml::Table = RULES.parse().expect("the rules are TOML");
    table["ignored"]
        .as_array()
        .expect("the rules have a list `ignored`")
        .iter()
        .map(|name| name.as_str().expect("a class is text").to_string())
        .collect()
}

/// `objekttyp` to `nutzart`, from [`RULES`].
fn classes() -> BTreeMap<String, String> {
    let table: toml::Table = RULES.parse().expect("the rules are TOML");
    table["classes"]
        .as_table()
        .expect("the rules have a table `classes`")
        .iter()
        .map(|(name, nutzart)| {
            (
                name.clone(),
                nutzart.as_str().expect("a class is text").to_string(),
            )
        })
        .collect()
}

/// The land cover of Lantmäteriet as the land use of a map.
pub struct MarktackeSource {
    /// The STAC API of the vector products, from the manifest (`[alkis] stac`).
    stac_vektor: String,
    /// The collection of the land cover (`[alkis] collection`).
    collection: String,
}

impl MarktackeSource {
    pub fn new(stac_vektor: &str, collection: &str) -> Self {
        Self {
            stac_vektor: stac_vektor.to_string(),
            collection: collection.to_string(),
        }
    }
}

/// Whether `id` is fit to be a file name: the catalogue is not trusted with a path.
pub(crate) fn is_name(id: &str) -> bool {
    (1..=80).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

/// The zip files to read: those of the municipalities the catalogue lists under the area, downloaded
/// when they are not cached; offline, every zip file the cache holds.
fn zips(
    env: &mut AdapterEnv<'_>,
    source: &MarktackeSource,
    (collection, order): (&str, &str),
    area: &FetchArea,
    dir: &Path,
) -> Result<Vec<PathBuf>, AdapterError> {
    if env.mode == FetchMode::Offline {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.extension().is_some_and(|e| e == "zip"))
                    .collect()
            })
            .unwrap_or_default();
        found.sort();
        return Ok(found);
    }
    let wgs84 = degrees(&area.region_bbox.get()).ok_or_else(|| FetchError::Http {
        url: source.stac_vektor.clone(),
        message: "the map area lies outside the coordinate system of Sweden".to_string(),
    })?;
    let items = stac::search(env.fetcher, &source.stac_vektor, collection, wgs84, 100)?;
    let mut found = Vec::new();
    for item in items {
        let Some(asset) = item.assets.values().find(|a| a.href.ends_with(".zip")) else {
            continue;
        };
        if !is_name(&item.id) {
            continue;
        }
        // The file keeps the name the catalogue gives it (`marktacke_kn0183.zip`) when that is a
        // plain name, so a message about it means something to a person.
        let given = asset.href.rsplit('/').next().unwrap_or_default();
        let plain = given.strip_suffix(".zip").is_some_and(is_name);
        let stem = match given.strip_suffix(".zip") {
            Some(stem) if plain => stem,
            _ => &item.id,
        };
        // The day of the catalogue entry is part of the name, so a file published again is
        // downloaded again.
        let day = published(&item);
        let path = dir.join(match day {
            Some(day) => format!("{stem}_{}.zip", day.format("%Y%m%d")),
            None => format!("{stem}.zip"),
        });
        if !path.exists() {
            (env.progress)(freemapper_adapter_api::note!(
                "progress-downloading",
                url = &asset.href
            ));
            let older = older_copies(dir, stem, &path);
            match download(env, &asset.href, &path) {
                Ok(()) => {
                    for copy in older {
                        let _ = std::fs::remove_file(copy);
                    }
                }
                Err(FetchError::Cancelled) => return Err(FetchError::Cancelled.into()),
                Err(error) => match older.into_iter().next_back() {
                    Some(copy) => {
                        let of = copy
                            .file_stem()
                            .and_then(|name| day_in(name.to_str()?, stem));
                        (env.progress)(freemapper_adapter_api::note!(
                            "warning-tile-cached-older",
                            product = order,
                            tile = stem,
                            published = of.map_or("?".to_string(), |day| day.to_string()),
                            newer = day.map_or("?".to_string(), |day| day.to_string())
                        ));
                        found.push(copy);
                        continue;
                    }
                    None => return Err(account::refusal(&asset.href, order, error).into()),
                },
            }
        }
        found.push(path);
    }
    Ok(found)
}

/// The day the catalogue entry was last changed.
fn published(item: &stac::StacItem) -> Option<NaiveDate> {
    let updated = item.properties.get("updated").and_then(Json::as_str);
    let day = updated.or(item.datetime.as_deref())?.get(..10)?;
    NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()
}

/// The day in the file name `name` (without its extension) of the municipality `stem`.
fn day_in(name: &str, stem: &str) -> Option<NaiveDate> {
    let day = name.strip_prefix(stem)?.strip_prefix('_')?;
    NaiveDate::parse_from_str(day, "%Y%m%d").ok()
}

/// The other files of the municipality `stem` in `dir`, the oldest first: those of another day,
/// and the one without a day that freemapper wrote up to version 0.35.
fn older_copies(dir: &Path, stem: &str, path: &Path) -> Vec<PathBuf> {
    let mut copies: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|copy| {
            let name = copy.file_stem().and_then(|name| name.to_str());
            copy != path
                && copy.extension().is_some_and(|e| e == "zip")
                && name.is_some_and(|name| name == stem || day_in(name, stem).is_some())
        })
        .collect();
    copies.sort_by_key(|copy| copy.file_stem().map(|name| name.to_os_string()));
    copies
}

/// Downloads the zip file at `url` to `path`, through a part file. An answer that is no zip file,
/// a maintenance page for example, is an error and leaves nothing behind.
fn download(env: &mut AdapterEnv<'_>, url: &str, path: &Path) -> Result<(), FetchError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| FetchError::Io(dir.to_path_buf(), e))?;
    }
    let part = cache_tiles::part_name(path);
    let result = env
        .fetcher
        .download_to(url, &part, MAX_ZIP_BYTES, env.progress)
        .and_then(|()| {
            let file = std::fs::File::open(&part).map_err(|e| FetchError::Io(part.clone(), e))?;
            zip::ZipArchive::new(file).map_err(|e| FetchError::CorruptArchive {
                url: url.to_string(),
                message: e.to_string(),
            })?;
            std::fs::rename(&part, path).map_err(|e| FetchError::Io(path.to_path_buf(), e))
        });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Hands the GeoPackage in the zip file at `zip` and the name of the file to `read`. A file whose
/// content cannot be read is removed, so that the next run downloads it again.
fn read_zip(
    zip: &Path,
    read: impl FnOnce(&[u8], &str) -> Result<(), FetchError>,
) -> Result<(), FetchError> {
    let name = zip
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    geopackage_of(zip)
        .and_then(|bytes| read(&bytes, &name))
        .inspect_err(|error| {
            if matches!(error, FetchError::CorruptArchive { .. }) {
                let _ = std::fs::remove_file(zip);
            }
        })
}

/// The GeoPackage inside the zip file at `zip`.
fn geopackage_of(zip: &Path) -> Result<Vec<u8>, FetchError> {
    geopackage_within(zip, MAX_GPKG_BYTES)
}

/// The GeoPackage inside the zip file at `zip`, refused when it holds more than `limit` bytes
/// (a cut file would fail later with a message that does not name the cause).
fn geopackage_within(zip: &Path, limit: u64) -> Result<Vec<u8>, FetchError> {
    let name = zip
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let corrupt = |message: String| FetchError::CorruptArchive {
        url: name.clone(),
        message,
    };
    let file = std::fs::File::open(zip).map_err(|e| FetchError::Io(zip.to_path_buf(), e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| corrupt(e.to_string()))?;
    for i in 0..archive.len() {
        let member = archive.by_index(i).map_err(|e| corrupt(e.to_string()))?;
        if member
            .name()
            .is_ok_and(|name| name.to_ascii_lowercase().ends_with(".gpkg"))
        {
            if member.size() > limit {
                return Err(corrupt(format!(
                    "the GeoPackage holds {} bytes, more than the {limit} bytes freemapper reads",
                    member.size()
                )));
            }
            let mut bytes = Vec::new();
            member
                .take(limit)
                .read_to_end(&mut bytes)
                .map_err(|e| corrupt(e.to_string()))?;
            return Ok(bytes);
        }
    }
    Err(corrupt("the zip file holds no GeoPackage".to_string()))
}

/// The buildings of the GeoPackage `bytes` that touch `clip`, as the build reads buildings of a
/// cadastre: what stands there is not told apart, so every one is a building of unknown use.
fn read_buildings(
    bytes: &[u8],
    zip_name: &str,
    clip: &BoundingBox,
    taken: &mut Taken,
    out: &mut Vec<Json>,
) -> Result<(), FetchError> {
    let corrupt = |message: String| FetchError::CorruptArchive {
        url: zip_name.to_string(),
        message,
    };
    let package = GeoPackage::open(bytes).map_err(corrupt)?;
    let columns = package.columns(BUILDINGS_TABLE).map_err(corrupt)?;
    let at = |name: &str| columns.iter().position(|c| c == name);
    let (Some(id), Some(geom)) = (at("objektidentitet"), at("geometri")) else {
        return Err(corrupt(format!(
            "the table `{BUILDINGS_TABLE}` lacks a column it needs"
        )));
    };
    package
        .rows(BUILDINGS_TABLE, &mut |_, row| {
            let (Value::Text(oid), Value::Blob(blob)) = (&row[id], &row[geom]) else {
                return Ok(());
            };
            if let Some(geometry) = area_of(blob, oid, clip, taken)? {
                out.push(json!({
                    "type": "Feature",
                    "id": oid,
                    "geometry": geometry,
                    "properties": { "oid": oid, "gebnutzbez": "Gebäude", "funktion": "yes" },
                }));
            }
            Ok(())
        })
        .map_err(corrupt)
}

/// The areas left out because their geometry names another reference system than [`SRS`], by
/// the id of that system.
type Foreign = BTreeMap<i32, usize>;

/// What the files of one fetch share while they are read.
#[derive(Default)]
struct Taken {
    /// The objects taken already: one on the border of two municipalities is in both files.
    seen: HashSet<String>,
    /// The areas left out for their reference system.
    foreign: Foreign,
}

/// Tells for each reference system of `foreign` how many `what` (`buildings`, `areas of the land
/// cover`) the map lacks because of it.
fn warn_foreign(progress: &mut dyn FnMut(Note), what: &str, foreign: &Foreign) {
    for (srs, count) in foreign {
        progress(freemapper_adapter_api::note!(
            "warning-error",
            error = Arg::error(std::io::Error::other(format!(
                "{count} {what} are in the reference system {srs}, not {SRS} (SWEREF 99 TM), and \
                 are left out of the map"
            )))
        ));
    }
}

/// The GeoJSON geometry of the object `oid` with the GeoPackage geometry `blob`, when it is an
/// area in the CRS of the product that touches `clip` and was not taken before.
fn area_of(
    blob: &[u8],
    oid: &str,
    clip: &BoundingBox,
    taken: &mut Taken,
) -> Result<Option<Json>, String> {
    let Some(found) = geometry(blob)? else {
        return Ok(None);
    };
    let Shape::Polygons(polygons) = found.shape else {
        return Ok(None);
    };
    if found.srs_id != SRS {
        // Its coordinates mean something else: it cannot be placed, and it is counted.
        *taken.foreign.entry(found.srs_id).or_default() += 1;
        return Ok(None);
    }
    if taken.seen.contains(oid) {
        return Ok(None);
    }
    let touches = extent(&polygons).is_some_and(|b| {
        b.min_e <= clip.max_e
            && b.max_e >= clip.min_e
            && b.min_n <= clip.max_n
            && b.max_n >= clip.min_n
    });
    if !touches {
        return Ok(None);
    }
    taken.seen.insert(oid.to_string());
    Ok(Some(match polygons.as_slice() {
        [one] => json!({ "type": "Polygon", "coordinates": one }),
        many => json!({ "type": "MultiPolygon", "coordinates": many }),
    }))
}

/// The box around the rings of a polygon list.
fn extent(polygons: &[Vec<Vec<[f64; 2]>>]) -> Option<BoundingBox> {
    let mut points = polygons.iter().flatten().flatten();
    let first = points.next()?;
    let mut b = BoundingBox {
        min_e: first[0],
        min_n: first[1],
        max_e: first[0],
        max_n: first[1],
    };
    for [x, y] in points {
        b.min_e = b.min_e.min(*x);
        b.min_n = b.min_n.min(*y);
        b.max_e = b.max_e.max(*x);
        b.max_n = b.max_n.max(*y);
    }
    Some(b)
}

/// The land use features of the GeoPackage `bytes` that touch `clip`.
fn read(
    bytes: &[u8],
    zip_name: &str,
    clip: &BoundingBox,
    classes: &BTreeMap<String, String>,
    taken: &mut Taken,
    unknown: &mut HashSet<String>,
    out: &mut Vec<Json>,
) -> Result<(), FetchError> {
    let corrupt = |message: String| FetchError::CorruptArchive {
        url: zip_name.to_string(),
        message,
    };
    let package = GeoPackage::open(bytes).map_err(corrupt)?;
    let tables = package.table_names().map_err(corrupt)?;
    for table in TABLES {
        // The wetland table may be missing; the land cover table may not.
        if table != TABLE && !tables.iter().any(|t| t == table) {
            continue;
        }
        read_table(&package, table, clip, classes, taken, unknown, out).map_err(corrupt)?;
    }
    Ok(())
}

/// The areas of the table `table` of `package` that touch `clip` and have a land use class.
fn read_table(
    package: &GeoPackage<'_>,
    table: &str,
    clip: &BoundingBox,
    classes: &BTreeMap<String, String>,
    taken: &mut Taken,
    unknown: &mut HashSet<String>,
    out: &mut Vec<Json>,
) -> Result<(), String> {
    let ignored = ignored();
    let columns = package.columns(table)?;
    let at = |name: &str| columns.iter().position(|c| c == name);
    let (Some(id), Some(class), Some(geom)) = (at("objektidentitet"), at("objekttyp"), at("geom"))
    else {
        return Err(format!("the table `{table}` lacks a column it needs"));
    };
    package.rows(table, &mut |_, row| {
        let (Value::Text(oid), Value::Text(class), Value::Blob(blob)) =
            (&row[id], &row[class], &row[geom])
        else {
            return Ok(());
        };
        let Some(nutzart) = classes.get(class) else {
            if !ignored.contains(class) {
                unknown.insert(class.clone());
            }
            return Ok(());
        };
        let Some(geometry) = area_of(blob, oid, clip, taken)? else {
            return Ok(());
        };
        out.push(json!({
            "type": "Feature",
            "id": oid,
            "geometry": geometry,
            "properties": { "oid": oid, "nutzart": nutzart },
        }));
        Ok(())
    })
}

impl AlkisSource for MarktackeSource {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let dir = env.cache.provider_dir(PROVIDER).join(BUILDINGS_CACHE);
        let clip = area.bbox_for(Crs::Utm33);
        let (mut taken, mut features) = (Taken::default(), Vec::new());
        for zip in zips(env, self, (BUILDINGS, BUILDINGS_ORDER), area, &dir)? {
            read_zip(&zip, |bytes, name| {
                read_buildings(bytes, name, &clip, &mut taken, &mut features)
            })?;
        }
        warn_foreign(env.progress, "buildings", &taken.foreign);
        Ok(AlkisPart {
            features,
            crs: Crs::Utm33,
        })
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let dir = env.cache.provider_dir(PROVIDER).join("marktacke");
        let classes = classes();
        let clip = area.bbox_for(Crs::Utm33);
        let (mut taken, mut unknown, mut features) = (Taken::default(), HashSet::new(), Vec::new());
        for zip in zips(env, self, (&self.collection, ORDER), area, &dir)? {
            read_zip(&zip, |bytes, name| {
                read(
                    bytes,
                    name,
                    &clip,
                    &classes,
                    &mut taken,
                    &mut unknown,
                    &mut features,
                )
            })?;
        }
        warn_foreign(env.progress, "areas of the land cover", &taken.foreign);
        let mut unknown: Vec<String> = unknown.into_iter().collect();
        unknown.sort();
        for class in unknown {
            (env.progress)(freemapper_adapter_api::note!(
                "warning-error",
                error = Arg::error(std::io::Error::other(format!(
                    "the land cover class `{class}` has no land use class and is left out of the map"
                )))
            ));
        }
        Ok(AlkisPart {
            features,
            crs: Crs::Utm33,
        })
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::geometry::RegionBox;
    use std::io::Write as _;

    use freemapper_adapter_api::alkis::{AlkisSource, FetchArea};
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::env::AdapterEnv;
    use freemapper_adapter_api::error::AdapterError;
    use freemapper_adapter_api::error::FetchError;
    use freemapper_adapter_api::fetch::{ByteRange, FetchMode, Fetcher};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_georef::crs::{BoundingBox, Crs};
    use freemapper_sources::alkis_source::LAND_USE_CLASSES;

    use super::*;

    const STAC: &str = "https://stac.example.org/stac-vektor/v1";
    const ZIP_0183: &str = "https://dl.example.org/mark/marktacke/marktacke_kn0183.zip";
    const ZIP_0184: &str = "https://dl.example.org/mark/marktacke/marktacke_kn0184.zip";

    fn gpkg() -> Vec<u8> {
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/marktacke.gpkg"
        ))
        .unwrap()
    }

    fn zipped(name: &str, bytes: &[u8]) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut out);
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
        zip.finish().unwrap();
        out.into_inner()
    }

    fn answer(items: &[(&str, &str)]) -> Vec<u8> {
        let features: Vec<String> = items
            .iter()
            .map(|(id, href)| {
                format!(
                    r#"{{"id":"{id}","collection":"marktacke","properties":{{}},
                    "assets":{{"data":{{"href":"{href}"}}}}}}"#
                )
            })
            .collect();
        format!(
            r#"{{"type":"FeatureCollection","features":[{}],"links":[]}}"#,
            features.join(",")
        )
        .into_bytes()
    }

    fn served(items: &[(&str, &str)]) -> MapFetcher {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC}/search?collections=marktacke"),
            answer(items),
        );
        fetcher.insert(ZIP_0183, zipped("marktacke_kn0183.gpkg", &gpkg()));
        fetcher.insert(ZIP_0184, zipped("marktacke_kn0184.gpkg", &gpkg()));
        fetcher
    }

    /// The area 385 000 to 385 200 by 6 177 500 to 6 177 700.
    fn area() -> FetchArea {
        FetchArea::new(
            RegionBox::in_region_crs(BoundingBox {
                min_e: 385_000.0,
                min_n: 6_177_500.0,
                max_e: 385_200.0,
                max_n: 6_177_700.0,
            }),
            Crs::Utm33,
        )
    }

    fn source() -> MarktackeSource {
        MarktackeSource::new(STAC, "marktacke")
    }

    fn land_use(
        fetcher: &dyn Fetcher,
        cache: &CacheDir,
        mode: FetchMode,
    ) -> (
        Result<freemapper_adapter_api::alkis::AlkisPart, AdapterError>,
        Vec<String>,
    ) {
        let regions = Registry::new();
        let mut lines = Vec::new();
        let result = {
            let mut progress = |note: freemapper_adapter_api::note::Note| {
                lines.push(note.id().to_string());
                for class in ["Okänd typ", "Öppen mark"] {
                    if note.contains(class) {
                        lines.push(format!("names {class}"));
                    }
                }
            };
            let mut env = AdapterEnv {
                fetcher,
                regions: &regions,
                cache,
                mode,
                today: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            source().land_use(&mut env, &area())
        };
        (result, lines)
    }

    fn by_oid<'a>(
        part: &'a freemapper_adapter_api::alkis::AlkisPart,
        oid: &str,
    ) -> Option<&'a serde_json::Value> {
        part.features
            .iter()
            .find(|feature| feature["properties"]["oid"] == oid)
    }

    #[test]
    fn every_class_of_the_rules_is_a_land_use_class_of_the_map() {
        let classes = classes();
        assert!(classes.len() >= 7);
        for (name, nutzart) in &classes {
            assert!(
                LAND_USE_CLASSES.contains(&nutzart.as_str()),
                "{name}: {nutzart}"
            );
        }
    }

    #[test]
    fn the_known_classes_become_land_use_features_in_the_lgb_schema() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let (result, _) = land_use(&fetcher, &cache, FetchMode::Online);
        let part = result.unwrap();
        assert_eq!(part.crs, Crs::Utm33);
        let forest = by_oid(&part, "id-forest").expect("the forest");
        assert_eq!(forest["properties"]["nutzart"], "Wald");
        assert_eq!(forest["geometry"]["type"], "Polygon");
        assert_eq!(
            forest["geometry"]["coordinates"][0][0],
            serde_json::json!([385_050.0, 6_177_550.0])
        );
        assert_eq!(
            by_oid(&part, "id-low-built").unwrap()["properties"]["nutzart"],
            "Wohnbaufläche"
        );
        assert_eq!(
            by_oid(&part, "id-square-across").unwrap()["properties"]["nutzart"],
            "Platz"
        );
    }

    #[test]
    fn a_polygon_far_from_the_area_is_dropped_and_one_across_its_edge_is_kept_whole() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let part = land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        assert!(by_oid(&part, "id-lake-far").is_none());
        let square = by_oid(&part, "id-square-across").unwrap();
        assert_eq!(
            square["geometry"]["coordinates"][0][2],
            serde_json::json!([385_300.0, 6_177_750.0])
        );
    }

    /// The ids of the features of the fixture whose polygon touches `clip`.
    fn ids_touching(clip: BoundingBox) -> Vec<String> {
        let mut out = Vec::new();
        read(
            &gpkg(),
            "x.zip",
            &clip,
            &classes(),
            &mut Taken::default(),
            &mut HashSet::new(),
            &mut out,
        )
        .unwrap();
        out.iter()
            .map(|f| f["id"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_polygon_is_kept_when_the_clip_touches_it_in_both_directions() {
        // The forest polygon lies at 385 050 to 385 100 by 6 177 550 to 6 177 600.
        let at = |min_e: f64, max_e: f64, min_n: f64, max_n: f64| {
            ids_touching(BoundingBox {
                min_e,
                min_n,
                max_e,
                max_n,
            })
            .contains(&"id-forest".to_string())
        };
        assert!(at(385_000.0, 385_200.0, 6_177_500.0, 6_177_700.0));
        // Beyond one side, with the other direction overlapping: no.
        assert!(!at(385_000.0, 385_040.0, 6_177_500.0, 6_177_700.0), "west");
        assert!(!at(385_110.0, 385_200.0, 6_177_500.0, 6_177_700.0), "east");
        assert!(!at(385_000.0, 385_200.0, 6_177_500.0, 6_177_540.0), "south");
        assert!(!at(385_000.0, 385_200.0, 6_177_610.0, 6_177_700.0), "north");
        // Touching along an edge counts.
        assert!(at(385_100.0, 385_200.0, 6_177_500.0, 6_177_700.0));
        assert!(at(385_000.0, 385_050.0, 6_177_500.0, 6_177_700.0));
        assert!(at(385_000.0, 385_200.0, 6_177_600.0, 6_177_700.0));
        assert!(at(385_000.0, 385_200.0, 6_177_500.0, 6_177_550.0));
    }

    #[test]
    fn every_class_of_the_real_files_is_mapped_or_left_out_on_purpose() {
        // The `objekttyp` values of `mark` and `sankmark` in the files of three municipalities.
        let seen = [
            "Öppen mark",
            "Barr- och blandskog",
            "Åker",
            "Sjö",
            "Lövskog",
            "Låg bebyggelse",
            "Hög bebyggelse",
            "Industri- och handelsbebyggelse",
            "Hav",
            "Vattendragsyta",
            "Torg",
            "Sluten bebyggelse",
            "Anlagt vatten",
            "Ej karterat område",
            "Fruktodling",
            "Sankmark, fast",
            "Sankmark, våt",
        ];
        let (classes, ignored) = (classes(), ignored());
        for class in seen {
            assert!(
                classes.contains_key(class) || ignored.contains(class),
                "{class} is neither mapped nor ignored"
            );
        }
        assert_eq!(classes["Sankmark, våt"], "Sumpf");
        assert_eq!(classes["Anlagt vatten"], "Stehendes Gewässer");
        assert_eq!(classes["Sluten bebyggelse"], "Fläche gemischter Nutzung");
        assert!(ignored.contains("Ej karterat område"));
    }

    #[test]
    fn the_wetland_table_becomes_marsh_land_use() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let part = land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        for id in ["id-wet", "id-firm"] {
            let feature = by_oid(&part, id).unwrap_or_else(|| panic!("{id} is missing"));
            assert_eq!(feature["properties"]["nutzart"], "Sumpf", "{id}");
        }
    }

    #[test]
    fn a_file_without_the_wetland_table_is_read_all_the_same() {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/marktacke-no-wetland.gpkg"
        ))
        .unwrap();
        let mut out = Vec::new();
        read(
            &bytes,
            "x.zip",
            &BoundingBox {
                min_e: 385_000.0,
                min_n: 6_177_500.0,
                max_e: 385_200.0,
                max_n: 6_177_700.0,
            },
            &classes(),
            &mut Taken::default(),
            &mut HashSet::new(),
            &mut out,
        )
        .unwrap();
        let ids: Vec<&str> = out.iter().map(|f| f["id"].as_str().unwrap()).collect();
        assert!(ids.contains(&"id-forest"), "{ids:?}");
        assert!(!ids.contains(&"id-wet"), "{ids:?}");
    }

    #[test]
    fn only_a_plain_name_is_fit_to_be_a_file_name() {
        assert!(is_name("marktacke_kn0183"));
        assert!(is_name(&"a".repeat(80)));
        assert!(!is_name(""));
        assert!(!is_name(&"a".repeat(81)));
        assert!(!is_name("../etc"));
        assert!(!is_name("a b"));
        // A path character alone fails the name, however long the name is.
        assert!(!is_name("name/with-slash"));
    }

    #[test]
    fn a_class_without_a_land_use_counterpart_is_left_out_and_named_once() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let (result, lines) = land_use(&fetcher, &cache, FetchMode::Online);
        let part = result.unwrap();
        assert!(by_oid(&part, "id-open").is_none());
        assert!(by_oid(&part, "id-unknown-1").is_none() && by_oid(&part, "id-unknown-2").is_none());
        // `Öppen mark` is left out on purpose and says nothing; `Okänd typ` is named once,
        // though it has two polygons.
        assert_eq!(
            lines.iter().filter(|id| *id == "warning-error").count(),
            1,
            "{lines:?}"
        );
        assert!(lines.contains(&"names Okänd typ".to_string()), "{lines:?}");
        assert!(
            !lines.contains(&"names Öppen mark".to_string()),
            "{lines:?}"
        );
    }

    #[test]
    fn two_municipalities_are_joined_without_a_polygon_twice() {
        let fetcher = served(&[("0183", ZIP_0183), ("0184", ZIP_0184)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let part = land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        let forests = part
            .features
            .iter()
            .filter(|f| f["properties"]["oid"] == "id-forest")
            .count();
        assert_eq!(forests, 1);
    }

    #[test]
    fn the_zip_is_downloaded_once_and_then_read_from_the_cache() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        let downloads = fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.ends_with(".zip"))
            .count();
        assert_eq!(downloads, 1);
        let offline = land_use(&MapFetcher::default(), &cache, FetchMode::Offline)
            .0
            .unwrap();
        assert!(by_oid(&offline, "id-forest").is_some());
    }

    /// The catalogue with the municipality 0183 as of `date`.
    fn dated(fetcher: &MapFetcher, date: &str) {
        let text = String::from_utf8(answer(&[("0183", ZIP_0183)])).unwrap();
        let properties = format!(r#""properties":{{"updated":"{date}T23:14:18.168000Z"}}"#);
        fetcher.insert_prefix(
            &format!("{STAC}/search?collections=marktacke"),
            text.replace(r#""properties":{}"#, &properties).into_bytes(),
        );
    }

    fn zip_names(cache: &CacheDir) -> Vec<String> {
        let dir = cache.provider_dir(PROVIDER).join("marktacke");
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .map(|e| e.unwrap().file_name().into_string().unwrap())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// A name of the catalogue that is not plain does not become a file name: the id of the entry
    /// does.
    #[test]
    fn a_file_name_that_is_not_plain_gives_way_to_the_id_of_the_entry() {
        const ODD: &str = "https://dl1.lantmateriet.se/marktacke/a%20b.zip";
        let fetcher = served(&[("0183", ODD)]);
        fetcher.insert(ODD, zipped("marktacke_kn0183.gpkg", &gpkg()));
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        assert_eq!(zip_names(&cache), ["0183.zip"]);
    }

    #[test]
    fn a_newer_date_in_the_catalogue_replaces_the_cached_file() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        // The file of a version that put no date in the name.
        land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        assert_eq!(zip_names(&cache), ["marktacke_kn0183.zip"]);
        for date in ["2026-12-11", "2026-12-18", "2026-12-18"] {
            dated(&fetcher, date);
            land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        }
        assert_eq!(zip_names(&cache), ["marktacke_kn0183_20261218.zip"]);
        let downloads = fetcher.log.borrow();
        assert_eq!(downloads.iter().filter(|u| u.ends_with(".zip")).count(), 3);
        let offline = land_use(&MapFetcher::default(), &cache, FetchMode::Offline);
        assert!(by_oid(&offline.0.unwrap(), "id-forest").is_some());
    }

    #[test]
    fn a_page_in_place_of_the_zip_is_not_kept() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        fetcher.insert(ZIP_0183, b"<html>maintenance</html>".to_vec());
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let error = land_use(&fetcher, &cache, FetchMode::Online).0.unwrap_err();
        assert!(
            error.to_string().contains("marktacke_kn0183.zip"),
            "{error}"
        );
        assert!(zip_names(&cache).is_empty());
        fetcher.insert(ZIP_0183, zipped("marktacke_kn0183.gpkg", &gpkg()));
        land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
    }

    #[test]
    fn a_cached_file_that_cannot_be_read_is_downloaded_again() {
        for broken in [
            b"<html>maintenance</html>".to_vec(),
            zipped("marktacke_kn0183.gpkg", b"no table"),
        ] {
            let fetcher = served(&[("0183", ZIP_0183)]);
            let scratch = tempfile::tempdir().unwrap();
            let cache = CacheDir::new(scratch.path().join("cache"));
            let dir = cache.provider_dir(PROVIDER).join("marktacke");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("marktacke_kn0183.zip"), broken).unwrap();
            assert!(land_use(&fetcher, &cache, FetchMode::Online).0.is_err());
            land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        }
    }

    #[test]
    fn a_failed_update_keeps_the_older_file_and_says_so() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        dated(&fetcher, "2026-12-11");
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        land_use(&fetcher, &cache, FetchMode::Online).0.unwrap();
        dated(&fetcher, "2026-12-18");
        fetcher.insert(ZIP_0183, b"<html>maintenance</html>".to_vec());
        let (part, lines) = land_use(&fetcher, &cache, FetchMode::Online);
        assert!(by_oid(&part.unwrap(), "id-forest").is_some());
        assert!(
            lines.contains(&"warning-tile-cached-older".to_string()),
            "{lines:?}"
        );
        assert_eq!(zip_names(&cache), ["marktacke_kn0183_20261211.zip"]);
    }

    const ZIP_BUILDINGS: &str = "https://dl.example.org/byggnadsverk/byggnad_kn0183.zip";

    fn buildings_served() -> MapFetcher {
        let file = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/byggnad.gpkg"
        ))
        .unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC}/search?collections=byggnader"),
            answer(&[("0183", ZIP_BUILDINGS)]),
        );
        fetcher.insert(ZIP_BUILDINGS, zipped("byggnad_kn0183.gpkg", &file));
        fetcher
    }

    fn buildings(fetcher: &dyn Fetcher, cache: &CacheDir) -> Result<AlkisPart, AdapterError> {
        let regions = Registry::new();
        let mut progress = |_| {};
        let mut env = AdapterEnv {
            fetcher,
            regions: &regions,
            cache,
            mode: FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        source().buildings(&mut env, &area())
    }

    /// `bytes` of a fixture with every geometry header naming EPSG:3021 instead of EPSG:3006.
    fn in_another_reference_system(bytes: &[u8]) -> Vec<u8> {
        let (from, to) = (b"GP\x00\x00\x00\x00\x0b\xbe", b"GP\x00\x00\x00\x00\x0b\xcd");
        let mut out = bytes.to_vec();
        let mut changed = 0;
        for i in 0..out.len().saturating_sub(from.len()) {
            if &out[i..i + from.len()] == from {
                out[i..i + to.len()].copy_from_slice(to);
                changed += 1;
            }
        }
        assert!(changed > 0);
        out
    }

    fn warnings_of(
        fetch: impl FnOnce(&mut AdapterEnv<'_>) -> Result<AlkisPart, AdapterError>,
        fetcher: &dyn Fetcher,
        cache: &CacheDir,
    ) -> (AlkisPart, Vec<String>) {
        let regions = Registry::new();
        let mut notes = Vec::new();
        let mut env = AdapterEnv {
            fetcher,
            regions: &regions,
            cache,
            mode: FetchMode::Online,
            today: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(),
            skip_surface: false,
            progress: &mut |n| notes.push(n.to_string()),
        };
        let part = fetch(&mut env).unwrap();
        notes.retain(|n| n.starts_with("warning:"));
        (part, notes)
    }

    /// Buildings in another reference system than SWEREF 99 TM cannot be placed. They are left
    /// out, and the run says how many and which system the file names: without that line the
    /// map would have no buildings and nothing would say why.
    #[test]
    fn buildings_in_another_reference_system_are_left_out_with_a_warning() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let file = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/byggnad.gpkg"
        ))
        .unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC}/search?collections=byggnader"),
            answer(&[("0183", ZIP_BUILDINGS)]),
        );
        fetcher.insert(
            ZIP_BUILDINGS,
            zipped("byggnad_kn0183.gpkg", &in_another_reference_system(&file)),
        );
        let (part, warnings) =
            warnings_of(|env| source().buildings(env, &area()), &fetcher, &cache);
        assert!(part.features.is_empty());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].contains("3 buildings")
                && warnings[0].contains("reference system 3021")
                && warnings[0].contains("3006"),
            "{warnings:?}"
        );
        // The file as it is: no such line.
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let (part, warnings) = warnings_of(
            |env| source().buildings(env, &area()),
            &buildings_served(),
            &cache,
        );
        assert_eq!(part.features.len(), 2);
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    /// The same for the land cover.
    #[test]
    fn land_cover_in_another_reference_system_is_left_out_with_a_warning() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!("{STAC}/search?collections=marktacke"),
            answer(&[("0183", ZIP_0183)]),
        );
        fetcher.insert(
            ZIP_0183,
            zipped(
                "marktacke_kn0183.gpkg",
                &in_another_reference_system(&gpkg()),
            ),
        );
        let (part, warnings) = warnings_of(|env| source().land_use(env, &area()), &fetcher, &cache);
        assert!(part.features.is_empty());
        let foreign: Vec<&String> = warnings
            .iter()
            .filter(|w| w.contains("reference system 3021"))
            .collect();
        assert_eq!(foreign.len(), 1, "{warnings:?}");
        assert!(
            foreign[0].contains("areas of the land cover") && foreign[0].contains("3006"),
            "{foreign:?}"
        );
    }

    #[test]
    fn the_buildings_of_the_area_come_from_byggnad() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let part = buildings(&buildings_served(), &cache).unwrap();
        assert_eq!(part.crs, Crs::Utm33);
        let mut ids: Vec<&str> = part
            .features
            .iter()
            .map(|f| f["id"].as_str().unwrap())
            .collect();
        ids.sort_unstable();
        // The building far from the area is left out.
        assert_eq!(ids, ["id-house", "id-shed"]);
        assert_eq!(part.features[0]["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(part.features[0]["geometry"]["type"], "Polygon");
    }

    #[test]
    fn a_broken_building_file_is_downloaded_again() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let dir = cache.provider_dir(PROVIDER).join(BUILDINGS_CACHE);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("byggnad_kn0183.zip"),
            zipped("byggnad_kn0183.gpkg", b"no table"),
        )
        .unwrap();
        let fetcher = buildings_served();
        assert!(buildings(&fetcher, &cache).is_err());
        buildings(&fetcher, &cache).unwrap();
    }

    #[test]
    fn a_refused_building_download_names_the_order() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let served = buildings_served();
        let error = buildings(&Unauthorised(&served), &cache).unwrap_err();
        assert!(error.to_string().contains("\"Byggnad\""), "{error}");
    }

    /// Answers 401 for the zip files, as the download host does for an account without the order.
    struct Unauthorised<'a>(&'a MapFetcher);

    impl Fetcher for Unauthorised<'_> {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            if url.ends_with(".zip") {
                return Err(freemapper_adapter_api::fetch::status_answer_error(
                    url, 401, b"",
                ));
            }
            self.0.get(url)
        }

        fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.0.get_range(url, range)
        }

        fn download_to(
            &self,
            url: &str,
            path: &std::path::Path,
            max_bytes: u64,
            progress: &mut dyn FnMut(freemapper_adapter_api::note::Note),
        ) -> Result<(), FetchError> {
            if url.ends_with(".zip") {
                return Err(freemapper_adapter_api::fetch::status_answer_error(
                    url, 401, b"",
                ));
            }
            self.0.download_to(url, path, max_bytes, progress)
        }
    }

    #[test]
    fn a_refused_download_names_the_order() {
        let inner = served(&[("0183", ZIP_0183)]);
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let message = land_use(&Unauthorised(&inner), &cache, FetchMode::Online)
            .0
            .unwrap_err()
            .to_string();
        assert!(message.contains("Marktäcke"), "{message}");
    }

    #[test]
    fn a_zip_without_a_geopackage_is_an_error_that_names_the_file() {
        let fetcher = served(&[("0183", ZIP_0183)]);
        fetcher.insert(ZIP_0183, zipped("readme.txt", b"no data"));
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let message = land_use(&fetcher, &cache, FetchMode::Online)
            .0
            .unwrap_err()
            .to_string();
        assert!(message.contains("marktacke_kn0183.zip"), "{message}");
    }

    #[test]
    fn a_geopackage_over_the_limit_is_an_error_instead_of_a_cut_file() {
        let scratch = tempfile::tempdir().unwrap();
        let zip = scratch.path().join("marktacke_kn0183.zip");
        std::fs::write(&zip, zipped("kn0183.gpkg", &[7u8; 64])).unwrap();
        assert_eq!(geopackage_within(&zip, 64).unwrap().len(), 64);
        let message = geopackage_within(&zip, 63).unwrap_err().to_string();
        assert!(message.contains("marktacke_kn0183.zip"), "{message}");
        assert!(message.contains("63"), "{message}");
    }
}
