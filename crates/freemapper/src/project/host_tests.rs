// SPDX-License-Identifier: AGPL-3.0-or-later

//! The engine holds the rasters and the cadastre of an adapter to the hosts of that adapter
//! (ADR 0322): no adapter wraps its own fetcher, so none can forget to.

use freemapper_adapter_api::geometry::RegionBox;
use std::cell::RefCell;
use std::sync::Arc;

use freemapper_adapter_api::alkis::{AlkisPart, AlkisSource};
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::policy::UrlPolicy;
use freemapper_adapter_api::rasters::{ManualRasterFile, ProviderInfo, RasterBackend, RasterKind};
use freemapper_adapter_api::registry::Registry;
use freemapper_adapter_api::testing::{MapFetcher, StubRegion};

use super::*;

/// An address on a host the probe adapter does not name.
const ELSEWHERE: &str = "https://elsewhere.example/data";

/// A raster backend and a cadastre that ask a host their adapter does not name, and say what
/// came of it.
struct Elsewhere(ProviderInfo);

impl RasterBackend for Elsewhere {
    fn provider(&self) -> &ProviderInfo {
        &self.0
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        _project: &mut dyn RasterProject,
        _bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        env.fetcher.get(ELSEWHERE)?;
        Ok(())
    }

    fn manual_downloads(
        &self,
        fetcher: &dyn Fetcher,
        _cache: &CacheDir,
        _bbox: &BoundingBox,
        _crs: Crs,
    ) -> Result<Vec<ManualRasterFile>, FetchError> {
        fetcher.get(ELSEWHERE)?;
        Ok(Vec::new())
    }
}

impl AlkisSource for Elsewhere {
    fn buildings(
        &self,
        env: &mut AdapterEnv<'_>,
        _area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        env.fetcher.get(ELSEWHERE)?;
        Ok(AlkisPart {
            features: Vec::new(),
            crs: Crs::Utm33,
        })
    }

    fn land_use(
        &self,
        env: &mut AdapterEnv<'_>,
        area: &FetchArea,
    ) -> Result<AlkisPart, AdapterError> {
        self.buildings(env, area)
    }
}

/// A region of 10 km a side that names the host `own.example` and whose rasters and cadastre
/// are [`Elsewhere`].
struct Probe {
    region: StubRegion,
    policy: UrlPolicy,
    sources: Elsewhere,
}

impl Probe {
    fn new() -> Self {
        let id = AdapterId::built_in("probe");
        Self {
            region: StubRegion::new(
                "probe",
                Crs::Utm33,
                geo_types::MultiPolygon(vec![geo_types::Polygon::new(
                    geo_types::LineString::from(vec![
                        (0.0, 0.0),
                        (10_000.0, 0.0),
                        (10_000.0, 10_000.0),
                        (0.0, 10_000.0),
                        (0.0, 0.0),
                    ]),
                    Vec::new(),
                )]),
                false,
            ),
            policy: UrlPolicy::new(["own.example"]).unwrap(),
            sources: Elsewhere(ProviderInfo {
                id,
                cache_dir: None,
                terrain_source: "probe".into(),
                kind: RasterKind::PerArea,
            }),
        }
    }
}

impl RegionAdapter for Probe {
    fn info(&self) -> &freemapper_adapter_api::info::RegionInfo {
        self.region.info()
    }

    fn policy(&self) -> Option<&UrlPolicy> {
        Some(&self.policy)
    }

    fn boundary(&self) -> &geo_types::MultiPolygon<f64> {
        self.region.boundary()
    }

    fn alkis(&self) -> Option<&dyn AlkisSource> {
        Some(&self.sources)
    }

    fn rasters(&self) -> Option<&dyn RasterBackend> {
        Some(&self.sources)
    }

    fn attribution(&self, used: &UsedSources<'_>) -> Vec<CreditLine> {
        self.region.attribution(used)
    }

    fn estimate(
        &self,
        area: &freemapper_adapter_api::estimate::EstimateArea,
        env: &freemapper_adapter_api::estimate::EstimateEnv<'_>,
    ) -> Vec<freemapper_adapter_api::records::EstimateItem> {
        self.region.estimate(area, env)
    }
}

/// A project nothing is read from: [`Elsewhere`] asks its host and stops.
struct NoProject;

impl RasterProject for NoProject {
    fn records(&mut self) -> RasterRecords<'_> {
        unimplemented!()
    }

    fn save(&mut self) -> Result<(), AdapterError> {
        unimplemented!()
    }

    fn dir(&self) -> &Path {
        unimplemented!()
    }

    fn region_bbox(&self) -> RegionBox {
        unimplemented!()
    }

    fn crs(&self) -> Crs {
        unimplemented!()
    }
}

/// A box of 200 m inside the region of [`Probe`].
const INSIDE: BoundingBox = BoundingBox {
    min_e: 5_000.0,
    min_n: 5_000.0,
    max_e: 5_200.0,
    max_n: 5_200.0,
};

/// A fetcher that would answer every address, the registry of the probe and a cache nothing
/// is written to.
fn probing() -> (MapFetcher, Registry, CacheDir) {
    let fetcher = MapFetcher::default();
    fetcher.insert_prefix("https://", b"answered".to_vec());
    let mut registry = Registry::new();
    registry.add(Arc::new(Probe::new())).unwrap();
    (fetcher, registry, CacheDir::new("no-cache".into()))
}

/// Whether `result` is the refusal of the address [`ELSEWHERE`] by a policy.
fn refused<T: std::fmt::Debug>(result: &Result<T, FetchError>) -> bool {
    matches!(result, Err(FetchError::NotAllowed { url, .. }) if url == ELSEWHERE)
}

fn fetch_error<T>(result: Result<T, AdapterError>) -> Result<T, FetchError> {
    result.map_err(|error| match error {
        AdapterError::Fetch(error) => error,
        other => panic!("{other:?}"),
    })
}

/// A raster backend gets its fetcher from the engine behind the hosts of its adapter: a
/// request to another host is not sent, whether or not the backend guards itself.
#[test]
fn the_engine_holds_a_raster_fetch_to_the_hosts_of_its_adapter() {
    let (fetcher, registry, cache) = probing();
    let probe = registry.get("probe").unwrap();
    let mut env = AdapterEnv {
        fetcher: &fetcher,
        regions: &registry,
        cache: &cache,
        mode: FetchMode::Online,
        today: crate::clock::today(),
        skip_surface: false,
        progress: &mut |_| {},
    };
    let fetched = crate::adapters::fetch_rasters(probe, &mut env, &mut NoProject, &INSIDE)
        .expect("the probe has rasters");
    let fetched = fetch_error(fetched);
    assert!(refused(&fetched), "{fetched:?}");
    assert_eq!(fetcher.calls.get(), 0);
}

/// The list of the files a person downloads by hand may ask a catalogue: that request stays
/// on the hosts of the adapter as well.
#[test]
fn the_engine_holds_the_manual_downloads_to_the_hosts_of_their_adapter() {
    let (fetcher, registry, cache) = probing();
    let probe = registry.get("probe").unwrap();
    let files = crate::adapters::manual_downloads(probe, &fetcher, &cache, &INSIDE, Crs::Utm33);
    assert!(refused(&files), "{files:?}");
    assert_eq!(fetcher.calls.get(), 0);
}

/// The cadastre of each region an area touches is asked behind the hosts of that region.
#[test]
fn the_engine_holds_a_cadastre_to_the_hosts_of_its_adapter() {
    let (fetcher, registry, cache) = probing();
    let area = FetchArea::new(RegionBox::in_region_crs(INSIDE), Crs::Utm33);
    for fetch in [fetch_buildings_in, fetch_land_use_in] {
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: &registry,
            cache: &cache,
            mode: FetchMode::Online,
            today: crate::clock::today(),
            skip_surface: false,
            progress: &mut |_| {},
        };
        let fetched = fetch_error(fetch(&mut env, &area));
        assert!(refused(&fetched), "{fetched:?}");
    }
    assert_eq!(fetcher.calls.get(), 0);
}

/// A fetcher that answers nothing and writes down each request with the policy it came
/// behind; `None`: the request came without one.
#[derive(Default)]
struct Recording {
    asked: RefCell<Vec<(String, Option<UrlPolicy>)>>,
}

impl Recording {
    fn note<T>(&self, url: &str, policy: Option<&UrlPolicy>) -> Result<T, FetchError> {
        self.asked
            .borrow_mut()
            .push((url.to_string(), policy.cloned()));
        Err(FetchError::NotFound(url.to_string()))
    }
}

/// [`Recording`] bound to a policy.
struct Bound<'a> {
    of: &'a Recording,
    policy: UrlPolicy,
}

macro_rules! recording {
    ($fetcher:ty, $recording:ident, $policy:ident) => {
        impl Fetcher for $fetcher {
            fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
                let ($recording, $policy) = self.parts();
                $recording.note(url, $policy)
            }

            fn post_form(&self, url: &str, _: &[(&str, &str)]) -> Result<Vec<u8>, FetchError> {
                let ($recording, $policy) = self.parts();
                $recording.note(url, $policy)
            }

            fn post_json(&self, url: &str, _: &str) -> Result<Vec<u8>, FetchError> {
                let ($recording, $policy) = self.parts();
                $recording.note(url, $policy)
            }

            fn last_modified(&self, url: &str) -> Result<Option<NaiveDate>, FetchError> {
                let ($recording, $policy) = self.parts();
                $recording.note(url, $policy)
            }

            fn bound_to(&self, policy: &UrlPolicy) -> Option<Box<dyn Fetcher + '_>> {
                Some(Box::new(Bound {
                    of: self.parts().0,
                    policy: policy.clone(),
                }))
            }
        }
    };
}

impl Recording {
    fn parts(&self) -> (&Recording, Option<&UrlPolicy>) {
        (self, None)
    }
}

impl Bound<'_> {
    fn parts(&self) -> (&Recording, Option<&UrlPolicy>) {
        (self.of, Some(&self.policy))
    }
}

recording!(Recording, recording, policy);
recording!(Bound<'_>, recording, policy);

/// A map area of 200 m a side inside the region of `adapter`.
fn area_inside(adapter: &dyn RegionAdapter) -> MapArea {
    use freemapper_georef::crs::ProjectedPoint;
    use geo::{Area as _, InteriorPoint as _};
    let largest = adapter
        .boundary()
        .0
        .iter()
        .max_by(|a, b| a.unsigned_area().total_cmp(&b.unsigned_area()))
        .expect("a region has a boundary");
    let inside = largest.interior_point().expect("a polygon has a point");
    let place = Crs::Utm33
        .inverse(ProjectedPoint {
            easting: inside.x(),
            northing: inside.y(),
        })
        .unwrap();
    super::tests::square_in_its_zone(place.lat, place.lon, 200.0)
}

/// Every raster backend the program is built with asks behind the policy of its adapter: each
/// request of a fetch reaches the fetcher bound to that policy, and none reaches it bare. The
/// engine binds the fetcher ([`crate::adapters::fetch_rasters`]); a backend that asked another
/// host would be refused before the request is sent.
#[test]
fn every_built_in_raster_backend_asks_behind_the_policy_of_its_adapter() {
    let mut silent = Vec::new();
    let mut asking = 0;
    for adapter in registry().adapters() {
        if adapter.rasters().is_none() {
            continue;
        }
        let id = adapter.info().id.to_string();
        let policy = adapter
            .policy()
            .unwrap_or_else(|| panic!("{id} names no hosts"));
        let (dir, cache_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        init_project(
            dir.path(),
            &area_inside(adapter),
            MapKind::Sprint,
            None,
            false,
            NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            None,
        )
        .unwrap();
        let mut project = ProjectFile::load(dir.path()).unwrap();
        let region_bbox = project.region_bbox().unwrap();
        assert_eq!(
            raster_region_in(registry(), &region_bbox).map(|found| found.info().id.to_string()),
            Some(id.clone()),
            "the area of the test lies in {id}"
        );
        project.crs = map_crs(&region_bbox).epsg();
        let bbox = project.bbox().unwrap();
        let fetcher = Recording::default();
        let cache = CacheDir::new(cache_dir.path().to_path_buf());
        let mut env = AdapterEnv {
            fetcher: &fetcher,
            regions: registry(),
            cache: &cache,
            mode: FetchMode::Online,
            today: crate::clock::today(),
            skip_surface: false,
            progress: &mut |_| {},
        };
        let mut folder = ProjectDir {
            dir: dir.path(),
            project: &mut project,
            region_bbox,
        };
        // The fetcher answers nothing, so the fetch fails or warns: what counts is what it asked.
        let _ = crate::adapters::fetch_rasters(adapter, &mut env, &mut folder, &bbox);
        let asked = fetcher.asked.take();
        for (url, bound) in &asked {
            assert_eq!(
                bound.as_ref(),
                Some(policy),
                "{id} asked {url} behind another policy than its own"
            );
        }
        if asked.is_empty() {
            silent.push(id);
        } else {
            asking += 1;
        }
    }
    // A backend that asks nothing proves nothing here. These two stop before their first
    // request, because the test has no API key; the probe above holds for them as for all.
    assert_eq!(silent, ["denmark", "finland"]);
    assert!(asking > 30, "{asking}");
}
