# 0245. Spain: one adapter with the data of IGN and the Catastro

Date: 2026-12-07
Status: Accepted

## Context

Spain is the next country of issue #227 after France. IGN serves a terrain model and the PNOA orthophoto under
CC BY 4.0 without a key; the Dirección General del Catastro serves the buildings through an INSPIRE WFS under a
licence of its own. The probes and licence terms are in the [source reference](../regions/spain-reference.md).

## Decision

- One code adapter `spain` for mainland Spain and the Balearic Islands, with IGN rasters plus the cadastre buildings
  (approach B of the design). The Canary Islands (UTM 28), Ceuta and Melilla are outside. Maps use ETRS89 / UTM 29N,
  30N or 31N by their centre; freemapper requests the terrain in EPSG:25830 and resamples it into the zone of the map.
- Terrain from the 5 m WCS coverage as float ASCII (the GeoTIFF answer holds whole metres only), interpolated to the
  1 m grid. Every download warns that the source has 5 m cells. There is no surface model, so no nDSM.
- Buildings from the WFS in 300 m tiles, two requests a second, one retry per tile, duplicates removed by `gml:id`.
  Missing tiles give a warning with their share. The bulk ATOM files are not used: their host sends an incomplete
  certificate chain and would need pinned anchors (ADR 0023).
- Land use and paths come from the 16 regional Geofabrik extracts. The region is `Coverage::Rasters`, like Austria,
  because its buildings come from a service and its land use from OpenStreetMap.
- An empty cadastre is an error only where the area meets Navarre or the Basque Country, which keep foral cadastres;
  the run then warns once and takes the OpenStreetMap buildings. Elsewhere an empty answer is a field or a forest.
- The raw GML of the Catastro is never stored: its licence allows only transformed data to be passed on.
- Addresses are constants of the crate, as in France.

## Consequences

- No permit notes, point clouds or examples yet; `permits` refuses a map in Spain.
- Contours, hillshade and slope are coarser than elsewhere; small banks and knolls are lost.
- A 4 km × 4 km area takes close to 200 cadastre requests and several minutes.
- Portugal is deferred: it has no open terrain model service (the LiDAR models need a DGT account and cover the coast
  only). The findings are in the reference and on issue #227.
