# ADR 0308: A map at a border is decided by its own area

Date: 2026-12-30

Status: Accepted, extends ADR 0231, 0280 and 0284

## Context

Great Britain and Belgium each hold several areas with services of their own: England, Wales and
Scotland for the LiDAR, Flanders, Brussels and Wallonia for everything. The review of 2026-12-30
found three choices about a whole map that were made from a stand-in for its area, and writing the
tests found a fourth:

- Great Britain chose the LiDAR by the centre of the map. A map across the border of England and
  Wales or of England and Scotland (Chepstow, Hay-on-Wye, Berwick, Gretna) asked one nation. The
  part of the other got the 50 m heights of OS Terrain 50, and the warning said that share had no
  LiDAR, although the neighbour has 1 m data there.
- Belgium asked whether the buildings come from OpenStreetMap with the box in EPSG:25833 and took
  its envelope in UTM 31. The two grids are turned by about 9° against each other, so that window
  was about a third wider than the map: 320 m more on each side at 2 km. A Flemish map close to
  Brussels lay in one region for the rasters and for the service of the buildings, and still got
  the buildings of OpenStreetMap.
- Belgium read the regions of an area at 21 × 21 points. A strip of a second region narrower than
  a twentieth of the side lay between the points; its heights stayed empty.
- Belgium had no outline of Wallonia: it was the rest of the country. The country outline of
  OpenStreetMap holds the territorial sea, the outlines of the regions do not. So the sea off the
  Flemish coast was Wallonia, and a map of a beach in Ostend or Knokke counted as a map across
  two regions: it stopped for the terrain files of Wallonia, took its buildings from
  OpenStreetMap and had no nDSM.

## Decision

- **Great Britain asks every nation the area touches.** The nation of the centre comes first and
  sets the cell size; then each other nation whose outline the area touches fills the cells that
  are still empty, each survey of it in turn. OS Terrain 50 fills only what no nation has. The
  record and the credit name every model that gave a height. A neighbour that cannot be read is a
  warning, and its part falls to the 50 m model; the nation of the centre must answer, as
  before. The outlines hold Scotland now, so an area in England or Wales alone asks no Scottish
  survey.
- **The question about the buildings takes the map area.** `RegionAdapter::buildings_from_osm_in`
  gets the `FetchArea`: the box in EPSG:25833 that picks the regions, and the map area in the CRS
  of the map, the same box the rasters and the service of the buildings are asked for. Belgium
  decides from the latter.
- **The regions of Belgium are told from their outlines.** `Regions::shares` clips each outline
  with the area and takes the share of the area. A region counts from 1 m² on, one cell of the
  height grid: less is no height the map could lose, and outlines simplified differently leave
  such slivers on a border.
- **Wallonia has an outline of its own.** `data/make_wallonia.py` makes it from the file at hand:
  the country without Flanders and Brussels, of that the parts of at least 1 km² south of
  50.9° N. Those are the main part and the exclave Comines-Warneton. The sea and the slivers of
  a few metres along the Dutch border are no region; a cell there takes the first region of the
  map, as a cell abroad does.

## Consequences

- A map across a British border has 1 m heights on both sides. It makes one more request per
  neighbouring nation, and so does a map whose box in EPSG:25833 touches the outline of a
  neighbour without holding land of it.
- The outlines of the British nations come from Natural Earth 1:10m and can lie some hundred
  metres beside the border. A map that crosses the border by less than that can still miss the
  neighbour; the 50 m model and its warning then stand in, as before.
- A map of the Belgian coast is a map of Flanders.
- A map with a narrow strip of a second Belgian region is a map across regions (ADR 0284): no
  nDSM, the buildings of OpenStreetMap, and for a strip of Wallonia the files a person downloads.
  Before, such a strip was not seen and stayed without heights.
- `buildings_from_osm_in` changed its parameter. Belgium is the only adapter that implements it.
