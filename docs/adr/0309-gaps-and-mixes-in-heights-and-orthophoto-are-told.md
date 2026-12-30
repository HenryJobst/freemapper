# ADR 0309: Gaps and mixes in heights and orthophoto are told

Date: 2026-12-30

Status: Accepted, extends ADR 0299

## Context

A map is as good as the data under it, and the mapper cannot see from the map where the data were
worse. Most adapters say so in a `warning:` line: tiles that are missing, cells without a height,
a share that comes from a coarser model. The review of 2026-12-30 found six places that stayed
silent:

- Thuringia reads each tile from the survey of 2020 to 2025, else from the one of 2014 to 2019
  (ADR 0299). A map across the edge of the newer flights got both in one mosaic without a word,
  and `freemapper.toml` named one month, that of the centre tile. Contours and the nDSM then join
  heights measured up to eleven years apart.
- Hesse, Thuringia and Hamburg did not count cells without a height inside a tile they
  delivered. North Rhine-Westphalia, Rhineland-Palatinate, Bavaria, Schleswig-Holstein and
  Mecklenburg-Vorpommern do.
- Austria painted an orthophoto tile that basemap.at lacks black, without a warning. Finland and
  Estonia leave it white and name the share.
- Sweden left out every area whose geometry names another reference system than EPSG:3006. If
  Lantmäteriet changed the system, land cover and buildings would come out empty; the monuments
  of the permit notes too.
- Saxony dropped rows of the tile index that have no usable tile name or date, without a count.
- France printed `0.0 %` for a share of the general model below a twentieth of a percent.

## Decision

Data that are mixed, holed or left out are told in a `warning:` line, with the existing lines
where one fits.

- **Thuringia tells the mix once, with the terrain.** `warning-tlbg-surveys-mixed` names the
  tiles of the older survey and the years of both. The surface model follows the terrain tile by
  tile, so one line holds for both. The record of each model names both surveys, the one of the
  centre first: `2022-02 (2020-2025), 2015-03 (2014-2019)`. Each month is that of one tile of
  the survey (the centre tile where it has one), as the single month always was that of one
  tile. This costs one small ranged request more, and only on a mixed map.
- **Hesse, Thuringia and Hamburg count empty cells with `paste_tile`**, as the shared mosaic
  does, and tell them with `warning-model-tile-cells-empty` per tile. They do not set
  `uncovered_permille`: that field belongs to models whose gaps nothing else reports, and its
  line would repeat the missing tiles. At a state border the line is the rule, because the
  tiles end there.
- **Austria leaves a missing orthophoto tile white, counts the pixels and warns** with
  `warning-orthophoto-gaps`, at least 0.1 %.
- **Sweden counts the areas in another reference system** and tells them per system in a
  `warning-error` line, as it tells a land cover class it does not know. The map is still made.
  The monuments are stricter: a file with such a geometry is refused as unreadable, so the
  permit notes say that they leave the source out. Read as empty, the file would say there are
  no monuments.
- **Saxony counts the rows it leaves out** and tells them with the two lines North
  Rhine-Westphalia has for its tile list. Their keys lose the state:
  `warning-list-rows-unusable`, `warning-list-rows-undated`.
- **A share that is not zero reads at least 0.1 %** in France, as in Italy and Northern
  Ireland.

## Consequences

- A map of Thuringia over two surveys says which tiles are older. The mapper checks contours and
  vegetation height at their edges.
- Maps at the border of Hesse, Hamburg or Thuringia now name cells without a height that were
  silent before. That is one line per tile at the border.
- The Austrian orthophoto has white where it had black. A stored image is kept as it is until
  it is fetched again; the warning comes with the fetch, not with a run that reuses the image.
- An older project keeps the single month in its record until the next online fetch.
- The format of `date` in the record of a height model is free text; nothing reads it but a
  person.
