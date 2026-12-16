#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Makes `boundary.geojson` from the Natural Earth 1:10m map subunits (public domain).

The coast of that data set is too coarse to tell a quay or an island from the water, so the sea up
to 30 km off the coast belongs to the nearest of England, Wales and Scotland. No other land does,
nor 2 km of water off it, nor the boundary of Northern Ireland. Run it with `ne_10m_admin_0_map_subunits.geojson` (tag v5.1.2
of nvkelso/natural-earth-vector):

    uv run --with shapely --with pyproj make_boundary.py <subunits.geojson> \\
        ../../ni/data/boundary.geojson boundary.geojson
"""

import json
import sys

import shapely
from pyproj import Transformer
from shapely.geometry import box, mapping, shape
from shapely.ops import unary_union

COUNTRIES = ("Wales", "England", "Scotland")
SEA_M = (500, 1_000, 2_000, 4_000, 8_000, 16_000, 30_000)
# What can reach the sea belt: projecting the whole world to a European grid fails.
WINDOW = box(-16, 46, 9, 65)
# The coast of the neighbours is as coarse: their quays must not count as British sea.
OFF_NEIGHBOUR_M = 2_000


def project(geometry, transformer):
    return shapely.transform(geometry, transformer.transform, interleaved=False)


def main(source, northern_ireland, target):
    metres = Transformer.from_crs(4326, 3035, always_xy=True)
    degrees = Transformer.from_crs(3035, 4326, always_xy=True)
    with open(source, encoding="utf-8") as file:
        subunits = json.load(file)["features"]
    with open(northern_ireland, encoding="utf-8") as file:
        ni = json.load(file)
    land, others = {}, [shape(f["geometry"]) for f in ni.get("features", [ni])]
    for subunit in subunits:
        name = subunit["properties"]["GEOUNIT"]
        geometry = shape(subunit["geometry"])
        if name in COUNTRIES:
            land[name] = project(geometry, metres)
        elif geometry.intersects(WINDOW):
            others.append(geometry.intersection(WINDOW))
    others = project(unary_union(others), metres).buffer(OFF_NEIGHBOUR_M)
    grown = dict(land)
    for distance in SEA_M:
        for name in COUNTRIES:
            taken = unary_union([others] + [grown[n] for n in COUNTRIES if n != name])
            grown[name] = grown[name].union(land[name].buffer(distance).difference(taken))
    features = []
    for name in COUNTRIES:
        outline = project(grown[name].simplify(50), degrees)
        geometry = json.loads(json.dumps(mapping(outline)), parse_float=lambda t: round(float(t), 5))
        if geometry["type"] == "Polygon":
            geometry = {"type": "MultiPolygon", "coordinates": [geometry["coordinates"]]}
        features.append({"type": "Feature", "geometry": geometry, "properties": {"name": name}})
    with open(target, "w", encoding="utf-8") as file:
        json.dump({"type": "FeatureCollection", "features": features}, file, separators=(",", ":"))
        file.write("\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
