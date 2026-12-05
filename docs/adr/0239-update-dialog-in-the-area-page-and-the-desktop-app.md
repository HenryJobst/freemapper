# 0239. Update dialog in the area page and the desktop app

Date: 2026-12-05
Status: Accepted, extends ADR 0094

## Context

A newer release showed in both interfaces as a line that named `freemapper update`. A person who starts freemapper
by double click has no command line to type it in. The user wants a dialog that updates, in both interfaces.

## Decision

- `select` and `gui` run the daily check at their start and record it at once, under the rules of ADR 0094 (once a
  day, not with `--offline`, with `CI` or in mode `off`, no further request data). A newer version opens a dialog
  in the same session.
- "Update now" installs through the path of `freemapper update`: signed manifest, host rule, size and hashes, test
  run, swap. It is refused while a map run goes on, and no run starts while it installs. On the web it is a POST
  below the token, with the host and origin checks of every state-changing route.
- After an install the interface closes and the program starts the new executable with the same arguments (a
  double click with the folder it made). On Unix it takes the place of the process; on Windows it is a child the
  old process waits for. The area page opens in a new tab.
- "Later" closes the dialog until the next start.
- Where the program cannot update itself (built from source, release to be installed by hand, program folder not
  writable) the dialog says why and links the release notes. A build from source never checks; it shows the dialog
  only from a record a release build left in the same cache.
- A page opened by the MCP server (`open_area_selector`) has no dialog: it cannot restart that server.

## Consequences

Changes not saved in the interface are lost by the restart; the dialog says so. The record of the check does not
keep that a release needs a manual install, so on a later start of the same day the dialog offers the install and
says this only after "update now".
