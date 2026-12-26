# Design: region adapter Emilia-Romagna (#657, part of #227)

Approved by the user on 2026-12-26.

## Intent

Schoolyard, sprint and forest maps of Emilia-Romagna from the open data of the region, the first Italian adapter.

## Goals

- Terrain for the whole region: 0.5 m LiDAR (read at 1 m) where the region has flown, the 5 m model elsewhere,
  with a warning that names the share of the map at 5 m.
- Orthophoto from the flights published under CC BY 4.0; where none covers the map, no orthophoto and a warning.
- Buildings and paths from OpenStreetMap; land use from the region's land use map (CC BY 4.0).

## Non-goals

No nDSM (no surface model service found), no point clouds, no permit notes (second stage), no DBTR cadastre
(booked extraction only).

## Anti-goals

No use of the AGEA orthophotos (restricted use). No silent 5 m terrain.

Changed after the first live map (2026-12-26): land use from OpenStreetMap too, not from the region (ADR 0289).

## Constraints

Sources checked 2026-12-26, all anonymous:

- WCS 1.0.0 `https://servizigis.regione.emilia-romagna.it/wcs/<name>`: `dtm_comune_bo_2023`,
  `dtm_comune_mo_2024`, `dtmrer2025_26`, `dtmrer2023_24`, `dtmrer2022` (coverage `1`, 0.5 m) and `dtm5x5`
  (coverage `DTM5X5_RDN32_RMD`, 5 m). CC BY 4.0. They answer in EPSG:25832. No NoData tag: a tile without data
  is left out of the TIFF, a cell without data inside a tile is exactly 0. A box off the coverage is HTTP 404.
- WMS `.../wms/<name>`: `comune_bo_2023_rgb`, `comune_mo_2024_rgb`, `rer2025_26_rgb`, `rer2023_24_rgb`,
  `rer2022_rgb`. The licences of the 2022 and 2025/26 orthophotos are checked before they are used.
- WFS `.../wfs/uso_del_suolo`, layer of the 2025 edition.
- OSM: Geofabrik `europe/italy/nord-est`.

## Approaches

1. Only 0.5 m terrain (preview-like): a third of the region without terrain. Rejected.
2. Coarse fallback with TINITALY 10 m: a second provider and worse than the region's own model. Rejected.
3. **Chosen:** the region's 0.5 m services with the region's 5 m model below them, as Spain does with its 5 m model.

## Design

- Crate `crates/adapters/it`, adapter `emiliaromagna`, country `it`, maps in UTM 32N, outline from OSM.
- Terrain on the 1 m grid: the fine services in the order above (newest first) fill the cells that are still
  empty; what stays empty comes from the 5 m model, read at its own grid and interpolated bilinearly.
  A cell of exactly 0 counts as empty (a real height of exactly 0.000 m in a float LiDAR grid is not a case).
- Orthophoto at 0.2 m: the WMS layers newest first, transparent PNG, laid over each other until no pixel is
  empty. Empty pixels stay white and a warning names their share; with nothing at all, no orthophoto.

## Left to the builder

Names, tests, the mapping of the land use classes, piece sizes.
