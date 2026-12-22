# Denmark: reference of the sources

Probed live on 2026-12-22. This is a first survey: only what a request confirmed is marked as such. Every
other line is a lead from a search and has to be checked before the adapter relies on it.

## Access

| Service family | Host | Access |
|---|---|---|
| Datafordeler | `wms.datafordeler.dk`, `wcs.datafordeler.dk`, `wmts.datafordeler.dk`, `wfs.datafordeler.dk` | Free API key, `apikey=` in the query. A request without a key or with an unknown key answers `401` with `DAF-AUTH-0005`, “Unrecognized Authentication key”. |
| Dataforsyningen (`api.dataforsyningen.dk`) | token in the query | Moved to Datafordeler on 2026-11-30 (one report on GitHub, not confirmed by the agency); every request answers `401` here, also with the Datafordeler key. The adapter does not use it. |
| OpenStreetMap | `download.geofabrik.de` | No key. `europe/denmark-latest.osm.pbf` answers `301` to `europe/denmark/denmark-latest.osm.pbf`, 500 MB (checked). |

- The key of the person is read from `FREEMAPPER_DK_TOKEN` and is never written into a file, a message or a request
  that is logged. In this survey it is a Datafordeler API key of 97 letters and digits.
- **A new key does not work everywhere at once.** Six requests in a row to the same orthophoto WMS answered
  `401 401 401 401 401 200` shortly after the key was made; some 25 minutes later eight in a row answered `200`. A
  probe counts as passed only when several requests in a row answer `200`.

## Services (probed on 2026-12-22 with the key)

| Product | Service | Notes |
|---|---|---|
| Orthophoto | WMS `https://wms.datafordeler.dk/GeoDanmarkOrto/orto_foraar/1.0.0/WMS` | Layers `orto_foraar` (12.5 cm), `orto_foraar_10` (10 cm), `orto_foraar_cir`, `orto_foraar_12_5_cir`, `orto_foraar_10_cir`; CRS include `EPSG:25832`, `25833`, `32632`, `32633`, `3857`, `4326`; `MaxWidth` and `MaxHeight` 10000. GetMap, 200 m square, 1000 × 1000 px, `EPSG:25832`, `image/jpeg`: 178 KB. |
| Orthophoto, tiles | WMTS `https://wmts.datafordeler.dk/GeoDanmarkOrto/orto_foraar_wmts/1.0.0/WMTSCapabilities.xml` | Not needed; the WMS is enough. |
| Terrain model | WCS `https://wcs.datafordeler.dk/DHMNedboer/dhm_wcs/1.0.0/WCS`, coverage `dhm_terraen` | WCS 1.0.0, `crs=EPSG:25832`, `format=GTiff`, Float32 GeoTIFF, no compression. 200 m at 200 × 200 px: 160 KB; 400 m at 1000 × 1000 px: 4 MB; 2 km at 4000 × 4000 px: 54 MB (answered). The guide of Datafordeler names UTM 32N and GeoTIFF as the only choice. `Fees` and `AccessConstraints` `NONE`. |
| Surface model | same WCS, coverage `dhm_overflade` | Same interface; with the terrain model it gives the nDSM. |
| Rendered DHM maps | WMS `https://wms.datafordeler.dk/DHMNedboer/dhm/1.0.0/WMS` | Layers `dhm_terraen_skyggekort`, `dhm_overflade_skyggekort`, `dhm_kote_0_5_m`, `dhm_kote_2_5_m`, `dhm_kurve_0_25_m`, `dhm_kurve_0_5_m`, `dhm_kurve_traditionel`: pictures, no heights. Not used. |
| Buildings | GeoDanmark and BBR as WFS on `wfs.datafordeler.dk` | The host answers `503` for every path tried; the names of the services are not confirmed. |
| Land use, water, roads | GeoDanmark vector data | Not found. |
| Point clouds | DHM/Punktsky | Not found. |
| Protected areas | Natura 2000 habitat and bird protection areas, WFS on `haleconnect.com` (INSPIRE records of the Miljøstyrelsen) | The address I guessed answers `404`. The national conservation orders (fredninger) are not found. |

## What follows for the build

- Terrain and orthophoto are covered by one key and one host family, in the CRS of the map (UTM 32N, `EPSG:25832`;
  Bornholm lies in zone 33, `EPSG:25833`, which the orthophoto WMS offers as well). Without the key a map has no
  terrain and no orthophoto, so the adapter asks for it and says in one line which products are missing.
- Buildings, land use and paths can come from OSM in the meantime (`download.geofabrik.de`, 500 MB).
- Not yet checked: the licence and the credit line of the SDFI, the WCS limits per request, the DHM flight dates,
  Bornholm in zone 33, the WFS of the buildings.
- Hosts to name: `wms.datafordeler.dk`, `wcs.datafordeler.dk`, `wfs.datafordeler.dk`, `download.geofabrik.de`,
  and the host of the protected-area WFS.
