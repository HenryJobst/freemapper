# SPDX-License-Identifier: AGPL-3.0-or-later
"""Writes byggnad.gpkg: a synthetic GeoPackage shaped like the Lantmäteriet building file (table
`byggnad`, columns geometri, objektidentitet, objekttyp; multipolygons, big-endian geometry headers
without envelope, EPSG:3006). No real data: the buildings are made up. Run with `python3 -I`."""
import sqlite3
import struct
import sys


def multipolygon(x0, y0, x1, y1):
    ring = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]
    wkb = b"\x00" + struct.pack(">II", 6, 1)
    wkb += b"\x00" + struct.pack(">II", 3, 1) + struct.pack(">I", len(ring))
    for x, y in ring:
        wkb += struct.pack(">dd", x, y)
    return b"GP\x00\x00" + struct.pack(">i", 3006) + wkb


rows = [
    (multipolygon(385070, 6177600, 385090, 6177615), "id-house", "Bostad"),
    (multipolygon(385110, 6177600, 385130, 6177612), "id-shed", "Komplementbyggnad"),
    (multipolygon(400000, 6190000, 400010, 6190010), "id-far", "Bostad"),
]
db = sqlite3.connect(sys.argv[1])
db.execute("PRAGMA application_id = 1196444487")
db.execute(
    "CREATE TABLE byggnad (fid INTEGER PRIMARY KEY AUTOINCREMENT, geometri BLOB, "
    "objektidentitet TEXT, objekttyp TEXT)"
)
db.executemany(
    "INSERT INTO byggnad (geometri, objektidentitet, objekttyp) VALUES (?, ?, ?)", rows
)
db.commit()
db.execute("VACUUM")
db.close()
