# ADR 0315: A refused input leaves no half state

Date: 2026-12-31

Status: Accepted

## Context

The review of 2026-12-30 (GitLab issue 34) found four inputs that ended in a panic or left a
project half changed. A test confirmed each:

- **`init` with a wrong `--content` or `--content-set`.** The contour and slope values were
  checked before the project was made, the content after it. The command printed "Created
  project", then the error, and the corrected command failed with "already exists".
- **`run` and `derive` with one wrong value.** Each value was checked and saved by itself:
  `run --contour-interval 5 --steep-slope 999` saved the interval, said so and failed.
- **A rectangle on a repeated world in the window.** The tiles repeat beyond ±180°, and the view
  followed them without limit. A rectangle drawn on the second Europe had longitudes beyond 180,
  and `area_of` ended the window in a panic.
- **A project folder whose name is no UTF-8.** The area page wrote the path into its JSON as a
  path, which serde refuses, so every request for the project panicked. Linux allows such names.

The MCP server already checks its settings before it saves the first (`Settings::check`).

## Decision

- **A command checks every setting before it saves one.** `ContentArgs::settings` and
  `ContourArgs::check` refuse what the saves would refuse and write nothing. `init` calls them
  before it makes the project; `run` and `derive` call `check_settings` before the first save.
  The saves keep their own checks.
- **The view of the window stays on the first world.** `View::pan` and `View::zoom_by` bring the
  middle back by whole turns, which shows the same picture. `world_to_lonlat` gives every point
  a longitude within ±180°, so a point on a repeated world at the edge of the window is the
  place it shows. A rectangle across the antimeridian has its west east of its east and is no
  area; `area_of` returns an error for every rectangle it cannot read.
- **A path in a JSON answer is text.** The page and the status of a job write the folder with
  `to_string_lossy`. The page only shows it; no request names a path.

## Alternatives

- One save for all settings of a command. It would make the saves atomic too, but every setter
  of the project file would need a second form, and a check before the first save gives the
  same result for a wrong value.
- Refusing a project folder that is no UTF-8. Every other command works with such a folder.

## Consequences

- A save can still fail between two settings for another reason (a full disk, a folder that
  became read-only). The settings saved before it stay.
- A map area across the antimeridian cannot be drawn in the window. No supported region lies
  there.
