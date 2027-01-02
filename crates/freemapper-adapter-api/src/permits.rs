// SPDX-License-Identifier: AGPL-3.0-or-later

//! Sources of the permit notes a region adapter brings (ADR 0120): services of a state that say
//! more about a map area than the national sources do, such as the Bezirk of a city state, its
//! green spaces, the land the state owns, the monuments, the protected objects and the offices
//! of the forest administration (ADR 0124).
//!
//! An adapter names its sources ([`crate::adapter::RegionAdapter::permit_sources`]); the engine
//! asks them, behind the hosts of the adapter, only when permit notes are asked for and the map
//! area touches the ground of the adapter. A source fetches raw GeoJSON features, one list per
//! layer, and turns stored features into typed [`PermitFinding`]s. What a finding means is
//! the same for every region; only the source knows the attribute names of its service.

use std::path::Path;

use geo_types::{Geometry, Rect};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cache::CacheDir;
use crate::error::FetchError;
use crate::fetch::Fetcher;

/// A service of a region adapter that gives findings for the permit notes.
pub trait PermitSource: Send + Sync {
    /// What the engine needs to store the layers and to name the source.
    fn info(&self) -> &PermitSourceInfo;

    /// The features of every layer of [`PermitSourceInfo::layers`] inside `bbox` (WGS 84,
    /// x = longitude, y = latitude), one list per layer in that order. Each answer may stream
    /// into the file `part`. Stops at the first layer that fails: a service that is down is not
    /// asked again for its other layers.
    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError>;

    /// [`Self::fetch`] with the shared download cache at hand (ADR 0132), what the engine
    /// calls. A source that downloads a file for the whole state keeps it there and asks the
    /// server again only for a newer one; every other source fetches as [`Self::fetch`] does.
    fn fetch_cached(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        _cache: &CacheDir,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        self.fetch(fetcher, bbox, part)
    }

    /// Whether this source covers any of the requested WGS 84 bounding box.
    /// The default is the coverage of the enclosing adapter.
    fn applies_to(&self, _bbox: &Rect<f64>) -> bool {
        true
    }

    /// The country whose law the hints of this source's notes quote (ADR 0201), or `None` for the
    /// general hints of a region without the German national sources. Only a source that fills
    /// sections the hints of a country read (protected objects, administrative units,
    /// monuments) needs to say it.
    fn country(&self) -> Option<crate::info::Country> {
        None
    }

    /// The findings of the stored features of the layer `layer` (a key of
    /// [`PermitSourceInfo::layers`]), geometries in WGS 84 with x = longitude. A feature that
    /// says nothing usable is left out.
    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding>;
}

/// The facts of a [`PermitSource`].
#[derive(Debug, Clone, PartialEq)]
pub struct PermitSourceInfo {
    /// The key of the source: a plain name (lower-case letters, digits, `-`), unique within the
    /// adapter. The engine stores its layers as `<key>-<layer>.geojson`.
    pub key: &'static str,
    /// The name of the publisher, the same for all sources of one portal ("Geoportal Berlin");
    /// the notes give the sources of one name one line in their table.
    pub label: Wording,
    /// What the source holds, short ("district borders").
    pub what: Wording,
    /// The credit line or licence text, verbatim as the publisher gives it.
    /// The report substitutes {date} or {year} from the date the source was read.
    pub credit: &'static str,
    /// A note of the publisher on what the data are worth, verbatim; `None` when it has none.
    pub note: Option<&'static str>,
    /// The source answers only at points (ADR 0139): its findings are the cells around the
    /// points it was asked at, so a share is an estimate and what lies between the points can
    /// be missed. The notes say so.
    pub sampled: bool,
    /// Where the data of the source are not complete although they cover its state ("the city
    /// of Potsdam keeps its own list"), in the words of the notes; `None` for complete data
    /// (ADR 0144).
    pub gaps: Option<Wording>,
    /// The keys of the layers (plain names), in the order of [`PermitSource::fetch`].
    pub layers: &'static [&'static str],
    /// The sections of the notes the findings of the source fill. A section is left out of the
    /// notes when one source that fills it could not be read.
    pub sections: &'static [PermitSection],
    /// For a source of districts: whose offices the hints of its districts name (ADR 0129).
    /// `None` for every other source.
    pub offices: Option<DistrictOffices>,
}

/// The offices of a city state's districts, as the hints name them: each city state splits the
/// tasks between its Bezirksämter and its central offices in its own way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DistrictOffices {
    /// Berlin: Ordnungsamt and Straßen- und Grünflächenamt of the Bezirksamt, and its lower
    /// monument and nature conservation authorities.
    Berlin,
    /// Hamburg: the Bezirksamt with its Fachamt Management des öffentlichen Raumes; the
    /// monuments are the central Denkmalschutzamt's.
    Hamburg,
}

impl DistrictOffices {
    /// Whether one central office looks after the monuments of all districts, so the notes
    /// name it once and not per district.
    pub fn central_monuments(self) -> bool {
        matches!(self, DistrictOffices::Hamburg)
    }

    /// The name of the offices in the arguments of a hint, as `permits.json` stores it.
    pub fn key(self) -> &'static str {
        match self {
            DistrictOffices::Berlin => "berlin",
            DistrictOffices::Hamburg => "hamburg",
        }
    }
}

/// A text in the languages of the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wording {
    pub en: &'static str,
    pub de: &'static str,
}

/// The sections of the permit notes a regional source can fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermitSection {
    /// The districts of a city state (Bezirke).
    Districts,
    /// Public green spaces, and playgrounds as a count.
    GreenSpaces,
    /// Land of public owners.
    Owners,
    Monuments,
    /// Protected objects the national sources do not have.
    ProtectedObjects,
    /// The offices of the forest administration and their units (ADR 0124).
    ForestUnits,
    /// The forest the state owns.
    StateForest,
    /// Water protection areas with their zone (ADR 0129).
    WaterProtection,
    /// Forest with a function or a protection of forest law: Erholungswald, Bannwald,
    /// Naturwald, areas closed to the public.
    ForestFunctions,
    /// The administrative units the area lies in (ADR 0181): where the national VG250 does not
    /// apply, a region brings its own.
    AdminUnits,
    /// The register of monuments of a region that gives no position (ADR 0184): the monuments
    /// in the rectangle around the map area, counted, with their names.
    MonumentRegister,
    /// The register of archaeological monuments of a region that gives no position (ADR 0190):
    /// the sites in the rectangle around the map area, counted, with their names.
    ArchaeologyRegister,
    /// The monuments of history of a region, with their positions (ADR 0191): the notes count
    /// those in the map area and those that lie only in the rectangle around it, with names.
    HistoryRegister,
}

/// One finding of a regional source with its geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct PermitFinding {
    pub kind: FindingKind,
    /// WGS 84, x = longitude, y = latitude: an area, or a point for an object.
    pub geometry: Geometry<f64>,
}

/// What a finding says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindingKind {
    /// A district with an office of its own (a Bezirk with its Bezirksamt).
    District { name: String },
    /// A public green space.
    GreenSpace {
        name: String,
        /// The district whose office looks after it.
        district: Option<String>,
        /// Whether it is dedicated for public use, as the data write it ("gewidmet").
        dedication: Option<String>,
    },
    /// A public playground; the notes count them.
    Playground,
    /// A parcel of a public owner. `owner` is the name as the data write it ("Land Berlin")
    /// for an owner the source names; `None` for another public owner, whose name the notes
    /// leave out. A source names only owners from a fixed list of public bodies, so the notes
    /// never carry the name of a person, whatever the data hold.
    OwnerShare { owner: Option<String> },
    /// A listed monument.
    Monument {
        /// The kind as the data write it ("Baudenkmal", "Gartendenkmal").
        kind: String,
        /// The entry of the monument in the list of the state.
        link: Option<String>,
    },
    /// A monument of a register that gives no position: it lies somewhere in the rectangle the
    /// source asked, which the finding's geometry then is (ADR 0184). The name as the register
    /// writes it; `None` when it writes none.
    RegisterMonument { name: Option<String> },
    /// An archaeological monument of a register that gives no position: it lies somewhere in the
    /// rectangle the source asked, which the finding's geometry then is (ADR 0190).
    RegisterArchaeology { name: Option<String> },
    /// A monument of history (Polish Pomnik historii) with its true position (ADR 0191). A
    /// monument can come in several parts (polygons, lines, points) with one `id`; the notes
    /// count it once.
    RegisterHistory { id: String, name: Option<String> },
    /// The unit of a forest administration the area belongs to. All three as the notes print
    /// them, proper names in German in every language.
    ForestUnit {
        /// The administration ("Landesbetrieb Forst Brandenburg").
        administration: String,
        /// Its office in charge ("Oberförsterei Barnim").
        office: String,
        /// The unit below the office ("Revier Werneuchen").
        unit: Option<String>,
    },
    /// Forest of the state. `owner` is the body as the notes name it ("Bundesland
    /// Nordrhein-Westfalen"), `office` the forest office that looks after it.
    StateForest {
        owner: String,
        office: Option<String>,
    },
    /// A water protection area or one of its zones.
    WaterProtection {
        /// The name of the area ("Baursberg").
        name: Option<String>,
        /// The zone as the data write it ("Schutzzone III", "Zone IIIB").
        zone: Option<String>,
        /// The ordinance, as the data cite it.
        citation: Option<String>,
        /// The authority in charge of the area, as the data name it ("Landratsamt
        /// Ludwigsburg"); `None` when the data name none (ADR 0143).
        authority: Option<String>,
    },
    /// Forest with a function or a protection of forest law.
    ForestFunction {
        kind: ForestFunctionKind,
        /// The name of the area, or what the data say about it ("von hoher Bedeutung").
        name: Option<String>,
    },
    /// An administrative unit the area lies in, the name as the register writes it, with the
    /// code of the register (ADR 0181).
    AdminUnit {
        level: AdminUnitLevel,
        name: String,
        code: String,
    },
    /// A protected object of nature conservation law.
    ProtectedObject {
        kind: ProtectedObjectKind,
        /// The name of the object or, for a tree, its species.
        name: Option<String>,
        /// The legal act, as the data cite it.
        citation: Option<String>,
    },
}

/// The levels of administrative unit a region brings, top down (ADR 0181).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdminUnitLevel {
    /// The first level below the state (Polish województwo).
    Region,
    /// The second level (Polish powiat, Czech okres).
    County,
    /// A local authority district, such as a Czech ORP (ADR 0201) or a British council area.
    AuthorityDistrict,
    /// The municipality (Polish gmina).
    Municipality,
}

/// How the notes write the code of an administrative unit: the text of the catalogs of the
/// program that takes `name` and `code`, and what stands before the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdminCodeLabel {
    pub message: &'static str,
    pub prefix: &'static str,
}

impl AdminCodeLabel {
    /// The code alone, or after the name of its register in `prefix`.
    pub const fn after(prefix: &'static str) -> Self {
        Self {
            message: "permits-admin-unit-code-plain",
            prefix,
        }
    }
}

/// The kinds of protected object the national sources do not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProtectedObjectKind {
    /// A Naturdenkmal: a tree, a boulder or a small area (§ 28 BNatSchG).
    NaturalMonument,
    /// A geschützter Landschaftsbestandteil (§ 29 BNatSchG).
    ProtectedLandscapePart,
    /// A gesetzlich geschütztes Biotop (§ 30 BNatSchG or the state's law); its name is the type
    /// of biotope (ADR 0146).
    Biotope,
    /// An area with special rules inside a protected area.
    SpecialRules,
    /// A Polish national park (park narodowy), without its buffer zone (ADR 0175).
    NationalPark,
    /// The buffer zone (otulina) of a Polish national or landscape park.
    ParkBufferZone,
    /// A Polish landscape park (park krajobrazowy).
    LandscapePark,
    /// A Polish nature reserve (rezerwat przyrody).
    NatureReserve,
    /// A Polish protected landscape area (obszar chronionego krajobrazu).
    ProtectedLandscapeArea,
    /// A Natura 2000 site for habitats (special area of conservation, `PLH` or `PLC`).
    Natura2000Habitats,
    /// A Natura 2000 site for birds (special protection area, `PLB`).
    Natura2000Birds,
    /// A Polish ecological site (użytek ekologiczny).
    EcologicalSite,
    /// A Polish nature and landscape complex (zespół przyrodniczo-krajobrazowy).
    LandscapeComplex,
    /// A Polish documentation site (stanowisko dokumentacyjne): a geological or similar
    /// site of scientific interest.
    DocumentationSite,
    /// A Polish natural monument (pomnik przyrody): a tree, a boulder or a small area. Not
    /// [`Self::NaturalMonument`], whose notes name the German term and law.
    NaturalMonumentPl,
    /// A Czech national park (národní park, NP; ADR 0201).
    NationalParkCz,
    /// A Czech protected landscape area (chráněná krajinná oblast, CHKO).
    ProtectedLandscapeAreaCz,
    /// A Czech national nature reserve (národní přírodní rezervace, NPR).
    NationalNatureReserve,
    /// A Czech national natural monument (národní přírodní památka, NPP).
    NationalNatureMonument,
    /// A Czech nature reserve (přírodní rezervace, PR).
    NatureReserveCz,
    /// A Czech natural monument (přírodní památka, PP).
    NatureMonumentCz,
    /// The protective zone (ochranné pásmo) of a Czech reserve or natural monument.
    ProtectiveZoneCz,
    /// A zone of nature protection of a Czech national park or protected landscape area
    /// (zóna ochrany přírody); its name carries the zone.
    NatureZoneCz,
    /// A Czech Natura 2000 site for habitats (evropsky významná lokalita, EVL).
    Natura2000HabitatsCz,
    /// A Czech Natura 2000 site for birds (ptačí oblast, PO).
    Natura2000BirdsCz,
    /// A Czech memorial tree (památný strom), a single tree or a group.
    MemorialTree,
    /// A Swedish national park (nationalpark; 7 kap. 2 § miljöbalken, ADR 0218).
    NationalParkSe,
    /// A Swedish nature reserve (naturreservat), also an old naturvårdsområde, which the Code
    /// counts as a nature reserve.
    NatureReserveSe,
    /// A Swedish cultural reserve (kulturreservat).
    CultureReserveSe,
    /// A Swedish nature monument (naturminne).
    NatureMonumentSe,
    /// A Swedish biotope protection area (biotopskyddsområde).
    BiotopeProtectionSe,
    /// A Swedish animal and plant protection area (djur- och växtskyddsområde).
    AnimalPlantProtectionSe,
    /// A Swedish landscape image protection area (landskapsbildsskyddsområde), the older form.
    LandscapeImageProtectionSe,
    /// A Swedish water protection area (vattenskyddsområde).
    WaterProtectionAreaSe,
    /// A Swedish temporary ban (interimistiskt förbud) before an area is protected.
    InterimBanSe,
    /// The Swiss National Park (ADR 0221).
    NationalParkCh,
    /// A Swiss park of national importance other than the National Park: a regional nature park
    /// or a nature discovery park.
    NatureParkCh,
    /// An object of a federal inventory of nature conservation in Switzerland (BLN, floodplains,
    /// fens, bogs, mire landscapes, amphibian spawning sites, dry meadows and pastures).
    FederalInventoryCh,
    /// A federal game reserve (Jagdbanngebiet) or a water and migratory bird reserve of
    /// Switzerland.
    GameReserveCh,
    /// A forest reserve (Waldreservat) of a canton, as the federal office collects them.
    ForestReserveCh,
    /// A Swiss site of the Emerald network of the Bern Convention.
    EmeraldSiteCh,
    /// A wildlife quiet zone (Wildruhezone) of a canton.
    WildlifeQuietZoneCh,
    /// An Austrian national park (Nationalpark), or a zone of it (ADR 0224). Nature conservation
    /// is a matter of the states, so each park has an act of its state.
    NationalParkAt,
    /// An Austrian nature reserve (Naturschutzgebiet), or a zone of it.
    NatureReserveAt,
    /// An Austrian European protected area (Europaschutzgebiet): a Natura 2000 site for habitats
    /// or for birds.
    EuropeanProtectedAreaAt,
    /// An Austrian landscape protection area (Landschaftsschutzgebiet).
    LandscapeProtectionAt,
    /// An Austrian protected landscape part (geschützter Landschaftsteil).
    ProtectedLandscapePartAt,
    /// An Austrian nature park (Naturpark).
    NatureParkAt,
    /// An Austrian biosphere park (Biosphärenpark), or a zone of it.
    BiosphereReserveAt,
    /// Another Austrian protected area of a state: a quiet area (Ruhegebiet), a plant protection
    /// area, a special protection area and the like.
    OtherProtectedAreaAt,
    /// A Site of Special Scientific Interest in Great Britain.
    SiteOfSpecialScientificInterest,
    /// A French national park (parc national), its core zone (ADR 0241).
    NationalParkFr,
    /// A French national nature reserve (réserve naturelle nationale).
    NationalNatureReserveFr,
    /// A French regional nature reserve (réserve naturelle régionale).
    RegionalNatureReserveFr,
    /// A French Natura 2000 site for habitats (site d'importance communautaire, zone spéciale de
    /// conservation).
    Natura2000HabitatsFr,
    /// A French Natura 2000 site for birds (zone de protection spéciale).
    Natura2000BirdsFr,
    /// A ZNIEFF of type I (zone naturelle d'intérêt écologique, faunistique et floristique): an
    /// inventory, not a protection, so the notes give no authority for it.
    Znieff1Fr,
    /// A ZNIEFF of type II, an inventory like type I.
    Znieff2Fr,
    /// An order for the protection of a biotope (arrêté de protection de biotope).
    BiotopeOrderFr,
    /// A French regional nature park (parc naturel régional).
    RegionalNatureParkFr,
    /// Land of the Conservatoire du littoral.
    CoastalConservatoryFr,
    /// A biological reserve (réserve biologique) of the forest of the State or of a commune.
    BiologicalReserveFr,
    /// A forest of the State (forêt domaniale), under the forest regime and managed by the ONF.
    StateForestFr,
    /// Another public forest (forêt communale, départementale, of an établissement public),
    /// under the forest regime and managed by the ONF.
    PublicForestFr,
    /// An Area of Special Scientific Interest in Northern Ireland (ADR 0248).
    AreaOfSpecialScientificInterest,
    /// A Special Area of Conservation of the United Kingdom, a Natura 2000 site for habitats.
    SpecialAreaOfConservation,
    /// A Special Protection Area of the United Kingdom, a Natura 2000 site for birds.
    SpecialProtectionArea,
    /// A wetland of international importance under the Ramsar Convention.
    RamsarSite,
    /// A national nature reserve or a nature reserve in Northern Ireland.
    NatureReserveNi,
    /// A Dutch Natura 2000 area (Natura 2000-gebied, ADR 0268), for habitats, for birds or both.
    Natura2000Nl,
    /// A Danish Natura 2000 area (habitat or bird protection area, ADR 0273).
    Natura2000Dk,
    /// A Norwegian protected area (verneområde): national park, nature reserve, landscape
    /// protection area and the other protections of the Nature Diversity Act (ADR 0275).
    ProtectedAreaNo,
    /// A Finnish Natura 2000 area (special area of conservation, special protection area or a
    /// proposed site, ADR 0279).
    Natura2000Fi,
    /// A Finnish nature reserve (luonnonsuojelualue) of the State or of private land, or a
    /// wilderness area (erämaa-alue, ADR 0279).
    ProtectedAreaFi,
    /// An Estonian Natura 2000 area (loodusala or linnuala, ADR 0323).
    Natura2000Ee,
    /// An Estonian protected area (kaitseala, hoiuala) or protected single object of nature
    /// (kaitstav looduse üksikobjekt, ADR 0323).
    ProtectedAreaEe,
    /// An Italian Natura 2000 site (ZSC or ZPS, ADR 0334).
    Natura2000It,
    /// A natural park of Trentino or the national park of the Stelvio (ADR 0334).
    ParkTn,
    /// A provincial nature reserve of Trentino (riserva naturale provinciale, ADR 0334).
    ReserveTn,
    /// A Belgian Natura 2000 area of one of the three regions (ADR 0285).
    Natura2000Be,
    /// A Belgian nature reserve, a nationally or regionally protected nature area, a national
    /// park or a Ramsar site of one of the three regions (ADR 0285).
    ProtectedAreaBe,
}

/// The functions and protections of forest the notes know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ForestFunctionKind {
    /// Erholungswald: forest declared or mapped for recreation.
    Recreation,
    /// Bannwald or Schutzwald: forest that may not be cleared.
    Protected,
    /// Naturwald, Naturwaldzelle, Totalreservat, Wildnisentwicklungsgebiet: left to itself.
    Natural,
    /// An area of forest closed to the public.
    Closed,
}

/// Whether a water protection zone is one of the inner zones (I or II), where events are
/// usually ruled out; `None` when the text names no zone the notes can read. "IIIA", "III B"
/// and "Zone 3" are outer zones.
pub fn inner_zone(zone: &str) -> Option<bool> {
    let upper = zone.to_uppercase();
    let words: Vec<&str> = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let level = words.iter().rev().find_map(|word| {
        let roman = word.trim_end_matches(['A', 'B', 'C']);
        match roman {
            "I" | "1" => Some(1),
            "II" | "2" => Some(2),
            "III" | "3" | "IV" | "4" => Some(3),
            _ => None,
        }
    })?;
    Some(level <= 2)
}

impl ProtectedObjectKind {
    /// Whether the lower nature conservation authority looks after the object itself. Every
    /// Polish and Czech kind counts: the notes name the park administration and the regional
    /// directorate for them (ADR 0175). The French ZNIEFF are an inventory without a protection
    /// and the French public forests are no nature object, so they do not (ADR 0241).
    pub fn needs_nature_authority(self) -> bool {
        !matches!(
            self,
            ProtectedObjectKind::SpecialRules
                | ProtectedObjectKind::Znieff1Fr
                | ProtectedObjectKind::Znieff2Fr
                | ProtectedObjectKind::StateForestFr
                | ProtectedObjectKind::PublicForestFr
        )
    }
}

/// Whether `name` can be the key of a source or a layer: lower-case letters, digits and `-`,
/// starting with a letter or a digit. It becomes part of a file name.
pub fn plain_key(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A WFS permit source as a manifest declares it (`[[permits.wfs]]`, issue #273): the same table
/// the code of a state wrote in Rust, as owned data. A [`PermitSourceFactory`] turns it into a
/// source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredWfs {
    /// The key of the source, as [`PermitSourceInfo::key`].
    pub key: String,
    pub label: DeclaredWording,
    pub what: DeclaredWording,
    pub credit: String,
    /// Where the data are not complete although they cover the state; see
    /// [`PermitSourceInfo::gaps`].
    pub gaps: Option<DeclaredWording>,
    pub sections: Vec<PermitSection>,
    /// The address of the service, or, for a shapefile, of the zip that holds it; empty for a
    /// source asked at points, whose layers name their own services.
    pub url: String,
    /// The `outputFormat` for GeoJSON or GML; empty for a shapefile.
    pub output_format: String,
    /// The source is one shapefile in a zip (`[[permits.shapefile]]`, issue #273): `url` is the
    /// zip, `native_crs` the CRS of its positions, and it has one layer without a feature type.
    pub shapefile: bool,
    /// The source is one GeoJSON file for the whole state (`[[permits.geojson]]`, issue #273):
    /// `url` is the file, `native_crs` the CRS of its positions, and it has one layer without a
    /// feature type.
    pub geojson: bool,
    /// The source is an ArcGIS REST map service (`[[permits.arcgis]]`, issue #273, ADR 0148):
    /// `url` is the map service, every layer's `type_name` the number of the layer in it, and
    /// the answers are GeoJSON in WGS 84.
    pub arcgis: bool,
    /// The source is a WMS asked at points (`[[permits.getfeatureinfo]]`, issue #273, ADR 0139):
    /// every layer has a [`DeclaredQuery`] and no feature type.
    pub getfeatureinfo: bool,
    /// The `[[permits.wfs]]` source is a QGIS WMS asked for all features of the map box in one
    /// GetFeatureInfo, with their geometry: every `type_name` is a WMS layer and `output_format`
    /// the `INFO_FORMAT` (ADR 0293).
    pub feature_info: bool,
    /// The service answers GML 3.2 only (ADR 0137).
    pub gml: bool,
    /// The EPSG number of the CRS the service is asked and answers in, where it is not WGS 84
    /// (ADR 0144).
    pub native_crs: Option<u32>,
    /// The offices of the districts of a city state, for a source of its districts
    /// ([`PermitSourceInfo::offices`]).
    pub offices: Option<DistrictOffices>,
    /// A note of the publisher on what the data are worth, verbatim; see
    /// [`PermitSourceInfo::note`].
    pub note: Option<String>,
    pub layers: Vec<DeclaredLayer>,
}

/// [`Wording`] as owned text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredWording {
    pub en: String,
    pub de: String,
}

/// One layer of a declared source: its key, its WFS type and how its features are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredLayer {
    pub key: String,
    pub type_name: String,
    /// The WMS and its layers, for a source asked at points.
    pub query: Option<DeclaredQuery>,
    pub reading: DeclaredReading,
}

/// What a layer of a source asked at points asks: the WMS, the layers it asks at once and
/// whether the layers do not overlap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredQuery {
    pub url: String,
    pub layers: String,
    /// The layers do not overlap (the Reviere of a state): a point keeps its first feature only.
    pub one: bool,
}

/// How the features of a declared layer become findings, with the attributes they read; the
/// kinds are those of the table of a state (ADR 0130).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclaredReading {
    /// A water protection area or zone.
    Water {
        name: String,
        zone: String,
        citation: Option<String>,
        /// The attribute and the value that mark a planned zone.
        planned: Option<(String, String)>,
        /// What the zone of a planned area says in brackets; `geplant` where it is `None`.
        planned_label: Option<String>,
        /// The attribute of the authority in charge.
        authority: Option<String>,
        /// The name is one of a register: without quotes and the number at its end, in the
        /// case of a name.
        register_names: bool,
    },
    /// Forest with a function or protection.
    Function {
        kind: ForestFunctionKind,
        name: Option<String>,
    },
    /// A unit of a forest administration; with `administration_from` the administration is
    /// `administration` and the text of that attribute.
    Unit {
        administration: String,
        administration_from: Option<String>,
        prefix: String,
        office: String,
        /// The office name is what follows this text in the attribute, up to the next `<`.
        office_after: Option<String>,
        /// The name of the smaller unit is what follows the first of this text.
        unit_after: Option<String>,
        /// The attribute and the prefix of a smaller unit within the office (a Revier).
        unit: Option<(String, String)>,
        /// What an office name gets as its prefix.
        rules: DeclaredOfficeRules,
    },
    /// A district of a city state, named by an attribute.
    District { name: String },
    /// A public green space: its name (or, where that is blank, the text of `fallback`) and its
    /// district, which the attribute gives as a number into the list of names.
    GreenSpace {
        name: String,
        fallback: Option<String>,
        /// The attribute of the district and the names its number goes into; without names the
        /// attribute holds the name of the district.
        district: Option<(String, Vec<String>)>,
        /// The attribute that says whether it is dedicated for public use.
        dedication: Option<String>,
        /// The name is that of the park, the part before a comma ("Viktoriapark, Rosengarten").
        park_names: bool,
    },
    /// A public playground; the notes count them.
    Playground,
    /// A parcel of a public owner: the attribute names the owner, and only the owners of the
    /// list come with their name.
    Owner { owner: String, named: Vec<String> },
    /// Forest of the state.
    StateForest {
        owner: String,
        prefix: String,
        office: String,
        /// What an office name gets as its prefix.
        rules: DeclaredOfficeRules,
    },
    /// A protected object of nature conservation law (ADR 0146).
    Object {
        kind: ProtectedObjectKind,
        name: Option<String>,
        citation: Option<String>,
        /// The attribute and the values that make a feature count.
        only: Option<(String, Vec<String>)>,
        /// The attributes a point takes its name from, the first that has a value; an area
        /// takes `name`.
        point_names: Vec<String>,
    },
    /// A listed monument.
    Monument {
        kind: String,
        kind_from: Option<String>,
        /// The attribute of the link and the start it must have.
        link: Option<(String, String)>,
    },
    /// The function of a forest, named by a code: the codes of the table are forest functions,
    /// and the codes of `water` are zones of a drinking water protection area.
    FunctionCode {
        /// The attribute of the code.
        code: String,
        /// The attribute of the name.
        name: Option<String>,
        codes: Vec<DeclaredCode>,
        water: Option<DeclaredWaterCodes>,
    },
}

/// A code of a forest function and what it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredCode {
    pub code: String,
    pub kind: ForestFunctionKind,
    /// The name the notes give the function; it replaces the one of the attribute.
    pub label: Option<String>,
}

/// The codes that stand for a zone of a drinking water protection area: those of `length`
/// characters that start with `prefix`. The attribute `zone` ends in the zone, after `after`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredWaterCodes {
    pub prefix: String,
    pub length: usize,
    pub zone: String,
    pub after: String,
}

/// How the name of a forest office becomes the name the notes give it, where `prefix` alone is
/// not enough: a name that already holds `unless` (in any case) stays as it is, and a name of
/// `exceptions` gets that prefix instead of `prefix`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeclaredOfficeRules {
    /// Names that start with the first text of a pair are the second text, whole.
    pub renames: Vec<(String, String)>,
    pub unless: Option<String>,
    /// Pairs of a name and the prefix it gets.
    pub exceptions: Vec<(String, String)>,
}

/// Makes the sources a manifest declares. The adapter crate that reads the permit services
/// registers one in the registry; an adapter whose manifest declares permit sources needs it.
pub trait PermitSourceFactory: Send + Sync {
    /// The source of `declared`.
    fn wfs(&self, declared: &DeclaredWfs) -> Box<dyn PermitSource>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::RegionAdapter;
    use crate::credit::{CreditLine, UsedSources};
    use crate::estimate::{EstimateArea, EstimateEnv};
    use crate::info::{Names, RegionInfo};
    use crate::records::{AdapterId, EstimateItem};
    use freemapper_georef::crs::Crs;
    use geo_types::MultiPolygon;

    /// An adapter that says only what it must.
    struct Bare {
        info: RegionInfo,
        boundary: MultiPolygon<f64>,
    }

    impl RegionAdapter for Bare {
        fn info(&self) -> &RegionInfo {
            &self.info
        }
        fn boundary(&self) -> &MultiPolygon<f64> {
            &self.boundary
        }
        fn alkis(&self) -> Option<&dyn crate::alkis::AlkisSource> {
            None
        }
        fn attribution(&self, _used: &UsedSources<'_>) -> Vec<CreditLine> {
            Vec::new()
        }
        fn rasters(&self) -> Option<&dyn crate::rasters::RasterBackend> {
            None
        }
        fn estimate(&self, _area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
            Vec::new()
        }
    }

    #[test]
    fn an_adapter_brings_no_permit_source_unless_it_says_so() {
        let id = AdapterId::built_in("bare");
        let bare = Bare {
            info: RegionInfo {
                id: id.clone(),
                provider: id,
                names: Names::new("Bare").with("de", "Kahl"),
                crs: Crs::Utm33,
                country: crate::info::Country::De,
                cadastre_label: "ALKIS",
                coverage: crate::info::Coverage::Full,
                object_id_prefix: None,
                osm: Vec::new(),
                credit_short: None,
                preview: None,
            },
            boundary: MultiPolygon::new(vec![]),
        };
        assert!(bare.permit_sources().is_empty());
    }

    #[test]
    fn keys_are_plain_names() {
        assert!(plain_key("bezirke") && plain_key("a-nd") && plain_key("0x"));
        for bad in ["", "Bezirke", "a_nd", "../x", "a.b", "-a", "a b"] {
            assert!(!plain_key(bad), "{bad}");
        }
    }

    #[test]
    fn inner_zones_are_one_and_two() {
        for inner in ["Schutzzone I", "Zone II", "II", "Zone 2", "Schutzzone IIA"] {
            assert_eq!(inner_zone(inner), Some(true), "{inner}");
        }
        for outer in ["Schutzzone III", "Zone IIIB", "III A", "Zone 3", "IV"] {
            assert_eq!(inner_zone(outer), Some(false), "{outer}");
        }
        for unknown in ["", "WSG", "Zone"] {
            assert_eq!(inner_zone(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn natural_monuments_and_landscape_parts_name_the_nature_authority() {
        assert!(ProtectedObjectKind::NaturalMonument.needs_nature_authority());
        assert!(ProtectedObjectKind::ProtectedLandscapePart.needs_nature_authority());
        assert!(!ProtectedObjectKind::SpecialRules.needs_nature_authority());
    }

    /// The kinds of Northern Ireland have a kebab-case name of their own and name the nature
    /// authority.
    #[test]
    fn the_northern_irish_kinds_are_kebab_case_and_name_the_nature_authority() {
        for (kind, name) in [
            (
                ProtectedObjectKind::AreaOfSpecialScientificInterest,
                "area-of-special-scientific-interest",
            ),
            (
                ProtectedObjectKind::SpecialAreaOfConservation,
                "special-area-of-conservation",
            ),
            (
                ProtectedObjectKind::SpecialProtectionArea,
                "special-protection-area",
            ),
            (ProtectedObjectKind::RamsarSite, "ramsar-site"),
            (ProtectedObjectKind::NatureReserveNi, "nature-reserve-ni"),
        ] {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    #[test]
    fn every_polish_kind_names_the_nature_authority() {
        for kind in [
            ProtectedObjectKind::NationalPark,
            ProtectedObjectKind::ParkBufferZone,
            ProtectedObjectKind::LandscapePark,
            ProtectedObjectKind::NatureReserve,
            ProtectedObjectKind::ProtectedLandscapeArea,
            ProtectedObjectKind::Natura2000Habitats,
            ProtectedObjectKind::Natura2000Birds,
            ProtectedObjectKind::EcologicalSite,
            ProtectedObjectKind::LandscapeComplex,
            ProtectedObjectKind::DocumentationSite,
            ProtectedObjectKind::NaturalMonumentPl,
        ] {
            assert!(kind.needs_nature_authority(), "{kind:?}");
        }
    }

    #[test]
    fn every_czech_kind_names_the_nature_authority() {
        for kind in [
            ProtectedObjectKind::NationalParkCz,
            ProtectedObjectKind::ProtectedLandscapeAreaCz,
            ProtectedObjectKind::NationalNatureReserve,
            ProtectedObjectKind::NationalNatureMonument,
            ProtectedObjectKind::NatureReserveCz,
            ProtectedObjectKind::NatureMonumentCz,
            ProtectedObjectKind::ProtectiveZoneCz,
            ProtectedObjectKind::NatureZoneCz,
            ProtectedObjectKind::Natura2000HabitatsCz,
            ProtectedObjectKind::Natura2000BirdsCz,
            ProtectedObjectKind::MemorialTree,
        ] {
            assert!(kind.needs_nature_authority(), "{kind:?}");
        }
    }

    #[test]
    fn the_levels_of_administrative_unit_run_top_down() {
        use AdminUnitLevel::*;
        assert!(Region < County && County < AuthorityDistrict && AuthorityDistrict < Municipality);
        let name = |level| serde_json::to_value(level).unwrap();
        assert_eq!(name(AuthorityDistrict), "authority-district");
    }

    #[test]
    fn the_names_of_the_czech_kinds_in_permits_json_are_kebab_case() {
        let name = |kind| serde_json::to_value(kind).unwrap();
        assert_eq!(
            name(ProtectedObjectKind::NationalParkCz),
            "national-park-cz"
        );
        assert_eq!(
            name(ProtectedObjectKind::NationalNatureReserve),
            "national-nature-reserve"
        );
        assert_eq!(name(ProtectedObjectKind::MemorialTree), "memorial-tree");
        assert_eq!(
            name(ProtectedObjectKind::Natura2000BirdsCz),
            "natura2000-birds-cz"
        );
    }

    /// Every Swedish kind names the nature authority and has a kebab-case name of its own.
    #[test]
    fn the_swedish_kinds_name_the_nature_authority_and_are_kebab_case() {
        let kinds = [
            (ProtectedObjectKind::NationalParkSe, "national-park-se"),
            (ProtectedObjectKind::NatureReserveSe, "nature-reserve-se"),
            (ProtectedObjectKind::CultureReserveSe, "culture-reserve-se"),
            (ProtectedObjectKind::NatureMonumentSe, "nature-monument-se"),
            (
                ProtectedObjectKind::BiotopeProtectionSe,
                "biotope-protection-se",
            ),
            (
                ProtectedObjectKind::AnimalPlantProtectionSe,
                "animal-plant-protection-se",
            ),
            (
                ProtectedObjectKind::LandscapeImageProtectionSe,
                "landscape-image-protection-se",
            ),
            (
                ProtectedObjectKind::WaterProtectionAreaSe,
                "water-protection-area-se",
            ),
            (ProtectedObjectKind::InterimBanSe, "interim-ban-se"),
        ];
        for (kind, name) in kinds {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    /// Every Swiss kind names the nature authority and has a kebab-case name of its own.
    #[test]
    fn the_swiss_kinds_name_the_nature_authority_and_are_kebab_case() {
        let kinds = [
            (ProtectedObjectKind::NationalParkCh, "national-park-ch"),
            (ProtectedObjectKind::NatureParkCh, "nature-park-ch"),
            (
                ProtectedObjectKind::FederalInventoryCh,
                "federal-inventory-ch",
            ),
            (ProtectedObjectKind::GameReserveCh, "game-reserve-ch"),
            (ProtectedObjectKind::ForestReserveCh, "forest-reserve-ch"),
            (ProtectedObjectKind::EmeraldSiteCh, "emerald-site-ch"),
            (
                ProtectedObjectKind::WildlifeQuietZoneCh,
                "wildlife-quiet-zone-ch",
            ),
        ];
        for (kind, name) in kinds {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    /// Every Austrian kind names the nature authority and has a kebab-case name of its own.
    #[test]
    fn the_austrian_kinds_name_the_nature_authority_and_are_kebab_case() {
        let kinds = [
            (ProtectedObjectKind::NationalParkAt, "national-park-at"),
            (ProtectedObjectKind::NatureReserveAt, "nature-reserve-at"),
            (
                ProtectedObjectKind::EuropeanProtectedAreaAt,
                "european-protected-area-at",
            ),
            (
                ProtectedObjectKind::LandscapeProtectionAt,
                "landscape-protection-at",
            ),
            (
                ProtectedObjectKind::ProtectedLandscapePartAt,
                "protected-landscape-part-at",
            ),
            (ProtectedObjectKind::NatureParkAt, "nature-park-at"),
            (
                ProtectedObjectKind::BiosphereReserveAt,
                "biosphere-reserve-at",
            ),
            (
                ProtectedObjectKind::OtherProtectedAreaAt,
                "other-protected-area-at",
            ),
        ];
        for (kind, name) in kinds {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    /// The French kinds have a kebab-case name of their own; the nature kinds name the nature
    /// authority, the inventories and the forests do not.
    #[test]
    fn the_french_kinds_are_kebab_case_and_only_the_protections_name_the_nature_authority() {
        let kinds = [
            (
                ProtectedObjectKind::NationalParkFr,
                "national-park-fr",
                true,
            ),
            (
                ProtectedObjectKind::NationalNatureReserveFr,
                "national-nature-reserve-fr",
                true,
            ),
            (
                ProtectedObjectKind::RegionalNatureReserveFr,
                "regional-nature-reserve-fr",
                true,
            ),
            (
                ProtectedObjectKind::Natura2000HabitatsFr,
                "natura2000-habitats-fr",
                true,
            ),
            (
                ProtectedObjectKind::Natura2000BirdsFr,
                "natura2000-birds-fr",
                true,
            ),
            (ProtectedObjectKind::Znieff1Fr, "znieff1-fr", false),
            (ProtectedObjectKind::Znieff2Fr, "znieff2-fr", false),
            (
                ProtectedObjectKind::BiotopeOrderFr,
                "biotope-order-fr",
                true,
            ),
            (
                ProtectedObjectKind::RegionalNatureParkFr,
                "regional-nature-park-fr",
                true,
            ),
            (
                ProtectedObjectKind::CoastalConservatoryFr,
                "coastal-conservatory-fr",
                true,
            ),
            (
                ProtectedObjectKind::BiologicalReserveFr,
                "biological-reserve-fr",
                true,
            ),
            (ProtectedObjectKind::StateForestFr, "state-forest-fr", false),
            (
                ProtectedObjectKind::PublicForestFr,
                "public-forest-fr",
                false,
            ),
        ];
        for (kind, name, nature) in kinds {
            assert_eq!(kind.needs_nature_authority(), nature, "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
        assert!(!ProtectedObjectKind::SpecialRules.needs_nature_authority());
    }

    /// The Dutch Natura 2000 area has a kebab-case name of its own and names the nature
    /// authority (ADR 0268).
    #[test]
    fn the_dutch_natura_2000_kind_names_the_nature_authority_and_is_kebab_case() {
        let kind = ProtectedObjectKind::Natura2000Nl;
        assert!(kind.needs_nature_authority());
        assert_eq!(serde_json::to_value(kind).unwrap(), "natura2000-nl");
    }

    /// The Danish Natura 2000 area has a kebab-case name of its own and names the nature
    /// authority (ADR 0273).
    #[test]
    fn the_danish_natura_2000_kind_names_the_nature_authority_and_is_kebab_case() {
        let kind = ProtectedObjectKind::Natura2000Dk;
        assert!(kind.needs_nature_authority());
        assert_eq!(serde_json::to_value(kind).unwrap(), "natura2000-dk");
    }

    /// The Norwegian protected area has a kebab-case name of its own and names the nature
    /// authority (ADR 0275).
    #[test]
    fn the_norwegian_protected_area_kind_names_the_nature_authority_and_is_kebab_case() {
        let kind = ProtectedObjectKind::ProtectedAreaNo;
        assert!(kind.needs_nature_authority());
        assert_eq!(serde_json::to_value(kind).unwrap(), "protected-area-no");
    }

    /// The Finnish kinds have kebab-case names of their own and name the nature authority
    /// (ADR 0279).
    #[test]
    fn the_finnish_kinds_name_the_nature_authority_and_are_kebab_case() {
        for (kind, name) in [
            (ProtectedObjectKind::Natura2000Fi, "natura2000-fi"),
            (ProtectedObjectKind::ProtectedAreaFi, "protected-area-fi"),
        ] {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    /// The Belgian kinds have kebab-case names of their own and name the nature authority
    /// (ADR 0285).
    #[test]
    fn the_belgian_kinds_name_the_nature_authority_and_are_kebab_case() {
        for (kind, name) in [
            (ProtectedObjectKind::Natura2000Be, "natura2000-be"),
            (ProtectedObjectKind::ProtectedAreaBe, "protected-area-be"),
        ] {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    /// The Estonian kinds have kebab-case names of their own and name the nature authority
    /// (ADR 0323).
    #[test]
    fn the_estonian_kinds_name_the_nature_authority_and_are_kebab_case() {
        for (kind, name) in [
            (ProtectedObjectKind::Natura2000Ee, "natura2000-ee"),
            (ProtectedObjectKind::ProtectedAreaEe, "protected-area-ee"),
        ] {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    /// The kinds of Trentino have kebab-case names of their own and name the nature authority
    /// (ADR 0334).
    #[test]
    fn the_kinds_of_trentino_name_the_nature_authority_and_are_kebab_case() {
        for (kind, name) in [
            (ProtectedObjectKind::Natura2000It, "natura2000-it"),
            (ProtectedObjectKind::ParkTn, "park-tn"),
            (ProtectedObjectKind::ReserveTn, "reserve-tn"),
        ] {
            assert!(kind.needs_nature_authority(), "{kind:?}");
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
    }

    #[test]
    fn the_names_of_the_kinds_in_permits_json_are_kebab_case() {
        let name = |kind| serde_json::to_value(kind).unwrap();
        assert_eq!(name(ProtectedObjectKind::NationalPark), "national-park");
        assert_eq!(
            name(ProtectedObjectKind::Natura2000Birds),
            "natura2000-birds"
        );
        assert_eq!(
            name(ProtectedObjectKind::ProtectedLandscapeArea),
            "protected-landscape-area"
        );
        assert_eq!(
            name(ProtectedObjectKind::NaturalMonument),
            "natural-monument"
        );
    }
}
