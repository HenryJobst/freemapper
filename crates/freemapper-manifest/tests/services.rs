// SPDX-License-Identifier: AGPL-3.0-or-later

//! The services a manifest declares, as the readers ask them: ALKIS, the full ALKIS (NAS), tree
//! cadastres, and what the declared rasters download.

use freemapper_adapter_api::geometry::RegionBox;
use std::borrow::Cow;
use std::path::Path;

use chrono::NaiveDate;
use freemapper_adapter_api::adapter::RegionAdapter;
use freemapper_adapter_api::credit::{AlkisUse, CreditLine, UsedSources};
use freemapper_adapter_api::estimate::EstimateArea;
use freemapper_adapter_api::extras::{NasModel, NasSchema, TreeFields, TreeFormat};
use freemapper_adapter_api::records::{Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_manifest::adapter::{AdapterFiles, ManifestAdapter, Parse};
use freemapper_manifest::model::{Alkis, Normalise};
use freemapper_manifest::{ManifestError, alkis, estimate, extras, parse};
use freemapper_sources::alkis_source::{Normaliser, OgcApiAlkis};
use freemapper_sources::wfs::WfsService;

fn repo(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn valid(id: &str) -> String {
    repo(&format!("crates/freemapper-manifest/tests/valid/{id}.toml"))
}

/// The smallest valid manifest (id `sample`, CRS EPSG:25832).
fn sample() -> String {
    repo("crates/freemapper-manifest/tests/invalid/unknown-key.toml")
        .replace("colour = \"red\"\n", "")
}

fn codes(findings: &[ManifestError]) -> Vec<&'static str> {
    findings.iter().map(|finding| finding.code).collect()
}

/// A backend that only says who it is, for the manifests that name one.
struct Named(freemapper_adapter_api::rasters::ProviderInfo);

impl freemapper_adapter_api::rasters::RasterBackend for Named {
    fn provider(&self) -> &freemapper_adapter_api::rasters::ProviderInfo {
        &self.0
    }

    fn fetch(
        &self,
        _: &mut freemapper_adapter_api::env::AdapterEnv<'_>,
        _: &mut dyn freemapper_adapter_api::project::RasterProject,
        _: &freemapper_georef::crs::BoundingBox,
    ) -> Result<(), freemapper_adapter_api::error::AdapterError> {
        unreachable!("the test fetches nothing")
    }
}

/// The backends the sample manifests name.
fn backends() -> freemapper_adapter_api::registry::Registry {
    let mut registry = freemapper_adapter_api::registry::Registry::new();
    for (name, provider) in [("lgv", "lgv"), ("geobasis-nrw", "geobasisnrw")] {
        let info = freemapper_adapter_api::rasters::ProviderInfo {
            id: provider.parse().unwrap(),
            cache_dir: None,
            terrain_source: format!("{provider}-dgm1"),
            kind: freemapper_adapter_api::rasters::RasterKind::PerArea,
        };
        registry
            .add_backend(name, std::sync::Arc::new(Named(info)))
            .unwrap();
    }
    registry
}

/// One boundary for every file a manifest names.
struct Square;

impl AdapterFiles for Square {
    fn read(&self, _: &str) -> Result<Cow<'static, str>, String> {
        Ok(Cow::Borrowed(
            r#"{"type":"Feature","properties":{},"geometry":{"type":"Polygon","coordinates":
            [[[400000,5800000],[401000,5800000],[401000,5801000],[400000,5801000],[400000,5800000]]]}}"#,
        ))
    }
}

const NAS: &str = "\n[[extra.nas]]\nname = \"Sample ALKIS (NAS)\"\nurl = \"https://geo.example.org/nas\"\n\
                   max_count = 100000\nmax_bytes = 268435456\n";
const TREES: &str = "\n[[extra.trees]]\nid = \"city\"\nname = \"City trees\"\n\
                     envelope = [600000, 5600000, 610000, 5610000]\nformat = \"ods-geojson-export\"\n\
                     geo_field = \"geo_point_2d\"\n\
                     endpoints = [\"https://geo.example.org/trees/1\", \"https://geo.example.org/trees/2\"]\n\
                     fields = { kind = \"art\", id = \"nr\", date = \"datum\", crown = \"krone\" }\n\
                     skipped_kinds = [\"Baumstumpf\"]\nattribution = \"City, dl-de/zero-2-0\"\nmax_bytes = 1000000\n";

#[test]
fn a_wfs_table_builds_the_service() {
    let manifest = parse(
        &valid("nordrheinwestfalen"),
        Path::new("nordrheinwestfalen"),
    )
    .unwrap();
    let Some(Alkis::Wfs(wfs)) = &manifest.alkis else {
        panic!("{:?}", manifest.alkis);
    };
    assert_eq!(
        alkis::wfs_service(wfs),
        WfsService {
            name: Cow::Borrowed("Geobasis NRW ALKIS"),
            url: Cow::Borrowed("https://www.wfs.nrw.de/geobasis/wfs_nw_alkis_vereinfacht"),
            buildings_type: Cow::Borrowed("ave:GebaeudeBauwerk"),
            land_use_type: Cow::Borrowed("ave:NutzungFlurstueck"),
            crs: Crs::Utm32,
            square_bez: Some(Cow::Borrowed("ohne Unterart (Nordrhein-Westfalen)")),
            sorted: true,
        }
    );
    assert_eq!(alkis::ogc_api(manifest.alkis.as_ref().unwrap()), None);
    // A service without a name of its own is called after the region.
    let plain = parse(&sample(), Path::new("sample")).unwrap();
    let Some(Alkis::Wfs(wfs)) = &plain.alkis else {
        panic!("{:?}", plain.alkis);
    };
    let service = alkis::wfs_service(wfs);
    assert_eq!(
        (service.name.as_ref(), service.crs),
        ("Sample ALKIS", Crs::Utm32)
    );
    assert_eq!(service.square_bez, None);
    assert!(service.sorted);
    // `sorted = false` is for a service that refuses SORTBY; anything but a boolean is the
    // parser's finding.
    let unsorted = sample().replace("kind = \"wfs\"\n", "kind = \"wfs\"\nsorted = false\n");
    let manifest = parse(&unsorted, Path::new("sample")).unwrap();
    let Some(Alkis::Wfs(wfs)) = &manifest.alkis else {
        panic!("{:?}", manifest.alkis);
    };
    assert!(!alkis::wfs_service(wfs).sorted);
    let wrong = sample().replace("kind = \"wfs\"\n", "kind = \"wfs\"\nsorted = \"no\"\n");
    assert!(parse(&wrong, Path::new("sample")).is_err());
}

/// `normalise` is no longer for the OGC API alone: a WFS table takes the presets too, and
/// without the key it reads the LGB spellings.
#[test]
fn a_wfs_table_takes_a_normalise_preset() {
    let preset_of = |text: &str| {
        let manifest = parse(text, Path::new("sample")).unwrap();
        let Some(Alkis::Wfs(wfs)) = manifest.alkis else {
            panic!("{:?}", manifest.alkis);
        };
        wfs.normalise
    };
    let with = |preset: &str| {
        sample().replace(
            "kind = \"wfs\"\n",
            &format!("kind = \"wfs\"\nnormalise = \"{preset}\"\n"),
        )
    };
    assert_eq!(preset_of(&sample()), Normalise::Lgb);
    assert_eq!(preset_of(&with("lgb")), Normalise::Lgb);
    assert_eq!(preset_of(&with("hamburg-ascii")), Normalise::HamburgAscii);
    assert_eq!(
        preset_of(&with("thuringia-ascii")),
        Normalise::ThuringiaAscii
    );
    let findings = parse(&with("nowhere"), Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.normalise"], "{findings:?}");
    assert_eq!(
        Normalise::from_id("thuringia-ascii"),
        Some(Normalise::ThuringiaAscii)
    );
    assert_eq!(Normalise::from_id("nowhere"), None);
}

#[test]
fn an_ogc_api_table_builds_the_source_with_its_fallback() {
    let manifest = parse(&valid("hamburg"), Path::new("hamburg")).unwrap();
    assert_eq!(
        alkis::ogc_api(manifest.alkis.as_ref().unwrap()),
        Some(OgcApiAlkis {
            buildings: Cow::Borrowed(
                "https://api.hamburg.de/datasets/v1/alkis_vereinfacht/collections/GebaeudeBauwerk/items"
            ),
            land_use: Cow::Borrowed(
                "https://api.hamburg.de/datasets/v1/alkis_vereinfacht/collections/NutzungFlurstueck/items"
            ),
            crs: Crs::Utm32,
            fallback: Some(WfsService {
                name: Cow::Borrowed("LGV ALKIS (WFS)"),
                url: Cow::Borrowed("https://geodienste.hamburg.de/WFS_HH_ALKIS_vereinfacht"),
                buildings_type: Cow::Borrowed("ave:GebaeudeBauwerk"),
                land_use_type: Cow::Borrowed("ave:NutzungFlurstueck"),
                crs: Crs::Utm32,
                square_bez: None,
                sorted: true,
            }),
            normalise: Normaliser::HamburgAscii,
        })
    );
}

#[test]
fn nas_and_trees_build_their_services() {
    let text = format!("{}{NAS}layers = [\"sonstiges-bauwerk\"]\n{TREES}", sample());
    let manifest = parse(&text, Path::new("sample")).unwrap();
    let region = "sample".parse().unwrap();
    let nas = extras::nas_service(&manifest.nas[0], &region);
    assert_eq!(nas.name, "Sample ALKIS (NAS)");
    assert_eq!(nas.url, "https://geo.example.org/nas");
    assert_eq!((nas.region.as_str(), nas.crs), ("sample", Crs::Utm32));
    assert_eq!((nas.max_count, nas.max_bytes), (100_000, 256 << 20));
    assert!(nas.serves("sonstiges-bauwerk") && !nas.serves("strukturlinie"));
    assert_eq!(nas.namespaces, None);
    let trees = extras::tree_dataset(&manifest.trees[0], &region);
    assert_eq!(
        (trees.id.as_ref(), trees.name.as_ref()),
        ("city", "City trees")
    );
    assert_eq!(trees.region.as_str(), "sample");
    assert_eq!(
        trees.envelope,
        BoundingBox {
            min_e: 600_000.0,
            min_n: 5_600_000.0,
            max_e: 610_000.0,
            max_n: 5_610_000.0
        }
    );
    assert_eq!(
        trees.format,
        TreeFormat::OdsGeoJsonExport {
            geo_field: Cow::Borrowed("geo_point_2d")
        }
    );
    assert_eq!(
        trees.endpoints.as_ref(),
        [
            "https://geo.example.org/trees/1",
            "https://geo.example.org/trees/2"
        ]
    );
    assert_eq!(
        trees.fields,
        TreeFields {
            kind: Cow::Borrowed("art"),
            id: Cow::Borrowed("nr"),
            date: Some(Cow::Borrowed("datum")),
            species: None,
            crown: Some(Cow::Borrowed("krone")),
            gone: None,
        }
    );
    assert_eq!(trees.skipped_kinds.as_ref(), ["Baumstumpf"]);
    assert_eq!(trees.attribution, "City, dl-de/zero-2-0");
    assert_eq!(trees.max_bytes, 1_000_000);
}

/// A tree cadastre may be an OGC API collection (Hamburg, ADR 0065): no position field, and the
/// survey date may be missing.
#[test]
fn an_ogc_api_tree_cadastre_is_read_and_checked() {
    let ods = "format = \"ods-geojson-export\"\ngeo_field = \"geo_point_2d\"\n";
    assert!(TREES.contains(ods));
    let ogc = TREES
        .replace(ods, "format = \"ogc-api\"\n")
        .replace("date = \"datum\", ", "");
    let manifest = parse(&format!("{}{ogc}", sample()), Path::new("sample")).unwrap();
    let trees = extras::tree_dataset(&manifest.trees[0], &"sample".parse().unwrap());
    assert_eq!(trees.format, TreeFormat::OgcApiItems);
    assert_eq!(trees.fields.date, None);
    // A position field belongs to the export format only, and that format needs one.
    for (wrong, key) in [
        (
            TREES.replace(ods, "format = \"ogc-api\"\ngeo_field = \"geo_point_2d\"\n"),
            "extra.trees.geo_field",
        ),
        (
            TREES.replace(ods, "format = \"ods-geojson-export\"\n"),
            "extra.trees.geo_field",
        ),
        (
            TREES.replace(ods, "format = \"wfs\"\n"),
            "extra.trees.format",
        ),
    ] {
        let findings = parse(&format!("{}{wrong}", sample()), Path::new("sample")).unwrap_err();
        assert_eq!(findings.len(), 1, "{wrong}: {findings:?}");
        assert_eq!(findings[0].key, key, "{wrong}");
    }
}

/// A tree cadastre may be one CSV file (Lübeck, ADR 0065): the columns of the position and the
/// separator.
#[test]
fn a_csv_tree_cadastre_is_read_and_checked() {
    let ods = "format = \"ods-geojson-export\"\ngeo_field = \"geo_point_2d\"\n";
    let csv =
        "format = \"csv\"\nx_field = \"RECHTSWERT\"\ny_field = \"HOCHWERT\"\nseparator = \";\"\n";
    let manifest = parse(
        &format!("{}{}", sample(), TREES.replace(ods, csv)),
        Path::new("sample"),
    )
    .unwrap();
    let trees = extras::tree_dataset(&manifest.trees[0], &"sample".parse().unwrap());
    assert_eq!(
        trees.format,
        TreeFormat::Csv {
            x_field: Cow::Borrowed("RECHTSWERT"),
            y_field: Cow::Borrowed("HOCHWERT"),
            separator: ';',
        }
    );
    for (wrong, key) in [
        (
            csv.replace("x_field = \"RECHTSWERT\"\n", ""),
            "extra.trees.x_field",
        ),
        (
            csv.replace("separator = \";\"", "separator = \";;\""),
            "extra.trees.separator",
        ),
        (
            format!("{ods}x_field = \"RECHTSWERT\"\n"),
            "extra.trees.x_field",
        ),
    ] {
        let text = format!("{}{}", sample(), TREES.replace(ods, &wrong));
        let findings = parse(&text, Path::new("sample")).unwrap_err();
        assert_eq!(findings.len(), 1, "{wrong}: {findings:?}");
        assert_eq!(findings[0].key, key, "{wrong}");
    }
}

/// A tree cadastre may be a WFS answering GeoJSON (Leipzig, Kiel, ADR 0065), with a field
/// that marks a felled tree.
#[test]
fn a_wfs_tree_cadastre_is_read_and_checked() {
    let ods = "format = \"ods-geojson-export\"\ngeo_field = \"geo_point_2d\"\n";
    let wfs = "format = \"wfs-geojson\"\ntype_name = \"OpenData:Baeume\"\noutput_format = \"application/json\"\n";
    let text = format!(
        "{}{}",
        sample(),
        TREES.replace(ods, wfs).replace(
            "crown = \"krone\"",
            "crown = \"krone\", gone = \"gefaellt_am\""
        )
    );
    let manifest = parse(&text, Path::new("sample")).unwrap();
    let trees = extras::tree_dataset(&manifest.trees[0], &"sample".parse().unwrap());
    assert_eq!(
        trees.format,
        TreeFormat::WfsGeoJson {
            type_name: Cow::Borrowed("OpenData:Baeume"),
            output_format: Cow::Borrowed("application/json"),
        }
    );
    assert_eq!(trees.fields.gone.as_deref(), Some("gefaellt_am"));
    for (wrong, key) in [
        (
            wfs.replace("output_format = \"application/json\"\n", ""),
            "extra.trees.output_format",
        ),
        (
            wfs.replace("OpenData:Baeume", "Open Data"),
            "extra.trees.type_name",
        ),
    ] {
        let text = format!("{}{}", sample(), TREES.replace(ods, &wrong));
        let findings = parse(&text, Path::new("sample")).unwrap_err();
        assert_eq!(findings.len(), 1, "{wrong}: {findings:?}");
        assert_eq!(findings[0].key, key, "{wrong}");
    }
}

/// The columns of a CSV may have spaces in their names (Frankfurt am Main), inside the name only.
#[test]
fn field_names_may_hold_inner_spaces() {
    let ods = "format = \"ods-geojson-export\"\ngeo_field = \"geo_point_2d\"\n";
    let csv = "format = \"csv\"\nx_field = \"ETRS 89 Rechtswert\"\ny_field = \"ETRS 89 Hochwert\"\nseparator = \";\"\n";
    let manifest = parse(
        &format!("{}{}", sample(), TREES.replace(ods, csv)),
        Path::new("sample"),
    )
    .unwrap();
    let trees = extras::tree_dataset(&manifest.trees[0], &"sample".parse().unwrap());
    assert!(
        matches!(trees.format, TreeFormat::Csv { ref x_field, .. } if x_field == "ETRS 89 Rechtswert")
    );
    let trailing = csv.replace("\"ETRS 89 Hochwert\"", "\"Hochwert \"");
    let findings = parse(
        &format!("{}{}", sample(), TREES.replace(ods, &trailing)),
        Path::new("sample"),
    )
    .unwrap_err();
    assert_eq!(findings[0].key, "extra.trees.y_field");
}

/// A layer the NAS reader does not know would be left out silently, and the readers have room
/// for one NAS service per model of a region.
#[test]
fn a_nas_table_names_known_layers_and_there_is_one() {
    let unknown = format!(
        "{}{NAS}layers = [\"strukturlinie\", \"vegetationsmerkmale\"]\n",
        sample()
    );
    let findings = parse(&unknown, Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.value"], "{findings:?}");
    assert_eq!(findings[0].key, "extra.nas.layers");
    assert!(
        findings[0].message.contains("vegetationsmerkmale"),
        "{}",
        findings[0].message
    );
    let two = format!("{}{NAS}{NAS}", sample());
    let findings = parse(&two, Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.value"], "{findings:?}");
    assert_eq!(findings[0].key, "extra.nas");
}

/// A NAS service names its model: the cadastre (the default) or the landscape model.
#[test]
fn the_model_of_a_nas_service_is_read_and_checked() {
    let region = "sample".parse().unwrap();
    let plain = parse(&format!("{}{NAS}", sample()), Path::new("sample")).unwrap();
    assert_eq!(
        extras::nas_service(&plain.nas[0], &region).model,
        NasModel::Alkis
    );
    let dlm = format!(
        "{}{NAS}model = \"basis-dlm\"\nlayers = [\"dlm-turm\"]\n",
        sample()
    );
    let manifest = parse(&dlm, Path::new("sample")).unwrap();
    let service = extras::nas_service(&manifest.nas[0], &region);
    assert_eq!(service.model, NasModel::BasisDlm);
    assert!(service.serves("dlm-turm") && !service.serves("dlm-damm"));
    // A model that is not known, and a layer of the other model.
    let unknown = format!("{}{NAS}model = \"dlm\"\n", sample());
    let findings = parse(&unknown, Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.value"], "{findings:?}");
    assert_eq!(findings[0].key, "extra.nas.model");
    let other = format!(
        "{}{NAS}model = \"basis-dlm\"\nlayers = [\"strukturlinie\"]\n",
        sample()
    );
    let findings = parse(&other, Path::new("sample")).unwrap_err();
    assert_eq!(codes(&findings), ["manifest.value"], "{findings:?}");
    assert_eq!(findings[0].key, "extra.nas.layers");
}

/// A service of the landscape model may answer in the AdV Shape schema (Rhineland-Palatinate);
/// the cadastre has no such service.
#[test]
fn the_schema_of_a_nas_service_is_read_and_checked() {
    let region = "sample".parse().unwrap();
    let plain = parse(&format!("{}{NAS}", sample()), Path::new("sample")).unwrap();
    assert_eq!(
        extras::nas_service(&plain.nas[0], &region).schema,
        NasSchema::Nas
    );
    let shape = format!(
        "{}{NAS}model = \"basis-dlm\"\nschema = \"shape\"\n",
        sample()
    );
    let manifest = parse(&shape, Path::new("sample")).unwrap();
    assert_eq!(
        extras::nas_service(&manifest.nas[0], &region).schema,
        NasSchema::Shape
    );
    for wrong in [
        "model = \"basis-dlm\"\nschema = \"shp\"\n",
        "schema = \"shape\"\n",
    ] {
        let findings =
            parse(&format!("{}{NAS}{wrong}", sample()), Path::new("sample")).unwrap_err();
        assert_eq!(
            codes(&findings),
            ["manifest.value"],
            "{wrong}: {findings:?}"
        );
        assert_eq!(findings[0].key, "extra.nas.schema", "{wrong}");
    }
}

/// The forest road network (ADR 0155) is a schema of the landscape model that names its one
/// feature type; the type belongs to that schema only.
#[test]
fn the_forest_road_schema_needs_its_type_and_the_landscape_model() {
    let region = "sample".parse().unwrap();
    let good = format!(
        "{}{NAS}model = \"basis-dlm\"\nschema = \"forest-roads\"\n\
         type_name = \"Forstwirtschaft:Forstwegenetz\"\n",
        sample()
    );
    let manifest = parse(&good, Path::new("sample")).unwrap();
    let service = extras::nas_service(&manifest.nas[0], &region);
    assert_eq!(service.schema, NasSchema::ForestRoads);
    assert_eq!(
        service.type_name.as_deref(),
        Some("Forstwirtschaft:Forstwegenetz")
    );
    for (wrong, key, code) in [
        (
            "model = \"basis-dlm\"\nschema = \"forest-roads\"\n",
            "extra.nas.type_name",
            "manifest.missing-key",
        ),
        (
            "schema = \"forest-roads\"\ntype_name = \"Forstwirtschaft:Forstwegenetz\"\n",
            "extra.nas.schema",
            "manifest.value",
        ),
        (
            "model = \"basis-dlm\"\ntype_name = \"Forstwirtschaft:Forstwegenetz\"\n",
            "extra.nas.type_name",
            "manifest.value",
        ),
        (
            "model = \"basis-dlm\"\nschema = \"forest-roads\"\ntype_name = \"a:b:c\"\n",
            "extra.nas.type_name",
            "manifest.value",
        ),
    ] {
        let findings =
            parse(&format!("{}{NAS}{wrong}", sample()), Path::new("sample")).unwrap_err();
        assert_eq!(codes(&findings), [code], "{wrong}: {findings:?}");
        assert_eq!(findings[0].key, key, "{wrong}");
    }
}

fn area() -> EstimateArea {
    // 2 km by 3 km.
    let bbox = BoundingBox {
        min_e: 700_000.0,
        min_n: 5_700_000.0,
        max_e: 702_000.0,
        max_n: 5_703_000.0,
    };
    EstimateArea {
        region_bbox: RegionBox::in_region_crs(bbox),
        map_bbox: bbox,
        today: NaiveDate::from_ymd_opt(2026, 11, 11).unwrap(),
    }
}

/// A raster that is a service grows with the area; one that a backend fetches is the backend's
/// to estimate.
#[test]
fn declared_rasters_are_estimated_by_area() {
    let st = parse(&valid("saxonyanhalt"), Path::new("saxonyanhalt")).unwrap();
    let items = estimate::declared_items(&st, &area());
    let seen: Vec<(&str, f64, Part)> = items
        .iter()
        .map(|item| (item.what.as_str(), item.megabytes, item.part))
        .collect();
    assert_eq!(
        seen,
        [
            ("orthophoto (LVermGeo WMS)", 48.0, Part::Orthophoto),
            ("terrain model (LVermGeo DGM1)", 24.0, Part::Terrain),
            ("surface model (LVermGeo DOM1)", 24.0, Part::Surface),
        ]
    );
    assert!(
        items
            .iter()
            .all(|item| !item.cached && item.store == Store::Project)
    );
    // Other sizes in `[estimate]`.
    let other = valid("saxonyanhalt").replace("terrain_mb_per_km2 = 4", "terrain_mb_per_km2 = 1.5");
    let items =
        estimate::declared_items(&parse(&other, Path::new("saxonyanhalt")).unwrap(), &area());
    assert_eq!(items[1].megabytes, 9.0);
    // Hamburg: a backend fetches the three rasters, so the manifest declares none to estimate.
    let hamburg = parse(&valid("hamburg"), Path::new("hamburg")).unwrap();
    assert!(estimate::declared_items(&hamburg, &area()).is_empty());
    // Without a label of its own a raster is named after the region and its service.
    let plain = parse(&sample(), Path::new("sample")).unwrap();
    assert_eq!(
        estimate::declared_items(&plain, &area())[0].what,
        "orthophoto (Sample WMS)"
    );
    assert_eq!(
        estimate::declared_items(&plain, &area())[1].what,
        "terrain model (Sample WCS)"
    );
}

/// A state may serve its full ALKIS and its landscape model as two NAS services (Hesse); the
/// adapter offers both, each with its model.
#[test]
fn the_adapter_offers_every_nas_service_of_its_manifest() {
    let landscape = NAS
        .replace("name = ", "model = \"basis-dlm\"\nname = ")
        .replace("/nas\"", "/dlm\"");
    let text = format!("{}{NAS}{landscape}", sample());
    let manifest = parse(&text, Path::new("sample")).unwrap();
    let adapter = ManifestAdapter::new(manifest, &Square, Parse::Now, &backends()).unwrap();
    let models: Vec<NasModel> = adapter.nas_services().iter().map(|s| s.model).collect();
    assert_eq!(models, [NasModel::Alkis, NasModel::BasisDlm]);
}

/// The adapter offers what the manifest declares, and names the tree cadastres that drew trees
/// after its own credit.
#[test]
fn the_adapter_offers_the_services_of_its_manifest() {
    let text = format!("{}{NAS}{TREES}", sample());
    let manifest = parse(&text, Path::new("sample")).unwrap();
    let adapter = ManifestAdapter::new(manifest, &Square, Parse::Now, &backends()).unwrap();
    assert!(adapter.alkis().is_some());
    assert_eq!(adapter.nas_services()[0].region.as_str(), "sample");
    assert_eq!(adapter.tree_datasets().len(), 1);
    assert_eq!(adapter.tree_datasets()[0].region.as_str(), "sample");
    let registers = ["city"];
    let used = UsedSources {
        alkis: vec![AlkisUse {
            regions: vec!["sample".parse().unwrap()],
            fetched: NaiveDate::from_ymd_opt(2026, 6, 15).unwrap(),
        }],
        drawn_registers: &registers,
        ..UsedSources::default()
    };
    assert_eq!(
        adapter.attribution(&used),
        [
            CreditLine::new("© Sample 2026, dl-de/by-2-0"),
            CreditLine::new("City, dl-de/zero-2-0")
        ]
    );
    // Trees alone: their line alone. No trees drawn: no line of theirs.
    let trees_only = UsedSources {
        drawn_registers: &registers,
        ..UsedSources::default()
    };
    assert_eq!(
        adapter.attribution(&trees_only),
        [CreditLine::new("City, dl-de/zero-2-0")]
    );
    let none = UsedSources {
        alkis: used.alkis.clone(),
        ..UsedSources::default()
    };
    assert_eq!(adapter.attribution(&none).len(), 1);
    // A manifest without these tables offers none of it.
    let hamburg = parse(&valid("hamburg"), Path::new("hamburg")).unwrap();
    let hamburg = ManifestAdapter::new(hamburg, &Square, Parse::Now, &backends()).unwrap();
    assert!(hamburg.alkis().is_some());
    assert!(hamburg.nas_services().is_empty() && hamburg.tree_datasets().is_empty());
}
