# 0260. Paved and unpaved area in the MTBO sets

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
- 501.4 unpaved area, fast riding (new in ISMTBOM 2022 Rev. 4): a combined symbol of brown 50 % (the base set's
  lower brown 50 %, minimum area 2 mm²) and a black border of 0.18 mm, dashed with dashes of 2.0 mm and gaps of
  0.25 mm, as the casing of 502.1. A Mapper area symbol has no border of its own, so the combined symbol carries it.
  The dimensions are from page 13 of the PDF of January 2025, which also confirms 502.1, 823 and 841 as drawn in ADR 0258.

## Consequences

The fill of the paved area 501.5 in the ISSprOM based sets was lower brown 30 % (colour 14); the specification says brown 50 %, so the MTBO sets use colour 13.
501.4 is in the set for the mapper; the map build draws none, as no source says which surface is unpaved enough.
