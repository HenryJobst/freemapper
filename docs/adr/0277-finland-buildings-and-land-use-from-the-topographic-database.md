# ADR 0277: Finland, buildings and land use from the topographic database

Status: Accepted, 2026-12-23. Source: [docs/regions/finland-reference.md](../regions/finland-reference.md), checked
against the live service on 2026-12-23. Stage 2 of [the plan](../superpowers/plans/2026-12-22-finland.md); builds on
[ADR 0276](0276-finland-rasters-from-the-national-land-survey.md).

## Context

Stage 1 took the buildings and the land use of Finland from the OpenStreetMap extract. The National Land Survey
publishes the topographic database (Maastotietokanta) as an OGC API Features with 128 collections, behind the same
API key as the rasters. Denmark (ADR 0271) reads its cadastre the same way through the `AlkisSource` of the engine.

## Decision

- `FiCadastre` in `crates/adapters/fi/src/maastotiedot.rs` implements `AlkisSource` and reads from
  `/maastotiedot/features/v1/collections/<name>/items` with `f=json`, the box of the map, and EPSG:3067 for the
  box and the answer (the same projection as the UTM 35N of the map). The service refuses `Accept: application/geo+json`
  with 406, so the format comes from the query. Every request goes through the host policy and the `KeyedFetcher`.
- Buildings: the collection `rakennus`. The database tells the use of a building only as a code, so each building
  is "Sonstiges Gebäude", as in Denmark.
- Land use: twelve collections, each with the words the engine knows: `suo`, `soistuma` (Sumpf), `jarvi` (Stehendes
  Gewässer), `virtavesialue` (Fließgewässer), `kallioalue`, `kivikko`, `hietikko` (Unland), `maatalousmaa`
  (Landwirtschaft), `niitty` (Landwirtschaft, Grünland), `hautausmaa` (Friedhof), `urheilujavirkistysalue` and `puisto`
  (Sport-, Freizeit- und Erholungsfläche). The database has no collection for forest, so the wood stays with
  OpenStreetMap.
- The service lists a collection page by page (`limit=1000`) and answers with a `next` link that repeats the whole
  address, key included. The key fetcher scrubs the key from answers, so following the link as it stands would send a
  wrong key. The reader takes only the `next=` token from the link and builds the address itself. A page without a
  token, or an empty page, ends the list; 100 pages are the limit.
- The adapter answers `buildings_fall_back_to_osm`: a service that is down, or a key it refuses, gives a map with the
  buildings of OpenStreetMap and a `warning:` line, as in Denmark. `buildings_from_osm` is no longer true.
- The credit line counts the day of the cadastre fetch too.
- Paths stay with OpenStreetMap; the road collection `tieviiva` is not read (it carries classes and surfaces that the
  engine does not read yet).

## Consequences

- A map in Finland has the buildings of the survey, which are more complete and better placed than the ones of
  OpenStreetMap, and fields, bogs, water and rock as areas.
- Without a key the building request fails with the message that names `FREEMAPPER_FI_TOKEN`, and the run falls back
  to OpenStreetMap for the buildings.
- The classes of `kohdeluokka` are not read. A later stage can split `rakennus` by use, and `kallioalue` by kind.
