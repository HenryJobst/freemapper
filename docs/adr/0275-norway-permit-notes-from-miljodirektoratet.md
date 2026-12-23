# ADR 0275: Norway, permit notes from the Miljødirektoratet

Status: Accepted, 2026-12-22. Source: [docs/regions/norway-reference.md](../regions/norway-reference.md), checked
against the live service and the Geonorge catalogue on 2026-12-22. Extends [ADR 0274](0274-norway-terrain-from-kartverket.md);
the model is [ADR 0273](0273-denmark-permit-notes-from-miljoestyrelsen-and-slks.md).

## Context

`freemapper permits` refused an area in Norway, because the adapter named no source. The candidates:

- The ArcGIS MapServer `vern` of the Miljødirektoratet (`kart.miljodirektoratet.no/arcgis/rest/services/vern`) holds the
  protected areas as polygons (layer 0, `naturvern_omrade`) with the name (`navn`), the form of protection
  (`verneformAggregert`), the managing authority and a fact sheet. It needs no key, answers GeoJSON (`f=geojson`) and
  takes a box in WGS 84. The catalogue record "Naturvernområder" gives the Norwegian licence for public data (NLOD 2.0)
  and asks to name the Miljødirektoratet.
- The WFS `wfs.kulturminner` of the Riksantikvaren (Askeladden) holds the monuments. The catalogue text says the data
  are protected by copyright and that the written permission of the agency is needed before they are passed on in a
  product, also without payment. The permit notes are passed on, so the data are not read.
- No source of the municipalities was read at first: `ws.geonorge.no/kommuneinfo` answers one point, not a map area. The addendum of 2026-12-23 adds them from the WFS of the administrative units.

## Decision

- One permit source: `md-naturvern` (layer `areas`, section protected objects, kind `ProtectedAreaNo`). The name of an
  area carries its form of protection where that form is a plain word (national park, nature reserve, landscape
  protection area, marine protected area).
- A box is asked as `geometry=minLon,minLat,maxLon,maxLat` with `inSR=4326`, `outSR=4326` and `f=geojson`; one request
  reads a layer (the service gives at most 2000 areas, far more than a map holds).
- The adapter names the host `kart.miljodirektoratet.no` (revision 2). The credit is “Kilde: Miljødirektoratet (NLOD 2.0)”.
- Monuments: no source with positions, so the notes always carry a hint on monuments, like the notes of Austria. It
  says how the Cultural Heritage Act (kulturminneloven) protects them: archaeological sites from before 1537 and Sámi
  sites older than 100 years by law, a safety zone of 5 m, and who gives the permission (the county municipality, the
  Sámi Parliament or the Riksantikvaren). It points to the public map Kulturminnesøk. Buildings are left out: they are
  protected by a declaration, not by their age.
- Hints in 21 languages: protected areas (the Nature Diversity Act, naturmangfoldloven; the Statsforvalteren manages most
  areas), monuments (above) and forest (many owners, Statskog for the state forest, the Outdoor Recreation Act,
  friluftsloven, an organised event needs the owner's agreement). The hints name the laws without paragraph numbers.

## Addendum 2026-12-23: counties and municipalities

The notes now name the county (fylke) and the municipality (kommune) of the map area, each with its number. The source is the WFS `https://wfs.geonorge.no/skwms1/wfs.administrative_enheter` of Kartverket (types `app:Fylke` and `app:Kommune`, CC BY 4.0, no key). It answers GML 3.2 only, so freemapper asks it by a box in EPSG:25833, where a WFS 2.0 box is easting first, reads the areas with the GML reader of `freemapper-sources` and turns them back into WGS 84. The point service `kommuneinfo` was not used: it gives the name for one point, but the notes need the share of the area that each unit covers, as in the other countries. The host `wfs.geonorge.no` is new in the hosts of the adapter. The number is shown as `kommunenr.` or `fylkesnr.`.

## Consequences

- `permits` works in Norway with the protected areas; the notes name no municipality and no road class.
- The monuments are a hint, not a finding. A map area never shows a monument in `permits.md`.
- Proposed protected areas (layer 4) and the Svalbard protections beyond the layer are not read. A later ADR can add
  the monuments if the Riksantikvaren confirms in writing that the notes may pass them on.
