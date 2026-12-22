# ADR 0271: Denmark, buildings and land use from GeoDanmark

Status: Accepted, 2026-12-22. Source: [docs/regions/denmark-reference.md](../regions/denmark-reference.md), checked
against the live service on 2026-12-22. Stage 2 of [the plan](../superpowers/plans/2026-12-22-denmark.md); it
builds on [ADR 0270](0270-denmark-rasters-from-datafordeler.md).

## Context

Stage 1 took buildings and land use from the OpenStreetMap extract. Datafordeler also serves the footprints of
GeoDanmark Vektor. The paths tried on 2026-12-22 (`GeoDanmark60/...`, `GEODKV/WFS`, `BBR/WFS`) answered `503` or
`404`, but `GEODKV/GEODKV_WFS/1.0.0/WFS` answers `200` with the same key. The BBR service
(`BBR/BBR_WFS/1.0.0/WFS`) answers too, but gives each building as a point, not as a footprint.

A search shows that Datafordeler is retiring its older entity-based WFS services (a list "services phased out in
2026"). `GEODKV` may go.

## Decision

- Buildings and land use come from the WFS `GEODKV/GEODKV_WFS/1.0.0/WFS`, WFS 2.0.0, `outputFormat=application/json`,
  `srsName=EPSG:25832`, the types `geodkv_v001:<name>_current`. Pages of 5000 objects in the order of
  the local id, at most 100 pages per type (500 000 objects), then an error.
- Buildings: `bygning`. One with the status `Anlagt` or `Under nedlæggelse` stands; `Projekt godkendt` does not, and
  neither does one with `synligBygning` false. GeoDanmark states no use of a building (the BBR does), so each is a
  building of function `Sonstiges Gebäude`.
- Land use: `skov` (use `Plantebælte` is scrub, else forest), `kratbevoksning` (scrub), `hede` (heath),
  `vaadomraade` (marsh), `soe` (lake), `sandklit` (bare ground). Roads, squares and car parks stay with OSM: GeoDanmark
  holds them as centre lines and edges (`vejmidte`, `vejkant`), not as areas.
- The adapter names the host `wfs.datafordeler.dk` (revision 1 of the manifest stays, the adapter is not yet
  released). The requests go through the same policy and `KeyedFetcher` as the rasters, so the key is added just
  before sending and removed from every error.
- A service that does not answer for the buildings gives a map with the buildings of OSM and a warning
  (`buildings_fall_back_to_osm`), because the service may be phased out. The land use has no such fall back: a
  failure there is an error, as in other regions.

## Consequences

- A map near Copenhagen (Frederiksberg, 0.6 km by 0.5 km) reads 541 buildings, 10 forest, 10 scrub and 10 lake
  parts, and draws the park and its lake.
- A building has no use, so the map does not tell schools or churches from houses. The BBR could add that later.
- If `GEODKV` is switched off, buildings fall back to OSM at once; the land use needs a new source then.
