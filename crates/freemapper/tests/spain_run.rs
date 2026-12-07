// SPDX-License-Identifier: AGPL-3.0-or-later

//! A map in Madrid from synthetic answers of the IGN and the Catastro: the WCS answers float ASCII
//! grids of a slope, the WMS white JPEGs, the WFS of the Catastro one building, and the OSM extract
//! is the empty one. Nothing here is data of the IGN or the Catastro.

use std::cell::RefCell;

use freemapper::area::MapArea;
use freemapper::fetch::{Cache, FetchError, FetchMode, Fetcher};
use freemapper::project::{
    MapKind, ProjectFile, derive_project, export_starter_project, fetch_project, init_project,
};
use freemapper_adapters_es::cadastre;
use freemapper_adapters_es::rasters::{WCS_URL, WMS_URL};
use freemapper_georef::crs::{Crs, LatLon};

/// The centre of the map area: the Puerta del Sol.
const LAT: f64 = 40.4168;
const LON: f64 = -3.7038;

/// A square of about 300 m around the centre.
fn area() -> MapArea {
    let (dlat, dlon) = (0.0014, 0.0018);
    let ring = [
        [LON - dlon, LAT - dlat],
        [LON + dlon, LAT - dlat],
        [LON + dlon, LAT + dlat],
        [LON - dlon, LAT + dlat],
        [LON - dlon, LAT - dlat],
    ];
    let polygon = serde_json::json!({"type": "Polygon", "coordinates": [ring]});
    MapArea::from_geojson(&polygon.to_string()).unwrap()
}

/// The value of `key=` in `url`, up to the next `&` or `)`.
fn value<'a>(url: &'a str, key: &str) -> &'a str {
    let rest = url.split(key).nth(1).unwrap();
    rest.split(['&', ')']).next().unwrap()
}

/// The servers of the test.
struct Spain {
    madrid_extract: String,
    madrid_state: String,
    /// A building of 20 m a side at the centre, in EPSG:25830.
    building: Vec<u8>,
    requests: RefCell<Vec<String>>,
}

impl Spain {
    fn new() -> Self {
        let madrid = freemapper::adapters::registry()
            .get("spain")
            .unwrap()
            .info()
            .osm
            .iter()
            .find(|extract| extract.geofabrik_path.ends_with("/madrid"))
            .unwrap()
            .clone();
        let centre = Crs::Utm30.forward(LatLon { lat: LAT, lon: LON });
        let (x, y) = (centre.easting.round(), centre.northing.round());
        let ring = format!(
            "{x} {y} {} {y} {} {} {x} {} {x} {y}",
            x + 20.0,
            x + 20.0,
            y + 20.0,
            y + 20.0
        );
        let building = format!(
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\
             <gml:FeatureCollection xmlns:gml=\"http://www.opengis.net/gml/3.2\" \
             xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" \
             xmlns:bu-core2d=\"http://inspire.jrc.ec.europa.eu/schemas/bu-core2d/2.0\" \
             xmlns:bu-ext2d=\"http://inspire.jrc.ec.europa.eu/schemas/bu-ext2d/2.0\">\
             <wfs:member><bu-ext2d:Building gml:id=\"ES.SDGC.BU.1\">\
             <bu-core2d:conditionOfConstruction>functional</bu-core2d:conditionOfConstruction>\
             <bu-core2d:geometry><bu-core2d:BuildingGeometry><bu-core2d:geometry>\
             <gml:Surface gml:id=\"Surface_1\"><gml:patches><gml:PolygonPatch><gml:exterior>\
             <gml:LinearRing><gml:posList srsDimension=\"2\" count=\"5\">{ring}</gml:posList>\
             </gml:LinearRing></gml:exterior></gml:PolygonPatch></gml:patches></gml:Surface>\
             </bu-core2d:geometry></bu-core2d:BuildingGeometry></bu-core2d:geometry>\
             <bu-ext2d:currentUse>1_residential</bu-ext2d:currentUse>\
             </bu-ext2d:Building></wfs:member></gml:FeatureCollection>"
        );
        Self {
            madrid_extract: madrid.url(),
            madrid_state: madrid.state_url(),
            building: building.into_bytes(),
            requests: RefCell::new(Vec::new()),
        }
    }

    /// A float ASCII grid of 5 m cells over the box of the request, in its MIME wrapper, rising
    /// to the east.
    fn heights(url: &str) -> Vec<u8> {
        let numbers = |axis: &str| -> (f64, f64) {
            let (a, b) = value(url, &format!("subset={axis}("))
                .split_once(',')
                .unwrap();
            (a.parse().unwrap(), b.parse().unwrap())
        };
        let ((x0, x1), (y0, y1)) = (numbers("x"), numbers("y"));
        let cols = ((x1 - x0) / 5.0).ceil() as usize;
        let rows = ((y1 - y0) / 5.0).ceil() as usize;
        let mut out = format!(
            "\r\n--wcs\r\nContent-Type: application/asc\r\n\r\nncols {cols}\nnrows {rows}\n\
             xllcorner {x0}\nyllcorner {y0}\ncellsize 5\nNODATA_value -9999\n"
        );
        for _ in 0..rows {
            let row: Vec<String> = (0..cols)
                .map(|col| format!("{:.2}", 650.0 + col as f64 * 0.5))
                .collect();
            out += &row.join(" ");
            out += "\n";
        }
        out += "\r\n--wcs--\r\n";
        out.into_bytes()
    }

    fn jpeg(url: &str) -> Vec<u8> {
        let side = |key: &str| value(url, key).parse::<u32>().unwrap();
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(side("WIDTH="), side("HEIGHT="), image::Rgb([200, 200, 200]))
            .write_to(&mut jpeg, image::ImageFormat::Jpeg)
            .unwrap();
        jpeg.into_inner()
    }
}

impl Fetcher for Spain {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.requests.borrow_mut().push(url.to_string());
        if url == self.madrid_state {
            Ok(b"timestamp=2026-12-07T08:00:00Z\nsequenceNumber=1\n".to_vec())
        } else if url == self.madrid_extract {
            Ok(include_bytes!("../../../tests/golden/adapters/empty.osm.pbf").to_vec())
        } else if url.starts_with(WCS_URL) {
            Ok(Self::heights(url))
        } else if url.starts_with(WMS_URL) {
            Ok(Self::jpeg(url))
        } else if url.starts_with(cadastre::WFS_URL) {
            Ok(self.building.clone())
        } else {
            Err(FetchError::NotFound(url.to_string()))
        }
    }
}

#[test]
fn a_map_of_madrid_is_made_from_synthetic_answers_of_the_ign_and_the_catastro() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("madrid");
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
    init_project(&dir, &area(), MapKind::Sprint, None, false, date, None).unwrap();
    let loaded = ProjectFile::load(&dir).unwrap();
    assert_eq!(loaded.crs().epsg(), 25830);
    let server = Spain::new();
    let cache = Cache::new(root.path().join("cache"));
    let lines = RefCell::new(Vec::new());
    let mut note = |note: freemapper::note::Note| {
        lines
            .borrow_mut()
            .push(note.text(&freemapper::note::Lang::english(), &|e, _| e.to_string()));
    };
    fetch_project(&dir, &server, &cache, FetchMode::Online, &mut note).unwrap();
    let requests = server.requests.borrow().clone();
    for service in [WCS_URL, WMS_URL, cadastre::WFS_URL] {
        assert!(
            requests.iter().any(|r| r.starts_with(service)),
            "{service}: {requests:?}"
        );
    }
    // The building of the Catastro is stored, the answer of the WFS is not.
    let buildings = std::fs::read_to_string(dir.join("data/alkis-buildings.geojson")).unwrap();
    assert!(buildings.contains("ES.SDGC.BU.1"), "{buildings}");
    assert!(!buildings.contains("posList"), "{buildings}");
    let loaded = ProjectFile::load(&dir).unwrap();
    assert_eq!(loaded.buildings.as_ref().map(|b| b.count), Some(1));
    assert!(
        !lines
            .borrow()
            .iter()
            .any(|l| l.contains("come from OpenStreetMap")),
        "{:?}",
        lines.borrow()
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
    for named in ["PNOA", "scne.es", "Dirección General del Catastro"] {
        assert!(attribution.contains(named), "{named}: {attribution}");
    }
    // No file of the project holds a raw answer of the Catastro.
    let mut stack = vec![dir.clone()];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                assert!(
                    !bytes.windows(13).any(|w| w == b"wfs:member><b"),
                    "{}",
                    path.display()
                );
            }
        }
    }
}
