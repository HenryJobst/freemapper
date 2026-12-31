# ADR 0317: A folder that replaces a state keeps the code of the state

Date: 2026-12-31

Status: Accepted, extends ADR 0188 and ADR 0196

## Context

A folder in the adapter folder of a person with the id of a built-in state takes its place
(ADR 0188). `adapters export` and `sources set` make such a folder (ADR 0196), so that a person
corrects an address that moved without a release. The review of 2026-12-30 (GitLab issue 35)
looked at what the checks let through and what such a folder does. A test confirmed each
finding:

- **The folder lost the code of the state.** A built-in state is its manifest and code beside
  it: the cadastre of Berlin, Baden-Württemberg, Bremen and Bavaria, the laser point clouds, the
  register layers of Berlin, the Feinkartierung of Hamburg, permit sources and the download
  estimate. The folder loaded as a bare manifest adapter. After `sources set` on one address of
  Bavaria the maps there had no buildings, and a map of Brandenburg had no vegetation from laser
  points. No message said so.
- **Code asked addresses the manifest names.** The cadastre of Bavaria reads files from the
  server of the height tiles and held that address as a constant. The estimate of Hamburg looked
  for cached tiles under the release of the archive in the code, while the backend caches them
  under the release of the archive the manifest names.
- **`adapters check` passed what the start refuses.** A folder with services of its own under
  the provider of a built-in adapter fails at the start with `adapter.provider-shared`. The
  check did not ask the rule and said the folder would load.
- **A WCS terrain model alone passed the check and failed the fetch.** A region may have a
  terrain model and no orthophoto (ADR 0203), and the validator takes `[terrain]` alone. With
  `kind = "wcs"` the adapter then had no rasters at all.
- **A WCS height model kept the fill value as a height.** A service that writes `-9999` or
  `3.4e38` where it has no data gave contours at that height, and an answer of fill values only
  was recorded as a terrain model.
- **The validator and the reference disagreed.** The validator took any UTM zone, though a map
  from a manifest is in EPSG:25832 or 25833. It took a feature type with a space and refused a
  field with one, which a CSV header has. It stopped at the first finding of some tables, and a
  finding of the loader named line 0.

## Decision

- **A built-in adapter rebuilds itself around the manifest that replaces it.**
  `RegionAdapter::rebuilt_around` takes the adapter the loader made of the folder and returns
  the adapter that takes the place. The default hands it back, so an adapter without code beside
  its manifest is replaced as before. A German state builds its code around the manifest of the
  folder. The folder changes what a manifest declares, and nothing else changes. The boundary,
  the hosts, the credit and the licence are those of the folder, as ADR 0188 says.
- **Code that asks an address of the manifest reads it from the manifest.** The cadastre of
  Bavaria takes `orthophoto.endpoints.files`. The estimate of Hamburg takes `dgm1` and `bdom`. A
  key the folder leaves out is that of the built-in manifest.
- **`adapters check` builds the adapter as the start does.** It asks the rule of the provider
  against the built-in adapters and lets the replaced adapter rebuild itself, so a folder that
  passes the check loads.
- **A WCS height model has gaps.** A cell with the value of the `GDAL_NODATA` tag of the answer,
  or of the new key `nodata` of `[terrain]` and `[surface]`, has no height. A model without any
  height in the map area fails the fetch and is not recorded.
- **`[terrain]` alone with `kind = "wcs"` is fetched.** The map then has no orthophoto template,
  as with a backend.
- **The validator holds what the reference says.** A manifest names zone 32 or 33. A field may
  have single spaces inside, a feature type has none. Every finding of a table is reported, and
  a finding of the loader names the line of its key.

## Alternatives

- Carrying the code parts over in the loader, one by one. The loader is in the manifest crate
  and does not know the states; every new code part of a state would need a new way across.
- Refusing a folder that replaces a state with code. `sources set` would then work for six
  states only, and the correction of an address without a release was the reason for ADR 0196.
- Moving every address in code into the manifests. It needs a manifest table for each kind of
  service the code asks, which is more than this correction. `AGENTS.md` and the manual name
  the addresses a folder cannot change.

## Consequences

- The adapter that takes the place is made by the built-in adapter. A built-in adapter with
  code that does not answer `rebuilt_around` still loses that code. The test
  `a_folder_that_replaces_a_state_keeps_the_code_of_the_state` holds the sixteen states to it;
  an adapter of another country with code and a manifest that a folder may replace needs the
  same. Sweden cannot be replaced, because its manifest has `[auth]`.
- Addresses that sit in code still cannot be corrected: the services of Berlin on
  `gdi.berlin.de`, the cadastre of Bremen, the Feinkartierung of Hamburg, the metadata WMS of
  the orthophoto tiles of Schleswig-Holstein, the tile addresses of Saxony and the permit
  sources in code.
- A manifest of a person that named another UTM zone or a feature type with a space is now
  refused. Neither gave a map.

Source: GitLab issue 35 (review of 2026-12-30, milestone M5).
