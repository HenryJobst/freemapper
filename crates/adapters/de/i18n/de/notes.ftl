warning-bdom-tile-unavailable = Oberflächenmodell (bDOM) der Kachel { $tile } nicht verfügbar ({ $error }); dort keine nDSM-Vorlage
warning-bdom-unavailable = Oberflächenmodell (bDOM) nicht verfügbar ({ $error }); keine nDSM-Vorlage für { $tiles }
warning-archive-passed-over = { $model }: Ein Archiv ließ sich nicht lesen ({ $error }); es wurde übergangen, und die Kacheln des Kartengebiets kommen aus den anderen Archiven
warning-archive-directory-kept = { $model }: Ein Archiv ließ sich nicht lesen ({ $error }); verwendet wird sein Verzeichnis aus einem früheren Lauf, eine seither vom LVGL ersetzte Kachel fällt so nicht auf
warning-surface-older-than-orthophoto = Das Oberflächenmodell (bDOM { $surface }) ist älter als das Orthophoto ({ $photo }); neue Gebäude können im nDSM fehlen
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
progress-feinkartierung-none-stored = Keine Hamburger Feinkartierung gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf, um Geländer, Mauern, Treppen und Stadtmobiliar zu erhalten
progress-feinkartierung-removing = Die gespeicherte Hamburger Feinkartierung wird entfernt: Das Kartengebiet liegt nicht mehr in Hamburg
progress-feinkartierung-download = Die Hamburger Feinkartierung (Straßenraum und öffentliches Grün) wird geladen
progress-feinkartierung-features = { $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    } der Feinkartierung { $file }
warning-feinkartierung-layer-kept = Feinkartierung { $file } nicht verfügbar ({ $detail }); die gespeicherte Ebene bleibt
warning-feinkartierung-layer-skipped = Feinkartierung { $file } nicht verfügbar ({ $detail }); Ebene übersprungen
progress-tile-index-download = Kachelübersicht für { $product } wird geladen
progress-tile-cached = { $tile } aus dem Zwischenspeicher
progress-surface-blocks = lese { $count } der { $total } Blöcke der Oberflächenmodell-Kachel { $tile } ({ $megabytes } MB)
progress-surface-whole = die Oberflächenmodell-Kachel { $tile } wird ganz geladen: { $reason }
warning-ndsm-no-cached = Kein nDSM für die Kachel { $tile } im Zwischenspeicher
warning-ndsm-tile-unavailable-cached = nDSM-Kachel { $tile } nicht verfügbar ({ $reason }); die Datei aus dem Zwischenspeicher wird verwendet
warning-ndsm-tile-unavailable-skipped = nDSM-Kachel { $tile } nicht verfügbar ({ $reason }); übersprungen
warning-file-check-failed = Ob { $file } noch aktuell ist, ließ sich nicht prüfen ({ $reason }); freemapper verwendet die Datei aus dem Zwischenspeicher und fragt für die übrigen Dateien dieses Servers nicht mehr nach
warning-ldbv-no-buildings-file = Für die Kachel { $tile } liegt auf dem Server keine Gebäudedatei; der Karte können dort Gebäude fehlen
progress-ndsm-not-published = Für die Kachel { $tile } ist keine nDSM-Punktwolke veröffentlicht
progress-ndsm-cached = nDSM { $tile } aus dem Zwischenspeicher
warning-point-cloud-unavailable-cached = Punktwolke { $tile } nicht verfügbar ({ $reason }); die Datei aus dem Zwischenspeicher wird verwendet
warning-osm-nrw-nearest = Kein Kreis-Auszug für Nordrhein-Westfalen liegt näher als 100 m am Gebiet; der nächste wird gelesen, { $district }
progress-sh-bdom-download = bDOM-Kachel { $tile } wird geladen ({ $megabytes } MB, { $index } von { $total })
progress-sh-dgm-not-in-atom = Die DGM1-Kachel { $tile } liegt nicht im INSPIRE-ATOM-Verzeichnis; ihre XYZ-Datei wird geladen ({ $megabytes } MB)
progress-sh-dgm-atom-unreadable = Die DGM1-Kachel { $tile } aus dem INSPIRE-ATOM-Verzeichnis lässt sich nicht lesen ({ $error }); ihre XYZ-Datei wird geladen ({ $megabytes } MB)
progress-sh-tile = Kachel { $tile }: { $text }
progress-sh-download-again = Kachel { $tile }: Der Download lässt sich nicht lesen ({ $message }); er wird noch einmal geladen
warning-sh-portal-no-date = Das Downloadportal nennt kein Datum für die Kachel { $tile }, { $model }
warning-sh-dgm-xyz-used = Die DGM1-Kachel { $tile } liegt nicht im INSPIRE-ATOM-Verzeichnis; ihre XYZ-Datei aus dem Downloadportal wurde verwendet
warning-sh-dgm-xyz-used-unreadable = Die DGM1-Kachel { $tile } aus dem INSPIRE-ATOM-Verzeichnis lässt sich nicht lesen ({ $error }); ihre XYZ-Datei aus dem Downloadportal wurde verwendet
warning-tlbg-surveys-mixed = die Höhen dieses Kartengebiets stammen aus zwei Befliegungen des TLBG: { $older } für { $names }, { $newer } für die übrigen Kacheln; Höhenlinien und nDOM verbinden Höhen, zwischen deren Messung Jahre liegen
warning-list-unreadable-kept = { $model }: Die Kachelliste ließ sich nicht lesen ({ $error }); die Liste aus einem früheren Lauf wurde verwendet
warning-portal-list-unreadable-kept = { $model }: Die Kachelliste des Downloadportals ließ sich nicht lesen ({ $error }); die Liste aus einem früheren Lauf wurde verwendet
warning-surface-much-older = Das { $model } ist vom { $surface }, das Orthophoto vom { $flight }. Im nDSM können neuere Gebäude und Bäume fehlen.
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
warning-hvbg-undated = Die Metadatenliste hat kein lesbares Bildflugdatum für die Kachel { $tiles }; die Projekteinträge dazu haben kein Flugdatum
warning-hvbg-undated-more = Die Metadatenliste hat kein lesbares Bildflugdatum für die Kachel { $tiles } und { $more } weitere; die Projekteinträge dazu haben kein Flugdatum
warning-hvbg-list-unreadable-older = Die neue HVBG-Metadatenliste { $name } ließ sich nicht lesen ({ $detail }); die ältere Liste { $older } wird verwendet
warning-lgln-no-date = { $model }: kein Datum ({ $error })
warning-mv-list-failed-date-kept = { $error }; das gespeicherte Modell behält sein vermerktes Datum
warning-mv-cells-empty = { $model }: { $count ->
        [one] 1 Zelle innerhalb der Kacheln von Mecklenburg-Vorpommern hat
       *[other] { $count } Zellen innerhalb der Kacheln von Mecklenburg-Vorpommern haben
    } keine Höhe
warning-mv-centre-no-date = { $model }: kein Datum für die mittlere Kachel { $tile }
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
