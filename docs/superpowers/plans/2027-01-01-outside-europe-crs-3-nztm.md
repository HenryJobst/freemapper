# NZTM2000 Check Frame Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (or superpowers:subagent-driven-development) to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A map in New Zealand can be made in NZTM2000 (EPSG:2193), end to end, shown by a test adapter.

**Architecture:** `Frame` gets a second variant, picked from the position of the map area. One gate, `near_bounds`, keeps a box of one frame from ever being compared with a boundary of another. A test-only adapter in its own test binary runs the whole pipeline against synthetic data.

**Tech Stack:** Rust workspace freemapper, freemapper-core v0.59.0 (`Crs::Nztm2000`, already pinned).

**Spec:** `docs/superpowers/specs/2027-01-01-outside-europe-crs-design.md` (part 3 of "Order of work")

## Global Constraints

- The golden tests of today's countries stay byte-identical. No change in any output for them.
- NZTM frame window: longitude 160° E to 180°, latitude 55° S to 25° S; UTM 33N otherwise.
- Manifests keep allowing EPSG:25832 and 25833 only; their boundaries are in the UTM 33N frame.
- No New Zealand adapter, no `Country::Nz`, no Chatham Islands.
- No new dependency. `unsafe_code = "forbid"`.
- Gates: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, `cargo deny check`, `scripts/check.sh` (with `tests --fix` and `sbom --fix` before).
- Build with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0` (disk).

## Review Focus

- A European map area: every region answer is the same as before, including Canary Islands, Finnmark and Porto (existing golden and coverage tests).
- A map area in New Zealand without any NZTM adapter (the shipped program): it is outside coverage with the usual message, on the command line, the area page and MCP.
- A map area at 180° or just outside the window (Fiji, Tasmania): outside coverage, no panic.
- The area page with the coverage layer while a NZTM adapter is installed: rings of both frames are drawn where they are.
- A stored project with `crs = 25833` but a New Zealand area (edited by hand): it is fetched again in 2193 and the warning reads as a sentence.

---

### Task 1: The NZTM frame and the gate

**Files:**
- Modify: `crates/freemapper-adapter-api/src/geometry.rs`, `crates/freemapper-sources/src/boundary.rs`, `crates/freemapper/src/{area.rs,coverage.rs,layers.rs,project.rs}`, `crates/freemapper/src/sources/{region.rs,trees.rs}`, `crates/freemapper/src/permits/fetch.rs`, `crates/freemapper-cli/src/adapter_check.rs`, `crates/freemapper-manifest/src/loader.rs`

**Interfaces (Produces):**
- `Frame::Nztm2000`, `crs()` → `Crs::Nztm2000`
- `Frame::of(position: LatLon) -> Frame`
- `Outline::frame(&self) -> Frame`, default `Frame::Utm33`; `dyn RegionAdapter` forwards `RegionAdapter::frame`
- `contains_point_in(adapter, frame: Frame, easting: f64, northing: f64) -> bool`
- `ground_overlaps_in(adapter, ground, frame)`, `ground_reaches_beyond_coverage_in(registry, ground, frame)`
- `boundary::projected_in(feature: &Feature, frame: Frame) -> MultiPolygon<f64>` and `projected_text_in(text, frame)`; `projected`/`projected_text` stay UTM 33N
- `MapArea::frame()` → `Frame::of` the centre of the polygon's bounding rectangle

- [ ] **Step 1: Failing tests**
  - `geometry.rs`: `a_position_picks_its_frame`: Wellington (174.78, −41.29) and Invercargill (168.35, −46.41) → `Nztm2000`; Berlin, Las Palmas, Sydney (151.2, −33.9), Fiji (178.4, −18.1) → `Utm33`; the window edges 160.0/−55.0/−25.0 are inside.
  - `geometry.rs`: `a_box_never_meets_a_region_of_another_frame`: two `StubRegion`s with the same numbers (`StubRegion::in_frame(frame)` builder, new in `testing.rs`); a box of one frame gives `touches_region_in`, `overlaps_in`, `contains_point_in` and `regions_for_in` true for its own and false for the other.
  - `area.rs`: `an_area_in_new_zealand_is_in_the_nztm_frame`: `region_bbox(0.0).frame() == Frame::Nztm2000`, and the box of a square at Wellington has easting in 1 700 000..1 800 000, northing in 5 400 000..5 450 000.
- [ ] **Step 2:** `cargo test -p freemapper-adapter-api -p freemapper --lib frame` → FAIL (missing variant).
- [ ] **Step 3: Implement.** `near_bounds` returns false when `outline.frame() != bbox.frame()`. Boxes built from a box keep its frame (`tiles_touching`). `uncovered_point_in` already goes through `near_bounds`. Zone-32 tile functions stay `utm33`.
- [ ] **Step 4: The places that skip the gate.** `coverage::outlines_of`: one union per frame, rings concatenated. `permits/fetch.rs::on_ground`: false for another frame. `trees.rs::needs`: false for another frame; `FetchArea::new(*region_bbox, region_bbox.frame().crs())`. `layers.rs` tile outlines: inverse with `bbox.frame().crs()`. `adapter_check.rs::live`: a box of another frame is "outside". `loader.rs` overlap: same frame only. `map_ground` callers in `project.rs`: `area.frame()`.
- [ ] **Step 5:** test in `coverage.rs`: `outlines_of_two_frames_land_where_they_are` (a Berlin stub and a Wellington stub; one ring has longitude near 13, one near 175). Run `cargo test --workspace --locked` → PASS, no golden file changed.
- [ ] **Step 6: Commit** `feat: a check frame for New Zealand`.

### Task 2: A project in NZTM2000

**Files:**
- Modify: `crates/freemapper/src/project.rs`, `crates/freemapper-adapter-api/i18n/*/notes.ftl`, `crates/freemapper/src/gratic/objects.rs` (test only)

- [ ] **Step 1: Failing tests** in `project.rs`: replace `a_hand_written_nztm_code_is_not_a_map_yet` with `a_project_in_nztm_loads` (`crs = 2193` → `crs() == Crs::Nztm2000`); the 31467 test also asserts `"2193"` in the message.
- [ ] **Step 2:** run them → FAIL.
- [ ] **Step 3:** the load check accepts `Crs::Nztm2000` or a UTM zone. Message: `crs = {n} is not the EPSG code of a map; a map has ETRS89 / UTM, 25828 to 25836, or NZTM2000, 2193. Remove the line and fetch again`.
- [ ] **Step 4:** for a CRS without a zone the stale-CRS note is a new key `warning-other-crs` with `{ $epsg }`: en `the map area lies in another grid (EPSG:{ $epsg }); freemapper fetches everything again in it`; German and the other catalogs in their own words.
- [ ] **Step 5:** Gratic keeps refusing a map in EPSG:2193 (ruling: nobody checked that gratic.app takes it; the test from part 2 holds it).
- [ ] **Step 6:** `cargo test --workspace --locked` → PASS. Commit `feat: a project may be in NZTM2000`.

### Task 3: The whole run with a test adapter

**Files:**
- Create: `crates/freemapper/tests/nz_run.rs`, `tests/golden/adapters/nz-building.osm.pbf` (written by an ignored test `write_the_new_zealand_fixture` in `sources/osm_buildings.rs`, like the Swedish one), `tests/golden/adapters/nz-run.txt`

**Interfaces (Consumes):** Task 1 and 2. Model: `tests/sweden_run.rs`.

- [ ] **Step 1:** test adapter in `nz_run.rs`: `frame()` = `Nztm2000`, `info().crs` = `Nztm2000`, `country` = `Gb` (any but De), OSM extract `australia-oceania/new-zealand`, boundary from a lon/lat square around Wellington with `projected_text_in`, `buildings_from_osm` true, a `RasterBackend` that stores a synthetic 1 m terrain model and an orthophoto in EPSG:2193. Install it with the built-in adapters through `install_registry`.
- [ ] **Step 2:** test `a_new_zealand_map_is_made_in_nztm`: `init_project` (150 m square, Forest, fixed date) → `fetch_project` → `derive_project` → export with OCAD and PDF. Assert: `crs == 2193`; the omap names `+init=epsg:2193`; the OCAD georeferencing carries grid code `19000`; one building object; `templates/hillshade.png` and the PDF exist; every request went to the two hosts of the test.
- [ ] **Step 3:** golden `nz-run.txt`: CRS, the box (whole metres), declination and convergence (2 decimals), object counts per symbol code. Record with `FREEMAPPER_BLESS=1`, then read the file and check it by hand: convergence at 174.78° E is small and negative (about −1.2°), declination about +23°.
- [ ] **Step 4:** test in the same file: `a_european_area_never_meets_the_new_zealand_adapter` (`regions_for` of a Berlin box does not name it, of a Wellington box names only it).
- [ ] **Step 5:** what fails on the way is fixed here, each with a unit test in the module that owns it, and a `Ruling:` line in the ledger. `cargo test --workspace --locked` → PASS.
- [ ] **Step 6: Commit** `test: a whole map run in NZTM2000`.

### Task 4: ADR, changelog, gates

- [ ] **Step 1:** ADR `docs/adr/NNNN-the-nztm-frame.md` with the next free number at that time (0338 or later): window, the gate, what stays European (manifests, tile names, Gratic), the datum NZGD2000 = WGS84. Index row, glossary row "Prüfgitter" (now two), changelog pair: `Internal: ... no map can be made there yet`.
- [ ] **Step 2:** gates as above → all pass. Commit.

## Left for later

- Part 4: pins of freemapper-print and freemapper-courseplan, agreed with their sessions.
- The New Zealand adapter (#638), only on the user's word: `Country::Nz`, data sources, datum shift measured against its orthophoto.
