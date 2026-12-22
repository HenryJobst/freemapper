# 0266. The one-way chevron is in no conflict

Date: 2026-12-21
Status: Accepted, extends ADR 0259

ADR 0259 puts the chevron 841 near both ends of a one-way MTBO way. In a test project with fifteen
one-way ways (Fürstenwalde) the map had 30 chevrons and the training map none. The symbol had no
class, so the conflict measure took it for a point symbol: it lies on its own way by design, lost
against it in `give_way`, and `move_points` could also have shifted it off the way.

## Decision

- `build/conflicts.rs` gives the symbol 841 the class `Other`, which is in no conflict and which the
  training build does not move.
- A test runs `train` on a way with two chevrons: both stay at their place.

## Consequences

- The training map of an MTBO map keeps its one-way chevrons.
- A chevron that lies on another way or a building is not cut for it. The chevron sits on the way
  it belongs to, so this does not arise in practice.
