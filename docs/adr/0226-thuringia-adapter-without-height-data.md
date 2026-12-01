# 0226. Thuringia: the adapter without height data

Date: 2026-11-30
Status: Accepted, extends ADR 0082

## Context

Thuringia is the last German state freemapper does not map. The survey of 2026-11-08
(`docs/regions/thueringen-reference.md`) found every source ready except one: the height models (DGM1, DOM1) and
the laser data lie on the download host `geoportal.geoportal-th.de`, which answers every path with a 970-byte
maintenance page and HTTP 200. The state has no WCS for heights; the Geoproxy serves hillshade and 5 m images only,
not values. The BKG offers the DGM1 of all Germany, but only after a licence activation, and it costs 8,000 EUR
(`gdz.bkg.bund.de`, checked 2026-11-30); DGM5 is for authorities only and DGM25 is too coarse for orienteering maps.
The host was still down on 2026-11-30.

`derive` needs a terrain model (`inputs.dtm?`); every contour, the hillshade, the stairs, banks and cliffs depend on
it. Making the model optional would change `derive`, `build` and `export`, and nobody has decided that.

## Decision

- **Thuringia becomes a built-in state** (`State::Thueringen`, adapter `thueringen`, provider `tlbg`, object ids
  `DETH`), with everything the survey verified: the simplified ALKIS from the WFS of the Geoproxy (declared in the
  manifest), the boundary of the GDI-Th (five parts, topology kept, simplified 25 m), the OSM extract of Geofabrik,
  the credit line for CC BY 4.0 (`Geobasisdaten: © GDI-Th, CC BY 4.0 (…), verändert`) and the orthophoto WMS
  (`th_dop`, 5000 px) as the aerial photo of the area page.
- **The cadastre normaliser `thuringia-ascii`.** The service writes the class names in ASCII title case
  (`Industrie Und Gewerbeflaeche`) and has no `rellage`. The preset is `hamburg-ascii` plus: a building with the
  function `Tiefgarage` gets `rellage` "Unter der Erdoberfläche", so the underground garage is not drawn. `normalise`
  is now allowed for `kind = "wfs"` too (it was OGC API only); `sorted = false` because the service ignores `SORTBY`
  and pages without loss.
- **The raster backend `tlbg` stops a run.** Its `fetch` asks the download host for the one file whose address is
  known, the description of the height data, and fails with a message that says the host shows a maintenance page,
  or, once the file is served again, that the tiles cannot be read yet. Nothing is downloaded before that: no
  orthophoto is fetched for a map that cannot be made. Offline the error is "no terrain model stored". The estimate
  lists nothing. The tile addresses, the zip layout and the TIFF tags were never seen, so they are not guessed.
- **Not decided here:** a map without a terrain model (`derive` without heights), and any paid or licensed source.
  The tile reader follows when the host answers; this ADR is then extended.

## Consequences

- An area in Thuringia is no longer "outside the supported states": the area page shows the aerial photo, and a run
  ends at the fetch with the cause. The warning for areas that reach beyond the supported states still names
  Thuringia as an example of an unsupported state; its translations are machine drafts and stay as they are.
- The README, the manual and `AGENTS.md` list Thuringia as prepared and not usable yet.
- The 16th region changes counts in tests that listed 15 states or 20 adapters.
- When the host answers again, `freemapper adapters probe` and the next session start show it; the work left is the
  tile reader and its tests, then the state moves into the lists of usable states.

## Addendum (ADR 0227)

ADR 0227 made the terrain model optional. The backend `tlbg` therefore no longer stops a run: it fetches the
orthophoto, asks the download host once for the description of the height data and reports the answer as a warning,
and a map has no terrain. A forest map still stops at the fetch. The consequences above about the run ending at the
fetch hold no longer; the rest stands.
