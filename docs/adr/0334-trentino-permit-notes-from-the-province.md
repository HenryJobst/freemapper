# ADR 0334: Trentino, permit notes from the data of the province

Status: Accepted, 2027-01-01. Extends [ADR 0326](0326-trentino-from-the-files-and-the-wms-of-the-province.md);
the model is [ADR 0323](0323-estonia-permit-notes-from-eelis-the-heritage-register-and-the-units.md).

## Context

`freemapper permits` refused an area in Trentino. The Autonomous Province of Trento publishes, under CC BY 4.0 and
without a key, zipped shapefiles in EPSG:25832 for the whole province
(`https://siatservices.provincia.tn.it/idt/vector/p_TN_<id>.zip`) and its municipalities as the layer `stem:ammcom`
of `https://siat.provincia.tn.it/geoserver/wfs`.

## Decision

- Three permit sources for `Country::It`: `pat-natura` (Natura 2000 sites ZSC and ZPS, the natural and national
  parks, the provincial nature reserves; kinds `Natura2000It`, `ParkTn`, `ReserveTn`), `pat-beni-culturali` (the
  plots of protected buildings and the further direct constraints) and `pat-comuni`.
- The second table of constraints calls itself archaeological but also records buildings that were examined and found
  without interest. Only records whose device protects are kept: declared or implicit interest, areas of respect,
  interest under law 364 and specific provisions. Their label does not call them archaeological.
- The zips are kept in the shared cache (ADR 0132). The reading of zipped shapefiles moved from the German adapter to
  `freemapper-sources`.
- Municipalities carry no code: the layer has only a number of the province.
- Hints in 21 languages: protected areas (provincial law 11/2007, valutazione di incidenza), cultural property
  (D.Lgs. 42/2004, Soprintendenza), forest (municipalities, ASUC and private owners) and the municipalities. The
  hints are chosen by the country `it`; another Italian region with permit sources needs a choice of its own.
- The adapter's revision rises to 2; no new host.

## Consequences

- `permits` works in Trentino.
- Not in the data: local reserves (points only), habitats of protected species, forest owners, constraints the
  province has not mapped, indirect protection of buildings beyond what the second table holds, relics of the First
  World War and archaeology still in the ground.
