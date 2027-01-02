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

## Trentino

Probed on 2027-01-01 with anonymous requests. The adapter `trentino` is built on these sources (ADR 0326).

| Product | Service | Notes |
|---|---|---|
| Terrain 0.5 m | `https://siatservices.provincia.tn.it/stemdata/2014_lidar_dtm_asc/<sheet>_DTM.asc` | CC BY 4.0; ESRI ASCII grid without a projection file (EPSG:25832), 1000 x 1000 cells, NoData -9999, 8 MB; HTTP 404 where no file is |
| Surface 0.5 m | `…/2014_lidar_dsmfirst_asc/<sheet>_DSMFirst.asc` | the same, first returns |
| Orthophoto 2015 | WMS `https://siat.provincia.tn.it/geoserver/wms`, layer `stem:ecw-rgb-2015` | CC BY 4.0; the TIFF files of `idt/raster/ortofoto_2015_pat_rgbi/` are 1 GB each |
| Point clouds | `…/2014_lidar_laz/<sheet>.laz` | LAZ 1.2, EPSG:25832, about 10 MB per file; classes 1, 2, 3, 6, 7, 9, 10; used for the vegetation (ADR 0327) |
| Buildings, land use, paths | OpenStreetMap, Geofabrik `europe/italy/nord-est` | the province has a building file of 2019 (CC BY 4.0) |

`<sheet>` is `5h`, then the easting of the south-west corner in hectometres (4 digits), then its northing in
hectometres (5 digits), ETRS89 / UTM 32N: `5h612550920` starts at 612500 E, 5092000 N.

The outline of the province is OpenStreetMap relation 45756, simplified.

### Permit notes

Probed on 2027-01-01 (ADR 0334). The zips are `https://siatservices.provincia.tn.it/idt/vector/p_TN_<id>.zip`,
CC BY 4.0, EPSG:25832.

| Content | Data set id | Notes |
|---|---|---|
| ZSC, ZPS (Natura 2000) | `c743e9d8-7055-417e-a47b-269460a83d74`, `39ca8500-d9d5-4a2f-b791-2f574372dea1` | `CODICE`, `DENOMINAZI` |
| Natural and national parks | `19f69f91-e5bc-435b-840f-9be5a859002d` | `nome` |
| Provincial nature reserves | `ef4cc49b-83e0-44e8-95f6-44c8ad3ff271` | `nome` |
| Plots of protected buildings | `dc61e7e4-54fe-432b-b3e2-a69e35bf61e0` | about 10,800 polygons; mapping not complete |
| Further direct constraints | `d07eb674-8444-4dac-b403-464fdac5249d` | Latin-1; `spec_disp` says whether a record protects |
| Municipalities | WFS `https://siat.provincia.tn.it/geoserver/wfs`, `stem:ammcom` | `descrizione` |

Local reserves (`riserve locali`) are published as points only and are not read.

## South Tyrol

Probed on 2027-01-01 with anonymous requests. The adapter `southtyrol` is built on these sources (ADR 0338).

| Product | Service | Notes |
|---|---|---|
| Terrain 0.5 m and 2.5 m | WCS 2.0.1 `https://geoservices9.civis.bz.it/geoserver/ows`, `p_bz-Elevation__DigitalTerrainModel-0.5m` and `-2.5m` | CC0; Float32 GeoTIFF with a transformation matrix, EPSG:25832, NoData -9999, grid at a quarter of a metre; HTTP 404 for a box off the coverage |
| Surface 0.5 m and 2.5 m | `p_bz-Elevation__DigitalElevationModel-0.5m` and `-2.5m` | the same |
| Orthophoto 2023 | WMS 1.3.0 `https://geoservices.buergernetz.bz.it/mapproxy/ows`, layer `p_bz-Orthoimagery:Aerial-2023-RGB` | CC BY 4.0; 2000 px at most; the layers `gvcc-…` cover one municipality each |
| Buildings, land use, paths | OpenStreetMap, Geofabrik `europe/italy/nord-est` | the province has a WFS with buildings (CC0), not used |

The outline of the province is OpenStreetMap relation 47046, simplified.

### Permit notes

Probed on 2027-01-02 (ADR 0348). One WFS 2.0.0, `https://geoservices1.civis.bz.it/geoserver/ows`, every data set
CC0 on `data.civis.bz.it`; GeoJSON with `srsName=EPSG:4326`, the box latitude first.

| Content | Layer (`p_bz-…`) | Notes |
|---|---|---|
| Natura 2000 | `TerritorialPlans:LandscapePlan-Natura2000` | `BEZEICHNUNG_D`/`_I`, `N2000_CODE` |
| Parks | `TerritorialPlans:LandscapePlan-NationalAndNaturalParks` | `NSO_DESC_DE`/`_IT` |
| Biotopes | `TerritorialPlans:LandscapePlan-Biotopes` | the same |
| Natural monuments | `TerritorialPlans:LandscapePlan-NaturalMonuments-Polygons` and `-Points` | the same |
| Landscape protection | `TerritorialPlans:LandscapePlan-ProtectedAreas` | only `BEZ_D` = Landschaftsschutzgebiet or Landschaftliche Bannzone; ensemble protection and the province's authorisation procedure are left out |
| Landscape elements | `TerritorialPlans:LandscapePlan-LandscapeProtectedElements-Polygons` | wetlands, chestnut groves, riparian woods, dry grassland and more; lines and points not read |
| Drinking water | `Hydrology:DrinkingWaterSafeZones` | `TYPE_DE` is the zone |
| Listed buildings | `CulturalHeritage:HistoricalMonuments` | one record per parcel, joined by `KULTIS_NR` |
| Archaeology | `CulturalHeritage:ArchaeologicalSites` | one record per parcel; `PRECAUTION` V (listed) and C (proven) are kept, R (risk, most records) is not. A `V` record with the number of a listed building is its plot and is not counted again |
| Municipalities | `AdministrativeUnits:Municipalities` | `NAME_DE`, `NAME_IT` |

