# 0267. White mask under brown point symbols

Date: 2026-12-21
Status: Accepted, extends ADR 0258

ISMTBOM 2022 asks for a white mask of 0.1 mm "under all brown point symbols and black 60 % point
symbols, to improve readability" on the areas 824 and 826 (open land and rough open land, permitted
to ride, orange). A symbol of a set cannot know that it lies on such an area, and the map build does
not draw 824 and 826 (no source says where riding is permitted).

## Decision

- The MTBO sets get a colour "White mask for riding permission", a knockout of the orange that lies
  directly above it in the colour table: above the orange, below every other colour. On white,
  yellow and green it is not seen.
- Each brown point symbol of the base set (109, 110, 111, 112, 113.1, 113.6, 115) gets white elements
  under it: a circle or the filled shape 0.1 mm wider than the symbol, and for a line symbol the
  same line 0.2 mm wider. The margin grows with the symbols (150 at 1.5×). `omap/mask.rs` does it.
- No point symbol of ISOM 2017-2 or ISSprOM 2019 is black 60 %, so none needs a mask.
- Checked on a rendered sheet (areas of 824 with every symbol on them, and the same symbols on
  white); not yet in Mapper itself.

## Consequences

- A mapper who places 824 or 826 gets the mask without doing anything.
- The symbol XML of the MTBO sets grows by one to three elements per brown point symbol; symbols
  that are not MTBO are unchanged.
- A dashed symbol (111, 115) has its mask with the same dashes, so the ends of a dash have no margin
  along the line.
