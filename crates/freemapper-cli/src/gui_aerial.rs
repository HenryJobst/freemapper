// SPDX-License-Identifier: AGPL-3.0-or-later

//! The aerial photos of the states as a background of the map in the native window: the WMS
//! services that the adapters name (`PreviewInfo`), asked for one tile at a time in the way the
//! page's Leaflet layer does (WMS 1.1.1, Web Mercator, 256 pixels). Two regions that name the same
//! service share a layer. Only an `https` service with a plain host name is used, as on the page.

use std::sync::Arc;

use freemapper::adapters::Names;
use freemapper::fetch::{Fetcher, PolicyFetcher, UrlPolicy};

use crate::gui_tiles::{Key, TileSource};
use crate::select::preview_origin;
use crate::text::{Lang, TEXTS, v};

/// Half the width of the Web Mercator world in metres.
const HALF_WORLD_M: f64 = 20_037_508.342_789_244;

/// An aerial photo service as an adapter declares it (`PreviewInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewInfo {
    /// The address of the WMS, without a query.
    pub(crate) wms: String,
    pub(crate) layer: String,
    /// `image/png` or `image/jpeg`.
    pub(crate) format: String,
    /// Further query parameters of the request, by name.
    pub(crate) params: Vec<(String, String)>,
    /// The credit; `{year}` stands for the current year.
    pub(crate) attribution: String,
    pub(crate) agency: String,
}

/// One aerial photo the map can show instead of OpenStreetMap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AerialLayer {
    /// What the choice shows: `Aerial photo Brandenburg/Berlin (LGB)`.
    pub(crate) name: String,
    pub(crate) preview: PreviewInfo,
    /// The hosts its tiles are asked from, redirects included: those of the first region that
    /// names the service.
    pub(crate) policy: UrlPolicy,
}

/// The policy the service of `preview` is asked under: `declared`, the one of its region, when
/// that names the host of the service; without one the host of the service alone. `None`: the
/// region does not name the host, or the address is none a request may go to.
fn policy_of(preview: &PreviewInfo, declared: Option<&UrlPolicy>) -> Option<UrlPolicy> {
    let origin = preview_origin(&preview.wms)?;
    match declared {
        Some(policy) => policy
            .check_url(&preview.wms)
            .is_ok()
            .then(|| policy.clone()),
        None => UrlPolicy::new([origin.trim_start_matches("https://")]).ok(),
    }
}

/// A region for [`layers_of`]: its names, its aerial photo and the policy of its adapter.
pub(crate) type Region = (Names, Option<PreviewInfo>, Option<UrlPolicy>);

/// The layers of the regions: one for each distinct service, in the order of the regions, named
/// after the regions that share it. A region without a usable service has none, and neither has
/// one whose policy does not name the host of its service.
pub(crate) fn layers_of(regions: &[Region], lang: &Lang) -> Vec<AerialLayer> {
    let code = lang.code();
    let mut groups: Vec<(PreviewInfo, UrlPolicy, Vec<&str>)> = Vec::new();
    for (names, preview, declared) in regions {
        let Some((preview, policy)) = preview
            .as_ref()
            .and_then(|p| Some((p, policy_of(p, declared.as_ref())?)))
        else {
            continue;
        };
        let name = names.in_lang(&code);
        match groups.iter_mut().find(|(known, _, _)| known == preview) {
            Some((_, _, states)) => states.push(name),
            None => groups.push((preview.clone(), policy, vec![name])),
        }
    }
    groups
        .into_iter()
        .map(|(preview, policy, states)| AerialLayer {
            name: TEXTS.text(
                lang,
                "page-layer-aerial-of",
                &[
                    ("state", v(states.join("/"))),
                    ("agency", v(&preview.agency)),
                ],
            ),
            preview,
            policy,
        })
        .collect()
}

/// The layers of all the regions freemapper supports.
pub(crate) fn all_layers(lang: &Lang) -> Vec<AerialLayer> {
    let regions: Vec<Region> = freemapper::adapters::registry()
        .adapters()
        .map(|adapter| {
            let info = adapter.info();
            let preview = info.preview.as_ref().map(|p| PreviewInfo {
                wms: p.wms.clone(),
                layer: p.layer.clone(),
                format: p.format.clone(),
                params: p.params.clone(),
                attribution: p.attribution.clone(),
                agency: p.agency.clone(),
            });
            (info.names.clone(), preview, adapter.policy().cloned())
        })
        .collect();
    layers_of(&regions, lang)
}

/// The credit of a layer, with the current year in it.
pub(crate) fn attribution(preview: &PreviewInfo, year: i32) -> String {
    preview.attribution.replace("{year}", &year.to_string())
}

/// The Web Mercator box (west, south, east, north in metres) of the tile `z/x/y`.
pub(crate) fn tile_bbox((z, x, y): Key) -> [f64; 4] {
    let size = 2.0 * HALF_WORLD_M / f64::from(1_u32 << z);
    let west = -HALF_WORLD_M + x as f64 * size;
    let north = HALF_WORLD_M - y as f64 * size;
    [west, north - size, west + size, north]
}

/// Percent-encodes what a query value may not carry; `,` `:` `/` stay, as in the page's requests.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b','
            | b':'
            | b'/' => out.push(char::from(byte)),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// The `GetMap` request for the tile `key` of `preview`, the same as the page's layer sends.
pub(crate) fn tile_url(preview: &PreviewInfo, key: Key) -> String {
    let [west, south, east, north] = tile_bbox(key);
    let mut query: Vec<(String, String)> = vec![
        ("service".into(), "WMS".into()),
        ("request".into(), "GetMap".into()),
        ("layers".into(), preview.layer.clone()),
        ("styles".into(), String::new()),
        ("format".into(), preview.format.clone()),
        ("transparent".into(), "false".into()),
        ("version".into(), "1.1.1".into()),
        ("width".into(), "256".into()),
        ("height".into(), "256".into()),
        ("srs".into(), "EPSG:3857".into()),
        ("bbox".into(), format!("{west},{south},{east},{north}")),
    ];
    query.extend(preview.params.iter().cloned());
    let joined: Vec<String> = query
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    let glue = if preview.wms.contains('?') { '&' } else { '?' };
    format!("{}{glue}{}", preview.wms, joined.join("&"))
}

/// Asks one URL; the bytes of the answer, or none when it failed.
pub(crate) type Getter = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// The tiles of one aerial photo service.
pub(crate) struct WmsSource {
    preview: PreviewInfo,
    get: Getter,
}

impl WmsSource {
    pub(crate) fn new(preview: PreviewInfo, get: Getter) -> Self {
        Self { preview, get }
    }

    /// The service of `layer` as the program asks it: through the guarded fetcher of the
    /// library, which reaches public addresses only and names freemapper in the `User-Agent`,
    /// held to the policy of the layer.
    pub(crate) fn real(layer: &AerialLayer) -> Self {
        let fetcher = freemapper::fetch::HttpFetcher::new();
        Self::held_to(layer.preview.clone(), layer.policy.clone(), fetcher)
    }

    /// The service asked through `fetcher` under `policy`: a tile is a request for an adapter
    /// and stays on its hosts, redirects included (ADR 0106).
    fn held_to(
        preview: PreviewInfo,
        policy: UrlPolicy,
        fetcher: impl Fetcher + Send + Sync + 'static,
    ) -> Self {
        let get = move |url: &str| PolicyFetcher::new(&fetcher, &policy).get(url).ok();
        Self::new(preview, Arc::new(get))
    }
}

impl TileSource for WmsSource {
    fn fetch(&self, key: Key) -> Option<Vec<u8>> {
        // No tile for an address outside the world.
        let (z, x, y) = key;
        let columns = 1_i64 << z;
        if !(0..=18).contains(&z) || !(0..columns).contains(&x) || !(0..columns).contains(&y) {
            return None;
        }
        (self.get)(&tile_url(&self.preview, key))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn names(en: &str, de: &str) -> Names {
        Names {
            en: en.to_string(),
            de: de.to_string(),
            pl: None,
            cs: None,
            fr: None,
            it: None,
        }
    }

    fn lgb() -> PreviewInfo {
        PreviewInfo {
            wms: "https://isk.geobasis-bb.de/mapproxy/dop20c/service/wms".to_string(),
            layer: "bebb_dop20c".to_string(),
            format: "image/jpeg".to_string(),
            params: Vec::new(),
            attribution: "© LGB {year}".to_string(),
            agency: "LGB".to_string(),
        }
    }

    #[test]
    fn the_first_tile_covers_the_world() {
        let b = tile_bbox((0, 0, 0));
        assert!((b[0] + HALF_WORLD_M).abs() < 1e-6 && (b[1] + HALF_WORLD_M).abs() < 1e-6);
        assert!((b[2] - HALF_WORLD_M).abs() < 1e-6 && (b[3] - HALF_WORLD_M).abs() < 1e-6);
    }

    #[test]
    fn a_tile_one_level_down_is_a_quarter_of_the_world() {
        // 1/1: the south-east quarter.
        let b = tile_bbox((1, 1, 1));
        assert!(b[0].abs() < 1e-6 && (b[1] + HALF_WORLD_M).abs() < 1e-6);
        assert!((b[2] - HALF_WORLD_M).abs() < 1e-6 && b[3].abs() < 1e-6);
    }

    #[test]
    fn the_request_is_a_get_map_of_the_layer() {
        let url = tile_url(&lgb(), (14, 8800, 5374));
        assert!(url.starts_with("https://isk.geobasis-bb.de/mapproxy/dop20c/service/wms?"));
        for part in [
            "service=WMS",
            "request=GetMap",
            "layers=bebb_dop20c",
            "styles=&",
            "format=image/jpeg",
            "version=1.1.1",
            "width=256",
            "height=256",
            "srs=EPSG:3857",
            "bbox=",
        ] {
            assert!(url.contains(part), "{part} missing in {url}");
        }
    }

    #[test]
    fn further_parameters_reach_the_request_and_are_encoded() {
        let mut preview = lgb();
        preview.params = vec![("time".into(), "2026".into()), ("x y".into(), "a&b".into())];
        let url = tile_url(&preview, (3, 4, 2));
        assert!(url.contains("&time=2026"), "{url}");
        assert!(url.contains("&x%20y=a%26b"), "{url}");
    }

    #[test]
    fn a_service_address_with_a_query_gets_an_ampersand() {
        let mut preview = lgb();
        preview.wms = "https://example.org/wms?map=dop".to_string();
        let url = tile_url(&preview, (3, 4, 2));
        assert!(
            url.starts_with("https://example.org/wms?map=dop&service=WMS"),
            "{url}"
        );
    }

    #[test]
    fn regions_with_the_same_service_share_one_layer() {
        let regions = vec![
            (names("Brandenburg", "Brandenburg"), Some(lgb()), None),
            (names("Berlin", "Berlin"), Some(lgb()), None),
        ];

        let layers = layers_of(&regions, &Lang::english());

        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].name, "Aerial photo Brandenburg/Berlin (LGB)");
    }

    #[test]
    fn the_names_follow_the_language() {
        let regions = vec![(names("Saxony", "Sachsen"), Some(lgb()), None)];
        let layers = layers_of(&regions, &TEXTS.parse_lang_arg("de").unwrap());
        assert!(layers[0].name.contains("Sachsen"), "{}", layers[0].name);
    }

    #[test]
    fn a_region_without_a_usable_service_has_no_layer() {
        let mut http = lgb();
        http.wms = "http://example.org/wms".to_string();
        let mut other = lgb();
        other.layer = "other".to_string();
        let regions = vec![
            (names("A", "A"), None, None),
            (names("B", "B"), Some(http), None),
            (names("C", "C"), Some(other), None),
        ];

        let layers = layers_of(&regions, &Lang::english());

        assert_eq!(layers.len(), 1);
        assert!(layers[0].name.contains('C'));
    }

    fn hosts(names: &[&str]) -> UrlPolicy {
        UrlPolicy::new(names.iter().copied()).unwrap()
    }

    /// A layer is asked under the policy of the region that names it (ADR 0106). A region
    /// whose policy does not name the host of its service has no layer, and a region without
    /// a policy is held to that one host.
    #[test]
    fn a_layer_carries_the_policy_of_its_region() {
        let mut other = lgb();
        other.layer = "other".to_string();
        let mut third = lgb();
        third.wms = "https://wms.example.org/dop".to_string();
        let declared = hosts(&["isk.geobasis-bb.de", "cdn.example.org"]);
        let regions = vec![
            (names("A", "A"), Some(lgb()), Some(declared.clone())),
            (
                names("B", "B"),
                Some(other),
                Some(hosts(&["b.example.org"])),
            ),
            (names("C", "C"), Some(third), None),
        ];

        let layers = layers_of(&regions, &Lang::english());

        assert_eq!(layers.len(), 2);
        assert!(layers[0].name.contains('A'));
        assert_eq!(layers[0].policy, declared);
        assert!(layers[1].name.contains('C'));
        assert_eq!(layers[1].policy, hosts(&["wms.example.org"]));
    }

    /// The service of every region of the program is on a host its adapter names, so no
    /// region loses its layer to the rule above.
    #[test]
    fn every_service_of_the_registry_is_on_a_host_of_its_adapter() {
        for adapter in freemapper::adapters::registry().adapters() {
            let info = adapter.info();
            let Some(preview) = info.preview.as_ref() else {
                continue;
            };
            let policy = adapter.policy().expect("a built-in adapter has a policy");
            assert_eq!(policy.check_url(&preview.wms), Ok(()), "{}", info.names.en);
        }
    }

    /// What a fetcher was asked and the hosts of the policies it was bound to.
    #[derive(Default)]
    struct Noted {
        asked: Mutex<Vec<String>>,
        bound: Mutex<Vec<Vec<String>>>,
    }

    struct Noting(Arc<Noted>);

    impl Fetcher for Noting {
        fn get(&self, url: &str) -> Result<Vec<u8>, freemapper::fetch::FetchError> {
            self.0.asked.lock().unwrap().push(url.to_string());
            Ok(b"picture".to_vec())
        }

        fn bound_to(&self, policy: &UrlPolicy) -> Option<Box<dyn Fetcher + '_>> {
            let hosts = policy.hosts().map(str::to_string).collect();
            self.0.bound.lock().unwrap().push(hosts);
            None
        }
    }

    /// The tiles go through a fetcher bound to the policy of the layer, so a redirect stays on
    /// its hosts and on `https`; a service off those hosts is not asked.
    #[test]
    fn a_tile_is_asked_under_the_policy_of_its_layer() {
        let noted = Arc::new(Noted::default());
        let source = WmsSource::held_to(
            lgb(),
            hosts(&["isk.geobasis-bb.de"]),
            Noting(Arc::clone(&noted)),
        );
        assert_eq!(source.fetch((14, 8800, 5374)), Some(b"picture".to_vec()));
        assert_eq!(
            *noted.asked.lock().unwrap(),
            [tile_url(&lgb(), (14, 8800, 5374))]
        );
        assert_eq!(*noted.bound.lock().unwrap(), [["isk.geobasis-bb.de"]]);

        let elsewhere = WmsSource::held_to(
            lgb(),
            hosts(&["other.example.org"]),
            Noting(Arc::clone(&noted)),
        );
        assert_eq!(elsewhere.fetch((14, 8800, 5374)), None);
        assert_eq!(noted.asked.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_credit_carries_the_year() {
        assert_eq!(attribution(&lgb(), 2026), "© LGB 2026");
    }

    #[test]
    fn the_registry_offers_layers() {
        let layers = all_layers(&Lang::english());
        assert!(!layers.is_empty());
        assert!(layers.iter().all(|l| l.preview.wms.starts_with("https://")));
    }

    #[test]
    fn the_source_asks_the_service_for_the_tile() {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        let source = WmsSource::new(
            lgb(),
            Arc::new(move |url| {
                log.lock().unwrap().push(url.to_string());
                Some(b"picture".to_vec())
            }),
        );

        assert_eq!(source.fetch((14, 8800, 5374)), Some(b"picture".to_vec()));

        let asked = asked.lock().unwrap();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0], tile_url(&lgb(), (14, 8800, 5374)));
    }

    #[test]
    fn an_address_outside_the_world_is_not_asked_for() {
        let asked = Arc::new(Mutex::new(0));
        let count = Arc::clone(&asked);
        let source = WmsSource::new(
            lgb(),
            Arc::new(move |_| {
                *count.lock().unwrap() += 1;
                Some(Vec::new())
            }),
        );

        assert_eq!(source.fetch((3, -1, 2)), None);
        assert_eq!(source.fetch((3, 8, 2)), None);
        assert_eq!(source.fetch((3, 1, 9)), None);
        assert_eq!(*asked.lock().unwrap(), 0);
    }

    #[test]
    fn a_failed_request_is_no_tile() {
        let source = WmsSource::new(lgb(), Arc::new(|_| None));
        assert_eq!(source.fetch((3, 1, 2)), None);
    }
}
