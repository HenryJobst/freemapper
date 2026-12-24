# ADR 0283: Belgium, point clouds in Flanders

Status: Accepted, extends ADR 0280, 2026-12-24. Source: [docs/regions/belgium-reference.md](../regions/belgium-reference.md),
checked against the live services on 2026-12-24.

## Context

The forest and sprint maps take the vegetation from laser point clouds where a region has them. Of the three Belgian
regions only Flanders gives out single tiles without a login: the DHMV II on the Open LiDAR portal. Wallonia has only
province ZIPs, Brussels ZIPs of 1.7 GB per tile.

## Decision

- Flanders reads the point clouds (`FlandersClouds`, `crates/adapters/be/src/cloud.rs`). The tile index is the WFS layer
  `openlidar:LiDAR_DHMV_II_LAZtiles`, asked with the map box in Lambert 72 (plus a margin of 10 m); the files come from
  `remotesensing.vlaanderen.be/download/openlidar/`, a host the adapter now names.
- The tiles are 500 m flight strips that overlap. Each one is downloaded once and converted into the UTM 31 of the map
  (LAS 1.2, compressed, scale 0.01), because the engine reads only clouds in the CRS of the map. Return and count numbers
  are capped at 5 for the older point format.
- The classes are only 1 (unclassified), 2 (ground) and 9 (water). The vegetation derivation already leaves out
  buildings and water by the cadastre outlines, so no change there. Winter flights understate thickets.
- The estimate is 30 MB per cell of 500 m. A tile that fails does not stop the run: a warning names it.
- Wallonia and Brussels get no point clouds: no single-tile address, and ZIPs too large to read by range.
- The licence is not settled: the portal links the open licence of Flanders v1.2, the metadata speak of use for the
  public good after registration. The user decided to build and merge on the word of the portal; the manual says the
  licence is open.

## Consequences

Flemish forest and sprint maps get a laser vegetation layer. If the licence turns out to be narrower, the backend is one
module that can be switched off. An area in Brussels or Wallonia gets no clouds and says so as before.
