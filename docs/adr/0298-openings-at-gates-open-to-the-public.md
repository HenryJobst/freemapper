# 0298. Openings at gates open to the public

Date: 2026-12-29

## Status

Accepted

## Context

A gate in a fence or wall is a way through when the public may pass it. OpenStreetMap tags it `barrier=gate` with
`access=yes` or `permissive`. Until now only the MTBO map read such gate nodes (`build/mtbo.rs`), and the foot maps drew the fence
closed. Issue #685 asks for the gap at such a gate, of the norm's minimum: 1.0 mm on
paper (ISSprOM 2019-2 §3.3, ADR 0068).

The ALKIS fence often runs where the OpenStreetMap fence runs and wins the overlap (the source ranks of `build/barriers.rs`).
Cutting only the OpenStreetMap fence would then leave the gap out of the map in exactly those places. The training
map already widens openings between fence ends (ADR 0153); that step works on the final lines and does not read gates.

## Decision

- A gate open to the public is a node with `barrier=gate`, `lift_gate` or `swing_gate` whose `access` (or `foot`
  without one) is open, and which is not `locked=yes` nor has an `access:conditional` (`build/gates.rs`, `open_gate`).
  Gates with conditions stay closed.
- The gate nodes come in with the OpenStreetMap extract for every kind and sport, next to the MTBO barrier nodes.
- After the sources are read, every line of symbol 515 or 518 on the base map or among the candidates, from any
  source, that lies within 2 mm on paper of an open gate is cut. The opening is 1.0 mm on paper at the map's scale
  (with the symbol enlargement), centred on the gate where it lies nearest to the line. The opening is measured along
  the line: each piece gives up half of it at its end near the gate. Where two pieces meet at an angle, the straight
  distance between their new ends is less than 1.0 mm (a test at a Berlin gate: 0.83 mm). Where the source already
  leaves a gap at the gate, the opening adds to it: a Berlin wall with a gap of 0.69 mm opens to 1.69 mm. The norm's
  1.0 mm is the minimum, so this is intended. Pieces shorter than the
  opening stay too, as the later generalization moves what is below the norm's minimum among the candidates. A closed
  ring cut at its start vertex stays one line. Other lines and the lines out of reach stay as they are.
- The reach of 2 mm lets an ALKIS fence a few metres off the gate node still open.
- A fence is judged by its whole line, not by the piece a cut leaves: the minimum length of a line counts every piece
  of one source (`too_small`, the training map and the base map alike). A piece of a fence that is cut at a gate
  therefore stays where the whole fence stays.
- A fence stretch below 3 mm is drawn as a wall, 515, as the norm says for 518 (ISSprOM 2019-2): on the base map, on
  the training map and in the cut at a gate.
- Each fence cut at a gate keeps its whole line, without the opening, in the candidate layer `gate-fences`
  (`templates/candidates-gate-fences.omap`). It is not on the base map, not in the check print and not in the training
  map. A gate that is shut at times (residents, route) is closed by replacing the pieces with that line.

## Consequences

- Maps of places with open gates in fences change on the base map: the gap is drawn there, and the candidates keep
  the same cut. The golden tests show no change on the fixtures, which have no open gate on a fence.
- The norm's opening is the minimum. A gate of 1.5 m therefore leaves a gap of 1.0 mm, and the rest of the fence
  stays as drawn. This matches the training map's rule (ADR 0153) and the MTBO gates.
- The rule relies on the gate node sitting near the fence line in OpenStreetMap. A gate node far from the fence
  opens nothing; that is a data question, and the report stays silent.
- The gate node 340279539 of Viktoriapark (Berlin) lies on the OpenStreetMap fence way/1079300350 where that fence runs
  along a building: the building rule leaves that stretch out, so no opening shows there. The other open gates of the
  example area lie on fences that are candidates (barriers layer), not on the base map: their openings show only in
  the candidate layers and in `gate-fences`. The base map of `examples/berlin-viktoriapark` is unchanged against
  `main` (checked on an offline run, 2026-12-29).
