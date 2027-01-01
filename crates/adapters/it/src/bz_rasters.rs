// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of South Tyrol from the province: terrain and surface model from its WCS (CC0), the
//! orthophoto of 2023 from its WMS (ADR 0338). The models of 0.5 m cover the settled valleys; the
//! cells they leave empty come from the models of 2.5 m, which cover the whole province. The grids
//! of the service do not start on whole metres, so the answers are sampled onto the 1 m grid of the
//! map area. A cell without data is −9999, a box off a coverage is HTTP 404.

use std::borrow::Cow;
use std::path::Path;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher, get_with_retries};
use freemapper_adapter_api::note;
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::{decode_float_tiff, require_stored};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::height_pieces;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_wms_orthophoto, write_heights,
};
use freemapper_sources::warp::{Resample, sample};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

/// The id of the provider.
pub const PROVIDER: &str = "pab";

/// The WCS with the height models.
pub const WCS: &str = "https://geoservices9.civis.bz.it/geoserver/ows";

/// The WMS with the orthophoto of 2023.
pub const WMS: &str = "https://geoservices.buergernetz.bz.it/mapproxy/ows";

/// The most pixels of the 1 m grid one request covers per side (2000 of the fine model).
const PIECE_PX: u32 = 1000;
/// Metres asked beyond a piece, so the cells at its edge have neighbours to weigh.
const MARGIN_M: f64 = 5.0;
/// MB of one model per km², as it is downloaded: Float32 of 0.5 m, not compressed.
const HEIGHT_MB_PER_KM2: f64 = 17.0;
/// MB of the orthophoto per km², as it is downloaded.
const ORTHOPHOTO_MB_PER_KM2: f64 = 8.0;

/// A model of the province.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Terrain,
    Surface,
}

impl Model {
    /// The model as the log and the errors name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Terrain => "terrain model (Provincia autonoma di Bolzano DTM)",
            Self::Surface => "surface model (Provincia autonoma di Bolzano DSM)",
        }
    }

    /// The name of the coverage without its resolution. The province calls the surface model
    /// "DigitalElevationModel".
    fn coverage(self) -> &'static str {
        match self {
            Self::Terrain => "p_bz-Elevation__DigitalTerrainModel",
            Self::Surface => "p_bz-Elevation__DigitalElevationModel",
        }
    }
}

/// The request for `bounds` (EPSG:25832) of `model`, `resolution` `"0.5m"` or `"2.5m"`.
pub fn coverage_url(model: Model, resolution: &str, bounds: &BoundingBox) -> String {
    format!(
        "{WCS}?service=WCS&version=2.0.1&request=GetCoverage&format=image/tiff\
         &coverageId={}-{resolution}&subset=E({},{})&subset=N({},{})",
        model.coverage(),
        bounds.min_e,
        bounds.max_e,
        bounds.min_n,
        bounds.max_n
    )
}

/// Fills the empty cells of `piece` from the model of `resolution`, and returns how many it
/// filled. A box off the coverage fills none.
fn fill_from(
    fetcher: &dyn Fetcher,
    model: Model,
    resolution: &str,
    piece: &mut Raster<f32>,
) -> Result<usize, FetchError> {
    let b = piece.grid.bounds();
    let margin = BoundingBox {
        min_e: b.min_e - MARGIN_M,
        min_n: b.min_n - MARGIN_M,
        max_e: b.max_e + MARGIN_M,
        max_n: b.max_n + MARGIN_M,
    };
    let url = coverage_url(model, resolution, &margin);
    let read = get_with_retries(fetcher, &url, |bytes| {
        decode_float_tiff(bytes).map_err(|e| FetchError::Http {
            url: url.clone(),
            message: format!("no height model in the answer: {e}"),
        })
    });
    let heights = match read {
        Ok(heights) => heights,
        Err(FetchError::NotFound(_)) => return Ok(0),
        Err(e) => return Err(e),
    };
    let g = piece.grid;
    let mut filled = 0;
    for y in 0..g.height {
        for x in 0..g.width {
            if !piece.get(x, y).is_nan() {
                continue;
            }
            let e = g.west + (f64::from(x) + 0.5) * g.pixel_size;
            let n = g.north - (f64::from(y) + 0.5) * g.pixel_size;
            if let Some(z) = sample(&heights, e, n, Resample::Bilinear) {
                piece.set(x, y, z);
                filled += 1;
            }
        }
    }
    Ok(filled)
}

/// The heights of `model` over `bbox` on its 1 m grid, and the thousandths of its cells that come
/// from the model of 2.5 m. An area without any height is an error.
pub fn read_model(
    fetcher: &dyn Fetcher,
    model: Model,
    bbox: &BoundingBox,
) -> Result<(Raster<f32>, u32), FetchError> {
    let refused = |message: String| FetchError::Http {
        url: WCS.to_string(),
        message,
    };
    let grid = GridSpec::covering(bbox, 1.0);
    let mut all = Raster::filled(grid, f32::NAN);
    let mut coarse = 0;
    for piece in height_pieces::pieces(&grid, PIECE_PX) {
        let mut part = Raster::filled(piece, f32::NAN);
        fill_from(fetcher, model, "0.5m", &mut part)?;
        if part.data.iter().any(|z| z.is_nan()) {
            coarse += fill_from(fetcher, model, "2.5m", &mut part)?;
        }
        all.paste(&part).map_err(|e| refused(e.to_string()))?;
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(refused(format!(
            "the {} holds no height inside the map area",
            model.label()
        )));
    }
    let permille = (coarse as f64 * 1000.0 / all.data.len().max(1) as f64).round() as u32;
    // A share below the tenth of a percent is still not zero: the warning says 0.1.
    Ok((all, permille.max(u32::from(coarse > 0))))
}

/// The orthophoto of the province.
fn orthophoto() -> OrthophotoSource {
    OrthophotoSource::Wms(WmsService {
        url: Cow::Borrowed(WMS),
        layer: Cow::Borrowed("p_bz-Orthoimagery:Aerial-2023-RGB"),
        crs: Crs::Utm32,
        extra: Cow::Borrowed(""),
        max_px: 2000,
    })
}

/// The rasters of the province.
pub struct PabRasters {
    info: ProviderInfo,
}

impl PabRasters {
    pub fn new() -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "pab-dtm".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }
}

impl Default for PabRasters {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for PabRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The orthophoto, then the terrain model (required) and the surface model.
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (fetcher, mode) = (env.fetcher, env.mode);
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        fetch_wms_orthophoto(
            env,
            project,
            bbox,
            (
                &orthophoto(),
                "Provincia autonoma di Bolzano",
                &|| Some("2023".to_string()),
                None,
            ),
        )?;
        let root = project.dir().to_path_buf();
        fetch_area_heights(
            env,
            project,
            bbox,
            Within::MapArea,
            (Model::Terrain.label(), Model::Surface.label()),
            &mut |surface, out: &Path, progress: &mut dyn FnMut(Note)| {
                let model = if surface {
                    Model::Surface
                } else {
                    Model::Terrain
                };
                if mode == FetchMode::Offline {
                    let grid = GridSpec::covering(bbox, 1.0);
                    require_stored(out, &grid.bounds(), model.label())?;
                    return Ok(HeightModel::default());
                }
                let (heights, coarse) = read_model(fetcher, model, bbox)?;
                // The surface model is missing where the terrain model is: one warning says both.
                if coarse > 0 && !surface {
                    progress(note!(
                        in crate::messages::NOTES, "warning-terrain-coarse-pab-share",
                        percent = format!("{:.1}", f64::from(coarse) / 10.0)
                    ));
                }
                write_heights(&heights, &root, out, model.label())
            },
            &mut |_, _, _, _| {},
        )
    }

    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let km2 = area.map_bbox.width() * area.map_bbox.height() / 1.0e6;
        let item = |what: &str, megabytes: f64, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes,
            cached: false,
            part,
            store: Store::Project,
        };
        vec![
            item(
                "Provincia autonoma di Bolzano terrain model (DTM)",
                km2 * HEIGHT_MB_PER_KM2,
                Part::Terrain,
            ),
            item(
                "Provincia autonoma di Bolzano orthophoto",
                km2 * ORTHOPHOTO_MB_PER_KM2,
                Part::Orthophoto,
            ),
            item(
                "Provincia autonoma di Bolzano surface model (DSM)",
                km2 * HEIGHT_MB_PER_KM2,
                Part::Surface,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::testing::MapFetcher;
    use freemapper_sources::float_tiff::encode_float_geotiff;

    const BOZEN: &[u8] = include_bytes!("../tests/fixtures/dtm-bozen-40m.tif");

    fn area() -> BoundingBox {
        BoundingBox {
            min_e: 680_410.0,
            min_n: 5_152_110.0,
            max_e: 680_430.0,
            max_n: 5_152_130.0,
        }
    }

    fn asked(model: Model, resolution: &str) -> String {
        coverage_url(
            model,
            resolution,
            &BoundingBox {
                min_e: 680_405.0,
                min_n: 5_152_105.0,
                max_e: 680_435.0,
                max_n: 5_152_135.0,
            },
        )
    }

    /// A grid over the area and its margin, every cell `z`, −9999 west of `680_420`.
    fn half(z: f32, resolution: f64) -> Vec<u8> {
        let grid = GridSpec {
            west: 680_404.75,
            north: 5_152_135.25,
            pixel_size: resolution,
            width: (31.0 / resolution).ceil() as u32,
            height: (31.0 / resolution).ceil() as u32,
        };
        let mut raster = Raster::filled(grid, z);
        for y in 0..grid.height {
            for x in 0..grid.width {
                if grid.west + (f64::from(x) + 0.5) * resolution < 680_420.0 {
                    raster.set(x, y, -9999.0);
                }
            }
        }
        encode_float_geotiff(&raster).unwrap()
    }

    #[test]
    fn the_url_names_the_coverage_and_the_box() {
        assert_eq!(
            asked(Model::Surface, "2.5m"),
            "https://geoservices9.civis.bz.it/geoserver/ows?service=WCS&version=2.0.1\
             &request=GetCoverage&format=image/tiff\
             &coverageId=p_bz-Elevation__DigitalElevationModel-2.5m\
             &subset=E(680405,680435)&subset=N(5152105,5152135)"
        );
    }

    #[test]
    fn an_answer_of_the_service_fills_the_metre_grid() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&asked(Model::Terrain, "0.5m"), BOZEN.to_vec());
        let (heights, coarse) = read_model(&fetcher, Model::Terrain, &area()).unwrap();
        assert_eq!((heights.grid.width, heights.grid.height), (20, 20));
        assert!(heights.data.iter().all(|z| *z > 200.0 && *z < 300.0));
        assert_eq!(coarse, 0);
        assert_eq!(fetcher.log.borrow().len(), 1);
    }

    #[test]
    fn the_coarse_model_fills_what_the_fine_one_leaves_empty() {
        let fetcher = MapFetcher::default();
        fetcher.insert(&asked(Model::Terrain, "0.5m"), half(500.0, 0.5));
        let mut coarse_model = Raster::filled(
            GridSpec {
                west: 680_403.75,
                north: 5_152_136.25,
                pixel_size: 2.5,
                width: 14,
                height: 14,
            },
            600.0,
        );
        coarse_model.set(0, 0, 600.0);
        fetcher.insert(
            &asked(Model::Terrain, "2.5m"),
            encode_float_geotiff(&coarse_model).unwrap(),
        );
        let (heights, coarse) = read_model(&fetcher, Model::Terrain, &area()).unwrap();
        assert_eq!((heights.get(0, 0), heights.get(19, 19)), (600.0, 500.0));
        assert!((400..=600).contains(&coarse), "{coarse}");
    }

    #[test]
    fn an_area_off_both_coverages_is_an_error() {
        let error = read_model(&MapFetcher::default(), Model::Surface, &area())
            .unwrap_err()
            .to_string();
        assert!(error.contains("no height inside"), "{error}");
    }
}
