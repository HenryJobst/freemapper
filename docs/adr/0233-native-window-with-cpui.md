# 0233. A native window for the area and the run, built with CPUI

Date: 2026-12-03
Status: Accepted

## Context

The area selection page (`freemapper select`) and the run panel need a browser. Some people want a window of the
program itself: no local web server, no secret path, no browser tab. CPUI (0.1.3) draws a user interface on the CPU
into a window, without a web view or a GPU, and has a canvas that takes a bitmap. A spike showed that this is enough
for a slippy map: OpenStreetMap tiles, drag to move, wheel to zoom, a rectangle to choose an area.

## Decision

- **`freemapper gui <folder>`** opens one window for a saved project: the map on the left, on the right the area and
  the run panel. The command is always in the help; a build without the Cargo feature `gui` says how to build one with
  it. **The feature is on by default**, so the release builds have the window; `--no-default-features` leaves CPUI out.
- **No second engine.** The window runs `pipeline::run` through the same `JobHub` as the page and the MCP server, takes
  the folder lock (`Who::Page`) for as long as a run goes on, checks the disk before it starts, and saves the area
  with `set_map_area_with_content`, the call of the page. It refuses to save while a run goes on or another program
  holds the folder.
- **The base map reuses `TileProxy`** of the page: the same identifying `User-Agent`, at most two connections, the
  same cache, an agent that refuses addresses of this computer. Pictures are decoded with the `image` crate that the
  workspace already has.
- **The logic is kept apart from the drawing**: `gui_map` (Web Mercator, zoom, tiles, gestures, rectangle to area),
  `gui_tiles` (loading in the background behind a `TileSource`) and the `Model` of `gui` run without a window and carry
  the tests. The drawing is covered by a smoke test with `Offscreen`.
- **No new messages beyond three**: the window uses the texts of the page (`page-*`). `help-gui`, `help-gui-dir` and
  `cli-gui-not-built` are new, in all 21 languages.

## What the window does besides

- **A new project from the map.** A folder without `freemapper.toml` shows the kind, the scale and the title next to
  the map; saving the chosen area writes the project with `init_project_with_content`, the call of the page. The buffer
  of the check is the one of the chosen kind until the project exists.
- **Rectangle, polygon and place search**, with the texts of the page. A rectangle is two clicks or a drag, a polygon is
  closed by a click on its first or last corner or by "Close polygon"; Esc drops it, Backspace takes back a corner. The
  search runs in the background through `Nominatim`, which keeps to one request a second like the page and the MCP
  server. A place with an outline is the area; a point is not.
- **The outlines of the data tiles** of the chosen area are drawn on the map. The arrow keys move the map and `+` and
  `-` zoom it while it has the focus.
- **Paper frames, terrain thresholds and the content profile** of the page, in collapsible sections. The frame is
  placed and dragged on the map (`gui_map::frame_corners`, `FrameGrab`); the settings of the three sections are
  written, together with the area, by `Model::save`.
- **The revision check of `freemapper.toml`** (core ADR 0030). The model remembers the revision it last read or wrote
  and compares it under the folder lock; another one means "changed elsewhere": nothing is written, the next save is
  deliberate. This is the rule of the page, so the window cannot overwrite what a terminal or an assistant wrote.
- **The stored map preview** (`gui_preview`), with the fingerprint check of the page; **the list of what is downloaded**
  with the disk check of each part (`estimate_json`); **the notice of a newer version** from the record of the update
  check.

- **Aerial photos as background** (`gui_aerial`): the WMS services of the adapters, asked for one 256-pixel tile at a
  time in Web Mercator like the page's layer. Only `https` services with a plain host name count (`preview_origin`, the
  rule of the page's content security policy). The window asks through `HttpFetcher`, which reaches public addresses
  only and names freemapper in the `User-Agent`. A service is asked for only once it is chosen; each layer has its own
  tiles and two loading threads, as the OpenStreetMap one.
- **The live preview** (`gui_live`): `select_preview::compute`, the computation of the page, on a thread of its own;
  of several requests only the newest is computed. It runs only for a stored preview that fits the project and not
  while a run goes on.

## Not decided here

- Whether the window opens in the static musl builds of Linux (X11 and Wayland libraries are loaded at run time) and
  in the Windows and Intel Mac builds. Not tried: the first release with the window shows it.
- The switches that preset the run options (`select --pdf`) and the hand-over to an AI assistant. They stay on the
  page.

## Consequences

- CPUI needs Rust 1.89, and the MSRV gate checks with all features. **The MSRV of the workspace goes from 1.88 to
  1.89** (`Cargo.toml`, CI, the badges); the gate passes with it.
- CPUI and its dependencies are new entries in `Cargo.lock`. `cargo deny` and the SBOM have to be run for them.
- The translations of the three messages are by the author of this change and want a native reader.
- The mouse glue of the window (pointer events to gestures) is not tested automatically; the gestures behind it are.
