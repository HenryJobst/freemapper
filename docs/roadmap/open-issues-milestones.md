# Meilensteinplan für offene Issues

Stand: 2026-12-25 (W02 und W22 sind erledigt, die übrige Planung ist vom 2026-12-11). Die Reihenfolge ist ein Vorschlag nach Dringlichkeit, Nutzerwirkung und Abhängigkeiten.

## Planung

- Ein Meilenstein ist ein Arbeitsfenster von ungefähr einer Woche. `W01`, `W02` usw. sind Reihenfolge, keine Kalenderwochen und keine zugesagten Termine.
- Es gibt keine vorhandenen GitHub-Meilensteine; die folgenden Namen und Issue-Zuordnungen werden auch dort angelegt.
- Ein Issue pro Meilenstein ist keine Aufwandsschätzung. Vor allem #142, #196, #220, #221, #224, #226, #227, #232 und #235 sind breit genug, dass vor Beginn ein kleineres, abnehmbares Arbeitspaket festgelegt oder das Issue geteilt werden sollte. Auch #255 und #236 können je nach Umfang der nötigen Adapter- bzw. MCP-/CLI-Änderungen mehr als eine Woche beanspruchen; ihr Wochenziel ist zunächst ein belastbarer erster Abschluss bzw. vertikaler Schnitt.
- #255 steht zuerst, weil es eine ausdrücklich genannte Frist zum 01.01.2027 hat. #516 kommt vor #517, da #517 vom CPUI-Upgrade abhängt und #516 nach ADR 0012 nicht vor dem 24.12.2026 eingeplant werden soll.
- #472 hängt von Rückmeldungen zu bekannten Waldgebieten ab. Der Meilenstein ist ein begrenztes Auswertungsfenster; fehlen Rückmeldungen, wird er verschoben und blockiert die übrige Reihenfolge nicht.

## Wochenfolge und Ticketzuordnung

| Woche | GitHub-Meilenstein | Issues | Ziel / Abhängigkeit |
|---|---|---|---|
| W01 | Lizenzlage klären | #255 | AdV-GR 4.1 anhand von Primärquellen prüfen und Lizenz-/Credit-Angaben aktualisieren; Frist 01.01.2027. |
| W02 | Betriebszuverlässigkeit (erledigt) | #523, #513, #500, #493 | Überlebende Mutanten mit Tests abdecken; Fehlermeldungen bei Dienstausfall um den Statusseiten-Link ergänzen. |
| W03 | Native Oberfläche aktualisieren | #516 | CPUI nach Ablauf der Zwei-Wochen-Frist aktualisieren und die GUI-Regressionsprüfungen durchführen. |
| W04 | Native Bedienung und Plattformen | #517, #453 | Pinch-Zoom nach #516 umsetzen; GUI auf den noch ungeprüften Plattformen praktisch starten und bedienen. |
| W05 | Vorschau und Trainingskartenfehler | #236, #276 | Objektzahlen vor dem Lauf sichtbar machen; die helle Fläche in der Ansicht „Ohne Wege“ beheben. |
| W06 | Trainingskarte: Review-Folgen I | #142 | Einen klar abgegrenzten Satz von Korrekturen und Tests aus den offenen Review-Punkten festlegen und abschließen. Issue vor Beginn in Teilpakete zerlegen. |
| W07 | Trainingskarte: Review-Folgen II | #196 | Offene Regeln, Determinismus und Messlücken einzeln entscheiden; nur ein priorisiertes Teilpaket in dieser Woche umsetzen. |
| W08 | OCAD-Kompatibilität feststellen | #233, #230 | Georeferenz und OCAD-Lesbarkeit mit OpenOrienteering Mapper prüfen; Befunde liefern die Basis für die Ausgabe-Arbeit. |
| W09 | OCAD-Symbole spezifizieren | #226 | Verhalten, Symbolsatz-Rechte und Zielumfang festlegen; das breite Issue vor Implementierung in prüfbare Schritte teilen. |
| W10 | OCAD-Symbolgeometrie | #232 | Abhängig von #230 und der Umfangsentscheidung in #226; zunächst einen Symboltyp vertikal umsetzen und prüfen. |
| W11 | Länder-Reihenfolge festlegen | #227 | Länderübersicht und priorisierte Auswahl der nächsten Adapter erstellen; daraus die Reihenfolge weiterer Quellenarbeit ableiten. |
| W12 | Datenquellen in MV und Saarland prüfen | #200, #189 | Je Quelle Lizenz/Abdeckung/Mehrwert prüfen; Adapterbau nur bei belegtem Zusatznutzen. #227 gibt den Auswahlrahmen. |
| W13 | Denkmale Niedersachsen | #205 | Bekannte Quelle einbinden und ShareAlike-Behandlung klären, bevor die gefilterten Daten ausgeliefert werden. |
| W14 | Öffentliche Quellenübersicht | #237 | Daten aus Adapterinformationen für die Website aufbereiten; fehlende Manifestfelder und Änderungen am separaten Website-Repo einplanen. |
| W15 | Geländeschwellen validieren | #472 | Rückmeldungen aus bekannten Waldgebieten sammeln und Schwellenwerte beurteilen; bei fehlenden Beiträgen später erneut einplanen. |
| W16 | Geländeerkennung einstellbar machen | #225 | Aus den festen Parametern einen kleinen Satz sinnvoller, geprüfter Einstellungen auswählen und durch CLI/Projektkonfiguration führen. |
| W17 | GIS-Zwischenergebnisse | #224 | Zielformat und minimalen Exportumfang festlegen; als erstes vertikales Paket einen GIS-Export mit Attributen und Credits liefern. |
| W18 | Koordinatensystem wählbar | #221 | CRS-Auswahl einschließlich Nordabweichung/Meridiankonvergenz spezifizieren; vor Umsetzung in Teilpakete teilen. |
| W19 | Sentinel-2-Vorlage | #223 | Quelle, Szenenauswahl und Lizenz klären; danach optionalen Download als eigenständigen Schritt umsetzen. |
| W20 | Online-Vorlagen | #222 | Machbarkeit in OpenOrienteering Mapper und plattformübergreifendes Verhalten nachweisen; dann minimalen Online-Modus umsetzen. |
| W21 | Symbolzuordnung überschreibbar | #235 | Projektformat und Regeln für Geometrie, Symbolsatz und Mindestabstände festlegen; zunächst einen Adapter/Klassentyp durchgehend unterstützen. |
| W22 | MTBO-Kartenart (erledigt) | #220 | Norm und Symbolsatzrechte klären, dann minimalen OSM-Wege-Prototyp mit Maßstabs- und Kartenartprüfung liefern. |
| W23 | Indoor-Karten (ISInOM 2027) | #530, #531, #537, #532, #533, #534, #535, #536 | Neue Kartenart nach ISInOM 2027 (CC BY 4.0, verbindlich ab 01.01.2027): erst Entscheidung und Symbolsatz, dann Kartenart und Etagenblatt, danach Import (GeoJSON/DXF, IFC) und Prüfregeln, zuletzt Ausgabe und Dokumentation. Stufenweise; Reihenfolge innerhalb des Meilensteins nach Abhängigkeiten. |

### Abgleich für W23

- [#530 – Entscheidung](https://github.com/HenryJobst/freemapper/issues/530): Für `indoor` gilt der W23-Bereich 1:300 bis 1:1500 mit 1:700 als Basis und üblichem Maßstab. ISInOM §3.1 gibt die Basis und die proportionale Vergrößerung für Karten- und Bahnsymbole vor. 1:1500 ist dort ein Beispiel für eine Verkleinerung der Karte bei unveränderter Symbolgröße. Der Bereich und die Begrenzung auf Faktor 4 sind Vorgaben für die Umsetzung in freemapper. Der größte Faktor im W23-Bereich ist 700/300 und liegt damit unter 4.
- [#531 – Symbolsatz](https://github.com/HenryJobst/freemapper/issues/531): Die originale ISInOM-2027-OMAP, die Lizenzangabe und ein Test für die Symbolskalierung liegen lokal vor. Die Zuordnung zu Objektklassen, die Credits in der erzeugten Karte und im Handbuch sowie der Öffnungstest in Mapper sind noch offen.
- [#537 – Core](https://github.com/HenryJobst/freemapper/issues/537) und [#532 – Etagenblatt](https://github.com/HenryJobst/freemapper/issues/532): Die Maßstabsregel und das lokale CRS werden zuerst im Vertrag definiert. Nach Core-Release und Pin folgt das Indoor-Projekt mit einem Etagenblatt bis DIN A3, ohne Geodatenabruf. Vektorimport, IFC, Prüfregeln und die fertige Ausgabe folgen in #533 bis #536.
- Beim Etagenblatt setzt W23 die DIN-A3-Empfehlung aus ISInOM §3.5 als Obergrenze um. ISInOM §3.4 lässt die Nordung frei. Das lokale CRS und der Verzicht auf Nordlinien sind Entscheidungen für das Projektformat.
- Für [#533 – Import](https://github.com/HenryJobst/freemapper/issues/533) und [#535 – Prüfregeln](https://github.com/HenryJobst/freemapper/issues/535) gelten die Symbolbedingungen der Norm. 1222 kennzeichnet physisch nicht belaufbare Bereiche. Die drei sichtbaren Striche von 512.2 gelten, wenn das Zeichen hinter einer Treppe eingesetzt wird. Bei einem Aufzug ohne Halt sind 521 oder 1101 möglich und die Türöffnung soll sichtbar bleiben.
- Hallen-OL als eigener Typ `gym` und freie Schulhofmaßstäbe sind gewünschte Erweiterungen außerhalb der derzeitigen W23-Tickets. Für `gym` gilt die gewünschte Untergrenze 1:100. Die Papiergrößen der Hallensymbole sind noch zu entscheiden.

## Prioritätsstufen

1. **Jetzt zuerst:** #255.
2. **Native GUI und direkte Bedienbarkeit:** #516, #517, #453, #236, #276.
3. **Bestehende Kartenqualität:** #142, #196, #472, #225.
4. **Ausgabe und Interoperabilität:** #233, #230, #226, #232, #224, #221.
5. **Datenabdeckung und neue Fähigkeiten:** #227, #200, #189, #205, #237, #223, #222, #235, #530–#536 und #537 (Indoor).

Die Reihenfolge innerhalb der Stufen berücksichtigt Abhängigkeiten. Sie sollte nach jedem Wochenfenster anhand erledigter Arbeit, neuem Nutzerfeedback und der offenen Frist von #255 überprüft werden.
