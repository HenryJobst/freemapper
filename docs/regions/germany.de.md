# Deutschland: Daten je Bundesland

[English](germany.md) · [README](../../README.de.md#unterstützte-länder)

Was freemapper in den 16 Bundesländern liest.

| Bundesland | Daten | nDOM-Vorlage | Hinweise |
|---|---|---|---|
| Brandenburg | LGB, auch das vollständige ALKIS; Stadtbäume von Potsdam und Frankfurt (Oder) | Laser-nDOM, 0,2 m | Mauern, Zäune, Hecken und Brücken aus dem vollständigen ALKIS und die Bäume von Potsdam und Frankfurt (Oder) |
| Berlin | LGB, ALKIS, Baumkataster, K5, Straßenbefahrung und Register vom Geoportal Berlin | aus dem bildbasierten Oberflächenmodell, 0,2 m | Plätze nur als Kandidaten; Überdachungen als Kartenobjekte; Treppen, Mauern, Zäune, Hecken, Bäume und weiteres Straßenzubehör als Kandidaten; Karte 1:5000 (K5) als Vorlage |
| Sachsen | GeoSN | DOM1 − DGM1, 1 m | Plätze nur als Kandidaten; Straßenflächen mit Grünstreifen; Bäume aus dem Baumkataster von Leipzig |
| Sachsen-Anhalt | LVermGeo | DOM1 − DGM1, 1 m | Karte in UTM-Zone 32 (EPSG:25832); Plätze nur als Kandidaten; Felswände, Quellen, Dämme und weitere Einzelobjekte als Kandidaten aus dem Landschaftsmodell (ATKIS Basis-DLM) |
| Hamburg | LGV | bDOM − DGM1, 1 m (Stand 2022) | Karte in UTM-Zone 32 (EPSG:25832); Höhenmodelle älter als das Luftbild (2026); Straßenbäume mit Kronendurchmesser; Geländer, Zäune, Mauern, Bordsteine und Treppen aus der Feinkartierung |
| Hessen | HVBG (auch das vollständige ALKIS und das Landschaftsmodell) | DOM1 − DGM1, 1 m (Laserscan) | Karte in UTM-Zone 32 (EPSG:25832); Luftbild im Sommer beflogen; Plätze nur als Kandidaten; vermessene Treppen aus dem ALKIS; Einzelobjekte aus dem Landschaftsmodell als Kandidaten; Bäume aus dem Baumkataster von Frankfurt am Main |
| Schleswig-Holstein | LVermGeo SH | bDOM − DGM1, 1 m (bildbasiert) | Karte in UTM-Zone 32 (EPSG:25832); Luftbild je nach Gebiet unbelaubt oder belaubt; Oberflächenmodell als ganze Kacheln (105 MB je km²); Wälle, Wasserläufe und Fahrwege als Kandidaten; Bäume aus Lübeck, Kiel und Norderstedt |
| Mecklenburg-Vorpommern | LAiV M-V (auch das vollständige ALKIS und das Landschaftsmodell) | DOM1 − DGM1, 1 m | Luftbild als Farbpalette (256 Farben); Höhenmodelle nur innerhalb der Landeskacheln; Treppen, Mauern und Brücken aus dem vollständigen ALKIS |
| Nordrhein-Westfalen | Geobasis NRW (auch das vollständige ALKIS) | DOM1 − DGM1, 1 m (Laserscan) | Karte in UTM-Zone 32 (EPSG:25832); OSM aus den Auszügen der Regierungsbezirke; Mauern, Treppen, Brücken und Einzelbäume aus dem ALKIS; Bäume aus den Baumkatastern von Köln und Dortmund |
| Niedersachsen | LGLN (auch das vollständige ALKIS) | DOM1 − DGM1, 1 m (Laserscan) | Karte in UTM-Zone 32 (EPSG:25832); Oberflächenmodell oft Jahre älter als das Luftbild; Brücken, Brunnen und Mauern aus dem vollständigen ALKIS |
| Rheinland-Pfalz | LVermGeo RP (auch das Landschaftsmodell) | DOM1 − DGM1, 1 m (Laserscan) | Karte in UTM-Zone 32 (EPSG:25832); Luftbild im Sommer beflogen (als Flugdatum gilt das Erstellungsdatum), jenseits der Landesgrenze weiß; Denkmäler, Wasserläufe und Waldwege als Kandidaten aus dem Landschaftsmodell |
| Saarland | LVGL | DOM1 − DGM1, 1 m (Laserscan 2025) | Karte in UTM-Zone 32 (EPSG:25832); Höhenmodelle als 1-km-Kacheln aus den Landkreis-Archiven; Vorlagen jenseits der Landesgrenze leer |
| Baden-Württemberg | LGL | nDOM1, 1 m (aus den Luftbildern eines Sommerflugs) | Karte in UTM-Zone 32 (EPSG:25832); Höhenmodelle als 1-km-Kacheln aus den 2-km-Archiven; Luftbild jenseits der Landesgrenze weiß; das Kataster kennt keine Überdachungen |
| Bremen | Landesamt GeoInformation Bremen, auch das vollständige ALKIS | DOM1 − DGM1, 1 m (Laserscan 2017, Bremerhaven 2015) | Karte in UTM-Zone 32 (EPSG:25832); Höhenmodelle acht bis zehn Jahre älter als das Luftbild; Luftbild jenseits der Landesgrenze weiß, Vorlagen dort leer; Treppen, Stützmauern und Brücken aus dem ALKIS |
| Bayern | Bayerische Vermessungsverwaltung; Gebäude aus den LoD2-Kacheln, Nutzung aus den Dateien der Kreise | DOM20 − DGM1, auf 1 m verkleinert (aus den Luftbildern des Bildflugs) | Karte in UTM-Zone 32 (EPSG:25832), auch östlich von 12° O; das Kataster hat keinen Dienst, freemapper lädt Dateien: Gebäude 3 bis 160 MB je 2-km-Kachel, Nutzung 2 bis 13 MB je Kreis, Oberflächenmodell etwa 45 MB je km²; keine Treppen, Mauern und Böschungen aus dem Kataster |
| Thüringen | TLBG (GDI-Th), CC BY 4.0; Gebäude und Landnutzung aus dem vereinfachten ALKIS (WFS) | DOM1 und DGM1, 1 m (Laserscan 2014 bis 2025) | Karte in UTM-Zone 32 (EPSG:25832); Höhenmodelle als 1-km-Kacheln, je Kachel aus der neuesten Befliegung (2020 bis 2025, sonst 2014 bis 2019); das Oberflächenmodell stammt aus derselben Befliegung wie das Gelände; Luftbild und Vorlagen jenseits der Landesgrenze leer (ADR 0299) |

In jedem Bundesland außer Sachsen und Sachsen-Anhalt sind die ALKIS-Überdachungen Kartenobjekte und die
Durchfahrten Kandidaten. An einer Grenze zwischen Bundesländern fragt freemapper das Kataster beider Bundesländer ab und liest beide
OSM-Auszüge; Luftbild und Gelände kommen aus dem Bundesland, in dem die Mitte des Kartengebiets liegt. Mehr dazu im
[Handbuch, Kapitel 13](../manual/de.md#13-regionen-und-grenzgebiete). Ein Beispielprojekt je Bundesland liegt unter
[`examples/`](../../examples/README.de.md).
