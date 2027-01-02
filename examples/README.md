# Example projects

[Deutsch](README.de.md) · [Background](background.md) · [Comparison](compare.md)

The examples are ordered by country: one sprint map and one forest map per country, in Germany per state (Belgium has one sprint map more, Italy one of each from three regions). The preview and the PDF of each example show the training map, ready to print and run on. Map objects are on the OOM map, candidates are what stays uncertain, symbols counts the different symbols.

[Austria](#austria) · [Belgium](#belgium) · [Czechia](#czechia) · [Denmark](#denmark) · [England](#england) · [Estonia](#estonia) · [Finland](#finland) · [France](#france) · [Germany](#germany) · [Italy](#italy) · [Netherlands](#netherlands) · [Northern Ireland](#northern-ireland) · [Norway](#norway) · [Poland](#poland) · [Portugal](#portugal) · [Scotland](#scotland) · [Spain](#spain) · [Sweden](#sweden) · [Switzerland](#switzerland) · [Wales](#wales)

## Austria

Terrain and surface model come from the BEV (laser scan, 1 m), the orthophoto from basemap.at, the buildings from the services of Tyrol and Vienna, paths and land use from OpenStreetMap. The forest map has a 10 m contour interval (`--contour-interval 10`): the automatic choice takes 5 m on the slope of the Nordkette, and the contours then lie so close on the 1:10 000 map that they are hard to read.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="oesterreich-innsbruck-sprint/preview.webp"><img src="oesterreich-innsbruck-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="oesterreich-innsbruck-sprint/oesterreich-innsbruck-sprint-training.pdf">PDF</a> · <a href="oesterreich-innsbruck-sprint/oesterreich-innsbruck-sprint-candidates.pdf">Check print</a> · <a href="oesterreich-innsbruck-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Old town of Innsbruck](oesterreich-innsbruck-sprint/): old town on the Inn with the Hofgarten, lanes and terraced slopes, 0.8 × 0.6 km | 1089 | 237 | 40 |
| <a href="oesterreich-nordkette-forest/preview.webp"><img src="oesterreich-nordkette-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="oesterreich-nordkette-forest/oesterreich-nordkette-forest-training.pdf">PDF</a> · <a href="oesterreich-nordkette-forest/oesterreich-nordkette-forest-candidates.pdf">Check print</a> · <a href="oesterreich-nordkette-forest/layers.md">Layers</a> | Forest 1:10 000 | [Hungerburg and Nordkette](oesterreich-nordkette-forest/): steep mountain slope above Innsbruck with gullies and forest tracks, 1.2 × 0.9 km | 229 | 103 | 23 |

## Belgium

Flanders supplies the terrain and surface model (DHMV II, 1 m), the orthophoto and the buildings (GRB) from Digitaal Vlaanderen, Brussels the terrain, the orthophoto (5 cm) and the buildings from UrbIS, and paths and land use come from OpenStreetMap. Brussels has no surface model. The examples lie in Flanders and Brussels: you download the terrain of Wallonia yourself. freemapper puts a map across several regions together from their services, then without a surface model (nDSM).

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="belgium-bruges-sprint/preview.webp"><img src="belgium-bruges-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="belgium-bruges-sprint/belgium-bruges-sprint-training.pdf">PDF</a> · <a href="belgium-bruges-sprint/belgium-bruges-sprint-candidates.pdf">Check print</a> · <a href="belgium-bruges-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Bruges](belgium-bruges-sprint/): the old town around the Markt with the Belfry, canals and a dense network of lanes and squares, 0.85 × 0.56 km | 2654 | 302 | 36 |
| <a href="belgium-brussels-sprint/preview.webp"><img src="belgium-brussels-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="belgium-brussels-sprint/belgium-brussels-sprint-training.pdf">PDF</a> · <a href="belgium-brussels-sprint/belgium-brussels-sprint-candidates.pdf">Check print</a> · <a href="belgium-brussels-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Brussels](belgium-brussels-sprint/): the old town around the Grand-Place with narrow lanes, small squares and parks, 0.86 × 0.56 km | 2619 | 378 | 38 |
| <a href="belgium-meerdaalwoud-forest/preview.webp"><img src="belgium-meerdaalwoud-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="belgium-meerdaalwoud-forest/belgium-meerdaalwoud-forest-training.pdf">PDF</a> · <a href="belgium-meerdaalwoud-forest/belgium-meerdaalwoud-forest-candidates.pdf">Check print</a> · <a href="belgium-meerdaalwoud-forest/layers.md">Layers</a> | Forest 1:10 000 | [Meerdaalwoud](belgium-meerdaalwoud-forest/): the forest south of Leuven with hills, a stream, a pond and a dense network of paths, 1.2 × 0.9 km | 196 | 65 | 29 |

## Czechia

Terrain, surface model and orthophoto come from ČÚZK, buildings from the register RÚIAN, land use from ZABAGED, paths and water from OpenStreetMap.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="cesko-cesky-krumlov-sprint/preview.webp"><img src="cesko-cesky-krumlov-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="cesko-cesky-krumlov-sprint/cesko-cesky-krumlov-sprint-training.pdf">PDF</a> · <a href="cesko-cesky-krumlov-sprint/cesko-cesky-krumlov-sprint-candidates.pdf">check print</a> · <a href="cesko-cesky-krumlov-sprint/layers.md">layers</a> | Sprint 1:4000 | [Old town of Český Krumlov](cesko-cesky-krumlov-sprint/): old town in the Vltava loop, castle hill, narrow lanes, 0.8 × 0.55 km | 1629 | 765 | 54 |
| <a href="cesko-adrspach-forest/preview.webp"><img src="cesko-adrspach-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="cesko-adrspach-forest/cesko-adrspach-forest-training.pdf">PDF</a> · <a href="cesko-adrspach-forest/cesko-adrspach-forest-candidates.pdf">check print</a> · <a href="cesko-adrspach-forest/layers.md">layers</a> | Forest 1:10 000 | [Adršpach rock town](cesko-adrspach-forest/): sandstone towers and gorges, 1.2 × 0.9 km | 894 | 1277 | 36 |

## Denmark

The terrain and surface model (DHM, read onto a 1 m grid) and the orthophoto (12.5 cm) come from Datafordeler, as do the buildings and the land use (GeoDanmark Vektor); paths come from OpenStreetMap. There are no laser points for Denmark yet, so the forest carries only the growth GeoDanmark and OpenStreetMap know.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="denmark-christianshavn-sprint/preview.webp"><img src="denmark-christianshavn-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="denmark-christianshavn-sprint/denmark-christianshavn-sprint-training.pdf">PDF</a> · <a href="denmark-christianshavn-sprint/denmark-christianshavn-sprint-candidates.pdf">check print</a> · <a href="denmark-christianshavn-sprint/layers.md">layers</a> | Sprint 1:4000 | [Christianshavn](denmark-christianshavn-sprint/): the canal quarter of Copenhagen with the moat, the bastions of Christianshavn and dense buildings, 0.85 × 0.55 km | 1630 | 331 | 41 |
| <a href="denmark-himmelbjerget-forest/preview.webp"><img src="denmark-himmelbjerget-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="denmark-himmelbjerget-forest/denmark-himmelbjerget-forest-training.pdf">PDF</a> · <a href="denmark-himmelbjerget-forest/denmark-himmelbjerget-forest-candidates.pdf">check print</a> · <a href="denmark-himmelbjerget-forest/layers.md">layers</a> | Forest 1:10 000 | [Himmelbjerget](denmark-himmelbjerget-forest/): steep hills at the Julsø with a lookout tower, streams and many paths, 1.2 × 0.9 km | 182 | 34 | 27 |

## England

Terrain from the Environment Agency LiDAR, 1 m; buildings, paths and land use from OpenStreetMap (Geofabrik), no orthophoto.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="england-oakham-sprint/preview.webp"><img src="england-oakham-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="england-oakham-sprint/england-oakham-sprint-training.pdf">PDF</a> · <a href="england-oakham-sprint/england-oakham-sprint-candidates.pdf">Check print</a> · <a href="england-oakham-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Oakham](england-oakham-sprint/): market town in Rutland with the castle and narrow streets | 383 | 91 | 29 |
| <a href="england-burley-forest/preview.webp"><img src="england-burley-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="england-burley-forest/england-burley-forest-training.pdf">PDF</a> · <a href="england-burley-forest/england-burley-forest-candidates.pdf">Check print</a> · <a href="england-burley-forest/layers.md">Layers</a> | Forest 1:10 000 | [Burley Wood](england-burley-forest/): woodland and farmland north-east of Oakham | 197 | 49 | 21 |

## Estonia

Terrain and surface model (1 m), orthophoto (10 or 20 cm), buildings, land use and laser points come from the Land and Spatial Development Board (Maa- ja Ruumiamet); paths and woodland come from OpenStreetMap. The vegetation is a candidate from the laser points on a layer of its own. Both examples carry the permit notes (`permits.md`).

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="estonia-tartu-sprint/preview.webp"><img src="estonia-tartu-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="estonia-tartu-sprint/estonia-tartu-sprint-training.pdf">PDF</a> · <a href="estonia-tartu-sprint/estonia-tartu-sprint-candidates.pdf">check print</a> · <a href="estonia-tartu-sprint/layers.md">layers</a> | Sprint 1:4000 | [Tartu](estonia-tartu-sprint/): the old town with Toome hill, the park slopes and the river Emajõgi, 0.7 × 0.6 km | 2326 | 624 | 43 |
| <a href="estonia-taevaskoja-forest/preview.webp"><img src="estonia-taevaskoja-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="estonia-taevaskoja-forest/estonia-taevaskoja-forest-training.pdf">PDF</a> · <a href="estonia-taevaskoja-forest/estonia-taevaskoja-forest-candidates.pdf">check print</a> · <a href="estonia-taevaskoja-forest/layers.md">layers</a> | Forest 1:10 000 | [Taevaskoja](estonia-taevaskoja-forest/): the deep valley of the Ahja with sandstone walls, paths and forest, 1.2 × 0.9 km | 160 | 76 | 33 |

## Finland

The terrain model (2 m, read onto a 1 m grid), the orthophoto (25 cm), the buildings, the land use and the laser points come from the National Land Survey (Maanmittauslaitos); paths and woodland come from OpenStreetMap. The service has no surface model; the highest laser point per cell stands for it and gives the nDSM, and the vegetation is a candidate from the laser points on a layer of its own. Both examples carry the permit notes (`permits.md`).

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="finland-porvoo-sprint/preview.webp"><img src="finland-porvoo-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="finland-porvoo-sprint/finland-porvoo-sprint-training.pdf">PDF</a> · <a href="finland-porvoo-sprint/finland-porvoo-sprint-candidates.pdf">check print</a> · <a href="finland-porvoo-sprint/layers.md">layers</a> | Sprint 1:4000 | [Porvoo](finland-porvoo-sprint/): the old town of Porvoo with the river, the wooden houses on the slope and the cathedral hill, 0.6 × 0.6 km | 864 | 573 | 40 |
| <a href="finland-nuuksio-forest/preview.webp"><img src="finland-nuuksio-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="finland-nuuksio-forest/finland-nuuksio-forest-training.pdf">PDF</a> · <a href="finland-nuuksio-forest/finland-nuuksio-forest-candidates.pdf">check print</a> · <a href="finland-nuuksio-forest/layers.md">layers</a> | Forest 1:15 000 | [Nuuksio](finland-nuuksio-forest/): lakes, rock ridges and paths in the national park forest near Haukkalampi, 1.4 × 1.4 km | 279 | 188 | 34 |

## France

Terrain and surface model come from the IGN LiDAR HD, the orthophoto, buildings and land use also from the IGN, paths from OpenStreetMap. The vegetation comes from the LiDAR HD point clouds and sits in the layer "Vegetation (laser)". On the forest map it yields little green: the thresholds are tuned to leaf-off flights in Germany and not checked in French forest. Anyone who knows the forest can try other values (manual, "Setting the green thresholds and reporting results") and report in [issue 472](https://github.com/HenryJobst/freemapper/issues/472).

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="france-annecy-sprint/preview.webp"><img src="france-annecy-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="france-annecy-sprint/france-annecy-sprint-training.pdf">PDF</a> · <a href="france-annecy-sprint/france-annecy-sprint-candidates.pdf">Check print</a> · <a href="france-annecy-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Vieille ville d'Annecy](france-annecy-sprint/): old town with canals along the Thiou, the lakeshore and the hill with the castle, 1.0 × 0.6 km | 2191 | 928 | 49 |
| <a href="france-fontainebleau-forest/preview.webp"><img src="france-fontainebleau-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="france-fontainebleau-forest/france-fontainebleau-forest-training.pdf">PDF</a> · <a href="france-fontainebleau-forest/france-fontainebleau-forest-candidates.pdf">Check print</a> · <a href="france-fontainebleau-forest/layers.md">Layers</a> | Forest 1:10 000 | [Gorges de Franchard](france-fontainebleau-forest/): sandstone rocks, hollows and forest tracks in the forest of Fontainebleau, 1.2 × 0.9 km | 196 | 112 | 33 |

## Germany

A sprint map and a forest map for each of the 16 states, and the MTBO maps, are on the page [Examples from Germany](germany.md).

## Italy

The maps lie in Emilia-Romagna, South Tyrol and Trentino. Buildings, paths, land use and vegetation come from OpenStreetMap. In Emilia-Romagna the region provides terrain (LiDAR, 0.5 m, read onto a 1 m grid) and orthophoto. There is no surface model and there are no laser points there yet: these maps have no nDSM, and the layer “Vegetation (laser)” stays empty. In Trentino the province provides the terrain and surface model (LiDAR of 2014, read at 1 m), the laser points of the same flight and the orthophoto of 2015. What was built or cleared since is missing from them. In South Tyrol the province provides the terrain and surface model (0.5 m in settled areas, 2.5 m elsewhere) and the orthophoto of 2023. There are no laser points there yet, so the layer “Vegetation (laser)” stays empty.

| Preview | Map kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="italy-arco-sprint/preview.webp"><img src="italy-arco-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="italy-arco-sprint/italy-arco-sprint-training.pdf">PDF</a> · <a href="italy-arco-sprint/italy-arco-sprint-candidates.pdf">Check print</a> · <a href="italy-arco-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Arco](italy-arco-sprint/): the old town below the castle rock, the river Sarca with its bridges and the castle slope with orchards and rock faces, 0.81 × 0.57 km | 2694 | 1381 | 52 |
| <a href="italy-brisighella-sprint/preview.webp"><img src="italy-brisighella-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="italy-brisighella-sprint/italy-brisighella-sprint-training.pdf">PDF</a> · <a href="italy-brisighella-sprint/italy-brisighella-sprint-candidates.pdf">Check print</a> · <a href="italy-brisighella-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Brisighella](italy-brisighella-sprint/): the old town below three gypsum rocks with stepped paths, the railway and the houses on the slope across, 0.72 × 0.56 km | 966 | 223 | 40 |
| <a href="italy-klausen-sprint/preview.webp"><img src="italy-klausen-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="italy-klausen-sprint/italy-klausen-sprint-training.pdf">PDF</a> · <a href="italy-klausen-sprint/italy-klausen-sprint-candidates.pdf">Check print</a> · <a href="italy-klausen-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Klausen](italy-klausen-sprint/): the old town on the river Eisack below Säben Abbey, with vineyards and rock faces on the slopes, 0.8 × 0.6 km | 1470 | 298 | 44 |
| <a href="italy-laghel-forest/preview.webp"><img src="italy-laghel-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="italy-laghel-forest/italy-laghel-forest-training.pdf">PDF</a> · <a href="italy-laghel-forest/italy-laghel-forest-candidates.pdf">Check print</a> · <a href="italy-laghel-forest/layers.md">Layers</a> | Forest 1:10,000 | [Laghel](italy-laghel-forest/): the valley above Arco with rock faces, orchards and vineyards, woodland and footpaths, 1.2 × 0.9 km | 724 | 1115 | 42 |
| <a href="italy-monte-mauro-forest/preview.webp"><img src="italy-monte-mauro-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="italy-monte-mauro-forest/italy-monte-mauro-forest-training.pdf">PDF</a> · <a href="italy-monte-mauro-forest/italy-monte-mauro-forest-candidates.pdf">Check print</a> · <a href="italy-monte-mauro-forest/layers.md">Layers</a> | Forest 1:10,000 | [Monte Mauro](italy-monte-mauro-forest/): the Vena del Gesso near Brisighella with gypsum ridges, deep gullies, streams and ponds, 1.2 × 0.9 km | 303 | 56 | 25 |
| <a href="italy-montiggl-forest/preview.webp"><img src="italy-montiggl-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="italy-montiggl-forest/italy-montiggl-forest-training.pdf">PDF</a> · <a href="italy-montiggl-forest/italy-montiggl-forest-candidates.pdf">Check print</a> · <a href="italy-montiggl-forest/layers.md">Layers</a> | Forest 1:10,000 | [Montiggl](italy-montiggl-forest/): the Great Montiggl Lake south of Bozen/Bolzano in hilly woodland with forest roads and footpaths, 1.2 × 0.9 km | 278 | 65 | 34 |

## Netherlands

The terrain and surface model (AHN, 0.5 m read onto a 1 m grid), the orthophoto, the buildings (BAG) and the land use and roads (BGT) come from PDOK, paths from OpenStreetMap. The laser points of the AHN give the layer "Vegetation (laser)"; the BGT and OpenStreetMap add the growth they know.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="netherlands-utrecht-sprint/preview.webp"><img src="netherlands-utrecht-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="netherlands-utrecht-sprint/netherlands-utrecht-sprint-training.pdf">PDF</a> · <a href="netherlands-utrecht-sprint/netherlands-utrecht-sprint-candidates.pdf">check print</a> · <a href="netherlands-utrecht-sprint/layers.md">layers</a> | Sprint 1:4000 | [Utrecht](netherlands-utrecht-sprint/): the old town around the Oude Gracht with the cathedral square, canals, wharf cellars and dense buildings, 0.8 × 0.6 km | 3805 | 1026 | 43 |
| <a href="netherlands-kaapse-bossen-forest/preview.webp"><img src="netherlands-kaapse-bossen-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="netherlands-kaapse-bossen-forest/netherlands-kaapse-bossen-forest-training.pdf">PDF</a> · <a href="netherlands-kaapse-bossen-forest/netherlands-kaapse-bossen-forest-candidates.pdf">check print</a> · <a href="netherlands-kaapse-bossen-forest/layers.md">layers</a> | Forest 1:15 000 | [Kaapse Bossen](netherlands-kaapse-bossen-forest/): wooded slope of the Utrechtse Heuvelrug near Doorn with contours and many paths, 1.2 × 0.9 km | 221 | 77 | 25 |

## Northern Ireland

Buildings, paths and land use come from OpenStreetMap, the terrain from the 1 m LiDAR of OpenDataNI. Both areas lie wholly in the surveys: Armagh in the OSNI survey of 2010, Belvoir Park Forest in the surveys of Belfast 2006 and East Belfast 2013. For Belvoir the run reports a gap of a few pixels whose heights come from the 50 m model. The 2010 survey has its surface model only as a point cloud, so Armagh has no nDSM. Northern Ireland has no open orthophoto, and freemapper reads no point clouds there; the layer "Vegetation (laser)" stays empty.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="northern-ireland-armagh-sprint/preview.webp"><img src="northern-ireland-armagh-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="northern-ireland-armagh-sprint/northern-ireland-armagh-sprint-training.pdf">PDF</a> · <a href="northern-ireland-armagh-sprint/northern-ireland-armagh-sprint-candidates.pdf">Check print</a> · <a href="northern-ireland-armagh-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Armagh](northern-ireland-armagh-sprint/): town centre around the hill of St Patrick's Cathedral, with the Mall and narrow streets, 0.9 × 0.6 km | 1333 | 207 | 31 |
| <a href="northern-ireland-belvoir-forest/preview.webp"><img src="northern-ireland-belvoir-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="northern-ireland-belvoir-forest/northern-ireland-belvoir-forest-training.pdf">PDF</a> · <a href="northern-ireland-belvoir-forest/northern-ireland-belvoir-forest-candidates.pdf">Check print</a> · <a href="northern-ireland-belvoir-forest/layers.md">Layers</a> | Forest 1:10 000 | [Belvoir Park Forest](northern-ireland-belvoir-forest/): woodland by the Lagan in the south of Belfast, with paths, streams and the edge of the housing estate, 1.2 × 0.9 km | 382 | 85 | 25 |

## Norway

Terrain and surface model (0.25 m, read onto a 1 m grid) come from Kartverket, buildings, paths and land use from OpenStreetMap. There is no orthophoto, because Norge i bilder needs a GeoID account, and no laser points yet. The forest therefore carries only the vegetation OpenStreetMap knows.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="norway-bergen-sprint/preview.webp"><img src="norway-bergen-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="norway-bergen-sprint/norway-bergen-sprint-training.pdf">PDF</a> · <a href="norway-bergen-sprint/norway-bergen-sprint-candidates.pdf">check print</a> · <a href="norway-bergen-sprint/layers.md">layers</a> | Sprint 1:4000 | [Bergen](norway-bergen-sprint/): the old town around Torgallmenningen, Festplassen and Bryggen with dense wooden and stone buildings and the steep slope up to Fløyen, 0.80 × 0.56 km | 2468 | 373 | 42 |
| <a href="norway-sognsvann-forest/preview.webp"><img src="norway-sognsvann-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="norway-sognsvann-forest/norway-sognsvann-forest-training.pdf">PDF</a> · <a href="norway-sognsvann-forest/norway-sognsvann-forest-candidates.pdf">check print</a> · <a href="norway-sognsvann-forest/layers.md">layers</a> | Forest 1:10 000 | [Sognsvann](norway-sognsvann-forest/): the Nordmarka north of Oslo with hills, streams, lakes and a dense network of paths, 1.2 × 0.9 km | 307 | 63 | 23 |

## Poland

Terrain, orthophoto, buildings and land use come from GUGiK (the cadastre EGiB), paths and water from OpenStreetMap.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="polska-slubice-sprint/preview.webp"><img src="polska-slubice-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="polska-slubice-sprint/polska-slubice-sprint-training.pdf">PDF</a> · <a href="polska-slubice-sprint/polska-slubice-sprint-candidates.pdf">check print</a> · <a href="polska-slubice-sprint/layers.md">layers</a> | Sprint 1:4000 | [Town centre of Słubice](polska-slubice-sprint/): town centre at the German border, 1 × 1 km: blocks of flats and a street grid, lakes in the south | 2429 | 805 | 41 |
| <a href="polska-szczeliniec-forest/preview.webp"><img src="polska-szczeliniec-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="polska-szczeliniec-forest/polska-szczeliniec-forest-training.pdf">PDF</a> · <a href="polska-szczeliniec-forest/polska-szczeliniec-forest-candidates.pdf">check print</a> · <a href="polska-szczeliniec-forest/layers.md">layers</a> | Forest 1:10 000 | [Szczeliniec Wielki, Stołowe Mountains](polska-szczeliniec-forest/): table mountain with rock walls, steep slopes, streams and many hiking paths, 1.3 × 0.9 km | 575 | 1143 | 28 |

## Portugal

The orthophoto and the land cover come from the DGT, buildings and paths from OpenStreetMap. The terrain model is the 2 m model of the DGT's 2024 LiDAR flight. You download its 1 km tiles yourself after a free login; these two maps took five and four tiles. freemapper has no surface model and no point clouds for Portugal yet. The maps have no nDSM, and the layer "Vegetation (laser)" stays empty.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="portugal-coimbra-sprint/preview.webp"><img src="portugal-coimbra-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="portugal-coimbra-sprint/portugal-coimbra-sprint-training.pdf">PDF</a> · <a href="portugal-coimbra-sprint/portugal-coimbra-sprint-candidates.pdf">Check print</a> · <a href="portugal-coimbra-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Coimbra](portugal-coimbra-sprint/): the upper town around the university on its hill, with the botanical garden and the bank of the Mondego, 0.8 × 0.7 km | 3081 | 439 | 45 |
| <a href="portugal-sintra-forest/preview.webp"><img src="portugal-sintra-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="portugal-sintra-forest/portugal-sintra-forest-training.pdf">PDF</a> · <a href="portugal-sintra-forest/portugal-sintra-forest-candidates.pdf">Check print</a> · <a href="portugal-sintra-forest/layers.md">Layers</a> | Forest 1:10 000 | [Sintra](portugal-sintra-forest/): steep wooded slopes of the Serra de Sintra around the Pena Palace, with the Pena park and many paths, 1.2 × 1.0 km | 917 | 240 | 39 |

## Scotland

Terrain from the LiDAR surveys of the Scottish portal, 0.5 m (the sprint map reads all surveys, the forest map still comes from the Scottish Land LiDAR Programme); buildings, paths and land use from OpenStreetMap (Geofabrik), no orthophoto.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="scotland-st-andrews-sprint/preview.webp"><img src="scotland-st-andrews-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="scotland-st-andrews-sprint/scotland-st-andrews-sprint-training.pdf">PDF</a> · <a href="scotland-st-andrews-sprint/scotland-st-andrews-sprint-candidates.pdf">Check print</a> · <a href="scotland-st-andrews-sprint/layers.md">Layers</a> | Sprint 1:4000 | [St Andrews](scotland-st-andrews-sprint/): historic town centre on the Fife coast | 808 | 207 | 33 |
| <a href="scotland-dunino-forest/preview.webp"><img src="scotland-dunino-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="scotland-dunino-forest/scotland-dunino-forest-training.pdf">PDF</a> · <a href="scotland-dunino-forest/scotland-dunino-forest-candidates.pdf">Check print</a> · <a href="scotland-dunino-forest/layers.md">Layers</a> | Forest 1:10 000 | [Dunino Den](scotland-dunino-forest/): wooded ravine and fields south of St Andrews | 111 | 30 | 20 |

## Spain

The terrain model and the orthophoto come from the IGN, the buildings from the Catastro, paths and land use from OpenStreetMap. The terrain model has cells of 5 m, so the contours are smoother than in the other countries and small banks, knolls and pits are missing. These two maps were built without the 2 m terrain model (MDT02) and the surface model (MDS02), which you can download by hand. There are no point clouds for Spain yet. The maps have no nDSM, and the layer "Vegetation (laser)" stays empty.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="spain-segovia-sprint/preview.webp"><img src="spain-segovia-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="spain-segovia-sprint/spain-segovia-sprint-training.pdf">PDF</a> · <a href="spain-segovia-sprint/spain-segovia-sprint-candidates.pdf">Check print</a> · <a href="spain-segovia-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Segovia](spain-segovia-sprint/): old town on its rocky ridge with the Roman aqueduct, the Plaza Mayor and the cathedral, 0.9 × 0.6 km | 1763 | 260 | 40 |
| <a href="spain-guadarrama-forest/preview.webp"><img src="spain-guadarrama-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="spain-guadarrama-forest/spain-guadarrama-forest-training.pdf">PDF</a> · <a href="spain-guadarrama-forest/spain-guadarrama-forest-candidates.pdf">Check print</a> · <a href="spain-guadarrama-forest/layers.md">Layers</a> | Forest 1:10 000 | [Cercedilla](spain-guadarrama-forest/): wooded slopes, streams and paths between Cercedilla and the Navalmedio reservoir in the Sierra de Guadarrama, 1.2 × 0.9 km | 351 | 14 | 26 |

## Sweden

These examples use only open sources: terrain, laser point cloud and land cover from Lantmäteriet, paths and buildings from OpenStreetMap. The building register Byggnad and the orthophoto Ortofoto carry a restriction on publication. freemapper uses them for your own maps (ADR 0254), these examples leave them out (`--open-sources-only`): they have no orthophoto, and the buildings are as complete as OpenStreetMap is.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="sverige-gamla-stan-sprint/preview.webp"><img src="sverige-gamla-stan-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="sverige-gamla-stan-sprint/sverige-gamla-stan-sprint-training.pdf">PDF</a> · <a href="sverige-gamla-stan-sprint/sverige-gamla-stan-sprint-candidates.pdf">Check print</a> · <a href="sverige-gamla-stan-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Gamla stan, Stockholm](sverige-gamla-stan-sprint/): old town on an island, narrow lanes, the palace and water all around, 0.7 × 0.45 km | 805 | 329 | 41 |
| <a href="sverige-tyresta-forest/preview.webp"><img src="sverige-tyresta-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="sverige-tyresta-forest/sverige-tyresta-forest-training.pdf">PDF</a> · <a href="sverige-tyresta-forest/sverige-tyresta-forest-candidates.pdf">Check print</a> · <a href="sverige-tyresta-forest/layers.md">Layers</a> | Forest 1:10 000 | [Tyresta](sverige-tyresta-forest/): lakes, a fissure valley and a mosaic of forest and open ground south-east of Stockholm, 1.2 × 0.9 km | 133 | 145 | 22 |

## Switzerland

Terrain model, surface model and orthophoto come from swisstopo (swissALTI3D, swissSURFACE3D, SWISSIMAGE), land cover and buildings from swissTLM3D, paths from OpenStreetMap. Rock, scree and boulder fields are map objects; a rock face of the terrain cuts them out.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="schweiz-bern-altstadt-sprint/preview.webp"><img src="schweiz-bern-altstadt-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="schweiz-bern-altstadt-sprint/schweiz-bern-altstadt-sprint-training.pdf">PDF</a> · <a href="schweiz-bern-altstadt-sprint/schweiz-bern-altstadt-sprint-candidates.pdf">Check print</a> · <a href="schweiz-bern-altstadt-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Old town of Bern](schweiz-bern-altstadt-sprint/): old town in the Aare loop, bridges, terraced slopes and lanes, 0.9 × 0.5 km | 1342 | 583 | 40 |
| <a href="schweiz-lauterbrunnen-forest/preview.webp"><img src="schweiz-lauterbrunnen-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="schweiz-lauterbrunnen-forest/schweiz-lauterbrunnen-forest-training.pdf">PDF</a> · <a href="schweiz-lauterbrunnen-forest/schweiz-lauterbrunnen-forest-candidates.pdf">Check print</a> · <a href="schweiz-lauterbrunnen-forest/layers.md">Layers</a> | Forest 1:10 000 | [Lauterbrunnen valley](schweiz-lauterbrunnen-forest/): steep slopes, rock faces and scree above the valley, hardly any forest, 1.2 × 0.9 km | 372 | 32 | 20 |

## Wales

Terrain from the Welsh Government LiDAR, 1 m; buildings, paths and land use from OpenStreetMap (Geofabrik), no orthophoto.

| Preview | Kind | Area | Map objects | Candidates | Symbols |
|---|---|---|---:|---:|---:|
| <a href="wales-cardiff-sprint/preview.webp"><img src="wales-cardiff-sprint/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="wales-cardiff-sprint/wales-cardiff-sprint-training.pdf">PDF</a> · <a href="wales-cardiff-sprint/wales-cardiff-sprint-candidates.pdf">Check print</a> · <a href="wales-cardiff-sprint/layers.md">Layers</a> | Sprint 1:4000 | [Cardiff](wales-cardiff-sprint/): city centre with Cardiff Castle, park and streets | 1019 | 286 | 40 |
| <a href="wales-fforest-fawr-forest/preview.webp"><img src="wales-fforest-fawr-forest/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="wales-fforest-fawr-forest/wales-fforest-fawr-forest-training.pdf">PDF</a> · <a href="wales-fforest-fawr-forest/wales-fforest-fawr-forest-candidates.pdf">Check print</a> · <a href="wales-fforest-fawr-forest/layers.md">Layers</a> | Forest 1:10 000 | [Fforest Fawr](wales-fforest-fawr-forest/): wooded slopes above Tongwynlais | 216 | 93 | 25 |

## More

- [Background](background.md): how the examples were made, what the numbers mean, the files of an example, how the areas were chosen and the licences
- [Comparison](compare.md): the same area in the three content profiles

Created with freemapper – https://github.com/HenryJobst/freemapper
