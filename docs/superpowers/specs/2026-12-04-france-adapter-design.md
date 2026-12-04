# France adapter, first stage: terrain, imagery, buildings and land use

Status: approach B approved, 2026-12-04. Probes of the services on the same day.

## Intent

A person can make a freemapper map of a place in France with the same result as for a German state: contours and
terrain templates, orthophoto, buildings and land use from the official data, paths from OpenStreetMap. France is
the next country of issue #227.

## Goals

- A built-in code adapter `france` in `crates/adapters/fr` (package `freemapper-adapters-fr`, depending only on
  `freemapper-adapter-api` and `freemapper-sources`), for metropolitan France and Corsica, with `Coverage::Full`.
- Schoolyard, sprint and forest maps run end to end without a key or an account.
- Tests run offline with synthetic fixtures; a live run is a separate manual step.

## Non-goals

- No overseas territories.
- No permit notes, point clouds, examples or manual chapter in this stage. They follow as later stages. The manual,
  README and AGENTS.md still get the new region in this stage.
- No French translation work (the `fr` catalogue exists).

## Anti-goals

- A map that silently has coarse terrain: every use of the fallback model is reported.
- A request that carries anything about the person. Only the fixed User-Agent.

## Approaches

- **A: terrain, surface model and orthophoto only**, buildings and land use from OSM. Smallest; the map would be
  weak next to the German ones although IGN publishes better data openly.
- **B (picked): A plus buildings and land use from BD TOPO.** One more module over one WFS; a usable map in one
  stage.
- **C: everything at once**, with permits and point clouds. Too large for one pull request and one review.

## Area and coordinates

- The map CRS is the program's UTM CRS (`Crs::for_position` of the area centre, ETRS89, EPSG:25830 to 25832). The
  pinned freemapper-core already has these zones.
- The services refuse EPSG:258xx, so requests name WGS 84 / UTM (EPSG:32630 to 32632) with the same coordinates.
  The two differ by less than a metre; the reference document states it.
- Boundary: the outline of metropolitan France and Corsica, simplified, embedded as GeoJSON, taken from BD TOPO
  administrative units. Overseas places are "outside the supported states".
- OSM: the 22 regional Geofabrik extracts of metropolitan France (35 MB Corsica to 535 MB Rhône-Alpes; the
  country file is not used). Their polygons are embedded; an area takes every extract it touches, as the multi
  extract adapters do today.

## Sources (all `data.geopf.fr`, no key)

| Product | Service and layer |
|---|---|
| Terrain model | WMS `wms-r`, `IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93`, BIL float32 |
| Surface model | the same with `..._MNS_...` |
| Fallbacks | `ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES` and `...HIGHRES.MNS` |
| Orthophoto | `ORTHOIMAGERY.ORTHOPHOTOS`, JPEG |
| Buildings, land use | WFS `wfs/ows`, `BDTOPO_V3:*` |
| Farmland, meadows | WFS `wfs/ows`, `RPG.LATEST:parcelles_graphiques` |

The host list of the adapter is `data.geopf.fr` and the OSM hosts.

## Rasters

- Terrain and surface model on the 1 m grid the engine works on, requested in pieces in the map CRS of at most
  4000 px per side. The orthophoto
  follows the resolution the other adapters with a WMS use.
- A BIL answer is raw little-endian float32 without a header; a wrong length is an error. At coasts the service
  blends its no data value of -9999 with real heights, so values below -20 are no data, and so is every pixel within
  two pixels of one. No land in metropolitan France lies that low.
- Where the LiDAR HD terrain model has no data, those pixels come from the general model, and the run warns once
  with the share of the area filled that way. The surface model is never filled: it is no data wherever either LiDAR
  HD model is, so the nDSM and the tree cover never mix two surveys.
- The provider info and `declared.revision` follow the pattern of the Czech adapter.

## Buildings and land use

- Buildings: `BDTOPO_V3:batiment`. Demolished or planned objects (`etat_de_l_objet`) are left out; light
  structures (`construction_legere`) are drawn as ordinary buildings, because the flag does not tell an open roof
  from a closed shed and a closed shed must not look passable.
- Land use and other areas: `zone_de_vegetation`, `surface_hydrographique`, `plan_d_eau`, `terrain_de_sport`,
  `cimetiere`. BD TOPO has no farmland or meadows; they come from the farm parcel register RPG (`cat_cult_p`: arable
  land, permanent grassland, permanent crops). Parks and lawns stay OSM candidates. Roads and paths stay with OSM. The mapping of the `nature` values onto the existing feature classes
  is written as a table in the reference document and tested row by row. Values without a row are left out.
- The service returns at most 5000 features per answer; the adapter pages with `STARTINDEX` until `numberMatched`
  is reached. Geometries arrive in the map CRS with a Z value, which is dropped.

## Attribution

IGN data are said to be under Licence Ouverte 2.0. Before any credit line is written, the licence and the wording
of the credit are read at the original source and recorded in `docs/regions/france-reference.md`. If the terms
differ in a way that restricts use or redistribution, the work stops and the owner decides.

## Testing

Unit tests for URL building, BIL decoding, the nodata and fallback rules, paging, the mapping table, the zone
choice and the boundary; one end-to-end test with synthetic tiles. Engine tests that count adapters and countries
are updated. A live run at Fontainebleau (zone 31), Brest (30) and Strasbourg (32) before the pull request.

## Decided by the builder (open to correction)

- Addresses are constants in the crate, as in the Czech, Swiss and Austrian adapters; no manifest.
- Names of the region: France / Frankreich / Francja / Francie / Francia.
- ADR 0235 (check the number again before the merge), both changelogs, `docs/regions/france-reference.md`, README
  rows, manual and AGENTS.md text, its own issue linked from #227.
