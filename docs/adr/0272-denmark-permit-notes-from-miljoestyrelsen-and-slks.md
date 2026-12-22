# ADR 0272: Denmark, permit notes from the Miljøstyrelsen and the Slots- og Kulturstyrelsen

Status: Accepted, 2026-12-22. Source: [docs/regions/denmark-reference.md](../regions/denmark-reference.md), checked
against the live services on 2026-12-22. Stage 4 of [the plan](../superpowers/plans/2026-12-22-denmark.md); the
model is [ADR 0268](0268-netherlands-permit-notes-from-pdok.md).

## Context

`freemapper permits` refused an area in Denmark, because the adapter named no source. Two open GeoServers answer
GeoJSON without a key:

- `arealeditering-dist-geo.miljoeportal.dk/geoserver/wfs` holds the Natura 2000 habitat areas (`dai:habitat_omr`) and
  bird protection areas (`dai:fugle_bes_omr`) of the Miljøstyrelsen, with the name (`Objektnavn`).
- `www.kulturarv.dk/ffgeoserver/public/wfs` holds the protected ancient monuments of Fund og Fortidsminder as areas,
  points and lines (`fundogfortidsminder_areal_fredet`, `_punkt_fredet`, `_linje_fredet`), with a page of the
  publisher (`url`).

The other WFS of the agency (`kulturarv.slks.dk/api/ows/ff/wfs`) answers GML 3.2 only. The municipalities have no
open source today: `api.dataforsyningen.dk/kommuner` answers `401` and the DAGI service of Datafordeler answered
`503`. The conservation orders (fredninger) and the listed buildings are not found.

## Decision

- Two permit sources: `mst-natura2000` (layers `habitat`, `birds`, section protected objects, kind
  `Natura2000Dk`) and `slks-fortidsminder` (layers `areas`, `points`, `lines`, section monuments, kind
  `Fredet fortidsminde`).
- A box is asked in WGS 84 as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326` with `srsName=EPSG:4326`; the shapes
  come back longitude first. One request reads a layer, at most 10 000 features.
- The adapter names both hosts (`arealeditering-dist-geo.miljoeportal.dk`, `www.kulturarv.dk`). The requests do not
  go through the keyed fetcher, so the Datafordeler key never reaches them.
- The hints (21 languages): Natura 2000 (the municipality or the manager, often the Naturstyrelsen, is asked first),
  ancient monuments (Museum Act, the Slots- og Kulturstyrelsen), forest (many owners, the Forest Act, the owner
  must agree to an organised event). The hints name the laws without paragraph numbers, because the wording of
  the sections is not checked against the current texts.
- Credit lines: “Kilde: Miljøstyrelsen, Natura 2000 (CC0 1.0)” as the catalogue of the Miljøportal lists the licence,
  and “Kilde: Slots- og Kulturstyrelsen, Fund og Fortidsminder”; the licence of the monuments is not confirmed.

## Consequences

- `permits` works in Denmark with protected areas and monuments; the notes name no municipality and no road class.
- A source that is down leaves its section out of the notes and says so, as in other regions.
- The listed buildings, the protection lines around monuments, the conservation orders and the municipalities are
  gaps that the notes name. The point cloud service (stage 3) is unrelated and still waits for Datafordeler.
