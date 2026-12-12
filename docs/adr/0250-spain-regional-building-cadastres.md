# 0250. Spain: regional building cadastres

Date: 2026-12-08
Status: Accepted, extends ADR 0245

## Context

The national Catastro omits Navarre and the Basque Country. Four regional cadastres serve INSPIRE building
footprints without an account or key. Each can return ETRS89 / UTM 30N.

## Decision

- Keep one Spanish adapter. Use the IGN provincial boundaries to send each 300 m square to the services it
  intersects. The Catastro also receives squares that extend beyond the combined regional coverage. The province
  outlines come from the IGN administrative-unit collection, simplified at 0.00002 degrees and embedded in the
  adapter. A 4 m margin covers boundary simplification and projection differences.
- Regional requests use WFS 2.0.0, a latitude-first EPSG:4326 box and EPSG:25830 output. Keep the existing pace and
  retry. Read empty collections as valid. If some squares fail, report their share. If a required service fails for
  every square it receives, use the existing project-wide OpenStreetMap fallback. Treat a response that reports a
  next page or fewer returned features than matched as incomplete.
- Keep the first non-empty building use from an INSPIRE code list. Keep buildings marked `declined` because
  they can still have a standing footprint. Exclude buildings marked `ruin`. Use the source's GML identifier
  for deduplication. Use `ES.BFA.BU.<localId>` in Bizkaia because the service's `BuildingS.<n>` identifier is an
  internal row identifier.
- Record the datasets that supplied stored buildings. Print their credits and the fetch day on the map and in
  the project. Give older records with only the Spanish adapter ID the Catastro credit. Use the regional
  credit wording in the source reference.

## Consequences

Gipuzkoa's responses are larger than the other services' responses, so the download estimate is higher there.
Buildings in border squares can come from several services. The national Catastro still covers the rest of Spain,
including the Canary Islands as in ADR 0247.

Source: [Spain source reference](../regions/spain-reference.md).
