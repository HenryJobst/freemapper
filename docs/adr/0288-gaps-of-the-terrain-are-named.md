# 0288. Gaps of the terrain are counted and named

Date: 2026-12-24
Status: Accepted

## Context

A terrain model that held no height at all under the map stopped the run. One with a single height passed without a
word, although most of the map might have no contours, hillshade or slope. Only Sweden, Great Britain and Northern
Ireland said so. At the coast of Norway, at a border or where a survey is missing, the person learned it from
the map.

## Decision

- Every country counts the cells of the 1 m grid without a height after its last step (reprojection, filling of small
  voids, a coarser model below) and warns with the share: `warning-terrain-area-uncovered`. The count lies in
  `write_heights` and the warning in `fetch_area_heights`; Finland, Poland, Portugal, Spain, Great Britain and Northern Ireland
  call the same two helpers.
- The share is rounded to a tenth of a percent, and nothing is said when it rounds to zero.
- The sea counts too. The heights do not tell the sea from a missing survey, and a mask from another source would
  add a request and could be wrong itself. The text names the three reasons: sea, abroad, gap in the data.
- A map with gaps is still made. No share stops the run, except in Wallonia, where the person chose the files.
- The German states stay as they are: they name the missing tiles, and beyond a state border the area page and the
  run already say so. Sweden keeps its count by tiles. Spain counts
  what stays empty after its 5 m model filled the gaps (ADR 0251).

## Consequences

- Maps at the coast carry a warning on each run, also when nothing is wrong.
- The surface model is not counted: without it only the nDSM has a hole, and it often ends where the terrain does.
