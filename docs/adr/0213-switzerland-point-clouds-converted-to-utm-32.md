# 0213. Switzerland: the point clouds, converted into UTM 32

Date: 2026-11-30
Status: Accepted, extends ADR 0208 and ADR 0105

## Context

The vegetation candidates of forest maps come from classified laser point clouds (ADR 0105): a backend puts the tiles of the
area into the cache and `derive` reads them there. swisstopo publishes swissSURFACE3D: 1 km tiles as LAS 1.2 in a zip of
about 140 MB each (138 MB in Bern, 148 MB in the Alps; 13 million returns, 372 MB unpacked), found through the STAC
collection `ch.swisstopo.swisssurface3d`, one flight per tile and several years, in LV95 (EPSG:2056). The classes of the
tiles measured: 1 unassigned (rare), 2 ground, 3 vegetation (all heights), 6 buildings; return numbers and numbers of returns
are there. The file has no coordinate system record.

The engine uses a point cloud only when its CRS is that of the map (`point_cloud_source`), and `derive` reads the header box
and the positions as they are. A tile in LV95 cannot be used as it comes: it is the first cloud of a country that does not
lie in UTM.

## Decision

- `cloud::SwisstopoClouds` converts each tile once, when it is fetched: the zip is downloaded (the catalogue's newest flight of
  each cell, as for the rasters), the `.las` is unpacked, and every return is written to a LAZ file in the cache
  (`swisstopo/pointcloud/<id>.laz`) with its position moved from LV95 into UTM 32 (`Lv95::to_project`: the inverse
  polynomials corrected to the forward formula, then the transverse Mercator of the core; good to about 0.3 m). Heights stay
  as they are: swissALTI3D, which the heights above ground are taken against, has the same system. Classes, echoes,
  times and the other attributes stay; the header box is that of the moved returns. The part files are gone afterwards.
- The backend says `epsg = 25832` and `grid_km = 1`, so the engine takes it for the maps of Switzerland, which all are in
  UTM 32. `left_out` is empty: class 3 is all vegetation, class 6 (buildings) and the like `derive` leaves out for every
  provider.
- The file is written compressed: `las::Writer::from_path` decides that by the extension, which a part file does not have,
  so the writer is made from the file and the point format says `is_compressed` (found by the test: the first version wrote
  372 MB tiles).
- Offline the converted tiles in the cache whose box meets the area are used. A tile that cannot be fetched or converted (a
  broken zip, none without a laser file, an address on a host the adapter does not ask) is left out with a warning, since the
  vegetation is only a candidate. The name of a tile from the catalogue is checked to be a file name before it is joined to a
  path.
- The estimate lists the tiles of 1 km under the area at 140 MB each, as downloads into the cache, and those already converted
  as cached.

## Consequences

- A forest map of 2 km² downloads about 280 MB and keeps about 160 MB (LAZ) in the cache; converting a tile takes about a
  minute. Later maps there read the cache.
- The converted tiles are in UTM 32, so a map made in another zone would not use them; no map of Switzerland is.
- The same conversion serves any later country whose clouds are in a national grid: only `Lv95::to_project` is Swiss.
