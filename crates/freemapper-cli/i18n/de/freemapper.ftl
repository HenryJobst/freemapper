# Programmtexte von freemapper, Deutsch (ADR 0092). Englisch ist die Referenz: Jede Sprache hat
# dieselben Kennungen und dieselben Variablen. Texte aus fremden Programmen (Fehler des
# Betriebssystems, Parser-Meldungen) kommen in Variablen an und bleiben, wie sie sind.

## Der Schalter --lang

cli-lang-unknown = Für { $value } hat freemapper keine Texte; vorhanden: { $available }

## init

cli-part-needs-osm = --part wählt einen Teil eines OSM-Gebiets und braucht --osm; mit --place suchen Sie zuerst die Kennung und nehmen dann --osm <id> --part <n>
cli-reading-file = beim Lesen von { $path }
cli-no-area-for-place = Zu „{ $query }“ gibt es kein Gebiet. Besteht der Ort aus mehreren getrennten Teilen, wählen Sie einen mit --osm <id> --part <n>, oder nehmen Sie --geojson
cli-using-place = Gewählt: { $name } ({ $id })
cli-created-project = Projekt { $path } angelegt

## Zwischenspeicher

cli-no-cache-dir = Dieses System hat keinen Ordner für den Zwischenspeicher; geben Sie einen mit --cache-dir an

## fetch, derive, run, export

cli-fetched-tiles = { $count ->
        [one] 1 Kachel geladen
       *[other] { $count } Kacheln geladen
    }
cli-wrote = { $path } geschrieben
cli-kept-map = { $path } behalten (die Datei kann Ihre Arbeit enthalten)
cli-map-lacks-templates = Die Karte verweist noch nicht auf die Bildvorlagen. Fügen Sie sie in OOM hinzu (Vorlagen > Vorlage öffnen …) oder ersetzen Sie die Karte mit --force; die alte bleibt als .omap.bak erhalten.
cli-map-lacks-buildings = Die Karte hat noch keine ALKIS-Gebäude. Um sie zu ergänzen, ersetzen Sie die Karte mit --force; die alte bleibt als .omap.bak erhalten.
cli-map-lacks-canopies = Der Karte fehlen die ALKIS-Überdachungen und Carports (522), die inzwischen Kartenobjekte sind. Um sie zu ergänzen, starten Sie mit --force; die alte Karte bleibt als .omap.bak erhalten.
cli-map-light = Die Grundkarte: { $joined } Linien verbunden, { $left } verdeckte oder zu kleine Objekte in die Kandidaten-Layer gelegt (nichts verschoben)
cli-map-light-kept = Die Kandidaten-Layer enthalten jetzt auch { $left } Objekte oder Abschnitte, die diese Version von der Grundkarte nimmt (mit freemapper:generalized markiert). Die behaltene Karte hat sie noch, sie erscheinen also doppelt. Ersetzen Sie die Karte mit --force, um sie zu bereinigen (die alte bleibt als .omap.bak erhalten).
cli-map-old-candidates = Die Karte nennt noch templates/candidates.omap; dieser Lauf hat sie mit allen Kandidaten gefüllt. Die Kandidaten gibt es jetzt auch in acht Layern, je einer Datei (templates/candidates-*.omap). Die Karte führt sie, wenn Sie sie mit --force ersetzen (die alte bleibt als .omap.bak erhalten), oder Sie fügen sie in OOM selbst hinzu (Vorlagen > Vorlage öffnen …).
cli-paper-frame-kept-map = Die Papierrahmen stehen jetzt in der Vorlagenkarte templates/paper-frame.omap. Die vorhandene Karte bleibt unverändert und führt sie deshalb nicht: Öffnen Sie sie in OpenOrienteering Mapper (Vorlagen > Vorlage öffnen …), oder ersetzen Sie die Karte mit --force (die alte bleibt als .omap.bak erhalten).

## PDF

cli-pdf-without-credits = PDF ohne Quellenangaben: ODbL und dl-de/by-2-0 verlangen, dass Sie die Quellen nennen, wenn Sie die Karte weitergeben; siehe ATTRIBUTION.txt
cli-wrote-pdf = { $path } geschrieben (die Karte ohne Kandidaten)
cli-wrote-pdf-candidates = { $path } geschrieben (der Prüfausdruck: die Karte mit jedem Kandidaten, lagetreu; prüfen Sie sie im Gelände)
cli-wrote-training = { $map } und { $pdf } geschrieben (die Trainingskarte: { $joined } zusammengelegt, { $shifted } verschoben, { $left } weggelassen oder gekürzt)
cli-training-free-ends = Freie Linienenden: { $ways } dort, wo ein Weg auf einen anderen traf, { $others } an anderen Linien
cli-training-apart-left = Die Trainingskarte hat noch { $length } mm (auf dem Papier), an denen Objekte zu wenig Abstand halten; prüfen Sie sie in OOM
cli-kept-training = Trainingskarte { $path } behalten, damit ein Lauf keine überschreibt, die gedruckt oder weitergegeben wurde; zum Erneuern löschen oder --force angeben

## OCAD

cli-ocad-kept = { $path } behalten (die Datei kann Ihre Arbeit enthalten; --force ersetzt sie und behält die alte als .ocd.bak)
cli-ocad-old-candidates = Die OCAD-Karte nennt noch { $path } als Hintergrundkarte; dieser Lauf hat sie mit allen Kandidaten gefüllt. Die Kandidaten gibt es jetzt auch in acht Layern, je einer Datei (-candidates-*.ocd). Die OCAD-Karte führt sie, wenn Sie sie mit --force ersetzen (die alte bleibt als .ocd.bak erhalten), oder Sie fügen sie in OCAD selbst als Hintergrundkarten hinzu.
cli-ocad-wrote = { $count ->
        [one] { $path } geschrieben (1 Objekt)
       *[other] { $path } geschrieben ({ $count } Objekte)
    }
cli-ocad-left-out = Nicht in den OCAD-Karten: { $skipped } Objekte (kein Symbol für OCAD, keine Fläche oder außerhalb der Zeichenfläche von OCAD von ±2 m) und { $dropped } entartete Linienteile oder Löcher.
cli-ocad-load-symbols = Wählen Sie in OCAD Symbol > Farben und Symbole laden von … und nehmen Sie den offiziellen Symbolsatz{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] , den IOF-Schulsatz 2019
       *[other] {" "}ISSprOM 2019
    }; er ersetzt die Platzhaltersymbole von freemapper anhand der Nummern.

## select

cli-select-running = Gebietsauswahl für { $path }: Drücken Sie auf der Seite „Fertig“ oder beenden Sie mit Strg+C.
cli-select-no-browser = Der Browser ließ sich nicht öffnen ({ $error }); öffnen Sie die Adresse oben.

## find

cli-find-place = { $id }  { $name } ({ $category }={ $kind }): { $place }
cli-find-place-no-area = { $id }  { $name } ({ $category }={ $kind }; keine Fläche, kann kein Kartengebiet sein): { $place }
cli-find-hint = Projekt anlegen mit: freemapper init <ordner> --osm { $id }
cli-find-no-area = Keiner dieser Orte hat eine Fläche, die ein Kartengebiet sein kann. Zeichnen Sie das Gebiet mit: freemapper select <ordner>
cli-find-nothing = Zu „{ $query }“ wurde kein Ort gefunden. Versuchen Sie einen anderen Namen oder zeichnen Sie das Gebiet mit: freemapper select <ordner>

## adapters (ADR 0082). Ein Befund eines Manifests kommt in `{ $finding }` mit Datei, Zeile, Schlüssel
## und Code an, auf Englisch.

cli-adapter-skipped = Warnung: Der Adapter in { $folder } wird ausgelassen: { $finding }
cli-adapter-note = Warnung: Der Adapter in { $folder } lädt, aber: { $finding }
cli-adapter-from-project = Warnung: Der Adapter { $adapter } aus dem Projektordner wird verwendet; er darf diese Hosts anfragen: { $hosts }
cli-adapter-overlaps = Warnung: Der Adapter { $adapter } deckt auch Gebiet von { $others } ab; seine Objekte kommen dort auf die Karten
cli-adapter-dir-relative = Warnung: FREEMAPPER_ADAPTER_DIR ist kein absoluter Pfad ({ $path }) und wird ignoriert
cli-adapters-no-project = Warnung: { $path } ist kein Ordner; es wurden keine Adapter eines Projekts gelesen
cli-adapters-export-unknown = Der Adapter { $adapter } wird von keinem Manifest dieses Programms beschrieben, also gibt es nichts zu exportieren; `freemapper adapters list` zeigt die Kennungen
cli-adapters-export-taken = { $path } gibt es schon und es ist nicht leer; exportieren Sie in einen Ordner, den es noch nicht gibt
cli-adapters-export-done = Die { $count } Dateien des Adapters { $adapter } stehen in { $path }. Darin steht nur, was sein Manifest beschreibt; Adressen, die im Code des Programms stehen, fehlen.
cli-adapters-export-next = Ändern Sie die Adressen in manifest.toml, prüfen Sie den Ordner mit `freemapper adapters check` und legen Sie ihn dann nach { $path }: Er ersetzt den eingebauten Adapter ab dem nächsten Start, mit einer Warnung. Löschen Sie den Ordner, ist der eingebaute wieder da.
cli-adapters-overlaps = teilt Gebiet mit: { $others }
cli-adapters-line = { $adapter }  { $name }  { $source }  Revision { $revision }  geprüft { $checked }  Hosts: { $hosts }
cli-adapters-source-built-in = eingebaut
cli-adapters-source-user = aus Ihrem Ordner
cli-adapters-source-project = aus dem Projekt
cli-adapters-never-checked = nie
cli-adapters-user-dir = Ihre Adapter werden aus { $path } gelesen
cli-adapters-no-user-dir = Dieses System hat keinen Ordner für Ihre Adapter; FREEMAPPER_ADAPTER_DIR nennt einen

## adapters allow-host (ADR 0110)

cli-allow-host-added = freemapper darf für { $name } jetzt auch { $host } anfragen. Der Eintrag steht in { $file }; `freemapper adapters disallow-host { $adapter } { $host }` nimmt ihn zurück. Eine Gebietsseite oder ein KI-Assistent, der schon läuft, liest den Eintrag erst nach einem Neustart
cli-allow-host-already = { $host } ist für { $name } schon freigegeben
cli-allow-host-declared = Der Adapter für { $name } nennt { $host } selbst; es gibt nichts freizugeben
cli-allow-host-refused = { $host } lässt sich nicht freigeben: { $reason }
cli-allow-host-unknown-adapter = Es gibt keinen eingebauten Adapter { $adapter }; die eingebauten Adapter sind: { $adapters }
cli-allow-host-folder-adapter = { $adapter } ist ein Adapter aus Ihrem Adapterordner; tragen Sie den Host stattdessen in `[net] hosts` seines Manifests ein
cli-allow-host-no-config = Dieses System hat keinen Konfigurationsordner für freigegebene Hosts
cli-allow-host-write = { $file } ließ sich nicht schreiben: { $detail }
cli-allow-host-unreadable = { $file } lässt sich nicht lesen ({ $detail }); berichtigen oder entfernen Sie die Datei zuerst; es wurde nichts geändert
cli-disallow-host-removed = freemapper fragt { $host } für { $name } nicht mehr an
cli-disallow-host-absent = { $host } war für { $name } nicht freigegeben; es gibt nichts zurückzunehmen
cli-allowed-hosts-unreadable = Warnung: { $file } ließ sich nicht lesen ({ $detail }); es sind keine zusätzlichen Hosts freigegeben
cli-allowed-hosts-ignored = Warnung: { $file }: Der Eintrag { $host } für { $adapter } wird ignoriert: { $reason }
cli-allowed-hosts-no-adapter = freemapper hat keinen eingebauten Adapter dieses Namens
cli-allowed-host-redundant = Warnung: { $host } gehört jetzt zu den Hosts, die der Adapter für { $name } nennt; Ihr Eintrag in { $file } wurde entfernt
cli-adapters-allowed = von Ihnen freigegeben: { $hosts }

## adapters check. Ein Befund kommt in `{ $finding }` wie in den Zeilen oben. `{ $capability }` ist
## ein festes Wort (`rasters`, `alkis-buildings`, `nas`, `osm`), in jeder Sprache dasselbe.

cli-check-adapter = Adapter { $adapter } ({ $name }), Revision { $revision }, Hosts: { $hosts }
cli-check-error = Fehler: { $finding }
cli-check-warning = Warnung: { $finding }
cli-check-passed = { $folder } besteht die Prüfung
cli-check-passed-warnings = { $folder } besteht die Prüfung, mit { $count ->
        [one] einer Warnung
       *[other] { $count } Warnungen
    }
cli-check-failed = { $folder } besteht die Prüfung nicht
cli-check-no-folder = Es gibt keinen Ordner { $folder }
cli-check-live-ok = { $capability } in Ordnung: { $detail }
cli-check-live-failed = { $capability } FEHLGESCHLAGEN: { $detail }
cli-check-live-not-asked = { $capability } nicht angefragt: { $detail }
cli-check-live-box-outside = Das Rechteck liegt nicht innerhalb der Grenze des Adapters { $adapter }; eine Live-Prüfung fragt die Dienste für einen Ort an, den der Adapter abdeckt
cli-check-live-cannot = Die Live-Prüfung kann nicht laufen: { $detail }
cli-check-detail-not-declared = der Adapter erklärt keine
cli-check-detail-stopped = ein früherer Teil ist fehlgeschlagen
cli-check-detail-see-warnings = siehe die Warnungen
cli-check-detail-outside-dataset = das Rechteck liegt außerhalb des Datensatzes
cli-check-detail-objects = { $count ->
        [one] ein Objekt
       *[other] { $count } Objekte
    }
cli-check-detail-layers = { $layers } Ebenen, { $count } Objekte
cli-check-detail-trees = { $count ->
        [one] ein Baum
       *[other] { $count } Bäume
    }
cli-check-detail-extract = { $label }, Datenstand { $date }
cli-check-raster-orthophoto = Luftbild
cli-check-raster-terrain = Geländemodell
cli-check-raster-surface = Oberflächenmodell
cli-check-raster-tiles = { $product }: { $count ->
        [one] eine Kachel
       *[other] { $count } Kacheln
    }

## Aufzählungen im Satz

# Eine Aufzählung im Satz: das letzte Glied nach den anderen, die Kommas verbinden.
cli-list-and = { $first } und { $last }

## Ordnersperre

cli-lock-held = Ein anderer freemapper-Lauf verwendet diesen Ordner (seit { $time }, gestartet { $who }). Warten Sie, bis er fertig ist, oder beenden Sie ihn zuerst.
cli-lock-who-cli = vom Terminal
cli-lock-who-mcp = von einem KI-Agenten (MCP)
cli-lock-who-page = von der Gebietsauswahl-Seite
cli-lock-who-unknown = von einem anderen Programm
cli-lock-failed = Der Projektordner ließ sich für diesen Lauf nicht sperren: { $error }
cli-lock-stuck = Im Weg liegt etwas, das keine Sperrdatei ist und sich nicht entfernen ließ

## Lauf-Routen der Gebietsauswahl-Seite

cli-run-bad-request = Die Optionen für den Lauf sind nicht gültig: { $error }
cli-gui-not-built = Dieses freemapper hat keine Desktop-Anwendung. Bauen Sie es mit `cargo build --release --features gui`, oder nutzen Sie `freemapper select` für die Browser-Seite.
cli-run-no-project = In diesem Ordner gibt es noch kein gespeichertes Projekt. Speichern Sie zuerst das Gebiet.
cli-run-already-running = Für dieses Projekt läuft schon ein Lauf ({ $job }). Warten Sie, bis er fertig ist, oder brechen Sie ihn ab.
cli-run-disk-stops = Nicht genug freier Speicherplatz für den Download: { $messages }
cli-run-busy-elsewhere = Ein anderes Projekt dieses Programms führt gerade einen Lauf aus. Projekte teilen sich den Zwischenspeicher, deshalb läuft immer nur einer. Versuchen Sie es erneut, wenn er fertig ist.
cli-run-nothing-to-cancel = Es läuft nichts, also gibt es nichts abzubrechen.
cli-run-unknown-job = Für dieses Projekt gibt es keinen Lauf { $job }.
cli-status-too-fast = Statusabfragen kommen zu oft. Fragen Sie höchstens fünfmal pro Sekunde.
cli-open-folder-failed = Der Ordner ließ sich nicht öffnen ({ $error }).
cli-open-folder-no-opener = Dieser Rechner hat kein Programm zum Öffnen von Ordnern ({ $program }). Öffnen Sie den Ordner von Hand.
cli-open-folder-missing = Der Projektordner existiert noch nicht. Speichern Sie zuerst das Gebiet.
cli-open-folder-refused = Der Ordnername ist nicht sicher genug, um ihn an den Dateimanager weiterzugeben.
cli-gratic-busy = Eine Karte ist schon auf dem Weg zu Gratic.
cli-gratic-no-map = Dieses Projekt hat noch keine Karte.
cli-gratic-too-large = Die Karte ist größer als 13 MB. Gratic nimmt sie nicht an.
cli-gratic-unreadable = Die Karte ließ sich nicht lesen ({ $error }).
cli-gratic-refused = Gratic hat die Karte nicht angenommen: { $message }
cli-gratic-no-answer = Gratic antwortet nicht, die Karte ist vielleicht nicht angekommen. Bitte die Internetverbindung prüfen und es noch einmal versuchen.
cli-gratic-not-accepted = Die Karte wurde in Gratic nicht rechtzeitig angenommen. Es wurde nichts gesendet.
cli-gratic-closing = Die Karte ist auf dem Weg zu Gratic. Bitte freemapper erst schließen, wenn sie angekommen ist.
cli-gratic-only-base = Nur die Grundkarte wurde gesendet, die Kandidatenebenen nicht.
cli-gratic-left-out = Nicht gesendet, weil die Datei sonst zu groß wäre: { $layers }.
cli-gratic-broken = Nicht gesendet, weil die Datei sich nicht lesen oder nicht für Gratic schreiben ließ: { $layers }.
cli-gratic-why-refused = Gratic hat die Datei mit den Ebenen abgelehnt: { $message }
cli-gratic-why-symbols = Die Karte hat Symbole, die freemapper nicht für Gratic schreiben kann, etwa eigene oder zwei mit derselben Nummer.
cli-gratic-why-size = Die Karte ist zu groß für eine Datei mit Ebenen.
cli-save-running = Für dieses Projekt läuft gerade ein Lauf. Speichern Sie noch einmal, wenn er fertig ist.
cli-select-port-busy = Der Port { $port } auf { $address } lässt sich nicht nutzen ({ $error }); ohne --port wählt das Programm einen freien Port
cli-save-unknown-kind = Unbekannte Kartenart „{ $kind }“. Möglich sind schoolyard, sprint und forest.
cli-save-scale-too-large = Der Maßstab { $scale } ist zu groß.
cli-save-bad-content = Die Inhaltseinstellungen sind ungültig. Es wurde nichts gespeichert.
cli-save-bad-photo-vegetation = Die Einstellung für Bewuchs aus dem Luftbild ist nicht lesbar: { $value }
cli-save-bad-paper-frames = Die Papierrahmen sind ungültig. Es wurde nichts gespeichert.
cli-save-paper-frames-no-project = In diesem Ordner gibt es noch kein Projekt. Speichern Sie zuerst ein Kartengebiet, dann die Papierrahmen.
cli-map-image-none = Erzeugen Sie zuerst die Karte.
cli-map-image-gone = Diese Vorschau gibt es nicht mehr.
cli-map-image-unreadable = Das Vorschaubild ließ sich nicht lesen.
cli-map-image-running = Für dieses Projekt läuft gerade ein Lauf. Die Vorschau lässt sich berechnen, sobald er fertig ist.
cli-map-image-stale = Das gespeicherte Projekt passt nicht mehr zur erzeugten Karte, etwa weil sich Gebiet, Kartenart oder Maßstab geändert haben. Starten Sie zuerst einen Lauf, der die Karte ersetzt („Vorhandene Karte ersetzen“ auf der Seite oder freemapper run --force).
cli-map-image-superseded = Inzwischen wurde eine neuere Vorschau angefordert, deshalb wurde diese nicht berechnet.
cli-map-image-bad-content = Die Inhaltseinstellungen sind ungültig.
cli-map-image-bad-request = Die Anfrage für die Vorschau ist ungültig. Erwartet wird ein JSON-Objekt, gegebenenfalls mit den Inhaltseinstellungen.

## Die Gebietsauswahl-Seite (`web/`, ADR 0096). Die Seite holt jede `page-*`- und `suite-*`-Meldung
## über `api/texts`; ein `{ $name }` bleibt im Text stehen, die Seite setzt den Wert ein. Keine
## Selektoren: Eine Anzahl hat zwei Meldungen, `<id>-one` und `<id>-other`. Die Seite duzt.
## AGENTS.md, das Handbuch und scripts/browser-smoke.md zitieren diese Wörter.

page-title = freemapper – Gebietsauswahl
page-heading = Kartengebiet wählen
page-update-available = freemapper { $version } ist verfügbar. Aktualisieren mit
page-update-notes = Versionshinweise
page-update-title = Aktualisierung verfügbar
page-update-offer = freemapper { $version } ist verfügbar (Sie haben { $current }).
page-update-restart-note = freemapper installiert die signierte Version und startet neu. Nicht gespeicherte Änderungen gehen verloren.
page-update-now = Jetzt aktualisieren
page-update-later = Später
page-update-installing = Neue Version wird geladen und geprüft …
page-update-restarted = freemapper wurde aktualisiert und startet neu mit einer neuen Seite (oder einer neuen Adresse im Terminal). Sie können diesen Tab schließen.
page-folder = Projektordner
page-pick = Ort suchen
page-query-placeholder = z. B. Clara-Zetkin-Schule Strausberg
page-search-button = Suchen
page-searching = Suche …
page-no-results = Nichts gefunden.
page-point-only = nur ein Punkt, keine Fläche
page-draw = Selbst zeichnen
page-rectangle = Rechteck
page-polygon = Polygon
page-finish-polygon = Polygon schließen
page-clear = Löschen
page-hint-rectangle = Klicke zwei gegenüberliegende Ecken in die Karte.
page-hint-polygon = Klicke die Ecken nacheinander. Zum Schließen die erste Ecke anklicken, doppelklicken oder „Polygon schließen“ wählen. Esc bricht ab, Rücktaste nimmt die letzte Ecke zurück.
page-hint-idle = Wähle einen Ort aus der Suche oder zeichne das Gebiet selbst.
page-summary = Gebiet
page-source-osm = Aus OpenStreetMap: { $name }
page-source-drawn = Selbst gezeichnet
page-size = Größe mit Puffer: { $width } × { $height } m
page-tiles-one = { $n } Kachel: { $names }
page-tiles-other = { $n } Kacheln: { $names }
page-download = Download: etwa { $mb } MB
page-download-none = Download: alles schon im Zwischenspeicher
page-download-details = Was geladen wird
page-cached = schon geladen
page-disk = Speicherplatz: { $volumes }
page-disk-volume = { $free } frei, gebraucht etwa { $needed }
page-cache-volume = Zwischenspeicher
page-project-volume = Projektordner
page-no-room = passt nicht auf den Datenträger
page-no-room-skip = Nicht alles passt auf den Datenträger (freemapper lässt { $reserve } frei). Das Laden lässt die markierten Teile aus. Schaffe vorher Platz, wenn du sie brauchst:
page-no-room-stop = Zu wenig Speicherplatz (freemapper lässt { $reserve } frei). Ohne die markierten Teile entsteht keine Karte, deshalb bricht das Laden ab, bevor es etwas lädt. Schaffe vorher Platz:
page-disk-unknown = Den freien Speicherplatz kann freemapper nicht lesen ({ $error }). Es lädt dann ohne Prüfung.
page-too-large = Das Gebiet ist zu groß: höchstens { $max } m Seitenlänge (mit Puffer). Bitte kleiner wählen.
page-outside = Das Gebiet liegt außerhalb der unterstützten Bundesländer ({ $states }); für andere Regionen hat freemapper noch keine Datenquellen.
page-outside-unknown = Das Gebiet liegt außerhalb der Regionen, die freemapper unterstützt; dort hat es noch keine Datenquellen.
page-adapters-failed = Die Luftbilder lassen sich nicht auflisten ({ $detail }). Die Karte zeigt nur OpenStreetMap; alles andere funktioniert.
page-settings = Karte
page-kind = Kartenart
page-schoolyard = Schulhofkarte (1:1000)
page-sprint = Sprintkarte (1:4000)
page-forest = Waldkarte (1:15000)
page-sport = Sportart
page-foot = Fuß-OL
page-mtbo = MTBO
page-scale = Maßstab 1:
page-scale-other = Anderer Maßstab…
page-scale-unusual-notice = Kein üblicher Maßstab. Für diese Kartenart üblich sind { $usual }; freemapper zeichnet sie von 1:{ $min } bis 1:{ $max }. Dateien in diesem Maßstab liegen womöglich außerhalb der IOF-Norm. Bitte bestätigen Sie den Maßstab.
page-scale-confirm = Ich weiß das; die Karte in diesem Maßstab zeichnen
page-paper-format = Papierrahmen
page-paper-none = keiner
page-paper-orientation = Ausrichtung
page-paper-landscape = Querformat
page-paper-portrait = Hochformat
page-paper-name-landscape = { $format } Querformat
page-paper-name-portrait = { $format } Hochformat
page-paper-keep = Rahmen übernehmen
page-paper-delete = Löschen
page-paper-help = Der Rahmen hilft nur, Maßstab und Gebiet zu wählen; zieh ihn mit der Maus. Der nächste Lauf schreibt übernommene Rahmen in die Vorlage templates/paper-frame.omap. Eine neue Karte führt sie; eine vorhandene bleibt unverändert, dort öffnest du die Vorlage in OpenOrienteering Mapper (Vorlagen > Vorlage öffnen …).
page-paper-saved = Papierrahmen gespeichert. Der nächste Lauf schreibt sie in die Vorlage templates/paper-frame.omap. Eine neue Karte führt sie; bei einer vorhandenen öffnest du sie in OpenOrienteering Mapper (Vorlagen > Vorlage öffnen …).
page-map-title = Titel
page-contour-interval = Äquidistanz
page-contour-auto = automatisch
page-steep-slope = Steilheitsschwelle
page-steep-slope-auto = automatisch (27°)
page-steep-slope-hint = Ab diesem Neigungswinkel gilt das Gelände beim Suchen von Böschungen und Felswänden als steil. 27° (automatisch) passt für Hügelland, Parks und Städte. In Felsenstädten, Schluchten und Steinbrüchen ist fast jeder Hang steil, sodass Böschungen und Felswände zu einer Fläche verschmelzen und keine gefunden wird; 55° bis 65° trennt sie. Ein zu hoher Wert lässt nur die steilsten Wände übrig.
page-face-slope = Wandschwelle
page-face-slope-auto = automatisch (70°)
page-open-sources = Nur offene Quellen
page-open-sources-hint = Lässt die Quellen mit Veröffentlichungsbeschränkung weg: In Schweden kommen die Gebäude aus OpenStreetMap und es gibt kein Luftbild, in Flandern gibt es keine Punktwolken.
page-photo = Bewuchs aus dem Luftbild
page-photo-off = Aus
page-photo-candidates = Kandidaten-Layer
page-photo-training = Kandidaten-Layer und Trainingskarte
page-photo-hint = Nur für Sprintkarten. Ein Modell schätzt Bewuchsflächen aus dem Luftbild und lädt beim ersten Mal 98 MB. Die Flächen sind geschätzt: im Gelände prüfen.
page-face-slope-hint = Ab diesem Neigungswinkel wird das Gelände als schwarze Felswandfläche gezeichnet. 70° (automatisch) passt zu Felsenstädten wie Adršpach (5,2 % der Fläche). 65° ergibt mehr und größere schwarze Flächen, auch an steilen Hängen (8,4 %). 75° lässt nur echte Wände übrig, mit lückigen Rändern (2,5 %). Ein zu hoher Wert lässt kaum Flächen übrig.
page-settings-fixed = Das Projekt gibt es schon; Kartenart, Maßstab und Titel stehen in freemapper.toml. Die Äquidistanz lässt sich weiter ändern.
page-save = Speichern
page-saving = Speichere …
page-saved = Gespeichert in freemapper.toml.
page-zone-changed = Gespeichert. Das Gebiet liegt jetzt in einer anderen UTM-Zone; freemapper ruft seine Daten beim nächsten Lauf neu ab.
page-provider-changed = Gespeichert. Für das neue Gebiet liefert ein anderer Datenanbieter die Höhen- und Luftbilddaten; freemapper ruft seine Daten beim nächsten Lauf neu ab.
page-save-stale = freemapper.toml wurde in einem anderen Fenster oder von einem anderen Programm geändert, seit diese Seite sie gelesen hat. Es wurde nichts gespeichert; die Seite kennt jetzt den gespeicherten Stand. Speichere noch einmal, um ihn durch das hier gezeigte Gebiet zu ersetzen.
page-has-map = Die vorhandene Karte (.omap) bleibt, wie sie ist; freemapper erzeugt neue Vorlagen und Kandidaten für das neue Gebiet. Mit der Option „Vorhandene Karte ersetzen“ unten (oder „freemapper run --force“) entsteht auch die Karte neu, die alte bleibt als .omap.bak.
page-done = Fertig
page-source = Quellcode (AGPL-3.0-or-later)
page-closed = Fertig. Du kannst dieses Fenster schließen.
page-next = Weiter: freemapper run "{ $dir }"
page-made-files = Erzeugt: { $files }. Ordner: { $dir }
page-back-to-agent = Sag deinem KI-Assistenten, dass das Gebiet gespeichert ist.
page-nothing-saved = Es wurde nichts gespeichert.
page-failed = Fehler: { $error }
page-layer-osm = OpenStreetMap
page-layer-aerial-of = Luftbild { $state } ({ $agency })
page-coverage-layer = Abdeckung
page-coverage-terrain = ohne Geländemodell
page-coverage-cadastre = ohne amtliches Kataster
page-coverage-osm = nur OpenStreetMap

## Der Block „Karte erzeugen“ der Gebietsauswahl-Seite (ADR 0090)

page-content-heading = Was auf die Karte kommt
page-content-help = Das Profil legt fest, was direkt auf die Karte kommt und was als Kandidat zur Prüfung bleibt. Eine Wahl für eine Gruppe geht dem Profil vor. Sie wird mit dem Gebiet gespeichert.
page-content-profile-legend = Profil
page-content-profile-safe = Sicher
page-content-profile-safe-hint = Jedes Objekt bleibt dort, wo die Erzeugung es hinlegt: Gebäude und Flächen des Katasters kommen auf die Karte; Mauern, Zäune, Bäume und vieles aus OpenStreetMap (Teiche, Wege ohne bekannte Oberfläche) bleiben Kandidaten.
page-content-profile-balanced = Ausgewogen
page-content-profile-balanced-hint = Objekte des Katasters, der Register und der Straßenbefahrung kommen direkt auf die Karte, dazu die Höhenlinien und die Sperrgebiete an Bahngleisen. Mauern, Zäune, Hecken, Böschungen, Treppen, Gewässer, Bäume, Denkmäler, Durchgänge, Wege und Gleise kommen auch aus OpenStreetMap. Ausstattung, die übrigen Sperrgebiete und die Formen aus dem Geländemodell bleiben Kandidaten.
page-content-profile-full = Voll
page-content-profile-full-hint = Alles kommt auf die Karte, wie im Prüfausdruck; nur verborgene Kandidaten bleiben draußen.
page-content-groups-legend = Je Gruppe
page-content-groups-help = „Wie im Profil“ folgt dem Profil. Was das für eine Gruppe bedeutet, hängt davon ab, woher das einzelne Objekt stammt.
page-content-place-profile = Wie im Profil
page-content-place-map = Karte
page-content-place-candidates = Kandidat
page-content-place-off = Aus
page-content-group-walls = Mauern
page-content-group-fences = Zäune
page-content-group-hedges = Hecken
page-content-group-slopes = Böschungen und Felswände
page-content-group-stairs = Treppen
page-content-group-trees = Bäume und Baumgruppen
page-content-group-water-features = Gewässer, Brunnen und Quellen
page-content-group-monuments = Türme, Denkmäler und Leitungen
page-content-group-furniture = Ausstattung und Laternen
page-content-group-passages = Durchgänge
page-content-group-contours = Höhenlinien
page-content-group-landforms = Kuppen, Senken, Böschungen und Felswände aus dem Geländemodell
page-content-group-vegetation = Vegetation aus Laserpunktwolken (lädt etwa 40 bis 600 MB je km²)
page-content-group-out-of-bounds = Sperrgebiete
page-content-group-paths = Wege und Gleise
page-content-group-streets = Straßen und Plätze
page-run-heading = Karte erzeugen
page-preview-heading = Kartenvorschau
page-preview-stored = Stand der zuletzt erzeugten Karte.
page-preview-live = Mit den Einstellungen auf dieser Seite, noch nicht gespeichert.
page-preview-live-saved = Mit den gespeicherten Einstellungen, noch in keinem Lauf erzeugt.
page-preview-computing = Wird berechnet …
page-preview-none = Noch keine Karte erzeugt.
page-preview-later = Zu dieser Karte gibt es noch keine Vorschau. Sie entsteht mit dem nächsten Lauf, der die Karte schreibt.
page-preview-stale = Gebiet, Kartenart oder Maßstab haben sich geändert, seit die Karte erzeugt wurde. Das Bild zeigt noch die zuletzt erzeugte Karte; für eine neue Vorschau braucht es einen Lauf mit „Vorhandene Karte ersetzen“.
page-preview-area-unsaved = Das Gebiet auf dieser Seite ist noch nicht gespeichert. Das Bild zeigt die zuletzt erzeugte Karte; für das neue Gebiet braucht es einen Lauf mit „Vorhandene Karte ersetzen“.
page-preview-run = Stand der zuletzt erzeugten Karte. Wenn der Lauf endet, aktualisiert die Seite das Bild.
page-preview-open = In voller Größe öffnen
page-preview-alt = Vorschau der Kartenobjekte
page-opt-ocad = OCAD-Startprojekt schreiben
page-help-ocad = Für alle, die in OCAD weiterarbeiten.
page-opt-pdf = Druckfertige PDF
page-help-pdf = Nur die Kartenobjekte, ohne Kandidaten.
page-opt-pdf-candidates = Prüfausdruck mit allen Kandidaten
page-opt-training = Trainingskarte
page-help-training = Die Karte mit allen Kandidaten, so bereinigt, dass sie unverändert gedruckt werden kann; mit OCAD auch als OCAD-Datei.
page-views-heading = Ansichten der Trainingskarte
page-view-no-paths = Ohne Wege (Ultimate-Karte)
page-view-brown-only = Nur braun (Isohypsen-OL)
page-view-no-north-lines = Ohne Nordlinien
page-view-custom = Weitere Ansicht
page-help-views = Jede angehakte Ansicht ist eine weitere Datei neben der Trainingskarte, `<name>-training-<Ansicht>.omap` und ihre PDF, mit OCAD auch eine OCAD-Datei. Eine weitere Ansicht ist `no:505,506` (Symbole weglassen) oder `only:101,102` (nur diese behalten); `+` verbindet Ansichten. Titel, Maßstab und Quellen bleiben immer.
page-help-views-forest = Ohne Wege und nur braun gibt es nur für Waldkarten.
page-opt-scale-bar = Maßstabsleiste in die PDFs
page-help-scale-bar = Deutsche Karten haben meist keine.
page-opt-sources = Quellenangabe in den PDFs
page-sources-auto = automatisch
page-sources-full = vollständig
page-sources-credit-only = nur freemapper
page-warn-credit-only = Die PDFs nennen dann nur freemapper. Die Lizenzen der Daten (ODbL, dl-de/by-2-0) verlangen die Quellenangabe, wenn du die Karte weitergibst; dann nennst du die Quellen selbst. ATTRIBUTION.txt listet sie alle.
page-need-pdf = Maßstabsleiste und Quellenangabe gelten nur, wenn eine PDF entsteht.
page-opt-offline = Nur Zwischenspeicher, kein Netz
page-opt-force = Vorhandene Karten ersetzen
page-help-force = Die Karte und, mit „Trainingskarte“, die Trainingskarte. Die alten Dateien bleiben als .omap.bak.
page-opt-permits = Hinweise zu Genehmigungen
page-help-permits = Verwaltungseinheiten, Schutzgebiete und wen man fragt, in permits.md. Ein Hinweis, keine Rechtsauskunft.
page-run-start = Karte erzeugen
page-run-again = Nochmal erzeugen
page-run-cancel = Abbrechen
page-run-cancelling = Wird abgebrochen …
page-warnings-heading = Warnungen
page-where-files = Die Dateien liegen im Projektordner:
page-open-folder = Ordner öffnen
page-log-label = Protokoll des Laufs
cli-gui-log-wrap = Lange Zeilen umbrechen
cli-gui-close-running = Ein Lauf ist im Gang. Brechen Sie ihn ab oder warten Sie, bis er fertig ist, und schließen Sie dann das Fenster.
cli-gui-terrain-heading = Gelände
page-force-title = Vorhandene Karten ersetzen?
page-force-text = Die vorhandene Karte wird ersetzt, mit „Trainingskarte“ auch die Trainingskarte. Deine Änderungen gehen nicht verloren: Die alten Dateien bleiben als .omap.bak im Projektordner. Fortfahren?
page-force-cancel = Abbrechen
page-force-confirm = Ersetzen
page-step-fetch = Daten laden
page-step-derive = Vorlagen berechnen
page-step-map = Karte schreiben
page-step-ocad = OCAD-Projekt schreiben
page-step-pdf = PDF schreiben
page-step-pdf-candidates = Prüfausdruck schreiben
page-step-training = Trainingskarte schreiben
page-step-permits = Genehmigungshinweise schreiben
page-step-line = Schritt { $index } von { $total }: { $label }
page-starting = Der Lauf startet …
page-file-kind-map = Karte
page-file-kind-template = Vorlage
page-file-kind-ocad = OCAD-Karte
page-file-kind-ocad-candidates = OCAD-Kandidaten
page-file-kind-pdf = PDF
page-file-kind-pdf-candidates = Prüfausdruck
page-file-kind-training-map = Trainingskarte
page-file-kind-training-pdf = PDF der Trainingskarte
page-file-kind-training-ocad = OCAD-Trainingskarte
page-file-kind-training-view-map = Ansicht der Trainingskarte
page-file-kind-training-view-pdf = PDF der Ansicht der Trainingskarte
page-file-kind-training-view-ocad = OCAD-Ansicht der Trainingskarte
page-file-kind-preview = Kartenvorschau
page-file-kind-permits = Genehmigungshinweise
page-file-line = { $path } ({ $kind }, { $size })
page-result-done = Fertig. Die Dateien sind geschrieben.
page-result-failed = Der Lauf ist fehlgeschlagen: { $error }
page-result-failed-kept = Was schon geschrieben ist, bleibt im Projektordner; ein neuer Lauf macht dort weiter.
page-result-cancelled = Abgebrochen. Was schon geladen ist, bleibt im Zwischenspeicher; ein neuer Lauf macht dort weiter.
page-result-title-done = Karte erzeugt
page-result-title-failed = Lauf fehlgeschlagen
page-result-title-cancelled = Lauf abgebrochen
page-kept-map = Die vorhandene Karte blieb unverändert. Mit „Vorhandene Karte ersetzen“ entsteht sie neu, die alte bleibt als .omap.bak.
page-kept-training = Die vorhandene Trainingskarte blieb unverändert. Mit „Vorhandene Karte ersetzen“ entstehen Karte und Trainingskarte neu, die alten bleiben als .bak.
page-no-files = Es sind keine Dateien entstanden.
page-opened-folder = Der Ordner ist geöffnet.
page-open-failed = { $message } Ordner: { $dir }
page-gratic-open = In Gratic öffnen
page-gratic-title = Karte in Gratic öffnen
page-gratic-text = Gratic (gratic.app) ist ein Karteneditor im Browser. Dort ist ein Konto nötig. freemapper sendet die Karte so, wie sie im Projektordner gespeichert ist, mit den Kandidatenebenen, die dort zunächst ausgeblendet sind. Vorlagen und Luftbild des Projekts gehen nicht mit, den Hintergrund liefert das Luftbild von Esri. Gesendet wird erst nach „Accept“ in Gratic. Jedes Mal entsteht dort eine neue Karte; Änderungen aus Gratic kommen nicht zurück.
page-gratic-restricted = Diese Karte kann Daten mit Veröffentlichungsbeschränkung enthalten. Eine Karte mit „Nur offene Quellen“ enthält keine.
page-gratic-continue = Weiter
page-gratic-waiting = Warten auf „Accept“ in Gratic …
page-gratic-sending = Die Karte wird gesendet …
page-gratic-done = Die Karte ist in Gratic angekommen.
page-gratic-retry = Noch einmal versuchen
page-gratic-no-browser = Gratic hat sich nicht im Browser geöffnet. Vielleicht blockiert der Browser Pop-ups. Es wurde nichts gesendet.
page-why-no-area = Wähle zuerst ein Gebiet.
page-why-checking = Die Vorschau wird berechnet …
page-why-too-large = Das Gebiet ist zu groß.
page-why-outside = Das Gebiet liegt außerhalb der unterstützten Bundesländer.
page-why-disk = Es ist zu wenig Speicherplatz frei (siehe oben).
page-why-running = Ein Lauf ist im Gang.
page-err-scale-bar-no-pdf = Die Maßstabsleiste braucht eine PDF.
page-err-sources-no-pdf = Die Quellenangabe braucht eine PDF.
page-save-failed = Das Gebiet ist nicht gespeichert; es gibt noch keinen Lauf.
page-poll-lost = Keine Antwort vom Server. freemapper versucht es weiter.
page-run-unknown = Der Lauf ist dem Server nicht mehr bekannt.

## Die gemeinsamen Module der Seiten der Suite (core ADR 0030)

suite-banner-dismiss = Ausblenden

## update (Spezifikation 3.4 bis 3.6)

update-source-build = Dieses freemapper wurde aus dem Quellcode gebaut. Aktualisieren Sie es mit git pull und cargo build --release --locked.
update-current = freemapper { $version } ist aktuell.
update-available = freemapper { $new } ist verfügbar (Sie haben { $old }), erschienen am { $released }.
update-details =
    Versionshinweise: { $notes }
    Download: { $size } MB
update-decimal-separator = ,
update-ask = Jetzt installieren? [j/N]
update-not-installed = Es wurde nichts installiert.
update-needs-yes = Die Eingabe ist kein Terminal, deshalb kann freemapper vor der Installation nicht fragen. Mit freemapper update --yes wird ohne Rückfrage installiert.
update-installing = freemapper { $version } wird geladen und geprüft
update-done = freemapper wurde von { $old } auf { $new } aktualisiert. Versionshinweise: { $notes }
update-mcp-restart = Ein laufender MCP-Server behält die alte Version, bis der KI-Assistent ihn neu startet.
update-rolled-back = Zurück zu freemapper { $version }. Die verlassene Version liegt als { $path } bereit.
update-not-writable = In den Programmordner { $path } kann nicht geschrieben werden, und freemapper fragt nicht nach Administratorrechten. Entpacken Sie die neue Version dort von Hand oder verschieben Sie freemapper in einen Ordner, in den Sie schreiben dürfen.
update-too-old = freemapper { $new } lässt sich nicht durch die Selbstaktualisierung von { $old } installieren. Installieren Sie { $needed } oder neuer von Hand, siehe { $notes }
update-busy = Im Programmordner läuft schon eine Aktualisierung oder ein Zurücksetzen (Sperrdatei { $path }). Warten Sie, bis der Vorgang beendet ist, und versuchen Sie es dann erneut.
update-bad-signature = Die neue Version ließ sich nicht verifizieren ({ $error }). Es wurde nichts installiert.
update-check-bad-signature = Die neueste freemapper-Version ließ sich nicht verifizieren ({ $error }). Es wurde nichts installiert.
update-no-manifest = Die neueste Version kann sich nicht selbst installieren (ihr fehlt das Aktualisierungsmanifest). Laden Sie sie von { $page } herunter.
update-no-manifest-version = Die Version { $version } gibt es nicht, oder sie kann sich nicht selbst installieren (ihr fehlt das Aktualisierungsmanifest); siehe { $page }
update-no-asset = Die neue Version enthält kein Programm für dieses System ({ $platform }). Es wurde nichts installiert.
update-no-previous = Es gibt keine vorherige Version, zu der zurückgekehrt werden kann ({ $path } fehlt).
update-failed = Die Aktualisierung ist fehlgeschlagen: { $error }
update-mode-set = Aktualisierungsmodus { $mode } in { $path } gespeichert.
update-mode-env = FREEMAPPER_UPDATE={ $value } hat Vorrang vor dieser Einstellung, solange die Variable gesetzt ist.
update-mode-failed = { $path } ließ sich nicht schreiben: { $error }
update-notice = freemapper { $new } ist verfügbar (Sie haben { $old }). Aktualisieren mit: freemapper update
update-applies-next-start = Die neue Version gilt ab dem nächsten Start von freemapper.
update-install-failed = freemapper { $new } wurde nicht installiert: { $error }
update-no-config-dir = Dieses System hat keinen Ordner für Einstellungen; setzen Sie FREEMAPPER_CONFIG_DIR.
cli-update-ui-source = Dieses freemapper wurde aus dem Quellcode gebaut. Aktualisieren Sie es mit git pull und cargo build --release --locked.
cli-update-ui-manual = Diese Version kann sich nicht selbst auf die neue aktualisieren. Installieren Sie { $needed } oder neuer von Hand; die Versionshinweise beschreiben es.
cli-update-ui-not-writable = freemapper kann nicht in seinen Programmordner { $path } schreiben. Entpacken Sie die neue Version dort von Hand oder verschieben Sie freemapper in einen Ordner, in den Sie schreiben dürfen.
cli-update-ui-run-going = Ein Kartenlauf ist im Gang. Aktualisieren Sie, wenn er beendet ist.
cli-update-ui-busy = Eine Aktualisierung wird installiert. Warten Sie, bis freemapper neu gestartet ist.
cli-update-ui-none = Es gibt keine Aktualisierung, die dieses Programm installieren kann.
cli-update-ui-restart-failed = Die Aktualisierung ist installiert, aber freemapper konnte nicht neu starten ({ $error }). Starten Sie es selbst erneut.
mcp-adapter-note = Hinweis für die Nutzerin oder den Nutzer: Beim Start hat der freemapper-Server Folgendes zu den Adapterordnern gefunden. Geben Sie es weiter; die Person korrigiert oder entfernt den Ordner und startet den Server danach neu.
    { $lines }
update-mcp-note = Hinweis für die Nutzerin oder den Nutzer: freemapper { $new } ist verfügbar (dies ist { $old }). Fragen Sie nach, bevor Sie install_update aufrufen.
update-mcp-needs-confirm = Es wurde nichts installiert; fragen Sie zuerst die Nutzerin oder den Nutzer und rufen Sie install_update nach der Zustimmung mit confirm: true auf
update-mcp-note-manual = Hinweis für die Nutzerin oder den Nutzer: freemapper { $new } ist verfügbar (dies ist { $old }), lässt sich aber nicht mit install_update installieren. { $needed } oder neuer muss von Hand installiert werden, siehe { $notes }
update-mcp-note-bad-signature = Hinweis für die Nutzerin oder den Nutzer: Die neueste freemapper-Version ließ sich nicht verifizieren ({ $error }). Es wurde nichts installiert. Sagen Sie es ihr oder ihm und installieren Sie sie nicht auf anderem Weg.
update-mcp-restart-now = Starten Sie den freemapper-MCP-Server jetzt neu, denn er läuft noch mit der alten Version.

## Fehler. Was andere Programme formulieren (Betriebssystem, Parser, Server), kommt in Variablen
## an und bleibt, wie es ist; das gilt auch für Einzelheiten, die freemapper bisher nur auf
## Englisch kennt.

cli-error-prefix = Fehler
error-cancelled = abgebrochen
cli-cancelled-kept = abgebrochen; behalten: { $files }
error-io = { $path }: { $message }
error-io-disk-full = Der Datenträger ist voll, deshalb konnte freemapper { $path } nicht schreiben. Geben Sie Platz frei und versuchen Sie es noch einmal

## Fehler: Projekt

error-project-already-exists = Das Projekt gibt es schon: { $path }
error-project-map-exists = Die Karte gibt es schon (sie kann Ihre Arbeit enthalten); --force ersetzt sie: { $path }
error-project-invalid-scale = ungültiger Maßstab 1:{ $scale }
error-project-photo-vegetation-kind = Bewuchs aus dem Luftbild gibt es nur für Sprintkarten
error-project-invalid-contour-interval = ungültige Äquidistanz { $interval } m in freemapper.toml; sie muss zwischen 0,25 m und 100 m liegen
error-project-invalid-steep-slope = ungültige Steilheitsschwelle { $slope }° in freemapper.toml; sie muss zwischen 15° und 80° liegen
error-project-invalid-face-slope = ungültige Wandschwelle { $slope }° in freemapper.toml; sie muss zwischen 55° und 85° liegen
error-project-invalid-green-thresholds = ungültige Grünschwellen { $given }; drei oder fünf Prozentwerte von 1 bis 100 angeben, etwa 20,35,50 oder 20,35,50,35,56, aufsteigend innerhalb der ersten drei und der letzten zwei
error-project-invalid-paper-frame-centre = ungültiger Mittelpunkt des Papierrahmens, Länge { $lon }, Breite { $lat }; er muss ein Ort auf der Erde sein
error-project-scale-not-allowed = Der Maßstab 1:{ $scale } ist für { $kind } nicht erlaubt; nehmen Sie { $allowed }
error-project-unusual-scale-unconfirmed = Der Maßstab 1:{ $scale } ist für { $kind } nicht üblich (üblich sind { $usual }), und Dateien in diesem Maßstab liegen womöglich außerhalb der IOF-Norm; bestätigen Sie den Maßstab mit --accept-unusual-scale (in MCP accept_unusual_scale), um ihn zu verwenden
word-kind-schoolyard = Schulhofkarten
word-kind-sprint = Sprintkarten
word-kind-forest = Waldkarten
word-scale-range = 1:{ $min } bis 1:{ $max }
error-project-toml = ungültige Projektdatei: { $message }
error-project-unknown-adapter = Die Projektdatei nennt den Adapter „{ $adapter }“, den dieses freemapper nicht hat; ein neueres freemapper bringt ihn vielleicht mit (`freemapper update`), oder er kommt aus Ihrem Adapterordner (`freemapper adapters list` zeigt ihn) oder, mit --adapters-from-project auf der Kommandozeile, aus dem Ordner `adapters` des Projekts (nur für ein Projekt, dem Sie vertrauen)
error-project-not-fetched = Es sind noch keine Kacheln geladen; rufen Sie zuerst `freemapper fetch` auf
error-project-ocd = OCAD-Export: { $message }
error-project-pdf = PDF-Ausgabe: { $message }
error-project-template-outdated = { $path }: Bild und Weltdatei passen nicht zum Kartengebiet; rufen Sie `freemapper derive` noch einmal auf
error-project-tiles-outdated = Das Kartengebiet braucht die Kacheln { $tiles }, die nicht geladen sind; rufen Sie `freemapper fetch` auf
error-project-buildings-not-fetched = Für dieses Kartengebiet sind keine ALKIS-Gebäude gespeichert; rufen Sie zuerst `freemapper fetch` mit Netzverbindung auf
error-project-orthophoto-not-fetched = Für dieses Kartengebiet ist kein Orthophoto gespeichert; rufen Sie zuerst `freemapper fetch` mit Netzverbindung auf
error-project-terrain-not-fetched = Für dieses Kartengebiet ist kein Geländemodell gespeichert; rufen Sie zuerst `freemapper fetch` mit Netzverbindung auf
error-project-terrain-required = Eine Waldkarte braucht ein Geländemodell, und diese Region hat noch keines; legen Sie dort eine Sprint- oder Schulhofkarte an oder warten Sie, bis das Land Höhendaten veröffentlicht
error-project-mtbo-terrain-required = Eine MTBO-Karte braucht ein Geländemodell. Für dieses Gebiet gibt es noch keines.
error-project-credentials-missing = Die Daten von { $name } brauchen eine Anmeldung: Setzen Sie die Umgebungsvariablen { $user_env } (der Benutzername) und { $password_env } (das Passwort); das Konto muss bestellt haben: { $products }
error-project-tiles-to-download = das Geländemodell { $source } lässt sich nur nach einer Anmeldung herunterladen. Fehlende Kacheln: { $count }. Melden Sie sich auf der Seite jeder Kachel an, laden Sie sie herunter (etwa { $size } MB), legen Sie sie in { $folder } und starten Sie freemapper erneut: { $tiles }. Die Liste steht auch in { $file }
error-project-candidates-outdated = Die gespeicherten OSM-Kandidaten decken das Kartengebiet nicht ab; rufen Sie `freemapper fetch` auf
error-project-stored = { $path }: { $message }; rufen Sie `freemapper fetch` noch einmal auf
error-project-area-too-large = Das Kartengebiet mit Puffer misst { $width } × { $height } m, mehr als { $limit } m je Seite; verkleinern Sie das Kartengebiet oder buffer_m in freemapper.toml
error-project-orthophoto-too-large = Das Luftbild dieses Kartengebiets bräuchte etwa { $needed } MiB zum Dekodieren (bei 0,2 m je Pixel), mehr als die Grenze von { $limit } MiB; erhöhen Sie sie mit FREEMAPPER_MAX_IMAGE_MIB=<MiB> (0: keine Grenze) oder verkleinern Sie das Kartengebiet oder buffer_m in freemapper.toml
error-project-area-crosses-country = Das Kartengebiet liegt auf beiden Seiten einer Landesgrenze; Karten über eine Grenze hinweg werden noch nicht unterstützt, zeichnen Sie das Gebiet innerhalb eines Landes
error-project-permits-not-for-region = Die Genehmigungshinweise gibt es für diese Region noch nicht: Sie fragen deutsche Dienste ab und nennen deutsche Behörden
error-project-outside-coverage = Das Kartengebiet liegt außerhalb der unterstützten Bundesländer ({ $states }); bisher hat freemapper nur für diese Datenquellen

## Fehler: Speicherplatz

error-space-required = Der Speicherplatz reicht nicht für { $part }. Gebraucht werden { $needed }, aber { $path } hat über die Reserve von { $reserve } hinaus nur { $left } frei. Geben Sie Platz frei und rufen Sie `freemapper fetch` noch einmal auf
error-space-skipped = Aus Platzmangel lässt freemapper { $part } weg. Gebraucht werden { $needed }, aber { $path } hat über die Reserve von { $reserve } hinaus nur { $left } frei. Geben Sie Platz frei und rufen Sie `freemapper fetch` noch einmal auf
word-part-map-data = die Kartendaten aus ALKIS und OSM
word-part-terrain = das Geländemodell
word-part-orthophoto = das Orthophoto
word-part-surface = das Oberflächenmodell für die nDSM-Vorlage
word-part-osm-update = die Aktualisierung des gespeicherten OSM-Auszugs
word-part-k-five = die Berliner Kartenvorlage K5
word-part-berlin-layers = die Berliner ALKIS-Bauwerke, das Baumkataster, die Straßenbefahrung und die Punktebenen
word-part-state-layers = die vollständigen ALKIS-Bauwerke, die Objekte des Landschaftsmodells und die Baumkataster
word-part-point-cloud = die Laserpunktwolken für die Vegetations-Kandidaten
word-part-photo-model = das Luftbild-Modell

## Fehler: Herunterladen

error-fetch-http = Das Herunterladen von { $url } ist gescheitert: { $message }
error-fetch-http-temporary = Das Herunterladen von { $url } ist gescheitert: { $message }. Der Dienst ist vermutlich überlastet oder in Wartung; freemapper hat bis zu { $attempts } Mal gefragt. Starten Sie den Lauf in einigen Minuten noch einmal; was schon heruntergeladen ist, bleibt erhalten. Bekannte Ausfälle der Dienste: https://freemapper.de/de/
error-fetch-corrupt-archive = Von { $url } kam kein vollständiges Kachelarchiv: { $message }
error-fetch-checksum = Download von { $url }: Die SHA-256-Prüfsumme stimmt nicht; die Datei wird nicht verwendet
error-fetch-corrupt-extract = Von { $url } kam kein vollständiger OSM-Auszug: { $message }
error-fetch-tiles-not-covered = { $count ->
        [one] Die Kachel { $tiles } gehört nicht zu den veröffentlichten Kacheln; verkleinern Sie das Kartengebiet oder buffer_m in freemapper.toml
       *[other] Die Kacheln { $tiles } gehören nicht zu den veröffentlichten Kacheln; verkleinern Sie das Kartengebiet oder buffer_m in freemapper.toml
    }
error-fetch-missing-offline = { $count ->
        [one] Ohne Netzverbindung und nicht im Zwischenspeicher: { $product }, Kachel { $tiles }; rufen Sie `freemapper fetch` mit Netzverbindung auf
       *[other] Ohne Netzverbindung und nicht im Zwischenspeicher: { $product }, Kacheln { $tiles }; rufen Sie `freemapper fetch` mit Netzverbindung auf
    }
word-product-orthophoto = Orthophoto (DOP20)
word-product-dtm = Geländemodell (DGM1)
word-product-image-dsm = Oberflächenmodell (bDOM)
word-product-saxony-dtm = Geländemodell (GeoSN DGM1)
word-product-saxony-dsm = Oberflächenmodell (GeoSN DOM1)
error-fetch-osm-extract-missing = Im Zwischenspeicher liegt kein OSM-Auszug; rufen Sie `freemapper fetch` mit Netzverbindung auf
error-fetch-not-found = { $name } gibt es auf dem Server nicht
error-fetch-refused = { $url }: Der Server hat die Anfrage abgelehnt (HTTP { $status })
error-fetch-refused-detail = { $url }: Der Server hat die Anfrage abgelehnt (HTTP { $status }): { $detail }
error-fetch-too-large = Die Datei von { $url } ist größer als { $limit } MB; abgebrochen
error-fetch-not-stored = Für dieses Kartengebiet ist nichts gespeichert ({ $label }): { $path } fehlt, lässt sich nicht lesen oder deckt das Gebiet nicht ab; rufen Sie zuerst `freemapper fetch` mit Netzverbindung auf
error-fetch-range-ignored = { $url }: Der Server hat den Bytebereich { $range } nicht beachtet (HTTP { $status })
error-fetch-not-allowed = { $url }: freemapper sendet keine Anfragen an diese Adresse: { $reason }
error-fetch-host-not-named-allow = { $target }: freemapper sendet keine Anfragen an diese Adresse: Der Adapter für { $name } nennt den Host { $host } nicht{ $from }. Ist der Dienst dorthin umgezogen, geben Sie den Host mit `freemapper adapters allow-host { $adapter } { $host }` frei und melden Sie es unter https://github.com/HenryJobst/freemapper/issues
error-fetch-host-not-named-manifest = { $target }: freemapper sendet keine Anfragen an diese Adresse: Der Adapter { $adapter } nennt den Host { $host } nicht{ $from }. Ist der Dienst dorthin umgezogen, tragen Sie den Host in `[net] hosts` seines Manifests ein
error-fetch-host-redirected-from = {" "}({ $url } leitet dorthin weiter)
error-reason-not-a-host-name = kein Hostname
error-reason-not-ascii = ein Name außerhalb von ASCII muss in seiner „xn--“-Form stehen
error-reason-not-a-dns-name = kein DNS-Name
error-reason-no-domain = ein Name dieses Rechners oder ohne Domain
error-reason-local-name = ein Name des lokalen Netzes
error-reason-ip-address = eine IP-Adresse, kein DNS-Name
error-reason-unexpected-character = unerwartetes Zeichen
error-reason-not-https = kein https
error-reason-user-info = Benutzerangabe in der Adresse
error-reason-port = ein anderer Port als 443
error-reason-host-not-declared = der Host gehört nicht zu den erklärten Hosts
error-reason-local-address = eine Adresse dieses Rechners oder des lokalen Netzes, nicht die eines Servers im Internet
error-reason-too-many-redirects = mehr als { $count } Weiterleitungen
error-reason-redirect-nowhere = eine Weiterleitung (HTTP { $status }) ohne Ziel
error-fetch-currency-csv = Aktualitäts-CSV, Zeile { $line }: { $message }
error-alkis = ungültige ALKIS-Daten: { $message }
error-osm = OSM-Daten: { $message }

## Fehler: Vorlagen und Raster

error-derive-zip = Kachelarchiv: { $message }
error-derive-image = Bild: { $message }
error-derive-no-tiles = Es gibt keine Kacheln, aus denen sich etwas ableiten lässt
error-derive-area-too-large = Das Kartengebiet ist zu groß für eine Vorlage: { $width } × { $height } Pixel (höchstens { $limit } je Seite); verkleinern Sie das Kartengebiet oder buffer_m in freemapper.toml
error-derive-photo-model = Luftbild-Modell: { $message }
error-raster-world-file = ungültige Weltdatei: { $message }
error-raster-misaligned = Die Raster liegen nicht auf demselben Pixelgitter: { $message }
error-raster-pixel-size = Die Raster haben verschiedene Pixelgrößen: { $message }

## Fehler: Kartengebiet, Georeferenzierung, Kartendatei, OCAD-Datei

error-area-geojson = ungültiges GeoJSON: { $message }
error-area-no-polygon = Das GeoJSON enthält kein Polygon
error-area-multi-polygon = MultiPolygon mit { $parts } Teilen; das Kartengebiet muss ein einzelnes Polygon sein
error-area-out-of-range = Koordinate außerhalb des Wertebereichs: Breite { $lat }, Länge { $lon }
error-area-not-an-area = kein brauchbares Kartengebiet: { $message }
error-georef-date = Das Datum { $date } liegt außerhalb der Gültigkeit des World Magnetic Model
error-georef-map-range = Der Punkt E { $easting } N { $northing } liegt außerhalb des Koordinatenbereichs der Karte
error-omap-xml = ungültiges OOM-XML: { $message }
error-omap-missing-element = Das Element <{ $name }> fehlt
error-ocd-duplicate-symbol = Die Symbolnummer { $symbol } kommt zweimal vor
error-ocd-unknown-symbol = Ein Objekt verweist auf das Symbol { $symbol }, das in der Datei fehlt
error-ocd-wrong-type = Ein Objekt des Symbols { $symbol } hat nicht den Typ seines Symbols

## Die Hilfe (`--help`)

cli-heading-usage = Aufruf:
cli-heading-commands = Befehle:
cli-heading-options = Optionen:
cli-heading-arguments = Argumente:
cli-help-possible-values = mögliche Werte
cli-help-default = Standard
cli-arg-help = Hilfe anzeigen
cli-arg-version = Version anzeigen
cli-help-help = Die Hilfe eines Befehls anzeigen
cli-arg-help-command = Der Befehl, dessen Hilfe angezeigt wird, zum Beispiel run
cli-parse-hint = Mehr dazu mit '--help'.
cli-double-click-start = freemapper öffnet im Browser die Seite, auf der Sie das Kartengebiet wählen. Der Projektordner ist { $path }. Schließen Sie dieses Fenster, um das Programm zu beenden.
cli-parse-unknown-argument = Unbekanntes Argument { $arg }
cli-parse-missing-required = Pflichtargument fehlt: { $args }
cli-parse-invalid-value = Ungültiger Wert { $value } für { $arg }
cli-parse-invalid-value-choices = Ungültiger Wert { $value } für { $arg }. Mögliche Werte: { $values }
cli-parse-invalid-subcommand = Unbekannter Befehl { $value }
cli-parse-missing-subcommand = Ein Befehl ist nötig
cli-parse-too-many-values = Unerwarteter Wert { $value } für { $arg }
cli-parse-argument-conflict = { $arg } lässt sich nicht zusammen mit { $other } verwenden

help-freemapper = Erzeugt OOM-Startprojekte aus Geodaten
help-freemapper-lang = Sprache der Programmtexte, `de` oder `en` (Standard: FREEMAPPER_LANG, dann die Systemsprache, dann Englisch)
help-init = Einen Projektordner für ein Kartengebiet anlegen
help-init-dir = Projektordner, der angelegt wird
help-init-geojson = GeoJSON-Datei mit dem Polygon des Kartengebiets (EPSG:4326)
help-init-osm = OSM-Objekt des Kartengebiets, z. B. way/992423119
help-init-place = Name des Ortes, z. B. "Clara-Zetkin-Schule Strausberg"; freemapper nimmt den besten Treffer mit einer Fläche
help-init-part = Welcher Teil einer OSM-Fläche aus mehreren getrennten Teilen verwendet wird (1 ist der größte)
help-init-kind = Kartenart
help-init-scale = Maßstabszahl eines neuen Projekts: Schulhof 1000; Sprint 500–8000 (üblich 3000, 4000, 5000; Standard 4000); Wald 5000–25000 (üblich 7500, 10000, 15000; Standard 15000); andere Maßstäbe brauchen --accept-unusual-scale
help-init-accept-unusual-scale = Bestätigt einen Maßstab, der für die Kartenart nicht üblich ist (Dateien in diesem Maßstab liegen womöglich außerhalb der IOF-Norm)
help-select-scale = Maßstabszahl eines neuen Projekts: Schulhof 1000; Sprint 500–8000 (üblich 3000, 4000, 5000; Standard 4000); Wald 5000–25000 (üblich 7500, 10000, 15000; Standard 15000); die Seite bittet um die Bestätigung jedes anderen Maßstabs
help-init-title = Kartentitel für die Randangaben (Standard: der Ordnername)
help-export = Das Startprojekt (OOM-Karte, Kartenvorlagen, Namensnennung) in einen Projektordner schreiben
help-export-dir = Projektordner
help-arg-force = Eine vorhandene Kartendatei ersetzen und die alte als `<name>.omap.bak` behalten
help-export-ocad = Zusätzlich einen OCAD-Startpunkt nach `ocad/` schreiben (Format OCAD 12); eine vorhandene OOM-Karte bleibt dabei, außer mit --force
help-export-pdf = Zusätzlich `<name>.pdf` schreiben, die druckfertige Karte (nur die Kartenobjekte, keine Kandidaten); eine vorhandene OOM-Karte bleibt dabei, außer mit --force
help-export-pdf-candidates = Zusätzlich `<name>-candidates.pdf` schreiben, den Prüfausdruck: die Karte mit jedem Kandidaten, lagetreu; eine vorhandene OOM-Karte bleibt dabei, außer mit --force
help-export-training = Zusätzlich die Trainingskarte `<name>-training.omap` und ihre PDF `<name>-training.pdf` schreiben: die Karte mit jedem Kandidaten, so bereinigt, dass sie unverändert gedruckt werden kann; mit --ocad auch `ocad/<name>-training.ocd`. Eine vorhandene OOM-Karte bleibt dabei, außer mit --force, und --force ersetzt auch eine vorhandene Trainingskarte
help-export-view = Mit --training: zusätzlich die Trainingskarte ohne das, was eine Ansicht weglässt, als `<name>-training-<Ansicht>.omap` und ihre PDF schreiben (mit --ocad auch eine OCAD-Datei). Ansichten: `no-paths` (keine Straßen, Wege, Treppen), `brown-only` (nur braune Symbole und der Rahmen), `no-north-lines`, oder eine Liste `no:<Codes>` / `only:<Codes>`; mit `+` kombinierbar. Die Option lässt sich wiederholen, für mehrere Dateien
help-export-pdf-scale-bar = Die Maßstabsleiste auf die PDFs zeichnen (standardmäßig aus, deutsche Karten haben meist keine; die Maßstabszahl bleibt im Titelblock)
help-export-pdf-sources = Quellenzeilen auf den PDFs: `auto` druckt die ganze Liste und kürzt sie nur, wenn sie mehr als 5 Zeilen bräuchte, `full` kürzt nie, `credit-only` druckt nur die freemapper-Zeile (ODbL und dl-de/by-2-0 verlangen dann, dass Sie die Quellen nennen, wenn Sie die Karte weitergeben). ATTRIBUTION.txt nennt immer jede Quelle
help-fetch = Die Daten für das Kartengebiet laden (Orthophoto, Geländemodell, nDSM, ALKIS-Gebäude, OSM)
help-fetch-dir = Projektordner
help-fetch-offline = Nur den Zwischenspeicher verwenden, ohne Netzzugriff
help-arg-cache-dir = Ordner des Zwischenspeichers für geladene Kacheln (Standard: der Cache-Ordner des Systems + `freemapper`)
help-derive = Die Kartenvorlagen (Orthophoto, Schummerung, Hangneigung, lokales Relief, nDSM), die Höhenlinien und die Geländeformen aus den geladenen Daten berechnen
help-derive-dir = Projektordner
help-run = Laden, ableiten und exportieren in einem Schritt
help-run-dir = Projektordner
help-run-offline = Nur den Zwischenspeicher verwenden, ohne Netzzugriff
help-run-ocad = Zusätzlich einen OCAD-Startpunkt nach `ocad/` schreiben (Format OCAD 12)
help-run-pdf = Zusätzlich `<name>.pdf` schreiben, die druckfertige Karte (nur die Kartenobjekte, keine Kandidaten)
help-run-pdf-candidates = Zusätzlich `<name>-candidates.pdf` schreiben, den Prüfausdruck: die Karte mit jedem Kandidaten, lagetreu
help-run-training = Zusätzlich die Trainingskarte `<name>-training.omap` und ihre PDF `<name>-training.pdf` schreiben: die Karte mit jedem Kandidaten, so bereinigt, dass sie unverändert gedruckt werden kann; mit --ocad auch `ocad/<name>-training.ocd`. Eine vorhandene Trainingskarte bleibt, außer mit --force
help-run-view = Mit --training: zusätzlich die Trainingskarte ohne das, was eine Ansicht weglässt, als `<name>-training-<Ansicht>.omap` und ihre PDF schreiben (mit --ocad auch eine OCAD-Datei). Ansichten: `no-paths` (keine Straßen, Wege, Treppen), `brown-only` (nur braune Symbole und der Rahmen), `no-north-lines`, oder eine Liste `no:<Codes>` / `only:<Codes>`; mit `+` kombinierbar. Eine vorhandene Ansichtsdatei bleibt, außer mit --force
help-run-pdf-scale-bar = Die Maßstabsleiste auf die PDFs zeichnen (standardmäßig aus; die Maßstabszahl bleibt im Titelblock)
help-run-pdf-sources = Quellenzeilen auf den PDFs: `auto` druckt die ganze Liste und kürzt sie nur, wenn sie mehr als 5 Zeilen bräuchte, `full` kürzt nie, `credit-only` druckt nur die freemapper-Zeile (ODbL und dl-de/by-2-0 verlangen dann, dass Sie die Quellen nennen, wenn Sie die Karte weitergeben). ATTRIBUTION.txt nennt immer jede Quelle
help-select = Das Kartengebiet im Browser wählen: zeichnen oder einen Ort suchen. Beim Speichern wird freemapper.toml geschrieben und der Projektordner bei Bedarf angelegt
help-select-dir = Projektordner (wird beim Speichern angelegt, wenn es ihn nicht gibt)
help-select-kind = Kartenart eines neuen Projekts
help-select-title = Kartentitel eines neuen Projekts
help-select-no-browser = Nur die Adresse der Seite ausgeben; den Browser nicht öffnen
help-select-port = Port auf 127.0.0.1 (Standard: ein freier)
help-select-offline = Auf der Seite ist „Nur Zwischenspeicher“ vorgewählt
help-select-ocad = Auf der Seite ist das OCAD-Startprojekt vorgewählt
help-select-pdf = Auf der Seite ist die druckfertige PDF vorgewählt
help-select-pdf-candidates = Auf der Seite ist der Prüfausdruck (jeder Kandidat) vorgewählt
help-select-training = Auf der Seite ist die Trainingskarte vorgewählt
help-select-pdf-scale-bar = Auf der Seite ist die Maßstabsleiste auf den PDFs vorgewählt
help-select-pdf-sources = Auf der Seite ist diese Wahl der Quellenzeilen auf den PDFs vorgewählt, wie bei `run`
help-gui = Öffnet die Desktop-Anwendung statt des Browsers: Gebiet auf der Karte wählen und die Karte erzeugen. Braucht ein Build mit dem Feature `gui`
help-gui-dir = Projektordner; ein Ordner ohne freemapper.toml bekommt ein neues Projekt
help-find = Die OpenStreetMap-Orte zu einem Namen auflisten, Flächen zuerst, mit der Kennung für init --osm
help-find-query = Name des Ortes, z. B. "Clara-Zetkin-Schule Strausberg"
help-find-json = Die Treffer als JSON ausgeben, mit denselben Feldern wie das MCP-Werkzeug find_place
help-mcp = Die Werkzeuge einem KI-Agenten über MCP anbieten (stdin/stdout)
help-update = Eine neuere freemapper-Version aus den GitHub-Releases installieren, nach Rückfrage. Ein aus dem Quellcode gebautes freemapper nennt stattdessen den Weg zum Aktualisieren
help-update-check = Nur prüfen: Exit-Code 10, wenn es eine neuere Version gibt, 0, wenn diese aktuell ist
help-update-yes = Ohne Rückfrage installieren; nötig, wenn die Eingabe kein Terminal ist
help-update-version = Diese Version (x.y.z) statt der neuesten installieren, auch eine ältere
help-update-rollback = Zur Version zurückkehren, die die letzte Aktualisierung ersetzt hat
help-update-mode = Festlegen, was die tägliche Prüfung tut, wenn sie eine neuere Version findet (Standard: notify). Funktioniert in jedem Build, weil nur die Einstellung geschrieben wird
help-adapters = Die Regionsadapter zeigen: die Bundesländer und Länder, für die freemapper Datenquellen hat
help-adapters-list = Die Adapter auflisten, jeweils mit Herkunft (eingebaut, Ihr Ordner, ein Projekt), Revision, dem Tag der letzten Prüfung und den Hosts, die er anfragt
help-adapters-list-json = Die Liste als JSON ausgeben
help-adapters-list-project = Auch die Adapter im Ordner `adapters` dieses Projektordners lesen, wie es --adapters-from-project täte
help-adapters-check = Den Ordner eines Adapters prüfen, bevor er benutzt oder weitergegeben wird: ob er laden würde, was sein Autor wissen sollte und, mit --live, ob seine Dienste antworten. Exit-Code 0: bestanden; 1: Befunde; 2: Die Prüfung konnte nicht laufen
help-adapters-check-dir = Der Ordner des Adapters; sein Name ist die Kennung des Adapters
help-adapters-check-live = Auch die Dienste des Adapters für das Rechteck aus --bbox anfragen und sagen, was jeder liefert. Die Anfragen bleiben auf den Hosts, die das Manifest erklärt
help-adapters-check-bbox = Das Rechteck der Live-Prüfung in Grad, als minLon,minLat,maxLon,maxLat. Es liegt innerhalb der Grenze des Adapters; 150 m mal 150 m genügen
help-adapters-check-json = Das Ergebnis als JSON ausgeben
help-adapters-probe = Jeden Dienst, den die eingebauten Adapter nennen, einmal anfragen und sagen, ob er antwortet: ok, slow, moved oder error. Exit-Code 0 auch dann, wenn ein Dienst ausfällt; das Ergebnis ist die Antwort
help-adapters-probe-json = Das Ergebnis als JSON ausgeben
help-adapters-probe-status = Den Status der letzten Nacht aus dieser Datei lesen (sie darf fehlen) und den neuen Status als JSON ausgeben: Ein Dienst gilt nach zwei schlechten Nächten in Folge als ausgefallen. Die Wechsel gehen auf die Standardfehlerausgabe
help-adapters-allow-host = Einem eingebauten Adapter einen weiteren Host freigeben: für ein Bundesland, dessen Dienst auf einen Server umgezogen ist, den sein Adapter noch nicht nennt. Die Meldung zur abgelehnten Adresse nennt den Host. Der Host wird geprüft wie ein Host eines Manifests, und freemapper verbindet sich weiterhin nur mit Servern im Internet
help-adapters-allow-host-adapter = Die Kennung des eingebauten Adapters, wie `adapters list` sie zeigt
help-adapters-allow-host-host = Der freizugebende Host: ein DNS-Name, keine Adresse, kein Port
help-adapters-disallow-host = Einen Host zurücknehmen, den allow-host freigegeben hat
help-adapters-disallow-host-adapter = Die Kennung des eingebauten Adapters
help-adapters-disallow-host-host = Der Host, der zurückgenommen wird
help-adapters-export = Den eingebauten Adapter eines Bundeslands als Adapterordner schreiben, den Sie ändern können: sein Manifest und die Dateien, die das Manifest nennt, in `<Ordner>/<Kennung>`. Der Ordner darf noch nicht existieren oder muss leer sein. Ändern Sie die Adressen in seiner `manifest.toml`, prüfen Sie ihn mit `adapters check` und legen Sie ihn in Ihren Adapterordner: Er ersetzt dann den eingebauten Adapter, mit einer Warnung. Entfernen Sie den Ordner, ist der eingebaute wieder da
help-adapters-export-adapter = Die Kennung des eingebauten Adapters, wie `adapters list` sie zeigt
help-adapters-export-dir = Der Ordner, in dem der Ordner `<Kennung>` angelegt wird
help-sources = Die Adressen der Datenquellen ohne neues Release lesen und korrigieren. Eine Korrektur steht in Ihrem eigenen Adapterordner und ersetzt die eingebaute Adresse
help-sources-list = Die Adressen der Manifeste mit ihren Pfaden und der Herkunft jedes Manifests auflisten. Mit einer Adapterkennung nur die dieses Adapters
help-sources-get = Eine Adresse ausgeben und sonst nichts. Exit-Code 1, wenn der Adapter oder der Pfad unbekannt ist
help-sources-set = Eine Adresse in Ihrem eigenen Adapterordner korrigieren, nachdem das ganze Manifest seine Prüfung bestanden hat. Eine Adresse auf einem Host, den das Manifest nicht erklärt, wird abgelehnt, außer Sie geben --add-host an
help-sources-diff = Zeigen, was Ihr Adapterordner gegenüber dem eingebauten Manifest ändert
help-sources-check = Den Ordner Ihres Adapters mit dieser Kennung prüfen wie `adapters check`. Exit-Code 0: bestanden; 1: Befunde; 2: Die Prüfung konnte nicht laufen
help-sources-schema = Die Schlüssel eines Manifests ausgeben, die eine Adresse enthalten, mit --json als JSON-Schema
help-arg-adapter = Die Kennung des Adapters, wie `adapters list` sie zeigt
help-arg-path = Der Pfad der Adresse, wie `sources list` ihn zeigt
help-sources-set-url = Die neue Adresse: https, ohne Query
help-sources-set-add-host = Auch den Host der neuen Adresse zu den Hosts hinzufügen, die das Manifest erklärt
cli-sources-no-user-dir = dieses System hat keinen Ordner für Ihre Adapter; setzen Sie FREEMAPPER_ADAPTER_DIR auf einen absoluten Pfad
cli-sources-bad-id = { $adapter } ist keine Adapterkennung
cli-sources-unknown-adapter = freemapper kennt keinen Adapter { $adapter }; `freemapper adapters list` zeigt die Kennungen
cli-sources-no-manifest = kein Manifest dieses Programms beschreibt den Adapter { $adapter }; seine Adressen stehen im Code
cli-sources-unknown-path-of = der Adapter { $adapter } hat keine Adresse unter { $path }; `freemapper sources list { $adapter }` zeigt die Pfade
cli-sources-bad-value = die neue Adresse muss eine https-Adresse auf einem benannten Host sein, ohne Anführungszeichen, Backslash, Steuerzeichen, Benutzer oder Port
cli-sources-host-not-declared = die neue Adresse führt zum Host { $host }, den das Manifest nicht erklärt; --add-host erklärt ihn
cli-sources-invalid = das Manifest würde mit dieser Änderung nicht bestehen, deshalb wurde nichts geschrieben: { $findings }
cli-sources-set-created = Der Ordner { $folder } für den Adapter { $adapter } wurde aus seinem eingebauten Manifest angelegt; er ersetzt den eingebauten Adapter ab dem nächsten Start.
cli-sources-set-host-added = Der Host { $host } steht jetzt in [net] hosts; freemapper fragt diesen Server für diesen Adapter an.
cli-sources-set-next = Prüfen Sie ihn mit `freemapper adapters check { $folder }`. Quellenangabe und Lizenz blieben, wie sie waren: Halten Sie sie richtig, wenn der Dienst den Betreiber gewechselt hat. Starten Sie den MCP-Server oder die Gebietsseite neu.
cli-sources-diff-no-folder = Sie haben keinen Ordner des Adapters { $adapter } ({ $folder }); es gibt nichts zu vergleichen
cli-sources-diff-none = Ihr Ordner enthält dieselben Adressen wie das eingebaute Manifest
cli-sources-update-stored = Liste der Korrekturen vom { $issued } gespeichert; { $applied } ihrer Korrekturen gelten für dieses Programm.
cli-sources-update-current = Die Liste der Korrekturen vom { $issued } ist schon gespeichert.
cli-sources-update-older = Die Liste bei GitHub ist vom { $offered }, älter als die gespeicherte vom { $stored }; die gespeicherte bleibt.
cli-sources-update-source-build = Dieses freemapper wurde aus dem Quelltext gebaut und fragt GitHub nicht nach Korrekturen von Adressen; ein Release-Programm tut das.
cli-sources-update-failed = die Liste der Korrekturen ließ sich nicht holen: { $reason }
cli-sources-update-mode-set = Die tägliche Prüfung auf die Liste der Korrekturen ist { $mode } (Einstellung in { $path }).
cli-sources-update-removed = Die gespeicherte Liste der Korrekturen ist gelöscht. Ab dem nächsten Start gelten die Adressen des Programms.
cli-sources-update-none = Es ist keine Liste der Korrekturen gespeichert; `freemapper sources update` holt eine.
cli-sources-corrections-head = Liste der Korrekturen vom { $issued } (Signatur geprüft), Einträge: { $count }
cli-corrections-invalid = die gespeicherte Liste der Korrekturen wird nicht verwendet: { $reason }
cli-corrections-refused = die Korrektur von { $adapter } bei { $path } wird nicht verwendet: { $reason }
cli-corrections-daily-stored = Eine neuere Liste der Korrekturen von Adressen wurde gespeichert (vom { $issued }); { $applied } ihrer Korrekturen gelten für dieses Programm.
help-sources-list-json = Die Liste als JSON ausgeben
help-sources-check-live = Auch die Dienste des Adapters für das Rechteck aus --bbox anfragen und sagen, was jeder liefert. Die Anfragen bleiben auf den Hosts, die das Manifest erklärt
help-sources-check-bbox = Das Rechteck der Live-Prüfung in Grad, als minLon,minLat,maxLon,maxLat. Es liegt innerhalb der Grenze des Adapters; 150 m mal 150 m genügen
help-sources-check-json = Das Ergebnis als JSON ausgeben
help-sources-schema-json = Das Ergebnis als JSON ausgeben
help-sources-update = Holt die signierte Liste der Korrekturen von Adressen von GitHub und speichert sie, damit ein umgezogener Dienst ohne neues Release wieder geht. Nur auf Wunsch: nichts sonst fragt GitHub danach, außer du schaltest die tägliche Prüfung mit --mode on ein
help-sources-update-mode = Schaltet die tägliche Prüfung auf die Liste ein oder aus (Standard: aus) und tut sonst nichts
help-sources-update-remove = Löscht die gespeicherte Liste; ab dem nächsten Start gelten die Adressen des Programms
help-sources-corrections = Zeigt die gespeicherte Liste der Korrekturen und was jede für dieses Programm bewirkt
help-sources-corrections-json = Das Ergebnis als JSON ausgeben
help-arg-adapters-from-project = Auch die Adapter im Ordner `adapters` des Projektordners laden. freemapper nennt jeden davon mit den Hosts, die er anfragt. Nur für ein Projekt, dem Sie vertrauen: Ein Adapter lässt freemapper die Server anfragen, die er nennt

## Die Zusammenfassung eines Laufs, für den MCP-Server und die Gebietsseite

cli-internal-error = Interner Fehler: { $message }
cli-pdf-sources-invalid = pdf_sources muss auto, full oder credit-only sein, nicht { $value }
cli-view-unknown = Eine Ansicht ist no-paths, brown-only, no-north-lines, no:<Codes> oder only:<Codes>, nicht { $value }
cli-view-empty = Die Liste { $value } nennt keinen Symbolcode
cli-view-bad-code = { $value } ist kein Symbolcode wie 505 oder 501.6
cli-summary-training-view = { $map } und { $pdf } geschrieben (eine Ansicht der Trainingskarte)
cli-summary-kept-training-view = Die Dateien der Ansicht { $view } der Trainingskarte bleiben; zum Erneuern --force angeben
cli-summary-training-view-failed = Die Ansicht der Trainingskarte ist fehlgeschlagen: { $error }
cli-estimate-disk-unreadable = Der freie Speicherplatz von { $path } lässt sich nicht lesen ({ $message })
cli-summary-wrote-map = Karte { $path } geschrieben
cli-summary-kept-map = Die vorhandene Karte { $path } bleibt (sie kann die Arbeit der Kartiererin oder des Kartierers enthalten)
cli-summary-map-lacks-templates = Die Karte verweist noch nicht auf die Bildvorlagen. Starten Sie die Pipeline mit force, um sie zu ersetzen; die alte bleibt als .omap.bak erhalten.
cli-summary-map-lacks-buildings = Die Karte hat noch keine ALKIS-Gebäude. Starten Sie die Pipeline mit force, um sie zu ergänzen; das ersetzt die Karte, die alte bleibt als .omap.bak erhalten.
cli-summary-map-lacks-canopies = Der Karte fehlen die ALKIS-Überdachungen und Carports (522), die jetzt Kartenobjekte sind. Starten Sie die Pipeline mit force, um sie zu ergänzen; das ersetzt die Karte, die alte bleibt als .omap.bak erhalten.
cli-summary-map-light = Die Grundkarte: { $joined } Linien verbunden, { $left } verdeckte oder zu kleine Objekte in die Kandidaten-Layer gelegt (nichts verschoben)
cli-summary-map-light-kept = Die Kandidaten-Layer enthalten jetzt auch { $left } Objekte oder Abschnitte, die diese Version von der Grundkarte nimmt (mit freemapper:generalized markiert). Die behaltene Karte hat sie noch, sie erscheinen also doppelt. Starten Sie die Pipeline mit force, um die Karte zu bereinigen; die alte bleibt als .omap.bak erhalten.
cli-summary-map-old-candidates = Die Karte nennt noch templates/candidates.omap; dieser Lauf hat sie mit allen Kandidaten gefüllt. Die Kandidaten gibt es jetzt auch in acht Layern, je einer Datei (templates/candidates-*.omap). Die Karte führt sie nach einem Lauf mit force (die alte Karte bleibt als .omap.bak erhalten), oder die Kartiererin oder der Kartierer fügt sie in OOM hinzu (Vorlagen > Vorlage öffnen …).
cli-summary-paper-frame-kept-map = Die Papierrahmen stehen jetzt in der Vorlagenkarte templates/paper-frame.omap. Die vorhandene Karte bleibt unverändert und führt sie deshalb nicht: Die Kartiererin oder der Kartierer öffnet sie in OpenOrienteering Mapper (Vorlagen > Vorlage öffnen …), oder die Karte führt sie nach einem Lauf mit force (die alte Karte bleibt als .omap.bak erhalten).
cli-summary-wrote-ocad = OCAD-Karte { $path } geschrieben ({ $count ->
        [one] 1 Objekt
       *[other] { $count } Objekte
    })
cli-summary-kept-ocad = Die vorhandene OCAD-Karte { $path } bleibt (sie kann die Arbeit der Kartiererin oder des Kartierers enthalten; force ersetzt sie)
cli-summary-ocad-old-candidates = Die OCAD-Karte nennt noch { $path } als Hintergrundkarte; dieser Lauf hat sie mit allen Kandidaten gefüllt. Die Kandidaten gibt es jetzt auch in acht Layern, je einer Datei (-candidates-*.ocd). Die OCAD-Karte führt sie nach einem Lauf mit force (die alte Karte bleibt als .ocd.bak erhalten), oder die Kartiererin oder der Kartierer fügt sie in OCAD als Hintergrundkarten hinzu.
cli-summary-ocad-left-out = In den OCAD-Karten fehlen: { $skipped ->
        [one] 1 Objekt
       *[other] { $skipped } Objekte
    } und { $dropped ->
        [one] 1 entarteter Teil
       *[other] { $dropped } entartete Teile
    }
cli-summary-ocad-symbols = Wählen Sie in OCAD Symbol > Farben und Symbole laden von … und nehmen Sie den offiziellen Symbolsatz{ $kind ->
        [forest] {" "}ISOM 2017-2
        [mtbo] {" "}ISMTBOM 2022
        [schoolyard] , den IOF-Schulsatz 2019
       *[other] {" "}ISSprOM 2019
    }; er ersetzt die Platzhaltersymbole nach ihrer Nummer.
cli-summary-ocad-failed = OCAD-Export fehlgeschlagen: { $error }
cli-summary-pdf-without-credits = PDF ohne Quellenangaben: ODbL und dl-de/by-2-0 verlangen, dass Sie die Quellen nennen, wenn Sie die Karte weitergeben; siehe ATTRIBUTION.txt
cli-summary-wrote-pdf = Karte { $path } geschrieben (ohne Kandidaten)
cli-summary-pdf-failed = PDF-Export fehlgeschlagen: { $error }
cli-summary-wrote-pdf-candidates = Prüfausdruck { $path } geschrieben (die Karte mit jedem Kandidaten, lagetreu)
cli-summary-pdf-candidates-failed = Export des Prüfausdrucks fehlgeschlagen: { $error }
cli-summary-training-failed = Export der Trainingskarte fehlgeschlagen: { $error }
cli-summary-kept-training = Die vorhandene Trainingskarte { $path } bleibt, damit ein Lauf keine überschreibt, die gedruckt oder weitergegeben wurde; zum Erneuern löschen oder force setzen

## Der MCP-Server. Tool-, Parameter- und Feldnamen bleiben Englisch.

mcp-error-no-home = Dieses System hat keinen Home-Ordner; geben Sie einen absoluten Pfad an
mcp-error-relative-path = { $path } ist ein relativer Pfad; geben Sie einen absoluten Pfad an oder einen, der mit ~ beginnt
mcp-error-home-folder = { $path } ist der Home-Ordner selbst; nehmen Sie einen Ordner darin, z. B. ~/maps/school
mcp-error-no-project = In { $path } liegt kein freemapper-Projekt; rufen Sie zuerst create_project auf
mcp-error-unknown-kind = Unbekannte Kartenart { $kind }; möglich sind "schoolyard", "sprint" und "forest"
mcp-error-reading = { $path } lässt sich nicht lesen: { $error }
mcp-error-one-area-source = Geben Sie genau eines an: osm_id (aus find_place) oder geojson
mcp-error-page-open = Die Seite zur Gebietsauswahl für dieses Projekt ist noch offen; bitten Sie die Nutzerin oder den Nutzer, das Gebiet zu speichern und auf der Seite „Fertig“ zu drücken, und starten Sie dann die Pipeline
mcp-error-no-job = Keinen Job { $job } gefunden; start_pipeline und permits_for_area geben die Job-IDs dieser Sitzung zurück
mcp-error-job-running = { $job } läuft noch für { $path }; es läuft immer nur eine Pipeline, weil sich die Projekte den Zwischenspeicher teilen. Starten Sie diese, wenn project_status finished oder failed meldet
mcp-error-page-start = Die Seite lässt sich nicht starten: { $error }
mcp-created-project = Projekt { $path } für { $area } angelegt ({ $kind ->
        [schoolyard] Schulhof
        [forest] Wald
       *[sprint] Sprint
    }, 1:{ $scale }). Als Nächstes: estimate_download, dann start_pipeline.
mcp-created-project-given-area = Projekt { $path } für das angegebene Gebiet angelegt ({ $kind ->
        [schoolyard] Schulhof
        [forest] Wald
       *[sprint] Sprint
    }, 1:{ $scale }). Als Nächstes: estimate_download, dann start_pipeline.
mcp-page-already-open = Die Seite für diesen Ordner ist schon offen; sie behält die Einstellungen, mit denen sie geöffnet wurde.
mcp-page-next = Bitten Sie die Nutzerin oder den Nutzer, das Gebiet auf der Seite zu wählen und dann „Speichern“ und „Fertig“ zu drücken.
mcp-preview-of = Vorschau von { $layer }
mcp-permits-next = Die Genehmigungshinweise werden erstellt. Fragen Sie project_status mit dieser job_id ab; ist der Job fertig, enthält permits_md den Text von permits.md. Geben Sie ihn als Hinweis weiter, nicht als Rechtsauskunft.
mcp-instructions = freemapper erzeugt Startprojekte für OpenOrienteering Mapper für Orientierungslaufkarten (Schulhof 1:1000, Sprint 1:4000, Wald 1:15000) aus amtlichen Geodaten von { $states } sowie aus OSM. Ablauf: find_place (die Schule oder das Gebiet nach Namen suchen; ein Ergebnis mit has_area wählen) → create_project (ein neuer Ordner, absoluter Pfad, mit der osm_id) → estimate_download (der Nutzerin oder dem Nutzer sagen, wie viel geladen wird) → start_pipeline (gibt eine Job-ID zurück; das Laden kann Minuten dauern) → project_status (alle paar Sekunden abfragen, bis der Zustand finished oder failed ist) → list_layers und preview_layer (die Kartenvorlagen zeigen). Danach öffnet die Nutzerin oder der Nutzer die Kartendatei in OpenOrienteering Mapper. Passt kein Ort oder soll das Gebiet gezeichnet werden, öffnet open_area_selector eine Seite im Browser, auf der das Gebiet gezeichnet oder gewählt und gespeichert wird (das legt das Projekt an); weiter mit estimate_download, sobald es gespeichert ist. Pfade müssen absolut sein oder mit ~ beginnen. Es läuft immer nur eine Pipeline. permits_for_area erstellt die Genehmigungshinweise eines Projekts (Verwaltungseinheiten, Schutzgebiete, wer die Flächen betreibt; ein Hinweis, keine Rechtsauskunft) als Job wie start_pipeline. check_update sagt, ob es eine neuere Version von freemapper gibt; install_update installiert sie, nur mit confirm: true nach Zustimmung der Nutzerin oder des Nutzers, und danach startet der Assistent den freemapper-Server neu.
mcp-tool-check-update = Ob es eine neuere Version von freemapper gibt: ihre Versionsnummer, ihr Erscheinungsdatum, die Versionshinweise und die Downloadgröße, oder dass diese Version aktuell ist. Installiert nichts.
mcp-tool-create-project = Legt einen Projektordner für ein Kartengebiet an. Geben Sie osm_id (aus find_place) oder eine GeoJSON-Datei an. kind ist schoolyard (1:1000, Standard), sprint (1:4000) oder forest (1:15000).
mcp-param-create-project-dir = Neuer Projektordner (absoluter Pfad oder mit ~ beginnend).
mcp-param-create-project-geojson = Statt osm_id: eine GeoJSON-Datei mit dem Polygon des Kartengebiets (EPSG:4326).
mcp-param-create-project-kind = "schoolyard" (Standard, 1:1000), "sprint" (1:4000) oder "forest" (1:15000).
mcp-param-create-project-osm-id = OSM-Objekt des Kartengebiets aus find_place, z. B. "way/992423119".
mcp-param-create-project-part = Mit osm_id: welcher Teil einer Fläche aus mehreren getrennten Teilen verwendet wird (1 ist der größte).
mcp-param-create-project-scale = Maßstabszahl: Schulhof 1000; Sprint 500–8000 (üblich 3000, 4000, 5000; Standard 4000); Wald 5000–25000 (üblich 7500, 10000, 15000; Standard 15000). Jeder andere Maßstab im Bereich wird abgelehnt, solange accept_unusual_scale nicht true ist.
mcp-param-create-project-accept-unusual-scale = Bestätigt einen Maßstab, der für die Kartenart nicht üblich ist (Dateien in diesem Maßstab liegen womöglich außerhalb der IOF-Norm). Ohne Bestätigung wird ein solcher Maßstab mit einem Fehler abgelehnt. Standard false.
mcp-param-create-project-title = Kartentitel für die Randangaben (Standard: der Ordnername).
mcp-tool-estimate-download = Was start_pipeline für ein Projekt laden wird: die Kacheln, jeder Download mit seiner Größe in MB, ob er im Zwischenspeicher liegt und ob er auf den Datenträger passt, die noch zu ladenden MB und unter disk der freie Platz der Datenträger von Zwischenspeicher und Projekt mit Meldungen zu dem, was nicht passt (sagen Sie es der Nutzerin oder dem Nutzer).
mcp-param-estimate-download-dir = Projektordner (absoluter Pfad oder mit ~ beginnend).
mcp-tool-find-place = Sucht eine Schule, einen Park oder einen anderen Ort nach Namen (OpenStreetMap Nominatim). Liefert bis zu 5 Treffer, Flächen zuerst; nur Treffer mit has_area können ein Kartengebiet sein. Eine leere Liste heißt, dass nichts gefunden wurde.
mcp-param-find-place-query = Name der Schule oder des Ortes, z. B. "Clara-Zetkin-Schule Strausberg".
mcp-tool-install-update = Installiert die neueste Version von freemapper über dieses Programm. Rufen Sie es erst auf, wenn die Nutzerin oder der Nutzer zugestimmt hat, und mit confirm true. Die neue Version gilt, sobald der Assistent den freemapper-Server neu startet.
mcp-param-install-update-confirm = true, sobald die Nutzerin oder der Nutzer der Installation der neueren Version zugestimmt hat; ohne das wird nichts installiert.
mcp-tool-list-layers = Die Ebenen eines Projekts: die Karte, die neun Kandidaten-Layer, die Papierrahmen (paper-frame, nur wenn auf der Gebietsseite Rahmen übernommen wurden) und die Rastervorlagen, jede mit ihrer Datei, ob es sie schon gibt und welcher Schritt sie erzeugt.
mcp-param-list-layers-dir = Projektordner (absoluter Pfad oder mit ~ beginnend).
mcp-tool-open-area-selector = Öffnet eine Seite im Browser, auf der die Nutzerin oder der Nutzer das Kartengebiet zeichnet (Rechteck oder Polygon) oder einen Ort wählt, die Kacheln und die Downloadgröße sieht und speichert; das Speichern legt den Projektordner an oder ändert sein Gebiet. Liefert die URL für die Nutzerin oder den Nutzer. Die Seite läuft, bis „Fertig“ gedrückt wird; ein weiterer Aufruf für denselben Ordner liefert dieselbe URL.
mcp-param-open-area-selector-dir = Projektordner (absoluter Pfad oder mit ~ beginnend); wird beim Speichern angelegt.
mcp-param-open-area-selector-kind = Kartenart eines neuen Projekts: "schoolyard" (Standard, 1:1000), "sprint" (1:4000) oder "forest" (1:15000).
mcp-param-open-area-selector-ocad = Im Lauf-Block ist das OCAD-Startprojekt vorgewählt. Standard false.
mcp-param-open-area-selector-offline = Im Lauf-Block ist „Nur Zwischenspeicher“ vorgewählt. Standard false.
mcp-param-open-area-selector-open-browser = Die Seite auch im Standardbrowser dieses Rechners öffnen. Standard true.
mcp-param-open-area-selector-pdf = Im Lauf-Block ist die druckfertige PDF vorgewählt. Standard false.
mcp-param-open-area-selector-pdf-candidates = Im Lauf-Block ist der Prüfausdruck (jeder Kandidat) vorgewählt. Standard false.
mcp-param-open-area-selector-pdf-scale-bar = Im Lauf-Block ist die Maßstabsleiste auf den PDFs vorgewählt. Standard false.
mcp-param-open-area-selector-pdf-sources = Quellenzeilen auf den PDFs, mit denen der Block startet: "auto" (Standard), "full" oder "credit-only", wie bei start_pipeline.
mcp-param-open-area-selector-permits = Im Lauf-Block sind die Hinweise zu Genehmigungen vorgewählt. Standard false.
mcp-param-open-area-selector-scale = Maßstabszahl eines neuen Projekts: Schulhof 1000; Sprint 500–8000 (üblich 3000, 4000, 5000; Standard 4000); Wald 5000–25000 (üblich 7500, 10000, 15000; Standard 15000); die Seite bittet den Nutzer um die Bestätigung jedes anderen Maßstabs.
mcp-param-open-area-selector-title = Kartentitel eines neuen Projekts.
mcp-param-open-area-selector-training = Im Lauf-Block ist die Trainingskarte vorgewählt. Standard false.
mcp-tool-preview-layer = Eine PNG-Vorschau (höchstens 800 px) einer Ebene: map (das Bild der Kartenobjekte, das der letzte Lauf geschrieben hat, ohne die Kandidaten) oder eine Rastervorlage: orthophoto, hillshade, slope, relief, ndsm, in Berlin auch k5.
mcp-param-preview-layer-dir = Projektordner (absoluter Pfad oder mit ~ beginnend).
mcp-param-preview-layer-layer = "map", "orthophoto", "hillshade", "slope", "relief", "ndsm" oder "k5" (nur in Berlin).
mcp-tool-project-status = Zustand eines Jobs von start_pipeline oder permits_for_area: running, finished, failed oder cancelled, die letzten Fortschrittszeilen, die Warnungen, die geschriebenen Dateien und das Ergebnis oder der Fehler. Ein fertiger Job von permits_for_area enthält außerdem den Text von permits.md als permits_md.
mcp-param-project-status-job-id = Job-ID aus start_pipeline oder permits_for_area, z. B. "job-1".
mcp-tool-permits-for-area = Erstellt die Genehmigungshinweise eines Projekts: die Verwaltungseinheiten des Kartengebiets, die Schutzgebiete darin und wer die Flächen dort betreibt, mit den Behörden, die zu fragen sind; ein Hinweis, keine Rechtsauskunft. Schreibt permits.md und permits.json in den Ordner. Läuft im Hintergrund und gibt eine job_id zurück; fragen Sie project_status ab, dessen Antwort den Text von permits.md als permits_md enthält, sobald der Job fertig ist. Es läuft immer nur ein Job.
mcp-param-permits-for-area-dir = Projektordner (absoluter Pfad oder mit ~ beginnend).
mcp-param-permits-for-area-offline = Nur die Daten lesen, die ein früherer Lauf im Projekt gespeichert hat, ohne Netzzugriff. Standard false.
mcp-tool-start-pipeline = Lädt die Daten, berechnet die Kartenvorlagen und schreibt das Startprojekt (fetch, derive, export). Läuft im Hintergrund und gibt eine job_id zurück; fragen Sie project_status ab. Es läuft immer nur eine Pipeline. Eine vorhandene Karte bleibt, außer force ist true.
mcp-param-start-pipeline-dir = Projektordner (absoluter Pfad oder mit ~ beginnend).
mcp-param-start-pipeline-force = Eine vorhandene Kartendatei ersetzen und die alte als .omap.bak behalten. Standard false.
mcp-param-start-pipeline-ocad = Zusätzlich einen OCAD-Startpunkt in den Ordner ocad/ schreiben (Format OCAD 12, für alle, die in OCAD arbeiten). Standard false.
mcp-param-start-pipeline-offline = Nur den Zwischenspeicher verwenden, ohne Netzzugriff. Standard false.
mcp-param-start-pipeline-pdf = Zusätzlich <name>.pdf schreiben, die druckfertige Karte (nur die Kartenobjekte, keine Kandidaten). Standard false.
mcp-param-start-pipeline-pdf-candidates = Zusätzlich <name>-candidates.pdf schreiben, den Prüfausdruck: die Karte mit jedem Kandidaten, lagetreu (im Gelände prüfen). Standard false.
mcp-param-start-pipeline-pdf-scale-bar = Die Maßstabsleiste auf die PDFs zeichnen. Standard false (deutsche Karten haben meist keine; die Maßstabszahl bleibt im Titelblock).
mcp-param-start-pipeline-pdf-sources = Quellenzeilen auf den PDFs: "auto" (Standard; die ganze Liste, gekürzt nur, wenn sie mehr als 5 Zeilen braucht), "full" (nie gekürzt) oder "credit-only" (nur die freemapper-Zeile; ODbL und dl-de/by-2-0 verlangen dann, die Quellen zu nennen, wenn die Karte weitergegeben wird). ATTRIBUTION.txt nennt immer jede Quelle.
mcp-param-start-pipeline-permits = Nach der Karte zusätzlich die Genehmigungshinweise schreiben (permits.md und permits.json): Verwaltungseinheiten, Schutzgebiete und wer die Flächen betreibt. Ein Fehler dort ist eine Warnung, kein gescheiterter Job. Standard false.
mcp-param-start-pipeline-training = Zusätzlich die Trainingskarte <name>-training.omap und ihre PDF <name>-training.pdf schreiben: die Karte mit jedem Kandidaten, so bereinigt, dass sie unverändert gedruckt werden kann; mit ocad auch ocad/<name>-training.ocd. Eine vorhandene Trainingskarte bleibt, außer mit force. Standard false.
mcp-param-start-pipeline-training-views = Mit training: zusätzlich die Trainingskarte ohne das, was eine Ansicht weglässt, je Eintrag ein Dateisatz: "no-paths", "brown-only", "no-north-lines" oder eine Liste wie "no:505,506" oder "only:101,102", mit + kombiniert. Die Dateien heißen <name>-training-<Ansicht>.omap und ihre PDF.

cli-contour-interval-saved = Äquidistanz in freemapper.toml gespeichert: { $interval } m; derive rechnet die Höhenlinien damit
cli-contour-interval-auto = Äquidistanz in freemapper.toml: automatisch (die der Kartenart; eine Waldkarte bekommt in flachem Gelände 2,5 m, in steilem 10 m)
cli-steep-slope-saved = Steilheitsschwelle in freemapper.toml gespeichert: { $slope }°; derive sucht damit Böschungen und Felswände
cli-steep-slope-auto = Steilheitsschwelle in freemapper.toml: Standard (etwa 27°)
cli-face-slope-saved = Wandschwelle in freemapper.toml gespeichert: { $slope }°; derive sucht damit Felswandflächen
cli-face-slope-auto = Wandschwelle in freemapper.toml: Standard (70°)
cli-green-thresholds-saved = Grünschwellen in freemapper.toml gespeichert: { $percent } %; derive wertet damit die Punktwolken aus
cli-green-thresholds-auto = Grünschwellen in freemapper.toml: Voreinstellung (20,35,50,35,56)
cli-map-language-saved = Sprache des Kartenrands in freemapper.toml gespeichert: { $language }; der nächste Export schreibt den Rand damit
cli-open-sources-on = Nur offene Quellen; in freemapper.toml gespeichert
cli-open-sources-off = Eingeschränkte Quellen werden wieder verwendet; in freemapper.toml gespeichert
cli-photo-vegetation-off = Bewuchs aus dem Luftbild ist aus; in freemapper.toml gespeichert
cli-photo-vegetation-candidates = Bewuchs aus dem Luftbild kommt auf einen Kandidaten-Layer; in freemapper.toml gespeichert
cli-photo-vegetation-training = Bewuchs aus dem Luftbild kommt auf einen Kandidaten-Layer und in die Trainingskarte; in freemapper.toml gespeichert
help-arg-contour-interval = Äquidistanz in Metern, z. B. `2.5`, oder `auto` für die der Kartenart (Waldkarte: 5 m, in flachem Gelände 2,5 m, in steilem 10 m). Wird in der freemapper.toml gespeichert; derive rechnet die Höhenlinien damit
help-arg-steep-slope = Hangneigung in Grad, ab der das Gelände beim Suchen von Böschungen und Felswänden als steil gilt, z. B. `55`, oder `auto` für den Standard von 27°. In Felsenstädten und Schluchten, wo fast jeder Hang steil ist und Böschungen und Felswände zu einer Fläche verschmelzen, sollte sie höher liegen (55 bis 65). Wird in freemapper.toml gespeichert; derive sucht damit Böschungen und Felswände
help-arg-face-slope = Hangneigung in Grad, ab der das Gelände eine Felswand ist (schwarze Fläche, Symbol 206), z. B. `75`, oder `auto` für den Standard von 70°. 65 ergibt mehr und größere Flächen, auch an steilen Hängen; 75 lässt nur echte Wände übrig. Wird in freemapper.toml gespeichert; derive sucht damit Felswände
help-arg-map-language = Sprache der Texte am Kartenrand (Maßstabszeile, Quellenzeilen): `de` oder `en`. Ohne Angabe übernimmt `init` die Sprache des Programms. Wird in freemapper.toml gespeichert; der nächste Export schreibt den Rand damit
help-arg-open-sources-only = Nur Quellen ohne Veröffentlichungsbeschränkung verwenden, damit die Karte weitergegeben werden kann: in Schweden ohne Byggnad (Gebäude aus OpenStreetMap) und Ortofoto (kein Orthophoto), in Flandern ohne Punktwolken `false` nimmt sie wieder. In freemapper.toml gespeichert
help-arg-photo-vegetation = Bewuchs mit einem Modell aus dem Luftbild schätzen, nur für Sprintkarten: `candidates` legt ihn auf einen Kandidaten-Layer, `training` auch in die Trainingskarte, `off` (Standard) lässt ihn weg. Wird in freemapper.toml gespeichert
help-arg-green-thresholds = Prozentwerte, ab denen die Punktwolken grüne Vegetation ergeben: 406, 408, 410 nach den Echos zwischen 0,8 und 3 m, z. B. `20,35,50` (Voreinstellung), wahlweise gefolgt von denen für 407 und 409 nach dem Unterwuchs, z. B. `20,35,50,35,56`; Dezimalstellen mit Punkt; `auto` für die Voreinstellung. Niedrigere Werte ergeben mehr Grün. Wird in freemapper.toml gespeichert; derive wertet damit aus
cli-content-saved = Inhaltseinstellung in freemapper.toml gespeichert: { $summary }
cli-content-invalid = Die Inhaltseinstellung ist nicht lesbar: { $detail }
help-arg-content = Was direkt auf die Karte kommt: `safe` lässt jedes Objekt dort, wo die Erzeugung es hinlegt, `balanced` (Standard) legt die Objekte des Katasters und der Register auf die Karte, `full` legt alles auf die Karte. Die Wahl wird in freemapper.toml gespeichert
help-arg-content-set = Eine Objektgruppe nach `map`, `candidates` oder `off` schicken, als `GRUPPE=ORT`, z. B. `walls=map`; mehrfach möglich. Gruppen: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets. Wird in freemapper.toml gespeichert
mcp-param-create-project-content = Was direkt auf die Karte kommt: "safe", "balanced" (Standard) oder "full". Wird im Projekt gespeichert. balanced legt die Objekte des Katasters und der Register auf die Karte, full legt alles darauf.
mcp-param-create-project-content-set = Gruppen, die anders als das Profil behandelt werden, als "gruppe=ort" mit dem Ort map, candidates oder off, z. B. "walls=map". Gruppen: walls, fences, hedges, slopes, stairs, trees, water-features, monuments, furniture, passages, contours, landforms, vegetation, out-of-bounds, paths, streets.
mcp-param-create-project-contour-interval = Äquidistanz in Metern, z. B. 2.5; 0 stellt die automatische Wahl wieder her (die der Kartenart; eine Waldkarte bekommt in flachem Gelände 2,5 m, in steilem 10 m). Wird im Projekt gespeichert; das nächste derive rechnet die Höhenlinien damit.
mcp-param-create-project-steep-slope = Hangneigung in Grad, ab der das Gelände beim Suchen von Böschungen und Felswänden als steil gilt, z. B. 55; 0 setzt auf den Standard von 27° zurück. In Felsenstädten und Schluchten, wo fast jeder Hang steil ist und Böschungen und Felswände zu einer Fläche verschmelzen, sollte sie höher liegen (55 bis 65). Wird im Projekt gespeichert; das nächste derive sucht damit Böschungen und Felswände.
mcp-param-create-project-face-slope = Hangneigung in Grad, ab der das Gelände eine Felswand ist (schwarze Fläche, Symbol 206), z. B. 75; 0 setzt auf den Standard von 70° zurück. 65 ergibt mehr und größere Flächen, auch an steilen Hängen; 75 lässt nur echte Wände übrig. Wird im Projekt gespeichert; das nächste derive sucht damit Felswände.
mcp-param-create-project-green-thresholds = Prozentwerte, ab denen die Punktwolken grüne Vegetation ergeben: 406, 408, 410 nach den Echos zwischen 0,8 und 3 m, z. B. "20,35,50" (Voreinstellung), wahlweise gefolgt von denen für 407 und 409 nach dem Unterwuchs, z. B. "20,35,50,35,56"; Dezimalstellen mit Punkt; "auto" für die Voreinstellung. Niedrigere Werte ergeben mehr Grün. Wird in freemapper.toml gespeichert; derive wertet damit aus
mcp-param-create-project-map-language = Sprache der Texte am Kartenrand (Maßstabszeile, Quellenzeilen): "de" oder "en". Ohne Angabe übernimmt init die Sprache des Programms. Wird in freemapper.toml gespeichert; der nächste Export schreibt den Rand damit
mcp-param-create-project-open-sources-only = Nur Quellen ohne Veröffentlichungsbeschränkung verwenden, damit die Karte weitergegeben werden kann: in Schweden ohne Byggnad (Gebäude aus OpenStreetMap) und Ortofoto (kein Orthophoto), in Flandern ohne Punktwolken.
mcp-param-start-pipeline-content = Vor dem Lauf ändern, was direkt auf die Karte kommt: "safe", "balanced" oder "full". Wird im Projekt gespeichert. Standard: die Einstellung des Projekts, sonst balanced.
mcp-param-start-pipeline-content-set = Gruppen, die anders als das Profil behandelt werden, als "gruppe=ort" mit dem Ort map, candidates oder off, z. B. "fences=candidates". Wird im Projekt gespeichert.
mcp-param-start-pipeline-contour-interval = Äquidistanz in Metern, z. B. 2.5; 0 stellt die automatische Wahl wieder her (die der Kartenart; eine Waldkarte bekommt in flachem Gelände 2,5 m, in steilem 10 m). Wird im Projekt gespeichert; das nächste derive rechnet die Höhenlinien damit.
mcp-param-start-pipeline-steep-slope = Hangneigung in Grad, ab der das Gelände beim Suchen von Böschungen und Felswänden als steil gilt, z. B. 55; 0 setzt auf den Standard von 27° zurück. In Felsenstädten und Schluchten, wo fast jeder Hang steil ist und Böschungen und Felswände zu einer Fläche verschmelzen, sollte sie höher liegen (55 bis 65). Wird im Projekt gespeichert; das nächste derive sucht damit Böschungen und Felswände.
mcp-param-start-pipeline-face-slope = Hangneigung in Grad, ab der das Gelände eine Felswand ist (schwarze Fläche, Symbol 206), z. B. 75; 0 setzt auf den Standard von 70° zurück. 65 ergibt mehr und größere Flächen, auch an steilen Hängen; 75 lässt nur echte Wände übrig. Wird im Projekt gespeichert; das nächste derive sucht damit Felswände.
mcp-param-start-pipeline-green-thresholds = Prozentwerte, ab denen die Punktwolken grüne Vegetation ergeben: 406, 408, 410 nach den Echos zwischen 0,8 und 3 m, z. B. "20,35,50" (Voreinstellung), wahlweise gefolgt von denen für 407 und 409 nach dem Unterwuchs, z. B. "20,35,50,35,56"; Dezimalstellen mit Punkt; "auto" für die Voreinstellung. Niedrigere Werte ergeben mehr Grün. Wird in freemapper.toml gespeichert; derive wertet damit aus
mcp-param-start-pipeline-map-language = Sprache der Texte am Kartenrand (Maßstabszeile, Quellenzeilen): "de" oder "en". Ohne Angabe übernimmt init die Sprache des Programms. Wird in freemapper.toml gespeichert; der nächste Export schreibt den Rand damit
mcp-param-start-pipeline-open-sources-only = Nur Quellen ohne Veröffentlichungsbeschränkung verwenden, damit die Karte weitergegeben werden kann: in Schweden ohne Byggnad (Gebäude aus OpenStreetMap) und Ortofoto (kein Orthophoto), in Flandern ohne Punktwolken.
mcp-param-photo-vegetation = Bewuchs mit einem Modell aus dem Luftbild schätzen, nur für Sprintkarten: "candidates" legt ihn auf einen Kandidaten-Layer, "training" auch in die Trainingskarte, "off" lässt ihn weg. Wird im Projekt gespeichert. Standard: die Einstellung des Projekts, sonst aus. Fragen Sie die Person, bevor Sie ihn einschalten.
mcp-error-content = Die Inhaltseinstellung ist nicht lesbar: { $detail }

## Genehmigungshinweise (`freemapper permits`, `run --permits`, ADR 0117). Die Kennungen
## `permits-hint-*` sind die Schlüssel, die die Engine in permits.json speichert; `src/permits.rs`
## prüft, dass jede Kennung `permits-*` verwendet wird. Das Zitat „Nicht für Planungszwecke
## geeignet.“ ist der Wortlaut des BfN und bleibt in jeder Sprache deutsch.

help-permits = Die Genehmigungshinweise eines Projekts schreiben (permits.md und permits.json): die Verwaltungseinheiten, Schutzgebiete und Betreiber, die das Kartengebiet berührt, und wen man dann meist fragt. Fragt das BfN und das BKG und, wo das Bundesland des Kartengebiets eigene offene Dienste hat, diese über die Hosts seines Adapters (Liste im Handbuch, Kapitel 12); in Nordrhein-Westfalen lädt es dafür beim ersten Mal etwa 32 MB, in Brandenburg etwa 4 MB, danach nur neuere Dateien. Liest den OSM-Auszug, der schon im Zwischenspeicher liegt; --offline nimmt die früher geholten Daten
help-permits-dir = Projektordner
help-permits-offline = Nur die früher geholten Daten verwenden, ohne Netzzugriff
help-run-permits = Nach der Karte zusätzlich die Genehmigungshinweise schreiben (permits.md und permits.json); fragt das BfN, das BKG und die offenen Dienste des Bundeslandes (Handbuch, Kapitel 12). Ein Fehler dort ist eine Warnung, die Karte bleibt
cli-wrote-permits = Genehmigungshinweise { $path } geschrieben
cli-summary-wrote-permits = Genehmigungshinweise { $path } geschrieben
cli-permits-failed = Die Genehmigungshinweise ließen sich nicht schreiben: { $error }
cli-permits-source-left-out = Die Genehmigungshinweise lassen { $source } aus: { $reason }
cli-permits-not-read = Die Quelle wurde nicht gelesen
error-permits-stored = { $path }: { $message }; holen Sie die Genehmigungshinweise online neu
error-permits-nothing-read = Keine Quelle der Genehmigungshinweise ließ sich lesen ({ $missing }); holen Sie sie zuerst online
error-permits-missing-not-read = { $source }: nicht gelesen

cli-terrain-tiles-title = Geländekacheln zum Herunterladen
cli-terrain-tiles-intro = Das Geländemodell { $source } lässt sich nur nach einer Anmeldung herunterladen, und die übernimmt freemapper nicht für Sie. Melden Sie sich auf der Seite jeder Kachel unten an, laden Sie sie herunter (etwa { $size } MB) und legen Sie sie in { $folder }. Starten Sie freemapper dann erneut.
permits-title = Hinweise zu Genehmigungen
permits-disclaimer = Hinweis, keine Rechtsauskunft. Maßgeblich sind die zuständigen Behörden. Datenstand und Genauigkeit siehe Tabelle unter „Quellen und Datenstand“; Flächen können fehlen oder veraltet sein (BfN: jährliche Zusammenführung, „Nicht für Planungszwecke geeignet.“).
permits-disclaimer-regional = Hinweis, keine Rechtsauskunft. Maßgeblich sind die zuständigen Behörden. Datenstand und Genauigkeit siehe Tabelle unter „Quellen und Datenstand“; Flächen können fehlen oder veraltet sein.
permits-bfn-merge = Das BfN führt die Daten der Bundesländer einmal im Jahr zusammen und weist sie als nicht für Planungszwecke geeignet aus. Maßgeblich sind die Landesbehörden.
permits-created = Erstellt am { $date } für das Kartengebiet einer { $kind ->
        [schoolyard] Schulhofkarte
        [forest] Waldkarte
       *[other] Sprintkarte
    } ({ $area } ha).
permits-section-admin = Verwaltung
permits-section-protected = Schutzgebiete (BfN)
permits-section-osm-protected = Weitere Schutzgebiete aus OpenStreetMap
permits-section-operators = Betreiber und Eigentümer laut OpenStreetMap
permits-section-hints = Hinweise
permits-section-sources = Quellen und Datenstand
permits-none-admin = VG250 nennt für das Kartengebiet keine Verwaltungseinheit.
permits-none-protected = Im Kartengebiet liegt laut BfN kein Schutzgebiet.
permits-none-osm-protected = OpenStreetMap nennt im Kartengebiet kein Schutzgebiet, das das BfN nicht schon führt.
permits-none-operators = OpenStreetMap nennt für das Kartengebiet keinen Betreiber und keinen Eigentümer.
permits-none-hints = Keine Hinweise.
permits-section-not-read = Die Daten von { $source } wurden nicht gelesen. Der Abschnitt ist deshalb leer, auch wenn es Einträge geben kann.
permits-section-incomplete = Die Daten von { $source } wurden nicht gelesen. Der Abschnitt kann deshalb unvollständig sein.
permits-source = { $source ->
        [vg250] VG250 (BKG)
        [bfn] BfN
       *[osm] OpenStreetMap
    }
permits-source-what = { $source ->
        [vg250] Verwaltungsgebiete 1:250 000 (VG250) des BKG
        [bfn] Schutzgebiete in Deutschland des BfN
       *[osm] OpenStreetMap, aus dem Auszug, den freemapper im Zwischenspeicher hält
    }
permits-level = { $level ->
        [land] Bundesland
        [kreis] Kreis
        [verwaltungsgemeinschaft] Amt oder Verwaltungsgemeinschaft
       *[gemeinde] Gemeinde
    }
permits-admin-line = { $level }: { $name }, { $share }
permits-share = { $percent } %
permits-share-below-one = < 1 %
permits-at-edge = Am Rand berührt (weniger als 0,5 % des Kartengebiets):
permits-at-edge-generalised = VG250 ist auf den Maßstab 1:250 000 generalisiert. Eine Einheit, die nur den Rand berührt, kann davon kommen.
permits-kind = { $kind ->
        [nationalpark] Nationalpark
        [nationales-naturmonument] Nationales Naturmonument
        [naturschutzgebiet] Naturschutzgebiet
        [ffh] FFH-Gebiet (Natura 2000)
        [vogelschutzgebiet] Vogelschutzgebiet (Natura 2000)
        [biosphaerenreservat] Biosphärenreservat
        [biosphaerenreservat-zone] Zone eines Biosphärenreservats
        [landschaftsschutzgebiet] Landschaftsschutzgebiet
       *[naturpark] Naturpark
    }
permits-protected-line = { $kind } „{ $name }“, { $share }
permits-protected-date = Festgesetzt am { $date }
permits-protected-title = Rechtsgrundlage: { $title }
permits-protected-link = Rechtstext: { $url }
permits-protected-site-link = Gebietsseite (Natura 2000): { $url }
permits-protected-year = Datenstand beim BfN: { $year }
permits-osm-line = { $kind }: { $name }, { $share } (OSM { $id })
permits-osm-protect-class = Schutzklasse { $class }
permits-quoted = „{ $text }“
permits-osm-unnamed = ohne Namen
permits-osm-operator = Betreiber laut OSM: { $operator }
permits-osm-boundary-gap = Schutzgebiete, die in OpenStreetMap als Relation mit `type=boundary` erfasst sind, können hier fehlen. Die Angaben von BfN und VG250 sind davon nicht betroffen.
permits-operator-line = { $name } ({ $roles ->
        [operator] Betreiber
        [owner] Eigentümer
       *[both] Betreiber und Eigentümer
    }): { $objects }
permits-column-source = Quelle
permits-column-state = Stand
permits-column-credit = Quellenvermerk und Lizenz
permits-state-read = gelesen, abgerufen am { $date }
permits-state-read-osm = gelesen, OSM-Auszug vom { $date }
permits-state-unreachable = nicht erreichbar ({ $reason })
permits-state-not-read = nicht gelesen
permits-no-credit = nicht verwendet
permits-hint-city-state = Das Kartengebiet liegt in Berlin oder Hamburg. Dort ist meist das Bezirksamt oder eine Landesbehörde zuständig. Den Bezirk bestimmen diese Hinweise noch nicht.
permits-hint-nature-authority = { $kreisfrei ->
        [yes] Schutzgebiete betreffen die untere Naturschutzbehörde. Hier ist das die Stadt { $kreis } selbst.
        [no] Schutzgebiete betreffen die untere Naturschutzbehörde (meist der { $kreis }).
       *[unknown] Schutzgebiete betreffen die zuständige untere Naturschutzbehörde (meist Landkreis oder kreisfreie Stadt).
    }
permits-hint-national-park = Im Nationalpark gelten eigene Regeln. Fragen Sie früh bei der Nationalparkverwaltung nach.
permits-hint-nsg-paths = Im Naturschutzgebiet gilt meist ein Wegegebot. Für einen Lauf abseits der Wege fragen Sie die Naturschutzbehörde.
permits-hint-natura2000 = Ein FFH-Gebiet oder ein Vogelschutzgebiet (Natura 2000) berührt das Kartengebiet. Für eine Veranstaltung kann die Naturschutzbehörde eine Prüfung der Verträglichkeit verlangen.
permits-hint-protected-areas-pl = Im Kartengebiet liegen Schutzgebiete oder Schutzobjekte des Naturschutzes. Bei einem Nationalpark, einem Landschaftspark oder einem Naturschutzgebiet ist meist die Verwaltung des Parks oder Reservats der Ansprechpartner; bei den übrigen Gebieten und Objekten kann die Regionale Direktion für Umweltschutz (RDOŚ) der Woiwodschaft meist sagen, wer zuständig ist. Fragen Sie früh nach, wenn Sie dort eine Veranstaltung planen.
permits-hint-order-office = { $amt ->
        [none] Für Straßen, Plätze und andere öffentliche Flächen ist meist das Ordnungsamt der Gemeinde { $gemeinde } zuständig.
       *[other] Für Straßen, Plätze und andere öffentliche Flächen ist meist das Ordnungsamt zuständig: { $amt }, für die Gemeinde { $gemeinde }.
    }
permits-hint-park-operator = Betreiber eines Parks oder Gartens im Kartengebiet laut OpenStreetMap: { $operator }. Fragen Sie dort nach, bevor Sie ihn nutzen.
permits-hint-school-operator = Träger oder Betreiber der Schule oder Einrichtung laut OpenStreetMap: { $operator }. Für das Gelände fragen Sie die Schulleitung oder diesen Träger.
permits-section-districts = Bezirke ({ $source })
permits-section-green-spaces = Grünanlagen ({ $source })
permits-section-owners = Eigentum des Bundeslandes und des Bundes ({ $source })
permits-section-monuments = Denkmale ({ $source })
permits-section-protected-objects = Naturdenkmale und andere Schutzobjekte ({ $source })
permits-none-districts = Laut { $source } liegt das Kartengebiet in keinem Bezirk.
permits-none-green-spaces = Laut { $source } liegt im Kartengebiet keine öffentliche Grünanlage.
permits-none-owners = Laut { $source } liegt im Kartengebiet kein Grundstück des Bundeslandes oder des Bundes.
permits-none-monuments = Laut { $source } liegt im Kartengebiet kein Denkmal.
permits-none-protected-objects = Laut { $source } liegt im Kartengebiet keines der Schutzobjekte, die die Quelle führt.
permits-none-sampled = An den abgefragten Punkten nennt { $source } hierzu nichts.
permits-gaps = Der Bestand von { $source } ist nicht vollständig: { $gaps }.
permits-sampled = { $source } gibt nur für einzelne Punkte Auskunft. freemapper hat an einem Raster von Punkten über der Karte gefragt: Die Anteile sind geschätzt, und was zwischen den Punkten liegt, kann fehlen.
permits-share-line = { $name }: { $share }
permits-count-line = { $name }: { $count }
permits-green-space-district = Bezirk { $district }
permits-green-space-dedication = Widmung: { $dedication }
permits-playgrounds-none = Im Kartengebiet liegt kein öffentlicher Spielplatz.
permits-playgrounds-one = Im Kartengebiet liegt ein öffentlicher Spielplatz. Er ist nicht einzeln aufgeführt.
permits-playgrounds-many = Im Kartengebiet liegen { $count } öffentliche Spielplätze. Sie sind nicht einzeln aufgeführt.
permits-owner-other = Andere öffentliche Eigentümer
permits-owners-rest = Für die übrigen Flächen nennen die Daten keinen Eigentümer.
permits-monuments-total = Denkmale ganz oder zum Teil im Kartengebiet: { $count }.{ $links ->
        [yes] {" "}Die Links führen zu ihren Einträgen in der Denkmalliste.
       *[no] {""}
    }
permits-monuments-links-left = Weitere { $count } Einträge sind hier ohne Link nur gezählt.
permits-object-kind = { $kind ->
        [natural-monument] Naturdenkmal
        [protected-landscape-part] Geschützter Landschaftsbestandteil
        [biotope] Geschütztes Biotop
        [national-park] Nationalpark (park narodowy)
        [park-buffer-zone] Pufferzone eines Parks (otulina)
        [landscape-park] Landschaftspark (park krajobrazowy)
        [nature-reserve] Naturreservat (rezerwat przyrody)
        [protected-landscape-area] Landschaftsschutzgebiet (obszar chronionego krajobrazu)
        [natura2000-habitats] Natura-2000-Gebiet für Lebensräume (SOO)
        [natura2000-birds] Natura-2000-Gebiet für Vögel (OSO)
        [ecological-site] Ökologische Fläche (użytek ekologiczny)
        [landscape-complex] Natur- und Landschaftskomplex (zespół przyrodniczo-krajobrazowy)
        [documentation-site] Dokumentationsstätte (stanowisko dokumentacyjne)
        [natural-monument-pl] Naturdenkmal (pomnik przyrody)
        [national-park-cz] Nationalpark (národní park, NP)
        [protected-landscape-area-cz] Landschaftsschutzgebiet (chráněná krajinná oblast, CHKO)
        [national-nature-reserve] Nationales Naturreservat (národní přírodní rezervace, NPR)
        [national-nature-monument] Nationales Naturdenkmal (národní přírodní památka, NPP)
        [nature-reserve-cz] Naturreservat (přírodní rezervace, PR)
        [nature-monument-cz] Naturdenkmal (přírodní památka, PP)
        [protective-zone-cz] Schutzzone (ochranné pásmo)
        [nature-zone-cz] Zone des Naturschutzes (zóna ochrany přírody)
        [natura2000-habitats-cz] Natura-2000-Gebiet für Lebensräume (evropsky významná lokalita, EVL)
        [natura2000-birds-cz] Natura-2000-Gebiet für Vögel (ptačí oblast, PO)
        [memorial-tree] Geschützter Baum (památný strom)
        [national-park-se] Nationalpark (nationalpark)
        [nature-reserve-se] Naturreservat (naturreservat)
        [culture-reserve-se] Kulturreservat (kulturreservat)
        [nature-monument-se] Naturdenkmal (naturminne)
        [biotope-protection-se] Biotopschutzgebiet (biotopskyddsområde)
        [animal-plant-protection-se] Tier- und Pflanzenschutzgebiet (djur- och växtskyddsområde)
        [landscape-image-protection-se] Landschaftsbildschutzgebiet (landskapsbildsskyddsområde)
        [water-protection-area-se] Wasserschutzgebiet (vattenskyddsområde)
        [interim-ban-se] Vorläufiges Verbot (interimistiskt förbud)
        [national-park-at] Nationalpark
        [nature-reserve-at] Naturschutzgebiet
        [european-protected-area-at] Europaschutzgebiet (Natura 2000)
        [landscape-protection-at] Landschaftsschutzgebiet
        [protected-landscape-part-at] Geschützter Landschaftsteil
        [nature-park-at] Naturpark
        [biosphere-reserve-at] Biosphärenpark
        [site-of-special-scientific-interest] Gebiet von besonderem wissenschaftlichem Interesse (SSSI)
        [other-protected-area-at] Sonstiges Schutzgebiet
        [national-park-fr] Nationalpark (parc national)
        [national-nature-reserve-fr] Nationales Naturschutzgebiet (réserve naturelle nationale)
        [regional-nature-reserve-fr] Regionales Naturschutzgebiet (réserve naturelle régionale)
        [natura2000-habitats-fr] Natura-2000-Gebiet für Lebensräume (site d'importance communautaire, zone spéciale de conservation)
        [natura2000-birds-fr] Natura-2000-Vogelschutzgebiet (zone de protection spéciale)
        [znieff1-fr] ZNIEFF Typ I, ein Inventar ohne rechtlichen Schutz
        [znieff2-fr] ZNIEFF Typ II, ein Inventar ohne rechtlichen Schutz
        [biotope-order-fr] Biotopschutzverordnung (arrêté de protection de biotope)
        [regional-nature-park-fr] Regionaler Naturpark (parc naturel régional)
        [coastal-conservatory-fr] Fläche des Conservatoire du littoral
        [biological-reserve-fr] Biologisches Reservat (réserve biologique)
        [state-forest-fr] Staatswald (forêt domaniale)
        [public-forest-fr] Öffentlicher Wald unter Forstregime (forêt soumise au régime forestier)
        [natura2000-nl] Natura-2000-Gebiet (Natura 2000-gebied)
        [natura2000-dk] Natura-2000-Gebiet (Natura 2000-område)
        [protected-area-no] Schutzgebiet (verneområde)
        [natura2000-fi] Natura-2000-Gebiet (Natura 2000 -alue)
        [protected-area-fi] Naturschutz- oder Wildnisgebiet (luonnonsuojelualue, erämaa-alue)
        [natura2000-ee] Natura-2000-Gebiet (loodusala, linnuala)
        [protected-area-ee] Schutzgebiet oder geschütztes Naturobjekt (kaitseala, hoiuala, kaitstav üksikobjekt)
        [natura2000-it] Natura-2000-Gebiet (ZSC, ZPS)
        [park-tn] Naturpark oder Nationalpark (parco naturale, parco nazionale)
        [reserve-tn] Naturreservat der Provinz (riserva naturale provinciale)
        [biotope-bz] Geschütztes Biotop (biotopo protetto)
        [natural-monument-bz] Naturdenkmal (monumento naturale)
        [landscape-bz] Landschaftsschutzgebiet oder Bannzone (tutela paesaggistica)
        [element-bz] Geschütztes Landschaftselement
        [natura2000-be] Natura-2000-Gebiet (Natura 2000-gebied, zone Natura 2000)
        [protected-area-be] Schutzgebiet (natuurreservaat, réserve naturelle)
        [national-park-ch] Schweizerischer Nationalpark
        [nature-park-ch] Naturpark von nationaler Bedeutung
        [federal-inventory-ch] Objekt eines Bundesinventars
        [game-reserve-ch] Jagdbanngebiet oder Vogelreservat des Bundes
        [forest-reserve-ch] Waldreservat
        [emerald-site-ch] Smaragd-Gebiet (Emerald-Netzwerk)
        [wildlife-quiet-zone-ch] Wildruhezone
        [area-of-special-scientific-interest] Gebiet von besonderem wissenschaftlichem Interesse (ASSI)
        [special-area-of-conservation] Besonderes Schutzgebiet für Lebensräume (SAC, Natura 2000)
        [special-protection-area] Vogelschutzgebiet (SPA, Natura 2000)
        [ramsar-site] Ramsar-Gebiet (Feuchtgebiet internationaler Bedeutung)
        [nature-reserve-ni] Naturschutzgebiet (NNR oder NR)
       *[special-rules] Fläche mit besonderer Regelung
    }
permits-object-count = { $count } Objekte
permits-object-citations = Rechtsgrundlagen:
permits-source-note = { $source }: „{ $note }“
permits-hint-district-office = { $offices ->
        [hamburg] Für Straßen, Plätze und Grünanlagen im Bezirk { $district } ist meist das Bezirksamt { $district } zuständig, dort das Fachamt Management des öffentlichen Raumes.
       *[berlin] Für Straßen, Plätze und Grünanlagen im Bezirk { $district } sind meist das Ordnungsamt und das Straßen- und Grünflächenamt des Bezirksamts { $district } zuständig.
    }
permits-hint-monument-authority = { $offices ->
        [hamburg] Für die Denkmale im Kartengebiet ist das Denkmalschutzamt Hamburg zuständig.
       *[berlin] Für die Denkmale im Bezirk { $district } ist die untere Denkmalschutzbehörde des Bezirksamts { $district } zuständig.
    }
permits-hint-monument-lower-authority = { $known ->
        [no] Ob im Kartengebiet Denkmale liegen, sagen die Daten hier nicht sicher.
       *[yes] Im Kartengebiet liegen Denkmale.
    } Ob ein Lauf sie berührt, etwa mit einem Posten an einem Denkmal oder einer Strecke durch eine geschützte Anlage, klärt die untere Denkmalschutzbehörde{ $kreisfrei ->
        [yes] . Hier ist das die Stadt { $kreis } selbst.
        [no] , meist der { $kreis }{ $gemeinde ->
            [none] .
           *[other] ; in manchen Bundesländern ist es die Gemeinde { $gemeinde }.
        }
       *[unknown] {" "}(meist der Landkreis oder die kreisfreie Stadt, in manchen Bundesländern die Gemeinde).
    }
permits-hint-nature-object-lower-authority = { $kreisfrei ->
        [yes] Für Naturdenkmale, geschützte Landschaftsbestandteile und geschützte Biotope im Kartengebiet ist die untere Naturschutzbehörde zuständig. Hier ist das die Stadt { $kreis } selbst.
        [no] Für Naturdenkmale, geschützte Landschaftsbestandteile und geschützte Biotope im Kartengebiet ist die untere Naturschutzbehörde zuständig (meist der { $kreis }).
       *[unknown] Für Naturdenkmale, geschützte Landschaftsbestandteile und geschützte Biotope im Kartengebiet ist die untere Naturschutzbehörde zuständig (meist der Landkreis oder die kreisfreie Stadt).
    }
permits-hint-biotope = Im Kartengebiet liegen gesetzlich geschützte Biotope{ $names ->
        [none] {""}
       *[other] {" "}({ $names })
    }. Was sie zerstören oder erheblich beeinträchtigen kann, ist verboten (§ 30 BNatSchG). Legen Sie Posten und Bahnen außerhalb, oder fragen Sie die untere Naturschutzbehörde.
permits-hint-nature-object-authority = { $offices ->
        [hamburg] Für Naturdenkmale und geschützte Landschaftsbestandteile im Bezirk { $district } ist meist das Bezirksamt { $district } zuständig.
       *[berlin] Für Naturdenkmale und geschützte Landschaftsbestandteile im Bezirk { $district } ist die untere Naturschutzbehörde des Bezirksamts { $district } zuständig.
    }
permits-hint-owner-share = { $unnamed ->
        [yes] Laut den offenen Daten des Bundeslandes gehören { $share } des Kartengebiets anderen öffentlichen Eigentümern.
       *[no] Laut den offenen Daten des Bundeslandes gehören { $share } des Kartengebiets dem Eigentümer „{ $owner }“.
    }
permits-hint-owners-unknown = { $rest ->
        [yes] Die Eigentümer der übrigen Flächen sind aus offenen Daten nicht bestimmbar. Bei berechtigtem Interesse (z. B. Veranstalter) kann beim Grundbuchamt ein Grundbuchauszug beantragt werden; für öffentliche Flächen hilft das zuständige Ordnungs- oder Grünflächenamt.
       *[no] Eigentümer dieser Flächen sind aus offenen Daten nicht bestimmbar. Bei berechtigtem Interesse (z. B. Veranstalter) kann beim Grundbuchamt ein Grundbuchauszug beantragt werden; für öffentliche Flächen hilft das zuständige Ordnungs- oder Grünflächenamt.
    }
permits-section-forest-units = Forstverwaltung ({ $source })
permits-section-state-forest = Staatswald ({ $source })
permits-none-forest-units = Laut { $source } liegt das Kartengebiet im Bereich keiner Forstdienststelle.
permits-section-admin-units = Verwaltungseinheiten ({ $source })
permits-none-admin-units = Laut { $source } liegt das Kartengebiet in keiner Verwaltungseinheit des Registers.
permits-section-register-monuments = Denkmale des nationalen Registers ({ $source })
permits-none-register-monuments = Laut { $source } liegt kein eingetragenes Denkmal im Rechteck um das Kartengebiet.
permits-register-monuments-total = Eingetragene Denkmale im Rechteck um das Kartengebiet: { $count }. Das Register gibt keine Position an, diese Hinweise können also nicht sagen, wo sie liegen; das ist auf der Karte zu prüfen.
permits-register-monuments-left = { $count } weitere werden hier nur gezählt, ohne Namen.
permits-section-register-archaeology = Archäologische Denkmale des nationalen Registers ({ $source })
permits-none-register-archaeology = Laut { $source } liegt kein eingetragenes archäologisches Denkmal im Rechteck um das Kartengebiet.
permits-register-archaeology-total = Eingetragene archäologische Denkmale im Rechteck um das Kartengebiet: { $count }. Das Register gibt keine Position an, diese Hinweise können also nicht sagen, wo sie liegen; das ist auf der Karte zu prüfen.
permits-register-archaeology-left = { $count } weitere werden hier nur gezählt, ohne Namen.
permits-section-register-history = Denkmäler der Geschichte ({ $source })
permits-none-register-history = Laut { $source } liegt kein Denkmal der Geschichte im Rechteck um das Kartengebiet.
permits-register-history-in-area = Denkmäler der Geschichte im Kartengebiet: { $count }.
permits-register-history-nearby = Weitere Denkmäler der Geschichte im Rechteck um das Kartengebiet, aber nicht im Kartengebiet: { $count }.
permits-register-history-left = { $count } weitere werden hier nur gezählt, ohne Namen.
permits-admin-unit-code = { $name } (TERYT { $code })
permits-admin-unit-code-ruian = { $name } (RÚIAN { $code })
permits-admin-unit-code-plain = { $name } ({ $code })
permits-none-state-forest = Laut { $source } liegt im Kartengebiet kein Staatswald.
permits-forest-units-reach = Die Forstdienststelle ist für den Wald in ihrem Bereich zuständig. Ihr Bereich kann auch Siedlungen und Felder umfassen.
permits-state-forest-office = zuständig: { $office }
permits-hint-forest-office = { $units ->
        [none] Zuständige Forstdienststelle für den Wald im Kartengebiet: { $office } ({ $administration }). Fragen Sie dort früh nach, wenn Sie eine Veranstaltung im Wald planen.
       *[other] Zuständige Forstdienststelle für den Wald im Kartengebiet: { $office } ({ $administration }), { $units }. Fragen Sie dort früh nach, wenn Sie eine Veranstaltung im Wald planen.
    }
permits-hint-forest-owner = { $office ->
        [known] Für eine Veranstaltung im Wald brauchen Sie die Zustimmung der Waldbesitzer. Wem der Wald gehört, kann meist die Forstdienststelle sagen. In mehreren Bundesländern ist eine organisierte Veranstaltung im Wald außerdem der Forstbehörde anzuzeigen oder von ihr zu genehmigen.
       *[unknown] Für eine Veranstaltung im Wald brauchen Sie die Zustimmung der Waldbesitzer. In mehreren Bundesländern ist eine organisierte Veranstaltung im Wald außerdem der Forstbehörde anzuzeigen oder von ihr zu genehmigen. Welche Forstdienststelle hier zuständig ist, bestimmen diese Hinweise nicht; Auskunft gibt die Forstverwaltung des Bundeslandes oder die untere Forstbehörde.
    }
permits-hint-forest-owner-pl = { $office ->
        [known] Für eine Veranstaltung im Wald brauchen Sie in der Regel die Zustimmung des Waldbesitzers. Wer den Wald betreut, kann meist das oben genannte Forstamt (Nadleśnictwo) sagen. Wald, der nicht zu den Staatsforsten gehört, etwa Privatwald, steht nicht in den Daten dieser Hinweise. Wald, der nicht im Eigentum des Staates steht, etwa Privat- oder Kommunalwald, beaufsichtigt der Starost (starosta) in der Forstwirtschaft (Waldgesetz, Art. 5 Abs. 1 Nr. 2); fragen Sie dort im Starostwo Powiatowe.
       *[unknown] Für eine Veranstaltung im Wald brauchen Sie in der Regel die Zustimmung des Waldbesitzers. Diese Hinweise nennen für das Kartengebiet kein Forstamt der Staatsforsten; die Daten umfassen nur die Staatsforsten, der Wald kann also jemand anderem gehören, etwa einem privaten Eigentümer. Wer der Eigentümer ist, muss gesondert geklärt werden. Wald, der nicht im Eigentum des Staates steht, etwa Privat- oder Kommunalwald, beaufsichtigt der Starost (starosta) in der Forstwirtschaft (Waldgesetz, Art. 5 Abs. 1 Nr. 2); fragen Sie dort im Starostwo Powiatowe.
    }
permits-hint-monument-register-pl = Denkmale des nationalen Registers liegen im Rechteck um das Kartengebiet. Ihre Positionen stehen nicht in den Daten, prüfen Sie also auf der Karte, wo sie liegen. Nach Art. 36 Abs. 1 des Denkmalschutzgesetzes (ustawa o ochronie zabytków) brauchen Konservierungs-, Restaurierungs- und Bauarbeiten an einem eingetragenen Denkmal die Genehmigung des Woiwodschafts-Denkmalpflegers (Wojewódzki Konserwator Zabytków). Seit dem 3. Juni 2026 brauchen Bauarbeiten im Umfeld eines Denkmals, eine Nutzungsänderung, daran angebrachte Anlagen oder Schilder und andere Handlungen, die Substanz oder Aussehen verändern könnten, nur noch eine Meldung an den Konservator (Art. 36aa); er kann binnen 60 Tagen widersprechen und dann eine Genehmigung verlangen. Einen Lauf oder einen Posten als solchen nennt das Gesetz nicht; fragen Sie das Amt des Konservators, wenn eine Veranstaltung ein Denkmal oder seine Umgebung berührt.
permits-hint-archaeology-register-pl = Archäologische Denkmale des nationalen Registers liegen im Rechteck um das Kartengebiet. Ihre Positionen stehen nicht in den Daten, prüfen Sie also auf der Karte, wo sie liegen. Nach Art. 36 Abs. 1 des Denkmalschutzgesetzes (ustawa o ochronie zabytków) brauchen archäologische Forschungen (Pkt 5), die Suche nach verborgenen oder aufgegebenen beweglichen Denkmalen mit elektronischen oder technischen Geräten wie Metallsonden (Pkt 12) und Konservierungs-, Restaurierungs- oder Bauarbeiten an einem eingetragenen Denkmal (Pkt 1) die Genehmigung des Woiwodschafts-Denkmalpflegers (Wojewódzki Konserwator Zabytków). Die Genehmigung für die Suche entfällt am 1. Januar 2027: Dann erlaubt Art. 36b einer volljährigen Person die Suche mit Zustimmung von Eigentümer und Besitzer des Grundstücks nach einer Meldung im Suchregister über die App des Kulturministeriums, und Art. 36c verbietet solche Suchen unter anderem an eingetragenen Denkmalen und im Abstand von weniger als 10 m davon. Einen Spaziergang, einen Lauf oder einen Posten als solchen nennt das Gesetz nicht; fragen Sie das Amt des Konservators, wenn eine Veranstaltung oder Feldarbeit eine eingetragene Stätte berührt.
permits-hint-history-register-pl = Ein Denkmal der Geschichte (Pomnik historii) liegt im oder nahe beim Kartengebiet; der Abschnitt zu den Denkmälern der Geschichte sagt, welches. Der Präsident der Republik Polen erklärt ein unbewegliches Denkmal, das im Register steht, oder einen Kulturpark von besonderem Wert durch Verordnung zum Pomnik historii (Art. 15 Abs. 1 des Denkmalschutzgesetzes, ustawa o ochronie zabytków). Es steht also schon unter dem Schutz des Registers oder des Kulturparks. Für Arbeiten an einem im Register eingetragenen Denkmal muss der Woiwodschafts-Denkmalpfleger (Wojewódzki Konserwator Zabytków) eine Genehmigung erteilen (Art. 36 Abs. 1); in einem Kulturpark legt der Beschluss des Gemeinderats die Verbote und Beschränkungen fest (Art. 16 Abs. 2, Art. 17 Abs. 1). Das Gesetz nennt keinen Spaziergang, Lauf oder Posten als solchen; fragen Sie das Amt des Denkmalpflegers, wenn eine Veranstaltung oder Geländearbeit das Denkmal berührt.
permits-hint-gmina-nature-pl = { $gmina ->
        [none] Im Kartengebiet liegt ein Naturdenkmal (pomnik przyrody), eine ökologische Fläche (użytek ekologiczny), ein Natur- und Landschaftskomplex (zespół przyrodniczo-krajobrazowy) oder eine Dokumentationsstätte (stanowisko dokumentacyjne). Der Gemeinderat (rada gminy) legt sie per Beschluss fest; der Beschluss nennt, wer das Objekt beaufsichtigt und welche Verbote gelten (Art. 44 des Naturschutzgesetzes). Das Gesetz selbst nennt für eine Veranstaltung hier keine Genehmigung. Fragen Sie beim Amt der Gemeinde, in der das Objekt liegt, nach dem Beschluss und der aufsichtführenden Stelle.
       *[other] Im Kartengebiet liegt ein Naturdenkmal (pomnik przyrody), eine ökologische Fläche (użytek ekologiczny), ein Natur- und Landschaftskomplex (zespół przyrodniczo-krajobrazowy) oder eine Dokumentationsstätte (stanowisko dokumentacyjne). Der Gemeinderat (rada gminy) legt sie per Beschluss fest; der Beschluss nennt, wer das Objekt beaufsichtigt und welche Verbote gelten (Art. 44 des Naturschutzgesetzes). Das Gesetz selbst nennt für eine Veranstaltung hier keine Genehmigung. Fragen Sie { $count ->
        [one] beim Amt der Gemeinde ({ $gmina }), in der das Objekt liegt,
       *[other] bei den Ämtern der Gemeinden ({ $gmina }), jeweils für die Objekte in ihrem Gebiet,
    } nach dem Beschluss und der aufsichtführenden Stelle.
    }
permits-hint-gmina-roads-pl = Eine Veranstaltung, die den Verkehr behindert oder eine Straße besonders nutzt, braucht nach Art. 65 des Straßenverkehrsgesetzes (Prawo o ruchu drogowym) eine Genehmigung; der Antrag geht mindestens 30 Tage vorher ein. Sie erteilt die Stelle, die den Verkehr auf der Straße regelt: der Starost für Kreis- und Gemeindestraßen, der Stadtpräsident in einer Stadt mit Kreisrechten, der Marschall der Woiwodschaft oder die GDDKiA für die übrigen Straßen (Art. 10 und 65b). Straßenverwalter einer Gemeindestraße ist der Wójt, Bürgermeister oder Stadtpräsident { $count ->
        [one] der Gemeinde ({ $gmina }); er entscheidet
       *[other] jeder der Gemeinden ({ $gmina }); der jeweilige Verwalter entscheidet
    } über die Inanspruchnahme des Straßenkörpers (Art. 19 und 40 des Gesetzes über die öffentlichen Straßen). Die Kategorie der Straßen zeigen diese Hinweise nicht.
permits-hint-gmina-land-pl = Gehört Land im Kartengebiet der Gemeinde, zum Beispiel ein städtischer Park, ein Platz, ein Schulgelände oder ein Wald, verwaltet es der Wójt, Bürgermeister oder Stadtpräsident, der die Gemeinde vertritt (Art. 30 und 31 des Gemeindeselbstverwaltungsgesetzes). Holen Sie die Zustimmung { $count ->
        [one] beim Amt der Gemeinde ({ $gmina }) ein
       *[other] bei den Ämtern der Gemeinden ({ $gmina }) ein
    }, bevor Sie es nutzen. Diese Hinweise zeigen nicht, wem das Land gehört.
permits-hint-protected-areas-cz = Im Kartengebiet liegen Schutzgebiete oder Schutzobjekte des Naturschutzes. Nach dem Gesetz über Natur- und Landschaftsschutz (Gesetz Nr. 114/1992 Sb.) sind in einem Nationalpark organisierte sportliche, touristische und andere öffentliche Veranstaltungen außerhalb der von der Naturschutzbehörde bestimmten Orte verboten (§ 16 Abs. 1 Buchst. q), und in der Schutzzone eines Nationalparks brauchen solche Massenveranstaltungen außerhalb dieser Orte und außerhalb der bebauten Gebiete die Zustimmung der Behörde (§ 37 Abs. 3 Buchst. d). In einem nationalen Naturreservat ist es verboten, außerhalb der mit Zustimmung der Behörde markierten Wege zu gehen oder zu fahren (§ 29 Buchst. d). Naturschutzbehörden sind unter anderem die Verwaltung eines Nationalparks, die Agentur für Natur- und Landschaftsschutz (AOPK ČR), das Kreisamt (krajský úřad) und das Amt einer Gemeinde mit erweiterter Zuständigkeit (§ 75 Abs. 1). Andere Schutzgebiete und Schutzobjekte haben eigene Schutzbedingungen. Fragen Sie früh bei der Behörde nach, wenn Sie dort eine Veranstaltung planen.
permits-hint-monuments-cz = Im Kartengebiet liegen Kulturdenkmale oder Denkmalgebiete der staatlichen Liste. Nach dem Gesetz über die staatliche Denkmalpflege (Gesetz Nr. 20/1987 Sb., § 14 Abs. 1 und 2) muss der Eigentümer eines Denkmals vor Instandhaltung, Reparatur, Umbau oder einer anderen Änderung des Denkmals oder seiner Umgebung vorab eine Entscheidung oder eine verbindliche Stellungnahme einholen. Dasselbe gilt für den Eigentümer eines Grundstücks in einem Denkmalreservat, einer Denkmalzone oder der Schutzzone eines Denkmals bei einem Bau, einer Änderung eines Baus, Geländearbeiten, einer Anlage oder einem Schild, dem Abbruch eines Bauwerks, der Behandlung von Gehölzen oder Unterhaltungsarbeiten. Entscheiden kann das Amt der Gemeinde mit erweiterter Zuständigkeit{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    }, bei einem nationalen Kulturdenkmal das Kreisamt. Einen Spaziergang, einen Lauf oder einen Posten als solchen nennt das Gesetz nicht; fragen Sie dieses Amt, wenn eine Veranstaltung ein Denkmal berührt oder Anlagen oder Schilder daran anbringt.
permits-hint-forest-owner-cz = Eine gesellschaftliche Massenveranstaltung, etwa eine sportliche oder kulturelle, auf Flächen mit Waldfunktion darf nur mit schriftlicher Zustimmung des Eigentümers des Waldes stattfinden, in dem sie abgehalten wird (Waldgesetz, Gesetz Nr. 289/1995 Sb., § 20 Abs. 5). Der Veranstalter muss sie außerdem spätestens 30 Tage vorher schriftlich dem Amt der Gemeinde mit erweiterter Zuständigkeit{ $orp ->
        [none] {""}
       *[other] {" "}({ $orp})
    } anzeigen, oder dem Kreisamt, wenn die Veranstaltung über den Bezirk einer solchen Gemeinde hinausreicht. Die Anzeige nennt Datum und Ort, die Besetzung der Veranstaltung, die erwartete Teilnehmerzahl und die schriftlichen Zustimmungen der Eigentümer (derselbe Absatz). Diese Hinweise zeigen nicht, wem der Wald gehört; fragen Sie die Waldbesitzer früh.
permits-hint-roads-cz = Eine Veranstaltung, die eine Straße anders als üblich nutzt, etwa eine sportliche, kulturelle oder ähnliche Veranstaltung, die die Sicherheit oder Flüssigkeit des Straßenverkehrs gefährden könnte, braucht die Erlaubnis des zuständigen Straßenverwaltungsamts. Sie wird mit vorheriger Zustimmung des Straßeneigentümers erteilt und, wo Sicherheit oder Flüssigkeit des Verkehrs betroffen sein können, der Polizei der Tschechischen Republik (Straßengesetz, Gesetz Nr. 13/1997 Sb., § 25 Abs. 1 und Abs. 6 Buchst. d). Das Amt ist bei örtlichen Straßen das Gemeindeamt oder, wo es entscheidet, das Amt der Gemeinde mit erweiterter Zuständigkeit, bei Straßen zweiter und dritter Klasse das Amt der Gemeinde mit erweiterter Zuständigkeit (§ 40 Abs. 4 und 5). Gemeinden im Kartengebiet: { $gmina }. Diese Hinweise zeigen nicht, welcher Klasse die Straßen angehören.
permits-hint-protected-areas-se = Im Kartengebiet liegen Schutzgebiete des Naturschutzes. Nach dem Umweltgesetzbuch (Miljöbalken, SFS 1998:808, Kapitel 7) legt der Beschluss über ein Naturreservat, ein Naturdenkmal oder ein Kulturreservat die Einschränkungen fest, die dort gelten; sie können ein Betretungsverbot für das ganze Jahr oder für einen Teil des Jahres enthalten (7 kap. 5, 9 und 10 §). Die Provinzverwaltung (länsstyrelsen) oder die Gemeinde, die den Beschluss erlassen hat, kann bei besonderen Gründen eine Ausnahme erteilen (7 kap. 7 §). In einem Nationalpark schränken Vorschriften die Nutzung von Land und Wasser ein (7 kap. 3 §). In einem Tier- und Pflanzenschutzgebiet können Vorschriften das Recht der Öffentlichkeit zum Aufenthalt einschränken (7 kap. 12 §). In einem Biotopschutzgebiet ist jede Tätigkeit und Maßnahme verboten, die die Natur schädigen kann (7 kap. 11 §). Wer das Jedermannsrecht (allemansrätten) nutzt, muss Rücksicht nehmen (7 kap. 1 §). Fragen Sie die Provinzverwaltung oder den Verwalter des Gebiets früh, wenn Sie dort eine Veranstaltung planen.
permits-hint-protected-areas-at = Im Kartengebiet liegen Schutzgebiete des Naturschutzes. In Österreich ist der Naturschutz Sache der Länder: Jedes Land hat sein eigenes Naturschutzgesetz, und die Verordnung zu einem Schutzgebiet legt fest, was dort erlaubt ist. Sie kann Veranstaltungen, das Verlassen der markierten Wege und Kraftfahrzeuge verbieten oder einschränken oder von einer Bewilligung der Naturschutzbehörde abhängig machen. In einem Nationalpark und in einem Naturschutzgebiet sind die Regeln am strengsten. Naturschutzbehörde ist, je nach Land, die Bezirksverwaltungsbehörde oder die Landesregierung. Fragen Sie sie oder den Verwalter des Gebiets früh, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-councils-gb = Örtliche Verwaltungen im Kartengebiet: { $councils }. Klären Sie Veranstaltungen auf kommunal verwalteten Flächen mit der zuständigen Stelle für Veranstaltungen oder Parks. Fragen Sie auf anderen Flächen den Eigentümer oder Verwalter nach dem Zugang.
permits-hint-protected-sites-ni = Im Kartengebiet liegen Schutzgebiete des Naturschutzes. Für jedes Area of Special Scientific Interest (ASSI) nennt die Ausweisung die Handlungen, die der Zustimmung der Northern Ireland Environment Agency (NIEA) bedürfen (Environment (Northern Ireland) Order 2002). Special Areas of Conservation und Special Protection Areas sind europäische Schutzgebiete (Conservation (Natural Habitats, etc.) Regulations (Northern Ireland) 1995). Fragen Sie früh bei der NIEA an, wenn Sie dort eine Veranstaltung planen, und für eine Veranstaltung in einem Naturschutzgebiet bei dessen Verwalter.
permits-hint-forest-ni = Das Kartengebiet enthält Wald. Viele Wälder in Nordirland verwaltet der Forest Service des Department of Agriculture, Environment and Rural Affairs (DAERA), der für organisierte Veranstaltungen in seinen Wäldern Genehmigungen erteilt. Keine offene Quelle zeigt die Flächen des Forest Service, daher können diese Hinweise nicht sagen, wem der Wald gehört. Fragen Sie früh beim Forest Service oder beim Eigentümer an.
permits-hint-monuments-ni = Im Kartengebiet liegen geschützte Denkmäler (Scheduled Monuments) oder Listed Buildings. Arbeiten an einem Scheduled Monument, auch solche, die seinen Boden stören, brauchen die Zustimmung des Department for Communities (Scheduled Monument Consent; Historic Monuments and Archaeological Objects (Northern Ireland) Order 1995). Fragen Sie früh bei dessen Historic Environment Division an, wenn Ihre Veranstaltung feste Aufbauten errichtet, gräbt oder den Boden in der Nähe auf andere Weise verändert.
permits-hint-monuments-at = Ob im Kartengebiet ein Denkmal liegt, zeigen diese Daten nicht: Dem Programm liegt für Österreich keine Quelle mit der Lage der Denkmale vor. Nach dem Denkmalschutzgesetz (BGBl. Nr. 533/1923) veröffentlicht das Bundesdenkmalamt die Liste der unter Denkmalschutz stehenden unbeweglichen Denkmale, geordnet nach Bundesland, Gemeinde und Adresse; die Liste gibt keine Lage an und ist rechtlich nicht verbindlich. Die Unterschutzstellung ist im Grundbuch ersichtlich. Die Zerstörung oder Veränderung eines geschützten Denkmals bedarf der Bewilligung des Bundesdenkmalamts. Fragen Sie das Landeskonservatorat des Bundesdenkmalamts im Bundesland früh, wenn Ihre Veranstaltung feste Einbauten aufstellt, gräbt oder den Boden anders verändert und Gebäude, Mauern oder Wege von historischem Wert in der Nähe liegen.
permits-hint-protected-areas-fr = Im Kartengebiet liegen Schutzgebiete des Naturschutzes oder Inventare. In Frankreich gelten für ein Schutzgebiet die Regeln des Rechtsakts, mit dem es geschaffen wurde. Sie können Veranstaltungen, den Zutritt, Kraftfahrzeuge und das Verlassen der Wege verbieten oder einschränken oder von einer Genehmigung abhängig machen. Das gilt vor allem in einem Nationalpark und einem Naturschutzgebiet (Umweltgesetzbuch, Code de l'environnement, Art. L. 331-1 ff. und L. 332-1 ff.) sowie in einem Gebiet unter einer Biotopschutzverordnung (arrêté de protection de biotope, Art. R. 411-15 ff.). Eine Sportveranstaltung oder eine andere Veranstaltung in oder nahe einem Natura-2000-Gebiet kann eine Prüfung ihrer Auswirkungen auf das Gebiet erfordern (Art. L. 414-4). Eine ZNIEFF ist ein Inventar ohne rechtlichen Schutz; sie zeigt, wo wertvolle Lebensräume liegen. Fragen Sie den in den Hinweisen genannten Verwalter des Gebiets oder die DREAL der Region früh, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-forest-fr = { $public ->
        [yes] Im Kartengebiet liegt ein öffentlicher Wald unter Forstregime. Der ONF (Office national des forêts) verwaltet die Wälder des Staates (forêts domaniales) sowie die Wälder der Gemeinden und anderer öffentlicher Körperschaften, die dem Forstregime unterliegen (Forstgesetzbuch, Code forestier). Fragen Sie die zuständige Agentur des ONF früh, wenn Sie dort eine Veranstaltung planen, bei einem Gemeindewald auch die Mairie. Private Wälder zeigen diese Hinweise nicht: Fragen Sie deren Eigentümer.
       *[other] Im Kartengebiet liegt Wald. Diese Hinweise zeigen nur die öffentlichen Wälder, die der ONF verwaltet; der meiste Wald in Frankreich ist privat und steht in keinen offenen Daten. Fragen Sie die Eigentümer des Waldes früh, wenn Sie dort eine Veranstaltung planen, in einem Wald unter Forstregime auch den zuständigen ONF.
    }
permits-hint-monuments-fr = Diese Daten zeigen Denkmäler und Stätten nur so weit, wie die Servituten des Géoportail de l'Urbanisme (GPU) reichen: Die Behörden haben sie hochgeladen, daher sind sie nicht vollständig und können veraltet sein, und das Denkmalregister (Mérimée) hat keinen Dienst mit Lagedaten. Ein Denkmal oder eine Stätte kann also im Kartengebiet liegen, obwohl diese Hinweise keines nennen. Um ein geschütztes historisches Denkmal liegt eine Umgebungszone (abords), in der Regel mit 500 m Radius; Arbeiten an einem Grundstück dort brauchen die Zustimmung des Architekten der Gebäude Frankreichs (Architecte des Bâtiments de France, ABF; Code du patrimoine, Art. L. 632-2). Für klassifizierte und eingetragene Stätten (Code de l'environnement, Art. L. 341-1 ff.) und bemerkenswerte Kulturerbestätten (site patrimonial remarquable, Code du patrimoine, Buch VI) gelten eigene Regeln für Arbeiten. Fragen Sie die Départementsstelle für Architektur und Kulturerbe (UDAP) früh, wenn Ihre Veranstaltung feste Aufbauten errichtet, gräbt oder den Boden anderweitig verändert und Gebäude, Mauern oder Wege von historischem Wert in der Nähe liegen. Diese Hinweise zeigen keine archäologischen Stätten.
permits-hint-communes-fr = Gemeinden im Kartengebiet: { $communes }. Der Bürgermeister entscheidet über die Nutzung des öffentlichen Raums und der Gemeindestraßen einer Gemeinde, und eine Sportveranstaltung auf öffentlichen Straßen braucht je nach Art eine Anmeldung oder eine Genehmigung der Präfektur (Sportgesetzbuch, Code du sport). Fragen Sie die Mairie früh, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht die Klasse der Straßen.
permits-hint-protected-areas-dk = Im Kartengebiet liegt ein Natura-2000-Gebiet. Tätigkeiten, die ein solches Gebiet beeinträchtigen können, Veranstaltungen eingeschlossen, können nach den dänischen Naturschutzregeln eine Genehmigung oder eine Prüfung der Auswirkungen brauchen. Zuerst zu fragen sind die Gemeinde (kommune) oder der Verwalter des Gebiets, oft die dänische Naturagentur (Naturstyrelsen). Fragen Sie früh, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-monuments-dk = Im Kartengebiet liegen geschützte Fortidsminder (fredede fortidsminder, Bodendenkmäler). Nach dem Museumsgesetz (museumsloven) darf der Zustand eines geschützten Denkmals und des Streifens um es ohne Erlaubnis der Behörde für Kultur und Schlösser (Slots- og Kulturstyrelsen) nicht verändert werden, und eine Schutzlinie begrenzt das Bauen in der weiteren Umgebung. Fragen Sie die Behörde oder das örtliche Museum früh, wenn Ihre Veranstaltung dort feste Aufbauten errichtet, gräbt oder den Boden anders verändert. Geschützte Gebäude und nicht geschützte Denkmäler stehen nicht in diesen Daten.
permits-hint-forest-dk = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Wald in Dänemark hat viele Eigentümer: die dänische Naturagentur (Naturstyrelsen) für die Staatswälder, Gemeinden, Stiftungen und viele Private. Keine offene Quelle zeigt die Eigentümer, daher können diese Hinweise sie nicht nennen. Das Waldgesetz (skovloven) erlaubt es, im Wald zu gehen, eine organisierte Veranstaltung braucht aber die Zustimmung des Eigentümers. Fragen Sie den Eigentümer früh, wenn Sie dort eine Veranstaltung planen.
permits-hint-protected-areas-no = Im Kartengebiet liegt ein Schutzgebiet (verneområde). Nach dem Naturmangfoldgesetz (naturmangfoldloven) hat jedes Gebiet eine eigene Schutzverordnung (verneforskrift), die Veranstaltungen, Fahrzeuge, Zelten und Feuer verbieten oder beschränken kann und sagt, wer eine Ausnahme erteilt. Die meisten Gebiete verwaltet der Statsforvalteren (die staatliche Verwaltung der Provinz); einige haben einen Schutzgebietsrat. Fragen Sie früh, wenn Sie dort eine Veranstaltung planen. Gebiete, die nur vorgeschlagen sind, stehen nicht in diesen Daten.
permits-hint-monuments-no = Diese Daten zeigen nicht, ob ein Denkmal im Kartengebiet liegt: Das Programm hat keine Quelle mit der Lage der Denkmäler in Norwegen. Nach dem Kulturdenkmalgesetz (kulturminneloven) sind archäologische Stätten aus der Zeit vor 1537 und samische Stätten, die älter als 100 Jahre sind, kraft Gesetzes geschützt, mit einer Sicherungszone von 5 m um sie, und eine Maßnahme, die sie schädigen kann, braucht die Erlaubnis der Fylkeskommune, des Sametinget (Sameparlament) oder der Riksantikvaren (Reichsantiquar, die Denkmalbehörde). Sehen Sie in die öffentliche Karte der Riksantikvaren (Kulturminnesøk) und fragen Sie die Fylkeskommune früh, wenn Ihre Veranstaltung feste Aufbauten errichtet, gräbt oder den Boden anders verändert.
permits-hint-forest-no = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Der meiste Wald in Norwegen gehört Privaten; den Staatswald verwaltet Statskog, und einiges gehört den Gemeinden. Keine offene Quelle zeigt die Eigentümer, daher können diese Hinweise sie nicht nennen. Das Gesetz über die Erholung in der Natur (friluftsloven) erlaubt es, in unbebautem Land zu gehen, eine organisierte Veranstaltung braucht aber die Zustimmung des Eigentümers. Fragen Sie den Eigentümer früh, wenn Sie dort eine Veranstaltung planen.
permits-hint-protected-areas-fi = Im Kartengebiet liegt ein Schutzgebiet: ein Natura-2000-Gebiet, ein Naturschutzgebiet oder ein Wildnisgebiet. Nach dem Naturschutzgesetz (luonnonsuojelulaki) begrenzt der Schutzbeschluss jedes Gebiets, was dort erlaubt ist, und ein Vorhaben, das ein Natura-2000-Gebiet beeinträchtigen kann, braucht eine Prüfung. Den Naturschutz betreut das ELY-Zentrum (elinvoimakeskus), die meisten Staatsflächen verwaltet Metsähallitus. Fragen Sie früh, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-monuments-fi = Im Kartengebiet liegt geschütztes Kulturerbe: Bodendenkmäler, national bedeutende Kulturumgebungen (RKY), Welterbestätten oder geschützte Gebäude. Nach dem Altertumsgesetz (muinaismuistolaki) sind Bodendenkmäler kraft Gesetzes geschützt, und sie zu graben, zu überdecken oder zu verändern braucht die Erlaubnis der Denkmalbehörde Museovirasto. Fragen Sie die Behörde, das Regionalmuseum oder die Gemeinde früh, wenn Ihre Veranstaltung dort feste Aufbauten errichtet, gräbt oder den Boden anders verändert. Gebäude, die ein Plan der Gemeinde schützt, und regionales Erbe stehen nicht in diesen Daten.
permits-hint-forest-fi = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Wald in Finnland hat viele Eigentümer: Private besitzen den größten Teil, Metsähallitus verwaltet den Staatswald, und Unternehmen, Kirchengemeinden und Gemeinden besitzen einiges. Keine offene Quelle zeigt die Eigentümer, daher können diese Hinweise sie nicht nennen. Das Jedermannsrecht (jokamiehenoikeus) erlaubt es, im Wald zu gehen, eine organisierte Veranstaltung braucht aber die Zustimmung des Eigentümers. Fragen Sie den Eigentümer früh, wenn Sie dort eine Veranstaltung planen.
permits-hint-protected-areas-ee = Im Kartengebiet liegt ein Schutzgebiet oder geschütztes Naturobjekt. Nach dem Naturschutzgesetz (looduskaitseseadus) begrenzen die Schutzvorschriften (kaitse-eeskiri) jedes Gebiets, was dort erlaubt ist, und eine Veranstaltung in einem Schutzgebiet kann die Zustimmung des Umweltamtes (Keskkonnaamet) brauchen. Fragen Sie früh, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-monuments-ee = Im Kartengebiet liegen Kulturdenkmäler. Nach dem Denkmalschutzgesetz (muinsuskaitseseadus) sind Denkmäler und ihre Schutzzonen (meist 50 m) geschützt, und dort zu graben oder Aufbauten zu errichten kann die Erlaubnis der Denkmalbehörde (Muinsuskaitseamet) brauchen. Fragen Sie die Behörde oder die Gemeinde früh, wenn Ihre Veranstaltung dort feste Aufbauten errichtet, gräbt oder den Boden verändert.
permits-hint-forest-ee = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Den Staatswald verwaltet die staatliche Forstverwaltung RMK, der Rest gehört Privaten und anderen; diese Hinweise zeigen die Eigentümer nicht. Das Jedermannsrecht (igaüheõigus) erlaubt es, in nicht eingezäuntem Wald zu gehen, eine organisierte Veranstaltung braucht aber die Zustimmung des Eigentümers. Fragen Sie früh bei der RMK oder beim Eigentümer.
permits-hint-municipalities-ee = Das Kartengebiet liegt in: { $municipalities }. Fragen Sie früh bei der Gemeinde, wenn Ihre Veranstaltung eine Genehmigung für öffentliche Veranstaltungen braucht oder Straßen und öffentliche Flächen nutzt.
permits-hint-protected-areas-tn = Im Kartengebiet liegt ein Schutzgebiet: ein Natura-2000-Gebiet, ein Park oder ein Naturreservat der Provinz. Es gilt das Landesgesetz 11/2007 über Wälder und Naturschutz, und Tätigkeiten, die ein Natura-2000-Gebiet beeinträchtigen können, darunter Veranstaltungen, können eine Verträglichkeitsprüfung (valutazione di incidenza) brauchen. Fragen Sie früh bei der Autonomen Provinz Trient, in einem Park auch bei der Parkverwaltung. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-monuments-tn = Im Kartengebiet liegen geschützte Kulturgüter. Nach dem Gesetzbuch der Kultur- und Landschaftsgüter (D.Lgs. 42/2004) brauchen Arbeiten an geschützten Gütern die Genehmigung der Soprintendenza per i beni culturali der Provinz. Fragen Sie früh, wenn Ihre Veranstaltung dort feste Aufbauten errichtet, gräbt oder etwas befestigt.
permits-hint-forest-tn = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Wald im Trentino gehört Gemeinden, den Verwaltungen des Gemeinschaftsbesitzes (ASUC), anderen Körperschaften und Privaten; diese Hinweise zeigen die Eigentümer nicht. Eine organisierte Veranstaltung braucht die Zustimmung des Eigentümers. Wenn Sie ihn nicht kennen, fragen Sie bei der Forststation (stazione forestale) des Gebiets.
permits-hint-municipalities-tn = Das Kartengebiet liegt in: { $municipalities }. Fragen Sie früh bei der Gemeinde (comune), wenn Ihre Veranstaltung eine Genehmigung für öffentliche Veranstaltungen braucht oder Straßen und öffentliche Flächen nutzt.
permits-hint-protected-areas-bz = Im Kartengebiet liegt ein Schutzgebiet oder Schutzobjekt: ein Natura-2000-Gebiet, ein Natur- oder Nationalpark, ein Biotop, ein Naturdenkmal, ein Landschaftsschutzgebiet oder ein geschütztes Landschaftselement. Es gilt das Naturschutzgesetz des Landes (LG 6/2010), und Pläne und Projekte, die ein Natura-2000-Gebiet beeinträchtigen können, brauchen eine Verträglichkeitsprüfung (valutazione di incidenza, Art. 22). Fragen Sie früh beim Amt für Natur der Autonomen Provinz Bozen, ob das Ihre Veranstaltung betrifft, in einem Naturpark auch bei der Parkverwaltung. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-monuments-bz = Im Kartengebiet liegen Baudenkmäler oder archäologische Zonen. Nach dem Gesetzbuch der Kultur- und Landschaftsgüter (D.Lgs. 42/2004) brauchen Arbeiten an geschützten Gütern die Genehmigung des Denkmalamts der Provinz Bozen. Fragen Sie früh, wenn Ihre Veranstaltung dort feste Aufbauten errichtet oder etwas befestigt, und graben Sie in einer archäologischen Zone nichts.
permits-hint-forest-bz = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Wald in Südtirol gehört Privaten, Gemeinden, den Fraktionen (Verwaltungen der Gemeinnutzungsgüter) und anderen Eigentümern; diese Hinweise zeigen sie nicht. Eine organisierte Veranstaltung braucht die Zustimmung des Eigentümers, und es gilt das Forstgesetz des Landes (LG 21/1996). Wenn Sie den Eigentümer nicht kennen, fragen Sie bei der Forststation (stazione forestale) des Gebiets.
permits-hint-municipalities-bz = Das Kartengebiet liegt in: { $municipalities }. Fragen Sie früh bei der Gemeinde (comune), wenn Ihre Veranstaltung eine Genehmigung für öffentliche Veranstaltungen braucht oder Straßen und öffentliche Flächen nutzt.
permits-hint-protected-areas-be = Im Kartengebiet liegt ein Schutzgebiet: ein Natura-2000-Gebiet, ein Naturreservat oder ein ähnliches Gebiet. Der Naturschutz ist Sache der drei Regionen: In Flandern wendet das Agentschap Natuur en Bos (ANB) das Naturdekret (Natuurdecreet) an, in der Wallonie das Département de la Nature et des Forêts (DNF) das Gesetz über den Naturschutz, in der Region Brüssel-Hauptstadt Bruxelles Environnement die Verordnung über den Naturschutz. Tätigkeiten, die ein solches Gebiet beeinträchtigen können, darunter Veranstaltungen, können eine Genehmigung oder eine Prüfung ihrer Auswirkungen brauchen. Fragen Sie die Behörde der Region früh. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-monuments-be = Im Kartengebiet liegt geschütztes Kulturerbe: Denkmäler, Stadt- und Dorfbilder, Landschaften, archäologische Stätten oder ihre Schutzzonen. Das Kulturerbe ist Sache der drei Regionen: In Flandern wendet das Agentschap Onroerend Erfgoed das Dekret über das unbewegliche Erbe (Onroerenderfgoeddecreet) an, in der Region Brüssel-Hauptstadt urban.brussels das Brüsseler Raumordnungsgesetzbuch (CoBAT), in der Wallonie die Agence wallonne du Patrimoine (AWaP) das wallonische Denkmalschutzgesetzbuch. Arbeiten an einem geschützten Objekt oder in seiner Schutzzone brauchen in der Regel eine Genehmigung. Fragen Sie die Behörde früh, wenn Ihre Veranstaltung dort feste Aufbauten errichtet, gräbt oder den Boden anders verändert. Kulturerbe, das nur in einem Inventar steht und nicht geschützt ist, steht nicht in diesen Daten.
permits-hint-forest-be = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Wald in Belgien hat viele Eigentümer: Private, Gemeinden und die Regionen. Das Agentschap Natuur en Bos (ANB) verwaltet den Wald der Flämischen Regierung nach dem Walddekret (Bosdecreet), das Département de la Nature et des Forêts (DNF) betreut den Wald der öffentlichen Eigentümer in der Wallonie nach dem Forstgesetzbuch (Code forestier), und Bruxelles Environnement verwaltet den Sonienwald in Brüssel. Keine offene Quelle zeigt die Eigentümer des Privatwalds, daher können diese Hinweise sie nicht nennen. Eine organisierte Veranstaltung braucht die Zustimmung des Eigentümers und im öffentlichen Wald der Stelle, die ihn verwaltet. Fragen Sie früh, wenn Sie dort eine Veranstaltung planen.
permits-hint-protected-areas-nl = Im Kartengebiet liegt ein Natura-2000-Gebiet. Tätigkeiten, die ein solches Gebiet beeinträchtigen können, darunter Veranstaltungen, können nach den Naturschutzregeln des Umweltgesetzes (Omgevingswet) eine Genehmigung oder eine Prüfung ihrer Auswirkungen brauchen. Zuständig ist in der Regel die Provinz. Fragen Sie früh bei der Provinz oder beim Verwalter des Gebiets nach, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht, welche Regeln für ein bestimmtes Gebiet gelten.
permits-hint-monuments-nl = Im Kartengebiet liegen Rijksmonumente (nationale Denkmäler) oder geschützte Stadt- und Dorfbilder. Arbeiten an einem Rijksmonument brauchen in der Regel eine Umgebungsgenehmigung (omgevingsvergunning) der Gemeinde, und ein geschütztes Stadt- oder Dorfbild (beschermd stads- of dorpsgezicht) hat eigene Regeln im Plan der Gemeinde. Fragen Sie früh bei der Gemeinde nach, wenn Ihre Veranstaltung dort feste Aufbauten errichtet, gräbt oder den Boden verändert. Denkmäler einer Provinz oder Gemeinde und archäologische Stätten stehen nicht in diesen Daten.
permits-hint-forest-nl = Das Kartengebiet enthält Wald, oder OpenStreetMap kann es nicht sagen. Wald in den Niederlanden hat viele Eigentümer: Staatsbosbeheer, Provinzen, Gemeinden, Naturschutzorganisationen wie Natuurmonumenten und Private. Keine offene Quelle zeigt die Eigentümer, daher können diese Hinweise sie nicht nennen. Fragen Sie früh beim Waldeigentümer und bei der Gemeinde nach, wenn Sie dort eine Veranstaltung planen.
permits-hint-municipalities-nl = Gemeinden im Kartengebiet: { $municipalities }. Die Gemeinde entscheidet über die Nutzung ihres öffentlichen Raums und ihrer Straßen, und eine Veranstaltung braucht in der Regel eine Veranstaltungsgenehmigung (evenementenvergunning) des Bürgermeisters nach der allgemeinen örtlichen Verordnung (algemene plaatselijke verordening, APV) der Gemeinde. Fragen Sie früh bei der Gemeinde nach, wenn Sie dort eine Veranstaltung planen. Diese Hinweise zeigen nicht die Klasse der Straßen.
permits-hint-protected-areas-ch = Im Kartengebiet liegen Schutzgebiete oder Inventarobjekte des Naturschutzes. Die Aufnahme eines Objektes von nationaler Bedeutung in ein Bundesinventar zeigt nach dem Natur- und Heimatschutzgesetz (NHG, SR 451, Art. 6), dass es in besonderem Masse die ungeschmälerte Erhaltung, jedenfalls aber die grösstmögliche Schonung verdient. In eidgenössischen Jagdbanngebieten und in Vogelreservaten ist die Jagd verboten (Jagdgesetz JSG, SR 922.0, Art. 11 Abs. 5); ein Betretungsverbot ist das nicht. Die Kantone sorgen für einen ausreichenden Schutz der wildlebenden Säugetiere und Vögel vor Störung (JSG Art. 7 Abs. 4); in einer Wildruhezone nennen die Daten des Bundes Zone für Zone ein Zutrittsverbot oder die Pflicht, auf den Wegen zu bleiben. Waldreservate können die Kantone ausscheiden (Waldgesetz WaG, SR 921.0, Art. 20 Abs. 4). Fragen Sie früh die kantonale Fachstelle für Naturschutz, wenn Sie dort eine Veranstaltung planen.
permits-hint-forest-ch = Im Kartengebiet liegt Wald. Die Kantone sorgen dafür, dass der Wald der Allgemeinheit zugänglich ist; wo es die Erhaltung des Waldes oder andere öffentliche Interessen, namentlich der Schutz von Pflanzen und wildlebenden Tieren, erfordern, schränken sie die Zugänglichkeit bestimmter Waldgebiete ein und unterstellen die Durchführung von grossen Veranstaltungen im Wald einer Bewilligung (Waldgesetz WaG, SR 921.0, Art. 14). Fragen Sie früh den kantonalen Forstdienst und die Waldeigentümer, wenn Sie dort eine Veranstaltung planen.
permits-hint-monuments-se = Im Kartengebiet liegen Fornlämningar oder andere Kulturdenkmale aus dem Register des schwedischen Reichsamts für Denkmalpflege (Riksantikvarieämbetet). Nach dem Kulturmiljögesetz (Kulturmiljölagen, SFS 1988:950) ist eine Fornlämning gesetzlich geschützt (2 kap. 1 §): Ohne Genehmigung ist es verboten, sie zu verändern oder zu entfernen, auszugraben, zu überdecken oder durch Bebauung, Bepflanzung oder auf andere Weise zu ändern oder zu beschädigen (2 kap. 6 §). Zur Fornlämning gehört die Fläche, die nötig ist, um sie zu erhalten und ihr genug Raum zu geben (fornlämningsområde, 2 kap. 2 §); die Provinzverwaltung (länsstyrelsen) entscheidet über ihre Grenzen und über Genehmigungen (2 kap. 2 § und 12 §). Das Register nennt einen Fund eine mögliche Fornlämning, solange er weiter untersucht werden muss; eine sonstige kulturhistorische Lämning erfüllt die Voraussetzungen des Gesetzes nicht, hat aber kulturhistorischen Wert. Das Register ist nicht qualitätsgesichert: Angaben können fehlen, falsch oder veraltet sein. Fragen Sie die Provinzverwaltung früh, wenn Ihre Veranstaltung gräbt, feste Einbauten aufstellt oder den Boden anders verändert.
permits-section-water-protection = Wasserschutzgebiete ({ $source })
permits-section-forest-functions = Waldfunktionen und Schutzwald ({ $source })
permits-none-water-protection = Laut { $source } liegt im Kartengebiet kein Wasserschutzgebiet.
permits-none-forest-functions = Laut { $source } liegt im Kartengebiet kein Erholungswald, kein Bannwald, kein Naturwald und keine gesperrte Waldfläche.
permits-water-zone = { $zone }
permits-forest-function-kind = { $kind ->
        [recreation] Erholungswald
        [protected] Bannwald oder Schutzwald
        [natural] Naturwald oder Totalreservat
       *[closed] Gesperrte Waldfläche
    }
permits-hint-water-protection = { $inner ->
        [yes] Im Kartengebiet liegt die { $zone } des Wasserschutzgebiets „{ $name }“. In den Schutzzonen I und II sind Veranstaltungen meist ausgeschlossen. Fragen Sie die untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {" "}({ $authority })
        }.
        [no] Im Kartengebiet liegt die { $zone } des Wasserschutzgebiets „{ $name }“. Dort sind Veranstaltungen meist möglich; was die Verordnung erlaubt, sagt die untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {" "}({ $authority })
        }.
       *[unknown] Im Kartengebiet liegt das Wasserschutzgebiet „{ $name }“. Welche Schutzzone es ist, sagen die Daten nicht. In den Zonen I und II sind Veranstaltungen meist ausgeschlossen; fragen Sie die untere Wasserbehörde{ $authority ->
            [none] {""}
           *[other] {" "}({ $authority })
        }.
    }
permits-hint-forest-function = { $kind ->
        [recreation] Im Kartengebiet liegt Erholungswald{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Für Veranstaltungen dort fragen Sie die Forstbehörde.
        [protected] Im Kartengebiet liegt Bannwald oder Schutzwald{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Fragen Sie die Forstbehörde, bevor Sie dort eine Veranstaltung planen.
        [natural] Im Kartengebiet liegt Naturwald oder ein Totalreservat{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Dort ist das Betreten abseits der Wege oft verboten; legen Sie keine Posten hinein, ohne die Forstbehörde zu fragen.
       *[closed] Im Kartengebiet liegt eine Waldfläche, die nicht betreten werden darf{ $names ->
            [none] {""}
           *[other] {" "}({ $names })
        }. Lassen Sie sie aus dem Lauf heraus.
    }
permits-section-roads = Klassifizierte Straßen laut OpenStreetMap
permits-none-roads = Laut OpenStreetMap verläuft keine Autobahn und keine Bundes-, Landes-, Staats- oder Kreisstraße durch das Kartengebiet.
permits-road-line = { $class ->
        [autobahn] Autobahn
        [bundesstrasse] Bundesstraße
        [landesstrasse] Landes- oder Staatsstraße
       *[kreisstrasse] Kreisstraße
    }: { $refs }
permits-hint-road-class = { $class ->
        [autobahn] Durch das Kartengebiet führt die Autobahn { $refs }. Ein Lauf darf sie nur auf Brücken oder durch Unterführungen queren.
        [bundesstrasse] Durch das Kartengebiet führt die Bundesstraße { $refs }. Eine Sperrung oder eine Querung mit Streckenposten ordnet die Straßenverkehrsbehörde an; Straßenbaulastträger ist meist der Bund, vertreten durch die Straßenbauverwaltung des Bundeslandes, in größeren Städten oft die Stadt.
        [landesstrasse] Durch das Kartengebiet führt die Landes- oder Staatsstraße { $refs }. Eine Sperrung oder eine Querung mit Streckenposten ordnet die Straßenverkehrsbehörde an; Straßenbaulastträger ist meist das Bundesland, in größeren Städten oft die Stadt.
       *[kreisstrasse] Durch das Kartengebiet führt die Kreisstraße { $refs }. Eine Sperrung oder eine Querung mit Streckenposten ordnet die Straßenverkehrsbehörde an; Straßenbaulastträger ist meist der Kreis, in größeren Städten oft die Stadt.
    }
permits-hint-state-forest = { $office ->
        [none] Laut den offenen Daten des Bundeslandes sind { $share } des Kartengebiets Staatswald des Eigentümers „{ $owner }“.
       *[other] Laut den offenen Daten des Bundeslandes sind { $share } des Kartengebiets Staatswald des Eigentümers „{ $owner }“. Zuständig: { $office }.
    }


error-project-unknown-sport = Unbekannte Sportart { $sport }. Möglich sind foot und mtbo.
help-arg-sport = Sportart für das neue Projekt
mcp-param-sport = "foot" (Standard) oder "mtbo".

# `freemapper share` (`src/share/`) and its pages (`web-share/`).
cli-share-connect = Auf dem Tablet: { $address }, Code { $code }
cli-share-running = { $path } ist freigegeben. Mit Strg+C beenden, wenn alles vom Tablet zurück ist.
cli-share-no-network = Kein lokales Netzwerk gefunden. Verbinden Sie diesen Rechner mit Ihrem WLAN oder nennen Sie seine Adresse mit --address
cli-share-not-local = { $address } ist keine Adresse eines lokalen Netzwerks. Nennen Sie mit --address eine andere
cli-share-pending = Noch nicht im Projekt: { $folder }. Das nächste `freemapper share` übernimmt es.
cli-share-waiting = Gesichert in { $folder }, aber noch nicht im Projekt: { $reason }
cli-share-did-replace = { $path }: ersetzt; die alte Datei heißt { $path }.bak.
cli-share-did-put-beside = { $path }: als { $stored } gespeichert, damit auf diesem Rechner nichts überschrieben wird.
cli-share-did-put-unreadable-beside = { $path }: lässt sich nicht als Karte lesen; als { $stored } gespeichert.
cli-share-did-nothing = { $path }: schon vorhanden.
cli-share-did-store = { $path }: neu.
cli-share-objects = Objekte: { $added } neu, { $gone } weggefallen.
cli-share-other-project = Diese Dateien gehören zu einem anderen Projekt. Auf dem Rechner muss jenes freigegeben sein
cli-share-update-desktop = Die App ist neuer als freemapper auf dem Rechner. Bitte freemapper aktualisieren
cli-share-update-app = freemapper auf dem Rechner ist neuer als die App. Bitte die App aktualisieren
cli-share-not-accepted = { $name } wird nicht angenommen. Zurück gehen nur Karten, GPS-Tracks und Bilder
cli-share-too-large = Mehr als 1 GiB auf einmal lässt sich nicht zurückschicken
cli-share-too-many-files = Mehr als { $count } Dateien auf einmal lassen sich nicht zurückschicken
cli-share-damaged = Die Dateien kamen beschädigt an, deshalb wurde nichts übernommen. Bitte noch einmal senden ({ $error })
cli-share-code-wrong = Falscher Code.
share-title = freemapper – Tablet
share-heading = Projekt aufs Tablet und zurück
share-qr = QR-Code mit der Adresse für das Tablet
share-scan-heading = Scannen
share-scan = Auf dem Tablet die App freemapper-transfer öffnen, „Code scannen“ antippen und die Kamera auf den Code richten.
share-type-heading = Oder eintippen
share-type = In der App oder ohne sie im Browser des Tablets:
share-address = Adresse
share-code = Code
share-code-locked = Der Code wurde fünfmal falsch eingegeben. QR-Code scannen oder freemapper share neu starten.
share-other-network = Das Tablet muss im selben Netzwerk sein. Findet es nichts, ist vielleicht ein anderes Netzwerk dieses Rechners das richtige: mit --address neu starten.
share-not-encrypted = Die Übertragung ist nicht verschlüsselt. Bitte nur im Heimnetz oder über den eigenen Hotspot nutzen, nicht in einem offenen WLAN.
share-state = Stand
share-not-connected = Es hat sich noch kein Tablet verbunden.
share-connected = Tablet verbunden um { $time } Uhr. Geholte Dateien: { $count }
share-close-map = Ist die ersetzte Karte auf diesem Rechner in OpenOrienteering Mapper offen, dort ohne Speichern schließen und neu öffnen.
share-stopped = freemapper share läuft nicht mehr. Zum Weitermachen neu starten.
share-browser = Das ist der Weg ohne App. Die App freemapper-transfer legt die Dateien selbst an die richtige Stelle.
share-fetch-heading = Holen
share-fetch = Die ZIP-Datei in den Ordner OOMapper des Tablets entpacken. Dort findet OpenOrienteering Mapper die Karte.
share-fetch-button = Projekt holen (ZIP)
share-send-heading = Zurückschicken
share-send = Vorher die Karte in OpenOrienteering Mapper speichern und schließen. Was über den Browser kommt, wird neben den Dateien auf dem Rechner gespeichert und ersetzt sie nie.
share-send-label = Geänderte Dateien
share-send-button = Senden
share-sending = { $name } wird gesendet …
share-send-broken = Die Verbindung zum Rechner ist abgebrochen. Es wurde nichts gespeichert; bitte noch einmal versuchen.
share-code-enter = Den sechsstelligen Code eingeben, der auf dem Rechner steht:
share-code-button = Weiter
help-share = Gibt ein Projekt im lokalen Netzwerk für ein Android-Tablet frei und nimmt die geänderten Dateien zurück. Zeigt einen QR-Code für die App freemapper-transfer; ein Browser auf dem Tablet geht auch
help-share-address = Auf dieser Adresse des lokalen Netzwerks lauschen (Vorgabe: die des Standardnetzwerks)
help-share-dir = Projektordner
help-share-no-browser = Nur die Adresse der Seite ausgeben; den Browser nicht öffnen
