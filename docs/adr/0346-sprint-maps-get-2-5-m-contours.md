# ADR 0346: Sprint maps get 2.5 m contours

Date: 2027-01-02

Status: Accepted, changes the sprint interval of ADR 0116

## Context

freemapper drew the contours of a sprint map every 2 m. ISSprOM 2019 (section 3.2 and symbol 101) allows 2 m or
2.5 m, and 5 m in very steep terrain. 2.5 m is the usual interval for sprint maps (issue #774).

`derive` recorded an interval only when it was not the map kind's. Every sprint project made so far therefore has
2 m contours without a record, and freemapper-print takes 2 m for a sprint map that names none.

## Decision

* `MapKind::contour_interval_m` is 2.5 m for a sprint map. Schoolyard (1 m) and forest maps (5 m, in flat land
  2.5 m, in steep land 10 m) stay as they are.
* A file without an interval keeps its meaning, 2 m for a sprint map (`MapKind::unrecorded_contour_interval_m`).
  `derive` records every other interval, so a new sprint project has `[contours] interval_m = 2.5`.
* A sprint project without an interval of its own whose stored contours lie at 2 m keeps 2 m in the next `derive`.
  Otherwise a finished map that a run keeps would have 2 m contours beside a record of 2.5 m, and the sheet of
  freemapper-print would name the wrong interval. `--contour-interval 2.5` changes such a project.

## Consequences

Index contours are every fifth line, so every 12.5 m. The search for knolls, depressions, banks and cliffs does not
depend on the interval. The sister programs need no change. The sprint examples keep 2 m until they are rebuilt; their
folders hold no stored contours, so a rebuild takes 2.5 m.
