# ADR 0285: Belgium, permit notes from the three regions

Status: Accepted, 2026-12-24. Source: [docs/regions/belgium-reference.md](../regions/belgium-reference.md), checked
against the live services on 2026-12-24. Extends [ADR 0284](0284-belgium-maps-across-regions.md); the model is
[ADR 0279](0279-finland-permit-notes-from-syke-and-museovirasto.md).

## Context

`freemapper permits` refused an area in Belgium, because the adapter named no source. Nature conservation, heritage
and the administrative units are matters of the three regions, and each runs services that need no key, take a box
in WGS 84 and answer GeoJSON:

- Flanders: the VRBG of Digitaal Vlaanderen (`geo.api.vlaanderen.be/VRBG/wfs`: `Refgem`, `Refprv`) and the Mercator
  public services (`www.mercator.vlaanderen.be/raadpleegdienstenmercatorpubliek/wfs`): `ps_hbtrl` and `ps_vglrl`
  (Natura 2000), `ps_uznres_anb` (nature reserves), `ps_ven`, `ps_nationaleparken`, `ps_ramsar`, and the protected
  heritage `ps_bes_monument`, `ps_bes_sd_gezicht`, `ps_bes_land`, `ps_bes_arch_site`. Licence: Gratis Open Data
  Licentie Vlaanderen.
- Brussels: the municipalities of UrbIS (`geoservices-vector.irisnet.be`, CC0), the Natura 2000 stations, nature
  reserves and the protection zones of the Sonian Forest of Bruxelles Environnement (`ows.environnement.brussels/green`,
  WFS 1.1, no conditions in the capabilities) and the protected heritage of urban.brussels (`gis.urban.brussels`,
  CC BY 4.0).
- Wallonia: the provinces and municipalities, the Natura 2000 sites, the nature reserves, natural parks and Ramsar
  sites and the classified heritage of the SPW (ArcGIS MapServers on `geoservices.wallonie.be`). The terms of the SPW
  web services (`LicServicesSPW.pdf`, not read in full) and of its nature data forbid passing the data on through a web
  service and allow static media such as a map or a PDF.
- No region has an open layer of the owners of private forest. Flanders (`am_patdat`) and Wallonia (`LIMITES_DNF`) hold
  the forest of public owners only.

## Decision

- Nine permit sources, all for `Country::Be`, three per region (units, nature, heritage), each applying only to a map
  area that touches its region (`applies_to`, by the region shares of the maps). A map in Flanders asks no service of
  Wallonia.
- New protected kinds `Natura2000Be` and `ProtectedAreaBe` (reserves, nature areas, national and natural parks, Ramsar
  sites, the protection zones of the Sonian Forest). Monuments keep the kind as the data write it (Flanders
  `type_naam`, Brussels `BESCHERMD_ALS_FR`) or the name of the layer (Wallonia). Units: municipality and province.
- The SPW layers 9 and 10 of Natura 2000 hold the same sites for two map scales; only layer 10 is read.
- The services are asked with the plain fetcher of the engine; the adapter names the hosts `www.mercator.vlaanderen.be`,
  `ows.environnement.brussels` and `gis.urban.brussels` besides its data hosts (revision 2).
- Links to the register pages are kept only on the hosts of the publishers (`inventaris.onroerenderfgoed.be`,
  `territoire.wallonie.be`).
- Credit lines per publisher, in Dutch for Flanders and in French for Brussels and Wallonia.
- Hints in 21 languages: protected areas (the three agencies ANB, DNF and Bruxelles Environnement and their laws),
  monuments (Onroerend Erfgoed, urban.brussels and AWaP) and forest (many owners; ANB, DNF and Bruxelles Environnement
  for public forest; an organised event needs the agreement of the owner).

## Consequences

- `permits` works in Belgium with municipalities, provinces, protected areas and protected heritage.
- The notes are a static document, which the terms of the SPW allow. The full text of the SPW conditions is not
  read; it is to be read before a release names Wallonia in the notes.
- Not in the data: the owners of forest, the heritage that is only in an inventory, the wetlands of great biological
  interest and the protected caves of Wallonia.
