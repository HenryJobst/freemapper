# 0237. Vegetation from point clouds: candidates by default, on a layer of their own

Date: 2026-12-05
Status: Accepted, changes ADR 0105 and ADR 0156

## Context

The group `vegetation` was off in every profile, `full` included, because the point clouds are large (ADR 0105).
The user wants it by default.

## Decision

- Without a choice of its own the group goes to the candidates, in every profile and map kind. `off` keeps a fetch
  from loading the point clouds; `map` puts the areas on the map.
- The areas get a candidate layer of their own, `templates/candidates-laser-vegetation.omap`, so that they switch
  on and off apart from parks, trees and hedges.
- A region without point clouds says nothing, unless the user asked for the group.

## Consequences

The first map of an area in a region with point clouds downloads them: about 40 to 600 MB per km². This holds for
existing projects without a choice at their next fetch. A map a run keeps does not list the new layer; `--force`
or opening the template adds it.
