#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Builds the tile index of the Northern Irish LiDAR (ADR 0248, stage 2):

    python3 -I scripts/ni-lidar-index.py crates/adapters/ni/data/lidar-index.csv.gz

It reads the packages of OpenDataNI (River Basin LiDAR of OSNI 2004 to 2014, Belfast City 2006 and
Lough Neagh environs 2017 of DfI Rivers) through the CKAN API. Of each ZIP it reads only the end
(the central directory) and, for each ESRI ASCII grid of a DTM or DSM, the local header and the
first kilobytes of the packed data, all by range requests: never a whole ZIP. The grid header
gives the extent; the first heights tell metres from millimetres.

The index is a gzip'd CSV (written without a time stamp, so the same data give the same bytes):

    # comment lines: how and when it was built
    Z,<zip>,<year>,<scale>,<url>
    <zip>,<T|S>,<local header offset>,<packed bytes>,<unpacked bytes>,<method>,<crc32 hex>,<west>,<south>,<columns>,<rows>,<cell>,<name>

`T` is a terrain model, `S` a surface model, as the central directory of the ZIP lists them. Members of nested ZIPs (Downpatrick 2009, the point clouds) and grids
that are not ESRI ASCII are left out.
"""
import concurrent.futures
import datetime
import gzip
import io
import json
import re
import struct
import sys
import urllib.request
import zlib

UA = "freemapper (https://github.com/HenryJobst/freemapper)"
API = "https://admin.opendatani.gov.uk/api/3/action/package_show?id="
PACKAGES = [
    *(f"osni-open-data-river-basin-lidar-{y}-dtms-and-dsms" for y in (2004, 2007, 2008, 2009, 2010, 2012, 2013, 2014)),
    "lidar-belfast-city-2006",
    "lidar-lough-neagh-environs-2017",
]
# No ground of the province lies above 850 m: a grid whose heights pass this is in millimetres.
MILLIMETRES_ABOVE = 2000.0
HEAD_BYTES = 65536


def request(url, start=None, length=None, size=False):
    """The body of `url`, or `length` bytes from `start`; with `size`, the length of the file."""
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    if start is not None:
        req.add_header("Range", f"bytes={start}-{start + length - 1}")
    for attempt in range(4):
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                # Not one byte more than asked for: a server that ignores the range is refused.
                if start is not None and r.status != 206:
                    raise RuntimeError(f"{url}: no range answer ({r.status})")
                if size:
                    return int(r.headers["Content-Range"].rsplit("/", 1)[1])
                return r.read()
        except (OSError, RuntimeError):
            if attempt == 3:
                raise


def central_directory(url):
    """The members of the ZIP at `url`: name, method, packed and unpacked size, local header offset."""
    # The presigned R2 addresses allow no HEAD, and Azure answers no suffix range.
    size = request(url, 0, 1, size=True)
    tail_len = min(size, HEAD_BYTES + 22)
    tail = request(url, size - tail_len, tail_len)
    i = tail.rfind(b"PK\x05\x06")
    if i < 0:
        raise RuntimeError("no central directory: the ZIP on the server is cut off")
    count, cd_size, cd_offset = struct.unpack("<HII", tail[i + 10:i + 20])
    if count == 0xFFFF or cd_offset == 0xFFFFFFFF:
        j = tail.rfind(b"PK\x06\x06", 0, i)
        count, cd_size, cd_offset = struct.unpack("<QQQ", tail[j + 32:j + 56])
    start = size - tail_len
    if cd_offset >= start:
        cd = tail[cd_offset - start:cd_offset - start + cd_size]
    else:
        cd = request(url, cd_offset, cd_size)
    members, p = [], 0
    for _ in range(count):
        assert cd[p:p + 4] == b"PK\x01\x02"
        method = struct.unpack("<H", cd[p + 10:p + 12])[0]
        packed, unpacked = struct.unpack("<II", cd[p + 20:p + 28])
        name_len, extra_len, comment_len = struct.unpack("<HHH", cd[p + 28:p + 34])
        offset = struct.unpack("<I", cd[p + 42:p + 46])[0]
        name = cd[p + 46:p + 46 + name_len].decode("cp437")
        extra = cd[p + 46 + name_len:p + 46 + name_len + extra_len]
        q = 0
        while q + 4 <= len(extra):
            tag, length = struct.unpack("<HH", extra[q:q + 4])
            if tag == 1:
                values = list(struct.unpack("<" + "Q" * (length // 8), extra[q + 4:q + 4 + length // 8 * 8]))
                if unpacked == 0xFFFFFFFF:
                    unpacked = values.pop(0)
                if packed == 0xFFFFFFFF:
                    packed = values.pop(0)
                if offset == 0xFFFFFFFF:
                    offset = values.pop(0)
            q += 4 + length
        crc = struct.unpack("<I", cd[p + 16:p + 20])[0]
        members.append((name, method, packed, unpacked, offset, crc))
        p += 46 + name_len + extra_len + comment_len
    return members


def kind(name):
    folder, _, file = name.rpartition("/")
    for text in (folder.rsplit("/", 1)[-1], file):
        upper = text.upper()
        if "DSM" in upper or "DEM" in upper:
            return "S"
        if "DTM" in upper:
            return "T"
    return None


def resolved(url):
    """The address `url` redirects to (OpenDataNI hands out presigned R2 addresses valid for a
    week), so that the many ranges of one ZIP skip the redirect."""
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Range": "bytes=0-0"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return r.geturl()


def grid_head(url, member):
    """The header and the first heights of an ESRI ASCII grid member, from one range holding its
    local header and the start of its data; `None` for a grid of another format."""
    name, method, packed, _, offset, _ = member
    slack = 30 + len(name.encode("cp437")) + 1024
    head = request(url, offset, slack + min(packed, HEAD_BYTES))
    assert head[:4] == b"PK\x03\x04", name
    name_len, extra_len = struct.unpack("<HH", head[26:30])
    data = head[30 + name_len + extra_len:]
    text = zlib.decompressobj(-15).decompress(data) if method == 8 else data
    tokens = text.decode("ascii", "replace").split()
    header = {}
    while tokens and tokens[0].lower() in {"ncols", "nrows", "xllcorner", "yllcorner", "xllcenter", "yllcenter", "cellsize", "nodata_value"}:
        header[tokens[0].lower()] = float(tokens[1])
        tokens = tokens[2:]
    if not {"ncols", "nrows", "cellsize"} <= header.keys():
        return None
    cell = header["cellsize"]
    west = header.get("xllcorner", header.get("xllcenter", 0.0) - cell / 2)
    south = header.get("yllcorner", header.get("yllcenter", 0.0) - cell / 2)
    nodata = header.get("nodata_value")
    heights = []
    for t in tokens[:-1]:  # the last token may be cut off
        try:
            z = float(t)
        except ValueError:
            continue
        if z != nodata and abs(z) < 1e30:
            heights.append(z)
    return west, south, int(header["ncols"]), int(header["nrows"]), cell, heights


def year(url, package):
    """The year of the survey: the date in the name of the ZIP, else the year of the package."""
    m = re.search(r"\d\d_?\d\d_?((?:19|20)\d\d)[^/]*$", url) or re.search(r"((?:19|20)\d\d)", package)
    return int(m.group(1))


def number(v):
    return f"{v:.3f}".rstrip("0").rstrip(".")


def main(out):
    zips = []
    for package in PACKAGES:
        resources = json.loads(request(API + package))["result"]["resources"]
        for r in resources:
            url = r["url"].replace(" ", "%20")
            lower = url.lower()
            if not lower.endswith(".zip") or "las_part" in lower or "point" in lower or "extent" in lower or "grid_index" in lower:
                continue
            zips.append((package, url))
    rows, zip_rows, skipped = [], [], []
    for package, url in zips:
        try:
            members = central_directory(url)
        except Exception as e:  # noqa: BLE001
            skipped.append(f"{url}: {e}")
            print("skipped", url, e, file=sys.stderr)
            continue
        grids = [m for m in members if m[0].lower().endswith((".asc", ".grd")) and kind(m[0]) and m[1] in (0, 8)]
        direct = resolved(url)
        with concurrent.futures.ThreadPoolExecutor(8) as pool:
            heads = list(pool.map(lambda m: grid_head(direct, m), grids))
        if not grids:
            skipped.append(f"{url}: no ESRI ASCII grid of a DTM or DSM at its top level")
            continue
        for member, head in zip(grids, heads):
            if head is None:
                skipped.append(f"{url}: {member[0]} is no ESRI ASCII grid")
        grids, heads = zip(*[(m, h) for m, h in zip(grids, heads) if h is not None]) or ((), ())
        if not grids:
            continue
        z = len(zip_rows)
        heights = [h for head in heads for h in head[5]]
        scale = 0.001 if heights and max(heights) > MILLIMETRES_ABOVE else 1.0
        zip_rows.append(f"Z,{z},{year(url, package)},{number(scale)},{url}")
        for member, (west, south, cols, nrows, cell, _) in zip(grids, heads):
            name = member[0].rsplit("/", 1)[-1].rsplit(".", 1)[0]
            rows.append(
                f"{z},{kind(member[0])},{member[4]},{member[2]},{member[3]},{member[1]},{member[5]:08x},"
                f"{number(west)},{number(south)},{cols},{nrows},{number(cell)},{name}"
            )
        print(package, url.rsplit("/", 1)[-1], len(grids), "grids", "mm" if scale != 1.0 else "m", file=sys.stderr)
    today = datetime.date.today().isoformat()
    lines = [
        f"# Tile index of the Northern Irish LiDAR, built {today} by scripts/ni-lidar-index.py",
        "# from the central directories of the OpenDataNI ZIPs, read by range requests.",
        f"# Packages: {', '.join(PACKAGES)}",
        *(f"# Skipped: {s}" for s in skipped),
        *zip_rows,
        *rows,
    ]
    text = "\n".join(lines) + "\n"
    with open(out, "wb") as f:
        with gzip.GzipFile(filename="", mode="wb", fileobj=f, mtime=0, compresslevel=9) as g:
            g.write(text.encode("utf-8"))
    print(len(zip_rows), "zips,", len(rows), "grids", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1])
