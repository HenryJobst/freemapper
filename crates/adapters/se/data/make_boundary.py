#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Makes `manifests/sweden/boundary.geojson` from Natural Earth 1:10m (public domain).

The coast of that data set is too coarse to tell a quay or an island from the water, so the boundary
is Sweden with 30 km around it, less the land of every other country and 2 km of water off it: the
land borders stay those of Natural Earth. Run it with the file `ne_10m_admin_0_countries.geojson` (tag v5.1.2 of
nvkelso/natural-earth-vector):

    uv run --with shapely --with pyproj make_boundary.py <countries.geojson> <boundary.geojson>
"""

import json
import sys

import shapely
from pyproj import Transformer
from shapely.geometry import box, mapping, shape
from shapely.ops import unary_union

SEA_M = 30_000
WINDOW = box(5, 53, 33, 72)
# The coast of the neighbours is as coarse: their quays must not count as Swedish sea.
OFF_NEIGHBOUR_M = 2_000


def project(geometry, transformer):
    return shapely.transform(geometry, transformer.transform, interleaved=False)


def main(source, target):
    with open(source, encoding="utf-8") as file:
        countries = json.load(file)["features"]
    metres = Transformer.from_crs(4326, 3006, always_xy=True)
    degrees = Transformer.from_crs(3006, 4326, always_xy=True)
    sweden, others = None, []
    for country in countries:
        geometry = shape(country["geometry"])
        if country["properties"]["ADM0_A3"] == "SWE":
            sweden = project(geometry, metres)
        # Only what can reach the sea belt: projecting the whole world to a Swedish grid fails.
        elif geometry.intersects(WINDOW):
            others.append(project(geometry.intersection(WINDOW), metres))
    outline = sweden.buffer(SEA_M).difference(unary_union(others).buffer(OFF_NEIGHBOUR_M)).union(sweden)
    outline = project(outline.simplify(50), degrees)
    geometry = json.loads(json.dumps(mapping(outline)), parse_float=lambda t: round(float(t), 4))
    feature = {"type": "Feature", "properties": {"id": "sweden", "name": "Sweden"}, "geometry": geometry}
    with open(target, "w", encoding="utf-8") as file:
        json.dump(feature, file, separators=(",", ":"))
        file.write("\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
