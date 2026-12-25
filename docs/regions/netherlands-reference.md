# Netherlands: reference of the PDOK services

Probed live on 2026-12-20. No key, no login, only https. PDOK (Publieke Dienstverlening Op de
Kaart, run by Kadaster for the Dutch government) serves every product below. The rasters
and the BAG answer in **EPSG:25831** (ETRS89 / UTM 31N) as well as in RD New (EPSG:28992), so the adapter asks for the CRS
of the map. The BGT answers in degrees, and the point clouds lie in RD New, which the adapter converts itself (`rd.rs`).

## Licence

| Product | Licence | Where it is stated |
|---|---|---|
| AHN (terrain and surface model) | CC0 1.0 | `AccessConstraints` of the WCS: `otherRestrictions; Geen beperkingen; http://creativecommons.org/publicdomain/zero/1.0/deed.nl`, `Fees` `NONE` |
| BAG (buildings) | CC0 1.0 | `AccessConstraints` of the WFS: `https://creativecommons.org/publicdomain/zero/1.0/deed.nl`, `Fees` `none` |
| BGT (large-scale topography) | CC0 1.0 | PDOK dataset page of the BGT; the OGC API names no constraint |
| Aerial photographs (Beeldmateriaal Nederland) | `Fees` `None`, `AccessConstraints` `None` in the WMS | the metadata record (`uuid=bc9b2d88-9d6b-46c9-ad0e-23f0b7da657c`) names the terms; read on 2026-12-20: “Geen beperkingen”, credit “Beeldmateriaal.nl” required |

- Credit (CC0 asks for none; named anyway): `Bron: PDOK (Kadaster, Rijkswaterstaat, Beeldmateriaal Nederland)`.
- OpenStreetMap: ODbL, added by freemapper as for every region.

## Services (all probed)

| Product | Service | Notes |
|---|---|---|
| Terrain model AHN DTM | WCS `https://service.pdok.nl/rws/ahn/wcs/v1_0`, coverage `dtm_05m` | WCS 2.0.1; Float32 GeoTIFF (`format=image/tiff`, deflate); 0.5 m grid in RD New, extent x 10000 to 280000, y 306250 to 618750; `subsettingcrs` and `outputcrs` `http://www.opengis.net/def/crs/EPSG/0/25831` work; `scalesize=x(200),y(200)` on a 200 m box gives a 1 m grid |
| Surface model AHN DSM | same WCS, coverage `dsm_05m` | same interface; gives the nDSM with the DTM |
| Orthophoto | WMS `https://service.pdok.nl/hwh/luchtfotorgb/wms/v1_0`, layers `Actueel_orthoHR` (8 cm), `Actueel_ortho25` (25 cm), and `<year>_orthoHR` / `<year>_ortho25` | WMS 1.3.0; `crs=EPSG:25831` works; `MaxWidth` and `MaxHeight` 2500; JPEG |
| Buildings BAG | WFS `https://service.pdok.nl/lv/bag/wfs/v2_0`, type `bag:pand` | WFS 2.0.0, `outputFormat=application/json`, `srsName=EPSG:25831` works; properties `identificatie`, `bouwjaar`, `status`, `gebruiksdoel` (comma list), `oppervlakte_min`, `oppervlakte_max`, `aantal_verblijfsobjecten` |
| Land use and paths BGT | OGC API Features `https://api.pdok.nl/lv/bgt/ogc/v1` (links point to `https://api.pdok.nl/kadaster/bgt/ogc/v1`) | collections `wegdeel`, `onbegroeidterreindeel`, `begroeidterreindeel`, `waterdeel`, `ondersteunendwegdeel`, `spoor`, `pand`, `overigbouwwerk`, `scheiding_lijn`, `scheiding_vlak`, `straatmeubilair` and more; `?f=json&limit=&bbox=` in WGS 84 degrees; `next` link with a `cursor`; `wegdeel` has `functie` (`voetpad`, …) and `fysiek_voorkomen` (`open verharding`, …) |
| OSM | `https://download.geofabrik.de/europe/netherlands-latest.osm.pbf` | 301 then 307 to a dated file, 1.4 GB |
| Point clouds AHN (not on PDOK) | `https://basisdata.nl/hwh-ahn/AHN_POTREE/<AHN5\|AHN4_N\|AHN4_S\|AHN3\|AHN2>/pointclouds/{metadata.json,hierarchy.bin,octree.bin}` | every file answers `307` to `https://fsn1.your-objectstorage.com/hwh-ahn/AHN_POTREE/…`; `Range` works on both; Potree 2.0, Brotli nodes, RD New (EPSG:28992); a node of 200 m or less holds the full density and shows where a cloud was flown (AHN5 only in the west so far, AHN4 north and south meet near y = 468 750); classes 1, 2, 6, 9, 14, 26; AHN data are CC0 (ADR 0265) |

Hosts to name: `service.pdok.nl`, `api.pdok.nl`, `basisdata.nl`, `fsn1.your-objectstorage.com` (the target of the
redirects of `basisdata.nl`), `download.geofabrik.de`.

## Checked with a request

- WCS `dtm_05m`, 200 m × 200 m at UTM 31 (640600, 5772600) in Utrecht, with `outputcrs` 25831: 200, `image/tiff`, 330 KB; with `scalesize` 200 × 200: 94 KB.
- WMS `Actueel_orthoHR`, the same square, 1000 × 1000 px, EPSG:25831: JPEG, 271 KB.
- WFS `bag:pand`, the same square, `srsName=EPSG:25831`: GeoJSON in 25831, 200.
- BGT `wegdeel`, a box in degrees: GeoJSON with `functie` and `fysiek_voorkomen`.

## What this means for the build

- **One host family, one licence, no sheet index**: PDOK mosaics the whole country. No tile reader, no warp.
- The map lies in `Crs::Utm31` (EPSG:25831) for the whole country. The east (Twente, Limburg) lies in zone 32; zone 31 stays valid there (scale error under 0.04 %).
- The BAG `pand` is the building footprint; its `gebruiksdoel` says what it is used for. The BGT adds land use (`begroeidterreindeel`, `onbegroeidterreindeel`, `waterdeel`) and paths (`wegdeel` with `functie`), so a sprint map gets more from the BGT than from OSM.
- The AHN is flown in four-year cycles; the flight date is in the metadata, not in the answer.
- Point clouds: one request costs about 0.1 s and 1 MB about 0.1 s; the old town of Utrecht (0.48 km²) holds 4319 nodes with 12.9 million returns, 85 MB packed, and is read as 271 MB in 1255 requests.
- Permit notes (ADR 0268), all on `service.pdok.nl`, WFS 2.0.0 with `outputFormat=application/json` and `srsName=EPSG:4326` (without it the shapes come in RD New): `rvo/natura2000/wfs/v1_0` (`natura2000:natura2000`, public domain mark), `cbs/gebiedsindelingen/2026/wfs/v1_0` (`provincie_gegeneraliseerd`, `gemeente_gegeneraliseerd`, CC BY 4.0) and `rce/beschermde-gebieden-cultuurhistorie/wfs/v1_0` (`ps-ch:rce_inspire_polygons` and `rce_inspire_points`, CC BY 4.0). The box is asked `lat,lon,lat,lon,urn:ogc:def:crs:EPSG::4326`; the short form finds nothing. The points are limited to 1000 a page (`startIndex`). The old town of Utrecht (9 ha) holds 159 monuments.
- Green classes on Dutch forest, checked by eye on the Kaapse Bossen example (1.4 × 1.1 km, mixed conifer and beech, flown leaf-off): the laser layer holds 33 open-land patches (401), 12 forest patches (405) and one patch of 410 at the edge. The open land lies on the meadows and the heath clearing of the orthophoto, and the aerial image shows no thicket that the layer misses. The default thresholds stay. This is one area; leaf-off flights understate undergrowth, as in Bavaria, so a person who knows a thicket the layer lacks lowers them with `--green-thresholds`.
- Not yet checked: the AHN date per sheet, the Caribbean Netherlands (outside the outline).
