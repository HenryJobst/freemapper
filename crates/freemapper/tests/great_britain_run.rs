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
        (
            "Harris",
            -6.9,
            57.9,
            25829,
            "Scottish Public Sector LiDAR DTM",
        ),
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
        init_project(
            &path,
            &area_at(lon, lat),
            MapKind::Sprint,
            None,
            false,
            date,
            None,
        )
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
    // Northern Ireland is a region of its own (ADR 0248), with the zone of its centre.
    for (place, lon, lat, epsg) in [
        ("Belfast", -5.93, 54.59, 25830),
        ("Derry", -7.31, 55.0, 25829),
    ] {
        let path = root.path().join(place);
        init_project(
            &path,
            &area_at(lon, lat),
            MapKind::Sprint,
            None,
            false,
            date,
            None,
        )
        .unwrap_or_else(|e| panic!("{place}: {e}"));
        let project = ProjectFile::load(&path).unwrap();
        assert_eq!(project.crs().epsg(), epsg, "{place}");
        assert_eq!(project.provider.unwrap().as_str(), "northernireland");
        let estimate = freemapper::layers::estimate_download(&path, &cache, date).unwrap();
        assert!(
            estimate
                .items
                .iter()
                .any(|item| item.what == "OSNI 50 m DTM"),
            "{place}: {estimate:?}"
        );
    }
    // Dublin lies in no region.
    let dublin = init_project(
        &root.path().join("Dublin"),
        &area_at(-6.26, 53.35),
        MapKind::Sprint,
        None,
        false,
        date,
        None,
    );
    assert!(matches!(dublin, Err(ProjectError::OutsideCoverage)));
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
        false,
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
    let project = init_project(&dir, &area, MapKind::Forest, None, false, date, None).unwrap();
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
    for key in ["wales_sssi", "wales_scheduled", "wales_listed"] {
        let endpoint = config["permits"][key].as_str().unwrap();
        fetcher.insert_prefix(
            endpoint,
            br#"{"type":"FeatureCollection","features":[]}"#.to_vec(),
        );
    }

    let inputs = fetch_inputs(&project, &dir, &fetcher, &cache, false, &mut |_| {}).unwrap();
    assert!(!inputs.national);
    let requests = fetcher.log.borrow();
    assert_eq!(requests.len(), 4, "{requests:?}");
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

#[test]
fn british_designations_are_clipped_and_available_offline() {
    use freemapper::permits::{fetch::fetch_inputs, notes::assemble};

    let root = tempfile::tempdir().unwrap();
    let cache = Cache::new(root.path().join("cache"));
    let date = "2026-12-03".parse().unwrap();
    let config: toml::Table = freemapper_adapters_gb::SOURCES_TOML.parse().unwrap();
    for (nation, lon, lat, site_field, monument_link_field) in [
        ("england", -0.73, 52.67, "NAME", "hyperlink"),
        ("wales", -3.18, 51.48, "sssi_name", "Report"),
        ("scotland", -2.80, 56.34, "NAME", "LINK"),
    ] {
        let dir = root.path().join(nation);
        let area = area_at(lon, lat);
        let project = init_project(&dir, &area, MapKind::Sprint, None, false, date, None).unwrap();
        let geometry = |west, east| {
            serde_json::json!({"type": "Polygon", "coordinates": [[
                [west, lat - 0.001], [east, lat - 0.001], [east, lat + 0.001],
                [west, lat + 0.001], [west, lat - 0.001]
            ]]})
        };
        let feature = |properties, shape| serde_json::json!({"type": "Feature", "properties": properties, "geometry": shape});
        let collection =
            |features| serde_json::json!({"type": "FeatureCollection", "features": features});
        let fetcher = MapFetcher::default();
        let link = "https://registry.example.org/designation/123";
        let sites = collection(vec![
            feature(
                serde_json::json!({site_field: "Wet meadow"}),
                geometry(lon, lon + 0.001),
            ),
            feature(
                serde_json::json!({site_field: "Far away"}),
                geometry(lon + 0.01, lon + 0.02),
            ),
        ]);
        let monuments = collection(vec![feature(
            serde_json::json!({monument_link_field: link}),
            geometry(lon - 0.001, lon + 0.001),
        )]);
        let listed_link = "https://registry.example.org/listed/456";
        let listed = collection(vec![feature(
            serde_json::json!({monument_link_field: listed_link}),
            serde_json::json!({"type": "MultiPoint", "coordinates": [[lon + 0.01, lat], [lon, lat]]}),
        )]);
        let council = config["permits"]["ons_councils_arcgis"].as_str().unwrap();
        fetcher.insert_prefix(
            &format!("{council}/query?"),
            serde_json::to_vec(&collection(vec![])).unwrap(),
        );
        for (kind, answer) in [
            ("sssi", sites),
            ("scheduled", monuments),
            ("listed", listed),
        ] {
            let endpoint = config["permits"][format!("{nation}_{kind}")]
                .as_str()
                .unwrap();
            let query = if nation == "wales" {
                format!(
                    "{endpoint}?service=WFS&version=2.0.0&request=GetFeature&typeNames={}",
                    match kind {
                        "sssi" => "inspire-nrw:NRW_SSSI",
                        "scheduled" => "inspire-wg:Cadw_SAM",
                        _ => "inspire-wg:Cadw_ListedBuildings",
                    }
                )
            } else {
                format!("{endpoint}/query?")
            };
            fetcher.insert_prefix(&query, serde_json::to_vec(&answer).unwrap());
        }

        let inputs = fetch_inputs(&project, &dir, &fetcher, &cache, false, &mut |_| {}).unwrap();
        let notes = assemble(&area, project.crs(), MapKind::Sprint, &inputs, date);
        let region = &notes.regional[0];
        let sites = region.protected_objects.as_ref().expect(nation);
        assert_eq!(sites.len(), 1, "{nation}");
        assert_eq!(sites[0].name.as_deref(), Some("Wet meadow"));
        assert!((sites[0].percent.unwrap() - 50.0).abs() <= 0.1);
        let monuments = region.monuments.as_ref().expect(nation);
        assert_eq!(monuments.total, 2, "{nation}");
        assert!(
            monuments
                .groups
                .iter()
                .any(|g| g.kind == "Scheduled monument" && g.links == [link])
        );
        assert!(
            monuments
                .groups
                .iter()
                .any(|g| g.kind == "Listed building" && g.links == [listed_link])
        );
        if nation == "wales" {
            let cadw = region
                .sources
                .iter()
                .find(|r| r.source.key == "cadw-scheduled")
                .unwrap();
            let credit = cadw.status.credit.as_deref().unwrap();
            assert!(credit.contains(
                "Designated Historic Asset GIS Data, The Welsh Historic Environment Service (Cadw)"
            ));
            assert!(
                credit.contains(&cadw.status.fetched.unwrap().to_string()),
                "{credit}"
            );
        }
        assert_eq!(
            fetcher.calls.get(),
            4,
            "{nation}: {:?}",
            fetcher.log.borrow()
        );
        let offline = MapFetcher::default();
        let inputs = fetch_inputs(&project, &dir, &offline, &cache, true, &mut |_| {}).unwrap();
        assert_eq!(offline.calls.get(), 0);
        assert_eq!(
            assemble(&area, project.crs(), MapKind::Sprint, &inputs, date),
            notes
        );
    }
}

#[test]
fn incomplete_british_designation_responses_are_rejected() {
    use geo_types::Rect;

    let dir = tempfile::tempdir().unwrap();
    let part = dir.path().join("designation.part");
    let registry = freemapper::adapters::builtin();
    let adapter = registry
        .adapters()
        .find(|a| a.info().id.as_str() == "greatbritain")
        .unwrap();
    let config: toml::Table = freemapper_adapters_gb::SOURCES_TOML.parse().unwrap();
    for (key, endpoint, body) in [
        (
            "natural-england-sssi",
            "england_sssi",
            r#"{"type":"FeatureCollection","features":[],"properties":{"exceededTransferLimit":true}}"#,
        ),
        (
            "nrw-sssi",
            "wales_sssi",
            r#"{"type":"FeatureCollection","features":[],"numberMatched":1}"#,
        ),
    ] {
        let source = adapter
            .permit_sources()
            .iter()
            .find(|s| s.info().key == key)
            .unwrap();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            config["permits"][endpoint].as_str().unwrap(),
            body.as_bytes().to_vec(),
        );
        let err = source
            .fetch(&fetcher, &Rect::new((-3.2, 51.4), (-3.1, 51.5)), &part)
            .unwrap_err();
        assert!(err.to_string().contains("truncated"), "{err}");
    }
}

/// A map in Belfast asks the eight sources of Northern Ireland (ADR 0248): the council of the
/// ONS, the NIEA sites from their services and the two files of OpenDataNI, which stay in the
/// cache, and the monuments of the Department for Communities; offline, nothing is asked.
#[test]
fn northern_irish_permit_notes_name_council_sites_and_monuments_and_work_offline() {
    use freemapper::permits::{fetch::fetch_inputs, notes::assemble};

    let root = tempfile::tempdir().unwrap();
    let cache = Cache::new(root.path().join("cache"));
    let date = "2026-12-07".parse().unwrap();
    let (lon, lat) = (-5.93, 54.59);
    let dir = root.path().join("belfast");
    let area = area_at(lon, lat);
    let project = init_project(&dir, &area, MapKind::Forest, None, false, date, None).unwrap();
    let square = |west: f64, east: f64| {
        serde_json::json!({"type": "Polygon", "coordinates": [[
            [west, lat - 0.001], [east, lat - 0.001], [east, lat + 0.001],
            [west, lat + 0.001], [west, lat - 0.001]
        ]]})
    };
    let feature = |properties: serde_json::Value, shape: serde_json::Value| serde_json::json!({"type": "Feature", "properties": properties, "geometry": shape});
    let collection = |features: Vec<serde_json::Value>| {
        serde_json::to_vec(&serde_json::json!({"type": "FeatureCollection", "features": features}))
            .unwrap()
    };
    let config: toml::Table = freemapper_adapters_ni::SOURCES_TOML.parse().unwrap();
    let url = |key: &str| config["permits"][key].as_str().unwrap().to_owned();
    let fetcher = MapFetcher::default();
    let query = |key: &str| format!("{}/query?", url(key));
    fetcher.insert_prefix(
        &query("ons_councils_arcgis"),
        collection(vec![feature(
            serde_json::json!({"LAD26CD": "N09000003", "LAD26NM": "Belfast"}),
            square(lon - 0.01, lon + 0.01),
        )]),
    );
    fetcher.insert_prefix(
        &query("niea_assi"),
        collection(vec![feature(
            serde_json::json!({"NAME": "Belvoir Park"}),
            square(lon, lon + 0.001),
        )]),
    );
    for key in ["niea_sac", "niea_spa", "hed_scheduled"] {
        fetcher.insert_prefix(&query(key), collection(vec![]));
    }
    fetcher.insert_prefix(
        &query("hed_listed"),
        collection(vec![feature(
            serde_json::json!({"CurrentGra": "B+", "MainID": 5853}),
            serde_json::json!({"type": "Point", "coordinates": [lon, lat]}),
        )]),
    );
    // The files hold the province: one reserve lies far away.
    fetcher.insert(&url("niea_ramsar"), collection(vec![]));
    fetcher.insert(
        &url("niea_nature_reserves"),
        collection(vec![feature(
            serde_json::json!({"NAME": "Far away"}),
            square(lon + 0.5, lon + 0.6),
        )]),
    );

    let inputs = fetch_inputs(&project, &dir, &fetcher, &cache, false, &mut |_| {}).unwrap();
    assert!(!inputs.national);
    assert_eq!(fetcher.calls.get(), 8, "{:?}", fetcher.log.borrow());
    let notes = assemble(&area, project.crs(), MapKind::Forest, &inputs, date);
    let region = &notes.regional[0];
    assert_eq!(region.adapter, "northernireland");
    let units = region.admin_units.as_ref().unwrap();
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].item.code, "N09000003");
    let sites = region.protected_objects.as_ref().unwrap();
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].name.as_deref(), Some("Belvoir Park"));
    let monuments = region.monuments.as_ref().unwrap();
    assert_eq!(monuments.total, 1);
    assert_eq!(
        monuments.groups[0].links,
        ["https://apps.communities-ni.gov.uk/Buildings/buildview.aspx?id=5853"]
    );
    assert_eq!(
        notes
            .hints
            .iter()
            .map(|h| h.key.as_str())
            .collect::<Vec<_>>(),
        [
            "permits-hint-councils-gb",
            "permits-hint-protected-sites-ni",
            "permits-hint-forest-ni",
            "permits-hint-monuments-ni",
        ]
    );
    assert!(
        root.path()
            .join("cache/permits/northernireland-niea-ramsar.geojson")
            .exists()
    );

    // A second map soon after reads the files from the cache.
    let again = MapFetcher::default();
    for key in [
        "ons_councils_arcgis",
        "niea_assi",
        "niea_sac",
        "niea_spa",
        "hed_scheduled",
        "hed_listed",
    ] {
        again.insert_prefix(&query(key), collection(vec![]));
    }
    fetch_inputs(&project, &dir, &again, &cache, false, &mut |_| {}).unwrap();
    assert_eq!(again.calls.get(), 6, "{:?}", again.log.borrow());

    let offline = MapFetcher::default();
    let stored = fetch_inputs(&project, &dir, &offline, &cache, true, &mut |_| {}).unwrap();
    assert_eq!(offline.calls.get(), 0);
    assert_eq!(
        assemble(&area, project.crs(), MapKind::Forest, &stored, date).regional[0].adapter,
        "northernireland"
    );
}
