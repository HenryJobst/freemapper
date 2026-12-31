# Candidate Layers in "Open in Gratic" Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** "Open in Gratic" sends one `.gratic` file with the base map and each candidate layer as its own layer (#703).

**Architecture:** A new module `crates/freemapper/src/gratic/` builds the file from the `.omap` files in the project folder; `crates/freemapper-cli/src/gratic.rs` only sends it. The transfer protocol stays.

**Tech Stack:** Rust; `freemapper_omap::read::read_map_file`, `crate::georef::Georeferencing::map_to_projected`, `Crs::inverse`, `zip` (deflate), `serde_json`.

**Spec:** `docs/superpowers/specs/2026-12-30-gratic-layers-design.md`. Format: <https://gratic.app/partners#3-the-gratic-file>.

## Global Constraints

- ZIP with the one entry `gratic.json` (UTF-8, no BOM); `"format":"gratic"`, `"version":2`; `classifiers` written before `layers`.
- Coordinates: `[lon, lat]`, integers `round(degrees * 1e9)`. No repeated closing node. Object ids unique per layer.
- Layers bottom to top: `{"type":"tiles","id":"aerial","source":"esri-imagery"}` visible; base map visible; candidate layers `"hidden":true`. No `basemap` layer.
- Limits: 16 MiB zipped, 64 MiB unpacked, 50,000 objects, 500,000 nodes (point and text count 1).
- No request to Gratic without the click; code and link never logged (ADR 0301).
- SPDX line `// SPDX-License-Identifier: AGPL-3.0-or-later` in new files. Source and docs English; user texts in every `i18n/*/freemapper.ftl`; German says "Bundesland".

## Review Focus

- A symbol the person added in OOM, so a code no template has: the `.omap` goes as before, and the person is told the candidates did not.
- A georeferencing the person changed in OOM (other reference point, unknown CRS): positions stay right, or the same fallback.
- A candidate file that is missing, empty or broken: left out, the rest goes; a broken one is named.
- An older project with `templates/candidates.omap`: it goes as one layer "Candidates".
- A large forest map over a limit: whole candidate layers are left out, largest first, and named.

---

### Task 1: Symbol sets

**Files:**
- Create: `crates/freemapper/src/gratic/mod.rs`, `gratic/symbols.rs`, `gratic/sets/{issprom,school,isom,ismtbom}.json`
- Modify: `crates/freemapper/src/lib.rs` (`pub mod gratic;`)

**Interfaces — Produces:**
`pub(crate) enum Set { Issprom, School, Isom, Ismtbom }`; `pub(crate) fn set_of(name: &str, codes: &BTreeSet<String>) -> Option<Set>` (by the set name in the `.omap`; `School` when a code of `school-2019-additions.xml` is there); `pub(crate) fn classifier(set: Set, factor: f64) -> serde_json::Value` (the `embedded` object with every length multiplied by `factor / template_factor`); `pub(crate) fn factor(map: &MapDocument, set: Set) -> Option<f64>` (width of line symbol 101 in the map's symbols over the template's, times the template factor).

- [ ] **Step 1: Get the school export (needs the user).** `freemapper init <tmp> --geojson tests/fixtures/clara-zetkin-schule.geojson --kind schoolyard`, `freemapper run <tmp>`, user sends it with the button and saves it as `.gratic`. Also in this map, before sending: one rotatable point symbol turned by 90° and one rotated text in OOM, so the export shows how Gratic writes `angle` (needed in Task 2; note the result here).
- [ ] **Step 2: Cut the templates** from `classifiers.file.embedded` of the four exports (`~/Downloads/{Altstadt Erfurt,Saaletal bei Jena-Wöllnitz,Rauener Berge und Markgrafensteine (MTBO)}.gratic` and the school one), with `name` set to the set's name, compact JSON. Template factors: ISSprOM 1.0, ISOM 1.5, ISMTBOM 1.5, school: its scale's.
- [ ] **Step 3: Write failing tests** in `gratic/symbols.rs`:
  `every_symbol_of_freemapper_is_in_its_template` (for each `SymbolSet` constructor, with sheet and walkable additions: every `codes()` entry is a key of `symbols`, except `995`);
  `lengths_follow_the_factor` (`classifier(Isom, 1.0)["symbols"]["101"]["line_width"] == 0.14`, at 1.5 `== 0.21`; `font_size` of `991` scales; `hatches[].angle` and `dash.group_size` stay);
  `the_factor_is_read_from_the_map` (ISOM at 10000 gives 1.5 ± 0.01).
  Run `cargo test -p freemapper gratic`: FAIL.
- [ ] **Step 4: Implement.** Scaled keys: `line_width`, `diameter`, `points` (all numbers), `dash_length`, `gap_length`, `inner_gap`, `spacing`, `spacing_x`, `spacing_y`, `mid_symbol_spacing`, `shift`, `width`, `half_width`, `font_size`, `size`; walk recursively. Round to 3 decimals. Check the key list against the templates: any other numeric length key is added.
- [ ] **Step 5:** Tests PASS; `scripts/check.sh`; commit `feat: symbol sets for .gratic (#703)`.

### Task 2: Objects and positions

**Files:** Create `crates/freemapper/src/gratic/objects.rs`; test there.

**Interfaces — Produces:** `pub(crate) fn objects(map: &MapDocument) -> Option<Objects>` with `struct Objects { list: Vec<Value>, nodes: usize }`; `None` when the CRS is unknown. Ids `o1`, `o2`, …

- [ ] **Step 1: Failing tests** on small hand-written `.omap` strings: `a_position_is_in_wgs84` (map point at the reference point gives the reference lon/lat ± 100 nanodegrees; a `map_ref_mm` of (10, 0) shifts it by 10 mm on paper); `an_area_has_holes_and_no_closing_node`; `a_curve_has_handles_as_offsets` (nodes `[x,y,in,out]`, `null` on a straight side, the closing handle moves to the first node); `the_parts_of_a_line_are_objects_of_their_own`; `text_and_point_keep_their_angle` (sign as found in Task 1, Step 1).
- [ ] **Step 2:** Run: FAIL.
- [ ] **Step 3: Implement.** Position: build `Georeferencing` from `MapGeoref` (`convergence_deg = declination - grivation`, EPSG from `crs_spec` `epsg:N` or `+proj=utm +zone=N`), subtract `map_ref_mm`, then `map_to_projected` and `Crs::inverse`. Area or line by `symbol_type` (combined: closed means area).
- [ ] **Step 4: Compare with Gratic's own import** (one-off, not committed): convert the three example maps and compare `code`, `at` and `rings` with the three exports; positions within 500 nanodegrees, same ring and handle layout. Fix differences; where Gratic treats a case otherwise than planned, follow Gratic and add a test.
- [ ] **Step 5:** Tests PASS; commit `feat: map objects as .gratic objects (#703)`.

### Task 3: The file

**Files:** Modify `crates/freemapper/src/gratic/mod.rs`.

**Interfaces — Produces:**
```rust
pub struct Package { pub bytes: Vec<u8>, pub left_out: Vec<String>, pub broken: Vec<String> }
/// `None`: the base map cannot be written as `.gratic`; the caller sends the `.omap`.
pub fn package(dir: &Path, name: &str) -> Result<Option<Package>, ProjectError>
```
Candidate files: `CandidateLayer::ALL[..].relpath()`, `templates/candidates-photo.omap`, old `templates/candidates.omap`. Layer names by `map_language` (de / en): Karte/Map, Luftbild/Aerial; Kandidaten: Gelände/Candidates: terrain, … Gewässer/water, Vegetation/vegetation, Vegetation (Laser)/laser vegetation, Wege/paths, Zäune und Mauern/walls and fences, Zäune an offenen Toren/fences at open gates, Einzelobjekte/features, Sperrgebiete/out of bounds, Vegetation (Luftbild)/photo vegetation, Kandidaten/Candidates (old file). `project`: `scale`, `crs`, `declination`. `left_out` and `broken` hold layer names.

- [ ] **Step 1: Failing tests:** `the_map_and_each_candidate_layer_are_layers` (order, `hidden`, tiles first, `classifiers` before `layers` in the text); `an_empty_or_missing_layer_is_left_out`; `a_broken_candidate_file_is_named`; `an_unknown_code_gives_none`; `an_old_candidates_file_is_one_layer`; `over_the_limits_the_largest_layers_go_first` (through a `Limits` argument of an inner function); `a_base_map_over_the_limits_is_an_error`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement; one classifier key `"set"`; candidate codes must be in the set too, else that layer counts as broken. **Step 4:** PASS; **Step 5:** commit `feat: build the .gratic file of a project (#703)`.

### Task 4: Button, texts, docs

**Files:** Modify `crates/freemapper-cli/src/gratic.rs`, `gratic/tests.rs`, `select_run.rs`, `gui.rs`, `web/index.html`, `i18n/*/freemapper.ftl`, `docs/manual/{de,en}.md`, `AGENTS.md`, `CHANGELOG.md`, `CHANGELOG.en.md`; create `docs/adr/<next>-gratic-file.md` (amends 0301; check the number against `main` before merging).

**Interfaces:** Consumes `freemapper::gratic::package`. `Status::Done` becomes `Status::Done(Option<String>)`, the note for the person (layers left out or broken, or only the base map went).

- [ ] **Step 1: Failing tests:** the sent body starts with `PK` and holds `gratic.json`; a map `package` cannot take is sent as its `.omap` bytes and ends with the note; left out layers end in the note. Adapt `the_map_goes_out_once_the_person_has_accepted`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement: `start` builds once to refuse early, `send` builds again (map as last saved). The 13 MB limit stays for the `.omap` fallback only; message for too large `.gratic`: 16 MB.
- [ ] **Step 4: Texts.** `page-gratic-text` says the candidate layers go too and start hidden; templates and the orthophoto do not (the background is Esri's imagery). New ids `cli-gratic-only-base`, `cli-gratic-left-out { $layers }`, `cli-gratic-broken { $layers }`. Run unslop and humanizer on manual and changelog.
- [ ] **Step 5:** `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked && scripts/check.sh`; `scripts/check.sh tests --fix` if the count moved. Commit.
- [ ] **Step 6: Real transfer (user):** sprint and MTBO example on copies; compare with OOM: dashes, area patterns, point symbols, rotated objects, text position, hidden layers.
- [ ] **Step 7:** PR with label `all-systems` not needed (no path or process code changes); close #703 with it.
