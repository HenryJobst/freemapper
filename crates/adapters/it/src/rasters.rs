// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Emilia-Romagna. The terrain comes from the WCS of the region: the 0.5 m LiDAR
//! models, read at 1 m, newest first, and below them the 5 m model of the whole region for the
//! cells no survey holds (ADR 0289). The services write no NoData value: a tile without data is
//! left out of the TIFF, a cell without data inside a tile is exactly 0, and a box off the
//! coverage is HTTP 404. There is no surface model.

use std::io::Cursor;
use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries};
use freemapper_adapter_api::note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{
    DeriveEnv, DeriveInputs, HeightInput, OrthophotoInput, ProviderInfo, RasterArea, RasterBackend,
    RasterKind, StoredRasters,
};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::BoundingBox;
use freemapper_sources::float_tiff::{require_stored, tiff_grid};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::height_pieces;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    TERRAIN_RELPATH, height_record, warn_uncovered, write_heights,
};
use freemapper_sources::warp::{Resample, sample};
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;

/// The id of the provider.
pub const PROVIDER: &str = "rer";

/// The WCS services, one per coverage, under this address.
pub const WCS: &str = "https://servizigis.regione.emilia-romagna.it/wcs";

/// The 0.5 m models, newest first: the cities flown on their own, then the regional surveys.
pub const FINE: [&str; 5] = [
    "dtm_comune_bo_2023",
    "dtm_comune_mo_2024",
    "dtmrer2025_26",
    "dtmrer2023_24",
    "dtmrer2022",
];

/// The 5 m model of the whole region: service and coverage.
const COARSE: (&str, &str) = ("dtm5x5", "DTM5X5_RDN32_RMD");

/// The label of the terrain model in the log and the errors.
const LABEL: &str = "terrain model (Regione Emilia-Romagna)";

/// The source the record names.
const SOURCE: &str = "Regione Emilia-Romagna DTM";

/// The most pixels of one answer per side.
const PIECE_PX: u32 = 1000;

/// MB of the heights per km² at 1 m, as they are downloaded.
const HEIGHT_MB_PER_KM2: f64 = 4.0;

/// The heights in metres a cell may hold: the region stands between the Po delta, a few metres
/// below the sea, and 2165 m.
const HEIGHT_RANGE: std::ops::RangeInclusive<f32> = -50.0..=3000.0;

/// The request for `piece` (EPSG:25832) of the coverage `coverage` of `service`.
pub fn coverage_url(service: &str, coverage: &str, piece: &GridSpec) -> String {
    let b = piece.bounds();
    format!(
        "{WCS}/{service}?service=WCS&version=1.0.0&request=GetCoverage&coverage={coverage}\
         &CRS=EPSG:25832&BBOX={},{},{},{}&WIDTH={}&HEIGHT={}&FORMAT=GeoTIFF",
        b.min_e, b.min_n, b.max_e, b.max_n, piece.width, piece.height
    )
}

/// One answer as the heights of `piece`: the tiles the TIFF holds, everything else `NaN`.
pub fn decode_piece(bytes: &[u8], piece: &GridSpec, url: &str) -> Result<Raster<f32>, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message: format!("no height model in the answer: {message}"),
    };
    let got = tiff_grid(Cursor::new(bytes)).map_err(refused)?;
    let near = |a: f64, b: f64, by: f64| (a - b).abs() <= by;
    if (got.width, got.height) != (piece.width, piece.height)
        || !near(got.west, piece.west, 0.01)
        || !near(got.north, piece.north, 0.01)
        || !near(got.pixel_size, piece.pixel_size, 1.0e-3)
    {
        return Err(refused(format!("{got:?} instead of {piece:?}")));
    }
    let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(|e| refused(e.to_string()))?;
    let counts = decoder
        .get_tag_u64_vec(Tag::TileByteCounts)
        .or_else(|_| decoder.get_tag_u64_vec(Tag::StripByteCounts))
        .map_err(|e| refused(e.to_string()))?;
    let (block_w, block_h) = decoder.chunk_dimensions();
    if block_w.min(block_h) == 0 {
        return Err(refused(format!("blocks of {block_w} x {block_h} px")));
    }
    let across = piece.width.div_ceil(block_w);
    let mut raster = Raster::filled(*piece, f32::NAN);
    for (index, &count) in counts.iter().enumerate() {
        if count == 0 {
            continue;
        }
        let index = u32::try_from(index).map_err(|e| refused(e.to_string()))?;
        let (w, h) = decoder.chunk_data_dimensions(index);
        let Ok(DecodingResult::F32(values)) = decoder.read_chunk(index) else {
            return Err(refused(format!("block {index} cannot be read as floats")));
        };
        if values.len() != w as usize * h as usize {
            return Err(refused(format!(
                "{} samples in a block of {w} x {h} px",
                values.len()
            )));
        }
        let (x0, y0) = (index % across * block_w, index / across * block_h);
        for y in 0..h.min(piece.height.saturating_sub(y0)) {
            for x in 0..w.min(piece.width.saturating_sub(x0)) {
                let z = values[(y * w + x) as usize];
                if z != 0.0 && HEIGHT_RANGE.contains(&z) {
                    raster.set(x0 + x, y0 + y, z);
                }
            }
        }
    }
    Ok(raster)
}

/// The piece of one coverage; `None` when the box lies off it (HTTP 404).
fn ask(
    fetcher: &dyn Fetcher,
    service: &str,
    coverage: &str,
    piece: &GridSpec,
) -> Result<Option<Raster<f32>>, FetchError> {
    let url = coverage_url(service, coverage, piece);
    match get_with_retries(fetcher, &url, |bytes| decode_piece(bytes, piece, &url)) {
        Ok(raster) => Ok(Some(raster)),
        Err(FetchError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The cells of `into` without a height take those of `from` (the same grid).
fn fill(into: &mut Raster<f32>, from: &Raster<f32>) {
    for (z, &other) in into.data.iter_mut().zip(&from.data) {
        if z.is_nan() {
            *z = other;
        }
    }
}

/// The terrain of `piece` from the 0.5 m models: each is asked only while cells are empty.
fn fine_piece(fetcher: &dyn Fetcher, piece: &GridSpec) -> Result<Raster<f32>, FetchError> {
    let mut all = Raster::filled(*piece, f32::NAN);
    for service in FINE {
        if all.data.iter().all(|z| !z.is_nan()) {
            break;
        }
        if let Some(part) = ask(fetcher, service, "1", piece)? {
            fill(&mut all, &part);
        }
    }
    Ok(all)
}

/// Fills the empty cells of `piece` from the 5 m model, bilinear between its cells, and returns
/// how many it filled.
fn coarse_fill(fetcher: &dyn Fetcher, piece: &mut Raster<f32>) -> Result<usize, FetchError> {
    let b = piece.grid.bounds();
    // A cell of margin, so the pixels at the edge have neighbours to weigh.
    let margin = BoundingBox {
        min_e: b.min_e - 5.0,
        min_n: b.min_n - 5.0,
        max_e: b.max_e + 5.0,
        max_n: b.max_n + 5.0,
    };
    let grid = GridSpec::covering(&margin, 5.0);
    let Some(coarse) = ask(fetcher, COARSE.0, COARSE.1, &grid)? else {
        return Ok(0);
    };
    let g = piece.grid;
    let mut filled = 0;
    for y in 0..g.height {
        for x in 0..g.width {
            if !piece.get(x, y).is_nan() {
                continue;
            }
            let e = g.west + (f64::from(x) + 0.5) * g.pixel_size;
            let n = g.north - (f64::from(y) + 0.5) * g.pixel_size;
            if let Some(z) = sample(&coarse, e, n, Resample::Bilinear) {
                piece.set(x, y, z);
                filled += 1;
            }
        }
    }
    Ok(filled)
}

/// The terrain over `bbox` (EPSG:25832) on the 1 m grid of the area, and the thousandths of its
/// cells that come from the 5 m model. An area without any height is an error.
pub fn read_terrain(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
) -> Result<(Raster<f32>, u32), FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut all = Raster::filled(grid, f32::NAN);
    let mut coarse = 0;
    for piece in height_pieces::pieces(&grid, PIECE_PX) {
        let mut part = fine_piece(fetcher, &piece)?;
        if part.data.iter().any(|z| z.is_nan()) {
            coarse += coarse_fill(fetcher, &mut part)?;
        }
        all.paste(&part).map_err(|e| FetchError::Http {
            url: WCS.to_string(),
            message: e.to_string(),
        })?;
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: WCS.to_string(),
            message: format!("the {LABEL} holds no height inside the map area"),
        });
    }
    let permille = (coarse as f64 * 1000.0 / all.data.len().max(1) as f64).round() as u32;
    // A share below the tenth of a percent is still not zero: the warning says 0.1.
    Ok((all, permille.max(u32::from(coarse > 0))))
}

/// [`read_terrain`] stored as `out`; offline, the stored model is kept when it covers the area.
fn fetch_terrain(
    env: &mut AdapterEnv<'_>,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<HeightModel, FetchError> {
    if env.mode == FetchMode::Offline {
        require_stored(out, &GridSpec::covering(bbox, 1.0).bounds(), LABEL)?;
        return Ok(HeightModel::default());
    }
    let (heights, coarse) = read_terrain(env.fetcher, bbox)?;
    if coarse > 0 {
        (env.progress)(note!(
            in crate::messages::NOTES, "warning-terrain-coarse-rer-share",
            percent = format!("{:.1}", f64::from(coarse) / 10.0)
        ));
    }
    let found = write_heights(&heights, root, out, SOURCE)?;
    // The sea, and whatever neither model holds.
    warn_uncovered(env.progress, LABEL, found.uncovered_permille);
    Ok(found)
}

/// The rasters of the region: requested for the area and stored in the project folder.
pub struct RerRasters {
    info: ProviderInfo,
}

impl RerRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: PROVIDER.to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for RerRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for RerRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The terrain model (required) and the orthophoto. There is no surface model.
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        {
            let records = project.records();
            records.tiles.clear();
            records.ndsm_tiles.clear();
            *records.surface = None;
        }
        let root = project.dir().to_path_buf();
        (env.progress)(note!(
            "progress-model-read",
            model = freemapper_adapter_api::note::model(LABEL)
        ));
        let found = fetch_terrain(env, bbox, &root, &root.join(TERRAIN_RELPATH))?;
        let records = project.records();
        *records.terrain = Some(height_record(
            env.mode,
            env.today,
            bbox,
            &found,
            records.terrain,
        ));
        crate::orthophoto::fetch(env, project, bbox)?;
        project.save()?;
        Ok(())
    }

    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.region_bbox;
        let km2 = (b.get().max_e - b.get().min_e) * (b.get().max_n - b.get().min_n) / 1.0e6;
        let item = |what: &str, megabytes: f64, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes,
            cached: false,
            part,
            store: Store::Project,
        };
        vec![
            item(
                "Regione Emilia-Romagna terrain model (DTM)",
                km2 * HEIGHT_MB_PER_KM2,
                Part::Terrain,
            ),
            item(
                "Regione Emilia-Romagna orthophoto",
                km2 * crate::orthophoto::MB_PER_KM2,
                Part::Orthophoto,
            ),
        ]
    }

    /// The orthophoto and the heights lie in the project folder.
    fn derive_inputs(
        &self,
        _: &DeriveEnv<'_>,
        stored: &StoredRasters<'_>,
        _: &RasterArea,
    ) -> DeriveInputs {
        DeriveInputs {
            outdated: Vec::new(),
            orthophoto: Ok(if stored.orthophoto.is_some() {
                OrthophotoInput::Image
            } else {
                OrthophotoInput::Absent
            }),
            dtm: Ok(HeightInput::Stored),
            dsm: None,
            ndsm: Vec::new(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::float_tiff::encode_float_geotiff;

    const REGGIO: &[u8] = include_bytes!("../tests/fixtures/dtm-reggio-100m.tif");

    /// 100 m in Reggio, whole metres of UTM 32.
    pub(crate) fn area() -> BoundingBox {
        BoundingBox {
            min_e: 629_221.0,
            min_n: 4_950_697.0,
            max_e: 629_321.0,
            max_n: 4_950_797.0,
        }
    }

    fn piece() -> GridSpec {
        GridSpec::covering(&area(), 1.0)
    }

    fn coarse_grid() -> GridSpec {
        GridSpec {
            west: 629_215.0,
            north: 4_950_805.0,
            pixel_size: 5.0,
            width: 23,
            height: 23,
        }
    }

    fn tiff(grid: GridSpec, height: impl Fn(u32, u32) -> f32) -> Vec<u8> {
        let mut raster = Raster::filled(grid, 0.0);
        for y in 0..grid.height {
            for x in 0..grid.width {
                raster.set(x, y, height(x, y));
            }
        }
        encode_float_geotiff(&raster).unwrap()
    }

    fn url_of(service: &str) -> String {
        coverage_url(service, "1", &piece())
    }

    #[test]
    fn the_url_asks_the_grid_of_the_piece() {
        assert_eq!(
            url_of("dtmrer2023_24"),
            "https://servizigis.regione.emilia-romagna.it/wcs/dtmrer2023_24?service=WCS\
             &version=1.0.0&request=GetCoverage&coverage=1&CRS=EPSG:25832\
             &BBOX=629221,4950697,629321,4950797&WIDTH=100&HEIGHT=100&FORMAT=GeoTIFF"
        );
    }

    #[test]
    fn an_answer_of_the_service_is_read() {
        let raster = decode_piece(REGGIO, &piece(), "u").unwrap();
        assert!(raster.data.iter().all(|z| *z > 30.0 && *z < 60.0));
    }

    #[test]
    fn an_answer_for_another_place_is_refused() {
        let other = GridSpec {
            west: 629_000.0,
            ..piece()
        };
        assert!(decode_piece(REGGIO, &other, "u").is_err());
    }

    #[test]
    fn zero_and_values_out_of_range_are_no_height() {
        let bytes = tiff(piece(), |x, _| [0.0, -9999.0, -2.5, 12.0][(x % 4) as usize]);
        let raster = decode_piece(&bytes, &piece(), "u").unwrap();
        assert!(raster.get(0, 0).is_nan() && raster.get(1, 0).is_nan());
        assert_eq!((raster.get(2, 0), raster.get(3, 0)), (-2.5, 12.0));
    }

    #[test]
    fn a_tile_the_file_leaves_out_is_no_height() {
        // The entry of TileByteCounts (325) in the directory of the answer, set to 0.
        let mut bytes = REGGIO.to_vec();
        let ifd = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        let count = u16::from_le_bytes(bytes[ifd..ifd + 2].try_into().unwrap());
        let at = (0..usize::from(count))
            .map(|i| ifd + 2 + i * 12)
            .find(|&at| bytes[at..at + 2] == 325u16.to_le_bytes())
            .unwrap();
        bytes[at + 8..at + 12].fill(0);
        let raster = decode_piece(&bytes, &piece(), "u").unwrap();
        assert!(raster.data.iter().all(|z| z.is_nan()));
    }

    /// A float GeoTIFF in tiles of 16 px, as the services write them: `encode_float_geotiff`
    /// writes none.
    fn tiled_tiff(grid: GridSpec, height: impl Fn(u32, u32) -> f32) -> Vec<u8> {
        const TILE: u32 = 16;
        let (across, down) = (grid.width.div_ceil(TILE), grid.height.div_ceil(TILE));
        let tiles = across * down;
        let size = TILE * TILE * 4;
        let mut bytes = b"II*\0\0\0\0\0".to_vec();
        for tile in 0..tiles {
            for i in 0..TILE * TILE {
                let (x, y) = (
                    tile % across * TILE + i % TILE,
                    tile / across * TILE + i / TILE,
                );
                bytes.extend(height(x, y).to_le_bytes());
            }
        }
        let offsets = bytes.len() as u32;
        (0..tiles).for_each(|t| bytes.extend((8 + t * size).to_le_bytes()));
        let counts = bytes.len() as u32;
        (0..tiles).for_each(|_| bytes.extend(size.to_le_bytes()));
        let scale = bytes.len() as u32;
        for v in [grid.pixel_size, grid.pixel_size, 0.0] {
            bytes.extend(v.to_le_bytes());
        }
        let tie = bytes.len() as u32;
        for v in [0.0, 0.0, 0.0, grid.west, grid.north, 0.0] {
            bytes.extend(f64::to_le_bytes(v));
        }
        let ifd = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&ifd.to_le_bytes());
        // (tag, type, count, value): 3 = SHORT, 4 = LONG, 12 = DOUBLE.
        let entries: [(u16, u16, u32, u32); 13] = [
            (256, 4, 1, grid.width),
            (257, 4, 1, grid.height),
            (258, 3, 1, 32),
            (259, 3, 1, 1),
            (262, 3, 1, 1),
            (277, 3, 1, 1),
            (322, 4, 1, TILE),
            (323, 4, 1, TILE),
            (324, 4, tiles, offsets),
            (325, 4, tiles, counts),
            (339, 3, 1, 3),
            (33550, 12, 3, scale),
            (33922, 12, 6, tie),
        ];
        bytes.extend((entries.len() as u16).to_le_bytes());
        for (tag, kind, count, value) in entries {
            bytes.extend(tag.to_le_bytes());
            bytes.extend(kind.to_le_bytes());
            bytes.extend(count.to_le_bytes());
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([0; 4]);
        bytes
    }

    #[test]
    fn every_tile_lands_at_its_place() {
        let grid = GridSpec {
            width: 40,
            height: 20,
            ..piece()
        };
        let height = |x: u32, y: u32| (1 + x + 100 * y) as f32;
        let raster = decode_piece(&tiled_tiff(grid, height), &grid, "u").unwrap();
        for y in 0..grid.height {
            for x in 0..grid.width {
                assert_eq!(raster.get(x, y), height(x, y), "{x} {y}");
            }
        }
    }

    #[test]
    fn an_answer_that_differs_in_one_measure_is_refused() {
        let p = piece();
        let others = [
            GridSpec { width: 99, ..p },
            GridSpec {
                west: p.west + 1.0,
                ..p
            },
            GridSpec {
                north: p.north + 1.0,
                ..p
            },
            GridSpec {
                pixel_size: 2.0,
                ..p
            },
        ];
        for other in others {
            assert!(decode_piece(REGGIO, &other, "u").is_err(), "{other:?}");
        }
    }

    #[test]
    fn the_five_metre_model_is_read_at_the_centre_of_each_pixel() {
        let mut wanted = Raster::filled(
            GridSpec {
                pixel_size: 2.0,
                width: 50,
                height: 50,
                ..piece()
            },
            f32::NAN,
        );
        let g = wanted.grid;
        let margin = BoundingBox {
            min_e: g.west - 5.0,
            min_n: g.north - 105.0,
            max_e: g.west + 105.0,
            max_n: g.north + 5.0,
        };
        let coarse = GridSpec::covering(&margin, 5.0);
        // A plane that rises to the east and, twice as steeply, to the south.
        let plane = |e: f64, n: f64| (100.0 + (e - g.west) + 2.0 * (g.north - n)) as f32;
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &coverage_url(COARSE.0, COARSE.1, &coarse),
            tiff(coarse, |x, y| {
                plane(
                    coarse.west + (f64::from(x) + 0.5) * 5.0,
                    coarse.north - (f64::from(y) + 0.5) * 5.0,
                )
            }),
        );
        assert_eq!(coarse_fill(&fetcher, &mut wanted).unwrap(), 2500);
        // The centre of pixel (10, 20) lies 21 m east and 41 m south of the corner.
        assert!(
            (wanted.get(10, 20) - 203.0).abs() < 0.01,
            "{}",
            wanted.get(10, 20)
        );
    }

    #[test]
    fn a_single_coarse_cell_is_still_named() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url_of(FINE[0]),
            tiff(piece(), |x, y| if (x, y) == (7, 7) { 0.0 } else { 50.0 }),
        );
        fetcher.insert(
            &coverage_url(COARSE.0, COARSE.1, &coarse_grid()),
            tiff(coarse_grid(), |_, _| 60.0),
        );
        // 1 of 10 000 cells rounds to 0 thousandths, but is not nothing.
        assert_eq!(read_terrain(&fetcher, &area()).unwrap().1, 1);
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join(TERRAIN_RELPATH);
        let (_, notes) = crate::testing::with_env_notes(&fetcher, |env| {
            fetch_terrain(env, &area(), dir.path(), &out).unwrap()
        });
        assert!(
            notes
                .iter()
                .any(|n| n == "warning-terrain-coarse-rer-share"),
            "{notes:?}"
        );
    }

    #[test]
    fn a_fine_terrain_has_no_warning() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&url_of(FINE[0]), REGGIO.to_vec());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join(TERRAIN_RELPATH);
        let (_, notes) = crate::testing::with_env_notes(&fetcher, |env| {
            fetch_terrain(env, &area(), dir.path(), &out).unwrap()
        });
        assert!(
            !notes.iter().any(|n| n.starts_with("warning-")),
            "{notes:?}"
        );
    }

    #[test]
    fn the_estimate_grows_with_the_area() {
        let dir = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(dir.path().to_path_buf());
        let bbox = BoundingBox {
            min_e: 600_000.0,
            min_n: 4_900_000.0,
            max_e: 602_000.0,
            max_n: 4_903_000.0,
        };
        let area = EstimateArea {
            region_bbox: RegionBox::utm33(bbox),
            map_bbox: bbox,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 26).unwrap(),
        };
        let items = RerRasters::new().estimate(&area, &EstimateEnv { cache: &cache });
        let megabytes: Vec<f64> = items.iter().map(|i| i.megabytes).collect();
        assert_eq!(megabytes, [24.0, 48.0]);
    }

    #[test]
    fn a_complete_piece_asks_one_service() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&url_of(FINE[0]), REGGIO.to_vec());
        let (heights, permille) = read_terrain(&fetcher, &area()).unwrap();
        assert_eq!(permille, 0);
        assert!(heights.data.iter().all(|z| !z.is_nan()));
        assert_eq!(fetcher.log.borrow().len(), 1);
    }

    #[test]
    fn a_404_leaves_the_piece_to_the_next_service_and_newer_heights_stay() {
        let fetcher = MapFetcher::default();
        // The first service lies elsewhere; the second holds the west half, the third all.
        fetcher.insert(
            &url_of(FINE[1]),
            tiff(piece(), |x, _| if x < 50 { 10.0 } else { 0.0 }),
        );
        fetcher.insert(&url_of(FINE[2]), tiff(piece(), |_, _| 20.0));
        let (heights, permille) = read_terrain(&fetcher, &area()).unwrap();
        assert_eq!(
            (heights.get(0, 0), heights.get(99, 0), permille),
            (10.0, 20.0, 0)
        );
        assert_eq!(fetcher.log.borrow().len(), 3);
    }

    #[test]
    fn the_five_metre_model_fills_the_rest_bilinearly() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url_of(FINE[3]),
            tiff(piece(), |x, _| if x < 50 { 50.0 } else { 0.0 }),
        );
        // A plane that rises by 1 m in 1 m to the east: 100 m at the west edge of the area.
        fetcher.insert(
            &coverage_url(COARSE.0, COARSE.1, &coarse_grid()),
            tiff(coarse_grid(), |x, _| 100.0 - 6.0 + 2.5 + 5.0 * x as f32),
        );
        let (heights, permille) = read_terrain(&fetcher, &area()).unwrap();
        assert_eq!(permille, 500);
        assert_eq!(heights.get(49, 0), 50.0);
        assert!(
            (heights.get(60, 0) - 160.5).abs() < 0.01,
            "{}",
            heights.get(60, 0)
        );
        assert!((heights.get(99, 99) - 199.5).abs() < 0.01);
    }

    #[test]
    fn a_failing_fine_service_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.failing.borrow_mut().push(url_of(FINE[0]));
        fetcher.insert(&url_of(FINE[1]), tiff(piece(), |_, _| 20.0));
        assert!(read_terrain(&fetcher, &area()).is_err());
    }

    #[test]
    fn cells_without_any_height_are_named() {
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &url_of(FINE[3]),
            tiff(piece(), |x, _| if x < 50 { 50.0 } else { 0.0 }),
        );
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join(TERRAIN_RELPATH);
        let (found, notes) = crate::testing::with_env_notes(&fetcher, |env| {
            fetch_terrain(env, &area(), dir.path(), &out).unwrap()
        });
        assert_eq!(found.uncovered_permille, 500);
        assert!(
            notes.iter().any(|n| n == "warning-terrain-area-uncovered"),
            "{notes:?}"
        );
    }

    #[test]
    fn an_area_without_any_height_is_an_error() {
        let fetcher = MapFetcher::default();
        let error = read_terrain(&fetcher, &area()).unwrap_err().to_string();
        assert!(error.contains("no height inside"), "{error}");
    }
}
