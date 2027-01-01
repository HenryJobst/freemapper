# Coordinate systems outside Europe, New Zealand first (#637)

## Intent

Region adapters outside Europe become possible, New Zealand (#638) first. Today every map is in ETRS89 / UTM
28N to 36N, and every region check runs in EPSG:25833 (UTM 33N).

## Goals, non-goals, anti-goals

- A New Zealand map can be made in NZTM2000 (NZGD2000 / New Zealand Transverse Mercator, EPSG:2193), end to
  end: a test-only adapter produces a full map. The New Zealand adapter is then left with its data sources.
  **Chosen by the user**, against converting only region selection and checks.
- A later adapter can add a region with another frame without touching the region functions again.
- Non-goals: NZTM2000 in the manifest format (New Zealand will be an adapter in code; manifests keep allowing
  EPSG:25832 and 25833 as map CRS, and the loader puts their boundaries into the UTM 33N frame only), the New
  Zealand adapter itself (built only on the user's word), NAD83, JGD2011, GDA2020 (the design
  leaves room, nothing is built), the Chatham Islands, a CRS the person picks (#221).
- Anti-goal: any change in the output for today's countries. The golden tests stay byte-identical.

## Approaches

**Map grid of New Zealand.** The national grid NZTM2000 or UTM 58S to 60S. LINZ publishes elevation and imagery
in EPSG:2193 (checked in the buckets `nz-elevation` and `nz-imagery`). NZTM2000 keeps the rasters on their native
grid (ADR 0014); UTM would fit today's zone scheme and resample every raster. **Chosen by the user: NZTM2000.**

**Region checks.** A check frame per part of the world, or longitude and latitude for every region. The first
keeps European results as they are; the second is more uniform, a much larger change, and can move results at
borders and tile edges. **Chosen by the user: a frame per part of the world.**

**`Crs`.** One more fixed variant or a freely parameterised projection. A variant keeps `Crs` `Copy` and lets the
compiler list every `match`. Our call: a variant. A parameterised form comes when a country needs what a variant
cannot express (another datum shift, Hong Kong).

## Design

### freemapper-core

- `Crs::Nztm2000`: `epsg()` 2193, `from_epsg(2193)`, transverse Mercator on GRS80, latitude of origin 0°,
  central meridian 173° E, scale 0.9996, false easting 1 600 000 m, false northing 10 000 000 m. Check against
  published control values of LINZ.
- `utm_zone()` has no answer for it: it returns `Option<u8>`, and `epsg()` no longer derives from the zone.
  Breaking, so a minor version.
- `for_position` is unchanged; the New Zealand adapter names its CRS itself, as Finland does.
- `tm::utm_from_crs` (or a successor beside it) reads `EPSG:2193`, so that the other apps of the suite can place a
  New Zealand map.
- `freemapper-contract` accepts 2193.
- `freemapper-omap` reads OCAD grid code 19000 as 2193 (OpenOrienteering's grid table: `NewZealand = 19`, zone 0).

### freemapper

- A **check frame** is the CRS in which boundaries, region selection, coverage and border checks are computed.
  There are two: UTM 33N (today's) and NZTM2000.
- Each region adapter names its frame; the default is UTM 33N. Its boundary is held in that frame. A boundary file
  in longitude and latitude is projected into it.
- A position picks the frame first, by a longitude/latitude window: NZTM for about 160° E to 180°, 55° S to
  25° S; UTM 33N otherwise, as today. Only adapters of that frame are asked.
- The frame travels with the box: a box that has left `MapArea` carries its frame in its type, so that a NZTM box
  cannot reach code that expects UTM 33N. Where a value is named `bbox_25833` today, it says the frame instead.
- The whole run works in the frame of its region, not only the checks. Known places that convert to or from
  UTM 33N by name: `area.rs` (`projected_polygon`, `projected_bbox`), `project.rs` (`map_ground`), `alkis.rs`
  of the adapter API (`FetchArea`, the interface adapters fetch through), `extras.rs` of the adapter API,
  `layers.rs` (area page, download estimate) and `build/canopy.rs`. These are fixed conversions, not
  fallbacks: with a NZTM box they give wrong coordinates without an error. The plan starts with a search for
  all of them.
- The OCAD writer writes 19000 for NZTM2000.
- The project file needs no change: the area is stored in longitude and latitude, and `crs` already holds an EPSG
  code. The messages that name "25828 to 25836" name 2193 as well.
- Every place that falls back to `Utm33` for an unknown code is looked at; a fallback that could now meet 2193
  silently becomes an error.

### Datum

NZGD2000 is treated as equal to WGS84, as ETRS89 is today. From general knowledge the two differ by about a metre
in 2027 through plate motion; that shifts OpenStreetMap objects against LINZ rasters by about 0.25 mm at 1:4000.
Our call, to be measured by the New Zealand adapter against its orthophoto.

## Testing

- Golden tests unchanged and byte-identical.
- Core: forward and inverse of NZTM2000 against LINZ values; contract and OCAD reader accept the code.
- freemapper: a test-only adapter in NZTM2000 with small fixtures goes through a whole run (region selection,
  checks, fetch, derive, build, export with OCAD and PDF) with a golden output of its own; a test that a
  European area never meets it and the other way round.

## Order of work

1. Core: `Crs::Nztm2000`, reader, contract, ADR; release.
2. freemapper: pin the release, introduce the frame type with UTM 33N only, no behaviour change. Own pull request.
3. freemapper: add the NZTM frame, ADR, and carry it through fetch, derive, build and export, in as many pull
   requests as it takes, ending with the full run of the test adapter.
4. Pins of freemapper-print and freemapper-courseplan, agreed with their sessions.

## Left to the builder

Names and shape of the frame types, how the registry groups adapters by frame, the exact window, how many pull
requests step 2 takes, and which of the other uses of EPSG:25833 (tile names, tree registers, point cloud tiles)
are bound to German sources and stay as they are.
