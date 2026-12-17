# ADR 0255: Sweden: the nDSM from the laser point clouds

Status: Accepted, 2026-12-16. Source: the measurement below.

## Context

A map of Sweden had no nDSM: the surface model of Lantmäteriet (Ythöjdmodell) has to be paid for. The classified
point clouds of Laserdata Skog are free and already downloaded for the vegetation.

Measured on two areas of about 500 m × 500 m in Stockholm, flown 2021-03-23 (Humlegården, a park; a wooded part of
Djurgården):

| | park | forest |
|---|---|---|
| returns per m² (first returns) | 4.2 (2.6) | 2.7 (1.2) |
| ground returns minus terrain model, median / 95 % within | 0.00 / 0.08 m | 0.00 / 0.10 m |
| empty cells at 1 m | 2.7 % | 9.3 % |
| share above 2 m: 1 m, empty cells filled | 54.1 % | 52.6 % |
| share above 2 m: 2 m cells | 63.0 % | 61.2 % |

Single crowns, avenues and buildings are clear at 1 m. A 2 m grid widens the crowns by about ten points.

## Decision

- `derive` takes the highest return of each 1 m cell as a height above the terrain model (bilinear at the return),
  without noise, synthetic and withheld points and the classes the provider leaves out. A cell without a return
  takes the highest of its eight neighbours; the fill does not spread further, so water stays empty.
- A raster backend asks for this with `HeightInput::PointClouds` as its surface model. Only Sweden does.
- The nDSM template and the tree cover of the training map follow from it as with a surface model.

## Consequences

- No download more than before. With `vegetation=off` there are no point clouds and so no nDSM.
- The flight is early spring: broadleaved trees are bare, and their crowns read thinner than in summer.
- A crown that the pulses went through entirely is missing. Do not read a single empty cell as a gap.
