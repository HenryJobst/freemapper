# ADR 0312: Estonia: vegetation from the laser points of the spring flights

Date: 2026-12-30

Status: Accepted

## Context

The geoportal of the Land and Spatial Development Board offers three kinds of LAZ files per 1 km sheet: the regular
spring flights (`tava`), summer flights for forestry (`mets`) and dense low flights over towns (`madal`). The files
are in L-EST97 with heights in EH2000. The [source reference](../regions/estonia-reference.md) holds what was checked.

## Decision

- The vegetation of a map comes from the newest `tava` flight of each sheet. It is flown without leaves, as the
  flights the green thresholds are set on (ADR 0138). `mets` has leaves and about half the points; `madal` is 180 to
  320 MB per km². A sheet without a `tava` file has no vegetation candidates.
- Each tile is converted once into UTM 35 (`freemapper_sources::laz_move`, projection of the adapter) and kept in the
  cache as `{sheet}_{year}.laz`, with the day of the flight, read from the GPS time, beside it. A cached sheet is not
  asked for again.
- Heights are not shifted: the ground points agree with the 1 m terrain model (median 4 mm on one sheet).
- No classes are left out beyond those `derive` leaves out for every provider.
- A list that cannot be read ends the run, as for other lists (ADR 0305). A file that fails is left out with a
  warning.
- The nDSM still comes from the surface model of the Board (ADR 0304).

## Consequences

About 40 MB per km² of downloads (13 to 62 MB in a sample), stored converted in the cache. A new flight reaches a
map only after the cached sheet was deleted. The thresholds are not checked in the terrain in Estonia.

The conversion now writes a near infrared of zero instead of failing; `las` reads it as missing.
