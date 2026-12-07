# 0247. Spain: the Canary Islands in UTM 28

Date: 2026-12-07
Status: Accepted, extends ADR 0245

## Context

The first stage of Spain (ADR 0245) left out the Canary Islands. They lie in UTM zone 28, and the `Crs` that
freemapper-core pinned had zones 29 to 34 only. The IGN and the Catastro cover the islands, but not in the systems
they use on the mainland. The probes of 2026-12-07 are in the [source reference](../regions/spain-reference.md):

- The WCS has the islands only in the coverage `Elevacion4083_5` (REGCAN95 / UTM 28N, EPSG:4083).
- The PNOA WMS answers in `EPSG:25828`.
- The Catastro WFS answers there only in `EPSG::32628` (WGS 84 / UTM 28N). `25828` and `4083` give "No records".
- Geofabrik files the islands under `africa/canary-islands`, 58 MB.

## Decision

- freemapper-core v0.41.0 adds `Crs::Utm28` (EPSG:25828). `Crs::for_position` picks it west of 12° W, and the OCAD
  grid code is 63001.
- The adapter `spain` stays one adapter and picks the requests by the zone of the map (approach A of the design). A
  second adapter `canarias` would duplicate code and split Spain in the lists.
- In zone 28 the terrain comes from `Elevacion4083_5`. freemapper sends the map's own metres as subsets and does not
  reproject: REGCAN95 and ETRS89 agree to well under a metre. Sea cells at 0 m stay heights.
- In zone 28 freemapper asks the Catastro in EPSG:32628 and reads the answer as EPSG:25828. The difference is about a
  metre or less, below what a sprint map draws, and the reference records it.
- The outline and the extract list take Geofabrik's polygon of the islands unchanged. It is a seven-corner box over
  the sea that leaves out Africa, Madeira and the Savage Islands.

## Consequences

- Maps on all seven islands, with the same products as on the mainland: 5 m terrain, orthophoto, cadastre buildings,
  OSM paths and land use.
- Buildings on the islands may sit up to about a metre off their true ETRS89 position.
- A map area in the sea between the islands passes the region check, as the sea between the mainland and the
  Balearic Islands already did.
- Ceuta and Melilla stay outside.
