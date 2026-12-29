# 0299. Thuringia: terrain and surface model from the open-data host

Date: 2026-12-29
Status: Accepted, extends ADR 0226 and ADR 0227

## Context

ADR 0226 built Thuringia without height data, because the download host of the state
(`geoportal.geoportal-th.de`) served only a maintenance page; ADR 0227 made a map without terrain possible. On
2026-12-29 a member of the community pointed to the file list of the Mapant pipeline for Thuringia, which names another
host: `opengeodata.thueringen.de/hoehendaten/`. It serves the files (the directories answer 403), takes range requests
and needs no login. The old host still shows the maintenance page. The survey is in
`docs/regions/thueringen-reference.md`, §17.

The host holds one archive per 1 km tile and product, in two surveys. The newer one (2020-2025) has a GeoTIFF and an
XYZ text in each archive; the older one (2014-2019, the whole state) has only the XYZ text, 29 MB per tile, whose points
name the south-west corner of each cell where the newer ones name the centre. Which tiles the newer survey has is not
listed (a shapefile of 19 flight areas); the address of a tile tells, with a 404.

## Decision

- `tlbg` reads the terrain model DGM1 and the surface model DOM1, each 1 m, tile by tile out of the archives with range
  requests (the directory of an archive, then the one member), as `lgl-bw` and `lvgl` do. Only the GeoTIFF or, where
  there is none, the XYZ member is downloaded; the XYZ is kept in the cache as a GeoTIFF.
- A tile is read from the newer survey where it has an archive (a 404 is "none"), else from the older one. Any other
  failure of the newer survey stops the fetch, so a hiccup never swaps a tile for an older one.
- The surface model of a tile comes from the survey of its terrain, so the nDSM never mixes two flights. A tile whose
  terrain is missing is left out; one whose surface model is missing in that survey is told as missing.
- The XYZ reader takes the first line as the guide: points on `.50` are cell centres, points on whole metres are the
  south-west corner of the cell (a shift of half a metre against the true position, below the accuracy of the model).
- The adapter names the host in the manifest (`[orthophoto.endpoints] files`) and in `[net] hosts`, and drops the old
  host. `has_terrain()` is `true` again; the three warnings about the host (`warning-tlbg-heights-*`) are gone.
  The record of each model carries the month of the survey from the `.meta` of the tile at the centre.
- The estimate lists the archives of the tiles under the map at 5 MB each (2.6 MB GeoTIFF, 4.7 MB XYZ of the older
  survey, 7 MB archives of the newer one, of which only the member is read).
- Thuringia is a usable state; the README, the manual and `AGENTS.md` say so.

## Consequences

- A forest map in Thuringia is possible. A schoolyard or sprint map gets contours, hillshade, slope, relief and the nDSM.
- No region lacks a terrain model now. `RasterBackend::has_terrain()` and the path of ADR 0227 stay for a region that
  has none (the engine tests that used Thuringia for it are gone; the pieces are tested directly).
- If the host serves the maintenance page again, the fetch ends with an error that names the address instead of a map
  without terrain: a state that has terrain is not mapped without it silently.
- The host is not the one the state lists in its metadata; it may move. The check of the manifest (`adapters probe`)
  asks it with the other hosts.
- Open: the point clouds (LAZ, 2014-2019 only on the host) for the vegetation of forest maps; examples for Thuringia.
