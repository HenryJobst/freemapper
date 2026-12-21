# ADR 0268: Permit notes of the Netherlands from PDOK

Status: Accepted, 2026-12-21. Extends [ADR 0262](0262-netherlands-on-pdok.md). Checked against the live services on
2026-12-21.

## Context

The adapter of the Netherlands refused `freemapper permits`: it had no permit sources. Three open services of PDOK
(`service.pdok.nl`, a host the adapter asks already) hold what the notes need and answer GeoJSON without an account:

- `rvo/natura2000`: the Natura 2000 areas of the RVO (public domain mark 1.0), one layer for habitats and birds together.
- `cbs/gebiedsindelingen/2026`: the provinces and municipalities of the CBS (CC BY 4.0). The service is versioned by
  year; the generalised layers are enough for a share of a map area.
- `rce/beschermde-gebieden-cultuurhistorie`: the national monuments (points and terrain polygons), the protected
  townscapes and villages and the world heritage of the RCE (CC BY 4.0).

The services have three quirks. A box asked as `lon,lat,lon,lat,EPSG:4326` finds nothing; `lat,lon,lat,lon` with the
URN `urn:ogc:def:crs:EPSG::4326` works. Without `srsName=EPSG:4326` the shapes come in RD New; with it they come
longitude first in WGS 84. The monument points are limited to 1000 a page, and the old town of Utrecht alone holds more.

## Decision

- Three sources in `crates/adapters/nl/src/permits.rs`: `rvo-natura2000`, `cbs-gebiedsindelingen` and
  `rce-beschermde-gebieden`. No new host; the adapter's revision becomes 3.
- A new kind of protected object, `Natura2000Nl` (`natura2000-nl`), which names the nature authority. The Natura 2000
  kinds of other countries carry the terms of their country (the Spanish SOO, the French site d'importance
  communautaire), so the Dutch one has its own label with the Dutch term.
- Provinces are `AdminUnitLevel::Region`, municipalities `Municipality`, each with the CBS code (`PV26`, `GM0344`),
  which the notes print as "CBS PV26".
- The monument points are read page by page up to ten pages (10 000 monuments); the notes say so in the `gaps` of the
  source. A single monument is named by its kind (Rijksmonument) alone, an area with its name: with a name each, a
  town's 150 monuments would be 150 lines.
- Hints (`notes.rs`, in all 21 languages): protected areas (a Natura 2000 area can need a permit or an assessment of
  its effects under the nature rules of the Environment Act, the province is usually the competent authority),
  monuments (works on a national monument usually need an environmental permit of the municipality, a protected
  townscape has rules in the municipality's plan; monuments of provinces and municipalities and archaeological sites
  are not in the data), forest on a forest map (many owners, none in an open source), and the municipalities (the
  municipality decides on its public space, an event usually needs an event permit of the mayor under the general
  local bylaw). The hints cite no articles: the Environment Act replaced the nature and heritage acts on
  1 January 2024 and the notes cannot check which rule applies to a given place.

## Consequences

- `freemapper permits` works for the whole of the European Netherlands, and a map in the Netherlands gets no German
  source. The permit run takes seconds; a town asks up to eleven requests for the monument points.
- Not covered: national parks and nature reserves outside Natura 2000, the Nature Network Netherlands, provincial and
  municipal monuments and archaeological sites, forest owners. The notes say so, in the source table and in the hints.
- The service of the CBS is named by year. When PDOK retires 2026, `UNITS_WFS` has to move to the next year; the nightly
  `adapters probe` shows it.
