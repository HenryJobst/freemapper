# 0264. A short dashed link of the network is no finding

Date: 2026-12-20
Status: Accepted, extends ADR 0261

The training map of an MTBO map warns of dashed riding ways with a section below the ISMTBOM minimum
length. In `mtbo-rauener-berge` there were five. All came from the junction repair: a short stretch
between two junctions that the build keeps so that the network does not break. The renderer already
draws a dashed line shorter than its pattern solid, so the stretch is visible and joined. Nothing is
left for a mapper to check.

## Decision

- `mtbo_short_dashed_sections` does not count a section whose two ends both lie within `touch` of
  another line (the reach of the junction repair). A section with a free end is still counted.
- The symbol is not replaced by the solid 815 or 816: that would change the riding class of the way.

## Consequences

- The example falls from five to one finding, the one with a free end.
- A link that is really too short to ride stays unreported; the warning for overlaps and gaps
  still covers what lies on other lines.
