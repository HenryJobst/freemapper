# France adapter, first stage: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (native execution, chosen under the
> owner's standing instruction to work without follow-up questions). Steps use checkbox (`- [ ]`) syntax.

**Goal:** `freemapper run` makes a map of a place in metropolitan France or Corsica from IGN data and OSM paths.

**Architecture:** A code adapter in `crates/adapters/fr`, shaped like `crates/adapters/cz` (rasters, cadastre as
`AlkisSource`) and like `crates/adapters/gb` for several zones and extracts. All IGN requests go to `data.geopf.fr`.

**Tech Stack:** Rust, `freemapper-adapter-api`, `freemapper-sources`, WMS 1.3.0 (BIL float32, JPEG), WFS 2.0.0 GeoJSON.

**Spec:** `docs/superpowers/specs/2026-12-04-france-adapter-design.md`

## Global Constraints

- Package `freemapper-adapters-fr` depends only on `freemapper-adapter-api` and `freemapper-sources` inside the
  workspace; `[lints] workspace = true`; first line of each file `// SPDX-License-Identifier: AGPL-3.0-or-later`.
- Hosts: `data.geopf.fr` only (plus the core OSM hosts). Every request goes through `PolicyFetcher`.
- Requests carry nothing about the person; research scripts use a generic User-Agent.
- Tests are offline (`MapFetcher`), fixtures synthetic.
- No credit string is written into code before the licence is read at the original source (Task 1).
- Adapter id `france`; `Country::Fr` (code `fr`); names France / Frankreich / Francja / Francie / France / Francia.
- Source and tech docs English; German says "Frankreich"; terms follow `docs/glossary.md`.

## Review Focus

- A map area at a coast: no pits or contours from blended no-data heights (Task 3).
- An area without LiDAR HD at all: terrain from the general model with one warning, no nDSM, no failure (Task 3).
- A WMS or WFS error answered with HTTP 200 (XML body): an error that names the service text (Tasks 3, 4).
- A dense town with more than 5000 buildings: every page fetched, no duplicate `oid` (Task 4).
- Permit notes asked for a French area: no German service is asked, and the notes do not claim German authorities (Task 5).

---

### Task 1: Sources reference and embedded outlines

**Files:** Create `docs/regions/france-reference.md`, `crates/adapters/fr/data/france.geojson`,
`crates/adapters/fr/data/extracts.geojson`.

**Produces:** `france.geojson`: one Feature, MultiPolygon WGS 84. `extracts.geojson`: FeatureCollection of 22
features with properties `id`, `name`, `path` (without `-latest.osm.pbf`), `megabytes` (the GB format).

- [ ] Read the licence of BD TOPO, LiDAR HD, BD ORTHO, RGE ALTI and RPG at IGN / data.gouv.fr (original pages, not
  summaries). Record licence, required credit wording, URL and date in the reference. Stop and ask the owner if a term
  restricts use or redistribution.
- [ ] Extract polygons and sizes from `https://download.geofabrik.de/index-v1.json` (entries with parent `france`,
  without guadeloupe, guyane, martinique, mayotte, reunion).
- [ ] Outline: the 13 metropolitan features of `BDTOPO_V3:region` (WFS), unioned, simplified to about 100 m.
  Keep each file under 200 kB. The generating script stays in the scratchpad.
- [ ] Reference: hosts, layers, request shapes, BIL format, nodata findings (-9999 and blends, threshold -20 plus
  2 px), CRS note (EPSG:326xx named for ETRS89 coordinates, below 1 m), paging limit 5000, mapping tables of Task 4.
- [ ] Commit `docs: sources of France and its outlines`.

### Task 2: Crate and region adapter

**Files:** Create `crates/adapters/fr/{Cargo.toml,src/lib.rs,src/france.rs}`; modify `Cargo.toml` (workspace dep),
`crates/freemapper-adapter-api/src/info.rs` (`Country::Fr`), `scripts/check.sh` (layer table).

**Produces:** `pub const FRANCE: &str = "france"; pub const HOST: &str = "data.geopf.fr";`
`pub struct France; impl France { pub fn new(allowed: &[String]) -> Self }`,
`pub fn register(&mut Registry)`, `pub fn register_with_hosts(&mut Registry, &BTreeMap<String, Vec<String>>)`.

- [ ] Failing tests in `france.rs`: boundary contains Paris (48.857, 2.352), Brest (48.39, -4.49), Strasbourg
  (48.575, 7.75), Ajaccio (41.92, 8.74); excludes Geneva (46.20, 6.14), Brussels (50.85, 4.35), Cayenne (4.92,
  -52.31). `crs_for` gives Utm30 at Brest, Utm31 at Paris, Utm32 at Strasbourg and Ajaccio. 22 extracts, each
  `extract_boundary(i)` is `Some`; Paris lies in `europe/france/ile-de-france/ile-de-france`. Policy accepts
  `https://data.geopf.fr/x`, refuses `https://example.org/x`, accepts an allowed host. `Country::Fr.code() == "fr"`.
- [ ] Run `cargo test -p freemapper-adapters-fr`: fails.
- [ ] Implement: structure of `cz/src/cesko.rs`; `extract_info` and `projected` (EPSG:25833) as in
  `gb/src/region.rs`, prefix `fr-{id}_`; `info.crs = Crs::Utm31`; `coverage = Coverage::Full` and the preview WMS and
  credit arrive in Tasks 3 and 4 (until then `Coverage::OsmOnly`). `declared.revision = 1`, verified 2026-12-04.
- [ ] Fix every non-exhaustive `Country` match the compiler names (`cargo build --workspace`).
- [ ] Tests pass; commit `feat(fr): region adapter of France`.

### Task 3: Rasters

**Files:** Create `crates/adapters/fr/src/rasters.rs`; modify `france.rs` (guarded backend as `GuardedRasters` in
cesko.rs, `estimate`, preview, `attribution` for rasters).

**Produces:**
```rust
pub const PROVIDER: &str = "ign";                     // terrain_source "ign-lidar-hd"
pub enum Layer { LidarTerrain, LidarSurface, General }
pub fn wms_epsg(crs: Crs) -> u32;                     // 25830 → 32630, 25831 → 32631, 25832 → 32632
pub fn map_url(layer: Layer, crs: Crs, piece: &GridSpec) -> String;
pub fn decode_bil(bytes: &[u8], piece: &GridSpec) -> Result<Raster<f32>, String>;
pub fn mask_nodata(raster: &mut Raster<f32>);         // < -20 or non-finite → NaN, and 2 px around (Chebyshev)
pub struct Terrain { pub heights: Raster<f32>, pub filled_share: f64 }
pub fn read_terrain(f: &dyn Fetcher, bbox: &BoundingBox, crs: Crs) -> Result<Terrain, FetchError>;
pub fn read_surface(f: &dyn Fetcher, bbox: &BoundingBox, crs: Crs) -> Result<Raster<f32>, FetchError>;
pub struct IgnRasters;                                // impl RasterBackend, RasterKind::PerArea
```
The map CRS of the area is not in `RasterBackend::fetch`; take it the way `gb/src/rasters.rs` does and keep the
signatures above.

- [ ] Failing tests: `map_url` holds `LAYERS=IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93`,
  `CRS=EPSG:32631`, `FORMAT=image/x-bil;bits=32` (encoded as the shared WMS code encodes), width/height of the piece,
  `BBOX=minE,minN,maxE,maxN`. `decode_bil` reads little-endian floats row by row from the north; a body of the wrong
  length, such as an XML `ServiceException`, is an error holding the start of the text. `mask_nodata`: -8983, -21 and
  NaN go with their 5×5 neighbourhood, -19 stays.
- [ ] Failing tests for the fill rule: half the LiDAR terrain NaN → general heights there, `filled_share ≈ 0.5`;
  all LiDAR NaN → all general, share 1.0; both NaN → NaN; nothing at all → error naming France coverage. Surface: NaN
  wherever the unfilled LiDAR terrain or LiDAR surface is NaN; the general model is not requested for it.
- [ ] Failing fetch tests (pattern of cz `rasters.rs` tests): stores `data/dgm1.tif`, `data/dom1.tif`, orthophoto;
  exactly one warning with the filled share when share > 0, none when 0; a surface without any value is not stored and
  gives a warning, the run succeeds; offline keeps the stored files.
- [ ] Implement. Pieces of at most 4000 px on `GridSpec::covering(bbox, 1.0)`; layer names from the spec table;
  fallback requested only when the LiDAR terrain has holes. Orthophoto through `fetch_wms_orthophoto` with
  `WmsService` (url `https://data.geopf.fr/wms-r/wms`, layer `ORTHOIMAGERY.ORTHOPHOTOS`, `max_px` 4000) in the
  map CRS; if `WmsService` writes `EPSG:258xx` into the request, give it the WGS 84 code in the least invasive way
  and test the URL. A warning is a `Note` with Fluent messages in the languages the other adapter warnings have.
- [ ] Tests pass; commit `feat(fr): terrain, surface model and orthophoto of IGN`.

### Task 4: Buildings and land use

**Files:** Create `crates/adapters/fr/src/cadastre.rs`; modify `france.rs` (`alkis()`, `Coverage::Full`, attribution).

**Produces:**
```rust
pub const PAGE: usize = 5000;
pub fn query_url(type_name: &str, bbox_wgs84: [f64; 4], crs: Crs, start: usize) -> String;
pub fn fetch_layer(f: &dyn Fetcher, type_name: &str, area: &FetchArea) -> Result<Vec<Value>, FetchError>;
pub fn buildings(features: &[Value], crs: Crs) -> AlkisPart;
pub fn land_use(layers: &[(&str, Vec<Value>)], crs: Crs) -> AlkisPart;
pub struct FrCadastre { pub policy: UrlPolicy }       // impl AlkisSource
```
`BBOX` is `lon1,lat1,lon2,lat2,CRS:84` (all four corners of the area through `crs.inverse`); `SRSNAME=EPSG:326xx`;
Z is dropped from every coordinate. Page by `STARTINDEX` until `numberMatched` or a short page; at most 100 pages.

Buildings (`BDTOPO_V3:batiment`): `oid = "bdtopo-{cleabs}"`, `gebnutzbez = "Gebäude"`; left out when
`etat_de_l_objet` is not `En service`. `funktion` from `usage_1`: Résidentiel → Wohngebäude; Agricole, Commercial
et services → Gebäude für Wirtschaft und Gewerbe; Industriel → Industriegebäude; Annexe → Sonstiges Gebäude;
Religieux, Sportif → Sonstiges Gebäude; else Sonstiges Gebäude. Light construction is drawn like any building.

Land use: `oid = "{source}-{id}"`.

| Layer, value | nutzart | bez |
|---|---|---|
| zone_de_vegetation `nature` Forêt fermée…, Forêt ouverte, Bois, Peupleraie | Wald | |
| … Lande ligneuse, Haie | Gehölz | |
| … Lande herbacée | Heide | |
| … Verger | Landwirtschaft | Gartenland |
| … Vigne | Landwirtschaft | Weingarten |
| surface_hydrographique (permanent) | Stehendes Gewässer, or Fließgewässer where `nature` is Écoulement… | |
| terrain_de_sport | Sport-, Freizeit- und Erholungsfläche | Sportplatz |
| cimetiere | Friedhof | |
| RPG `cat_cult_p` TA | Landwirtschaft | Ackerland |
| RPG PP | Landwirtschaft | Grünland |
| RPG CP | Landwirtschaft | Gartenland |

The `nature` and `usage_1` values are confirmed against a live sample (`DescribeFeatureType` and some towns) and
the table corrected in code and reference before the tests are written. `plan_d_eau` is added only if
`surface_hydrographique` does not hold the lake areas. Values without a row are left out.

- [ ] Failing tests: URL; one test per table row; a demolished or planned building is left out; Z dropped; two pages
  (5000 + 2) give 5002 features; a body with `ExceptionReport` is an error holding its text; no duplicate `oid` across
  layers.
- [ ] Implement; tests pass; commit `feat(fr): buildings and land use from BD TOPO and RPG`.

### Task 5: Engine registration and gates

**Files:** `crates/freemapper/{Cargo.toml,src/adapters/mod.rs,src/project.rs}`, `crates/freemapper-cli`
(`src/text.rs`, `src/permits.rs`, `tests/`, `i18n/*/freemapper.ftl`), `docs/sbom.cdx.json`, `docs/tests.json`.

- [ ] Extend the tests in `adapters/mod.rs` (country list, `Country::Fr`, `Coverage::Full`, geodata names), `text.rs`
  and `cli.rs` so that France is expected; see them fail.
- [ ] Register `freemapper_adapters_fr::register_with_hosts`; cadastre label in `project.rs` is `IGN`; add France to
  every list of supported countries in the i18n catalogs.
- [ ] Test: permit notes of an area in France ask no German host and name no German authority (pattern of the
  Austria tests in `crates/freemapper/src/permits/`).
- [ ] Synthetic end-to-end test (fetch, derive, export) with `MapFetcher` for an area at Fontainebleau, following the
  one of the Austrian or Czech adapter in `project.rs`.
- [ ] `scripts/check.sh sbom --fix`, `scripts/check.sh tests --fix`, `bash scripts/badges.sh`; `cargo fmt --all
  --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`,
  `scripts/check.sh`, `cargo mutants -p freemapper-adapters-fr -j 4`.
- [ ] Commit `feat: France is a region`.

### Task 6: Live run

- [ ] `freemapper init` / `run --pdf` in the scratchpad for Fontainebleau forest (forest), Brest (sprint, coast),
  Strasbourg (sprint). Look at the map preview and templates; compare buildings against the orthophoto for offset.
- [ ] Fix what shows, each with a test. Record the measured MB/km² in the estimate constants and the reference.

### Task 7: Documentation and pull request

- [ ] ADR (next free number after checking `github/main`; 0235 on 2026-12-04), `docs/adr/README.md`, both
  changelogs, README.md and README.en.md (one table row), `docs/manual/{de,en}.md`, AGENTS.md supported regions.
  Run unslop and humanizer over the user texts.
- [ ] Own GitHub issue for France with the five steps, linked from #227.
- [ ] Final review by a fresh agent, PR with label `all-systems` only if paths or processes changed, merge when CI
  and mutants are green, watch main.
