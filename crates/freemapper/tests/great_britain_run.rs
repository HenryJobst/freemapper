// SPDX-License-Identifier: AGPL-3.0-or-later

use freemapper::area::MapArea;
use freemapper::project::{MapKind, ProjectError, ProjectFile, init_project};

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
fn sprint_projects_in_great_britain_use_the_local_utm_zone() {
    let root = tempfile::tempdir().unwrap();
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
    for (place, lon, lat, epsg) in [
        ("Harris", -6.9, 57.9, 25829),
        ("Cardiff", -3.18, 51.48, 25830),
        ("Norwich", 1.3, 52.63, 25831),
    ] {
        let path = root.path().join(place);
        init_project(&path, &area_at(lon, lat), MapKind::Sprint, None, date, None)
            .unwrap_or_else(|e| panic!("{place}: {e}"));
        let project = ProjectFile::load(&path).unwrap();
        assert_eq!(project.crs().epsg(), epsg, "{place}");
        assert_eq!(project.provider.unwrap().as_str(), "greatbritain");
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

#[test]
fn london_map_uses_one_metre_lidar_and_derives_hillshade() {
    use freemapper::fetch::{Cache, FetchMode};
    use freemapper::project::{derive_project, fetch_project};
    use freemapper_adapter_api::testing::MapFetcher;
    use tiff::{
        encoder::{TiffEncoder, colortype::Gray32Float},
        tags::Tag,
    };

    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("london");
    init_project(
        &dir,
        &area_at(-0.1, 51.5),
        MapKind::Sprint,
        None,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap(),
        None,
    )
    .unwrap();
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
    let values: Vec<_> = (0..90_000)
        .map(|p| 20.0 + (p % 300) as f32 * 0.15)
        .collect();
    image.write_data(&values).unwrap();

    let sources: toml::Table = freemapper_adapters_gb::SOURCES_TOML.parse().unwrap();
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
    fetcher.insert_prefix(&format!("{english_wcs}?"), dem.into_inner());
    fetcher.insert(
        &london.state_url(),
        b"timestamp=2026-12-03T08:00:00Z\nsequenceNumber=1\n".to_vec(),
    );
    fetcher.insert(
        &london.url(),
        include_bytes!("../../../tests/golden/adapters/empty.osm.pbf").to_vec(),
    );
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

#[test]
fn terrain50_fallback_uses_ten_metre_default_contours() {
    use freemapper::fetch::Cache;
    use freemapper::project::derive_project;
    use freemapper_adapter_api::records::{WcsRecord, stored_bbox};
    use freemapper_sources::float_tiff::write_float_raster;
    use freemapper_sources::raster::{GridSpec, Raster};

    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("london");
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
    let mut project = init_project(
        &dir,
        &area_at(-0.1, 51.5),
        MapKind::Sprint,
        None,
        date,
        None,
    )
    .unwrap();
    let bbox = project.bbox().unwrap();
    let raster = Raster::filled(GridSpec::covering(&bbox, 50.0), 50.0);
    write_float_raster(&raster, &dir, &dir.join("data/dgm1.tif"), "OS Terrain 50").unwrap();
    project.terrain = Some(WcsRecord {
        source: Some("OS Terrain 50".into()),
        fetched: date,
        bbox: stored_bbox(&bbox),
        date: None,
    });
    project.save(&dir).unwrap();
    derive_project(&dir, &Cache::new(root.path().join("cache")), &mut |_| {}).unwrap();
    assert_eq!(
        ProjectFile::load(&dir)
            .unwrap()
            .contours
            .map(|r| r.interval_m),
        Some(10.0)
    );
}
