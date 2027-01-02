# freemapper for AI agents

This file tells an AI agent how to install freemapper and how to use it for a person who wants an orienteering
map. It ships in every release archive next to the program. People read the website <https://freemapper.de>, [README.md](README.md) (English) or
[README.de.md](README.de.md) (German); the [user manual](docs/manual/en.md) has the details.

freemapper makes a starter project for an orienteering map from official geodata of a German state or another
supported country and from OpenStreetMap: a georeferenced OpenOrienteering Mapper map (`.omap`) with buildings, paved areas, paths and other
reliable objects already drawn, templates (orthophoto, hillshade, slope, local relief, nDSM), nine candidate layers
to check, and on request an OCAD starting point, printable PDFs, a training map to print and run on as it is, and permit
notes (who is in charge of the area, a hint, not legal advice). Map kinds: `schoolyard` (1:1000), `sprint` (ISSprOM
2019, any scale from 1:500 to 1:8000, usually 1:4000) and `forest` (ISOM 2017-2, any scale from 1:5000 to 1:25000, usually 1:15000; the OSM paths on the map, for a quick
training in a small forest). Every kind offers foot orienteering (default) or `--sport mtbo`.
MTBO uses ISMTBOM 2022 riding symbols, requires terrain and puts ways with uncertain riding or
access in `templates/candidates-paths.omap`. Each sport and kind has an independent default scale
override. See [MTBO maps](docs/manual/en.md#mtbo-maps).

Supported states: Brandenburg, Berlin, Saxony, Saxony-Anhalt, Hamburg, Hesse, Schleswig-Holstein,
Mecklenburg-Vorpommern, North Rhine-Westphalia, Lower Saxony, Rhineland-Palatinate,
Saarland, Baden-Württemberg, Bremen, Bavaria and Thuringia. Thuringia has terrain model and surface model (DGM1 and DOM1) from the open-data host of the state, each tile from the survey of 2020 to 2025 or else the one of 2014 to 2019 (a map with tiles of both says so in the `warning:` line `the heights of this map area come from two surveys of the TLBG: …`, which names the tiles of the older one; pass it on), 5 to 8 MB per tile and model; it had none until 2026-12-29, so older notes about "no terrain" there are out of date. Poland is usable: terrain model, contours,
orthophoto, buildings and land use from GUGiK (the cadastre EGiB, BDOT10k where it gives nothing), permit notes from GDOŚ, the State Forests, the boundary register (voivodeship, powiat and gmina) and the monument registers of the NID (immovable, archaeological and the Pomniki historii), and the area must lie wholly in Poland. Sweden is usable: terrain model, contours, laser point clouds (vegetation and nDSM), orthophoto and buildings from Lantmäteriet, land cover (Marktäcke), paths from OpenStreetMap; permit notes name the protected areas of the Naturvårdsverket and the monuments of the Riksantikvarieämbetet (no administrative units yet); it needs a free Geotorget account that has ordered Markhöjdmodell Nedladdning, Laserdata Skog, Marktäcke, Byggnad and Ortofoto Nedladdning (without the last two the run warns and takes the buildings from OpenStreetMap, and the map has no orthophoto; pass the warning on), whose e-mail address and password are in the environment variables `FREEMAPPER_LM_USER` and `FREEMAPPER_LM_PASSWORD` (set them only when the person gives them; never write them into a file, a message or a request), and the area must lie wholly in Sweden. Byggnad and Ortofoto carry a restriction on publication: when the person wants to pass the map on or publish it, add `--open-sources-only` (MCP `open_sources_only`), which takes the buildings from OpenStreetMap and makes the map without an orthophoto. Czechia is usable: terrain model, contours, surface model and orthophoto from ČÚZK, buildings from RÚIAN and land use from ZABAGED, permit notes from the AOPK (protected areas and objects), RÚIAN (kraj, okres, ORP, obec) and the NPÚ (monuments), and the area must lie wholly in Czechia. Switzerland is usable: terrain model, surface model and orthophoto from swisstopo (open, no key), the land cover from swissTLM3D (rock, scree and boulder fields as map objects, rock faces of the terrain cut out; the first map in a half of the country downloads 0.4 to 0.6 GB and unpacks 1 to 1.5 GB into the cache), the buildings from swissTLM3D, laser point clouds of swissSURFACE3D for the vegetation of forest maps (about 140 MB per km² downloaded, converted to UTM 32 in the cache), paths from OpenStreetMap, permit notes from the federal geoportal (the BAFU's federal inventories, parks, forest and game reserves and wildlife quiet zones, the canton and municipality from swisstopo, and the cultural property of national importance), and the area must lie wholly in Switzerland or Liechtenstein (its paths come from its own 3.5 MB OSM extract). Austria is usable: terrain model and surface model from the BEV (open, no key), the orthophoto from the tiles of basemap.at (white where it has none, with a `warning:` that names the share), the buildings of Tirol and Vienna from the services of the two states (elsewhere from the map service of the BEV), paths and land use from OpenStreetMap, permit notes from the Umweltbundesamt (protected areas of the states) and Statistik Austria (state, district and municipality), and a hint on monuments that says no source gives their position, and the area must lie wholly in Austria. Tell the user before you start if the place lies outside these states.

France is usable for metropolitan France and Corsica (no overseas territories): terrain and surface model (LiDAR
HD), orthophoto, buildings and land use from IGN (open, no key), LiDAR HD point clouds for the vegetation
(on by default; of each 1 km tile only the part under the map is downloaded, about 170 to 300 MB per km², and converted into the UTM zone of the map in the cache), paths from the regional OpenStreetMap extract (35 to
535 MB). Where LiDAR HD is missing, a `warning:` line names the share of the area whose heights come from the general
elevation model; pass it on. Permit notes come from the INPN (protected areas), the ONF (public forests), the Géoportail de l'Urbanisme (monuments and sites, incomplete; Mérimée has no service with positions) and IGN (region, department, commune), all through `data.geopf.fr`, and the area must lie
wholly in France. IGN pixelates sensitive military sites in the orthophoto; that is the data, not a fault.

Spain is usable for mainland Spain, the Balearic and the Canary Islands (no Ceuta or Melilla): terrain model
and orthophoto (PNOA) from IGN (open, no key), buildings from the national or regional INSPIRE cadastre, paths and land use
from the regional OpenStreetMap extract (15 to 275 MB; the Canary Islands 58 MB, maps there in UTM 28N). The automatic terrain model has 5 m cells; when it is used, the download says so in a
`warning:` line (contours, hillshade and slope are coarser, small banks and knolls are lost); pass it on. There is
an optional 2 m terrain model (MDT02) and surface model (MDS02, for the nDSM). The portal of the CNIG asks for a CAPTCHA,
so only the user can download these files, in the browser. The run lists the missing files, their sizes, links and
the folders `<cache>/spain/mdt02/` and `<cache>/spain/mds02/` in `terrain-tiles.md`; the MCP `estimate_download` tool
lists them too. Pass on the list and let the user decide. The next online run uses every file at hand where it lies;
the 5 m model fills the rest of the terrain, and a `warning:` names its share. When the CNIG gives no file list, a
`warning:` says so and the files at hand and the stored 2 m heights stay in use. Files in the project folder
`data/second-coverage/`, which older versions named, still count.
The cadastre answers only 300 m squares at two requests a second: a 4 km × 4 km area
takes close to 200 requests and several minutes, so give the run a long timeout. Squares without an answer give a
`warning:` with their share. Buildings in Navarre, Araba/Álava, Gipuzkoa and Bizkaia come from their regional cadastres.
If a required cadastre service cannot be read, the run warns and takes the buildings from OpenStreetMap. No point clouds and no
permit notes yet (`permits` refuses an area in Spain), and the area must lie wholly in Spain.

Portugal is usable for the mainland (no Azores or Madeira), maps in UTM 29N: orthophoto (Ortos 2025, 25 cm) and
land cover (COS 2025) from the DGT (open, no key), buildings and paths from the OpenStreetMap extract of the country
(about 430 MB). The terrain is the DGT LiDAR 2024 MDT-2m in 1 km tiles of about 1 MB, which only a person can
download, in the browser, after logging in with a free account at the DGT data centre. freemapper never asks for or
stores these credentials, and you cannot download the tiles for the person either. The first `fetch` or `run`
stores the orthophoto and stops with exit code 1 and an error that starts `the terrain model MDT-2m (DGT) needs a
login to download`: it lists each missing tile with its link and the tile folder `<cache>/portugal/mdt-2m/`, and
`terrain-tiles.md` in the project holds the same list. Pass the list on. Each link downloads its tile in a browser that is logged
in at <https://cdd.dgterritorio.gov.pt>; without the login it leads to the login page. The files go
into that folder as `<id>.tif` or `<id>_v01.tif`. Wait until the person says the files are in the folder, then run
again. Through MCP, `estimate_download` counts the tiles still missing and the failed job carries the same list. No
surface model, no point clouds and no permit notes (`permits` refuses an area in Portugal), and the area must lie
wholly in Portugal; an area near the Spanish border touches both countries and is refused.

Trentino (Italy) is usable for schoolyard, sprint and forest maps, maps in UTM 32N: terrain and surface model (LiDAR of
2014, read at 1 m) and orthophoto (2015) of the province (open, no key), buildings, paths and land use from the OpenStreetMap
extract of north-eastern Italy (about 630 MB on the first map). The models come as files of 500 m, about 32 MB per km² and
model, so give the first run of a large area a long timeout. Buildings and woodland changed since 2014 and 2015 are missing
from the height models and the orthophoto. Laser point clouds of the same flight give the vegetation (about 40 MB per km²). Permit notes name the Natura 2000
sites, parks and provincial reserves, the protected buildings and sites and the municipalities of the province (no key,
CC BY 4.0; not every constraint is mapped yet), and the area must lie wholly in Trentino. The [source reference](docs/regions/italy-reference.md)
names the services.

South Tyrol (Italy) is usable for schoolyard, sprint and forest maps, maps in UTM 32N: terrain and surface model of the
province (WCS, CC0) and orthophoto of 2023 (CC BY 4.0), no key; buildings, paths and land use from the OpenStreetMap
extract of north-eastern Italy (about 630 MB on the first map). The models have 0.5 m cells in settled areas only;
elsewhere 2.5 m cells are used and a `warning:` line names the share, pass it on. No point clouds yet. Permit notes
name the Natura 2000 sites, parks, biotopes, natural monuments, landscape protection, drinking water zones, cultural
property and municipalities of the province (`geoservices1.civis.bz.it`, no key, CC0; not the owners of forest), and the area must lie wholly in South Tyrol. The
[source reference](docs/regions/italy-reference.md) names the services.

Emilia-Romagna (Italy) is usable for schoolyard, sprint and forest maps, maps in UTM 32N: terrain (0.5 m LiDAR of the
region, read at 1 m) and orthophoto of the region (open, no key), buildings, paths and land use from the OpenStreetMap
extract of north-eastern Italy (about 630 MB on the first map). Where the 0.5 m surveys are missing (about a third of the
region), the heights come from the 5 m model and a `warning:` line names the share; pass it on. The orthophoto comes
from the open flights; a `warning:` line names the share without one, and where none covers the map (Ferrara, for one)
there is no orthophoto template. No surface model, no point clouds and no permit notes (`permits` refuses an area there),
and the area must lie wholly in Emilia-Romagna. The server refuses connections for a while after many requests; try
again later then. The [source reference](docs/regions/italy-reference.md) names the services.

The Netherlands are usable for the European part (no Caribbean islands), maps in UTM 31N: terrain and surface model
(AHN, 0.5 m, read onto a 1 m grid; the holes under buildings are filled up to 50 m), orthophoto, buildings (BAG) and
land use and roads (BGT) from PDOK (open, no key), paths from the OpenStreetMap extract of the country (about 1.35 GB
on the first map), laser point clouds of the AHN for the vegetation (the Potree octrees on `basisdata.nl`, which sends
every file on to `fsn1.your-objectstorage.com`; about 560 MB are read per km² and a map of a town needs minutes, so give
the run a long timeout; about 40 MB per km² stay in the cache). Permit notes name the Natura 2000 areas of the RVO, the national monuments and protected townscapes of the RCE and the provinces and municipalities of the CBS, all from PDOK; the area must lie wholly in the Netherlands. A map in Germany at the border asks the Dutch cadastre too, and its rasters end at
the border. The [source reference](docs/regions/netherlands-reference.md) names the services.

Denmark is usable for the mainland and the islands, maps in UTM 32N: terrain and surface model (DHM, read onto a
1 m grid), the orthophoto (12.5 cm), the buildings and the land use (GeoDanmark Vektor, no building use) from
Datafordeler, paths from the OpenStreetMap extract of the country (500 MB); without an answer of the building service
the buildings come from OpenStreetMap with a `warning:` line. It needs a free Datafordeler API key in the environment variable `FREEMAPPER_DK_TOKEN` (set it only when the
person gives it; never write it into a file, a message or a request); without it the run stops at the orthophoto with an
error that names the variable. A new key counts only after about 15 minutes and at first not on every server, so a `401`
“Unrecognized Authentication key” right after it was made is no fault: run again after a few minutes. No point clouds yet. Permit notes name the Natura 2000
areas of the Miljøstyrelsen and the protected ancient monuments of the Slots- og Kulturstyrelsen (no key; no municipalities yet), and the area must lie wholly in Denmark. The
[source reference](docs/regions/denmark-reference.md) names the services.

Finland is usable, maps in UTM 35N (the projection of ETRS-TM35FIN): the terrain model (2 m, read onto a 1 m grid)
and the orthophoto (25 cm), the buildings and the land use (no forest areas: the wood comes from OpenStreetMap) from the National Land Survey
(Maanmittauslaitos), paths from the OpenStreetMap extract of the country (780 MB); without an answer of the building service
the buildings come from OpenStreetMap with a `warning:` line. It needs a free NLS API key in the environment variable
`FREEMAPPER_FI_TOKEN` (made in the service My Account of maanmittauslaitos.fi; set it only when the person gives it;
never write it into a file, a message or a request); without it the run stops at the orthophoto with an error that
names the variable. Laser point clouds (LAZ by map sheet of 3 km, about 5 MB per km², for the vegetation) come from the same service. No surface model: the highest laser point per cell stands for it, so the nDSM comes from the point clouds (none with `vegetation=off`). Permit notes name the Natura 2000 areas, the nature reserves and the wilderness areas of Syke and the protected heritage of the Museovirasto (no key; the municipalities, the owners of forest and the heritage protected by a plan are not in them),
and the area must lie wholly in Finland. The [source reference](docs/regions/finland-reference.md) names the
services.
Estonia is usable, maps in UTM 35N: the terrain and surface model (1 m), the orthophoto, the buildings and the land
use (the Estonian Topographic Database ETAK) of the Land and Spatial Development Board (Maa- ja Ruumiamet, open, no
key), paths from the OpenStreetMap extract of the country (about 130 MB on the first map). In built-up areas the
orthophoto is a sheet of 1 km (20 to 55 MB), elsewhere a sheet of 5 km (170 to 350 MB; `estimate_download` always names
the large one, so say that it is the most). Where the geoportal answers no data for a sheet, a `warning:` line names the
share; pass it on. Laser point clouds for the vegetation (on by default) are the newest spring flight without leaves,
one file per km² of about 20 to 60 MB, converted to UTM 35 in the cache. Permit notes name the protected areas of EELIS,
the cultural monuments of the National Heritage Board (their protection zones are not listed) and the county and
municipality (`gsavalik.envir.ee`, no key, CC BY 4.0), and the area must lie wholly in Estonia. The licence asks to pass its address on with the data
(<https://geoportaal.maaruum.ee/opendata-licence>, in `ATTRIBUTION.txt`). The
[source reference](docs/regions/estonia-reference.md) names the services.

Norway is usable, maps in UTM 32N, 33N, 34N or 35N by the map centre: terrain and surface model from Kartverket (Geonorge WCS, 0.25 m read onto a 1 m grid, open, no key), buildings, paths and land use from the OpenStreetMap extract of the country (about 1.4 GB on the first map). There is no orthophoto: Norge i bilder needs a GeoID account, which a private person cannot get, so the run warns (`there is no orthophoto for this map area …`); pass it on. Where Kartverket has no laser data the heights are missing; an area with none at all stops with an error that names the model. No point clouds yet. Permit notes name the protected areas of the Miljødirektoratet (`kart.miljodirektoratet.no`, no key, NLOD 2.0) and the county and municipality from Kartverket (`wfs.geonorge.no`, CC BY 4.0); they always carry a hint on monuments, because the monuments of the Riksantikvaren may not be passed on without its written permission, so no source gives their position. The area must lie wholly in Norway. The [source reference](docs/regions/norway-reference.md) names the services.

Belgium is usable for schoolyard, sprint and forest maps, maps in UTM 31N. It has three regions with services of their own: Flanders (terrain and surface model DHMV II 1 m, orthophoto, buildings GRB from Digitaal Vlaanderen), Brussels (terrain 1 m, orthophoto 5 cm and buildings from UrbIS, no surface model) and Wallonia (orthophoto and buildings PICC from the SPW). Paths and land use come from the OpenStreetMap extract of the country (about 0.7 GB). The terrain of Wallonia (MNT 2021-2022, 50 cm) only a person can download: the SPW gives it out as files by area in the basket of the Géoportail or as province ZIPs of 12 to 56 GB. The first `fetch` or `run` there stores the orthophoto and stops with exit code 1 and an error that starts `No GeoTIFF file is in`; it names the area (Lambert 2008 and degrees), the page and the folder `<cache>/belgium/mnt-wallonia/`. Pass that on, wait until the person says the files are in the folder, then run again. An area across two regions is read from each: heights and orthophoto of every region put together, the seam up to 2.5 m beside the border, no surface model and so no nDSM (a warning says it), and the Walloon files must cover the Walloon part. Laser point clouds (DHMV II, about 30 MB per 500 m tile, converted to UTM 31 in the cache) only in Flanders and off by default: their metadata allow use only for tasks of the public good after a registration, so they are fetched only when the person sets `FREEMAPPER_BE_LIDAR=1` (set it only when the person asks, and say that they answer for the licence). Permit notes name, per region the area touches, the municipality and province, the Natura 2000 areas, nature reserves and parks and the protected heritage (Digitaal Vlaanderen, ANB and Onroerend Erfgoed; UrbIS, Bruxelles Environnement and urban.brussels; the SPW; no key); the SPW terms allow a static document and forbid passing the data on through a web service; the owners of forest are not in the data. The [source reference](docs/regions/belgium-reference.md) names the services.

Great Britain is usable for schoolyard, sprint and forest maps in England, Scotland and Wales. Buildings, paths
and land use come from regional OpenStreetMap extracts from Geofabrik. The terrain is the Environment Agency 1 m LiDAR in
England, the Welsh Government 1 m LiDAR in Wales and in Scotland the LiDAR surveys of the Scottish remote sensing portal (0.5 m where published, else 1 m).
Where a map, or a part of it, has no LiDAR it uses the 50 m OS Terrain 50 archive (about 162 MB, downloaded once into the
cache) and names the share in a `warning:` line; pass it on. There is no orthophoto. The area must lie wholly in Great Britain. Permit notes list local authorities
from the Office for National Statistics, Sites of Special Scientific Interest from Natural England, Natural Resources
Wales and NatureScot, and Scheduled Monuments and Listed Buildings from Historic England, Cadw and Historic Environment Scotland. The
[source reference](docs/regions/great-britain-reference.md) names their services.

Northern Ireland is usable for schoolyard, sprint and forest maps. Buildings, paths and land use come from the
Geofabrik extract of Ireland and Northern Ireland (about 400 MB on the first map). The terrain is the OSNI Open Data
50 m DTM (one ZIP of 37 MB, downloaded once and kept in the cache as a grid of about 41 MB) and, where it was flown
(along many rivers, Belfast, the shores of Lough Neagh), the 1 m LiDAR DTM and DSM of OpenDataNI: only the 1 km tiles
under the map are read from the large ZIPs by range requests, and `estimate_download` names them. A map wholly off the
LiDAR says so in the `warning:` line `the heights of Northern Ireland come from the OSNI 50 m DTM …`; a map partly on
it names the share with only coarse heights (`… % of the map area has no LiDAR of Northern Ireland …`). Pass either
on, and say that a forest map with coarse heights shows only the broad shape of the ground. There is no orthophoto.
Permit notes name the council (ONS boundaries), the ASSI, SAC and SPA of the NIEA (ArcGIS services of DAERA), Ramsar
sites and nature reserves (two files of OpenDataNI from August 2020, 5.5 MB together, kept in the cache for 30 days)
and the scheduled monument areas and listed buildings of the Department for Communities. No open source shows the land
of the Forest Service, so the notes say to ask it when the map holds forest. The area must lie wholly in Northern
Ireland. The [source reference](docs/regions/northern-ireland-reference.md) names the services and their gaps.

## Install

freemapper is one executable without an installer and without dependencies. Do not build it from source unless
the user asks; the release archives are ready to run.

1. Find the newest version: `https://api.github.com/repos/HenryJobst/freemapper/releases/latest` returns JSON with
   `tag_name`, for example `v0.42.0`. The release page is
   <https://github.com/HenryJobst/freemapper/releases/latest>.
2. Pick the archive for the system. The name is `freemapper-<tag>-<platform>` plus the extension:

   | System (`uname -s` / `uname -m`) | Platform | Archive |
   |---|---|---|
   | macOS, `arm64` (Apple chip) | `macos-arm64` | `.tar.gz` |
   | macOS, `x86_64` (Intel) | `macos-x86_64` | `.tar.gz` |
   | Linux, `x86_64` | `linux-x86_64` | `.tar.gz` |
   | Linux, `aarch64` | `linux-arm64` | `.tar.gz` |
   | Windows, x64 | `windows-x86_64` | `.zip` |

   Each archive has a `<archive>.sha256` next to it. The Linux builds are static (musl) and run on any
   distribution. The release also holds `freemapper-<tag>-<platform>.gz` and `freemapper-update.json` with its
   `.minisig`; they are for `freemapper update`, not for the first install.
3. Download, check and unpack. macOS and Linux, for example in `~/Applications` or `~/opt`:

   ```sh
   tag=v0.42.0; platform=macos-arm64
   base="https://github.com/HenryJobst/freemapper/releases/download/$tag"
   curl -fLO "$base/freemapper-$tag-$platform.tar.gz"
   curl -fLO "$base/freemapper-$tag-$platform.tar.gz.sha256"
   shasum -a 256 -c "freemapper-$tag-$platform.tar.gz.sha256"   # Linux: sha256sum -c
   tar -xzf "freemapper-$tag-$platform.tar.gz"
   ```

   Windows (PowerShell):

   ```powershell
   $tag = "v0.42.0"; $name = "freemapper-$tag-windows-x86_64.zip"
   $base = "https://github.com/HenryJobst/freemapper/releases/download/$tag"
   Invoke-WebRequest "$base/$name" -OutFile $name
   Invoke-WebRequest "$base/$name.sha256" -OutFile "$name.sha256"
   (Get-FileHash $name -Algorithm SHA256).Hash.ToLower()   # compare with the first word of the .sha256 file
   Expand-Archive $name -DestinationPath .
   ```

4. The archive unpacks to a folder `freemapper-<tag>-<platform>/` with `freemapper` (Windows: `freemapper.exe`),
   the READMEs, `LICENSE`, this file and `docs/manual/`. The program is not signed:
   - macOS refuses to start it until the quarantine flag is gone:
     `xattr -d com.apple.quarantine freemapper-<tag>-<platform>/freemapper`. Tell the user you did this and why.
   - Linux: `chmod +x freemapper` if the executable bit got lost.
   - Windows may show "Windows protected your PC" on the first start. `Unblock-File $name` before
     `Expand-Archive` avoids it; otherwise the user confirms with *More info* > *Run anyway*.
5. Check: `<folder>/freemapper --version` prints `freemapper <version>`.

Remember the absolute path of the executable; the MCP registration needs it.

To update, run `<path>/freemapper update --yes` after the person agreed. It replaces the program at the same
path, so the MCP registration stays valid; restart the MCP server afterwards (see "Use it through MCP"). It
installs only a release whose signature checks out, keeps the old program as `freemapper.previous`
(`freemapper.previous.exe` on Windows), and `freemapper update --rollback` brings it back. Versions 0.11.0 and
older have no `update` command: unpack the newest archive as above, once, and point the registration at the new
path if it changed. A program built from source answers `update` with how to update it with git and cargo
instead. Projects and the download cache stay valid either way.

Do not add the user's e-mail address, name or other personal data to any request, file name, project title or
setting. freemapper itself sends only a fixed `User-Agent` that names the program and its repository. The one exception is the
button "Open in Gratic" on the area page and in the window: it sends the base map and the candidate
layers to the map editor gratic.app, after the person
clicked it and accepted in the browser with an account there. Only the person does that; there is no command or MCP tool for it.

## Use it from the command line (preferred)

If you can run commands on the person's computer (Claude Code, Codex and similar), use the command line. One
`freemapper run` call blocks until the map is written; through MCP you start a job and poll it, and every poll is a
turn that costs tokens. Use MCP only when you cannot run commands (see the next section).

`freemapper --help` lists the commands, `freemapper <command> --help` their switches. Pass `--lang en` when you
parse the output; this file quotes the English texts.

On Windows, a call without any argument on a console (a double click on `freemapper.exe`, or a bare `freemapper` in a
terminal) is the same as `select Documents\freemapper\karte-<date>`: it opens the area page and does not print the help. Always pass
a command and `--help` when you want the help. A person who double-clicks the program gets the area page; tell them to use PowerShell for
all other commands.
On macOS a double click in the Finder does the same, with the folder `Documents/freemapper/karte-<date>`: it is a call
by the full path from the home folder without any argument. A bare `freemapper` found through `PATH` prints the help.

```sh
freemapper init <dir> --place "Clara-Zetkin-Schule Strausberg" --kind schoolyard --title "Clara-Zetkin-Schule"
freemapper run <dir> --pdf
```

| Command | Purpose |
|---|---|
| `find <query>` | Lists up to 5 OpenStreetMap places for a name, areas first, one per line with its id (`way/<id>`, `relation/<id>`), and ends with the `init --osm` command for the first area. A place marked `no area` cannot be a map area. `--json` prints the array of MCP `find_place` instead. Nothing found exits with 1, but with `--json` it prints `[]` and exits with 0. |
| `init <dir>` with `--geojson <file>`, `--osm way/<id>` (plus `--part <n>`) or `--place <name>` | Creates the project. `--kind schoolyard\|sprint\|forest`, `--sport foot\|mtbo`, `--scale`, `--accept-unusual-scale` (confirms a scale in the range of the kind that is not a usual one), `--title`. The GeoJSON file holds one polygon in EPSG:4326, coordinates as `[longitude, latitude]`: a bare geometry, a feature or a feature collection (the first polygon counts). Map area plus buffer may be at most 4000 m on each side by default; `FREEMAPPER_MAX_AREA_SIDE_M` (metres) raises it and `FREEMAPPER_MAX_IMAGE_MIB` (default 4096, `0`: no cap) is the memory the orthophoto may take to decode. Memory grows with the square of the side (7 km × 7 km: about 3.5 GB for the orthophoto alone), so raise both together and only on a computer with the memory, and tell the person before a run. |
| `select <dir>` | Opens the area page in the browser for the user. When a newer release exists, the page asks the person in a dialog whether to update; the program then starts again with the same arguments and a new address. `--no-browser` only prints the address. `--training` ticks the box "Training map" on the page. Only a person can draw on this page. When the person described the area in words (streets, a part of a park), you do not need it: write the polygon yourself and use `init --geojson` (see Workflow, step 2). |
| `run <dir>` | `fetch`, `derive` and `export` in one go. |
| `fetch <dir>` | Downloads into the shared cache. `--offline` uses the cache only. |
| `derive <dir>` | Computes templates and contours. |
| `export <dir>` | Writes the map (also `--training`). `--force` replaces an existing map (old one as `.bak`). |
| `permits <dir>` | Writes the permit notes `permits.md` and `permits.json`: administrative units, protected areas and operators of the map area, and whom that usually means asking. Asks `geodienste.bfn.de` and `sgx.geodatenzentrum.de` and, where the state of the map area has open services of its own (Berlin, Hamburg, Brandenburg, North Rhine-Westphalia, Saarland, Hesse, Schleswig-Holstein, Saxony; the [manual](docs/manual/en.md#12-permit-notes) lists the hosts), those through the adapter of the state and its host rules; in North Rhine-Westphalia that downloads three files of about 32 MB together, in Brandenburg one of about 4 MB, once: they stay in the cache and are downloaded again only when the server has a newer one. In Saxony it asks the map services of Sachsenforst at up to 25 points of the map; the notes then call the shares estimates. In Bavaria, Lower Saxony, Bremen, Mecklenburg-Vorpommern, Rhineland-Palatinate, Saxony-Anhalt and Saxony it also asks `geoportal.bafg.de` for the water protection areas the states report to the BfG, in Baden-Württemberg the LUBW (`rips-gdi.lubw.baden-wuerttemberg.de`). Monuments come from the monument offices of eleven states; the manual lists their hosts. In Poland (`sdi.gdos.gov.pl`, `mapy.geoportal.gov.pl`, `usluga.zabytek.gov.pl`), Czechia (`gis.nature.cz`, `ags.cuzk.gov.cz`, `geoportal.npu.cz`), Sweden (`geodata.naturvardsverket.se`, `pub.raa.se`) Switzerland (`api3.geo.admin.ch`) Austria (`dservices7.arcgis.com`, `www.statistik.at`), France (`data.geopf.fr`), the Netherlands (`service.pdok.nl`) and Denmark (`arealeditering-dist-geo.miljoeportal.dk`, `www.kulturarv.dk`), Norway (`kart.miljodirektoratet.no`, `wfs.geonorge.no`), Belgium (`geo.api.vlaanderen.be`, `www.mercator.vlaanderen.be`, `geoservices-vector.irisnet.be`, `ows.environnement.brussels`, `gis.urban.brussels`, `geoservices.wallonie.be`), Finland (`paikkatiedot.ymparisto.fi`, `geoserver.museovirasto.fi`) and Northern Ireland (`services1.arcgis.com`, `services-eu1.arcgis.com`, `services2.arcgis.com`, `admin.opendatani.gov.uk`) and Estonia (`gsavalik.envir.ee`) and Trentino (`siatservices.provincia.tn.it`, `siat.provincia.tn.it`) and South Tyrol (`geoservices1.civis.bz.it`) it asks the services of the country instead of the German ones and refuses nothing else; the notes name no German authority there. In Schleswig-Holstein that is one file of about 52 MB, kept in the cache. It reads the OSM extract already cached (it downloads none). `--offline` reads only what an earlier run stored in `data/permits/`. Exit code 0 when the notes are written, also when a source is left out (a `warning:` line names it); 1 when no source could be read or the folder is held by another run. Takes about half a minute. |
| `share <dir>` | Offers a project to an Android tablet in the local network and takes the changed files back, until Ctrl+C. Opens a page with a QR code, address and code for the person (`--no-browser`: only prints them); `--address <ip>` picks another address of this computer. It runs until it is stopped, so start it in the background, only when the person asks, and stop it when they say everything is back. Each return is kept in `returns/`; a map that changed on the computer meanwhile is not replaced, the tablet's lies beside it as `<name>-tablet-<time>.omap`: tell the person, who joins the two in OOM. Never delete `returns/`, and do not run `run --force` after the person worked on the map in the terrain. There is no MCP tool for it. |
| `update` | Installs the newest freemapper release over this program. `--check` only checks, `--yes` installs without asking (needed without a terminal, so always for you), `--version <x.y.z>` picks a release, `--rollback` goes back to the replaced version, `--mode notify\|install\|off` stores what the daily check does. |
| `adapters allow-host <adapter> <host>` | Allows a built-in state one more host, after a message said its adapter does not name that host. Only after the person agreed (see Troubleshooting). The hosts are in `allowed-hosts.toml` of the person's configuration folder. |
| `adapters disallow-host <adapter> <host>` | Takes back a host that `allow-host` allowed. |
| `adapters probe` | Asks every service the built-in states name once (a HEAD for files, the capabilities for map services, one feature for OGC APIs) and prints for each `ok`, `slow`, `moved`, `unreachable` (no connection from where it runs, which says nothing about the service) or `error` with the time. `--json` prints `{"results": [{url, host, adapters, status, detail, millis}]}`. Exit code 0 also when a service fails. `--status <file>` reads last night's status (it may be missing) and prints the new one as JSON, with a service down after two bad nights in a row (ADR 0186). It is the nightly check of the project; run it only when the person asks, it makes about 400 requests. |
| `adapters list` | Lists the region adapters: the built-in states and those of the person's adapter folder, each with its source, revision, last check and the hosts it asks. `--project <dir>` also reads the folder `adapters` of a project. `--json` prints an object with `user_dir`, `adapters` (each with `id`, `names.en`, `names.de`, `provider`, `source`: `built-in`, `user` or `project`, `revision`, `last_verified`, `hosts`, `allowed_hosts`: the hosts the person allowed besides, and `overlaps`: the ids of the adapters on whose ground it lies) and `warnings` (each with `folder`, `skipped` and `findings` with `code`, `file`, `line`, `key`, `message`). |
| `adapters export <adapter> <dir>` | Writes the built-in adapter of a state as the folder `<dir>/<adapter>` (its `manifest.toml` and the files it names), to change an address that moved. Only after the person agreed; never into a folder that has files in it. See "Correcting an address" below. |
| `sources list [<adapter>]` | Lists the addresses of the manifests: adapter, path (`alkis.url`, `permits.wfs[0].url`, `orthophoto.endpoints.hm`, `net.hosts[1]`), address and where the manifest in force comes from (`built-in` or `user`). `--json` prints an array of `{adapter, path, url, source}`. Reads only. |
| `sources get <adapter> <path>` | Prints one address and nothing else; exit code 1 for an unknown adapter or path. |
| `sources set <adapter> <path> <url> [--add-host]` | Corrects one address in the person's own adapter folder (made from the built-in manifest when it is not there yet), after the whole manifest passed its check; nothing is written otherwise. An address on a host the manifest does not declare is refused unless `--add-host` adds the host. Only after the person agreed; show them the change first. See "Correcting an address" below. |
| `sources diff <adapter>` | Shows the addresses the person's folder changes against the built-in manifest. |
| `sources check <adapter> [--live --bbox …] [--json]` | `adapters check` on the person's folder of that adapter; same exit codes. |
| `sources schema [--json]` | The keys of a manifest that hold an address; with `--json` a JSON Schema. |
| `sources update [--mode on\|off] [--remove]` | Gets the signed list of corrections of addresses from GitHub (pre-release `sources`), checks its signature with the key of `update` and stores it; from the next start it corrects built-in manifests where a service moved. Only on request: `--mode on` turns on a daily check (default off), `--remove` deletes the stored list. A program built from source does not fetch it. Ask the person first. |
| `sources corrections [--json]` | Shows the stored list and what each correction does to this program: `applied`, `already-current`, `stale`, `unknown-adapter`, `unknown-path` or `refused` with the reason. Reads only. |
| `adapters check <dir>` | Checks the folder of one adapter without asking a server: whether it would load, with every finding. Exit code 0: passes, 1: findings, 2: could not run. `--live --bbox` also asks its services; only when the person asks for it. Details below the table. |

Output switches for `run` and `export`: `--ocad`, `--pdf`, `--pdf-candidates` (the check print), `--training`,
`--pdf-scale-bar`, `--pdf-sources auto|full|credit-only`, and with `--training` also `--view <view>`, repeatable: a further
training map `<name>-training-<view>.omap` with its PDF that leaves things out (`no-paths`, `brown-only`, `no-north-lines`,
`no:<codes>`, `only:<codes>`, combined with `+`; MCP: `training_views`). `--training` writes the training map `<name>-training.omap`
and `<name>-training.pdf`, with `--ocad` also `ocad/<name>-training.ocd`. `run` keeps an existing training map and
prints `Kept the training map <path>, so that a run does not overwrite one that was printed or passed on; delete it or
pass --force to renew it`, exit code 0; `export --training` fails on one with the "map already exists" error.
`--force` replaces it and the base map too, and keeps the old ones as `.bak`; an older backup with other content is
renamed to `.bak.1`, `.bak.2` and so on, so `.bak` is the newest and none is lost. freemapper builds the training map from the stored data and the content settings,
not from the `.omap`, so corrections made in OOM do not reach it. To renew only the training map, delete
`<name>-training.omap` (with `--ocad` also `ocad/<name>-training.ocd`) and call `run --training` again without
`--force`.
On `select`, `--training` only ticks the box of the area page. When the training map still has objects closer than the
norm's gap, a line `warning: the training map still has … mm (on paper) where objects keep too little gap; check it in
OOM` follows; pass it on. `run` also takes `--permits`: after the map it writes the permit notes as `permits` does; a
failure there is the warning `warning: the permit notes could not be written: …` and the exit code stays that of the
map run. `export` has no `--permits`. `init`, `export` and `run` also take `--content safe|balanced|full` (what goes
straight onto the map; default `balanced`: the objects of the cadastre and the registers) and `--content-set
<group>=map|candidates|off`, repeatable; the choice is saved in `freemapper.toml`. `init`, `derive` and `run` take
`--open-sources-only` (saved as `open_sources_only`; only sources without a restriction on publication: Sweden without Byggnad and Ortofoto, Flanders without point clouds; `--open-sources-only false` takes it back; MCP `open_sources_only` of `create_project` and `start_pipeline`; `init`, `fetch` and `run`), `--map-language de|en` (language of the margin texts, saved as `map_language`; `init` takes the program language, an older project stays German; MCP: `map_language` of `create_project` and `start_pipeline`) and `--contour-interval <metres>|auto` (saved in `freemapper.toml`, 0.25 to 100; `auto`: the map kind's, a forest map gets 2.5 m in
flat land and 10 m in steep land); the next derive traces the contours at it. When it picks 10 m, `derive` says so in
a line; `--contour-interval 5` keeps 5 m. They also take `--steep-slope <degrees>|auto` (saved as `steep_slope_deg` in
`freemapper.toml`, 15 to 80, default about 27): the slope from which terrain counts as steep when banks and cliffs are
looked for; in rock towns and gorges, where almost every slope is steep, 55 to 60 finds the walls one by one (manual,
chapter on forest maps). Likewise `--face-slope <degrees>|auto` (saved as `face_slope_deg`, 55 to 85, default 70): the
slope from which terrain is a rock face area (206); 65 gives more and larger areas, 75 only real walls. The MCP
parameters are `steep_slope` and `face_slope` (0: default) of `create_project` and `start_pipeline`. Where a state
has laser point clouds, `--green-thresholds <406,408,410[,407,409]>|auto` (percentages, default `20,35,50,35,56`,
saved as `green_thresholds_pct`, MCP `green_thresholds`) sets from which share of returns the vegetation candidates
turn green; lower values give more green. Change it only when the person asks or reports too much or too little green:
`derive`, then `export --force` (replaces the map; ask first), without a new download. All commands that download take `--cache-dir <folder>`.

`--photo-vegetation off|candidates|training` (`init`, `derive`, `run`; MCP `photo_vegetation` of `create_project` and
`start_pipeline`; saved in `freemapper.toml`, default `off`) has a model of the IGN estimate vegetation from the
orthophoto, on sprint maps only: wood 405, open land 401, vineyard 414. Ask the person before you turn it on, and
say what it costs: a model of 98 MB downloaded once into the cache, and more time and memory (a section of about
840 × 680 m: 92 s for the run, about 1.4 GB peak; more for larger areas). The model needs about 75 s per km² on an
Apple M1, about 20 minutes at the largest area (4 km × 4 km), and every `derive` (also in `run`) runs it again, so give
the call a long timeout or run it in the background. When OpenStreetMap has no residential land in the map area, a
`warning:` line says so; pass it on. `candidates` writes
`templates/candidates-photo.omap`; `training` also puts the areas on the training map; nothing goes onto the base map.
The areas are estimates to be checked: in the trial, vineyards and olive groves came out as open land, and private
gardens were painted where OpenStreetMap has no residential land. After turning it on for an existing project call
`run`; `derive` and `export` alone do not give the areas. A kept map does not list the layer and a
kept training map does not get the areas (see the [manual](docs/manual/en.md#vegetation-from-the-orthophoto)).

`adapters check <dir>` checks the folder of one adapter and asks no server: exit code 0 when it would load
(warnings or not), 1 with findings, 2 when the check cannot run. It holds the folder to the rules of the start,
so a folder with services of its own under the `provider` of a built-in adapter fails with
`adapter.provider-shared`. `--json` prints `passed`, `adapter`, `findings`
(each with `severity`, `code`, `file`, `line`, `key`, `message`), `live` and `live_warnings`. `--live --bbox
minLon,minLat,maxLon,maxLat` also fetches for that box from the servers the manifest names; run it only when the
person asks for it.

Correcting an address that moved, without a release (only after the person agreed, and show them the change
before you write it): the short way is `sources list <id>` to find the path, then `sources set <id> <path> <url>`
(add `--add-host` when the host is new, and say so to the person); it makes the folder, checks the manifest and
writes nothing that would not pass; then `sources diff <id>` and `adapters check <folder>`. The long way: `adapters export <id> <dir>` writes the folder of the built-in state; change the `url`
of the service that moved in its `manifest.toml` (and the host in `[net] hosts` if it is new); raise `revision`
only if the data of a map changes; run `adapters check <folder>`: the one warning `check.built-in-id` is
expected, every other finding is to be fixed; the person puts the folder into their adapter folder
(`adapters list --json` names it as `user_dir`), and from the next start it replaces the built-in adapter with
the warning `adapter.replaces-built-in`; `adapters list --json` then says `replaces_built_in: true`. Deleting the
folder takes the built-in adapter back. The replacement asks only the hosts of its own manifest and keeps its own
credit and licence, so do not change those without the person's say. The code of the state stays in force
beside the folder (a cadastre in code, the laser point clouds, register layers, permit sources, the download
estimate) and asks the addresses the folder names: in Bavaria the buildings and the land use follow
`orthophoto.endpoints.files`. Only what a manifest declares can be
changed. Addresses that sit in the code of a state cannot: the tile addresses of Saxony (the code reads their
share tokens from the tile index), the services of Berlin on `gdi.berlin.de` (cadastre, trees, street survey,
lighting, fountains, building heights, K5), the cadastre WFS of Bremen, the Feinkartierung of Hamburg
(`api.hamburg.de/datasets/v1`), the metadata WMS of the orthophoto tiles of Schleswig-Holstein
(`service.gdi-sh.de/WMS_SH_MD_DOP`) and the permit sources in code (the water protection areas of the BfG, the
nature services of Lower Saxony, the monument list of Schleswig-Holstein). When one of those moves to another
host, `allow-host` helps; when its path changes, only a release does. The orthophoto WMS of ten states can
(`[orthophoto]` with `url`, `layer`, `max_px`: Saxony, Hesse, Rhineland-Palatinate, Baden-Württemberg,
Schleswig-Holstein, Saarland, North Rhine-Westphalia, Bavaria, Lower Saxony, Hamburg), and so can the other services
of Hamburg, North Rhine-Westphalia, Lower Saxony, Mecklenburg-Vorpommern, Bremen, Brandenburg and Berlin (`[orthophoto.endpoints]`, names
in the reference). A key such a table leaves out stays that of the built-in manifest. Poland has no manifest (`adapters export polska` says so). When the built-in adapter has a
higher `revision` than the folder, `adapters check` warns with `check.built-in-newer` and each start with
`adapter.replacement-outdated`: export again and carry the changes over. A project folder never replaces a
built-in adapter. Report the move at <https://github.com/HenryJobst/freemapper/issues> as well.

`init`, `fetch`, `derive`, `export` and `run` take `--adapters-from-project`: it also loads the region adapters in
the folder `adapters` of the project folder, which can make freemapper ask other servers. Pass it only when the
person asks for it; the MCP server and the area page never load such adapters. Each one loaded is named in a
line `warning: the adapter <id> from the project folder is in use; it may ask these hosts: …`. A line `warning:
the adapter in <folder> is left out: …` means a folder in the person's adapter folder has a mistake; pass it on.
`FREEMAPPER_ADAPTER_DIR` names another adapter folder and must be an absolute path.

Progress lines and warnings go to stderr, the lines that name the written files (`Wrote …`) to stdout. Lines
starting with `warning:` (with `--lang de`: `Warnung:`) are warnings worth
passing on. On failure the program prints one line `error: <message>` to stderr (`Fehler: …`) and exits with code 1; a
usage error exits with code 2. Exit code 0 means success. Do not cut the output of a run short with `head`: when
the pipe closes, the command ends with code 1 at its next line, `run` in the middle of its work with `2>&1`. Use
`tail` or a file. A command ended by Ctrl+C, SIGTERM (a time limit) or SIGHUP frees the project folder at once
and exits with 130, 143 or 129; what it downloaded stays in the cache, so run it again. `update --check` exits with 10 when a newer version
exists, also one that must be installed by hand, and with 0 when this one is current.

At most once a day, `find`, `init`, `select`, `fetch`, `run` and `permits` also check for a newer release. When they find one, a
last line follows the command's output on stderr, also after an `error:` line:
`freemapper 0.42.0 is available (you have 0.41.0). Update with: freemapper update`. It does not change the exit
code. Pass it on and ask the person before you run `freemapper update --yes`. With `--offline`, with `CI` set or
after `freemapper update --mode off` there is no check. If the person chose mode `install`, freemapper installs
the update itself after a successful command and says so on stdout.

Workflow:

1. Ask what the map is for (school, park, sprint training, forest training) and which place.
2. Create the project. Run `freemapper find "<name>"`, show the person the matches and let them pick one, then
   `init <dir> --osm <id>` with its id. When the name is unambiguous, `init --place "<name>"` is the shortcut: it
   takes the best match with an area without listing the others.
   If no match fits, or the person wants only a part of a place (a park south of a street, say; `find` then lists
   the park as `no area`, and the only match with an area may be the whole district), write the polygon yourself:
   take the corner coordinates from Nominatim (`https://nominatim.openstreetmap.org/search?q=…&format=json`, one
   request per second, a generic User-Agent; `find` prints no coordinates),
   save a closed ring as `area.geojson`, e.g.
   `{"type":"Polygon","coordinates":[[[13.350,52.514],[13.380,52.514],[13.380,52.505],[13.350,52.505],[13.350,52.514]]]}`,
   and run `init <dir> --geojson area.geojson --kind sprint`. Show the person the corners in words and let them
   confirm before the first download. Do not query Overpass or other map services yourself for this: freemapper
   fetches its data itself.
   Let the person draw with `select <dir>` only when they ask to, or when you cannot place the corners. It prints
   or opens the page address; wait until they say they saved. Open that address in the person's normal browser
   (`open <address>` on macOS), not in a narrow preview pane of the assistant, where the draw buttons are hard to reach.
In regions with laser point clouds a map also downloads them by default, about 40 to 600 MB per km²
   (`--content-set vegetation=off` leaves them out).
3. Tell the person the download size before a large first download: the first project in a state
   downloads its OSM extract (about 20 to 500 MB, in other countries up to 1.4 GB, kept for 7 days); later projects are much smaller. Bavaria has
   no service for its cadastre. A map there also downloads the buildings as files, up to 160 MB per 2 km in a
   city centre, and about 45 MB of surface model per km² of the map area.
4. `freemapper run <dir>` with the outputs the person wants (`--pdf` to print, `--ocad` for OCAD, `--training` for a
   map to print and run on as it is, `--pdf-candidates` for the check print, `--permits` for the permit notes when
   they plan an event there). It takes from one to several minutes, longer on the first download, which can be longer
   than your default command timeout: give the call a longer timeout or run it in the background and wait for it to
   end. Pass on warnings, not every progress line.
5. Tell the person which files are in the folder and what to check (see "What to tell the user").

The rules of the MCP section apply here too: an existing map is replaced only with `--force` after asking, and one
run per project folder at a time.

## Use it through MCP

For assistants that cannot run commands (Claude Desktop in plain chat, for example). Claude Desktop in its Code view and every other assistant with a shell use the command line above. `freemapper mcp` is an MCP server on
stdin/stdout. Register it once with the absolute path:

```sh
claude mcp add freemapper -- /absolute/path/to/freemapper mcp          # Claude Code
```

```toml
# Codex: ~/.codex/config.toml
[mcp_servers.freemapper]
command = "/absolute/path/to/freemapper"
args = ["mcp"]
```

```json
{ "mcpServers": { "freemapper": { "command": "/absolute/path/to/freemapper", "args": ["mcp"] } } }
```

Optional arguments after `mcp`: `--cache-dir <folder>` (another download cache) and `--lang de|en` (language of the
server instructions, the tool and parameter descriptions and the texts the tools return; default:
`FREEMAPPER_LANG`, then the system language, then English). Tool names, parameter names, JSON field names and
states such as `running` or `finished` are the same in both languages. This file quotes the English texts; pass
`--lang en` to get exactly those.

### Tools

| Tool | Parameters | What it does |
|---|---|---|
| `find_place` | `query` | Searches a school, park or other place by name (OpenStreetMap Nominatim). Use a result with `has_area`; its `osm_id` becomes the map area. |
| `create_project` | `dir`; `osm_id` or `geojson`; optional `part`, `kind`, `sport`, `scale`, `accept_unusual_scale`, `title`, `content`, `content_set`, `contour_interval`, `steep_slope`, `face_slope`, `green_thresholds`, `photo_vegetation`, `map_language`, `open_sources_only` | Creates the project folder with `freemapper.toml`. `kind`: `schoolyard` (default), `sprint` or `forest`. `scale`: schoolyard 1000; sprint 500 to 8000 (default 4000); forest 5000 to 25000 (default 15000). Usual are sprint 3000, 4000, 5000 and forest 7500, 10000, 15000; any other scale in the range is refused with a notice unless `accept_unusual_scale` is true; the notice lists the usual scales, and files at such a scale may lie outside the IOF norm. freemapper enlarges the symbols itself (base scale / scale, 1.0 to 4.0). |
| `estimate_download` | `dir` | What `start_pipeline` will download, with sizes and what is already cached. |
| `start_pipeline` | `dir`; optional `force`, `offline`, `ocad`, `pdf`, `pdf_candidates`, `training`, `training_views` (with `training`: the views of `--view`), `pdf_scale_bar`, `pdf_sources`, `permits`, `content`, `content_set`, `contour_interval` (metres, 0: automatic; saved in the project), `steep_slope`, `face_slope`, `green_thresholds`, `photo_vegetation` (ask the person first), `map_language` (`de` or `en`, saved in the project), `open_sources_only` | Fetches, derives and writes the project in the background. Returns a job id. With `permits: true` it writes the permit notes after the map; a failure there is a warning, not a failed job. |
| `project_status` | `job_id` | `running`, `finished`, `failed` or `cancelled` (the person stopped the run on the area page), with the last progress lines, the warnings, the written files (`files`: kind, path, bytes) and the result or the error. A finished `permits_for_area` job also carries `permits_md`, the text of `permits.md`. |
| `permits_for_area` | `dir`; optional `offline` | Makes the permit notes of a project (`permits.md`, `permits.json`) in the background. Returns a job id; poll `project_status`. `offline: true` reads only the data an earlier run stored in the project. |
| `list_layers` | `dir` | The layers of a project: the map, the nine candidate layers (`candidates-terrain`, `candidates-water`, `candidates-vegetation`, `candidates-laser-vegetation`, `candidates-paths`, `candidates-barriers`, `candidates-gate-fences`, `candidates-features`, `candidates-out-of-bounds`), `photo` (only with `photo_vegetation` and areas found), `paper-frame` (only when paper frames were kept on the area page), the raster templates. |
| `preview_layer` | `dir`, `layer` | A PNG preview (at most 800 px) of `map` (the map objects as the last run drew them, without the candidates), `orthophoto`, `hillshade`, `slope`, `relief`, `ndsm`, or `k5` in Berlin. |
| `open_area_selector` | `dir`; optional `kind`, `sport`, `scale`, `title`, `open_browser`, `offline`, and the same output switches as `start_pipeline`, `permits` (ticks the box "Permit notes") and `training` (ticks the box "Training map") among them | Opens a page in the browser on this computer where the user draws or picks the area and saves it. Returns the address. |
| `check_update` | none | Whether a newer freemapper release exists: version, release date, release notes link and download size, or that this one is up to date. Installs nothing. |
| `install_update` | `confirm` | Installs the newest release over the program the server runs from. Without `confirm: true` it installs nothing and returns an error. The new version applies once the MCP server is restarted. |

### Workflow

1. Ask what the map is for (school, park, sprint training, forest training) and which place. Then `find_place`.
2. If one result with an area fits, `create_project` with its `osm_id`. If several fit, ask the user. If none fits
   or the user wants to draw the area, call `open_area_selector`, give the user the address and wait until they
   say they saved; saving creates the project. When the user described the area in words (a part of a park south
   of a street), write a closed polygon yourself as a GeoJSON file (EPSG:4326, `[longitude, latitude]`, at most
   4000 m per side including the buffer by default, see `FREEMAPPER_MAX_AREA_SIDE_M` above), take the corners from `find_place` or Nominatim, let the user confirm
   them and call `create_project` with `geojson` set to that file's absolute path. `find_place` returns no
   coordinates; use Nominatim for the corners.
3. `estimate_download` and tell the user the size. The first project in a state downloads the state's OSM extract
   (about 20 to 500 MB, in other countries up to 1.4 GB, kept for 7 days); later projects in the same state are much smaller. Wait for an okay
   before a large download.
4. `start_pipeline`. Set `pdf: true` if the user wants something to print, `ocad: true` if they edit in OCAD,
   `training: true` for a map to print and run on as it is, `pdf_candidates: true` for the check print that draws
   every uncertain object true to position.
5. Poll `project_status` every few seconds until `finished`, `failed` or `cancelled`. A run takes from one to several minutes,
   longer on the first download. Pass the progress on in short lines, not every line.
6. On `finished`: `list_layers`, show the `map` preview and one template with `preview_layer`, and tell the user
   which files are in the folder and what to check (see "What to tell the user").
7. If the person plans an event or training there, or asks whom to ask for permission: `permits_for_area` (or
   `permits: true` on `start_pipeline`). Poll `project_status` until `finished`, about half a minute; then pass on
   `permits_md`, in full or its main points, as a hint, not legal advice. It reads the OSM extract a map run
   fetched; without one the notes leave OSM out and say so.

Rules:

- Paths must be absolute or start with `~`. Relative paths and the home folder itself are refused, also by a
  detour such as `~/maps/..`. The file of `geojson` must be a regular file of at most 4 MiB.
- The server reads the person's adapter folder and their allowed hosts once, when it starts. After `adapters
  allow-host`, or after an adapter was put into the adapter folder or changed there, restart the server; until
  then it answers as before.
- One job (`start_pipeline` or `permits_for_area`) runs at a time per server, and one run per project folder across
  all processes. Both are refused while the area page of that folder is open. A second run on
  the same folder fails until the first ends; a lock left by a crashed run is taken over after 60 seconds (the next start then waits about 5 seconds to be sure). When the client closes the server's input, the server stops a run that is going on and ends, so start the pipeline again after a reconnect.
- An existing map is kept, because it may hold the user's own work. Pass `force: true` only after asking; the old
  file stays as `<name>.omap.bak` (an older backup with other content becomes `<name>.omap.bak.1`, `.2` and so on). The same holds for the training map: without `force` a run keeps it, and its
  `result` says so. `force` replaces both maps. The MCP tools cannot delete files; to renew only the training map,
  the person deletes `<name>-training.omap` (with `ocad` also `ocad/<name>-training.ocd`) and you start the pipeline
  again without `force`.
- The server checks for a newer release once a day. When it knows one, the next tool result carries one extra
  text block at its end, the note `Note for the person: freemapper 0.42.0 is available (this is 0.41.0). Ask them
  before calling install_update.` It comes once per server process. Calling `check_update` or `install_update`
  takes its place: after a successful call of either the note does not come; after a failed one it still can.
  Pass the note on to the person.
- When the server found a problem with an adapter folder of the person at its start, the first tool result
  carries one extra text block `Note for the person: at its start the freemapper server found this about the
  adapter folders. …` with the warning lines. Pass it on; the person fixes or removes the folder and restarts
  the server.
- Never install without the person's yes. Ask, and call `install_update` with `confirm: true` only after they
  agreed. The server never installs on its own.
- After `install_update` succeeded, the server still runs the old version. Restart the freemapper MCP server, or
  ask the person to restart the assistant (Claude Desktop: quit and open it again).
- A note that says `install_update cannot install it` means the new release must be installed by hand from the
  linked release page (see "Install").
- `offline: true` works only with data fetched before into the cache.
- Errors come back as one sentence meant for the user. Relay it; do not retry the same call unchanged.

## What lands in the project folder

- `<name>.omap`: the map for OpenOrienteering Mapper, with the finished map objects and the peripheral information.
- `templates/`: `orthophoto.jpg`, `hillshade.png`, `slope.png`, `relief.png`, `ndsm.png` with world files, and the
  nine candidate layers `candidates-terrain.omap`, `candidates-water.omap`, `candidates-vegetation.omap`,
  `candidates-laser-vegetation.omap` (the vegetation from laser point clouds),
  `candidates-paths.omap`, `candidates-barriers.omap`, `candidates-gate-fences.omap` (the whole fences
  behind a gate that is open on the map), `candidates-features.omap` and
  `candidates-out-of-bounds.omap`. The map lists them after the raster templates, hidden, at 70 % opacity. A map
  of 0.23.0 or older that a run keeps still names `candidates.omap`; the run fills it with every candidate and
  prints `The map still names templates/candidates.omap; …`. Pass that on. `--force` replaces the map and deletes
  the old file.
- `templates/candidates-photo.omap`, only with `--photo-vegetation candidates` or `training` and when the model found
  areas: the vegetation estimated from the orthophoto.
- `templates/paper-frame.omap`, only when the person kept paper frames on the area page (`select`; there is no
  CLI switch or MCP tool for them): one closed line per frame, the whole sheet (A6 to A2, landscape or portrait)
  at the map's scale, tagged `freemapper:source=paper-frame`, `freemapper:paper` and `freemapper:orientation`.
  A newly written map lists it after the candidate layers, hidden; `list_layers` names it `paper-frame`. A kept
  map is not edited: the run prints that the person opens it in OOM (*Templates* > *Open template…*). Without
  frames the next export removes the file. The PDFs, the training map and the OCAD output leave the frames out.
- `ocad/` (with `ocad`): `<name>.ocd`, one `<name>-candidates-<layer>.ocd` per candidate layer and the templates.
- `<name>.pdf` (with `pdf`) and `<name>-candidates.pdf`, the check print (with `pdf_candidates`).
- `<name>-training.omap` and `<name>-training.pdf` (with `training`): the training map; with `ocad` also
  `ocad/<name>-training.ocd`. Its map file lists the raster templates and no candidates.
- `<name>-preview.webp`: an image of the map objects, written with the map. The area page shows it; the image
  is not the map and has no candidates.
- `ATTRIBUTION.txt`: every data source with its licence.
- `freemapper.toml`: map area, kind, scale and the data used. `data/`: the downloaded features, and
  `data/tree-cover.tif` where there is an nDSM (the share of ground under trees, read by the training map).
- `permits.md` and `permits.json` (with `permits`, `--permits` or `permits_for_area`): the permit notes, Markdown in
  the program language and the same content as JSON (`"schema": 1`). `data/permits/`: the stored answers of the
  BfN and VG250 (where the state has services of its own, also of those) and the OSM findings, read by `--offline`. They do not change `freemapper.toml` or `ATTRIBUTION.txt`;
  `permits.md` carries its own credit lines.

The cache is shared by all projects: macOS `~/Library/Caches/freemapper`, Linux `~/.cache/freemapper`, Windows
`%LOCALAPPDATA%\freemapper`. It can grow to several GB; check free disk space before the first run in a new state.

## What to tell the user

- Open the `.omap` with OpenOrienteering Mapper (free, all systems). Templates can be switched on there.
- The map holds only what the data shows reliably. Everything uncertain (furniture, barriers, many paths,
  contours, knolls and banks from the terrain, out-of-bounds areas) is in the candidate layers and must be checked
  against the orthophoto and in the terrain before it is copied into the map. The layers start hidden; the
  person switches each on in OOM's list of templates (menu *Templates*), where each has its own opacity. The check print
  (`<name>-candidates.pdf`) draws all of it true to position, for checking in the terrain.
- No line and no area on the base map is moved. A point symbol that stands closer to a wall or a fence than the
  norm's gap moves off it by that gap and carries the tag `freemapper:moved`. A line hidden by another symbol (an earth bank on a path, a fence on a
  road, a contour on an earth bank) and what is below the norm's minimum size leave it for the candidate layer
  of their kind, tagged `freemapper:generalized` with the reason; lines of one source that meet end to end are
  joined. The map and its candidate layers together hold every object.
  This holds for a map and layers of the same run: when the area or the settings changed and the map was kept, the
  run says `warning: the map area or the settings changed after the map was written. …`. Pass it on and ask before
  you replace the map with `--force`.
- The training map (`<name>-training.omap`, `<name>-training.pdf`) is printed and used as it is. It holds the map
  and the candidates, cleaned up so that symbols do not lie on each other: it joins lines, cuts out or leaves out
  the lower-ranked object where two come too close (walls and impassable fences are only cut), leaves out what is
  below the norm's minimum size, street furniture on streets and squares and the details inside olive green areas
  (only buildings, water, contours and ways that lead through stay), draws a park yellow only where the nDSM shows
  no trees, and moves trees and other point symbols up to 1.5 mm on paper. Lines of one kind that run side by side,
  such as two carriageways or two tracks, become one line on their middle; on a forest map a sidewalk beside a road
  goes. A line too close to another object moves off by up to 0.5 mm on paper before it is cut, and path ends stay
  on the lines they met. In Berlin the carriageways are drawn in the darker brown and the kerbs inside the streets
  go; the hidden carriageways show as dark areas in the candidate layer of the paths. Do not map on it: the base map and
  the candidates stay the working material, true to position. freemapper builds the training map from the data, so corrections in OOM do not reach
  it; to renew only the training map, delete `<name>-training.omap` (with `--ocad` also
  `ocad/<name>-training.ocd`) and run again without `--force`, because `--force` also replaces the base map. Its
  uncertain objects still need a look in the terrain before an event.
- The OCAD files carry placeholder symbols; in OCAD the user loads the official symbol set, which replaces them by
  number. The OCAD output has not been checked in OCAD yet.
- `share` and freemapper-transfer are only for going on in OOM. The generated OCAD file is edited on mobile
  devices with the OCAD App instead.
- The maps carry the credit lines the data licences require. Keep them when the map is passed on. With
  `pdf_sources: "credit-only"` the PDF shows only the freemapper line, and the user must name the sources in
  another way (ATTRIBUTION.txt lists them).
- The permit notes are a hint, not legal advice and not a permit. They follow what lies in the map area: where it
  holds forest (or OSM cannot tell), they say that the forest owners must agree, and in Brandenburg, Berlin,
  Hamburg, North Rhine-Westphalia, Saarland, Saxony and Schleswig-Holstein they also name the forest office; a school on the map brings its operator on every
  kind of map. The authorities decide; the BfN data are merged
  once a year and "Nicht für Planungszwecke geeignet." (not suitable for planning). Say this when you pass them on.

## Troubleshooting

- "outside the supported states": the area is in a state or country without data sources. Nothing to fix on the
  agent's side.
- macOS "cannot be opened" or "killed": remove the quarantine flag (install step 4).
- A run fails with a download error: services of the states are sometimes down. Try again later; `offline` with
  data fetched before still works.
- "freemapper does not send requests to this address: the adapter of <state> does not name the host <host>":
  a service of that state moved to a server its adapter does not name yet, or sent freemapper there by a
  redirect. The message ends with the command that allows the host, `freemapper adapters allow-host <adapter>
  <host>`. Do not run it on your own. Show the person the message, say that it lets freemapper ask that server
  for that state, and run the command only after they agreed, with the host exactly as the message names it;
  never guess a host. Then run the failed command again and ask the person to report the change at
  <https://github.com/HenryJobst/freemapper/issues>. Through MCP there is no tool for this; the person runs the
  command in a terminal. The MCP server reads the allowed hosts when it starts: restart it (or ask the person
  to restart the assistant) after the command and before you call `start_pipeline` again, or the run fails
  with the same message. The same holds for an area page that is open: it is closed and started again. For an
  adapter of the person's own folder the message names the manifest instead: the
  host belongs in its `[net] hosts`. When the address itself moved (not only the host), the person can
  correct it without a release with `adapters export` (see "Correcting an address" above); offer it, do not do
  it unasked.
- "freemapper does not send requests to this address" with another reason (an address of this computer or of
  the local network, not https, more than 3 redirects): nothing to allow. Report it if it is a built-in state.
- "another freemapper run is using this folder" or "a run is already going on": another run holds the project
  folder. Wait for it, or use another folder.
- "no source of the permit notes could be read": with `offline` nothing is stored yet, or it was stored for another
  map area; online, the services were down and no OSM extract is cached. Run it online; `fetch` (or a map run)
  downloads the OSM extract. A `warning:` that the notes leave out one source is no failure: the file is written.
- "map already exists": the folder has a map, which may hold the user's work. Ask before passing `force`. After
  `export --training` the path names the training map.
- "cannot write to the program folder": the update cannot replace the program there and does not ask for
  administrator rights. Unpack the new release by hand, or move freemapper to a folder the person owns and
  register the new path.
- "the release could not be verified": the signature does not match; nothing was installed. Do not work around
  it. Tell the person and try again later.
- `warning: the newest freemapper release could not be verified (…); nothing was installed` as the last line of
  `find`, `init`, `select`, `fetch`, `run` or `permits`: the daily check found a release whose signature does not match. It
  comes at most once a day and does not change the exit code. The MCP server gives the same news once, as the note
  `Note for the person: the newest freemapper release could not be verified …`. Tell the person; do not install
  that release another way.
- "the newest release cannot install itself (it has no update manifest)": the release has no
  `freemapper-update.json`, so `update`, `check_update` and `install_update` cannot install it. Install it by hand
  from <https://github.com/HenryJobst/freemapper/releases/latest> as in "Install". The daily check stays silent
  in this case.

## The freemapper suite

The `.omap` and the `freemapper.toml` that freemapper writes are read by the other programs of the suite. Each has
its own AGENTS.md:

- [freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer/blob/main/AGENTS.md): the Android app that fetches a project from
  `freemapper share` and sends the changes back. A person installs it on the tablet from <https://freemapper.de/app/>.
- [freemapper-print](https://github.com/HenryJobst/freemapper-print/blob/main/AGENTS.md): print-ready PDFs of the
  map (sheet, margins, scales such as 1:3000 by enlargement).
- [freemapper-courseplan](https://github.com/HenryJobst/freemapper-courseplan/blob/main/AGENTS.md): course planning
  on the map.

## Working on the freemapper code

This section is for coding agents in a clone of the repository, not for using the program.

- Build and check: `cargo build --release --locked`, `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, `cargo deny check`
  (licences, advisories and sources of the dependencies, `deny.toml`; install with `cargo install cargo-deny --locked`). The toolchain is
  pinned in `rust-toolchain.toml`.
- The housekeeping gates: `scripts/check.sh` runs licence line, spelling, links, history, dependencies, action
  pins, ADR index and changelog pair; `scripts/check.sh doc coverage msrv` builds the workspace and checks
  rustdoc, line coverage and the MSRV. `scripts/check.sh sbom` compares `docs/sbom.cdx.json` (`sbom --fix`
  rewrites it); `complexity`, `hack` and `mutants` diff against `github/main` where they need one; `complexity` and `hack` have their own CI jobs, `mutants` runs only in the nightly workflow over the lines of the last day (ADR 0300). `architecture` fails when a crate
  depends against the layer table or on a crate only the CLI may use. CI runs the
  tests with `cargo nextest run --workspace` and `cargo test --doc`, and the same gates as above (ADR 0159, 0161, 0162, 0163). `tests` compares `docs/tests.json` with the declared `#[test]`s (`tests --fix` rewrites it) and CI holds the timed Linux test run to its `budget`.
- CI runs a pull request on Linux only. Give it the label `all-systems` when the change touches code that
  differs on macOS or Windows (paths, processes, the file system); every push to `main` runs all three.
- Source code and technical docs are English; terms follow [`docs/glossary.md`](docs/glossary.md). User docs are in
  German and English. German text says "Bundesland" for a state.
- Decisions are recorded in [`docs/adr/`](docs/adr/README.md); every change gets a changelog entry in
  `CHANGELOG.md` and `CHANGELOG.de.md`.
- A change to a symbol set (`assets/symbol-sets`, `omap/symbol_set.rs`) also needs a new export from gratic.app, which only a person with an account can make: follow [`crates/freemapper/src/gratic/sets/README.md`](crates/freemapper/src/gratic/sets/README.md) and ask them for step 3.
- Shared code comes from [freemapper-core](https://github.com/HenryJobst/freemapper-core), pinned by tag.
- A new state or region is a region adapter: [`docs/adapters/en.md`](docs/adapters/en.md) is the guide,
  [`docs/adapters/manifest-v1.md`](docs/adapters/manifest-v1.md) the reference of the manifest.
