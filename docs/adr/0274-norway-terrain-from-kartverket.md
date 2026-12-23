# ADR 0274: Norway, terrain and surface model from Kartverket, the rest from OpenStreetMap

Status: Accepted, 2026-12-22. Source: [docs/regions/norway-reference.md](../regions/norway-reference.md), checked
against the live services on 2026-12-22.

## Context

Norway publishes open geodata through Geonorge. The height models are open and need no key. The other products a map
wants are not open to a private person: the orthophoto of Norge i bilder needs a token from a GeoID account, which a
private person does not get (the user, 2026-12-22, after asking Kartverket); the FKB vectors (buildings, land use) are
Norge digitalt data. `wms.fkb` serves them as pictures only.

## Decision

- One adapter `norway` for the country, provider `kartverket`, country code `no`. Its outline is the OpenStreetMap
  boundary (relation 2978650, simplified, territorial waters included) with the mainland, Svalbard and Jan Mayen.
- The terrain model is the coverage `las_dtm` of the WCS `wcs.geonorge.no/skwms1/wcs.hoyde-dtm_somlos`, the surface
  model `las_dom` of `wcs.hoyde-dom_somlos` (WCS 1.0.0, GeoTIFF, Float32, native 0.25 m grid). The server reprojects
  to the UTM zone of the map and resamples to the pixel count of the request, so a box of whole metres with that many
  pixels gives the 1 m grid of the area; nothing is warped in freemapper. Pieces of 1000 px.
- A map lies in zone 32 (centre west of 12° E), 33 (to 18° E), 34 (to 24° E) or 35 (east of that; see the addendum
  of 2026-12-23 on zone 35).
- Where no laser survey covers a box, the service answers a tiled TIFF whose tiles are all empty (byte count 0, 1135
  bytes for 100 × 100 px). That is read as no height. An area without any height is an error that names the model.
- No orthophoto, no cadastre: buildings, land use and paths come from the OpenStreetMap extract
  (`europe/norway`, 1.4 GB). `derive` writes the other templates.
- Credit: `Kilde: Kartverket (CC BY 4.0)` with the day of the download. The metadata records of `Høyde DOM1` and
  the DTM1 service in the Geonorge catalogue name Creative Commons BY 4.0 (read 2026-12-23); the first version of
  this ADR had `Kilde: Kartverket` only, because the wording was not read yet.

## Addendum 2026-12-23: heights outside a plausible range

The first sprint example (Bergen) crashed `derive` with `capacity overflow`: near the coast the WCS answers cells
with values such as 5.7e29 or 1e22, below the old bound of 1e30, so the contour levels ran into the trillions. A
cell now holds a height only between -1000 m and 4000 m (Norway lies between the fjord floors and 2469 m); anything
else, like the huge no-data value, is no height. Two examples, the old town of Bergen (sprint) and the Nordmarka at
Sognsvann in Oslo (forest), were built with this version.

## Addendum 2026-12-23: land use from AR50 is not used

The NIBIO `AR50` WFS is open (NLOD) but made for 1:50 000. In the Sognsvann example area it has 12 areas, 11 of them forest, with a vertex every 14 to 22 m, which is 3.8 mm on paper at 1:4000. OSM is finer, so AR50 would only move edges. The large-scale sources (`FKB-AR5`, `FKB-Arealbruk`, `DMK`) are Norge digitalt only, and SR16 is a WMS picture. Land use stays with OpenStreetMap; reopen this when NIBIO opens a large-scale vector service. Details in `docs/regions/norway-reference.md`.

## Addendum 2026-12-23: zone 35 for eastern Finnmark

A map with its centre east of 24° E lies in UTM 35N, the official zone there. freemapper-core has had `Crs::Utm35` since Finland, and the WCS of Kartverket serves `EPSG:25835` (one km² at Kirkenes gave 3 MB in 25835 and in 25834). The scale error in zone 34 would have stayed near 0.15 %, so the change is about matching what Norwegian tools expect, not about accuracy.

## Consequences

- A Norwegian map has no orthophoto template, like a map in Great Britain. If Kartverket opens a free service, it
  becomes a new revision of the adapter.
- Buildings and land use are as good as OpenStreetMap is in the place. FKB-AR5 and AR50 (NIBIO, open) are candidates
  for land use; they are not read yet.
- No point clouds (the download behind `hoydedata.no/LaserServices` is not settled) and no permit notes yet.
