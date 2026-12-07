# 0248. Northern Ireland as a preview with coarse terrain

Date: 2026-12-07
Status: Accepted

## Context

ADR 0231 left Northern Ireland outside the Great Britain adapter: OS Terrain 50 and OSTN15 end
at the coast of Great Britain. The person asked whether Northern Ireland is covered and, after a
check of the sources, chose a preview with the coarse data there is.

Every open source of the province is on [OpenDataNI][odni] under the Open Government Licence
v3.0, without a key (checked 2026-12-07):

- **OSNI Open Data 50 m DTM** covers the whole province: one ZIP of 37 MB holding a CSV of
  5.5 million `X,Y,Z` points on a 50 m lattice in the Irish Grid (eastings 188 325 to 366 875,
  northings 310 025 to 453 175).
- **OSNI River Basin LiDAR** (2004, 2007 to 2010, 2012 to 2014) gives 1 m DTM and DSM as ESRI
  ASCII grids, one file per 1 km tile of the Irish Grid (`H4770.asc`), but only along the
  surveyed river basins. They come as about 110 ZIPs of 30 MB to 700 MB (about 18 GB in all),
  each with a coverage shapefile. The download address redirects to Cloudflare R2, which
  answers range requests, so single tiles can be read from the ZIP without fetching it whole.
  The Department for Infrastructure adds Belfast (2006) and the Lough Neagh environs (2017).
- The **2021 NI 3D Coastal Survey** has LiDAR and a 10 cm orthophoto, but only about 200 m
  inland from the coast. There is no open orthophoto of the whole province and no open set of
  building footprints.
- For permit notes there are the NIEA protected sites (ASSI, SAC, SPA), the listed buildings
  and scheduled monument areas of the Department for Communities (monthly), and the council
  boundaries of OSNI.

## Decision

Add a built-in adapter `northernireland` (crate `freemapper-adapters-ni`) as a preview, in
stages, each a pull request:

1. **Base:** boundary of the Natural Earth 1:10m map subunit Northern Ireland, OpenStreetMap
   from the Geofabrik extract `europe/ireland-and-northern-ireland` (buildings, paths, land use
   from OSM), maps in ETRS89 / UTM 29N or 30N by their centre, terrain from the 50 m DTM. The
   CSV is downloaded once into the cache and kept as a grid in the Irish Grid. Positions go
   from ETRS89 to the Irish Grid (Airy Modified, transverse Mercator, TM75) with the published
   seven-parameter Helmert transformation, good to about 1 m, which is below the 50 m cells
   and below what OpenStreetMap places. Every map says once in a `warning:` line that its
   heights come from a 50 m model. Schoolyard, sprint and forest maps are allowed.
2. **LiDAR:** a script builds an embedded tile index (tile name to ZIP address and member
   offset) from the central directories of the River Basin, Belfast and Lough Neagh ZIPs. A map
   reads the 1 km DTM and DSM tiles it touches by range requests, prefers the newest survey,
   and falls back to the 50 m DTM where no tile lies; the warning names the share of the area
   with only coarse heights. DSM and DTM give the nDSM.
3. **Permit notes:** councils, ASSI, SAC, SPA, Ramsar, nature reserves, listed buildings,
   scheduled monument areas, Forest Service land where a source has it.
4. **Documentation and examples:** README, manual, AGENTS.md, source reference
   `docs/regions/northern-ireland-reference.md`, one sprint and one forest example.

The adapter stays separate from Great Britain: its grid, transformation and data host differ,
and the OSM extract also covers the Republic of Ireland, so the boundary clips it to the
province. An area must lie wholly in Northern Ireland.

## Consequences

Maps inland have OSM objects and contours from 50 m cells: fine for a schoolyard or a park
sprint where the ground is flat, poor for forest maps. The warning says so; the area where
LiDAR lies gets 1 m terrain after stage 2. The OSM extract of Ireland and Northern Ireland is
larger than the province alone. A Helmert transformation is not the official OSNI polynomial
transformation; if a map shows an offset above 1 m against OSM, replace it.

[odni]: https://www.opendatani.gov.uk/

## Addendum: stage 2 as built (2026-12-07)

The index (`crates/adapters/ni/data/lidar-index.csv.gz`, written by `scripts/ni-lidar-index.py`)
lists each ESRI ASCII grid of a DTM or DSM with its ZIP, local header offset, sizes, CRC and the
extent from its own header, read from the first kilobytes of the member: many members are not
named after their tile (`D0900578.asc`, `Cookstown_1m_dtm_12.asc`), and some cover 2 km or
0.5 m cells. A map reads each member by two range requests, checks its CRC and keeps it
unpacked in the cache. What the stage leaves out, and why:

- The grids of the 2012 surveys hold millimetres. The script finds them by their heights (above
  2000, while no ground of the province lies above 850 m) and the index gives the ZIP a scale.
- Several surveys give their surface model only as point clouds (`*_raw.xyz`, `*.csv`, most of
  2010) or as nested ZIPs (Downpatrick 2009). They give no nDSM; their terrain grids are used.
- The Londonderry 2009 ZIP on OpenDataNI is cut off (it has no central directory), and the
  Dunmurry 2007 surface grids are no ESRI ASCII grids. The index notes both in its comments.
- The DfI ZIPs lie in an Azure blob store (`opendatani.blob.core.windows.net`), which answers no
  range from the end; the script asks for one byte first to learn the length.

Per pixel of the map, the newest survey with a height there counts. The map is stored with 1 m
cells when a LiDAR tile lies under it, else with 5 m as in stage 1. The surface model is kept
only where the terrain is LiDAR, so the nDSM never compares 1 m surfaces with the 50 m model.
Offline, the map is worked out again from the tiles and the grid in the cache.
