# ADR 0337: The region box has its own type

Date: 2027-01-01

Status: Accepted

## Context

A project has two boxes: one in EPSG:25833, which decides the regions, and one in the CRS of the map.
Both were `BoundingBox`, and only the parameter name said which was meant (GitLab issue 47). In zone 33
the two are equal, so a test there passes with the boxes swapped.

## Decision

`freemapper_adapter_api::geometry::RegionBox` holds a box in `REGION_CRS`. Every function that asks
about regions takes it. A box in the CRS of a map stays a `BoundingBox`. The numbers of a `RegionBox`
are read with `get`, and a box is declared as one with `in_region_crs`. Code that does arithmetic or a
request in EPSG:25833 calls `get` where it needs the numbers.

The issue also names a type `MapBox`. It is left out: with `RegionBox` alone neither box compiles in
the place of the other, and a second type would change the raster functions of nearly every adapter.

`EstimateArea::bbox_25833` is now `region_bbox`, as in `RasterArea` and `FetchArea`.

## Consequences

No map changes. The grid of the region boxes is named in one place, so a further grid can be added
there. A tile or another `BoundingBox` can still be passed as a map box. The record of a stored layer
holds the box of either kind, as before, and so stays a `BoundingBox`.
