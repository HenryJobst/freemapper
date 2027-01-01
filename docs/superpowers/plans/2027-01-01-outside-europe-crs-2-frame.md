# Check frame type (UTM 33N only) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** freemapper builds against freemapper-core v0.59.0, and every region box says which check frame its numbers are in. There is one frame, UTM 33N, and no behaviour changes.

**Architecture:** `RegionBox` (ADR 0334) gets a `Frame`. Region adapters name their frame (default `Utm33`). The generic conversions that name `Crs::Utm33` or `REGION_CRS` for a region box or a boundary take the CRS from the frame instead. Code that belongs to German data sources (zone 32 tiles, tree registers, adapter requests) stays as it is.

**Tech Stack:** Rust workspace; freemapper-core pinned by tag.

**Spec:** `docs/superpowers/specs/2027-01-01-outside-europe-crs-design.md`

## Global Constraints

- No change in the output for today's countries: golden tests stay byte-identical, no golden bless.
- All eight `freemapper-*` core dependencies are pinned to `tag = "v0.59.0"`.
- A project file with `crs = 2193` is refused as before, until the NZTM frame exists (part 3).
- Manifests keep allowing EPSG:25832 and 25833 as map CRS; their boundaries are in the UTM 33N frame.
- `unsafe_code = "forbid"`; every source file keeps its SPDX line; ADR 0335 unless taken on `main`.
- Own pull request; changelog entries in `CHANGELOG.md` and `CHANGELOG.de.md`.

## Review Focus

- A `freemapper.toml` with `crs = 2193` written by hand: the same message as before the pin, naming the code and "25828 to 25836".
- A project with a stale UTM zone: the warning still prints the zone number alone ("33"), not `Some(33)`.
- A map far from 15° east (Las Palmas, Bergen): `map_ground` and the border checks give the same verdicts (existing tests).
- An adapter from a manifest folder of the person: it lands in the UTM 33N frame without a change to the manifest.
- Offline runs on a project stored by v0.42.0: same boxes, so no new download.

---

### Task 1: Pin freemapper-core v0.59.0

**Files:**
- Modify: `Cargo.toml:39-52`, `Cargo.lock`
- Modify: `crates/adapters/es/src/rasters.rs:303`
- Modify: `crates/freemapper/src/project.rs` (the check after loading, about line 532; the note `warning-other-zone`, about line 1785)
- Test: the test module of `crates/freemapper/src/project.rs`, beside the test that loads `crs = 31467`

**Interfaces:**
- Produces: `Crs::utm_zone(self) -> Option<u8>` and `Crs::Nztm2000` from core.

- [ ] **Step 1: Write the test** `a_hand_written_nztm_code_is_not_a_map_yet`: set up like the `crs = 31467` test, write `crs = 2193`, assert the load error contains `crs = 2193` and `25828 to 25836`.
- [ ] **Step 2: Raise the tags and run** `cargo update -w`, then `cargo build --workspace --all-targets`. Expected: compile errors at the two `utm_zone()` callers, and only there.
- [ ] **Step 3: Fix the callers.** Both are reached only with a UTM map: use `utm_zone().unwrap_or_default().to_string()` in `project.rs`; in `es/rasters.rs` format the same way.
- [ ] **Step 4: Run** `cargo test -p freemapper a_hand_written_nztm`. Expected: FAIL (core now accepts the code).
- [ ] **Step 5: Refuse it.** The check becomes `Crs::from_epsg(project.crs).and_then(Crs::utm_zone).is_none()`. Run the test again. Expected: PASS.
- [ ] **Step 6: Run** `cargo test --workspace --locked`. Expected: PASS, golden files unchanged (`git status` shows no golden file).
- [ ] **Step 7: Commit** `build: freemapper-core v0.59.0`.

### Task 2: The frame in the region box

**Files:**
- Modify: `crates/freemapper-adapter-api/src/geometry.rs` (`REGION_CRS`, `RegionBox`, `map_crs_in`)
- Modify: `crates/freemapper-adapter-api/src/adapter.rs` (`RegionAdapter`)
- Modify: `crates/freemapper-adapter-api/src/alkis.rs` (`FetchArea`)
- Modify: every caller of `RegionBox::in_region_crs` and of `REGION_CRS`
- Test: the test modules of `geometry.rs` and `alkis.rs`

**Interfaces:**
- Produces:
  - `pub enum Frame { Utm33 }` (`Debug, Clone, Copy, PartialEq, Eq`), `pub fn crs(self) -> Crs`
  - `RegionBox::new(bbox: BoundingBox, frame: Frame) -> Self`, `RegionBox::utm33(bbox: BoundingBox) -> Self`, `RegionBox::frame(&self) -> Frame`; `get` and `buffered` as before, `buffered` keeps the frame
  - `RegionAdapter::frame(&self) -> Frame`, default `Frame::Utm33`
- Removes: `REGION_CRS`, `RegionBox::in_region_crs`.

- [ ] **Step 1: Write the test** `a_region_box_keeps_its_frame` in `geometry.rs`: `RegionBox::utm33(point_box(1.0, 2.0)).buffered(5.0).frame() == Frame::Utm33` and `Frame::Utm33.crs() == crs::Crs::Utm33`. Update the two doctests of `RegionBox` to `utm33`.
- [ ] **Step 2: Run** `cargo test -p freemapper-adapter-api a_region_box`. Expected: compile error, `Frame` not found.
- [ ] **Step 3: Implement the interfaces above.** `FetchArea::new` and `bbox_for` convert from `region_bbox.frame().crs()`. `map_crs_in` takes the CRS of `bbox.frame()` for the inverse, and its fallback for an area no region holds is that CRS too. `in_region_crs` becomes `utm33` at every caller (`grep -rl in_region_crs crates`). `tile_centre_near` and `tile_touches_in` keep `Crs::Utm33`: they are about the German zone 32 tile grid.
- [ ] **Step 4: Run** `cargo test --workspace --locked` and `grep -rn 'REGION_CRS\|in_region_crs' crates`. Expected: PASS; no match.
- [ ] **Step 5: Commit** `refactor!: the region box carries its check frame`.

### Task 3: The conversions that read the frame

**Files:**
- Modify: `crates/freemapper/src/area.rs` (`projected_polygon`, `projected_bbox`)
- Modify: `crates/freemapper/src/project.rs` (`region_bbox`, `init`, `check_map_area`, `map_ground`)
- Modify: `crates/freemapper/src/layers.rs:319`
- Modify: `crates/freemapper-adapter-api/src/extras.rs` (`wgs84_bbox`, `TreeDataset::url`)
- Modify: `crates/freemapper/src/coverage.rs` (`covered`, about lines 98 to 140)
- Test: the test modules of `area.rs` and `project.rs`

**Interfaces:**
- Consumes: Task 2.
- Produces:
  - `MapArea::frame(&self) -> Frame` (returns `Frame::Utm33`; part 3 picks by position)
  - `MapArea::region_bbox(&self, buffer_m: f64) -> RegionBox`
  - `map_ground(map_bbox: &BoundingBox, crs: Crs, frame: Frame) -> Option<geo_types::Polygon<f64>>`
  - `wgs84_bbox(bbox: &RegionBox) -> Option<(f64, f64, f64, f64)>`

- [ ] **Step 1: Write the test** `the_region_box_of_an_area_is_its_buffered_box_in_its_frame` in `area.rs`: for the area of an existing test there, `region_bbox(20.0).get() == projected_bbox().buffered(20.0)` and `region_bbox(20.0).frame() == area.frame()`.
- [ ] **Step 2: Run** `cargo test -p freemapper the_region_box_of_an_area`. Expected: compile error, no method `region_bbox`.
- [ ] **Step 3: Implement.** `projected_polygon` and `projected_bbox` use `self.frame().crs()` and their doc comments say "in the area's check frame". The four places that build `RegionBox::utm33(area.projected_bbox().buffered(..))` (`project.rs` three times, `layers.rs` once) call `region_bbox`. `map_ground` reprojects into `frame.crs()`. `TreeDataset::url` and `wgs84_bbox` convert from `region_bbox.frame().crs()`. `coverage.rs` inverts each boundary with the CRS of the frame of its adapter; adapters of different frames must not be unioned in one projected plane, so say that in a comment there.
- [ ] **Step 4: Run** `cargo test --workspace --locked`. Expected: PASS, no golden file changed.
- [ ] **Step 5: Commit** `refactor: region conversions take the CRS of the check frame`.

### Task 4: ADR, changelog, gates

**Files:**
- Create: `docs/adr/0335-a-check-frame-for-region-boxes.md`
- Modify: `docs/adr/README.md`, `CHANGELOG.md`, `CHANGELOG.de.md`, `docs/glossary.md` (check frame, German "Prüfgitter"), `docs/tests.json`, `docs/sbom.cdx.json`

- [ ] **Step 1: Write ADR 0335**: context (regions outside Europe, #637), decision (the frame, one variant now, which code stays bound to UTM 33N), consequences (no map changes; part 3 adds NZTM and must ask only adapters of the box's frame).
- [ ] **Step 2: Add the changelog and glossary entries.**
- [ ] **Step 3: Run** `scripts/check.sh tests --fix`, `scripts/check.sh sbom --fix`, then `git add -A`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo deny check`, `scripts/check.sh`. Expected: all pass.
- [ ] **Step 4: Commit** `docs: ADR 0335, the check frame`.

## Notes for part 3

- `trees.rs` clips in UTM 33N numbers and builds `RegionBox::utm33(clip)`; so do the German adapters. Only adapters of the box's frame may be asked.
- `Georef::new`, `ProjectFile::crs()` and the `unwrap_or(Crs::Utm33)` fallbacks in `georef.rs`, `stairs.rs` and `canopy.rs` are about the map CRS, not the frame; part 3 looks at each.
- `warning-other-zone` names a zone; it needs other words for NZTM.
