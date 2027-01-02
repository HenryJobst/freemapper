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
use freemapper_adapter_api::trust::TrustAnchors;
use freemapper_georef::crs::{BoundingBox, Crs};
use freemapper_sources::height_model::HeightModel;
use freemapper_sources::height_pieces::store_model;
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_orthophoto_with, fetch_wms_orthophoto,
};
use freemapper_sources::wms::{OrthophotoSource, WmsService};
use geo::{Area, BooleanOps, Contains, Intersects};
use geo_types::{MultiPolygon, Point, Rect};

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

/// The part of a map area from which a region counts as touched: one cell of the height grid.
/// Less of a region is no height the map could lose, and outlines simplified differently leave
/// such slivers on a border.
const MIN_PART_M2: f64 = 1.0;

/// The regions of Belgium as areas in the CRS of the maps. Each has an outline of its own: the
/// outline of the country holds the territorial sea, which is no region.
pub struct Regions {
    flanders: MultiPolygon<f64>,
    brussels: MultiPolygon<f64>,
    wallonia: MultiPolygon<f64>,
}

impl Regions {
    pub fn new(
        flanders: MultiPolygon<f64>,
        brussels: MultiPolygon<f64>,
        wallonia: MultiPolygon<f64>,
    ) -> Self {
        Self {
            flanders,
            brussels,
            wallonia,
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
        } else if self.wallonia.contains(&p) {
            Some(Territory::Wallonia)
        } else {
            None
        }
    }

    /// The regions that `bbox` (UTM 31) touches and the share of its area in each, by the
    /// outlines themselves: a strip of a second region counts however narrow it is, from 1 m²
    /// on (`MIN_PART_M2`). The shares of a map area partly abroad or at sea sum to less than 1.
    pub fn shares(&self, bbox: &BoundingBox) -> Vec<(Territory, f64)> {
        let area = Rect::new((bbox.min_e, bbox.min_n), (bbox.max_e, bbox.max_n)).to_polygon();
        let whole = area.unsigned_area();
        if whole <= 0.0 {
            return Vec::new();
        }
        [
            (Territory::Flanders, &self.flanders),
            (Territory::Brussels, &self.brussels),
            (Territory::Wallonia, &self.wallonia),
        ]
        .into_iter()
        .filter_map(|(region, land)| {
            // Most areas lie far from the region: no clipping then.
            if !land.intersects(&area) {
                return None;
            }
            let part = land.intersection(&area).unsigned_area();
            (part >= MIN_PART_M2).then(|| (region, (part / whole).min(1.0)))
        })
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
    let names = (model.label(), model.source());
    store_model(mode, names, bbox, root, out, || {
        flanders::read_model(fetcher, model, bbox, crs)
    })
}

fn fetch_brussels_terrain(
    fetcher: &dyn Fetcher,
    mode: FetchMode,
    bbox: &BoundingBox,
    crs: Crs,
    (root, out): (&Path, &Path),
) -> Result<HeightModel, FetchError> {
    let names = (brussels::TERRAIN_LABEL, brussels::TERRAIN_SOURCE);
    store_model(mode, names, bbox, root, out, || {
        brussels::read_terrain(fetcher, bbox, crs)
    })
}

fn fetch_walloon_terrain(
    mode: FetchMode,
    folder: &Path,
    bbox: &BoundingBox,
    crs: Crs,
    (root, out): (&Path, &Path),
) -> Result<HeightModel, FetchError> {
    let names = (
        walloon_terrain::TERRAIN_LABEL,
        walloon_terrain::TERRAIN_SOURCE,
    );
    store_model(mode, names, bbox, root, out, || {
        walloon_terrain::read_terrain(folder, bbox, crs)
    })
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
            Within::MapArea,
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
            Within::MapArea,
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
            Within::MapArea,
            (across::TERRAIN_LABEL, across::TERRAIN_LABEL),
            &mut |_, out: &Path, _progress: &mut dyn FnMut(Note)| {
                let names = (across::TERRAIN_LABEL, across::TERRAIN_SOURCE);
                store_model(mode, names, bbox, &root, out, || {
                    across::terrain(fetcher, regions, touched, (bbox, crs), &folder)
                })
            },
            &mut |_, _, _, _| {},
        );
        env.skip_surface = skipped;
        result
    }
}

/// The anchors of the services of the SPW (ADR 0345): `geoservices.wallonie.be` sends its
/// certificate without the intermediate `GlobalSign GCC R46 OV TLS CA 2025` (valid to
/// 2029-06-23), which rustls does not fetch. The host is checked against it and the root
/// `GlobalSign Root R46` only, and follows no redirect.
pub const SPW_TRUST: TrustAnchors = TrustAnchors {
    host: "geoservices.wallonie.be",
    pems: &[
        include_bytes!("../../../../assets/tls/globalsign-gcc-r46-ov-tls-ca-2025.pem"),
        include_bytes!("../../../../assets/tls/globalsign-root-r46.pem"),
    ],
};

impl RasterBackend for BelgianRasters {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    fn trust(&self) -> Option<&TrustAnchors> {
        Some(&SPW_TRUST)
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
            Within::MapArea,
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
        let b = &area.region_bbox;
        let km2 = (b.get().max_e - b.get().min_e) * (b.get().max_n - b.get().min_n) / 1.0e6;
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

#[cfg(test)]
mod region_tests {
    use super::*;
    use geo_types::polygon;

    fn rectangle(min_e: f64, min_n: f64, max_e: f64, max_n: f64) -> MultiPolygon<f64> {
        MultiPolygon::new(vec![polygon![
            (x: min_e, y: min_n),
            (x: max_e, y: min_n),
            (x: max_e, y: max_n),
            (x: min_e, y: max_n),
        ]])
    }

    /// Flanders 1 km wide, a strip of Brussels of 10 m beside it, Wallonia south of both.
    fn regions() -> Regions {
        Regions::new(
            rectangle(0.0, 0.0, 1000.0, 1000.0),
            rectangle(1000.0, 0.0, 1010.0, 1000.0),
            rectangle(0.0, -1000.0, 2000.0, 0.0),
        )
    }

    /// A strip of a second region narrower than a twentieth of the side lies between the points
    /// of a 21 × 21 window. It is found, and its share is its part of the area.
    #[test]
    fn a_narrow_strip_of_a_second_region_is_found() {
        let area = BoundingBox {
            min_e: 0.0,
            min_n: 100.0,
            max_e: 1015.0,
            max_n: 900.0,
        };
        let regions = regions();
        assert_eq!(
            regions.touched(&area),
            [Territory::Flanders, Territory::Brussels]
        );
        let shares = regions.shares(&area);
        assert!((shares[0].1 - 1000.0 / 1015.0).abs() < 1e-9, "{shares:?}");
        assert!((shares[1].1 - 10.0 / 1015.0).abs() < 1e-9, "{shares:?}");
        assert!(!regions.wholly_in(&area, Territory::Flanders));
        // A corner of 6 m by 6 m of Wallonia counts as well.
        let corner = BoundingBox {
            min_e: 200.0,
            min_n: -6.0,
            max_e: 206.0,
            max_n: 800.0,
        };
        assert_eq!(
            regions.touched(&corner),
            [Territory::Flanders, Territory::Wallonia]
        );
    }

    /// Less than one cell of the height grid (1 m²) of a region is no part of the map: where
    /// two outlines were simplified differently, an area on the border must not need the
    /// services of the neighbour.
    #[test]
    fn less_than_a_cell_of_a_region_does_not_count() {
        let area = BoundingBox {
            min_e: 500.0,
            min_n: -0.001,
            max_e: 900.0,
            max_n: 400.0,
        };
        let regions = regions();
        assert_eq!(regions.touched(&area), [Territory::Flanders]);
        assert!(regions.wholly_in(&area, Territory::Flanders));
        // Off every region nothing is touched.
        let off = BoundingBox {
            min_e: 3000.0,
            min_n: 3000.0,
            max_e: 4000.0,
            max_n: 4000.0,
        };
        assert!(regions.touched(&off).is_empty());
        assert!(regions.one(&off).is_err());
    }
}
