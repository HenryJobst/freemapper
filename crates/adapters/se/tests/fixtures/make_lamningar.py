# SPDX-License-Identifier: AGPL-3.0-or-later
"""Writes lamningar.gpkg: a synthetic GeoPackage shaped like the Riksantikvarieämbetet file of
cultural remains (tables `lamning`, `point`, `linestring`, `polygon`; a column `lamning_uuid` ties a
geometry to its remain; EPSG:3006). No real data: the names, the numbers and the squares are made up.
Run with `python3 -I`."""
import sqlite3
import struct
import sys

out = sys.argv[1]


def header():
    return b"GP\x00\x01" + struct.pack("<i", 3006)


def point(x, y):
    return header() + b"\x01" + struct.pack("<Idd", 1, x, y)


def line(coords):
    wkb = b"\x01" + struct.pack("<II", 2, len(coords))
    for x, y in coords:
        wkb += struct.pack("<dd", x, y)
    return header() + wkb


def polygon(x0, y0, x1, y1):
    ring = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]
    wkb = b"\x01" + struct.pack("<III", 3, 1, len(ring))
    for x, y in ring:
        wkb += struct.pack("<dd", x, y)
    return header() + wkb


# uuid, type, assessment, registration status
remains = [
    ("a0000001-0000-4000-8000-000000000000", "Gravfält", "Fornlämning", "Bekräftad i fält"),
    ("a0000002-0000-4000-8000-000000000000", "Röse", "Fornlämning", "Bekräftad i fält"),
    ("a0000003-0000-4000-8000-000000000000", "Stensättning", "Möjlig fornlämning", "Bekräftad i fält"),
    ("a0000004-0000-4000-8000-000000000000", "Kvarn", "Övrig kulturhistorisk lämning", "Bekräftad i fält"),
    ("a0000005-0000-4000-8000-000000000000", "Fornlämningsliknande bildning", "Ej kulturhistorisk lämning", "Bekräftad i fält"),
    ("a0000006-0000-4000-8000-000000000000", "Stensättning", "Ingen antikvarisk bedömning", "Bekräftad i fält"),
    ("a0000007-0000-4000-8000-000000000000", "Röse", "Fornlämning", "Utgår på grund av felregistrering"),
    ("a0000008-0000-4000-8000-000000000000", "Röse", "Fornlämning", "Bekräftad i fält"),
    ("a0000009-0000-4000-8000-000000000000", "Hålväg", "Fornlämning", "Bekräftad i fält"),
    ("a000000a-0000-4000-8000-000000000000", "Åker", "Fornlämning", "Bekräftad i fält"),
]
points = [
    ("a0000002-0000-4000-8000-000000000000", point(385100, 6177600)),
    ("a0000003-0000-4000-8000-000000000000", point(385150, 6177650)),
    ("a0000006-0000-4000-8000-000000000000", point(385110, 6177610)),
    ("a0000007-0000-4000-8000-000000000000", point(385120, 6177620)),
    ("a0000008-0000-4000-8000-000000000000", point(400000, 6190000)),
    # A cairn of two parts: one on the map, one far away.
    ("a0000004-0000-4000-8000-000000000000", point(385130, 6177630)),
    ("a0000004-0000-4000-8000-000000000000", point(399000, 6189000)),
]
lines = [
    ("a0000005-0000-4000-8000-000000000000", line([(385050, 6177550), (385060, 6177560)])),
    # A line only: the grave field has a polygon too, which wins over the line.
    ("a0000001-0000-4000-8000-000000000000", line([(385000, 6177500), (385010, 6177510)])),
    # A remain of a line only, and one of polygons only.
    ("a0000009-0000-4000-8000-000000000000", line([(385020, 6177520), (385030, 6177530)])),
]
polygons = [
    ("a0000001-0000-4000-8000-000000000000", polygon(385200, 6177700, 385240, 6177730)),
    ("a0000001-0000-4000-8000-000000000000", polygon(385300, 6177800, 385310, 6177810)),
    ("a000000a-0000-4000-8000-000000000000", polygon(385340, 6177840, 385360, 6177860)),
]

db = sqlite3.connect(out)
db.execute("PRAGMA application_id = 1196444487")
db.execute(
    "CREATE TABLE lamning (fid INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, uuid TEXT, "
    "lamningsnummer TEXT, raa_nummer TEXT, lamningstyp TEXT, url TEXT, beskrivning TEXT, "
    "antikvariskbedomning TEXT, aktualitetstatus TEXT, kommun TEXT)"
)
db.executemany(
    "INSERT INTO lamning (uuid, lamningsnummer, raa_nummer, lamningstyp, url, beskrivning, "
    "antikvariskbedomning, aktualitetstatus, kommun) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    [
        (u, f"L0000:{i}", f"Test {i}:1", t, f"https://pub.raa.se/visa/objekt/lamning/{u}",
         "Invented description.", a, s, "Teststad")
        for i, (u, t, a, s) in enumerate(remains, 1)
    ],
)
for table, kind, rows in (
    ("point", "POINT", points),
    ("linestring", "LINESTRING", lines),
    ("polygon", "POLYGON", polygons),
):
    db.execute(
        f"CREATE TABLE {table} (fid INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, "
        "geometri BLOB NOT NULL, lamning_uuid TEXT, geometrinummer TEXT)"
    )
    db.executemany(
        f"INSERT INTO {table} (geometri, lamning_uuid, geometrinummer) VALUES (?, ?, ?)",
        [(geom, u, str(i)) for i, (u, geom) in enumerate(rows, 1)],
    )
db.commit()
db.execute("VACUUM")
db.close()
