# Estonia: sources (checked 2026-12-30)

Land and Spatial Development Board. No login, no key. All data EPSG:3301 (L-EST97).

Download: `https://geoportaal.maaruum.ee/index.php?lang_id=2&plugin_act=otsing&page_id=<P>&andmetyyp=<T>&kaardiruut=<SHEET>&dl=1&f=<FILE>`.
Without `dl=1&f=` it lists the files of the sheet. Errors come as HTML with status 200/206: check magic bytes.

Sheets (E, N in metres, integer division):

- 1 km: `{N//1000-6000}{E//1000}` (Tartu 474659)
- 5 km: `{N//100000-59}{E//100000-2}{N//10000%10}{E//10000%10}{1+(E%10000>=5000)+2*(N%10000>=5000)}` (Tartu 54752)

| Data | page_id / andmetyyp | Sheet | File | Size |
|---|---|---|---|---|
| DTM 1 m (tiled Float32 GeoTIFF, range) | 664 / `dem_1m_geotiff` | 5 km | `{s}_dtm_1m.tif` | 70-77 MB |
| DSM 1 m (striped) | 664 / `ndsm_abs_1m_geotiff` | 1 km | `{s}_dsm_1m.tif` | 3.8 MB |
| Orthophoto 0.2 m (ZIP, JPEG-in-TIFF) | 662 / `ortofoto_eesti_rgb` | 5 km | `{s}_OF_RGB_GeoTIFF_{date}.zip` | 170-350 MB |
| Orthophoto 0.1 m, built-up areas | 662 / `ortofoto_asulad_rgb` | 1 km | same | 20-55 MB |
| LAZ | 664 / `lidar_laz_tava` | 1 km | `{s}_{year}_{tava,madal,mets}.laz` | 10-36 MB (madal 180-320) |

Buildings and land cover: WFS 2.0.0 `https://gsavalik.envir.ee/geoserver/etak/wfs` (`etak:e_401_hoone_ka`,
`e_301`..`e_307` land cover, `e_201`..`e_206` water, `e_501_tee_*` roads, `e_405_piire_j` fences);
`outputFormat=application/json` works; limit 5000 per query (paging with `startIndex` and `sortBy=etak_id` works). The photo WMS is watermarked, do not use it.

Licence: <https://geoportaal.maaruum.ee/opendata-licence> (2025-01-01): derivatives and redistribution allowed;
name the licensor, data title and date; pass the licence link on.

Not verified: rate limits, vertical datum, DSM flight year and nodata, LAZ classes, sheets at coast and border.

## Build notes

Model the crate on `crates/adapters/fi`; GeoTIFF range reading as in `at`; maps in UTM 35N; LEST-97 (LCC)
projection has to be written in the adapter. Registration: root and freemapper `Cargo.toml`,
`adapters/mod.rs`, `Country::Ee` in `adapter-api/src/info.rs`, `project.rs` `cadastre_name`,
`scripts/check.sh` layers, `note.rs` `EMITTING_CRATES`, adapter count tests in freemapper and freemapper-cli.

## Built in stage 1 (ADR 0304)

- The WFS gives the objects in the CRS asked for (`srsName=urn:ogc:def:crs:EPSG::25835`), so the adapter does not
  reproject them.
- A range request for a sheet that does not exist answers `206` with `text/html`. The list page of a sheet without
  files says "Map sheet not found."
- The orthophoto TIFF in the ZIP is JPEG compressed (tables in the `JPEGTables` tag), pixel is area, EPSG 3301.

