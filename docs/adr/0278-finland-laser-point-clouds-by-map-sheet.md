# ADR 0278: Finland, laser point clouds by map sheet

Status: Accepted, 2026-12-23. Source: [docs/regions/finland-reference.md](../regions/finland-reference.md), checked
against the live service on 2026-12-23. Stage 3 of [the plan](../superpowers/plans/2026-12-22-finland.md); builds on
[ADR 0276](0276-finland-rasters-from-the-national-land-survey.md) and
[ADR 0277](0277-finland-buildings-and-land-use-from-the-topographic-database.md).

## Context

The vegetation candidates and forest maps need classified laser points. The National Land Survey publishes them
(scanning programme, 0.5 points per m²) only through the file service, by map sheet of the 1:5000 sheet grid
(3 km by 3 km, about 5 MB per km²). There is no query by box and no tile service.

## Decision

- `NlsClouds` in `crates/adapters/fi/src/cloud.rs` implements `PointCloudBackend`. It works out the sheets that meet
  the map from their position (`sheet_name`), starts one job of `laserkeilausaineisto_05_karttalehti` for the sheets
  that are not in the cache (at most 100 per job) with the newest data (`Uusin`), waits for it with the same polling
  as the terrain model, and downloads each file of the result into the cache folder `nls/pointcloud/<sheet>.laz`.
- The sheet name is computed, not looked up. The rule (row letter, column digit, three quarter digits, letter of the
  6 km sheet, quarter digit) was checked against all 106 496 sheets of the official sheet index on 20 000 random
  points without a difference; the tests hold the corners from the index.
- The files are in ETRS-TM35FIN, which has the coordinates of UTM 35N, the CRS of every map of the adapter, so nothing
  is converted (`epsg` 25835, `grid_km` 3). Switzerland converts because LV95 differs; here it would only cost time.
- The service names a sheet it has no data for by leaving it out of the result, and a job with no sheet at all ends
  `failed`. Both mean "no tile": the sheet is left out without a message. A download that fails leaves the sheet out
  with a `warning:` line, because the vegetation is a candidate and not worth a stopped run.
- The name of a file in the answer must be a sheet name (seven characters of a fixed pattern) before it joins a path.
- The day of the scan (`lastModified`) is kept in `<sheet>.day` beside the file, so the credit and the record keep
  their date on later runs.
- Every request goes through the host policy and the key fetcher, as for the rasters; the file service host was
  already named by the adapter.

## Consequences

- A map in Finland gets the vegetation candidates layer from laser data, like Switzerland, France and the Netherlands.
- The area of a forest map costs about 5 MB per km² once; the estimate counts the sheets.
- There is still no nDSM, because the survey publishes no surface model; a later stage could derive a canopy height
  from the same points.

## Addendum 2026-12-24: a page is not kept as a sheet

A sheet is kept only when it starts as a LAS file does (`LASF`); before, a maintenance page with status 200 stayed in
the cache as `<sheet>.laz`. A cached sheet is not renewed: only a new job tells the day of the scan, a scan is
years apart from the next, and the credit names its day.

## Addendum 2026-12-25: a sheet without data is named

A sheet that the service leaves out of its result gets a progress line, and a job that ends `failed` a `warning:` per
sheet with the reason, because a fault of the service looks the same. Missing orthophoto tiles are white, and a
warning names their share.
