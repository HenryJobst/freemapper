# Candidate layers in "Open in Gratic" (#703)

## Intent

Someone who goes on drawing in Gratic sees the uncertain objects too. Today only the base map arrives (ADR 0301),
because Gratic drops templates. Gratic's author proposed its own format, [`.gratic`](https://gratic.app/partners#3-the-gratic-file).

## Goals and non-goals

- The button sends one `.gratic` file: the base map and each candidate layer as layers of their own.
- The symbols look as in the `.omap`, at every map kind, sport and scale. Corrections made in OOM arrive.
- Unchanged: the button, the one-time code, the handling of answers, no request without a click.
- Not in it: the training map, raster templates (Gratic refuses them), paper frames, a command or MCP tool,
  bringing changes back, adding layers to an existing Gratic map (needs a secret key).
- Anti-goal: uncertain objects mixed into the base map.

## Approaches

1. **`.gratic` with our own symbol sets (chosen by the user on 2026-12-30).** Keeps our symbols. We ship three sets
   exported from Gratic; a change of our symbol set needs a new export by hand.
2. `.gratic` with Gratic's built-in sets. Less to ship, but symbols are missing and ISMTBOM codes mean other things.
3. Stay with `.omap`. No work, no candidates.

## Design

**Input.** The `.omap` of the project folder and `templates/candidates-*.omap` (with `candidates-photo.omap`), read with
`freemapper-omap`, turned into WGS84 nanodegrees (longitude first) with `freemapper-georef`.

**Layers, bottom to top.** A `tiles` layer `esri-imagery`, visible (proposal, open); the base map, visible; one vector
layer per candidate file that has objects, hidden, named in the map language. No `basemap` layer.

**Objects.** Lines and areas become `path` (holes as further rings, Bézier handles as offsets, no repeated closing
node), points `point` with their angle, texts `text`. `code` is the symbol code. Ids are unique per layer.

**Fallback (added while planning).** When a map cannot be written as `.gratic` (a symbol added in OOM, an unknown CRS), the
`.omap` goes as before and the person is told that only the base map went.

**Symbol sets.** A fourth template for schoolyard maps, which have symbols of their own. Three templates taken from Gratic's own export on 2026-12-30: ISSprOM (33 colours, 190 symbols),
ISOM (35, 195), ISMTBOM (37, 218). Sizes in them are millimetres at the map scale: a set at 1:10,000 has 1.5 times the
values of 1:15,000. So each template is stored with its factor, and every length is multiplied to the factor of the map
being sent (angles and counts are not). This also covers schoolyard maps and other scales. A test fails when a symbol
of freemapper is missing from its template or its size differs.

**Limits.** 16 MiB sent, 64 MiB unpacked, 50,000 objects, 500,000 nodes. When a map is over them, candidate layers are
left out, the largest first, and the person is told which. When the base map alone is over, it is refused as today.

**Texts.** The dialog and the manual say that the candidate layers go too and start hidden. The warning on restricted
data stays. ADR (amending 0301) and changelog in both languages.

**Check.** Unit tests for the conversion and the scaling. One real transfer by the user of a sprint and an MTBO map,
compared with OOM, including dashes, area patterns and point symbols.

## Left to the builder

Module layout, how the templates are stored and packed, the zip and reader details.
