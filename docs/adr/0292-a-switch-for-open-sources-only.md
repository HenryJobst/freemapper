# ADR 0292: A switch for open sources only

Status: Accepted, extends ADR 0254 and ADR 0286, 2026-12-27.

## Context

Some sources give data for a person's own maps but carry a restriction on publication: Byggnad and Ortofoto in
Sweden (ADR 0254) and the point clouds of Flanders (ADR 0286). Which of them a map holds depended on the
account and the environment of whoever ran it. The Swedish examples leave these sources out, and they could only be
rebuilt with an account that had not ordered them.

## Decision

- `open_sources_only` in `freemapper.toml`, set with `--open-sources-only` on `init`, `fetch` and `run` or with
  `open_sources_only` through MCP. Off by default; `--open-sources-only false` takes the sources again.
- A region adapter names what is restricted (`buildings_restricted`, `point_cloud_restricted`), and a raster
  backend asks the project before it fetches a restricted raster.
- With the switch a fetch takes the buildings from OpenStreetMap, fetches no orthophoto and no restricted point
  cloud, and drops the buildings and the orthophoto an earlier fetch stored. Each gives a warning.
- The other sources stay as they are. The switch is about passing a map on; it is no statement on their licences,
  and the credit lines still apply.

## Consequences

The area page and the native window have a box for the switch, saved with the area. The estimate of the download
and the check of the free disk space leave the restricted downloads out (`orthophoto_restricted`,
`point_cloud_restricted`). A map of an existing project changes only with a new `fetch` and `export --force`.

A new source with a restriction on publication has to say so in its adapter.
