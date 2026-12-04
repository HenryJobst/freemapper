# 0236. France: point clouds converted into the zone of the map

Date: 2026-12-04
Status: Accepted, extends ADR 0235

## Context

IGN publishes the classified LiDAR HD point clouds as COPC tiles of 1 km² in Lambert-93, without a key (174 MB for a
measured tile; the point counts of its neighbours suggest up to 300 MB). The engine reads only clouds in the CRS of
the map, and maps of France lie in UTM 30, 31 or 32. The point cloud interface named one CRS per region.

## Decision

- Download whole tiles and convert each once into the zone of the map, as for Switzerland (ADR 0213). Partial COPC
  reads would load less but need a reader of their own and range requests in the fetcher.
- `RegionAdapter::point_cloud_in(crs)` gives the backend for a map; by default the one backend if its CRS fits.
  France has one backend and one cache folder per zone.
- The tiles come from the index `IGNF_LIDAR-HD_METADONNEE:metadata`, the newest edition of each. Heights stay.
- Classes 64 (permanent objects), 66 (virtual points) and 67 (other built things) are left out.

## Consequences

A forest map of 4 km² downloads about 1 GB, more when it straddles tile edges. A map that moves to another zone
converts its tiles again from a new download.
