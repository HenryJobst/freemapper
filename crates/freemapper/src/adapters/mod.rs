// SPDX-License-Identifier: AGPL-3.0-or-later

//! The region adapters built into freemapper and the registry the engine asks (ADR 0082).
//!
//! The registry is a type of `freemapper-adapter-api` and knows no adapter. This module fills it
//! with the built-in states, so the library and its tests work without the command line; the
//! command line may install another registry once, before the first use.

use std::sync::OnceLock;

pub use freemapper_adapter_api::adapter::RegionAdapter;
pub use freemapper_adapter_api::info::Names;
pub use freemapper_adapter_api::registry::Registry;

/// The adapters built into the program: the German states of `freemapper-adapters-de` with
/// their raster backends, in the order the region functions always went through them.
pub fn builtin() -> Registry {
    builtin_with_hosts(&ExtraHosts::new())
}

/// The hosts a person allowed for built-in adapters besides those of their manifests, by the
/// id of the adapter (ADR 0110).
pub type ExtraHosts = std::collections::BTreeMap<String, Vec<String>>;

/// [`builtin`] with the hosts of `extra` allowed for the adapters it names. A host that is no
/// DNS name as a manifest's hosts are is left out; the check of the address a connection goes
/// to holds for these hosts as for all.
pub fn builtin_with_hosts(extra: &ExtraHosts) -> Registry {
    let mut registry = Registry::new();
    freemapper_adapters_de::states::register_with_hosts(&mut registry, extra)
        .expect("the built-in states have distinct ids and backends");
    freemapper_adapters_pl::register_with_hosts(&mut registry, extra)
        .expect("Poland has an id of its own");
    freemapper_adapters_cz::register_with_hosts(&mut registry, extra)
        .expect("Czechia has an id of its own");
    freemapper_adapters_se::register_with_hosts(&mut registry, extra)
        .expect("Sweden has an id and a backend of its own");
    freemapper_adapters_ch::register_with_hosts(&mut registry, extra)
        .expect("Switzerland has an id of its own");
    freemapper_adapters_at::register_with_hosts(&mut registry, extra)
        .expect("Austria has an id of its own");
    freemapper_adapters_gb::register(&mut registry, extra)
        .expect("Great Britain has an id of its own");
    freemapper_adapters_fr::register_with_hosts(&mut registry, extra)
        .expect("France has an id of its own");
    freemapper_adapters_es::register_with_hosts(&mut registry, extra)
        .expect("Spain has an id of its own");
    freemapper_adapters_ni::register(&mut registry, extra)
        .expect("Northern Ireland has an id of its own");
    freemapper_adapters_pt::register_with_hosts(&mut registry, extra)
        .expect("Portugal has an id of its own");
    freemapper_adapters_nl::register_with_hosts(&mut registry, extra)
        .expect("the Netherlands has an id of its own");
    freemapper_adapters_be::register_with_hosts(&mut registry, extra)
        .expect("Belgium has an id of its own");
    freemapper_adapters_dk::register_with_hosts(&mut registry, extra)
        .expect("Denmark has an id of its own");
    freemapper_adapters_no::register_with_hosts(&mut registry, extra)
        .expect("Norway has an id of its own");
    freemapper_adapters_fi::register_with_hosts(&mut registry, extra)
        .expect("Finland has an id of its own");
    freemapper_adapters_it::register_with_hosts(&mut registry, extra)
        .expect("the regions of Italy have ids of their own");
    freemapper_adapters_ee::register_with_hosts(&mut registry, extra)
        .expect("Estonia has an id of its own");
    // What an adapter from a folder may replace (ADR 0188).
    registry.mark_builtin();
    registry
}

/// The files of the adapter folder for the built-in adapter `id`, as `(name, text)`: what
/// `adapters export` writes. `None` when the adapter is not declared by a manifest of the
/// program (an adapter that code declares).
pub fn export_files(id: &str) -> Option<Vec<(String, std::borrow::Cow<'static, str>)>> {
    freemapper_adapters_de::states::export_files(id)
}

/// The manifest text of the built-in adapter `id` as the program shipped it, whatever a list of
/// corrections changed (issue #273, stage 4). `None` for an adapter that code declares.
pub fn shipped_manifest(id: &str) -> Option<&'static str> {
    freemapper_adapters_de::states::State::ALL
        .into_iter()
        .find(|state| state.id() == id)
        .map(freemapper_adapters_de::states::shipped_manifest_text)
}

/// Puts corrected manifests (by adapter id) in the place of the built-in ones for the rest of the
/// process; `false` when corrections were set before. Call it before anything asks the registry.
pub fn set_corrected_manifests(texts: std::collections::BTreeMap<String, String>) -> bool {
    freemapper_adapters_de::states::set_corrected_manifests(texts)
}

/// A registry with the raster backends of the program and no adapter: what the manifest of an
/// adapter that is checked on its own may name.
pub fn backends() -> Registry {
    let mut registry = Registry::new();
    freemapper_adapters_de::states::register_backends(&mut registry)
        .expect("the built-in backends have distinct names");
    registry
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

/// The registry of this process: the one installed, else the built-in states.
pub fn registry() -> &'static Registry {
    REGISTRY.get_or_init(builtin)
}

/// Makes `registry` the registry of this process. It works once and only before the first
/// use; afterwards the registry given comes back.
pub fn install_registry(registry: Registry) -> Result<(), Registry> {
    REGISTRY.set(registry)
}

/// What `work` comes to when it asks for `adapter`: through `fetcher`, behind the policy of
/// the adapter ([`RegionAdapter::policy`]) when it has one. For everything the engine fetches
/// for one adapter: no adapter puts its own fetcher behind its policy (ADR 0322).
pub(crate) fn asking<T>(
    adapter: &dyn RegionAdapter,
    fetcher: &dyn crate::fetch::Fetcher,
    work: impl FnOnce(&dyn crate::fetch::Fetcher) -> T,
) -> T {
    match adapter.policy() {
        Some(policy) => work(&freemapper_adapter_api::policy::PolicyFetcher::new(
            fetcher, policy,
        )),
        None => work(fetcher),
    }
}

/// [`asking`] for a fetch that takes its surroundings: `work` gets `env` with its fetcher behind
/// the policy of `adapter`. For the rasters and the cadastre of an adapter.
pub(crate) fn asking_in<T>(
    adapter: &dyn RegionAdapter,
    env: &mut freemapper_adapter_api::env::AdapterEnv<'_>,
    work: impl FnOnce(&mut freemapper_adapter_api::env::AdapterEnv<'_>) -> T,
) -> T {
    let fetcher = env.fetcher;
    asking(adapter, fetcher, |fetcher| {
        work(&mut env.with_fetcher(fetcher))
    })
}

/// Fetches the rasters of `bbox` for `project` from the backend of `adapter`
/// ([`freemapper_adapter_api::rasters::RasterBackend::fetch`]). `None`: the adapter has no
/// rasters.
pub(crate) fn fetch_rasters(
    adapter: &dyn RegionAdapter,
    env: &mut freemapper_adapter_api::env::AdapterEnv<'_>,
    project: &mut dyn freemapper_adapter_api::project::RasterProject,
    bbox: &freemapper_georef::crs::BoundingBox,
) -> Option<Result<(), freemapper_adapter_api::error::AdapterError>> {
    let backend = adapter.rasters()?;
    Some(asking_in(adapter, env, |env| {
        backend.fetch(env, project, bbox)
    }))
}

/// The raster files of `adapter` a person downloads by hand for a map of `bbox`
/// ([`freemapper_adapter_api::rasters::RasterBackend::manual_downloads`]); none for an adapter
/// without rasters.
pub(crate) fn manual_downloads(
    adapter: &dyn RegionAdapter,
    fetcher: &dyn crate::fetch::Fetcher,
    cache: &freemapper_adapter_api::cache::CacheDir,
    bbox: &freemapper_georef::crs::BoundingBox,
    crs: freemapper_georef::crs::Crs,
) -> Result<Vec<freemapper_adapter_api::rasters::ManualRasterFile>, crate::fetch::FetchError> {
    let Some(backend) = adapter.rasters() else {
        return Ok(Vec::new());
    };
    asking(adapter, fetcher, |fetcher| {
        backend.manual_downloads(fetcher, cache, bbox, crs)
    })
}

/// The names of the regions of the registry in its order, German with `german`, else English:
/// the list of what freemapper supports, for messages.
pub fn region_names(lang: &str) -> Vec<&'static str> {
    names_of(lang, |_| true)
}

/// [`region_names`] of the regions that have official geodata of their own (rasters, with or
/// without a cadastre), not those that have OSM only: for a sentence that says whose official
/// geodata freemapper uses.
pub fn region_names_with_geodata(lang: &str) -> Vec<&'static str> {
    names_of(lang, |info| {
        info.coverage != freemapper_adapter_api::info::Coverage::OsmOnly
    })
}

fn names_of(
    lang: &str,
    keep: impl Fn(&freemapper_adapter_api::info::RegionInfo) -> bool,
) -> Vec<&'static str> {
    registry()
        .adapters()
        .filter(|adapter| keep(adapter.info()))
        .map(|adapter| adapter.info().names.in_lang(lang))
        .collect()
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::sync::Arc;

    use freemapper_adapter_api::extras::{ExtraSet, NasService, RasterTemplate, TreeDataset};
    use freemapper_adapter_api::info::{Names, RegionInfo};
    use freemapper_adapter_api::permits::PermitSource;
    use freemapper_adapter_api::policy::UrlPolicy;
    use freemapper_adapter_api::records::AdapterId;

    use super::*;

    /// The id of the region of [`square`].
    pub(crate) const SQUARE: AdapterId = AdapterId::built_in("square");
    /// The id of the second region of [`square_and_far`].
    pub(crate) const FAR: AdapterId = AdapterId::built_in("far");

    /// A square region with a NAS service and the hosts its requests are held to, as an
    /// adapter from a folder has them.
    struct Square {
        info: RegionInfo,
        boundary: geo_types::MultiPolygon<f64>,
        nas: Option<NasService>,
        policy: Option<UrlPolicy>,
        trees: Vec<TreeDataset>,
        extras: Vec<Box<dyn ExtraSet>>,
        templates: Vec<Box<dyn RasterTemplate>>,
        permits: Vec<Box<dyn PermitSource>>,
    }

    impl RegionAdapter for Square {
        fn info(&self) -> &RegionInfo {
            &self.info
        }

        fn policy(&self) -> Option<&UrlPolicy> {
            self.policy.as_ref()
        }

        fn boundary(&self) -> &geo_types::MultiPolygon<f64> {
            &self.boundary
        }

        fn alkis(&self) -> Option<&dyn freemapper_adapter_api::alkis::AlkisSource> {
            None
        }

        fn nas_services(&self) -> &[NasService] {
            self.nas.as_slice()
        }

        fn tree_datasets(&self) -> &[TreeDataset] {
            &self.trees
        }

        fn extras(&self) -> &[Box<dyn ExtraSet>] {
            &self.extras
        }

        fn templates(&self) -> &[Box<dyn RasterTemplate>] {
            &self.templates
        }

        fn permit_sources(&self) -> &[Box<dyn PermitSource>] {
            &self.permits
        }

        fn rasters(&self) -> Option<&dyn freemapper_adapter_api::rasters::RasterBackend> {
            None
        }

        fn attribution(
            &self,
            _used: &freemapper_adapter_api::credit::UsedSources<'_>,
        ) -> Vec<freemapper_adapter_api::credit::CreditLine> {
            Vec::new()
        }

        fn estimate(
            &self,
            _area: &freemapper_adapter_api::estimate::EstimateArea,
            _env: &freemapper_adapter_api::estimate::EstimateEnv<'_>,
        ) -> Vec<freemapper_adapter_api::records::EstimateItem> {
            Vec::new()
        }
    }

    /// A registry with the one region [`SQUARE`], E and N from 0 to 10 km (EPSG:25833), with
    /// the NAS service `nas`. `hosts`: the hosts its requests are held to, as for an adapter
    /// from a folder; `None`: it asks as a built-in adapter does.
    pub(crate) fn square(nas: Option<NasService>, hosts: Option<&[&str]>) -> Registry {
        square_with(nas, hosts, Vec::new())
    }

    /// [`square`] with the sets of extra layers `extras`.
    pub(crate) fn square_with(
        nas: Option<NasService>,
        hosts: Option<&[&str]>,
        extras: Vec<Box<dyn ExtraSet>>,
    ) -> Registry {
        square_of(nas, hosts, extras, Vec::new())
    }

    /// [`square`] with the raster templates `templates`.
    pub(crate) fn square_with_templates(
        hosts: Option<&[&str]>,
        templates: Vec<Box<dyn RasterTemplate>>,
    ) -> Registry {
        square_of(None, hosts, Vec::new(), templates)
    }

    /// A registry of two regions: [`SQUARE`] with the tree cadastres `trees`, held to `hosts`,
    /// and [`FAR`], E from 20 to 30 km, held to `far_hosts`.
    pub(crate) fn square_and_far(
        trees: Vec<TreeDataset>,
        hosts: &[&str],
        far_hosts: &[&str],
    ) -> Registry {
        let mut registry = Registry::new();
        registry
            .add(Arc::new(Square {
                trees,
                ..region(SQUARE, 0.0, Some(hosts))
            }))
            .unwrap();
        registry
            .add(Arc::new(region(FAR, 20_000.0, Some(far_hosts))))
            .unwrap();
        registry
    }

    fn square_of(
        nas: Option<NasService>,
        hosts: Option<&[&str]>,
        extras: Vec<Box<dyn ExtraSet>>,
        templates: Vec<Box<dyn RasterTemplate>>,
    ) -> Registry {
        let mut registry = Registry::new();
        registry
            .add(Arc::new(Square {
                nas,
                extras,
                templates,
                ..region(SQUARE, 0.0, hosts)
            }))
            .unwrap();
        registry
    }

    /// The region `id`, a square of 10 km from E `min_e` and N 0 (EPSG:25833), held to `hosts`,
    /// with no service.
    fn region(id: AdapterId, min_e: f64, hosts: Option<&[&str]>) -> Square {
        Square {
            info: RegionInfo {
                id: id.clone(),
                provider: id,
                names: Names::new("Square").with("de", "Quadrat"),
                crs: crate::crs::Crs::Utm33,
                country: freemapper_adapter_api::info::Country::De,
                cadastre_label: "ALKIS",
                coverage: freemapper_adapter_api::info::Coverage::Full,
                object_id_prefix: None,
                osm: Vec::new(),
                credit_short: None,
                preview: None,
            },
            boundary: geo_types::MultiPolygon(vec![
                geo_types::Rect::new(
                    geo_types::coord! { x: min_e, y: 0.0 },
                    geo_types::coord! { x: min_e + 10_000.0, y: 10_000.0 },
                )
                .to_polygon(),
            ]),
            nas: None,
            policy: hosts.map(|hosts| UrlPolicy::new(hosts.iter().copied()).unwrap()),
            trees: Vec::new(),
            extras: Vec::new(),
            templates: Vec::new(),
            permits: Vec::new(),
        }
    }

    /// A registry with the one region [`SQUARE`] around Potsdam and Berlin (E 300 to 420 km,
    /// N 5750 to 5880 km, EPSG:25833), held to `hosts`, with the permit sources `permits`.
    pub(crate) fn square_with_permits(
        hosts: &[&str],
        permits: Vec<Box<dyn PermitSource>>,
    ) -> Registry {
        let mut square = region(SQUARE, 0.0, Some(hosts));
        square.boundary = geo_types::MultiPolygon(vec![
            geo_types::Rect::new(
                geo_types::coord! { x: 300_000.0, y: 5_750_000.0 },
                geo_types::coord! { x: 420_000.0, y: 5_880_000.0 },
            )
            .to_polygon(),
        ]);
        square.permits = permits;
        let mut registry = Registry::new();
        registry.add(Arc::new(square)).unwrap();
        registry
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper_adapter_api::geometry::RegionBox;

    /// The shipped text of a state is its own, found by its id; an adapter that code declares or
    /// an id nobody has has none.
    #[test]
    fn the_shipped_manifest_of_a_state_is_found_by_its_id() {
        use freemapper_adapters_de::states::{State, shipped_manifest_text};
        for state in State::ALL {
            assert_eq!(
                shipped_manifest(state.id()),
                Some(shipped_manifest_text(state)),
                "{}",
                state.id()
            );
        }
        assert_eq!(shipped_manifest("no-such-adapter"), None);
    }

    /// The official geodata list includes the Great Britain terrain preview.
    #[test]
    fn region_names_with_geodata_name_the_regions_with_rasters() {
        for lang in ["de", "en", "pl", "cs", "fr", "it"] {
            let all = region_names(lang);
            let geodata = region_names_with_geodata(lang);
            let czech = match lang {
                "de" => "Tschechien",
                "pl" => "Czechy",
                "cs" => "Česko",
                _ => "Czechia",
            };
            assert_eq!(geodata, all, "{lang}");
            assert!(geodata.contains(&czech), "{lang}");
            assert!(geodata.contains(&"Brandenburg"));
            let polish = match lang {
                "de" => "Polen",
                "pl" => "Polska",
                "cs" => "Polsko",
                _ => "Poland",
            };
            assert!(geodata.contains(&polish), "{lang}");
            let swiss = match lang {
                "de" => "Schweiz",
                "pl" => "Szwajcaria",
                "cs" => "Švýcarsko",
                "fr" => "Suisse",
                "it" => "Svizzera",
                _ => "Switzerland",
            };
            assert!(geodata.contains(&swiss), "{lang}");
            let austrian = match lang {
                "de" => "Österreich",
                "cs" => "Rakousko",
                "fr" => "Autriche",
                _ => "Austria",
            };
            assert!(geodata.contains(&austrian), "{lang}");
            let french = match lang {
                "de" => "Frankreich",
                "pl" => "Francja",
                "cs" => "Francie",
                "it" => "Francia",
                _ => "France",
            };
            assert!(geodata.contains(&french), "{lang}");
            let spanish = match lang {
                "de" => "Spanien",
                "pl" => "Hiszpania",
                "cs" => "Španělsko",
                "fr" => "Espagne",
                "it" => "Spagna",
                _ => "Spain",
            };
            assert!(geodata.contains(&spanish), "{lang}");
            let portuguese = match lang {
                "pl" => "Portugalia",
                "cs" => "Portugalsko",
                "it" => "Portogallo",
                _ => "Portugal",
            };
            assert!(geodata.contains(&portuguese), "{lang}");
        }
    }
    #[allow(unused_imports)]
    use crate::sources::region::ids::{IdFacts as _, regions};

    /// The full ALKIS of LGB and the tree cadastre of Potsdam belong to Brandenburg, the full
    /// ALKIS of Bremen to Bremen, the landscape models to Bavaria, Saxony-Anhalt and
    /// Schleswig-Holstein, both to Hesse, the forest road network to the Saarland; the queries over the registry find them for an area there and nowhere else.
    #[test]
    fn brandenburg_names_the_nas_service_and_the_tree_cadastre() {
        use crate::crs::BoundingBox;
        use crate::sources::{alkis_nas, trees};
        for adapter in registry().adapters() {
            let id = adapter.info().id.as_str();
            let brandenburg = id == "brandenburg";
            assert_eq!(
                !adapter.nas_services().is_empty(),
                brandenburg
                    || [
                        "bremen",
                        "bayern",
                        "saxonyanhalt",
                        "hessen",
                        "schleswigholstein",
                        "nordrheinwestfalen",
                        "niedersachsen",
                        "mecklenburgvorpommern",
                        "rheinlandpfalz",
                        "saarland",
                    ]
                    .contains(&id),
                "{}",
                adapter.info().id
            );
            assert_eq!(
                adapter.tree_datasets().len(),
                match id {
                    "brandenburg" => 2,
                    "hamburg" | "saxony" | "hessen" => 1,
                    "nordrheinwestfalen" => 2,
                    "schleswigholstein" => 3,
                    _ => 0,
                },
                "{}",
                adapter.info().id
            );
        }
        assert_eq!(
            trees::all_tree_datasets()
                .map(|dataset| dataset.id.as_ref())
                .collect::<Vec<_>>(),
            [
                "potsdam",
                "frankfurt-oder",
                "leipzig",
                "hamburg-strassenbaeume",
                "frankfurt-main",
                "luebeck",
                "kiel",
                "norderstedt",
                "koeln",
                "dortmund"
            ]
        );
        // Sanssouci, Potsdam, and the Zwinger, Dresden (EPSG:25833).
        let sanssouci = BoundingBox {
            min_e: 366_200.0,
            min_n: 5_807_100.0,
            max_e: 367_100.0,
            max_n: 5_807_700.0,
        };
        let zwinger = BoundingBox {
            min_e: 410_800.0,
            min_n: 5_656_300.0,
            max_e: 411_200.0,
            max_n: 5_656_700.0,
        };
        assert_eq!(
            alkis_nas::nas_services_for(&RegionBox::utm33(sanssouci)).len(),
            1
        );
        assert_eq!(
            trees::tree_datasets_for(&RegionBox::utm33(sanssouci)).len(),
            1
        );
        assert!(alkis_nas::nas_services_for(&RegionBox::utm33(zwinger)).is_empty());
        assert!(trees::tree_datasets_for(&RegionBox::utm33(zwinger)).is_empty());
        // The market square of Bremen (EPSG:25833): its own service, asked in zone 32.
        let market = BoundingBox {
            min_e: 85_100.0,
            min_n: 5_898_400.0,
            max_e: 85_600.0,
            max_n: 5_898_900.0,
        };
        let services = alkis_nas::nas_services_for(&RegionBox::utm33(market));
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].name, "GeoBremen ALKIS (NAS)");
        assert_eq!(services[0].crs, crate::crs::Crs::Utm32);
        assert!(trees::tree_datasets_for(&RegionBox::utm33(market)).is_empty());
    }

    /// Each built-in adapter is held to the hosts of its own manifest, not to those of
    /// another state.
    #[test]
    fn every_built_in_adapter_has_the_policy_of_its_manifest() {
        assert!(registry().adapters().all(|a| a.policy().is_some()));
        let hamburg = registry().get("hamburg").unwrap().policy().unwrap();
        assert!(hamburg.check_url("https://geodienste.hamburg.de/x").is_ok());
        assert!(hamburg.check_url("https://isk.geobasis-bb.de/x").is_err());
        assert!(
            hamburg
                .check_url("https://download.geofabrik.de/x")
                .is_err()
        );
    }

    /// The lines of `source` that name a region or reach into the adapter crate: the id of an
    /// adapter of `ids` as a text; a constant of the boundaries, a state or an agency; a path
    /// into the adapter crate; a path into one of its `modules` (`berlin::`, `lgb::`). Tests do
    /// not count (everything from the first test module on), nor do comments, nor the modules
    /// `ids` and `golden`, which hold the names the tests go by.
    fn naming_a_region(source: &str, ids: &[&str], modules: &[String]) -> Vec<String> {
        let names_one = |line: &str| {
            let followed_by_upper = |name: &str| {
                line.match_indices(name).any(|(at, _)| {
                    line[at + name.len()..].starts_with(|c: char| c.is_ascii_uppercase())
                })
            };
            // `berlin::` as a path of its own: not the end of a longer name, and not the
            // engine's own `build::berlin`, the draw rules.
            let path_into = |module: &String| {
                let path = format!("{module}::");
                line.match_indices(&path).any(|(at, _)| {
                    let before = &line[..at];
                    !before.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                        && !before.ends_with("build::")
                })
            };
            ids.iter().any(|id| line.contains(&format!("\"{id}\"")))
                || followed_by_upper("boundaries::")
                || followed_by_upper("State::")
                || followed_by_upper("Agency::")
                || line.contains("freemapper_adapters_de::")
                || modules.iter().any(path_into)
        };
        let lines: Vec<&str> = source.lines().collect();
        let tests = lines
            .iter()
            .enumerate()
            .position(|(at, line)| {
                let line = line.trim_start();
                line.starts_with("mod tests")
                    || (line.starts_with("#[cfg(test)]")
                        && lines
                            .get(at + 1)
                            .is_some_and(|next| next.trim_start().contains("mod ")))
            })
            .unwrap_or(lines.len());
        let mut found = Vec::new();
        // Inside `pub mod ids {` or `pub mod golden {`: how many braces are open.
        let mut names: Option<i32> = None;
        for line in &lines[..tests] {
            let trimmed = line.trim_start();
            if names.is_none()
                && (trimmed.starts_with("pub mod ids {") || trimmed.starts_with("pub mod golden {"))
            {
                names = Some(0);
            }
            if let Some(open) = names.as_mut() {
                *open += line.matches('{').count() as i32 - line.matches('}').count() as i32;
                if *open <= 0 {
                    names = None;
                }
                continue;
            }
            if !trimmed.starts_with("//") && names_one(line) {
                found.push(line.trim().to_string());
            }
        }
        found
    }

    /// What the engine still takes from the adapter crate by name: the file and a part of the
    /// line, each with its reason. A line that is not here fails
    /// [`the_engine_names_no_region`].
    const STILL_NAMED: &[(&str, &str)] = &[
        // The adapters built into the program are linked here.
        (
            "adapters/mod.rs",
            "freemapper_adapters_de::states::register_with_hosts(",
        ),
        (
            "adapters/mod.rs",
            "freemapper_adapters_de::states::register_backends(",
        ),
        // The files of a built-in adapter, which `adapters export` writes as a folder.
        (
            "adapters/mod.rs",
            "freemapper_adapters_de::states::export_files(id)",
        ),
        // The manifests as shipped and the corrected ones, which a list of corrections puts in
        // their place (issue #273, stage 4).
        (
            "adapters/mod.rs",
            "freemapper_adapters_de::states::State::ALL",
        ),
        (
            "adapters/mod.rs",
            ".map(freemapper_adapters_de::states::shipped_manifest_text)",
        ),
        (
            "adapters/mod.rs",
            "freemapper_adapters_de::states::set_corrected_manifests(texts)",
        ),
        // The tile download of the tile providers, re-exported for the engine's tests of it.
        ("fetch.rs", "pub use freemapper_adapters_de::tile_fetch::{"),
        // How a product names its tiles, a trait of the tile providers that `derive` reads.
        (
            "derive/orthophoto.rs",
            "use freemapper_adapters_de::lgb::ProductTiles as _;",
        ),
        (
            "derive/terrain.rs",
            "use freemapper_adapters_de::lgb::ProductTiles as _;",
        ),
        // The manifests of the built-in states, whose services the reachability probe asks.
        (
            "probe.rs",
            "freemapper_adapters_de::states::manifest_texts()",
        ),
        // The endpoints of the cadastre of two states, for the helpers the engine's tests use.
        (
            "sources/alkis.rs",
            "pub use freemapper_adapters_de::states::alkis::{",
        ),
    ];

    /// The kinds of protected object, their names in `permits.json`, their order in the notes
    /// and whether the nature authority looks after them. A new kind gets a line here.
    #[test]
    fn the_kinds_of_protected_object_keep_their_names_and_order() {
        use freemapper_adapter_api::permits::ProtectedObjectKind as Kind;
        let mut kinds = vec![
            Kind::NaturalMonument,
            Kind::ProtectedLandscapePart,
            Kind::Biotope,
            Kind::SpecialRules,
        ];
        for all in [
            freemapper_adapters_at::kinds::ALL,
            freemapper_adapters_be::kinds::ALL,
            freemapper_adapters_ch::kinds::ALL,
            freemapper_adapters_cz::kinds::ALL,
            freemapper_adapters_dk::kinds::ALL,
            freemapper_adapters_ee::kinds::ALL,
            freemapper_adapters_fi::kinds::ALL,
            freemapper_adapters_fr::kinds::ALL,
            freemapper_adapters_gb::kinds::ALL,
            freemapper_adapters_it::kinds::ALL,
            freemapper_adapters_ni::kinds::ALL,
            freemapper_adapters_nl::kinds::ALL,
            freemapper_adapters_no::kinds::ALL,
            freemapper_adapters_pl::kinds::ALL,
            freemapper_adapters_se::kinds::ALL,
        ] {
            kinds.extend_from_slice(all);
        }
        kinds.sort();
        let found: Vec<(&str, bool)> = kinds
            .iter()
            .map(|k| (k.key(), k.needs_nature_authority()))
            .collect();
        let expected = [
            ("natural-monument", true),
            ("protected-landscape-part", true),
            ("biotope", true),
            ("special-rules", false),
            ("national-park", true),
            ("park-buffer-zone", true),
            ("landscape-park", true),
            ("nature-reserve", true),
            ("protected-landscape-area", true),
            ("natura2000-habitats", true),
            ("natura2000-birds", true),
            ("ecological-site", true),
            ("landscape-complex", true),
            ("documentation-site", true),
            ("natural-monument-pl", true),
            ("national-park-cz", true),
            ("protected-landscape-area-cz", true),
            ("national-nature-reserve", true),
            ("national-nature-monument", true),
            ("nature-reserve-cz", true),
            ("nature-monument-cz", true),
            ("protective-zone-cz", true),
            ("nature-zone-cz", true),
            ("natura2000-habitats-cz", true),
            ("natura2000-birds-cz", true),
            ("memorial-tree", true),
            ("national-park-se", true),
            ("nature-reserve-se", true),
            ("culture-reserve-se", true),
            ("nature-monument-se", true),
            ("biotope-protection-se", true),
            ("animal-plant-protection-se", true),
            ("landscape-image-protection-se", true),
            ("water-protection-area-se", true),
            ("interim-ban-se", true),
            ("national-park-ch", true),
            ("nature-park-ch", true),
            ("federal-inventory-ch", true),
            ("game-reserve-ch", true),
            ("forest-reserve-ch", true),
            ("emerald-site-ch", true),
            ("wildlife-quiet-zone-ch", true),
            ("national-park-at", true),
            ("nature-reserve-at", true),
            ("european-protected-area-at", true),
            ("landscape-protection-at", true),
            ("protected-landscape-part-at", true),
            ("nature-park-at", true),
            ("biosphere-reserve-at", true),
            ("other-protected-area-at", true),
            ("site-of-special-scientific-interest", true),
            ("national-park-fr", true),
            ("national-nature-reserve-fr", true),
            ("regional-nature-reserve-fr", true),
            ("natura2000-habitats-fr", true),
            ("natura2000-birds-fr", true),
            ("znieff1-fr", false),
            ("znieff2-fr", false),
            ("biotope-order-fr", true),
            ("regional-nature-park-fr", true),
            ("coastal-conservatory-fr", true),
            ("biological-reserve-fr", true),
            ("state-forest-fr", false),
            ("public-forest-fr", false),
            ("area-of-special-scientific-interest", true),
            ("special-area-of-conservation", true),
            ("special-protection-area", true),
            ("ramsar-site", true),
            ("nature-reserve-ni", true),
            ("natura2000-nl", true),
            ("natura2000-dk", true),
            ("protected-area-no", true),
            ("natura2000-fi", true),
            ("protected-area-fi", true),
            ("natura2000-ee", true),
            ("protected-area-ee", true),
            ("natura2000-it", true),
            ("park-tn", true),
            ("reserve-tn", true),
            ("natura2000-be", true),
            ("protected-area-be", true),
            ("biotope-bz", true),
            ("natural-monument-bz", true),
            ("landscape-bz", true),
            ("element-bz", true),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn every_country_with_permit_sources_brings_its_hints() {
        use freemapper_adapter_api::hints::{ForestOffice, HintFacts, Municipality};
        use freemapper_adapter_api::info::Country;
        let registry = builtin();
        let rules: Vec<Option<Country>> = registry
            .adapters()
            .filter_map(|a| a.hint_rules().map(|r| r.country))
            .collect();
        for adapter in registry.adapters() {
            for source in adapter.permit_sources() {
                let Some(country) = source.country().filter(|c| *c != Country::De) else {
                    continue;
                };
                assert!(
                    rules.contains(&Some(country)),
                    "{}: no hints for {country:?}",
                    adapter.info().id.as_str()
                );
            }
        }
        // The general hints of the region without a country of its own (Poland).
        assert!(rules.contains(&None));
        // Every hint a region writes is listed, so that the catalogs are checked for it.
        let codes = [
            None,
            Some("gb"),
            Some("gb-nir"),
            Some("it-bz"),
            Some("cz"),
            Some("se"),
            Some("ch"),
        ];
        let facts: Vec<HintFacts> = codes
            .iter()
            .map(|code| HintFacts {
                country: code.map(String::from),
                authority_districts: vec!["a".into()],
                monuments: 1,
                nature_objects: true,
                public_forest: true,
                gmina_nature_forms: true,
                municipalities: vec![Municipality {
                    name: "m".into(),
                    percent: 1.0,
                }],
                register_monuments: 1,
                register_archaeology: 1,
                register_history: 1,
                forest_offices: vec![ForestOffice {
                    administration: "a".into(),
                    office: "o".into(),
                    units: Vec::new(),
                }],
            })
            .collect();
        for rules in registry.adapters().filter_map(|a| a.hint_rules()) {
            let written = (rules.write)(true, &facts);
            for hint in written.lead.iter().chain(&written.trail) {
                assert!(rules.ids.contains(&hint.key.as_str()), "{}", hint.key);
            }
        }
    }

    /// The engine asks the adapters of the registry and decides nothing by the name of a
    /// region (ADR 0082, ADR 0114). Outside the draw rules (`build/`, which read the layers of
    /// Berlin by name until adapters bring rules), its code that is no test names no region
    /// and reaches into the adapter crate only at the lines of [`STILL_NAMED`].
    #[test]
    fn the_engine_names_no_region() {
        let ids: Vec<&str> = registry()
            .adapters()
            .map(|adapter| adapter.info().id.as_str())
            .collect();
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // The modules of the adapter crate, from its `lib.rs`.
        let modules: Vec<String> =
            std::fs::read_to_string(manifest.join("../adapters/de/src/lib.rs"))
                .unwrap()
                .lines()
                .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'))
                .map(str::to_string)
                .collect();
        assert!(
            modules.iter().any(|module| module == "berlin"),
            "{modules:?}"
        );
        // The detector finds what it is for.
        let sample = "let a = x == \"hessen\";\n// \"berlin\" in a comment\nuse b::State::Berlin;\n\
                      let c = boundaries::BERLIN;\nlet near = berlin::near_berlin(&bbox);\n\
                      use crate::build::berlin::LayerInput;\nuse freemapper_adapters_de::lgb::Product;\n\
                      let plain = boundaries_of(id);\npub mod ids {\n    pub const B: &str = \"berlin\";\n}\n\
                      let d = lgb::Product::Dop;\n#[cfg(test)]\nmod tests {\n    let e = \"saxony\";\n}\n";
        assert_eq!(
            naming_a_region(sample, &ids, &modules),
            [
                "let a = x == \"hessen\";",
                "use b::State::Berlin;",
                "let c = boundaries::BERLIN;",
                "let near = berlin::near_berlin(&bbox);",
                "use freemapper_adapters_de::lgb::Product;",
                "let d = lgb::Product::Dop;",
            ]
        );
        /// Whether the module `file` is declared for tests only (`#[cfg(test)] mod name;`).
        fn for_tests_only(file: &std::path::Path) -> bool {
            let (Some(dir), Some(name)) = (file.parent(), file.file_stem()) else {
                return false;
            };
            let declaration = format!("#[cfg(test)]\nmod {};", name.to_string_lossy());
            [dir.join("mod.rs"), dir.with_extension("rs")]
                .iter()
                .filter_map(|parent| std::fs::read_to_string(parent).ok())
                // A Windows checkout may turn LF into CRLF.
                .any(|parent| parent.replace("\r\n", "\n").contains(&declaration))
        }
        fn visit(
            dir: &std::path::Path,
            ids: &[&str],
            modules: &[String],
            found: &mut Vec<(String, String)>,
        ) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|name| name != "build") {
                        visit(&path, ids, modules, found);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") && !for_tests_only(&path) {
                    let source = std::fs::read_to_string(&path).unwrap();
                    for line in naming_a_region(&source, ids, modules) {
                        found.push((path.to_string_lossy().replace('\\', "/"), line));
                    }
                }
            }
        }
        let mut found = Vec::new();
        visit(&manifest.join("src"), &ids, &modules, &mut found);
        let known = |file: &str, line: &str| {
            STILL_NAMED.iter().any(|(suffix, part)| {
                file.ends_with(&format!("/src/{suffix}")) && line.contains(part)
            })
        };
        let new: Vec<String> = found
            .iter()
            .filter(|(file, line)| !known(file, line))
            .map(|(file, line)| format!("{file}: {line}"))
            .collect();
        assert!(new.is_empty(), "{new:#?}");
        // And the list holds nothing that is gone.
        for (suffix, part) in STILL_NAMED {
            assert!(
                found
                    .iter()
                    .any(|(file, line)| file.ends_with(&format!("/src/{suffix}"))
                        && line.contains(part)),
                "{suffix}: {part} is no longer there; take it off the list"
            );
        }
    }

    /// What the engine fetches for one adapter goes through that adapter's hosts: a request
    /// off them is not sent, one on them reaches the fetcher. The caller names the adapter
    /// itself, so there is no id that could miss the registry and be asked plainly.
    #[test]
    fn asking_an_adapter_keeps_to_its_hosts() {
        use crate::fetch::FetchError;
        use crate::fetch::test_support::MapFetcher;
        let fetcher = MapFetcher::default();
        fetcher.insert_prefix("https://", b"ok".to_vec());
        let berlin = registry().get("berlin").expect("built in");
        let elsewhere = "https://geo.example.org/wms?token=abc";
        let refused = asking(berlin, &fetcher, |fetcher| fetcher.get(elsewhere));
        let Err(FetchError::HostNotNamed(refused)) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(refused.target, "https://geo.example.org/wms");
        assert_eq!(refused.adapter, "berlin");
        assert_eq!(fetcher.calls.get(), 0);
        let own = "https://gdi.berlin.de/services/wms/k5";
        assert!(asking(berlin, &fetcher, |fetcher| fetcher.get(own)).is_ok());
        assert_eq!(fetcher.calls.get(), 1);
        // An adapter that is held to no hosts (none of the program is) asks as the fetcher does.
        let free = test_support::square(None, None);
        let square = free.get("square").unwrap();
        assert!(asking(square, &fetcher, |fetcher| fetcher.get(elsewhere)).is_ok());
        assert_eq!(fetcher.calls.get(), 2);
    }

    /// The error for an area outside every region names the regions of the registry; with the
    /// built-in states it reads as it always did.
    #[test]
    fn the_outside_coverage_error_names_the_states_as_before() {
        assert_eq!(
            crate::project::ProjectError::OutsideCoverage.to_string(),
            "the map area lies outside the supported states (Brandenburg, Berlin, Saxony, \
             Saxony-Anhalt, Hamburg, Hesse, Schleswig-Holstein, Mecklenburg-Vorpommern, \
             North Rhine-Westphalia, Lower Saxony, Rhineland-Palatinate, Saarland, \
             Baden-Württemberg, Bremen, Bavaria, Thuringia, Poland, Czechia, Sweden, Switzerland, Austria, Great Britain, France, Spain, Northern Ireland, Portugal, Netherlands, Belgium, Denmark, Norway, Finland, Emilia-Romagna, Trentino, South Tyrol, Estonia); freemapper has data sources for those only so far"
        );
        assert_eq!(region_names("de")[2], "Sachsen");
    }

    /// The backends alone: no adapter, and every backend a built-in manifest names.
    #[test]
    fn the_backends_come_without_an_adapter() {
        let backends = backends();
        assert_eq!(backends.len(), 0);
        for name in ["lgb", "geosn", "lgv", "hvbg", "lgln"] {
            assert!(backends.backend(name).is_some(), "{name}");
        }
        assert!(backends.backend("lvermgeo").is_none());
    }

    #[test]
    fn regions_have_their_country_and_coverage() {
        use freemapper_adapter_api::info::{Country, Coverage};
        for adapter in builtin().adapters() {
            let info = adapter.info();
            // Poland has the rasters and the cadastre of GUGiK (ADR 0170, 0171), as every German
            // state has its own; Czechia has the rasters and the cadastre (RÚIAN, ZABAGED) of ČÚZK
            // (ADR 0197).
            let country = match info.id.as_str() {
                "polska" => Country::Pl,
                "cesko" => Country::Cz,
                "sweden" => Country::Se,
                "switzerland" => Country::Ch,
                "austria" => Country::At,
                "greatbritain" => Country::Gb,
                "france" => Country::Fr,
                "spain" => Country::Es,
                // Part of the United Kingdom, as Great Britain (ADR 0248).
                "northernireland" => Country::Gb,
                "portugal" => Country::Pt,
                "netherlands" => Country::Nl,
                "belgium" => Country::Be,
                "denmark" => Country::Dk,
                "norway" => Country::No,
                "finland" => Country::Fi,
                "emiliaromagna" | "trentino" | "southtyrol" => Country::It,
                "estonia" => Country::Ee,
                _ => Country::De,
            };
            // Switzerland has the rasters and the land cover of swisstopo (ADR 0208, 0209);
            // Austria has the rasters of the BEV and no register (ADR 0215).
            let coverage = match info.id.as_str() {
                "austria" => Coverage::Rasters,
                "greatbritain" => Coverage::Rasters,
                "spain" => Coverage::Rasters,
                "northernireland" => Coverage::Rasters,
                "belgium" => Coverage::Rasters,
                // The rasters of Kartverket; the rest from OpenStreetMap (ADR 0273).
                "norway" => Coverage::Rasters,
                "emiliaromagna" | "trentino" | "southtyrol" => Coverage::Rasters,
                _ => Coverage::Full,
            };
            assert_eq!(info.country, country, "{}", info.id);
            assert_eq!(info.coverage, coverage, "{}", info.id);
        }
        assert_eq!(Country::De.code(), "de");
        assert_eq!(Country::Pl.code(), "pl");
        assert_eq!(Country::Cz.code(), "cz");
        assert_eq!(Country::Se.code(), "se");
        assert_eq!(Country::Ch.code(), "ch");
        assert_eq!(Country::At.code(), "at");
        assert_eq!(Country::Fr.code(), "fr");
        assert_eq!(Country::Es.code(), "es");
        assert_eq!(Country::Pt.code(), "pt");
        assert_eq!(Country::Nl.code(), "nl");
        assert_eq!(Country::Be.code(), "be");
        assert_eq!(Country::No.code(), "no");
        assert_eq!(Country::It.code(), "it");
        assert_eq!(Country::Ee.code(), "ee");
        assert_eq!(Country::GbNir.code(), "gb-nir");
    }

    #[test]
    fn registry_lists_all_builtin_adapters_in_order() {
        let built_in = builtin();
        let ids: Vec<&str> = built_in.adapters().map(|a| a.info().id.as_str()).collect();
        let mut all: Vec<String> = regions::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(all.len(), 16);
        all.push("polska".to_string());
        all.push("cesko".to_string());
        all.push("sweden".to_string());
        all.push("switzerland".to_string());
        all.push("austria".to_string());
        all.push("greatbritain".to_string());
        all.push("france".to_string());
        all.push("spain".to_string());
        all.push("northernireland".to_string());
        all.push("portugal".to_string());
        all.push("netherlands".to_string());
        all.push("belgium".to_string());
        all.push("denmark".to_string());
        all.push("norway".to_string());
        all.push("finland".to_string());
        all.push("emiliaromagna".to_string());
        all.push("trentino".to_string());
        all.push("southtyrol".to_string());
        all.push("estonia".to_string());
        assert_eq!(ids, all);
        // The eleven that were code first, in the order the region functions always went
        // through them; a state added since comes after them.
        let legacy: Vec<String> = regions::LEGACY.iter().map(ToString::to_string).collect();
        assert_eq!(ids[..11], legacy);
        assert_eq!(
            ids[11..],
            [
                "saarland",
                "badenwuerttemberg",
                "bremen",
                "bayern",
                "thueringen",
                "polska",
                "cesko",
                "sweden",
                "switzerland",
                "austria",
                "greatbritain",
                "france",
                "spain",
                "northernireland",
                "portugal",
                "netherlands",
                "belgium",
                "denmark",
                "norway",
                "finland",
                "emiliaromagna",
                "trentino",
                "southtyrol",
                "estonia"
            ]
        );
        // The registry of the process is the built-in one unless another was installed.
        assert_eq!(registry().len(), builtin().len());
    }

    /// G1 records what the enums of v0.12.0 answered; the adapters must say the same.
    #[test]
    fn legacy_info_matches_g1() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/golden/adapters/g1-regions.json");
        let recorded: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let recorded = recorded.as_array().unwrap();
        let registry = builtin();
        // The eleven of v0.12.0 come first in the registry; what was added since is not in G1.
        assert_eq!(recorded.len(), regions::LEGACY.len());
        for (facts, adapter) in recorded.iter().zip(registry.adapters()) {
            let info = adapter.info();
            assert_eq!(facts["id"], info.id.as_str());
            assert_eq!(facts["provider"], info.provider.as_str(), "{}", info.id);
            assert_eq!(facts["crs_epsg"], info.crs.epsg(), "{}", info.id);
            assert_eq!(
                facts["object_id_prefix"],
                info.object_id_prefix.as_deref().unwrap(),
                "{}",
                info.id
            );
            let osm = facts["osm"].as_array().unwrap();
            assert_eq!(osm.len(), info.osm.len(), "{}", info.id);
            for (extract, known) in osm.iter().zip(&info.osm) {
                assert_eq!(extract["url"], known.url());
                assert_eq!(extract["state_url"], known.state_url());
                assert_eq!(extract["prefix"], known.prefix);
                assert_eq!(extract["megabytes"], known.megabytes);
                assert_eq!(extract["label"], known.label);
            }
            assert!(!adapter.boundary().0.is_empty(), "{}", info.id);
        }
    }

    /// G1 records who serves the rasters of each state and how; the backends say the same.
    #[test]
    fn provider_info_matches_g1() {
        use crate::sources::region::golden::legacy_facts;
        use freemapper_adapter_api::rasters::RasterKind;
        for facts in legacy_facts() {
            let adapter = registry().get(&facts.id).unwrap();
            let info = adapter.rasters().unwrap().provider();
            assert_eq!(info.id.as_str(), facts.provider, "{}", facts.id);
            assert_eq!(info.cache_dir, facts.cache_dir, "{}", facts.id);
            assert_eq!(info.terrain_source, facts.terrain_source, "{}", facts.id);
            assert_eq!(
                info.kind == RasterKind::PerArea,
                facts.per_area,
                "{}",
                facts.id
            );
        }
        let kind = |id: &str| {
            registry()
                .get(id)
                .unwrap()
                .rasters()
                .unwrap()
                .provider()
                .kind
        };
        assert_eq!(kind("berlin"), RasterKind::Tiles { grid_km: 1 });
        assert_eq!(kind("saxony"), RasterKind::Tiles { grid_km: 2 });
    }

    /// The engine and the crates beside it name no state through an enum of the engine: the
    /// enums `Region` and `Provider` are gone (plan C14), and nothing may bring them back. The
    /// test reads every source file of the crates outside their `tests` folders.
    #[test]
    fn no_enum_matches_left() {
        fn sources(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path
                        .file_name()
                        .is_some_and(|name| name != "tests" && name != "target")
                    {
                        sources(&path, found);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") {
                    found.push(path);
                }
            }
        }
        let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        sources(&crates, &mut files);
        assert!(files.len() > 80, "{} files", files.len());
        // Written in two parts, so that this file does not name them itself.
        let names = [["Region", "::"].concat(), ["Provider", "::"].concat()];
        let mut left = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            for (index, line) in text.lines().enumerate() {
                let named = names.iter().any(|name| {
                    line.match_indices(name.as_str()).any(|(at, _)| {
                        // `TileProvider::Lgb` of the adapter crate is another type.
                        !line[..at]
                            .chars()
                            .next_back()
                            .is_some_and(|c| c.is_alphanumeric() || c == '_')
                    })
                });
                if named {
                    left.push(format!("{}:{}", file.display(), index + 1));
                }
            }
        }
        assert!(left.is_empty(), "the enums are named in: {left:?}");
    }
}
