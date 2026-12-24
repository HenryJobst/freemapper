// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of Belgium: one backend that sends an area to the services of its region. Flanders
//! has the height models of the DHMV II and the aerial photographs of Digitaal Vlaanderen, Brussels
//! those of UrbIS, and Wallonia the orthophoto of the SPW and a terrain model that a person
//! downloads. An area that lies in more than one region is read from each region and put together
//! ([`crate::across`]); one outside the country is refused.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::{AdapterError, FetchError};
use freemapper_adapter_api::estimate::{EstimateArea, EstimateEnv};
use freemapper_adapter_api::fetch::{FetchMode, Fetcher};
use freemapper_adapter_api::note::Note;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::records::{AdapterId, EstimateItem, Part, Store};
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::float_tiff::{require_stored, write_float_raster};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::raster::GridSpec;
use freemapper_sources::raster_fetch::{
    fetch_area_heights, fetch_orthophoto_with, fetch_wms_orthophoto,
};
use freemapper_sources::wms::{OrthophotoSource, WmsService};
use geo::Contains;
use geo_types::{MultiPolygon, Point};

use crate::across;
use crate::brussels;
use crate::flanders::{self, Model};
use crate::{wallonia, walloon_terrain};

/// The id of the provider.
pub const PROVIDER: &str = "belgium";

/// The WMS of the aerial photographs of Digitaal Vlaanderen: the newest summer flight, asked for
/// in the CRS of the map, at most 2048 px a side.
pub const FLANDERS_WMS: WmsService = WmsService {
    url: Cow::Borrowed("https://geo.api.vlaanderen.be/OMW/wms"),
    layer: Cow::Borrowed("OMWRGB26VL"),
    crs: Crs::Utm31,
    extra: Cow::Borrowed(""),
    max_px: 2048,
};

/// MB of a height model per km² at 1 m: an uncompressed Float32 raster, 5.3 MB measured on
/// 1.16 km² of Leuven.
const HEIGHT_MB_PER_KM2: f64 = 5.3;
/// MB of the orthophoto per km² at 0.2 m, as for the other countries with a JPEG WMS.
const ORTHOPHOTO_MB_PER_KM2: f64 = 6.8;
/// MB of the terrain model of Wallonia per km² at 50 cm as Float32 (a person downloads it).
const WALLONIA_HEIGHT_MB_PER_KM2: f64 = 16.0;
/// MB of the terrain model of UrbIS per km²: Float64 in tiles of 96 px, 0.3 MB per 100 m square
/// measured, about 30 for a km² with the padding of the tiles.
const BRUSSELS_HEIGHT_MB_PER_KM2: f64 = 9.0;
/// MB of the orthophoto of UrbIS per km² at 0.2 m: PNG of four bands, 2.7 MB measured on a
/// 200 m square of the city centre.
const BRUSSELS_ORTHOPHOTO_MB_PER_KM2: f64 = 67.0;

/// The regions of Belgium.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Territory {
    Flanders,
    Brussels,
    Wallonia,
}

impl Territory {
    /// The region as the messages name it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Flanders => "Flanders",
            Self::Brussels => "the Brussels-Capital Territory",
            Self::Wallonia => "Wallonia",
        }
    }
}

/// The regions of Belgium as areas in the CRS of the maps. Wallonia is the rest of the country.
pub struct Regions {
    country: MultiPolygon<f64>,
    flanders: MultiPolygon<f64>,
    brussels: MultiPolygon<f64>,
}

impl Regions {
    pub fn new(
        country: MultiPolygon<f64>,
        flanders: MultiPolygon<f64>,
        brussels: MultiPolygon<f64>,
    ) -> Self {
        Self {
            country,
            flanders,
            brussels,
        }
    }

    /// Whether `bbox` (UTM 31) lies wholly in `territory`.
    pub fn wholly_in(&self, bbox: &BoundingBox, territory: Territory) -> bool {
        self.touched(bbox) == [territory]
    }

    /// The region of a position (UTM 31), `None` outside the country.
    pub fn at(&self, easting: f64, northing: f64) -> Option<Territory> {
        let p = Point::new(easting, northing);
        if self.brussels.contains(&p) {
            Some(Territory::Brussels)
        } else if self.flanders.contains(&p) {
            Some(Territory::Flanders)
        } else if self.country.contains(&p) {
            Some(Territory::Wallonia)
        } else {
            None
        }
    }

    /// The regions that `bbox` (UTM 31) touches and the share of the points in each, read at
    /// 21 × 21 points across it; the shares of a map area partly abroad sum to less than 1.
    pub fn shares(&self, bbox: &BoundingBox) -> Vec<(Territory, f64)> {
        let mut count = [0_u32; 3];
        for i in 0..=20 {
            for j in 0..=20 {
                let e = bbox.min_e + (bbox.max_e - bbox.min_e) * f64::from(i) / 20.0;
                let n = bbox.min_n + (bbox.max_n - bbox.min_n) * f64::from(j) / 20.0;
                if let Some(region) = self.at(e, n) {
                    count[region as usize] += 1;
                }
            }
        }
        [
            Territory::Flanders,
            Territory::Brussels,
            Territory::Wallonia,
        ]
        .into_iter()
        .filter(|r| count[*r as usize] > 0)
        .map(|r| (r, f64::from(count[r as usize]) / 441.0))
        .collect()
    }

    /// The regions that `bbox` (UTM 31) touches, in the order of [`Territory`].
    pub fn touched(&self, bbox: &BoundingBox) -> Vec<Territory> {
        self.shares(bbox).into_iter().map(|(r, _)| r).collect()
    }

    /// The one region `bbox` lies in, or why it has none.
    pub fn one(&self, bbox: &BoundingBox) -> Result<Territory, FetchError> {
        let refused = |message: String| FetchError::Http {
            url: flanders::DHMV_WCS.to_string(),
            message,
        };
        match self.touched(bbox).as_slice() {
            [one] => Ok(*one),
            [] => Err(refused("the map area lies outside Belgium".to_string())),
            many => Err(refused(format!(
                "the map area lies in more than one region ({}); every region of Belgium has its own services, so draw the area inside one",
                many.iter()
                    .map(|r| r.label())
                    .collect::<Vec<_>>()
                    .join(" and ")
            ))),
        }
    }
}

/// The terrain model `model` written as a Float32 GeoTIFF `out`. Offline, the model stored at
/// `out` is kept when it covers the area.
fn fetch_flemish_model(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    model: Model,
    bbox: &BoundingBox,
    crs: Crs,
    (root, out): (&Path, &Path),
) -> Result<HeightModel, FetchError> {
    if mode == FetchMode::Offline {
        let area = GridSpec::covering(bbox, 1.0).bounds();
        require_stored(out, &area, model.label())?;
        return Ok(HeightModel::default());
    }
    write_float_raster(
        &flanders::read_model(fetcher, model, bbox, crs)?,
        root,
        out,
        model.source(),
    )?;
    Ok(HeightModel::default())
}

fn fetch_brussels_terrain(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    bbox: &BoundingBox,
    crs: Crs,
    (root, out): (&Path, &Path),
) -> Result<HeightModel, FetchError> {
    if mode == FetchMode::Offline {
        let area = GridSpec::covering(bbox, 1.0).bounds();
        require_stored(out, &area, brussels::TERRAIN_LABEL)?;
        return Ok(HeightModel::default());
    }
    write_float_raster(
        &brussels::read_terrain(fetcher, bbox, crs)?,
        root,
        out,
        brussels::TERRAIN_SOURCE,
    )?;
    Ok(HeightModel::default())
}

fn fetch_walloon_terrain(
    mode: FetchMode,
    folder: &Path,
    bbox: &BoundingBox,
    crs: Crs,
    (root, out): (&Path, &Path),
) -> Result<HeightModel, FetchError> {
    if mode == FetchMode::Offline {
        let area = GridSpec::covering(bbox, 1.0).bounds();
        require_stored(out, &area, walloon_terrain::TERRAIN_LABEL)?;
        return Ok(HeightModel::default());
    }
    write_float_raster(
        &walloon_terrain::read_terrain(folder, bbox, crs)?,
        root,
        out,
        walloon_terrain::TERRAIN_SOURCE,
    )?;
    Ok(HeightModel::default())
}

/// The rasters of Belgium: requested for the area and stored in the project folder.
pub struct BelgianRasters {
    info: ProviderInfo,
    regions: Arc<Regions>,
}

impl BelgianRasters {
    pub fn new(regions: Arc<Regions>) -> Self {
        Self {
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "dhmv".to_string(),
                kind: RasterKind::PerArea,
            },
            regions,
        }
    }

    /// The regions of the country.
    pub fn regions(&self) -> &Regions {
        &self.regions
    }

    /// The rasters of an area in Wallonia: the orthophoto of the SPW and the terrain model from the
    /// files a person put into the folder ([`walloon_terrain`]). The orthophoto comes first, so
    /// that it is stored when the fetch stops for the files. The SPW has a surface model, but
    /// only as a picture, so none is read.
    fn fetch_wallonia(
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let mode = env.mode;
        let crs = project.crs();
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        let flight = || None;
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("ArcGIS", "SPW (Wallonia)", &flight, None),
            &|fetcher, bbox, root, out| wallonia::fetch_orthophoto(fetcher, bbox, crs, root, out),
        )?;
        let root = project.dir().to_path_buf();
        let folder = walloon_terrain::folder(env.cache);
        let skipped = std::mem::replace(&mut env.skip_surface, true);
        let result = fetch_area_heights(
            env,
            project,
            bbox,
            "belgium",
            (
                walloon_terrain::TERRAIN_LABEL,
                walloon_terrain::TERRAIN_LABEL,
            ),
            &mut |_, out: &Path, _progress: &mut dyn FnMut(Note)| {
                fetch_walloon_terrain(mode, &folder, bbox, crs, (&root, out))
            },
            &mut |_, _, _, _| {},
        );
        env.skip_surface = skipped;
        result
    }

    /// The rasters of an area in Brussels: the orthophoto and the terrain model of UrbIS. UrbIS
    /// has no surface model, so none is read, and a stored one of another area goes.
    fn fetch_brussels(
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let (fetcher, mode) = (env.fetcher, env.mode);
        let crs = project.crs();
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        let flight = || None;
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("WCS", "UrbIS (Brussels)", &flight, None),
            &|fetcher, bbox, root, out| brussels::fetch_orthophoto(fetcher, bbox, crs, root, out),
        )?;
        let root = project.dir().to_path_buf();
        let skipped = std::mem::replace(&mut env.skip_surface, true);
        let result = fetch_area_heights(
            env,
            project,
            bbox,
            "belgium",
            (brussels::TERRAIN_LABEL, brussels::TERRAIN_LABEL),
            &mut |_, out: &Path, _progress: &mut dyn FnMut(Note)| {
                fetch_brussels_terrain(fetcher, mode, bbox, crs, (&root, out))
            },
            &mut |_, _, _, _| {},
        );
        env.skip_surface = skipped;
        result
    }

    /// The rasters of an area in more than one region: the orthophoto and the terrain model of
    /// each region put together ([`across`]). There is no surface model: only Flanders has one,
    /// so the nDSM would stop at the border, and a stored one of another area goes.
    fn fetch_across(
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
        regions: &Regions,
        touched: &[Territory],
    ) -> Result<(), AdapterError> {
        let (fetcher, mode) = (env.fetcher, env.mode);
        let crs = project.crs();
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        let flight = || None;
        fetch_orthophoto_with(
            env,
            project,
            bbox,
            ("WMS and WCS", "Belgium", &flight, None),
            &|fetcher, bbox, root, out| {
                across::orthophoto(fetcher, regions, touched, (bbox, crs), (root, out))
            },
        )?;
        let root = project.dir().to_path_buf();
        let folder = walloon_terrain::folder(env.cache);
        if touched.contains(&Territory::Flanders) {
            (env.progress)(freemapper_adapter_api::note!(
                "warning-model-unavailable",
                model = Model::Dsm.label(),
                error = "the map area lies in more than one region"
            ));
        }
        let skipped = std::mem::replace(&mut env.skip_surface, true);
        let result = fetch_area_heights(
            env,
            project,
            bbox,
            "belgium",
            (across::TERRAIN_LABEL, across::TERRAIN_LABEL),
            &mut |_, out: &Path, _progress: &mut dyn FnMut(Note)| {
                if mode == FetchMode::Offline {
                    let area = GridSpec::covering(bbox, 1.0).bounds();
                    require_stored(out, &area, across::TERRAIN_LABEL)?;
                    return Ok(HeightModel::default());
                }
                write_float_raster(
                    &across::terrain(fetcher, regions, touched, (bbox, crs), &folder)?,
                    &root,
                    out,
                    across::TERRAIN_SOURCE,
                )?;
                Ok(HeightModel::default())
            },
            &mut |_, _, _, _| {},
        );
        env.skip_surface = skipped;
        result
    }
}

impl RasterBackend for BelgianRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    /// The orthophoto first, then the terrain model (required) and the surface model (a
    /// template: a failure costs a warning and a stored one stays while it covers the area).
    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        let touched = self.regions.touched(bbox);
        let region = match touched.as_slice() {
            [one] => *one,
            [] => return Err(self.regions.one(bbox).unwrap_err().into()),
            _ => return Self::fetch_across(env, project, bbox, &self.regions, &touched),
        };
        let (fetcher, mode) = (env.fetcher, env.mode);
        let crs = project.crs();
        match region {
            Territory::Flanders => {}
            Territory::Brussels => return Self::fetch_brussels(env, project, bbox),
            Territory::Wallonia => return Self::fetch_wallonia(env, project, bbox),
        }
        project.records().tiles.clear();
        project.records().ndsm_tiles.clear();
        // The service names no flight date; a stored image is renewed after 30 days.
        let flight = || None;
        fetch_wms_orthophoto(
            env,
            project,
            bbox,
            (
                &OrthophotoSource::Wms(FLANDERS_WMS),
                "Digitaal Vlaanderen",
                &flight,
                None,
            ),
        )?;
        let root = project.dir().to_path_buf();
        fetch_area_heights(
            env,
            project,
            bbox,
            "belgium",
            (Model::Dtm.label(), Model::Dsm.label()),
            &mut |surface, out: &Path, _progress: &mut dyn FnMut(Note)| {
                let model = if surface { Model::Dsm } else { Model::Dtm };
                fetch_flemish_model(fetcher, mode, model, bbox, crs, (&root, out))
            },
            &mut |_, _, _, _| {},
        )?;
        Ok(())
    }

    /// The area at the sizes the services answer: heights at 1 m as Float32, the orthophoto as
    /// JPEG at 0.2 m. All three are stored in the project folder.
    fn estimate(&self, area: &EstimateArea, _env: &EstimateEnv<'_>) -> Vec<EstimateItem> {
        let b = &area.bbox_25833;
        let km2 = (b.max_e - b.min_e) * (b.max_n - b.min_n) / 1.0e6;
        let item = |what: &str, per_km2: f64, part: Part| EstimateItem {
            what: what.to_string(),
            megabytes: km2 * per_km2,
            cached: false,
            part,
            store: Store::Project,
        };
        let mut shares = self.regions.shares(&area.map_bbox);
        // Outside the country the Flemish services are the ones that would be asked.
        if shares.is_empty() {
            shares.push((Territory::Flanders, 1.0));
        }
        let total: f64 = shares.iter().map(|(_, share)| share).sum();
        let mut items = Vec::new();
        // Each region is asked for the whole area, but only its part is a download worth naming.
        for (region, share) in &shares {
            let part = |per_km2: f64| per_km2 * share / total;
            let item = |what: &str, per_km2: f64, part_of: Part| item(what, part(per_km2), part_of);
            match region {
                Territory::Brussels => {
                    items.push(item(
                        "UrbIS terrain model (Altitude 2019)",
                        BRUSSELS_HEIGHT_MB_PER_KM2,
                        Part::Terrain,
                    ));
                    items.push(item(
                        "UrbIS orthophoto",
                        BRUSSELS_ORTHOPHOTO_MB_PER_KM2,
                        Part::Orthophoto,
                    ));
                }
                Territory::Wallonia => {
                    items.push(item(
                        "SPW terrain model (MNT 2021-2022, files you download)",
                        WALLONIA_HEIGHT_MB_PER_KM2,
                        Part::Terrain,
                    ));
                    items.push(item(
                        "SPW orthophoto",
                        ORTHOPHOTO_MB_PER_KM2,
                        Part::Orthophoto,
                    ));
                }
                Territory::Flanders => {
                    items.push(item(
                        "Digitaal Vlaanderen terrain model (DHMV II DTM)",
                        HEIGHT_MB_PER_KM2,
                        Part::Terrain,
                    ));
                    items.push(item(
                        "Digitaal Vlaanderen orthophoto",
                        ORTHOPHOTO_MB_PER_KM2,
                        Part::Orthophoto,
                    ));
                    // Only a map wholly in Flanders has a surface model.
                    if shares.len() == 1 {
                        items.push(item(
                            "Digitaal Vlaanderen surface model (DHMV II DSM)",
                            HEIGHT_MB_PER_KM2,
                            Part::Surface,
                        ));
                    }
                }
            }
        }
        items
    }
}

/// A position as the map CRS names it; for the tests of the regions.
#[cfg(test)]
pub(crate) fn utm31(lat: f64, lon: f64) -> (f64, f64) {
    use freemapper_georef::crs::LatLon;
    let p = Crs::Utm31.forward(LatLon { lat, lon });
    (p.easting, p.northing)
}
