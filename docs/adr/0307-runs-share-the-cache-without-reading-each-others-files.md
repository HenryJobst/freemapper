# ADR 0307: Runs share the cache without reading each other's files

Date: 2026-12-30

Status: Accepted, extends ADR 0090

## Context

All projects share one download cache. ADR 0090 allows one job per process and one run per project
folder; nothing kept two processes apart in the cache. Two terminals, or the command line and the
MCP server, can each start a first map in the same country. The review of 2026-12-30 found four
places where they met:

- The OSM extract was downloaded into `<name>.osm.pbf.part`, the same name for every process, and
  a download removes a file of that name first. Only the first block of the file was checked. So
  one run could give the still growing file of the other its final name and read it at once. Most
  times that ended in an unclear error after minutes. Where the file ended on the boundary of a
  block, the reader ended cleanly and the map had too few ways and relations, without a warning.
- A newer extract removed the older ones, also one another run was reading. The reader opens the
  file three times.
- A damaged extract in the cache was used again by every run until it was a week old.
- The point clouds of Brandenburg used fixed names for their partial files, so a second run
  removed the zip the first still unpacked. Five point-cloud backends asked the cache for the
  copy of the recorded day, Bavaria for the newest copy. A fetch removes older copies, so a
  project lost its laser vegetation on the next offline derive after another project had fetched
  a newer copy of the same tile.

## Decision

- **Each download has a partial file of its own.** The extract uses `fresh_part_name`
  (`<file>.<process>.<number>.part`), the point clouds of Brandenburg `las_files::part_path` like
  the other backends. Two runs that load the same file both finish; the one that ends last
  replaces the file with the same content. The sweep of stale `*.part` files removes what a
  killed run left.
- **An extract gets its name only when it is whole.** `walk_pbf` goes through the blocks by their
  headers, without unpacking them, and compares where the last block ends with the length of the
  file. A file that ends inside a block, inside a header or with bytes after its last block is
  refused as `CorruptExtract`.
- **A damaged extract in the cache is removed.** `fetch_extract` walks the cached extracts the
  same way. One that is not whole is removed with the warning `warning-osm-extract-damaged`; an
  online run downloads a new one, an offline run uses an older whole one or ends with the error
  that none is cached.
- **An extract in use stays for an hour.** A run that takes an extract from the cache sets its
  modification time (the date of an extract is in its name). A run removes only older extracts
  that no run took within the last hour; the others go with a later run. The permit notes mark
  the extract they read the same way.
- **A recorded point cloud is the newest copy of its tile.** `las_files::newest_las` answers
  `cached()` for Brandenburg, Berlin, North Rhine-Westphalia, Rhineland-Palatinate and Saarland,
  as Bavaria did. A newer copy covers the same ground.

## Consequences

- Walking an extract costs one pass over its block headers on every fetch: some ten thousand
  short reads for a country, no unpacking.
- Up to two extracts of a region lie in the cache for a while when a run took the older one
  shortly before a newer one arrived (at most 1.4 GB more).
- A download that ends exactly on the boundary of a block cannot be told from a whole extract by
  its blocks. With a partial file of its own that needs a server that ends the transfer early
  without an error. A checksum of Geofabrik would close it; it is not read, because the
  `-latest` file can change between the two requests.
- An offline derive may read a newer copy of a point cloud than the one the project recorded.
  The record keeps the day of the copy the fetch stored.
- Nothing locks the cache. Two runs can still download the same large file twice.

Source: review of 2026-12-30 (core pipeline findings 1 and 5, German states findings 5 and 6),
GitLab issue 27.
