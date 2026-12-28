# Design: freemapper-transfer, projects to an Android tablet and back

Approved by the user on 2026-12-27.

## Intent

The user makes a base map with freemapper on the desktop (Linux, macOS, Windows), corrects it in the terrain with
OpenOrienteering Mapper (OOM) on an Android tablet and goes on in OOM on the desktop. Today every file is copied by
hand over USB or a sync tool. That is possible for technical people but not comfortable. This design makes it: scan a
code, fetch, map, send back.

## Goals

- One command on the desktop, a small app on the tablet; no cloud, no account.
- The map and all its templates arrive in the folder where OOM finds them.
- Only changed files travel back. Work is never lost, on neither side.
- If the app is given up one day, the transfer still works in the browser.

## Non-goals

Merging parallel edits; iPad; cloud; Google Play; drawing in the app; the OCAD app (its transfer projects need OCAD
Desktop on Windows); an MCP tool or a button on the area page.

## Anti-goals

- Silently replacing a map that holds someone's work.
- Needing the camera app of the tablet: on the user's tablet it did not react to a QR code.
- Typing a long address.

## What the prototype showed (2026-12-27, the user's tablet)

- OOM opens **and saves** a map that another app put into `OOMapper` through the Storage Access Framework (SAF). No
  permission for all files is needed; the user grants the folder `OOMapper` once.
- The returned map held exactly one new object; the 848 others were unchanged, and all 14 `relpath` values of the
  templates were kept. OOM rewrites the absolute `path`. The map was not opened in OOM on the desktop yet.
- One project was 104 MB there and 0.8 MB back.
- The scan with the camera app failed; the user copied the address by hand. The cause is not known.

## Approaches

- **A, folder sync with Syncthing:** no code, but set up by hand on every device; conflicts become copies.
- **B, browser only:** no app to maintain, but the ZIP lands in `Download` and is unpacked by hand each time.
- **C, a small companion app (picked by the user, 2026-12-27):** the most comfortable; costs an Android app with its
  signing key and yearly care. B stays as the fallback, served by the same command.

## Parts and where they live (decided with the user)

| Part | Place |
|---|---|
| `freemapper share <dir>` | freemapper |
| Server that may listen on a LAN address | freemapper-core, `freemapper-web` (today 127.0.0.1 only) |
| Protocol reference `docs/transfer-protocol.md` | freemapper |
| Android app, id `de.freemapper.transfer` | new public repository `HenryJobst/freemapper-transfer`, AGPL-3.0-or-later |
| Short address `freemapper.de/app` | freemapper-site |

## Desktop: `freemapper share <dir>`

- Listens on the address of the default network and a fixed preferred port, the next free one if it is taken;
  `--address <ip>` picks another address, `--no-browser` only prints. It opens a page in the desktop browser with a
  large QR code, the address to type (`192.168.178.23:8770`, say), a six-digit code and the state (fetched, returned,
  warnings). `Ctrl+C` ends it. The terminal prints the same as text, with the QR code (user, 2026-12-28). German and English.
- The QR code holds a plain web link with the token. The app reads it with its own scanner; any other scanner opens
  the page for the browser way.
- Shares `*.omap` in the project folder and the files of `templates/`; no `data/`, no backups, no `freemapper.toml`.
- Access: a random token in the path. The desktop page has a token of its own. The code can be exchanged for the
  token; after five wrong codes the exchange is locked until the command is started again. The guards for `Host` and
  `Origin` stay as on the area page.
- The first share writes a random project id to `data/transfer-id`; it goes with every fetch and return. A return with
  another id is refused. Otherwise the project changes only when something comes back.

### What happens with a return

1. **Kept first.** Every accepted return is stored unchanged in `returns/<date-time>/` of the project, before anything
   else, and only then confirmed to the tablet. freemapper never deletes this folder. So the fieldwork survives when
   OOM on the desktop has the map open and later saves its old state over it.
2. **Then applied**, under the project lock. While a `freemapper run` holds the lock, the return waits and page and
   tablet say so. If `share` ends before, it names the folder, and the next `share` names it again.

Each returned file carries the SHA-256 it had when it was fetched (its base).

| Desktop file | Result |
|---|---|
| same as the base | replaced; the old one is kept as `.bak` by the existing backup function (`.bak.1` and so on) |
| changed since | not replaced; the tablet's file is stored beside it as `<name>-tablet-<date-time>.<ext>`, with a warning |
| already the same as the returned file | nothing to do |
| a file freemapper writes itself (`candidates-*.omap`, `paper-frame.omap`, the rasters) | never replaced, stored beside it: the next run would overwrite it |
| missing (new on the tablet: a GPX track, a drawn template) | stored |

- Accepted: `.omap`, `.xmap`, `.ocd`, `.gpx`, `.png`, `.jpg` and world files, in the project folder and `templates/`
  only, checked with the path guards of `freemapper-fs`, at most 1 GiB together. Anything else is refused by name.
  A file missing on the tablet never deletes anything.
- A `.omap` that cannot be read as a map never replaces one; it is stored beside it with a warning.
- After replacing a map the page says: if it is open in OOM on the desktop, close it without saving and open it again.
- For each `.omap` a line says how many objects are new and how many are gone. An edited object counts once in both.
- The reply says per file what happened and, for a replaced file, its new base, so a second return on the same day
  works. A file stored beside keeps its old base and counts as sent.

## Protocol, version 1

HTTP on the local network, paths below `/<token>/`:

- `GET info`: JSON with the protocol version, the freemapper version, the project id and name and the files (path, size,
  SHA-256).
- `GET file/<path>`: one file.
- `POST return`: a ZIP with the changed files and a `return.json` (protocol version, project id, base per file).
  Answers with the result per file as JSON.
- `GET project.zip` and an upload form on the page of the token: the way without the app. An upload has no base, so
  its files are always stored beside existing ones.
- `POST /code`, outside the token: code in, token out.

If the versions do not fit, app and desktop say which of the two must be updated.

## App

- Designed with the `impeccable` skill and its Android rules (user, 2026-12-27): Material 3 for structure and controls,
  the suite's signage look for colours and pictograms; `PRODUCT.md` and `DESIGN.md` in the app's repository.
- Kotlin with Material Components for Views, from Android 8 (API 26). The scanner is an open-source ZXing library that works
  without Google services. Permissions: camera (asked at the first scan), network. German and English.
- Start screen: scan or type address and code; below it the fetched projects, each with *Send back* and *Open Mapper*
  (starts OOM; it cannot open a file in it).
- Fetch: always into a new folder, `OOMapper/<project>`, then `<project>-2` and so on. A folder on the tablet is never
  written again by the app, so OOM cannot save an old open map over a new one. Files that are already on the tablet
  unchanged are copied there and not loaded again. Every file is checked against its SHA-256; a broken fetch says so,
  removes its own unfinished folder and can be repeated.
- The app offers to delete an older folder of the project once everything in it is sent, and only after a question.
- For each file it stores the base and the last content sent. *Unsent* is what differs from both. After a conflict the
  user merges on the desktop and fetches again.
- Send back: only unsent files. Before that the app asks the user to have closed the map in OOM.
- It remembers the desktop while the share runs, so the way back on the same day needs no second scan.
- It talks only to addresses of the local network and sends nothing else, except one question a day to GitHub for a
  newer release, which can be switched off. It never installs an update itself.

## Constraints

- The transfer is not encrypted. The manual and the page say: home network or own hotspot, not an open one.
- OOM's Android build uses an old way to reach files. If Android closes it, this app cannot help.
- Outside Google Play, Google asks for verified developers: in force in four countries since September 2026,
  worldwide planned for 2027. The user would have to register.
- The application id and the signing key cannot change after the first release. The key needs a backup kept by the
  user.
- After fieldwork began, `freemapper run --force` replaces the map. The manual says so.

## Release

The app starts as "experimental": a signed APK as a GitHub release, run through the environment `release` with the
user's approval as in freemapper. F-Droid is the next step after that; Google Play only when people ask for it.

## Order of work

1. The scanner alone, tested on the user's tablet. If it fails there, the work goes on with typed address and code,
   and the scanner is solved before the first release. Step 2 does not wait for it.
2. The LAN address in freemapper-core, then `freemapper share` with the browser way, tested on three systems in CI.
3. The app, tested with a real project: fetch, draw, save, return, open in OOM on the desktop; also a map changed on
   both sides and a connection lost halfway.
4. Manual, changelog, ADR, website, first release.

## Left to the builder

Look of the pages, module layout, wording, the QR library on the desktop (it must pass `cargo deny`), CI of the new
repository.
