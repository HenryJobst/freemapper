// SPDX-License-Identifier: AGPL-3.0-or-later

//! Public CNIG catalogue entries for raster files a person can download in their browser.

use std::path::{Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::error::{AdapterError, FetchError, TERRAIN_TILES_MD};
use freemapper_adapter_api::fetch::Fetcher;
use freemapper_adapter_api::rasters::ManualRasterFile;
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::decode_float_tiff_from;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::warp::{Resample, sample};

pub(crate) const HOST: &str = "centrodedescargas.cnig.es";
const FILES: &str = "https://centrodedescargas.cnig.es/CentroDescargas/archivosTotalesSerieVisor";
const SOURCE_CELL_M: f64 = 2.0;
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
    let prefix = format!("{}-ETRS89-", product.code());
    html.split("</tr>")
        .filter_map(|row| {
            let name = cell(row, "data-th=\"Nombre\"")?;
            if !name.starts_with(&prefix)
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
    if crs == Crs::Utm28 {
        return Ok(Vec::new());
    }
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

/// The catalogue and browser download can use different separators and letter case.
fn tile_path(folder: &Path, name: &str) -> Option<PathBuf> {
    let exact = folder.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    let normalize = |name: &str| name.replace('_', "-").to_ascii_lowercase();
    let expected = normalize(name);
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| normalize(name) == expected)
        })
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .min()
}

pub(crate) fn missing(cache: &CacheDir, product: Product, tiles: &[Tile]) -> Vec<ManualRasterFile> {
    let folder = folder(cache, product);
    tiles
        .iter()
        .filter(|tile| tile_path(&folder, &tile.name).is_none())
        .map(|tile| ManualRasterFile {
            name: tile.name.clone(),
            page: tile.page.clone(),
            folder: std::path::absolute(&folder).unwrap_or_else(|_| folder.clone()),
            megabytes: tile.megabytes,
        })
        .collect()
}

fn tile_crs(name: &str) -> Option<Crs> {
    let zone = name.split('-').nth(2)?;
    match zone {
        "H29" | "HU29" => Some(Crs::Utm29),
        "H30" | "HU30" => Some(Crs::Utm30),
        "H31" | "HU31" => Some(Crs::Utm31),
        _ => None,
    }
}

/// Read complete 2 m coverage into the map grid, one file at a time.
pub(crate) fn raster(
    cache: &CacheDir,
    product: Product,
    tiles: &[Tile],
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Option<Raster<f32>>, AdapterError> {
    let folder = folder(cache, product);
    let Some(paths) = tiles
        .iter()
        .map(|tile| tile_path(&folder, &tile.name))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(None);
    };
    if paths.is_empty() {
        return Ok(None);
    }
    let grid = GridSpec::covering(bbox, 1.0);
    let mut result = Raster::filled(grid, f32::NAN);
    for (tile, path) in tiles.iter().zip(paths) {
        let invalid = |message| {
            AdapterError::Io(
                path.clone(),
                std::io::Error::new(std::io::ErrorKind::InvalidData, message),
            )
        };
        let zone = tile_crs(&tile.name).ok_or_else(|| invalid("unknown UTM zone".to_owned()))?;
        let file =
            std::fs::File::open(&path).map_err(|error| AdapterError::Io(path.clone(), error))?;
        let source = decode_float_tiff_from(std::io::BufReader::new(file)).map_err(invalid)?;
        if (source.grid.pixel_size - SOURCE_CELL_M).abs() > 0.001 {
            return Err(invalid(format!("expected {SOURCE_CELL_M} m pixels")));
        }
        let bounds = source.grid.bounds();
        for row in 0..grid.height {
            for col in 0..grid.width {
                if result.get(col, row).is_finite() {
                    continue;
                }
                let at = ProjectedPoint {
                    easting: grid.west + (f64::from(col) + 0.5) * grid.pixel_size,
                    northing: grid.north - (f64::from(row) + 0.5) * grid.pixel_size,
                };
                if let Some(p) = zone.reproject(crs, at)
                    && (bounds.min_e..bounds.max_e).contains(&p.easting)
                    && (bounds.min_n..bounds.max_n).contains(&p.northing)
                    && let Some(z) = sample(&source, p.easting, p.northing, Resample::Bilinear)
                    && z.is_finite()
                {
                    result.set(col, row, z);
                }
            }
        }
    }
    Ok(result.data.iter().all(|z| z.is_finite()).then_some(result))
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
    fn products_keep_separate_cache_folders_and_tile_names_select_their_utm_zone() {
        assert_eq!(Product::Terrain.folder(), "mdt02");
        assert_eq!(Product::Surface.folder(), "mds02");
        for (name, expected) in [
            ("MDT02-ETRS89-H29-0483.TIF", Some(Crs::Utm29)),
            ("MDT02-ETRS89-HU29-0483.TIF", Some(Crs::Utm29)),
            ("MDT02-ETRS89-H30-0483.TIF", Some(Crs::Utm30)),
            ("MDT02-ETRS89-HU30-0483.TIF", Some(Crs::Utm30)),
            ("MDT02-ETRS89-H31-0483.TIF", Some(Crs::Utm31)),
            ("MDT02-ETRS89-HU31-0483.TIF", Some(Crs::Utm31)),
            ("MDT02-ETRS89-HU32-0483.TIF", None),
        ] {
            assert_eq!(tile_crs(name), expected, "{name}");
        }
    }
}
