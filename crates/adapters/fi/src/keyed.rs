// SPDX-License-Identifier: AGPL-3.0-or-later

//! The API key of the National Land Survey of Finland, added to every address by
//! [`freemapper_sources::keyed`].

use freemapper_adapter_api::auth::Password;
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_sources::keyed::{KeyService, KeyedFetcher};

/// The environment variable that holds the key.
pub const KEY_ENV: &str = "FREEMAPPER_FI_TOKEN";

const SERVICE: KeyService = KeyService {
    parameter: "api-key",
    missing: "no API key for the National Land Survey of Finland: set FREEMAPPER_FI_TOKEN \
        to a free API key (made in the service My Account, Oma tili, of maanmittauslaitos.fi); without \
        it a Finnish map has no terrain model, no orthophoto and no buildings",
};

/// `inner` with `key` in every address.
pub fn keyed<'a>(inner: &'a dyn Fetcher, key: Option<&'a Password>) -> KeyedFetcher<'a> {
    KeyedFetcher::new(&SERVICE, inner, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;

    #[test]
    fn the_key_goes_into_the_parameter_of_the_service_and_its_absence_is_explained() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &format!("https://a.example/x?{}=k1", "api-key"),
            b"ok".to_vec(),
        );
        let key = Password::new("k1".to_string());
        let answer = keyed(&fetcher, Some(&key)).get("https://a.example/x");
        assert_eq!(answer.unwrap(), b"ok");
        let error = keyed(&fetcher, None).get("https://a.example/x");
        assert!(error.unwrap_err().to_string().contains(KEY_ENV));
    }
}
