# ADR 0218: Permit notes in Sweden, stage A: protected areas

Date: 2026-11-29

Status: Accepted

Refs: ADR 0175, ADR 0201, ADR 0203, ADR 0204.

## Context

`freemapper permits` refused a map area in Sweden with "not available for this region yet": the Swedish adapter brought no permit sources. Like Poland (ADR 0175) and Czechia (ADR 0201), Sweden has an open service for the first question the notes ask, which protected areas lie in the map area, and a law of its own, so the German national sources and the German authorities do not apply.

The service was probed by hand on 29 November 2026 without a login, over https.

## Decision

- **One adapter source, `naturvardsregistret`**, in `crates/adapters/se/src/permits.rs`: the nature conservation register of the Swedish Environmental Protection Agency (Naturvårdsverket), a WFS 2.0 at `https://geodata.naturvardsverket.se/naturvardsregistret/wfs`, feature type `Naturvardsregistret_WFS:SkyddadeOmraden`, `outputFormat=GEOJSON`. The host joins the manifest's `[net] hosts` and the manifest revision becomes 2. The source is code, not a declared `[[permits.wfs]]` table, because the service reads its box with the axes of the EPSG URN (see below) and the declared reader asks WGS 84.
- **Two quirks of the service shape the reader.** The box is in EPSG:3006 with the northing first (`bbox=N,E,N,E,urn:ogc:def:crs:EPSG::3006`); a box in WGS 84, or in easting-first order, finds nothing, and so does a `srsName` of WGS 84 together with a box in EPSG:3006. The answer comes in WGS 84, longitude first. The service gives 500 features per answer at most and its `startIndex` skips whole pages (a request with `count=500&startIndex=500` over a box with 1244 areas gave none), so a full answer is not paged: the box is cut into four quarters, each asked on its own, down to five levels and 400 requests, and features are deduplicated by their id. A cell that still holds 500 areas at the lowest level is an error, not a silent cut. `propertyName` removes the geometry and is not used.
- **What is stored.** Only the name, the type and the status of an area, not the decision dates, the managers or the areas in hectares.
- **Only areas in force.** `BESLUTSSTATUS` is `Gällande` (won legal force), `Beslutat` (decided, not yet in force) or `Överklagat` (appealed). The register's own description defines `Gällande` as "has won legal force"; the notes list only those.
- **Nine `ProtectedObjectKind`s** carry the types of the register, because the German, Polish and Czech labels name their own terms: `NationalParkSe` (Nationalpark), `NatureReserveSe` (Naturreservat and the old Naturvårdsområde, which the Code counts as a nature reserve), `CultureReserveSe`, `NatureMonumentSe` (Naturminne), `BiotopeProtectionSe` (Övrigt biotopskyddsområde), `AnimalPlantProtectionSe`, `LandscapeImageProtectionSe`, `WaterProtectionAreaSe` and `InterimBanSe`. A type the notes do not know is left out.
- **Hint `permits-hint-protected-areas-se`**, in all 21 languages (English, German and Swedish by hand, the 18 others drafted by machine and unreviewed, as agreed in ADR 0175). The engine picks the Swedish hints by the country `se` of the source; the other regions without the German national sources keep the Polish ones. The hint cites only what was read in the text of the Environmental Code (Miljöbalken, SFS 1998:808) on riksdagen.se on 29 November 2026:
  - 7 kap. 5 § (the decision on a nature reserve names the restrictions, which may include a ban on entering for the whole or a part of the year), applied to a cultural reserve by 9 § and to a nature monument by 10 §;
  - 7 kap. 7 § (the county administrative board or the municipality may grant an exemption where there are special reasons);
  - 7 kap. 3 § (regulations on restrictions on the use of land and water in a national park);
  - 7 kap. 12 § (regulations in an animal and plant protection area may restrict the right of the public to stay there);
  - 7 kap. 11 § (no activity or measure that may damage the natural environment in a biotope protection area);
  - 7 kap. 1 § (whoever uses the right of public access shows consideration).
  It is a hint, not legal advice, like those of the other countries. Water protection areas (7 kap. 21 and 22 §§) and temporary bans (7 kap. 24 §) are listed, but the hint states no rule for them: their regulations differ from area to area.
- **Fixture.** `crates/adapters/se/tests/fixtures/permits/naturvardsregistret-stockholm.json` is synthetic: the attributes of the service with invented names and squares in place of shapes.

## Not built, and why

- **Administrative units, monuments (Riksantikvarieämbetet), forest and road hints.** They are stage B and later. The monuments are GeoPackage files per municipality; the municipality of a map area is the open question.
- **The point layer `SkyddadePunkter`.** It holds no feature on 29 November 2026.
- **Natura 2000 and the shore protection (strandskydd).** Not in this feature type; the source says so in its `gaps`.

## Licence

The agency's description of the open data (`Naturvardsregistret_beskrivning_av_oppna_data.pdf`, section "Villkor för användning") says: "Data publiceras enligt licenstypen CC0 vilket betyder att data kan användas utan begränsningar. Naturvårdsverket ser gärna att det ges en referens, använd i så fall Källa: Naturvårdsverket." The credit is "Källa: Naturvårdsverket (CC0)".
