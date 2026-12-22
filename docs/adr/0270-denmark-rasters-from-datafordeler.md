# ADR 0270: Denmark, terrain and orthophoto from Datafordeler

Status: Accepted, 2026-12-22. Source: [docs/regions/denmark-reference.md](../regions/denmark-reference.md), checked
against the live services on 2026-12-22. Stage 1 of [the plan](../superpowers/plans/2026-12-22-denmark.md).

## Context

Denmark publishes the DHM (terrain and surface model, 0.4 m) and the GeoDanmark orthophoto as free data, but only
behind an API key of Datafordeler. Dataforsyningen, which served the same data with a token until 2026-11-30, answers
`401` to every request, also with the Datafordeler key. The services take the key only in the address (`apikey=`);
none of five header spellings worked. A new key reaches the servers one after the other: the first requests
answered `401` and `200` alternately, and after about 25 minutes all `200`.

## Decision

- A new adapter `denmark` (`crates/adapters/dk`, `Country::Dk`), one map CRS, `Utm32` (EPSG:25832), for the whole
  country. Bornholm lies in zone 33; zone 32 stays valid there (the scale error stays under 0.2 %).
- The key comes from `FREEMAPPER_DK_TOKEN`, is blank-trimmed and held as a `Password` that has no `Debug` and no
  `Display`. The adapter builds its addresses without it. A `KeyedFetcher` adds `apikey=` just before the request goes
  out (percent-encoded) and removes the key from every error that names an address and from every answer, because
  a service repeats the request in an exception report (the capabilities of the WMS do) and a reader quotes the start
  of such an answer in its error. So neither a message nor a log carries it. Without a key no request is sent, and the
  error names the variable and what it takes to make a key.
- Terrain and surface model from the WCS `DHMNedboer/dhm_wcs` (`dhm_terraen`, `dhm_overflade`), WCS 1.0.0, asked in
  pieces of 1000 × 1000 px over whole metres, which gives the 1 m grid. A cell below -1000 or from 1e30 up is no
  height. A box outside the national extent is an exception report, and the decoder says so with its first 300
  characters.
- Orthophoto from the WMS `GeoDanmarkOrto/orto_foraar`, layer `orto_foraar_12_5` (12.5 cm), pieces of at most 4000 px. The first version asked `orto_foraar_10` (10 cm); that layer holds images only around Copenhagen and answers a white image elsewhere, found when the forest example at the Himmelbjerget came out white (2026-12-22).
- The outline is the boundary relation of OpenStreetMap (50046), 2255 points, territorial waters included. It is
  coarse at the border to Germany; the adapter of Schleswig-Holstein holds the other side. A finer outline waits for
  the DAGI service.
- No area-page preview: the orthophoto service takes the key in the address, which a page must not carry.
- Buildings, land use and paths from the OpenStreetMap extract of Geofabrik (`europe/denmark`, 500 MB).

## Consequences

- Without a key a Danish run stops at the orthophoto with the message that names `FREEMAPPER_DK_TOKEN`.
- The credit line names the SDFI. Its licence terms are the SDFI's "Vilkår for brug af frie geografiske data" (November 2022; commercial and non-commercial use with the source named, found 2026-12-22 and not yet confirmed by the agency by mail); the capabilities state no fees
  and no constraints. Check before the adapter is called usable.
- Open: the WFS of GeoDanmark and BBR (`wfs.datafordeler.dk` answers `503`), the point clouds, the permit notes.
