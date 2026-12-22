// SPDX-License-Identifier: AGPL-3.0-or-later

//! The API key of Datafordeler in the query of every request, and nowhere else. The services take
//! the key only as `apikey=` in the address, so the adapter builds its addresses without it and
//! this fetcher adds it just before the request goes out. An error that names the address leaves
//! it again without the key, so neither a message nor a log line can carry it.

use std::path::Path;

use chrono::NaiveDate;
use freemapper_adapter_api::auth::Password;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{ByteRange, Fetcher};
use freemapper_adapter_api::note::Note;

/// The environment variable that holds the key.
pub const KEY_ENV: &str = "FREEMAPPER_DK_TOKEN";

/// What a request without a key says.
const NO_KEY: &str = "no API key for Datafordeler: set FREEMAPPER_DK_TOKEN to a free API key \
    (made at datafordeler.dk, under IT systems, API key); without it a Danish map has no terrain \
    model and no orthophoto";

/// A fetcher that adds the key to every address.
pub struct KeyedFetcher<'a> {
    inner: &'a dyn Fetcher,
    key: Option<&'a Password>,
}

impl<'a> KeyedFetcher<'a> {
    pub fn new(inner: &'a dyn Fetcher, key: Option<&'a Password>) -> Self {
        Self { inner, key }
    }

    /// The address with `apikey=`, or the error that says the key is missing.
    fn keyed(&self, url: &str) -> Result<String, FetchError> {
        let key = self.key.ok_or_else(|| FetchError::Http {
            url: url.split('?').next().unwrap_or(url).to_string(),
            message: NO_KEY.to_string(),
        })?;
        let joint = if url.contains('?') { '&' } else { '?' };
        Ok(format!("{url}{joint}apikey={}", key.expose()))
    }

    /// `error` without the key, wherever it names it.
    fn clean(&self, error: FetchError) -> FetchError {
        let Some(key) = self.key.map(Password::expose).filter(|k| !k.is_empty()) else {
            return error;
        };
        let wipe = |text: String| text.replace(key, "<key>");
        match error {
            FetchError::Http { url, message } => FetchError::Http {
                url: wipe(url),
                message: wipe(message),
            },
            FetchError::Refused {
                url,
                status,
                detail,
            } => FetchError::Refused {
                url: wipe(url),
                status,
                detail: detail.map(wipe),
            },
            FetchError::NotFound(url) => FetchError::NotFound(wipe(url)),
            FetchError::TooLarge { url, limit_mb } => FetchError::TooLarge {
                url: wipe(url),
                limit_mb,
            },
            FetchError::RangeIgnored { url, range, status } => FetchError::RangeIgnored {
                url: wipe(url),
                range: wipe(range),
                status,
            },
            FetchError::CorruptArchive { url, message } => FetchError::CorruptArchive {
                url: wipe(url),
                message: wipe(message),
            },
            FetchError::CorruptExtract { url, message } => FetchError::CorruptExtract {
                url: wipe(url),
                message: wipe(message),
            },
            other => other,
        }
    }
}

impl Fetcher for KeyedFetcher<'_> {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        let keyed = self.keyed(url)?;
        self.inner.get(&keyed).map_err(|e| self.clean(e))
    }

    fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
        let keyed = self.keyed(url)?;
        self.inner.last_modified(&keyed).map_err(|e| self.clean(e))
    }

    fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
        let keyed = self.keyed(url)?;
        self.inner
            .get_range(&keyed, range)
            .map_err(|e| self.clean(e))
    }

    fn download_to(
        &self,
        url: &str,
        path: &Path,
        max_bytes: u64,
        progress: &mut dyn FnMut(Note),
    ) -> Result<(), FetchError> {
        let keyed = self.keyed(url)?;
        self.inner
            .download_to(&keyed, path, max_bytes, progress)
            .map_err(|e| self.clean(e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;

    fn key() -> Password {
        Password::new("secret0key".to_string())
    }

    #[test]
    fn the_key_goes_into_the_query_just_before_the_request() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            "https://a.example/x?service=WMS&apikey=secret0key",
            b"ok".to_vec(),
        );
        fetcher.insert("https://a.example/y?apikey=secret0key", b"ok".to_vec());
        let key = key();
        let keyed = KeyedFetcher::new(&fetcher, Some(&key));
        assert_eq!(keyed.get("https://a.example/x?service=WMS").unwrap(), b"ok");
        assert_eq!(keyed.get("https://a.example/y").unwrap(), b"ok");
    }

    #[test]
    fn an_error_names_the_address_without_the_key() {
        let fetcher = MapFetcher::default();
        let key = key();
        let keyed = KeyedFetcher::new(&fetcher, Some(&key));
        let error = keyed.get("https://a.example/missing?q=1").unwrap_err();
        let text = format!("{error} {error:?}");
        assert!(!text.contains("secret0key"), "{text}");
    }

    #[test]
    fn without_a_key_no_request_is_sent_and_the_error_names_the_variable() {
        let fetcher = MapFetcher::default();
        let keyed = KeyedFetcher::new(&fetcher, None);
        let error = keyed.get("https://a.example/x?service=WMS").unwrap_err();
        let text = error.to_string();
        assert!(text.contains("FREEMAPPER_DK_TOKEN"), "{text}");
        assert!(
            !text.contains("service=WMS"),
            "the query is left out: {text}"
        );
        assert!(fetcher.log.borrow().is_empty());
    }
}
