# ADR 0303: Public cemeteries from OpenStreetMap are lawn candidates

Date: 2026-12-30

Status: Accepted, extends ADR 0073

## Context

A cemetery came onto a sprint map from OpenStreetMap only with `access=private|no` (520). A public
`amenity=grave_yard` stayed walkable ground and `landuse=cemetery` appeared in no rule, so such a
place was not marked at all (#687; All Saints Graveyard in Oakham, about 6000 m²). The cadastres
of Germany and Poland already give cemeteries as a lawn candidate 401 (ADR 0194).

## Decision

- `landuse=cemetery` and `amenity=grave_yard` are an area candidate 401 on sprint maps and, like a
  park, nothing (`-`) on forest maps. A private one stays 520: the private rules come first.
- It stays a candidate, never on the base map. ISSprOM leaves it to the local rule whether a
  cemetery may be entered, so the person checks on site. Graves and paths inside are not mapped.
- Where a cadastre gives the cemetery, the objects of both lie on top of each other in the
  candidate layer, as for every other land cover that OSM and a cadastre both give.

## Consequences

- Sprint maps show more candidate areas in towns with cemeteries; schoolyard maps are unchanged.
