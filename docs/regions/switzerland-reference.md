# Switzerland: reference of the swisstopo services

Probed live on 2026-11-29. No key, no login, only https. The data holder is the Federal Office of
Topography swisstopo; its open government data are published on the federal geoportal
(`data.geo.admin.ch`, `wms.geo.admin.ch`).

## Licence

Since 1 March 2021 swisstopo gives its geodata free of charge as open government data (OGD). The
terms of use ask for the source (`© swisstopo`) and for a note when the data were changed;
commercial use is allowed. The STAC collections state the licence as `proprietary`, which is the
catalogue's word for "the terms of swisstopo", not a restriction. ATTRIBUTION.txt and the PDF credit
line carry `© swisstopo`.

- Open question: the exact wording of the source line is the user's call before the first release.

## Services (all probed)

| Product | Service | Notes |
|---|---|---|
| Terrain model swissALTI3D | STAC `https://data.geo.admin.ch/api/stac/v0.9/collections/ch.swisstopo.swissalti3d` | 1 km tiles, cloud-optimised GeoTIFF, Float32, LZW, 128 px blocks; 0.5 m (16 MB per tile) and 2 m (1 MB), EPSG:2056, NoData −9999; several years per tile, 6-year cycle |
| Surface model swissSURFACE3D raster | collection `ch.swisstopo.swisssurface3d-raster` | same layout, 0.5 m, 512 px blocks, 2023 |
| Point cloud swissSURFACE3D | collection `ch.swisstopo.swisssurface3d` | `.las.zip` per km² (about 140 MB each, LAS 1.2 in LV95; read since ADR 0213: converted to UTM 32, stored as LAZ of 40 to 70 MB, return numbers above 5 clamped) |
| Orthophoto SWISSIMAGE | WMS `https://wms.geo.admin.ch/`, layer `ch.swisstopo.images-swissimage` | answers EPSG:25832 and 2056 and 4326; up to 10000 px a side; JPEG |
| Orthophoto tiles | collection `ch.swisstopo.swissimage-dop10` | 0.1 m, 70 MB per km² (not used: the WMS is smaller) |
| Vector swissTLM3D | collection `ch.swisstopo.swisstlm3d` | one national download, 3.2 GB as zip (shapefile), Range works; layers up to 1.4 GB uncompressed, no spatial index (not read in this stage) |
| Buildings swissBUILDINGS3D 3.0 | collection `ch.swisstopo.swissbuildings3d_3_0` | per sheet, GDB or CityGML (not read in this stage) |
| Coordinate service `reframe` | `https://geodesy.geo.admin.ch/reframe/wgs84tolv95` | used once to check the LV95 formulas |
| OSM | `https://download.geofabrik.de/europe/switzerland/switzerland-latest.osm.pbf` | 552 MB |

Hosts to name: `data.geo.admin.ch`, `wms.geo.admin.ch`, `download.geofabrik.de`.

## Checked with a request

- STAC `items?bbox=7.43,46.94,7.44,46.95` of `swissalti3d`: eight items (four cells, two years),
  each with the 0.5 m and 2 m GeoTIFF and an XYZ archive.
- `swissalti3d_2019_2599-1198_2_2056_5728.tif`: 500 × 500 px, tiles 128 × 128, LZW, Float32, no
  predictor, NoData −9999; `tiffinfo` reads it. The 0.5 m `swisssurface3d-raster` tile: 2000 × 2000
  px, tiles 512 × 512, LZW.
- `data.geo.admin.ch` answers `Range` requests (206), also on the 3.2 GB TLM zip.
- WMS `GetMap`, 2000 × 2000 px JPEG at EPSG:25832: 1.2 MB, 200. The capabilities list EPSG:2056,
  21781, 25832, 25833, 3857, 4326 and others.
- LV95 formulas against `reframe` at seven places: forward within 0.3 m, the inverse within 2 m.

## Land cover (swissTLM3D, measured 2026-11-29)

Release `swisstlm3d_2026-02` is the newest in the catalogue; its archive names members with a backslash
(`TLM_BB\swissTLM3D_TLM_BODENBEDECKUNG_WEST.shp`). Packed / unpacked sizes of the release 2022-03: land cover east
556 MB / 1.46 GB, west 399 MB / 1.05 GB (tables 12 and 9 MB / 101 and 79 MB); buildings east 331 / 941 MB, west
374 MB / 1.06 GB. The headers of the Shapefiles give the extent of each half; `OBJEKTART` of the east half (459 463
records): Fels 123 333, Gehoelzflaeche 100 839, Lockergestein 81 155, Wald 48 861, Gebueschwald 24 123, Fels locker
23 663, Lockergestein locker 20 380, Wald offen 11 018, Stehende Gewaesser 10 091, Feuchtgebiet 9 348, Schneefeld
Toteis 3 127, Felsbloecke 1 315, Gletscher 865, Felsbloecke locker 766, Fliessgewaesser 579. A trial in the Bernese Oberland
(a 600 m area): one half unpacked (1 GB in the cache), three land use parts came out (wood, marsh, pond).

Rock, scree and boulders are map objects since ADR 0220 (a rock face of the terrain is cut out of them).

## What this means for the build

- **Heights in LV95, the project in UTM 32**: no service reprojects heights, so the adapter reads the
  blocks under the area, mosaics them in LV95 and warps them backwards into the 1 m grid of the
  project (`crates/adapters/ch/src/rasters.rs`). The approximate formulas of swisstopo are the
  projection (`lv95.rs`); the `Crs` of the core stays untouched.
- **Orthophoto**: the WMS reprojects itself; no tile is read.
- **All of Switzerland lies in UTM zone 32** (6.0° to 10.5° E), so the adapter has one CRS.
- **Land cover and buildings from swissTLM3D** (ADR 0209, ADR 0211), paths from OpenStreetMap; swissBUILDINGS3D
  is not read. Release 2026-02: land cover OST 590 + 13 MB packed (1.5 GB + 0.1 GB unpacked), WEST 421 + 10 MB;
  buildings OST 369 + 57 MB (1.0 GB + 1.1 GB), WEST 428 + 65 MB (1.2 GB + 1.2 GB), 2 206 215 records in the west.
  Bern old town: 760 buildings of swissTLM3D against 284 of OSM.
- **Years**: the catalogue keeps older flights beside the newest; the reader takes the newest item
  of each cell.
- **Areas over 25 km²** are read from the 2 m tiles.
- Liechtenstein is covered by the swisstopo models, swissTLM3D and the point clouds, and lies in the boundary since ADR 0217; its OSM extract is `europe/liechtenstein/liechtenstein` (3.5 MB). Trial in Vaduz: 273 buildings, 7 land use parts.
