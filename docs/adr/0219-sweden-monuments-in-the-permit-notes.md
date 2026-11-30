# ADR 0219: Permit notes in Sweden, stage B: the monuments

Date: 2026-11-30

Status: Accepted

Refs: ADR 0175, ADR 0201, ADR 0205, ADR 0218.

## Context

Stage A (ADR 0218) gave the permit notes of Sweden the protected areas. The next question the notes ask is which monuments lie in the map area. The Swedish National Heritage Board (Riksantikvarieämbetet, RAÄ) publishes its register of ancient monuments and other remains of cultural history (fornlämningar och övriga kulturhistoriska lämningar) as open downloads without a login: one GeoPackage per municipality (`kommun/lämningar_kommun_<name>.gpkg`, 2 to 10 MB), per county (`lan/`, 60 to 290 MB) and for the whole country (`lämningar_sverige.gpkg`, 2.3 GB). The files are made again every night, so their date changes daily. The files were probed by hand on 30 November 2026.

The map area gives no municipality. The open sources of municipality borders that were examined need an account or lack the layer: Lantmäteriet's "Kommun, län och rike" is an order at Geotorget (a fourth product), the open WFS of Statistics Sweden has no municipality layer, and the register of protected areas carries a municipality name per area but no border.

## Decision

- **One source, `lamningar`**, in `crates/adapters/se/src/monuments.rs`, filling the section Monuments. `pub.raa.se` joins the manifest's `[net] hosts`, and the manifest revision becomes 3.
- **The municipality of a map area comes from a table of cells, not from a border.** `crates/adapters/se/data/lamningar-cells.txt` lists, for each of the 290 municipality files, the 5 km cells of EPSG:3006 that hold the box of at least one remain of the file (`make_lamningar_cells.py` reads the R-tree tables of the files themselves). The fetch asks the files whose cells meet the map box, at most 12. No border is needed, a remain lies in a cell of the file it is in by construction, and the table is 50 KB. The price is that a remain registered after the table was made, in a cell where its municipality had no remain, is not found; the source says so in its `gaps`. The table is made again with the script, in a maintenance step when the data are refreshed; it names its date in its first line. A map box over more than 12 municipalities is an error that names the number.
- **Not the county files.** They hold 60 to 290 MB and would need the county of the map area, which is the same question; and the file of the whole country is over the 1 GiB the GeoPackage reader reads (ADR 0205).
- **The files are kept in the download cache** (`permits`), named `<file>-<YYYYMMDD>.gpkg` by the date of the server (`Last-Modified`), and a newer date replaces the copy. A server that gives no date keeps the newest copy in use. The first map in a place downloads 5 to 10 MB per municipality; the nightly renewal means a second map on another day downloads them again.
- **What is read.** The tables `lamning` (attributes) and `point`, `linestring`, `polygon` (shapes in EPSG:3006, tied by `lamning_uuid`) with the reader of ADR 0205. A remain is listed when its assessment (`antikvariskbedomning`) is `Fornlämning` (protected by 2 kap. of the Heritage Conservation Act), `Möjlig fornlämning` (needs further investigation) or `Övrig kulturhistorisk lämning` (does not meet the requirements of the Act but has a value of cultural history), and its registration status is "Bekräftad i fält" (confirmed on the spot). The product description (30 September 2025) gives "Ingen antikvarisk bedömning" to what is destroyed, fully investigated, removed, wrongly registered, merged or unconfirmed, and "Ej kulturhistorisk lämning" to natural formations that look like a remain; the notes leave out both, and the status check is a second guard. A remain has one finding with one shape: the polygons if there are any, else the lines, else the points (a remain with a polygon and a point is a polygon), and it is kept when one of its parts touches the map box. The notes count the findings by assessment and link each remain to its page of the register (`https://pub.raa.se/visa/objekt/lamning/<uuid>`); the id is checked to be hexadecimal digits and dashes before it becomes part of an address.
- **Hint `permits-hint-monuments-se`**, in all 21 languages (English, German and Swedish by hand, the 18 others drafted by machine and unreviewed, as agreed in ADR 0175). It cites only what was read in the text of the Heritage Conservation Act (Kulturmiljölagen, SFS 1988:950) on riksdagen.se on 30 November 2026: 2 kap. 1 § (ancient monuments are protected by the Act), 6 § (without a permit it is forbidden to disturb, remove, excavate, cover or, by building, planting or otherwise, alter or damage one), 2 § (the monument includes the area it needs; the county administrative board decides its borders) and 12 § (the permit is applied for at the county administrative board). The hint repeats the register's own sentence that its descriptions are not quality-assured and can be missing, wrong or out of date. It is a hint, not legal advice.
- **Fixtures.** `crates/adapters/se/tests/fixtures/lamningar.gpkg` is synthetic, made by `make_lamningar.py`: invented ids, types and squares in the tables of the real files. The real files were read once by hand (and by the ignored test `live_the_monuments_answer_stockholm`) to check the headers of the geometries.

## Not built, and why

- **Administrative units and a hint on forest owners or roads.** No open source of borders without an account was found; they stay open. With such a source, the cell table could give way to the true municipality of the map.
- **Lines and points as extra findings.** One finding per remain keeps the counts honest; the cost is that a remain with a polygon and a distant point is placed by its polygon.
- **The layer of position uncertainty (`lägesosäkerhet`).** The notes do not use it.

## Licence

The product description of the register ("Kulturhistoriska lämningar. Produktbeskrivning", 30 September 2025, section "Användningsvillkor") says: "Datasetet omfattas inte av upphovsrätt och är fritt att använda (Public Domain), men ange gärna Riksantikvarieämbetet som källa. Vid vidare spridning av informationen bör källa och datum alltid anges, eftersom informationen i kulturmiljöregistret kontinuerligt uppdateras." The credit is "Källa: Riksantikvarieämbetet (Public Domain)"; the notes carry the date of the fetch as for every source.
