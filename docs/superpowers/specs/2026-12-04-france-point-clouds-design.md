# France: point clouds of LiDAR HD (design)

Issue #462. Intent: forest maps in France get vegetation candidates like those of the other countries.

## Approaches
1. Download whole 1 km COPC tiles, convert once to the UTM zone of the map, cache (as Switzerland). Proven; large
   downloads.
2. Read only the area through COPC range requests. Smaller downloads; new reader and range support in the fetcher.

Chosen: 1 (recommended to the user, who did not answer in time).

## Design
- Index: WFS `IGNF_LIDAR-HD_METADONNEE:metadata` on `data.geopf.fr`; `url_npl`, `coordonnees_nw` (km, north-west
  corner in EPSG:2154), `date_debut_acquisition`, `date_edition`. Newest edition per tile.
- Conversion: Lambert-93 to UTM 30, 31 or 32; heights unchanged (IGN69/IGN78C, as the terrain model). LAS 1.4,
  point format 6, LAZ. Classes 64, 66 and 67 left out.
- `RegionAdapter::point_cloud_in(crs)`: the default is `point_cloud()` filtered by its EPSG code; France has one
  backend per zone, with its own cache folder per zone.
- A tile that fails is left out with a warning; offline uses the cached tiles under the area.
- Also: the credit names ASP besides IGN when parcels of the RPG were read.

## Non-goals
Partial COPC reads, permit notes, example maps.
