# Germany: data per state

[Deutsch](germany.de.md) · [README](../../README.md#supported-countries)

What freemapper reads in each of the 16 German states.

| State | Data | nDSM template | Notes |
|---|---|---|---|
| Brandenburg | LGB, also the full ALKIS; city trees of Potsdam and Frankfurt (Oder) | laser nDSM, 0.2 m | walls, fences, hedges and bridges from the full ALKIS and the trees of Potsdam and Frankfurt (Oder) |
| Berlin | LGB, ALKIS, tree cadastre, K5, street survey and registers from Geoportal Berlin | from the image-based surface model, 0.2 m | squares only as candidates; canopies as map objects; stairs, walls, fences, hedges, trees and other street furniture as candidates; the 1:5000 map (K5) as a template |
| Saxony | GeoSN | DOM1 − DGM1, 1 m | squares only as candidates; street areas include verges; trees from the tree cadastre of Leipzig |
| Saxony-Anhalt | LVermGeo | DOM1 − DGM1, 1 m | map in UTM zone 32 (EPSG:25832); squares only as candidates; cliffs, springs, dams and other single objects as candidates from the landscape model (ATKIS Basis-DLM) |
| Hamburg | LGV | bDOM − DGM1, 1 m (2022) | map in UTM zone 32 (EPSG:25832); height models older than the orthophoto (2026); street trees with their crown diameter; railings, fences, walls, curbs and stairs from the Feinkartierung |
| Hesse | HVBG (also the full ALKIS and the landscape model) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); orthophoto flown in summer; squares only as candidates; surveyed stairs from the ALKIS; single objects from the landscape model as candidates; trees from the tree cadastre of Frankfurt am Main |
| Schleswig-Holstein | LVermGeo SH | bDOM − DGM1, 1 m (image-based) | map in UTM zone 32 (EPSG:25832); orthophoto leaf-off or leaf-on depending on the area; surface model in whole tiles (105 MB per km²); earth walls, watercourses and tracks as candidates; trees from Lübeck, Kiel and Norderstedt |
| Mecklenburg-Vorpommern | LAiV M-V (also the full ALKIS and the landscape model) | DOM1 − DGM1, 1 m | orthophoto as a colour palette (256 colours); height models only inside the state tiles; stairs, walls and bridges from the full ALKIS |
| North Rhine-Westphalia | Geobasis NRW (also the full ALKIS) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); OSM from the extracts of the Regierungsbezirke; walls, stairs, bridges and single trees from the ALKIS; trees from the tree cadastres of Köln and Dortmund |
| Lower Saxony | LGLN (also the full ALKIS) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); surface model often years older than the orthophoto; bridges, fountains and walls from the full ALKIS |
| Rhineland-Palatinate | LVermGeo RP (also the landscape model) | DOM1 − DGM1, 1 m (laser scan) | map in UTM zone 32 (EPSG:25832); orthophoto flown in summer (its date of creation counts as the flight date), white beyond the state border; monuments, watercourses and forest paths as candidates from the landscape model |
| Saarland | LVGL | DOM1 − DGM1, 1 m (laser scan of 2025) | map in UTM zone 32 (EPSG:25832); height models as 1 km tiles out of the district archives; templates empty beyond the state border |
| Baden-Württemberg | LGL | nDOM1, 1 m (from the aerial images of a summer flight) | map in UTM zone 32 (EPSG:25832); height models as 1 km tiles out of the 2 km archives; orthophoto white beyond the state border; the cadastre has no canopies |
| Bremen | Landesamt GeoInformation Bremen, also the full ALKIS | DOM1 − DGM1, 1 m (laser scan of 2017, Bremerhaven 2015) | map in UTM zone 32 (EPSG:25832); height models eight to ten years older than the orthophoto; orthophoto white and templates empty beyond the state border; stairs, retaining walls and bridges from the ALKIS |
| Bavaria | Bayerische Vermessungsverwaltung; buildings from the LoD2 tiles, land use from the files of the Kreise | DOM20 − DGM1, reduced to 1 m (from the aerial pictures of the orthophoto flight) | map in UTM zone 32 (EPSG:25832), also east of 12° E; the cadastre has no service, so freemapper downloads files: 3 to 160 MB of buildings per 2 km tile, 2 to 13 MB of land use per Kreis, surface model about 45 MB per km²; no stairs, walls or embankments from the cadastre |
| Thuringia | TLBG (GDI-Th), CC BY 4.0; buildings and land use from the simplified ALKIS (WFS) | DOM1 and DGM1, 1 m (laser scan 2014 to 2025) | map in UTM zone 32 (EPSG:25832); height models as 1 km tiles, each from the newest survey (2020 to 2025, else 2014 to 2019); the surface model comes from the same survey as the terrain; orthophoto and templates empty beyond the state border (ADR 0299) |

In every state except Saxony and Saxony-Anhalt, the ALKIS canopies are map objects and the building passages
candidates. At a state border freemapper queries the cadastre of both states and reads both OSM extracts; the
orthophoto and terrain come from the state holding the centre of the map area. More in the
[user manual, chapter 13](../manual/en.md#13-regions-and-border-areas). One example project per state is in
[`examples/`](../../examples/README.md).
