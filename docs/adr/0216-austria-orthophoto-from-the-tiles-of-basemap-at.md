# 0216. Austria: the orthophoto from the tiles of basemap.at

Date: 2026-11-29
Status: Accepted, extends ADR 0215

## Context

Austria has no open orthophoto service that answers a map request. The WMS of the BEV (Bundesamt für Eich- und
Vermessungswesen) needs a registration. basemap.at, a layer of
the Austrian states and the BEV, serves the orthophoto `bmaporthofoto30cm` as map tiles: 256 by 256 pixels, JPEG, Web
Mercator (EPSG:3857, the matrix set `google3857`), up to zoom 19 (0.2 m on the ground at 47° N, from imagery of 0.3 m).
It is open under the Austrian Open Government Data licence (CC BY 4.0), needs no key, and asks for the credit
"Datenquelle: basemap.at". The area page of freemapper shows a WMS in the browser; a set of tiles is no WMS.

## Decision

- The orthophoto of a map comes from the tiles under the area, at the sharpest zoom that needs at most 1 600 tiles (zoom
  19 for an area up to about 1.8 km by 1.8 km, coarser above, down to zoom 15). A tile the service lacks stays black;
  an area with no tile at all is an error.
- The image of the project is made backwards: each pixel of the project grid (0.2 m, UTM 32 or 33) is projected to
  the tile grid and read there, bilinear between the four pixels around it. The mapping between the grids is smooth,
  so it is computed at every 16th pixel and interpolated in between; the 100 million projections of a 4 km² area
  become 400 000.
- The shared steps of the orthophoto of a WMS (reuse of a stored image, the record, the offline check) are one function
  of `freemapper-sources` now (`fetch_orthophoto_with`), which takes the download as a closure; the WMS and WCS fetch
  call it. The tiles of basemap.at are the second caller.
- The area page shows no orthophoto for Austria: the adapter has no `preview`, as Sweden had none in its first stage.
- Credit `Datenquelle: basemap.at (CC BY 4.0)`.

## Consequences

- A km² of orthophoto costs about 6 MB (370 tiles of 14 KB at zoom 19) and as many requests; a map of 4 km² asks for
  about 1 500 tiles, once.
- The imagery of the layer is updated every two months by the service, without a flight date: a stored image is
  renewed after 30 days, as with a WMS that names none.
- Other tiles of basemap.at (the map, the overlay) are not used.
- If the BEV opens its WMS, the adapter can switch to it with a `Wms` source and drop the tile code.

Source: `docs/regions/austria-reference.md`, ADR 0215.
