// SPDX-License-Identifier: AGPL-3.0-or-later

//! The raster downloads of the states for the estimate: what each provider would download for
//! an area, how large it is and what of it is in the cache already.

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::estimate::{
    EstimateArea, EstimateEnv, ORTHOPHOTO_MB_PER_KM2, WCS_MB_PER_KM2, per_km2_item,
};
use freemapper_adapter_api::geometry::RegionBox;
use freemapper_adapter_api::rasters::RasterConfig;
use freemapper_adapter_api::records::{EstimateItem, Part, Store};

use crate::boundaries::{
    BADEN_WUERTTEMBERG, BAYERN, BERLIN, BRANDENBURG, BREMEN, HAMBURG, NORDRHEIN_WESTFALEN,
    SAARLAND, SAXONY, SCHLESWIG_HOLSTEIN, THUERINGEN, provider_tiles, states_touching,
    tile_touches,
};
use crate::crs::BoundingBox;
use crate::sources::lgb::{Product, ProductTiles as _};
use crate::states::{Agency, State};
use crate::tile_fetch::TilePaths as _;
use crate::tiles::{TileId, tiles_covering};

/// Typical download sizes in MB.
const DOP_TILE_MB: f64 = 8.0;
const DGM_TILE_MB: f64 = 1.3;
const NDSM_TILE_MB: f64 = 15.0;
/// The bDOM GeoTIFF that replaces the nDOM inside Berlin.
pub const BDOM_TILE_MB: f64 = 30.0;
/// GeoSN's 2 km tiles.
pub const GEOSN_DGM1_TILE_MB: f64 = 14.0;
const GEOSN_DOM1_TILE_MB: f64 = 15.0;
/// LVermGeo SH per whole 1 km tile: the DGM1 GeoTIFF and the bDOM 0.2 m (reduced to 1 m after).
const SH_DGM1_TILE_MB: f64 = 1.5;
const SH_BDOM_TILE_MB: f64 = 105.0;
/// A Geobasis NRW DGM1 tile (Float32, LZW) and a DOM1 tile.
const NRW_DGM1_TILE_MB: f64 = 2.2;
const NRW_DOM1_TILE_MB: f64 = 3.0;
/// An LVermGeo RP DGM1 tile (Float32, LZW, 1.3-1.8 MB) and a DOM1 tile (2-3.5 MB).
const RP_DGM1_TILE_MB: f64 = 1.5;
const RP_DOM1_TILE_MB: f64 = 3.0;

/// The raster downloads of a map of `area` whose rasters come from `region`.
///
/// `config` holds the addresses of the raster backend of the state, as its manifest names them.
pub fn items(
    state: State,
    config: &RasterConfig,
    area: &EstimateArea,
    env: &EstimateEnv<'_>,
) -> Vec<EstimateItem> {
    agency_items(state.agency(), config, area, env)
}

/// The raster parts of `agency_items`: what a raster backend of `agency` downloads, for an
/// adapter that names the backend instead of being one of the states (issue #71). The files
/// of the cadastre some agencies list too (Bavaria's LoD2 and land use) are no rasters and
/// stay out.
pub fn raster_items(
    agency: Agency,
    config: &RasterConfig,
    area: &EstimateArea,
    env: &EstimateEnv<'_>,
) -> Vec<EstimateItem> {
    agency_items(agency, config, area, env)
        .into_iter()
        .filter(|item| matches!(item.part, Part::Orthophoto | Part::Terrain | Part::Surface))
        .collect()
}

/// The downloads of a map of `area` from `agency`, whose backend asks the addresses of `config`.
fn agency_items(
    agency: Agency,
    config: &RasterConfig,
    area: &EstimateArea,
    env: &EstimateEnv<'_>,
) -> Vec<EstimateItem> {
    let (bbox, cache) = (&area.region_bbox, env.cache);
    // The tiles of a tile provider's grid (LGB 1 km, GeoSN 2 km) that touch its states.
    match agency {
        Agency::Lgb => lgb_items(&provider_tiles(bbox, &[BRANDENBURG, BERLIN], 1), cache),
        Agency::GeoSn => geosn_items(
            &provider_tiles(bbox, &[SAXONY], Product::SaxonyDtm.grid_km()),
            &bbox.get(),
            cache,
        ),
        Agency::LvermGeo => lvermgeo_items(bbox),
        Agency::Lgv => lgv_items(bbox, cache, config),
        Agency::Hvbg => hvbg_items(bbox, cache),
        Agency::LvermGeoSh => schleswig_holstein_items(bbox, cache),
        Agency::LaivMv => laiv_mv_items(bbox),
        Agency::GeobasisNrw => nrw_items(bbox, cache),
        Agency::Lgln => lgln_items(bbox),
        Agency::LvermGeoRp => rp_items(bbox, &area.map_bbox, cache),
        Agency::Lvgl => lvgl_items(bbox, cache),
        Agency::LglBw => lgl_bw_items(bbox, cache),
        Agency::GeoBremen => geobremen_items(bbox, cache),
        Agency::Ldbv => ldbv_items(bbox, &area.map_bbox, cache),
        Agency::Tlbg => tlbg_items(bbox, cache),
    }
}

/// GeoSN: DGM1 and DOM1 tiles, and the WMS orthophoto of the area (fetched for every project).
fn geosn_items(tiles: &[TileId], bbox: &BoundingBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let mut items = Vec::new();
    for &tile in tiles {
        for (product, mb, part) in [
            (Product::SaxonyDtm, GEOSN_DGM1_TILE_MB, Part::Terrain),
            (Product::SaxonyDsm, GEOSN_DOM1_TILE_MB, Part::Surface),
        ] {
            items.push(EstimateItem {
                what: format!("{product} tile {}", tile.name()),
                megabytes: mb,
                cached: cache.has_tile(product, tile),
                part,
                store: Store::Cache,
            });
        }
    }
    items.push(per_km2_item(
        bbox,
        "orthophoto (GeoSN WMS)",
        ORTHOPHOTO_MB_PER_KM2,
        Part::Orthophoto,
    ));
    items
}

/// LVermGeo: the WMS orthophoto and the WCS height models of the area, fetched for every project.
fn lvermgeo_items(bbox: &RegionBox) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::lvermgeo::Model;
    let km2 = bbox.width() * bbox.height() / 1e6;
    let item = |what: String, mb_per_km2: f64, part: Part| EstimateItem {
        what,
        megabytes: (km2 * mb_per_km2).max(0.1),
        cached: false,
        part,
        store: Store::Project,
    };
    vec![
        item(
            "orthophoto (LVermGeo WMS)".to_string(),
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        item(
            Model::Dgm1.label().to_string(),
            WCS_MB_PER_KM2,
            Part::Terrain,
        ),
        item(
            Model::Dom1.label().to_string(),
            WCS_MB_PER_KM2,
            Part::Surface,
        ),
    ]
}

/// The 1 km tiles of EPSG:25832 touched by `bbox` (EPSG:25833): what the per-area providers of
/// zone 32 (LGV, HVBG) read, whole, out of their archives.
pub fn zone_32_tiles(bbox: &BoundingBox) -> Vec<TileId> {
    zone_32_bbox(bbox).map_or_else(Vec::new, |bbox| tiles_covering(&bbox))
}

/// `bbox` (EPSG:25833) in EPSG:25832: the box round its four corners.
fn zone_32_bbox(bbox: &BoundingBox) -> Option<BoundingBox> {
    use crate::crs::{Crs, ProjectedPoint};
    let corners = [
        (bbox.min_e, bbox.min_n),
        (bbox.max_e, bbox.min_n),
        (bbox.max_e, bbox.max_n),
        (bbox.min_e, bbox.max_n),
    ]
    .map(|(easting, northing)| {
        Crs::Utm32.reproject(Crs::Utm33, ProjectedPoint { easting, northing })
    });
    let corners = corners.into_iter().collect::<Option<Vec<_>>>()?;
    let fold = |pick: fn(&ProjectedPoint) -> f64, init: f64, f: fn(f64, f64) -> f64| {
        corners.iter().map(pick).fold(init, f)
    };
    Some(BoundingBox {
        min_e: fold(|p| p.easting, f64::INFINITY, f64::min),
        min_n: fold(|p| p.northing, f64::INFINITY, f64::min),
        max_e: fold(|p| p.easting, f64::NEG_INFINITY, f64::max),
        max_n: fold(|p| p.northing, f64::NEG_INFINITY, f64::max),
    })
}

/// LVGL: the WMS orthophoto and the height model tiles of the area, read out of the district
/// archives (≈2 MB DGM1 and ≈2.5 MB DOM1 per 1 km tile touched, those already cached left out).
fn lvgl_items(bbox: &RegionBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::lvgl::Model;
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, SAARLAND))
        .collect();
    let model_item = |model: Model, mb_per_tile: f64, part: Part| {
        let open = tiles
            .iter()
            .filter(|t| !model.tile_cache_file(cache, **t).exists())
            .count();
        EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * mb_per_tile,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (LVGL WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(Model::Dgm1, 2.0, Part::Terrain),
        model_item(Model::Dom1, 2.5, Part::Surface),
    ]
}

/// LGL: the WMS orthophoto and the height model tiles of the area, read out of the 2 km
/// archives (≈3.5 MB per 1 km tile touched for the DGM1 and for the nDOM1, those already cached
/// left out).
fn lgl_bw_items(bbox: &RegionBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::lgl_bw::Model;
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, BADEN_WUERTTEMBERG))
        .collect();
    let model_item = |model: Model, part: Part| {
        let open = tiles
            .iter()
            .filter(|t| !model.is_cached(cache, **t))
            .count();
        EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * 3.5,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (LGL WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(Model::Dgm1, Part::Terrain),
        model_item(Model::Ndom1, Part::Surface),
    ]
}

/// TLBG: the WMS orthophoto and the height model tiles of the area, one archive each (the
/// GeoTIFF member of the newer survey has 2.6 MB, the XYZ member of the older 4.7 MB; those
/// already cached are left out).
fn tlbg_items(bbox: &RegionBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::tlbg::Model;
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, THUERINGEN))
        .collect();
    let model_item = |model: Model, part: Part| {
        let open = tiles
            .iter()
            .filter(|t| !model.is_cached(cache, **t))
            .count();
        EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * 5.0,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (TLBG WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(Model::Dgm1, Part::Terrain),
        model_item(Model::Dom1, Part::Surface),
    ]
}

/// GeoBremen: the WMS orthophoto and the height model tiles of the area, read out of the
/// archive of their city (≈3.5 MB per 1 km tile touched for the DGM1 and for the DOM1, those
/// already cached left out).
fn geobremen_items(bbox: &RegionBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::geobremen::Model;
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, BREMEN))
        .collect();
    let model_item = |model: Model, part: Part| {
        let open = tiles
            .iter()
            .filter(|t| !model.is_cached(cache, **t))
            .count();
        EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * 3.5,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (GeoBremen WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(Model::Dgm1, Part::Terrain),
        model_item(Model::Dom1, Part::Surface),
    ]
}

/// Typical sizes of the files of the LDBV in MB: a DGM1 tile, a block of 256 px of a DOM20 tile
/// (45 MB a tile, 400 blocks; read by range, ADR 0141), a LoD2 tile of 2 km (3 MB in the
/// country, 60 to 160 MB in a city centre) and the land use of a Kreis (2 to 13 MB).
const LDBV_DGM1_TILE_MB: f64 = 2.8;
const LDBV_DOM20_BLOCK_MB: f64 = 45.0 / 400.0;
const LDBV_LOD2_TILE_MB: f64 = 40.0;
const LDBV_KREIS_MB: f64 = 8.0;

/// LDBV: the WMS orthophoto, the height model tiles of the area, and the files of the
/// cadastre, which Bavaria has instead of a service: the LoD2 tiles of the buildings and the
/// land use of each Kreis near the area. What is cached already is left out.
fn ldbv_items(bbox: &RegionBox, map_bbox: &BoundingBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let (region, bbox) = (bbox, &bbox.get());
    use crate::ldbv::Model;
    use crate::ldbv_alkis::{built_in_kreise, lod2_is_cached, tn_is_cached};
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, BAYERN))
        .collect();
    let item = |what: &str, open: usize, mb: f64, part: Part| EstimateItem {
        what: what.to_string(),
        megabytes: open as f64 * mb,
        cached: open == 0,
        part,
        store: Store::Cache,
    };
    let open_tiles = |model: Model| {
        tiles
            .iter()
            .filter(|t| !model.is_cached(cache, **t))
            .count()
    };
    // The 2 km tiles of the buildings that hold the 1 km tiles of the area.
    let mut lod2: Vec<(u32, u32)> = tiles
        .iter()
        .map(|t| (t.east_km / 2 * 2, t.north_km / 2 * 2))
        .collect();
    lod2.sort_unstable();
    lod2.dedup();
    let open_lod2 = lod2.iter().filter(|t| !lod2_is_cached(cache, **t)).count();
    let open_kreise = built_in_kreise()
        .near(region)
        .iter()
        .filter(|ags| !tn_is_cached(cache, ags))
        .count();
    vec![
        per_km2_item(
            bbox,
            "orthophoto (LDBV WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        item(
            Model::Dgm1.label(),
            open_tiles(Model::Dgm1),
            LDBV_DGM1_TILE_MB,
            Part::Terrain,
        ),
        item(
            Model::Dom20.label(),
            // The blocks under the map box, as the fetch reads them (`project.bbox()`).
            tiles
                .iter()
                .map(|t| crate::ldbv::dom20_blocks_to_read(cache, *t, map_bbox))
                .sum(),
            LDBV_DOM20_BLOCK_MB,
            Part::Surface,
        ),
        item(
            "buildings (LDBV LoD2)",
            open_lod2,
            LDBV_LOD2_TILE_MB,
            Part::MapData,
        ),
        item("land use (LDBV)", open_kreise, LDBV_KREIS_MB, Part::MapData),
    ]
}

/// LGV: the WMS orthophoto and the height model tiles of the area, read out of the statewide
/// archives (≈2 MB DGM1 and ≈4 MB bDOM per 1 km tile touched, those already cached left out).
/// A tile is cached under the release of its archive, so the archives are those `config` names
/// (`dgm1`, `bdom`): after a correction the tiles of the old release are no longer the ones a
/// fetch reads.
fn lgv_items(bbox: &RegionBox, cache: &CacheDir, config: &RasterConfig) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::lgv::Model;
    // Only tiles that can exist: every square that touches Hamburg has a (clipped) tile.
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, HAMBURG))
        .collect();
    let model_item = |model: Model, mb_per_tile: f64, part: Part| {
        let name = match model {
            Model::Dgm1 => "dgm1",
            Model::Bdom => "bdom",
        };
        let archive = config.endpoint(name).unwrap_or(model.archive_url());
        let open = tiles
            .iter()
            .filter(|t| !model.tile_cache_file(cache, **t, archive).exists())
            .count();
        EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * mb_per_tile,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (LGV WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(Model::Dgm1, 2.0, Part::Terrain),
        model_item(Model::Bdom, 4.0, Part::Surface),
    ]
}

/// HVBG: the WMS orthophoto, the height models read out of the municipal zips (≈2.1 MB DGM1
/// and ≈3 MB DOM1 per 1 km tile touched, those already cached left out) and the metadata list
/// that finds the zips. The list's file name is only known after the product description is
/// read, so it counts as cached once any list is.
fn hvbg_items(bbox: &RegionBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::hvbg::Model;
    let list_cached = std::fs::read_dir(cache.provider_dir("hvbg").join("metadata"))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().ends_with(".xlsx"));
    let tiles = zone_32_tiles(bbox);
    let model_item = |model: Model, mb_per_tile: f64, part: Part| {
        let open = tiles
            .iter()
            .filter(|t| {
                !cache
                    .provider_dir("hvbg")
                    .join(model.code())
                    .join(format!("32_{:03}_{:04}.tif", t.east_km, t.north_km))
                    .exists()
            })
            .count();
        EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * mb_per_tile,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (HVBG WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(Model::Dgm1, 2.1, Part::Terrain),
        model_item(Model::Dom1, 3.0, Part::Surface),
        // Both models need the list; it goes with the terrain model, which the run needs.
        EstimateItem {
            what: "tile metadata list (HVBG)".to_string(),
            megabytes: 1.0,
            cached: list_cached,
            part: Part::Terrain,
            store: Store::Cache,
        },
    ]
}

/// Geobasis NRW: the WMS orthophoto, and the DGM1 (≈2.2 MB) and DOM1 (≈3 MB) per whole 1 km tile
/// that touches the state, those already cached left out.
fn nrw_items(bbox: &RegionBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::geobasis_nrw::{Model, cached_tiles};
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, NORDRHEIN_WESTFALEN))
        .collect();
    let model_item = |model: Model, mb_per_tile: f64, part: Part| {
        let cached = cached_tiles(cache, model, &tiles);
        let open = tiles.iter().filter(|t| !cached.contains(t)).count();
        EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * mb_per_tile,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (Geobasis NRW WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(Model::Dgm1, NRW_DGM1_TILE_MB, Part::Terrain),
        model_item(Model::Dom1, NRW_DOM1_TILE_MB, Part::Surface),
    ]
}

/// LVermGeo RP: the WMS orthophoto, and the DGM1 (≈1.5 MB) and DOM1 (≈3 MB) per whole 1 km tile
/// the run will download (those the kept tile list of the area names, else those touching the
/// state; `map_bbox` in EPSG:25832), those already cached left out, and the Metalink of a model
/// (11 MB) when the kept tile list gives one of the tiles no year.
fn rp_items(bbox: &RegionBox, map_bbox: &BoundingBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::lvermgeo_rp::{
        METALINK_MB, Model, cached_tiles, metalink_to_fetch, tiles_to_fetch,
    };
    let tiles = tiles_to_fetch(cache, map_bbox);
    let mut items = vec![per_km2_item(
        bbox,
        "orthophoto (LVermGeo RP WMS)",
        ORTHOPHOTO_MB_PER_KM2,
        Part::Orthophoto,
    )];
    for (model, mb_per_tile, part) in [
        (Model::Dgm1, RP_DGM1_TILE_MB, Part::Terrain),
        (Model::Dom1, RP_DOM1_TILE_MB, Part::Surface),
    ] {
        let cached = cached_tiles(cache, model, map_bbox, &tiles);
        let open = tiles.iter().filter(|t| !cached.contains(t)).count();
        items.push(EstimateItem {
            what: model.label().to_string(),
            megabytes: open as f64 * mb_per_tile,
            cached: open == 0,
            part,
            store: Store::Cache,
        });
        if metalink_to_fetch(cache, model, map_bbox, &tiles) {
            items.push(EstimateItem {
                what: format!("Metalink of the {}", model.label()),
                megabytes: METALINK_MB,
                cached: false,
                part,
                store: Store::Cache,
            });
        }
    }
    items
}

/// LVermGeo SH: the WMS orthophoto, the DGM1 (a 1.5 MB GeoTIFF) and the bDOM (a 105 MB full-tile
/// download, reduced to 1 m after) per whole 1 km tile that can exist inside the state, those
/// already cached left out.
fn schleswig_holstein_items(bbox: &RegionBox, cache: &CacheDir) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::lvermgeo_sh::{Model, cached_tile_files};
    // Every square that touches the state has a (whole) tile.
    let tiles: Vec<TileId> = zone_32_tiles(bbox)
        .into_iter()
        .filter(|t| tile_touches(*t, SCHLESWIG_HOLSTEIN))
        .collect();
    // A tile counts as cached only under the name its current vintage has.
    let model_item = |model: Model, mb_per_tile: f64, what: String, part: Part| {
        let files = cached_tile_files(cache, model);
        let open = tiles
            .iter()
            .filter(|t| !files.get(t).is_some_and(|file| file.exists()))
            .count();
        EstimateItem {
            what,
            megabytes: open as f64 * mb_per_tile,
            cached: open == 0,
            part,
            store: Store::Cache,
        }
    };
    vec![
        per_km2_item(
            bbox,
            "orthophoto (LVermGeo SH WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        model_item(
            Model::Dgm1,
            SH_DGM1_TILE_MB,
            Model::Dgm1.label().to_string(),
            Part::Terrain,
        ),
        model_item(
            Model::Bdom,
            SH_BDOM_TILE_MB,
            "surface model (LVermGeo SH bDOM, full-tile download)".to_string(),
            Part::Surface,
        ),
    ]
}

/// LAiV M-V: the orthophoto, DGM1 and DOM1 all come from WCS requests for the area itself, so
/// nothing is shared between projects or cached.
fn laiv_mv_items(bbox: &RegionBox) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::laiv_mv::Model;
    vec![
        per_km2_item(
            bbox,
            "orthophoto (LAiV M-V WCS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        per_km2_item(bbox, Model::Dgm1.label(), WCS_MB_PER_KM2, Part::Terrain),
        per_km2_item(bbox, Model::Dom1.label(), WCS_MB_PER_KM2, Part::Surface),
    ]
}

/// LGLN: the WMS orthophoto and the DGM1 and DOM1 from the WCS, all requested for the area
/// itself (the WCS in pieces of at most 2 km), so nothing is shared between projects or cached.
fn lgln_items(bbox: &RegionBox) -> Vec<EstimateItem> {
    let bbox = &bbox.get();
    use crate::sources::lgln::Model;
    vec![
        per_km2_item(
            bbox,
            "orthophoto (LGLN WMS)",
            ORTHOPHOTO_MB_PER_KM2,
            Part::Orthophoto,
        ),
        per_km2_item(bbox, Model::Dgm1.label(), WCS_MB_PER_KM2, Part::Terrain),
        per_km2_item(bbox, Model::Dom1.label(), WCS_MB_PER_KM2, Part::Surface),
    ]
}

/// LGB: orthophoto, DTM and nDSM (or bDOM inside Berlin) per 1 km tile.
pub fn lgb_items(tiles: &[TileId], cache: &CacheDir) -> Vec<EstimateItem> {
    let mut items = Vec::new();
    for &tile in tiles {
        for (product, mb, part) in [
            (Product::Orthophoto, DOP_TILE_MB, Part::Orthophoto),
            (Product::Dtm, DGM_TILE_MB, Part::Terrain),
        ] {
            items.push(EstimateItem {
                what: format!("{product} tile {}", tile.name()),
                megabytes: mb,
                cached: cache.has_tile(product, tile),
                part,
                store: Store::Cache,
            });
        }
        // LGB publishes no nDOM inside Berlin; the bDOM stands in for it.
        let inside_berlin = states_touching(&RegionBox::in_region_crs(tile.bounds())) == [BERLIN];
        items.push(if inside_berlin {
            EstimateItem {
                what: format!("nDSM tile {} ({})", tile.name(), Product::ImageDsm),
                megabytes: BDOM_TILE_MB,
                cached: cache.has_tile(Product::ImageDsm, tile),
                part: Part::Surface,
                store: Store::Cache,
            }
        } else {
            EstimateItem {
                what: format!("nDSM tile {}", tile.name()),
                megabytes: NDSM_TILE_MB,
                cached: cache.has_ndsm(tile),
                part: Part::Surface,
                store: Store::Cache,
            }
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crs::{Crs, ProjectedPoint};
    use crate::lvgl::Model;
    use freemapper_adapter_api::geometry::RegionBox;

    /// Saarland: the orthophoto by the area, and 2 MB (DGM1) and 2.5 MB (DOM1) per 1 km tile
    /// of the area that is not in the cache yet.
    #[test]
    fn saarland_counts_the_tiles_that_are_not_cached() {
        // 100 m in Saarbrücken, inside the tile 353/5455 of zone 32.
        let corner = |easting: f64, northing: f64| {
            Crs::Utm33
                .reproject(Crs::Utm32, ProjectedPoint { easting, northing })
                .unwrap()
        };
        let (low, high) = (
            corner(353_400.0, 5_455_400.0),
            corner(353_500.0, 5_455_500.0),
        );
        let bbox = BoundingBox {
            min_e: low.easting.min(high.easting),
            min_n: low.northing.min(high.northing),
            max_e: low.easting.max(high.easting),
            max_n: low.northing.max(high.northing),
        };
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let sizes = |items: &[EstimateItem]| -> Vec<(String, f64, bool)> {
            items
                .iter()
                .map(|item| (item.what.clone(), item.megabytes, item.cached))
                .collect()
        };
        let items = lvgl_items(&RegionBox::in_region_crs(bbox), &cache);
        assert_eq!(
            items.iter().map(|item| item.part).collect::<Vec<_>>(),
            [Part::Orthophoto, Part::Terrain, Part::Surface]
        );
        assert_eq!(
            sizes(&items)[1..],
            [
                ("terrain model (LVGL DGM1 2025)".to_string(), 2.0, false),
                ("surface model (LVGL DOM1 2025)".to_string(), 2.5, false),
            ]
        );
        assert_eq!(items[0].what, "orthophoto (LVGL WMS)");
        assert!(!items[0].cached && items[0].megabytes >= 0.1);

        // The terrain tile is in the cache: nothing left to download of it.
        let tile = TileId {
            east_km: 353,
            north_km: 5455,
        };
        let file = Model::Dgm1.tile_cache_file(&cache, tile);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"tile").unwrap();
        assert_eq!(
            sizes(&lvgl_items(&RegionBox::in_region_crs(bbox), &cache))[1..],
            [
                ("terrain model (LVGL DGM1 2025)".to_string(), 0.0, true),
                ("surface model (LVGL DOM1 2025)".to_string(), 2.5, false),
            ]
        );
    }

    /// Baden-Württemberg: the orthophoto by the area, and 3.5 MB per 1 km tile of either model
    /// that is not in the cache yet. A cached tile carries the checksum of its member in its
    /// name, so any file of the tile counts.
    #[test]
    fn baden_wuerttemberg_counts_the_tiles_that_are_not_cached() {
        use crate::lgl_bw::Model;
        // 100 m in Stuttgart, inside the tile 511/5403 of zone 32.
        let corner = |easting: f64, northing: f64| {
            Crs::Utm33
                .reproject(Crs::Utm32, ProjectedPoint { easting, northing })
                .unwrap()
        };
        let (low, high) = (
            corner(511_800.0, 5_403_800.0),
            corner(511_900.0, 5_403_900.0),
        );
        let bbox = BoundingBox {
            min_e: low.easting.min(high.easting),
            min_n: low.northing.min(high.northing),
            max_e: low.easting.max(high.easting),
            max_n: low.northing.max(high.northing),
        };
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let sizes = |items: &[EstimateItem]| -> Vec<(String, f64, bool, Part)> {
            items
                .iter()
                .map(|item| (item.what.clone(), item.megabytes, item.cached, item.part))
                .collect()
        };
        let items = lgl_bw_items(&RegionBox::in_region_crs(bbox), &cache);
        assert_eq!(items[0].what, "orthophoto (LGL WMS)");
        assert_eq!(items[0].part, Part::Orthophoto);
        assert_eq!(
            sizes(&items)[1..],
            [
                (
                    "terrain model (LGL DGM1)".to_string(),
                    3.5,
                    false,
                    Part::Terrain
                ),
                (
                    "surface model (LGL nDOM1)".to_string(),
                    3.5,
                    false,
                    Part::Surface
                ),
            ]
        );
        let tile = TileId {
            east_km: 511,
            north_km: 5403,
        };
        assert!(!Model::Dgm1.is_cached(&cache, tile));
        let folder = dir.path().join("lglbw").join("dgm1");
        std::fs::create_dir_all(&folder).unwrap();
        // The neighbour tile does not count for this one.
        std::fs::write(folder.join("dgm1_32_512_5403_06e2076b.tif"), b"tile").unwrap();
        assert!(!Model::Dgm1.is_cached(&cache, tile));
        std::fs::write(folder.join("dgm1_32_511_5403_06e2076b.tif"), b"tile").unwrap();
        assert!(Model::Dgm1.is_cached(&cache, tile));
        assert!(!Model::Ndom1.is_cached(&cache, tile));
        let items = lgl_bw_items(&RegionBox::in_region_crs(bbox), &cache);
        assert_eq!(
            (items[1].megabytes, items[1].cached, items[2].megabytes),
            (0.0, true, 3.5)
        );
    }
    /// Bremen: the orthophoto by the area, and 3.5 MB per 1 km tile of either model that is
    /// not in the cache yet.
    #[test]
    fn bremen_counts_the_tiles_that_are_not_cached() {
        // 100 m at the main station of Bremen, inside the tile 487/5881 of zone 32.
        let corner = |easting: f64, northing: f64| {
            Crs::Utm33
                .reproject(Crs::Utm32, ProjectedPoint { easting, northing })
                .unwrap()
        };
        let (low, high) = (
            corner(487_400.0, 5_881_600.0),
            corner(487_500.0, 5_881_700.0),
        );
        let bbox = BoundingBox {
            min_e: low.easting.min(high.easting),
            min_n: low.northing.min(high.northing),
            max_e: low.easting.max(high.easting),
            max_n: low.northing.max(high.northing),
        };
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let items = geobremen_items(&RegionBox::in_region_crs(bbox), &cache);
        let sizes: Vec<(&str, f64, bool, Part)> = items
            .iter()
            .map(|item| (item.what.as_str(), item.megabytes, item.cached, item.part))
            .collect();
        assert_eq!(sizes[0].0, "orthophoto (GeoBremen WMS)");
        assert_eq!(sizes[0].3, Part::Orthophoto);
        assert_eq!(
            sizes[1..],
            [
                ("terrain model (GeoBremen DGM1)", 3.5, false, Part::Terrain),
                ("surface model (GeoBremen DOM1)", 3.5, false, Part::Surface),
            ]
        );
        let folder = dir.path().join("geobremen").join("dom1");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("dom1_32_487_5881_06e2076b.tif"), b"tile").unwrap();
        let items = geobremen_items(&RegionBox::in_region_crs(bbox), &cache);
        assert_eq!(
            (items[1].megabytes, items[2].megabytes, items[2].cached),
            (3.5, 0.0, true)
        );
    }

    /// Bavaria: the orthophoto by the area, the two height models by their tiles, and the
    /// files of the cadastre: the LoD2 tile and the land use of the Kreis.
    #[test]
    fn bavaria_lists_its_five_downloads() {
        // 100 m in the centre of Munich, inside the tile 691/5334 of zone 32.
        let corner = |easting: f64, northing: f64| {
            Crs::Utm33
                .reproject(Crs::Utm32, ProjectedPoint { easting, northing })
                .unwrap()
        };
        let (low, high) = (
            corner(691_400.0, 5_334_600.0),
            corner(691_500.0, 5_334_700.0),
        );
        let bbox = BoundingBox {
            min_e: low.easting.min(high.easting),
            min_n: low.northing.min(high.northing),
            max_e: low.easting.max(high.easting),
            max_n: low.northing.max(high.northing),
        };
        // The same area in the CRS of the map.
        let map_box = BoundingBox {
            min_e: 691_400.0,
            min_n: 5_334_600.0,
            max_e: 691_500.0,
            max_n: 5_334_700.0,
        };
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let sizes = |items: &[EstimateItem]| -> Vec<(String, f64, bool, Part, Store)> {
            items
                .iter()
                .map(|item| {
                    (
                        item.what.clone(),
                        item.megabytes,
                        item.cached,
                        item.part,
                        item.store,
                    )
                })
                .collect()
        };
        let items = sizes(&ldbv_items(
            &RegionBox::in_region_crs(bbox),
            &map_box,
            &cache,
        ));
        assert_eq!(items[0].0, "orthophoto (LDBV WMS)");
        assert_eq!(items[0].3, Part::Orthophoto);
        let row = |what: &str, megabytes: f64, cached: bool, part: Part| {
            (what.to_string(), megabytes, cached, part, Store::Cache)
        };
        // The DOM20 is read by its blocks of 51.2 m (ADR 0141): a few of the 400 of its tile.
        let surface = items[2].clone();
        assert_eq!(
            (surface.0.as_str(), surface.2, surface.3),
            ("surface model (LDBV DOM20)", false, Part::Surface)
        );
        assert!(surface.1 > 0.0 && surface.1 < 3.0, "{surface:?}");
        assert_eq!(
            [&items[1..2], &items[3..]].concat(),
            [
                row("terrain model (LDBV DGM1)", 2.8, false, Part::Terrain),
                row("buildings (LDBV LoD2)", 40.0, false, Part::MapData),
                row("land use (LDBV)", 8.0, false, Part::MapData),
            ]
        );
        // The blocks are those under the map box the fetch reads (EPSG:25832): 100 m in the
        // north-west corner of the tile are 2 × 2 blocks.
        let corner = BoundingBox {
            min_e: 691_000.0,
            min_n: 5_334_900.0,
            max_e: 691_100.0,
            max_n: 5_335_000.0,
        };
        let surface_of = |map: &BoundingBox| {
            ldbv_items(&RegionBox::in_region_crs(bbox), map, &cache)[2].megabytes
        };
        assert!((surface_of(&corner) - 4.0 * 45.0 / 400.0).abs() < 1e-9);
        for (folder, file) in [
            ("dgm1", "691_5334-20260115.tif"),
            ("dom20", "691_5334-20260115.tif"),
            ("lod2", "690_5334-20261006.geojson"),
            ("tn", "tn_09162-20261015.zip"),
        ] {
            let folder_path = dir.path().join("ldbv").join(folder);
            std::fs::create_dir_all(&folder_path).unwrap();
            // A DOM20 copy is read for the blocks it holds: a whole copy, as cached before.
            let kept = if folder == "dom20" {
                let grid = crate::raster::GridSpec {
                    west: 691_000.0,
                    north: 5_335_000.0,
                    pixel_size: 1.0,
                    width: 1000,
                    height: 1000,
                };
                crate::sources::float_tiff::encode_float_geotiff(&crate::raster::Raster::filled(
                    grid, 500.0,
                ))
                .unwrap()
            } else {
                b"kept".to_vec()
            };
            std::fs::write(folder_path.join(file), kept).unwrap();
        }
        let items = sizes(&ldbv_items(
            &RegionBox::in_region_crs(bbox),
            &map_box,
            &cache,
        ));
        assert_eq!(
            items[1..],
            [
                row("terrain model (LDBV DGM1)", 0.0, true, Part::Terrain),
                row("surface model (LDBV DOM20)", 0.0, true, Part::Surface),
                row("buildings (LDBV LoD2)", 0.0, true, Part::MapData),
                row("land use (LDBV)", 0.0, true, Part::MapData),
            ]
        );
    }

    /// Thuringia: the orthophoto by the area, and 5 MB per 1 km tile of each height model that
    /// is not in the cache yet.
    #[test]
    fn thuringia_counts_the_tiles_that_are_not_cached() {
        // The edge between the tiles 683 and 684 near Jena, in zone 32.
        let corner = |easting: f64, northing: f64| {
            Crs::Utm33
                .reproject(Crs::Utm32, ProjectedPoint { easting, northing })
                .unwrap()
        };
        let (low, high) = (
            corner(683_950.0, 5_647_400.0),
            corner(684_050.0, 5_647_500.0),
        );
        let bbox = BoundingBox {
            min_e: low.easting.min(high.easting),
            min_n: low.northing.min(high.northing),
            max_e: low.easting.max(high.easting),
            max_n: low.northing.max(high.northing),
        };
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let heights = |items: &[EstimateItem]| -> Vec<(String, f64, bool)> {
            items[1..]
                .iter()
                .map(|item| (item.what.clone(), item.megabytes, item.cached))
                .collect()
        };
        let items = tlbg_items(&RegionBox::in_region_crs(bbox), &cache);
        assert_eq!(
            items.iter().map(|item| item.part).collect::<Vec<_>>(),
            [Part::Orthophoto, Part::Terrain, Part::Surface]
        );
        assert_eq!(
            heights(&items),
            [
                ("terrain model (TLBG DGM1)".to_string(), 10.0, false),
                ("surface model (TLBG DOM1)".to_string(), 10.0, false),
            ]
        );
        // One tile of the terrain model in the cache: the other is still to fetch.
        let folder = cache.provider_dir("tlbg").join("dgm1");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("dgm1_683_5647_2020_abc.tif"), b"x").unwrap();
        assert_eq!(
            heights(&tlbg_items(&RegionBox::in_region_crs(bbox), &cache)),
            [
                ("terrain model (TLBG DGM1)".to_string(), 5.0, false),
                ("surface model (TLBG DOM1)".to_string(), 10.0, false),
            ]
        );
        std::fs::write(folder.join("dgm1_684_5647_2014_abc.tif"), b"x").unwrap();
        assert_eq!(
            heights(&tlbg_items(&RegionBox::in_region_crs(bbox), &cache))[0],
            ("terrain model (TLBG DGM1)".to_string(), 0.0, true)
        );
    }
}
