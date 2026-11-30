# ADR 0225: Permit notes in Switzerland: the districts

Date: 2026-11-30

Status: Accepted, extends ADR 0222

Refs: ADR 0221, ADR 0222.

## Context

ADR 0222 left the districts (Bezirke) out: some cantons have none and the others differ in what they do. Where a canton has them (Bern: Verwaltungskreise and Verwaltungsregionen, Zürich, Aargau, St. Gallen and others), the district is the level between the canton and the municipality that people name when they ask for a permit, so the notes should say it. The same identify service answers it with the layer `ch.swisstopo.swissboundaries3d-bezirk-flaeche.fill`, probed by hand on 30 November 2026 (Bern box: `Bern-Mittelland`).

## Decision

- **A third layer of the source `swisstopo-boundaries`**: `bezirke`, the level `County`, the name with "Bezirk: " before it, as the cantons and municipalities have their label. The layer is no time series, so it is asked without a year.
- **No code.** The layer has a name, an area and a label, and no number or abbreviation. The finding carries an empty code, and the line of the notes holds the name only ("Bezirk: Bern-Mittelland: 100 %"), not "(…)" with nothing in it. The line is the same in all 21 languages, so no text key is new.
- **The order of the layers** of the source is cantons, municipalities, districts; the notes sort by level (canton, district, municipality).
- **No new hint, no new host.**

## Not built

The districts of cantons without any are simply not answered; the notes say nothing about it. The administrative regions and circuits that some cantons run under other names (Verwaltungskreis, Amtsbezirk) are in the layer only where swisstopo lists them as districts.
