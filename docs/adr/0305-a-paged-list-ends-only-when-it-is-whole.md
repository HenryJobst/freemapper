# ADR 0305: A paged list ends only when it is whole

Date: 2026-12-30

Status: Accepted

## Context

Buildings, land use and trees come from services that give out a list page by page. Seven loops
did that, each with its own rule for the end. Most took the first page with fewer objects than
asked for as the last one. That is wrong where a service caps a page below what was asked for,
ignores the start index or leaves out the link to the next page: the first 1000 or 5000 objects
were then stored as the whole layer, without a warning. A map area of 4 km × 4 km in the centre
of Berlin has about 17,600 buildings.

A check of the built-in services on 2026-12-30 (one small area each):

- The ALKIS WFS of Saxony, Thuringia, Hesse, North Rhine-Westphalia, Lower Saxony,
  Rhineland-Palatinate, Schleswig-Holstein, Hamburg, Mecklenburg-Vorpommern, Saarland and
  Baden-Württemberg answer `RESULTTYPE=hits` with a number. Saxony-Anhalt answered 503 that day.
- Berlin names `numberMatched` and `totalFeatures` on every page, and its pages add up to them.
- UrbIS (Brussels) names the number. The GRB (Flanders) writes `totalFeatures: "unknown"` and no
  `numberMatched`; the answer recorded for the tests still has the number.
- The ArcGIS servers of Wallonia (PICC) and Czechia (RÚIAN) write `exceededTransferLimit` on a
  page they cut. `returnCountOnly` of RÚIAN gave 353 where the object ids and every paging gave
  334, so the count of an ArcGIS server is not used.

## Decision

- One loop, `freemapper_sources::pages::fetch_pages`, reads a list. Each page starts at the
  number of objects the pages before gave, not at a multiple of the page size.
- The list is whole when it holds as many objects as the service names (`numberMatched`,
  `totalFeatures`). Without a number it is whole when a page is short and does not say that more
  follow (`exceededTransferLimit`).
- It is an error, naming the service, when the service names more than it sends, sends a page a
  second time, says that more follow and sends none, or sends more pages than the reader allows.
- Denmark, Flanders, Brussels, Wallonia and Czechia read through this loop.
- Berlin follows the links of the service as before and compares at their end: fewer features
  than the number named is an error; without a number, a full last page without a link is one.
- The ALKIS WFS reader (`wfs.rs`) keeps its own loop, because it counts rows the service repeats
  on one page (Saarland). It now moves on by the features a page gave. Where the service names
  no number of matches it reads on to an empty page, and features that come a second time are an
  error then: the list cannot be told from a cut one.
- A list asked for in one request with a cap and no paging (Vienna with `maxFeatures`, the tile
  index of the point clouds of Flanders with `count`) is an error when the answer is as long as
  the cap (`whole_below_cap`).

## Consequences

- A fetch that stored a cut list before now ends with an error. The stored data of an earlier
  run stay, as with every failed fetch.
- A service without a number of matches costs one more request per list.
- A WFS that names no number and ignores `STARTINDEX` cannot be read any more, also where its one
  answer was the whole list. No built-in service is like that today; an adapter of a person's
  own folder with such a service gets the error.
- The other paging loops (France, Poland, the OGC API reader, the permit sources) keep their own
  checks for now.

Source: review of 2026-12-30 (Germany finding 1, format readers finding 1, other countries
finding 4), the live check above.
