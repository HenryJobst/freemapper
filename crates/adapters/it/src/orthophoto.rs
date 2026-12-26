// SPDX-License-Identifier: AGPL-3.0-or-later

//! The orthophoto of Emilia-Romagna: the flights the region publishes under CC BY 4.0, each a
//! WMS of its own that is transparent off its flight. The newest lies on top; where none covers
//! the map the image stays white, and without any pixel the map has no orthophoto. The AGEA
//! orthophotos cover everything but are of restricted use (ADR 0289).

use std::borrow::Cow;
use std::cell::Cell;
use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries, one_line, write_inside};
use freemapper_adapter_api::note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::raster::GridSpec;
use freemapper_sources::raster_fetch::{drop_wms_orthophoto, fetch_orthophoto_with};
use freemapper_sources::wms::{ORTHOPHOTO_PIXEL_M, WmsService, png_pieces, xml_message};
use image::{Rgb, RgbImage, RgbaImage};

/// MB of the orthophoto per km², as it is downloaded.
pub const MB_PER_KM2: f64 = 8.0;

/// The most pixels of one GetMap per side.
const MAX_PX: u32 = 2048;

/// The side of the image that tells which flights lie under the map.
const PROBE_PX: f64 = 256.0;

/// The services and their layers, newest first.
pub const FLIGHTS: [(&str, &str); 5] = [
    ("comune_bo_2023_rgb", "Comune_BO_2023_RGB"),
    ("comune_mo_2024_rgb", "Comune_MO_2024_RGB"),
    ("rer2025_26_rgb", "RER2025_26_RGB"),
    ("rer2023_24_rgb", "RER2023_24_RGB"),
    ("rer2022_rgb", "RER2022_RGB"),
];

fn service(name: &str, layer: &str) -> WmsService {
    WmsService {
        url: Cow::Owned(format!(
            "https://servizigis.regione.emilia-romagna.it/wms/{name}"
        )),
        layer: Cow::Owned(layer.to_string()),
        crs: Crs::Utm32,
        extra: Cow::Borrowed("&TRANSPARENT=TRUE"),
        max_px: MAX_PX,
    }
}

/// One GetMap answer as an image of the pixels of `piece`. A WMS reports errors as HTTP 200 with
/// an XML document.
fn image_of(fetcher: &dyn Fetcher, piece: &GridSpec, url: &str) -> Result<RgbaImage, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    get_with_retries(fetcher, url, |bytes| {
        if let Some(message) =
            xml_message(&String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]))
        {
            return Ok(Err(refused(format!(
                "the WMS answered with an error: {message}"
            ))));
        }
        let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .map_err(|e| {
                let start = one_line(&String::from_utf8_lossy(&bytes[..bytes.len().min(80)]), 80);
                refused(format!("not a PNG ({e}): {start}"))
            })?
            .into_rgba8();
        if (image.width(), image.height()) != (piece.width, piece.height) {
            return Ok(Err(refused(format!(
                "{} × {} pixels instead of {} × {}",
                image.width(),
                image.height(),
                piece.width,
                piece.height
            ))));
        }
        Ok(Ok(image))
    })?
}

/// The flights with a pixel inside `bbox`, asked with one small image each.
fn flights_under(fetcher: &dyn Fetcher, bbox: &BoundingBox) -> Result<Vec<WmsService>, FetchError> {
    let side = (bbox.max_e - bbox.min_e).max(bbox.max_n - bbox.min_n);
    let probe = GridSpec::covering(bbox, (side / PROBE_PX).max(ORTHOPHOTO_PIXEL_M).ceil());
    let mut found = Vec::new();
    for (name, layer) in FLIGHTS {
        let service = service(name, layer);
        for (piece, url) in png_pieces(&service, &probe) {
            if image_of(fetcher, &piece, &url)?.pixels().any(|p| p[3] > 0) {
                found.push(service);
                break;
            }
        }
    }
    Ok(found)
}

/// The mosaic of the flights over `grid`, white where none has a pixel, and the number of such
/// pixels.
pub fn mosaic(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    grid: &GridSpec,
) -> Result<(RgbImage, u64), FetchError> {
    let flights = flights_under(fetcher, bbox)?;
    let white = Rgb([255, 255, 255]);
    let mut image = RgbImage::from_pixel(grid.width, grid.height, white);
    let mut covered = vec![false; grid.width as usize * grid.height as usize];
    for (at, service) in flights.iter().enumerate() {
        for (piece, url) in png_pieces(service, grid) {
            let x0 = ((piece.west - grid.west) / grid.pixel_size).round() as u32;
            let y0 = ((grid.north - piece.north) / grid.pixel_size).round() as u32;
            let index =
                |x: u32, y: u32| (y0 + y) as usize * grid.width as usize + (x0 + x) as usize;
            // A newer flight may hold every pixel of the piece already.
            if at > 0 && (0..piece.height).all(|y| (0..piece.width).all(|x| covered[index(x, y)])) {
                continue;
            }
            for (x, y, p) in image_of(fetcher, &piece, &url)?.enumerate_pixels() {
                if p[3] == u8::MAX && !covered[index(x, y)] {
                    covered[index(x, y)] = true;
                    image.put_pixel(x0 + x, y0 + y, Rgb([p[0], p[1], p[2]]));
                }
            }
        }
    }
    let empty = covered.iter().filter(|c| !**c).count() as u64;
    Ok((image, empty))
}

/// `part` of `all` in thousandths, rounded up: a single pixel is not nothing.
fn permille(part: u64, all: u64) -> u64 {
    (part * 1000).div_ceil(all)
}

/// The orthophoto of `bbox` into the project folder, or none where no flight covers the map.
pub fn fetch(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
) -> Result<(), AdapterError> {
    // Offline without a record, the run that fetched the terrain found no flight here; with the
    // record of another area, the check below asks for a fetch.
    if env.mode == FetchMode::Offline && project.records().orthophoto.is_none() {
        return Ok(());
    }
    let uncovered = Cell::new(0);
    let download = |fetcher: &dyn Fetcher, bbox: &BoundingBox, root: &Path, out: &Path| {
        let grid = GridSpec::covering(bbox, ORTHOPHOTO_PIXEL_M);
        let (image, empty) = mosaic(fetcher, bbox, &grid)?;
        let pixels = u64::from(grid.width) * u64::from(grid.height);
        if empty == pixels {
            return Err(FetchError::NotFound(NOTHING.to_string()));
        }
        uncovered.set(permille(empty, pixels));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
            .encode(
                image.as_raw(),
                image.width(),
                image.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| FetchError::Io(out.to_path_buf(), std::io::Error::other(e)))?;
        write_inside(root, out, &jpeg)?;
        write_inside(
            root,
            &out.with_extension("jgw"),
            grid.world_file().as_bytes(),
        )
    };
    let fetched = fetch_orthophoto_with(
        env,
        project,
        bbox,
        ("WMS", "Regione Emilia-Romagna", &|| None, None),
        &download,
    );
    match fetched {
        Err(AdapterError::Fetch(FetchError::NotFound(what))) if what == NOTHING => {
            // `derive` says that the map has no orthophoto.
            drop_wms_orthophoto(project);
            Ok(())
        }
        other => {
            if uncovered.get() > 0 {
                (env.progress)(note!(
                    "warning-orthophoto-rer-share",
                    percent = format!("{:.1}", uncovered.get() as f64 / 10.0)
                ));
            }
            other
        }
    }
}

/// What the download says when no flight has a pixel.
const NOTHING: &str = "an orthophoto of the map area";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{TestProject, with_env_notes};
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::raster_fetch::WMS_ORTHOPHOTO_RELPATH;
    use image::Rgba;
    use std::io::Cursor;

    /// 10 m: 50 pixels of the orthophoto, 10 of the probe.
    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 686_000.0,
            min_n: 4_929_000.0,
            max_e: 686_010.0,
            max_n: 4_929_010.0,
        }
    }

    fn grid() -> GridSpec {
        GridSpec::covering(&area(), ORTHOPHOTO_PIXEL_M)
    }

    fn png(piece: &GridSpec, pixel: impl Fn(u32) -> [u8; 4]) -> Vec<u8> {
        let image = RgbaImage::from_fn(piece.width, piece.height, |x, _| Rgba(pixel(x)));
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    const EMPTY: [u8; 4] = [255, 255, 255, 0];
    const RED: [u8; 4] = [200, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 200, 255];

    /// Every flight answers both requests, the probe and the image; `west` and `east` give the
    /// pixels of the two halves for each flight by its place in [`FLIGHTS`].
    fn serve(fetcher: &MapFetcher, halves: impl Fn(usize) -> ([u8; 4], [u8; 4])) {
        let probe = GridSpec::covering(&area(), 1.0);
        for (at, (name, layer)) in FLIGHTS.into_iter().enumerate() {
            let (west, east) = halves(at);
            for grid in [probe, grid()] {
                for (piece, url) in png_pieces(&service(name, layer), &grid) {
                    let half = piece.width / 2;
                    fetcher.insert(&url, png(&piece, |x| if x < half { west } else { east }));
                }
            }
        }
    }

    #[test]
    fn the_request_asks_for_a_transparent_png() {
        let (_, url) = png_pieces(&service(FLIGHTS[3].0, FLIGHTS[3].1), &grid()).remove(0);
        assert!(
            url.starts_with("https://servizigis.regione.emilia-romagna.it/wms/rer2023_24_rgb?")
        );
        for part in [
            "LAYERS=RER2023_24_RGB",
            "CRS=EPSG:25832",
            "FORMAT=image/png",
            "TRANSPARENT=TRUE",
        ] {
            assert!(url.contains(part), "{url}");
        }
    }

    #[test]
    fn newer_flights_lie_over_older_ones() {
        let fetcher = MapFetcher::default();
        serve(&fetcher, |at| match at {
            0 => (RED, EMPTY),
            3 => (BLUE, BLUE),
            _ => (EMPTY, EMPTY),
        });
        let (image, empty) = mosaic(&fetcher, &area(), &grid()).unwrap();
        assert_eq!(empty, 0);
        assert_eq!(image.get_pixel(0, 0).0, [200, 0, 0]);
        assert_eq!(image.get_pixel(49, 49).0, [0, 0, 200]);
        // Five probes and the image of the two flights that have pixels here.
        assert_eq!(fetcher.log.borrow().len(), 7);
    }

    #[test]
    fn a_full_piece_asks_no_older_flight() {
        let fetcher = MapFetcher::default();
        serve(&fetcher, |_| (RED, RED));
        mosaic(&fetcher, &area(), &grid()).unwrap();
        assert_eq!(fetcher.log.borrow().len(), 6);
    }

    #[test]
    fn uncovered_pixels_are_white_and_warned_with_their_share() {
        let fetcher = MapFetcher::default();
        serve(&fetcher, |at| {
            if at == 3 {
                (BLUE, EMPTY)
            } else {
                (EMPTY, EMPTY)
            }
        });
        let (image, empty) = mosaic(&fetcher, &area(), &grid()).unwrap();
        assert_eq!(image.get_pixel(49, 0).0, [255, 255, 255]);
        assert_eq!(empty, 1250);

        let dir = tempfile::tempdir().unwrap();
        let mut project = TestProject {
            dir: dir.path().to_path_buf(),
            ..TestProject::default()
        };
        let (result, notes) = with_env_notes(&fetcher, |env| fetch(env, &mut project, &area()));
        result.unwrap();
        assert!(
            notes.iter().any(|n| n == "warning-orthophoto-rer-share"),
            "{notes:?}"
        );
        assert!(project.orthophoto.is_some());
        assert!(dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
    }

    #[test]
    fn without_any_flight_there_is_no_orthophoto() {
        let fetcher = MapFetcher::default();
        serve(&fetcher, |_| (EMPTY, EMPTY));
        let dir = tempfile::tempdir().unwrap();
        let mut project = TestProject {
            dir: dir.path().to_path_buf(),
            ..TestProject::default()
        };
        let (result, notes) = with_env_notes(&fetcher, |env| fetch(env, &mut project, &area()));
        result.unwrap();
        assert!(
            !notes.iter().any(|n| n == "warning-orthophoto-rer-share"),
            "{notes:?}"
        );
        assert!(project.orthophoto.is_none());
        assert!(!dir.path().join(WMS_ORTHOPHOTO_RELPATH).exists());
    }

    #[test]
    fn offline_a_map_without_an_orthophoto_stays_without_one() {
        let fetcher = MapFetcher::default();
        let mut project = TestProject::default();
        let (result, _) = with_env_notes(&fetcher, |env| {
            env.mode = FetchMode::Offline;
            fetch(env, &mut project, &area())
        });
        result.unwrap();
        assert!(project.orthophoto.is_none());
        assert_eq!(fetcher.log.borrow().len(), 0);
    }

    #[test]
    fn the_uncovered_share_is_rounded_up() {
        assert_eq!(permille(1250, 2500), 500);
        assert_eq!(permille(1, 1_000_000), 1);
        assert_eq!(permille(0, 7), 0);
    }

    #[test]
    fn a_full_cover_has_no_warning() {
        let fetcher = MapFetcher::default();
        serve(&fetcher, |_| (RED, RED));
        let dir = tempfile::tempdir().unwrap();
        let mut project = TestProject {
            dir: dir.path().to_path_buf(),
            ..TestProject::default()
        };
        let (result, notes) = with_env_notes(&fetcher, |env| fetch(env, &mut project, &area()));
        result.unwrap();
        assert!(
            notes.iter().all(|n| !n.starts_with("warning-")),
            "{notes:?}"
        );
    }

    #[test]
    fn a_service_that_is_gone_is_an_error() {
        let fetcher = MapFetcher::default();
        let dir = tempfile::tempdir().unwrap();
        let mut project = TestProject {
            dir: dir.path().to_path_buf(),
            ..TestProject::default()
        };
        let (result, _) = with_env_notes(&fetcher, |env| fetch(env, &mut project, &area()));
        assert!(result.is_err());
    }

    #[test]
    fn the_probe_covers_the_longer_side_with_256_pixels() {
        for (east, north, size) in [
            (1000.0, 100.0, "WIDTH=250&HEIGHT=25&"),
            (100.0, 1000.0, "WIDTH=25&HEIGHT=250&"),
        ] {
            let fetcher = MapFetcher::default();
            let bbox = BoundingBox {
                max_e: 686_000.0 + east,
                max_n: 4_929_000.0 + north,
                ..area()
            };
            assert!(flights_under(&fetcher, &bbox).is_err());
            let url = fetcher.log.borrow()[0].clone();
            assert!(url.contains(size), "{url}");
        }
    }

    #[test]
    fn a_large_map_is_put_together_from_its_pieces() {
        // 500 m are 2500 px, more than one GetMap holds, in either direction.
        for (east, north) in [(500.0, 10.0), (10.0, 500.0)] {
            let bbox = BoundingBox {
                max_e: 686_000.0 + east,
                max_n: 4_929_000.0 + north,
                ..area()
            };
            let grid = GridSpec::covering(&bbox, ORTHOPHOTO_PIXEL_M);
            let probe = GridSpec::covering(&bbox, 2.0);
            let fetcher = MapFetcher::default();
            for (name, layer) in FLIGHTS {
                for (piece, url) in png_pieces(&service(name, layer), &probe) {
                    fetcher.insert(&url, png(&piece, |_| RED));
                }
                for (piece, url) in png_pieces(&service(name, layer), &grid) {
                    let first = piece.west == grid.west && piece.north == grid.north;
                    fetcher.insert(&url, png(&piece, |_| if first { RED } else { BLUE }));
                }
            }
            let (image, empty) = mosaic(&fetcher, &bbox, &grid).unwrap();
            assert_eq!(empty, 0);
            assert_eq!(image.get_pixel(0, 0).0, [200, 0, 0]);
            assert_eq!(
                image.get_pixel(grid.width - 1, grid.height - 1).0,
                [0, 0, 200]
            );
        }
    }

    #[test]
    fn an_error_of_the_service_is_an_error_with_its_text() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://servizigis.regione.emilia-romagna.it/wms/",
            b"<?xml version=\"1.0\"?><ServiceExceptionReport><ServiceException>no such layer</ServiceException></ServiceExceptionReport>".to_vec(),
        );
        let error = mosaic(&fetcher, &area(), &grid()).unwrap_err().to_string();
        assert!(error.contains("no such layer"), "{error}");
    }
}
