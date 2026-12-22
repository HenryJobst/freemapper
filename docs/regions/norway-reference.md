# Norway: reference of the Kartverket and Geonorge services

Probed live on 2026-12-22 with plain `curl`, no key and no login unless a row says so. This is a
first source check, not an adapter: nothing here is built yet.

## Verdict

| Product | Open without login | Note |
|---|---|---|
| Terrain model | yes | WCS `hoyde-dtm_somlos`, 0.25 m native grid, EPSG:25833 |
| Surface model | probably | WCS `hoyde-dom_somlos`, capabilities only |
| Orthophoto | **no** | token needs a GeoID account, which a private person does not get (user, 2026-12-22) |
| Buildings, land use, paths | OSM only | the FKB vectors are Norge digitalt; `wms.fkb` serves pictures only |
| Point clouds | not settled | download lives behind `hoydedata.no/LaserServices` |
| Permit notes | yes | Miljødirektoratet, Riksantikvaren (WFS), Geonorge kommuneinfo |

## Services (probed)

| Product | Service | Notes |
|---|---|---|
| Terrain model | WCS `https://wcs.geonorge.no/skwms1/wcs.hoyde-dtm_somlos`, coverage `las_dtm` | WCS 1.0.0; `Fees` `NONE`, `AccessConstraints` `None`; CRS `EPSG:25833` and `EPSG:4326`; GeoTIFF, Float32; native grid 0.25 m, extent x -516478 to 1211121, y 6399795 to 9013488; `BBOX=262000,6649000,263000,6650000&WIDTH=1000&HEIGHT=1000` gave a 1000×1000 TIFF of 4 MB |
| Surface model | WCS `…/wcs.hoyde-dom_somlos` | same interface; only the capabilities answered so far |
| Height at a point | `https://ws.geonorge.no/hoydedata/v1/` (OpenAPI at `/openapi.json`) | `datakilder`: `dtm1`, `dom1`, `dybdekurver`, `hoydekurver`, `innsjohoyde`; points only, no grid |
| Pictures of FKB | WMS `https://wms.geonorge.no/skwms1/wms.fkb` | layers `bygning`, `ar5`, `arealbruk`, `veg`, `traktorveg_sti`, `vann_omrade`, `hoydekurver_1m`, …; `GetMap` in EPSG:25833 answers PNG; `GetFeatureInfo` refuses `text/xml` |
| Building points | WFS `https://wfs.geonorge.no/skwms1/wfs.matrikkelen-bygningspunkt` | points, no outlines |
| Municipality | `https://ws.geonorge.no/kommuneinfo/v1/punkt?nord=…&ost=…&koordsys=4258` | JSON with `kommunenavn`, `kommunenummer`, `fylkesnavn` |
| Nature reserves | ArcGIS `https://kart.miljodirektoratet.no/arcgis/rest/services/vern/MapServer` | layers `naturvern_omrade` (0), `naturvern_klasser_omrade` (1), `foreslatt_naturvern_omrade` (4) |
| Cultural heritage | WFS `https://wfs.geonorge.no/skwms1/wfs.kulturminner` | types `Enkeltminne`, `Lokalitet`, `Sikringssone` |
| Administrative units | WFS `https://wfs.geonorge.no/skwms1/wfs.administrative_enheter` | capabilities answer; type names not read yet |
| OSM | `https://download.geofabrik.de/europe/norway-latest.osm.pbf` | reachable (range request answered 206); size not read |

Hosts to name: `wcs.geonorge.no`, `ws.geonorge.no`, `wfs.geonorge.no`, `kart.miljodirektoratet.no`,
`download.geofabrik.de`.

## Orthophoto: none

Kartverket closed the open services. `wms.geonorge.no/skwms1/wms.nib` and `wms.nib-prosjekter` answer
`Bruker kan ikke autentiseres`; `opencache.statkart.no` does not answer. The successors
(`tilecache.norgeibilder.no`, `services.norgeibilder.no`) need a token from a GeoID account. A private
person gets no GeoID account; Kartverket points to the open data of
<https://kartkatalog.geonorge.no/no> (user, 2026-12-22). A search of that catalogue for open data
finds no national orthophoto, only Svalbard (`NP Ortofoto Svalbard WMTS`, Norsk Polarinstitutt) and
single municipalities. So a Norwegian map has no orthophoto template, as in Great Britain.

## FKB vectors: not open

The product sheets of FKB-Bygning, FKB-BygnAnlegg and the other FKB datasets name the Norge digitalt
licence: free for partners, others buy through a reseller. The download API
(`nedlasting.geonorge.no`) answered with HTML only; whether it serves FKB anonymously is not
settled. Until it is, buildings, land use and paths come from OSM.

## Open points

1. Point clouds: find the API behind `hoydedata.no/LaserServices` and its terms.
2. Surface model: one `GetCoverage` of `hoyde-dom_somlos`.
3. Where the terrain model has no laser coverage: what the WCS returns (nodata, a coarser model).
4. Licence text of the terrain model (the capabilities say `NONE`; name it from the metadata record).
5. Open candidates from the catalogue (facet `dataaccess` = `Åpne data`, found 2026-12-22, none read yet): NVDB Vegnett Pluss (roads, download), NIBIO `AR50` WFS and `FKB-AR5 Forvaltning` WMS (land use), SR16 forest resource map 16 m (raster and vector, download), SSB `Bygninger på rutenett`, Riksantikvaren `Freda bygninger` and `SEFRAK-bygninger` (WFS), `Høyde DOM1` (download). Check licence and coverage of each.
6. Administrative units and monuments: read the type names and test a `GetFeature`.
7. UTM zone: the WCS serves EPSG:25833 only; a map in zone 32 or 35 needs a warp.
