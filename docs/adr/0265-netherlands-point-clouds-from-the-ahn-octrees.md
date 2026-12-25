# ADR 0265: Point clouds of the Netherlands from the AHN octrees

Status: Accepted, 2026-12-20. Extends [ADR 0262](0262-netherlands-on-pdok.md) and uses the contract of
[ADR 0105](0105-vegetation-from-point-clouds.md). Checked against the live files on 2026-12-20.

## Context

The adapter of the Netherlands had no vegetation from laser points. The AHN point clouds are not on PDOK (its
ATOM feeds list only rasters). They are published on `basisdata.nl/hwh-ahn/AHN_POTREE/` as Potree 2.0 octrees: one
cloud for the whole country per survey (AHN5, AHN4 north and south, AHN3, AHN2), `metadata.json`, `hierarchy.bin`
and `octree.bin`, range-readable. `basisdata.nl` answers every file with a `307` to the object store
`fsn1.your-objectstorage.com`. There is no LAZ download of sheets that can be reached.

The nodes are packed with Brotli (`"encoding": "BROTLI"`). Unpacked, a node holds the positions of its points as
128-bit Morton codes and every other attribute (intensity, return number, number of returns, classification, point
source id) as one array over the node. Every point lies in exactly one node, the coarse nodes hold a thinned sample of
the country and the nodes of 200 m and less the full density, so a map must read the nodes of all levels under it.
The AHN has no vegetation classes: 1 is everything that is not ground, building or water, 2 ground, 6 building, 9
water, 14 overhead cables, 26 civil structures.

## Decision

- A reader for the octree (`crates/adapters/nl/src/potree.rs`): metadata, the chunks of `hierarchy.bin` with their
  proxy nodes, the cells of the nodes (child bits z = 1, y = 2, x = 4) and the decoding of a node. It follows the
  decoder worker of the AHN viewer, and a test pins it with a real leaf of AHN5 (4354 returns over Utrecht) that must lie
  in the cell its name gives.
- The dependency `brotli-decompressor` (BSD-3-Clause/MIT, decoder only, 6.4.2 is older than two weeks). A node is
  unpacked through a reader that stops one byte after the size the metadata gives.
- A backend `AhnClouds` for `PointCloudBackend` (`crates/adapters/nl/src/cloud.rs`). It takes AHN5 where the area has
  nodes of 200 m or less, else AHN4 north, else AHN4 south, reads the nodes under the area, converts the returns from
  RD New into UTM 31 and writes LAZ tiles of 1 km (parts of 100 m, as the French ones), classes, echoes and heights
  kept. Classes 14 and 26 are left out for the vegetation. A return number above five is written as five: LAS 1.2,
  the format of the tiles, knows no more, and a real run stopped on a pulse with six.
- Hosts: `basisdata.nl` and `fsn1.your-objectstorage.com` join the hosts of the adapter (revision 2). The second one
  is not asked by choice: the first sends every file there.
- RD New (EPSG:28992) is not in `freemapper-core`. `rd.rs` does the oblique stereographic projection on Bessel and the
  Helmert transformation of EPSG "Amersfoort to ETRS89 (8)" (0.25 m). It leaves out the grid of RDNAPTRANS2018; against
  it the result is 0.11 m off at most at six points over the country (a test pins it with `cct` and `cs2cs`). A cell
  of the vegetation measure is 5 m.
- The reads are sequential (a fetcher is not shared between threads). Nodes whose bytes lie less than 256 KB apart
  in `octree.bin` are read with one request (at most 16 MB): a request costs about 0.1 s and 1 MB about 0.1 s, so the
  lost bytes are cheaper than the requests. For the 0.48 km² of the old town of Utrecht that is 1255 requests and 271 MB
  instead of 3490 requests and 85 MB.
- A cloud that cannot be read is a warning, as for the other countries: the map has no vegetation candidates.
  Offline reads the cache only.

## Consequences

- A map reads about 560 MB per km² (the estimate says so) and keeps about 40 MB per km² as LAZ; a dense town needs
  minutes, open land less.
- Thresholds of the green classes were tuned to other flights; the AHN has no vegetation classes, so they count every
  return above the ground that is not a building, water or a structure. Whether they fit Dutch forest is not checked.
- Points of overlapping flight lines are all kept; derive counts shares of returns, so overlap does not move them.
- The vertical datum (NAP) is that of the terrain model, so heights above ground agree.
- Open: requests in parallel (needs a shared fetcher), the grid correction of RDNAPTRANS2018, AHN6 where it is
  published.

## Addendum 2026-12-23: bounds on what the listing claims

A security review found two sizes the reader took from the server without a bound. The metadata
(`hierarchy.firstChunkSize`) set the length of the first range request; only entries and chunks of the
hierarchy were capped. And a node reserved `points × bytes per point` (up to 4 GiB) before one byte was
unpacked. Now `firstChunkSize` must lie between one entry and `MAX_ENTRY_BYTES` (16 MiB), a node may unpack to at
most `MAX_NODE_BYTES` (256 MiB), and the buffer reserves at most `MAX_ENTRY_BYTES` and grows with the bytes
that really arrive. A real node is far below both bounds.

## Addendum 2026-12-24: the cloud is chosen for each square of 100 m

One detailed node anywhere under the map was enough for a cloud to serve the whole area. Beside the edge of a flight the
map then had no returns, nothing said so, and the files passed for complete on the next map as well. The clouds do
meet inside the country: AHN5 covers only the west, and AHN4 changes from north to south near y = 468 750 in RD New.

- Each square of 100 m takes the newest cloud with a node of 200 m or less over its middle, else the newest with
  such a node touching it (a shore). An older cloud is asked only for the squares the newer ones leave open, and only
  its nodes there are read. A choice per tile of 1 km would not do: between AHN4 north and south neither has all.
- One file per tile holds the returns of all its clouds: `ahn-645-5773-w1s1e3n3.laz`. Files named after a single
  cloud (`ahn5-…`) are not read any more, because nobody can tell whether they are complete. No release wrote them.
- A tile without a return in any cloud is not stored, and a warning names it. In open water that is right.
- At the edge of a flight a strip can stay thin: a node says that its cell holds returns, not that it is full. The
  strip is no wider than a node (180 m).
- Checked live on 2026-12-24 across the edge of AHN5 (RD 210 837 / 575 000, 400 m × 100 m): AHN5 fills the west, AHN4
  north the east, and every strip of 50 m has 68 000 to 180 000 returns.
