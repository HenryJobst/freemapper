#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Adds the outline of Wallonia to `belgium.geojson`.

The file holds the outline of the country and those of Flanders and Brussels (OpenStreetMap,
ODbL). The country outline of OpenStreetMap holds the territorial sea, which the outlines of the
regions do not, so "the rest of the country" is not Wallonia: it is Wallonia, the sea off the
Flemish coast and slivers of a few metres where the outlines were simplified differently.
Wallonia is the parts of that rest of at least 1 km² that lie south of 50.9° N: the main part
and the exclave Comines-Warneton. The sea lies north of 51°, Wallonia ends at 50.82°.

    uv run --with shapely --with pyproj make_wallonia.py belgium.geojson
"""

import json
import sys

import shapely
from pyproj import Transformer
from shapely.geometry import mapping, shape

MIN_KM2 = 1.0
NORTH_END = 50.9


def main(path):
    with open(path, encoding="utf-8") as file:
        text = file.read()
    features = json.loads(text)["features"]
    outline = {f["properties"]["id"]: shape(f["geometry"]) for f in features}
    if "wallonia" in outline:
        sys.exit("the file has the outline of Wallonia already")
    rest = outline["belgium"].difference(outline["flanders"]).difference(outline["brussels"])
    metres = Transformer.from_crs(4326, 3035, always_xy=True)
    kept = [
        part
        for part in rest.geoms
        if shapely.transform(part, metres.transform, interleaved=False).area >= MIN_KM2 * 1e6
        and part.representative_point().y < NORTH_END
    ]
    wallonia = shapely.set_precision(shapely.MultiPolygon(kept), 1e-5)
    if wallonia.geom_type == "Polygon":
        wallonia = shapely.MultiPolygon([wallonia])
    feature = {
        "type": "Feature",
        "properties": {"id": "wallonia", "name": "Wallonia"},
        "geometry": mapping(wallonia),
    }
    # The other features stay byte for byte.
    assert text.endswith("]}")
    added = json.dumps(feature, separators=(",", ":"), ensure_ascii=False)
    with open(path, "w", encoding="utf-8") as file:
        file.write(f"{text[:-2]},{added}]}}")
    print(f"{len(kept)} parts, {sum(len(p.exterior.coords) for p in kept)} points")


if __name__ == "__main__":
    main(*sys.argv[1:])
