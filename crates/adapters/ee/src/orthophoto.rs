// SPDX-License-Identifier: AGPL-3.0-or-later

//! The orthophoto of Estonia: the sheets of 1 km of the built-up areas (0.1 m) where the portal
//! has them, else the sheets of 5 km of the whole country (0.2 m), which also stand in for a sheet
//! of 1 km flown more than three years before them (ADR 0321). Each is a ZIP with a JPEG
//! tiled GeoTIFF in L-EST97; the TIFF is unpacked into the cache, read window by window and
//! warped onto the grid of the map at 0.2 m.

use std::path::{Component, Path, PathBuf};

use freemapper_adapter_api::cache::CacheDir;
use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, write_inside};
use freemapper_adapter_api::note::Note;
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::cache_tiles;
use freemapper_sources::orto::{OrtoError, Sheet, geo_double, geo_short, projected_epsg};
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::wms::ORTHOPHOTO_PIXEL_M;
use freemapper_sources::zip_range::{find_member, read_members, stream_member};
use image::RgbImage;

use crate::lest;
use crate::rasters::{PROVIDER, refused};
use crate::sheets::{Photo, Product, file_url, list_url, newest_photo, sheet_1km, sheets_under};

/// The side of a piece of the image that is filled at once, in pixels: 200 m, so that the window
/// read from a sheet stays small.
const CHUNK_PX: u32 = 1000;
/// The finest pixel read, the 0.1 m of the built-up sheets (with room for rounding).
const FINEST_M: f64 = 0.099;
/// The margin of a window read from a sheet, in metres.
const MARGIN_M: f64 = 1.0;
const JPEG_QUALITY: u8 = 90;
/// What the portal writes where a sheet was not flown: exact black, which the flown part of a
/// photo does not hold.
const NOT_FLOWN: [u8; 3] = [0; 3];
/// The ground in black from which a built-up sheet counts as having a gap, in square metres.
const GAP_M2: f64 = 10.0;
/// L-EST97.
const EPSG: u32 = 3301;

/// One sheet of the orthophoto of a map area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub product: Product,
    pub sheet: String,
    pub photo: Photo,
}

/// The sheets to read for `area` (in L-EST97): the built-up sheet of 1 km where there is one, not
/// more than three years older than the sheet of 5 km; else that one. The sharper sheets come first.
pub fn plan(fetcher: &dyn Fetcher, area: &BoundingBox) -> Result<Vec<Planned>, FetchError> {
    let mut out = Vec::new();
    let mut parents: Vec<(String, Option<Photo>)> = Vec::new();
    let mut rest: Vec<Planned> = Vec::new();
    for (sheet, e, n) in sheets_under(area, 1) {
        debug_assert_eq!(sheet, sheet_1km(e, n));
        let built_up = newest(fetcher, Product::OrthophotoBuiltUp, &sheet)?;
        let parent = crate::sheets::sheet_5km(e, n);
        let whole = match parents.iter().find(|p| p.0 == parent) {
            Some(known) => known.1.clone(),
            None => {
                let photo = newest(fetcher, Product::Orthophoto, &parent)?;
                parents.push((parent.clone(), photo.clone()));
                photo
            }
        };
        match built_up {
            Some(photo) if !whole.as_ref().is_some_and(|w| outdated(&photo, w)) => {
                out.push(Planned {
                    product: Product::OrthophotoBuiltUp,
                    sheet,
                    photo,
                });
            }
            _ => {
                if let Some(photo) = whole
                    && !rest.iter().any(|p| p.sheet == parent)
                {
                    rest.push(Planned {
                        product: Product::Orthophoto,
                        sheet: parent,
                        photo,
                    });
                }
            }
        }
    }
    out.append(&mut rest);
    if out.is_empty() {
        return Err(refused(
            &list_url(Product::Orthophoto, "…"),
            "the geoportal has no orthophoto sheet inside the map area; it covers Estonia only",
        ));
    }
    Ok(out)
}

/// Whether `built_up` was flown more than three years before `whole`: it then shows ground that
/// has changed since, and the coarser photo of the country is the better one.
fn outdated(built_up: &Photo, whole: &Photo) -> bool {
    let (year, day) = built_up.flight.split_at(built_up.flight.len().min(4));
    year.parse::<u16>()
        .is_ok_and(|year| format!("{}{day}", year + 3) < whole.flight)
}

/// The sheets of 5 km under the built-up sheets `gaps` of `area` that `planned` lacks: they
/// fill what the sheets of 1 km were not flown over.
pub fn filling(
    fetcher: &dyn Fetcher,
    planned: &[Planned],
    gaps: &[String],
    area: &BoundingBox,
) -> Result<Vec<Planned>, FetchError> {
    let mut parents: Vec<String> = Vec::new();
    for (sheet, e, n) in sheets_under(area, 1) {
        let parent = crate::sheets::sheet_5km(e, n);
        if gaps.contains(&sheet)
            && !parents.contains(&parent)
            && !planned.iter().any(|p| p.sheet == parent)
        {
            parents.push(parent);
        }
    }
    let mut out = Vec::new();
    for sheet in parents {
        if let Some(photo) = newest(fetcher, Product::Orthophoto, &sheet)? {
            out.push(Planned {
                product: Product::Orthophoto,
                sheet,
                photo,
            });
        }
    }
    Ok(out)
}

/// The newest photo of `sheet` of `product`, as the list of the portal names it.
fn newest(
    fetcher: &dyn Fetcher,
    product: Product,
    sheet: &str,
) -> Result<Option<Photo>, FetchError> {
    let url = list_url(product, sheet);
    get_with_retries(fetcher, &url, |page| {
        newest_photo(page, sheet).map_err(|message| refused(&url, message))
    })
}

/// Where the TIFF of a sheet is kept in the cache. `None`: the name of the file, which the
/// portal gave, is not a plain file name.
pub fn cached_tiff(cache: &CacheDir, planned: &Planned) -> Option<PathBuf> {
    let stem = planned.photo.file.strip_suffix(".zip")?;
    let mut parts = Path::new(stem).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(name)), None) if name == stem => Some(
            cache
                .provider_dir(PROVIDER)
                .join("ortho")
                .join(format!("{stem}.tif")),
        ),
        _ => None,
    }
}

/// The TIFF of `planned` in the cache, unpacked from its ZIP on the portal if it is not there.
pub fn ensure_tiff(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    planned: &Planned,
    progress: &mut dyn FnMut(Note),
) -> Result<PathBuf, FetchError> {
    let url = file_url(planned.product, &planned.sheet, &planned.photo.file);
    let path = cached_tiff(cache, planned)
        .ok_or_else(|| refused(&url, "the name of the file is not a plain file name"))?;
    if path.exists() {
        return Ok(path);
    }
    progress(freemapper_adapter_api::note!(
        "progress-downloading",
        url = url.as_str()
    ));
    let members = read_members(fetcher, &url)?;
    let member = find_member(&members, |name| name.ends_with(".tif"))
        .ok_or_else(|| refused(&url, "the archive holds no TIFF"))?;
    let io = |e| FetchError::Io(path.clone(), e);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    // Written aside first, so that an interrupted run leaves nothing that counts as cached.
    let part = cache_tiles::part_name(&path);
    stream_member(fetcher, &url, member, &part, progress)?;
    std::fs::rename(&part, &path).map_err(io)?;
    Ok(path)
}

/// The orthophoto of `bbox` (in `crs`) at 0.2 m from the TIFFs `sheets` (sharpest first), as the
/// JPEG `out` with its world file. What no sheet covers is white; returned is its share in
/// thousandths.
pub fn compose(
    sheets: &[PathBuf],
    crs: Crs,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<u32, FetchError> {
    let grid = GridSpec::covering(bbox, ORTHOPHOTO_PIXEL_M);
    let mut image = RgbImage::from_pixel(grid.width, grid.height, image::Rgb([255; 3]));
    let mut filled = vec![false; grid.width as usize * grid.height as usize];
    for path in sheets {
        let name = path.display().to_string();
        let bytes = std::fs::read(path).map_err(|e| FetchError::Io(path.clone(), e))?;
        let sheet = open(path, &bytes)?;
        for y0 in (0..grid.height).step_by(CHUNK_PX as usize) {
            for x0 in (0..grid.width).step_by(CHUNK_PX as usize) {
                let piece = Piece {
                    grid,
                    crs,
                    columns: x0..(x0 + CHUNK_PX).min(grid.width),
                    rows: y0..(y0 + CHUNK_PX).min(grid.height),
                };
                piece
                    .fill(&sheet, (&mut image, &mut filled))
                    .map_err(|message| refused(&name, message))?;
            }
        }
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            image.as_raw(),
            grid.width,
            grid.height,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| refused(&out.display().to_string(), e.to_string()))?;
    write_inside(root, out, &jpeg)?;
    write_inside(
        root,
        &out.with_extension("jgw"),
        grid.world_file().as_bytes(),
    )?;
    let white = filled.iter().filter(|f| !**f).count();
    Ok((white as f64 * 1000.0 / filled.len().max(1) as f64).round() as u32)
}

/// Accepts the GeoKeys of a sheet in L-EST97: by its code, or written out, as the sheets of the
/// built-up areas of 2016 have it (user-defined Lambert with two standard parallels).
fn l_est97(keys: &[u16], doubles: &[f64]) -> Result<(), OrtoError> {
    /// The GeoKey of each parameter, what L-EST97 has there and how close it must be.
    const PARAMETERS: [(u16, f64, f64); 8] = [
        (3078, 59.333_333_333_333_34, 1e-6), // first standard parallel
        (3079, 58.0, 1e-6),                  // second standard parallel
        (3084, 24.0, 1e-6),                  // longitude of the false origin
        (3085, 57.517_553_930_555_56, 1e-6), // latitude of the false origin
        (3086, 500_000.0, 0.01),             // false easting
        (3087, 6_375_000.0, 0.01),           // false northing
        (2057, 6_378_137.0, 0.01),           // semi-major axis of GRS 80
        (2059, 298.257_222_101, 1e-6),       // its inverse flattening
    ];
    let other = |found: String| {
        Err(OrtoError::OtherCrs {
            wanted: "L-EST97 (EPSG:3301)",
            found,
        })
    };
    match projected_epsg(keys) {
        EPSG => return Ok(()),
        32767 => {}
        code => return other(format!("EPSG:{code}")),
    }
    // 8 is the Lambert with two standard parallels, 9001 the metre.
    let lambert = geo_short(keys, 3075) == 8 && geo_short(keys, 3076) == 9001;
    let same = PARAMETERS.iter().all(|&(key, want, tolerance)| {
        geo_double(keys, doubles, key).is_some_and(|got| (got - want).abs() <= tolerance)
    });
    if lambert && same {
        Ok(())
    } else {
        other("a system of its own that is not L-EST97".to_string())
    }
}

/// The sheet of `path`, whose content is `bytes`. One that does not read is removed, so that it
/// is downloaded anew the next time.
fn open<'a>(path: &Path, bytes: &'a [u8]) -> Result<Sheet<'a, ()>, FetchError> {
    Sheet::open_with(bytes, FINEST_M, l_est97).map_err(|e| {
        let _ = std::fs::remove_file(path);
        refused(&path.display().to_string(), e.to_string())
    })
}

/// Whether the sheet of `path` has ground inside `area` (in L-EST97) that was not flown over.
pub fn has_gap(path: &Path, area: &BoundingBox) -> Result<bool, FetchError> {
    let bytes = std::fs::read(path).map_err(|e| FetchError::Io(path.to_path_buf(), e))?;
    let sheet = open(path, &bytes)?;
    let bounds = sheet.grid.bounds();
    let pixel = sheet.grid.pixel_size;
    let step = f64::from(CHUNK_PX) * pixel;
    let needed = GAP_M2 / (pixel * pixel);
    let mut black = 0.0;
    let mut south = area.min_n.max(bounds.min_n);
    while south < area.max_n.min(bounds.max_n) {
        let mut west = area.min_e.max(bounds.min_e);
        while west < area.max_e.min(bounds.max_e) {
            let window = BoundingBox {
                min_e: west,
                min_n: south,
                max_e: (west + step).min(area.max_e),
                max_n: (south + step).min(area.max_n),
            };
            let read = sheet
                .read_window(&window)
                .map_err(|e| refused(&path.display().to_string(), e.to_string()))?;
            if let Some(source) = read {
                for y in 0..source.grid.height {
                    for x in 0..source.grid.width {
                        if source.get(x, y) == NOT_FLOWN {
                            black += 1.0;
                        }
                    }
                }
                if black >= needed {
                    return Ok(true);
                }
            }
            west += step;
        }
        south += step;
    }
    Ok(false)
}

/// A piece of the image of the map.
struct Piece {
    grid: GridSpec,
    crs: Crs,
    columns: std::ops::Range<u32>,
    rows: std::ops::Range<u32>,
}

impl Piece {
    /// Where the centre of a pixel of the map lies in L-EST97.
    fn at(&self, column: u32, row: u32) -> Option<ProjectedPoint> {
        lest::of_project(
            self.crs,
            self.grid.west + (f64::from(column) + 0.5) * self.grid.pixel_size,
            self.grid.north - (f64::from(row) + 0.5) * self.grid.pixel_size,
        )
    }

    /// Fills the pixels of the piece that are still empty and that `sheet` holds.
    fn fill(
        &self,
        sheet: &Sheet<'_, ()>,
        (image, filled): (&mut RgbImage, &mut [bool]),
    ) -> Result<(), String> {
        let index = |x: u32, y: u32| y as usize * self.grid.width as usize + x as usize;
        let open = self
            .rows
            .clone()
            .any(|y| self.columns.clone().any(|x| !filled[index(x, y)]));
        let edges = [self.columns.start, self.columns.end - 1];
        let corners: Vec<ProjectedPoint> = [self.rows.start, self.rows.end - 1]
            .into_iter()
            .flat_map(|y| edges.into_iter().filter_map(move |x| self.at(x, y)))
            .collect();
        if !open || corners.len() < 4 {
            return Ok(());
        }
        let extreme = |value: fn(&ProjectedPoint) -> f64, pick: fn(f64, f64) -> f64| {
            corners.iter().map(value).reduce(pick).unwrap_or(0.0)
        };
        let window = BoundingBox {
            min_e: extreme(|p| p.easting, f64::min) - MARGIN_M,
            min_n: extreme(|p| p.northing, f64::min) - MARGIN_M,
            max_e: extreme(|p| p.easting, f64::max) + MARGIN_M,
            max_n: extreme(|p| p.northing, f64::max) + MARGIN_M,
        };
        let Some(source) = sheet.read_window(&window).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        let bounds = sheet.grid.bounds();
        for y in self.rows.clone() {
            for x in self.columns.clone() {
                if filled[index(x, y)] {
                    continue;
                }
                let Some(at) = self.at(x, y) else {
                    continue;
                };
                if at.easting < bounds.min_e
                    || at.easting >= bounds.max_e
                    || at.northing <= bounds.min_n
                    || at.northing > bounds.max_n
                {
                    continue;
                }
                let Some(rgb) = colour(&source, at.easting, at.northing) else {
                    continue;
                };
                image.put_pixel(x, y, image::Rgb(rgb));
                filled[index(x, y)] = true;
            }
        }
        Ok(())
    }
}

/// The colour of `source` at a position, weighed from the four pixels around it; at its edge the
/// outer pixel counts twice. `None` where the nearest pixel was not flown; beside such ground the
/// nearest pixel stands alone, so that the black does not darken the edge.
fn colour(source: &Raster<[u8; 3]>, easting: f64, northing: f64) -> Option<[u8; 3]> {
    let g = source.grid;
    let fx = (easting - g.west) / g.pixel_size - 0.5;
    let fy = (g.north - northing) / g.pixel_size - 0.5;
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let at = |dx: f64, dy: f64| {
        let x = (x0 + dx).clamp(0.0, f64::from(g.width - 1)) as u32;
        let y = (y0 + dy).clamp(0.0, f64::from(g.height - 1)) as u32;
        source.get(x, y)
    };
    let nearest = at(tx.round(), ty.round());
    if nearest == NOT_FLOWN {
        return None;
    }
    let corners = [
        (at(0.0, 0.0), (1.0 - tx) * (1.0 - ty)),
        (at(1.0, 0.0), tx * (1.0 - ty)),
        (at(0.0, 1.0), (1.0 - tx) * ty),
        (at(1.0, 1.0), tx * ty),
    ];
    if corners.iter().any(|(p, _)| *p == NOT_FLOWN) {
        return Some(nearest);
    }
    Some(std::array::from_fn(|c| {
        let sum: f64 = corners.iter().map(|(p, k)| f64::from(p[c]) * k).sum();
        sum.round().clamp(0.0, 255.0) as u8
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::orto::test_support::{fixture_at, fixture_coloured, fixture_with_keys};
    use freemapper_sources::zip_range::test_support::archive;

    /// A point of L-EST97 in the built-up sheet 474659, on a whole metre.
    const AT: (f64, f64) = (659_500.0, 6_474_500.0);

    fn box_around((e, n): (f64, f64), half: f64) -> BoundingBox {
        BoundingBox {
            min_e: e - half,
            min_n: n - half,
            max_e: e + half,
            max_n: n + half,
        }
    }

    fn list(sheet: &str, date: &str) -> Vec<u8> {
        format!(
            "<ul class=\"list-unstyled\"><li><a href=\"x?f={sheet}_OF_RGB_GeoTIFF_{date}.zip&amp;a\">\
             y</a></li></ul>"
        )
        .into_bytes()
    }

    const NONE: &[u8] = b"<p>Map sheet not found.</p>";

    #[test]
    fn a_built_up_sheet_is_preferred_and_the_sheet_of_5_km_covers_the_rest() {
        let fetcher = MapFetcher::default();
        // Two sheets of 1 km: the west one is built-up, the east one is not.
        let area = BoundingBox {
            min_e: 659_900.0,
            min_n: 6_474_400.0,
            max_e: 660_100.0,
            max_n: 6_474_500.0,
        };
        fetcher.insert(
            &list_url(Product::OrthophotoBuiltUp, "474659"),
            list("474659", "2024_04_27"),
        );
        fetcher.insert(
            &list_url(Product::OrthophotoBuiltUp, "474660"),
            NONE.to_vec(),
        );
        fetcher.insert(
            &list_url(Product::Orthophoto, "54752"),
            list("54752", "2025_07_18"),
        );
        fetcher.insert(
            &list_url(Product::Orthophoto, "54761"),
            list("54761", "2025_07_18"),
        );
        let got = plan(&fetcher, &area).unwrap();
        let named: Vec<(&str, &str)> = got
            .iter()
            .map(|p| (p.sheet.as_str(), p.photo.flight.as_str()))
            .collect();
        assert_eq!(named, [("474659", "2024-04-27"), ("54761", "2025-07-18")]);
        assert_eq!(got[0].product, Product::OrthophotoBuiltUp);
        assert_eq!(got[1].product, Product::Orthophoto);
        // The sheet of 5 km over the built-up one is asked for its date, and not read.
        assert_eq!(fetcher.log.borrow().len(), 4);
    }

    /// The photos of a built-up sheet and of the sheet of 5 km over it, as planned.
    fn planned_of(built_up: &str, countrywide: &str) -> Vec<(String, String)> {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &list_url(Product::OrthophotoBuiltUp, "474659"),
            list("474659", built_up),
        );
        fetcher.insert(
            &list_url(Product::Orthophoto, "54752"),
            list("54752", countrywide),
        );
        plan(&fetcher, &box_around(AT, 50.0))
            .unwrap()
            .into_iter()
            .map(|p| (p.sheet, p.photo.flight))
            .collect()
    }

    /// ADR 0321: a built-up photo more than three years older than that of the sheet of 5 km
    /// shows a town that is no more.
    #[test]
    fn a_built_up_sheet_more_than_three_years_older_gives_way_to_the_sheet_of_5_km() {
        let sheets = |got: Vec<(String, String)>| got.into_iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(sheets(planned_of("2016_05_01", "2025_07_18")), ["54752"]);
        assert_eq!(sheets(planned_of("2022_07_17", "2025_07_18")), ["54752"]);
        assert_eq!(sheets(planned_of("2022_07_18", "2025_07_18")), ["474659"]);
        assert_eq!(sheets(planned_of("2025_07_18", "2016_05_01")), ["474659"]);
    }

    #[test]
    fn an_area_without_any_sheet_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://geoportaal.maaruum.ee/", NONE.to_vec());
        let error = plan(&fetcher, &box_around(AT, 50.0))
            .unwrap_err()
            .to_string();
        assert!(error.contains("no orthophoto"), "{error}");
    }

    fn planned() -> Planned {
        Planned {
            product: Product::OrthophotoBuiltUp,
            sheet: "474659".into(),
            photo: Photo {
                file: "474659_OF_RGB_GeoTIFF_2024_04_27.zip".into(),
                flight: "2024-04-27".into(),
            },
        }
    }

    #[test]
    fn a_tiff_is_unpacked_once_and_then_taken_from_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let tiff = fixture_at(0.2, 3301, false, (0.0, 0.0), AT);
        let url = file_url(
            Product::OrthophotoBuiltUp,
            "474659",
            "474659_OF_RGB_GeoTIFF_2024_04_27.zip",
        );
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url,
            archive(&[
                ("474659.tfw", b"0.2".to_vec(), true),
                ("474659.tif", tiff.clone(), true),
            ]),
        );
        let path = ensure_tiff(&fetcher, &cache, &planned(), &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), tiff);
        let calls = fetcher.log.borrow().len();
        let again = ensure_tiff(&fetcher, &cache, &planned(), &mut |_| {}).unwrap();
        assert_eq!((again, fetcher.log.borrow().len()), (path, calls));
    }

    #[test]
    fn a_name_that_is_a_path_is_refused_before_anything_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        for file in [
            "../../x.zip",
            "a/b.zip",
            "a/.zip",
            "/x.zip",
            "...zip",
            ".zip",
        ] {
            let mut planned = planned();
            planned.photo.file = file.into();
            let fetcher = MapFetcher::default();
            let result = ensure_tiff(&fetcher, &cache, &planned, &mut |_| {});
            assert!(result.is_err(), "{file}");
            assert!(fetcher.log.borrow().is_empty(), "{file}");
        }
    }

    #[test]
    fn a_web_page_in_place_of_the_zip_is_an_error_and_leaves_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().to_path_buf());
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            "https://geoportaal.maaruum.ee/",
            b"<div>Viga</div>".to_vec(),
        );
        assert!(ensure_tiff(&fetcher, &cache, &planned(), &mut |_| {}).is_err());
        assert!(
            !cached_tiff(&cache, &planned())
                .expect("a plain name")
                .exists()
        );
    }

    #[test]
    fn the_sheet_is_warped_onto_the_grid_of_the_map_and_what_it_lacks_is_white() {
        let dir = tempfile::tempdir().unwrap();
        // 32 px of 0.2 m: red north-west, green north-east, blue south-west, white south-east,
        // 6.4 m a side with the north-west corner at AT.
        let tif = dir.path().join("a.tif");
        std::fs::write(&tif, fixture_at(0.2, 3301, false, (0.0, 0.0), AT)).unwrap();
        let utm = |e: f64, n: f64| {
            Crs::Utm35.forward(lest::inverse(ProjectedPoint {
                easting: e,
                northing: n,
            }))
        };
        let centre = utm(AT.0 + 3.2, AT.1 - 3.2);
        let bbox = box_around((centre.easting.round(), centre.northing.round()), 8.0);
        let out = dir.path().join("p/ortho.jpg");
        let white = compose(&[tif], Crs::Utm35, &bbox, dir.path(), &out).unwrap();
        // 6.4 m of 16 m a side.
        assert!((780..900).contains(&white), "{white}");
        let image = image::open(&out).unwrap().to_rgb8();
        assert_eq!((image.width(), image.height()), (80, 80));
        let grid = GridSpec::covering(&bbox, 0.2);
        let pixel = |e: f64, n: f64| {
            let p = utm(e, n);
            image
                .get_pixel(
                    ((p.easting - grid.west) / 0.2) as u32,
                    ((grid.north - p.northing) / 0.2) as u32,
                )
                .0
        };
        let red = pixel(AT.0 + 1.6, AT.1 - 1.6);
        assert!(red[0] > 200 && red[1] < 80, "{red:?}");
        let green = pixel(AT.0 + 4.8, AT.1 - 1.6);
        assert!(green[1] > 200 && green[0] < 80, "{green:?}");
        let blue = pixel(AT.0 + 1.6, AT.1 - 4.8);
        assert!(blue[2] > 200 && blue[0] < 80, "{blue:?}");
        let outside = pixel(AT.0 - 2.0, AT.1 - 1.6);
        assert!(outside.iter().all(|c| *c > 240), "{outside:?}");
        assert!(out.with_extension("jgw").exists());
    }

    /// The portal writes black where a sheet was not flown: another sheet fills it.
    #[test]
    fn what_a_sheet_has_in_black_is_taken_from_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        let (black, red) = ([0; 3], [250, 20, 20]);
        let first = dir.path().join("a.tif");
        let second = dir.path().join("b.tif");
        std::fs::write(
            &first,
            fixture_coloured(0.2, 3301, [black, black, red, red], AT),
        )
        .unwrap();
        std::fs::write(&second, fixture_coloured(0.2, 3301, [[20, 250, 20]; 4], AT)).unwrap();
        let p = Crs::Utm35.forward(lest::inverse(ProjectedPoint {
            easting: AT.0 + 3.2,
            northing: AT.1 - 1.6,
        }));
        let bbox = box_around((p.easting, p.northing), 0.4);
        let out = dir.path().join("o.jpg");
        let colour_of = |sheets: &[PathBuf]| {
            let white = compose(sheets, Crs::Utm35, &bbox, dir.path(), &out).unwrap();
            (
                white,
                image::open(&out).unwrap().to_rgb8().get_pixel(1, 1).0,
            )
        };
        let (white, alone) = colour_of(std::slice::from_ref(&first));
        assert_eq!(white, 1000);
        assert!(alone.iter().all(|c| *c > 240), "{alone:?}");
        let (white, filled) = colour_of(&[first.clone(), second]);
        assert_eq!(white, 0);
        assert!(filled[1] > 200 && filled[0] < 80, "{filled:?}");
    }

    /// An area without any width has no ground that could be missing.
    #[test]
    fn an_area_without_width_has_no_gap() {
        let bytes = fixture_coloured(4.0, 3301, [[0; 3]; 4], AT);
        let mut area = box_around((AT.0 + 10.0, AT.1 - 10.0), 6.0);
        area.max_e = area.min_e;
        assert!(!gap_of(bytes, &area));
    }

    #[test]
    fn a_sheet_with_black_inside_the_map_area_has_a_gap() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.tif");
        let (black, red) = ([0; 3], [250, 20, 20]);
        std::fs::write(
            &path,
            fixture_coloured(0.2, 3301, [black, red, red, red], AT),
        )
        .unwrap();
        let north_west = box_around((AT.0 + 1.6, AT.1 - 1.6), 1.6);
        let south_east = box_around((AT.0 + 4.8, AT.1 - 4.8), 1.6);
        assert!(has_gap(&path, &north_west).unwrap());
        assert!(!has_gap(&path, &south_east).unwrap());
    }

    /// An uncompressed sheet of L-EST97 with 0.2 m pixels: one column of tiles of `side`
    /// (width, height), from the north, with its north-west corner at `origin`. A tile with too
    /// few bytes cannot be read.
    fn column_of_tiles(side: (u32, u32), tiles: &[Vec<u8>], origin: (f64, f64)) -> Vec<u8> {
        let mut file = vec![b'I', b'I', 42, 0, 0, 0, 0, 0];
        let put = |file: &mut Vec<u8>, bytes: &[u8]| {
            let at = file.len() as u32;
            file.extend_from_slice(bytes);
            if file.len() % 2 == 1 {
                file.push(0);
            }
            at
        };
        let longs = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
        let doubles = |v: &[f64]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
        let shorts = |v: &[u16]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>();
        let offsets: Vec<u32> = tiles.iter().map(|t| put(&mut file, t)).collect();
        let counts: Vec<u32> = tiles.iter().map(|t| t.len() as u32).collect();
        // A single value of four bytes stands in the entry itself.
        let mut list = |v: &[u32]| match v {
            [one] => *one,
            many => put(&mut file, &longs(many)),
        };
        let (offsets_at, counts_at) = (list(&offsets), list(&counts));
        let bits_at = put(&mut file, &shorts(&[8, 8, 8]));
        let scale_at = put(&mut file, &doubles(&[0.2, 0.2, 0.0]));
        let tie_at = put(
            &mut file,
            &doubles(&[0.0, 0.0, 0.0, origin.0, origin.1, 0.0]),
        );
        let keys_at = put(&mut file, &shorts(&[1, 1, 0, 1, 3072, 0, 1, 3301]));
        let count = tiles.len() as u32;
        // (tag, type, count, value or offset); types: 3 SHORT, 4 LONG, 12 DOUBLE.
        let entries: [(u16, u16, u32, u32); 13] = [
            (256, 4, 1, side.0),
            (257, 4, 1, side.1 * count),
            (258, 3, 3, bits_at),
            (259, 3, 1, 1),
            (262, 3, 1, 2),
            (277, 3, 1, 3),
            (322, 4, 1, side.0),
            (323, 4, 1, side.1),
            (324, 4, count, offsets_at),
            (325, 4, count, counts_at),
            (33550, 12, 3, scale_at),
            (33922, 12, 6, tie_at),
            (34735, 3, 8, keys_at),
        ];
        let directory = file.len() as u32;
        file.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        for (tag, kind, count, value) in entries {
            file.extend_from_slice(&tag.to_le_bytes());
            file.extend_from_slice(&kind.to_le_bytes());
            file.extend_from_slice(&count.to_le_bytes());
            file.extend_from_slice(&value.to_le_bytes());
        }
        file.extend_from_slice(&[0; 4]);
        file[4..8].copy_from_slice(&directory.to_le_bytes());
        file
    }

    fn flat(side: (u32, u32), colour: [u8; 3]) -> Vec<u8> {
        colour.repeat(side.0 as usize * side.1 as usize)
    }

    /// The whole of a sheet of `width` by `height` pixels at `AT`.
    fn whole_sheet(width: u32, height: u32) -> BoundingBox {
        BoundingBox {
            min_e: AT.0,
            min_n: AT.1 - f64::from(height) * 0.2,
            max_e: AT.0 + f64::from(width) * 0.2,
            max_n: AT.1,
        }
    }

    fn gap_of(bytes: Vec<u8>, area: &BoundingBox) -> bool {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.tif");
        std::fs::write(&path, bytes).unwrap();
        has_gap(&path, area).unwrap()
    }

    /// The sheet is read from the south in windows of 1000 pixels (200 m).
    #[test]
    fn a_gap_in_the_north_of_a_large_sheet_is_found() {
        let side = (16, 1200);
        let tiles = [flat(side, NOT_FLOWN), flat(side, [90; 3])];
        let bytes = column_of_tiles(side, &tiles, AT);
        assert!(gap_of(bytes, &whole_sheet(16, 2400)));
    }

    /// A gap found ends the search: the tile further north, which cannot be read, is left
    /// alone.
    #[test]
    fn a_gap_in_the_first_200_m_ends_the_search() {
        let side = (16, 1200);
        let tiles = [vec![0; 3], flat(side, NOT_FLOWN)];
        let bytes = column_of_tiles(side, &tiles, AT);
        assert!(gap_of(bytes, &whole_sheet(16, 2400)));
    }

    /// An area of exactly one window has no second, empty window beside it, which would read
    /// its eastern column of pixels once more and count it twice.
    #[test]
    fn the_eastern_edge_of_a_window_is_counted_once() {
        let side = (1104, 160);
        let mut tile = flat(side, [90; 3]);
        // 150 pixels of black in the column 1000: 6 m², less than a gap.
        for row in 0..150 {
            let at = (row * 1104 + 1000) * 3;
            tile[at..at + 3].copy_from_slice(&NOT_FLOWN);
        }
        let bytes = column_of_tiles(side, &[tile], AT);
        let mut area = whole_sheet(1104, 160);
        area.min_e = AT.0 + 0.1;
        area.max_e = area.min_e + 200.0;
        assert!(!gap_of(bytes, &area));
    }

    /// The four pixels around a position, weighed by their distance: a quarter of the way
    /// east and three quarters of the way south.
    #[test]
    fn a_colour_is_weighed_from_the_four_pixels_around_the_position() {
        let grid = GridSpec {
            west: 0.0,
            north: 4.0,
            pixel_size: 1.0,
            width: 4,
            height: 4,
        };
        let mut source = Raster::filled(grid, [200_u8; 3]);
        source.set(1, 1, [16, 17, 18]);
        source.set(2, 1, [32, 33, 34]);
        source.set(1, 2, [64, 65, 66]);
        source.set(2, 2, [128, 129, 130]);
        // The centre of the pixel (1, 1) is at (1.5, 2.5).
        assert_eq!(colour(&source, 1.75, 1.75), Some([65, 66, 67]));
    }

    /// The position of the centre of a pixel of `piece` with the largest northing.
    fn northernmost(piece: &Piece) -> (u32, u32, ProjectedPoint) {
        let mut all = Vec::new();
        for y in piece.rows.clone() {
            for x in piece.columns.clone() {
                all.push((x, y, piece.at(x, y).unwrap()));
            }
        }
        all.into_iter()
            .max_by(|a, b| a.2.northing.total_cmp(&b.2.northing))
            .unwrap()
    }

    fn piece() -> Piece {
        let p = Crs::Utm35.forward(lest::inverse(ProjectedPoint {
            easting: AT.0,
            northing: AT.1,
        }));
        let grid = GridSpec::covering(&box_around((p.easting, p.northing), 1.0), 0.2);
        Piece {
            grid,
            crs: Crs::Utm35,
            columns: 0..grid.width,
            rows: 0..grid.height,
        }
    }

    /// The colour the sheet `bytes` gives the pixel (`x`, `y`) of the piece, if it has one.
    fn filled_with(piece: &Piece, bytes: &[u8], x: u32, y: u32) -> Option<[u8; 3]> {
        let dir = tempfile::tempdir().unwrap();
        let sheet = open(&dir.path().join("a.tif"), bytes).unwrap();
        let grid = piece.grid;
        let mut image = RgbImage::new(grid.width, grid.height);
        let mut filled = vec![false; (grid.width * grid.height) as usize];
        piece.fill(&sheet, (&mut image, &mut filled)).unwrap();
        filled[(y * grid.width + x) as usize].then(|| image.get_pixel(x, y).0)
    }

    /// A pixel right on the northern edge of a sheet belongs to it.
    #[test]
    fn a_pixel_on_the_northern_edge_of_a_sheet_is_filled() {
        let piece = piece();
        let (x, y, at) = northernmost(&piece);
        let bytes = fixture_coloured(0.2, 3301, [[90; 3]; 4], (at.easting - 3.2, at.northing));
        assert_eq!(filled_with(&piece, &bytes, x, y), Some([90; 3]));
    }

    /// The window read reaches beyond the northernmost pixel, so that it is weighed with the
    /// row of the sheet north of it.
    #[test]
    fn the_northernmost_pixel_is_weighed_with_the_row_above_it() {
        let piece = piece();
        let (x, y, at) = northernmost(&piece);
        // Red north and blue south of a line 5 cm north of the pixel.
        let (red, blue) = ([250, 20, 20], [20, 20, 250]);
        let bytes = fixture_coloured(
            0.2,
            3301,
            [red, red, blue, blue],
            (at.easting - 3.2, at.northing + 0.05 + 3.2),
        );
        let got = filled_with(&piece, &bytes, x, y).unwrap();
        // A quarter of the red.
        assert!((70..=85).contains(&got[0]), "{got:?}");
    }

    /// The GeoKeys of the sheets of 2016: no code, the system written out (sheet 444678).
    fn written_out(parallel: f64) -> (Vec<u16>, Vec<f64>) {
        let keys = vec![
            1, 1, 0, 12, 2057, 34736, 1, 6, 2059, 34736, 1, 7, 3072, 0, 1, 32767, 3075, 0, 1, 8,
            3076, 0, 1, 9001, 3078, 34736, 1, 2, 3079, 34736, 1, 3, 3084, 34736, 1, 1, 3085, 34736,
            1, 0, 3086, 34736, 1, 4, 3087, 34736, 1, 5, 1025, 0, 1, 1,
        ];
        let doubles = vec![
            57.517_553_930_555_56,
            24.0,
            parallel,
            58.0,
            500_000.0,
            6_375_000.0,
            6_378_137.0,
            298.257_222_101,
        ];
        (keys, doubles)
    }

    #[test]
    fn a_sheet_that_writes_out_l_est97_is_read_and_another_lambert_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let p = Crs::Utm35.forward(lest::inverse(ProjectedPoint {
            easting: AT.0 + 1.6,
            northing: AT.1 - 1.6,
        }));
        let bbox = box_around((p.easting, p.northing), 0.4);
        let read = |parallel| {
            let (keys, doubles) = written_out(parallel);
            let tif = dir.path().join("a.tif");
            std::fs::write(&tif, fixture_with_keys(0.2, &keys, &doubles, AT)).unwrap();
            compose(
                &[tif],
                Crs::Utm35,
                &bbox,
                dir.path(),
                &dir.path().join("o.jpg"),
            )
        };
        assert_eq!(read(59.333_333_333_333_34).unwrap(), 0);
        let error = read(60.0).unwrap_err().to_string();
        assert!(error.contains("not L-EST97"), "{error}");
    }

    #[test]
    fn a_sheet_in_another_system_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let tif = dir.path().join("a.tif");
        std::fs::write(&tif, fixture_at(0.2, 2180, false, (0.0, 0.0), AT)).unwrap();
        let p = Crs::Utm35.forward(lest::inverse(ProjectedPoint {
            easting: AT.0,
            northing: AT.1,
        }));
        let bbox = box_around((p.easting, p.northing), 4.0);
        let error = compose(
            &[tif],
            Crs::Utm35,
            &bbox,
            dir.path(),
            &dir.path().join("o.jpg"),
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("2180"), "{error}");
        assert!(!error.contains("PL-2000"), "{error}");
    }
}
