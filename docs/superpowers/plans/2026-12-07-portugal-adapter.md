# Portugal adapter, first stage: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `freemapper fetch`/`run` makes a map of a place in mainland Portugal from DGT terrain tiles the person
downloads, the DGT orthophoto 2025, the COS 2025 land cover and OSM buildings and paths; a missing tile stops the
fetch with one message (and `terrain-tiles.md`) that lists every tile to download.

**Architecture:** A code adapter in `crates/adapters/pt`, shaped like `crates/adapters/es`. PT-TM06 (EPSG:3763) is a
`TransverseMercator` of freemapper-core built from its public fields. Terrain tiles are found through the open STAC
of DGT, read from `<cache>/portugal/mdt-2m/`, mosaicked in 3763 and warped onto the 1 m grid in UTM 29 (as `at`
does with EPSG:3035). The orthophoto is asked in 3763 and warped like the Austrian tiles. The land cover is an
`AlkisSource` (Sweden pattern: `buildings_from_osm`, land use only).

**Tech Stack:** Rust, `freemapper-adapter-api`, `freemapper-sources`, `freemapper-georef::tm`, `tiff`, STAC API,
WMS 1.3.0 (JPEG and GeoServer GeoJSON).

**Spec:** `docs/superpowers/specs/2026-12-07-portugal-adapter-design.md`

## Global Constraints

- Package `freemapper-adapters-pt`; inside the workspace only `freemapper-adapter-api` and `freemapper-sources`
  (plus core crates as `es`); `[lints] workspace = true`; first line `// SPDX-License-Identifier: AGPL-3.0-or-later`.
- Hosts: `dgt-be.a.incd.pt` (STAC, port 8081), `geo.dgterritorio.gov.pt` (orthophoto), `geo2.dgterritorio.gov.pt`
  (COS) plus the core OSM hosts. Every request goes through `PolicyFetcher`. Requests carry nothing about the person;
  freemapper never asks for, stores or sends DGT credentials.
- Adapter id `portugal`; `Country::Pt` (code `pt`); names en Portugal, de Portugal, pl Portugalia, cs Portugalsko,
  fr Portugal, it Portogallo; map CRS EPSG:25829 (`Crs::Utm29`).
- No surface model, no point clouds, no permit notes. Buildings and paths from OSM (`europe/portugal/portugal`,
  430 MB).
- Credit: `Fonte: Direção-Geral do Território (DGT), CC BY 4.0, <day>` (licence read 2026-12-07 at
  <https://www.dgterritorio.gov.pt/dados-abertos>).
- Message ids only `a-z` and `-`; Fluent variables only `a-z` and `-`. Tests offline, fixtures synthetic.
- Docs beyond `docs/regions/portugal-reference.md` and this plan belong to a later step.

## Review Focus

- A tile in the folder under the asset name `<id>_v01.tif` (as DGT names the download) is found like `<id>.tif`.
- A file in the folder with the right name but another CRS or another tile's bounds: one error naming the file,
  never a silently shifted terrain.
- A STAC answer over several pages (`limit` 100, `next` link): every tile listed once.
- An area near the Spanish border (Elvas, Tui): refused as crossing a country, not half made.
- NoData `-999` of the tiles: `NaN`, not a 999 m pit in the contours.

---

### Task 1: Sources reference and outline

**Files:** Create `docs/regions/portugal-reference.md`, `crates/adapters/pt/data/portugal.geojson`.

**Produces:** `portugal.geojson`: one Feature, MultiPolygon WGS 84, properties `id`, `name`, `path`
(`europe/portugal/portugal`), `megabytes` (430): Geofabrik's `portugal.poly` cut at 9.9° W, so Madeira and the
Azores are out.

- [ ] Reference: licence (wording, date), hosts and request shapes, STAC paging (`limit`, `next`; `/search` and the
  443 proxy of `cdd` ignore `bbox`), tile naming (`MDT-2m-EEENNN-MM-YYYY`, EEE = (E_min + 200 000)/1000, NNN =
  (N_max + 300 000)/1000 in 3763; asset `<id>_v01.tif`), NoData -999, the COS class table, the outline (Tui and
  Ayamonte inside the Geofabrik polygon, so maps there count as crossing the border).
- [ ] Commit `docs: sources of Portugal and its outline`.

### Task 2: A policy may name a host on another port

**Files:** Modify `crates/freemapper-adapter-api/src/policy.rs`.

**Produces:** `UrlPolicy::with_port(self, host: &str, port: u16) -> Result<Self, PolicyError>`: `check_url` accepts
`https://host:port/…` for exactly that pair; every other port stays refused.

- [ ] Failing test `a_declared_port_of_a_declared_host_is_allowed`: `https://dgt-be.a.incd.pt:8081/x` refused
  without, accepted with `with_port("dgt-be.a.incd.pt", 8081)`; `:8082`, and `:8081` on another host, refused.
- [ ] Implement; tests pass; commit `feat(api): a policy may allow one host on one port`.

### Task 3: Crate, PT-TM06 and the region adapter

**Files:** Create `crates/adapters/pt/{Cargo.toml,src/lib.rs,src/tm06.rs,src/portugal.rs}`; modify `Cargo.toml`,
`crates/freemapper-adapter-api/src/info.rs` (`Country::Pt`), `scripts/check.sh` (layer table),
`crates/freemapper/{Cargo.toml,src/adapters/mod.rs,src/project.rs,src/coverage.rs}`, CLI tests that count adapters,
countries, preview services and CSP hosts.

**Produces:** `tm06::pt_tm06() -> TransverseMercator`; `tm06::to_tm06(crs: Crs, e, n) -> Option<(f64, f64)>`;
`tm06::from_tm06(crs: Crs, x, y) -> Option<ProjectedPoint>`; `pub const PORTUGAL: &str = "portugal"`;
`Portugal::new(allowed: &[String])`, `register`, `register_with_hosts`.

- [ ] Failing tests: `pt_tm06` forward of Lisbon (38.72, -9.14) gives (-87 567.123, -104 793.555), Coimbra (40.21,
  -8.42) (-24 423.590, 60 190.930), Faro (37.02, -7.93) (18 074.287, -293 945.453) within 1 mm (values from PROJ
  `cs2cs EPSG:4326 EPSG:3763`); the origin gives (0, 0); inverse round-trips within 1e-9°. Outline holds Lisbon,
  Porto, Faro, Sintra, Coimbra, Bragança; not Badajoz, Vigo, Funchal, Ponta Delgada. `crs_for` is `Utm29`. Policy
  accepts the three hosts (STAC with `:8081`), refuses `https://example.org/x`. `Country::Pt.code() == "pt"`.
- [ ] Implement by `es/src/spain.rs`; `Coverage::Full`, `buildings_from_osm() == true`; fix every `Country` match.
- [ ] Commit `feat(pt): region adapter of Portugal`.

### Task 4: Terrain tiles: search, folder, validation, the list to download

**Files:** Create `crates/adapters/pt/src/tiles.rs`; modify `crates/freemapper-adapter-api/src/error.rs`
(`TilesToDownload`), `crates/freemapper/src/project.rs` (`ProjectError::TilesToDownload`),
`crates/freemapper-cli/src/{errors.rs,pipeline.rs,main.rs}` and `crates/freemapper-cli/i18n/*/freemapper.ftl`.

**Produces:**
```rust
pub const STAC_URL: &str = "https://dgt-be.a.incd.pt:8081/collections/MDT-2m/items";
pub const PAGE_URL: &str = "https://cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items";
pub struct TileItem { pub id: String, pub file: String, pub bounds: BoundingBox /* 3763 */ }
pub fn search_url(bbox_wgs84: [f64; 4]) -> String;                       // ?bbox=…&limit=100
pub fn search(f: &dyn Fetcher, bbox_wgs84: [f64; 4]) -> Result<Vec<TileItem>, FetchError>;
pub fn tile_folder(cache: &CacheDir) -> PathBuf;                         // <cache>/portugal/mdt-2m
pub fn find(folder: &Path, item: &TileItem) -> Option<PathBuf>;          // <id>.tif or the asset name
pub fn read_tile(path: &Path, item: &TileItem) -> Result<Raster<f32>, String>; // Float32, 3763, bounds, -999 → NaN
// api: pub struct TilesToDownload { pub source, pub folder: PathBuf, pub project: PathBuf, pub tiles: Vec<TileToDownload{id, page}> }
//      AdapterError::TilesToDownload(Box<TilesToDownload>)
```

- [ ] Failing tests: the saved answer shape (bbox, geometry, `assets.Data.href`) gives id, file `<id>_v01.tif` and
  1 km bounds in 3763; two pages followed; `find` takes both names; `read_tile` refuses another GeoKey EPSG, other
  bounds, Int16, and maps -999 to NaN; a missing tile → `TilesToDownload` listing every missing id with its page and
  the absolute folder.
- [ ] CLI: `error-project-tiles-to-download` in every catalog; `pipeline::run` and `fetch` write `terrain-tiles.md`
  (title, the same text, one Markdown link per tile) in the language of the run.
- [ ] Commit `feat(pt): terrain tiles the person downloads`.

### Task 5: Rasters: terrain mosaic and orthophoto in 3763

**Files:** Create `crates/adapters/pt/src/rasters.rs`, `crates/adapters/pt/src/orthophoto.rs`; modify
`portugal.rs` (backend, estimate, preview, credit), `crates/freemapper-adapter-api/i18n/*/notes.ftl`.

**Produces:** `pub const WMS_URL = "https://geo.dgterritorio.gov.pt/wms/ortos2025"`, layer `Ortos2025-RGB`,
`orthophoto::download(f, crs, bbox, root, out)`, `rasters::DgtRasters` (`RasterKind::PerArea`).

- [ ] Failing tests: two synthetic tiles side by side (a ramp in 3763) give `data/dgm1.tif` on the 1 m UTM 29 grid,
  the ramp in place; orthophoto requests say `CRS=EPSG:3763`, pieces ≤ 4000 px, a coloured half lands on the right
  side after the warp; estimate lists the tiles as `download yourself (about 1 MB each)`, cached when present;
  offline keeps stored files.
- [ ] Commit `feat(pt): terrain and orthophoto of DGT`.

### Task 6: Land cover COS 2025

**Files:** Create `crates/adapters/pt/src/cos.rs`; modify `portugal.rs` (`alkis()`).

**Produces:** `pub const COS_URL = "https://geo2.dgterritorio.gov.pt/geoserver/COS-S2/wms"`,
`cos::class(code: &str) -> Option<(&'static str, Option<&'static str>)>`, `CosSource: AlkisSource`.

- [ ] Failing tests: the table of the reference (`5.1.1.6` → `Wald`, `1.8.1.1` → recreation `Grünanlage`, `3.1.1.1`
  → `Landwirtschaft`/`Grünland`, `9.3.4.1` → `Meer`, `1.5.1.1` → none); a GeoJSON answer in 3763 becomes features
  in UTM 29 with `oid` `PT.COS2025.<id>`; a service exception is an error with its text.
- [ ] Commit `feat(pt): land cover of COS 2025`.

### Task 7: End to end and gates

**Files:** `crates/freemapper/tests/portugal_run.rs`, `Cargo.lock`, `docs/sbom.cdx.json`, `docs/tests.json`,
`.cargo/mutants.toml`, `_typos.toml`.

- [ ] Lisbon sprint box with synthetic STAC/WMS/COS answers and two tiles in the cache folder: `.omap`, templates,
  `ATTRIBUTION.txt` with DGT. The same box without one tile: `TilesToDownload` naming it.
- [ ] fmt, clippy, workspace tests, `scripts/check.sh` (+ `sbom --fix`, `tests --fix`, `architecture`), `cargo mutants`
  on the crate; commit.
- [ ] Live: STAC for Sintra and Coimbra, orthophoto and COS requests, release `fetch` stopping with the list; record in
  the reference.
