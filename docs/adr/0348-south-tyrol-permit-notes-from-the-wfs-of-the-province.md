# ADR 0348: South Tyrol, permit notes from the WFS of the province

Status: Accepted, 2027-01-02. Extends [ADR 0338](0338-south-tyrol-from-the-wcs-and-wms-of-the-province.md); the model
is [ADR 0334](0334-trentino-permit-notes-from-the-data-of-the-province.md).

## Context

`freemapper permits` refused an area in South Tyrol. The Autonomous Province of Bozen publishes its protected areas,
cultural property, drinking water zones and municipalities as layers of one WFS, CC0 and without a key.

## Decision

- Four permit sources: `pab-natur`, `pab-wasser`, `pab-kulturgueter` and `pab-gemeinden`, tables of layers
  (ADR 0343). Cultural property has one record per parcel and is joined by register number or site name. A protected zone (`V`) with the number of a listed
  monument is the plot of that monument and is not counted again (on the first live run in Klausen, 51 of 105
  monuments were such plots).
- Listed are, besides what Trentino names, biotopes, natural monuments, landscape protection areas and zones,
  protected landscape elements and drinking water zones: when in doubt rather more. Left out are ensemble
  protection and areas of mere archaeological risk, which restrict building and not an event.
- Names are written in German and Italian.
- The sources name the country `it-bz` (`Country::ItBz`), as Northern Ireland names `gb-nir`: the hints cite the
  laws of the province (LP 6/2010, LP 21/1996), not those of Trentino.
- Natura 2000 and the parks use the kinds that exist; four kinds are new.
- One host more, `geoservices1.civis.bz.it`; the adapter's revision rises to 2.

## Consequences

- `permits` works in South Tyrol.
- Not in the data: owners of forest, habitats of protected species, line and point landscape elements.
