# 0228. Austria: buildings from the GeoServer of the BEV

Date: 2026-11-30
Status: Accepted, extends ADR 0223

## Context

ADR 0223 takes the buildings of Tirol and Vienna from the services of the two states and leaves the rest of the country
to OpenStreetMap. The BEV has the footprints of the whole country ("DLM Bauwerke", layer `BWK_8100_BAUWERK_F`, CC BY
4.0), but ADR 0223 knew them only as a 2.6 GB GeoPackage without a spatial index whose rows are not sorted by place
(every block of 20 000 rows spans almost the whole country) and whose CRS (EPSG:31255) needs a datum transformation.
Reading it for one map would have meant the whole file once and a cache of 0.4 to 0.9 GB.

Measured on 30 November 2026: the GeoServer of the BEV (`data.bev.gv.at/geoserver/BEVdataDLM/wms`) answers a `GetMap`
of that layer as GeoJSON (`format=application/json;type=geojson`), without a key, in any CRS the server knows, among
them EPSG:25832 and EPSG:25833 (it reprojects), with all 30 columns of the GeoPackage. The WFS of the same server is
switched off. A window of 0.8 km by 0.7 km took 0.9 s and 0.7 MB (591 footprints), one of 15 km by 17 km 12 s and 34 MB
(32 649), one square kilometre of the old town of Innsbruck about 0.5 MB. The renderer leaves out footprints that touch
the edge of a window, more of them the larger `width` is; there is no limit on the number of features.

Compared with OpenStreetMap on windows of about 3 km by 3 km (footprints with a footprint of the other source within
10 m, 15 m in Innsbruck and Salzburg; the Geofabrik extract of 29 November 2026):

| Place | BEV | OSM | BEV with OSM near | OSM with BEV near |
|---|---|---|---|---|
| Innsbruck | 6 479 | 7 000 | 92 % | 86 % |
| Salzburg | 7 269 | 6 258 | 89 % | 91 % |
| Dornbirn | 8 041 | 8 857 | 99 % | 99 % |
| Klagenfurt | 7 655 | 7 438 | 98 % | 99 % |
| Tamsweg | 2 162 | 1 925 | 98 % | 98 % |
| Hinterstoder | 745 | 689 | 98 % | 97 % |
| Bregenzerwald | 801 | 567 | 88 % | 97 % |

In towns the two are close (OpenStreetMap splits more buildings into parts); in the country the BEV has up to 40 %
more (Bregenzerwald), nearly every OSM building has a BEV footprint beside it.

## Decision

- **The BEV has the buildings of every map area that no state service covers** (`Service::Bev`). The map area is asked
  in squares of at most 4 km, grown by 200 m on every side, each square again by 200 m (`bev_windows`), so that the
  footprints the renderer drops at an edge come with the next window; the answers are put together by the `id` of the
  feature. The request asks for the CRS of the map (EPSG:25832 or 25833), so no coordinate is transformed. A record
  the BEV marked deleted (`DEL_FLAG` `Ja`) is left out.
- **No building comes from OpenStreetMap while a service answers** in Austria: `buildings_from_osm()` and
  `buildings_from_osm_in()` answer `false`. The Tirol and Vienna services keep their place where an area lies wholly inside the state with a
  margin of 1 km (ADR 0223); the BEV supplies everything else, near a state border too, so a map still takes one source
  as a whole. OpenStreetMap stays the source of paths and land use.
- **Dissolve and ids.** The footprints are dissolved as those of the states (`dissolve`); the ids are `ATBV<n>`. The
  heights and the address register number of the BEV are not kept: the engine uses none of them, and OSM buildings
  carry no `funktion` either.
- **Failure: OSM stands in, with a warning.** `RegionAdapter::buildings_fall_back_to_osm()` (default `false`; Austria
  `true`) lets the engine choose the source after the request instead of before it
  (`fetch_buildings_or_fall_back`). When the service of the buildings (the BEV, Tirol or Vienna) does not answer after
  the usual retries (no connection, a server error, an answer that is too large, an address that does not exist) or,
  offline, nothing is stored, the fetch says `warning: the BEV/Tirol/Wien buildings could not be read (…); the buildings
  come from OpenStreetMap instead`, keeps the file of the buildings (an empty one if there is none) and has the fetch of
  the OSM extract store its `building` ways and relations as the buildings of the project (ADR 0206). A refusal of the
  host policy, a full disk and a stop are not a failure of the service: they stay errors. The next online run asks the
  service again and replaces the OSM buildings with its own. A German state has no fallback: a missing cadastre is an
  error there.
- **Estimate.** `estimate_download` names "BEV buildings (DLM)" with 0.5 MB per km² of the map.
- **Credit.** The line `© BEV (CC BY 4.0)` that a project with the terrain model of the BEV carries already names
  the source of the buildings, so no line is added. The host `data.bev.gv.at` is already one of the adapter's hosts.

## Consequences

- A map anywhere in Austria has footprints of an official source, including the country, where OpenStreetMap lacks up
  to 40 % of the buildings.
- A map asks the server of the BEV for one window (up to 3.6 km on a side) or for a few, one after the other: 2 km by
  2 km is one request of about 2 MB in a town, 10 km by 10 km nine requests.
- The BEV layer holds block footprints of the building shell (LoD1) from the cadastre and the aerial survey: sheds
  and carports of a plot are less complete in towns than in OpenStreetMap, which is why Innsbruck and Salzburg show
  86 to 92 % in one direction.
- A map in Austria is possible while the BEV is down, with the OSM buildings and a warning; the buildings of such a map
  differ from those of a later run, so a printed map is made after the warning has gone.
- Open: the newer release of the GeoPackage (the server shows the current state, the file the one of 25 March 2025).

Addendum 2026-12-25: official buildings stored for the same area stay when the service is down, with a warning that
names their date; the OSM buildings stand in only where none are stored.

Source: `docs/regions/austria-reference.md`.
