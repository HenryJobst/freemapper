// SPDX-License-Identifier: AGPL-3.0-or-later

//! Maps in Madrid and in Santa Cruz de Tenerife from synthetic answers of the IGN and the
//! Catastro: the WCS answers float ASCII grids of a slope, the WMS white JPEGs, the WFS of the
//! Catastro one building, and the OSM extract is the empty one. On the Canary Islands the servers
//! answer as the real ones did on 2026-12-07: the terrain only for the coverage in EPSG:4083, the
//! buildings only for EPSG:32628. Nothing here is data of the IGN or the Catastro.

use std::cell::RefCell;

use freemapper::area::MapArea;
use freemapper::fetch::{Cache, FetchError, FetchMode, Fetcher};
use freemapper::project::{
    MapKind, ProjectFile, derive_project, export_starter_project, fetch_project, init_project,
};
use freemapper_adapters_es::cadastre;
use freemapper_adapters_es::rasters::{WCS_URL, WMS_URL};
use freemapper_georef::crs::{Crs, LatLon};

/// A place of a test map.
#[derive(Clone, Copy)]
struct Place {
    lat: f64,
    lon: f64,
    /// The zone of the map.
    crs: Crs,
    /// What the path of its OSM extract ends with.
    extract: &'static str,
    /// The coverage of the terrain the WCS answers; it refuses any other.
    coverage: &'static str,
    /// The CRS the WFS of the Catastro answers in; it finds nothing in any other.
    catastro_srs: &'static str,
}

/// The Puerta del Sol.
const MADRID: Place = Place {
    lat: 40.4168,
    lon: -3.7038,
    crs: Crs::Utm30,
    extract: "/madrid",
    coverage: "Elevacion25830_5",
    catastro_srs: "EPSG::25830",
};

/// The Plaza de España of Santa Cruz de Tenerife.
const TENERIFE: Place = Place {
    lat: 28.468,
    lon: -16.248,
    crs: Crs::Utm28,
    extract: "/canary-islands",
    coverage: "Elevacion4083_5",
    catastro_srs: "EPSG::32628",
};

/// A square of about 300 m around the centre.
fn area(place: Place) -> MapArea {
    let (dlat, dlon) = (0.0014, 0.0018);
    let ring = [
        [place.lon - dlon, place.lat - dlat],
        [place.lon + dlon, place.lat - dlat],
        [place.lon + dlon, place.lat + dlat],
        [place.lon - dlon, place.lat + dlat],
        [place.lon - dlon, place.lat - dlat],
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
    place: Place,
    extract: String,
    state: String,
    /// A building of 20 m a side at the centre, in the zone of the map.
    building: Vec<u8>,
    requests: RefCell<Vec<String>>,
}

/// What the WCS and the WFS answer for a request they cannot serve.
fn exception(text: &str) -> Vec<u8> {
    format!(
        "<?xml version='1.0' encoding=\"ISO-8859-1\"?><ExceptionReport \
         xmlns=\"http://www.opengis.net/ows/1.1\"><Exception><ExceptionText>\
         <![CDATA[{text}]]></ExceptionText></Exception></ExceptionReport>"
    )
    .into_bytes()
}

impl Spain {
    fn new(place: Place) -> Self {
        let extract = freemapper::adapters::registry()
            .get("spain")
            .unwrap()
            .info()
            .osm
            .iter()
            .find(|extract| extract.geofabrik_path.ends_with(place.extract))
            .unwrap()
            .clone();
        let centre = place.crs.forward(LatLon {
            lat: place.lat,
            lon: place.lon,
        });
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
            place,
            extract: extract.url(),
            state: extract.state_url(),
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
        if url == self.state {
            Ok(b"timestamp=2026-12-07T08:00:00Z\nsequenceNumber=1\n".to_vec())
        } else if url == self.extract {
            Ok(include_bytes!("../../../tests/golden/adapters/empty.osm.pbf").to_vec())
        } else if url.starts_with(WCS_URL) {
            if value(url, "coverageId=") != self.place.coverage {
                return Ok(exception("Coverage not found"));
            }
            Ok(Self::heights(url))
        } else if url.starts_with(WMS_URL) {
            Ok(Self::jpeg(url))
        } else if url.starts_with(cadastre::WFS_URL) {
            if value(url, "srsname=") != self.place.catastro_srs {
                return Ok(exception("No records founded for BBOX and SRS provided"));
            }
            Ok(self.building.clone())
        } else {
            Err(FetchError::NotFound(url.to_string()))
        }
    }
}

#[test]
fn a_map_of_madrid_is_made_from_synthetic_answers_of_the_ign_and_the_catastro() {
    let requests = make_map(MADRID, "madrid");
    assert!(
        requests
            .iter()
            .any(|r| r.starts_with(WMS_URL) && r.contains("CRS=EPSG:25830&")),
        "{requests:?}"
    );
}

/// A sprint map in Santa Cruz de Tenerife lies in zone 28 (EPSG:25828) and asks each service in
/// the CRS it answers in for the Canary Islands.
#[test]
fn a_map_of_santa_cruz_de_tenerife_is_made_in_zone_28() {
    let requests = make_map(TENERIFE, "tenerife");
    let asked = |service: &'static str| requests.iter().filter(move |r| r.starts_with(service));
    assert!(
        asked(WMS_URL).all(|r| r.contains("CRS=EPSG:25828&")),
        "{requests:?}"
    );
    assert!(
        asked(WCS_URL).all(|r| r.contains("coverageId=Elevacion4083_5&")),
        "{requests:?}"
    );
    assert!(
        asked(cadastre::WFS_URL).all(|r| r.contains("srsname=EPSG::32628&")),
        "{requests:?}"
    );
    assert!(
        requests
            .iter()
            .any(|r| r.ends_with("africa/canary-islands/canary-islands-latest.osm.pbf")),
        "{requests:?}"
    );
}

/// Makes a sprint map at `place` in the folder `name` from the synthetic servers and checks what
/// every map of Spain holds; returns the requests.
fn make_map(place: Place, name: &str) -> Vec<String> {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join(name);
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
    init_project(&dir, &area(place), MapKind::Sprint, None, false, date, None).unwrap();
    let loaded = ProjectFile::load(&dir).unwrap();
    assert_eq!(loaded.crs(), place.crs);
    let server = Spain::new(place);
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
    requests
}
