# Spain adapter, stage 2: the Canary Islands

Status: draft of 2026-12-07. The owner picked this stage ("Kanarische Inseln") over permit notes and the ATOM
bulk download. Probes of the services on the same day, with the fixed User-Agent and nothing about the person.

## Intent

A person can make a map on Tenerife, Gran Canaria or any other Canary Island, with the same products as on the
mainland: 5 m terrain, PNOA orthophoto, cadastre buildings, OSM paths and land use.

## Goals, non-goals, anti-goals

- Goal: the `spain` adapter covers the seven islands; maps are in ETRS89 / UTM 28N (EPSG:25828).
- Non-goal: Ceuta and Melilla (Africa, another stage if asked); REGCAN95 as a map CRS of its own.
- Anti-goal: a map shifted by a datum mistake. REGCAN95 (EPSG:4083) and ETRS89 / UTM 28N agree to well under 1 m;
  the Catastro's EPSG:32628 (WGS 84) agrees within about 1 m. The reference records both.

## Findings of the probes (2026-12-07)

| Product | Request | Result |
|---|---|---|
| Terrain | WCS `Elevacion4083_5`, `application/asc`, subsets in EPSG:4083 metres | 5 m, `cellsize`, float; no `NODATA_value` line, sea cells are `0.000` |
| Orthophoto | PNOA WMS, `crs=EPSG:25828` | real imagery, same as 4083 |
| Buildings | Catastro WFS, `srsname=EPSG::32628`, bbox urn 32628 | 276 buildings per 300 m tile in Santa Cruz; 25828 and 4083 answer "No records" |
| OSM | Geofabrik `africa/canary-islands` | 58 MB, its own polygon |

## Approaches

- **A (picked): one adapter, zone-aware.** `spain` picks coverage id, WCS CRS and cadastre CRS by the map zone;
  the outline and the extract list gain the islands. One adapter id, one name, as the person sees Spain.
- B: a second adapter `canarias`. Duplicates code and splits "Spain" in lists; rejected.
- C: request everything in EPSG:4326 and reproject. More code, coarser terrain; rejected.

## Design

- Core: `Crs::Utm28` (EPSG:25828), `for_position` west of -12° gives zone 28, OCAD grid code 63001, contract
  range 25828..=25834 (freemapper-core PR; freemapper pins the new tag).
- freemapper: `ocad_grid_code` gains `Utm28 => 63001`.
- `es/rasters.rs`: zone 28 uses `Elevacion4083_5` with subsets in the map's own metres (no conversion); the other
  zones stay on `Elevacion25830_5`. Pieces stay whole 5 m cells.
- `es/cadastre.rs`: zone 28 asks with `EPSG::32628` and reads the coordinates as 25828.
- Outline: `spain.geojson` gains the islands (from the Geofabrik polygon, simplified about 100 m); extracts gain
  `canary-islands` with path `africa/canary-islands`. The host stays `download.geofabrik.de`.
- Sea cells at 0 m stay heights (the coast is at 0 m); no special case.
- Docs: manual, README rows, AGENTS.md, reference, ADR, changelogs; the "Canary Islands are outside" lines go.
- Example: none required; a live check in Santa Cruz de Tenerife and Las Palmas.

## Testing

Zone choice (Tenerife, Las Palmas, El Hierro → 28; A Coruña stays 29), boundary contains the islands and still
excludes Morocco (Agadir) and Madeira, terrain URL in zone 28 (coverage, subsets unconverted), cadastre URL in zone
28 (32628), extract lookup for Tenerife, an end-to-end run in zone 28 with synthetic answers.
