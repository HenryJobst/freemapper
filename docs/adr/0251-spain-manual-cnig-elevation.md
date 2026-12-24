# 0251. Spain: optional CNIG elevation files

Date: 2026-12-08
Status: Accepted, extends ADR 0245

## Context

The 5 m IDEE coverage remains useful, but it smooths away small features. IGN/CNIG publishes MDT02 and
MDS02 with 2 m cells. The download centre asks the person to complete a CAPTCHA. Its product catalogue
and file detail pages are public.

## Decision

- Ask the public catalogue for ETRS89 MDT02 and MDS02 files under the buffered map area. Put their names,
  sizes, detail links and cache folders into `terrain-tiles.md`. Include the missing files in the MCP
  download estimate as optional work for the person.
- The person completes the browser download and puts the files in the named cache folders. Once the files
  cover the buffered area, freemapper reads their Float32 GeoTIFFs in the UTM zone in their names and
  interpolates the elevations onto the map grid.
- Use the 5 m WCS when fine terrain is missing or incomplete. Use MDS02 for the nDSM when the surface files
  cover the area. Delete the file list when all offered files are in the cache. An unavailable catalogue
  leaves the automatic 5 m terrain available.
- Offer the manual files for mainland Spain and the Balearic Islands. The Canary Islands have a different
  geodetic system. MDT50 cm and point clouds remain future work.

Source: [Spain source reference](../regions/spain-reference.md).

## Addendum, 2026-12-24: one way, and the files at hand decide

A second way for the same files had come in beside this one, with its own list (`second-coverage-tiles.md`), its own
folder in the project and its own search. One run named both lists. Both ways also read only the files the
catalogue had just listed: when the CNIG did not answer, or answered with a page without files, the 5 m model
replaced the stored 2 m terrain and the surface model was deleted.

- The files in the folder decide what a run reads: by the name (product, reference frame, zone) and by the bounds in the
  file. The catalogue only says which files are missing.
- Every file serves where it lies; the 5 m model fills the rest of the terrain and a warning names its share. The surface
  model may cover a part of the map.
- `terrain-tiles.md` is the only list and the cache the only folder it names. Files in `data/second-coverage/` of the
  project still count, after those in the cache. The next online fetch deletes the old list.
- A catalogue that fails and one that names no file are treated alike and give a warning. If no file is at hand either,
  stored 2 m terrain and a stored surface model that cover the area stay. A list of an earlier run stays too.
- The Canary Islands take part: their files are in REGCAN95 / UTM 28, whose metres agree with EPSG:25828.
- Dropped: reading ASCII grids under these names. The catalogue offers GeoTIFF only (checked in Madrid, Palma and
  Tenerife on 2026-12-24).
