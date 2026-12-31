# 0316. Open in Gratic sends a `.gratic` file with the candidate layers

Date: 2026-12-31

## Status

Accepted. Amends [0301](0301-open-in-gratic-without-a-key.md): what is sent.

## Context

"Open in Gratic" sent the `.omap` of the base map. Gratic drops templates, so the candidate layers did not arrive
(#703). Gratic's author proposed its own format, [`.gratic`](https://gratic.app/partners#3-the-gratic-file): a ZIP
with one JSON file that holds several vector layers, an aerial background and the symbol set. Its symbols are not OOM
symbols.

## Decision

- freemapper builds a `.gratic` file from the maps of the project folder: the base map and each candidate file as a
  layer of its own, the candidates hidden, Esri's aerial imagery underneath. Gratic takes no raster images, so the
  templates of the project stay behind.
- The symbol sets are templates that Gratic itself wrote after importing a freemapper map, one for each of
  freemapper's six sets (sprint, forest, schoolyard, each also for MTBO). Their sizes are scaled to the map's scale.
  A test fails when a set of freemapper changes; `crates/freemapper/src/gratic/sets/README.md` says how to renew a
  template. Objects are converted as Gratic's own import does: they were compared on four maps.
- A map that cannot be written that way (a symbol added or duplicated in OOM, an unknown CRS, over Gratic's limits
  alone), or whose file Gratic refuses, goes as its `.omap` as before, and the person is told why, for a refusal in Gratic's words; also when the refusal is only learned by asking after a lost answer. If the answer to that `.omap` is lost and Gratic still names a refusal, the file is sent once more. Candidate layers that cannot be read, or that make the file too large,
  are left out and named.

## Consequences

A change of a symbol set needs an export from gratic.app by hand, which needs an account there. Gratic's built-in sets
were no way out: symbols are missing, and ISMTBOM numbers mean other things. Gratic's text alignment comes from the
symbol, not the object, as with its own import.

Changes made in OOM to a symbol of the set (colour, width) do not go along. The enlargement is read from the width of
the contour (101), and without one, as after deleting the unused symbols, from the widest line symbol the map has. Where
the symbols that tell the schoolyard and MTBO sprint sets apart are gone too, the map kind of the project tells them.

Whether a `.omap` over 13 MB packs takes seconds to find out, so the click does not wait: the transfer ends with the
notice before anything is sent, though the browser is already open.

Source: issue #703, the reply of Gratic's author and decisions of the user on 2026-12-30.
