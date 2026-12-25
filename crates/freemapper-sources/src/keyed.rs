// SPDX-License-Identifier: AGPL-3.0-or-later

//! The API key of a service in the query of every request, and nowhere else. Some services
//! (Datafordeler in Denmark, the National Land Survey of Finland) take the key only in the address,
//! so their adapters build the addresses without it and [`KeyedFetcher`] adds it at the last step.
//! It is taken out of every error before it reaches a message, a log or a file. The answers are
//! scrubbed as well: a service may repeat the request in an exception report or on a 404 page, and
//! a reader quotes the start of such an answer in its error.

use std::path::Path;

use chrono::NaiveDate;
use freemapper_adapter_api::auth::Password;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{ByteRange, Fetcher};
use freemapper_adapter_api::note::Note;

/// A service that wants a key in the address.
pub struct KeyService {
    /// The name of the parameter that carries the key.
    pub parameter: &'static str,
    /// What to tell a person who has set no key: which variable, and where the key is made.
    pub missing: &'static str,
}

/// A fetcher that adds the key to every address.
pub struct KeyedFetcher<'a> {
    service: &'static KeyService,
    inner: &'a dyn Fetcher,
    key: Option<&'a Password>,
}

impl<'a> KeyedFetcher<'a> {
    pub fn new(
        service: &'static KeyService,
        inner: &'a dyn Fetcher,
        key: Option<&'a Password>,
    ) -> Self {
        Self {
            service,
            inner,
            key,
        }
    }

    /// The key as it stands in an address: everything but the unreserved characters of RFC 3986
    /// is percent-encoded.
    fn encoded(key: &str) -> String {
        key.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    char::from(b).to_string()
                }
                other => format!("%{other:02X}"),
            })
            .collect()
    }

    /// The forms of the key that can turn up in an answer or an error: as it stands in an
    /// address and as it is.
    fn forms(&self) -> Vec<String> {
        let Some(key) = self.key.map(Password::expose).filter(|k| !k.is_empty()) else {
            return Vec::new();
        };
        let encoded = Self::encoded(key);
        if encoded == key {
            vec![key.to_string()]
        } else {
            vec![encoded, key.to_string()]
        }
    }

    /// `bytes` of an answer without the key.
    fn scrub(&self, bytes: Vec<u8>) -> Vec<u8> {
        let mut bytes = bytes;
        for form in self.forms() {
            let needle = form.as_bytes();
            let mut at = 0;
            while let Some(found) = bytes[at..]
                .windows(needle.len())
                .position(|window| window == needle)
            {
                let start = at + found;
                bytes.splice(start..start + needle.len(), b"<key>".iter().copied());
                at = start + b"<key>".len();
            }
        }
        bytes
    }

    /// The address with the key, or the error that says the key is missing.
    fn keyed(&self, url: &str) -> Result<String, FetchError> {
        let key = self.key.ok_or_else(|| FetchError::Http {
            url: url.split('?').next().unwrap_or(url).to_string(),
            message: self.service.missing.to_string(),
        })?;
        let joint = if url.contains('?') { '&' } else { '?' };
        Ok(format!(
            "{url}{joint}{}={}",
            self.service.parameter,
            Self::encoded(key.expose())
        ))
    }

    /// `error` without the key, wherever it names it.
    fn clean(&self, error: FetchError) -> FetchError {
        let forms = self.forms();
        if forms.is_empty() {
            return error;
        }
        let wipe = |text: String| {
            forms
                .iter()
                .fold(text, |text, form| text.replace(form.as_str(), "<key>"))
        };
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
        match self.inner.get(&keyed) {
            Ok(bytes) => Ok(self.scrub(bytes)),
            Err(error) => Err(self.clean(error)),
        }
    }

    fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
        let keyed = self.keyed(url)?;
        match self.inner.post_json(&keyed, body) {
            Ok(bytes) => Ok(self.scrub(bytes)),
            Err(error) => Err(self.clean(error)),
        }
    }

    fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
        let keyed = self.keyed(url)?;
        self.inner.last_modified(&keyed).map_err(|e| self.clean(e))
    }

    fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
        let keyed = self.keyed(url)?;
        match self.inner.get_range(&keyed, range) {
            Ok(bytes) => Ok(self.scrub(bytes)),
            Err(error) => Err(self.clean(error)),
        }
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

    const SERVICE: KeyService = KeyService {
        parameter: "api-key",
        missing: "no key: set FREEMAPPER_TEST_TOKEN",
    };
    use freemapper_adapter_api::testing::MapFetcher;

    fn key() -> Password {
        Password::new("secret0key".to_string())
    }

    #[test]
    fn the_key_goes_into_the_query_just_before_the_request() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            "https://a.example/x?service=WMS&api-key=secret0key",
            b"ok".to_vec(),
        );
        fetcher.insert("https://a.example/y?api-key=secret0key", b"ok".to_vec());
        let key = key();
        let keyed = KeyedFetcher::new(&SERVICE, &fetcher, Some(&key));
        assert_eq!(keyed.get("https://a.example/x?service=WMS").unwrap(), b"ok");
        assert_eq!(keyed.get("https://a.example/y").unwrap(), b"ok");
    }

    #[test]
    fn an_error_names_the_address_without_the_key() {
        let fetcher = MapFetcher::default();
        let key = key();
        let keyed = KeyedFetcher::new(&SERVICE, &fetcher, Some(&key));
        let error = keyed.get("https://a.example/missing?q=1").unwrap_err();
        let text = format!("{error} {error:?}");
        assert!(!text.contains("secret0key"), "{text}");
    }

    #[test]
    fn an_answer_that_repeats_the_request_comes_back_without_the_key() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            "https://a.example/x?api-key=secret0key",
            b"<Exception>bad request https://a.example/x?api-key=secret0key (key secret0key)</Exception>"
                .to_vec(),
        );
        let key = key();
        let keyed = KeyedFetcher::new(&SERVICE, &fetcher, Some(&key));
        let body = String::from_utf8(keyed.get("https://a.example/x").unwrap()).unwrap();
        assert!(!body.contains("secret0key"), "{body}");
        assert_eq!(
            body,
            "<Exception>bad request https://a.example/x?api-key=<key> (key <key>)</Exception>"
        );
    }

    #[test]
    fn a_key_with_other_characters_is_percent_encoded_in_the_address_and_scrubbed_in_both_forms() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            "https://a.example/x?api-key=ab%26c%3Dd",
            b"seen ab%26c%3Dd and ab&c=d".to_vec(),
        );
        let key = Password::new("ab&c=d".to_string());
        let keyed = KeyedFetcher::new(&SERVICE, &fetcher, Some(&key));
        assert_eq!(
            keyed.get("https://a.example/x").unwrap(),
            b"seen <key> and <key>"
        );
        assert_eq!(KeyedFetcher::encoded("a-b_c.d~E9"), "a-b_c.d~E9");
    }

    #[test]
    fn without_a_key_no_request_is_sent_and_the_error_names_the_variable() {
        let fetcher = MapFetcher::default();
        let keyed = KeyedFetcher::new(&SERVICE, &fetcher, None);
        let error = keyed.get("https://a.example/x?service=WMS").unwrap_err();
        let text = error.to_string();
        assert!(text.contains("FREEMAPPER_TEST_TOKEN"), "{text}");
        assert!(
            !text.contains("service=WMS"),
            "the query is left out: {text}"
        );
        assert!(fetcher.log.borrow().is_empty());
    }

    use std::cell::RefCell;

    /// Answers every call with a body that repeats the address, and remembers the addresses.
    #[derive(Default)]
    struct Spy {
        asked: RefCell<Vec<String>>,
    }

    impl Fetcher for Spy {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            Ok(Vec::new())
        }

        fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            Ok(NaiveDate::from_ymd_opt(2026, 5, 17))
        }

        fn get_range(&self, url: &str, _range: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            Ok(format!("a {url} b {url} c").into_bytes())
        }

        fn download_to(
            &self,
            url: &str,
            _path: &Path,
            _max_bytes: u64,
            _progress: &mut dyn FnMut(Note),
        ) -> Result<(), FetchError> {
            self.asked.borrow_mut().push(url.to_string());
            Err(FetchError::Http {
                url: url.to_string(),
                message: format!("refused {url}"),
            })
        }
    }

    #[test]
    fn every_kind_of_request_gets_the_key_and_loses_it_again() {
        let spy = Spy::default();
        let key = key();
        let keyed = KeyedFetcher::new(&SERVICE, &spy, Some(&key));
        assert_eq!(
            keyed.last_modified("https://a.example/f").unwrap(),
            NaiveDate::from_ymd_opt(2026, 5, 17)
        );
        // The answer repeats the address twice; both copies lose the key.
        let body = keyed
            .get_range("https://a.example/g", ByteRange::Last(4))
            .unwrap();
        assert_eq!(
            String::from_utf8(body).unwrap(),
            "a https://a.example/g?api-key=<key> b https://a.example/g?api-key=<key> c"
        );
        let error = keyed
            .download_to("https://a.example/h", Path::new("unused"), 10, &mut |_| {})
            .unwrap_err()
            .to_string();
        assert!(!error.contains("secret0key"), "{error}");
        let asked = spy.asked.borrow();
        assert_eq!(asked.len(), 3);
        assert!(
            asked.iter().all(|u| u.ends_with("?api-key=secret0key")),
            "{asked:?}"
        );
    }

    #[test]
    fn a_key_inside_the_marker_is_scrubbed_once_and_the_scrub_ends() {
        let spy = Spy::default();
        let odd = Password::new("key".to_string());
        let keyed = KeyedFetcher::new(&SERVICE, &spy, Some(&odd));
        let body = keyed
            .get_range("https://a.example/x", ByteRange::Last(1))
            .unwrap();
        assert_eq!(
            String::from_utf8(body).unwrap(),
            "a https://a.example/x?api-<key>=<key> b https://a.example/x?api-<key>=<key> c"
        );
    }

    #[test]
    fn a_json_post_carries_the_key_and_the_answer_comes_back_without_it() {
        use std::cell::RefCell;
        struct Echo(RefCell<Vec<String>>);
        impl Fetcher for Echo {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                Err(FetchError::NotFound(url.to_string()))
            }
            fn post_json(&self, url: &str, body: &str) -> Result<Vec<u8>, FetchError> {
                self.0.borrow_mut().push(format!("{url}|{body}"));
                Ok(format!("job at {url}").into_bytes())
            }
        }
        let echo = Echo(RefCell::new(Vec::new()));
        let key = key();
        let keyed = KeyedFetcher::new(&SERVICE, &echo, Some(&key));
        let answer = keyed.post_json("https://a.example/run", "{}").unwrap();
        let answer = String::from_utf8(answer).unwrap();
        assert!(answer.starts_with("job at https://a.example/run?") && answer.ends_with("<key>"));
        assert!(!answer.contains("secret0key"));
        let sent = echo.0.borrow();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].starts_with("https://a.example/run?"), "{sent:?}");
        assert!(sent[0].contains("secret0key") && sent[0].ends_with("|{}"));
    }
}
