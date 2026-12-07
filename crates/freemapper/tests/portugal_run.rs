// SPDX-License-Identifier: AGPL-3.0-or-later

//! A map in Lisbon from synthetic answers of the DGT: the STAC catalogue lists the 1 km tiles
//! under the box it is asked for, two tiles lie in the tile folder of the cache as a person
//! would have downloaded them (a slope, Float32 in PT-TM06), the WMS answers grey JPEGs, the
//! GeoServer one forest and one park, and the OSM extract is the empty one. Without one of the
//! tiles the fetch stops with the list. Nothing here is data of the DGT.

use std::cell::RefCell;
use std::path::Path;

use freemapper::area::MapArea;
use freemapper::fetch::{Cache, FetchError, FetchMode, Fetcher};
use freemapper::project::{
    MapKind, ProjectError, ProjectFile, derive_project, export_starter_project, fetch_project,
    init_project,
};
use freemapper_adapters_pt::cos::COS_URL;
use freemapper_adapters_pt::orthophoto::WMS_URL;
use freemapper_adapters_pt::tiles::STAC_URL;
use freemapper_adapters_pt::tm06::pt_tm06;
use freemapper_georef::crs::Crs;

/// The seam of two tiles in central Lisbon, in PT-TM06.
const SEAM: (f64, f64) = (-87_000.0, -104_500.0);

/// The two tiles under the map area plus buffer.
const TILES: [&str; 2] = ["MDT-2m-112196-07-2024", "MDT-2m-113196-07-2024"];

/// A square of about 300 m around the seam.
fn area() -> MapArea {
    let (lat, lon) = pt_tm06().inverse(SEAM.0, SEAM.1);
    let (dlat, dlon) = (0.0014, 0.0018);
    let ring = [
        [lon - dlon, lat - dlat],
        [lon + dlon, lat - dlat],
        [lon + dlon, lat + dlat],
        [lon - dlon, lat + dlat],
        [lon - dlon, lat - dlat],
    ];
    let polygon = serde_json::json!({"type": "Polygon", "coordinates": [ring]});
    MapArea::from_geojson(&polygon.to_string()).unwrap()
}

/// The value of `key=` in `url`, up to the next `&`.
fn value<'a>(url: &'a str, key: &str) -> &'a str {
    url.split(key).nth(1).unwrap().split('&').next().unwrap()
}

fn numbers(text: &str) -> Vec<f64> {
    text.split(',').map(|v| v.parse().unwrap()).collect()
}

/// The id of the tile with the corner (`west`, `north`) in PT-TM06.
fn id_at(west: f64, north: f64) -> String {
    format!(
        "MDT-2m-{:03}{:03}-07-2024",
        ((west + 200_000.0) / 1000.0) as i64,
        ((north + 300_000.0) / 1000.0) as i64
    )
}

/// The servers of the test.
struct Dgt {
    extract: String,
    state: String,
    requests: RefCell<Vec<String>>,
}

impl Dgt {
    fn new() -> Self {
        let extract = freemapper::adapters::registry()
            .get("portugal")
            .unwrap()
            .info()
            .osm[0]
            .clone();
        Self {
            extract: extract.url(),
            state: extract.state_url(),
            requests: RefCell::new(Vec::new()),
        }
    }

    /// The items of the catalogue: every 1 km tile under the box in degrees.
    fn items(url: &str) -> Vec<u8> {
        let [west, south, east, north] =
            numbers(value(url, "bbox=").split('&').next().unwrap())[..]
        else {
            panic!("{url}");
        };
        let tm = pt_tm06();
        let corners = [
            tm.forward(south, west),
            tm.forward(south, east),
            tm.forward(north, west),
            tm.forward(north, east),
        ];
        let min_x = corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
        let max_x = corners
            .iter()
            .map(|c| c.0)
            .fold(f64::NEG_INFINITY, f64::max);
        let min_y = corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
        let max_y = corners
            .iter()
            .map(|c| c.1)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut features = Vec::new();
        for col in (min_x / 1000.0).floor() as i64..(max_x / 1000.0).ceil() as i64 {
            for row in (min_y / 1000.0).floor() as i64..(max_y / 1000.0).ceil() as i64 {
                let (x0, y0) = (col as f64 * 1000.0, row as f64 * 1000.0);
                let corner = |x: f64, y: f64| {
                    let (lat, lon) = tm.inverse(x, y);
                    serde_json::json!([lon, lat])
                };
                let id = id_at(x0, y0 + 1000.0);
                features.push(serde_json::json!({
                    "id": id, "type": "Feature", "collection": "MDT-2m",
                    "geometry": {"type": "Polygon", "coordinates": [[
                        corner(x0, y0 + 1000.0), corner(x0, y0), corner(x0 + 1000.0, y0),
                        corner(x0 + 1000.0, y0 + 1000.0), corner(x0, y0 + 1000.0)
                    ]]},
                    "properties": {"datetime": "2025-04-02T00:00:00Z"},
                    "assets": {"Data": {"href": format!(
                        "https://stor-002.a.acnca.pt:9000/lidar/MDT2m/{id}_v01.tif")}}
                }));
            }
        }
        serde_json::json!({"type": "FeatureCollection", "features": features, "links": []})
            .to_string()
            .into_bytes()
    }

    fn jpeg(url: &str) -> Vec<u8> {
        let side = |key: &str| value(url, key).parse::<u32>().unwrap();
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(side("WIDTH="), side("HEIGHT="), image::Rgb([200, 200, 200]))
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        jpeg.into_inner()
    }

    /// A forest west of the seam and a park east of it, 150 m squares, in PT-TM06.
    fn land_cover() -> Vec<u8> {
        let square = |x: f64, y: f64| {
            serde_json::json!({"type": "Polygon", "coordinates": [[
                [x, y], [x + 150.0, y], [x + 150.0, y + 150.0], [x, y + 150.0], [x, y]
            ]]})
        };
        serde_json::json!({"type": "FeatureCollection", "features": [
            {"type": "Feature", "id": "cos2025v1-s2.1", "geometry": square(SEAM.0 - 160.0, SEAM.1 - 75.0),
             "properties": {"ID": 1, "cos25v1_n4_c": "5.1.2.2"}},
            {"type": "Feature", "id": "cos2025v1-s2.2", "geometry": square(SEAM.0 + 10.0, SEAM.1 - 75.0),
             "properties": {"ID": 2, "cos25v1_n4_c": "1.8.1.1"}}
        ]})
        .to_string()
        .into_bytes()
    }
}

impl Fetcher for Dgt {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.requests.borrow_mut().push(url.to_string());
        if url == self.state {
            Ok(b"timestamp=2026-12-07T08:00:00Z\nsequenceNumber=1\n".to_vec())
        } else if url == self.extract {
            Ok(include_bytes!("../../../tests/golden/adapters/empty.osm.pbf").to_vec())
        } else if url.starts_with(STAC_URL) {
            Ok(Self::items(url))
        } else if url.starts_with(WMS_URL) {
            Ok(Self::jpeg(url))
        } else if url.starts_with(COS_URL) {
            Ok(Self::land_cover())
        } else {
            Err(FetchError::NotFound(url.to_string()))
        }
    }
}

/// A tile as the DGT writes it: Float32, 2 m, 500 × 500 cells, GeoKeys of EPSG:3763, a slope
/// rising to the east.
fn tile(west: f64, north: f64) -> Vec<u8> {
    use tiff::tags::Tag;
    let data: Vec<f32> = (0..500 * 500)
        .map(|i| 20.0 + ((west + f64::from(i % 500) * 2.0 + 1.0) - SEAM.0) as f32 * 0.05)
        .collect();
    let mut out = std::io::Cursor::new(Vec::new());
    let mut encoder = tiff::encoder::TiffEncoder::new(&mut out).unwrap();
    let mut image = encoder
        .new_image::<tiff::encoder::colortype::Gray32Float>(500, 500)
        .unwrap();
    let e = image.encoder();
    e.write_tag(Tag::ModelPixelScaleTag, &[2.0, 2.0, 0.0][..])
        .unwrap();
    e.write_tag(
        Tag::ModelTiepointTag,
        &[0.0, 0.0, 0.0, west, north, 0.0][..],
    )
    .unwrap();
    e.write_tag(
        Tag::Unknown(34735),
        &[1u16, 1, 0, 2, 1024, 0, 1, 1, 3072, 0, 1, 3763][..],
    )
    .unwrap();
    image.write_data(&data).unwrap();
    out.into_inner()
}

/// The project folder `name` in `root` with a sprint map of [`area`], and the cache whose tile
/// folder holds the tiles `present`.
fn setup(root: &Path, name: &str, present: &[&str]) -> (std::path::PathBuf, Cache) {
    let dir = root.join(name);
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
    init_project(&dir, &area(), MapKind::Sprint, None, false, date, None).unwrap();
    assert_eq!(ProjectFile::load(&dir).unwrap().crs(), Crs::Utm29);
    let cache = Cache::new(root.join("cache"));
    let folder = root.join("cache/portugal/mdt-2m");
    std::fs::create_dir_all(&folder).unwrap();
    for (id, west) in TILES.iter().zip([-88_000.0, -87_000.0]) {
        if present.contains(id) {
            std::fs::write(folder.join(format!("{id}_v01.tif")), tile(west, -104_000.0)).unwrap();
        }
    }
    (dir, cache)
}

#[test]
fn a_map_of_lisbon_is_made_from_the_tile_folder_and_synthetic_answers_of_the_dgt() {
    let root = tempfile::tempdir().unwrap();
    let (dir, cache) = setup(root.path(), "lisboa", &TILES);
    let server = Dgt::new();
    let lines = RefCell::new(Vec::new());
    let mut note = |note: freemapper::note::Note| {
        lines
            .borrow_mut()
            .push(note.text(&freemapper::note::Lang::english(), &|e, _| e.to_string()));
    };
    fetch_project(&dir, &server, &cache, FetchMode::Online, &mut note).unwrap();
    let requests = server.requests.borrow().clone();
    for service in [STAC_URL, WMS_URL, COS_URL] {
        assert!(
            requests.iter().any(|r| r.starts_with(service)),
            "{service}: {requests:?}"
        );
    }
    assert!(
        requests
            .iter()
            .filter(|r| r.starts_with(WMS_URL))
            .all(|r| r.contains("&CRS=EPSG:3763&")),
        "{requests:?}"
    );
    assert!(
        requests
            .iter()
            .any(|r| r.ends_with("europe/portugal/portugal-latest.osm.pbf")),
        "{requests:?}"
    );
    // No tile file is ever downloaded.
    assert!(
        !requests.iter().any(|r| r.contains("acnca.pt")),
        "{requests:?}"
    );
    for id in TILES {
        assert!(
            lines.borrow().iter().any(|l| l.contains(id)),
            "{id}: {:?}",
            lines.borrow()
        );
    }
    let land_use = std::fs::read_to_string(dir.join("data/alkis-land-use.geojson")).unwrap();
    assert!(
        land_use.contains("PT.COS2025.1") && land_use.contains("Wald"),
        "{land_use}"
    );
    derive_project(&dir, &cache, &mut note).unwrap();
    let map = export_starter_project(&dir, false).unwrap();
    assert!(map.exists() && map.extension().is_some_and(|e| e == "omap"));
    for template in [
        "templates/orthophoto.jpg",
        "templates/hillshade.png",
        "templates/slope.png",
    ] {
        assert!(
            dir.join(template).exists(),
            "{template}: {:?}",
            lines.borrow()
        );
    }
    let attribution = std::fs::read_to_string(dir.join("ATTRIBUTION.txt")).unwrap();
    assert!(
        attribution.contains("Fonte: Direção-Geral do Território (DGT), CC BY 4.0, "),
        "{attribution}"
    );
}

#[test]
fn a_missing_tile_stops_the_fetch_with_the_list_of_the_tiles_to_download() {
    let root = tempfile::tempdir().unwrap();
    let (dir, cache) = setup(root.path(), "lisboa", &TILES[..1]);
    let server = Dgt::new();
    let error = fetch_project(&dir, &server, &cache, FetchMode::Online, &mut |_| {}).unwrap_err();
    let ProjectError::TilesToDownload(tiles) = &error else {
        panic!("{error}");
    };
    let ids: Vec<&str> = tiles.tiles.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, [TILES[1]]);
    assert!(tiles.folder.ends_with("cache/portugal/mdt-2m"), "{error}");
    let text = error.to_string();
    assert!(text.contains("Missing tiles: 1."), "{text}");
    assert!(
        text.contains(&format!(
            "https://cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items/{}",
            TILES[1]
        )),
        "{text}"
    );
    assert!(!dir.join("data/dgm1.tif").exists());
    // The tile in the folder: the next fetch goes through.
    std::fs::write(
        root.path()
            .join("cache/portugal/mdt-2m")
            .join(format!("{}.tif", TILES[1])),
        tile(-87_000.0, -104_000.0),
    )
    .unwrap();
    fetch_project(&dir, &server, &cache, FetchMode::Online, &mut |_| {}).unwrap();
    assert!(dir.join("data/dgm1.tif").exists());
}
