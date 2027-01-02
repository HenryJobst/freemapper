# Architecture Decision Records

An ADR records one decision that shapes freemapper: what was decided, why, and what it costs if it turns out
wrong. The ADRs here were written on 2026-11-08, after the fact, from the design spec
(`docs/superpowers/specs/2026-11-07-freemapper-design.md`), the plans in `docs/superpowers/plans/`, the region
references in `docs/regions/`, the commit messages and the rulings recorded while the plans were carried out.
Each ADR ends with a `Source:` line that names where the decision is written down.

Two sources are not in the repository: the plan-mode notes from the first brainstorming on 2026-11-06 (German),
and the rulings ledger kept during plan execution (one line per ruling: decision, reason, cost if wrong). An ADR
that cites them names the plan and the task.

## Numbering

ADRs are numbered from 0001 in the order the decisions were made. A number is never reused. The file name is
`NNNN-short-kebab-title.md`. A decision that replaces an older one gets a new ADR, and the old one changes its
status to `Superseded by NNNN`. Its text stays as it was.

## Template

```markdown
# NNNN. Title

Date: YYYY-MM-DD
Status: Accepted

## Context

What forced a decision: the facts, limits and data that were known.

## Decision

What was decided, in the active voice.

## Consequences

What follows from it, good and bad, and what it costs if the decision is wrong.

Source: spec §…, plan …, commit …
```

Keep an ADR between 10 and 30 lines. Write it in English, like all technical docs, and use the terms from
`docs/glossary.md`.

## Index

| Number | Title | Status | Date |
|---|---|---|---|
| [0269](0269-one-symbol-per-code-in-the-mtbo-forest-set.md) | One symbol per code in the MTBO forest set | Accepted, extends ADR 0258 | 2026-12-21 |
| [0268](0268-netherlands-permit-notes-from-pdok.md) | Permit notes of the Netherlands from PDOK | Accepted, extends ADR 0262 | 2026-12-21 |
| [0282](0282-finland-ndsm-from-the-laser-points.md) | Finland, the nDSM from the laser points | Accepted, extends ADR 0278 | 2026-12-23 |
| [0290](0290-all-scottish-lidar-surveys.md) | All Scottish LiDAR surveys, newest first | Accepted, extends ADR 0231 | 2026-12-26 |
| [0291](0291-parallel-range-reads.md) | Ranges of a file are read in parallel | Accepted, extends ADR 0265 | 2026-12-27 |
| [0301](0301-open-in-gratic-without-a-key.md) | Open in Gratic without a key | Accepted | 2026-12-30 |
| [0298](0298-openings-at-gates-open-to-the-public.md) | Openings at gates open to the public | Accepted | 2026-12-29 |
| [0299](0299-thuringia-terrain-from-the-open-data-host.md) | Thuringia: terrain and surface model from the open-data host | Accepted, extends ADR 0226 and ADR 0227 | 2026-12-29 |
| [0300](0300-mutation-tests-run-only-at-night.md) | Mutation tests run only at night | Accepted, amends ADR 0161, 0165 and 0174; amended by ADR 0302 | 2026-12-29 |
| [0304](0304-estonia-one-adapter-with-the-data-of-the-land-and-spatial-development-board.md) | Estonia: one adapter with the data of the Land and Spatial Development Board | Accepted | 2026-12-30 |
| [0303](0303-public-cemeteries-from-osm-are-lawn-candidates.md) | Public cemeteries from OpenStreetMap are lawn candidates | Accepted, extends ADR 0073 | 2026-12-30 |
| [0305](0305-a-paged-list-ends-only-when-it-is-whole.md) | A paged list ends only when it is whole | Accepted | 2026-12-30 |
| [0306](0306-scree-of-openstreetmap-is-stony-ground-on-the-map.md) | Scree of OpenStreetMap is stony ground on the map | Accepted, extends ADR 0100 | 2026-12-30 |
| [0307](0307-runs-share-the-cache-without-reading-each-others-files.md) | Runs share the cache without reading each other's files | Accepted, extends ADR 0090 | 2026-12-30 |
| [0308](0308-a-map-at-a-border-is-decided-by-its-own-area.md) | A map at a border is decided by its own area | Accepted, extends ADR 0231, 0280 and 0284 | 2026-12-30 |
| [0309](0309-gaps-and-mixes-in-heights-and-orthophoto-are-told.md) | Gaps and mixes in heights and orthophoto are told | Accepted, extends ADR 0299 | 2026-12-30 |
| [0310](0310-a-tree-group-is-classified-by-its-ground-and-its-dense-core.md) | A tree group is classified by its ground and its dense core | Accepted, extends ADR 0066 | 2026-12-30 |
| [0311](0311-norm-measures-follow-the-symbols-and-silent-misses-are-told.md) | Norm measures follow the symbols, and five silent misses are told or cannot happen | Accepted, extends ADR 0118 | 2026-12-30 |
| [0312](0312-estonia-vegetation-from-the-laser-points-of-the-spring-flights.md) | Estonia: vegetation from the laser points of the spring flights | Accepted | 2026-12-30 |
| [0313](0313-a-map-is-measured-and-placed-by-its-own-ground.md) | A map is measured and placed by its own ground | Accepted, extends ADR 0164 | 2026-12-31 |
| [0314](0314-a-stopped-program-stops-its-run-and-frees-the-folder.md) | A stopped program stops its run and frees the folder | Accepted, extends ADR 0090 | 2026-12-31 |
| [0315](0315-a-refused-input-leaves-no-half-state.md) | A refused input leaves no half state | Accepted | 2026-12-31 |
| [0316](0316-open-in-gratic-sends-a-gratic-file.md) | Open in Gratic sends a `.gratic` file with the candidate layers | Accepted | 2026-12-31 |
| [0317](0317-a-folder-that-replaces-a-state-keeps-the-code-of-the-state.md) | A folder that replaces a state keeps the code of the state | Accepted, extends ADR 0188 and ADR 0196 | 2026-12-31 |
| [0318](0318-steps-that-grew-with-the-square-of-the-map.md) | Steps that grew with the square of the map work on the part at hand | Accepted | 2026-12-31 |
| [0320](0320-what-comes-from-outside-has-a-host-list-and-a-limit.md) | What comes from outside has a host list and a limit | Accepted, extends ADR 0106 and ADR 0295 | 2026-12-31 |
| [0323](0323-estonia-permit-notes-from-eelis-the-heritage-register-and-the-units.md) | Estonia: permit notes from EELIS, the heritage register and the administrative units | Accepted, extends ADR 0304 | 2026-12-31 |
| [0321](0321-estonia-an-outdated-built-up-orthophoto-gives-way.md) | Estonia: an outdated built-up orthophoto gives way to the countrywide one | Accepted, extends ADR 0304 | 2026-12-31 |
| [0322](0322-the-engine-holds-every-fetch-of-an-adapter-to-its-hosts.md) | The engine holds every fetch of an adapter to its hosts | Accepted, extends ADR 0106 | 2026-12-31 |
| [0324](0324-a-country-adapter-is-a-shell-and-what-is-its-own.md) | A country adapter is a shell and what is its own | Accepted | 2026-12-31 |
| [0330](0330-land-use-classes-as-an-enum.md) | The engine compares land use by class | Accepted | 2027-01-01 |
| [0331](0331-one-definition-of-a-closed-map-object.md) | One definition of a closed map object | Accepted | 2027-01-01 |
| [0334](0334-trentino-permit-notes-from-the-province.md) | Trentino permit notes from the data of the province | Accepted, extends ADR 0326 | 2027-01-01 |
| [0332](0332-symbol-codes-in-one-module.md) | One constant for each symbol code | Accepted | 2027-01-01 |
| [0329](0329-one-definition-of-the-small-geometry-helpers.md) | One definition of the small geometry helpers, with hypot and with sqrt | Accepted | 2027-01-01 |
| [0328](0328-tag-keys-in-one-module.md) | The tag keys of map objects live in one module | Accepted | 2027-01-01 |
| [0325](0325-one-driver-for-every-paged-list.md) | One driver for every paged list | Accepted | 2026-12-31 |
| [0326](0326-trentino-from-the-files-and-the-wms-of-the-province.md) | Trentino from the files and the WMS of the province | Accepted | 2027-01-01 |
| [0327](0327-trentino-vegetation-from-the-point-clouds-of-the-province.md) | Trentino, vegetation from the point clouds of the province | Accepted | 2027-01-01 |
| [0319](0319-format-readers-refuse-what-they-cannot-read.md) | Format readers refuse what they cannot read | Accepted | 2026-12-31 |
| [0302](0302-the-nightly-run-starts-at-the-last-run.md) | The nightly mutation run starts at the last run that got through | Accepted, amends ADR 0174 and 0300 | 2026-12-30 |
| [0297](0297-vegetation-from-the-orthophoto-with-a-model.md) | Vegetation from the orthophoto with a model | Accepted | 2026-12-28 |
| [0296](0296-areas-end-at-the-edge-of-the-sheet.md) | Areas end at the edge of the sheet | Accepted, extends ADR 0069 | 2026-12-28 |
| [0295](0295-a-project-to-an-android-tablet-and-back.md) | A project to an Android tablet and back | Accepted | 2026-12-28 |
| [0293](0293-qgis-map-services-asked-for-the-whole-box.md) | QGIS map services asked for the whole map box | Accepted, extends ADR 0124 and ADR 0139 | 2026-12-27 |
| [0292](0292-a-switch-for-open-sources-only.md) | A switch for open sources only | Accepted, extends ADR 0254 and ADR 0286 | 2026-12-27 |
| [0294](0294-wood-and-land-cover-from-osm-on-sprint-maps.md) | Wood and land cover from OSM on sprint maps | Accepted, extends ADR 0069 | 2026-12-27 |
| [0289](0289-emilia-romagna-first-italian-region.md) | Emilia-Romagna, the first Italian region | Accepted | 2026-12-26 |
| [0288](0288-gaps-of-the-terrain-are-named.md) | Gaps of the terrain are counted and named | Accepted | 2026-12-24 |
| [0287](0287-language-of-the-map-margin.md) | The language of the map margin is a setting of the project | Accepted | 2026-12-24 |
| [0286](0286-belgium-point-clouds-opt-in-and-brussels-credit.md) | Belgium, point clouds only on request, credit of Brussels | Accepted, extends ADR 0283 | 2026-12-24 |
| [0285](0285-belgium-permit-notes-from-the-regions.md) | Belgium, permit notes from the three regions | Accepted, extends ADR 0284 | 2026-12-24 |
| [0284](0284-belgium-maps-across-regions.md) | Belgium, maps across the border of two regions | Accepted, extends ADR 0280 | 2026-12-24 |
| [0283](0283-belgium-point-clouds-in-flanders.md) | Belgium, point clouds in Flanders | Accepted, extends ADR 0280 | 2026-12-24 |
| [0270](0270-denmark-rasters-from-datafordeler.md) | Denmark, terrain and orthophoto from Datafordeler | Accepted | 2026-12-22 |
| [0281](0281-a-way-mapped-twice-is-not-joined-into-one-object.md) | A way mapped twice is not joined into one object | Accepted | 2026-12-22 |
| [0275](0275-norway-permit-notes-from-miljodirektoratet.md) | Norway, permit notes from the Miljødirektoratet | Accepted, extends ADR 0274 | 2026-12-22 |
| [0274](0274-norway-terrain-from-kartverket.md) | Norway, terrain and surface model from Kartverket, the rest from OpenStreetMap | Accepted | 2026-12-22 |
| [0276](0276-finland-rasters-from-the-national-land-survey.md) | Finland, terrain and orthophoto from the National Land Survey | Accepted | 2026-12-22 |
| [0277](0277-finland-buildings-and-land-use-from-the-topographic-database.md) | Finland, buildings and land use from the topographic database | Accepted | 2026-12-23 |
| [0278](0278-finland-laser-point-clouds-by-map-sheet.md) | Finland, laser point clouds by map sheet | Accepted | 2026-12-23 |
| [0280](0280-belgium-as-three-regions.md) | Belgium as one adapter with three regions | Accepted | 2026-12-22 |
| [0279](0279-finland-permit-notes-from-syke-and-museovirasto.md) | Finland, permit notes from Syke and Museovirasto | Accepted | 2026-12-23 |
| [0273](0273-denmark-permit-notes-from-miljoestyrelsen-and-slks.md) | Denmark, permit notes from the Miljøstyrelsen and the Slots- og Kulturstyrelsen | Accepted | 2026-12-22 |
| [0272](0272-mapper-purple-symbols-717-to-719.md) | The purple symbols 717 to 719 of the mapper | Accepted, extends ADR 0258 | 2026-12-22 |
| [0271](0271-denmark-buildings-and-land-use-from-geodanmark.md) | Denmark, buildings and land use from GeoDanmark | Accepted | 2026-12-22 |
| [0267](0267-white-mask-under-brown-point-symbols.md) | White mask under brown point symbols | Accepted, extends ADR 0258 | 2026-12-21 |
| [0266](0266-the-one-way-chevron-is-in-no-conflict.md) | The one-way chevron is in no conflict | Accepted, extends ADR 0259 | 2026-12-21 |
| [0265](0265-netherlands-point-clouds-from-the-ahn-octrees.md) | Point clouds of the Netherlands from the AHN octrees | Accepted, extends ADR 0262 | 2026-12-20 |
| [0264](0264-short-dashed-links-are-no-finding.md) | A short dashed link of the network is no finding | Accepted, extends ADR 0261 | 2026-12-20 |
| [0263](0263-the-sport-comes-from-the-contract.md) | The sport comes from the contract | Accepted, extends ADR 0257 and ADR 0067 | 2026-12-20 |
| [0262](0262-netherlands-on-pdok.md) | The Netherlands as a region adapter on PDOK | Accepted | 2026-12-20 |
| [0261](0261-junctions-are-no-conflict-in-the-training-map.md) | The first stretch of a junction is no conflict in the training map | Accepted, extends ADR 0260 | 2026-12-20 |
| [0260](0260-border-of-the-paved-area-in-the-mtbo-sets.md) | Paved and unpaved area in the MTBO sets | Accepted, extends ADR 0258 | 2026-12-20 |
| [0259](0259-one-way-chevrons-on-mtbo-ways.md) | One-way chevrons on MTBO ways | Accepted, extends ADR 0257 and ADR 0258 | 2026-12-19 |
| [0258](0258-ismtbom-riding-symbols-from-the-published-dimensions.md) | ISMTBOM riding symbols from the published dimensions | Accepted, extends ADR 0252 | 2026-12-19 |
| [0257](0257-mtbo-access-by-direction-lane-and-condition.md) | MTBO access by direction, lane and condition | Accepted, extends ADR 0252 | 2026-12-19 |
| [0256](0256-area-page-takes-the-signage-look.md) | The area page takes the signage look of the suite | Accepted | 2026-12-16 |
| [0255](0255-sweden-ndsm-from-laser-points.md) | Sweden: the nDSM from the laser point clouds | Accepted | 2026-12-16 |
| [0254](0254-sweden-orthophoto-and-buildings.md) | Sweden: orthophoto and buildings of Lantmäteriet | Accepted, replaces ADR 0202 and ADR 0206 for Sweden | 2026-12-16 |
| [0253](0253-indoor-maps-with-local-floor-plans.md) | Indoor maps with local floor plans | Proposed | 2026-12-13 |
| [0252](0252-mtbo-preview-with-osm-riding-classes.md) | MTBO preview with OSM riding classes | Accepted | 2026-12-13 |
| [0250](0250-spain-regional-building-cadastres.md) | Spain: regional building cadastres | Accepted, extends ADR 0245 | 2026-12-08 |
| [0251](0251-spain-manual-cnig-elevation.md) | Spain: optional CNIG elevation files | Accepted, extends ADR 0245 | 2026-12-08 |
| [0249](0249-portugal-terrain-tiles-the-person-downloads.md) | Portugal: terrain tiles the person downloads | Accepted | 2026-12-07 |
| [0248](0248-northern-ireland-preview-with-coarse-terrain.md) | Northern Ireland as a preview with coarse terrain | Accepted | 2026-12-07 |
| [0247](0247-spain-canary-islands-in-utm-28.md) | Spain: the Canary Islands in UTM 28 | Accepted, extends ADR 0245 | 2026-12-07 |
| [0246](0246-free-map-scales.md) | Free map scales for sprint and forest maps | Accepted, supersedes ADR 0085 | 2026-12-07 |
| [0245](0245-spain-one-adapter-with-ign-and-catastro-data.md) | Spain: one adapter with the data of IGN and the Catastro | Accepted | 2026-12-07 |
| [0244](0244-security-fixes-exempt-from-the-age-rule.md) | Security fixes are exempt from the two-week rule | Accepted, amends ADR 0012 | 2026-12-07 |
| [0243](0243-coverage-on-the-maps-of-the-area-page-and-the-desktop-app.md) | Coverage on the maps of the area page and the desktop app | Accepted | 2026-12-05 |
| [0242](0242-france-permit-notes-stage-b-monuments-sites-and-administrative-units.md) | France: permit notes, stage B: monuments, sites and administrative units | Accepted, extends ADR 0241 | 2026-12-06 |
| [0241](0241-france-permit-notes-stage-a-protected-areas-and-public-forests.md) | France: permit notes, stage A: protected areas and public forests | Accepted, extends ADR 0175, ADR 0201 and ADR 0224 | 2026-12-06 |
| [0240](0240-the-green-thresholds-of-the-point-clouds-can-be-set.md) | The green thresholds of the point clouds can be set | Accepted, extends ADR 0138 | 2026-12-05 |
| [0239](0239-update-dialog-in-the-area-page-and-the-desktop-app.md) | Update dialog in the area page and the desktop app | Accepted, extends ADR 0094 | 2026-12-05 |
| [0238](0238-france-reads-only-the-part-of-a-point-cloud-tile-under-the-map.md) | France: read only the part of a point cloud tile under the map | Accepted, changes ADR 0236 | 2026-12-05 |
| [0237](0237-vegetation-by-default-on-a-layer-of-its-own.md) | Vegetation from point clouds: candidates by default, on a layer of their own | Accepted, changes ADR 0105 and 0156 | 2026-12-05 |
| [0236](0236-france-point-clouds-in-the-zone-of-the-map.md) | France: point clouds converted into the zone of the map | Accepted, extends ADR 0235 | 2026-12-04 |
| [0235](0235-france-one-adapter-with-ign-data.md) | France: one adapter with the data of IGN | Accepted | 2026-12-04 |
| [0001](0001-rust-with-a-pure-rust-core.md) | Rust with a pure-Rust core | Accepted | 2026-11-06 |
| [0002](0002-oom-as-primary-output-ocad-and-pdf-as-extras.md) | OOM as the primary output, OCAD and PDF as extra outputs | Accepted, amended by ADR 0080 | 2026-11-06 |
| [0003](0003-sure-objects-as-map-objects-rest-as-templates.md) | Sure objects as map objects, the rest as templates | Accepted, amended by ADR 0156 | 2026-11-06 |
| [0004](0004-provenance-tags-on-generated-objects.md) | Provenance tags on generated objects | Accepted | 2026-11-06 |
| [0005](0005-mcp-over-stdio-as-the-lay-interface.md) | MCP over stdio as the interface for non-technical users | Accepted | 2026-11-06 |
| [0006](0006-gpl-3.0-or-later.md) | GPL-3.0-or-later | Superseded by ADR 0152 | 2026-11-06 |
| [0007](0007-glossary-first-english-code-bilingual-docs.md) | Glossary first, English code, bilingual user docs | Accepted | 2026-11-06 |
| [0008](0008-osm-from-geofabrik-extracts.md) | OSM from Geofabrik extracts, not Overpass | Accepted | 2026-11-06 |
| [0009](0009-area-selection-in-a-local-browser-page.md) | Area selection in a local browser page | Accepted | 2026-11-06 |
| [0010](0010-templates-as-image-world-file-and-template-map.md) | Raster templates as image plus world file, vector templates as a template map | Accepted, amended by ADR 0156 | 2026-11-07 |
| [0011](0011-re-runnable-projects-and-a-currency-keyed-cache.md) | Re-runnable projects and a cache keyed by data currency | Accepted | 2026-11-07 |
| [0012](0012-dependencies-at-least-two-weeks-old.md) | Dependencies at least two weeks old | Accepted | 2026-11-07 |
| [0013](0013-regions-as-data-and-a-raster-region-by-the-area-centre.md) | Regions as data, and a raster region by the area centre | Accepted | 2026-11-07 |
| [0014](0014-two-utm-zones-map-crs-from-the-raster-region.md) | Two UTM zones, the map CRS from the raster region | Accepted | 2026-11-07 |
| [0015](0015-alkis-merged-reprojected-and-de-duplicated-by-oid.md) | ALKIS from each touched state, merged, reprojected and de-duplicated by oid | Accepted | 2026-11-07 |
| [0016](0016-per-area-raster-providers-and-tile-providers.md) | Per-area raster providers and tile providers | Accepted | 2026-11-07 |
| [0017](0017-http-byte-range-reads-of-large-zips.md) | HTTP byte-range reads of large zips, with CRC checks and per-release caches | Accepted | 2026-11-07 |
| [0018](0018-rust-toolchain-pinned.md) | The Rust toolchain is pinned in rust-toolchain.toml | Accepted | 2026-11-08 |
| [0019](0019-hesse-downloadcenter-via-the-metadata-xlsx.md) | Hesse DGM1 and DOM1 from the Downloadcenter via the metadata xlsx | Accepted | 2026-11-08 |
| [0020](0020-one-example-project-per-state.md) | One example project per state | Accepted | 2026-11-08 |
| [0021](0021-hamburg-alkis-wfs-fallback.md) | Hamburg ALKIS falls back to the classic WFS | Accepted | 2026-11-08 |
| [0022](0022-unresolvable-places-are-skipped.md) | Unresolvable places are skipped and reported | Accepted | 2026-11-08 |
| [0023](0023-schleswig-holstein-pinned-d-trust-anchors.md) | Schleswig-Holstein: pinned D-TRUST anchors for one host | Accepted | 2026-11-08 |
| [0024](0024-schleswig-holstein-bdom-reduced-to-1-m.md) | Schleswig-Holstein: nDSM from the bDOM reduced to 1 m | Accepted | 2026-11-08 |
| [0025](0025-valid-region-boundary-geometries.md) | Valid region boundary geometries, checked by a test | Accepted | 2026-11-08 |
| [0026](0026-lenient-lzw-fallback.md) | Lenient LZW fallback for GeoTIFF chunks | Accepted | 2026-11-08 |
| [0027](0027-mv-orthophoto-from-the-wcs-and-masking-to-the-tile-set.md) | Mecklenburg-Vorpommern: orthophoto from the WCS, models masked to the tile set | Accepted | 2026-11-08 |
| [0028](0028-nrw-osm-extracts-per-regierungsbezirk.md) | North Rhine-Westphalia: OSM extracts per Regierungsbezirk | Accepted | 2026-11-08 |
| [0029](0029-lower-saxony-rasters-via-wms-and-wcs.md) | Lower Saxony: rasters via WMS and WCS instead of COG windows | Accepted | 2026-11-08 |
| [0030](0030-nrw-tile-names-and-dates-from-the-tile-list.md) | North Rhine-Westphalia: tile names and dates only from the tile list | Accepted | 2026-11-08 |
| [0031](0031-nrw-orthophoto-from-the-wms.md) | North Rhine-Westphalia: orthophoto from the WMS, because the tiles are JPEG 2000 only | Accepted | 2026-11-08 |
| [0032](0032-lower-saxony-ndsm-from-dom1-with-an-age-warning.md) | Lower Saxony: nDSM from DOM1 minus DGM1, with an age warning | Accepted | 2026-11-08 |
| [0033](0033-lower-saxony-dates-from-stac.md) | Lower Saxony: dates from STAC, the newest item at the centre | Accepted | 2026-11-08 |
| [0034](0034-warning-for-areas-beyond-every-supported-state.md) | A warning for areas that reach beyond every supported state | Accepted | 2026-11-08 |
| [0035](0035-bremen-outside-until-its-own-region.md) | Bremen stays outside until it gets its own region | Accepted | 2026-11-08 |
| [0036](0036-water-from-alkis-as-fill-and-bank-lines.md) | Water from ALKIS as fill and bank lines, water from OSM as candidates | Accepted, amended ADR 0070 | 2026-11-08 |
| [0037](0037-ai-features-are-optional.md) | AI features inside the program are optional | Accepted | 2026-11-08 |
| [0038](0038-rhineland-palatinate-orthophoto-from-the-wms-dated-by-its-creation-date.md) | Rhineland-Palatinate: orthophoto from the WMS, dated by its creation date | Accepted | 2026-11-08 |
| [0039](0039-rhineland-palatinate-tile-names-from-the-laserbefliegung-index.md) | Rhineland-Palatinate: tile names from the Laserbefliegung index, the Metalink for unnamed tiles | Accepted | 2026-11-08 |
| [0040](0040-rhineland-palatinate-missing-tiles-checked-again-after-30-days.md) | Rhineland-Palatinate: missing tiles are reported and checked again after 30 days | Accepted | 2026-11-08 |
| [0041](0041-rhineland-palatinate-alkis-from-ave-nutzung-on-the-origin-host.md) | Rhineland-Palatinate: ALKIS from `ave:Nutzung` on the origin host, dates from `gml:timePosition` | Accepted | 2026-11-08 |
| [0042](0042-rhineland-palatinate-provider-name-and-attribution.md) | Rhineland-Palatinate: provider `LvermGeoRp` and the attribution line | Accepted | 2026-11-08 |
| [0043](0043-magnetic-north-lines-are-map-content.md) | Magnetic north lines are map content | Accepted | 2026-11-08 |
| [0044](0044-iof-colours-rev-4.md) | Colours after IOF Printing and Colour Definitions Rev. 4, not OOM's bundled values | Accepted | 2026-11-08 |
| [0045](0045-disk-space-check-before-fetching-and-disk-full-handling.md) | Disk space: checked before fetching, optional parts left out, a full disk reported plainly | Accepted | 2026-11-08 |
| [0046](0046-alkis-canopies-are-map-objects.md) | ALKIS canopies in Berlin are map objects, not candidates | Accepted | 2026-11-09 |
| [0047](0047-berlin-extra-layers-through-the-candidate-rule-engine.md) | Berlin extra layers become candidates through the candidate rule engine | Accepted | 2026-11-09 |
| [0048](0048-stair-direction-from-dgm1-and-symbol-by-paper-width.md) | Stair direction from the DGM1, stair symbol by paper width | Accepted | 2026-11-09 |
| [0049](0049-allotment-gardens-out-of-bounds-in-every-state.md) | Allotment gardens (Kleingarten) are out of bounds in every state | Accepted | 2026-11-09 |
| [0050](0050-k5-template-at-0-25-m.md) | The Berlin K5 map is a WMS template at 0.25 m per pixel | Accepted | 2026-11-09 |
| [0051](0051-tree-cadastre-417-418-and-osm-tree-dedup.md) | Berlin trees from the tree cadastre: 417 or 418 by crown, OSM trees nearby dropped | Accepted | 2026-11-09 |
| [0052](0052-berlin-street-survey-only-for-candidates-and-green-cut-outs.md) | The Berlin street survey gives candidates and green cut-outs, never map objects | Accepted | 2026-11-09 |
| [0053](0053-survey-pieces-down-to-2-m-on-the-ground.md) | Survey candidates and cut pieces are kept down to 2 m on the ground | Accepted | 2026-11-09 |
| [0054](0054-street-furniture-on-the-schoolyard-only-curbs-on-sprint-maps.md) | Street furniture on schoolyard maps only, curbs on sprint maps only | Accepted | 2026-11-09 |
| [0055](0055-berlin-duplicates-registers-alkis-survey-osm.md) | Berlin duplicates: registers win, then ALKIS, then the survey, then OSM | Accepted | 2026-11-09 |
| [0056](0056-short-line-segments-joined-before-the-1-mm-limit.md) | Short line segments are joined before the 1 mm limit | Accepted | 2026-11-09 |
| [0057](0057-berlin-building-dates-from-the-2022-building-heights.md) | Berlin building dates come from the 2022 building heights layer | Accepted | 2026-11-09 |
| [0058](0058-berlin-layer-tag-and-the-freemapper-also-form.md) | Every Berlin candidate carries `berlin:layer`; `freemapper:also` names `<source>/<id>` | Accepted | 2026-11-09 |
| [0059](0059-project-files-never-name-paths.md) | Project files never name paths | Accepted | 2026-11-09 |
| [0060](0060-writes-never-follow-links.md) | Writes never follow links | Accepted | 2026-11-09 |
| [0061](0061-alkis-canopies-and-passages-in-every-state.md) | ALKIS canopies and passages in every state | Accepted | 2026-11-09 |
| [0062](0062-full-alkis-from-the-nas-wfs.md) | Full ALKIS from the NAS WFS, Brandenburg first | Accepted | 2026-11-09 |
| [0063](0063-adv-code-rules-and-a-shared-duplicate-rank.md) | AdV code rules for the states and one duplicate rank for every state | Accepted | 2026-11-09 |
| [0064](0064-nas-stairs-from-the-bottom-edge.md) | NAS stairs run up from their bottom edge | Accepted | 2026-11-09 |
| [0065](0065-city-tree-cadastres-through-one-reader-potsdam-first.md) | City tree cadastres through one reader, Potsdam first | Accepted | 2026-11-09 |
| [0066](0066-point-symbol-generalization.md) | Point symbols keep the norm's gap; dense tree groups become areas | Accepted, amended 2026-11-10, ADR 0069 | 2026-11-09 |
| [0067](0067-shared-crates-from-freemapper-core.md) | freemapper uses shared crates from freemapper-core | Accepted | 2026-11-09 |
| [0068](0068-overlapping-walls-fences-and-hedges.md) | Overlapping walls, fences and hedges keep the stronger line | Accepted | 2026-11-10 |
| [0069](0069-parks-as-open-land-and-the-walkable-area.md) | Parks are open land, and the walkable area lies under the sprint map | Accepted | 2026-11-09 |
| [0070](0070-osm-multipolygon-relations.md) | OSM multipolygon relations are read | Accepted | 2026-11-10 |
| [0071](0071-kerb-lines-without-tree-pit-notches.md) | Kerb lines of the street survey lose their tree pit notches | Accepted | 2026-11-10 |
| [0072](0072-building-passages-from-osm-are-522-candidates.md) | Building passages from OSM are 522 candidates | Accepted | 2026-11-10 |
| [0073](0073-access-restrictions-and-firm-gravel-from-osm.md) | Access restrictions and firm gravel from OSM | Accepted, amended ADR 0079 | 2026-11-10 |
| [0074](0074-control-sites-from-street-furniture.md) | Control sites from street furniture | Accepted | 2026-11-10 |
| [0075](0075-obvious-memorials-without-stolpersteine.md) | Obvious memorials from OSM, without Stolpersteine and plaques | Accepted, amended ADR 0076 | 2026-11-10 |
| [0076](0076-reachable-passages-and-points-in-buildings.md) | Passages must be reachable, and points inside buildings go | Accepted | 2026-11-10 |
| [0077](0077-berlin-survey-and-registers-on-sprint-maps.md) | Berlin survey and registers on sprint maps | Accepted | 2026-11-10 |
| [0078](0078-duplicate-areas-and-more-duplicate-kinds-by-rank.md) | Duplicate areas and more duplicate kinds, by rank | Accepted | 2026-11-10 |
| [0079](0079-firm-gravel-paths-are-map-objects-again.md) | Firm gravel paths are map objects again | Accepted, amends ADR 0073 | 2026-11-10 |
| [0080](0080-map-pdf-without-candidates-by-default.md) | The PDF is the map without candidates, the scale bar is optional | Accepted, amends ADR 0002, amended by ADR 0140 | 2026-11-10 |
| [0081](0081-pdf-source-block-shortened-when-needed.md) | The source block of the PDF is shortened when needed and can be switched to the credit line | Accepted, extends ADR 0080 | 2026-11-10 |
| [0082](0082-region-adapters-trait-and-manifests.md) | Region adapters: a trait, TOML manifests and adapter crates | Accepted | 2026-11-10 |
| [0083](0083-power-lines-pipelines-and-towers-from-osm.md) | Power lines, pipelines and towers from OSM | Accepted | 2026-11-10 |
| [0084](0084-map-area-checked-on-every-path.md) | The map area is checked on every path | Accepted | 2026-11-10 |
| [0085](0085-allowed-map-scales-per-kind.md) | Allowed map scales per kind | Superseded by 0246 | 2026-11-10 |
| [0086](0086-title-always-in-the-project-file.md) | The project file always holds a title | Accepted | 2026-11-10 |
| [0087](0087-berlin-fountains-from-register-survey-and-osm-once.md) | Berlin fountains from register, survey and OSM once | Accepted | 2026-11-10 |
| [0088](0088-osm-base-tiles-through-the-local-server.md) | OSM base tiles through the local server | Accepted | 2026-11-10 |
| [0089](0089-output-tested-against-the-suite-contract.md) | The output is tested against the suite contract | Accepted | 2026-11-10 |
| [0090](0090-create-the-map-from-the-browser-page.md) | Create the map from the browser page | Accepted | 2026-11-11 |
| [0091](0091-one-document-build-per-command.md) | One document build per command | Accepted | 2026-11-11 |
| [0092](0092-program-language.md) | Program language | Accepted | 2026-11-11 |
| [0093](0093-railways-from-osm.md) | Railways from OSM | Accepted | 2026-11-11 |
| [0094](0094-self-update-from-signed-releases.md) | Self-update from signed releases | Accepted | 2026-11-11 |
| [0095](0095-kinds-and-reserved-words-from-the-contract-crate.md) | Map kinds and reserved words come from the contract crate | Accepted | 2026-11-11 |
| [0096](0096-the-area-page-on-the-suite-frame.md) | The area page on the suite frame | Accepted | 2026-11-11 |
| [0097](0097-ticks-turn-and-lines-stop-at-ways.md) | Ticks turn the right way, lines stop at ways, points keep their gap to fences | Accepted, amended by ADR 0140 | 2026-11-11 |
| [0098](0098-paved-osm-ways-as-paved-lines.md) | Paved OSM ways are paved lines | Accepted | 2026-11-11 |
| [0099](0099-paved-areas-get-their-border.md) | Paved areas get their border | Accepted | 2026-11-11 |
| [0100](0100-content-profiles.md) | Content profiles decide what goes straight onto the map | Accepted | 2026-11-12 |
| [0101](0101-content-profiles-on-the-area-page.md) | Content profiles on the area page | Accepted | 2026-11-12 |
| [0102](0102-region-adapters-crates-trait-and-registry-as-built.md) | Region adapters, stages B and C: crates, trait and registry as built | Accepted | 2026-11-12 |
| [0103](0103-the-area-page-takes-the-regions-from-the-registry.md) | The area page and the texts take the regions from the registry | Accepted | 2026-11-12 |
| [0104](0104-terrain-candidates-from-the-dgm1.md) | Terrain candidates from the DGM1 | Accepted | 2026-11-12 |
| [0105](0105-vegetation-from-point-clouds.md) | Vegetation from point clouds | Accepted (analysis, the sources of Brandenburg, Berlin, North Rhine-Westphalia, Rhineland-Palatinate and Saarland, fetch, derive and export) | 2026-11-12 |
| [0106](0106-requests-go-to-public-addresses-and-declared-hosts.md) | Requests go to public addresses, and with a policy to declared hosts only | Accepted | 2026-11-12 |
| [0107](0107-adapter-manifests-format-1-as-built.md) | Adapter manifests, format 1, as built | Accepted | 2026-11-12 |
| [0108](0108-map-preview.md) | A preview of the map: file, live image and routes | Accepted | 2026-11-12 |
| [0109](0109-osm-stairs-are-stairway-candidates.md) | OSM stairs are stairway candidates | Accepted | 2026-11-12 |
| [0110](0110-a-person-can-allow-a-state-one-more-host.md) | A person can allow a built-in state one more host | Accepted | 2026-11-12 |
| [0111](0111-saarland-the-first-state-on-the-adapter-scheme.md) | Saarland, the first state on the adapter scheme, and what it needed | Accepted | 2026-11-12 |
| [0112](0112-the-adapter-check-reads-a-folder-and-asks-its-services.md) | The adapter check reads a folder and, when asked, its services | Accepted | 2026-11-12 |
| [0113](0113-the-mouth-of-the-elbe-is-split-at-the-line-of-equal-distance.md) | The mouth of the Elbe is split at the line of equal distance | Accepted | 2026-11-13 |
| [0114](0114-the-extra-layers-and-raster-templates-of-an-adapter.md) | The extra layers and raster templates of an adapter, as built | Accepted | 2026-11-13 |
| [0115](0115-the-map-assembly-reads-no-file.md) | The map assembly reads no file | Accepted | 2026-11-13 |
| [0116](0116-forest-map-kind.md) | Forest map kind | Accepted | 2026-11-13 |
| [0117](0117-permit-notes-from-national-sources.md) | Permit notes from national sources | Accepted | 2026-11-13 |
| [0118](0118-paper-and-symbol-measures-are-types.md) | Paper and symbol measures are types | Accepted | 2026-11-13 |
| [0119](0119-baden-wuerttemberg-ndom-on-the-terrain-and-alkis-by-code.md) | Baden-Württemberg: the nDOM1 on the terrain, and the ALKIS of the views by code | Accepted | 2026-11-13 |
| [0120](0120-permit-sources-of-region-adapters.md) | Permit sources of region adapters | Accepted | 2026-11-13 |
| [0121](0121-bremen-the-full-alkis-as-the-simplified-schema.md) | Bremen: the full ALKIS as the simplified schema, and grid points taken as cells | Accepted | 2026-11-13 |
| [0122](0122-a-sliver-is-measured-by-its-short-side.md) | A sliver is measured by its short side | Accepted | 2026-11-13 |
| [0123](0123-bavaria-the-cadastre-from-files.md) | Bavaria: the cadastre from files | Accepted | 2026-11-14 |
| [0124](0124-forest-administrations-in-the-permit-notes.md) | Forest administrations in the permit notes | Accepted | 2026-11-14 |
| [0125](0125-steep-forest-gets-10-m-contours.md) | A steep forest map gets contours every 10 m | Accepted | 2026-11-14 |
| [0126](0126-cliffs-on-the-forest-map-are-generalized.md) | Cliffs on the forest map are generalized | Accepted, amended by ADR 0140 and 0157 | 2026-11-14 |
| [0127](0127-permit-notes-follow-the-map-area.md) | Permit notes follow the map area | Accepted | 2026-11-14 |
| [0128](0128-bavaria-vegetation-from-the-point-clouds.md) | Bavaria: vegetation from the point clouds | Accepted | 2026-11-14 |
| [0129](0129-permit-notes-for-hamburg-water-protection-and-forest-functions.md) | Permit notes for Hamburg, water protection and forest functions | Accepted | 2026-11-14 |
| [0130](0130-permit-sources-as-tables.md) | Permit sources as tables of their layers | Accepted | 2026-11-14 |
| [0131](0131-permit-sources-from-shapefiles.md) | Permit sources from shapefiles of a whole state | Accepted | 2026-11-14 |
| [0132](0132-statewide-permit-files-in-the-cache.md) | Statewide permit files in the cache | Accepted | 2026-11-14 |
| [0133](0133-classified-roads-in-the-permit-notes.md) | Classified roads in the permit notes | Accepted | 2026-11-14 |
| [0134](0134-cliffs-on-the-sprint-map-and-the-terrain-for-every-map.md) | Cliffs on the sprint map, and the terrain for every map | Accepted, amended by ADR 0140 | 2026-11-14 |
| [0135](0135-bavaria-objects-from-the-basis-dlm.md) | Bavaria: objects from the ATKIS Basis-DLM | Accepted | 2026-11-14 |
| [0136](0136-vegetation-outlines-traced-on-a-blurred-raster.md) | Vegetation outlines traced on a blurred raster | Accepted | 2026-11-14 |
| [0137](0137-permit-notes-for-schleswig-holstein.md) | Permit notes for Schleswig-Holstein | Accepted | 2026-11-14 |
| [0138](0138-vegetation-green-shades-by-the-density-below-3-m.md) | Vegetation: the green shades follow the density below 3 m | Accepted | 2026-11-14 |
| [0139](0139-permit-notes-for-saxony-asked-at-points.md) | Permit notes for Saxony, asked at points | Accepted | 2026-11-15 |
| [0140](0140-the-training-map-is-a-product-of-its-own.md) | The training map is a product of its own | Accepted, amends ADR 0080, 0097, 0126 and 0134, amended by ADR 0150, 0151, 0156 and 0157 | 2026-11-15 |
| [0141](0141-bavaria-the-dom20-read-by-range.md) | Bavaria: the DOM20 read by range | Accepted | 2026-11-15 |
| [0142](0142-water-protection-areas-of-the-bfg.md) | Water protection areas of the BfG | Accepted | 2026-11-15 |
| [0143](0143-water-protection-zones-of-baden-wuerttemberg.md) | Water protection zones of Baden-Württemberg, with the authority in charge | Accepted | 2026-11-15 |
| [0144](0144-monuments-from-more-states.md) | Monuments from more states, and who looks after them | Accepted | 2026-11-15 |
| [0145](0145-monuments-of-schleswig-holstein-from-its-statewide-file.md) | Monuments of Schleswig-Holstein from its statewide file | Accepted | 2026-11-15 |
| [0146](0146-natural-monuments-and-protected-biotopes-of-the-states.md) | Natural monuments and protected biotopes of the states | Accepted | 2026-11-15 |
| [0147](0147-rhineland-palatinate-basis-dlm-in-the-shape-schema.md) | Rhineland-Palatinate: the landscape model in the AdV Shape schema | Accepted | 2026-11-15 |
| [0148](0148-permit-sources-from-arcgis-rest-services.md) | Permit sources from ArcGIS REST services | Accepted | 2026-11-15 |
| [0149](0149-hamburg-feinkartierung-a-set-that-brings-its-rules.md) | Hamburg's Feinkartierung, the first set of extra layers that brings its rules | Accepted | 2026-11-15 |
| [0150](0150-the-training-map-second-half.md) | The training map, second half | Accepted, amends ADR 0140; addendum 2026-11-16 (free line ends) | 2026-11-15 |
| [0151](0151-ticks-of-closed-and-enclosing-fences.md) | Ticks of closed and enclosing fences | Accepted, amends ADR 0140 | 2026-11-15 |
| [0152](0152-agpl-3.0-or-later.md) | AGPL-3.0-or-later | Accepted, supersedes ADR 0006 | 2026-11-15 |
| [0153](0153-narrow-openings-in-walls-and-fences-on-the-training-map.md) | Narrow openings in walls and fences on the training map | Accepted | 2026-11-15 |
| [0154](0154-cargo-deny.md) | cargo-deny checks the dependencies | Accepted | 2026-11-15 |
| [0155](0155-saarland-forest-roads-and-the-wire-class.md) | Saarland: the forest road network as candidates, and class 14 of the point cloud left out | Accepted | 2026-11-16 |
| [0156](0156-candidate-layers.md) | The candidates in seven layers | Accepted, amends ADR 0003, 0010 and 0140 | 2026-11-16 |
| [0157](0157-the-light-level-of-the-base-map.md) | The light level of the base map | Accepted, amends ADR 0126 and 0140 | 2026-11-16 |
| [0158](0158-fences-along-paved-areas-and-trees-in-forest.md) | Fences along paved areas, and single trees in the forest | Accepted | 2026-11-16 |
| [0159](0159-housekeeping-gates.md) | The repository checks its own housekeeping | Accepted | 2026-11-19 |
| [0160](0160-training-views.md) | Training views | Accepted | 2026-11-20 |
| [0161](0161-mutation-properties-sbom-complexity-nextest.md) | Mutation tests on the diff, property tests, nextest, SBOM and a complexity limit | Accepted | 2026-11-20 |
| [0162](0162-crate-layers-as-a-gate.md) | The crate layers are a gate | Accepted | 2026-11-20 |
| [0163](0163-test-count-and-budget.md) | The test count and the test budget are data | Accepted | 2026-11-20 |
| [0164](0164-poland-national-adapter-osm-first.md) | Poland: one national adapter, OSM first | Accepted, amends ADR 0082 | 2026-11-20 |
| [0165](0165-mutation-tests-on-a-random-part.md) | Mutation tests run on a random part of the diff | Accepted, amends ADR 0161 | 2026-11-20 |
| [0166](0166-findings-on-running-tests-and-mutation-tests.md) | Findings on running tests and mutation tests | Accepted, supplements ADR 0161 | 2026-11-20 |
| [0167](0167-poland-height-and-orthophoto-readers.md) | Poland: readers and warp for the national height model and orthophoto | Accepted, supplements ADR 0164 | 2026-11-20 |
| [0168](0168-polish-program-language.md) | Polish as a program language | Accepted, supplements ADR 0092 and ADR 0164 | 2026-11-21 |
| [0169](0169-more-program-languages.md) | More program languages | Accepted, supplements ADR 0168 | 2026-11-21 |
| [0170](0170-poland-rasters-from-gugik.md) | Poland gets its rasters from GUGiK, without a cadastre | Accepted, supplements ADR 0164 and 0167 | 2026-11-21 |
| [0171](0171-poland-cadastre-egib.md) | Poland takes buildings and land use from the cadastre EGiB | Accepted, supplements ADR 0164 and 0170 | 2026-11-21 |
| [0172](0172-readme-and-manual-in-german-and-english-only.md) | README and manual in German and English only | Accepted, supersedes a paragraph of ADR 0168 | 2026-11-21 |
| [0173](0173-faster-mutation-runs.md) | Faster mutation runs | Accepted, amends ADR 0165 | 2026-11-21 |
| [0174](0174-mutation-tests-do-not-block-merges.md) | Mutation tests do not block merges; a nightly run reports | Accepted, amends ADR 0161 and 0165; amended by ADR 0300 | 2026-11-21 |
| [0175](0175-poland-permit-notes.md) | Permit notes in Poland | Accepted, amends a paragraph of ADR 0171 | 2026-11-22 |
| [0176](0176-rounded-counts-in-the-badges.md) | Rounded counts in the badges | Accepted, amends ADR 0070 and 0163 | 2026-11-22 |
| [0177](0177-download-badge-counts-program-archives.md) | The download badge counts the program archives | Accepted, amends ADR 0070, 0163 and 0176 | 2026-11-22 |
| [0178](0178-poland-bdot10k-fallback.md) | BDOT10k fills where the Polish cadastre gives nothing | Accepted, completes ADR 0171 | 2026-11-22 |
| [0179](0179-page-pdf-embeds-arimo.md) | The page PDF embeds Arimo | Accepted, amends a paragraph of ADR 0164 | 2026-11-22 |
| [0180](0180-temporary-service-failures-are-asked-again.md) | A service that is down for a moment is asked again; if it stays down, the message says so | Accepted | 2026-11-22 |
| [0181](0181-poland-administrative-units-in-the-permit-notes.md) | Administrative units in the Polish permit notes | Accepted, completes ADR 0175 | 2026-11-22 |
| [0182](0182-issues-of-users-are-labelled.md) | Issues of users are labelled | Accepted | 2026-11-22 |
| [0183](0183-poland-gmina-as-a-contact-in-the-permit-notes.md) | The gmina as a contact in the Polish permit notes | Accepted, completes ADR 0175 and 0181 | 2026-11-22 |
| [0184](0184-poland-monument-register-in-the-permit-notes.md) | The register of monuments of the NID in the Polish permit notes | Accepted, completes ADR 0183 | 2026-11-22 |
| [0185](0185-adapters-probe-asks-each-service-once.md) | `adapters probe` asks each service once | Accepted | 2026-11-22 |
| [0186](0186-nightly-service-status-on-the-branch-status.md) | The nightly service status lives on the branch `status` | Accepted | 2026-11-22 |
| [0187](0187-poland-bdot10k-roads-and-paths-on-forest-maps.md) | BDOT10k roads and paths on forest maps | Accepted, extends ADR 0178 | 2026-11-22 |
| [0188](0188-a-folder-adapter-replaces-a-built-in-one.md) | A folder adapter replaces a built-in one | Accepted | 2026-11-22 |
| [0189](0189-permit-sources-as-manifest-data.md) | Permit sources as manifest data | Accepted | 2026-11-23 |
| [0190](0190-poland-archaeological-register-in-the-permit-notes.md) | The register of archaeological monuments of the NID in the Polish permit notes | Accepted, extends ADR 0184 | 2026-11-23 |
| [0191](0191-poland-monuments-of-history-in-the-permit-notes.md) | The Pomniki historii in the Polish permit notes | Accepted, extends ADR 0190 | 2026-11-23 |
| [0234](0234-redirect-to-http-on-the-same-host-over-https.md) | A redirect to `http` on the same host is asked over `https` | Accepted | 2026-12-04 |
| [0233](0233-native-window-with-cpui.md) | A native window for the area and the run, built with CPUI | Accepted | 2026-12-03 |
| [0232](0232-great-britain-councils.md) | British local authorities in the permit notes | Accepted | 2026-12-04 |
| [0231](0231-great-britain-terrain-source.md) | Great Britain terrain and OpenStreetMap integration | Accepted | 2026-12-03 |
| [0230](0230-austria-monuments-hint-without-a-source.md) | Austria: the monuments hint, without a source of positions | Accepted, extends ADR 0224 | 2026-11-30 |
| [0229](0229-austria-administrative-units-from-statistik-austria.md) | Austria: administrative units in the permit notes | Accepted, extends ADR 0224 and ADR 0181 | 2026-11-30 |
| [0228](0228-austria-buildings-from-the-geoserver-of-the-bev.md) | Austria: buildings from the GeoServer of the BEV | Accepted, extends ADR 0223 | 2026-11-30 |
| [0225](0225-switzerland-districts-in-the-permit-notes.md) | Permit notes in Switzerland: the districts | Accepted, extends ADR 0222 | 2026-11-30 |
| [0227](0227-maps-without-a-terrain-model.md) | Maps without a terrain model | Accepted, extends ADR 0203 and ADR 0226 | 2026-11-30 |
| [0226](0226-thuringia-adapter-without-height-data.md) | Thuringia: the adapter without height data | Accepted, extends ADR 0082 | 2026-11-30 |
| [0224](0224-austria-permit-notes-stage-a-protected-areas.md) | Austria: permit notes, stage A: protected areas | Accepted, extends ADR 0175, ADR 0201 and ADR 0218 | 2026-11-30 |
| [0223](0223-austria-buildings-from-the-services-of-tirol-and-vienna.md) | Austria: buildings from the services of Tirol and Vienna | Accepted, extends ADR 0215 and ADR 0206 | 2026-11-30 |
| [0222](0222-switzerland-administrative-units-and-cultural-property.md) | Permit notes in Switzerland, stage B: administrative units and cultural property | Accepted, extends ADR 0221 | 2026-11-30 |
| [0221](0221-switzerland-permit-notes.md) | Permit notes in Switzerland, stage A: protected areas | Accepted, extends ADR 0175 and ADR 0218 | 2026-11-30 |
| [0220](0220-swiss-rock-scree-and-boulders-are-map-objects.md) | Swiss rock, scree and boulders are map objects | Accepted, extends ADR 0210 | 2026-11-30 |
| [0219](0219-sweden-monuments-in-the-permit-notes.md) | Permit notes in Sweden, stage B: the monuments | Accepted, extends ADR 0218 | 2026-11-30 |
| [0218](0218-sweden-permit-notes.md) | Permit notes in Sweden, stage A: protected areas | Accepted, extends ADR 0175 and ADR 0201 | 2026-11-29 |
| [0217](0217-switzerland-includes-liechtenstein.md) | Switzerland: Liechtenstein belongs to the adapter | Accepted, extends ADR 0208 | 2026-11-30 |
| [0214](0214-closed-ground-from-the-mapper-tables.md) | Closed ground from the Mapper tables | Accepted, extends ADR 0073 | 2026-11-30 |
| [0213](0213-switzerland-point-clouds-converted-to-utm-32.md) | Switzerland: the point clouds, converted into UTM 32 | Accepted, extends ADR 0208 and ADR 0105 | 2026-11-30 |
| [0216](0216-austria-orthophoto-from-the-tiles-of-basemap-at.md) | Austria: the orthophoto from the tiles of basemap.at | Accepted, extends ADR 0215 | 2026-11-29 |
| [0215](0215-austria-one-national-adapter-with-bev-rasters.md) | Austria: one national adapter with the rasters of the BEV | Accepted, follows ADR 0164, ADR 0197 and ADR 0208 | 2026-11-29 |
| [0212](0212-passages-are-cut-out-of-their-buildings.md) | Passages are cut out of the buildings they lie in | Accepted, extends ADR 0076 and ADR 0078 | 2026-11-29 |
| [0211](0211-switzerland-buildings-from-swisstlm3d.md) | Switzerland: the buildings from swissTLM3D | Accepted, extends ADR 0209 | 2026-11-29 |
| [0210](0210-rock-scree-and-boulders-from-swisstlm3d.md) | Rock, scree and boulders from swissTLM3D as terrain candidates | Accepted, extends ADR 0209 | 2026-11-29 |
| [0209](0209-switzerland-land-cover-from-swisstlm3d.md) | Switzerland: the land cover from swissTLM3D | Accepted, extends ADR 0208 | 2026-11-29 |
| [0208](0208-switzerland-one-national-adapter-with-swisstopo-rasters.md) | Switzerland: one national adapter with the rasters of swisstopo | Accepted, follows ADR 0164, ADR 0197 and ADR 0206 | 2026-11-29 |
| [0207](0207-ways-and-streets-on-schoolyard-maps.md) | Ways and streets on schoolyard maps | Accepted, amends ADR 0073, ADR 0098 and ADR 0101 | 2026-11-28 |
| [0206](0206-buildings-from-openstreetmap-where-there-is-no-register.md) | Buildings from OpenStreetMap where there is no register | Accepted, narrows ADR 0204 | 2026-11-28 |
| [0205](0205-geopackage-reader-without-sqlite.md) | A GeoPackage reader without SQLite | Accepted | 2026-11-27 |
| [0204](0204-sweden-adapter-with-a-login.md) | Sweden: one national adapter with the terrain model, laser data and land cover of Lantmäteriet | Accepted | 2026-11-27 |
| [0203](0203-map-without-orthophoto.md) | A map without an orthophoto | Accepted | 2026-11-27 |
| [0202](0202-paper-frames.md) | Paper frames on the area page and as a template map | Accepted | 2026-11-27 |
| [0201](0201-czechia-permit-notes.md) | Permit notes in Czechia | Accepted, extends ADR 0175 and ADR 0197 | 2026-11-27 |
| [0200](0200-rock-faces-in-plan-shape.md) | Steep patches are rock faces in plan shape | Accepted, extends ADR 0198 and ADR 0199 | 2026-11-27 |
| [0199](0199-knolls-on-bare-rock-are-boulders.md) | A knoll on bare rock is a boulder | Accepted, extends ADR 0104 and ADR 0198 | 2026-11-26 |
| [0198](0198-steepness-threshold-of-banks-and-cliffs.md) | The steepness threshold of banks and cliffs is a setting | Accepted, extends ADR 0134 | 2026-11-26 |
| [0197](0197-czechia-one-national-adapter.md) | Czechia: one national adapter with the rasters and the cadastre of ČÚZK | Accepted, follows ADR 0164 | 2026-11-26 |
| [0196](0196-export-of-a-built-in-adapter.md) | Export of a built-in adapter and the guide to replacing it | Accepted, extends ADR 0188 and ADR 0189 | 2026-11-25 |
| [0195](0195-poland-building-kinds-in-words.md) | Building kinds that the Polish register sends in words | Accepted, extends ADR 0171 | 2026-11-24 |
| [0194](0194-poland-cemeteries-on-bi-parcels-from-bdot10k.md) | Cemeteries on `Bi` parcels from BDOT10k | Accepted, extends ADR 0192 | 2026-11-24 |
| [0193](0193-poland-every-gmina-in-the-permit-hints.md) | Every gmina of the map area in the Polish permit hints | Accepted, extends ADR 0183 | 2026-11-24 |
| [0192](0192-poland-recreation-land-bz-and-other-built-up-bi.md) | Recreation land (`Bz`) and other built-up land (`Bi`) in the Polish land use | Accepted, extends ADR 0171 | 2026-11-24 |
| [0333](0333-english-first.md) | English is the first language of the repositories and the website | Accepted | 2027-01-01 |
| [0335](0335-a-check-frame-for-region-boxes.md) | A check frame for region boxes | Accepted | 2027-01-01 |
| [0336](0336-one-run-over-cache-tiles.md) | One run over the cache tiles of the point clouds | Accepted | 2027-01-01 |
| [0337](0337-region-box-type.md) | The region box has its own type | Accepted | 2027-01-01 |
| [0338](0338-south-tyrol-from-the-province.md) | South Tyrol from the WCS and the WMS of the province | Accepted | 2027-01-01 |
| [0339](0339-an-adapter-brings-what-is-its-own.md) | An adapter brings its names, its cadastre label and its messages | Accepted | 2027-01-01 |
| [0340](0340-the-nztm-frame.md) | A check frame for New Zealand | Accepted, extends ADR 0335 | 2027-01-01 |
| [0341](0341-an-adapter-writes-its-hints.md) | An adapter writes the hints of its country | Accepted, extends ADR 0339 | 2027-01-02 |
| [0342](0342-an-adapter-declares-its-kinds-of-protected-object.md) | An adapter declares its kinds of protected object | Accepted, extends ADR 0341 | 2027-01-02 |
| [0343](0343-a-permit-source-can-be-a-table-of-layers.md) | A permit source can be a table of layers | Accepted | 2027-01-02 |
| [0344](0344-a-code-adapter-declares-the-addresses-it-asks.md) | A code adapter declares the addresses it asks | Accepted, extends ADR 0186 | 2027-01-02 |
| [0345](0345-wallonia-pinned-globalsign-anchors.md) | Wallonia: pinned GlobalSign anchors for one host | Accepted, follows ADR 0023 | 2027-01-02 |
| [0346](0346-sprint-maps-get-2-5-m-contours.md) | Sprint maps get 2.5 m contours | Accepted, changes the sprint interval of ADR 0116 | 2027-01-02 |
| [0347](0347-more-patience-with-a-busy-or-failing-service.md) | More patience with a busy or failing service | Accepted, extends ADR 0186 | 2027-01-02 |
| [0348](0348-south-tyrol-permit-notes-from-the-wfs-of-the-province.md) | South Tyrol: permit notes from the WFS of the province | Accepted, extends ADR 0338 | 2027-01-02 |
