// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a region supplies: the trait an adapter implements.

use freemapper_georef::crs::{BoundingBox, Crs, LatLon};
use geo_types::MultiPolygon;

use crate::alkis::{AlkisSource, FetchArea};
use crate::auth::AuthSpec;
use crate::credit::{CreditLine, UsedSources};
use crate::endpoints::Endpoint;
use crate::estimate::{EstimateArea, EstimateEnv};
use crate::extras::{ExtraSet, NasService, RasterTemplate, TreeDataset};
use crate::geometry::Frame;
use crate::hints::HintRules;
use crate::info::{Declared, RegionInfo};
use crate::note::Note;
use crate::permits::PermitSource;
use crate::permits::{AdminCodeLabel, AdminUnitLevel};
use crate::pointcloud::PointCloudBackend;
use crate::policy::UrlPolicy;
use crate::rasters::RasterBackend;
use crate::records::EstimateItem;

/// Everything one state or country supplies: who it is and where it lies, its OSM extracts, its
/// ALKIS service, its rasters, its extra sources, the credit it asks for and what a map of it
/// downloads. The engine asks the adapters of the registry and names no region itself.
pub trait RegionAdapter: Send + Sync {
    /// Identity and static facts.
    fn info(&self) -> &RegionInfo;

    /// What the manifest of the adapter declares about itself. `None`: the adapter has no
    /// manifest.
    fn declared(&self) -> Option<&Declared> {
        None
    }

    /// The hosts every request for this adapter is held to, redirects included: an adapter
    /// asks the hosts its manifest declares and no other, whether it is built into the program
    /// or came from a folder. `None`: the adapter has no manifest and asks as its code asks.
    fn policy(&self) -> Option<&UrlPolicy> {
        None
    }

    /// The addresses the adapter asks, for the service check (ADR 0344). Empty for an adapter
    /// whose manifest states them.
    fn endpoints(&self) -> &[Endpoint] {
        &[]
    }

    /// The login the region's downloads need: the host, the variables that hold it and what to
    /// order. `None`, as for most: the region's services are open.
    fn auth(&self) -> Option<&AuthSpec> {
        None
    }

    /// The CRS of a map whose centre lies at `centre` in this region. The default is the one CRS
    /// of the region ([`RegionInfo::crs`]); a region that spans several zones (Poland) answers by
    /// position. A map stays in this one CRS, also where its area reaches into the next zone.
    fn crs_for(&self, _centre: LatLon) -> Crs {
        self.info().crs
    }

    /// The check frame of the region: the grid of [`Self::boundary`] and of the boxes that ask
    /// about it.
    fn frame(&self) -> Frame {
        Frame::Utm33
    }

    /// The boundary in EPSG:25833, parsed once and valid.
    fn boundary(&self) -> &MultiPolygon<f64>;

    /// The boundary (EPSG:25833) of the OSM extract `index` of [`RegionInfo::osm`], for a region
    /// with several extracts: a map reads those whose boundary lies near it. `None`: the extract
    /// has no boundary of its own and is always read.
    fn extract_boundary(&self, _index: usize) -> Option<&MultiPolygon<f64>> {
        None
    }

    /// Warning for selecting the nearest extract because none meets the usual margin.
    fn osm_extract_fallback_note(&self, label: &str) -> Note {
        crate::note!("warning-osm-extract-nearest", extract = label)
    }

    /// The ALKIS service of the region: buildings and land use as features in the LGB schema.
    /// `None`: the region has no ALKIS data to offer.
    fn alkis(&self) -> Option<&dyn AlkisSource>;

    /// The NAS services of the region: its full ALKIS, for the structures ALKIS vereinfacht
    /// leaves out, and its landscape model (ADR 0135); a state may serve both. Empty: the region
    /// has none.
    fn nas_services(&self) -> &[NasService] {
        &[]
    }

    /// The tree cadastres of cities in the region.
    fn tree_datasets(&self) -> &[TreeDataset] {
        &[]
    }

    /// The sets of extra layers the adapter fetches with code of its own; empty for most.
    fn extras(&self) -> &[Box<dyn ExtraSet>] {
        &[]
    }

    /// The services of the region that give findings for the permit notes (ADR 0120); empty
    /// for most. The engine asks them only for permit notes of a map area that touches the
    /// region, behind [`Self::policy`].
    fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
        &[]
    }

    /// What register the code of an administrative unit of the permit notes belongs to; by
    /// default the code stands alone.
    fn admin_code_label(&self, _level: AdminUnitLevel) -> AdminCodeLabel {
        AdminCodeLabel::after("")
    }

    /// How the permit notes advise for a map area of the region without the German national
    /// sources (ADR 0341); `None`, as for most: the region writes no hints of its own.
    fn hint_rules(&self) -> Option<HintRules> {
        None
    }

    /// The id of the warning for a map area on the ground of the region whose project has no
    /// building stored, a text of the catalog of this crate. `None`, as for most: the region
    /// has nothing to say then. For a region whose buildings come from a service of their own
    /// and can be missing while the rest arrived.
    fn no_buildings_warning(&self) -> Option<&'static str> {
        None
    }

    /// Whether the buildings of the region come from OpenStreetMap: it has no register of them
    /// (or the adapter does not read it yet). A fetch then keeps the `building` ways and
    /// relations of the OSM extract and stores them as the buildings of the project, and asks
    /// no ALKIS service for buildings. `false`, as for most.
    fn buildings_from_osm(&self) -> bool {
        false
    }

    /// [`Self::buildings_from_osm`] for the map of `area`: a region whose services give the
    /// buildings of a part of the country only answers `false` where they do and `true`
    /// elsewhere. `area.bbox` is the map area in the CRS of the map, the same box the rasters and
    /// the service of the buildings are asked for; the box in EPSG:25833 is wider wherever the
    /// two grids are turned against each other, so a region decides from `area.bbox`. The
    /// default is the answer for the whole region.
    fn buildings_from_osm_in(&self, _area: &FetchArea) -> bool {
        self.buildings_from_osm()
    }

    /// Whether a fetch that finds the service of the buildings of this region down (no answer, a
    /// server error, an answer too large) keeps the `building` ways and relations of the OSM
    /// extract instead and says so in a warning. `false` for most: a missing cadastre is an error.
    /// A region whose buildings come from a service without a cadastre behind it (Austria) says
    /// `true`, so that a map is still possible while the service is down.
    fn buildings_fall_back_to_osm(&self) -> bool {
        false
    }

    /// Whether the source of the buildings carries a restriction on publication. A project of
    /// open sources only takes the buildings of OpenStreetMap then (ADR 0292).
    fn buildings_restricted(&self) -> bool {
        false
    }

    /// [`Self::buildings_restricted`] for the orthophoto, which such a project does without.
    fn orthophoto_restricted(&self) -> bool {
        false
    }

    /// [`Self::buildings_restricted`] for the point clouds, which such a project does without.
    fn point_cloud_restricted(&self) -> bool {
        false
    }

    /// The dataset of an ALKIS object within a region that credits several datasets.
    fn alkis_dataset(&self, _oid: &str) -> Option<&'static str> {
        None
    }

    /// The raster templates the adapter fetches with code of its own; empty for most.
    fn templates(&self) -> &[Box<dyn RasterTemplate>] {
        &[]
    }

    /// The credit lines for what a project holds of this region, in the order they are printed;
    /// empty before anything of it was fetched.
    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine>;

    /// The raster sources of the region. `None`: the region has ALKIS but no rasters, and no
    /// map can have its centre in it.
    fn rasters(&self) -> Option<&dyn RasterBackend>;

    /// The raster downloads of a map of `area` whose rasters come from this region (what, MB,
    /// cached, part, store), in the order they are listed.
    fn estimate(&self, area: &EstimateArea, env: &EstimateEnv<'_>) -> Vec<EstimateItem>;

    /// The classified laser point clouds of the region, for the vegetation classes. `None`: the
    /// region publishes none.
    fn point_cloud(&self) -> Option<&dyn PointCloudBackend> {
        None
    }

    /// The point clouds for a map in `crs`; the engine reads only clouds in the CRS of the map.
    /// A region whose maps lie in more than one zone overrides it (France).
    fn point_cloud_in(&self, crs: Crs) -> Option<&dyn PointCloudBackend> {
        self.point_cloud()
            .filter(|backend| backend.info().epsg == crs.epsg())
    }

    /// The adapter that stands in the place of this built-in one once a folder replaced its
    /// manifest: the code of this adapter around `declared`, the adapter made of the manifest
    /// of the folder (ADR 0317). The loader hands over the adapter it made, which this one
    /// knows by its type. `Err` hands `declared` back: this adapter keeps no code, or
    /// `declared` is not what it is built around, and `declared` alone takes its place.
    fn rebuilt_around(
        &self,
        declared: Box<dyn std::any::Any + Send + Sync>,
    ) -> Result<std::sync::Arc<dyn RegionAdapter>, Box<dyn std::any::Any + Send + Sync>> {
        Err(declared)
    }

    /// The box around the boundary (EPSG:25833). The region functions ask it before the
    /// boundary itself: what lies outside the box cannot touch the region. An adapter that
    /// keeps the box answers faster than this default, which goes through the boundary.
    fn bounds(&self) -> BoundingBox {
        let mut bounds = BoundingBox {
            min_e: f64::INFINITY,
            min_n: f64::INFINITY,
            max_e: f64::NEG_INFINITY,
            max_n: f64::NEG_INFINITY,
        };
        for polygon in &self.boundary().0 {
            for point in polygon.exterior() {
                bounds.min_e = bounds.min_e.min(point.x);
                bounds.min_n = bounds.min_n.min(point.y);
                bounds.max_e = bounds.max_e.max(point.x);
                bounds.max_n = bounds.max_n.max(point.y);
            }
        }
        bounds
    }
}
