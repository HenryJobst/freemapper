# ADR 0222: Permit notes in Switzerland, stage B: administrative units and cultural property

Date: 2026-11-30

Status: Accepted, extends ADR 0221

Refs: ADR 0181, ADR 0201, ADR 0221.

## Context

Stage A (ADR 0221) gave the Swiss notes the protected areas of the BAFU. The sections "Administrative units" and "Monuments" were still empty: the notes did not say which canton and municipality a map area lies in, and counted no cultural property. The same identify service of the federal geoportal answers both, so no new host is needed. It was probed by hand on 30 November 2026, without a key.

## Decision

- **Two more sources in `crates/adapters/ch/src/permits.rs`**, with the reader of stage A: `swisstopo-boundaries` (section administrative units) and `federal-heritage` (section monuments). The three sources share one request function; a full answer (200 features) is an error, as before.
- **Administrative units.** The layers `ch.swisstopo.swissboundaries3d-kanton-flaeche.fill` and `ch.swisstopo.swissboundaries3d-gemeinde-flaeche.fill`. A canton is the level `Region` with its abbreviation ("Kanton: Bern", `BE`), a municipality the level `Municipality` with its number of the Federal Statistical Office (BFS, "Gemeinde: Bern", `351`). The districts (Bezirke) are left out: some cantons have none and the others differ in what they do. **The layer of the municipalities is a time series** with one entry per year since 1850, 200 entries for a box of 5 km, so the request carries `timeInstant=<year>` and keeps the entries with `is_current_jahr = true`. The year is this year; where the layer has no entry in force for it yet, the year before is asked. Liechtenstein: the layer holds its municipalities (Vaduz, number 7001, without a canton) and the canton layer answers nothing there, so a map area in Liechtenstein lists municipalities only.
- **The label of the code.** The notes print the code with the register that gives it: TERYT in Poland, RÚIAN in Czechia. For `switzerland` a municipality reads "(BFS 351)" and a canton "(BE)"; the key `permits-admin-unit-code-ch` is the same text in all 21 languages.
- **Cultural property as monuments.** The layers `ch.babs.kulturgueter` (the inventory of cultural property of national importance, KGS, points), `ch.bak.bundesinventar-schuetzenswerte-ortsbilder` (the townscapes of the federal inventory ISOS: one point per site, with the link to its sheet when it is an https address) and `ch.bak.schutzgebiete-unesco_weltkulturerbe` (the World Heritage cultural sites, areas). They count as monuments in the notes, each with the kind as its name ("KGS-Objekt", "ISOS-Ortsbild", "UNESCO-Welterbe"). The old town of Bern holds 66 KGS objects, which the notes now count.
- **No new hint.** What the law says about cultural property is a matter of the cantons (their monument offices and lists), and the notes name no rule they could not quote from the wording of an act. The two Swiss hints of stage A stand as they are. The source says in its `gaps` that the cultural property of regional importance and the monument lists of the cantons are not in it, and that an ISOS townscape is one point.
- **Credit.** "© swisstopo" for the boundaries, as for the other data of swisstopo (ADR 0208); "Quelle: Bundesamt für Bevölkerungsschutz BABS, Bundesamt für Kultur BAK" for the cultural property, the offices the geoportal names as the owners of the layers. As in ADR 0221, the terms page of the geoportal could not be read by program.

## Not built, and why

- **The districts (Bezirke).** See above.
- **Monument lists of the cantons, the inventory ISOS as areas, regional cultural property.** The cantons run the lists; the ISOS data of the geoportal are points.
- **A hint on cultural property, on roads and on forest owners.** No act could be quoted for what the notes would say.
