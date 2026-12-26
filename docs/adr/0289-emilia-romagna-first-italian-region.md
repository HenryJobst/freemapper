# ADR 0289: Emilia-Romagna, the first Italian region

Status: Accepted, 2026-12-26. Source: [docs/regions/italy-reference.md](../regions/italy-reference.md), checked against
the live services on 2026-12-26.

## Context

Italy has no national source of fine heights; each region publishes its own (#227). Emilia-Romagna has 0.5 m LiDAR
for about two thirds of its area as open WCS (Bologna and Modena flown on their own), a 5 m model of the whole region,
orthophotos of single flights under CC BY 4.0, a land use map of 2023, and a topographic database (DBTR) that is only
handed out as booked extracts. The AGEA orthophotos cover the whole region but are of restricted use.

## Decision

- One adapter per region in the crate `freemapper-adapters-it`; the first is `emiliaromagna`, maps in UTM 32N.
- Terrain: the 0.5 m services newest first, read at 1 m; the empty cells come from the 5 m model, bilinear, and a
  warning names their share, as with the 5 m model of Spain. TINITALY (10 m) is not used.
- Orthophoto: the CC BY 4.0 flights laid over each other, newest on top. No AGEA. Where nothing covers the map the
  template is white, without any pixel the map has no orthophoto; both are said.
- Buildings, land use, streets and paths: OpenStreetMap, as in Norway. The land use map of the region (2023) was built
  in and dropped after the first live map: a region with a cadastre draws its streets from the land use, and this map
  holds no street areas of use (roads and railways are each one multipolygon over the whole region, 1.75 million
  vertices for the railway), so the streets of a sprint map came out olive green.
- No surface model (no service found), no point clouds and no permit notes in this stage.

## Consequences

The embedded outline holds a strip of sea off the coast, as the outline of France holds its territorial waters:
without it a map of a beach counted as one across a country border. Cells without any height are named in a warning.

Where the 0.5 m and the 5 m model meet, they differ by a few decimetres, which shows as a fine seam in the hillshade.
The warning of a map without an orthophoto now says “for this map area” for every region.

A map in the gaps of the 0.5 m surveys has coarse contours and hillshade; knolls and banks are lost there. A map off
the open flights (Ferrara, for one) has no orthophoto. The server closes connections of a client that asks much at once;
freemapper asks one request at a time.
