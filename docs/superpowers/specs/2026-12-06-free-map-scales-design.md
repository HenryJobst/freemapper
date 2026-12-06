# Free map scales for sprint and forest maps (design)

Intent: next.basem.app uses freemapper as its generator. The original generator accepts any scale in a range (sprint
1:500 to 1:8000, mid/long 1:5000 to 1:25000); freemapper accepts only 1:4000/1:5000 (sprint) and 1:7500/1:10000/1:15000
(forest).

## Decisions of the user (2026-12-06)
- Sprint and forest accept any whole scale in a range: sprint 1:500 to 1:8000, forest 1:5000 to 1:25000.
- The UI offers only the usual scales. An unusual scale is typed in and must be confirmed after a notice.
- freemapper scales the symbols itself; `.omap` and OCAD files are right at the chosen scale. This replaces option B of
  ADR 0085 (sprint symbols only by freemapper-print).
- Larger areas (25 km²) and a rogaining kind are out of scope; each gets its own design later.

## Approaches
1. Free range, freemapper scales symbols (chosen, recommended).
2. Free scales only when printing: files do not match the scale; rejected by the user.
3. More fixed steps only: not "any scale"; rejected by the user.

## Design
- `freemapper-contract` (core): `MapKind` gets a range per kind (`scale_range`) next to `drawing_scales()`, which
  stays as the list of usual scales; a reader accepts every scale in the range. Schoolyard stays 1:1000.
- `MapKind::check_scale` accepts the range; `scale_note` marks every scale outside the usual list as outside the norm.
- `symbol_enlargement`: sprint `4000 / scale`, forest `15000 / scale` (as today), clamped to a sensible factor
  (limit to be fixed in the plan from ISSprOM/ISOM and checked against the symbol minimum sizes).
- Everything that reads paper millimetres per scale (`SymbolScale`, generalization, contour smoothing) is checked for
  hard-coded base scales.
- freemapper-print: scale table takes the range plus formula instead of rows only; print must not enlarge a map whose
  symbols are already scaled. ADR 0085 is superseded by a new ADR.
- CLI, MCP, area page: `--scale` and `scale` take the range. The area page lists the usual scales; "Other scale…"
  opens a field, and the run needs the notice confirmed. CLI: confirmation by `--accept-unusual-scale`; MCP: same
  parameter, and without it an error that states the notice (calls stay non-interactive).
- Texts in both languages, docs German and English, glossar, arc42 chapter, CHANGELOG.

## Non-goals
Area above 4 km per side, rogaining, new symbol sets.

## Left to the plan
Exact clamp of enlargement; name of the confirm flag; whether the range lives in the contract or in print rules.
