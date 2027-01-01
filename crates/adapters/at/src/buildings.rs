// SPDX-License-Identifier: AGPL-3.0-or-later

//! The building footprints of Austria (ADR 0223, 0225): the roofs of Tirol (the Land Tirol,
//! CC BY 4.0, a WFS of 494 000 buildings), the buildings of the multi-purpose map of Vienna
//! (Stadt Wien, CC BY 3.0 AT, a WFS), and everywhere else the buildings of the BEV (DLM
//! Bauwerke, CC BY 4.0). The BEV has no WFS and publishes the whole country as a 2.6 GB
//! GeoPackage without a spatial index, but its GeoServer answers a window of the layer as GeoJSON
//! in the CRS of the map, so a map asks only for its own windows (docs/regions/austria-reference.md).
//!
//! The services have no register of buildings behind them, only the shapes, and the shapes
//! overlap or touch: a roof of a house that is cut into several parts, a building on an arcade.
//! Drawn one by one they darken where they overlap and show their edges, so the footprints are
//! one area where they overlap or touch ([`dissolve`], as swissTLM3D has it). Both answer a
//! window as GeoJSON in the CRS of the map (EPSG:25832 or 25833), so no projection is needed. The
//! objects come in the schema the engine reads (ALKIS "vereinfacht": `oid`, `gebnutzbez`,
//! `funktion`).

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{get_with_retries, one_line};
use freemapper_adapter_api::geometry::RegionBox;
use freemapper_georef::crs::BoundingBox;
use freemapper_sources::pages::whole_below_cap;
use geo::{Contains, Coord, LineString, MultiPolygon, Polygon, Rect};
use serde_json::{Value, json};

/// The host of the Tirol WFS (an ArcGIS Online service of the Land Tirol).
pub const TIROL_HOST: &str = "dservices3.arcgis.com";

/// The host of the open data of Vienna.
pub const WIEN_HOST: &str = "data.wien.gv.at";

/// The WFS 2.0 of the roofs of Tirol.
const TIROL_WFS: &str =
    "https://dservices3.arcgis.com/hG7UfxX49PQ8XkXh/arcgis/services/Gebaeude/WFSServer";

/// The WFS 1.1 of Vienna and its layer of the multi-purpose map.
const WIEN_WFS: &str = "https://data.wien.gv.at/daten/geo";

/// The `LAYER` of a building in the multi-purpose map of Vienna (it also holds canopies, passages
/// and kiosks, which are no buildings here).
const WIEN_BUILDING: &str = "Gebäude";

/// The WMS of the BEV (GeoServer) and its layer of the building areas of the DLM.
const BEV_WMS: &str = "https://data.bev.gv.at/geoserver/BEVdataDLM/wms";
const BEV_LAYER: &str = "BWK_8100_BAUWERK_F";

/// The side of a window asked of the BEV (metres): an answer of a city window is a few MB.
pub const BEV_WINDOW_M: f64 = 4_000.0;

/// The margin of a window (metres): the renderer of the GeoServer leaves out buildings that touch
/// the edge of a window, so each window reaches this far into its neighbours and the map area
/// is grown by it; the duplicates go by their id.
pub const BEV_EDGE_M: f64 = 200.0;

/// The megabytes the answer of the BEV takes per km² of a map: about 1 MB in a town, a tenth of
/// it in the country (measured in Innsbruck, Salzburg and Dornbirn).
pub const BEV_MB_PER_KM2: f64 = 0.5;

/// The pixels of the side of a window: the answer is vector data, the size only decides how far
/// beyond the window the renderer still looks (the smaller, the further).
const BEV_PIXELS: u32 = 512;

/// The most features a Vienna answer may hold: a guard against a service that sends the city.
/// An answer of this length may be cut there and is an error.
const WIEN_MAX_FEATURES: usize = 200_000;

/// The margin round a map area that a state polygon has to contain before the service of the
/// state is asked, so that an area near the border of the state is left to OpenStreetMap
/// (metres).
pub const BORDER_MARGIN_M: f64 = 1_000.0;

/// The most the rasters of a project reach over the area of its buildings (metres): the
/// credit looks for the state with the border margin shortened by it.
pub const RASTER_MARGIN_M: f64 = 300.0;

/// The `gebnutzbez` of a real building, as the build reads it.
const BUILDING: &str = "Gebäude";

/// The `funktion` the build reads as "a building of unknown use".
const FUNCTION: &str = "yes";

/// The service that has the buildings of a map area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Tirol,
    Wien,
    /// The BEV: every map area that no state service covers.
    Bev,
}

impl Service {
    /// The credit line of the service, with the licence its open data carry.
    pub fn credit(self) -> &'static str {
        match self {
            Self::Tirol => CREDIT_TIROL,
            Self::Wien => CREDIT_WIEN,
            Self::Bev => crate::austria::CREDIT_BEV,
        }
    }

    /// The prefix of the object ids of the service.
    fn prefix(self) -> &'static str {
        match self {
            Self::Tirol => "ATTI",
            Self::Wien => "ATWI",
            Self::Bev => "ATBV",
        }
    }
}

/// The credit of the roofs of Tirol: the Land names itself as the source of its open data.
pub const CREDIT_TIROL: &str = "Datenquelle: Land Tirol – data.tirol.gv.at (CC BY 4.0)";

/// The credit of the buildings of Vienna, in the words of the terms of use of OGD Wien.
pub const CREDIT_WIEN: &str = "Datenquelle: Stadt Wien – data.wien.gv.at (CC BY 3.0 AT)";

/// The state whose service has every building of `window` (EPSG:25833) and of a margin of
/// [`BORDER_MARGIN_M`] round it, if there is one. The polygons are the state borders of
/// Natural Earth, a few hundred metres accurate, so an area near the border is left to
/// OpenStreetMap, which has no such edge.
pub fn service_in(
    tirol: &MultiPolygon<f64>,
    wien: &MultiPolygon<f64>,
    window: &RegionBox,
) -> Option<Service> {
    service_within(tirol, wien, &window.get(), BORDER_MARGIN_M)
}

/// [`service_in`] with a margin of `margin` metres.
pub fn service_within(
    tirol: &MultiPolygon<f64>,
    wien: &MultiPolygon<f64>,
    window: &BoundingBox,
    margin: f64,
) -> Option<Service> {
    let rect = Rect::new(
        Coord {
            x: window.min_e - margin,
            y: window.min_n - margin,
        },
        Coord {
            x: window.max_e + margin,
            y: window.max_n + margin,
        },
    )
    .to_polygon();
    if wien.contains(&rect) {
        Some(Service::Wien)
    } else if tirol.contains(&rect) {
        Some(Service::Tirol)
    } else {
        None
    }
}

/// The request for the roofs of Tirol in `bbox` (in the CRS `epsg`), as GeoJSON in the same CRS.
pub fn tirol_url(bbox: &BoundingBox, epsg: u32) -> String {
    format!(
        "{TIROL_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=Gebaeude:Gebaeude\
         &outputFormat=GEOJSON&srsName=EPSG:{epsg}&bbox={},{},{},{},EPSG:{epsg}",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// The request for the multi-purpose map of Vienna in `bbox` (in the CRS `epsg`), as GeoJSON in
/// the same CRS.
pub fn wien_url(bbox: &BoundingBox, epsg: u32) -> String {
    format!(
        "{WIEN_WFS}?service=WFS&version=1.1.0&request=GetFeature&typeName=ogdwien:FMZKBKMOGD\
         &outputFormat=json&srsName=EPSG:{epsg}&bbox={},{},{},{},EPSG:{epsg}\
         &maxFeatures={WIEN_MAX_FEATURES}",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// The windows of `bbox` (in the CRS of the map) asked of the BEV: the area grown by
/// [`BEV_EDGE_M`] in squares of at most [`BEV_WINDOW_M`], from the south west, each grown by
/// [`BEV_EDGE_M`] again.
pub fn bev_windows(bbox: &BoundingBox) -> Vec<BoundingBox> {
    let (min_e, min_n) = (bbox.min_e - BEV_EDGE_M, bbox.min_n - BEV_EDGE_M);
    let (max_e, max_n) = (bbox.max_e + BEV_EDGE_M, bbox.max_n + BEV_EDGE_M);
    let steps = |from: f64, to: f64| -> Vec<(f64, f64)> {
        let count = ((to - from) / BEV_WINDOW_M).ceil().max(1.0) as u32;
        (0..count)
            .map(|i| {
                let low = from + f64::from(i) * BEV_WINDOW_M;
                (low, (low + BEV_WINDOW_M).min(to))
            })
            .collect()
    };
    let mut windows = Vec::new();
    for (south, north) in steps(min_n, max_n) {
        for (west, east) in steps(min_e, max_e) {
            windows.push(BoundingBox {
                min_e: west - BEV_EDGE_M,
                min_n: south - BEV_EDGE_M,
                max_e: east + BEV_EDGE_M,
                max_n: north + BEV_EDGE_M,
            });
        }
    }
    windows
}

/// The request for the building areas of the BEV in `window` (in the CRS `epsg`), as GeoJSON in
/// the same CRS: the GeoServer reprojects.
pub fn bev_url(window: &BoundingBox, epsg: u32) -> String {
    format!(
        "{BEV_WMS}?service=WMS&version=1.1.1&request=GetMap&layers={BEV_LAYER}&styles=\
         &format=application/json;type=geojson&srs=EPSG:{epsg}&bbox={},{},{},{}\
         &width={BEV_PIXELS}&height={BEV_PIXELS}",
        window.min_e, window.min_n, window.max_e, window.max_n
    )
}

/// The features of one answer. An exception the service writes into a 200 answer (WFS reports
/// them as XML) is an error naming it; so is an answer that is no feature collection.
pub fn read_answer(body: &[u8], url: &str) -> Result<Vec<Value>, FetchError> {
    let refused = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut value: Value = serde_json::from_slice(body).map_err(|e| {
        let start = one_line(&String::from_utf8_lossy(&body[..body.len().min(200)]), 200);
        refused(format!("the answer is not GeoJSON ({e}): {start}"))
    })?;
    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(refused(format!(
            "the service answered with an error: {message}"
        )));
    }
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => Err(refused("the answer is not a FeatureCollection".to_string())),
    }
}

/// The polygons of a GeoJSON geometry (a Polygon or a MultiPolygon) as polygons of the map.
fn polygons_of(geometry: &Value) -> Vec<Polygon<f64>> {
    let rings = |value: &Value| -> Vec<LineString<f64>> {
        value
            .as_array()
            .map(|rings| {
                rings
                    .iter()
                    .filter_map(|ring| {
                        let points: Vec<Coord<f64>> = ring
                            .as_array()?
                            .iter()
                            .filter_map(|p| {
                                Some(Coord {
                                    x: p.get(0)?.as_f64()?,
                                    y: p.get(1)?.as_f64()?,
                                })
                            })
                            .collect();
                        (points.len() >= 4).then(|| LineString::from(points))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let polygon = |value: &Value| {
        let mut all = rings(value).into_iter();
        all.next().map(|outer| Polygon::new(outer, all.collect()))
    };
    match geometry.get("type").and_then(Value::as_str) {
        Some("Polygon") => polygon(&geometry["coordinates"]).into_iter().collect(),
        Some("MultiPolygon") => geometry["coordinates"]
            .as_array()
            .map(|all| all.iter().filter_map(polygon).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The footprints of the answer of `service` (the buildings among its features) as polygons.
pub fn footprints(service: Service, features: &[Value]) -> Vec<Polygon<f64>> {
    features
        .iter()
        .filter(|f| match service {
            Service::Tirol => true,
            Service::Wien => f["properties"]["LAYER"].as_str() == Some(WIEN_BUILDING),
            // A record the BEV marked as deleted stays in the layer.
            Service::Bev => f["properties"]["DEL_FLAG"].as_str() != Some("Ja"),
        })
        .flat_map(|f| polygons_of(&f["geometry"]))
        .collect()
}

/// The footprints as the objects the engine reads: the union of the footprints that overlap or
/// touch, each an area with its holes. The ids follow the order of the union, which is that of
/// the answer; both services send their objects in a stable order, so a second run of the same
/// data gives the same ids.
pub fn dissolve(service: Service, footprints: &[Polygon<f64>]) -> Vec<Value> {
    let ring = |ring: &LineString<f64>| -> Value {
        Value::Array(ring.0.iter().map(|c| json!([c.x, c.y])).collect())
    };
    geo::unary_union(footprints.iter())
        .0
        .iter()
        .enumerate()
        .map(|(i, merged)| {
            let oid = format!("{}{}", service.prefix(), i + 1);
            let rings: Vec<Value> = std::iter::once(merged.exterior())
                .chain(merged.interiors())
                .map(ring)
                .collect();
            json!({
                "type": "Feature",
                "id": oid,
                "geometry": { "type": "Polygon", "coordinates": rings },
                "properties": {
                    "oid": oid,
                    "gebnutzbez": BUILDING,
                    "funktion": FUNCTION,
                },
            })
        })
        .collect()
}

/// The buildings of the states that publish them, elsewhere those of the BEV. The engine puts the
/// fetcher behind the policy of the adapter before it asks (ADR 0322).
pub struct StateBuildings {
    pub tirol: MultiPolygon<f64>,
    pub wien: MultiPolygon<f64>,
}

impl StateBuildings {
    /// The service that has the buildings of `window` (EPSG:25833), if one has.
    pub fn service_in(&self, window: &RegionBox) -> Option<Service> {
        service_in(&self.tirol, &self.wien, window)
    }

    /// [`Self::service_in`] with a margin of `margin` metres.
    pub fn service_within(&self, window: &BoundingBox, margin: f64) -> Option<Service> {
        service_within(&self.tirol, &self.wien, window, margin)
    }

    /// The service that has the buildings of `window` (EPSG:25833): the state's, else the BEV's.
    pub fn service_for(&self, window: &RegionBox) -> Service {
        self.service_in(window).unwrap_or(Service::Bev)
    }
}

impl AlkisSource for StateBuildings {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let service = self.service_for(&area.region_bbox);
        let epsg = area.crs.epsg();
        let urls = match service {
            Service::Tirol => vec![tirol_url(&area.bbox, epsg)],
            Service::Wien => vec![wien_url(&area.bbox, epsg)],
            Service::Bev => bev_windows(&area.bbox)
                .iter()
                .map(|window| bev_url(window, epsg))
                .collect(),
        };
        let mut features: Vec<Value> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for url in &urls {
            let answer = get_with_retries(env.fetcher, url, |body| read_answer(body, url))?;
            if service == Service::Wien {
                whole_below_cap(WIEN_WFS, "objects", answer.len(), WIEN_MAX_FEATURES)?;
            }
            for feature in answer {
                // The windows overlap: a building the answers share is kept once.
                let new = match feature.get("id").and_then(Value::as_str) {
                    Some(id) => seen.insert(id.to_string()),
                    None => true,
                };
                if new {
                    features.push(feature);
                }
            }
        }
        Ok(AlkisPart {
            features: dissolve(service, &footprints(service, &features)),
            crs: area.crs,
        })
    }

    /// The land use comes from OpenStreetMap; the states publish none.
    fn land_use(
        &self,
        _env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        Ok(AlkisPart {
            features: Vec::new(),
            crs: area.crs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;
    use geo::Area;

    fn square(x: f64, y: f64, side: f64) -> Polygon<f64> {
        Polygon::new(
            LineString::from(vec![
                (x, y),
                (x, y + side),
                (x + side, y + side),
                (x + side, y),
                (x, y),
            ]),
            vec![],
        )
    }

    fn state(x: f64, y: f64, side: f64) -> MultiPolygon<f64> {
        MultiPolygon::new(vec![square(x, y, side)])
    }

    fn window(e: f64, n: f64, side: f64) -> BoundingBox {
        BoundingBox {
            min_e: e,
            min_n: n,
            max_e: e + side,
            max_n: n + side,
        }
    }

    fn feature(layer: &str, geometry: Value) -> Value {
        json!({"type": "Feature", "geometry": geometry, "properties": {"LAYER": layer}})
    }

    fn polygon_json(x: f64, y: f64, side: f64) -> Value {
        json!({"type": "Polygon", "coordinates": [[
            [x, y], [x, y + side], [x + side, y + side], [x + side, y], [x, y]
        ]]})
    }

    #[test]
    fn a_map_wholly_inside_a_state_with_a_service_is_its_service() {
        let tirol = state(0.0, 0.0, 100_000.0);
        let wien = state(500_000.0, 0.0, 20_000.0);
        let inside = |w: &BoundingBox| service_in(&tirol, &wien, &RegionBox::in_region_crs(*w));
        assert_eq!(
            inside(&window(40_000.0, 40_000.0, 2_000.0)),
            Some(Service::Tirol)
        );
        assert_eq!(
            inside(&window(505_000.0, 5_000.0, 2_000.0)),
            Some(Service::Wien)
        );
        // Over the border of a state, between the two and outside both: OpenStreetMap.
        assert_eq!(inside(&window(99_000.0, 40_000.0, 2_000.0)), None);
        assert_eq!(inside(&window(250_000.0, 40_000.0, 2_000.0)), None);
    }

    #[test]
    fn a_map_that_comes_within_the_margin_of_the_border_is_left_to_openstreetmap() {
        let tirol = state(0.0, 0.0, 100_000.0);
        let wien = state(500_000.0, 0.0, 20_000.0);
        // The map is inside, the margin of 1 km reaches over the edge by 1 m: no service. The
        // same map 1 m further in has one.
        assert_eq!(
            service_in(
                &tirol,
                &wien,
                &RegionBox::in_region_crs(window(999.0, 40_000.0, 2_000.0))
            ),
            None
        );
        assert_eq!(
            service_in(
                &tirol,
                &wien,
                &RegionBox::in_region_crs(window(1_001.0, 40_000.0, 2_000.0))
            ),
            Some(Service::Tirol)
        );
        assert_eq!(
            service_in(
                &tirol,
                &wien,
                &RegionBox::in_region_crs(window(40_000.0, 97_001.0, 2_000.0))
            ),
            None
        );
        // The same at the south and east edges.
        assert_eq!(
            service_in(
                &tirol,
                &wien,
                &RegionBox::in_region_crs(window(40_000.0, 999.0, 2_000.0))
            ),
            None
        );
        assert_eq!(
            service_in(
                &tirol,
                &wien,
                &RegionBox::in_region_crs(window(40_000.0, 1_001.0, 2_000.0))
            ),
            Some(Service::Tirol)
        );
        assert_eq!(
            service_in(
                &tirol,
                &wien,
                &RegionBox::in_region_crs(window(97_001.0, 40_000.0, 2_000.0))
            ),
            None
        );
        assert_eq!(
            service_in(
                &tirol,
                &wien,
                &RegionBox::in_region_crs(window(40_000.0, 96_999.0, 2_000.0))
            ),
            Some(Service::Tirol)
        );
    }

    #[test]
    fn the_requests_name_the_window_and_the_crs_of_the_map() {
        let bbox = window(675_000.0, 5_236_000.0, 300.0);
        let tirol = tirol_url(&bbox, 25832);
        assert!(tirol.starts_with(TIROL_WFS));
        assert!(tirol.contains("srsName=EPSG:25832"));
        assert!(tirol.contains("bbox=675000,5236000,675300,5236300,EPSG:25832"));
        let wien = wien_url(&window(601_000.0, 5_340_000.0, 600.0), 25833);
        assert!(wien.starts_with(WIEN_WFS));
        assert!(wien.contains("typeName=ogdwien:FMZKBKMOGD"));
        assert!(wien.contains("bbox=601000,5340000,601600,5340600,EPSG:25833"));
        assert!(wien.contains("maxFeatures=200000"));
    }

    #[test]
    fn an_answer_is_its_features_and_anything_else_is_an_error_that_names_it() {
        let ok = br#"{"type":"FeatureCollection","features":[{"a":1},{"a":2}]}"#;
        assert_eq!(read_answer(ok, "u").unwrap().len(), 2);
        let error = read_answer(br#"{"error":{"message":"too busy"}}"#, "u").unwrap_err();
        assert!(error.to_string().contains("too busy"), "{error}");
        let xml = read_answer(b"<ExceptionReport>no</ExceptionReport>", "u").unwrap_err();
        assert!(xml.to_string().contains("not GeoJSON"), "{xml}");
        let none = read_answer(br#"{"type":"FeatureCollection"}"#, "u").unwrap_err();
        assert!(none.to_string().contains("FeatureCollection"), "{none}");
    }

    #[test]
    fn vienna_keeps_its_buildings_and_leaves_canopies_passages_and_kiosks() {
        let features = vec![
            feature(WIEN_BUILDING, polygon_json(0.0, 0.0, 10.0)),
            feature("Flugdach", polygon_json(20.0, 0.0, 10.0)),
            feature("Überbauung", polygon_json(40.0, 0.0, 10.0)),
            feature("Kiosk", polygon_json(60.0, 0.0, 10.0)),
        ];
        assert_eq!(footprints(Service::Wien, &features).len(), 1);
        // Tirol's service holds roofs and nothing else: every feature counts.
        assert_eq!(footprints(Service::Tirol, &features).len(), 4);
    }

    #[test]
    fn a_multipolygon_gives_its_parts_and_a_point_gives_nothing() {
        let multi = json!({"type": "MultiPolygon", "coordinates": [
            [[[0.0,0.0],[0.0,5.0],[5.0,5.0],[5.0,0.0],[0.0,0.0]]],
            [[[10.0,0.0],[10.0,5.0],[15.0,5.0],[15.0,0.0],[10.0,0.0]]]
        ]});
        assert_eq!(polygons_of(&multi).len(), 2);
        assert!(polygons_of(&json!({"type": "Point", "coordinates": [1.0, 2.0]})).is_empty());
        // A ring of three points is no area.
        let thin = json!({"type": "Polygon", "coordinates": [[[0.0,0.0],[1.0,1.0],[0.0,0.0]]]});
        assert!(polygons_of(&thin).is_empty());
    }

    #[test]
    fn footprints_that_overlap_or_touch_are_one_area_counted_once() {
        // Two squares of 10 m that overlap by 5 m: 150 m², not 200.
        let found = dissolve(
            Service::Tirol,
            &[square(0.0, 0.0, 10.0), square(5.0, 0.0, 10.0)],
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["properties"]["gebnutzbez"], BUILDING);
        assert_eq!(found[0]["properties"]["funktion"], FUNCTION);
        let area: f64 = polygons_of(&found[0]["geometry"])
            .iter()
            .map(Area::unsigned_area)
            .sum();
        assert!((area - 150.0).abs() < 1e-6, "{area}");
        // Two that touch along an edge are one.
        assert_eq!(
            dissolve(
                Service::Tirol,
                &[square(0.0, 0.0, 10.0), square(10.0, 0.0, 10.0)]
            )
            .len(),
            1
        );
        // Two that are apart stay two, with an id each.
        let apart = dissolve(
            Service::Wien,
            &[square(0.0, 0.0, 10.0), square(50.0, 0.0, 10.0)],
        );
        assert_eq!(apart.len(), 2);
        let ids: Vec<&str> = apart.iter().map(|f| f["id"].as_str().unwrap()).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.iter().all(|id| id.starts_with("ATWI")), "{ids:?}");
        assert_ne!(ids[0], ids[1]);
    }

    #[test]
    fn a_courtyard_stays_a_hole_of_the_area() {
        // A square of 30 m with a hole of 10 m: the union keeps the hole.
        let ring = Polygon::new(
            LineString::from(vec![
                (0.0, 0.0),
                (0.0, 30.0),
                (30.0, 30.0),
                (30.0, 0.0),
                (0.0, 0.0),
            ]),
            vec![LineString::from(vec![
                (10.0, 10.0),
                (20.0, 10.0),
                (20.0, 20.0),
                (10.0, 20.0),
                (10.0, 10.0),
            ])],
        );
        let found = dissolve(Service::Tirol, &[ring]);
        assert_eq!(found.len(), 1);
        let rings = found[0]["geometry"]["coordinates"].as_array().unwrap();
        assert_eq!(rings.len(), 2);
    }

    #[test]
    fn no_footprint_gives_no_building() {
        assert!(dissolve(Service::Tirol, &[]).is_empty());
    }

    #[test]
    fn the_credit_names_the_state_and_its_licence() {
        assert!(Service::Tirol.credit().contains("Land Tirol"));
        assert!(Service::Tirol.credit().contains("CC BY 4.0"));
        assert!(Service::Wien.credit().contains("Stadt Wien"));
        assert!(Service::Wien.credit().contains("CC BY 3.0 AT"));
    }

    /// The fetch of the buildings and of the land use, as the engine calls it.
    mod fetch {
        use chrono::NaiveDate;
        use freemapper_adapter_api::cache::CacheDir;
        use freemapper_adapter_api::fetch::FetchMode;
        use freemapper_adapter_api::registry::Registry;
        use freemapper_adapter_api::testing::MapFetcher;
        use freemapper_georef::crs::{Crs, LatLon};

        use super::super::*;
        use crate::austria::Austria;

        fn run(
            fetcher: &MapFetcher,
            lat: f64,
            lon: f64,
            crs: Crs,
            land_use: bool,
        ) -> Result<AlkisPart, AdapterError> {
            run_sized(fetcher, lat, lon, crs, land_use, 200.0)
        }

        /// [`run`] for a map area of `2 * half` metres on a side.
        fn run_sized(
            fetcher: &MapFetcher,
            lat: f64,
            lon: f64,
            crs: Crs,
            land_use: bool,
            half: f64,
        ) -> Result<AlkisPart, AdapterError> {
            let c = Crs::Utm33.forward(LatLon { lat, lon });
            let region = BoundingBox {
                min_e: c.easting - half,
                min_n: c.northing - half,
                max_e: c.easting + half,
                max_n: c.northing + half,
            };
            let area = FetchArea::new(RegionBox::in_region_crs(region), crs);
            let cache = CacheDir::new("no-cache".into());
            let regions = Registry::new();
            let mut progress = |_| {};
            let at = Austria::new(&[]);
            // The fetcher as the engine hands it to the adapter: behind the hosts of its policy.
            let fetcher = freemapper_adapter_api::testing::held(&at, fetcher);
            let mut env = AdapterEnv {
                fetcher: &fetcher,
                regions: &regions,
                cache: &cache,
                mode: FetchMode::Online,
                today: NaiveDate::from_ymd_opt(2026, 11, 30).unwrap(),
                skip_surface: false,
                progress: &mut progress,
            };
            let source = &at.buildings;
            if land_use {
                source.land_use(&mut env, &area)
            } else {
                source.buildings(&mut env, &area)
            }
        }

        fn collection(features: &[Value]) -> Vec<u8> {
            json!({"type": "FeatureCollection", "features": features})
                .to_string()
                .into_bytes()
        }

        fn roof(x: f64, y: f64) -> Value {
            let ring = [
                [x, y],
                [x, y + 8.0],
                [x + 8.0, y + 8.0],
                [x + 8.0, y],
                [x, y],
            ];
            json!({"type": "Feature", "geometry": {"type": "Polygon", "coordinates": [ring]},
                   "properties": {"OBJECTID": 1}})
        }

        #[test]
        fn the_roofs_of_tirol_are_asked_in_the_crs_of_the_map_and_dissolved() {
            let c = Crs::Utm32.forward(LatLon {
                lat: 47.2692,
                lon: 11.4041,
            });
            let fetcher = MapFetcher::default();
            fetcher.insert_prefix(
                TIROL_WFS,
                collection(&[
                    roof(c.easting, c.northing),
                    roof(c.easting + 8.0, c.northing),
                    roof(c.easting + 100.0, c.northing),
                ]),
            );
            let part = run(&fetcher, 47.2692, 11.4041, Crs::Utm32, false).unwrap();
            assert_eq!(part.crs, Crs::Utm32);
            // Two roofs that touch are one building, the third stands apart.
            assert_eq!(part.features.len(), 2);
            let log = fetcher.log.borrow().clone();
            assert_eq!(log.len(), 1, "{log:?}");
            assert!(log[0].contains("srsName=EPSG:25832"), "{log:?}");
            assert!(log[0].contains("EPSG:25832&bbox="), "{log:?}");
        }

        #[test]
        fn an_answer_of_vienna_as_long_as_its_cap_is_an_error() {
            // The request names `maxFeatures`: an answer of that length may be cut there.
            let fetcher = MapFetcher::default();
            let one = json!({"type": "Feature", "geometry": null, "properties": {"LAYER": "x"}});
            fetcher.insert_prefix(WIEN_WFS, collection(&vec![one; WIEN_MAX_FEATURES]));
            let error = run(&fetcher, 48.2082, 16.3738, Crs::Utm33, false)
                .unwrap_err()
                .to_string();
            assert!(error.contains("200000 objects"), "{error}");
            assert!(error.contains(WIEN_WFS), "{error}");
        }

        #[test]
        fn the_buildings_of_vienna_are_asked_in_zone_33_and_only_buildings_stay() {
            let c = Crs::Utm33.forward(LatLon {
                lat: 48.2082,
                lon: 16.3738,
            });
            let wien = |layer: &str, x: f64| {
                let mut f = roof(c.easting + x, c.northing);
                f["properties"] = json!({"LAYER": layer});
                f
            };
            let fetcher = MapFetcher::default();
            fetcher.insert_prefix(
                WIEN_WFS,
                collection(&[
                    wien(WIEN_BUILDING, 0.0),
                    wien("Flugdach", 50.0),
                    wien(WIEN_BUILDING, 100.0),
                ]),
            );
            let part = run(&fetcher, 48.2082, 16.3738, Crs::Utm33, false).unwrap();
            assert_eq!(part.features.len(), 2);
            assert!(
                part.features
                    .iter()
                    .all(|f| f["properties"]["oid"].as_str().unwrap().starts_with("ATWI"))
            );
            let log = fetcher.log.borrow().clone();
            assert!(log[0].contains("srsName=EPSG:25833"), "{log:?}");
        }

        fn bev_house(id: &str, x: f64, y: f64, deleted: &str) -> Value {
            let mut f = roof(x, y);
            f["id"] = json!(id);
            f["properties"] = json!({"OBJECTID": 1, "DEL_FLAG": deleted});
            f
        }

        #[test]
        fn a_map_outside_the_two_states_asks_the_bev_and_leaves_out_what_it_deleted() {
            let c = Crs::Utm33.forward(LatLon {
                lat: 47.8095,
                lon: 13.0550,
            });
            let fetcher = MapFetcher::default();
            fetcher.insert_prefix(
                BEV_WMS,
                collection(&[
                    bev_house("BWK_8100_BAUWERK_F.1", c.easting, c.northing, "Nein"),
                    bev_house("BWK_8100_BAUWERK_F.2", c.easting + 100.0, c.northing, "Ja"),
                    bev_house(
                        "BWK_8100_BAUWERK_F.3",
                        c.easting + 200.0,
                        c.northing,
                        "Nein",
                    ),
                ]),
            );
            let part = run(&fetcher, 47.8095, 13.0550, Crs::Utm33, false).unwrap();
            assert_eq!(part.crs, Crs::Utm33);
            assert_eq!(part.features.len(), 2);
            assert!(
                part.features
                    .iter()
                    .all(|f| f["properties"]["oid"].as_str().unwrap().starts_with("ATBV"))
            );
            let log = fetcher.log.borrow().clone();
            assert_eq!(log.len(), 1, "{log:?}");
            assert!(log[0].contains("layers=BWK_8100_BAUWERK_F"), "{log:?}");
            assert!(
                log[0].contains("format=application/json;type=geojson"),
                "{log:?}"
            );
            assert!(log[0].contains("srs=EPSG:25833&bbox="), "{log:?}");
        }

        #[test]
        fn a_large_map_is_asked_in_windows_and_a_building_two_answers_share_is_kept_once() {
            let c = Crs::Utm33.forward(LatLon {
                lat: 47.8095,
                lon: 13.0550,
            });
            let fetcher = MapFetcher::default();
            // Every window gets the same two buildings: the ids make them one set.
            fetcher.insert_prefix(
                BEV_WMS,
                collection(&[
                    bev_house("BWK_8100_BAUWERK_F.1", c.easting, c.northing, "Nein"),
                    bev_house(
                        "BWK_8100_BAUWERK_F.2",
                        c.easting + 100.0,
                        c.northing,
                        "Nein",
                    ),
                ]),
            );
            let part = run_sized(&fetcher, 47.8095, 13.0550, Crs::Utm33, false, 3_000.0).unwrap();
            assert_eq!(part.features.len(), 2);
            // 6 km and the edge: two windows on a side.
            assert_eq!(fetcher.log.borrow().len(), 4);
        }

        #[test]
        fn a_bev_window_that_fails_is_an_error() {
            let fetcher = MapFetcher::default();
            assert!(run(&fetcher, 47.8095, 13.0550, Crs::Utm33, false).is_err());
        }

        #[test]
        fn the_windows_of_the_bev_cover_the_area_and_its_edge() {
            let area = BoundingBox {
                min_e: 0.0,
                min_n: 0.0,
                max_e: 1_000.0,
                max_n: 1_000.0,
            };
            let one = bev_windows(&area);
            assert_eq!(one.len(), 1);
            assert_eq!(
                (one[0].min_e, one[0].min_n, one[0].max_e, one[0].max_n),
                (-400.0, -400.0, 1_400.0, 1_400.0)
            );
            let wide = BoundingBox {
                max_e: 7_000.0,
                ..area
            };
            let windows = bev_windows(&wide);
            assert_eq!(windows.len(), 2);
            assert_eq!((windows[0].min_e, windows[0].max_e), (-400.0, 4_000.0));
            assert_eq!((windows[1].min_e, windows[1].max_e), (3_600.0, 7_400.0));
            // The windows overlap by twice the edge.
            assert_eq!(windows[0].max_e - windows[1].min_e, 2.0 * BEV_EDGE_M);
            assert!(
                windows
                    .iter()
                    .all(|w| w.min_n == -400.0 && w.max_n == 1_400.0)
            );
        }

        #[test]
        fn the_url_of_the_bev_asks_the_layer_in_the_crs_of_the_map() {
            let window = BoundingBox {
                min_e: 1.0,
                min_n: 2.0,
                max_e: 3.0,
                max_n: 4.0,
            };
            let url = bev_url(&window, 25832);
            assert!(url.starts_with("https://data.bev.gv.at/geoserver/BEVdataDLM/wms?"));
            assert!(url.contains("request=GetMap&layers=BWK_8100_BAUWERK_F&styles=&format="));
            assert!(
                url.contains("&srs=EPSG:25832&bbox=1,2,3,4&width=512&height=512"),
                "{url}"
            );
        }

        #[test]
        fn a_service_that_fails_is_an_error() {
            let fetcher = MapFetcher::default();
            assert!(run(&fetcher, 47.2692, 11.4041, Crs::Utm32, false).is_err());
        }

        #[test]
        fn the_land_use_is_left_to_openstreetmap() {
            let fetcher = MapFetcher::default();
            let part = run(&fetcher, 47.2692, 11.4041, Crs::Utm32, true).unwrap();
            assert!(part.features.is_empty());
            assert_eq!(part.crs, Crs::Utm32);
            assert!(fetcher.log.borrow().is_empty());
        }
    }
}
