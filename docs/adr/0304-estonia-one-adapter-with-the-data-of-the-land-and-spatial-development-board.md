# ADR 0304: Estonia: one adapter with the data of the Land and Spatial Development Board

Date: 2026-12-30

Status: Accepted

## Context

Estonia publishes its elevation data, orthophotos and topographic database openly, without a login or a key
(issue #645, [source reference](../regions/estonia-reference.md)). All of it is in L-EST97 (EPSG:3301), a
Lambert conformal conic that neither freemapper nor freemapper-core knows.

## Decision

- One code adapter, `estonia`, in the crate `freemapper-adapters-ee`. Maps lie in UTM 35N for the whole country.
- L-EST97 is written in the adapter (GRS 80, tied to ETRS89, so no datum shift), tested against buildings the WFS
  of the Board gives in EPSG:3301, 4326 and 25835. It is used for the rasters only: the objects of the Estonian
  Topographic Database (ETAK) are asked in the CRS of the map, which the server converts.
- Terrain: the 1 m GeoTIFF of a 5 km sheet, read by range, only the blocks under the map. Surface: the 1 km files
  of the 1 m surface model, kept in the cache.
- Orthophoto: per 1 km sheet the 0.1 m ZIP of the built-up areas where the portal lists one, else the 0.2 m ZIP
  of the 5 km sheet (170 to 350 MB). The newest RGB GeoTIFF of the list is taken. The TIFF is unpacked into the
  cache and the image is written at 0.2 m, as for the other states. The download estimate cannot list the portal,
  so it names the worst case, the 5 km sheets.
- The portal answers errors with a web page and status 200 or 206, so every answer is judged by its content. A
  sheet without data leaves its part empty with a warning; a map without any terrain stops.
- Credit as the licence asks it: the licensor, the data and their date, and the address of the licence in
  `ATTRIBUTION.txt`.
- Paths come from the Geofabrik extract of Estonia. The yards of ETAK (`e_302`) become the private ground of the
  other cadastres: private yards as residential land, production yards as industrial land.

## Not in this stage

Laser point clouds, permit notes and examples. The photo WMS of the Board is watermarked and not used, so the
area page shows no orthophoto.

## Consequences

The first map in a rural area downloads a 5 km orthophoto sheet of up to 350 MB, which stays in the cache
unpacked. Not verified: rate limits of the portal, the vertical datum, the flight year of the surface model, and
sheets at the coast and the border.
