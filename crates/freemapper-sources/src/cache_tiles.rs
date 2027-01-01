// SPDX-License-Identifier: AGPL-3.0-or-later

//! The tiles of point clouds in the cache: what counts as held, and the one run over a list of
//! tiles that takes each from the cache or makes it (ADR 0336).

use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use freemapper_adapter_api::cache::STALE_PART_AGE;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::FetchMode;
use freemapper_adapter_api::fs::fresh_part_name;
use freemapper_adapter_api::note;
use freemapper_adapter_api::note::Arg;
use freemapper_adapter_api::pointcloud::{PointCloudRecord, PointCloudTile};

/// One tile of a list.
pub struct Listed {
    /// The name the project records.
    pub id: String,
    /// The name a warning calls the tile by.
    pub label: String,
    pub url: String,
    pub published: Option<NaiveDate>,
}

impl Listed {
    /// A tile that warnings call by its id.
    pub fn new(
        id: impl Into<String>,
        url: impl Into<String>,
        published: Option<NaiveDate>,
    ) -> Self {
        let id = id.into();
        Self {
            label: id.clone(),
            id,
            url: url.into(),
            published,
        }
    }
}

/// Why a tile was not made.
pub enum Failed {
    /// The tile is left out with a warning, the next one is tried.
    Skip(FetchError),
    /// The provider has no such tile; that is no fault.
    NotPublished,
    /// The tile is left out with a warning and no further one is asked for.
    Stop(FetchError),
}

impl From<FetchError> for Failed {
    fn from(error: FetchError) -> Self {
        Self::Skip(error)
    }
}

/// `path` when it holds a tile of the cache. A folder at that place is none.
pub fn cached_tile(path: &Path) -> Option<PathBuf> {
    path.is_file().then(|| path.to_path_buf())
}

/// A part file for a download of `path` that no other download of any run uses, so two runs
/// that load the same tile do not write into, or delete, each other's file. What interrupted
/// runs left in the folder is removed once it is old.
pub fn part_name(path: &Path) -> PathBuf {
    if let Some(dir) = path.parent() {
        freemapper_fs::remove_stale_cache_parts(dir, STALE_PART_AGE);
    }
    fresh_part_name(path)
}

/// The tiles of `tiles` for the map, each from the cache (`file_of` says where it lies below
/// `dir`) or, online, made there by `make`. The vegetation is only a candidate, so a tile that
/// fails is left out with a warning; only a cancel ends the run.
pub fn fetch_tiles(
    env: &mut AdapterEnv<'_>,
    dir: &Path,
    tiles: &[Listed],
    file_of: impl Fn(&Path, &Listed) -> PathBuf,
    mut make: impl FnMut(&mut AdapterEnv<'_>, &Listed, &Path) -> Result<(), Failed>,
) -> Result<Vec<PointCloudTile>, AdapterError> {
    let mut fetched = Vec::new();
    for tile in tiles {
        let path = file_of(dir, tile);
        let found = |path: PathBuf| PointCloudTile {
            record: PointCloudRecord {
                tile: tile.id.clone(),
                url: tile.url.clone(),
                published: tile.published,
            },
            path,
        };
        if let Some(held) = cached_tile(&path) {
            (env.progress)(note!("progress-point-cloud-cached", tile = &tile.id));
            fetched.push(found(held));
            continue;
        }
        if env.mode == FetchMode::Offline {
            continue;
        }
        (env.progress)(note!("progress-downloading", url = &tile.url));
        let made = std::fs::create_dir_all(dir)
            .map_err(|e| FetchError::Io(dir.to_path_buf(), e).into())
            .and_then(|()| make(env, tile, &path));
        match made {
            Ok(()) => fetched.push(found(path)),
            Err(Failed::Skip(FetchError::Cancelled) | Failed::Stop(FetchError::Cancelled)) => {
                return Err(FetchError::Cancelled.into());
            }
            Err(Failed::NotPublished) => (env.progress)(note!(
                "progress-point-cloud-not-published",
                tile = &tile.label
            )),
            Err(Failed::Skip(e)) => left_out(env, &tile.label, e),
            Err(Failed::Stop(e)) => {
                left_out(env, &tile.label, e);
                break;
            }
        }
    }
    Ok(fetched)
}

fn left_out(env: &mut AdapterEnv<'_>, label: &str, error: FetchError) {
    (env.progress)(note!(
        "warning-point-cloud-unavailable-skipped",
        tile = label,
        reason = Arg::error(error)
    ));
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;

    use super::*;

    #[test]
    fn a_file_is_a_cached_tile_a_folder_and_a_gap_are_none() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.laz");
        std::fs::write(&file, b"x").unwrap();
        std::fs::create_dir(dir.path().join("b.laz")).unwrap();
        assert_eq!(cached_tile(&file), Some(file.clone()));
        assert_eq!(cached_tile(&dir.path().join("b.laz")), None);
        assert_eq!(cached_tile(&dir.path().join("c.laz")), None);
    }

    #[test]
    fn every_download_has_a_part_of_its_own_and_old_leftovers_go() {
        let dir = tempfile::tempdir().unwrap();
        let tile = dir.path().join("a.laz");
        let old = dir.path().join("a.laz.1.0.part");
        let young = dir.path().join("a.laz.2.0.part");
        for file in [&old, &young] {
            std::fs::write(file, b"x").unwrap();
        }
        let long_ago = std::time::SystemTime::now() - STALE_PART_AGE * 2;
        std::fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        let (first, second) = (part_name(&tile), part_name(&tile));
        assert_ne!(first, second);
        assert_eq!(first.parent(), Some(dir.path()));
        assert!(first.extension().is_some_and(|e| e == "part"), "{first:?}");
        assert!(!old.exists());
        assert!(young.exists(), "another run may still write it");
    }

    /// Runs `fetch_tiles` over the tiles `ids` in `dir`; `make` writes the file or fails as
    /// `fail` says. Gives the ids of the tiles, the ids asked of `make` and the ids of the notes.
    fn run(
        dir: &Path,
        mode: FetchMode,
        ids: &[&str],
        fail: impl Fn(&str) -> Option<Failed>,
    ) -> (Result<Vec<String>, AdapterError>, Vec<String>, Vec<String>) {
        let tiles: Vec<Listed> = ids
            .iter()
            .map(|id| Listed::new(*id, format!("https://example.org/{id}"), None))
            .collect();
        let fetcher = MapFetcher::default();
        let regions = Registry::new();
        let cache = CacheDir::new(dir.join("cache"));
        let mut notes = Vec::new();
        let mut asked = Vec::new();
        let result = {
            let mut progress =
                |note: freemapper_adapter_api::note::Note| notes.push(note.id().to_string());
            let mut env = AdapterEnv {
                fetcher: &fetcher,
                regions: &regions,
                cache: &cache,
                mode,
                today: NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            fetch_tiles(
                &mut env,
                &dir.join("tiles"),
                &tiles,
                |dir, tile| dir.join(format!("{}.laz", tile.id)),
                |_, tile, path| {
                    asked.push(tile.id.clone());
                    match fail(&tile.id) {
                        Some(failed) => Err(failed),
                        None => {
                            std::fs::write(path, b"x").unwrap();
                            Ok(())
                        }
                    }
                },
            )
        };
        let result = result.map(|tiles| tiles.into_iter().map(|t| t.record.tile).collect());
        (result, asked, notes)
    }

    fn broken() -> FetchError {
        FetchError::NotFound("https://example.org/a".to_string())
    }

    #[test]
    fn a_tile_is_made_once_and_then_taken_from_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let (tiles, asked, _) = run(dir.path(), FetchMode::Online, &["a"], |_| None);
        assert_eq!(
            (tiles.unwrap(), asked),
            (vec!["a".into()], vec!["a".into()])
        );
        let (tiles, asked, notes) = run(dir.path(), FetchMode::Online, &["a"], |_| None);
        assert_eq!(tiles.unwrap(), ["a"]);
        assert!(asked.is_empty());
        assert_eq!(notes, ["progress-point-cloud-cached"]);
    }

    #[test]
    fn offline_takes_what_the_cache_holds_and_makes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        run(dir.path(), FetchMode::Online, &["a"], |_| None)
            .0
            .unwrap();
        let (tiles, asked, _) = run(dir.path(), FetchMode::Offline, &["a", "b"], |_| None);
        assert_eq!(tiles.unwrap(), ["a"]);
        assert!(asked.is_empty());
    }

    #[test]
    fn a_failing_tile_is_left_out_with_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let (tiles, asked, notes) = run(dir.path(), FetchMode::Online, &["a", "b"], |id| {
            (id == "a").then(|| Failed::Skip(broken()))
        });
        assert_eq!(tiles.unwrap(), ["b"]);
        assert_eq!(asked, ["a", "b"]);
        assert!(notes.contains(&"warning-point-cloud-unavailable-skipped".to_string()));
    }

    #[test]
    fn a_tile_that_is_not_published_is_said_without_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let (tiles, _, notes) = run(dir.path(), FetchMode::Online, &["a"], |_| {
            Some(Failed::NotPublished)
        });
        assert!(tiles.unwrap().is_empty());
        assert_eq!(
            notes,
            ["progress-downloading", "progress-point-cloud-not-published"]
        );
    }

    #[test]
    fn a_stop_asks_for_no_further_tile() {
        let dir = tempfile::tempdir().unwrap();
        let (tiles, asked, _) = run(dir.path(), FetchMode::Online, &["a", "b"], |_| {
            Some(Failed::Stop(broken()))
        });
        assert!(tiles.unwrap().is_empty());
        assert_eq!(asked, ["a"]);
    }

    #[test]
    fn a_cancel_ends_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let (tiles, asked, _) = run(dir.path(), FetchMode::Online, &["a", "b"], |_| {
            Some(Failed::Skip(FetchError::Cancelled))
        });
        assert!(matches!(
            tiles,
            Err(AdapterError::Fetch(FetchError::Cancelled))
        ));
        assert_eq!(asked, ["a"]);
    }
}
