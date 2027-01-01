// SPDX-License-Identifier: AGPL-3.0-or-later

//! nDSM template: LGB nDOM point clouds rasterized to heights above ground, where none is
//! published the bDOM surface model minus the DGM1, as a coloured PNG; and the tree cover read
//! from it. Both are made band by band ([`write_ndsm`]): the cells of the whole map are never
//! held at once.

use std::path::{Path, PathBuf};

use super::{DeriveError, template_grid, write_image_with_world_file};
use crate::crs::BoundingBox;
use crate::raster::Raster;

/// Grid of the LGB nDOM: one point per 0.2 m cell.
const NDSM_PIXEL_M: f64 = 0.2;
/// Points read per chunk; a tile holds 25 million.
const CHUNK_POINTS: u64 = 1_000_000;
/// Cell of the tree cover.
const TREE_COVER_CELL_M: f64 = 1.0;
/// From this height above ground an nDSM cell counts as under trees. Ruling: what hides the
/// ground of an open area from a runner; hedges and bushes stay below it.
const TREE_HEIGHT_M: f32 = 3.0;

/// Raises the cells of `raster`, which holds the rows `rows` of `grid`, to the highest point of
/// the tile in them: heights above ground, one point per 0.2 m cell. `false` and nothing more read when a point on the map lies outside the
/// rows `claimed` for the tile.
fn add_tile_points(
    path: &Path,
    grid: &crate::raster::GridSpec,
    rows: (u32, u32),
    claimed: Option<(u32, u32)>,
    raster: &mut Raster<f32>,
) -> Result<bool, DeriveError> {
    let las_error = |e: las::Error| DeriveError::Image(format!("{}: {e}", path.display()));
    let mut reader = las::Reader::from_path(path).map_err(las_error)?;
    let mut points = las::PointDataBuilder::new()
        .for_header(reader.header())
        .build();
    let chunk = chunk_points(u64::from(reader.header().point_format().len()));
    while reader.fill_points(chunk, &mut points).map_err(las_error)? > 0 {
        for point in points.points() {
            let point = point.map_err(las_error)?;
            let col = ((point.x - grid.west) / grid.pixel_size).floor();
            let row = ((grid.north - point.y) / grid.pixel_size).floor();
            if col < 0.0
                || row < 0.0
                || col >= f64::from(grid.width)
                || row >= f64::from(grid.height)
            {
                continue;
            }
            let (x, y) = (col as u32, row as u32);
            if claimed.is_some_and(|(first, end)| y < first || y >= end) {
                return Ok(false);
            }
            if y < rows.0 || y >= rows.1 {
                continue;
            }
            let y = y - rows.0;
            let z = point.z as f32;
            let current = raster.get(x, y);
            if current.is_nan() || z > current {
                raster.set(x, y, z);
            }
        }
    }
    Ok(true)
}

/// Colour of a height above ground: transparent below 0.3 m, then low features, hedges and
/// walls, bushes and sheds, trees and buildings.
pub fn colour(height: f32) -> [u8; 4] {
    match height {
        h if h.is_nan() || h < 0.3 => [0, 0, 0, 0],
        h if h < 1.0 => [0xf2, 0xd1, 0x4b, 255],
        h if h < 2.5 => [0xf0, 0x8a, 0x24, 255],
        h if h < 8.0 => [0x4a, 0xa3, 0x5a, 255],
        _ => [0x1f, 0x6b, 0x3a, 255],
    }
}

/// Fills the empty cells of the row `y` of `grid` with the surface model minus the terrain
/// (bilinear), clamped at 0; cells where either is missing stay empty.
fn fill_row_from_dsm(
    row: &mut [f32],
    grid: &crate::raster::GridSpec,
    y: u32,
    dsm: &Raster<f32>,
    dtm: &Raster<f32>,
) {
    let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
    for (x, cell) in (0..grid.width).zip(row) {
        if !cell.is_nan() {
            continue;
        }
        let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
        let (Some(surface), Some(ground)) = (nearest(dsm, e, n), bilinear(dtm, e, n)) else {
            continue;
        };
        *cell = (surface - ground).max(0.0);
    }
}

/// Cell of the heights read from a classified point cloud: Lantmäteriet's Laserdata Skog holds 3
/// to 4 returns per m², measured in Stockholm (2 to 9 % of the cells of this size are empty).
pub const POINT_CELL_M: f64 = 1.0;
/// A chunk of points takes at most this much memory, whatever record length the header claims.
const MAX_CHUNK_BYTES: u64 = 64 << 20;

/// Points read at once from records of `record_len` bytes.
fn chunk_points(record_len: u64) -> u64 {
    CHUNK_POINTS.min(MAX_CHUNK_BYTES / record_len.max(1)).max(1)
}

/// Raises each cell of `heights` to the highest return of `tile` in it, as a height above `dtm`
/// and never below 0. Noise, synthetic and withheld points and the classes `left_out` of the
/// provider do not count; buildings do, they are part of the surface.
pub fn add_point_heights(
    tile: &Path,
    dtm: &Raster<f32>,
    left_out: &[u8],
    heights: &mut Raster<f32>,
) -> Result<(), DeriveError> {
    use las::point::Classification;
    let las_error = |e: las::Error| DeriveError::Image(format!("{}: {e}", tile.display()));
    let grid = heights.grid;
    let mut reader = las::Reader::from_path(tile).map_err(las_error)?;
    let mut points = las::PointDataBuilder::new()
        .for_header(reader.header())
        .build();
    let chunk = chunk_points(u64::from(reader.header().point_format().len()));
    while reader.fill_points(chunk, &mut points).map_err(las_error)? > 0 {
        for point in points.points() {
            let point = point.map_err(las_error)?;
            let col = ((point.x - grid.west) / grid.pixel_size).floor();
            let row = ((grid.north - point.y) / grid.pixel_size).floor();
            if col < 0.0
                || row < 0.0
                || col >= f64::from(grid.width)
                || row >= f64::from(grid.height)
                || point.is_synthetic
                || point.is_withheld
                || matches!(
                    point.classification,
                    Classification::LowPoint | Classification::HighNoise
                )
                || left_out.contains(&u8::from(point.classification))
            {
                continue;
            }
            let Some(ground) = bilinear(dtm, point.x, point.y) else {
                continue;
            };
            let height = (point.z as f32 - ground).max(0.0);
            let (x, y) = (col as u32, row as u32);
            // `max` takes the number over the `NaN` of a cell without returns.
            heights.set(x, y, heights.get(x, y).max(height));
        }
    }
    Ok(())
}

/// Gives every empty cell the highest of its neighbours: the single cells the pulses missed, not
/// water or other ground without returns.
pub fn fill_holes(heights: &Raster<f32>) -> Raster<f32> {
    let grid = heights.grid;
    let mut filled = Raster::filled(grid, f32::NAN);
    for y in 0..grid.height {
        for x in 0..grid.width {
            let mut height = heights.get(x, y);
            if height.is_nan() {
                for near_y in y.saturating_sub(1)..=(y + 1).min(grid.height - 1) {
                    for near_x in x.saturating_sub(1)..=(x + 1).min(grid.width - 1) {
                        height = height.max(heights.get(near_x, near_y));
                    }
                }
            }
            filled.set(x, y, height);
        }
    }
    filled
}

/// Fills the empty cells of the row `y` of `grid` with the heights read from the point clouds.
fn fill_row_from_heights(
    row: &mut [f32],
    grid: &crate::raster::GridSpec,
    y: u32,
    heights: &Raster<f32>,
) {
    let n = grid.north - (f64::from(y) + 0.5) * grid.pixel_size;
    for (x, cell) in (0..grid.width).zip(row) {
        if !cell.is_nan() {
            continue;
        }
        let e = grid.west + (f64::from(x) + 0.5) * grid.pixel_size;
        if let Some(height) = nearest(heights, e, n) {
            *cell = height;
        }
    }
}

/// The value of the cell containing (e, n), if it has one.
fn nearest(r: &Raster<f32>, e: f64, n: f64) -> Option<f32> {
    let col = ((e - r.grid.west) / r.grid.pixel_size).floor();
    let row = ((r.grid.north - n) / r.grid.pixel_size).floor();
    let inside =
        col >= 0.0 && row >= 0.0 && col < f64::from(r.grid.width) && row < f64::from(r.grid.height);
    inside
        .then(|| r.get(col as u32, row as u32))
        .filter(|v| !v.is_nan())
}

/// Bilinear interpolation between the four cell centres around (e, n), held constant beyond the
/// outer centres up to the raster edge; `None` outside the raster or if a centre is missing.
pub(crate) fn bilinear(r: &Raster<f32>, e: f64, n: f64) -> Option<f32> {
    let (w, h) = (f64::from(r.grid.width), f64::from(r.grid.height));
    let cx = (e - r.grid.west) / r.grid.pixel_size;
    let cy = (r.grid.north - n) / r.grid.pixel_size;
    if !(0.0..=w).contains(&cx) || !(0.0..=h).contains(&cy) || w < 1.0 || h < 1.0 {
        return None;
    }
    let fx = (cx - 0.5).clamp(0.0, w - 1.0);
    let fy = (cy - 0.5).clamp(0.0, h - 1.0);
    let (x0, y0) = (
        fx.floor().min(w - 2.0).max(0.0),
        fy.floor().min(h - 2.0).max(0.0),
    );
    let (tx, ty) = (fx - x0, fy - y0);
    let (x0, y0) = (x0 as u32, y0 as u32);
    let (x1, y1) = (
        (x0 + 1).min(r.grid.width - 1),
        (y0 + 1).min(r.grid.height - 1),
    );
    let z = |x: u32, y: u32| Some(f64::from(r.get(x, y))).filter(|v| !v.is_nan());
    let top = z(x0, y0)? * (1.0 - tx) + z(x1, y0)? * tx;
    let bottom = z(x0, y1)? * (1.0 - tx) + z(x1, y1)? * tx;
    Some((top * (1.0 - ty) + bottom * ty) as f32)
}

/// The tree cover of `ndsm`: per cell of `TREE_COVER_CELL_M`, aligned to the origin of the
/// nDSM, the share of its nDSM cells with data that are at least `TREE_HEIGHT_M` high; `NaN`
/// where none has data. The cells at the east and south edge may hold fewer nDSM cells. The
/// nDSM does not tell trees from other things: everything at least as high counts, mostly trees,
/// but also a pavilion, a shelter or another structure.
pub fn tree_cover(ndsm: &Raster<f32>) -> Raster<f32> {
    let grid = ndsm.grid;
    let (cover_grid, k) = cover_grid(&grid);
    let mut cover = Raster::filled(cover_grid, f32::NAN);
    for cy in 0..cover_grid.height {
        for cx in 0..cover_grid.width {
            let (mut known, mut trees) = (0u32, 0u32);
            for y in cy * k..((cy + 1) * k).min(grid.height) {
                for x in cx * k..((cx + 1) * k).min(grid.width) {
                    let height = ndsm.get(x, y);
                    if !height.is_nan() {
                        known += 1;
                        trees += u32::from(height >= TREE_HEIGHT_M);
                    }
                }
            }
            if known > 0 {
                cover.set(cx, cy, trees as f32 / known as f32);
            }
        }
    }
    cover
}

/// The grid of the [`tree_cover`] of an nDSM on `grid` and the nDSM cells per side of one of
/// its cells.
fn cover_grid(grid: &crate::raster::GridSpec) -> (crate::raster::GridSpec, u32) {
    let k = (TREE_COVER_CELL_M / grid.pixel_size).round().max(1.0) as u32;
    let cover = crate::raster::GridSpec {
        pixel_size: grid.pixel_size * f64::from(k),
        width: grid.width.div_ceil(k),
        height: grid.height.div_ceil(k),
        ..*grid
    };
    (cover, k)
}

/// What the nDSM is read from. A cell takes the highest point of the `tiles` in it; where none
/// lies, the surface model minus the terrain; where that is missing, the height read from the
/// point clouds.
pub struct NdsmSources<'a> {
    /// LGB nDOM tiles.
    pub tiles: &'a [PathBuf],
    /// The surface model and the terrain model.
    pub surface: Option<(&'a Raster<f32>, &'a Raster<f32>)>,
    /// Heights above ground read from classified point clouds.
    pub heights: Option<&'a Raster<f32>>,
}

/// The heights and colours of one band of rows take at most this much memory.
const BAND_BYTES: u64 = 64 << 20;
/// The point raster of one stripe of rows takes at most this much memory.
const STRIPE_BYTES: u64 = 512 << 20;

/// Writes the coloured nDSM over `bbox` as RGBA PNG with its world file and returns its
/// [`tree_cover`].
pub fn write_ndsm(
    sources: &NdsmSources,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<Raster<f32>, DeriveError> {
    write_ndsm_within(sources, bbox, root, out, BAND_BYTES, STRIPE_BYTES)
}

/// [`write_ndsm`] with the bytes of a band and of a stripe given.
///
/// The map is never held whole (GitLab issue 36: 400 million cells for a town of 4 km x 4 km).
/// The rows are made band by band: heights, colours, PNG rows and tree cover of a band, then
/// the next. The points of the tiles are sorted into a raster of one stripe of rows at a time.
fn write_ndsm_within(
    sources: &NdsmSources,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
    band_bytes: u64,
    stripe_bytes: u64,
) -> Result<Raster<f32>, DeriveError> {
    let grid = template_grid(bbox, NDSM_PIXEL_M)?;
    let mut claims = sources
        .tiles
        .iter()
        .map(|tile| claimed_rows(tile, &grid))
        .collect::<Result<Vec<_>, _>>()?;
    loop {
        match encode(sources, &grid, &claims, band_bytes, stripe_bytes) {
            Ok((png, cover)) => {
                write_image_with_world_file(root, out, &png, "pgw", &grid.world_file())?;
                return Ok(cover);
            }
            // A point of this tile lies outside the bounds its header gives: the tile is read
            // for every stripe, which loses none. Each tile comes here once at most.
            Err(Stop::Misclaimed(tile)) => claims[tile] = None,
            Err(Stop::Failed(e)) => return Err(e),
        }
    }
}

/// Why an attempt to make the nDSM ended.
enum Stop {
    /// The points of this tile leave the rows its header claims.
    Misclaimed(usize),
    Failed(DeriveError),
}

impl From<DeriveError> for Stop {
    fn from(e: DeriveError) -> Self {
        Self::Failed(e)
    }
}

/// The rows of `grid` the header of the tile claims, with a quarter cell to spare; `None` for
/// a header without usable bounds: the tile then counts for every row.
fn claimed_rows(
    tile: &Path,
    grid: &crate::raster::GridSpec,
) -> Result<Option<(u32, u32)>, DeriveError> {
    let reader = las::Reader::from_path(tile)
        .map_err(|e| DeriveError::Image(format!("{}: {e}", tile.display())))?;
    let bounds = reader.header().bounds();
    let spare = grid.pixel_size / 4.0;
    let row = |y: f64| ((grid.north - y) / grid.pixel_size).floor();
    let (first, last) = (row(bounds.max.y + spare), row(bounds.min.y - spare));
    if !first.is_finite() || !last.is_finite() || first > last {
        return Ok(None);
    }
    let height = f64::from(grid.height);
    Ok(Some((
        first.clamp(0.0, height) as u32,
        (last + 1.0).clamp(0.0, height) as u32,
    )))
}

/// The PNG bytes of the nDSM and its tree cover.
fn encode(
    sources: &NdsmSources,
    grid: &crate::raster::GridSpec,
    claims: &[Option<(u32, u32)>],
    band_bytes: u64,
    stripe_bytes: u64,
) -> Result<(Vec<u8>, Raster<f32>), Stop> {
    use rayon::prelude::*;
    use std::io::Write as _;
    let png_error = |e: png::EncodingError| Stop::Failed(DeriveError::Image(e.to_string()));
    let width = grid.width.max(1) as usize;
    let (cover_grid, k) = cover_grid(grid);
    let mut cover = Raster::filled(cover_grid, f32::NAN);
    let all = (0, grid.height);
    let tile_rows: Vec<(u32, u32)> = claims.iter().map(|claim| claim.unwrap_or(all)).collect();
    let stripe_rows = u32::try_from(stripe_bytes / (width as u64 * 4))
        .unwrap_or(u32::MAX)
        .max(1);
    let mut points = PointRows {
        tiles: sources.tiles,
        claims,
        tile_rows: &tile_rows,
        grid: *grid,
        stripes: stripes(grid.height, &tile_rows, stripe_rows),
        loaded: None,
    };
    // As `image` encodes an RGBA image: fast compression, the filter chosen per row.
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, grid.width, grid.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_filter(png::Filter::Adaptive);
    let mut writer = encoder.write_header().map_err(png_error)?;
    let mut stream = writer.stream_writer().map_err(png_error)?;
    let band_rows = band_rows(grid.width, k, band_bytes);
    let mut first = 0;
    while first < grid.height {
        let rows = band_rows.min(grid.height - first);
        let mut band = Raster::filled(
            crate::raster::GridSpec {
                north: grid.north - f64::from(first) * grid.pixel_size,
                height: rows,
                ..*grid
            },
            f32::NAN,
        );
        points.copy_rows(first, rows, &mut band.data)?;
        // The rows take their coordinates from the grid of the map, not of the band, so each
        // cell is the one the whole raster would hold.
        band.data
            .par_chunks_mut(width)
            .enumerate()
            .for_each(|(i, row)| {
                let y = first + i as u32;
                if let Some((dsm, dtm)) = sources.surface {
                    fill_row_from_dsm(row, grid, y, dsm, dtm);
                }
                if let Some(heights) = sources.heights {
                    fill_row_from_heights(row, grid, y, heights);
                }
            });
        let pixels: Vec<u8> = band.data.iter().flat_map(|h| colour(*h)).collect();
        stream
            .write_all(&pixels)
            .map_err(|e| DeriveError::Image(e.to_string()))?;
        // A band begins at a whole cell of the tree cover, so its cover is that of the map.
        let part = tree_cover(&band);
        let at = (first / k) as usize * cover_grid.width as usize;
        cover.data[at..at + part.data.len()].copy_from_slice(&part.data);
        first += rows;
    }
    stream.finish().map_err(png_error)?;
    writer.finish().map_err(png_error)?;
    Ok((png, cover))
}

/// The highest point per cell, read from the tiles one stripe of rows at a time.
struct PointRows<'a> {
    tiles: &'a [PathBuf],
    claims: &'a [Option<(u32, u32)>],
    /// The rows each tile is read for.
    tile_rows: &'a [(u32, u32)],
    grid: crate::raster::GridSpec,
    stripes: Vec<(u32, u32)>,
    /// The stripe at hand and its raster; none when no tile has rows in it.
    loaded: Option<(usize, Option<Raster<f32>>)>,
}

impl PointRows<'_> {
    /// Copies the rows `first..first + rows` to `out`; cells without a point are left as
    /// they are.
    fn copy_rows(&mut self, first: u32, rows: u32, out: &mut [f32]) -> Result<(), Stop> {
        let width = self.grid.width.max(1) as usize;
        for (y, row) in (first..first + rows).zip(out.chunks_mut(width)) {
            let stripe = self.stripes.partition_point(|&(_, end)| end <= y);
            if self.loaded.as_ref().map(|(i, _)| *i) != Some(stripe) {
                // The stripe before is freed first: only one is held.
                self.loaded = None;
                self.loaded = Some((stripe, self.load(stripe)?));
            }
            if let Some((_, Some(raster))) = &self.loaded {
                let at = (y - self.stripes[stripe].0) as usize * width;
                row.copy_from_slice(&raster.data[at..at + width]);
            }
        }
        Ok(())
    }

    /// The raster of the stripe `i`, read from the tiles with rows in it.
    fn load(&self, i: usize) -> Result<Option<Raster<f32>>, Stop> {
        let (first, end) = self.stripes[i];
        let mut raster = None;
        for (tile, &(from, to)) in self.tile_rows.iter().enumerate() {
            if from >= end || to <= first {
                continue;
            }
            let raster = raster.get_or_insert_with(|| {
                Raster::filled(
                    crate::raster::GridSpec {
                        north: self.grid.north - f64::from(first) * self.grid.pixel_size,
                        height: end - first,
                        ..self.grid
                    },
                    f32::NAN,
                )
            });
            let kept = add_tile_points(
                &self.tiles[tile],
                &self.grid,
                (first, end),
                self.claims[tile],
                raster,
            )?;
            if !kept {
                return Err(Stop::Misclaimed(tile));
            }
        }
        Ok(raster)
    }
}

/// The rows of a band of `width` cells that fit into `bytes`: whole cells of the tree cover
/// (`cover_rows` rows each), at least one.
fn band_rows(width: u32, cover_rows: u32, bytes: u64) -> u32 {
    // Per cell 4 bytes of height and 4 of colour.
    let rows = bytes / (u64::from(width.max(1)) * 8);
    let cells = (rows / u64::from(cover_rows)).max(1);
    u32::try_from(cells * u64::from(cover_rows)).unwrap_or(u32::MAX - u32::MAX % cover_rows)
}

/// The rows `0..height` in stripes of at most `max_rows`, cut where the rows of a tile begin
/// and end, so that a tile lies in one stripe where it fits.
fn stripes(height: u32, tile_rows: &[(u32, u32)], max_rows: u32) -> Vec<(u32, u32)> {
    let mut cuts: Vec<u32> = tile_rows
        .iter()
        .flat_map(|&(first, end)| [first, end])
        .chain([0, height])
        .filter(|&row| row <= height)
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut stripes = Vec::new();
    for pair in cuts.windows(2) {
        let (first, end) = (u64::from(pair[0]), u64::from(pair[1]));
        let parts = (end - first).div_ceil(u64::from(max_rows.max(1)));
        let cut = |i: u64| (first + ((end - first) * i).div_ceil(parts)) as u32;
        stripes.extend((0..parts).map(|i| (cut(i), cut(i + 1))));
    }
    stripes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nDSM of the whole map in one raster, as the bands hold it piece by piece: the highest
    /// point per 0.2 m cell, `NaN` where no point lies.
    fn rasterize(tiles: &[PathBuf], bbox: &BoundingBox) -> Result<Raster<f32>, DeriveError> {
        let grid = template_grid(bbox, NDSM_PIXEL_M)?;
        let mut raster = Raster::filled(grid, f32::NAN);
        for path in tiles {
            add_tile_points(path, &grid, (0, grid.height), None, &mut raster)?;
        }
        Ok(raster)
    }

    /// [`fill_row_from_dsm`] for every row of `ndsm`.
    fn fill_from_dsm(ndsm: &mut Raster<f32>, dsm: &Raster<f32>, dtm: &Raster<f32>) {
        let grid = ndsm.grid;
        for (y, row) in (0..grid.height).zip(ndsm.data.chunks_mut(grid.width as usize)) {
            fill_row_from_dsm(row, &grid, y, dsm, dtm);
        }
    }

    /// [`fill_row_from_heights`] for every row of `ndsm`.
    fn fill_from_heights(ndsm: &mut Raster<f32>, heights: &Raster<f32>) {
        let grid = ndsm.grid;
        for (y, row) in (0..grid.height).zip(ndsm.data.chunks_mut(grid.width as usize)) {
            fill_row_from_heights(row, &grid, y, heights);
        }
    }

    const NO_SOURCES: NdsmSources = NdsmSources {
        tiles: &[],
        surface: None,
        heights: None,
    };

    /// A LAZ file with the given points (x, y, z in EPSG:25833 / metres above ground).
    fn laz(dir: &Path, name: &str, points: &[(f64, f64, f64)]) -> PathBuf {
        let path = dir.join(name);
        // Scale and offsets as in the LGB files (0.01 m, offset 400 000 / 5 800 000).
        let mut builder = las::Builder::from((1, 2));
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(400_000.0),
            y: transform(5_800_000.0),
            z: transform(0.0),
        };
        let header = builder.into_header().unwrap();
        let mut writer = las::Writer::from_path(&path, header).unwrap();
        for &(x, y, z) in points {
            writer
                .write_point(las::Point {
                    x,
                    y,
                    z,
                    ..Default::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        path
    }

    fn bbox() -> BoundingBox {
        BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_000.0,
            max_e: 421_001.0,
            max_n: 5_821_001.0,
        }
    }

    #[test]
    fn rasterize_keeps_max_height() {
        let dir = tempfile::tempdir().unwrap();
        let tile = laz(
            dir.path(),
            "a.laz",
            &[
                (421_000.1, 5_821_000.9, 1.0),
                (421_000.15, 5_821_000.85, 3.0),
            ],
        );
        let r = rasterize(&[tile], &bbox()).unwrap();
        assert_eq!((r.grid.width, r.grid.height), (5, 5));
        assert!((r.get(0, 0) - 3.0).abs() < 0.01, "{}", r.get(0, 0));
        assert!(r.get(4, 4).is_nan());
    }

    #[test]
    fn points_outside_bbox_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let tile = laz(
            dir.path(),
            "a.laz",
            &[(421_005.1, 5_821_000.5, 9.0), (420_999.9, 5_821_000.5, 9.0)],
        );
        let r = rasterize(&[tile], &bbox()).unwrap();
        assert!(r.data.iter().all(|z| z.is_nan()));
    }

    #[test]
    fn two_tiles_are_seamless() {
        let dir = tempfile::tempdir().unwrap();
        let west = laz(dir.path(), "w.laz", &[(421_000.9, 5_821_000.5, 2.0)]);
        let east = laz(dir.path(), "e.laz", &[(421_001.1, 5_821_000.5, 4.0)]);
        let wide = BoundingBox {
            max_e: 421_002.0,
            ..bbox()
        };
        let r = rasterize(&[west, east], &wide).unwrap();
        assert!((r.get(4, 2) - 2.0).abs() < 0.01);
        assert!((r.get(5, 2) - 4.0).abs() < 0.01);
    }

    /// GitLab issue 36: a town of 4 km x 4 km has 400 million nDSM cells. Raster, colours and
    /// PNG bytes of the whole map took 3.2 GB; written in bands, the file holds the same
    /// pixels and the tree cover is the same.
    #[test]
    fn the_ndsm_written_in_bands_is_the_one_of_the_whole_raster() {
        let dir = tempfile::tempdir().unwrap();
        // 12.6 m x 9.4 m: no whole number of tree-cover cells in either direction.
        let bbox = BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_000.0,
            max_e: 421_012.6,
            max_n: 5_821_009.4,
        };
        // Two tiles, the north and the south half, points at cell centres.
        let points = |south: f64, rows: u32| -> Vec<(f64, f64, f64)> {
            (0..rows)
                .flat_map(|row| (0..63u32).map(move |col| (row, col)))
                .filter(|(row, col)| (row * 7 + col * 3) % 5 != 0)
                .map(|(row, col)| {
                    (
                        421_000.1 + f64::from(col) * 0.2,
                        south + 0.1 + f64::from(row) * 0.2,
                        f64::from((row * 13 + col * 29) % 900) / 100.0,
                    )
                })
                .collect()
        };
        let tiles = [
            laz(dir.path(), "south.laz", &points(5_821_000.0, 20)),
            laz(dir.path(), "north.laz", &points(5_821_005.0, 15)),
        ];
        let ground = surface(&bbox, 1.0, |e, n| {
            (50.0 + (e - 421_000.0) * 0.1 + (n - 5_821_000.0) * 0.05) as f32
        });
        let top = surface(&bbox, 1.0, |e, n| {
            if (e as i64 + n as i64) % 3 == 0 {
                f32::NAN
            } else {
                (50.0 + ((e - 421_000.0) * 0.9) % 12.0) as f32
            }
        });
        let heights = surface(
            &bbox,
            1.0,
            |e, _| {
                if e < 421_006.0 { 4.0 } else { f32::NAN }
            },
        );

        let mut whole = rasterize(&tiles, &bbox).unwrap();
        fill_from_dsm(&mut whole, &top, &ground);
        fill_from_heights(&mut whole, &heights);
        let cover = tree_cover(&whole);
        let (width, height) = (whole.grid.width, whole.grid.height);
        assert_eq!((width, height), (63, 47));

        // Bands of 5 rows and stripes of 11: every seam between them is crossed.
        let sources = NdsmSources {
            tiles: &tiles,
            surface: Some((&top, &ground)),
            heights: Some(&heights),
        };
        let out = dir.path().join("ndsm.png");
        let got =
            write_ndsm_within(&sources, &bbox, dir.path(), &out, 63 * 8 * 7, 63 * 4 * 11).unwrap();
        let png = image::open(&out).unwrap().to_rgba8();
        assert_eq!((png.width(), png.height()), (width, height));
        let mut colours = std::collections::BTreeSet::new();
        for y in 0..height {
            for x in 0..width {
                assert_eq!(png.get_pixel(x, y).0, colour(whole.get(x, y)), "{x} {y}");
                colours.insert(png.get_pixel(x, y).0);
            }
        }
        assert_eq!(colours.len(), 5, "every class of height is on the map");
        let bits = |r: &Raster<f32>| r.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
        assert_eq!(got.grid, cover.grid);
        assert_eq!(bits(&got), bits(&cover));
        let world = std::fs::read_to_string(dir.path().join("ndsm.pgw")).unwrap();
        assert_eq!(world, whole.grid.world_file());
    }

    #[test]
    fn a_band_holds_whole_cells_of_the_tree_cover_within_its_bytes() {
        // 4 km at 0.2 m: 20 250 cells a row, 8 bytes a cell (height and colour).
        let rows = band_rows(20_250, 5, BAND_BYTES);
        assert_eq!(rows, 410);
        assert!(u64::from(rows) * 20_250 * 8 <= BAND_BYTES);
        // A row wider than the bytes still makes a band.
        assert_eq!(band_rows(20_250, 5, 1), 5);
    }

    #[test]
    fn the_stripes_follow_the_tiles() {
        // Two tiles of 5000 rows under a map of 10 000 rows: each is read once.
        assert_eq!(
            stripes(10_000, &[(0, 5_000), (5_000, 10_000)], 6_000),
            [(0, 5_000), (5_000, 10_000)]
        );
        // A tile over more rows than a stripe holds is read in parts.
        assert_eq!(
            stripes(10_000, &[(0, 10_000)], 6_000),
            [(0, 5_000), (5_000, 10_000)]
        );
        // Rows without a tile are stripes too: the other sources fill them.
        assert_eq!(
            stripes(100, &[(20, 40)], 6_000),
            [(0, 20), (20, 40), (40, 100)]
        );
        assert_eq!(stripes(25, &[], 10), [(0, 9), (9, 17), (17, 25)]);
        assert!(stripes(0, &[], 10).is_empty());
    }

    /// A tile whose header gives bounds that its points leave is read for every stripe: no
    /// point is lost.
    #[test]
    fn a_tile_with_wrong_bounds_in_its_header_still_gives_all_its_points() {
        use std::io::{Seek, SeekFrom, Write};
        let dir = tempfile::tempdir().unwrap();
        let bbox = BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_000.0,
            max_e: 421_002.0,
            max_n: 5_821_008.0,
        };
        let tile = laz(
            dir.path(),
            "a.laz",
            &[(421_000.1, 5_821_007.9, 5.0), (421_000.1, 5_821_000.1, 9.0)],
        );
        // Maximum and minimum of y in a LAS header: the tile claims the top metre only.
        let mut file = std::fs::OpenOptions::new().write(true).open(&tile).unwrap();
        file.seek(SeekFrom::Start(203)).unwrap();
        file.write_all(&5_821_007.1_f64.to_le_bytes()).unwrap();
        drop(file);
        let tiles = [tile];
        let whole = rasterize(&tiles, &bbox).unwrap();
        assert_eq!(colour(whole.get(0, 39)), colour(9.0));

        let sources = NdsmSources {
            tiles: &tiles,
            ..NO_SOURCES
        };
        let out = dir.path().join("ndsm.png");
        write_ndsm_within(&sources, &bbox, dir.path(), &out, 10 * 8 * 5, 10 * 4 * 10).unwrap();
        let png = image::open(&out).unwrap().to_rgba8();
        assert_eq!(png.get_pixel(0, 0).0, colour(5.0));
        assert_eq!(png.get_pixel(0, 39).0, colour(9.0));
    }

    #[test]
    fn colour_ramp() {
        assert_eq!(colour(f32::NAN)[3], 0);
        assert_eq!(colour(0.1)[3], 0);
        assert_eq!(colour(0.5), [0xf2, 0xd1, 0x4b, 255]);
        assert_eq!(colour(1.5), [0xf0, 0x8a, 0x24, 255]);
        assert_eq!(colour(5.0), [0x4a, 0xa3, 0x5a, 255]);
        assert_eq!(colour(20.0), [0x1f, 0x6b, 0x3a, 255]);
    }

    #[test]
    fn png_has_world_file() {
        let dir = tempfile::tempdir().unwrap();
        let tiles = [laz(dir.path(), "a.laz", &[(421_000.1, 5_821_000.9, 1.5)])];
        let out = dir.path().join("ndsm.png");
        let sources = NdsmSources {
            tiles: &tiles,
            ..NO_SOURCES
        };
        write_ndsm(&sources, &bbox(), out.parent().unwrap(), &out).unwrap();
        let img = image::open(&out).unwrap().to_rgba8();
        assert_eq!(img.get_pixel(0, 0).0, [0xf0, 0x8a, 0x24, 255]);
        assert_eq!(img.get_pixel(4, 4).0[3], 0);
        let world = std::fs::read_to_string(dir.path().join("ndsm.pgw")).unwrap();
        let grid = crate::raster::GridSpec::from_world_file(&world, 5, 5).unwrap();
        assert!((grid.west - 421_000.0).abs() < 1e-6);
    }

    #[test]
    fn tree_cover_is_the_share_of_cells_at_least_3_m_high() {
        // 7 × 5 cells of 0.2 m: one whole metre cell and a part one east of it.
        let grid = crate::raster::GridSpec {
            west: 421_000.0,
            north: 5_821_001.0,
            pixel_size: 0.2,
            width: 7,
            height: 5,
        };
        let mut ndsm = Raster::filled(grid, f32::NAN);
        for y in 0..5 {
            for x in 0..5 {
                // Two rows of trees, one of 3 m exactly; the rest are hedges and lawn.
                ndsm.set(x, y, [12.0, 3.0, 2.9, 0.5, 0.0][y as usize]);
            }
        }
        ndsm.set(5, 0, 8.0);
        ndsm.set(6, 0, 1.0);
        let cover = tree_cover(&ndsm);
        assert_eq!(cover.grid.west, grid.west);
        assert_eq!(cover.grid.north, grid.north);
        assert_eq!(cover.grid.pixel_size, 1.0);
        assert_eq!((cover.grid.width, cover.grid.height), (2, 1));
        assert!((cover.get(0, 0) - 0.4).abs() < 1e-6, "{}", cover.get(0, 0));
        // Of the cells with data.
        assert!((cover.get(1, 0) - 0.5).abs() < 1e-6, "{}", cover.get(1, 0));
        ndsm.set(5, 0, f32::NAN);
        ndsm.set(6, 0, f32::NAN);
        assert!(tree_cover(&ndsm).get(1, 0).is_nan());
    }

    /// A raster over `bbox` with `pixel` metres per cell and the value `f(e, n)` at each centre.
    fn surface(bbox: &BoundingBox, pixel: f64, f: impl Fn(f64, f64) -> f32) -> Raster<f32> {
        let grid = template_grid(bbox, pixel).unwrap();
        let mut r = Raster::filled(grid, f32::NAN);
        for y in 0..grid.height {
            for x in 0..grid.width {
                let e = grid.west + (f64::from(x) + 0.5) * pixel;
                let n = grid.north - (f64::from(y) + 0.5) * pixel;
                r.set(x, y, f(e, n));
            }
        }
        r
    }

    const AREA: BoundingBox = BoundingBox {
        min_e: 392_800.0,
        min_n: 5_820_800.0,
        max_e: 392_810.0,
        max_n: 5_820_810.0,
    };

    #[test]
    fn ndsm_from_bdom_minus_dtm() {
        // Ground rises 1 m per metre east from 30 m; the surface is flat at 38 m.
        let dtm = surface(&AREA.buffered(2.0), 1.0, |e, _| {
            (30.0 + (e - 392_800.0)) as f32
        });
        let dsm = surface(&AREA, 0.2, |_, _| 38.0);
        let mut ndsm = rasterize(&[], &AREA).unwrap();
        fill_from_dsm(&mut ndsm, &dsm, &dtm);
        // Cell centre at e = 392 800.1: ground 30.1 m (bilinear between 1 m centres).
        assert!((ndsm.get(0, 0) - 7.9).abs() < 1e-3, "{}", ndsm.get(0, 0));
        // e = 392 805.1: ground 35.1 m.
        assert!(
            (ndsm.get(25, 10) - 2.9).abs() < 1e-3,
            "{}",
            ndsm.get(25, 10)
        );
        // e = 392 809.9: ground 39.9 m above the surface; clamped at 0.
        assert_eq!(ndsm.get(49, 0), 0.0);
    }

    #[test]
    fn edge_cells_are_filled() {
        // The DTM mosaic covers exactly the map area, like in derive.
        let dtm = surface(&AREA, 1.0, |_, _| 30.0);
        let dsm = surface(&AREA, 0.2, |_, _| 45.0);
        let mut ndsm = rasterize(&[], &AREA).unwrap();
        fill_from_dsm(&mut ndsm, &dsm, &dtm);
        let last = ndsm.grid.width - 1;
        for (x, y) in [(0, 0), (last, 0), (0, last), (last, last)] {
            assert_eq!(ndsm.get(x, y), 15.0, "({x}, {y})");
        }
    }

    #[test]
    fn laz_wins_over_bdom() {
        let dir = tempfile::tempdir().unwrap();
        let tile = laz(dir.path(), "a.laz", &[(392_800.1, 5_820_809.9, 2.0)]);
        let mut ndsm = rasterize(&[tile], &AREA).unwrap();
        let dtm = surface(&AREA.buffered(2.0), 1.0, |_, _| 30.0);
        let dsm = surface(&AREA, 0.2, |_, _| 45.0);
        fill_from_dsm(&mut ndsm, &dsm, &dtm);
        assert_eq!(ndsm.get(0, 0), 2.0);
        assert_eq!(ndsm.get(1, 0), 15.0);
    }

    #[test]
    fn missing_surface_or_ground_stays_empty() {
        let mut ndsm = rasterize(&[], &AREA).unwrap();
        let dtm = surface(&AREA.buffered(2.0), 1.0, |e, _| {
            if e < 392_805.0 { 30.0 } else { f32::NAN }
        });
        let dsm = surface(
            &AREA,
            0.2,
            |_, n| if n > 5_820_805.0 { 45.0 } else { f32::NAN },
        );
        fill_from_dsm(&mut ndsm, &dsm, &dtm);
        assert_eq!(ndsm.get(0, 0), 15.0);
        assert!(ndsm.get(0, 49).is_nan(), "no surface");
        assert!(ndsm.get(49, 0).is_nan(), "no ground");
    }

    /// A LAZ file with the given returns (x, y, z, ASPRS class).
    fn classified(dir: &Path, points: &[(f64, f64, f64, u8)]) -> PathBuf {
        let returns = points.iter().map(|&(x, y, z, class)| las::Point {
            x,
            y,
            z,
            classification: las::point::Classification::new(class).unwrap(),
            ..Default::default()
        });
        returns_file(dir, returns.collect())
    }

    /// A LAZ file with the given returns.
    fn returns_file(dir: &Path, returns: Vec<las::Point>) -> PathBuf {
        let path = dir.join("classified.laz");
        let mut builder = las::Builder::from((1, 2));
        let transform = |offset| las::Transform {
            scale: 0.01,
            offset,
        };
        builder.transforms = las::Vector {
            x: transform(400_000.0),
            y: transform(5_800_000.0),
            z: transform(0.0),
        };
        let mut writer = las::Writer::from_path(&path, builder.into_header().unwrap()).unwrap();
        for point in returns {
            writer.write_point(point).unwrap();
        }
        writer.close().unwrap();
        path
    }

    fn metres(side: f64) -> BoundingBox {
        BoundingBox {
            min_e: 421_000.0,
            min_n: 5_821_000.0,
            max_e: 421_000.0 + side,
            max_n: 5_821_000.0 + side,
        }
    }

    #[test]
    fn point_heights_are_the_highest_return_above_the_terrain_without_noise() {
        let dir = tempfile::tempdir().unwrap();
        // A terrain that rises 1 m per metre eastwards: 10 m at the west edge.
        let dtm = surface(&metres(4.0), 1.0, |e, _| (10.0 + e - 421_000.0) as f32);
        let tile = classified(
            dir.path(),
            &[
                (421_001.25, 5_821_003.5, 20.0, 1),
                (421_001.75, 5_821_003.5, 15.0, 5),
                (421_001.5, 5_821_003.5, 90.0, 18),
                (421_001.5, 5_821_003.5, 80.0, 7),
                (421_001.5, 5_821_003.5, 70.0, 22),
                // Below the ground.
                (421_003.5, 5_821_000.5, 5.0, 2),
                // Beside the grid.
                (421_005.0, 5_821_000.5, 50.0, 1),
            ],
        );
        let mut heights = Raster::filled(template_grid(&metres(4.0), 1.0).unwrap(), f32::NAN);
        add_point_heights(&tile, &dtm, &[22], &mut heights).unwrap();
        // 20 m at 1.25 m east, where the ground is 11.25 m.
        assert!(
            (heights.get(1, 0) - 8.75).abs() < 0.01,
            "{}",
            heights.get(1, 0)
        );
        assert_eq!(heights.get(3, 3), 0.0);
        assert_eq!(heights.data.iter().filter(|h| !h.is_nan()).count(), 2);
    }

    #[test]
    fn point_heights_follow_the_cell_size_and_stop_at_every_edge() {
        let dir = tempfile::tempdir().unwrap();
        // The terrain reaches beyond the grid, so only the grid turns the outer returns away.
        let dtm = surface(&metres(4.0).buffered(2.0), 1.0, |_, _| 10.0);
        let tile = classified(
            dir.path(),
            &[
                (421_000.5, 5_821_000.5, 13.0, 1),
                (421_003.5, 5_821_003.5, 15.0, 1),
                // West, north, east and south of the grid.
                (420_999.5, 5_821_003.5, 99.0, 1),
                (421_000.5, 5_821_004.5, 99.0, 1),
                (421_004.5, 5_821_000.5, 99.0, 1),
                (421_003.5, 5_820_999.5, 99.0, 1),
            ],
        );
        let mut heights = Raster::filled(template_grid(&metres(4.0), 2.0).unwrap(), f32::NAN);
        add_point_heights(&tile, &dtm, &[], &mut heights).unwrap();
        assert!(heights.get(0, 0).is_nan(), "{}", heights.get(0, 0));
        assert_eq!(heights.get(1, 0), 5.0);
        assert_eq!(heights.get(0, 1), 3.0);
        assert!(heights.get(1, 1).is_nan(), "{}", heights.get(1, 1));
    }

    #[test]
    fn synthetic_and_withheld_returns_do_not_count() {
        let dir = tempfile::tempdir().unwrap();
        let dtm = surface(&metres(2.0), 1.0, |_, _| 10.0);
        let at = |x: f64, z: f64| las::Point {
            x,
            y: 5_821_001.5,
            z,
            ..Default::default()
        };
        let synthetic = las::Point {
            is_synthetic: true,
            ..at(421_000.5, 99.0)
        };
        let withheld = las::Point {
            is_withheld: true,
            ..at(421_001.5, 99.0)
        };
        let tile = returns_file(dir.path(), vec![at(421_000.5, 13.0), synthetic, withheld]);
        let mut heights = Raster::filled(template_grid(&metres(2.0), 1.0).unwrap(), f32::NAN);
        add_point_heights(&tile, &dtm, &[], &mut heights).unwrap();
        assert_eq!(heights.get(0, 0), 3.0);
        assert!(heights.get(1, 0).is_nan(), "{}", heights.get(1, 0));
    }

    #[test]
    fn a_chunk_of_points_is_bounded_in_points_and_bytes() {
        assert_eq!(chunk_points(34), CHUNK_POINTS);
        // 64 MiB of records of 1 000 bytes.
        assert_eq!(chunk_points(1_000), 67_108);
        assert_eq!(chunk_points(0), CHUNK_POINTS);
    }

    #[test]
    fn each_ndsm_cell_takes_the_height_of_the_metre_it_lies_in() {
        let mut heights = Raster::filled(template_grid(&metres(2.0), 1.0).unwrap(), f32::NAN);
        for (x, y, height) in [(0, 0, 1.0), (1, 0, 2.0), (0, 1, 3.0), (1, 1, 4.0)] {
            heights.set(x, y, height);
        }
        let mut ndsm = Raster::filled(template_grid(&metres(2.0), 0.2).unwrap(), f32::NAN);
        fill_from_heights(&mut ndsm, &heights);
        for (x, y, height) in [
            (0, 0, 1.0),
            (4, 4, 1.0),
            (5, 4, 2.0),
            (4, 5, 3.0),
            (5, 5, 4.0),
            (9, 9, 4.0),
        ] {
            assert_eq!(ndsm.get(x, y), height, "({x}, {y})");
        }
    }

    #[test]
    fn an_empty_cell_takes_the_highest_of_its_neighbours() {
        let mut heights = Raster::filled(template_grid(&metres(5.0), 1.0).unwrap(), f32::NAN);
        heights.set(0, 0, 4.0);
        heights.set(2, 2, 9.0);
        let filled = fill_holes(&heights);
        assert_eq!(
            filled.get(0, 0),
            4.0,
            "a cell with returns keeps its height"
        );
        assert_eq!(filled.get(1, 1), 9.0);
        assert_eq!(filled.get(0, 1), 4.0);
        assert_eq!(filled.get(3, 3), 9.0);
        // Two cells from every return: still empty, the fill does not spread.
        assert!(filled.get(4, 4).is_nan());
    }

    #[test]
    fn point_heights_fill_only_the_empty_cells_of_the_ndsm() {
        let mut heights = Raster::filled(template_grid(&bbox(), 1.0).unwrap(), 7.0);
        let mut ndsm = Raster::filled(template_grid(&bbox(), 0.2).unwrap(), f32::NAN);
        ndsm.set(0, 0, 1.0);
        fill_from_heights(&mut ndsm, &heights);
        assert_eq!(ndsm.get(0, 0), 1.0);
        assert_eq!(ndsm.get(4, 4), 7.0);
        heights.set(0, 0, f32::NAN);
        let mut ndsm = Raster::filled(ndsm.grid, f32::NAN);
        fill_from_heights(&mut ndsm, &heights);
        assert!(ndsm.data.iter().all(|h| h.is_nan()));
    }

    #[test]
    fn a_point_in_the_first_claimed_row_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        // Row 2 of the five rows of the 1 m box.
        let tile = laz(dir.path(), "a.laz", &[(421_000.5, 5_821_000.5, 7.0)]);
        let grid = template_grid(&bbox(), NDSM_PIXEL_M).unwrap();
        let mut raster = Raster::filled(grid, f32::NAN);
        let kept = add_tile_points(&tile, &grid, (0, grid.height), Some((2, 3)), &mut raster);
        assert!(kept.unwrap());
        assert_eq!(raster.get(2, 2), 7.0);
    }

    #[test]
    fn a_header_claims_the_rows_of_its_bounds_with_a_quarter_cell_to_spare() {
        let dir = tempfile::tempdir().unwrap();
        let grid = template_grid(&bbox(), NDSM_PIXEL_M).unwrap();
        // 2 cm above the lower edge of row 2: the spare quarter cell (5 cm) reaches row 3.
        let tile = laz(dir.path(), "a.laz", &[(421_000.5, 5_821_000.42, 1.0)]);
        assert_eq!(claimed_rows(&tile, &grid).unwrap(), Some((2, 4)));
    }

    /// A loop over the bands that does not end fails here instead of at the clock of the run.
    #[test]
    fn the_bands_of_the_ndsm_end_after_the_last_row() {
        let (done, ended) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let grid = template_grid(&bbox(), NDSM_PIXEL_M).unwrap();
            let encoded = encode(&NO_SOURCES, &grid, &[], BAND_BYTES, STRIPE_BYTES);
            done.send(encoded.is_ok()).unwrap();
        });
        let ok = ended.recv_timeout(std::time::Duration::from_secs(20));
        assert_eq!(ok, Ok(true), "the nDSM of 5 x 5 cells was not finished");
    }
}
