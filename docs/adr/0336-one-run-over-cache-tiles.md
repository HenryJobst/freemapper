# ADR 0336: One run over the cache tiles of the point clouds

Date: 2027-01-01

Status: Accepted

## Context

The point cloud backends took a tile from the cache or made it in loops of their own, with three
conventions (GitLab issue 49). Seven used a fixed name for the part file, so two runs that loaded the
same tile wrote into one file. Some counted a folder at the place of a tile as cached, and the
Swedish estimate did not count the cache.

## Decision

`freemapper_sources::cache_tiles` holds three rules for every backend.

* `cached_tile`: a tile of the cache is a file.
* `part_name`: every download writes a part of its own, and old parts of the folder are removed.
* `fetch_tiles`: one run over a list of tiles, with the warnings and the end on a cancel.

The estimate counts the cache, and a tile index is asked again after a server error.

`fetch_tiles` serves Sweden, Switzerland, Flanders, France and Trentino, whose list stands before the
first download. Finland, Estonia and the Netherlands ask per sheet or for all missing tiles at once,
and the German backends keep dated copies and fall back to an older one. Those keep their loops and
use the first two rules. The counting of tiles along a side (`cells` in the issue) stays in each
backend, because the countries count the tile at a border differently.

`zip_range::stream_member`, which takes members out of large archives, uses `part_name` too and moves
the finished file to its place, so the Swiss landscape model is never half there. The Dutch metadata
of a cloud, its tile index, is asked again like the other indexes.

## Consequences

No map changes. Part files of killed runs now have different names and stay until a later download
in the same folder removes them after an hour.
