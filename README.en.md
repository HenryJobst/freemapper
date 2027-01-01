<p align="center"><img src="docs/banner/banner.en.svg" alt="freemapper – Orienteering maps from open geodata"></p>

[Website](https://freemapper.de/en/) · [Deutsche Version](README.md) · [User manual](docs/manual/en.md) · [Glossary](docs/glossary.md) · [Changes](CHANGELOG.en.md) · [Examples](examples/README.en.md)


<!-- badges:start -->
[![Version](https://img.shields.io/github/v/release/HenryJobst/freemapper?label=version)](https://github.com/HenryJobst/freemapper/releases/latest) [![Downloads](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/HenryJobst/freemapper/badges/downloads.en.json)](https://github.com/HenryJobst/freemapper/releases/latest) [![Commits](https://img.shields.io/github/commit-activity/t/HenryJobst/freemapper?label=Commits)](https://github.com/HenryJobst/freemapper/commits/main) [![CI](https://img.shields.io/github/actions/workflow/status/HenryJobst/freemapper/ci.yml?branch=main&label=CI)](https://github.com/HenryJobst/freemapper/actions/workflows/ci.yml)

[![Tests](https://img.shields.io/badge/Tests-6100%2B-blue)](docs/tests.json) [![Rust LoC](https://img.shields.io/badge/Rust_LoC-305k%2B-blue)](crates) [![Test budget](https://img.shields.io/badge/Test_budget-20_min-blue)](docs/tests.json) [![Line coverage](https://img.shields.io/badge/Coverage-96.3%25-brightgreen)](docs/coverage.json) [![Hygiene](https://img.shields.io/badge/Hygiene-20-brightgreen)](scripts/check.sh)

[![MSRV](https://img.shields.io/badge/MSRV-1.91-blue)](Cargo.toml) [![ADRs](https://img.shields.io/badge/ADRs-330%2B-blue)](docs/adr/README.md) [![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-blue)](LICENSE)
<!-- badges:end -->

<!-- claude-cost:start -->
[![AI effort (Claude API): $5,747](https://img.shields.io/badge/AI%20effort%20%28Claude%20API%29-%245%2C747-8A2BE2)](docs/ai-cost/history.csv)
<!-- claude-cost:end -->

[![Sponsor](https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/HenryJobst)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-freemapper-FF5E5B?logo=kofi&logoColor=white)](https://ko-fi.com/freemapper)

<p align="center"><a href="examples/berlin-viktoriapark/preview.webp"><img src="examples/berlin-viktoriapark/preview-medium.webp" alt="Training map of Viktoriapark, Berlin-Kreuzberg, made by freemapper" width="760"></a><br><sub>Viktoriapark, Berlin-Kreuzberg (sprint 1:4000), made by freemapper from open data. The image is the training map, ready to print and run on; click for the full size, or take the <a href="examples/berlin-viktoriapark/berlin-viktoriapark-training.pdf">PDF</a> to print. The <a href="examples/berlin-viktoriapark/berlin-viktoriapark-candidates.pdf">check print</a> shows every candidate true to position; more under <a href="examples/README.en.md">examples</a>.</sub></p>

<p align="center"><b>The layers of the same map</b>: the base map itself, the seven candidate layers and the templates behind the map. A click shows a layer at full size, like the map above.</p>

<p align="center"><b>Base map</b></p>

<table align="center">
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/map.webp"><img src="examples/berlin-viktoriapark/layers/map-thumb.webp" width="151" height="151" alt="Base map (without candidates)" loading="lazy"></a><br><sub>Base map</sub></td></tr>
</table>

<p align="center"><b>Candidate layers</b></p>

<table align="center">
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-terrain.webp"><img src="examples/berlin-viktoriapark/layers/candidates-terrain-thumb.webp" width="151" height="151" alt="Terrain" loading="lazy"></a><br><sub>Terrain</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-water.webp"><img src="examples/berlin-viktoriapark/layers/candidates-water-thumb.webp" width="151" height="151" alt="Water (empty here)" loading="lazy"></a><br><sub>Water (empty here)</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-vegetation.webp"><img src="examples/berlin-viktoriapark/layers/candidates-vegetation-thumb.webp" width="151" height="151" alt="Vegetation" loading="lazy"></a><br><sub>Vegetation</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-paths.webp"><img src="examples/berlin-viktoriapark/layers/candidates-paths-thumb.webp" width="151" height="151" alt="Paths" loading="lazy"></a><br><sub>Paths</sub></td></tr>
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-barriers.webp"><img src="examples/berlin-viktoriapark/layers/candidates-barriers-thumb.webp" width="151" height="151" alt="Barriers" loading="lazy"></a><br><sub>Barriers</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-features.webp"><img src="examples/berlin-viktoriapark/layers/candidates-features-thumb.webp" width="151" height="151" alt="Features" loading="lazy"></a><br><sub>Features</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-out-of-bounds.webp"><img src="examples/berlin-viktoriapark/layers/candidates-out-of-bounds-thumb.webp" width="151" height="151" alt="Out of bounds" loading="lazy"></a><br><sub>Out of bounds</sub></td></tr>
</table>

<p align="center"><b>Templates behind the map</b></p>

<table align="center">
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/orthophoto.webp"><img src="examples/berlin-viktoriapark/layers/orthophoto-thumb.webp" width="151" height="151" alt="Orthophoto" loading="lazy"></a><br><sub>Orthophoto</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/hillshade.webp"><img src="examples/berlin-viktoriapark/layers/hillshade-thumb.webp" width="151" height="151" alt="Hillshade" loading="lazy"></a><br><sub>Hillshade</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/slope.webp"><img src="examples/berlin-viktoriapark/layers/slope-thumb.webp" width="151" height="151" alt="Slope" loading="lazy"></a><br><sub>Slope</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/relief.webp"><img src="examples/berlin-viktoriapark/layers/relief-thumb.webp" width="151" height="151" alt="Local relief" loading="lazy"></a><br><sub>Local relief</sub></td></tr>
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/ndsm.webp"><img src="examples/berlin-viktoriapark/layers/ndsm-thumb.webp" width="151" height="151" alt="nDSM" loading="lazy"></a><br><sub>nDSM</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/k5.webp"><img src="examples/berlin-viktoriapark/layers/k5-thumb.webp" width="151" height="151" alt="K5 (Berlin)" loading="lazy"></a><br><sub>K5 (Berlin)</sub></td></tr>
</table>

freemapper turns official geodata (terrain model, nDSM, orthophoto, ALKIS cadastre) and OpenStreetMap
into a **starter project for OpenOrienteering Mapper (OOM) and, on request, for OCAD**: a
georeferenced map with the reliable map objects already symbolized, plus templates for everything
the mapper has to judge. Drawing and field checking stay in OOM or OCAD.

- **Output:**
  - always an OOM map (`.omap`);
  - with `--ocad`, also an OCAD map (`.ocd`, OCAD 12 and newer), see
    [Starting point for OCAD](#starting-point-for-ocad);
  - with `--pdf`, the print-ready map as a PDF, with `--pdf-candidates` the check print with every candidate, and with
    `--training` the training map, printed and run on as it is (OOM map and PDF), see [Map as PDF](#map-as-pdf).
- A single program for Linux, macOS and Windows, no GIS installation needed.
- Use it from the command line, through a page in the browser or the desktop app, where you choose the map
  area and create the map with all options (see [Choosing the area in the browser](#choosing-the-area-in-the-browser)
  and [Choosing the area in the desktop app](#choosing-the-area-in-the-desktop-app)), or through AI agents
  (MCP server).
- Regions: all 16 German states and further countries, see [Supported countries](#supported-countries).
  The data sources per state are under [Regions](#regions).
- Map kinds: schoolyard maps 1:1000, sprint maps 1:500 to 1:8000 (usual 1:3000, 1:4000, 1:5000; 1:5000 is not in the
  norm, and freemapper-print warns there) and forest maps 1:5000 to 1:25 000 (usual 1:7500, 1:10 000, 1:15 000).
- Examples: one finished project per state with the OOM map, the OCAD starting point and the PDF, see
  [Examples](#examples).

## Supported countries

| Country | Status | Area |
|---|---|---|
| Austria\* | usable | Maps for all of Austria with open data from the BEV, orthophoto from basemap.at and permit notes. [Manual](docs/manual/en.md#austria), [Examples](examples/README.en.md#austria) |
| Belgium\* | usable | Schoolyard, sprint and forest maps for all of Belgium with terrain, orthophoto and buildings from Digitaal Vlaanderen (Flanders) and UrbIS (Brussels), no key. Wallonia: orthophoto and buildings of the SPW; you download the terrain yourself. Paths and land use from OpenStreetMap. Point clouds only in Flanders and only on request; permit notes per region (municipalities, protected areas, heritage). [Manual](docs/manual/en.md#belgium), [Examples](examples/README.en.md#belgium) |
| Czechia | usable | Maps for all of Czechia with data from the ČÚZK and permit notes. [Manual](docs/manual/en.md#czechia), [Examples](examples/README.en.md#czechia) |
| Denmark\* | usable | Schoolyard, sprint and forest maps with terrain model, surface model and orthophoto from Datafordeler. Needs a free API key (`FREEMAPPER_DK_TOKEN`). Buildings and land use from GeoDanmark, paths from OpenStreetMap, permit notes on Natura 2000 areas and ancient monuments, no point clouds yet. [Manual](docs/manual/en.md#denmark), [Examples](examples/README.en.md#denmark) |
| Emilia-Romagna\* | usable | Schoolyard, sprint and forest maps with LiDAR terrain (0.5 m, else 5 m), orthophoto of the open flights of the region, no key. Buildings, paths and land use from OpenStreetMap. No nDSM, point clouds or permit notes yet. [Manual](docs/manual/en.md#emilia-romagna), [Examples](examples/README.en.md#italy) |
| Estonia\* | usable | Schoolyard, sprint and forest maps with terrain and surface model (1 m) and orthophoto (10 or 20 cm) from the Land and Spatial Development Board, in UTM 35N, no key. Buildings and land use from the topographic database ETAK, paths from OpenStreetMap, vegetation from laser point clouds. With permit notes (protected areas, monuments, municipalities). [Manual](docs/manual/en.md#estonia), [examples](examples/README.en.md#estonia) |
| Finland\* | usable | Schoolyard, sprint and forest maps with terrain model (2 m) and orthophoto (25 cm) from the Maanmittauslaitos, in UTM 35N. Needs a free API key (`FREEMAPPER_FI_TOKEN`). Buildings and land use from the topographic database, vegetation from laser point clouds, paths from OpenStreetMap, permit notes from Syke and the Museovirasto. [Manual](docs/manual/en.md#finland), [Examples](examples/README.en.md#finland) |
| France | usable | Schoolyard, sprint and forest maps for metropolitan France and Corsica with open data from the IGN, point clouds for the vegetation and permit notes. [Manual](docs/manual/en.md#france), [Examples](examples/README.en.md#france) |
| Germany | usable | all 16 states ([table](#regions)) |
| Great Britain\* | usable | Schoolyard, sprint and forest maps for England, Wales and Scotland from OpenStreetMap and LiDAR, with permit notes. No orthophoto. [Manual](docs/manual/en.md#great-britain), [Examples](examples/README.en.md#england) |
| Netherlands\* | usable | Schoolyard, sprint and forest maps for the European Netherlands with open data from PDOK (no key). Laser point clouds of the AHN for the vegetation and permit notes (Natura 2000, monuments, municipalities). [Manual](docs/manual/en.md#netherlands), [Examples](examples/README.en.md#netherlands) |
| Northern Ireland\* | usable | Schoolyard, sprint and forest maps with terrain from LiDAR where it was flown, otherwise from a coarse 50 m model. No orthophoto, permit notes available. [Manual](docs/manual/en.md#northern-ireland), [Examples](examples/README.en.md#northern-ireland) |
| Norway\* | usable | Schoolyard, sprint and forest maps with terrain and surface model from Kartverket (0.25 m, no key). Buildings, paths and land use from OpenStreetMap. No orthophoto, permit notes for protected areas, counties and municipalities, no point clouds yet. [Manual](docs/manual/en.md#norway), [Examples](examples/README.en.md#norway) |
| Poland | usable | Sprint and forest maps for all of Poland with data from GUGiK (cadastre EGiB) and permit notes. [Manual](docs/manual/en.md#poland), [Examples](examples/README.en.md#poland) |
| Portugal\* | usable | Schoolyard, sprint and forest maps for the mainland. You download the terrain model yourself after a free registration. No permit notes yet. [Manual](docs/manual/en.md#portugal), [Examples](examples/README.en.md#portugal) |
| Spain\* | usable | Schoolyard, sprint and forest maps for mainland Spain, the Balearic and the Canary Islands with data from the IGN. The 2 m terrain is an optional manual download, otherwise a 5 m model applies. No permit notes yet. [Manual](docs/manual/en.md#spain), [Examples](examples/README.en.md#spain) |
| Sweden\* | usable | Data from Lantmäteriet (free Geotorget account needed), paths from OpenStreetMap, permit notes on protected areas and monuments. [Manual](docs/manual/en.md#sweden), [Examples](examples/README.en.md#sweden) |
| Switzerland | usable | Maps for all of Switzerland and Liechtenstein with open data from swisstopo (no key) and permit notes. Program texts also in French and Italian. [Manual](docs/manual/en.md#switzerland), [Examples](examples/README.en.md#switzerland) |
| Trentino\* | usable | Schoolyard, sprint and forest maps with the terrain and surface model (LiDAR 2014) and the orthophoto (2015) of the Autonomous Province of Trento, no key. Buildings, paths and land use from OpenStreetMap. Vegetation from laser point clouds; no permit notes yet. [Manual](docs/manual/en.md#trentino) |


\* Limitations:

- Austria: monuments only as a general hint, without their position.
- Belgium: an area may cross regional borders (Flanders, Brussels, Wallonia), then without an nDSM; in Wallonia the first map stops until you have put the terrain (GeoTIFF of the SPW) into the folder; the first map downloads the OpenStreetMap extract of the country (0.7 GB).
- Denmark: no map runs without an API key of Datafordeler; the first map downloads the OpenStreetMap extract of the country (500 MB).
- Trentino: terrain of 2014 and orthophoto of 2015, so newer buildings and clearings are missing there; the first map downloads about 64 MB of height models per km². South Tyrol is not supported yet.
- Emilia-Romagna: terrain only at 5 m on about a third of the area; no open orthophoto everywhere.
- Estonia: outside built-up areas the first map downloads an orthophoto sheet of 5 km (170 to 350 MB).
- Finland: no map runs without an API key of the National Land Survey; the first map downloads the OpenStreetMap extract of the country (780 MB).
- Great Britain: no aerial imagery, buildings only from OpenStreetMap; where LiDAR is missing, only coarse 50 m terrain.
- Netherlands: the first map downloads the OpenStreetMap extract of the country (1.35 GB), and the point clouds take minutes per km².
- Northern Ireland: no aerial imagery, buildings only from OpenStreetMap; away from the LiDAR areas only coarse 50 m terrain.
- Norway: no orthophoto (Norge i bilder needs a GeoID account); the first map downloads the OpenStreetMap extract of the country (1.4 GB).
- Portugal: you download the terrain model yourself after logging in; no surface model, no permit notes.
- Spain: the 5 m terrain is the fallback. Optional 2 m MDT02 and MDS02 files, which you download yourself, replace it where they lie. No permit notes.
- Sweden: a free Geotorget account is needed; the nDSM comes from the laser points.

More countries are planned; the list and progress are in [issue 227](https://github.com/HenryJobst/freemapper/issues/227).

## The freemapper suite

freemapper is the first step of a tool chain for orienteering maps. The last two steps are projects of their own and
still under development:

1. freemapper makes the starting point of the map.
2. You go on drawing the map in OOM or OCAD, on the computer or in the terrain. For OOM, the app
   [freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) takes it to an Android tablet and back; the OCAD
   file is edited on mobile devices with the OCAD App.
3. [freemapper-courseplan](https://github.com/HenryJobst/freemapper-courseplan) sets the courses in an
   editor in the browser and checks them against the competition rules.
4. [freemapper-print](https://github.com/HenryJobst/freemapper-print) prints the map sheets, one sheet per
   course, with the course overprint and control descriptions.

Code that several of these programs need lives in a shared library:
[freemapper-core](https://github.com/HenryJobst/freemapper-core). It is a set of small Rust crates, for
example `freemapper-fs` for file access that never leaves the project. The programs move to these crates
step by step, each pinned to a fixed version, instead of copying the code.

## Status

The current version is [v0.42.0](https://github.com/HenryJobst/freemapper/releases/tag/v0.42.0) of
31 December 2026 (see the [changes](CHANGELOG.en.md) for what is new).

freemapper is still under development.

- **Maps:** schoolyard, sprint and forest maps. [Supported countries](#supported-countries) says which are usable
  and which are a preview, [Regions](#regions) which data each German state has.
- **Output:** a map for OpenOrienteering Mapper, on request a PDF, a training map, an OCAD starting point and
  [permit notes](docs/manual/en.md#12-permit-notes) (not legal advice).
- **Languages:** German, English, Polish and 18 more that are drafted by machine; corrections are welcome
  ([manual](docs/manual/en.md), chapter 15).
- **Next:** more countries. The German states are done.
- **Contributing:** a country the author does not add can come in as a contribution
  ([guide](docs/adapters/en.md)).

## User manual

The [user manual](docs/manual/en.md) goes step by step from an area to a finished map, with no command-line
experience needed. The chapters people use most:

- [Installation](docs/manual/en.md#3-installation)
- [With an AI assistant](docs/manual/en.md#4-route-a-with-an-ai-assistant) or
  [without one](docs/manual/en.md#5-route-b-without-an-assistant)
- [Choosing the map area](docs/manual/en.md#6-choosing-the-map-area): in the browser or in the desktop app
- [What to check in the terrain](docs/manual/en.md#9-what-to-check-in-the-terrain)
- [Messages and what to do](docs/manual/en.md#15-messages-and-what-to-do)

## Examples

The repository holds a finished sprint map project for every supported state, with the OOM map, the OCAD
file, the training map and the check print. Two of them here. The pictures show the training map; clicking one
shows it in full size, the link below it opens it as a PDF, and the check print is next to it:

| State | Area | Preview |
|---|---|---|
| Berlin | [Viktoriapark, Kreuzberg](https://github.com/HenryJobst/freemapper/tree/main/examples/berlin-viktoriapark/) | <a href="examples/berlin-viktoriapark/preview.webp"><img src="examples/berlin-viktoriapark/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="examples/berlin-viktoriapark/berlin-viktoriapark-training.pdf">PDF</a> · <a href="examples/berlin-viktoriapark/berlin-viktoriapark-candidates.pdf">check print</a> · <a href="examples/berlin-viktoriapark/layers.en.md">layers</a> |
| Rhineland-Palatinate | [Reichsburg and Cochem old town](https://github.com/HenryJobst/freemapper/tree/main/examples/rheinland-pfalz-cochem/) | <a href="examples/rheinland-pfalz-cochem/preview.webp"><img src="examples/rheinland-pfalz-cochem/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="examples/rheinland-pfalz-cochem/rheinland-pfalz-cochem-training.pdf">PDF</a> · <a href="examples/rheinland-pfalz-cochem/rheinland-pfalz-cochem-candidates.pdf">check print</a> · <a href="examples/rheinland-pfalz-cochem/layers.en.md">layers</a> |

All examples with previews, how the areas were chosen and how many objects each map has are in the
[examples overview](https://github.com/HenryJobst/freemapper/blob/main/examples/README.en.md), ordered by country. Those from Germany, a sprint map and a forest map for every
state, are on the page [Examples from Germany](https://github.com/HenryJobst/freemapper/blob/main/examples/germany.en.md). The same area in the three content profiles
`safe`, `balanced` and `full` is on the [comparison page](https://github.com/HenryJobst/freemapper/blob/main/examples/compare.en.md).

## Choosing the area in the browser

The easiest way is to draw the map area in the browser:

```sh
freemapper select my-schoolyard --kind schoolyard
```

[![Area selection in the browser](docs/manual/images/area-selector-thumb.webp)](docs/manual/images/area-selector.jpg)

On the page you search a place or draw a rectangle or polygon. The background is OpenStreetMap or the
orthophoto of the state. The page shows the size with buffer and the estimated download. A paper frame from A6
to A2 shows how much ground a sheet covers at the chosen scale; the next run writes kept frames to a hidden
template map next to the map, and a newly written map lists it ([user manual, chapter 6](docs/manual/en.md#paper-frames)).

"Save" creates the
project. Below it, "Create map" makes the map with the options OCAD, PDF, check print, training map, scale bar, source
lines and "cache only", shows the progress, can be cancelled and opens the folder at the end. No terminal is
needed for that. The page runs on this computer only (127.0.0.1). More in the
[user manual, chapter 6](docs/manual/en.md#create-the-map-in-the-browser).

## Into the terrain with an Android tablet

`freemapper share my-school` shows a QR code with which an Android tablet in the same network fetches the project. After the
work with OpenOrienteering Mapper the changed files come back the same way, and no work is lost on either side. The app
[freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) does this; without it the browser of
the tablet is enough ([manual, chapter 14](docs/manual/en.md#going-on-with-an-android-tablet)). This is only for going on in OOM; the generated OCAD
file is edited on mobile devices with the OCAD App instead.

## Choosing the area in the desktop app

```sh
freemapper gui my-schoolyard
```

[![Area selection in the desktop app](docs/manual/images/desktop-app-en-thumb.webp)](docs/manual/images/desktop-app-en.jpg)

The desktop app does what the page does, without a browser and without a local web server. The map is on the
left, the panel with the settings on the right.

1. **Choose the area:** search a place or draw a rectangle or polygon. The background is OpenStreetMap or an
   aerial photo. The panel shows the size with buffer, the data tiles and the estimated download.
2. **Save:** in a folder without a project the app asks for map kind, scale and title and creates it.
3. **Adjust:** paper frames, contour interval, terrain thresholds and what goes onto the map. The map preview also
   shows settings that are not saved yet.
4. **Create the map:** with the same options as on the page, with progress, log and cancel. It ends with the list
   of files and *Open folder*.

The desktop app is part of the usual builds; `cargo build --no-default-features` leaves it out. So far it has been
tried in real use only on macOS with Apple Silicon
([issue 453](https://github.com/HenryJobst/freemapper/issues/453)). More in the
[user manual, chapter 6](docs/manual/en.md#the-desktop-app-instead-of-the-browser).

## Installation

freemapper is a single program without an installer. You do not need to build it yourself:

1. Download the archive for your system from the
   [release page](https://github.com/HenryJobst/freemapper/releases/latest):
   - Windows: `freemapper-…-windows-x86_64.zip`
   - macOS with Apple chip (M1 and newer): `freemapper-…-macos-arm64.tar.gz`
   - macOS with Intel processor: `freemapper-…-macos-x86_64.tar.gz`
   - Linux: `freemapper-…-linux-x86_64.tar.gz` (ARM computers: `linux-arm64`)

   The `.gz` files and `freemapper-update.json` on that page are for `freemapper update`.
2. Unpack the archive (double-click). The folder contains `freemapper` or `freemapper.exe`.
3. On the first start the system warns because the program is not signed:
   - **Windows:** "Windows protected your PC" → *More info* → *Run anyway*.
   - **macOS:** "cannot be opened because the developer cannot be verified" → *System Settings ›
     Privacy & Security* → *Open Anyway*; or in Terminal in the unpacked folder
     `xattr -d com.apple.quarantine freemapper`.
   - **Linux:** no warning; if needed `chmod +x freemapper`.
4. Check in a terminal (Windows: PowerShell) in the unpacked folder: `./freemapper --version`
   (Windows: `.\freemapper.exe --version`). On Windows and macOS a double click opens the area page in the browser; all other
   commands you type in a terminal (Windows: PowerShell; in Explorer type `powershell` into the address bar).

`freemapper update` asks, then downloads the newest release and puts it in place of the program, at
the same path. It checks the release's signature first, and the old program stays for
`freemapper update --rollback`. After `find`, `init`, `select`, `gui`, `fetch`, `run` and `permits` freemapper looks at most once a
day for a newer release and reports it in one line; `freemapper update --mode off` switches that off. Versions 0.11.0 and
older cannot update themselves yet; replace them once by hand as above. Details are in the
[user manual](docs/manual/en.md#updating).

It is more convenient with an AI assistant (see [With an AI agent](#with-an-ai-agent-mcp)): register
freemapper once with its full path, and the assistant does the rest. An assistant that can run commands
(Claude Code, Codex) also does the download and the registration with [`AGENTS.md`](AGENTS.md).

## Build it yourself (for developers)

```sh
cargo build --release --locked
./target/release/freemapper --version
```

A tag `v<version>` (matching the version in `Cargo.toml`) builds the archives for all systems and
the GitHub release through `.github/workflows/release.yml`, together with the bare executables as `.gz` and the
update manifest signed with the release key. Started by hand with `dry_run`, the workflow builds and signs the
current branch and keeps the result as a workflow artifact without publishing anything.

Development: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
Git hooks: `lefthook install`.

Shared code of the suite comes step by step from
[freemapper-core](https://github.com/HenryJobst/freemapper-core). `Cargo.toml` pins it to a release tag
through git, so the first build fetches it from GitHub. To change it alongside freemapper, check
freemapper-core out next to freemapper and use it during development through a local `[patch]`, which comes
out again before the merge. The freemapper-core README and
[ADR 0067](https://github.com/HenryJobst/freemapper/blob/main/docs/adr/0067-shared-crates-from-freemapper-core.md) have the details.

## Usage

```sh
freemapper init clara-zetkin-schule --geojson tests/fixtures/clara-zetkin-schule.geojson --kind schoolyard \
  --title "Clara-Zetkin-Schule Strausberg"
freemapper run clara-zetkin-schule
```

Instead of a GeoJSON file, give the OSM object (`--osm way/992423119`, with `--part <n>` for an area of
several separate parts) or the name
(`--place "Clara-Zetkin-Schule Strausberg"`; the best match with an area is used, searched with
OpenStreetMap's Nominatim).

Or choose the area on the map, [in the browser](#choosing-the-area-in-the-browser) or
[in the desktop app](#choosing-the-area-in-the-desktop-app).

`run` performs three steps that are also available on their own:

- `freemapper fetch <dir>` – downloads, for map area plus buffer, the orthophoto, terrain model and nDSM
  of the responsible state, the ALKIS buildings and land use, and Geofabrik's OSM extract of the state
  (the first time about 20 to 500 MB in Germany, up to 1.4 GB in other countries, afterwards only when it is more than 7 days old) into the cache. Only
  what was republished is downloaded again; `--offline` uses data fetched before. Where each state's
  data comes from is listed under [Regions](#regions).
- `freemapper derive <dir>` – computes orthophoto, hillshade, slope, local relief and nDSM (height above
  ground: hedges, walls, trees, playground equipment) templates from them, and contour lines (schoolyard
  1 m, sprint 2 m; every fifth an index contour), small knolls, depressions, earth banks and cliffs as
  candidates; in Brandenburg, Berlin, North Rhine-Westphalia,
  Rhineland-Palatinate, Saarland, Bavaria, Sweden, Switzerland, France, the Netherlands and Finland also the vegetation
  from laser point clouds (in Flanders only on request).
  On request a model estimates the vegetation from the orthophoto on sprint maps (`--photo-vegetation`, [manual](docs/manual/en.md#vegetation-from-the-orthophoto)); the areas are candidates to check.
- `freemapper export <dir>` – writes the OOM map with the buildings as finished map objects (symbol 521,
  with provenance: ALKIS object id and data currency). Buildings up to the buffer around the map area
  are included; underground parts, structures such as chimneys and very small buildings are left out,
  and outlines are slightly simplified. `--force` replaces an existing map and keeps the old one as
  `.omap.bak`; `run` leaves an existing map untouched without `--force`.

Result in the project folder:

- `freemapper.toml` – map area, map kind, scale, declination date, tiles used with their data currency
- `clara-zetkin-schule.omap` – georeferenced OOM map (EPSG:25833, 1:1000, IOF school symbol set 2019)
- `clara-zetkin-schule-preview.webp` – an image of the map objects, written with the map; the area page
  shows it
- `templates/orthophoto.jpg`, `hillshade.png`, `slope.png`, `relief.png`, `ndsm.png` – templates behind
  the map, each with a world file (`.jgw`/`.pgw`); hillshade, slope, local relief and nDSM can be
  switched on in OOM. nDSM colours: yellow 0.3–1 m, orange 1–2.5 m, light green 2.5–8 m, dark green above 8 m
- `templates/candidates-<layer>.omap` – eight template maps (terrain, water, vegetation, laser-vegetation, paths, barriers,
  features, out-of-bounds), hidden when the map opens, each with the outline of the map area and the
  candidates of its kind to check and copy: hydrants, benches, tables, lamps, poles, playground equipment,
  trees, hedges, walls, fences, cliffs, sports pitches (rules in `assets/rules/osm-candidates.toml`),
  contours, and out-of-bounds areas (520) from the ALKIS land use: on the schoolyard map everything but
  the school's own parcel, on the sprint map private land (residential, commercial, mixed-use and
  railway land)
- `templates/paper-frame.omap` – only with kept paper frames: the frames as a hidden template map, one
  closed line per sheet
- magnetic north lines over the map content, as map objects in the map part "default part"
- peripheral information below the map content (map part "peripheral information"): the title
  (`--title`, else the folder name), scale and contour interval, a bar scale, the attribution of the
  data sources and the freemapper credit line
- `data/osm-candidates.geojson` – the OSM features of the map area the candidates come from
- `data/contours.geojson` – the contour lines from `derive`
- `data/landforms.geojson`, `data/vegetation.geojson` – landforms and, when chosen, vegetation from
  `derive`
- `data/alkis-land-use.geojson` – the fetched ALKIS land use per parcel part
- `data/alkis-buildings.geojson` – the fetched ALKIS buildings (for `--offline` and later reconciliation)
- `ATTRIBUTION.txt` – attribution of the data sources

The cache lives in the system cache folder (macOS `~/Library/Caches/freemapper`, Linux
`~/.cache/freemapper`, Windows `%LOCALAPPDATA%\freemapper`) and is shared by all projects;
`--cache-dir` picks another folder.

Map kinds: `schoolyard` (schoolyard map, 1:1000), `sprint` (sprint map, ISSprOM 2019, 1:4000, free from 1:500 to 1:8000) and `forest`
(forest map, ISOM 2017-2, 1:15 000, free from 1:5000 to 1:25 000). An unusual scale needs `--accept-unusual-scale`. The [manual](docs/manual/en.md#forest-maps) says what a
forest map draws.

The [MTBO preview](docs/manual/en.md#mtbo-maps) adds `--sport mtbo` for all three map kinds.

The sprint map also contains, as finished map objects:

- the walkable area (990), one area in the lower brown of 501.5 under the whole sheet. It fills every gap
  that nothing else shows.
- parks, green spaces and grassland from the ALKIS land use as open land (401), woods and copses as forest
  (405). Cemeteries, other farmland and OSM parks are candidates.
- paved areas (501.5) from the ALKIS land use: carriageways with sidewalks and parking lanes
  (`Straßenverkehr`) and squares, car parks, market squares and pedestrian zones (`Platz`). Verges
  (green strips, tree rows) are not drawn. Candidates only: ALKIS `Weg` (sidewalks and lanes in town,
  unpaved tracks in the woods), other squares (e.g. fairgrounds) and street parcels on which OSM knows
  an unpaved street (sand roads). Check street areas under tree canopies against the orthophoto.
- unpaved ways from OSM that state their surface (`surface=dirt`, `gravel`, `compacted` …): tracks
  505.2, footpaths and paths 505.1, narrow (`width` below 1.5 m) or faint paths 506. Candidates (505.1)
  are ways without `surface` or with an unusual one, passages through buildings, covered ways and
  pedestrian areas; unpaved streets are candidates 505.2. Paved ways (asphalt, paving stones,
  concrete …) become 501.6 to 501.9 with a black border, like gravel paths; where a paved area lies,
  the way is left out. freemapper leaves out sidewalks, which the ALKIS areas and the orthophoto show. All lines end at the buffer around the map
  area.

Example Strausberg Vorstadt:

```sh
freemapper init vorstadt --geojson tests/fixtures/strausberg-vorstadt-sprint.geojson --kind sprint \
  --title "Strausberg Vorstadt"
freemapper run vorstadt
```

## Regions

| State | Data | nDSM template | Notes |
|---|---|---|---|
| Brandenburg | LGB, also the full ALKIS; city trees of Potsdam and Frankfurt (Oder) | laser nDSM, 0.2 m | walls, fences, hedges and bridges from the full ALKIS and the trees of Potsdam and Frankfurt (Oder) |
| Berlin | LGB, ALKIS, tree cadastre, K5, street survey and registers from Geoportal Berlin | from the image-based surface model, 0.2 m | squares only as candidates; canopies as map objects; stairs, walls, fences, hedges, trees and other street furniture as candidates; the 1:5000 map (K5) as a template |
| Saxony | GeoSN | DOM1 − DGM1, 1 m | squares only as candidates; street areas include verges; trees from the tree cadastre of Leipzig |
| Saxony-Anhalt | LVermGeo | DOM1 − DGM1, 1 m | map in UTM zone 32 (EPSG:25832); squares only as candidates; cliffs, springs, dams and other single objects as candidates from the landscape model (ATKIS Basis-DLM) |
| Hamburg | LGV | bDOM − DGM1, 1 m (2022) | map in UTM zone 32 (EPSG:25832); height models older than the orthophoto (2026); street trees with their crown diameter; railings, fences, walls, curbs and stairs from the Feinkartierung |
| Hesse | HVBG (also the full ALKIS and the landscape model) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); orthophoto flown in summer; squares only as candidates; surveyed stairs from the ALKIS; single objects from the landscape model as candidates; trees from the tree cadastre of Frankfurt am Main |
| Schleswig-Holstein | LVermGeo SH | bDOM − DGM1, 1 m (image-based) | map in UTM zone 32 (EPSG:25832); orthophoto leaf-off or leaf-on depending on the area; surface model in whole tiles (105 MB per km²); earth walls, watercourses and tracks as candidates; trees from Lübeck, Kiel and Norderstedt |
| Mecklenburg-Vorpommern | LAiV M-V (also the full ALKIS and the landscape model) | DOM1 − DGM1, 1 m | orthophoto as a colour palette (256 colours); height models only inside the state tiles; stairs, walls and bridges from the full ALKIS |
| North Rhine-Westphalia | Geobasis NRW (also the full ALKIS) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); OSM from the extracts of the Regierungsbezirke; walls, stairs, bridges and single trees from the ALKIS; trees from the tree cadastres of Köln and Dortmund |
| Lower Saxony | LGLN (also the full ALKIS) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); surface model often years older than the orthophoto; bridges, fountains and walls from the full ALKIS |
| Rhineland-Palatinate | LVermGeo RP (also the landscape model) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); orthophoto flown in summer (its date of creation counts as the flight date), white beyond the state border; monuments, watercourses and forest paths as candidates from the landscape model |
| Saarland | LVGL | DOM1 − DGM1, 1 m (laser scan of 2025) | map in UTM zone 32 (EPSG:25832); height models as 1 km tiles out of the district archives; templates empty beyond the state border |
| Baden-Württemberg | LGL | nDOM1, 1 m (from the aerial images of a summer flight) | map in UTM zone 32 (EPSG:25832); height models as 1 km tiles out of the 2 km archives; orthophoto white beyond the state border; the cadastre has no canopies |
| Bremen | Landesamt GeoInformation Bremen, also the full ALKIS | DOM1 − DGM1, 1 m (laser scan of 2017, Bremerhaven 2015) | map in UTM zone 32 (EPSG:25832); height models eight to ten years older than the orthophoto; orthophoto white and templates empty beyond the state border; stairs, retaining walls and bridges from the ALKIS |
| Bavaria | Bayerische Vermessungsverwaltung; buildings from the LoD2 tiles, land use from the files of the Kreise | DOM20 − DGM1, reduced to 1 m (from the aerial pictures of the orthophoto flight) | map in UTM zone 32 (EPSG:25832), also east of 12° E; the cadastre has no service, so freemapper downloads files: 3 to 160 MB of buildings per 2 km tile, 2 to 13 MB of land use per Kreis, surface model about 45 MB per km²; no stairs, walls or embankments from the cadastre |
| Thuringia | TLBG (GDI-Th), CC BY 4.0; buildings and land use from the simplified ALKIS (WFS) | DOM1 and DGM1, 1 m (laser scan 2014 to 2025) | map in UTM zone 32 (EPSG:25832); height models as 1 km tiles, each from the newest survey (2020 to 2025, else 2014 to 2019); the surface model comes from the same survey as the terrain; orthophoto and templates empty beyond the state border (ADR 0299) |

In every state except Saxony and Saxony-Anhalt, the ALKIS canopies are map objects and the building passages
candidates. At a state border freemapper queries the cadastre of both states and reads both OSM extracts; the
orthophoto and terrain come from the state holding the centre of the map area. More in the
[user manual, chapter 13](docs/manual/en.md#13-regions-and-border-areas). One example project per state is in
[`examples/`](https://github.com/HenryJobst/freemapper/blob/main/examples/README.en.md).

## Map as PDF

```sh
freemapper export clara-zetkin-schule --pdf                 # or: freemapper run clara-zetkin-schule --pdf
freemapper export clara-zetkin-schule --pdf-candidates      # check print with every candidate
freemapper export clara-zetkin-schule --training            # training map, OOM map and PDF
```

`--pdf` writes `<name>.pdf`: the map ready to print (A4 or A3, CMYK) with exactly the objects of the OOM map, so
without candidates, plus the peripheral information with the data credits and the freemapper credit line. The
orthophoto is not part of it. It is drawn with the project's symbol set the way OOM draws it (dashes, symbols along
lines, colour order).

The scale bar is off by default (German orienteering maps usually have none); `--pdf-scale-bar` draws it, and the
scale number is always in the title block. `--pdf-sources` chooses the source lines: `auto` (default) shortens a long
list, `full` never does, `credit-only` prints only the freemapper line; the freemapper line is always there.

`--pdf-candidates` writes `<name>-candidates.pdf`, the check print: here **every candidate becomes a map object**:
furniture, barriers, paths without a surface tag, contours, out-of-bounds areas and ALKIS ways. Points inside
out-of-bounds candidates are left out. Everything lies where its source has it, even where symbols cover each other;
the print is for checking in the terrain. With both switches you get both files side by side.

`--training` writes the training map `<name>-training.omap` and `<name>-training.pdf` (with `--ocad` also
`ocad/<name>-training.ocd`). It takes the map and the candidates together and cleans them up so that you can print it
and run on it as it is: lines are joined, where two symbols come too close the weaker one gives way, what is too small
goes, inside olive green areas only buildings, water, contours and ways that lead through stay, and trees move off
paths. Lines of one kind that run side by side, such as two carriageways, become one, and a line too close to
something moves off by up to 0.5 mm before it is cut. Mapping and checking still happen in
the map and the candidates ([manual, chapter 10](docs/manual/en.md#the-training-map)).

What goes straight onto the map and what stays a candidate is set by `--content`: `safe` keeps buildings, the ALKIS areas (traffic, water, parks) and paths of a known surface, `balanced` (default) also puts streets with kerbs and stairs from ALKIS, the registers and the street survey, and walls, fences, hedges, water, trees, paths, railways, banks, passages, monuments, towers and above-ground pipelines also from OSM, and the contours and the areas that shall not be entered along railway tracks, onto the map, `full` puts everything there. `--content-set` sets single groups, for example `--content-set fences=candidates`; the choice is stored in `freemapper.toml` and holds in the browser and through MCP.

## Starting point for OCAD

```sh
freemapper export clara-zetkin-schule --ocad      # or: freemapper run clara-zetkin-schule --ocad
```

also writes the folder `ocad/`:

- `<name>.ocd`: the map in OCAD 12 format (expected to open in OCAD 12 and newer), with georeferencing
  (ETRS89/UTM 33), colours, the map objects and the templates as background maps.
- `<name>-candidates-<layer>.ocd`: the candidates, one OCAD map per layer, as hidden background maps.
- Orthophoto, hillshade, slope, local relief and nDSM with world files, right next to the `.ocd`.

The symbols in the `.ocd` are placeholders: right number, name and main colour, but simple graphics.
In OCAD, load the official set (*Symbol › Load Colors and Symbols From…*: ISSprOM 2019 for sprint, the
IOF school symbol set 2019 for schoolyards, ISOM 2017-2 for forest maps); it replaces the placeholders by number.
- The numbers follow OCAD's official sets, e.g. 501.001 for paved area and 505.000/505.001 for paths.
- An existing `.ocd` is only replaced with `--force` (the old one is kept as `.ocd.bak`); with `--ocad`
  an existing OOM map stays as it is unless `--force` is given.

The files have not been checked in OCAD yet. What to check is listed in
[`docs/ocad/test-checklist.md`](https://github.com/HenryJobst/freemapper/blob/main/docs/ocad/test-checklist.md), e.g. whether "Replace" when loading the
symbol set keeps the sheet symbols (991–994) and whether OCAD lists the nine candidate layers
(`<name>-candidates-<layer>.ocd`) as hidden background maps and shows them aligned when switched on (else
open them as background maps by hand). Folder names with umlauts are written in ASCII for the OCAD
files ("Straußberg" → "Straussberg").

## With an AI agent (MCP)

`freemapper mcp` is an MCP server on stdin/stdout. An AI agent can use it to make the map for someone
who would rather not use a command line: tell the agent the school, it does the rest.
[`AGENTS.md`](AGENTS.md), also in the release archive, tells the agent itself how to install and use freemapper.
Saying "Read AGENTS.md from github.com/HenryJobst/freemapper and set up freemapper" is enough.

Register it in Claude Code (with the path where you unpacked freemapper):

```sh
claude mcp add freemapper -- /path/to/freemapper mcp
```

Other MCP clients (generic configuration; `--cache-dir <folder>` is optional):

```json
{
  "mcpServers": {
    "freemapper": { "command": "/path/to/freemapper", "args": ["mcp"] }
  }
}
```

The workflow the agent follows:

1. `find_place` – searches the school by name and lists the matches; a match with an area becomes the
   map area.
2. `create_project` – creates the project folder (absolute path or `~/…`), map kind and scale optional.
3. `estimate_download` – tells how much will be downloaded (the first time mostly the OSM extract, up to 1.4 GB depending on the region).
4. `start_pipeline` – starts downloading, computing and writing in the background and returns a job id
   (with `ocad: true` also the OCAD starting point, with `pdf: true` the map PDF, with `pdf_candidates: true` the PDF with candidates, with `training: true` the training map).
5. `project_status` – polls the progress until the job has finished, has failed or was cancelled on the area page.
6. `list_layers` and `preview_layer` – show the layers and preview images (PNG) of the map and the templates.

When no search result fits or the user wants to draw the area, `open_area_selector` opens the area
selection in the browser and returns its address; after saving, continue with step 3.

`permits_for_area` writes the permit notes in the background and returns a job id; once the job is finished,
`project_status` carries the text of `permits.md`. `start_pipeline` and `open_area_selector` take
`permits: true` for them.

`check_update` tells whether a newer freemapper exists. `install_update` installs it, only with `confirm: true`
after the user agreed; the assistant then restarts the server.

Then open the `.omap` file in the project folder with OpenOrienteering Mapper.

## Support the project

freemapper is free and stays free. It is developed with AI models. I pay for ongoing subscriptions at Anthropic and ChatGPT for that. The "AI effort" badge above does not show those costs; it shows what the same usage would cost if billed per token. If you use the project and want to contribute, you can do so through [GitHub Sponsors](https://github.com/sponsors/HenryJobst), once or monthly. Without a GitHub account, you can use [Ko-fi](https://ko-fi.com/freemapper). It is voluntary; no feature depends on it.

## Licence and attribution

AGPL-3.0-or-later, see [LICENSE](LICENSE). The OpenOrienteering Mapper symbol sets keep their own licence, GPL-3.0 (see `assets/symbol-sets/README.md`). freemapper downloads the model for the vegetation from the orthophoto (FLAIR of the IGN, Licence Ouverte / Etalab 2.0) only on request. The Rust dependencies, among them `tract` for the model, are listed with their licences in [docs/sbom.cdx.json](docs/sbom.cdx.json). Generated maps carry the required attribution of the data
sources, e.g. `© GeoBasis-DE/LGB <year>, dl-de/by-2-0, Daten geändert` and
`© OpenStreetMap contributors, ODbL`. In Berlin the LGB line reads, as LGB requires,
`© GeoBasis-DE/LGB <year>, dl-de/by-2-0; © Geoportal Berlin, dl-de/zero-2-0, Daten geändert`; when
Berlin ALKIS data was fetched, `© Geoportal Berlin / ALKIS Berlin, dl-de/zero-2-0, Daten geändert` is added,
and the K5 and the tree cadastre get a line each. The Potsdam trees add `Landeshauptstadt Potsdam / Bäume der
Stadtkarte, dl-de/zero-2-0` (see the [user manual, chapter 16](docs/manual/en.md#16-attribution)).
In Saxony the line is `Quelle: GeoSN, dl-de/by-2-0, Daten geändert`.
