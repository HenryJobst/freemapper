# Italy: reference of the services

## Emilia-Romagna

Probed on 2026-12-26 with anonymous requests. The adapter `emiliaromagna` is built on these sources (ADR 0289).

| Product | Service | Notes |
|---|---|---|
| Terrain 0.5 m | WCS 1.0.0 `https://servizigis.regione.emilia-romagna.it/wcs/<name>`: `dtm_comune_bo_2023`, `dtm_comune_mo_2024`, `dtmrer2025_26`, `dtmrer2023_24`, `dtmrer2022`, coverage `1` | CC BY 4.0; native EPSG:7791, answers EPSG:25832; Float32 GeoTIFF, 128 px tiles; no NoData tag: empty tiles are left out, empty cells are 0; a box off the coverage is HTTP 404 |
| Terrain 5 m | WCS `…/wcs/dtm5x5`, coverage `DTM5X5_RDN32_RMD` | edition 2025, CC BY 4.0, the whole region |
| Surface model | none found | the catalogue lists a DSM without a service |
| Orthophoto | WMS 1.3.0 `…/wms/<name>`: `comune_bo_2023_rgb`, `comune_mo_2024_rgb`, `rer2025_26_rgb`, `rer2023_24_rgb`, `rer2022_rgb` | transparent off the flight; each CC BY 4.0 on its catalogue page (2022: `immagini/layer-10`, 2023/24: `layer-14`, 2025/26: `copy_of_layer-8`, Bologna and Modena) |
| AGEA orthophotos | `…/wms/agea2023_rgb` | **not used**: “utilizzo ristretto dei dati” |
| Land use | ArcGIS REST `…/geoags/rest/services/portale/uso_del_suolo/MapServer/8/query` | **not used** (ADR 0289): roads and railways are one multipolygon each over the whole region; the WFS answers GML only and its `bbox` finds nothing |
| Buildings, land use, paths | OpenStreetMap, Geofabrik `europe/italy/nord-est` (629 MB) | the DBTR is CC BY 4.0 but only handed out as booked extracts |

The server closes connections of a client that sends many requests at once, for a while.

The outline of the region is OpenStreetMap relation 42611, simplified, with a strip of sea off the coast added.
