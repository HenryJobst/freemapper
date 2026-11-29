# 0209. Switzerland: the land cover from swissTLM3D

Date: 2026-11-29
Status: Accepted, extends ADR 0208

## Context

ADR 0208 gave Switzerland the rasters of swisstopo and left the land use to OpenStreetMap. In the Alps OSM maps
woods, water and marsh unevenly. swisstopo publishes the land cover as the layer `TLM_BODENBEDECKUNG` of swissTLM3D:
one national archive of 3.2 GB (release 2026-02 in the catalogue) with the Shapefiles of the whole country. Measured on
the release of 2022-03 (`docs/regions/switzerland-reference.md`): the land cover is cut into an eastern and a western
half of 400 to 560 MB packed and 1.0 to 1.5 GB unpacked, with tables of 10 to 100 MB, and has no spatial index. The
classes are `Wald`, `Gebueschwald`, `Wald offen`, `Gehoelzflaeche`, `Stehende Gewaesser`, `Fliessgewaesser`,
`Feuchtgebiet`, `Fels`, `Lockergestein`, `Felsbloecke`, `Gletscher` and `Schneefeld Toteis`, each also as `locker`.

## Decision

- The adapter gets an `AlkisSource` (`tlm::TlmLandCover`) and `Coverage::Full`; `buildings()` stays empty and the
  buildings stay with OpenStreetMap (`buildings_from_osm`). Which of the two sources draws buildings is checked once the
  buildings of swissTLM3D are read (a later stage).
- The newest release comes from the STAC collection `ch.swisstopo.swisstlm3d`. The central directory of the archive is
  read by range, then the header of each half (the extent, the first 100 bytes, from the first megabyte of the member,
  `zip_range::read_member_head`). A half is unpacked into the cache only when its extent meets the area
  (`swisstopo/tlm3d/<release>/bodenbedeckung_<half>.shp` and `.dbf`, `zip_range::stream_member`, CRC checked). The
  header is kept next to it (`.head`), so an offline run knows which half an area needs.
- The Shapefile is read record by record from the file (`shapefile::polygons_in_reader`), never as a whole in memory;
  only records whose box meets the area are kept. A file in the cache is used while it has the unpacked size of the
  member, else it is unpacked again.
- The outlines are moved from LV95 into the CRS of the map with `Lv95::inverse_accurate`: the inverse polynomials of
  ADR 0208 are good to 2 m only, so their residual is corrected twice, which makes the inverse exact to the forward
  formula (a millimetre).
- Classes: the three woods become `Wald`, `Gehoelzflaeche` `Gehölz`, the waters `Stehendes Gewässer` and
  `Fließgewässer`, `Feuchtgebiet` `Sumpf`. **Rock, scree, blocks, glaciers and snow are left out** without a message:
  there is no land use class for them, and the engine draws land use only through the classes it knows (ADR 0210 adds
  rock, scree and boulders as candidates). A class that is
  new in a release is named once in a warning. A record two halves deliver is kept once (by its `UUID`).

## Consequences

- The first map in a half of the country downloads 0.4 to 0.6 GB and unpacks 1 to 1.5 GB into the cache (the table
  included, up to 100 MB); every later map in that half reads the cache. The estimate lists 570 MB as the larger
  half unless a release is cached.
- Maps of high mountains have little land use for now: the bare rock and the scree of the Alps are the classes that are
  left out. A later stage adds terrain classes (rock areas, scree, glaciers) through the candidate layers.
- The buildings of swissTLM3D (330 to 370 MB per half) are open; they are read only if OSM turns out to be worse.
