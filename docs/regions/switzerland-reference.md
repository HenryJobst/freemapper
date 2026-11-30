# Switzerland: reference of the swisstopo services

Probed live on 2026-11-29. No key, no login, only https. The data holder is the Federal Office of
Topography swisstopo; its open government data are published on the federal geoportal
(`data.geo.admin.ch`, `wms.geo.admin.ch`; the permit notes also ask `api3.geo.admin.ch`, ADR 0221).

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

Hosts to name: `data.geo.admin.ch`, `wms.geo.admin.ch`, `api3.geo.admin.ch`, `download.geofabrik.de`.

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

## Protected areas for the permit notes (BAFU, measured 2026-11-30)

The identify service of the federal geoportal answers GeoJSON without a key:
`https://api3.geo.admin.ch/rest/services/api/MapServer/identify?geometryType=esriGeometryEnvelope&geometry=<w>,<s>,<e>,<n>&sr=4326&layers=all:<layer>&mapExtent=<same box>&imageDisplay=1000,1000,96&tolerance=0&returnGeometry=true&geometryFormat=geojson&lang=de&limit=200`.
Several layers go in one request as `layers=all:<a>,<b>` (a second `all:` fails with "No GeoTable was found"), but
the answer is capped at 200 features together, so freemapper asks one layer at a time. With `geometryFormat=geojson`
the attributes are under `properties`; a multipart area comes once per part with the same id. A box of 5 km × 4.5 km
around Bern gave the BLN object "Aarelandschaft zwischen Thun und Bern", the floodplain "Belper Giessen", four
amphibian sites, the forest reserve "Aareufer Bremgartenwald" and more; the old town alone holds none. The layers the
notes read and the attribute of the name:

| Layer | Name attribute |
|---|---|
| `ch.bafu.bundesinventare-bln` | `bln_name` |
| `ch.bafu.bundesinventare-auen`, `-flachmoore`, `-hochmoore`, `-moorlandschaften`, `-amphibien`, `-trockenwiesen_trockenweiden`, `-vogelreservate` | `name` |
| `ch.bafu.bundesinventare-jagdbanngebiete` | `gebietsname` |
| `ch.bafu.waldreservate` | `name` |
| `ch.bafu.schutzgebiete-paerke_nationaler_bedeutung_perimeter` | `name`, with `kategorie` (`SNP` National Park, `RN` regional nature park, `NE` nature discovery park) |
| `ch.bafu.schutzgebiete-smaragd` | `em_name` |
| `ch.bafu.wrz-wildruhezonen_portal` | `wrz_name`, with `grundlage` (legal basis), `best_de` (the rule) and `schutzs_de` |

Not read: `ch.bafu.schutzgebiete-schweizerischer_nationalpark` (the identify service has no table for it),
`ch.pronatura.naturschutzgebiete` (reserves of a private association), `ch.astra.ivs-nat` (historical traffic routes),
and the layers of the federal monument inventory. The layer `ch.swisstopo.swissboundaries3d-gemeinde-flaeche.fill` is
a time series (`is_current_jahr`) and gives 145 municipalities for a box of 5 km, so the administrative units wait for
a decision of their own.

Wording of the acts, read on `fedlex.data.admin.ch` on 30 November 2026 (HTML of the consolidated versions: WaG
of 1 August 2025, NHG of 1 August 2025, JSG of 1 February 2025): NHG art. 6 para. 1 ("in besonderem Masse die
ungeschmälerte Erhaltung, jedenfalls aber ... die grösstmögliche Schonung verdient"); JSG art. 11 para. 5 ("In den
Jagdbanngebieten und Vogelreservaten ist die Jagd verboten") and art. 7 para. 4 ("Die Kantone sorgen für einen
ausreichenden Schutz der wildlebenden Säugetiere und Vögel vor Störung"); WaG art. 14 (accessibility; the cantons
restrict it for certain forest areas and make large events in the forest subject to a permit where the preservation
of the forest or other public interests require it) and art. 20 para. 4 ("Die Kantone können ... angemessene Flächen
als Waldreservate ausscheiden").

## Administrative units and cultural property (measured 2026-11-30)

The same identify service answers the boundaries and the cultural property. `ch.swisstopo.swissboundaries3d-gemeinde-flaeche.fill`
is a time series (one entry per year since 1850; `is_current_jahr` is true for the newest): without `timeInstant` a box of
5 km fills the 200 features with old years, with `&timeInstant=2026` it gives the 5 municipalities in force (Bern, Bremgarten
bei Bern, Kirchlindach, Köniz, Wohlen bei Bern; attributes `gemname`, `gde_nr` = number of the Federal Statistical Office,
`kanton`). The canton layer answers `ak` and `name`. The district layer `ch.swisstopo.swissboundaries3d-bezirk-flaeche.fill` (no time series) answers `name`, `label` and `flaeche`, no number (ADR 0225; Bern box: `Bern-Mittelland`). Liechtenstein: Vaduz (`gde_nr` 7001, `kanton` empty) is in the
municipality layer; the canton layer has nothing there.

| Layer | Geometry | Attributes read |
|---|---|---|
| `ch.babs.kulturgueter` (KGS, national importance) | point | `beschreibung`, `kgs_nr`, `kgs_kategorie`, `gemeinde`, `kanton` |
| `ch.bak.bundesinventar-schuetzenswerte-ortsbilder` (ISOS) | point, one per site | `name`, `url` (sheet of the site) |
| `ch.bak.schutzgebiete-unesco_weltkulturerbe` | area | `name_de` |

The old town of Bern (a box of 1.1 km × 0.9 km) holds 66 KGS objects, one ISOS site and the UNESCO area "Bern, Altstadt".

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

## Research on hints for cultural property, roads and forest owners (2026-11-30)

Looked for a source and a quotable rule for each; none was found that the notes can use, so no code changed.

- **Cultural property.** The federal inventories (KGS, ISOS, World Heritage) are in the notes since ADR 0222. The protection of cultural property in the event of armed conflict (KGSG, SR 520.3) was not read: the text of the Federal Act could not be read by program, and nothing suggests it governs events. Protection and permits for monuments are a matter of the cantons (monument offices), which have no federal open list. No hint.
- **Roads.** The layer `ch.swisstopo.swisstlm3d-strassen` has the attribute `eigentuemer`, but the object catalogue (swissTLM3D 2.4) says it gives the *responsibility for maintenance* from the ASTRA and knows only `100 Bund` and `200 Kanton`, else `999997 Unbekannt` / `999998 Kein Wert`; in three boxes (Bern, Zürich, Bernese Oberland) most roads read unknown. Municipal roads, the ones a sprint map mostly holds, are not named, so the notes could not say who to ask. `ch.astra.nationalstrassenachsen` carries points, not lines, and no owner. The Road Traffic Act (SVG, SR 741.01) Art. 52 para. 2 makes only *motor and cycling* events on public roads subject to a cantonal permit, the Traffic Rules Ordinance (VRV, SR 741.11) Art. 94 f. likewise motor events; a foot race is not named. Both read from the Fedlex PDFs (SVG 1 January 2024, VRV 1 January 2025). No hint.
- **Forest owners.** No federal layer holds forest ownership (the layers of the geoportal on forest are inventory, climate and hazard maps). The cantons publish it: Zürich as open data `Waldeigentum` (WFS, monthly; terms "non-commercial use allowed, commercial use with permission, reference required"), Basel-Landschaft as a Shapefile download, Aargau has a dataset of the same name on opendata.swiss. Not used: one reader per canton for a few cantons, the Zürich terms are narrower than CC BY (the notes are passed on), and the owner categories of the datasets were not read. If a canton is wanted, Zürich is the first candidate after its terms are clarified.
