# ADR 0279: Finland, permit notes from Syke and Museovirasto

Status: Accepted, 2026-12-23. Source: [docs/regions/finland-reference.md](../regions/finland-reference.md), checked
against the live services on 2026-12-23. Extends [ADR 0278](0278-finland-laser-point-clouds-by-map-sheet.md); the model
is [ADR 0273](0273-denmark-permit-notes-from-miljoestyrelsen-and-slks.md).

## Context

`freemapper permits` refused an area in Finland, because the adapter named no source. Two GeoServers answer without a
key, take a box in WGS 84 and give GeoJSON:

- The Finnish Environment Institute (Syke), `paikkatiedot.ymparisto.fi/geoserver/inspire_ps/wfs`: the Natura 2000 areas
  (`PS.ProtectedSitesSpecialAreaOfConservation`, `…SpecialProtectionArea`, `…ProposedSiteOfCommunityImportance`), the
  nature reserves on land of the State and on private land (`…ValtionOmistamaLuonnonsuojelualue`,
  `…YksityistenMaillaOlevaLuonnonsuojelualue`) and the wilderness areas (`…EramaaAlue`). The names are in `nimisuomi` (Natura)
  or `nimi` (reserves); `olotila` says whether a protection is in force.
- The Finnish Heritage Agency (Museovirasto), `geoserver.museovirasto.fi/geoserver/rajapinta_suojellut/wfs`: the ancient
  monuments (`muinaisjaannos_*`), the built cultural environments of national importance (`rky_*`), the World
  Heritage sites (`maailmanperinto_*`), the protected buildings (`suojellut_rakennukset_*`) and other cultural heritage
  (`muu_kulttuuriperintokohde_piste`). The Agency publishes its spatial data under CC BY 4.0 (checked on its page on the
  spatial data of the cultural environment). The capabilities of Syke say “free of charge” and name a licence without
  its wording; freemapper credits Syke as an open-data source under CC BY 4.0, which is the licence of its open data, and
  the wording is not confirmed by Syke.
- The topographic database of the NLS holds `kunta`, but every request to it needs the key. A map area never learns its
  municipality from it here; the key must not go to a source that is read for the notes.

## Decision

- Two permit sources, both for `Country::Fi`: `syke-suojelualueet` (layers `natura` and `reserves`, section protected
  objects, kinds `Natura2000Fi` and `ProtectedAreaFi`) and `mv-kulttuuriperinto` (ten layers, section monuments, kind
  as a `Monument` finding named after the layer: Muinaisjäännös, RKY, Maailmanperintökohde, Suojeltu rakennus, Muu
  kulttuuriperintökohde). A protection the register marks as ended (`olotila` other than `Voimassa`) is left out.
- A box is asked as `bbox=lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326` with `srsName=EPSG:4326` (the URN form takes the
  latitude first, the answer comes longitude first); one request reads one layer, at most 10 000 features.
- The adapter names the hosts `paikkatiedot.ymparisto.fi` and `geoserver.museovirasto.fi` (revision 2). The two sources
  use the plain fetcher of the engine, so the key of the NLS goes to neither host; the key is added only by the fetchers
  of the NLS services.
- Links to the register pages are kept only on the hosts of the publishers (`www.kyppi.fi`, `www.museovirasto.fi`,
  `www.rky.fi`); the service writes `http` for some and the sites answer `https`.
- Credit lines: “Lähde: Suomen ympäristökeskus (CC BY 4.0)” and “Lähde: Museovirasto (CC BY 4.0)”.
- Hints in 21 languages: protected areas (the Nature Conservation Act, luonnonsuojelulaki; the ELY Centre looks after
  nature conservation, Metsähallitus manages most areas of the State), monuments (the Antiquities Act,
  muinaismuistolaki: ancient monuments are protected by law, permission of the Museovirasto) and forest (many owners,
  Metsähallitus for the State forest; everyman's right, jokamiehenoikeus, but an organised event needs the owner's
  agreement). The monuments hint comes only where the data show a monument; the notes name no municipality.

## Consequences

- `permits` works in Finland with protected areas and protected heritage; the notes name no municipality and no
  road class.
- Not in the data: the buildings protected by a plan of the municipality, regional and local heritage, landscape
  protection, the owners of forest (Metsähallitus land and private) and the municipalities. The `gaps` of the two
  sources say so.
- The names come as the registers write them, in Finnish.
