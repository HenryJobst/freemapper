// SPDX-License-Identifier: AGPL-3.0-or-later

//! Spain's national and regional INSPIRE building WFSes. Fetches use squares of up to 300 m
//! at two requests a second. Only footprints and their use are kept, in the schema the engine
//! reads (ALKIS "vereinfacht"). The raw GML is never stored, as the national Catastro licence
//! forbids redistributing it.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource, FetchArea};
use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::fetch::{Fetcher, get_with_attempts, one_line};
use freemapper_adapter_api::note;
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::ogc_api::reproject_feature;
use geo::{Contains, Intersects};
use geo_types::{LineString, MultiPolygon, Polygon, Rect};
use serde_json::json;

/// The WFS of the buildings of the Catastro.
pub const WFS_URL: &str = "https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx";

/// The side of a tile (metres): a box of 1 km takes the service 30 s or more, one of 2 km it
/// refuses.
pub const TILE_M: f64 = 300.0;

/// The shortest time between two requests: at most two a second.
pub const PACE: Duration = Duration::from_millis(500);

/// Attempts per tile: the first and one retry.
const ATTEMPTS: u32 = 2;

/// What the `gml:id` of every building of the Catastro starts with; the ids are the objects' ids.
pub const OBJECT_ID_PREFIX: &str = "ES.SDGC.BU";

/// The credit of the buildings. The licence of the Catastro prescribes no wording, and a product
/// made from its data must not call itself "cartografía catastral" or "información catastral".
pub const CREDIT: &str = "Edificios: © Dirección General del Catastro";

/// The megabytes the answers of the WFS take per km² of a map: a tile of 300 m took 167 kB in
/// the old town of Segovia and 0.8 MB in a city centre (`docs/regions/spain-reference.md`).
pub const MB_PER_KM2: f64 = 2.0;

/// The `gebnutzbez` of a building, as the build reads it.
const BUILDING: &str = "Gebäude";

/// The tiles of at most [`TILE_M`] a side that cover `bbox`, from its south-west corner, without
/// overlap; the last row and column are cut at the box.
pub fn tiles(bbox: &BoundingBox) -> Vec<BoundingBox> {
    let steps = |from: f64, to: f64| -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        let mut at = from;
        while at < to {
            let next = (at + TILE_M).min(to);
            out.push((at, next));
            at = next;
        }
        out
    };
    let columns = steps(bbox.min_e, bbox.max_e);
    steps(bbox.min_n, bbox.max_n)
        .into_iter()
        .flat_map(|(min_n, max_n)| {
            columns.iter().map(move |&(min_e, max_e)| BoundingBox {
                min_e,
                min_n,
                max_e,
                max_n,
            })
        })
        .collect()
}

/// The EPSG code the buildings of a map in `crs` are asked in: its own (ETRS89 / UTM 29 to 31)
/// on the mainland and the Balearic Islands, WGS 84 / UTM 28 (EPSG:32628) on the Canary Islands,
/// where the service finds nothing for 25828 or 4083. The answer is read as metres of the map:
/// the two datums differ by about a metre there (`docs/regions/spain-reference.md`).
pub fn request_epsg(crs: Crs) -> u32 {
    match crs {
        Crs::Utm28 => 32628,
        _ => crs.epsg(),
    }
}

/// The request for the buildings of `tile`, in the projected CRS `crs_epsg` ([`request_epsg`]:
/// 25829, 25830, 25831 or 32628). The service wants `version=2` and the CRS after the four numbers
/// of the box.
pub fn tile_url(tile: &BoundingBox, crs_epsg: u32) -> String {
    format!(
        "{WFS_URL}?service=wfs&version=2&request=getfeature&typenames=bu:Building\
         &srsname=EPSG::{crs_epsg}&bbox={},{},{},{},urn:ogc:def:crs:EPSG::{crs_epsg}",
        tile.min_e.floor(),
        tile.min_n.floor(),
        tile.max_e.ceil(),
        tile.max_n.ceil()
    )
}

/// An INSPIRE building: its identifier, footprint, and use and condition as the
/// INSPIRE code lists name them (`1_residential`, `functional`, `ruin`).
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    pub id: String,
    pub footprint: MultiPolygon<f64>,
    pub current_use: Option<String>,
    pub condition: Option<String>,
}

/// The text of `gml`: ISO-8859-1 as the service declares it, else UTF-8.
fn decode(gml: &[u8]) -> String {
    let head = String::from_utf8_lossy(&gml[..gml.len().min(200)]).to_ascii_lowercase();
    if head.contains("iso-8859-1") || head.contains("latin1") {
        gml.iter().map(|&b| char::from(b)).collect()
    } else {
        String::from_utf8_lossy(gml).into_owned()
    }
}

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or_default().to_string()
}

/// One building while it is read.
#[derive(Default)]
struct Reading {
    id: String,
    /// Rings of each polygon: the exterior first, then the holes.
    polygons: Vec<Vec<Vec<(f64, f64)>>>,
    current_use: Option<String>,
    condition: Option<String>,
    bizkaia_id: Option<String>,
}

impl Reading {
    fn set_code(&mut self, field: &str, value: &str) {
        let target = match field {
            "currentUse" => &mut self.current_use,
            "conditionOfConstruction" => &mut self.condition,
            _ => return,
        };
        if target.is_none() && !value.trim().is_empty() {
            *target = Some(value.trim().to_owned());
        }
    }

    fn finish(self) -> Option<Building> {
        let polygons: Vec<Polygon<f64>> = self
            .polygons
            .into_iter()
            .filter_map(|rings| {
                let mut rings = rings.into_iter().filter(|r| r.len() >= 4);
                let exterior = LineString::from(rings.next()?);
                Some(Polygon::new(
                    exterior,
                    rings.map(LineString::from).collect(),
                ))
            })
            .collect();
        (!polygons.is_empty()).then_some(Building {
            id: self.bizkaia_id.unwrap_or(self.id),
            footprint: MultiPolygon(polygons),
            current_use: self.current_use,
            condition: self.condition,
        })
    }
}

/// The buildings of one answer of the WFS. An exception report (with its text), a box the
/// service finds too large and anything that is not a feature collection are errors.
pub fn parse_buildings(gml: &[u8]) -> Result<Vec<Building>, String> {
    use quick_xml::events::Event;
    let text = decode(gml);
    if text.contains("ExceptionReport") {
        let detail = text
            .split("ExceptionText>")
            .nth(1)
            .and_then(|rest| rest.split("</").next())
            .unwrap_or(&text);
        return Err(format!(
            "the building service refused the request: {}",
            one_line(detail.trim(), 200)
        ));
    }
    if text.contains("Area of extension out of limits") {
        return Err(
            "the building service refused the request: Area of extension out of limits".into(),
        );
    }
    let refused = || {
        format!(
            "the building service answer is not a feature collection: {}",
            one_line(text.trim_start(), 80)
        )
    };
    let mut reader = quick_xml::Reader::from_str(&text);
    let mut path: Vec<String> = Vec::new();
    let mut root_seen = false;
    let mut current: Option<Reading> = None;
    // The depth of the feature element, and the dimension of the open `posList`.
    let mut feature_depth = 0;
    let mut dimension = 2;
    let mut buf = String::new();
    let mut out = Vec::new();
    loop {
        let event = reader.read_event().map_err(|e| format!("GML: {e}"))?;
        match event {
            Event::Start(e) | Event::Empty(e) if !root_seen => {
                if local(e.name().as_ref()) != "FeatureCollection" {
                    return Err(refused());
                }
                let mut matched = None;
                let mut returned = None;
                let mut has_next = false;
                for attr in e.attributes().flatten() {
                    match attr.key.as_ref() {
                        "numberMatched" => matched = attr.value.parse::<usize>().ok(),
                        "numberReturned" => returned = attr.value.parse::<usize>().ok(),
                        "next" => has_next = !attr.value.trim().is_empty(),
                        _ => {}
                    }
                }
                if has_next || matches!((matched, returned), (Some(m), Some(r)) if m > r) {
                    return Err("the building service returned an incomplete tile".into());
                }
                root_seen = true;
                path.push("FeatureCollection".into());
            }
            Event::Start(e) => {
                let name = local(e.name().as_ref());
                if current.is_none()
                    && path
                        .last()
                        .is_some_and(|p| p == "member" || p == "featureMember")
                {
                    let id = e
                        .attributes()
                        .flatten()
                        .find_map(|a| (local(a.key.as_ref()) == "id").then(|| a.value.to_string()));
                    if let Some(id) = id {
                        current = Some(Reading {
                            id,
                            ..Reading::default()
                        });
                        feature_depth = path.len() + 1;
                    }
                }
                if let Some(reading) = current.as_mut() {
                    match name.as_str() {
                        "exterior" => reading.polygons.push(vec![Vec::new()]),
                        "interior" => {
                            if let Some(polygon) = reading.polygons.last_mut() {
                                polygon.push(Vec::new());
                            }
                        }
                        "posList" => {
                            dimension = e
                                .attributes()
                                .flatten()
                                .find(|a| local(a.key.as_ref()) == "srsDimension")
                                .and_then(|a| a.value.parse().ok())
                                .unwrap_or(2);
                        }
                        _ => {}
                    }
                }
                buf.clear();
                path.push(name);
            }
            Event::Empty(e) => {
                let name = local(e.name().as_ref());
                if let Some(reading) = current.as_mut()
                    && matches!(name.as_str(), "currentUse" | "conditionOfConstruction")
                {
                    let mut title = None;
                    let mut href = None;
                    for attribute in e.attributes().flatten() {
                        match attribute.key.as_ref() {
                            "xlink:title" if !attribute.value.trim().is_empty() => {
                                title = Some(attribute.value)
                            }
                            "xlink:href" => href = Some(attribute.value),
                            _ => {}
                        }
                    }
                    if let Some(code) = title
                        .as_deref()
                        .or_else(|| href.as_deref()?.trim_end_matches('/').rsplit('/').next())
                    {
                        reading.set_code(&name, code);
                    }
                }
            }
            Event::Text(t) => buf.push_str(t.as_ref()),
            Event::CData(t) => buf.push_str(&t.into_inner()),
            Event::End(_) => {
                let Some(name) = path.pop() else { continue };
                if let Some(reading) = current.as_mut() {
                    match name.as_str() {
                        "posList" => {
                            // A list that does not read whole fails the answer: with one token
                            // left out every later pair would be an easting with the northing
                            // of the next position.
                            let numbers: Option<Vec<f64>> = buf
                                .split_ascii_whitespace()
                                .map(|token| token.parse().ok().filter(|n: &f64| n.is_finite()))
                                .collect();
                            let dimension = dimension.max(2);
                            let Some(numbers) =
                                numbers.filter(|numbers| numbers.len().is_multiple_of(dimension))
                            else {
                                return Err(format!(
                                    "the building {} has a position list that cannot be read: {}",
                                    one_line(&reading.id, 80),
                                    one_line(buf.trim(), 80)
                                ));
                            };
                            if let Some(ring) =
                                reading.polygons.last_mut().and_then(|p| p.last_mut())
                            {
                                ring.extend(numbers.chunks_exact(dimension).map(|c| (c[0], c[1])));
                            }
                        }
                        "currentUse" | "conditionOfConstruction" => {
                            reading.set_code(&name, &buf);
                        }
                        "localId"
                            if reading.id.starts_with("BuildingS.")
                                && path.last().is_some_and(|p| p == "Identifier")
                                && !buf.trim().is_empty() =>
                        {
                            reading.bizkaia_id = Some(format!("ES.BFA.BU.{}", buf.trim()));
                        }
                        _ => {}
                    }
                    if path.len() + 1 == feature_depth {
                        out.extend(current.take().and_then(Reading::finish));
                    }
                }
                buf.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !root_seen {
        return Err(refused());
    }
    Ok(out)
}

/// The function of a building as ALKIS words it, from its INSPIRE use code.
fn function(current_use: Option<&str>) -> &'static str {
    match current_use {
        Some(
            "residential"
            | "individualResidence"
            | "collectiveResidence"
            | "individual residence"
            | "collective residence",
        ) => "Wohngebäude",
        Some("industrial") => "Industriegebäude",
        Some(
            "agriculture"
            | "commerceAndServices"
            | "commerce and services"
            | "office"
            | "trade"
            | "retail",
        ) => "Gebäude für Wirtschaft und Gewerbe",
        Some(u) if u.starts_with("1_") => "Wohngebäude",
        Some(u) if u.starts_with("3_") => "Industriegebäude",
        Some(u) if u.starts_with("2_") || u.starts_with("4_") => {
            "Gebäude für Wirtschaft und Gewerbe"
        }
        _ => "Sonstiges Gebäude",
    }
}

/// The buildings as the engine reads them; ruins are left out.
pub fn buildings(found: &[Building], crs: freemapper_georef::crs::Crs) -> AlkisPart {
    let features = found
        .iter()
        .filter(|b| b.condition.as_deref() != Some("ruin"))
        .map(|b| {
            let polygons: Vec<Vec<Vec<[f64; 2]>>> = b
                .footprint
                .0
                .iter()
                .map(|p| {
                    std::iter::once(p.exterior())
                        .chain(p.interiors())
                        .map(|ring| ring.coords().map(|c| [c.x, c.y]).collect())
                        .collect()
                })
                .collect();
            json!({
                "type": "Feature",
                "id": b.id,
                "geometry": {"type": "MultiPolygon", "coordinates": polygons},
                "properties": {
                    "oid": b.id,
                    "gebnutzbez": BUILDING,
                    "funktion": function(b.current_use.as_deref()),
                },
            })
        })
        .collect();
    AlkisPart { features, crs }
}

/// Keeps requests [`PACE`] apart.
pub struct Pacer<'a> {
    last: Option<Instant>,
    sleep: &'a mut dyn FnMut(Duration),
}

impl<'a> Pacer<'a> {
    pub fn new(sleep: &'a mut dyn FnMut(Duration)) -> Self {
        Self { last: None, sleep }
    }

    /// Waits until [`PACE`] has passed since the last call.
    pub fn wait(&mut self) {
        if let Some(last) = self.last {
            let passed = last.elapsed();
            if passed < PACE {
                (self.sleep)(PACE - passed);
            }
        }
        self.last = Some(Instant::now());
    }
}

/// Whether `error` says only that a tile could not be read (the service did not answer or
/// refused the box), so that the others are still worth asking.
fn tile_failed(error: &FetchError) -> bool {
    matches!(
        error,
        FetchError::Http { .. } | FetchError::NotFound(_) | FetchError::TooLarge { .. }
    )
}

/// The buildings of every tile of `bbox`, each kept once. A tile is asked twice at most; tiles
/// that still fail give one warning with their share, every tile failing is the last error, and
/// tiles that all answer empty give no building.
pub fn fetch_buildings(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    epsg: u32,
    pacer: &mut Pacer<'_>,
    progress: &mut dyn FnMut(freemapper_adapter_api::note::Note),
) -> Result<Vec<Building>, FetchError> {
    fetch_tiles(
        fetcher,
        tiles(bbox).iter().map(|tile| tile_url(tile, epsg)),
        "Catastro",
        pacer,
        progress,
    )
}

fn fetch_tiles(
    fetcher: &dyn Fetcher,
    urls: impl IntoIterator<Item = String>,
    cadastre: &str,
    pacer: &mut Pacer<'_>,
    progress: &mut dyn FnMut(note::Note),
) -> Result<Vec<Building>, FetchError> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut total = 0_usize;
    let mut failed = 0;
    let mut last_error = None;
    for url in urls {
        total += 1;
        pacer.wait();
        let answer = get_with_attempts(fetcher, &url, ATTEMPTS, |body| {
            parse_buildings(body).map_err(|message| FetchError::Http {
                url: url.clone(),
                message,
            })
        });
        match answer {
            Ok(found) => out.extend(found.into_iter().filter(|b| seen.insert(b.id.clone()))),
            Err(error) if tile_failed(&error) => {
                failed += 1;
                last_error = Some(error);
            }
            Err(error) => return Err(error),
        }
    }
    if failed == total
        && let Some(error) = last_error
    {
        return Err(error);
    }
    if failed > 0 {
        let percent = (failed * 100).div_ceil(total);
        progress(note!(
            in crate::messages::NOTES, "warning-catastro-tiles-missing",
            percent = percent,
            cadastre = cadastre
        ));
    }
    Ok(out)
}

/// A regional INSPIRE building dataset and its WFS.
pub(crate) struct RegionalService {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub typename: &'static str,
    pub id_prefix: &'static str,
    pub credit: &'static str,
    pub mb_per_km2: f64,
}

pub(crate) const REGIONAL_SERVICES: [RegionalService; 4] = [
    RegionalService {
        id: "navarra",
        name: "Navarra",
        url: "https://inspire.navarra.es/services/BU/wfs",
        typename: "BU:Building",
        id_prefix: "ES.RRTN.BU.",
        credit: "Edificios: Servicio proporcionado por el Gobierno de Navarra. (CC BY 4.0)",
        mb_per_km2: 15.0,
    },
    RegionalService {
        id: "araba",
        name: "Araba/Álava",
        url: "https://geo.araba.eus/WFS_INSPIRE_BU",
        typename: "INSPIRE_BU:BU.Building",
        id_prefix: "BU.Building.ES.AFA.BU.",
        credit: "Edificios: © Diputación Foral de Álava (CC BY 4.0)",
        mb_per_km2: 10.0,
    },
    RegionalService {
        id: "gipuzkoa",
        name: "Gipuzkoa",
        url: "https://b5m.gipuzkoa.eus/inspire/wfs/gipuzkoa_wfs_bu",
        typename: "bu-ext2d:Building",
        id_prefix: "ES.GFA.BU.",
        credit: "Edificios: © Diputación Foral de Gipuzkoa, https://b5m.gipuzkoa.eus (CC BY 4.0)",
        mb_per_km2: 32.0,
    },
    RegionalService {
        id: "bizkaia",
        name: "Bizkaia",
        url: "https://geo.bizkaia.eus/arcgisserverinspire/rest/services/Catastro/Buildings/MapServer/exts/InspireFeatureDownload/service",
        typename: "bu-core2d:Building",
        id_prefix: "ES.BFA.BU.",
        credit: "Edificios: © Diputación Foral de Bizkaia (CC BY 4.0)",
        mb_per_km2: 10.0,
    },
];

impl RegionalService {
    pub(crate) fn tile_url(&self, tile: &BoundingBox, crs: Crs) -> Result<String, FetchError> {
        let mut min_lat = f64::INFINITY;
        let mut min_lon = f64::INFINITY;
        let mut max_lat = f64::NEG_INFINITY;
        let mut max_lon = f64::NEG_INFINITY;
        for easting in [tile.min_e, tile.max_e] {
            for northing in [tile.min_n, tile.max_n] {
                let p = crs
                    .inverse(ProjectedPoint { easting, northing })
                    .ok_or_else(|| FetchError::Http {
                        url: self.url.to_owned(),
                        message: "unable to convert the tile to EPSG:4326".to_owned(),
                    })?;
                min_lat = min_lat.min(p.lat);
                min_lon = min_lon.min(p.lon);
                max_lat = max_lat.max(p.lat);
                max_lon = max_lon.max(p.lon);
            }
        }
        Ok(format!(
            "{}?service=WFS&version=2.0.0&request=GetFeature&typeNames={}\
             &srsName=urn:ogc:def:crs:EPSG::25830&bbox={},{},{},{},urn:ogc:def:crs:EPSG::4326",
            self.url,
            self.typename,
            (min_lat * 1e7).floor() / 1e7,
            (min_lon * 1e7).floor() / 1e7,
            (max_lat * 1e7).ceil() / 1e7,
            (max_lon * 1e7).ceil() / 1e7,
        ))
    }
}

fn routing_rect(tile: &BoundingBox, crs: Crs) -> Rect<f64> {
    let tile = if crs == Crs::Utm33 {
        *tile
    } else {
        let corners = [
            (tile.min_e, tile.min_n),
            (tile.min_e, tile.max_n),
            (tile.max_e, tile.min_n),
            (tile.max_e, tile.max_n),
        ];
        let mut projected = corners.into_iter().filter_map(|(easting, northing)| {
            Crs::Utm33.reproject(crs, ProjectedPoint { easting, northing })
        });
        let Some(first) = projected.next() else {
            return Rect::new((tile.min_e, tile.min_n), (tile.max_e, tile.max_n));
        };
        projected.fold(
            BoundingBox {
                min_e: first.easting,
                max_e: first.easting,
                min_n: first.northing,
                max_n: first.northing,
            },
            |b, p| BoundingBox {
                min_e: b.min_e.min(p.easting),
                min_n: b.min_n.min(p.northing),
                max_e: b.max_e.max(p.easting),
                max_n: b.max_n.max(p.northing),
            },
        )
    };
    // Allow for simplification of the embedded provincial outlines.
    let tile = tile.buffered(4.0);
    Rect::new((tile.min_e, tile.min_n), (tile.max_e, tile.max_n))
}

/// The Spanish building services. The engine puts the fetcher behind the policy of the adapter
/// before it asks (ADR 0322).
pub struct EsCadastre {
    /// How a pause between two requests is waited out (a sleep; a no-op in tests).
    pub sleep: fn(Duration),
    /// Provincial outlines in EPSG:25833, in the same order as the services.
    pub(crate) regional_outlines: Vec<MultiPolygon<f64>>,
    foral_area: MultiPolygon<f64>,
}

impl EsCadastre {
    pub(crate) fn new(regional_outlines: Vec<MultiPolygon<f64>>) -> Self {
        Self {
            sleep: std::thread::sleep,
            foral_area: geo::algorithm::unary_union(&regional_outlines),
            regional_outlines,
        }
    }

    pub(crate) fn services_for<'a>(
        &'a self,
        rect: &'a Rect<f64>,
    ) -> (bool, impl Iterator<Item = &'a RegionalService>) {
        let national = !self.foral_area.contains(&rect.to_polygon());
        let regional = self
            .regional_outlines
            .iter()
            .zip(&REGIONAL_SERVICES)
            .filter_map(move |(area, service)| area.intersects(rect).then_some(service));
        (national, regional)
    }
}

impl AlkisSource for EsCadastre {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        let fetcher = env.fetcher;
        let mut sleep = self.sleep;
        let mut pacer = Pacer::new(&mut sleep);
        let mut national = Vec::new();
        let mut regional = std::collections::BTreeMap::<&str, Vec<String>>::new();
        for tile in tiles(&area.bbox) {
            let rect = routing_rect(&tile, area.crs);
            let (ask_national, services) = self.services_for(&rect);
            if ask_national {
                national.push(tile);
            }
            for service in services {
                regional
                    .entry(service.id)
                    .or_default()
                    .push(service.tile_url(&tile, area.crs)?);
            }
        }
        let national = fetch_tiles(
            fetcher,
            national
                .iter()
                .map(|tile| tile_url(tile, request_epsg(area.crs))),
            "Catastro",
            &mut pacer,
            &mut *env.progress,
        )?;
        let mut part = buildings(&national, area.crs);
        for service in &REGIONAL_SERVICES {
            if let Some(urls) = regional.remove(service.id) {
                let found =
                    fetch_tiles(fetcher, urls, service.name, &mut pacer, &mut *env.progress)?;
                part.features.extend(
                    buildings(&found, Crs::Utm30)
                        .features
                        .into_iter()
                        .map(|feature| reproject_feature(feature, Crs::Utm30, area.crs)),
                );
            }
        }
        Ok(part)
    }

    /// The land use comes from OpenStreetMap: the cadastre has none in this stage.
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
    use freemapper_adapter_api::cache::CacheDir;
    use freemapper_adapter_api::fetch::FetchMode;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::note::Note;
    use freemapper_adapter_api::policy::{PolicyFetcher, UrlPolicy};
    use freemapper_adapter_api::registry::Registry;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo::Area;

    #[test]
    fn a_collection_that_reports_more_features_is_not_a_complete_tile() {
        for attributes in [r#"numberMatched="2" numberReturned="1""#, r#"next="more""#] {
            let gml = format!("<FeatureCollection {attributes}/>");
            assert!(
                parse_buildings(gml.as_bytes())
                    .unwrap_err()
                    .contains("incomplete tile")
            );
        }
    }

    #[test]
    fn regional_cadastres_supply_footprints_ids_and_uses() {
        for (gml, id, usage, function_name) in [
            (
                include_bytes!("../tests/fixtures/nav.gml").as_slice(),
                "ES.RRTN.BU.201010509A",
                "collective residence",
                "Wohngebäude",
            ),
            (
                include_bytes!("../tests/fixtures/ala.gml").as_slice(),
                "BU.Building.ES.AFA.BU.596007960B0008",
                "residential",
                "Wohngebäude",
            ),
            (
                include_bytes!("../tests/fixtures/gip.gml").as_slice(),
                "ES.GFA.BU.572606",
                "commerceAndServices",
                "Gebäude für Wirtschaft und Gewerbe",
            ),
            (
                include_bytes!("../tests/fixtures/biz.gml").as_slice(),
                "ES.BFA.BU.48.020.1617.03002.01.001",
                "office",
                "Gebäude für Wirtschaft und Gewerbe",
            ),
        ] {
            let found = parse_buildings(gml).unwrap();
            assert_eq!(found.len(), 1, "{id}");
            assert_eq!(found[0].id, id);
            assert_eq!(found[0].current_use.as_deref(), Some(usage));
            assert_eq!(found[0].condition.as_deref(), Some("functional"));
            assert!(found[0].footprint.unsigned_area() > 0.0);
            let part = buildings(&found, Crs::Utm30);
            assert_eq!(part.features[0]["properties"]["funktion"], function_name);
        }
    }

    #[test]
    fn a_blank_xlink_title_uses_the_industrial_code_from_the_link() {
        let gml = include_str!("../tests/fixtures/gip.gml").replace(
            "xlink:href=\"http://inspire.ec.europa.eu/codelist/CurrentUseValue/commerceAndServices\"",
            "xlink:title=\"   \" xlink:href=\"http://inspire.ec.europa.eu/codelist/CurrentUseValue/industrial\"",
        );
        let found = parse_buildings(gml.as_bytes()).unwrap();
        assert_eq!(found[0].current_use.as_deref(), Some("industrial"));
        assert_eq!(
            buildings(&found, Crs::Utm30).features[0]["properties"]["funktion"],
            "Industriegebäude"
        );
    }

    fn bbox(width: f64, height: f64) -> BoundingBox {
        BoundingBox {
            min_e: 406_000.0,
            min_n: 4_531_000.0,
            max_e: 406_000.0 + width,
            max_n: 4_531_000.0 + height,
        }
    }

    /// A building of the INSPIRE schema with a square footprint of `side` metres at `x`, `y`,
    /// and a square hole of 2 m in it when `hole`.
    fn member(id: &str, x: f64, y: f64, side: f64, hole: bool, current_use: &str) -> String {
        let ring = |x: f64, y: f64, s: f64| {
            format!(
                "{x} {y} {} {y} {} {} {x} {} {x} {y}",
                x + s,
                x + s,
                y + s,
                y + s
            )
        };
        let interior = if hole {
            format!(
                "<gml:interior><gml:LinearRing><gml:posList srsDimension=\"2\" count=\"5\">{}\
                 </gml:posList></gml:LinearRing></gml:interior>",
                ring(x + 1.0, y + 1.0, 2.0)
            )
        } else {
            String::new()
        };
        format!(
            "<wfs:member><bu-ext2d:Building gml:id=\"{id}\">\
             <bu-core2d:conditionOfConstruction>functional</bu-core2d:conditionOfConstruction>\
             <bu-core2d:geometry><bu-core2d:BuildingGeometry><bu-core2d:geometry>\
             <gml:Surface gml:id=\"Surface_{id}\" srsName=\"urn:ogc:def:crs:EPSG::25830\">\
             <gml:patches><gml:PolygonPatch><gml:exterior><gml:LinearRing>\
             <gml:posList srsDimension=\"2\" count=\"5\">{}</gml:posList></gml:LinearRing>\
             </gml:exterior>{interior}</gml:PolygonPatch></gml:patches></gml:Surface>\
             </bu-core2d:geometry></bu-core2d:BuildingGeometry></bu-core2d:geometry>\
             <bu-ext2d:currentUse>{current_use}</bu-ext2d:currentUse>\
             <bu-ext2d:informationSystemName>CA\u{F1}ADA</bu-ext2d:informationSystemName>\
             </bu-ext2d:Building></wfs:member>",
            ring(x, y, side)
        )
    }

    /// An answer of the WFS in ISO-8859-1 with `members`.
    fn collection(members: &[String]) -> Vec<u8> {
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\
             <gml:FeatureCollection xmlns:gml=\"http://www.opengis.net/gml/3.2\" \
             xmlns:wfs=\"http://www.opengis.net/wfs/2.0\" \
             xmlns:bu-core2d=\"http://inspire.jrc.ec.europa.eu/schemas/bu-core2d/2.0\" \
             xmlns:bu-ext2d=\"http://inspire.jrc.ec.europa.eu/schemas/bu-ext2d/2.0\" \
             gml:id=\"ES.SDGC.BU\">{}</gml:FeatureCollection>",
            members.concat()
        );
        // Latin-1: every char below U+0100 is one byte.
        text.chars()
            .map(|c| u8::try_from(u32::from(c)).unwrap())
            .collect()
    }

    /// A building outside a member (here in `additionalObjects`) is not a feature of the answer;
    /// catches `&&` turned into `||` where `parse_buildings` starts a feature.
    #[test]
    fn only_the_members_are_read_as_buildings() {
        let outside = member("ES.SDGC.BU.x", 0.0, 0.0, 10.0, false, "1_residential")
            .replace("wfs:member>", "wfs:additionalObjects>");
        let inside = member("ES.SDGC.BU.y", 50.0, 0.0, 10.0, false, "1_residential");
        let found = parse_buildings(&collection(&[outside, inside])).unwrap();
        let ids: Vec<&str> = found.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["ES.SDGC.BU.y"]);
    }

    /// Two buildings in one member are two buildings: the first ends with its own element, not
    /// with the member; catches `+` turned into `*` in the depth of the feature in
    /// `parse_buildings`.
    #[test]
    fn two_buildings_in_one_member_are_read_apart() {
        let first = member("ES.SDGC.BU.a", 0.0, 0.0, 10.0, false, "1_residential");
        let second = member("ES.SDGC.BU.b", 50.0, 0.0, 10.0, false, "3_industrial");
        let both = format!(
            "{}{}",
            first.strip_suffix("</wfs:member>").unwrap(),
            second.strip_prefix("<wfs:member>").unwrap()
        );
        let found = parse_buildings(&collection(&[both])).unwrap();
        let ids: Vec<&str> = found.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, ["ES.SDGC.BU.a", "ES.SDGC.BU.b"]);
        assert_eq!(found[1].current_use.as_deref(), Some("3_industrial"));
        assert!((found[0].footprint.unsigned_area() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn the_tiles_cover_the_box_without_overlap_and_none_is_larger_than_300_m() {
        let b = bbox(1000.0, 700.0);
        let tiles = tiles(&b);
        assert_eq!(tiles.len(), 12);
        let area: f64 = tiles.iter().map(|t| t.width() * t.height()).sum();
        assert!((area - 700_000.0).abs() < 1e-6, "{area}");
        for t in &tiles {
            assert!(t.width() <= TILE_M && t.height() <= TILE_M, "{t:?}");
            assert!(t.min_e >= b.min_e && t.max_e <= b.max_e);
            assert!(t.min_n >= b.min_n && t.max_n <= b.max_n);
        }
        let columns: HashSet<u64> = tiles.iter().map(|t| t.min_e.to_bits()).collect();
        let rows: HashSet<u64> = tiles.iter().map(|t| t.min_n.to_bits()).collect();
        assert_eq!((columns.len(), rows.len()), (4, 3));
    }

    #[test]
    fn the_request_names_the_buildings_and_the_box_with_its_crs_after_the_numbers() {
        let url = tile_url(&bbox(300.0, 300.0), 25830);
        assert_eq!(
            url,
            "https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx?service=wfs&version=2\
             &request=getfeature&typenames=bu:Building&srsname=EPSG::25830\
             &bbox=406000,4531000,406300,4531300,urn:ogc:def:crs:EPSG::25830"
        );
        assert!(tile_url(&bbox(300.0, 300.0), 25831).contains("EPSG::25831&bbox="));
    }

    /// On the Canary Islands the service answers only in WGS 84 / UTM 28 (EPSG:32628); 25828 and
    /// 4083 give "No records founded" (probe of 2026-12-07). The other zones ask in their own.
    #[test]
    fn the_canary_islands_are_asked_in_wgs_84_and_the_rest_in_the_zone_of_the_map() {
        assert_eq!(request_epsg(Crs::Utm28), 32628);
        for crs in [Crs::Utm29, Crs::Utm30, Crs::Utm31] {
            assert_eq!(request_epsg(crs), crs.epsg(), "{crs:?}");
        }
    }

    /// A map in zone 28 asks every tile with `EPSG::32628` in `srsname` and in the box, and the
    /// buildings come back in the zone of the map.
    #[test]
    fn a_map_on_the_canary_islands_asks_in_32628_and_keeps_its_zone() {
        let tenerife = BoundingBox {
            min_e: 377_000.0,
            min_n: 3_149_500.0,
            max_e: 377_500.0,
            max_n: 3_149_800.0,
        };
        let fetcher = MapFetcher::default();
        let urls: Vec<String> = tiles(&tenerife)
            .iter()
            .map(|t| tile_url(t, 32628))
            .collect();
        assert_eq!(urls.len(), 2);
        for url in &urls {
            assert!(
                url.contains("&srsname=EPSG::32628&")
                    && url.ends_with(",urn:ogc:def:crs:EPSG::32628"),
                "{url}"
            );
            fetcher.insert(
                url,
                collection(&[member(
                    "ES.SDGC.BU.38038A",
                    377_010.0,
                    3_149_510.0,
                    10.0,
                    false,
                    "1_residential",
                )]),
            );
        }
        let source = EsCadastre {
            sleep: |_| {},
            ..EsCadastre::new(Vec::new())
        };
        // On the Canary Islands the fetch asks the host of the national cadastre alone.
        let policy = UrlPolicy::new(["ovc.catastro.meh.es"]).unwrap();
        let held = PolicyFetcher::new(&fetcher, &policy);
        let regions = Registry::default();
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let mut progress = |_: Note| {};
        let mut env = AdapterEnv {
            fetcher: &held,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let area = FetchArea {
            region_bbox: RegionBox::utm33(tenerife),
            crs: Crs::Utm28,
            bbox: tenerife,
        };
        let part = source.buildings(&mut env, &area).unwrap();
        assert_eq!(*fetcher.log.borrow(), urls);
        assert_eq!(part.crs, Crs::Utm28);
        assert_eq!(part.features.len(), 1);
        // The coordinates are taken as they come (32628 and 25828 differ by well under 2 m).
        let first = &part.features[0]["geometry"]["coordinates"][0][0][0];
        assert_eq!(first[0].as_f64(), Some(377_010.0));
        assert_eq!(first[1].as_f64(), Some(3_149_510.0));
    }

    #[test]
    fn two_buildings_are_read_one_with_its_hole_from_latin1() {
        let gml = collection(&[
            member("ES.SDGC.BU.1", 0.0, 0.0, 10.0, true, "1_residential"),
            member("ES.SDGC.BU.2", 20.0, 0.0, 5.0, false, "3_industrial"),
        ]);
        assert!(std::str::from_utf8(&gml).is_err(), "the fixture is Latin-1");
        let found = parse_buildings(&gml).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "ES.SDGC.BU.1");
        assert_eq!(found[0].footprint.0.len(), 1);
        assert_eq!(found[0].footprint.0[0].interiors().len(), 1);
        assert!((found[0].footprint.unsigned_area() - 96.0).abs() < 1e-9);
        assert_eq!(found[0].current_use.as_deref(), Some("1_residential"));
        assert_eq!(found[0].condition.as_deref(), Some("functional"));
        assert_eq!(found[1].id, "ES.SDGC.BU.2");
        assert!((found[1].footprint.unsigned_area() - 25.0).abs() < 1e-9);
    }

    /// GitLab issue 37: a token that is no number fell out of the list, and every later pair
    /// took the easting of one position and the northing of the next.
    #[test]
    fn a_position_that_is_no_number_fails_the_answer() {
        let good = member("ES.SDGC.BU.1", 0.0, 0.0, 10.0, false, "1_residential");
        assert_eq!(
            parse_buildings(&collection(std::slice::from_ref(&good)))
                .unwrap()
                .len(),
            1
        );
        for (from, to) in [
            (">0 0 10 0 10 10", ">0 0 1O 0 10 10"),
            (">0 0 10 0 10 10", ">0 0 10 0 10"),
            (">0 0 10 0 10 10", ">0 0 10 0 NaN 10"),
        ] {
            assert!(good.contains(from), "the fixture has the ring");
            let bad = collection(&[good.replace(from, to)]);
            let error = parse_buildings(&bad).unwrap_err();
            assert!(error.contains("ES.SDGC.BU.1"), "{to}: {error}");
        }
        // The id is text of the server: no escape sequence of it reaches the terminal.
        let escape = member("ES.\u{1b}[31mBU", 0.0, 0.0, 10.0, false, "1_residential")
            .replace(">0 0 10 0 10 10", ">0 0 1O 0 \u{1b}[2J 10");
        let error = parse_buildings(&collection(&[escape])).unwrap_err();
        assert!(error.contains("[31mBU"), "{error:?}");
        assert!(!error.contains('\u{1b}'), "{error:?}");
    }

    #[test]
    fn latin1_is_read_as_the_answer_declares_it_and_utf8_otherwise() {
        for declared in ["ISO-8859-1", "latin1"] {
            let mut body =
                format!("<?xml version=\"1.0\" encoding=\"{declared}\"?><a>").into_bytes();
            body.push(0xD1);
            assert!(decode(&body).ends_with("<a>\u{D1}"), "{declared}");
        }
        assert_eq!(decode("<?xml?><a>\u{D1}".as_bytes()), "<?xml?><a>\u{D1}");
    }

    /// A building in the GML 3.1 form: `gml:featureMember`, a 3D `posList` in CDATA, an empty use
    /// and condition.
    #[test]
    fn a_feature_member_with_3d_coordinates_in_cdata_and_no_use_is_read() {
        let gml = b"<gml:FeatureCollection xmlns:gml=\"http://www.opengis.net/gml\">\
            <gml:featureMember><bu:Building gml:id=\"ES.SDGC.BU.7\">\
            <bu:conditionOfConstruction> </bu:conditionOfConstruction>\
            <gml:exterior><gml:LinearRing><gml:posList srsDimension=\"3\">\
            <![CDATA[0 0 5 10 0 5 10 10 5 0 10 5 0 0 5]]></gml:posList></gml:LinearRing>\
            </gml:exterior><bu:currentUse></bu:currentUse></bu:Building></gml:featureMember>\
            </gml:FeatureCollection>";
        let found = parse_buildings(gml).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "ES.SDGC.BU.7");
        assert!((found[0].footprint.unsigned_area() - 100.0).abs() < 1e-9);
        assert_eq!(found[0].current_use, None);
        assert_eq!(found[0].condition, None);
    }

    #[test]
    fn an_exception_report_is_an_error_with_its_text() {
        let body = b"<?xml version=\"1.0\"?><ows:ExceptionReport><ows:Exception>\
            <ows:ExceptionText>TYPENAMES not supported</ows:ExceptionText></ows:Exception>\
            </ows:ExceptionReport>";
        let error = parse_buildings(body).unwrap_err();
        assert!(error.contains("TYPENAMES not supported"), "{error}");
    }

    #[test]
    fn a_box_too_large_for_the_service_is_an_error() {
        let error = parse_buildings(b"<html><body>Area of extension out of limits</body></html>")
            .unwrap_err();
        assert!(error.contains("Area of extension out of limits"), "{error}");
        assert!(parse_buildings(b"<html>busy</html>").is_err());
    }

    #[test]
    fn an_empty_collection_holds_no_building() {
        let empty = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>\
            <gml:FeatureCollection xmlns:gml=\"http://www.opengis.net/gml/3.2\"/>";
        assert!(parse_buildings(empty).unwrap().is_empty());
        assert!(parse_buildings(&collection(&[])).unwrap().is_empty());
    }

    #[test]
    fn the_buildings_take_the_schema_of_the_engine_and_ruins_are_left_out() {
        let mut found = parse_buildings(&collection(&[
            member("ES.SDGC.BU.1", 0.0, 0.0, 10.0, true, "1_residential"),
            member("ES.SDGC.BU.2", 20.0, 0.0, 5.0, false, "4_3_publicServices"),
            member("ES.SDGC.BU.3", 40.0, 0.0, 5.0, false, "2_agriculture"),
            member("ES.SDGC.BU.4", 60.0, 0.0, 5.0, false, "3_industrial"),
            member("ES.SDGC.BU.5", 80.0, 0.0, 5.0, false, "x"),
        ]))
        .unwrap();
        let mut ruin = found[0].clone();
        ruin.id = "ES.SDGC.BU.6".into();
        ruin.condition = Some("ruin".into());
        found.push(ruin);
        let part = buildings(&found, Crs::Utm30);
        assert_eq!(part.crs, Crs::Utm30);
        let functions: Vec<&str> = part
            .features
            .iter()
            .map(|f| f["properties"]["funktion"].as_str().unwrap())
            .collect();
        assert_eq!(
            functions,
            [
                "Wohngebäude",
                "Gebäude für Wirtschaft und Gewerbe",
                "Gebäude für Wirtschaft und Gewerbe",
                "Industriegebäude",
                "Sonstiges Gebäude"
            ]
        );
        let first = &part.features[0];
        assert_eq!(first["properties"]["oid"], "ES.SDGC.BU.1");
        assert_eq!(first["properties"]["gebnutzbez"], "Gebäude");
        assert_eq!(first["geometry"]["type"], "MultiPolygon");
        // The exterior and the hole.
        assert_eq!(
            first["geometry"]["coordinates"][0]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            first["geometry"]["coordinates"][0][0][1],
            json!([10.0, 0.0])
        );
    }

    /// Runs [`fetch_buildings`] on a box of two tiles side by side without pauses.
    fn fetch_two(fetcher: &MapFetcher) -> (Result<Vec<Building>, FetchError>, Vec<Note>) {
        let mut notes = Vec::new();
        let mut sleep = |_| {};
        let mut pacer = Pacer::new(&mut sleep);
        let result = fetch_buildings(fetcher, &bbox(600.0, 300.0), 25830, &mut pacer, &mut |n| {
            notes.push(n)
        });
        (result, notes)
    }

    fn urls() -> Vec<String> {
        tiles(&bbox(600.0, 300.0))
            .iter()
            .map(|t| tile_url(t, 25830))
            .collect()
    }

    #[test]
    fn a_building_two_tiles_share_is_kept_once() {
        let fetcher = MapFetcher::default();
        let urls = urls();
        assert_eq!(urls.len(), 2);
        let shared = member("ES.SDGC.BU.9", 295.0, 0.0, 10.0, false, "1_residential");
        fetcher.insert(&urls[0], collection(std::slice::from_ref(&shared)));
        fetcher.insert(
            &urls[1],
            collection(&[
                shared,
                member("ES.SDGC.BU.10", 400.0, 0.0, 10.0, false, "1_residential"),
            ]),
        );
        let (found, notes) = fetch_two(&fetcher);
        let ids: Vec<String> = found.unwrap().into_iter().map(|b| b.id).collect();
        assert_eq!(ids, ["ES.SDGC.BU.9", "ES.SDGC.BU.10"]);
        assert!(notes.is_empty());
    }

    #[test]
    fn a_tile_that_fails_once_is_asked_again() {
        let fetcher = MapFetcher::default();
        let urls = urls();
        let one = member("ES.SDGC.BU.1", 10.0, 0.0, 10.0, false, "1_residential");
        let two = member("ES.SDGC.BU.2", 400.0, 0.0, 10.0, false, "1_residential");
        fetcher.insert(&urls[0], collection(&[one]));
        fetcher.insert(&urls[1], collection(&[two]));
        fetcher.flaky.borrow_mut().insert(urls[1].clone(), 1);
        let (found, notes) = fetch_two(&fetcher);
        assert_eq!(found.unwrap().len(), 2);
        assert!(notes.is_empty());
        assert_eq!(fetcher.calls.get(), 3);
    }

    #[test]
    fn a_tile_that_fails_twice_gives_one_warning_with_its_share_and_the_run_goes_on() {
        let fetcher = MapFetcher::default();
        let urls = urls();
        let one = member("ES.SDGC.BU.1", 10.0, 0.0, 10.0, false, "1_residential");
        fetcher.insert(&urls[0], collection(&[one]));
        fetcher.insert(&urls[1], collection(&[]));
        fetcher.flaky.borrow_mut().insert(urls[1].clone(), 2);
        let (found, notes) = fetch_two(&fetcher);
        assert_eq!(found.unwrap().len(), 1);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].id(), "warning-catastro-tiles-missing");
        assert_eq!(
            format!("{:?}", notes[0]).matches("50").count(),
            1,
            "{:?}",
            notes[0]
        );
        assert_eq!(fetcher.calls.get(), 3);
    }

    /// A full disk is no failure of a tile: it ends the fetch at once.
    #[test]
    fn an_error_that_is_no_failure_of_a_tile_ends_the_fetch_at_once() {
        struct Full {
            calls: std::cell::Cell<usize>,
            ok: Vec<u8>,
        }
        impl Fetcher for Full {
            fn get(&self, _url: &str) -> Result<Vec<u8>, FetchError> {
                self.calls.set(self.calls.get() + 1);
                if self.calls.get() == 1 {
                    Err(FetchError::Io(
                        "data".into(),
                        std::io::Error::from(std::io::ErrorKind::StorageFull),
                    ))
                } else {
                    Ok(self.ok.clone())
                }
            }
        }
        let fetcher = Full {
            calls: std::cell::Cell::new(0),
            ok: collection(&[member(
                "ES.SDGC.BU.1",
                400.0,
                0.0,
                10.0,
                false,
                "1_residential",
            )]),
        };
        let mut notes = Vec::new();
        let mut sleep = |_| {};
        let mut pacer = Pacer::new(&mut sleep);
        let result = fetch_buildings(&fetcher, &bbox(600.0, 300.0), 25830, &mut pacer, &mut |n| {
            notes.push(n)
        });
        assert!(matches!(result, Err(FetchError::Io(..))), "{result:?}");
        assert!(notes.is_empty());
        assert_eq!(fetcher.calls.get(), 1);
    }

    #[test]
    fn every_tile_failing_is_an_error() {
        let fetcher = MapFetcher::default();
        for url in urls() {
            fetcher.failing.borrow_mut().push(url);
        }
        let (found, notes) = fetch_two(&fetcher);
        assert!(found.is_err());
        assert!(notes.is_empty());
        assert_eq!(fetcher.calls.get(), 4);
    }

    /// Tiles that all answer empty hold no building; whether that is an error is for the source
    /// to say (`spain.rs` tests it).
    #[test]
    fn tiles_that_all_answer_empty_give_no_building_and_no_note() {
        let fetcher = MapFetcher::default();
        for url in urls() {
            fetcher.insert(&url, collection(&[]));
        }
        let (found, notes) = fetch_two(&fetcher);
        assert!(found.unwrap().is_empty());
        assert!(notes.is_empty());
        assert_eq!(fetcher.calls.get(), 2);
    }

    #[test]
    fn the_requests_are_paced_at_two_a_second() {
        let mut pauses = Vec::new();
        let mut sleep = |pause| pauses.push(pause);
        let mut pacer = Pacer::new(&mut sleep);
        for _ in 0..3 {
            pacer.wait();
        }
        assert_eq!(pauses.len(), 2);
        for pause in pauses {
            assert!(pause > PACE / 2 && pause <= PACE, "{pause:?}");
        }
        assert_eq!(PACE, Duration::from_millis(500));
    }

    #[test]
    fn the_source_asks_the_tiles_of_the_area_in_its_zone_and_gives_no_land_use() {
        let fetcher = MapFetcher::default();
        let area = FetchArea {
            region_bbox: RegionBox::utm33(bbox(600.0, 300.0)),
            crs: Crs::Utm30,
            bbox: bbox(600.0, 300.0),
        };
        for url in urls() {
            fetcher.insert(
                &url,
                collection(&[member(
                    "ES.SDGC.BU.1",
                    10.0,
                    0.0,
                    10.0,
                    false,
                    "1_residential",
                )]),
            );
        }
        // Away from the regional cadastres the fetch asks the host of the national cadastre alone.
        let policy = UrlPolicy::new(["ovc.catastro.meh.es"]).unwrap();
        let held = PolicyFetcher::new(&fetcher, &policy);
        let source = EsCadastre {
            sleep: |_| {},
            ..EsCadastre::new(Vec::new())
        };
        let regions = Registry::default();
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().join("cache"));
        let mut progress = |_: Note| {};
        let mut env = AdapterEnv {
            fetcher: &held,
            regions: &regions,
            cache: &cache,
            mode: FetchMode::Online,
            today: chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap(),
            skip_surface: false,
            progress: &mut progress,
        };
        let part = source.buildings(&mut env, &area).unwrap();
        assert_eq!(part.features.len(), 1);
        assert_eq!(*fetcher.log.borrow(), urls());
        assert!(
            source
                .land_use(&mut env, &area)
                .unwrap()
                .features
                .is_empty()
        );
        // Nothing is written to the cache: the raw answers must not be passed on.
        assert!(!scratch.path().join("cache").exists());
    }
}
