# OL-Länder außerhalb Europas: Datenquellen (Stand 2026-12-25)

Frage: Wo lohnt eine Erweiterung von freemapper außerhalb Europas?

Kennzeichnung: **[G]** Seite gelesen oder Dienst ohne Login abgefragt, **[S]** nur Suchauszug, **[U]** ungeprüft.
„Nichts gefunden“ heißt nicht, dass es nichts gibt. Lizenzen sind vor dem Bau eines Adapters einzeln zu prüfen.
Teilnehmer- und Mitgliederzahlen fehlen oft, die Rangfolge nach Nutzen ist deshalb eine Schätzung.

## Ergebnis

| Rang | Gebiet | Daten | OL-Szene | Aufwand | Offen |
|---|---|---|---|---|---|
| 1 | Neuseeland | DGM, DOM, LAZ, Orthofoto, Gebäude, alles ohne Login | 3559 Mitglieder (2025) | niedrig | LiDAR-Lücken, Lizenz der Punktwolken |
| 2 | USA | 3DEP 1 m, LiDAR-Punktwolken, NAIP | 68 Vereine, >1500 Mitglieder (ca. 2021) | mittel | Abdeckung projektweise, Luftbild je Ort gröber |
| 3 | Japan | 1-m-Kacheln für knapp die Hälfte der Fläche, sonst 5 m; Orthofoto | groß, WMOC 2027 | mittel | Genehmigungspflicht §29/30 Vermessungsgesetz |
| 4 | Kanada (ON, QC, BC zuerst) | HRDEM 1 m DGM und DOM, Punktwolken | mittel [U] | niedrig, Orthofoto je Provinz | Orthofotos je Provinz |
| 5 | Australien (Queensland, dann ACT) | DGM, teils nur Bestellung über ELVIS | gut (ACT 507, QLD 563 Mitglieder) | mittel | Lizenz DGM und Luftbild Queensland |
| 6 | Hongkong | DGM 0,5 m, Orthofoto | klein bis mittel | niedrig bis mittel | Kachelbedingungen |

Derzeit nicht: China (Genehmigungspflicht für Kartierung durch Ausländer), Südkorea (Exportschranken), Taiwan
(offen nur 20 m), Israel, Türkei (trotz WMOC 2028: kein anonymer Dienst), Indien, Südostasien, Kasachstan,
Argentinien und Chile (kein offenes Feinmodell), Victoria und Western Australia (kostenpflichtig), Northern
Territory, Venezuela, Kuba, Afrika (höchstens Kapstadt nach Lizenzklärung). Brasilien nur regional
(Santa Catarina), Uruguay möglich, aber kleine Szene.

## Technische Voraussetzung in freemapper

`Crs` in `freemapper-georef` (freemapper-core) kennt nur ETRS89 / UTM 28N–36N. Jedes Land hier braucht zuerst
andere Zonen, teils die Südhalbkugel und andere Datumsangaben (NZGD2000, NAD83, JGD2011, GDA2020).
`tm.rs` rechnet Südhalbkugel und andere Ellipsoide bereits. Die Missweisung kommt aus dem weltweiten
World Magnetic Model.

## Dienste

### Neuseeland

- DGM/DOM, CC BY 4.0: `https://nz-elevation.s3.ap-southeast-2.amazonaws.com/catalog.json` [G]
- Orthofoto als COG, CC BY 4.0, ohne Key: `s3://nz-imagery` [G]
- Gebäude, 3 236 141 Umrisse:
  `https://services.arcgis.com/xdsHIIxuCWByZiCB/ArcGIS/rest/services/LINZ_NZ_Building_Outlines/FeatureServer` [G]
- LAZ: `https://opentopography.s3.sdsc.edu/pc-bulk` (z. B. Präfix `NZ19_Wellington/`) [G], Lizenz je Datensatz [U]
- Abdeckung über 80 % [S]: <https://www.linz.govt.nz/node/5917>
- Mitglieder: <https://www.orienteering.org.nz/orienteering-nz/view-from-the-chair-march-2026/> [G]

### USA

- DGM: `https://prd-tnm.s3.amazonaws.com/StagedProducts/Elevation/1m/Projects/` [G], ohne Nutzungsbeschränkung
- Suche: `https://tnmaccess.nationalmap.gov/api/v1/products` (teils Timeouts)
- Punktwolken: `https://usgs-lidar-public.s3.amazonaws.com/`, Format [U]
- Orthofoto: `https://imagery.nationalmap.gov/arcgis/rest/services/USGSNAIPPlus/ImageServer`
- Gebäude: <https://github.com/microsoft/USBuildingFootprints> (ODbL) oder OSM

### Japan

- `https://cyberjapandata.gsi.go.jp/xyz/dem1a_png/{z}/{x}/{y}.png` (bis Zoom 17), `dem5a_png`,
  `seamlessphoto/{z}/{x}/{y}.jpg` [G]; Höhen als PNG-Kacheln in Web Mercator, eigener Leser nötig
- Abdeckung 1 m: <https://www.gsi.go.jp/gazochosa/gazochosa61009.html>
- Punktwolken nur einzelne Präfekturen: <https://registry.opendata.aws/japan_pointcloud/> (CC BY 4.0)
- Bedingungen: <https://www.gsi.go.jp/ENGLISH/page_e30286.html>, Genehmigung:
  <https://www.gsi.go.jp/LAW/2930-index.html>. Vor dem Bau bei GSI klären.

### Kanada

- STAC: `https://datacube.services.geo.ca/stac/api/`, Collection `hrdem-mosaic-1m` [G], OGL-Canada 2.0
- Punktwolken: `https://canelevation-lidar-point-clouds.s3.ca-central-1.amazonaws.com/`
- Ontario, Québec (CC BY 4.0) und British Columbia (<https://lidar.gov.bc.ca/>) mit eigenen offenen Daten;
  Alberta und Nova Scotia ohne offene aktuelle Orthofotos [S]

### Australien

- Queensland DGM:
  `https://spatial-img.information.qld.gov.au/arcgis/rest/services/Elevation/DEM_TimeSeries_AllUsers/ImageServer` [G];
  CC BY 4.0 nur für die Höhenlinien belegt [S]
- ELVIS (<https://elevation.fsdf.org.au/>): Bestellung, Link per E-Mail [S], keine dokumentierte API. Wie in
  Portugal lädt die Person selbst.
- NSW offen nur 5 m; Tasmanien Orthofoto nur CC BY-NC-ND

### Hongkong

- DGM 0,5 m: `https://www.ginfo.cedd.gov.hk/server/rest/services/DTM/ImageServer` [G]
- Orthofoto: `https://mapapi.hkmapservice.gov.hk/gs/api/v1.0.0/xyz/imagery/WGS84/{z}/{x}/{y}.png` [G], Logo und
  Credit verlangt: <https://portal.csdi.gov.hk/csdi-webpage/apidoc/ImageryMapAPI>

### Hinweis

Die Downloadseite für Santa Catarina bei `geolab.faed.udesc.br` enthält eingeschleuste Casino-Links und wirkt
kompromittiert. Falls Santa Catarina je gebaut wird, nur das amtliche SIGSC verwenden.

## OpenTopography

Als Datenquelle für die Adapter nicht nötig: freier Key 50 Anfragen am Tag (akademisch 200), USGS 3DEP für
Nicht-Akademiker nur im Bezahltarif (<https://opentopography.org/developers>,
<https://opentopography.org/start>). Der anonyme Punktwolken-Bucket (siehe Neuseeland) ist davon unabhängig.
