# 0321. Estonia: an outdated built-up orthophoto gives way to the countrywide one

Date: 2026-12-31
Status: Accepted, extends ADR 0304

## Context

Estonia has two orthophotos: sheets of 1 km of built-up areas with cells of 10 cm, and sheets of 5 km of the whole
country with cells of 20 cm. freemapper took the sharper one wherever it exists. Some of these sheets are old: at
Taevaskoja the built-up sheet is of 2016, the countrywide one of 2025.

## Decision

A built-up sheet flown more than three years before the countrywide sheet over it is left out, and the countrywide
sheet is read for its ground (user decision 2026-12-31). The other built-up sheets of the same area are still read.

## Consequences

- The photo shows the present ground, at half the resolution where the rule applies.
- The download there is the large sheet (170 to 350 MB) instead of the 1 km one; the estimate already names it.
- One list request more per sheet of 5 km, to learn its date.
