# Norway: reference of the Kartverket and Geonorge services

Probed live on 2026-12-22 with plain `curl`, no key and no login unless a row says so. The
adapter `norway` is built on these sources (ADR 0274, 0275); the tables keep the first probe, the status is at the end.

## Verdict

| Product | Open without login | Note |
|---|---|---|
| Terrain model | yes | WCS `hoyde-dtm_somlos`, 0.25 m native grid, EPSG:25833 |
| Surface model | yes | WCS `hoyde-dom_somlos`, coverage `las_dom`, probed with a 1 km `GetCoverage` |
| Orthophoto | **no** | token needs a GeoID account, which a private person does not get (user, 2026-12-22) |
| Buildings, land use, paths | OSM only | the FKB vectors are Norge digitalt; `wms.fkb` serves pictures only |
| Point clouds | not settled | download lives behind `hoydedata.no/LaserServices` |
| Permit notes | yes | Miljødirektoratet; counties and municipalities from the WFS `wfs.administrative_enheter`; Riksantikvaren not read |

## Services (probed)

| Product | Service | Notes |
|---|---|---|
| Terrain model | WCS `https://wcs.geonorge.no/skwms1/wcs.hoyde-dtm_somlos`, coverage `las_dtm` | WCS 1.0.0; `Fees` `NONE`, `AccessConstraints` `None`; CRS `EPSG:25833` and `EPSG:4326`; GeoTIFF, Float32; native grid 0.25 m, extent x -516478 to 1211121, y 6399795 to 9013488; `BBOX=262000,6649000,263000,6650000&WIDTH=1000&HEIGHT=1000` gave a 1000×1000 TIFF of 4 MB |
| Surface model | WCS `…/wcs.hoyde-dom_somlos` | same interface, coverage `las_dom`; 1 km × 1 km at 1000 × 1000 gave a 4 MB TIFF (2026-12-22) |
| Height at a point | `https://ws.geonorge.no/hoydedata/v1/` (OpenAPI at `/openapi.json`) | `datakilder`: `dtm1`, `dom1`, `dybdekurver`, `hoydekurver`, `innsjohoyde`; points only, no grid |
| Pictures of FKB | WMS `https://wms.geonorge.no/skwms1/wms.fkb` | layers `bygning`, `ar5`, `arealbruk`, `veg`, `traktorveg_sti`, `vann_omrade`, `hoydekurver_1m`, …; `GetMap` in EPSG:25833 answers PNG; `GetFeatureInfo` refuses `text/xml` |
| Building points | WFS `https://wfs.geonorge.no/skwms1/wfs.matrikkelen-bygningspunkt` | points, no outlines |
| Municipality | `https://ws.geonorge.no/kommuneinfo/v1/punkt?nord=…&ost=…&koordsys=4258` | JSON with `kommunenavn`, `kommunenummer`, `fylkesnavn` |
| Nature reserves | ArcGIS `https://kart.miljodirektoratet.no/arcgis/rest/services/vern/MapServer` | layers `naturvern_omrade` (0), `naturvern_klasser_omrade` (1), `foreslatt_naturvern_omrade` (4) |
| Cultural heritage | WFS `https://wfs.geonorge.no/skwms1/wfs.kulturminner` | types `Enkeltminne`, `Lokalitet`, `Sikringssone` |
| Administrative units | WFS `https://wfs.geonorge.no/skwms1/wfs.administrative_enheter` | types `app:Fylke` and `app:Kommune`, GML 3.2 only, box in EPSG:25833; read for the permit notes (ADR 0275) |
| OSM | `https://download.geofabrik.de/europe/norway-latest.osm.pbf` | reachable (range request answered 206); size not read |

Hosts to name: `wcs.geonorge.no`, `wfs.geonorge.no`, `kart.miljodirektoratet.no`,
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

1. Point clouds: the catalogue record `Høydedata - laser` (f297e948-8a34-4e6c-9740-54b3a657f8d5) says most laser projects are open data, some limited to Norge digitalt users, and links only the viewer `hoydedata.no/LaserInnsyn2/`; it names no API. Not built (read 2026-12-23); the download behind the viewer is still to be found.
2. Where the terrain model has no laser coverage (probed at 560000,7750000 and 450000,8700000, UTM 33): the WCS answers 200 with a 1135-byte TIFF for 100 × 100 px, far too small for real heights. Read its values; most likely a nodata raster, to be treated as "no terrain here".
3. Licence of the terrain model: settled 2026-12-23. The catalogue records `Høyde DOM1` (35e66707-942c-4aa2-9945-d769c2aeba35) and `DTM1` (fd96e6c3-eff6-437c-8fd6-e7c4718b1bf8) name Creative Commons BY 4.0, open data. The credit line is `Kilde: Kartverket (CC BY 4.0)`.
4. Land use: decided 2026-12-23, not built. NIBIO `AR50` WFS `https://wfs.nibio.no/cgi-bin/ar50_2` is open (NLOD, type `ms:AR50`, GML 3.2 only, `application/json` is refused) and works, but it is made for 1:50 000: in the 1.2 km × 0.9 km of the Sognsvann example it holds 12 areas, 11 of them forest (`arealtype` 30), with a vertex every 14 to 22 m (3.8 mm on paper at 1:4000, 1.5 mm at 1:10 000), and three areas can weigh 6.5 MB. OSM is finer and the polygon edges would lie tens of metres off. The large-scale data are closed: `FKB-AR5`, `FKB-Arealbruk`, `DMK` and `Dyrkbar jord` are Norge digitalt only; SR16 (16 m forest resource) is open but a WMS picture only.
5. Other candidates from the catalogue (facet `dataaccess` = `Åpne data`, none read yet): NVDB Vegnett Pluss (roads, download), SR16 forest resource map 16 m, SSB `Bygninger på rutenett`, Riksantikvaren `Freda bygninger` and `SEFRAK-bygninger` (WFS).
6. Monuments: not read. The Riksantikvaren asks for written permission before the data are passed on, so the notes carry a hint (ADR 0275).
7. UTM zone: settled 2026-12-23. The WCS reprojects to `EPSG:25832` to `EPSG:25835` (a km² at Kirkenes in 25835 and in 25834 gave 3 MB each), so a map lies in zone 32 (west of 12° E), 33, 34 (up to 24° E) or 35.

## Status after stage 1 (2026-12-22)

Built and checked end to end on Frognerparken, Oslo (sprint map, UTM 32N):

- Terrain `las_dtm` and surface `las_dom` from `wcs.geonorge.no`, read in 1 km pieces onto a 1 m grid.
- A tiled TIFF whose tile byte counts (tag 325) are all 0 is an area without laser data and reads as no height.
- Map CRS by centre longitude: UTM 32N below 12° E, 33N below 18° E, 34N below 24° E, else 35N.
- No orthophoto and no FKB: both need a GeoID account or a Norge digitalt licence (ADR 0274).
- Still open: point clouds (`hoydedata.no`) and the other open data sets of point 5 (NVDB, SR16, Freda bygninger). The
  licence is settled (CC BY 4.0) and AR50 is rejected, see points 3 and 4.

## Examples (2026-12-23)

- `examples/norway-bergen-sprint`: sprint 1:4000, 0.80 × 0.56 km around Torgallmenningen, Festplassen and Bryggen.
- `examples/norway-sognsvann-forest`: forest 1:10 000, 1.2 × 0.9 km in the Nordmarka at Sognsvann, Oslo.
- The WCS answers coastal cells (harbour of Bergen) with garbage values such as 5.7e29 or 1e22; the reader keeps only heights between -1000 m and 4000 m.
