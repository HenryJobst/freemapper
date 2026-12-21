# Denmark: reference of the sources

Probed live on 2026-12-22. This is a first survey: only what a request confirmed is marked as such. Every
other line is a lead from a search and has to be checked before the adapter relies on it.

## Access

| Service family | Host | Access |
|---|---|---|
| Dataforsyningen (SDFI, `api.dataforsyningen.dk`) | token in the query (`token=`) | Free account and token. A request without a token answers `401` (checked). The Datafordeler key was refused here in every variant tried (`token=`, `Authorization: Bearer`, `token` header). |
| Datafordeler (`wms.datafordeler.dk`, `wmts.datafordeler.dk`) | `apikey=` in the query | Free API key. A request without a key or with an unknown key answers `401` with `DAF-AUTH-0005`, “Unrecognized Authentication key”. The message says a new key needs at least 15 minutes. |
| OpenStreetMap | `download.geofabrik.de` | No key. `europe/denmark-latest.osm.pbf` answers `301` to `europe/denmark/denmark-latest.osm.pbf`, 500 MB (checked). |

- The key of the person is read from `FREEMAPPER_DK_TOKEN` and is never written into a file, a message or a request
  that is logged. In this survey it is a Datafordeler API key of 97 letters and digits.
- **A new key does not work everywhere at once.** Six requests in a row to the same orthophoto WMS answered
  `401 401 401 401 401 200`. The key is spread over the servers of Datafordeler one after the other. A probe counts
  as passed only when several requests in a row answer `200`.

## Services

| Product | Service | State |
|---|---|---|
| Orthophoto | WMS `https://wms.datafordeler.dk/GeoDanmarkOrto/orto_foraar/1.0.0/WMS` | One request answered `200`, `text/xml`, 94 KB; the layers, the CRS and the limits are not read yet. |
| Orthophoto, tiles | WMTS `https://wmts.datafordeler.dk/GeoDanmarkOrto/orto_foraar_wmts/1.0.0/WMTSCapabilities.xml` | `401` while the key spreads; not confirmed. |
| Terrain model (DHM terrain), surface model, point cloud | Dataforsyningen / Datafordeler; the names of the services are guesses | Not found. Search results name a 0.4 m terrain grid, a 1.6 m surface grid and the point cloud (DHM/Punktsky). |
| Buildings | GeoDanmark (INSPIRE `bu-core2d`) and BBR (INSPIRE `BuildingsExtended2D`) as WMS; a file download is not checked | Not found. |
| Land use, water, roads | GeoDanmark vector data | Not found. |
| Protected areas | Natura 2000 habitat and bird protection areas, WFS on `haleconnect.com` (INSPIRE records of the Miljøstyrelsen) | The address I guessed answers `404`. The national conservation orders (fredninger) are not found. |

## What follows for the build

- Denmark needs a key for everything but OSM. A base mode from OSM alone (paths, land use, buildings) has no terrain
  and no orthophoto, which is thin for sprint maps and too little for forest maps. The adapter therefore asks for the
  key and says in one line which products are missing without it.
- Not yet checked: the licence and the credit line of the SDFI, the CRS of the services (the map lies in UTM 32N,
  EPSG:25832, and Bornholm lies in zone 33), the limits per request, the DHM flight dates.
- Hosts to name once the services are confirmed: `wms.datafordeler.dk`, `wmts.datafordeler.dk`,
  `api.dataforsyningen.dk`, `download.geofabrik.de`, and the host of the protected-area WFS.
