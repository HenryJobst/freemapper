# 0214. Closed ground from the Mapper tables

Date: 2026-11-30
Status: Accepted, extends ADR 0073

## Context

The tables `OSM-ISSprOM 2019.crt` and `OSM-ISOM 2017-2.crt` of OpenOrienteering Mapper draw `landuse=residential|commercial|industrial`
as 520, `landuse=military` as 709 (sprint) or 520.2 (forest) and `amenity=prison` as 709 or 520. PR #229 left these rules out
(issue #231): on a sprint map in a town almost all land is residential, so the layer `candidates-out-of-bounds` would fill up with
ground a runner crosses. Land that is shut already was 520 through `access=private|no` (ADR 0073).

## Decision

- `landuse=military` and `amenity=prison` become area candidates: 709 on a sprint map, 520.2 and 520 on a forest map. They come
  before the private-area rules, so a military area with `access=no` stays 709. The schoolyard map has no use for them.
- Residential land, and commercial or industrial land without `access=private|no`, stay without a rule. Commercial and industrial land
  with `access=private|no` is 520 on both map kinds, as before (the forest map takes the sprint code).
- The layer of 709 is `candidates-out-of-bounds`, like 520. Only the assignment of tags to symbols comes from Mapper; no code does.
- The permit notes name the operator of a prison (`amenity=prison` in the list of operated places); `landuse=military` was there.

## Consequences

- Barracks, training areas and prisons show as candidates to check. A map in a town stays as quiet as before.
- 709 is a symbol of the course-setting set; on the map it is only a candidate, the person moves it into the map after checking.
- `landuse=residential` with a fence and a sign stays a task for the person, or for `access` in OSM.

Source: issue #231, PR #229, OpenOrienteering Mapper (GPL-3.0-or-later).
