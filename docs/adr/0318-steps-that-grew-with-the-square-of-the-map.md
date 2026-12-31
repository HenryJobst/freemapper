# ADR 0318: Steps that grew with the square of the map work on the part at hand

Date: 2026-12-31

Status: Accepted

## Context

A map area with its buffer may be 4 km on each side (more with `FREEMAPPER_MAX_AREA_SIDE_M`). The
review of 2026-12-30 (GitLab issue 36) read the code and listed steps it expected to be slow or
large at that size. None was measured. A release build on an Apple M1 with 16 GB then ran two
maps: a sprint map of Erfurt, 3.74 km square with terrain and surface model and 389 million nDSM
cells, and a schoolyard map of 400 m in Utrecht, whose OpenStreetMap extract has 1.35 GB. Memory
is the footprint the system counts for the process, not the resident size, which left out
memory the system had compressed.

| Step | Before |
|---|---|
| Export with training map (Erfurt) | 237.6 s |
| of it the base map | 110 s |
| Derive (Erfurt), peak | 4317 MiB, in the nDSM step |
| Derive, contours and landforms | 2475 MiB and 3026 MiB |
| OSM read (Utrecht) | 12.1 s, peak 879 MiB |

The measurement did not follow the list of the review:

- **92 of the 110 s of the base map** were two steps nobody had named. `cut_firm_paths` clipped
  each of 3679 firm-gravel lines against the paved area of the whole map (72 000 vertices), and
  the borders of the paved areas clipped each of 643 rings against every footprint of the map
  (600 000 vertices).
- **The training map** spent a quarter of its time in `give_way`, which drew every outline and
  measured every pair again in each of up to 20 rounds, as the review said.
- **The nDSM step** held the heights of the whole map, their colours and the PNG bytes at once,
  as the review said.
- **`gaussian_smooth`** held three rasters of (sum, weight) pairs, 48 bytes a cell. Contours,
  landforms, the relief and the vegetation call it.
- **The OSM read** fetched the positions of 5.8 million nodes for the 51 696 wanted
  multipolygons of the whole country and dropped every one of them. That cost 2.9 of the 12.1 s
  and the peak. Putting the rings together, which the review had named, took 6 ms.
- `move_points_off_barriers` and the check of points in out-of-bounds areas stayed below 0.1 %
  of the samples. The search for knolls took 1.5 s and the rock faces 0.2 s.

## Decision

**A line is clipped against the area near it.** `NearArea` cuts a large area once into parts of
at most 2000 vertices, along the middle of the longer side of its box. A step asks it for the
parts whose boxes touch the box of a line and clips against those. A piece that lies in one half
stays whole, so the parts do not overlap and the even-odd rule of the clip sees each place once.

**`give_way` of the training map keeps what a round did not change.** The outlines are drawn
once. A round draws the pieces of the objects that gave way and measures their pairs. The pieces
take the place of their object, which shifts every index behind them, so `PairMemo::moved` gives
the verdicts their new indices.

**Outlines are drawn and pairs measured side by side.** Each outline depends on its object alone
and each verdict on its two outlines, so `rayon` computes them in any order and returns them in
the order of the objects and of the pairs.

**The nDSM is made band by band.** `write_ndsm` makes the heights, the colours, the PNG rows and
the tree cover of one band of rows (64 MiB) and then the next. Each row takes its coordinates
from the grid of the map, so a cell is the one the whole raster would hold. The points of the
LGB tiles are sorted into the raster of one stripe of rows at a time (512 MiB at the most). The
stripes are cut where the header of a tile says its rows begin and end, so a tile is read once.
A tile whose points leave the bounds of its header is read for every stripe instead, which
loses no point. The PNG is written with the encoder `image` uses (`png`, now a direct
dependency), with the same compression and filter.

**The smoothing reads and writes in place of copying.** The first pass reads the heights and
writes the (sum, weight) pairs; the second writes the result. That is 20 bytes a cell. Each sum
adds the same terms in the same order as before.

**The positions of the OSM nodes are a sorted table.** It takes the place of a hash map built
from the list of what was found.

## Alternatives

- **Dropping far relations before their nodes are read, by boxes round runs of nodes.** The
  first read can note a box round every 64 nodes that follow each other in the extract, at
  little memory, and a relation whose boxes all miss the area is provably off the map. In the
  extract of the Netherlands this dropped 39 % of the relations: nodes with neighbouring ids lie
  too far apart. It cost 70 MiB and saved no time worth it, so it was removed again.
- **Dropping far relations by their distance.** A relation without a node near the area can
  still surround it (a forest or a lake round the whole map), so a rule by distance loses
  areas.
- **Reading the relations before the nodes.** With the wanted member nodes known first, the
  one read of the nodes could note on which side of the area each lies, and only the relations
  that can touch the area would have their positions read. That needs an extract sorted by type
  and a fallback for one that is not. It would save the 2.9 s and most of the memory; it is
  left for a later change.
- **The nDSM at the resolution of its source.** A surface model of 1 m gives no more than 1 m,
  but the tree cover counts the 0.2 m cells of a metre, and the template would change for every
  map. The bands keep the file as it is.
- **An index for `move_points_off_barriers` and the out-of-bounds check.** Both are below
  0.1 % of the time of a town.

## Consequences

| Step | Before | After |
|---|---|---|
| Export with training map (Erfurt) | 237.6 s | 54.3 s |
| of it the base map | 110 s | 16.5 s |
| Derive (Erfurt), peak | 4317 MiB | 2553 MiB |
| of it the nDSM step | 4317 MiB | 934 MiB |
| Contours and landforms | 2475 and 3026 MiB | 2002 and 2553 MiB |
| OSM read (Utrecht), peak | 879 MiB | about 630 MiB |

- The training map of Erfurt is the same file byte for byte. The base map is the same but for
  line ends that move by 1 or 2 thousandths of a millimetre on paper: the clip snaps to a grid
  whose step follows the size of what it is given, and the area near a line is smaller than
  the area of the map. Two golden cases record three such ends.
- `templates/ndsm.png` holds the same pixels in other bytes, because the rows are written as
  they come. The four golden cases with an nDSM and the template of Erfurt were decoded and
  compared pixel by pixel.
- The peak of the derive is now the landform step. About 1.4 GiB of it is memory that the
  decoding of the orthophoto freed and the allocator of macOS still holds.
- The time of the OSM read still follows the size of the extract: the first read unpacks every
  blob and the second every blob with ways. Only the last read can be saved.
- The window reads `freemapper.toml` several times a frame and can wait for a stale lock in the
  thread that draws. That does not depend on the size of the map and has its own issue.
