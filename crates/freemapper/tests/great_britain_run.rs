// SPDX-License-Identifier: AGPL-3.0-or-later

use freemapper::area::MapArea;
use freemapper::fetch::{Cache, FetchMode};
use freemapper::project::{
    MapKind, ProjectError, ProjectFile, derive_project, fetch_project, init_project,
};
use freemapper_adapter_api::testing::MapFetcher;

fn area_at(lon: f64, lat: f64) -> MapArea {
    let edge = 0.0004;
    let corners = [
        [lon - edge, lat - edge],
        [lon + edge, lat - edge],
        [lon + edge, lat + edge],
        [lon - edge, lat + edge],
        [lon - edge, lat - edge],
    ];
    let area = serde_json::json!({"type": "Polygon", "coordinates": [corners]});
    MapArea::from_geojson(&area.to_string()).unwrap()
}

#[test]
fn british_projects_use_the_local_utm_zone_and_lidar_source() {
    let root = tempfile::tempdir().unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
    let cache = Cache::new(root.path().join("cache"));
    for (place, lon, lat, epsg, source) in [
        ("Harris", -6.9, 57.9, 25829, "Scottish Land LiDAR DTM 0.5 m"),
        (
            "Cardiff",
            -3.18,
            51.48,
            25830,
            "Welsh Government LiDAR DTM 1 m",
        ),
        (
            "Norwich",
            1.3,
            52.63,
            25831,
            "Environment Agency LiDAR DTM 1 m",
        ),
    ] {
        let path = root.path().join(place);
        init_project(&path, &area_at(lon, lat), MapKind::Sprint, None, date, None)
            .unwrap_or_else(|e| panic!("{place}: {e}"));
        let project = ProjectFile::load(&path).unwrap();
        assert_eq!(project.crs().epsg(), epsg, "{place}");
        assert_eq!(project.provider.unwrap().as_str(), "greatbritain");
        let estimate = freemapper::layers::estimate_download(&path, &cache, date).unwrap();
        assert!(
            estimate.items.iter().any(|item| item.what == source),
            "{place}: expected {source} in {estimate:?}"
        );
    }
    let belfast = init_project(
        &root.path().join("Belfast"),
        &area_at(-5.93, 54.59),
        MapKind::Sprint,
        None,
        date,
        None,
    );
    assert!(matches!(belfast, Err(ProjectError::OutsideCoverage)));
}

fn london_wcs(elevations: &[f32]) -> Vec<u8> {
    use tiff::{
        encoder::{TiffEncoder, colortype::Gray32Float},
        tags::Tag,
    };

    let mut dem = std::io::Cursor::new(Vec::new());
    let mut encoder = TiffEncoder::new(&mut dem).unwrap();
    let mut image = encoder.new_image::<Gray32Float>(300, 300).unwrap();
    image
        .encoder()
        .write_tag(
            Tag::ModelTransformationTag,
            &[
                1.0_f64, 0.0, 0.0, 531_825.0, 0.0, -1.0, 0.0, 179_755.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 1.0,
            ][..],
        )
        .unwrap();
    image
        .encoder()
        .write_tag(
            Tag::GeoKeyDirectoryTag,
            &[1_u16, 1, 2, 1, 3072, 0, 1, 27700][..],
        )
        .unwrap();
    image.write_data(elevations).unwrap();
    dem.into_inner()
}

fn london_fetcher(sources: &toml::Table, elevations: &[f32]) -> MapFetcher {
    let terrain = &sources["terrain"];
    let english_wcs = terrain["england_wcs"].as_str().unwrap();
    let london = freemapper::adapters::registry()
        .get("greatbritain")
        .unwrap()
        .info()
        .osm
        .iter()
        .find(|extract| extract.geofabrik_path.ends_with("/greater-london"))
        .unwrap();
    let fetcher = MapFetcher::default();
    fetcher.insert(
        terrain["ostn15"].as_str().unwrap(),
        include_bytes!("../../adapters/gb/tests/fixtures/ostn15-london.tif").to_vec(),
    );
    fetcher.insert_prefix(&format!("{english_wcs}?"), london_wcs(elevations));
    fetcher.insert(
        &london.state_url(),
        b"timestamp=2026-12-03T08:00:00Z\nsequenceNumber=1\n".to_vec(),
    );
    fetcher.insert(
        &london.url(),
        include_bytes!("../../../tests/golden/adapters/empty.osm.pbf").to_vec(),
    );
    fetcher
}

fn init_london(dir: &std::path::Path) {
    init_project(
        dir,
        &area_at(-0.1, 51.5),
        MapKind::Sprint,
        None,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
        None,
    )
    .unwrap();
}

#[test]
fn london_map_uses_one_metre_lidar_and_derives_hillshade() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("london");
    init_london(&dir);
    let sources: toml::Table = freemapper_adapters_gb::SOURCES_TOML.parse().unwrap();
    let elevations: Vec<_> = (0..90_000)
        .map(|pixel| 20.0 + (pixel % 300) as f32 * 0.15)
        .collect();
    let fetcher = london_fetcher(&sources, &elevations);
    let cache = Cache::new(root.path().join("cache"));
    let project = fetch_project(&dir, &fetcher, &cache, FetchMode::Online, &mut |_| {}).unwrap();
    assert!(project.terrain.is_some(), "the local LiDAR must be used");
    let raster =
        freemapper::derive::terrain::read_float_raster(&dir.join("data/dgm1.tif")).unwrap();
    assert_eq!(raster.grid.pixel_size, 1.0);
    assert!(raster.data.iter().all(|z| z.is_finite()));
    assert!(raster.data.iter().any(|z| *z > 45.0));
    derive_project(&dir, &cache, &mut |_| {}).unwrap();
    assert!(dir.join("templates/hillshade.png").exists());
    assert!(dir.join("data/contours.geojson").exists());
}

fn zip_member(name: &str, data: &[u8]) -> Vec<u8> {
    use std::io::{Cursor, Write};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive
        .start_file(name, SimpleFileOptions::default())
        .unwrap();
    archive.write_all(data).unwrap();
    archive.finish().unwrap().into_inner()
}

#[test]
fn missing_lidar_uses_terrain50_and_ten_metre_default_contours() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("london");
    init_london(&dir);
    let sources: toml::Table = freemapper_adapters_gb::SOURCES_TOML.parse().unwrap();
    let fetcher = london_fetcher(&sources, &vec![-9999.0; 90_000]);
    let tile = format!(
        "ncols 200\nnrows 200\nxllcorner 530000\nyllcorner 170000\ncellsize 50\n{}",
        "42.5 ".repeat(40_000)
    );
    let inner = zip_member("TQ37.asc", tile.as_bytes());
    let archive_url = sources["terrain"]["terrain50"].as_str().unwrap();
    fetcher.insert(
        archive_url,
        zip_member("data/tq/tq37_OST50GRID_20260529.zip", &inner),
    );

    let cache = Cache::new(root.path().join("cache"));
    let project = fetch_project(&dir, &fetcher, &cache, FetchMode::Online, &mut |_| {}).unwrap();
    assert_eq!(
        project.terrain.unwrap().source.as_deref(),
        Some("OS Terrain 50")
    );
    assert!(fetcher.log.borrow().iter().any(|url| url == archive_url));
    let raster =
        freemapper::derive::terrain::read_float_raster(&dir.join("data/dgm1.tif")).unwrap();
    assert_eq!(raster.grid.pixel_size, 50.0);
    assert!(!raster.data.is_empty());
    assert!(raster.data.iter().all(|z| (*z - 42.5).abs() < 0.001));

    let offline_fetcher = MapFetcher::default();
    fetch_project(
        &dir,
        &offline_fetcher,
        &cache,
        FetchMode::Offline,
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(offline_fetcher.calls.get(), 0);

    derive_project(&dir, &cache, &mut |_| {}).unwrap();
    assert_eq!(
        ProjectFile::load(&dir)
            .unwrap()
            .contours
            .map(|r| r.interval_m),
        Some(10.0)
    );
}

#[test]
fn welsh_permit_notes_clip_councils_and_reuse_stored_boundaries_offline() {
    use freemapper::permits::{fetch::fetch_inputs, notes::assemble};

    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("cardiff");
    let area = area_at(-3.18, 51.48);
    let date = "2026-12-03".parse().unwrap();
    let project = init_project(&dir, &area, MapKind::Forest, None, date, None).unwrap();
    let cache = Cache::new(root.path().join("cache"));

    // A clipped map covering half of each council and one feature outside the map.
    let feature = |west, east, code, name, welsh| {
        serde_json::json!({
            "type": "Feature",
            "properties": {"LAD26CD": code, "LAD26NM": name, "LAD26NMW": welsh},
            "geometry": {"type": "Polygon", "coordinates": [[
                [west, 51.47], [east, 51.47], [east, 51.49], [west, 51.49], [west, 51.47]
            ]]}
        })
    };
    let answer = serde_json::json!({
        "type": "FeatureCollection",
        "features": [
            feature(-3.18, -3.17, "W06000015", "Cardiff", "Caerdydd"),
            feature(-3.19, -3.18, "W06000014", "Vale of Glamorgan", "Bro Morgannwg"),
            feature(-3.16, -3.15, "W06000016", "Rhondda Cynon Taf", "Rhondda Cynon Taf")
        ]
    });
    let config: toml::Table = freemapper_adapters_gb::SOURCES_TOML.parse().unwrap();
    let endpoint = config["permits"]["ons_councils_arcgis"].as_str().unwrap();
    let query = format!("{endpoint}/query?");
    let fetcher = MapFetcher::default();
    fetcher.insert_prefix(&query, serde_json::to_vec(&answer).unwrap());

    let inputs = fetch_inputs(&project, &dir, &fetcher, &cache, false, &mut |_| {}).unwrap();
    assert!(!inputs.national);
    let requests = fetcher.log.borrow();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(requests[0].starts_with(&query));
    assert!(requests[0].contains("geometry=-3.180400,51.479600,-3.179600,51.480400"));
    assert!(requests[0].contains("outSR=4326"));

    let notes = assemble(&area, project.crs(), MapKind::Forest, &inputs, date);
    assert_eq!(notes.regional.len(), 1);
    let units = notes.regional[0].admin_units.as_ref().unwrap();
    assert_eq!(units.len(), 2);
    assert!(units.iter().all(|u| (u.percent - 50.0).abs() <= 0.1));
    assert!(
        units
            .iter()
            .any(|u| u.item.code == "W06000015" && u.item.name == "Cardiff / Caerdydd")
    );
    assert!(
        units
            .iter()
            .any(|u| u.item.code == "W06000014"
                && u.item.name == "Vale of Glamorgan / Bro Morgannwg")
    );
    assert_eq!(
        notes
            .hints
            .iter()
            .map(|h| h.key.as_str())
            .collect::<Vec<_>>(),
        ["permits-hint-councils-gb"]
    );

    let offline_fetcher = MapFetcher::default();
    let offline =
        fetch_inputs(&project, &dir, &offline_fetcher, &cache, true, &mut |_| {}).unwrap();
    assert_eq!(offline_fetcher.calls.get(), 0);
    assert_eq!(
        assemble(&area, project.crs(), MapKind::Forest, &offline, date),
        notes
    );
}
