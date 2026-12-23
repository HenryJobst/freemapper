# Finland: reference of the sources

Probed live on 2026-12-22 with a free API key. Only what a request confirmed is marked as such.

## Access

| Service family | Host | Access |
|---|---|---|
| File service (OGC API Processes) | `avoin-paikkatieto.maanmittauslaitos.fi/tiedostopalvelu/ogcproc/v1` | API key, `api-key=` in the query or HTTP Basic. Without a key `401`. The download links of a result need no key. |
| Topographic database (OGC API Features) | `avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1` | API key. 128 collections (`rakennus`, `tieviiva`, `suo`, `jarvi`, `kallioalue`, `kivikko`, `kansallispuisto`, `luonnonsuojelualue`, `kunta` and more). |
| Open tile service (WMTS) | `avoin-karttakuva.maanmittauslaitos.fi/avoin/wmts/1.0.0/` | API key (`401` without). Layers `ortokuva`, `maastokartta`, `taustakartta`, `selkokartta`, `kiinteistojaotus`, tile matrix sets `ETRS-TM35FIN` and `WGS84_Pseudo-Mercator`. |
| OpenStreetMap | `download.geofabrik.de` | No key. `europe/finland-latest.osm.pbf` redirects to `europe/finland/finland-latest.osm.pbf`, 780 MB. |

- The key is made in the service My Account (Oma tili) of maanmittauslaitos.fi. The adapter reads it from
  `FREEMAPPER_FI_TOKEN` and never writes it into a file, a message or a recording. The 404 page of the services
  repeats the address with the key; the fetcher removes it.
- Licence of the open data: the NLS open data licence, CC BY 4.0 (the wording of the credit is not confirmed by the NLS).

## Terrain model

`POST .../processes/korkeusmalli_2m_bbox/execution` with `{"id":"korkeusmalli_2m_bbox","inputs":{"boundingBoxInput":
[minE,minN,maxE,maxN],"fileFormatInput":"TIFF"}}` (EPSG:3067, at most 100 km², about 0.63 MB/km²). Answer `201` with
`jobID`; `GET .../jobs/{id}` gives `status` (`accepted`, `running`, `successful`, `failed`, `dismissed`);
`GET .../jobs/{id}/results` lists `results[].path`, a GeoTIFF of Float32, 2 m cells, uncompressed, NoData -9999,
tie point at the north-west corner of the box. A box of 1 km² was ready in under 3 seconds. Other processes of the
service: `laserkeilausaineisto_05_karttalehti` (LAZ, 5.1 MB/km²), `ortoilmakuva_karttalehti` (110 MB per sheet),
`maastotietokanta_bbox` (GeoPackage, 0.3 MB/km²), `3d-rakennukset_karttalehti`, `rinnevarjoste_karttalehti`.
No WCS or WMS for the terrain was found (404 on the paths tried).

## Orthophoto

`.../ortokuva/default/ETRS-TM35FIN/{zoom}/{row}/{col}.jpg`, 256 px tiles. The matrix starts at (-548576, 8388608)
and zoom 0 has 8192 m per pixel, so zoom 15 has 0.25 m and zoom 16 answers `404`. A tile of 64 m a side is about
14 KB.

## Permit notes (not yet built, no key needed)

- Museovirasto, `geoserver.museovirasto.fi/geoserver/rajapinta_suojellut/wfs`: ancient monuments under the
  Antiquities Act (`200`); protected buildings are not in it.
- Syke, `paikkatiedot.ymparisto.fi/geoserver/inspire_ps/wfs`: protected areas (`200`); the boundaries come mostly from
  Metsähallitus.
- The topographic database itself holds `kansallispuisto`, `luonnonsuojelualue`, `rauhoitettukohde` and `kunta`.

## What follows for the build

- Stage 1 (ADR 0276): terrain and orthophoto. Stage 2 (ADR 0277): buildings and land use from `maastotiedot`. Stage 3: laser
  point clouds. Stage 4: permit notes. Stage 5: examples and publication.
- Hosts to name: `avoin-paikkatieto.maanmittauslaitos.fi`, `avoin-karttakuva.maanmittauslaitos.fi`,
  `download.geofabrik.de`.

## Stage 2: the topographic database (checked 2026-12-23)

- `GET https://avoin-paikkatieto.maanmittauslaitos.fi/maastotiedot/features/v1/collections/<name>/items` with
  `f=json`, `limit`, `bbox=minE,minN,maxE,maxN`, `bbox-crs` and `crs` as
  `http://www.opengis.net/def/crs/EPSG/0/3067`. `Accept: application/geo+json` gives 406; use `f=json`.
- The answer is a FeatureCollection in EPSG:3067 with `links` (`self`, `alternate`, `next`). The `next` link repeats the
  request with the key in it; its `next=` token is the cursor. There is no `numberMatched`.
- `rakennus` (buildings): polygons with `mtk_id`, `kohdeluokka` (42212, 42222 and others), `kayttotarkoitus` (a code),
  `kerrosluku`, `korkeusarvo`.
- Areas of land: `suo`, `soistuma`, `jarvi`, `virtavesialue`, `kallioalue` (`kohdeluokka` 34100), `kivikko`,
  `hietikko`, `maatalousmaa` (32612), `niitty`, `hautausmaa`, `urheilujavirkistysalue` (33100), `puisto`. Every feature
  has `mtk_id`, `sijaintitarkkuus`, `aineistolahde`, `alkupvm`, `kohderyhma`, `kohdeluokka`.
- No forest collection: `metsamaankasvillisuus` and `metsamaanmuokkaus` are details of forest land, not its area.
