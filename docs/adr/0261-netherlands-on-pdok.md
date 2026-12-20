# ADR 0261: The Netherlands as a region adapter on PDOK

Status: Accepted, 2026-12-20. Source: [docs/regions/netherlands-reference.md](../regions/netherlands-reference.md), checked
against the live services on 2026-12-20.

## Context

The Netherlands publish nearly everything freemapper needs as open data on PDOK, the platform of the Kadaster, without
a key: the AHN terrain and surface model, aerial photographs, the BAG buildings and the BGT topography. All services
answer in EPSG:25831 (UTM 31N) except the BGT, which only knows degrees.

## Decision

- A new adapter `netherlands` (`crates/adapters/nl`, `Country::Nl`) with one map CRS, `Utm31`, for the whole country.
- Terrain and surface model from the AHN WCS. A request with `SUBSETTINGCRS`, `SUBSET` and `SCALESIZE` over whole
  metres gives an exact 1 m grid; without them the pixels are not square. The server writes NoData as `3.4e38`, so the
  decoder maps everything from `1e30` up to NaN. The DTM has no height under buildings (about 27 % of a city centre);
  holes are filled from the edge inwards with the mean of the valid neighbours, at most 50 m deep, so the sea and
  foreign land stay empty.
- Buildings from the BAG WFS (`bag:pand`), paged by `identificatie`; land use and roads from the BGT OGC API,
  asked in degrees with the server-side filter `eind_registratie IS NULL`. The BGT road surfaces become the German
  words the engine reads: `rijbaan*` is `Straßenverkehr`, `voetpad` and `fietspad` are `Weg`, `parkeervlak` is
  `Platz/Parkplatz`. Bridges, tunnels, steps, yards and dry ditches are left out.
- The outline is the Kadaster land boundary, simplified to 25 m with Douglas-Peucker. The Geofabrik polygon has 451
  points and puts the border at Coevorden hundreds of metres off, so a German point counted as Dutch. A test pins the
  place.
- Paths from the OpenStreetMap extract of Geofabrik (1.35 GB). No point clouds, no permit notes: `permits` refuses.

## Consequences

- A Lower Saxony or North Rhine-Westphalia map at the border asks both cadastres and warns that the rasters end there.
- The first map downloads 1.35 GB for OSM; the terrain costs about 3 MB per km², the orthophoto about 7 MB.
- The aerial photographs carry the licence “no restrictions, credit Beeldmateriaal.nl”; the credit line names it.
- Open: permit notes (Natura 2000, Rijksmonumenten), laser points (AHN point clouds), example maps.
