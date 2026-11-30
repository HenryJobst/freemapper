# 0220. Swiss rock, scree and boulders are map objects

Date: 2026-11-30
Status: Accepted, extends ADR 0210

## Context

ADR 0210 drew bare rock (214), stony ground (210) and boulder fields (208) of swissTLM3D as candidates of the terrain
layer, because the classes say what the ground is and not whether a face or a cliff lies in it, and left "a later step"
open. The land cover of swisstopo is surveyed data, and the terrain model of the same office shows the faces: freemapper
already traces rock faces in plan shape from the slope (206, ADR 0200).

## Decision

- Rock, scree and boulder fields of swissTLM3D are map objects (`open_land_class`: `map: true` for the three kinds), on every
  map kind the Swiss adapter serves. The German bare ground of ALKIS and the class without a kind stay no land use.
- A rock face of the terrain wins: `open_land_objects` takes the faces (`Cover::rock_faces`, the polygons of the landform kind
  `rock-face` in the map's CRS) and cuts them out of the three kinds. The face itself stays what it was, a candidate of the
  terrain layer (ADR 0200), so where a face lies the map is white until the mapper accepts it.
- `open_land_objects` bundles what lies over the land use into `Cover` (the OSM forest and the faces) because the function
  would take eight arguments otherwise.

## Consequences

- A map in the high mountains has its rock, scree and boulder fields on the map at once, where it had candidates to check.
  The orthophoto and the terrain remain the check; an area of the land cover that is wrong shows on the map now.
- The candidate layer of the terrain no longer holds these three kinds from swissTLM3D.
