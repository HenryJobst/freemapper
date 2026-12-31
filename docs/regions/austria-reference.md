# Austria: reference of the BEV and basemap.at services

Probed live on 2026-11-29. No key, no login, only https. The data holder of the heights is the Federal Office of
Metrology and Surveying (BEV, Bundesamt für Eich- und Vermessungswesen); its open data are published on
`data.bev.gv.at`. The orthophoto tiles belong to basemap.at, a product of the Austrian states and the BEV, served by
the City of Vienna (`mapsneu.wien.gv.at`).

## Licence

- **Heights (BEV)**: the metadata record of the tile (INSPIRE, ISO 19115) says "Der öffentliche Zugang zu diesem Produkt
  unterliegt keinen Einschränkungen. Für dieses Produkt gilt die Standardlizenz CC-BY-4.0", for the terrain model and the
  surface model alike. ATTRIBUTION.txt and the PDF credit line carry `© BEV (CC BY 4.0)`.
- **Orthophoto (basemap.at)**: free for private and commercial use under the Open Government Data Austria licence
  (CC BY 4.0). The credit is "Datenquelle: basemap.at" or "Grundkarte: basemap.at"; basemap.at asks for a link on the
  name, which a PDF cannot carry. freemapper writes `Datenquelle: basemap.at (CC BY 4.0)`.
- The WMS of the BEV for the height models and the orthophoto needs a registration and is not used.

## Services (all probed)

| Product | Address | Notes |
|---|---|---|
| Terrain model (ALS DGM) | `https://data.bev.gv.at/download/ALS/DTM/<release>/ALS_DTM_CRS3035RES50000mN<n>E<e>.tif` | 1 m, Float32, EPSG:3035, BigTIFF, NoData −9999, 50 001 × 50 001 cells per tile (the last row and column are shared with the neighbour) |
| Surface model (ALS DOM) | same with `DSM` | same layout |
| Orthophoto | `https://mapsneu.wien.gv.at/basemap/bmaporthofoto30cm/normal/google3857/{z}/{y}/{x}.jpeg` | 256 px tiles, JPEG, Web Mercator, zoom 0 to 19, bounding box 8.78° to 17.5° E, 46.36° to 49.04° N |
| OSM | `https://download.geofabrik.de/europe/austria/austria-latest.osm.pbf` | 817 MB |
| Cadastre (DKM) as INSPIRE | `https://data.bev.gv.at/download/Kataster/gpkg/inspire/AT-INSPIRE_BEV_CP_epsg3416_20230403.gpkg` | 18 GB, one file, EPSG:3416 (not read in this stage) |

Hosts to name: `data.bev.gv.at`, `mapsneu.wien.gv.at`, `dservices3.arcgis.com`, `data.wien.gv.at`, `dservices7.arcgis.com`,
`www.statistik.at`, `download.geofabrik.de`.

## The tiles of the heights

- The country is cut into 50 km tiles of ETRS89-extended / LAEA Europe (EPSG:3035); the name carries the south-west
  corner of the cells (`N2800000E4750000`). There are 55 tiles (north 2 550 000 to 2 850 000, east 4 250 000 to
  4 850 000, not every combination); the releases of 2024 and 2025 have the same 55 (checked 2026-12-31; an earlier
  count of 49 left out the row at 2 850 000 and the tile `N2550000E4650000`).
- **Releases**: the folder is the date of the release, the 15th of September of 2022, 2023, 2024 and 2025 (`20220915` …
  `20250915`); the directory of the server cannot be listed (403), and a date that is no release gives 404. The tiles of
  the newest release were uploaded on 2 September 2026. The adapter tries `20250915`, `20240915` and `20230915`.
  It takes a tile from the newest release that has it and does not fill its empty cells from an older one. A check of
  2026-12-31 compared the block tables of the terrain tiles of 2025 and 2024 (512 m blocks; the table tells an empty
  block by its size, no heights were read): 2987 blocks in 35 tiles are empty in 2025 and hold heights in 2024. All
  but 7 of them join the empty ground outside the country. The 7 and eleven of one tile at the Rhine were looked up
  and lie in Switzerland, Liechtenstein, Germany, Hungary and Czechia: the release of 2025 is cut closer to the
  border. The check found no block inside Austria that only the older release fills.
- **Layout of 2023**: BigTIFF, 256 × 256 blocks, LZW, no predictor, 12.6 GB for a terrain tile, 12.8 GB for a surface
  tile. **Layout of 2025**: BigTIFF, 512 × 512 blocks, LZW with the float predictor (3), 8.1 GB for a terrain tile,
  9.8 GB for a surface tile; the IFD sits at byte 200 and its arrays within the first 100 KB. Offsets are LONG8, byte
  counts LONG, width and height SHORT.
- **Georeferencing**: `PixelIsArea`, the tiepoint of the first cell is at 4 699 999.5 m east and 2 750 000.5 m north for
  the tile `N2700000E4700000`: the corner lies at a half metre, so the centre of a cell is a whole metre. Pixel scale 1 m.
- `Accept-Ranges: bytes`, a range request answers 206; `Last-Modified` and `ETag` are set; the 2023 record says the
  tiles are COG.
- **Cost of a map**: 3 to 4 MB per km² for each model (blocks of 0.26 km² in the layout of 2025, 0.07 km² in the
  layout of 2023), measured on the tile of Vienna.
- The metadata of the file (GDAL) has statistics and no flight date; the date of a record is the year of the release.

## The tiles of the orthophoto

- `bmaporthofoto30cm`, style `normal`, matrix set `google3857`; the address is `{z}/{row}/{col}`, the row first. The
  capabilities (`https://mapsneu.wien.gv.at/basemapneu/1.0.0/WMTSCapabilities.xml`) name the layer and its bounding box.
- Zoom 19 is the sharpest: 0.2 m on the ground at 47° N, 14 KB for a tile in the city. Zoom 20 does not exist (404).
- `Cache-Control: max-age=1209600`; the service updates its imagery every two months.
- A tile outside the coverage answers 404; freemapper leaves it black and fails only when no tile of the area exists.

## What this means for the build

- **Heights in EPSG:3035, the project in UTM 32 or 33**: no service reprojects heights, so the adapter reads the blocks
  under the area, mosaics them in EPSG:3035 and warps them backwards into the 1 m grid of the project
  (`crates/adapters/at/src/rasters.rs`). The projection is written out in `laea.rs` and checked against the worked
  example of the EPSG guidance (50° N 5° E at 3 962 799.45 m, 2 999 718.85 m).
- **UTM 32 or 33**: Austria lies between 9.5° and 17.2° E, so the zone follows the centre of the map (12° E is the
  line); the boundary stays in EPSG:25833 as the engine expects it.
- **Orthophoto**: tiles in Web Mercator are fetched and warped into the project grid at 0.2 m (ADR 0216).
- **Paths and land use from OpenStreetMap.** The BEV has a cadastre (DKM) as one 18 GB GeoPackage that SQLite reads
  badly by range, and no open land cover that the adapter reads.
- **Buildings**: see "Buildings" below (ADR 0223, 0228): the services of Tirol and Vienna, the BEV elsewhere.
- **Permit notes**: see "Protected areas" below (ADR 0224).
- **Contours**: the alpine tiles have steep slopes; `--contour-interval auto` takes 10 m in steep land, `5` keeps 5 m.
- **Offline cache**: the models are stored in the project; nothing of the tiles stays in the cache.

## Buildings (checked 30 November 2026)

- **BEV, DLM Bauwerke** (`data.bev.gv.at/download/DLM/DLM_20250325/DLM_8000_BAUWERK_20250325.gpkg`): the footprints of
  the whole country as a LoD1 block model with the number of the address register, CC BY 4.0, 2.59 GB, `Accept-Ranges`
  on, no key. The CRS is EPSG:31255 (MGI / Austria GK Central), so reading the file would need a datum transformation. The table is `BWK_8100_BAUWERK_F`. The file is not read: the adapter asks the WMS below. The older "Bauten" set (15 MB) holds points and lines
  only. Measured on 30 November 2026 on the whole file (stand 25 March 2025; no newer one under the usual names):
  - 4 500 061 footprints; `DEL_FLAG` marks 487 as deleted (still visible in the orthophoto) and 2 053 as not deleted
    but not yet visible in it (new buildings); a read would drop the first. The geometries are 929 MB of the 2.59 GB (30 columns of heights and
    provenance take the rest).
  - **No spatial index.** `gpkg_extensions` lists `gpkg_rtree_index` as "write-only" and the file holds no `rtree_*`
    table. The rows are not ordered in space either: every block of 20 000 consecutive rows spans nearly the whole
    country. A window therefore needs every page of the file (a scan of the 4.5 million headers on a local file takes
    30 s). Reading it by range for each map is out; it needs a one-time download of 2.59 GB and a re-sorted cache of the
    footprints (about 0.4 to 0.9 GB).
  - **CRS.** PROJ knows the BEV grid (`at_bev_AT_GIS_GRID`) and the seven-parameter Helmert transformation of the BEV
    (577.326, 90.129, 463.919 m, 5.137, 1.474, 5.297″, 2.4232 ppm). Against OpenStreetMap the centroids are 0.5 to
    0.6 m off in both, which is the noise of OSM; the grid was not told apart from the Helmert transformation.
  - **Overlap** of the footprints: 0 % of the covered area in Innsbruck, 0.8 % in Salzburg (swissTLM3D has 22 %), so a
    union is hardly needed.
  - **Against OpenStreetMap** (3 km by 3 km each): Innsbruck 6 479 footprints against 7 000 buildings, 86 % of the OSM
    buildings have a footprint within 15 m, 92 % of the footprints an OSM building; Salzburg 7 269 against 6 258, 91 %
    and 89 %. So the BEV adds about a tenth, but it does not replace OSM, and OSM has the sheds the BEV leaves out. In
    the country (Dornbirn, Klagenfurt) the OSM side was not measured.
  - **A partial way exists (checked 1 December 2026): the WMS of the BEV answers GetMap with the vector footprints.**
    The map service `data.bev.gv.at/geoserver/BEVdataDLM/wms` (the same GeoServer that draws "DLM Bauwerke und
    Gebäude"; the capabilities say Fees and AccessConstraints "NONE", no key) offers GetMap formats
    `application/json;type=geojson`, `application/json;type=topojson`, `application/vnd.mapbox-vector-tile`,
    `application/geopackage+sqlite3` and more. With `LAYERS=BWK_8100_BAUWERK_F`, `SRS=EPSG:4326`, a `BBOX` and any
    `WIDTH`/`HEIGHT` it returns the polygons of the window as GeoJSON in WGS 84 (six decimals, about 0.1 m), with
    all 30 attribute columns of the GeoPackage (`OBJECTID`, `AGWR_OBJEKTNUMMER`, `BAUWERKSFUNKTION`, `DEL_FLAG`,
    `HOEHE_*`, `ERFASS_ART`, …). WFS of the same server is switched off ("Service GeoServer Enterprise WFS is
    disabled"), and the directory listings under `/download/` answer 403. So the 2.59 GB file need not be loaded.
    Measured: a window of 0.01° by 0.006° (about 0.8 km by 0.7 km) gives 591 footprints in 0.9 s (0.7 MB); 0.05° by
    0.03° (3.8 km by 3.3 km) gives about 8 000 in 3 s (9 MB); 0.2° by 0.15° (15 km by 17 km) gives 32 649 in 12 s
    (34 MB). No limit on the number of features showed up; the size of the window may be tied to the largest
    `WIDTH`/`HEIGHT`, not to the extent.
    - **Edge effect.** The renderer drops footprints at the very edge of the window, and which ones depends on
      `WIDTH`: the same window gave 8 206, 8 069, 8 005 and 7 969 footprints at 512, 2 048, 4 096 and 8 192 px
      (all 237 that the last one lacks lie within 0.0005° of the east edge, all of them `F_CODE` 8101, no
      duplicates). A client asks for a window larger than the map by a margin (200 m) and keeps the footprints by
      their `OBJECTID`.
    - **Data stand.** The service shows the current stand of the BEV (the catalogue lists the GeoPackage of
      23 March 2026, `DLM_20260323`, 2.65 GB, and of 29 September 2025); the "25 March 2025" file above is older.
    - **The GeoServer reprojects.** `SRS=EPSG:25832` and `EPSG:25833` answer as well, with the coordinates in that
      CRS (measured in Innsbruck: 469 footprints in 1 km², 0.5 MB), so the adapter needs no transformation of its own
      and asks the CRS of the map.
    - **Against OpenStreetMap in the country** (windows of about 3 km by 3 km, the Geofabrik extract of 29 November
      2026, a footprint of the other source within 10 m; `DEL_FLAG` `Ja` left out):

      | Place | BEV | OSM | BEV with OSM near | OSM with BEV near |
      |---|---|---|---|---|
      | Dornbirn | 8 041 | 8 857 | 7 941 | 8 812 |
      | Klagenfurt | 7 655 | 7 438 | 7 487 | 7 344 |
      | Tamsweg | 2 162 | 1 925 | 2 116 | 1 877 |
      | Hinterstoder | 745 | 689 | 727 | 670 |
      | Bregenzerwald (Schwarzenberg) | 801 | 567 | 708 | 552 |

      In towns the two are close, OSM splits more buildings into parts; in the country the BEV has 8 to 41 % more, and
      nearly every OSM building has a BEV footprint beside it (97 to 99 %).
  - Decision (1 December 2026, ADR 0228): the BEV supplies the buildings of every map area the state services of Tirol
    and Vienna do not cover, in squares of at most 4 km with a margin of 200 m, in the CRS of the map, deduplicated by
    `id`. A download per map of about 0.5 MB per km² instead of 2.59 GB once. Not kept: the heights and the address
    register number (the engine uses none). When a service of buildings does not answer, the buildings come from OSM
    with a warning (`buildings_fall_back_to_osm`), and the next online run asks the service again.
- **Tirol** (the Land Tirol, "Gebäude Tirol"): WFS 2.0 at `dservices3.arcgis.com/hG7UfxX49PQ8XkXh/arcgis/services/Gebaeude/WFSServer`,
  feature type `Gebaeude:Gebaeude`, `outputFormat=GEOJSON`, `srsName=EPSG:25832` or `25833`, `bbox=minE,minN,maxE,maxN,EPSG:25832`.
  Constraint "CC BY 4.0 AT". 494 079 roofs (the shape from the remote sensing, with the maximum and median height above
  the ground), the answer to a window of 8 km by 7 km in Innsbruck holds 19 700 features, with `ImplementsResultPaging`
  (`count`, `startIndex`), which freemapper does not need. The default CRS of the service is EPSG:31254.
- **Vienna** (Stadt Wien, Mehrzweckkarte): WFS 1.1 at `data.wien.gv.at/daten/geo`, type `ogdwien:FMZKBKMOGD`,
  `outputFormat=json`, `srsName=EPSG:25833`, `bbox=…,EPSG:25833`. The terms of use are "CC BY 3.0 AT"
  (`creativecommons.org/licenses/by/3.0/at`) and `data.wien.gv.at/nutzungsbedingungen`. The type holds all objects of the
  map; `LAYER` tells them apart (`Gebäude` with `F_KLASSE` 11, `Überbauung` 12, `Flugdach` 13, `Kiosk`, `Portal`,
  `Telefonzelle`); a window of 600 m has 335 buildings among 503 objects. The CQL filter is not supported (HTTP error).
- **The other states** have no open footprints: Styria publishes statistics only, Vorarlberg, Salzburg, Carinthia,
  Lower Austria and Burgenland none that was found.
- Quality against OpenStreetMap (one sample): near Innsbruck 302 roofs against 273 buildings in the same square
  kilometre, 115 against 75 at the edge of a settlement. The roofs may be split into parts, so the counts are not
  strictly comparable.
- The footprints are dissolved (overlap or touch gives one area), because both services give shapes without a register.

## Protected areas (checked 30 November 2026)

- **Umweltbundesamt**, "Naturschutzgebiete Österreich – Gesamtdatensatz 2025" (ArcGIS Online item `a0a10180298f43bbb307f6638b26a7ad`):
  WFS 2.0 at `dservices7.arcgis.com/JhrnFQUbVgiJfOG5/arcgis/services/SG_AT_2025_v_April/WFSServer`. Licence "CC-BY 4.0";
  the source says "Zusammenstellung durch Umweltbundesamt basierend auf INSPIRE-Services der Länder", with the nine
  states named. EPSG:4258 by default; `srsName=EPSG:4326` and `outputFormat=GEOJSON` work, longitude first in the answer.
  The box of a WFS 2.0 in EPSG:4326 is read latitude first.
- Layers (feature types with the prefix `SG_AT_2025_v_April:`): `NP_AT` (national parks, 29 features of which most are
  zones: `KAT` `NP` or `NPZ`), `NSG_AT` (499), `ESG_AT` (Europaschutzgebiete, 275: `FFH`, `VSR`, `FFH+VSR`, `WESG`),
  `LSG_AT` (277), `GLT_AT` (326), `NAP_AT` (52), `BP_AT_2025__exkl._St_-_Untere_Mur_` (10), `S_AT` (58: `GNÖB`, `ÖSG`,
  `RG`, `GLR`, `PSG` and others), and the IUCN layers, `RAMSAR_AT_2025__exkl._K_-_Lendspitzl_` and
  `UNESCO_AT__unvollständig_`, which repeat or overlap them. Properties: `SG_NAME`, `ZONEN`, `KAT`, `KAT_SUB`, `IUCN`,
  `BEZIRK`, `GEMEINDE`, `VO_aktuell`, `NATURA2000_CODE`.
- **Administrative units (built, ADR 0229)**: Statistik Austria, the open WFS "Regionale Gliederungen" at
  `https://www.statistik.at/gs-open/GEODATA/ows` (WFS 1.0.0, `outputFormat=application/json`, `srsName=EPSG:4326`, box
  longitude first, four decimals), CC BY 4.0, source "Datenquelle: Statistik Austria - data.statistik.gv.at". Layers carry
  their date: `GEODATA:STATISTIK_AUSTRIA_NUTS2_20260101` (the nine states, `g_id` `AT33`, `g_name` `Tirol`),
  `STATISTIK_AUSTRIA_POLBEZ_20260101` (political districts, `701` `Innsbruck-Stadt`) and `STATISTIK_AUSTRIA_GEM_20260101`
  (municipalities, `70101` `Innsbruck`; in Vienna the 23 districts of the city, `90101` `Wien-Innere Stadt`); one set for each
  1 January back to 2011, an unknown layer is answered with an XML `ServiceException`. In the box of the Innsbruck example
  0.09 MB (municipalities), 0.96 MB (districts) and 1.7 MB (state): the shapes are not generalised.
  The BEV has "Verwaltungsgrenzen (VGD) INSPIRE" of 1 April 2026 only as files of the whole country (152 MB shapefile
  archive, 296 MB GeoPackage in EPSG:3416); its WFS `data.bev.gv.at/geoserver/INSdataAU` is switched off ("Service
  GeoServer Enterprise WFS is disabled"), its WMS answers INSPIRE ids without names.
- **Monuments (hint only, ADR 0230)**: the Bundesdenkmalamt publishes the Denkmalliste, a CSV for each of the nine states
  ("Denkmalliste Tirol 2026", `data.gv.at`, host `www.bda.gv.at`, licence CC BY, updated on 1 January): `HERIS-ID`,
  `Bundesland`, `Gemeinde`, `KG`, `Objekttitel`, `Adresse`, `Grundstücksnummern`, `Denkmalschutz Status`; 800 KB for
  Tirol. It has **no position**, is not legally binding and does not give the extent of the protection. The services
  of Vienna (`ARCHAEOSDLGOGD`, `ARCHAEOSTRASSENOGD`, `BEFUNDARCHAEOOGD`, `SCHUTZZONEOGD` of the building code,
  `NATDENKMALPKTOGD` for natural monuments) and the religious monuments of Styria (Shape) are not the list of the
  Denkmalschutzgesetz. No open layer of monuments with positions was found for the other states. A join of the list by
  municipality would put every monument "somewhere in the municipality", which says little for a map area; the notes
  carry a hint instead.

## Contour interval in the Alps

`--contour-interval auto` gives a forest map 2.5 m in flat land and 10 m in steep land; `--contour-interval 5` keeps
5 m. Measured on the forest example of the Nordkette above Innsbruck (1:10 000, a steep north slope with gullies): `auto` chose 5 m, and on the steepest part the contours then lie so close
that the map is hard to read; 10 m (`--contour-interval 10`, as for the Bastei and the Bodetal) reads well and keeps
the shape of the gullies. The example therefore uses 10 m, saved as `[contours] interval_m`. A map at 1:15 000 has
not been made, and the rule for `auto` itself is not changed here: a session of its own examines the interval in
alpine terrain.
