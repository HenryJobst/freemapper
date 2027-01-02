// SPDX-License-Identifier: AGPL-3.0-or-later

//! A permit source that is a table: for each layer of the notes the requests that fill it, the
//! properties to keep and what a feature means (ADR 0343). The two request builders are those of
//! an ArcGIS map service and of a WFS that answers GeoJSON, both asked by a box in WGS 84.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{FindingKind, PermitFinding, PermitSource, PermitSourceInfo};
use geo_types::Rect;
use serde_json::Value;

use crate::geojson_page::{geometry_of, read_page, slim};
use crate::pages::follow_links;

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The URL of the features of the layer at `query` (an address that ends in `/query`) that meet
/// `bbox`, with the attributes `out_fields`, as GeoJSON in WGS 84.
pub fn arcgis_query_url(query: &str, out_fields: &str, bbox: &Rect<f64>) -> String {
    format!(
        "{query}?where=1%3D1&geometry={:.6},{:.6},{:.6},{:.6}\
         &geometryType=esriGeometryEnvelope&inSR=4326&outSR=4326&spatialRel=esriSpatialRelIntersects\
         &outFields={out_fields}&returnGeometry=true&f=geojson",
        bbox.min().x,
        bbox.min().y,
        bbox.max().x,
        bbox.max().y,
    )
}

/// The URL of the features of `type_name` at `service` inside `bbox`: the box latitude first as
/// the URN form takes it, the answer longitude first. `paging` is the parameter that bounds the
/// answer (`count=…`) or starts it (`startIndex=…`).
pub fn wfs_geojson_url(service: &str, type_name: &str, bbox: &Rect<f64>, paging: &str) -> String {
    format!(
        "{service}?service=WFS&version=2.0.0&request=GetFeature&typeNames={type_name}\
         &outputFormat=application/json&srsName=EPSG:4326&{paging}\
         &bbox={:.6},{:.6},{:.6},{:.6},urn:ogc:def:crs:EPSG::4326",
        bbox.min().y,
        bbox.min().x,
        bbox.max().y,
        bbox.max().x,
    )
}

/// One request of a layer.
#[derive(Debug, Clone, Copy)]
pub enum Request {
    /// One answer of an ArcGIS layer.
    ArcGis {
        query: &'static str,
        out_fields: &'static str,
    },
    /// One answer of a WFS with at most `count` features; with `None` from the first feature, as
    /// many as the service gives.
    Wfs {
        service: &'static str,
        type_name: &'static str,
        count: Option<usize>,
    },
    /// A WFS read page by page: a page starts every `page` features, until one is empty or
    /// `max_pages` are read. A short page is not the last one.
    WfsPages {
        service: &'static str,
        type_name: &'static str,
        page: usize,
        max_pages: usize,
        /// What the pages hold, for the error text.
        what: &'static str,
    },
}

/// One layer of the notes.
pub struct Layer {
    /// The key under which the engine stores the layer.
    pub key: &'static str,
    /// The requests whose answers make the layer, in this order.
    pub requests: &'static [Request],
    /// The properties a stored feature keeps.
    pub keep: &'static [&'static str],
    /// What a stored feature means; `None` when it says nothing.
    pub finding: fn(&Value) -> Option<FindingKind>,
}

/// The keys of `layers`, for [`PermitSourceInfo::layers`].
pub const fn keys<const N: usize>(layers: &[Layer; N]) -> [&'static str; N] {
    let mut keys = [""; N];
    let mut i = 0;
    while i < N {
        keys[i] = layers[i].key;
        i += 1;
    }
    keys
}

/// A permit source read by a table of layers.
pub struct LayerSource {
    pub info: PermitSourceInfo,
    pub country: Country,
    pub layers: &'static [Layer],
}

impl Request {
    /// Adds the features of the request to `found`, each cut down to `keep`.
    fn fetch(
        self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        keep: &[&str],
        found: &mut Vec<Value>,
    ) -> Result<(), FetchError> {
        // One answer: the number of features sent, before those without a shape are dropped.
        let mut ask = |url: &str| -> Result<usize, FetchError> {
            let features = get_limited_with_retries(fetcher, url, part, MAX_BYTES, |bytes| {
                read_page(url, bytes)
            })?;
            let sent = features.len();
            found.extend(features.into_iter().filter_map(|f| slim(f, keep)));
            Ok(sent)
        };
        match self {
            Request::ArcGis { query, out_fields } => {
                ask(&arcgis_query_url(query, out_fields, bbox))?;
            }
            Request::Wfs {
                service,
                type_name,
                count,
            } => {
                let paging = match count {
                    Some(count) => format!("count={count}"),
                    None => "startIndex=0".to_string(),
                };
                ask(&wfs_geojson_url(service, type_name, bbox, &paging))?;
            }
            Request::WfsPages {
                service,
                type_name,
                page,
                max_pages,
                what,
            } => {
                let url_of = |n: usize| {
                    let paging = format!("startIndex={}", n * page);
                    wfs_geojson_url(service, type_name, bbox, &paging)
                };
                let mut n = 0;
                follow_links(service, what, max_pages, url_of(0), |url| {
                    let sent = ask(url)?;
                    n += 1;
                    Ok((sent > 0 && n < max_pages).then(|| url_of(n)))
                })?;
            }
        }
        Ok(())
    }
}

impl PermitSource for LayerSource {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(self.country)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.layers
            .iter()
            .map(|layer| {
                let mut found = Vec::new();
                for request in layer.requests {
                    request.fetch(fetcher, bbox, part, layer.keep, &mut found)?;
                }
                Ok(found)
            })
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let Some(layer) = self.layers.iter().find(|l| l.key == layer) else {
            return Vec::new();
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: (layer.finding)(feature)?,
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::permits::{PermitSection, Wording};
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;
    use serde_json::json;

    fn bbox() -> Rect<f64> {
        Rect::new(coord! { x: 10.0, y: 59.0 }, coord! { x: 11.0, y: 60.0 })
    }

    #[test]
    fn the_arcgis_box_is_longitude_first() {
        assert_eq!(
            arcgis_query_url("https://h/s/0/query", "a,b", &bbox()),
            "https://h/s/0/query?where=1%3D1&geometry=10.000000,59.000000,11.000000,60.000000\
             &geometryType=esriGeometryEnvelope&inSR=4326&outSR=4326\
             &spatialRel=esriSpatialRelIntersects&outFields=a,b&returnGeometry=true&f=geojson"
        );
    }

    #[test]
    fn the_wfs_box_is_latitude_first() {
        assert_eq!(
            wfs_geojson_url("https://h/wfs", "x:y", &bbox(), "count=10"),
            "https://h/wfs?service=WFS&version=2.0.0&request=GetFeature&typeNames=x:y\
             &outputFormat=application/json&srsName=EPSG:4326&count=10\
             &bbox=59.000000,10.000000,60.000000,11.000000,urn:ogc:def:crs:EPSG::4326"
        );
    }

    fn name(feature: &Value) -> Option<FindingKind> {
        Some(FindingKind::Monument {
            kind: crate::geojson_page::property(feature, "n")?,
            link: None,
        })
    }

    const LAYERS: [Layer; 2] = [
        Layer {
            key: "one",
            requests: &[
                Request::Wfs {
                    service: "https://h/wfs",
                    type_name: "a",
                    count: Some(5),
                },
                Request::Wfs {
                    service: "https://h/wfs",
                    type_name: "b",
                    count: None,
                },
            ],
            keep: &["n"],
            finding: name,
        },
        Layer {
            key: "paged",
            requests: &[Request::WfsPages {
                service: "https://h/wfs",
                type_name: "c",
                page: 2,
                max_pages: 3,
                what: "points",
            }],
            keep: &["n"],
            finding: name,
        },
    ];
    const KEYS: [&str; 2] = keys(&LAYERS);

    fn source() -> LayerSource {
        let text = Wording { en: "x", de: "x" };
        LayerSource {
            info: PermitSourceInfo {
                key: "t",
                label: text,
                what: text,
                credit: "c",
                note: None,
                sampled: false,
                gaps: None,
                layers: &KEYS,
                sections: &[PermitSection::Monuments],
                offices: None,
            },
            country: Country::No,
            layers: &LAYERS,
        }
    }

    fn page(names: &[&str]) -> Vec<u8> {
        let features: Vec<Value> = names
            .iter()
            .map(|n| {
                json!({"type": "Feature", "properties": {"n": n, "drop": "y"},
                       "geometry": {"type": "Point", "coordinates": [10.5, 59.5]}})
            })
            .collect();
        serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features})).unwrap()
    }

    #[test]
    fn a_layer_joins_its_requests_and_reads_pages_to_an_empty_one() {
        let fetcher = MapFetcher::default();
        let url = |t: &str, paging: &str| wfs_geojson_url("https://h/wfs", t, &bbox(), paging);
        fetcher.insert(&url("a", "count=5"), page(&["a1"]));
        fetcher.insert(&url("b", "startIndex=0"), page(&["b1"]));
        fetcher.insert(&url("c", "startIndex=0"), page(&["c1"]));
        fetcher.insert(&url("c", "startIndex=2"), page(&[]));
        let dir = tempfile::tempdir().unwrap();
        let layers = source()
            .fetch(&fetcher, &bbox(), &dir.path().join("part"))
            .unwrap();
        let found = |layer: &str, i: usize| -> Vec<String> {
            source()
                .findings(layer, &layers[i])
                .into_iter()
                .map(|f| match f.kind {
                    FindingKind::Monument { kind, .. } => kind,
                    other => panic!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(found("one", 0), ["a1", "b1"]);
        assert_eq!(found("paged", 1), ["c1"]);
        assert_eq!(layers[0][0]["properties"], json!({"n": "a1"}));
        assert!(source().findings("other", &layers[0]).is_empty());
    }
}
