# 0215. Switzerland: Liechtenstein belongs to the adapter

Date: 2026-11-30
Status: Accepted, extends ADR 0208

## Context

swisstopo covers Liechtenstein with its terrain and surface models, the orthophoto, the point clouds and swissTLM3D (land cover
and buildings); the state border of Switzerland, which ADR 0208 embedded, leaves the principality out, so an area there was
refused as "outside the supported states". The Geofabrik extract of Switzerland leaves it out too: Vaduz lies in neither
the clipping polygon of `switzerland` nor the boundary. Liechtenstein has an extract of its own, 3.5 MB.

## Decision

- The boundary of the adapter is the border of Switzerland and that of Liechtenstein (Natural Earth 1:10 m, public domain,
  both in `data/switzerland.geojson`). Everything else stays: the one adapter, the one CRS (UTM 32, Liechtenstein lies at
  9.5° E), the swisstopo services and the credit `© swisstopo`.
- The adapter names a second OSM extract, `europe/liechtenstein/liechtenstein`, with its clipping polygon
  (`data/extract-liechtenstein.geojson`, from the poly file of Geofabrik) as `extract_boundary(1)`; the engine downloads it
  only for a map area that reaches into it.
- No adapter of its own and no new country: the area must still lie wholly in Switzerland or Liechtenstein.

## Consequences

- Trial in Vaduz (800 × 500 m): 273 buildings and 7 land use parts from swissTLM3D, the 3.5 MB extract of Liechtenstein for
  the paths, terrain, surface model and orthophoto from swisstopo.
- An area on the border reads both extracts.
- There are no permit notes for Liechtenstein, as for Switzerland.
