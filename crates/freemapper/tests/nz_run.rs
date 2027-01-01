// SPDX-License-Identifier: AGPL-3.0-or-later

//! A whole map run in NZTM2000 (#637) with an adapter that exists only here: a square of ground
//! near Wellington, a synthetic terrain model and orthophoto, and an OSM extract with one house
//! and one path. The golden file records what the map says about its grid;
//! `FREEMAPPER_BLESS=1` rewrites it.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, Once};

use freemapper::adapters::{builtin, install_registry};
use freemapper::area::MapArea;
use freemapper::fetch::{ByteRange, Cache, FetchError, FetchMode, Fetcher};
use freemapper::project::{
    MapKind, PdfSources, ProjectFile, derive_project, export_ocad_from, export_pdf_from,
    export_starter_project_from, fetch_project, init_project, starter_documents,
};
use freemapper::sources::region::regions_for;
use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::alkis::AlkisSource;
use freemapper_adapter_api::credit::{CreditLine, UsedSources};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::geometry::{Frame, RegionBox, point_box};
use freemapper_adapter_api::info::{Country, Coverage, Names, OsmExtractInfo, RegionInfo};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, WcsRecord, stored_bbox};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon, ProjectedPoint};
use freemapper_sources::boundary::projected_text_in;
use freemapper_sources::float_tiff::write_float_raster;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{TERRAIN_RELPATH, fetch_orthophoto_with};
use geo_types::MultiPolygon;

const ID: &str = "testnz";

/// An extract with a house (way 100) and a path (way 200) in the map area; written by
/// `write_the_new_zealand_fixture`.
const OSM_PBF: &[u8] = include_bytes!("../../../tests/golden/adapters/nz-building.osm.pbf");

/// The south-west corner of the map area, a square of 150 m, in NZTM2000.
const CORNER: (f64, f64) = (1_748_700.0, 5_427_500.0);

const BOUNDARY: &str = r#"{"type": "Feature", "properties": {}, "geometry": {"type": "MultiPolygon",
    "coordinates": [[[[174.6, -41.45], [175.0, -41.45], [175.0, -41.15], [174.6, -41.15],
    [174.6, -41.45]]]]}}"#;

struct TestNz {
    info: RegionInfo,
    boundary: MultiPolygon<f64>,
    rasters: Rasters,
}

fn adapter() -> TestNz {
    let id = AdapterId::built_in(ID);
    TestNz {
        info: RegionInfo {
            id: id.clone(),
            provider: id.clone(),
            names: Names {
                en: "Test New Zealand".into(),
                de: "Test Neuseeland".into(),
                pl: None,
                cs: None,
                fr: None,
                it: None,
            },
            crs: Crs::Nztm2000,
            // No country of its own yet; any but Germany, whose law the map must not name.
            country: Country::Gb,
            coverage: Coverage::Full,
            object_id_prefix: None,
            osm: vec![OsmExtractInfo {
                geofabrik_path: "australia-oceania/new-zealand".into(),
                megabytes: 1.0,
                label: "New Zealand".into(),
                prefix: "new-zealand_".into(),
            }],
            credit_short: None,
            preview: None,
        },
        boundary: projected_text_in(BOUNDARY, Frame::Nztm2000),
        rasters: Rasters(ProviderInfo {
            id,
            cache_dir: None,
            terrain_source: "test-dem".into(),
            kind: RasterKind::PerArea,
        }),
    }
}

impl RegionAdapter for TestNz {
    fn info(&self) -> &RegionInfo {
        &self.info
    }

    fn boundary(&self) -> &MultiPolygon<f64> {
        &self.boundary
    }

    fn frame(&self) -> Frame {
        Frame::Nztm2000
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        None
    }

    fn buildings_from_osm(&self) -> bool {
        true
    }

    fn attribution(&self, _used: &UsedSources<'_>) -> Vec<CreditLine> {
        Vec::new()
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.rasters)
    }

    fn estimate(&self, _area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        Vec::new()
    }
}

/// A slope with gentle waves as the terrain, one colour as the orthophoto, both made here.
struct Rasters(ProviderInfo);

impl RasterBackend for Rasters {
    fn provider(&self) -> &ProviderInfo {
        &self.0
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        assert_eq!(project.crs(), Crs::Nztm2000);
        let flight = || None;
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("test", "test", &flight, None),
            &|_, bbox, _, out| {
                let grid = GridSpec::covering(bbox, 1.0);
                std::fs::create_dir_all(out.parent().unwrap()).unwrap();
                image::RgbImage::from_pixel(grid.width, grid.height, image::Rgb([90, 120, 60]))
                    .save(out)
                    .unwrap();
                std::fs::write(out.with_extension("jgw"), grid.world_file()).unwrap();
                Ok(())
            },
        )?;
        let root = project.dir().to_path_buf();
        let mut raster = Raster::<f32>::filled(GridSpec::covering(bbox, 1.0), 0.0);
        for y in 0..raster.grid.height {
            for x in 0..raster.grid.width {
                let wave = (y as f32 * 0.15).sin() * 2.0;
                raster.set(x, y, 100.0 + x as f32 * 0.02 + wave);
            }
        }
        write_float_raster(&raster, &root, &root.join(TERRAIN_RELPATH), "test terrain")?;
        *project.records().terrain = Some(WcsRecord {
            source: None,
            fetched: env.today,
            bbox: stored_bbox(bbox),
            date: None,
        });
        Ok(())
    }
}

/// The program's adapters and the test adapter, installed once for the tests of this file.
fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut registry = builtin();
        registry.add(Arc::new(adapter())).unwrap();
        assert!(install_registry(registry).is_ok(), "installed twice");
    });
}

#[derive(Default)]
struct Servers(Mutex<Vec<String>>);

impl Servers {
    fn answer(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.0.lock().unwrap().push(url.to_string());
        if url.ends_with("/state.txt") {
            Ok(b"timestamp=2026-11-26T21:21:00Z\nsequenceNumber=1\n".to_vec())
        } else if url.ends_with(".osm.pbf") {
            Ok(OSM_PBF.to_vec())
        } else {
            Err(FetchError::NotFound(url.to_string()))
        }
    }
}

impl Fetcher for Servers {
    fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
        self.answer(url)
    }

    fn get_range(&self, url: &str, _range: ByteRange) -> Result<Vec<u8>, FetchError> {
        self.answer(url)
    }
}

fn at(east: f64, north: f64) -> LatLon {
    Crs::Nztm2000
        .inverse(ProjectedPoint {
            easting: CORNER.0 + east,
            northing: CORNER.1 + north,
        })
        .unwrap()
}

fn area() -> MapArea {
    let ring: Vec<[f64; 2]> = [
        (0.0, 0.0),
        (150.0, 0.0),
        (150.0, 150.0),
        (0.0, 150.0),
        (0.0, 0.0),
    ]
    .into_iter()
    .map(|(e, n)| {
        let p = at(e, n);
        [p.lon, p.lat]
    })
    .collect();
    let polygon = serde_json::json!({"type": "Polygon", "coordinates": [ring]});
    MapArea::from_geojson(&polygon.to_string()).unwrap()
}

/// The value of the attribute `name` of the first element `element` of the map file.
fn attribute<'a>(omap: &'a str, element: &str, name: &str) -> &'a str {
    let start = omap.find(&format!("<{element} ")).expect(element);
    let rest = &omap[start..];
    let tag = &rest[..rest.find('>').unwrap()];
    tag.split(&format!("{name}=\""))
        .nth(1)
        .and_then(|v| v.split('"').next())
        .unwrap_or_else(|| panic!("no {name} in {tag}"))
}

/// The objects of the map, counted by the symbol code they are drawn with.
fn objects_by_code(omap: &str) -> BTreeMap<String, usize> {
    let mut codes = BTreeMap::new();
    for part in omap.split("<symbol ").skip(1) {
        let tag = &part[..part.find('>').unwrap()];
        let value = |name: &str| {
            tag.split(&format!("{name}=\""))
                .nth(1)
                .and_then(|v| v.split('"').next())
        };
        if let (Some(id), Some(code)) = (value("id"), value("code")) {
            codes.insert(id.to_string(), code.to_string());
        }
    }
    let mut counts = BTreeMap::new();
    for part in omap.split("<object ").skip(1) {
        let tag = &part[..part.find('>').unwrap()];
        if let Some(id) = tag
            .split("symbol=\"")
            .nth(1)
            .and_then(|v| v.split('"').next())
        {
            *counts.entry(codes[id].clone()).or_default() += 1;
        }
    }
    counts
}

fn check_golden(actual: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/adapters/nz-run.txt");
    if std::env::var_os("FREEMAPPER_BLESS").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; record it with FREEMAPPER_BLESS=1", path.display()));
    assert_eq!(actual, expected.replace("\r\n", "\n"));
}

#[test]
fn a_new_zealand_map_is_made_in_nztm() {
    install();
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("p");
    std::fs::create_dir_all(&project).unwrap();
    let cache = Cache::new(dir.path().join("cache"));
    let date = chrono::NaiveDate::from_ymd_opt(2026, 11, 27).unwrap();
    init_project(&project, &area(), MapKind::Forest, None, false, date, None).unwrap();
    assert_eq!(ProjectFile::load(&project).unwrap().crs(), Crs::Nztm2000);

    // A stored code of Europe, written by hand: the fetch corrects it and says so in words.
    let file = project.join("freemapper.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("crs = 2193"), "{text}");
    std::fs::write(&file, text.replace("crs = 2193", "crs = 25833")).unwrap();

    let servers = Servers::default();
    let mut lines = Vec::new();
    let mut note = |note: freemapper::note::Note| {
        lines.push(note.text(&freemapper::note::Lang::english(), &|e, _| e.to_string()));
    };
    fetch_project(&project, &servers, &cache, FetchMode::Online, &mut note).unwrap();
    derive_project(&project, &cache, &mut note).unwrap();
    assert!(
        lines.iter().any(|l| l.contains("another grid (EPSG:2193)")),
        "{lines:?}"
    );
    let loaded = ProjectFile::load(&project).unwrap();
    assert_eq!(loaded.crs(), Crs::Nztm2000);
    assert!(
        project.join("templates/hillshade.png").exists(),
        "{lines:?}"
    );
    assert!(
        project.join("templates/orthophoto.jpg").exists(),
        "{lines:?}"
    );

    let documents = starter_documents(&project).unwrap();
    export_starter_project_from(&project, &documents, true).unwrap();
    export_ocad_from(&project, &documents, true).unwrap();
    export_pdf_from(&project, &documents, false, PdfSources::Auto).unwrap();

    let files = |folder: &Path, extension: &str| {
        std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == extension))
            .collect::<Vec<_>>()
    };
    assert_eq!(files(&project, "pdf").len(), 1);
    let omap = std::fs::read_to_string(files(&project, "omap").remove(0)).unwrap();
    assert!(omap.contains("+init=epsg:2193"));
    let ocd: Vec<_> = files(&project.join("ocad"), "ocd")
        .into_iter()
        .filter(|p| !p.to_string_lossy().contains("candidates"))
        .collect();
    let ocd = std::fs::read(&ocd[0]).unwrap();
    assert!(
        ocd.windows(8).any(|w| w == b"\ti19000\t"),
        "the OCAD file names the grid of New Zealand"
    );

    let bbox = loaded.bbox().unwrap();
    let mut summary = format!(
        "crs {}\nbox {:.0} {:.0} {:.0} {:.0}\ndeclination {:.2}\ngrivation {:.2}\n",
        loaded.crs,
        bbox.min_e,
        bbox.min_n,
        bbox.max_e,
        bbox.max_n,
        attribute(&omap, "georeferencing", "declination")
            .parse::<f64>()
            .unwrap(),
        attribute(&omap, "georeferencing", "grivation")
            .parse::<f64>()
            .unwrap(),
    );
    for (code, count) in objects_by_code(&omap) {
        summary.push_str(&format!("{code} {count}\n"));
    }
    check_golden(&summary);

    let requests = servers.0.lock().unwrap();
    assert!(
        requests
            .iter()
            .all(|url| url.starts_with("https://download.geofabrik.de/australia-oceania/")),
        "{requests:?}"
    );
}

#[test]
fn a_european_area_never_meets_the_new_zealand_adapter() {
    install();
    let ids = |frame: Frame, lon: f64, lat: f64| {
        let p = frame.crs().forward(LatLon { lat, lon });
        regions_for(&RegionBox::new(point_box(p.easting, p.northing), frame))
    };
    let berlin = ids(Frame::Utm33, 13.405, 52.52);
    assert!(
        !berlin.is_empty() && berlin.iter().all(|id| id.as_str() != ID),
        "{berlin:?}"
    );
    let wellington = ids(Frame::Nztm2000, 174.78, -41.29);
    assert_eq!(wellington, [AdapterId::built_in(ID)]);
}
