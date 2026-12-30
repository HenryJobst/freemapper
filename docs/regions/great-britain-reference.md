# Great Britain source reference

The adapter covers England, Wales and Scotland, including their islands. It uses regional
Geofabrik OpenStreetMap extracts for buildings, paths and land use. The boundary comes from
the Natural Earth 1:10m map subunits, with the sea up to
30 km off the coast (`crates/adapters/gb/data/make_boundary.py`). Northern Ireland is outside the adapter; it has its own
[source reference](northern-ireland-reference.md).

## Terrain

The nation of the map centre is asked first, then every other nation the area touches, and OS
Terrain 50 fills what none of them has (ADR 0308).

| Coverage | Source | Native grid | Access |
|---|---|---|---|
| England | [Environment Agency LiDAR Composite DTM][england] | 1 m | WCS in EPSG:27700; asks for one window. The provider reports about 99% coverage. |
| Wales | [Welsh Government LiDAR DTM][wales] | 1 m | Float32 Cloud Optimized GeoTIFF in EPSG:27700; reads the affected blocks by HTTP range. |
| Scotland | [Scottish Public Sector LiDAR][scotland] | 0.5 m, phases 1 and 2 at 1 m | GeoTIFFs in EPSG:27700; reads the blocks of the available tiles of the Scottish Land LiDAR Programme (1 km, acquisition through 2027), then phases 6 to 3 and the Outer Hebrides (5 km), then phases 2 and 1 (10 km). ADR 0290. |
| Great Britain | [Ordnance Survey Terrain 50][terrain50] | 50 m | National ZIP, about 162 MB, cached on first use. Fills the parts of the map without LiDAR, or all of it. |

LiDAR products use the Open Government Licence with their respective attributions. The
adapter records the selected dataset in the project and attributes it on the map. Where the
LiDAR leaves cells open, OS Terrain 50 fills them, and a warning names the share with coarse heights. Resampling keeps the native cell size in the
map's ETRS89 / UTM zone. Terrain 50 produces 10 m contours by default and does not
generate detailed terrain candidates from its coarse grid. The horizontal transformation uses the [OSTN15 GeoTIFF][ostn15]
from PROJ-data (BSD-2-Clause). Elevations keep their source vertical datum.

Endpoint addresses and the host allowlist are in
[`sources.toml`](../../crates/adapters/gb/data/sources.toml). The nightly probe uses WCS
capabilities for England and headers for the two COG sources, the OS Terrain 50 download and
the OSTN15 grid. The probe checks representative Geofabrik downloads as well.

## Orthophotos

The [APGB agreement][apgb] supplies national photography to eligible public-sector users.
The open Environment Agency [vertical photography][ea-photo] is available for individual
projects at 10–50 cm in ECW format. There is no confirmed nationwide orthophoto suitable
for open redistribution through freemapper. The integration is complete with terrain and
OpenStreetMap. Maps and the six examples come without an orthophoto.

## Permit notes

`freemapper permits` uses the full-resolution [ONS local authority boundaries][councils] for
England, Wales and Scotland. It gives the local authorities, their ONS codes and their shares
of the map area. The notes show Welsh names where the ONS supplies them. The program requests
only the districts that intersect the map box, then computes the shares against the exact
map outline. A later offline run uses the stored boundaries. The [ONS digital boundary
licence and attribution][ons-licence] apply. The permit notes also use
the following official registers for Sites of Special Scientific Interest (SSSI), Scheduled
Monuments and Listed Buildings.

| Country | SSSI | Scheduled Monuments and Listed Buildings |
|---|---|---|
| England | [Natural England][england-sssi] | [Historic England][england-scheduled] |
| Wales | [Natural Resources Wales][wales-sssi] | [Cadw][wales-scheduled], [Listed Buildings][wales-listed] |
| Scotland | [NatureScot][scotland-sssi] | [Historic Environment Scotland][scotland-scheduled] |

The program requests the relevant national registers for the map box, including both countries
near a border. It reports SSSI names and overlap with the actual map outline. For Scheduled
Monuments it counts intersecting areas. For Listed Buildings it checks the location points
from each register. These points are representative positions and do not show the extent of
a listing. The notes give links to the published records, carry each publisher's credit and
store responses for offline use. The nightly probe checks ArcGIS layer metadata and the Welsh
WFS capabilities.

Other protected-area designations include Special Areas of Conservation, Special Protection
Areas and Ramsar sites. The [JNCC dataset catalogue][jncc] lists their boundary datasets.

## Examples

| Country | Sprint | Forest |
|---|---|---|
| England | [Oakham](../../examples/england-oakham-sprint/) | [Burley Wood](../../examples/england-burley-forest/) |
| Wales | [Cardiff](../../examples/wales-cardiff-sprint/) | [Fforest Fawr](../../examples/wales-fforest-fawr-forest/) |
| Scotland | [St Andrews](../../examples/scotland-st-andrews-sprint/) | [Dunino Den](../../examples/scotland-dunino-forest/) |

All six examples use their respective native LiDAR source. The OpenStreetMap extracts used
for the examples are dated 2026-12-01.

[england]: https://environment.data.gov.uk/dataset/13787b9a-26a4-4775-8523-806d13af58fc
[wales]: https://datamap.gov.wales/maps/lidar-viewer/
[scotland]: https://www.data.gov.uk/dataset/3b97cedc-bd0e-4602-bf6a-dadae3c5b54d/scottish-land-lidar-programme-dtm
[terrain50]: https://www.ordnancesurvey.co.uk/products/os-terrain-50
[ostn15]: https://github.com/OSGeo/PROJ-data/tree/master/uk_os
[apgb]: https://www.gov.uk/guidance/public-sector-contracts
[ea-photo]: https://dsp.environment.data.gov.uk/dataset/dae203a8-ba24-4c54-bab0-866b9faadb58
[councils]: https://www.arcgis.com/home/item.html?id=3030fda24bc34e3080d326db2942feaf
[ons-licence]: https://www.ons.gov.uk/methodology/geography/licences

[england-sssi]: https://www.data.gov.uk/dataset/5b632bd7-9838-4ef2-9101-ea9384421b0d/sites-of-special-scientific-interest-england3
[wales-sssi]: https://datamap.gov.wales/layers/inspire-nrw:NRW_SSSI
[scotland-sssi]: https://ckan.publishing.service.gov.uk/dataset/site-of-special-scientific-interest-scotland
[england-scheduled]: https://historicengland.org.uk/listing/the-list/data-downloads/
[wales-scheduled]: https://datamap.gov.wales/layers/inspire-wg:Cadw_SAM
[scotland-scheduled]: https://portal.historicenvironment.scot/apex/f?p=PORTAL:downloads::::
[wales-listed]: https://datamap.gov.wales/layers/inspire-wg:Cadw_ListedBuildings
[jncc]: https://jncc.defra.gov.uk/our-work/uk-protected-area-datasets-for-download/
