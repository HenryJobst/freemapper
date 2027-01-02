// SPDX-License-Identifier: AGPL-3.0-or-later

//! Fetching the inputs of the permit notes: the BfN protected areas and the VG250 units through
//! the policy of the national sources, the OSM findings from the extract already cached. What
//! was fetched is stored in the project (`data/permits/`) and read back from there, so a later
//! offline run gives the same notes.
//!
//! The sources of a region adapter (ADR 0120) are asked only when the map area lies on the
//! adapter's ground, and through `crate::adapters::asking`, so the adapter's own hosts hold
//! for them and the policy of the national sources does not.

use std::collections::HashSet;
use std::path::Path;

use freemapper_adapter_api::permits::plain_key;
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use freemapper_sources::bfn::{BFN, ProtectedKind};
use freemapper_sources::geojson_wfs::{GeoJsonWfs, LatLonBox, get_features};
use freemapper_sources::vg250::{AdminLevel, VG250};
use geo::Intersects as _;
use serde_json::Value;

use crate::adapters::{RegionAdapter, Registry};
use crate::area::MapArea;
use crate::clock;
use crate::fetch::{Cache, Fetcher};
use crate::note::{Arg, Note, note};
use crate::permits::notes::{Inputs, SourceInput};
use crate::permits::osm::{OsmFinding, findings, wants};
use crate::permits::regional::RegionalSource;
use crate::permits::store::{
    PERMITS_DIR, RawInputs, RawRegional, area_key, load_inputs_as, something_fetched,
    store_inputs_in, stored_for,
};
use crate::permits::{Missing, PermitsError};
use crate::project::{ProjectError, ProjectFile};
use crate::sources::osm::{extracts_for, newest_cached_extract, read_extract};

/// The file each WFS answer streams into, in [`PERMITS_DIR`]; removed afterwards.
const PART: &str = "wfs.part";

/// The inputs of the permit notes of `project` in `dir`.
///
/// Online, VG250 and the BfN are asked for the box of the map area through
/// [`UrlPolicy::national`], and the OSM findings are read from the newest cached extract of
/// each region the map needs (never downloaded here: without one, OSM is not read). Everything
/// is stored in [`PERMITS_DIR`], replacing what an earlier fetch stored; a source that fails is
/// `Unreachable` and keeps none of its earlier data. When no source gives anything, nothing is
/// stored and the earlier data stay. Offline, the stored inputs are read, but only when they
/// were fetched for exactly this map area polygon.
///
/// The sources of the region adapters of the registry whose ground the map area touches are
/// asked behind the hosts of their adapter, and stored and read back the same way.
///
/// [`PermitsError::NothingRead`] when no source gave anything.
pub fn fetch_inputs(
    project: &ProjectFile,
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    offline: bool,
    progress: &mut dyn FnMut(Note),
) -> Result<Inputs, PermitsError> {
    fetch_inputs_in(
        crate::adapters::registry(),
        project,
        dir,
        fetcher,
        cache,
        offline,
        progress,
    )
}

/// [`fetch_inputs`] with the region adapters of `registry`.
pub fn fetch_inputs_in(
    registry: &Registry,
    project: &ProjectFile,
    dir: &Path,
    fetcher: &dyn Fetcher,
    cache: &Cache,
    offline: bool,
    progress: &mut dyn FnMut(Note),
) -> Result<Inputs, PermitsError> {
    let area = project.area()?;
    // The national sources, the authorities and the law of the notes are German: a map in a
    // region of another country would get a false all-clear from them. It gets notes only
    // from the permit sources of a region adapter whose ground it lies on (Poland, ADR 0175),
    // and from OSM; with none it is refused.
    let national = !crate::project::outside_germany(&project.region_bbox()?);
    if !national
        && !registry
            .adapters()
            .any(|a| !a.permit_sources().is_empty() && on_ground(a, &area))
    {
        return Err(ProjectError::PermitsNotForRegion.into());
    }
    let bbox = map_box(&area);
    if offline {
        progress(note!("progress-permits-stored"));
        // Stored for another polygon (also one inside the old box): the OSM findings were
        // filtered against the old one. A record without a key falls back to the box.
        if let Some(stored) = stored_for(dir)?
            && (!covers(&stored.bbox, &bbox)
                || stored.area.is_some_and(|key| key != area_key(&area)))
        {
            let sources: &[&str] = if national {
                &["vg250", "bfn", "osm"]
            } else {
                &["osm"]
            };
            return Err(PermitsError::NothingRead {
                missing: sources
                    .iter()
                    .map(|source| Missing {
                        source: source.to_string(),
                        reason: Some("stored for another map area".to_string()),
                    })
                    .collect(),
            });
        }
        return load_inputs_as(registry, dir, national);
    }
    let today = clock::today();
    let folder = dir.join(PERMITS_DIR);
    freemapper_fs::check_folder_inside(dir, &folder).map_err(|(p, e)| PermitsError::Io(p, e))?;
    std::fs::create_dir_all(&folder).map_err(|e| PermitsError::Io(folder.clone(), e))?;
    let part = folder.join(PART);
    let policy = UrlPolicy::national();
    let national_fetcher = PolicyFetcher::new(fetcher, &policy);
    let mut ask = |label: &str, service: &GeoJsonWfs, types: Vec<&'static str>| {
        progress(note!("progress-permits-fetch", source = label));
        let answer = fetch_source(&national_fetcher, service, &types, &bbox, &part);
        freemapper_fs::remove_inside(dir, &part);
        match answer {
            Ok(features) => SourceInput::Read {
                items: features,
                fetched: today,
            },
            Err(e) => {
                let reason = e.to_string();
                progress(note!(
                    "warning-permits-source-unreachable",
                    source = label,
                    error = Arg::error(e)
                ));
                SourceInput::Unreachable { reason }
            }
        }
    };
    // The national sources are asked only for a map area in Germany.
    let admin = if national {
        keyed(
            ask(
                "VG250",
                &VG250,
                AdminLevel::ALL.map(AdminLevel::type_name).into(),
            ),
            &AdminLevel::ALL,
        )
    } else {
        SourceInput::NotRead
    };
    let protected = if national {
        keyed(
            ask(
                "BfN",
                &BFN,
                ProtectedKind::ALL.map(ProtectedKind::type_name).into(),
            ),
            &ProtectedKind::ALL,
        )
    } else {
        SourceInput::NotRead
    };
    let osm = osm_findings(project, &area, cache, progress)?;
    let regional = regional_answers(registry, &area, &bbox, dir, fetcher, &part, cache, progress);
    let raw = RawInputs {
        bbox,
        area: area_key(&area),
        national,
        admin,
        protected,
        osm,
        regional,
    };
    // When nothing was read, the data of an earlier fetch stay for `--offline`.
    something_fetched(&raw)?;
    store_inputs_in(registry, dir, &raw).map_err(|e| PermitsError::Io(folder, e))?;
    load_inputs_as(registry, dir, national)
}

/// Whether the map area polygon lies on the ground of `adapter` (its boundary, without the
/// margin the downloads have): only then are its permit sources asked.
fn on_ground(adapter: &dyn RegionAdapter, area: &MapArea) -> bool {
    use geo::Intersects as _;
    if adapter.frame() != area.frame() {
        return false;
    }
    let projected: geo_types::LineString<f64> = area
        .polygon
        .exterior()
        .0
        .iter()
        .map(|c| {
            let p = area
                .frame()
                .crs()
                .forward(crate::crs::LatLon { lat: c.y, lon: c.x });
            geo_types::coord! { x: p.easting, y: p.northing }
        })
        .collect();
    let polygon = geo_types::Polygon::new(projected, vec![]);
    let bounds = adapter.bounds();
    let rect = geo_types::Rect::new(
        geo_types::coord! { x: bounds.min_e, y: bounds.min_n },
        geo_types::coord! { x: bounds.max_e, y: bounds.max_n },
    );
    polygon.intersects(&rect) && adapter.boundary().intersects(&polygon)
}

/// The answers of the permit sources of every adapter of `registry` whose ground the map area
/// touches, each asked through `crate::adapters::asking`. A source that fails is
/// `Unreachable`; the others are asked all the same.
#[allow(clippy::too_many_arguments)]
fn regional_answers(
    registry: &Registry,
    area: &MapArea,
    bbox: &LatLonBox,
    dir: &Path,
    fetcher: &dyn Fetcher,
    part: &Path,
    cache: &Cache,
    progress: &mut dyn FnMut(Note),
) -> Vec<RawRegional> {
    let today = clock::today();
    let rect = geo_types::Rect::new(
        geo_types::coord! { x: bbox.min_lon, y: bbox.min_lat },
        geo_types::coord! { x: bbox.max_lon, y: bbox.max_lat },
    );
    let mut answers = Vec::new();
    for adapter in registry
        .adapters()
        .filter(|a| !a.permit_sources().is_empty() && on_ground(*a, area))
    {
        for source in adapter
            .permit_sources()
            .iter()
            .filter(|s| s.applies_to(&rect))
        {
            let info = source.info();
            // The keys become file names.
            if !plain_key(info.key) || !info.layers.iter().all(|l| plain_key(l)) {
                continue;
            }
            // The publisher and what the source holds, in the language of the run.
            let label = || Arg::Words {
                en: format!("{}: {}", info.label.en, info.what.en),
                de: format!("{}: {}", info.label.de, info.what.de),
            };
            progress(note!("progress-permits-fetch", source = label()));
            let answer = crate::adapters::asking(adapter, fetcher, |fetcher| {
                source.fetch_cached(fetcher, &rect, part, cache)
            });
            freemapper_fs::remove_inside(dir, part);
            let layers = match answer {
                Ok(lists) if lists.len() == info.layers.len() => SourceInput::Read {
                    items: info
                        .layers
                        .iter()
                        .map(|l| l.to_string())
                        .zip(lists)
                        .collect(),
                    fetched: today,
                },
                // A fault of the adapter, not of the service. The source is left out all the
                // same, so the run says so like for any other source it leaves out.
                Ok(lists) => {
                    let reason = format!(
                        "the source gave {} layers instead of {}",
                        lists.len(),
                        info.layers.len()
                    );
                    progress(note!(
                        "warning-permits-source-unreachable",
                        source = label(),
                        error = reason.clone()
                    ));
                    SourceInput::Unreachable { reason }
                }
                Err(e) => {
                    let reason = e.to_string();
                    progress(note!(
                        "warning-permits-source-unreachable",
                        source = label(),
                        error = Arg::error(e)
                    ));
                    SourceInput::Unreachable { reason }
                }
            };
            answers.push(RawRegional {
                adapter: adapter.info().id.as_str().to_string(),
                source: RegionalSource::from(info),
                layers,
            });
        }
    }
    answers
}

/// The features of every type of `service`, one list per type in the order of `types`. Stops
/// at the first type that fails: a source that is down is not asked eight more times.
fn fetch_source(
    fetcher: &dyn Fetcher,
    service: &GeoJsonWfs,
    types: &[&'static str],
    bbox: &LatLonBox,
    part: &Path,
) -> Result<Vec<Vec<Value>>, crate::fetch::FetchError> {
    types
        .iter()
        .map(|type_name| get_features(fetcher, service, type_name, bbox, part))
        .collect()
}

/// The answers of a source paired with the levels or kinds they were asked for.
fn keyed<K: Copy>(input: SourceInput<Vec<Value>>, keys: &[K]) -> SourceInput<(K, Vec<Value>)> {
    match input {
        SourceInput::Read { items, fetched } => SourceInput::Read {
            items: keys.iter().copied().zip(items).collect(),
            fetched,
        },
        SourceInput::Unreachable { reason } => SourceInput::Unreachable { reason },
        SourceInput::NotRead => SourceInput::NotRead,
    }
}

/// The OSM findings on the map area from the newest cached extract of every region the map
/// needs, each object once. Not read when one of the extracts is not cached; `Unreachable`
/// when one cannot be read. Dated with the oldest data date of the extracts.
fn osm_findings(
    project: &ProjectFile,
    area: &MapArea,
    cache: &Cache,
    progress: &mut dyn FnMut(Note),
) -> Result<SourceInput<OsmFinding>, PermitsError> {
    let mut extracts = Vec::new();
    for source in extracts_for(&project.region_bbox()?, progress) {
        match newest_cached_extract(cache, &source) {
            Some(extract) => extracts.push((source, extract)),
            None => {
                progress(note!("warning-permits-osm-no-extract"));
                return Ok(SourceInput::NotRead);
            }
        }
    }
    let Some(fetched) = extracts.iter().map(|(_, e)| e.data_date).min() else {
        progress(note!("warning-permits-osm-no-extract"));
        return Ok(SourceInput::NotRead);
    };
    let geo_box = area.geo_box(0.0);
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for (source, extract) in &extracts {
        progress(note!(
            "progress-permits-osm",
            region = source.label(),
            date = extract.data_date.to_string()
        ));
        let features = match read_extract(&extract.path, &geo_box, &wants) {
            Ok(features) => features,
            Err(e) => {
                let reason = e.to_string();
                progress(note!(
                    "warning-permits-source-unreachable",
                    source = "OpenStreetMap",
                    error = Arg::error(e)
                ));
                return Ok(SourceInput::Unreachable { reason });
            }
        };
        for finding in findings(features) {
            // A road is a line (ADR 0133), every other finding an area.
            let on_map = if finding.line.is_empty() {
                finding.geometry.intersects(&area.polygon)
            } else {
                geo_types::LineString::new(finding.line.clone()).intersects(&area.polygon)
            };
            if on_map && seen.insert(finding.osm_id.clone()) {
                found.push(finding);
            }
        }
    }
    Ok(SourceInput::Read {
        items: found,
        fetched,
    })
}

/// The box of the map area in WGS 84.
fn map_box(area: &MapArea) -> LatLonBox {
    let b = area.geo_box(0.0);
    LatLonBox {
        min_lat: b.min_lat,
        min_lon: b.min_lon,
        max_lat: b.max_lat,
        max_lon: b.max_lon,
    }
}

/// Whether `outer` contains `inner`.
fn covers(outer: &LatLonBox, inner: &LatLonBox) -> bool {
    outer.min_lat <= inner.min_lat
        && outer.min_lon <= inner.min_lon
        && outer.max_lat >= inner.max_lat
        && outer.max_lon >= inner.max_lon
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::test_support::{MapFetcher, PbfNode, PbfWay, osm_pbf_with};
    use crate::permits::store::{PERMITS_JSON, write_permit_notes};
    use crate::project::{MapKind, init_project};
    use chrono::NaiveDate;
    use freemapper_sources::bfn::fetch_bfn;
    use freemapper_sources::vg250::fetch_vg250;
    use serde_json::Value;
    use tempfile::TempDir;

    const FIXTURES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../freemapper-sources/tests/fixtures/permits/"
    );

    /// A map area inside Gemeinde Potsdam and the LSG of the trimmed fixtures:
    /// min lon, min lat, max lon, max lat.
    const AREA: [f64; 4] = [12.985, 52.383, 12.995, 52.388];

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{FIXTURES}{name}")).unwrap()
    }

    fn empty_collection() -> Vec<u8> {
        br#"{"type":"FeatureCollection","features":[]}"#.to_vec()
    }

    /// The host of Brandenburg's forest services, QGIS map services that answer GeoJSON (ADR
    /// 0293).
    const BRANDENBURG_FOREST: &str = "https://www.brandenburg-forst.de/";
    /// The monuments of Brandenburg's BLDAM, GML 3.2 (ADR 0144).
    const BRANDENBURG_MONUMENTS: &str = "https://gis-bldam-brandenburg.de/";
    /// The biotope register of Brandenburg's LfU, GeoJSON (ADR 0146).
    const BRANDENBURG_BIOTOPES: &str = "https://inspire.brandenburg.de/";
    /// The water protection areas of Brandenburg, one shapefile in a zip (ADR 0131).
    const BRANDENBURG_WATER: &str =
        "https://data.geobasis-bb.de/geofachdaten/Wasser/Gewaesserbewirtschaftung/wsg.zip";

    /// A zip with an empty shapefile, as a state's download with nothing near the map reads.
    fn empty_shape_zip() -> Vec<u8> {
        use std::io::Write as _;
        let (shp, dbf) = freemapper_sources::shapefile::test_support::shape_files(&[]);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in [("wsg.shp", shp), ("wsg.dbf", dbf)] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn empty_gml_collection() -> Vec<u8> {
        br#"<wfs:FeatureCollection xmlns:wfs="http://www.opengis.net/wfs/2.0"/>"#.to_vec()
    }

    /// The ids of the adapters that brought regional inputs, each once.
    fn regional_adapters(inputs: &Inputs) -> Vec<&str> {
        let mut ids: Vec<&str> = inputs.regional.iter().map(|r| r.adapter.as_str()).collect();
        ids.dedup();
        ids
    }

    /// A map area in Germany is never refused for its region, also when no adapter brings permit
    /// sources: the national sources are its own (ADR 0175).
    #[test]
    fn a_german_map_without_regional_sources_is_not_refused_for_its_region() {
        let (dir, project) = project();
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        let error = fetch_inputs_in(
            &Registry::new(),
            &project,
            dir.path(),
            &MapFetcher::default(),
            &cache,
            true,
            &mut |_: Note| {},
        )
        .expect_err("nothing is stored");
        assert!(
            !matches!(
                error,
                PermitsError::Project(ProjectError::PermitsNotForRegion)
            ),
            "{error:?}"
        );
    }

    fn project() -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Sprint,
            None,
            false,
            date("2026-11-13"),
            None,
        )
        .unwrap();
        (dir, project)
    }

    /// Serves the fixtures by type name and every other kind and level empty. The URLs are the
    /// ones the readers ask, learned from a fetcher that answers everything empty.
    fn serve_sources(fetcher: &MapFetcher, project: &ProjectFile) {
        let probe = MapFetcher::default();
        probe.insert_prefix("https://", empty_collection());
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("probe.part");
        let bbox = map_box(&project.area().unwrap());
        fetch_vg250(&probe, &bbox, &part);
        fetch_bfn(&probe, &bbox, &part);
        // The map area lies in Brandenburg, whose forest offices answer GML (ADR 0124).
        fetcher.insert_prefix(BRANDENBURG_FOREST, empty_collection());
        fetcher.insert(BRANDENBURG_WATER, empty_shape_zip());
        fetcher.insert_prefix(BRANDENBURG_MONUMENTS, empty_gml_collection());
        fetcher.insert_prefix(BRANDENBURG_BIOTOPES, empty_collection());
        for url in probe.log.borrow().iter() {
            let body = if url.contains("Landschaftsschutzgebiete") {
                fixture("bfn-lsg-sanssouci.geojson")
            } else if url.contains("vg250_gem") {
                fixture("vg250-gem-sanssouci.geojson")
            } else if url.contains("vg250_krs") {
                fixture("vg250-krs-sanssouci.geojson")
            } else {
                empty_collection()
            };
            fetcher.insert(url, body);
        }
    }

    /// A park run by an operator and a nature reserve, both closed ways on the map area, and a
    /// school that is only a node.
    fn extract() -> Vec<u8> {
        let nodes: &[PbfNode<'_>] = &[
            (1, 52.384, 12.986, &[]),
            (2, 52.384, 12.989, &[]),
            (3, 52.386, 12.989, &[]),
            (4, 52.386, 12.986, &[]),
            (5, 52.3845, 12.990, &[]),
            (6, 52.3845, 12.994, &[]),
            (7, 52.3875, 12.994, &[]),
            (8, 52.3875, 12.990, &[]),
            (
                9,
                52.385,
                12.988,
                &[("amenity", "school"), ("operator", "Stadt Potsdam")],
            ),
        ];
        let ways: &[PbfWay<'_>] = &[
            (
                10,
                &[1, 2, 3, 4, 1],
                &[
                    ("leisure", "park"),
                    ("name", "Park"),
                    ("operator", "Stiftung Preußische Schlösser und Gärten"),
                ],
            ),
            (
                11,
                &[5, 6, 7, 8, 5],
                &[
                    ("leisure", "nature_reserve"),
                    ("name", "Reservat"),
                    ("website", "https://example.org"),
                ],
            ),
        ];
        osm_pbf_with(nodes, ways, &[])
    }

    fn cache_with_extract() -> (TempDir, Cache) {
        let (root, cache) = empty_cache();
        std::fs::create_dir_all(cache.osm_dir()).unwrap();
        std::fs::write(
            cache.osm_dir().join("brandenburg_2026-11-06.osm.pbf"),
            extract(),
        )
        .unwrap();
        (root, cache)
    }

    fn empty_cache() -> (TempDir, Cache) {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        (root, cache)
    }

    fn fetch(
        project: &ProjectFile,
        dir: &Path,
        fetcher: &dyn Fetcher,
        cache: &Cache,
        offline: bool,
    ) -> (Result<Inputs, PermitsError>, Vec<&'static str>) {
        let mut ids = Vec::new();
        let result = fetch_inputs(project, dir, fetcher, cache, offline, &mut |n: Note| {
            ids.push(n.id())
        });
        (result, ids)
    }

    fn is_read<T>(input: &SourceInput<T>) -> bool {
        matches!(input, SourceInput::Read { .. })
    }

    /// The files of the project's permit folder, as paths relative to it: the national sources
    /// at the top, a regional adapter's in its folder (`brandenburg/…`).
    fn stored_files(dir: &Path) -> Vec<String> {
        fn walk(root: &Path, at: &Path, names: &mut Vec<String>) {
            for entry in std::fs::read_dir(at).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(root, &path, names);
                } else {
                    let relative = path.strip_prefix(root).unwrap();
                    names.push(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let root = dir.join(PERMITS_DIR);
        let mut names = Vec::new();
        walk(&root, &root, &mut names);
        names.sort();
        names
    }

    /// Copies the permit folder of `from` into the project folder `to`.
    fn copy_stored(from: &Path, to: &Path) {
        for name in stored_files(from) {
            let target = to.join(PERMITS_DIR).join(&name);
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(from.join(PERMITS_DIR).join(&name), target).unwrap();
        }
    }

    #[test]
    fn fetch_then_offline_gives_the_same_notes() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve_sources(&fetcher, &project);
        let (_root, cache) = cache_with_extract();
        let (online, _) = fetch(&project, dir.path(), &fetcher, &cache, false);
        let online = online.unwrap();
        assert!(is_read(&online.admin) && is_read(&online.protected) && is_read(&online.osm));
        let today = date("2026-11-13");
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        assert!(dir.path().join(PERMITS_JSON).exists());
        assert!(
            notes
                .admin
                .iter()
                .any(|s| s.item.name == "Potsdam" && s.item.level == AdminLevel::Gemeinde),
            "{:?}",
            notes.admin
        );
        assert!(
            notes
                .protected
                .iter()
                .any(|s| s.item.name == "Potsdamer Havelseengebiet" && s.percent > 0.0),
            "{:?}",
            notes.protected
        );
        assert!(
            !stored_files(dir.path())
                .iter()
                .any(|n| n.ends_with(".part"))
        );

        let calls = fetcher.calls.get();
        let (offline, _) = fetch(&project, dir.path(), &fetcher, &cache, true);
        let offline = offline.unwrap();
        assert_eq!(fetcher.calls.get(), calls, "offline asks no server");
        assert_eq!(offline, online);
        assert_eq!(
            write_permit_notes(dir.path(), &project, &offline, today).unwrap(),
            notes
        );
    }

    #[test]
    fn offline_without_stored_data_is_nothing_read() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        let (_root, cache) = cache_with_extract();
        let (result, _) = fetch(&project, dir.path(), &fetcher, &cache, true);
        match result {
            Err(PermitsError::NothingRead { missing }) => {
                let sources: Vec<&str> = missing.iter().map(|m| m.source.as_str()).collect();
                assert_eq!(sources, ["vg250", "bfn", "osm"]);
                assert!(missing.iter().all(|m| m.reason.is_none()), "{missing:?}");
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(fetcher.calls.get(), 0);
    }

    #[test]
    fn offline_data_of_another_map_area_is_not_used() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve_sources(&fetcher, &project);
        let (_root, cache) = cache_with_extract();
        fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        // A second project east of the first, with the stored data of the first.
        let other = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let shift = 0.02;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w2},{s}],[{e2},{s}],[{e2},{n}],[{w2},{n}],[{w2},{s}]]]}}"#,
            w2 = w + shift,
            e2 = e + shift
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let moved = init_project(
            other.path(),
            &area,
            MapKind::Sprint,
            None,
            false,
            date("2026-11-13"),
            None,
        )
        .unwrap();
        copy_stored(dir.path(), other.path());
        let (result, _) = fetch(&moved, other.path(), &fetcher, &cache, true);
        assert!(
            matches!(result, Err(PermitsError::NothingRead { .. })),
            "{result:?}"
        );
    }

    /// A changed area inside the stored box: the stored OSM findings were filtered against the
    /// old polygon, so the stored data do not fit (fix round 1).
    #[test]
    fn offline_data_of_a_changed_area_inside_the_box_is_not_used() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve_sources(&fetcher, &project);
        let (_root, cache) = cache_with_extract();
        fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        // A triangle inside the box of the first area.
        let other = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let changed = init_project(
            other.path(),
            &area,
            MapKind::Sprint,
            None,
            false,
            date("2026-11-13"),
            None,
        )
        .unwrap();
        copy_stored(dir.path(), other.path());
        let (result, _) = fetch(&changed, other.path(), &fetcher, &cache, true);
        match result {
            Err(PermitsError::NothingRead { missing }) => assert!(
                missing
                    .iter()
                    .all(|m| m.reason.as_deref() == Some("stored for another map area")),
                "{missing:?}"
            ),
            other => panic!("{other:?}"),
        }
        // The same area in another folder still reads them.
        let same = tempfile::tempdir().unwrap();
        let copy = init_project(
            same.path(),
            &project.area().unwrap(),
            MapKind::Sprint,
            None,
            false,
            date("2026-11-13"),
            None,
        )
        .unwrap();
        copy_stored(dir.path(), same.path());
        let (result, _) = fetch(&copy, same.path(), &fetcher, &cache, true);
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn a_down_bfn_leaves_vg250_and_osm() {
        let (dir, project) = project();
        let (_root, cache) = cache_with_extract();
        let up = MapFetcher::default();
        serve_sources(&up, &project);
        fetch(&project, dir.path(), &up, &cache, false).0.unwrap();
        assert!(
            stored_files(dir.path())
                .iter()
                .any(|n| n.starts_with("bfn-"))
        );

        let down = MapFetcher::default();
        serve_sources(&down, &project);
        down.refusing
            .borrow_mut()
            .push("https://geodienste.bfn.de".to_string());
        let (inputs, ids) = fetch(&project, dir.path(), &down, &cache, false);
        let inputs = inputs.unwrap();
        assert!(matches!(inputs.protected, SourceInput::Unreachable { .. }));
        assert!(is_read(&inputs.admin) && is_read(&inputs.osm));
        assert_eq!(
            ids.iter()
                .filter(|id| **id == "warning-permits-source-unreachable")
                .count(),
            1
        );
        let bfn_requests = down
            .log
            .borrow()
            .iter()
            .filter(|u| u.contains("bfn.de"))
            .count();
        assert_eq!(bfn_requests, 1, "a source that is down is asked once");
        assert!(
            !stored_files(dir.path())
                .iter()
                .any(|n| n.starts_with("bfn-")),
            "the earlier BfN data is not mixed with the new date: {:?}",
            stored_files(dir.path())
        );
        let (offline, _) = fetch(&project, dir.path(), &down, &cache, true);
        assert_eq!(offline.unwrap(), inputs);
    }

    /// The bytes of every file in the project's permit folder and of `permits.json`.
    fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
        let mut files: Vec<(String, Vec<u8>)> = stored_files(dir)
            .into_iter()
            .map(|name| {
                let bytes = std::fs::read(dir.join(PERMITS_DIR).join(&name)).unwrap();
                (name, bytes)
            })
            .collect();
        files.push((
            PERMITS_JSON.to_string(),
            std::fs::read(dir.join(PERMITS_JSON)).unwrap(),
        ));
        files
    }

    /// An online run where no source gives anything (both services down, no extract) leaves
    /// what an earlier run stored, so `--offline` still works and the notes stay as they were.
    #[test]
    fn an_online_run_that_reads_nothing_keeps_the_stored_data() {
        let (dir, project) = project();
        let up = MapFetcher::default();
        serve_sources(&up, &project);
        let (_root, cache) = cache_with_extract();
        let earlier = fetch(&project, dir.path(), &up, &cache, false).0.unwrap();
        write_permit_notes(dir.path(), &project, &earlier, date("2026-11-13")).unwrap();
        let before = snapshot(dir.path());

        let down = MapFetcher::default();
        down.refusing
            .borrow_mut()
            .extend(UrlPolicy::NATIONAL_HOSTS.map(|h| format!("https://{h}")));
        let (_empty_root, empty) = empty_cache();
        let (result, _) = fetch(&project, dir.path(), &down, &empty, false);
        match result {
            Err(PermitsError::NothingRead { missing }) => {
                let sources: Vec<&str> = missing.iter().map(|m| m.source.as_str()).collect();
                assert_eq!(sources, ["vg250", "bfn", "osm"]);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(snapshot(dir.path()), before);
        let (offline, _) = fetch(&project, dir.path(), &down, &empty, true);
        assert_eq!(offline.unwrap(), earlier);
    }

    #[test]
    fn no_cached_extract_means_osm_not_read() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve_sources(&fetcher, &project);
        let (_root, cache) = empty_cache();
        let (inputs, ids) = fetch(&project, dir.path(), &fetcher, &cache, false);
        let inputs = inputs.unwrap();
        assert_eq!(inputs.osm, SourceInput::NotRead);
        assert!(is_read(&inputs.admin) && is_read(&inputs.protected));
        assert!(ids.contains(&"warning-permits-osm-no-extract"), "{ids:?}");
        assert!(
            !fetcher.log.borrow().iter().any(|u| u.contains("geofabrik")),
            "no extract is downloaded"
        );
        assert!(!cache.osm_dir().exists());
    }

    #[test]
    fn requests_outside_the_national_hosts_are_refused() {
        let inner = MapFetcher::default();
        inner.insert_prefix("https://", empty_collection());
        let policy = UrlPolicy::national();
        let national = PolicyFetcher::new(&inner, &policy);
        assert!(national.get("https://example.org/wfs").is_err());
        assert_eq!(inner.calls.get(), 0, "a refused request does not go out");
        assert!(
            national
                .get("https://sgx.geodatenzentrum.de/wfs_vg250?x")
                .is_ok()
        );

        let (dir, project) = project();
        let (_root, cache) = cache_with_extract();
        fetch(&project, dir.path(), &inner, &cache, false)
            .0
            .unwrap();
        let log = inner.log.borrow();
        assert!(log.len() > 13, "{log:?}");
        // Every request goes to a national host, or to a service of Brandenburg, on whose
        // ground Potsdam lies, behind the hosts of Brandenburg's adapter (ADR 0124, 0130, 0131).
        let brandenburg = registry().get("brandenburg").expect("built in");
        let mut regional = std::collections::BTreeSet::new();
        for url in log.iter() {
            let national = UrlPolicy::NATIONAL_HOSTS
                .iter()
                .any(|host| url.starts_with(&format!("https://{host}/")));
            if !national {
                assert!(
                    url.starts_with(BRANDENBURG_FOREST)
                        || url.starts_with(BRANDENBURG_WATER)
                        || url.starts_with(BRANDENBURG_MONUMENTS)
                        || url.starts_with(BRANDENBURG_BIOTOPES),
                    "{url}"
                );
                assert!(
                    brandenburg.policy().unwrap().check_url(url).is_ok(),
                    "{url}"
                );
                regional.insert(url);
            }
        }
        // One query per layer of Brandenburg's sources: the Reviere, the six forest functions,
        // the water protection zip, the first layer of each of the two monument services, which
        // stop there as an empty JSON is no GML (ADR 0144), the three layers of the
        // Naturdenkmale and the two of the biotopes (ADR 0146).
        assert_eq!(regional.len(), 15, "{log:?}");
    }

    /// A classified road is read from the extract as a line and kept when it crosses the map
    /// area, though it has no area; offline reads it back. Before this, roads were dropped
    /// because only areas were tested against the map (ADR 0133).
    #[test]
    fn a_road_across_the_map_area_is_read_from_the_extract() {
        let (dir, project) = project();
        let nodes: &[PbfNode<'_>] = &[
            // Across the map area, west to east at its middle.
            (21, 52.3855, 12.980, &[]),
            (22, 52.3855, 13.000, &[]),
            // Beside it.
            (23, 52.395, 12.980, &[]),
            (24, 52.395, 13.000, &[]),
        ];
        let ways: &[PbfWay<'_>] = &[
            (30, &[21, 22], &[("highway", "primary"), ("ref", "B 1")]),
            (31, &[23, 24], &[("highway", "secondary"), ("ref", "L 90")]),
        ];
        let (root, cache) = empty_cache();
        std::fs::create_dir_all(cache.osm_dir()).unwrap();
        std::fs::write(
            cache.osm_dir().join("brandenburg_2026-11-06.osm.pbf"),
            osm_pbf_with(nodes, ways, &[]),
        )
        .unwrap();
        let fetcher = MapFetcher::default();
        serve_sources(&fetcher, &project);
        let online = fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        let roads = |inputs: &Inputs| -> Vec<(String, Option<String>, usize)> {
            inputs
                .osm
                .items()
                .iter()
                .filter(|f| f.kind == crate::permits::osm::OsmFindingKind::Road)
                .map(|f| (f.osm_id.clone(), f.road_ref.clone(), f.line.len()))
                .collect()
        };
        assert_eq!(roads(&online), [("way/30".into(), Some("B 1".into()), 2)]);
        let offline = fetch(&project, dir.path(), &fetcher, &cache, true)
            .0
            .unwrap();
        assert_eq!(roads(&offline), roads(&online));
        drop(root);
    }

    #[test]
    fn osm_findings_are_stored_for_offline_use() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve_sources(&fetcher, &project);
        let (_root, cache) = cache_with_extract();
        let online = fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        let SourceInput::Read { items, fetched } = &online.osm else {
            panic!("{:?}", online.osm);
        };
        let ids: Vec<&str> = items.iter().map(|f| f.osm_id.as_str()).collect();
        assert_eq!(ids, ["way/10", "way/11"], "the school node is no area");
        assert_eq!(*fetched, date("2026-11-06"));
        assert!(items.iter().all(|f| !f.geometry.0.is_empty()));
        let stored =
            std::fs::read_to_string(dir.path().join(PERMITS_DIR).join("osm.geojson")).unwrap();
        assert!(!stored.contains("website") && !stored.contains("example.org"));

        // The extract leaves the cache; the stored findings stay.
        std::fs::remove_dir_all(cache.osm_dir()).unwrap();
        let offline = fetch(&project, dir.path(), &fetcher, &cache, true)
            .0
            .unwrap();
        assert_eq!(offline.osm, online.osm);
    }

    // The sources of the region adapters (ADR 0120).

    use crate::adapters::registry;
    use crate::permits::regional::RegionalInput;
    use freemapper_adapter_api::permits::{
        FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, Wording,
    };

    const BERLIN_FIXTURES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/permits-berlin/"
    );

    fn berlin() -> &'static dyn RegionAdapter {
        registry().get("berlin").expect("built in")
    }

    /// A sprint map over the box of the live probe at the Viktoriapark, Berlin
    /// (389613,5816190 to 390529,5816909 in EPSG:25833).
    fn viktoriapark() -> (TempDir, ProjectFile) {
        project_in_25833(389_613.0, 5_816_190.0, 390_529.0, 5_816_909.0)
    }

    /// A sprint map over a box in EPSG:25833: min easting, min northing, max easting, max
    /// northing.
    fn project_in_25833(min_e: f64, min_n: f64, max_e: f64, max_n: f64) -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let corner = |e: f64, n: f64| {
            let p = crate::crs::Crs::Utm33
                .inverse(crate::crs::ProjectedPoint {
                    easting: e,
                    northing: n,
                })
                .unwrap();
            [p.lon, p.lat]
        };
        let ring = [
            corner(min_e, min_n),
            corner(max_e, min_n),
            corner(max_e, max_n),
            corner(min_e, max_n),
            corner(min_e, min_n),
        ];
        let coordinates: Vec<String> = ring.iter().map(|[x, y]| format!("[{x},{y}]")).collect();
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            coordinates.join(",")
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Sprint,
            None,
            false,
            date("2026-11-13"),
            None,
        )
        .unwrap();
        (dir, project)
    }

    /// The trimmed answers of the Geoportal Berlin by WFS type; the other Berlin types and the
    /// national services answer empty.
    fn serve_berlin(fetcher: &MapFetcher, project: &ProjectFile) {
        let probe = MapFetcher::default();
        probe.insert_prefix("https://", empty_collection());
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("probe.part");
        let b = map_box(&project.area().unwrap());
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: b.min_lon, y: b.min_lat },
            geo_types::coord! { x: b.max_lon, y: b.max_lat },
        );
        for source in berlin().permit_sources() {
            source.fetch(&probe, &rect, &part).unwrap();
        }
        let by_type = [
            ("alkis_bezirke:bezirksgrenzen", "bezirksgrenzen.geojson"),
            ("gruenanlagen:gruenanlagen", "gruenanlagen.geojson"),
            ("gruenanlagen:spielplaetze", "spielplaetze.geojson"),
            (
                "liegenschaftsplan:liegenschaftsplan",
                "liegenschaftsplan.geojson",
            ),
            ("denkmale:denkmale", "denkmale.geojson"),
            ("schutzgebiete:a_nd", "naturdenkmale.geojson"),
            ("forstverwalt:b_forstverwalt", "forstverwalt.geojson"),
            ("wsg:wsg", "wsg.geojson"),
            // Two biotopes whose protection is certain, one suspected (ADR 0146).
            ("ua_biotoptypen_2024:bc_gesetzschutz_f", "biotope.geojson"),
        ];
        for url in probe.log.borrow().iter() {
            let body = by_type
                .iter()
                .find(|(t, _)| url.contains(&format!("typeNames={t}&")))
                .map(|(_, file)| std::fs::read(format!("{BERLIN_FIXTURES}{file}")).unwrap())
                .unwrap_or_else(empty_collection);
            fetcher.insert(url, body);
        }
        for host in UrlPolicy::NATIONAL_HOSTS {
            fetcher.insert_prefix(&format!("https://{host}/"), empty_collection());
        }
    }

    /// The fixture file the fetcher of [`serve_berlin`] answers for a layer of Berlin's sources;
    /// the other layers answer empty.
    const BERLIN_LAYER_FILES: [(&str, &str); 9] = [
        ("bezirksgrenzen", "bezirksgrenzen.geojson"),
        ("gruenanlagen", "gruenanlagen.geojson"),
        ("spielplaetze", "spielplaetze.geojson"),
        ("liegenschaftsplan", "liegenschaftsplan.geojson"),
        ("denkmale", "denkmale.geojson"),
        ("a-nd", "naturdenkmale.geojson"),
        ("forstverwalt", "forstverwalt.geojson"),
        ("wsg", "wsg.geojson"),
        ("flaechen", "biotope.geojson"),
    ];

    /// The findings of `source` as the adapter parses the fixture files themselves, without
    /// the fetch and the store in between.
    fn fixture_findings(source: &dyn PermitSource) -> Vec<PermitFinding> {
        source
            .info()
            .layers
            .iter()
            .flat_map(|layer| {
                let features: Vec<Value> = BERLIN_LAYER_FILES
                    .iter()
                    .find(|(l, _)| l == layer)
                    .map(|(_, file)| {
                        let text =
                            std::fs::read_to_string(format!("{BERLIN_FIXTURES}{file}")).unwrap();
                        let mut value: Value = serde_json::from_str(&text).unwrap();
                        match value["features"].take() {
                            Value::Array(features) => features,
                            other => panic!("{file}: {other:?}"),
                        }
                    })
                    .unwrap_or_default();
                source.findings(layer, &features)
            })
            .collect()
    }

    /// Berlin's regional inputs as the adapter parses the fixtures, read on `fetched`.
    /// Runs `f` on 2026-11-13, the day the tests below expect a fetch to be dated with.
    fn on_the_day_of_the_fixtures<R>(f: impl FnOnce() -> R) -> R {
        let at = date("2026-11-13").and_hms_opt(12, 0, 0).unwrap();
        clock::with_fixed(at, f)
    }

    fn berlin_from_fixtures(fetched: NaiveDate) -> Vec<RegionalInput> {
        berlin()
            .permit_sources()
            .iter()
            .map(|source| RegionalInput {
                adapter: "berlin".into(),
                source: RegionalSource::from(source.info()),
                findings: SourceInput::Read {
                    items: fixture_findings(source.as_ref()),
                    fetched,
                },
            })
            .collect()
    }

    fn regional_state(inputs: &Inputs) -> Vec<(&str, bool)> {
        inputs
            .regional
            .iter()
            .map(|r| (r.source.key.as_str(), is_read(&r.findings)))
            .collect()
    }

    #[test]
    fn a_map_outside_berlin_asks_no_berlin_service() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", empty_collection());
        let (_root, cache) = cache_with_extract();
        let inputs = fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        // Potsdam lies in Brandenburg alone, whose forest offices are its one regional source.
        assert_eq!(regional_adapters(&inputs), ["brandenburg"]);
        let log = fetcher.log.borrow();
        assert!(!log.is_empty());
        assert!(log.iter().all(|u| !u.contains("berlin.de")), "{log:#?}");
        assert!(!dir.path().join(PERMITS_DIR).join("berlin").exists());
    }

    /// A map area 100 to 300 m west of Berlin's westernmost point lies off Berlin's ground and
    /// does not touch it: no Berlin service is asked, as there is no margin (review finding 4).
    #[test]
    fn a_map_just_outside_berlin_asks_no_berlin_service() {
        let west = geo::CoordsIter::coords_iter(berlin().boundary())
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        let (dir, project) = project_in_25833(
            west.x - 300.0,
            west.y - 100.0,
            west.x - 100.0,
            west.y + 100.0,
        );
        assert!(!on_ground(berlin(), &project.area().unwrap()));
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", empty_collection());
        let (_root, cache) = empty_cache();
        let inputs = fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        assert_eq!(regional_adapters(&inputs), ["brandenburg"]);
        let log = fetcher.log.borrow();
        assert!(!log.is_empty());
        assert!(log.iter().all(|u| !u.contains("berlin.de")), "{log:#?}");

        // 100 m further east the area reaches into Berlin, and Berlin is asked.
        let (_dir, inside) = project_in_25833(
            west.x - 200.0,
            west.y - 100.0,
            west.x + 100.0,
            west.y + 100.0,
        );
        assert!(on_ground(berlin(), &inside.area().unwrap()));
    }

    /// With the national services down and no OSM extract, Berlin's sources alone are enough:
    /// the notes are written, online and offline (review finding 10).
    #[test]
    fn berlin_sources_alone_write_the_notes() {
        let (dir, project) = viktoriapark();
        let fetcher = MapFetcher::default();
        serve_berlin(&fetcher, &project);
        fetcher
            .refusing
            .borrow_mut()
            .extend(UrlPolicy::NATIONAL_HOSTS.map(|h| format!("https://{h}")));
        let (_root, cache) = empty_cache();
        let inputs = fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        assert!(matches!(inputs.admin, SourceInput::Unreachable { .. }));
        assert!(matches!(inputs.protected, SourceInput::Unreachable { .. }));
        assert_eq!(inputs.osm, SourceInput::NotRead);
        assert!(inputs.regional.iter().all(|r| is_read(&r.findings)));
        let today = date("2026-11-13");
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        assert!(dir.path().join(PERMITS_JSON).exists());
        assert!(notes.regional[0].districts.is_some());
        let (offline, _) = fetch(&project, dir.path(), &fetcher, &cache, true);
        assert_eq!(offline.unwrap(), inputs);
    }

    /// A permit source that asks one address and gives nothing.
    struct Asking {
        info: PermitSourceInfo,
        url: &'static str,
    }

    impl PermitSource for Asking {
        fn info(&self) -> &PermitSourceInfo {
            &self.info
        }

        fn fetch(
            &self,
            fetcher: &dyn crate::fetch::Fetcher,
            _bbox: &geo_types::Rect<f64>,
            _part: &Path,
        ) -> Result<Vec<Vec<Value>>, crate::fetch::FetchError> {
            fetcher.get(self.url)?;
            Ok(vec![Vec::new()])
        }

        fn findings(&self, _layer: &str, _features: &[Value]) -> Vec<PermitFinding> {
            Vec::new()
        }
    }

    fn asking(key: &'static str, url: &'static str) -> Box<dyn PermitSource> {
        Box::new(Asking {
            info: PermitSourceInfo {
                key,
                label: Wording {
                    en: "Own",
                    de: "Eigen",
                },
                what: Wording { en: key, de: key },
                credit: "open",
                note: None,
                sampled: false,
                gaps: None,
                layers: &["all"],
                sections: &[PermitSection::Districts],
                offices: None,
            },
            url,
        })
    }

    #[test]
    fn berlin_requests_go_through_the_berlin_policy() {
        // Berlin's own sources are read, though their host is no national one: they are asked
        // behind Berlin's hosts.
        let (dir, project) = viktoriapark();
        let fetcher = MapFetcher::default();
        serve_berlin(&fetcher, &project);
        let (_root, cache) = empty_cache();
        let inputs = fetch(&project, dir.path(), &fetcher, &cache, false)
            .0
            .unwrap();
        assert_eq!(
            regional_state(&inputs),
            [
                ("bezirke", true),
                ("gruenanlagen", true),
                ("liegenschaftsplan", true),
                ("denkmale", true),
                ("schutzgebiete", true),
                ("forstverwalt", true),
                ("wsg", true),
                ("biotope", true),
            ]
        );
        let policy = berlin().policy().unwrap();
        let log = fetcher.log.borrow();
        let berlin_urls: Vec<&String> = log.iter().filter(|u| u.contains("berlin.de")).collect();
        // Eleven layers, and the two of the biotopes (ADR 0146).
        assert_eq!(berlin_urls.len(), 13, "{berlin_urls:#?}");
        for url in &berlin_urls {
            assert!(
                url.starts_with("https://gdi.berlin.de/services/wfs/"),
                "{url}"
            );
            assert!(policy.check_url(url).is_ok(), "{url}");
            assert!(UrlPolicy::national().check_url(url).is_err(), "{url}");
        }
        drop(log);

        // A source of an adapter is held to that adapter's hosts: a request off them is not
        // sent, and the national hosts do not count for it.
        let (dir, project) = self::project();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", empty_collection());
        let registry = crate::adapters::test_support::square_with_permits(
            &["own.example"],
            vec![
                asking("own", "https://own.example/wfs"),
                asking("other", "https://other.example/wfs"),
                asking("national", "https://geodienste.bfn.de/ogc/wfs/schutzgebiet"),
            ],
        );
        let (_root, cache) = empty_cache();
        let inputs = fetch_inputs_in(
            &registry,
            &project,
            dir.path(),
            &fetcher,
            &cache,
            false,
            &mut |_| {},
        )
        .unwrap();
        let states: Vec<(&str, &str)> = inputs
            .regional
            .iter()
            .map(|r| {
                let state = match &r.findings {
                    SourceInput::Read { .. } => "read",
                    SourceInput::Unreachable { .. } => "refused",
                    other => panic!("{other:?}"),
                };
                (r.source.key.as_str(), state)
            })
            .collect();
        assert_eq!(
            states,
            [
                ("own", "read"),
                ("other", "refused"),
                ("national", "refused")
            ]
        );
        let log = fetcher.log.borrow();
        assert!(log.iter().any(|u| u == "https://own.example/wfs"));
        assert!(!log.iter().any(|u| u.contains("other.example")), "{log:#?}");
        assert!(
            !log.iter()
                .any(|u| u == "https://geodienste.bfn.de/ogc/wfs/schutzgebiet"),
            "{log:#?}"
        );
    }

    /// A permit source that gives one list more than its layers.
    struct OneListTooMany(PermitSourceInfo);

    impl PermitSource for OneListTooMany {
        fn info(&self) -> &PermitSourceInfo {
            &self.0
        }

        fn fetch(
            &self,
            _fetcher: &dyn crate::fetch::Fetcher,
            _bbox: &geo_types::Rect<f64>,
            _part: &Path,
        ) -> Result<Vec<Vec<Value>>, crate::fetch::FetchError> {
            Ok(vec![Vec::new(), Vec::new()])
        }

        fn findings(&self, _layer: &str, _features: &[Value]) -> Vec<PermitFinding> {
            Vec::new()
        }
    }

    /// A source left out of the notes is a warning line, whatever the reason: also one whose
    /// answer does not fit its layers.
    #[test]
    fn a_source_with_the_wrong_number_of_layers_is_a_warning() {
        let (dir, project) = self::project();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", empty_collection());
        let registry = crate::adapters::test_support::square_with_permits(
            &["own.example"],
            vec![Box::new(OneListTooMany(
                asking("own", "https://own.example/wfs").info().clone(),
            ))],
        );
        let (_root, cache) = empty_cache();
        let mut lines = Vec::new();
        let inputs = fetch_inputs_in(
            &registry,
            &project,
            dir.path(),
            &fetcher,
            &cache,
            false,
            &mut |note| lines.push((note.id().to_string(), note.to_string())),
        )
        .unwrap();
        assert!(matches!(
            inputs.regional[0].findings,
            SourceInput::Unreachable { .. }
        ));
        let warnings: Vec<&str> = lines
            .iter()
            .filter(|(id, _)| id == "warning-permits-source-unreachable")
            .map(|(_, text)| text.as_str())
            .collect();
        assert_eq!(warnings.len(), 1, "{lines:?}");
        assert!(
            warnings[0].contains("2 layers instead of 1"),
            "{}",
            warnings[0]
        );
    }

    #[test]
    fn a_down_berlin_service_keeps_the_rest() {
        let (dir, project) = viktoriapark();
        let fetcher = MapFetcher::default();
        serve_berlin(&fetcher, &project);
        fetcher
            .refusing
            .borrow_mut()
            .push("https://gdi.berlin.de/services/wfs/denkmale".to_string());
        let (_root, cache) = empty_cache();
        let (inputs, ids) = fetch(&project, dir.path(), &fetcher, &cache, false);
        let inputs = inputs.unwrap();
        assert_eq!(
            regional_state(&inputs),
            [
                ("bezirke", true),
                ("gruenanlagen", true),
                ("liegenschaftsplan", true),
                ("denkmale", false),
                ("schutzgebiete", true),
                ("forstverwalt", true),
                ("wsg", true),
                ("biotope", true),
            ]
        );
        assert!(is_read(&inputs.admin) && is_read(&inputs.protected));
        assert_eq!(
            ids.iter()
                .filter(|id| **id == "warning-permits-source-unreachable")
                .count(),
            1,
            "{ids:?}"
        );
        let asked = fetcher
            .log
            .borrow()
            .iter()
            .filter(|u| u.contains("/wfs/denkmale"))
            .count();
        assert_eq!(asked, 1);
        let notes = write_permit_notes(dir.path(), &project, &inputs, date("2026-11-13")).unwrap();
        let part = &notes.regional[0];
        assert!(part.monuments.is_none(), "the monuments section drops");
        assert!(part.districts.is_some() && part.owners.is_some());
        assert_eq!(part.sources[3].status.state, "unreachable");
        // The Bezirk is still known, so its offices are named.
        assert!(
            notes
                .hints
                .iter()
                .any(|h| h.key == crate::permits::notes::hint_key::DISTRICT_OFFICE)
        );
        let stored = dir.path().join(PERMITS_DIR).join("berlin");
        assert!(stored.join("bezirke-bezirksgrenzen.geojson").exists());
        assert!(!stored.join("denkmale-denkmale.geojson").exists());
        let (offline, _) = fetch(&project, dir.path(), &fetcher, &cache, true);
        assert_eq!(offline.unwrap(), inputs);
    }

    /// The progress and warning lines name a source of an adapter in the language of the run
    /// (review finding 7).
    #[test]
    fn regional_sources_are_named_in_the_language_of_the_run() {
        let (dir, project) = viktoriapark();
        let fetcher = MapFetcher::default();
        serve_berlin(&fetcher, &project);
        fetcher
            .refusing
            .borrow_mut()
            .push("https://gdi.berlin.de/services/wfs/denkmale".to_string());
        let (_root, cache) = empty_cache();
        let mut notes: Vec<Note> = Vec::new();
        fetch_inputs(&project, dir.path(), &fetcher, &cache, false, &mut |n| {
            notes.push(n)
        })
        .unwrap();
        let de = crate::note::NOTES.parse_lang_arg("de").unwrap();
        let german: Vec<String> = notes
            .iter()
            .map(|n| n.text(&de, &|e, _| e.to_string()))
            .collect();
        assert!(
            german
                .iter()
                .any(|l| l.contains("Geoportal Berlin: Bezirksgrenzen (ALKIS Berlin)")),
            "{german:#?}"
        );
        assert!(
            german.iter().any(|l| l.starts_with("Warnung: ")
                && l.contains("Geoportal Berlin: Denkmale (Denkmalkarte)")),
            "{german:#?}"
        );
        assert!(
            !german.iter().any(|l| l.contains("Bezirk borders")),
            "{german:#?}"
        );
        let english: Vec<String> = notes.iter().map(ToString::to_string).collect();
        assert!(
            english
                .iter()
                .any(|l| l.contains("Geoportal Berlin: Bezirk borders (ALKIS Berlin)")),
            "{english:#?}"
        );
    }

    #[test]
    fn offline_berlin_notes_match_online() {
        on_the_day_of_the_fixtures(|| {
            let (dir, project) = viktoriapark();
            let fetcher = MapFetcher::default();
            serve_berlin(&fetcher, &project);
            let (_root, cache) = empty_cache();
            let online = fetch(&project, dir.path(), &fetcher, &cache, false)
                .0
                .unwrap();
            let today = date("2026-11-13");
            // The notes as the adapter's own parse of the served files gives them, not read back
            // from the store: the fetch and the store must not change a finding.
            let direct = Inputs {
                regional: berlin_from_fixtures(today),
                ..online.clone()
            };
            assert_eq!(online.regional, direct.regional);
            let notes = write_permit_notes(dir.path(), &project, &direct, today).unwrap();
            let part = &notes.regional[0];
            assert_eq!(part.adapter, "berlin");
            let districts: Vec<&str> = part
                .districts
                .as_ref()
                .unwrap()
                .iter()
                .map(|s| s.item.name.as_str())
                .collect();
            assert_eq!(districts[0], "Friedrichshain-Kreuzberg", "{districts:?}");
            assert!(districts.contains(&"Tempelhof-Schöneberg"), "{districts:?}");
            let owners: Vec<Option<&str>> = part
                .owners
                .as_ref()
                .unwrap()
                .iter()
                .map(|s| s.item.owner.as_deref())
                .collect();
            assert_eq!(
                owners,
                [Some("Land Berlin"), Some("Bundesrepublik Deutschland")]
            );
            let monuments = part.monuments.as_ref().unwrap();
            assert!(monuments.total >= 40, "{}", monuments.total);
            assert!(
                monuments
                    .groups
                    .iter()
                    .any(|g| g.kind == "Gartendenkmal" && g.links.len() == 1)
            );
            let objects = part.protected_objects.as_ref().unwrap();
            assert!(!objects.is_empty());
            let green = part.green_spaces.as_ref().unwrap();
            assert!(green.entries.iter().any(|s| s.item.name == "Viktoriapark"));
            assert!(green.playgrounds >= 3, "{}", green.playgrounds);
            assert_eq!(
                green.playgrounds, 4,
                "every playground of the fixture is on the map"
            );
            let keys: Vec<&str> = notes.hints.iter().map(|h| h.key.as_str()).collect();
            assert!(!keys.contains(&crate::permits::notes::hint_key::CITY_STATE));

            let calls = fetcher.calls.get();
            let offline = fetch(&project, dir.path(), &fetcher, &cache, true)
                .0
                .unwrap();
            assert_eq!(fetcher.calls.get(), calls, "offline asks no server");
            assert_eq!(offline, online);
            assert_eq!(
                write_permit_notes(dir.path(), &project, &offline, today).unwrap(),
                notes
            );

            // A record of step 1 has no regional part; it still reads, without Berlin.
            let sources = dir.path().join(PERMITS_DIR).join("sources.json");
            let mut record: Value =
                serde_json::from_str(&std::fs::read_to_string(&sources).unwrap()).unwrap();
            assert!(record["regional"].is_array());
            record.as_object_mut().unwrap().remove("regional");
            std::fs::write(&sources, serde_json::to_vec(&record).unwrap()).unwrap();
            let old = fetch(&project, dir.path(), &fetcher, &cache, true)
                .0
                .unwrap();
            assert!(old.regional.is_empty());
            assert_eq!(old.admin, online.admin);
        });
    }

    /// The findings the engine reads back from the store, online and offline, are the ones the
    /// adapter parses from the same fixture files itself (review finding 11).
    #[test]
    fn stored_berlin_layers_parse_as_the_adapter_parses_them() {
        on_the_day_of_the_fixtures(|| {
            let (dir, project) = viktoriapark();
            let fetcher = MapFetcher::default();
            serve_berlin(&fetcher, &project);
            let (_root, cache) = empty_cache();
            let inputs = fetch(&project, dir.path(), &fetcher, &cache, false)
                .0
                .unwrap();
            let offline = fetch(&project, dir.path(), &fetcher, &cache, true)
                .0
                .unwrap();
            let expected = berlin_from_fixtures(date("2026-11-13"));
            assert_eq!(inputs.regional.len(), expected.len());
            for ((online, offline), expected) in
                inputs.regional.iter().zip(&offline.regional).zip(&expected)
            {
                assert_eq!(online.source.key, expected.source.key);
                let SourceInput::Read { items, .. } = &online.findings else {
                    panic!("{:?}", online.findings);
                };
                assert!(!items.is_empty(), "{}", online.source.key);
                assert_eq!(online, expected, "{}", expected.source.key);
                assert_eq!(offline, expected, "{}", expected.source.key);
            }
            let bezirke: &RegionalInput = &inputs.regional[0];
            let SourceInput::Read { items, .. } = &bezirke.findings else {
                panic!("{:?}", bezirke.findings);
            };
            assert!(
                items
                    .iter()
                    .all(|f| matches!(f.kind, FindingKind::District { .. }))
            );
            assert_eq!(items.len(), 2);
        });
    }
}

/// The permit notes of a map area in Poland (ADR 0175): the GDOŚ and the PRG answer, the German
/// national sources are not asked.
#[cfg(test)]
mod poland {
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::permits::store::write_permit_notes;
    use crate::project::{MapKind, init_project};
    use tempfile::TempDir;

    const FIXTURES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../adapters/pl/tests/fixtures/permits/"
    );

    /// A map area of about 700 × 550 m in Warsaw: min lon, min lat, max lon, max lat.
    const AREA: [f64; 4] = [20.995, 52.195, 21.005, 52.200];

    fn project() -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Sprint,
            None,
            false,
            "2026-11-22".parse().unwrap(),
            None,
        )
        .unwrap();
        (dir, project)
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{FIXTURES}{name}")).unwrap()
    }

    /// A national park that covers the map area, a landscape park and nothing else.
    fn gdos_answer(url: &str) -> Vec<u8> {
        let park = |name: &str| {
            format!(
                r#"{{"type":"FeatureCollection","features":[{{"type":"Feature","properties":{{"nazwa":"{name}"}},"geometry":{{"type":"MultiPolygon","coordinates":[[[[20.9,52.1],[21.1,52.1],[21.1,52.3],[20.9,52.3],[20.9,52.1]]]]}}}}]}}"#
            )
            .into_bytes()
        };
        if url.contains("typeNames=GDOS:ParkiNarodowe&") {
            park("Kampinoski Park Narodowy")
        } else if url.contains("typeNames=GDOS:ParkiKrajobrazowe&") {
            park("Mazowiecki Park Krajobrazowy - otulina")
        } else {
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec()
        }
    }

    /// Serves the GDOŚ and the PRG as the sources ask for them, learned from a probe that
    /// answers everything empty.
    fn serve(fetcher: &MapFetcher) {
        let probe = MapFetcher::default();
        probe.insert_prefix(
            "https://sdi.gdos.gov.pl/",
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
        probe.insert_prefix(
            "https://usluga.zabytek.gov.pl/",
            br#"<?xml version="1.0"?><FeatureCollection/>"#.to_vec(),
        );
        // A district found makes the PRG ask for its directorate too.
        probe.insert_prefix(
            "https://mapy.geoportal.gov.pl/",
            fixture("prg-nadlesnictwa.xml"),
        );
        let registry = crate::adapters::registry();
        let polska = registry.get("polska").unwrap();
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: AREA[0], y: AREA[1] },
            geo_types::coord! { x: AREA[2], y: AREA[3] },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("probe.part");
        for source in polska.permit_sources() {
            let _ = source.fetch(&probe, &rect, &part);
        }
        for url in probe.log.borrow().iter() {
            let body = if url.starts_with("https://sdi.gdos.gov.pl/") {
                gdos_answer(url)
            } else if url.starts_with("https://usluga.zabytek.gov.pl/INSPIRE_WFS_MHD/") {
                fixture("nid-pomniki-empty.json")
            } else if url.starts_with("https://usluga.zabytek.gov.pl/") {
                br#"<?xml version="1.0"?><FeatureCollection/>"#.to_vec()
            } else if url.contains("U06_Nadlesnictwo") {
                fixture("prg-nadlesnictwa.xml")
            } else {
                fixture("prg-rdlp.xml")
            };
            fetcher.insert(url, body);
        }
    }

    fn fetch(
        project: &ProjectFile,
        dir: &Path,
        fetcher: &dyn Fetcher,
        offline: bool,
    ) -> Result<Inputs, PermitsError> {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        fetch_inputs(project, dir, fetcher, &cache, offline, &mut |_: Note| {})
    }

    #[test]
    fn a_polish_map_area_is_asked_without_vg250_and_the_bfn() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve(&fetcher);
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        assert!(!online.national);
        assert_eq!(online.admin, SourceInput::NotRead);
        assert_eq!(online.protected, SourceInput::NotRead);
        // No German service was asked, and the extract of the voivodeship is not cached.
        let asked = fetcher.log.borrow().clone();
        assert!(!asked.is_empty());
        assert!(
            asked
                .iter()
                .all(|u| u.starts_with("https://sdi.gdos.gov.pl/")
                    || u.starts_with("https://mapy.geoportal.gov.pl/")
                    || u.starts_with("https://usluga.zabytek.gov.pl/")),
            "{asked:?}"
        );
        assert_eq!(online.osm, SourceInput::NotRead);
        assert_eq!(
            online
                .regional
                .iter()
                .map(|r| (r.adapter.as_str(), r.source.key.as_str()))
                .collect::<Vec<_>>(),
            [
                ("polska", "gdos"),
                ("polska", "prg"),
                ("polska", "prg-granice"),
                ("polska", "nid-zabytki"),
                ("polska", "nid-archeologia"),
                ("polska", "nid-pomniki")
            ]
        );
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        assert_eq!(notes.sources.len(), 1);
        assert_eq!(notes.sources[0].id, "osm");
        let part = &notes.regional[0];
        assert_eq!(part.adapter, "polska");
        let kinds: Vec<_> = part
            .protected_objects
            .as_ref()
            .unwrap()
            .iter()
            .map(|o| (o.kind, o.name.as_deref()))
            .collect();
        assert_eq!(
            kinds,
            [
                (
                    freemapper_adapters_pl::kinds::NATIONAL_PARK,
                    Some("Kampinoski Park Narodowy")
                ),
                (
                    freemapper_adapters_pl::kinds::PARK_BUFFER_ZONE,
                    Some("Mazowiecki Park Krajobrazowy - otulina")
                ),
            ]
        );
        // The forest district of the sample covers the whole map area; OSM could not be read, so
        // the notes rather name the forest office.
        let units = part.forest_units.as_ref().unwrap();
        assert_eq!(units[0].item.office, "Nadleśnictwo Chojnów");
        assert_eq!(
            units[0].item.administration,
            "Regionalna Dyrekcja Lasów Państwowych w Warszawie"
        );
        // No gmina answers for the sample around Warsaw: the section is there and says so.
        assert_eq!(part.admin_units, Some(Vec::new()));
        let stored = std::fs::read_to_string(dir.path().join("permits.json")).unwrap();
        assert!(
            !stored.contains("vg250") && !stored.contains("bfn"),
            "{stored}"
        );

        // Offline, the stored inputs give the same notes.
        let offline = fetch(&project, dir.path(), &MapFetcher::default(), true).unwrap();
        assert!(!offline.national);
        assert_eq!(offline.regional, online.regional);
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }

    /// The record says that the German sources were not asked, so a later offline run does not
    /// list them as missing.
    #[test]
    fn offline_data_of_another_polish_area_name_only_osm_as_missing() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve(&fetcher);
        fetch(&project, dir.path(), &fetcher, false).unwrap();
        // Another map area in Poland: the stored inputs are for the first.
        let other = {
            let (dir2, project2) = {
                let dir2 = tempfile::tempdir().unwrap();
                let area = MapArea::from_geojson(
                    r#"{"type":"Polygon","coordinates":[[[19.45,51.76],[19.46,51.76],[19.46,51.766],[19.45,51.766],[19.45,51.76]]]}"#,
                )
                .unwrap();
                let p = init_project(
                    dir2.path(),
                    &area,
                    MapKind::Sprint,
                    None,
                    false,
                    "2026-11-22".parse().unwrap(),
                    None,
                )
                .unwrap();
                (dir2, p)
            };
            copy_permits(dir.path(), dir2.path());
            fetch(&project2, dir2.path(), &MapFetcher::default(), true)
        };
        let Err(PermitsError::NothingRead { missing }) = other else {
            panic!("stored for another map area: {other:?}");
        };
        assert_eq!(
            missing
                .iter()
                .map(|m| m.source.as_str())
                .collect::<Vec<_>>(),
            ["osm"]
        );
    }

    fn ask_in(registry: &Registry, project: &ProjectFile, dir: &Path) -> PermitsError {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetch_inputs_in(
            registry,
            project,
            dir,
            &fetcher,
            &cache,
            true,
            &mut |_: Note| {},
        )
        .expect_err("nothing is stored")
    }

    fn not_for_region(error: &PermitsError) -> bool {
        matches!(
            error,
            PermitsError::Project(ProjectError::PermitsNotForRegion)
        )
    }

    /// Both sides of the refusal: no source of a region adapter is only a reason to refuse a
    /// map outside Germany (ADR 0175).
    #[test]
    fn a_map_outside_germany_needs_a_region_with_permit_sources() {
        let (dir, project) = project();
        // Poland with the adapters: asked, so nothing is refused for its region.
        assert!(!not_for_region(&ask_in(
            crate::adapters::registry(),
            &project,
            dir.path()
        )));
        // Poland without any adapter: refused.
        assert!(not_for_region(&ask_in(
            &Registry::new(),
            &project,
            dir.path()
        )));
    }

    /// The permit sources must belong to a region whose ground the map area touches: German
    /// states with permit sources of their own are no reason to take a map in Warsaw.
    #[test]
    fn permit_sources_of_regions_far_away_do_not_serve_a_map_outside_germany() {
        let (dir, project) = project();
        let mut german = Registry::new();
        freemapper_adapters_de::states::register_with_hosts(
            &mut german,
            &crate::adapters::ExtraHosts::new(),
        )
        .unwrap();
        assert!(
            german.adapters().any(|a| !a.permit_sources().is_empty()),
            "the test needs a German state with permit sources"
        );
        assert!(not_for_region(&ask_in(&german, &project, dir.path())));
    }

    fn copy_permits(from: &Path, to: &Path) {
        fn copy(from: &Path, to: &Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap().flatten() {
                let target = to.join(entry.file_name());
                if entry.path().is_dir() {
                    copy(&entry.path(), &target);
                } else {
                    std::fs::copy(entry.path(), target).unwrap();
                }
            }
        }
        copy(&from.join(PERMITS_DIR), &to.join(PERMITS_DIR));
    }

    #[test]
    fn a_service_that_is_down_leaves_that_source_unreachable() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve(&fetcher);
        // The GDOŚ is down: its layers answer a server error. The PRG is still read.
        let gdos: Vec<String> = fetcher
            .responses
            .borrow()
            .keys()
            .filter(|u| u.starts_with("https://sdi.gdos.gov.pl/"))
            .cloned()
            .collect();
        assert!(!gdos.is_empty());
        fetcher.failing.borrow_mut().extend(gdos);
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let state = |key: &str| {
            let r = inputs
                .regional
                .iter()
                .find(|r| r.source.key == key)
                .unwrap();
            matches!(r.findings, SourceInput::Read { .. })
        };
        assert!(!state("gdos") && state("prg"));
    }

    /// A map area of about 300 × 200 m in Słubice: min lon, min lat, max lon, max lat.
    const SLUBICE: [f64; 4] = [14.558, 52.349, 14.562, 52.351];

    const BASE: &str = "https://mapy.geoportal.gov.pl/wss/service/PZGIK/PRG/WFS/AdministrativeBoundaries?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ms:";

    fn project_at(area: [f64; 4]) -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = area;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Sprint,
            None,
            false,
            "2026-11-22".parse().unwrap(),
            None,
        )
        .unwrap();
        (dir, project)
    }

    /// Serves the units of the PRG for Słubice; the GDOŚ and the forest districts answer empty.
    /// `failing` makes the layer of units with that type name answer a server error.
    fn serve_slubice(fetcher: &MapFetcher, failing: Option<&str>) {
        let empty_gdos = br#"{"type":"FeatureCollection","features":[]}"#.to_vec();
        let empty_xml = fixture("prg-gminy-slubice.xml");
        let empty_xml = String::from_utf8(empty_xml).unwrap();
        let empty_xml = empty_xml.split("<wfs:member>").next().unwrap().to_string()
            + "</wfs:FeatureCollection>";
        let probe = MapFetcher::default();
        probe.insert_prefix("https://sdi.gdos.gov.pl/", empty_gdos.clone());
        probe.insert_prefix(
            "https://usluga.zabytek.gov.pl/",
            br#"<?xml version="1.0"?><FeatureCollection/>"#.to_vec(),
        );
        probe.insert_prefix(&format!("{BASE}U06"), empty_xml.clone().into_bytes());
        probe.insert_prefix(&format!("{BASE}A03"), fixture("prg-gminy-slubice.xml"));
        probe.insert_prefix(&format!("{BASE}A02"), fixture("prg-powiaty-slubice.xml"));
        probe.insert_prefix(&format!("{BASE}A01"), fixture("prg-woj-slubice.xml"));
        let registry = crate::adapters::registry();
        let polska = registry.get("polska").unwrap();
        let [w, s, e, n] = SLUBICE;
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: w, y: s },
            geo_types::coord! { x: e, y: n },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("probe.part");
        for source in polska.permit_sources() {
            let _ = source.fetch(&probe, &rect, &part);
        }
        for url in probe.log.borrow().iter() {
            let body = if url.starts_with("https://sdi.gdos.gov.pl/") {
                empty_gdos.clone()
            } else if url.starts_with("https://usluga.zabytek.gov.pl/INSPIRE_WFS_MHD/") {
                fixture("nid-pomniki-empty.json")
            } else if url.starts_with("https://usluga.zabytek.gov.pl/") {
                br#"<?xml version="1.0"?><FeatureCollection/>"#.to_vec()
            } else if url.starts_with(&format!("{BASE}U06")) {
                empty_xml.clone().into_bytes()
            } else if url.starts_with(&format!("{BASE}A03")) {
                fixture("prg-gminy-slubice.xml")
            } else if url.starts_with(&format!("{BASE}A02")) {
                fixture("prg-powiaty-slubice.xml")
            } else {
                fixture("prg-woj-slubice.xml")
            };
            if failing.is_some_and(|f| url.starts_with(&format!("{BASE}{f}"))) {
                fetcher.failing.borrow_mut().push(url.clone());
            }
            fetcher.insert(url, body);
        }
    }

    #[test]
    fn the_notes_of_a_map_area_in_slubice_name_voivodeship_powiat_and_gmina() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let units: Vec<(&str, &str, f64)> = notes.regional[0]
            .admin_units
            .as_ref()
            .unwrap()
            .iter()
            .map(|s| (s.item.name.as_str(), s.item.code.as_str(), s.percent))
            .collect();
        assert_eq!(
            units,
            [
                ("województwo lubuskie", "08", 100.0),
                ("powiat słubicki", "0805", 100.0),
                ("gmina miejsko-wiejska Słubice", "0805053", 100.0),
            ]
        );
        let stored = std::fs::read_to_string(dir.path().join("permits.json")).unwrap();
        assert!(stored.contains("\"admin_units\""), "{stored}");

        // Offline, the stored answers give the same notes without asking a server.
        let silent = MapFetcher::default();
        let offline = fetch(&project, dir.path(), &silent, true).unwrap();
        assert!(silent.log.borrow().is_empty());
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }

    /// The units are one source: when its service is down, the other sources of the notes stay
    /// and the section is left out.
    #[test]
    fn a_failing_register_of_units_is_a_warning_not_a_failure() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, Some("A02"));
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let read = |key: &str| {
            let r = inputs
                .regional
                .iter()
                .find(|r| r.source.key == key)
                .unwrap();
            matches!(r.findings, SourceInput::Read { .. })
        };
        assert!(read("gdos") && read("prg") && !read("prg-granice"));
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        assert_eq!(notes.regional[0].admin_units, None);
        assert!(notes.regional[0].protected_objects.is_some());
    }

    /// The URLs the register of immovable monuments was asked at in `fetcher`.
    fn nid_urls(fetcher: &MapFetcher) -> Vec<String> {
        urls_of(fetcher, "https://usluga.zabytek.gov.pl/INSPIRE_IMD/")
    }

    /// The URLs the register of archaeological monuments was asked at in `fetcher`.
    fn archaeology_urls(fetcher: &MapFetcher) -> Vec<String> {
        urls_of(fetcher, "https://usluga.zabytek.gov.pl/INSPIRE_AMD/")
    }

    fn urls_of(fetcher: &MapFetcher, prefix: &str) -> Vec<String> {
        fetcher
            .responses
            .borrow()
            .keys()
            .filter(|u| u.starts_with(prefix))
            .cloned()
            .collect()
    }

    #[test]
    fn the_archaeological_register_is_counted_by_name_and_read_again_offline() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        let urls = archaeology_urls(&fetcher);
        assert_eq!(urls.len(), 1, "{urls:?}");
        fetcher.insert(&urls[0], fixture("nid-archeologia-biskupin.xml"));
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let register = notes.regional[0].register_archaeology.as_ref().unwrap();
        // Nine entries, one of them twice: eight sites, "Biskupin" twice.
        assert_eq!(register.total, 8);
        assert_eq!(register.left, 0);
        assert_eq!(register.names[0].name, "Biskupin");
        assert_eq!(register.names[0].count, 2);
        assert_eq!(register.names.len(), 7);
        // The immovable register was empty: its section says so and its hint stays away.
        assert_eq!(
            notes.regional[0].register_monuments.as_ref().unwrap().total,
            0
        );
        let hints: Vec<_> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert!(hints.contains(&"permits-hint-archaeology-register-pl"));
        assert!(!hints.contains(&"permits-hint-monument-register-pl"));

        let silent = MapFetcher::default();
        let offline = fetch(&project, dir.path(), &silent, true).unwrap();
        assert!(silent.log.borrow().is_empty());
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }

    #[test]
    fn the_two_registers_do_not_mix_their_counts_or_hints() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        fetcher.insert(&nid_urls(&fetcher)[0], fixture("nid-krakow.xml"));
        let today = "2026-11-22".parse().unwrap();
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        let part = &notes.regional[0];
        assert_eq!(part.register_monuments.as_ref().unwrap().total, 8);
        assert_eq!(part.register_archaeology.as_ref().unwrap().total, 0);
        let hints: Vec<_> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert!(hints.contains(&"permits-hint-monument-register-pl"));
        assert!(!hints.contains(&"permits-hint-archaeology-register-pl"));
    }

    #[test]
    fn a_failing_archaeological_register_is_left_out_and_the_rest_stays() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        fetcher
            .failing
            .borrow_mut()
            .extend(archaeology_urls(&fetcher));
        let today = "2026-11-22".parse().unwrap();
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        assert_eq!(notes.regional[0].register_archaeology, None);
        assert!(notes.regional[0].register_monuments.is_some());
        assert!(notes.regional[0].protected_objects.is_some());
    }

    #[test]
    fn the_monument_register_is_counted_by_name_and_read_again_offline() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        let urls = nid_urls(&fetcher);
        assert_eq!(urls.len(), 1, "{urls:?}");
        fetcher.insert(&urls[0], fixture("nid-krakow.xml"));
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let register = notes.regional[0].register_monuments.as_ref().unwrap();
        // Nine entries, one of them twice: eight monuments, "działka" twice.
        assert_eq!(register.total, 8);
        assert_eq!(register.left, 0);
        assert_eq!(register.names[0].name, "działka");
        assert_eq!(register.names[0].count, 2);
        assert_eq!(register.names.len(), 7);
        assert!(
            notes
                .hints
                .iter()
                .any(|h| h.key == "permits-hint-monument-register-pl")
        );

        let silent = MapFetcher::default();
        let offline = fetch(&project, dir.path(), &silent, true).unwrap();
        assert!(silent.log.borrow().is_empty());
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }

    #[test]
    fn an_empty_monument_register_says_so_and_a_failing_one_is_left_out() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        let today = "2026-11-22".parse().unwrap();
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        assert_eq!(
            notes.regional[0].register_monuments.as_ref().unwrap().total,
            0
        );
        assert!(
            !notes
                .hints
                .iter()
                .any(|h| h.key == "permits-hint-monument-register-pl")
        );

        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        fetcher.failing.borrow_mut().extend(nid_urls(&fetcher));
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        assert_eq!(notes.regional[0].register_monuments, None);
        assert!(notes.regional[0].protected_objects.is_some());
    }

    #[test]
    fn the_register_names_are_capped_and_the_rest_is_counted() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        let urls = nid_urls(&fetcher);
        let entries: String = (0..25)
            .map(|i| {
                format!(
                    r#"<gml:featureMember><Layer Name="Immovable_Monuments"><Attribute Name="INSPIREID">id{i}</Attribute><Attribute Name="SITENAME">name{i:02}</Attribute></Layer></gml:featureMember>"#
                )
            })
            .collect();
        let body = format!(
            r#"<?xml version="1.0"?><FeatureCollection xmlns:gml="http://www.opengis.net/gml">{entries}</FeatureCollection>"#
        );
        fetcher.insert(&urls[0], body.into_bytes());
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        let register = notes.regional[0].register_monuments.as_ref().unwrap();
        assert_eq!(register.total, 25);
        assert_eq!(register.names.len(), 10);
        assert_eq!(register.left, 15);
    }
    /// The URLs the monuments of history were asked at in `fetcher`.
    fn history_urls(fetcher: &MapFetcher) -> Vec<String> {
        urls_of(fetcher, "https://usluga.zabytek.gov.pl/INSPIRE_WFS_MHD/")
    }

    fn history_names(register: &crate::permits::regional::RegisterMonuments) -> Vec<(&str, usize)> {
        register
            .names
            .iter()
            .map(|n| (n.name.as_str(), n.count))
            .collect()
    }

    #[test]
    fn a_monument_of_history_outside_the_map_is_counted_in_the_rectangle_only() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        let urls = history_urls(&fetcher);
        assert_eq!(urls.len(), 1, "{urls:?}");
        assert!(urls[0].contains("&BBOX=507"), "{}", urls[0]);
        // The fixture is the Kopiec Kościuszki in Kraków, two parts of one monument.
        fetcher.insert(&urls[0], fixture("nid-pomniki-krakow.json"));
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let history = notes.regional[0].register_history.as_ref().unwrap();
        assert_eq!(history.in_area.total, 0);
        assert_eq!(history.nearby.total, 1);
        assert_eq!(
            history_names(&history.nearby),
            [("Kraków - Kopiec Kościuszki z otoczeniem", 1)]
        );
        assert_eq!(history.nearby.left, 0);
        assert!(
            notes
                .hints
                .iter()
                .any(|h| h.key == "permits-hint-history-register-pl")
        );
        // The other registers are untouched.
        assert_eq!(
            notes.regional[0]
                .register_archaeology
                .as_ref()
                .unwrap()
                .total,
            0
        );

        let silent = MapFetcher::default();
        let offline = fetch(&project, dir.path(), &silent, true).unwrap();
        assert!(silent.log.borrow().is_empty());
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }

    #[test]
    fn a_monument_of_history_on_the_map_is_counted_in_the_area() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        // The centre of the map area in EPSG:2180 (easting first) and a point in Kraków; the
        // monument "a" has a part in each place and counts once, in the area.
        let part = |id: &str, name: &str, east: f64, north: f64| {
            format!(
                r#"{{"type": "Feature", "properties": {{"INSPIREID": "{id}", "SITENAME": "{name}"}}, "geometry": {{"type": "Point", "coordinates": [{east}, {north}]}}}}"#
            )
        };
        let body = format!(
            r#"{{"type": "FeatureCollection", "features": [{}, {}, {}]}}"#,
            part("a", "Słubice - Test", 197742.0, 507507.39),
            part("a", "Słubice - Test", 563837.9, 243217.5),
            part("b", "Kraków - Test", 563837.9, 243217.5),
        );
        fetcher.insert(&history_urls(&fetcher)[0], body.into_bytes());
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        let history = notes.regional[0].register_history.as_ref().unwrap();
        assert_eq!(history_names(&history.in_area), [("Słubice - Test", 1)]);
        assert_eq!(history.in_area.total, 1);
        assert_eq!(history_names(&history.nearby), [("Kraków - Test", 1)]);
        assert_eq!(history.nearby.total, 1);
    }

    #[test]
    fn no_monument_of_history_says_so_and_a_failing_source_is_left_out() {
        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-22".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        let history = notes.regional[0].register_history.as_ref().unwrap();
        assert_eq!((history.in_area.total, history.nearby.total), (0, 0));
        assert!(
            !notes
                .hints
                .iter()
                .any(|h| h.key == "permits-hint-history-register-pl")
        );

        let (dir, project) = project_at(SLUBICE);
        let fetcher = MapFetcher::default();
        serve_slubice(&fetcher, None);
        fetcher.failing.borrow_mut().extend(history_urls(&fetcher));
        let inputs = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let notes = write_permit_notes(dir.path(), &project, &inputs, today).unwrap();
        assert_eq!(notes.regional[0].register_history, None);
        assert!(notes.regional[0].register_monuments.is_some());
        assert!(notes.regional[0].protected_objects.is_some());
    }
}

/// The permit notes of a map area in Czechia (ADR 0201): the AOPK, RÚIAN and the NPÚ answer, the
/// German national sources are not asked, and the notes carry the Czech hints.
#[cfg(test)]
mod czechia {
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::permits::store::write_permit_notes;
    use crate::project::{MapKind, init_project};
    use tempfile::TempDir;

    const FIXTURES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../adapters/cz/tests/fixtures/permits/"
    );

    /// A map area of about 2.9 km × 3.3 km at Adršpach: min lon, min lat, max lon, max lat.
    const AREA: [f64; 4] = [16.10, 50.60, 16.14, 50.63];

    fn project() -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Forest,
            None,
            false,
            "2026-11-27".parse().unwrap(),
            None,
        )
        .unwrap();
        (dir, project)
    }

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!("{FIXTURES}{name}")).unwrap()
    }

    /// The fixture that answers the request `url`, by the service and the layer it names.
    fn answer(url: &str) -> Vec<u8> {
        let layer = |service: &str, n: u32| url.contains(&format!("{service}/MapServer/{n}/query"));
        let table = [
            ("ChranUzemi", 0, "aopk-maloplosna.json"),
            ("ChranUzemi", 1, "aopk-ochranna-pasma.json"),
            ("ChranUzemi", 2, "aopk-zony.json"),
            ("ChranUzemi", 3, "aopk-velkoplosna.json"),
            ("Natura2000", 0, "aopk-natura-po.json"),
            ("Natura2000", 1, "aopk-natura-evl.json"),
            ("PamatneStromy", 1, "aopk-pamatne-stromy.json"),
            ("PamatneStromy", 3, "aopk-pamatne-stromy-skupiny.json"),
            ("RUIAN", 12, "ruian-obce.json"),
            ("RUIAN", 13, "ruian-pou.json"),
            ("RUIAN", 14, "ruian-orp.json"),
            ("RUIAN", 15, "ruian-okres.json"),
            ("RUIAN", 17, "ruian-kraj.json"),
            ("ProtectedSites", 0, "npu-adrspach.json"),
        ];
        let (_, _, name) = table
            .iter()
            .find(|(service, n, _)| layer(service, *n))
            .unwrap_or_else(|| panic!("{url}"));
        fixture(name)
    }

    /// Serves the three sources as they ask for it, learned from a probe.
    fn serve(fetcher: &MapFetcher) {
        let probe = MapFetcher::default();
        probe.insert_prefix("https://ags.cuzk.gov.cz/", fixture("ruian-obce.json"));
        probe.insert_prefix(
            "https://gis.nature.cz/",
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
        probe.insert_prefix(
            "https://geoportal.npu.cz/",
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
        let registry = crate::adapters::registry();
        let cesko = registry.get("cesko").unwrap();
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: AREA[0], y: AREA[1] },
            geo_types::coord! { x: AREA[2], y: AREA[3] },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("probe.part");
        for source in cesko.permit_sources() {
            let _ = source.fetch(&probe, &rect, &part);
        }
        for url in probe.log.borrow().iter() {
            fetcher.insert(url, answer(url));
        }
    }

    fn fetch(
        project: &ProjectFile,
        dir: &Path,
        fetcher: &dyn Fetcher,
        offline: bool,
    ) -> Result<Inputs, PermitsError> {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        fetch_inputs(project, dir, fetcher, &cache, offline, &mut |_: Note| {})
    }

    #[test]
    fn a_czech_map_area_is_asked_without_vg250_and_the_bfn_and_gets_the_czech_hints() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        serve(&fetcher);
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        assert!(!online.national);
        assert_eq!(online.admin, SourceInput::NotRead);
        let asked = fetcher.log.borrow().clone();
        assert!(!asked.is_empty());
        assert!(
            asked.iter().all(|u| u.starts_with("https://gis.nature.cz/")
                || u.starts_with("https://ags.cuzk.gov.cz/")
                || u.starts_with("https://geoportal.npu.cz/")),
            "{asked:?}"
        );
        assert_eq!(
            online
                .regional
                .iter()
                .map(|r| (r.adapter.as_str(), r.source.key.as_str()))
                .collect::<Vec<_>>(),
            [
                ("cesko", "aopk"),
                ("cesko", "ruian-hranice"),
                ("cesko", "npu-pamatky")
            ]
        );
        assert!(
            online
                .regional
                .iter()
                .all(|r| r.source.country.as_deref() == Some("cz"))
        );
        let today = "2026-11-27".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        assert_eq!(notes.sources.len(), 1);
        let part = &notes.regional[0];
        assert_eq!(part.adapter, "cesko");
        let units: Vec<_> = part
            .admin_units
            .as_ref()
            .unwrap()
            .iter()
            .map(|u| u.item.name.as_str())
            .collect();
        assert_eq!(
            units,
            [
                "Královéhradecký kraj",
                "okres Náchod",
                "ORP Broumov",
                "obec Adršpach"
            ]
        );
        assert_eq!(part.monuments.as_ref().unwrap().total, 5);
        let kinds: Vec<_> = part
            .protected_objects
            .as_ref()
            .unwrap()
            .iter()
            .map(|o| o.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                freemapper_adapters_cz::kinds::PROTECTED_LANDSCAPE_AREA_CZ,
                freemapper_adapters_cz::kinds::NATIONAL_NATURE_RESERVE,
                freemapper_adapters_cz::kinds::PROTECTIVE_ZONE_CZ,
                freemapper_adapters_cz::kinds::NATURE_ZONE_CZ,
                freemapper_adapters_cz::kinds::NATURE_ZONE_CZ,
                freemapper_adapters_cz::kinds::NATURA2000_HABITATS_CZ,
                freemapper_adapters_cz::kinds::NATURA2000_BIRDS_CZ,
            ]
        );
        let keys: Vec<&str> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "permits-hint-protected-areas-cz",
                crate::permits::notes::hint_key::MONUMENTS_CZ,
                crate::permits::notes::hint_key::FOREST_OWNER_CZ,
                crate::permits::notes::hint_key::ROADS_CZ,
            ]
        );
        assert_eq!(notes.hints[2].args["orp"], "ORP Broumov");
        let stored = std::fs::read_to_string(dir.path().join("permits.json")).unwrap();
        assert!(
            !stored.contains("vg250") && !stored.contains("bfn"),
            "{stored}"
        );
        assert!(stored.contains(r#""country": "cz""#), "{stored}");

        // Offline, the stored inputs give the same notes, with the same Czech hints.
        let offline = fetch(&project, dir.path(), &MapFetcher::default(), true).unwrap();
        assert!(!offline.national);
        assert_eq!(offline.regional, online.regional);
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }
}

/// The permit notes of a map area in Sweden (ADR 0218): the nature conservation register answers,
/// the German national sources are not asked, and the notes carry the Swedish hint.
#[cfg(test)]
mod sweden {
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::permits::store::write_permit_notes;
    use crate::project::{MapKind, init_project};
    use tempfile::TempDir;

    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../adapters/se/tests/fixtures/permits/naturvardsregistret-stockholm.json"
    );

    /// The remains of the fixture of the National Heritage Board (synthetic), a GeoPackage.
    const REMAINS: &[u8] = include_bytes!("../../../adapters/se/tests/fixtures/lamningar.gpkg");

    /// A map area of about 2 km × 2.2 km in Stockholm: min lon, min lat, max lon, max lat.
    const AREA: [f64; 4] = [18.04, 59.32, 18.07, 59.34];

    /// The area of the fixture of the remains, 500 m around (385 000, 6 177 500) in SWEREF 99 TM.
    fn remains_area() -> [f64; 4] {
        let at = |e, n| {
            crate::crs::Crs::Utm33
                .inverse(crate::crs::ProjectedPoint {
                    easting: e,
                    northing: n,
                })
                .unwrap()
        };
        let (sw, ne) = (at(384_900.0, 6_177_400.0), at(385_400.0, 6_177_900.0));
        [sw.lon, sw.lat, ne.lon, ne.lat]
    }

    fn project() -> (TempDir, ProjectFile) {
        project_at(AREA)
    }

    fn project_at(area: [f64; 4]) -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = area;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Forest,
            None,
            false,
            "2026-11-29".parse().unwrap(),
            None,
        )
        .unwrap();
        (dir, project)
    }

    fn fetch(
        project: &ProjectFile,
        dir: &Path,
        fetcher: &dyn Fetcher,
        offline: bool,
    ) -> Result<Inputs, PermitsError> {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        fetch_inputs(project, dir, fetcher, &cache, offline, &mut |_: Note| {})
    }

    /// The real service answers Stockholm with areas in force: the box in EPSG:3006, northing
    /// first, is read (a box in the wrong order finds nothing).
    #[test]
    #[ignore = "network"]
    fn live_the_register_answers_stockholm() {
        let registry = crate::adapters::registry();
        let sweden = registry.get("sweden").unwrap();
        let source = &sweden.permit_sources()[0];
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: AREA[0], y: AREA[1] },
            geo_types::coord! { x: AREA[2], y: AREA[3] },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("live.part");
        let layers = source
            .fetch(&crate::fetch::HttpFetcher::new(), &rect, &part)
            .unwrap();
        let findings = source.findings("skyddade-omraden", &layers[0]);
        eprintln!("{} features, {} findings", layers[0].len(), findings.len());
        assert!(!layers[0].is_empty());
        assert_eq!(layers[0].len(), findings.len());
    }

    #[test]
    fn a_swedish_map_area_is_asked_without_vg250_and_the_bfn_and_gets_the_swedish_hint() {
        let (dir, project) = project();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://geodata.naturvardsverket.se/",
            std::fs::read(FIXTURE).unwrap(),
        );
        fetcher.insert_prefix("https://pub.raa.se/", REMAINS.to_vec());
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        assert!(!online.national);
        assert_eq!(online.admin, SourceInput::NotRead);
        let asked = fetcher.log.borrow().clone();
        assert!(!asked.is_empty());
        assert!(
            asked.iter().all(|u| (u
                .starts_with("https://geodata.naturvardsverket.se/naturvardsregistret/wfs?")
                && u.contains("bbox=65")
                && u.ends_with("urn:ogc:def:crs:EPSG::3006"))
                || (u
                    .starts_with("https://pub.raa.se/nedladdning/datauttag/lamningar_v1/kommun/")
                    && u.ends_with(".gpkg"))),
            "{asked:?}"
        );
        assert!(asked.iter().any(|u| u.ends_with("_kommun_stockholm.gpkg")));
        assert_eq!(
            online
                .regional
                .iter()
                .map(|r| (r.adapter.as_str(), r.source.key.as_str()))
                .collect::<Vec<_>>(),
            [("sweden", "naturvardsregistret"), ("sweden", "lamningar")]
        );
        assert_eq!(online.regional[0].source.country.as_deref(), Some("se"));
        let today = "2026-11-29".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let kinds: Vec<_> = notes.regional[0]
            .protected_objects
            .as_ref()
            .unwrap()
            .iter()
            .map(|o| o.kind)
            .collect();
        // The decided and the appealed areas are not in force and stay out.
        assert_eq!(kinds.len(), 3, "{kinds:?}");
        for kind in [
            freemapper_adapters_se::kinds::NATURE_RESERVE_SE,
            freemapper_adapters_se::kinds::NATURE_MONUMENT_SE,
            freemapper_adapters_se::kinds::WATER_PROTECTION_AREA_SE,
        ] {
            assert!(kinds.contains(&kind), "{kinds:?}");
        }
        let keys: Vec<&str> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(keys, ["permits-hint-protected-areas-se"]);
        let stored = std::fs::read_to_string(dir.path().join("permits.json")).unwrap();
        assert!(
            !stored.contains("vg250") && !stored.contains("bfn"),
            "{stored}"
        );
        assert!(stored.contains(r#""country": "se""#), "{stored}");
        // The remains of the fixture lie far from Stockholm.
        assert_eq!(notes.regional[0].monuments.as_ref().unwrap().total, 0);

        // Offline, the stored inputs give the same notes with the same hint.
        let offline = fetch(&project, dir.path(), &MapFetcher::default(), true).unwrap();
        assert!(!offline.national);
        assert_eq!(offline.regional, online.regional);
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }
    /// A map area where the National Heritage Board has remains gets them counted by assessment,
    /// each with its link to the register, and the Swedish hint on monuments; offline gives the
    /// same.
    #[test]
    fn a_swedish_map_area_with_remains_gets_them_counted_and_the_monument_hint() {
        let (dir, project) = project_at(remains_area());
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://geodata.naturvardsverket.se/",
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
        fetcher.insert_prefix("https://pub.raa.se/", REMAINS.to_vec());
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        let today = "2026-11-30".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let monuments = notes.regional[0].monuments.as_ref().unwrap();
        assert_eq!(monuments.total, 6);
        let counts: Vec<(&str, usize)> = monuments
            .groups
            .iter()
            .map(|g| (g.kind.as_str(), g.count))
            .collect();
        for expected in [
            ("Fornlämning", 4),
            ("Möjlig fornlämning", 1),
            ("Övrig kulturhistorisk lämning", 1),
        ] {
            assert!(counts.contains(&expected), "{counts:?}");
        }
        assert!(
            monuments
                .groups
                .iter()
                .flat_map(|g| &g.links)
                .all(|l| l.starts_with("https://pub.raa.se/visa/objekt/lamning/"))
        );
        let keys: Vec<&str> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(keys, ["permits-hint-monuments-se"]);
        let offline = fetch(&project, dir.path(), &MapFetcher::default(), true).unwrap();
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }

    /// The real files of the Board answer Stockholm: the reader copes with the real tables and
    /// geometry headers (a real file has an envelope in some headers).
    #[test]
    #[ignore = "network"]
    fn live_the_monuments_answer_stockholm() {
        let registry = crate::adapters::registry();
        let sweden = registry.get("sweden").unwrap();
        let source = &sweden.permit_sources()[1];
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: 18.06, y: 59.32 },
            geo_types::coord! { x: 18.08, y: 59.33 },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("live.part");
        let layers = source
            .fetch(&crate::fetch::HttpFetcher::new(), &rect, &part)
            .unwrap();
        let findings = source.findings("lamningar", &layers[0]);
        eprintln!("{} features, {} findings", layers[0].len(), findings.len());
        assert!(!layers[0].is_empty());
        assert_eq!(layers[0].len(), findings.len());
    }
}

/// The permit notes of a map area in Switzerland (ADR 0221): the federal geoportal answers per
/// layer, the German national sources are not asked, and the notes carry the Swiss hints.
#[cfg(test)]
mod switzerland {
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::permits::store::write_permit_notes;
    use crate::project::{MapKind, init_project};
    use tempfile::TempDir;

    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../adapters/ch/tests/fixtures/permits/bafu-bern.json"
    );

    /// A map area of about 1.1 km × 1.7 km in Bern: min lon, min lat, max lon, max lat.
    const AREA: [f64; 4] = [7.44, 46.94, 7.455, 46.955];

    /// The box of the live test: Bern with the Aare, the Elfenau and the Bremgartenwald around
    /// it, where the federal inventories hold areas (the old town alone holds none).
    const LIVE: [f64; 4] = [7.40, 46.93, 7.47, 46.97];

    fn project() -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Forest,
            None,
            false,
            "2026-11-30".parse().unwrap(),
            None,
        )
        .unwrap();
        (dir, project)
    }

    fn fetch(
        project: &ProjectFile,
        dir: &Path,
        fetcher: &dyn Fetcher,
        offline: bool,
    ) -> Result<Inputs, PermitsError> {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        fetch_inputs(project, dir, fetcher, &cache, offline, &mut |_: Note| {})
    }

    /// The service answers every layer with the features of the fixture for it, and an empty
    /// list for the others.
    fn service() -> MapFetcher {
        const PREFIX: &str = "https://api3.geo.admin.ch/rest/services/api/MapServer/identify?";
        let fixture: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(FIXTURE).unwrap()).unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(PREFIX, br#"{"results": []}"#.to_vec());
        // The exact address of a layer comes from a first round of requests.
        let (_dir, project) = project();
        let probe = MapFetcher::default();
        probe.insert_prefix(PREFIX, br#"{"results": []}"#.to_vec());
        let dir = tempfile::tempdir().unwrap();
        fetch(&project, dir.path(), &probe, false).unwrap();
        for url in probe.log.borrow().iter().filter(|u| u.starts_with(PREFIX)) {
            for (layer, features) in fixture.as_object().unwrap() {
                if url.contains(&format!("layers=all:{layer}&")) {
                    let answer = serde_json::json!({ "results": features });
                    fetcher.insert(url, serde_json::to_vec(&answer).unwrap());
                }
            }
        }
        fetcher
    }

    /// The real service answers Bern with areas: the box in WGS 84 and the layer ids are read
    /// (a wrong id is an error with the detail).
    #[test]
    #[ignore = "network"]
    fn live_the_federal_geoportal_answers_bern() {
        let registry = crate::adapters::registry();
        let switzerland = registry.get("switzerland").unwrap();
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: LIVE[0], y: LIVE[1] },
            geo_types::coord! { x: LIVE[2], y: LIVE[3] },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("live.part");
        let mut found = std::collections::BTreeMap::new();
        for source in switzerland.permit_sources() {
            let layers = source
                .fetch(&crate::fetch::HttpFetcher::new(), &rect, &part)
                .unwrap();
            let total: usize = layers.iter().map(Vec::len).sum();
            let findings: usize = source
                .info()
                .layers
                .iter()
                .zip(&layers)
                .map(|(key, features)| source.findings(key, features).len())
                .sum();
            eprintln!(
                "{}: {total} features, {findings} findings",
                source.info().key
            );
            assert_eq!(total, findings, "{}", source.info().key);
            found.insert(source.info().key, total);
        }
        // The Aare and the Elfenau hold inventories; the box holds the canton, municipalities and
        // cultural property.
        assert!(found["bafu-protected-areas"] > 0, "{found:?}");
        assert!(found["swisstopo-boundaries"] >= 2, "{found:?}");
        assert!(found["federal-heritage"] > 0, "{found:?}");
    }

    #[test]
    fn a_swiss_map_area_is_asked_without_vg250_and_the_bfn_and_gets_the_swiss_hints() {
        let (dir, project) = project();
        let fetcher = service();
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        assert!(!online.national);
        assert_eq!(online.admin, SourceInput::NotRead);
        let asked = fetcher.log.borrow().clone();
        // 13 layers of the BAFU, the cantons, the municipalities and the districts, the
        // three heritage layers.
        assert_eq!(asked.len(), 19, "{asked:?}");
        assert!(
            asked.iter().all(|u| u
                .starts_with("https://api3.geo.admin.ch/rest/services/api/MapServer/identify?")
                && u.contains("&sr=4326&")),
            "{asked:?}"
        );
        assert_eq!(
            online
                .regional
                .iter()
                .map(|r| (r.adapter.as_str(), r.source.key.as_str()))
                .collect::<Vec<_>>(),
            [
                ("switzerland", "bafu-protected-areas"),
                ("switzerland", "swisstopo-boundaries"),
                ("switzerland", "federal-heritage"),
            ]
        );
        assert_eq!(online.regional[0].source.country.as_deref(), Some("ch"));
        let today = "2026-11-30".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let kinds: Vec<_> = notes.regional[0]
            .protected_objects
            .as_ref()
            .unwrap()
            .iter()
            .map(|o| o.kind)
            .collect();
        assert_eq!(kinds.len(), 7, "{kinds:?}");
        for kind in [
            freemapper_adapters_ch::kinds::FEDERAL_INVENTORY_CH,
            freemapper_adapters_ch::kinds::GAME_RESERVE_CH,
            freemapper_adapters_ch::kinds::FOREST_RESERVE_CH,
            freemapper_adapters_ch::kinds::NATURE_PARK_CH,
            freemapper_adapters_ch::kinds::WILDLIFE_QUIET_ZONE_CH,
            freemapper_adapters_ch::kinds::EMERALD_SITE_CH,
        ] {
            assert!(kinds.contains(&kind), "{kinds:?}");
        }
        // The cantons and the municipalities in force, by level; the municipality of an earlier
        // year is left out.
        let units: Vec<(String, String)> = notes.regional[0]
            .admin_units
            .as_ref()
            .unwrap()
            .iter()
            .map(|u| (u.item.name.clone(), u.item.code.clone()))
            .collect();
        assert_eq!(
            units,
            [
                ("Kanton: Bern".to_string(), "BE".to_string()),
                ("Bezirk: Bern-Mittelland".to_string(), String::new()),
                ("Gemeinde: Bern".to_string(), "351".to_string())
            ]
        );
        // Two cultural properties, the townscape and the World Heritage site.
        assert_eq!(notes.regional[0].monuments.as_ref().unwrap().total, 4);
        let keys: Vec<&str> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(
            keys,
            ["permits-hint-protected-areas-ch", "permits-hint-forest-ch"]
        );
        let stored = std::fs::read_to_string(dir.path().join("permits.json")).unwrap();
        assert!(
            !stored.contains("vg250") && !stored.contains("bfn"),
            "{stored}"
        );
        assert!(stored.contains(r#""country": "ch""#), "{stored}");
        assert!(stored.contains("RRB 2021/1041"), "{stored}");

        // Offline, the stored inputs give the same notes with the same hints.
        let offline = fetch(&project, dir.path(), &MapFetcher::default(), true).unwrap();
        assert!(!offline.national);
        assert_eq!(offline.regional, online.regional);
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }
}

/// The permit notes of a map area in Austria (ADR 0224): the collection of the Umweltbundesamt
/// answers, the German national sources are not asked, and the notes carry the Austrian hint.
#[cfg(test)]
mod austria {
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::permits::store::write_permit_notes;
    use crate::project::{MapKind, init_project};
    use freemapper_adapter_api::permits::AdminUnitLevel;
    use tempfile::TempDir;

    const DIR: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../adapters/at/tests/fixtures/permits"
    );

    /// A map area of about 3 km × 3.3 km north of Innsbruck: min lon, min lat, max lon, max lat.
    const AREA: [f64; 4] = [11.38, 47.28, 11.42, 47.31];

    const WFS: &str = "https://dservices7.arcgis.com/JhrnFQUbVgiJfOG5/arcgis/services/SG_AT_2025_v_April/WFSServer";

    /// The WFS of Statistik Austria, which gives the administrative units.
    const STATISTIK: &str = "https://www.statistik.at/gs-open/GEODATA/ows";

    fn project() -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Forest,
            None,
            false,
            "2026-11-30".parse().unwrap(),
            None,
        )
        .unwrap();
        (dir, project)
    }

    /// The prefix of the requests for the layer `layer`.
    fn prefix(layer: &str) -> String {
        format!(
            "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=SG_AT_2025_v_April:{layer}&"
        )
    }

    /// The service with a nature reserve and a zone of one, a European protected area and nothing
    /// in the other layers.
    fn service() -> MapFetcher {
        let fetcher = MapFetcher::default();
        let empty = br#"{"type":"FeatureCollection","features":[]}"#;
        for layer in [
            "NP_AT",
            "LSG_AT",
            "GLT_AT",
            "NAP_AT",
            "BP_AT_2025__exkl._St_-_Untere_Mur_",
            "S_AT",
        ] {
            fetcher.insert_prefix(&prefix(layer), empty.to_vec());
        }
        for (layer, file) in [
            ("NSG_AT", "naturschutzgebiet-innsbruck.json"),
            ("ESG_AT", "europaschutzgebiet-innsbruck.json"),
        ] {
            fetcher.insert_prefix(
                &prefix(layer),
                std::fs::read(format!("{DIR}/{file}")).unwrap(),
            );
        }
        // The units of Statistik Austria, for whatever year the layer is asked.
        for (stem, file) in [
            ("NUTS2", "bundesland-tirol.json"),
            ("POLBEZ", "bezirke-innsbruck.json"),
            ("GEM", "gemeinden-innsbruck.json"),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{STATISTIK}?service=WFS&version=1.0.0&request=GetFeature\
                     &typeName=GEODATA:STATISTIK_AUSTRIA_{stem}_"
                ),
                std::fs::read(format!("{DIR}/{file}")).unwrap(),
            );
        }
        fetcher
    }

    fn fetch(
        project: &ProjectFile,
        dir: &Path,
        fetcher: &dyn Fetcher,
        offline: bool,
    ) -> Result<Inputs, PermitsError> {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        fetch_inputs(project, dir, fetcher, &cache, offline, &mut |_: Note| {})
    }

    /// The real service answers the Karwendel with its protected areas: the box latitude first is
    /// read (a box the other way round finds nothing and gives no error).
    #[test]
    #[ignore = "network"]
    fn live_the_collection_answers_the_karwendel() {
        let registry = crate::adapters::registry();
        let austria = registry.get("austria").unwrap();
        let source = &austria.permit_sources()[0];
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: AREA[0], y: AREA[1] },
            geo_types::coord! { x: AREA[2], y: AREA[3] },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("live.part");
        let layers = source
            .fetch(&crate::fetch::HttpFetcher::new(), &rect, &part)
            .unwrap();
        let counts: Vec<usize> = layers.iter().map(Vec::len).collect();
        eprintln!("{counts:?}");
        assert!(counts.iter().sum::<usize>() > 0);
    }

    #[test]
    fn an_austrian_map_area_is_asked_without_vg250_and_the_bfn_and_gets_the_austrian_hint() {
        let (dir, project) = project();
        let fetcher = service();
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        assert!(!online.national);
        assert_eq!(online.admin, SourceInput::NotRead);
        let asked = fetcher.log.borrow().clone();
        assert_eq!(asked.len(), 11, "{asked:?}");
        let (statistik, collection): (Vec<_>, Vec<_>) =
            asked.iter().partition(|u| u.starts_with(STATISTIK));
        // The collection of the Umweltbundesamt takes the box latitude first, the units of
        // Statistik Austria longitude first.
        assert_eq!(collection.len(), 8, "{asked:?}");
        assert!(
            collection.iter().all(|u| u.starts_with(WFS)
                && u.contains("srsName=EPSG:4326")
                && u.contains("bbox=47.28")
                && u.ends_with(",EPSG:4326")),
            "{asked:?}"
        );
        assert_eq!(statistik.len(), 3, "{asked:?}");
        assert!(
            statistik.iter().all(|u| u.contains("srsName=EPSG:4326")
                && u.contains("bbox=11.380000,47.280000,11.420000,47.310000,EPSG:4326")),
            "{asked:?}"
        );
        assert_eq!(
            online
                .regional
                .iter()
                .map(|r| (r.adapter.as_str(), r.source.key.as_str()))
                .collect::<Vec<_>>(),
            [
                ("austria", "umweltbundesamt"),
                ("austria", "statistik-austria")
            ]
        );
        assert_eq!(online.regional[0].source.country.as_deref(), Some("at"));
        let today = "2026-11-30".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let kinds: Vec<_> = notes.regional[0]
            .protected_objects
            .as_ref()
            .unwrap()
            .iter()
            .map(|o| o.kind)
            .collect();
        for kind in [
            freemapper_adapters_at::kinds::NATURE_RESERVE_AT,
            freemapper_adapters_at::kinds::EUROPEAN_PROTECTED_AREA_AT,
        ] {
            assert!(kinds.contains(&kind), "{kinds:?}");
        }
        assert_eq!(kinds.len(), 3, "{kinds:?}");
        let keys: Vec<&str> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "permits-hint-protected-areas-at",
                "permits-hint-monuments-at"
            ]
        );
        let units: Vec<(AdminUnitLevel, &str)> = notes.regional[0]
            .admin_units
            .as_ref()
            .unwrap()
            .iter()
            .map(|u| (u.item.level, u.item.name.as_str()))
            .collect();
        assert_eq!(
            units[0],
            (AdminUnitLevel::Region, "Bundesland: Tirol"),
            "{units:?}"
        );
        assert!(units.contains(&(AdminUnitLevel::County, "Bezirk: Innsbruck-Stadt")));
        assert!(units.contains(&(AdminUnitLevel::Municipality, "Gemeinde: Innsbruck")));
        let stored = std::fs::read_to_string(dir.path().join("permits.json")).unwrap();
        assert!(
            !stored.contains("vg250") && !stored.contains("bfn"),
            "{stored}"
        );
        assert!(stored.contains(r#""country": "at""#), "{stored}");
        // The store keeps the name and the zone, not the law or the district.
        assert!(!stored.contains("LGBl"), "{stored}");

        // Offline, the stored inputs give the same notes with the same hint.
        let offline = fetch(&project, dir.path(), &MapFetcher::default(), true).unwrap();
        assert!(!offline.national);
        assert_eq!(offline.regional, online.regional);
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }
}

/// The permit notes of a map area in France (ADR 0241): the protected areas of the INPN and the
/// public forests of the ONF answer from one host, the German national sources are not asked, and
/// the notes carry the French hints.
#[cfg(test)]
mod france {
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::permits::store::write_permit_notes;
    use crate::project::{MapKind, init_project};
    use freemapper_adapter_api::permits::{AdminUnitLevel, ProtectedObjectKind};
    use tempfile::TempDir;

    const DIR: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../adapters/fr/tests/fixtures/permits"
    );

    /// A map area of about 1.2 km × 0.9 km in the forest of Fontainebleau: min lon, min lat,
    /// max lon, max lat.
    const AREA: [f64; 4] = [2.616, 48.405, 2.632, 48.413];

    const WFS: &str = "https://data.geopf.fr/wfs/ows";

    fn project() -> (TempDir, ProjectFile) {
        let dir = tempfile::tempdir().unwrap();
        let [w, s, e, n] = AREA;
        let geojson = format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#
        );
        let area = MapArea::from_geojson(&geojson).unwrap();
        let project = init_project(
            dir.path(),
            &area,
            MapKind::Forest,
            None,
            false,
            "2026-12-06".parse().unwrap(),
            None,
        )
        .unwrap();
        (dir, project)
    }

    /// The prefix of the requests for the feature type `type_name`.
    fn prefix(type_name: &str) -> String {
        format!(
            "{WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={type_name}&outputFormat=application/json&"
        )
    }

    /// The service with a Natura 2000 site, a ZNIEFF and two public forests.
    fn service() -> MapFetcher {
        let fetcher = MapFetcher::default();
        let empty = br#"{"type":"FeatureCollection","features":[]}"#;
        for type_name in [
            "patrinat_pn2:pn",
            "patrinat_rnn:rnn",
            "patrinat_rnr:rnr",
            "patrinat_zps:zps",
            "patrinat_apb:apb",
            "patrinat_rb:rb",
            "patrinat_pnr:pnr",
            "patrinat_cdl2:cdl",
            "patrinat_znieff2:znieff2",
        ] {
            fetcher.insert_prefix(&prefix(type_name), empty.to_vec());
        }
        for (type_name, file) in [
            ("patrinat_sic:sic", "natura2000-habitats-fontainebleau.json"),
            ("patrinat_znieff1:znieff1", "znieff1-fontainebleau.json"),
            (
                "ONF.FORETS_PUBLIQUES:ONF_FORETS_PUBLIQUES",
                "forets-publiques.json",
            ),
        ] {
            fetcher.insert_prefix(
                &prefix(type_name),
                std::fs::read(format!("{DIR}/{file}")).unwrap(),
            );
        }
        // The servitudes of the Géoportail de l'Urbanisme: the one layer, asked by code. Annecy's
        // fixtures stand in for the area; only the counts and the names matter here.
        for (code, file) in [
            ("ac1", "gpu-ac1-annecy.json"),
            ("ac2", "gpu-ac2-annecy.json"),
            ("ac4", "gpu-ac4-annecy.json"),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{}SRSNAME=EPSG:4326&CQL_FILTER=suptype%3D%27{code}%27%20AND%20BBOX",
                    prefix("wfs_sup:assiette_sup_s")
                ),
                std::fs::read(format!("{DIR}/{file}")).unwrap(),
            );
        }
        // The administrative units: the communes by box, the names by code.
        fetcher.insert_prefix(
            &prefix("ADMINEXPRESS-COG.LATEST:commune"),
            std::fs::read(format!("{DIR}/communes-fontainebleau.json")).unwrap(),
        );
        for (level, file) in [
            ("departement", "departements-77.json"),
            ("region", "regions-11.json"),
        ] {
            fetcher.insert_prefix(
                &format!(
                    "{WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=ADMINEXPRESS-COG.LATEST:{level}&"
                ),
                std::fs::read(format!("{DIR}/{file}")).unwrap(),
            );
        }
        fetcher
    }

    fn fetch(
        project: &ProjectFile,
        dir: &Path,
        fetcher: &dyn Fetcher,
        offline: bool,
    ) -> Result<Inputs, PermitsError> {
        let root = tempfile::tempdir().unwrap();
        let cache = Cache::new(root.path().to_path_buf());
        fetch_inputs(project, dir, fetcher, &cache, offline, &mut |_: Note| {})
    }

    /// The real service answers the forest of Fontainebleau with its protected areas and its
    /// forest: the box longitude first is read (the other way round it finds nothing).
    #[test]
    #[ignore = "network"]
    fn live_the_services_answer_the_forest_of_fontainebleau() {
        let registry = crate::adapters::registry();
        let france = registry.get("france").unwrap();
        let rect = geo_types::Rect::new(
            geo_types::coord! { x: AREA[0], y: AREA[1] },
            geo_types::coord! { x: AREA[2], y: AREA[3] },
        );
        let scratch = tempfile::tempdir().unwrap();
        let part = scratch.path().join("live.part");
        for source in france.permit_sources() {
            let layers = source
                .fetch(&crate::fetch::HttpFetcher::new(), &rect, &part)
                .unwrap();
            let counts: Vec<usize> = layers.iter().map(Vec::len).collect();
            eprintln!("{}: {counts:?}", source.info().key);
            assert!(counts.iter().sum::<usize>() > 0, "{}", source.info().key);
        }
    }

    #[test]
    fn a_french_map_area_is_asked_without_vg250_and_the_bfn_and_gets_the_french_hints() {
        let (dir, project) = project();
        let fetcher = service();
        let online = fetch(&project, dir.path(), &fetcher, false).unwrap();
        assert!(!online.national);
        assert_eq!(online.admin, SourceInput::NotRead);
        let asked = fetcher.log.borrow().clone();
        assert_eq!(asked.len(), 12 + 3 + 3, "{asked:?}");
        // The box goes longitude first with the short form of the CRS; the servitudes carry it in
        // the filter, the names of the departments and the regions ask no box.
        let boxed: Vec<&String> = asked.iter().filter(|u| !u.contains("CQL_FILTER")).collect();
        assert_eq!(boxed.len(), 13, "{asked:?}");
        assert!(
            boxed.iter().all(|u| u.starts_with(WFS)
                && u.contains("SRSNAME=EPSG:4326")
                && u.ends_with("BBOX=2.616000,48.405000,2.632000,48.413000,EPSG:4326")),
            "{asked:?}"
        );
        let filtered: Vec<&String> = asked.iter().filter(|u| u.contains("CQL_FILTER")).collect();
        assert_eq!(filtered.len(), 5, "{asked:?}");
        assert_eq!(
            filtered
                .iter()
                .filter(|u| u.contains("code_insee%20IN"))
                .count(),
            2
        );
        assert!(
            filtered
                .iter()
                .filter(|u| u.contains("suptype"))
                .all(|u| u.contains("%2C2.616000%2C48.405000%2C2.632000%2C48.413000%2C")),
            "{asked:?}"
        );
        assert_eq!(
            online
                .regional
                .iter()
                .map(|r| (r.adapter.as_str(), r.source.key.as_str()))
                .collect::<Vec<_>>(),
            [
                ("france", "inpn"),
                ("france", "onf-forets-publiques"),
                ("france", "gpu-servitudes"),
                ("france", "admin-express")
            ]
        );
        assert!(
            online
                .regional
                .iter()
                .all(|r| r.source.country.as_deref() == Some("fr"))
        );
        let today = "2026-12-06".parse().unwrap();
        let notes = write_permit_notes(dir.path(), &project, &online, today).unwrap();
        let mut kinds: Vec<ProtectedObjectKind> = notes.regional[0]
            .protected_objects
            .as_ref()
            .unwrap()
            .iter()
            .map(|o| o.kind)
            .collect();
        kinds.sort();
        let mut expected = vec![
            freemapper_adapters_fr::kinds::NATURA2000_HABITATS_FR,
            freemapper_adapters_fr::kinds::ZNIEFF1_FR,
            freemapper_adapters_fr::kinds::STATE_FOREST_FR,
            freemapper_adapters_fr::kinds::PUBLIC_FOREST_FR,
        ];
        expected.sort();
        assert_eq!(kinds, expected);
        let keys: Vec<&str> = notes.hints.iter().map(|h| h.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "permits-hint-protected-areas-fr",
                "permits-hint-forest-fr",
                "permits-hint-monuments-fr",
                "permits-hint-communes-fr"
            ]
        );
        assert_eq!(
            notes.hints[1].args.get("public").map(String::as_str),
            Some("yes")
        );
        assert_eq!(
            notes.hints[3].args.get("communes").map(String::as_str),
            Some("Fontainebleau")
        );
        // The servitudes come as monuments, counted by kind, and the units as three levels.
        let monuments = notes.regional[0].monuments.as_ref().unwrap();
        assert_eq!(monuments.total, 6);
        assert!(
            monuments
                .groups
                .iter()
                .any(|g| g.kind == "Site inscrit (LAC D'ANNECY)")
        );
        let units: Vec<(AdminUnitLevel, &str, &str)> = notes.regional[0]
            .admin_units
            .as_ref()
            .unwrap()
            .iter()
            .map(|u| (u.item.level, u.item.name.as_str(), u.item.code.as_str()))
            .collect();
        assert_eq!(
            units,
            [
                (AdminUnitLevel::Region, "Région: Île-de-France", "11"),
                (AdminUnitLevel::County, "Département: Seine-et-Marne", "77"),
                (
                    AdminUnitLevel::Municipality,
                    "Commune: Fontainebleau",
                    "77186"
                ),
            ]
        );
        let stored = std::fs::read_to_string(dir.path().join("permits.json")).unwrap();
        assert!(
            !stored.contains("vg250") && !stored.contains("bfn"),
            "{stored}"
        );
        assert!(stored.contains(r#""country": "fr""#), "{stored}");
        // The store keeps the name and the manager, not the rest of the record.
        assert!(stored.contains("Massif de Fontainebleau (DREAL ILE-DE-FRANCE)"));
        assert!(!stored.contains("FR1100795"), "{stored}");

        // Offline, the stored inputs give the same notes with the same hints.
        let offline = fetch(&project, dir.path(), &MapFetcher::default(), true).unwrap();
        assert!(!offline.national);
        assert_eq!(offline.regional, online.regional);
        let again = write_permit_notes(dir.path(), &project, &offline, today).unwrap();
        assert_eq!(again, notes);
    }
}
