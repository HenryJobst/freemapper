# ADR 0290: All Scottish LiDAR surveys, newest first

Status: Accepted, 2026-12-26, extends ADR 0231.

## Context

The adapter read only the Scottish Land LiDAR Programme (1 km tiles, 0.5 m). Elsewhere it fell back to the 50 m OS
Terrain 50, although the Scottish remote sensing portal holds earlier surveys of 0.5 m (phases 3 to 6, Outer
Hebrides) and 1 m (phases 1 and 2) in the same bucket (reported by a user).

## Decision

- `sources.toml` lists the surveys, newest first. A cell takes the first one with a height; the reading stops once
  the area is full. A tile that does not exist costs one request.
- The tile names follow the national grid: 1 km squares (programme), 5 km quarters (phases 3 to 6, Outer Hebrides),
  10 km squares (phases 1 and 2).
- The model is recorded as "Scottish Public Sector LiDAR DTM" with one credit for all surveys (Scottish Government,
  SEPA and Scottish Water). The portal gives all data under OGL v3, except the LAZ files of phase 2, which are not
  read. The credit of the single surveys has not been confirmed one by one.
- Left out: the Orkney survey of 2023 (uncompressed strips, which the range reader does not take; phases 1 and 2
  cover Orkney), the 25 cm files of the Outer Hebrides, the coastal and the HES surveys.

## Consequences

The heights can come from a survey flown in 2011. Terrain 50 stays the last resort.
