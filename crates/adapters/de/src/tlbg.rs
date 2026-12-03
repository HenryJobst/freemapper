// SPDX-License-Identifier: AGPL-3.0-or-later

//! TLBG Thuringia (GDI-Th, CC BY 4.0, "© GDI-Th"), all in EPSG:25832: the orthophoto from the
//! WMS of the Geoproxy, the height models from the download host of the state.
//!
//! The download host has answered every request with a maintenance page since the first
//! survey (`docs/regions/thueringen-reference.md`, 2026-11-08), and the state has no WCS for
//! its heights. The backend therefore has no terrain model ([`RasterBackend::has_terrain`]):
//! a fetch downloads the orthophoto and says what the host answers to the one address of it
//! that is known, the description of the height data; `derive` then writes no template that
//! needs heights (ADR 0227). A forest map stops at the fetch.
//!
//! What is missing for the tiles: their addresses on the host (the survey knows the file
//! names, `dgm1_32_EEE_NNNN_1_th_2020-2025.tif`, but never saw a download address), their zip
//! layout and TIFF tags. They are not guessed; the reader follows when the host answers.

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::fetch::{ByteRange, Fetcher};
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::AdapterId;
use freemapper_sources::raster_fetch::{fetch_wms_orthophoto, warn_beyond_state};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

use crate::crs::BoundingBox;
use crate::note::{Note, note};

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
    /// The orthophoto WMS, as the manifest says it.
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

    fn has_terrain(&self) -> bool {
        false
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        // No height model exists: nothing of a terrain, surface model or point cloud is stored.
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        *project.records().terrain = None;
        *project.records().surface = None;
        warn_beyond_state(env, project, PROVIDER, "TLBG");
        // Offline the stored image must cover the area; nothing is asked of the host.
        if env.mode == freemapper_adapter_api::fetch::FetchMode::Online {
            (env.progress)(heights_note(env.fetcher, &self.heights));
        }
        // The flight date comes with the tile of a GetFeatureInfo that is not read yet.
        fetch_wms_orthophoto(
            env,
            project,
            bbox,
            (
                &OrthophotoSource::Wms(self.wms.clone()),
                "TLBG",
                &|| None,
                None,
            ),
        )?;
        project.save()
    }
}

/// What the download host answers to the description of the height data: a maintenance page, the
/// file (the host is back, but its tiles cannot be read yet) or no answer at all.
fn heights_note(fetcher: &dyn Fetcher, url: &str) -> Note {
    let range = ByteRange::From { start: 0, len: 8 };
    match fetcher.get_range(url, range) {
        Ok(bytes) if bytes.starts_with(b"%PDF") => note!("warning-tlbg-heights-unread"),
        Ok(_) => note!("warning-tlbg-heights-down"),
        Err(e) => note!(
            "warning-tlbg-heights-unreachable",
            error = crate::note::Arg::error(e)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crs::Crs;
    use crate::fetch::test_support::{MapFetcher, solid_jpeg};
    use crate::fetch::{FetchError, FetchMode};
    use crate::raster::GridSpec;
    use freemapper_adapter_api::records::{NdsmRecord, TileRecord, WcsRecord, WmsRecord};
    use std::path::{Path, PathBuf};

    /// What the host answered to every path: 970 bytes of HTML, HTTP 200
    /// (`docs/regions/thueringen-reference.md`).
    const MAINTENANCE: &[u8] = b"<!DOCTYPE html><html><body>Serviceinformation: \
        Dieser Geodaten-Dienst ist im Moment leider noch nicht verfuegbar</body></html>";

    /// The school of Jena (Carl-Zeiss-Gymnasium), as the survey measured it.
    fn jena() -> BoundingBox {
        BoundingBox {
            min_e: 683_147.0,
            min_n: 5_647_678.0,
            max_e: 683_351.0,
            max_n: 5_647_940.0,
        }
    }

    fn id(note: &Note) -> String {
        note.to_string()
    }

    #[test]
    fn a_maintenance_page_instead_of_the_description_says_there_are_no_heights() {
        let fetcher = MapFetcher::default();
        fetcher.insert(HEIGHTS, MAINTENANCE.to_vec());
        let text = id(&heights_note(&fetcher, HEIGHTS));
        assert!(text.contains("maintenance page"), "{text}");
        assert!(text.contains("geoportal.geoportal-th.de"), "{text}");
    }

    #[test]
    fn a_host_that_serves_the_pdf_again_is_told_apart_from_the_maintenance_page() {
        let fetcher = MapFetcher::default();
        fetcher.insert(HEIGHTS, b"%PDF-1.7 ...".to_vec());
        let text = id(&heights_note(&fetcher, HEIGHTS));
        assert!(text.contains("serves its height data again"), "{text}");
        assert!(text.contains("cannot read the tiles yet"), "{text}");
    }

    #[test]
    fn a_host_that_does_not_answer_names_the_error() {
        let fetcher = MapFetcher::default();
        let text = id(&heights_note(&fetcher, HEIGHTS));
        assert!(text.contains("gives no answer"), "{text}");
    }

    #[test]
    fn the_backend_has_no_terrain_and_names_its_source() {
        let backend = TlbgBackend::new();
        assert!(!backend.has_terrain());
        let info = backend.provider();
        assert_eq!(info.id.as_str(), "tlbg");
        assert_eq!(info.cache_dir.as_deref(), Some("tlbg"));
        assert_eq!(info.terrain_source, "tlbg-dgm1");
    }

    /// A project folder with its raster records, which the fetch of this backend writes into.
    struct TestProject {
        dir: PathBuf,
        tiles: Vec<TileRecord>,
        ndsm: Vec<NdsmRecord>,
        orthophoto: Option<WmsRecord>,
        terrain: Option<WcsRecord>,
        surface: Option<WcsRecord>,
    }

    impl TestProject {
        fn new(dir: PathBuf) -> Self {
            std::fs::create_dir_all(&dir).unwrap();
            Self {
                dir,
                tiles: Vec::new(),
                ndsm: Vec::new(),
                orthophoto: None,
                terrain: None,
                surface: None,
            }
        }
    }

    impl RasterProject for TestProject {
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

        fn dir(&self) -> &Path {
            &self.dir
        }

        fn region_bbox(&self) -> BoundingBox {
            jena()
        }

        fn crs(&self) -> Crs {
            Crs::Utm32
        }
    }

    fn serve_orthophoto(fetcher: &MapFetcher, bbox: &BoundingBox) {
        let photo = GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        for (piece, url) in crate::sources::wms::pieces(&WMS, &photo) {
            fetcher.insert(&url, solid_jpeg(piece.width, piece.height, [90, 110, 70]));
        }
    }

    fn fetch_with(
        fetcher: &MapFetcher,
        project: &mut TestProject,
        mode: FetchMode,
    ) -> (Result<(), AdapterError>, Vec<String>) {
        let scratch = tempfile::tempdir().unwrap();
        let cache = freemapper_adapter_api::cache::CacheDir::new(scratch.path().to_path_buf());
        let registry = freemapper_adapter_api::registry::Registry::new();
        let mut notes = Vec::new();
        let mut env = AdapterEnv {
            fetcher,
            regions: &registry,
            cache: &cache,
            mode,
            today: "2026-11-30".parse().unwrap(),
            skip_surface: false,
            progress: &mut |n| notes.push(n.to_string()),
        };
        let result = TlbgBackend::new().fetch(&mut env, project, &jena());
        (result, notes)
    }

    /// The fetch stores the orthophoto and no height model, drops records of a model an earlier
    /// version of the project had, and tells what the host answers.
    #[test]
    fn the_fetch_stores_the_orthophoto_and_no_terrain() {
        let fetcher = MapFetcher::default();
        fetcher.insert(HEIGHTS, MAINTENANCE.to_vec());
        serve_orthophoto(&fetcher, &jena());
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let old = WcsRecord {
            source: None,
            fetched: "2026-11-01".parse().unwrap(),
            bbox: [0.0; 4],
            date: None,
        };
        project.terrain = Some(old.clone());
        project.surface = Some(old);
        let (result, notes) = fetch_with(&fetcher, &mut project, FetchMode::Online);
        result.unwrap();
        assert!(project.orthophoto.is_some());
        assert!(project.terrain.is_none() && project.surface.is_none());
        assert!(project.tiles.is_empty() && project.ndsm.is_empty());
        assert!(
            project
                .dir
                .join(freemapper_sources::raster_fetch::WMS_ORTHOPHOTO_RELPATH)
                .exists()
        );
        assert!(
            notes.iter().any(|n| n.contains("maintenance page")),
            "{notes:?}"
        );
        // The description of the height data and the pieces of the orthophoto, nothing else.
        let log = fetcher.log.borrow();
        assert_eq!(log[0], HEIGHTS);
        assert!(log[1..].iter().all(|url| url.starts_with(WMS.url.as_ref())));
    }

    /// Offline nothing is asked of the host: the stored orthophoto must cover the area.
    #[test]
    fn offline_the_host_is_not_asked_and_a_missing_orthophoto_is_reported() {
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, notes) = fetch_with(&fetcher, &mut project, FetchMode::Offline);
        assert!(
            matches!(result, Err(AdapterError::OrthophotoNotFetched)),
            "{result:?}"
        );
        assert!(notes.is_empty(), "{notes:?}");
        assert!(fetcher.log.borrow().is_empty());
    }

    /// An orthophoto that cannot be fetched fails the fetch with its own error, not with a
    /// message about heights.
    #[test]
    fn a_failing_orthophoto_fails_the_fetch() {
        let fetcher = MapFetcher::default();
        fetcher.insert(HEIGHTS, MAINTENANCE.to_vec());
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, _) = fetch_with(&fetcher, &mut project, FetchMode::Online);
        assert!(
            matches!(result, Err(AdapterError::Fetch(FetchError::NotFound(_)))),
            "{result:?}"
        );
        assert!(project.orthophoto.is_none());
    }
}
