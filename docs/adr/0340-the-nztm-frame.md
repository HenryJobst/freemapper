# ADR 0340: A check frame for New Zealand

Date: 2027-01-01

Status: Accepted, extends ADR 0335

## Context

The check frame of ADR 0335 had one variant. New Zealand uses NZTM2000 (EPSG:2193), and numbers of
that grid overlap those of UTM 33N, so a box of one compared with a boundary of the other gives a
wrong answer without an error.

## Decision

`Frame::Nztm2000` is the second frame. The centre of a map area picks the frame: longitude 160° to
180° east and latitude 55° to 25° south is New Zealand, everywhere else UTM 33N. The Chatham Islands
lie beyond 180° and stay outside.

One gate keeps the frames apart. `near_bounds` answers no for a region of another frame than the
box, and every question about a box goes through it. The few places that read a boundary without it
(the coverage outlines, the ground of the permit sources, the overlap of manifest adapters, the
live adapter check) compare the frames themselves.

A project may be in EPSG:2193. NZGD2000 is treated as WGS 84, as ETRS89 is.

Manifests stay European: their CRS is EPSG:25832 or 25833 and their boundary is held in UTM 33N.
"Open in Gratic" refuses a map in EPSG:2193, because nobody checked that gratic.app takes it.

## Consequences

No region of New Zealand exists yet, so no map can be made there with the released program. A test
adapter runs a whole map (`crates/freemapper/tests/nz_run.rs`). A further part of the world needs a
frame of its own and a window in `Frame::of`.
