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
- The ids of the symbols run on without a gap. Mapper reads the id of a symbol as its place in the
  list; the first version of this fix left a gap at the removed id, every `<part symbol="…"/>` of a
  combined symbol then pointed one symbol too far, one of them at itself, and Mapper crashed when it
  drew the symbol list. `without_symbol` closes the ids up, in the symbols and in the parts.
- Tests hold that 502.1 names exactly one symbol, that the declared count equals the symbols of the
  set, that the ids have no gap and that each combined symbol keeps the parts it has in ISOM.

## Consequences

- A map made by an older version still opens: the object of the old symbol, if a mapper placed one,
  keeps its symbol in that map file; only new maps lose the hidden symbol.
- The sprint and schoolyard MTBO sets had no such clash.
