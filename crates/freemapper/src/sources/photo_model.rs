// SPDX-License-Identifier: AGPL-3.0-or-later

//! The download of the photo model (`derive/photo_model.rs`): one ONNX file, an asset of the
//! GitHub release `models`, shared by all projects in the cache. It is the IGN's
//! `FLAIR-INC_rgb_15cl_resnet34-unet` (Etalab 2.0), converted to ONNX.

use std::io::BufRead as _;
use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::STALE_PART_AGE;
use freemapper_adapter_api::fetch::download_with_retries;
use freemapper_adapter_api::fs::fresh_part_name;
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
use sha2::{Digest as _, Sha256};

use crate::fetch::{Cache, FetchError, Fetcher};
use crate::note::{Note, note};
use crate::space::{Part, Store};

use freemapper_adapter_api::records::EstimateItem;

pub const MODEL_URL: &str = "https://github.com/HenryJobst/freemapper/releases/download/models/freemapper-photo-flair-r34.onnx";
const FILE_NAME: &str = "freemapper-photo-flair-r34.onnx";
/// Of the file of [`MODEL_URL`], 97 748 840 bytes.
const SHA256: &str = "c7d19b6b7e3864ae1fba5966c85d4c3c269d1c226cd1f880d15c909d73ffc4b7";
/// The size the estimate and the progress line show.
const MODEL_MB: f64 = 98.0;
/// The length of the file; one of another length is damaged.
pub(crate) const SIZE: u64 = 97_748_840;
const MAX_BYTES: u64 = 110_000_000;
/// The hosts of a release download of GitHub, the redirect included (those of `freemapper
/// update`).
const HOSTS: [&str; 3] = [
    "github.com",
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];

/// Where the model lies: `<cache>/models/`.
pub fn model_path(cache: &Cache) -> PathBuf {
    cache.root().join("models").join(FILE_NAME)
}

/// The path of the model when the cache has it with the bytes of [`SHA256`]. A file of its
/// length with other bytes is deleted, so the next online fetch loads it again.
pub fn verified_model(cache: &Cache) -> Option<PathBuf> {
    let path = model_path(cache);
    if !is_whole(&path, SIZE) {
        return None;
    }
    if sha256_of(&path).ok()? != SHA256 {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some(path)
}

/// The SHA-256 of the file at `path`, in hex.
fn sha256_of(path: &Path) -> std::io::Result<String> {
    let mut reader = std::io::BufReader::with_capacity(1 << 16, std::fs::File::open(path)?);
    let mut hasher = Sha256::new();
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            break;
        }
        hasher.update(chunk);
        let read = chunk.len();
        reader.consume(read);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// The model as a download of the estimate; none when the cache has it.
pub fn estimate_item(cache: &Cache) -> Option<EstimateItem> {
    (!is_whole(&model_path(cache), SIZE)).then(|| EstimateItem {
        what: "aerial photo model of the IGN (shared by all projects)".to_string(),
        megabytes: MODEL_MB,
        cached: false,
        part: Part::PhotoModel,
        store: Store::Cache,
    })
}

/// Whether the file at `path` has `size` bytes; a damaged one counts as missing.
fn is_whole(path: &Path, size: u64) -> bool {
    std::fs::metadata(path).is_ok_and(|file| file.is_file() && file.len() == size)
}

/// The path of the model, downloaded if the cache has none. `Ok(None)`: `offline` and not there.
pub fn fetch_model(
    cache: &Cache,
    fetcher: &dyn Fetcher,
    offline: bool,
    progress: &mut dyn FnMut(Note),
) -> Result<Option<PathBuf>, FetchError> {
    fetch_checked(&model_path(cache), SIZE, SHA256, fetcher, offline, progress)
}

/// [`fetch_model`] into `path`, for a file with the checksum `sha256`. A file at `path` has been
/// checked before it got its name, so only its length of `size` bytes is compared here; derive checks the bytes again
/// ([`verified_model`]).
fn fetch_checked(
    path: &Path,
    size: u64,
    sha256: &str,
    fetcher: &dyn Fetcher,
    offline: bool,
    progress: &mut dyn FnMut(Note),
) -> Result<Option<PathBuf>, FetchError> {
    if is_whole(path, size) {
        return Ok(Some(path.to_path_buf()));
    }
    if offline {
        return Ok(None);
    }
    let io = |at: &Path| {
        let at = at.to_path_buf();
        move |e| FetchError::Io(at, e)
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io(dir))?;
        freemapper_fs::remove_stale_cache_parts(dir, STALE_PART_AGE);
    }
    progress(note!(
        "progress-photo-model",
        megabytes = format!("{MODEL_MB:.0}")
    ));
    let policy = UrlPolicy::new(HOSTS).expect("the hosts are DNS names");
    let part = fresh_part_name(path);
    let fetcher = PolicyFetcher::new(fetcher, &policy);
    let result =
        download_with_retries(&fetcher, MODEL_URL, &part, MAX_BYTES, progress).and_then(|()| {
            let found = sha256_of(&part).map_err(io(&part))?;
            if found != sha256 {
                return Err(FetchError::ChecksumMismatch {
                    url: MODEL_URL.to_string(),
                });
            }
            freemapper_fs::rename_cache_file(&part, path)
                .map_err(|(path, e)| FetchError::Io(path, e))
        });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result.map(|()| Some(path.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::testing::MapFetcher;

    use super::*;

    /// SHA-256 of `model`.
    const OF_MODEL: &str = "9372c470eeadd5ecd9c3c74c2b3cb633f8e2f2fad799250a0f70d652b6b825e4";

    fn cache() -> (tempfile::TempDir, Cache) {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().to_path_buf());
        (dir, cache)
    }

    #[test]
    fn a_downloaded_model_gets_its_name() {
        let (_dir, cache) = cache();
        let fetcher = MapFetcher::default();
        fetcher.insert(MODEL_URL, b"model".to_vec());
        let path = model_path(&cache);
        let got = fetch_checked(&path, 5, OF_MODEL, &fetcher, false, &mut |_| {}).unwrap();
        assert_eq!(got, Some(path.clone()));
        assert_eq!(std::fs::read(path).unwrap(), b"model");
    }

    /// A file of `length` bytes at the model's place, without writing them.
    fn put_model(cache: &Cache, length: u64) -> PathBuf {
        let path = model_path(cache);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::File::create(&path)
            .unwrap()
            .set_len(length)
            .unwrap();
        path
    }

    #[test]
    fn a_present_model_is_not_downloaded_again() {
        let (_dir, cache) = cache();
        let path = put_model(&cache, SIZE);
        let fetcher = MapFetcher::default();
        let got = fetch_model(&cache, &fetcher, false, &mut |_| {}).unwrap();
        assert_eq!(got, Some(path));
        assert_eq!(fetcher.calls.get(), 0);
        assert_eq!(estimate_item(&cache), None);
    }

    #[test]
    fn a_damaged_model_counts_as_missing() {
        let (_dir, cache) = cache();
        put_model(&cache, 5);
        let fetcher = MapFetcher::default();
        assert_eq!(
            fetch_model(&cache, &fetcher, true, &mut |_| {}).unwrap(),
            None
        );
        assert!(estimate_item(&cache).is_some());
        fetcher.insert(MODEL_URL, b"model".to_vec());
        let path = model_path(&cache);
        std::fs::write(&path, b"mod").unwrap();
        fetch_checked(&path, 5, OF_MODEL, &fetcher, false, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"model");
    }

    #[test]
    fn the_part_of_another_run_is_left_alone_and_a_stale_one_removed() {
        let (_dir, cache) = cache();
        let path = model_path(&cache);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let other = path.with_extension("part");
        std::fs::write(&other, b"half").unwrap();
        let stale = path.with_extension("1.0.part");
        std::fs::File::create(&stale)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert(MODEL_URL, b"model".to_vec());
        fetch_checked(&path, 5, OF_MODEL, &fetcher, false, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(other).unwrap(), b"half");
        assert!(!stale.exists());
    }

    #[test]
    fn a_broken_connection_is_tried_again() {
        let (_dir, cache) = cache();
        let fetcher = MapFetcher::default();
        fetcher.insert(MODEL_URL, b"model".to_vec());
        fetcher.flaky.borrow_mut().insert(MODEL_URL.to_string(), 1);
        let path = model_path(&cache);
        fetch_checked(&path, 5, OF_MODEL, &fetcher, false, &mut |_| {}).unwrap();
        assert!(path.is_file());
    }

    #[test]
    fn a_wrong_checksum_removes_the_file() {
        let (_dir, cache) = cache();
        let fetcher = MapFetcher::default();
        fetcher.insert(MODEL_URL, b"something else".to_vec());
        let error = fetch_model(&cache, &fetcher, false, &mut |_| {}).unwrap_err();
        assert!(
            matches!(error, FetchError::ChecksumMismatch { .. }),
            "{error}"
        );
        let models = model_path(&cache).parent().unwrap().to_path_buf();
        assert_eq!(std::fs::read_dir(models).unwrap().count(), 0);
    }

    #[test]
    fn offline_without_a_model_is_none() {
        let (_dir, cache) = cache();
        let fetcher = MapFetcher::default();
        assert_eq!(
            fetch_model(&cache, &fetcher, true, &mut |_| {}).unwrap(),
            None
        );
        assert_eq!(fetcher.calls.get(), 0);
        assert!(estimate_item(&cache).is_some());
    }
}
