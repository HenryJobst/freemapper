# 0272. The purple symbols 717 to 719 of the mapper

Date: 2026-12-22
Status: Accepted, extends ADR 0258

A comparison of the symbol list of ISMTBOM 2022 Rev. 4 with the MTBO sets showed that 717 (obstacle
across track, path or road), 718 (forbidden to pass) and 719 (dangerous section) were missing. They
are the only purple symbols that a mapper puts on the map itself; the others in the 700 range
belong to the course.

## Decision

- The three symbols join the riding symbols of all MTBO sets (forest, sprint, schoolyard), after
  841. The build does not place them: no source says where an obstacle or a dangerous section is.
- 717: a bar of 2.3 × 0.8 mm across the way, rotatable, lower purple (under black).
- 718: a cross of two lines of 2.5 mm, 0.52 mm wide, upper purple (over black), rotatable.
- 719: two exclamation marks 2.5 mm apart and 4.0 mm high, upper purple, orientated to north. The
  marks are a stem of 0.5 mm with a dot of 0.6 mm, drawn as lines and dots; the font of the norm
  (Arial) is not used, and the white border of 0.15 mm the norm allows is left out.
- The set gets the upper purple (index 0 in ISOM and ISSprOM) as a fifth colour name of
  `with_mtbo_riding_symbols`.
- Not taken, because they belong to the course and not to the map: 703.1 (control point with focus
  point), 715 (continuing point after map exchange) and 716 (forbidden route). The sets keep the
  ISOM and ISSprOM course symbols, whose dimensions differ in places from those of ISMTBOM
  (703: ø 6.0 mm and 0.6 mm there). freemapper-courseplan owns them.

## Consequences

- A mapper finds 717 to 719 in the symbol list and prints them as the norm shows them.
- 719 is an approximation of the glyph; a check against the print of the norm may adjust the stem.
