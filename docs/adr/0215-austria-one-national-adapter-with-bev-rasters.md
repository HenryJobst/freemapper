# 0215. Austria: one national adapter with the rasters of the BEV

Date: 2026-11-29
Status: Accepted, follows ADR 0164, ADR 0197 and ADR 0208

## Context

Austria is the next country after Poland, Czechia, Sweden and Switzerland. The federal office of metrology and
surveying (BEV) publishes the terrain model (DGM) and the surface model (DOM) of the airborne laser scanning as open
data, CC BY 4.0, without a key or a login (`docs/regions/austria-reference.md`): 1 m cells in 49 tiles of 50 km by
50 km in ETRS89-extended / LAEA Europe (EPSG:3035), one set per year since 2022. Each tile is a BigTIFF of 8 to 13 GB,
tiled in blocks of 256 or 512 cells, LZW with or without the float predictor, with its directory at the start of the
file and `Accept-Ranges` on. Nothing reprojects the heights. The WMS of the BEV for the orthophoto asks for a
registration; the orthophoto of basemap.at is another service (ADR 0216). The cadastre (DKM) is one GeoPackage of 18 GB
for the whole country, which SQLite reads badly by range, and the building layer of the BEV has no public address that
freemapper could name.

## Decision

- One national adapter `austria` (provider `bev`), built like `switzerland`: the code declares it, no manifest. Its map
  CRS follows the centre of the map (`Crs::for_position`): UTM 32 west of 12° E (Vorarlberg, Tyrol), UTM 33 east of it,
  as Poland's maps do. Its boundary and the clipping polygon of the Geofabrik extract are embedded in WGS 84 and
  projected to EPSG:25833 once, as the engine expects every boundary. The boundary is Natural Earth 1:10 m (public
  domain), a few hundred metres accurate.
- `Coverage::Rasters`: the engine fetches and derives the templates, draws buildings, paths and land use from
  OpenStreetMap (`buildings_from_osm`, ADR 0206) and refuses an area that reaches over the border. A later stage may
  read the cadastre and the buildings of the BEV and move the adapter to `Coverage::Full`.
- Heights: the blocks under the area are read by range from the newest release that has the tile (the folders are
  `20250915`, `20240915`, `20230915`; each holds all 49 tiles), mosaicked in EPSG:3035 and warped backwards into the 1 m
  grid of the project with a bilinear read. A tile is never downloaded: a square kilometre costs 3 to 4 MB.
- `tiff_range` reads BigTIFFs now (the 50 km tiles are one), and offers the blocks under an area as a method of the
  layout.
- EPSG:3035 is the Lambert azimuthal equal-area projection on GRS 80, written out in `crates/adapters/at/src/laea.rs`
  (EPSG method 9820) and checked against the worked example of the EPSG guidance, not a new `Crs` of the core: the core
  stays untouched.
- The tiles say `PixelIsArea` with a tiepoint at a half metre, so the centre of a cell is a whole metre; the window
  that mosaics them lies on the same half metres.
- Credit `© BEV (CC BY 4.0)` for the heights. No permit notes in this stage (`permits` says so). The program texts
  have the names of the country in German, English, French, Czech and Polish.

## Consequences

- An Austrian map costs about 4 MB of terrain per km² for each model and the OSM extract of the country (817 MB),
  once.
- The first map in Vorarlberg or Tyrol is made in UTM 32 and the first in Vienna in UTM 33; OSM and the heights are
  warped the same way.
- Contours: `--contour-interval auto` takes 10 m in steep land and 5 m is kept with `--contour-interval 5`; the
  alpine tiles have not been tried at 1:15 000 yet.
- Liechtenstein and the border strips that Natural Earth puts on the other side are refused by the boundary.
- Open: the cadastre and the buildings of the BEV (stage 2), the point clouds for the vegetation of forest maps, permit
  notes (nature reserves of the states, the Bundesdenkmalamt), an example project.

Source: `docs/regions/austria-reference.md`, ADR 0208.
