# 0223. Austria: buildings from the services of Tirol and Vienna

Date: 2026-11-30
Status: Accepted, extends ADR 0215 and ADR 0206

## Context

Stage 1 of Austria (ADR 0215) draws the buildings from OpenStreetMap. Three better sources were looked at on
30 November 2026, each asked by hand without a login:

- **The BEV** has the footprints of the whole country as "DLM Bauwerke", a GeoPackage of 2.6 GB (CC BY 4.0, MGI Austria
  GK Central, EPSG:31255, a LoD1 block model, `Accept-Ranges` on) with the Austrian address register's number on every
  building. It has no spatial index in its first page, so a map would read or stream the whole file once, and its CRS
  needs a datum transformation that freemapper does not have yet. The cadastre (DKM) holds parcels, not buildings.
- **Tirol** publishes the roofs of 494 000 buildings as a WFS 2.0 (the Land Tirol, CC BY 4.0) that answers a window as
  GeoJSON in EPSG:25832 or 25833. A first sample north of Innsbruck gave 302 roofs where OpenStreetMap had 273 in the
  same square kilometre, and 115 against 75 at the edge of a settlement.
- **Vienna** publishes the multi-purpose map (Mehrzweckkarte) as a WFS 1.1 (Stadt Wien, CC BY 3.0 AT): the layer
  `ogdwien:FMZKBKMOGD` holds buildings, canopies, passages and kiosks, told apart by `LAYER`.
- The other states have no open building footprints (Styria publishes statistics only).

The engine takes the buildings of a project from one file, from the cadastre or, for a region that sets
`buildings_from_osm` (ADR 0206), from the OSM extract. A region either has a cadastre or has none
(`Coverage::Rasters`), and it asked for neither a service of buildings nor a mixture of the two.

## Decision

- **`RegionAdapter::buildings_from_osm_in(region_bbox)`** (default: `buildings_from_osm()`) answers for the map area.
  Austria answers `false` where a state service has all the buildings of the area and `true` elsewhere. The adapter sets
  `buildings_from_osm()` to `true`: ADR 0215 said that the buildings come from OSM, but the switch was missing, so a map
  in Austria had none until now.
- **A state service has the buildings of an area** when the area plus a margin of 1 km lies wholly inside the polygon
  of Tirol or Vienna (Natural Earth 1:10 m admin-1, public domain, a few hundred metres accurate, rounded to 4 decimals
  in `crates/adapters/at/data`). Near a state border, and where one map reaches into two states, OpenStreetMap supplies
  all the buildings, so a map never mixes the two.
- **`buildings_from_service_without_cadastre`**: a region without a cadastre (`Coverage::Rasters`) whose adapter has an
  `AlkisSource` and does not take the buildings from OSM for this area gets its buildings from that source. The land use
  stays with OpenStreetMap, as for every `Coverage::Rasters` region; the source returns none. The progress lines name
  the source "Tirol/Wien".
- **The footprints are dissolved.** The footprints of one kind that overlap or touch are one area with its holes
  (`geo::unary_union`), as swissTLM3D has it (ADR 0211); drawn one by one they darken where they overlap and show their
  edges. Vienna's canopies, passages and kiosks (`LAYER` other than `Gebäude`) are left out. The objects come in the
  ALKIS schema the engine reads, with `funktion` `yes` as an OSM building has it, and the ids `ATTI<n>` and `ATWI<n>`
  in the order of the union.
- **Credit.** `Datenquelle: Land Tirol – data.tirol.gv.at (CC BY 4.0)` and `Datenquelle: Stadt Wien – data.wien.gv.at
  (CC BY 3.0 AT)`, named when the project holds buildings of the adapter. The record of the buildings names no state, so
  the adapter finds it from the area of the terrain model or the orthophoto in both zones, with the border margin
  shortened by the 300 m the rasters reach over the area; without either record no state is named. (The registry
  knows no object id prefix of Austria, so the record of the buildings has no region either.)
- **Hosts.** `dservices3.arcgis.com` (the ArcGIS Online service of the Land Tirol) and `data.wien.gv.at` join the hosts of
  the adapter.

## Consequences

- A map inside Tirol or Vienna has the footprints of the state with the same generalisation, minimum sizes and mask as
  register buildings; one anywhere else keeps OSM.
- Buildings have no use in either service, so the maps of the two states cannot tell a house from a shed by `funktion`.
- The service of Tirol answers a window in one piece (19 700 roofs for 8 km by 7 km in the city); a very large map area
  is a large answer, kept to 200 000 features for Vienna.
- Open: the BEV buildings for the whole country (a datum transformation from EPSG:31255 and the 2.6 GB file read once
  into the cache), the other states if they publish footprints, and the record of the buildings naming its source so that
  the credit needs no guess.

Source: `docs/regions/austria-reference.md`.

## Addendum 2026-12-30

From the review of 2026-12-30 (GitLab-Issue 28): the credit of the buildings told the service from the recorded box
and tried zone 32 first. The same coordinates read in zone 32 lie 6° further west, so maps of Güssing, Oberpullendorf
and Rechnitz in the Burgenland (zone 33) fell into the polygon of Tirol and named the Land Tirol, although the BEV
gave their buildings. `UsedSources` now carries the CRS of the project, and the credit reads the box in that zone
only. A caller that does not know the zone still has both tried.
