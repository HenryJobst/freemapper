# 0208. Switzerland: one national adapter with the rasters of swisstopo

Date: 2026-11-29
Status: Accepted, follows ADR 0164, ADR 0197 and ADR 0206

## Context

Switzerland is the next country after Poland, Czechia and Sweden. swisstopo publishes its geodata openly since
1 March 2021, without a key or a login (`docs/regions/switzerland-reference.md`): the terrain model swissALTI3D and the
surface model swissSURFACE3D as 1 km cloud-optimised GeoTIFFs in LV95 (EPSG:2056) at 0.5 m, found through a STAC API,
and the orthophoto SWISSIMAGE through a WMS that also answers EPSG:25832. The vector product swissTLM3D is one national
download of 3.2 GB without a spatial index, and swissBUILDINGS3D comes in sheets. Nothing reprojects the heights.

## Decision

- One national adapter `switzerland` (provider `swisstopo`), built like `cesko`: the code declares it, no manifest.
  Its map CRS is UTM 32 (all of Switzerland lies between 6° and 10.5° E); its boundary and the clipping polygon of the
  Geofabrik extract are embedded in WGS 84 and projected to EPSG:25833 once, as the engine expects every boundary.
  The boundary is Natural Earth 1:10 m (public domain), a few hundred metres accurate.
- `Coverage::Rasters`: the engine fetches and derives the templates, draws buildings, paths and land use from
  OpenStreetMap (`buildings_from_osm`, ADR 0206) and refuses an area that reaches over the border. A later stage may
  read layers of the TLM zip by range and move the adapter to `Coverage::Full`.
- Orthophoto: the WMS asks EPSG:25832 and reprojects itself, so no tile is warped.
- Heights: the blocks under the area are read by range from the newest tile of each cell (the catalogue keeps older
  flights beside the newest), mosaicked in LV95 and warped backwards into the 1 m grid of the project with a bilinear
  read. An area over 25 km² is read from the 2 m tiles.
- LV95 is the approximate formulas of swisstopo in `crates/adapters/ch/src/lv95.rs`, not a new `Crs` of the core: the
  forward formula is good to 0.3 m against the service `reframe` (seven places), the inverse, used only to find tiles,
  to 2 m. The core stays untouched; the exact transformation needs the grid CHENyx06.
- Credit `© swisstopo`. No permit notes in this stage (`permits` says so). The program texts exist in German, French
  and Italian already; the region has French and Italian names (`Names::fr`, `Names::it`).

## Consequences

- A Swiss map costs a few MB of terrain per km² (18 MB for 0.5 m, 1.5 MB at 2 m, measured on one tile) and the OSM
  extract of the country (552 MB), once.
- The position error of up to 0.3 m between heights and OSM or the orthophoto is below the pixel of the templates.
- Liechtenstein is covered by the swisstopo models but not by the boundary.
- Open: swissTLM3D for buildings and land cover, the point clouds for the vegetation of forest maps, permit notes
  (federal inventories, the cantons), an example project.
