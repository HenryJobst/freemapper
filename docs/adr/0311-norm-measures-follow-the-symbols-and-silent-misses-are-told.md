# ADR 0311: Norm measures follow the symbols, and five silent misses are told or cannot happen

Date: 2026-12-30

Status: Accepted, extends ADR 0118

## Context

The review of 2026-12-30 named five places where a mistake left no trace (GitLab issue 42):

- Three constants held a measure of the norm as a bare number or as a paper measure. The addendum
  to ADR 0118 says that a minimum size of the norm is a symbol measure, so it grows where the
  symbols are enlarged. The room of two boulder symbols (0.55 mm) and the minimum of a rock face
  area (0.3 mm², 0.25 mm wide) did not grow on a forest map at 1:10 000 or 1:7500. The inset of
  the chevrons of a one-way route was a bare number, and so were 16 more `_MM: f64` constants in
  `build/` and `derive/`.
- A stored raster that could not be read counted as missing. A cut-off `data/rock-seen.tif` or
  terrain mosaic gave another map (every cliff counts as tall, no tags by the profile) without a
  line of output. The terrain for the stairs stopped the export with an error in the same case.
- The warning about missing tiles took the name of the region as a string and made a key of the
  message catalogs of it. Eight backends of countries passed their id, which the catalogs do not
  know, so the warning said "inside denmark" in all 21 languages. A state without a wording lost
  its capital ("inside thüringen").
- The layer keys of the permit sources of Denmark, Norway and France stood in three places: in
  the info of the source, as a position in the answers and as a literal in the findings. A slip
  gave no findings and no error.
- A rule asks its symbol set for the id of a code and skips its work when the set has none. A
  slip in a code constant was silent for the same reason.

## Decision

- **The room of boulders and the minimum of a rock face area are symbol measures.**
  `BOULDER_GAP_MM` is a `SymbolMm`, `MIN_FACE_MM2` a `SymbolMm2` and `MIN_FACE_WIDTH_MM` a
  `SymbolMm`. Three or more boulders are a cluster (207) when they stand closer than 8.25 m on a
  forest map at any scale and 2.2 m on a sprint map. A rock face area needs 67.5 m² and 3.75 m
  on a forest map and 4.8 m² and 1 m on a sprint map.
- **The inset of the chevrons of a one-way route stays a paper measure.** ADR 0259 sets it on
  paper; `CHEVRON_INSET_MM` is a `PaperMm` now.
- **No bare millimetre constant in `build/` and `derive/`.** The other 16 are tolerances and steps
  of the computation, which the addendum to ADR 0118 leaves on paper, so they are `PaperMm`. The
  gate `measures` of `scripts/check.sh` refuses `const …_MM…: f64` there. It has no exceptions.
- **A stored raster that cannot be read is a warning.** `read_optional_raster` gives nothing
  for a file that is not there and warns once for one that cannot be read
  (`warning-stored-raster-unreadable`, with the path and the reason). The map is made without
  the file, as before, and now says so. This holds for the terrain mosaic, the rock raster, the
  tree cover of the training map and the terrain of the stairs, which no longer stops the
  export. The tree cover that the areas from the orthophoto need stays an error: without it
  there is nothing to make.
- **The warning about missing tiles takes a type, not a string.** `Within::MapArea` says "inside
  the map area" in every language; the backend of a country passes it, because its maps lie
  wholly in the country and the name would add nothing. `Within::State` takes the name of a
  state as it is written. The catalogs word seven states; another name stands as given, with
  its capitals.
- **One table per permit source** in Denmark, Norway and France: the keys of the info, the order
  of the answers and the match in the findings come from it, as in Belgium.
- **A test reads the sources** of `build/` and `derive/` and checks every string constant with
  the form of a symbol code, and every list of them, against the symbol sets the program draws
  with (176 constants today). A new constant is checked without being listed.

## Alternatives

- Wording the eight countries in the 21 catalogs, as the issue proposed ("names Denmark in the
  program language"). That is 168 declined names nobody checks, for a sentence that says no more:
  a map of the Danish backend lies in Denmark. Estonia and Rhineland-Palatinate said "the map
  area" already.
- Passing `&RegionInfo`. It carries the name in English and German only, so 19 languages would
  still print a foreign word inside their sentence.
- A panic for a code a set lacks. Most lookups skip on purpose: a forest map has no hedge line.
  The test finds a slip without changing what a rule does on a set that leaves a symbol out.
- Layer tables for every permit source. The tests of the other adapters name each of their keys,
  and Finland compares its info with its table, so a slip there fails a test already.

## Consequences

- A forest map at 1:10 000 or 1:7500 draws fewer small rock face areas and joins boulders up to
  8.25 m apart into a cluster; before, the limits were 30 m² and 5.5 m at 1:10 000. A sprint map
  at 1:3000 needs 4.8 m² for a face instead of 2.7 m². Maps at the base scales (1:15 000 and
  1:4000) do not change, and none of the golden maps does.
- A project whose stored raster is damaged gets one warning per file. The next `run` writes the
  file again.
- The test of the code constants checks that a code is a symbol of some drawn set, not of the set
  a rule runs with. A code of ISSprOM used by a rule that only runs on forest maps passes.
