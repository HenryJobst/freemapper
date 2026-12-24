// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sources of the permit notes of Belgium (ADR 0285). Nature conservation, heritage and the
//! administrative units are matters of the three regions, so every region has its own sources,
//! and a source is asked only when the map area touches its region: the services of Wallonia are
//! not asked for a map in Flanders.
//!
//! - Flanders: the municipalities and provinces of the VRBG (Digitaal Vlaanderen), the Natura 2000
//!   areas, nature reserves, nature areas (VEN), national parks and Ramsar sites of the Agency for
//!   Nature and Forest (ANB) and the protected heritage of the Agency Onroerend Erfgoed, all
//!   GeoServer WFS of the Flemish government that need no key and answer GeoJSON.
//! - Brussels: the municipalities of UrbIS, the Natura 2000 stations, nature reserves and the
//!   protected zone of the Sonian Forest of Bruxelles Environnement and the protected heritage
//!   of urban.brussels.
//! - Wallonia: the provinces and municipalities, the Natura 2000 sites, the nature reserves, the
//!   natural parks and the Ramsar sites and the classified heritage of the SPW (ArcGIS
//!   MapServers). The terms of the SPW web services allow the data in a static document such as
//!   the notes and forbid passing them on through a web service (ADR 0285).
//!
//! The owners of forest are not read: Flanders and Wallonia hold only the forest of public
//! owners and Brussels the sites of its environment agency, and no region has a layer of private
//! owners. The notes carry a hint on forest instead.
//!
//! A box is asked as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326` (WFS 2.0), as
//! `bbox=lon,lat,lon,lat,EPSG:4326` (the WFS 1.1 of Bruxelles Environnement) or as an envelope
//! (ArcGIS); with `srsName=EPSG:4326` the shapes come back longitude first.

use std::path::Path;
use std::sync::Arc;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_limited_with_retries, one_line};
use freemapper_adapter_api::info::Country;
use freemapper_adapter_api::permits::{
    AdminUnitLevel, FindingKind, PermitFinding, PermitSection, PermitSource, PermitSourceInfo,
    ProtectedObjectKind, Wording,
};
use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
use geo_types::{Geometry, Rect};
use serde_json::{Value, json};

use crate::rasters::{Regions, Territory};

/// The hosts of the services of the permit notes that the data hosts do not already name.
pub const HOSTS: [&str; 3] = [
    "www.mercator.vlaanderen.be",
    "ows.environnement.brussels",
    "gis.urban.brussels",
];

/// The WFS of the Flemish government (nature and heritage): the Mercator public services.
pub(crate) const FLANDERS_WFS: &str =
    "https://www.mercator.vlaanderen.be/raadpleegdienstenmercatorpubliek/wfs";

/// The WFS of the administrative units of Flanders.
pub(crate) const VRBG_WFS: &str = "https://geo.api.vlaanderen.be/VRBG/wfs";

/// The WFS of the municipalities of Brussels (UrbIS).
pub(crate) const URBIS_WFS: &str =
    "https://geoservices-vector.irisnet.be/geoserver/urbisvector/wfs";

/// The WFS 1.1 of Bruxelles Environnement (nature).
pub(crate) const GREEN_WFS: &str = "https://ows.environnement.brussels/green";

/// The GeoServer of urban.brussels (heritage).
pub(crate) const HERITAGE_WFS: &str = "https://gis.urban.brussels/geoserver/ows";

/// The ArcGIS server of the SPW.
pub(crate) const SPW: &str = "https://geoservices.wallonie.be/arcgis/rest/services";

/// The largest answer read: 50 MiB.
const MAX_BYTES: u64 = 52_428_800;

/// The most features of one layer one map reads.
const MAX_FEATURES: usize = 2_000;

/// How a layer is asked.
#[derive(Clone, Copy)]
enum Query {
    /// A WFS 2.0 GeoServer: the service and the type name.
    Wfs2(&'static str, &'static str),
    /// The WFS 1.1 of Bruxelles Environnement: the type name.
    Wfs1(&'static str),
    /// A layer of an ArcGIS MapServer: the address below [`SPW`], the layer included.
    Arc(&'static str),
}

/// The URL of the features of `layer` inside `bbox` (WGS 84).
fn box_url(layer: &Layer, bbox: &Rect<f64>) -> String {
    let (x0, y0, x1, y1) = (bbox.min().x, bbox.min().y, bbox.max().x, bbox.max().y);
    match layer.query {
        Query::Wfs2(service, name) => format!(
            "{service}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES={name}\
             &outputFormat=application/json&srsName=EPSG:4326&count={MAX_FEATURES}\
             &bbox={y0:.6},{x0:.6},{y1:.6},{x1:.6},urn:ogc:def:crs:EPSG::4326"
        ),
        Query::Wfs1(name) => format!(
            "{GREEN_WFS}?SERVICE=WFS&VERSION=1.1.0&REQUEST=GetFeature&TYPENAME={name}\
             &outputFormat=application/json&srsName=EPSG:4326&maxFeatures={MAX_FEATURES}\
             &bbox={x0:.6},{y0:.6},{x1:.6},{y1:.6},EPSG:4326"
        ),
        Query::Arc(path) => format!(
            "{SPW}/{path}/query?geometry={x0:.6},{y0:.6},{x1:.6},{y1:.6}\
             &geometryType=esriGeometryEnvelope&inSR=4326&spatialRel=esriSpatialRelIntersects\
             &outFields={}&outSR=4326&f=geojson&resultRecordCount={MAX_FEATURES}",
            layer.keys.join(",")
        ),
    }
}

/// A layer of a source: how it is asked, which properties the notes read and what a feature of
/// it says.
struct Layer {
    key: &'static str,
    query: Query,
    keys: &'static [&'static str],
    /// A word the layer gives its findings (the kind of a monument of Wallonia).
    tag: &'static str,
    finding: fn(&Value, &str) -> Option<FindingKind>,
}

/// The features of one answer. The services answer an error as XML or as JSON without features.
fn read_page(url: &str, bytes: &[u8]) -> Result<Vec<Value>, FetchError> {
    let wrong = |message: String| FetchError::Http {
        url: url.to_string(),
        message,
    };
    let mut value: Value = serde_json::from_slice(bytes).map_err(|e| {
        let start = one_line(
            &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
            200,
        );
        wrong(format!("the answer is not GeoJSON ({e}): {start}"))
    })?;
    match value.get_mut("features").map(Value::take) {
        Some(Value::Array(features)) => Ok(features),
        _ => Err(wrong("the answer is not a FeatureCollection".to_string())),
    }
}

/// The text of the property `key`, trimmed; `None` when it is missing, not text or blank.
fn property(feature: &Value, key: &str) -> Option<String> {
    let text = feature.get("properties")?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The first of `keys` the feature has as text.
fn first(feature: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| property(feature, key))
}

/// The geometry of a feature as GeoJSON in WGS 84, longitude first.
fn geometry_of(feature: &Value) -> Option<Geometry<f64>> {
    let geometry =
        serde_json::from_value::<geojson::Geometry>(feature.get("geometry")?.clone()).ok()?;
    Geometry::<f64>::try_from(geometry).ok()
}

/// A feature cut down to its shape and the properties `keys` that are there; a feature without a
/// shape is dropped.
fn slim(feature: Value, keys: &[&str]) -> Option<Value> {
    let mut kept = serde_json::Map::new();
    for key in keys {
        if let Some(value) = property(&feature, key) {
            kept.insert((*key).to_string(), json!(value));
        }
    }
    Some(json!({
        "type": "Feature",
        "geometry": feature.get("geometry").filter(|g| !g.is_null())?,
        "properties": kept,
    }))
}

/// The address of a page of the publisher: `https` and below `prefix` (the data write `http`
/// for some). Any other address is no link.
fn link_below(url: Option<String>, prefix: &str) -> Option<String> {
    let url = url?;
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    rest.starts_with(prefix).then(|| format!("https://{rest}"))
}

/// A unit of administration: the name and the code of the register.
fn unit(feature: &Value, level: AdminUnitLevel, name: &str, code: &str) -> Option<FindingKind> {
    Some(FindingKind::AdminUnit {
        level,
        name: property(feature, name)?,
        code: property(feature, code).unwrap_or_default(),
    })
}

fn flemish_municipality(f: &Value, _: &str) -> Option<FindingKind> {
    unit(f, AdminUnitLevel::Municipality, "NAAM", "NISCODE")
}

fn flemish_province(f: &Value, _: &str) -> Option<FindingKind> {
    unit(f, AdminUnitLevel::County, "NAAM", "NISCODE")
}

fn brussels_municipality(f: &Value, _: &str) -> Option<FindingKind> {
    unit(f, AdminUnitLevel::Municipality, "NAMEFRE", "NISCODE")
}

fn walloon_province(f: &Value, _: &str) -> Option<FindingKind> {
    unit(f, AdminUnitLevel::County, "NAMEFRE", "ADPRKEY")
}

fn walloon_municipality(f: &Value, _: &str) -> Option<FindingKind> {
    unit(f, AdminUnitLevel::Municipality, "NAMEFRE", "ADMUKEY")
}

/// A protected object of `kind` with the name the data give it.
fn object(kind: ProtectedObjectKind, name: Option<String>) -> Option<FindingKind> {
    Some(FindingKind::ProtectedObject {
        kind,
        name,
        citation: None,
    })
}

/// A Natura 2000 area, whichever region and layer.
fn natura(f: &Value, _: &str) -> Option<FindingKind> {
    object(
        ProtectedObjectKind::Natura2000Be,
        first(f, &["gebnaam", "naam", "nom", "NOM"]),
    )
}

/// A nature reserve, nature area, national park or Ramsar site, whichever region and layer.
fn reserve(f: &Value, _: &str) -> Option<FindingKind> {
    object(
        ProtectedObjectKind::ProtectedAreaBe,
        first(f, &["resnaam", "naam", "naam_", "nom", "NOM"]),
    )
}

/// The protected zone of the Sonian Forest of Brussels, with its zone as the data write it.
fn sonian_forest(f: &Value, _: &str) -> Option<FindingKind> {
    let name = match property(f, "statut") {
        Some(zone) => format!("Forêt de Soignes / Zoniënwoud ({zone})"),
        None => "Forêt de Soignes / Zoniënwoud".to_string(),
    };
    object(ProtectedObjectKind::ProtectedAreaBe, Some(name))
}

/// A protected monument, site or landscape of Flanders, with its page in the inventory.
fn flemish_heritage(f: &Value, tag: &str) -> Option<FindingKind> {
    Some(FindingKind::Monument {
        kind: property(f, "type_naam").unwrap_or_else(|| tag.to_string()),
        link: link_below(property(f, "url"), "inventaris.onroerenderfgoed.be/"),
    })
}

/// A protected building, ensemble or protection zone of Brussels.
fn brussels_heritage(f: &Value, tag: &str) -> Option<FindingKind> {
    Some(FindingKind::Monument {
        kind: first(f, &["BESCHERMD_ALS_FR", "MS"]).unwrap_or_else(|| tag.to_string()),
        link: None,
    })
}

/// A classified monument, site, ensemble, archaeological site or protection zone of Wallonia:
/// the kind is that of the layer.
fn walloon_heritage(f: &Value, tag: &str) -> Option<FindingKind> {
    Some(FindingKind::Monument {
        kind: tag.to_string(),
        link: link_below(property(f, "LIENDOC"), "territoire.wallonie.be/"),
    })
}

const fn layer(
    key: &'static str,
    query: Query,
    keys: &'static [&'static str],
    tag: &'static str,
    finding: fn(&Value, &str) -> Option<FindingKind>,
) -> Layer {
    Layer {
        key,
        query,
        keys,
        tag,
        finding,
    }
}

const NATURE_KEYS: &[&str] = &["gebnaam", "naam", "nom", "NOM"];
const RESERVE_KEYS: &[&str] = &["resnaam", "naam", "naam_", "nom", "NOM"];
const FLEMISH_HERITAGE_KEYS: &[&str] = &["type_naam", "url"];

const FLANDERS_ADMIN: [Layer; 2] = [
    layer(
        "municipalities",
        Query::Wfs2(VRBG_WFS, "VRBG:Refgem"),
        &["NAAM", "NISCODE"],
        "",
        flemish_municipality,
    ),
    layer(
        "provinces",
        Query::Wfs2(VRBG_WFS, "VRBG:Refprv"),
        &["NAAM", "NISCODE"],
        "",
        flemish_province,
    ),
];

const FLANDERS_NATURE: [Layer; 6] = [
    layer(
        "habitats",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_hbtrl"),
        NATURE_KEYS,
        "",
        natura,
    ),
    layer(
        "birds",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_vglrl"),
        NATURE_KEYS,
        "",
        natura,
    ),
    layer(
        "reserves",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_uznres_anb"),
        RESERVE_KEYS,
        "",
        reserve,
    ),
    layer(
        "nature-areas",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_ven"),
        RESERVE_KEYS,
        "",
        reserve,
    ),
    layer(
        "national-parks",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_nationaleparken"),
        RESERVE_KEYS,
        "",
        reserve,
    ),
    layer(
        "ramsar",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_ramsar"),
        RESERVE_KEYS,
        "",
        reserve,
    ),
];

const FLANDERS_HERITAGE: [Layer; 4] = [
    layer(
        "monuments",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_bes_monument"),
        FLEMISH_HERITAGE_KEYS,
        "beschermd monument",
        flemish_heritage,
    ),
    layer(
        "townscapes",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_bes_sd_gezicht"),
        FLEMISH_HERITAGE_KEYS,
        "beschermd stads- of dorpsgezicht",
        flemish_heritage,
    ),
    layer(
        "landscapes",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_bes_land"),
        FLEMISH_HERITAGE_KEYS,
        "beschermd cultuurhistorisch landschap",
        flemish_heritage,
    ),
    layer(
        "archaeology",
        Query::Wfs2(FLANDERS_WFS, "ps:ps_bes_arch_site"),
        FLEMISH_HERITAGE_KEYS,
        "beschermde archeologische site",
        flemish_heritage,
    ),
];

const BRUSSELS_ADMIN: [Layer; 1] = [layer(
    "municipalities",
    Query::Wfs2(URBIS_WFS, "urbisvector:Municipalities"),
    &["NAMEFRE", "NISCODE"],
    "",
    brussels_municipality,
)];

const BRUSSELS_NATURE: [Layer; 3] = [
    layer(
        "natura",
        Query::Wfs1("natura_2000_station"),
        NATURE_KEYS,
        "",
        natura,
    ),
    layer(
        "reserves",
        Query::Wfs1("natural_reserve"),
        RESERVE_KEYS,
        "",
        reserve,
    ),
    layer(
        "sonian-forest",
        Query::Wfs1("sonian_forest_protection_area"),
        &["statut"],
        "",
        sonian_forest,
    ),
];

const BRUSSELS_HERITAGE: [Layer; 2] = [
    layer(
        "protected",
        Query::Wfs2(
            HERITAGE_WFS,
            "URBAN_DCH_IBH:Classified_or_protected_built_heritage",
        ),
        &["BESCHERMD_ALS_FR", "MS"],
        "patrimoine protégé",
        brussels_heritage,
    ),
    layer(
        "protection-zones",
        Query::Wfs2(HERITAGE_WFS, "URBAN_DCH_IBH:Protection_area"),
        &["BESCHERMD_ALS_FR", "MS"],
        "zone de protection",
        brussels_heritage,
    ),
];

const WALLONIA_ADMIN: [Layer; 2] = [
    layer(
        "municipalities",
        Query::Arc("LIMITES/LIMITES_ADMINISTRATIVES/MapServer/3"),
        &["NAMEFRE", "ADMUKEY"],
        "",
        walloon_municipality,
    ),
    layer(
        "provinces",
        Query::Arc("LIMITES/LIMITES_ADMINISTRATIVES/MapServer/1"),
        &["NAMEFRE", "ADPRKEY"],
        "",
        walloon_province,
    ),
];

const WALLONIA_NATURE: [Layer; 6] = [
    layer(
        "natura",
        Query::Arc("FAUNE_FLORE/NATURA2000/MapServer/10"),
        &["NOM"],
        "",
        natura,
    ),
    layer(
        "forest-reserves",
        Query::Arc("FAUNE_FLORE/CONSNAT/MapServer/1"),
        &["NOM"],
        "",
        reserve,
    ),
    layer(
        "state-reserves",
        Query::Arc("FAUNE_FLORE/CONSNAT/MapServer/2"),
        &["NOM"],
        "",
        reserve,
    ),
    layer(
        "approved-reserves",
        Query::Arc("FAUNE_FLORE/CONSNAT/MapServer/3"),
        &["NOM"],
        "",
        reserve,
    ),
    layer(
        "natural-parks",
        Query::Arc("FAUNE_FLORE/CONSNAT/MapServer/5"),
        &["NOM"],
        "",
        reserve,
    ),
    layer(
        "ramsar",
        Query::Arc("FAUNE_FLORE/CONSNAT/MapServer/6"),
        &["NOM"],
        "",
        reserve,
    ),
];

const WALLONIA_HERITAGE: [Layer; 5] = [
    layer(
        "monuments",
        Query::Arc("AMENAGEMENT_TERRITOIRE/BC_PAT/MapServer/0"),
        &["LIENDOC"],
        "monument classé",
        walloon_heritage,
    ),
    layer(
        "sites",
        Query::Arc("AMENAGEMENT_TERRITOIRE/BC_PAT/MapServer/1"),
        &["LIENDOC"],
        "site classé",
        walloon_heritage,
    ),
    layer(
        "ensembles",
        Query::Arc("AMENAGEMENT_TERRITOIRE/BC_PAT/MapServer/2"),
        &["LIENDOC"],
        "ensemble architectural classé",
        walloon_heritage,
    ),
    layer(
        "archaeology",
        Query::Arc("AMENAGEMENT_TERRITOIRE/BC_PAT/MapServer/3"),
        &["LIENDOC"],
        "site archéologique classé",
        walloon_heritage,
    ),
    layer(
        "protection-zones",
        Query::Arc("AMENAGEMENT_TERRITOIRE/BC_PAT/MapServer/4"),
        &["LIENDOC"],
        "zone de protection",
        walloon_heritage,
    ),
];

/// A source of one region: its facts, the region it belongs to and its layers.
struct RegionSource {
    info: PermitSourceInfo,
    region: Territory,
    regions: Arc<Regions>,
    layers: &'static [Layer],
}

/// Whether the box `bbox` (WGS 84) touches `region`.
fn touches(regions: &Regions, bbox: &Rect<f64>, region: Territory) -> bool {
    let corner = |x: f64, y: f64| Crs::Utm31.forward(LatLon { lat: y, lon: x });
    let (low, high) = (
        corner(bbox.min().x, bbox.min().y),
        corner(bbox.max().x, bbox.max().y),
    );
    let area = BoundingBox {
        min_e: low.easting.min(high.easting),
        min_n: low.northing.min(high.northing),
        max_e: low.easting.max(high.easting),
        max_n: low.northing.max(high.northing),
    };
    regions.touched(&area).contains(&region)
}

impl PermitSource for RegionSource {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn country(&self) -> Option<Country> {
        Some(Country::Be)
    }

    fn applies_to(&self, bbox: &Rect<f64>) -> bool {
        touches(&self.regions, bbox, self.region)
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.layers
            .iter()
            .map(|layer| {
                let url = box_url(layer, bbox);
                let features = get_limited_with_retries(fetcher, &url, part, MAX_BYTES, |bytes| {
                    read_page(&url, bytes)
                })?;
                Ok(features
                    .into_iter()
                    .filter_map(|f| slim(f, layer.keys))
                    .collect())
            })
            .collect()
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        let Some(layer) = self.layers.iter().find(|l| l.key == layer) else {
            return Vec::new();
        };
        features
            .iter()
            .filter_map(|feature| {
                Some(PermitFinding {
                    kind: (layer.finding)(feature, layer.tag)?,
                    geometry: geometry_of(feature)?,
                })
            })
            .collect()
    }
}

/// The keys of `layers`, in their order.
const fn keys_of<const N: usize>(layers: &[Layer; N]) -> [&'static str; N] {
    let mut keys = [""; N];
    let mut i = 0;
    while i < N {
        keys[i] = layers[i].key;
        i += 1;
    }
    keys
}

const FLANDERS_ADMIN_KEYS: [&str; 2] = keys_of(&FLANDERS_ADMIN);
const FLANDERS_NATURE_KEYS: [&str; 6] = keys_of(&FLANDERS_NATURE);
const FLANDERS_HERITAGE_KEYS: [&str; 4] = keys_of(&FLANDERS_HERITAGE);
const BRUSSELS_ADMIN_KEYS: [&str; 1] = keys_of(&BRUSSELS_ADMIN);
const BRUSSELS_NATURE_KEYS: [&str; 3] = keys_of(&BRUSSELS_NATURE);
const BRUSSELS_HERITAGE_KEYS: [&str; 2] = keys_of(&BRUSSELS_HERITAGE);
const WALLONIA_ADMIN_KEYS: [&str; 2] = keys_of(&WALLONIA_ADMIN);
const WALLONIA_NATURE_KEYS: [&str; 6] = keys_of(&WALLONIA_NATURE);
const WALLONIA_HERITAGE_KEYS: [&str; 5] = keys_of(&WALLONIA_HERITAGE);

/// What a source of a region is about.
struct Theme {
    key: &'static str,
    label: Wording,
    what: Wording,
    credit: &'static str,
    gaps: Wording,
    section: PermitSection,
}

/// One source of `region` with the `theme` over `layers`.
fn source(
    regions: &Arc<Regions>,
    region: Territory,
    layers: &'static [Layer],
    keys: &'static [&'static str],
    theme: Theme,
) -> Box<dyn PermitSource> {
    Box::new(RegionSource {
        info: PermitSourceInfo {
            key: theme.key,
            label: theme.label,
            what: theme.what,
            credit: theme.credit,
            note: None,
            sampled: false,
            gaps: Some(theme.gaps),
            layers: keys,
            sections: match theme.section {
                PermitSection::AdminUnits => &[PermitSection::AdminUnits],
                PermitSection::ProtectedObjects => &[PermitSection::ProtectedObjects],
                _ => &[PermitSection::Monuments],
            },
            offices: None,
        },
        region,
        regions: regions.clone(),
        layers,
    })
}

/// The sources of Belgium: three per region, each asked only for a map area in its region.
pub fn sources(regions: &Arc<Regions>) -> Vec<Box<dyn PermitSource>> {
    use PermitSection::{AdminUnits, Monuments, ProtectedObjects};
    let theme = |key, label, what, credit, gaps, section| Theme {
        key,
        label,
        what,
        credit,
        gaps,
        section,
    };
    let same = |text: &'static str| Wording { en: text, de: text };
    let no_forest = Wording {
        en: "the forest owners are not in this source",
        de: "die Waldbesitzer stehen nicht in dieser Quelle",
    };
    vec![
        source(
            regions,
            Territory::Flanders,
            &FLANDERS_ADMIN,
            &FLANDERS_ADMIN_KEYS,
            theme(
                "vl-bestuur",
                same("Digitaal Vlaanderen (VRBG)"),
                Wording {
                    en: "municipalities and provinces of Flanders",
                    de: "Gemeinden und Provinzen Flanderns",
                },
                "Bron: Digitaal Vlaanderen, VRBG (Gratis Open Data Licentie Vlaanderen)",
                Wording {
                    en: "the units are those of the reference of the Flemish government",
                    de: "die Einheiten sind die der Referenz der Flämischen Regierung",
                },
                AdminUnits,
            ),
        ),
        source(
            regions,
            Territory::Flanders,
            &FLANDERS_NATURE,
            &FLANDERS_NATURE_KEYS,
            theme(
                "vl-natuur",
                same("Agentschap voor Natuur en Bos (ANB)"),
                Wording {
                    en: "Natura 2000 areas, nature reserves, nature areas (VEN), national \
                         parks and Ramsar sites",
                    de: "Natura-2000-Gebiete, Naturreservate, Naturgebiete (VEN), \
                         Nationalparks und Ramsar-Gebiete",
                },
                "Bron: Agentschap voor Natuur en Bos, Vlaamse overheid (Gratis Open Data \
                 Licentie Vlaanderen)",
                no_forest,
                ProtectedObjects,
            ),
        ),
        source(
            regions,
            Territory::Flanders,
            &FLANDERS_HERITAGE,
            &FLANDERS_HERITAGE_KEYS,
            theme(
                "vl-erfgoed",
                same("Agentschap Onroerend Erfgoed"),
                Wording {
                    en: "protected monuments, townscapes, landscapes and archaeological sites",
                    de: "geschützte Denkmäler, Stadt- und Dorfbilder, Landschaften und \
                         archäologische Stätten",
                },
                "Bron: Agentschap Onroerend Erfgoed, Vlaamse overheid (Gratis Open Data \
                 Licentie Vlaanderen)",
                Wording {
                    en: "the objects of the inventory that are not protected are not in this \
                         source",
                    de: "die nicht geschützten Objekte des Inventars stehen nicht in dieser \
                         Quelle",
                },
                Monuments,
            ),
        ),
        source(
            regions,
            Territory::Brussels,
            &BRUSSELS_ADMIN,
            &BRUSSELS_ADMIN_KEYS,
            theme(
                "bxl-communes",
                same("UrbIS (Région de Bruxelles-Capitale)"),
                Wording {
                    en: "municipalities of the Brussels-Capital Region",
                    de: "Gemeinden der Region Brüssel-Hauptstadt",
                },
                "Source : UrbIS (Paradigm, Région de Bruxelles-Capitale)",
                Wording {
                    en: "the units are those of UrbIS",
                    de: "die Einheiten sind die von UrbIS",
                },
                AdminUnits,
            ),
        ),
        source(
            regions,
            Territory::Brussels,
            &BRUSSELS_NATURE,
            &BRUSSELS_NATURE_KEYS,
            theme(
                "bxl-nature",
                same("Bruxelles Environnement"),
                Wording {
                    en: "Natura 2000 stations, nature reserves and the protection zones of \
                         the Sonian Forest",
                    de: "Natura-2000-Stationen, Naturreservate und die Schutzzonen des \
                         Sonienwalds",
                },
                "Source : Bruxelles Environnement",
                no_forest,
                ProtectedObjects,
            ),
        ),
        source(
            regions,
            Territory::Brussels,
            &BRUSSELS_HERITAGE,
            &BRUSSELS_HERITAGE_KEYS,
            theme(
                "bxl-patrimoine",
                same("urban.brussels"),
                Wording {
                    en: "protected buildings, ensembles and their protection zones",
                    de: "geschützte Gebäude, Ensembles und ihre Schutzzonen",
                },
                "Source : urban.brussels (CC BY 4.0)",
                Wording {
                    en: "buildings that are only in the inventory and not protected are not in \
                         this source",
                    de: "Gebäude, die nur im Inventar stehen und nicht geschützt sind, stehen \
                         nicht in dieser Quelle",
                },
                Monuments,
            ),
        ),
        source(
            regions,
            Territory::Wallonia,
            &WALLONIA_ADMIN,
            &WALLONIA_ADMIN_KEYS,
            theme(
                "wal-limites",
                same("Service public de Wallonie (SPW)"),
                Wording {
                    en: "provinces and municipalities of Wallonia",
                    de: "Provinzen und Gemeinden der Wallonie",
                },
                "Source : Service public de Wallonie (SPW)",
                Wording {
                    en: "the units are those of the SPW",
                    de: "die Einheiten sind die des SPW",
                },
                AdminUnits,
            ),
        ),
        source(
            regions,
            Territory::Wallonia,
            &WALLONIA_NATURE,
            &WALLONIA_NATURE_KEYS,
            theme(
                "wal-nature",
                same("Service public de Wallonie (SPW)"),
                Wording {
                    en: "Natura 2000 sites, nature reserves, natural parks and Ramsar sites",
                    de: "Natura-2000-Gebiete, Naturreservate, Naturparks und Ramsar-Gebiete",
                },
                "Source : Service public de Wallonie (SPW), Département de la Nature et des \
                 Forêts",
                Wording {
                    en: "the wetlands of great biological interest and the protected caves \
                         are not read; the forest owners are not in this source",
                    de: "die Feuchtgebiete von hohem biologischem Wert und die geschützten \
                         Höhlen werden nicht gelesen; die Waldbesitzer stehen nicht in \
                         dieser Quelle",
                },
                ProtectedObjects,
            ),
        ),
        source(
            regions,
            Territory::Wallonia,
            &WALLONIA_HERITAGE,
            &WALLONIA_HERITAGE_KEYS,
            theme(
                "wal-patrimoine",
                same("Service public de Wallonie (SPW)"),
                Wording {
                    en: "classified monuments, sites, ensembles, archaeological sites and \
                         protection zones",
                    de: "klassifizierte Denkmäler, Stätten, Ensembles, archäologische \
                         Stätten und Schutzzonen",
                },
                "Source : Service public de Wallonie (SPW), Agence wallonne du Patrimoine",
                Wording {
                    en: "the heritage that is only in the inventory and not classified is \
                         not in this source",
                    de: "das Kulturerbe, das nur im Inventar steht und nicht klassifiziert \
                         ist, steht nicht in dieser Quelle",
                },
                Monuments,
            ),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use freemapper_adapter_api::permits::plain_key;
    use freemapper_adapter_api::testing::MapFetcher;
    use geo_types::coord;

    use super::*;

    fn regions() -> Arc<Regions> {
        Arc::new(crate::belgium::test_regions())
    }

    fn all() -> Vec<Box<dyn PermitSource>> {
        sources(&regions())
    }

    fn rect(lon: f64, lat: f64) -> Rect<f64> {
        Rect::new(
            coord! { x: lon - 0.01, y: lat - 0.005 },
            coord! { x: lon + 0.01, y: lat + 0.005 },
        )
    }

    fn feature(properties: Value) -> Value {
        json!({
            "type": "Feature",
            "geometry": {"type": "Polygon", "coordinates":
                [[[4.35, 50.84], [4.36, 50.84], [4.36, 50.85], [4.35, 50.85], [4.35, 50.84]]]},
            "properties": properties,
        })
    }

    fn collection(features: Vec<Value>) -> Vec<u8> {
        serde_json::to_vec(&json!({"type": "FeatureCollection", "features": features})).unwrap()
    }

    fn found(layer: &Layer, properties: Value) -> FindingKind {
        let kept = slim(feature(properties), layer.keys).unwrap();
        (layer.finding)(&kept, layer.tag).unwrap()
    }

    #[test]
    fn every_source_and_layer_has_a_plain_key_a_credit_and_a_section() {
        let sources = all();
        assert_eq!(sources.len(), 9);
        let mut seen = Vec::new();
        for source in &sources {
            let info = source.info();
            assert!(plain_key(info.key), "{}", info.key);
            assert!(!seen.contains(&info.key), "{}", info.key);
            seen.push(info.key);
            assert!(info.layers.iter().all(|l| plain_key(l)), "{}", info.key);
            assert!(
                info.credit.starts_with("Bron: ") || info.credit.starts_with("Source : "),
                "{}",
                info.key
            );
            assert!(info.gaps.is_some(), "{}", info.key);
            assert_eq!(info.sections.len(), 1, "{}", info.key);
            assert_eq!(source.country(), Some(Country::Be));
        }
        let sections: Vec<_> = sources.iter().map(|s| s.info().sections[0]).collect();
        let theme = [
            PermitSection::AdminUnits,
            PermitSection::ProtectedObjects,
            PermitSection::Monuments,
        ];
        for (i, section) in sections.iter().enumerate() {
            assert_eq!(*section, theme[i % 3], "{}", sources[i].info().key);
        }
    }

    #[test]
    fn the_keys_of_the_layers_follow_the_tables() {
        let layers = [
            (&FLANDERS_ADMIN[..], &FLANDERS_ADMIN_KEYS[..]),
            (&FLANDERS_NATURE[..], &FLANDERS_NATURE_KEYS[..]),
            (&FLANDERS_HERITAGE[..], &FLANDERS_HERITAGE_KEYS[..]),
            (&BRUSSELS_ADMIN[..], &BRUSSELS_ADMIN_KEYS[..]),
            (&BRUSSELS_NATURE[..], &BRUSSELS_NATURE_KEYS[..]),
            (&BRUSSELS_HERITAGE[..], &BRUSSELS_HERITAGE_KEYS[..]),
            (&WALLONIA_ADMIN[..], &WALLONIA_ADMIN_KEYS[..]),
            (&WALLONIA_NATURE[..], &WALLONIA_NATURE_KEYS[..]),
            (&WALLONIA_HERITAGE[..], &WALLONIA_HERITAGE_KEYS[..]),
        ];
        let from_tables: Vec<Vec<&str>> = layers
            .iter()
            .map(|(table, keys)| {
                assert_eq!(table.len(), keys.len());
                table.iter().map(|l| l.key).collect()
            })
            .collect();
        let from_sources: Vec<Vec<&str>> = all().iter().map(|s| s.info().layers.to_vec()).collect();
        assert_eq!(from_tables, from_sources);
    }

    /// A source is asked for a map area in its region only: a map in Flanders asks no service of
    /// Wallonia, whose terms of use are the strictest.
    #[test]
    fn a_source_is_asked_only_for_a_map_area_in_its_region() {
        let sources = all();
        let applies = |area: &Rect<f64>| -> Vec<&str> {
            let keys: Vec<_> = sources
                .iter()
                .filter(|s| s.applies_to(area))
                .map(|s| s.info().key)
                .collect();
            keys
        };
        let ghent = applies(&rect(3.72, 51.05));
        assert_eq!(ghent, ["vl-bestuur", "vl-natuur", "vl-erfgoed"]);
        let brussels = applies(&rect(4.355, 50.846));
        assert_eq!(brussels, ["bxl-communes", "bxl-nature", "bxl-patrimoine"]);
        let namur = applies(&rect(4.865, 50.466));
        assert_eq!(namur, ["wal-limites", "wal-nature", "wal-patrimoine"]);
        // The border of Flanders and Brussels at Haren: both are asked.
        let border = applies(&rect(4.415, 50.899));
        assert!(border.contains(&"vl-bestuur") && border.contains(&"bxl-communes"));
        assert!(!border.contains(&"wal-limites"));
        // Abroad nothing is asked.
        assert!(applies(&rect(2.35, 48.85)).is_empty());
    }

    #[test]
    fn a_box_is_asked_as_each_service_takes_it() {
        let area = Rect::new(
            coord! { x: 4.350, y: 50.840 },
            coord! { x: 4.360, y: 50.850 },
        );
        let url = box_url(&FLANDERS_ADMIN[0], &area);
        assert!(url.starts_with(VRBG_WFS), "{url}");
        assert!(url.contains("TYPENAMES=VRBG:Refgem&"), "{url}");
        assert!(url.contains("srsName=EPSG:4326&count=2000&"), "{url}");
        assert!(
            url.ends_with("bbox=50.840000,4.350000,50.850000,4.360000,urn:ogc:def:crs:EPSG::4326"),
            "{url}"
        );
        let url = box_url(&BRUSSELS_NATURE[1], &area);
        assert!(url.starts_with(GREEN_WFS), "{url}");
        assert!(url.contains("VERSION=1.1.0"), "{url}");
        assert!(url.contains("TYPENAME=natural_reserve&"), "{url}");
        assert!(url.contains("maxFeatures=2000&"), "{url}");
        assert!(
            url.ends_with("bbox=4.350000,50.840000,4.360000,50.850000,EPSG:4326"),
            "{url}"
        );
        let url = box_url(&WALLONIA_NATURE[0], &area);
        assert!(url.starts_with(&format!("{SPW}/FAUNE_FLORE/NATURA2000/MapServer/10/query?")));
        assert!(
            url.contains("geometry=4.350000,50.840000,4.360000,50.850000&"),
            "{url}"
        );
        assert!(url.contains("inSR=4326&"), "{url}");
        assert!(url.contains("outFields=NOM&"), "{url}");
        assert!(url.ends_with("f=geojson&resultRecordCount=2000"), "{url}");
    }

    /// Every address of a layer is on a host the adapter names, and the hosts that only the
    /// permit notes ask are those of [`HOSTS`].
    #[test]
    fn the_hosts_of_the_services_are_named_by_the_adapter() {
        for url in [
            FLANDERS_WFS,
            VRBG_WFS,
            URBIS_WFS,
            GREEN_WFS,
            HERITAGE_WFS,
            SPW,
        ] {
            let host = url
                .strip_prefix("https://")
                .unwrap()
                .split('/')
                .next()
                .unwrap();
            assert!(crate::belgium::HOSTS.contains(&host), "{host}");
        }
        for host in HOSTS {
            assert!(crate::belgium::HOSTS.contains(&host), "{host}");
        }
    }

    #[test]
    fn a_unit_is_a_level_with_its_name_and_its_code() {
        let kind = |layer: &Layer, p: Value| found(layer, p);
        assert_eq!(
            kind(
                &FLANDERS_ADMIN[0],
                json!({"NAAM": " Gent ", "NISCODE": "44021", "TERRID": 1})
            ),
            FindingKind::AdminUnit {
                level: AdminUnitLevel::Municipality,
                name: "Gent".into(),
                code: "44021".into()
            }
        );
        assert_eq!(
            kind(
                &FLANDERS_ADMIN[1],
                json!({"NAAM": "Oost-Vlaanderen", "NISCODE": "40000"})
            ),
            FindingKind::AdminUnit {
                level: AdminUnitLevel::County,
                name: "Oost-Vlaanderen".into(),
                code: "40000".into()
            }
        );
        assert_eq!(
            kind(
                &BRUSSELS_ADMIN[0],
                json!({"NAMEFRE": "Bruxelles", "NAMEDUT": "Brussel", "NISCODE": "21004"})
            ),
            FindingKind::AdminUnit {
                level: AdminUnitLevel::Municipality,
                name: "Bruxelles".into(),
                code: "21004".into()
            }
        );
        assert_eq!(
            kind(
                &WALLONIA_ADMIN[0],
                json!({"NAMEFRE": "Namur", "ADMUKEY": "92094"})
            ),
            FindingKind::AdminUnit {
                level: AdminUnitLevel::Municipality,
                name: "Namur".into(),
                code: "92094".into()
            }
        );
        assert_eq!(
            kind(
                &WALLONIA_ADMIN[1],
                json!({"NAMEFRE": "Province de Namur", "ADPRKEY": "90000"})
            ),
            FindingKind::AdminUnit {
                level: AdminUnitLevel::County,
                name: "Province de Namur".into(),
                code: "90000".into()
            }
        );
        // A unit without a name says nothing; without a code it is still a unit.
        let nameless = slim(feature(json!({"NISCODE": "1"})), &["NAAM", "NISCODE"]).unwrap();
        assert!(flemish_municipality(&nameless, "").is_none());
        let codeless = slim(feature(json!({"NAAM": "Gent"})), &["NAAM", "NISCODE"]).unwrap();
        assert!(matches!(
            flemish_municipality(&codeless, ""),
            Some(FindingKind::AdminUnit { code, .. }) if code.is_empty()
        ));
    }

    #[test]
    fn a_nature_area_is_a_protected_object_with_the_name_of_its_service() {
        let natura = |layer: &Layer, p: Value| match found(layer, p) {
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::Natura2000Be,
                name,
                citation: None,
            } => name,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            natura(&FLANDERS_NATURE[0], json!({"naam": "Hobokense Polder"})).as_deref(),
            Some("Hobokense Polder")
        );
        assert_eq!(
            natura(&FLANDERS_NATURE[1], json!({"gebnaam": "Durme"})).as_deref(),
            Some("Durme")
        );
        assert_eq!(
            natura(
                &BRUSSELS_NATURE[0],
                json!({"naam": "Moensbergmoeras", "nom": "Marais du Moensberg"})
            )
            .as_deref(),
            Some("Moensbergmoeras")
        );
        assert_eq!(
            natura(&WALLONIA_NATURE[0], json!({"NOM": "Vallée de la Mehaigne"})).as_deref(),
            Some("Vallée de la Mehaigne")
        );
        assert_eq!(natura(&WALLONIA_NATURE[0], json!({})), None);
        let reserve = |layer: &Layer, p: Value| match found(layer, p) {
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::ProtectedAreaBe,
                name,
                ..
            } => name,
            other => panic!("{other:?}"),
        };
        for (layer, properties, name) in [
            (
                &FLANDERS_NATURE[2],
                json!({"resnaam": "Scheldebroeken"}),
                "Scheldebroeken",
            ),
            (
                &FLANDERS_NATURE[3],
                json!({"naam": "De Moervaart"}),
                "De Moervaart",
            ),
            (&FLANDERS_NATURE[4], json!({"naam": "Bosland"}), "Bosland"),
            (
                &FLANDERS_NATURE[5],
                json!({"naam_": "Het Zwin"}),
                "Het Zwin",
            ),
            (
                &BRUSSELS_NATURE[1],
                json!({"naam": "Rood Klooster"}),
                "Rood Klooster",
            ),
            (&WALLONIA_NATURE[1], json!({"NOM": "Lembrée"}), "Lembrée"),
            (
                &WALLONIA_NATURE[4],
                json!({"NOM": "Coeur de Condroz"}),
                "Coeur de Condroz",
            ),
            (&WALLONIA_NATURE[5], json!({"NOM": "Grotte"}), "Grotte"),
        ] {
            assert_eq!(reserve(layer, properties).as_deref(), Some(name));
        }
    }

    #[test]
    fn the_protected_zone_of_the_sonian_forest_names_its_zone() {
        let zone = |p: Value| match found(&BRUSSELS_NATURE[2], p) {
            FindingKind::ProtectedObject {
                kind: ProtectedObjectKind::ProtectedAreaBe,
                name: Some(name),
                ..
            } => name,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            zone(json!({"statut": "Zone de protection spéciale 2"})),
            "Forêt de Soignes / Zoniënwoud (Zone de protection spéciale 2)"
        );
        assert_eq!(zone(json!({})), "Forêt de Soignes / Zoniënwoud");
    }

    #[test]
    fn a_monument_is_its_kind_with_a_page_of_the_publisher() {
        let monument = |layer: &Layer, p: Value| match found(layer, p) {
            FindingKind::Monument { kind, link } => (kind, link),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            monument(
                &FLANDERS_HERITAGE[0],
                json!({"type_naam": "beschermd monument",
                       "url": "https://inventaris.onroerenderfgoed.be/aanduidingsobjecten/10540"})
            ),
            (
                "beschermd monument".to_string(),
                Some(
                    "https://inventaris.onroerenderfgoed.be/aanduidingsobjecten/10540".to_string()
                )
            )
        );
        // A feature without a type takes the kind of its layer; a link elsewhere is none.
        assert_eq!(
            monument(
                &FLANDERS_HERITAGE[3],
                json!({"url": "https://example.org/x"})
            ),
            ("beschermde archeologische site".to_string(), None)
        );
        assert_eq!(
            monument(
                &BRUSSELS_HERITAGE[0],
                json!({"BESCHERMD_ALS_FR": "Monument", "MS": "Ensemble"})
            ),
            ("Monument".to_string(), None)
        );
        assert_eq!(
            monument(&BRUSSELS_HERITAGE[0], json!({"MS": "Ensemble"})),
            ("Ensemble".to_string(), None)
        );
        assert_eq!(
            monument(&BRUSSELS_HERITAGE[1], json!({})),
            ("zone de protection".to_string(), None)
        );
        let kinds: Vec<_> = WALLONIA_HERITAGE
            .iter()
            .map(|l| {
                monument(
                    l,
                    json!({"LIENDOC": "http://territoire.wallonie.be/fr/liendoc/BC_PAT/1"}),
                )
            })
            .collect();
        assert_eq!(
            kinds.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
            [
                "monument classé",
                "site classé",
                "ensemble architectural classé",
                "site archéologique classé",
                "zone de protection"
            ]
        );
        assert!(kinds.iter().all(|(_, link)| link.as_deref()
            == Some("https://territoire.wallonie.be/fr/liendoc/BC_PAT/1")));
    }

    #[test]
    fn only_a_page_of_the_publisher_is_a_link() {
        let link = |url: &str| link_below(Some(url.to_string()), "a.example/");
        assert_eq!(
            link("https://a.example/x").as_deref(),
            Some("https://a.example/x")
        );
        assert_eq!(
            link("http://a.example/x").as_deref(),
            Some("https://a.example/x")
        );
        assert_eq!(link("http://b.example/x"), None);
        assert_eq!(link("a.example/x"), None);
        assert_eq!(link("ftp://a.example/x"), None);
        assert_eq!(link_below(None, "a.example/"), None);
    }

    #[test]
    fn an_answer_that_is_no_geojson_is_an_error_with_its_start() {
        let url = "https://gis.urban.brussels/x";
        let error = read_page(url, b"<?xml version='1.0'?><ExceptionReport/>").unwrap_err();
        assert!(error.to_string().contains("not GeoJSON"), "{error}");
        assert!(error.to_string().contains("ExceptionReport"), "{error}");
        let error = read_page(url, br#"{"error": {"code": 400}}"#).unwrap_err();
        assert!(error.to_string().contains("FeatureCollection"), "{error}");
    }

    #[test]
    fn a_feature_without_a_shape_is_dropped_and_a_broken_one_is_no_finding() {
        let bare = json!({"type": "Feature", "geometry": null, "properties": {"NAAM": "x"}});
        assert!(slim(bare, &["NAAM"]).is_none());
        assert!(slim(json!({"type": "Feature", "properties": {}}), &["NAAM"]).is_none());
        let broken = json!({"type": "Feature", "geometry": {"type": "Nope"}, "properties": {}});
        for source in all() {
            let layer = source.info().layers[0];
            assert!(
                source
                    .findings(layer, std::slice::from_ref(&broken))
                    .is_empty()
            );
            assert!(source.findings("other", &[feature(json!({}))]).is_empty());
        }
    }

    #[test]
    fn a_source_reads_its_layers_in_the_order_of_its_table_and_keeps_what_the_notes_read() {
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &format!(
                "{VRBG_WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=VRBG:Refgem"
            ),
            collection(vec![feature(
                json!({"NAAM": "Gent", "NISCODE": "44021", "TERRID": 7}),
            )]),
        );
        fetcher.insert_prefix(
            &format!(
                "{VRBG_WFS}?SERVICE=WFS&VERSION=2.0.0&REQUEST=GetFeature&TYPENAMES=VRBG:Refprv"
            ),
            collection(vec![
                feature(json!({"NAAM": "Oost-Vlaanderen"})),
                feature(json!({"NAAM": "West-Vlaanderen"})),
            ]),
        );
        let dir = tempfile::tempdir().unwrap();
        let source = &all()[0];
        let layers = source
            .fetch(&fetcher, &rect(3.72, 51.05), &dir.path().join("a.part"))
            .unwrap();
        assert_eq!((layers[0].len(), layers[1].len()), (1, 2));
        assert_eq!(
            layers[0][0]["properties"],
            json!({"NAAM": "Gent", "NISCODE": "44021"})
        );
        let units = source.findings("municipalities", &layers[0]);
        assert_eq!(units.len(), 1);
        assert!(matches!(units[0].geometry, Geometry::Polygon(_)));
        assert_eq!(source.findings("provinces", &layers[1]).len(), 2);
    }

    #[test]
    fn a_failing_service_is_an_error() {
        let fetcher = MapFetcher::default();
        fetcher.failing.borrow_mut().push(FLANDERS_WFS.to_string());
        let dir = tempfile::tempdir().unwrap();
        assert!(
            all()[1]
                .fetch(&fetcher, &rect(3.72, 51.05), &dir.path().join("a.part"))
                .is_err()
        );
    }
}
