// SPDX-License-Identifier: AGPL-3.0-or-later

//! The outlines of what freemapper covers, for drawing on the maps of the two interfaces
//! (ADR 0243). For display only: whether an area is covered is decided on the exact boundaries
//! (`sources::region`).

use freemapper_adapter_api::geometry::Frame;
use std::sync::OnceLock;

use freemapper_adapter_api::info::{Coverage as Supplies, Names};
use freemapper_adapter_api::registry::Registry;
use geo::orient::Direction;
use geo::{Area as _, Orient as _, Simplify as _};
use geo_types::{LineString, MultiPolygon};

use crate::adapters::{RegionAdapter, registry};
use crate::crs::ProjectedPoint;

/// A closed outline as (longitude, latitude) corners; the closing corner is not repeated.
pub type Ring = Vec<(f64, f64)>;

/// How far a drawn outline may stray from the boundary.
const SIMPLIFY_M: f64 = 300.0;
/// Parts and holes below this area are left out: islets, and the slivers between borders that
/// were simplified separately.
const SMALLEST_M2: f64 = 20_000_000.0;

/// What a region lacks that others have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// No terrain model: no templates and no contours.
    NoTerrain,
    /// No official cadastre: buildings and land use are OSM's, at least in part.
    NoCadastre,
    /// OpenStreetMap only.
    OsmOnly,
}

impl Limit {
    /// The name of the limit in the web page and its texts.
    pub fn id(self) -> &'static str {
        match self {
            Limit::NoTerrain => "terrain",
            Limit::NoCadastre => "cadastre",
            Limit::OsmOnly => "osm",
        }
    }

    fn of(adapter: &dyn RegionAdapter) -> Option<Self> {
        match adapter.info().coverage {
            Supplies::OsmOnly => Some(Limit::OsmOnly),
            _ if adapter.rasters().is_some_and(|r| !r.has_terrain()) => Some(Limit::NoTerrain),
            Supplies::Rasters => Some(Limit::NoCadastre),
            Supplies::Full => None,
        }
    }
}

/// A region with less than the others, and its outline.
#[derive(Debug, Clone)]
pub struct LimitedRegion {
    pub id: String,
    pub names: Names,
    pub limit: Limit,
    pub rings: Vec<Ring>,
}

/// The outlines to draw. All rings follow the even-odd rule: a ring inside another is a hole.
#[derive(Debug, Clone)]
pub struct Outlines {
    /// Everything any region covers.
    pub covered: Vec<Ring>,
    pub limited: Vec<LimitedRegion>,
}

/// Whether `(longitude, latitude)` lies inside `rings` by the even-odd rule.
pub fn inside(rings: &[Ring], (x, y): (f64, f64)) -> bool {
    rings
        .iter()
        .flat_map(|ring| ring.iter().zip(ring.iter().cycle().skip(1)))
        .filter(|((ax, ay), (bx, by))| {
            (*ay > y) != (*by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax)
        })
        .count()
        % 2
        == 1
}

/// The outlines of the regions of this process, made on the first call (a few seconds at most).
pub fn coverage() -> &'static Outlines {
    static OUTLINES: OnceLock<Outlines> = OnceLock::new();
    OUTLINES.get_or_init(|| outlines_of(registry()))
}

fn outlines_of(registry: &Registry) -> Outlines {
    // The union goes by the winding of the rings, and the boundary files differ in it.
    // Boundaries of different check frames must not be united in one plane: a union per frame.
    let covered = [Frame::Utm33, Frame::Nztm2000]
        .into_iter()
        .flat_map(|frame| {
            let polygons: Vec<_> = registry
                .adapters()
                .filter(|a| a.frame() == frame)
                .flat_map(|a| a.boundary().0.iter().map(|p| p.orient(Direction::Default)))
                .collect();
            rings_of(&geo::unary_union(&polygons), frame)
        })
        .collect();
    Outlines {
        covered,
        limited: registry
            .adapters()
            .filter_map(|adapter| {
                Some(LimitedRegion {
                    id: adapter.info().id.to_string(),
                    names: adapter.info().names.clone(),
                    limit: Limit::of(adapter)?,
                    rings: rings_of(adapter.boundary(), adapter.frame()),
                })
            })
            .collect(),
    }
}

/// The outer and inner rings of `area` (in `frame`), simplified, in longitude and latitude.
fn rings_of(area: &MultiPolygon<f64>, frame: Frame) -> Vec<Ring> {
    let large = |ring: &&LineString<f64>| {
        geo_types::Polygon::new((*ring).clone(), Vec::new()).unsigned_area() >= SMALLEST_M2
    };
    area.0
        .iter()
        .flat_map(|polygon| std::iter::once(polygon.exterior()).chain(polygon.interiors()))
        .filter(large)
        .filter_map(|ring| {
            let simple = ring.simplify(SIMPLIFY_M);
            let corners = &simple.0[..simple.0.len().saturating_sub(1)];
            let ring: Ring = corners
                .iter()
                .filter_map(|c| {
                    let at = frame.crs().inverse(ProjectedPoint {
                        easting: c.x,
                        northing: c.y,
                    })?;
                    Some((at.lon, at.lat))
                })
                .collect();
            (ring.len() >= 3).then_some(ring)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::rectangle;
    use freemapper_georef::crs::{BoundingBox, Crs, LatLon};

    const BERLIN: (f64, f64) = (13.405, 52.52);
    const BRUSSELS: (f64, f64) = (4.35, 50.85);
    const BUDAPEST: (f64, f64) = (19.04, 47.50);
    const MADRID: (f64, f64) = (-3.70, 40.42);
    const LISBON: (f64, f64) = (-9.14, 38.72);
    const FUNCHAL: (f64, f64) = (-16.91, 32.65);
    const ERFURT: (f64, f64) = (11.03, 50.98);
    const GRAZ: (f64, f64) = (15.44, 47.07);

    #[test]
    fn outlines_of_two_frames_land_where_they_are() {
        use freemapper_adapter_api::testing::StubRegion;
        let mut registry = Registry::new();
        for (id, frame, lon, lat) in [
            ("berlinlike", Frame::Utm33, 13.4, 52.5),
            ("wellingtonlike", Frame::Nztm2000, 174.8, -41.3),
        ] {
            let c = frame.crs().forward(LatLon { lat, lon });
            let square = rectangle(&BoundingBox {
                min_e: c.easting,
                min_n: c.northing,
                max_e: c.easting + 20_000.0,
                max_n: c.northing + 20_000.0,
            });
            let stub = StubRegion::new(id, frame.crs(), MultiPolygon::new(vec![square]), false)
                .in_frame(frame);
            registry.add(std::sync::Arc::new(stub)).unwrap();
        }
        let mut longitudes: Vec<f64> = outlines_of(&registry)
            .covered
            .iter()
            .map(|ring| ring[0].0)
            .collect();
        longitudes.sort_by(f64::total_cmp);
        assert_eq!(longitudes.len(), 2, "{longitudes:?}");
        assert!((13.0..14.0).contains(&longitudes[0]), "{longitudes:?}");
        assert!((174.0..176.0).contains(&longitudes[1]), "{longitudes:?}");
    }

    #[test]
    fn a_point_is_inside_by_the_even_odd_rule() {
        let square = |a: f64, b: f64| vec![(a, a), (b, a), (b, b), (a, b)];
        let rings = [square(0.0, 10.0), square(4.0, 6.0)];
        assert!(inside(&rings, (2.0, 2.0)));
        assert!(!inside(&rings, (5.0, 5.0)), "a hole");
        assert!(!inside(&rings, (11.0, 5.0)));
        assert!(!inside(&[], (0.0, 0.0)));
    }

    #[test]
    fn slanted_edges_and_corners_decide_exactly() {
        let triangle = [vec![(2.0, 1.0), (10.0, 3.0), (4.0, 9.0)]];
        for place in [(2.5, 2.0), (5.5, 2.0), (3.5, 6.0), (6.5, 6.0)] {
            assert!(inside(&triangle, place), "{place:?}");
        }
        for place in [(2.0, 2.0), (6.5, 2.0), (3.0, 6.0), (7.5, 6.0)] {
            assert!(!inside(&triangle, place), "{place:?}");
        }
        // Level with a corner: the two edges that meet there count once.
        assert!(inside(&triangle, (4.0, 3.0)));
        // On an edge: the western one belongs to the ring, the eastern one does not.
        assert!(inside(&triangle, (3.25, 6.0)));
        assert!(!inside(&triangle, (7.0, 6.0)));
    }

    #[test]
    fn each_limit_has_the_name_the_web_page_knows() {
        let ids = [Limit::NoTerrain, Limit::NoCadastre, Limit::OsmOnly].map(Limit::id);
        assert_eq!(ids, ["terrain", "cadastre", "osm"]);
    }

    #[test]
    fn the_supported_regions_are_covered_and_others_are_not() {
        let covered = &coverage().covered;
        for place in [BERLIN, ERFURT, GRAZ, MADRID, LISBON, BRUSSELS] {
            assert!(inside(covered, place), "{place:?}");
        }
        for place in [BUDAPEST, FUNCHAL] {
            assert!(!inside(covered, place), "{place:?}");
        }
        // Between two states: their separately simplified borders leave no gap.
        for lon in 0..200 {
            let place = (13.0 + f64::from(lon) * 0.005, 52.40);
            assert!(inside(covered, place), "{place:?}");
        }
    }

    #[test]
    fn every_region_that_covers_a_place_shows_it_as_covered() {
        use freemapper_adapter_api::geometry::contains_point_in;
        let covered = &coverage().covered;
        let places = [
            ("Bern", (7.45, 46.95)),
            ("Zurich", (8.54, 47.37)),
            ("Geneva", (6.14, 46.20)),
            ("Paris", (2.35, 48.86)),
            ("Prague", (14.42, 50.09)),
            ("Warsaw", (21.01, 52.23)),
            ("Stockholm", (18.07, 59.33)),
            ("London", (-0.12, 51.51)),
            ("Munich", (11.58, 48.14)),
            ("Hamburg", (9.99, 53.55)),
            ("Ajaccio", (8.74, 41.92)),
        ];
        for (name, place) in places {
            let at = Crs::Utm33.forward(LatLon {
                lat: place.1,
                lon: place.0,
            });
            let supported = registry()
                .adapters()
                .any(|a| contains_point_in(a, Frame::Utm33, at.easting, at.northing));
            assert_eq!(inside(covered, place), supported, "{name} {supported}");
        }
    }

    #[test]
    fn limited_regions_say_what_they_lack() {
        let limits = |place| -> Vec<Limit> {
            coverage()
                .limited
                .iter()
                .filter(|region| inside(&region.rings, place))
                .map(|region| region.limit)
                .collect()
        };
        // Thuringia has terrain since ADR 0299: no state of the country lacks anything.
        assert_eq!(limits(ERFURT), []);
        assert_eq!(limits(GRAZ), [Limit::NoCadastre]);
        assert_eq!(limits(BERLIN), []);
        assert!(
            coverage()
                .limited
                .iter()
                .all(|region| region.id != "thueringen")
        );
        let austria = coverage()
            .limited
            .iter()
            .find(|region| inside(&region.rings, GRAZ))
            .unwrap();
        assert_eq!(austria.names.in_lang("de"), "Österreich");
    }

    #[test]
    fn the_outlines_are_small_enough_to_draw() {
        let coverage = coverage();
        let points: usize = coverage
            .covered
            .iter()
            .chain(coverage.limited.iter().flat_map(|region| &region.rings))
            .map(Vec::len)
            .sum();
        assert!((500..30_000).contains(&points), "{points}");
    }
}
