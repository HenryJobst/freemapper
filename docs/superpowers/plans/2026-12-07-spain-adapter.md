# Spain adapter, first stage: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `freemapper run` makes a map of a place in mainland Spain or the Balearic Islands from IGN terrain and
orthophoto, cadastre buildings and OSM paths, with two example maps and the documentation.

**Architecture:** A code adapter in `crates/adapters/es`, shaped like `crates/adapters/fr` (rasters, cadastre as
`AlkisSource`, regional OSM extracts, `Coverage::Full`). The terrain comes from a WCS as float ASCII grids at 5 m,
the buildings from a WFS in 300 m tiles. No point clouds, no permit notes in this stage.

**Tech Stack:** Rust, `freemapper-adapter-api`, `freemapper-sources`, WCS 2.0.1 (`application/asc`), WMS 1.3.0
(JPEG), WFS 2.0 (GML, ISO-8859-1).

**Spec:** `docs/superpowers/specs/2026-12-07-spain-adapter-design.md`

## Global Constraints

- Package `freemapper-adapters-es` depends inside the workspace only on `freemapper-adapter-api` and
  `freemapper-sources` (plus `freemapper-georef` as `fr` does); `[lints] workspace = true`; first line of each
  file `// SPDX-License-Identifier: AGPL-3.0-or-later`.
- Hosts: `servicios.idee.es`, `www.ign.es`, `ovc.catastro.meh.es` plus the core OSM hosts. Every request goes
  through `PolicyFetcher`. Requests carry nothing about the person.
- Adapter id `spain`; `Country::Es` (code `es`); names España / Spanien / Spain / Hiszpania / Španělsko / Espagne.
- Tests are offline (`MapFetcher`), fixtures synthetic. No credit string before the licence is read at the source.
- Source and tech docs English; German says "Spanien"; terms follow `docs/glossary.md`; text skills `unslop`
  and `humanizer` run over README, manual, changelog and release text.
- Commit per task; one pull request for the whole branch, watched until CI is green.

## Review Focus

- Area of 4 km × 4 km: about 180 cadastre tiles, none requested twice, a failed tile warns with its share and does
  not fail the run.
- A WCS answer with HTTP 200 and an XML `ExceptionReport` body: an error with the service text, not a parse crash.
- Cadastre empty (Navarre, Basque Country): one warning, OSM buildings stay, no failure.
- Area in zone 29 (A Coruña) and in zone 31 (Barcelona, Palma): heights land at the right place on the 1 m grid.
- Area partly outside Spain (Pyrenees, Portuguese border): "outside the supported states", no partial run.

---

### Task 1: Sources reference, licence check, outlines

**Files:** Create `docs/regions/spain-reference.md`, `crates/adapters/es/data/spain.geojson`,
`crates/adapters/es/data/extracts.geojson`.

**Produces:** `spain.geojson`: one Feature, MultiPolygon WGS 84 (mainland and Balearics, under 200 kB).
`extracts.geojson`: FeatureCollection of 16 features (the 18 Geofabrik regions without Ceuta and Melilla) with
properties `id`, `name`, `path` (without `-latest.osm.pbf`), `megabytes`.

- [ ] Read the licence of the IGN products (MDT, PNOA) and of the cadastre at the original pages; write licensor,
  licence, required credit wording, URL and date into the reference. Stop and ask the owner if a term restricts use.
- [ ] Take polygons and sizes from `https://download.geofabrik.de/index-v1.json`; outline = union of the 16 polygons
  simplified to about 100 m. The script stays in the scratchpad.
- [ ] Reference: hosts, request shapes (the probes of the design), the int16 versus float finding, the 300 m
  cadastre limit, Portugal findings and why it is left out, Canary Islands note.
- [ ] Commit `docs: sources of Spain and its outlines`.

### Task 2: Crate and region adapter

**Files:** Create `crates/adapters/es/{Cargo.toml,src/lib.rs,src/spain.rs}`; modify `Cargo.toml` (workspace member
and dependency), `crates/freemapper-adapter-api/src/info.rs` (`Country::Es`), `scripts/check.sh` layer table,
`crates/freemapper-adapter-api/i18n/*/notes.ftl` (name of the region, as the France commit did), engine registry
`crates/freemapper/src/adapters/mod.rs`, `crates/freemapper/src/project.rs`, CLI tests that count adapters.

**Produces:** `pub const SPAIN: &str = "spain"; pub struct Spain; impl Spain { pub fn new(allowed: &[String]) -> Self }`,
`pub fn register(&mut Registry)`, `pub fn register_with_hosts(&mut Registry, &BTreeMap<String, Vec<String>>)`.

- [ ] Failing tests in `spain.rs`: boundary contains Madrid (40.42, -3.70), A Coruña (43.37, -8.40), Barcelona
  (41.39, 2.17), Palma (39.57, 2.65); excludes Las Palmas (28.12, -15.43), Lisbon (38.72, -9.14), Andorra
  (42.51, 1.52), Perpignan (42.70, 2.90). `crs_for` gives Utm29 at A Coruña, Utm30 at Madrid, Utm31 at Barcelona
  and Palma. Each of the 16 `extract_boundary(i)` is `Some`; Madrid lies in `europe/spain/madrid`. Policy accepts
  the three hosts and refuses `https://example.org/x`. `Country::Es.code() == "es"`.
- [ ] Run `cargo test -p freemapper-adapters-es`: fails (crate missing).
- [ ] Implement by the structure of `crates/adapters/fr/src/france.rs` (`extract_info`, `projected`, policy, info);
  `coverage = Coverage::OsmOnly` until Tasks 3 and 4; `declared.revision = 1`; fix every non-exhaustive `Country`
  match the compiler names (`cargo build --workspace`).
- [ ] Tests pass, `cargo test --workspace` stays green; commit `feat(es): region adapter of Spain`.

### Task 3: Rasters (terrain, orthophoto)

**Files:** Create `crates/adapters/es/src/rasters.rs`; modify `spain.rs` (backend, estimate, preview, credit).

**Produces:**
```rust
pub const WCS_URL: &str = "https://servicios.idee.es/wcs-inspire/mdt";
pub const WMS_URL: &str = "https://www.ign.es/wms-inspire/pnoa-ma";
pub const ORTHOPHOTO_LAYER: &str = "OI.OrthoimageCoverage";
pub fn terrain_url(piece_utm30: &BoundingBox) -> String;      // coverage Elevacion25830_5, format application/asc
pub fn decode_asc(body: &[u8]) -> Result<Raster<f32>, String>; // strips the MIME wrapper, NODATA_value → NaN
pub fn read_terrain(f: &dyn Fetcher, bbox: &BoundingBox, crs: Crs) -> Result<Raster<f32>, FetchError>;
pub struct IgnRasters;                                         // impl RasterBackend, RasterKind::PerArea
```

- [ ] Failing tests: `terrain_url` holds `coverageId=Elevacion25830_5`, `format=application/asc`, `subset=x(..)`,
  `subset=y(..)`. `decode_asc` reads the header (`ncols`, `nrows`, `xllcorner`, `yllcorner`, `cellsize`,
  `NODATA_value`) and rows from the north, ignores the `--wcs` part headers, maps the no-data value to NaN, errors
  on a row count that does not match, on an XML `ExceptionReport` (message holds the service text).
- [ ] Failing fetch tests (pattern of `fr/src/rasters.rs` tests): stores `data/dgm1.tif` on the 1 m grid by bilinear
  interpolation, pieces of at most 1000 × 1000 cells, exactly one warning that names the 5 m source, no `dom1.tif`
  and no surface warning for schoolyard maps; zone 29 and 31 areas are requested through the 25830 coverage with
  coordinates converted by `Crs`, test: a ramp raster stays a ramp at the right position; all NaN → error naming
  Spain coverage; offline keeps stored files.
- [ ] Failing test: orthophoto via the shared WMS code with `EPSG:25829/25830/25831` in the map CRS, layer name above.
- [ ] Implement; `Coverage::OsmOnly` becomes `Coverage::Terrain` or the value `fr` uses when buildings are missing.
- [ ] Tests pass; commit `feat(es): terrain and orthophoto of IGN`.

### Task 4: Cadastre buildings

**Files:** Create `crates/adapters/es/src/cadastre.rs`; modify `spain.rs` (`alkis()`, `Coverage::Full`, credit).

**Produces:**
```rust
pub const WFS_URL: &str = "https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx";
pub const TILE_M: f64 = 300.0;
pub fn tiles(bbox: &BoundingBox) -> Vec<BoundingBox>;                 // 300 m grid, covers the box, no overlap
pub fn tile_url(tile: &BoundingBox, crs_epsg: u32) -> String;          // version=2, typenames=bu:Building, urn bbox
pub fn parse_buildings(gml: &[u8]) -> Result<Vec<(String, Polygon<f64>)>, String>; // gml:id, outer ring + holes
pub struct EsCadastre;                                                 // impl AlkisSource
```

- [ ] Failing tests: `tiles` of a 1000 × 700 m box gives 4 × 3 tiles, union covers the box, none larger than 300 m;
  `tile_url` holds `typenames=bu:Building` and the bbox with `urn:ogc:def:crs:EPSG::25830`; `parse_buildings` reads
  a synthetic ISO-8859-1 GML with two buildings (one with a hole, `gml:posList`, a non-ASCII byte in an attribute);
  a `ExceptionReport` body is an error with its text; a body with `Area of extension out of limits` is an error.
- [ ] Failing tests for the source: duplicates across tiles removed by `gml:id`; a tile that fails twice → one
  warning with the share of missing tiles and the run goes on; every tile failing → error; empty collection for an
  area (Navarre box) → one warning that OSM buildings are used, no error; buildings map to the engine's building
  class like `fr::cadastre::buildings`; requests paced at 2 per second.
- [ ] Implement by `fr/src/cadastre.rs` (`AlkisSource`, `AlkisPart`). Retry once per tile.
- [ ] Tests pass; commit `feat(es): buildings of the cadastre`.

### Task 5: Integration and gates

**Files:** `Cargo.lock`, `docs/sbom.cdx.json` (`scripts/check.sh sbom --fix`), `.cargo/mutants.toml`, `_typos.toml`,
`docs/tests.json` (`scripts/check.sh tests --fix`), CLI tests (`crates/freemapper-cli/tests`).

- [ ] End-to-end test with synthetic responses: `init --geojson` for a Madrid box, `run` with a `MapFetcher`
  writes `.omap`, templates and `ATTRIBUTION.txt` naming IGN and the Catastro.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace --locked`, `scripts/check.sh`: all green. Fix; commit `feat: Spain is a region`.

### Task 6: Documentation

**Files:** `docs/manual/{de,en}.md`, `README.md`, `README.en.md`, `AGENTS.md`, `docs/glossary.md`, ADR
`docs/adr/<next free>-spain-one-adapter-with-ign-and-catastro-data.md` (+ `docs/adr/README.md`), `CHANGELOG.md`,
`CHANGELOG.en.md`, comment on issue #227 (Portugal findings).

- [ ] Add the region as one table row per README (equal weight, [README regions equal]), manual chapter with the
  5 m warning, cadastre limits and the Navarre/Basque note, AGENTS.md paragraph, ADR, both changelog entries.
- [ ] Run `unslop` then `humanizer` over every new text; `scripts/check.sh` green; commit `docs: Spain`.

### Task 7: Live run and two examples

**Files:** `examples/spain-sprint-segovia/`, `examples/spain-forest-guadarrama/` (recipe: `examples/france-*`),
`examples/README.md`, docs pages that list examples.

- [ ] Live checks (generic User-Agent only): Madrid (zone 30), A Coruña (29), Barcelona (31) run through `fetch`;
  record sizes and timings in the reference; a failure goes back to the owning task as a failing test first.
- [ ] Build the sprint map (Segovia old town) and the forest map (Sierra de Guadarrama) with the training map as
  product; commit the examples; update the examples README and the manual.
- [ ] Open the PR, watch CI to green, merge, then watch main CI.
