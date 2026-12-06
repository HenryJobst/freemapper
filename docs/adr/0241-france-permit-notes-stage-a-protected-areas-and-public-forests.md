# 0241. France: permit notes, stage A: protected areas and public forests

Date: 2026-12-06
Status: Accepted, extends ADR 0175, ADR 0201 and ADR 0224

## Context

`freemapper permits` refused a map area in France ("not available for this region yet"). Like Austria, France has one
open service for the first questions the notes ask, which protected areas and which public forests lie in the map
area, and a law of its own, so the German national sources and the German authorities do not apply. The services were
probed by hand on 6 December 2026 without a login, over https. One host answers all of them: the WFS 2.0.0 of the
Géoplateforme of IGN, `https://data.geopf.fr/wfs/ows`, which the adapter already asks for the rasters, the buildings and
the point clouds, so no host is added.

## Decision

- **Two adapter sources**, in `crates/adapters/fr/src/permits.rs`, both code and not a declared table:
  - `inpn`: eleven layers of the INPN (Muséum national d'histoire naturelle), the namespaces `patrinat_*` of the
    Géoplateforme: national parks (`patrinat_pn2:pn`, the core zones and the areas of adhesion), national and regional
    nature reserves, Natura 2000 sites for habitats and for birds, biotope protection orders, biological reserves,
    regional nature parks, land of the Conservatoire du littoral and the ZNIEFF of type I and II.
  - `onf-forets-publiques`: `ONF.FORETS_PUBLIQUES:ONF_FORETS_PUBLIQUES`, the public forests the ONF manages. The flag
    `cdom_frt` is `OUI` for a forest of the State (`forêt domaniale`) and `NON` for the others (communal, departmental,
    of a public body): `StateForestFr` and `PublicForestFr`.
- **The request.** `BBOX=lon,lat,lon,lat,EPSG:4326` with `SRSNAME=EPSG:4326` and `outputFormat=application/json`. The
  short form of the CRS keeps longitude first in the box and in the answer; the URN form
  (`urn:ogc:def:crs:EPSG::4326`) is latitude first in both. The layers name their geometry field differently
  (`the_geom`, `geom`), so the plain `BBOX` parameter is used and not a CQL filter. A layer answers in 0.1 to 0.4 s and
  at most a few hundred kilobytes; the answer is read up to 50 MiB.
- **Thirteen `ProtectedObjectKind`s**, because the labels name the French terms in every language: `NationalParkFr`,
  `NationalNatureReserveFr`, `RegionalNatureReserveFr`, `Natura2000HabitatsFr`, `Natura2000BirdsFr`, `Znieff1Fr`,
  `Znieff2Fr`, `BiotopeOrderFr`, `RegionalNatureParkFr`, `CoastalConservatoryFr`, `BiologicalReserveFr`,
  `StateForestFr` and `PublicForestFr`. The forests are listed under the protected objects: the notes have no section
  of their own for public forests, and a forest under the forest regime is a legal status.
- **ZNIEFF and forests name no nature authority.** A ZNIEFF is an inventory without a legal protection, and a public
  forest is not a nature object; `needs_nature_authority` is false for the four kinds, so a ZNIEFF alone brings no hint
  on protected areas and the forests bring the hint on forest only.
- **The name** is the name of the site with the manager in brackets: the INPN `gest_site`, else its `operateur`
  (`Platières de Franchard (des) (ONF)`, `Massif de Fontainebleau (DREAL ILE-DE-FRANCE)`). The manager is the practical
  answer to "whom do I ask". What is stored: the shape, the name and the manager, not the ids, dates and acts.
- **Hints**, in all 21 languages (English, German and French by hand, the others drafted by machine and unreviewed, as
  agreed in ADR 0175). The engine picks the French hints by the country `fr` of the source.
  - `permits-hint-protected-areas-fr` when a protection of nature lies in the map area: the rules are those of the act
    that created the area (Code de l'environnement, art. L. 331-1 ff. national parks, L. 332-1 ff. nature reserves; the
    biotope protection orders are named without an article number, because none was verified), a sports or other event in or near a Natura 2000 site can need an assessment of its
    effects (art. L. 414-4), a ZNIEFF is an inventory, and whom to ask: the manager named in the notes or the DREAL.
  - `permits-hint-forest-fr` for a map with forest, with the argument `public=yes` when a public forest of the ONF lies
    on it: the ONF manages the forests of the State and the forests of communes and public bodies under the forest
    regime (Code forestier), ask its agency and, for a communal forest, the mairie; private forests are in no open
    data, so the hint says to ask their owners.
- **Fixtures.** `crates/adapters/fr/tests/fixtures/permits/` hold the real attributes of the answers of 6 December 2026
  for the forest of Fontainebleau and Annecy, with a rectangle in place of each shape.

## Not built, and why

- **Agencies of the ONF.** The layers of the territorial agencies (`ATE_FR`) are on `http://ws.carmencarto.fr` only,
  plain http and GML. freemapper never sends an unencrypted request, so the notes name the ONF but not the agency; the
  reference says so.
- **Private forest.** No open layer holds the owners.
- **Classified sites from the INPN** (`patrinat_sc:sc`): they come with the monuments and sites of stage B (ADR 0242),
  which also holds the inscribed sites the INPN has no layer for.

## Licence

The INPN data are under the Licence Ouverte 2.0 (Etalab) of the MNHN, the forests of the ONF under the Licence Ouverte
2.0. The credits are "© MNHN - INPN, via la Géoplateforme de l'IGN (Licence Ouverte 2.0)" and "© ONF, via la
Géoplateforme de l'IGN (Licence Ouverte 2.0)". The Géoplateforme names the general conditions of use of cartes.gouv.fr.
