# ADR 0280: Belgium as one adapter with three regions

Status: Accepted, 2026-12-22. Source: [docs/regions/belgium-reference.md](../regions/belgium-reference.md), checked
against the live services on 2026-12-22.

## Context

Belgium has no national geodata service. Flanders (Digitaal Vlaanderen), Brussels (UrbIS) and Wallonia (SPW) each run
their own services with their own projections and terms. All of them publish in Belgian Lambert 72 (EPSG:31370),
which the engine does not know, and only Flanders and Brussels give heights through a service.

## Decision

- One adapter `belgium` in `crates/adapters/be`, maps in UTM 31N for the whole country. The outline is the Belgian
  land boundary with the three regions as sub-outlines (OpenStreetMap, ODbL).
- Each region is its own source (`Territory`): Flanders from the WCS of the DHMV II, the WMS of the orthophoto and the
  GRB WFS; Brussels from the WCS and the vector WFS of UrbIS, asked in Lambert 72 because the server resamples UTM
  requests onto its own grid; Wallonia from the ArcGIS services of the SPW for orthophoto and PICC buildings.
- Lambert 72 is a Helmert transformation to ETRS89 (at most 0.13 m off the server of Flanders); Lambert 2008 is exact.
  No NTv2 grid is shipped.
- The terrain of Wallonia is a download by the person, as in Portugal: the SPW offers the MNT only as province ZIPs
  of 12 to 56 GB or as an area download in its basket. freemapper reads GeoTIFFs of any extent from one folder of the
  cache and stops without them, naming the area in Lambert 2008 and in degrees, the page and the folder.
- Land use always comes from OpenStreetMap (the GRB terrain objects are too sparse); buildings come from the service of
  the region, from OpenStreetMap across regions or when the service fails.
- A map area that touches two regions is refused for the rasters with the regions it touches. The credit line
  follows the region of the map.

## Consequences

- Brussels has no surface model; Wallonia has none either. Both maps have no nDSM.
- The rasters of Brussels and Wallonia need Float64 and ModelTransformation in the shared TIFF reader, which now
  has both.
- Open: the terms of the UrbIS rasters and of the SPW web services (credits are given meanwhile), point clouds, permit
  notes and maps across a region border.

## Addendum, 2026-12-24: large files of the Walloon terrain

The message of a missing terrain also recommended the files per province. The reader loaded every file whole and
stopped at 256 MiB of pixels, so no such file could be read.

- Of each file only the strips or tiles under the map are read (`decode_float_tiff_under`), so its size no longer
  matters. One strip or tile may still hold at most 256 MiB.
- The message names the area download only. The province ZIPs were never tried, and 12 to 56 GB are no
  sensible step for one map.
- A GeoTIFF that cannot be read is named with the reason instead of counting as missing.
