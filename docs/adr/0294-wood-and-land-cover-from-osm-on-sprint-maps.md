# 0294. Wood and land cover from OSM on sprint maps

Date: 2026-12-27

## Status

Accepted, extends ADR 0069

## Context

A sprint map underlays the whole sheet with the walkable area (ADR 0069). Its woods, meadows and fields came from the
cadastre only; from OSM it took water, ways, parks and private ground. Where a region has no cadastre land use (Italy,
Norway, Great Britain and others), the hillside around a town showed as walkable ground. In the Brisighella example
OSM holds 2.5 ha of wood and 1.1 ha of farmland in 40 ha, and the map showed neither (issue #672). The reader of a
sprint map did not ask for OSM forest at all, so no rule change alone would have helped.

## Decision

- OSM forest (`landuse=forest`, `natural=wood`) is a map object 405 on sprint maps, cut to the area no land use of the
  cadastre covers. The cadastre keeps the lead, as for the open land of forest maps.
- Other land cover is a candidate, which the training map shows: grassland 401, heath and clearings 403, scrub 406
  (408 with `density=dense`), farmland 412. Private ground stays 520, because those rules come first.
- A garden tagged `garden:type=public` or `access=yes|public|permissive` is a 401 candidate like a park. Gardens
  without such a tag stay out: most of them are private yards.
- Café seating is a 714 candidate (ISSprOM names outside restaurant areas there; minimum 0.25 mm²), and the training map
  moves its corners onto a building wall closer than the 0.4 mm of a passage, parking above ground 501.10. A playground follows its surface (213 sand, 501.10
  paved) and is 401 without one. ISSprOM has no playground symbol; 541 of the school set stays on schoolyard maps.
- Drinking water (313) stays a candidate on a sprint map in every content profile, also with
  `water-features=map`: whether a tap stands out enough to be drawn shows only on site. The training map draws it.
- Cultivated land is 412, not 401. freemapper does not add 709, so the field is not marked as out of bounds.

Forest maps keep their rules for wood, grassland, heath and scrub. Farmland, which no rule named before, is now a
412 candidate there too.

## Consequences

Existing sprint maps get the wood with `run --force`. The download cache holds the OSM extract already; the project
data need a new fetch to hold the forest, which `run` does.

The map shows only what OSM holds. Green that is visible in the orthophoto and missing in OSM stays walkable ground
(issues #673 and #674). Without cadastre land use, out-of-bounds areas that OSM does not tag as private are missing
and have to be added on the ground.
