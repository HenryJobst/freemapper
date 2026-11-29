# 0211. Switzerland: the buildings from swissTLM3D

Date: 2026-11-29
Status: Accepted, extends ADR 0209; replaces the buildings from OpenStreetMap of ADR 0208

## Context

ADR 0208 left the buildings of Switzerland to OpenStreetMap (ADR 0206) and ADR 0209 kept it so until the two sources were
compared. swissTLM3D has the layer `TLM_GEBAEUDE_FOOTPRINT`: 2.2 million footprints in an eastern and a western Shapefile
(release 2026-02: 369 + 57 MB and 428 + 65 MB packed, 1.0 and 1.2 GB unpacked, the tables 1.1 and 1.2 GB unpacked), with
the classes `Gebaeude` (1 943 707), `Offenes Gebaeude`, `Lagertank`, `Flugdach`, `Im Bau`, `Mauer gross`, `Sakrales
Gebaeude`, `Hochhaus`, `Treibhaus`, `Kapelle`, `Sakraler Turm`, `Turm`, and later in the data `Einhausung` and
`Unterirdisches Gebaeude`. A trial in the old town of Bern (a map area of 400 m by 400 m with its margin): **760
buildings of swissTLM3D against 284 of OpenStreetMap.**

## Decision

- The adapter's `AlkisSource::buildings` reads the layer the way ADR 0209 reads the land cover (`tlm::Layer`: the same
  archive, the header of each half by range, the half unpacked into the cache once, the Shapefile read record by record),
  and `buildings_from_osm` is `false` for Switzerland. OSM buildings are no longer stored for it.
- The table of the buildings is 1.2 GB unpacked, so it is no longer read as a whole: `shapefile::polygons_in_reader`
  takes the table as a `Read + Seek` and reads the header and then only the rows of the records that are kept.
- Mapping: `Gebaeude`, `Hochhaus`, `Sakrales Gebaeude`, `Kapelle`, `Turm`, `Sakraler Turm` and `Treibhaus` become
  `gebnutzbez` `Gebäude` (the use of the table, else the class, as `funktion`); `Offenes Gebaeude` and `Flugdach` become
  `Sonstiges Bauwerk oder sonstige Einrichtung` with `funktion` `Überdachung`, which the engine draws as canopies (522).
  `Lagertank`, `Mauer gross`, `Im Bau`, `Einhausung` and `Unterirdisches Gebaeude` are left out without a message; a class
  that is new is named once. The day of the last change (`DATUM_AEND`) is `aktualit`; a record without a `UUID` is dropped.
- The estimate lists the larger half of each layer: 600 MB for the land cover, 490 MB for the buildings.

- **The footprints are dissolved.** In swissTLM3D they lie over each other (the outline of a roof over a lower part, a
  building over the arcade it stands on): in the old town of Bern 1 552 pairs overlap, 38 612 of 172 846 m² (22 %) are
  counted twice, and drawn one by one they darken where they overlap and show their edges. `tlm::dissolve` makes the
  footprints of one kind (buildings, canopies) that overlap or touch one area: the union with its holes, in the CRS of
  the map. An area keeps the oid, the use and the day of the change of the largest footprint in it; the footprints are
  taken in the order of their oids, so the result does not depend on the order of the file. 760 footprints of the trial
  area become 55 areas. Buildings and canopies are not merged with each other: the engine cuts a canopy against the
  buildings itself.

## Consequences

- A first map in a half of the country downloads 0.4 to 0.6 GB for the land cover and 0.4 to 0.5 GB for the buildings
  and unpacks 2 to 3 GB into the cache (the tables included); later maps there read the cache.
- Buildings under construction are no buildings on the map until swisstopo has them as buildings.
- Buildings that touch are one object, so a row of houses is one block on the map, as sprint maps draw it; the
  single houses of a block are no longer separate objects (and no separate `freemapper:source_id`).
- Where OpenStreetMap maps a building that swissTLM3D lacks, it stays unmapped: there is no merge of the two sources.
