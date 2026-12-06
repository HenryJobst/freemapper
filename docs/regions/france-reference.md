# France: data sources

Checked on 2026-12-04. Metropolitan France and Corsica; no overseas territories.

## Licence

The ISO metadata records of IGN (`https://data.geopf.fr/csw`, `GetRecordById`) for `IGNF_BD-TOPO`,
`IGNF_MNT-LIDAR-HD`, `IGNF_MNS-LIDAR-HD`, `IGNF_NUAGES-DE-POINTS-LIDAR-HD`, `IGNF_BD-ORTHO`, `IGNF_RGE-ALTI` and
`IGNF_RPG` all state "Licence Ouverte / Open License" with no restriction of public access. The licence text
(version 2.0, <https://github.com/etalab/licence-ouverte/blob/master/LO.md>) allows free reuse, also commercial,
and asks for the source (at least the name of the licensor) and the date of the last update of the data; it forbids
suggesting an endorsement. No dataset page read here prescribes a wording. freemapper writes the licensor, the
licence and the date it retrieved the data; with the stored objects it also names ASP. The register of farm parcels (RPG) is produced by the Agence de services
et de paiement and distributed by IGN.

Terms of the services (<https://cartes.gouv.fr/cgu/>, version of 15 October 2024): public endpoints need no key and
are free. Limits per IP and second: raster WMS 40 requests, WFS 30; HTTP 429 for 5 s beyond that.

## Services

One host: `data.geopf.fr`.

| Product | Request |
|---|---|
| Terrain model | WMS `/wms-r/wms`, `IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93`, `image/x-bil;bits=32` |
| Surface model | the same, `IGNF_LIDAR-HD_MNS_ELEVATION.ELEVATIONGRIDCOVERAGE.LAMB93` |
| General terrain model | `ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES` |
| Orthophoto | WMS `ORTHOIMAGERY.ORTHOPHOTOS`, `image/jpeg` |
| Vectors | WFS 2.0.0 `/wfs/ows`, `OUTPUTFORMAT=application/json` |

- WMS 1.3.0, at most 5010 px a side. It offers EPSG:2154, 32630 to 32632, 3857, CRS:84, 4258 and 3035, not
  EPSG:258xx. freemapper names EPSG:326xx for its ETRS89 / UTM coordinates; the two differ by less than a metre.
- A BIL answer is raw little-endian float32, row by row from the north, without a header.
- No data is -9999. At coasts the service blends it with neighbouring heights, so values such as -8983 or -40 occur
  (a 500 m square near Brest: 24 158 pixels at -9999, about 650 between -9000 and -5). freemapper treats values
  below -20 and every pixel within two pixels of one as no data.
- WFS answers at most 5000 features; `STARTINDEX` pages, `numberMatched` gives the total. `BBOX` takes
  `lon1,lat1,lon2,lat2,CRS:84`; `SRSNAME=EPSG:326xx` gives coordinates in UTM, with a height as third value.

## Mapping of the vectors

WFS pages are sorted by `cleabs` (BD TOPO) or `num_ilot,num_parcel` (RPG). Values without a row are left out.

| Layer and value | Object of the engine |
|---|---|
| `batiment`, `etat_de_l_objet` = En service | building; function from `usage_1`, greenhouse where `nature` = Serre |
| `zone_de_vegetation`: Bois, Forêt fermée …, Forêt ouverte, Peupleraie | Wald |
| Haie, Lande ligneuse | Gehölz |
| Lande herbacée | Heide |
| Verger / Vigne | Landwirtschaft (Gartenland / Weingarten) |
| `surface_hydrographique`, not intermittent: Ecoulement naturel, Canal | Fließgewässer |
| Lac, Mare, Retenue, Retenue-bassin portuaire, Réservoir-bassin, Réservoir-bassin d'orage | Stehendes Gewässer |
| `terrain_de_sport`, except Bassin de natation | Sportplatz |
| `cimetiere` | Friedhof |
| RPG `cat_cult_p` TA / PP / CP | Landwirtschaft (Ackerland / Grünland / Gartenland, vines Weingarten) |

## Permit notes (checked 6 December 2026)

All on the WFS 2.0.0 `https://data.geopf.fr/wfs/ows` (GeoServer, GeoJSON with `outputFormat=application/json`, https
only, at most 5000 features per answer, 0.1 to 0.6 s). The box is `BBOX=lon,lat,lon,lat,EPSG:4326` with
`SRSNAME=EPSG:4326`: longitude first in the box and in the answer. The URN form `urn:ogc:def:crs:EPSG::4326` is latitude
first in both, and a `CQL_FILTER` takes `BBOX(the_geom,lon,lat,lon,lat,'EPSG:4326')` longitude first. A `BBOX` parameter
and a `CQL_FILTER` cannot be combined; the geometry field differs by layer, so the layers of the INPN are asked with the
plain parameter and the servitudes with the filter (ADR 0241, 0242).

- **INPN, protected areas** (Licence Ouverte 2.0; ADR 0241): `patrinat_pn2:pn` (national parks: core zone and area of
  adhesion, name "Vanoise [Aire D'Adhésion]"), `patrinat_rnn:rnn`, `patrinat_rnr:rnr`, `patrinat_sic:sic` and
  `patrinat_zps:zps` (Natura 2000), `patrinat_apb:apb`, `patrinat_rb:rb`, `patrinat_pnr:pnr`, `patrinat_cdl2:cdl`,
  `patrinat_znieff1:znieff1` and `patrinat_znieff2:znieff2`. Attributes read: `nom_site` and `gest_site` (manager), else
  `operateur`. Not read: `patrinat_sc:sc` (classified sites; they come with the servitudes), Ramsar, biosphere, CEN and
  the older layers. A coastal test of `cdl` and a hit of `rnr` were checked on global queries only.
- **ONF, public forests** (Licence Ouverte 2.0; ADR 0241): `ONF.FORETS_PUBLIQUES:ONF_FORETS_PUBLIQUES`, attributes
  `llib_frt` (name) and `cdom_frt` (`OUI` forêt domaniale, `NON` other). `BDTOPO_V3:foret_publique` is the same data from
  2021. **Not used:** the territorial agencies and directions of the ONF (`ms:ATE_FR`, `ms:DT_FR`) are on
  `http://ws.carmencarto.fr/WFS/105/ONF_Forets` only, plain http and GML; freemapper sends no unencrypted request.
  Private forest is in no open layer.
- **Monuments and sites, GPU servitudes** (ADR 0242): `wfs_sup:assiette_sup_s`, filter `suptype='ac1'` (monuments and
  `Périmètre des abords`), `'ac2'` (classified and inscribed sites; the file name `AC2_SC…` or `AC2_SI…` tells them
  apart), `'ac4'` (remarkable heritage sites). Attributes read: `typeass`, `nomsuplitt`, `fichier`. The data are what
  the communes and state offices uploaded: incomplete and sometimes old. Mérimée (POP) has no live position service; the
  bulk CSV has no box query and is not used. The licence is not stated by the service (the data.gouv listing of regional
  extracts says "not specified"), so the credit names "Géoportail de l'Urbanisme" and the ministry and IGN only.
- **Administrative units** (Licence Ouverte 2.0; ADR 0242): `ADMINEXPRESS-COG.LATEST:commune` by box (exact); the
  department and region names by `CQL_FILTER=code_insee IN (...)` with `PROPERTYNAME=nom_officiel,code_insee` (no
  shapes), because the layers of the departments and regions return the neighbours of a big polygon for a box and weigh
  hundreds of kilobytes each. The department and the region take the shape of their communes. Paris, Lyon and Marseille
  are one commune each (the municipal arrondissements are not read).

## Findings of the live run (2026-12-04)

Fontainebleau forest, the harbour of Brest and the old town of Strasbourg.

- The orthophoto of Strasbourg has 4.2 MB for 0.66 km² at 0.2 m (about 6.4 MB per km²).
- IGN pixelates sensitive military sites in the orthophoto (the naval base of Brest).
- At Brest 3.2 % of the area had no LiDAR HD terrain and came from the general model.

## Point clouds

Index: WFS layer `IGNF_LIDAR-HD_METADONNEE:metadata` (`url_npl`, `coordonnees_nw` in km of Lambert-93,
`date_debut_acquisition`, `date_edition`). Tiles: COPC, LAS 1.4, point format 6, 1 km², EPSG:2154, heights IGN69
(Corsica IGN78C). Content description: <https://data.geopf.fr/annexes/ressources/documentation/DC_LiDAR_HD_1-0.pdf>.
One tile near Fontainebleau had 174 MB and 24.7 million points. Classes: 1, 2, 3, 4, 5, 6, 9, 17 of ASPRS and 64, 66,
67 of IGN. The downloads carry a rate limit; freemapper asks for one tile after another.
The download server answers byte ranges (HTTP 206, `accept-ranges: bytes`), so only the part of a tile under the map is
read, in blocks of 1 MiB one after another (ADR 0238).
Live run on 2026-12-05 at Fontainebleau: one tile of 166 MiB (flown 2024-03-07), converted into UTM 31; the
vegetation areas matched the streets and gardens of the orthophoto.
Second live run on 2026-12-05 in the forest (Gorges de Franchard, about 500 m by 500 m on the corner of four tiles):
four windows of 135 MB together, 22 to 28 returns per m² in each, the whole run 3 minutes. Open heath and rocks
matched the orthophoto; almost none of the dense forest was drawn green.

## OpenStreetMap

The 22 regional extracts of Geofabrik under `europe/france/` (35 MB Corsica to 535 MB Rhône-Alpes). Their clipping
polygons, simplified, are `crates/adapters/fr/data/extracts.geojson`.

## Outline

`crates/adapters/fr/data/france.geojson`: OpenStreetMap relation 1403916, metropolitan France (ODbL), simplified to
about 25 m. It includes the territorial waters, so that a map of a harbour or a beach lies wholly in France. The
outline of the BD TOPO regions was tried first and refused such areas, because it ends at the shore.
