// SPDX-License-Identifier: AGPL-3.0-or-later

//! The parser and validator of the adapter manifest against the sample manifests of the design
//! and against manifests with one defect each.

use std::path::{Path, PathBuf};

use freemapper_georef::crs::Crs;
use freemapper_manifest::model::{
    Alkis, BoundaryCrs, DateFormat, DateSource, HeightModel, Licence, Normalise, Orthophoto,
    Version,
};
use freemapper_manifest::{ManifestError, parse};

fn folder(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(name)
}

fn valid(id: &str) -> String {
    std::fs::read_to_string(folder("valid").join(format!("{id}.toml"))).unwrap()
}

/// The codes of the findings, with the whole finding in the failure message.
fn codes(findings: &[ManifestError]) -> Vec<&'static str> {
    findings.iter().map(|finding| finding.code).collect()
}

/// A manifest with one defect, built from the smallest valid one.
fn sample() -> String {
    let text = std::fs::read_to_string(folder("invalid").join("unknown-key.toml")).unwrap();
    text.replace("colour = \"red\"\n", "")
}

#[test]
fn valid_manifests_parse() {
    let hamburg = parse(&valid("hamburg"), Path::new("adapters/hamburg")).unwrap();
    assert_eq!(hamburg.adapter.id, "hamburg");
    assert_eq!(hamburg.adapter.provider, "lgv");
    assert_eq!(hamburg.adapter.crs, Crs::Utm32);
    assert_eq!(hamburg.adapter.min_freemapper, Version(0, 13, 0));
    assert_eq!(hamburg.adapter.object_id_prefix.as_deref(), Some("DEHH"));
    assert_eq!(hamburg.adapter.maintainers, ["github:HenryJobst"]);
    assert_eq!(
        hamburg.adapter.last_verified.unwrap().to_string(),
        "2026-11-12"
    );
    assert_eq!(
        hamburg.hosts,
        [
            "geodienste.hamburg.de",
            "api.hamburg.de",
            "www.daten-hamburg.de"
        ]
    );
    assert_eq!(hamburg.boundary.file, "boundary.geojson");
    assert_eq!(hamburg.boundary.crs, BoundaryCrs::Utm33);
    assert_eq!(hamburg.boundary.simplify_m, 25.0);
    assert_eq!(hamburg.osm.len(), 1);
    assert_eq!(hamburg.osm[0].geofabrik, "europe/germany/hamburg");
    assert_eq!(hamburg.osm[0].cache_prefix, "hamburg");
    assert_eq!(hamburg.osm[0].megabytes, 54.0);
    assert_eq!(hamburg.attribution.licence, Licence::DlDeBy20);
    assert!(
        hamburg
            .attribution
            .text
            .contains("(LGV) {year}, dl-de/by-2-0")
    );
    let Some(Alkis::OgcApi {
        buildings,
        crs,
        normalise,
        fallback: Some(fallback),
        ..
    }) = &hamburg.alkis
    else {
        panic!("{:?}", hamburg.alkis);
    };
    assert!(buildings.ends_with("/collections/GebaeudeBauwerk/items"));
    assert_eq!((*crs, *normalise), (Crs::Utm32, Normalise::HamburgAscii));
    // The fallback answers in the CRS of the API and has no square name.
    assert_eq!(fallback.name, "LGV ALKIS (WFS)");
    assert_eq!(fallback.crs, Crs::Utm32);
    assert_eq!(fallback.square_bez, None);
    // One backend fetches the three rasters.
    assert_eq!(
        hamburg.orthophoto,
        Some(Orthophoto::Backend {
            name: "lgv".to_string(),
            config: freemapper_adapter_api::rasters::RasterConfig::default(),
        })
    );
    assert_eq!(hamburg.adapter.agency, "Hamburg");
    let backend = HeightModel::Backend {
        name: "lgv".to_string(),
        config: freemapper_adapter_api::rasters::RasterConfig::default(),
    };
    assert_eq!(hamburg.terrain.as_ref(), Some(&backend));
    assert_eq!(hamburg.surface.as_ref(), Some(&backend));
    let preview = hamburg.preview.unwrap();
    assert_eq!(preview.format, "image/jpeg");
    assert_eq!(preview.params, [("time".to_string(), "2026".to_string())]);
    assert_eq!(preview.agency, "LGV");

    let nrw = parse(
        &valid("nordrheinwestfalen"),
        Path::new("nordrheinwestfalen"),
    )
    .unwrap();
    assert_eq!(nrw.adapter.names.de, "Nordrhein-Westfalen");
    assert_eq!(nrw.osm.len(), 5);
    assert_eq!(nrw.osm[2].label, "North Rhine-Westphalia, Düsseldorf");
    assert_eq!(
        nrw.osm[2].boundary.as_deref(),
        Some("osm-duesseldorf.geojson")
    );
    assert_eq!(nrw.osm[2].cache_prefix, "nrw-duesseldorf");
    assert_eq!(nrw.osm[0].megabytes, 195.2);
    assert_eq!(nrw.attribution.licence, Licence::DlDeZero20);
    let Some(Alkis::Wfs(wfs)) = &nrw.alkis else {
        panic!("{:?}", nrw.alkis);
    };
    assert_eq!(wfs.name, "Geobasis NRW ALKIS");
    assert_eq!(
        wfs.square_bez.as_deref(),
        Some("ohne Unterart (Nordrhein-Westfalen)")
    );
    // `kind = "backend"` and a bare `backend` say the same.
    assert_eq!(nrw.terrain, nrw.surface);

    let st = parse(&valid("saxonyanhalt"), Path::new("saxonyanhalt")).unwrap();
    assert_eq!(
        st.adapter.licence_of_manifest.as_deref(),
        Some("GPL-3.0-or-later")
    );
    assert_eq!(st.attribution.short.as_deref(), Some("LVermGeo ST"));
    assert_eq!(st.adapter.agency, "LVermGeo");
    let Some(Orthophoto::Wms { date, params, .. }) = &st.orthophoto else {
        panic!("{:?}", st.orthophoto);
    };
    assert!(params.is_empty());
    assert_eq!(
        date,
        &DateSource::WfsGeoJson {
            url: "https://geodatenportal.sachsen-anhalt.de/ows_lvermgeo_wfs_st_geobasis"
                .to_string(),
            layer: "atkis_geobasis_bestand:truedop_kacheln".to_string(),
            field: "BFDATUM".to_string(),
            format: DateFormat::DayMonthYear,
        }
    );
    let Some(HeightModel::Wcs {
        coverage,
        multipart,
        envelope,
        max_m,
        date,
        source_label,
        ..
    }) = &st.terrain
    else {
        panic!("{:?}", st.terrain);
    };
    assert_eq!(coverage, "ST_DGM1");
    assert!(*multipart);
    assert_eq!(*envelope, [606_000.0, 5_646_000.0, 790_000.0, 5_882_000.0]);
    assert_eq!(*max_m, 4000.0);
    assert_eq!(date, &DateSource::None);
    assert_eq!(source_label.as_deref(), Some("lvermgeo-st-dgm1"));
    assert!(matches!(
        &st.surface,
        Some(HeightModel::Wcs {
            date: DateSource::WfsGeoJson { .. },
            source_label: None,
            ..
        })
    ));
    assert_eq!(st.estimate.terrain_mb_per_km2, Some(4.0));
    assert_eq!(hamburg.estimate.terrain_mb_per_km2, None);
}

/// Every file under `tests/invalid` has one defect and names the code of its finding in the
/// first line. The parser reports that finding and no other, with the file and the line.
#[test]
fn invalid_manifests_fail_with_their_code() {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder("invalid"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    assert!(files.len() >= 30, "{} files", files.len());
    let adapter = Path::new("adapters/sample");
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&file).unwrap();
        let expected = text
            .lines()
            .next()
            .and_then(|line| line.strip_prefix("# expect: "))
            .unwrap_or_else(|| panic!("{name} names no code"));
        let findings = parse(&text, adapter).expect_err(&name);
        assert_eq!(codes(&findings), [expected], "{name}: {findings:?}");
        let finding = &findings[0];
        assert_eq!(finding.path, adapter.join("manifest.toml"), "{name}");
        assert!(!finding.message.is_empty(), "{name}");
        assert!(finding.line <= text.lines().count(), "{name}: {finding:?}");
    }
}

/// The place of a finding: the line of the value, and the key with its tables.
#[test]
fn a_finding_names_the_line_and_the_key() {
    let read = |name: &str| {
        let text = std::fs::read_to_string(folder("invalid").join(name)).unwrap();
        let mut findings = parse(&text, Path::new("sample")).unwrap_err();
        let finding = findings.remove(0);
        let line = text
            .lines()
            .nth(finding.line.wrapping_sub(1))
            .unwrap_or("")
            .to_string();
        (finding, line)
    };
    let (finding, line) = read("url-http.toml");
    assert_eq!(finding.key, "orthophoto.url");
    assert_eq!(line, "url = \"http://geo.example.org/dop/wms\"");
    assert_eq!(
        finding.to_string(),
        format!(
            "{}:{}: orthophoto.url: http://geo.example.org/dop/wms: not https [policy.url]",
            Path::new("sample").join("manifest.toml").display(),
            finding.line
        )
    );
    let (finding, line) = read("id-pattern.toml");
    assert_eq!(
        (finding.key.as_str(), line.as_str()),
        ("adapter.id", "id = \"Sample_1\"")
    );
    let (finding, line) = read("unknown-key.toml");
    assert_eq!(
        (finding.key.as_str(), line.as_str()),
        ("colour", "colour = \"red\"")
    );
    let (finding, line) = read("extracts-without-boundary.toml");
    assert_eq!(finding.key, "osm.extract.boundary");
    assert_eq!(line, "geofabrik = \"europe/germany/hamburg\"");
    let (finding, line) = read("host-wildcard.toml");
    assert_eq!(
        (finding.key.as_str(), line.as_str()),
        ("net.hosts", "hosts = [\"*.example.org\"]")
    );
    let (finding, _) = read("empty.toml");
    assert_eq!((finding.key.as_str(), finding.line), ("", 0));
}

/// All findings of the validator come back at once.
#[test]
fn the_validator_reports_every_finding() {
    let text = sample()
        .replace("id = \"sample\"", "id = \"9\"")
        .replace(
            "https://geo.example.org/dop/wms",
            "http://geo.example.org/dop/wms",
        )
        .replace("licence = \"dl-de/by-2-0\"", "licence = \"mine\"");
    let findings = parse(&text, Path::new("sample")).unwrap_err();
    assert_eq!(
        codes(&findings),
        ["manifest.id", "manifest.licence", "policy.url"],
        "{findings:?}"
    );
}

/// Three places gave up at their first finding and kept the next ones for the next run
/// (GitLab issue 35): a wrong `year` of the credit, a missing key of the cadastre, a wrong
/// kind of its fallback.
#[test]
fn a_finding_does_not_hide_the_next_one_of_its_table() {
    let keys = |text: &str| -> Vec<(&'static str, String)> {
        parse(
            text,
            Path::new(if text.contains("id = \"hamburg\"") {
                "hamburg"
            } else {
                "sample"
            }),
        )
        .unwrap_err()
        .iter()
        .map(|finding| (finding.code, finding.key.clone()))
        .collect()
    };
    let credit = sample().replace(
        "text = \"© Sample {year}, dl-de/by-2-0\"\n",
        &format!(
            "text = \"© Sample {{year}}, dl-de/by-2-0\"\nyear = \"2020\"\nshort = \"{}\"\n",
            "x".repeat(61)
        ),
    );
    assert_ne!(credit, sample());
    assert_eq!(
        keys(&credit),
        [
            ("manifest.value", "attribution.year".to_string()),
            ("manifest.attribution", "attribution.short".to_string())
        ]
    );
    let cadastre = sample()
        .replace("url = \"https://geo.example.org/alkis/wfs\"\n", "")
        .replace("\"ave:GebaeudeBauwerk\"", "\"ave:Gebaeude&BBOX=1\"");
    assert_eq!(
        keys(&cadastre),
        [
            ("manifest.missing-key", "alkis.url".to_string()),
            ("manifest.value", "alkis.buildings_type".to_string())
        ]
    );
    let hamburg = valid("hamburg");
    let at = hamburg.find("[alkis.fallback]\n").unwrap();
    let fallback = format!(
        "{}{}",
        &hamburg[..at],
        hamburg[at..]
            .replacen(
                "[alkis.fallback]\n",
                "[alkis.fallback]\nkind = \"ogc-api\"\n",
                1
            )
            .replacen("buildings_type = \"", "buildings_type = \"a b:", 1)
    );
    assert_eq!(
        keys(&fallback),
        [
            ("manifest.kind", "alkis.fallback.kind".to_string()),
            (
                "manifest.value",
                "alkis.fallback.buildings_type".to_string()
            )
        ]
    );
}

/// A map from a manifest lies in EPSG:25832 or EPSG:25833, as the reference and the message
/// say. The validator took every zone the program knows (GitLab issue 35).
#[test]
fn a_manifest_names_zone_32_or_33_and_no_other() {
    for epsg in 25_826..=25_837 {
        let text = sample().replacen("crs = 25832", &format!("crs = {epsg}"), 1);
        let result = parse(&text, Path::new("sample"));
        if epsg == 25_832 || epsg == 25_833 {
            assert!(result.is_ok(), "{epsg}: {:?}", result.err());
        } else {
            let findings = result.unwrap_err();
            assert_eq!(codes(&findings), ["manifest.crs"], "{epsg}");
            assert_eq!(findings[0].key, "adapter.crs");
            assert!(findings[0].message.contains("EPSG:25832 or EPSG:25833"));
        }
    }
    // The reference says the same in both languages.
    for (file, words) in [
        ("manifest-v1.en.md", "A map is in 25832 or 25833"),
        ("manifest-v1.de.md", "Eine Karte liegt in 25832 oder 25833"),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/adapters")
            .join(file);
        assert!(
            std::fs::read_to_string(&path).unwrap().contains(words),
            "{file}"
        );
    }
}

/// The name of a feature type goes into the address of a request as it is, so it has no
/// space. A field may have one inside, as the header of a CSV file has (`ETRS 89 Rechtswert`).
#[test]
fn a_feature_type_has_no_space_and_a_field_may_have_one() {
    let spaced = sample().replace("\"ave:GebaeudeBauwerk\"", "\"ave:Gebaeude Bauwerk\"");
    let findings = parse(&spaced, Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.value"]);
    assert_eq!(findings[0].key, "alkis.buildings_type");
    let hessen = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../adapters/de/manifests/hessen/manifest.toml"),
    )
    .unwrap();
    assert!(hessen.contains("x_field = \"ETRS 89 Rechtswert\""));
    parse(&hessen, Path::new("hessen")).unwrap();
    // The reference names both rules.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/adapters/manifest-v1.en.md");
    let reference = std::fs::read_to_string(path).unwrap();
    assert!(
        reference.contains("single spaces inside"),
        "the rule of a field"
    );
}

/// Editors on Windows write a byte order mark and CRLF line ends; neither is a defect.
#[test]
fn a_byte_order_mark_and_crlf_line_ends_are_read() {
    let plain = parse(&sample(), Path::new("sample")).unwrap();
    let crlf = sample().replace('\n', "\r\n");
    assert_eq!(parse(&crlf, Path::new("sample")).unwrap(), plain);
    let marked = format!("\u{feff}{}", sample());
    assert_eq!(parse(&marked, Path::new("sample")).unwrap(), plain);
    // The line of a finding counts from the first line all the same.
    let broken = format!("\u{feff}{}", sample()).replace("crs = 25832", "crs = 4326");
    let finding = parse(&broken, Path::new("sample")).unwrap_err().remove(0);
    assert_eq!(broken.lines().nth(finding.line - 1), Some("crs = 4326"));
}

#[test]
fn a_manifest_over_64_kib_is_not_parsed() {
    let mut text = sample();
    while text.len() <= 64 * 1024 {
        text.push_str("# a long comment that makes the file grow line by line\n");
    }
    let findings = parse(&text, Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.too-large"], "{findings:?}");
    // One byte less than the limit is read.
    let fits = format!("{}{}", sample(), "#".repeat(64 * 1024 - sample().len()));
    assert_eq!(fits.len(), 64 * 1024);
    assert!(parse(&fits, Path::new("sample")).is_ok());
}

/// A manifest holds at most 64 URLs; nine tree cadastres with eight endpoints each have more.
#[test]
fn a_manifest_holds_at_most_64_urls() {
    let trees = |count: usize| {
        let mut text = sample();
        for index in 0..count {
            let endpoints: Vec<String> = (0..8)
                .map(|part| format!("\"https://geo.example.org/trees/{index}/{part}\""))
                .collect();
            text.push_str(&format!(
                "\n[[extra.trees]]\nid = \"city{index}\"\nname = \"City {index} trees\"\n\
                 envelope = [600000, 5600000, 610000, 5610000]\nformat = \"ods-geojson-export\"\n\
                 geo_field = \"geo_point_2d\"\nendpoints = [{}]\n\
                 fields = {{ kind = \"art\", id = \"nr\", date = \"datum\" }}\n\
                 attribution = \"City {index}, dl-de/zero-2-0\"\nmax_bytes = 1000000\n",
                endpoints.join(", ")
            ));
        }
        text
    };
    // Three URLs of the sample and 56 of seven cadastres.
    let manifest = parse(&trees(7), Path::new("sample")).unwrap();
    assert_eq!(manifest.trees.len(), 7);
    assert_eq!(manifest.trees[6].endpoints.len(), 8);
    assert_eq!(manifest.trees[6].crs, Crs::Utm32);
    let findings = parse(&trees(8), Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.too-many-urls"], "{findings:?}");
}

/// The full ALKIS (NAS) of a state, as Brandenburg has it.
#[test]
fn a_nas_service_is_read() {
    let text = format!(
        "{}\n[[extra.nas]]\nname = \"Sample ALKIS (NAS)\"\nurl = \"https://geo.example.org/nas\"\n\
         max_count = 100000\nmax_bytes = 268435456\nlayers = [\"sonstiges-bauwerk\", \"strukturlinie\"]\n",
        sample()
    );
    let manifest = parse(&text, Path::new("sample")).unwrap();
    assert_eq!(manifest.nas.len(), 1);
    assert_eq!(manifest.nas[0].max_count, 100_000);
    assert_eq!(manifest.nas[0].max_bytes, 256 * 1024 * 1024);
    assert_eq!(
        manifest.nas[0].layers.as_deref(),
        Some(&["sonstiges-bauwerk".to_string(), "strukturlinie".to_string()][..])
    );
    // An answer may not be larger than the cap of the reader.
    let over = text.replace("268435456", "268435457");
    assert_eq!(
        codes(&parse(&over, Path::new("sample")).unwrap_err()),
        ["manifest.value"]
    );
}

/// Defects beside those of the files: one change to the sample each, and the code it gives.
#[test]
fn further_defects_have_their_codes() {
    let cases: [(&str, &str, &str); 14] = [
        // A placeholder other than {year} in the credit.
        (
            "© Sample {year}",
            "© Sample {year} {name}",
            "manifest.attribution",
        ),
        (
            "© Sample {year}",
            "© Sample {year} {year}",
            "manifest.attribution",
        ),
        (
            "max_px = 4000\n",
            "max_px = 4000\nparams = { \"a&b\" = \"1\" }\n",
            "manifest.params",
        ),
        (
            "kind = \"wms\"",
            "kind = \"backend\"",
            "manifest.missing-key",
        ),
        ("layer = \"dop20\"", "layer = \"dop 20\"", "manifest.value"),
        ("megabytes = 54", "megabytes = 0", "manifest.value"),
        ("megabytes = 54", "megabytes = nan", "manifest.value"),
        ("crs = 25833", "crs = 25832", "manifest.crs"),
        (
            "\"ave:GebaeudeBauwerk\"",
            "\"ave:Gebaeude&BBOX=1\"",
            "manifest.value",
        ),
        (
            "hosts = [\"geo.example.org\"]",
            "hosts = [\"GEO.example.org\", \"10.0.0.1\"]",
            "policy.host",
        ),
        ("revision = 1", "revision = 0", "manifest.value"),
        // The date of a height model cannot come from the feature info of a WMS.
        (
            "max_m = 4000\n",
            "max_m = 4000\ndate = { kind = \"wms-featureinfo\", layer = \"info\", field = \"date\" }\n",
            "manifest.date-kind",
        ),
        // A height model comes from a WCS or a backend, never from a WMS.
        ("kind = \"wcs\"", "kind = \"wms\"", "manifest.kind"),
        (
            "max_m = 4000\n",
            "max_m = 4000\n\n[surface]\nbackend = \"X\"\n",
            "manifest.value",
        ),
    ];
    for (old, new, code) in cases {
        assert_eq!(sample().matches(old).count(), 1, "{old}");
        let text = sample().replace(old, new);
        let findings = parse(&text, Path::new("sample")).expect_err(new);
        assert_eq!(codes(&findings), [code], "{new}: {findings:?}");
    }
    // The upper-case host of `[net]` is the lower-case host of the URLs.
    let upper = sample().replace("\"geo.example.org\"", "\"GEO.Example.ORG\"");
    assert_eq!(
        parse(&upper, Path::new("sample")).unwrap().hosts,
        ["geo.example.org"]
    );
    // The feature info of the orthophoto's WMS as its date, and the terrain model of the sample.
    let dated = sample().replace(
        "max_px = 4000\n",
        "max_px = 4000\ndate = { kind = \"wms-featureinfo\", layer = \"info\", field = \"date\" }\n",
    );
    let dated = parse(&dated, Path::new("sample")).unwrap();
    assert!(matches!(
        dated.orthophoto,
        Some(Orthophoto::Wms {
            date: DateSource::WmsFeatureInfo { .. },
            ..
        })
    ));
    assert!(matches!(
        dated.terrain,
        Some(HeightModel::Wcs {
            multipart: false,
            ..
        })
    ));
    // What only the terrain has.
    let surface = format!(
        "{}\n[surface]\nkind = \"wcs\"\nurl = \"https://geo.example.org/dom\"\ncoverage = \"dom1\"\n\
         envelope = [600000, 5600000, 700000, 5700000]\nmax_m = 4000\nsource_label = \"sample-dgm1\"\n",
        sample()
    );
    assert_eq!(
        codes(&parse(&surface, Path::new("sample")).unwrap_err()),
        ["manifest.unknown-key"]
    );
    // A folder without a name (the root, an empty path) is not compared with the id.
    assert!(parse(&sample(), Path::new("")).is_ok());
}

/// The limits and values of the adapter table, the boundary, the attribution and the net: one
/// change to the sample each, and the code and the key it gives.
#[test]
fn limits_and_values_of_the_tables_have_their_codes() {
    let many = |n: usize, f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<Vec<_>>().join(", ");
    let hosts = many(32, &|i| format!("\"h{i}.example.org\""));
    let maintainers = many(9, &|i| format!("\"github:user{i}\""));
    let params = many(17, &|i| format!("\"p{i}\" = \"1\""));
    let cases: Vec<(&str, String, &str, &str)> = vec![
        // An extent has four numbers, each minimum below its maximum.
        (
            "envelope = [600000, 5600000, 700000, 5700000]",
            "envelope = [700000, 5600000, 600000, 5700000]".into(),
            "manifest.value",
            "terrain.envelope",
        ),
        (
            "envelope = [600000, 5600000, 700000, 5700000]",
            "envelope = [600000, 5600000, 700000]".into(),
            "manifest.value",
            "terrain.envelope",
        ),
        (
            "envelope = [600000, 5600000, 700000, 5700000]",
            "envelope = [600000, 5700000, 700000, 5700000]".into(),
            "manifest.value",
            "terrain.envelope",
        ),
        (
            "max_px = 4000\n",
            format!("max_px = 4000\nparams = {{ {params} }}\n"),
            "manifest.params",
            "orthophoto.params",
        ),
        (
            "hosts = [\"geo.example.org\"]",
            format!("hosts = [\"geo.example.org\", {hosts}]"),
            "manifest.value",
            "net.hosts",
        ),
        (
            "revision = 1\n",
            format!("revision = 1\nmaintainers = [{maintainers}]\n"),
            "manifest.value",
            "adapter.maintainers",
        ),
        (
            "revision = 1\n",
            "revision = 1\nlast_verified = \"12.11.2026\"\n".into(),
            "manifest.value",
            "adapter.last_verified",
        ),
        (
            "revision = 1\n",
            "revision = 1\nobject_id_prefix = \"dehh\"\n".into(),
            "manifest.value",
            "adapter.object_id_prefix",
        ),
        (
            "file = \"boundary.geojson\"\n",
            "file = \"boundary.geojson\"\nsimplify_m = 2000\n".into(),
            "manifest.value",
            "boundary.simplify_m",
        ),
        (
            "text = \"© Sample {year}, dl-de/by-2-0\"",
            "text = \"© Sample {year}, dl-de/by-2-0\"\nyear = \"2020\"".into(),
            "manifest.value",
            "attribution.year",
        ),
        (
            "text = \"© Sample {year}, dl-de/by-2-0\"",
            "text = \"© Sample {year}, dl-de/by-2-0\"\nlicence_text = \"Free as in beer\"".into(),
            "manifest.licence",
            "attribution.licence_text",
        ),
    ];
    for (old, new, code, key) in cases {
        assert_eq!(sample().matches(old).count(), 1, "{old}");
        let text = sample().replace(old, &new);
        let findings = parse(&text, Path::new("sample")).expect_err(&new);
        assert_eq!(codes(&findings), [code], "{new}: {findings:?}");
        assert_eq!(findings[0].key, key, "{new}");
    }
    // What the limits let through: no simplification at all, the one year the manifest may
    // name, and the same host twice, which is one host.
    let fine = sample()
        .replace(
            "file = \"boundary.geojson\"\n",
            "file = \"boundary.geojson\"\nsimplify_m = 0\n",
        )
        .replace(
            "text = \"© Sample {year}, dl-de/by-2-0\"",
            "text = \"© Sample {year}, dl-de/by-2-0\"\nyear = \"newest-fetch\"",
        )
        .replace(
            "hosts = [\"geo.example.org\"]",
            "hosts = [\"geo.example.org\", \"geo.example.org\"]",
        );
    // 32 hosts are the most there are.
    let thirty_two = sample().replace(
        "hosts = [\"geo.example.org\"]",
        &format!(
            "hosts = [\"geo.example.org\", {}]",
            many(31, &|i| format!("\"h{i}.example.org\""))
        ),
    );
    assert_eq!(
        parse(&thirty_two, Path::new("sample")).unwrap().hosts.len(),
        32
    );
    let manifest = parse(&fine, Path::new("sample")).unwrap();
    assert_eq!(manifest.boundary.simplify_m, 0.0);
    assert_eq!(manifest.hosts, ["geo.example.org"]);
    assert_eq!(
        parse(&sample(), Path::new("sample"))
            .unwrap()
            .boundary
            .simplify_m,
        25.0
    );
}

/// The date lookups of a raster: each kind has the keys it needs and no others.
#[test]
fn the_date_lookups_of_a_raster_have_their_keys() {
    let with = |date: &str| {
        sample().replace(
            "max_px = 4000\n",
            &format!("max_px = 4000\ndate = {date}\n"),
        )
    };
    let wfs = "{ kind = \"wfs-geojson\", url = \"https://geo.example.org/d/wfs\", layer = \"d:tiles\", field = \"datum\", format = \"DD.MM.YYYY\" }";
    let parsed = parse(&with(wfs), Path::new("sample")).unwrap();
    assert!(
        matches!(
            parsed.orthophoto,
            Some(Orthophoto::Wms {
                date: DateSource::WfsGeoJson {
                    format: DateFormat::DayMonthYear,
                    ..
                },
                ..
            })
        ),
        "{:?}",
        parsed.orthophoto
    );
    let iso = wfs.replace("DD.MM.YYYY", "YYYY-MM-DD");
    assert!(matches!(
        parse(&with(&iso), Path::new("sample")).unwrap().orthophoto,
        Some(Orthophoto::Wms {
            date: DateSource::WfsGeoJson {
                format: DateFormat::Iso,
                ..
            },
            ..
        })
    ));
    let stac = "{ kind = \"stac-newest\", url = \"https://geo.example.org/stac\" }";
    assert!(matches!(
        parse(&with(stac), Path::new("sample")).unwrap().orthophoto,
        Some(Orthophoto::Wms {
            date: DateSource::StacNewest { .. },
            ..
        })
    ));
    assert!(matches!(
        parse(&with("{ kind = \"none\" }"), Path::new("sample"))
            .unwrap()
            .orthophoto,
        Some(Orthophoto::Wms {
            date: DateSource::None,
            ..
        })
    ));
    let defects = [
        (wfs.replace("DD.MM.YYYY", "MM/DD/YYYY"), "manifest.value"),
        (
            wfs.replace("format = \"DD.MM.YYYY\"", "unit = 1"),
            "manifest.unknown-key",
        ),
        (
            wfs.replace(", format = \"DD.MM.YYYY\"", ""),
            "manifest.missing-key",
        ),
        (
            wfs.replace(", field = \"datum\"", ""),
            "manifest.missing-key",
        ),
        (wfs.replace("wfs-geojson", "ftp"), "manifest.date-kind"),
        (
            stac.replace("}", ", layer = \"x\" }"),
            "manifest.unknown-key",
        ),
        (
            "{ url = \"https://geo.example.org/stac\" }".to_string(),
            "manifest.missing-key",
        ),
    ];
    for (date, code) in defects {
        let findings = parse(&with(&date), Path::new("sample")).expect_err(&date);
        assert_eq!(codes(&findings), [code], "{date}: {findings:?}");
    }
}
