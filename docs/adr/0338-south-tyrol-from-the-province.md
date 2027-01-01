# ADR 0338: South Tyrol from the WCS and the WMS of the province

Status: Accepted, 2027-01-01. Source: [docs/regions/italy-reference.md](../regions/italy-reference.md), checked
against the live services on 2027-01-01.

## Context

The Autonomous Province of Bozen serves terrain and surface model by a WCS (CC0): 2.5 m for the whole province,
0.5 m for the settled areas, with -9999 elsewhere. Its grids start at a quarter of a metre. The surface model is
called "DigitalElevationModel". A WMS serves the orthophoto of 2023 for the whole province (CC BY 4.0). No
automatic download of point clouds was found.

## Decision

- The third adapter of `freemapper-adapters-it`, `southtyrol`, maps in UTM 32N.
- Terrain and surface model: the WCS, asked for the map area in pieces of 1 km and sampled bilinearly onto the 1 m
  grid. The cells without a height in the 0.5 m model come from the 2.5 m model; a warning names the share of the
  terrain. The answers are stored in the project, not in the cache.
- Orthophoto: the WMS layer `p_bz-Orthoimagery:Aerial-2023-RGB`.
- Buildings, land use, streets and paths: OpenStreetMap, as in Trentino and Emilia-Romagna. The province has a
  building layer in a WFS; using it is a later decision.
- Permit notes are a later stage. There are no point clouds.

## Consequences

Where only the 2.5 m model holds heights, which is most of the forest and the mountains, small banks, knolls and
pits are lost, and forest maps are coarser there than in Trentino. The fine model costs about 17 MB per km² for
each of the two models.
