# SPDX-License-Identifier: AGPL-3.0-or-later
"""Writes lamningar-cells.txt: for each municipality file of the Riksantikvarieämbetet's remains
(https://pub.raa.se/nedladdning/datauttag/lamningar_v1/kommun/), the 5 km cells of EPSG:3006 that
hold the box of at least one remain of the file. The permit notes of Sweden ask only the
municipalities whose cells meet the map box (ADR 0219); no border of a
municipality is needed.

Usage: python3 -I make_lamningar_cells.py <folder with the lämningar_kommun_*.gpkg files> <out>

A line is `<name>\t<e>:<n0>-<n1>,<n>;<e>:...`, with the cells in units of 5000 m (easting `e`,
northing runs `n0-n1` or a single `n`); `<name>` is the file name between `lämningar_kommun_` and
`.gpkg`, in lower case. The file name of the table says when it was made: see the date in the
first line of the output."""
import datetime
import glob
import os
import sqlite3
import sys
import urllib.parse

CELL = 5000.0
PREFIX = "lämningar_kommun_"


def cells_of(path):
    db = sqlite3.connect("file:" + urllib.parse.quote(os.path.abspath(path)) + "?mode=ro", uri=True)
    cells = set()
    for table in ("point", "linestring", "polygon"):
        for x0, x1, y0, y1 in db.execute(f"SELECT minx, maxx, miny, maxy FROM rtree_{table}_geometri"):
            for e in range(int(x0 // CELL), int(x1 // CELL) + 1):
                for n in range(int(y0 // CELL), int(y1 // CELL) + 1):
                    cells.add((e, n))
    db.close()
    return cells


def encode(cells):
    by_e = {}
    for e, n in cells:
        by_e.setdefault(e, []).append(n)
    parts = []
    for e in sorted(by_e):
        runs = []
        ns = sorted(by_e[e])
        start = prev = ns[0]
        for n in ns[1:] + [None]:
            if n is not None and n == prev + 1:
                prev = n
                continue
            runs.append(str(start) if start == prev else f"{start}-{prev}")
            if n is not None:
                start = prev = n
        parts.append(f"{e}:{','.join(runs)}")
    return ";".join(parts)


folder, out = sys.argv[1], sys.argv[2]
lines = [f"# made {datetime.date.today().isoformat()} by make_lamningar_cells.py; cells of 5000 m, EPSG:3006"]
for path in sorted(glob.glob(os.path.join(folder, "*.gpkg"))):
    # A file saved under its URL name (`l%c3%a4mningar_kommun_…`) is read as well.
    base = urllib.parse.unquote(os.path.basename(path))
    if not base.startswith(PREFIX):
        continue
    name = base[len(PREFIX):-len(".gpkg")].lower()
    cells = cells_of(path)
    if cells:
        lines.append(f"{name}\t{encode(cells)}")
with open(out, "w", encoding="utf-8") as f:
    f.write("\n".join(lines) + "\n")
print(len(lines) - 1, "municipalities")
