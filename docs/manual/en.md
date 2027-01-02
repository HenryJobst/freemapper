# freemapper – User manual

[Deutsche Version](de.md) · [Glossary](../glossary.md) · [README](../../README.md)

This manual is for mappers and coaches who want to make an orienteering map without dealing with
geodata or the command line. It covers all sixteen German states and
the other countries; what each offers is in
[chapter 13](#13-regions-and-border-areas). It reads more easily on the website:
<https://freemapper.de/handbuch/freemapper/>.

## Contents

1. [What freemapper does](#1-what-freemapper-does)
2. [What you need](#2-what-you-need)
3. [Installation](#3-installation)
4. [Route A: with an AI assistant](#4-route-a-with-an-ai-assistant)
5. [Route B: without an assistant](#5-route-b-without-an-assistant)
6. [Choosing the map area](#6-choosing-the-map-area)
7. [The result](#7-the-result)
8. [What the templates show](#8-what-the-templates-show)
9. [What to check in the terrain](#9-what-to-check-in-the-terrain)
10. [Map as PDF](#10-map-as-pdf)
11. [OCAD](#11-ocad)
12. [Permit notes](#12-permit-notes)
13. [Regions and border areas](#13-regions-and-border-areas)
14. [Working on later](#14-working-on-later)
15. [Messages and what to do](#15-messages-and-what-to-do)
16. [Attribution](#16-attribution)
17. [Help and bug reports](#17-help-and-bug-reports)

## 1. What freemapper does

freemapper fetches the official geodata of an area and builds the **starting point** for a schoolyard
map (1:1000), sprint map (1:500 to 1:8000, usually 1:3000, 1:4000 or 1:5000) or forest map (1:5000 to 1:25 000, usually
1:7500, 1:10 000 or 1:15 000). The geodata includes the orthophoto, the terrain model, and the
buildings and land use from the cadastre (ALKIS). Data from OpenStreetMap (OSM) is added.

- **On the map**, with the default profile `balanced`: buildings, water, streets, paths, contours, walls, fences,
  hedges, trees, stairs and banks from the cadastre, registers and OpenStreetMap.
- **As templates or candidates** comes what you have to judge yourself: orthophoto, hillshade, slope, local relief,
  height above ground (nDSM), knolls, banks and cliffs from the terrain model, vegetation from laser data, benches,
  playground equipment and most out-of-bounds areas.
- You still draw and check the map in the terrain, in **OpenOrienteering Mapper (OOM)** or **OCAD**.

On request freemapper also writes the **print-ready map as a PDF**, a **check print** with every candidate and a **training map** that you print and run on as it is (chapter 10).

## 2. What you need

- A computer with Windows, macOS or Linux. No GIS or other programs are needed.
- [OpenOrienteering Mapper](https://www.openorienteering.org/apps/mapper/) (free) or OCAD 12 or newer.
- An internet connection for the first download.
- Free disk space:
  - The first time, freemapper downloads the OSM extract of the state: about 300 MB for Brandenburg
    and Berlin, about 270 MB for Saxony, about 180 MB for Saxony-Anhalt, about 55 MB for Hamburg, about 350 MB for Hesse, about 160 MB for Schleswig-Holstein (without Hamburg), about 130 MB for Mecklenburg-Vorpommern, about 510 MB for Lower Saxony (with Bremen), about 275 MB for Rhineland-Palatinate, about 55 MB for Saarland, about 20 MB for Bremen. In North Rhine-Westphalia, Baden-Württemberg and Bavaria these are the extracts of the Regierungsbezirke, 80 to 250 MB each, two of them for an area on a district border; about 160 MB for Thuringia. The sizes for other countries are in chapter 13. The extract
    is reused by all projects.
  - On top of that, each map usually needs 10–100 MB. Where laser point clouds exist, it is about 5 to 600 MB per km²
    more; `--content-set vegetation=off` leaves them out.
  - Before each download freemapper checks the free space of the cache and the project folder. When
    they are on different drives, it checks each one. It keeps 1 GB free on every drive. If not
    everything fits, freemapper leaves out the surface model (the nDSM template) and, when an older
    OSM extract is cached, the update of that extract. It warns for each part it leaves out. Every map
    needs the map data, the terrain model and the orthophoto. If those do not fit, freemapper stops
    before it downloads anything.
- An area in **Brandenburg, Berlin, Saxony, Saxony-Anhalt, Hamburg, Hesse, Schleswig-Holstein, Mecklenburg-Vorpommern, North Rhine-Westphalia, Lower Saxony, Rhineland-Palatinate, Saarland, Baden-Württemberg, Bremen, Bavaria or Thuringia**. Thuringia has had height data from the state service again since 29 December 2026 (ADR 0299; until then it had only the cadastre and the orthophoto, ADR 0226, 0227). Sweden is usable: terrain model, laser point clouds, orthophoto and buildings from Lantmäteriet, with a free Geotorget account ([Sweden](#sweden)). Switzerland is usable: terrain model, surface model and orthophoto from swisstopo, no key needed ([Switzerland](#switzerland)). Austria is usable: terrain model and surface model from the BEV, no key needed, and the orthophoto of basemap.at ([Austria](#austria)). France is usable: terrain, orthophoto, buildings and land use from IGN, without a key, and permit notes ([France](#france)). Spain is usable: terrain model (5 m, or 2 m with files you download yourself) and orthophoto from IGN and buildings from the Catastro, without a key ([Spain](#spain)). Portugal is usable: orthophoto and land cover from the DGT without an account; you download the 2 m terrain model yourself after a free login ([Portugal](#portugal)). The Netherlands are usable: terrain and surface model, orthophoto, buildings and land use from PDOK, without a key ([Netherlands](#netherlands)). Belgium is usable: Flanders and Brussels from their own open services, Wallonia with a terrain model you download yourself ([Belgium](#belgium)). Denmark and Finland are usable, each with a free API key ([Denmark](#denmark), [Finland](#finland)). Estonia is usable: terrain, orthophoto, buildings and land use from the Land and Spatial Development Board, without a key ([Estonia](#estonia)). Emilia-Romagna is usable: terrain and orthophoto of the region, without a key ([Emilia-Romagna](#emilia-romagna)). Trentino is usable: terrain, surface and orthophoto of the province, without a key ([Trentino](#trentino)). South Tyrol is usable: terrain, surface and orthophoto of the province, without a key ([South Tyrol](#south-tyrol)). Norway, Great Britain and Northern Ireland are usable without an orthophoto ([Norway](#norway), [Great Britain](#great-britain), [Northern Ireland](#northern-ireland)). Poland is usable: the map there combines OpenStreetMap with the cadastre EGiB, orthophoto and terrain from GUGiK, and the area must lie wholly in Poland. In Poland, buildings and land use come from the cadastre EGiB; where it gives nothing (municipalities without a cadastre service, cities with empty land use classes), BDOT10k fills in, for which the GML archive of the powiat (7 to 89 MB) is downloaded into the cache. A forest map in Poland also takes the roads and paths of BDOT10k as candidates, where OpenStreetMap has none within 10 m; for them freemapper reads only two files of the archive (about 2 MB). Czechia is usable: the map there combines OpenStreetMap with the terrain model, surface model and orthophoto of ČÚZK, the buildings of the register RÚIAN and the land use of ZABAGED; the area must lie entirely in Czechia, and the OSM extract of the whole country (about 910 MB) is downloaded once. All services are open under CC BY 4.0 and need no key. Contour lines wander in dense old towns because the terrain model there is interpolated bare earth; the RÚIAN parcels are outdated since December 2021 and are not used. The permit notes come from the AOPK, RÚIAN and the NPÚ (ADR 0201).
- Optionally an AI assistant such as Claude, so you do not have to type commands.

## 3. Installation

freemapper is a single program without an installer.

1. On the [release page](https://github.com/HenryJobst/freemapper/releases/latest), download the archive
   for your system:
   - **Windows:** `freemapper-…-windows-x86_64.zip`
   - **Mac with Apple chip** (M1 and newer): `freemapper-…-macos-arm64.tar.gz`
   - **Mac with Intel processor:** `freemapper-…-macos-x86_64.tar.gz`
   - **Linux:** `freemapper-…-linux-x86_64.tar.gz` (ARM computers: `linux-arm64`)

   The `.gz` files and `freemapper-update.json` on that page are for `freemapper update`; you do not need them.
2. Unpack the archive with a double click. Put the folder in a fixed place, e.g. `Documents/freemapper`.
3. On the first start the system warns you, because the program is not signed:
   - **Windows:** "Windows protected your PC" → *More info* → *Run anyway*.
   - **macOS:** "cannot be opened …" → *System Settings › Privacy & Security* → *Open Anyway*.

**Double click on macOS:** A double click on `freemapper` in the Finder opens the area page in the browser (like
`freemapper select`) and creates the project folder under `Documents/freemapper/karte-<date>`. The Terminal window
stays open while the program runs; closing it ends the program. A typed `freemapper` still shows the help.

**Double click on Windows:** A double click on `freemapper.exe` opens the area page in the browser (like `freemapper select`)
and creates the project folder under `Documents\freemapper\karte-<date>`; the console window stays open while the program
runs, and closing it ends the program. Everything else, such as `run`, `permits` or `update`, you type in PowerShell:
Start menu › "PowerShell", change with `cd` into the folder with `freemapper.exe` (or type `powershell` into the address
bar in Explorer) and call for example `.\freemapper.exe run <folder>` there.

Note the **full path** to the program, e.g. `C:\Users\Anna\Documents\freemapper\freemapper.exe` or
`/Users/anna/Documents/freemapper/freemapper`. The assistant needs it.

Besides the program, the folder holds the READMEs, the licence, this manual and `AGENTS.md`, instructions for AI
assistants (chapter 4).

### Updating

`freemapper update` puts the newest release in place of the program. The path stays the same, so an assistant
that knows freemapper by its path keeps working with it. Versions 0.11.0 and older cannot update themselves. For
them, download the newest archive once as in step 1 and replace the program in your folder with the one from the
archive. From then on the command does it.

```sh
./freemapper update
```

The command shows the new version, its release date, the link to the release notes and the download size, and
asks `Install it now? [y/N]`. Only `y` or `yes` installs (in German also `j` and `ja`). These switches change
what it does:

| Call | What it does |
|---|---|
| `freemapper update --check` | Only checks. Exit code 10 means a newer version exists, 0 means this one is current. |
| `freemapper update --yes` | Installs without asking. A script or any call without a terminal needs it, because there freemapper cannot ask. |
| `freemapper update --version 0.12.0` | Installs this release, also an older one. It works only for releases that can update themselves. |
| `freemapper update --rollback` | Goes back to the version the last update replaced. |
| `freemapper update --mode notify` | Stores what the daily check does: `notify`, `install` or `off` (see below). |

**Checks before the swap.** Each release carries a list of its program files with their sizes and SHA-256
checksums, signed with the project's minisign key. freemapper has the public half of that key built in. It
installs only when the signature and the checksums match, otherwise it reports the error and the old program
stays. Then it starts the new program once with `--version`. Only if that prints the expected version does the
new program take the place of the old one.

**The previous version.** The replaced program stays next to the new one as `freemapper.previous` (Windows:
`freemapper.previous.exe`). `--rollback` swaps the two back, and a second `--rollback` returns to the newer one.

**Program folder.** freemapper must be able to write to the folder it lives in. It does not ask for administrator
rights. If the folder is write-protected, the message names it; unpack the new release there by hand, or move
freemapper to a folder you can write to. If you start freemapper through a link such as
`~/.local/bin/freemapper`, the update replaces the file the link points to.

**Built from source.** A freemapper you built yourself with cargo does not update itself. `freemapper update`
then only says to update it with `git pull` and `cargo build --release --locked`, and there is no daily check.

#### The daily check

After `find`, `init`, `select`, `gui`, `fetch`, `run` and `permits`, which go online anyway, freemapper checks at most once a day
whether a newer release exists. `derive` and `export` work offline and do not check. The check runs while the command
works. If it finds a newer version, one line follows the command's own output on the error output (stderr):

```text
freemapper 0.12.0 is available (you have 0.11.0). Update with: freemapper update
```

The line can also come after an error message; even in mode `install` freemapper then installs nothing. The check
has 3 seconds from the start of the command, so a very fast command can take up to 3 s longer. freemapper drops a
check that takes longer. A dropped or failed check shows nothing and still counts for the day, so a computer without internet asks once a
day and not with every command. The time and result of the last check are in `update-check.json` in the cache
folder.

There is no daily check with `--offline`, when the environment variable `CI` is set (as on build servers), in
mode `off`, or in a build from source.

#### Modes

| Mode | What happens when the daily check finds a newer version |
|---|---|
| `notify` (default) | The line above. |
| `install` | freemapper installs it after the command, but only if the command succeeded; after a failed command it shows the line instead. The new version applies from the next start. If the install fails, freemapper prints a `warning:` line and the command keeps its exit code. |
| `off` | No daily check. `freemapper update` still works. |

`freemapper update --mode install` stores the mode in the file `settings.toml`:

- Windows: `%APPDATA%\freemapper\settings.toml`, e.g. `C:\Users\Anna\AppData\Roaming\freemapper\settings.toml`
- macOS: `~/Library/Application Support/freemapper/settings.toml`
- Linux: `~/.config/freemapper/settings.toml`, or `$XDG_CONFIG_HOME/freemapper/settings.toml` if that variable
  is set

The file then holds `mode = "install"` under `[update]`. The environment variable `FREEMAPPER_UPDATE` with `off`,
`notify` or `install` overrides the file while it is set; `--mode` tells you when it does. `FREEMAPPER_CONFIG_DIR`
names another folder for the file. `--mode` also works in a build from source, because it only writes the file.

To switch the check off for good, run `freemapper update --mode off`. For one terminal session, set
`FREEMAPPER_UPDATE=off`.

#### What freemapper sends

The check asks github.com for two small files of the newest release: the update manifest
`freemapper-update.json` and its signature. GitHub forwards the request to its download servers, and freemapper
follows it only to `release-assets.githubusercontent.com` and `objects.githubusercontent.com`. An install then
loads the program file for your system from there. Each request carries only the fixed `User-Agent`
`freemapper/<version> (+https://github.com/HenryJobst/freemapper)`, the same as for the geodata. freemapper sends
no ID, no project data and nothing about you.

#### With an assistant

The MCP server checks once a day too, and it never installs on its own. When it knows a newer version, its next
answer to the assistant ends with a note for you. The assistant should then ask you, and only once you agree does
it call the tool `install_update`. The tool `check_update` only checks. A running MCP server keeps the old
version until the assistant restarts it; in Claude Desktop, quit the app and open it again. `AGENTS.md` gives the
assistant these rules.

#### In the browser and the desktop app

`freemapper select` (also by double click) and `freemapper gui` check at their start. When freemapper knows a newer
version, a dialog opens:

- **Update now** installs the signed release as `freemapper update` does and starts the same interface again with
  the same project folder and switches. In the browser a new tab opens; with `--no-browser` the new address is in
  the terminal. You can close the old tab. Save first: changes that are not saved are lost. The button is off
  while a map run goes on.
- **Later** closes the dialog until the next start.

Where the program cannot update itself (built from source, release to be installed by hand, program folder not
writable), the dialog says why and links the release notes. If the install fails, it shows the error and the
interface stays usable. With `--offline`, with `CI` set or in mode `off` there is no dialog. A page an assistant
opened through MCP shows the notice line only.

## 4. Route A: with an AI assistant

The assistant operates freemapper for you. For this freemapper is an "MCP server", a tool that AI
assistants can use.

### Set it up once

- **Claude Desktop:**
  1. Open *Settings › Developer › Edit Config*.
  2. Add this to the file `claude_desktop_config.json` (adjust the path; on Windows use double
     backslashes `\\`):

     ```json
     {
       "mcpServers": {
         "freemapper": { "command": "/Users/anna/Documents/freemapper/freemapper", "args": ["mcp"] }
       }
     }
     ```

  3. Restart Claude Desktop.
- **Claude Code:** in a terminal, enter `claude mcp add freemapper -- /path/to/freemapper mcp`.
- **Other assistants:** any MCP-capable assistant takes the same entry: the program with the argument
  `mcp`.

**Let the assistant set it up:** an assistant that can run commands on your computer (such as Claude Code or
Codex) can also do the installation of chapter 3 and the registration. Tell it:

> Read AGENTS.md from github.com/HenryJobst/freemapper and set up freemapper.

The file tells the assistant which archive to download for your system, how to check and unpack it and how to
register freemapper. On a Mac it removes the block on unsigned programs and tells you so. Depending on its
settings it asks before each command. Claude Desktop runs no commands; there you set freemapper up as described
above.

### Order a map

Simply tell the assistant what you need, for example:

> Use freemapper to make a schoolyard map of the Evangelisches Kreuzgymnasium in Dresden.
> Save the project in Documents/O-maps/kreuzgymnasium.

> Make me a sprint map of Strausberg's old town, with an OCAD file and a PDF.

The assistant then goes through these steps:

1. It searches the place and shows you the results.
2. It creates the project.
3. It tells you how much will be downloaded and whether it fits on the disk.
4. It starts downloading and computing. The first time this takes a few minutes, later usually less
   than a minute.
5. It shows you previews of the templates.

If no search result fits, for example because the school grounds are two separate parts in OSM, ask
the assistant to **open the area selection in the browser**. There you draw the area yourself
(chapter 6).

## 5. Route B: without an assistant

It does not work entirely without the command line, but two commands are enough. Open a terminal
(on Windows, PowerShell) in the folder with freemapper.

1. Choose the area in the browser. This also creates the project folder:

   ```sh
   ./freemapper select kreuzgymnasium
   ```

   On Windows: `.\freemapper.exe select kreuzgymnasium`. `gui` instead of `select` does the same in the
   desktop app ([chapter 6](#the-desktop-app-instead-of-the-browser)).
2. Download everything, compute it and write the map:

   ```sh
   ./freemapper run kreuzgymnasium
   ```

   `--ocad` also writes the OCAD file, `--pdf` the map as a PDF, `--pdf-candidates` the check print with candidates, `--training` the training map.

If you know the OSM object of the grounds, you can skip the browser:

```sh
./freemapper init kreuzgymnasium --osm way/23838018 --title "Evangelisches Kreuzgymnasium"
./freemapper run kreuzgymnasium
```

`find` looks up the id by name. It lists up to five OpenStreetMap matches, those with an area first, and
names the `init` command for the first area:

```sh
./freemapper find "Clara-Zetkin-Schule Strausberg"
```

```text
way/992423119  Clara-Zetkin-Schule (amenity=school): 1, Am Sportpark, Strausberg Vorstadt, Strausberg, Märkisch-Oderland, Brandenburg, 15344, Deutschland
Create the project with: freemapper init <dir> --osm way/992423119
```

A line with "no area, cannot be a map area" is a point in OSM, a bus stop or a charging station named after
the school, for example. It cannot be a map area. If the place you want is not in the list, try a longer name
with the town, or draw the area with `select`. When the name is unambiguous, `init --place "<name>"` skips the list and
takes the first match with an area.

If the grounds are several separate areas in OSM (a multipolygon relation with several outer rings),
freemapper lists the parts with their sizes. `--part 1` takes the largest, `--part 2` the next one. The outer
ways of such a relation often carry no tags. Nominatim then does not know them, and `--osm way/…` finds
nothing. Use the relation (`--osm relation/…`) instead, or save the outline as GeoJSON and use `--geojson`.

**Scale.** `--scale` takes every whole number in the range of the map kind: only 1000 for schoolyard maps, 500 to
8000 for sprint maps (default 4000), 5000 to 25000 for forest maps (default 15000). The usual scales are 3000, 4000
and 5000 for sprint maps and 7500, 10000 and 15000 for forest maps; only these are suggested by the area page and the
desktop application. Sprint 1:5000 is usual but not in the norm: freemapper-print warns when printing, `init` prints
a note, and the symbols stay at 100 %. Any other scale in the range has to be typed ("Other scale ...") and confirmed after a notice; on
the command line that is `--accept-unusual-scale`, in the MCP server `accept_unusual_scale`. Without confirmation
`init` stops with the notice. The notice lists the usual scales and says that a map at this scale may lie outside the
IOF norm: the norm has no row for sprint 1:2000, while forest 1:5000 is in its table. freemapper enlarges the symbols
itself: base scale
divided by scale (sprint 4000, forest 15000), at least 1.0 and at most 4.0. The files (`.omap`, OCAD) are therefore
right for the chosen scale, and freemapper-print only enlarges the difference to the print scale when printing. A
project whose `freemapper.toml` names a stored unusual scale loads without asking; if the scale is outside the range,
freemapper warns.

**Title.** `init` always writes a `title` into `freemapper.toml`. Without `--title` it is the folder name with
capitalised words (`clara-zetkin-schule` becomes "Clara-Zetkin-Schule"). The PDF, freemapper-print and
freemapper-courseplan then show the same title. Change it in the file if you want another.

## 6. Choosing the map area

You choose the area on a page in the browser (`freemapper select`), described here first, or in the
[desktop app](#the-desktop-app-instead-of-the-browser) (`freemapper gui`).

[![Area selection in the browser](images/area-selector-thumb.webp)](images/area-selector.jpg)

*The area selection with the Kreuzgymnasium Dresden (German interface). Map data © OpenStreetMap
contributors.*

- **Search a place:** type a name, e.g. "Kreuzgymnasium Dresden", and pick a result with an area.
- **Draw it yourself:**
  - *Rectangle:* click two corners.
  - *Polygon:* click the corners one by one. To close it, click the first corner or double-click.
  - Esc cancels, Backspace removes the last corner.
- **Background:** at the top right, choose OpenStreetMap or the aerial photo of a state. The list
  names every supported state with its agency, for example "Aerial photo Brandenburg/Berlin (LGB)"
  or "Aerial photo Saxony (GeoSN)".
- **Coverage:** ground that freemapper does not cover is slightly darkened on the map. Orange marks regions with
  limits (no terrain model or no official cadastre); point at one to read which. From zoom 12 on the marking is hidden,
  and the layer control at the top right switches it off. The outlines are rough: close to a border the check of the
  drawn area decides.
- **On the right** you see:
  - the size with buffer;
  - the data tiles that will be downloaded (thin lines on the map);
  - the estimated download;
  - the free disk space and how much of it the download needs. In the list "What is downloaded",
    anything that does not fit is marked "does not fit on the disk". Above it the page shows the
    messages from chapter 15 and whether freemapper leaves the part out or stops.
- Set **map kind, scale and title**, then click *Save*. After that you can create the map right on the
  page (next section), or close it with *Done* and start `freemapper run` in a terminal.

The page runs only on your computer. With its buffer, an area may be at most 4 km × 4 km by default; see "Large areas" in chapter 15 for a larger one.

### Paper frames

The page can show how much ground a sheet covers at the chosen scale. Next to the scale, pick a format under
"Paper frame" (A6, A5, A4, A3 or A2) and an orientation (landscape or portrait). A rectangle of that sheet appears
on the area, or in the middle of the map if there is no area yet. Drag it with the mouse. When you change the scale
or the orientation, it changes with them. The frame is the whole sheet, without margins: A4 portrait at 1:15000
covers 3150 × 4455 m, A6 landscape at 1:4000 covers 592 × 420 m.

A frame does not change the map area, the scale or any map object. It helps you choose the area and the scale.
Leave some room
around what you need, because the printed map is a little smaller than the sheet.

- *Keep frame* puts the frame in the list below, with a *Delete* button for each. The page draws kept frames with a
  thinner line. A new project saves them with *Save*; in an existing project the page saves every change at
  once. freemapper stores them in `freemapper.toml` under `paper_frames`.
- The next `freemapper run` writes the kept frames to `templates/paper-frame.omap`: one closed line per frame,
  in a colour of its own. Each line carries the tag `freemapper:name`, for example "A4 portrait", which
  OpenOrienteering Mapper shows among the object's tags. A newly written map lists this template after the
  candidate layers, hidden like them. In OpenOrienteering Mapper you switch on `paper-frame` in the list of
  templates (menu *Templates*).
- `freemapper export` writes the file too. Over an existing map it does so only with an output switch such as
  `--pdf`; without one it stops with "map already exists". With `--force` it replaces the map.
- A run that keeps an existing map does not edit it. It writes the file and says so in one line.
  Then open the file yourself with *Templates › Open template…*, or replace the map with `--force` (the old one stays
  as `.omap.bak`).
- If you delete every frame, the next run removes the file. A kept map that already lists the template then
  shows OpenOrienteering Mapper's mark for a missing template until you remove the template there.
- If a frame lies too far from the map's reference point for OpenOrienteering Mapper's coordinate range, the run
  leaves it out of the template and says so in a warning.

The page draws the frame on its web map, so in OOM the frame can sit turned by a degree or two against the one on
the page. The one in OOM is exact. The PDFs, the check print and the training map do not show the frames. The OCAD
output does not have them yet; with `--ocad` a warning says so. freemapper-print reads the frames from this
file and offers a sheet for each, since version 0.14.0: `init` and the command `frames` add the layouts.

### Create the map in the browser

Below the settings sits the block "Create the map". It needs no terminal.

![The options below the settings](images/run-options.webp)

*The options with the defaults of the example (PDF, cache only, source lines "freemapper only"). The
screenshot shows the German page for a sprint map, with the choice
[vegetation from the orthophoto](#vegetation-from-the-orthophoto).*

1. **Choose the area** as above. The button "Create map" stays off while there is no area, the preview is
   still computing, the area is too large or outside the supported states, or the disk space is not enough
   (unless "Cache only" is ticked). The line above the button names the reason.
2. **Set the options.** They match the switches of `freemapper run`:

   | Option on the page | Terminal switch |
   |---|---|
   | Write an OCAD starter project | `--ocad` |
   | Printable PDF | `--pdf` |
   | Check print with every candidate | `--pdf-candidates` |
   | Training map | `--training` |
   | Scale bar on the PDFs | `--pdf-scale-bar` |
   | Source lines on the PDFs: automatic, full, freemapper only | `--pdf-sources auto`, `full`, `credit-only` |
   | Permit notes | `--permits` (chapter 12) |
   | Cache only, no network | `--offline` |
   | Replace the existing map | `--force` |

   The scale bar and the source lines only apply when a PDF is made; without a PDF they are greyed out.
   "freemapper only" names only freemapper on the PDFs. The data licences (ODbL, dl-de/by-2-0) require
   attribution when you pass the map on; then you name the sources yourself. The page shows this hint as soon
   as you choose it. Map kind, scale and title are set further up; for an existing project they are
   read-only (they live in `freemapper.toml`).

   The section "What goes onto the map" (collapsed) sets the content profile and the exceptions per group,
   the same as `--content` and `--content-set`. A group set to "As in the profile" follows the profile. If you
   change the profile, your exceptions stay and you can reset them one by one. The page saves the choice with
   the area; what the profiles do is explained in [section 8](#8-what-the-templates-show).

   ![The section "What goes onto the map", opened](images/content-groups.webp)

   *The profile and the groups (German interface). The vegetation from laser point clouds is a candidate
   unless you choose otherwise.*
3. **Press "Create map".** If the area or the content settings changed since the last save, the page saves them first. "Replace the
   existing map" appears only when a map exists, and is never ticked in advance. When it is ticked, a dialog
   asks first; "Cancel" has the focus there. The old map stays in the project folder as `.omap.bak`.
4. **Progress:** The page shows "Step 2 of 4: Computing templates", a bar without a percentage (freemapper
   does not know the duration), the last eight log lines and the warnings, for example about a second state
   in the area. The warnings stay after the run. While the run goes on, the area, the settings, "Save" and
   "Done" are locked. If you reload the page, it shows the running run again.

   ![Progress of a run](images/run-progress.webp)

   *Progress in the middle of a run (a staged server answer for the picture).*
5. **Cancel:** "Cancel" stops the run at the next safe point. Whatever is written or downloaded stays whole (no
   half files); a new run carries on from there.
6. **Map preview:** Below the run status the section "Map preview" shows the map objects as an image. After a
   run, and when you open the page for a project that has a map, it is the map as generated last. If you change
   the profile or a group in "What goes onto the map", the page shows the effect after a short pause, without a
   run and without saving; the old image fades while the new one is computed (a few seconds the first time on a
   large area, about one second after that). The line above the image says what it shows: "As generated last."
   or "With the settings on this page, not saved yet." "Open full size" opens the image in a new tab. The
   image shows the map objects only, no candidates, no orthophoto and no legend, and no text. If you changed the
   area, the map kind or the scale since the map was generated, the page keeps showing the last image and says
   that a new preview needs a run with "Replace the existing map": a run that keeps the map writes no preview.
   A drawn area that is not saved yet gets no new image either, and the line says so. During a run the page
   shows the last image and updates it when the run ends. A later fetch alone does not make the image out of
   date. Before the first run there is no image ("No map generated yet."). A map from an older freemapper has
   none either; the page says so, and the next run with "Replace the existing map" makes one.
7. **Result:** The page says whether the run finished, failed or was cancelled, lists the files with their
   size and names the project folder. "Open folder" opens it in the file manager; if that fails, the path is
   shown as text. If a map existed and "Replace the existing map" was off, it stays as it is, and the page says
   so. On an error the program's message is shown; "Create again" starts a new run.

**One folder, one run.** While a run goes on, the project folder holds the file `.freemapper-run.lock`. A
second run, from the terminal, from an AI assistant or from a second browser window, stops with the message
"another freemapper run is using this folder (since …, started by …)". Wait until the first one is done, or
cancel it. After a crash the lock counts as abandoned after 60 seconds; the next start then waits about
5 seconds to see whether the first run still answers. Ctrl+C, a `kill` (SIGTERM) and a closed terminal free
the lock at once. Ctrl+C in the terminal of `freemapper select` also cancels a run of the page: it stops at
its next step, the program ends after 5 seconds at most, and what is downloaded stays in the cache. If a run of another project is going
on, the new one does not start, because the projects share the cache.

**Defaults** are set when the page starts: `freemapper select my-schoolyard --pdf --ocad` ticks the two
options already. The switches are `--ocad`, `--pdf`, `--pdf-candidates`, `--training`, `--pdf-scale-bar`,
`--pdf-sources auto|full|credit-only` and `--offline`; the AI assistant can pass the same fields to
`open_area_selector`. Only the AI assistant can preset "Permit notes" (`permits`); `select` has no switch for
it. "Replace the existing map" has no default.

The page speaks every language of the program (chapter 15): the one chosen, else that of the browser, else English. It calls no address outside your computer,
apart from the background map tiles (through the local server), the orthophoto services when you switch
them on, and Gratic when you [open the map there](#going-on-in-gratic).

**The program version.** At the bottom of the page stands the version, as `freemapper --version` names it, next to
the link to the source code. Every error message of the page ends with it in brackets, such as `… (freemapper <version>)`. Whoever reports an error says with it which version it came from.

### The desktop app instead of the browser

`freemapper gui` does the same in the desktop app, without a browser and without a local web server:

```sh
./freemapper gui kreuzgymnasium
```

[![The desktop app](images/desktop-app-en-thumb.webp)](images/desktop-app-en.jpg)

*The desktop app with the Clara-Zetkin-Schule Strausberg. Map data © OpenStreetMap contributors.*

On the left is the map, on the right the panel. The desktop app speaks the language of the program (chapter 15).

- **Map:** drag it with the mouse, zoom with the wheel, the *−* and *+* buttons or a double click (OpenStreetMap up to level 19, aerial photos up to 20). With the map in focus (click on
  it once), the arrow keys move it and `+` and `-` zoom.
- **Search a place:** type a name in the panel and press Enter or *Search*. Click a result with an area; its outline
  becomes the chosen area and the map goes there. A result that is only a point is shown but cannot be chosen.
- **Draw it yourself:**
  - *Rectangle:* click two corners, or drag one with the mouse. Dragging with Shift held draws a rectangle with any tool.
  - *Polygon:* click the corners one by one. To close it, click the first or the last corner, or click
    *Close polygon*; a line follows the pointer. Esc cancels, Backspace removes the last corner, except while you type
    in a text field. A polygon whose edges cross is refused with a message.
  - The tool turns off once the area is drawn.
  - *Clear* takes the area off the map, the saved one too; the file stays as it is. Without an area no run starts.
- **Panel:** the chosen area, or the saved one when you open a project, shows the size with buffer, the data tiles (thin lines with their names on the map) and the estimated
  download, as on the page. An area that is too large or lies outside the supported states is refused with the
  message of chapter 15, and *Save* stays off. A line says where the area comes from: "From OpenStreetMap: …" with
  the name of the hit, or "Drawn by hand".
- **Save:**
  - In a folder with a `freemapper.toml`, *Save* replaces the area of the project. The area on the map that is saved
    is outlined in green. If the new area lies in another UTM zone or has another data provider, the desktop app says
    that freemapper fetches the data again on the next run. An existing map stays as it is.
  - With an existing project, map kind, scale and title stand locked under the settings, as on the page.
  - In a folder without a project, the panel first asks for **map kind, scale and title**, as `init` does. *Save*
    then creates the project; *Create map* does so too and starts the run at once.
- **Create the map:** the options below are the ones of the page (OCAD, PDF, check print, training map, scale
  bar, source lines, "cache only", "Permit notes" and, once there is a map, "Replace the existing map"). *Create map* shows the current step and
  the log (without a percentage, like the page), can be cancelled and ends with the list of files and *Open folder*. If nothing was made, the list says
  "No files were made." Above the log is *Wrap long lines*, ticked at first. Without the tick the lines stay
  whole; a slider below the log then moves them sideways.
  The help texts of the page stand under
  the options. With the training map ticked, its views appear (without paths and brown only on forest maps only,
  without north lines, one of your own such as `no:505,506`). The scale bar and the source lines are off while neither PDF nor
  check print nor training map is ticked, and "freemapper only" carries the warning about the licences. Without an area, with one that cannot be used, or when
  the data does not fit on the disk (unless "cache only" is ticked), *Create map* is off and says why.

The rules of the page hold here too: one folder, one run (see above). Saving is refused while a run goes
on, or while another program holds the folder, with the same message as a second run. Before a run the desktop app
checks the disk space.
The window stays open while a run goes on: cancel it or wait until it has finished. If `freemapper.toml` cannot be
read, the panel shows the error and reads the file again once it is repaired.

- **Settings:** three sections of the panel open on a click.
  - *Paper frame:* choose a format and an orientation, and a frame at the scale of the project appears on the map,
    on the chosen area or in the middle of the map. Drag it with the mouse (with no drawing tool on), then click
    *Keep frame*. Kept frames are thin purple outlines and can be deleted in the list. In a folder with a project the desktop app saves keeping and
    deleting at once, as the page does; a new project gets the frames with *Save*.
  - *Map:* contour interval, steepness and face threshold, with the choices and hints of the page.
  - *What goes onto the map:* the profile and the place of each group.

  *Save* under the sections writes the chosen area and the settings together into
  `freemapper.toml`. *Create map* saves by itself first when something is unsaved.

  Nothing is saved while a run goes on or another program holds the folder. During a run the drawing tools, the
  place search and the settings are locked as well; the map can still be moved. If another program changed
  `freemapper.toml` since the desktop app read it, nothing is written and the save is refused with the message of the
  page. Fields you have not touched then show what the file says, your changes stay. A run starts again only after
  you clicked *Save* yourself, which replaces the file on purpose.
- **Background:** next to the tools, a choice between OpenStreetMap and the aerial photos of the states (the services
  that the page offers, named after the state and the agency). An aerial photo is asked for only once you choose it,
  and its credit replaces that of OpenStreetMap.
- **Coverage:** as on the page, with the checkbox *Coverage* next to the choice of layers. Regions with limits carry
  their name on the map when they are wide enough for it.
- **Preview and downloads:** the picture of the map objects that the last run wrote, with the note whether it still
  fits the saved project. When you change the content settings, the desktop app computes the picture again with them (the
  page does the same): it says "Computing …", and then whether the picture shows settings that are not saved yet. It
  does this only for a map with a fitting preview and not while a run goes on. When the chosen area is not saved
  yet, the picture still shows the map as generated last, and the line above it says so. The estimate of the chosen area lists what is downloaded, what is cached already and what
  does not fit on the disk, with the free space of each volume. *Open full size* shows the stored picture in the
  program your system uses for pictures.
- **Update notice:** at the top of the panel, when an earlier check found a newer version, with a link to the
  release notes; also the update dialog ([chapter 3](#updating)).
- **Footer:** at the bottom of the panel stand the program version, as `freemapper --version` names it, and the link
  *Source code (AGPL-3.0-or-later)*. As on the page, every error message of the desktop app ends with the version in
  brackets. The links are clickable and open the address in the browser of your system.

**What stays on the page.** The desktop app has no switches like `select --pdf` to preset the options and no hand-over to
an AI assistant. For those, run `select` on the same folder.

**What it sends.** Like the page, the desktop app calls only the OpenStreetMap map tiles, with the same identifying
`User-Agent` and at most two connections at once, and, when you search, the search text to OpenStreetMap's
Nominatim (at most one request a second). When you choose an aerial photo, it asks the service of that state for the
tiles of the part of the map you see; only services with an `https` address are used. What a run downloads is the same as with `run`. A click on a
link only hands the address to the browser of your system; the desktop app does not call it itself, and it opens only
`https` addresses. It does not open a local
port. It sends the map itself only when you [open it in Gratic](#going-on-in-gratic).

**Builds.** The desktop app is part of the usual builds. A build made with `cargo build --no-default-features` leaves
it out, and `freemapper gui` then says how to build it. If the desktop app does not start on your system, `select`
does the same in the browser.

**Where it is tested.** So far the desktop app has been tried in real use only on macOS with Apple Silicon. For Windows,
Linux (the static musl builds too) and Intel Macs, reports are missing. If it does not start there or behaves
differently, report it in [issue 453](https://github.com/HenryJobst/freemapper/issues/453); the list there says what to
check.

## 7. The result

Among other files, the project folder then holds:

| File | What it is |
|---|---|
| `<name>.omap` | the map for OpenOrienteering Mapper, georeferenced, with buildings, canopies, water and the peripheral information |
| `templates/` | the templates: orthophoto, hillshade, slope, local relief, nDSM and the nine candidate layers, in Berlin also the K5 (chapter 13) |
| `templates/paper-frame.omap` | only when you kept paper frames on the area page: the frames as a hidden template ([chapter 6](#paper-frames)) |
| `ocad/` | with `--ocad`: the OCAD map and its templates |
| `<name>.pdf` | with `--pdf`: the print-ready map without candidates |
| `<name>-candidates.pdf` | with `--pdf-candidates`: the check print, the map with every candidate |
| `<name>-training.omap`, `<name>-training.pdf` | with `--training`: the training map (chapter 10), with `--ocad` also `ocad/<name>-training.ocd` |
| `<name>-preview.webp` | an image of the map objects (no candidates, no sheet), written together with the `.omap`; the area page shows it |
| `ATTRIBUTION.txt` | the attribution of the data sources |
| `freemapper.toml` | the project's settings and data currency |
| `permits.md`, `permits.json` | with `--permits` or `freemapper permits`: the permit notes (chapter 12) |

Open the `.omap` file in OOM. The templates are already linked; show and hide them in the *Templates*
menu. The **candidates** lie on top in eight template maps, one per kind of object, so that you can look
at one kind at a time:

| Layer | File | Holds | Image |
|---|---|---|---|
| base map | `<name>.omap` | the finished map objects, without candidates | [![map](images/layer-map-thumb.webp)](images/layer-map.webp) |
| terrain | `templates/candidates-terrain.omap` | banks, cliffs, knolls and depressions, contours | [![terrain](images/layer-terrain-thumb.webp)](images/layer-terrain.webp) |
| water | `templates/candidates-water.omap` | brooks, ditches, springs, fountains, ponds | [![water](images/layer-water-thumb.webp)](images/layer-water.webp) |
| vegetation | `templates/candidates-vegetation.omap` | open land (the green strips of the street survey too), vegetation areas, trees, hedges | [![vegetation](images/layer-vegetation-thumb.webp)](images/layer-vegetation.webp) |
| laser-vegetation | `templates/candidates-laser-vegetation.omap` | the vegetation classes from the laser point clouds | |
| photo | `templates/candidates-photo.omap` | the areas estimated from the orthophoto, only with [this setting](#vegetation-from-the-orthophoto) | |
| paths | `templates/candidates-paths.omap` | paths, streets, paved areas, stairs, passages, bridges | [![paths](images/layer-paths-thumb.webp)](images/layer-paths.webp) |
| barriers | `templates/candidates-barriers.omap` | walls, fences | [![barriers](images/layer-barriers-thumb.webp)](images/layer-barriers.webp) |
| gate-fences | `templates/candidates-gate-fences.omap` | whole fences and walls whose gate is open on the map; to close a gate (residents, route), switch the layer on and replace the pieces | |
| features | `templates/candidates-features.omap` | towers, monuments, benches and other street furniture, buildings, canopies | [![features](images/layer-features-thumb.webp)](images/layer-features.webp) |
| out-of-bounds | `templates/candidates-out-of-bounds.omap` | areas that shall not be entered | [![out-of-bounds](images/layer-out-of-bounds-thumb.webp)](images/layer-out-of-bounds.webp) |

The images show the layers of the Viktoriapark example; a click shows them at full size. The water layer is empty there.

The layers start hidden, so the map opens with its sure objects only. In the list of templates (menu
*Templates*) you switch each layer on and off with its checkbox and set its opacity; it is 70 % to start
with. Each layer also has the outline of the map area. Check the candidates and take over what is right:
trace them, or open a layer file and copy and paste the objects. All these maps have the same
georeferencing.

**What the base map leaves out.** No line and no area on the base map is moved; each lies where its source
has it. A point symbol that stands closer to a wall or a fence than the norm's gap moves off it by that gap
and carries the tag `freemapper:moved`. freemapper cleans the map lightly before it writes it (ADR 0157):

- Lines of one symbol and one source that meet end to end become one line, so a dashed path is drawn
  through and does not fall apart into short pieces. The tag `freemapper:also` names the pieces that went
  into it.
- A line drawn on a symbol it has to keep apart from, and hidden by it, leaves the map. The line of lower
  rank gives way; from the top the ranks are building, water area and shore line, railway, road, path,
  watercourse and stairway, wall, fence and cliff, earth bank, contour. So an earth bank leaves where it
  lies on a ditch, a stream, a lake shore, a railway, a road, a path or a longer earth bank; a ditch or
  stream where it runs along a path, a road or a building; a fence or wall along a path, a road, a
  building, a lake shore or a stream; a cliff on a way; a stairway along a building; a contour on an earth
  bank or a cliff. When more than half of the line lies on the other
  symbol, the whole line leaves; otherwise only that stretch, and the rest stays as long as it reaches the
  norm's minimum length. A line that only comes too close to another, without lying on it, stays. Point
  symbols such as trees stay too, and so do lines of one network, two paths or a path on a road.
- Lines and areas below the norm's minimum size leave: stairs shorter than three steps that do not link two
  ways, short pieces of paths, ditches and fences, small contour loops, small patches of open land.

What leaves is in the candidate layer of its kind, with the reason in the tag `freemapper:generalized`
(`hidden by path`, `below the minimum size`); a line that keeps the rest of a cut says `cut where hidden by
…`. The map and its layers together hold every object. The check print (`--pdf-candidates`) draws these
candidates too. The training map starts from the map before this clean-up and does not change by it.

A run without `--force` keeps an existing map, which may hold your work. Its candidate layers are written
anew all the same and then also hold what the clean-up takes off the new map, while the kept map still has
it: these objects show twice. The run says so; `--force` replaces the map and keeps the old one as
`.omap.bak`.

If you changed the area, the content or another setting after the map was written, the kept map and the new layers
no longer fit together: objects that now belong on the map are then in neither. The run warns about this until you
replace the map with `--force`. It does not notice new data under the same settings.

A map written by freemapper 0.23.0 or older names one template, `templates/candidates.omap`. A run
without `--force` leaves such a map alone: it fills that file with every candidate, writes the layers
beside it and says so. `--force` replaces the map, which then lists the layers, and deletes the old file;
the old map stays as `.omap.bak`. An OCAD map that names `ocad/<name>-candidates.ocd` among its background
maps is treated the same way.

On the sprint map the **walkable area** lies under everything: one area in the lower brown (the tone of
501.5) over the whole map sheet, in its own map part `base`. It fills whatever nothing else shows.
Buildings, streets, out-of-bounds areas, parks, forest, paths, water and contours lie on top. A sprint map
without this area is incomplete, because where nothing is mapped it would stay white and look like forest. You can
delete it in OOM, but that is not intended. In greyscale the lower brown comes close to the path areas and
to paper white, so print sprint maps in colour. The schoolyard map has no walkable area.

**Wood and vegetation from OSM** (sprint maps): freemapper draws forest (`landuse=forest`, `natural=wood`) as
405 on the map where no cadastre land use lies. Grassland (401), heath and clearings (403), scrub (406, with
`density=dense` 408) and farmland (412) are candidates, and the training map shows them. Public gardens (`garden:type=public` or `access=yes`) count like parks, and so do public cemeteries (`landuse=cemetery`, `amenity=grave_yard`; whether one may be entered is a local rule, so check it on site). Also candidates: café seating (714, solid purple; the training map joins it to a house wall less than 0.4 mm away), parking above ground (501.10) and playgrounds (sand 213, paved 501.10, else 401). Private ground stays 520.
412 alone does not forbid entry; that takes 709 on top. What OSM does not hold stays walkable area, even where the
orthophoto shows green. In countries without cadastre land use, out-of-bounds areas that OSM does not tag as private
are therefore missing too; add them on the ground.

**Parks** are yellow. Green spaces, parks, settlement green and grassland from the cadastre become open
land (401) on the map, woods and copses forest (405), heath 403. Cemeteries and other farmland, moor and
swamp are candidates, and so are parks and lawns from OSM where no cadastre park lies.

Point symbols such as trees, fountains or bollards keep the gap that ISSprOM asks for. Where two would touch
on paper, freemapper keeps the larger one. A dense group of trees becomes an area: paved area with scattered
trees, open land with scattered trees, or forest. Paths and paving stay clear. Chapter 9 says what to
check there.

freemapper draws **water** on both map kinds. Rivers, canals, lakes, ponds, harbour basins and sea from
the cadastre become uncrossable bodies of water: a blue area (301.1) with a black bank line (301.6). The
cadastre often splits a river into many separate areas. freemapper dissolves them into one, so no lines
run across the water. Where the water reaches beyond the map area and buffer, it gets no bank line on
that edge; islands keep theirs. Water with a mean width under 2 m goes into the candidates only. The
contours stop at the shore of this water, in the candidates, on the check print and on the training map.

OSM adds more objects; the content profile decides whether they are on the map or stay candidates (chapter 8):

- Ponds, basins, outdoor swimming pools and fountain basins as areas (301). If at least half of such an
  area lies in water from the cadastre, freemapper leaves it out, also a lake with islands.
- Streams and drains (`drain`) as lines: 305 if they carry water all year, otherwise 306. Ditches
  (`ditch`) are always 306. Culverted sections are left out.
- Fountains and wells (311), springs (312) and drinking fountains (313) as points. On sprint maps drinking
  fountains stay candidates in every profile: whether one stands out shows only on site. The training map draws
  them. freemapper leaves out fountain points that stand in water, because they are mostly the jets in a basin.
- Bridges as paved areas (501.5), on sprint maps only. They lie over the water.

OSM areas that are multipolygon relations count like ways: a lake with islands, a park cut by a road or a
building with a courtyard. The holes stay empty in the map object, so the courtyard stays out of the building. The
relation's own tags decide; its ways need none. A map made earlier gets these areas only with `run --force`.

Sea that is not in the cadastre stays white. freemapper does not read the OSM coastline.

**OSM data on sprint maps.** Besides water, OSM supplies these objects (the content profile decides which of them go onto the map; rules in
`assets/rules/osm-candidates.toml`; existing maps get them with `run --force`):

- Passages through buildings and arcades (`tunnel=building_passage`, `covered=yes`) on sprint maps as a strip
  along the way (522), 3 m wide or as wide as the `width` tag says. The building stays whole. Where ALKIS
  or the Berlin building parts also know the passage, freemapper keeps the cadastre one and names the OSM way
  in `freemapper:also` (see "Duplicates" below). Check on site whether the passage can be used in the
  race (ISSprOM 2.3 allows two running levels).
- Private and closed ways and areas as areas that shall not be entered (520). A footway, path, pedestrian way
  or steps with `access=private|no` or `foot=private|no`, and a service road, track or cycleway with
  `access=private|no`, become a strip 2 m wide (3 m for roads), and the path line is gone. `foot=yes`,
  `permissive` or `designated` keeps the way as it was, and so does `access=destination` or `customers`. Areas
  with `access=private|no` (a land use, garden, pitch, car park, school grounds) are 520 in their own shape;
  a private pool stays water. Check the 520 against the signs and fences on site, and keep the entrances
  clear (ISSprOM 520). A military area (`landuse=military`) and a prison (`amenity=prison`) are candidates as
  well, 709 on sprint maps and 520.2 or 520 on forest maps; residential, commercial and industrial land without
  `access=private|no` is not (ADR 0217).
- Paths by surface. Compacted and fine gravel is firm ("hard gravel" in ISSprOM 501), so such a path is a
  paved line on the map (501.6 to 501.9 by `width`: 1.4, 2, 3, 4 m), not an unpaved path. Where ALKIS or the
  survey already draw paving (501.5) as a map object, freemapper does not draw the way twice: the part within the
  paving and pieces under 1 mm on paper go. A way inside an ALKIS `Weg` parcel (only a 501.5 candidate) stays whole. Loose gravel, sand, earth and grass stay unpaved on the map: 506 under 1.5 m wide, 505.1, and 505.2 from
  3 m. A track without `surface` follows `tracktype`: grade1 is paved, grade2 firm (501.7, map), grade3 to grade5 unpaved (505.2, candidate).
- Railway tracks (sprint, map objects). Tracks from OSM (`railway=rail`, `light_rail`, `narrow_gauge`, bridges and
  sidings included) are map objects with 509.1, a line at least 4 mm long on paper; each track is a line of its
  own. freemapper does not draw tunnels, disused, razed and planned tracks, or crossovers. Subway tracks that are
  not in a tunnel are candidates, on an elevated viaduct (`bridge=yes`) map objects. Tram tracks (`railway=tram`)
  are candidates, 509.2, because the norm draws them only when they help navigation. A forest is cut at a track.
  The railway land of ALKIS stays a 520 candidate (area that shall not be entered) and the tracks in it stay.
  Schoolyard maps have no tracks.
- Control sites for course setters: bollards, street lamps, waste baskets, bicycle racks and benches as
  points (531, prominent man-made feature) among the candidates, never on the map itself. In Berlin the street
  survey and the lighting cadastre add bollards, masts, flag poles, benches, lamps and advertising columns.
  Each has the tag `freemapper:control` with its kind; select all objects of symbol 531 in OOM to find them.
  An object that has one of its own kind within 25 m is left out, whichever source it comes from: you cannot
  tell a bollard in a row, a pair of benches or one lamp in a series from its neighbour. A control site also
  gives way to every other symbol. Before you use a
  site, check on site that it is still there, and write the definition of 531 into the legend of the map, as
  ISSprOM requires.
- Power lines, pipelines, towers and masts (sprint, candidates only). Overhead power lines are 510, those of 110 kV
  and more 511 (a double line); the norm leaves out a line that runs along a road or path without extra use for
  navigation, and freemapper does not compare, so you do. Pipelines above ground are 528 (low) or 529 (high,
  uncrossable); the norm asks for a definition of both in the legend, and a pipeline without `location` in OSM is
  taken to be buried and missing. Towers, masts, chimneys, water towers, lighthouses and pylons are points: 524
  (high) or 525 (under 20 m), each with `freemapper:control` (`pylon`, `mast`, `tower`, `chimney`, `water_tower`,
  `lighthouse`); one of its kind within 25 m takes both out. Where a pylon stands on a 510 line, the bars already
  show it: delete one. Lines are left out below the norm's minimum length (3.75 mm for 510 and 511, 2.2 mm for 528,
  3 mm for 529).
- Memorials and boundary stones (`historic=memorial`, `monument`, `wayside_cross`, `boundary_stone`) as points
  (526) among the candidates. Stolpersteine, plaques and memorials that are a bench, a tree or a mural are left
  out, because 526 is for objects that are obvious on the ground (ISSprOM 526). Where the cadastre also knows the
  monument, you see two points; keep one.
- Passages (522) that no runner can reach are hidden. A passage that touches only buildings, areas that shall not be
  entered or water, or joins two walled-in courtyards, is not drawn on the check print or the training map, but stays
  in the candidates with the tag `freemapper:hidden=unreachable`. Look at it if you know that the courtyard has a
  gate. A candidate point (memorial, lamp, bin) that lies inside a building footprint is dropped.
- Duplicates. When two sources give the same object, freemapper keeps one: the register before ALKIS, ALKIS
  before the Berlin street survey, the survey before OSM. For areas it measures how much of the weaker one lies
  under the stronger ones of the same symbol, widened by 0.25 mm on paper (1 m at 1:4000). A passage (522) or a
  canopy goes when half of it is covered, a private strip (520) inside an ALKIS area that shall not be entered
  when 80 % is, an OSM bridge over a Berlin bridge deck at half. An OSM memorial within 5 m of a cadastre
  monument, OSM kerbs along surveyed ones and an OSM stair that lies with at least half its length on a stair of
  the cadastre or the survey go too. The object that stays names the dropped one in
  `freemapper:also` (e.g. `osm/way/123`). An OSM strip that is much larger than the cadastre polygon it covers
  stays, because it adds extent.

Below the map is the **peripheral information**: title, scale, contour interval, scale bar and the
attribution. Keep the attribution on printed maps (chapter 16). The **north lines** belong to the map and sit
in the map part "default part". Break them in OOM where they hide small objects, such as boulders, path ends
or wall corners.

The example projects in the repository show what the result looks like, a sprint and a forest map per state
and examples from other countries:
[`examples/`](https://github.com/HenryJobst/freemapper/blob/main/examples/README.md). Each has the OOM map, the OCAD starting point, the training map and the check print; the preview images show the training map.

**Setting courses.** The `.omap` also opens in [ControlFreak](https://controlfreak.se/), a free course setting
program in the browser. It is a third-party service and not part of freemapper; by its own account the map and the
courses stay on your device. We tried it on 2027-01-02 with the example maps from South Tyrol: open the map, place
controls and export the course map as a PDF.

### Forest maps

A forest map (`--kind forest`) follows ISOM 2017-2. It is meant for small forests you need a training map of
quickly. The scale is 1:15 000 (default) or any other in the range 1:5000 to 1:25 000 (see Scale above). freemapper draws
the symbols at 150 % at 1:10 000 and at 200 % at 1:7500, as the norm says for enlarged maps; between the steps the
same calculation applies, and 1:5000 gets 300 % (at most 300 %, since the range ends at 1:5000).

```sh
freemapper init dammheide --osm relation/4513841 --kind forest --scale 10000
freemapper run dammheide --training
```

- **Paths** come from OSM and go straight onto the map: main roads as 502, other roads as 503, tracks of grade 1
  and 2 or at least 3 m wide as 504, the other tracks, cycleways and wide or firm footpaths as 505, narrow paths as
  506, faint paths (`trail_visibility=bad` or `informal=yes`) as 507 and stairs as 532. Private ways stay paths.
  Sidewalks along roads, crossings, driveways and parking aisles are left out. On the map freemapper moves and joins
  nothing; only the training map joins ways and moves trees (chapter 10). What OSM has wrong, you correct in OOM.
- **Forest** is the white paper. Where OSM or ALKIS says forest, freemapper draws no open land, even where ALKIS
  calls the land a park or a recreation area.
- **Green** comes only where OSM says so: scrub (`natural=scrub`) becomes candidate 406, dense scrub 408. Meadows
  and grassland become candidates 401, heath and clearings 403. freemapper takes no green from the nDSM. The
  vegetation from laser point clouds (group `vegetation`) comes as candidates, as for sprint maps, and
  `--content-set vegetation=off` switches it off; Berlin was flown
  without leaves, so it finds little there.
- **Contours** lie every 5 m, every 2.5 m in flat land and every 10 m in steep land. An area is flat when its
  terrain heights between the 5th and the 95th percentile span less than 15 m. It is steep when on more than a
  tenth of it contours 5 m apart would lie closer than 0.35 mm on the map (enlarged like the symbols), so that they
  run into a brown area, as in the Bode valley or at the Bastei. The ISOM 2017-2 knows only 5 m and 2.5 m;
  `derive` names the 10 m in a line, and `--contour-interval 5` keeps 5 m. You set the interval yourself with
  `--contour-interval 2.5` on `init`, `derive` or `run`, in the field "Contour interval" on the area page, or as
  `contour_interval_m = 2.5` in `freemapper.toml`; 0.25 to 100 m are allowed, and `auto` ("automatic" on the page)
  gives the choice back. For a
  finished map then run `freemapper run <folder> --force` (or `derive` and `export --force`). The margin names the
  interval ("Contour interval 2.5 m"; "Äquidistanz 2,5 m" in a German map). When it is not the default, `derive` also writes it into `freemapper.toml` as
  `[contours] interval_m`, where freemapper-print reads it.
- **Cliffs** from OpenStreetMap are generalized (ADR 0126): in rock country OSM has them cliff by cliff, more than
  2000 at the Bastei. freemapper reads each cliff on the terrain model: how high the rock stands above its slope and
  which side is lower; the tags point there. A way is judged in stretches, and pieces of one face are joined. A
  stretch less than 3 m above its slope goes to the candidates (layer terrain). A closed cliff with the lower side outside is a
  rock pillar and becomes 206 (enlarged to the norm's 0.3 mm² where smaller); one with the lower side inside is a
  hollow and stays a cliff. The highest cliffs are kept first; each keeps the gap of 0.25 mm between the sides that
  face each other (ISOM 2017-2; enlarged like the symbols). Where only its line has room it is drawn as the top line
  201.3, two cliffs back to back closer than that become one rock fin 206, and elsewhere a cliff is cut. The cliffs
  are smoothed, so that the zigzag of the OSM lines goes. What goes is in the terrain layer of the candidates, tagged
  `freemapper:generalized` with the reason; the check print draws it, the training map leaves it out. The contours stop below
  the cliffs drawn and run on elsewhere; knolls and depressions of the terrain on the rock are hidden. For the heights
  a forest map in a state whose terrain model comes in tiles keeps it as `data/terrain.tif`. A cliff the orthophoto
  shows as rock is kept first (`freemapper:rock-seen`); one it does not show loses nothing, since most faces are
  vertical or under trees. The training map generalizes the rock more than the map: cliffs of 5 m, no top lines,
  longer pieces; the candidates keep every OSM cliff. Sprint maps generalize their cliffs the same way, with the
  values of the ISSprOM 2019-2 (cliffs from 1.5 m, at least 0.9 mm long; on the training map from 3 m; ADR 0134).
- Buildings, water, walls, fences, power lines, railways and out-of-bounds areas (520) come as on the sprint map.
  Benches, bollards, street lamps and other street furniture, trees from tree cadastres and single OSM trees are
  left out. Only a tree tagged `denotation=natural_monument`
  becomes candidate 417.

For a quick training take the training map (`--training`, chapter 10). For mapping you take the `.omap`, as for the
other map kinds.

### MTBO maps

Choose MTBO under **Sport** when creating a project in either the browser or desktop app. Pick the
**Map kind** independently. For example, run
`freemapper init map --geojson area.geojson --kind schoolyard --sport mtbo`. MCP uses the
`sport` parameter. The map kind controls its scale range and terrain processing. MTBO requires
a terrain model.

Set the suggested scale for any combination through `FREEMAPPER_DEFAULT_SCALE_<SPORT>_<KIND>`.
For example, `FREEMAPPER_DEFAULT_SCALE_MTBO_FOREST=10000` defaults MTBO forest maps to 1:10000.
Use `FOOT` for foot orienteering. This applies to new projects in the CLI, MCP and both apps.
An explicitly selected scale takes precedence. Out-of-range defaults are ignored. Schoolyard
maps use 1:1000.

The preview draws the eight riding classes 815–822 of ISMTBOM 2022 Revision 4. For mapped paths, width
or the OSM highway class distinguishes wide tracks from narrow paths. The slowest indication from
`mtb:scale`, `tracktype`, `surface` and `smoothness` determines the speed class. Suitable paved roads
with a known surface use 502. Ways with no open direction or insufficient evidence go to `templates/candidates-paths.omap` with their source tags. For basic access,
`bicycle` takes precedence over `vehicle`, then `access`. A way that can be ridden in at least one
direction is drawn with its riding class: one-way travel, `:forward`/`:backward` restrictions and lane
lists close only the other direction, and a conditional restriction (`no @ (wet)`) stays in the tags
of the object. A one-way way carries the note `mtbo-access=one direction only, along the OSM way` (or
`against`); it names the direction of the OSM way, and `freemapper:source_id` names the way. A way with
no open direction, a value that cannot be read or a condition without a rule stays for survey.
Background features use the symbols of the selected map kind. The symbol set also holds 502.1 (unpaved road),
823 (track end point), 717 to 719 (obstacle, forbidden to pass, dangerous section, purple), 824 to 826 (areas where off-track riding is permitted) and 827 to 830 (narrow rides)
for you to place in Mapper; the map build does not draw them. The build places the one-way chevron 841 on
one-way ways. The brown point symbols (109 to 112, 113.1, 113.6 and 115) carry a white mask of 0.1 mm, which
ISMTBOM asks for under them on the areas 824 and 826; it is not seen on white, yellow or green.

Ways that reference an OSM barrier node, such as a gate, cycle barrier or bollard tagged
`bicycle=no`, also go to the paths candidates. The candidate carries the node ID and its relevant
tags. Run `fetch` again to add this information to a project fetched with an older version.

A gate open to the public (`barrier=gate` with `access=yes` or `permissive`, not locked) opens the fence or wall
it stands in. On the map, every fence or wall from OpenStreetMap or ALKIS within 2 mm on paper of such a gate gets an
opening of the norm's 1.0 mm, centred on the gate (ISSprOM 2019-2 §3.3). A gate with conditions stays closed.
The whole fence or wall without the opening lies in the layer "gate-fences": if the gate is shut at times,
switch the layer on and replace the pieces on the map with the whole fence. A fence piece below 3 mm is
shown as a wall (ISSprOM 2019-2, 518).

`--training` omits those survey lines and isolated dashed ways below their minimum lengths. The export
reports short dashed sections that remain on the map, as well as tight gaps in the network and between
buildings. Check access, riding speed, junctions
and off-track permissions in the field before using the map for training. See the [synthetic example](../../examples/mtbo-preview/README.md)
and, with real data, the [Rauener Berge](../../examples/mtbo-rauener-berge/).

## 8. What the templates show

The examples show the Kreuzgymnasium Dresden. Orthophoto, terrain and surface model: Quelle: GeoSN,
dl-de/by-2-0, Daten geändert.

| Template | Picture |
|---|---|
| **Orthophoto:** top view, 20 cm per pixel. Good for paths, squares and vegetation, but trees hide the ground. | [![Orthophoto](images/orthophoto-thumb.webp)](images/orthophoto.jpg) |
| **nDSM (height above ground):** yellow 0.3–1 m (walls, benches, cars), orange 1–2.5 m (hedges, fences, playground equipment), light green 2.5–8 m (bushes, sheds), dark green above 8 m (trees, houses). Shows what stands, also under trees. | [![nDSM on the orthophoto](images/ndsm-thumb.webp)](images/ndsm.jpg) |
| **Hillshade:** the terrain as if lit from the north-west. Shows banks, hollows and earth walls. | [![Hillshade](images/hillshade-thumb.webp)](images/hillshade.jpg) |
| **Slope:** the darker, the steeper. Helps with banks and stairs. | [![Slope](images/slope-thumb.webp)](images/slope.jpg) |
| **Local relief:** the terrain minus its smoothed mean (over about 5 m on sprint maps, 3 m on schoolyard maps, 8 m on forest maps). Light is higher than the surroundings, dark lower; the general fall of the ground is gone. Shows mounds, hollows, banks and ditches that the hillshade hides on a slope. | – |

The **contours** are on the map with the default profile, and in the terrain layer of the candidates with `safe`: every 1 m on schoolyard maps, every 2.5 m on sprint maps,
every 5 m, in flat land every 2.5 m or in steep land every 10 m on forest maps ([Forest maps](#forest-maps)), every fifth one an index contour. They are computed from the terrain model and smoothed. For the map
they are a draft, not a finished result. A sprint project that an earlier version made with contours every 2 m keeps them;
`--contour-interval 2.5` changes it, `--contour-interval 2` gives a new map 2 m.

From the terrain model come further candidates the contours miss:

- **Small knolls** (109) and **small elongated knolls** (110): a mound at least 1 m high on sprint maps
  (0.5 m on schoolyard maps), narrower than 5 mm on paper and at least 10 m, that rises clearly from its
  foot. An elongated knoll is turned along its length.
- **Small depressions** (111): the same, as a hollow.
- **Boulders** (204) and **large boulders** (205): a knoll that lies on a bare-rock area (OpenStreetMap
  `natural=bare_rock`, symbol 214) is a rock tower or a block, not a knoll of the ground. From 1 m high freemapper
  draws it as a boulder (204), from 2 m as a large boulder (205), without rotation. The height is cut off at 6 m.
  The terrain of a rock town such as Adršpach (520 of 522 knolls on rock, most above 4 m) becomes a field of black
  dots, as real maps show it. A rock area that OpenStreetMap lacks keeps its brown knolls.
  When three or more boulders stand so close that their symbols would leave less than the minimum gap of 0.15 mm
  (0.55 mm centre to centre, measured on the symbols), they are merged into one boulder cluster (207) at their centre.
  The measure grows with the symbols: 8.25 m on a forest map at any scale, 2.2 m on a sprint map. On sprint maps this
  hardly ever happens with today's terrain model: the knolls stand at least 5.4 m apart.
- **Rock face areas** (206): a connected patch at least 70° steep is drawn as a black area in plan shape when it is at
  least 0.3 mm² and 0.25 mm wide (the minimum sizes of 206, measured on the symbols: 4.8 m² and 1 m on a sprint map,
  67.5 m² and 3.75 m on a forest map, at any scale). Sprint maps of a rock town, such as the Adršpach map of 2009,
  draw it this way. A face that reaches past the edge of the terrain model is missing, and a gap inside one (a crack,
  a level ledge) is filled. A bank or cliff that runs along a face is dropped, because the area shows it already. Contours stop at the area and do not run through the black. The
  area is a candidate of the terrain layer. The limit (the face threshold) can be set: `--face-slope <degrees>` on
  `init`, `derive` or `run`, in the field "Face threshold" on the area page, or as `face_slope_deg = 75` in
  `freemapper.toml`; `auto` gives the default of 70° back, 55° to 85° are allowed. A map that is built already needs
  `derive` and `export --force` afterwards. On Adršpach the default gives 310 areas.

  | Value | When | What happens |
  |---|---|---|
  | 65° | Rock towns with sloping walls, when the default areas look too small | More and larger areas (Adršpach: 8.4 % of the ground), steep slopes turn black too. |
  | `auto` (70°) | Rock towns such as Adršpach, quarries, rock drops | The default (Adršpach: 5.2 % of the ground). |
  | 75° | Only real walls | Fewer areas (Adršpach: 2.5 %) with ragged edges. |
  | above 80° | (not useful) | Hardly any areas are left. |

  Where there is hardly any rock (low mountains, parks), the threshold changes little: there are few areas anyway.
  This was measured on Adršpach only, the values for other areas are estimates; when in doubt look at the candidates
  in the layer "Terrain".
- **Earth banks** (104) and, from 3 m high, **impassable cliffs** (201): a narrow, steep strip that takes
  most of its height difference within a few metres. A plain slope does not count. The ticks point down.

None come at buildings, in water, or next to walls, fences and banks that are already drawn; a bank is left
out only when most of it lies at a building. Knolls and
depressions do not come on residential, mixed, commercial and traffic land or in allotments, where they are
mostly heaps, garden mounds, courtyards or ramps; depressions not within 8 m of a building either. A cliff along
a street or a building is mostly a retaining wall and is offered as an impassable wall (515). A bent or
kinked step is split into pieces that follow it. The terrain
model has one height per metre, so it misses walls narrower than about a metre and shows road embankments
as banks. Check each one in the terrain. A bank may turn out to be a wall, a cliff a staircase. Everything from the terrain model belongs to the group
`landforms` (see below), banks, cliffs and retaining walls too: with `full` or `--content-set landforms=map` they
go straight onto the map. `slopes=map` takes only the banks of ALKIS and OpenStreetMap and, where freemapper reads the landscape model
(Bavaria, Hesse, Mecklenburg-Vorpommern, Rhineland-Palatinate, Saxony-Anhalt and Schleswig-Holstein), its
earth walls, rocks and cave entrances.
The group `slopes` also holds the scree of OpenStreetMap (`natural=scree`, symbol 210 stony ground): the
default profile puts it onto the map, `slopes=candidates` holds it back.

**Steepness threshold.** The slope angle from which a patch of terrain counts as steep when freemapper looks for
earth banks and cliffs can be set: `--steep-slope <degrees>` on `init`, `derive` or `run`, in the field "Steepness
threshold" on the area page, or as `steep_slope_deg = 55` in `freemapper.toml`; `auto` gives the default back (about
27°). 15° to 80° are allowed. A map that is built already needs `derive` and `export --force` afterwards. The threshold
changes only what comes from the terrain model (the banks and cliffs of the group `landforms`), not the cliffs from
OpenStreetMap. It holds for banks and cliffs alike: a bank is less steep than a wall, so a high threshold loses the banks
(Nikolsdorfer Wände: 16 banks at the default, none at 55°).

| Value | When | What happens |
|---|---|---|
| `auto` (27°) | Hills, parks, towns, ordinary forests | Every strip steeper than that may be an earth bank or a cliff. |
| 40° to 50° | Steep valleys and slopes with many rock bands (not tested) | Fewer banks on ordinary steep slopes. |
| 55° to 60° | Rock towns and gorges where almost every slope is steep | The steep pieces part, and more walls are found one by one. |
| 65° to 70° | Only the steepest walls | A few very high walls are left. |

Why it is needed: where almost every slope is steep, the steep cells join into one patch, and a patch that is not long
and narrow counts as a slope, not as a wall. This was measured on one area, the Adršpach rock town, with the 2 m model of
the Czech ČÚZK: at the default 47 % of the area was steep and 92 % of that hung together; 1 cliff candidate of 30 m
was left. At 50° there were 6 of 230 m, at 55° 11 of 610 m, at 60° 11 of 470 m, at 65° 11 of 430 m and at 70° 4 of
170 m. That is little for terrain of hundreds of single towers: the search finds long, narrow walls, not towers, which
the 2 m model shows only as knolls. The values for other areas are estimates; when in doubt try 55° and look at the
candidates in the layer "Terrain". A line that runs down the slope instead of along the contours is the centre line
of a steep patch and no wall; freemapper drops it at every threshold.

### Vegetation from laser point clouds

In Brandenburg, Berlin, North Rhine-Westphalia, Rhineland-Palatinate, Saarland, Bavaria, France, Sweden, Switzerland, the
Netherlands, Finland and, with `FREEMAPPER_BE_LIDAR=1`, Flanders freemapper can derive the vegetation from the classified
laser point clouds of the survey agencies: open land
(401), runnable forest (405), the green shades 406, 408 and 410, and undergrowth (407, 409). It counts in every
3 m cell how many laser returns reach the ground and how many stay at the heights that slow a runner. That
shows more than the nDSM, which only sees the crowns. The green shades follow the layer a runner moves through:
of all returns below 3 m, the share that lies between 0.8 and 3 m. From 20 % a cell is 406, from 35 % 408, from
50 % 410 (ADR 0138). The crowns above do not count. The outlines are traced on a raster three times finer and
slightly blurred, so that they follow the edge of the vegetation instead of the 3 m steps of the cells (ADR 0136).

The group `vegetation` goes to the candidates in every profile (ADR 0237). The point clouds are large: per square
kilometre tile freemapper loads about 160 MB in Brandenburg, about 240 MB in Berlin (about 100 MB as LAZ in the
cache), mostly 50 to 165 MB in North Rhine-Westphalia, mostly 110 to 500 MB in Rhineland-Palatinate, about 40 MB in
Saarland and mostly 100 to 600 MB in Bavaria; a park
usually needs two to four tiles. `fetch` loads them into the shared cache; `--content-set vegetation=off` (or the area page) keeps it from doing so. `derive` writes `data/vegetation.geojson` from them, and the export puts
the areas into their own layer of the candidates, `laser-vegetation`. There are none at buildings, in water or on paved areas; roofs that ALKIS no
longer has are recognised by their laser echoes too. Where the map already has a park or a wood from ALKIS, the
candidate shows only the part of another class.

It is checked on Sanssouci, the Volksgarten in Cologne, the Stadtpark in Mainz, the Viktoriapark in Berlin and
the old town of Saarlouis.
Reeds and shrubs at a shore come out as 410. Every flight the six states publish was made without leaves,
between December and March, and the green shades are set on such flights. On the Schmausenbuck in the Nürnberger
Reichswald (flown on 20 December 2021) they were measured against the canopy height of the summer pictures: 71 %
of the thickets come out green and 7 % of the tall forest. Young pole stands, with crowns at 3 to 8 m and a clear
stem space, stay runnable forest (405). LVGL thinned the Saarland point cloud to one point per 0.5 m; freemapper
still finds the crowns there, but the green shades come in scattered patches. When the Geoportal Berlin changes
an archive, freemapper loads its tiles again. The date on the Bavarian candidates is the day of the flight, which freemapper reads from
the laser points (20 December 2021 on the Schmausenbuck). Older flights do not name it; there it is the day the
file was made. When tiles of different days lie under a map, the candidates carry the oldest, in every state. The point
cloud can be some years older than the orthophoto. Check the areas against the orthophoto and in the terrain. When
space is short, the point clouds are the first part left out. The other states have no point-cloud source yet. Saxony took its point clouds off its download area in November
2026.

#### Setting the green thresholds and reporting results

The thresholds are tuned on leaf-off flights in Germany and have not been checked in the terrain everywhere
(ADR 0240). A project can set its own:

| Place in the value | Class | Measure | Default |
|---|---|---|---|
| 1st, 2nd, 3rd | 406, 408, 410 | share of the returns between 0.8 and 3 m among all below 3 m | 20, 35, 50 % |
| 4th, 5th (optional) | 407, 409 | share of the returns between 0.2 and 0.8 m among these and the ground returns | 35, 56 % |

Lower values give more green, higher ones less. The first three values must rise, and so must the last two; 1 to 100
are allowed, decimals with a dot. The switch is `--green-thresholds` on `init`, `derive` and `run`; it is saved as
`green_thresholds_pct` in `freemapper.toml`. `auto` gives the defaults back. Through MCP the parameter is
`green_thresholds`. The area page and the program window have no field for it yet.

One download is enough for trying. After it you only compute again:

```sh
freemapper run <folder> --pdf-candidates
freemapper derive <folder> --green-thresholds 15,28,45
freemapper export <folder> --force --pdf-candidates
```

`--force` replaces the map (the old one stays as `.bak`). Try in a project folder of its own, not in one you have
already mapped in.

Reports are welcome, best as an [issue on GitHub](https://github.com/HenryJobst/freemapper/issues): the area
(country, coordinates), the day of the flight if known, the values used, what really grows there (kind of forest,
thicket, undergrowth, season of the visit) and a screenshot of map and orthophoto at the same place.

### Vegetation from the orthophoto

Where neither the cadastre nor OpenStreetMap nor height data show the vegetation, freemapper can have it estimated
from the orthophoto. A model of the French mapping agency IGN classifies every pixel of the photo; that gives areas:

| The model sees | Symbol |
|---|---|
| coniferous wood, broadleaved wood, scrub | 405 |
| meadow, field, ploughed land | 401 |
| vineyard | 414 |

The setting is per project, for sprint maps only, and off at first:

```sh
freemapper run <folder> --photo-vegetation candidates
```

| Value | Effect |
|---|---|
| `off` (default) | No model, no extra download. |
| `candidates` | The areas lie in a candidate layer of their own, `templates/candidates-photo.omap`, with `--ocad` also in `ocad/<name>-candidates-photo.ocd`. The check print shows them too. |
| `training` | Like `candidates`, and the areas also go onto the training map. |

They never go onto the base map. The switch works with `init`, `derive` and `run` and is saved as `photo_vegetation`
in `freemapper.toml`. Through MCP the parameter has the same name. On the area page and in the program window it is
under "Map" as "Vegetation from the orthophoto"; on schoolyard and forest maps it is disabled.

**An existing project.** After you turn it on you need `run` (or `fetch` before you compute again):
freemapper has to download the model and get the residential land from OpenStreetMap. `derive` and `export` alone
are not enough; the run says so in a warning. An existing map is kept as always. It does not list the new layer; open
it in OOM with *Templates > Open template…* or write the map anew with `--force`. An existing training map is kept
too: for `training`, delete `<name>-training.omap` (with `--ocad` also `ocad/<name>-training.ocd`) and call
`run --training` without `--force`. When you turn the setting off, the next export removes the layer.
An existing map that already lists it keeps it in its list of templates although the file is gone.

**Gaps only.** The model fills only what would otherwise be walkable area:

- Where the map or another candidate layer already has an area (buildings, cadastre, OpenStreetMap, point clouds),
  that area stays.
- On residential land from OpenStreetMap (`landuse=residential`) nothing is added, so that private gardens are not
  coloured. When OpenStreetMap has no residential land in the map area, a warning says so; then check the areas for
  private ground.
- Where the nDSM shows trees, no open land is added.
- Areas below 100 m² are left out. A pixel counts from a confidence of 0.6.

If the model finds nothing, there is no layer. The objects carry `freemapper:source=photo-model`.

**What you need for it.** An orthophoto of the area: without one (in Norway, Great Britain and Northern Ireland, for
example) a warning says so and the map is made without the areas. The first time, freemapper downloads the model,
98 MB, into the shared cache. It runs on your computer; the orthophoto is not sent anywhere for it. A trial run for
Brisighella (Italy, a section of about 840 × 680 m) took 92 seconds and needed about 1.4 GB of memory at its peak.
Larger areas need more. The model takes about 75 seconds per km² on an Apple M1, about 20 minutes at the largest
area (4 km × 4 km), and every `derive` (also in `run`) runs it again. A call by a script or an assistant needs a long
timeout or has to run in the background.

**Results of a trial.** In Brisighella (a spring photo) it produced 61 areas of wood and 71 of open land. Wooded slopes
and fields fit well. The limits:

- Vineyards and olive groves came out as open land. Not one area was 414.
- Where OpenStreetMap has no residential land, private gardens were painted as open land.
- The model does not see heights. Scrub and thickets come as 405 like wood, with nothing about runnability.
- Bare trees in photos taken without leaves are underestimated.
- The model was trained on French imagery. Photos coarser than 0.2 m are scaled up; what that costs has not been
  measured.

The areas are estimates. Check each one against the orthophoto and in the terrain, and remove private ground before
you pass a map on or let people run on it.

### What goes straight onto the map

Not everything freemapper finds is equally reliable. What was surveyed officially (ALKIS, the Berlin
registers) goes straight onto the map. What is guessed from OpenStreetMap, the street survey or the terrain
stays a candidate and appears only in the template. You set how this is divided before the map is made:

| Profile | Effect |
|---|---|
| `safe` | Every object stays where the build puts it: buildings, ALKIS areas (traffic, water, parks) and OSM paths with a known surface go onto the map. Walls, fences, trees, OSM ponds, paths without a known surface and everything else uncertain stay candidates. |
| `balanced` (default) | The objects of the cadastre, the registers and the street survey go onto the map: streets and squares with kerbs and green strips. Stairs, walls, fences, hedges, water, trees, tree groups, paths, railways, banks, passages, monuments, towers and above-ground pipelines also come from OpenStreetMap, which is often the only source there. The contours go onto the map too. The areas that shall not be entered along railway tracks go onto the map (and the points in them go); other such areas, which rest on a guess, street furniture and lamps, OSM parks, and the knolls, depressions, banks and cliffs from the terrain model stay candidates. For pipelines (528, 529) the norm requires the symbol to be explained in the legend; writing it is the mapper's job. |
| `full` | Everything goes onto the map, as on the check print. |

Single groups can differ: `walls`, `fences`, `hedges`, `slopes`, `stairs`, `trees`, `water-features`,
`monuments`, `furniture`, `passages`, `contours`, `landforms`, `vegetation`, `out-of-bounds`, `paths`, `streets`,
each `map`, `candidates` or `off`. Without a choice of its own `vegetation` goes to the candidates in every profile (see above).

```sh
freemapper run <folder> --content balanced --content-set fences=candidates --content-set contours=map
```

The choice is stored in the project, in `freemapper.toml`:

```toml
[content]
profile = "balanced"
fences = "candidates"
contours = "map"
```

`init`, `export` and `run` take `--content` and `--content-set`; an assistant through MCP sets `content` and
`content_set` on `create_project` and `start_pipeline`. A new `--content` replaces earlier exceptions,
`--content-set` alone adds to them. You see the result after `export --force`.

## 9. What to check in the terrain

freemapper saves you drawing the base, not the walk through the terrain. Check above all:

- **Buildings:**
  - Are outline and passages right?
  - Are new buildings missing, or demolished ones still there?
  - Each building's data currency is in its object tags.
- **Paved areas** (sprint): in Saxony, street areas include the grass and tree strips at their edges. In
  Berlin freemapper cuts out the surveyed green strips (chapter 13); tree pits and green that the street
  survey does not know stay inside. In both states squares are only candidates.
- **Canopies and passages:** in every state except Saxony, Saxony-Anhalt and Baden-Württemberg, canopies and carports from
  ALKIS are map objects (522), and with the default profile so are building passages and arcades (chapter 13). Are the canopies
  still there? Is a passage open, or does it have a gate?
- **Fences, walls, hedges:** they come from OSM and the nDSM, in Berlin also from ALKIS and the street
  survey, in Brandenburg, Bremen, Hesse, Mecklenburg-Vorpommern, Lower Saxony and North Rhine-Westphalia
  also from the full ALKIS. Can they be crossed? Are there gates?
- **Out-of-bounds areas:** private grounds, allotment gardens, railway land, and on schoolyard maps
  everything outside the school grounds.
- **Berlin** (chapter 13):
  - Canopies and carports from ALKIS are map objects (522). Are they still there? Where a canopy meets a
    building, freemapper cuts it at the wall. This can leave narrow slivers.
  - Building passages and arcades are on the map with the default profile, and only among the candidates with `safe`. Is the passage open, or does it have a gate?
  - Stairs: the walking direction comes from the terrain model. If a stair rises less than 0.3 m in it,
    freemapper guesses. A stair at a building or monument leads up to it, any other one runs across its
    short side. These stairs carry the tag `freemapper:direction=guessed`. Check them first. Short stairs
    under about 2 m often look flat in the terrain model at 1 m resolution.
  - Wide stairs such as stadium stands come as several parallel 532.9 lines, one symbol width plus 0.15 mm apart (the norm's minimum gap), tagged
    `freemapper:size=wide`. Keep a few, or draw an area.
  - Walls: where ALKIS has both edges and the centre line of a wall, the candidates show two or three
    parallel 515 lines. Take one and delete the others. ALKIS has no height. Whether a wall can be crossed
    is for you to decide in the terrain.
  - Trees: species and crown are in the tag `freemapper:baum`, e.g. `Tilia cordata, Krone 12 m`. The tree
    cadastre can be older than the trees on the ground. Trees on school grounds and private land are mostly
    not in it.
  - Street survey: it was recorded from 2014 to 2016, so it is about ten years old. Streets rebuilt since then
    are in it as they were. Check curbs, railings, walls, furniture and green strips in the terrain. If a green
    strip that freemapper cut out has been paved since, the paved area has a white spot. Fill it from the
    orthophoto.
  - Guessed survey dates: candidates with `freemapper:currency_guessed=yes` and paved areas with
    `freemapper:cut_currency_guessed=yes` have no readable survey date. freemapper then sets 2014-01-01.
    Check these places first.
  - Railings, traffic barriers and crash barriers are 518 candidates (impassable). Where people can climb
    over them, use 516.
  - Buildings: a Berlin building's data currency is its footprint date from the building heights of 2022,
    often years before the fetch. Buildings added since 2022 have no date.
- **Banks and bridges:**
  - The cadastre area of a body of water can include the bank slope. Move the bank line to the water's
    edge, using the orthophoto.
  - The bank line runs across bridges. Cut it there by hand.
  - The cadastre often records a road bridge as road area. The water then ends at the bridge, and a bank
    line runs across the river. Delete that line in OOM and extend the water area under the bridge.
  - Where two water areas almost meet, such as those of two states at the border in mid-Rhine, freemapper
    closes gaps under 0.5 m. A bank line in the middle of a river therefore stands for a wider gap in the
    cadastre. Check in the orthophoto whether there is land.
  - Water from the cadastre is always uncrossable (301), because the cadastre has no depth. Shallow
    water that you can wade through becomes a crossable body of water (302).
  - Water from OSM is on the map with the default profile, and only among the candidates with `safe`. Are the pond and the fountain still there? Does the ditch
    carry water?
- **Brandenburg** (chapter 13):
  - The full ALKIS often records a wall as its two edges (`Mauerkante, links` and `Mauerkante, rechts`).
    Where both edges face each other, run nearly parallel and lie closer than 0.55 mm on paper (2.2 m at
    1:4000), freemapper draws one 515 line in the middle. It carries `freemapper:alkis=Mauer (Mauerkanten
    gepaart)` and names the other edge in `freemapper:also`. Thicker walls stay two lines: keep one, or
    draw the wall as an area. A gate in only one edge also breaks the middle line, so check gaps in the
    orthophoto.
  - The data currency of these candidates is the date the object version entered the cadastre, not a survey
    date. A fence can have changed since.
  - Potsdam trees are all 418, because the city data has no crown size. Mark large trees as 417 yourself. Each
    tree carries its own survey date, some of them from 1993.
- **Thinned points:** where two point symbols would come closer on paper than the norm allows, freemapper
  keeps the larger one. The kept point names the others in `freemapper:generalized`. Rows of street trees stay
  single tree symbols. Where they stand closer than the symbols allow, some of them are dropped. Check the
  gaps in the terrain, and move symbols apart where both objects matter.
- **Tree groups as areas:** three or more trees form a group when they stand closer than 2.5 mm on paper
  (10 m at 1:4000) or their crowns come within 0.5 mm of each other. A row stays points, such as the trees of
  an avenue or a street, also with trees on both sides. Each tree of the group claims a circle of 5 m radius,
  or its crown if that is larger. If half of that lies on paving, the group becomes paved area with scattered
  trees (501.3), provided it takes in at least 9 trees. Otherwise it becomes forest (405) when the crowns
  cover at least half of the area, else open land with scattered trees (402). When a group holds trees on
  paving and trees beside it, such as the trees of a square and a grove on the lawn next to it, freemapper
  splits it at the edge of the paving and classifies the two parts on their own. A dense grove whose crowns
  nearly touch becomes forest, also when single trees round it bring the cover of the whole group below
  half. Those trees become 402 beside it. On the sprint map the white
  forest shows on the park's yellow or on the brown of the walkable area without an outline. On the
  schoolyard map, whose base is white, a forest that does not lie half on open land (401 to 404) gets a
  distinct vegetation boundary (416) as a dotted outline. Where the area ends at a building, water, an
  out-of-bounds area, paving or a path, this boundary is left out. freemapper cuts roads, squares, paved
  candidates and paths (505, 506, 507 at their width on paper) out of forest and 402, so that no area covers
  a path. Where a piece is then below the minimum size, its trees stay points. A strip only one row of trees wide falls out of the area and stays
  points. The area and its boundary carry `freemapper:source=generalization` and list the trees in
  `freemapper:source_id`. Their tag `freemapper:generalized` gives the number of trees and the crown cover.
  Large trees (417) stay points on a 402 area. Without a measured crown, freemapper assumes 12 m for 417 and
  5 m for 418, which is usually too small for park trees. Compare the outline with the orthophoto. In the
  cadastre a park is park throughout: wooded parts without tree data stay yellow, draw them as 405
  yourself.
- **Overlapping walls, fences and hedges:** where two of these lines run parallel and closer than their
  symbols may come on paper (half their widths plus 0.15 mm between two black lines, at least 1.5 m for two
  sources), the weaker line loses that stretch. The better source wins (register before ALKIS before street
  survey before OSM), and for one source the stronger symbol: wall 515 before fence 518 before hedge 410.1
  before retaining wall 513.2. Two lines of one source with the same symbol stay, because they are two
  objects. A wall running parallel within 0.5 m of a building outline is dropped there, because the outline
  already draws it. Leftover pieces under 1 mm are dropped, and a line that ends at another stays whole. The
  winning line names the cut one in `freemapper:also`. A tree within 1 m of one of these lines is dropped, and
  the line names it in `freemapper:generalized`: in a hedge it belongs to the hedge, at a wall or fence its
  symbol covers the line. In Park Sanssouci the OSM retaining walls of the terraces give way to the ALKIS
  walls this way. Check on site which walls a runner can jump down (513.2), and move a real fence next to a
  wall aside instead of leaving it out.
- **Hidden points in out-of-bounds areas:** ISSprOM allows no feature in an out-of-bounds area (520) except very
  prominent ones. A point candidate inside a 520 candidate stays in the candidates, tagged `freemapper:hidden=520`,
  but the check print and the training map leave it out. On schoolyard maps this hides every point off the school
  grounds. If the area is not out of bounds after all, or a very large tree stands in it, take the point over from the
  candidates.
- **Furniture and playground equipment:** it comes from OSM, in Berlin on schoolyard maps also from the
  street survey and the lighting cadastre. It is often incomplete.
- **Contours:** small banks and steps show better in the hillshade, slope or local relief; the knoll and
  bank candidates point to them. The contours run through buildings, ways and paved areas, as ISSprOM 2019-2 (101)
  asks. They are broken only at stairs, at the small landform symbols (105, 109 to 112, 115; on forest maps not at
  the earth wall 105), below cliffs drawn and in water from the cadastre (ADR 0140).
- **Fence ticks:** a closed fence has them inside, as the norm wants, and so has one whose ends nearly meet or that
  runs round an area (three sides of a plot, an arc round a sports ground). Otherwise they point to the olive green area
  beside the fence, away from a way along the fence, and to the park. With the same area on both sides freemapper
  takes the side where the ticks overdraw nothing.

## 10. Map as PDF

Three switches write a print-ready map in A4 or A3, two more set the scale bar and the source lines:

| Switch | File | Content |
|---|---|---|
| `--pdf` (or "with a PDF" to the assistant) | `<name>.pdf` | the map: exactly the objects of the OOM file, so no candidates |
| `--pdf-candidates` | `<name>-candidates.pdf` | the check print: the map plus every candidate, true to position |
| `--training` | `<name>-training.omap`, `<name>-training.pdf` | the training map: map and candidates, cleaned up for printing and running |
| `--pdf-scale-bar` | | draws the scale bar on the PDFs |
| `--pdf-sources auto\|full\|credit-only` | | chooses the source lines on the PDFs (default `auto`) |

You can combine the switches; the files then sit side by side in the project folder. `export` and `run` take all
five, the MCP server as `pdf`, `pdf_candidates`, `training`, `pdf_scale_bar` and `pdf_sources`. freemapper does not
store the choice in the project: it applies to that call.

[![Check print as PDF](images/training-map-thumb.webp)](images/training-map.jpg)

*The check print of the Kreuzgymnasium. Quelle: GeoSN, dl-de/by-2-0, Daten geändert; © OpenStreetMap
contributors.*

The map PDF holds only what the OOM map holds: buildings, areas, water, the walkable area on sprint maps and the
north lines, plus the title, the scale number, the contour interval, the data credits and the freemapper credit
line. The scale bar is missing because German orienteering maps usually have none. If you want it, add
`--pdf-scale-bar`; the number "Scale 1:4000" ("Maßstab 1:4000" in a German map) is always in the title block.

**Language of the margin.** The texts on the margin of the map (scale line, credit lines of OpenStreetMap and freemapper) are
German or English. `init` takes the language of the program (`--lang`, `FREEMAPPER_LANG`, system language: German for German,
English for every other), or the one you pass with `--map-language de|en` (also on `derive` and `run`). It is saved in
`freemapper.toml` as `map_language`; a project without the key stays German. After a change, `export --force` writes the
margin anew. Through MCP the parameter is `map_language` (`create_project` and `start_pipeline`). The credit lines of the data sources are not translated.

**Source lines on the PDF.** The sources with their licences sit under the title block. freemapper prints up to five
lines as they are (`--pdf-sources auto`, the default). A longer list, for example nine lines in Berlin, is shortened
step by step: `dl-de/zero-2-0` sources of one provider become one line, long names get short forms ("K5" for "Karte
1:5000 von Berlin (K5)"), lines are joined with " · ", and last the `dl-de/zero-2-0` lines shrink to the names of
their providers and the block points to "Full sources: ATTRIBUTION.txt in the project folder" (on a map with a German
margin "Vollständige Quellen: ATTRIBUTION.txt im Projektordner"). A block that leaves no source out has no such line.
The lines for OpenStreetMap, for every other licence (`dl-de/by-2-0`, CC BY) and for
freemapper stay word for word. `--pdf-sources full` never shortens, `--pdf-sources credit-only` prints only the
freemapper line. Legally, ODbL and `dl-de/by-2-0` require naming the source when you pass the map on. With
`credit-only` you name it yourself; freemapper reminds you. The freemapper line with the project address is
in every mode and cannot be switched off. `ATTRIBUTION.txt` in the project folder and the OOM and OCAD maps always
list every source.

The colours are CMYK values after the IOF Printing and Colour Definitions Rev. 4 (valid from 1 December
2024), the same as in the OOM and OCAD files. If your printer prints brown or green clearly differently,
compare with the IOF Print Test Sheet and adjust the colours.

### The check print

On the check print every candidate becomes a map object, also the uncertain ones. Only points inside an
out-of-bounds candidate, unreachable passages and the cliffs the generalization took away are left out (chapters 7
and 9). Every object lies where its source has it, even where symbols cover each other. Take it into the terrain to
check the map and the candidates. Up to version 0.21.0 it was called the training map.

> Note on the change: up to version 0.8.0, `--pdf` wrote the map with candidates and a scale bar.
> That is now `--pdf-candidates --pdf-scale-bar`.

### The training map

The training map is a map of its own next to the base map (`<name>.omap`). You print it and run on it as it is.
For that freemapper takes the objects of the map and every visible candidate together and cleans them up so that no
symbol lies on another and the gaps of the norm are kept. The base map stays as it is: with the candidates it is the
material for mapping, true to position and complete.

```sh
freemapper run kreuzgymnasium --training
freemapper export kreuzgymnasium --training --ocad
```

This writes `<name>-training.omap` and `<name>-training.pdf`, with `--ocad` also `ocad/<name>-training.ocd`. The OOM
file links the same raster templates as the map, but no candidates. On the area page the option is called "Training
map", for the AI assistant `training`. Scale bar and source lines work as for the other PDFs.

An existing training map stays, so that a run does not overwrite one that was printed or passed on. `run --training`
then says "Kept the training map …, so that a run does not overwrite one that was printed or passed on; delete it or
pass --force to renew it" and goes on; `export --training` stops with a message. To renew it, delete it or pass
`--force`. `--force`
writes it again and replaces the base map too; the old files stay as `.omap.bak`.

What the training map does differently from the map, step by step:

1. Lines that meet end to end become one line: ways, stairs, railways, watercourses, banks, fences, walls and
   contours. The dash pattern then runs through. An opening between walls or fences narrower than the norm's 1.0 mm,
   a gate of 1.5 m say, is widened to 1.0 mm; both ends are shortened by the same length.
2. Street furniture (531, such as lamps, waste baskets and bicycle stands) on streets and squares goes; in a park it
   stays. Single trees (417, 418) in a forest area (405) go as well, because the white forest is the trees; on open
   land they stay.
3. Open land of a park is yellow only where the nDSM shows no trees; the rest stays white forest. freemapper reads the
   tree cover `data/tree-cover.tif` for this, which `derive` writes: everything from 3 m up, mostly trees, but also
   pavilions. Without an nDSM the park stays as it is.
4. Inside olive green areas (520) only buildings, canopies, water, railways and contours stay. A way, a stair too,
   stays in full when it leads through: when it reaches the edge at two places that no wall and no fence bars. Of
   every other way a beginning of 1 mm stays at each open place, so that a runner is not surprised by a path
   branching off. Where a fence or wall stands there, the map shows only that. A passage stays only where a way that
   stays runs through it. What lies on the edge, such as the fence round the garden or the road beside it, stays.
5. Lines of one kind that run side by side inside the norm's gap become one line on their middle: the two
   carriageways of a road, two railway tracks, two paths. The wider symbol stays. Where the two part, both stay and
   meet in a fork. On a forest map a sidewalk, cycleway or tram track that runs close beside a road goes, because
   ISOM draws the road alone; where a path runs beside the road only for a stretch, only that stretch goes. On a
   sprint map paths and tracks may lie on the street area, so nothing changes there.
6. A line that comes closer to another object than the norm's gap moves away from it by what is missing, at most
   0.5 mm on paper (2 m at 1:4000, 5 m at 1:10 000). A fence drawn on a stream or right beside a path then stands
   beside it instead of being cut. The line bends back to its course over a short ramp, or moves whole when most of
   it is too close. It moves only when that brings it too close to nothing else; otherwise step 8 cuts it as
   before. Fences, walls and banks keep their tick side. The line then carries `freemapper:generalized` with
   "shifted: gap to …".

   After steps 5 and 6 a path end that touched a line touches it again: a path that ended on a merged or moved
   line ends on it, and one that ended on a sidewalk that went ends on the road.
7. A point symbol (a tree, a monument, a fountain and the like) that comes too close to a way, a building, water, a
   fence or another point moves to the nearest free spot, at most 1.5 mm on paper (6 m at 1:4000, 15 m at
   1:10 000), but never into olive green. Of two points the smaller moves. It then carries `freemapper:moved`. If it
   finds no spot, it stays where it is and goes in step 8 if it is too close to another symbol there. Trees on
   streets and squares stay where they are.
8. Where two symbols cover each other or come closer than the norm's gap (0.15 mm between two lines, enlarged like
   the symbols), the one with the lower rank gives way. The rank falls from buildings through water, railways,
   roads, paths, watercourses and stairs, fences, walls and cliffs, banks and contours down to the points. The
   stretch is cut out, crossings stay. If more than half of an object is in conflict, it goes whole; a stretch
   close to two symbols counts once. Walls and impassable fences are only cut, never left out whole, because a
   runner meets them in the terrain. Contours run
   through buildings and ways and give way only to banks and cliffs. A fence or wall along a stair stays: the norm
   draws it with the stair.
9. What is below the norm's minimum size goes: short pieces of line, stairs under three steps (1 mm) and small areas
   of open land, forest and green. A short piece that ends on a line of its kind that stays, stays too; for ways,
   stairs and railways every way counts, so a path cut into pieces by steps stays when one end meets a longer
   way. Two short pieces do not keep each other. A stair too short to draw between two ways is drawn as the way
   (it carries `freemapper:generalized`); one at a dead end goes.

   A short way piece that linked ways before step 5 stays as long as those ways stay, also where step 6 or 8 moved
   its ends off them; a small ring stays when it links two ways.

   Last, a line end that touched a line before step 5 and lost it in step 8 or 9 is drawn onto what is left of that
   line, when that lies within 0.5 mm plus the gap and the moved line keeps its gap to everything it keeps apart
   from. A path that ended on a sidewalk that went beside a road is drawn onto the road, from as far as the sidewalk
   lay. Where nothing is left in reach, the end stays free and the summary line counts it: `Line ends left free: 1
   where a way met another way, 2 at other lines`. The first number counts ends of ways that met another way; each
   is a break in the way network. The second counts the rest, mostly ends on a fence, ditch or earth bank that gave
   way to a third object. Where two lines lay on each other and one was cut for the other, the gap is meant and
   nothing is drawn back.

On forest and sprint maps the training map also generalizes the cliffs more than the map (chapter 7).

In Berlin the street survey also has the carriageways. On the training map of a sprint map they are drawn inside the
street areas in the darker brown of heavy traffic (501.11, 50 % brown), and the kerb lines inside the street areas
go. The edge of the street area stays. ISSprOM 2019-2 (501) says: "Edges within paved areas are generally not
represented, unless they serve navigation". The base map and the check print do not draw the
carriageways. They are hidden candidates. The layer of the paths (`templates/candidates-paths.omap`) and its OCAD
file hold them, so OOM and OCAD show them there as dark brown areas over the streets. They are survey data like the other candidates and can
help when you map the streets.

If objects still keep too little gap after all steps, a warning gives the length in mm; look at those places in OOM.

Do not map on the training map. freemapper builds it from the downloaded data and the content settings, not from
the `.omap` files, so corrections you make in OpenOrienteering Mapper never reach it. What it moves or leaves out
is in the base map and the candidates, true to position. To write only the training map again, delete
`<name>-training.omap` (with `--ocad` also `ocad/<name>-training.ocd`) and call `run --training` without `--force`;
the PDF is written again with it. `--force` replaces the base map as well. The uncertain objects of the training map
come from the candidates; check the course in the terrain before an event, best with the check print.

### Views of the training map

For forms of training freemapper leaves something out of the finished training map: `freemapper run --training --view
<view>` (or `export`) writes `<name>-training-<view>.omap` and its PDF beside the full map, with `--ocad` also
`ocad/<name>-training-<view>.ocd`. The map is not computed again, the view is a selection from it. The training map
itself stays as it is.

| View | What stays |
|---|---|
| `no-paths` | everything but roads, paths and stairs (502 to 507, 501.6 to 501.8, 532), for Ultimate maps in the forest |
| `brown-only` | only brown symbols (contours, banks, knolls, depressions, pits), for contour orienteering; the north lines go |
| `no-north-lines` | everything but the north lines |

`--view no:505,506` leaves symbols out by code, `--view only:101,102` keeps only these; `+` combines views
(`no-paths+no-north-lines`), and the option can be repeated. The frame (title, scale, sources) and the base fill
always stay. A run keeps existing view files unless you pass `--force`. The MCP tool `start_pipeline` takes the same
views as `training_views`. On the area page they appear under the "Training map" box as three more boxes and a field for a view of your own; "Without paths" and "Brown only" can be chosen on forest maps only. freemapper-print applies the same views to any `.omap` (`--view`) when you only want to print.

Where a view leaves out a road or path that runs through open land, a park or other vegetation areas, freemapper closes
the strip with the area beside it. The base map and the training map stay as they are. freemapper-print does not close
such strips.

## 11. OCAD

If you draw in OCAD instead of OpenOrienteering Mapper, freemapper also writes the map as OCAD files, with candidates
and templates.

With `--ocad` (or "with an OCAD file"), freemapper writes the folder `ocad/`:

- `<name>.ocd`: the map in OCAD 12 format, with georeferencing, buildings and the templates as
  background maps;
- `<name>-candidates-<layer>.ocd`: the candidates, one map per layer (`terrain`, `water`, `vegetation`, `laser-vegetation`, `paths`,
  `barriers`, `features`, `out-of-bounds`, with [vegetation from the orthophoto](#vegetation-from-the-orthophoto) also `photo`), listed as hidden background maps;
- the template images with world files.

The base map `<name>.ocd` holds every symbol of the standard of its map kind, so you can keep drawing in OCAD at
once. The candidate files and the training map hold only the symbols their objects use. The symbols are
placeholders with the right number and colour, but simple graphics. For the exact graphics, load the official
symbol set in OCAD:

1. Choose *Symbol › Load Colors and Symbols from …*.
2. Pick the set: ISSprOM 2019 for sprint maps, the IOF school set 2019 for schoolyard maps, ISOM 2017-2 for
   forest maps.

OCAD then replaces the placeholders by number. The OCAD output has not been checked in every OCAD
version yet; feedback is welcome (chapter 17).

## 12. Permit notes

Whoever plans a race or a training on a map asks for permission first: the municipality for streets and
squares, the lower nature conservation authority in a protected area, the operator of a school, a park or a
palace garden. On request freemapper writes the file `permits.md` for this. For the map area it names the
administrative units, the protected areas and the known operators, and whom that usually means asking.

The file is a hint, not legal advice. The competent authorities decide. You still need their permit, and you
still have to ask them.

### Making the notes

The notes are made only when you ask for them, and only then does freemapper ask the BfN and the BKG and the open
services of the state, or in other countries the services of the country instead.

- In the terminal, after the map was fetched once:

  ```sh
  ./freemapper permits kreuzgymnasium
  ```

  Or together with the map: `./freemapper run kreuzgymnasium --permits`. If something fails there, `run`
  prints a warning and the map stays.
- On the area page, tick "Permit notes" among the options (chapter 6).
- Tell the AI assistant, for example: "Also make the permit notes for the project." It shows you the text
  once it is done.

In Germany `permits` asks the two federal services and the open services of the state (table under "Data sources and
licences"), abroad the services of the country, and reads the OSM extract that is already in the cache. In North Rhine-Westphalia it downloads
three files for the whole state, two of Wald und Holz NRW and the water protection areas, about 32 MB together;
in Brandenburg the water protection areas of the LfU, about 4 MB. freemapper keeps these files in the cache
(folder `permits`) and downloads them again only when the server has a newer one. When the server cannot be
reached, it uses the kept one. It does not
download an extract. Without one the notes leave OpenStreetMap out and say so; `freemapper fetch` downloads
it. It all takes about half a minute, most of it for reading the OSM extract.

With `--offline`, `permits` reads only the data an earlier run stored in the project and writes the same text.
freemapper stores the map area with the data. If the area is no longer exactly the same polygon, even when it only
got smaller, the command stops: the data were stored for another map area. `permits` ends with an error (exit code
1) when not a single source could be read. If only one source is missing, the file is written all the same and a
warning names the missing source.

The project folder then holds:

| File | What it is |
|---|---|
| `permits.md` | the notes to read, in the program language |
| `permits.json` | the same content for programs |
| `data/permits/` | the answers of the services and the OSM findings, for `--offline` |

A new fetch replaces the files. One that reads no source at all leaves them as they were. `freemapper.toml` and
`ATTRIBUTION.txt` do not change, and nothing of it shows on the map, in the candidates or in the PDFs.

### What the file holds

It starts with the note that it is not legal advice. These sections follow:

- "Administrative units" names the state, the Kreis or kreisfreie Stadt, the Amt or Verwaltungsgemeinschaft
  where there is one, and the Gemeinde, each with its share of the map area in percent. A unit that touches
  less than 0.5 % of the area stands in a list of its own, "Touched at the edge".
- "Protected areas (BfN)" names national parks, national natural monuments, nature reserves, FFH areas, bird
  protection areas, biosphere reserves with their zones, landscape protection areas and nature parks. Each
  comes with its share, the date it was designated, the legal basis, the link to the legal text where the BfN
  has one, for FFH and bird protection areas the link to their Natura 2000 site page, and the data year.
- "More protected areas from OpenStreetMap" names protected areas the BfN does not list, such as a protected
  landscape feature.
- "Operators and owners according to OpenStreetMap" names who runs or owns parks, gardens, sports grounds,
  schools, churches, cemeteries, woods, railway land, attractions and historic places. freemapper does not read
  residential land or houses, listed houses included, and no gardens that belong to a home or are closed to the
  public (`garden:type=residential` or `private`, `access=private` or `no`). It reads no phone numbers or e-mail
  addresses either.
- "Classified roads according to OpenStreetMap" names the Autobahnen, Bundes-, Landes- or Staats- and
  Kreisstraßen that run through the map area, with their number (`ref` in OSM, such as "B 96" or "St 2045").
  For each class a hint says that the road traffic authority orders a closure or a crossing with marshals, and
  who usually keeps the road. A course may cross an Autobahn only on bridges or through underpasses. Municipal
  roads without a number are not named; the Gemeinde is in charge of them (see the hint on the Ordnungsamt).
- In Berlin up to five sections from the Geoportal Berlin follow "Administrative units" (see "Berlin" below).
- In Hamburg up to five sections from the Geoportal Hamburg follow (see "Hamburg" below).
- In Brandenburg, Berlin, Hamburg, North Rhine-Westphalia, Saarland, Saxony and Schleswig-Holstein "Forest
  administration" follows, in North Rhine-Westphalia and Schleswig-Holstein also "State forest" (see "Forest administration" below).
- "Hints" says whom a finding usually concerns, for example: "Protected areas concern the lower nature
  conservation authority (untere Naturschutzbehörde), usually the Landkreis Märkisch-Oderland." or "In a
  nature reserve you usually have to keep to the paths." The hints name the kind of office and the unit, never
  a person or an address.
- "Sources and data date" says for each source whether and when it was read, with its credit line and licence.

A section whose source was not read says so. Where several sources fill one section and one of them was not
read, the section keeps what the others found and names the missing source below its heading: it may lack
entries then.

A map in Germany that reaches over the border also lists what the neighbouring country found there, in sections
of their own. The hints of such a map name only German authorities and say nothing about those findings; ask the
authorities of the neighbouring country about them.

### Berlin

When the map area lies in Berlin, freemapper also asks six services of the Geoportal Berlin (`gdi.berlin.de`),
one of them for the forest administration (see below).
Their sections follow "Administrative units":

- "Bezirke" names each district (Bezirk) with its share of the map area.
- "Green spaces" names the public green spaces with their Bezirk, dedication (Widmung) and share. The parts of a
  park count as the park ("Viktoriapark, Rosengarten" counts as "Viktoriapark"). Public playgrounds are only
  counted.
- "Land of the state and of the Bund" says from the Liegenschaftsplan what share of the map area belongs to the
  state of Berlin ("Land Berlin" in the data) and what share to the Bund ("Bundesrepublik Deutschland"). There
  is one line per owner, never a list of parcels. Any other owner the data might name is not named: those
  parcels share one line, "Other public owners".
- "Monuments" counts the monuments per kind (Baudenkmal, Gesamtanlage, Ensemble, Gartendenkmal) and links up to
  20 entries of the Denkmaldatenbank Berlin. Rare kinds get their links first; the other entries are counted.
- "Natural monuments and other protected objects" names natural monuments (trees and boulders as points, and
  areas), protected landscape features and areas with special rules, with the ordinance where the data name it.
  A tree counts when it stands in the map area.

The hints then name the Bezirksamt, for each Bezirk that is more than an edge of the area (0.5 % or more): the
Ordnungsamt and the Straßen- und Grünflächenamt, the lower monument authority where a monument of the area lies
in that Bezirk, and the lower nature conservation authority where a natural monument or protected landscape
feature does. Only an object that lies in edge Bezirke alone names its edge Bezirk. The owner hint gives the
shares of the state and the Bund; for the rest it stays with the extract from the land register.

If a service is down, its section says that the data were not read, and the table of sources says "not reachable". Without the
Bezirke the general hint for Berlin and Hamburg comes back. Nature reserves, landscape protection areas, FFH and
bird protection areas and the nature park still come from the BfN, not from the Geoportal.

### Hamburg

When the map area lies in Hamburg, freemapper asks six services on `geodienste.hamburg.de`:

- "Districts" names each of the seven Bezirke with its share.
- "Green spaces" names the public green spaces of the Grünplan with Bezirk and share. An area without a name of
  its own is listed by its kind, such as "Parkanlagen".
- "Monuments" counts garden monuments, ensembles and listed buildings. The list also names the architects of the
  buildings; freemapper takes none of it, not even into `data/permits/`.
- "Forest administration" names the Revierförsterei of the Stadtwald with its Bezirksamt; "Forest functions and
  protected forest" names the Bannwald and the Erholungswald with its rating.
- "Water protection areas" names each water protection area with its zone.

The hints name, for each Bezirk that is more than an edge, the Bezirksamt with its Fachamt Management des
öffentlichen Raumes and, when a monument lies in the area, the Denkmalschutzamt Hamburg. Without the Bezirke the
general hint for Berlin and Hamburg comes back.

### Monuments

Monuments come from Berlin, Hamburg and Saarland and from the open services of the monument offices of Hesse
(DenkXweb, with a link into the list), Baden-Württemberg (Kulturdenkmale, Gesamtanlagen, archaeological monuments
and Grabungsschutzgebiete), Bremen (Einzeldenkmale and Ensembles, with a link), Saxony (Kulturdenkmale),
Brandenburg (Bau-, Garten- and Bodendenkmale, Denkmalbereiche), Rhineland-Palatinate (Einzeldenkmäler,
Denkmalzonen, bauliche Gesamtanlagen), North Rhine-Westphalia and Schleswig-Holstein. Schleswig-Holstein has no
service, only its list as one file for the whole state (about 52 MB, new each week): freemapper downloads it the
first time and keeps it in the cache, later only when the server has a newer one. Archaeological monuments and
Lübeck's monuments are not in it. The section "Monuments" counts them by kind and
links up to 20 into the state's list where the service has a link. When monuments lie in the area, a hint says
whom to ask: in Berlin and Hamburg the Bezirksamt or the Denkmalschutzamt, elsewhere the lower monument authority
(untere Denkmalschutzbehörde), usually the Landkreis or the kreisfreie Stadt, in some states the Gemeinde; the hint
names the Kreis and the Gemeinde from VG250.

In North Rhine-Westphalia the data are still being gathered and not every Gemeinde is in them yet: no monument in
the notes does not mean none lies in the area. In Brandenburg the Baudenkmale of the city of Potsdam are missing; the
city keeps its own list. The notes say both below the part of the state, and the hint on the lower monument
authority comes there without a finding too, saying that the data cannot tell for sure. A kreisfreie Stadt, in
Baden-Württemberg a Stadtkreis, is the lower authority itself. Hesse's archaeological monuments are points that stand for an area
of about 300 m, as the service says. Lower Saxony, Bavaria, Mecklenburg-Vorpommern and
Saxony-Anhalt are still missing: their licence is unclear or forbids adaptations, or there is no service for the
whole state.

### Natural monuments and protected biotopes

Naturdenkmale, geschützte Landschaftsbestandteile and legally protected biotopes (§§ 28 to 30 BNatSchG) are not in the
BfN's data. The notes name them from the services of the states:

| State | Naturdenkmale | Landschaftsbestandteile | Protected biotopes |
|---|---|---|---|
| Berlin | yes | yes | yes, the certainly protected ones |
| Brandenburg | yes, as of 2017 | yes, as of 2017 | yes |
| Hamburg | yes | – | yes |
| Saarland | yes | – | yes |
| Saxony | areas only | – | yes |
| Saxony-Anhalt | yes, without single trees | yes | – |
| Lower Saxony | yes | yes | – |
| Rhineland-Palatinate | yes | yes | – |
| Bavaria | yes | yes | – |
| Baden-Württemberg | yes | – | – |
| Schleswig-Holstein | almost only Kreis Schleswig-Flensburg | Kiel, Lübeck, Plön, Schleswig-Flensburg, Stormarn | – |
| Hesse | – | – | yes, mapping of 1992 to 2006 |
| North Rhine-Westphalia | – | – | yes, without the type |

The section "Natural monuments and other protected objects" names trees with their species and areas with their
share; biotopes of one type are one line. When protected biotopes lie in the area, a hint says that whatever can
destroy them or harm them considerably is forbidden: controls and legs belong outside them, or the lower nature
authority is asked. For natural monuments and protected biotopes a hint names the lower nature authority, outside
Berlin and Hamburg with the Kreis from VG250. Where the data have gaps, they stand below the part of the state. In
Baden-Württemberg the LUBW allows commercial use of its biotopes only on request, so they are left out. Schleswig-Holstein reports its Naturdenkmale and Landschaftsbestandteile through the INSPIRE service of the state; so far it holds only those of the Kreise and towns named, the lower nature authority knows the others. Mecklenburg-Vorpommern follows. The data of Rhineland-Palatinate are under the Open Database License (ODbL), as OpenStreetMap's are.

### Water protection areas and forest functions

Water protection areas with their zone come from Baden-Württemberg, Berlin, Brandenburg, Hamburg, Hesse, North
Rhine-Westphalia, Saarland and Schleswig-Holstein, and from Saxony for the forest only. In Baden-Württemberg each
zone names the lower water authority in charge (a Landratsamt or a Stadt), and the hint names it too; zones I and
II come joined there, as the LUBW does not publish zone I. For Bavaria, Lower Saxony, Bremen,
Mecklenburg-Vorpommern, Rhineland-Palatinate, Saxony-Anhalt and Saxony come the drinking water and medicinal
spring protection areas the states report to the Bundesanstalt für Gewässerkunde (BfG), without their zones and
with the BfG's note that the data are not complete everywhere; in North Rhine-Westphalia also the planned ones, marked "(geplant)". Forest functions from
Brandenburg (Naturwald, Totalreservat, closed areas, Erholungswald), Hamburg (Bannwald, Erholungswald), North
Rhine-Westphalia (Naturwaldzellen, wilderness development areas), Saarland (Naturwaldzellen, Urwald), Saxony
(Erholungswald, Naturwaldzellen, Bodenschutzwald) and Schleswig-Holstein (Naturwald), each from open services of
the state. In Saarland the listed buildings come with them. A water protection area gets a hint
with its zone: in zones I and II events are usually ruled out, in zone III usually possible, and the lower water
authority says what the ordinance allows. When the data give no zone, the hint names both cases. Recreation
forest, protected forest, natural forest and closed forest areas each get a hint whom to ask or what to avoid.

### Forest administration

An event in the forest needs the consent of the forest owners. In several states an organised event in the
forest must also be reported to the forest authority or allowed by it. Seven states publish the areas of their
forest offices openly:

| State | Office and unit | Source |
|---|---|---|
| Brandenburg | Forstamt and Revier of the Landesbetrieb Forst Brandenburg | map services of the Landesbetrieb (`www.brandenburg-forst.de`) |
| Berlin | Forstamt and Revier of the Berliner Forsten | Geoportal Berlin (`gdi.berlin.de`) |
| Hamburg | Revierförsterei | Geoportal Hamburg (`geodienste.hamburg.de`) |
| North Rhine-Westphalia | Regionalforstamt and Forstbetriebsbezirk of the Landesbetrieb Wald und Holz NRW, and the state forest | two files on `www.opengeodata.nrw.de` |
| Saarland | Revier of the SaarForst Landesbetrieb (state forest only) | Geoportal Saarland (`geoportal.saarland.de`) |
| Saxony | Forstbezirk and Revier of the Staatsbetrieb Sachsenforst (in charge in the state forest; for other forest the lower forest authority of the Landkreis or the kreisfreie Stadt) | two map services of Sachsenforst (`www.forsten.sachsen.de`), asked at points |
| Schleswig-Holstein | Revier of the Schleswig-Holsteinische Landesforsten, and the state forest (state forest only) | Umweltportal (`umweltgeodienste.schleswig-holstein.de`) |

The section "Forest administration" names each office with its unit and its share of the map area. The area of
an office can take in towns and fields as well; in Brandenburg every map area lies in a Revier. "State forest"
(North Rhine-Westphalia only) gives the share of the map area that belongs to the state of North Rhine-Westphalia, with
the forest office that looks after it.

The forest hints and the section "Forest administration" come when the map area holds forest: on every forest
map, on any other map as soon as OpenStreetMap has forest or wood (`landuse=forest`, `natural=wood`) in the area,
however small, and also when there is no OSM extract and it cannot be told. A schoolyard or sprint map in the
middle of a town does not get them, even though the area lies in a Revier. The hints then name the office of
every area that is more than an edge of the map, with its Reviere or districts, and say that the forest owners
must agree. In the other states, or when the service could not be reached, only the hint on the owners' consent
and the forest authority remains, without an office. The state forest is among the owner hints on every kind of
map, whenever it lies in the area.

In North Rhine-Westphalia every row of the district file also names the forester with name, e-mail address and
phone numbers. freemapper takes none of it: it keeps only the names of the office and the district, also in
`data/permits/`.

### Limits

- The BfN merges the protected areas of the states once a year and marks the data "Nicht für Planungszwecke
  geeignet." (not suitable for planning). A new or changed protected area can be missing. The authorities of
  the state decide.
- VG250 is generalised to the scale 1:250 000. A Gemeinde or Kreis at the edge of a small area can show up only
  because of that.
- An OSM protected area mapped as a relation of the type `boundary` can be missing. The parts from the BfN and
  VG250 are not affected.
- Berlin and Hamburg are one unit each in VG250. The notes name the Bezirk from the Geoportal Berlin and the
  Geoportal Hamburg.
- The Geoportal Berlin says that for the protected objects only the official analogue maps are legally binding.
  The notes quote that sentence word for word below the table of sources.
- Owners of land are not in open data, except the state and the Bund in Berlin. The notes say how to get an
  extract from the land register.
- The notes name forest offices only in Brandenburg, Berlin, Hamburg, North Rhine-Westphalia, Saarland, Saxony and
  Schleswig-Holstein (in Saarland and Schleswig-Holstein for the state forest only). Saxony-Anhalt and
  Mecklenburg-Vorpommern have no open service with areas freemapper may read; their forest administrations have
  been asked. The service of Rhineland-Palatinate turns freemapper away. For the other states no open service was
  found.
- Sachsenforst answers only for single points. freemapper asks at the centres of up to 25 cells over the map
  (cells of at least 50 m, so a schoolyard gets a few), up to 50 requests. Each answer counts for its whole cell:
  the shares are estimates, and a small Naturwaldzelle or an inner water zone between two points can be missing.
  The notes say so below the part of Saxony, and for an empty section they write that nothing is named at the
  points asked. The drinking water zones of the service lie in the forest only. `permits.json` marks such a source
  with `"sampled": true`.
- Who owns a private or municipal forest is in no open data.
- The notes name water protection areas in every state. The BfG's areas have no zone; whether an event is
  possible, the lower water authority says. Monuments come from eleven states (see "Monuments").

### Data sources and licences

| Source | Service | Credit line in the notes |
|---|---|---|
| Administrative areas 1:250 000 (VG250) of the Federal Agency for Cartography and Geodesy (BKG) | `sgx.geodatenzentrum.de` | `© BKG (<year>) dl-de/by-2-0, Datenquellen: https://sg.geodatenzentrum.de/web_public/gdz/datenquellen/datenquellen_vg_nuts.pdf` |
| Protected areas in Germany of the Federal Agency for Nature Conservation (BfN) | `geodienste.bfn.de` | `© Bundesamt für Naturschutz (BfN) (<year>), Schutzgebiete in Deutschland; Nutzungsbestimmungen für die Bereitstellung von Geodaten des Bundes (GeoNutzV). Nicht für Planungszwecke geeignet.` |
| OpenStreetMap | extract in the cache | `© OpenStreetMap contributors, ODbL` |
| Geoportal Berlin: Bezirk borders, green spaces, Liegenschaftsplan, monuments, protected objects, forest administration (Berlin only) | `gdi.berlin.de` | `Für die Nutzung der Daten ist die Datenlizenz Deutschland - Zero - Version 2.0 anzuwenden. Die Lizenz ist über https://www.govdata.de/dl-de/zero-2-0 abrufbar.` |
| Geoportal Hamburg: Bezirk borders, Grünplan, monuments, forest in Hamburg, forest functions, water protection areas (Hamburg only) | `geodienste.hamburg.de` | per service `Datenlizenz Deutschland Namensnennung 2.0, Quellenvermerk: Freie und Hansestadt Hamburg, <office>` with the office the service names |
| Umweltportal Schleswig-Holstein: state forest with its Reviere, Naturwald, water protection areas (Schleswig-Holstein only) | `umweltgeodienste.schleswig-holstein.de` | `Quellenvermerk: LfU SH; Lizenz: Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| LUBW Landesanstalt für Umwelt Baden-Württemberg: water protection zones with the authority in charge (Baden-Württemberg only) | `rips-gdi.lubw.baden-wuerttemberg.de` | `Grundlage: Daten aus dem Umweltinformationssystem (UIS) der LUBW Landesanstalt für Umwelt Baden-Württemberg` (terms of use for data of the UIS) |
| Landesamt für Denkmalpflege Hessen (DenkXweb): Kulturdenkmäler, Gesamtanlagen, archaeological monuments (Hesse only) | `geodienste.denkx.de` | `Datenlizenz Deutschland – Namensnennung – Version 2.0 (dl-de/by-2-0); Quellenvermerk: Landesamt für Denkmalpflege Hessen (LfDH)` |
| Landesamt für Denkmalpflege Baden-Württemberg: Kulturdenkmale, Gesamtanlagen, archaeological monuments, Grabungsschutzgebiete (Baden-Württemberg only) | `owsproxy.lgl-bw.de` | `… mit Angabe der Datenquelle: dl-de/by-2-0: Landesamt für Denkmalpflege im Regierungspräsidium Stuttgart, www.denkmalpflege-bw.de` |
| Landesamt für Denkmalpflege Bremen: Einzeldenkmale, Ensembles (Bremen only) | `geodienste.bremen.de` | `Creative Commons Namensnennung (CC-BY), Quellenvermerk: Freie Hansestadt Bremen, Senator für Kultur` |
| Landesamt für Denkmalpflege Sachsen: Kulturdenkmale (Saxony only) | `cardomap3.idu.de` | `Landesamt für Denkmalpflege Sachsen, Creative Commons Namensnennung 3.0 Deutschland (CC BY 3.0 DE)` |
| BLDAM: Baudenkmale, Gartendenkmale, Denkmalbereiche, Bodendenkmale (Brandenburg only) | `gis-bldam-brandenburg.de` | `© Denkmaldaten/BLDAM <year>`; Bodendenkmale: `Quelle: © Denkmaldaten/Brandenburgisches Landesamt für Denkmalpflege und Archäologisches Landesmuseum (BLDAM), dl-de/by-2-0` |
| Landesamt für Denkmalpflege Schleswig-Holstein: list of monuments, one file for the state (Schleswig-Holstein only) | `opendata.schleswig-holstein.de` | `Landesamt für Denkmalpflege Schleswig-Holstein; Lizenz: Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| Generaldirektion Kulturelles Erbe: Einzeldenkmäler, Denkmalzonen, bauliche Gesamtanlagen (Rhineland-Palatinate only) | `www.geoportal.rlp.de` | `Datenlizenz Deutschland – Namensnennung – Version 2.0 (dl-de/by-2-0); Quellenvermerk: GDKE RLP` |
| Land NRW: monuments under the Denkmalschutzgesetz, still being gathered (North Rhine-Westphalia only) | `www.wfs.nrw.de` | `Datenlizenz Deutschland – Zero – Version 2.0 (https://www.govdata.de/dl-de/zero-2-0)` |
| Bundesanstalt für Gewässerkunde (BfG), WasserBLIcK: drinking water and medicinal spring protection areas (Bavaria, Lower Saxony, Bremen, Mecklenburg-Vorpommern, Rhineland-Palatinate, Saxony-Anhalt and Saxony only) | `geoportal.bafg.de` | `© WasserBLIcK/BfG und Zuständige Behörden der Länder, <Jahr>; Lizenz: Creative Commons Namensnennung – 4.0 International (CC BY 4.0)` |
| Staatsbetrieb Sachsenforst: Forstbezirke and Reviere, Erholungswald, Naturwaldzellen, Bodenschutzwald, drinking water protection zones in the forest (Saxony only) | `www.forsten.sachsen.de` | `Datenlizenz Deutschland 2.0 – Namensnennung (dl-de/by-2-0) unter Angabe der Quelle: "Geodaten Sachsenforst"` |
| Geoportal Saarland: Reviere of the state forest, water protection areas, Naturwaldzellen, Urwald, listed buildings (Saarland only) | `geoportal.saarland.de` | `Quellenvermerk: © GDI-SL (<year>); Lizenz: Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| Landesamt für Umwelt Brandenburg: water protection areas (Brandenburg only) | `data.geobasis-bb.de` | `Landesamt für Umwelt Brandenburg (LfU), Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| Land NRW: water protection areas, set and planned (North Rhine-Westphalia only) | `www.opengeodata.nrw.de` | `Land NRW, Datenlizenz Deutschland – Zero – Version 2.0 (https://www.govdata.de/dl-de/zero-2-0)` |
| HLNUG: drinking water and medicinal spring protection areas (Hesse only) | `geodienste-umwelt.hessen.de` | `Lizenz: Creative Commons BY 4.0 (https://creativecommons.org/licenses/by/4.0/deed.de). Quellenvermerk für Daten: „Darstellung auf der Grundlage von Daten des Hessischen Landesamtes für Naturschutz, Umwelt und Geologie (HLNUG)“.` |
| LINFOS: Naturwaldzellen, wilderness development areas (North Rhine-Westphalia only) | `www.wfs.nrw.de` | `Open Data - Dieses Angebot vom Landesamt für Natur, Umwelt und Verbraucherschutz Nordrhein-Westfalen ist lizensiert unter der Datenlizenz Deutschland Namensnennung 2.0 (https://www.govdata.de/dl-de/by-2-0). Datensätze unter dieser Lizenz müssen bei Weiterverwendung mit dem Quellenverweis „Land NRW“ versehen werden.` |
| Landesbetrieb Forst Brandenburg: forest districts (Reviere) with their Forstamt, forest functions, Naturdenkmale and protected landscape parts (Brandenburg only) | `www.brandenburg-forst.de` | `Landesbetrieb Forst Brandenburg, Datenlizenz Deutschland – Namensnennung – Version 2.0 (https://www.govdata.de/dl-de/by-2-0)` |
| Wald und Holz NRW: forest districts (Forstbetriebsbezirke) with their Regionalforstamt, state forest (North Rhine-Westphalia only) | `www.opengeodata.nrw.de` | `Landesbetrieb Wald und Holz Nordrhein-Westfalen, Datenlizenz Deutschland – Namensnennung – Version 2.0 (https://www.govdata.de/dl-de/by-2-0)` |

`<year>` is the year of the fetch. The BfN gives no credit line of its own; freemapper built this one from the
name of the service, its terms of use and its access note. Keep the lines when you pass `permits.md` on.

freemapper sends the federal services, the Geoportale Berlin and Hamburg and the Landesbetrieb Forst Brandenburg only the
rectangle around the map area and its fixed name (User-Agent). From Wald und Holz NRW it downloads the files for
the whole state and cuts them itself; only the name goes there. Sachsenforst gets the points asked instead of the
rectangle, the BfG the rectangle. It asks other servers only as far as the table above names
them, and outside Germany those named in the section of the country. It asks
the services of a state only for a map area that lies there, and only through the hosts the adapter of that
state names. `adapters allow-host` does not apply to the federal
services.

### Permit notes in Poland

For a map area in Poland the notes come from Polish services, not from the BfN and the BKG: the nature
protection layers of the General Directorate for Environmental Protection (GDOŚ, `sdi.gdos.gov.pl`: national
parks, landscape parks, nature reserves, protected landscape areas, Natura 2000, natural monuments and more) and,
from the national boundary register (PRG, `mapy.geoportal.gov.pl`), the forest districts of the State Forests and
the administrative units. The section "Administrative units" comes first. It names the voivodeship
(województwo), the powiat and the gmina the map area lies in, each with its TERYT code and its share of the
area, so a map area on a border lists every unit it touches. The notes name no Kreis or Ordnungsamt, because
those do not exist there. They say that the administration of a park or reserve and the Regional Directorate for
Environmental Protection (RDOŚ) can usually say who is in charge, and that an event in the forest usually needs the
owner's consent. The gmina is named where the statutes make it the body to ask: for a natural monument, an
ecological site, a nature and landscape complex or a documentation site, the gmina council establishes the
object and its resolution says who supervises it and which bans apply, so the notes point to the gmina office for
that resolution (Nature Conservation Act, art. 44). For an event on streets they say that the traffic permit
(Road Traffic Act, art. 65, at least 30 days ahead) comes from the starosta for powiat and gmina roads, from the
mayor in a city with powiat rights and from the voivodeship marshal or the GDDKiA otherwise, and that the head of
the gmina (wójt, burmistrz, prezydent miasta) manages the gmina roads and decides on occupying the lane (Public
Roads Act, art. 19 and 40). For land that belongs to the gmina the same head manages it and represents the gmina
(Act on Gmina Self-Government, art. 30 and 31); the notes do not know which land is municipal, so they say "if".
The wójt does not issue the permit for an event on a road, and the Nature Conservation Act names no permit for an
event at a natural monument: the resolution decides. When the map area lies in several gminas, the hints name every one of them with its share and say that the head of each gmina is the body to ask for the part that lies in it. Mass events and assemblies get no gmina hint. Monuments come from the register of immovable monuments of the NID
(`usluga.zabytek.gov.pl`, one request per map area): the notes count the monuments in the rectangle around the map
area and name the most common names with their counts (at most ten). The register gives no positions, so the notes
say to check on the map where they lie. The hint names the permit of the voivodeship monument conservator for conservation, restoration and building
work at a monument (Act on the Protection of Monuments, art. 36 ust. 1) and says that since 3 June 2026 building work in
its surroundings and some other actions need only a notification, to which the conservator can object within 60 days
(art. 36aa); the Act names no run.
A second request asks the register of archaeological monuments (the book C of the register) the same way; its section
has the same form and its hint says that archaeological research and searching with metal detectors need the
conservator's permit (art. 36 ust. 1 pkt 5 and 12), that the permit for searches falls away on 1 January 2027 and is
replaced by the owner's consent plus a notification in the app of the ministry (art. 36b), and that registered
monuments and their 10 m belt are then closed to such searches (art. 36c). Sites that are only in the
archaeological record (AZP) and not entered in the register, are not covered. The Pomniki historii (monuments of
history) come from a third request to the same host; they have true positions, so the section tells monuments inside
the map area from those only in the rectangle around it and names them (ten at most per list). Only the State Forests
are in the data; private forest is not, and the notes say that the starosta supervises forest that the State
Treasury does not own. The German wording of these hints has not been read by a Polish speaker.
The notes are a hint, not legal advice. `--offline` reads what an earlier run stored, as in Germany.

### Permit notes in Czechia

For a map area in Czechia the notes come from Czech services, not from the BfN and the BKG (ADR 0201). The
Nature Conservation Agency (AOPK ČR, `gis.nature.cz`) gives the protected areas and objects: national parks (NP),
protected landscape areas (CHKO), their zones of nature protection, national nature reserves and monuments
(NPR, NPP), nature reserves and natural monuments (PR, PP) with their protective zones, the Natura 2000 sites for
habitats (EVL) and for birds (PO) and the memorial trees. RÚIAN of the ČÚZK (`ags.cuzk.gov.cz`) gives the
administrative units: the section "Administrative units" names the region (kraj), the district (okres), the
municipality with extended powers (obec s rozšířenou působností, ORP) and the municipality (obec) the map area
lies in, each with its RÚIAN code and its share, so a map area on a border lists every unit it touches. The
National Heritage Institute (NPÚ, `geoportal.npu.cz`) gives the cultural monuments and monument areas of the state
list with their positions; the notes count them by kind. Where a hint rests on a law, it names the provision:
in a national park organised events are banned outside the places the nature conservation authority has set aside
(Act 114/1992 Sb., § 16 odst. 1 písm. q), in its protective zone mass events need the authority's consent (§ 37
odst. 3 písm. d), and in a national nature reserve entering outside the marked paths is banned (§ 29 písm. d). A
mass sports, cultural or other social event in the forest needs the written consent of the forest owner and a
written notice to the office of the ORP at least 30 days ahead (Act 289/1995 Sb., § 20 odst. 5); work on a
monument or on a property in a monument reservation, zone or protective zone needs a decision or binding opinion of
the ORP office, for a national monument of the regional office (Act 20/1987 Sb., § 14 odst. 1 and 2); an event
that uses a road in a special way needs the permit of the road administration office (Act 13/1997 Sb., § 25 odst. 1
and 6 písm. d, § 40). The notes name the ORP and the municipalities of the map area for these. They say that
the Acts name no run or control as such where that is so. The forest owners are not in the data (the services of
the Forest Management Institute ÚHÚL answer with a faulty certificate), so the notes ask you to find them. The natural
parks (přírodní parky) and the protective zones of monuments are not covered. The Czech wording of the hints has
not been read by a Czech speaker. The notes are a hint, not legal advice. `--offline` reads what an earlier run
stored, as in Germany.

## 13. Regions and border areas

| State | Data from | Particulars |
|---|---|---|
| Brandenburg | LGB (also the full ALKIS), Landeshauptstadt Potsdam (trees) | orthophoto, terrain and nDSM in 1 km tiles; the nDSM is a laser nDSM at 20 cm; canopies as map objects; also fences, wall edges, hedges, monuments, fountains and ditches, on sprint maps embankment tops and bridges too (the content profile decides which of them go onto the map, chapter 8); in Potsdam the trees of the city map (see below) |
| Berlin | LGB (rasters), Geoportal Berlin (ALKIS, tree cadastre, K5, street survey, lighting, fountains, building heights) | the nDSM is computed from the image-based surface model: a bit softer, without thin objects such as lamp posts, but with parked cars; also canopies as map objects, stairs, walls, fences, hedges and trees (the content profile decides which of them go onto the map, chapter 8), and the K5 as a template; the surveyed green strips are cut out of the street areas, curbs, railings, furniture, lamps and fountains come as candidates, and buildings carry their footprint date (see below) |
| Saxony | GeoSN | orthophoto from the map service; the nDSM has only 1 m resolution, so hedges and narrow walls often show faintly; underground structures cannot be filtered out |
| Saxony-Anhalt | LVermGeo | the map is in UTM zone 32 (EPSG:25832), like all of the state's data; orthophoto from the map service, terrain and surface model at 1 m; the nDSM is as coarse as in Saxony |
| Hamburg | LGV | zone 32 like Saxony-Anhalt; orthophoto from 2026, but terrain and surface model from 2022: buildings of the last years are missing from the nDSM |
| Hesse | HVBG | zone 32; orthophoto flown in summer (2023 south-west, 2024 north, 2025 south); nDSM = DOM1 − DGM1 at 1 m from the laser scan (2019 to 2025 by region). In many areas the scan was flown in winter, without leaves, so the crowns of deciduous trees can come out lower than in summer. The scan can be from another year than the orthophoto (Frankfurt: scan 28.02.2023, orthophoto 19.08.2025). The height models come from the Downloadcenter, one zip per municipality; freemapper reads only the needed 1 km tiles. Squares without `bez` only as candidates; street areas include verges (no split); school grounds are called "Öffentliche Zwecke" |
| Schleswig-Holstein | LVermGeo SH | zone 32; the state was flown in two halves: 2024 (May/September, leaf-on) and 2025 (March to June: March/April leaf-off, May/June leaf-on); Norderstedt, for example, was flown leaf-off on 17.03.2025. The map service has no time choice. Terrain: DGM1 at 1 m from the laser scan (vintage 2005 to 2025 by tile; Norderstedt 10.03.2022). Surface model: image-based bDOM at 0.2 m (only the 2023 and 2024 vintages); the nDSM is bDOM − DGM1. freemapper downloads whole tiles of 105 MB for it (about 90 s each, no partial downloads), reduces them to 1 m and keeps only that copy. In the 2025 half the bDOM is two years older than the orthophoto: new buildings may be missing in the nDSM (freemapper warns). The Downloadportal sends an incomplete certificate chain; freemapper ships the missing D-TRUST certificate and uses it for that one server only. Squares without `bez` only as candidates; street areas partly without a verge split; school grounds are called "Öffentliche Zwecke"; the LGB's ALKIS spellings apply. At the Hamburg border freemapper reads the ALKIS and OSM extract of both sides; the rasters come from the state where the centre of the map area lies, and the Schleswig-Holstein tiles reach into Hamburg |
| Mecklenburg-Vorpommern | LAiV M-V | zone 33 (EPSG:25833) like Brandenburg. The orthophoto comes from the WCS service "DOP" (the map service carries a watermark) as JPEG and is a 256-colour palette image: slightly grainy, but good enough for tracing. Flown 2021 to 2025, March to October, mostly leaf-on (about 23 % in March/April, then leaf-off); Rostock, for example, on 14.08.2024. Terrain and surface: DGM1 and DOM1 at 1 m from the WCS; the nDSM is DOM1 − DGM1. The two models can come from different years (Rostock: DGM1 March 2024, DOM1 August 2024). The height models carry no NoData: freemapper keeps only the cells of the state's 2 km tiles. Areas beyond them (Brandenburg south of the tile edge, open sea outside the tiles) stay empty; sea and Bodden inside the tiles are 0 m. ALKIS comes from the LGB's OGC API (as in Brandenburg), with the WFS as fallback; the LGB's ALKIS spellings apply, school parcels are called "Bildung und Wissenschaft". At the Brandenburg border freemapper reads the ALKIS and OSM extract of both sides; the rasters come from the state where the centre of the map area lies |
| North Rhine-Westphalia | Geobasis NRW (Bezirksregierung Köln) | Zone 32 (EPSG:25832) for the whole state; the state reaches far west, but the map never uses zone 33. The orthophoto comes from the WMS service, because the tiles exist only as JPEG 2000. Flown in 2022 and 2024 to 2026, partly leaf-off, partly leaf-on; the flight date is per tile. Terrain and surface: DGM1 and DOM1 at 1 m from 1 km laser tiles, both from the same flight; names and dates come from the tile list, not from the directory. The laser survey is paused until winter 2026/27, the newest data is from February 2025; the nDSM is DOM1 − DGM1. ALKIS from the WFS with the LGB spellings and a more detailed land-use value, school buildings are called "Allgemein bildende Schule". OSM from the extracts of the five Regierungsbezirke (Arnsberg, Detmold, Düsseldorf, Köln, Münster) instead of the 917 MB statewide one; an area on a district border reads both. At the Hesse border freemapper reads the ALKIS of both states; the rasters come from the state holding the centre of the map area |
| Lower Saxony | LGLN | Zone 32 (EPSG:25832) for the whole state. The orthophoto comes from the map service (WMS), terrain and surface (DGM1 and DOM1 at 1 m) come from the WCS service. The WCS service delivers the height models in pieces of 2 km. A 4 km area therefore takes four requests per model and, with the orthophoto, a few minutes to fetch. The LGLN STAC search gives the data currency: the flight date of the newest orthophoto and the date of the newest height model at the centre of the map area. Flown 2024 to 2026, three quarters in spring (February to April, leaf-off), the rest from May to October (leaf-on). freemapper reports with the flight date whether the trees were in leaf; Hannover-Südstadt, for example, was flown leaf-off on 06.03.2025. The nDSM is DOM1 − DGM1 from the laser scan, both models from the same flight. The scan is mostly from 2016 or 2017 (2025 at the coast and along the Elbe and Weser), so it is often 5 to 9 years older than the orthophoto (Hannover-Südstadt: scan 18.04.2016). If the DOM1 is more than two years older, freemapper warns with both dates, because new buildings and young trees can be missing from the nDSM. ALKIS from the WFS with the LGB spellings; freemapper recognises underground garages by their position below ground; squares without `bez` only as candidates; school buildings are called "Allgemein bildende Schule", school parcels "Bildung und Wissenschaft". Bremen and Bremerhaven are a state of their own (below). If an area in Lower Saxony reaches into Bremen, the orthophoto is white there; buildings and land use come from Bremen's cadastre there. At the borders to Bremen and Hamburg freemapper reads the ALKIS and OSM extract of both sides; the rasters come from the state holding the centre of the map area |
| Rhineland-Palatinate | LVermGeo RP | Zone 32 (EPSG:25832) for the whole state. The orthophoto comes from the map service (WMS), because the tiles exist only as JPEG 2000 of 105 to 155 MB per 2 km block. The service ends at the state border, and beyond it the orthophoto is white. The service gives no flight date, only a date of creation per block. freemapper takes it as the flight date, because all these dates fall between May and September, mostly on consecutive days, and the images show trees in leaf. So the project entry labels the date "Aktualität (Erstellung)", and the messages say `date of creation`. Flown 2022 to 2025, every two years, always in summer and so leaf-on; the Görres-Gymnasium in Koblenz, for example, on 25.08.2025. Terrain and surface: DGM1 and DOM1 at 1 m from 1 km laser tiles, both from the same flight. The scans are from 2022 to 2025, each flown from February to April, leaf-off. The file name of each tile contains the year of the scan. freemapper reads it from the LVermGeo RP laser-scan flight index `Laserbefliegung`, which gives the flight days per tile; the last flight day is the date in the project entry (Koblenz: 06.04.2024). 14 tiles north of Trier have no flight year there (as of November 2026). For them freemapper reads the state's Metalink file (about 11 MB per model), but only if the area contains such a tile. freemapper keeps the file and reuses it online for 30 days, then downloads it again. Offline it uses the kept file at any age. A tile that stays without a name stays empty, and freemapper says why. If the server answers 404 for a tile of the index, freemapper reports it as missing and asks again only after 30 days. The size estimate counts 1.5 MB per DGM1 tile and 3 MB per DOM1 tile, plus the Metalink file when it is needed. The nDSM is DOM1 − DGM1. Scan and orthophoto are at most three years apart, and in a quarter of the tiles the scan is the newer one. Because the scan was flown without leaves, the crowns of deciduous trees can come out lower in the nDSM than in the orthophoto. ALKIS from the WFS with the LGB spellings; the land use has finer subtypes, for example Wohnbaufläche "Offen" and "Geschlossen". freemapper recognises underground garages by their position below ground; squares without `bez` only as candidates; a building with several names has them joined by `;` in one field. School buildings are called "Allgemein bildende Schule", school parcels "Bildung und Wissenschaft". At the Hesse border (Mainz and Wiesbaden) freemapper reads the ALKIS and OSM extract of both states; Wiesbaden and Mainz-Kastel belong to Hesse and are not in the Rhineland-Palatinate OSM extract. The rasters come from the state holding the centre of the map area. If it lies in Mainz, the orthophoto is white across the Rhine, but the height models reach over |
| Saarland | LVGL | Zone 32 (EPSG:25832) for the whole state. The orthophoto (flown in 2025) comes from the map service (WMS); the date the service gives per 2 km block as its update ("Aktualisierung") counts as the flight date. Terrain and surface: DGM1 and DOM1 at 1 m from the laser scan of 2025. The LVGL publishes them as six archives, one per district (0.6 to 1.3 GB); freemapper reads only the 1 km tiles of the area out of them, about 2 MB each, and keeps them in the cache. Beyond the state border the templates stay empty. The cadastre comes from the service "ALKIS Vereinfacht" of the Geoportal Saarland. freemapper does not use the products the LVGL charges for (bDOM20, DOM025, older orthophotos). |
| Baden-Württemberg | LGL | Zone 32 (EPSG:25832) for the whole state. The orthophoto comes from the map service (WMS); a second service gives the flight date per 1 km tile, and the date of the tile at the centre of the area counts. The map service ends at the state border, and the orthophoto is white beyond it. Terrain: DGM1 at 1 m from the laser scan. Surface: the nDOM1 of the LGL, the height above the terrain, computed from the aerial images of a summer flight. It shows the trees in leaf and usually comes from the flight of the orthophoto or the one before it. The LGL publishes both models as one archive per 2 km block; freemapper reads only the 1 km tiles of the area out of them, about 3.5 MB each, and keeps them in the cache. Where the nDOM1 lacks a tile, the nDSM template stays empty, and freemapper names the tile. The cadastre comes from the ALKIS service of the LGL. It holds whole buildings only, so no canopies and passages come from the cadastre, and it has no class of its own for the green beside a street: street areas include it. OSM comes from the extracts of the four Regierungsbezirke. |
| Bremen | Landesamt GeoInformation Bremen (also the full ALKIS) | Zone 32 (EPSG:25832) for the whole state, that is Bremen and Bremerhaven. The orthophoto comes from the map service (WMS), which has one layer per flight and city; freemapper takes the newest colour flight of each city (2025 in both, 10 cm). The service names the year of a flight only, so the project entry says "Bildflugjahr" next to the date. Terrain and surface: DGM1 and DOM1 at 1 m from the laser scans of 2017 (Bremen) and 2015 (Bremerhaven), flown without leaves. They are eight to ten years older than the orthophoto, and freemapper warns at every fetch: new buildings and young trees are missing from the nDSM, and demolished buildings are still in it. The agency offers the models as one archive per city (0.3 to 1.2 GB); freemapper reads only the 1 km tiles of the area out of them, about 3.5 MB each, and keeps them in the cache. Three of the four archives write the heights at whole metres, not at the cell centres, so those models lie half a metre off to the north-east. The archives hold no tiles of Lower Saxony: where the map reaches beyond the state border, for example from Huchting into Stuhr, the orthophoto is white and the templates stay empty. freemapper warns when it fetches. Bremen has no simplified ALKIS. freemapper reads the full ALKIS, which the LGLN in Lower Saxony runs for Bremen, and derives buildings, building parts, canopies and land use with the same names as in the other states. That is one request per land use class, about 30 requests per map. Squares without a function only as candidates. The same service gives the surveyed lines of the full ALKIS as in Brandenburg (below), in Bremen mostly stairs, ramps, retaining walls, monuments, embankment tops and bridges. The area page shows the aerial photo of the city of Bremen only, not of Bremerhaven; the map gets it in both cities. |
| Bavaria | Bayerische Vermessungsverwaltung (LDBV) | Zone 32 (EPSG:25832) for the whole state, also east of 12° E (Regensburg, Passau). The orthophoto comes from the map service (WMS, DOP20) with the date of the flight. Terrain: DGM1 at 1 m as 1 km tiles of about 2.8 MB; the tiles carry no date. Surface: there is no surface model at 1 m. freemapper takes the DOM20 (20 cm, computed from the aerial pictures of the flight, 32 to 56 MB per km²). It reads only the blocks of 51 m that the map area needs, reduces them to 1 m and keeps only the reduced tile; a later map in the same tile reads only the blocks it lacks (ADR 0141). Its date is that of the flight. Bavaria has no service for its cadastre, only files. freemapper reads the buildings from the LoD2 tiles, one file per 2 km square: about 3 MB in the country, 60 to 110 MB in the old town of Regensburg, 160 MB in the centre of Munich. Buildings and canopies come from them; freemapper leaves out the bridges and walls LoD2 holds. The data names no position to the surface. What LoD2 holds of an underground garage stands above the ground, and freemapper draws it as a building. The land use comes from the file of the Landkreis or kreisfreie Stadt (2 to 13 MB); when the area lies within 500 m of a Kreis border, freemapper downloads both files. All files stay in the cache. At every fetch freemapper asks the server whether a file is newer and downloads it again only then. Bavaria has no stairs, retaining walls or embankments from the cadastre. Springs, caves, towers, fountains, monuments, fences and, on forest maps, missing paths come as candidates from the landscape model (ATKIS Basis-DLM, further down in this chapter). Vegetation from laser point clouds is there on request (chapter 8). OSM comes from the extracts of the seven Regierungsbezirke. |
| Thuringia | the state survey (TLBG) | Zone 32 (EPSG:25832). Terrain (DGM1) and surface model (DOM1) at 1 m from the tile archives of the state: each tile from the survey of 2020 to 2025 where there is one, else from the one of 2014 to 2019; the surface model comes from the same survey as the terrain. A map with tiles of both surveys says so in a warning that names the tiles of the older one. A tile is 5 to 8 MB per model, so an area of 2 km × 2 km downloads about 40 to 60 MB. Orthophoto and templates empty beyond the state border. |

**Canopies and passages.** ALKIS records canopies and carports as structures next to the
buildings, and building passages and arcades as building parts. freemapper reads them from the buildings it
already fetches, with no extra download. Canopies and carports become map objects (522) on both map kinds, cut
at the buildings as in Berlin. Building passages and arcades (522) go onto the map too with the default profile, and
to the candidates with `safe`; the building stays whole. Underground ones are left out. The data currency is the date of the ALKIS object. Saxony,
Saxony-Anhalt and Baden-Württemberg record no canopies or passages in this data, so maps there get none. Berlin takes them from its
own layers (below). An existing map gets the canopies only with `run --force`.

**Brandenburg and Bremen: full ALKIS; Potsdam trees.** In Brandenburg freemapper also reads the full ALKIS from the
LGB's NAS service (dl-de/by-2-0), in Bremen from the service that also gives its buildings and land use
(CC BY 4.0). It holds what the simplified ALKIS lacks: surveyed walls and wall edges,
fences, hedges, monuments, fountains, ditches and brooks, and on sprint maps also embankment tops and bridges.
They become walls 515, fences 518, hedges 410.1, monuments 526, fountains 311, ditches 306, brooks 305,
embankment tops 104 and bridges 501.5; the content profile decides whether they go onto the map or stay
candidates (chapter 8). The code in the cadastre picks the symbol, never the height. The
layers are stored in `data/alkis-nas/`, about 1 MB per km². At Park Sanssouci (0.74 km² with the buffer) the
six layers hold 780, 146, 315, 4, 1 and 0 objects in 0.6 MB. Each of these objects carries
`freemapper:source=alkis-nas/<layer>` and `freemapper:alkis` with the cadastre's name, e.g. `Mauerkante,
rechts`. Its data currency is the date the object version entered the cadastre (`beginnt`). Two edges of one
wall closer than 0.55 mm on paper become a single 515 line in the middle (chapter 9). freemapper takes
canopies and building parts from the simplified ALKIS only, so they are not drawn twice. Brandenburg records no
stairs, retaining walls or single trees in the full ALKIS. Bremen records stairs with their bottom edges and
retaining walls, but neither hedges nor single trees in the city centre; in the old town of Bremen (0.7 km²
with the buffer) 64 stairs, 13 retaining walls, 13 monuments, 16 embankment tops and 4 bridges come from it. If the service sends more objects than it allows in
one answer, freemapper splits the area into quarters, at most four levels deep.

**Hesse: full ALKIS and landscape model.** Hesse serves both from the HVBG (dl-de/zero-2-0), and freemapper reads
both. Its full ALKIS records surveyed stairs: in the old town of Marburg 54 go straight onto the map, with the
content profile `balanced`. The landscape model adds candidates as in Bavaria: in Marburg 4 named trees, 3 small
watercourses, a dam and a wall, on the Feldberg a rock, a spring and a watercourse.

**North Rhine-Westphalia and Lower Saxony: full ALKIS.** Both serve their full ALKIS as well (Geobasis NRW,
dl-de/zero-2-0; LGLN, CC BY 4.0), Lower Saxony with at most 10 000 objects per request. In North Rhine-Westphalia
it holds much: in the old town of Monschau 25 walls and retaining walls, 33 embankment tops, 14 stairs, 15 bridges,
17 walls along the Rur and 13 single trees go straight onto the map, in the Siebengebirge 90 embankment tops and
about 30 walls and stairs; OpenStreetMap lines and trees they double go. Lower Saxony records less: in Herrenhausen
4 bridges and a fountain, in Bad Harzburg 12 bridges, a wall and an embankment top.

**Schleswig-Holstein: landscape model.** The LVermGeo SH serves its landscape model as well (CC BY 4.0), with at
most 10 000 objects per request. In the Hüttener Berge it adds 48 earth walls (105), a watercourse and 4
tracks; the banks the terrain model finds along those walls go. In Lübeck it adds
a watercourse.

**Mecklenburg-Vorpommern: full ALKIS and landscape model.** The LAiV M-V serves both (CC BY 4.0), each with at
most 10 000 objects per request. The full ALKIS records many stairs: in the old town of Wismar 630 go onto the map,
most of them short steps in front of house doors, along with 138 walls and 2 bridges; OpenStreetMap walls they
double go. The landscape model adds 6 trees, 2 watercourses and a structure there as candidates, in the Granitz 5
paths.

**Rhineland-Palatinate: landscape model.** The LVermGeo RP serves no full ALKIS, but its landscape model
(dl-de/by-2-0), in the Shape schema of the AdV instead of NAS. freemapper reads it and treats it as in the other
states: its objects stay candidates. In Cochem it adds 19 monuments and wayside crosses, 2 watercourses and a
well, near Dahn a rock, 3 watercourses and, on the forest map, 6 tracks and paths.

**Saarland: forest road network.** The forest administration of the Saarland serves its road network (CC BY 4.0,
credit GDI-SL). On a forest map freemapper reads the main roads, the side roads, the forest roads and the footways
and treats them like the landscape model of other states: they stay candidates, and only where OpenStreetMap has no
path within 10 m. Main roads for trucks and side roads become vehicle tracks (504), forest roads for cars footpaths
(505), footways small paths (506). Machine roads and skidding lanes are not paths; freemapper leaves them out so that no
lane looks like a path on the map. The laser points of class 14, which look like power-line wires, do not count as
tall vegetation.

**Hamburg: street tree cadastre.** Hamburg serves its street trees with genus, species and crown diameter
(dl-de/by-2-0). freemapper fetches them like the Potsdam trees; on sprint and schoolyard maps they become single
trees, a crown of 10 m or more as a 417, the others as a 418. In Blankenese 13 street trees go onto the map and 4 to the
candidates; the OpenStreetMap trees at the same places go. The cadastre has no survey date, so the fetch date is
its currency. Trees in parks and in the port are not in it.

**Hamburg: Feinkartierung.** The LGV surveys the main and district roads and the public green in detail
(Feinkartierung Straße, dl-de/by-2-0; Feinkartierung Grün, dl-de/zero-2-0). freemapper takes railings, fences,
handrails, walls, curbs, stairs and street furniture from it for sprint and schoolyard maps. Under the content
profile `balanced` the railings, fences, walls, curbs and stairs go straight onto the map; bollards, benches and
lamps become candidates, on a sprint map as control sites (531); where an OSM point stands at the same place (up to
2 m for bollards and benches, up to 5 m for lamps), the point of the Feinkartierung counts. Stair areas become stairs, their walking
direction from the terrain model. In Blankenese that puts 155 railings and fences, 15 walls, 36 curbs and 352
stair lines from 102 stair areas onto the map; the OpenStreetMap stairs at the same places go (110 to 40). 96
control sites come as candidates. Green verges, shrubs, hedges
and wild growth in the street space become candidates on the base map (401, 406, 407, 410) and go straight onto
the training map; in Blankenese that is 56 areas. The paving materials and water-bound gravel stay out: the street
is a paved area on the map already.

**Lübeck: tree cadastre.** The Hansestadt Lübeck publishes its tree cadastre as one CSV file of the whole city
(CC0, 8 MB). freemapper downloads it whole on every fetch and keeps the trees of the map area; empty planting
spots (`Fehlplatz`) go. It has neither a crown diameter nor a survey date, so every tree is a 418 and the fetch
date is its currency. In the old town 384 trees go onto the map and 43 to the candidates, mostly lindens and
maples in rows along the streets; the OpenStreetMap trees at the same places go (78 to 25).

**Leipzig, Frankfurt (Oder), Kiel and Norderstedt: tree cadastres.** These four cities serve their trees through
a WFS, with genus or species and crown diameter (Leipzig, Frankfurt (Oder) and Norderstedt dl-de/by-2-0, Kiel
CC BY 4.0). freemapper fetches them for a map area in the city like the other tree cadastres; a crown of 10 m or
more makes a 417. Leipzig keeps felled trees with their felling date; those go. None of the four has a survey date,
so the fetch date is the currency. Dresden's tree cadastre is missing: its WFS gives no GeoJSON.

**Köln, Dortmund and Frankfurt am Main: tree cadastres.** These three cities publish their trees with the crown
diameter as well: Köln through a WFS, Dortmund as an OpenDataSoft export and Frankfurt am Main as a CSV file
(17.5 MB, downloaded whole on every fetch). Köln and Dortmund under dl-de/zero-2-0, Frankfurt under dl-de/by-2-0.

In Bavaria the cadastre has no service. There freemapper asks the landscape model of the agency instead, the
ATKIS Basis-DLM (CC BY 4.0). It is made for the scale 1:25 000 and accurate to about 3 m. freemapper takes cave
entrances (203), springs (312), named rocks (205), free-standing towers (524, 525), monuments and wayside
crosses (526), fountains (311), fences (518), dams and walls (105), small watercourses (305) and named trees
(418) from it, on forest maps also paths and tracks (504 to 507). These objects stay candidates in every profile
but `full`. Where another source has the same object, the one of the landscape model goes: a point when a point
with the same symbol lies within 15 m (a tree beside a tree, large or small, and a tower beside a tower), a line when at least 80 % of its length runs within 10 m of a line of the
same kind. For paths every path class counts as the same kind. A path stays or goes as a whole. The object that
stays names the dropped one in `freemapper:also`. The layers lie in `data/alkis-nas/` too, as `dlm-…`; their
objects carry `freemapper:source=atkis-dlm/<layer>`. On the Schmausenbuck 14 of 152 objects stay as candidates,
6 of them paths OpenStreetMap lacks; in the old town of Regensburg 8 of 35. freemapper does not take church
towers, town gates, canals, power lines or areas.

Saxony-Anhalt has only the simplified ALKIS, and freemapper asks its landscape model in the same way
(© GeoBasis-DE / LVermGeo ST, dl-de/by-2-0). There most rocks are lines: freemapper offers them as cliff
candidates (201), whose ticks point downhill by the terrain model like those of the other cliff candidates. In
the Bode valley that gives 27 cliffs and 20 rocks, 3 dams, a spring, a monument and 11 paths OpenStreetMap lacks;
in Quedlinburg 7 small watercourses.

If an OSM line (fence, wall, hedge, brook or ditch) lies with at least 80 % of its length within 1.5 m of a
full ALKIS line with the same symbol, freemapper drops the OSM line, as in Berlin. The order is the same in every state:
register before ALKIS before the street survey before OSM.

In and around Potsdam freemapper fetches the trees of the Potsdam city map (Bäume der Stadtkarte,
dl-de/zero-2-0). They are stored in `data/trees/`; the size estimate counts 1 MB per km². The data has no crown size, so
every tree becomes a 418 point; with `safe` it stays a candidate, with `balanced` it goes onto the map. Stumps are left out. Each tree carries its own survey date as data
currency, from 1993 to 2026, and its kind in `freemapper:baum`, e.g. `Laubbaum`. An OSM tree less than 2 m from
a Potsdam tree is dropped. A Berlin area makes no request there, even inside the Potsdam data's extent. At Park
Sanssouci freemapper fetches 1964 trees; 1646 of them lie in the map area with its buffer. In the example 773 stay
points; the others lie in tree-group areas or are dropped by the thinning. If the disk has too little room, freemapper leaves out the full ALKIS and the trees together.
The stored ones then stay. An answer larger than 256 MB is stopped while it is read.

**Berlin: structures, trees and the K5.** When a map area touches Berlin, freemapper fetches six more layers
from Geoportal Berlin (dl-de/zero-2-0): the ALKIS structures as areas and as lines, the embankment edges (for
sprint maps only), the hedges, and the street and park trees. They are stored in `data/berlin/`. From them come:

- Canopies and carports as map objects (522) on both map kinds. A canopy with 90 % or more of its area inside
  a building is left out. An existing map gets the canopies only with `run --force`.
- Candidates: stairs (532.6 to 532.9) with the walking direction from the terrain model, walls (515),
  retaining walls (513.2), fences (518), hedges (410.1), building passages and arcades (522) and monuments
  (526); on sprint maps also bridges (501.5) and embankment tops (104). The ALKIS name alone picks the
  symbol.
- Trees from the tree cadastre: 417 for a crown of 10 m or more, otherwise 418. If an OSM tree stands less
  than 2 m from a cadastre tree, freemapper drops the OSM tree.
- Fences, walls, retaining walls and hedges are often in both ALKIS and OSM. If at least 80 % of an OSM line
  lies within 1.5 m of an ALKIS line with the same symbol, freemapper drops the OSM line. The ALKIS line names
  it in the tag `freemapper:also`, e.g. `osm/way/123`. Lines with different symbols for the same object are
  cut after that (chapter 9, overlapping walls, fences and hedges).

freemapper picks the stair symbol by the stair's width on paper. On sprint maps a stair 3.5 m wide or more
becomes 532.9, on schoolyard maps one from about 1.1 m. So nearly every schoolyard stair is 532.9. A stair
wider than three times 532.9 (12 m on sprint maps) becomes parallel 532.9 lines.

The `Freitreppe` lines of the ALKIS structures are step edges. freemapper joins parallel edges up to 2 m apart
that overlap along their length into one stair. A doubled edge counts once. The stair runs across the edges,
as wide as the edges are long and as long as the whole flight. A single edge gives no stair.

Each candidate names its origin in the object tags: `freemapper:source=geoportal-berlin/<layer>`,
`freemapper:alkis` with the ALKIS name (e.g. `Mauerkante, rechts`), and for trees `freemapper:baum` with
species and crown. The layers have no date of their own, so the data currency (`freemapper:currency`) is the
date of the fetch. freemapper does not take curb lines from ALKIS, but it takes those of the street survey.

**Berlin: street survey, registers and building dates.** freemapper also fetches the street survey
(Straßenbefahrung), the lighting cadastre, the registers of ornamental fountains and of drinking fountains, and
the building heights of 2022 from the Umweltatlas, all under dl-de/zero-2-0. In the city centre that adds about
6.5 MB per km² (6.4 MB at Viktoriapark). The street survey recorded Berlin's public street space from 2014 to
2016. There is no newer one, so the data is about ten years old. That is why it never replaces ALKIS. Apart
from the green cut-out, it gives only candidates. From these layers come:

- On sprint maps: freemapper cuts the surveyed green strips out of the paved areas (501.5) where the overlap is
  at least 1 mm wide on paper, but at most 2 m in the terrain. Tree pits stay. Each green strip is also a 401
  candidate, except where it lies on paving that freemapper did not cut. Surveyed sidewalks, carriageways,
  cycle paths, parking areas and squares outside the drawn ALKIS areas become 501.5 candidates, such as park
  paths and forecourts. Here too, narrow pieces from 2 m wide stay. Curbs become 501.1 candidates, advertising
  columns 531. A curb that runs around a tree pit is straightened: a detour under 1.5 mm² on paper (24 m² at
  1:4000) becomes a straight line, and a lone ring of that size goes.
- On both map kinds: stairs (532.6 to 532.9, like the ALKIS stairs; the field `trs`, probably the number of
  steps, comes as `berlin:trs`), walls (515), railings, traffic barriers and crash barriers (518, like fences),
  bus shelters (522), fountains (311) and drinking fountains (313) from the street survey and the fountain
  registers.
- On schoolyard maps: benches (543), hydrants (321), bollards, masts and flag poles (544), play equipment
  (541) and the lamps of the lighting cadastre (545), only those in operation.
- On sprint maps, as control sites (531, candidates only): bollards, masts, flag poles, benches (the middle of
  the surveyed line), the lamps of the lighting cadastre (only those in operation) and advertising columns. A
  site of one kind within 25 m of another is left out, so of the 1 077 bollards at Viktoriapark 3 remain. Hydrants
  and play equipment are not taken: ISSprOM names hydrants as not to be mapped.
- Buildings: each ALKIS building that the building heights of 2022 know gets its Grundrissaktualität
  (footprint date) as data currency (`freemapper:currency`). It is the state of the outline in that data, not a
  survey date. A building without a match keeps no date.

When an object comes from several sources, the register wins over ALKIS, ALKIS over the street survey, and the
survey over OSM. A lamp of the lighting cadastre replaces OSM lamps up to 5 m away and surveyed masts up to 2 m
away. Surveyed masts further off are mostly sign and signal masts. A fountain of a register replaces the OSM and
surveyed fountains up to 3 m away. On schoolyard maps a surveyed hydrant, bench, mast, flag pole or play item
replaces the OSM one up to 2 m away. freemapper drops a surveyed line with at least 80 % of its length within
1.5 m of an ALKIS line with the same symbol, and a surveyed stair that overlaps an ALKIS stair by at least half.
It also drops a surveyed bus shelter that lies at least half under an ALKIS canopy, because the canopy is
already on the map. A surveyed wall next to an ALKIS retaining wall stays, because the symbols differ. The
object that stays names the dropped ones in `freemapper:also`, a surveyed one e.g. as
`geoportal-berlin/sb-gelaender/Li_2015-05-02_1`. freemapper also leaves out a fountain of the register or of the
street survey inside drawn water, as it does the OSM fountains.

ALKIS and the street survey often split a wall or a railing into short pieces. Where pieces with the same symbol
meet end to end, freemapper joins them into one line. Only then does freemapper drop lines under 1 mm on paper
(4 m at 1:4000). The joined line names the other pieces in `freemapper:also`. A surveyed one carries the oldest
survey date of its pieces.

Each Berlin candidate carries `berlin:layer`. For the street survey and the registers it holds the object type
(e.g. `bd_bordstein`, `beleuchtung`), otherwise the layer name (e.g. `bauwerke-linien`). The street survey codes
(`material`, `hms`, `pot`, `bor`, `gws`, `sre`, `hdt`, `trs`) come as `berlin:<code>`. What they mean is not
published. A surveyed candidate has its survey date from the `gis_id` as data currency. If that is unreadable,
it says 2014-01-01 with `freemapper:currency_guessed=yes`. A paved area that was cut keeps its ALKIS origin and
names the green strips at its edge: `freemapper:cut=geoportal-berlin/sb-gruenflaeche`, `freemapper:cut_ids` and
`freemapper:cut_currency`. The last one is the oldest real survey date. If there are only guessed ones,
freemapper adds `freemapper:cut_currency_guessed=yes`. An existing map gets the green cut-out and the building dates
only with `run --force`.

Fountains, pumps and drinking fountains come in Berlin from the register, the street survey, ALKIS and OSM. When two
points of different sources lie at most 0.75 mm apart on paper, but never under 3 m on the ground (3 m at 1:4000),
freemapper keeps the one of the stronger source: register before ALKIS before street survey before OSM. It names the
other in `freemapper:also`. A fountain point in an OSM fountain basin or within 1 m of it is dropped, and the basin
names it. Two fountains of the same source both stay, however close they are.

The **K5** (Karte von Berlin 1:5000, the Berlin map in colour, dated 02.01.2026) comes as the template
`templates/k5.png` with a world file, at 0.25 m per pixel. If the area with its buffer is longer than 1.5 km,
the image gets coarser. It shows park paths, stairs, walls, fences, embankments and monuments, which makes it
good for comparing. OOM has it linked but hidden; in OCAD it is a background map. If the disk has too little
room, freemapper leaves it out, as it does the surface model. The same goes for the Berlin layers; the stored
ones then stay.

The export needs the terrain model for the walking direction of the stairs, the ticks of earth banks and the
height of cliffs. In a state whose terrain model comes in tiles, `derive` therefore keeps the terrain mosaic in the
project as `data/terrain.tif` (about 4 MB per km²), for every map (ADR 0134). This way `export` works without
internet and without the cache.

**Allotment gardens** are out-of-bounds candidates (520) in every state: the ALKIS land use "Sport-, Freizeit-
und Erholungsfläche" with `bez` "Kleingarten". Parks, sports grounds and playgrounds of the same land use stay
open.

**Coordinate system:** Brandenburg, Berlin, Saxony and Mecklenburg-Vorpommern deliver in UTM zone 33, Saxony-Anhalt, Hamburg,
Hesse, Schleswig-Holstein, North Rhine-Westphalia, Lower Saxony, Rhineland-Palatinate, Saarland, Baden-Württemberg, Bremen, Bavaria and Thuringia in zone 32. Bavaria stays in zone 32 east of 12° E too, like the state's data. Each map gets the zone of the state holding its centre; OOM and OCAD show it in the
georeferencing. If you move a map area across the zone line or into another state, freemapper fetches
everything again.

**At a state border** freemapper queries the cadastre of both states and reads both OSM extracts. The
orthophoto and terrain come from the state holding the centre of the map area. If the area reaches far
across the border, the templates on the other side stay empty where that state's orthophoto and height
models end. Some services reach further: the LGLN orthophoto and height models also cover the Hamburg
corner at Harburg, and the LVermGeo RP height models reach across the Rhine at Mainz. freemapper tells you when an area crosses a border.

### Poland

Poland is usable. The map combines OpenStreetMap with terrain, surface model and orthophoto from the agency GUGiK
(Główny Urząd Geodezji i Kartografii, credit "© GUGiK, geoportal.gov.pl"). The data are open and need no key or account.
freemapper asks the index services of GUGiK (`mapy.geoportal.gov.pl`) which sheets exist for an area; the files
themselves sit on `opendata.geoportal.gov.pl` (ADR 0170). Where several flight years exist, freemapper takes laser
scan over photogrammetry, the finer resolution over the coarser and the newer flight over the older. The surface model
exists only from laser scan (0.5 m); without a scan the map has no nDSM. freemapper never uses infrared orthophotos
(CIR) and nothing finer than 0.25 m for the orthophoto (ADR 0167).

Buildings and land use come from the EGiB cadastre. Where it returns nothing (municipalities without a cadastre
service, cities with empty land-use classes), BDOT10k fills in, the topographic database of GUGiK, which "can be used
for any purpose" (ADR 0178). For that freemapper loads the GML archive of the powiat (7 to 89 MB) into the cache. A
forest map also takes roads and paths from BDOT10k as candidates where OpenStreetMap has none within 10 m; for that
freemapper reads only two files of the archive (about 2 MB, ADR 0187). The area must lie entirely in Poland. The
permit notes are in the section "Permit notes in Poland" earlier; the sources and services are recorded in
`docs/regions/poland-reference.md`.

### Czechia

Czechia is usable. The terrain (DMR 5G, a 2 m raster), the surface model (DMP 1G), the aerial photo, the buildings
(register RÚIAN) and the land use (ZABAGED: roads, water, forest, meadows) come from the Czech Office for Surveying and
Cadastre ČÚZK. All services sit on `ags.cuzk.gov.cz`, are open and need no key or account; the data are under CC BY 4.0
and the credit reads "© ČÚZK (CC BY 4.0)". The services deliver finished mosaics, so no sheet index is needed as in
Poland. The OSM extract of the whole country (about 910 MB) is loaded once, and the area must lie entirely in Czechia.
freemapper does not read laser point clouds in Czechia yet, so there is no vegetation from laser data. Contours wriggle in
densely built old towns because the terrain model there is an interpolated ground. The RÚIAN parcels have been outdated
since December 2021 and are not used. The permit notes are in the section "Permit notes in Czechia" earlier; the
sources and services are recorded in `docs/regions/czech-reference.md`.

### Sweden

Sweden is usable. Lantmäteriet supplies the terrain model (contours, hillshade, slope, relief), the laser point
clouds for the vegetation and the nDSM, the land cover, the buildings (Byggnad) and the orthophoto (Ortofoto Nedladdning, ADR
0254). Paths come from OpenStreetMap. The data are under CC BY 4.0, except that the catalogue gives the laser data the
licence "other", whose terms are in Geotorget. Credit: "© Lantmäteriet". The land cover also gives marsh from the
wetland layer of Marktäcke.

The surface model of Lantmäteriet is not free. The nDSM template comes from the laser data instead: the highest
return of each 1 m cell above the terrain model (ADR 0255). A flight can be in early spring, when broadleaved
trees are bare (in central Stockholm it was March 2021), so their crowns look thinner than in the photo. With `--content-set vegetation=off` there is no laser
data and no nDSM.

Of the orthophoto freemapper downloads only the part under the map: about 110 MB per km², above 3 km² a coarser
level (about 0.32 m instead of 0.16 m) of about 28 MB per km². The newest flight counts, older ones fill gaps. The
photo can show people and vehicles. Whether you publish a map with it is your decision, under the terms you accepted
in Geotorget.

Byggnad and Ortofoto carry a restriction on publication. To pass a map on, call `init`, `fetch` or `run` with
`--open-sources-only`: the buildings then come from OpenStreetMap and the map has no orthophoto. The choice is saved in
`freemapper.toml`, `--open-sources-only false` takes it back. Replace an existing map with
`run <dir> --open-sources-only --force`. In Flanders the switch leaves out the point clouds. On the area page and in the window it is the box “Open sources only”, saved with the area.

When the catalogue names a newer state, freemapper downloads the buildings and Marktäcke again. If that fails, the stored
state stays, with a warning.

The downloads of Lantmäteriet need a private account at Geotorget that has ordered these products: Markhöjdmodell
Nedladdning, Laserdata Skog, Marktäcke, Byggnad and Ortofoto Nedladdning. They are free for private use; all it takes
is the registration and the order, and for Byggnad and Ortofoto Lantmäteriet reviews the request before it grants
access. Without these two the map is still made, with buildings from OpenStreetMap and no orthophoto, and a warning
names the missing product. You set the account up once:

1. Create a private account at `geotorget.lantmateriet.se` (e-mail address and password). The site is in Swedish; a
   browser translator helps.
2. Log in, find the products in the product list and order each one. The order is made once and belongs to the
   account.
3. Give freemapper the account through two environment variables. freemapper reads the account only there and writes it
   into no file and no message. In the shell (macOS and Linux; put the lines in `~/.zshrc` or `~/.bashrc` to keep
   them):

```sh
export FREEMAPPER_LM_USER='the e-mail address of the Geotorget account'
export FREEMAPPER_LM_PASSWORD='the password'
freemapper run <dir>
```

On Windows (PowerShell), `$env:FREEMAPPER_LM_USER = '…'` holds for the window, `setx FREEMAPPER_LM_USER '…'` for new
windows for good. Never put the password into a project file, a script in the repository or a chat.

If the variables are missing, a fetch in Sweden stops before it asks the network and names both variables and the
products. freemapper reads the terrain model by range from the 10 km tiles, so a map costs a few MB. A laser point
cloud tile is 80 to 125 MB (2.5 km square) and stays in the cache. Lantmäteriet does not publish its download limits.
If it refuses a download with HTTP 429, the run ends with a message about the limit of the account; start it again
later, what is downloaded stays in the cache. An account without one of the first three products gets an error that names the product. If the
catalogue has no terrain tile for a part of the area, a warning gives the share that is missing, and there are no
contours there. The land cover (`Marktäcke`) is drawn as forest, built-up land, water and squares; its class "open
land" says too little about what grows there and is left out. A land cover GeoPackage over 1 GiB stops the run with a
message. An area must lie wholly in Sweden.

#### Permit notes in Sweden

For a map area in Sweden the notes come from the nature conservation register (Naturvårdsregistret) of the Swedish
Environmental Protection Agency (Naturvårdsverket, `geodata.naturvardsverket.se`, ADR 0218), not from the BfN and the
BKG. The service is open and needs no account; the data are under CC0, and the credit reads "Källa:
Naturvårdsverket". freemapper reads the protected areas that are in force (status "Gällande"): national parks, nature
reserves (also the old naturvårdsområden), cultural reserves, nature monuments (naturminne), biotope protection areas,
animal and plant protection areas, landscape image protection areas, water protection areas and temporary bans.
Areas that are decided or appealed and not yet in force are left out. The hint names the Environmental Code
(Miljöbalken, SFS 1998:808, chapter 7): the decision on a nature reserve, a nature monument or a cultural reserve sets
the restrictions, up to a ban on entering for the whole year or a part of it (7 kap. 5, 9 and 10 §), and the county
administrative board (länsstyrelsen) or the municipality may grant an exemption where there are special reasons
(7 kap. 7 §).

The monuments come from the register of the Riksantikvarieämbetet, the Swedish National Heritage Board
(`pub.raa.se`, ADR 0219). The data are in the public domain, and the credit reads "Källa: Riksantikvarieämbetet". The
section counts the remains by assessment: fornlämning (protected by the Heritage Conservation Act), possible
fornlämning (to be investigated further) and other cultural-historical remain (does not meet the requirements of the
Act but has a value of cultural history), each with links to the page of the register. The register does not show
what is destroyed, fully investigated, removed, wrongly registered or unconfirmed as a monument, and freemapper
leaves it out. The hint names the Heritage Conservation Act (Kulturmiljölagen, SFS 1988:950): an ancient monument is
protected (2 kap. 1 §); without a permit it is forbidden to disturb, remove, excavate, cover or damage it (2 kap. 6 §),
the area it needs belongs to it (2 kap. 2 §), and the county administrative board decides on borders and permits
(2 kap. 2 § and 12 §). The register is not quality-assured. For a map area freemapper downloads the files of the
municipalities it touches (2 to 10 MB each, kept in the cache until the server has a newer one). A table in the
program says which municipalities those are; a remain in a 5 km square that had no registered remain when the table
was made is not found. Not included are the Natura 2000 sites, the shore protection (strandskydd) and administrative
units; there is no hint on forest or roads yet. The hints are not legal advice.

### Switzerland

Switzerland is usable. The terrain model swissALTI3D (contours, hillshade, slope, relief), the surface model
swissSURFACE3D (the nDSM, so the trees and the vegetation) and the orthophoto SWISSIMAGE come from swisstopo, which
publishes them as open government data without a key or an account (credit "© swisstopo"). The land cover comes from
swissTLM3D, the vector data of swisstopo (ADR 0209, ADR 0210): woods, scrub, marsh and water become land use. Bare
rock, scree and boulder fields (also where trees stand loosely on them) are map objects (ADR 0220): bare rock
(214), stony ground (210) and boulder field (208). Where the terrain shows a rock face (206, a candidate), the area
leaves it out; check the rest against the orthophoto and in the terrain, a rock area may be a cliff as well. Glaciers and snow are left out: the symbol sets have nothing for them.
The buildings come from swissTLM3D too (ADR 0211): buildings, towers, chapels and greenhouses as buildings, open buildings and roofs on posts as canopies; tanks, large walls, sites under construction and underground buildings are left out. Footprints that overlap or touch are one area (in the old town of Bern a fifth of the footprint area lies over another), so a row of houses is one block. In that old town swissTLM3D has 760 footprints where OpenStreetMap has 284. The paths come from OpenStreetMap (ADR 0206, ADR 0208).
The laser point clouds of swissSURFACE3D (ADR 0213) feed the vegetation (candidates by default, `vegetation=off` switches it off): freemapper downloads the tile of each square kilometre (`.copc.laz` or `.las.zip`, about 140 to 160 MB per km², kept only as a converted file of 40 to 70 MB in the cache), moves the points into UTM 32 and reads them like any other cloud. A tile that cannot be read is skipped with a warning.
The permit notes for Switzerland are described in the next section.

The program texts exist in German, French and Italian (`--lang fr`, `--lang it`).

The terrain is read by range from the 1 km tiles of the newest flight, so a square kilometre costs about 18 MB for
each model (an area over 25 km² is read from the 2 m tiles, 1.5 MB); the first map also downloads the OSM extract of
Switzerland (about 550 MB) into the cache. The land cover is a Shapefile of 1 to 1.5 GB for the eastern and one for the
western half of the country, without a spatial index: the first map in a half downloads 0.4 to 0.6 GB, unpacks it into
the cache and reads it record by record; the buildings are a second set of two files of 0.4 to 0.5 GB with a table of 1.2 GB, read the same way; every later map in that half reads the cache. The tiles are in the Swiss system LV95; freemapper moves them into UTM 32
with the approximate formulas of swisstopo, which are good to about 0.3 m. An area must lie wholly in Switzerland;
Liechtenstein counts as part of it (ADR 0217): its paths come from its own OSM extract of 3.5 MB, which an area there downloads in place of the Swiss one.

#### Permit notes in Switzerland

For a map area in Switzerland the notes come from the Federal Office for the Environment (BAFU) through the identify
service of the federal geoportal (`api3.geo.admin.ch`, ADR 0221), not from the BfN and the BKG. The service is open and
needs no account; the credit reads "Quelle: Bundesamt für Umwelt BAFU". freemapper asks 13 layers: the federal
inventories (BLN, floodplains, fens, raised bogs, mire landscapes, amphibian spawning sites, dry meadows and
pastures), the federal game reserves and the water and migratory bird reserves, the forest reserves, the Swiss
National Park and the other parks of national importance, the Emerald sites and the wildlife quiet zones of the
cantons. A layer that fills a whole answer (200 areas) stops the run with a message, because the service gives no
second page. The hint on protected areas names the Federal Act on the Protection of Nature and Cultural Heritage
(NHG, SR 451, art. 6: an object in a federal inventory deserves in particular to be preserved undiminished), the
Hunting Act (JSG, SR 922.0, art. 11 para. 5: hunting is banned in game and bird reserves, which is no ban on
entering; art. 7 para. 4: the cantons protect wildlife from disturbance) and the Forest Act (WaG, SR 921.0, art. 20
para. 4: forest reserves). A map area with forest also gets a hint on art. 14 of the Forest Act: the cantons may
restrict access to forest areas and make large events in the forest subject to a permit. The sections "Administrative units" and "Monuments" come from two more
services of the same geoportal (ADR 0222): the canton, the district and the municipality (the municipality with the number of the Federal Statistical
Office, the district by name only, ADR 0225) from swissBOUNDARIES3D of swisstopo, and the cultural property of national importance (KGS inventory, ISOS
townscapes, UNESCO World Heritage) as monuments. Not included are the protected areas of the cantons and
municipalities, the monument lists of the cantons and the owners of the forest; the notes name the
cantonal offices in general terms and give no address. The hint is not legal advice.

### France

France is usable: metropolitan France and Corsica, without the overseas territories. All official data come from
IGN through `data.geopf.fr`, open under the Licence Ouverte 2.0 and without a key: terrain and surface model from
LiDAR HD, the orthophoto, buildings, vegetation, water, sports grounds and cemeteries from BD TOPO, and arable land,
meadows and permanent crops from the register of farm parcels (RPG). Paths come from OpenStreetMap; freemapper
downloads the extract of the region (35 to 535 MB), not the one of the whole country. A map lies in ETRS89 / UTM 30N,
31N or 32N according to its centre.

Quirks of the data:

- Where LiDAR HD has not been flown yet, the heights come from the general elevation model of IGN, which may be
  coarser. The run then names the share of the map area in a warning. The surface model, and with it the nDSM, is
  missing there.
- IGN blurs sensitive military sites in the orthophoto; it is coarsely pixelated there, for example at the naval base
  in Brest.
- Light constructions are drawn like other buildings. Parks and lawns appear only in the candidates from
  OpenStreetMap.
- For the vegetation (on as candidates, `vegetation=off` switches it off) freemapper downloads of the LiDAR HD point clouds only the part under the map, about 170 to 300 MB per km²,
  and converts each tile once into the UTM zone of the map. A forest map of 4 km² takes about 1 GB; a small map takes more than its share of a tile,
  because the coarse levels of the tile always come with it. IGN sets no season; flights in spring and summer reach less far through the foliage.
- Permit notes: see [Permit notes in France](#permit-notes-in-france). Example maps show the [old town of Annecy and the Gorges de Franchard](../../examples/README.md#france).

The map area must lie wholly in France; coastal waters count. Credits: “© IGN (Licence Ouverte 2.0)”, with buildings and land use “© IGN, ASP (Licence Ouverte 2.0)”, each with the day the
data were read, and “© OpenStreetMap contributors, ODbL”. The [source reference](../regions/france-reference.md)
names the services and layers (ADR 0235).

#### Permit notes in France

For an area in France the notes come from four sources of the Géoplateforme of IGN, all on `data.geopf.fr` and open
without an account (ADR 0241, 0242), not from the BfN and the BKG:

- **Protected areas** of the INPN (Muséum national d'histoire naturelle, Licence Ouverte 2.0): national parks (core
  zone and area of adhesion), national and regional nature reserves, Natura 2000 sites for habitats and for birds,
  biotope protection orders, biological reserves, regional nature parks, land of the Conservatoire du littoral and the
  ZNIEFF of type I and II. A ZNIEFF is an inventory without a legal protection: it is listed for information and brings
  no hint on protected areas. Each entry names the manager in brackets.
- **Public forests** of the ONF (Licence Ouverte 2.0): the forests of the State (forêt domaniale) and the communal and
  other public forests under the forest regime, with their name. Private forests are in no open layer, and the
  agencies of the ONF are served only over plain http, which freemapper does not use; the hint names the ONF and says
  to ask the owners of private forest.
- **Monuments and sites** from the servitudes of the Géoportail de l'Urbanisme: protected historic monuments and their
  abords (as a rule a radius of 500 m), classified and inscribed sites and remarkable heritage sites, with their
  names. The servitudes are those the authorities uploaded, so the list is not complete and can be out of date; the
  register of the monuments (Mérimée) has no service with positions, and archaeological sites are not in the data. The
  notes say this in every case in France. The licence text is not stated by the service, so the credit names the
  source only.
- **Administrative units**: region, department and commune from ADMIN EXPRESS of IGN (Licence Ouverte 2.0), with the INSEE code.

The hints name the Code de l'environnement (national parks, nature reserves, biotope orders, the assessment of the
effects of an event on a Natura 2000 site), the Code forestier and the ONF, the Code du patrimoine (the agreement of
the Architecte des Bâtiments de France for works in the abords) and the Code du sport (declaration or authorisation of
an event on public roads), and name the manager of the area, the DREAL, the ONF agency, the UDAP and the mairie as the
places to ask. They are a pointer, not legal advice.

### Spain

Spain is usable: mainland Spain, the Balearic and the Canary Islands, without Ceuta and Melilla. The terrain
model and the orthophoto (PNOA) come from the Instituto Geográfico Nacional (IGN), open under CC BY 4.0 and without a
key. Buildings come from the national or regional INSPIRE cadastre, also without a key. Paths and
land use come from OpenStreetMap; freemapper downloads the extract of the region (15 to 275 MB), not the one of the
whole country. A map lies in ETRS89 / UTM 29N, 30N or 31N according to its centre, on the Canary Islands in UTM 28N.

Quirks of the data:

- The finest terrain model the IGN serves has a cell size of 5 m. freemapper interpolates it to the 1 m grid of the
  map, but contours, hillshade and slope stay coarser than in the other countries, and small banks, knolls and pits
  are lost. The download says so in a warning. Contour intervals of 5 m and more fit the data.
- The CNIG offers finer files with 2 m cells from the second LiDAR survey: MDT02 for the terrain and MDS02 for the
  surface, which gives the nDSM. Its portal asks for a CAPTCHA for each file, so you download them yourself in the
  browser. `terrain-tiles.md` in the project lists the file names, sizes, links and target folders (`spain/mdt02/` and
  `spain/mds02/` in the cache). Until then the map is usable with the 5 m terrain. Run freemapper again online after
  adding the files. To replace a map you already exported, use `run --force`; it keeps a backup of the old map.
- You need not download every file. freemapper uses each one where it lies; the 5 m model fills the rest of the
  terrain, and a warning names its share. The nDSM covers only the ground under the MDS02 files.
- When the CNIG gives no file list, a warning says so. The files in the cache and the stored 2 m heights stay in use.
- Versions 0.36.0 and 0.37.0 also wrote `second-coverage-tiles.md` and named the folder `data/second-coverage/` in the project.
  Files there still count; the old list is deleted at the next online fetch.
- The cadastre service answers only small pieces. freemapper asks it in squares of 300 m, two requests a second, and
  asks each square again once when it fails. A map area of 4 km × 4 km takes close to 200 requests and several
  minutes. When squares stay without an answer, a warning names their share of the map area; the run goes on, and
  buildings may be missing there.
- In Navarre, Araba/Álava, Gipuzkoa and Bizkaia, freemapper queries the local cadastre. Along a provincial boundary it
  can query two services for the same square. If a required service fails for every square it was asked for,
  freemapper warns and uses OpenStreetMap buildings for the project.
- The cadastre licence allows only transformed data to be passed on. freemapper therefore keeps the buildings it
  drew, never the raw answers of the service.
- On the Canary Islands the terrain model comes from a coverage of its own in REGCAN95. freemapper asks for the
  buildings there in WGS 84, the only system the cadastre service answers in. Both differ from ETRS89 by less than
  about a metre. Geofabrik files the OSM extract of the islands (58 MB) as `canary-islands` under Africa.
- No point clouds and no permit notes yet: `freemapper permits` refuses an area in Spain.
- Example maps show the [old town of Segovia and the forest above Cercedilla](../../examples/README.md#spain).

The map area must lie wholly in Spain. The credits name IGN, OpenStreetMap and each cadastre whose buildings were
stored. The [source reference](../regions/spain-reference.md) gives the service addresses and licences.

### Portugal

Portugal is usable for the mainland, without the Azores and Madeira. The terrain model, the orthophoto and the
land cover come from the Direção-Geral do Território (DGT), open under CC BY 4.0. Buildings and paths come from
OpenStreetMap; freemapper downloads the extract of the country (about 430 MB) once. A map lies in ETRS89 / UTM 29N.

The terrain model is the MDT-2m of the DGT's LiDAR flight of 2024, in tiles of 1 km × 1 km (about 1 MB each). The
tiles can be downloaded only after logging in at the DGT data centre. The account is free. freemapper does not log in
for you and never asks for your credentials, so you download the tiles yourself in the browser:

1. The first `fetch` (or `run`) looks up the tiles of the map area in the DGT catalogue, downloads the orthophoto and
   then stops with exit code 1. The message names every missing tile with its link, and the tile folder. freemapper
   writes the same list into the project folder as `terrain-tiles.md`.
2. Log in at <https://cdd.dgterritorio.gov.pt> and open each link of the list in the same browser. The link
   downloads the tile. Without the login it leads to the login page.
3. Put the files into the tile folder `portugal/mdt-2m` in the cache: on macOS
   `~/Library/Caches/freemapper/portugal/mdt-2m`, on Linux `~/.cache/freemapper/portugal/mdt-2m`, on Windows
   `%LOCALAPPDATA%\freemapper\portugal\mdt-2m` (with `--cache-dir`, under that folder). A file is named after its
   tile, `<id>.tif` or `<id>_v01.tif` as the download names it.
4. Run freemapper again. It reads the tiles, joins them and resamples them onto the 1 m grid of the map, and
   deletes `terrain-tiles.md`.

The folder serves all projects, so you download a tile only once. freemapper checks every file: it must be a GeoTIFF
with floating-point heights in PT-TM06 (EPSG:3763) that covers exactly its tile, or an error names the file. The area
page and the MCP tool `estimate_download` count the tiles still missing. The DGT has been asked whether programs may
download the tiles; until it answers, this step stays manual.

Quirks of the data:

- The orthophoto is the 2025 flight with 25 cm ground resolution (Ortos 2025). The service does not answer in UTM 29,
  so freemapper asks in PT-TM06 and resamples the image.
- The land cover is COS 2025, whose smallest area is 1 ha. Forest, scrub, pasture, fields, water, cemeteries and green
  spaces come from it. freemapper leaves out roads, car parks, schools and other facilities, because a 1 ha area with
  its edges would be too coarse.
- There is no surface model, and there are no point clouds or permit notes yet: `freemapper permits` refuses an
  area in Portugal.
- Example maps show the [upper town of Coimbra and the Serra de Sintra](../../examples/README.md#portugal).

The map area must lie wholly in Portugal. The outline follows the border loosely; an area close to the Spanish
border touches both countries and is refused. Credits: “Fonte: Direção-Geral do Território (DGT), CC BY 4.0” with the
day the data were read, and “© OpenStreetMap contributors, ODbL”. The
[source reference](../regions/portugal-reference.md) names the services and the licence terms (ADR 0249).

### Netherlands

The Netherlands are usable for the European part, without the Caribbean islands. Everything comes from PDOK, the
open data platform of the Kadaster, and needs no key: the terrain and surface model of the AHN (Rijkswaterstaat,
CC0), the aerial photographs of Beeldmateriaal Nederland, the buildings of the BAG (Kadaster, CC0) and the land use
and roads of the BGT (CC0). Paths come from OpenStreetMap; freemapper downloads the extract of the country (about
1.35 GB) once. A map lies in ETRS89 / UTM 31N for the whole country.

What each source gives:

- **Point clouds.** The laser points of the AHN are not on PDOK. They lie as Potree octrees on `basisdata.nl`
  (for each square of 100 m AHN5 where it was flown, else AHN4), and that host sends every file on to the object store
  `fsn1.your-objectstorage.com`; both hosts are named by the adapter. freemapper reads only the nodes under the map,
  converts them from RD New to UTM 31 (0.1 m off at most, which is far below a 5 m cell of the vegetation) and keeps
  them as LAZ tiles in the cache. The AHN does not tell vegetation from other objects; classes 1 (everything above
  the ground that is not a building) and 2 (ground) are used, and overhead cables and structures are left out. A
  town of 1 km² reads about 560 MB and takes several minutes, an open area less; the cache keeps about 40 MB per
  km². `--content-set vegetation=off` leaves the clouds out. How well the thresholds of the green classes fit Dutch
  forest is not checked; `--green-thresholds` changes them.
- **Terrain.** The AHN has a model of the ground (DTM) and one of the surface (DSM) in 0.5 m cells. freemapper reads
  both onto the 1 m grid of the map. The DTM has no height under buildings and other objects; freemapper fills those
  holes from the edge inwards up to 50 m, so contours do not break at a house. The sea and what lies abroad stay
  empty.
- **Orthophoto.** The aerial photographs with 20 cm cells (the layer `Actueel_orthoHR`). The metadata state no
  restriction of use, but ask for the credit “Beeldmateriaal.nl”, which the line of the map carries.
- **Buildings.** The BAG register: buildings in use, under conversion, out of use and with a demolition permit.
  Buildings not yet built or never built are left out. The purpose (`gebruiksdoel`) gives the kind of use.
- **Land use and roads.** The BGT gives woods, shrubs, heath, marsh, grassland, fields, green space, bare ground,
  water, and the road surfaces: carriageways become traffic areas, foot and cycle paths become paths, car parks and
  pedestrian areas become squares, paved ground beside them becomes squares. Yards (`erf`), dry ditches and the
  transition between objects are left out, because they tell nothing about the ground. Bridges and tunnels are left
  out as well, since they lie over or under another object; steps come from OpenStreetMap.

Points to know:

- The vegetation comes from the laser points of the AHN (see above). Permit notes: see
  [Permit notes in the Netherlands](#permit-notes-in-the-netherlands).
- A map in the Lower Saxony or North Rhine-Westphalia at the border asks the cadastre of the Netherlands too, and
  the rasters end at the border (the map says so in a warning).
- The BGT answers only current objects; freemapper asks for them in degrees, because the service has no UTM 31.
- Example maps: a sprint map in Utrecht and a forest map in the Kaapse Bossen, see [examples overview](../../examples/README.md#netherlands).

The map area must lie wholly in the Netherlands. The outline is the land boundary of the Kadaster, simplified to
about 25 m. Credits: “Bron: PDOK (Kadaster, Rijkswaterstaat, Beeldmateriaal Nederland)” with the day the data were
read, and “© OpenStreetMap contributors, ODbL”. The [source reference](../regions/netherlands-reference.md) names the
services and the licence terms (ADR 0262).

#### Permit notes in the Netherlands

For an area in the Netherlands the notes come from three services of PDOK on `service.pdok.nl`, open without an
account (ADR 0268), not from the BfN and the BKG:

- **Natura 2000 areas** of the RVO (public domain mark), for habitats and birds together, with their names. The
  national parks and nature reserves outside Natura 2000, the Nature Network Netherlands and the protected nature
  monuments are not in the data.
- **Monuments** of the RCE (CC BY 4.0): national monuments (rijksmonumenten), protected townscapes and villages
  (beschermd stads- of dorpsgezicht) and world heritage, each with a link to its entry. Monuments of a province or a
  municipality and archaeological sites are not in the data, and a map reads at most 10 000 monuments.
- **Administrative units**: province and municipality from the area divisions of the CBS (CC BY 4.0), with the CBS code.

The hints name the Environment Act (Omgevingswet) for the permit or the assessment a Natura 2000 area can need, with the
province as the usual competent authority, the environmental permit (omgevingsvergunning) of the municipality for work
on a national monument, the owners of forest on a forest map and the event permit (evenementenvergunning) of the mayor
under the general local bylaw (APV). They cite no articles and do not show which rule applies to a given place. There is
no open source for the owners of forest.

### Denmark

Denmark is usable: the terrain model, the surface model and the orthophoto come from Datafordeler, the data portal
of the Agency for Data Supply and Infrastructure (SDFI). Buildings and land use come from GeoDanmark, also from
Datafordeler. Paths come from OpenStreetMap; freemapper downloads the extract of the country for that once (about
500 MB). A map lies in ETRS89 / UTM 32N for the
whole country, Bornholm included, where UTM 32N still holds (the scale error stays under 0.2 %).

**Nothing runs without a key.** Datafordeler asks for a free API key. You make it at <https://datafordeler.dk> (IT
systems, API key) and set it in the environment variable `FREEMAPPER_DK_TOKEN`. freemapper writes it into no file,
message, log or project file. A new key counts only after about 15 minutes and at first not on every server: single
requests still answer “Unrecognized Authentication key”; after a few minutes that stops.

What each source gives:

- **Terrain.** The DHM has a model of the ground (`dhm_terraen`) and one of the surface (`dhm_overflade`) in 0.4 m
  cells. freemapper reads both onto the 1 m grid of the map, in pieces of 1 km. The ground model has a height under
  buildings. The sea stays empty.
- **Orthophoto.** The GeoDanmark orthophoto of the spring flight, the layer `orto_foraar_12_5` at 12.5 cm. The 10 cm layer `orto_foraar_10` holds images only around Copenhagen and is white elsewhere.
- **Buildings and land use.** The WFS of GeoDanmark Vektor gives the footprints of the buildings, and forest, scrub
  (shelter belts too), heath, wetland, lakes and sand dunes. GeoDanmark names no use of a building (that is in the
  BBR); they appear as buildings of no known function. When the service of the buildings does not answer,
  official buildings already stored for the area stay; otherwise they come from OpenStreetMap. A warning says which.

Limits and gaps:

- No point clouds yet (no vegetation from laser points).
- Permit notes (`permits`): the Natura 2000 areas of the Miljøstyrelsen and the protected ancient monuments
  (fortidsminder) of the Slots- og Kulturstyrelsen, both without a key. The municipalities, the conservation orders
  (fredninger), the listed buildings and the protection lines around the monuments are missing; the notes say so
  (ADR 0273).
- Roads, squares and car parks are drawn from OpenStreetMap; GeoDanmark gives them as centre lines and edges, which
  are not read yet. The service `GEODKV` is on the list of services Datafordeler is phasing out (ADR 0271).
- The outline is the boundary of OpenStreetMap with about 2300 points; it is coarse at the border to Germany.
- The map area must lie wholly in Denmark, without Greenland and the Faroe Islands.

Credit: “Kilde: Styrelsen for Dataforsyning og Infrastruktur (SDFI)” with the day the data were read, and “©
OpenStreetMap contributors, ODbL”. The data fall under the SDFI's “Vilkår for brug af frie geografiske data”
(version of November 2022): commercial and non-commercial use is allowed, the source must be named, and the use must not
suggest that the agency approves or recommends it. Example maps show
[Christianshavn in Copenhagen and the Himmelbjerget](../../examples/README.md#denmark). The
[source reference](../regions/denmark-reference.md) names the services (ADR 0270).

### Belgium

Belgium is usable. The country has no national geodata service, so a map takes its data from the region it lies in, in
ETRS89 / UTM 31N for the whole country:

- **Flanders.** Terrain model and surface model of the DHMV II (1 m) and the aerial photographs from Digitaal Vlaanderen,
  buildings from the GRB. All open and without a key. The services publish in Belgian Lambert 72; freemapper warps the
  heights onto the 1 m grid of the map (the position is within 0.13 m of the service). Laser point clouds of the DHMV II
  for the vegetation (Open LiDAR portal, about 30 MB per 500 m tile; each tile is converted once to UTM 31 and kept in
  the cache). Some flights are winter flights (March 2015, for example) and understate thickets and foliage; the point
  classes know only ground, water and “unclassified”, so freemapper hides buildings with the GRB outlines. The point
  clouds are off by default (ADR 0286): the metadata of the dataset allow their use only for tasks of the public good
  after a registration (DHMV II licence), while the portal itself hands them out without a login. Whoever wants them sets
  `FREEMAPPER_BE_LIDAR=1` and answers for the licence. Without the variable the vegetation comes from other sources
  only. Credit: “LiDAR, ruwe remote sensing data DHMV II, Digitaal Vlaanderen”.
- **Brussels.** Terrain model (1 m), orthophoto (5 cm, read at 20 cm) and buildings from UrbIS. There is no surface
  model there, so the map has no nDSM.
- **Wallonia.** Orthophoto and buildings (PICC) from the SPW. The terrain model (MNT 2021-2022, 50 cm, CC BY 4.0) is a
  download you make: the SPW gives it out only as files. Order the area in the basket of the Géoportail; the ZIPs per
  province hold 12 to 56 GB and are not worth it for a map. Put the GeoTIFFs (Lambert 72 or Lambert 2008) into the folder `belgium/mnt-wallonia` of the
  cache. A run without them stops after the orthophoto and names the area in Lambert 2008 and in degrees, the page and the
  folder.
- **Paths and land use** come from OpenStreetMap for all three; freemapper downloads the extract of the country once
  (about 0.7 GB).

An area may cross a regional border (ADR 0284): freemapper asks each region it touches for the whole area and puts the
answers together. The height models fill each other's gaps, the orthophoto takes each pixel from the image of its region,
and the seam can lie up to 2.5 m beside the border. The images are from different days, so the seam stays visible. There is
no surface model and no nDSM, because only Flanders has one; a warning says so. When the area reaches into Wallonia, the
terrain files must cover the Walloon part. The buildings of a map that spans regions come from OpenStreetMap. A region counts from 1 m² of the area on, also as a narrow strip at the edge; the sea off the coast is no region, so a map of a beach is a map of Flanders. The [source reference](../regions/belgium-reference.md) names the services
(ADR 0280). Credits: “Bron: Grootschalig Referentie Bestand Vlaanderen, Orthofotomozaïek Vlaanderen, DHMV II, Digitaal Vlaanderen”, “Source : UrbIS (Paradigm, Région de
Bruxelles-Capitale)” or “Source : Service public de Wallonie (SPW) - MNT 2021-2022, orthophotos, PICC - https://geoportail.wallonie.be”, and “© OpenStreetMap
contributors, ODbL”. Brussels and Wallonia have no point clouds (Brussels: ZIPs of 1.7 GB per tile; Wallonia: only province ZIPs, no single tile). Permit notes (ADR 0285): `permits` asks, per region the map area touches, the municipalities and provinces
(`geo.api.vlaanderen.be`, UrbIS, SPW), the Natura 2000 areas, nature reserves, nature areas, national and natural parks and
Ramsar sites (`www.mercator.vlaanderen.be`, `ows.environnement.brussels`, SPW) and the protected heritage
(`www.mercator.vlaanderen.be`, `gis.urban.brussels`, SPW). No service needs a key. Not in the data: the owners of forest and
heritage that is only in an inventory. The terms of the SPW allow a static document such as the notes and forbid passing the
data on through a web service.

### Emilia-Romagna

Emilia-Romagna is the first usable region of Italy. All data of the region are open (CC BY 4.0) and need no key;
freemapper also downloads the OpenStreetMap extract of north-eastern Italy once (about 630 MB). A map lies in ETRS89 /
UTM 32N, near Rimini too.

- **Terrain.** The LiDAR models of the region with 0.5 m cells (2022 to 2025/26, Bologna and Modena flown on their
  own), read onto the 1 m grid of the map. They cover about two thirds of the region. Where they are missing, the
  heights come from the 5 m model of the region and a warning names the share. Contours, hillshade and slope are coarser
  there; small banks, knolls and pits are lost.
- **Orthophoto.** The open flights of the region, the newest on top. Where none covers the map the template stays white
  and the run names the share; with no flight at all (Ferrara, for one) the map has no orthophoto template. The AGEA
  orthophotos that cover everything are of restricted use and are not downloaded.
- **Buildings, streets, paths and land use** from OpenStreetMap.
- No surface model yet (so no nDSM), no point clouds and no permit notes.
- The map area must lie wholly in Emilia-Romagna.

The server of the region refuses connections for a while when it gets many requests in a short time. If a run stops that
way, try again later. Credit: “© Regione Emilia-Romagna, Comune di Bologna, Comune di Modena (CC BY 4.0)” with the day of
the download, and “© OpenStreetMap contributors, ODbL”. The [source reference](../regions/italy-reference.md) names the
services (ADR 0289).

### Trentino

All data of the Autonomous Province of Trento are open (CC BY 4.0) and need no key; freemapper also downloads the
OpenStreetMap extract of north-eastern Italy once (about 630 MB). A map lies in ETRS89 / UTM 32N.

- **Terrain and surface.** The LiDAR flight of 2014 with 0.5 m cells, averaged to the 1 m grid of the map. The two
  models give the nDSM. The province hands them out as uncompressed files of 500 m: the first map of a place
  downloads about 32 MB per km² for each model; after that they stay in the cache.
- **Orthophoto** of 2015 (20 cm) from the map service of the province.
- **Buildings, streets, paths and land use** from OpenStreetMap.
- Buildings, clearings and paths that are newer than 2014/2015 are missing from the height models and the orthophoto.
- **Vegetation** from the laser point clouds of the same flight (without leaves), about 40 MB per km².
- **Permit notes** name Natura 2000 sites, natural parks, the national park and provincial reserves, protected
  buildings and sites and the municipalities (`siatservices.provincia.tn.it`, `siat.provincia.tn.it`). The province
  has not mapped every constraint yet; local reserves and the owners of forest are missing.
- The map area must lie wholly in Trentino.

Credit: “© Provincia autonoma di Trento (CC BY 4.0)” with the day of the download and “© OpenStreetMap
contributors, ODbL”. The [source reference](../regions/italy-reference.md) names the services (ADR 0326, 0334).

### South Tyrol

All data of the Autonomous Province of Bozen that freemapper uses are open and need no key; freemapper also downloads
the OpenStreetMap extract of north-eastern Italy once (about 630 MB). A map lies in ETRS89 / UTM 32N.

- **Terrain and surface** (CC0). The province has models with 0.5 m cells for the settled areas and with 2.5 m cells
  for the whole province. Where the fine model has no height, the coarse one is used and a warning names the share of
  the map area; contours, hillshade and slope are coarser there, and small banks, knolls and pits are lost. A map
  downloads about 17 MB per km² for each of the two models.
- **Orthophoto** of 2023 (CC BY 4.0) from the map service of the province.
- **Buildings, streets, paths and land use** from OpenStreetMap.
- No point clouds yet.
- **Permit notes** name Natura 2000 sites, natural parks, the national park, biotopes, natural monuments, landscape
  protection areas, protected landscape elements, drinking water protection zones, listed buildings, archaeological
  zones and the municipalities, all from the WFS of the province (`geoservices1.civis.bz.it`, CC0). Ensemble
  protection, areas of mere archaeological risk and the owners of forest are missing.
- The map area must lie wholly in South Tyrol.

Credit: “© Provincia autonoma di Bolzano - Alto Adige (CC0, CC BY 4.0)” with the day of the download and
“© OpenStreetMap contributors, ODbL”. The [source reference](../regions/italy-reference.md) names the services
(ADR 0338, 0348).

### Norway

Norway is usable: the terrain and the surface model come from Kartverket through Geonorge, open and without a key.
Buildings, paths and land use come from OpenStreetMap; freemapper downloads the extract of the country once (about
1.4 GB). A map lies in ETRS89 / UTM 32N west of 12° E, in UTM 33N up to 18° E, in UTM 34N up to 24° E and in UTM 35N beyond, by its centre.

What each source gives:

- **Terrain.** The height model `las_dtm` of the service `hoyde-dtm_somlos` has 0.25 m cells. freemapper reads it onto the
  1 m grid of the map, in pieces of 1 km.
- **Surface model.** The layer `las_dom` of the service `hoyde-dom_somlos`, on the same grid. The nDSM comes from it.
- **Buildings, paths, land use.** From OpenStreetMap. The FKB vector data of Kartverket belong to Norge digitalt and
  are not open to a private person.

Limits and gaps:

- **No orthophoto.** Norge i bilder needs a token from a GeoID account, which a private person cannot get. The map has
  no orthophoto template, and the run says so in a warning line.
- Where Kartverket has not flown, the service answers with empty tiles. freemapper reads that as “no height”. When no
  height is left in the area, the run stops and names the model.
- No point clouds yet.
- Permit notes (`permits`): the protected areas (national parks, nature reserves, landscape protection areas and more)
  of the Naturvernområder of the Miljødirektoratet, without a key and under NLOD 2.0 (ADR 0275), and the counties and
  municipalities of the map area with their number, from the service of the administrative units of Kartverket (CC BY 4.0,
  ADR 0275, addendum). The notes also say how
  the Cultural Heritage Act (kulturminneloven) protects monuments (archaeological sites from before 1537 and Sámi sites
  older than 100 years, a safety zone of 5 m), and, on a forest map, that the owner must agree to an event. freemapper
  does not read the monuments of the Riksantikvaren: their terms ask for written permission before the data are passed
  on. Proposed protected areas and the owners of forest are missing.
- The map area must lie wholly in Norway.

Credit: “Kilde: Kartverket (CC BY 4.0)” with the day the data were read, and “© OpenStreetMap contributors, ODbL”. Example
maps show [Bergen and the Nordmarka at Sognsvann](../../examples/README.md#norway). The
[source reference](../regions/norway-reference.md) names the services (ADR 0274).

### Finland

Finland is usable: the terrain model, the orthophoto, the buildings and the land use come from the Maanmittauslaitos
(National Land Survey of Finland, NLS). Paths come from OpenStreetMap; freemapper downloads the extract of the country
for that once (about 780 MB). A map lies in ETRS89 / UTM 35N for the whole country. That is the same projection as
ETRS-TM35FIN (EPSG:3067), the one the NLS publishes in. In the east and the south-west UTM 36N or 34N would be closer;
the scale error stays under 0.2 %.

**Nothing runs without a key.** The NLS asks for a free API key for every service. You make it in the service My
Account (Oma tili) on maanmittauslaitos.fi and set it in the environment variable `FREEMAPPER_FI_TOKEN`. freemapper
writes it into no file, message, log or project file.

What each source gives:

- **Terrain.** freemapper gets the elevation model of 2 m (made from laser data) through the file service: a job that
  is ready after a few seconds. It reads the model bilinear onto the 1 m grid of the map. An area may have at most
  100 km². Where it has no height, such as the sea, it stays empty. There is no surface model; the nDSM comes from the
  laser points (see below).
- **Orthophoto.** The layer `ortokuva` of the open tile service with 25 cm cells, on the grid of the map and without a
  conversion. A large map takes a coarser zoom (at most 1600 tiles). When tiles are missing, a warning names the share;
  the gap is white.
- **Point clouds.** freemapper gets the laser data (0.5 points per m², LAZ) from the same file service by the sheet of
  the map (sheet grid 1:5000, 3 km by 3 km, about 5 MB per km²) and keeps them in the cache; the vegetation candidate
  comes from them, as in other countries. The run names a sheet without data (the sea) in a line. The points are
  in ETRS-TM35FIN already, so nothing is converted. The NLS publishes no surface model, so the highest point per cell stands for the surface and gives the nDSM, as in Sweden (ADR 0282). Without point clouds (`vegetation=off`) there is no nDSM.
- **Buildings and land use.** The topographic database (Maastotietokanta) of the NLS, through its OGC API Features.
  Buildings are the collection `rakennus`; the database tells their use only as a code, so each is a building of no
  known use. Land use comes from the collections for bog and marsh (`suo`, `soistuma`), lakes and rivers as areas
  (`jarvi`, `virtavesialue`), rock, boulder fields and sand (`kallioalue`, `kivikko`, `hietikko`), fields and meadows
  (`maatalousmaa`, `niitty`), cemeteries, sports and recreation areas and parks. The database has no forest area:
  the wood on the map comes from OpenStreetMap. When the service does not answer or refuses the key, stored
  official buildings stay, otherwise they come from OpenStreetMap; a warning says which.

- **Permit notes.** `permits` names the Natura 2000 areas, the nature reserves and wilderness areas of the Finnish
  Environment Institute (Syke, `paikkatiedot.ymparisto.fi`) and the protected cultural heritage of the Museovirasto
  (`geoserver.museovirasto.fi`: ancient monuments, RKY environments, World Heritage sites, protected buildings). Neither
  service needs a key; the key of the NLS does not go to them.

Limits and gaps:

- The nDSM comes from the laser points, not from a surface model; with thin points (0.5 per m²) it is coarser than elsewhere.
- The permit notes name no municipality: the municipal boundaries of the NLS need the key, and the key goes only to
  the services of the NLS. Not in the data: the owners of forest (Metsähallitus and private), landscape protection,
  buildings protected by a plan of the municipality and regional heritage.
- The outline is the boundary of OpenStreetMap with about 1000 points, territorial waters and Åland included; it is
  coarse at the borders.
- The map area must lie wholly in Finland.

Credit: “Sisältää Maanmittauslaitoksen aineistoa (CC BY 4.0)” with the day the data were read, and “© OpenStreetMap
contributors, ODbL”. The NLS has not confirmed the wording. The [source reference](../regions/finland-reference.md)
names the services (ADR 0276, 0277, 0278, 0279). Examples: [Porvoo](../../examples/finland-porvoo-sprint/) (sprint) and [Nuuksio](../../examples/finland-nuuksio-forest/) (forest), see [examples overview](../../examples/README.md#finland).

### Estonia

Estonia is usable: terrain model, surface model and orthophoto come from the Land and Spatial Development Board
(Maa- ja Ruumiamet), without an account or a key. Buildings and land use come from the Estonian Topographic Database
(ETAK), paths from OpenStreetMap; freemapper downloads the extract of the country once for that (about 130 MB). A map
lies in ETRS89 / UTM 35N for the whole country.

What each source gives:

- **Terrain.** The terrain model with cells of 1 m. freemapper reads from the file of a 5 km sheet only the blocks
  under the map.
- **Surface model.** The model with cells of 1 m, a file of about 4 MB per km². It stays in the cache.
- **Orthophoto.** In built-up areas the 1 km sheet with cells of 10 cm (20 to 55 MB), elsewhere the 5 km sheet with
  cells of 20 cm (170 to 350 MB). Where the 1 km sheet was flown more than three years before the 5 km sheet,
  freemapper takes the newer 5 km sheet. The estimate before a run always names the large sheets. The image of the map has
  cells of 20 cm.
- **Buildings and land use.** ETAK through the service of the Environment Agency: houses and outbuildings (no
  foundations or ruins), green areas, fields, meadows, forest and shrubs, bogs and swamps, water and paved areas.
  Private yards and production yards count as private ground.
- **Point clouds.** For the vegetation (on as candidates, `vegetation=off` switches it off) freemapper downloads for
  each 1 km sheet the newest spring flight without leaves (`tava`), about 20 to 60 MB per km², converts it to UTM 35
  and keeps it in the cache. It takes neither the summer flights of the Board (with leaves) nor its dense flights over
  towns. The green thresholds are set on flights in Germany and have not been checked in the terrain in Estonia
  (ADR 0312).

Limits and gaps:

- The area page shows no orthophoto, because the map service of the Board carries a watermark.
- A sheet the geoportal gives nothing for stays empty; a warning names the share. Sheets at the coast and the border
  are not checked.
- The map area must lie wholly in Estonia.

The permit notes (`permits`) name the protected areas of EELIS (Natura 2000, protected areas, protected single
objects), the cultural monuments of the register of the National Heritage Board, and the county and municipality. The
protection zones around monuments, valuable buildings of plans and the owners of forest (the state's RMK and private)
are not in these data (ADR 0323).

Credit: “Republic of Estonia Land and Spatial Development Board” with the data and their date, and in
`ATTRIBUTION.txt` also the [licence](https://geoportaal.maaruum.ee/opendata-licence); besides “© OpenStreetMap
contributors, ODbL”. When you pass the map on, pass the licence link on. The
[source reference](../regions/estonia-reference.md) names the services (ADR 0304, ADR 0312). Examples: [Tartu](../../examples/estonia-tartu-sprint/) (sprint) and [Taevaskoja](../../examples/estonia-taevaskoja-forest/) (forest), see [examples overview](../../examples/README.md#estonia).

### Great Britain

freemapper makes schoolyard, sprint and forest maps in England, Scotland and Wales. The map uses
ETRS89 / UTM 29N, 30N or 31N according to its centre. Terrain comes from 1 m LiDAR in England and
Wales. In Scotland it comes from the LiDAR surveys of the remote sensing portal: the 0.5 m tiles
of the Scottish Land LiDAR Programme first, else earlier surveys of 0.5 or 1 m. OSTN15 aligns the elevations with
OpenStreetMap. A map across the border of England and Wales or of England and Scotland reads the LiDAR of both sides. Where the area, or a part of it, has no LiDAR, the 50 m OS Terrain 50 archive
fills the heights, and a warning names the share. The archive costs about 162 MB on the first download and is kept in the cache. The map
has no aerial imagery. See the [British examples](../../examples/README.md#england)
and [source reference](../regions/great-britain-reference.md).

England uses Geofabrik county extracts. Scotland and Wales use their national extracts. Areas
must lie within Great Britain (ADR 0231).

`freemapper permits` lists the local authorities from the Office for National Statistics,
with their codes, Welsh names where published, and their shares of the map area. It lists
Sites of Special Scientific Interest (SSSI) with their shares. It also gives links to Scheduled
Monuments and Listed Buildings where the authorities publish them. Listed Buildings are checked
by their register points. After a successful permit run, the
stored data work offline. See the [source reference](../regions/great-britain-reference.md).

### Northern Ireland

Northern Ireland is usable for schoolyard, sprint and forest maps. Buildings, paths and land use come from
OpenStreetMap, from the Geofabrik extract of Ireland and Northern Ireland (about 400 MB on the first map). The terrain
is the OSNI Open Data 50 m DTM of Land & Property Services, open under the Open Government Licence v3.0 and without a
key. The first map downloads it once (37 MB) and keeps it in the cache as a grid of about 41 MB. A map lies in ETRS89 /
UTM 29N or 30N according to its centre; freemapper moves the heights from the Irish Grid with the published
seven-parameter transformation, good to about 1 m.

The model has one height every 50 m. freemapper interpolates it to 5 m cells, but contours, hillshade and slope show
only the broad shape of the ground, and banks, knolls, pits and small hills are lost. That is fine for a flat
schoolyard or park, poor for a forest map.

Along many rivers and around Belfast and Lough Neagh there is LiDAR with 1 m cells: the River Basin LiDAR of OSNI
(2004 to 2014) and the surveys of the Department for Infrastructure (Belfast 2006, Lough Neagh 2017), also open under
the Open Government Licence. They come as large ZIPs on OpenDataNI. freemapper knows from an index it ships which 1 km
tiles lie where and reads only the tiles under the map from these ZIPs, a few hundred kB to a few MB each; the estimate on the area page and
`estimate_download` name them. The tiles stay in the cache. Where surveys overlap, the newest one counts. Where
the LiDAR lies, the terrain has 1 m cells, and the surface model of the same survey gives the nDSM and the vegetation
candidates. Where it has gaps, the heights come from the 50 m model, and the map warns with the share of the area
that has only these coarse heights. A map with no LiDAR at all keeps the warning about the 50 m model. Some surveys
have no surface model as a grid (most of 2010), so there is no nDSM there.

There is no orthophoto. The permit notes (chapter 12) name the council, the protected sites of the Northern Ireland
Environment Agency and the monuments of the Department for Communities. The map area must lie wholly in Northern
Ireland (ADR 0248). Example maps show [Armagh and Belvoir Park Forest](../../examples/README.md#northern-ireland);
the [source reference](../regions/northern-ireland-reference.md) names the services, licences and known gaps.

#### Permit notes in Northern Ireland

All sources are open under the Open Government Licence v3.0 and need no key:

- **Council**: the local government district from the boundaries of the Office for National Statistics
  (`services1.arcgis.com`, the same service as in Great Britain), with its ONS code and share of the map area.
- **Protected sites** of the Northern Ireland Environment Agency (NIEA): Areas of Special Scientific Interest (ASSI),
  Special Areas of Conservation (SAC) and Special Protection Areas (SPA) from the ArcGIS services of DAERA
  (`services-eu1.arcgis.com`). Ramsar sites and national nature reserves have no service; OpenDataNI
  (`admin.opendatani.gov.uk`) has each as one file of the province from August 2020 (1.2 and 4.3 MB). freemapper keeps
  both in the cache and downloads them again after 30 days. Local nature reserves of the councils are in no open
  data, and the notes say so.
- **Monuments** of the Historic Environment Division of the Department for Communities (`services2.arcgis.com`,
  updated monthly): scheduled monument areas and listed buildings of grades A, B+, B1, B2 and B, each building with a
  link to its entry in the Buildings Database. Buildings the record lists only as "Record Only" are left out.

The hints name the NIEA for protected sites (the declaration of an ASSI lists the operations that need its consent),
the Historic Environment Division for monuments (scheduled monument consent) and the council for council land. Many
forests belong to the Forest Service of DAERA, which issues permits for events in them; its land is in no open data,
so when the map holds forest the notes say to ask the Forest Service or the owner. The notes are a pointer, not legal
advice.

### Austria

Austria is usable. The terrain model (contours, hillshade, slope, relief) and the surface model (the nDSM, so
the trees and the vegetation) come from the airborne laser scanning of the BEV, the federal office of metrology and
surveying, which publishes them as open data under CC BY 4.0 without a key or an account (credit "© BEV (CC BY
4.0)"). The orthophoto comes as tiles from basemap.at (credit "Datenquelle: basemap.at (CC BY 4.0)") at about
0.2 m on the ground; for an area of more than about 2 km on a side freemapper takes a coarser zoom, so that it does
not ask for thousands of tiles (ADR 0216). Where basemap.at has no tile, the image is white and a warning names the share. Paths and land use come from OpenStreetMap (ADR 0206, ADR 0215). The buildings come from the services of the two states in Tirol and in Vienna: the roofs of the Land Tirol
(credit "Datenquelle: Land Tirol – data.tirol.gv.at (CC BY 4.0)") and the multi-purpose map of the city of Vienna
("Datenquelle: Stadt Wien – data.wien.gv.at (CC BY 3.0 AT)"). Everywhere else they come from the map service of the BEV
("© BEV (CC BY 4.0)", the building areas of the DLM). An area takes one source as a whole. When it lies within 1 km of
the border of Tirol or Vienna, the BEV applies, so that the sources do not mix (ADR 0223, ADR 0228). In the country the
BEV has up to 40 % more buildings than OpenStreetMap. A square kilometre costs up to 1 MB, an area of 2 km on a side one
request. Footprints that overlap are merged into one area. When the service of buildings does not answer, official
buildings already stored for the area stay, and a warning names their date. Otherwise the buildings come from
OpenStreetMap, also with a warning. The next run asks the service again. freemapper does not
read the cadastre (18 GB).

The terrain is read by range from the 50 km tiles of the newest release. Each tile is 8 to 13 GB, but freemapper
never downloads a whole one: a square kilometre costs about 4 MB for each model and 6 MB for the orthophoto. The
first map also downloads the OSM extract of Austria (about 820 MB) into the cache. The tiles are in the European
system LAEA (EPSG:3035); freemapper moves them into the UTM system of the map, zone 32 west of 12° E (Vorarlberg,
Tyrol) and zone 33 east of it. An area must lie wholly in Austria; the border is that of Natural Earth, a few
hundred metres accurate. In the Alps `--contour-interval auto` takes 10 m in steep land; 5 m is kept with
`--contour-interval 5`.

#### Permit notes in Austria

For an area in Austria the notes come from the collection of protected areas of the Umweltbundesamt (Environment Agency
Austria, `dservices7.arcgis.com`, ADR 0224), not from the BfN and the BKG. The service is open and needs no account;
the data are under CC BY 4.0 and the credit reads "© Umweltbundesamt, Zusammenstellung der INSPIRE-Dienste der
Länder". freemapper reads the national parks, nature reserves, European protected areas (Natura 2000), landscape
protection areas, protected landscape parts, nature parks, biosphere parks and other protected areas of the states,
zones included. Nature conservation is a matter of the states in Austria; the hint says what holds for all of them (the
ordinance on the area states what is allowed there, and events, leaving the paths and motor vehicles can be banned or
need a permit) and names the district administrative authority or the state government as the authority. The administrative
units the area lies in (state, political district and municipality) come from the open WFS "Regionale Gliederungen" of
Statistik Austria (`www.statistik.at`, ADR 0229, CC BY 4.0, source "Datenquelle: Statistik Austria -
data.statistik.gv.at"); in Vienna it names the 23 districts of the city as municipalities and the city as the district
"Wien". There is no source with the position of the monuments (ADR 0230): the Bundesdenkmalamt publishes a list of the
immovable monuments under protection for each state, by municipality and address, but without a position. The hints say
so for every area in Austria, so that nobody reads "no monuments", name the regional office of the Bundesdenkmalamt
(Landeskonservatorat) as the place to ask, and point out that the destruction or alteration of a protected monument
needs a permit. Not read: water protection areas and protected forests; the hints on forest owners and roads are
missing too.

### Adapters of your own

The states above are built into the program. A further state or country can be added as a folder, if its
services are standard ones: a WFS or an OGC API Features service for the cadastre, a WMS and a WCS for the
orthophoto and the height models. The folder has the name of the adapter's id and holds a `manifest.toml` and a
boundary file. freemapper reads such folders from your adapter folder:

| System | Adapter folder |
|---|---|
| macOS | `~/Library/Application Support/freemapper/adapters` |
| Linux | `~/.config/freemapper/adapters` |
| Windows | `%APPDATA%\freemapper\adapters` |

The variable `FREEMAPPER_ADAPTER_DIR` names another folder by its absolute path; a relative path is ignored
with a warning. `freemapper adapters list` shows every adapter with where it comes from, the day it was last
checked and the servers it asks, and names your adapter folder in its last line. A folder with a mistake is
left out with a warning that names the file and the line; the other adapters still load. An adapter in
your adapter folder with the id of a built-in one replaces it, with a warning (see "Correcting an address yourself"). If
it has an id of its own and lies on the ground of another adapter, the list names that one: a
map there gets the objects of both.

The area page and the AI assistant read the adapter folder when they start. If one of them is already running
when you add or change an adapter, close it and start it again; until then it does not know the adapter.

An adapter makes freemapper ask the servers it names, and no others. Still, read a manifest before you copy it
into your adapter folder: `[net] hosts` lists every server.

A project folder can bring adapters along in its folder `adapters`. freemapper loads them only when you say so,
with `--adapters-from-project` on `init`, `fetch`, `derive`, `export` or `run`, and then names each in a warning
with the servers it may ask. The area page and the AI assistant never load them. Use the switch for a project of
your own.

`freemapper adapters check <folder>` checks the folder of an adapter without asking a server: whether it would
load, and what its author should know. With `--live --bbox minLon,minLat,maxLon,maxLat` it also asks the
services of the adapter for a small box inside its boundary (150 m by 150 m is enough) and says what arrived
for each capability:

```sh
freemapper adapters check ~/my-adapters/elbaue
freemapper adapters check ~/my-adapters/elbaue --live --bbox 12.2430,51.8350,12.2452,51.8364
```

The exit code is 0 when the adapter passes, 1 with findings and 2 when the check could not run.

How to write an adapter is in the [guide for contributors](../adapters/en.md), with a
[tutorial](../adapters/tutorial.md) that builds one step by step and a
[reference](../adapters/manifest-v1.md) of every key of the manifest. The manifests of the built-in states in
`crates/adapters/de/manifests/` are examples.

### When a service moves

For a built-in state freemapper asks only the servers its adapter names. When an agency moves a service to
another server, the fetch fails with a message that starts with the refused address, names the state and ends
with a command. With that command you allow the state the one host until a new version of freemapper knows it
itself:

```sh
freemapper adapters allow-host hessen new-server.hessen.de
```

The area page and the AI assistant read the allowed hosts when they start. If the fetch failed there, close
the page (or quit the assistant) and start it again after the command; until then it refuses the host as before.

Take the host from the message and check that it belongs to the agency of the state. Report the move (chapter
17), so that the next version brings the host. Once a new version brings the host, the next `find`, `init`,
`fetch`, `derive`, `export` or `run` says in a warning that your entry is no longer needed and removes it. The area page and the AI assistant
through MCP never change the file.

The allowed hosts are in `allowed-hosts.toml` in your configuration folder (`freemapper` under
`~/Library/Application Support`, `~/.config` or `%APPDATA%`), and nowhere else: a project folder, an environment
variable of freemapper, a switch of a run or the AI assistant through MCP cannot add a host. Where the
configuration folder is, the system says, on Linux and macOS through `HOME` and `XDG_CONFIG_HOME`; whoever sets
those for freemapper, the configuration of an MCP client for example, picks the file with them. A host must be a
DNS name; an IP address, `localhost`, a name of the local network, a wildcard or a port is refused. For an
allowed host, too, freemapper connects to servers on the internet only. `freemapper adapters list` shows the
allowed hosts per state, and `freemapper adapters disallow-host hessen new-server.hessen.de` takes one back.

### Correcting an address yourself

`allow-host` only adds a host. When a state moved a service to a new address, you can also change the address
yourself, without waiting for a release: your own adapter folder with the id of the state takes the place of the
built-in adapter. You do not write the folder from nothing; `adapters export` writes the built-in one, and you
change the few places that moved.

The short way is `freemapper sources`: `sources list hessen` shows the addresses of the state, each with its path
in the manifest (`alkis.url`, `permits.wfs[0].url`, `net.hosts[1]`) and whether the manifest in force is the built-in
one or yours. `freemapper sources set hessen alkis.url https://new.example.org/wfs` changes one address in your own
adapter folder. If the folder is not there yet it is made from the built-in manifest first, the way `adapters
export` does it. The whole manifest is checked before anything is written; a change that would not pass is
refused and nothing is written. An address on a host the manifest does not declare is refused too, unless you pass
`--add-host`, which adds the host to `[net] hosts` and says so. `sources diff hessen` shows what your folder changes
against the built-in manifest, `sources check hessen` is `adapters check` on your folder, `sources get hessen
alkis.url` prints one address for a script, and `sources schema` lists the keys of a manifest that hold an address
(`--json`: as a JSON Schema). The command writes only into your own adapter folder, never into a project folder.
Credit and licence stay as the manifest states them; keep them right if the service changed hands. Restart the
MCP server or the area page afterwards.

When a service moves, the correction can also arrive without you doing anything and without a new release: as a
signed list of corrections. `freemapper sources update` gets it from GitHub (the pre-release `sources`), checks the
signature with the same key as `freemapper update` and stores it in your settings folder (`sources/`). At every
start freemapper checks the stored list again and changes the built-in manifests with it; a correction applies only
where the manifest still holds the old address, and the whole manifest must pass its check with the host rules
afterwards. An invalid or changed list is not used, with a warning; the addresses of the program then count. Your own
adapter folder has priority and stays untouched. Nothing asks GitHub unless you do: `sources update --mode on`
turns on a daily check (only for commands that use the network anyway, never with `--offline`), `--mode off` turns
it off again, `sources update --remove` deletes the stored list, and `sources corrections` shows what each
correction does to this program (`--json` for scripts). A program built from source does not fetch the list. The
steps below are the same by hand.

1. Export the state. The id is the one `freemapper adapters list` shows:
   `freemapper adapters export hessen ~/my-adapters`. This writes the folder `~/my-adapters/hessen` with the
   manifest (`manifest.toml`) and the files it names (the boundary, for some states the boundaries of the OSM
   extracts). The command never writes into a folder that has files in it. Saxony-Anhalt declares its orthophoto
   as a service, and an adapter like that needs a provider of its own to load as a replacement: its export names
   the provider `saxonyanhalt`, and its downloads then go to a cache folder of their own.
2. Change the address in `manifest.toml`: the `url` of the service that moved and, if the host is new, the host
   in `[net] hosts`. Raise `revision` if the data a map gets changes. Do not touch what you do not need to.
3. Check the folder: `freemapper adapters check ~/my-adapters/hessen`. It names the one warning
   `check.built-in-id` (the id is built in, so the folder will replace it); every other finding is yours to fix.
   `--live --bbox minLon,minLat,maxLon,maxLat` also asks the services.
4. Put the folder into your adapter folder (`freemapper adapters list` prints where it is, or set
   `FREEMAPPER_ADAPTER_DIR` to an absolute path). From the next start the folder replaces the built-in adapter.
5. See that it took: every start of the program prints the warning `adapter.replaces-built-in`, `freemapper
   adapters list` shows the state as `from your folder`, and `adapters list --json` has `"replaces_built_in":
   true`.
6. To go back, delete the folder. The built-in adapter is there again at the next start.

What the replacement is held to: it asks only the hosts its own manifest names; the hosts you allowed with
`allow-host` for the built-in adapter do not carry over. Credit and licence are those of the manifest, so keep
`[credit]` and the licence right when the service changes the licence. A newer freemapper that changes the
built-in state does not reach a region whose folder replaces it: when the built-in adapter has a higher
`revision`, `adapters check` (`check.built-in-newer`) and every start (`adapter.replacement-outdated`) say so;
export again and carry your changes over. A folder in a project (`--adapters-from-project`) never replaces a
built-in adapter, and the area page and the AI assistant through MCP read only your own folder.

What a folder cannot replace: only what the manifest declares is in the export. The code of the state stays in
force beside your folder: the cadastre of Berlin, Baden-Württemberg, Bremen and Bavaria, the laser point clouds,
the register layers and the permit sources. Addresses that sit in that code stay as they are: the services of
Berlin that the program fetches by code, the cadastre of Bremen, the Feinkartierung of Hamburg, the tile overview
of the orthophoto of Schleswig-Holstein, the tile addresses of Saxony and the permit sources that no manifest
table describes. Poland's adapter is code and has no
manifest to export. If the moved service is one of those, report it (chapter 17) and use `allow-host` until the
next release.

An assistant that moved a service for you proposes the change, shows it and writes it only after you agreed.

## 14. Working on later

- **Your map is safe:** running `run` again (or "please fetch again") leaves an existing map unchanged.
  It only updates the templates and candidates. If buildings or canopies are missing from the map,
  freemapper tells you.
- **Write it again:** `--force` replaces the map. The old one is kept as `.omap.bak`.
  If there is already a backup with other content, it is renamed to `.omap.bak.1`, the next one to `.omap.bak.2`
  and so on. `.omap.bak` is always the newest. The same holds for the training map, its views and the OCAD maps
  (`.ocd.bak.1`). freemapper deletes no backup; you can delete those you no longer need.
- **Training map:** it too stays as it is on another `run --training`. freemapper builds it from the data, so your
  corrections in OOM do not reach it. To write only the training map again, delete `<name>-training.omap` and call
  `run --training`. `run --training --force` replaces the base map as well (chapter 10).
- **Water in an older map:** a map made before this version has no water yet. Running `run` again does
  not add it. Only `run --force` writes the map again, with water, as for all other map objects. The old
  map is kept as `.omap.bak`, the OCAD map as `.ocd.bak`. Every `run` renews the candidates and the
  check print (`--pdf-candidates`). So the check print shows the water without `--force`, and the candidates show
  the water from OSM and the narrow water from the cadastre.
- **Change the area:** run `select` on the existing folder, then `run` again.
- **Without internet:** `--offline` works with the data downloaded before.
- **Data currency:** freemapper only downloads what was republished. If a provider changes a tile, you
  get a "changed upstream" warning.

### Going on in Gratic

[Gratic](https://gratic.app) is a map editor in the browser. Once your project has a map, the area page and the desktop app have
the button *Open in Gratic*:

1. Click *Open in Gratic* and then *Continue* in the dialog. Gratic opens in the browser.
2. Sign in there or create an account, and click *Accept*. You have 10 minutes for that.
3. freemapper sends the map. It opens in the same browser tab.

What you should know:

- freemapper sends the base map and the candidates as they lie in the project folder, with the corrections you saved in
  OOM. In Gratic each candidate layer is a layer of its own, hidden at first. Esri's aerial imagery lies underneath as the
  background. Your own orthophoto and the other templates do not come along.
- The symbols come from freemapper's symbol set in the size of your map. If you changed the colours or widths of a symbol
  in OOM, Gratic still shows the original one.
- For this freemapper writes a file in Gratic's format (`.gratic`). When it cannot write a map that way, for example
  because you made or duplicated a symbol in OOM, or when Gratic refuses the file, it sends the base map alone as `.omap`,
  as before, and tells you why; when Gratic refused the file, you read Gratic's reason there.
  On very large maps the largest candidate layers are left out, and the text beside the button names them.
- Every time makes a new map in Gratic. What you change there does not come back to the project folder.
- Nothing is sent before *Accept*. Until then you can cancel in freemapper.
- Gratic takes files up to 16 MB with at most 50,000 objects, and an `.omap` up to 13 MB.
- The map is on the server of Gratic afterwards. If it can hold data with a restriction on publication, such as the buildings from
  Byggnad in Sweden, freemapper warns you first. With "Open sources only" you get a map without them.
  Swedish maps always give the warning, because a finished map does not show where its buildings come from.
- The credit lines must stay on the map (chapter 16).

### Going on with an Android tablet

With OpenOrienteering Mapper for Android you can edit the map in the terrain. `freemapper share` takes the project to the
tablet and brings the changes back. This way and the app freemapper-transfer are only for going on in OOM. The generated OCAD file
is edited on mobile devices with the OCAD App instead.

**Setting up the tablet** (once, Android 8 or newer):

1. Install OpenOrienteering Mapper. The [OOM downloads](https://github.com/OpenOrienteering/mapper/releases/latest) hold files for Android; the one ending in
   `Android-arm64-v8a.apk` fits almost all tablets.
2. On the tablet, open [freemapper.de/app](https://freemapper.de/app/), download the APK file of the app
   freemapper-transfer and tap it. The first time, Android asks whether the browser may install apps.
3. Start the app, tap "Choose folder" and open the folder `OOMapper`. If it does not exist yet, create it there.
   Confirm with "Use this folder" and "Allow".

The [manual of the app](https://github.com/HenryJobst/freemapper-transfer/blob/main/docs/manual/en.md#installing) shows every step with pictures and helps if the
installation fails. It also works without the app, see below.

**Sharing the project.** On the computer:

```sh
freemapper share my-school
```

![Page of freemapper share with QR code, address, code and what came back from the tablet](images/share-en.webp)

A page opens in the browser with a QR code, an address and a code of six digits; the terminal shows the same. Computer and tablet must be in the same
network. Leave the command running until everything is transferred, and stop it with Ctrl+C. For the way back, just start
it again later. If the firewall of Windows or macOS asks, allow freemapper access on the private network.

![Terminal with the output of freemapper share: address, code and QR code](images/share-terminal-en.webp)

**With the app:** tap "Scan code" and point the camera at the QR code. Then tap "Fetch project"; the app puts the project into
the folder of OOM. After drawing, save and close the map in OOM and tap "Send back" in the app. It sends only the changed and
new files.

**Without the app:** type the address into the browser of the tablet, `192.168.178.23:8770` for example, and then the code.
Download the project as a ZIP file and unpack it into the folder `OOMapper`. To send back, save and close the map in OOM, open
the page again and choose the changed files.

What happens to a file that comes back:

| On the computer | Result |
|---|---|
| file unchanged since it was fetched | replaced, the old one stays as `.bak` |
| file changed in the meantime | stays; the tablet's lies beside it as `<name>-tablet-<time>` |
| no such file yet, a GPS track for example | stored |
| templates and candidates freemapper writes itself | stay; the tablet's lies beside them |
| file came through the browser | never replaces one, but lies beside it |
| map is incomplete, for example because the tablet ran out of space while saving | never replaces one, but lies beside it; the message says so |

freemapper also keeps everything that comes back unchanged in `returns/` in the project folder, and deletes nothing there.
A return may hold at most 1 GiB and 1000 files.
While a `run` is working, a return waits until it is done.

Note:

- The transfer is not encrypted. Use it in your home network or over your own hotspot, not in an open Wi-Fi.
- If the map is open in OOM on the computer while it is replaced, close it there without saving and open it again.
- No `run --force` after the work in the terrain: it writes the map again from the data. Your work is then only in the
  backup `.omap.bak`.
- If the tablet does not find the address, the computer may have several networks (VPN, Docker). Name the address of the
  Wi-Fi with `--address`. Some guest networks do not let devices talk to each other; a hotspot helps then.

## 15. Messages and what to do

freemapper has German and English texts and 19 more languages (see below). The language comes from `--lang de` or `--lang en`, else from the
environment variable `FREEMAPPER_LANG`, else from the system language (`LANG`), else it is English. On Windows
`LANG` is usually not set; use `--lang de` there if you want German.

The program also speaks Polish, Czech, Danish, Spanish, Estonian, Finnish, French, Hungarian, Italian, Lithuanian,
Latvian, Norwegian (Bokmål), Dutch, Portuguese, Russian, Slovak, Slovene, Swedish and Ukrainian (`--lang pl`,
`--lang cs` and so on). These texts are drafted by machine, no native speaker has read them, and mistakes are
possible. Corrections are welcome as an issue or a pull request: the texts live per language in
`crates/freemapper-cli/i18n/<language>/freemapper.ftl` and `crates/freemapper-adapter-api/i18n/<language>/notes.ftl`,
and the guide is `crates/freemapper-cli/i18n/README.md`.

German covers the lines the program prints at the end of a step, such as "Wrote …" and the hints after `run`
and `export`, and the error messages. An error message starts with `error:` (German `Fehler:`), and the program
then ends with exit code 1. The MCP server and the area page report errors in the program's language too. What
a server, the operating system or a parser says inside an error stays as it is.

Progress lines and warnings come in the program's language too; a warning starts with `warning:` (German
`Warnung:`). The help (`--help`, `freemapper help <command>`) and the messages about wrong calls are translated too; only the placeholders of the usage line such as `[OPTIONS]` and `<DIR>` stay. The MCP server describes its tools to the assistant in the program's language and answers in it; `--lang en` after `mcp` keeps it English. The area page takes the
program's language when `--lang`, `FREEMAPPER_LANG` or the system names one; otherwise it follows the browser's
language. The most important messages, in their English wording:

| Message (start) | Meaning | What to do |
|---|---|---|
| `the map area lies outside the supported states` | The area is in no region freemapper has data sources for; `freemapper adapters list` shows them. | Choose another area. |
| `the map area lies on both sides of a country border` | Maps across this border are not supported yet. | Draw the area inside one country. |
| `another freemapper run is using this folder (since …` | A second freemapper (a terminal, an AI assistant or the area page) works in this project folder. The file `.freemapper-run.lock` in the folder shows it. | Wait until the other run is done, or stop it. A run that was killed leaves the file behind; after a minute without a sign of life it is replaced automatically. |
| `map area plus buffer is … more than 4000 m per side` | The area is too large. | Draw it smaller or split it into several maps, or raise the limit (see "Large areas" below). |
| `the orthophoto of this map area would need about … MiB to decode` | The area is below the side limit, but its orthophoto (0.2 m per pixel) is larger than the decoding cap. The run stops before the download. | Raise the cap with `FREEMAPPER_MAX_IMAGE_MIB`, or reduce the area. |
| `the terrain model MDT-2m (DGT) needs a login to download` | A map in Portugal lacks terrain tiles in the tile folder. The message names each tile with its link, and the folder; the same list is in `terrain-tiles.md` in the project folder. | Download the tiles after logging in, put them into the named folder and run freemapper again ([Portugal](#portugal)). |
| `no area found for …` | The place was not found, or its grounds are several parts in OSM. | Spell it differently, draw the area in the browser, or pick a part with `--osm <id> --part <n>`. |
| `… is an area of … separate parts (…)` | The OSM object is several separate areas. The brackets give their sizes, largest first. | Pick one with `--part <n>` (1 is the largest), or with `part` over MCP. Or save the outline as GeoJSON and use `--geojson`. |
| `… has … parts; there is no part …` | The number given to `--part` is larger than the number of parts. | Pick a smaller number. |
| `… not found. Nominatim lists only tagged OSM objects …` | Nominatim does not know the OSM object. Often it is an outer way of a multipolygon relation without tags of its own. | Use the relation (`--osm relation/…`), or save the outline as GeoJSON and use `--geojson`. |
| `--part picks a part of an OSM area and needs --osm` | `--part` only works with `--osm`. | Look up the OSM id and give `--osm <id> --part <n>`. |
| `MultiPolygon with … parts` | The chosen grounds consist of several parts. | Draw one connected area in the browser. |
| `warning: no ALKIS buildings found in the map area` | There are no buildings in the area, e.g. in a forest. | Nothing, if that is right. Otherwise fetch again later. |
| `warning: the aerial photo model is unavailable (…)` or `warning: the aerial photo model is not in the cache (… is missing)` | The model could not be downloaded, is damaged or is missing from the cache. The map is made without the [vegetation from the orthophoto](#vegetation-from-the-orthophoto). | Run `run` or `fetch` online again. |
| `warning: there is no orthophoto for this map area; the map has no vegetation from the orthophoto` | There is no orthophoto for the area. | Nothing. |
| `warning: the stored OSM data lack the residential land` | The setting was turned on after the last fetch. | Run `run` or `fetch` again. |
| `warning: the existing map does not list templates/candidates-photo.omap` | The map was kept; the layer lies beside it. | Load it in OOM with *Templates > Open template…*, or write the map anew with `--force`. |
| `warning: the map is written, but its preview is missing: …` | The map was written, but `<name>-preview.webp` could not be written, for example because the disk is full or a folder of that name is in the way. The OCAD files and PDFs are still written. | Make room or remove what is in the way, then run again with "Replace the existing map" (`--force`). |
| `the map area reaches beyond the state border` | Part of the area lies in the neighbouring state. The orthophoto and height models come from the state holding the centre, ALKIS and OSM from both states. | The templates stay empty where that state's orthophoto and height models end. Draw that part by hand. |
| `warning: part of the map area lies outside the supported states` | Part of the area lies outside every supported state: abroad or at sea (every German state is supported). The sea includes the Baltic off Schleswig-Holstein and Mecklenburg-Vorpommern and the Schleswig-Holstein Wadden Sea, for example between Föhr and Dagebüll. The boundaries of these two states leave that water out. There are no state data there, the orthophoto can be white, and ALKIS gives no buildings or land use. freemapper reports this when it fetches, not in the size estimate. A strip of up to 50 m beyond the border does not trigger the warning. | Draw that part by hand or move the area. |
| `warning: … has no heights for … % of the map area (sea, abroad or a gap in the data) …` | The terrain model of the country holds no values there. At sea and beyond the border that is normal; elsewhere a survey is missing. | At the coast nothing. Elsewhere draw contours and landforms by hand there, or move the area. |
| `warning: this region has no terrain model yet; the map has no hillshade, slope, relief or nDSM template, no contours and no terrain candidates …` | The region has no height data (none today). The map is made of the orthophoto, the cadastre and OpenStreetMap; the sheet names no contour interval. A forest map stops at the fetch with `error: a forest map needs a terrain model, and this region has none yet`. | Nothing; make a sprint or schoolyard map. |
| `warning: no building file for tile 726_5434 on the server; the map may lack buildings there` | Bavaria: the server has no building file for a 2 km square inside the state. For squares without buildings it keeps an empty file; when the file is missing altogether, it was probably moved. The map is made without the buildings of that square. freemapper asks for the file again at every fetch with a network connection. | Fetch again later. If the warning stays, please report it as an issue. |
| `warning: could not check whether <address> is still current (…); using the cached file, and the other cached files of this server without asking` | Bavaria: the server did not answer when freemapper asked whether a cached file is still the current one. The map is made with the files in the cache. The warning comes at most once per kind of data. | Nothing. Fetch again later for the newest state. |
| `download of … failed` or `invalid ALKIS data` | A server was unreachable or sent nonsense. | Try again later. Data fetched before is kept. |
| Area selection: "access blocked" / 403 from OpenStreetMap, or the base map stays grey | The base map comes from `tile.openstreetmap.org`. Its tile policy asks for an identifiable application (`User-Agent`) or a valid `Referer`; the browser sends no `Referer` here. Up to 0.9.1 the browser loaded the tiles itself and got 403. Since 0.9.2 the local server fetches the tiles with `User-Agent: freemapper/<version> (+https://github.com/HenryJobst/freemapper)` and passes them to the browser. | Update freemapper. The computer needs internet access. If the server answers 502, the reason is in the response (for example HTTP 403 or no connection). The state aerial images are not affected. |
| `… refused the request (HTTP 400)` | A service refuses the request. | Try again. If it persists, report a bug. |
| `…: freemapper does not send requests to this address: the adapter of … does not name the host …` | For a state freemapper asks only the servers its adapter names. A service moved to another server, redirected there or pointed there in its answer. The message starts with the refused address and ends with the command that allows the host. | If you trust the server (it plainly belongs to the agency of the state): run the command from the message, `freemapper adapters allow-host <adapter> <host>`, repeat the run and report the move (chapter 17). See "When a service moves" in chapter 13. If the address itself changed, you can correct it without a release ("Correcting an address yourself", chapter 13). For an adapter of your own, add the host to `[net] hosts` of its manifest. |
| `…: freemapper does not send requests to this address: …` with another reason | freemapper never connects to an address of this computer or of the local network, follows at most three redirects in a row and no redirect to `http`. | Nothing to allow. For a built-in state, report a bug. |
| `… ignored the byte range` | The server (height models of Hamburg or Hesse) sends the whole archive instead of the tile; freemapper stops rather than download over 1 GB. | Try again later, otherwise report a bug. |
| `download of … is larger than … MB; stopped` | A server (the OSM extract, the Downloadportal of Schleswig-Holstein, the full ALKIS or the Potsdam tree cadastre) sends far more than the file can be; freemapper stops and removes the partial download. For the trees it stands in the brackets of `warning: potsdam tree cadastre unavailable`. | Try again later, otherwise report a bug. |
| `… not found on the server` with the address of an archive `Gitternetz_…_ASCII_XYZ.zip` or `…_2_bw.zip` | Bremen: the archive of a height model is no longer at its address. Its name carries the year of the laser scan; the agency has probably published a newer scan. Baden-Württemberg: the 2 km archive of a block with a tile inside the state is not at its address; the LGL has probably renamed it or is replacing it. | Report a bug (chapter 17). With `--offline` freemapper goes on with the tiles it has fetched already. |
| `no tile of the … covers the map area` | Hamburg: the statewide archive has no tile for the area; it was probably renamed. Saarland: none of the district archives has a tile for the area; the LVGL probably replaced them with a newer survey. Baden-Württemberg: none of the 2 km archives has a tile for the area; the LGL probably renamed the tiles in them. Bremen: the archive of the city has no tile for the area. Hesse: the Downloadcenter may have changed. Schleswig-Holstein and Mecklenburg-Vorpommern: the Downloadportal may have changed. North Rhine-Westphalia: the tile list of Geobasis NRW names no tile for the area. Rhineland-Palatinate: after the colon follows the reason for each tile, for example `not on the server (404)`, `not in LVermGeo RP's tile list` or `no flight year in LVermGeo RP's tile list (Laserbefliegung)`. | Report a bug. |
| `warning: … an archive could not be read (…); it was passed over …` / `…; its directory kept from an earlier run is used …` | Saarland: one of the six district archives of the height model could not be read; the address in brackets names it. In the first case the tiles of your area were in other archives, and the map is complete. In the second case freemapper used the list of tiles it kept from an earlier run of yours; the tiles in the cache fit that list, but a tile the LVGL replaced since would not be noticed. | Nothing, if it happens once. If it stays, the LVGL renamed the archive: report it (chapter 17). |
| `warning: the … has no tile(s) … inside Hamburg` | Single tiles are missing from the archive. | The templates stay empty there. |
| `warning: the … has no tile(s) … inside Hesse` | Single tiles are missing from the municipality's Downloadcenter archive. | The templates stay empty there. |
| `warning: the Downloadcenter has no file for "…"` | The Downloadcenter has no file for the place (e.g. an unincorporated area). The tiles it names after `;` (if any) stayed empty because no other municipality's file holds them. | Tiles taken from neighbouring municipalities need no action; the named tiles stay empty. |
| `warning: the metadata list has no readable Bildflugdatum for tile …` | The HVBG metadata list has no flight date for these tiles. | Only the date in the project record is missing. |
| `warning: the new HVBG metadata list … could not be read …` | The newly published list could not be read; the older kept list is used. | Update freemapper if it persists. |
| `warning: the … has no tile(s) … inside Schleswig-Holstein` | Single tiles are missing from the Downloadportal. | The templates stay empty there. |
| `the Downloadportal lists at most … tiles per request` | (Schleswig-Holstein, Mecklenburg-Vorpommern) The area needs more tiles than the Downloadportal lists per request. | Choose a smaller area. |
| `the Downloadportal answered with an error page` | The Downloadportal (Schleswig-Holstein) sends an error page instead of the tile. | Try again later; freemapper retries the tile once itself. |
| `warning: DGM1 tile … is not in the INSPIRE ATOM directory` / `… does not read (…); used its XYZ from the Downloadportal` | The GeoTIFF of the terrain tile is missing in the INSPIRE ATOM directory or does not read (error page, another grid, server error); freemapper took the same tile as XYZ from the Downloadportal. If that fails too, the error names both reasons. | Nothing; the heights are the same. |
| `the Downloadportal's tile list … could not be read` | (Schleswig-Holstein, Mecklenburg-Vorpommern) The tile list could not be read; the one from an earlier run is used. | Nothing, as long as the data is the same. |
| `warning: the surface model (bDOM …) is older than the orthophoto (…)` | The bDOM is at least a year older than the orthophoto (in Schleswig-Holstein from the 2025 half on). | Check new buildings in the nDSM by hand if needed. |
| `warning: surface model (LVermGeo SH bDOM) unavailable` | The bDOM could not be fetched; an error there is only a warning. With `…; kept the surface model fetched on …` the surface model of an earlier fetch of the same area is kept and the nDSM still comes from it (also for the HVBG DOM1). | With `no nDSM template` the nDSM template is missing; try again later. |
| `downloading bDOM tile … (105 MB, … of …)` | Progress message: freemapper downloads a whole tile, which takes about 90 s. | Wait. |
| `geodaten.schleswig-holstein.de answered with a redirect (HTTP …) to …` | The Downloadportal forwards to another address. freemapper does not follow it, because it checks this server against its own certificates only. | Report a bug. |
| `… certificate …` (server `geodaten.schleswig-holstein.de`) | The certificate check for the Downloadportal failed, for example because its certificate authority changed. | Update freemapper, otherwise report a bug. |
| `warning: the … has no tile(s) … inside Mecklenburg-Vorpommern` | Single tiles are missing from the state survey's Downloadportal (only inside the state). | The templates stay empty there. |
| `… cells inside the Mecklenburg-Vorpommern tiles have no height` | Single cells inside the state tiles have no value in the height model. | The templates stay empty there. |
| `… no date for the centre tile …` | The Downloadportal names no date for the tile at the centre of the map area (border map, centre beyond the state tiles). | Only the date in the project record is missing. |
| `no TIFF in the WCS answer: …` | The WCS service of the Mecklenburg-Vorpommern or Lower Saxony height models sent an error message instead of the image; its text follows. In Lower Saxony this can be an HTML page "MapServer Message". freemapper tries three times before it gives up. | Try again later, report a bug if it persists. |
| `the WCS answered with an error: …` / `not a JPEG (…): …` | The WCS service of the Mecklenburg-Vorpommern orthophoto sent an error message or something other than a JPEG instead of the image; the cleaned start of the answer follows. | Try again later, report a bug if it persists. |
| `…; the stored model keeps its recorded date` | Offline: the tile list could not be read; the stored height model is used and keeps the date of its record. | Fetch once online. |
| `no … stored for this map area` | Offline (Mecklenburg-Vorpommern, Lower Saxony): no stored height model covers the whole area. The message names the file freemapper looked for. | Fetch once online. |
| `warning: … unavailable (…); no nDSM template` (LAiV M-V, LGLN and LVermGeo RP DOM1) | The DOM1 could not be fetched; an error there is only a warning. | The nDSM template is missing; try again later. |
| `warning: the … has no tile(s) … inside North Rhine-Westphalia` | Single tiles of the area are missing (only inside the state): either the Geobasis NRW tile list does not name them, or it names them and the server has no file (HTTP 404). A 404 is noted, so later runs do not ask again until the list has a new release. | The templates stay empty there. |
| `… tile …: … cells of the map area have no height` | Single cells of a tile the state delivered have no height value (North Rhine-Westphalia, Rhineland-Palatinate, Bavaria, Schleswig-Holstein, Hesse, Hamburg, Thuringia). At a state border that is the rule: the tile ends there. | The templates stay empty there. |
| `warning: the heights of this map area come from two surveys of the TLBG: 2014-2019 for …, 2020-2025 for the other tiles; …` | Thuringia: the newer survey does not hold every tile of the map, so the named tiles come from the older one. Up to eleven years lie between the flights. | Check contours, banks and the nDSM at the edges of the named tiles in the terrain. |
| `warning: the orthophoto has no image for … % of the map area; it is white there` | Austria, Finland, Estonia: the service has no tile for a part of the map area, mostly beyond the border. | Nothing; map that part from the other templates. |
| `warning: … buildings are in the reference system …, not 3006 (SWEREF 99 TM), and are left out of the map` (also `… areas of the land cover …`) | Sweden: the file of Lantmäteriet names another reference system than freemapper reads. | Report it at <https://github.com/HenryJobst/freemapper/issues>; the map lacks these objects until then. |
| `the tile list gives no date for the …` / `the … tile … has no date: LVermGeo RP's tile list (Laserbefliegung) …` / `the tile list names no … tile … at the centre of the map area, so there is no date` / `the … tile … at the centre of the map area is missing, so there is no date` | The Geobasis NRW tile list or the LVermGeo RP flight index has no date, or no tile, for the tile at the centre of the map area, or that tile is missing. | Only the date in the project entry is missing. |
| `… rows of the … tile list have no usable tile name; skipped` / `… have no readable date` | Single rows of the Geobasis NRW tile list or of the GeoSN tile index (Saxony) could not be read. | North Rhine-Westphalia: nothing; the other rows apply. Saxony: the tile of such a row counts as missing. |
| `the tile list of the … could not be read (…); used the one kept from an earlier run` | The Geobasis NRW tile list could not be read; the one from an earlier run is used. | Nothing, as long as the data is the same. |
| `the server's tile list of the … dates from …, older than the kept one` | The server returns an older tile list than the stored one (a mirror behind the origin); freemapper keeps the newer. | Nothing. |
| `warning: no North Rhine-Westphalia district extract within 100 m of the area; reading the nearest, …` | The area lies more than 100 m from all five Regierungsbezirke, for example just beyond the state border. freemapper reads the nearest extract. | Nothing; features beyond it do not come from OSM. |
| `download of … is not a complete OSM extract: …` | An OSM extract (for example a Regierungsbezirk one) is incomplete or damaged. freemapper discards it. | Try again; the extract is fetched anew. |
| `warning: the cached OSM extract … is damaged (…); freemapper removed it` | An OSM extract in the cache is cut off, for example because an older version let two runs write the same file. freemapper removes it. | Nothing: an online run downloads the extract anew. With `--offline` run once with internet. |
| `the orthophoto was flown on …, with the trees bare` / `…, with the trees in leaf; their crowns hide what lies below them` | Lower Saxony: a progress message with the flight date of the orthophoto. From May to October the trees count as in leaf, otherwise as bare. | With a leaf-on orthophoto, check paths, fences and small features under the crowns in the terrain. |
| `warning: the surface model (LGLN DOM1) is from …, the orthophoto from …` | The DOM1 is more than 24 months older than the orthophoto, in Lower Saxony usually 5 to 9 years. New buildings and young trees can be missing from the nDSM, and demolished buildings can still be in it. | Compare the nDSM with the orthophoto and check differences in the terrain. |
| `warning: orthophoto (LGLN WMS): no flight date, …` / `warning: orthophoto (LGLN WMS): the STAC …; kept the stored orthophoto and its flight date …` | The LGLN STAC search lists no orthophoto at the centre of the map area (`the STAC lists no image …`), or it failed (`the STAC search failed (…)`, with the reason in brackets). A stored orthophoto is kept with its flight date; otherwise freemapper fetches the orthophoto without a date. Without a flight date there is no comparison with the DOM1. | Fetch again later. If it persists, report a bug. |
| `warning: terrain model (LGLN DGM1): no date …` / `warning: surface model (LGLN DOM1): no date …` | The STAC search lists no height model at the centre of the map area, or it failed (the reason follows in brackets, for example `not a STAC search answer: …`). The model itself was fetched. | Nothing; only the date in the project entry is missing. Without a DOM1 date there is no comparison with the orthophoto. |
| `the terrain model (LGLN DGM1) has no height in the map area` / `the surface model (LGLN DOM1) has no height …` | The LGLN WCS service returned only cells without a height for the whole area. freemapper writes no file. For the DGM1 the fetch stops; for the DOM1 the nDSM template is missing. | Try again later. If the area lies in Lower Saxony and it persists, report a bug. |
| `warning: the … has no tile(s) … inside the map area` | Single tiles of the area are missing. Either the `Laserbefliegung` flight index does not name them (reported only for tiles whose centre lies in the state), or it gives no flight year and the Metalink file names no file, or the server answers 404. freemapper notes a 404 and asks again only after 30 days. | The templates stay empty there. |
| `warning: … tile …: this 1 km square has no heights in the map` | Rhineland-Palatinate: the flight index gives this tile no flight year, or no flight days that read and agree, so the file name is not known. If the message ends with `and its Metalink names no file for it either`, the Metalink file does not know the tile either. | The templates stay empty there. If it persists, report a bug. |
| `the LVermGeo RP tile list could not be read (…); used the one kept from an earlier run` | The flight index could not be fetched; freemapper uses the one from an earlier run for the same area. | Nothing, as long as the data is the same. |
| `… features of the tile list have no usable tile key; skipped` | Single entries of the flight index could not be read. | Nothing; the other entries apply. |
| `the LVermGeo RP Metalink of the … could not be read (…); used the one kept from an earlier run` / `…, so the tiles its tile list gives no flight year for stay without heights` | The Metalink file could not be fetched. With the first message freemapper uses the kept one; with the second the tiles without a flight year stay empty. | Fetch again later. |
| `… not a tile list (Laserbefliegung): …` / `… not a GeoTIFF: …` / `… not a Metalink: …` / `the tile list holds … of the … tiles it matched` | An LVermGeo RP server sent something other than the flight index, the tile or the Metalink file, usually an HTML error page; the cleaned start of the answer follows. The last message means the index arrived incomplete. | Try again later, report a bug if it persists. |
| `orthophoto unchanged (date of creation …)` | Rhineland-Palatinate: freemapper keeps the stored orthophoto, because the map service gives the same date of creation (or none just now, and the image is less than 30 days old). That date counts as the flight date. | Nothing. |
| `downloading Berlin ALKIS structures, tree cadastre, street survey and point layers` | Progress message: freemapper fetches the Berlin layers, about 12 MB per km² in the city centre (9.8 MB at Viktoriapark). | Wait. |
| `warning: Berlin … unavailable (…); keeping the stored layer` / `…; layer skipped` | A Geoportal Berlin layer (e.g. `bauwerke-linien` or `sb-moebel`) could not be fetched. A layer that holds several object types, as `sb-moebel` holds the benches, bollards and hydrants, is missing as a whole when one of them fails. With `keeping the stored layer` the stored layer, which still covers the area, stays. With `layer skipped` its candidates are missing. The fetch goes on. | Fetch again later. |
| ``no Berlin ALKIS structures stored; run `freemapper fetch` online …`` | Offline: no structures, trees or canopies are stored for the Berlin area. | Fetch once online. |
| `removing the stored Berlin layers: the map area is no longer near Berlin` | The area is no longer near Berlin. freemapper deletes the stored Berlin layers. | Nothing. |
| `warning: freemapper.toml: ignored the Berlin layer entry` / `… the NAS layer entry` / `… the tree layer entry` | The project file records a Berlin layer, a full ALKIS layer or a tree cadastre under a name freemapper does not know, or under a name that would point to another folder (`../`, `/`, `\`, a drive letter, control characters). The file was edited by hand or comes from someone else. freemapper ignores the entry, deletes no file for it and leaves it out when it saves the project file. | Nothing. If you did not edit the file yourself, check where the project came from. |
| `warning: Berlin … unavailable (data/berlin leads out of the project folder)` | The folder `data/berlin` in the project is a link to a place outside the project folder. freemapper writes and deletes no Berlin layer there, so the Berlin candidates are missing. | Replace the link with a normal folder and fetch again. |
| `…: a link leads out of the project folder, so freemapper writes nothing there` | The named folder (`data`, `templates` or `ocad`) or the folder of the named file is a link to a place outside the project folder. This happens with project folders from someone else. freemapper stops before it writes anything there. If only a single file in the project is a link, freemapper replaces it with a normal file and goes on. | Replace the link with a normal folder and run the command again. |
| `…: a link or outside the project folder, so freemapper does not copy it` | A file freemapper would copy is a link or lies outside the project folder. As a warning (`…; the OCAD map gets no background from it`), it concerns a template image or its world file: the OCAD map lacks that background, the rest is written. As an error, it concerns the map file before its backup `.omap.bak` or `.ocd.bak`. | Replace the link with the real file and run the command again. |
| `downloading the full ALKIS structures (NAS)` | Progress message: in Brandenburg, Bremen, Hesse, Mecklenburg-Vorpommern, Lower Saxony and North Rhine-Westphalia freemapper fetches the full ALKIS, about 1 MB per km². Then each layer gives its count, e.g. `780 ALKIS NAS sonstiges-bauwerk features` at Park Sanssouci. | Wait. |
| `warning: ALKIS NAS … unavailable (…); keeping the stored layer` / `…; layer skipped` | A full ALKIS layer (e.g. `sonstiges-bauwerk`) could not be fetched. The brackets give the reason, e.g. `LGB ALKIS (NAS) answered adv:AX_… with an exception report: …`. With `keeping the stored layer` the stored layer, which still covers the area, stays. With `layer skipped` its candidates are missing. The fetch goes on. | Fetch again later. |
| `… returned … of … features; choose a smaller area` | Stands in the brackets of the warning above. The area holds more objects than the service sends in one answer, even after freemapper split it into quarters four levels deep. | Draw the area smaller or split it into several maps. |
| `skipped … ALKIS NAS … features: …` | Single objects of a full ALKIS layer have a geometry freemapper cannot read, e.g. `unsupported GML element Clothoid` or `no geometry`. freemapper names them and leaves them out. | Nothing. If many are missing, report a bug. |
| ``no full ALKIS structures stored; run `freemapper fetch` online …`` | Offline: no full ALKIS layers are stored for the area. | Fetch once online. |
| `removing the stored full ALKIS layers: the map area is no longer in a state with a NAS service` | The area no longer lies in Brandenburg, Bremen, Hesse, Mecklenburg-Vorpommern, Lower Saxony or North Rhine-Westphalia. freemapper deletes the stored full ALKIS layers. | Nothing. |
| `warning: full ALKIS layers skipped (data/alkis-nas leads out of the project folder)` | The folder `data/alkis-nas` in the project is a link to a place outside the project folder. freemapper writes and deletes no layer there, so the full ALKIS candidates are missing. The same reason can stand in the brackets of `warning: ALKIS NAS … unavailable`. | Replace the link with a normal folder and fetch again. |
| `downloading the objects of the ATKIS Basis-DLM` | Progress message: in Bavaria, Hesse, Mecklenburg-Vorpommern, Rhineland-Palatinate, Saxony-Anhalt and Schleswig-Holstein freemapper fetches objects of the landscape model. After it a line per layer, `… ATKIS Basis-DLM dlm-… features`, gives their number. The messages of the rows above come here with "ATKIS Basis-DLM" in place of "ALKIS NAS"; they mean the same. | Wait. |
| `downloading the city tree cadastres` | Progress message: freemapper fetches the tree cadastre of the city (Potsdam, Frankfurt (Oder), Hamburg, Lübeck, Kiel, Norderstedt, Leipzig, Köln, Dortmund, Frankfurt am Main). Then `… potsdam trees` gives their number, e.g. `1964 potsdam trees` at Park Sanssouci. | Wait. |
| `warning: potsdam tree cadastre unavailable (…); keeping the stored one` / `…; trees skipped` | The tree cadastre of the named city (Potsdam here) could not be fetched. If it has several datasets, one of them failing is enough. With `keeping the stored one` the stored trees, which still cover the area, stay. With `trees skipped` the tree candidates are missing. With `data/trees leads out of the project folder` in the brackets, that folder is a link to a place outside the project. | Fetch again later. Replace a linked folder with a normal one first. |
| `skipped … potsdam trees: …` | Single trees could not be read, e.g. `no point`. freemapper names them and leaves them out. | Nothing. |
| ``no city tree cadastre stored; run `freemapper fetch` online …`` | Offline: no trees of a city cadastre are stored for the area. | Fetch once online. |
| `removing the stored tree cadastres: the map area is no longer in a city with one` | The area is no longer in a city whose tree cadastre freemapper reads. freemapper deletes the stored trees. | Nothing. |
| `warning: the K5 map template is unavailable (…); skipped` | The K5 could not be fetched. The template is missing, the fetch goes on. | Fetch again later. |
| `k5 is not made yet; run freemapper fetch or run …` | The assistant or the preview asks for the K5 template, but there is none: the area is not in Berlin, it was not fetched yet, or the fetch failed. | In Berlin, run `fetch` or `run`. |
| `warning: the map area now lies in another state's data` | The area now lies with another provider. | Nothing; freemapper fetches everything again. |
| `offline and not cached` / `no OSM extract cached` | Data is missing for `--offline`. | Fetch once with internet. |
| `no tiles fetched yet` / `the map area needs tiles … that were not fetched` | Nothing was fetched yet, or the area changed. | Run `run` or `fetch`. |
| `map already exists (it may contain your work)` | A map exists already. | Use `--force` only if it should be replaced. |
| `The map lacks the ALKIS canopies and carports (522) that are now map objects` | The map dates from before the ALKIS canopies. freemapper kept the map, and the canopies are not in it. | Write it again with `run --force`. The old map stays as `.omap.bak`. Or copy the canopies over by hand. |
| `warning: … changed upstream` | The provider published new data. | Nothing; the templates are current now. |
| `warning: freemapper skips the … for lack of disk space` | The disk has no room for this part (the surface model, the update of the OSM extract, the Berlin layers with structures, trees, street survey and registers, the Berlin K5, the full ALKIS structures, the tree cadastres, or the objects of the landscape model) once 1 GB stays free. freemapper leaves it out. A stored surface model of the same area stays, and so do the older OSM extract and the stored Berlin, full ALKIS and tree layers. The message says how much the part needs and how much is free. | Free some space and run `freemapper fetch` again. |
| `freemapper keeps the surface model fetched on … for the nDSM template` / `freemapper keeps the cached surface model of tile(s) … for the nDSM template` | Follows the message above: the surface model of an earlier fetch (or the named tiles in the cache) still covers the area, and the nDSM template keeps coming from it. | Nothing. |
| `not enough disk space for the …` | There is no room for the map data, the terrain model or the orthophoto. Without them there is no map, so freemapper stops before it downloads anything. | Free some space, or put the cache on another drive with `--cache-dir`, then start again. |
| `the disk is full, so freemapper could not write …` | The disk filled up while freemapper wrote a file, for example because another program used space at the same time. freemapper deletes the half-written file, so nothing broken stays in the cache. | Free some space and try again. |
| `warning: the disk is full, so freemapper uses the cached OSM extract from …` | The new OSM extract no longer fitted on the disk. freemapper uses the older one. | Free some space and fetch again later. |
| `warning: cannot read the free disk space of …` | The system does not report the free space, as with some network drives. freemapper downloads without the check. | Nothing. If the disk fills up, freemapper reports `the disk is full`. |
| `freemapper … is available (you have …). Update with: freemapper update` | The daily check found a newer release (chapter 3, "Updating"). The line comes after the command's output, also after an error. | Run `freemapper update` when it suits you, or switch the check off with `freemapper update --mode off`. |
| `This freemapper was built from source.` | `freemapper update` in a build you made yourself with cargo. | Update with `git pull` and `cargo build --release --locked`. |
| `the input is not a terminal, so freemapper cannot ask before installing` | `freemapper update` ran in a script or another place where it cannot ask. | Run `freemapper update --yes`. |
| `cannot write to the program folder …` | freemapper may not write to its own folder and does not ask for administrator rights. | Unpack the new release there by hand, or move freemapper to a folder you can write to. |
| `the release could not be verified (…); nothing was installed` | The signature of the release does not match the key built into freemapper. The old program stays. | Try again later. If it persists, report a bug and download the archive by hand. |
| `warning: the newest freemapper release could not be verified (…); nothing was installed` | The daily check after a command found a release whose signature does not match. The line comes after the command's output and at most once a day; the exit code stays the same. | Nothing to do now. Install nothing by other means; if it persists, report a bug. |
| `the newest release cannot install itself (it has no update manifest); download it from …` | The newest release has no `freemapper-update.json`, so `freemapper update` cannot install it. The daily check says nothing in this case. | Download the archive from the linked release page and unpack it as in chapter 3. |
| `release … does not exist or cannot install itself (it has no update manifest)` | `freemapper update --version` names a release that does not exist or has no `freemapper-update.json`. | Check the version on the linked page of all releases. |
| `freemapper … cannot be installed by the self-update of …` | The new release needs a newer starting version than yours. `update --check` exits with 10 here too. | Install the version named in the message by hand from the linked release page, as in chapter 3. |
| `the release has no program for this system (…)` | The release has no program file for your system. | Report a bug. |
| `another update or rollback is running in the program folder` | A second `freemapper update` works in the same folder. | Wait for it to finish and try again. |
| `there is no previous version to go back to` | `--rollback` finds no `freemapper.previous`, because no update ran yet or the file was deleted. | Nothing to undo. Install an older version with `freemapper update --version <x.y.z>` if needed. |
| `the update failed: …` | Another error during the update, for example a download that broke off. The old program stays. | Try again later. |
| `warning: freemapper … was not installed: …` | In mode `install` the install after the command failed. The command itself ran and keeps its exit code. | Try `freemapper update` by hand; the reason follows the colon. |
| `no source of the permit notes could be read (…)` | `freemapper permits` got data neither from VG250 nor from the BfN nor from OSM. With `--offline` there are no stored data yet, or they belong to another map area. | Run it again without `--offline` and with network. Without an OSM extract, run `freemapper fetch` first. |
| `warning: … could not be read, so the permit notes leave it out: …` / `warning: the permit notes leave out …: …` | A federal service could not be reached, or no OSM extract was in the cache. The file is written all the same and names the missing source. | Run `freemapper permits` again later. For OSM, run `freemapper fetch` first. |
| `warning: the permit notes could not be written: …` | With `run --permits` the notes failed. The map is written and the run counts as a success. | Read the reason after the colon and run `freemapper permits` on its own later. |

### Large areas

Two environment variables raise the limits for large areas, such as an ultra-long orienteering course. Both are
read at the start of each command; they are not saved in `freemapper.toml`.

| Variable | Default | Meaning |
|---|---|---|
| `FREEMAPPER_MAX_AREA_SIDE_M` | `4000` | The longest side of map area plus buffer, in metres, measured on the grid of the map (its UTM zone). A positive number; anything else is ignored. The area page shows the value in force. |
| `FREEMAPPER_MAX_IMAGE_MIB` | `4096` | The memory in MiB that decoding one large image (the orthophoto) may take. `0` switches the cap off. A run checks the size before the download and stops at once when the area needs more. |

The area counts squared: at 0.2 m per pixel an area of 7 km × 7 km has about 1.2 billion pixels, the orthophoto alone
needs about 3.5 GB, and the whole derive step several times that. Raise the side only as far as the memory of your
computer allows, and raise both variables together. Example (macOS and Linux):
`FREEMAPPER_MAX_AREA_SIDE_M=6000 FREEMAPPER_MAX_IMAGE_MIB=8192 freemapper run <dir>`; in PowerShell set
`$env:FREEMAPPER_MAX_AREA_SIDE_M = "6000"` first. The download grows with the area too.

## 16. Attribution

The geodata is under open licences, but they require attribution. freemapper writes it into the
peripheral information, the map notes and `ATTRIBUTION.txt`, for example:

- `© OpenStreetMap contributors, ODbL`
- `Orthophoto <flight date>, Republic of Estonia Land and Spatial Development Board` (Estonia; likewise for
  the elevation data and the topographic database)
- `© GeoBasis-DE/LGB <year>, dl-de/by-2-0, Daten geändert` (Brandenburg; in Berlin with
  `© Geoportal Berlin, dl-de/zero-2-0` added)
- `© Geoportal Berlin / ALKIS Berlin, dl-de/zero-2-0, Daten geändert` (Berlin, with ALKIS data); also
  `Geoportal Berlin / Karte 1:5000 von Berlin (K5), dl-de/zero-2-0` when the K5 was fetched, and
  `Geoportal Berlin / Baumbestand Berlin, dl-de/zero-2-0` when trees came from the cadastre; further
  `Geoportal Berlin / Straßenbefahrung 2014, dl-de/zero-2-0, Daten geändert` when street survey objects were
  fetched, `Geoportal Berlin / Öffentliche Beleuchtung, Zierbrunnen, Trinkwasserbrunnen, dl-de/zero-2-0`
  naming only the registers that gave objects in the map or the candidates (on a sprint map e.g.
  `Geoportal Berlin / Zierbrunnen, dl-de/zero-2-0`), and
  `Geoportal Berlin / Gebäudehöhen (Umweltatlas), dl-de/zero-2-0` when building heights were fetched
- `Landeshauptstadt Potsdam / Bäume der Stadtkarte, dl-de/zero-2-0` (Potsdam, when its trees are among the
  candidates or in a tree group drawn as an area). The full ALKIS of Brandenburg needs no line of its own: the
  LGB line covers it.
- `Quelle: GeoSN, dl-de/by-2-0, Daten geändert` (Saxony)
- `© GeoBasis-DE / LVermGeo ST <year>, dl-de/by-2-0, Daten geändert` (Saxony-Anhalt)
- `Freie und Hansestadt Hamburg, Landesbetrieb Geoinformation und Vermessung (LGV) <year>, dl-de/by-2-0, Daten geändert` (Hamburg)
- `Geobasisdaten © Hessische Verwaltung für Bodenmanagement und Geoinformation (HVBG) <year>, dl-de/zero-2-0, verändert` (Hesse)
- `© GeoBasis-DE/LVermGeo SH/CC BY 4.0 (Quelle verändert)` and the licence link https://creativecommons.org/licenses/by/4.0/ (Schleswig-Holstein)
- `©GeoBasis-DE/MV/CC BY 4.0 (Quelle verändert)` and the licence link https://creativecommons.org/licenses/by/4.0/ (Mecklenburg-Vorpommern)
- `Geobasisdaten © Geobasis NRW (Bezirksregierung Köln) <year>, dl-de/zero-2-0` (North Rhine-Westphalia; the licence requires neither attribution nor a change note, freemapper names the source anyway)
- `© GeoBasis-DE/LGLN <year>, Daten geändert, CC BY 4.0` and the licence link https://creativecommons.org/licenses/by/4.0/ (Lower Saxony; `<year>` is the download year)
- `©GeoBasis-DE / LVermGeoRP<year>, dl-de/by-2-0, www.lvermgeo.rlp.de [Daten bearbeitet]` and the licence note `Lizenz dl-de/by-2-0 (Datenlizenz Deutschland – Namensnennung – Version 2.0): https://www.govdata.de/dl-de/by-2-0` (Rhineland-Palatinate; `<year>` is the download year, and the licence note goes only into the map notes and `ATTRIBUTION.txt`)
- `© GeoBasis DE/LVGL-SL (<year>), dl-de/by-2-0, Daten geändert` and the same licence note as for Rhineland-Palatinate (Saarland; `<year>` is the download year, and the licence note goes only into `ATTRIBUTION.txt` and the map notes)
- `Datenquelle: LGL, www.lgl-bw.de, dl-de/by-2-0 (Daten geändert, <year>)` and the same licence note as for Rhineland-Palatinate (Baden-Württemberg; `<year>` is the download year, and the licence note goes only into `ATTRIBUTION.txt` and the map notes)
- `© GeoBasis-DE / Landesamt GeoInformation Bremen (<year>), CC BY 4.0, Daten geändert` and the same licence link as for Lower Saxony (Bremen; `<year>` is the download year)
- `Geobasisdaten: Bayerische Vermessungsverwaltung – www.geodaten.bayern.de (Daten verändert), Lizenz: CC BY 4.0` and the same licence link as for Lower Saxony (Bavaria; the agency names no year)
- `Geobasisdaten: © GDI-Th, CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/), verändert` (Thuringia)
- The credit lines of the other countries are in their sections in chapter 13.
- `Vegetation estimated from the orthophoto with a model of IGN (FLAIR, Etalab 2.0)` (with [vegetation from the orthophoto](#vegetation-from-the-orthophoto), in `ATTRIBUTION.txt` and on the sheet of a training map that shows the areas, there in the language of the map margin; the model is under the Licence Ouverte 2.0)
- `Created with freemapper – https://github.com/HenryJobst/freemapper`

Keep these lines on printed and published maps.

The permit notes name their sources in `permits.md` themselves (chapter 12). `ATTRIBUTION.txt` does not list
the BfN and the BKG, because nothing of theirs goes onto the map.

## 17. Help and bug reports

Please report questions, bugs and wishes as an
[issue on GitHub](https://github.com/HenryJobst/freemapper/issues). It helps to include:

- the message;
- the place (name or coordinates);
- the project's `freemapper.toml`.
