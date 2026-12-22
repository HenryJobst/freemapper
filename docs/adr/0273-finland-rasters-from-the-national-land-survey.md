# ADR 0273: Finland, terrain and orthophoto from the National Land Survey

Status: Accepted, 2026-12-22. Source: [docs/regions/finland-reference.md](../regions/finland-reference.md), checked
against the live services on 2026-12-22. Stage 1 of [the plan](../superpowers/plans/2026-12-22-finland.md).

## Context

The National Land Survey of Finland (Maanmittauslaitos, NLS) publishes its terrain model of 2 m, its orthophoto and
its topographic database as open data (CC BY 4.0), but every interface asks for a free API key made in the service
My Account. Finland lies in ETRS-TM35FIN (EPSG:3067), which is the projection of UTM zone 35 (EPSG:25835); the
georef library knew zones 28 to 34 only.

## Decision

- freemapper-core v0.49.0 adds `Crs::Utm35` and `Crs::Utm36`. `Crs::for_position` never picks them, so maps at the
  eastern border of Poland keep zone 34; the Finnish adapter names its zone itself. The OCAD grid codes follow the
  existing rule, zone minus 25: 8010 and 8011.
- A new adapter `finland` (`crates/adapters/fi`, `Country::Fi`), one map CRS, `Utm35`, for the whole country. In
  the east and in the south-west a map lies in zone 35 though zone 36 or 34 would be closer; the scale error stays
  under 0.2 %.
- The key comes from `FREEMAPPER_FI_TOKEN` and is held as a `Password`. A `KeyedFetcher` adds `api-key=` just before
  a request goes out and removes it from errors and answers (the 404 page of the service repeats the address). The
  recording fetcher refuses an address with `api-key` in its query.
- The file service is a job service (OGC API Processes): a JSON request starts `korkeusmalli_2m_bbox`, the job is
  polled until it is `successful`, and its results name a GeoTIFF of 2 m cells in EPSG:3067 that needs no key to
  download. `Fetcher` gets the method `post_json` for it (default: not found), carried through the policy, the cancel
  check and the HTTP fetcher. The model is read onto the 1 m grid of the area by bilinear interpolation that leaves
  cells without a height out of the mean. A box larger than 100 km² is refused.
- Orthophoto from the open WMTS, layer `ortokuva`, tile matrix set `ETRS-TM35FIN`, whose zoom 15 has 0.25 m pixels
  on the grid of the map, so the tiles are joined and cut without a warp. At most 1600 tiles per map: a larger area
  uses a coarser zoom.
- The NLS publishes no surface model: it is reported as unavailable, and there is no nDSM until the point clouds
  (stage 3).
- The outline is the boundary relation of OpenStreetMap (54224), 981 points, territorial waters and Åland included.
- Buildings, land use and paths from the OpenStreetMap extract of Geofabrik (`europe/finland`, 780 MB) until the
  topographic database is read (stage 2).

## Consequences

- Without a key a Finnish run stops at the orthophoto with the message that names `FREEMAPPER_FI_TOKEN`.
- The credit line is "Sisältää Maanmittauslaitoksen aineistoa (CC BY 4.0)"; the NLS has not confirmed the wording.
- The open tile service is meant for small use; a map of several square kilometres asks for 400 to 1600 tiles.
- Open: buildings and land use of the topographic database, the point clouds, the permit notes, the examples.
