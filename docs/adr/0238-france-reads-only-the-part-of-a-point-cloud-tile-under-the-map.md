# ADR 0238: France reads only the part of a point cloud tile under the map

- Status: Accepted, changes ADR 0236
- Date: 2026-12-05

## Context

ADR 0236 downloads every touched LiDAR HD tile whole, 170 to 300 MB, also when the map needs a corner of it. The user
asked for only the part that is needed. The tiles are COPC files: the returns lie in the nodes of an octree, each a
chunk of its own, with an index behind the points. The server of IGN answers byte ranges, and `las` reads COPC from
anything that can read and seek.

## Decision

- Read a tile through a reader that asks for blocks of 1 MiB. The length of the file comes from the LAS header and the
  headers of the records behind the points, so that every answer can be checked for its length.
- Read the nodes of the octree that reach into the window of the map, and keep the returns inside it. The window is
  what the map needs of the tile plus 10 m, rounded outwards to 100 m.
- The cache file names its window (`<corner>_<edition>_<west>-<south>-<east>-<north>`; a whole tile keeps its name).
  A file serves every map whose window it holds. Files of ADR 0236 stay valid.
- The estimate counts the share of the tile, at least a twentieth.

## Consequences

A map of 500 m by 500 m at the corner of four tiles kept 135 MB instead of downloading about 700 MB. The coarse nodes
cover more than the window, so a small map downloads more than its share. A map that grows downloads its larger window
anew, beside the smaller file. The block reader and the COPC test tile are code of the French adapter; another region
with COPC tiles on a server that answers ranges could take them over.
