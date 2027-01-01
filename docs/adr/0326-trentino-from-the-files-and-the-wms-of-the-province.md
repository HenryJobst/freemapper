# ADR 0326: Trentino from the files and the WMS of the province

Status: Accepted, 2027-01-01. Source: [docs/regions/italy-reference.md](../regions/italy-reference.md), checked
against the live services on 2027-01-01.

## Context

The Autonomous Province of Trento flew all of its area with LiDAR in 2014 and offers terrain and surface model
(ASCII grids of 0.5 m, one file per 500 m, 8 MB each), point clouds and an orthophoto of 2015 (TIFF files of 1 GB)
under CC BY 4.0. Its WMS serves the same orthophoto by section. It has no cloud optimised format and answers no
compressed transfer of the files.

## Decision

- The second adapter of `freemapper-adapters-it`, `trentino`, maps in UTM 32N, the projection of the data.
- Terrain and surface model: the files under the map area, downloaded whole (a range request is of no use for a
  text grid), averaged to 1 m and kept in the cache as Float32 GeoTIFF. A file name follows from its south-west
  corner, so no index is asked; HTTP 404 is a gap.
- Orthophoto: the WMS layer `stem:ecw-rgb-2015` at 0.2 m, not the TIFF files.
- Buildings, land use, streets and paths: OpenStreetMap. The building file of the province is of 2019.
- Point clouds and permit notes are later stages.

## Consequences

The first map of a place downloads about 32 MB per km² for each of the two models. The data are from 2014 and
2015: newer buildings and clearings are missing in the orthophoto and the surface model. South Tyrol, which has
other services, is an adapter of its own.
