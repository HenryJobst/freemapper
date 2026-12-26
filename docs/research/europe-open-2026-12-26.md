# Europa: noch fehlende Länder und Lücken (Stand 2026-12-26)

Frage: Was ist in Europa noch offen und sinnvoll umsetzbar?

Kennzeichnung: **[A]** anonym abgefragt, **[S]** nur Suchauszug oder Drittseite, **[U]** ungeprüft. Lizenzen sind vor
dem Bau eines Adapters beim Herausgeber zu prüfen. Aktuelle Zahlen zur Größe der OL-Szenen fehlen meist, die
Rangfolge nach Nutzen ist eine Schätzung.

Stichproben am 26.12.2026 (HTTP erreichbar): Estland Downloadseite, WCS Südtirol, DTM-Datei Trentino, ARSO-Altbestand
Slowenien, ALS-Seite Slowakei, data.public.lu Luxemburg, LAS-Liste Lettland. Inhalte und Lizenzen wurden dabei nicht
erneut geprüft.

## Rangfolge

| Rang | Gebiet | Daten | Lizenz | Haken |
|---|---|---|---|---|
| 1 | Estland | DGM 1 m, LAZ, Orthofoto, ETAK, landesweit [A] | Weitergabe mit Credit [A] | keine dokumentierte Download-API |
| 2 | Südtirol, Trentino | DGM 0,5 m (Südtirol ca. 1480 von 7400 km², sonst 2,5 m) | CC0 / CC BY 4.0 [S] | Südtirol nur teilweise 0,5 m |
| 3 | Slowenien | CLSS 2023–25, 0,5 m, LAZ [S]; Altbestand 1 m [A] | CC BY 4.0 für CLSS [S] | Downloadweg CLSS nicht gefunden |
| 4 | Slowakei | DMR 5.0 1 m landesweit, LAZ | CC BY 4.0 [A] | Dienste bei der Prüfung in Wartung |
| 5 | Luxemburg | LiDAR 2024 (DGM, DOM, LAZ), Orthofoto 10 cm [A] | CC0 [A] | Orthofoto JP2, kleine Szene |
| 6 | Lettland | LAS landesweit klassifiziert [A], DGM offen nur 20 m | CC BY 4.0 / CC0 | DGM selbst rechnen, große Kacheln, Orthofoto offen |

Italien ist in [italy-2026-12-26.md](italy-2026-12-26.md) vertieft: dort liegt Trentino vor Südtirol, und Emilia-Romagna
rückt nach vorn.

Später: Kroatien (LiDAR nur auf Antrag), Emilia-Romagna, Friaul, Sardinien (Lücken im Gelände), Irland
(Teilgebiete, kein offenes Orthofoto gefunden), Andorra (keine Nachnutzungslizenz genannt), Rumänien (regional,
Formular), Bulgarien (Lizenz und Herkunft unklar, nur http).

Derzeit nicht: Litauen (LiDAR ohne Download), Ungarn (kostenpflichtig), Serbien, Bosnien-Herzegowina (LiDAR noch
nicht veröffentlicht, beobachten), Montenegro, Nordmazedonien, Albanien, Griechenland, Zypern, Island, Färöer,
Moldau, Ukraine.

Koordinatensysteme: die Karten liegen in den vorhandenen UTM-Zonen 28N–36N. Einzelne Quellraster nutzen nationale
Systeme (z. B. EPSG:3301, D96/TM), deren Projektion je Adapter zu prüfen ist.

## Dienste

- Estland: <https://geoportaal.maaruum.ee/eng/spatial-data/elevation-data/download-elevation-data-p664.html>,
  Lizenz <https://geoportaal.maaruum.ee/opendata-licence>
- Südtirol (WCS): <https://geoservices9.civis.bz.it/geoserver/ows?service=WCS&version=2.0.1&request=GetCapabilities>
- Trentino: `https://siatservices.provincia.tn.it/stemdata/2014_lidar_dtm_asc/` (Kacheln 500 m, ohne
  Projektionsdatei, EPSG:25832)
- Slowenien: <https://clss.si/>, Altbestand `https://gis.arso.gov.si/lidar/dmr1/` (Lizenz [U]),
  <https://ipi.eprostor.gov.si/wfs-si-gurs-kn/wfs?service=WFS&request=GetCapabilities>
- Slowakei: <https://www.skgeodesy.sk/geoportal-en/zbgis/als/>
- Luxemburg: <https://data.public.lu/fr/datasets/lidar-2024-releve-3d-du-territoire-luxembourgeois/>
- Lettland: <https://s3.storage.pub.lvdc.gov.lv/lgia-opendata/las/LGIA_OpenData_las_saites.txt>
- Kroatien: <https://dgu.gov.hr/otvoreni-podaci/6596>
- Andorra: <https://www.cartografia.ad/dades-lidar>

## Lücken in unterstützten Ländern

Aus [geodaten-kandidaten-2026-12-08.md](geodaten-kandidaten-2026-12-08.md):

- Portugal: keine Genehmigungshinweise; offene Quellen ICNF (RNAP, Natura 2000) und DGT (CAOP)
- Spanien: keine Genehmigungshinweise; MITECO (Schutzgebiete, Natura 2000, öffentliche Nutzwälder)
- Niedersachsen: Denkmale fehlen (Issue #205)
- Thüringen: kein Gelände; OpenDEM/OpenDTM-DE (Stand April 2024, Kacheln 3,34 GB) als Ersatz
