# 0258. ISMTBOM riding symbols from the published dimensions

Date: 2026-12-19
Status: Accepted, extends ADR 0252

ADR 0252 named the licence of the ISMTBOM PDF (CC BY-ND 4.0) as the reason the full symbol set was left
for later. That overstated the obstacle. The licence stops anyone from passing on a changed copy of the
document. freemapper does not copy it: ADR 0252 already draws 815–822 from the published dimensions in its own
XML, as the ISOM and ISSprOM sets are made. The O-Map wiki page of the specification carries no licence notice
and explains every symbol. The remaining symbols can be drawn the same way, so the gap is work, not law.

## Decision

- Add `assets/symbol-sets/ismtbom-riding-additions.xml`, written from the measurements and drawings of
  ISMTBOM 2022 Rev. 4: 502.1 wide unpaved road (dashed casing 2.0 / 0.25 mm), 823 track end point (a bar of
  1.1 × 0.3 mm), 824 open land, permitted to ride, 825.1 and 825.2 forested area, permitted to ride (black dots
  ø 0.35 mm at 45°, spacing 0.9 and 0.6 mm), 826 rough open land, permitted to ride (orange with white dots
  ø 0.25 mm, spacing 0.4 mm), 827 to 830 narrow rides in four riding classes (orange, 0.9 mm, dashes as 817
  to 822) and 841 one-way compulsory (chevron, arms 2.5 mm at 35°, 0.45 mm, lower purple).
- Add the orange (60 % magenta, 100 % yellow) to the colour table, behind all others, so that no priority of
  an existing colour changes. The white of 826 is the knockout colour the base set already has.
- All three map kinds get the symbols (ISOM base for forest, ISSprOM base for sprint and schoolyard), each with
  the colours of its base set.
- The map build does not draw these symbols. No source says where riding is permitted or which way a path may
  be ridden on the ground; the symbols are there for the mapper to place and to export.

## Consequences

The MTBO set holds the symbols of the ISMTBOM riding chapters that need no change to a base symbol. Not
drawn from the wiki yet: 501 and 501.4 (paved and unpaved area need a dashed outline, which a Mapper area symbol
does not carry), the white mask under point symbols (824, 826) and the changed forms of ISOM symbols that
ISMTBOM redefines. Symbol 841 could be placed on one-way ways from the notes of ADR 0257; that needs a decision
on the spacing of the chevrons and stays open in #554. The new symbols were checked against the drawings of the
PDF, not yet in Mapper itself.
