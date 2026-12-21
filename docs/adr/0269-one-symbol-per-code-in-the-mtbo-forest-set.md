# 0269. One symbol per code in the MTBO forest set

Date: 2026-12-21
Status: Accepted, extends ADR 0258

The check of the new MTBO symbols against the ISMTBOM 2022 PDF found that the forest set had two
symbols with the code 502.1: the unpaved road of ISMTBOM ("Wide unpaved road, fast riding") and the
hidden symbol "Wide road, 0.5 mm (from ISOM2000)" that ISOM 2017-2 keeps for migration. A lookup by
code, in freemapper or in OCAD, finds either one.

## Decision

- `SymbolSet::ismtbom_2022` drops the migration symbol 502.1 of ISOM before it adds the ISMTBOM
  symbols, and lowers the symbol count of the set. ISMTBOM 2022 gives the code to the unpaved road.
- Nothing in freemapper draws the migration symbol, and no combined symbol refers to it.
- A test holds that 502.1 names exactly one symbol and that the declared count equals the symbols
  of the set.

## Consequences

- A map made by an older version still opens: the object of the old symbol, if a mapper placed one,
  keeps its symbol in that map file; only new maps lose the hidden symbol.
- The sprint and schoolyard MTBO sets had no such clash.
