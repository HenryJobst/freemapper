# ADR 0221: Permit notes in Switzerland, stage A: protected areas

Date: 2026-11-30

Status: Accepted

Refs: ADR 0175, ADR 0201, ADR 0208, ADR 0218.

## Context

`freemapper permits` refused a map area in Switzerland with "not available for this region yet": the adapter brought no permit sources. Like Poland (ADR 0175), Czechia (ADR 0201) and Sweden (ADR 0218), Switzerland has an open service for the first question the notes ask, which protected areas lie in the map area, and a law of its own, so the German national sources and the German authorities do not apply.

The federal geoportal was probed by hand on 30 November 2026 without a key, over https. The acts were read as HTML of the consolidated versions on `fedlex.data.admin.ch` the same day.

## Decision

- **One adapter source, `bafu-protected-areas`**, in `crates/adapters/ch/src/permits.rs`: the layers of the Federal Office for the Environment (BAFU) that the identify service of the federal geoportal (`https://api3.geo.admin.ch/rest/services/api/MapServer/identify`) answers as GeoJSON in WGS 84. The host `api3.geo.admin.ch` joins `HOSTS` of the adapter (three now) and the declared revision becomes 2. The source is code, not a declared table, because the service is not a WFS.
- **Thirteen layers, one request each.** The federal inventories (BLN, floodplains, fens, raised bogs, mire landscapes, amphibian spawning sites, dry meadows and pastures), the federal game reserves and the water and migratory bird reserves, the forest reserves, the parks of national importance, the Emerald sites and the wildlife quiet zones of the cantons. The reference lists the layer ids and the name attribute of each. A request with several layers shares one cap of 200 features, so each layer is asked alone.
- **A full answer is an error.** The service gives 200 features at most and has no paging; a layer that fills the answer stops the run with a message that names the layer, as the Swedish reader does, not a silent cut. A map area is far smaller than what 200 areas of one layer fill.
- **What is stored.** The name with the kind of inventory in German before it ("BLN: Aarelandschaft zwischen Thun und Bern", "Auengebiet: Belper Giessen"), for a park its category and for a wildlife quiet zone its legal basis, which the notes print as the citation. The rule of a zone (`best_de`) is not stored: it is German text per zone and the hint says that the data name a ban on entering or the duty to stay on the paths.
- **Seven `ProtectedObjectKind`s** carry the groups, because the German, Polish, Czech and Swedish labels name their own terms: `NationalParkCh`, `NatureParkCh` (the regional nature parks and the nature discovery parks), `FederalInventoryCh`, `GameReserveCh`, `ForestReserveCh`, `EmeraldSiteCh` and `WildlifeQuietZoneCh`. The labels name the German term in brackets in every language.
- **Hints in 21 languages** (English, German, French and Italian by hand, the 17 others drafted by machine and unreviewed, as agreed in ADR 0175). The engine picks the Swiss hints by the country `ch` of the source. Everything the texts say is the wording of the acts:
  - `permits-hint-protected-areas-ch`: NHG art. 6 para. 1 (an object in a federal inventory deserves in particular to be preserved undiminished, in any case treated with the greatest possible care), JSG art. 11 para. 5 (hunting is banned in federal game reserves and bird reserves; the text says that this is no ban on entering), JSG art. 7 para. 4 (the cantons protect wildlife from disturbance), and for a wildlife quiet zone what the data of the federal office say, WaG art. 20 para. 4 (the cantons may designate forest reserves).
  - `permits-hint-forest-ch`, for a map with forest: WaG art. 14 (the cantons ensure that the forest is open to the public and, where the preservation of the forest or other public interests require it, restrict access to certain areas and make large events in the forest subject to a permit).
  - The hints of the operators of a park or a school come as in the other countries. It is a hint, not legal advice.
- **Fixture.** `crates/adapters/ch/tests/fixtures/permits/bafu-bern.json` is synthetic: the attributes of the layers with invented squares near Bern.

## Not built, and why

- **Administrative units (cantons, municipalities).** The layer of the municipalities is a time series with 145 entries for a box of 5 km; picking the current ones and the share per unit is a decision of its own.
- **Monuments (ISOS, cantonal lists), forest owners and roads.** No open federal layer answers them in one place; the cantons run the registers.
- **The protected areas of the cantons and municipalities.** Not in the federal layers; the source says so in its `gaps`.
- **The Pro Natura reserves and the historical traffic routes (IVS).** The first belong to a private association, the second are no protection for entering an area.
- **The Swiss National Park layer of its own.** The identify service has no table for `ch.bafu.schutzgebiete-schweizerischer_nationalpark`; the park comes through the layer of the parks (category `SNP`).

## Licence

The federal geoportal names the Federal Office for the Environment as the owner of the layers. The federal open government data ask for the source; the credit is "Quelle: Bundesamt für Umwelt BAFU". The terms page of the federal geoportal could not be read by program on 30 November 2026 (it is a page that needs a browser), so the credit follows the rule ADR 0208 recorded for swisstopo; whoever reads the terms of a single BAFU layer more strictly changes the credit and this ADR.
