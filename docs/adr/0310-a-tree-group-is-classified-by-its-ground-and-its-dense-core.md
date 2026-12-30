# ADR 0310: A tree group is classified by its ground and its dense core

Date: 2026-12-30

Status: Accepted, extends ADR 0066

## Context

ADR 0066 chains trees into a cluster by distance alone: closer than 2.5 mm on paper, or crowns
that come within 0.5 mm. The cluster then gets one symbol. The share of its whole region on
paving decides between 501.3 and the vegetation symbols, and the crown cover of the whole region
decides between 405 and 402. Every piece that is left after the cuts inherits that symbol.

The review of 2026-12-30 named two cases where the whole gives a wrong answer for a part. A test
showed each of them:

- The trees of a square and a grove on the lawn beside it, 7 m apart, are one cluster. With more
  than half of the region on paving the grove was drawn as paved area with scattered trees
  (501.3) on the grass. With less than half, the square was forest or 402.
- A dense grove of 25 trees and 36 single trees 9 m apart beside it are one cluster. Alone the
  grove is forest with a cover of more than half. In the cluster the single trees brought the
  cover of the whole to 14 %, and all of it became open land with scattered trees (402).

How often this happens on real maps is not measured. Of the four golden maps one changed: in
Berlin one of 15 group areas, a forest of three trees, moved by 0.007 mm and its cover went from
81 to 82 %, because the trees on paving of its cluster no longer count for it.

## Decision

- **A cluster with trees on paving and trees off it is split at the paving.** A tree stands on
  paving when at least half of its claim (its crown, or the disc of 1.25 mm radius when that is
  larger) lies on a drawn paved area. The share is read at 19 points over the claim, so that the
  pit of a tree in the paving does not move it to the grass. Each side is chained again by the
  rule of ADR 0066: it may fall into several groups, a part may be a row and stay points, and a
  part below three trees stays points. A cluster on one kind of ground is not split.
- **A dense core of a 402 group is classified as it would be alone.** Where a group comes out as
  402, its trees are chained once more by the close rule only (the point gap, or crowns within
  0.5 mm). A core of at least three trees that is no row and comes out as forest is drawn as
  forest. The other trees are chained again by the rule of ADR 0066 and classified without the
  core; their areas end at the forest. A group without such a core is drawn as before.
- The split looks at the trees, not at the pieces left after the cuts. The issue proposed
  either. Classifying each piece would need a cover and a paved share per piece after roads and
  paths are cut out, and a piece with few trees has a cover that says little.

## Consequences

- A grove beside a square is forest or 402 on the grass, and the 501.3 ends at the trees of the
  square.
- A grove among scattered trees is 405 with 402 round it. The two areas do not overlap.
- A group of forest with a few trees on paving at its edge loses those trees when they are fewer
  than three or a row: they stay points and are thinned by the point gap.
- A 402 group costs one more chaining and, with a forest core, two more classifications.
- The forest core is not looked for in a group on paving: 501.3 has no denser symbol.
- A cluster that is half row, half grove is still judged as a whole (ADR 0066).

Source: review of the main state `bbae208c` of 2026-12-30, map build, finding 3; GitLab issue 31.
