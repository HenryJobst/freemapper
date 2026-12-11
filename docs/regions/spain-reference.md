# Spain: data sources

Checked on 2026-12-07. Mainland Spain, the Balearic Islands and (since stage 2, ADR 0247) the Canary Islands. Not
covered: Ceuta and Melilla.

## Licence

No term read at the original pages restricts use or passing on of a map made from the data. Two points need care
(see "Cadastre").

### IGN España: terrain model (MDT) and orthophoto (PNOA)

- Licensor: Instituto Geográfico Nacional (IGN) of Spain, published through the Centro Nacional de Información
  Geográfica (CNIG) and the Sistema Cartográfico Nacional (SCNE).
- Licence: CC BY 4.0 (<http://creativecommons.org/licenses/by/4.0/>), set by the Orden FOM/2807/2015 (BOE
  2015-12-26, article 4: use is "libre y gratuito, siempre que se mencione el origen y propiedad de los datos").
  The CNIG download centre (<https://centrodedescargas.cnig.es/CentroDescargas/politica-datos>, read 2026-12-07)
  says the licence "ampara el uso libre y gratuito para cualquier propósito legítimo", the only strict duty being to
  name the origin and ownership. Licence text of the IGN:
  <http://www.ign.es/resources/licencia/Condiciones_licenciaUso_IGN.pdf> (read 2026-12-07).
- Required credit, form `<product> <date> CC-BY 4.0 <producers>`, shown visibly with the data, at the foot of the
  map or image. For a derived work the form is `Obra derivada de <product> <date> CC-BY 4.0 <producers>` (their
  example: `Obra derivada de PNOA 2010-2013 CC-BY scne.es`). A shortened form `CC-BY 4.0 <producers> <date>` is
  allowed for reasons of space.
- Product table (<http://www.scne.es/tablaProductos.php>, read 2026-12-07): `PNOA <year> CC-BY 4.0 scne.es`
  (orthophotos of the flights; the table lists flights 2004 to 2023), `MDT05-cob1 2008-2015 CC-BY 4.0 scne.es`,
  `MDT25-cob1 2008-2015`, `MDT25-cob2 2015-2021`, `LiDAR-PNOA-cob3 2022-2025 CC-BY 4.0 scne.es`.
- Both services state it in their capabilities: WCS `mdt` and WMS `pnoa-ma` answer `Fees: No se aplican condiciones`
  and `AccessConstraints: CC BY 4.0 scne.es` (2026-12-07).
- Not settled by the pages: which row of the table names the 5 m coverage `Elevacion25830_5` and the dated flights
  behind the WMS `pnoa-ma` (a rolling "máxima actualidad" mosaic). The credit line must therefore use the service's
  own string `CC BY 4.0 scne.es` plus the product names, or the dates must be read from the service metadata.
- The second-coverage products MDT02 and MDS02 are listed at <https://pnoa.ign.es/web/portal/pnoa-lidar/productos-a-descarga>
  and in the CNIG download centre (<https://centrodedescargas.cnig.es/CentroDescargas/modelo-digital-terreno-mdt02-segunda-cobertura>,
  <https://centrodedescargas.cnig.es/CentroDescargas/modelo-digital-superficies-mds02-segunda-cobertura>). Their file
  listing can be queried by map bounds. The binary download action requires the portal's CAPTCHA flow; freemapper
  writes the official per-file detail links to `second-coverage-tiles.md`. Put downloaded MDT02 tiles in
  `data/second-coverage/mdt02/` and MDS02 tiles in `data/second-coverage/mds02/` in the project, using their listed
  filenames, then run `fetch` or `run` online again. Valid 2 m MDT02 cells replace the 5 m IGN terrain; the 5 m
  model fills uncovered and no-data cells and the run reports its share. MDS02 tiles supply the surface model and
  nDSM where they cover the map. This does not automate the CAPTCHA-gated binary download.

### Dirección General del Catastro (INSPIRE services)

- Licensor: Dirección General del Catastro (Ministerio de Hacienda).
- Licence: "Licencia de acceso y uso de los servicios y conjuntos de datos INSPIRE de la Dirección General del
  Catastro", version 1.0, July 2016: <https://www.catastro.hacienda.gob.es/webinspire/documentos/Licencia.pdf>
  (read 2026-12-07; linked from <https://www.catastro.hacienda.gob.es/webinspire/index.html>). It is its own licence,
  not CC BY, and it prescribes **no credit wording**.
- Terms that matter:
  1. Use of the web services is allowed for the licensee's own use, or to make and distribute new value-added
     products, "siempre que ésta sea transformada por el interesado". Public use, including commercial, is allowed
     for information that was transformed (art. 21 of the Ley de Propiedad Intelectual).
  2. The original information as delivered may not be passed on, "ni por Internet ni por ningún otro medio", without
     transformation. Consequence for freemapper: a map is a transformed work, but the raw GML must not be published
     (not in `data/` of a shared project, not in the repository, not in an example).
  3. The transformation must not change the content or its sense, and a new product must not pose as the Catastro's
     own: it must not be called "cartografía catastral", "información catastral" or similar.
  4. The data may be out of date or wrong; the Catastro is not liable for what is made from it; the licensee bears
     third-party claims.
  5. The service may be suspended for a user whose load harms the others; a licence can be revoked for misuse.
- The credit line in the design ("© Dirección General del Catastro") is a courtesy, not a duty of the licence. Do
  not write "cartografía catastral" or "información catastral" in a map title, a credit or the README row.

## Services

| Product | Host | Request |
|---|---|---|
| Terrain model | `servicios.idee.es` | WCS 2.0.1 `/wcs-inspire/mdt`, coverage `Elevacion25830_5` |
| Orthophoto | `www.ign.es` | WMS 1.3.0 `/wms-inspire/pnoa-ma`, layer `OI.OrthoimageCoverage` |
| Second-coverage MDT02/MDS02 listings | `centrodedescargas.cnig.es` | Public map-bounds search; detail links saved in `second-coverage-tiles.md`; binary downloads require CAPTCHA |
| Buildings | `ovc.catastro.meh.es` | WFS 2.0 `/INSPIRE/wfsBU.aspx` |
| OSM | `download.geofabrik.de` | regional extracts `europe/spain/<id>/<id>-latest.osm.pbf` |

No key, no account. Requests carry only the fixed `freemapper-dev` style User-Agent.

### Terrain: WCS

Coverages are named `Elevacion<EPSG>_<m>` with EPSG 25830, 4258, 4326 and 4083 and steps 1000, 500, 200, 25 and 5 m.
5 m is the finest (from PNOA-LiDAR). There is no coverage for 25829 or 25831: zones 29 and 31 are requested in
25830 (or 4258) and reprojected by freemapper.

```
https://servicios.idee.es/wcs-inspire/mdt?service=WCS&version=2.0.1&request=GetCoverage
  &coverageId=Elevacion25830_5&format=application/asc&subset=x(406000,406200)&subset=y(4531000,4531200)
```

- `format=image/tiff` answers **int16 whole metres**. That is unusable for contours. Re-checked: 200 m square at
  Segovia, 3656 bytes of GeoTIFF.
- `format=application/asc` answers **float ASCII** (heights with three decimals: 1023.698, 1023.970 and so on). The
  body is `multipart/related; boundary=wcs`: a CRLF, `--wcs`, part headers (`Content-Type: application/asc`,
  `Content-ID: coverage/out.asc`), an empty line, then the grid. It starts with `ncols`, `nrows`, `xllcorner`,
  `yllcorner`, `cellsize` (and `NODATA_value` where there is no data); rows run from the north. A 200 m square gives
  40 × 40 cells at `cellsize 5`. The reader must strip the wrapper and the closing `--wcs--`.
- The box must lie on the 5 m grid. Otherwise the answer stretches the cells and writes `dx` and `dy` (4.98 and
  4.99 m in a probe at Madrid, 2026-12-07) instead of `cellsize`; freemapper rounds each request outward to whole
  cells.
- An error comes as HTTP 200 with an XML `ExceptionReport`.
- Surface model: none found (`wcs-inspire/mds` resets the connection). No nDSM in stage 1.
- Canary Islands: the 25830 coverage holds nothing there. `Elevacion4083_5` (REGCAN95 / UTM 28N, EPSG:4083) has them,
  in no other UTM CRS. Its grid origin is 188200 / 3255100, so the 5 m grid is the same whole-cell grid as above. The
  subsets are metres of EPSG:4083, and freemapper sends the metres of its EPSG:25828 map unchanged: REGCAN95 and
  ETRS89 agree to well under a metre. Probe at Santa Cruz de Tenerife (2026-12-07):
  `coverageId=Elevacion4083_5&format=application/asc&subset=x(377000,377500)&subset=y(3149500,3150000)` answers
  100 × 100 cells with `cellsize 5`. The header has **no `NODATA_value` line**, and sea cells are `0.000`; freemapper
  keeps them as heights (the coast is at 0 m). The multipart answer has three parts, `out.asc`, `out.asc.aux.xml` and
  `out.prj`, and ends with `--wcs--`; the reader stops at the first boundary after the grid.

### Orthophoto: WMS

`https://www.ign.es/wms-inspire/pnoa-ma?service=WMS&version=1.3.0&request=GetMap&layers=OI.OrthoimageCoverage&styles=&crs=EPSG:25830&bbox=…&width=…&height=…&format=image/jpeg`
works for `EPSG:25829`, `25830` and `25831` (also 32629 to 32631); the axis order of 25830 is easting, northing. On
the Canary Islands `crs=EPSG:25828` answers the same imagery as `EPSG:4083` (probe of 2026-12-07).
Re-checked: 400 × 400 px for 200 m answers a 39 kB JPEG.

### Buildings: Catastro WFS

```
https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx?service=wfs&version=2&request=getfeature
  &typenames=bu:Building&srsname=EPSG::25830&bbox=406000,4531000,406300,4531300,urn:ogc:def:crs:EPSG::25830
```

- `version=2` (not `2.0.0`), `typenames=bu:Building`, `srsname=EPSG::25830` (double colon). The CRS goes **after** the
  four numbers in `bbox`; putting `urn:…:25830` in front gives `The BBOX parameter has a not numeric character`.
- Size limits (Segovia old town, 2026-12-07): 300 m × 300 m answers in about 5 s with 167 kB; 1 km × 1 km answered
  after 30 s with 1 MB (earlier probe: timeout); 2 km × 2 km answers HTTP 200 with an `ExceptionReport`
  `Area of extension out of limits`. Plan with 300 m tiles.
- GML (`gml:FeatureCollection`, `ES.SDGC.BU`), encoding ISO-8859-1, INSPIRE building schema (`bu-ext2d`, `bu-core2d`).
- Navarre and the Basque Country have their own foral cadastres; the service holds no buildings there.
- Canary Islands: only `srsname=EPSG::32628` with the box urn `urn:ogc:def:crs:EPSG::32628` (WGS 84 / UTM 28N) answers
  there. `EPSG::25828` and `EPSG::4083` answer HTTP 200 with an `ExceptionReport` `No records founded for BBOX and SRS
  provided` (probe at Santa Cruz de Tenerife, 2026-12-07; the same box in 32628 gave 276 buildings in 1.2 MB).
  freemapper asks in 32628 and reads the coordinates as EPSG:25828. WGS 84 and ETRS89 differ there by under about a
  metre (the drift of the African plate since 1989), which is below what a sprint map draws.
- Bulk files: ATOM per province and municipality under `www.catastro.hacienda.gob.es/INSPIRE/Buildings/`. That host's
  certificate chain is incomplete (curl: `unable to get local issuer certificate`; the PDF of the licence on the same
  host fails the same way), so it needs a pinned intermediate as in ADR 0023. Recorded as follow-up, not used.
  `ovc.catastro.meh.es` verifies without a flag.

### OpenStreetMap

Geofabrik index `https://download.geofabrik.de/index-v1.json` (2026-12-07): 18 regional extracts under
`europe/spain` (ids as below), 16 of them without Ceuta and Melilla. Sizes in MB (HEAD `Content-Length`): andalucia
199, aragon 96, asturias 37, cantabria 36, castilla-la-mancha 108, castilla-y-leon 180, cataluna 275, extremadura 40,
galicia 113, islas-baleares 47, la-rioja 15, madrid 86, murcia 35, navarra 38, pais-vasco 70, valencia 142. The
polygons are coarse clipping polygons that run out over the sea and over borders; they are used for choosing the
extracts, not as the country border. The Canary Islands are the extract `canary-islands` under `africa`
(`africa/canary-islands/canary-islands-latest.osm.pbf`, 60,885,590 bytes, 58 MB, 2026-12-07).

## Outlines

`crates/adapters/es/data/extracts.geojson` holds the 17 polygons with `id`, `name`, `path` (without
`-latest.osm.pbf`) and `megabytes`. `crates/adapters/es/data/spain.geojson` is their union (each buffered by 0.0005
degrees and back), simplified to 100 m in EPSG:25830, one MultiPolygon in WGS 84. Because Geofabrik's polygons are
coarse, the outline includes sea between the mainland and the Balearic Islands, Gibraltar and a strip of the
Pyrenees border; Las Palmas, Lisbon, Andorra and Perpignan are outside, Madrid, A Coruña, Barcelona and Palma
inside. A later stage can cut the outline with a finer border.

The outline of the Canary Islands is Geofabrik's polygon of `canary-islands` as it is: seven corners around the
seven islands, mostly sea, so no simplification. It holds Santa Cruz de Tenerife, Las Palmas, Arrecife and Valverde
(El Hierro) and leaves out the African coast (Agadir, Tarfaya, Laayoune), Madeira and the Savage Islands. Both
polygons are the parts of one MultiPolygon in `spain.geojson`.

## In freemapper (stage 1, ADR 0245)

- Credit lines: `Obra derivada de PNOA y MDT, CC BY 4.0 scne.es, <day>` for terrain and orthophoto, and
  `Edificios: © Dirección General del Catastro, <day>` for the buildings; `<day>` is the day of the download. Neither
  names the result "cartografía catastral" or "información catastral".
- Terrain: the coverage `Elevacion25830_5` in pieces of at most 1000 × 1000 cells, interpolated to the 1 m grid of the
  map and moved into zone 29 or 31 where the map lies there; each download gives the warning
  `warning-terrain-coarse-source`. No surface model, so no nDSM.
- Buildings: 300 m tiles, one request every 0.5 s, one retry per tile, duplicates removed by `gml:id`. Tiles that still
  fail give `warning-catastro-tiles-missing` with their share. This stage used OSM buildings in Navarre and the
  Basque Country. ADR 0250 adds their regional services. The raw GML is never written to the cache or project.
- The region is `Coverage::Rasters`: land use comes from OpenStreetMap.

## In freemapper (stage 2, the Canary Islands, ADR 0247)

- A map whose centre lies west of 12° W is in ETRS89 / UTM 28N (EPSG:25828, `Crs::Utm28` of freemapper-core v0.41.0;
  OCAD grid code 63001).
- Terrain: the coverage `Elevacion4083_5`, asked with the map's own metres and laid on the 1 m grid without a
  reprojection. Other zones keep `Elevacion25830_5`.
- Orthophoto: the same WMS with `crs=EPSG:25828`.
- Buildings: the same tiles, asked in `EPSG::32628`; the coordinates are taken as EPSG:25828.
- OSM: the extract `africa/canary-islands`; its polygon is the outline of the islands.

## Regional building cadastres (ADR 0250)

| Area | WFS endpoint | Type name | Credit (followed by the fetch day) |
|---|---|---|---|
| Navarre | `https://inspire.navarra.es/services/BU/wfs` | `BU:Building` | Edificios: Servicio proporcionado por el Gobierno de Navarra. (CC BY 4.0) |
| Araba/Álava | `https://geo.araba.eus/WFS_INSPIRE_BU` | `INSPIRE_BU:BU.Building` | Edificios: © Diputación Foral de Álava (CC BY 4.0) |
| Gipuzkoa | `https://b5m.gipuzkoa.eus/inspire/wfs/gipuzkoa_wfs_bu` | `bu-ext2d:Building` | Edificios: © Diputación Foral de Gipuzkoa, https://b5m.gipuzkoa.eus (CC BY 4.0) |
| Bizkaia | `https://geo.bizkaia.eus/arcgisserverinspire/rest/services/Catastro/Buildings/MapServer/exts/InspireFeatureDownload/service` | `bu-core2d:Building` | Edificios: © Diputación Foral de Bizkaia (CC BY 4.0) |

The licence and service descriptions are published by the [Government of Navarre](https://geoportal.navarra.es/es/inspire),
[GeoAraba](https://geo.araba.eus/es/servicios-web), [Gipuzkoa B5M](https://b5m.gipuzkoa.eus/web5000/es/informacion-legal)
and the [INSPIRE catalogue for Bizkaia](https://datos.gob.es/en/catalogo/e0dat0002-download-service-wfs-buildings-of-bizkaia-spain).
The provincial outlines are derived from [IGN administrative units](https://api-features.ign.es/collections/administrativeunit),
CC BY 4.0 ign.es. The feature IDs in download order are `1174488`, `1174458`, `1174477` and `1174505`.
Only those four outlines are embedded in `crates/adapters/es/data/cadastres.geojson`.

The regional WFS requests use `version=2.0.0`, `srsName=urn:ogc:def:crs:EPSG::25830` and
`bbox=minLat,minLon,maxLat,maxLon,urn:ogc:def:crs:EPSG::4326`. The output is GML 3.2 with points in
easting, northing order. The 300 m city-centre probes on 2026-12-08 returned 307 buildings in Pamplona,
192 in Vitoria-Gasteiz, 193 in Donostia and 94 in Bilbao, with no next-page link. The Araba/Álava and
Gipuzkoa services reported the same number matched and returned. Navarre and Bizkaia reported
`numberMatched="unknown"`. Gipuzkoa returned about 2.5 MB for that square.
## Optional elevation files (ADR 0251)

The [CNIG download centre](https://centrodedescargas.cnig.es/CentroDescargas/modelos-digitales-elevaciones)
has the 2 m terrain model MDT02 and surface model MDS02 from the second PNOA LiDAR survey. Their COG files
are indexed by MTN25 sheet and offered as UTM GeoTIFFs in ETRS89 or WGS 84. freemapper lists the ETRS89
copies under the map. The download centre's file detail page opens in the browser, where the user completes
the download.

The public file list accepts a form POST to `/CentroDescargas/archivosTotalesSerieVisor` with
`codAgr=MOMDT`, `codSerie=MDT02` or `MDS02`, and the EPSG:4326 GeoJSON search polygon in `coordenadas`.
The HTML table gives the file name, size in MB and link to `detalleArchivo?sec=…`. Near Segovia, file
`MDT02-ETRS89-HU30-0483-1-COB2.TIF` is 79.93 MB (ID 10409926) and
`MDS02-ETRS89-H30-PM-2-0483-1.TIF` is 76.85 MB (ID 11610332). These are two whole sheets, even for
a small map.

Place the unchanged files in `<cache>/spain/mdt02/` and `<cache>/spain/mds02/`. The licensed source is
PNOA-LiDAR from IGN/CNIG under CC BY 4.0 scne.es. The 5 m WCS covers missing terrain; the nDSM is derived
only where the MDS02 files cover the map. The optional lookup is available on the mainland and Balearic Islands.

On 2026-12-09, Segovia exported with both CNIG files. Its nDSM and tree-cover raster were generated,
and the download list was removed. At the same contour interval, the 5 m export held 61 contours
with 2,701 vertices, while the 2 m export held 64 contours with 3,288 vertices. The browser served
the MDS02 file as `MDS02_ETRS89_H30_PM-2_0483-1.tif`. The cache matches either spelling.

## Live checks

`freemapper fetch` of a sprint map of 400 m × 300 m (500 m × 400 m with the buffer, four cadastre tiles) on
2026-12-07, with an empty cache. The time includes the first download of the OSM extract, which takes most of it.

| Area | Zone | Time | OSM extract | Project data | Catastro buildings | Warnings |
|---|---|---:|---:|---:|---:|---|
| Madrid, Puerta del Sol | 30 | 155 s | 82 MB (madrid) | 2.4 MB | 346 | 5 m terrain |
| A Coruña, Praza de María Pita | 29 | 114 s | 112 MB (galicia) | 2.6 MB | 518 | 5 m terrain |
| Barcelona, Barri Gòtic | 31 | 141 s | 273 MB (cataluna) | 3.1 MB | 469 | 5 m terrain |

The first run failed at the terrain in all three areas, because the boxes were off the 5 m grid (see "Terrain: WCS").

The Canary Islands (stage 2), 2026-12-07, the same 400 m × 300 m sprint box, `fetch` and then `run --pdf`. The cache
held no Canary extract before Tenerife; Las Palmas read it from the cache.

| Area | Zone | Fetch | Run | OSM extract | Project data | Catastro buildings | Warnings |
|---|---|---:|---:|---:|---:|---:|---|
| Santa Cruz de Tenerife, Plaza de España | 28 | 153 s | 62 s | 59 MB (canary-islands) | 3.0 MB | 402 | 5 m terrain |
| Las Palmas de Gran Canaria, Triana | 28 | 59 s | 59 s | cached | 3.4 MB | 400 | 5 m terrain |

Both maps lie in EPSG:25828, and their buildings match the orthophoto in place.


On 2026-12-08, `freemapper run --pdf` fetched and exported two sprint maps from the regional
cadastres. Pamplona (Plaza del Castillo) stored 493 buildings from Navarre. Donostia (Buen Pastor)
stored 288 buildings from Gipuzkoa. Both maps credit the regional cadastre, and the footprints
line up with the orthophoto. Both runs reported the 5 m terrain warning.

## Portugal (not in this stage)

Probes of 2026-12-07: orthophoto 25 cm (DGT OGC API and WMS `ortos2018`), land cover (COS 2018 to 2025), the
cadastre of parcels (`cadastro`) and contour lines and spot heights as vectors. There is **no open terrain model
service**: the 2 m and 0.5 m LiDAR models are downloads behind a DGT account and cover the coast and a few
municipalities only. A map without terrain would be a preview like Thuringia. Issue #227 is the place for it.

## Ceuta and Melilla

Ceuta and Melilla lie in Africa, in UTM zone 30. The IGN services cover them, but no outline or extract of
the adapter does; until a stage adds them they are "outside the supported states".
