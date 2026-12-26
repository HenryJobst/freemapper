# Northern Ireland source reference

The adapter `northernireland` (crate `freemapper-adapters-ni`, ADR 0248) covers the province of Northern Ireland. The
boundary is the Natural Earth 1:10m map subunit Northern Ireland; an area must lie wholly inside it. Maps lie in
ETRS89 / UTM 29N or 30N according to their centre. Great Britain has its own adapter and
[source reference](great-britain-reference.md).

All sources below are open under the [Open Government Licence v3.0][ogl] and need no key or account. freemapper
sends only its own User-Agent. Every address is in
[`sources.toml`](../../crates/adapters/ni/data/sources.toml), except the LiDAR ZIPs, which the embedded tile index
names; `adapters probe` asks the addresses of `sources.toml` each night.

## OpenStreetMap

| What | Source | Size | Update |
|---|---|---|---|
| Buildings, paths, land use, water, point features | Geofabrik extract [`europe/ireland-and-northern-ireland`][geofabrik] | about 400 MB, kept 7 days | daily at Geofabrik |

The extract also holds the Republic of Ireland; the boundary clips it to the province. There is no open set of
building footprints of the province, so the buildings are those of OpenStreetMap. Credit: "© OpenStreetMap
contributors, ODbL".

## Terrain

| Coverage | Source | Native grid | Access | Update |
|---|---|---|---|---|
| Whole province | [OSNI Open Data 50 m DTM][dtm50] of Land & Property Services | 50 m, Irish Grid | one ZIP of 37.4 MB with a CSV of 5.5 million `X,Y,Z` points, downloaded once and kept in the cache as a grid of about 41 MB (`northernireland/osni-dtm50.grid`) | not planned |
| Surveyed river basins | [OSNI River Basin LiDAR][river-basin] 2004, 2007 to 2010, 2012 to 2014 | 1 m (some 0.5 m), Irish Grid | ESRI ASCII grids of DTM and DSM in about 70 ZIPs of 30 to 700 MB; single members read by range requests | not planned |
| Belfast | [DfI Rivers LiDAR Belfast City 2006][belfast] | 1 m | four ZIPs in an Azure blob store | not planned |
| Shores of Lough Neagh | [DfI Rivers LiDAR Lough Neagh Environs 2017][lough-neagh] | 1 m | four ZIPs in the same blob store | not planned |

Hosts: `admin.opendatani.gov.uk` (OpenDataNI; its download address redirects to a Cloudflare R2 bucket,
`83025b28472d6aa2bf5ae59f3724aa78.eu.r2.cloudflarestorage.com`, which answers range requests) and
`opendatani.blob.core.windows.net` (the DfI ZIPs). The R2 host name is that of the OpenDataNI account; if OpenDataNI
moves its bucket, the host changes and `adapters allow-host` or a release follows.

Credits:

- 50 m DTM: "Contains public sector information from the OSNI Open Data 50 m DTM, © Land & Property Services
  (Northern Ireland)".
- LiDAR: "Contains public sector information from the River Basin LiDAR of OSNI, © Land & Property Services, and the
  LiDAR of the Department for Infrastructure (Rivers), Northern Ireland".

A map partly on the LiDAR names both, and its project file records the terrain as `OpenDataNI LiDAR DTM and OSNI 50 m
DTM`.

### The tile index

`scripts/ni-lidar-index.py` builds [`lidar-index.csv.gz`](../../crates/adapters/ni/data/lidar-index.csv.gz) from the
CKAN API of OpenDataNI. Of each ZIP it reads only the central directory and, for each grid, the local header and the
first 64 kB, all by range requests, never a whole ZIP. The grid header gives the extent, so members not named after
their tile (`D0900578.asc`, `Cookstown_1m_dtm_12.asc`) and grids of 2 km or 0.5 m cells are placed right. The index
lists 76 ZIPs and 5,343 grids (built 2026-12-07); the comment lines at its top name what was left out and why. Run the
script again when OpenDataNI adds a survey.

A map reads each grid it touches by two range requests, checks the CRC, and keeps it unpacked in the cache
(`northernireland/lidar/`). Per pixel the newest survey with a height counts; where none has one, the 50 m DTM fills
in. The map is stored with 1 m cells when a LiDAR tile lies under it, else with 5 m cells interpolated from the 50 m
lattice. The surface model is kept only where the terrain is LiDAR, so the nDSM never compares a 1 m surface with the
50 m model.

### Warnings

- A map wholly off the LiDAR: `the heights of Northern Ireland come from the OSNI 50 m DTM …`.
- A map partly on it: `… % of the map area has no LiDAR of Northern Ireland …` with the share. A gap of a few pixels
  is written as 0.1 %, never as 0.0 %.
- Every map: `there is no orthophoto for this map area`.

### Known gaps

- **Londonderry 2009**: the ZIP on OpenDataNI is cut off and has no central directory, so its tiles are not in the
  index; a map there takes an older survey where one lies, else the 50 m DTM.
- **Downpatrick 2009**: the ZIP holds further ZIPs; the index does not read nested archives. Downpatrick has the 50 m
  DTM.
- **Most 2010 surveys** (Armagh–Dungannon–Coalisland, Newry, Lisburn, Banbridge, Newcastle, Coleraine and others) give
  their surface model only as point clouds (`*_raw.xyz`, `*.csv`). Their terrain grids are used; there is no nDSM and
  no vegetation from the nDSM there. Ballyclare 2009 has two surface grids that are no ESRI ASCII grids.
- **Dunmurry 2007**: the surface grids are `.grd` files, not ESRI ASCII; left out.
- **2012 surveys**: their grids hold millimetres. The script finds them by their heights (above 2000, while no ground
  of the province lies above 850 m) and gives the ZIP a scale of 0.001.
- **The DfI blob store** answers no range from the end of a file; the script asks for one byte first to learn the
  length.
- **The 2021 NI 3D Coastal Survey** (LiDAR and a 10 cm orthophoto) reaches only about 200 m inland and is not read.
- The heights keep the vertical datum of their source.

### Transformation

Positions go from ETRS89 to the Irish Grid (Airy Modified ellipsoid, TM75, transverse Mercator) with the published
seven-parameter Helmert transformation, good to about 1 m. In the checks of stage 2 the LiDAR lay about 1 to 1.4 m off the
OpenStreetMap features: below what OpenStreetMap places, but visible at 1:4000. The official OSNI polynomial
transformation would remove it; ADR 0248 says to replace the Helmert transformation if the offset grows above
1 m in use.

## Orthophoto

There is no open orthophoto of the whole province. Maps of Northern Ireland come without an orthophoto template.

## Permit notes

| Key | What | Service | Host | Update | Credit |
|---|---|---|---|---|---|
| `ons` | councils (local government districts, code `N09…`) | [ONS Local Authority Districts May 2026, UK BFC][ons] | `services1.arcgis.com` | yearly (ONS) | "Source: Office for National Statistics licensed under the Open Government Licence v.3.0. Contains LPS Intellectual Property © Crown copyright and database right {year}." |
| `niea-assi` | Areas of Special Scientific Interest (394) | DAERA ArcGIS layer `AreasOfSpecialScientificInterestRIchard` | `services-eu1.arcgis.com` | as DAERA publishes | "DAERA NIEA dataset, licensed under the Open Government Licence v3.0." |
| `niea-sac` | Special Areas of Conservation (58) | DAERA layer `SAC` | `services-eu1.arcgis.com` | as DAERA publishes | the same |
| `niea-spa` | Special Protection Areas (16) | DAERA layer `SPA` | `services-eu1.arcgis.com` | as DAERA publishes | the same |
| `niea-ramsar` | Ramsar sites (20) | [GeoJSON file of OpenDataNI][ramsar], 1.2 MB | `admin.opendatani.gov.uk` | file of August 2020 | the same |
| `niea-nature-reserves` | national nature reserves and nature reserves (50) | [GeoJSON file of OpenDataNI][nnr], 4.3 MB | `admin.opendatani.gov.uk` | file of August 2020 | the same |
| `hed-scheduled` | scheduled monument areas | `Historic_Environment_Division_GIS_Data`, layer 10 | `services2.arcgis.com` | monthly | "Contains Department for Communities, Historic Environment Division data, licensed under the Open Government Licence v3.0." |
| `hed-listed` | listed buildings, grades A, B+, B1, B2, B | the same service, layer 1 | `services2.arcgis.com` | monthly | the same |

The ArcGIS layers are asked for the map box; the two files are downloaded whole, kept in the cache as
`permits/northernireland-<key>.geojson` for 30 days and cut to the map box. When the download fails, the kept copy
serves, however old. A later `--offline` run reads what an earlier run stored in `data/permits/`.

Known gaps:

- **ASSI layer name**: the layer lies under the name of the member of staff who published it
  (`…RIchard`). If DAERA republishes it under another name, the address moves; `sources set` can correct it.
- **Ramsar sites and nature reserves** have no open service; the layers on SpatialNI refuse anonymous requests. The
  files of OpenDataNI date from August 2020, and the notes say so.
- **Local nature reserves** of the councils are in no open data of the province. The notes name the gap.
- **Forest Service land** is not read: its layers on the DAERA ArcGIS Online state "No forest detail may be reproduced
  without permission of the Forest Service". When the map holds forest (or OSM was not read), the notes say that many
  forests belong to the Forest Service, which issues permits for events in them.
- **Listed buildings** marked "Record Only", "D1 Record Only" or "Delisted" are left out. Each building links to its
  entry in the Buildings Database (`apps.communities-ni.gov.uk/Buildings/buildview.aspx?id=<MainID>`); scheduled
  monument areas have no public page per record and come without a link.
- The councils come from the ONS layer, not from OSNI: the OSNI boundary layer on ArcGIS Online refuses anonymous
  requests, and OpenDataNI has it only as a 17 MB file.

## Examples

| Kind | Example | Terrain |
|---|---|---|
| Sprint 1:4000 | [Armagh](../../examples/northern-ireland-armagh-sprint/) | River Basin LiDAR 2010 (Armagh–Dungannon–Coalisland), no nDSM: the survey has its surface model only as point clouds |
| Forest 1:10 000 | [Belvoir Park Forest](../../examples/northern-ireland-belvoir-forest/) | Belfast City 2006 and East Belfast 2013, with nDSM; a gap of a few pixels takes the 50 m DTM |

Both examples use the OpenStreetMap extract of 2026-12-06 and were built on 2026-12-08.

[ogl]: https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/
[geofabrik]: https://download.geofabrik.de/europe/ireland-and-northern-ireland.html
[dtm50]: https://admin.opendatani.gov.uk/dataset/osni-open-data-50m-dtm
[river-basin]: https://admin.opendatani.gov.uk/dataset/osni-open-data-river-basin-lidar-2010-dtms-and-dsms
[belfast]: https://admin.opendatani.gov.uk/dataset/lidar-belfast-city-2006
[lough-neagh]: https://admin.opendatani.gov.uk/dataset/lidar-lough-neagh-environs-2017
[ons]: https://services1.arcgis.com/ESMARspQHYMw9BZ9/arcgis/rest/services/Local_Authority_Districts_May_2026_Boundaries_UK_BFC/FeatureServer/0
[ramsar]: https://admin.opendatani.gov.uk/dataset/56396b26-d99c-4349-9ca3-d3906ab89567
[nnr]: https://admin.opendatani.gov.uk/dataset/bc53911b-6004-4534-a678-c738951fb305
