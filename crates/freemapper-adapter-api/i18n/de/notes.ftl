# Fortschrittszeilen und Warnungen der Engine (ADR 0092, Stufe 3). Englisch ist die Referenz.

note-warning = Warnung: { $text }

warning-other-zone = Das Kartengebiet liegt in UTM-Zone { $zone } (EPSG:{ $epsg }); freemapper lädt alles in dieser Zone neu
warning-other-crs = Das Kartengebiet liegt in einem anderen Gitter (EPSG:{ $epsg }); freemapper lädt alles in diesem Gitter neu
warning-other-state = Das Kartengebiet liegt jetzt in den Daten eines anderen Bundeslands; freemapper lädt alles neu
warning-no-orthophoto = Für diesen Kartenausschnitt gibt es kein Orthofoto; die Karte hat keine Orthofoto-Vorlage
warning-open-sources-buildings = die Gebäude kommen aus OpenStreetMap: Das Gebäuderegister trägt eine Veröffentlichungsbeschränkung
warning-open-sources-orthophoto = die Karte hat kein Orthophoto: Seine Quelle trägt eine Veröffentlichungsbeschränkung
warning-no-terrain = Für diese Region gibt es noch kein Geländemodell; die Karte hat keine Vorlagen für Schummerung, Hangneigung, Relief und nDOM, keine Höhenlinien und keine Geländekandidaten (Böschungen, Kuppen, Senken, Felswände), und Treppen bekommen ihre Richtung von der langen Seite
warning-terrain-area-uncovered = { $model } hat für { $percent } % des Kartengebiets keine Höhen (Meer, Ausland oder Datenlücke); dort gibt es keine Höhenlinien, Schummerung oder Neigung
warning-terrain-general-model = { $percent } % des Kartengebiets haben kein Geländemodell aus LiDAR HD; die Höhen dort kommen aus dem allgemeinen Höhenmodell des IGN, das gröber sein kann
warning-terrain-coarse-source = Das Geländemodell Spaniens hat eine Zellgröße von 5 m (IGN, aus PNOA-LiDAR); Höhenlinien, Schummerung und Neigung sind gröber als aus einem 1-m-Modell, und kleine Böschungen, Kuppen und Gruben gehen verloren
warning-terrain-coarse-rer-share = { $percent } % des Kartenausschnitts haben kein LiDAR-Geländemodell mit 0,5 m; die Höhen kommen dort aus dem 5-m-Modell der Region, Höhenlinien, Schummerung und Hangneigung sind dort gröber, kleine Böschungen, Kuppen und Senken fehlen
warning-terrain-coarse-pab-share = { $percent } % des Kartenausschnitts haben kein LiDAR-Geländemodell mit 0,5 m; die Höhen kommen dort aus dem 2,5-m-Modell der Provinz, Höhenlinien, Schummerung und Hangneigung sind dort gröber, kleine Böschungen, Kuppen und Senken fehlen
warning-orthophoto-rer-share = Für { $percent } % des Kartenausschnitts gibt es kein offenes Orthofoto der Emilia-Romagna; die Vorlage ist dort weiß
warning-terrain-coarse-osni = Die Höhen in Nordirland kommen aus dem OSNI 50 m DTM mit einer Höhe alle 50 m; Höhenlinien, Schummerung und Neigung zeigen nur die grobe Form des Geländes, und Böschungen, Kuppen, Gruben und kleine Hügel gehen verloren
warning-terrain-coarse-osni-share = { $percent } % des Kartengebiets haben kein LiDAR aus Nordirland; die Höhen dort kommen aus dem OSNI 50 m DTM mit einer Höhe alle 50 m, deshalb zeigen Höhenlinien, Schummerung und Neigung dort nur die grobe Form des Geländes, und Böschungen, Kuppen, Gruben und kleine Hügel gehen verloren
warning-terrain-coarse-terrain-fifty-share = { $percent } % des Kartengebiets haben kein LiDAR; die Höhen dort kommen aus OS Terrain 50 mit einer Höhe alle 50 m, deshalb zeigen Höhenlinien, Schummerung und Neigung dort nur die grobe Form des Geländes, und Böschungen, Kuppen, Gruben und kleine Hügel gehen verloren
warning-catastro-tiles-missing = Der Gebäudedienst ({ $cadastre }) hat für { $percent } % des Kartengebiets nicht geantwortet; dort können Gebäude fehlen
warning-beyond-coverage = Ein Teil des Kartengebiets liegt außerhalb der unterstützten Bundesländer: im Ausland oder auf See. Die Bundesländer haben dort keine Daten; das Orthophoto kann dort weiß sein, und ALKIS liefert weder Gebäude noch Nutzung
# Eine Warnung, deren Text ein Fehler ist.
warning-error = { $error }

## Die Projektdatei

warning-scale-not-allowed = freemapper.toml: Der Maßstab 1:{ $scale } gehört nicht zu den Maßstäben für { $kind ->
        [schoolyard] Schulhofkarten
       *[sprint] Sprintkarten
    } ({ $allowed }); freemapper-print wird die Karte ablehnen
warning-layer-entry-ignored = freemapper.toml: Eintrag { $key } der { $what ->
        [tree] Baumebenen
        [NAS] NAS-Ebenen
        [set] Zusatzebenen
       *[other] { $german }-Ebenen
    } ignoriert: { $reason ->
        [name] kein einfacher Dateiname
       *[unknown] keine Ebene, die freemapper kennt
    }

## Plattenplatz

warning-disk-space-unreadable = Der freie Plattenplatz von { $path } lässt sich nicht lesen ({ $error }); freemapper prüft ihn deshalb nicht

## Kacheln

warning-tile-changed = { $product }-Kachel { $tile } hat sich beim Anbieter geändert ({ $old } → { $new })
warning-bdom-tile-unavailable = Oberflächenmodell (bDOM) der Kachel { $tile } nicht verfügbar ({ $error }); dort keine nDSM-Vorlage
warning-bdom-unavailable = Oberflächenmodell (bDOM) nicht verfügbar ({ $error }); keine nDSM-Vorlage für { $tiles }
progress-ndsm-from-bdom = nDSM der Kachel { $tile } aus dem Oberflächenmodell (bDOM)

## Höhenmodelle und Orthophotos

word-model = { $kind ->
        [terrain] Geländemodell
        [surface] Oberflächenmodell
       *[orthophoto] Orthophoto
    } ({ $name })
progress-model-download = { $model } wird geladen
progress-model-read = { $model } wird gelesen
warning-model-unavailable = { $model } nicht verfügbar ({ $error }); keine nDSM-Vorlage
warning-model-unavailable-kept = { $model } nicht verfügbar ({ $error }); das am { $fetched } geladene Oberflächenmodell bleibt
warning-model-tile-unavailable = { $model } der Kachel { $tile } nicht verfügbar ({ $error }); dort keine nDSM-Vorlage
warning-archive-passed-over = { $model }: Ein Archiv ließ sich nicht lesen ({ $error }); es wurde übergangen, und die Kacheln des Kartengebiets kommen aus den anderen Archiven
warning-archive-directory-kept = { $model }: Ein Archiv ließ sich nicht lesen ({ $error }); verwendet wird sein Verzeichnis aus einem früheren Lauf, eine seither vom LVGL ersetzte Kachel fällt so nicht auf
warning-model-tiles-missing = { $model }: { $state ->
        [the-map-area] Im Kartengebiet
        [hamburg] In Hamburg
        [hesse] In Hessen
        [north-rhine-westphalia] In Nordrhein-Westfalen
        [schleswig-holstein] In Schleswig-Holstein
        [mecklenburg-vorpommern] In Mecklenburg-Vorpommern
        [lower-saxony] In Niedersachsen
        [bavaria] In Bayern
       *[other] In { $state }
    } { $count ->
        [one] fehlt die Kachel
       *[other] fehlen die Kacheln
    } { $names }; die Vorlagen bleiben dort leer
warning-no-surface-stored = Kein Oberflächenmodell gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um die nDSM-Vorlage zu erhalten
warning-surface-older-than-orthophoto = Das Oberflächenmodell (bDOM { $surface }) ist älter als das Orthophoto ({ $photo }); neue Gebäude können im nDSM fehlen
warning-orthophoto-gaps = das Luftbild hat für { $percent } % des Kartengebiets kein Bild; dort ist es weiß
progress-surface-kept = freemapper behält das am { $fetched } geladene Oberflächenmodell für die nDSM-Vorlage
progress-surface-tiles-kept = freemapper behält das zwischengespeicherte Oberflächenmodell der { $count ->
        [one] Kachel
       *[other] Kacheln
    } { $names } für die nDSM-Vorlage
progress-orthophoto-unchanged = Orthophoto unverändert
progress-orthophoto-unchanged-dated = Orthophoto unverändert ({ $label } { $date })
progress-orthophoto-download = Orthophoto wird vom { $service } von { $provider } geladen
progress-orthophoto-in-leaf = Das Orthophoto wurde am { $date } geflogen, die Bäume waren belaubt; ihre Kronen verdecken, was darunter liegt
progress-orthophoto-bare = Das Orthophoto wurde am { $date } geflogen, die Bäume waren unbelaubt
warning-lgln-orthophoto-kept = Orthophoto (LGLN WMS): { $reason }; das gespeicherte Orthophoto und sein Flugdatum { $date } bleiben
warning-lgln-orthophoto-undated = Orthophoto (LGLN WMS): kein Flugdatum, { $reason }
word-stac-no-image = die STAC-Suche nennt in der Mitte des Kartengebiets kein Bild
word-stac-no-answer = die STAC-Suche gab keine brauchbare Antwort ({ $error })
warning-downloadcenter-no-file = Das Downloadcenter hat keine Datei für { $places }
warning-downloadcenter-no-file-empty = Das Downloadcenter hat keine Datei für { $places }; { $count ->
        [one] die Kachel { $names } blieb
       *[other] die Kacheln { $names } blieben
    } leer
progress-k-five-unchanged = K5-Vorlage unverändert
progress-k-five-download = Karte K5 (1:5000) wird vom WMS des Geoportals Berlin geladen
warning-k-five-unavailable = Die Kartenvorlage K5 ist nicht verfügbar ({ $detail }); übersprungen

## Die Grenze des Bundeslands

progress-beyond-border = Das Kartengebiet reicht über die Grenze des Bundeslands hinaus; jenseits davon sind die Vorlagen dort leer, wo das Orthophoto und die Höhenmodelle von { $provider } enden. ALKIS und OSM kommen aus beiden Bundesländern
progress-beyond-border-no-data = Das Kartengebiet reicht über die Grenze des Bundeslands hinaus; für { $tiles } gibt es keine Daten von { $provider }, die Vorlagen bleiben dort leer

## OSM

warning-osm-extract-missing-kept = Kein OSM-Auszug im Zwischenspeicher; die gespeicherten OSM-Kandidaten vom { $date } bleiben
progress-osm-extract-read = OSM-Auszug { $region } vom { $date } wird gelesen
progress-osm-candidates = { $count ->
        [one] 1 OSM-Objekt als Kandidat
       *[other] { $count } OSM-Objekte als Kandidaten
    }

progress-osm-buildings = Gebäude aus OpenStreetMap: { $count }
## Genehmigungshinweise

progress-permits-fetch = Daten von { $source } für die Genehmigungshinweise werden geholt
progress-permits-osm = OSM-Auszug { $region } vom { $date } wird für die Genehmigungshinweise gelesen
progress-permits-stored = Die gespeicherten Daten der Genehmigungshinweise werden gelesen
warning-permits-source-unreachable = { $source } ließ sich nicht lesen, die Genehmigungshinweise lassen die Quelle aus: { $error }
warning-permits-osm-no-extract = Für dieses Kartengebiet ist kein OSM-Auszug im Zwischenspeicher, die Genehmigungshinweise lassen OSM aus; `freemapper fetch` lädt ihn

## ALKIS

warning-alkis-coverage-unknown = Unbekannt, welches Gebiet die { $cadastre }-Gebäude abdecken; rufen Sie `freemapper fetch` mit Netzverbindung auf, damit es vermerkt wird
progress-alkis-buildings-download = { $cadastre }-Gebäude werden geladen
progress-alkis-buildings = { $count ->
        [one] 1 { $cadastre }-Gebäude
       *[other] { $count } { $cadastre }-Gebäude
    }
warning-alkis-no-buildings = Im Kartengebiet wurden keine { $cadastre }-Gebäude gefunden
warning-buildings-service-down-osm = Die { $cadastre }-Gebäude konnten nicht gelesen werden ({ $error }); die Gebäude stammen stattdessen aus OpenStreetMap
warning-buildings-service-down-kept = Die { $cadastre }-Gebäude konnten nicht gelesen werden ({ $error }); die am { $fetched } geladenen Gebäude bleiben
progress-alkis-skipped = { $count ->
        [one] 1 { $cadastre }-Objekt
       *[other] { $count } { $cadastre }-Objekte
    } übersprungen: { $list }
warning-alkis-buildings-changed = Die { $cadastre }-Gebäude haben sich beim Anbieter geändert ({ $changes })
progress-alkis-no-land-use-stored = Keine { $cadastre }-Nutzung gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um Kandidaten für verbotene Gebiete zu erhalten
progress-alkis-land-use-download = { $cadastre }-Nutzung wird geladen
progress-alkis-land-use-parts = { $count ->
        [one] 1 { $cadastre }-Nutzungsfläche
       *[other] { $count } { $cadastre }-Nutzungsflächen
    }
warning-alkis-land-use-kept = { $cadastre }-Nutzung nicht verfügbar ({ $error }); die gespeicherte Nutzung bleibt
warning-alkis-land-use-removed = { $cadastre }-Nutzung nicht verfügbar ({ $error }); die gespeicherte Nutzung deckt das Kartengebiet nicht mehr ab, freemapper hat sie deshalb entfernt
warning-alkis-land-use-none = { $cadastre }-Nutzung nicht verfügbar ({ $error }); keine Kandidaten für verbotene Gebiete
progress-bdot-filled = { $count } { $what } aus BDOT10k ergänzt, wo EGiB keine liefert ({ $powiat })
warning-bdot-failed = BDOT10k konnte die Lücke in EGiB nicht füllen ({ $what }): { $error }
warning-bdot-instead = EGiB ist nicht erreichbar ({ $error }); stattdessen { $what } aus BDOT10k ({ $powiat })

## Die Berliner Ebenen

progress-berlin-none-stored = Keine Berliner ALKIS-Bauwerke gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um Treppen, Mauern, Bäume und Überdachungen zu erhalten
progress-berlin-removing = Die gespeicherten Berliner Ebenen werden entfernt: Das Kartengebiet liegt nicht mehr bei Berlin
progress-berlin-download = Berliner ALKIS-Bauwerke, Baumkataster, Straßenbefahrung und Punktebenen werden geladen
progress-berlin-features = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } in der Berliner Ebene { $file }
warning-berlin-layer-kept = Berliner Ebene { $file } nicht verfügbar ({ $detail }); die gespeicherte Ebene bleibt
warning-berlin-layer-skipped = Berliner Ebene { $file } nicht verfügbar ({ $detail }); Ebene übersprungen
progress-feinkartierung-none-stored = Keine Hamburger Feinkartierung gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um Geländer, Mauern, Treppen und Stadtmobiliar zu erhalten
progress-feinkartierung-removing = Die gespeicherte Hamburger Feinkartierung wird entfernt: Das Kartengebiet liegt nicht mehr in Hamburg
progress-feinkartierung-download = Die Hamburger Feinkartierung (Straßenraum und öffentliches Grün) wird geladen
progress-feinkartierung-features = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } der Feinkartierung { $file }
warning-feinkartierung-layer-kept = Feinkartierung { $file } nicht verfügbar ({ $detail }); die gespeicherte Ebene bleibt
warning-feinkartierung-layer-skipped = Feinkartierung { $file } nicht verfügbar ({ $detail }); Ebene übersprungen
progress-bdot-roads-none-stored = Keine BDOT10k-Straßen und -Wege gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um die Straßen und Wege des Registers zu erhalten
progress-bdot-roads-removing = Die gespeicherten BDOT10k-Straßen und -Wege werden entfernt: Das Kartengebiet liegt nicht mehr in Polen
progress-bdot-roads-download = Die BDOT10k-Straßen und -Wege werden geladen
progress-bdot-roads-features = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } der BDOT10k-Ebene { $file }
warning-bdot-roads-layer-kept = BDOT10k { $file } nicht verfügbar ({ $detail }); die gespeicherte Ebene bleibt
warning-bdot-roads-layer-skipped = BDOT10k { $file } nicht verfügbar ({ $detail }); Ebene übersprungen
error-extra-layer-unknown = keine Ebene von { $folder }
warning-berlin-buildings-missing = Für dieses Gebiet in Berlin sind keine ALKIS-Gebäude gespeichert; rufen Sie `freemapper fetch` auf, um sie vom Geoportal Berlin zu laden

## Die vollständigen ALKIS-Ebenen (NAS)

progress-nas-none-stored = Keine vollständigen ALKIS-Bauwerke gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um Mauern, Zäune, Hecken und Brücken zu erhalten
progress-nas-removing = Die gespeicherten vollständigen ALKIS-Ebenen werden entfernt: Das Kartengebiet liegt nicht mehr in einem Bundesland mit NAS-Dienst
warning-nas-folder-outside = Vollständige ALKIS-Ebenen übersprungen ({ $folder } führt aus dem Projektordner hinaus)
progress-nas-download = Die vollständigen ALKIS-Bauwerke (NAS) werden geladen
progress-nas-features = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } in der ALKIS-NAS-Ebene { $file }
progress-nas-skipped = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } der ALKIS-NAS-Ebene { $file } übersprungen: { $list }
warning-nas-layer-kept = ALKIS-NAS-Ebene { $file } nicht verfügbar ({ $detail }); die gespeicherte Ebene bleibt
warning-nas-layer-skipped = ALKIS-NAS-Ebene { $file } nicht verfügbar ({ $detail }); Ebene übersprungen

## Die Objekte eines Landschaftsmodells (ATKIS Basis-DLM)

progress-dlm-none-stored = Keine Objekte des ATKIS Basis-DLM gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um Quellen, Höhlen, Türme, Denkmäler und Brunnen zu erhalten
progress-dlm-removing = Die gespeicherten Ebenen des ATKIS Basis-DLM werden entfernt: Das Kartengebiet liegt nicht mehr in einem Bundesland, das es anbietet
warning-dlm-folder-outside = Ebenen des ATKIS Basis-DLM übersprungen ({ $folder } führt aus dem Projektordner hinaus)
progress-dlm-download = Die Objekte des ATKIS Basis-DLM werden geladen
progress-dlm-features = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } in der Ebene { $file } des ATKIS Basis-DLM
progress-dlm-skipped = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } der Ebene { $file } des ATKIS Basis-DLM übersprungen: { $list }
warning-dlm-layer-kept = Ebene { $file } des ATKIS Basis-DLM nicht verfügbar ({ $detail }); die gespeicherte Ebene bleibt
warning-dlm-layer-skipped = Ebene { $file } des ATKIS Basis-DLM nicht verfügbar ({ $detail }); Ebene übersprungen

## Baumkataster

progress-trees-none-stored = Kein städtisches Baumkataster gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um die Einzelbäume zu erhalten
progress-trees-removing = Die gespeicherten Baumkataster werden entfernt: Das Kartengebiet liegt nicht mehr in einer Stadt mit Baumkataster
warning-trees-folder-outside = Städtische Baumkataster übersprungen ({ $folder } führt aus dem Projektordner hinaus)
progress-trees-download = Die städtischen Baumkataster werden geladen
progress-trees-count = { $count ->
        [one] 1 Baum
       *[other] { $count } Bäume
    } aus { $id }
progress-trees-skipped = { $count ->
        [one] 1 Baum
       *[other] { $count } Bäume
    } aus { $id } übersprungen: { $list }
warning-trees-kept = Baumkataster { $id } nicht verfügbar ({ $detail }); das gespeicherte bleibt
warning-trees-skipped = Baumkataster { $id } nicht verfügbar ({ $detail }); Bäume übersprungen

## Vorlagen ableiten

progress-writing = { $path } wird geschrieben
progress-contours-steep = Höhenlinien alle { $interval } m: Das Gelände ist so steil, dass Linien alle { $default } m zusammenlaufen würden; mit einer Äquidistanz von { $default } m im Projekt bleiben sie (`--contour-interval { $default }`)
progress-no-ndsm-recorded = Kein nDSM vermerkt; rufen Sie `freemapper fetch` auf, um die nDSM-Vorlage zu erhalten
warning-ndsm-tile-invalid = Ungültige nDSM-Kachel { $tile } in freemapper.toml; übersprungen
warning-ndsm-not-cached = nDSM { $tile } liegt nicht im Zwischenspeicher; rufen Sie `freemapper fetch` auf
warning-ndsm-unreadable = nDSM { $tile } nicht lesbar ({ $error }); löschen Sie { $path } und rufen Sie `freemapper fetch` auf
warning-surface-unusable = Oberflächenmodell nicht verwendbar ({ $error }); rufen Sie `freemapper fetch` auf

## Downloads und der Zwischenspeicher

progress-downloading = { $url } wird geladen
progress-retry-wait = Der Dienst ist ausgelastet; neuer Versuch in { $seconds } s
progress-downloaded = { $megabytes } MB geladen
progress-downloaded-of = { $megabytes } MB von { $total } MB geladen
progress-tile-index-download = Kachelübersicht für { $product } wird geladen
progress-tile-cached = { $tile } aus dem Zwischenspeicher
progress-surface-blocks = lese { $count } der { $total } Blöcke der Oberflächenmodell-Kachel { $tile } ({ $megabytes } MB)
progress-surface-whole = die Oberflächenmodell-Kachel { $tile } wird ganz geladen: { $reason }
warning-tile-cached-older = Die Kachel { $tile } ({ $product }) kommt aus dem Zwischenspeicher, Stand { $published }; die neuere vom { $newer } wurde nicht geladen
warning-ndsm-no-cached = Kein nDSM für die Kachel { $tile } im Zwischenspeicher
warning-ndsm-tile-unavailable-cached = nDSM-Kachel { $tile } nicht verfügbar ({ $reason }); die Datei aus dem Zwischenspeicher wird verwendet
warning-ndsm-tile-unavailable-skipped = nDSM-Kachel { $tile } nicht verfügbar ({ $reason }); übersprungen
warning-file-check-failed = Ob { $file } noch aktuell ist, ließ sich nicht prüfen ({ $reason }); freemapper verwendet die Datei aus dem Zwischenspeicher und fragt für die übrigen Dateien dieses Servers nicht mehr nach
warning-ldbv-no-buildings-file = Für die Kachel { $tile } liegt auf dem Server keine Gebäudedatei; der Karte können dort Gebäude fehlen
progress-ndsm-not-published = Für die Kachel { $tile } ist keine nDSM-Punktwolke veröffentlicht
progress-ndsm-cached = nDSM { $tile } aus dem Zwischenspeicher
progress-point-cloud-not-published = Für die Kachel { $tile } ist keine Laserpunktwolke veröffentlicht
progress-point-cloud-cached = Punktwolke { $tile } aus dem Zwischenspeicher
progress-photo-tiles = Luftbild-Modell: Kachel { $done } von { $total }
warning-point-cloud-no-cached = Keine Punktwolke für die Kachel { $tile } im Zwischenspeicher; dort gibt es keine Vegetations-Kandidaten
warning-point-cloud-unavailable-cached = Punktwolke { $tile } nicht verfügbar ({ $reason }); die Datei aus dem Zwischenspeicher wird verwendet
warning-point-cloud-unavailable-skipped = Punktwolke { $tile } nicht verfügbar ({ $reason }); dort gibt es keine Vegetations-Kandidaten
warning-point-clouds-unavailable = Die Laserpunktwolken sind nicht verfügbar ({ $reason }); die Vegetations-Kandidaten nutzen die Kacheln aus dem Zwischenspeicher, sofern vorhanden
progress-photo-model = lade das Luftbild-Modell des IGN ({ $megabytes } MB, einmalig)
warning-photo-model-unavailable = Das Luftbild-Modell ist nicht verfügbar ({ $reason }); die Karte hat keinen Bewuchs aus dem Orthophoto
warning-photo-no-orthophoto = Für diesen Kartenausschnitt gibt es kein Orthophoto; die Karte hat keinen Bewuchs aus dem Orthophoto
warning-photo-no-model = Das Luftbild-Modell ist nicht im Cache ({ $path } fehlt); die Karte hat keinen Bewuchs aus dem Orthophoto. `freemapper fetch` online ausführen
warning-photo-no-residential = die gespeicherten OSM-Daten enthalten die Wohngebiete nicht, daher hat die Karte keinen Bewuchs aus dem Luftbild; `freemapper fetch` erneut ausführen
warning-photo-kept-map = die vorhandene Karte nennt templates/candidates-photo.omap nicht: in OpenOrienteering Mapper öffnen (Vorlagen > Vorlage öffnen…) oder die Karte mit force neu schreiben (die alte bleibt als .omap.bak erhalten)
warning-photo-no-residential-area = in diesem Kartenausschnitt ist in OpenStreetMap kein Wohngebiet eingetragen, daher können Privatgärten gefärbt sein; die Flächen aus dem Orthophoto auf Privatgrund prüfen
progress-no-point-clouds = Hier gibt es noch keine Laserpunktwolken für die Vegetation: Das Bundesland veröffentlicht keine, die freemapper lesen kann, oder nicht im Koordinatensystem der Karte
warning-point-clouds-not-fetched = Die Vegetation ist gewählt, aber es sind keine Punktwolken geladen; rufen Sie `freemapper fetch` auf, um sie zu laden
warning-point-cloud-unreadable = Punktwolke { $tile } nicht lesbar ({ $error }); löschen Sie { $path } und rufen Sie `freemapper fetch` auf
warning-osm-extract-nearest = Kein OSM-Auszug liegt näher als 100 m am Gebiet. Der nächste wird gelesen, { $extract }
warning-osm-nrw-nearest = Kein Kreis-Auszug für Nordrhein-Westfalen liegt näher als 100 m am Gebiet; der nächste wird gelesen, { $district }
warning-osm-disk-full-cached = Der Datenträger ist voll, deshalb verwendet freemapper den OSM-Auszug vom { $date } aus dem Zwischenspeicher. Schaffen Sie Platz und rufen Sie `freemapper fetch` erneut auf, um einen neueren zu erhalten
warning-osm-geofabrik-unavailable = Geofabrik nicht verfügbar ({ $error }); der OSM-Auszug vom { $date } aus dem Zwischenspeicher wird verwendet
warning-osm-extract-damaged = Der OSM-Auszug { $file } im Zwischenspeicher ist beschädigt ({ $error }). freemapper hat ihn entfernt
progress-osm-extract-cached = OSM-Auszug { $region } vom { $date } aus dem Zwischenspeicher
progress-osm-extract-download = { $url } wird geladen (etwa { $megabytes } MB)

## Schleswig-Holstein

progress-sh-bdom-download = bDOM-Kachel { $tile } wird geladen ({ $megabytes } MB, { $index } von { $total })
progress-sh-dgm-not-in-atom = Die DGM1-Kachel { $tile } liegt nicht im INSPIRE-ATOM-Verzeichnis; ihre XYZ-Datei wird geladen ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = Die DGM1-Kachel { $tile } aus dem INSPIRE-ATOM-Verzeichnis lässt sich nicht lesen ({ $error }); ihre XYZ-Datei wird geladen ({ $megabytes } MB)
progress-sh-tile = Kachel { $tile }: { $text }
progress-sh-download-again = Kachel { $tile }: Der Download lässt sich nicht lesen ({ $message }); er wird noch einmal geladen
warning-sh-portal-no-date = Das Downloadportal nennt kein Datum für die Kachel { $tile }, { $model }
warning-sh-dgm-xyz-used = Die DGM1-Kachel { $tile } liegt nicht im INSPIRE-ATOM-Verzeichnis; ihre XYZ-Datei aus dem Downloadportal wurde verwendet
warning-sh-dgm-xyz-used-unreadable = Die DGM1-Kachel { $tile } aus dem INSPIRE-ATOM-Verzeichnis lässt sich nicht lesen ({ $error }); ihre XYZ-Datei aus dem Downloadportal wurde verwendet

## Kachellisten und Datumsangaben der Höhenmodelle

warning-model-tile-cells-empty = { $model }, Kachel { $tile }: { $count ->
        [one] 1 Zelle des Kartengebiets hat
       *[other] { $count } Zellen des Kartengebiets haben
    } keine Höhe
warning-tlbg-surveys-mixed = die Höhen dieses Kartengebiets stammen aus zwei Befliegungen des TLBG: { $older } für { $names }, { $newer } für die übrigen Kacheln; Höhenlinien und nDOM verbinden Höhen, zwischen deren Messung Jahre liegen
warning-centre-tile-missing = { $model }: Die Kachel { $tile } in der Mitte des Kartengebiets fehlt, deshalb gibt es kein Datum
warning-centre-tile-unlisted = { $model }: Die Kachelliste nennt die Kachel { $tile } in der Mitte des Kartengebiets nicht, deshalb gibt es kein Datum
warning-list-unreadable-kept = { $model }: Die Kachelliste ließ sich nicht lesen ({ $error }); die Liste aus einem früheren Lauf wurde verwendet
warning-portal-list-unreadable-kept = { $model }: Die Kachelliste des Downloadportals ließ sich nicht lesen ({ $error }); die Liste aus einem früheren Lauf wurde verwendet
warning-surface-much-older = Das { $model } ist vom { $surface }, das Orthophoto vom { $flight }. Im nDSM können neuere Gebäude und Bäume fehlen.

## Rheinland-Pfalz

warning-rp-list-features-unusable = { $count ->
        [one] 1 Eintrag der Kachelliste hat
       *[other] { $count } Einträge der Kachelliste haben
    } keinen brauchbaren Kachelschlüssel; übersprungen
warning-rp-list-unreadable-kept = Die Kachelliste von LVermGeo RP ließ sich nicht lesen ({ $error }); die Liste aus einem früheren Lauf wurde verwendet
warning-rp-metalink-not-kept = Der Metalink von LVermGeo RP wurde nicht aufbewahrt: { $error }
warning-rp-metalink-unreadable-kept = { $model }: Der Metalink von LVermGeo RP ließ sich nicht lesen ({ $detail }); der Metalink aus einem früheren Lauf wurde verwendet
warning-rp-metalink-unreadable = { $model }: Der Metalink von LVermGeo RP ließ sich nicht lesen ({ $detail }); die Kacheln, für die die Kachelliste kein Flugjahr nennt, bleiben deshalb ohne Höhen
warning-rp-tile-without-name = { $model }, Kachel { $tile }: Dieses 1-km-Quadrat hat in der Karte keine Höhen. Die Kachelliste von LVermGeo RP (Laserbefliegung) { $note }, der Dateiname ist deshalb nicht bekannt{ $either ->
        [metalink] , und auch der Metalink nennt keine Datei für sie
       *[none] {""}
    }
warning-rp-centre-no-date = { $model }: Die Kachel { $tile } hat kein Datum: Die Kachelliste von LVermGeo RP (Laserbefliegung) { $note }
word-rp-list-neither = nennt für sie weder ein Flugjahr noch Flugtage
word-rp-list-no-days = nennt für sie keine Flugtage
word-rp-list-no-year = nennt für sie kein Flugjahr
word-rp-list-days-unreadable = nennt für sie Flugtage { $days }, die sich nicht lesen lassen
word-rp-list-disagree = nennt für sie Flugtage { $days } und ein Flugjahr { $year }, die nicht auf ein Jahr passen

## Hessen

warning-hvbg-undated = Die Metadatenliste hat kein lesbares Bildflugdatum für die Kachel { $tiles }; die Projekteinträge dazu haben kein Flugdatum
warning-hvbg-undated-more = Die Metadatenliste hat kein lesbares Bildflugdatum für die Kachel { $tiles } und { $more } weitere; die Projekteinträge dazu haben kein Flugdatum
warning-hvbg-list-unreadable-older = Die neue HVBG-Metadatenliste { $name } ließ sich nicht lesen ({ $detail }); die ältere Liste { $older } wird verwendet

## Niedersachsen

warning-lgln-no-date-unlisted = { $model }: kein Datum, die STAC-Suche nennt in der Mitte des Kartengebiets keine Kachel
warning-lgln-no-date = { $model }: kein Datum ({ $error })

## Mecklenburg-Vorpommern

warning-mv-list-failed-date-kept = { $error }; das gespeicherte Modell behält sein vermerktes Datum
warning-mv-cells-empty = { $model }: { $count ->
        [one] 1 Zelle innerhalb der Kacheln von Mecklenburg-Vorpommern hat
       *[other] { $count } Zellen innerhalb der Kacheln von Mecklenburg-Vorpommern haben
    } keine Höhe
warning-mv-centre-no-date = { $model }: kein Datum für die mittlere Kachel { $tile }

## Nordrhein-Westfalen

warning-list-rows-unusable = { $model }: { $count ->
        [one] 1 Zeile der Kachelliste hat
       *[other] { $count } Zeilen der Kachelliste haben
    } keinen brauchbaren Kachelnamen; übersprungen
warning-list-rows-undated = { $model }: { $count ->
        [one] 1 Zeile der Kachelliste hat
       *[other] { $count } Zeilen der Kachelliste haben
    } kein lesbares Datum
warning-nrw-list-older = { $model }: Die Kachelliste des Servers ist vom { $server } und damit älter als die aufbewahrte vom { $kept }; die aufbewahrte wurde verwendet
warning-nrw-list-no-date = Die Kachelliste nennt kein Datum für die Kachel { $tile }, { $model }

## Nach `init`

note-scale-outside-norm = Hinweis: 1:5000 steht nicht in der Sprintnorm; freemapper-print warnt davor, und die Symbole bleiben bei 100 %
note-scale-unusual = Hinweis: 1:{ $scale } ist für diese Kartenart kein gebräuchlicher Maßstab (gebräuchlich sind { $usual }); Dateien in diesem Maßstab liegen womöglich außerhalb der IOF-Norm

## Die Einzelheit eines Fehlers mit vielen Formen: ein Ort, eine Ebene

error-place-not-an-osm-id = { $id } ist keine OSM-Kennung wie way/992423119
error-place-invalid-answer = Ungültige Antwort der Ortssuche: { $detail }
error-place-not-found = { $id } nicht gefunden. Nominatim führt nur OSM-Objekte mit Tags; ein äußerer Weg eines Multipolygons ohne Tags fehlt dort. Nehmen Sie stattdessen die Multipolygon-Relation (--osm relation/<id>), oder speichern Sie den Umriss als GeoJSON und verwenden Sie --geojson
error-place-is-a-point = { $id } ist ein Punkt, keine Fläche; wählen Sie das Gelände dazu (einen Weg oder eine Relation)
error-place-no-such-part = { $id } hat { $count ->
        [one] 1 Teil
       *[other] { $count } Teile
    }; einen Teil { $part } gibt es nicht
error-place-several-parts = { $id } ist eine Fläche aus { $count } getrennten Teilen ({ $sizes }). Ein Kartengebiet ist ein einzelnes Polygon: Wählen Sie einen Teil mit --part <n> (1 ist der größte), oder speichern Sie den gewünschten Umriss als GeoJSON und verwenden Sie --geojson
error-layer-not-a-world-file = { $path }: keine Weltdatei
error-layer-file = { $path }: { $detail }
error-layer-detail = { $detail }
error-layer-no-preview = Keine Vorschau für { $layer }; Ebenen mit Vorschau: { $names }
error-layer-no-ndsm-published = Für die Kacheln dieses Kartengebiets ist kein nDSM veröffentlicht, deshalb gibt es keine ndsm-Vorlage
error-layer-not-made = { $layer } gibt es noch nicht; rufen Sie { $step ->
        [fetch] freemapper fetch oder run auf (MCP: start_pipeline); nur in Berlin
        [export] freemapper export oder run auf (MCP: start_pipeline)
       *[derive] freemapper derive oder run auf (MCP: start_pipeline)
    }
warning-ocad-no-background = { $error }; die OCAD-Karte bekommt daraus keinen Hintergrund
warning-map-preview-failed = Die Karte ist geschrieben, ihre Vorschau fehlt aber: { $error }
warning-map-kept-outdated = Das Kartengebiet oder die Einstellungen haben sich geändert, seit die Karte geschrieben wurde. Die Karte wurde behalten, die Kandidaten-Layer sind aber neu, deshalb können Objekte in beiden fehlen. Ersetzen Sie die Karte mit --force, um alle zu bekommen (die alte bleibt als .omap.bak erhalten)
warning-training-mtbo-building-gaps = MTBO-Trainingskarte: { $count } Gebäudeabstände unterschreiten das ISMTBOM-Mindestmaß für Durchgänge. Bitte in Mapper prüfen.
warning-training-mtbo-short-ways = Prüfe in Mapper die kurzen gestrichelten Wege der MTBO-Trainingskarte. Die Zahl der Abschnitte unter der ISMTBOM-Mindestlänge beträgt { $count }.
warning-training-mtbo-way-gaps = MTBO-Trainingskarte: Auf { $length } mm Kartenlänge überlagern sich Linien des Wegenetzes oder unterschreiten den ISMTBOM-Mindestabstand. Bitte in Mapper prüfen.
warning-training-no-tree-cover = Die Trainingskarte lässt das offene Gelände der Parks ganz: Die Baumbedeckung (data/tree-cover.tif) fehlt; `freemapper derive` noch einmal ausführen
warning-stored-raster-unreadable = { $path } ist nicht lesbar ({ $error }); die Karte entsteht ohne diese Datei. Löschen Sie die Datei und rufen Sie `freemapper run` noch einmal auf
warning-ocad-no-paper-frames = Der OCAD-Startpunkt hat noch keine Papierrahmen; sie stehen in templates/paper-frame.omap, einer Vorlagenkarte für OOM
warning-paper-frames-left-out = { $count ->
        [one] 1 Papierrahmen liegt
       *[other] { $count } Papierrahmen liegen
    } für eine OOM-Karte zu weit von der Karte entfernt und { $count ->
        [one] fehlt
       *[other] fehlen
    } in templates/paper-frame.omap; ziehen Sie { $count ->
        [one] ihn
       *[other] sie
    } auf der Gebietsseite näher an das Kartengebiet

warning-cnig-catalogue = Die CNIG-Dateiliste für { $product } konnte nicht gelesen werden ({ $reason })
warning-cnig-manual-tiles = Feinere Höhendaten können Sie bei Bedarf im Browser herunterladen ({ $megabytes } MB). Dateien und Zielordner stehen in { $path }
warning-spain-terrain-kept = das am { $fetched } gespeicherte 2-m-Gelände bleibt
warning-spain-second-coverage-file = PNOA-Datei der zweiten Abdeckung { $filename } konnte nicht gelesen werden: { $error }
warning-spain-terrain-fallback = { $percent } % des Geländerasters verwenden das IGN-5-m-Ersatzmodell, weil dort keine gültige MDT02-Zelle vorlag
progress-spain-second-coverage-used = lokale PNOA-MDT02-Daten aus { $count } Kachel(n) verwendet; das IGN-5-m-Modell füllt fehlende Höhen auf
