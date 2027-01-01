// SPDX-License-Identifier: AGPL-3.0-or-later

//! The steps of a raster fetch that name no state: the orthophoto from a WMS or WCS, the terrain
//! and the surface model of a provider that serves them per area, and what happens to a surface
//! model that is left out or fails. The raster backends of the adapters are built from them.

use freemapper_adapter_api::geometry::RegionBox;
use std::path::Path;

use chrono::NaiveDate;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, tile_names};
use freemapper_adapter_api::geometry::{provider_tiles_in, regions_for_in};
use freemapper_adapter_api::project::{RasterProject, RasterRecords};
use freemapper_adapter_api::records::{TileRecord, WcsRecord, WmsRecord, stored_bbox};

use crate::crs::BoundingBox;
use crate::fetch::{FetchError, FetchMode, FetchedTile, Fetcher};
use crate::float_tiff::write_float_raster;
use crate::height_model::HeightModel;
use crate::note::{Arg, Note, note};
use crate::raster::Raster;
use crate::tiles::{TileId, tiles_covering_grid};
use crate::wms::{DateLabel, OrthophotoSource};

/// The WMS orthophoto (GeoSN, LVermGeo) as fetched, before it becomes the template.
pub const WMS_ORTHOPHOTO_RELPATH: &str = "data/orthophoto-wms.jpg";
/// The WCS terrain model (LVermGeo DGM1, 1 m) with its world file.
pub const TERRAIN_RELPATH: &str = "data/dgm1.tif";
/// The WCS surface model (LVermGeo DOM1, 1 m) with its world file.
pub const SURFACE_RELPATH: &str = "data/dom1.tif";
/// How many days a stored orthophoto is reused while the service gives no flight date (none known,
/// or the query failed) before the next online fetch downloads it again.
pub const UNDATED_ORTHOPHOTO_MAX_AGE_DAYS: i64 = 30;

/// An orthophoto of an earlier map area in another state (GeoSN and the per-area providers) is
/// no longer used by an LGB project.
pub fn drop_wms_orthophoto(project: &mut dyn RasterProject) {
    *project.records().orthophoto = None;
    let dir = project.dir();
    let wms = dir.join(WMS_ORTHOPHOTO_RELPATH);
    for stale in [wms.clone(), wms.with_extension("jgw")] {
        freemapper_fs::remove_inside(dir, &stale);
    }
}

/// The orthophoto of `bbox` from a WMS or WCS into [`WMS_ORTHOPHOTO_RELPATH`]: downloaded again only
/// when the flight date changed (the date tells whether the state flew the area again);
/// offline, the stored image must cover `bbox`. `label` names a date that is no flight date as
/// such, in the record and in the log.
pub fn fetch_wms_orthophoto(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    (source, provider, flight_date, label): (
        &OrthophotoSource,
        &str,
        &dyn Fn() -> Option<String>,
        Option<&DateLabel>,
    ),
) -> Result<(), AdapterError> {
    fetch_orthophoto_with(
        env,
        project,
        bbox,
        (source.kind(), provider, flight_date, label),
        &|fetcher, bbox, root, out| {
            crate::wms::fetch_orthophoto_from(fetcher, source, bbox, root, out)
        },
    )
}

/// How an orthophoto of a service is written: from the fetcher, the map area, the project folder
/// and the file to write (its world file goes next to it, as `.jgw`).
pub type OrthophotoDownload<'a> =
    dyn Fn(&dyn Fetcher, &BoundingBox, &Path, &Path) -> Result<(), FetchError> + 'a;

/// [`fetch_wms_orthophoto`] for a service that is no WMS or WCS (the tiles of basemap.at, ADR
/// 0216): `kind` names it in the log, `download` writes the image. The reuse of a stored image,
/// the record and the offline check are the same.
pub fn fetch_orthophoto_with(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    (kind, provider, flight_date, label): (
        &str,
        &str,
        &dyn Fn() -> Option<String>,
        Option<&DateLabel>,
    ),
    download: &OrthophotoDownload<'_>,
) -> Result<(), AdapterError> {
    let dir = project.dir().to_path_buf();
    let path = dir.join(WMS_ORTHOPHOTO_RELPATH);
    let records = project.records();
    match env.mode {
        FetchMode::Online => {
            let flight = flight_date();
            // Reused while the stored image covers the area and the flight date is the same.
            // Without a date from the service (none known, or the query failed), the image is
            // reused only while it is recent, and keeps the date it has.
            let today = env.today;
            let recent =
                |r: &WmsRecord| (today - r.fetched).num_days() < UNDATED_ORTHOPHOTO_MAX_AGE_DAYS;
            let unchanged = records.orthophoto.as_ref().is_some_and(|r| {
                r.covers(bbox)
                    && if flight.is_some() {
                        r.flight == flight
                    } else {
                        recent(r)
                    }
            }) && path.exists();
            if unchanged {
                let kept = flight
                    .as_deref()
                    .or_else(|| records.orthophoto.as_ref()?.flight.as_deref());
                let shown = label.map_or("flight", |l| l.shown);
                (env.progress)(match kept {
                    Some(date) => {
                        note!(
                            "progress-orthophoto-unchanged-dated",
                            label = shown,
                            date = date
                        )
                    }
                    None => note!("progress-orthophoto-unchanged"),
                });
            } else {
                (env.progress)(note!(
                    "progress-orthophoto-download",
                    provider = provider,
                    service = kind
                ));
                download(env.fetcher, bbox, &dir, &path)?;
                let flight_label = label
                    .filter(|_| flight.is_some())
                    .map(|l| l.record.to_string());
                *records.orthophoto = Some(WmsRecord {
                    flight,
                    flight_label,
                    fetched: env.today,
                    bbox: stored_bbox(bbox),
                });
            }
        }
        FetchMode::Offline => {
            let covered = records.orthophoto.as_ref().is_some_and(|r| r.covers(bbox));
            if !path.exists() || !covered {
                return Err(AdapterError::OrthophotoNotFetched);
            }
        }
    }
    Ok(())
}

/// The record of a height model just read; offline the tiles come from the cache, so the record
/// keeps the date they were fetched.
pub fn height_record(
    mode: FetchMode,
    today: NaiveDate,
    bbox: &BoundingBox,
    found: &HeightModel,
    old: &Option<WcsRecord>,
) -> WcsRecord {
    WcsRecord {
        source: None,
        fetched: match (mode, old) {
            (FetchMode::Offline, Some(old)) => old.fetched,
            _ => today,
        },
        bbox: stored_bbox(bbox),
        // Offline without the portal's tile list there is no date: the stored file is unchanged.
        date: found.date.clone().or_else(|| {
            old.as_ref()
                .filter(|_| mode == FetchMode::Offline)?
                .date
                .clone()
        }),
    }
}

/// Where the warning about missing tiles says they are missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Within {
    /// "Inside the map area", worded in every language. For the backend of a country, whose
    /// maps lie wholly in it, and for a state whose provider cannot tell the border.
    MapArea,
    /// A state, by its name as it is written ("Lower Saxony", "Thüringen"). The catalogs word
    /// the [`KEYED_STATES`] in every language; another name stands as it is given, so it is
    /// a proper name with its capitals, never an id.
    State(&'static str),
}

/// The states the catalogs word under `warning-model-tiles-missing`: the English name a
/// backend gives and the key of the catalogs.
pub const KEYED_STATES: [(&str, &str); 7] = [
    ("Hamburg", "hamburg"),
    ("Hesse", "hesse"),
    ("North Rhine-Westphalia", "north-rhine-westphalia"),
    ("Schleswig-Holstein", "schleswig-holstein"),
    ("Mecklenburg-Vorpommern", "mecklenburg-vorpommern"),
    ("Lower Saxony", "lower-saxony"),
    ("Bavaria", "bavaria"),
];

impl Within {
    /// What the catalogs select the wording by: a key, or the name itself where they have none.
    fn selector(self) -> &'static str {
        match self {
            Self::MapArea => "the-map-area",
            Self::State(name) => KEYED_STATES
                .iter()
                .find(|(state, _)| *state == name)
                .map_or(name, |(_, key)| key),
        }
    }
}

/// The warning for the tiles of `label` that the provider lacks `within`.
pub fn warn_missing_tiles(
    progress: &mut dyn FnMut(Note),
    within: Within,
    label: &str,
    found: &HeightModel,
) {
    if !found.missing.is_empty() {
        progress(note!(
            "warning-model-tiles-missing",
            model = crate::note::model(label),
            count = found.missing.len(),
            names = crate::height_model::names(&found.missing),
            state = within.selector()
        ));
    }
}

/// The thousandths of `heights` without a height, rounded.
pub fn uncovered_permille(heights: &Raster<f32>) -> u32 {
    let missing = heights.data.iter().filter(|z| !z.is_finite()).count();
    (missing as f64 * 1000.0 / heights.data.len().max(1) as f64).round() as u32
}

/// The warning for a terrain model `label` that leaves `permille` of the map area without a
/// height: the sea, land beyond the border, or a gap in the data, which the heights do not tell
/// apart. Less than a tenth of a percent is not worth a word.
pub fn warn_uncovered(progress: &mut dyn FnMut(Note), label: &str, permille: u32) {
    if permille > 0 {
        progress(note!(
            "warning-terrain-area-uncovered",
            model = crate::note::model(label),
            percent = format!("{:.1}", f64::from(permille) / 10.0)
        ));
    }
}

/// Writes a height model as [`write_float_raster`] does and counts its gaps for
/// [`fetch_area_heights`].
pub fn write_heights(
    heights: &Raster<f32>,
    root: &Path,
    out: &Path,
    source: &str,
) -> Result<HeightModel, FetchError> {
    write_float_raster(heights, root, out, source)?;
    Ok(HeightModel {
        uncovered_permille: uncovered_permille(heights),
        ..HeightModel::default()
    })
}

/// The terrain model (required) and the surface model (a template: a failure costs a warning;
/// with `skip_surface` it is not read, and the stored one stays while it covers `bbox`) of a
/// per-area provider whose fetch reports a [`HeightModel`].
/// `fetch(surface, out, progress)` reads one model into `out`; `after(surface, found, project, progress)`
/// says what is specific to the provider once a model was read.
#[allow(clippy::type_complexity)]
pub fn fetch_area_heights(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    within: Within,
    (terrain_label, surface_label): (&str, &str),
    fetch: &mut dyn FnMut(bool, &Path, &mut dyn FnMut(Note)) -> Result<HeightModel, FetchError>,
    after: &mut dyn FnMut(bool, &HeightModel, &RasterRecords<'_>, &mut dyn FnMut(Note)),
) -> Result<(), AdapterError> {
    let dir = project.dir().to_path_buf();
    (env.progress)(note!(
        "progress-model-read",
        model = crate::note::model(terrain_label)
    ));
    let found = fetch(false, &dir.join(TERRAIN_RELPATH), env.progress)?;
    warn_missing_tiles(env.progress, within, terrain_label, &found);
    warn_uncovered(env.progress, terrain_label, found.uncovered_permille);
    let records = project.records();
    after(false, &found, &records, env.progress);
    *records.terrain = Some(height_record(
        env.mode,
        env.today,
        bbox,
        &found,
        records.terrain,
    ));
    if env.skip_surface {
        keep_stored_surface(env, project, bbox);
        project.save()?;
        return Ok(());
    }
    (env.progress)(note!(
        "progress-model-read",
        model = crate::note::model(surface_label)
    ));
    match fetch(true, &dir.join(SURFACE_RELPATH), env.progress) {
        Ok(found) => {
            warn_missing_tiles(env.progress, within, surface_label, &found);
            let records = project.records();
            after(true, &found, &records, env.progress);
            *records.surface = Some(height_record(
                env.mode,
                env.today,
                bbox,
                &found,
                records.surface,
            ));
        }
        Err(e) => keep_surface(env, project, bbox, surface_label, Arg::error(e)),
    }
    project.save()?;
    Ok(())
}

/// After the surface model `label` of a per-area provider failed with `e`: the stored one is
/// kept when its record still covers `bbox` (derive uses it), and dropped with its file when it
/// does not; offline nothing is deleted (derive ignores a record that does not cover the area).
pub fn keep_surface(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    label: &str,
    e: Arg,
) {
    let model = crate::note::model(label);
    match stored_surface_or_drop(env.mode, project, bbox) {
        Some(fetched) => (env.progress)(note!(
            "warning-model-unavailable-kept",
            model = model,
            error = e,
            fetched = fetched.to_string()
        )),
        None => (env.progress)(note!("warning-model-unavailable", model = model, error = e)),
    }
}

/// The surface model of a per-area provider left out for lack of disk space: the stored one stays
/// while it covers `bbox`, and the user hears so.
pub fn keep_stored_surface(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
) {
    if let Some(fetched) = stored_surface_or_drop(env.mode, project, bbox) {
        (env.progress)(note!(
            "progress-surface-kept",
            fetched = fetched.to_string()
        ));
    }
}

/// After the surface model of a tile provider was left out: the cached tiles that still serve.
pub fn say_kept_surface_tiles(tiles: &[&str], progress: &mut dyn FnMut(Note)) {
    if !tiles.is_empty() {
        progress(note!(
            "progress-surface-tiles-kept",
            count = tiles.len(),
            names = tiles.join(", ")
        ));
    }
}

/// The surface model of a per-area provider that is not read this time: the stored one stays
/// while its record covers `bbox` (the day it was fetched is returned); else it is dropped with
/// its file, online only (offline derive ignores a record that does not cover the area).
pub fn stored_surface_or_drop(
    mode: FetchMode,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
) -> Option<NaiveDate> {
    let dir = project.dir().to_path_buf();
    let records = project.records();
    let stored = records
        .surface
        .as_ref()
        .filter(|r| r.covers(bbox) && dir.join(SURFACE_RELPATH).exists());
    if let Some(record) = stored {
        return Some(record.fetched);
    }
    if mode == FetchMode::Online {
        *records.surface = None;
        let surface = dir.join(SURFACE_RELPATH);
        for file in [surface.clone(), surface.with_extension("tfw")] {
            freemapper_fs::remove_inside(&dir, &file);
        }
    }
    None
}

/// The record of a fetched tile; warns when the tile was republished since `previous`.
pub fn tile_record(
    fetched: FetchedTile,
    previous: &[TileRecord],
    progress: &mut dyn FnMut(Note),
) -> TileRecord {
    let record = TileRecord {
        product: fetched.product,
        tile: fetched.tile.name(),
        url: fetched.url,
        currency: fetched.currency.currency(),
        published: fetched.currency.published,
    };
    if let Some(old) = previous.iter().find(|p| {
        p.product == record.product && p.tile == record.tile && p.published != record.published
    }) {
        progress(note!(
            "warning-tile-changed",
            product = format!("{:?}", record.product),
            tile = &record.tile,
            old = old.published.to_string(),
            new = record.published.to_string()
        ));
    }
    record
}

/// Reports once that the map area reaches into a region of another provider than `provider`.
/// Whether the `name` rasters end at the border depends on the service (the LGLN WMS and WCS
/// cover the Hamburg corner but the WMS is white in Bremen; the LVermGeo RP WMS is white across
/// the Rhine at Mainz while its tiles cover Wiesbaden; tiles may reach slightly past), so the
/// line promises no empty templates. ALKIS and OSM are read from both regions.
pub fn warn_beyond_state(
    env: &mut AdapterEnv<'_>,
    project: &dyn RasterProject,
    provider: &str,
    name: &str,
) {
    if regions_for_in(env.regions, &project.region_bbox())
        .iter()
        .any(|adapter| adapter.info().provider.as_str() != provider)
    {
        (env.progress)(note!("progress-beyond-border", provider = name));
    }
}

/// The tiles of the `km` grid of `provider` over `bbox` that touch its regions; the others are
/// not published, and the templates stay empty there (reported once, with the provider's
/// `name`).
pub fn raster_tiles(
    env: &mut AdapterEnv<'_>,
    bbox: &RegionBox,
    provider: &str,
    name: &str,
    km: u32,
) -> Vec<TileId> {
    let tiles = provider_tiles_in(env.regions, bbox, provider, km);
    let outside: Vec<TileId> = tiles_covering_grid(&bbox.get(), km)
        .into_iter()
        .filter(|t| !tiles.contains(t))
        .collect();
    if !outside.is_empty() {
        (env.progress)(note!(
            "progress-beyond-border-no-data",
            provider = name,
            tiles = tile_names(&outside)
        ));
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::GridSpec;

    /// The warning about missing tiles in `lang`, for a model that lacks one tile `within`.
    fn missing_in(lang: &str, within: Within) -> String {
        let found = HeightModel {
            missing: vec![TileId {
                east_km: 500,
                north_km: 5800,
            }],
            ..HeightModel::default()
        };
        let mut notes = Vec::new();
        warn_missing_tiles(&mut |n| notes.push(n), within, "DGM1", &found);
        assert_eq!(notes.len(), 1);
        let lang = freemapper_adapter_api::note::NOTES
            .parse_lang_arg(lang)
            .unwrap();
        notes[0].text(&lang, &|e, _| e.to_string())
    }

    /// The warning words where the tiles are missing in the program language. A country names
    /// no state: its tiles are missing "in the map area". Before, the backend of a country
    /// passed its id and every language printed it raw ("inside denmark"), and a state the
    /// catalogs do not word lost its capital ("inside thüringen").
    #[test]
    fn the_warning_about_missing_tiles_says_where_in_the_program_language() {
        let german = missing_in("de", Within::MapArea);
        assert!(
            german.contains("Im Kartengebiet fehlt die Kachel"),
            "{german}"
        );
        let english = missing_in("en", Within::MapArea);
        assert!(english.contains("inside the map area"), "{english}");
        let german = missing_in("de", Within::State("Lower Saxony"));
        assert!(german.contains("In Niedersachsen fehlt"), "{german}");
        // A state without a wording of its own stands as it is written.
        let german = missing_in("de", Within::State("Thüringen"));
        assert!(german.contains("In Thüringen fehlt"), "{german}");
        let english = missing_in("en", Within::State("Baden-Württemberg"));
        assert!(english.contains("inside Baden-Württemberg"), "{english}");
    }

    /// Every state [`Within::State`] gives a key for has a wording in every language: none
    /// falls through to the branch that prints the key.
    #[test]
    fn every_keyed_state_is_worded_in_every_language() {
        for lang in [
            "cs", "da", "de", "en", "es", "et", "fi", "fr", "hu", "it", "lt", "lv", "nb", "nl",
            "pl", "pt", "ru", "sk", "sl", "sv", "uk",
        ] {
            for (name, key) in KEYED_STATES {
                let text = missing_in(lang, Within::State(name));
                assert!(!text.contains(key), "{lang}, {name}: {text}");
            }
            let text = missing_in(lang, Within::MapArea);
            assert!(!text.contains("the-map-area"), "{lang}: {text}");
        }
    }

    #[test]
    fn the_share_without_heights_is_counted_in_thousandths_and_named_in_percent() {
        for (missing, permille, percent) in [
            (0, 0, None),
            // One in 2000 is half a thousandth, which rounds up.
            (1, 1, Some("0.1")),
            (2, 1, Some("0.1")),
            (500, 250, Some("25.0")),
            (2000, 1000, Some("100.0")),
        ] {
            let grid = GridSpec {
                west: 0.0,
                north: 40.0,
                pixel_size: 1.0,
                width: 50,
                height: 40,
            };
            let mut heights = Raster::filled(grid, 7.0);
            heights.data[..missing].fill(f32::NAN);
            assert_eq!(uncovered_permille(&heights), permille, "{missing}");
            let mut notes = Vec::new();
            warn_uncovered(&mut |n| notes.push(n), "terrain model (X)", permille);
            match percent {
                None => assert!(notes.is_empty(), "{notes:?}"),
                Some(percent) => {
                    assert_eq!(notes.len(), 1);
                    assert_eq!(notes[0].id(), "warning-terrain-area-uncovered");
                    assert!(format!("{notes:?}").contains(&format!("\"{percent}\"")));
                }
            }
        }
    }
}
