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
