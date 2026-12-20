# 0261. The first stretch of a junction is no conflict in the training map

Date: 2026-12-20
Status: Accepted, extends ADR 0260

The training map of an MTBO map warned of 41.3 mm of network lines with overlap or too small a gap
(`mtbo-rauener-berge`). Of the 17 conflicts, 14 were stretches of 1.0 to 1.5 mm at a junction. Where
two ways meet, their footprints touch along the first stretch until the lines have parted far enough;
the drawing joins them there, nothing can be moved. The conflict measure only spared a disc round
the point where centre lines cross at 20° or more, and that disc is too small: lines that part at the
angle θ are `separation / sin θ` apart from each other at that distance, not `separation`.

## Decision

- `build/conflicts.rs` also spares a disc round each end of a centre line that lies on the other
  line (a fork or a T-junction). Its radius is the separation the footprints need divided by the
  sine of the angle, for angles under 20° as for 20° or more, at most three times the separation. In
  the middle of a segment an end counts only from 20° on; flatter, the lines run side by side.
- A long parallel run that starts at a junction still counts beyond that stretch.
- The rule holds for every map kind. No golden file changed.

## Consequences

- The warning of the example falls from 41.3 mm to 15.9 mm on paper. What is left is two real
  stretches of 5.6 and 6.3 mm where ways of OSM run side by side, and three short stubs. They need
  a decision on the map, not in the measure.
- The five dashed sections below the minimum length stay as they are.
