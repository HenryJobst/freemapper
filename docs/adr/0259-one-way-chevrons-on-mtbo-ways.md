# 0259. One-way chevrons on MTBO ways

Date: 2026-12-19
Status: Accepted, extends ADR 0257 and ADR 0258

ADR 0257 reads one-way travel from the OSM tags and notes it as `mtbo-access=one direction only, along the
OSM way` (or `against`). ISMTBOM 841 marks such a way; ADR 0258 drew the symbol but placed none.

## Decision

- A way on the map layer with a one-way note gets chevrons (841), pointing the way the ride goes.
- Spacing: one chevron 3 mm (on paper) from each end of the way, so one after every junction where OSM
  splits the way, and one before the next. A way shorter than 9 mm gets one in the middle, a way shorter
  than 3 mm none. A way that passes junctions without being split gets no chevron there; Mapper's user adds it.
- The chevron carries the tags of its way (`freemapper:source_id`), so a person finds the pair.
- Ways in the survey candidates get none: their direction is not settled.

## Consequences

The chevron follows the OSM direction of the way, which the note names; a clip at the map edge keeps it.
Chevrons are not moved off other symbols; the training map's cleaning treats them like any point symbol.
