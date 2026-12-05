# ADR 0239: The green thresholds of the point clouds can be set

- Status: Accepted, extends ADR 0138
- Date: 2026-12-05

## Context

The thresholds of the green shades were measured on leaf-off flights in Germany (ADR 0138), those of the undergrowth
not at all, and neither was checked in the terrain. A live run in the forest of Fontainebleau drew almost no green,
which nobody could judge from the orthophoto. The user cannot check forests themselves and wants help from the
community.

## Decision

- A project can set the five percentages: `--green-thresholds 20,35,50[,35,56]|auto` on `init`, `derive` and `run`,
  `green_thresholds` in the MCP tools `create_project` and `start_pipeline`, `green_thresholds_pct` in
  `freemapper.toml`. The defaults stay.
- One list instead of five switches, so that a tester can pass a setting on as one value.
- The open-land share, the heights of the layers and the cell size stay fixed.
- No field on the area page or in the program window for now.
- The setting counts for the map fingerprint, like the face threshold.

## Consequences

Testing needs one download; `derive` and `export` repeat on the cached clouds. Reports that agree can change the
defaults, perhaps by country or season, in a later decision.
