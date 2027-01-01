// SPDX-License-Identifier: AGPL-3.0-or-later

//! LGLN Niedersachsen open data (CC BY 4.0, "© GeoBasis-DE/LGLN"), all in EPSG:25832: the
//! orthophoto from the WMS, DGM1 and DOM1 from the MapServer WCS, and the dates of the height
//! models and the orthophoto from the STAC APIs (the newest item at the centre of the area).
//!
//! The STAC answers are not cached: a date reaches the project record only.

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterConfig, RasterKind};
use freemapper_adapter_api::records::AdapterId;
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_wms_orthophoto, warn_beyond_state,
};
use freemapper_sources::wms::OrthophotoSource;

use crate::note::{Arg, Note, note};
use std::borrow::Cow;
use std::path::Path;

use chrono::{Datelike as _, NaiveDate};

use crate::crs::{BoundingBox, Crs};
use crate::fetch::{FetchError, FetchMode, Fetcher};
use crate::raster::{GridSpec, Raster};
use crate::sources::float_tiff::{require_stored, write_float_raster};
use crate::sources::height_model::HeightModel;
use crate::sources::wcs::WcsService;
use crate::sources::wms::WmsService;

/// The orthophoto WMS: the newest DOP20 (the same pixels as the tiles). MaxWidth/MaxHeight is
/// 15000, but MapServer answers only once the whole image is ready, so the pieces stay at 4000 px
/// (≈9 s each). An oversize request is an HTTP 200 XML exception. Bremen is left white.
#[cfg(any(test, feature = "testing"))]
pub const WMS: WmsService = WmsService {
    url: Cow::Borrowed("https://opendata.lgln.niedersachsen.de/doorman/noauth/dop_wms"),
    layer: Cow::Borrowed("ni_dop20"),
    crs: Crs::Utm32,
    extra: Cow::Borrowed(""),
    max_px: 4000,
};

/// The STAC API of the orthophoto (collection `DOP`, every vintage), as the manifest of Lower
/// Saxony declares it (`dop-stac` of its `endpoints`); the tests are held to these values.
#[cfg(any(test, feature = "testing"))]
pub const DOP_STAC: &str = "https://dop.stac.lgln.niedersachsen.de";
/// The STAC API of DGM1 (collection `dgm1`): `dgm-stac`.
#[cfg(any(test, feature = "testing"))]
pub const DGM_STAC: &str = "https://dgm.stac.lgln.niedersachsen.de";
/// The STAC API of DOM1 (collection `dom1`): `dom-stac`.
#[cfg(any(test, feature = "testing"))]
pub const DOM_STAC: &str = "https://dom.stac.lgln.niedersachsen.de";

/// The extent of `ni_dgm1` (DescribeCoverage); DOM1 has the same tiles.
pub const ENVELOPE: BoundingBox = BoundingBox {
    min_e: 341_000.0,
    min_n: 5_681_992.0,
    max_e: 676_040.0,
    max_n: 5_973_000.0,
};

/// DGM1 from the WCS: a plain Float32 TIFF (LZW with the floating point predictor), NoData −9999;
/// `dgm-wcs` of the `endpoints` is its address.
#[cfg(any(test, feature = "testing"))]
pub const DGM1_WCS: WcsService = WcsService {
    url: Cow::Borrowed("https://opendata.geoservices.lgln.niedersachsen.de/dgm_wcs"),
    coverage: Cow::Borrowed("ni_dgm1"),
    extra: Cow::Borrowed(""),
    multipart: false,
    envelope: ENVELOPE,
    max_m: WCS_MAX_M,
    nodata: None,
};

/// DOM1 from the WCS, like [`DGM1_WCS`]: `dom-wcs`.
#[cfg(any(test, feature = "testing"))]
pub const DOM1_WCS: WcsService = WcsService {
    url: Cow::Borrowed("https://opendata.geoservices.lgln.niedersachsen.de/dom_wcs"),
    coverage: Cow::Borrowed("ni_dom1"),
    ..DGM1_WCS
};

/// Largest side of one GetCoverage. The WCS has no limit up to 5 km, but MapServer answers
/// only once the whole image is ready (2 km: 18 s, 4 km: 49 s), so 2 km pieces stay well inside
/// the response timeout.
const WCS_MAX_M: f64 = 2000.0;

/// A height model served by the WCS at 1 m.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// DGM1, the terrain.
    Dgm1,
    /// DOM1, the (laser) surface.
    Dom1,
}

impl Model {
    /// The WCS of the model with the address of the manifest of Lower Saxony.
    #[cfg(any(test, feature = "testing"))]
    pub fn wcs(self) -> WcsService {
        match self {
            Self::Dgm1 => DGM1_WCS,
            Self::Dom1 => DOM1_WCS,
        }
    }

    /// The STAC API with the model's tiles and dates, at the address of the manifest of Lower
    /// Saxony.
    #[cfg(any(test, feature = "testing"))]
    pub fn stac(self) -> &'static str {
        match self {
            Self::Dgm1 => DGM_STAC,
            Self::Dom1 => DOM_STAC,
        }
    }

    /// The coverage of the model on the WCS.
    fn coverage(self) -> &'static str {
        match self {
            Self::Dgm1 => "ni_dgm1",
            Self::Dom1 => "ni_dom1",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dgm1 => "terrain model (LGLN DGM1)",
            Self::Dom1 => "surface model (LGLN DOM1)",
        }
    }
}

pub use freemapper_sources::dates::StacItem;

/// The addresses of the services LGLN serves besides the orthophoto WMS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addresses {
    /// The STAC API of the orthophoto.
    pub dop_stac: String,
    /// The STAC API of DGM1.
    pub dgm_stac: String,
    /// The STAC API of DOM1.
    pub dom_stac: String,
    /// The WCS of DGM1.
    pub dgm_wcs: String,
    /// The WCS of DOM1.
    pub dom_wcs: String,
}

impl Addresses {
    /// The addresses `config` states.
    pub fn of(config: &RasterConfig) -> Result<Self, String> {
        Ok(Self {
            dop_stac: config.require("lgln", "dop-stac")?,
            dgm_stac: config.require("lgln", "dgm-stac")?,
            dom_stac: config.require("lgln", "dom-stac")?,
            dgm_wcs: config.require("lgln", "dgm-wcs")?,
            dom_wcs: config.require("lgln", "dom-wcs")?,
        })
    }

    /// The STAC API with the tiles and dates of `model`.
    fn stac(&self, model: Model) -> &str {
        match model {
            Model::Dgm1 => &self.dgm_stac,
            Model::Dom1 => &self.dom_stac,
        }
    }

    /// The WCS of `model`: the coverage, the extent and the piece size are code.
    fn wcs(&self, model: Model) -> WcsService {
        let url = match model {
            Model::Dgm1 => &self.dgm_wcs,
            Model::Dom1 => &self.dom_wcs,
        };
        WcsService {
            url: Cow::Owned(url.clone()),
            coverage: Cow::Borrowed(model.coverage()),
            extra: Cow::Borrowed(""),
            multipart: false,
            envelope: ENVELOPE,
            max_m: WCS_MAX_M,
            nodata: None,
        }
    }
}

/// The STAC search of `host` at the centre of `bbox` (EPSG:25832).
pub fn stac_search_url(host: &str, bbox: &BoundingBox) -> Option<String> {
    freemapper_sources::dates::stac_search_url(host, bbox, Crs::Utm32)
}

/// The newest item (by `datetime`) of the STAC search of `host` at the centre of `bbox`
/// (EPSG:25832); `None` when the search finds nothing.
pub fn newest_item(
    fetcher: &dyn Fetcher,
    host: &str,
    bbox: &BoundingBox,
) -> Result<Option<StacItem>, FetchError> {
    freemapper_sources::dates::newest_stac_item(fetcher, host, bbox, Crs::Utm32)
}

/// The date of the newest orthophoto at the centre of `bbox`, from one DOP STAC search: the
/// flight date (written `DD.MM.YYYY` like the other states') and, by its month, the leaf state.
/// `Ok(None)` when the STAC lists no item there; an error when the search failed.
pub fn orthophoto_date(
    fetcher: &dyn Fetcher,
    dop_stac: &str,
    bbox: &BoundingBox,
) -> Result<Option<NaiveDate>, FetchError> {
    Ok(newest_item(fetcher, dop_stac, bbox)?.map(|item| item.date))
}

/// How much older than the orthophoto the DOM1 may be before the nDSM gets a warning. The laser
/// scan behind it is mostly from 2016/2017, the orthophoto from 2024 to 2026 (§6): new buildings
/// and grown or felled trees are then missing from the nDSM, though the orthophoto shows them.
pub const SURFACE_AGE_WARNING_MONTHS: u32 = 24;

/// The warning when the surface model of `surface` is more than [`SURFACE_AGE_WARNING_MONTHS`]
/// older than the orthophoto flown on `flight`; `None` when they are close.
pub fn surface_age_warning(surface: NaiveDate, flight: NaiveDate) -> Option<Note> {
    let limit = surface.checked_add_months(chrono::Months::new(SURFACE_AGE_WARNING_MONTHS))?;
    (limit < flight).then(|| {
        note!(
            in crate::messages::NOTES, "warning-surface-much-older",
            model = crate::note::model(Model::Dom1.label()),
            surface = surface.format("%d.%m.%Y").to_string(),
            flight = flight.format("%d.%m.%Y").to_string()
        )
    })
}

/// What the flight month says about the trees: flights from May to October show them in leaf
/// (a quarter of the state), the spring flights bare.
pub fn leaf_state(flight: NaiveDate) -> Note {
    let date = flight.format("%d.%m.%Y").to_string();
    if (5..=10).contains(&flight.month()) {
        note!(in crate::messages::NOTES, "progress-orthophoto-in-leaf", date = date)
    } else {
        note!(in crate::messages::NOTES, "progress-orthophoto-bare", date = date)
    }
}

/// DGM1 or DOM1 over `bbox` (EPSG:25832) from the WCS, in pieces of at most 2 km, written as a
/// Float32 GeoTIFF `out` with its world file.
///
/// The date (`YYYY-MM-DD`) is the newest STAC item's at the centre; an empty or failed search
/// leaves it out with a warning. An area without any height (beyond the coverage's data) is an
/// error, and an HTML page in place of the TIFF (MapServer answers some faults with HTTP 200)
/// too.
///
/// Offline, the model stored at `out` is kept when it covers the area; nothing is asked (the
/// STAC is not cached, the caller keeps the recorded date).
#[cfg(any(test, feature = "testing"))]
pub fn fetch_model(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    model: Model,
    bbox: &BoundingBox,
    root: &Path,
    out: &Path,
) -> Result<HeightModel, FetchError> {
    let addresses = Addresses {
        dop_stac: DOP_STAC.to_string(),
        dgm_stac: DGM_STAC.to_string(),
        dom_stac: DOM_STAC.to_string(),
        dgm_wcs: DGM1_WCS.url.to_string(),
        dom_wcs: DOM1_WCS.url.to_string(),
    };
    fetch_model_at(fetcher, mode, (&addresses, model), bbox, (root, out))
}

/// `fetch_model` with the services at `addresses`.
pub fn fetch_model_at(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    (addresses, model): (&Addresses, Model),
    bbox: &BoundingBox,
    (root, out): (&Path, &Path),
) -> Result<HeightModel, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let area = grid.bounds();
    if mode == FetchMode::Offline {
        require_stored(out, &area, model.label())?;
        return Ok(HeightModel::default());
    }
    let wcs = addresses.wcs(model);
    let mut raster = Raster::filled(grid, f32::NAN);
    wcs.fill(fetcher, &mut raster, &area)?;
    if raster.data.iter().all(|z| z.is_nan()) {
        return Err(FetchError::Http {
            url: wcs.get_coverage_url(&area),
            message: format!("the {} has no height in the map area", model.label()),
        });
    }
    write_float_raster(&raster, root, out, &wcs.url)?;
    let mut warnings = Vec::new();
    let date = match newest_item(fetcher, addresses.stac(model), bbox) {
        Ok(Some(item)) => Some(item.date.format("%Y-%m-%d").to_string()),
        Ok(None) => {
            warnings.push(note!(
                "warning-lgln-no-date-unlisted",
                model = crate::note::model(model.label())
            ));
            None
        }
        Err(e) => {
            warnings.push(note!(
                in crate::messages::NOTES, "warning-lgln-no-date",
                model = crate::note::model(model.label()),
                error = Arg::error(e)
            ));
            None
        }
    };
    Ok(HeightModel {
        date,
        warnings,
        ..HeightModel::default()
    })
}

/// The provider id of the adapters.
const PROVIDER: &str = "lgln";

/// The rasters of LGLN (Lower Saxony): requested for the area and stored in the project folder.
pub struct LglnBackend {
    info: ProviderInfo,
    /// The orthophoto WMS and the other services, as the manifest says them.
    wms: WmsService,
    addresses: Addresses,
}

impl LglnBackend {
    /// The backend that asks `wms` for the orthophoto and the services at `addresses`.
    pub fn with_addresses(wms: WmsService, addresses: Addresses) -> Self {
        Self {
            wms,
            addresses,
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: None,
                terrain_source: "lgln-dgm1".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl LglnBackend {
    /// The backend with the WMS the manifest of the state declares.
    pub fn new() -> Self {
        Self::with_addresses(
            WMS,
            Addresses {
                dop_stac: DOP_STAC.to_string(),
                dgm_stac: DGM_STAC.to_string(),
                dom_stac: DOM_STAC.to_string(),
                dgm_wcs: DGM1_WCS.url.to_string(),
                dom_wcs: DOM1_WCS.url.to_string(),
            },
        )
    }
}

#[cfg(any(test, feature = "testing"))]
impl Default for LglnBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for LglnBackend {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        fetch_rasters(env, project, bbox, (&self.wms, &self.addresses))
    }
}

/// The LGLN rasters of `bbox` (EPSG:25832): the orthophoto from the WMS, DGM1 and DOM1 from the
/// WCS, all dated by the STAC searches. The DOM1 is only a template: an unavailable one costs a
/// warning, and so does one much older than the orthophoto.
fn fetch_rasters(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    (wms, addresses): (&WmsService, &Addresses),
) -> Result<(), AdapterError> {
    let (fetcher, mode) = (env.fetcher, env.mode);
    let dir = &project.dir().to_path_buf();
    project.records().tiles.clear();
    project.records().ndsm_tiles.clear();
    warn_beyond_state(env, project, PROVIDER, "LGLN");
    // One DOP search gives the flight date and the leaf state; offline nothing is asked.
    let (flown, missing) = match mode {
        FetchMode::Online => match orthophoto_date(fetcher, &addresses.dop_stac, bbox) {
            Ok(Some(date)) => (Some(date), None),
            Ok(None) => (
                None,
                Some(note!(in crate::messages::NOTES, "word-stac-no-image")),
            ),
            Err(e) => (
                None,
                Some(
                    note!(in crate::messages::NOTES, "word-stac-no-answer", error = Arg::error(e)),
                ),
            ),
        },
        FetchMode::Offline => (None, None),
    };
    let flight_text = flown.map(|date| date.format("%d.%m.%Y").to_string());
    let flight = || flight_text.clone();
    fetch_wms_orthophoto(
        env,
        project,
        bbox,
        (&OrthophotoSource::Wms(wms.clone()), "LGLN", &flight, None),
    )?;
    // Without a fresh date a recent stored orthophoto is kept with its own (see
    // `fetch_wms_orthophoto`); the warning says which of the two happened.
    let stored = project
        .records()
        .orthophoto
        .as_ref()
        .and_then(|o| o.flight.clone());
    if let Some(reason) = missing {
        (env.progress)(match &stored {
            Some(date) => {
                note!(in crate::messages::NOTES, "warning-lgln-orthophoto-kept", reason = reason, date = date)
            }
            None => {
                note!(in crate::messages::NOTES, "warning-lgln-orthophoto-undated", reason = reason)
            }
        });
    }
    let shown = stored
        .as_deref()
        .and_then(|d| NaiveDate::parse_from_str(d, "%d.%m.%Y").ok());
    if let (FetchMode::Online, Some(date)) = (mode, shown) {
        (env.progress)(leaf_state(date));
    }
    fetch_area_heights(
        env,
        project,
        bbox,
        Within::State("Lower Saxony"),
        (Model::Dgm1.label(), Model::Dom1.label()),
        &mut |surface, out, _| {
            let model = if surface { Model::Dom1 } else { Model::Dgm1 };
            fetch_model_at(fetcher, mode, (addresses, model), bbox, (dir, out))
        },
        &mut |surface, found, project, progress| {
            for warning in &found.warnings {
                progress(warning.clone());
            }
            if !surface {
                return;
            }
            // The stored flight date also covers an orthophoto kept after a failed search.
            let flight = project
                .orthophoto
                .as_ref()
                .and_then(|o| o.flight.as_deref())
                .and_then(|d| NaiveDate::parse_from_str(d, "%d.%m.%Y").ok());
            let scanned = found
                .date
                .as_deref()
                .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
            if let (Some(scanned), Some(flight)) = (scanned, flight)
                && let Some(warning) = surface_age_warning(scanned, flight)
            {
                progress(warning.clone());
            }
        },
    )?;
    project.save()?;
    Ok(())
}

#[cfg(any(test, feature = "testing"))]
pub mod test_support {
    pub const WCS_DGM1: &[u8] =
        include_bytes!("../../../../tests/fixtures/niedersachsen-wcs-dgm1.tif");
    pub const STAC_DGM1: &str =
        include_str!("../../../../tests/fixtures/niedersachsen-stac-dgm1.json");
    pub const STAC_DOP: &str =
        include_str!("../../../../tests/fixtures/niedersachsen-stac-dop.json");

    /// A STAC search page with items `(id, datetime)` and an optional `next` link.
    pub fn stac_page(items: &[(&str, &str)], next: Option<&str>) -> Vec<u8> {
        let features: Vec<serde_json::Value> = items
            .iter()
            .map(|(id, datetime)| {
                serde_json::json!({
                    "type": "Feature", "id": id, "collection": "dgm1",
                    "properties": { "datetime": datetime },
                })
            })
            .collect();
        let mut links = vec![serde_json::json!({ "rel": "self", "href": "x" })];
        if let Some(href) = next {
            links.push(serde_json::json!({ "rel": "next", "href": href, "method": "GET" }));
        }
        serde_json::json!({
            "type": "FeatureCollection", "features": features, "links": links,
            "numberReturned": items.len(),
        })
        .to_string()
        .into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::fetch::test_support::MapFetcher;
    use crate::sources::float_tiff::decode_float_tiff;
    use freemapper_sources::dates::STAC_MAX_PAGES;
    use serde_json::Value;

    /// The live WCS sample: 200 × 50 m at the Kaiser-Wilhelm- und Ratsgymnasium, Hannover.
    const SAMPLE: BoundingBox = BoundingBox {
        min_e: 551_800.0,
        min_n: 5_803_350.0,
        max_e: 552_000.0,
        max_n: 5_803_400.0,
    };

    fn date(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn leaf_state_by_month() {
        let leaf_state = |d: NaiveDate| super::leaf_state(d).to_string();
        let bare = |d: &str| leaf_state(date(d)).ends_with("with the trees bare");
        // The spring flights (February to April) and the winter months are bare.
        for d in [
            "2025-01-15",
            "2025-03-06",
            "2025-04-30",
            "2025-11-01",
            "2025-12-31",
        ] {
            assert!(bare(d), "{d}: {}", leaf_state(date(d)));
        }
        // May to October: in leaf.
        for d in ["2025-05-01", "2025-08-12", "2025-10-31"] {
            assert!(!bare(d), "{d}");
            assert!(
                leaf_state(date(d)).contains("with the trees in leaf"),
                "{d}"
            );
        }
        assert_eq!(
            leaf_state(date("2025-04-30")),
            "the orthophoto was flown on 30.04.2025, with the trees bare"
        );
    }

    #[test]
    fn stac_picks_the_newest_item() {
        // The search box: ±10 m around the centre, in lon/lat (the school at 9.762 E, 52.378 N).
        let url = stac_search_url(DOP_STAC, &SAMPLE).unwrap();
        let query = url
            .strip_prefix("https://dop.stac.lgln.niedersachsen.de/search?bbox=")
            .unwrap_or_else(|| panic!("{url}"));
        let corners: Vec<f64> = query
            .split('&')
            .next()
            .unwrap()
            .split(',')
            .map(|v| v.parse().unwrap())
            .collect();
        assert_eq!(corners.len(), 4, "{url}");
        assert!((9.761..9.763).contains(&corners[0]), "{url}");
        assert!((52.377..52.379).contains(&corners[1]), "{url}");
        assert!(corners[2] > corners[0] && corners[3] > corners[1], "{url}");
        assert!(
            corners[2] - corners[0] < 0.001 && corners[3] - corners[1] < 0.001,
            "{url}"
        );
        assert!(url.contains("&limit=100"), "{url}");
        // The live answer lists five vintages of the 2 km blocks and two 1 km DOP10 tiles
        // (2013 … 2025); the newest is 2025-03-06, in whatever order the items come.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(DOP_STAC, STAC_DOP.as_bytes().to_vec());
        let newest = newest_item(&fetcher, DOP_STAC, &SAMPLE).unwrap().unwrap();
        assert_eq!(newest.date, date("2025-03-06"));
        assert!(newest.id.ends_with("_2025-03-06"), "{}", newest.id);
        // One DOP search gives the date for the flight date and the leaf state.
        assert_eq!(
            orthophoto_date(&fetcher, DOP_STAC, &SAMPLE).unwrap(),
            Some(date("2025-03-06"))
        );
        let mut answer: Value = serde_json::from_str(STAC_DOP).unwrap();
        answer["features"].as_array_mut().unwrap().reverse();
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(DOP_STAC, answer.to_string().into_bytes());
        let newest = newest_item(&fetcher, DOP_STAC, &SAMPLE).unwrap().unwrap();
        assert_eq!(newest.date, date("2025-03-06"));
        // An item without a readable date is passed over.
        let page = stac_page(
            &[
                ("a", "2016-04-18T00:00:00Z"),
                ("b", "soon"),
                ("c", "2021-02-01T00:00:00Z"),
            ],
            None,
        );
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(DGM_STAC, page);
        let newest = newest_item(&fetcher, DGM_STAC, &SAMPLE).unwrap().unwrap();
        assert_eq!((newest.id.as_str(), newest.date), ("c", date("2021-02-01")));
        // A bbox outside Niedersachsen: 200 with an empty list, so no item and no date.
        let empty = stac_page(&[], None);
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(DOP_STAC, empty);
        assert_eq!(newest_item(&fetcher, DOP_STAC, &SAMPLE).unwrap(), None);
        assert_eq!(orthophoto_date(&fetcher, DOP_STAC, &SAMPLE).unwrap(), None);
        // Not a search answer: an error naming it.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(DOP_STAC, b"<html>\x1b[2JBad Gateway</html>".to_vec());
        let err = newest_item(&fetcher, DOP_STAC, &SAMPLE)
            .unwrap_err()
            .to_string();
        assert!(err.contains("not a STAC search answer"), "{err}");
        assert!(!err.contains('\x1b'), "{err:?}");
        // The caller tells a failed search from one without an item.
        assert!(orthophoto_date(&fetcher, DOP_STAC, &SAMPLE).is_err());
    }

    #[test]
    fn stac_search_needs_a_lon_lat_centre() {
        // A centre no lon/lat projects to gives no search box, so nothing is asked.
        let nowhere = BoundingBox {
            min_e: f64::NAN,
            ..SAMPLE
        };
        assert_eq!(stac_search_url(DGM_STAC, &nowhere), None);
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(DGM_STAC, STAC_DGM1.as_bytes().to_vec());
        let err = newest_item(&fetcher, DGM_STAC, &nowhere)
            .unwrap_err()
            .to_string();
        assert!(err.contains("no lon/lat"), "{err}");
        assert!(!err.contains("1797693"), "{err}");
        assert_eq!(fetcher.calls.get(), 0);
    }

    #[test]
    fn lgln_wcs_pieces_are_2_km() {
        // A 4 x 4 km area is asked for in four GetCoverages of 2 x 2 km, for both models.
        let area = BoundingBox {
            min_e: 550_000.0,
            min_n: 5_800_000.0,
            max_e: 554_000.0,
            max_n: 5_804_000.0,
        };
        let grid = crate::raster::GridSpec::covering(&area, 1.0);
        for wcs in [DGM1_WCS, DOM1_WCS] {
            let fetcher = MapFetcher::default();
            let mut expected = Vec::new();
            for (min_e, max_e) in [(550_000.0, 552_000.0), (552_000.0, 554_000.0)] {
                for (min_n, max_n) in [(5_800_000.0, 5_802_000.0), (5_802_000.0, 5_804_000.0)] {
                    let piece = BoundingBox {
                        min_e,
                        min_n,
                        max_e,
                        max_n,
                    };
                    let url = wcs.get_coverage_url(&piece);
                    // A one-pixel answer at the piece's north-west corner is enough here.
                    let corner = crate::raster::GridSpec {
                        west: min_e,
                        north: max_n,
                        pixel_size: 1.0,
                        width: 1,
                        height: 1,
                    };
                    fetcher.insert(&url, crate::fetch::test_support::geotiff(&corner, &[50.0]));
                    expected.push(url);
                }
            }
            let mut raster = crate::raster::Raster::filled(grid, f32::NAN);
            wcs.fill(&fetcher, &mut raster, &area).unwrap();
            assert_eq!(*fetcher.log.borrow(), expected, "{}", wcs.url);
            assert_eq!(raster.get(0, 0), 50.0);
            assert_eq!(raster.get(2000, 2000), 50.0);
        }
    }

    #[test]
    fn stac_pages_are_followed() {
        let first = stac_search_url(DGM_STAC, &SAMPLE).unwrap();
        let second = format!("{DGM_STAC}/search?bbox=1,2,3,4&limit=100&token=next:dgm1:a");
        let third = format!("{DGM_STAC}/search?bbox=1,2,3,4&limit=100&token=next:dgm1:b");
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &first,
            stac_page(&[("a", "2016-04-18T00:00:00Z")], Some(&second)),
        );
        fetcher.insert(
            &second,
            stac_page(&[("b", "2025-03-03T00:00:00Z")], Some(&third)),
        );
        fetcher.insert(&third, stac_page(&[("c", "2020-01-01T00:00:00Z")], None));
        let newest = newest_item(&fetcher, DGM_STAC, &SAMPLE).unwrap().unwrap();
        assert_eq!((newest.id.as_str(), newest.date), ("b", date("2025-03-03")));
        assert_eq!(
            *fetcher.log.borrow(),
            vec![first.clone(), second.clone(), third.clone()]
        );
        // A link back to a page already read ends the search.
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &first,
            stac_page(&[("a", "2016-04-18T00:00:00Z")], Some(&second)),
        );
        fetcher.insert(
            &second,
            stac_page(&[("b", "2017-01-01T00:00:00Z")], Some(&first)),
        );
        let newest = newest_item(&fetcher, DGM_STAC, &SAMPLE).unwrap().unwrap();
        assert_eq!(newest.id, "b");
        assert_eq!(fetcher.calls.get(), 2);
        // An empty page ends it too.
        let fetcher = MapFetcher::default();
        fetcher.insert(
            &first,
            stac_page(&[("a", "2016-04-18T00:00:00Z")], Some(&second)),
        );
        fetcher.insert(&second, stac_page(&[], Some(&third)));
        assert_eq!(
            newest_item(&fetcher, DGM_STAC, &SAMPLE)
                .unwrap()
                .unwrap()
                .id,
            "a"
        );
        assert_eq!(fetcher.calls.get(), 2);
        // A link to another host is not followed.
        let fetcher = MapFetcher::default();
        let elsewhere = "https://stac.example/search?token=next:dgm1:a";
        fetcher.insert(
            &first,
            stac_page(&[("a", "2016-04-18T00:00:00Z")], Some(elsewhere)),
        );
        fetcher.insert(elsewhere, stac_page(&[("x", "2026-01-01T00:00:00Z")], None));
        let err = newest_item(&fetcher, DGM_STAC, &SAMPLE)
            .unwrap_err()
            .to_string();
        assert!(err.contains("leaves"), "{err}");
        assert_eq!(fetcher.calls.get(), 1);
        // Endless paging stops at the page cap.
        let fetcher = MapFetcher::default();
        let page =
            |i: usize| format!("{DGM_STAC}/search?bbox=1,2,3,4&limit=100&token=next:dgm1:{i}");
        fetcher.insert(
            &first,
            stac_page(&[("0", "2016-04-18T00:00:00Z")], Some(&page(1))),
        );
        for i in 1..=STAC_MAX_PAGES + 1 {
            let id = i.to_string();
            fetcher.insert(
                &page(i),
                stac_page(&[(id.as_str(), "2016-04-18T00:00:00Z")], Some(&page(i + 1))),
            );
        }
        let err = newest_item(&fetcher, DGM_STAC, &SAMPLE)
            .unwrap_err()
            .to_string();
        assert!(err.contains("more than 10 pages"), "{err}");
        assert_eq!(fetcher.calls.get(), STAC_MAX_PAGES);
    }

    #[test]
    fn wcs_html_answer_is_an_error() {
        // MapServer answers a request it cannot serve (an unknown map) with HTTP 200 and HTML.
        let page =
            b"<HTML>\n<HEAD><TITLE>MapServer Message</TITLE></HEAD>\n<!-- MapServer version \
            8.0.1 -->\n<BODY BGCOLOR=\"#FFFFFF\">\nmsCGILoadMap(): Web application error. CGI \
            variable &quot;map&quot; not found.\n</BODY></HTML>";
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&DGM1_WCS.url, page.to_vec());
        fetcher.insert_prefix(DGM_STAC, STAC_DGM1.as_bytes().to_vec());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("dgm1.tif");
        let err = fetch_model(
            &fetcher,
            FetchMode::Online,
            Model::Dgm1,
            &SAMPLE,
            out.parent().unwrap(),
            &out,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("no TIFF in the WCS answer"), "{err}");
        assert!(err.contains("MapServer Message"), "{err}");
        assert!(!out.exists());
        // DOM1 the same.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&DOM1_WCS.url, page.to_vec());
        assert!(
            fetch_model(
                &fetcher,
                FetchMode::Online,
                Model::Dom1,
                &SAMPLE,
                out.parent().unwrap(),
                &out
            )
            .is_err()
        );
        assert!(!out.exists());
    }

    #[test]
    fn lgln_dgm1_from_the_wcs() {
        assert_eq!(
            DGM1_WCS.get_coverage_url(&SAMPLE),
            "https://opendata.geoservices.lgln.niedersachsen.de/dgm_wcs?SERVICE=WCS&VERSION=2.0.1\
             &REQUEST=GetCoverage&COVERAGEID=ni_dgm1&FORMAT=image/tiff\
             &SUBSET=x(551800,552000)&SUBSET=y(5803350,5803400)"
        );
        assert_eq!(
            Model::Dom1.wcs().get_coverage_url(&SAMPLE),
            "https://opendata.geoservices.lgln.niedersachsen.de/dom_wcs?SERVICE=WCS&VERSION=2.0.1\
             &REQUEST=GetCoverage&COVERAGEID=ni_dom1&FORMAT=image/tiff\
             &SUBSET=x(551800,552000)&SUBSET=y(5803350,5803400)"
        );
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&DGM1_WCS.url, WCS_DGM1.to_vec());
        fetcher.insert_prefix(DGM_STAC, STAC_DGM1.as_bytes().to_vec());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("dgm1.tif");
        let found = fetch_model(
            &fetcher,
            FetchMode::Online,
            Model::Dgm1,
            &SAMPLE,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        // The date of the newest item at the centre (ALS of lot L1603).
        assert_eq!(
            found,
            HeightModel {
                date: Some("2016-04-18".to_string()),
                ..HeightModel::default()
            }
        );
        assert_eq!(
            fetcher.log.borrow()[0],
            DGM1_WCS.get_coverage_url(&SAMPLE),
            "one GetCoverage, then the STAC"
        );
        assert!(fetcher.log.borrow()[1].starts_with(&format!("{DGM_STAC}/search?bbox=")));
        // Written with its world file, as for the other per-area providers.
        let grid = crate::sources::float_tiff::stored_grid(&out).unwrap();
        assert_eq!((grid.width, grid.height), (200, 50));
        assert_eq!((grid.west, grid.north), (551_800.0, 5_803_400.0));
        let file = std::fs::File::open(&out).unwrap();
        let tiff::decoder::DecodingResult::F32(heights) =
            tiff::decoder::Decoder::new(std::io::BufReader::new(file))
                .unwrap()
                .read_image()
                .unwrap()
        else {
            panic!("not Float32");
        };
        // The school tile lies at 51.6–57.1 m (reference §5), without NoData; the live answer
        // decodes like the served one.
        assert!(
            heights.iter().all(|z| (51.0..58.0).contains(z)),
            "{:?}",
            heights.iter().find(|z| !(51.0..58.0).contains(*z))
        );
        assert_eq!(heights, decode_float_tiff(WCS_DGM1).unwrap().data);
        // An empty STAC answer: the model without a date, and a warning.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&DGM1_WCS.url, WCS_DGM1.to_vec());
        fetcher.insert_prefix(DGM_STAC, stac_page(&[], None));
        let found = fetch_model(
            &fetcher,
            FetchMode::Online,
            Model::Dgm1,
            &SAMPLE,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(found.date, None);
        assert_eq!(found.warnings.len(), 1, "{:?}", found.warnings);
        assert!(
            found.warnings[0].contains("no date"),
            "{:?}",
            found.warnings
        );
        // A failed STAC search: a warning as well.
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(&DGM1_WCS.url, WCS_DGM1.to_vec());
        let found = fetch_model(
            &fetcher,
            FetchMode::Online,
            Model::Dgm1,
            &SAMPLE,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(found.date, None);
        assert!(
            found.warnings[0].contains("not found"),
            "{:?}",
            found.warnings
        );
        // No height at all (an area beyond the coverage's data): an error.
        let grid = crate::raster::GridSpec::covering(&SAMPLE, 1.0);
        let nodata = vec![-9999.0; (grid.width * grid.height) as usize];
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix(
            &DGM1_WCS.url,
            crate::fetch::test_support::geotiff(&grid, &nodata),
        );
        let empty = dir.path().join("empty.tif");
        let err = fetch_model(
            &fetcher,
            FetchMode::Online,
            Model::Dgm1,
            &SAMPLE,
            empty.parent().unwrap(),
            &empty,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("no height"), "{err}");
        assert!(!empty.exists());
        // Offline the stored model is kept when it covers the area; nothing is asked.
        let fetcher = MapFetcher::default();
        let found = fetch_model(
            &fetcher,
            FetchMode::Offline,
            Model::Dgm1,
            &SAMPLE,
            out.parent().unwrap(),
            &out,
        )
        .unwrap();
        assert_eq!(found, HeightModel::default());
        assert_eq!(fetcher.calls.get(), 0);
        let larger = SAMPLE.buffered(10.0);
        let err = fetch_model(
            &fetcher,
            FetchMode::Offline,
            Model::Dgm1,
            &larger,
            out.parent().unwrap(),
            &out,
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("run `freemapper fetch` online first"), "{err}");
    }

    /// Each service is asked at the address the backend is given: the WCS and the STAC of the
    /// model, and the STAC of the orthophoto.
    #[test]
    fn the_services_are_asked_at_the_addresses_the_backend_is_given() {
        let addresses = Addresses {
            dop_stac: "https://dop.example.org/stac".to_string(),
            dgm_stac: "https://dgm.example.org/stac".to_string(),
            dom_stac: "https://dom.example.org/stac".to_string(),
            dgm_wcs: "https://wcs.example.org/dgm".to_string(),
            dom_wcs: "https://wcs.example.org/dom".to_string(),
        };
        for (model, wcs, stac) in [
            (
                Model::Dgm1,
                "https://wcs.example.org/dgm",
                "https://dgm.example.org/stac",
            ),
            (
                Model::Dom1,
                "https://wcs.example.org/dom",
                "https://dom.example.org/stac",
            ),
        ] {
            assert_eq!(addresses.wcs(model).url, wcs);
            assert_eq!(addresses.stac(model), stac);
            let built = addresses.wcs(model);
            let held = model.wcs();
            assert_eq!(
                (built.coverage, built.extra, built.multipart, built.max_m),
                (held.coverage, held.extra, held.multipart, held.max_m)
            );
            assert_eq!(built.envelope, held.envelope);
            let fetcher = MapFetcher::default();
            fetcher.insert_prefix(wcs, WCS_DGM1.to_vec());
            fetcher.insert_prefix(stac, STAC_DGM1.as_bytes().to_vec());
            let dir = tempfile::tempdir().unwrap();
            let out = dir.path().join("m.tif");
            let found = fetch_model_at(
                &fetcher,
                FetchMode::Online,
                (&addresses, model),
                &SAMPLE,
                (dir.path(), &out),
            )
            .unwrap();
            assert_eq!(found.date.as_deref(), Some("2016-04-18"));
            let log = fetcher.log.borrow();
            assert_eq!(log.len(), 2, "{log:?}");
            assert!(
                log[0].starts_with(wcs) && log[1].starts_with(stac),
                "{log:?}"
            );
        }
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://dop.example.org/stac", STAC_DOP.as_bytes().to_vec());
        assert!(
            orthophoto_date(&fetcher, &addresses.dop_stac, &SAMPLE)
                .unwrap()
                .is_some()
        );
        assert!(fetcher.log.borrow()[0].starts_with("https://dop.example.org/stac/search?bbox="));
    }

    #[test]
    fn the_config_must_name_all_five_addresses() {
        let names = ["dop-stac", "dgm-stac", "dom-stac", "dgm-wcs", "dom-wcs"];
        for missing in names {
            let config = RasterConfig {
                endpoints: names
                    .iter()
                    .filter(|n| **n != missing)
                    .map(|n| (n.to_string(), format!("https://{n}.example.org")))
                    .collect(),
                ..RasterConfig::default()
            };
            let err = Addresses::of(&config).unwrap_err();
            assert!(err.contains(&format!("`{missing}`")), "{err}");
        }
    }
}
