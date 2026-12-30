# Belgium: reference of the regional services

The adapter `belgium` is built (ADR 0280, 0283 to 0286). First probe on 2026-12-22 (capabilities and one small request per service; no key, no login, https
only). Belgium has no national geodata service: Flanders, Wallonia and the Brussels-Capital Region
each run their own, with different interfaces and licences. The adapter is therefore three
sub-sources behind one country outline, not one source as in the Netherlands.

The outlines are in `crates/adapters/be/data/belgium.geojson` (OpenStreetMap, ODbL): the country,
Flanders, Brussels and Wallonia. The country outline holds the territorial sea, the outlines of
the regions do not. Wallonia is made by `make_wallonia.py` from the other three: the country
without Flanders and Brussels, without the sea and the slivers along the border (ADR 0308).

## Summary

| | Flanders | Wallonia | Brussels |
|---|---|---|---|
| Terrain model | WCS, 1 m DTM (DHMV II) | **no raw WCS**: ArcGIS map service returns a rendered PNG; the raw LiDAR 2021-2022 comes by a download request | WCS `urbisgrid__Altitude2019`, 1 m DTM |
| Surface model | WCS, 1 m DSM | same as the terrain (not read) | none |
| Orthophoto | WMS `OMW`, yearly, EPSG:25831 | ArcGIS MapServer `ORTHO_LAST` (4096 px) | WCS `urbisgrid__Ortho` (raster, not WMS) |
| Buildings | WFS `GRB:GBG` | PICC (`TOPOGRAPHIE/PICC_VDIFF`, layer 11) | WFS `urbisvector:Buildings` |
| Licence | free open data licence of Flanders (credit required) | MNT CC BY 4.0; the services ask for the source | vectors and terrain CC0, orthophotos CC BY 4.0 (ADR 0286) |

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
| Point clouds | EODaS Open LiDAR portal | LAZ tiles of 500 m, read since ADR 0283 (index: WFS `openlidar:LiDAR_DHMV_II_LAZtiles`); off unless `FREEMAPPER_BE_LIDAR=1` (ADR 0286): the metadata licence (DHMV II) is for tasks of the public good after registration |

## Wallonia (SPW)

Hosts `geoservices.wallonie.be` (ArcGIS Server 11.5 and a GeoServer for the WFS).

- `RELIEF/WALLONIE_MNT_2021_2022` and `WALLONIE_MNS_2021_2022` are `MapServer`s with a raster layer of 0.5 m;
  `export?...&format=tiff` returned an 8-bit **RGBA PNG** (a rendering), not heights. There is no WCS and no ImageServer
  in the `RELIEF` folder. The heights themselves come from the "Lidar 2021-2022" product of the Géoportail, ordered by a
  download request (tiles via `RELIEF/LIDAR_MAILLES`). This is the main risk of the whole adapter: it needs a download
  that probably only a person can do, as for Portugal.
- Orthophoto: `IMAGERIE/ORTHO_LAST` (latest campaign), also per season (`ORTHO_2025_PRINTEMPS`, ...); `maxImageWidth` 4096.
- Buildings: `TOPOGRAPHIE/PICC_VDIFF` (PICC, the large-scale plan), layer 11.
- The GeoServer WFS (`/geoserver/wfs`) states `Fees` NONE and `AccessConstraints` NONE; the types seen are orthophoto footprints; the
  topographic types are not yet listed.
- Licence of the MNT: CC BY 4.0 by the catalogue record `a004e570-99d6-4fe5-b83d-49b774409278` of the Géoportail; the service
  itself does not state it.

## Brussels-Capital Region (Paradigm / UrbIS)

- Raster: GeoServer `https://geoservices-urbis.irisnet.be/geoserver/urbisgrid/ows` offers **WCS only** (WMS and WFS are disabled on this
  workspace). Coverages seen: `urbisgrid__Altitude2019`, `urbisgrid__Hillshade2019`, `urbisgrid__Ortho` (and 2004, 2009, 2012). `Fees` NONE, `AccessConstraints` NONE.
  `Altitude2019` is a terrain model; the 2021 LiDAR (9 October 2021) is not in it.
- Vector: WFS `https://geoservices-vector.irisnet.be/geoserver/urbisvector/wfs` (another host), types `Buildings`, `StreetSurfaces`,
  `StreetAxes`, `ContourLines`, `Blocks`, `Bridges`, `Railways`, `Tunnels`, `CadastralParcels`, ...
- Licence: the vectors and the terrain model are CC0, the orthophotos CC BY 4.0 (ADR 0286). The class with parcel data comes from
  FPS Finance under a licence of its own and is not read.

## Hosts

`geo.api.vlaanderen.be`, `remotesensing.vlaanderen.be`, `www.mercator.vlaanderen.be`, `geoservices-urbis.irisnet.be`,
`geoservices-vector.irisnet.be`, `ows.environnement.brussels`, `gis.urban.brussels`, `geoservices.wallonie.be`,
`download.geofabrik.de`. Every map lies in UTM 31N (EPSG:25831), also in the east, where zone 32N begins.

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
- **Settled since (ADR 0285, 0286):** the licences of the UrbIS rasters, the terms of the SPW services (a programme may read
  them and names the source) and the permit notes (below). Open: the answer of Digitaal Vlaanderen on the point clouds.

## Point clouds in Wallonia and Brussels (checked 2026-12-24, not built)

Flanders has its point clouds since ADR 0283. For the other two regions the check found:

- **Wallonia:** `RELIEF/LIDAR_MAILLES` (layer 0, 69 438 tiles, 500 m, EPSG:3812, 12 MB on average, 853 GB together) names each tile
  with `LAS_NAME`; class 4 is high vegetation, 2 ground, 1 high objects. CC BY 4.0. The data come only as province ZIPs
  (`…/LIDAR_2021_2022_LAZ_3812_PROV_<province>.zip`) or an area order in the Géoportail; no single-tile address was found
  (the guessed pattern gives 404). Flown January to March 2022, so without leaves.
- **Brussels:** the ATOM feed `https://urbisdownload.datastore.brussels/atomfeed/ff1124e1-424e-11ee-b156-00090ffe0001-en.xml`
  lists 216 ZIPs of LAS (2021, about 67 points per m², EPSG:31370, CC BY 4.0), each of about 1.7 GB for one tile of about 1 km. Not verified: the
  classes and whether a range read into the ZIP works.

Without a way to read single tiles both stay unbuilt: a map would have to download a province ZIP or a tile of 1.7 GB.

## Maps across a region border (ADR 0284, checked 2026-12-24)

What the live services answer for a box outside their region (read-only requests, 50 m boxes):

- The DHMV II WCS holds Flanders **and Brussels** (heights of 24 to 28 m in the centre of Brussels); a box wholly in Wallonia
  gives HTTP 404 with an exception report.
- The UrbIS WCS (terrain model and orthophoto) gives HTTP 404 `InvalidSubsetting` for a box wholly outside Brussels; a box that
  overlaps it gives the model with 0.0 outside.
- The orthophoto of the SPW gives a transparent image and the WMS of Digitaal Vlaanderen a white one outside their region.

So each touched region is asked for the whole area, a piece that answers 404 is left empty (a service that answers 404 for
every piece has moved and stops the fetch), the height models fill each other's gaps, and the orthophoto is chosen per pixel by
the region of the pixel. There is no surface model, because only Flanders has one. Not yet run on a real border with the whole
program; the tests serve the answers.

## Permit notes (ADR 0285, checked 2026-12-24)

All services need no key and answer GeoJSON for a box. WFS 2.0 boxes are `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`
with `srsName=EPSG:4326` (answer longitude first); the WFS 1.1 of Bruxelles Environnement takes `bbox=lon,lat,lon,lat,EPSG:4326`
and ignores a CQL filter; ArcGIS takes `geometry=minx,miny,maxx,maxy&inSR=4326&f=geojson`.

- Flanders, units: `geo.api.vlaanderen.be/VRBG/wfs`, `VRBG:Refgem` (`NAAM`, `NISCODE`), `VRBG:Refprv`.
- Flanders, nature and heritage: `www.mercator.vlaanderen.be/raadpleegdienstenmercatorpubliek/wfs` (Gratis Open Data Licentie
  Vlaanderen v1.2): `ps:ps_hbtrl` (`naam`), `ps:ps_vglrl` (`gebnaam`), `ps:ps_uznres_anb` (`resnaam`), `ps:ps_ven` (`naam`),
  `ps:ps_nationaleparken`, `ps:ps_ramsar` (`naam_`), and `ps:ps_bes_monument`, `ps_bes_sd_gezicht`, `ps_bes_land`,
  `ps_bes_arch_site` (`naam`, `type_naam`, `locatie`, `url`). Forest of the Flemish government: `am:am_patdat` (not read).
  `geo.onroerenderfgoed.be/geoserver` answers 401.
- Brussels: `geoservices-vector.irisnet.be/geoserver/urbisvector/wfs`, `urbisvector:Municipalities` (`NAMEFRE`,
  `NISCODE`; CC0); `ows.environnement.brussels/green` (WFS 1.1): `natura_2000_station`, `natural_reserve`,
  `sonian_forest_protection_area` (`statut`), `be_site_gest_tot` (management of 165 sites, not read);
  `gis.urban.brussels/geoserver/ows`: `URBAN_DCH_IBH:Classified_or_protected_built_heritage` and `Protection_area`
  (`BENAMING_FR`, `BESCHERMD_ALS_FR`, `MS`; CC BY 4.0, "existing intellectual rights" in the access constraints).
  `wfs.environnement.brussels/belb` answers 500.
- Wallonia, `geoservices.wallonie.be/arcgis/rest/services`: `LIMITES/LIMITES_ADMINISTRATIVES/MapServer` (1 province, 3
  commune: `NAMEFRE`, `ADPRKEY`, `ADMUKEY`), `FAUNE_FLORE/NATURA2000/MapServer/10` (`NOM`; layers 9 and 10 hold the same
  49 sites in a test box), `FAUNE_FLORE/CONSNAT/MapServer` (1 forest reserves, 2 State reserves, 3 approved reserves, 5
  natural parks, 6 Ramsar; `NOM`), `AMENAGEMENT_TERRITOIRE/BC_PAT/MapServer` (0 monuments, 1 sites, 2 ensembles, 3
  archaeological sites, 4 protection zones; `LIENDOC`). Forest of public owners: `FAUNE_FLORE/LIMITES_DNF/MapServer/0`
  (not read). The terms (ADR 0286): `LicServicesSPW` does not forbid reading by a programme; `DataSPW-CGU` forbids passing
  the data on through a web service, which does not cover a static file such as the notes.
- The notes name no owner of forest: no region has an open layer of private forest.
