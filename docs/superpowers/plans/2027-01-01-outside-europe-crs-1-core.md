# NZTM2000 in freemapper-core Implementation Plan (1 of 3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** freemapper-core 0.59.0 knows NZTM2000 (EPSG:2193) as a map CRS: projection, CRS text, contract, OCAD reader.

**Architecture:** One more fixed variant of `Crs` on the existing Transverse Mercator code; the readers and the contract learn its EPSG code and OCAD grid code.

**Tech Stack:** Rust, the workspace in `~/Documents/gitrepos/freemapper-core` (read its `CLAUDE.md` first).

**Spec:** `docs/superpowers/specs/2027-01-01-outside-europe-crs-design.md` in freemapper (branch `docs/outside-europe-crs`).

Plans 2 (frame type in freemapper, no behaviour change) and 3 (NZTM2000 frame up to a full map run) are written after
the release of this plan, against the released API.

## Global Constraints

- NZTM2000: GRS80, latitude of origin 0°, central meridian 173° E, scale 0.9996, false easting 1 600 000 m, false northing 10 000 000 m, EPSG:2193, OCAD grid code 19000.
- NZGD2000 is treated as equal to WGS84.
- `Crs::for_position` does not change.
- Work in a worktree under `.worktrees/<branch>` (branch `feat/nztm2000`), never force-push, push `main` to `github` and `origin`.
- ADRs and code comments in English; `CHANGELOG.md` and `CHANGELOG.en.md` under Unveröffentlicht/Unreleased, per crate.
- Before every push: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`, `bash scripts/check.sh`.

## Review Focus

- A longitude past the antimeridian (Chatham Islands, -176.5) projects like 183.5, not 350° away. Test in Task 1.
- The southern hemisphere: grid convergence keeps OOM's sign (true north to grid north). Test in Task 1.
- Easting and northing swapped: EPSG lists 2193 northing first, `Crs` is easting first. Test values in Task 1.
- A CRS text with trailing rubbish (`EPSG:2193x`) is refused, not read as NZTM. Test in Task 2.
- A neighbouring code (2194, 4167) is refused by reader, contract and OCAD table. Tests in Tasks 2 and 3.

---

### Task 1: `Crs::Nztm2000`

**Files:**
- Modify: `crates/freemapper-georef/src/crs.rs`, `crates/freemapper-georef/src/tm.rs`, `crates/freemapper-georef/src/lib.rs` (crate doc)

**Interfaces:**
- Produces: `Crs::Nztm2000`; `TransverseMercator::nztm2000() -> TransverseMercator`; `Crs::utm_zone(self) -> Option<u8>` (`None` for NZTM2000); `Crs::epsg`/`from_epsg` cover 2193.

- [ ] **Step 1: Write the failing tests** (in `crs.rs`; values from PROJ, `cs2cs EPSG:4167 EPSG:2193`)

```rust
#[test]
fn nztm2000_matches_proj() {
    for (lat, lon, e, n) in [
        (-41.2865, 174.7762, 1_748_735.5531, 5_427_916.4789),
        (-36.8485, 174.7633, 1_757_209.2535, 5_920_482.8089),
        (-45.8742, 170.5036, 1_406_262.1590, 4_916_899.0331),
        (-41.0, 173.0, 1_600_000.0, 5_461_242.9382),
    ] {
        let p = Crs::Nztm2000.forward(LatLon { lat, lon });
        assert!((p.easting - e).abs() < 0.001 && (p.northing - n).abs() < 0.001, "{p:?}");
        let back = Crs::Nztm2000.inverse(p).unwrap();
        assert!((back.lat - lat).abs() < 1e-9 && (back.lon - lon).abs() < 1e-9, "{back:?}");
    }
    assert_eq!(Crs::Nztm2000.epsg(), 2193);
    assert_eq!(Crs::from_epsg(2193), Some(Crs::Nztm2000));
    assert_eq!(Crs::from_epsg(2194), None);
    assert_eq!(Crs::Nztm2000.utm_zone(), None);
}

#[test]
fn nztm2000_across_the_antimeridian() {
    let west = Crs::Nztm2000.forward(LatLon { lat: -43.9, lon: -176.5 });
    let east = Crs::Nztm2000.forward(LatLon { lat: -43.9, lon: 183.5 });
    assert!((west.easting - east.easting).abs() < 0.001, "{west:?} {east:?}");
    assert!((west.northing - east.northing).abs() < 0.001, "{west:?} {east:?}");
}

#[test]
fn convergence_in_the_southern_hemisphere_follows_true_north() {
    for lon in [170.5, 175.5] {
        let p = LatLon { lat: -41.0, lon };
        let a = Crs::Nztm2000.forward(p);
        let b = Crs::Nztm2000.forward(LatLon { lat: p.lat + 1e-4, lon });
        let true_north = (b.easting - a.easting).atan2(b.northing - a.northing).to_degrees();
        assert!((Crs::Nztm2000.convergence_deg(p) + true_north).abs() < 1e-4);
    }
}
```

- [ ] **Step 2:** `cargo test -p freemapper-georef` fails: no variant `Nztm2000`.
- [ ] **Step 3:** Add the variant, `TransverseMercator::nztm2000()` and the arms. `epsg()` becomes a `match` (no `25800 + zone`). Change the existing `utm_zone` assertions to `Some(zone)`. The crate doc and the doc of `Crs` name zones 28N to 36N and NZTM2000.
- [ ] **Step 4:** `cargo test -p freemapper-georef` passes.
- [ ] **Step 5:** Commit `feat(georef)!: NZTM2000 as a map CRS; utm_zone returns Option`.

### Task 2: the CRS text

**Files:**
- Modify: `crates/freemapper-georef/src/tm.rs` (`utm_from_crs`, module doc)

**Interfaces:**
- Consumes: `TransverseMercator::nztm2000()`.
- Produces: `utm_from_crs` returns it for `EPSG:2193` and `+init=epsg:2193`. The name stays; the doc says "UTM or NZTM2000".

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn utm_from_crs_reads_nztm2000() {
    let nztm = TransverseMercator::nztm2000();
    assert_eq!(utm_from_crs("EPSG:2193"), Some(nztm));
    assert_eq!(utm_from_crs("+init=epsg:2193"), Some(nztm));
    for spec in ["EPSG:2193x", "EPSG:2194", "EPSG:4167"] {
        assert_eq!(utm_from_crs(spec), None, "{spec}");
    }
}
```

- [ ] **Step 2:** `cargo test -p freemapper-georef utm_from_crs` fails.
- [ ] **Step 3:** Handle 2193 before the `code / 100` match. `+proj=tmerc` texts stay unread.
- [ ] **Step 4:** The test passes; `cargo test -p freemapper-course` still passes (`fit.rs` uses the function).
- [ ] **Step 5:** Commit `feat(georef): read the CRS text of NZTM2000`.

### Task 3: contract and OCAD reader

**Files:**
- Modify: `crates/freemapper-contract/src/check.rs`, `crates/freemapper-omap/src/ocd/strings.rs`

**Interfaces:**
- Produces: the contract accepts `crs = 2193`; `epsg_of_grid_code(19000) == Some(2193)`.

`freemapper-omap` belongs to the freemapper-print session: tell it over SendMessage before this task.

- [ ] **Step 1: Write the failing tests.** In `check.rs`:

```rust
#[test]
fn nztm2000_is_valid_map_coordinates_and_its_neighbour_is_not() {
    let map = test_map(1000, "+init=epsg:2193", &good_parts());
    assert_eq!(rules(&map, &sidecar_with("crs", "crs = 2193")), []);
    let map = test_map(1000, "+init=epsg:2194", &good_parts());
    assert_eq!(rules(&map, &sidecar_with("crs", "crs = 2194")), [Rule::CrsKnown]);
}
```

In `strings.rs`, add `(19000, 2193)` to the table of `epsg_code_gives_crs_spec` and `b"\ti19001"` to its unknown codes.

- [ ] **Step 2:** `cargo test -p freemapper-contract -p freemapper-omap` fails in both.
- [ ] **Step 3:** The contract check is "in `CRS_CODES` or 2193"; the doc of `Rule::CrsKnown` says so. Table arm `19000 => Some(2193)` (OpenOrienteering's grid table: `NewZealand = 19`, zone 0).
- [ ] **Step 4:** Both crates pass.
- [ ] **Step 5:** Commit `feat(contract,omap): accept NZTM2000`.

### Task 4: ADR, documents, pull request

**Files:**
- Create: `docs/adr/0070-nztm2000-as-a-map-crs.md`
- Modify: `docs/adr/README.md`, `docs/glossary.md`, `CHANGELOG.md`, `CHANGELOG.en.md`, `docs/tests.json`, `README.md`, `README.en.md` (badges)

- [ ] **Step 1:** ADR 0070: a fixed variant, not a parameterised projection (reason and revisit condition from the spec); `utm_zone` returns `Option`; NZGD2000 taken as WGS84.
- [ ] **Step 2:** Glossary row "NZTM2000 / NZTM2000" (New Zealand's national grid, EPSG:2193, `Crs::Nztm2000`). Changelog under "Geändert"/"Changed": apps that call `utm_zone` handle `None`. Run `unslop` and `humanizer` on the new texts.
- [ ] **Step 3:** `bash scripts/check.sh tests --fix && bash scripts/badges.sh`, then the gates of the Global Constraints; all pass.
- [ ] **Step 4:** Commit, push, pull request; CI and contract gate green; squash merge; `main` to `github` and `origin`; CI on `main` green.

### Task 5: release 0.59.0

**Files:**
- Modify: `Cargo.toml` (`[workspace.package] version`), `Cargo.lock`, both changelogs

- [ ] **Step 1:** Check with ListAgents that no other session is releasing core.
- [ ] **Step 2:** Version 0.59.0, `cargo update -w`, date the changelog sections, `bash scripts/check.sh` passes.
- [ ] **Step 3:** Commit `chore(release): 0.59.0`, annotated tag `v0.59.0`, push `main` and the tag to `github` and `origin`.
- [ ] **Step 4:** Tell the sessions of freemapper-print and freemapper-courseplan the version; they need no change.
