# 0227. Maps without a terrain model

Date: 2026-11-30
Status: Accepted, extends ADR 0203 and ADR 0226

## Context

`derive` needed a terrain model for every map (`inputs.dtm?`), and everything built on it: hillshade, slope, relief,
contours, landforms, the nDSM, vegetation from point clouds. ADR 0226 prepared Thuringia, whose height server shows
only a maintenance page, and left a run to stop at the fetch. The state has a cadastre and an orthophoto that work,
and for a schoolyard or a sprint map the objects matter most. The other sources of heights are no way out: the
BKG DGM1 costs 8,000 EUR (DGM5 is for authorities only, DGM25 is too coarse for orienteering), checked on
2026-11-30. ADR 0203 did the same for the orthophoto: a region can have none, and the map says so.

## Decision

- `RasterBackend::has_terrain()` (default `true`). A backend that answers `false` has no terrain model; a backend
  that wraps another forwards the answer (`Estimating`, the guard of a manifest adapter). It is the one place that
  says so, for the fetch, `derive` and the sheet.
- `derive` of such a region writes the orthophoto and nothing that needs heights: no hillshade, slope, relief, nDSM,
  tree cover, rock seen from the photo (it feeds the cliffs), contours, landforms or vegetation. It removes what an
  earlier derive wrote of them, drops the stored contour interval and says so once in the warning `warning-no-terrain`.
  A project is fetched when it has tiles, a terrain model or an orthophoto (it was tiles or a terrain model).
- The export lists the templates that exist, so the map has no raster of heights. The sheet names the scale and no
  contour interval (`PeripheralInfo::contour_interval_m` is an `Option`); inventing one would be false. Stairs get
  the long side as their direction, as before the derive. The training map and the PDFs need no terrain.
- A forest map needs the terrain: its contours, cliffs and vegetation are the map. `fetch` stops it before any
  request with `ProjectError::TerrainRequired`, and `derive` stops a project whose kind became forest after the
  fetch. A sprint or schoolyard map goes on, with the warning.
- Thuringia uses it. `tlbg` fetches the orthophoto, drops any height record, and online asks the download host once
  for the description of the height data (the one address known). The answer is a warning: the maintenance page, the
  file served again but its tiles unreadable, or no answer. A failing orthophoto fails the fetch.
- The messages are in the English and German catalogs; the other languages take the English text until the machine
  drafts follow.

## Consequences

- Maps of other regions do not change: every other backend answers `true`, and no golden changed.
- A user of Thuringia gets a map from the objects and the photo, and no hint of terrain on it. The warning is the
  hint; README, manual and `AGENTS.md` say it.
- When the host serves the tiles, the reader replaces `has_terrain() == false`; no stored project needs a change.
- Not done: the other four country guards (`pl`, `cz`, `ch`, `at`) do not forward `has_terrain`, because the
  backends they wrap have terrain; a guard around a backend without terrain must forward it.
