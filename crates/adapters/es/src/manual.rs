// SPDX-License-Identifier: AGPL-3.0-or-later

//! The 2 m elevation files of the CNIG a person can download in their browser: the entries of the
//! public catalogue, and the files at hand. What a run reads is decided by the files in the
//! folders alone; the catalogue only says which ones are missing.

use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::error::{AdapterError, FetchError, TERRAIN_TILES_MD};
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_adapter_api::rasters::ManualRasterFile;
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::{decode_float_tiff_from, tiff_grid};
use freemapper_sources::raster::Raster;

use crate::rasters::{box_in_crs, boxes_intersect};

pub(crate) const HOST: &str = "centrodedescargas.cnig.es";
pub(crate) const FILES: &str =
    "https://centrodedescargas.cnig.es/CentroDescargas/archivosTotalesSerieVisor";
/// The folder in the project that 0.36.0 and 0.37.0 also named; files there still serve.
const FORMER_DIR: &str = "data/second-coverage";
/// The list those versions wrote beside `terrain-tiles.md`.
pub(crate) const FORMER_LIST: &str = "second-coverage-tiles.md";
/// A power of two, so that a size exactly at the tolerance is exact in a float.
const CELL_TOLERANCE_M: f64 = 1.0 / 64.0;
const DETAIL: &str = "https://centrodedescargas.cnig.es/CentroDescargas/detalleArchivo?sec=";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Product {
    Terrain,
    Surface,
}

impl Product {
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Terrain => "MDT02",
            Self::Surface => "MDS02",
        }
    }

    pub(crate) fn folder(self) -> &'static str {
        match self {
            Self::Terrain => "mdt02",
            Self::Surface => "mds02",
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Tile {
    pub name: String,
    pub page: String,
    pub megabytes: f64,
}

fn cell<'a>(row: &'a str, label: &str) -> Option<&'a str> {
    let (_, after_label) = row.split_once(label)?;
    let (td, _) = after_label.split_once("</td>")?;
    let (last_div, _) = td.rsplit_once("</div>")?;
    let (_, text) = last_div.rsplit_once('>')?;
    Some(text.trim())
}

pub(crate) fn parse_catalogue(html: &str, product: Product) -> Vec<Tile> {
    // The peninsula and the Balearic Islands, and the Canary Islands.
    let prefixes = ["ETRS89", "REGCAN95"].map(|frame| format!("{}-{frame}-", product.code()));
    html.split("</tr>")
        .filter_map(|row| {
            let name = cell(row, "data-th=\"Nombre\"")?;
            if !prefixes.iter().any(|prefix| name.starts_with(prefix))
                || !name.to_ascii_lowercase().ends_with(".tif")
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            {
                return None;
            }
            let (_, rest) = row.split_once("href=\"./detalleArchivo?sec=")?;
            let (id, _) = rest.split_once('"')?;
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let megabytes: f64 = cell(row, "data-th=\"Tamaño&nbsp;(MB)\"")?
                .replace(',', ".")
                .parse()
                .ok()?;
            (megabytes.is_finite() && megabytes > 0.0).then(|| Tile {
                name: name.to_owned(),
                page: format!("{DETAIL}{id}"),
                megabytes,
            })
        })
        .collect()
}

fn search_polygon(bbox: &BoundingBox, crs: Crs) -> Option<String> {
    let b = bbox.buffered(4.0);
    let ring = [
        (b.min_e, b.min_n),
        (b.max_e, b.min_n),
        (b.max_e, b.max_n),
        (b.min_e, b.max_n),
        (b.min_e, b.min_n),
    ]
    .into_iter()
    .map(|(easting, northing)| {
        crs.inverse(ProjectedPoint { easting, northing })
            .map(|p| [p.lon, p.lat])
    })
    .collect::<Option<Vec<_>>>()?;
    Some(
        serde_json::json!({
            "type": "FeatureCollection",
            "features": [{"type":"Feature","geometry":{"type":"Polygon","coordinates":[ring]}}]
        })
        .to_string(),
    )
}

pub(crate) fn catalogue(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
    product: Product,
) -> Result<Vec<Tile>, FetchError> {
    let Some(geometry) = search_polygon(bbox, crs) else {
        return Ok(Vec::new());
    };
    let bytes = fetcher.post_form(
        FILES,
        &[
            ("codAgr", "MOMDT"),
            ("codSerie", product.code()),
            ("numPagina", "1"),
            ("totalArchivos", "100"),
            ("coordenadas", &geometry),
        ],
    )?;
    let html = String::from_utf8_lossy(&bytes);
    Ok(parse_catalogue(&html, product))
}

fn folder(cache: &CacheDir, product: Product) -> PathBuf {
    cache.provider_dir("spain").join(product.folder())
}

/// The catalogue and the browser download can use different separators and letter case.
fn normalized(name: &str) -> String {
    name.replace('_', "-").to_ascii_lowercase()
}

/// The zone in a [`normalized`] file name. The metres of REGCAN95 / UTM 28 agree with those of
/// ETRS89 / UTM 28 to well under a metre.
fn tile_crs(normalized: &str) -> Option<Crs> {
    let mut parts = normalized.split('-').skip(1);
    match (parts.next()?, parts.next()?) {
        ("regcan95", "h28" | "hu28") => Some(Crs::Utm28),
        ("etrs89", "h29" | "hu29") => Some(Crs::Utm29),
        ("etrs89", "h30" | "hu30") => Some(Crs::Utm30),
        ("etrs89", "h31" | "hu31") => Some(Crs::Utm31),
        _ => None,
    }
}

/// A file of a product at hand.
#[derive(Debug, PartialEq)]
pub(crate) struct LocalTile {
    /// The [`normalized`] name.
    name: String,
    pub path: PathBuf,
    pub crs: Crs,
}

/// The files of `product` in the cache and in the former folder of the project `root`, by name;
/// a file in both counts once, from the cache.
pub(crate) fn local_tiles(
    cache: &CacheDir,
    root: Option<&Path>,
    product: Product,
) -> Vec<LocalTile> {
    let former = root.map(|root| root.join(FORMER_DIR).join(product.folder()));
    let prefix = format!("{}-", product.folder());
    let mut tiles: Vec<LocalTile> = Vec::new();
    for folder in std::iter::once(folder(cache, product)).chain(former) {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect();
        paths.sort();
        for path in paths {
            let Some(name) = path.file_name().and_then(|n| n.to_str()).map(normalized) else {
                continue;
            };
            if name.starts_with(&prefix)
                && name.ends_with(".tif")
                && let Some(crs) = tile_crs(&name)
                && tiles.iter().all(|tile| tile.name != name)
            {
                tiles.push(LocalTile { name, path, crs });
            }
        }
    }
    tiles.sort_by(|a, b| a.name.cmp(&b.name));
    tiles
}

/// The files of the catalogue that are not at hand.
pub(crate) fn missing(
    cache: &CacheDir,
    product: Product,
    tiles: &[Tile],
    local: &[LocalTile],
) -> Vec<ManualRasterFile> {
    let folder = folder(cache, product);
    tiles
        .iter()
        .filter(|tile| {
            let name = normalized(&tile.name);
            local.iter().all(|local| local.name != name)
        })
        .map(|tile| ManualRasterFile {
            name: tile.name.clone(),
            page: tile.page.clone(),
            folder: std::path::absolute(&folder).unwrap_or_else(|_| folder.clone()),
            megabytes: tile.megabytes,
        })
        .collect()
}

fn is_two_metre_cell(pixel_size: f64) -> bool {
    (pixel_size - 2.0).abs() <= CELL_TOLERANCE_M
}

/// The heights of `tile` when it lies under `bbox` (in `crs`). The cache holds the sheets of every
/// map, so the grid is read first and the pixels only of a sheet that counts.
pub(crate) fn read_tile(
    tile: &LocalTile,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Option<Raster<f32>>, String> {
    let open = || {
        std::fs::File::open(&tile.path)
            .map(std::io::BufReader::new)
            .map_err(|error| error.to_string())
    };
    let grid = tiff_grid(open()?)?;
    if !box_in_crs(bbox, crs, tile.crs).is_some_and(|b| boxes_intersect(&b, &grid.bounds())) {
        return Ok(None);
    }
    if !is_two_metre_cell(grid.pixel_size) {
        return Err(format!("{} m pixels instead of 2 m", grid.pixel_size));
    }
    decode_float_tiff_from(open()?).map(Some)
}

pub(crate) fn write_list(root: &Path, missing: &[ManualRasterFile]) -> Result<(), AdapterError> {
    let path = root.join(TERRAIN_TILES_MD);
    if missing.is_empty() {
        freemapper_fs::remove_inside(root, &path);
        return Ok(());
    }
    let total: f64 = missing.iter().map(|file| file.megabytes).sum();
    let mut text = format!("# CNIG · MDT02 / MDS02\n\nTotal: {total:.1} MB.\n\n");
    for file in missing {
        text.push_str(&format!(
            "- [{}]({}) ({:.2} MB) → `{}`\n",
            file.name,
            file.page,
            file.megabytes,
            file.folder.display()
        ));
    }
    text.push_str("\nDownload the files in your browser and run freemapper again.\n\n");
    text.push_str("Dateien im Browser herunterladen und freemapper erneut ausführen.\n");
    freemapper_adapter_api::fetch::write_inside(root, &path, text.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalogue_names_only_etrs89_files_with_their_details_and_sizes() {
        for (product, html, name, sec, megabytes) in [
            (
                Product::Terrain,
                include_str!("../tests/fixtures/mdt02-catalogue.html"),
                "MDT02-ETRS89-HU30-0483-1-COB2.TIF",
                "10409926",
                79.93,
            ),
            (
                Product::Surface,
                include_str!("../tests/fixtures/mds02-catalogue.html"),
                "MDS02-ETRS89-H30-PM-2-0483-1.TIF",
                "11610332",
                76.85,
            ),
        ] {
            let tiles = parse_catalogue(html, product);
            assert_eq!(
                tiles,
                [Tile {
                    name: name.to_owned(),
                    page: format!("{DETAIL}{sec}"),
                    megabytes
                }]
            );
        }
    }

    #[test]
    fn the_catalogue_rejects_malformed_names_ids_and_sizes() {
        let row = |name: &str, id: &str, size: &str| {
            format!(
                r#"<tr><td data-th="Nombre"><div>{name}</div></td><td data-th="Tamaño&nbsp;(MB)"><div>{size}</div></td><a href="./detalleArchivo?sec={id}">Details</a></tr>"#
            )
        };
        let html = [
            row("MDT02-ETRS89-HU30-0483-1.TIF", "123", "1,5"),
            row("MDT02-ETRS89-HU30-0483-1.TIF?x", "123", "1.5"),
            row("MDT02-ETRS89-HU30-0483-1?.TIF", "123", "1.5"),
            row("MDT02-ETRS89-HU30-0483-1.TIF", "12x", "1.5"),
            row("MDT02-ETRS89-HU30-0483-1.TIF", "123", "0"),
            row("MDT02-ETRS89-HU30-0483-1.TIF", "123", "NaN"),
        ]
        .join("\n");
        assert_eq!(
            parse_catalogue(&html, Product::Terrain),
            [Tile {
                name: "MDT02-ETRS89-HU30-0483-1.TIF".to_owned(),
                page: format!("{DETAIL}123"),
                megabytes: 1.5,
            }]
        );
    }

    #[test]
    fn the_catalogue_names_the_files_of_the_canary_islands() {
        let html = r#"<tr><td data-th="Nombre"><div>MDS02-REGCAN95-H28-PM-2-1089-3.TIF</div></td><td data-th="Tamaño&nbsp;(MB)"><div>9.5</div></td><td><a href="./detalleArchivo?sec=7">Detalles</a></td></tr>"#;
        assert_eq!(parse_catalogue(html, Product::Surface).len(), 1);
        assert_eq!(parse_catalogue(html, Product::Terrain).len(), 0);
    }

    #[test]
    fn products_keep_separate_cache_folders_and_tile_names_select_their_utm_zone() {
        assert_eq!(Product::Terrain.folder(), "mdt02");
        assert_eq!(Product::Surface.folder(), "mds02");
        for (name, expected) in [
            ("MDT02-ETRS89-H29-0483.TIF", Some(Crs::Utm29)),
            ("MDT02-ETRS89-HU29-0483.TIF", Some(Crs::Utm29)),
            ("MDS02_ETRS89_H30_PM-2_0483-1.tif", Some(Crs::Utm30)),
            ("MDT02-ETRS89-HU30-0483.TIF", Some(Crs::Utm30)),
            ("MDT02-ETRS89-H31-0483.TIF", Some(Crs::Utm31)),
            ("MDT02-ETRS89-HU31-0483.TIF", Some(Crs::Utm31)),
            ("MDT02-REGCAN95-HU28-1089-3-COB2.TIF", Some(Crs::Utm28)),
            ("MDS02-REGCAN95-H28-PM-2-1089-3.TIF", Some(Crs::Utm28)),
            ("MDT02-ETRS89-HU32-0483.TIF", None),
            ("MDT02-WGS84-0483-1-COB2.TIF", None),
        ] {
            assert_eq!(tile_crs(&normalized(name)), expected, "{name}");
        }
    }

    #[test]
    fn the_files_at_hand_are_those_of_the_product_and_each_counts_once_from_the_cache() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let project = scratch.path().join("project");
        let in_cache = folder(&cache, Product::Terrain);
        let former = project.join(FORMER_DIR).join("mdt02");
        for (folder, name) in [
            (&in_cache, "MDT02_ETRS89_HU30_0483-1-COB2.tif"),
            (&in_cache, "MDT02-ETRS89-HU30-0483-3-COB2.TIF.part"),
            (&in_cache, "MDT02-WGS84-0483-1-COB2.TIF"),
            (&in_cache, "MDS02-ETRS89-H30-PM-2-0483-1.TIF"),
            (&former, "MDT02-ETRS89-HU30-0483-1-COB2.TIF"),
            (&former, "MDT02-ETRS89-HU30-0482-4-COB2.TIF"),
        ] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        let paths = |root| -> Vec<PathBuf> {
            local_tiles(&cache, root, Product::Terrain)
                .into_iter()
                .map(|tile| tile.path)
                .collect()
        };
        assert_eq!(
            paths(Some(&project)),
            [
                former.join("MDT02-ETRS89-HU30-0482-4-COB2.TIF"),
                in_cache.join("MDT02_ETRS89_HU30_0483-1-COB2.tif"),
            ]
        );
        assert_eq!(
            paths(None),
            [in_cache.join("MDT02_ETRS89_HU30_0483-1-COB2.tif")]
        );
    }

    #[test]
    fn the_cell_size_limit_holds_at_its_edge() {
        assert!(is_two_metre_cell(2.0));
        assert!(is_two_metre_cell(2.0 + CELL_TOLERANCE_M));
        assert!(is_two_metre_cell(2.0 - CELL_TOLERANCE_M));
        assert!(!is_two_metre_cell(2.0 + 2.0 * CELL_TOLERANCE_M));
        assert!(!is_two_metre_cell(2.0 - 2.0 * CELL_TOLERANCE_M));
    }
}
