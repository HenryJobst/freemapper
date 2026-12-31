# Symbol set templates of the `.gratic` export

"Open in Gratic" sends a `.gratic` file that carries the symbol set of the map in Gratic's own form. Gratic's form
is not an OOM symbol set, and freemapper does not convert one into the other: each template here is what Gratic
itself wrote after it imported a freemapper map with that set.

| File | Map | Set in freemapper (`SymbolSet`) | Factor against the norm |
|---|---|---|---|
| `issprom.json` | sprint | `issprom_2019_enlarged` with sheet and walkable area | 1.0 (1:4000) |
| `isom.json` | forest | `isom_2017_2` with sheet | 1.5 (1:10000) |
| `ismtbom.json` | forest, MTBO | `ismtbom_2022` with sheet | 1.5 (1:10000) |
| `school.json` | schoolyard | `school_2019` with sheet | 1.25 (1:1000) |
| `sprint-mtbo.json` | sprint, MTBO | sprint set `with_mtbo_routes` | 1.0 (1:4000) |
| `school-mtbo.json` | schoolyard, MTBO | school set `with_mtbo_routes` | 1.25 (1:1000) |

The templates of 2026-12-30 were exported from maps of freemapper's examples and of v0.41.0; the white halo of the
margin texts (#696) was copied into them by hand.

## When a symbol set changes

The test `a_changed_symbol_set_needs_a_new_export` fails for every set whose colours or symbols changed: a new
symbol, a new colour, another size or shape. Renew the template of each set it names:

1. Build freemapper from the changed source (not a release, which has the old symbols).
2. Make a small map with the set and run it: `freemapper init <dir> --geojson
   tests/fixtures/clara-zetkin-schule.geojson --kind <schoolyard|sprint|forest>` (`--sport mtbo` for the MTBO
   sets), then `freemapper run <dir>`. Gratic takes the whole symbol set, also symbols the map does not use.
   Use the default scale, or enter the factor of the scale in `Set::template_factor`.
3. `freemapper select <dir>`, press "Open in Gratic", accept in the browser (a Gratic account is needed), and in
   Gratic choose "Save as… → Gratic map file (.gratic)".
4. `python3 scripts/gratic-symbols.py <file>.gratic "<name of the set>" crates/freemapper/src/gratic/sets/<set>.json`,
   with the `name` the old template has.
5. Put the new hash the test prints into `EXPORTED_FROM` in `../symbols.rs` and run `cargo test -p freemapper
   gratic`.

The other tests tell what else is needed:

- `every_symbol_of_freemapper_is_in_its_template`: the export was made without the new symbol.
- `line_widths_agree_with_the_symbol_set_at_every_scale`: a symbol does not grow with the map's scale like the
  others. A symbol of fixed size on paper belongs in `UNSCALED`, a route symbol of the MTBO sprint and schoolyard
  sets in `ROUTES` (`../symbols.rs`).

A new symbol set (another norm, map kind or sport) also needs a variant of `Set` and a rule in `set_of`.

Without a template for its set, or with a symbol the template does not have (one the person added in OOM), a map
is sent as its `.omap`, without the candidate layers.
