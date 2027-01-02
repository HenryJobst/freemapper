// SPDX-License-Identifier: AGPL-3.0-or-later

//! The reachability probe (`freemapper adapters probe`, issue #286): one small request per
//! service the manifests of the built-in adapters name, and the Geofabrik extracts, so that an
//! outage, a maintenance or a move shows before a person runs into it.
//!
//! The request goes through the fetch layer, so the host rules and the fixed `User-Agent` apply
//! as they do for a run. Files (the OSM extracts, CSV and GeoJSON exports) get a HEAD; a map
//! service gets its capabilities and an OGC API one feature: many
//! servers answer a HEAD with an error that a real request does not get. Reachable does not mean the data is right; the golden runs
//! check that.

use std::collections::BTreeMap;
use std::time::Duration;

use freemapper_adapter_api::endpoints::EndpointKind;
use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};

use crate::clock;
use crate::fetch::{FetchError, Fetcher};

/// A service that answers later than this counts as slow.
pub const SLOW: Duration = Duration::from_secs(10);

/// The host that serves the OSM extracts.
const GEOFABRIK: &str = "download.geofabrik.de";

/// One service to ask and the adapters that use it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub url: String,
    pub adapters: Vec<String>,
    /// Where the manifests state the address (`point_cloud.url`, `orthophoto.endpoints.dgm-wcs`),
    /// without the array indices: the place says what the address is when the address does not.
    pub places: Vec<String>,
    /// What the service is, where an adapter says so; for an address of a manifest the address
    /// and the place say it.
    pub kind: Option<EndpointKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Slow,
    /// The service sent the request somewhere the adapter does not name.
    Moved,
    /// No connection from where the probe runs. Agencies block data centres abroad, so this says
    /// nothing about the service and counts as no outage.
    Unreachable,
    Error,
}

impl Status {
    pub fn code(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Slow => "slow",
            Self::Moved => "moved",
            Self::Unreachable => "unreachable",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub url: String,
    pub host: String,
    pub adapters: Vec<String>,
    pub status: Status,
    /// What went wrong, or a remark on an `ok`.
    pub detail: Option<String>,
    pub millis: u64,
}

/// The services of the manifests `texts`, each URL once, with the adapters that name it, and
/// every host the manifests declare plus the Geofabrik host. A text that does not parse is
/// skipped: the loader reports it.
pub fn targets(texts: &[&str]) -> (Vec<Target>, Vec<String>) {
    let mut by_url: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    let mut hosts = vec![GEOFABRIK.to_string()];
    for text in texts {
        let Ok(manifest) = text.parse::<toml::Table>() else {
            continue;
        };
        let id = manifest
            .get("adapter")
            .and_then(|a| a.get("id"))
            .and_then(toml::Value::as_str)
            .unwrap_or("?")
            .to_string();
        let mut urls = Vec::new();
        collect_urls("", &toml::Value::Table(manifest.clone()), &mut urls);
        // A point-cloud folder is asked with its closing slash: a server may answer the bare
        // name with a redirect to `http://` (geodaten.bayern.de, 2026-11-27), which is no outage.
        for (_, url) in urls
            .iter_mut()
            .filter(|(place, _)| place == "point_cloud.url")
        {
            url.push('/');
        }
        if let Some(extracts) = manifest
            .get("osm")
            .and_then(|o| o.get("extract"))
            .and_then(toml::Value::as_array)
        {
            for path in extracts
                .iter()
                .filter_map(|e| e.get("geofabrik").and_then(toml::Value::as_str))
            {
                // The extract sits in a folder of its own name, as the fetch of a run asks for it.
                let name = path.rsplit('/').next().unwrap_or(path);
                urls.push((
                    "osm.extract.geofabrik".to_string(),
                    format!("https://{GEOFABRIK}/{path}/{name}-latest.osm.pbf"),
                ));
            }
        }
        for (place, url) in urls {
            let (adapters, places) = by_url.entry(url).or_default();
            if !adapters.contains(&id) {
                adapters.push(id.clone());
            }
            if !places.contains(&place) {
                places.push(place);
            }
        }
        if let Some(listed) = manifest
            .get("net")
            .and_then(|n| n.get("hosts"))
            .and_then(toml::Value::as_array)
        {
            hosts.extend(listed.iter().filter_map(|h| h.as_str().map(str::to_string)));
        }
    }
    hosts.sort();
    hosts.dedup();
    let targets = by_url
        .into_iter()
        .map(|(url, (adapters, places))| Target {
            url,
            adapters,
            places,
            kind: None,
        })
        .collect();
    (targets, hosts)
}

/// The services of the built-in adapters: what their manifests name, and what every adapter of
/// the registry declares (its OSM extracts and `RegionAdapter::endpoints`).
pub fn builtin_targets() -> (Vec<Target>, Vec<String>) {
    let mut manifests = freemapper_adapters_de::states::manifest_texts();
    manifests.push(freemapper_adapters_gb::SOURCES_TOML);
    manifests.push(freemapper_adapters_ni::SOURCES_TOML);
    manifests.push(freemapper_adapters_se::MANIFEST);
    let (mut targets, mut hosts) = targets(&manifests);
    let registry = crate::adapters::builtin();
    for adapter in registry.adapters() {
        let id = adapter.info().id.as_str();
        hosts.extend(
            adapter
                .policy()
                .into_iter()
                .flat_map(|p| p.hosts().map(str::to_string)),
        );
        let extracts = adapter
            .info()
            .osm
            .iter()
            .map(|e| (e.url(), "osm.extract.geofabrik", None));
        let endpoints = adapter
            .endpoints()
            .iter()
            .map(|e| (e.url.to_string(), e.name, Some(e.kind)));
        for (url, place, kind) in extracts.chain(endpoints) {
            let at = targets
                .iter()
                .position(|t| t.url == url)
                .unwrap_or_else(|| {
                    targets.push(Target {
                        url,
                        adapters: Vec::new(),
                        places: Vec::new(),
                        kind,
                    });
                    targets.len() - 1
                });
            let target = &mut targets[at];
            if !target.adapters.iter().any(|a| a == id) {
                target.adapters.push(id.to_string());
            }
            if !target.places.iter().any(|p| p == place) {
                target.places.push(place.to_string());
            }
        }
    }
    targets.sort_by(|a, b| a.url.cmp(&b.url));
    hosts.sort();
    hosts.dedup();
    (targets, hosts)
}

/// Every `https://` string in `value` with the place it stands at (`alkis.url`,
/// `permits.wfs.url`, array indices left out); a template with `{…}` is no address to ask, nor is
/// a `link_prefix`, which only starts the links of the notes and is never fetched.
fn collect_urls(place: &str, value: &toml::Value, urls: &mut Vec<(String, String)>) {
    match value {
        toml::Value::String(s) if s.starts_with("https://") && !s.contains(['{', '}']) => {
            urls.push((place.to_string(), s.clone()));
        }
        toml::Value::Array(items) => items.iter().for_each(|v| collect_urls(place, v, urls)),
        toml::Value::Table(table) => table
            .iter()
            .filter(|(key, _)| key.as_str() != "link_prefix")
            .for_each(|(key, v)| {
                let here = if place.is_empty() {
                    key.clone()
                } else {
                    format!("{place}.{key}")
                };
                collect_urls(&here, v, urls);
            }),
        _ => {}
    }
}

/// Asks every target once, within the hosts `hosts` and in the order given.
pub fn probe(fetcher: &dyn Fetcher, targets: &[Target], hosts: &[String]) -> Vec<Outcome> {
    let policy = UrlPolicy::new(hosts.iter().map(String::as_str)).map(|policy| {
        // A service on a port of its own (the STAC catalogue of the DGT of Portugal).
        targets
            .iter()
            .fold(policy, |policy, t| match port_of(&t.url) {
                Some(port) => policy
                    .clone()
                    .with_port(&host_of(&t.url), port)
                    .unwrap_or(policy),
                None => policy,
            })
    });
    let bound = policy.as_ref().ok().map(|p| PolicyFetcher::new(fetcher, p));
    let fetcher: &dyn Fetcher = match &bound {
        Some(bound) => bound,
        None => fetcher,
    };
    targets
        .iter()
        .map(|target| {
            let mut started = clock::now();
            let request = request_of(target);
            let folder = matches!(request, Request::Folder(_));
            let answer = asked_again(&mut started, || ask(fetcher, &request));
            let took = clock::now().duration_since(started).unwrap_or_default();
            if folder && matches!(answer, Err(FetchError::NotFound(_))) {
                // A folder of files has no listing on most servers; the server answers.
                let mut ok = outcome(target, Ok(()), took);
                ok.detail = Some("a folder: the server answers, it lists no files".to_string());
                return ok;
            }
            outcome(target, answer, took)
        })
        .collect()
}

/// The pauses before a service that answered an error is asked again.
const AGAIN_AFTER: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(15)];

/// Sends `request` once.
fn ask(fetcher: &dyn Fetcher, request: &Request) -> Result<(), FetchError> {
    match request {
        Request::Head(url) | Request::Folder(url) => fetcher.last_modified(url).map(|_| ()),
        Request::Get(url) => fetcher.get(url).map(|_| ()),
        Request::ArcGisLayer(url) => fetcher.get(url).and_then(|bytes| {
            let is_layer = serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|value| {
                value["type"] == "Feature Layer" && value.get("error").is_none()
            });
            is_layer.then_some(()).ok_or(FetchError::Http {
                url: url.clone(),
                message: "the service did not return ArcGIS feature layer metadata".into(),
            })
        }),
    }
}

/// `once` again after each of [`AGAIN_AFTER`] while the service answers an error, so that a
/// short outage does not count as a bad night (ADR 0347). A missing address, a refusal and a
/// connection that never came about stay as they are. `started` becomes the start of the last ask.
fn asked_again(
    started: &mut std::time::SystemTime,
    mut once: impl FnMut() -> Result<(), FetchError>,
) -> Result<(), FetchError> {
    let mut answer = once();
    for pause in AGAIN_AFTER {
        if !matches!(&answer, Err(FetchError::Http { message, .. }) if !no_connection(message)) {
            break;
        }
        // The tests ask a fake service: nothing to wait for.
        if !cfg!(test) {
            std::thread::sleep(pause);
        }
        *started = clock::now();
        answer = once();
    }
    answer
}

/// What to ask for a service address of a manifest.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    Head(String),
    Get(String),
    ArcGisLayer(String),
    /// A folder the tiles or files of a source lie in: most servers list nothing there, so a
    /// 404 still means the server answers.
    Folder(String),
}

/// What to ask for `target`: by the kind an adapter declares, else by what a manifest says.
fn request_of(target: &Target) -> Request {
    let Some(kind) = target.kind else {
        return request_for(&target.url, &target.places);
    };
    let url = target.url.as_str();
    let joint = if url.contains('?') { '&' } else { '?' };
    let capabilities = |service| {
        Request::Get(format!(
            "{url}{joint}service={service}&request=GetCapabilities"
        ))
    };
    match kind {
        EndpointKind::Wms => capabilities("WMS"),
        EndpointKind::Wcs => capabilities("WCS"),
        EndpointKind::Wfs => capabilities("WFS"),
        EndpointKind::ArcGisLayer => {
            let layer = url.strip_suffix("/query").unwrap_or(url);
            Request::ArcGisLayer(format!("{layer}{joint}f=json"))
        }
        EndpointKind::Api => Request::Get(url.to_string()),
        EndpointKind::Folder => Request::Folder(url.to_string()),
    }
}

/// The kind of service the place in the manifest names (`orthophoto.endpoints.dgm-wcs`,
/// `preview.wms`), when it names one.
fn service_of_place(places: &[String]) -> Option<&'static str> {
    places.iter().find_map(|place| {
        let place = place.to_ascii_lowercase();
        ["wms", "wcs", "wfs"]
            .into_iter()
            .find(|kind| {
                place
                    .split(['.', '-', '_'])
                    .any(|part| part.ends_with(kind))
            })
            .map(|kind| match kind {
                "wms" => "WMS",
                "wcs" => "WCS",
                _ => "WFS",
            })
    })
}

fn request_for(url: &str, places: &[String]) -> Request {
    let lower = url.to_ascii_lowercase();
    // A fixed query that selects the service (`?mapfile=glb`) stays; the question follows it.
    if lower.contains('?') && lower.contains("service=") {
        return Request::Get(url.to_string());
    }
    if lower.ends_with("/items") {
        return Request::Get(format!("{url}?limit=1"));
    }
    let path = lower.split(['?', '#']).next().unwrap_or(&lower);
    if path.rsplit_once('/').is_some_and(|(service, layer)| {
        (service.ends_with("/featureserver") || service.ends_with("/mapserver"))
            && layer.parse::<u32>().is_ok()
    }) {
        let joint = if lower.contains('?') { '&' } else { '?' };
        return Request::ArcGisLayer(format!("{url}{joint}f=json"));
    }
    // A file, an index or a script: a HEAD tells whether it is there.
    if [
        ".pbf", ".csv", ".zip", ".json", ".geojson", ".meta4", ".php", ".xml", ".tif",
    ]
    .iter()
    .any(|ext| path.ends_with(ext))
        || places.iter().any(|place| place == "terrain.terrain50")
        || lower.contains("/exports/")
    {
        return Request::Head(url.to_string());
    }
    // The last part of the path names the service better than the whole address does
    // (`…/LHKielWmsWfs/MapServer/WFSServer` is a WFS).
    let last = path.rsplit('/').next().unwrap_or(path);
    let service = ["wms", "wcs", "wfs"]
        .into_iter()
        .find(|kind| last.contains(kind))
        .map(str::to_ascii_uppercase)
        .or_else(|| service_of_place(places).map(str::to_string))
        .or_else(|| {
            ["wms", "wcs"]
                .into_iter()
                .find(|kind| lower.contains(kind))
                .map(str::to_ascii_uppercase)
        });
    if let Some(service) = service {
        let joint = if lower.contains('?') { '&' } else { '?' };
        return Request::Get(format!(
            "{url}{joint}service={service}&request=GetCapabilities"
        ));
    }
    if lower.contains("stac") {
        return Request::Get(url.to_string());
    }
    if is_folder_place(places) {
        return Request::Folder(format!("{}/", url.trim_end_matches('/')));
    }
    let joint = if lower.contains('?') { '&' } else { '?' };
    Request::Get(format!("{url}{joint}service=WFS&request=GetCapabilities"))
}

/// Whether the manifest states the address as the folder of a source's files: a point cloud's
/// `url`, or an endpoint of a raster source that is no service (its file server).
fn is_folder_place(places: &[String]) -> bool {
    places
        .iter()
        .any(|place| place == "point_cloud.url" || place.starts_with("orthophoto.endpoints."))
}

fn outcome(target: &Target, answer: Result<(), FetchError>, took: Duration) -> Outcome {
    let (status, detail) = match answer {
        Ok(()) if took > SLOW => (Status::Slow, Some(format!("{} s", took.as_secs()))),
        Ok(()) => (Status::Ok, None),
        // The server is there and answers; it only refuses a HEAD or a request without a box.
        Err(FetchError::Refused { .. }) => (
            Status::Ok,
            Some("answers, but refuses the probe request".to_string()),
        ),
        Err(error @ (FetchError::HostNotNamed(_) | FetchError::NotAllowed { .. })) => {
            (Status::Moved, Some(error.to_string()))
        }
        Err(FetchError::NotFound(_)) => (Status::Error, Some("404 not found".to_string())),
        // The bare message: the probe asks once, so the text about repeated asking does not fit.
        Err(FetchError::Http { message, .. }) if no_connection(&message) => {
            (Status::Unreachable, Some(message))
        }
        Err(FetchError::Http { message, .. }) => (Status::Error, Some(message)),
        Err(error) => (Status::Error, Some(error.to_string())),
    };
    Outcome {
        url: target.url.clone(),
        host: host_of(&target.url),
        adapters: target.adapters.clone(),
        status,
        detail,
        millis: took.as_millis() as u64,
    }
}

/// The messages of the HTTP client for a connection that never came about.
fn no_connection(message: &str) -> bool {
    message.contains("timeout: connect") || message.contains("Network is unreachable")
}

fn host_of(url: &str) -> String {
    url.trim_start_matches("https://")
        .split(['/', '?', ':'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// The port an address names, when it names one.
fn port_of(url: &str) -> Option<u16> {
    let authority = url
        .trim_start_matches("https://")
        .split(['/', '?'])
        .next()?;
    authority.rsplit_once(':')?.1.parse().ok()
}

/// The result as JSON: `{"results": [{url, host, adapters, status, detail, millis}]}`.
pub fn to_json(outcomes: &[Outcome]) -> serde_json::Value {
    serde_json::json!({
        "results": outcomes.iter().map(|o| serde_json::json!({
            "url": o.url,
            "host": o.host,
            "adapters": o.adapters,
            "status": o.status.code(),
            "detail": o.detail,
            "millis": o.millis,
        })).collect::<Vec<_>>(),
    })
}

/// One line per service: status, time, adapters, URL and the detail.
pub fn lines(outcomes: &[Outcome]) -> Vec<String> {
    outcomes
        .iter()
        .map(|o| {
            let detail = o
                .detail
                .as_deref()
                .map(|d| format!(" ({d})"))
                .unwrap_or_default();
            format!(
                "{:<5} {:>6} ms  {}  {}{detail}",
                o.status.code(),
                o.millis,
                o.adapters.join(","),
                o.url
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Answers by URL with the error it is given, or with success. A server error stays, as a
    /// service that is down does.
    struct Scripted(RefCell<BTreeMap<String, FetchError>>);

    impl Scripted {
        fn error(&self, url: &str) -> Option<FetchError> {
            let error = self.0.borrow_mut().remove(url)?;
            if let FetchError::Http {
                url: asked,
                message,
            } = &error
            {
                let again = FetchError::Http {
                    url: asked.clone(),
                    message: message.clone(),
                };
                self.0.borrow_mut().insert(url.to_string(), again);
            }
            Some(error)
        }
    }

    impl Fetcher for Scripted {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            let asked = url.split('?').next().unwrap_or(url);
            self.error(asked).map_or(Ok(Vec::new()), Err)
        }

        fn last_modified(&self, url: &str) -> Result<Option<chrono::NaiveDate>, FetchError> {
            self.error(url).map_or(Ok(None), Err)
        }
    }

    const MANIFEST: &str = r#"
[adapter]
id = "demo"
[net]
hosts = ["a.example.org", "b.example.org"]
[[osm.extract]]
geofabrik = "europe/germany/demo"
[alkis]
buildings = "https://a.example.org/items"
template = "https://a.example.org/{z}/{x}"
[[extra.trees]]
endpoints = ["https://b.example.org/t", "https://a.example.org/items"]
"#;

    #[test]
    fn targets_list_every_service_once() {
        let (targets, hosts) = targets(&[MANIFEST, "not toml ["]);
        let urls: Vec<_> = targets.iter().map(|t| t.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://a.example.org/items",
                "https://b.example.org/t",
                "https://download.geofabrik.de/europe/germany/demo/demo-latest.osm.pbf",
            ]
        );
        assert!(targets.iter().all(|t| t.adapters == ["demo"]));
        assert_eq!(
            hosts,
            ["a.example.org", "b.example.org", "download.geofabrik.de"]
        );
    }

    #[test]
    fn a_point_cloud_folder_is_asked_with_its_closing_slash() {
        let text = "[adapter]\nid = \"demo\"\n[point_cloud]\nkind = \"laz-tiles\"\nurl = \"https://c.example.org/laser\"\n";
        let (targets, _) = targets(&[text]);
        let urls: Vec<_> = targets.iter().map(|t| t.url.as_str()).collect();
        assert_eq!(urls, ["https://c.example.org/laser/"]);
    }

    #[test]
    fn an_adapter_is_named_once_per_shared_service() {
        let other = MANIFEST.replace("demo\"\n[net]", "other\"\n[net]");
        let (targets, _) = targets(&[MANIFEST, &other]);
        let shared = targets
            .iter()
            .find(|t| t.url == "https://a.example.org/items")
            .unwrap();
        assert_eq!(shared.adapters, ["demo", "other"]);
    }

    #[test]
    fn every_answer_has_its_status() {
        let (targets, hosts) = targets(&[MANIFEST]);
        let errors = BTreeMap::from([
            (
                "https://a.example.org/items".to_string(),
                FetchError::NotFound("x".into()),
            ),
            (
                "https://b.example.org/t".to_string(),
                FetchError::Http {
                    url: "https://b.example.org/t".into(),
                    message: "http status: 503".into(),
                },
            ),
        ]);
        let outcomes = probe(&Scripted(RefCell::new(errors)), &targets, &hosts);
        let status: Vec<_> = outcomes.iter().map(|o| o.status).collect();
        assert_eq!(status, [Status::Error, Status::Error, Status::Ok]);
        assert_eq!(outcomes[0].detail.as_deref(), Some("404 not found"));
        assert!(outcomes[1].detail.as_deref().unwrap().contains("503"));
        assert_eq!(outcomes[2].host, "download.geofabrik.de");
    }

    #[test]
    fn a_slow_answer_and_a_refused_head_are_told_apart() {
        let target = Target {
            url: "https://a.example.org/x".into(),
            adapters: vec!["demo".into()],
            places: Vec::new(),
            kind: None,
        };
        let slow = outcome(&target, Ok(()), SLOW + Duration::from_secs(1));
        assert_eq!(slow.status, Status::Slow);
        // Exactly as long as the limit is still in time.
        assert_eq!(outcome(&target, Ok(()), SLOW).status, Status::Ok);
        let refused = outcome(
            &target,
            Err(FetchError::Refused {
                url: target.url.clone(),
                status: 405,
                detail: None,
            }),
            Duration::ZERO,
        );
        assert_eq!(refused.status, Status::Ok);
        assert!(refused.detail.is_some());
    }

    #[test]
    fn the_json_and_the_lines_carry_the_same_facts() {
        let (targets, hosts) = targets(&[MANIFEST]);
        let outcomes = probe(&Scripted(RefCell::default()), &targets, &hosts);
        let json = to_json(&outcomes);
        assert_eq!(json["results"].as_array().unwrap().len(), 3);
        assert_eq!(json["results"][0]["status"], "ok");
        assert!(lines(&outcomes)[0].starts_with("ok"));
    }

    #[test]
    fn each_kind_of_address_is_asked_the_way_it_answers() {
        let get = |u: &str| Request::Get(u.to_string());
        assert_eq!(
            request_for("https://h.de/dienste/alkis_wfs_nas", &[]),
            get("https://h.de/dienste/alkis_wfs_nas?service=WFS&request=GetCapabilities")
        );
        assert_eq!(
            request_for("https://h.de/wms_dop", &[]),
            get("https://h.de/wms_dop?service=WMS&request=GetCapabilities")
        );
        assert_eq!(
            request_for("https://h.de/ows_WCS_ST_DOM1", &[]),
            get("https://h.de/ows_WCS_ST_DOM1?service=WCS&request=GetCapabilities")
        );
        assert_eq!(
            request_for("https://h.de/v1/collections/a/items", &[]),
            get("https://h.de/v1/collections/a/items?limit=1")
        );
        assert_eq!(
            request_for("https://h.de/x?a=1", &[]),
            get("https://h.de/x?a=1&service=WFS&request=GetCapabilities")
        );
        assert_eq!(
            request_for("https://h.de/x?service=WFS&request=GetCapabilities", &[]),
            get("https://h.de/x?service=WFS&request=GetCapabilities")
        );
        let head = |u: &str| Request::Head(u.to_string());
        assert_eq!(
            request_for("https://h.de/b/c-latest.osm.pbf", &[]),
            head("https://h.de/b/c-latest.osm.pbf")
        );
        assert_eq!(
            request_for("https://h.de/d/exports/geojson", &[]),
            head("https://h.de/d/exports/geojson")
        );
        assert_eq!(
            request_for("https://h.de/baum.csv", &[]),
            head("https://h.de/baum.csv")
        );
    }

    #[test]
    fn the_place_and_the_end_of_the_address_name_the_service() {
        let place = |p: &str| vec![p.to_string()];
        let get = |u: &str| Request::Get(u.to_string());
        // The end of the path names a WFS although `Wms` stands earlier.
        assert_eq!(
            request_for("https://h.de/LHKielWmsWfs/MapServer/WFSServer", &[]),
            get(
                "https://h.de/LHKielWmsWfs/MapServer/WFSServer?service=WFS&request=GetCapabilities"
            )
        );
        // An address that says nothing is what the manifest calls it.
        assert_eq!(
            request_for("https://h.de/dienste/adv_dop", &place("preview.wms")),
            get("https://h.de/dienste/adv_dop?service=WMS&request=GetCapabilities")
        );
        assert_eq!(
            request_for(
                "https://h.de/dienste/x",
                &place("orthophoto.endpoints.dgm-wcs")
            ),
            get("https://h.de/dienste/x?service=WCS&request=GetCapabilities")
        );
        // Files, indexes and scripts get a HEAD.
        for url in [
            "https://h.de/i/index.json",
            "https://h.de/i/denkmal.geojson",
            "https://h.de/i/a.meta4",
            "https://h.de/i/overview.php",
        ] {
            assert_eq!(
                request_for(url, &[]),
                Request::Head(url.to_string()),
                "{url}"
            );
        }
        // A STAC catalogue is asked as it is, a folder of files with its closing slash.
        assert_eq!(
            request_for(
                "https://dgm.stac.h.de",
                &place("orthophoto.endpoints.dgm-stac")
            ),
            get("https://dgm.stac.h.de")
        );
        assert_eq!(
            request_for("https://h.de/las", &place("point_cloud.url")),
            Request::Folder("https://h.de/las/".to_string())
        );
        assert_eq!(
            request_for("https://h.de/data/", &place("orthophoto.endpoints.data")),
            Request::Folder("https://h.de/data/".to_string())
        );
        // A tree cadastre's endpoint is no folder: it stays a service.
        assert_eq!(
            request_for("https://h.de/guest", &place("extra.trees.endpoints")),
            get("https://h.de/guest?service=WFS&request=GetCapabilities")
        );
    }

    #[test]
    fn a_folder_without_a_listing_is_not_an_outage() {
        let manifest = r#"
[adapter]
id = "demo"
[net]
hosts = ["a.example.org"]
[point_cloud]
kind = "laz-tiles"
url = "https://a.example.org/las"
"#;
        let (targets, hosts) = targets(&[manifest]);
        let folder = targets
            .iter()
            .find(|t| t.url == "https://a.example.org/las/")
            .unwrap();
        assert_eq!(folder.places, ["point_cloud.url"]);
        let missing = BTreeMap::from([(
            "https://a.example.org/las/".to_string(),
            FetchError::NotFound("x".into()),
        )]);
        let outcomes = probe(&Scripted(RefCell::new(missing)), &targets, &hosts);
        let answer = outcomes
            .iter()
            .find(|o| o.url == "https://a.example.org/las/")
            .unwrap();
        assert_eq!(answer.status, Status::Ok);
        assert!(answer.detail.as_deref().unwrap().contains("folder"));
        // A server that is down is an outage also for a folder.
        let down = BTreeMap::from([(
            "https://a.example.org/las/".to_string(),
            FetchError::Http {
                url: "https://a.example.org/las/".into(),
                message: "http status: 503".into(),
            },
        )]);
        let outcomes = probe(&Scripted(RefCell::new(down)), &targets, &hosts);
        let answer = outcomes
            .iter()
            .find(|o| o.url == "https://a.example.org/las/")
            .unwrap();
        assert_eq!(answer.status, Status::Error);
    }

    #[test]
    fn every_builtin_state_has_services_and_an_extract_to_probe() {
        let (targets, hosts) = builtin_targets();
        for state in freemapper_adapters_de::states::State::ALL {
            let id = state.id();
            assert!(
                targets.iter().any(|t| t.adapters.iter().any(|a| a == id)
                    && t.url.starts_with("https://download.geofabrik.de/")),
                "{id} has no extract to probe"
            );
        }
        assert!(targets.iter().all(|t| hosts.contains(&host_of(&t.url))));
    }

    #[test]
    fn every_builtin_adapter_has_an_extract_to_probe() {
        let (targets, _) = builtin_targets();
        for adapter in crate::adapters::builtin().adapters() {
            let id = adapter.info().id.as_str();
            for extract in &adapter.info().osm {
                let url = extract.url();
                let target = targets
                    .iter()
                    .find(|t| t.url == url)
                    .unwrap_or_else(|| panic!("{id}: {url} is not probed"));
                assert!(target.adapters.iter().any(|a| a == id), "{id}: {url}");
                assert!(matches!(request_of(target), Request::Head(_)));
            }
        }
    }

    #[test]
    fn the_addresses_an_adapter_declares_are_probed_on_its_hosts() {
        let (targets, hosts) = builtin_targets();
        let registry = crate::adapters::builtin();
        for adapter in registry.adapters() {
            let id = adapter.info().id.as_str();
            // The rest state their addresses in a manifest.
            let manifest = freemapper_adapters_de::states::State::ALL
                .iter()
                .any(|s| s.id() == id)
                || ["greatbritain", "northernireland"].contains(&id);
            assert_eq!(adapter.endpoints().is_empty(), manifest, "{id}");
            let policy = adapter.policy();
            for endpoint in adapter.endpoints() {
                let target = targets
                    .iter()
                    .find(|t| t.url == endpoint.url)
                    .unwrap_or_else(|| panic!("{id}: {} is not probed", endpoint.url));
                assert_eq!(target.kind, Some(endpoint.kind), "{}", endpoint.url);
                assert!(target.places.iter().any(|p| p == endpoint.name));
                let host = host_of(endpoint.url);
                assert!(policy.is_none_or(|p| p.allows_host(&host)), "{id}: {host}");
                assert!(hosts.contains(&host), "{id}: {host}");
            }
        }
    }

    /// Fails the first `failures` asks with `message`, then answers.
    struct Flaky {
        failures: std::cell::Cell<u32>,
        asked: std::cell::Cell<u32>,
        message: &'static str,
    }

    impl Fetcher for Flaky {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.asked.set(self.asked.get() + 1);
            if self.failures.get() == 0 {
                return Ok(Vec::new());
            }
            self.failures.set(self.failures.get() - 1);
            Err(FetchError::Http {
                url: url.to_string(),
                message: self.message.to_string(),
            })
        }
    }

    #[test]
    fn an_error_of_the_service_is_asked_again_before_it_counts() {
        let target = Target {
            url: "https://a.example.org/x".into(),
            adapters: vec!["demo".into()],
            places: Vec::new(),
            kind: Some(EndpointKind::Api),
        };
        let hosts = ["a.example.org".to_string()];
        for (failures, message, status, asked) in [
            (1, "http status: 503", Status::Ok, 2),
            (2, "io: Connection reset by peer", Status::Ok, 3),
            (3, "http status: 500", Status::Error, 3),
            // A connection that never came about counts as no outage; asking again only waits.
            (3, "timeout: connect", Status::Unreachable, 1),
        ] {
            let fetcher = Flaky {
                failures: failures.into(),
                asked: 0.into(),
                message,
            };
            let outcomes = probe(&fetcher, std::slice::from_ref(&target), &hosts);
            assert_eq!(outcomes[0].status, status, "{message}");
            assert_eq!(fetcher.asked.get(), asked, "{message}");
        }
    }

    #[test]
    fn the_kind_of_an_address_says_how_to_ask_it() {
        let ask = |kind, url: &str| {
            request_of(&Target {
                url: url.to_string(),
                adapters: Vec::new(),
                places: Vec::new(),
                kind: Some(kind),
            })
        };
        assert_eq!(
            ask(EndpointKind::Wfs, "https://h/a"),
            Request::Get("https://h/a?service=WFS&request=GetCapabilities".into())
        );
        assert_eq!(
            ask(EndpointKind::Wms, "https://h/a?map=x"),
            Request::Get("https://h/a?map=x&service=WMS&request=GetCapabilities".into())
        );
        assert_eq!(
            ask(EndpointKind::Wcs, "https://h/a"),
            Request::Get("https://h/a?service=WCS&request=GetCapabilities".into())
        );
        assert_eq!(
            ask(EndpointKind::ArcGisLayer, "https://h/MapServer/0/query"),
            Request::ArcGisLayer("https://h/MapServer/0?f=json".into())
        );
        assert_eq!(
            ask(EndpointKind::Api, "https://h/v1"),
            Request::Get("https://h/v1".into())
        );
        assert_eq!(
            ask(EndpointKind::Folder, "https://h/f/"),
            Request::Folder("https://h/f/".into())
        );
    }

    #[test]
    fn great_britain_probes_capabilities_and_file_headers_only() {
        let (targets, hosts) = builtin_targets();
        for (place, capabilities) in [
            ("terrain.england_wcs", true),
            ("terrain.wales_cog", false),
            ("probe.scotland_sample", false),
            ("terrain.terrain50", false),
            ("terrain.ostn15", false),
        ] {
            let target = targets
                .iter()
                .find(|t| t.places.iter().any(|p| p == place))
                .unwrap_or_else(|| panic!("missing {place}"));
            assert!(target.adapters.iter().any(|id| id == "greatbritain"));
            assert!(hosts.contains(&host_of(&target.url)));
            match (request_for(&target.url, &target.places), capabilities) {
                (Request::Get(url), true) => assert!(url.contains("request=GetCapabilities")),
                (Request::Head(_), false) => {}
                (request, _) => panic!("unexpected probe for {place}: {request:?}"),
            }
        }
        assert!(!targets.iter().any(|t| t.url.contains("{tile}")));
    }

    #[test]
    fn great_britain_probes_the_ons_layer_and_detects_arcgis_errors() {
        let (targets, hosts) = builtin_targets();
        let target = targets
            .into_iter()
            .find(|t| t.places.iter().any(|p| p == "permits.ons_councils_arcgis"))
            .unwrap();
        // Northern Ireland asks the same layer for its councils (ADR 0248).
        assert_eq!(target.adapters, ["greatbritain", "northernireland"]);
        let url = format!("{}?f=json", target.url);
        let fetcher = freemapper_adapter_api::testing::MapFetcher::default();
        for (body, expected) in [
            (r#"{"type":"Feature Layer"}"#, Status::Ok),
            (r#"{"error":{"code":404}}"#, Status::Error),
            // Neither the type alone without an error, nor an error beside the type will do.
            (r#"{"type":"Table"}"#, Status::Error),
            (
                r#"{"type":"Feature Layer","error":{"code":500}}"#,
                Status::Error,
            ),
            ("not json", Status::Error),
        ] {
            fetcher.insert(&url, body.as_bytes().to_vec());
            assert_eq!(
                probe(&fetcher, std::slice::from_ref(&target), &hosts)[0].status,
                expected
            );
        }
        // The four answers that are errors are each asked three times.
        assert_eq!(fetcher.log.borrow().len(), 13);
        assert!(fetcher.log.borrow().iter().all(|asked| *asked == url));
    }

    /// A fixed query that selects the service stays as it is; one without that, or the word
    /// without a query, is no such query.
    #[test]
    fn a_query_that_selects_the_service_is_asked_as_it_is() {
        let none: [String; 0] = [];
        assert_eq!(
            request_for("https://x.example/ows?SERVICE=WFS&map=glb", &none),
            Request::Get("https://x.example/ows?SERVICE=WFS&map=glb".into())
        );
        assert_ne!(
            request_for("https://x.example/ows?map=glb", &none),
            Request::Get("https://x.example/ows?map=glb".into())
        );
        assert_ne!(
            request_for("https://x.example/service=wms", &none),
            Request::Get("https://x.example/service=wms".into())
        );
    }

    #[test]
    fn great_britain_probes_the_designation_registers() {
        let (targets, hosts) = builtin_targets();
        let registers: Vec<_> = targets
            .into_iter()
            .filter(|target| {
                target
                    .adapters
                    .iter()
                    .any(|adapter| adapter == "greatbritain")
                    && target.places.iter().any(|key| {
                        key.ends_with("_sssi")
                            || key.ends_with("_scheduled")
                            || key.ends_with("_listed")
                    })
            })
            .collect();
        // Both Welsh monument registers share the same WFS capabilities.
        assert_eq!(registers.len(), 8);
        for target in registers {
            assert!(hosts.contains(&host_of(&target.url)));
            let request = request_for(&target.url, &target.places);
            if target.url.ends_with("/wfs") {
                assert_eq!(
                    request,
                    Request::Get(format!(
                        "{}?service=WFS&request=GetCapabilities",
                        target.url
                    ))
                );
            } else {
                assert_eq!(
                    request,
                    Request::ArcGisLayer(format!("{}?f=json", target.url))
                );
            }
        }
    }

    /// Northern Ireland probes its six ArcGIS layers by their metadata and its two files of
    /// OpenDataNI by a HEAD, all on its own hosts (ADR 0248).
    #[test]
    fn northern_ireland_probes_its_permit_sources() {
        let (targets, hosts) = builtin_targets();
        let permits: Vec<_> = targets
            .into_iter()
            .filter(|target| {
                target.adapters.iter().any(|a| a == "northernireland")
                    && target.places.iter().any(|p| p.starts_with("permits."))
            })
            .collect();
        let mut layers = 0;
        let mut files = 0;
        for target in &permits {
            assert!(hosts.contains(&host_of(&target.url)), "{}", target.url);
            match request_for(&target.url, &target.places) {
                Request::ArcGisLayer(url) => {
                    assert_eq!(url, format!("{}?f=json", target.url));
                    layers += 1;
                }
                Request::Head(url) => {
                    assert!(url.ends_with(".geojson"), "{url}");
                    files += 1;
                }
                other => panic!("{other:?}"),
            }
        }
        // The councils share the ONS layer of Great Britain, which is probed once for both.
        assert_eq!((layers, files), (6, 2));
    }

    /// The start of the links of a monument is no service: it is not asked, and its host need
    /// not be in the hosts of the adapter.
    #[test]
    fn a_link_prefix_is_no_address_to_ask() {
        let table: toml::Value = toml::from_str(
            r#"
            [[permits.wfs]]
            url = "https://wfs.example.org/service"
            layers = [{ key = "a", link_prefix = "https://list.example.org/" }]
            "#,
        )
        .unwrap();
        let mut urls = Vec::new();
        collect_urls("", &table, &mut urls);
        assert_eq!(
            urls,
            [(
                "permits.wfs.url".to_string(),
                "https://wfs.example.org/service".to_string()
            )]
        );
    }

    #[test]
    fn a_connection_that_never_came_about_is_not_an_error_of_the_service() {
        let target = Target {
            url: "https://a.example.org/x".into(),
            adapters: vec!["demo".into()],
            places: vec![],
            kind: None,
        };
        for (message, expected) in [
            ("timeout: connect", Status::Unreachable),
            (
                "io: Network is unreachable (os error 101)",
                Status::Unreachable,
            ),
            ("http status: 503", Status::Error),
            ("timeout: global", Status::Error),
        ] {
            let error = FetchError::Http {
                url: target.url.clone(),
                message: message.into(),
            };
            let got = outcome(&target, Err(error), Duration::from_secs(1));
            assert_eq!(got.status, expected, "{message}");
        }
    }
}
