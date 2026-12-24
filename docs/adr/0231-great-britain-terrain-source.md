# 0231. Great Britain terrain and OpenStreetMap integration

Date: 2026-12-03
Status: Accepted

## Context

The first target covers England, Scotland and Wales, including their islands. Northern Ireland
falls outside the intended adapter and outside the coverage of OS Terrain 50.

Ordnance Survey's public [Downloads API][downloads] lists one national ASCII Grid and GML
package for OS Terrain 50. The catalogue returned `terr50_gagg_gb.zip` at 161,706,566 bytes on
2026-12-03. The download worked without credentials. The archive contains nested ZIP members
named like `data/tq/tq38_OST50GRID_20260529.zip`, each with a 10 km by 10 km ASCII grid in
British National Grid coordinates (EPSG:27700). Grid cells are 50 m square. The product is
available under the Open Government Licence with [Ordnance Survey attribution][attribution].

## Decision

Keep the source reader in `freemapper-adapters-gb`. It selects the tile by a British National
Grid position, bounds decompression of both ZIP layers and checks that the ASCII grid matches
the tile's expected extent and spacing. A window is snapped outward to the 50 m cell grid and
assembled from the tiles it intersects. Gaps remain without elevations. Heights stay in the
source grid until the raster backend resamples them into the map grid.

Use Terrain 50 as a national fallback for coarse relief. At 1:4,000 a cell spans 12.5 mm on
paper. Detailed contours and terrain candidates need higher-resolution data.

Use OpenStreetMap for vector data. England uses Geofabrik county extracts, and Scotland and
Wales use national extracts. The [Geofabrik index][geofabrik-index] supplies their clipping
polygons and paths. The region boundary combines the England, Scotland and Wales map subunits
of [Natural Earth 1:10m v5.1.2][boundary]. Maps use ETRS89 / UTM 29N, 30N or 31N according to
their centre (core ADR 0048). The OCAD export uses the corresponding OCAD ETRS89 grid IDs
63002 through 63004, as read by [OpenOrienteering Mapper][ocad-grid].

The preview produces schoolyard, sprint and forest maps. Prefer the 1 m LiDAR in England and
Wales and the 0.5 m national tiles in Scotland where published. Use Terrain 50 when the map
window receives no LiDAR heights (extended on 2026-12-24, see the addendum). OSTN15 transforms ETRS89 positions to the British National
Grid before sampling. The [source reference](../regions/great-britain-reference.md) records
the endpoints, licences and orthophoto findings.

Source: [Technical specification of the OS Terrain 50 ASCII grid][grid] and the archive
listed by the [OS Downloads API][downloads].

[downloads]: https://docs.os.uk/os-apis/accessing-os-apis/os-downloads-api/technical-specification/download-an-opendata-product
[grid]: https://docs.os.uk/os-downloads/products/land-and-terrain-portfolio/os-terrain-50/os-terrain-50-technical-specification/grid-data
[attribution]: https://www.ordnancesurvey.co.uk/customers/public-sector/public-sector-licensing/copyright-acknowledgments
[geofabrik-index]: https://download.geofabrik.de/index-v1.json
[boundary]: https://github.com/nvkelso/natural-earth-vector/blob/v5.1.2/geojson/ne_10m_admin_0_map_subunits.geojson
[ocad-grid]: https://github.com/OpenOrienteering/mapper/blob/master/src/fileformats/ocd_georef_fields.cpp

## Addendum 2026-12-24: Terrain 50 also fills gaps

One LiDAR height was enough to leave Terrain 50 out. A map with LiDAR on 5 % of its area had no heights on the other
95 %, which is worse than a map without any LiDAR. Terrain 50 now fills every cell the LiDAR leaves open, as the 50 m
model does in Northern Ireland, on the grid of the LiDAR (1 m or 0.5 m).

- The share with coarse heights is a warning of its own (`warning-terrain-coarse-terrain-fifty-share`), also when it is
  the whole map. What neither model has stays a gap (ADR 0287).
- The record names both models (`Environment Agency LiDAR DTM 1 m and OS Terrain 50`), and the map credits both.
- A small gap downloads the archive too (162 MB, once). If that fails and there is LiDAR, the map keeps its gap and
  the run says why.
- At the line between the two models the ground can step by a few metres. Contours and terrain candidates there
  need a look at the place.
