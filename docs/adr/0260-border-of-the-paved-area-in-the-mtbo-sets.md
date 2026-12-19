# 0260. Border of the paved area in the MTBO sets

Date: 2026-12-20
Status: Accepted, extends ADR 0258

ISMTBOM 2022 Rev. 4 draws the border of a paved area (501) and the edge line 501.1 in black, 0.18 mm wide
(changed on 2023-02-01 from 0.12 mm). The border is a solid thin line; the open question in #554 about a
dashed border does not apply to 501. The base sets draw it at 0.14 mm (ISOM 501.2) and 0.20 mm (ISSprOM 501.1).

## Decision

- The MTBO forest set (ISOM base) sets the border inside the combined symbol 501 and the line 501.2 to 0.18 mm.
- The MTBO sprint and schoolyard sets (ISSprOM base) set every 501.1 edge line, inside the combined 501 and
  alone, to 0.18 mm.
- Both scale the width with the enlargement of the set.

## Consequences

The fill of the ISSprOM based sets is lower brown 30 %, the specification says brown 50 %; that stays open.
501.4 (unpaved area) is not drawn yet: its dimensions are not known.
