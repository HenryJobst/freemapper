# Free map scales for sprint and forest maps Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** freemapper draws sprint maps at any scale from 1:500 to 1:8000 and forest maps at any scale from 1:5000 to 1:25000, with symbols scaled by freemapper; the UI suggests only the usual scales and asks for a confirmation for any other.

**Architecture:** The range per map kind and the symbol enlargement formula live once in `freemapper-contract` (core); `freemapper-printrules` (print) and `freemapper` read them. `freemapper` gets a scale class (usual or unusual) and an `accept_unusual_scale` flag in `init`, CLI, MCP, area page and native GUI. Print keeps its table for the `standard` flag and falls back to the formula for scales outside the table.

**Tech Stack:** Rust workspace; three repos pinned by git tag: `freemapper-core` (tag `v0.38.0` in print, `v0.35.0` in freemapper, `v0.34.0` in courseplan), `freemapper`, `freemapper-print`. Area page: `crates/freemapper-cli/web/app.js`.

**Spec:** `docs/superpowers/specs/2026-12-06-free-map-scales-design.md` (freemapper repo)

## Global Constraints

- Ranges: sprint 1:500 to 1:8000, forest 1:5000 to 1:25000, schoolyard 1:1000 only. Whole numbers; 0 stays `invalid scale`.
- Usual scales (suggested in the UI, no confirmation): sprint 3000, 4000, 5000; forest 7500, 10000, 15000; schoolyard 1000. Every other scale in the range is unusual and needs the confirmation.
- freemapper scales the symbols; `.omap` and OCAD files are right at the chosen scale; print never enlarges twice (ADR 0085 option B is replaced by a new ADR).
- No area growth (max 4 km per side stays) and no rogaining kind.
- Texts in German and English in the same step; user docs as `.md` plus `.en.md` pair; CHANGELOG.md and CHANGELOG.en.md entry; glossary entry (both languages); arc42 chapter updated. Gates are not weakened (`cargo xtask ci` per freemapper AGENTS.md).
- MCP and CLI get every new capability in the same step.
- Commit messages in English, end with the attribution lines from the session reminder.

## My calls (not in the spec, to be checked by the user)

- Enlargement = `(base_scale / scale)` clamped to `1.0..=4.0`. Lower bound 1.0: a reduction keeps base-size symbols, as ADR 0018 and sprint 1:5000 do today. Upper bound 4.0: sprint below 1:1000 would otherwise reach 8×; a symbol that large hides the map. Table values 1.333 (sprint 3000), 1.5, 2.0, 3.0 (forest) equal the formula.
- Unusual-scale confirmation flag: CLI `--accept-unusual-scale`, MCP and area-page body field `accept_unusual_scale` (bool).
- Sprint 1:3000 joins the usual scales (it is in the original generator's list and in ISSprOM).
- A stored project with an unusual scale loads without confirmation; the confirmation belongs to creating it.

## Review Focus

- Sprint at the range ends (1:500, 1:8000) and forest at 1:5000 and 1:25000: the build must finish and the map must carry the right `georeferencing scale` and enlargement.
- A scale one outside the range (sprint 499 and 8001, forest 4999 and 25001) and 0: refused with an error that names the range.
- Unusual scale without confirmation (CLI, MCP, page): refused with the notice, nothing written to disk.
- Map drawn at an unusual scale and printed at another: print scales the symbols exactly once (factor = enlargement at print scale / enlargement at map scale).
- Project stored by an older version (sprint 4000/5000, forest 7500/10000/15000): loads and builds unchanged, no new warning.

---

### Task 1: Contract range and enlargement formula (freemapper-core)

**Files:**
- Modify: `crates/freemapper-contract/src/kind.rs`, `crates/freemapper-contract/src/check.rs:75-110`
- Test: same files (`#[cfg(test)]` modules)

**Interfaces:**
- Produces on `freemapper_contract::MapKind`:
  - `pub fn scale_range(self) -> std::ops::RangeInclusive<u32>` (sprint `500..=8000`, forest `5000..=25000`, schoolyard `1000..=1000`)
  - `pub fn is_usual_scale(self, scale: u32) -> bool` (`drawing_scales().contains(&scale)`)
  - `pub fn symbol_enlargement(self, scale: u32) -> f64` = `(base_scale() as f64 / scale as f64).clamp(1.0, MAX_SYMBOL_ENLARGEMENT)`; schoolyard returns 1.0 (freemapper keeps its 1.25 school constant)
  - `pub const MAX_SYMBOL_ENLARGEMENT: f64 = 4.0`
  - `drawing_scales()` keeps its name and now means "the usual scales": sprint `[3000, 4000, 5000]`.

- [ ] **Step 1: Write failing tests** in `kind.rs`: `scale_range_contains_the_usual_scales_of_every_kind` (every `drawing_scales()` value is in `scale_range()`); `symbol_enlargement_follows_the_standard_table` (sprint 3000 ≈ 4/3, 4000 = 1.0, 5000 = 1.0, forest 5000 = 3.0, 7500 = 2.0, 10000 = 1.5, 15000 = 1.0, 20000 = 1.0); `symbol_enlargement_is_capped` (sprint 500 and 1000 = 4.0). In `check.rs`: `scale_allowed_accepts_the_whole_range` (sidecar sprint at 2000 with matching map: no `Rule::ScaleAllowed`) and `scale_allowed_flags_outside_the_range` (sprint 8001 and forest 4999 do).
- [ ] **Step 2:** Run `cargo test -p freemapper-contract`. Expected: compile errors / FAIL.
- [ ] **Step 3:** Implement the three functions in `kind.rs`; change the sprint list to `[3000, 4000, 5000]`; update doc comments (usual scales, not "accepted"); in `check.rs` test `scale_range()` instead of `drawing_scales()` for `Rule::ScaleAllowed`. Update the existing test `the_base_scale_is_a_drawing_scale_of_every_kind_freemapper_writes` only if it breaks.
- [ ] **Step 4:** `cargo test -p freemapper-contract` passes.
- [ ] **Step 5: Commit** `feat(contract): scale ranges and symbol enlargement per map kind`.

### Task 2: Print rules fall back to the formula (freemapper-core)

**Files:**
- Modify: `crates/freemapper-printrules/src/scale.rs` (`standard_enlargement`, `is_standard`, `ScaleError` texts, `allowed_scales` doc), `crates/freemapper-printrules/rules/iof-print.toml` (header comment about the table, sprint row note)
- Test: `crates/freemapper-printrules/src/scale.rs`

**Interfaces:**
- Consumes: `MapKind::scale_range`, `MapKind::symbol_enlargement` (Task 1).
- Produces: `standard_enlargement(kind, scale) -> Option<f64>`: the table row if there is one; else `kind.symbol_enlargement(scale)` when `scale` is in `kind.scale_range()`; else `None`. `is_standard` stays `false` for scales without a row. `symbol_factor` and `ScaleError` unchanged in shape; the error text names the range instead of the table (`1:500 to 1:8000`).

- [ ] **Step 1: Write failing tests:** `free_scale_inside_the_range_has_a_factor` (`symbol_factor(Sprint, 2000, 4000) == 0.5`… compute: enlargement at 2000 is 2.0, at 4000 is 1.0, so factor 0.5; `symbol_factor(Forest, 12000, 15000)` = `1.0 / 1.25`); `free_scale_outside_the_range_is_refused` (sprint 8001 → `MapScaleNotAllowed`, forest 25001 → `PrintScaleNotAllowed`); `free_scale_is_not_standard` (`!is_standard(Sprint, 2000)`); `table_rows_agree_with_the_formula` (every row with `standard == true` has `size_factor` equal to `kind.symbol_enlargement(scale)` within 1e-9).
- [ ] **Step 2:** `cargo test -p freemapper-printrules`. Expected FAIL.
- [ ] **Step 3:** Implement as in Interfaces. Error message names `kind.scale_range()`.
- [ ] **Step 4:** Tests pass; run `cargo test --workspace` in core.
- [ ] **Step 5:** Update core docs (user doc pair for the print rules, CHANGELOG pair), commit `feat(printrules): free scales inside the range of the map kind`. Release a core tag (`v0.39.0`) per the core's release process; later tasks pin it.

### Task 3: Engine accepts the range and scales sprint symbols (freemapper)

**Files:**
- Modify: `Cargo.toml` (core tag), `crates/freemapper/src/project.rs` (`MapKind::allowed_scales`, `check_scale`, `scale_note`, `symbol_set`, `symbol_enlargement`, `ProjectError`, `init_project` near line 823, load warning near line 595), `crates/freemapper/src/omap/symbol_set.rs` (sprint constructor), `crates/freemapper/src/measure.rs` (test loop at line 187)
- Test: `crates/freemapper/src/project.rs`, `crates/freemapper/src/omap/symbol_set.rs`, `crates/freemapper/src/measure.rs`

**Interfaces:**
- Consumes: Task 1 and 2 (pinned tag).
- Produces:
  - `MapKind::allowed_scales(self) -> &'static [u32]` keeps its name and means the usual scales (UI list).
  - `MapKind::scale_range(self) -> RangeInclusive<u32>` (delegates to the contract).
  - `pub enum ScaleClass { Usual, Unusual }`; `MapKind::check_scale(self, scale: u32) -> Result<ScaleClass, ProjectError>`: `Err(InvalidScale)` for 0, `Err(ScaleNotAllowed)` outside the range (field `allowed` holds `1:500 to 1:8000`), else the class. The sprint-3000 hint is deleted.
  - `ProjectError::UnusualScaleNotConfirmed { kind: &'static str, scale: u32 }`.
  - `init_project(…, scale_denominator: u32, accept_unusual_scale: bool, …)`: `Err(UnusualScaleNotConfirmed)` for an unusual scale without the flag, before anything is written.
  - `MapKind::symbol_enlargement`: sprint and forest delegate to the contract; schoolyard keeps `SCHOOL_SYMBOL_ENLARGEMENT`.
  - `SymbolSet::issprom_2019_enlarged(enlargement: f64) -> SymbolSet`: ISSprOM at 1:4000 enlarged like `isom_2017_2` does (reuse `enlarge_symbols`, set `georeferencing scale` to `round(4000 / enlargement)`, set `enlargement`); `MapKind::symbol_set` uses it for sprint (keeping `.with_sheet_symbols().with_walkable_area()`).
  - `scale_note`: sprint 5000 keeps `note-scale-outside-norm`; an unusual scale gets `note-scale-unusual` (new text key).

- [ ] **Step 1: Write failing tests** in `project.rs`: `check_scale_accepts_the_range_and_classes_it` (sprint 3000/4000/5000 → `Usual`; 2000 and 8000 → `Unusual`; 499, 8001 → `ScaleNotAllowed` whose message contains `1:500` and `1:8000`; forest 5000 and 25000 → `Unusual`; schoolyard 2000 → `ScaleNotAllowed`); `init_refuses_an_unusual_scale_without_confirmation` (error variant, project folder not created); `init_accepts_an_unusual_scale_with_confirmation`; `old_scales_load_without_a_warning`. In `symbol_set.rs`: `sprint_symbols_at_2000_are_twice_the_size` (line width of code 505.1 doubles; `enlargement() == 2.0`; map scale in the written XML is 2000). In `measure.rs`: extend the loop at line 187 to the range ends.
- [ ] **Step 2:** `cargo test -p freemapper project:: symbol_set:: measure::`. Expected FAIL.
- [ ] **Step 3:** Implement as in Interfaces; fix all callers of `check_scale` and `init_project` (compiler lists them; CLI and MCP callers get a temporary `false` that Task 4 replaces).
- [ ] **Step 4:** Grep the build modules for hard-coded base scales (`4000`, `15000`, `FOREST_BASE_SCALE`, `SCALE` consts in `build/conflicts.rs:870`, `build/training/mod.rs:1239`, `build/training/merge.rs:916`) and make each use `MapKind::symbol_enlargement(scale)` or the project scale. Add `build_runs_at_the_ends_of_the_range` using the offline fixture the existing `project.rs` build tests use: sprint 500 and 8000, forest 5000 and 25000 finish and write the expected georeferencing scale.
- [ ] **Step 5:** `cargo xtask ci` (without local mutants, per memory). Expected green.
- [ ] **Step 6: Commit** `feat: sprint and forest maps at any scale in the range of the kind`.

### Task 4: CLI and MCP (freemapper)

**Files:**
- Modify: `crates/freemapper-cli/src/main.rs:98-112,262-275` (help of `--scale`, new flag on `init` and `select`), `crates/freemapper-cli/src/mcp.rs:107-110,228-232,534` (tool descriptions, new parameter), `crates/freemapper-cli/src/errors.rs:110,149-170` (message for the range, new variant), `crates/freemapper-cli/src/text.rs` (catalog)
- Test: `crates/freemapper-cli/src/errors.rs`, `crates/freemapper-cli/tests/` (existing CLI and MCP tests)

**Interfaces:**
- Consumes: `check_scale`, `ScaleClass`, `ProjectError::UnusualScaleNotConfirmed`, `init_project(…, accept_unusual_scale, …)` (Task 3).
- Produces: `init --accept-unusual-scale` (bool flag); MCP `create_project` parameter `accept_unusual_scale: Option<bool>`; text keys `error-project-unusual-scale-unconfirmed` and `note-scale-unusual` in German and English; `error-project-scale-not-allowed` now names the range; `error-project-scale-not-allowed-enlarge` and `ENLARGE_HINT` deleted.

- [ ] **Step 1: Write failing tests:** `init_refuses_unusual_scale_without_flag` (exit code non-zero, stderr contains the notice in German and in English, folder absent); `init_with_flag_writes_the_scale`; MCP `create_project_requires_confirmation_for_unusual_scale` (error text identical to the CLI's; with `accept_unusual_scale: true` the project exists); `scale_error_names_the_range` (updates the assertions at `errors.rs:899-905` and `:1017`).
- [ ] **Step 2:** `cargo test -p freemapper-cli`. Expected FAIL.
- [ ] **Step 3:** Implement: flag and parameter passed through to `init_project`; help texts say `schoolyard 1000; sprint 500–8000 (usual 3000, 4000, 5000); forest 5000–25000 (usual 7500, 10000, 15000); other scales need --accept-unusual-scale`; both text keys in both languages; the notice after `init` for unusual scale uses `scale_note` (`main.rs:1297`, `mcp.rs:643`).
- [ ] **Step 4:** `cargo test -p freemapper-cli` passes; `cargo xtask texts` baseline does not grow.
- [ ] **Step 5: Commit** `feat(cli): unusual scales need --accept-unusual-scale`.

### Task 5: Area page and native GUI (freemapper)

**Files:**
- Modify: `crates/freemapper-cli/src/select.rs:530-575,880-900` (answer gets `scale_ranges`, body gets `accept_unusual_scale`), `crates/freemapper-cli/web/app.js:762-770,900` (`fillScales`, save body), `crates/freemapper-cli/src/select_page.rs`, `crates/freemapper-cli/src/gui.rs:2490-2510` (scale select), `crates/freemapper-cli/src/text.rs`
- Test: `crates/freemapper-cli/src/select.rs` (server tests), existing page or GUI test modules (`gui.rs` near line 6282)

**Interfaces:**
- Consumes: Task 3 and 4.
- Produces: JSON answer field `scale_ranges: { kind: [min, max] }` next to `allowed_scales` (usual list, unchanged name); save body field `accept_unusual_scale: bool`; text keys `page-scale-other`, `page-scale-unusual-notice`, `page-scale-confirm` in both languages.

- [ ] **Step 1: Write failing tests:** `scale_ranges_come_from_the_engine` (like `select.rs:1753` for `allowed_scales`); `save_refuses_an_unusual_scale_without_confirmation` (HTTP error carries the notice; with `accept_unusual_scale: true` the project is created); `save_refuses_a_scale_outside_the_range`; GUI model test: choosing "other" with 2000 on a sprint draft keeps the draft unconfirmed until the checkbox is set (extend the model near `set_draft_kind`).
- [ ] **Step 2:** `cargo test -p freemapper-cli`. Expected FAIL.
- [ ] **Step 3:** Web page: the scale `<select>` lists the usual scales and an entry "Other scale…"; choosing it shows a number input limited to the range of the kind, the notice text and a confirm checkbox; "Save" stays disabled until the checkbox is set; the checkbox state goes into the body. Native GUI: same behaviour with the existing `ui.select`, a number input and a checkbox. `fillScales` keeps a stored unusual scale selectable (as it does today for stored scales outside the table); paper-frame size at the chosen scale (`app.js:616`) works for any number.
- [ ] **Step 4:** Start `freemapper select` on a temp folder, pick sprint, choose other scale 2000, confirm, save; open `freemapper.toml`: `scale_denominator = 2000`. Repeat in the native GUI if the platform allows; otherwise the model test stands in and the report says so.
- [ ] **Step 5:** `cargo xtask ci`. Commit `feat(select): other scales on the area page and in the GUI, with confirmation`.

### Task 6: freemapper-print takes the new core (freemapper-print)

**Files:**
- Modify: `Cargo.toml` (core tag `v0.39.0`), print help and error texts that list print scales, docs pair for scales, CHANGELOG pair
- Test: `tests/` (existing scale and print tests)

**Interfaces:**
- Consumes: `freemapper_printrules::scale::standard_enlargement` and `symbol_factor` (Task 2).

- [ ] **Step 1: Write failing tests:** sprint map drawn at 1:2000 (sidecar and OOM written by Task 3, or a fixture of the same shape) printed at 1:2000 has symbol factor 1.0; printed at 1:4000 has 0.5; sprint at 1:8001 is refused with the range in the message; a standard-table print (sprint 4000 → 3000) is unchanged and not flagged as non-standard.
- [ ] **Step 2:** `cargo test`. Expected FAIL (map scale not in table) after the tag bump.
- [ ] **Step 3:** Bump the tag; adapt call sites if the compiler asks; the non-standard warning also fires for free scales (they have no table row).
- [ ] **Step 4:** `cargo xtask ci` in print passes. Commit `feat: print maps at any scale in the range of the map kind`.
- [ ] **Step 5:** `freemapper-courseplan` pins `v0.34.0`; do not bump it here. Note in the final report that courseplan stays on the old range until its next core bump.

### Task 7: Documentation and ADR (freemapper)

**Files:**
- Create: `docs/adr/NNNN-free-map-scales.md` (next free number; superseding ADR 0085 with the decisions of the spec, the formula and clamps, the option-A choice, and the cost: files at unusual scales are outside the norm), edit `docs/adr/0085-allowed-map-scales-per-kind.md` status line to `Superseded by NNNN`, `docs/adr/README.md` index row
- Modify: `README.md` and `README.en.md` (line "Schulhofkarten 1:1000, Sprintkarten 1:4000 …" and the options text), `docs/architecture.md` and its English pair (chapter on map kinds and scales), `docs/glossary*.md` (new terms: usual scale / gebräuchlicher Maßstab, unusual scale / ungebräuchlicher Maßstab), CHANGELOG.md and CHANGELOG.en.md

- [ ] **Step 1:** Write the ADR, then the doc edits in both languages; German texts plain per `unslop` and the feedback memory (“Durchlauf”, no “Stubs”).
- [ ] **Step 2:** `cargo xtask ci`. Expected green (doc parity, ADR index, changelog check, spelling of English docs, internal links).
- [ ] **Step 3:** Commit `docs: free map scales (ADR NNNN)`.

## Self-review against the spec

- Free ranges for sprint and forest: Tasks 1, 3. Usual scales suggested only, confirmation required: Tasks 3, 4, 5. Symbols by freemapper, no double enlargement: Tasks 1 to 3 and 6. ADR 0085 replaced: Task 7. Areas and rogaining out: Global Constraints.
- Spec item "left to the plan": clamp (My calls), flag name (My calls), range in contract (Task 1).
- Types: `ScaleClass`, `check_scale -> Result<ScaleClass, _>`, `init_project(…, accept_unusual_scale: bool, …)`, `scale_range`, `symbol_enlargement` are used with the same names in Tasks 3 to 6.
