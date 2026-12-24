# 0254. Sweden: orthophoto and buildings of Lantmäteriet

- Status: accepted, replaces ADR 0202 and ADR 0206 for Sweden
- Date: 2026-12-16

## Context

ADR 0204 made Sweden without an orthophoto, ADR 0206 took the buildings from OpenStreetMap, because Ortofoto
Nedladdning and Byggnad need a legal review by Lantmäteriet that was still pending. A Geotorget account can now
order both. The orthophoto comes as cloud-optimised GeoTIFFs in EPSG:3006 (2.5 km squares, 8 bit, red, green,
blue and infrared, 0.16 m, Deflate blocks of 512 px with overviews, about 670 MB a file). The buildings come as
one GeoPackage per municipality (about 13 MB zipped for Stockholm).

## Decision

- The orthophoto is read by range, only the blocks under the map area, and written as the project's image at
  0.2 m. The newest colour flight comes first, older ones fill what it leaves black. Above 3 km² the first
  overview (about 0.32 m) is read: the full images are about 107 MB per km².
- The buildings are those of Byggnad, all as buildings of unknown use.
- Both products are optional. An account that may not download one (HTTP 401, 403 or 429) still gets a map: the
  buildings come from OpenStreetMap, or the map has no orthophoto template, and a warning names the order.
- The surface model made from the photos (`orto-dsm-cog`) is not used: its licence is "other".

## Consequences

- The reader of tiled TIFFs (ADR 0141) also reads 8-bit colour images and their overviews.
- A person who has not ordered the two products sees two warnings per online fetch.
- A photo of 0.16 m can show people and vehicles. Publishing a map with it is the decision of the person who
  publishes it, under the terms they accepted in Geotorget.

## Addendum 2026-12-24: the files of a municipality are renewed

The zip files of Byggnad and Marktäcke were downloaded once and never again, and an answer that was no zip file
stayed in the cache. The name in the cache now ends with the day the catalogue entry was changed (`updated`, else
`datetime`): `byggnad_kn0183_20261218.zip`. A newer day downloads the file again and removes the older one. On
2026-12-24 all 290 entries of both products had the same day, so Lantmäteriet makes the whole set anew; the files
have 13 MB (Marktäcke) and 3 MB (Byggnad) in the median, 193 MB at most. When the newer file cannot be downloaded,
the older one is used with `warning-tile-cached-older`. A download is kept only when it opens as a zip file, and a
file whose content cannot be read is removed, so the next run downloads it again. Offline reads what is there.
