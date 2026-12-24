# Belgium: reference of the regional services

First probe on 2026-12-22 (capabilities and one small request per service; no key, no login, https
only). Belgium has no national geodata service: Flanders, Wallonia and the Brussels-Capital Region
each run their own, with different interfaces and licences. The adapter is therefore three
sub-sources behind one country outline, not one source as in the Netherlands.

## Summary

| | Flanders | Wallonia | Brussels |
|---|---|---|---|
| Terrain model | WCS, 1 m DTM (DHMV II) | **no raw WCS**: ArcGIS map service returns a rendered PNG; the raw LiDAR 2021-2022 comes by a download request | WCS `urbisgrid__Altitude2019` (not yet requested) |
| Surface model | WCS, 1 m DSM | same as the terrain | not seen |
| Orthophoto | WMS `OMW`, yearly, EPSG:25831 | ArcGIS MapServer `ORTHO_LAST` (4096 px) | WCS `urbisgrid__Ortho` (raster, not WMS) |
| Buildings | WFS `GRB:GBG` | PICC (`TOPOGRAPHIE/PICC_VDIFF`, not yet read) | WFS `urbisvector:Buildings` |
| Licence | free open data licence of Flanders (credit required) | to confirm per product | "Open Data" (UrbIS); parcel class from FPS Finance has its own terms |

## Flanders (Digitaal Vlaanderen)

Host `geo.api.vlaanderen.be`. `Fees`: "Het gebruik van de service is kosteloos"; `AccessConstraints` points to the
terms of use of the geographic web services. The GRB open data licence asks for the credit
"Bron: Grootschalig Referentie Bestand Vlaanderen, Digitaal Vlaanderen".

| Product | Service | Notes |
|---|---|---|
| Terrain DHMV II | WCS 2.0.1 `https://geo.api.vlaanderen.be/DHMV/wcs`, coverage `DHMVII_DTM_1m` | native CRS EPSG:31370 (Belgian Lambert 72), extent x 17000 to 264000, y 148000 to 250000; `subset=x(..)&subset=y(..)` in 31370; `format=image/tiff` answers **multipart/related** (GML part plus the TIFF), so the reader must split it |
| Surface DHMV II | same WCS, `DHMVII_DSM_1m` | gives the nDSM with the DTM |
| Others | `DHMV_II_HILL_25cm`, `DHMV_II_SVF_25cm`, `DHMVI_DTM_5m` | hillshade, sky-view factor, the older 5 m model (fallback where DHMV II is missing, not yet checked) |
| Orthophoto | WMS 1.3.0 `https://geo.api.vlaanderen.be/OMW/wms`, layers `OMWRGB26VL` (2026) down to `OMWRGB00_03VL`, `_vdc` variants | CRS offered: 31370, 3812, 25831, 4326; a 800 x 800 px JPEG of 200 m in 31370 came back (195 KB) |
| Buildings, GRB | WFS 2.0.0 `https://geo.api.vlaanderen.be/GRB/wfs`, type `GRB:GBG` (buildings), also `GRB:GVP`, `GRB:TRN`, `GRB:WBN`, `GRB:WGR`, `GRB:WRL`, `GRB:KNW` | `outputFormat=application/json&srsName=EPSG:25831` works; `bbox` with a CRS suffix; property `TYPE` / `LBLTYPE` (here `bijgebouw`) |
| Point clouds | EODaS Open LiDAR portal | LAZ tiles of 500 m, read since ADR 0283 (index: WFS `openlidar:LiDAR_DHMV_II_LAZtiles`) |

## Wallonia (SPW)

Hosts `geoservices.wallonie.be` (ArcGIS Server 11.5 and a GeoServer for the WFS).

- `RELIEF/WALLONIE_MNT_2021_2022` and `WALLONIE_MNS_2021_2022` are `MapServer`s with a raster layer of 0.5 m;
  `export?...&format=tiff` returned an 8-bit **RGBA PNG** (a rendering), not heights. There is no WCS and no ImageServer
  in the `RELIEF` folder. The heights themselves come from the "Lidar 2021-2022" product of the Géoportail, ordered by a
  download request (tiles via `RELIEF/LIDAR_MAILLES`). This is the main risk of the whole adapter: it needs a download
  that probably only a person can do, as for Portugal.
- Orthophoto: `IMAGERIE/ORTHO_LAST` (latest campaign), also per season (`ORTHO_2025_PRINTEMPS`, ...); `maxImageWidth` 4096.
- Buildings: `TOPOGRAPHIE/PICC_VDIFF` (PICC, the large-scale plan); not yet read for layers and licence.
- The GeoServer WFS (`/geoserver/wfs`) states `Fees` NONE and `AccessConstraints` NONE; the types seen are orthophoto footprints; the
  topographic types are not yet listed.
- Licence of the MNT/MNS: not stated by the service; a CC BY 4.0 notice was found only for another product. To confirm in the catalogue
  record `a004e570-99d6-4fe5-b83d-49b774409278` of the Géoportail.

## Brussels-Capital Region (Paradigm / UrbIS)

- Raster: GeoServer `https://geoservices-urbis.irisnet.be/geoserver/urbisgrid/ows` offers **WCS only** (WMS and WFS are disabled on this
  workspace). Coverages seen: `urbisgrid__Altitude2019`, `urbisgrid__Hillshade2019`, `urbisgrid__Ortho` (and 2004, 2009, 2012). `Fees` NONE, `AccessConstraints` NONE.
  Not yet requested: CRS, resolution, whether `Altitude2019` is terrain or surface, and why the 2021 LiDAR (9 October 2021) is not in it.
- Vector: WFS `https://geoservices-vector.irisnet.be/geoserver/urbisvector/wfs` (another host), types `Buildings`, `StreetSurfaces`,
  `StreetAxes`, `ContourLines`, `Blocks`, `Bridges`, `Railways`, `Tunnels`, `CadastralParcels`, ...
- Licence: "Open Data" for UrbIS; the class with parcel data comes from FPS Finance and has its own licence. To read in the technical sheet before use.

## Not yet checked

- Licence texts: Flemish open data licence v1.02, SPW (MNT, PICC), UrbIS and the FPS Finance parcels.
- Land use per region (GRB `WBN`/`TRN`/`GVP` for Flanders; Wallonia `OCCUPATION_SOL`; Brussels `Blocks`/`StreetSurfaces`), paths from OSM.
- OSM extract: Geofabrik `europe/belgium-latest.osm.pbf` (size not read).
- Point clouds in the three regions; permit sources (Natura 2000 / Vlaams Erfgoed / Wallonia nature layers); the German-speaking community (Eupen) is Wallonia.
- Maps near a regional border, near the Dutch, German, Luxembourg and French border (the map CRS would be UTM 31N, EPSG:25831, for most of the country; the east, Eupen, lies in 32N).
- Hosts to name later: `geo.api.vlaanderen.be`, `geoservices.wallonie.be`, `geoservices-urbis.irisnet.be`, `geoservices-vector.irisnet.be`, `download.geofabrik.de`.

## What this means for the build

- Flanders can follow the Netherlands pattern: WCS + WFS + WMS with CRS conversion done by the server for the vectors and the orthophoto; the DTM needs a 31370 to UTM warp and a multipart reader.
- Wallonia has no open height service, so its terrain stage is a download-by-person stage (like Portugal) or a rendered-only fallback; decide with the user.
- Brussels is small and is best done with the WCS and the vector WFS after the two open questions above.
- Suggested order: Flanders (stage 1), Brussels (stage 2), Wallonia (stage 3 after the terrain question), then point clouds and permits.

## State of the adapter (2026-12-22, ADR 0280)

What the live checks of the build showed, in place of the open questions above:

- **Flanders.** The WCS of the DHMV II answers in Lambert 72 only (EPSG:31370) and as multipart; a 1 m DTM or DSM costs about
  5.3 MB per km². The orthophoto WMS takes EPSG:25831. The GRB WFS gives `GRB:GBG` in 25831 (properties `OIDN`, `TYPE`); `GRB:TRN`
  is too sparse for land use (5 objects in a rural 6 km × 6 km), so land use comes from OpenStreetMap.
- **Brussels.** `urbisgrid__Altitude2019` is a DTM (1 m, Float64, ModelTransformation tag instead of tiepoint and pixel scale, 0.0
  outside the region, no NoData tag). There is no surface model. A request in UTM is reprojected by the server onto its own grid, so
  every request goes in Lambert 72 and freemapper warps. `urbisgrid__Ortho` is 5 cm RGBA; JPEG output fails, PNG works, and
  `scalesize=i(w),j(h)` gives an exact box. The vector WFS declares CC0; `urbisvector:Buildings` answers in 25831.
- **Wallonia.** Orthophoto: `IMAGERIE/ORTHO_LAST/MapServer/export` in 31370 (max 4096 px). Buildings: `TOPOGRAPHIE/PICC_VDIFF/MapServer/11/query`
  in 25831 as GeoJSON, 2000 per page, `NATUR_DESC` gives the use. Terrain: the MNT 2021-2022 (50 cm, CC BY 4.0, record
  `a004e570-99d6-4fe5-b83d-49b774409278`) is offered only as province ZIPs of 12 to 56 GB (the server ignores Range requests) or as
  an area download in the Géoportail basket. `RELIEF/LIDAR_MAILLES` indexes the LAZ point clouds, not raster tiles. So the terrain is a
  folder (`<cache>/belgium/mnt-wallonia/`) into which a person puts GeoTIFFs in Lambert 72 or Lambert 2008 (EPSG:3812, constants
  in `lambert2008.rs`, checked against four PICC buildings to 5 cm); a fetch without them stops and names the area to ask for.
- **Open:** the licence text of the UrbIS rasters (only "Open Data licence" is stated), the terms of the SPW web services
  for the PICC and the orthophoto (credit "© SPW" meanwhile), permit notes, maps that cross a region border.

## Point clouds (checked 2026-12-24, ADR 0283)

- **Flanders (built).** DHMV II on the Open LiDAR portal. Tile index: WFS `https://remotesensing.vlaanderen.be/services/openlidar/wfs`,
  layer `openlidar:LiDAR_DHMV_II_LAZtiles` (`tile_location`, `tile_date`); download `https://remotesensing.vlaanderen.be/download/openlidar/`
  plus `tile_location`, no login. The tiles are 500 m flight strips and overlap (a 200 m window gave nine hits). One tile checked: LAS 1.4,
  format 3, 2.66 million points in 15 MB, EPSG:31370, heights TAW, classes only 1 (unclassified, vegetation and buildings),
  2 (ground) and 9 (water), return numbers up to 5. Flights are partly in winter (March 2015). Licence: the portal links the
  open licence of Flanders v1.2, the metadata say use for the public good after registration; not settled.
- **Wallonia (not built).** Only province ZIPs (`LIDAR_2021_2022_LAZ_3812_PROV_*.zip`); the index `RELIEF/LIDAR_MAILLES` (69 438 tiles of 500 m,
  class 4 = high vegetation, CC BY 4.0) has no single-tile address.
- **Brussels (not built).** ATOM feed of Paradigm, ZIPs with LAS of about 1.7 GB per tile (CC BY 4.0).
