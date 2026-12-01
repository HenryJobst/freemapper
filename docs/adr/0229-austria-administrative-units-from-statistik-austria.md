# 0229. Austria: administrative units in the permit notes

Date: 2026-11-30
Status: Accepted, extends ADR 0224 and ADR 0181

## Context

The permit notes of Austria (ADR 0224) name the protected areas but not the administrative units the map area lies
in: the state (Bundesland), the political district (Bezirk) and the municipality (Gemeinde). Those are the offices a
person asks for a permit (the district administrative authority, the municipality, the state government), and the
notes of Poland, Czechia and Switzerland name them in a section of their own (ADR 0181, 0201, 0223). The BEV, which
the adapter uses for the rasters (ADR 0215), has no open service of the boundaries that answers a box: its GeoServer
WFS is switched off ("Service GeoServer Enterprise WFS is disabled", probed on 30 November 2026), the download
directory is closed and the boundaries come as files of the whole country. Statistik Austria runs an open WFS of the
regional divisions.

## What the service does

Probed by hand on 30 November 2026, without a login, over https. The portal of Statistik Austria
(`data.statistik.gv.at`, dataset "Gemeinden", "Politische Bezirke", "NUTS 2") names the licence Creative Commons
Namensnennung 4.0 International and asks for the source "Datenquelle: Statistik Austria - data.statistik.gv.at".

- **WFS 1.0.0** at `https://www.statistik.at/gs-open/GEODATA/ows` (`www.statistik.gv.at` redirects there).
  `outputFormat=application/json`, `srsName=EPSG:4326`, `bbox=minLon,minLat,maxLon,maxLat,EPSG:4326`: the box with
  longitude first, unlike the service of the Umweltbundesamt (ADR 0224). The answer has longitude first and four
  decimals (about 10 m).
- **The layers carry their date**: `GEODATA:STATISTIK_AUSTRIA_GEM_20260101` (municipalities),
  `STATISTIK_AUSTRIA_POLBEZ_20260101` (political districts), `STATISTIK_AUSTRIA_NUTS2_20260101` (the states: the
  NUTS 2 units are the nine states). There is one set for each 1 January back to 2011; the properties are `g_id` and
  `g_name` (Innsbruck: `70101`, `Innsbruck`; district `701`, `Innsbruck-Stadt`; state `AT33`, `Tirol`).
- **A layer the service does not know** (the one of next year) is answered with an XML `ServiceException`, HTTP 200.
  A box outside Austria is answered with an empty `FeatureCollection`.
- **In Vienna** the layer of the municipalities holds the 23 districts of the city ("Wien-Innere Stadt", key 90101),
  not the city; the layer of the political districts holds the city as one.
- **Sizes** for a box of 3 km × 3.3 km north of Innsbruck: 0.09 MB for the municipalities, 0.96 MB for the districts
  and 1.7 MB for the state, because the shapes are not generalised. The answer is read up to 50 MiB.

## Decision

- **A second adapter source, `statistik-austria`**, in `crates/adapters/at/src/boundaries.rs`, host `www.statistik.at`
  (joins the hosts of the adapter), section `AdminUnits`, three layers: `bundeslaender`, `bezirke`, `gemeinden`, the
  levels `Region`, `County` and `Municipality`.
- **The year is asked, not stored.** The source asks the layers of this year and, where the service answers
  something that is no GeoJSON, those of the year before: a new set appears on 1 January and the service may be late.
  Each layer is asked once a year; a server error or a timeout stops the fetch after the usual tries, as with the
  other sources.
- **What is stored**: the shape, the name with `Bundesland`, `Bezirk` or `Gemeinde` before it, as the Swiss source does,
  and the code of the service (`g_id`). The id of the feature and the date stay out.
- **The credit line** "Datenquelle: Statistik Austria - data.statistik.gv.at (CC BY 4.0)".
- **No new hint, no new text key.** The section of the administrative units exists (ADR 0181); the names are proper
  names, the same in all 21 languages.
- **The offices stay out.** The notes name the units but do not say which office of a municipality or a district is
  in charge: that differs by state and no source was read for it.
- **Fixtures** (`crates/adapters/at/tests/fixtures/permits/`) are synthetic: the names and keys of the service with
  squares in place of shapes.

## Not built

- **The Vienna city itself as a municipality.** The municipality layer gives the districts; the district layer gives
  "Wien". The notes show both, which is what a person in Vienna asks (the magistrate and the district office).
- **Cadastral municipalities** (Katastralgemeinden) of the BEV: no open service that answers a box was found.
- **The statutory cities as a district.** The layer holds them as districts ("Innsbruck-Stadt"); nothing is added.
