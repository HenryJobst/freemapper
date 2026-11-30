// SPDX-License-Identifier: AGPL-3.0-or-later

//! TLBG Thuringia (GDI-Th, CC BY 4.0, "© GDI-Th"), all in EPSG:25832: the orthophoto from the
//! WMS of the Geoproxy, the height models from the download host of the state.
//!
//! The download host has answered every request with a maintenance page since the first
//! survey (`docs/regions/thueringen-reference.md`, 2026-11-08), and the state has no WCS for
//! its heights. Without a terrain model there is no map (`derive` needs one), so a fetch asks
//! the host for the one file whose address is known, the description of the height data, and
//! stops with a message that says what is wrong. Nothing is downloaded before that, so the
//! person does not wait for an orthophoto that no map can use.
//!
//! What is missing for the tiles: their addresses on the host (the survey knows the file
//! names, `dgm1_32_EEE_NNNN_1_th_2020-2025.tif`, but never saw a download address), their zip
//! layout and TIFF tags. They are not guessed; the reader follows when the host answers.

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::fetch::{ByteRange, FetchMode, Fetcher};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::AdapterId;
use freemapper_sources::wms::WmsService;

use crate::crs::BoundingBox;
use crate::fetch::FetchError;

/// The provider id of the adapter.
const PROVIDER: &str = "tlbg";

/// The description of the height data on the download host, a PDF: the one address of that host
/// whose answer tells whether it serves files again. The manifest declares it (`heights`).
#[cfg(any(test, feature = "testing"))]
pub const HEIGHTS: &str =
    "https://geoportal.geoportal-th.de/hoehendaten/Uebersichten/README_Hoehendaten_2020-2025.pdf";

/// The orthophoto WMS of the Geoproxy (DOP20, RGB), as the manifest says it; the tests are held
/// to it. The service is the fastest of the states and takes 5000 px a side.
#[cfg(any(test, feature = "testing"))]
pub const WMS: WmsService = WmsService {
    url: std::borrow::Cow::Borrowed("https://www.geoproxy.geoportal-th.de/geoproxy/services/DOP"),
    layer: std::borrow::Cow::Borrowed("th_dop"),
    crs: crate::crs::Crs::Utm32,
    extra: std::borrow::Cow::Borrowed(""),
    max_px: 5000,
};

/// The rasters of the TLBG (Thuringia).
pub struct TlbgBackend {
    info: ProviderInfo,
    /// The orthophoto WMS, as the manifest says it. Not asked yet: see the module comment.
    #[allow(dead_code)]
    wms: WmsService,
    /// The description of the height data on the download host, as the manifest says it.
    heights: String,
}

impl TlbgBackend {
    /// The backend that asks `heights` whether the download host serves its files.
    pub fn with_heights(wms: WmsService, heights: String) -> Self {
        Self {
            wms,
            heights,
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "tlbg-dgm1".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl TlbgBackend {
    /// The backend with the addresses the manifest of the state declares.
    pub fn new() -> Self {
        Self::with_heights(WMS, HEIGHTS.to_string())
    }
}

#[cfg(any(test, feature = "testing"))]
impl Default for TlbgBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for TlbgBackend {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        _project: &mut dyn RasterProject,
        _bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        // Offline nothing was ever stored: the tiles were never downloaded.
        if env.mode == FetchMode::Offline {
            return Err(AdapterError::TerrainNotFetched);
        }
        Err(heights_error(env.fetcher, &self.heights))
    }
}

/// Why there is no terrain model: what the download host answers to the description of the
/// height data.
fn heights_error(fetcher: &dyn Fetcher, url: &str) -> AdapterError {
    let range = ByteRange::From { start: 0, len: 8 };
    match fetcher.get_range(url, range) {
        Ok(bytes) if bytes.starts_with(b"%PDF") => AdapterError::Engine(
            "the height data of Thuringia are served again, but freemapper cannot read their tiles yet: \
             the addresses of the tiles on the download host of the state (geoportal.geoportal-th.de) \
             are not known. Report it at https://github.com/HenryJobst/freemapper/issues"
                .into(),
        ),
        Ok(_) => FetchError::Http {
            url: url.to_string(),
            message: "the download host of the state answers with its maintenance page instead of the file: \
                      Thuringia has no height data to download at present, and a map needs a terrain model"
                .to_string(),
        }
        .into(),
        Err(e) => e.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;

    /// What the host answered to every path: 970 bytes of HTML, HTTP 200
    /// (`docs/regions/thueringen-reference.md`).
    const MAINTENANCE: &[u8] = b"<!DOCTYPE html><html><body>Serviceinformation: \
        Dieser Geodaten-Dienst ist im Moment leider noch nicht verfuegbar</body></html>";

    fn text(error: &AdapterError) -> String {
        error.to_string()
    }

    #[test]
    fn a_maintenance_page_instead_of_the_description_says_there_are_no_heights() {
        let fetcher = MapFetcher::default();
        fetcher.insert(HEIGHTS, MAINTENANCE.to_vec());
        let error = heights_error(&fetcher, HEIGHTS);
        let text = text(&error);
        assert!(text.contains(HEIGHTS), "{text}");
        assert!(text.contains("maintenance page"), "{text}");
        assert!(text.contains("terrain model"), "{text}");
        // The message is the one of a failed download, not of a missing tile.
        assert!(matches!(
            error,
            AdapterError::Fetch(FetchError::Http { .. })
        ));
    }

    #[test]
    fn a_host_that_serves_the_pdf_again_is_told_apart_from_the_maintenance_page() {
        let fetcher = MapFetcher::default();
        fetcher.insert(HEIGHTS, b"%PDF-1.7 ...".to_vec());
        let text = text(&heights_error(&fetcher, HEIGHTS));
        assert!(text.contains("served again"), "{text}");
        assert!(text.contains("cannot read their tiles yet"), "{text}");
    }

    #[test]
    fn a_host_that_does_not_answer_passes_its_own_error_on() {
        let fetcher = MapFetcher::default();
        let error = heights_error(&fetcher, HEIGHTS);
        assert!(matches!(error, AdapterError::Fetch(_)), "{error}");
    }

    #[test]
    fn the_provider_names_the_terrain_source_of_the_contours() {
        let backend = TlbgBackend::new();
        let info = backend.provider();
        assert_eq!(info.id.as_str(), "tlbg");
        assert_eq!(info.cache_dir.as_deref(), Some("tlbg"));
        assert_eq!(info.terrain_source, "tlbg-dgm1");
    }

    /// A project that only has a folder: the fetch of this backend touches nothing of it.
    struct Bare {
        tiles: Vec<freemapper_adapter_api::records::TileRecord>,
        ndsm: Vec<freemapper_adapter_api::records::NdsmRecord>,
        orthophoto: Option<freemapper_adapter_api::records::WmsRecord>,
        terrain: Option<freemapper_adapter_api::records::WcsRecord>,
        surface: Option<freemapper_adapter_api::records::WcsRecord>,
    }

    impl RasterProject for Bare {
        fn records(&mut self) -> freemapper_adapter_api::project::RasterRecords<'_> {
            freemapper_adapter_api::project::RasterRecords {
                tiles: &mut self.tiles,
                ndsm_tiles: &mut self.ndsm,
                orthophoto: &mut self.orthophoto,
                terrain: &mut self.terrain,
                surface: &mut self.surface,
            }
        }

        fn save(&mut self) -> Result<(), AdapterError> {
            Ok(())
        }

        fn dir(&self) -> &std::path::Path {
            std::path::Path::new(".")
        }

        fn region_bbox(&self) -> BoundingBox {
            BoundingBox {
                min_e: 0.0,
                min_n: 0.0,
                max_e: 1.0,
                max_n: 1.0,
            }
        }

        fn crs(&self) -> crate::crs::Crs {
            crate::crs::Crs::Utm32
        }
    }

    /// A run stops at the fetch, online with the cause and offline because nothing was ever
    /// stored, and it asks the host for nothing but the description of the height data.
    #[test]
    fn the_fetch_stops_with_the_cause_online_and_with_no_stored_model_offline() {
        let fetcher = MapFetcher::default();
        fetcher.insert(HEIGHTS, MAINTENANCE.to_vec());
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().to_path_buf());
        let registry = freemapper_adapter_api::registry::Registry::new();
        let mut project = Bare {
            tiles: Vec::new(),
            ndsm: Vec::new(),
            orthophoto: None,
            terrain: None,
            surface: None,
        };
        let bbox = project.region_bbox();
        let backend = TlbgBackend::new();
        let mut run = |mode| {
            let mut env = AdapterEnv {
                fetcher: &fetcher,
                regions: &registry,
                cache: &cache,
                mode,
                today: crate::clock::today(),
                skip_surface: false,
                progress: &mut |_| {},
            };
            backend.fetch(&mut env, &mut project, &bbox).unwrap_err()
        };
        assert!(matches!(
            run(FetchMode::Online),
            AdapterError::Fetch(FetchError::Http { .. })
        ));
        assert!(matches!(
            run(FetchMode::Offline),
            AdapterError::TerrainNotFetched
        ));
        assert_eq!(
            fetcher.log.borrow().len(),
            1,
            "only the description is asked"
        );
    }
}
