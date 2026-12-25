# Portugal: data sources

Checked on 2026-12-07. Mainland Portugal only. Not covered: the Azores and Madeira (other UTM zones, other sources).

## Licence

- Licensor: Direção-Geral do Território (DGT).
- Licence: CC BY 4.0. The open-data page <https://www.dgterritorio.gov.pt/dados-abertos> (read 2026-12-07 with the
  User-Agent `freemapper-dev (https://github.com/HenryJobst/freemapper)`) says: "A informação geográfica descarregada
  do Centro de Dados está sujeita a uma licença de utilização CC-BY 4.0, que permite a utilização livre e gratuita
  dos dados tendo apenas como obrigação a menção de que a entidade proprietária da informação é a Direção-Geral do
  Território."
- The capabilities of the WMS `ortos2025` say `Fees: no conditions apply`, `AccessConstraints: None`; those of the
  GeoServer `geo2.dgterritorio.gov.pt` say `none` for both (2026-12-07).
- Credit line in freemapper: `Fonte: Direção-Geral do Território (DGT), CC BY 4.0, <day>`, `<day>` the day of the
  download.
- The download of the terrain tiles needs an account of the data centre (Keycloak login in the browser). freemapper
  never asks for, stores or sends these credentials; the person downloads the tiles and puts them into a folder.

## Services

| Product | Host | Request |
|---|---|---|
| Tile search (STAC) | `dgt-be.a.incd.pt:8081` | `/collections/MDT-2m/items?bbox=<W,S,E,N>&limit=100`, no login |
| Tile item | `cdd.dgterritorio.gov.pt` | `/dgt-be/v1/collections/MDT-2m/items/<id>`, open JSON; `data.assets.data.href` is the download link |
| Tile download | `cdd.dgterritorio.gov.pt` | `/dgt-be/v1/download/<64 hex digits>`; without a session a 302 to `/auth/login`; the link a person opens |
| Terrain file | `stor-002.a.acnca.pt:9000` | asset `href`; refuses without a login (`AccessDenied`), never asked by freemapper |
| Orthophoto | `geo.dgterritorio.gov.pt` | WMS 1.3.0 `/wms/ortos2025`, layer `Ortos2025-RGB` |
| Land cover | `geo2.dgterritorio.gov.pt` | WMS 1.3.0 `/geoserver/COS-S2/wms`, layer `COS-S2:cos2025v1-s2`, GeoJSON |
| OSM | `download.geofabrik.de` | `europe/portugal/portugal-latest.osm.pbf` |

The STAC host listens on port 8081. The URL policy of an adapter takes port 443 only, so the adapter names this one
host and port explicitly (`UrlPolicy::with_port`); no other port is allowed.

### Terrain tiles (MDT-2m, LiDAR 2024)

- STAC: `https://dgt-be.a.incd.pt:8081/collections/MDT-2m/items?bbox=-8.45,40.19,-8.40,40.23` answers 10 of 30 items
  and a `next` link (`…&token=next:MDT-2m:<id>`); with `&limit=100` all 30 in one page. `/search?collections=MDT-2m`
  works the same. The proxy on port 443 (`cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items?bbox=…`)
  ignores `bbox` and lists all 91 193 items, so it is not used.
- An item: `id` `MDT-2m-091204-07-2024`, `bbox` and `geometry` in WGS 84, `properties.datetime`,
  `properties["file:size"]` (about 1 MB), `eo:bands` (one `Float32` band, `noDataValue` -999), `proj:wkt2` and
  `proj:projjson` (EPSG:3763), no `proj:bbox`; `assets.Data.href`
  `https://stor-002.a.acnca.pt:9000/lidar/MDT2m/MDT-2m-091204-07-2024_v01.tif`.
- Tiles are 1 km squares on the 1 km grid of PT-TM06, 500 × 500 cells of 2 m. The corners of the WGS 84 geometry
  project to whole kilometres. The id is `MDT-2m-EEENNN-MM-YYYY`: EEE = (E_min + 200 000) / 1000 and NNN =
  (N_max + 300 000) / 1000 in EPSG:3763 (`091204`: E -109 000 to -108 000, N -97 000 to -96 000), then the month and
  year of the flight, which differ from block to block (`-05-2024`, `-07-2024`), so a file name cannot be made
  without the catalogue.
- A file is taken from `<cache>/portugal/mdt-2m/` under `<id>.tif` or under the name of the asset
  (`<id>_v01.tif`). It must be a Float32 GeoTIFF; a GeoKey ProjectedCSType other than 3763 is refused, and its bounds
  must be those of the item to 1 m.

### PT-TM06 (EPSG:3763)

Transverse Mercator on GRS80, latitude of origin 39.668 258 333 3°, central meridian -8.133 108 333 3°, k 1, false
easting and northing 0. freemapper builds it as a `freemapper_georef::tm::TransverseMercator` from these values.
ETRS89 on both sides, so no datum shift to UTM 29. Checked against PROJ 9 (`cs2cs EPSG:4326 EPSG:3763`):

| Point | Latitude, longitude | E, N (m) |
|---|---|---|
| Lisbon | 38.72, -9.14 | -87 567.1229, -104 793.5554 |
| Coimbra | 40.21, -8.42 | -24 423.5898, 60 190.9302 |
| Faro | 37.02, -7.93 | 18 074.2866, -293 945.4529 |

### Orthophoto

`https://geo.dgterritorio.gov.pt/wms/ortos2025?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=Ortos2025-RGB&STYLES=&CRS=EPSG:3763&BBOX=<minE,minN,maxE,maxN>&WIDTH=…&HEIGHT=…&FORMAT=image/jpeg`.
`MaxWidth` and `MaxHeight` 4000. CRS 3763, 4326, 4258 and 3857; `EPSG:25829` is refused, so freemapper asks in 3763
at 0.2 m and warps the image into UTM 29. 25 cm ground sampling, flown between March and July 2025 in four blocks
(the abstract names the dates).

### Land cover (COS 2025)

`https://geo2.dgterritorio.gov.pt/geoserver/COS-S2/wms?service=WMS&version=1.3.0&request=GetMap&layers=COS-S2:cos2025v1-s2&styles=&crs=EPSG:3763&bbox=<minE,minN,maxE,maxN>&width=4000&height=4000&format=application/json;type=geojson`
answers the polygons clipped to the box, coordinates in EPSG:3763, with `cos25v1_n4_c` (the level-4 class, for
example `1.1.2.1`) and its label `cos25v1_n4_l`, and `ID`. Minimum mapping unit 1 ha, so the classes are land use,
not map objects of sprint detail. The legend (GetLegendGraphic as JSON, 2026-12-07) lists 102 classes.

How freemapper maps them (`nutzart`, `bez` of the land use the engine reads):

| COS level 4 | Meaning | Land use |
|---|---|---|
| 1.1.x.x | residential | `Wohnbaufläche` |
| 1.2.1.1, 1.2.1.2 | industry, trade and services | `Industrie- und Gewerbefläche` |
| 1.2.2.1 | tourist buildings | `Fläche gemischter Nutzung` |
| 1.3.3.1 to 1.3.3.3 | sports, leisure, golf | `Sport-, Freizeit- und Erholungsfläche` / `Erholungsfläche` (401 candidate) |
| 1.3.4.1 | cemeteries | `Friedhof` |
| 1.4.x.x | energy, water, waste, military | `Industrie- und Gewerbefläche` |
| 1.5.1.2 | railway | `Bahnverkehr` |
| 1.8.1.1 | green spaces | `Sport-, Freizeit- und Erholungsfläche` / `Grünanlage` (401) |
| 1.8.1.2 | community gardens | `Sport-, Freizeit- und Erholungsfläche` / `Kleingarten` |
| 2.1.x.x, 2.3.x.x | crops | `Landwirtschaft` / `Ackerland` (401 candidate) |
| 2.2.1.1 | vineyards | `Landwirtschaft` / `Weingarten` (candidate) |
| 2.2.2.x, 2.2.3.x | orchards, olive groves | `Landwirtschaft` / `Obstplantage` (candidate) |
| 2.4.1.1 | greenhouses and nurseries | `Landwirtschaft` (candidate) |
| 3.1.1.1 | improved pasture | `Landwirtschaft` / `Grünland` (401) |
| 3.1.2.1 | spontaneous pasture | `Heide` (403) |
| 4.x.x.x | agroforestry (montado) | `Landwirtschaft` (candidate) |
| 5.x.x.x | forests | `Wald` |
| 6.1.1.1 | scrub (matos) | `Heide` (403) |
| 7.1.3.1 | sparse vegetation | `Heide` (403) |
| 8.1.1.1, 8.1.2.1 | marshes, salt marshes | `Sumpf` |
| 9.1.1.x, 9.3.3.1 | rivers, river mouths | `Fließgewässer` |
| 9.1.2.x, 9.2.1.1, 9.3.1.1, 9.3.2.1 | lakes, reservoirs, ponds, aquaculture, salt pans, lagoons | `Stehendes Gewässer` |
| 9.3.4.1 | ocean | `Meer` |

Left out: roads and car parks (1.5.1.1, 1.5.4.1; a 1 ha polygon with its verges would become a paved area), ports
and airports (1.5.2.x, 1.5.3.x), education, health, culture and other facilities (1.3.1.x, 1.3.2.x, 1.3.4.2; a
schoolyard must stay open), camping (1.2.2.2), farm and aquaculture buildings (1.2.3.x), mines and quarries
(1.6.1.x), empty and building land (1.7.1.x), beaches and dunes (7.1.1.x) and rock (7.1.2.1; too coarse for a rock
symbol).

### OpenStreetMap and outline

Geofabrik moved the extract to `europe/portugal/portugal-latest.osm.pbf` (the old path answers 301): 430 338 246
bytes, 2026-12-07. Its clipping polygon `europe/portugal/portugal.poly` is one ring that runs from the Algarve out
to Madeira and the Azores and back. `crates/adapters/pt/data/portugal.geojson` is that ring cut at 9.9° W, so it
holds the mainland and its coast (Lisbon, Porto, Faro, Sintra, Coimbra, Bragança) and leaves out Madeira and the
Azores (the Azores have an extract of their own). Badajoz and Vigo lie outside. The polygon follows the border
loosely, so Tui and Ayamonte on the Spanish side lie inside; Spain's outline reaches over the border the same way.
A map there, and a Portuguese map near the border, touches both countries and is refused as crossing a border.

## Not used

- Surface model (MDS-2m), 0.5 m terrain model and the LAZ point clouds: the same login. Not in this stage.
- Contours and spot heights as vectors (WFS `altimetria`): 1:10 000 heights, too coarse for any map kind.
- Cadastre of parcels (`cadastro`): parcels, no buildings.

## In freemapper (stage 1)

- Credit line: `Fonte: Direção-Geral do Território (DGT), CC BY 4.0, <day>`, one line for the terrain, the
  orthophoto and the land cover, with the newest day of a download.
- Terrain: the catalogue is asked once per fetch for the area in PT-TM06 plus 4 m; the tiles it lists under the
  area are read from `<cache>/portugal/mdt-2m/` (`<id>.tif` or `<id>_v01.tif`), mosaicked and warped bilinearly
  onto the 1 m grid of the map in UTM 29. A missing tile stops the fetch (`AdapterError::TilesToDownload`); the
  message lists every missing tile with its page and the absolute folder, and the program writes the same list as
  `terrain-tiles.md` into the project in the language of the run. The orthophoto is fetched before the terrain, so
  it is stored when the fetch stops. Offline, the stored `data/dgm1.tif` must cover the area.
- The estimate counts the 1 km tiles under the area by their codes and the files of the folder that start with
  `MDT-2m-<code>-`: `DGT terrain tiles MDT-2m: 1 of 2 to download yourself (about 1 MB each)`.
- Orthophoto: blocks of at most 3800 × 3800 pixels of the map grid (0.2 m), each asked once in PT-TM06 with a
  margin of 8 pixels and warped back, the mapping computed every 16 pixels.
- Land cover: one GetMap for the area in PT-TM06, polygons moved into UTM 29, object ids `PT.COS2025.<ID>`.
- No surface model, no point clouds, no permit notes. Buildings and paths from OSM.

## Live checks

2026-12-07, without an account, User-Agent `freemapper-dev (https://github.com/HenryJobst/freemapper)`:

| Request | Answer |
|---|---|
| STAC, Sintra (`bbox=-9.395,38.790,-9.375,38.802&limit=100`) | 200 in 0.3 s, 6 tiles (`MDT-2m-090204` to `-092205`, all `-07-2024`), no `next` |
| STAC, Coimbra (`bbox=-8.432,40.203,-8.412,40.215&limit=100`) | 200 in 0.3 s, 6 tiles (`MDT-2m-174360` to `-176361`), no `next` |
| Orthophoto, Coimbra, 400 m at 0.2 m in EPSG:3763 | 200, JPEG 2000 × 2000, 0.8 MB, 1.1 s |
| Orthophoto, 790 m at 0.2 m (3952 px) | 200, JPEG 3952 × 3952, 3.1 MB, 2.0 s |
| Orthophoto in EPSG:25829 | HTTP 500 with `ServiceExceptionReport` `InvalidCRS` |
| COS 2025, Coimbra, 2 km × 2 km in EPSG:3763 | 200, `application/json; type=geojson`, 115 polygons, 120 kB, 1.1 s |

`freemapper fetch` of a release build (this branch, 2026-12-07) for a sprint map of about 350 m × 280 m in Sintra
and in the old town of Coimbra, with an empty cache and no tile in the folder: each run took 3 s, stored the
orthophoto (`data/orthophoto-wms.jpg`, 2639 × 2180 pixels in Coimbra; buildings and streets straight in UTM 29)
and stopped with exit code 1 and the list of 4 tiles (Sintra `MDT-2m-090204`, `-090205`, `-091204`, `-091205`;
Coimbra `MDT-2m-174360`, `-174361`, `-175360`, `-175361`), each with its page, the absolute tile folder and
`terrain-tiles.md` in the project (English, and German with `--lang de`). The OSM extract is not downloaded before
the terrain is there, because the rasters come first. The examples Coimbra and Sintra were made later with
downloaded tiles.
