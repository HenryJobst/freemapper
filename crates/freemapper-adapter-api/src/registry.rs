// SPDX-License-Identifier: AGPL-3.0-or-later

//! The adapters a program knows, in the order the region functions go through them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::adapter::RegionAdapter;
use crate::permits::PermitSourceFactory;
use crate::rasters::{RasterBackend, RasterConfig};
use crate::records::AdapterId;

/// The list of region adapters. The order decides ties: where two regions both hold a point,
/// the earlier one is its raster region. The registry knows no adapter itself; the program
/// that starts fills it.
#[derive(Default, Clone)]
pub struct Registry {
    adapters: Vec<Arc<dyn RegionAdapter>>,
    /// The raster backends of the adapter crates, by the name a manifest calls them.
    backends: BTreeMap<String, Arc<dyn RasterBackend>>,
    /// The makers of raster backends whose addresses a manifest may state, by the name a
    /// manifest calls them.
    factories: BTreeMap<String, RasterFactory>,
    /// The ids of the adapters built into the program, which an adapter from a folder may
    /// replace (ADR 0188); see [`Registry::mark_builtin`].
    builtin: BTreeSet<String>,
    /// What turns the permit sources a manifest declares into sources.
    permit_factory: Option<Arc<dyn PermitSourceFactory>>,
}

/// Makes a raster backend from what a manifest states in `[orthophoto]`; an error is the
/// message about a value the backend cannot use.
pub type RasterFactory =
    Arc<dyn Fn(&RasterConfig) -> Result<Arc<dyn RasterBackend>, String> + Send + Sync>;

/// A second raster backend with a name the registry holds already.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a raster backend with the name {0} is registered already")]
pub struct DuplicateBackend(pub String);

/// A second adapter with an id the registry holds already.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("an adapter with the id {0} is registered already")]
pub struct DuplicateAdapter(pub AdapterId);

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `adapter` after those already there. An id is taken once: a later adapter cannot
    /// replace an earlier one.
    pub fn add(&mut self, adapter: Arc<dyn RegionAdapter>) -> Result<(), DuplicateAdapter> {
        let id = &adapter.info().id;
        if self.get(id.as_str()).is_some() {
            return Err(DuplicateAdapter(id.clone()));
        }
        self.adapters.push(adapter);
        Ok(())
    }

    /// Notes the adapters now in the registry as the built-in ones: the program calls it once
    /// when it has added them. Only these can be replaced by [`Registry::replace`].
    pub fn mark_builtin(&mut self) {
        self.builtin = self
            .adapters
            .iter()
            .map(|adapter| adapter.info().id.to_string())
            .collect();
    }

    /// Whether `id` is an adapter built into the program that no folder has replaced yet.
    pub fn is_builtin(&self, id: &str) -> bool {
        self.builtin.contains(id)
    }

    /// Puts `adapter` in the place of the built-in adapter with the same id, so that the
    /// order stays as it was, and returns the one it replaced. An id that is not built in
    /// (or was replaced already) is [`DuplicateAdapter`]: a folder replaces a built-in
    /// adapter once and no other.
    pub fn replace(
        &mut self,
        adapter: Arc<dyn RegionAdapter>,
    ) -> Result<Arc<dyn RegionAdapter>, DuplicateAdapter> {
        let id = adapter.info().id.clone();
        if !self.builtin.remove(id.as_str()) {
            return Err(DuplicateAdapter(id));
        }
        let place = self
            .adapters
            .iter()
            .position(|other| other.info().id == id)
            .expect("a built-in id has its adapter");
        Ok(std::mem::replace(&mut self.adapters[place], adapter))
    }

    /// Makes the raster backend `backend` known as `name`: the code of an adapter crate that
    /// a manifest names in a raster table (`backend = "<name>"`). A name is taken once.
    pub fn add_backend(
        &mut self,
        name: &str,
        backend: Arc<dyn RasterBackend>,
    ) -> Result<(), DuplicateBackend> {
        if self.backends.contains_key(name) || self.factories.contains_key(name) {
            return Err(DuplicateBackend(name.to_string()));
        }
        self.backends.insert(name.to_string(), backend);
        Ok(())
    }

    /// Makes `factory` the maker of the raster backend `name`: the code of an adapter crate
    /// whose addresses a manifest states (`[orthophoto]` with `url`, `layer`, `max_px`). A name
    /// is taken once, also across [`Registry::add_backend`].
    pub fn add_raster_factory(
        &mut self,
        name: &str,
        factory: RasterFactory,
    ) -> Result<(), DuplicateBackend> {
        if self.backends.contains_key(name) || self.factories.contains_key(name) {
            return Err(DuplicateBackend(name.to_string()));
        }
        self.factories.insert(name.to_string(), factory);
        Ok(())
    }

    /// The raster backend `name` for the addresses in `config`. `None` when the registry has no
    /// backend of that name; a backend that is no factory answers every `config` with the
    /// backend itself.
    pub fn build_backend(
        &self,
        name: &str,
        config: &RasterConfig,
    ) -> Option<Result<Arc<dyn RasterBackend>, String>> {
        match self.factories.get(name) {
            Some(factory) => Some(factory(config)),
            None => self.backends.get(name).cloned().map(Ok),
        }
    }

    /// Whether the backend `name` takes addresses from a manifest.
    pub fn takes_addresses(&self, name: &str) -> bool {
        self.factories.contains_key(name)
    }

    /// Makes `factory` the maker of the permit sources that manifests declare. A second one
    /// replaces the first.
    pub fn set_permit_factory(&mut self, factory: Arc<dyn PermitSourceFactory>) {
        self.permit_factory = Some(factory);
    }

    /// The maker of declared permit sources, if the program has one.
    pub fn permit_factory(&self) -> Option<Arc<dyn PermitSourceFactory>> {
        self.permit_factory.clone()
    }

    /// The raster backend with this name, with the addresses of the built-in manifest where it
    /// takes addresses.
    pub fn backend(&self, name: &str) -> Option<Arc<dyn RasterBackend>> {
        self.build_backend(name, &RasterConfig::default())?.ok()
    }

    /// The names of the raster backends, sorted.
    pub fn backend_names(&self) -> impl Iterator<Item = &str> {
        let names: BTreeSet<&str> = self
            .backends
            .keys()
            .chain(self.factories.keys())
            .map(String::as_str)
            .collect();
        names.into_iter()
    }

    /// The adapters in their order.
    pub fn adapters(&self) -> impl Iterator<Item = &dyn RegionAdapter> {
        self.adapters.iter().map(|adapter| adapter.as_ref())
    }

    /// The adapter with this id.
    pub fn get(&self, id: &str) -> Option<&dyn RegionAdapter> {
        self.adapters()
            .find(|adapter| adapter.info().id.as_str() == id)
    }

    pub fn len(&self) -> usize {
        self.adapters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.adapters.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use crate::geometry::RegionBox;
    /// A factory that answers every config with `message`: enough to see how the registry
    /// asks it.
    fn failing(message: &'static str) -> RasterFactory {
        Arc::new(move |_| Err(message.to_string()))
    }

    /// A backend that fetches nothing, for the registry to hold.
    struct Stub(crate::rasters::ProviderInfo);

    impl RasterBackend for Stub {
        fn provider(&self) -> &crate::rasters::ProviderInfo {
            &self.0
        }

        fn fetch(
            &self,
            _env: &mut crate::env::AdapterEnv<'_>,
            _project: &mut dyn crate::project::RasterProject,
            _bbox: &freemapper_georef::crs::BoundingBox,
        ) -> Result<(), crate::error::AdapterError> {
            Ok(())
        }
    }

    fn stub(id: &'static str) -> Arc<dyn RasterBackend> {
        Arc::new(Stub(crate::rasters::ProviderInfo {
            id: AdapterId::built_in(id),
            cache_dir: None,
            terrain_source: String::new(),
            kind: crate::rasters::RasterKind::PerArea,
        }))
    }

    #[test]
    fn a_factory_that_builds_gives_its_backend_by_name_and_by_config() {
        let mut registry = Registry::new();
        registry
            .add_raster_factory("zeta", Arc::new(|_| Ok(stub("made"))))
            .unwrap();
        registry.add_backend("plain", stub("plain")).unwrap();
        assert_eq!(
            registry.backend("zeta").unwrap().provider().id.as_str(),
            "made"
        );
        assert_eq!(
            registry
                .build_backend("zeta", &RasterConfig::default())
                .unwrap()
                .ok()
                .unwrap()
                .provider()
                .id
                .as_str(),
            "made"
        );
        // A backend without a factory answers every config with itself.
        let config = RasterConfig {
            max_px: Some(300),
            ..RasterConfig::default()
        };
        assert_eq!(
            registry
                .build_backend("plain", &config)
                .unwrap()
                .ok()
                .unwrap()
                .provider()
                .id
                .as_str(),
            "plain"
        );
        assert!(!registry.takes_addresses("plain"));
        // A name is taken once, whichever way it came in.
        assert_eq!(
            registry.add_raster_factory("plain", Arc::new(|_| Ok(stub("x")))),
            Err(DuplicateBackend("plain".to_string()))
        );
        assert_eq!(
            registry.add_backend("zeta", stub("again")),
            Err(DuplicateBackend("zeta".to_string()))
        );
    }

    #[test]
    fn a_factory_is_asked_with_the_config_and_its_error_comes_back() {
        let mut registry = Registry::new();
        registry.add_raster_factory("zeta", failing("no")).unwrap();
        assert!(registry.takes_addresses("zeta"));
        assert!(!registry.takes_addresses("other"));
        let config = RasterConfig::default();
        assert_eq!(
            registry
                .build_backend("zeta", &config)
                .map(|built| built.err()),
            Some(Some("no".to_string()))
        );
        assert!(registry.build_backend("other", &config).is_none());
        // A backend that cannot be built is no backend.
        assert!(registry.backend("zeta").is_none());
    }

    #[test]
    fn a_factory_name_is_taken_once() {
        let mut registry = Registry::new();
        registry.add_raster_factory("zeta", failing("a")).unwrap();
        assert_eq!(
            registry.add_raster_factory("zeta", failing("b")),
            Err(DuplicateBackend("zeta".to_string()))
        );
    }

    #[test]
    fn the_names_of_factories_are_listed_sorted() {
        let mut registry = Registry::new();
        for name in ["zeta", "alpha", "mid"] {
            registry.add_raster_factory(name, failing("x")).unwrap();
        }
        assert_eq!(
            registry.backend_names().collect::<Vec<_>>(),
            ["alpha", "mid", "zeta"]
        );
    }

    use geo_types::MultiPolygon;

    use super::*;
    use crate::info::{Names, RegionInfo};

    struct Plain(RegionInfo, MultiPolygon<f64>);

    /// [`Plain`] with point clouds in UTM 33.
    struct Flown(Plain, Clouds);

    struct Clouds(crate::pointcloud::PointCloudInfo);

    impl crate::pointcloud::PointCloudBackend for Clouds {
        fn info(&self) -> &crate::pointcloud::PointCloudInfo {
            &self.0
        }

        fn fetch(
            &self,
            _env: &mut crate::env::AdapterEnv<'_>,
            _bbox: &freemapper_georef::crs::BoundingBox,
        ) -> Result<Vec<crate::pointcloud::PointCloudTile>, crate::error::AdapterError> {
            Ok(Vec::new())
        }

        fn cached(
            &self,
            _cache: &crate::cache::CacheDir,
            _record: &crate::pointcloud::PointCloudRecord,
        ) -> Option<std::path::PathBuf> {
            None
        }

        fn estimate(
            &self,
            _area: &crate::estimate::EstimateArea,
            _env: &crate::estimate::EstimateEnv<'_>,
        ) -> Vec<crate::records::EstimateItem> {
            Vec::new()
        }
    }

    impl RegionAdapter for Flown {
        fn info(&self) -> &RegionInfo {
            self.0.info()
        }

        fn boundary(&self) -> &MultiPolygon<f64> {
            self.0.boundary()
        }

        fn alkis(&self) -> Option<&dyn crate::alkis::AlkisSource> {
            None
        }

        fn rasters(&self) -> Option<&dyn crate::rasters::RasterBackend> {
            None
        }

        fn attribution(
            &self,
            _used: &crate::credit::UsedSources<'_>,
        ) -> Vec<crate::credit::CreditLine> {
            Vec::new()
        }

        fn estimate(
            &self,
            _area: &crate::estimate::EstimateArea,
            _env: &crate::estimate::EstimateEnv<'_>,
        ) -> Vec<crate::records::EstimateItem> {
            Vec::new()
        }

        fn point_cloud(&self) -> Option<&dyn crate::pointcloud::PointCloudBackend> {
            Some(&self.1)
        }
    }

    #[test]
    fn an_adapter_gives_its_point_clouds_to_maps_in_their_crs_only() {
        use freemapper_georef::crs::Crs;
        let info = plain("flown").info().clone();
        let flown = Flown(
            Plain(info, MultiPolygon::new(Vec::new())),
            Clouds(crate::pointcloud::PointCloudInfo {
                id: AdapterId::built_in("flown"),
                cache_dir: "flown".into(),
                source: "flown".into(),
                epsg: Crs::Utm33.epsg(),
                grid_km: 1,
                left_out: Vec::new(),
            }),
        );
        assert!(flown.point_cloud_in(Crs::Utm33).is_some());
        assert!(flown.point_cloud_in(Crs::Utm32).is_none());
        assert!(plain("anywhere").point_cloud_in(Crs::Utm33).is_none());
    }

    impl RegionAdapter for Plain {
        fn info(&self) -> &RegionInfo {
            &self.0
        }

        fn boundary(&self) -> &MultiPolygon<f64> {
            &self.1
        }

        fn alkis(&self) -> Option<&dyn crate::alkis::AlkisSource> {
            None
        }

        fn rasters(&self) -> Option<&dyn crate::rasters::RasterBackend> {
            None
        }

        fn attribution(
            &self,
            _used: &crate::credit::UsedSources<'_>,
        ) -> Vec<crate::credit::CreditLine> {
            Vec::new()
        }

        fn estimate(
            &self,
            _area: &crate::estimate::EstimateArea,
            _env: &crate::estimate::EstimateEnv<'_>,
        ) -> Vec<crate::records::EstimateItem> {
            Vec::new()
        }
    }

    #[test]
    fn an_adapter_takes_its_buildings_from_its_register_unless_it_says_otherwise() {
        assert!(!plain("anywhere").buildings_from_osm());
        assert_eq!(plain("anywhere").alkis_dataset("DEXX_BU_1"), None);
        // A region that says nothing more answers the same for every area.
        let anywhere = freemapper_georef::crs::BoundingBox {
            min_e: 0.0,
            min_n: 0.0,
            max_e: 1.0,
            max_n: 1.0,
        };
        let area = crate::alkis::FetchArea::new(
            RegionBox::utm33(anywhere),
            freemapper_georef::crs::Crs::Utm33,
        );
        assert!(!plain("anywhere").buildings_from_osm_in(&area));
    }

    /// A missing service of buildings is an error unless the adapter says otherwise (ADR 0228).
    #[test]
    fn an_adapter_keeps_a_missing_service_of_buildings_an_error_unless_it_says_otherwise() {
        assert!(!plain("anywhere").buildings_fall_back_to_osm());
    }

    #[test]
    fn an_adapter_has_no_restricted_source_unless_it_says_otherwise() {
        assert!(!plain("anywhere").buildings_restricted());
        assert!(!plain("anywhere").point_cloud_restricted());
        assert!(!plain("anywhere").orthophoto_restricted());
    }

    fn plain(id: &'static str) -> Arc<dyn RegionAdapter> {
        Arc::new(Plain(
            RegionInfo {
                id: AdapterId::built_in(id),
                provider: AdapterId::built_in("provider"),
                names: Names {
                    en: id.to_string(),
                    de: id.to_string(),
                    pl: None,
                    cs: None,
                    fr: None,
                    it: None,
                },
                crs: freemapper_georef::crs::Crs::Utm33,
                country: crate::info::Country::De,
                cadastre_label: "ALKIS",
                coverage: crate::info::Coverage::Full,
                object_id_prefix: None,
                osm: Vec::new(),
                credit_short: None,
                preview: None,
            },
            MultiPolygon(Vec::new()),
        ))
    }

    #[test]
    fn the_registry_keeps_the_order_and_finds_by_id() {
        let mut registry = Registry::new();
        assert!(registry.is_empty());
        registry.add(plain("beta")).unwrap();
        registry.add(plain("alpha")).unwrap();
        let ids: Vec<&str> = registry.adapters().map(|a| a.info().id.as_str()).collect();
        assert_eq!(ids, ["beta", "alpha"]);
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.get("alpha").unwrap().info().names.en, "alpha");
        assert!(registry.get("gamma").is_none());
    }

    #[test]
    fn an_id_is_taken_once() {
        let mut registry = Registry::new();
        registry.add(plain("beta")).unwrap();
        let refused = registry.add(plain("beta")).unwrap_err();
        assert_eq!(refused.0.as_str(), "beta");
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn a_built_in_adapter_is_replaced_once_in_its_place() {
        let mut registry = Registry::new();
        registry.add(plain("beta")).unwrap();
        registry.add(plain("alpha")).unwrap();
        registry.mark_builtin();
        registry.add(plain("gamma")).unwrap();
        assert!(registry.is_builtin("beta") && !registry.is_builtin("gamma"));

        let before = registry.replace(plain("beta")).unwrap();
        assert_eq!(before.info().id.as_str(), "beta");
        let ids: Vec<&str> = registry.adapters().map(|a| a.info().id.as_str()).collect();
        assert_eq!(ids, ["beta", "alpha", "gamma"]);
        // Once replaced it is no built-in any more, and an adapter that was added later never was.
        assert!(!registry.is_builtin("beta"));
        assert_eq!(
            registry.replace(plain("beta")).err().unwrap().0.as_str(),
            "beta"
        );
        assert!(registry.replace(plain("gamma")).is_err());
        assert!(registry.replace(plain("unknown")).is_err());
    }

    struct NoFactory;

    impl crate::permits::PermitSourceFactory for NoFactory {
        fn wfs(
            &self,
            _declared: &crate::permits::DeclaredWfs,
        ) -> Box<dyn crate::permits::PermitSource> {
            unreachable!("the registry only hands the factory on")
        }
    }

    #[test]
    fn the_permit_factory_is_kept_and_a_second_one_replaces_it() {
        let mut registry = Registry::new();
        assert!(registry.permit_factory().is_none());
        let first: Arc<dyn crate::permits::PermitSourceFactory> = Arc::new(NoFactory);
        registry.set_permit_factory(first.clone());
        assert!(Arc::ptr_eq(&registry.permit_factory().unwrap(), &first));
        let second: Arc<dyn crate::permits::PermitSourceFactory> = Arc::new(NoFactory);
        registry.set_permit_factory(second.clone());
        assert!(Arc::ptr_eq(&registry.permit_factory().unwrap(), &second));
    }
}
