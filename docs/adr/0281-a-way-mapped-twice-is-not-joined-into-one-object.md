# ADR 0281: A way mapped twice is not joined into one object

Status: Accepted, 2026-12-22. Narrows the join of lines that meet end to end (`build::line_join`).

## Context

OpenStreetMap sometimes holds one way twice: a path and an older track a few metres beside it, both ending in the
same node. On the forest map of Reichenwalde (Brandenburg) the Dahmsdorfer Weg (`way/24358498`, asphalt path) and
`way/700662983` (track, dirt) run 3 to 7 m apart over 1.2 km. At 1:10000 that is 0.3 to 0.7 mm: the way looks drawn
twice with a slight offset.

`line_join` joined the two pieces at their common end, "whatever the angle" where exactly two ends meet. The result was
one object that runs out on one way and back on the other. The training merge (`training/merge.rs`) lets two
*objects* of one class that run side by side become one line on their middle; it found no pair, so the doubled way
stayed on the training map.

## Decision

Where exactly two ends of two different objects meet, `line_join` joins them only when the pieces do not run side by
side from the joint: 30 m from the joint (at most half the shorter piece, at least 5 m) the two pieces must be farther
apart than 10 m and than half the distance walked. A line that goes on straight is 2 x that distance apart, a fork
more; a doubled way is a few metres apart. The two ways stay two objects, and the training merge puts them on their
middle line. The base map keeps both, as the data has them.

An angle limit does not do: the last segment of the track of Reichenwalde bends, so the turn at the joint is 130
degrees, not 180.

## Consequences

- The training map shows a way mapped twice once. The base map shows it twice, as OpenStreetMap does.
- A joint of two pieces that part from it at a narrow angle (a fork at a narrow angle) is no
  longer joined either; such a fork was never one way.
