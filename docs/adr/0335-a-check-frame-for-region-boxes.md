# ADR 0335: A check frame for region boxes

Date: 2027-01-01

Status: Accepted

## Context

Every question about regions runs in EPSG:25833 (ETRS89 / UTM 33N): boundaries, region selection,
coverage and border checks. Outside Europe that grid cannot be used. New Zealand needs NZTM2000
(EPSG:2193, issue #637). Several places converted to and from EPSG:25833 by name, so a box in
another grid would have given wrong coordinates without an error.

## Decision

A check frame is the CRS in which these questions are computed. `Frame` names it, and a `RegionBox`
(ADR 0337) carries its frame. A region adapter names its frame with `RegionAdapter::frame`. The area
of a map, the fetch interface of the adapters (`FetchArea`), the WFS requests of the adapter API, the
area page and the download estimate take the CRS from the frame.

There is one variant, `Frame::Utm33`. NZTM2000 comes as a second one, so that the compiler then lists
the places that decide by frame.

Code that is tied to German and other European sources builds its boxes with `RegionBox::utm33`: tile
names, tree registers, point cloud tiles and the adapters of today.

## Consequences

No map changes. Adding the NZTM frame still needs a pass over what is not a region box: the clipping
of tree registers in numbers of UTM 33N, the embedded boundaries, which are projected to UTM 33N
(`boundary.rs`), the functions that take a point or a polygon without its frame (`contains_point_in`,
the `ground_*` functions), the fallbacks to `Crs::Utm33` for the CRS of a map, and the
warning that names a UTM zone. Only adapters of the frame of a box may then be asked.
