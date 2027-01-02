// SPDX-License-Identifier: AGPL-3.0-or-later

//! Where a map area lies among the regions: which adapters it touches, whose rasters it uses,
//! which tiles of a grid a provider publishes. All boxes and points are in EPSG:25833, where
//! the boundaries are. The functions go through the adapters in the order of the registry, so
//! ties break the same way every time.

use freemapper_georef::crs::{self, BoundingBox};
use freemapper_georef::tiles::{self, TileId};
use geo::{Contains, Intersects};
use geo_types::{MultiPolygon, Point, Polygon, Rect, coord};

use crate::adapter::RegionAdapter;
use crate::registry::Registry;

/// A check frame: the grid in which the boundaries of regions and the boxes that ask about them
/// are held. A part of the world has one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// ETRS89 / UTM zone 33N (EPSG:25833): Europe.
    Utm33,
    /// NZGD2000 / New Zealand Transverse Mercator (EPSG:2193): New Zealand.
    Nztm2000,
}

impl Frame {
    pub fn crs(self) -> crs::Crs {
        match self {
            Self::Utm33 => crs::Crs::Utm33,
            Self::Nztm2000 => crs::Crs::Nztm2000,
        }
    }

    /// The frame of the part of the world `position` lies in. The window of New Zealand leaves
    /// out the Chatham Islands, beyond 180°.
    pub fn of(position: crs::LatLon) -> Self {
        if (160.0..=180.0).contains(&position.lon) && (-55.0..=-25.0).contains(&position.lat) {
            Self::Nztm2000
        } else {
            Self::Utm33
        }
    }
}

/// A box in a check [`Frame`]. A box in the CRS of a map is a plain [`BoundingBox`], so the two
/// cannot be mistaken for each other:
///
/// ```compile_fail
/// use freemapper_adapter_api::geometry::{RegionBox, point_box};
/// fn regions(_: &RegionBox) {}
/// regions(&point_box(0.0, 0.0));
/// ```
///
/// ```
/// use freemapper_adapter_api::geometry::{RegionBox, point_box};
/// fn regions(_: &RegionBox) {}
/// regions(&RegionBox::utm33(point_box(0.0, 0.0)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegionBox {
    bbox: BoundingBox,
    frame: Frame,
}

impl RegionBox {
    /// Takes a box whose numbers already are in `frame`.
    pub fn new(bbox: BoundingBox, frame: Frame) -> Self {
        Self { bbox, frame }
    }

    /// Takes a box whose numbers already are in EPSG:25833.
    pub fn utm33(bbox: BoundingBox) -> Self {
        Self::new(bbox, Frame::Utm33)
    }

    pub fn frame(&self) -> Frame {
        self.frame
    }

    /// The numbers, for arithmetic and requests in the CRS of [`Self::frame`].
    pub fn get(&self) -> BoundingBox {
        self.bbox
    }

    /// The box grown by `metres` on every side.
    pub fn buffered(&self, metres: f64) -> Self {
        Self::new(self.bbox.buffered(metres), self.frame)
    }
}

/// The outline of a region: its boundary in EPSG:25833 and the box around it. Every adapter has
/// one; a crate of adapters can ask the questions below of an outline it holds itself.
pub trait Outline {
    /// The boundary in EPSG:25833.
    fn boundary(&self) -> &MultiPolygon<f64>;

    /// The box around the boundary.
    fn bounds(&self) -> BoundingBox;

    /// The check frame the boundary is held in.
    fn frame(&self) -> Frame {
        Frame::Utm33
    }
}

impl Outline for dyn RegionAdapter + '_ {
    fn boundary(&self) -> &MultiPolygon<f64> {
        RegionAdapter::boundary(self)
    }

    fn bounds(&self) -> BoundingBox {
        RegionAdapter::bounds(self)
    }

    fn frame(&self) -> Frame {
        RegionAdapter::frame(self)
    }
}

/// The area is widened by this much before testing, so the 25 m simplification never drops
/// buildings right at the border.
pub const MARGIN_M: f64 = 100.0;

/// Whether `bbox` can meet the boundary of `adapter` at all: the two boxes overlap. Asked
/// before the boundary itself, which has tens of thousands of points; it never changes an
/// answer, since what lies outside the box of a boundary cannot touch it.
pub fn near_bounds<O: Outline + ?Sized>(adapter: &O, bbox: &RegionBox) -> bool {
    // Numbers of two frames are never compared: this is the gate for all questions about a box.
    if adapter.frame() != bbox.frame() {
        return false;
    }
    let bounds = adapter.bounds();
    bounds.min_e <= bbox.get().max_e
        && bbox.get().min_e <= bounds.max_e
        && bounds.min_n <= bbox.get().max_n
        && bbox.get().min_n <= bounds.max_n
}

/// A box that is one point.
pub fn point_box(easting: f64, northing: f64) -> BoundingBox {
    BoundingBox {
        min_e: easting,
        min_n: northing,
        max_e: easting,
        max_n: northing,
    }
}

/// The adapters of `registry` whose ALKIS data covers `bbox` (EPSG:25833), in registry order.
pub fn regions_for_in<'a>(registry: &'a Registry, bbox: &RegionBox) -> Vec<&'a dyn RegionAdapter> {
    registry
        .adapters()
        .filter(|adapter| touches_region_in(*adapter, bbox))
        .collect()
}

/// Whether `boundary` (EPSG:25833) lies within [`MARGIN_M`] of `bbox`: the rule by which an area
/// needs a region, and an OSM extract.
pub fn within_margin(boundary: &MultiPolygon<f64>, bbox: &RegionBox) -> bool {
    boundary.intersects(&rectangle(&bbox.get().buffered(MARGIN_M)))
}

/// Whether the boundary of `adapter` lies within [`MARGIN_M`] of `bbox` (EPSG:25833):
/// [`regions_for_in`] for one adapter.
pub fn touches_region_in<O: Outline + ?Sized>(adapter: &O, bbox: &RegionBox) -> bool {
    near_bounds(adapter, &bbox.buffered(MARGIN_M)) && within_margin(adapter.boundary(), bbox)
}

/// Whether the point (in `frame`) lies inside the boundary of `adapter` itself (no margin).
pub fn contains_point_in<O: Outline + ?Sized>(
    adapter: &O,
    frame: Frame,
    easting: f64,
    northing: f64,
) -> bool {
    near_bounds(
        adapter,
        &RegionBox::new(point_box(easting, northing), frame),
    ) && adapter.boundary().contains(&Point::new(easting, northing))
}

/// Whether the centre of the 1 km zone-32 tile (EPSG:25832) lies in or near the region of
/// `adapter`, so its provider must have the tile.
pub fn tile_centre_near<O: Outline + ?Sized>(adapter: &O, tile: TileId) -> bool {
    let centre = crs::ProjectedPoint {
        easting: f64::from(tile.east_km) * 1000.0 + 500.0,
        northing: f64::from(tile.north_km) * 1000.0 + 500.0,
    };
    crs::Crs::Utm33
        .reproject(crs::Crs::Utm32, centre)
        .is_some_and(|p| {
            touches_region_in(adapter, &RegionBox::utm33(point_box(p.easting, p.northing)))
        })
}

/// Whether the 1 km zone-32 tile (EPSG:25832) touches the region of `adapter` at all: every
/// tile that can exist for it (a provider delivers whole or clipped tiles for each square that
/// intersects).
pub fn tile_touches_in<O: Outline + ?Sized>(adapter: &O, tile: TileId) -> bool {
    let corner = |de: u32, dn: u32| {
        crs::Crs::Utm33.reproject(
            crs::Crs::Utm32,
            crs::ProjectedPoint {
                easting: f64::from(tile.east_km + de) * 1000.0,
                northing: f64::from(tile.north_km + dn) * 1000.0,
            },
        )
    };
    let corners = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
    let Some(corners) = corners.into_iter().collect::<Option<Vec<_>>>() else {
        return false;
    };
    let around = corners.iter().fold(
        BoundingBox {
            min_e: f64::INFINITY,
            min_n: f64::INFINITY,
            max_e: f64::NEG_INFINITY,
            max_n: f64::NEG_INFINITY,
        },
        |b, p| BoundingBox {
            min_e: b.min_e.min(p.easting),
            min_n: b.min_n.min(p.northing),
            max_e: b.max_e.max(p.easting),
            max_n: b.max_n.max(p.northing),
        },
    );
    if !near_bounds(adapter, &RegionBox::utm33(around)) {
        return false;
    }
    let ring: Vec<_> = corners
        .iter()
        .map(|p| coord! { x: p.easting, y: p.northing })
        .collect();
    let square = Polygon::new(geo::LineString::new(ring), Vec::new());
    adapter.boundary().intersects(&square)
}

/// The adapter of `registry` whose rasters a map of `bbox` uses: the first that contains its
/// centre.
pub fn raster_region_in<'a>(
    registry: &'a Registry,
    bbox: &RegionBox,
) -> Option<&'a dyn RegionAdapter> {
    let (e, n) = (
        (bbox.get().min_e + bbox.get().max_e) / 2.0,
        (bbox.get().min_n + bbox.get().max_n) / 2.0,
    );
    if !e.is_finite() || !n.is_finite() {
        return None;
    }
    registry
        .adapters()
        .find(|adapter| contains_point_in(*adapter, bbox.frame(), e, n))
        // The boundaries are simplified separately, so a few metres along a border belong to no
        // region: take a region within the margin.
        .or_else(|| {
            regions_for_in(registry, &RegionBox::new(point_box(e, n), bbox.frame()))
                .into_iter()
                .next()
        })
}

/// The CRS of a map of `bbox`: that its raster region asks for at the centre of the
/// area ([`RegionAdapter::crs_for`]), that of the frame for an area no region holds.
pub fn map_crs_in(registry: &Registry, bbox: &RegionBox) -> crs::Crs {
    let centre = crs::ProjectedPoint {
        easting: (bbox.get().min_e + bbox.get().max_e) / 2.0,
        northing: (bbox.get().min_n + bbox.get().max_n) / 2.0,
    };
    let frame = bbox.frame().crs();
    let (Some(adapter), Some(position)) = (raster_region_in(registry, bbox), frame.inverse(centre))
    else {
        return frame;
    };
    adapter.crs_for(position)
}

/// The tiles of a `km` grid over `bbox` that touch a region of `registry` whose provider is
/// `provider`; providers publish only those.
pub fn provider_tiles_in(
    registry: &Registry,
    bbox: &RegionBox,
    provider: &str,
    km: u32,
) -> Vec<TileId> {
    let regions: Vec<&dyn RegionAdapter> = registry
        .adapters()
        .filter(|adapter| adapter.info().provider.as_str() == provider)
        .collect();
    tiles_touching(&regions, bbox, km)
}

/// The tiles of a `km` grid over `bbox` that touch one of `outlines`.
pub fn tiles_touching<O: Outline + ?Sized>(
    outlines: &[&O],
    bbox: &RegionBox,
    km: u32,
) -> Vec<TileId> {
    tiles::tiles_covering_grid(&bbox.get(), km)
        .into_iter()
        .filter(|tile| {
            let bounds = tile.bounds_km(km);
            let rect = rectangle(&bounds);
            outlines.iter().any(|outline| {
                near_bounds(*outline, &RegionBox::new(bounds, bbox.frame()))
                    && outline.boundary().intersects(&rect)
            })
        })
        .collect()
}

/// How far a point must lie from every supported region to count as outside them all. The
/// boundaries are simplified separately (up to 25 m each), so a shared border can leave a gap of
/// up to about 50 m between two states.
const UNCOVERED_M: f64 = 50.0;
/// The spacing of the points [`reaches_beyond_coverage`] tests, half of `UNCOVERED_M`.
const COVERAGE_STEP_M: f64 = 25.0;

/// Whether part of `bbox` (EPSG:25833) lies outside every region of `registry`: a point of it
/// more than `UNCOVERED_M` from all their boundaries, e.g. in Thuringia or another state that
/// is no region yet, abroad or at sea.
pub fn reaches_beyond_coverage_in(registry: &Registry, bbox: &RegionBox) -> bool {
    uncovered_point_in(registry, bbox, |_| true)
}

/// [`reaches_beyond_coverage_in`] for the ground of a map (EPSG:25833) that is no box there: a
/// map in another zone is turned against zone 33, and the box around it holds corners the map
/// does not cover (up to 570 m beside a map of 3900 m in Porto).
pub fn ground_reaches_beyond_coverage_in(
    registry: &Registry,
    ground: &Polygon<f64>,
    frame: Frame,
) -> bool {
    bounds_of(ground)
        .map(|bounds| RegionBox::new(bounds, frame))
        .is_some_and(|bbox| uncovered_point_in(registry, &bbox, |point| ground.intersects(point)))
}

/// The box around `ground`; `None` for a polygon without points.
fn bounds_of(ground: &Polygon<f64>) -> Option<BoundingBox> {
    use geo::BoundingRect as _;
    ground.bounding_rect().map(|rect| BoundingBox {
        min_e: rect.min().x,
        min_n: rect.min().y,
        max_e: rect.max().x,
        max_n: rect.max().y,
    })
}

/// Whether a point of the grid over `bbox` that `counts` lies more than `UNCOVERED_M` from
/// every region of `registry`.
fn uncovered_point_in(
    registry: &Registry,
    bbox: &RegionBox,
    counts: impl Fn(&Point<f64>) -> bool,
) -> bool {
    use geo::{BooleanOps as _, Distance as _, Euclidean};
    // Every boundary part within UNCOVERED_M of a point of `bbox` lies in this rectangle.
    let grown = bbox.buffered(UNCOVERED_M);
    let near = rectangle(&grown.get());
    let parts: Vec<MultiPolygon<f64>> = registry
        .adapters()
        .filter(|adapter| near_bounds(*adapter, &grown) && adapter.boundary().intersects(&near))
        .map(|adapter| adapter.boundary().intersection(&near))
        .collect();
    let steps = |min: f64, max: f64| {
        let n = ((max - min) / COVERAGE_STEP_M).ceil().max(1.0) as u32;
        (0..=n).map(move |i| (min + f64::from(i) * COVERAGE_STEP_M).min(max))
    };
    steps(bbox.get().min_e, bbox.get().max_e).any(|e| {
        steps(bbox.get().min_n, bbox.get().max_n).any(|n| {
            let point = Point::new(e, n);
            counts(&point)
                && !parts.iter().any(|part| part.contains(&point))
                && parts
                    .iter()
                    .all(|part| Euclidean.distance(&point, part) > UNCOVERED_M)
        })
    })
}

/// Whether `bbox` itself (without the fetch margin) overlaps the boundary of `adapter`.
pub fn overlaps_in<O: Outline + ?Sized>(adapter: &O, bbox: &RegionBox) -> bool {
    near_bounds(adapter, bbox) && adapter.boundary().intersects(&rectangle(&bbox.get()))
}

/// [`overlaps_in`] for the ground of a map (EPSG:25833) that is no box there.
pub fn ground_overlaps_in<O: Outline + ?Sized>(
    adapter: &O,
    ground: &Polygon<f64>,
    frame: Frame,
) -> bool {
    bounds_of(ground)
        .map(|bounds| RegionBox::new(bounds, frame))
        .is_some_and(|bbox| near_bounds(adapter, &bbox))
        && adapter.boundary().intersects(ground)
}

pub fn rectangle(bbox: &BoundingBox) -> Polygon<f64> {
    Rect::new(
        coord! { x: bbox.min_e, y: bbox.min_n },
        coord! { x: bbox.max_e, y: bbox.max_n },
    )
    .to_polygon()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::RegionBox;

    #[test]
    fn a_region_box_keeps_its_frame() {
        let bbox = RegionBox::utm33(point_box(1.0, 2.0)).buffered(5.0);
        assert_eq!(bbox.frame(), Frame::Utm33);
        assert_eq!(Frame::Utm33.crs(), crs::Crs::Utm33);
    }

    #[test]
    fn a_position_picks_its_frame() {
        let frame = |lon, lat| Frame::of(crs::LatLon { lat, lon });
        // Wellington, Invercargill and the corners of the window.
        for (lon, lat) in [
            (174.78, -41.29),
            (168.35, -46.41),
            (160.0, -55.0),
            (180.0, -25.0),
        ] {
            assert_eq!(frame(lon, lat), Frame::Nztm2000, "{lon} {lat}");
        }
        // Berlin, Las Palmas, Sydney and Fiji.
        for (lon, lat) in [(13.4, 52.5), (-15.4, 28.1), (151.2, -33.9), (178.4, -18.1)] {
            assert_eq!(frame(lon, lat), Frame::Utm33, "{lon} {lat}");
        }
    }

    #[test]
    fn a_box_never_meets_a_region_of_another_frame() {
        let square = MultiPolygon::new(vec![rectangle(&BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 1000.0,
            max_n: 1000.0,
        })]);
        for (own, other) in [
            (Frame::Utm33, Frame::Nztm2000),
            (Frame::Nztm2000, Frame::Utm33),
        ] {
            let mut registry = Registry::new();
            let stub = crate::testing::StubRegion::new("stub", own.crs(), square.clone(), false)
                .in_frame(own);
            registry.add(std::sync::Arc::new(stub)).unwrap();
            let adapter = registry.get("stub").unwrap();
            for (frame, here) in [(own, true), (other, false)] {
                let bbox = RegionBox::new(point_box(500.0, 500.0), frame);
                assert_eq!(touches_region_in(adapter, &bbox), here);
                assert_eq!(overlaps_in(adapter, &bbox), here);
                assert_eq!(contains_point_in(adapter, frame, 500.0, 500.0), here);
                assert_eq!(regions_for_in(&registry, &bbox).len(), usize::from(here));
                assert_eq!(raster_region_in(&registry, &bbox).is_some(), here);
            }
        }
    }

    // The map of a region whose maps take the zone of their centre: one zone for the whole area,
    // also where the area straddles the zone border (18° E).
    fn poland_like() -> Registry {
        let mut registry = Registry::new();
        let boundary = MultiPolygon::new(vec![rectangle(&BoundingBox {
            min_e: 600_000.0,
            min_n: 5_650_000.0,
            max_e: 800_000.0,
            max_n: 5_900_000.0,
        })]);
        let stub = crate::testing::StubRegion::new("stub", crs::Crs::Utm33, boundary, true);
        registry.add(std::sync::Arc::new(stub)).unwrap();
        registry
    }

    /// A square of `side` metres around a point, turned by `degrees` against the grid: the
    /// ground of a map whose own zone is turned against zone 33.
    fn turned_square(east: f64, north: f64, side: f64, degrees: f64) -> Polygon<f64> {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let half = side / 2.0;
        let corner = |x: f64, y: f64| {
            coord! { x: east + (x * cos - y * sin) * half, y: north + (x * sin + y * cos) * half }
        };
        Polygon::new(
            vec![
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
                corner(-1.0, -1.0),
            ]
            .into(),
            Vec::new(),
        )
    }

    /// A map 300 m from the edge of its region, in a zone turned by 15° against zone 33: its
    /// ground stays inside, the box around it in zone 33 reaches 250 m past the edge. The ground
    /// decides, so the map is not refused for a strip it does not cover.
    #[test]
    fn the_ground_of_a_map_decides_whether_it_leaves_the_coverage_not_the_box_around_it() {
        let registry = poland_like();
        // The east edge of the region is at 800 000; the far corner of the square is 300 m
        // short of it.
        let reach = 2000.0 * (15f64.to_radians().cos() + 15f64.to_radians().sin());
        let ground = turned_square(800_000.0 - 300.0 - reach, 5_700_000.0, 4000.0, 15.0);
        let around = bounds_of(&ground).unwrap();
        assert!((around.max_e - 799_700.0).abs() < 1.0, "{around:?}");
        assert!(!ground_reaches_beyond_coverage_in(
            &registry,
            &ground,
            Frame::Utm33
        ));
        // The same square not turned, as wide as the box around the turned one, has its corner
        // region outside when it is moved by what the turning gained.
        let moved = turned_square(800_000.0 + 300.0 - reach, 5_700_000.0, 4000.0, 15.0);
        assert!(ground_reaches_beyond_coverage_in(
            &registry,
            &moved,
            Frame::Utm33
        ));
        // The box of a rectangle is the rectangle: both questions agree.
        for bbox in [around, bounds_of(&moved).unwrap()] {
            assert_eq!(
                ground_reaches_beyond_coverage_in(&registry, &rectangle(&bbox), Frame::Utm33),
                reaches_beyond_coverage_in(&registry, &RegionBox::utm33(bbox)),
                "{bbox:?}"
            );
        }
    }

    /// The same for the ground of a neighbour: a corner of the box around a turned map lies on
    /// it, the map does not.
    #[test]
    fn the_ground_of_a_map_decides_whether_it_lies_on_a_neighbour() {
        let registry = poland_like();
        let adapter = registry.adapters().next().unwrap();
        // A map west of the region, turned by 15°, whose nearest corner is 300 m from its edge
        // at 600 000. The corner of the box around it is not the corner of the map.
        let reach = 2000.0 * (15f64.to_radians().cos() + 15f64.to_radians().sin());
        let ground = turned_square(600_000.0 - 300.0 - reach, 5_651_000.0 - reach, 4000.0, 15.0);
        let around = bounds_of(&ground).unwrap();
        assert!(!ground_overlaps_in(adapter, &ground, Frame::Utm33));
        let wider = around.buffered(400.0);
        assert!(overlaps_in(adapter, &RegionBox::utm33(wider)));
        // A map that does lie on it is found, and a rectangle answers as its box does.
        let on_it = turned_square(600_000.0 + 300.0 - reach, 5_700_000.0, 4000.0, 15.0);
        assert!(ground_overlaps_in(adapter, &on_it, Frame::Utm33));
        assert!(ground_overlaps_in(
            adapter,
            &rectangle(&wider),
            Frame::Utm33
        ));
        assert!(!ground_overlaps_in(
            adapter,
            &rectangle(&around),
            Frame::Utm33
        ));
    }

    fn area_around(lat: f64, lon: f64, half_deg: f64) -> BoundingBox {
        let a = crs::Crs::Utm33.forward(crs::LatLon {
            lat: lat - 0.1,
            lon: lon - half_deg,
        });
        let b = crs::Crs::Utm33.forward(crs::LatLon {
            lat: lat + 0.1,
            lon: lon + half_deg,
        });
        BoundingBox {
            min_e: a.easting,
            min_n: a.northing,
            max_e: b.easting,
            max_n: b.northing,
        }
    }

    #[test]
    fn map_crs_takes_the_zone_of_the_centre() {
        let registry = poland_like();
        assert_eq!(
            map_crs_in(&registry, &RegionBox::utm33(area_around(52.0, 17.9, 0.02))),
            crs::Crs::Utm33
        );
        assert_eq!(
            map_crs_in(&registry, &RegionBox::utm33(area_around(52.0, 18.1, 0.02))),
            crs::Crs::Utm34
        );
    }

    #[test]
    fn straddling_area_has_one_zone_of_its_centre() {
        let registry = poland_like();
        // Its edges lie at 17.8° and 18.3° E, its centre at 18.05° E.
        assert_eq!(
            map_crs_in(&registry, &RegionBox::utm33(area_around(52.0, 18.05, 0.25))),
            crs::Crs::Utm34
        );
        assert_eq!(
            map_crs_in(&registry, &RegionBox::utm33(area_around(52.0, 17.95, 0.25))),
            crs::Crs::Utm33
        );
    }

    #[test]
    fn outside_every_region_map_crs_is_zone_33() {
        let registry = poland_like();
        assert_eq!(
            map_crs_in(&registry, &RegionBox::utm33(area_around(48.0, 10.0, 0.02))),
            crs::Crs::Utm33
        );
    }
}
