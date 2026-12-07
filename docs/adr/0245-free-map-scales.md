# 0245. Free map scales for sprint and forest maps

Date: 2026-12-07
Status: Accepted, supersedes ADR 0085

## Context

ADR 0085 limited the map scale to a table: sprint 1:4000 and 1:5000, forest 1:7500, 1:10000 and 1:15000, schoolyard
1:1000. next.basem.app uses freemapper as its generator, and the generator it replaces accepts every scale in a range
(sprint 1:500 to 1:8000, mid and long distance 1:5000 to 1:25000). The table cannot serve that.

ADR 0085 also kept sprint scales such as 1:3000 out of the files (option B): freemapper wrote only the symbols of
1:4000, and freemapper-print enlarged them when printing. Option A, symbols scaled by freemapper itself, stayed open as
"wait until someone needs it". The user decided on 2026-12-06 that it is needed.

## Decision

- Allowed scales, every whole number in the range: sprint 1:500 to 1:8000, forest 1:5000 to 1:25000, schoolyard 1:1000
  only. The range is `MapKind::scale_range` in the core contract; `MapKind::check_scale` accepts it.
- Usual scales are the ones a user interface suggests without asking: sprint 3000, 4000 and 5000, forest 7500, 10000
  and 15000, schoolyard 1000 (`MapKind::drawing_scales`). Every other scale in the range is unusual. `init`, MCP
  `create_project` and the area page accept an unusual scale only after the user has confirmed a notice. The notice
  lists the usual scales and says that files at that scale may lie outside the IOF norm. It does not say more: forest
  1:5000 has a row in the ISOM table, and with a denominator above the base scale (sprint 5001 to 8000, forest above 15000) the
  symbols keep their size, so neither "outside the norm" nor "freemapper adapts the symbols" holds for every unusual
  scale. The confirmation is `--accept-unusual-scale` on the command line, `accept_unusual_scale` in MCP and in the
  request of the area page; the page and the desktop application ask in a box. Without confirmation a call fails with
  the notice, so MCP stays non-interactive. The page and the application offer the usual scales in a list and "Other
  scale ..." as a number field.
- freemapper scales the symbols itself. The enlargement is `(base scale / scale).clamp(1.0, 4.0)` with the base scale
  4000 for sprint and 15000 for forest (`MapKind::symbol_enlargement`). A schoolyard map keeps its constant of 1.25.
  `.omap` and OCAD files are therefore right at the chosen scale. This replaces option B of ADR 0085;
  freemapper-print enlarges only the difference between map scale and print scale and so does not enlarge twice
  (freemapper-print ADR 0088). The OCAD reader in core takes the symbols from its embedded set, not from the file,
  so it enlarges that set below 1:4000 by the same formula (core ADR 0051); a sprint `.ocd` at 1:3000 prints at the
  size of its `.omap`. At 1:1000 the reader does not enlarge, because a schoolyard map without a school-set symbol
  reads as ISSprOM there too; a sprint `.ocd` at 1:1000 prints at 25 % of the standard size.
- Lower clamp 1.0: a reduction (a denominator above the base scale) keeps the base size of the
  symbols, as the tables of the standards do (freemapper-print ADR 0018). Upper clamp 4.0: our own decision. Beyond a
  factor of four the symbols would be larger than the details they stand for; the limit keeps the map readable.
  Without it a sprint map at 1:500 would get 4000 / 500 = 8 times the base size.
  Sprint maps at 1:1000 and at 1:500 both have the factor 4.0.
- A stored scale that is unusual loads without confirmation: the file is the confirmation. A stored scale outside the
  range still loads with the warning of ADR 0085, so older projects stay usable.
- Scale 0 stays `invalid scale`.

## Alternatives

- Option A (chosen): free scales, freemapper scales the symbols.
- Free scales only when printing: the files would not match the scale they claim. The user rejected it.
- More fixed steps: not "any scale". The user rejected it.

## Consequences

- Cost of option A: a file at an unusual scale may lie outside the norm (sprint 1:2000 has no row in ISSprOM). The symbols follow a rule of ours, not a row of
  the standard, and a race organiser may not accept the map as it is. The confirmation exists for this reason.
- The symbol set depends on kind and scale now, not on the kind alone. Everything that turns paper millimetres into
  metres on the ground reads the scale from `SymbolScale`, not from a base scale.
- Files of the usual scales keep their symbol sizes, with one exception: a sprint map at 1:3000 now carries 133 %
  symbols and print no longer adds them.
- freemapper-courseplan keeps the old range until it takes the new core.

## Not in scope

The size of the area (4 km per side today; 25 km² was asked for) and a rogaining map kind. Each gets its own design,
later and separately.

Source: spec `docs/superpowers/specs/2026-12-06-free-map-scales-design.md`, plan 2026-12-06-free-map-scales.
