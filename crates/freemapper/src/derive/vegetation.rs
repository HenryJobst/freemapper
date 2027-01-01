// SPDX-License-Identifier: AGPL-3.0-or-later

//! Vegetation areas from a classified laser point cloud: open land, runnable forest, the green
//! shades of slow running, walk and impassable vegetation, and undergrowth (ISSprOM 401, 405 to
//! 410). For parks and, later, forest maps.
//!
//! Ideas from karttapullautin (open land as the share of low returns, majority filter, minimum
//! area) and omapmaker (undergrowth as the share of returns just above the ground); the code is
//! our own. The green shades follow the density of the layer a runner moves through: the returns
//! between 0.8 and 3 m among all returns below 3 m (ADR 0138). A surface model cannot do this:
//! it shows the crowns, not whether one can run below them. Everything here is a candidate
//! (spec §4.5).

use freemapper_adapter_api::codes;
use geo::{Area as _, BoundingRect as _, Contains as _, Simplify as _};

use super::DeriveError;
use super::contours::{contour_lines, gaussian_smooth};
use crate::crs::BoundingBox;
use crate::measure::{SymbolMm2, SymbolScale};
use crate::raster::{GridSpec, Raster};

/// Cell of the classification.
pub const CELL_M: f64 = 3.0;
/// Fewer returns in a cell say nothing.
const MIN_RETURNS: usize = 4;
/// Below this height above ground a return is ground for the green index.
const GROUND_BELOW_M: f64 = 0.2;
/// Undergrowth band: knee to hip height.
const UNDERGROWTH_BELOW_M: f64 = 0.8;
/// The layer a runner moves through reaches from [`UNDERGROWTH_BELOW_M`] to this height. What
/// lies above does not count: every flight the states publish is flown without leaves, and a
/// share for the crowns put tall forest without undergrowth (58 % of its returns above 8 m)
/// beside a leafless thicket (ADR 0138).
const RUNNING_BELOW_M: f64 = 3.0;
/// Open land: at least this share of all returns lies lower than [`OPEN_BELOW_M`].
const OPEN_SHARE: f64 = 0.9;
const OPEN_BELOW_M: f64 = 0.9;
/// The defaults of [`Thresholds`] in percent: 406, 408 and 410 by the density of the running
/// layer (its returns among all returns below 3 m), then 407 and 409 by the share of
/// undergrowth (undergrowth / (undergrowth + ground)). The first was measured on the
/// Schmausenbuck (flown 2021-12-20) against the canopy height of the summer pictures: 71 % of
/// the thicket cells and 7 % of the tall forest are green from 20 % on; the index before gave
/// 29 % and 11 %.
pub const DEFAULT_THRESHOLDS_PCT: [f64; 5] = [20.0, 35.0, 50.0, 35.0, 56.0];

/// The shares from which a cell is a green shade, between 0 and 1. A project can set its own
/// (ADR 0240).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    slow_running: f64,
    walk: f64,
    impassable: f64,
    undergrowth_slow: f64,
    undergrowth_walk: f64,
}

impl Thresholds {
    /// From percentages in the order of [`DEFAULT_THRESHOLDS_PCT`].
    pub fn from_percent(percent: [f64; 5]) -> Self {
        let [
            slow_running,
            walk,
            impassable,
            undergrowth_slow,
            undergrowth_walk,
        ] = percent.map(|p| p / 100.0);
        Self {
            slow_running,
            walk,
            impassable,
            undergrowth_slow,
            undergrowth_walk,
        }
    }
}

impl Default for Thresholds {
    fn default() -> Self {
        Self::from_percent(DEFAULT_THRESHOLDS_PCT)
    }
}

/// Smallest area (1.5 mm × 1.5 mm, enlarged like the symbols); smaller patches are left out,
/// smaller holes filled.
const MIN_AREA_MM2: SymbolMm2 = SymbolMm2(2.25);
/// Outlines are simplified to this, on the ground.
const SIMPLIFY_M: f64 = 1.5;
/// The outlines are traced on a grid this many times finer than the classification, from the
/// 0/1 raster of a class blurred with a Gaussian of [`SMOOTH_SIGMA_M`] (ADR 0136): traced on the
/// cells themselves an outline runs in stairs of a whole cell, 16 to 22 % longer than its course.
/// Ruling: half a cell. The stairs repeat every cell, and a Gaussian of half that damps them to
/// under 1 %; a whole cell would shrink a block of four cells (6 m × 6 m) below the 0.5 contour.
/// The blur keeps the course of a straight edge and rounds corners.
const SMOOTH_SUBCELLS: u32 = 3;
const SMOOTH_SIGMA_M: f64 = CELL_M / 2.0;

/// One return of the point cloud.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VegetationPoint {
    pub e: f64,
    pub n: f64,
    /// Height above the terrain model (or above the ground points).
    pub height_m: f64,
    /// Classified as ground (LAS class 2).
    pub ground: bool,
    /// The only echo of its pulse: a roof or a wall gives one, a crown several.
    pub single: bool,
}

/// Returns higher than this decide whether a cell is a structure.
const STRUCTURE_ABOVE_M: f64 = 2.5;
/// From this share of single echoes among them, a cell is a roof or a wall, not a crown: in
/// Sanssouci (LGB 2021) 70 to 100 % on roofs, up to 30 % in crowns.
const STRUCTURE_SINGLE_SHARE: f64 = 0.6;

/// The cellar points of the AdV scheme: below the ground, in light wells and cellar stairs.
const CELLAR_CLASS: u8 = 24;

/// Points read per chunk.
const CHUNK_POINTS: u64 = 1_000_000;
/// A chunk takes at most this much memory, whatever record length the file's header claims.
const MAX_CHUNK_BYTES: u64 = 64 << 20;

/// Returns this close to a building are left out: walls, eaves and roof edges, which LGB does not
/// tell from vegetation (its classes are only ground, first echoes and last echoes).
const BUILDING_MARGIN_M: f64 = 1.0;
/// The cell of [`BuildingMask`].
const MASK_CELL_M: f64 = 0.5;

/// Where the returns are left out: on the buildings and within `BUILDING_MARGIN_M` of them.
pub struct BuildingMask {
    grid: GridSpec,
    data: Vec<bool>,
}

impl BuildingMask {
    /// The mask of `footprints` over `bbox`, both in the map's CRS.
    pub fn new(footprints: &[geo_types::Polygon<f64>], bbox: &BoundingBox) -> Self {
        use geo::{BoundingRect as _, Distance as _, Euclidean};
        let grid = GridSpec::covering(bbox, MASK_CELL_M);
        let mut data = vec![false; grid.width as usize * grid.height as usize];
        for footprint in footprints {
            let Some(rect) = footprint.bounding_rect() else {
                continue;
            };
            let col = |e: f64| ((e - grid.west) / grid.pixel_size).floor();
            let row = |n: f64| ((grid.north - n) / grid.pixel_size).floor();
            let clamp = |v: f64, max: u32| v.clamp(0.0, f64::from(max) - 1.0) as u32;
            let (x0, x1) = (
                clamp(col(rect.min().x - BUILDING_MARGIN_M), grid.width),
                clamp(col(rect.max().x + BUILDING_MARGIN_M), grid.width),
            );
            let (y0, y1) = (
                clamp(row(rect.max().y + BUILDING_MARGIN_M), grid.height),
                clamp(row(rect.min().y - BUILDING_MARGIN_M), grid.height),
            );
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let cell = &mut data[y as usize * grid.width as usize + x as usize];
                    if *cell {
                        continue;
                    }
                    let centre = geo_types::Point::new(
                        grid.west + (f64::from(x) + 0.5) * grid.pixel_size,
                        grid.north - (f64::from(y) + 0.5) * grid.pixel_size,
                    );
                    *cell = Euclidean.distance(&centre, footprint) <= BUILDING_MARGIN_M;
                }
            }
        }
        Self { grid, data }
    }

    /// Whether a return at `(e, n)` is left out.
    pub fn contains(&self, e: f64, n: f64) -> bool {
        let x = ((e - self.grid.west) / self.grid.pixel_size).floor();
        let y = ((self.grid.north - n) / self.grid.pixel_size).floor();
        x >= 0.0
            && y >= 0.0
            && x < f64::from(self.grid.width)
            && y < f64::from(self.grid.height)
            && self.data[y as usize * self.grid.width as usize + x as usize]
    }
}

/// Hands every return of a classified LAS/LAZ tile over `dtm` to `each`, with its height above
/// it, chunk by chunk. Buildings, noise and water are left out, the classes `left_out` of the
/// provider ([`PointCloudInfo::left_out`]), and every return over a cell of the DTM without data.
///
/// [`PointCloudInfo::left_out`]: freemapper_adapter_api::pointcloud::PointCloudInfo::left_out
pub fn read_tile(
    path: &std::path::Path,
    dtm: &Raster<f32>,
    left_out: &[u8],
    each: &mut dyn FnMut(VegetationPoint),
) -> Result<(), DeriveError> {
    use las::point::Classification;
    let grid = dtm.grid;
    let las_error = |e: las::Error| DeriveError::Image(format!("{}: {e}", path.display()));
    let mut reader = las::Reader::from_path(path).map_err(las_error)?;
    // A tile beside the area is not read at all.
    let bounds = reader.header().bounds();
    if bounds.max.x < grid.west
        || bounds.min.x > grid.west + f64::from(grid.width) * grid.pixel_size
        || bounds.max.y < grid.north - f64::from(grid.height) * grid.pixel_size
        || bounds.min.y > grid.north
    {
        return Ok(());
    }
    let mut points = las::PointDataBuilder::new()
        .for_header(reader.header())
        .build();
    let record_len = u64::from(reader.header().point_format().len()).max(1);
    let chunk = CHUNK_POINTS.min(MAX_CHUNK_BYTES / record_len).max(1);
    while reader.fill_points(chunk, &mut points).map_err(las_error)? > 0 {
        for point in points.points() {
            let point = point.map_err(las_error)?;
            // Synthetic fill points (under bridges and in dense forest), withheld points, cellar
            // points (24 of the AdV scheme) and bridges are no returns of what grows there.
            if point.is_synthetic
                || point.is_withheld
                || matches!(
                    point.classification,
                    Classification::Building
                        | Classification::LowPoint
                        | Classification::Water
                        | Classification::BridgeDeck
                        | Classification::HighNoise
                )
                || u8::from(point.classification) == CELLAR_CLASS
                || left_out.contains(&u8::from(point.classification))
            {
                continue;
            }
            let col = ((point.x - grid.west) / grid.pixel_size).floor();
            let row = ((grid.north - point.y) / grid.pixel_size).floor();
            if col < 0.0
                || row < 0.0
                || col >= f64::from(grid.width)
                || row >= f64::from(grid.height)
            {
                continue;
            }
            let ground = dtm.get(col as u32, row as u32);
            if ground.is_nan() {
                continue;
            }
            each(VegetationPoint {
                e: point.x,
                n: point.y,
                height_m: point.z - f64::from(ground),
                ground: point.classification == Classification::Ground,
                // 0 says nothing about the pulse: not counted as a single echo.
                single: point.number_of_returns == 1,
            });
        }
    }
    Ok(())
}

/// What a cell is, from open to impassable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VegetationClass {
    Open,
    Forest,
    SlowRunningGoodVisibility,
    WalkGoodVisibility,
    SlowRunning,
    Walk,
    Impassable,
}

impl VegetationClass {
    pub const ALL: [Self; 7] = [
        Self::Open,
        Self::Forest,
        Self::SlowRunningGoodVisibility,
        Self::WalkGoodVisibility,
        Self::SlowRunning,
        Self::Walk,
        Self::Impassable,
    ];

    /// The class of an ISSprOM symbol of [`Self::code`].
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.code() == code)
    }

    /// The ISSprOM symbol.
    pub fn code(self) -> &'static str {
        match self {
            Self::Open => codes::OPEN_LAND,
            Self::Forest => codes::FOREST,
            Self::SlowRunningGoodVisibility => codes::SLOW_RUNNING_GOOD_VISIBILITY,
            Self::WalkGoodVisibility => codes::WALK_GOOD_VISIBILITY,
            Self::SlowRunning => codes::SLOW_RUNNING,
            Self::Walk => codes::WALK,
            Self::Impassable => codes::DENSEST_VEGETATION,
        }
    }
}

/// Counts of one cell.
#[derive(Debug, Default, Clone, Copy)]
struct Counts {
    all: usize,
    low: usize,
    /// Returns above [`STRUCTURE_ABOVE_M`], and those of them that were single echoes.
    high: usize,
    high_single: usize,
    ground: f64,
    undergrowth: f64,
    /// Returns of the running layer, [`UNDERGROWTH_BELOW_M`] to [`RUNNING_BELOW_M`].
    running: f64,
}

/// The returns per cell of a grid, counted as the tiles are read: a dense tile is never held in
/// memory, only these counts.
pub struct CellCounts {
    grid: GridSpec,
    counts: Vec<Counts>,
}

impl CellCounts {
    pub fn new(grid: GridSpec) -> Self {
        Self {
            grid,
            counts: vec![Counts::default(); grid.width as usize * grid.height as usize],
        }
    }

    /// Counts `p` in its cell; a return outside the grid is left out.
    pub fn add(&mut self, p: VegetationPoint) {
        let grid = self.grid;
        let x = ((p.e - grid.west) / grid.pixel_size).floor();
        let y = ((grid.north - p.n) / grid.pixel_size).floor();
        if x < 0.0 || y < 0.0 || x >= f64::from(grid.width) || y >= f64::from(grid.height) {
            return;
        }
        let c = &mut self.counts[y as usize * grid.width as usize + x as usize];
        c.all += 1;
        if p.height_m < OPEN_BELOW_M || p.ground {
            c.low += 1;
        }
        if !p.ground && p.height_m > STRUCTURE_ABOVE_M {
            c.high += 1;
            c.high_single += usize::from(p.single);
        }
        if p.ground || p.height_m < GROUND_BELOW_M {
            c.ground += 1.0;
        } else if p.height_m < UNDERGROWTH_BELOW_M {
            c.undergrowth += 1.0;
        } else if p.height_m < RUNNING_BELOW_M {
            c.running += 1.0;
        }
    }

    /// Counts the returns of a tile ([`read_tile`]) outside `mask`.
    pub fn add_tile(
        &mut self,
        path: &std::path::Path,
        dtm: &Raster<f32>,
        mask: Option<&BuildingMask>,
        left_out: &[u8],
    ) -> Result<(), DeriveError> {
        read_tile(path, dtm, left_out, &mut |p| {
            if !mask.is_some_and(|m| m.contains(p.e, p.n)) {
                self.add(p);
            }
        })
    }

    /// The class of every cell; `None` where too few returns fell.
    pub fn classes(&self, thresholds: &Thresholds) -> Raster<Option<VegetationClass>> {
        Raster {
            grid: self.grid,
            data: self
                .counts
                .iter()
                .map(|c| cell_class(c, thresholds))
                .collect(),
        }
    }
}

/// The class of every cell of `grid`; `None` where too few returns fall.
pub fn classify(
    points: impl IntoIterator<Item = VegetationPoint>,
    grid: GridSpec,
) -> Raster<Option<VegetationClass>> {
    let mut counts = CellCounts::new(grid);
    for p in points {
        counts.add(p);
    }
    counts.classes(&Thresholds::default())
}

fn cell_class(c: &Counts, t: &Thresholds) -> Option<VegetationClass> {
    if c.all < MIN_RETURNS {
        return None;
    }
    // A roof, also one the buildings of the cadastre no longer have (the scan can be years
    // older): no vegetation.
    if c.high >= MIN_RETURNS && c.high_single as f64 >= STRUCTURE_SINGLE_SHARE * c.high as f64 {
        return None;
    }
    if c.low as f64 >= OPEN_SHARE * c.all as f64 {
        return Some(VegetationClass::Open);
    }
    // How much of what reaches the running layer it stops.
    let below = c.running + c.undergrowth + c.ground;
    let density = if below > 0.0 { c.running / below } else { 0.0 };
    let undergrowth = if c.undergrowth + c.ground > 0.0 {
        c.undergrowth / (c.undergrowth + c.ground)
    } else {
        0.0
    };
    Some(if density >= t.impassable {
        VegetationClass::Impassable
    } else if density >= t.walk {
        VegetationClass::Walk
    } else if density >= t.slow_running {
        VegetationClass::SlowRunning
    } else if undergrowth >= t.undergrowth_walk {
        VegetationClass::WalkGoodVisibility
    } else if undergrowth >= t.undergrowth_slow {
        VegetationClass::SlowRunningGoodVisibility
    } else {
        VegetationClass::Forest
    })
}

/// A cell that shares its class with at most one neighbour takes the class most of its 3 × 3
/// neighbourhood has: single cells and thin lines go, a block of four stays.
pub fn majority(classes: &Raster<Option<VegetationClass>>) -> Raster<Option<VegetationClass>> {
    let (w, h) = (classes.grid.width as i64, classes.grid.height as i64);
    let mut out = classes.clone();
    for y in 0..h {
        for x in 0..w {
            let own = classes.data[(y * w + x) as usize];
            let mut tally: Vec<(Option<VegetationClass>, usize)> = Vec::new();
            for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
                let (xx, yy) = (x + dx, y + dy);
                if xx < 0 || yy < 0 || xx >= w || yy >= h {
                    continue;
                }
                let class = classes.data[(yy * w + xx) as usize];
                match tally.iter_mut().find(|(c, _)| *c == class) {
                    Some(entry) => entry.1 += 1,
                    None => tally.push((class, 1)),
                }
            }
            let best = tally.iter().map(|(_, n)| *n).max().unwrap_or(0);
            let own_count = tally.iter().find(|(c, _)| *c == own).map_or(0, |(_, n)| *n);
            if own_count <= 2 && own_count < best {
                out.data[(y * w + x) as usize] = tally
                    .iter()
                    .filter(|(_, n)| *n == best)
                    .map(|(c, _)| *c)
                    .min()
                    .flatten();
            }
        }
    }
    out
}

/// The smallest area in ground m² on a map at `scale`: 1.5 mm × 1.5 mm, enlarged like the
/// symbols.
pub fn min_area_m2(scale: SymbolScale) -> f64 {
    MIN_AREA_MM2.square_metres(scale)
}

/// The areas of every class, after the majority filter, simplified, without patches and holes
/// smaller than 1.5 mm × 1.5 mm on paper.
pub fn vegetation_areas(
    classes: &Raster<Option<VegetationClass>>,
    scale: SymbolScale,
) -> Vec<(VegetationClass, geo_types::MultiPolygon<f64>)> {
    let smoothed = majority(classes);
    let min_area_m2 = min_area_m2(scale);
    VegetationClass::ALL
        .into_iter()
        .filter_map(|class| {
            let areas = outlines(&smoothed, class, min_area_m2);
            (!areas.0.is_empty()).then_some((class, areas))
        })
        .collect()
}

/// The areas as a GeoJSON FeatureCollection in the map's CRS, one feature per class with its
/// ISSprOM `code`.
pub fn vegetation_to_geojson(areas: &[(VegetationClass, geo_types::MultiPolygon<f64>)]) -> String {
    let ring = |r: &geo_types::LineString<f64>| r.0.iter().map(|c| [c.x, c.y]).collect::<Vec<_>>();
    let features: Vec<serde_json::Value> = areas
        .iter()
        .map(|(class, area)| {
            let polygons: Vec<Vec<Vec<[f64; 2]>>> = area
                .0
                .iter()
                .map(|p| {
                    std::iter::once(ring(p.exterior()))
                        .chain(p.interiors().iter().map(ring))
                        .collect()
                })
                .collect();
            serde_json::json!({
                "type": "Feature",
                "properties": { "code": class.code() },
                "geometry": { "type": "MultiPolygon", "coordinates": polygons }
            })
        })
        .collect();
    serde_json::json!({ "type": "FeatureCollection", "features": features }).to_string()
}

/// Reads the areas written by [`vegetation_to_geojson`].
pub fn vegetation_from_geojson(
    text: &str,
) -> Result<Vec<(VegetationClass, geo_types::MultiPolygon<f64>)>, String> {
    let collection: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let features = collection["features"].as_array().ok_or("no features")?;
    let ring = |r: &serde_json::Value| -> Result<geo_types::LineString<f64>, String> {
        r.as_array()
            .ok_or("a ring is no array")?
            .iter()
            .map(|c| match (c[0].as_f64(), c[1].as_f64()) {
                (Some(e), Some(n)) => Ok((e, n)),
                _ => Err("a coordinate is no pair of numbers".to_string()),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(geo_types::LineString::from)
    };
    features
        .iter()
        .map(|f| {
            let code = f["properties"]["code"].as_str().unwrap_or_default();
            let class = VegetationClass::from_code(code)
                .ok_or_else(|| format!("unknown vegetation code `{code}`"))?;
            let polygons = f["geometry"]["coordinates"]
                .as_array()
                .ok_or("no MultiPolygon")?
                .iter()
                .map(|p| {
                    let rings = p.as_array().ok_or("a polygon is no array")?;
                    let (outer, holes) = rings.split_first().ok_or("a polygon without rings")?;
                    Ok(geo_types::Polygon::new(
                        ring(outer)?,
                        holes.iter().map(ring).collect::<Result<_, String>>()?,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((class, geo_types::MultiPolygon(polygons)))
        })
        .collect()
}

/// The cells of `class` as polygons: the 0.5 contour of a 0/1 raster, on a grid
/// [`SMOOTH_SUBCELLS`] times finer and blurred, padded with empty cells so every ring closes; a
/// ring inside an odd number of others is a hole.
pub(crate) fn outlines(
    classes: &Raster<Option<VegetationClass>>,
    class: VegetationClass,
    min_area_m2: f64,
) -> geo_types::MultiPolygon<f64> {
    outlines_with_holes(classes, class, min_area_m2, min_area_m2)
}

/// [`outlines`] with a smallest hole of its own.
pub(crate) fn outlines_with_holes(
    classes: &Raster<Option<VegetationClass>>,
    class: VegetationClass,
    min_area_m2: f64,
    min_hole_m2: f64,
) -> geo_types::MultiPolygon<f64> {
    let grid = classes.grid;
    let k = SMOOTH_SUBCELLS;
    let fine = grid.pixel_size / f64::from(k);
    // Empty cells round the raster, as far as the blur reaches and one more.
    let pad = ((3.0 * SMOOTH_SIGMA_M / grid.pixel_size).ceil() as u32 + 1) * k;
    let padded = GridSpec {
        west: grid.west - f64::from(pad) * fine,
        north: grid.north + f64::from(pad) * fine,
        pixel_size: fine,
        width: grid.width * k + 2 * pad,
        height: grid.height * k + 2 * pad,
    };
    let mut indicator = Raster::filled(padded, 0.0f32);
    let mut any = false;
    for y in 0..grid.height {
        for x in 0..grid.width {
            if classes.get(x, y) == Some(class) {
                for dy in 0..k {
                    for dx in 0..k {
                        indicator.set(pad + x * k + dx, pad + y * k + dy, 1.0);
                    }
                }
                any = true;
            }
        }
    }
    if !any {
        return geo_types::MultiPolygon(Vec::new());
    }
    // Between 0.25 and 0.75, so that the contours at every 0.5 cross only the edge.
    let mut indicator = gaussian_smooth(&indicator, SMOOTH_SIGMA_M);
    for v in &mut indicator.data {
        *v = 0.25 + 0.5 * *v;
    }
    let rings: Vec<geo_types::Polygon<f64>> = contour_lines(&indicator, 0.5)
        .into_iter()
        .filter(|l| l.points.len() > 3 && l.points.first() == l.points.last())
        .map(|l| {
            let ring = geo_types::LineString::from(l.points).simplify(SIMPLIFY_M);
            geo_types::Polygon::new(ring, vec![])
        })
        .filter(|p| p.unsigned_area() >= min_area_m2.min(min_hole_m2))
        .collect();
    // Rings do not cross, so a ring lies inside another when one of its vertices does (an
    // interior point would not do: that of an outline can lie in its own hole).
    // The bounding boxes go first: most rings are far from each other.
    let vertex = |p: &geo_types::Polygon<f64>| geo_types::Point::from(p.exterior().0[0]);
    let boxes: Vec<Option<geo_types::Rect<f64>>> =
        rings.iter().map(|r| r.bounding_rect()).collect();
    let around = |j: usize, p: &geo_types::Point<f64>| {
        boxes[j].is_some_and(|b| {
            (b.min().x..=b.max().x).contains(&p.x()) && (b.min().y..=b.max().y).contains(&p.y())
        }) && rings[j].contains(p)
    };
    let depth = |i: usize| {
        let inside = vertex(&rings[i]);
        (0..rings.len())
            .filter(|&j| j != i && around(j, &inside))
            .count()
    };
    let depths: Vec<usize> = (0..rings.len()).map(depth).collect();
    let mut polygons: Vec<geo_types::Polygon<f64>> = Vec::new();
    for (i, ring) in rings.iter().enumerate() {
        if depths[i].is_multiple_of(2) && ring.unsigned_area() >= min_area_m2 {
            let holes = rings
                .iter()
                .enumerate()
                .filter(|(j, hole)| depths[*j] == depths[i] + 1 && around(i, &vertex(hole)))
                .filter(|(_, hole)| hole.unsigned_area() >= min_hole_m2)
                .map(|(_, hole)| hole.exterior().clone())
                .collect();
            polygons.push(geo_types::Polygon::new(ring.exterior().clone(), holes));
        }
    }
    geo_types::MultiPolygon(polygons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_kind::MapKind;

    fn grid(cells: u32) -> GridSpec {
        GridSpec {
            west: 0.0,
            north: f64::from(cells) * CELL_M,
            pixel_size: CELL_M,
            width: cells,
            height: cells,
        }
    }

    /// `per_cell` returns at the given heights, spread over the cell at `(x, y)`.
    fn cell_points(x: u32, y: u32, heights: &[f64], g: &GridSpec) -> Vec<VegetationPoint> {
        heights
            .iter()
            .enumerate()
            .map(|(i, &h)| VegetationPoint {
                e: g.west + (f64::from(x) + 0.1 + 0.8 * (i as f64 / heights.len() as f64)) * CELL_M,
                n: g.north - (f64::from(y) + 0.5) * CELL_M,
                height_m: h,
                ground: h == 0.0,
                single: false,
            })
            .collect()
    }

    fn class_of(heights: &[f64]) -> Option<VegetationClass> {
        let g = grid(1);
        classify(cell_points(0, 0, heights, &g), g).get(0, 0)
    }

    #[test]
    fn other_thresholds_turn_the_same_cell_into_another_class() {
        let g = grid(1);
        let mut counts = CellCounts::new(g);
        // Three of ten returns below 3 m lie in the running layer.
        for p in cell_points(
            0,
            0,
            &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.5, 1.5, 1.5],
            &g,
        ) {
            counts.add(p);
        }
        let class = |percent| counts.classes(&Thresholds::from_percent(percent)).get(0, 0);
        assert_eq!(
            counts.classes(&Thresholds::default()).get(0, 0),
            Some(VegetationClass::SlowRunning)
        );
        assert_eq!(
            class([10.0, 20.0, 30.0, 35.0, 56.0]),
            Some(VegetationClass::Impassable)
        );
        assert_eq!(
            class([10.0, 25.0, 40.0, 35.0, 56.0]),
            Some(VegetationClass::Walk)
        );
        assert_eq!(
            class([40.0, 50.0, 60.0, 35.0, 56.0]),
            Some(VegetationClass::Forest)
        );
    }

    #[test]
    fn a_lawn_is_open() {
        assert_eq!(class_of(&[0.0; 20]), Some(VegetationClass::Open));
        assert_eq!(
            class_of(&[0.1, 0.3, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]),
            Some(VegetationClass::Open)
        );
    }

    #[test]
    fn tall_trees_over_a_clear_floor_are_runnable_forest() {
        let mut heights = vec![18.0; 10];
        heights.extend([0.0; 10]);
        assert_eq!(class_of(&heights), Some(VegetationClass::Forest));
    }

    #[test]
    fn dense_bushes_are_impassable() {
        let mut heights = vec![1.2; 18];
        heights.extend([0.0; 2]);
        assert_eq!(class_of(&heights), Some(VegetationClass::Impassable));
    }

    #[test]
    fn the_green_shades_follow_the_density_below_3_m() {
        // Twenty returns below 3 m, a growing number of them between 0.8 and 3 m, under crowns.
        let class = |stopped: usize| {
            let mut heights = vec![2.0; stopped];
            heights.extend(vec![0.0; 20 - stopped]);
            heights.extend([15.0; 30]);
            class_of(&heights).unwrap()
        };
        assert_eq!(class(3), VegetationClass::Forest);
        assert_eq!(class(4), VegetationClass::SlowRunning);
        assert_eq!(class(6), VegetationClass::SlowRunning);
        assert_eq!(class(7), VegetationClass::Walk);
        assert_eq!(class(9), VegetationClass::Walk);
        assert_eq!(class(10), VegetationClass::Impassable);
    }

    /// The profiles of the Schmausenbuck, flown without leaves on 2021-12-20, in returns per
    /// hundred (ADR 0138).
    #[test]
    fn a_leafless_thicket_is_green_and_tall_forest_is_not() {
        // A thicket: 47 at the ground, 3 below 0.8 m, 18 at 0.8 to 1.8 m, 17 at 1.8 to 3 m and
        // 15 above. 35 of the 85 returns below 3 m are stopped at 0.8 to 3 m.
        let mut thicket = vec![0.0; 47];
        thicket.extend([0.5; 3]);
        thicket.extend([1.3; 18]);
        thicket.extend([2.4; 17]);
        thicket.extend([5.0; 15]);
        assert_eq!(class_of(&thicket), Some(VegetationClass::Walk));
        // Tall forest: 32 at the ground, 1 below 0.8 m, 3 at 0.8 to 3 m, 64 in the crowns.
        let mut tall = vec![0.0; 32];
        tall.extend([0.5; 1]);
        tall.extend([2.0; 3]);
        tall.extend([22.0; 64]);
        assert_eq!(class_of(&tall), Some(VegetationClass::Forest));
    }

    #[test]
    fn crowns_alone_make_no_green() {
        // A closed canopy lets a tenth of the returns to the ground and nothing grows below it.
        let mut heights = vec![20.0; 90];
        heights.extend([0.0; 10]);
        assert_eq!(class_of(&heights), Some(VegetationClass::Forest));
    }

    #[test]
    fn undergrowth_below_trees_is_407_or_409() {
        let class = |undergrowth: usize| {
            let mut heights = vec![0.5; undergrowth];
            heights.extend([0.0; 10]);
            heights.extend([16.0; 10]);
            class_of(&heights).unwrap()
        };
        assert_eq!(class(6), VegetationClass::SlowRunningGoodVisibility);
        assert_eq!(class(15), VegetationClass::WalkGoodVisibility);
    }

    #[test]
    fn read_tile_measures_above_the_dtm_and_skips_buildings() {
        use las::point::Classification;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tile.laz");
        let header = las::Builder::from((1, 4)).into_header().unwrap();
        let mut writer = las::Writer::from_path(&path, header).unwrap();
        for (x, z, classification, is_synthetic) in [
            (1.0, 30.0, Classification::Ground, false),
            (2.0, 31.5, Classification::MediumVegetation, false),
            (4.0, 45.0, Classification::Building, false),
            (20.0, 31.0, Classification::LowVegetation, false),
            // A filled-in ground point (NRW 26), a cellar point (24), a bridge (17).
            (3.0, 30.0, Classification::new(26).unwrap(), true),
            (5.0, 27.0, Classification::new(CELLAR_CLASS).unwrap(), false),
            (6.0, 36.0, Classification::BridgeDeck, false),
        ] {
            writer
                .write_point(las::Point {
                    x,
                    y: 5.0,
                    z,
                    classification,
                    is_synthetic,
                    ..Default::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        let dtm = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 10.0,
                pixel_size: 1.0,
                width: 10,
                height: 10,
            },
            30.0f32,
        );
        let mut points = Vec::new();
        read_tile(&path, &dtm, &[], &mut |p| points.push(p)).unwrap();
        assert_eq!(points.len(), 2, "{points:?}");
        assert!(points[0].ground && points[0].height_m == 0.0);
        assert!(!points[1].ground && (points[1].height_m - 1.5).abs() < 1e-6);
    }

    #[test]
    fn read_tile_leaves_out_the_classes_the_provider_names() {
        use las::point::Classification;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tile.laz");
        let header = las::Builder::from((1, 2)).into_header().unwrap();
        let mut writer = las::Writer::from_path(&path, header).unwrap();
        // Bavaria: an object point (20), a cellar exit (22) and a synthetic ground point (23).
        for (x, class) in [(1.0, 20), (2.0, 22), (3.0, 23)] {
            writer
                .write_point(las::Point {
                    x,
                    y: 5.0,
                    z: 33.0,
                    classification: Classification::new(class).unwrap(),
                    ..Default::default()
                })
                .unwrap();
        }
        writer.close().unwrap();
        let dtm = Raster::filled(
            GridSpec {
                west: 0.0,
                north: 10.0,
                pixel_size: 1.0,
                width: 10,
                height: 10,
            },
            30.0f32,
        );
        let read = |left_out: &[u8]| {
            let mut points = Vec::new();
            read_tile(&path, &dtm, left_out, &mut |p| points.push(p)).unwrap();
            points
        };
        assert_eq!(read(&[]).len(), 3);
        let kept = read(&[22, 23]);
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(kept[0].e, 1.0);
    }

    #[test]
    fn counting_a_tile_gives_the_classes_of_its_points() {
        use las::point::Classification;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tile.laz");
        let header = las::Builder::from((1, 2)).into_header().unwrap();
        let mut writer = las::Writer::from_path(&path, header).unwrap();
        // Cell (0, 0): a lawn; cell (1, 0): dense bushes.
        for i in 0..20 {
            let x = 0.1 + 0.1 * f64::from(i);
            for (e, z, classification) in [
                (x, 30.0, Classification::Ground),
                (CELL_M + x, 31.2, Classification::MediumVegetation),
            ] {
                writer
                    .write_point(las::Point {
                        x: e,
                        y: 1.5,
                        z,
                        classification,
                        ..Default::default()
                    })
                    .unwrap();
            }
        }
        writer.close().unwrap();
        let g = GridSpec {
            west: 0.0,
            north: CELL_M,
            pixel_size: CELL_M,
            width: 2,
            height: 1,
        };
        let dtm = Raster::filled(g, 30.0f32);
        let mut counts = CellCounts::new(g);
        counts.add_tile(&path, &dtm, None, &[]).unwrap();
        let classes = counts.classes(&Thresholds::default());
        assert_eq!(classes.get(0, 0), Some(VegetationClass::Open));
        assert_eq!(classes.get(1, 0), Some(VegetationClass::Impassable));
        let mut points = Vec::new();
        read_tile(&path, &dtm, &[], &mut |p| points.push(p)).unwrap();
        assert_eq!(classify(points, g).data, classes.data);
        // A tile beside the area gives nothing (and is not read).
        let beside = Raster::filled(GridSpec { west: 1000.0, ..g }, 30.0f32);
        let mut none = 0;
        read_tile(&path, &beside, &[], &mut |_| none += 1).unwrap();
        assert_eq!(none, 0);
        // A building just east of the bushes takes them out: within a metre of it, a return is a
        // wall or an eave.
        let building = geo_types::Polygon::new(
            geo_types::LineString::from(vec![
                (2.0 * CELL_M + 0.5, 0.0),
                (2.0 * CELL_M + 5.0, 0.0),
                (2.0 * CELL_M + 5.0, CELL_M),
                (2.0 * CELL_M + 0.5, CELL_M),
                (2.0 * CELL_M + 0.5, 0.0),
            ]),
            vec![],
        );
        let bbox = BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 2.0 * CELL_M,
            max_n: CELL_M,
        };
        let mask = BuildingMask::new(&[building], &bbox);
        assert!(mask.contains(2.0 * CELL_M - 0.2, 1.5) && !mask.contains(CELL_M + 0.5, 1.5));
        let mut counts = CellCounts::new(g);
        counts.add_tile(&path, &dtm, Some(&mask), &[]).unwrap();
        let classes = counts.classes(&Thresholds::default());
        assert_eq!(classes.get(0, 0), Some(VegetationClass::Open));
        assert_eq!(
            classes.get(1, 0),
            Some(VegetationClass::Impassable),
            "the west part of the cell is still counted"
        );
    }

    #[test]
    fn the_geojson_has_one_feature_per_class_with_its_holes() {
        let square = |w: f64, s: f64, side: f64| {
            geo_types::LineString::from(vec![
                (w, s),
                (w + side, s),
                (w + side, s + side),
                (w, s + side),
                (w, s),
            ])
        };
        let thicket = geo_types::MultiPolygon(vec![geo_types::Polygon::new(
            square(0.0, 0.0, 30.0),
            vec![square(10.0, 10.0, 6.0)],
        )]);
        let lawn = geo_types::MultiPolygon(vec![geo_types::Polygon::new(
            square(40.0, 0.0, 9.0),
            vec![],
        )]);
        let text = vegetation_to_geojson(&[
            (VegetationClass::Impassable, thicket),
            (VegetationClass::Open, lawn),
        ]);
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let features = json["features"].as_array().unwrap();
        assert_eq!(features.len(), 2);
        assert_eq!(features[0]["properties"]["code"], "410");
        assert_eq!(features[1]["properties"]["code"], "401");
        let polygon = &features[0]["geometry"]["coordinates"][0];
        assert_eq!(features[0]["geometry"]["type"], "MultiPolygon");
        assert_eq!(polygon.as_array().unwrap().len(), 2, "outline and hole");
        assert_eq!(polygon[1][0], serde_json::json!([10.0, 10.0]));
        let back = vegetation_from_geojson(&text).unwrap();
        assert_eq!(back.len(), 2);
        assert_eq!(back[0].0, VegetationClass::Impassable);
        assert_eq!(back[0].1.0[0].interiors().len(), 1);
        assert!(
            vegetation_from_geojson(r#"{"features":[{"properties":{"code":"999"}}]}"#).is_err()
        );
    }

    #[test]
    fn a_roof_is_no_vegetation_but_a_crown_is() {
        let g = grid(2);
        let mut points = Vec::new();
        for (x, single) in [(0, true), (1, false)] {
            let mut cell = cell_points(x, 0, &[7.0; 12], &g);
            cell.extend(cell_points(x, 0, &[0.0; 4], &g));
            for p in &mut cell {
                p.single = single && !p.ground;
            }
            points.extend(cell);
        }
        let classes = classify(points, g);
        assert_eq!(classes.get(0, 0), None, "a roof");
        assert_eq!(classes.get(1, 0), Some(VegetationClass::Forest), "a crown");
    }

    #[test]
    fn a_cell_with_few_returns_says_nothing() {
        assert_eq!(class_of(&[0.0, 0.0, 12.0]), None);
    }

    #[test]
    fn majority_removes_a_single_cell() {
        let g = grid(5);
        let mut classes = Raster::filled(g, Some(VegetationClass::Forest));
        classes.set(2, 2, Some(VegetationClass::Impassable));
        assert!(
            majority(&classes)
                .data
                .iter()
                .all(|c| *c == Some(VegetationClass::Forest))
        );
    }

    #[test]
    fn a_thicket_becomes_one_area_with_its_hole() {
        // 1:4000: the smallest area is 36 m², four cells.
        let g = grid(20);
        let mut classes = Raster::filled(g, Some(VegetationClass::Forest));
        for y in 4..16 {
            for x in 4..16 {
                classes.set(x, y, Some(VegetationClass::Impassable));
            }
        }
        for y in 8..12 {
            for x in 8..12 {
                classes.set(x, y, Some(VegetationClass::Open));
            }
        }
        let areas = vegetation_areas(&classes, SymbolScale::new(MapKind::Sprint, 4000));
        let thicket = &areas
            .iter()
            .find(|(c, _)| *c == VegetationClass::Impassable)
            .unwrap()
            .1;
        assert_eq!(thicket.0.len(), 1, "{thicket:?}");
        assert_eq!(thicket.0[0].interiors().len(), 1, "{thicket:?}");
        // 36 m × 36 m minus the 12 m × 12 m clearing, give or take the corners the smoothing
        // rounds (ADR 0136).
        let area = thicket.unsigned_area();
        assert!((area - (1296.0 - 144.0)).abs() < 120.0, "{area}");
        let open = &areas
            .iter()
            .find(|(c, _)| *c == VegetationClass::Open)
            .unwrap()
            .1;
        assert_eq!(open.0.len(), 1);
    }

    #[test]
    fn the_smallest_area_grows_with_the_symbols() {
        // 1.5 mm × 1.5 mm of the norm: 36 m² at 1:4000; on the school map (125 %, 1:1000)
        // 1.875 m square; on a forest map at 1:10000 (150 %) 22.5 m square.
        assert_eq!(min_area_m2(SymbolScale::new(MapKind::Sprint, 4000)), 36.0);
        assert_eq!(
            min_area_m2(SymbolScale::new(MapKind::Schoolyard, 1000)),
            1.875 * 1.875
        );
        assert_eq!(
            min_area_m2(SymbolScale::new(MapKind::Forest, 10000)),
            22.5 * 22.5
        );
    }

    #[test]
    fn a_stepped_edge_is_traced_nearly_straight() {
        // Thicket west of x = 10 or 11 cells, alternating row by row: on the cells the edge
        // steps 3 m back and forth every 3 m; traced on the blurred raster it runs straight.
        let g = grid(30);
        let mut classes = Raster::filled(g, Some(VegetationClass::Forest));
        for y in 0..30 {
            for x in 0..(10 + y % 2) {
                classes.set(x, y, Some(VegetationClass::Impassable));
            }
        }
        let areas = vegetation_areas(&classes, SymbolScale::new(MapKind::Sprint, 4000));
        let thicket = &areas
            .iter()
            .find(|(c, _)| *c == VegetationClass::Impassable)
            .unwrap()
            .1;
        // The edge in the middle rows, away from the ends of the strip, every half metre.
        let east: Vec<f64> = thicket.0[0]
            .exterior()
            .lines()
            .flat_map(|l| {
                (0..=20).map(move |i| {
                    let t = f64::from(i) / 20.0;
                    (l.start.x + l.dx() * t, l.start.y + l.dy() * t)
                })
            })
            .filter(|&(x, y)| y > 20.0 && y < 70.0 && x > 15.0)
            .map(|(x, _)| x)
            .collect();
        assert!(!east.is_empty());
        let (lo, hi) = east
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
        assert!(hi - lo < 1.0, "the edge wanders from {lo} to {hi}");
        assert!(
            (31.0..=32.5).contains(&lo),
            "halfway between 30 m and 33 m: {lo}"
        );
    }

    #[test]
    fn patches_below_the_minimum_area_are_left_out() {
        let g = grid(10);
        let mut classes = Raster::filled(g, Some(VegetationClass::Forest));
        // Two cells, 18 m²: after the majority filter nothing is left anyway, and on a
        // schoolyard map (1:1000, 2.25 m²) a block of four stays.
        classes.set(5, 5, Some(VegetationClass::Walk));
        classes.set(5, 6, Some(VegetationClass::Walk));
        assert!(
            vegetation_areas(&classes, SymbolScale::new(MapKind::Sprint, 4000))
                .iter()
                .all(|(c, _)| *c != VegetationClass::Walk)
        );
        for (x, y) in [(5, 5), (6, 5), (5, 6), (6, 6)] {
            classes.set(x, y, Some(VegetationClass::Walk));
        }
        assert!(
            vegetation_areas(
                &classes,
                SymbolScale::drawn_with(&crate::omap::SymbolSet::issprom_2019(), 1000)
            )
            .iter()
            .any(|(c, _)| *c == VegetationClass::Walk)
        );
    }
}
