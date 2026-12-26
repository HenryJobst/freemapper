# Emilia-Romagna Adapter Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline, autonomous). Steps use checkboxes.

**Goal:** Region adapter `emilia-romagna` for freemapper (#657).

**Architecture:** New crate `crates/adapters/it`, modelled on `crates/adapters/no` (guarded backend) and
`crates/adapters/pt` (land use as `AlkisSource`, buildings from OSM).

**Tech Stack:** Rust, `freemapper-sources` (`height_pieces`, `raster_fetch`, `warp`), WCS 1.0.0, WMS 1.3.0, ArcGIS REST.

**Spec:** `docs/superpowers/specs/2026-12-26-emilia-romagna-design.md`

## Global Constraints

- Only CC BY 4.0 services; no AGEA. No personal data in requests.
- The server drops clients that ask much at once: one request at a time, retries as `get_with_retries` does.
- Commits signed off with the session's attribution lines; one PR.

## Review Focus

- A map half on 0.5 m, half not: no step in the heights other than the data's, warning names the 5 m share.
- A box off a fine service (HTTP 404) or a TIFF without tiles: the next service is asked, no error.
- A fine service that fails (HTTP 5xx, dropped): error, not a silent 5 m map.
- No orthophoto over the map: the run goes on with a warning.
- More than 1000 land use polygons in the box: all pages are read.

### Task 1: Crate, region, terrain

**Files:** `crates/adapters/it/{Cargo.toml,data/emilia-romagna.geojson,src/lib.rs,src/emilia_romagna.rs,src/rasters.rs,tests/fixtures/}`;
`Cargo.toml`, `crates/freemapper/{Cargo.toml,src/adapters/mod.rs,src/project.rs}`,
`crates/freemapper-adapter-api/src/info.rs` (`Country::It`), `scripts/check.sh` (layer table).

**Produces:** `emilia_romagna::{register, register_with_hosts, EmiliaRomagna}`, id `emilia-romagna`, provider `rer`,
host `servizigis.regione.emilia-romagna.it`, CRS `Utm32`;
`rasters::read_terrain(fetcher, bbox) -> Result<(Raster<f32>, u32 /* permille at 5 m */), FetchError>`.

- [ ] Tests: `the_url_asks_the_grid_of_the_piece`; `zero_and_missing_tiles_are_no_height`;
  `a_404_leaves_the_piece_to_the_next_service`; `the_five_metre_model_fills_the_rest_bilinearly`;
  `a_failing_fine_service_is_an_error`; outline holds Bologna, Rimini, Piacenza and not Florence, Verona, Mantua.
- [ ] Fine services in order `dtm_comune_bo_2023, dtm_comune_mo_2024, dtmrer2025_26, dtmrer2023_24, dtmrer2022`
  (coverage `1`), 1000 px pieces; a piece is asked of the next only while it has empty cells.
  5 m: `dtm5x5`, coverage `DTM5X5_RDN32_RMD`, on the 5 m grid with one cell margin, `warp::sample` bilinear.
- [ ] `warning-terrain-coarse-rer-share` (`$percent`) in every `notes.ftl`.
- [ ] `cargo test -p freemapper-adapters-it`; commit.

### Task 2: Orthophoto

**Files:** `crates/adapters/it/src/{orthophoto.rs,rasters.rs}`.

- [ ] Check live: layer names, `TRANSPARENT=TRUE` PNG, CRS, licences of `rer2022_rgb`, `rer2025_26_rgb`
  (a service without CC BY 4.0 is left out).
- [ ] Tests: `newer_layers_lie_over_older_ones`; `a_full_piece_asks_no_further_service`;
  `uncovered_pixels_are_white_and_counted`; `no_image_at_all_drops_the_orthophoto_with_a_warning`.
- [ ] Order `bo_2023, mo_2024, rer2025_26, rer2023_24, rer2022`; written through
  `raster_fetch::fetch_orthophoto_with` to JPEG + `.jgw`; notes `warning-orthophoto-rer-share`,
  `warning-no-orthophoto`. Commit.

### Task 3: Land use

**Files:** `crates/adapters/it/src/land_use.rs`; `docs/regions/italy-reference.md` (class table).

- [ ] `LandUseSource: AlkisSource` on `.../geoags/rest/services/portale/uso_del_suolo/MapServer/8/query`
  (`f=geojson`, `outSR=25832`, `resultOffset` pages of 1000), object ids `IT.RER.USO2023.<OBJECTID>`,
  classes by the digits of `COD_TOT` (CORINE).
- [ ] Tests: `the_classes_become_the_land_use_the_map_draws`; `every_page_is_read`;
  `an_error_answer_is_an_error_with_its_text`. Commit.

### Task 4: Credits, docs, live run, PR

- [ ] Credit `© Regione Emilia-Romagna (CC BY 4.0), <day>`; Comune di Bologna / Modena named when their
  orthophoto or terrain is in the map.
- [ ] ADR, changelog DE+EN, manual DE+EN, README DE+EN, AGENTS.md, `supported states` texts, sbom, tests.json.
- [ ] `cargo fmt/clippy/test`, `scripts/check.sh`, `cargo mutants --in-place --in-diff`.
- [ ] Live maps (Bologna sprint, Apennine forest); look at previews.
- [ ] Fresh reviewer on the branch; PR; merge when CI is green.
