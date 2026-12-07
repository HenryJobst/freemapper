# Portugal adapter, first stage: LiDAR terrain from tiles the person downloads

Status: draft of 2026-12-07. The owner decided (2026-12-07): terrain from the DGT LiDAR 2024 (MDT-2m); since the
data centre allows downloads only after a browser login, the person downloads the tiles and freemapper reads them;
in parallel the owner asks DGT for script access. Probes of the same day (User-Agent `freemapper-dev …`).

## Intent

A person can make a map of a place in mainland Portugal with a 2 m terrain model, the 25 cm orthophoto, land use
and OSM buildings and paths. freemapper does everything it can without an account and tells the person exactly
which terrain tiles to fetch, once per area.

## Goals, non-goals, anti-goals

- Goals: adapter `portugal` (`crates/adapters/pt`), mainland only, map CRS ETRS89 / UTM 29 (EPSG:25829).
  Schoolyard, sprint and forest maps. Tests offline.
- Non-goals: Azores and Madeira (other zones, other sources), surface model and point clouds (same login),
  permit notes, logging in for the person.
- Anti-goals: freemapper never stores, asks for or sends DGT credentials; no scraping of the login form; a map
  never silently lacks terrain.

## Sources (probes 2026-12-07)

| Product | Request | Notes |
|---|---|---|
| Tile search | STAC `https://dgt-be.a.incd.pt:8081/collections/MDT-2m/items?bbox=<lon/lat>` | no login; 1 km tiles in EPSG:3763, item ids |
| Tile page | `https://cdd.dgterritorio.gov.pt/dgt-be/v1/collections/MDT-2m/items/<id>` | link the person opens after logging in |
| Terrain file | GeoTIFF Float32, 2 m, EPSG:3763 (PT-TM06), ~1 MB per tile | read from the folder |
| Orthophoto | WMS `https://geo.dgterritorio.gov.pt/wms/ortos2025`, layer `Ortos2025-RGB`, `CRS=EPSG:3763`, ≤ 4000 px | 25829 refused: request in 3763 and warp |
| Land cover | WMS GeoJSON `https://geo2.dgterritorio.gov.pt/geoserver/COS-S2/wms?…layers=COS-S2:cos2025v1-s2&format=application/json;type=geojson` | clipped to the box; class `cos25v1_n4_c` |
| Buildings, paths | Geofabrik `europe/portugal` (430 MB) | no open building service |

Licence of all DGT data: CC BY 4.0, credit "Fonte: Direção-Geral do Território (DGT)" (read at the source before
writing it, as for Spain).

## Approaches

- **A (picked): tile folder.** `fetch` searches the tiles, looks for them in the tile folder, and if any is
  missing stops with one message that lists them (id, link) and the folder, and writes `terrain-tiles.md` into the
  project with the same list. The next `fetch` reads them. Robust, within the terms of use.
- B: log in with the person's account by filling in the Keycloak form (GMT.jl does it). Rejected by the owner for
  now: fragile and a grey zone; revisit if DGT answers.
- C: terrain from the 25 m contours. Rejected: too coarse for any map kind.

## Design

- Tile folder: `<cache>/portugal/mdt-2m/` (shared by all projects, like the cache), named by the STAC item id; the
  message names the absolute path. A file is accepted when it is a Float32 GeoTIFF in EPSG:3763 whose bounds match
  the item's bbox; a wrong file gives an error naming it. Also accepts the tile anywhere under the project's
  `import/` folder, so a person can drop a zip-extracted folder there (decide in the plan; keep one if simpler).
- PT-TM06 = Transverse Mercator on GRS80, lat0 39°40'05.73" N, lon0 8°07'59.19" W, k 1, FE 0, FN 0, through
  `freemapper_georef::tm::TransverseMercator`; tiles are mosaicked and warped onto the 1 m grid in UTM 29 with the
  warp of `ch`/`at`.
- Orthophoto: WMS in 3763, warped into UTM 29 like the Austrian tiles.
- Land cover: COS classes mapped to the engine's land-use classes (table in the plan), from the clipped GeoJSON.
- Missing tiles: `fetch` exits 1 with the list; `estimate` lists the tiles as "download yourself (about 1 MB
  each)". MCP: the error text carries the list. A forest or sprint map never runs without terrain.
- Boundary: mainland Portugal from the Geofabrik polygon; areas that touch Spain are "outside".

## Testing

PT-TM06 forward/inverse against known points (EPSG test values), STAC answer parsing, missing-tile message and
`terrain-tiles.md`, tile validation (wrong CRS, wrong bounds), mosaic and warp of two synthetic tiles, orthophoto
request in 3763, COS mapping, boundary (Lisbon, Porto, Faro in; Badajoz, Vigo, Madeira out), end-to-end with
synthetic answers and a tile folder. Live: Sintra and Coimbra once the owner has downloaded the tiles (the STAC
search and the open services can be checked without an account).
