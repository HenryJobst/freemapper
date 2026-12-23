// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of Finland (ADR 0279): the protected areas of the Finnish
//! Environment Institute (Syke) and the protected cultural heritage of the Finnish Heritage
//! Agency (Museovirasto). Both are GeoServers that need no key and answer GeoJSON, so the key of
//! the National Land Survey never goes to them.
//!
//! A box is asked as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`; with `srsName=EPSG:4326`
//! the shapes come back longitude first. One request reads a whole layer of the map area: at most
//! 10 000 features.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo, ProtectedObjectKind,
    Wording,
};
use geo_types::{Geometry, Rect};
use serde_json::{Value, json};

/// The credit line of the protected areas: the institute as the source.
pub const CREDIT_NATURE: &str = "Lähde: Suomen ympäristökeskus (CC BY 4.0)";

/// The credit line of the protected cultural heritage.
pub const CREDIT_HERITAGE: &str = "Lähde: Museovirasto (CC BY 4.0)";

/// The GeoServer of the protected areas.
pub(crate) const NATURE_WFS: &str = "https://paikkatiedot.ymparisto.fi/geoserver/inspire_ps/wfs";

/// The GeoServer of the protected cultural heritage.
pub(crate) const HERITAGE_WFS: &str =
    "https://geoserver.museovirasto.fi/geoserver/rajapinta_suojellut/wfs";

/// The hosts of the two services.
pub const HOSTS: [&str; 2] = ["paikkatiedot.ymparisto.fi", "geoserver.museovirasto.fi"];

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The most features of one layer one map reads.
const MAX_FEATURES: usize = 10_000;

/// The Natura 2000 layers: sites of community importance and special protection areas, and the
/// proposed sites.
const NATURA_LAYERS: [&str; 3] = [
    "inspire_ps:PS.ProtectedSitesSpecialAreaOfConservation",
    "inspire_ps:PS.ProtectedSitesSpecialProtectionArea",
    "inspire_ps:PS.ProtectedSitesProposedSiteOfCommunityImportance",
];

/// The layers of the nature reserves and the wilderness areas.
const RESERVE_LAYERS: [&str; 3] = [
    "inspire_ps:PS.ProtectedSitesValtionOmistamaLuonnonsuojelualue",
    "inspire_ps:PS.ProtectedSitesYksityistenMaillaOlevaLuonnonsuojelualue",
    "inspire_ps:PS.ProtectedSitesEramaaAlue",
];

/// The layers of the heritage and the kind the notes give what they hold: the notes count the
/// findings of one kind.
const HERITAGE_LAYERS: [(&str, &str); 10] = [
    ("muinaisjaannos_alue", "Muinaisjäännös"),
    ("muinaisjaannos_piste", "Muinaisjäännös"),
    (
        "rky_alue",
        "Valtakunnallisesti merkittävä rakennettu kulttuuriympäristö (RKY)",
    ),
    (
        "rky_piste",
        "Valtakunnallisesti merkittävä rakennettu kulttuuriympäristö (RKY)",
    ),
    (
        "rky_viiva",
        "Valtakunnallisesti merkittävä rakennettu kulttuuriympäristö (RKY)",
    ),
    ("maailmanperinto_alue", "Maailmanperintökohde"),
    ("maailmanperinto_piste", "Maailmanperintökohde"),
    ("suojellut_rakennukset_alue", "Suojeltu rakennus"),
    ("suojellut_rakennukset_piste", "Suojeltu rakennus"),
    (
        "muu_kulttuuriperintokohde_piste",
        "Muu kulttuuriperintökohde",
    ),
];

/// The sources of Finland.
pub fn sources() -> Vec<Box<dyn PermitSource>> {
    vec![
        Box::new(Nature {
            info: PermitSourceInfo {
                key: "syke-suojelualueet",
                label: Wording {
                    en: "Finnish Environment Institute (protected areas)",
                    de: "Finnisches Umweltinstitut Syke (Schutzgebiete)",
                },
                what: Wording {
                    en: "Natura 2000 areas, nature reserves of the State and of private land and \
                         wilderness areas",
                    de: "Natura-2000-Gebiete, Naturschutzgebiete des Staates und privater Flächen \
                         und Wildnisgebiete",
                },
                credit: CREDIT_NATURE,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "the national parks and nature reserves are in the layer of the State's \
                         land only where the register holds them; the municipalities, the \
                         landscape protection and the owners of forest (Metsähallitus and \
                         private) are not in this source",
                    de: "die Nationalparks und Naturschutzgebiete stehen nur dort in der Ebene \
                         der Staatsflächen, wo das Register sie führt; die Gemeinden, der \
                         Landschaftsschutz und die Waldeigentümer (Metsähallitus und Private) \
                         stehen nicht in dieser Quelle",
                }),
                layers: &["natura", "reserves"],
                sections: &[PermitSection::ProtectedObjects],
                offices: None,
            },
        }),
        Box::new(Heritage {
            info: PermitSourceInfo {
                key: "mv-kulttuuriperinto",
                label: Wording {
                    en: "Finnish Heritage Agency (protected cultural heritage)",
                    de: "Museovirasto (geschütztes Kulturerbe)",
                },
                what: Wording {
                    en: "ancient monuments, nationally significant built cultural environments \
                         (RKY), World Heritage sites and protected buildings",
                    de: "Bodendenkmäler, national bedeutende Kulturumgebungen (RKY), \
                         Welterbestätten und geschützte Gebäude",
                },
                credit: CREDIT_HERITAGE,
                note: None,
                sampled: false,
                gaps: Some(Wording {
                    en: "buildings protected by a plan of the municipality, regional and local \
                         heritage and the finds that are not registered are not in this source; \
                         at most 10 000 objects of one layer are read",
                    de: "durch einen Plan der Gemeinde geschützte Gebäude, regionales und \
                         örtliches Erbe und nicht erfasste Funde stehen nicht in dieser Quelle; \
                         von einer Ebene werden höchstens 10 000 Objekte gelesen",
                }),
                layers: &[
                    "ancient",
                    "ancient-points",
                    "rky",
                    "rky-points",
                    "rky-lines",
                    "world",
                    "world-points",
                    "buildings",
                    "building-points",
                    "other-points",
                ],
                sections: &[PermitSection::Monuments],
                offices: None,
            },
        }),
    ]
}

/// The URL of the features of `type_name` at `service` inside `bbox` (WGS 84): the box latitude
/// first as the URN form takes it, the answer longitude first.
fn box_url(service: &str, type_name: &str, bbox: &Rect<f64>) -> String {
    format!(
        "{service}?service=WFS&version=2.0.0&request=GetFeature&typeNames={type_name}\
         &outputFormat=application/json&srsName=EPSG:4326&count={MAX_FEATURES}\
         &bbox={:.6},{:.6},{:.6},{:.6},urn:ogc:def:crs:EPSG::4326",
        bbox.min().y,
        bbox.min().x,
        bbox.max().y,
        bbox.max().x,
    )
}

/// The features of one answer. The service answers an error as XML.
fn read_page(url: &str, bytes: &[u8]) -> Result<Vec<Value>, FetchError> {
    let wrong = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut value: Value = serde_json::from_slice(bytes).map_err(|e| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
            200,
        );
        wrong(format!("the answer is not GeoJSON ({e}): {start}"))
    })?;
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => Err(wrong("the answer is not a FeatureCollection".to_string())),
    }
}

/// The features of `type_name`, each cut down to its shape and the properties `keys`.
fn fetch_layer(
    fetcher: &dyn Fetcher,
    service: &str,
    type_name: &str,
    bbox: &Rect<f64>,
    part: &Path,
    keys: &[&str],
) -> Result<Vec<Value>, FetchError> {
    let url = box_url(service, type_name, bbox);
    let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
        read_page(&url, bytes)
    })?;
    Ok(features.into_iter().filter_map(|f| slim(f, keys)).collect())
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank. The
/// heritage register pads its texts with blanks.
fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// A feature cut down to its shape and the properties `keys` that are there; a feature without a
/// shape is dropped.
fn slim(feature: Value, keys: &[&str]) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    for key in keys {
        if let Some(value) = property(&feature, key) {
            kept.insert((*key).to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The keys the notes read of a protected area.
const NATURE_KEYS: [&str; 4] = ["nimisuomi", "nimi", "tyyppinimi", "olotila"];

/// The name of an area as the notes list it, Finnish as the register writes it.
fn nature_name(feature: &Value) -> Option<String> {
    property(feature, "nimisuomi").or_else(|| property(feature, "nimi"))
}

/// The protected areas of the Finnish Environment Institute.
struct Nature {
    info: PermitSourceInfo,
}

impl PermitSource for Nature {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Fi)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let ask = |layers: &[&str]| -> Result<Vec<Value>, FetchError> {
            let mut all = Vec::new();
            for name in layers {
                all.extend(fetch_layer(
                    fetcher,
                    NATURE_WFS,
                    name,
                    bbox,
                    part,
                    &NATURE_KEYS,
                )?);
            }
            Ok(all)
        };
        Ok(vec![ask(&NATURA_LAYERS)?, ask(&RESERVE_LAYERS)?])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let kind = match layer {
            "natura" => ProtectedObjectKind::Natura2000Fi,
            "reserves" => ProtectedObjectKind::ProtectedAreaFi,
            _ => return Vec::new(),
        };
        features
            .iter()
            // An area the register has ended is no protection any more.
            .filter(|f| property(f, "olotila").is_none_or(|state| state == "Voimassa"))
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::ProtectedObject {
                        kind,
                        name: nature_name(feature),
                        citation: None,
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The protected cultural heritage of the Finnish Heritage Agency.
struct Heritage {
    info: PermitSourceInfo,
}

/// The keys the notes read of an object.
const HERITAGE_KEYS: [&str; 2] = ["url", "URL"];

/// The layer of the notes for the layer `name` of the service.
fn layer_key(name: &str) -> &'static str {
    match name {
        "muinaisjaannos_alue" => "ancient",
        "muinaisjaannos_piste" => "ancient-points",
        "rky_alue" => "rky",
        "rky_piste" => "rky-points",
        "rky_viiva" => "rky-lines",
        "maailmanperinto_alue" => "world",
        "maailmanperinto_piste" => "world-points",
        "suojellut_rakennukset_alue" => "buildings",
        "suojellut_rakennukset_piste" => "building-points",
        _ => "other-points",
    }
}

/// The page of the object in the register, when the data give an address of the publisher (the
/// data write `http` for some, the sites answer `https` too).
fn heritage_link(feature: &Value) -> Option<String> {
    let url = property(feature, "url").or_else(|| property(feature, "URL"))?;
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    ["www.kyppi.fi/", "www.museovirasto.fi/", "www.rky.fi/"]
        .iter()
        .any(|host| rest.starts_with(host))
        .then(|| format!("https://{rest}"))
}

impl PermitSource for Heritage {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Fi)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        HERITAGE_LAYERS
            .iter()
            .map(|(name, _)| {
                let type_name = format!("rajapinta_suojellut:{name}");
                fetch_layer(
                    fetcher,
                    HERITAGE_WFS,
                    &type_name,
                    bbox,
                    part,
                    &HERITAGE_KEYS,
                )
            })
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let Some((_, kind)) = HERITAGE_LAYERS
            .iter()
            .find(|(name, _)| layer_key(name) == layer)
        else {
            return Vec::new();
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: FindingKind::Monument {
                        kind: (*kind).to_string(),
                        link: heritage_link(feature),
                    },
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::permits::plain_key;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;

    use super::*;

    fn rect() -> Rect<f64> {
        Rect::new(coord! { x: 24.90, y: 60.15 }, coord! { x: 25.05, y: 60.25 })
    }

    fn feature(properties: Value) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[24.90, 60.15], [25.05, 60.15], [25.05, 60.25], [24.90, 60.25], [24.90, 60.15]]]},
            "properties": properties,
        })
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features})).unwrap()
    }

    #[test]
    fn every_source_and_layer_has_a_plain_key_a_credit_and_the_country() {
        let sources = sources();
        assert_eq!(sources.len(), 2);
        let keys: Vec<_> = sources.iter().map(|s| s.info().key).collect();
        assert_eq!(keys, ["syke-suojelualueet", "mv-kulttuuriperinto"]);
        for source in &sources {
            let info = source.info();
            assert!(plain_key(info.key), "{}", info.key);
            assert!(info.layers.iter().all(|l| plain_key(l)), "{}", info.key);
            assert!(info.credit.starts_with("Lähde: "), "{}", info.key);
            assert!(info.gaps.is_some(), "{}", info.key);
            assert_eq!(source.country(), Some(Country::Fi));
        }
        assert_eq!(
            sources[0].info().sections,
            &[PermitSection::ProtectedObjects]
        );
        assert_eq!(sources[1].info().sections, &[PermitSection::Monuments]);
    }

    #[test]
    fn the_layers_of_the_heritage_source_are_those_it_reads() {
        let info = &sources()[1];
        let layers: Vec<_> = HERITAGE_LAYERS.iter().map(|(n, _)| layer_key(n)).collect();
        assert_eq!(layers, info.info().layers);
    }

    #[test]
    fn a_box_goes_latitude_first_and_asks_for_geojson_in_wgs_84() {
        let url = box_url(NATURE_WFS, "inspire_ps:PS.X", &rect());
        assert!(url.starts_with(NATURE_WFS), "{url}");
        assert!(url.contains("typeNames=inspire_ps:PS.X&"), "{url}");
        assert!(
            url.contains("bbox=60.150000,24.900000,60.250000,25.050000,urn:ogc:def:crs:EPSG::4326"),
            "{url}"
        );
        for part in [
            "outputFormat=application/json",
            "srsName=EPSG:4326",
            "version=2.0.0",
            "count=10000",
        ] {
            assert!(url.contains(part), "{part} {url}");
        }
    }

    #[test]
    fn the_hosts_are_those_of_the_two_services() {
        for url in [NATURE_WFS, HERITAGE_WFS] {
            let host = url
                .trim_start_matches("https://")
                .split('/')
                .next()
                .unwrap();
            assert!(HOSTS.contains(&host), "{host}");
        }
    }

    /// A map as the nature source reads it: three layers of Natura 2000, three of reserves.
    #[test]
    fn the_nature_source_asks_every_layer_and_keeps_name_and_state() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            NATURE_WFS,
            collection(vec![feature(json!({
                "nimisuomi": "Nuuksio ",
                "olotila": "Voimassa",
                "unused": "x",
            }))]),
        );
        let scratch = tempfile::tempdir().unwrap();
        let layers = sources()[0]
            .fetch(&fetcher, &rect(), &scratch.path().join("part"))
            .unwrap();
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].len(), 3);
        assert_eq!(layers[1].len(), 3);
        assert_eq!(fetcher.log.borrow().len(), 6);
        assert_eq!(
            layers[0][0]["properties"],
            json!({"nimisuomi": "Nuuksio", "olotila": "Voimassa"})
        );
    }

    #[test]
    fn natura_and_reserves_are_two_kinds_and_an_ended_area_is_left_out() {
        let source = &sources()[0];
        let area = |props| feature(props);
        let natura = source.findings("natura", &[area(json!({"nimisuomi": "Vantaanjoki"}))]);
        assert_eq!(natura.len(), 1);
        match &natura[0].kind {
            FindingKind::ProtectedObject { kind, name, .. } => {
                assert_eq!(*kind, ProtectedObjectKind::Natura2000Fi);
                assert_eq!(name.as_deref(), Some("Vantaanjoki"));
            }
            other => panic!("{other:?}"),
        }
        let reserves = source.findings(
            "reserves",
            &[
                area(json!({"nimi": "Annjalonin luonnonsuojelualue", "olotila": "Voimassa"})),
                area(json!({"nimi": "Lakkautettu", "olotila": "Lakkautettu"})),
            ],
        );
        assert_eq!(reserves.len(), 1);
        match &reserves[0].kind {
            FindingKind::ProtectedObject { kind, name, .. } => {
                assert_eq!(*kind, ProtectedObjectKind::ProtectedAreaFi);
                assert_eq!(name.as_deref(), Some("Annjalonin luonnonsuojelualue"));
            }
            other => panic!("{other:?}"),
        }
        assert!(source.findings("other", &[area(json!({}))]).is_empty());
        // A feature without a usable shape gives no finding.
        let broken = json!({"type": "Feature", "geometry": {"type": "Nope"}, "properties": {}});
        assert!(source.findings("natura", &[broken]).is_empty());
    }

    #[test]
    fn the_heritage_source_reads_ten_layers_and_names_the_kind_of_each() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(HERITAGE_WFS, collection(vec![feature(json!({}))]));
        let scratch = tempfile::tempdir().unwrap();
        let layers = sources()[1]
            .fetch(&fetcher, &rect(), &scratch.path().join("part"))
            .unwrap();
        assert_eq!(layers.len(), 10);
        let asked = fetcher.log.borrow().clone();
        assert!(
            asked
                .iter()
                .all(|u| u.contains("typeNames=rajapinta_suojellut:")),
            "{asked:?}"
        );
        let source = &sources()[1];
        let kind_of = |layer: &str| match &source.findings(layer, &[feature(json!({}))])[0].kind {
            FindingKind::Monument { kind, .. } => kind.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(kind_of("ancient"), "Muinaisjäännös");
        assert_eq!(kind_of("ancient-points"), "Muinaisjäännös");
        assert!(kind_of("rky-lines").contains("RKY"));
        assert_eq!(kind_of("world"), "Maailmanperintökohde");
        assert_eq!(kind_of("building-points"), "Suojeltu rakennus");
        assert_eq!(kind_of("other-points"), "Muu kulttuuriperintökohde");
        assert!(source.findings("unknown", &[feature(json!({}))]).is_empty());
    }

    #[test]
    fn a_link_is_kept_only_on_a_host_of_the_publishers() {
        let link = |url: &str| heritage_link(&feature(json!({"url": url})));
        assert_eq!(
            link("https://www.kyppi.fi/to.aspx?id=112.91010021").as_deref(),
            Some("https://www.kyppi.fi/to.aspx?id=112.91010021")
        );
        assert_eq!(
            link("http://www.rky.fi/read/asp/r_kohde_det.aspx?KOHDE_ID=1557").as_deref(),
            Some("https://www.rky.fi/read/asp/r_kohde_det.aspx?KOHDE_ID=1557")
        );
        assert_eq!(
            heritage_link(&feature(json!({"URL": "https://www.museovirasto.fi/x"}))).as_deref(),
            Some("https://www.museovirasto.fi/x")
        );
        assert_eq!(link("https://evil.example/www.kyppi.fi/"), None);
        assert_eq!(link("ftp://www.kyppi.fi/x"), None);
        assert_eq!(link(""), None);
    }

    #[test]
    fn an_answer_that_is_no_collection_is_an_error_that_names_the_start() {
        let url = "https://example.test/wfs";
        let error = read_page(url, b"<ows:ExceptionReport/>").unwrap_err();
        assert!(error.to_string().contains("not GeoJSON"), "{error}");
        let error = read_page(url, b"{\"type\":\"x\"}").unwrap_err();
        assert!(error.to_string().contains("FeatureCollection"), "{error}");
        assert_eq!(read_page(url, &collection(vec![])).unwrap().len(), 0);
    }

    #[test]
    fn a_feature_without_a_shape_is_dropped_and_properties_are_trimmed() {
        let none = json!({"type": "Feature", "geometry": null, "properties": {"nimi": "x"}});
        assert!(slim(none, &["nimi"]).is_none());
        let kept = slim(
            feature(json!({"nimi": "  Name  ", "empty": " "})),
            &["nimi", "empty"],
        )
        .unwrap();
        assert_eq!(kept["properties"], json!({"nimi": "Name"}));
    }
}
