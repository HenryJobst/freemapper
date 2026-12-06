# Spain adapter, first stage: terrain, imagery, buildings

Status: draft of 2026-12-07, written under the owner's standing instruction to work without follow-up questions.
Probes of the services on the same day (no personal data in any request).

## Intent

A person can make a freemapper map of a place in mainland Spain or the Balearic Islands: contours and terrain
templates, orthophoto, buildings from the cadastre, paths and land use from OpenStreetMap. Spain is the next country
of issue #227, after France. The same stage prepares the two example maps and the documentation.

## Goals

- A built-in code adapter `spain` in `crates/adapters/es` (package `freemapper-adapters-es`), built like
  `crates/adapters/fr`, depending only on `freemapper-adapter-api` and `freemapper-sources`.
- Schoolyard, sprint and forest maps run end to end without a key or an account.
- Tests run offline with synthetic fixtures; a live run at the end is a separate manual step.
- Two example maps (a sprint map in a city, a forest map) and the entries in README, manual, AGENTS.md, reference.

## Non-goals

- Canary Islands, Ceuta and Melilla (UTM 28 and Africa; the pinned `Crs` has zones 29 to 34 only).
- Portugal (see "Portugal" below), permit notes, point clouds, surface model / nDSM: later stages.
- The foral cadastres of Navarre and the Basque Country: no cadastre buildings there, OSM buildings instead.

## Anti-goals

- A map that silently has coarse terrain or silently misses buildings: both are said in a `warning:` line.
- Any request that carries something about the person.

## Findings of the probes (all 2026-12-07)

| Product | Service | Result |
|---|---|---|
| Terrain | WCS 2.0.1 `https://servicios.idee.es/wcs-inspire/mdt`, coverages `Elevacion<EPSG>_<m>` (EPSG 25830, 4258, 4326, 4083; steps 1000, 500, 200, 25, 5 m) | 5 m is the finest, from PNOA-LiDAR. Format `image/tiff` returns **int16 whole metres** (unusable for contours); `application/asc` returns **float ASCII** (`xllcorner`, `cellsize`, MIME `--wcs` wrapper). Only 25830 (and 4083, 4258, 4326) are coverages: zones 29 and 31 are requested in 25830 or 4258 and reprojected by us |
| Surface model | none found (`wcs-inspire/mds` resets the connection) | no nDSM in stage 1, as in countries without one |
| Orthophoto | WMS `https://www.ign.es/wms-inspire/pnoa-ma`, layer `OI.OrthoimageCoverage` | takes EPSG 25829, 25830, 25831, 32629 to 32631 |
| Buildings | Catastro INSPIRE WFS `https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx` | `version=2`, `typenames=bu:Building`, `srsname=EPSG::25830`, `bbox=…,urn:ogc:def:crs:EPSG::25830`. 300 m × 300 m in a city centre: 350 buildings, 0.8 MB. 1 km × 1 km: timeout; 2 km × 2 km: `Area of extension out of limits`. GML, ISO-8859-1 |
| Buildings, bulk | Catastro ATOM per province and municipality, `www.catastro.hacienda.gob.es/INSPIRE/Buildings/` | the host's certificate chain is incomplete (curl: unable to get local issuer certificate); would need a pinned intermediate as in ADR 0023 |
| OSM | Geofabrik, 17 regional extracts of Spain (`europe/spain/<id>`) | Andalucía … Valencia, Ceuta, Melilla; the country file is not used |

The cadastre WFS is the only cheap way to tile to a map area of up to 4 km × 4 km, but it needs about 180
requests of 300 m for the largest area. That is slow but bounded; the service is the only open one with positions.

## Portugal

Not in this stage. The probes found for Portugal: orthophoto 25 cm (DGT OGC API and WMS `ortos2018`), land cover
(COS 2018 to 2025), the cadastre of parcels (`cadastro`) and contour lines and spot heights as vectors, but **no
open terrain model service**: the 2 m and 0.5 m LiDAR models are downloads behind a DGT account and cover the
coast and a few municipalities only. A map without terrain is a preview like Thuringia. The module layout of
`es` keeps the Spanish cadastre and terrain code apart from the generic parts, so a later `pt` adapter can reuse
the orthophoto and extract code. Recorded in the reference, issue #227 gets a comment.

## Approaches

- **A: terrain and orthophoto only**, buildings and everything else from OSM. Smallest, fast, but Spanish OSM
  buildings are good only in cities.
- **B (picked): A plus the cadastre buildings through the WFS in 300 m tiles.** Same shape as France stage 1.
  One more module; a usable sprint map.
- **C: B plus the ATOM bulk files.** Faster for big areas, but needs a certificate pin and a municipality index.
  Recorded as a follow-up.

## Area and coordinates

- Map CRS: `Crs::for_position` of the area centre (25829 Galicia and west, 25830, 25831 east Catalonia and the
  Balearics). The WCS coverage is requested in EPSG:25830 for all zones through a lon/lat box and the result
  is resampled onto the 1 m grid by the shared code used for the other reprojecting adapters (to be named by the
  plan after reading `fr` and `at`); where that does not exist, the coverage `Elevacion4258_5` (lon/lat) is read
  and resampled with `Crs::forward`.
- Boundary: outline of mainland Spain and the Balearic Islands (simplified, embedded GeoJSON, from the
  Geofabrik region polygons of the 17 extracts minus Ceuta and Melilla, unioned). Everything else is "outside
  the supported states".
- OSM: the extracts are named by id, polygons embedded; an area takes every extract it touches.

## Terrain rules

- 5 m ASCII grids in pieces of at most 1000 × 1000 cells; the grid is interpolated to the engine's 1 m grid
  (bilinear) and **one warning** names the source resolution ("terrain model of 5 m: contours of 5 m and
  coarser only"). Default contour interval for the map kind stays; the warning is the honesty rule.
- No-data cells (`NODATA_value`) become NaN; an area with no value at all is an error naming Spain coverage.
- No surface model: no nDSM and no tree cover template. One warning only when a map kind uses it.

## Buildings

- WFS tiles of 300 m on the area box, GML parsed with the shared GML reader if it exists (check `at`/`fr`),
  otherwise a small reader of `gml:posList` for `bu-ext2d:Building` / `BuildingPart` footprints. Duplicates
  between tiles removed by `gml:id`. A tile that times out is retried once; a tile that still fails gives a
  `warning:` naming the share of missing tiles and the run goes on (OSM buildings stay as the fallback).
- Navarre and the Basque Country: the service answers an empty collection; the run says once that the area has
  no cadastre buildings and uses OSM.
- Requests at most 2 per second, fixed User-Agent.

## Attribution

IGN España data (PNOA, MDT) are published under CC BY 4.0 ("© Instituto Geográfico Nacional de España") and
the cadastre under CC BY 4.0 ("© Dirección General del Catastro"). **Before any credit line is written the
licence texts are read at the original pages and recorded in `docs/regions/spain-reference.md`**; if they
differ the work stops for the owner (same rule as France).

## Testing

TDD per module: URL building, ASCII-grid decoding (with the MIME wrapper, no-data, wrong rows), resampling
checks, tile planning (counts, no gaps), GML footprint parsing from a synthetic fixture, duplicate removal,
boundary and zone choice (Madrid 30, A Coruña 29, Barcelona 31, Palma 31; excluded: Las Palmas, Lisbon, Andorra,
Perpignan), policy of hosts, engine tests that count adapters and countries. One end-to-end test with
synthetic responses (`MapFetcher`). Live run at the end: Madrid (30), Lugo/A Coruña (29), Barcelona (31).

## Examples and documentation

Two examples in `examples/spain-*` rebuilt by the recipe of `examples/france-*`: a sprint map (Segovia old town,
zone 30, a compact city with cadastre buildings) and a forest map (a small area in the Sierra de Guadarrama).
The training map is the default product. Documentation: manual DE/EN, README
rows DE/EN, AGENTS.md, `docs/regions/spain-reference.md`, ADR, both changelogs, glossary terms.

## Decided by the builder (open to correction)

- Adapter id `spain`, names España / Spanien / Spain / Hiszpania / Španělsko / Espagne.
- Addresses are constants in the crate, no manifest, as in France.
- ADR number: next free one at the merge time.
- Portugal is a recorded follow-up, not part of this work.
