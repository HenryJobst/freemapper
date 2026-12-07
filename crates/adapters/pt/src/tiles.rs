// SPDX-License-Identifier: AGPL-3.0-or-later

//! The terrain tiles of the DGT (MDT-2m, LiDAR 2024): 1 km squares of 2 m Float32 cells in
//! PT-TM06 (EPSG:3763). The open STAC catalogue of the DGT names the tiles under a map area; the
//! files themselves are downloads behind a login of the data centre, so the person downloads
//! them in the browser and puts them into the tile folder of the cache. freemapper never asks for
//! the login.

use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::error::{FetchError, TileToDownload};
use freemapper_adapter_api::fetch::{Fetcher, one_line};
use freemapper_georef::crs::BoundingBox;
use freemapper_sources::float_tiff::decode_float_tiff;
use freemapper_sources::raster::Raster;
use serde_json::Value;

use crate::tm06;

/// The items of the collection of the 2 m terrain model in the STAC catalogue.
pub const STAC_URL: &str = "https://dgt-be.a.incd.pt:8081/collections/MDT-2m/items";
/// The item of a tile in the data centre: open, it answers JSON with the link of the download.
pub const PAGE_URL: &str = "https://cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items";
/// The downloads of the data centre: behind its login, so a person opens them in the browser.
pub const DOWNLOAD_URL: &str = "https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/";
/// Items per page of the search (the catalogue answers 10 without it).
pub const LIMIT: u32 = 100;
/// The most pages one search follows: a catalogue that links its pages in a loop must end.
const MAX_PAGES: usize = 20;
/// The side of a tile, in metres.
pub const TILE_M: f64 = 1000.0;
/// The cell of a tile, in metres.
pub const CELL_M: f64 = 2.0;
/// The size of a tile file, in MB.
pub const TILE_MB: f64 = 1.0;
/// How far the bounds of a file may lie from those of its item, in metres.
const BOUNDS_TOLERANCE_M: f64 = 1.0;
/// At or below this a height is no data (the tiles write -999).
const NODATA_BELOW: f32 = -998.0;
/// The GeoTIFF tag of the GeoKeys and the key of the projected CRS.
const GEO_KEY_DIRECTORY: u16 = 34735;
const PROJECTED_CS_TYPE: u16 = 3072;
/// The GeoKey value of a CRS that the file defines itself instead of naming an EPSG code.
const USER_DEFINED: u16 = 32767;

/// A tile the catalogue lists: its id, the file name of its download and its square in
/// EPSG:3763.
#[derive(Debug, Clone, PartialEq)]
pub struct TileItem {
    pub id: String,
    /// The name of the file the data centre gives (`<id>_v01.tif`), when the catalogue names one.
    pub file: Option<String>,
    pub bounds: BoundingBox,
}

impl TileItem {
    /// The page of the tile in the data centre.
    pub fn page(&self) -> String {
        format!("{PAGE_URL}/{}", self.id)
    }

    /// The tile as a person downloads it: the link of its download, asked of the open item of
    /// the data centre, or the item itself when that fails.
    pub fn to_download(&self, fetcher: &dyn Fetcher) -> TileToDownload {
        let link = fetcher
            .get(&self.page())
            .ok()
            .and_then(|body| parse_download_link(&body));
        TileToDownload {
            id: self.id.clone(),
            page: link.unwrap_or_else(|| self.page()),
        }
    }
}

/// The link of the download in the answer of an item of the data centre: only one of
/// [`DOWNLOAD_URL`] with a token of hex digits, since the answer is passed on to a person.
pub fn parse_download_link(body: &[u8]) -> Option<String> {
    let answer: Value = serde_json::from_slice(body).ok()?;
    let href = answer.pointer("/data/assets/data/href")?.as_str()?;
    let token = href.strip_prefix(DOWNLOAD_URL)?;
    ((16..=128).contains(&token.len()) && token.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| href.to_string())
}

/// Whether `name` is fit to be a file name: the catalogue is not trusted with a path.
fn is_name(name: &str) -> bool {
    (1..=100).contains(&name.len())
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}

/// The search for the tiles under `bbox_wgs84` (west, south, east, north in degrees).
pub fn search_url(bbox_wgs84: [f64; 4]) -> String {
    let [west, south, east, north] = bbox_wgs84;
    format!("{STAC_URL}?bbox={west:.6},{south:.6},{east:.6},{north:.6}&limit={LIMIT}")
}

fn http(url: &str, message: String) -> FetchError {
    FetchError::Http {
        url: url.to_string(),
        message,
    }
}

/// The square of an item in EPSG:3763: the corners of its WGS 84 geometry projected and
/// rounded to whole metres (they lie on the kilometres of the grid).
fn bounds_of(feature: &Value) -> Option<BoundingBox> {
    let ring = feature
        .pointer("/geometry/coordinates/0")?
        .as_array()?
        .iter()
        .filter_map(|point| {
            let lon = point.get(0)?.as_f64()?;
            let lat = point.get(1)?.as_f64()?;
            let (x, y) = tm06::pt_tm06().forward(lat, lon);
            Some((x.round(), y.round()))
        })
        .collect::<Vec<_>>();
    let first = *ring.first()?;
    let mut b = BoundingBox {
        min_e: first.0,
        min_n: first.1,
        max_e: first.0,
        max_n: first.1,
    };
    for (x, y) in ring {
        b.min_e = b.min_e.min(x);
        b.min_n = b.min_n.min(y);
        b.max_e = b.max_e.max(x);
        b.max_n = b.max_n.max(y);
    }
    (b.max_e > b.min_e && b.max_n > b.min_n).then_some(b)
}

fn item_of(feature: &Value) -> Option<TileItem> {
    let id = feature.get("id")?.as_str()?;
    if !is_name(id) {
        return None;
    }
    let file = feature
        .pointer("/assets/Data/href")
        .and_then(Value::as_str)
        .and_then(|href| href.split(['?', '#']).next()?.rsplit('/').next())
        .filter(|name| is_name(name))
        .map(str::to_string);
    Some(TileItem {
        id: id.to_string(),
        file,
        bounds: bounds_of(feature)?,
    })
}

/// The items of one answer of the catalogue and the address of the next page.
pub fn parse_page(body: &[u8], url: &str) -> Result<(Vec<TileItem>, Option<String>), FetchError> {
    let answer: Value = serde_json::from_slice(body).map_err(|e| {
        let start = one_line(&String::from_utf8_lossy(&body[..body.len().min(200)]), 200);
        http(url, format!("the answer is no JSON ({e}): {start}"))
    })?;
    let Some(features) = answer.get("features").and_then(Value::as_array) else {
        return Err(http(
            url,
            "the answer of the catalogue has no features".to_string(),
        ));
    };
    let next = answer
        .get("links")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|link| link.get("rel").and_then(Value::as_str) == Some("next"))
        .and_then(|link| link.get("href")?.as_str())
        .map(str::to_string);
    Ok((features.iter().filter_map(item_of).collect(), next))
}

/// The tiles under `bbox_wgs84`, each once, by id; the pages are followed by their `next` links.
pub fn search(fetcher: &dyn Fetcher, bbox_wgs84: [f64; 4]) -> Result<Vec<TileItem>, FetchError> {
    let mut url = search_url(bbox_wgs84);
    let mut items: Vec<TileItem> = Vec::new();
    for _ in 0..MAX_PAGES {
        let body = fetcher.get(&url)?;
        let (page, next) = parse_page(&body, &url)?;
        for item in page {
            if !items.iter().any(|known| known.id == item.id) {
                items.push(item);
            }
        }
        match next {
            Some(next) => url = next,
            None => {
                items.sort_by(|a, b| a.id.cmp(&b.id));
                return Ok(items);
            }
        }
    }
    Err(http(
        &url,
        format!("the search for the terrain tiles has more than {MAX_PAGES} pages"),
    ))
}

/// The folder of the tiles a person downloads, shared by all projects.
pub fn tile_folder(cache: &CacheDir) -> PathBuf {
    cache.provider_dir("portugal").join("mdt-2m")
}

/// The file of `item` in `folder`: `<id>.tif`, or the name the data centre gives the download.
pub fn find(folder: &Path, item: &TileItem) -> Option<PathBuf> {
    std::iter::once(format!("{}.tif", item.id))
        .chain(item.file.clone())
        .map(|name| folder.join(name))
        .find(|path| path.is_file())
}

/// The EPSG code the GeoKeys of the TIFF name for its projected CRS, if they name one.
fn projected_epsg(bytes: &[u8]) -> Option<u16> {
    let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(bytes)).ok()?;
    let keys = decoder
        .get_tag_u16_vec(tiff::tags::Tag::Unknown(GEO_KEY_DIRECTORY))
        .ok()?;
    // A header of four numbers, then entries of four: key, location, count, value.
    let (entries, _) = keys.get(4..)?.as_chunks::<4>();
    entries
        .iter()
        .find(|[key, location, ..]| *key == PROJECTED_CS_TYPE && *location == 0)
        .map(|entry| entry[3])
}

/// The heights of the tile file `path` of `item`: a Float32 GeoTIFF in EPSG:3763 whose bounds
/// are those of the item. NoData (-999) becomes `NaN`. The error says what is wrong with it.
pub fn read_tile(path: &Path, item: &TileItem) -> Result<Raster<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if let Some(epsg) = projected_epsg(&bytes)
        && epsg != tm06::EPSG as u16
        && epsg != USER_DEFINED
    {
        return Err(format!(
            "it is in EPSG:{epsg}, not in EPSG:{} (PT-TM06)",
            tm06::EPSG
        ));
    }
    let mut raster = decode_float_tiff(&bytes)?;
    let (have, want) = (raster.grid.bounds(), item.bounds);
    let off = [
        have.min_e - want.min_e,
        have.min_n - want.min_n,
        have.max_e - want.max_e,
        have.max_n - want.max_n,
    ];
    if off.iter().any(|d| d.abs() > BOUNDS_TOLERANCE_M) {
        return Err(format!(
            "it covers E {:.0} to {:.0}, N {:.0} to {:.0} in EPSG:3763, not the tile {} (E {:.0} \
             to {:.0}, N {:.0} to {:.0})",
            have.min_e,
            have.max_e,
            have.min_n,
            have.max_n,
            item.id,
            want.min_e,
            want.max_e,
            want.min_n,
            want.max_n
        ));
    }
    for z in &mut raster.data {
        if *z <= NODATA_BELOW {
            *z = f32::NAN;
        }
    }
    Ok(raster)
}

/// Synthetic catalogue answers and tile files, for the tests of this crate.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use freemapper_sources::raster::GridSpec;
    use serde_json::json;

    /// The id of the tile whose square starts at `west` and ends at `north` (EPSG:3763), as the
    /// DGT names them.
    pub fn id_at(west: f64, north: f64) -> String {
        format!(
            "MDT-2m-{:03}{:03}-07-2024",
            ((west + 200_000.0) / 1000.0) as i64,
            ((north + 300_000.0) / 1000.0) as i64
        )
    }

    /// An item of the catalogue for the 1 km square with the corner (`west`, `north`).
    pub fn feature(west: f64, north: f64) -> Value {
        let id = id_at(west, north);
        let corner = |x: f64, y: f64| {
            let (lat, lon) = tm06::pt_tm06().inverse(x, y);
            json!([lon, lat])
        };
        let (east, south) = (west + TILE_M, north - TILE_M);
        json!({
            "id": id,
            "type": "Feature",
            "collection": "MDT-2m",
            "bbox": [0, 0, 0, 0],
            "geometry": {"type": "Polygon", "coordinates": [[
                corner(west, north), corner(west, south), corner(east, south),
                corner(east, north), corner(west, north)
            ]]},
            "properties": {"datetime": "2025-04-02T00:00:00Z", "file:size": 1_001_129},
            "assets": {"Data": {
                "href": format!("https://stor-002.a.acnca.pt:9000/lidar/MDT2m/{id}_v01.tif"),
                "type": "image/tiff; application=geotiff"
            }}
        })
    }

    /// A page of the catalogue with `features` and a `next` link.
    pub fn page(features: Vec<Value>, next: Option<&str>) -> Vec<u8> {
        let mut links = vec![json!({"rel": "self", "href": STAC_URL})];
        if let Some(next) = next {
            links.push(json!({"rel": "next", "href": next, "method": "GET"}));
        }
        json!({
            "type": "FeatureCollection",
            "context": {"limit": LIMIT, "returned": features.len()},
            "features": features,
            "links": links
        })
        .to_string()
        .into_bytes()
    }

    /// A tile as the DGT writes it: Float32, 2 m, the square with the corner (`west`, `north`),
    /// GeoKeys naming `epsg`, heights `z(e, n)` at the cell centres.
    pub fn geotiff(west: f64, north: f64, epsg: u16, z: impl Fn(f64, f64) -> f32) -> Vec<u8> {
        let grid = GridSpec {
            west,
            north,
            pixel_size: CELL_M,
            width: (TILE_M / CELL_M) as u32,
            height: (TILE_M / CELL_M) as u32,
        };
        let mut data = Vec::with_capacity((grid.width * grid.height) as usize);
        for y in 0..grid.height {
            for x in 0..grid.width {
                data.push(z(
                    west + (f64::from(x) + 0.5) * CELL_M,
                    north - (f64::from(y) + 0.5) * CELL_M,
                ));
            }
        }
        encode(&grid, &data, epsg)
    }

    /// `data` on `grid` as a Float32 GeoTIFF with the GeoKeys of a projected `epsg`.
    pub fn encode(grid: &GridSpec, data: &[f32], epsg: u16) -> Vec<u8> {
        use tiff::tags::Tag;
        let mut tiff = std::io::Cursor::new(Vec::new());
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff).unwrap();
        let mut image = encoder
            .new_image::<tiff::encoder::colortype::Gray32Float>(grid.width, grid.height)
            .unwrap();
        let e = image.encoder();
        e.write_tag(
            Tag::ModelPixelScaleTag,
            &[grid.pixel_size, grid.pixel_size, 0.0][..],
        )
        .unwrap();
        e.write_tag(
            Tag::ModelTiepointTag,
            &[0.0, 0.0, 0.0, grid.west, grid.north, 0.0][..],
        )
        .unwrap();
        e.write_tag(
            Tag::Unknown(GEO_KEY_DIRECTORY),
            &[1u16, 1, 0, 2, 1024, 0, 1, 1, PROJECTED_CS_TYPE, 0, 1, epsg][..],
        )
        .unwrap();
        image.write_data(data).unwrap();
        tiff.into_inner()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::raster::GridSpec;

    /// The tile `MDT-2m-091204-07-2024` west of Sintra, as the catalogue answered on 2026-12-07.
    const SINTRA: &str = r#"{"type":"FeatureCollection","context":{"limit":10,"matched":1,"returned":1},
      "features":[{"id":"MDT-2m-091204-07-2024","bbox":[-9.3877828,38.7878067,-9.3761181,38.7969357],
      "type":"Feature","geometry":{"type":"Polygon","coordinates":[[[-9.3877828,38.7968126],
      [-9.3876249,38.7878067],[-9.3761181,38.7879297],[-9.3762746,38.7969357],[-9.3877828,38.7968126]]]},
      "collection":"MDT-2m","properties":{"version":"01","datetime":"2025-04-02T00:00:00Z","file:size":1001129},
      "assets":{"Data":{"href":"https://stor-002.a.acnca.pt:9000/lidar/MDT2m/MDT-2m-091204-07-2024_v01.tif",
      "type":"image/tiff; application=geotiff","roles":["data","visual"]}}}],
      "links":[{"rel":"self","type":"application/geo+json","href":"https://dgt-be.a.incd.pt:8081/collections/MDT-2m/items"}]}"#;

    #[test]
    fn an_answer_of_the_catalogue_gives_the_id_the_file_and_the_square_in_pt_tm06() {
        let (items, next) = parse_page(SINTRA.as_bytes(), STAC_URL).unwrap();
        assert_eq!(next, None);
        assert_eq!(
            items,
            [TileItem {
                id: "MDT-2m-091204-07-2024".into(),
                file: Some("MDT-2m-091204-07-2024_v01.tif".into()),
                bounds: BoundingBox {
                    min_e: -109_000.0,
                    min_n: -97_000.0,
                    max_e: -108_000.0,
                    max_n: -96_000.0,
                },
            }]
        );
        assert_eq!(
            items[0].page(),
            "https://cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items/MDT-2m-091204-07-2024"
        );
        assert_eq!(id_at(-109_000.0, -96_000.0), items[0].id);
    }

    /// The item of `MDT-2m-090204-07-2024` in the data centre, as it answered on 2026-12-07 (cut).
    const ITEM: &str = r#"{"status":200,"message":"OK","data":{"id":"MDT-2m-090204-07-2024",
      "type":"Feature","assets":{"data":{"href":"https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/e10bfed1e6bb0ca109f1cbf379646fa45845af4f601be3e229e0874f180f4b9f",
      "type":"image/tiff; application=geotiff","roles":["data","visual"]}},"collection":"MDT-2m"}}"#;

    #[test]
    fn the_item_of_the_data_centre_gives_the_link_of_the_download() {
        assert_eq!(
            parse_download_link(ITEM.as_bytes()).as_deref(),
            Some(
                "https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/e10bfed1e6bb0ca109f1cbf379646fa45845af4f601be3e229e0874f180f4b9f"
            )
        );
        // Only a download of the data centre with a token of hex digits is taken.
        for href in [
            "https://evil.example/dgt-be/v1/download/e10bfed1e6bb0ca1",
            "https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/../auth/login",
            "https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/",
            "https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/e10bfed1e6bb0ca1?x=1",
        ] {
            let body = ITEM.replace(
                "https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/e10bfed1e6bb0ca109f1cbf379646fa45845af4f601be3e229e0874f180f4b9f",
                href,
            );
            assert_eq!(parse_download_link(body.as_bytes()), None, "{href}");
        }
        assert_eq!(parse_download_link(b"<html>login</html>"), None);
    }

    #[test]
    fn a_tile_to_download_names_its_download_or_else_its_page() {
        let item = TileItem {
            id: "MDT-2m-090204-07-2024".into(),
            file: None,
            bounds: BoundingBox {
                min_e: -110_000.0,
                min_n: -97_000.0,
                max_e: -109_000.0,
                max_n: -96_000.0,
            },
        };
        let fetcher = MapFetcher::default();
        assert_eq!(item.to_download(&fetcher).page, item.page());
        fetcher.insert(&item.page(), ITEM.as_bytes().to_vec());
        assert!(
            item.to_download(&fetcher)
                .page
                .starts_with("https://cdd.dgterritorio.gov.pt/dgt-be/v1/download/e10bfed1")
        );
    }

    #[test]
    fn an_item_with_a_path_for_a_name_or_without_geometry_is_left_out() {
        let mut odd = feature(-109_000.0, -96_000.0);
        odd["id"] = "../../etc/passwd".into();
        let mut bare = feature(-108_000.0, -96_000.0);
        bare["geometry"] = Value::Null;
        let mut hidden = feature(-107_000.0, -96_000.0);
        hidden["assets"]["Data"]["href"] = "https://x.example/lidar/..".into();
        let (items, _) = parse_page(&page(vec![odd, bare, hidden], None), STAC_URL).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].file, None);
        assert!(parse_page(b"<html>login</html>", STAC_URL).is_err());
        let error = parse_page(br#"{"type":"FeatureCollection"}"#, STAC_URL).unwrap_err();
        assert!(error.to_string().contains("no features"), "{error}");
    }

    #[test]
    fn the_search_asks_100_a_page_and_follows_the_pages_once_per_tile() {
        let bbox = [-9.39, 38.79, -9.37, 38.80];
        let first = search_url(bbox);
        assert_eq!(
            first,
            "https://dgt-be.a.incd.pt:8081/collections/MDT-2m/items?bbox=-9.390000,38.790000,-9.370000,38.800000&limit=100"
        );
        let second = format!("{STAC_URL}?bbox=x&token=next:MDT-2m:2");
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &first,
            page(
                vec![
                    feature(-108_000.0, -96_000.0),
                    feature(-109_000.0, -96_000.0),
                ],
                Some(&second),
            ),
        );
        fetcher.insert(
            &second,
            page(
                vec![
                    feature(-109_000.0, -96_000.0),
                    feature(-109_000.0, -97_000.0),
                ],
                None,
            ),
        );
        let ids: Vec<String> = search(&fetcher, bbox)
            .unwrap()
            .into_iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(
            ids,
            [
                "MDT-2m-091203-07-2024",
                "MDT-2m-091204-07-2024",
                "MDT-2m-092204-07-2024"
            ]
        );
        assert_eq!(fetcher.calls.get(), 2);
    }

    #[test]
    fn a_catalogue_that_never_ends_its_pages_is_an_error() {
        let bbox = [-9.39, 38.79, -9.37, 38.80];
        let fetcher = MapFetcher::default();
        let first = search_url(bbox);
        fetcher.insert(&first, page(vec![], Some(&first)));
        let error = search(&fetcher, bbox).unwrap_err();
        assert!(error.to_string().contains("more than 20 pages"), "{error}");
        assert_eq!(fetcher.calls.get(), 20);
    }

    #[test]
    fn a_tile_is_found_by_its_id_or_by_the_name_of_the_download() {
        let folder = tempfile::tempdir().unwrap();
        let (items, _) = parse_page(SINTRA.as_bytes(), STAC_URL).unwrap();
        let item = &items[0];
        assert_eq!(find(folder.path(), item), None);
        let download = folder.path().join("MDT-2m-091204-07-2024_v01.tif");
        std::fs::write(&download, b"x").unwrap();
        assert_eq!(find(folder.path(), item), Some(download));
        let plain = folder.path().join("MDT-2m-091204-07-2024.tif");
        std::fs::write(&plain, b"x").unwrap();
        assert_eq!(find(folder.path(), item), Some(plain.clone()));
        let nameless = TileItem {
            file: None,
            ..item.clone()
        };
        assert_eq!(find(folder.path(), &nameless), Some(plain));
        // A folder under the name is no tile.
        let other = TileItem {
            id: "MDT-2m-000000-07-2024".into(),
            file: None,
            ..item.clone()
        };
        std::fs::create_dir(folder.path().join("MDT-2m-000000-07-2024.tif")).unwrap();
        assert_eq!(find(folder.path(), &other), None);
    }

    #[test]
    fn the_tile_folder_lies_in_the_cache() {
        let cache = CacheDir::new(PathBuf::from("cache"));
        assert_eq!(tile_folder(&cache), Path::new("cache/portugal/mdt-2m"));
    }

    fn item_at(west: f64, north: f64) -> TileItem {
        TileItem {
            id: id_at(west, north),
            file: None,
            bounds: BoundingBox {
                min_e: west,
                min_n: north - TILE_M,
                max_e: west + TILE_M,
                max_n: north,
            },
        }
    }

    fn written(bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tile.tif");
        std::fs::write(&path, bytes).unwrap();
        (dir, path)
    }

    #[test]
    fn a_tile_is_read_with_its_heights_and_no_data_as_nan() {
        let (west, north) = (-109_000.0, -96_000.0);
        let (_dir, path) = written(&geotiff(west, north, 3763, |e, n| {
            if e < west + 10.0 && n > north - 10.0 {
                -999.0
            } else {
                (e - west) as f32 * 0.1
            }
        }));
        let raster = read_tile(&path, &item_at(west, north)).unwrap();
        assert_eq!(raster.grid.bounds(), item_at(west, north).bounds);
        assert!(raster.get(0, 0).is_nan());
        assert!(
            (raster.get(10, 0) - 2.1).abs() < 1e-4,
            "{}",
            raster.get(10, 0)
        );
        assert!((raster.get(499, 499) - 99.9).abs() < 1e-3);
        // A CRS the file defines itself is judged by its bounds alone.
        let (_dir, own) = written(&geotiff(west, north, 32767, |_, _| 5.0));
        assert!(read_tile(&own, &item_at(west, north)).is_ok());
    }

    #[test]
    fn a_tile_in_another_crs_or_of_another_square_is_refused_with_the_reason() {
        let (west, north) = (-109_000.0, -96_000.0);
        let (_dir, utm) = written(&geotiff(west, north, 25829, |_, _| 5.0));
        let error = read_tile(&utm, &item_at(west, north)).unwrap_err();
        assert!(error.contains("EPSG:25829"), "{error}");
        let (_dir, shifted) = written(&geotiff(west + 1000.0, north, 3763, |_, _| 5.0));
        let error = read_tile(&shifted, &item_at(west, north)).unwrap_err();
        assert!(
            error.contains("covers E -108000 to -107000") && error.contains("MDT-2m-091204"),
            "{error}"
        );
        // Within a metre the bounds are the item's.
        let (_dir, close) = written(&geotiff(west + 0.5, north - 0.5, 3763, |_, _| 5.0));
        assert!(read_tile(&close, &item_at(west, north)).is_ok());
        let (_dir, far) = written(&geotiff(west, north - 1.5, 3763, |_, _| 5.0));
        assert!(read_tile(&far, &item_at(west, north)).is_err());
        let (_dir, garbage) = written(b"no tiff");
        assert!(read_tile(&garbage, &item_at(west, north)).is_err());
    }

    #[test]
    fn a_tile_off_its_square_on_any_one_side_is_refused_and_one_metre_off_is_taken() {
        let (west, north) = (-109_000.0, -96_000.0);
        let item = item_at(west, north);
        let narrow = |grid: GridSpec| {
            let data = vec![5.0f32; (grid.width * grid.height) as usize];
            written(&encode(&grid, &data, 3763))
        };
        let full = GridSpec {
            west,
            north,
            pixel_size: CELL_M,
            width: 500,
            height: 500,
        };
        // One side off by 2 m at a time, inward and outward: the west, the south, the east, the
        // north edge.
        for grid in [
            GridSpec {
                west: west - 2.0,
                width: 501,
                ..full
            },
            GridSpec {
                height: 501,
                ..full
            },
            GridSpec { width: 501, ..full },
            GridSpec {
                north: north + 2.0,
                height: 501,
                ..full
            },
            GridSpec {
                west: west + 2.0,
                width: 499,
                ..full
            },
            GridSpec {
                height: 499,
                ..full
            },
            GridSpec { width: 499, ..full },
            GridSpec {
                north: north - 2.0,
                height: 499,
                ..full
            },
        ] {
            let (_dir, path) = narrow(grid);
            assert!(read_tile(&path, &item).is_err(), "{grid:?}");
        }
        let (_dir, exact) = written(&geotiff(west + 1.0, north, 3763, |_, _| 5.0));
        assert!(read_tile(&exact, &item).is_ok());
    }

    #[test]
    fn an_item_whose_square_has_no_area_is_left_out() {
        let mut flat = feature(-109_000.0, -96_000.0);
        let mut thin = feature(-108_000.0, -96_000.0);
        let corner = |x: f64, y: f64| {
            let (lat, lon) = tm06::pt_tm06().inverse(x, y);
            serde_json::json!([lon, lat])
        };
        flat["geometry"]["coordinates"] = serde_json::json!([[
            corner(-109_000.0, -96_000.0),
            corner(-108_000.0, -96_000.0),
            corner(-109_000.0, -96_000.0)
        ]]);
        thin["geometry"]["coordinates"] = serde_json::json!([[
            corner(-108_000.0, -96_000.0),
            corner(-108_000.0, -97_000.0),
            corner(-108_000.0, -96_000.0)
        ]]);
        let (items, _) = parse_page(
            &page(vec![flat, thin, feature(-107_000.0, -96_000.0)], None),
            STAC_URL,
        )
        .unwrap();
        assert_eq!(items.len(), 1);
    }

    #[test]
    fn a_tile_of_whole_numbers_is_refused() {
        let grid = GridSpec {
            west: -109_000.0,
            north: -96_000.0,
            pixel_size: 2.0,
            width: 500,
            height: 500,
        };
        let mut tiff = std::io::Cursor::new(Vec::new());
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut tiff).unwrap();
        let mut image = encoder
            .new_image::<tiff::encoder::colortype::Gray16>(grid.width, grid.height)
            .unwrap();
        image
            .encoder()
            .write_tag(tiff::tags::Tag::ModelPixelScaleTag, &[2.0, 2.0, 0.0][..])
            .unwrap();
        image
            .encoder()
            .write_tag(
                tiff::tags::Tag::ModelTiepointTag,
                &[0.0, 0.0, 0.0, grid.west, grid.north, 0.0][..],
            )
            .unwrap();
        image.write_data(&vec![5u16; 250_000]).unwrap();
        let (_dir, path) = written(&tiff.into_inner());
        let error = read_tile(&path, &item_at(-109_000.0, -96_000.0)).unwrap_err();
        assert!(error.contains("32-bit float"), "{error}");
    }
}
