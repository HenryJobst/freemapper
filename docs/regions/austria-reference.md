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

Hosts to name: `data.bev.gv.at`, `mapsneu.wien.gv.at`, `download.geofabrik.de`.

## The tiles of the heights

- The country is cut into 50 km tiles of ETRS89-extended / LAEA Europe (EPSG:3035); the name carries the south-west
  corner of the cells (`N2800000E4750000`). There are 49 tiles (north 2 600 000 to 2 800 000, east 4 250 000 to
  4 850 000, not every combination); the 49 are the same in all three releases.
- **Releases**: the folder is the date of the release, the 15th of September of 2022, 2023, 2024 and 2025 (`20220915` …
  `20250915`); the directory of the server cannot be listed (403), and a date that is no release gives 404. The tiles of
  the newest release were uploaded on 2 September 2026. The adapter tries `20250915`, `20240915` and `20230915`.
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
- **Buildings, paths and land use from OpenStreetMap** in this stage. The BEV has a cadastre (DKM) as one 18 GB
  GeoPackage that SQLite reads badly by range, and a building layer (DLM) whose address is not public; both are for a
  later stage. Check the buildings for overlap first (the footprints of swissTLM3D overlap on 22 % of the area).
- **Contours**: the alpine tiles have steep slopes; `--contour-interval auto` takes 10 m in steep land, `5` keeps 5 m.
- **Offline cache**: the models are stored in the project; nothing of the tiles stays in the cache.
