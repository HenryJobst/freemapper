# Denmark: reference of the sources

Probed live on 2026-12-22. The adapter `denmark` uses the orthophoto, the height models, GeoDanmark, the Natura 2000
areas and the monuments (ADR 0270, 0271, 0273). A row that says “not checked” or “not used” is a lead only.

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
| Orthophoto | WMS `https://wms.datafordeler.dk/GeoDanmarkOrto/orto_foraar/1.0.0/WMS` | Layers `orto_foraar` (12.5 cm), `orto_foraar_12_5` (12.5 cm, the one freemapper asks: it covers the whole country), `orto_foraar_10` (10 cm, holds images only around Copenhagen and is white elsewhere, checked 2026-12-22), `orto_foraar_cir`, `orto_foraar_12_5_cir`, `orto_foraar_10_cir`; CRS include `EPSG:25832`, `25833`, `32632`, `32633`, `3857`, `4326`; `MaxWidth` and `MaxHeight` 10000. GetMap, 200 m square, 1000 × 1000 px, `EPSG:25832`, `image/jpeg`: 178 KB. |
| Orthophoto, tiles | WMTS `https://wmts.datafordeler.dk/GeoDanmarkOrto/orto_foraar_wmts/1.0.0/WMTSCapabilities.xml` | Not needed; the WMS is enough. |
| Terrain model | WCS `https://wcs.datafordeler.dk/DHMNedboer/dhm_wcs/1.0.0/WCS`, coverage `dhm_terraen` | WCS 1.0.0, `crs=EPSG:25832`, `format=GTiff`, Float32 GeoTIFF, no compression. 200 m at 200 × 200 px: 160 KB; 400 m at 1000 × 1000 px: 4 MB; 2 km at 4000 × 4000 px: 54 MB (answered). The guide of Datafordeler names UTM 32N and GeoTIFF as the only choice. `Fees` and `AccessConstraints` `NONE`. |
| Surface model | same WCS, coverage `dhm_overflade` | Same interface; with the terrain model it gives the nDSM. |
| Rendered DHM maps | WMS `https://wms.datafordeler.dk/DHMNedboer/dhm/1.0.0/WMS` | Layers `dhm_terraen_skyggekort`, `dhm_overflade_skyggekort`, `dhm_kote_0_5_m`, `dhm_kote_2_5_m`, `dhm_kurve_0_25_m`, `dhm_kurve_0_5_m`, `dhm_kurve_traditionel`: pictures, no heights. Not used. |
| Buildings and land use | WFS `https://wfs.datafordeler.dk/GEODKV/GEODKV_WFS/1.0.0/WFS` (GeoDanmark Vektor), types `geodkv_v001:<name>_current` | Answers `200` (2026-12-22); the paths `GeoDanmark60/...`, `GEODKV/WFS`, `BBR/WFS`, `MAT/WFS`, `DAGI/WFS` answer `503`. `outputFormat=application/json` gives GeoJSON in `srsName=EPSG:25832`; `sortBy`, `count` and `startIndex` page it; `count` is not capped (1998 buildings in one answer). Types read: `bygning`, `skov` (`anvendelse` `Skov` or `Plantebælte`), `kratbevoksning`, `hede`, `vaadomraade`, `soe`, `sandklit`. Roads are lines (`vejmidte`, `vejkant`). The capabilities repeat the key in every address: never print them. Possibly on Datafordeler's list of phased-out services (2026). |
| Buildings, register | WFS `https://wfs.datafordeler.dk/BBR/BBR_WFS/1.0.0/WFS`, types `bbr_v001:bygning_current`, `tekniskanlaeg_current` | Answers `200`, but a building is a point (`byg404Koordinat`) with its use (`byg021BygningensAnvendelse`) and its year, no footprint. Could give the use of a building later. |
| Point clouds | `https://api.datafordeler.dk/FileDownloads/v1.0/GetAvailablePointCloudFileDownloads` (list) and `GetPointCloudMultipleFiles` (`register=dhm`, `datasetname=punktsky`, `version=1`, bbox in EPSG:25832, ZIP of 1 x 1 km LAZ tiles), key as `apiKey` | Found in the Datafordeler documentation (file download, point cloud based). On 2026-12-22 every point cloud method answered `503` for hours while the raster method of the same host answered `200`; the tiles, their size and their classes are not checked. |
| Protected areas | WFS `https://arealeditering-dist-geo.miljoeportal.dk/geoserver/wfs`, types `dai:habitat_omr` and `dai:fugle_bes_omr` (Natura 2000 habitat and bird protection areas of the Miljøstyrelsen) | Open, no key (2026-12-22). `outputFormat=application/json` gives GeoJSON in `srsName=EPSG:25832`, bbox as `urn:ogc:def:crs:EPSG::25832`. Properties: `Objektnavn` (name), `Loc_ident` (`SAC127`, `SPA111`), `Site_ident`, `Status`, `Gyldig_fra`. A second copy of the layers: `https://wfs2-miljoegis.mim.dk/vp3_2endelig2025/ows`. The national conservation orders (fredninger) are not found. |
| Monuments | WFS `https://www.kulturarv.dk/ffgeoserver/public/wfs`, types `public:fundogfortidsminder_areal_fredet`, `_punkt_fredet`, `_linje_fredet` (protected ancient monuments; GeoJSON, no key) | Read for the permit notes (ADR 0273). The licence is not confirmed. The other WFS, `https://kulturarv.slks.dk/api/ows/ff/wfs`, answers only GML 3.2 and is not used. Listed buildings (Fredede bygninger) not found yet. |
| Municipalities | `https://api.dataforsyningen.dk/kommuner` | Answers `401` since 2026-12 (needs a token of Dataforsyningen). Datafordeler DAGI WFS answered `503`. Open question. |

## What follows for the build

- Terrain and orthophoto are covered by one key and one host family, in the CRS of the map (UTM 32N, `EPSG:25832`;
  Bornholm lies in zone 33, but every map uses UTM 32N, the scale error stays under 0.2 %, ADR 0270). Without the key
  the run stops at the orthophoto with an error that names `FREEMAPPER_DK_TOKEN`.
- Buildings and land use come from GeoDanmark (stage 2, ADR 0271), the paths from OSM (`download.geofabrik.de`, 500 MB).
- Licence: the SDFI's "Vilkår for brug af frie geografiske data" (November 2022, https://www.sdfe.dk): commercial and non-commercial use, source named, no suggested endorsement, a copy or link of the terms on request. Not yet checked: the WCS limits per request, the DHM flight dates.
- Hosts to name: `wms.datafordeler.dk`, `wcs.datafordeler.dk`, `wfs.datafordeler.dk`, `download.geofabrik.de`,
  `arealeditering-dist-geo.miljoeportal.dk`, `www.kulturarv.dk`.
