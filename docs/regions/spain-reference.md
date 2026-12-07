# Spain: data sources

Checked on 2026-12-07. Mainland Spain and the Balearic Islands. Not covered: the Canary Islands (UTM 28, outside the
zones 29 to 34 of the pinned `Crs`), Ceuta and Melilla.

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

### Orthophoto: WMS

`https://www.ign.es/wms-inspire/pnoa-ma?service=WMS&version=1.3.0&request=GetMap&layers=OI.OrthoimageCoverage&styles=&crs=EPSG:25830&bbox=…&width=…&height=…&format=image/jpeg`
works for `EPSG:25829`, `25830` and `25831` (also 32629 to 32631); the axis order of 25830 is easting, northing.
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
extracts, not as the country border.

## Outlines

`crates/adapters/es/data/extracts.geojson` holds the 16 polygons with `id`, `name`, `path` (without
`-latest.osm.pbf`) and `megabytes`. `crates/adapters/es/data/spain.geojson` is their union (each buffered by 0.0005
degrees and back), simplified to 100 m in EPSG:25830, one MultiPolygon in WGS 84. Because Geofabrik's polygons are
coarse, the outline includes sea between the mainland and the Balearic Islands, Gibraltar and a strip of the
Pyrenees border; Las Palmas, Lisbon, Andorra and Perpignan are outside, Madrid, A Coruña, Barcelona and Palma
inside. A later stage can cut the outline with a finer border.

## In freemapper (stage 1, ADR 0245)

- Credit lines: `Obra derivada de PNOA y MDT, CC BY 4.0 scne.es, <day>` for terrain and orthophoto, and
  `Edificios: © Dirección General del Catastro, <day>` for the buildings; `<day>` is the day of the download. Neither
  names the result "cartografía catastral" or "información catastral".
- Terrain: the coverage `Elevacion25830_5` in pieces of at most 1000 × 1000 cells, interpolated to the 1 m grid of the
  map and moved into zone 29 or 31 where the map lies there; each download gives the warning
  `warning-terrain-coarse-source`. No surface model, so no nDSM.
- Buildings: 300 m tiles, one request every 0.5 s, one retry per tile, duplicates removed by `gml:id`. Tiles that still
  fail give `warning-catastro-tiles-missing` with their share. An area where every tile answers empty is an error only
  where it meets Navarre or the Basque Country (the extract polygons of `navarra` and `pais-vasco`); the engine then
  warns and keeps the OSM buildings. The raw GML is never written to the cache or the project.
- The region is `Coverage::Rasters`: land use comes from OpenStreetMap.

## Live checks

`freemapper fetch` of a sprint map of 400 m × 300 m (500 m × 400 m with the buffer, four cadastre tiles) on
2026-12-07, with an empty cache. The time includes the first download of the OSM extract, which takes most of it.

| Area | Zone | Time | OSM extract | Project data | Catastro buildings | Warnings |
|---|---|---:|---:|---:|---:|---|
| Madrid, Puerta del Sol | 30 | 155 s | 82 MB (madrid) | 2.4 MB | 346 | 5 m terrain |
| A Coruña, Praza de María Pita | 29 | 114 s | 112 MB (galicia) | 2.6 MB | 518 | 5 m terrain |
| Barcelona, Barri Gòtic | 31 | 141 s | 273 MB (cataluna) | 3.1 MB | 469 | 5 m terrain |

The first run failed at the terrain in all three areas, because the boxes were off the 5 m grid (see "Terrain: WCS").

## Portugal (not in this stage)

Probes of 2026-12-07: orthophoto 25 cm (DGT OGC API and WMS `ortos2018`), land cover (COS 2018 to 2025), the
cadastre of parcels (`cadastro`) and contour lines and spot heights as vectors. There is **no open terrain model
service**: the 2 m and 0.5 m LiDAR models are downloads behind a DGT account and cover the coast and a few
municipalities only. A map without terrain would be a preview like Thuringia. Issue #227 is the place for it.

## Canary Islands, Ceuta, Melilla

The Canary Islands lie in UTM zone 28 and Ceuta and Melilla in Africa; the pinned `Crs` has zones 29 to 34 only. The
IGN services cover them, so a later stage that adds zone 28 can use the same requests with the matching EPSG
(REGCAN95 / UTM 28, 4083 is in the WCS coverage list). Until then they are "outside the supported states".
