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

Not verified: rate limits, DSM flight year and nodata.

## Laser points (checked 2026-12-30)

- One list request per 1 km sheet (`andmetyyp=lidar_laz_tava`) names the files of all three types with their sizes; each
  link carries its own `andmetyyp`. A sheet without files says "File not found"; a file the sheet does not have answers
  with that list again (status 200, HTML). A number outside the sheet grid answers with an error box ("Viga: …").
- `tava`: the regular flights, in spring without leaves (GPS time of sheet 459644: 2023-04-20), about every four
  years. The newest year of 14 sheets across the country was 2021 to 2024, 13 to 62 MB each. Files up to 2015 are
  sparse (1 to 2 MB). `mets`: summer flights with leaves (459644: 2021-06-03), thinner. `madal`: low flights over
  towns, 180 to 320 MB, flight season not checked.
- LAS 1.4, point format 8 with extra bytes, CRS L-EST97 with heights EH2000 (the `mets` file of 2021 says EVRF2007),
  GPS time as adjusted standard time.
- Classes of 459644_2023_tava (3.9 million points): 1 unclassified (10 %, from the ground to the crowns), 2 ground
  (38 %), 5 high vegetation (50 %, only from 0.8 m up), 6 building, 7 low noise, 9 water, 17 bridge deck, 18 high noise.
- Vertical datum: ground points less the 1 m DTM (sheet 54543), 88,000 samples: median 0.004 m, 5th and 95th
  percentile -0.10 and 0.11 m. No shift is applied.
- Near infrared can be zero; `las` then reads none (`laz_move` puts the zero back).

The portal writes exact black (0, 0, 0) where a sheet was not flown: the built-up sheet 459644 of 2024 is black over a
third (checked 2026-12-31). freemapper takes black as no photo and fills it from the sheet of 5 km.

The built-up sheets of 2016 (444678, checked 2026-12-31) name no code: GeoKey 3072 is 32767 and the Lambert
parameters of L-EST97 are written out. freemapper reads them when every parameter matches.

A built-up sheet can be much older than the countrywide one (Taevaskoja: 2016 against 2025). When it is more than three
years older, freemapper takes the sheet of 5 km (ADR 0321), so the list of the sheet of 5 km is read for every area.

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


## Permit notes (checked 2026-12-31, ADR 0323)

All on `https://gsavalik.envir.ee/geoserver/wfs`, GeoJSON, box latitude first:

| What | Layers | Keys read | Licence |
|---|---|---|---|
| Natura 2000 | `eelis:kr_loodusala`, `eelis:kr_linnuala` | `nimi` | CC BY 4.0 (EELIS) |
| Protected areas and objects | `eelis:kr_kaitseala`, `kr_hoiuala`, `kr_yksikobjektid`, `kr_kohalik_objekt` | `nimi` | CC BY 4.0 (EELIS) |
| Monuments | `muinsuskaitse:kpo_malestised` | `tyyp_nimi`, `vk_registrinumber` | open data licence of the Board |
| Municipalities | `ehak:omavalitsuste_piirid` | `omavalitsus`, `ehak_kood`, `maakond`, `maakond_kood` | open data licence of the Board |

`muinsuskaitse:kpo_kaitsevoondid` holds the protection zones and is not read.
