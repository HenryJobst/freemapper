# ADR 0282: Finland, the nDSM from the laser points

Status: Accepted, 2026-12-23. Extends [ADR 0278](0278-finland-laser-point-clouds-by-map-sheet.md); the model is
[ADR 0255](0255-sweden-ndsm-from-laser-points.md).

## Context

The NLS publishes no surface model, so a map in Finland had no nDSM, and the run warned about it. Since ADR 0278 the
adapter loads laser point clouds for the vegetation. Sweden already builds its nDSM from such points (`HeightInput::PointClouds`).

## Decision

- `NlsRasters::fetch` no longer asks for a surface model and stores none (`surface = None`).
- `derive_inputs` names the point clouds as the surface model (`dsm = PointClouds`); the core rasterises the highest
  return per cell, subtracts the terrain and writes `templates/ndsm.png` and `data/tree-cover.tif`.
- Without recorded point clouds (`vegetation=off`) there is no nDSM, as before.

## Consequences

- The training map can draw parks yellow only where no trees stand, and the check prints show the nDSM.
- Points are thin (0.5 per m²): the nDSM is coarser than from a surface model. Checked on a map of Porvoo.
