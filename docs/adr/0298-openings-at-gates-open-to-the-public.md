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
  (with the symbol enlargement), centred on the gate where it lies nearest to the line. Pieces shorter than the
  opening stay too, as the later generalization moves what is below the norm's minimum among the candidates. A closed
  ring cut at its start vertex stays one line. Other lines and the lines out of reach stay as they are.
- The reach of 2 mm lets an ALKIS fence a few metres off the gate node still open.

## Consequences

- Maps of places with open gates in fences change on the base map: the gap is drawn there, and the candidates keep
  the same cut. The golden tests show no change on the fixtures, which have no open gate on a fence.
- The norm's opening is the minimum. A gate of 1.5 m therefore leaves a gap of 1.0 mm, and the rest of the fence
  stays as drawn. This matches the training map's rule (ADR 0153) and the MTBO gates.
- The rule relies on the gate node sitting near the fence line in OpenStreetMap. A gate node far from the fence
  opens nothing; that is a data question, and the report stays silent.
- The gate node 340279539 of Viktoriapark (Berlin) lies on the OpenStreetMap fence way/1079300350 where that fence runs
  along a building: the building rule leaves that stretch out, so no opening shows there. Other open gates of the
  example area open fences that are drawn (`examples/berlin-viktoriapark`).
