// SPDX-License-Identifier: AGPL-3.0-or-later

//! GeoSN Saxony open data (dl-de/by-2-0, source note "GeoSN"): 2 km tiles of the terrain and
//! surface models, their currency and download links from the ArcGIS tile index.

use crate::sources::lgb::ProductTiles as _;
use freemapper_adapter_api::fetch::get_with_retries;
#[cfg(any(test, feature = "testing"))]
use std::borrow::Cow;
use std::path::Path;

use chrono::NaiveDate;
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, ProviderInfo, RasterArea, RasterBackend, RasterKind, StoredRasters,
};
use freemapper_adapter_api::records::AdapterId;
use freemapper_sources::raster_fetch::{
    fetch_wms_orthophoto, raster_tiles, say_kept_surface_tiles, tile_record,
};
use freemapper_sources::wms::OrthophotoSource;
use serde_json::Value;

use crate::crs::BoundingBox;
#[cfg(any(test, feature = "testing"))]
use crate::crs::Crs;
use crate::fetch::{FetchError, Fetcher};
use crate::lgb::TileProvider;
use crate::note::{Arg, note};
use crate::raster::GridSpec;
use crate::sources::lgb::Product;
use crate::sources::wms::{self, WmsService};
use crate::tile_fetch::{
    TilePaths as _, TileProducts, fetch_tiles_at, fetch_tiles_each_at, tile_inputs,
};
use crate::tiles::TileId;

/// The orthophoto WMS (DOP20 RGB, released flights): where the manifest of Saxony says it is
/// (`[orthophoto]`, issue #273); the tests are held to these values.
#[cfg(any(test, feature = "testing"))]
pub const WMS_URL: &str = "https://geodienste.sachsen.de/wms_geosn_dop-rgb/guest";
#[cfg(any(test, feature = "testing"))]
const WMS_LAYER: &str = "sn_dop_020";
/// The orthophoto WMS of GeoSN (EPSG:25833), as the manifest of Saxony declares it.
#[cfg(any(test, feature = "testing"))]
pub const WMS: WmsService = WmsService {
    url: Cow::Borrowed(WMS_URL),
    layer: Cow::Borrowed(WMS_LAYER),
    crs: Crs::Utm33,
    extra: Cow::Borrowed(""),
    max_px: 4000,
};
const WMS_INFO_LAYER: &str = "sn_dop_020_info";
pub use crate::sources::wms::ORTHOPHOTO_PIXEL_M;

/// The ArcGIS tile index with one layer per product (`Kachel`, `Download`, `Stand`), as the
/// manifest of Saxony declares it (`index` of its `endpoints`); the tests are held to it.
#[cfg(any(test, feature = "testing"))]
pub const INDEX_URL: &str = "https://geodienste.sachsen.de/ags-relay/ArcGISServer/guest/arcgis/rest/services/geosn/rest_geosn_downloadlinks/MapServer";

/// The addresses GeoSN serves its height models from, besides the orthophoto WMS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addresses {
    /// The ArcGIS tile index (`index` of the manifest of Saxony).
    pub index: String,
    /// The share of the DGM1 tiles, the fallback for a row of the index without a link.
    pub dgm1: String,
    /// The share of the DOM1 tiles, likewise.
    pub dom1: String,
}

impl Addresses {
    /// The addresses `config` states.
    pub fn of(config: &freemapper_adapter_api::rasters::RasterConfig) -> Result<Self, String> {
        Ok(Self {
            index: config.require("geosn", "index")?,
            dgm1: config.require("geosn", "dgm1")?,
            dom1: config.require("geosn", "dom1")?,
        })
    }

    /// The addresses the manifest of Saxony declares.
    pub fn builtin() -> Self {
        static BUILTIN: std::sync::OnceLock<Addresses> = std::sync::OnceLock::new();
        BUILTIN
            .get_or_init(|| {
                Self::of(&crate::states::builtin_raster_config(
                    crate::states::State::Saxony,
                ))
                .expect("the built-in manifest of Saxony names the addresses of GeoSN")
            })
            .clone()
    }
}

/// One row of the tile index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexRow {
    pub tile: TileId,
    /// The latest date of `Stand`.
    pub currency: NaiveDate,
    /// The `Download` link, if the row has one.
    pub url: Option<String>,
}

/// Query of the index layer of `product` for the rows of `tiles` (2 km tiles).
pub fn index_url(index: &str, product: Product, tiles: &[TileId]) -> String {
    let layer = match product {
        Product::SaxonyDsm => 4,
        _ => 6,
    };
    let km = product.grid_km();
    let bounds = tiles.iter().map(|t| t.bounds_km(km));
    let fold = |f: fn(f64, f64) -> f64, pick: fn(&crate::crs::BoundingBox) -> f64, start: f64| {
        bounds.clone().map(|b| pick(&b)).fold(start, f)
    };
    // Shrunk by 1 m: the index also returns tiles that only touch the envelope's edge.
    let min_e = fold(f64::min, |b| b.min_e, f64::INFINITY) + 1.0;
    let min_n = fold(f64::min, |b| b.min_n, f64::INFINITY) + 1.0;
    let max_e = fold(f64::max, |b| b.max_e, f64::NEG_INFINITY) - 1.0;
    let max_n = fold(f64::max, |b| b.max_n, f64::NEG_INFINITY) - 1.0;
    format!(
        "{index}/{layer}/query?f=json&geometry={min_e},{min_n},{max_e},{max_n}\
         &geometryType=esriGeometryEnvelope&inSR=25833&spatialRel=esriSpatialRelIntersects\
         &outFields=Kachel,Download,Stand&returnGeometry=false"
    )
}

/// The latest `YYYY-MM-DD` date in a `Stand` value such as `2024-11-27, 2024-11-30 bis 2024-12-28`.
pub fn latest_date(stand: &str) -> Option<NaiveDate> {
    stand
        .char_indices()
        .filter_map(|(i, _)| stand.get(i..i + 10)?.parse::<NaiveDate>().ok())
        .max()
}

/// The rows of an index answer and how many it left out.
#[derive(Debug, Default)]
pub struct Index {
    pub rows: Vec<IndexRow>,
    /// Rows without a usable tile name (`Kachel`), left out.
    pub unusable: usize,
    /// Rows without a readable date (`Stand`), left out.
    pub undated: usize,
}

/// The rows of an index answer; rows without a readable tile or date are left out and counted.
pub fn parse_index(json: &str) -> Result<Index, String> {
    let answer: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if let Some(error) = answer.get("error") {
        return Err(format!("tile index error: {error}"));
    }
    let features = answer["features"]
        .as_array()
        .ok_or("tile index answer without features")?;
    let mut index = Index::default();
    for feature in features {
        let attributes = &feature["attributes"];
        let tile = attributes["Kachel"]
            .as_str()
            .filter(|kachel| kachel.len() == 7 && kachel.is_ascii())
            .and_then(|kachel| {
                Some(TileId {
                    east_km: kachel[..3].parse().ok()?,
                    north_km: kachel[3..].parse().ok()?,
                })
            });
        let Some(tile) = tile else {
            index.unusable += 1;
            continue;
        };
        let Some(currency) = attributes["Stand"].as_str().and_then(latest_date) else {
            index.undated += 1;
            continue;
        };
        index.rows.push(IndexRow {
            tile,
            currency,
            url: attributes["Download"].as_str().map(str::to_string),
        });
    }
    Ok(index)
}

/// The GetMap requests covering `grid`; see [`wms::pieces`].
pub fn wms_requests(wms: &WmsService, grid: &GridSpec) -> Vec<(GridSpec, String)> {
    wms::pieces(wms, grid)
}

/// Downloads the orthophoto over `bbox` from the GeoSN WMS; see [`wms::fetch_orthophoto`].
pub fn fetch_orthophoto(
    fetcher: &dyn Fetcher,
    wms: &WmsService,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<(), FetchError> {
    wms::fetch_orthophoto(fetcher, wms, bbox, root, out)
}

/// `v` rounded to millimetres.
fn mm(v: f64) -> f64 {
    wms::mm(v)
}

/// The flight date at the centre of `bbox` from the info layer; `None` when the server does not
/// tell it.
pub fn flight_date(fetcher: &dyn Fetcher, wms: &WmsService, bbox: &BoundingBox) -> Option<String> {
    let (e, n) = (
        mm((bbox.min_e + bbox.max_e) / 2.0),
        mm((bbox.min_n + bbox.max_n) / 2.0),
    );
    let url = format!(
        "{}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetFeatureInfo&LAYERS={WMS_INFO_LAYER}\
         &QUERY_LAYERS={WMS_INFO_LAYER}&STYLES=&CRS=EPSG:25833&BBOX={},{},{},{}&WIDTH=101\
         &HEIGHT=101&I=50&J=50&INFO_FORMAT=text/plain",
        wms.url,
        e - 10.1,
        n - 10.1,
        e + 10.1,
        n + 10.1
    );
    let bytes = get_with_retries(fetcher, &url, |bytes| Ok(bytes.to_vec())).ok()?;
    parse_flight_date(&String::from_utf8_lossy(&bytes))
}

/// The flight date of a `sn_dop_020_info` answer, e.g. `19.03. + 07.04.2024` from
/// `Gebiet: Dresden | Datum: 19.03. + 07.04.2024 | ROHDOP: DOP`.
pub fn parse_flight_date(text: &str) -> Option<String> {
    let after = text.split_once("Datum:")?.1;
    let date = after.split(['|', '\n']).next()?.trim();
    (!date.is_empty()).then(|| date.to_string())
}

/// The rasters of GeoSN (Saxony): terrain and surface model as tiles of 2 km, kept in the cache,
/// and the orthophoto from the WMS for the area.
pub struct GeosnBackend {
    info: ProviderInfo,
    /// The orthophoto WMS, as the manifest says it.
    wms: WmsService,
    /// The tile index and the shares of the models, as the manifest says them.
    addresses: crate::lgb::Addresses,
}

impl GeosnBackend {
    /// The backend that asks `wms` for the orthophoto and the index and shares at `addresses`
    /// for the models.
    pub fn with_addresses(wms: WmsService, addresses: Addresses) -> Self {
        Self {
            wms,
            addresses: crate::lgb::Addresses::builtin().with_geosn(addresses),
            info: ProviderInfo {
                id: AdapterId::built_in(TileProvider::GeoSn.id()),
                cache_dir: Some(TileProvider::GeoSn.id().to_string()),
                terrain_source: "geosn-dgm1".to_string(),
                kind: RasterKind::Tiles {
                    grid_km: Product::SaxonyDtm.grid_km(),
                },
            },
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl GeosnBackend {
    /// The backend with the WMS the manifest of Saxony declares.
    pub fn new() -> Self {
        Self::with_addresses(WMS, Addresses::builtin())
    }
}

#[cfg(any(test, feature = "testing"))]
impl Default for GeosnBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for GeosnBackend {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        fetch_rasters(env, project, bbox, (&self.wms, &self.addresses))
    }

    fn derive_inputs(
        &self,
        env: &DeriveEnv<'_>,
        stored: &StoredRasters<'_>,
        area: &RasterArea,
    ) -> DeriveInputs {
        let products = TileProducts {
            required: &[Product::SaxonyDtm],
            orthophoto: None,
            dtm: Product::SaxonyDtm,
            dsm: Product::SaxonyDsm,
        };
        tile_inputs(TileProvider::GeoSn.id(), &products, env, stored, area)
    }
}

/// The GeoSN rasters of `bbox`: DGM1 tiles, DOM1 tiles for the nDSM (each one optional: it is
/// only a template; with `skip_surface` only the cached ones recorded before), and the
/// orthophoto from the WMS.
fn fetch_rasters(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    (wms, addresses): (&WmsService, &crate::lgb::Addresses),
) -> Result<(), AdapterError> {
    let (fetcher, mode, skip_surface) = (env.fetcher, env.mode, env.skip_surface);
    let cache = env.cache;
    let tiles = raster_tiles(
        env,
        &project.region_bbox(),
        TileProvider::GeoSn.id(),
        "GeoSN",
        Product::SaxonyDtm.grid_km(),
    );
    let previous = std::mem::take(project.records().tiles);
    let mut records = Vec::new();
    for fetched in fetch_tiles_at(
        addresses,
        fetcher,
        cache,
        Product::SaxonyDtm,
        &tiles,
        mode,
        env.progress,
    )? {
        records.push(tile_record(fetched, &previous, env.progress));
    }
    *project.records().tiles = records;
    project.records().ndsm_tiles.clear();
    project.save()?;
    let dsm = if skip_surface {
        let cached = previous.iter().filter(|r| {
            r.product == Product::SaxonyDsm
                && TileId::parse(&r.tile).is_some_and(|t| {
                    tiles.contains(&t) && cache.tile_path(r.product, t, r.published).exists()
                })
        });
        let r = project.records();
        r.tiles.extend(cached.cloned());
        let kept: Vec<&str> = r
            .tiles
            .iter()
            .filter(|r| r.product == Product::SaxonyDsm)
            .map(|r| r.tile.as_str())
            .collect();
        say_kept_surface_tiles(&kept, env.progress);
        Ok(Vec::new())
    } else {
        fetch_tiles_each_at(
            addresses,
            fetcher,
            cache,
            Product::SaxonyDsm,
            &tiles,
            mode,
            env.progress,
        )
    };
    match dsm {
        Ok(results) => {
            for (tile, result) in results {
                match result {
                    Ok(fetched) => {
                        project
                            .records()
                            .tiles
                            .push(tile_record(fetched, &previous, env.progress))
                    }
                    Err(e) => (env.progress)(note!(
                        "warning-model-tile-unavailable",
                        model = crate::note::model(Product::SaxonyDsm.label()),
                        tile = tile.name(),
                        error = Arg::error(e)
                    )),
                }
            }
        }
        Err(e) => (env.progress)(note!(
            "warning-model-unavailable",
            model = crate::note::model(Product::SaxonyDsm.label()),
            error = Arg::error(e)
        )),
    }
    let flight = || flight_date(fetcher, wms, bbox);
    fetch_wms_orthophoto(
        env,
        project,
        bbox,
        (&OrthophotoSource::Wms(wms.clone()), "GeoSN", &flight, None),
    )?;
    project.save()?;
    Ok(())
}

#[cfg(any(test, feature = "testing"))]
pub mod test_support {
    pub const DGM1_INDEX: &str = include_str!("../../../../tests/fixtures/geosn-index-dgm1.json");
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    const KREUZGYMNASIUM: TileId = TileId {
        east_km: 414,
        north_km: 5654,
    };
    const EAST: TileId = TileId {
        east_km: 416,
        north_km: 5654,
    };

    #[test]
    fn geosn_tile_names_and_members() {
        assert_eq!(
            Product::SaxonyDtm.tile_url(KREUZGYMNASIUM),
            "https://geocloud.landesvermessung.sachsen.de/public.php/dav/files/JCcXyifaNdLDnxZ/dgm1_33414_5654_2_sn_tiff.zip"
        );
        assert_eq!(
            Product::SaxonyDsm.tile_url(KREUZGYMNASIUM),
            "https://geocloud.landesvermessung.sachsen.de/public.php/dav/files/S6wwnFwX7882sZm/dom1_33414_5654_2_sn_tiff.zip"
        );
        assert_eq!(
            Product::SaxonyDtm.raster_member(KREUZGYMNASIUM),
            "dgm1_33414_5654_2_sn.tif"
        );
        assert_eq!(
            Product::SaxonyDsm.world_file_member(KREUZGYMNASIUM),
            "dom1_33414_5654_2_sn.tfw"
        );
        assert_eq!(Product::SaxonyDtm.grid_km(), 2);
        assert_eq!(Product::Dtm.grid_km(), 1);
        assert_eq!(Product::SaxonyDtm.cache_dir_name(), "dgm1");
        assert_eq!(Product::SaxonyDtm.provider_dir_name(), "geosn");
        assert_eq!(Product::Dtm.provider_dir_name(), "lgb");
    }

    #[test]
    fn index_url_is_an_envelope_query() {
        assert_eq!(
            index_url(INDEX_URL, Product::SaxonyDtm, &[KREUZGYMNASIUM, EAST]),
            format!(
                "{INDEX_URL}/6/query?f=json&geometry=414001,5654001,417999,5655999\
                 &geometryType=esriGeometryEnvelope&inSR=25833&spatialRel=esriSpatialRelIntersects\
                 &outFields=Kachel,Download,Stand&returnGeometry=false"
            )
        );
        assert!(
            index_url(INDEX_URL, Product::SaxonyDsm, &[EAST])
                .starts_with(&format!("{INDEX_URL}/4/query?"))
        );
    }

    #[test]
    fn stand_takes_the_latest_date() {
        let date = |s: &str| s.parse::<NaiveDate>().ok();
        assert_eq!(latest_date("2024-11-30"), date("2024-11-30"));
        assert_eq!(
            latest_date("2020-11-24, 2020-11-25, 2020-11-30"),
            date("2020-11-30")
        );
        assert_eq!(
            latest_date("2024-11-27, 2024-11-30 bis 2024-12-28"),
            date("2024-12-28")
        );
        assert_eq!(latest_date(""), None);
        assert_eq!(latest_date("unbekannt"), None);
    }

    /// GitLab issue 37: a tile name of seven bytes with a character of two bytes across the
    /// third was cut inside the character, which is a panic. The row is left out and counted.
    #[test]
    fn a_tile_name_that_is_not_seven_digits_is_left_out_and_counted() {
        let index = |name: &str| {
            parse_index(&format!(
                r#"{{"features":[{{"attributes":{{"Kachel":"{name}","Stand":"2024-11-30"}}}}]}}"#
            ))
            .unwrap()
        };
        assert_eq!(index("4105656").rows[0].tile.east_km, 410);
        // Seven bytes each time: the umlaut takes two, and in the first name the cut after
        // the third byte falls inside it.
        for name in ["41\u{e4}565", "4\u{e4}5656", "41056\u{e4}", "41x5656"] {
            assert_eq!(name.len(), 7);
            let index = index(name);
            assert_eq!((index.rows.len(), index.unusable), (0, 1), "{name}");
        }
        for name in ["41056", "41056567", ""] {
            let index = index(name);
            assert_eq!((index.rows.len(), index.unusable), (0, 1), "{name}");
        }
    }

    #[test]
    fn index_rows_give_currency_and_url() {
        let index = parse_index(DGM1_INDEX).unwrap();
        assert_eq!((index.unusable, index.undated), (0, 0));
        let rows = index.rows;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].tile, KREUZGYMNASIUM);
        assert_eq!(rows[0].currency, "2024-11-30".parse::<NaiveDate>().unwrap());
        assert!(
            rows[0]
                .url
                .as_deref()
                .unwrap()
                .ends_with("/dgm1_33414_5654_2_sn_tiff.zip")
        );
        assert_eq!(rows[1].tile, EAST);
        assert_eq!(rows[2].currency, "2024-12-28".parse::<NaiveDate>().unwrap());
        assert!(parse_index(r#"{"error":{"code":400,"message":"Invalid query"}}"#).is_err());
    }

    fn grid(width: u32, height: u32) -> GridSpec {
        GridSpec {
            west: 415_000.0,
            north: 5_656_000.0,
            pixel_size: ORTHOPHOTO_PIXEL_M,
            width,
            height,
        }
    }

    #[test]
    fn wms_pieces_cover_the_grid() {
        let pieces = wms_requests(&WMS, &grid(9000, 5000));
        let sizes: Vec<(u32, u32)> = pieces.iter().map(|(g, _)| (g.width, g.height)).collect();
        assert_eq!(
            sizes,
            [
                (4000, 4000),
                (4000, 1000),
                (4000, 4000),
                (4000, 1000),
                (1000, 4000),
                (1000, 1000)
            ]
        );
        let (first, url) = &pieces[0];
        assert_eq!((first.west, first.north), (415_000.0, 5_656_000.0));
        assert_eq!(
            url,
            &format!(
                "{WMS_URL}?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=sn_dop_020&STYLES=\
                 &CRS=EPSG:25833&BBOX=415000,5655200,415800,5656000&WIDTH=4000&HEIGHT=4000\
                 &FORMAT=image/jpeg"
            )
        );
        let (last, _) = &pieces[5];
        assert!((last.west - 416_600.0).abs() < 1e-6 && (last.north - 5_655_200.0).abs() < 1e-6);
    }

    /// Answers every GetMap with a JPEG of the requested size, red west of E 415 800, blue east;
    /// GetFeatureInfo with the Dresden flight text.
    struct Wms {
        calls: std::cell::Cell<usize>,
    }

    impl Fetcher for Wms {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.calls.set(self.calls.get() + 1);
            if url.contains("REQUEST=GetFeatureInfo") {
                return Ok(b"Gebiet: Dresden | Datum: 19.03. + 07.04.2024 | ROHDOP: DOP".to_vec());
            }
            let param = |name: &str| -> String {
                url.split('&')
                    .find_map(|p| p.strip_prefix(&format!("{name}=")))
                    .unwrap()
                    .to_string()
            };
            let (w, h): (u32, u32) = (
                param("WIDTH").parse().unwrap(),
                param("HEIGHT").parse().unwrap(),
            );
            let west: f64 = param("BBOX").split(',').next().unwrap().parse().unwrap();
            let rgb = if west < 415_800.0 {
                [255, 0, 0]
            } else {
                [0, 0, 255]
            };
            Ok(crate::fetch::test_support::solid_jpeg(w, h, rgb))
        }
    }

    #[test]
    fn stitched_image_is_georeferenced() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("orthophoto-wms.jpg");
        let bbox = BoundingBox {
            min_e: 415_000.0,
            min_n: 5_655_500.0,
            max_e: 416_000.0,
            max_n: 5_656_000.0,
        };
        let fetcher = Wms {
            calls: std::cell::Cell::new(0),
        };
        fetch_orthophoto(&fetcher, &WMS, &bbox, out.parent().unwrap(), &out).unwrap();
        assert_eq!(
            flight_date(&fetcher, &WMS, &bbox).as_deref(),
            Some("19.03. + 07.04.2024")
        );
        let image = image::open(&out).unwrap().to_rgb8();
        assert_eq!((image.width(), image.height()), (5000, 2500));
        assert!(image.get_pixel(100, 100).0[0] > 200, "west piece is red");
        assert!(image.get_pixel(4900, 100).0[2] > 200, "east piece is blue");
        let world = std::fs::read_to_string(out.with_extension("jgw")).unwrap();
        assert_eq!(
            world,
            GridSpec::covering(&bbox, ORTHOPHOTO_PIXEL_M).world_file()
        );
        // Two pieces and one feature info request.
        assert_eq!(fetcher.calls.get(), 3);
    }

    #[test]
    fn xml_instead_of_jpeg_is_an_error_asked_once() {
        let dir = tempfile::tempdir().unwrap();
        let fetcher = crate::fetch::test_support::MapFetcher::default();
        fetcher.insert_prefix(
            WMS_URL,
            br#"<?xml version="1.0"?><ServiceExceptionReport/>"#.to_vec(),
        );
        let bbox = BoundingBox {
            min_e: 415_000.0,
            min_n: 5_655_900.0,
            max_e: 415_100.0,
            max_n: 5_656_000.0,
        };
        let err = fetch_orthophoto(&fetcher, &WMS, &bbox, dir.path(), &dir.path().join("o.jpg"))
            .unwrap_err();
        assert!(
            err.to_string().contains("the WMS answered with an error"),
            "{err}"
        );
        assert_eq!(fetcher.calls.get(), 1);
        assert!(!dir.path().join("o.jpg").exists());
    }

    #[test]
    fn flight_date_from_feature_info() {
        assert_eq!(
            parse_flight_date("Gebiet: Dresden | Datum: 19.03. + 07.04.2024 | ROHDOP: DOP")
                .as_deref(),
            Some("19.03. + 07.04.2024")
        );
        assert_eq!(
            parse_flight_date("Datum: 2025-04-03\n").as_deref(),
            Some("2025-04-03")
        );
        assert_eq!(parse_flight_date("no information"), None);
    }

    #[test]
    fn the_index_and_the_shares_are_where_the_config_says() {
        assert!(
            index_url("https://x.example/i", Product::SaxonyDtm, &[EAST])
                .starts_with("https://x.example/i/6/query?")
        );
        let addresses = crate::lgb::Addresses::builtin().with_geosn(Addresses {
            index: "https://x.example/i".to_string(),
            dgm1: "https://x.example/g".to_string(),
            dom1: "https://x.example/o".to_string(),
        });
        assert_eq!(
            addresses.currency_url_of(Product::SaxonyDsm),
            "https://x.example/i"
        );
        assert!(
            addresses
                .tile_url_of(Product::SaxonyDtm, KREUZGYMNASIUM)
                .starts_with("https://x.example/g/")
        );
        assert!(
            addresses
                .tile_url_of(Product::SaxonyDsm, KREUZGYMNASIUM)
                .starts_with("https://x.example/o/")
        );
    }
}
