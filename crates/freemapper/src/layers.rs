// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a project has and will download: download estimate, layer list and PNG previews (for the
//! MCP server and the CLI).

use crate::note::note;
use freemapper_adapter_api::geometry::RegionBox;
use std::path::Path;

use chrono::NaiveDate;

use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv, per_km2_item};
use freemapper_adapter_api::rasters::{ManualRasterFile, ProviderInfo, RasterKind};

use crate::adapters::registry;
use crate::area::MapArea;
use crate::build::candidate_layers::CandidateLayer;
use crate::crs::{BoundingBox, LatLon, ProjectedPoint};
use crate::fetch::Product;
use crate::fetch::{Cache, Fetcher};
use crate::project::{
    BUILDINGS_RELPATH, HILLSHADE_RELPATH, K5_RELPATH, LAND_USE_RELPATH, NDSM_RELPATH,
    ORTHOPHOTO_RELPATH, ProjectError, ProjectFile, RELIEF_RELPATH, SLOPE_RELPATH, check_map_area,
    check_size, map_crs, map_path,
};
use crate::sources::alkis_nas::NasModel;
use crate::sources::osm::{MAX_EXTRACT_AGE_DAYS, cached_extract_date, extracts_for};
use crate::sources::region::{provider_tiles_in, raster_region_in};
use crate::space::{Part, Store};
use crate::tiles::TileId;
/// Typical download sizes in MB.
const ALKIS_MB: f64 = 0.5;
/// The NAS layers (full ALKIS) per km² where a state with a NAS service is touched. The live run
/// at Sanssouci (0.74 km² fetch box, 2026-11-09) stored 0.58 MB of GeoJSON (0.8 MB per km²); the
/// GML answers were 1.79 MB, the largest 0.87 MB, and each lies on the disk as a part file until
/// it is read. Stored layers plus the largest answer are 2 MB per km².
const NAS_MB_PER_KM2: f64 = 2.0;
/// Name of the NAS item in the estimate.
pub(crate) const NAS_LAYERS_ITEM: &str = "full ALKIS structures (NAS)";
/// The layers of a landscape model (ATKIS Basis-DLM) per km² where a state serves one. The live
/// run at the Schmausenbuck (a forest map, 1.6 km², 2026-11-14) stored 0.08 MB of GeoJSON for
/// 152 objects (0.05 MB per km²). The GML answers were not measured; each lies on the disk as a
/// part file until it is read, and 0.5 MB per km² leaves room for them.
const DLM_MB_PER_KM2: f64 = 0.5;
/// Name of the item of a landscape model (ATKIS Basis-DLM) in the estimate.
pub(crate) const DLM_LAYERS_ITEM: &str = "objects of the ATKIS Basis-DLM";
/// The tree cadastres per km² where a dataset envelope is touched: Potsdam stored 424 KB for
/// 1 964 trees in the 0.74 km² fetch box at Sanssouci (0.57 MB per km²), rounded up; the
/// answers of the three endpoints (0.26 to 0.28 MB each) pass through a part file one by one.
const TREES_MB_PER_KM2: f64 = 1.0;
/// Name of the tree cadastre item in the estimate.
pub(crate) const TREE_LAYERS_ITEM: &str = "city tree cadastres";
pub use freemapper_adapter_api::records::EstimateItem;

/// What `fetch` will download for a project.
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadEstimate {
    pub tiles: Vec<String>,
    pub items: Vec<EstimateItem>,
    /// Megabytes still to download (items not cached).
    pub total_megabytes: f64,
    /// Parts whose files in the project folder (stored data, templates) already cover the area:
    /// a fetch replaces them in place, so the files derived from them need no new room.
    pub in_place: Vec<Part>,
}

/// `today` decides whether the cached OSM extract is old enough to be downloaded again.
pub fn estimate_download(
    dir: &Path,
    cache: &Cache,
    today: NaiveDate,
) -> Result<DownloadEstimate, ProjectError> {
    let project = ProjectFile::load(dir)?;
    // Regions and sizes are judged in EPSG:25833, where the boundaries are.
    let bbox = project.region_bbox()?;
    check_map_area(&project.area()?, project.buffer_m)?;
    let alkis_cached = dir.join(BUILDINGS_RELPATH).exists() && dir.join(LAND_USE_RELPATH).exists();
    let map_bbox = project.bbox()?;
    check_size(&map_bbox)?;
    let mut estimate = estimate_area(
        &bbox,
        &map_bbox,
        cache,
        today,
        alkis_cached,
        project.wants_vegetation(),
    );
    if project.open_sources_only {
        leave_out_restricted(&mut estimate, &bbox);
    }
    if project.wants_photo_model() {
        estimate
            .items
            .extend(crate::sources::photo_model::estimate_item(cache));
    }
    crate::project::mark_stored(&mut estimate, dir, &project, &map_bbox);
    Ok(estimate)
}

/// Optional manual raster downloads for a project. This can query the provider's public catalogue.
pub fn manual_raster_downloads(
    dir: &Path,
    cache: &Cache,
    fetcher: &dyn Fetcher,
) -> Result<Vec<ManualRasterFile>, ProjectError> {
    let project = ProjectFile::load(dir)?;
    let region_bbox = project.region_bbox()?;
    check_map_area(&project.area()?, project.buffer_m)?;
    check_size(&project.bbox()?)?;
    let Some(adapter) = raster_region_in(registry(), &region_bbox) else {
        return Ok(Vec::new());
    };
    Ok(crate::adapters::manual_downloads(
        adapter,
        fetcher,
        cache,
        &project.bbox()?,
        project.crs(),
    )?)
}

/// The tiles a map of `bbox` uses, on the grid of its raster region, and the grid size in km.
/// None for a region whose rasters are fetched per area.
fn area_tiles(bbox: &RegionBox) -> (Vec<TileId>, u32) {
    let provider = raster_region_in(registry(), bbox)
        .and_then(|adapter| adapter.rasters())
        .map(|backend| backend.provider());
    match provider {
        Some(ProviderInfo {
            id,
            kind: RasterKind::Tiles { grid_km },
            ..
        }) => (
            provider_tiles_in(registry(), bbox, id.as_str(), *grid_km),
            *grid_km,
        ),
        _ => (Vec::new(), 1),
    }
}

/// `bbox` is the map area plus buffer in EPSG:25833, `map_bbox` the same in the map's CRS.
/// `point_clouds`: the project asks for the vegetation, so its point clouds count.
pub(crate) fn estimate_area(
    bbox: &RegionBox,
    map_bbox: &BoundingBox,
    cache: &Cache,
    today: NaiveDate,
    alkis_cached: bool,
    point_clouds: bool,
) -> DownloadEstimate {
    let (tiles, _) = area_tiles(bbox);
    let area = EstimateArea {
        region_bbox: *bbox,
        map_bbox: *map_bbox,
        today,
    };
    let mut items = raster_region_in(registry(), bbox).map_or_else(Vec::new, |adapter| {
        let env = EstimateEnv { cache };
        let mut items = adapter.estimate(&area, &env);
        // The point clouds for the vegetation candidates, where the state publishes them.
        if let Some(backend) = adapter.point_cloud().filter(|_| point_clouds) {
            items.extend(backend.estimate(&area, &env));
        }
        items
    });
    // The estimate stays quiet; the fetch prints any extract warning.
    for source in extracts_for(bbox, &mut |_| {}) {
        let date = cached_extract_date(cache, &source);
        let cached = date.is_some_and(|date| (today - date).num_days() <= MAX_EXTRACT_AGE_DAYS);
        items.push(EstimateItem {
            what: format!("OSM extract {} (shared by all projects)", source.label()),
            megabytes: source.megabytes(),
            cached,
            // An older cached extract serves when the newer one does not fit.
            part: if date.is_some() && !cached {
                Part::OsmUpdate
            } else {
                Part::MapData
            },
            store: Store::Cache,
        });
    }
    // A region without a cadastre has none to download.
    if !crate::project::no_cadastre(bbox) {
        // ALKIS is the cadastre of the German states; Poland's is EGiB, Czechia's RÚIAN.
        let what = format!(
            "{} buildings and land use",
            crate::project::cadastre_name(bbox)
        );
        items.push(EstimateItem {
            what,
            megabytes: ALKIS_MB,
            cached: alkis_cached,
            part: Part::MapData,
            store: Store::Project,
        });
    }
    // The adapters the area touches bring the sets of extra layers and the raster templates
    // they fetch themselves (Berlin's registers and surveys, and its K5 map), each with its item.
    for adapter in freemapper_adapter_api::geometry::regions_for_in(registry(), bbox) {
        for set in adapter.extras() {
            let estimate = &set.info().estimate;
            items.push(per_km2_item(
                &bbox.get(),
                estimate.what,
                estimate.megabytes_per_km2,
                Part::ExtraSets,
            ));
        }
        for template in adapter.templates() {
            let estimate = &template.info().estimate;
            items.push(per_km2_item(
                &bbox.get(),
                estimate.what,
                estimate.megabytes_per_km2,
                Part::K5,
            ));
        }
    }
    // A NAS service serves the cadastre or the landscape model; each has its item and its size.
    let nas_services = crate::sources::alkis_nas::nas_services_for(bbox);
    let serves = |model| nas_services.iter().any(|service| service.model == model);
    if serves(NasModel::Alkis) {
        items.push(per_km2_item(
            &bbox.get(),
            NAS_LAYERS_ITEM,
            NAS_MB_PER_KM2,
            Part::StateLayers,
        ));
    }
    if serves(NasModel::BasisDlm) {
        items.push(per_km2_item(
            &bbox.get(),
            DLM_LAYERS_ITEM,
            DLM_MB_PER_KM2,
            Part::StateLayers,
        ));
    }
    if !crate::sources::trees::tree_datasets_for(bbox).is_empty() {
        items.push(per_km2_item(
            &bbox.get(),
            TREE_LAYERS_ITEM,
            TREES_MB_PER_KM2,
            Part::StateLayers,
        ));
    }
    let total_megabytes = items
        .iter()
        .filter(|i| !i.cached)
        .map(|i| i.megabytes)
        .sum();
    DownloadEstimate {
        tiles: tiles.iter().map(|t| t.name()).collect(),
        items,
        total_megabytes,
        in_place: Vec::new(),
    }
}

/// Takes out of `estimate` what a project of open sources only does not download in the region
/// of `bbox` (ADR 0292).
pub(crate) fn leave_out_restricted(estimate: &mut DownloadEstimate, bbox: &RegionBox) {
    let Some(adapter) = raster_region_in(registry(), bbox) else {
        return;
    };
    estimate.items.retain(|item| match item.part {
        Part::Orthophoto => !adapter.orthophoto_restricted(),
        Part::PointCloud => !adapter.point_cloud_restricted(),
        _ => true,
    });
    // The land use still comes from the register, the buildings from the OSM extract.
    if adapter.buildings_restricted() {
        let name = crate::project::cadastre_name(bbox);
        let both = format!("{name} buildings and land use");
        for item in estimate.items.iter_mut().filter(|item| item.what == both) {
            item.what = format!("{name} land use");
        }
    }
    estimate.total_megabytes = estimate
        .items
        .iter()
        .filter(|i| !i.cached)
        .map(|i| i.megabytes)
        .sum();
}

/// A data tile (LGB 1 km, GeoSN 2 km) as drawn on a web map: corners south-west, south-east,
/// north-east, north-west.
#[derive(Debug, Clone, PartialEq)]
pub struct TileOutline {
    pub name: String,
    pub corners: [LatLon; 4],
}

/// What an area that is not saved yet would mean: its tiles, size and download.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaPreview {
    /// Tiles covering the area plus buffer; empty when the area is too large or outside.
    pub tiles: Vec<TileOutline>,
    /// Size of the area plus buffer in metres.
    pub width_m: f64,
    pub height_m: f64,
    pub too_large: bool,
    /// The area lies outside the LGB data (Brandenburg and Berlin).
    pub outside_coverage: bool,
    /// Empty when the area is too large or outside the LGB data.
    pub estimate: DownloadEstimate,
}

/// The preview of `area` with `buffer_m` around it; ALKIS data counts as not downloaded yet.
/// `open_sources_only`: the estimate leaves out the restricted sources (ADR 0292).
pub fn preview_area(
    area: &MapArea,
    buffer_m: f64,
    cache: &Cache,
    today: NaiveDate,
    open_sources_only: bool,
) -> AreaPreview {
    let bbox = area.region_bbox(buffer_m);
    // The size counts in the map's CRS, where the templates are built.
    let map_bbox = area.projected_bbox_in(map_crs(&bbox)).buffered(buffer_m);
    let check = check_map_area(area, buffer_m).and_then(|()| check_size(&map_bbox));
    let outside_coverage = matches!(check, Err(ProjectError::OutsideCoverage));
    let too_large = matches!(check, Err(ProjectError::AreaTooLarge { .. }));
    let usable = check.is_ok();
    let (tiles, km) = if usable {
        area_tiles(&bbox)
    } else {
        (Vec::new(), 1)
    };
    let outlines = tiles
        .iter()
        .filter_map(|tile| {
            let b = tile.bounds_km(km);
            let corner = |easting, northing| {
                bbox.frame()
                    .crs()
                    .inverse(ProjectedPoint { easting, northing })
            };
            Some(TileOutline {
                name: tile.name(),
                corners: [
                    corner(b.min_e, b.min_n)?,
                    corner(b.max_e, b.min_n)?,
                    corner(b.max_e, b.max_n)?,
                    corner(b.min_e, b.max_n)?,
                ],
            })
        })
        .collect();
    let estimate = if !usable {
        DownloadEstimate {
            tiles: Vec::new(),
            items: Vec::new(),
            total_megabytes: 0.0,
            in_place: Vec::new(),
        }
    } else {
        let mut estimate = estimate_area(&bbox, &map_bbox, cache, today, false, true);
        if open_sources_only {
            leave_out_restricted(&mut estimate, &bbox);
        }
        estimate
    };
    AreaPreview {
        tiles: outlines,
        width_m: map_bbox.width(),
        height_m: map_bbox.height(),
        too_large,
        outside_coverage,
        estimate,
    }
}

/// Counts the download of the photo model in `estimate` when the cache has none (#674).
pub fn add_photo_model(estimate: &mut DownloadEstimate, cache: &Cache) {
    if let Some(item) = crate::sources::photo_model::estimate_item(cache) {
        estimate.total_megabytes += item.megabytes;
        estimate.items.push(item);
    }
}

/// What a layer is for the mapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerRole {
    /// The OOM map itself.
    Map,
    /// Candidate objects to check and copy (template map).
    Candidates,
    /// A raster template behind the map, or the paper frames.
    Template,
}

/// One layer of a project.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: &'static str,
    pub file: String,
    pub role: LayerRole,
    pub ready: bool,
    /// The command that makes the file.
    pub made_by: &'static str,
    pub description: &'static str,
}

/// The steps that make the layers, for CLI and MCP users.
const EXPORT_STEP: &str = "freemapper export or run (MCP: start_pipeline)";
const DERIVE_STEP: &str = "freemapper derive or run (MCP: start_pipeline)";
/// The K5 template is downloaded by `fetch`, not derived.
const FETCH_STEP: &str = "freemapper fetch or run (MCP: start_pipeline); Berlin only";

/// Raster templates that have previews.
const RASTER_LAYERS: [(&str, &str, &str); 6] = [
    (
        "orthophoto",
        ORTHOPHOTO_RELPATH,
        "aerial photo (DOP20), the base for drawing",
    ),
    (
        "hillshade",
        HILLSHADE_RELPATH,
        "shaded relief of the terrain model",
    ),
    (
        "slope",
        SLOPE_RELPATH,
        "slope of the terrain: banks and ramps",
    ),
    (
        "relief",
        RELIEF_RELPATH,
        "local relief: banks, knolls, hollows and ditches",
    ),
    (
        "ndsm",
        NDSM_RELPATH,
        "height above ground: hedges, walls, trees, playground equipment",
    ),
    (
        "k5",
        K5_RELPATH,
        "Berlin map 1:5000 (K5), to draw on or compare with",
    ),
];

/// Whether the K5 template belongs to the project in `dir`: its area touches the region of the
/// adapter that has the template (Berlin, the only state that publishes it), or the folder has
/// the file. A folder without a readable project file lists it, as before.
fn has_k5(dir: &Path) -> bool {
    if dir.join(K5_RELPATH).exists() {
        return true;
    }
    ProjectFile::load(dir)
        .and_then(|project| project.region_bbox())
        .map_or(true, |bbox| {
            freemapper_adapter_api::geometry::regions_for_in(registry(), &bbox)
                .iter()
                .flat_map(|adapter| adapter.templates())
                .any(|template| template.info().key == crate::project::K5_TEMPLATE)
        })
}

/// The name of a candidate layer in the layer list: `candidates-<layer>`, the stem of its file.
fn candidate_layer_name(layer: CandidateLayer) -> &'static str {
    layer
        .relpath()
        .trim_start_matches("templates/")
        .trim_end_matches(".omap")
}

pub fn list_layers(dir: &Path) -> Vec<Layer> {
    let map = map_path(dir);
    let mut layers = vec![Layer {
        name: "map",
        file: map.display().to_string(),
        role: LayerRole::Map,
        ready: map.exists(),
        made_by: EXPORT_STEP,
        description: "the OOM map: buildings and peripheral information",
    }];
    // The candidate layers, each a template map of its own (ADR 0156).
    layers.extend(CandidateLayer::ALL.iter().map(|layer| Layer {
        name: candidate_layer_name(*layer),
        file: dir.join(layer.relpath()).display().to_string(),
        role: LayerRole::Candidates,
        ready: dir.join(layer.relpath()).exists(),
        made_by: EXPORT_STEP,
        description: layer.description(),
    }));
    // The areas of the photo model, only while the export keeps their file.
    let photo = dir.join(crate::project::PHOTO_LAYER_RELPATH);
    if photo.exists() {
        layers.push(Layer {
            name: "photo",
            file: photo.display().to_string(),
            role: LayerRole::Candidates,
            ready: true,
            made_by: EXPORT_STEP,
            description: "candidates to check: vegetation estimated from the orthophoto with a model",
        });
    }
    // The paper frames of the area page, only while the export keeps their file.
    let paper_frame = dir.join(crate::project::PAPER_FRAME_RELPATH);
    if paper_frame.exists() {
        layers.push(Layer {
            name: "paper-frame",
            file: paper_frame.display().to_string(),
            role: LayerRole::Template,
            ready: true,
            made_by: EXPORT_STEP,
            description: "paper frames of the area page, a template to switch on in OOM",
        });
    }
    let k5 = has_k5(dir);
    for (name, relpath, description) in RASTER_LAYERS {
        if name == "k5" && !k5 {
            continue;
        }
        layers.push(Layer {
            name,
            file: dir.join(relpath).display().to_string(),
            role: LayerRole::Template,
            ready: dir.join(relpath).exists(),
            made_by: if name == "k5" {
                FETCH_STEP
            } else {
                DERIVE_STEP
            },
            description,
        });
    }
    layers
}

/// A PNG of a layer, its longest side at most `max_px`: of `map` the image of the map objects
/// that the last export wrote next to the map (ADR 0108), of the others the raster template.
pub fn preview_png(dir: &Path, layer: &str, max_px: u32) -> Result<Vec<u8>, ProjectError> {
    if layer == "map" {
        ProjectFile::load(dir)?;
        let Some(webp) = crate::project::read_map_preview(dir) else {
            return Err(ProjectError::Layer(note!(
                "error-layer-not-made",
                layer = layer,
                step = "export"
            )));
        };
        let image = image::load_from_memory(&webp).map_err(|e| {
            ProjectError::Layer(note!(
                "error-layer-file",
                path = crate::project::map_preview_path(dir).display().to_string(),
                detail = e.to_string()
            ))
        })?;
        return small_png(&image, max_px);
    }
    let Some((_, relpath, _)) = RASTER_LAYERS.iter().find(|(name, _, _)| *name == layer) else {
        let names: Vec<&str> = std::iter::once("map")
            .chain(RASTER_LAYERS.iter().map(|(name, _, _)| *name))
            .collect();
        return Err(ProjectError::Layer(note!(
            "error-layer-no-preview",
            layer = format!("{layer:?}"),
            names = names.join(", ")
        )));
    };
    let project = ProjectFile::load(dir)?;
    let path = dir.join(relpath);
    if !path.exists() {
        let no_dsm = !project.tiles.iter().any(|r| r.product == Product::ImageDsm);
        if layer == "ndsm" && !project.tiles.is_empty() && project.ndsm_tiles.is_empty() && no_dsm {
            return Err(ProjectError::Layer(note!("error-layer-no-ndsm-published")));
        }
        // The catalogs word the step; in English as `FETCH_STEP` and `DERIVE_STEP` do.
        let step = if layer == "k5" { "fetch" } else { "derive" };
        return Err(ProjectError::Layer(note!(
            "error-layer-not-made",
            layer = layer,
            step = step
        )));
    }
    let image = crate::derive::orthophoto::open_large_image(&path).map_err(|e| {
        ProjectError::Layer(note!(
            "error-layer-file",
            path = path.display().to_string(),
            detail = e
        ))
    })?;
    small_png(&image, max_px)
}

/// `image` as a PNG, its longest side at most `max_px`.
fn small_png(image: &image::DynamicImage, max_px: u32) -> Result<Vec<u8>, ProjectError> {
    let small = image.thumbnail(max_px, max_px);
    let mut png = std::io::Cursor::new(Vec::new());
    small
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| ProjectError::Layer(note!("error-layer-detail", detail = e.to_string())))?;
    Ok(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;

    /// The item of Berlin's K5 template, as its adapter words it.
    const BERLIN_K5_ITEM: &str = "Berlin K5 map (1:5000) template";
    /// The item of Berlin's set of extra layers, as its adapter words it.
    const BERLIN_LAYERS_ITEM: &str =
        "Berlin ALKIS structures, tree cadastre, street survey and point layers";
    use crate::fetch::test_support::{MapFetcher, serve_synthetic_ndsm, serve_synthetic_tile};
    use crate::fetch::{Cache, FetchMode};
    use crate::project::{MapKind, derive_project, fetch_project, init_project};
    #[allow(unused_imports)]
    use crate::sources::region::ids::{IdFacts as _, regions};
    use crate::sources::region::{raster_region, tile_touches};
    use crate::tiles::TileId;
    use crate::tiles::tiles_covering;
    use chrono::NaiveDate;
    use freemapper_adapters_de::states::estimate::{
        BDOM_TILE_MB, GEOSN_DGM1_TILE_MB, lgb_items, zone_32_tiles,
    };

    fn school_project(dir: &Path) {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/clara-zetkin-schule.geojson"
        ))
        .unwrap();
        let area = crate::area::MapArea::from_geojson(&text).unwrap();
        let date = "2026-11-07".parse().unwrap();
        init_project(dir, &area, MapKind::Schoolyard, None, false, date, None).unwrap();
    }

    fn fetched(dir: &Path, cache: &Cache) {
        let fetcher = MapFetcher::default();
        let tile = TileId::parse("33421-5821").unwrap();
        serve_synthetic_tile(&fetcher, tile, "2026-01-26");
        serve_synthetic_ndsm(&fetcher, tile);
        fetch_project(dir, &fetcher, cache, FetchMode::Online, &mut |_| {}).unwrap();
    }

    fn today() -> NaiveDate {
        "2026-11-07".parse().unwrap()
    }

    fn fixture_area(name: &str) -> crate::area::MapArea {
        let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        crate::area::MapArea::from_geojson(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn square(lon: f64, lat: f64, size: f64) -> crate::area::MapArea {
        crate::area::MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[[{lon},{lat}],[{},{lat}],[{},{}],[{lon},{}],[{lon},{lat}]]]}}"#,
            lon + size,
            lon + size,
            lat + size,
            lat + size
        ))
        .unwrap()
    }

    /// ADR 0292: what a project of open sources only does not download is not estimated.
    #[test]
    fn an_estimate_of_open_sources_leaves_out_the_restricted_downloads() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let of = |area: &crate::area::MapArea, only: bool| {
            preview_area(area, 20.0, &cache, today(), only).estimate
        };
        let stockholm = square(18.070, 59.323, 0.002);
        let what = |estimate: &DownloadEstimate| -> Vec<String> {
            estimate.items.iter().map(|i| i.what.clone()).collect()
        };
        let (all, open) = (of(&stockholm, false), of(&stockholm, true));
        assert!(what(&all).contains(&"Lantmäteriet orthophoto".to_string()));
        assert!(what(&all).contains(&"Lantmäteriet buildings and land use".to_string()));
        assert!(!what(&open).contains(&"Lantmäteriet orthophoto".to_string()));
        assert!(what(&open).contains(&"Lantmäteriet land use".to_string()));
        assert_eq!(open.items.len(), all.items.len() - 1);
        let sum: f64 = open.items.iter().map(|i| i.megabytes).sum();
        assert!((open.total_megabytes - sum).abs() < 1e-9, "{open:?}");
        assert!(open.total_megabytes < all.total_megabytes);
        // A region without such a source is estimated alike.
        let dresden = square(13.818, 51.043, 0.002);
        assert_eq!(of(&dresden, true), of(&dresden, false));
    }

    #[test]
    fn saxony_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let dresden = square(13.818, 51.043, 0.002);
        let preview = preview_area(&dresden, 20.0, &cache, today(), false);
        let what: Vec<&str> = preview
            .estimate
            .items
            .iter()
            .map(|i| i.what.as_str())
            .collect();
        assert!(
            what.contains(&"terrain model (GeoSN DGM1) tile 33416-5654"),
            "{what:?}"
        );
        assert!(
            what.contains(&"surface model (GeoSN DOM1) tile 33416-5654"),
            "{what:?}"
        );
        assert!(what.contains(&"orthophoto (GeoSN WMS)"), "{what:?}");
        assert!(
            what.contains(&"OSM extract Saxony (shared by all projects)"),
            "{what:?}"
        );
        assert!(
            !what
                .iter()
                .any(|w| w.contains("DOP20") || w.contains("Brandenburg")),
            "{what:?}"
        );
        let dgm = preview
            .estimate
            .items
            .iter()
            .find(|i| i.what.contains("DGM1"))
            .unwrap();
        assert_eq!(dgm.megabytes, GEOSN_DGM1_TILE_MB);
        // The outline is the 2 km tile.
        let corners = &preview.tiles[0].corners;
        let sw = crate::crs::utm33_forward(corners[0]);
        let ne = crate::crs::utm33_forward(corners[2]);
        assert!(
            (ne.easting - sw.easting - 2000.0).abs() < 1.0,
            "{sw:?} {ne:?}"
        );
    }

    #[test]
    fn saxony_anhalt_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Latina, Halle.
        let halle = square(11.9716, 51.4783, 0.002);
        let preview = preview_area(&halle, 20.0, &cache, today(), false);
        assert!(!preview.outside_coverage);
        let what: Vec<&str> = preview
            .estimate
            .items
            .iter()
            .map(|i| i.what.as_str())
            .collect();
        assert!(what.contains(&"orthophoto (LVermGeo WMS)"), "{what:?}");
        assert!(what.contains(&"terrain model (LVermGeo DGM1)"), "{what:?}");
        assert!(what.contains(&"surface model (LVermGeo DOM1)"), "{what:?}");
        assert!(
            what.contains(&"OSM extract Saxony-Anhalt (shared by all projects)"),
            "{what:?}"
        );
        assert!(preview.tiles.is_empty(), "no data tiles in Saxony-Anhalt");
    }

    #[test]
    fn preview_checks_the_size_in_the_map_crs() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // 3950 m along the zone-33 axes at Halle: with its buffer it fits in 25833, not in 25832.
        let corner = |de: f64, dn: f64| {
            let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
                easting: 289_795.0 + de,
                northing: 5_707_067.0 + dn,
            })
            .unwrap();
            format!("[{},{}]", p.lon, p.lat)
        };
        let h = 1975.0;
        let ring = [
            corner(-h, -h),
            corner(h, -h),
            corner(h, h),
            corner(-h, h),
            corner(-h, -h),
        ];
        let area = crate::area::MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[{}]]}}"#,
            ring.join(",")
        ))
        .unwrap();
        assert!(area.projected_bbox().buffered(20.0).width() <= crate::project::MAX_AREA_SIDE_M);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        assert!(
            preview.too_large,
            "{} × {}",
            preview.width_m, preview.height_m
        );
        let max = crate::project::MAX_AREA_SIDE_M;
        assert!(preview.width_m > max || preview.height_m > max);
    }

    #[test]
    fn hamburg_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let eppendorf = square(9.9820, 53.5880, 0.002);
        let preview = preview_area(&eppendorf, 20.0, &cache, today(), false);
        let what: Vec<&str> = preview
            .estimate
            .items
            .iter()
            .map(|i| i.what.as_str())
            .collect();
        assert!(what.contains(&"orthophoto (LGV WMS)"), "{what:?}");
        assert!(what.contains(&"terrain model (LGV DGM1 2022)"), "{what:?}");
        assert!(what.contains(&"surface model (LGV bDOM 2022)"), "{what:?}");
        assert!(
            what.contains(&"OSM extract Hamburg (shared by all projects)"),
            "{what:?}"
        );
    }

    #[test]
    fn hessen_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Lessing-Gymnasium in Frankfurt, 25833 E 47838 N 5571740.
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 47_838.0,
            northing: 5_571_740.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let items = &preview.estimate.items;
        let find = |what: &str| {
            items
                .iter()
                .find(|i| i.what == what)
                .unwrap_or_else(|| panic!("{what} in {items:?}"))
        };
        // The estimate counts in the region CRS (25833).
        let bbox = area.projected_bbox().buffered(20.0);
        let km2 = bbox.width() * bbox.height() / 1e6;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(find("orthophoto (HVBG WMS)").megabytes, km2 * 8.0));
        // The Downloadcenter is read in whole 1 km tiles, however small the area: the 200 m
        // school yard lies in one.
        assert!(near(find("terrain model (HVBG DGM1)").megabytes, 2.1));
        assert!(near(find("surface model (HVBG DOM1)").megabytes, 3.0));
        assert!(near(find("tile metadata list (HVBG)").megabytes, 1.0));
        assert!(near(
            find("OSM extract Hesse (shared by all projects)").megabytes,
            348.0
        ));
        assert!(
            items
                .iter()
                .filter(|i| i.what.contains("HVBG"))
                .all(|i| !i.cached)
        );
    }

    #[test]
    fn hvbg_estimate_counts_tiles_and_skips_cached_ones() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 47_838.0,
            northing: 5_571_740.0,
        })
        .unwrap();
        // About 2 km wide: crosses at least one tile edge.
        let area = square(p.lon, p.lat, 0.012);
        let bbox = area.projected_bbox().buffered(20.0);
        let tiles = zone_32_tiles(&bbox);
        assert!(tiles.len() >= 2, "{tiles:?}");
        let n = tiles.len() as f64;
        let item = |what: &str, cache: &Cache| {
            let preview = preview_area(&area, 20.0, cache, today(), false);
            preview
                .estimate
                .items
                .iter()
                .find(|i| i.what == what)
                .unwrap()
                .clone()
        };
        let dgm1 = item("terrain model (HVBG DGM1)", &cache);
        assert!((dgm1.megabytes - 2.1 * n).abs() < 1e-9 && !dgm1.cached);
        // One tile of the DGM1 already in the cache.
        let dir = cache.provider_dir("hvbg").join("dgm1");
        std::fs::create_dir_all(&dir).unwrap();
        let t = tiles[0];
        std::fs::write(
            dir.join(format!("32_{:03}_{:04}.tif", t.east_km, t.north_km)),
            b"x",
        )
        .unwrap();
        let dgm1 = item("terrain model (HVBG DGM1)", &cache);
        assert!((dgm1.megabytes - 2.1 * (n - 1.0)).abs() < 1e-9 && !dgm1.cached);
        let dom1 = item("surface model (HVBG DOM1)", &cache);
        assert!((dom1.megabytes - 3.0 * n).abs() < 1e-9);
    }

    /// A square map area (0.002 degrees) whose corner is at EPSG:25832 `easting`/`northing`.
    fn utm32_area(easting: f64, northing: f64) -> crate::area::MapArea {
        let p = crate::crs::Crs::Utm32
            .inverse(crate::crs::ProjectedPoint { easting, northing })
            .unwrap();
        square(p.lon, p.lat, 0.002)
    }

    fn find_item<'a>(items: &'a [EstimateItem], what: &str) -> &'a EstimateItem {
        items
            .iter()
            .find(|i| i.what == what)
            .unwrap_or_else(|| panic!("{what} in {items:?}"))
    }

    #[test]
    fn nrw_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // Hildegard-von-Bingen-Gymnasium, Köln: inside the tile 354/5642.
        let area = utm32_area(354_600.0, 5_642_550.0);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let items = &preview.estimate.items;
        let bbox = area.projected_bbox().buffered(20.0);
        let km2 = bbox.width() * bbox.height() / 1e6;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(
            find_item(items, "orthophoto (Geobasis NRW WMS)").megabytes,
            km2 * 8.0
        ));
        // Whole 1 km tiles, however small the area: the school yard lies in one.
        let dgm1 = find_item(items, "terrain model (Geobasis NRW DGM1)");
        assert!(near(dgm1.megabytes, 2.2) && !dgm1.cached, "{dgm1:?}");
        let dom1 = find_item(items, "surface model (Geobasis NRW DOM1)");
        assert!(near(dom1.megabytes, 3.0) && !dom1.cached, "{dom1:?}");
        assert!(near(
            find_item(
                items,
                "OSM extract North Rhine-Westphalia, Köln (shared by all projects)"
            )
            .megabytes,
            225.2
        ));
        assert!(preview.estimate.tiles.is_empty());
        assert!(!items.iter().any(|i| i.what.contains("LGB")));
    }

    #[test]
    fn nrw_estimate_in_the_west_with_negative_eastings() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // Aachen cathedral: 25833 E -128141, so far west that the eastings are negative.
        let c = crate::crs::Crs::Utm32
            .reproject(
                crate::crs::Crs::Utm33,
                crate::crs::ProjectedPoint {
                    easting: -128_141.0,
                    northing: 5_662_838.0,
                },
            )
            .unwrap();
        let area = utm32_area(c.easting, c.northing);
        assert!(area.projected_bbox().min_e < 0.0);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        assert!(
            !preview.too_large && !preview.outside_coverage,
            "{preview:?}"
        );
        let items = &preview.estimate.items;
        assert!(find_item(items, "terrain model (Geobasis NRW DGM1)").megabytes >= 2.2);
        assert!(find_item(items, "surface model (Geobasis NRW DOM1)").megabytes >= 3.0);
        assert!(
            items
                .iter()
                .any(|i| i.what.starts_with("OSM extract North Rhine-Westphalia")),
            "{items:?}"
        );
    }

    #[test]
    fn nrw_estimate_on_a_district_border_lists_both_extracts() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // Köln-Worringen on the Köln / Düsseldorf district border, 25833 E -70550 / N 5689830.
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: -70_550.0,
            northing: 5_689_830.0,
        })
        .unwrap();
        let area = square(p.lon - 0.006, p.lat - 0.004, 0.012);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let items = &preview.estimate.items;
        for (label, megabytes) in [("Köln", 225.2), ("Düsseldorf", 217.2)] {
            let what =
                format!("OSM extract North Rhine-Westphalia, {label} (shared by all projects)");
            let item = find_item(items, &what);
            assert!(
                (item.megabytes - megabytes).abs() < 1e-9 && !item.cached,
                "{item:?}"
            );
        }
        assert_eq!(
            items
                .iter()
                .filter(|i| i.what.starts_with("OSM extract"))
                .count(),
            2
        );
    }

    #[test]
    fn nrw_estimate_counts_tiles_and_marks_cached_ones() {
        use freemapper_adapters_de::geobasis_nrw::{Model, cached_tiles};
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // Two tiles side by side: the tile border 355 km east lies inside the area.
        let area = utm32_area(354_900.0, 5_642_400.0);
        let item = |what: &str, cache: &Cache| {
            let preview = preview_area(&area, 20.0, cache, today(), false);
            find_item(&preview.estimate.items, what).clone()
        };
        let before = item("terrain model (Geobasis NRW DGM1)", &cache);
        assert!(before.megabytes > 2.2 * 1.9 && !before.cached, "{before:?}");
        // Both tiles of the DGM1 in the cache, under the names the kept list gives.
        let tiles = [(354, 5642), (355, 5642)];
        let names: Vec<(String, &str)> = tiles
            .iter()
            .map(|(e, n)| (format!("dgm1_32_{e}_{n}_1_nw_2022"), "2022-02-12"))
            .collect();
        let dir = cache.provider_dir("geobasis_nrw");
        std::fs::create_dir_all(dir.join("meta")).unwrap();
        std::fs::create_dir_all(dir.join("dgm1")).unwrap();
        std::fs::write(
            dir.join("meta/dgm1_2026-10-26.zip"),
            crate::fetch::test_support::nrw_meta_zip("dgm1_nw.csv", "2026-10-26", &names),
        )
        .unwrap();
        let grid = |e: u32, n: u32| crate::raster::GridSpec {
            west: f64::from(e) * 1000.0,
            north: f64::from(n + 1) * 1000.0,
            pixel_size: 1.0,
            width: 1000,
            height: 1000,
        };
        let (e, n) = tiles[0];
        std::fs::write(
            dir.join(format!("dgm1/dgm1_32_{e}_{n}_1_nw_2022.tif")),
            crate::fetch::test_support::geotiff(&grid(e, n), &vec![1.0; 1_000_000]),
        )
        .unwrap();
        assert_eq!(
            cached_tiles(&cache, Model::Dgm1, &[]).len(),
            0,
            "only the asked tiles count"
        );
        let asked: Vec<TileId> = tiles
            .iter()
            .map(|&(east_km, north_km)| TileId { east_km, north_km })
            .collect();
        assert_eq!(cached_tiles(&cache, Model::Dgm1, &asked).len(), 1);
        let one_open = item("terrain model (Geobasis NRW DGM1)", &cache);
        assert!(
            (one_open.megabytes - 2.2).abs() < 1e-9 && !one_open.cached,
            "{one_open:?}"
        );
        let (e, n) = tiles[1];
        std::fs::write(
            dir.join(format!("dgm1/dgm1_32_{e}_{n}_1_nw_2022.tif")),
            crate::fetch::test_support::geotiff(&grid(e, n), &vec![1.0; 1_000_000]),
        )
        .unwrap();
        let none_open = item("terrain model (Geobasis NRW DGM1)", &cache);
        assert!(
            none_open.megabytes == 0.0 && none_open.cached,
            "{none_open:?}"
        );
        // The DOM1 is still open.
        assert!(!item("surface model (Geobasis NRW DOM1)", &cache).cached);
    }

    #[test]
    fn nrw_estimate_does_not_list_a_tile_the_server_lacks_as_a_download() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let area = utm32_area(354_900.0, 5_642_400.0);
        let dir = cache.provider_dir("geobasis_nrw");
        std::fs::create_dir_all(dir.join("meta")).unwrap();
        std::fs::create_dir_all(dir.join("dgm1")).unwrap();
        let names: Vec<(String, &str)> = [354, 355]
            .iter()
            .map(|e| (format!("dgm1_32_{e}_5642_1_nw_2022"), "2022-02-12"))
            .collect();
        std::fs::write(
            dir.join("meta/dgm1_2026-10-26.zip"),
            crate::fetch::test_support::nrw_meta_zip("dgm1_nw.csv", "2026-10-26", &names),
        )
        .unwrap();
        // Both tiles were listed, and the server answered 404 for both.
        for (name, _) in &names {
            std::fs::write(dir.join(format!("dgm1/{name}.missing")), b"").unwrap();
        }
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let item = find_item(&preview.estimate.items, "terrain model (Geobasis NRW DGM1)");
        assert!(item.megabytes == 0.0 && item.cached, "{item:?}");
    }

    /// 25832 E 565500 / N 5947100 as a map centre: Hamburg-Langenhorn, 600 m south of the border
    /// to Norderstedt.
    fn langenhorn_area(size: f64) -> crate::area::MapArea {
        let p = crate::crs::Crs::Utm33
            .reproject(
                crate::crs::Crs::Utm32,
                crate::crs::ProjectedPoint {
                    easting: 565_500.0,
                    northing: 5_947_100.0,
                },
            )
            .unwrap();
        let p = crate::crs::utm33_inverse(p).unwrap();
        square(p.lon, p.lat, size)
    }

    #[test]
    fn rp_estimate() {
        use crate::fetch::test_support::rp_tile_list;
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Görres-Gymnasium, Koblenz: inside the tile 400/5579, with negative 25833 eastings.
        let area = utm32_area(400_300.0, 5_579_500.0);
        assert!(area.projected_bbox().max_e < 0.0);
        let item = |cache: &Cache| {
            let preview = preview_area(&area, 20.0, cache, today(), false);
            assert!(
                !preview.too_large && !preview.outside_coverage,
                "{preview:?}"
            );
            assert!(preview.estimate.tiles.is_empty());
            preview.estimate.items
        };
        let items = item(&cache);
        let bbox = area.projected_bbox().buffered(20.0);
        let km2 = bbox.width() * bbox.height() / 1e6;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(
            find_item(&items, "orthophoto (LVermGeo RP WMS)").megabytes,
            km2 * 8.0
        ));
        // Whole 1 km tiles, however small the area: the school yard lies in one.
        let dgm1 = find_item(&items, "terrain model (LVermGeo RP DGM1)");
        assert!(near(dgm1.megabytes, 1.5) && !dgm1.cached, "{dgm1:?}");
        let dom1 = find_item(&items, "surface model (LVermGeo RP DOM1)");
        assert!(near(dom1.megabytes, 3.0) && !dom1.cached, "{dom1:?}");
        assert!(near(
            find_item(
                &items,
                "OSM extract Rhineland-Palatinate (shared by all projects)"
            )
            .megabytes,
            275.0
        ));
        assert!(
            !items.iter().any(|i| i.what.contains("Metalink")),
            "{items:?}"
        );
        assert!(!items.iter().any(|i| i.what.contains("LGB")));

        // The DGM1 tile in the cache, under the name its year gives.
        let dir = cache.provider_dir("lvermgeo_rp");
        std::fs::create_dir_all(dir.join("dgm1")).unwrap();
        std::fs::write(dir.join("dgm1/dgm1_32_400_5579_1_rp_2024.tif"), b"II*\0").unwrap();
        let items = item(&cache);
        let dgm1 = find_item(&items, "terrain model (LVermGeo RP DGM1)");
        assert!(dgm1.megabytes == 0.0 && dgm1.cached, "{dgm1:?}");
        assert!(!find_item(&items, "surface model (LVermGeo RP DOM1)").cached);

        // A kept tile list that gives the tile no year: the Metalink (11 MB a model) will name
        // its file, which is then downloaded.
        std::fs::create_dir_all(dir.join("tile_list")).unwrap();
        let tile = TileId {
            east_km: 400,
            north_km: 5579,
        };
        std::fs::write(
            freemapper_adapters_de::lvermgeo_rp::list_path(
                &dir,
                &area
                    .projected_bbox_in(crate::crs::Crs::Utm32)
                    .buffered(20.0),
            ),
            rp_tile_list(&[(tile, "", "")]),
        )
        .unwrap();
        let items = item(&cache);
        let metalink = find_item(&items, "Metalink of the surface model (LVermGeo RP DOM1)");
        assert!(
            near(metalink.megabytes, 11.0) && !metalink.cached,
            "{metalink:?}"
        );
        let dom1 = find_item(&items, "surface model (LVermGeo RP DOM1)");
        assert!(near(dom1.megabytes, 3.0) && !dom1.cached, "{dom1:?}");
        // A fresh kept DOM1 Metalink that names no file for it: nothing to download.
        std::fs::create_dir_all(dir.join("meta4")).unwrap();
        std::fs::write(
            dir.join("meta4/dom1_tif_07.meta4"),
            "<metalink xmlns=\"urn:ietf:params:xml:ns:metalink\"></metalink>\n",
        )
        .unwrap();
        let items = item(&cache);
        let dom1 = find_item(&items, "surface model (LVermGeo RP DOM1)");
        assert!(dom1.megabytes == 0.0 && dom1.cached, "{dom1:?}");
        assert!(
            !items
                .iter()
                .any(|i| i.what.contains("Metalink of the surface")),
            "{items:?}"
        );
    }

    #[test]
    fn rp_estimate_counts_the_tiles_the_kept_list_names() {
        use crate::fetch::test_support::rp_tile_list;
        use freemapper_adapters_de::lvermgeo_rp::list_path;
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // At the Hesse border in Mainz: the tile 447/5540 is 43 % RP, 448/5540 lies wholly in
        // Hesse (Wiesbaden). An area from E 446500 to 448100 covers 446 to 448.
        let at = |east_km, north_km| TileId { east_km, north_km };
        assert!(tile_touches(at(447, 5540), regions::RHEINLAND_PFALZ));
        assert!(!tile_touches(at(448, 5540), regions::RHEINLAND_PFALZ));
        let p = |easting, northing| {
            crate::crs::Crs::Utm32
                .inverse(crate::crs::ProjectedPoint { easting, northing })
                .unwrap()
        };
        let (sw, ne) = (p(446_500.0, 5_540_300.0), p(448_100.0, 5_540_700.0));
        let area = crate::area::MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#,
            w = sw.lon,
            s = sw.lat,
            e = ne.lon,
            n = ne.lat
        ))
        .unwrap();
        let region_bbox = area.projected_bbox().buffered(20.0);
        assert_eq!(
            raster_region(&RegionBox::utm33(region_bbox)),
            Some(regions::RHEINLAND_PFALZ),
            "the centre lies in RP"
        );
        let map_bbox = area
            .projected_bbox_in(crate::crs::Crs::Utm32)
            .buffered(20.0);
        let area_tiles = tiles_covering(&map_bbox);
        let dgm1 = |cache: &Cache| {
            let preview = preview_area(&area, 20.0, cache, today(), false);
            find_item(&preview.estimate.items, "terrain model (LVermGeo RP DGM1)").clone()
        };
        // Before a run: the tiles that touch the state.
        let touching = area_tiles
            .iter()
            .filter(|t| tile_touches(**t, regions::RHEINLAND_PFALZ))
            .count();
        assert!(touching < area_tiles.len(), "{area_tiles:?}");
        let before = dgm1(&cache);
        assert!(
            (before.megabytes - touching as f64 * 1.5).abs() < 1e-9,
            "{before:?}"
        );
        // The list kept for this area names every tile but 446/5540: those are what the run
        // downloads, the Hesse tile 448/5540 among them.
        let listed: Vec<(TileId, &str, &str)> = area_tiles
            .iter()
            .filter(|t| **t != at(446, 5540))
            .map(|t| (*t, "2024", "30.03.24, 06.04.24"))
            .collect();
        assert!(listed.iter().any(|(t, _, _)| *t == at(448, 5540)));
        let path = list_path(&cache.provider_dir("lvermgeo_rp"), &map_bbox);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, rp_tile_list(&listed)).unwrap();
        let after = dgm1(&cache);
        assert!(
            (after.megabytes - listed.len() as f64 * 1.5).abs() < 1e-9,
            "{after:?}"
        );
    }

    #[test]
    fn hamburg_estimate_counts_every_tile_touching_hamburg() {
        use freemapper_adapters_de::lgv::Model;
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let area = langenhorn_area(0.02);
        let all = zone_32_tiles(&area.projected_bbox().buffered(20.0));
        // 565/5948 lies mostly in Norderstedt but touches Hamburg (its centre is not in it);
        // 565/5949 is Schleswig-Holstein's only.
        let at = |east_km, north_km| TileId { east_km, north_km };
        assert!(
            all.contains(&at(565, 5948)) && all.contains(&at(565, 5949)),
            "{all:?}"
        );
        let touching = all
            .iter()
            .filter(|t| tile_touches(**t, regions::HAMBURG))
            .count();
        assert!(touching < all.len());
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let find = |what: &str| {
            preview
                .estimate
                .items
                .iter()
                .find(|i| i.what == what)
                .unwrap()
                .clone()
        };
        assert!((find(Model::Dgm1.label()).megabytes - 2.0 * touching as f64).abs() < 1e-9);
        assert!((find(Model::Bdom.label()).megabytes - 4.0 * touching as f64).abs() < 1e-9);
    }

    #[test]
    fn schleswig_holstein_estimate_counts_tiles_mostly_in_hamburg() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The area starts at 25832 E 567700 / N 5947700 (Norderstedt) and reaches 2 km north-east.
        let p = crate::crs::Crs::Utm33
            .reproject(
                crate::crs::Crs::Utm32,
                crate::crs::ProjectedPoint {
                    easting: 567_700.0,
                    northing: 5_947_700.0,
                },
            )
            .unwrap();
        let p = crate::crs::utm33_inverse(p).unwrap();
        let area = square(p.lon, p.lat, 0.02);
        let all = zone_32_tiles(&area.projected_bbox().buffered(20.0));
        let at = |east_km, north_km| TileId { east_km, north_km };
        // 568/5948 is mostly Hamburg's (its centre is not in Schleswig-Holstein) but touches it;
        // 567/5947 and 568/5947 do not.
        assert!(
            all.contains(&at(568, 5948)) && all.contains(&at(567, 5947)),
            "{all:?}"
        );
        let touching = all
            .iter()
            .filter(|t| crate::sources::region::tile_touches(**t, regions::SCHLESWIG_HOLSTEIN))
            .count();
        assert!(touching < all.len());
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let find = |prefix: &str| {
            preview
                .estimate
                .items
                .iter()
                .find(|i| i.what.starts_with(prefix))
                .unwrap()
                .clone()
        };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(find("terrain model").megabytes, 1.5 * touching as f64));
        assert!(near(
            find("surface model").megabytes,
            105.0 * touching as f64
        ));
    }

    #[test]
    fn schleswig_holstein_estimate_merges_all_kept_tile_lists() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 169_108.0,
            northing: 5_960_473.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let root = cache.provider_dir("lvermgeo_sh");
        std::fs::create_dir_all(root.join("overview")).unwrap();
        std::fs::create_dir_all(root.join("dgm1")).unwrap();
        let list = include_str!("../../../tests/fixtures/schleswig-holstein-overview-dgm1.json");
        let dgm1 = || {
            preview_area(&area, 20.0, &cache, today(), false)
                .estimate
                .items
                .into_iter()
                .find(|i| i.what == "terrain model (LVermGeo SH DGM1)")
                .unwrap()
        };
        let keep = |file: &str, text: &str| {
            std::fs::write(root.join("overview").join(file), text).unwrap();
            // The lists are ordered by modification time.
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        // The school tile 565/5949 is named only by the list of another project's area, and
        // its file is cached: the newest list (of other tiles) does not hide it.
        keep("dgm1_other.json", list);
        std::fs::write(
            root.join("dgm1").join("dgm1_32_565_5949_1_sh_2022.tif"),
            b"x",
        )
        .unwrap();
        keep(
            "dgm1_newest.json",
            &list
                .replace("565_5949", "570_5949")
                .replace("325655949", "325705949"),
        );
        assert!(dgm1().cached, "{:?}", dgm1());
        // An older list names an older vintage, the newer one the current: the newer wins, so
        // the cached old file does not count.
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let root = cache.provider_dir("lvermgeo_sh");
        std::fs::create_dir_all(root.join("overview")).unwrap();
        std::fs::create_dir_all(root.join("dgm1")).unwrap();
        let keep = |file: &str, text: &str| {
            std::fs::write(root.join("overview").join(file), text).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let dgm1 = || {
            preview_area(&area, 20.0, &cache, today(), false)
                .estimate
                .items
                .into_iter()
                .find(|i| i.what == "terrain model (LVermGeo SH DGM1)")
                .unwrap()
        };
        keep(
            "dgm1_before.json",
            &list.replace("565_5949_1_sh_2022", "565_5949_1_sh_2019"),
        );
        keep("dgm1_after.json", list);
        std::fs::write(
            root.join("dgm1").join("dgm1_32_565_5949_1_sh_2019.tif"),
            b"x",
        )
        .unwrap();
        assert!(!dgm1().cached && dgm1().megabytes == 1.5, "{:?}", dgm1());
        std::fs::write(
            root.join("dgm1").join("dgm1_32_565_5949_1_sh_2022.tif"),
            b"x",
        )
        .unwrap();
        assert!(dgm1().cached, "{:?}", dgm1());
    }

    #[test]
    fn schleswig_holstein_estimate_needs_the_current_vintage_of_a_cached_tile() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 169_108.0,
            northing: 5_960_473.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let tiles = zone_32_tiles(&area.projected_bbox().buffered(20.0));
        assert_eq!(tiles.len(), 1, "{tiles:?}");
        let t = tiles[0];
        let root = cache.provider_dir("lvermgeo_sh");
        // The tile list kept from the last online run names the current files (2022).
        let name = format!("dgm1_32_{:03}_{:04}_1_sh_2022", t.east_km, t.north_km);
        let list = include_str!("../../../tests/fixtures/schleswig-holstein-overview-dgm1.json");
        assert!(list.contains(&name), "{name}");
        std::fs::create_dir_all(root.join("overview")).unwrap();
        std::fs::write(root.join("overview").join("dgm1_1_2_3_4.json"), list).unwrap();
        std::fs::create_dir_all(root.join("dgm1")).unwrap();
        // Only an older vintage is cached: the tile is downloaded again.
        std::fs::write(
            root.join("dgm1").join(format!(
                "dgm1_32_{:03}_{:04}_1_sh_2019.tif",
                t.east_km, t.north_km
            )),
            b"x",
        )
        .unwrap();
        let dgm1 = |cache: &Cache| {
            preview_area(&area, 20.0, cache, today(), false)
                .estimate
                .items
                .into_iter()
                .find(|i| i.what == "terrain model (LVermGeo SH DGM1)")
                .unwrap()
        };
        assert!(!dgm1(&cache).cached && dgm1(&cache).megabytes == 1.5);
        std::fs::write(root.join("dgm1").join(format!("{name}.tif")), b"x").unwrap();
        assert!(dgm1(&cache).cached);
    }

    #[test]
    fn ni_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Kaiser-Wilhelm- und Ratsgymnasium, Hannover (25832 E 551900 / N 5803300).
        let area = utm32_area(551_800.0, 5_803_200.0);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        assert!(
            !preview.too_large && !preview.outside_coverage,
            "{preview:?}"
        );
        let items = &preview.estimate.items;
        let bbox = area.projected_bbox().buffered(20.0);
        let km2 = bbox.width() * bbox.height() / 1e6;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        // Everything comes from WMS and WCS requests for the area itself: nothing is cached.
        for (what, mb_per_km2) in [
            ("orthophoto (LGLN WMS)", 8.0),
            ("terrain model (LGLN DGM1)", 4.0),
            ("surface model (LGLN DOM1)", 4.0),
        ] {
            let item = find_item(items, what);
            assert!(
                near(item.megabytes, km2 * mb_per_km2) && !item.cached,
                "{item:?}"
            );
        }
        assert!(near(
            find_item(items, "OSM extract Lower Saxony (shared by all projects)").megabytes,
            510.0
        ));
        assert!(preview.estimate.tiles.is_empty());
        assert!(!items.iter().any(|i| i.what.contains("LGB")), "{items:?}");
        // A large area is estimated by its size, too (four 2 km GetCoverages per model).
        let p = |e: f64, n: f64| {
            crate::crs::Crs::Utm32
                .inverse(crate::crs::ProjectedPoint {
                    easting: e,
                    northing: n,
                })
                .unwrap()
        };
        let (sw, ne) = (p(550_000.0, 5_801_000.0), p(553_500.0, 5_804_500.0));
        let large = crate::area::MapArea::from_geojson(&format!(
            r#"{{"type":"Polygon","coordinates":[[[{w},{s}],[{e},{s}],[{e},{n}],[{w},{n}],[{w},{s}]]]}}"#,
            w = sw.lon,
            s = sw.lat,
            e = ne.lon,
            n = ne.lat
        ))
        .unwrap();
        let preview = preview_area(&large, 20.0, &cache, today(), false);
        assert!(!preview.too_large, "{preview:?}");
        let bbox = large.projected_bbox().buffered(20.0);
        let km2 = bbox.width() * bbox.height() / 1e6;
        assert!(km2 > 12.0, "{km2}");
        let dgm1 = find_item(&preview.estimate.items, "terrain model (LGLN DGM1)");
        assert!(near(dgm1.megabytes, km2 * 4.0), "{dgm1:?}");
    }

    #[test]
    fn mv_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Innerstaedtisches Gymnasium in Rostock, 25833 E 312157 N 5996317.
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 312_157.0,
            northing: 5_996_317.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let items = &preview.estimate.items;
        let find = |what: &str| {
            items
                .iter()
                .find(|i| i.what == what)
                .unwrap_or_else(|| panic!("{what} in {items:?}"))
        };
        let bbox = area.projected_bbox().buffered(20.0);
        let km2 = bbox.width() * bbox.height() / 1e6;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(near(find("orthophoto (LAiV M-V WCS)").megabytes, km2 * 8.0));
        assert!(near(
            find("terrain model (LAiV M-V DGM1)").megabytes,
            km2 * 4.0
        ));
        assert!(near(
            find("surface model (LAiV M-V DOM1)").megabytes,
            km2 * 4.0
        ));
        assert!(near(
            find("OSM extract Mecklenburg-Vorpommern (shared by all projects)").megabytes,
            128.8
        ));
        assert!(
            items
                .iter()
                .filter(|i| i.what.contains("LAiV M-V"))
                .all(|i| !i.cached)
        );
    }

    #[test]
    fn schleswig_holstein_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Coppernicus-Gymnasium in Norderstedt, 25833 E 169108 N 5960473.
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 169_108.0,
            northing: 5_960_473.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let items = &preview.estimate.items;
        let find = |what: &str| {
            items
                .iter()
                .find(|i| i.what == what)
                .unwrap_or_else(|| panic!("{what} in {items:?}"))
        };
        let bbox = area.projected_bbox().buffered(20.0);
        let km2 = bbox.width() * bbox.height() / 1e6;
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let tiles = zone_32_tiles(&bbox).len() as f64;
        assert!(near(
            find("orthophoto (LVermGeo SH WMS)").megabytes,
            km2 * 8.0
        ));
        assert!(near(
            find("terrain model (LVermGeo SH DGM1)").megabytes,
            1.5 * tiles
        ));
        let bdom = find("surface model (LVermGeo SH bDOM, full-tile download)");
        assert!(near(bdom.megabytes, 105.0 * tiles), "{bdom:?}");
        assert!(near(
            find("OSM extract Schleswig-Holstein (shared by all projects)").megabytes,
            159.0
        ));
        assert!(
            items
                .iter()
                .filter(|i| i.what.contains("LVermGeo SH"))
                .all(|i| !i.cached)
        );
        // The school lies in one tile (565/5949); its current files are in the cache.
        assert_eq!(zone_32_tiles(&bbox).len(), 1);
        let root = cache.provider_dir("lvermgeo_sh");
        std::fs::create_dir_all(root.join("overview")).unwrap();
        for (folder, list, file) in [
            (
                "dgm1",
                include_str!("../../../tests/fixtures/schleswig-holstein-overview-dgm1.json"),
                "dgm1_32_565_5949_1_sh_2022.tif",
            ),
            (
                "bdom",
                include_str!("../../../tests/fixtures/schleswig-holstein-overview-bdom.json"),
                "bdom20nc_32_565_5949_1_sh_2023_1m.tif",
            ),
        ] {
            std::fs::write(
                root.join("overview").join(format!("{folder}_1_2_3_4.json")),
                list,
            )
            .unwrap();
            std::fs::create_dir_all(root.join(folder)).unwrap();
            std::fs::write(root.join(folder).join(file), b"x").unwrap();
        }
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        for prefix in ["terrain model", "surface model"] {
            let item = preview
                .estimate
                .items
                .iter()
                .find(|i| i.what.starts_with(prefix))
                .unwrap();
            assert!(item.cached && item.megabytes == 0.0, "{item:?}");
        }
    }

    #[test]
    fn hamburg_estimate_marks_cached_tiles() {
        use freemapper_adapters_de::lgv::Model;
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 168_078.0,
            northing: 5_949_079.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let tiles = zone_32_tiles(&area.projected_bbox().buffered(20.0));
        let item = |what: &str, cache: &Cache| {
            preview_area(&area, 20.0, cache, today(), false)
                .estimate
                .items
                .into_iter()
                .find(|i| i.what == what)
                .unwrap()
        };
        let label = Model::Dgm1.label();
        assert!(!item(label, &cache).cached);
        // Every tile of the DGM1 in the cache, none of the bDOM.
        let dir = cache
            .provider_dir("lgv")
            .join("dgm1")
            .join(Model::Dgm1.release());
        std::fs::create_dir_all(&dir).unwrap();
        for (i, t) in tiles.iter().enumerate() {
            std::fs::write(
                dir.join(format!("dgm1_32_{:03}_{:04}_.tif", t.east_km, t.north_km)),
                b"x",
            )
            .unwrap();
            let dgm1 = item(label, &cache);
            let open = (tiles.len() - i - 1) as f64;
            assert!((dgm1.megabytes - 2.0 * open).abs() < 1e-9, "{dgm1:?}");
            assert_eq!(dgm1.cached, open == 0.0);
        }
        let bdom = item(Model::Bdom.label(), &cache);
        assert!(!bdom.cached && (bdom.megabytes - 4.0 * tiles.len() as f64).abs() < 1e-9);
    }

    #[test]
    fn lgv_estimate_counts_whole_tiles() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Gymnasium Eppendorf, Hamburg, 25833 E 168078 N 5949079: a 200 m yard.
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 168_078.0,
            northing: 5_949_079.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let tiles = zone_32_tiles(&area.projected_bbox().buffered(20.0)).len() as f64;
        assert!((1.0..=4.0).contains(&tiles), "{tiles}");
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        let mb = |what: &str| {
            preview
                .estimate
                .items
                .iter()
                .find(|i| i.what == what)
                .unwrap()
                .megabytes
        };
        assert!((mb("terrain model (LGV DGM1 2022)") - 2.0 * tiles).abs() < 1e-9);
        assert!((mb("surface model (LGV bDOM 2022)") - 4.0 * tiles).abs() < 1e-9);
    }

    #[test]
    fn cached_hvbg_metadata_list_is_not_estimated() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 47_838.0,
            northing: 5_571_740.0,
        })
        .unwrap();
        let area = square(p.lon, p.lat, 0.002);
        let list = |cache: &Cache| {
            let preview = preview_area(&area, 20.0, cache, today(), false);
            let item = preview
                .estimate
                .items
                .iter()
                .find(|i| i.what == "tile metadata list (HVBG)")
                .unwrap()
                .clone();
            (item.cached, preview.estimate.total_megabytes)
        };
        let (cached, total) = list(&cache);
        assert!(!cached);
        let dir = cache.provider_dir("hvbg").join("metadata");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Metadaten_20260101.xlsx"), b"x").unwrap();
        let (cached, after) = list(&cache);
        assert!(cached);
        assert!((total - after - 1.0).abs() < 1e-9);
    }

    #[test]
    fn border_estimate_counts_both_extracts() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // At the Brandenburg/Saxony boundary vertex E 459 509 N 5 710 017.
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 459_400.0,
            northing: 5_709_900.0,
        })
        .unwrap();
        let preview = preview_area(&square(p.lon, p.lat, 0.003), 20.0, &cache, today(), false);
        let osm: Vec<&str> = preview
            .estimate
            .items
            .iter()
            .map(|i| i.what.as_str())
            .filter(|w| w.starts_with("OSM extract"))
            .collect();
        assert_eq!(osm.len(), 2, "{osm:?}");
    }

    #[test]
    fn preview_lists_tile_outlines() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let area = fixture_area("clara-zetkin-schule.geojson");
        let preview = preview_area(&area, 20.0, &cache, today(), false);
        assert!(!preview.too_large);
        assert_eq!(preview.estimate.tiles, ["33421-5821"]);
        assert_eq!(preview.tiles.len(), 1);
        assert_eq!(preview.tiles[0].name, "33421-5821");
        let sw = crate::crs::utm33_forward(preview.tiles[0].corners[0]);
        assert!(
            (sw.easting - 421_000.0).abs() < 0.01 && (sw.northing - 5_821_000.0).abs() < 0.01,
            "{sw:?}"
        );
        let ne = crate::crs::utm33_forward(preview.tiles[0].corners[2]);
        assert!((ne.easting - 422_000.0).abs() < 0.01, "{ne:?}");
        assert!(
            preview.width_m > 100.0 && preview.width_m < 400.0,
            "{}",
            preview.width_m
        );
        assert!(preview.estimate.total_megabytes > 300.0);
    }

    #[test]
    fn preview_flags_outside_coverage() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // Luxembourg, Sydney, the Bering Sea, the North Sea.
        for (lon, lat) in [(6.13, 49.61), (151.2, -33.87), (-170.0, 52.5), (3.0, 52.5)] {
            let text = format!(
                r#"{{"type":"Polygon","coordinates":[[[{lon},{lat}],[{},{lat}],[{},{}],[{lon},{}],[{lon},{lat}]]]}}"#,
                lon + 0.005,
                lon + 0.005,
                lat + 0.005,
                lat + 0.005
            );
            let area = crate::area::MapArea::from_geojson(&text).unwrap();
            let preview = preview_area(&area, 20.0, &cache, today(), false);
            assert!(preview.outside_coverage, "{lon} {lat}");
            assert!(preview.tiles.is_empty() && preview.estimate.items.is_empty());
        }
        let school = fixture_area("clara-zetkin-schule.geojson");
        assert!(!preview_area(&school, 20.0, &cache, today(), false).outside_coverage);
    }

    /// The shipped program has no adapter outside Europe: an area in the window of the NZTM
    /// frame, beside it or across 180° is outside the supported states.
    #[test]
    fn the_built_in_adapters_refuse_new_zealand_and_its_surroundings() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let dir = tempfile::tempdir().unwrap();
        // Wellington, Invercargill, just before 180°, across it, Fiji, Hobart, Chatham.
        for (west, east, lat) in [
            (174.77, 174.775, -41.29),
            (168.35, 168.355, -46.41),
            (179.99, 179.995, -38.0),
            (179.998, -179.998, -38.0),
            (178.44, 178.445, -18.14),
            (147.33, 147.335, -42.88),
            (-176.55, -176.545, -43.9),
        ] {
            let north = lat + 0.005;
            let text = format!(
                r#"{{"type":"Polygon","coordinates":[[[{west},{lat}],[{east},{lat}],[{east},{north}],[{west},{north}],[{west},{lat}]]]}}"#
            );
            let area = crate::area::MapArea::from_geojson(&text).unwrap();
            let preview = preview_area(&area, 20.0, &cache, today(), false);
            assert!(preview.outside_coverage, "{west} {lat}");
            let made = crate::project::init_project(
                dir.path(),
                &area,
                crate::project::MapKind::Schoolyard,
                None,
                false,
                today(),
                None,
            );
            assert!(
                matches!(made, Err(crate::project::ProjectError::OutsideCoverage)),
                "{west} {lat}: {made:?}"
            );
        }
    }

    #[test]
    fn preview_flags_too_large() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let area = crate::area::MapArea::from_geojson(
            r#"{"type":"Polygon","coordinates":[[[13.7,52.5],[13.9,52.5],[13.9,52.6],[13.7,52.6],[13.7,52.5]]]}"#,
        )
        .unwrap();
        let preview = preview_area(&area, 50.0, &cache, today(), false);
        assert!(preview.too_large);
        assert!(preview.tiles.is_empty() && preview.estimate.items.is_empty());
        assert!(preview.width_m > 10_000.0);
    }

    #[test]
    fn estimate_counts_an_old_extract_as_download() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        fetched(dir.path(), &cache);
        let later = "2026-11-20".parse().unwrap();
        let estimate = estimate_download(dir.path(), &cache, later).unwrap();
        let osm = estimate
            .items
            .iter()
            .find(|i| i.what.contains("OSM"))
            .unwrap();
        assert!(!osm.cached, "{osm:?}");
        // The older extract serves when the newer one does not fit.
        assert_eq!(osm.part, Part::OsmUpdate);
        assert_eq!(
            estimate.total_megabytes,
            crate::sources::osm::extract_of("brandenburg", 0).megabytes()
        );
    }

    #[test]
    fn berlin_plus_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let mitte = BoundingBox {
            min_e: 392_000.0,
            min_n: 5_820_000.0,
            max_e: 393_500.0,
            max_n: 5_821_000.0,
        };
        let km2 = 1.5;
        let estimate = estimate_area(
            &RegionBox::utm33(mitte),
            &mitte,
            &cache,
            today(),
            false,
            false,
        );
        let find = |what: &str| estimate.items.iter().find(|i| i.what == what).cloned();
        // +12 MB per km² for the vector layers (4 plus-1 layers, 5 street survey and point
        // layers, 3 building heights; the centre), +15 MB per km² for the K5 template (live runs
        // 2026-11-09: Viktoriapark 9.8 and 9.1 MB per km², Helene-Haeusler-Schule 4.6 and 17).
        let layers = find(BERLIN_LAYERS_ITEM).expect("Berlin layers");
        assert!((layers.megabytes - km2 * 12.0).abs() < 1e-9, "{layers:?}");
        assert!(!layers.cached);
        let k5 = find(BERLIN_K5_ITEM).expect("K5 template");
        assert!((k5.megabytes - km2 * 15.0).abs() < 1e-9, "{k5:?}");
        assert_eq!((k5.part, k5.store), (Part::K5, Store::Project));
        // The K5 map and the layers are optional, as the fetch treats them.
        assert!(!k5.part.required());
        assert_eq!(
            (layers.part, layers.store),
            (Part::ExtraSets, Store::Project)
        );
        assert!(!layers.part.required());
        let other: f64 = estimate
            .items
            .iter()
            .filter(|i| i.what != BERLIN_LAYERS_ITEM && i.what != BERLIN_K5_ITEM)
            .map(|i| i.megabytes)
            .sum();
        assert!((estimate.total_megabytes - other - km2 * 27.0).abs() < 1e-6);
        // Outside Berlin the estimate has neither.
        let strausberg = BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_000.0,
            max_e: 422_000.0,
            max_n: 5_822_000.0,
        };
        let estimate = estimate_area(
            &RegionBox::utm33(strausberg),
            &strausberg,
            &cache,
            today(),
            false,
            false,
        );
        assert!(
            estimate
                .items
                .iter()
                .all(|i| i.what != BERLIN_LAYERS_ITEM && i.what != BERLIN_K5_ITEM)
        );
    }

    /// Bavaria's NAS service is the landscape model: the item says so and counts less.
    #[test]
    fn the_landscape_model_has_its_own_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        // The Schmausenbuck: its region box in EPSG:25833 and the map box in zone 32.
        let area = crate::area::MapArea::from_geojson(
            r#"{"type":"Polygon","coordinates":[[[11.145,49.449],[11.161,49.449],[11.161,49.457],[11.145,49.457],[11.145,49.449]]]}"#,
        )
        .unwrap();
        let region = area.projected_bbox();
        let map = area.projected_bbox_in(crate::crs::Crs::Utm32);
        let estimate = estimate_area(
            &RegionBox::utm33(region),
            &map,
            &cache,
            today(),
            false,
            false,
        );
        assert!(estimate.items.iter().all(|i| i.what != NAS_LAYERS_ITEM));
        let dlm = estimate
            .items
            .iter()
            .find(|i| i.what == DLM_LAYERS_ITEM)
            .expect("the landscape model in Bavaria");
        assert_eq!(dlm.what, "objects of the ATKIS Basis-DLM");
        assert!(dlm.megabytes > 0.0 && dlm.megabytes < 2.0, "{dlm:?}");
        assert_eq!((dlm.part, dlm.store), (Part::StateLayers, Store::Project));
        assert_eq!(
            Part::StateLayers.label(),
            "the full ALKIS structures, the objects of the landscape model and the tree cadastres"
        );
    }

    #[test]
    fn nas_estimate_and_disk_part() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let estimate_of = |bbox: &BoundingBox| {
            estimate_area(
                &RegionBox::utm33(*bbox),
                bbox,
                &cache,
                today(),
                false,
                false,
            )
        };
        let strausberg = BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_000.0,
            max_e: 422_500.0,
            max_n: 5_822_000.0,
        };
        // +2 MB per km² of NAS GML (Sanssouci 2026-11-09: 761 KB for 0.54 km², 1.4 MB per km²).
        let estimate = estimate_of(&strausberg);
        let nas = estimate
            .items
            .iter()
            .find(|i| i.what == NAS_LAYERS_ITEM)
            .expect("NAS layers in Brandenburg");
        assert!((nas.megabytes - 1.5 * 2.0).abs() < 1e-9, "{nas:?}");
        assert!(!nas.cached);
        assert_eq!((nas.part, nas.store), (Part::StateLayers, Store::Project));
        // Optional: skipped with a warning when there is no room, like the Berlin layers.
        assert!(!Part::StateLayers.required());
        let plan = crate::space::plan(
            &estimate,
            cache_dir.path(),
            cache_dir.path(),
            &crate::space::test_support::FixedSpace::everywhere(
                "disk",
                crate::space::RESERVE_BYTES,
            ),
        )
        .unwrap();
        assert!(!plan.fits(Part::StateLayers));
        assert!(plan.skipped().any(|s| s.part == Part::StateLayers));
        // No NAS service in Berlin or Saxony.
        let mitte = BoundingBox {
            min_e: 392_000.0,
            min_n: 5_820_000.0,
            max_e: 393_500.0,
            max_n: 5_821_000.0,
        };
        let dresden = BoundingBox {
            min_e: 415_800.0,
            min_n: 5_655_600.0,
            max_e: 416_150.0,
            max_n: 5_655_900.0,
        };
        for bbox in [mitte, dresden] {
            assert!(
                estimate_of(&bbox)
                    .items
                    .iter()
                    .all(|i| i.part != Part::StateLayers)
            );
        }
    }

    #[test]
    fn trees_estimate() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let estimate_of = |bbox: &BoundingBox| {
            estimate_area(
                &RegionBox::utm33(*bbox),
                bbox,
                &cache,
                today(),
                false,
                false,
            )
        };
        let item = |estimate: &DownloadEstimate| {
            estimate
                .items
                .iter()
                .find(|i| i.what == TREE_LAYERS_ITEM)
                .cloned()
        };
        // Sanssouci 0.54 km²: 1 MB per km² of stored trees, in the optional state layers part
        // next to the NAS layers.
        let sanssouci = BoundingBox {
            min_e: 366_200.0,
            min_n: 5_807_100.0,
            max_e: 367_100.0,
            max_n: 5_807_700.0,
        };
        let estimate = estimate_of(&sanssouci);
        let trees = item(&estimate).expect("Potsdam trees");
        assert!((trees.megabytes - 0.54).abs() < 1e-9, "{trees:?}");
        assert!(!trees.cached);
        assert_eq!(
            (trees.part, trees.store),
            (Part::StateLayers, Store::Project)
        );
        assert!(estimate.items.iter().any(|i| i.what == NAS_LAYERS_ITEM));
        // Brandenburg outside Potsdam (NAS only), Berlin and Saxony: no tree item.
        let strausberg = BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_000.0,
            max_e: 422_500.0,
            max_n: 5_822_000.0,
        };
        let mitte = BoundingBox {
            min_e: 392_000.0,
            min_n: 5_820_000.0,
            max_e: 393_500.0,
            max_n: 5_821_000.0,
        };
        for bbox in [strausberg, mitte] {
            assert!(item(&estimate_of(&bbox)).is_none(), "{bbox:?}");
        }
        // Skipped with the other state layers when there is no room.
        let plan = crate::space::plan(
            &estimate,
            cache_dir.path(),
            cache_dir.path(),
            &crate::space::test_support::FixedSpace::everywhere(
                "disk",
                crate::space::RESERVE_BYTES,
            ),
        )
        .unwrap();
        assert!(!plan.fits(Part::StateLayers));
    }

    #[test]
    fn berlin_estimate_counts_the_bdom() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let mitte = TileId::parse("33392-5820").unwrap();
        let strausberg = TileId::parse("33421-5821").unwrap();
        let items = lgb_items(&[mitte, strausberg], &cache);
        let what: Vec<&str> = items.iter().map(|i| i.what.as_str()).collect();
        assert!(
            what.contains(&"nDSM tile 33392-5820 (surface model (bDOM))"),
            "{what:?}"
        );
        assert!(what.contains(&"nDSM tile 33421-5821"), "{what:?}");
        let bdom = items.iter().find(|i| i.what.contains("bDOM")).unwrap();
        assert_eq!(bdom.megabytes, BDOM_TILE_MB);
    }

    #[test]
    fn estimate_refuses_an_area_too_large() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let mut project = ProjectFile::load(dir.path()).unwrap();
        project.buffer_m = 10_000.0;
        project.save(dir.path()).unwrap();
        let err = estimate_download(dir.path(), &cache, today()).unwrap_err();
        assert!(matches!(err, ProjectError::AreaTooLarge { .. }), "{err:?}");
    }

    /// A schoolyard project at Viktoriapark, Berlin-Kreuzberg.
    fn berlin_project(dir: &Path) {
        let date = "2026-11-07".parse().unwrap();
        let area = square(13.379, 52.488, 0.002);
        init_project(dir, &area, MapKind::Schoolyard, None, false, date, None).unwrap();
    }

    #[test]
    fn k5_template_has_a_layer_and_a_preview() {
        let dir = tempfile::tempdir().unwrap();
        berlin_project(dir.path());
        let k5 = |dir: &Path| {
            list_layers(dir)
                .into_iter()
                .find(|l| l.name == "k5")
                .unwrap()
        };
        assert!(!k5(dir.path()).ready);
        assert!(k5(dir.path()).made_by.contains("fetch"));
        let err = preview_png(dir.path(), "k5", 100).unwrap_err();
        assert!(err.to_string().contains("freemapper fetch"), "{err}");
        std::fs::create_dir_all(dir.path().join("templates")).unwrap();
        image::RgbImage::new(400, 200)
            .save(dir.path().join(K5_RELPATH))
            .unwrap();
        assert!(k5(dir.path()).ready);
        let png = preview_png(dir.path(), "k5", 100).unwrap();
        let small = image::load_from_memory(&png).unwrap();
        assert_eq!((small.width(), small.height()), (100, 50));
    }

    #[test]
    fn k5_is_a_layer_only_of_projects_in_berlin() {
        let dir = tempfile::tempdir().unwrap();
        // Strausberg, Brandenburg: no K5 to fetch, so no layer that never gets ready.
        school_project(dir.path());
        assert!(!list_layers(dir.path()).iter().any(|l| l.name == "k5"));
        // A K5 file in the folder is listed wherever the project lies.
        std::fs::create_dir_all(dir.path().join("templates")).unwrap();
        image::RgbImage::new(4, 2)
            .save(dir.path().join(K5_RELPATH))
            .unwrap();
        let k5 = list_layers(dir.path())
            .into_iter()
            .find(|l| l.name == "k5")
            .expect("the K5 file");
        assert!(k5.ready);
    }

    #[test]
    fn the_map_has_a_preview_after_an_export() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let err = preview_png(dir.path(), "map", 100).unwrap_err();
        assert!(
            err.to_string()
                .contains("freemapper export or run (MCP: start_pipeline)"),
            "{err}"
        );
        // What an export writes: the image next to the map and its record.
        let mut webp = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::new(400, 200))
            .write_to(
                &mut std::io::Cursor::new(&mut webp),
                image::ImageFormat::WebP,
            )
            .unwrap();
        std::fs::write(crate::project::map_preview_path(dir.path()), webp).unwrap();
        std::fs::create_dir_all(dir.path().join("data")).unwrap();
        std::fs::write(
            dir.path().join("data/map-preview.json"),
            r#"{"fingerprint":"x","content":{"profile":"balanced"}}"#,
        )
        .unwrap();
        let png = preview_png(dir.path(), "map", 100).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        let small = image::load_from_memory(&png).unwrap();
        assert_eq!((small.width(), small.height()), (100, 50));
    }

    #[test]
    fn layers_name_the_pipeline_step() {
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        for layer in list_layers(dir.path()) {
            assert!(layer.made_by.contains("start_pipeline"), "{layer:?}");
        }
        let err = preview_png(dir.path(), "orthophoto", 800).unwrap_err();
        assert!(err.to_string().contains("start_pipeline"), "{err}");
    }

    #[test]
    fn preview_of_a_folder_without_project_fails() {
        let dir = tempfile::tempdir().unwrap();
        let err = preview_png(dir.path(), "orthophoto", 800).unwrap_err();
        assert!(!matches!(err, ProjectError::Layer(_)), "{err:?}");
    }

    #[test]
    fn preview_explains_a_missing_ndsm() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let fetcher = MapFetcher::default();
        serve_synthetic_tile(&fetcher, TileId::parse("33421-5821").unwrap(), "2026-01-26");
        fetch_project(dir.path(), &fetcher, &cache, FetchMode::Online, &mut |_| {}).unwrap();
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let err = preview_png(dir.path(), "ndsm", 800).unwrap_err();
        assert!(err.to_string().contains("no nDSM"), "{err}");
    }

    #[test]
    fn estimate_items_name_their_part_and_store() {
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        let dir = tempfile::tempdir().unwrap();
        school_project(dir.path());
        let lgb = estimate_download(dir.path(), &cache, today()).unwrap();
        let of = |items: &[EstimateItem], what: &str| {
            let item = find_item(items, what);
            (item.part, item.store)
        };
        assert_eq!(
            of(
                &lgb.items,
                &format!("{} tile 33421-5821", Product::Orthophoto)
            ),
            (Part::Orthophoto, Store::Cache)
        );
        assert_eq!(
            of(&lgb.items, &format!("{} tile 33421-5821", Product::Dtm)),
            (Part::Terrain, Store::Cache)
        );
        assert_eq!(
            of(&lgb.items, "nDSM tile 33421-5821"),
            (Part::Surface, Store::Cache)
        );
        assert_eq!(
            of(&lgb.items, "ALKIS buildings and land use"),
            (Part::MapData, Store::Project)
        );
        // No extract cached yet: the run needs it.
        let osm = "OSM extract Brandenburg (shared by all projects)";
        assert_eq!(of(&lgb.items, osm), (Part::MapData, Store::Cache));
        // A per-area provider stores what it requests in the project folder.
        let p = crate::crs::utm33_inverse(crate::crs::ProjectedPoint {
            easting: 47_838.0,
            northing: 5_571_740.0,
        })
        .unwrap();
        let hesse =
            preview_area(&square(p.lon, p.lat, 0.002), 20.0, &cache, today(), false).estimate;
        assert_eq!(
            of(&hesse.items, "orthophoto (HVBG WMS)"),
            (Part::Orthophoto, Store::Project)
        );
        assert_eq!(
            of(&hesse.items, "tile metadata list (HVBG)"),
            (Part::Terrain, Store::Cache)
        );
        assert_eq!(
            of(&hesse.items, "surface model (HVBG DOM1)"),
            (Part::Surface, Store::Cache)
        );
    }

    #[test]
    fn estimate_before_and_after_fetch() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let before = estimate_download(dir.path(), &cache, today()).unwrap();
        assert_eq!(before.tiles, ["33421-5821"]);
        assert!(before.items.iter().all(|i| !i.cached));
        assert!(
            before.total_megabytes > 300.0,
            "OSM extract included: {}",
            before.total_megabytes
        );
        fetched(dir.path(), &cache);
        let after = estimate_download(dir.path(), &cache, today()).unwrap();
        assert!(after.items.iter().all(|i| i.cached), "{:?}", after.items);
        assert_eq!(after.total_megabytes, 0.0);
    }

    #[test]
    fn layers_report_what_is_ready() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        let names: Vec<&str> = list_layers(dir.path()).iter().map(|l| l.name).collect();
        assert_eq!(
            names,
            [
                "map",
                "candidates-terrain",
                "candidates-water",
                "candidates-vegetation",
                "candidates-laser-vegetation",
                "candidates-paths",
                "candidates-barriers",
                "candidates-gate-fences",
                "candidates-features",
                "candidates-out-of-bounds",
                "orthophoto",
                "hillshade",
                "slope",
                "relief",
                "ndsm",
            ]
        );
        assert!(list_layers(dir.path()).iter().all(|l| !l.ready));
        fetched(dir.path(), &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let ready: Vec<&str> = list_layers(dir.path())
            .into_iter()
            .filter(|l| l.ready)
            .map(|l| l.name)
            .collect();
        assert_eq!(
            ready,
            ["orthophoto", "hillshade", "slope", "relief", "ndsm"]
        );
    }

    #[test]
    fn preview_is_a_small_png() {
        let dir = tempfile::tempdir().unwrap();
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(cache_dir.path().to_path_buf());
        school_project(dir.path());
        assert!(
            preview_png(dir.path(), "street view", 800)
                .unwrap_err()
                .to_string()
                .contains("orthophoto")
        );
        fetched(dir.path(), &cache);
        derive_project(dir.path(), &cache, &mut |_| {}).unwrap();
        let png = preview_png(dir.path(), "ndsm", 64).unwrap();
        let image = image::load_from_memory(&png).unwrap();
        assert!(
            image.width() <= 64 && image.height() <= 64,
            "{}×{}",
            image.width(),
            image.height()
        );
        assert_eq!(&png[1..4], b"PNG");
    }
}
