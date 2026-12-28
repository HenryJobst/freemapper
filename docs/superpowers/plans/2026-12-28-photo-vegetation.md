# Photo Vegetation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A sprint map can, per project and only on request, get wood, open land and vineyards estimated from its orthophoto by a model, as a candidate layer and optionally on the training map (#674).

**Architecture:** `fetch` puts the ONNX model into the cache, `derive` runs it over `templates/orthophoto.jpg` with `tract` and writes a class raster, `export` turns the raster into candidate objects where nothing else is known. Without the setting no code path, download or file changes.

**Tech Stack:** Rust, `tract-onnx` 0.23.12, `sha2`.

**Spec:** [2026-12-28-aerial-model-design.md](../specs/2026-12-28-aerial-model-design.md)

## Global Constraints

- Default `off`: no download, no new file, no new template; goldens and examples stay byte for byte.
- Sprint maps only. Other kinds refuse the setting with a message.
- Never on the base map. Training map only with `training`.
- `rust-version` 1.89 → 1.91 (needed by `tract` 0.23).
- Model: `freemapper-photo-flair-r34.onnx`, 97 748 840 bytes, SHA-256 `c7d19b6b7e3864ae1fba5966c85d4c3c269d1c226cd1f880d15c909d73ffc4b7`, source IGN `FLAIR-INC_rgb_15cl_resnet34-unet`, Etalab 2.0.
- Inference: 0.2 m per pixel; tile 512, step 384, margin 64, reflected at the edge; input `x` = (RGB − [105.08, 110.87, 101.82]) / [52.17, 45.38, 44.00]; output `y` 19 channels, softmax.
- Classes (0-based channels): wood [5,6,7] → 405; open [9,10,11] → 401; vineyard [8] → 414. A class counts where its summed probability ≥ 0.6.
- Minimum patch 100 m² on the ground.
- Tag `freemapper:source=photo-model`.
- English code, glossary terms first in `docs/glossary.md`; every message key in every `i18n` language; changelog under [Unveröffentlicht]/[Unreleased].
- One PR for all tasks, label `all-systems`. Merge only after the user has seen the Brisighella result.

## Review Focus

- No orthophoto (Ferrara) or one with white no-data areas: a warning, no patches on the white.
- `--offline` without the model in the cache: a warning naming the file, the map is written.
- A half or wrong download: rejected by SHA-256, removed, not used on the next run.
- Setting switched back to `off` on an existing project: layer file, template entry and raster go away on the next export.
- The largest allowed area (4 km × 4 km, about 2 700 tiles, 20 min): progress lines, and a stop from the window or MCP takes effect between tiles.

---

### Task 1: The project setting

**Files:** Modify `crates/freemapper/src/project.rs`, `crates/freemapper-cli/src/main.rs`, `crates/freemapper-cli/src/mcp.rs`.

**Interfaces:** Produces `pub enum PhotoVegetation { Off, Candidates, Training }` (serde lowercase, `Default = Off`), field `ProjectFile::photo_vegetation` (skipped when `Off`), `pub fn set_photo_vegetation(dir: &Path, value: PhotoVegetation) -> Result<ProjectFile, ProjectError>`, `ProjectError::PhotoVegetationKind(MapKind)`.

- [ ] Tests in `project.rs`, after `the_map_language_is_saved_and_kept_out_of_a_default_project`: `the_photo_setting_is_saved_and_kept_out_of_a_default_project` (set `Candidates`, reload equal; set `Off`, the TOML has no `photo_vegetation`), `a_forest_map_refuses_the_photo_setting` (`Err(PhotoVegetationKind(Forest))`, file unchanged).
- [ ] Implement like `set_map_language`.
- [ ] CLI `--photo-vegetation off|candidates|training` on `init`, `derive`, `run`; MCP parameter `photo_vegetation` on `create_project` and `start_pipeline`; tests as `the_map_language_of_a_call_is_saved_in_the_project`.
- [ ] `cargo test --workspace --locked`, commit.

### Task 2: The model runs

**Files:** Create `crates/freemapper/src/derive/photo_model.rs`, `crates/freemapper/tests/data/tiny-photo-model.onnx`, `scripts/photo-model.py` (export of the IGN weights, loaded with `weights_only=True`, and of the tiny test model: one 1×1 convolution 3→19 with fixed weights that make red → wood, green → open, blue → vineyard). Modify `Cargo.toml`, `crates/freemapper/Cargo.toml`, `deny.toml` if needed, `docs/sbom.cdx.json`.

**Interfaces:** Produces `pub enum PhotoClass { Wood, Open, Vineyard }`, `pub struct PhotoModel`, `PhotoModel::load(path: &Path) -> Result<Self, DeriveError>`, `PhotoModel::classify(&self, photo: &image::RgbImage, progress: &mut dyn FnMut(Note), cancelled: &dyn Fn() -> bool) -> Result<image::GrayImage, DeriveError>` (same size; 0 nothing, 1 wood, 2 open, 3 vineyard).

- [ ] Tests with the tiny model: `colours_become_their_classes` (600×600 image in three stripes), `a_picture_larger_than_one_tile_has_no_seam` (1000×900 of one colour, all pixels equal), `white_no_data_stays_empty` (all 255 → all 0), `a_stop_ends_between_tiles`.
- [ ] Implement; pixels with every channel ≥ 252 or ≤ 3 are 0.
- [ ] Raise `rust-version`; `cargo deny check`, `scripts/check.sh doc msrv`, `scripts/check.sh sbom --fix`; commit.

### Task 3: The model in the cache

**Files:** Create `crates/freemapper/src/sources/photo_model.rs`. Modify `crates/freemapper/src/project.rs` (fetch), the download estimate, `crates/freemapper/src/sources/` module list.

**Interfaces:** Produces `pub const MODEL_URL: &str = "https://github.com/HenryJobst/freemapper/releases/download/models/freemapper-photo-flair-r34.onnx"`, `pub fn model_path(cache: &Cache) -> PathBuf` (`<cache>/models/`), `pub fn fetch_model(cache: &Cache, fetcher: &dyn Fetcher, offline: bool, progress: &mut dyn FnMut(Note)) -> Result<Option<PathBuf>, FetchError>` (`Ok(None)`: offline and not there).

- [ ] Tests with a fake fetcher: `a_present_model_is_not_downloaded_again`, `a_wrong_checksum_removes_the_file`, `offline_without_a_model_is_none`, `a_project_without_the_setting_asks_nothing`.
- [ ] Implement with `download_to` (limit 110 MB) into a `.part` file, check, rename; hosts allowed as in `freemapper-cli/src/corrections.rs` (GitHub release redirect).
- [ ] The estimate lists the model (98 MB) when the setting is on and the file is missing. Commit.
- [ ] **User step:** publish the release `models` with the ONNX file and `NOTICE` (IGN, Etalab 2.0). Publishing needs the user's yes.

### Task 4: Derive the class raster

**Files:** Modify `crates/freemapper/src/project.rs` (`derive_project_cancellable`, after the orthophoto), `derive/mod.rs`.

**Interfaces:** Produces `pub(crate) const PHOTO_COVER_RELPATH: &str = "data/photo-cover.tif"` with world file, 2 m cells, values as in Task 2 (majority of the 0.2 m pixels).

- [ ] Tests: `the_photo_cover_is_written_in_cells_of_two_metres`, `without_an_orthophoto_the_run_warns_and_goes_on`, `without_the_model_the_run_warns_and_goes_on`, `switching_off_removes_the_raster`.
- [ ] Implement: resample the orthophoto to 0.2 m, `classify`, reduce, write. Message keys `warning-photo-no-orthophoto`, `warning-photo-no-model`, `progress-photo-model`. Commit.

### Task 5: Objects, layer and training map

**Files:** Create `crates/freemapper/src/build/photo_cover.rs`. Modify `project/export.rs`, `layers.rs`, `project.rs`.

**Interfaces:** Produces `pub fn photo_objects(cover: &Raster<u8>, known: &[MapObject], residential: &[Polygon<f64>], tree_cover: Option<&Raster<f32>>, georef: &Georeferencing, symbols: &SymbolSet) -> Vec<MapObject>`; `StarterDocuments::photo: Vec<MapObject>`; layer name `photo`, file `templates/candidates-photo.omap`, outline of the map area first, hidden, 70 %. Not part of `CandidateLayer::ALL`.

- [ ] Tests: `a_wood_patch_becomes_405_with_the_photo_source`, `where_an_area_is_known_the_photo_adds_nothing` (the walkable base fill does not count as known), `nothing_inside_residential_land`, `trees_of_the_height_model_keep_open_land_out`, `patches_below_100_m2_are_left`, `off_leaves_the_map_documents_unchanged`, `only_training_puts_them_on_the_training_map`.
- [ ] Implement; outlines with `derive::vegetation::outlines` per class (a mask raster per class); known areas rasterized with `build::geometry::object_polygon` and cut out before outlining.
- [ ] Template entry, `list_layers`, OCAD candidates, check print, `ATTRIBUTION.txt` line "Vegetation estimated from the orthophoto with a model of IGN (FLAIR, Etalab 2.0)". Switching off removes the file. Run the goldens: unchanged. Commit.

### Task 6: Area page

**Files:** Modify `crates/freemapper-cli/src/select.rs`, `select_page.rs`, `select_run.rs`.

- [ ] Tests beside those for `open_sources_only`: the state answers `photo_vegetation`; absent in the request keeps the saved value; a forest project with a value is refused.
- [ ] Select field with three values, hint "beim ersten Mal 98 MB, geschätzte Flächen, im Gelände prüfen", disabled for other kinds; texts in every language. Commit.

### Task 7: Window

**Files:** Modify `crates/freemapper-cli/src/gui.rs`.

**Interfaces:** field `photo_vegetation: PhotoVegetation` beside `open_sources` in the terrain settings.

- [ ] Tests as for `open_sources`: the model takes the project's value and saves a change.
- [ ] Combo box with the same texts, disabled for other kinds. Check once by hand on screen. Commit.

### Task 8: Docs and try on Brisighella

**Files:** `docs/manual/de.md`, `en.md` (with new screenshots of the area page), `AGENTS.md` (an assistant asks before switching it on), `README.md`, `README.en.md`, `docs/adr/0297-vegetation-from-the-orthophoto-with-a-model.md`, ADR index, `CHANGELOG.md`, `CHANGELOG.en.md`, `docs/glossary.md`, `docs/tests.json`.

- [ ] Write; run unslop and humanizer on user texts; say when it helps and when not (heights, bare trees, vineyards in spring, olives).
- [ ] `scripts/check.sh`, `cargo fmt`, `clippy -D warnings`, full tests.
- [ ] Build Brisighella with `training`, show the user the layer and the training map, adjust 0.6 and 100 m² if asked.
- [ ] PR with `all-systems`; merge after the user's okay. Website only with the release.
