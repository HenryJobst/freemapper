# ADR 0313: A map is measured and placed by its own ground

Date: 2026-12-31

Status: Accepted, extends ADR 0164

## Context

The boundaries of the regions are kept in EPSG:25833, so the box around a map area in zone 33
names its region. A map is drawn in the zone of its region, and far from 15° east that zone is
turned and stretched against zone 33: by about 6° in Cologne, 12° in Madrid, 15° in Porto and 17° in Belfast. The box in
zone 33 around a square map is then larger than the map and holds four corners the map does not
cover.

`check_area` used that box for three more questions (GitLab issue 32, review of 2026-12-30). A
test confirmed each:

- **The size.** A map of 3900 m per side measured 4744 m in Madrid, 4830 m in Edinburgh, 5045 m
  in Porto and 5320 m in Las Palmas and was refused, with those sides in the message. The largest
  square that passed was about 3290 m in Madrid and 2930 m in Las Palmas, by the same factors.
  The check in the map's CRS that followed was the right one.
- **The border.** A map of 3900 m east of Elvas in Portugal ends 327 m short of Spain. Its box
  in zone 33 reaches about 500 m further on each side, so the map was refused as lying on both
  sides of a border.
- **The warning.** A German map at Gangelt, drawn in zone 32, ends 179 m short of the
  Netherlands and got the warning that part of it lies abroad.

## Decision

- **The size is judged in the map's CRS only.** `check_area` no longer measures. Every caller
  passes the box in the map's CRS to `check_size`; the estimate of the download and the list of
  manual raster files, which relied on `check_area`, do so now. `AreaTooLarge` and the memory the
  orthophoto needs are those of the map.
- **A border is judged by the ground of the map.** `map_ground` turns the box of the map in its
  own CRS into zone 33, each side in eight steps, because a straight line of one zone is a
  slight curve in another. `check_area` takes this ground beside the box: the box names the
  region, the ground decides whether the map leaves the coverage or lies on another country
  (`ground_reaches_beyond_coverage_in`, `ground_overlaps_in`).
- **The warning for a map centred in Germany** with a strip abroad takes the same ground.

In zone 33 the ground is the box, so nothing changes there.

## Alternatives

- Judging by the polygon of the map area. The rasters and the cadastre are fetched for the box
  of the map plus its buffer, so the box is what must lie in one country.
- Keeping the boundaries in the zone of each region. Every question about two regions would
  then need a common grid again.

## Consequences

- The promise of 4000 m per side holds in every supported country, as `AGENTS.md` and the manual
  say. Maps that were refused in Spain, Portugal, France, Great Britain, Northern Ireland, the
  Benelux, Norway, Finland and the west of Germany for their size, or abroad for a border they
  do not reach, are made now.
- Which region a map belongs to, which regions its cadastre asks and which tiles it reads are
  still decided by the box in zone 33. A map can ask a neighbouring service for a strip it does
  not cover; that costs a request and changes no map.
