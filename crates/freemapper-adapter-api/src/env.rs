// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a raster fetch gets from the engine.

use chrono::NaiveDate;

use crate::cache::CacheDir;
use crate::fetch::{FetchMode, Fetcher};
use crate::note::Note;
use crate::registry::Registry;

/// The surroundings of one fetch: how to download, which regions there are, where the cache
/// lies, what day it is and where to report. An adapter asks nothing else of the engine; above all it never reads the
/// clock itself, so a test can fix the day.
pub struct AdapterEnv<'a> {
    pub fetcher: &'a dyn Fetcher,
    /// The regions the program knows, for the questions of `geometry` (which tiles a provider
    /// publishes, whether the area reaches into another region).
    pub regions: &'a Registry,
    pub cache: &'a CacheDir,
    pub mode: FetchMode,
    /// The day the records of this fetch are dated with.
    pub today: NaiveDate,
    /// The surface model does not fit on the disk: it is not downloaded, and what is stored or
    /// cached of it stays.
    pub skip_surface: bool,
    /// Progress lines and warnings.
    pub progress: &'a mut dyn FnMut(Note),
}

impl<'a> AdapterEnv<'a> {
    /// These surroundings with `fetcher` in place of their own, for as long as the result
    /// lives: for a fetcher that wraps the one given (the hosts of a policy, a key in every
    /// address). Everything else stays, and the progress lines go where they went.
    pub fn with_fetcher<'b>(&'b mut self, fetcher: &'b dyn Fetcher) -> AdapterEnv<'b>
    where
        'a: 'b,
    {
        AdapterEnv {
            fetcher,
            regions: self.regions,
            cache: self.cache,
            mode: self.mode,
            today: self.today,
            skip_surface: self.skip_surface,
            progress: &mut *self.progress,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::MapFetcher;

    /// A fetcher that wraps the one of the surroundings takes its place and nothing else
    /// changes: the progress lines go where they went, the day and the cache stay.
    #[test]
    fn with_fetcher_changes_the_fetcher_alone() {
        let outer = MapFetcher::default();
        let inner = MapFetcher::default();
        inner.insert("https://a.example/x", b"inner".to_vec());
        let cache = CacheDir::new("a-cache".into());
        let registry = Registry::new();
        let mut lines = Vec::new();
        let mut progress = |note: Note| lines.push(note.id());
        let mut env = AdapterEnv {
            fetcher: &outer,
            regions: &registry,
            cache: &cache,
            mode: FetchMode::Offline,
            today: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            skip_surface: true,
            progress: &mut progress,
        };
        {
            let changed = env.with_fetcher(&inner);
            assert_eq!(
                changed.fetcher.get("https://a.example/x").unwrap(),
                b"inner"
            );
            assert_eq!(changed.mode, FetchMode::Offline);
            assert_eq!(
                changed.today,
                NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()
            );
            assert!(changed.skip_surface);
            assert_eq!(changed.cache.root(), cache.root());
            (changed.progress)(crate::note!("progress-no-point-clouds"));
        }
        assert!(env.fetcher.get("https://a.example/x").is_err());
        assert_eq!(lines, ["progress-no-point-clouds"]);
    }
}
