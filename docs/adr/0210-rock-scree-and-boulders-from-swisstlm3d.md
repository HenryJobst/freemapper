# 0210. Rock, scree and boulders from swissTLM3D as terrain candidates

Date: 2026-11-29
Status: Accepted, extends ADR 0209; the three kinds became map objects in ADR 0220

## Context

ADR 0209 left out the classes of the land cover that have no land use class: bare rock, scree, boulders, glaciers and
snow. In the Alps they are most of the ground above the tree line (the east half of the country holds 123 333 areas of
`Fels`, 81 155 of `Lockergestein`, 1 315 of `Felsbloecke`). Both symbol sets have a symbol for each of the first three:
214 bare rock, 210 stony ground and 208 boulder field. The engine draws the land use through `open_land_class`
(`build/open_land.rs`), which maps `nutzart` and `bez` to a symbol and says whether the area is a map object or a
candidate.

## Decision

- The adapter writes the classes `Fels`, `Lockergestein` and `Felsbloecke`, each also as `locker` (the same ground with
  loose tree cover), as the land use class `Unland/Vegetationslose Fläche` (an AdV class that is in the list already)
  with the kind `bez` = `Fels`, `Lockergestein` or `Felsblöcke`.
- `open_land_class` maps that class with these three kinds to 214, 210 and 208, **as candidates, never as map objects**:
  the classes say what the ground is, not how it is passed or whether a face or a cliff lies in it, which the terrain
  and the mapper say better. By the number of the symbol they go to the terrain layer of the candidates
  (`candidates-terrain.omap`). The same class of German ALKIS has other kinds (`Fels, Felsblock, Felsplatte`) and stays no
  land use; so does the class without a kind.
- The three words of the kinds are constants of both sides, and a test of the engine holds them equal
  (`freemapper_adapters_ch::tlm`).
- Glaciers (`Gletscher`) and snow fields (`Schneefeld Toteis`) stay out: no symbol of ISOM 2017-2 or ISSprOM 2019 has
  them.

## Consequences

- A map in the high mountains has its rock, scree and boulder fields as candidates to check, true to position.
  A trial in the Bernese Oberland (a 600 m area) gave 25 land use parts instead of 3: 6 areas of bare rock and 12 of
  stony ground in the candidates of the terrain.
- A rock area is a candidate where it is a face, too: the rock faces of the terrain (206, ADR 0200) lie over it.
  Which of the two is right is a decision of the mapper.
- A later step may turn rock and scree into map objects where the slope or the orthophoto confirm them.
