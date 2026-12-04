# 0235. France: one adapter with the data of IGN

Date: 2026-12-04
Status: Accepted

## Context

France is the next country of issue #227. IGN serves its open data (Licence Ouverte 2.0) from one host,
`data.geopf.fr`, without a key: LiDAR HD height models and the orthophoto by WMS, BD TOPO and the register of farm
parcels (RPG) by WFS. The figures are in the [source reference](../regions/france-reference.md).

## Decision

- One code adapter `france` for metropolitan France and Corsica; no overseas territories. Maps use ETRS89 / UTM 30N,
  31N or 32N by their centre. The services refuse EPSG:258xx, so requests name EPSG:326xx with the same coordinates.
- Terrain from the LiDAR HD terrain model. Where it has no data, the general elevation model of IGN fills the holes
  and the run warns with the share. The surface model is never filled and is empty wherever either LiDAR HD model
  is, so the nDSM never compares two surveys.
- Heights below -20 m and the two pixels around them are no data: at coasts the service blends its no data value
  with real heights.
- Buildings, vegetation, water, sports grounds and cemeteries from BD TOPO; arable land, meadows and permanent crops
  from the RPG, because BD TOPO has no farmland. Parks and lawns stay OpenStreetMap candidates. Light constructions
  are drawn as buildings: the flag does not tell an open roof from a closed shed.
- Paths from the 22 regional Geofabrik extracts, not the extract of the whole country.
- The outline is OpenStreetMap relation 1403916 with the territorial waters. The outline of the BD TOPO regions ends
  at the shore and refused maps of harbours.
- The outline of Switzerland and Liechtenstein now comes from OpenStreetMap too (relations 51701 and 1155955,
  about 25 m). Natural Earth, used before, lay up to 2 km inside France and would have refused French towns beside
  Geneva and Basel.
- Addresses are constants of the crate, as in the Czech, Swiss and Austrian adapters.

## Consequences

- No permit notes, point clouds or examples yet; `permits` refuses a map in France.
- A map across the border of France is refused, as for every country outside Germany (ADR 0164).
- IGN blurs sensitive military sites in the orthophoto; freemapper shows them as served.
