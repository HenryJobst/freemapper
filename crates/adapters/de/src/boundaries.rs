// SPDX-License-Identifier: AGPL-3.0-or-later

//! The boundaries of the states: the outline every question of "does this lie in the state"
//! is asked of. Each is the boundary file of the state's manifest (`manifests/<id>/boundary.geojson`),
//! embedded GeoJSON in EPSG:25833, simplified to 25 m, parsed on first use.

use freemapper_adapter_api::geometry::RegionBox;
use std::sync::OnceLock;

use freemapper_adapter_api::geometry::{
    Frame, Outline, contains_point_in, tile_centre_near, tile_touches_in, tiles_touching,
    touches_region_in,
};
use geo_types::MultiPolygon;

use crate::crs::BoundingBox;
use crate::tiles::TileId;

// The ids of the adapters of the states.
pub const BRANDENBURG: &str = "brandenburg";
pub const BERLIN: &str = "berlin";
pub const SAXONY: &str = "saxony";
pub const SAXONY_ANHALT: &str = "saxonyanhalt";
pub const HAMBURG: &str = "hamburg";
pub const HESSEN: &str = "hessen";
pub const SCHLESWIG_HOLSTEIN: &str = "schleswigholstein";
pub const MECKLENBURG_VORPOMMERN: &str = "mecklenburgvorpommern";
pub const NORDRHEIN_WESTFALEN: &str = "nordrheinwestfalen";
pub const NIEDERSACHSEN: &str = "niedersachsen";
pub const RHEINLAND_PFALZ: &str = "rheinlandpfalz";
pub const SAARLAND: &str = "saarland";
pub const BADEN_WUERTTEMBERG: &str = "badenwuerttemberg";
pub const BREMEN: &str = "bremen";
pub const BAYERN: &str = "bayern";
pub const THUERINGEN: &str = "thueringen";

/// Brandenburg from LGB ALKIS `verwaltungseinheit` DE12, with Berlin as a hole (dl-de/by-2-0).
const BRANDENBURG_BOUNDARY: &str = include_str!("../manifests/brandenburg/boundary.geojson");
/// Berlin boundary from ALKIS `alkis:land` (EPSG:25833, simplified 25 m; dl-de/zero-2-0).
const BERLIN_BOUNDARY: &str = include_str!("../manifests/berlin/boundary.geojson");
/// Saxony from GeoSN ALKIS `VerwaltungsEinheit` DE14 (dl-de/by-2-0).
const SAXONY_BOUNDARY: &str = include_str!("../manifests/saxony/boundary.geojson");
/// Saxony-Anhalt from LVermGeo DVG `VerwaltungsEinheit` DE15 (dl-de/by-2-0), in EPSG:25833 like
/// the others.
const SAXONY_ANHALT_BOUNDARY: &str = include_str!("../manifests/saxonyanhalt/boundary.geojson");
/// Hamburg from LGV `app:landesgrenze` (dl-de/by-2-0), with Neuwerk and Scharhörn.
const HAMBURG_BOUNDARY: &str = include_str!("../manifests/hamburg/boundary.geojson");
/// Hesse from HVBG ALKIS vereinfacht `VerwaltungsEinheit` DE06 (dl-de/zero-2-0). In EPSG:25833 it
/// has negative eastings (Hesse reaches from about -17 km to 167 km).
const HESSEN_BOUNDARY: &str = include_str!("../manifests/hessen/boundary.geojson");
/// Schleswig-Holstein from LVermGeo SH ALKIS (simplified 25 m, EPSG:25833; dl-de/by-2-0). It shares
/// about 131 km of border with Hamburg.
const SCHLESWIG_HOLSTEIN_BOUNDARY: &str =
    include_str!("../manifests/schleswigholstein/boundary.geojson");
/// Mecklenburg-Vorpommern from LAiV M-V ALKIS (simplified 25 m, EPSG:25833; CC BY 4.0). It shares
/// its southern border with Brandenburg, and stays in UTM zone 33 like it.
const MECKLENBURG_VORPOMMERN_BOUNDARY: &str =
    include_str!("../manifests/mecklenburgvorpommern/boundary.geojson");
/// North Rhine-Westphalia from Geobasis NRW ALKIS vereinfacht `VerwaltungsEinheit` DE05
/// (simplified 25 m, EPSG:25833; dl-de/zero-2-0), with the five Vennbahn exclaves. In EPSG:25833 it
/// has negative eastings (from about -140 km to 119 km).
const NORDRHEIN_WESTFALEN_BOUNDARY: &str =
    include_str!("../manifests/nordrheinwestfalen/boundary.geojson");
/// Lower Saxony from LGLN ALKIS vereinfacht `VerwaltungsEinheit` DE03 (simplified 25 m, EPSG:25833;
/// CC BY 4.0). Bremen and Bremerhaven are holes: they are not Niedersachsen.
const NIEDERSACHSEN_BOUNDARY: &str = include_str!("../manifests/niedersachsen/boundary.geojson");
/// Rhineland-Palatinate from the LVermGeo RP WFS `Verwaltungsgrenzen` (simplified 25 m, EPSG:25833;
/// dl-de/by-2-0). In EPSG:25833 it has negative eastings (84.5 % of the state). Wiesbaden and
/// Mainz-Kastel are Hesse, not part of it.
const RHEINLAND_PFALZ_BOUNDARY: &str = include_str!("../manifests/rheinlandpfalz/boundary.geojson");

/// Saarland from the LVGL WFS "ALKIS Vereinfacht", `Verwaltungseinheit` DE10 (simplified 25 m,
/// EPSG:25833; dl-de/by-2-0). In EPSG:25833 its eastings are all negative; three quarters of
/// its outline towards Rhineland-Palatinate lie on that state's outline.
const SAARLAND_BOUNDARY: &str = include_str!("../manifests/saarland/boundary.geojson");

/// Baden-Württemberg from the ALKIS WFS of the LGL, `nora:v_al_land` (simplified 25 m,
/// EPSG:25833; dl-de/by-2-0): 16 parts with Büsingen and the islands of Lake Constance, the lake
/// itself not, and one hole, an enclave of Hesse. A sixth of the state has negative eastings in
/// EPSG:25833. Along the Rhine the line differs from that of Rhineland-Palatinate by up to 30 m.
const BADEN_WUERTTEMBERG_BOUNDARY: &str =
    include_str!("../manifests/badenwuerttemberg/boundary.geojson");
/// Bremen from the municipal areas of its full ALKIS (`AX_KommunalesGebiet`, simplified 25 m,
/// EPSG:25833; CC BY 4.0): four parts, the city of Bremen, Bremerhaven with the port area of
/// the city of Bremen inside it, and two small exclaves. The municipal area of Bremerhaven
/// reaches 8 km² into the Weser, which the cadastre of Lower Saxony holds too; that water is
/// left to the boundary of Lower Saxony.
const BREMEN_BOUNDARY: &str = include_str!("../manifests/bremen/boundary.geojson");
/// Bavaria from the administrative units of the Bayerische Vermessungsverwaltung
/// (`alkis-verwaltung.zip`, the unit `Bundesland`; simplified 25 m, EPSG:25833; CC BY 4.0): one
/// part with one hole, Jungholz, which is Austria and touches Austria in a single point. Two
/// degenerate holes of the source (15 m² and less) are left out. The largest state: its
/// eastings in EPSG:25833 run from 69 km to 415 km.
const BAYERN_BOUNDARY: &str = include_str!("../manifests/bayern/boundary.geojson");
/// Thuringia from the boundary WFS of the GDI-Th (`tlvermgeo:th_etrs89utm32_land`; simplified
/// 25 m with the topology kept, EPSG:25833; CC BY 4.0): five parts, the seven holes are
/// Saxony-Anhalt's enclaves around Billroda and Tauhardt, and four are small exclaves.
const THUERINGEN_BOUNDARY: &str = include_str!("../manifests/thueringen/boundary.geojson");

/// The states in the order of the registry, each with its boundary.
const STATES: [(&str, &str); 16] = [
    (BRANDENBURG, BRANDENBURG_BOUNDARY),
    (BERLIN, BERLIN_BOUNDARY),
    (SAXONY, SAXONY_BOUNDARY),
    (SAXONY_ANHALT, SAXONY_ANHALT_BOUNDARY),
    (HAMBURG, HAMBURG_BOUNDARY),
    (HESSEN, HESSEN_BOUNDARY),
    (SCHLESWIG_HOLSTEIN, SCHLESWIG_HOLSTEIN_BOUNDARY),
    (MECKLENBURG_VORPOMMERN, MECKLENBURG_VORPOMMERN_BOUNDARY),
    (NORDRHEIN_WESTFALEN, NORDRHEIN_WESTFALEN_BOUNDARY),
    (NIEDERSACHSEN, NIEDERSACHSEN_BOUNDARY),
    (RHEINLAND_PFALZ, RHEINLAND_PFALZ_BOUNDARY),
    (SAARLAND, SAARLAND_BOUNDARY),
    (BADEN_WUERTTEMBERG, BADEN_WUERTTEMBERG_BOUNDARY),
    (BREMEN, BREMEN_BOUNDARY),
    (BAYERN, BAYERN_BOUNDARY),
    (THUERINGEN, THUERINGEN_BOUNDARY),
];

/// The outline of a state: its boundary and the box around it.
pub struct StateOutline {
    boundary: MultiPolygon<f64>,
    bounds: BoundingBox,
}

impl Outline for StateOutline {
    fn boundary(&self) -> &MultiPolygon<f64> {
        &self.boundary
    }

    fn bounds(&self) -> BoundingBox {
        self.bounds
    }
}

/// The GeoJSON text of the boundary of the state `id`.
pub fn boundary_text(id: &str) -> Option<&'static str> {
    STATES
        .iter()
        .find(|(state, _)| *state == id)
        .map(|(_, text)| *text)
}

/// The outline of the state `id`, parsed once.
pub fn outline(id: &str) -> Option<&'static StateOutline> {
    static OUTLINES: [OnceLock<StateOutline>; 16] = [
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
        OnceLock::new(),
    ];
    let index = STATES.iter().position(|(state, _)| *state == id)?;
    Some(OUTLINES[index].get_or_init(|| {
        use geo::BoundingRect as _;
        let boundary = parse_boundary(STATES[index].1);
        let rect = boundary.bounding_rect().expect("a boundary has an extent");
        StateOutline {
            bounds: BoundingBox {
                min_e: rect.min().x,
                min_n: rect.min().y,
                max_e: rect.max().x,
                max_n: rect.max().y,
            },
            boundary,
        }
    }))
}

fn own(id: &str) -> &'static StateOutline {
    outline(id).unwrap_or_else(|| panic!("no state {id}"))
}

/// Whether the centre of the 1 km zone-32 tile (EPSG:25832) lies in or near the state `id`, so
/// its provider must have the tile.
pub fn tile_centre_in(tile: TileId, id: &str) -> bool {
    tile_centre_near(own(id), tile)
}

/// Whether the 1 km zone-32 tile (EPSG:25832) touches the state `id` at all: every tile that
/// can exist for it.
pub fn tile_touches(tile: TileId, id: &str) -> bool {
    tile_touches_in(own(id), tile)
}

/// Whether the boundary of the state `id` lies within the region margin of `bbox` (EPSG:25833):
/// the rule by which an area needs the state.
pub fn touches(id: &str, bbox: &RegionBox) -> bool {
    touches_region_in(own(id), bbox)
}

/// The states whose boundary lies within the region margin of `bbox` (EPSG:25833), in their
/// order.
pub fn states_touching(bbox: &RegionBox) -> Vec<&'static str> {
    STATES
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| touches(id, bbox))
        .collect()
}

/// The tiles of a `km` grid over `bbox` (EPSG:25833) that touch one of the `states`: those the
/// provider of these states publishes.
pub fn provider_tiles(bbox: &RegionBox, states: &[&str], km: u32) -> Vec<TileId> {
    let outlines: Vec<&StateOutline> = states.iter().map(|id| own(id)).collect();
    tiles_touching(&outlines, bbox, km)
}

/// Whether the point (EPSG:25833) lies inside the boundary of the state `id` itself.
pub fn contains_point(id: &str, easting: f64, northing: f64) -> bool {
    contains_point_in(own(id), Frame::Utm33, easting, northing)
}

/// The MultiPolygon of the first feature of an embedded GeoJSON boundary asset.
pub fn parse_boundary(text: &str) -> MultiPolygon<f64> {
    let collection: geojson::FeatureCollection =
        text.parse().expect("embedded boundary is GeoJSON");
    let geometry = collection.features[0]
        .geometry
        .clone()
        .expect("embedded boundary has a geometry");
    MultiPolygon::try_from(geometry.value).expect("embedded boundary is a MultiPolygon")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_a_valid_outline() {
        for (id, _) in STATES {
            let outline = outline(id).unwrap();
            assert!(!outline.boundary().0.is_empty(), "{id}");
            let bounds = outline.bounds();
            assert!(
                bounds.min_e < bounds.max_e && bounds.min_n < bounds.max_n,
                "{id}"
            );
            assert!(boundary_text(id).is_some(), "{id}");
        }
        assert!(outline("nowhere").is_none());
        // Erfurt and Jena (EPSG:25833) lie in Thuringia; the Saxony-Anhalt enclave at Billroda
        // is a hole of it.
        assert!(contains_point(THUERINGEN, 221_383.0, 5_653_399.0), "Erfurt");
        assert!(contains_point(THUERINGEN, 261_846.0, 5_650_036.0), "Jena");
        assert!(
            !contains_point(THUERINGEN, 251_711.0, 5_677_770.0),
            "Billroda"
        );
        // Hamburg city hall lies in Hamburg and not in Schleswig-Holstein.
        let (e, n) = (165_800.0, 5_945_300.0);
        assert_eq!(
            contains_point(HAMBURG, e, n),
            !contains_point(SCHLESWIG_HOLSTEIN, e, n)
        );
    }

    fn tile(east_km: u32, north_km: u32) -> TileId {
        TileId { east_km, north_km }
    }

    #[test]
    fn bavaria_holds_its_cities_and_not_its_neighbours() {
        // Tiles of EPSG:25832, also east of 12° E: Munich, Passau, Regensburg, Aschaffenburg.
        for (east, north) in [(691, 5334), (828, 5389), (726, 5434), (510, 5536)] {
            assert!(tile_centre_in(tile(east, north), BAYERN), "{east}_{north}");
        }
        // Erfurt, far inside Thuringia.
        assert!(!tile_centre_in(tile(642, 5649), BAYERN));
        // Points of EPSG:25833: Salzburg and Sonneberg lie beyond the border.
        assert!(contains_point(BAYERN, 245_242.0, 5_337_223.0), "Munich");
        assert!(contains_point(BAYERN, 287_791.0, 5_434_039.0), "Regensburg");
        assert!(!contains_point(BAYERN, 353_606.0, 5_295_922.0), "Salzburg");
        assert!(!contains_point(BAYERN, 227_887.0, 5_585_548.0), "Sonneberg");
    }

    #[test]
    fn neu_ulm_and_ulm_lie_on_two_sides() {
        // Neu-Ulm, south of the Danube.
        let (e, n) = (130_733.0, 5_372_017.0);
        assert!(contains_point(BAYERN, e, n));
        assert!(!contains_point(BADEN_WUERTTEMBERG, e, n));
        // Ulm, north of it.
        let (e, n) = (129_337.0, 5_372_711.0);
        assert!(!contains_point(BAYERN, e, n));
        assert!(contains_point(BADEN_WUERTTEMBERG, e, n));
    }
}
