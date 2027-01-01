# ADR 0327: Trentino, vegetation from the point clouds of the province

Status: Accepted, 2027-01-01.

## Context

The flight of the height models also published its points: LAZ 1.2, one file per 500 m, about 10 MB (some 12
points per m²), in ETRS89 / UTM 32N. The classes are ground, low vegetation, buildings, water, noise and
unclassified; what stands high is in the unclassified class. The points of the sample are from December 2013.

## Decision

- The adapter `trentino` offers the files as its point clouds. They lie in the CRS of the map and are cached as
  they come; no conversion.
- No class is left out besides those `derive` leaves out for every provider.
- A missing file (HTTP 404) is a sheet that is not published; any other failure costs a warning, and the map is
  written without the vegetation of that sheet.

## Consequences

A forest map downloads about 40 MB of points per km² on top of the height models. The vegetation is that of the
winter of the flight.
