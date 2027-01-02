# freemapper – Handbuch

[English version](en.md) · [Glossar](../glossary.md) · [README](../../README.de.md)

Dieses Handbuch ist für Kartierer und Übungsleiter gedacht, die eine Orientierungslaufkarte erstellen
wollen, ohne sich mit Geodaten oder der Kommandozeile zu beschäftigen. Es gilt für alle 16 Bundesländer
und für die weiteren Länder; was es wo gibt, steht in [Kapitel 13](#13-regionen-und-grenzgebiete). Lesbarer ist es auf
der Website: <https://freemapper.de/de/handbuch/freemapper/>.

## Inhalt

1. [Was freemapper macht](#1-was-freemapper-macht)
2. [Was Sie brauchen](#2-was-sie-brauchen)
3. [Installation](#3-installation)
4. [Weg A: mit einem KI-Assistenten](#4-weg-a-mit-einem-ki-assistenten)
5. [Weg B: ohne Assistent](#5-weg-b-ohne-assistent)
6. [Das Kartengebiet wählen](#6-das-kartengebiet-wählen)
7. [Das Ergebnis](#7-das-ergebnis)
8. [Was die Vorlagen zeigen](#8-was-die-vorlagen-zeigen)
9. [Was im Gelände zu prüfen ist](#9-was-im-gelände-zu-prüfen-ist)
10. [Karte als PDF](#10-karte-als-pdf)
11. [OCAD](#11-ocad)
12. [Hinweise zu Genehmigungen](#12-hinweise-zu-genehmigungen)
13. [Regionen und Grenzgebiete](#13-regionen-und-grenzgebiete)
14. [Später weiterarbeiten](#14-später-weiterarbeiten)
15. [Meldungen und was zu tun ist](#15-meldungen-und-was-zu-tun-ist)
16. [Namensnennung](#16-namensnennung)
17. [Hilfe und Fehler melden](#17-hilfe-und-fehler-melden)

## 1. Was freemapper macht

freemapper holt die amtlichen Geodaten eines Gebiets und baut daraus den **Ausgangsstand** für eine
Schulhofkarte (1:1000), Sprintkarte (1:500 bis 1:8000, üblich 1:3000, 1:4000 und 1:5000) oder Waldkarte (1:5000 bis 1:25 000, üblich
1:7500, 1:10 000 und 1:15 000). Zu den Geodaten gehören Luftbild, Geländemodell,
Gebäude und Flächennutzung aus dem Liegenschaftskataster (ALKIS). Dazu kommen Daten aus
OpenStreetMap (OSM).

- **Auf der Karte** stehen im Standardprofil `balanced` Gebäude, Gewässer, Straßen, Wege, Höhenlinien, Mauern,
  Zäune, Hecken, Bäume, Treppen und Böschungen aus Kataster, Registern und OpenStreetMap.
- **Als Vorlage oder Kandidat** kommt, was Sie selbst beurteilen müssen: Luftbild, Höhenschummerung, Hangneigung,
  lokales Relief, Höhe über Grund (nDOM), Kuppen, Böschungen und Felswände aus dem Geländemodell, Vegetation aus
  Laserdaten, Bänke, Spielgeräte und die meisten Sperrgebiete.
- Gezeichnet und im Gelände geprüft wird weiterhin von Ihnen, in **OpenOrienteering Mapper (OOM)** oder
  **OCAD**.

Auf Wunsch erzeugt freemapper zusätzlich die **druckfertige Karte als PDF**, einen **Prüfausdruck** mit allen Kandidaten und eine **Trainingskarte**, die Sie drucken und laufen, wie sie ist (Kapitel 10).

## 2. Was Sie brauchen

- Einen Rechner mit Windows, macOS oder Linux. Ein GIS oder andere Programme brauchen Sie nicht.
- [OpenOrienteering Mapper](https://www.openorienteering.org/apps/mapper/) (kostenlos) oder OCAD 12
  bzw. neuer.
- Internet für das erste Laden.
- Freien Speicherplatz:
  - Beim ersten Mal lädt freemapper den OSM-Auszug des Bundeslandes, für Brandenburg und Berlin etwa 300 MB,
    für Sachsen etwa 270 MB, für Sachsen-Anhalt etwa 180 MB, für Hamburg etwa 55 MB, für Hessen etwa 350 MB, für Schleswig-Holstein etwa 160 MB (ohne Hamburg), für Mecklenburg-Vorpommern etwa 130 MB, für Niedersachsen etwa 510 MB (mit Bremen), für Rheinland-Pfalz etwa 275 MB, für das Saarland etwa 55 MB, für Bremen etwa 20 MB. In Nordrhein-Westfalen, Baden-Württemberg und Bayern sind es die Auszüge der Regierungsbezirke mit je 80 bis 250 MB, bei einem Gebiet an einer Bezirksgrenze zwei davon; für Thüringen etwa 160 MB. Die Größen anderer Länder stehen in Kapitel 13. Der Auszug wird für
    alle Projekte wiederverwendet.
  - Dazu kommen je Karte meist 10–100 MB. Wo es Laserpunktwolken gibt, sind es etwa 5 bis 600 MB je km² mehr;
    `--content-set vegetation=off` lässt sie weg.
  - Vor jedem Laden prüft freemapper den freien Platz im Zwischenspeicher und im Projektordner. Liegen
    beide auf verschiedenen Laufwerken, prüft es jedes für sich. Auf jedem Laufwerk lässt es 1 GB frei.
    Reicht der Platz nicht für alles, lässt freemapper das Oberflächenmodell (die nDOM-Vorlage) aus und,
    wenn schon ein älterer OSM-Auszug da ist, auch dessen Aktualisierung. Für jeden ausgelassenen Teil
    warnt es. Kartendaten, Geländemodell und Luftbild braucht jede Karte. Passen sie nicht, bricht
    freemapper ab, bevor es etwas lädt.
- Ein Gebiet in **Brandenburg, Berlin, Sachsen, Sachsen-Anhalt, Hamburg, Hessen, Schleswig-Holstein, Mecklenburg-Vorpommern, Nordrhein-Westfalen, Niedersachsen, Rheinland-Pfalz, dem Saarland, Baden-Württemberg, Bremen oder Bayern oder Thüringen**. Thüringen hat seit dem 29. Dezember 2026 wieder Höhendaten vom Landesdienst (ADR 0299; bis dahin gab es nur Kataster und Luftbild, ADR 0226, 0227). Schweden ist nutzbar: Geländemodell, Laserpunktwolken, Luftbild und Gebäude der Lantmäteriet, mit einem kostenlosen Geotorget-Konto ([Schweden](#schweden)). Die Schweiz ist nutzbar: Geländemodell, Oberflächenmodell und Luftbild der swisstopo, ohne Schlüssel ([Schweiz](#schweiz)). Österreich ist nutzbar: Geländemodell und Oberflächenmodell des BEV, ohne Schlüssel, und das Luftbild von basemap.at ([Österreich](#österreich)). Frankreich ist nutzbar: Gelände, Luftbild, Gebäude und Landnutzung vom IGN, ohne Schlüssel ([Frankreich](#frankreich)). Spanien ist nutzbar: Geländemodell (5 m, mit selbst geladenen Dateien 2 m) und Luftbild vom IGN und Gebäude aus den Katastern, ohne Schlüssel ([Spanien](#spanien)). Portugal ist nutzbar: Luftbild und Landbedeckung der DGT ohne Konto, das 2-m-Geländemodell laden Sie nach einer kostenlosen Anmeldung selbst herunter ([Portugal](#portugal)). Die Niederlande sind nutzbar: Gelände- und Oberflächenmodell, Luftbild, Gebäude und Landnutzung von PDOK, ohne Schlüssel ([Niederlande](#niederlande)). Belgien ist nutzbar: Flandern und Brüssel aus eigenen offenen Diensten, Wallonien mit einem Geländemodell, das Sie selbst herunterladen ([Belgien](#belgien)). Dänemark und Finnland sind nutzbar, jeweils mit einem kostenlosen API-Schlüssel ([Dänemark](#dänemark), [Finnland](#finnland)). Estland ist nutzbar: Gelände, Luftbild, Gebäude und Landnutzung des Maa- ja Ruumiamet, ohne Schlüssel ([Estland](#estland)). Die Emilia-Romagna ist nutzbar: Gelände und Luftbild der Region, ohne Schlüssel ([Emilia-Romagna](#emilia-romagna)). Das Trentino ist nutzbar: Gelände, Oberfläche und Luftbild der Provinz, ohne Schlüssel ([Trentino](#trentino)). Südtirol ist nutzbar: Gelände, Oberfläche und Luftbild der Provinz, ohne Schlüssel ([Südtirol](#südtirol)). Norwegen, Großbritannien und Nordirland sind ohne Luftbild nutzbar ([Norwegen](#norwegen), [Großbritannien](#großbritannien), [Nordirland](#nordirland)). Polen ist nutzbar: Die Karte dort kombiniert OpenStreetMap mit dem Kataster EGiB, Orthofoto und Gelände von GUGiK, und das Gebiet muss ganz in Polen liegen. Gebäude und Landnutzung kommen in Polen aus dem Kataster EGiB; wo er nichts liefert (Gemeinden ohne Katasterdienst, Städte mit leeren Nutzungsklassen), füllt BDOT10k auf, wofür das GML-Archiv des Powiats (7 bis 89 MB) in den Cache geladen wird. Eine Waldkarte in Polen übernimmt außerdem die Straßen und Wege aus BDOT10k als Kandidaten, wo OpenStreetMap im Umkreis von 10 m keinen hat; dafür liest freemapper nur zwei Dateien des Archivs (etwa 2 MB). Tschechien ist nutzbar: Die Karte dort kombiniert OpenStreetMap mit Gelände-, Oberflächenmodell und Luftbild des ČÚZK, den Gebäuden aus dem Register RÚIAN und der Landnutzung aus ZABAGED; das Gebiet muss ganz in Tschechien liegen, und der OSM-Auszug des ganzen Landes (etwa 910 MB) wird einmal geladen. Alle Dienste sind offen unter CC BY 4.0 und brauchen keinen Schlüssel. Die Höhenlinien schlängeln sich in dicht bebauten Altstädten, weil das Geländemodell dort ein interpolierter Erdboden ist; die Parzellen des RÚIAN sind seit Dezember 2021 veraltet und werden nicht verwendet. Die Hinweise zu Genehmigungen kommen von AOPK, RÚIAN und NPÚ (ADR 0201).
- Optional einen KI-Assistenten, z. B. Claude. Dann müssen Sie keine Befehle tippen.

## 3. Installation

freemapper ist ein einzelnes Programm ohne Installer.

1. Laden Sie auf der [Release-Seite](https://github.com/HenryJobst/freemapper/releases/latest) das Archiv
   für Ihr System herunter:
   - **Windows:** `freemapper-…-windows-x86_64.zip`
   - **Mac mit Apple-Chip** (M1 und neuer): `freemapper-…-macos-arm64.tar.gz`
   - **Mac mit Intel-Prozessor:** `freemapper-…-macos-x86_64.tar.gz`
   - **Linux:** `freemapper-…-linux-x86_64.tar.gz` (ARM-Rechner: `linux-arm64`)

   Die `.gz`-Dateien und `freemapper-update.json` auf der Seite sind für `freemapper update`; Sie brauchen sie nicht.
2. Entpacken Sie das Archiv mit einem Doppelklick. Legen Sie den Ordner an einen festen Ort,
   z. B. `Dokumente/freemapper`.
3. Beim ersten Start warnt das System, weil das Programm nicht signiert ist:
   - **Windows:** „Der Computer wurde durch Windows geschützt“ → *Weitere Informationen* →
     *Trotzdem ausführen*.
   - **macOS:** „kann nicht geöffnet werden …“ → *Systemeinstellungen › Datenschutz & Sicherheit* →
     *Trotzdem öffnen*.

**Doppelklick unter macOS:** Ein Doppelklick auf `freemapper` im Finder öffnet die Gebietsseite im Browser (wie
`freemapper select`) und legt den Projektordner unter `Dokumente/freemapper/karte-<Datum>` an. Das Terminalfenster
bleibt offen, solange das Programm läuft; das Schließen beendet es. Ein getipptes `freemapper` zeigt weiter die Hilfe.

**Doppelklick unter Windows:** Ein Doppelklick auf `freemapper.exe` öffnet die Gebietsseite im Browser (wie `freemapper select`)
und legt den Projektordner unter `Dokumente\freemapper\karte-<Datum>` an; das Konsolenfenster bleibt offen, solange
das Programm läuft, und das Schließen beendet es. Alles andere, etwa `run`, `permits` oder `update`, geben Sie in der PowerShell
ein: Startmenü › „PowerShell“, mit `cd` in den Ordner mit `freemapper.exe` wechseln (oder im Explorer in der Adresszeile
`powershell` tippen) und dort z. B. `.\freemapper.exe run <Ordner>` aufrufen.

Merken Sie sich den **vollständigen Pfad** zum Programm, z. B. `C:\Users\Anna\Documents\freemapper\freemapper.exe`
oder `/Users/anna/Documents/freemapper/freemapper`. Der Assistent braucht ihn.

Im Ordner liegen außer dem Programm die READMEs, die Lizenz, dieses Handbuch und `AGENTS.md`, eine Anleitung
für KI-Assistenten (Kapitel 4).

### Aktualisieren

`freemapper update` setzt die neueste Version an die Stelle des Programms. Der Pfad bleibt gleich, deshalb
arbeitet ein Assistent, der freemapper über seinen Pfad kennt, ohne Änderung weiter. Die Versionen bis 0.11.0
können sich noch nicht selbst aktualisieren. Laden Sie dafür einmal wie in Schritt 1 das neueste Archiv herunter
und ersetzen Sie das Programm in Ihrem Ordner durch das aus dem Archiv. Danach übernimmt der Befehl das.

```sh
./freemapper update
```

Der Befehl zeigt die neue Version, ihr Erscheinungsdatum, den Link zu den Versionshinweisen und die
Downloadgröße und fragt `Jetzt installieren? [j/N]`. Nur `j` oder `ja` installiert (auch `y` und `yes`). Diese
Schalter ändern, was er tut:

| Aufruf | Was er tut |
|---|---|
| `freemapper update --check` | Prüft nur. Exit-Code 10 heißt, es gibt eine neuere Version, 0 heißt, diese ist aktuell. |
| `freemapper update --yes` | Installiert ohne Rückfrage. Ein Skript oder jeder Aufruf ohne Terminal braucht das, denn dort kann freemapper nicht fragen. |
| `freemapper update --version 0.12.0` | Installiert diese Version, auch eine ältere. Das geht nur mit Versionen, die sich selbst aktualisieren können. |
| `freemapper update --rollback` | Kehrt zu der Version zurück, die die letzte Aktualisierung ersetzt hat. |
| `freemapper update --mode notify` | Legt fest, was die tägliche Prüfung tut: `notify`, `install` oder `off` (siehe unten). |

**Prüfung vor dem Austausch.** Jede Version bringt eine Liste ihrer Programmdateien mit Größe und
SHA-256-Prüfsumme mit, signiert mit dem minisign-Schlüssel des Projekts. Den öffentlichen Teil dieses Schlüssels
hat freemapper eingebaut. Es installiert nur, wenn Signatur und Prüfsummen stimmen; sonst meldet es den Fehler,
und das alte Programm bleibt. Danach startet es das neue Programm einmal mit `--version`. Erst wenn das die
erwartete Version nennt, nimmt das neue Programm den Platz des alten ein.

**Die vorherige Version.** Das ersetzte Programm bleibt neben dem neuen als `freemapper.previous` liegen
(Windows: `freemapper.previous.exe`). `--rollback` tauscht die beiden zurück, ein zweites `--rollback` kehrt zur
neueren zurück.

**Programmordner.** freemapper muss in seinen eigenen Ordner schreiben dürfen. Nach Administratorrechten fragt es
nicht. Ist der Ordner schreibgeschützt, nennt die Meldung ihn; entpacken Sie die neue Version dann von Hand dort
oder verschieben Sie freemapper in einen Ordner, in den Sie schreiben dürfen. Starten Sie freemapper über einen
Link wie `~/.local/bin/freemapper`, ersetzt die Aktualisierung die Datei, auf die der Link zeigt.

**Selbst gebaut.** Ein freemapper, das Sie selbst mit cargo gebaut haben, aktualisiert sich nicht selbst.
`freemapper update` sagt dann nur, dass es mit `git pull` und `cargo build --release --locked` aktualisiert wird,
und die tägliche Prüfung entfällt.

#### Die tägliche Prüfung

Nach `find`, `init`, `select`, `gui`, `fetch`, `run` und `permits`, die ohnehin ins Netz gehen, prüft freemapper höchstens einmal am
Tag, ob es eine neuere Version gibt. `derive` und `export` arbeiten ohne Netz und prüfen nicht. Die Prüfung läuft,
während der Befehl arbeitet. Findet sie eine neuere Version, folgt nach der Ausgabe des Befehls eine Zeile auf der
Fehlerausgabe (stderr):

```text
freemapper 0.12.0 ist verfügbar (Sie haben 0.11.0). Aktualisieren mit: freemapper update
```

Die Zeile kann auch nach einer Fehlermeldung kommen; selbst im Modus `install` installiert freemapper dann nichts.
Die Prüfung hat 3 Sekunden ab dem Start des Befehls, ein sehr schneller Befehl kann also bis zu 3 s länger dauern.
Braucht die Prüfung länger, bricht freemapper sie ab. Eine abgebrochene oder fehlgeschlagene Prüfung zeigt nichts und zählt trotzdem für den
Tag; ein Rechner ohne Internet fragt also einmal am Tag und nicht bei jedem Befehl. Zeit und Ergebnis der letzten
Prüfung stehen in `update-check.json` im Zwischenspeicher.

Keine tägliche Prüfung gibt es mit `--offline`, wenn die Umgebungsvariable `CI` gesetzt ist (wie auf
Build-Servern), im Modus `off` und in einem selbst gebauten freemapper.

#### Aktualisierungsmodus

| Modus | Was geschieht, wenn die tägliche Prüfung eine neuere Version findet |
|---|---|
| `notify` (Standard) | Die Zeile oben. |
| `install` | freemapper installiert sie nach dem Befehl, aber nur, wenn der Befehl gelungen ist; nach einem fehlgeschlagenen Befehl zeigt es stattdessen die Zeile. Die neue Version gilt ab dem nächsten Start. Scheitert die Installation, gibt freemapper eine Zeile mit `Warnung:` aus, und der Befehl behält seinen Exit-Code. |
| `off` | Keine tägliche Prüfung. `freemapper update` funktioniert weiter. |

`freemapper update --mode install` speichert den Modus in der Datei `settings.toml`:

- Windows: `%APPDATA%\freemapper\settings.toml`, z. B. `C:\Users\Anna\AppData\Roaming\freemapper\settings.toml`
- macOS: `~/Library/Application Support/freemapper/settings.toml`
- Linux: `~/.config/freemapper/settings.toml`, oder `$XDG_CONFIG_HOME/freemapper/settings.toml`, wenn diese
  Variable gesetzt ist

Die Datei enthält dann `mode = "install"` unter `[update]`. Die Umgebungsvariable `FREEMAPPER_UPDATE` mit `off`,
`notify` oder `install` hat Vorrang vor der Datei, solange sie gesetzt ist; `--mode` sagt es dann.
`FREEMAPPER_CONFIG_DIR` nennt einen anderen Ordner für die Datei. `--mode` geht auch in einem selbst gebauten
freemapper, denn es schreibt nur die Datei.

Dauerhaft ausschalten lässt sich die Prüfung mit `freemapper update --mode off`, für eine Terminal-Sitzung mit
`FREEMAPPER_UPDATE=off`.

#### Was freemapper sendet

Die Prüfung fragt bei github.com zwei kleine Dateien der neuesten Version ab: das Aktualisierungsmanifest
`freemapper-update.json` und seine Signatur. GitHub leitet die Anfrage an seine Download-Server weiter, und
freemapper folgt nur zu `release-assets.githubusercontent.com` und `objects.githubusercontent.com`. Eine
Installation lädt dann von dort die Programmdatei für Ihr System. Jede Anfrage trägt nur den festen `User-Agent`
`freemapper/<Version> (+https://github.com/HenryJobst/freemapper)`, denselben wie bei den Geodaten. freemapper
sendet keine Kennung, keine Projektdaten und nichts über Sie.

#### Mit einem Assistenten

Auch der MCP-Server prüft einmal am Tag, und er installiert nie von sich aus. Kennt er eine neuere Version, endet
seine nächste Antwort an den Assistenten mit einem Hinweis für Sie. Der Assistent soll Sie dann fragen und erst
nach Ihrer Zustimmung das Werkzeug `install_update` aufrufen. Das Werkzeug `check_update` prüft nur. Ein
laufender MCP-Server behält die alte Version, bis der Assistent ihn neu startet; in Claude Desktop beenden Sie die
App und öffnen sie wieder. `AGENTS.md` gibt dem Assistenten diese Regeln.

#### Im Browser und in der Desktop-Anwendung

`freemapper select` (auch per Doppelklick) und `freemapper gui` prüfen beim Start. Kennt freemapper eine neuere
Version, öffnet sich ein Dialog:

- **Jetzt aktualisieren** installiert die signierte Version wie `freemapper update` und startet dieselbe
  Oberfläche mit demselben Projektordner und denselben Schaltern neu. Im Browser öffnet sich ein neuer Tab, mit
  `--no-browser` steht die neue Adresse im Terminal; den alten Tab können Sie schließen. Speichern Sie vorher:
  Nicht gespeicherte Änderungen gehen verloren. Während eines Kartenlaufs ist der Knopf gesperrt.
- **Später** schließt den Dialog bis zum nächsten Start.

Kann sich das Programm nicht selbst aktualisieren (selbst gebaut, Installation von Hand nötig, Programmordner
nicht beschreibbar), nennt der Dialog den Grund und verlinkt die Versionshinweise. Schlägt die Installation fehl,
zeigt er den Fehler, und die Oberfläche bleibt benutzbar. Mit `--offline`, mit `CI` oder im Modus `off` gibt es
keinen Dialog. Eine Seite, die ein Assistent über MCP geöffnet hat, zeigt nur die Hinweiszeile.

## 4. Weg A: mit einem KI-Assistenten

Der Assistent bedient freemapper für Sie. freemapper ist dafür ein „MCP-Server“, ein Werkzeug, das
KI-Assistenten nutzen können.

### Einmal einrichten

- **Claude Desktop:**
  1. *Einstellungen › Entwickler › Konfiguration bearbeiten* öffnen.
  2. In die Datei `claude_desktop_config.json` eintragen (Pfad anpassen, unter Windows mit doppelten
     Backslashes `\\`):

     ```json
     {
       "mcpServers": {
         "freemapper": { "command": "/Users/anna/Documents/freemapper/freemapper", "args": ["mcp"] }
       }
     }
     ```

  3. Claude Desktop neu starten.
- **Claude Code:** im Terminal `claude mcp add freemapper -- /Pfad/zu/freemapper mcp` eingeben.
- **Andere Assistenten:** Bei jedem MCP-fähigen Assistenten tragen Sie dasselbe ein: das Programm mit
  dem Argument `mcp`.

**Einrichten lassen:** Ein Assistent, der Befehle auf Ihrem Rechner ausführen kann (etwa Claude Code oder
Codex), übernimmt auch die Installation aus Kapitel 3 und die Anmeldung. Sagen Sie ihm:

> Lies AGENTS.md von github.com/HenryJobst/freemapper und richte freemapper ein.

In der Datei steht für den Assistenten, welches Archiv er für Ihr System lädt, wie er es prüft und entpackt und
wie er freemapper anmeldet. Auf dem Mac entfernt er dabei die Sperre für nicht signierte Programme und sagt
Ihnen das. Je nach seinen Einstellungen fragt er vor jedem Befehl um Erlaubnis. Claude Desktop führt keine
Befehle aus; dort richten Sie freemapper wie oben beschrieben ein.

### Eine Karte bestellen

Schreiben Sie dem Assistenten einfach, was Sie brauchen, zum Beispiel:

> Erstelle mit freemapper eine Schulhofkarte für das Evangelische Kreuzgymnasium in Dresden.
> Speichere das Projekt unter Dokumente/OL-Karten/kreuzgymnasium.

> Mach mir eine Sprintkarte für die Altstadt von Strausberg, mit OCAD-Datei und PDF.

Der Assistent geht dann so vor:

1. Er sucht den Ort und zeigt Ihnen die Treffer.
2. Er legt das Projekt an.
3. Er sagt Ihnen, wie viel heruntergeladen wird und ob es auf den Datenträger passt.
4. Er startet das Laden und Berechnen. Das dauert beim ersten Mal einige Minuten, später meist weniger
   als eine Minute.
5. Er zeigt Ihnen Vorschaubilder der Vorlagen.

Passt kein Suchtreffer, zum Beispiel weil das Schulgelände in OSM aus zwei Teilen besteht, bitten Sie
den Assistenten, **die Gebietsauswahl im Browser zu öffnen**. Dort zeichnen Sie das Gebiet selbst
(Kapitel 6).

## 5. Weg B: ohne Assistent

Ganz ohne Kommandozeile geht es nicht, aber zwei Befehle genügen. Öffnen Sie ein Terminal, unter
Windows die PowerShell, im Ordner mit freemapper.

1. Das Gebiet im Browser wählen. Der Projektordner wird dabei angelegt:

   ```sh
   ./freemapper select kreuzgymnasium
   ```

   Unter Windows: `.\freemapper.exe select kreuzgymnasium`. `gui` statt `select` macht dasselbe im
   Programmfenster (Kapitel 6).
2. Alles laden, berechnen und die Karte schreiben:

   ```sh
   ./freemapper run kreuzgymnasium
   ```

   Mit `--ocad` entsteht zusätzlich die OCAD-Datei, mit `--pdf` das PDF der Karte, mit `--pdf-candidates` der Prüfausdruck mit Kandidaten, mit `--training` die Trainingskarte.

Kennen Sie den OSM-Eintrag des Geländes, geht es auch ohne Browser:

```sh
./freemapper init kreuzgymnasium --osm way/23838018 --title "Evangelisches Kreuzgymnasium"
./freemapper run kreuzgymnasium
```

Die Kennung findet `find` über den Namen. Der Befehl listet bis zu fünf Treffer aus OpenStreetMap auf, die mit
Fläche zuerst, und nennt den `init`-Befehl für die erste Fläche:

```sh
./freemapper find "Clara-Zetkin-Schule Strausberg"
```

```text
way/992423119  Clara-Zetkin-Schule (amenity=school): 1, Am Sportpark, Strausberg Vorstadt, Strausberg, Märkisch-Oderland, Brandenburg, 15344, Deutschland
Projekt anlegen mit: freemapper init <ordner> --osm way/992423119
```

Eine Zeile mit „keine Fläche, kann kein Kartengebiet sein“ ist in OSM ein Punkt, zum Beispiel eine Haltestelle
oder Ladesäule, die nach der Schule heißt. Sie taugt nicht als Kartengebiet. Steht der gesuchte Ort nicht in der
Liste, versuchen Sie einen längeren Namen mit dem Ort dazu, oder zeichnen Sie das Gebiet mit `select`. Ist der
Name eindeutig, überspringt `init --place "<Name>"` die Liste und nimmt den ersten Treffer mit Fläche.

Besteht das Gelände in OSM aus mehreren getrennten Flächen (eine Multipolygon-Relation mit mehreren äußeren
Ringen), nennt freemapper die Teile mit ihrer Größe. Mit `--part 1` nehmen Sie die größte, mit `--part 2` die
nächste. Die äußeren Wege einer solchen Relation tragen oft keine Tags. Nominatim kennt sie dann nicht, und
`--osm way/…` findet nichts. Nehmen Sie dann die Relation (`--osm relation/…`) oder speichern Sie den Umriss
als GeoJSON und nutzen Sie `--geojson`.

**Maßstab.** `--scale` nimmt jede ganze Zahl im Bereich der Kartenart: bei Schulhofkarten nur 1000, bei
Sprintkarten 500 bis 8000 (Standard 4000), bei Waldkarten 5000 bis 25000 (Standard 15000). Gebräuchlich sind bei
Sprintkarten 3000, 4000 und 5000, bei Waldkarten 7500, 10000 und 15000; nur diese schlagen die Gebietsseite und die
Desktop-Anwendung vor. Sprint 1:5000 ist gebräuchlich, steht aber nicht in der Norm: freemapper-print warnt beim
Drucken, `init` gibt einen Hinweis aus, und die Symbole bleiben bei 100 %. Jeden anderen Maßstab im Bereich müssen Sie tippen („Anderer Maßstab …“) und nach einem Hinweis
bestätigen; auf der Befehlszeile geht das mit `--accept-unusual-scale`, im MCP-Server mit `accept_unusual_scale`.
Ohne Bestätigung bricht `init` mit dem Hinweis ab. Der Hinweis nennt die gebräuchlichen Maßstäbe und sagt, dass eine
Karte in diesem Maßstab womöglich außerhalb der IOF-Norm liegt: Für Sprint 1:2000 hat die Norm keine Zeile, Wald 1:5000
steht dagegen in ihrer Tabelle. freemapper vergrößert die
Symbole selbst: Faktor Basismaßstab durch Maßstab (Sprint 4000, Wald 15000), mindestens 1,0 und höchstens 4,0. Die
Dateien (`.omap`, OCAD) stimmen also für den gewählten Maßstab, und freemapper-print vergrößert beim Drucken nur den
Unterschied zum Druckmaßstab. Ein Projekt, dessen `freemapper.toml` einen gespeicherten ungebräuchlichen Maßstab nennt,
lädt ohne Rückfrage; liegt der Maßstab außerhalb des Bereichs, warnt freemapper.

**Titel.** `init` schreibt immer einen `title` in die `freemapper.toml`. Ohne `--title` ist es der Ordnername mit
großen Anfangsbuchstaben (`clara-zetkin-schule` wird zu „Clara-Zetkin-Schule“). PDF, freemapper-print und
freemapper-courseplan zeigen so denselben Titel. Ändern Sie ihn bei Bedarf in der Datei.

## 6. Das Kartengebiet wählen

Das Gebiet wählen Sie auf einer Seite im Browser (`freemapper select`), wie hier zuerst beschrieben, oder in der
[Desktop-Anwendung](#die-desktop-anwendung-statt-des-browsers) (`freemapper gui`).

[![Gebietsauswahl im Browser](images/area-selector-thumb.webp)](images/area-selector.jpg)

*Die Gebietsauswahl mit dem Kreuzgymnasium Dresden. Kartendaten © OpenStreetMap-Mitwirkende.*

- **Ort suchen:** Namen eingeben, z. B. „Kreuzgymnasium Dresden“, und einen Treffer mit Fläche wählen.
- **Selbst zeichnen:**
  - *Rechteck:* zwei Ecken anklicken.
  - *Polygon:* Ecken nacheinander anklicken. Zum Schließen die erste Ecke anklicken oder doppelklicken.
  - Esc bricht ab, die Rücktaste nimmt die letzte Ecke zurück.
- **Hintergrund:** Oben rechts wählen Sie OpenStreetMap oder das Luftbild eines Bundeslands. Die
  Liste nennt jedes unterstützte Bundesland mit seiner Behörde, zum Beispiel „Luftbild
  Brandenburg/Berlin (LGB)“ oder „Luftbild Sachsen (GeoSN)“.
- **Abdeckung:** Was freemapper nicht abdeckt, ist auf der Karte leicht abgedunkelt. Orange markiert sind Gebiete mit
  Einschränkungen (ohne Geländemodell oder ohne amtliches Kataster); der Mauszeiger darüber nennt sie. Ab Zoomstufe 12
  ist die Markierung ausgeblendet, und in der Ebenenauswahl oben rechts schalten Sie sie ab. Die Umrisse sind grob:
  Nahe an einer Grenze entscheidet die Prüfung des gezeichneten Gebiets.
- **Rechts** sehen Sie:
  - die Größe mit Puffer;
  - die Datenkacheln, die geladen werden (dünne Linien in der Karte);
  - den geschätzten Download;
  - den freien Speicherplatz und wie viel davon der Download braucht. Was nicht auf den Datenträger
    passt, trägt in der Liste „Was geladen wird“ den Vermerk „passt nicht auf den Datenträger“.
    Darüber stehen die Meldungen aus Kapitel 15 und ob freemapper den Teil auslässt oder abbricht.
- **Kartenart, Maßstab und Titel** einstellen, dann *Speichern*. Danach können Sie die Karte gleich auf
  der Seite erzeugen (nächster Abschnitt) oder mit *Fertig* schließen und `freemapper run` im Terminal
  starten.

Die Seite läuft nur auf Ihrem Rechner. Ein Gebiet darf mit Puffer standardmäßig höchstens 4 km × 4 km groß sein; für ein größeres siehe „Große Gebiete“ in Kapitel 15.

### Papierrahmen

Die Seite kann zeigen, wie viel Gelände ein Blatt im gewählten Maßstab abdeckt. Wählen Sie neben dem Maßstab unter
„Papierrahmen“ ein Format (A6, A5, A4, A3 oder A2) und eine Ausrichtung (Querformat oder Hochformat). Ein Rechteck
dieses Blatts erscheint auf dem Gebiet, oder in der Mitte der Karte, solange es noch kein Gebiet gibt. Ziehen Sie es
mit der Maus. Ändern Sie Maßstab oder Ausrichtung, ändert es sich mit. Der Rahmen ist das ganze Blatt, ohne Ränder:
A4 hoch deckt bei 1:15000 3150 × 4455 m ab, A6 quer bei 1:4000 592 × 420 m.

Ein Rahmen ändert weder das Gebiet noch den Maßstab noch ein Objekt der Karte. Er hilft Ihnen, Gebiet und Maßstab
zu wählen. Lassen Sie
um das, was Sie brauchen, etwas Luft, denn die gedruckte Karte ist etwas kleiner als das Blatt.

- *Rahmen übernehmen* setzt den Rahmen in die Liste darunter, jeden mit einem Knopf *Löschen*. Übernommene Rahmen
  zeichnet die Seite mit dünnerer Linie. Ein neues Projekt speichert sie mit *Speichern*; in einem bestehenden
  Projekt speichert die Seite jede Änderung sofort. Sie stehen in `freemapper.toml` unter `paper_frames`.
- Der nächste `freemapper run` schreibt die übernommenen Rahmen in `templates/paper-frame.omap`: eine
  geschlossene Linie je Rahmen, in einer eigenen Farbe. Jede Linie trägt das Tag `freemapper:name`, zum Beispiel
  „A4 portrait“; OpenOrienteering Mapper zeigt es bei den Tags des Objekts. Eine neu geschriebene Karte nennt
  diese Vorlage nach den Kandidaten-Layern, wie diese ausgeblendet. In OpenOrienteering Mapper blenden Sie
  `paper-frame` in der Liste der Vorlagen ein (Menü *Vorlagen*).
- `freemapper export` schreibt die Datei ebenso. Über einer vorhandenen Karte tut es das nur mit einem
  Ausgabeschalter wie `--pdf`; ohne einen bricht es mit „Die Karte gibt es schon“ ab. Mit `--force` ersetzt es
  die Karte.
- Behält der Lauf eine vorhandene Karte, bearbeitet er sie nicht. Er schreibt die Datei und sagt das in einer
  Zeile. Öffnen Sie die Datei dann selbst mit *Vorlagen › Vorlage öffnen …*, oder ersetzen Sie
  die Karte mit `--force` (die alte bleibt als `.omap.bak` erhalten).
- Löschen Sie alle Rahmen, entfernt der nächste Lauf die Datei. Eine behaltene Karte, die die Vorlage schon nennt,
  zeigt dann in OpenOrienteering Mapper das Zeichen für eine fehlende Vorlage, bis Sie die Vorlage dort entfernen.
- Liegt ein Rahmen für den Koordinatenbereich von OpenOrienteering Mapper zu weit vom Bezugspunkt der Karte
  entfernt, lässt der Lauf ihn in der Vorlage weg und meldet das mit einer Warnung.

Die Seite zeichnet den Rahmen auf ihrer Webkarte, deshalb kann der Rahmen in OOM um ein oder zwei Grad gedreht
dagegen wirken. Der in OOM ist der genaue. Die PDFs, der Prüfausdruck und die Trainingskarte zeigen die Rahmen
nicht. Die OCAD-Ausgabe hat sie noch nicht; mit `--ocad` sagt das eine Warnung. freemapper-print liest die Rahmen
aus dieser Datei und bietet für jeden ein Blatt an, seit Version 0.14.0: `init` und der Befehl `frames` legen die Layouts an.

### Karte im Browser erzeugen

Unter den Einstellungen steht der Block „Karte erzeugen“. Er braucht kein Terminal.

![Die Optionen unter den Einstellungen](images/run-options.webp)

*Die Optionen mit den Voreinstellungen des Beispiels (PDF, nur Zwischenspeicher, Quellenangabe „nur freemapper“), hier für eine Sprintkarte mit der Auswahl [Bewuchs aus dem Luftbild](#bewuchs-aus-dem-luftbild).*

1. **Gebiet wählen** wie oben. Der Knopf „Karte erzeugen“ bleibt aus, solange kein Gebiet gewählt ist, die
   Vorschau noch rechnet, das Gebiet zu groß ist oder außerhalb der unterstützten Bundesländer liegt oder
   der Speicherplatz nicht reicht (ohne „Nur Zwischenspeicher“). Die Zeile über dem Knopf nennt den Grund.
2. **Optionen setzen.** Sie entsprechen den Schaltern von `freemapper run`:

   | Option auf der Seite | Schalter im Terminal |
   |---|---|
   | OCAD-Startprojekt schreiben | `--ocad` |
   | Druckfertige PDF | `--pdf` |
   | Prüfausdruck mit allen Kandidaten | `--pdf-candidates` |
   | Trainingskarte | `--training` |
   | Maßstabsleiste in die PDFs | `--pdf-scale-bar` |
   | Quellenangabe in den PDFs: automatisch, vollständig, nur freemapper | `--pdf-sources auto`, `full`, `credit-only` |
   | Hinweise zu Genehmigungen | `--permits` (Kapitel 12) |
   | Nur Zwischenspeicher, kein Netz | `--offline` |
   | Vorhandene Karte ersetzen | `--force` |

   Maßstabsleiste und Quellenangabe gelten nur, wenn eine PDF entsteht; ohne PDF sind sie ausgegraut.
   „Nur freemapper“ nennt in den PDFs nur freemapper. Die Lizenzen der Daten (ODbL, dl-de/by-2-0) verlangen
   die Quellenangabe, wenn Sie die Karte weitergeben; dann nennen Sie die Quellen selbst. Die Seite zeigt
   diesen Hinweis, sobald Sie die Wahl treffen. Kartenart, Maßstab und Titel stellen Sie weiter oben ein;
   bei einem vorhandenen Projekt sind sie schreibgeschützt (sie stehen in `freemapper.toml`).

   Der Abschnitt „Was auf die Karte kommt“ (eingeklappt) stellt das Inhaltsprofil und die Ausnahmen je Gruppe
   ein, wie `--content` und `--content-set`. Eine Gruppe auf „Wie im Profil“ folgt dem Profil. Wechseln Sie das
   Profil, bleiben Ihre Ausnahmen stehen, und Sie können sie einzeln zurücknehmen. Die Seite speichert die Wahl
   mit dem Gebiet; was die Profile tun, steht in [Abschnitt 8](#8-was-die-vorlagen-zeigen).

   ![Der Abschnitt „Was auf die Karte kommt“, aufgeklappt](images/content-groups.webp)

   *Das Profil und die Gruppen. Die Vegetation aus Laserpunktwolken ist ein Kandidat, solange Sie nichts anderes
   wählen.*
3. **„Karte erzeugen“ drücken.** Haben sich das Gebiet oder die Inhaltseinstellungen seit dem letzten Speichern geändert, speichert die Seite sie
   zuerst. „Vorhandene Karte ersetzen“ erscheint nur, wenn es schon eine Karte gibt, und ist nie vorgewählt.
   Ist sie angehakt, fragt ein Dialog nach; „Abbrechen“ ist dort vorgewählt. Die alte Karte bleibt als
   `.omap.bak` im Projektordner.
4. **Fortschritt:** Die Seite zeigt „Schritt 2 von 4: Vorlagen berechnen“, einen Balken ohne Prozentangabe
   (freemapper kennt die Dauer nicht), die letzten acht Zeilen des Protokolls und die Warnungen, etwa zu einem
   zweiten Bundesland im Gebiet. Die Warnungen bleiben nach dem Lauf stehen. Solange der Lauf geht, sind
   Gebiet, Einstellungen, „Speichern“ und „Fertig“ gesperrt. Laden Sie die Seite neu, zeigt sie den laufenden
   Lauf weiter an.

   ![Fortschritt eines Laufs](images/run-progress.webp)

   *Der Fortschritt mitten im Lauf (für die Abbildung mit einer gestellten Serverantwort).*
5. **Abbrechen:** „Abbrechen“ hält den Lauf an der nächsten Stelle an. Was schon geschrieben oder geladen
   ist, bleibt ganz erhalten (keine halben Dateien); ein neuer Lauf macht dort weiter.
6. **Kartenvorschau:** Unter dem Laufstatus zeigt der Abschnitt „Kartenvorschau“ die Kartenobjekte als Bild. Nach
   einem Lauf und beim Öffnen der Seite für ein Projekt mit Karte ist es die zuletzt erzeugte Karte. Ändern Sie
   unter „Was auf die Karte kommt“ das Profil oder eine Gruppe, zeigt die Seite die Wirkung nach einer kurzen
   Pause, ohne Lauf und ohne Speichern. Das alte Bild verblasst, während das neue berechnet wird (beim ersten
   Mal auf einem großen Gebiet einige Sekunden, danach etwa eine Sekunde). Die Zeile über dem Bild sagt, was es
   zeigt: „Stand der zuletzt erzeugten Karte.“ oder „Mit den Einstellungen auf dieser Seite, noch nicht
   gespeichert.“ „In voller Größe öffnen“ öffnet das Bild in einem neuen Tab. Das Bild zeigt nur die
   Kartenobjekte, keine Kandidaten, kein Luftbild, keine Legende und keinen Text. Haben Sie Gebiet, Kartenart
   oder Maßstab geändert, seit die Karte erzeugt wurde, zeigt die Seite weiter das letzte Bild und sagt, dass
   eine neue Vorschau einen Lauf mit „Vorhandene Karte ersetzen“ braucht: Ein Lauf, der die Karte behält,
   schreibt keine Vorschau. Ein gezeichnetes Gebiet, das noch nicht gespeichert ist, bekommt ebenfalls kein neues
   Bild, und die Zeile sagt das. Während eines Laufs zeigt die Seite das letzte Bild und aktualisiert es, wenn
   der Lauf endet. Ein späteres Laden allein macht das Bild nicht veraltet. Vor dem ersten Lauf gibt es kein Bild
   („Noch keine Karte erzeugt.“). Eine Karte aus einem älteren freemapper hat auch keins; die Seite sagt das, und
   der nächste Lauf mit „Vorhandene Karte ersetzen“ erzeugt eins.
7. **Ergebnis:** Die Seite sagt, ob der Lauf fertig, fehlgeschlagen oder abgebrochen ist, listet die Dateien
   mit Größe und nennt den Projektordner. „Ordner öffnen“ öffnet ihn im Dateimanager; geht das nicht, steht
   der Pfad als Text da. Gab es schon eine Karte und war „Vorhandene Karte ersetzen“ aus, bleibt sie
   unverändert, und die Seite sagt das. Bei einem Fehler steht die Meldung des Programms da; „Nochmal
   erzeugen“ startet einen neuen Lauf.

**Ein Ordner, ein Lauf.** Im Projektordner liegt während eines Laufs die Datei `.freemapper-run.lock`. Ein
zweiter Lauf, vom Terminal, von einem KI-Assistenten oder aus einem zweiten Browserfenster, hört mit der
Meldung „Ein anderer freemapper-Lauf verwendet diesen Ordner (seit …, gestartet von …)“ auf. Warten Sie, bis
der erste fertig ist, oder brechen Sie ihn ab. Nach einem Absturz gilt die Sperre nach 60 Sekunden als
verwaist; der nächste Start wartet dann etwa 5 Sekunden, ob sich der erste Lauf noch meldet. Strg+C, ein
`kill` (SIGTERM) und ein geschlossenes Terminal geben die Sperre sofort frei. Strg+C im Terminal von
`freemapper select` bricht auch einen Lauf der Seite ab: Er hört beim nächsten Schritt auf, spätestens nach
5 Sekunden endet das Programm, und was geladen ist, bleibt im Zwischenspeicher. Läuft ein Lauf eines anderen Projekts, startet der neue nicht, denn die Projekte teilen sich den
Zwischenspeicher.

**Voreinstellungen** setzen Sie beim Start der Seite: `freemapper select mein-schulhof --pdf --ocad` hakt
die beiden Optionen schon an. Es gibt `--ocad`, `--pdf`, `--pdf-candidates`, `--training`, `--pdf-scale-bar`,
`--pdf-sources auto|full|credit-only` und `--offline`; der KI-Assistent kann dieselben Felder an
`open_area_selector` übergeben. „Hinweise zu Genehmigungen“ wählt nur der KI-Assistent vor (`permits`);
`select` hat dafür keinen Schalter. „Vorhandene Karte ersetzen“ hat keine Voreinstellung.

Die Seite spricht alle Sprachen des Programms (Kapitel 15): die gewählte, sonst die des Browsers, sonst Englisch. Sie ruft keine Adresse außerhalb Ihres
Rechners auf, außer den Kartenkacheln im Hintergrund (über den lokalen Server), den Luftbild-Diensten,
wenn Sie sie einschalten, und Gratic, wenn Sie die Karte [dort öffnen](#in-gratic-weiterzeichnen).

**Die Programmversion.** Unten auf der Seite steht die Version, so wie `freemapper --version` sie nennt, neben dem
Link zum Quellcode. Jede Fehlermeldung der Seite nennt sie am Ende in Klammern, etwa `… (freemapper <Version>)`. Wer
einen Fehler meldet, sagt so, mit welcher Version er entstand.

### Die Desktop-Anwendung statt des Browsers

`freemapper gui` tut dasselbe in der Desktop-Anwendung, ohne Browser und ohne lokalen Webserver:

```sh
./freemapper gui kreuzgymnasium
```

[![Die Desktop-Anwendung](images/desktop-app-de-thumb.webp)](images/desktop-app-de.jpg)

*Die Desktop-Anwendung mit der Clara-Zetkin-Schule Strausberg. Kartendaten © OpenStreetMap-Mitwirkende.*

Links ist die Karte, rechts das Feld mit den Einstellungen. Die Desktop-Anwendung spricht die Sprache des Programms (Kapitel 15).

- **Karte:** Mit der Maus verschieben, mit dem Mausrad, den Knöpfen *−* und *+* oder per Doppelklick zoomen (OpenStreetMap bis Stufe 19, Luftbilder bis 20). Hat die Karte den Fokus
  (einmal anklicken), bewegen die Pfeiltasten sie, und `+` und `-` zoomen.
- **Ort suchen:** Namen im rechten Feld eingeben und Enter oder *Suchen* drücken. Einen Treffer mit Fläche anklicken;
  sein Umriss wird das gewählte Gebiet, und die Karte springt dorthin. Ein Treffer, der nur ein Punkt ist, steht in der
  Liste, lässt sich aber nicht wählen.
- **Selbst zeichnen:**
  - *Rechteck:* zwei Ecken anklicken oder mit der Maus eines aufziehen. Mit gehaltener Umschalttaste zeichnet das Ziehen
    mit jedem Werkzeug ein Rechteck.
  - *Polygon:* Ecken nacheinander anklicken. Zum Schließen die erste oder die letzte Ecke anklicken oder auf
    *Polygon schließen* klicken; eine Linie folgt dem Mauszeiger. Esc bricht ab, die Rücktaste nimmt die letzte Ecke
    zurück, außer während man in ein Textfeld schreibt. Ein Polygon mit sich kreuzenden Kanten wird mit einer Meldung
    abgelehnt.
  - Nach dem Zeichnen schaltet sich das Werkzeug ab.
  - *Löschen* nimmt das Gebiet von der Karte, auch das gespeicherte; die Datei bleibt, wie sie ist. Ohne Gebiet startet
    kein Lauf.
- **Rechts:** Das gewählte oder, beim Öffnen eines Projekts, das gespeicherte Gebiet zeigt die Größe mit Puffer, die Datenkacheln (dünne Linien mit Namen auf der Karte) und den
  geschätzten Download, wie auf der Seite. Ein zu großes Gebiet oder eines außerhalb der unterstützten Länder wird mit
  der Meldung aus Kapitel 15 abgelehnt, und *Speichern* bleibt aus. Eine Zeile nennt, woher das Gebiet stammt:
  „Aus OpenStreetMap: …“ mit dem Namen des Treffers oder „Selbst gezeichnet“.
- **Speichern:**
  - In einem Ordner mit `freemapper.toml` ersetzt *Speichern* das Gebiet des Projekts. Das gespeicherte Gebiet ist
    auf der Karte grün umrandet. Liegt das neue Gebiet in einer anderen UTM-Zone oder hat es einen anderen
    Datenanbieter, sagt die Desktop-Anwendung, dass freemapper die Daten beim nächsten Lauf neu lädt. Eine vorhandene Karte
    bleibt, wie sie ist.
  - Bei einem vorhandenen Projekt stehen Kartentyp, Maßstab und Titel gesperrt unter den Einstellungen, wie auf der
    Seite.
  - In einem Ordner ohne Projekt fragt das Feld zuerst nach **Kartentyp, Maßstab und Titel**, wie `init`.
    *Speichern* legt dann das Projekt an; *Karte erzeugen* tut das auch und startet gleich den Lauf.
- **Karte erzeugen:** Die Optionen darunter sind die der Seite (OCAD, PDF, Prüfdruck, Trainingskarte, Maßstabsleiste,
  Quellenzeilen, „nur Zwischenspeicher“, „Hinweise zu Genehmigungen“ und, wenn schon eine Karte da ist, „Vorhandene Karte ersetzen“). *Karte erzeugen*
  zeigt den laufenden Schritt und das Protokoll (wie die Seite ohne Prozentangabe), lässt sich abbrechen und endet mit der Dateiliste und *Ordner öffnen*.
  Ist nichts entstanden, sagt die Liste „Es sind keine Dateien entstanden.“
  Über dem Protokoll steht *Lange Zeilen umbrechen*, anfangs angehakt. Ohne den Haken bleiben die Zeilen ganz;
  ein Schieberegler unter dem Protokoll verschiebt sie dann zur Seite.
  Unter den Optionen stehen die Hilfetexte der Seite. Ist die Trainingskarte angehakt, erscheinen ihre Ansichten
  (ohne Wege und nur Braun nur bei Waldkarten, ohne Nordlinien, eine eigene wie `no:505,506`). Maßstabsleiste und
  Quellenzeilen sind aus, solange weder PDF noch Prüfdruck noch Trainingskarte angehakt ist, und „nur freemapper“ trägt die Warnung zu den Lizenzen.
  Ohne Gebiet, mit einem unbrauchbaren Gebiet oder wenn die Daten nicht auf die Platte passen (außer mit
  „nur Zwischenspeicher“) ist *Karte erzeugen* aus und sagt, warum.

Die Regeln der Seite gelten auch hier: ein Ordner, ein Lauf (siehe oben). Das Speichern wird abgelehnt,
solange ein Lauf geht oder ein anderes Programm den Ordner hält, mit derselben Meldung wie bei einem zweiten Lauf.
Vor einem Lauf prüft die Desktop-Anwendung den freien Platz.
Solange ein Lauf geht, bleibt das Fenster offen: Brechen Sie ihn ab oder warten Sie, bis er fertig ist. Ist die
`freemapper.toml` nicht lesbar, zeigt das Feld den Fehler und liest die Datei neu, sobald sie repariert ist.

- **Einstellungen:** drei Abschnitte des Feldes klappen auf Klick auf.
  - *Papierrahmen:* Wählen Sie Format und Ausrichtung, erscheint auf der Karte ein Rahmen im Maßstab des Projekts,
    auf dem gewählten Gebiet oder in der Mitte der Karte. Ziehen Sie ihn mit der Maus (bei ausgeschaltetem
    Zeichenwerkzeug) und klicken Sie dann auf *Rahmen übernehmen*. Übernommene Rahmen sind dünne violette Umrisse und
    lassen sich in der Liste löschen. In einem Ordner mit Projekt speichert die Desktop-Anwendung das Übernehmen und Löschen sofort, wie die Seite; ein neues Projekt bekommt die Rahmen mit *Speichern*.
  - *Karte:* Höhenlinien-Intervall, Steilheits- und Wandschwelle, mit den Auswahlen und Hinweisen der Seite.
  - *Was auf die Karte kommt:* das Profil und der Ort jeder Gruppe.

  *Speichern* unter den Abschnitten schreibt das gewählte Gebiet und die Einstellungen zusammen
  in die `freemapper.toml`. *Karte erzeugen* speichert vorher selbst, wenn etwas ungespeichert ist.

  Gespeichert wird nicht, solange ein Lauf geht oder ein anderes Programm den Ordner hält. Während eines Laufs sind
  außerdem Zeichenwerkzeuge, Ortssuche und Einstellungen gesperrt; die Karte lässt sich weiter verschieben. Hat ein
  anderes Programm die `freemapper.toml` geändert, seit die Desktop-Anwendung sie gelesen hat, wird nichts
  geschrieben und mit dem Text der Seite abgelehnt. Felder, die Sie nicht angefasst haben, zeigen dann den Stand der
  Datei, Ihre Änderungen bleiben. Ein Lauf startet erst wieder, wenn Sie selbst auf *Speichern* geklickt haben; das
  ersetzt die Datei mit Absicht.
- **Hintergrund:** neben den Werkzeugen die Wahl zwischen OpenStreetMap und den Luftbildern der Länder (die Dienste,
  die auch die Seite anbietet, mit Land und Behörde im Namen). Ein Luftbild wird erst abgefragt, wenn Sie es wählen,
  und sein Quellenhinweis ersetzt den von OpenStreetMap.
- **Abdeckung:** wie auf der Seite, mit dem Häkchen *Abdeckung* neben der Ebenenwahl. Gebiete mit Einschränkungen
  tragen ihren Namen auf der Karte, wenn sie breit genug dafür sind.
- **Vorschau und Downloads:** das Bild der Kartenobjekte, das der letzte Lauf geschrieben hat, mit dem Hinweis, ob es
  noch zum gespeicherten Projekt passt. Ändern Sie die Inhaltseinstellungen, rechnet die Desktop-Anwendung das Bild mit ihnen neu
  (wie die Seite): sie sagt „Wird berechnet …“ und danach, ob das Bild Einstellungen zeigt, die noch nicht gespeichert sind.
  Ist das gewählte Gebiet noch nicht gespeichert, zeigt das Bild weiter die zuletzt erzeugte Karte, und die Zeile
  darüber sagt das.
  Das tut sie nur bei einer Karte mit passender Vorschau und nicht, solange ein Lauf geht. Die Schätzung des gewählten Gebiets listet, was geladen wird, was schon im
  Cache liegt und was nicht auf die Platte passt, mit dem freien Platz je Datenträger. *In voller Größe öffnen* zeigt
  das gespeicherte Bild in dem Programm, das Ihr System für Bilder nutzt.
- **Hinweis auf eine neuere Version:** oben im Feld, wenn eine frühere Prüfung eine gefunden hat, mit einem Link auf
  die Versionshinweise; dazu der Dialog zum Aktualisieren ([Kapitel 3](#aktualisieren)).
- **Fußzeile:** unten im Feld stehen die Programmversion, so wie `freemapper --version` sie nennt, und der Link
  *Quellcode (AGPL-3.0-or-later)*. Wie auf der Seite nennt jede Fehlermeldung der Desktop-Anwendung die Version am Ende in
  Klammern. Die Links sind anklickbar und öffnen die Adresse im Browser Ihres Systems.

**Was auf der Seite bleibt.** Die Desktop-Anwendung hat keine Schalter wie `select --pdf`, die Optionen vorbelegen, und keine
Übergabe an einen KI-Assistenten. Dafür starten Sie `select` auf demselben Ordner.

**Was es sendet.** Wie die Seite ruft die Desktop-Anwendung nur die Kartenkacheln von OpenStreetMap auf, mit demselben
kennzeichnenden `User-Agent` und höchstens zwei Verbindungen gleichzeitig, und bei einer Suche den Suchtext an
Nominatim von OpenStreetMap (höchstens eine Anfrage pro Sekunde). Wählen Sie ein Luftbild, fragt sie den Dienst des
Landes nach den Kacheln des sichtbaren Kartenteils; benutzt werden nur Dienste mit `https`-Adresse. Was ein Lauf lädt, ist dasselbe wie bei `run`. Ein Klick auf einen
Link übergibt die Adresse nur an den Browser Ihres Systems; die Desktop-Anwendung ruft sie nicht selbst auf, und sie öffnet nur
`https`-Adressen.
Sie öffnet keinen lokalen Port. Die Karte selbst sendet sie nur, wenn Sie sie
[in Gratic öffnen](#in-gratic-weiterzeichnen).

**Builds.** Die Desktop-Anwendung gehört zu den üblichen Builds. Ein Build mit `cargo build --no-default-features` lässt sie weg,
und `freemapper gui` sagt dann, wie man sie baut. Startet die Desktop-Anwendung auf Ihrem System nicht, tut `select` im
Browser dasselbe.

**Wo es geprüft ist.** Die Desktop-Anwendung ist bisher nur unter macOS auf Apple Silicon im echten Betrieb ausprobiert. Für
Windows, Linux (auch die statischen musl-Builds) und Intel-Mac fehlen Rückmeldungen. Startet sie dort nicht oder
verhält sie sich anders, melden Sie es im [Issue 453](https://github.com/HenryJobst/freemapper/issues/453); die
Liste dort sagt, was zu prüfen ist.

## 7. Das Ergebnis

Im Projektordner liegen danach unter anderem:

| Datei | Was sie ist |
|---|---|
| `<name>.omap` | die Karte für OpenOrienteering Mapper, georeferenziert, mit Gebäuden, Überdachungen, Gewässern und Randangaben |
| `templates/` | die Vorlagen: Luftbild, Schummerung, Hangneigung, lokales Relief, nDOM und die neun Kandidaten-Layer, in Berlin auch die K5 (Kapitel 13) |
| `templates/paper-frame.omap` | nur wenn Sie auf der Gebietsseite Papierrahmen übernommen haben: die Rahmen als ausgeblendete Vorlage ([Kapitel 6](#papierrahmen)) |
| `ocad/` | mit `--ocad`: die OCAD-Karte und ihre Vorlagen |
| `<name>.pdf` | mit `--pdf`: die druckfertige Karte ohne Kandidaten |
| `<name>-candidates.pdf` | mit `--pdf-candidates`: der Prüfausdruck, die Karte mit allen Kandidaten |
| `<name>-training.omap`, `<name>-training.pdf` | mit `--training`: die Trainingskarte (Kapitel 10), mit `--ocad` auch `ocad/<name>-training.ocd` |
| `<name>-preview.webp` | ein Bild der Kartenobjekte (ohne Kandidaten, ohne Blattrand), zusammen mit der `.omap` geschrieben; die Gebietsseite zeigt es |
| `ATTRIBUTION.txt` | die Namensnennung der Datenquellen |
| `freemapper.toml` | die Einstellungen und der Datenstand des Projekts |
| `permits.md`, `permits.json` | mit `--permits` oder `freemapper permits`: die Hinweise zu Genehmigungen (Kapitel 12) |

Öffnen Sie die `.omap`-Datei in OOM. Die Vorlagen sind schon eingebunden; im Menü *Vorlagen* blenden Sie
sie ein und aus. Die **Kandidaten** liegen darüber, in acht Vorlagenkarten, einer je Objektart. So
können Sie sich eine Art nach der anderen ansehen:

| Layer | Datei | Inhalt | Bild |
|---|---|---|---|
| Grundkarte | `<Name>.omap` | die fertigen Kartenobjekte, ohne Kandidaten | [![map](images/layer-map-thumb.webp)](images/layer-map.webp) |
| Gelände | `templates/candidates-terrain.omap` | Böschungen, Felsen, Kuppen und Senken, Höhenlinien | [![terrain](images/layer-terrain-thumb.webp)](images/layer-terrain.webp) |
| Gewässer | `templates/candidates-water.omap` | Bäche, Gräben, Quellen, Brunnen, Teiche | [![water](images/layer-water-thumb.webp)](images/layer-water.webp) |
| Vegetation | `templates/candidates-vegetation.omap` | offenes Gelände (auch die Grünstreifen der Straßenbefahrung), Vegetationsflächen, Bäume, Hecken | [![vegetation](images/layer-vegetation-thumb.webp)](images/layer-vegetation.webp) |
| Laser-Vegetation | `templates/candidates-laser-vegetation.omap` | die Vegetationsklassen aus den Laserpunktwolken | |
| Luftbild-Bewuchs | `templates/candidates-photo.omap` | die geschätzten Flächen aus dem Luftbild, nur mit [dieser Einstellung](#bewuchs-aus-dem-luftbild) | |
| Wege | `templates/candidates-paths.omap` | Wege, Straßen, befestigte Flächen, Treppen, Durchgänge, Brücken | [![paths](images/layer-paths-thumb.webp)](images/layer-paths.webp) |
| Barrieren | `templates/candidates-barriers.omap` | Mauern, Zäune | [![barriers](images/layer-barriers-thumb.webp)](images/layer-barriers.webp) |
| Zäune am Tor | `templates/candidates-gate-fences.omap` | ganze Zäune und Mauern, deren Tor auf der Karte offen ist; zum Schließen eines Tores (Anwohner, Route) den Layer einschalten und die Stücke ersetzen | |
| Objekte | `templates/candidates-features.omap` | Türme, Denkmäler, Bänke und andere Stadtmöbel, Gebäude, Überdachungen | [![features](images/layer-features-thumb.webp)](images/layer-features.webp) |
| Sperrgebiete | `templates/candidates-out-of-bounds.omap` | Flächen, die nicht betreten werden dürfen | [![out-of-bounds](images/layer-out-of-bounds-thumb.webp)](images/layer-out-of-bounds.webp) |

Die Bilder zeigen die Layer des Beispiels Viktoriapark; ein Klick zeigt sie in voller Größe. Der Layer Gewässer ist dort leer.

Die Layer starten ausgeblendet, die Karte zeigt beim Öffnen also nur ihre sicheren Objekte. In der Liste
der Vorlagen (Menü *Vorlagen*) blenden Sie jeden Layer mit seinem Häkchen ein und aus und stellen seine
Deckkraft ein; sie beginnt bei 70 %. Jeder Layer enthält auch den Umriss des Kartengebiets. Prüfen Sie die
Kandidaten und übernehmen Sie, was stimmt: abzeichnen, oder eine Layer-Datei öffnen und die Objekte
kopieren und einfügen. Alle diese Karten haben dieselbe Georeferenz.

**Was die Grundkarte weglässt.** Auf der Grundkarte wird keine Linie und keine Fläche verschoben; jede liegt
dort, wo ihre Quelle sie hat. Ein Punktsymbol, das näher an einer Mauer oder einem Zaun steht als der
Mindestabstand der Norm, rückt um diesen Abstand ab und trägt das Tag `freemapper:moved`. freemapper bereinigt die Karte leicht, bevor er sie schreibt (ADR 0157):

- Linien eines Symbols und einer Quelle, die Ende an Ende liegen, werden eine Linie. So läuft das Strichmuster
  eines Wegs durch, und er zerfällt nicht in kurze Stücke. Das Tag `freemapper:also` nennt die Stücke, die
  darin aufgegangen sind.
- Eine Linie, die auf einem Symbol liegt, zu dem sie Abstand halten muss, und von ihm verdeckt wird, verlässt
  die Karte. Es weicht die Linie mit dem niedrigeren Rang; von oben sind die Ränge Gebäude, Wasserfläche und
  Uferlinie, Bahn, Straße, Weg, Gewässerlinie und Treppe, Mauer, Zaun und Felswand, Böschung, Höhenlinie. Eine
  Böschung geht also, wo sie auf einem Graben, einem Bach, einem Seeufer, einer Bahn, einer Straße, einem Weg
  oder einer längeren Böschung liegt; ein Graben oder Bach, wo er an einem Weg, einer Straße oder einem Gebäude
  entlangläuft; ein Zaun oder eine Mauer an einem Weg, einer Straße, einem Gebäude, einem Seeufer oder einem
  Bach; eine Felswand auf einem Weg; eine Treppe an einem Gebäude; eine Höhenlinie auf einer Böschung oder
  einer Felswand. Liegt mehr als die Hälfte der Linie auf dem anderen Symbol, geht sie ganz; sonst nur
  dieser Abschnitt, und der Rest bleibt, wenn er die Mindestlänge der Norm erreicht. Eine Linie, die einer
  anderen nur zu nahe kommt, ohne auf ihr zu liegen, bleibt. Punktsymbole wie Bäume bleiben auch, ebenso Linien
  eines Netzes, zwei Wege oder ein Weg auf einer Straße.
- Linien und Flächen unter der Mindestgröße der Norm verlassen die Karte: Treppen mit weniger als drei Stufen,
  die nicht zwei Wege verbinden, kurze Stücke von Wegen, Gräben und Zäunen, kleine Höhenlinienringe, kleine
  Flecken offenen Lands.

Was die Karte verlässt, liegt im Kandidaten-Layer seiner Art, mit dem Grund im Tag `freemapper:generalized`
(`hidden by path`, `below the minimum size`); eine Linie, die den Rest eines Schnitts behält, sagt `cut where
hidden by …`. Karte und Layer zusammen enthalten jedes Objekt. Der Prüfausdruck (`--pdf-candidates`) zeichnet
diese Kandidaten mit. Die Trainingskarte geht von der Karte vor dieser Bereinigung aus und ändert sich durch
sie nicht.

Ein Lauf ohne `--force` behält eine vorhandene Karte, denn sie kann Ihre Arbeit enthalten. Ihre
Kandidaten-Layer werden trotzdem neu geschrieben und enthalten dann auch, was die Bereinigung von der neuen
Karte nimmt, während die behaltene Karte es noch hat: Diese Objekte erscheinen doppelt. Der Lauf sagt das;
`--force` ersetzt die Karte und behält die alte als `.omap.bak`.

Haben Sie seit dem Schreiben der Karte das Gebiet, die Inhaltswahl oder eine andere Einstellung geändert, passen
die behaltene Karte und die neuen Layer nicht mehr zusammen: Objekte, die jetzt auf die Karte gehören, stehen dann
in keiner der beiden Dateien. Der Lauf warnt davor, bis Sie die Karte mit `--force` ersetzen. Neue Daten bei gleichen
Einstellungen erkennt er nicht.

Eine Karte von freemapper 0.23.0 oder älter nennt eine einzige Vorlage, `templates/candidates.omap`. Ein
Lauf ohne `--force` lässt eine solche Karte unverändert: Er füllt diese Datei mit allen Kandidaten,
schreibt die Layer daneben und sagt das. `--force` ersetzt die Karte, die dann die Layer nennt, und löscht
die alte Datei; die alte Karte bleibt als `.omap.bak` erhalten. Eine OCAD-Karte, die `ocad/<name>-candidates.ocd`
unter ihren Hintergrundkarten nennt, wird ebenso behandelt.

Auf der Sprintkarte liegt unter allem die **belaufbare Fläche**: eine Fläche im unteren Braun (dem Ton von
501.5) über das ganze Kartenblatt, im eigenen Kartenteil `base`. Sie füllt alles, was sonst nichts zeigt.
Gebäude, Straßen, Sperrgebiete, Parks, Wald, Wege, Gewässer und Höhenlinien liegen darüber. Eine
Sprintkarte ohne diese Fläche ist unvollständig, denn wo nichts kartiert ist, bliebe sie weiß und sähe aus wie
Wald. Sie können die Fläche in OOM löschen, das ist aber nicht vorgesehen. Das untere Braun liegt im
Graustufendruck nahe an den Wegflächen und am Papierweiß; drucken Sie Sprintkarten deshalb farbig. Die
Schulhofkarte hat keine belaufbare Fläche.

**Wald und Bewuchs aus OSM** (Sprintkarten): Wald (`landuse=forest`, `natural=wood`) zeichnet freemapper als 405
in die Karte, soweit dort keine Landnutzung aus dem Kataster liegt. Kandidaten sind Wiese (401), Heide und
Lichtungen (403), Gebüsch (406, mit `density=dense` 408) und Ackerland (412); die Trainingskarte zeigt sie.
Öffentliche Gärten (`garden:type=public` oder `access=yes`) zählen wie Parks, ebenso öffentliche Friedhöfe (`landuse=cemetery`, `amenity=grave_yard`; ob man sie betreten darf, regelt der Ort, bitte vor Ort prüfen). Außerdem Kandidaten: Außengastronomie (714, volle rosa Fläche; die Trainingskarte schließt sie an eine Hauswand an, die weniger als 0,4 mm entfernt ist), oberirdische Parkplätze (501.10) und Spielplätze (Sand 213, befestigt 501.10, sonst 401). Privates Land bleibt 520. 412 allein ist kein Betretungsverbot, dafür müsste 709 darüber liegen. Was in OSM fehlt,
bleibt belaufbare Fläche, auch wenn das Luftbild dort Grün zeigt. In Ländern ohne Landnutzung aus dem Kataster
fehlen deshalb auch Sperrgebiete, die in OSM nicht als privat getaggt sind; ergänzen Sie sie vor Ort.

**Parks** sind gelb. Grünanlagen, Parks, Siedlungsgrün und Grünland aus dem Kataster werden zu offenem
Gelände (401) in der Karte, Wald und Gehölz zu Wald (405), Heide zu 403. Friedhöfe und anderes
Landwirtschaftsland, Moor und Sumpf sind Kandidaten, ebenso Parks und Rasen aus OSM, soweit dort kein
Kataster-Park liegt.

Punktsymbole wie Bäume, Brunnen oder Poller halten den Abstand ein, den die ISSprOM verlangt. Würden sich
zwei auf dem Papier berühren, behält freemapper das größere. Eine dichte Baumgruppe wird zu einer Fläche:
befestigte Fläche mit verstreuten Bäumen, offenes Gelände mit verstreuten Bäumen oder Wald. Wege und
Pflaster bleiben frei. Was Sie dort prüfen, steht in Kapitel 9.

**Gewässer** zeichnet freemapper auf beiden Kartenarten. Flüsse, Kanäle, Seen, Teiche, Hafenbecken und
Meer aus dem Kataster werden zu unpassierbarem Gewässer: einer blauen Fläche (301.1) mit schwarzer
Uferlinie (301.6). Ein Fluss liegt im Kataster oft in vielen einzelnen Flächen. freemapper löst sie zu einer
Fläche auf, damit keine Linien quer über das Wasser laufen. Wo das Wasser über Kartengebiet und Puffer
hinausreicht, bekommt es an dieser Kante keine Uferlinie; Inseln behalten ihre. Gewässer, die im Mittel
schmaler als 2 m sind, kommen nur in die Kandidaten. Die Höhenlinien enden am Ufer dieses Gewässers, in den
Kandidaten, im Prüfausdruck und auf der Trainingskarte.

Aus OSM kommen weitere Objekte; ob sie auf der Karte stehen oder Kandidaten bleiben, bestimmt das
Inhaltsprofil (Kapitel 8):

- Teiche, Becken, Schwimmbecken im Freien und Brunnenbecken als Fläche (301). Liegt eine solche Fläche mindestens zur
  Hälfte im Gewässer aus dem Kataster, lässt freemapper sie weg, auch einen See mit Inseln.
- Bäche und Abzugsgräben (`drain`) als Linie: 305, wenn sie ganzjährig Wasser führen, sonst 306. Gräben
  (`ditch`) sind immer 306. Verrohrte Abschnitte fehlen.
- Brunnen (311), Quellen (312) und Trinkbrunnen (313) als Punkt. Auf Sprintkarten bleiben Trinkbrunnen in jedem
  Profil Kandidaten: Ob einer auffällig genug ist, zeigt sich erst vor Ort. Die Trainingskarte zeichnet sie.
  Brunnenpunkte, die im Wasser stehen, lässt freemapper weg, denn meist sind es die Fontänen in einem Becken.
- Brücken als befestigte Fläche (501.5), nur auf Sprintkarten. Sie liegen über dem Wasser.

OSM-Flächen, die Multipolygon-Relationen sind, zählen wie Wege: ein See mit Inseln, ein Park mit einer Straße
durch die Mitte oder ein Gebäude mit Innenhof. Die Löcher bleiben im Kartenobjekt leer, der Innenhof liegt also
nicht im Gebäude. Entscheidend sind die Tags der Relation selbst; ihre Wege brauchen keine. Eine früher erstellte
Karte bekommt diese Flächen erst mit `run --force`.

Meer, das nicht im Kataster steht, bleibt weiß. freemapper liest die Küstenlinie aus OSM nicht.

**OSM-Daten auf Sprintkarten.** Neben dem Wasser liefert OSM diese Objekte (das Inhaltsprofil bestimmt, welche davon auf die Karte kommen; Regeln in
`assets/rules/osm-candidates.toml`; bestehende Karten bekommen sie mit `run --force`):

- Durchgänge durch Gebäude und Arkaden (`tunnel=building_passage`, `covered=yes`) als Streifen entlang des
  Weges (522), 3 m breit oder so breit, wie das Tag `width` angibt. Das Gebäude bleibt ganz. Kennen ALKIS
  oder die Berliner Gebäudeteile den Durchgang auch, behält freemapper den aus dem Kataster und nennt den
  OSM-Weg in `freemapper:also` (siehe „Doppel“ unten). Prüfen Sie vor Ort, ob der Durchgang im Rennen
  benutzt werden kann (ISSprOM 2.3 erlaubt zwei Laufebenen).
- Private und gesperrte Wege und Flächen als Flächen, die nicht betreten werden dürfen (520). Ein Fußweg, Pfad,
  eine Fußgängerzone oder Treppe mit `access=private|no` oder `foot=private|no` und eine Zufahrt, ein
  Wirtschaftsweg oder Radweg mit `access=private|no` werden ein Streifen von 2 m (Straßen 3 m) Breite, die
  Wegelinie entfällt. `foot=yes`, `permissive` oder `designated` lässt den Weg, wie er war, ebenso
  `access=destination` oder `customers`. Flächen mit `access=private|no` (Landnutzung, Garten, Platz, Parkplatz,
  Schulgelände) sind 520 in ihrer eigenen Form; ein privates Becken bleibt Wasser. Prüfen Sie die 520 vor Ort
  an Schildern und Zäunen und halten Sie die Eingänge frei (ISSprOM 520). Ein Militärgelände (`landuse=military`)
  und ein Gefängnis (`amenity=prison`) sind ebenfalls Kandidaten, auf Sprintkarten als 709, auf Waldkarten als 520.2
  bzw. 520; Wohn-, Gewerbe- und Industrieflächen ohne `access=private|no` sind es nicht (ADR 0217).
- Wege nach Oberfläche. Verdichteter Kies und Feinkies ist fest („hard gravel“ in ISSprOM 501), ein solcher Weg
  ist daher eine befestigte Linie in der Karte (501.6 bis 501.9 nach `width`: 1,4, 2, 3, 4 m) und kein
  unbefestigter Weg. Liegt dort schon ALKIS- oder Befahrungs-Pflaster (501.5) als Kartenobjekt, zeichnet freemapper den Weg
  nicht doppelt: Der Teil im Pflaster und Stücke unter 1 mm auf dem Papier entfallen. Ein Weg in einem ALKIS-Flurstück `Weg`
  (nur ein Kandidat 501.5) bleibt ganz. Loser Kies, Sand, Erde und Gras bleiben unbefestigt in der Karte: 506
  unter 1,5 m Breite, 505.1 und ab 3 m 505.2. Ein Wirtschaftsweg ohne `surface` folgt `tracktype`: grade1 ist
  befestigt, grade2 fest (501.7, Karte), grade3 bis grade5 unbefestigt (505.2, Kandidat).
- Bahngleise (Sprintkarte, Kartenobjekt). Gleise aus OSM (`railway=rail`, `light_rail`, `narrow_gauge`, auch
  Brücken und Nebengleise) sind Kartenobjekte mit 509.1, einer Linie von mindestens 4 mm Länge auf dem Papier;
  jedes Gleis ist eine eigene Linie. Tunnel, stillgelegte, abgebaute und geplante Gleise und Überleitungen
  zeichnet freemapper nicht. U-Bahn-Gleise ohne Tunnel sind Kandidaten, auf einer Hochbahnbrücke
  (`bridge=yes`) Kartenobjekte. Straßenbahngleise (`railway=tram`) sind Kandidaten 509.2, weil die Norm sie nur
  zeichnet, wenn sie der Orientierung dienen. Ein Wald wird an einem Gleis geschnitten. Das Bahngelände aus ALKIS
  bleibt ein Kandidat 520 (Sperrfläche), die Gleise darin bleiben stehen. Schulhofkarten haben kein Gleis.
- Kontrollstandorte für Bahnleger: Poller, Straßenlaternen, Papierkörbe, Fahrradständer und Bänke als Punkte
  (531, auffälliges künstliches Objekt) unter den Kandidaten, nie in der Karte selbst. In Berlin kommen aus der
  Straßenbefahrung und dem Beleuchtungskataster Poller, Masten, Fahnenmasten, Bänke, Laternen und Werbesäulen
  dazu. Jedes trägt das Tag `freemapper:control` mit seiner Art; alle Objekte des Symbols 531 finden Sie in OOM
  mit „Alle Objekte mit gleichem Symbol auswählen“. Ein Objekt, das ein gleichartiges innerhalb von 25 m hat,
  fehlt, gleich aus welcher Quelle es stammt: Einen Poller in einer Reihe, eine Bank in einem Paar oder eine
  Laterne in einer Folge erkennt man nicht von ihrem Nachbarn. Ein Kontrollstandort weicht außerdem jedem
  anderen Symbol. Prüfen Sie vor der Nutzung vor Ort, ob der
  Standort noch da ist, und schreiben Sie die Definition von 531 in die Legende der Karte, wie ISSprOM es
  verlangt.
- Freileitungen, Rohrleitungen, Türme und Masten (Sprint, nur Kandidaten). Oberirdische Leitungen sind 510, die ab
  110 kV 511 (Doppellinie). Die Norm lässt eine Leitung weg, die an einer Straße oder einem Weg entlangläuft und für
  die Orientierung nichts bringt; freemapper vergleicht das nicht, das tun Sie. Rohrleitungen über der Erde sind 528
  (niedrig) oder 529 (hoch, nicht überquerbar); die Norm verlangt für beide eine Definition in der Legende, und eine
  Rohrleitung ohne `location` in OSM gilt als vergraben und fehlt. Türme, Masten, Schornsteine, Wassertürme,
  Leuchttürme und Strommasten sind Punkte: 524 (hoch) oder 525 (unter 20 m), jeder mit `freemapper:control`
  (`pylon`, `mast`, `tower`, `chimney`, `water_tower`, `lighthouse`); einer gleicher Art innerhalb von 25 m nimmt
  beide heraus. Steht ein Strommast an einer 510-Linie, zeigen ihn schon die Querstriche: löschen Sie einen. Linien
  unter der Mindestlänge der Norm fehlen (3,75 mm bei 510 und 511, 2,2 mm bei 528, 3 mm bei 529).
- Denkmäler und Grenzsteine (`historic=memorial`, `monument`, `wayside_cross`, `boundary_stone`) als Punkte (526)
  unter den Kandidaten. Stolpersteine, Gedenktafeln und Gedenkstücke, die eine Bank, ein Baum oder ein Wandbild
  sind, fehlen, denn 526 gilt für Objekte, die im Gelände auffallen (ISSprOM 526). Kennt auch das Kataster das
  Denkmal, sehen Sie zwei Punkte; behalten Sie einen.
- Durchgänge (522), die kein Läufer erreichen kann, sind verborgen. Ein Durchgang, der nur an Gebäude, Flächen, die
  nicht betreten werden dürfen, oder Wasser grenzt oder zwei umbaute Höfe verbindet, fehlt im Prüfausdruck und in der
  Trainingskarte, bleibt aber mit dem Tag `freemapper:hidden=unreachable` unter den Kandidaten. Schauen Sie ihn an,
  wenn Sie wissen, dass der Hof ein Tor hat. Ein Kandidatenpunkt (Denkmal, Laterne, Papierkorb), der in einem
  Gebäudegrundriss liegt, entfällt.
- Doppel. Geben zwei Quellen dasselbe Objekt, behält freemapper eines: das Register vor ALKIS, ALKIS vor der Berliner
  Straßenbefahrung, diese vor OSM. Bei Flächen misst freemapper, wie viel der schwächeren unter den stärkeren mit
  gleichem Symbol liegt, aufgeweitet um 0,25 mm auf dem Papier (1 m bei 1:4000). Ein Durchgang (522) oder eine
  Überdachung fällt weg, wenn die Hälfte bedeckt ist, ein privater Streifen (520) in einer ALKIS-Fläche, die nicht
  betreten werden darf, ab 80 %, eine OSM-Brücke über einer Berliner Brückenfläche ab der Hälfte. Auch ein OSM-Denkmal
  bis 5 m neben einem Katasterdenkmal, OSM-Bordsteine entlang vermessener und eine OSM-Treppe, die mindestens zur
  Hälfte auf einer Treppe des Katasters oder der Vermessung liegt, fallen weg. Das bleibende Objekt nennt das
  weggelassene in `freemapper:also` (z. B. `osm/way/123`). Ein OSM-Streifen, der viel größer ist als das
  Katasterpolygon, das er bedeckt, bleibt, denn er liefert Ausdehnung.

Unter der Karte stehen die **Randangaben**: Titel, Maßstab, Äquidistanz, Maßstabsleiste und die
Namensnennung. Lassen Sie die Namensnennung auf der gedruckten Karte stehen (Kapitel 16). Die **Nordlinien**
gehören zur Karte und liegen im Kartenteil „default part“. Unterbrechen Sie sie in OOM, wo sie kleine Objekte
verdecken, etwa Steine, Wegenden oder Mauerecken.

Wie das Ergebnis aussieht, zeigen die Beispielprojekte im Repository, eine Sprint- und eine Waldkarte je Bundesland
und Beispiele aus anderen Ländern:
[`examples/`](https://github.com/HenryJobst/freemapper/blob/main/examples/README.de.md). Dort liegen OOM-Karte, OCAD-Ausgangsstand, Trainingskarte und Prüfausdruck; die Vorschaubilder zeigen die Trainingskarte.

**Bahnen legen.** Die `.omap` lässt sich auch in [ControlFreak](https://controlfreak.se/) öffnen, einem kostenlosen
Programm zur Bahnlegung im Browser. Es ist ein Angebot Dritter und gehört nicht zu freemapper; nach eigenen Angaben
bleiben Karte und Bahnen auf Ihrem Gerät. Ausprobiert haben wir es am 2027-01-02 mit den Beispielkarten aus
Südtirol: Karte öffnen, Posten setzen und die Bahnkarte als PDF ausgeben.

### Waldkarten

Eine Waldkarte (`--kind forest`) folgt ISOM 2017-2. Sie ist für kleine Waldstücke gedacht, für die Sie schnell
eine Trainingskarte brauchen. Der Maßstab ist 1:15 000 (Standard) oder jeder andere im Bereich 1:5000 bis 1:25 000 (siehe Maßstab oben).
freemapper zeichnet die Symbole bei 1:10 000 auf 150 %, bei 1:7500 auf 200 %, so wie die Norm vergrößerte Karten
vorsieht, bei 1:5000 auf 300 %; zwischen den Stufen gilt dieselbe Rechnung (höchstens 300 %, weil der Bereich bei
1:5000 endet).

```sh
freemapper init dammheide --osm relation/4513841 --kind forest --scale 10000
freemapper run dammheide --training
```

- **Wege** kommen aus OSM und stehen gleich in der Karte: Hauptstraßen als 502, andere Straßen als 503,
  Wirtschaftswege der Güte 1 und 2 oder ab 3 m Breite als 504, die übrigen Wirtschaftswege, Radwege und breite
  oder befestigte Fußwege als 505, schmale Pfade als 506, undeutliche Pfade (`trail_visibility=bad` oder
  `informal=yes`) als 507 und Treppen als 532. Private Wege bleiben Wege. Gehwege an Straßen, Überwege, Zufahrten
  und Gassen auf Parkplätzen fehlen. In der Karte verschiebt und verbindet freemapper nichts; nur die
  Trainingskarte verbindet Wege und rückt Bäume ab (Kapitel 10). Was in OSM ungenau ist, korrigieren Sie in OOM.
- **Wald** ist das weiße Papier. Wo OSM oder ALKIS Wald angeben, zeichnet freemapper kein offenes Gelände,
  auch wenn ALKIS die Fläche als Park oder Erholungsfläche führt.
- **Grün** gibt es nur, wo OSM es angibt: Gebüsch (`natural=scrub`) wird Kandidat 406, dichtes Gebüsch 408.
  Wiesen und Grasland werden Kandidaten 401, Heide und Lichtungen 403. Aus dem nDOM leitet freemapper kein Grün
  ab. Die Vegetation aus Laserpunktwolken (Gruppe `vegetation`) kommt wie bei Sprintkarten als Kandidat, `--content-set vegetation=off`
  schaltet sie ab; in Berlin wurde ohne Laub beflogen, dort findet sie wenig.
- **Höhenlinien** liegen alle 5 m, in flachem Gelände alle 2,5 m und in steilem alle 10 m. Flach ist ein Gebiet,
  wenn zwischen dem 5. und dem 95. Perzentil seiner Geländehöhen weniger als 15 m liegen. Steil ist es, wenn
  Linien im Abstand von 5 m auf mehr als einem Zehntel der Fläche enger als 0,35 mm auf der Karte lägen (vergrößert
  wie die Symbole) und zu einer braunen Fläche zusammenliefen, wie im Bodetal oder an der Bastei. Die ISOM 2017-2
  kennt nur 5 m und 2,5 m; `derive` nennt die 10 m in einer Zeile, und `--contour-interval 5` behält 5 m. Den Abstand legen Sie selbst fest
  mit `--contour-interval 2.5` bei `init`, `derive` oder `run`, auf der Gebietsseite im Feld „Äquidistanz“ oder
  als `contour_interval_m = 2.5` in der `freemapper.toml`; erlaubt sind 0,25 bis 100 m, `auto` (auf der
  Seite „automatisch“) gibt die Wahl zurück. Bei einer fertigen Karte danach `freemapper run <ordner> --force` (oder `derive` und `export --force`). Der Kartenrand nennt den Abstand („Äquidistanz 2,5 m“, in einer englischen Karte „Contour interval 2.5 m“). Weicht er vom Standard ab, steht er
  nach `derive` auch als `[contours] interval_m` in der `freemapper.toml`; freemapper-print liest ihn dort.
- **Felswände** aus OpenStreetMap werden generalisiert (ADR 0126): Im Felsgebiet stehen sie dort Wand für Wand, an der
  Bastei mehr als 2000. freemapper liest jede Wand am Geländemodell: wie hoch der Fels über seinem Hang steht und
  welche Seite tiefer liegt; dorthin zeigen die Zacken. Eine Linie wird abschnittsweise beurteilt, Stücke einer Wand
  werden verbunden. Ein Abschnitt, der weniger als 3 m über seinem Hang steht, kommt zu den Kandidaten (Layer Gelände). Eine
  geschlossene Wand mit der tiefen Seite außen ist ein Felsturm und wird zur Fläche 206 (auf die Mindestgröße von
  0,3 mm² vergrößert, wo er kleiner ist); mit der tiefen Seite innen ist sie eine Senke und bleibt eine Wand. Die höchsten
  Wände bleiben zuerst; jede hält 0,25 mm Abstand zwischen den Seiten, die einander zugewandt sind (ISOM 2017-2;
  vergrößert wie die Symbole). Wo nur ihre Linie Platz hat, steht sie als Oberkante 201.3 ohne Zacken, zwei Wände
  Rücken an Rücken, die enger stehen, werden eine Felsrippe 206, sonst wird eine Wand gekürzt. Die Wände werden
  geglättet, damit das Zickzack der OSM-Linien verschwindet. Was wegfällt, liegt im Kandidaten-Layer Gelände, mit dem Grund
  im Tag `freemapper:generalized`; der Prüfausdruck zeichnet es, die Trainingskarte lässt es weg. Die Höhenlinien enden unter den
  gezeichneten Wänden und laufen sonst weiter; Kuppen und Senken aus dem Geländemodell auf dem Fels werden
  ausgeblendet. Für die Höhen behält eine Waldkarte in einem Bundesland, dessen Geländemodell in Kacheln kommt, es als
  `data/terrain.tif`. Eine Wand, an der das Orthofoto Fels zeigt, bleibt zuerst (`freemapper:rock-seen`); eine, an der
  es keinen zeigt, verliert nichts, denn die meisten Wände sind senkrecht oder stehen unter Bäumen. Die Trainingskarte
  generalisiert den Fels stärker als die Karte: Wände ab 5 m, keine Oberkanten ohne Zacken, längere Stücke; die
  Kandidaten behalten alle OSM-Wände. Sprintkarten generalisieren ihre Felswände ebenso, mit den Werten der ISSprOM
  2019-2 (Wände ab 1,5 m, mindestens 0,9 mm lang; in der Trainingskarte ab 3 m; ADR 0134).
- Gebäude, Gewässer, Mauern, Zäune, Stromleitungen, Bahnlinien und Sperrgebiete (520) kommen wie bei der
  Sprintkarte. Bänke, Poller, Laternen und anderes Stadtmobiliar fehlen, ebenso Bäume aus Baumkatastern und
  einzelne OSM-Bäume. Nur ein Baum mit
  `denotation=natural_monument` wird Kandidat 417.

Für ein schnelles Training nehmen Sie die Trainingskarte (`--training`, Kapitel 10). Zum Kartieren nehmen Sie die
`.omap` wie bei den anderen Kartenarten.

### MTBO-Karten

Wählen Sie beim Anlegen eines Projekts in der Browser- oder Desktop-App unter **Sportart** MTBO. Den
**Kartentyp** wählen Sie unabhängig davon. Auf der Kommandozeile geht das zum Beispiel mit
`freemapper init karte --geojson gebiet.geojson --kind schoolyard --sport mtbo`. In MCP heißt
das Feld `sport`. Der Kartentyp bestimmt den Maßstabsbereich und die Geländeverarbeitung.
MTBO braucht ein Geländemodell.

Den vorgeschlagenen Maßstab je Kombination setzen Sie über eine Umgebungsvariable
`FREEMAPPER_DEFAULT_SCALE_<SPORT>_<KIND>`. Zum Beispiel setzt
`FREEMAPPER_DEFAULT_SCALE_MTBO_FOREST=10000` den Standard für MTBO-Waldkarten auf 1:10000.
Für Fuß-OL lautet der Sportname `FOOT`. Die Einstellung gilt für neue Projekte in CLI, MCP und
beiden Apps. Ein ausdrücklich gewählter Maßstab hat Vorrang. Unzulässige Vorgaben werden
ignoriert. Beim Schulhof ist 1:1000 fest vorgegeben.

Die Vorschau zeichnet die acht Fahrklassen 815–822 nach ISMTBOM 2022 Revision 4. Die angegebene Breite
oder die OSM-Wegeklasse entscheidet, ob ein Weg breit oder schmal gezeichnet wird. Für die Geschwindigkeit
zählt die langsamste Einstufung aus `mtb:scale`, `tracktype`, `surface` und `smoothness`. Geeignete
befestigte Straßen mit bekanntem Belag erhalten 502. Wege ohne offene Fahrtrichtung
oder mit unzureichenden Daten landen samt Quell-Tags in `templates/candidates-paths.omap`. Beim allgemeinen
Zugang hat `bicycle` Vorrang vor `vehicle` und `access`. Ein Weg, der in mindestens einer Richtung
befahrbar ist, wird mit seiner Fahrklasse gezeichnet: Einbahnregelungen, `:forward`/`:backward` und
Fahrspurlisten sperren nur die andere Richtung, eine Bedingung (`no @ (wet)`) bleibt in den Tags des
Objekts. Ein Einbahnweg trägt die Notiz `mtbo-access=one direction only, along the OSM way` (oder
`against`); sie nennt die Richtung des OSM-Wegs, `freemapper:source_id` den Weg. Ein Weg ohne offene
Richtung, ein nicht lesbarer Wert oder eine Bedingung ohne Regel bleibt zur Prüfung. Der Kartenhintergrund
verwendet die Symbole des gewählten Kartentyps. Der Symbolsatz enthält außerdem 502.1 (unbefestigte Straße),
823 (Wegende), 717 bis 719 (Hindernis, Verbotene Stelle, Gefährliche Stelle, violett), 824 bis 826 (Flächen mit erlaubter Fahrt abseits der Wege) und 827 bis 830 (schmale
Schneisen), die Sie in Mapper selbst setzen; der Kartenbau zeichnet sie nicht. Den Einbahn-Pfeil 841 setzt der
Kartenbau an Einbahnwegen. Die braunen Punktsymbole (109 bis 112, 113.1, 113.6 und 115) tragen eine weiße
Maske von 0,1 mm, die die ISMTBOM unter ihnen auf den Flächen 824 und 826 verlangt; auf Weiß, Gelb und Grün
sieht man sie nicht.

Wege mit einem OSM-Hindernisknoten wie einer Schranke, einer Umlaufsperre oder einem Poller mit
Fahrradzutrittsverbot kommen ebenfalls zu den Wegekandidaten. Dort stehen die Knoten-ID und die
relevanten Tags am Weg.
Laden Sie die Daten mit `fetch` neu, um diese Angaben in einem älteren Projekt zu ergänzen.

Ein Tor, das die Öffentlichkeit passieren darf (`barrier=gate` mit `access=yes` oder `permissive`, nicht gesperrt),
öffnet den Zaun oder die Mauer, in der es steht. Auf der Karte bekommt jeder Zaun und jede Mauer aus OpenStreetMap
oder ALKIS, die höchstens 2 mm auf dem Papier von einem solchen Tor liegt, eine Öffnung von 1,0 mm mittig am Tor
(ISSprOM 2019-2 §3.3). Ein Tor mit Bedingungen bleibt zu. Der ganze Zaun oder die ganze Mauer ohne Öffnung liegt
im Layer „Zäune am Tor“: Wird das Tor bei Bedarf geschlossen, schalten Sie den Layer ein und ersetzen die
Stücke auf der Karte durch den ganzen Zaun. Ein Zaunstück unter 3 mm wird als Mauer dargestellt (ISSprOM 2019-2, 518).

`--training` lässt diese Prüfwege und isolierte gestrichelte Wege unter der Mindestlänge weg. Der Export
meldet zu kurze gestrichelte Abschnitte, die in der Karte erhalten bleiben, sowie zu enge Abstände
im Wegenetz und zwischen Gebäuden. Prüfen Sie Zugang, Fahrgeschwindigkeit, Anschlüsse und
die Erlaubnis zum Fahren abseits von Wegen im Gelände, bevor Sie die Karte zum Training nutzen. Das
[synthetische Beispiel](../../examples/mtbo-preview/README.md) zeigt die Ausgabe, ein Beispiel mit echten Daten sind die
[Rauener Berge](../../examples/mtbo-rauener-berge/).

## 8. Was die Vorlagen zeigen

Die Beispiele zeigen das Kreuzgymnasium Dresden. Luftbild, Gelände- und Oberflächenmodell:
Quelle: GeoSN, dl-de/by-2-0, Daten geändert.

| Vorlage | Bild |
|---|---|
| **Luftbild:** Draufsicht, 20 cm je Bildpunkt. Gut für Wege, Plätze und Bewuchs, aber Bäume verdecken den Boden. | [![Luftbild](images/orthophoto-thumb.webp)](images/orthophoto.jpg) |
| **nDOM (Höhe über Grund):** gelb 0,3–1 m (Mauern, Bänke, Autos), orange 1–2,5 m (Hecken, Zäune, Spielgeräte), hellgrün 2,5–8 m (Büsche, Schuppen), dunkelgrün über 8 m (Bäume, Häuser). Zeigt, was steht, auch unter Bäumen. | [![nDOM über dem Luftbild](images/ndsm-thumb.webp)](images/ndsm.jpg) |
| **Schummerung:** das Gelände wie von Nordwesten beleuchtet. Zeigt Böschungen, Mulden und Wälle. | [![Schummerung](images/hillshade-thumb.webp)](images/hillshade.jpg) |
| **Hangneigung:** je dunkler, desto steiler. Hilft bei Böschungen und Treppen. | [![Hangneigung](images/slope-thumb.webp)](images/slope.jpg) |
| **Lokales Relief:** das Gelände minus sein geglättetes Mittel (über etwa 5 m auf Sprintkarten, 3 m auf Schulhofkarten, 8 m auf Waldkarten). Hell ist höher als die Umgebung, dunkel tiefer; das allgemeine Gefälle ist weg. Zeigt Hügel, Mulden, Böschungen und Gräben, die die Schummerung am Hang verschluckt. | – |

Dazu kommen die **Höhenlinien**, im Standardprofil auf der Karte, mit `safe` im Kandidaten-Layer Gelände: auf Schulhofkarten alle 1 m, auf Sprintkarten
alle 2,5 m, auf Waldkarten alle 5 m, in flachem Gelände alle 2,5 m oder in steilem alle 10 m ([Waldkarten](#waldkarten)), jede fünfte als
Zählkurve. Sie sind aus dem Geländemodell berechnet und geglättet. Für die
Karte sind sie ein Entwurf, kein fertiges Ergebnis. Ein Sprintprojekt, das eine frühere Version mit Höhenlinien alle 2 m
angelegt hat, behält sie; `--contour-interval 2.5` stellt es um, `--contour-interval 2` gibt einer neuen Karte 2 m.

Aus dem Geländemodell kommen weitere Kandidaten, die die Höhenlinien nicht zeigen:

- **Kleine Kuppen** (109) und **längliche Kuppen** (110): ein Hügel, auf Sprintkarten mindestens 1 m hoch
  (auf Schulhofkarten 0,5 m), schmaler als 5 mm auf dem Papier und mindestens 10 m, der sich deutlich aus
  seinem Fuß hebt. Eine längliche Kuppe ist in ihre Längsrichtung gedreht.
- **Kleine Senken** (111): dasselbe als Mulde.
- **Blöcke** (204) und **große Blöcke** (205): Eine Kuppe, die auf einer Felsfläche liegt (OpenStreetMap
  `natural=bare_rock`, Symbol 214), ist ein Felsturm oder ein Block, keine Kuppe des Bodens. Ab 1 m Höhe zeichnet
  freemapper sie als Block (204), ab 2 m als großen Block (205), ohne Drehung. Die Höhe wird bei 6 m abgeschnitten.
  Das Gelände einer Felsenstadt wie Adršpach (520 von 522 Kuppen im Fels, die meisten über 4 m) wird so zu einem
  Feld aus schwarzen Punkten, wie echte Karten es zeigen. Eine Felsfläche, die OpenStreetMap nicht hat, bleibt
  bei braunen Kuppen.
  Stehen drei oder mehr Blöcke so dicht, dass ihre Symbole die Mindestlücke von 0,15 mm unterschreiten (0,55 mm von
  Mitte zu Mitte im Maß der Symbole), werden sie zu einem Blockhaufen (207) in ihrer Mitte zusammengefasst. Das Maß
  wächst mit den Symbolen: Auf einer Waldkarte sind es in jedem Maßstab 8,25 m, auf einer Sprintkarte 2,2 m. Auf
  Sprintkarten passiert das mit dem Geländemodell von heute fast nie: Die Kuppen stehen mindestens 5,4 m auseinander.
- **Felswandflächen** (206): Ein zusammenhängender Fleck, der mindestens 70° steil ist, zeichnet freemapper als
  schwarze Fläche in Grundrissform, wenn er mindestens 0,3 mm² groß und 0,25 mm breit ist (Mindestmaße von 206, im
  Maß der Symbole: auf einer Sprintkarte 4,8 m² und 1 m, auf einer Waldkarte 67,5 m² und 3,75 m, in jedem Maßstab).
  Das ist die Darstellung einer Felsenstadt in Sprintkarten wie der von Adršpach 2009. Eine Wandfläche, die über den
  Rand des Geländemodells hinausreicht, fehlt, eine Lücke in ihrem Inneren (Spalte, ebener Absatz) wird gefüllt.
  Eine Böschung oder Felswand, die an einer Wandfläche entlangläuft, entfällt, denn die Fläche zeigt sie schon. Höhenlinien enden an der Fläche und laufen nicht durch das Schwarz.
  Die Fläche ist ein Kandidat der Ebene „Gelände“. Der Grenzwinkel (die Wandschwelle) ist einstellbar: `--face-slope <Grad>` bei
  `init`, `derive` oder `run`, auf der Gebietsseite im Feld „Wandschwelle“ oder als `face_slope_deg = 75` in der
  `freemapper.toml`; `auto` gibt den Standard von 70° zurück, erlaubt sind 55° bis 85°. Eine Karte, die schon gebaut
  ist, braucht danach `derive` und `export --force`. Auf Adršpach ergibt der Standard 310 Flächen.

  | Wert | Wann | Was passiert |
  |---|---|---|
  | 65° | Felsenstädte mit abgeschrägten Wänden, wenn die Standardflächen zu klein wirken | Mehr und größere Flächen (Adršpach: 8,4 % der Fläche), auch steile Hänge werden schwarz. |
  | `auto` (70°) | Felsenstädte wie Adršpach, Steinbrüche, Felsabbrüche | Standard (Adršpach: 5,2 % der Fläche). |
  | 75° | Nur echte Wände | Weniger Flächen (Adršpach: 2,5 %) mit lückigen Rändern. |
  | über 80° | (nicht sinnvoll) | Kaum noch Flächen. |

  Wo kaum Fels liegt (Mittelgebirge, Parks), ändert die Schwelle wenig: Es gibt dort ohnehin kaum Flächen. Gemessen
  ist das nur auf Adršpach, die Werte für andere Gebiete sind Schätzungen; sehen Sie sich im Zweifel die Kandidaten
  im Layer „Gelände“ an.
- **Erdböschungen** (104) und ab 3 m Höhe **nicht begehbare Felswände** (201): ein schmaler, steiler
  Streifen, der den größten Teil seines Höhenunterschieds auf wenigen Metern abbaut. Ein gleichmäßiger Hang
  zählt nicht. Die Striche zeigen bergab.

An Gebäuden, im Wasser und neben schon gezeichneten Mauern, Zäunen und Böschungen entstehen keine; eine
Böschung entfällt nur, wenn sie überwiegend an einem Gebäude liegt. Kuppen und
Senken entstehen nicht auf Wohn-, Misch-, Gewerbe- und Verkehrsflächen und in Kleingärten, denn dort sind es
meist Schüttgut, Gartenhügel, Höfe oder Rampen; Senken auch nicht näher als 8 m an Gebäuden. Eine Felswand
entlang einer Straße oder eines Gebäudes ist meist eine Stützmauer und wird als nicht passierbare Mauer
(515) angeboten. Eine gebogene oder geknickte Geländestufe wird in Stücke geteilt, die ihr folgen. Das
Geländemodell hat einen Höhenwert je Meter. Mauern, die schmaler als etwa einen Meter sind, übersieht es,
und Straßendämme erscheinen als Böschung. Prüfen Sie jeden Kandidaten im Gelände. Eine Böschung kann sich als
Mauer herausstellen, eine Felswand als Treppe. Alles aus dem Geländemodell gehört zur Gruppe `landforms`
(siehe unten), auch Böschungen, Felswände und Stützmauern: Mit `full` oder `--content-set landforms=map`
kommen sie direkt auf die Karte. `slopes=map` holt nur die Böschungen aus ALKIS und OpenStreetMap und, wo freemapper das Landschaftsmodell liest
(Bayern, Hessen, Mecklenburg-Vorpommern, Rheinland-Pfalz, Sachsen-Anhalt und Schleswig-Holstein), auch dessen Wälle,
Felsen und Höhleneingänge.
Zur Gruppe `slopes` gehört auch der Schutt aus OpenStreetMap (`natural=scree`, Symbol 210 steiniger Boden):
Im Standardprofil kommt er auf die Karte, `slopes=candidates` hält ihn zurück.

**Steilheitsschwelle.** Ab welcher Hangneigung ein Stück Gelände als steil gilt, wenn freemapper nach Böschungen und
Felswänden sucht, ist einstellbar: `--steep-slope <Grad>` bei `init`, `derive` oder `run`, auf der Gebietsseite im Feld
„Steilheitsschwelle“ oder als `steep_slope_deg = 55` in der `freemapper.toml`; `auto` gibt den Standard zurück (etwa
27°). Erlaubt sind 15° bis 80°. Eine Karte, die schon gebaut ist, braucht danach `derive` und `export --force`. Die Schwelle
ändert nur, was aus dem Geländemodell kommt (Böschungen und Felswände der Gruppe `landforms`), nicht die Wände aus
OpenStreetMap. Sie gilt für Böschungen und Felswände zugleich: Eine Böschung ist weniger steil als eine Wand, deshalb
verschwinden bei hoher Schwelle die Böschungen (Nikolsdorfer Wände: 16 Böschungen beim Standard, keine bei 55°).

| Wert | Wann | Was passiert |
|---|---|---|
| `auto` (27°) | Hügelland, Parks, Städte, normale Wälder | Jeder Streifen, der steiler ist, kann eine Böschung oder Felswand sein. |
| 40° bis 50° | Steile Täler und Hänge mit vielen Felsbändern (nicht geprüft) | Weniger Böschungen an gewöhnlichen Steilhängen. |
| 55° bis 60° | Felsenstädte und Schluchten, in denen fast jeder Hang steil ist | Die steilen Stücke trennen sich, und mehr Wände werden einzeln gefunden. |
| 65° bis 70° | Nur die steilsten Wände | Es bleiben wenige, sehr hohe Wände übrig. |

Warum das nötig ist: Wo fast jeder Hang steil ist, hängen die steilen Zellen zu einer einzigen Fläche zusammen, und eine
Fläche, die nicht lang und schmal ist, gilt als Hang, nicht als Wand. Gemessen ist das an einem Gebiet, der
Felsenstadt Adršpach mit dem 2-m-Modell des tschechischen ČÚZK: Beim Standard waren 47 % der Fläche steil und hingen zu 92 %
zusammen; es blieb 1 Felswand-Kandidat mit 30 m Länge. Bei 50° waren es 6 mit 230 m, bei 55° 11 mit 610 m, bei 60° 11
mit 470 m, bei 65° 11 mit 430 m und bei 70° 4 mit 170 m. Das ist wenig für ein Gelände aus hunderten einzelner Türme: Die
Suche findet lange, schmale Wände, keine Türme, die das 2-m-Modell nur als Kuppen zeigt. Die Werte für andere Gebiete sind
Schätzungen; probieren Sie im Zweifel 55° und sehen Sie sich die Kandidaten im Layer „Gelände“ an. Eine Linie, die bergab
läuft statt an den Höhenlinien entlang, ist die Mittellinie einer steilen Fläche und keine Wand; freemapper verwirft
sie bei jeder Schwelle.

### Vegetation aus Laserpunktwolken

In Brandenburg, Berlin, Nordrhein-Westfalen, Rheinland-Pfalz, im Saarland, in Bayern, in Frankreich, Schweden, der
Schweiz, den Niederlanden, Finnland und, mit `FREEMAPPER_BE_LIDAR=1`, in Flandern kann freemapper die Vegetation aus
den klassifizierten Laserpunktwolken der Vermessungsämter ableiten:
offenes Gelände (401), gut belaufbaren Wald (405), die Grünabstufungen 406, 408 und 410 sowie Unterwuchs (407,
409). Gemessen wird, wie viele Laserpunkte in jeder 3-m-Zelle in Bodennähe ankommen und wie viele in den
Höhen hängen bleiben, die einen Läufer bremsen. Das zeigt mehr als das nDOM, das nur die Kronen sieht. Die
Grünabstufungen folgen der Schicht, durch die man läuft: Von allen Punkten unter 3 m zählt der Anteil zwischen
0,8 und 3 m. Ab 20 % ist eine Zelle 406, ab 35 % 408, ab 50 % 410 (ADR 0138). Die Kronen darüber zählen nicht. Die Umrisse
entstehen auf einem dreimal feineren, leicht weichgezeichneten Raster, damit sie dem Rand der Vegetation folgen
statt den 3-m-Stufen der Zellen (ADR 0136).

Die Gruppe `vegetation` geht in jedem Profil in die Kandidaten (ADR 0237). Die Punktwolken sind groß: Je
Quadratkilometer-Kachel lädt freemapper etwa 160 MB in Brandenburg, etwa 240 MB in Berlin (als LAZ im
Zwischenspeicher etwa 100 MB), meist 50 bis 165 MB in Nordrhein-Westfalen, meist 110 bis 500 MB in
Rheinland-Pfalz, etwa 40 MB im Saarland und meist 100 bis 600 MB in Bayern; ein Park braucht meist zwei bis vier
Kacheln. `fetch` lädt sie in den
gemeinsamen Zwischenspeicher; `--content-set vegetation=off` (oder die Gebietsseite) verhindert das. `derive`
schreibt daraus `data/vegetation.geojson`, und der Export legt die Flächen in einen eigenen Kandidaten-Layer, `laser-vegetation`. An Gebäuden,
im Wasser und auf gepflasterten Flächen gibt es keine; auch Dächer, die das ALKIS nicht mehr kennt, erkennt
freemapper an ihren Laserechos. Wo die Karte schon einen Park oder Wald aus dem ALKIS hat, zeigt der Kandidat
nur den Teil mit anderer Klasse.

Geprüft ist das an Sanssouci, am Kölner Volksgarten, am Mainzer Stadtpark, am Berliner Viktoriapark und an der
Altstadt von Saarlouis. Schilf und
Gebüsch am Ufer erscheinen als 410. Alle Befliegungen, die die sechs Bundesländer veröffentlichen, waren ohne
Laub, zwischen Dezember und März, und auf solche Flüge sind die Grünabstufungen eingestellt. Am Schmausenbuck im
Nürnberger Reichswald (geflogen am 20.12.2021) sind sie an der Kronenhöhe aus den Sommer-Luftbildern gemessen:
71 % der Dickichte erscheinen grün und 7 % des Hochwalds. Stangenholz mit Kronen in 3 bis 8 m Höhe und freiem
Stammraum bleibt gut belaufbarer Wald (405). Das LVGL hat die Saarländer Punktwolke auf einen Punkt je 0,5 m
ausgedünnt; die Kronen erkennt freemapper dort trotzdem, die Grünabstufungen erscheinen aber in verstreuten
Flecken. Ändert das Geoportal Berlin ein Archiv, lädt freemapper dessen Kacheln neu. Das Datum an den bayerischen Kandidaten ist der
Flugtag, den freemapper aus den Laserpunkten liest (am Schmausenbuck der 20.12.2021). Ältere Befliegungen nennen
ihn nicht; dort steht der Tag, an dem die Datei erzeugt wurde. Liegen Kacheln mit verschiedenem Datum unter einer
Karte, tragen die Kandidaten in jedem Bundesland das älteste. Die
Punktwolke kann einige Jahre älter sein als das Luftbild. Prüfen Sie die Flächen am Luftbild und im Gelände. Ist
der Platz knapp, entfallen die Punktwolken als Erstes. Die anderen Bundesländer haben noch keine
Punktwolken-Quelle. Sachsen hat seine Punktwolken im November 2026 aus dem Downloadbereich genommen.

#### Grünschwellen einstellen und Ergebnisse melden

Die Schwellen sind an Befliegungen ohne Laub aus Deutschland abgestimmt und nicht überall im Gelände geprüft
(ADR 0240). Sie lassen sich je Projekt ändern:

| Stelle im Wert | Klasse | Maß | Voreinstellung |
|---|---|---|---|
| 1., 2., 3. | 406, 408, 410 | Anteil der Echos zwischen 0,8 und 3 m an allen unter 3 m | 20, 35, 50 % |
| 4., 5. (wahlweise) | 407, 409 | Anteil der Echos zwischen 0,2 und 0,8 m an diesen und den Bodenechos | 35, 56 % |

Niedrigere Werte ergeben mehr Grün, höhere weniger. Die ersten drei Werte müssen aufsteigen, die letzten beiden
auch; erlaubt sind 1 bis 100, Dezimalstellen mit Punkt. Der Schalter heißt `--green-thresholds` und gilt bei `init`,
`derive` und `run`; er wird als `green_thresholds_pct` in der `freemapper.toml` gespeichert. `auto` gibt die
Voreinstellung zurück. Über MCP heißt der Parameter `green_thresholds`. Auf der Gebietsseite und im Programmfenster
gibt es dafür noch kein Feld.

Zum Probieren genügt ein Download. Danach rechnen Sie nur neu:

```sh
freemapper run <Ordner> --pdf-candidates
freemapper derive <Ordner> --green-thresholds 15,28,45
freemapper export <Ordner> --force --pdf-candidates
```

`--force` ersetzt die Karte (die alte bleibt als `.bak`). Probieren Sie deshalb in einem eigenen Projektordner, nicht
in einem, in dem Sie schon kartiert haben.

Rückmeldungen sind willkommen, am besten als [Issue auf GitHub](https://github.com/HenryJobst/freemapper/issues):
Gebiet (Bundesland oder Land, Koordinaten), Datum der Befliegung, soweit bekannt, die benutzten Werte, was im
Gelände tatsächlich steht (Waldart, Dickicht, Unterwuchs, Jahreszeit der Begehung) und ein Bildschirmfoto von Karte
und Orthofoto an derselben Stelle.

### Bewuchs aus dem Luftbild

Wo weder Kataster noch OpenStreetMap noch Höhendaten den Bewuchs zeigen, kann freemapper ihn aus dem Luftbild
schätzen lassen. Ein Modell des französischen Vermessungsamts IGN bewertet jedes Pixel des Luftbilds; daraus werden
Flächen:

| Das Modell sieht | Symbol |
|---|---|
| Nadelwald, Laubwald, Gebüsch | 405 |
| Wiese, Acker, gepflügtes Land | 401 |
| Weinberg | 414 |

Die Einstellung gilt je Projekt, nur für Sprintkarten, und ist zunächst aus:

```sh
freemapper run <Ordner> --photo-vegetation candidates
```

| Wert | Wirkung |
|---|---|
| `off` (Standard) | Kein Modell, kein zusätzlicher Download. |
| `candidates` | Die Flächen liegen in einem eigenen Kandidaten-Layer, `templates/candidates-photo.omap`, mit `--ocad` auch in `ocad/<Name>-candidates-photo.ocd`. Der Prüfausdruck zeigt sie mit. |
| `training` | Wie `candidates`, und die Flächen kommen zusätzlich in die Trainingskarte. |

Auf die Grundkarte kommen sie nie. Der Schalter gilt bei `init`, `derive` und `run` und wird als `photo_vegetation`
in der `freemapper.toml` gespeichert. Über MCP heißt der Parameter ebenso. Auf der Gebietsseite und im
Programmfenster finden Sie ihn unter „Karte“ als „Bewuchs aus dem Luftbild“; bei Schulhof- und Waldkarten ist er
gesperrt.

**Bestehendes Projekt.** Nach dem Einschalten braucht es `run` (oder `fetch`, bevor Sie weiterrechnen):
freemapper muss das Modell laden und aus OpenStreetMap die Wohngebiete holen. Nur `derive` und `export` genügen
nicht, der Lauf sagt das in einer Warnung. Eine vorhandene Karte bleibt wie immer erhalten. Sie nennt den neuen
Layer nicht; öffnen Sie ihn in OOM über *Vorlagen > Vorlage öffnen…* oder schreiben Sie die Karte mit `--force` neu.
Auch eine vorhandene Trainingskarte bleibt: Für `training` löschen Sie `<Name>-training.omap` (mit `--ocad` auch
`ocad/<Name>-training.ocd`) und rufen `run --training` ohne `--force` auf. Schalten Sie die Einstellung aus,
entfernt der nächste Export den Layer.
Eine vorhandene Karte, die ihn schon nennt, führt ihn weiter in der Liste der Vorlagen, obwohl die Datei fehlt.

**Nur Lücken.** Das Modell füllt nur, was sonst belaufbare Fläche wäre:

- Wo die Karte oder ein anderer Kandidaten-Layer schon eine Fläche hat (Gebäude, Kataster, OpenStreetMap,
  Punktwolken), bleibt diese.
- In Wohngebieten aus OpenStreetMap (`landuse=residential`) entsteht nichts, damit keine Privatgärten gefärbt
  werden. Ist im Kartengebiet in OpenStreetMap kein Wohngebiet eingetragen, sagt das eine Warnung; prüfen Sie die
  Flächen dann auf Privatgrund.
- Wo das nDOM Bäume zeigt, entsteht kein offenes Land.
- Flächen unter 100 m² fallen weg. Ein Pixel zählt erst ab einer Sicherheit von 0,6.

Findet das Modell nichts, entsteht kein Layer. Die Objekte tragen `freemapper:source=photo-model`.

**Was Sie dafür brauchen.** Ein Luftbild des Gebiets: Ohne Luftbild (etwa in Norwegen, Großbritannien und
Nordirland) sagt das eine Warnung, und die Karte entsteht ohne die Flächen. Beim ersten Mal lädt freemapper das
Modell, 98 MB, in den gemeinsamen Zwischenspeicher. Gerechnet wird auf Ihrem Rechner; das Luftbild wird dafür
nirgendwohin geschickt. Ein Probelauf für Brisighella (Italien, Ausschnitt von etwa 840 × 680 m) dauerte 92
Sekunden und brauchte in der Spitze etwa 1,4 GB Arbeitsspeicher. Größere Gebiete brauchen mehr. Das Modell rechnet
auf einem Apple M1 etwa 75 Sekunden je km², beim größten Gebiet (4 km × 4 km) etwa 20 Minuten, und jedes `derive`
(auch in `run`) lässt es erneut rechnen. Ein Aufruf durch ein Skript oder einen Assistenten braucht ein langes
Zeitlimit oder muss im Hintergrund laufen.

**Ergebnis eines Probelaufs.** In Brisighella (Frühjahrsbild) entstanden 61 Waldflächen und 71 Flächen offenes Land. Bewaldete
Hänge und Felder passten gut. Die Grenzen:

- Weinberge und Olivenhaine kamen als offenes Land heraus. Keine Fläche wurde 414.
- Wo OpenStreetMap kein Wohngebiet eingetragen hat, wurden Privatgärten als offenes Land gefärbt.
- Höhen sieht das Modell nicht. Gebüsch und Dickicht kommen wie Wald als 405, ohne Angabe zur Belaufbarkeit.
- Kahle Bäume auf Luftbildern ohne Laub werden unterschätzt.
- Das Modell wurde mit französischen Luftbildern trainiert. Luftbilder gröber als 0,2 m werden hochgerechnet; was
  das ausmacht, ist nicht gemessen.

Die Flächen sind Schätzungen. Prüfen Sie jede am Luftbild und im Gelände, und entfernen Sie privates Gelände, bevor
Sie eine Karte weitergeben oder darauf laufen lassen.

### Was direkt auf die Karte kommt

Nicht alles, was freemapper findet, ist gleich verlässlich. Was amtlich vermessen ist (ALKIS, die Berliner
Register), kommt direkt auf die Karte. Was aus OpenStreetMap, der Straßenbefahrung oder dem Gelände geschätzt
ist, bleibt Kandidat und steht nur in der Vorlage. Wie das verteilt wird, stellen Sie vor der Erzeugung ein:

| Profil | Wirkung |
|---|---|
| `safe` (sicher) | Jedes Objekt bleibt, wo die Erzeugung es hinlegt: Gebäude, ALKIS-Flächen (Verkehr, Gewässer, Parks) und OSM-Wege mit bekannter Oberfläche kommen auf die Karte. Mauern, Zäune, Bäume, OSM-Teiche, Wege ohne bekannte Oberfläche und alles andere Unsichere bleiben Kandidat. |
| `balanced` (ausgewogen, Standard) | Die Objekte des Katasters, der Register und der Straßenbefahrung kommen auf die Karte: Straßen und Plätze mit Bordsteinen und Grünstreifen. Mauern, Zäune, Hecken, Wasser, Bäume, Baumgruppen, Treppen, Wege, Gleise, Böschungen, Durchgänge sowie Denkmäler, Türme und oberirdische Rohrleitungen kommen auch aus OpenStreetMap auf die Karte, denn dort ist es oft die einzige Quelle. Auch die Höhenlinien kommen auf die Karte. Die Sperrgebiete entlang von Bahngleisen kommen auf die Karte (und die Punkte darin entfallen); andere Sperrgebiete, die auf einer Schätzung beruhen, Ausstattung und Laternen, OSM-Parkflächen sowie die Kuppen, Senken, Böschungen und Felswände aus dem Geländemodell bleiben Kandidat. Für Rohrleitungen (528, 529) verlangt die Norm eine Erklärung des Symbols in der Legende; sie zu schreiben ist Sache des Kartierers. |
| `full` (voll) | Alles kommt auf die Karte, wie im Prüfausdruck. |

Einzelne Gruppen lassen sich abweichend einstellen: `walls`, `fences`, `hedges`, `slopes`, `stairs`, `trees`,
`water-features`, `monuments`, `furniture`, `passages`, `contours`, `landforms`, `vegetation`, `out-of-bounds`,
`paths`, `streets`, je nach `map` (Karte), `candidates` (Kandidat) oder `off` (weglassen). `vegetation` geht
ohne eigene Wahl in jedem Profil in die Kandidaten (siehe oben).

```sh
freemapper run <Ordner> --content balanced --content-set fences=candidates --content-set contours=map
```

Die Wahl steht danach im Projekt, in `freemapper.toml`:

```toml
[content]
profile = "balanced"
fences = "candidates"
contours = "map"
```

`init`, `export` und `run` nehmen `--content` und `--content-set`; ein Assistent über MCP setzt `content` und
`content_set` bei `create_project` und `start_pipeline`. Ein neues `--content` ersetzt frühere Ausnahmen,
`--content-set` allein ergänzt sie. Das Ergebnis sehen Sie nach `export --force`.

## 9. Was im Gelände zu prüfen ist

freemapper spart das Zeichnen der Grundlage, nicht den Gang ins Gelände. Prüfen Sie vor allem:

- **Gebäude:**
  - Stimmen Umriss und Durchgänge?
  - Fehlen Neubauten, gibt es abgerissene Gebäude noch?
  - Der Datenstand steht bei jedem Gebäude in den Objekt-Tags.
- **Befestigte Flächen** (Sprint): In Sachsen enthalten Straßenflächen auch Grün- und Baumstreifen am Rand.
  In Berlin schneidet freemapper die vermessenen Grünstreifen aus (Kapitel 13); Baumscheiben und Grün, das
  die Straßenbefahrung nicht kennt, bleiben darin. In beiden Bundesländern sind Plätze nur Kandidaten.
- **Überdachungen und Durchfahrten:** In jedem Bundesland außer Sachsen, Sachsen-Anhalt und Baden-Württemberg sind
  Überdachungen und Carports aus ALKIS Kartenobjekte (522), im Standardprofil auch Durchfahrten und Arkaden (Kapitel 13). Gibt es die
  Überdachungen noch? Ist eine Durchfahrt offen, oder hat sie ein Tor?
- **Zäune, Mauern, Hecken:** Sie stammen aus OSM und dem nDOM, in Berlin auch aus ALKIS und der
  Straßenbefahrung, in Brandenburg, Bremen, Hessen, Mecklenburg-Vorpommern, Niedersachsen und Nordrhein-Westfalen
  auch aus dem vollständigen ALKIS. Sind sie passierbar? Gibt es Tore?
- **Sperrgebiete:** Privatgrundstücke, Kleingärten, Bahngelände, auf Schulhofkarten alles außerhalb des
  Schulgeländes.
- **Berlin** (Kapitel 13):
  - Überdachungen und Carports aus ALKIS sind Kartenobjekte (522). Gibt es sie noch? Wo eine Überdachung an
    ein Gebäude stößt, schneidet freemapper sie an der Wand ab. Dabei können schmale Reste bleiben.
  - Durchfahrten und Arkaden stehen im Standardprofil auf der Karte, mit `safe` nur in den Kandidaten. Ist der Durchgang offen, oder hat er ein Tor?
  - Treppen: Die Laufrichtung kommt aus dem Geländemodell. Steigt eine Treppe darin um weniger als 0,3 m,
    rät freemapper. Liegt sie an einem Gebäude oder Denkmal, führt sie darauf zu, sonst läuft sie über ihre
    kurze Seite. Solche Treppen tragen den Tag `freemapper:direction=guessed`. Prüfen Sie sie zuerst. Kurze
    Treppen unter etwa 2 m Länge wirken im Geländemodell mit 1 m Auflösung oft flach.
  - Breite Treppen wie Tribünen zeichnet freemapper als mehrere parallele Linien 532.9 im Abstand einer
    Symbolbreite plus 0,15 mm (Mindestabstand der Norm), mit dem Tag `freemapper:size=wide`. Behalten Sie einige oder zeichnen Sie eine Fläche.
  - Mauern: Hat ALKIS für eine Mauer die Kanten und die Mittellinie, stehen in den Kandidaten zwei oder drei
    parallele Linien 515. Übernehmen Sie eine und löschen Sie die anderen. ALKIS kennt keine Höhe. Ob eine
    Mauer passierbar ist, entscheiden Sie im Gelände.
  - Bäume: Art und Krone stehen im Tag `freemapper:baum`, z. B. `Tilia cordata, Krone 12 m`. Das
    Baumkataster kann älter sein als der Bestand. Bäume auf Schulgeländen und Privatgrund stehen meist nicht
    darin.
  - Straßenbefahrung: Sie wurde 2014 bis 2016 aufgenommen und ist damit rund zehn Jahre alt. Straßen, die
    seither umgebaut wurden, stehen im alten Zustand darin. Prüfen Sie Bordsteine, Geländer, Mauern,
    Möblierung und Grünstreifen im Gelände. Ist ein ausgeschnittener Grünstreifen inzwischen gepflastert,
    bleibt in der befestigten Fläche ein weißer Fleck. Füllen Sie ihn nach dem Luftbild.
  - Geschätzte Aufnahmedaten: Kandidaten mit `freemapper:currency_guessed=yes` und befestigte Flächen mit
    `freemapper:cut_currency_guessed=yes` haben kein lesbares Aufnahmedatum. freemapper setzt dann
    2014-01-01. Prüfen Sie diese Stellen zuerst.
  - Geländer, Verkehrsschutzgitter und Leitplanken sind Kandidaten 518 (unpassierbar). Wo man sie
    übersteigen kann, nehmen Sie 516.
  - Gebäude: Der Datenstand eines Berliner Gebäudes ist seine Grundrissaktualität aus den Gebäudehöhen
    2022, oft Jahre vor dem Laden. Gebäude, die seit 2022 dazugekommen sind, haben kein Datum.
- **Ufer und Brücken:**
  - Die Katasterfläche eines Gewässers kann die Uferböschung einschließen. Legen Sie die Uferlinie
    nach dem Luftbild an die Wasserkante.
  - Die Uferlinie läuft quer über Brücken. Schneiden Sie sie dort von Hand auf.
  - Oft führt das Kataster eine Straßenbrücke als Straßenfläche. Dann endet das Wasser an der Brücke, und
    eine Uferlinie läuft quer über den Fluss. Löschen Sie diese Linie in OOM und ziehen Sie die Fläche unter
    der Brücke durch.
  - Stoßen zwei Gewässerflächen fast aneinander, etwa die zweier Bundesländer an der Grenze mitten im Rhein,
    schließt freemapper Lücken unter 0,5 m. Eine Uferlinie mitten im Fluss steht also für eine breitere
    Lücke im Kataster. Prüfen Sie im Luftbild, ob dort Land ist.
  - Gewässer aus dem Kataster sind immer unpassierbar (301), denn das Kataster kennt keine Tiefe.
    Flaches Wasser, das man durchqueren kann, wird passierbares Gewässer (302).
  - Gewässer aus OSM stehen im Standardprofil auf der Karte, mit `safe` nur in den Kandidaten. Gibt es den Teich und den Brunnen noch? Führt der Graben
    Wasser?
- **Brandenburg** (Kapitel 13):
  - Das vollständige ALKIS führt eine Mauer oft als ihre zwei Kanten (`Mauerkante, links` und `Mauerkante,
    rechts`). Wo beide Kanten einander zugewandt sind, fast parallel laufen und auf dem Papier näher als
    0,55 mm liegen (2,2 m bei 1:4000), zeichnet freemapper eine Linie 515 in der Mitte. Sie trägt
    `freemapper:alkis=Mauer (Mauerkanten gepaart)` und nennt die andere Kante in `freemapper:also`. Dickere
    Mauern bleiben zwei Linien: Behalten Sie eine oder zeichnen Sie die Mauer als Fläche. Ein Tor in nur
    einer Kante unterbricht auch die Mittellinie, prüfen Sie Lücken also im Luftbild.
  - Der Datenstand dieser Kandidaten ist das Datum, seit dem die Objektversion im Kataster steht, kein
    Vermessungsdatum. Ein Zaun kann sich seitdem geändert haben.
  - Die Potsdamer Bäume sind alle 418, denn die Daten der Stadt kennen keine Krone. Große Bäume machen Sie
    selbst zu 417. Jeder Baum trägt sein eigenes Aufnahmedatum, manche von 1993.
- **Ausgedünnte Punkte:** Kämen sich zwei Punktsymbole auf dem Papier näher, als die Norm erlaubt, behält
  freemapper das größere. Der bleibende Punkt nennt die anderen in `freemapper:generalized`. Straßenbäume in
  einer Reihe bleiben einzelne Baumsymbole. Stehen sie enger, als die Symbole erlauben, fallen einige weg.
  Prüfen Sie die Lücken im Gelände und rücken Sie Symbole auseinander, wo beide Objekte wichtig sind.
- **Baumgruppen als Flächen:** Drei oder mehr Bäume bilden eine Gruppe, wenn sie auf dem Papier näher als
  2,5 mm beieinander stehen (10 m bei 1:4000) oder sich ihre Kronen bis auf 0,5 mm nähern. Eine Reihe bleibt
  Punkte, etwa die Bäume einer Allee oder einer Straße, auch mit Bäumen auf beiden Seiten. Jeder Baum der
  Gruppe beansprucht einen Kreis von 5 m Halbmesser oder seine Krone, wenn sie größer ist. Liegt die Hälfte
  davon auf Pflaster, wird die Gruppe befestigte Fläche mit verstreuten Bäumen (501.3), wenn sie mindestens
  9 Bäume aufnimmt. Sonst wird sie Wald (405), wenn die Kronen mindestens die Hälfte der Fläche decken, und
  sonst offenes Gelände mit verstreuten Bäumen (402). Stehen in einer Gruppe Bäume auf Pflaster und Bäume
  daneben, etwa die Bäume eines Platzes und ein Hain auf dem Rasen nebenan, teilt freemapper sie an der Kante
  des Pflasters und stuft beide Teile einzeln ein. Ein dichter Hain, dessen Kronen sich fast berühren, wird
  Wald, auch wenn einzelne Bäume um ihn herum die Deckung der ganzen Gruppe unter die Hälfte drücken. Diese
  Bäume werden daneben 402. Auf der Sprintkarte zeigt sich der weiße Wald auf dem
  Gelb des Parks oder dem Braun der belaufbaren Fläche ohne Umriss. Auf der Schulhofkarte, deren Grund weiß
  ist, bekommt ein Wald, der nicht zur Hälfte auf offenem Gelände (401 bis 404) liegt, eine deutliche
  Vegetationsgrenze (416) als punktierten Umriss. Wo die Fläche an einem Gebäude, Gewässer, Sperrgebiet,
  Pflaster oder Weg endet, fehlt diese Grenze. Straßen, Plätze, befestigte Kandidaten und Wege (505, 506,
  507 in ihrer Breite auf dem Papier) schneidet freemapper aus Wald und 402 heraus, damit keine Fläche einen
  Weg verdeckt. Liegt ein Rest danach unter der Mindestgröße, bleiben seine Bäume Punkte. Ein Streifen, der nur eine Baumreihe breit ist, fällt aus der Fläche
  und bleibt Punkte. Die Fläche und ihre Grenze tragen `freemapper:source=generalization` und nennen die
  Bäume in `freemapper:source_id`. Ihr Tag `freemapper:generalized` gibt die Zahl der Bäume und die
  Kronendeckung an. Große Bäume (417) bleiben auf einer 402-Fläche Punkte. Ohne gemessene Krone nimmt
  freemapper 12 m für 417 und 5 m für 418 an, bei Parkbäumen meist zu wenig. Vergleichen Sie den Umriss mit
  dem Luftbild. Im Kataster ist ein Park ganz Park: Waldstücke darin ohne Baumdaten bleiben gelb, die
  zeichnen Sie selbst als 405.
- **Überlappende Mauern, Zäune und Hecken:** Laufen zwei dieser Linien auf einem Stück parallel und näher, als
  ihre Symbole auf dem Papier kommen dürfen (halbe Breiten plus 0,15 mm zwischen zwei schwarzen Linien, bei
  zwei Quellen mindestens 1,5 m), verliert die schwächere Linie dieses Stück. Die bessere Quelle gewinnt
  (Register vor ALKIS vor Straßenbefahrung vor OSM), bei gleicher Quelle das stärkere Symbol: Mauer 515 vor
  Zaun 518 vor Hecke 410.1 vor Stützmauer 513.2. Zwei Linien derselben Quelle mit demselben Symbol bleiben,
  denn das sind zwei Objekte. Eine Mauer, die höchstens 0,5 m neben einem Gebäudeumriss parallel läuft, fällt
  dort weg, denn der Umriss zeichnet sie schon. Reststücke unter 1 mm fallen weg, eine Linie, die an einer
  anderen endet, bleibt ganz. Die gewinnende Linie nennt die gekürzte in `freemapper:also`. Ein Baum bis 1 m
  neben einer dieser Linien fällt weg, und die Linie nennt ihn in `freemapper:generalized`: In der Hecke gehört
  er zur Hecke, an Mauer oder Zaun verdeckt sein Symbol die Linie. Im Park Sanssouci weichen so die
  OSM-Stützmauern der Terrassen den ALKIS-Mauern. Prüfen Sie vor Ort, über welche Mauer man springen kann
  (513.2), und rücken Sie einen echten Zaun neben einer Mauer ab, statt ihn wegzulassen.
- **Verborgene Punkte in Sperrgebieten:** Die ISSprOM erlaubt in verbotenem Gebiet (520) nur sehr markante Objekte.
  Ein Punktkandidat in einem 520-Kandidaten bleibt in den Kandidaten, mit dem Tag `freemapper:hidden=520`, aber
  Prüfausdruck und Trainingskarte lassen ihn weg. Auf Schulhofkarten verbirgt das jeden Punkt außerhalb des
  Schulgeländes. Ist das Gebiet doch kein Sperrgebiet oder steht dort ein sehr großer Baum, übernehmen Sie den Punkt
  aus den Kandidaten.
- **Möblierung und Spielgeräte:** Sie stammen aus OSM, in Berlin auf Schulhofkarten auch aus der
  Straßenbefahrung und dem Beleuchtungskataster. Sie sind oft unvollständig.
- **Höhenlinien:** Kleine Böschungen und Stufen zeigen eher Schummerung, Hangneigung oder lokales Relief;
  die Kuppen- und Böschungs-Kandidaten weisen auf sie hin. Die Höhenlinien laufen durch Gebäude, Wege und
  befestigte Flächen, wie es die ISSprOM 2019-2 (101) verlangt. Unterbrochen sind sie nur an Treppen, an den kleinen
  Geländeformen (105, 109 bis 112, 115; auf Waldkarten nicht am Erdwall 105), unter gezeichneten Felswänden und im
  Gewässer aus dem Kataster (ADR 0140).
- **Zacken der Zäune:** Ein geschlossener Zaun hat sie innen, wie die Norm es will, ebenso einer, dessen Enden fast
  aneinanderstoßen oder der um eine Fläche herumführt (drei Seiten eines Grundstücks, ein Bogen um einen Sportplatz). Sonst zeigen sie zur olivgrünen
  Fläche neben dem Zaun, weg von einem Weg, der am Zaun entlangführt, und zum Park. Liegt auf beiden Seiten dieselbe
  Fläche, nimmt freemapper die Seite, auf der die Zacken nichts überdecken.

## 10. Karte als PDF

Drei Schalter schreiben eine druckfertige Karte in A4 oder A3, zwei weitere stellen Maßstabsleiste und Quellenangabe ein:

| Schalter | Datei | Inhalt |
|---|---|---|
| `--pdf` (oder „mit PDF“ beim Assistenten) | `<name>.pdf` | die Karte: genau die Objekte der OOM-Datei, also ohne Kandidaten |
| `--pdf-candidates` | `<name>-candidates.pdf` | der Prüfausdruck: die Karte plus alle Kandidaten, lagetreu |
| `--training` | `<name>-training.omap`, `<name>-training.pdf` | die Trainingskarte: Karte und Kandidaten, bereinigt zum Drucken und Laufen |
| `--pdf-scale-bar` | | zeichnet auf den PDFs die Maßstabsleiste |
| `--pdf-sources auto\|full\|credit-only` | | wählt die Quellenangabe auf den PDFs (Standard `auto`) |

Die Schalter lassen sich verbinden; dann liegen die Dateien nebeneinander im Projektordner. `export` und `run`
kennen alle fünf, der MCP-Server als `pdf`, `pdf_candidates`, `training`, `pdf_scale_bar` und `pdf_sources`. freemapper
merkt sich die Wahl nicht im Projekt: Sie gilt für den Aufruf.

[![Prüfausdruck als PDF](images/training-map-thumb.webp)](images/training-map.jpg)

*Der Prüfausdruck des Kreuzgymnasiums. Quelle: GeoSN, dl-de/by-2-0, Daten geändert; © OpenStreetMap-Mitwirkende.*

Das PDF der Karte enthält nur, was auch in der OOM-Karte steht: Gebäude, Flächen, Gewässer, die Grundfläche unter
Sprintkarten und die Nordlinien, dazu Titel, Maßstabszahl, Äquidistanz, Namensnennung und den Hinweis auf freemapper.
Die Maßstabsleiste fehlt, weil deutsche Orientierungslaufkarten meist keine haben. Wer sie braucht, setzt
`--pdf-scale-bar`; die Zahl „Maßstab 1:4000“ (in einer englischen Karte „Scale 1:4000“) steht immer im Titelblock.

**Sprache des Kartenrands.** Die Texte am Kartenrand (Maßstabszeile, Quellenzeilen von OpenStreetMap und freemapper) sind
deutsch oder englisch. `init` übernimmt die Sprache des Programms (`--lang`, `FREEMAPPER_LANG`, Systemsprache: Deutsch bei
Deutsch, sonst Englisch) oder die, die Sie mit `--map-language de|en` angeben (auch bei `derive` und `run`). Sie steht in der
`freemapper.toml` als `map_language`; ein Projekt ohne den Schlüssel bleibt deutsch. Nach einer Änderung schreibt `export --force`
den Rand neu. Über MCP heißt der Parameter `map_language` (`create_project` und `start_pipeline`). Die Quellenzeilen der Datenquellen werden nicht übersetzt.

**Quellenangabe auf dem PDF.** Unter dem Titelblock stehen die Quellen mit Lizenz. Bis zu fünf Zeilen druckt freemapper
unverändert (`--pdf-sources auto`, der Standard). Ist die Liste länger, etwa in Berlin mit neun Zeilen, kürzt es sie
Schritt für Schritt: Quellen mit `dl-de/zero-2-0` desselben Anbieters werden eine Zeile, lange Namen werden kurz
(„K5“ statt „Karte 1:5000 von Berlin (K5)“), Zeilen werden mit „ · “ verbunden, und zuletzt schrumpfen die Zeilen mit
`dl-de/zero-2-0` auf die Namen ihrer Anbieter, und der Block verweist mit „Vollständige Quellen: ATTRIBUTION.txt im
Projektordner“ auf die ganze Liste (auf einer Karte mit englischem Rand „Full sources: ATTRIBUTION.txt in the project
folder“). Ein Block, der keine Quelle weglässt, hat diese Zeile nicht. Die Zeilen für OpenStreetMap, für jede andere Lizenz (`dl-de/by-2-0`,
CC BY) und für freemapper bleiben dabei wörtlich. `--pdf-sources full` kürzt nie, `--pdf-sources credit-only` druckt
nur die freemapper-Zeile. Rechtlich gilt: ODbL und `dl-de/by-2-0` verlangen die Nennung der Quelle, wenn Sie
die Karte weitergeben. Mit `credit-only` nennen Sie sie selbst; freemapper erinnert Sie daran. Die freemapper-Zeile
mit der Adresse des Projekts steht in jedem Modus und lässt sich nicht abschalten. `ATTRIBUTION.txt` im Projektordner
und die OOM- und OCAD-Karte führen immer alle Quellen.

Die Farben sind CMYK-Werte nach den IOF-Druck- und Farbdefinitionen Rev. 4 (gültig ab 1.12.2024), dieselben
wie in der OOM- und der OCAD-Datei. Druckt Ihr Drucker Braun oder Grün deutlich anders, vergleichen Sie mit dem
IOF Print Test Sheet und passen Sie die Farben an.

### Der Prüfausdruck

Im Prüfausdruck werden alle Kandidaten zu Kartenobjekten, auch die unsicheren. Nur Punkte in einem
Sperrgebiet-Kandidaten, nicht erreichbare Durchgänge und die Felswände, die die Generalisierung weggenommen hat,
fehlen (Kapitel 7 und 9). Jedes Objekt liegt, wo seine Quelle es hat, auch wenn sich Symbole überdecken. Nehmen Sie
ihn mit ins Gelände, um Karte und Kandidaten zu prüfen. Bis Version 0.21.0 hieß er Trainingskarte.

> Hinweis zur Umstellung: Bis Version 0.8.0 schrieb `--pdf` die Karte mit Kandidaten und Maßstabsleiste.
> Das ist jetzt `--pdf-candidates --pdf-scale-bar`.

### Die Trainingskarte

Die Trainingskarte ist eine eigene Karte neben der Grundkarte (`<name>.omap`). Sie wird gedruckt und gelaufen, wie
sie ist. Dafür nimmt freemapper die Objekte der Karte und alle sichtbaren Kandidaten zusammen und bereinigt sie, damit
kein Symbol auf einem anderen liegt und die Abstände der Norm bleiben. Die Grundkarte bleibt dabei,
wie sie ist: Mit den Kandidaten ist sie das Material zum Kartieren, lagetreu und vollständig.

```sh
freemapper run kreuzgymnasium --training
freemapper export kreuzgymnasium --training --ocad
```

Es entstehen `<name>-training.omap` und `<name>-training.pdf`, mit `--ocad` auch `ocad/<name>-training.ocd`. Die
OOM-Datei bindet dieselben Rastervorlagen ein wie die Karte, aber keine Kandidaten. Auf der Gebietsseite heißt die
Option „Trainingskarte“, beim KI-Assistenten `training`. Maßstabsleiste und Quellenangabe gelten wie für die
anderen PDFs.

Eine vorhandene Trainingskarte bleibt, damit ein Lauf keine überschreibt, die gedruckt oder weitergegeben wurde.
`run --training` meldet dann „Trainingskarte … behalten, damit ein Lauf keine überschreibt, die gedruckt oder
weitergegeben wurde; zum Erneuern löschen oder --force angeben“ und läuft weiter, `export --training` bricht mit einer
Meldung ab. Zum Erneuern löschen Sie sie oder geben `--force` an. `--force` schreibt sie neu und ersetzt auch die Grundkarte; die alten
Dateien bleiben als `.omap.bak`.

Was die Trainingskarte anders macht als die Karte, Schritt für Schritt:

1. Linien, die Ende an Ende stoßen, werden eine Linie: Wege, Treppen, Gleise, Wasserläufe, Böschungen, Zäune,
   Mauern und Höhenlinien. Die Strichelung läuft dann durch. Eine Öffnung zwischen Mauern oder Zäunen, die schmaler
   ist als die 1,0 mm der Norm, etwa ein Tor von 1,5 m, wird auf 1,0 mm verbreitert; beide Enden werden gleich weit
   gekürzt.
2. Stadtmobiliar (531, etwa Laternen, Papierkörbe und Fahrradständer) auf Straßen und Plätzen entfällt, im Park bleibt
   es. Einzelne Bäume (417, 418) in einer Waldfläche (405) entfallen, denn der weiße Wald ist die Bäume; auf
   offenem Gelände bleiben sie.
3. Offenes Gelände eines Parks ist nur dort gelb, wo das nDOM keine Bäume zeigt; der Rest bleibt weißer Wald.
   freemapper liest dafür die Baumbedeckung `data/tree-cover.tif`, die `derive` schreibt: alles ab 3 m Höhe, meist
   Bäume, aber auch Pavillons. Ohne nDOM bleibt der Park, wie er ist.
4. In olivgrünen Flächen (520) bleiben nur Gebäude, Überdachungen, Gewässer, Bahngleise und Höhenlinien. Ein Weg,
   auch eine Treppe, bleibt ganz, wenn er hindurchführt: wenn er den Rand an zwei Stellen erreicht, die keine Mauer
   und kein Zaun versperrt. Von jedem anderen Weg bleibt an jeder offenen Stelle ein Anfang von 1 mm, damit ein Läufer
   nicht von einem abzweigenden Weg überrascht wird. Steht dort ein Zaun oder eine Mauer, zeigt die Karte nur diese.
   Eine Durchfahrt bleibt nur, wo ein Weg hindurchführt, der bleibt. Was auf dem Rand liegt, etwa der Zaun um den
   Garten oder die Straße daneben, bleibt.
5. Linien einer Art, die innerhalb des Normabstands nebeneinander laufen, werden eine Linie auf ihrer Mitte: die
   zwei Fahrbahnen einer Straße, zwei Gleise, zwei Wege. Das breitere Symbol bleibt. Wo die beiden auseinandergehen,
   bleiben beide und treffen sich in einer Gabel. Auf der Waldkarte entfällt ein Gehweg, Radweg oder
   Straßenbahngleis, das dicht neben einer Straße läuft, denn die ISOM zeichnet nur die Straße; läuft ein Weg nur ein
   Stück daneben, entfällt nur dieses Stück. Auf der Sprintkarte dürfen Wege und Gleise auf der Straßenfläche liegen,
   dort ändert sich nichts.
6. Eine Linie, die einem anderen Objekt näher kommt als der Abstand der Norm, rückt um das Fehlende von ihm ab,
   höchstens 0,5 mm auf dem Papier (2 m bei 1:4000, 5 m bei 1:10 000). Ein Zaun, der in den Daten auf einem Bach
   oder dicht neben einem Weg liegt, steht dann daneben, statt geschnitten zu werden. Die Linie kehrt über eine kurze
   Rampe zu ihrem Verlauf zurück oder rückt ganz, wenn sie fast überall zu nahe ist. Sie rückt nur, wenn sie dabei
   nichts anderem zu nahe kommt; sonst schneidet Schritt 8 sie wie bisher. Zäune, Mauern und Böschungen behalten
   ihre Strichseite. Die Linie trägt dann `freemapper:generalized` mit „shifted: gap to …“.

   Nach den Schritten 5 und 6 berührt ein Wegende, das eine Linie berührte, sie wieder: Ein Weg, der an einer
   zusammengefassten oder verschobenen Linie endete, endet an ihr, und einer, der an einem entfallenen Gehweg
   endete, endet an der Straße.
7. Ein Punktsymbol (ein Baum, ein Denkmal, ein Brunnen und dergleichen), das einem Weg, einem Gebäude, Wasser,
   einem Zaun oder einem anderen Punkt zu nahe kommt, rückt auf den nächsten freien Platz, höchstens 1,5 mm auf dem
   Papier (6 m bei 1:4000, 15 m bei 1:10 000), aber nie in olivgrüne Flächen. Von zwei Punkten rückt der kleinere.
   Er trägt dann `freemapper:moved`. Findet er keinen Platz, bleibt er stehen und entfällt in Schritt 8, wenn er
   dort einem anderen Symbol zu nahe kommt. Bäume auf Straßen und Plätzen bleiben stehen.
8. Wo sich zwei Symbole überdecken oder einander näher kommen als der Abstand der Norm (0,15 mm zwischen zwei Linien,
   vergrößert wie die Symbole), weicht das mit dem niedrigeren Rang. Der Rang fällt von Gebäude über Gewässer, Bahn,
   Straße, Weg, Wasserlauf und Treppe, Zaun, Mauer und Felswand, Böschung und Höhenlinie bis zu den Punkten. Das
   Stück wird ausgeschnitten, Kreuzungen bleiben. Liegt mehr als die Hälfte eines Objekts im Konflikt, entfällt es
   ganz; ein Stück nahe an zwei Symbolen zählt einmal. Mauern und unüberwindbare Zäune werden nur geschnitten, nie
   ganz weggelassen, denn ein Läufer trifft sie im Gelände an. Höhenlinien laufen durch Gebäude und Wege und weichen nur Böschungen und Felswänden. Ein Zaun oder eine
   Mauer entlang einer Treppe bleibt: Die Norm zeichnet sie mit der Treppe.
9. Was unter der Mindestgröße der Norm liegt, entfällt: kurze Linienstücke, Treppen unter drei Stufen (1 mm) und
   kleine Flächen von offenem Gelände, Wald und Grün. Ein kurzes Stück, das an einer Linie seiner Art endet, die
   bleibt, bleibt auch; bei Wegen, Treppen und Gleisen zählt jeder Weg, so bleibt ein von Stufen zerteilter Pfad,
   wenn ein Ende auf einen längeren Weg trifft. Zwei kurze Stücke halten einander nicht. Eine Treppe, die zu kurz
   zum Zeichnen ist, wird zwischen zwei Wegen als Weg gezeichnet (sie trägt `freemapper:generalized`); an einem
   Wegende entfällt sie.

   Ein kurzes Wegstück, das vor Schritt 5 Wege verband, bleibt, solange diese Wege bleiben, auch wo Schritt 6 oder
   8 seine Enden von ihnen weggerückt hat; ein kleiner Ring bleibt, wenn er zwei Wege verbindet.

   Zum Schluss wird ein Linienende, das vor Schritt 5 eine Linie berührte und sie in Schritt 8 oder 9 verlor, an
   den Rest dieser Linie gezogen, wenn er höchstens 0,5 mm plus den Abstand entfernt liegt und die verlegte Linie
   zu allem den Abstand hält, von dem sie Abstand halten muss. Ein Pfad, der an einem Gehweg endete, der neben einer
   Straße entfiel, wird an die Straße gezogen, so weit der Gehweg von ihr lag. Liegt nichts mehr in Reichweite,
   bleibt das Ende frei, und die Zusammenfassung zählt es: `Freie Linienenden: 1 dort, wo ein Weg auf einen anderen
   traf, 2 an anderen Linien`. Die erste Zahl zählt Enden von Wegen, die auf einen anderen Weg trafen; jedes
   unterbricht das Wegenetz. Die zweite zählt den Rest, meist Enden an einem Zaun, Graben oder einer Böschung, die
   einem dritten Objekt gewichen ist. Lagen zwei Linien aufeinander und wurde eine für die andere geschnitten, ist
   die Lücke gewollt; dort wird nichts zurückgezogen.

Auf Wald- und Sprintkarten generalisiert die Trainingskarte außerdem die Felswände stärker als die Karte
(Kapitel 7).

In Berlin hat die Straßenbefahrung auch die Fahrbahnen. Die Trainingskarte einer Sprintkarte zeichnet sie in den
Straßenflächen im dunkleren Braun für starken Verkehr (501.11, 50 % Braun), und die Bordsteine innerhalb der
Straßenflächen entfallen. Der Rand der Straßenfläche bleibt. Die ISSprOM 2019-2 (501) sagt dazu: „Edges within paved
areas are generally not represented, unless they serve navigation“. Grundkarte und Prüfausdruck zeichnen
die Fahrbahnen nicht. Sie sind verborgene Kandidaten. Der Layer der Wege (`templates/candidates-paths.omap`) und
seine OCAD-Datei enthalten sie, OOM und OCAD zeigen sie dort also als dunkelbraune Flächen über den Straßen. Es sind Vermessungsdaten wie die
anderen Kandidaten, und sie können beim Kartieren der Straßen helfen.

Halten nach allen Schritten noch Objekte zu wenig Abstand, nennt eine Warnung die Länge in mm; schauen Sie sich diese
Stellen in OOM an.

Kartieren Sie nicht in der Trainingskarte. freemapper baut sie aus den heruntergeladenen Daten und den
Inhaltseinstellungen, nicht aus den `.omap`-Dateien; was Sie in OpenOrienteering Mapper korrigieren, kommt nie in
sie hinein. Was sie verschiebt oder weglässt, steht lagetreu in der Grundkarte und den Kandidaten. Um nur die
Trainingskarte neu zu schreiben, löschen Sie `<name>-training.omap` (mit `--ocad` auch `ocad/<name>-training.ocd`)
und rufen `run --training` ohne `--force` auf; das PDF entsteht dabei neu. `--force` ersetzt auch die Grundkarte. Die
unsicheren Objekte der Trainingskarte kommen aus den Kandidaten; prüfen Sie die Strecke vor einem Lauf im Gelände, am
besten mit dem Prüfausdruck.

### Ansichten der Trainingskarte

Für Trainingsformen lässt freemapper aus der fertigen Trainingskarte etwas weg: `freemapper run --training --view <Ansicht>`
(oder `export`) schreibt neben die volle Karte `<name>-training-<Ansicht>.omap` und ihre PDF, mit `--ocad` auch
`ocad/<name>-training-<Ansicht>.ocd`. Die Karte wird dafür nicht neu berechnet, die Ansicht ist eine Auswahl aus ihr.
Die Trainingskarte selbst bleibt unverändert.

| Ansicht | Was bleibt |
|---|---|
| `no-paths` | alles außer Straßen, Wegen und Treppen (502 bis 507, 501.6 bis 501.8, 532), für Ultimate-Karten im Wald |
| `brown-only` | nur braune Symbole (Höhenlinien, Böschungen, Kuppen, Mulden, Löcher), für Isohypsen-OL; die Nordlinien entfallen |
| `no-north-lines` | alles außer den Nordlinien |

`--view no:505,506` lässt Symbole nach Code weg, `--view only:101,102` behält nur diese; mit `+` lassen sich Ansichten
verbinden (`no-paths+no-north-lines`), und die Option lässt sich wiederholen. Der Rahmen (Titel, Maßstab, Quellen) und die
Grundfläche bleiben immer. Ein Lauf behält vorhandene Ansichtsdateien, außer mit `--force`. Der MCP-Befehl `start_pipeline`
nimmt dieselben Ansichten als `training_views`. Auf der Gebietsseite erscheinen sie unter dem Häkchen „Trainingskarte“ als drei weitere Häkchen und ein Feld für eine eigene Ansicht; „Ohne Wege“ und „Nur braun“ sind nur bei Waldkarten wählbar. freemapper-print wendet dieselben Ansichten auf jede `.omap` an
(`--view`), wenn Sie nur drucken wollen.

Wo eine Ansicht eine Straße oder einen Weg weglässt, der durch Wiese, Park oder andere Bewuchsflächen führt, schließt
freemapper den Streifen mit der Fläche daneben. Grundkarte und Trainingskarte bleiben, wie sie sind. freemapper-print
schließt solche Streifen nicht.

## 11. OCAD

Wer in OCAD statt in OpenOrienteering Mapper zeichnet, bekommt die Karte zusätzlich als OCAD-Dateien, mit Kandidaten
und Vorlagen.

Mit `--ocad` (oder „mit OCAD-Datei“) entsteht der Ordner `ocad/`:

- `<name>.ocd`: die Karte im OCAD-12-Format, mit Georeferenz, Gebäuden und den Vorlagen als
  Hintergrundkarten;
- `<name>-candidates-<layer>.ocd`: die Kandidaten, eine Karte je Layer (`terrain`, `water`, `vegetation`, `laser-vegetation`,
  `paths`, `barriers`, `features`, `out-of-bounds`, mit [Bewuchs aus dem Luftbild](#bewuchs-aus-dem-luftbild) auch
  `photo`), als ausgeblendete Hintergrundkarten eingetragen;
- die Vorlagenbilder mit Weltdateien.

Die Grundkarte `<name>.ocd` enthält alle Symbole des Standards ihres Kartentyps, Sie können also direkt in OCAD
weiterzeichnen. Die Kandidatendateien und die Trainingskarte enthalten nur die Symbole, die ihre Objekte benutzen.
Die Symbole sind Platzhalter mit richtiger Nummer und Farbe, aber einfacher Grafik. Für die genaue Grafik laden Sie in
OCAD den offiziellen Symbolsatz:

1. *Symbol › Farben und Symbole laden aus …* wählen.
2. Den Satz wählen: ISSprOM 2019 für Sprint, den IOF-Schulsatz 2019 für Schulhofkarten, ISOM 2017-2 für
   Waldkarten.

OCAD ersetzt die Platzhalter dann nach Nummer. Die OCAD-Ausgabe ist noch nicht in jeder OCAD-Version
geprüft. Rückmeldungen sind willkommen (Kapitel 17).

## 12. Hinweise zu Genehmigungen

Wer auf einer Karte einen Lauf oder ein Training plant, fragt vorher um Erlaubnis: die Gemeinde für Straßen
und Plätze, die untere Naturschutzbehörde in einem Schutzgebiet, den Betreiber einer Schule, eines Parks oder
eines Schlossgartens. Auf Wunsch schreibt freemapper dafür die Datei `permits.md`. Sie nennt für das
Kartengebiet die Verwaltungseinheiten, die Schutzgebiete und die bekannten Betreiber, und wen man dann meist
fragt.

Die Datei ist ein Hinweis und keine Rechtsauskunft. Maßgeblich sind die zuständigen Behörden. Die Genehmigung
brauchen Sie weiter, und fragen müssen Sie auch.

### Hinweise erstellen

Die Hinweise entstehen nur auf Ihren Wunsch, und nur dann fragt freemapper das BfN und das BKG und die offenen Dienste
des Bundeslands, in anderen Ländern stattdessen die Dienste des Landes.

- Im Terminal, nachdem die Karte einmal geladen wurde:

  ```sh
  ./freemapper permits kreuzgymnasium
  ```

  Oder gleich mit der Karte: `./freemapper run kreuzgymnasium --permits`. Scheitert dabei etwas an den
  Hinweisen, gibt `run` eine Warnung aus, und die Karte bleibt.
- Auf der Gebietsseite haken Sie unter den Optionen „Hinweise zu Genehmigungen“ an (Kapitel 6).
- Dem KI-Assistenten sagen Sie zum Beispiel: „Erstelle für das Projekt auch die Hinweise zu Genehmigungen.“
  Er zeigt Ihnen den Text, sobald er fertig ist.

`permits` fragt in Deutschland die beiden Dienste des Bundes und die offenen Dienste des Bundeslands (Tabelle unter
„Datenquellen und Lizenzen“), im Ausland die Dienste des Landes, und liest den OSM-Auszug, der schon im Zwischenspeicher liegt. In Nordrhein-Westfalen lädt
es drei Dateien für das ganze Bundesland, zwei von Wald und Holz NRW und die Wasserschutzgebiete, zusammen etwa
32 MB; in Brandenburg die Wasserschutzgebiete des LfU, etwa 4 MB. Diese Dateien hebt freemapper im
Zwischenspeicher auf (Ordner `permits`) und lädt sie nur neu, wenn der Server eine neuere hat. Ist der Server
nicht erreichbar, nimmt es die aufgehobene.
Einen Auszug lädt der Befehl nicht. Fehlt er, lassen die Hinweise OpenStreetMap aus und sagen das;
`freemapper fetch` lädt ihn. Das Ganze dauert etwa eine halbe Minute, den größten Teil davon braucht das Lesen
des OSM-Auszugs.

Mit `--offline` liest `permits` nur die Daten, die ein früherer Lauf im Projekt gespeichert hat, und schreibt
denselben Text. freemapper speichert das Kartengebiet mit den Daten. Ist das Gebiet nicht mehr genau dasselbe
Polygon, auch wenn es nur kleiner wurde, bricht der Befehl ab: Die Daten gehören dann zu einem anderen
Kartengebiet. `permits` hört mit einem Fehler auf (Exit-Code 1), wenn sich keine einzige Quelle lesen ließ. Fehlt
nur eine Quelle, entsteht die Datei trotzdem, und eine Warnung nennt die fehlende Quelle.

Im Projektordner liegen danach:

| Datei | Was sie ist |
|---|---|
| `permits.md` | die Hinweise zum Lesen, in der Sprache des Programms |
| `permits.json` | derselbe Inhalt für Programme |
| `data/permits/` | die Antworten der Dienste und die Funde aus OSM, für `--offline` |

Ein neuer Abruf ersetzt die Dateien. Liest er keine einzige Quelle, bleiben sie, wie sie waren. `freemapper.toml`
und `ATTRIBUTION.txt` ändern sich nicht, und auf der Karte, in den Kandidaten und in den PDFs erscheint nichts
davon.

### Was in der Datei steht

Am Anfang steht der Hinweis, dass es keine Rechtsauskunft ist. Dann folgen diese Abschnitte:

- „Verwaltung“ nennt Bundesland, Kreis oder kreisfreie Stadt, Amt oder Verwaltungsgemeinschaft, wo es eine
  gibt, und Gemeinde, jeweils mit ihrem Anteil am Kartengebiet in Prozent. Eine Einheit, die weniger als 0,5 %
  des Gebiets berührt, steht in einer eigenen Liste „Am Rand berührt“.
- „Schutzgebiete (BfN)“ nennt Nationalparke, Nationale Naturmonumente, Naturschutzgebiete, FFH-Gebiete,
  Vogelschutzgebiete, Biosphärenreservate mit ihren Zonen, Landschaftsschutzgebiete und Naturparke. Zu jedem
  stehen der Anteil, das Datum der Festsetzung, die Rechtsgrundlage, der Link zum Rechtstext, wo das BfN einen
  hat, bei FFH- und Vogelschutzgebieten der Link zu ihrer Natura-2000-Gebietsseite, und der Datenstand.
- „Weitere Schutzgebiete aus OpenStreetMap“ nennt Schutzgebiete, die das BfN nicht führt, etwa einen
  geschützten Landschaftsbestandteil.
- „Betreiber und Eigentümer laut OpenStreetMap“ nennt, wer Parks, Gärten, Sportanlagen, Schulen, Kirchen,
  Friedhöfe, Wald, Bahnflächen, Sehenswürdigkeiten und historische Orte betreibt oder besitzt. Wohngrundstücke
  und Häuser liest freemapper nicht, auch denkmalgeschützte Häuser nicht, und keine Gärten, die zu einem
  Wohnhaus gehören oder nicht öffentlich sind (`garden:type=residential` oder `private`, `access=private` oder
  `no`). Telefonnummern und E-Mail-Adressen liest es auch nicht.
- „Klassifizierte Straßen laut OpenStreetMap“ nennt die Autobahnen, Bundes-, Landes- oder Staats- und
  Kreisstraßen, die durch das Kartengebiet führen, mit ihrer Nummer (`ref` in OSM, etwa „B 96“ oder „St 2045“).
  Zu jeder Klasse sagt ein Hinweis, dass die Straßenverkehrsbehörde eine Sperrung oder eine Querung mit
  Streckenposten anordnet, und wer die Straße meist unterhält. Eine Autobahn darf ein Lauf nur auf Brücken oder
  durch Unterführungen queren. Gemeindestraßen ohne Nummer nennen die Hinweise nicht; für sie ist die Gemeinde
  zuständig (siehe den Hinweis zum Ordnungsamt).
- In Berlin folgen nach „Verwaltung“ bis zu fünf Abschnitte aus dem Geoportal Berlin (siehe unten, „Berlin“).
- In Hamburg folgen bis zu fünf Abschnitte aus dem Geoportal Hamburg (siehe unten, „Hamburg“).
- In Brandenburg, Berlin, Hamburg, Nordrhein-Westfalen, im Saarland, in Sachsen und in Schleswig-Holstein folgt
  „Forstverwaltung“, in Nordrhein-Westfalen und Schleswig-Holstein auch „Staatswald“ (siehe unten, „Forstverwaltung“).
- „Hinweise“ sagt, wen ein Fund meist betrifft, zum Beispiel: „Schutzgebiete betreffen die untere
  Naturschutzbehörde (meist der Landkreis Märkisch-Oderland).“ oder „Im Naturschutzgebiet gilt meist ein
  Wegegebot.“ Die Hinweise nennen die Art der Stelle und die Einheit, nie eine Person oder eine Adresse.
- „Quellen und Datenstand“ sagt je Quelle, ob und wann sie gelesen wurde, mit ihrem Quellenvermerk und ihrer
  Lizenz.

Ein Abschnitt, dessen Quelle nicht gelesen wurde, sagt das. Füllen mehrere Quellen einen Abschnitt und wurde eine
davon nicht gelesen, behält der Abschnitt die Funde der anderen und nennt die fehlende Quelle unter seiner
Überschrift. Er kann dann unvollständig sein.

Eine Karte in Deutschland, die über die Grenze reicht, führt auch die Funde des Nachbarlandes auf, in eigenen
Abschnitten. Die Hinweise einer solchen Karte nennen nur deutsche Stellen und sagen nichts zu diesen Funden.
Fragen Sie dazu die Stellen des Nachbarlandes.

### Berlin

Liegt das Kartengebiet in Berlin, fragt freemapper zusätzlich sechs Dienste des Geoportals Berlin
(`gdi.berlin.de`), einen davon für die Forstverwaltung (siehe unten). Die Abschnitte stehen nach „Verwaltung“:

- „Bezirke“ nennt jeden Bezirk mit seinem Anteil am Kartengebiet.
- „Grünanlagen“ nennt die öffentlichen Grünanlagen mit Bezirk, Widmung und Anteil. Die Teile eines Parks
  zählen zum Park („Viktoriapark, Rosengarten“ zählt als „Viktoriapark“). Öffentliche Spielplätze werden nur
  gezählt.
- „Eigentum des Bundeslandes und des Bundes“ nennt aus dem Liegenschaftsplan, welcher Anteil des Kartengebiets
  dem Bundesland Berlin (in den Daten „Land Berlin“) und welcher dem Bund („Bundesrepublik Deutschland“)
  gehört. Es gibt eine Zeile je Eigentümer, nie eine Liste der Flurstücke. Andere Eigentümer, die in den Daten
  stehen könnten, nennt freemapper nicht: Ihre Flurstücke teilen sich eine Zeile „Andere öffentliche
  Eigentümer“.
- „Denkmale“ zählt die Denkmale je Art (Baudenkmal, Gesamtanlage, Ensemble, Gartendenkmal) und verlinkt bis zu
  20 Einträge der Denkmaldatenbank Berlin. Seltene Arten bekommen ihre Links zuerst, die übrigen Einträge
  werden gezählt.
- „Naturdenkmale und andere Schutzobjekte“ nennt Naturdenkmale (Bäume und Findlinge als Punkte, auch
  flächige), geschützte Landschaftsbestandteile und Flächen mit besonderer Regelung, mit der Verordnung, wo die
  Daten sie nennen. Ein Baum zählt, wenn er im Kartengebiet steht.

Die Hinweise nennen dann das Bezirksamt, für jeden Bezirk, der mehr als den Rand des Gebiets berührt (0,5 % oder
mehr): Ordnungsamt sowie Straßen- und Grünflächenamt, die untere Denkmalschutzbehörde, wenn ein Denkmal des
Gebiets in diesem Bezirk liegt, und die untere Naturschutzbehörde, wenn dort ein Naturdenkmal oder geschützter
Landschaftsbestandteil liegt. Nur ein Objekt, das allein in Bezirken am Rand liegt, nennt seinen Bezirk am Rand.
Der Hinweis zu den Eigentümern nennt die Anteile des Bundeslandes und des Bundes; für den Rest bleibt es beim
Grundbuchauszug.

Fällt ein Dienst aus, sagt sein Abschnitt, dass die Daten nicht gelesen wurden, und die Tabelle der Quellen nennt ihn „nicht erreichbar“. Fehlen
die Bezirke, steht wieder der allgemeine Hinweis für Berlin und Hamburg da. Die NSG, LSG, FFH-Gebiete,
Vogelschutzgebiete und den Naturpark nimmt freemapper weiter vom BfN, nicht aus dem Geoportal.

### Hamburg

Liegt das Kartengebiet in Hamburg, fragt freemapper sechs Dienste auf `geodienste.hamburg.de`:

- „Bezirke“ nennt jeden der sieben Bezirke mit seinem Anteil.
- „Grünanlagen“ nennt die öffentlichen Grünanlagen aus dem Grünplan mit Bezirk und Anteil. Eine Fläche ohne
  eigenen Namen steht mit ihrer Art da, etwa „Parkanlagen“.
- „Denkmale“ zählt Gartendenkmale, Ensembles und Baudenkmale. Die Liste nennt zu den Gebäuden auch ihre
  Architekten; freemapper übernimmt davon nichts, auch nicht in `data/permits/`.
- „Forstverwaltung“ nennt die Revierförsterei des Stadtwalds mit ihrem Bezirksamt, „Waldfunktionen und
  Schutzwald“ den Bannwald und den Erholungswald mit seiner Bedeutung.
- „Wasserschutzgebiete“ nennt jedes Wasserschutzgebiet mit seiner Schutzzone.

Die Hinweise nennen für jeden Bezirk, der mehr als den Rand berührt, das Bezirksamt mit seinem Fachamt
Management des öffentlichen Raumes und, wenn ein Denkmal im Gebiet liegt, das Denkmalschutzamt Hamburg. Fehlen
die Bezirke, steht der allgemeine Hinweis für Berlin und Hamburg da.

### Denkmale

Denkmale kommen aus Berlin, Hamburg und dem Saarland und aus den offenen Diensten der Denkmalämter von Hessen
(DenkXweb, mit Link in die Denkmalliste), Baden-Württemberg (Kulturdenkmale, Gesamtanlagen, archäologische
Kulturdenkmale und Grabungsschutzgebiete), Bremen (Einzeldenkmale und Ensembles, mit Link), Sachsen
(Kulturdenkmale), Brandenburg (Bau-, Garten- und Bodendenkmale, Denkmalbereiche), Rheinland-Pfalz (Einzeldenkmäler,
Denkmalzonen, bauliche Gesamtanlagen), Nordrhein-Westfalen und Schleswig-Holstein. Schleswig-Holstein hat keinen
Dienst, nur seine Denkmalliste als eine Datei für das ganze Bundesland (etwa 52 MB, jede Woche neu): freemapper lädt
sie beim ersten Mal und hebt sie im Zwischenspeicher auf, danach nur, wenn der Server eine neuere hat. Bodendenkmale
und die Denkmale Lübecks fehlen darin. Der Abschnitt „Denkmale“ zählt sie je Art und
verlinkt, wo der Dienst einen Link hat, bis zu 20 in die Liste des Bundeslandes. Liegen Denkmale im Gebiet, sagt
ein Hinweis, wen man fragt: in Berlin und Hamburg das Bezirksamt oder das Denkmalschutzamt, sonst die untere
Denkmalschutzbehörde, meist der Landkreis oder die kreisfreie Stadt, in manchen Bundesländern die Gemeinde; die
Hinweise nennen dazu Kreis und Gemeinde aus VG250.

In Nordrhein-Westfalen ist der Bestand noch im Aufbau, nicht jede Gemeinde ist schon darin: Kein Denkmal in den
Hinweisen heißt dort nicht, dass keins im Gebiet liegt. In Brandenburg fehlen die Baudenkmale der Stadt Potsdam, die
ihre Denkmalliste selbst führt. Die Hinweise sagen beides unter dem Teil des Bundeslandes, und der Hinweis auf die
untere Denkmalschutzbehörde kommt dort auch ohne Treffer, mit dem Satz, dass die Daten das nicht sicher sagen. Eine
kreisfreie Stadt, in Baden-Württemberg ein Stadtkreis, ist selbst die untere Behörde. Die Bodendenkmäler in Hessen sind Punkte, die laut Dienst für
ein Gebiet von etwa 300 m stehen. Niedersachsen, Bayern, Mecklenburg-Vorpommern und
Sachsen-Anhalt fehlen noch: Die Lizenz ist dort unklar oder verbietet die Bearbeitung, oder es gibt keinen Dienst
für das ganze Bundesland.

### Naturdenkmale und geschützte Biotope

Naturdenkmale, geschützte Landschaftsbestandteile und gesetzlich geschützte Biotope (§§ 28 bis 30 BNatSchG) stehen
nicht in den Daten des BfN. Die Hinweise nennen sie aus den Diensten der Bundesländer:

| Bundesland | Naturdenkmale | Landschaftsbestandteile | Geschützte Biotope |
|---|---|---|---|
| Berlin | ja | ja | ja, nur die sicher geschützten |
| Brandenburg | ja, Stand 2017 | ja, Stand 2017 | ja |
| Hamburg | ja | – | ja |
| Saarland | ja | – | ja |
| Sachsen | nur Flächen | – | ja |
| Sachsen-Anhalt | ja, ohne Einzelbäume | ja | – |
| Niedersachsen | ja | ja | – |
| Rheinland-Pfalz | ja | ja | – |
| Bayern | ja | ja | – |
| Baden-Württemberg | ja | – | – |
| Schleswig-Holstein | fast nur Kreis Schleswig-Flensburg | Kiel, Lübeck, Plön, Schleswig-Flensburg, Stormarn | – |
| Hessen | – | – | ja, Kartierung 1992 bis 2006 |
| Nordrhein-Westfalen | – | – | ja, ohne Biotoptyp |

Der Abschnitt „Naturdenkmale und andere Schutzobjekte“ nennt Bäume mit ihrer Art und Flächen mit ihrem Anteil;
Biotope desselben Typs stehen in einer Zeile. Liegen geschützte Biotope im Gebiet, sagt ein Hinweis, dass verboten ist,
was sie zerstören oder erheblich beeinträchtigen kann: Posten und Bahnen gehören außerhalb, oder die untere
Naturschutzbehörde wird gefragt. Für Naturdenkmale und geschützte Biotope nennt ein Hinweis die untere
Naturschutzbehörde, außerhalb von Berlin und Hamburg mit dem Kreis aus VG250. Wo die Daten Lücken haben, stehen sie
unter dem Teil des Bundeslandes. In Baden-Württemberg erlaubt die LUBW die Nutzung ihrer Biotope für kommerzielle
Zwecke nur auf Anfrage; sie fehlen deshalb. Schleswig-Holstein meldet seine Naturdenkmale und Landschaftsbestandteile über den INSPIRE-Dienst des Landes; dort stehen bisher nur die der genannten Kreise und Städte, die übrigen kennt die untere Naturschutzbehörde. Mecklenburg-Vorpommern folgt. Die Daten aus Rheinland-Pfalz stehen unter der Open Database License (ODbL) wie die von OpenStreetMap.

### Wasserschutzgebiete und Waldfunktionen

Wasserschutzgebiete mit ihrer Schutzzone kommen aus Baden-Württemberg, Berlin, Brandenburg, Hamburg, Hessen,
Nordrhein-Westfalen, dem Saarland und Schleswig-Holstein, aus Sachsen nur für den Wald. In Baden-Württemberg nennt
jede Zone die zuständige untere Wasserbehörde (ein Landratsamt oder eine Stadt), und der Hinweis nennt sie mit;
die Zonen I und II kommen dort zusammengefasst, weil die LUBW die Zone I nicht veröffentlicht. Für Bayern, Niedersachsen, Bremen,
Mecklenburg-Vorpommern, Rheinland-Pfalz, Sachsen-Anhalt und Sachsen kommen die Trinkwasser- und
Heilquellenschutzgebiete, die die Bundesländer an die Bundesanstalt für Gewässerkunde (BfG) melden, ohne
Schutzzone und mit dem Hinweis der BfG, dass der Bestand nicht überall vollständig ist; in Nordrhein-Westfalen auch die geplanten, mit dem Zusatz „(geplant)“. Waldfunktionen
aus Brandenburg (Naturwald, Totalreservat, nicht betretbare Flächen, Erholungswald), Hamburg (Bannwald,
Erholungswald), Nordrhein-Westfalen (Naturwaldzellen, Wildnisentwicklungsgebiete), dem Saarland
(Naturwaldzellen, Urwald), Sachsen (Erholungswald, Naturwaldzellen, Bodenschutzwald) und Schleswig-Holstein
(Naturwald), jeweils aus offenen Diensten des Bundeslandes. Im Saarland kommen außerdem die
Baudenkmale dazu. Ein
Wasserschutzgebiet bekommt einen Hinweis mit seiner Schutzzone: In den Zonen I und II sind Veranstaltungen
meist ausgeschlossen, in Zone III meist möglich, und die untere Wasserbehörde sagt, was die Verordnung erlaubt.
Sagen die Daten keine Zone, nennt der Hinweis beide Fälle. Erholungswald, Bannwald oder Schutzwald, Naturwald
und gesperrte Waldflächen bekommen je einen Hinweis, wen man fragt oder was man meidet.

### Forstverwaltung

Für eine Veranstaltung im Wald brauchen Sie die Zustimmung der Waldbesitzer. In mehreren Bundesländern ist eine
organisierte Veranstaltung im Wald außerdem der Forstbehörde anzuzeigen oder von ihr zu genehmigen. Sieben
Bundesländer veröffentlichen die Bereiche ihrer Forstdienststellen offen:

| Bundesland | Dienststelle und Einheit | Quelle |
|---|---|---|
| Brandenburg | Forstamt und Revier des Landesbetriebs Forst Brandenburg | Kartendienste des Landesbetriebs (`www.brandenburg-forst.de`) |
| Berlin | Forstamt und Revier der Berliner Forsten | Geoportal Berlin (`gdi.berlin.de`) |
| Hamburg | Revierförsterei | Geoportal Hamburg (`geodienste.hamburg.de`) |
| Nordrhein-Westfalen | Regionalforstamt und Forstbetriebsbezirk des Landesbetriebs Wald und Holz NRW, dazu der Staatswald | zwei Dateien auf `www.opengeodata.nrw.de` |
| Saarland | Revier des SaarForst Landesbetriebs (nur im Staatswald) | Geoportal Saarland (`geoportal.saarland.de`) |
| Sachsen | Forstbezirk und Revier des Staatsbetriebs Sachsenforst (zuständig im Staatswald; für anderen Wald die untere Forstbehörde des Landkreises oder der kreisfreien Stadt) | zwei Kartendienste von Sachsenforst (`www.forsten.sachsen.de`), an Punkten abgefragt |
| Schleswig-Holstein | Revier der Schleswig-Holsteinischen Landesforsten, dazu der Landeswald (nur im Landeswald) | Umweltportal (`umweltgeodienste.schleswig-holstein.de`) |

Der Abschnitt „Forstverwaltung“ nennt jede Dienststelle mit ihrer Einheit und ihrem Anteil am Kartengebiet. Der
Bereich einer Dienststelle kann auch Siedlungen und Felder umfassen; in Brandenburg liegt jedes Kartengebiet in
einem Revier. „Staatswald“ (nur Nordrhein-Westfalen) nennt den Anteil des Kartengebiets, der dem Bundesland
Nordrhein-Westfalen gehört, mit dem Forstamt, das ihn betreut.

Die Hinweise zum Wald und der Abschnitt „Forstverwaltung“ kommen, wenn im Kartengebiet Wald liegt: bei jeder
Waldkarte, bei jeder anderen Karte, sobald OpenStreetMap im Gebiet Wald oder Gehölz (`landuse=forest`,
`natural=wood`) verzeichnet, auch ein kleines Stück, und ebenso, wenn kein OSM-Auszug vorliegt und sich das
nicht sagen lässt. Eine Schulhof- oder Sprintkarte mitten in der Stadt bekommt sie nicht, auch wenn das Gebiet
in einem Revier liegt. Die Hinweise nennen dann die Dienststelle jedes Bereichs, der mehr als den Rand des
Gebiets berührt, mit ihren Revieren oder Bezirken, und sagen, dass die Waldbesitzer zustimmen müssen. In den
anderen Bundesländern, oder wenn der Dienst nicht erreichbar war, bleibt nur der Hinweis auf die Zustimmung der
Waldbesitzer und die Forstbehörde, ohne Dienststelle. Der Staatswald steht bei jeder Kartenart unter den
Hinweisen zu den Eigentümern, sobald er im Gebiet liegt.

In Nordrhein-Westfalen nennt jede Zeile der Bezirksdatei auch Namen, E-Mail-Adresse und Telefonnummern der
Försterin oder des Försters. freemapper übernimmt davon nichts: Es behält nur die Namen des Forstamts und des
Bezirks, auch in `data/permits/`.

### Grenzen

- Das BfN führt die Schutzgebiete der Bundesländer einmal im Jahr zusammen und weist die Daten als „Nicht für
  Planungszwecke geeignet.“ aus. Ein neues oder geändertes Schutzgebiet kann deshalb fehlen. Maßgeblich sind
  die Landesbehörden.
- VG250 ist auf den Maßstab 1:250 000 generalisiert. Eine Gemeinde oder ein Kreis am Rand eines kleinen Gebiets
  kann nur deshalb auftauchen.
- Ein OSM-Schutzgebiet, das als Relation vom Typ `boundary` erfasst ist, kann fehlen. Die Angaben von BfN und
  VG250 betrifft das nicht.
- Berlin und Hamburg sind in VG250 je eine Einheit. Den Bezirk nennen die Hinweise aus dem Geoportal Berlin und
  dem Geoportal Hamburg.
- Laut Geoportal Berlin sind bei den Schutzobjekten nur die amtlichen analogen Karten rechtsverbindlich. Die
  Hinweise geben diesen Satz unter der Tabelle der Quellen wörtlich wieder.
- Eigentümer von Grundstücken stehen nicht in offenen Daten, außer in Berlin für das Bundesland und den Bund. Die Hinweise
  sagen, wie man einen Grundbuchauszug bekommt.
- Forstdienststellen nennen die Hinweise nur in Brandenburg, Berlin, Hamburg, Nordrhein-Westfalen, im Saarland, in
  Sachsen und in Schleswig-Holstein (im Saarland und in Schleswig-Holstein nur für den Staatswald). Sachsen-Anhalt
  und Mecklenburg-Vorpommern haben keinen offenen Dienst mit Flächen, die freemapper lesen darf; ihre
  Forstverwaltungen sind angefragt. Der Dienst von Rheinland-Pfalz weist freemapper ab. Für die übrigen
  Bundesländer fand sich kein offener Dienst.
- Sachsenforst gibt nur für einzelne Punkte Auskunft. freemapper fragt an den Mittelpunkten von bis zu 25 Zellen
  über der Karte (Zellen von mindestens 50 m, ein Schulhof bekommt also nur wenige), das sind bis zu 50 Anfragen.
  Jede Antwort gilt für ihre ganze Zelle: Die Anteile sind geschätzt, und eine kleine Naturwaldzelle oder eine
  innere Wasserschutzzone zwischen zwei Punkten kann fehlen. Das steht unter dem Teil zu Sachsen in den Hinweisen,
  und bei einem leeren Abschnitt schreiben sie, dass an den abgefragten Punkten nichts genannt ist. Die
  Trinkwasserschutzzonen des Dienstes liegen nur im Wald. `permits.json` kennzeichnet so eine Quelle mit
  `"sampled": true`.
- Wem ein Privat- oder Körperschaftswald gehört, steht in keinen offenen Daten.
- Wasserschutzgebiete nennen die Hinweise in allen Bundesländern. Die Gebiete der BfG haben keine Schutzzone; ob
  eine Veranstaltung möglich ist, sagt die untere Wasserbehörde. Denkmale kommen aus elf Bundesländern (siehe
  „Denkmale“).

### Datenquellen und Lizenzen

| Quelle | Dienst | Quellenvermerk in den Hinweisen |
|---|---|---|
| Verwaltungsgebiete 1:250 000 (VG250) des Bundesamts für Kartographie und Geodäsie (BKG) | `sgx.geodatenzentrum.de` | `© BKG (<Jahr>) dl-de/by-2-0, Datenquellen: https://sg.geodatenzentrum.de/web_public/gdz/datenquellen/datenquellen_vg_nuts.pdf` |
| Schutzgebiete in Deutschland des Bundesamts für Naturschutz (BfN) | `geodienste.bfn.de` | `© Bundesamt für Naturschutz (BfN) (<Jahr>), Schutzgebiete in Deutschland; Nutzungsbestimmungen für die Bereitstellung von Geodaten des Bundes (GeoNutzV). Nicht für Planungszwecke geeignet.` |
| OpenStreetMap | Auszug im Zwischenspeicher | `© OpenStreetMap contributors, ODbL` |
| Geoportal Berlin: Bezirksgrenzen, Grünanlagenbestand, Liegenschaftsplan, Denkmale, Schutzobjekte nach Naturschutzrecht, Forstverwaltung (nur in Berlin) | `gdi.berlin.de` | `Für die Nutzung der Daten ist die Datenlizenz Deutschland - Zero - Version 2.0 anzuwenden. Die Lizenz ist über https://www.govdata.de/dl-de/zero-2-0 abrufbar.` |
| Geoportal Hamburg: Bezirksgrenzen, Grünplan, Denkmalschutz, Wald in Hamburg, Waldfunktionen, Wasserschutzgebiete (nur in Hamburg) | `geodienste.hamburg.de` | je Dienst `Datenlizenz Deutschland Namensnennung 2.0, Quellenvermerk: Freie und Hansestadt Hamburg, <Behörde>` mit der Behörde, die der Dienst nennt |
| Umweltportal Schleswig-Holstein: Landeswald mit Revieren, Naturwald, Wasserschutzgebiete (nur in Schleswig-Holstein) | `umweltgeodienste.schleswig-holstein.de` | `Quellenvermerk: LfU SH; Lizenz: Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| LUBW Landesanstalt für Umwelt Baden-Württemberg: Wasserschutzgebietszonen mit der zuständigen Behörde (nur in Baden-Württemberg) | `rips-gdi.lubw.baden-wuerttemberg.de` | `Grundlage: Daten aus dem Umweltinformationssystem (UIS) der LUBW Landesanstalt für Umwelt Baden-Württemberg` (Nutzungsvereinbarung für Daten des UIS) |
| Landesamt für Denkmalpflege Hessen (DenkXweb): Kulturdenkmäler, Gesamtanlagen, Bodendenkmäler (nur in Hessen) | `geodienste.denkx.de` | `Datenlizenz Deutschland – Namensnennung – Version 2.0 (dl-de/by-2-0); Quellenvermerk: Landesamt für Denkmalpflege Hessen (LfDH)` |
| Landesamt für Denkmalpflege Baden-Württemberg: Kulturdenkmale, Gesamtanlagen, archäologische Kulturdenkmale, Grabungsschutzgebiete (nur in Baden-Württemberg) | `owsproxy.lgl-bw.de` | `… mit Angabe der Datenquelle: dl-de/by-2-0: Landesamt für Denkmalpflege im Regierungspräsidium Stuttgart, www.denkmalpflege-bw.de` |
| Landesamt für Denkmalpflege Bremen: Einzeldenkmale, Ensembles (nur in Bremen) | `geodienste.bremen.de` | `Creative Commons Namensnennung (CC-BY), Quellenvermerk: Freie Hansestadt Bremen, Senator für Kultur` |
| Landesamt für Denkmalpflege Sachsen: Kulturdenkmale (nur in Sachsen) | `cardomap3.idu.de` | `Landesamt für Denkmalpflege Sachsen, Creative Commons Namensnennung 3.0 Deutschland (CC BY 3.0 DE)` |
| BLDAM: Baudenkmale, Gartendenkmale, Denkmalbereiche, Bodendenkmale (nur in Brandenburg) | `gis-bldam-brandenburg.de` | `© Denkmaldaten/BLDAM <Jahr>`; Bodendenkmale: `Quelle: © Denkmaldaten/Brandenburgisches Landesamt für Denkmalpflege und Archäologisches Landesmuseum (BLDAM), dl-de/by-2-0` |
| Landesamt für Denkmalpflege Schleswig-Holstein: Denkmalliste, eine Datei für das Bundesland (nur in Schleswig-Holstein) | `opendata.schleswig-holstein.de` | `Landesamt für Denkmalpflege Schleswig-Holstein; Lizenz: Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| Generaldirektion Kulturelles Erbe: Einzeldenkmäler, Denkmalzonen, bauliche Gesamtanlagen (nur in Rheinland-Pfalz) | `www.geoportal.rlp.de` | `Datenlizenz Deutschland – Namensnennung – Version 2.0 (dl-de/by-2-0); Quellenvermerk: GDKE RLP` |
| Land NRW: Denkmäler nach dem Denkmalschutzgesetz, im Aufbau (nur in Nordrhein-Westfalen) | `www.wfs.nrw.de` | `Datenlizenz Deutschland – Zero – Version 2.0 (https://www.govdata.de/dl-de/zero-2-0)` |
| Bundesanstalt für Gewässerkunde (BfG), WasserBLIcK: Trinkwasser- und Heilquellenschutzgebiete (nur in Bayern, Niedersachsen, Bremen, Mecklenburg-Vorpommern, Rheinland-Pfalz, Sachsen-Anhalt und Sachsen) | `geoportal.bafg.de` | `© WasserBLIcK/BfG und Zuständige Behörden der Länder, <Jahr>; Lizenz: Creative Commons Namensnennung – 4.0 International (CC BY 4.0)` |
| Staatsbetrieb Sachsenforst: Forstbezirke und Reviere, Erholungswald, Naturwaldzellen, Bodenschutzwald, Trinkwasserschutzzonen im Wald (nur in Sachsen) | `www.forsten.sachsen.de` | `Datenlizenz Deutschland 2.0 – Namensnennung (dl-de/by-2-0) unter Angabe der Quelle: "Geodaten Sachsenforst"` |
| Geoportal Saarland: Reviere des Staatswalds, Wasserschutzgebiete, Naturwaldzellen, Urwald, Baudenkmale (nur im Saarland) | `geoportal.saarland.de` | `Quellenvermerk: © GDI-SL (<Jahr>); Lizenz: Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| Landesamt für Umwelt Brandenburg: Wasserschutzgebiete (nur in Brandenburg) | `data.geobasis-bb.de` | `Landesamt für Umwelt Brandenburg (LfU), Creative Commons Namensnennung 4.0 International (CC BY 4.0)` |
| Land NRW: Wasserschutzgebiete, festgesetzt und geplant (nur in Nordrhein-Westfalen) | `www.opengeodata.nrw.de` | `Land NRW, Datenlizenz Deutschland – Zero – Version 2.0 (https://www.govdata.de/dl-de/zero-2-0)` |
| HLNUG: Trinkwasser- und Heilquellenschutzgebiete (nur in Hessen) | `geodienste-umwelt.hessen.de` | `Lizenz: Creative Commons BY 4.0 (https://creativecommons.org/licenses/by/4.0/deed.de). Quellenvermerk für Daten: „Darstellung auf der Grundlage von Daten des Hessischen Landesamtes für Naturschutz, Umwelt und Geologie (HLNUG)“.` |
| LINFOS: Naturwaldzellen, Wildnisentwicklungsgebiete (nur in Nordrhein-Westfalen) | `www.wfs.nrw.de` | `Open Data - Dieses Angebot vom Landesamt für Natur, Umwelt und Verbraucherschutz Nordrhein-Westfalen ist lizensiert unter der Datenlizenz Deutschland Namensnennung 2.0 (https://www.govdata.de/dl-de/by-2-0). Datensätze unter dieser Lizenz müssen bei Weiterverwendung mit dem Quellenverweis „Land NRW“ versehen werden.` |
| Landesbetrieb Forst Brandenburg: Forstreviere mit ihrem Forstamt, Waldfunktionen, Naturdenkmale und geschützte Landschaftsbestandteile (nur in Brandenburg) | `www.brandenburg-forst.de` | `Landesbetrieb Forst Brandenburg, Datenlizenz Deutschland – Namensnennung – Version 2.0 (https://www.govdata.de/dl-de/by-2-0)` |
| Wald und Holz NRW: Forstbetriebsbezirke mit ihrem Regionalforstamt, Staatswald (nur in Nordrhein-Westfalen) | `www.opengeodata.nrw.de` | `Landesbetrieb Wald und Holz Nordrhein-Westfalen, Datenlizenz Deutschland – Namensnennung – Version 2.0 (https://www.govdata.de/dl-de/by-2-0)` |

`<Jahr>` ist das Jahr des Abrufs. Das BfN gibt keinen eigenen Quellenvermerk vor; diese Zeile hat freemapper
aus dem Namen des Dienstes, seinen Nutzungsbestimmungen und seinem Zugriffshinweis gebildet. Lassen Sie die
Zeilen stehen, wenn Sie `permits.md` weitergeben.

An die Dienste des Bundes, an die Geoportale Berlin und Hamburg und an den Landesbetrieb Forst Brandenburg sendet
freemapper nur das Rechteck um das Kartengebiet und seine feste Kennung (User-Agent). Von Wald und Holz NRW lädt
es die Dateien für das ganze Bundesland und schneidet sie selbst zu; dorthin geht nur die Kennung. An Sachsenforst
gehen statt des Rechtecks die abgefragten Punkte, an die BfG das Rechteck. Weitere Server fragt es nur, soweit
die Tabelle oben sie nennt, außerhalb Deutschlands die im Abschnitt des Landes genannten. Die Dienste eines Bundeslandes fragt es nur für ein Kartengebiet, das dort
liegt, und nur über die Hosts, die der Adapter dieses Bundeslandes nennt. `adapters
allow-host` gilt für die Dienste des Bundes nicht.

### Hinweise zu Genehmigungen in Polen

Für ein Kartengebiet in Polen kommen die Hinweise aus polnischen Diensten, nicht aus BfN und BKG: den
Naturschutzschichten der Generaldirektion für Umweltschutz (GDOŚ, `sdi.gdos.gov.pl`: Nationalparks,
Landschaftsparks, Naturschutzgebiete, Landschaftsschutzgebiete, Natura 2000, Naturdenkmäler und mehr) und, aus dem
Landesregister der Grenzen (PRG, `mapy.geoportal.gov.pl`), den Forstbezirken der Staatsforsten und den
Verwaltungseinheiten. Der Abschnitt „Verwaltungseinheiten“ steht vorn. Er nennt die Woiwodschaft (województwo), den
Powiat und die Gmina, in denen das Kartengebiet liegt, mit ihrem TERYT-Code und ihrem Anteil am Gebiet; ein Gebiet an
einer Grenze führt jede Einheit auf, die es berührt. Die Hinweise nennen weder Kreis noch Ordnungsamt, weil es sie dort so nicht gibt. Sie sagen, dass die Verwaltung
eines Parks oder Reservats und die Regionaldirektion für Umweltschutz (RDOŚ) meist sagen können, wer zuständig
ist, und dass eine Veranstaltung im Wald meist die Zustimmung des Waldeigentümers braucht. Die Gmina steht dort,
wo das Gesetz sie zur Anlaufstelle macht: Ein Naturdenkmal, eine ökologische Fläche, ein Natur- und
Landschaftskomplex oder eine Dokumentationsstätte legt der Gemeinderat (rada gminy) fest, und sein Beschluss nennt,
wer das Objekt beaufsichtigt und welche Verbote gelten; die Hinweise verweisen deshalb für den Beschluss an das Amt
der Gmina (Naturschutzgesetz, Art. 44). Für eine Veranstaltung auf Straßen sagen sie, dass die Verkehrsgenehmigung
(Straßenverkehrsgesetz, Art. 65, mindestens 30 Tage vorher) bei Powiat- und Gemeindestraßen der Starost erteilt, in
einer Stadt mit Powiat-Rechten der Stadtpräsident, sonst der Marschall der Woiwodschaft oder die GDDKiA, und dass der
Leiter der Gmina (Wójt, Burmistrz, Prezydent miasta) die Gemeindestraßen verwaltet und über die Inanspruchnahme der
Fahrbahn entscheidet (Gesetz über die öffentlichen Straßen, Art. 19 und 40). Land der Gmina verwaltet derselbe
Leiter und vertritt die Gmina (Gemeindeselbstverwaltungsgesetz, Art. 30 und 31); welches Land der Gmina gehört,
wissen die Hinweise nicht und sagen deshalb „falls“. Die Genehmigung für eine Veranstaltung auf einer Straße erteilt
der Wójt nicht, und für ein Naturdenkmal nennt das Naturschutzgesetz keine Genehmigung: Der Beschluss entscheidet.
Liegt das Kartengebiet in mehreren Gminas, nennen die Hinweise jede mit ihrem Flächenanteil und sagen, dass bei jeder der Wójt, Burmistrz oder Stadtpräsident für den Teil in seiner Gmina die Stelle ist. Massenveranstaltungen und Versammlungen bekommen keinen Gmina-Hinweis. Die Denkmale kommen aus dem Register der
unbeweglichen Denkmale des NID (`usluga.zabytek.gov.pl`, eine Anfrage je Kartengebiet): Die Hinweise zählen die
Denkmale im Rechteck um das Kartengebiet und nennen die häufigsten Namen mit ihrer Anzahl (höchstens zehn). Das
Register liefert keine Positionen, deshalb steht dort, dass man auf der Karte nachsehen muss, wo sie liegen. Der
Hinweis nennt die Genehmigung des Woiwodschafts-Denkmalpflegers für Konservierungs-, Restaurierungs- und Bauarbeiten an
einem Denkmal (Denkmalschutzgesetz, Art. 36 Abs. 1) und sagt, dass seit dem 3. Juni 2026 Bauarbeiten im Umfeld und
einige andere Handlungen nur eine Meldung brauchen, der der Konservator binnen 60 Tagen widersprechen kann (Art. 36aa);
einen Lauf nennt das Gesetz nicht. Eine zweite Anfrage fragt das Register der archäologischen Denkmale (Buch C des Registers) genauso ab; der Abschnitt
hat dieselbe Form, und der Hinweis sagt, dass archäologische Forschungen und die Suche mit Metallsonden die
Genehmigung des Konservators brauchen (Art. 36 Abs. 1 Pkt 5 und 12), dass die Genehmigung für die Suche am 1. Januar 2027
entfällt und durch die Zustimmung des Eigentümers plus eine Meldung in der App des Ministeriums ersetzt wird (Art. 36b)
und dass eingetragene Denkmale samt einem Streifen von 10 m dann für solche Suchen gesperrt sind (Art. 36c).
Fundstellen, die nur in der archäologischen Kartei (AZP) stehen und nicht im Register eingetragen sind, sind nicht abgedeckt.
Die Pomniki historii (Denkmäler der Geschichte) fragt eine dritte Anfrage an denselben Host ab; sie haben wahre Positionen, deshalb
unterscheidet der Abschnitt Denkmäler im Kartengebiet von solchen, die nur im Rechteck darum liegen, und nennt die Namen (höchstens zehn je
Liste). In den Daten sind nur die Staatsforsten, kein Privatwald; die Hinweise sagen, dass der
Starost Wald beaufsichtigt, der nicht dem Staatsschatz gehört. Die Hinweistexte hat noch kein Polnischsprecher gelesen. Die Hinweise sind
ein Hinweis, keine Rechtsberatung. `--offline` liest, was ein früherer Lauf gespeichert hat, wie in Deutschland.

### Hinweise zu Genehmigungen in Tschechien

Für ein Kartengebiet in Tschechien stammen die Hinweise aus tschechischen Diensten, nicht von BfN und BKG
(ADR 0201). Die Agentur für Natur- und Landschaftsschutz (AOPK ČR, `gis.nature.cz`) liefert die Schutzgebiete und
Schutzobjekte: Nationalparks (NP), Landschaftsschutzgebiete (CHKO) mit ihren Schutzzonen, nationale
Naturreservate und Naturdenkmale (NPR, NPP), Naturreservate und Naturdenkmale (PR, PP) mit ihren Schutzzonen, die
Natura-2000-Gebiete für Lebensräume (EVL) und für Vögel (PO) und die geschützten Bäume. RÚIAN des ČÚZK
(`ags.cuzk.gov.cz`) liefert die Verwaltungseinheiten: Der Abschnitt „Verwaltungseinheiten“ nennt die Region
(kraj), den Bezirk (okres), die Gemeinde mit erweiterter Zuständigkeit (obec s rozšířenou působností, ORP) und
die Gemeinde (obec), in denen das Kartengebiet liegt, jeweils mit RÚIAN-Code und Anteil; ein Kartengebiet an einer
Grenze führt jede Einheit auf, die es berührt. Das Nationale Denkmalinstitut (NPÚ, `geoportal.npu.cz`) liefert die
Kulturdenkmale und Denkmalgebiete der staatlichen Liste mit ihren Positionen; die Hinweise zählen sie nach Art.
Wo ein Hinweis auf einem Gesetz beruht, nennt er die Vorschrift: In einem Nationalpark sind organisierte
Veranstaltungen außerhalb der von der Naturschutzbehörde bestimmten Orte verboten (Gesetz 114/1992 Sb., § 16
Abs. 1 Buchst. q), in dessen Schutzzone brauchen Massenveranstaltungen die Zustimmung der Behörde (§ 37 Abs. 3
Buchst. d), und in einem nationalen Naturreservat ist das Betreten außerhalb der markierten Wege verboten (§ 29
Buchst. d). Eine gesellschaftliche Massenveranstaltung im Wald, etwa eine sportliche oder kulturelle, braucht die
schriftliche Zustimmung des Waldeigentümers und eine schriftliche Anzeige beim Amt der ORP mindestens 30 Tage
vorher (Gesetz 289/1995 Sb., § 20 Abs. 5). Arbeiten an einem Denkmal oder an einem Grundstück in einem
Denkmalreservat, einer Denkmalzone oder einer Schutzzone brauchen eine Entscheidung oder verbindliche Stellungnahme
des Amts der ORP, bei einem nationalen Denkmal des Kreisamts (Gesetz 20/1987 Sb., § 14 Abs. 1 und 2). Eine
Veranstaltung, die eine Straße besonders nutzt, braucht die Erlaubnis des Straßenverwaltungsamts (Gesetz 13/1997
Sb., § 25 Abs. 1 und 6 Buchst. d, § 40). Die Hinweise nennen dafür die ORP und die Gemeinden des Kartengebiets.
Sie sagen, dass die Gesetze einen Lauf oder einen Posten als solchen nicht nennen, wo das so ist. Die Waldeigentümer
stehen nicht in den Daten (die Dienste des Forstinstituts ÚHÚL antworten mit einem fehlerhaften Zertifikat);
die Hinweise bitten daher, sie zu ermitteln. Die Naturparks (přírodní parky) und die Schutzzonen der Denkmale
sind nicht abgedeckt. Der tschechische Wortlaut der Hinweise wurde von keinem Tschechisch-Sprecher gelesen. Die
Hinweise sind ein Anhaltspunkt, keine Rechtsberatung. `--offline` liest, was ein früherer Lauf gespeichert hat,
wie in Deutschland.

## 13. Regionen und Grenzgebiete

| Bundesland | Daten von | Besonderheiten |
|---|---|---|
| Brandenburg | LGB (auch das vollständige ALKIS), Landeshauptstadt Potsdam (Bäume) | Luftbild, Gelände und nDOM in 1-km-Kacheln; das nDOM ist ein Laser-nDOM mit 20 cm Auflösung; Überdachungen als Kartenobjekte; dazu Zäune, Mauerkanten, Hecken, Denkmäler, Brunnen und Gräben, auf Sprintkarten auch Böschungsoberkanten und Brücken (das Inhaltsprofil bestimmt, was davon auf die Karte kommt, Kapitel 8); in Potsdam die Bäume der Stadtkarte (siehe unten) |
| Berlin | LGB (Raster), Geoportal Berlin (ALKIS, Baumkataster, K5, Straßenbefahrung, Beleuchtung, Brunnen, Gebäudehöhen) | das nDOM wird aus dem Luftbild-Oberflächenmodell berechnet: etwas weicher, ohne dünne Objekte wie Laternen, dafür mit parkenden Autos; dazu Überdachungen als Kartenobjekte, Treppen, Mauern, Zäune, Hecken und Bäume (das Inhaltsprofil bestimmt, was davon auf die Karte kommt, Kapitel 8) und die K5 als Vorlage; die vermessenen Grünstreifen sind aus den Straßenflächen ausgeschnitten, Bordsteine, Geländer, Möblierung, Laternen und Brunnen kommen als Kandidaten, Gebäude tragen ihre Grundrissaktualität (siehe unten) |
| Sachsen | GeoSN | Luftbild aus dem Kartendienst; das nDOM hat nur 1 m Auflösung, Hecken und schmale Mauern sind oft nur angedeutet; unterirdische Bauwerke sind nicht ausfilterbar |
| Sachsen-Anhalt | LVermGeo | Die Karte liegt in UTM-Zone 32 (EPSG:25832), wie alle Daten des Bundeslandes; Luftbild aus dem Kartendienst, Gelände- und Oberflächenmodell mit 1 m; das nDOM ist wie in Sachsen grob |
| Hamburg | LGV | Zone 32 wie Sachsen-Anhalt; Luftbild von 2026, Gelände- und Oberflächenmodell aber von 2022: Neubauten der letzten Jahre fehlen im nDOM |
| Hessen | HVBG | Zone 32; Luftbild im Sommer beflogen (2023 Südwesten, 2024 Norden, 2025 Süden); nDOM = DOM1 − DGM1 mit 1 m aus dem Laserscan (2019 bis 2025 je nach Gegend). In vielen Gegenden wurde der Scan im Winter ohne Laub geflogen, daher können die Kronen von Laubbäumen niedriger erscheinen als im Sommer. Der Scan kann aus einem anderen Jahr stammen als das Luftbild (Frankfurt: Scan 28.02.2023, Luftbild 19.08.2025). Die Höhenmodelle kommen aus dem Downloadcenter, eine Zip-Datei je Gemeinde; freemapper liest nur die nötigen 1-km-Kacheln. Plätze ohne `bez` nur als Kandidaten; Straßenflächen mit Grünstreifen (keine Trennung); Schulflächen heißen „Öffentliche Zwecke“ |
| Schleswig-Holstein | LVermGeo SH | Zone 32; das Bundesland wurde in zwei Hälften beflogen: 2024 (Mai/September, belaubt) und 2025 (März bis Juni: März/April unbelaubt, Mai/Juni belaubt); Norderstedt z. B. am 17.03.2025 unbelaubt. Der Kartendienst bietet keine Zeitwahl. Gelände: DGM1 mit 1 m aus dem Laserscan (Stand je nach Kachel 2005 bis 2025; Norderstedt 10.03.2022). Oberflächenmodell: bildbasiertes bDOM mit 0,2 m (nur Stände 2023 und 2024); das nDOM ist bDOM − DGM1. freemapper lädt dafür ganze Kacheln von je 105 MB (etwa 90 s je Kachel, Teilladen geht nicht), rechnet sie auf 1 m herunter und behält nur diese Kopie. In der Hälfte von 2025 ist das bDOM zwei Jahre älter als das Luftbild: Neubauten können im nDOM fehlen (freemapper warnt). Das Downloadportal schickt eine unvollständige Zertifikatskette; freemapper bringt das fehlende D-TRUST-Zertifikat mit und verwendet es nur für diesen einen Server. Plätze ohne `bez` nur als Kandidaten; Straßenflächen teils ohne Trennung des Grünstreifens; Schulflächen heißen „Öffentliche Zwecke“; die ALKIS-Schreibweisen der LGB gelten. An der Hamburger Grenze liest freemapper ALKIS und OSM-Auszug beider Seiten; die Rasterdaten kommen aus dem Bundesland, in dem die Mitte des Kartengebiets liegt, und die Kacheln aus Schleswig-Holstein reichen bis nach Hamburg hinein |
| Mecklenburg-Vorpommern | LAiV M-V | Zone 33 (EPSG:25833) wie Brandenburg. Das Luftbild kommt aus dem WCS-Dienst „DOP“ (der Kartendienst trägt ein Wasserzeichen) als JPEG und ist eine Farbpalette mit 256 Farben: leicht körnig, aber zum Abzeichnen geeignet. Beflogen 2021 bis 2025, von März bis Oktober, meist belaubt (etwa 23 % im März/April, dann unbelaubt); Rostock z. B. am 14.08.2024. Gelände und Oberfläche: DGM1 und DOM1 mit 1 m aus dem WCS; das nDOM ist DOM1 − DGM1. Die beiden Modelle können aus verschiedenen Jahren stammen (Rostock: DGM1 März 2024, DOM1 August 2024). Die Höhenmodelle haben keine NoData-Werte: freemapper behält nur die Zellen der 2-km-Kacheln des Bundeslandes. Flächen außerhalb (Brandenburg südlich der Kachelkante, offene See außerhalb der Kacheln) bleiben leer; Meer und Bodden innerhalb der Kacheln haben 0 m. ALKIS kommt aus der OGC-API der LGB (wie in Brandenburg), mit WFS als Ersatz; die ALKIS-Schreibweisen der LGB gelten, Schulflächen heißen „Bildung und Wissenschaft“. An der Grenze zu Brandenburg liest freemapper ALKIS und OSM-Auszug beider Seiten; die Rasterdaten kommen aus dem Bundesland, in dem die Mitte des Kartengebiets liegt |
| Nordrhein-Westfalen | Geobasis NRW (Bezirksregierung Köln) | Zone 32 (EPSG:25832) für das ganze Bundesland; das Bundesland reicht weit nach Westen, aber die Karte nutzt nie Zone 33. Das Luftbild kommt aus dem WMS-Dienst, weil die Kacheln nur als JPEG 2000 vorliegen. Beflogen 2022 und 2024 bis 2026, teils unbelaubt, teils belaubt; das Flugdatum gilt je Kachel. Gelände und Oberfläche: DGM1 und DOM1 mit 1 m aus Laserkacheln von 1 km, beide vom selben Flug; Namen und Daten kommen aus der Kachelliste, nicht aus dem Verzeichnis. Der Laserscan pausiert bis Winter 2026/27, der neueste Stand ist Februar 2025; das nDOM ist DOM1 − DGM1. ALKIS aus dem WFS mit den Schreibweisen der LGB und genauerer Nutzungsangabe, Schulgebäude heißen „Allgemein bildende Schule“. OSM aus den Auszügen der fünf Regierungsbezirke (Arnsberg, Detmold, Düsseldorf, Köln, Münster) statt des 917 MB großen Landesauszugs; ein Gebiet an einer Bezirksgrenze liest beide. An der Grenze zu Hessen liest freemapper ALKIS beider Bundesländer; die Rasterdaten kommen aus dem Bundesland, in dem die Mitte des Kartengebiets liegt |
| Niedersachsen | LGLN | Zone 32 (EPSG:25832) für das ganze Bundesland. Das Luftbild kommt aus dem Kartendienst (WMS), Gelände und Oberfläche (DGM1 und DOM1 mit 1 m) kommen aus dem WCS-Dienst. Der WCS-Dienst liefert die Höhenmodelle in Stücken von 2 km. Ein Gebiet von 4 km braucht damit vier Anfragen je Modell und lädt mit dem Luftbild zusammen einige Minuten. Den Datenstand nennt die STAC-Suche des LGLN: das Flugdatum des neuesten Luftbilds und das Datum des neuesten Höhenmodells in der Mitte des Kartengebiets. Beflogen 2024 bis 2026, zu drei Vierteln im Frühjahr (Februar bis April, unbelaubt), sonst von Mai bis Oktober (belaubt). freemapper meldet mit dem Flugdatum, ob die Bäume belaubt waren; Hannover-Südstadt z. B. wurde am 06.03.2025 unbelaubt beflogen. Das nDOM ist DOM1 − DGM1 aus dem Laserscan, beide Modelle vom selben Flug. Der Scan stammt meist von 2016 oder 2017 (an der Küste, an Elbe und Weser von 2025) und ist damit oft 5 bis 9 Jahre älter als das Luftbild (Hannover-Südstadt: Scan 18.04.2016). Ist das DOM1 mehr als zwei Jahre älter, warnt freemapper mit beiden Daten, denn Neubauten und junge Bäume können im nDOM fehlen. ALKIS aus dem WFS mit den Schreibweisen der LGB; Tiefgaragen erkennt freemapper an ihrer Lage unter der Erdoberfläche; Plätze ohne `bez` nur als Kandidaten; Schulgebäude heißen „Allgemein bildende Schule“, Schulflächen „Bildung und Wissenschaft“. Bremen und Bremerhaven sind ein eigenes Bundesland (unten). Reicht ein Gebiet aus Niedersachsen nach Bremen hinein, ist das Luftbild dort weiß; Gebäude und Nutzung kommen dort aus dem Bremer Kataster. An der Bremer und der Hamburger Grenze liest freemapper ALKIS und OSM-Auszug beider Seiten; die Rasterdaten kommen aus dem Bundesland, in dem die Mitte des Kartengebiets liegt |
| Rheinland-Pfalz | LVermGeo RP | Zone 32 (EPSG:25832) für das ganze Bundesland. Das Luftbild kommt aus dem Kartendienst (WMS), denn die Kacheln gibt es nur als JPEG 2000 mit 105 bis 155 MB je 2-km-Block. Der Dienst endet an der Grenze des Bundeslandes, dahinter ist das Luftbild weiß. Ein Bildflugdatum nennt der Dienst nicht, nur je Block ein Erstellungsdatum. freemapper nimmt es als Flugdatum, denn alle diese Daten liegen zwischen Mai und September, gehäuft an aufeinanderfolgenden Tagen, und die Bilder zeigen belaubte Bäume. Im Projekteintrag steht deshalb „Aktualität (Erstellung)“ beim Datum, in den Meldungen `date of creation`. Beflogen 2022 bis 2025, alle zwei Jahre, immer im Sommer und damit belaubt; das Görres-Gymnasium in Koblenz z. B. am 25.08.2025. Gelände und Oberfläche: DGM1 und DOM1 mit 1 m aus Laserkacheln von 1 km, beide vom selben Flug. Gescannt wurde 2022 bis 2025, jeweils von Februar bis April ohne Laub. Der Dateiname jeder Kachel enthält das Jahr des Scans. freemapper liest es aus der Befliegungsübersicht `Laserbefliegung` des LVermGeo RP, die je Kachel die Flugtage nennt; der letzte Flugtag ist das Datum im Projekteintrag (Koblenz: 06.04.2024). 14 Kacheln nördlich von Trier haben dort kein Flugjahr (Stand November 2026). Für sie liest freemapper die Metalink-Datei des Bundeslandes (etwa 11 MB je Modell), aber nur, wenn das Gebiet eine solche Kachel enthält. freemapper behält die Datei und nutzt sie online 30 Tage lang weiter; danach lädt es sie neu. Offline nutzt es die gespeicherte Datei in jedem Alter. Bleibt eine Kachel ohne Namen, bleibt sie leer, und freemapper sagt, warum. Antwortet der Server für eine Kachel der Übersicht mit 404, meldet freemapper sie als fehlend und fragt erst nach 30 Tagen wieder. Die Größenschätzung rechnet mit 1,5 MB je DGM1- und 3 MB je DOM1-Kachel und zählt die Metalink-Datei mit, wenn sie nötig ist. Das nDOM ist DOM1 − DGM1. Scan und Luftbild liegen höchstens drei Jahre auseinander, in einem Viertel der Kacheln ist der Scan sogar neuer. Weil der Scan ohne Laub geflogen wurde, können die Kronen von Laubbäumen im nDOM niedriger erscheinen als im Luftbild. ALKIS aus dem WFS mit den Schreibweisen der LGB; die Nutzung hat genauere Unterarten, z. B. Wohnbaufläche „Offen“ und „Geschlossen“. Tiefgaragen erkennt freemapper an ihrer Lage unter der Erdoberfläche; Plätze ohne `bez` nur als Kandidaten; hat ein Gebäude mehrere Namen, stehen sie mit `;` verbunden in einem Feld. Schulgebäude heißen „Allgemein bildende Schule“, Schulflächen „Bildung und Wissenschaft“. An der Grenze zu Hessen (Mainz und Wiesbaden) liest freemapper ALKIS und OSM-Auszug beider Bundesländer; Wiesbaden und Mainz-Kastel gehören zu Hessen und fehlen im OSM-Auszug Rheinland-Pfalz. Die Rasterdaten kommen aus dem Bundesland, in dem die Mitte des Kartengebiets liegt. Liegt sie in Mainz, ist das Luftbild jenseits des Rheins weiß, die Höhenmodelle reichen aber hinüber |
| Saarland | LVGL | Zone 32 (EPSG:25832) für das ganze Bundesland. Das Luftbild (Befliegung 2025) kommt aus dem Kartendienst (WMS); als Flugdatum gilt das Datum, das der Dienst je 2-km-Block als „Aktualisierung“ nennt. Gelände und Oberfläche: DGM1 und DOM1 mit 1 m aus dem Laserscan von 2025. Das LVGL stellt sie als sechs Archive je Landkreis bereit (0,6 bis 1,3 GB); freemapper liest daraus nur die 1-km-Kacheln des Gebiets, je etwa 2 MB, und hebt sie im Cache auf. Jenseits der Landesgrenze bleiben die Vorlagen leer. Das Kataster kommt aus dem Dienst „ALKIS Vereinfacht“ des Geoportals Saarland. Die kostenpflichtigen Produkte des LVGL (bDOM20, DOM025, ältere Luftbilder) verwendet freemapper nicht. |
| Baden-Württemberg | LGL | Zone 32 (EPSG:25832) für das ganze Bundesland. Das Luftbild kommt aus dem Kartendienst (WMS); das Flugdatum nennt ein zweiter Dienst je 1-km-Kachel, und es gilt das der Kachel in der Mitte des Gebiets. Der Kartendienst endet an der Landesgrenze, dahinter ist das Luftbild weiß. Gelände: DGM1 mit 1 m aus dem Laserscan. Oberfläche: das nDOM1 des LGL, die Höhe über dem Gelände, berechnet aus den Luftbildern eines Sommerflugs. Es zeigt die Bäume belaubt und stammt meist vom selben Flug wie das Luftbild oder vom Flug davor. Das LGL stellt beide Modelle als Archive je 2-km-Block bereit; freemapper liest daraus nur die 1-km-Kacheln des Gebiets, je etwa 3,5 MB, und hebt sie im Cache auf. Fehlt dem nDOM1 eine Kachel, bleibt die nDOM-Vorlage dort leer, und freemapper nennt die Kachel. Das Kataster kommt aus dem ALKIS-Dienst des LGL. Er kennt nur ganze Gebäude, also keine Überdachungen und Durchfahrten aus dem Kataster, und keine eigene Klasse für das Grün neben der Straße: Straßenflächen schließen es ein. OSM kommt aus den Auszügen der vier Regierungsbezirke. |
| Bremen | Landesamt GeoInformation Bremen (auch das vollständige ALKIS) | Zone 32 (EPSG:25832) für das ganze Bundesland, also für Bremen und Bremerhaven. Das Luftbild kommt aus dem Kartendienst (WMS), der je Bildflug und Stadt eine Ebene hat; freemapper nimmt für jede Stadt den neuesten Farbflug (2025 in beiden Städten, 10 cm). Der Dienst nennt nur das Jahr des Flugs; im Projekteintrag steht deshalb „Bildflugjahr“ beim Datum. Gelände und Oberfläche: DGM1 und DOM1 mit 1 m aus den Laserscans von 2017 (Bremen) und 2015 (Bremerhaven), ohne Laub geflogen. Sie sind acht bis zehn Jahre älter als das Luftbild, und freemapper warnt bei jedem Laden: Neubauten und junge Bäume fehlen im nDOM, abgerissene Gebäude stehen noch darin. Das Landesamt stellt die Modelle als ein Archiv je Stadt bereit (0,3 bis 1,2 GB); freemapper liest daraus nur die 1-km-Kacheln des Gebiets, je etwa 3,5 MB, und hebt sie im Cache auf. Drei der vier Archive schreiben die Höhen auf ganze Meter statt auf die Zellmitten; die Modelle liegen dadurch einen halben Meter nach Nordosten versetzt. Die Archive enthalten keine Kacheln aus Niedersachsen: Reicht die Karte über die Landesgrenze, etwa von Huchting nach Stuhr, ist das Luftbild dort weiß, und die Vorlagen bleiben leer. freemapper warnt beim Laden. Bremen hat kein vereinfachtes ALKIS. freemapper liest das vollständige ALKIS, das das LGLN in Niedersachsen für Bremen betreibt, und formt daraus Gebäude, Bauteile, Überdachungen und Nutzung mit denselben Bezeichnungen wie in den anderen Bundesländern. Das sind eine Anfrage je Nutzungsart und damit etwa 30 Anfragen je Karte. Plätze ohne Funktion nur als Kandidaten. Aus demselben Dienst kommen die vermessenen Linien des vollständigen ALKIS wie in Brandenburg (unten), in Bremen vor allem Treppen, Rampen, Stützmauern, Denkmäler, Böschungsoberkanten und Brücken. Die Gebietsseite zeigt das Luftbild nur für die Stadt Bremen, nicht für Bremerhaven; die Karte bekommt es in beiden Städten. |
| Bayern | Bayerische Vermessungsverwaltung (LDBV) | Zone 32 (EPSG:25832) für das ganze Bundesland, auch östlich von 12° O (Regensburg, Passau). Das Luftbild kommt aus dem Kartendienst (WMS, DOP20) mit dem Datum des Bildflugs. Gelände: DGM1 mit 1 m als 1-km-Kacheln, je etwa 2,8 MB; die Kacheln tragen kein Datum. Oberfläche: Ein Oberflächenmodell mit 1 m gibt es nicht. freemapper nimmt das DOM20 (20 cm, berechnet aus den Luftbildern des Bildflugs, 32 bis 56 MB je km²). Es liest nur die 51-m-Blöcke, die das Kartengebiet braucht, verkleinert sie auf 1 m und hebt nur die verkleinerte Kachel auf; eine spätere Karte in derselben Kachel liest nur die Blöcke, die noch fehlen (ADR 0141). Ihr Datum ist das des Bildflugs. Bayern hat für sein Kataster keinen Dienst, nur Dateien. Die Gebäude liest freemapper aus den LoD2-Kacheln, einer Datei je 2-km-Quadrat: auf dem Land etwa 3 MB, in der Regensburger Altstadt 60 bis 110 MB, im Zentrum von München 160 MB. Daraus kommen Gebäude und Überdachungen; Brücken und Mauern in LoD2 lässt freemapper weg. Die Daten nennen keine Lage zur Erdoberfläche. Was LoD2 von einer Tiefgarage führt, steht über dem Boden, und freemapper zeichnet es als Gebäude. Die Nutzung kommt aus der Datei des Landkreises oder der kreisfreien Stadt (2 bis 13 MB); liegt das Gebiet näher als 500 m an einer Kreisgrenze, lädt freemapper beide Dateien. Alle Dateien liegen danach im Cache. Bei jedem Laden fragt freemapper den Server, ob eine Datei neuer ist, und lädt sie nur dann erneut. Treppen, Stützmauern und Böschungen aus dem Kataster gibt es in Bayern nicht. Quellen, Höhlen, Türme, Brunnen, Denkmäler, Zäune und auf Waldkarten fehlende Wege kommen als Kandidaten aus dem Landschaftsmodell (ATKIS Basis-DLM, weiter unten in diesem Kapitel). Bewuchs aus Laserpunktwolken gibt es auf Wunsch (Kapitel 8). OSM kommt aus den Auszügen der sieben Regierungsbezirke. |
| Thüringen | Landesvermessung Thüringen (TLBG) | Zone 32 (EPSG:25832). Gelände (DGM1) und Oberflächenmodell (DOM1) in 1 m aus den Kachelarchiven des Landes: je Kachel aus der Befliegung 2020 bis 2025, wo es sie gibt, sonst aus der von 2014 bis 2019; das Oberflächenmodell stammt aus derselben Befliegung wie das Gelände. Eine Karte mit Kacheln beider Befliegungen sagt das in einer Warnung, die die Kacheln der älteren nennt. Eine Kachel mit 5 bis 8 MB je Modell, ein Gebiet von 2 km × 2 km lädt also etwa 40 bis 60 MB. Luftbild und Vorlagen jenseits der Landesgrenze leer. |

**Überdachungen und Durchfahrten.** ALKIS führt Überdachungen und Carports als Bauwerke neben
den Gebäuden, Durchfahrten und Arkaden als Bauteile. freemapper liest sie aus den Gebäuden, die es ohnehin
lädt, ohne zusätzlichen Download. Überdachungen und Carports werden Kartenobjekte (522) auf beiden
Kartenarten, an den Gebäuden abgeschnitten wie in Berlin. Durchfahrten und Arkaden (522) kommen im Standardprofil auch auf die
Karte, mit `safe` in die Kandidaten; das Gebäude bleibt ganz. Unterirdische lässt freemapper weg. Datenstand ist das Datum des ALKIS-Objekts. Sachsen,
Sachsen-Anhalt und Baden-Württemberg führen in diesen Daten keine Überdachungen und Durchfahrten, Karten dort bekommen also
keine. Berlin nimmt sie aus seinen eigenen Ebenen (unten). Eine vorhandene Karte bekommt die Überdachungen
erst mit `run --force`.

**Brandenburg und Bremen: vollständiges ALKIS; Potsdamer Bäume.** In Brandenburg liest freemapper zusätzlich das
vollständige ALKIS aus dem NAS-Dienst der LGB (dl-de/by-2-0), in Bremen aus dem Dienst, aus dem dort auch
Gebäude und Nutzung kommen (CC BY 4.0). Es enthält, was dem vereinfachten ALKIS fehlt:
vermessene Mauern und Mauerkanten, Zäune, Hecken, Denkmäler, Brunnen, Gräben und Bäche, auf Sprintkarten auch
Böschungsoberkanten und Brücken. Daraus werden Mauern 515, Zäune 518, Hecken 410.1, Denkmäler 526,
Brunnen 311, Gräben 306, Bäche 305, Böschungsoberkanten 104 und Brücken 501.5; ob sie in die Karte kommen oder
Kandidaten bleiben, entscheidet das Inhaltsprofil (Kapitel 8). Das Symbol wählt der Code im Kataster, nie die Höhe. Die Ebenen liegen in `data/alkis-nas/`, etwa 1 MB je km². Im Park Sanssouci (0,74 km²
mit Puffer) enthalten die sechs Ebenen 780, 146, 315, 4, 1 und 0 Objekte in 0,6 MB.
Jedes dieser Objekte trägt `freemapper:source=alkis-nas/<Ebene>` und `freemapper:alkis` mit der Bezeichnung des
Katasters, z. B. `Mauerkante, rechts`. Sein Datenstand ist das Datum, seit dem die Objektversion im Kataster
steht (`beginnt`). Zwei Kanten einer Mauer, die auf dem Papier näher als 0,55 mm liegen, werden eine Linie 515
in der Mitte (Kapitel 9). Überdachungen und Bauteile nimmt freemapper nur aus dem vereinfachten ALKIS, damit sie
nicht doppelt erscheinen. Treppen, Stützmauern und Einzelbäume führt Brandenburg im vollständigen ALKIS
nicht. Bremen führt Treppen mit ihren Unterkanten und Stützmauern, in der Innenstadt aber weder Hecken noch
Einzelbäume; in der Bremer Altstadt (0,7 km² mit Puffer) kommen 64 Treppen, 13 Stützmauern, 13 Denkmäler,
16 Böschungsoberkanten und 4 Brücken daraus. Schickt der Dienst mehr Objekte, als er in einer Antwort erlaubt, teilt freemapper das Gebiet in
Viertel, höchstens vier Stufen tief.

**Hessen: vollständiges ALKIS und Landschaftsmodell.** Hessen bietet beides bei der HVBG an (dl-de/zero-2-0), und
freemapper liest beides. Das vollständige ALKIS enthält vermessene Treppen: In der Marburger Oberstadt kommen 54
direkt auf die Karte, mit dem Inhaltsprofil `balanced`. Das Landschaftsmodell ergänzt Kandidaten wie in Bayern: in
Marburg 4 benannte Bäume, 3 kleine Wasserläufe, einen Damm und eine Mauer, am Feldberg einen Felsen, eine Quelle und
einen Wasserlauf.

**Nordrhein-Westfalen und Niedersachsen: vollständiges ALKIS.** Beide bieten auch ihr vollständiges ALKIS an
(Geobasis NRW, dl-de/zero-2-0; LGLN, CC BY 4.0), Niedersachsen mit höchstens 10 000 Objekten je Anfrage. In
Nordrhein-Westfalen enthält es viel: In der Monschauer Altstadt kommen 25 Mauern und Stützmauern, 33
Böschungsoberkanten, 14 Treppen, 15 Brücken, 17 Mauern an der Rur und 13 Einzelbäume direkt auf die Karte, im
Siebengebirge 90 Böschungsoberkanten und rund 30 Mauern und Treppen; OpenStreetMap-Linien und -Bäume, die sie
doppeln, entfallen. Niedersachsen verzeichnet weniger: in Herrenhausen 4 Brücken und einen Brunnen, in Bad Harzburg
12 Brücken, eine Mauer und eine Böschungsoberkante.

**Schleswig-Holstein: Landschaftsmodell.** Auch das LVermGeo SH bietet sein Landschaftsmodell an (CC BY 4.0), mit
höchstens 10 000 Objekten je Anfrage. In den Hüttener Bergen ergänzt es 48 Wälle (105), einen Wasserlauf und
4 Fahrwege; die Böschungen, die das Geländemodell an diesen Wällen findet, entfallen. In Lübeck
ergänzt es einen Wasserlauf.

**Mecklenburg-Vorpommern: vollständiges ALKIS und Landschaftsmodell.** Das LAiV M-V bietet beide an (CC BY 4.0),
jeweils mit höchstens 10 000 Objekten je Anfrage. Das vollständige ALKIS verzeichnet viele Treppen: In der Wismarer
Altstadt kommen 630 auf die Karte, meist kurze Stufen vor den Haustüren, dazu 138 Mauern und 2 Brücken;
OpenStreetMap-Mauern, die sie doppeln, entfallen. Das Landschaftsmodell ergänzt dort 6 Bäume, 2 Wasserläufe und ein
Bauwerk als Kandidaten, in der Granitz 5 Wege.

**Rheinland-Pfalz: Landschaftsmodell.** Das LVermGeo RP bietet kein vollständiges ALKIS an, aber sein
Landschaftsmodell (dl-de/by-2-0), und zwar im Shape-Schema der AdV statt als NAS. freemapper liest es mit und
behandelt es wie in den anderen Bundesländern: Seine Objekte bleiben Kandidaten. In Cochem ergänzt es 19 Denkmäler
und Wegkreuze, 2 Wasserläufe und einen Brunnen, bei Dahn einen Felsen, 3 Wasserläufe und auf der Waldkarte 6 Wege
und Fahrwege.

**Saarland: Forstwegenetz.** Die Forstverwaltung des Saarlandes bietet ihr Wegenetz an (CC BY 4.0, Quelle GDI-SL).
Auf einer Waldkarte liest freemapper die Hauptwege, Nebenwege, Waldwege und Fußwege und behandelt sie wie das
Landschaftsmodell anderer Bundesländer: Sie bleiben Kandidaten, und zwar nur dort, wo OpenStreetMap im Umkreis von
10 m keinen Weg hat. Hauptwege und Nebenwege für Lkw werden Fahrwege (504), Waldwege für Pkw Fußwege (505), Fußwege
kleine Wege (506). Maschinenwege und Rückegassen sind keine Wege; freemapper lässt sie weg, damit keine Gasse auf der
Karte wie ein Weg aussieht. Die Laserpunkte der Klasse 14, die wie Drähte von Leitungen aussehen, zählen nicht als
hohe Vegetation.

**Hamburg: Straßenbaumkataster.** Hamburg bietet seine Straßenbäume mit Gattung, Art und Kronendurchmesser an
(dl-de/by-2-0). freemapper holt sie wie die Bäume in Potsdam; auf Sprint- und Schulhofkarten werden sie zu
Einzelbäumen, mit einer Krone ab 10 m als 417, sonst als 418. In Blankenese kommen so 13
Straßenbäume auf die Karte und 4 zu den Kandidaten; die OpenStreetMap-Bäume an denselben Stellen entfallen. Ein
Erfassungsdatum hat das Kataster nicht, als Stand gilt das Abrufdatum. Bäume in Parks und im Hafen fehlen darin.

**Hamburg: Feinkartierung.** Der LGV vermisst die Haupt- und Bezirksstraßen und die öffentlichen Grünanlagen im
Detail (Feinkartierung Straße, dl-de/by-2-0; Feinkartierung Grün, dl-de/zero-2-0). freemapper holt daraus für
Sprint- und Schulhofkarten Geländer, Zäune, Handläufe, Mauern, Bordsteine, Treppen und Stadtmobiliar. Mit dem
Inhaltsprofil `balanced` kommen Geländer, Zäune, Mauern, Bordsteine und Treppen direkt auf die Karte; Poller,
Bänke und Leuchten werden Kandidaten, auf der Sprintkarte als mögliche Postenstandorte (531); steht an derselben Stelle ein
OSM-Punkt (bis 2 m bei Pollern und Bänken, bis 5 m bei Leuchten), gilt der Punkt der Feinkartierung. Treppenflächen
werden zu Treppen, die Laufrichtung kommt aus dem Geländemodell. In Blankenese bringt das 155 Geländer und Zäune,
15 Mauern, 36 Bordsteine und 352 Treppenlinien aus 102 Treppenflächen auf die Karte; die OpenStreetMap-Treppen
an denselben Stellen entfallen (110 auf 40). Dazu kommen 96 Postenstandorte als Kandidaten. Grünstreifen, Sträucher,
Hecken und Wildwuchs im Straßenraum werden in der Grundkarte Kandidaten (401, 406, 407, 410) und kommen in der
Trainingskarte direkt mit; in Blankenese sind das 56 Flächen. Die Pflasterarten und wassergebundenen Decken bleiben
draußen, denn die Straße ist auf der Karte schon befestigte Fläche.

**Lübeck: Baumkataster.** Die Hansestadt Lübeck veröffentlicht ihr Baumkataster als eine CSV-Datei für die ganze
Stadt (CC0, 8 MB). freemapper lädt sie bei jedem Abruf ganz und behält die Bäume des Kartengebiets; leere
Pflanzstellen (`Fehlplatz`) entfallen. Kronendurchmesser und Erfassungsdatum fehlen, also wird jeder Baum ein 418
und das Abrufdatum gilt als Stand. In der Altstadt kommen 384 Bäume auf die Karte und 43 zu den Kandidaten, vor
allem Linden und Ahorne in Reihen an den Straßen; die OpenStreetMap-Bäume an denselben Stellen entfallen (78 auf
25).

**Leipzig, Frankfurt (Oder), Kiel und Norderstedt: Baumkataster.** Diese vier Städte bieten ihre Bäume über einen
WFS an, mit Gattung oder Art und Kronendurchmesser (Leipzig, Frankfurt (Oder) und Norderstedt dl-de/by-2-0, Kiel
CC BY 4.0). freemapper holt sie für ein Kartengebiet in der Stadt wie die anderen Baumkataster; ab 10 m Krone wird
ein Baum ein 417. Leipzig führt gefällte Bäume mit ihrem Fälldatum weiter, die entfallen. Ein Erfassungsdatum
haben die vier nicht, als Stand gilt das Abrufdatum. Dresdens Baumkataster fehlt: Sein WFS liefert kein GeoJSON.

**Köln, Dortmund und Frankfurt am Main: Baumkataster.** Auch diese drei Städte veröffentlichen ihre Bäume mit
Kronendurchmesser: Köln über einen WFS, Dortmund als OpenDataSoft-Export und Frankfurt am Main als CSV-Datei
(17,5 MB, bei jedem Abruf ganz geladen). Köln und Dortmund unter dl-de/zero-2-0, Frankfurt unter dl-de/by-2-0.

In Bayern hat das Kataster keinen Dienst. Dort fragt freemapper stattdessen das Landschaftsmodell der
Vermessungsverwaltung ab, das ATKIS Basis-DLM (CC BY 4.0). Es ist für den Maßstab 1:25 000 gemacht und etwa 3 m
genau. freemapper nimmt daraus Höhleneingänge (203), Quellen (312), benannte Felsen (205), frei stehende Türme
(524, 525), Denkmäler und Wegkreuze (526), Brunnen (311), Zäune (518), Dämme und Wälle (105), kleine Wasserläufe
(305) und benannte Bäume (418), auf Waldkarten auch Wege und Fahrwege (504 bis 507). Diese Objekte bleiben in
jedem Profil außer `full` Kandidaten. Hat eine andere Quelle dasselbe Objekt, entfällt das aus dem
Landschaftsmodell: ein Punkt, wenn ein Punkt mit demselben Symbol höchstens 15 m entfernt liegt (ein Baum neben
einem Baum, ob groß oder klein, und ein Turm neben einem Turm), eine Linie, wenn
sie zu mindestens 80 % ihrer Länge höchstens 10 m neben einer Linie derselben Art verläuft. Bei Wegen zählt jede
Wegklasse als dieselbe Art. Ein Weg bleibt oder entfällt dabei als Ganzes. Das Objekt, das bleibt, nennt das
entfallene in `freemapper:also`. Die Ebenen liegen als `dlm-…` ebenfalls in `data/alkis-nas/`; ihre Objekte
tragen `freemapper:source=atkis-dlm/<Ebene>`. Am Schmausenbuck bleiben von 152 Objekten 14 als Kandidaten,
darunter 6 Wege, die OpenStreetMap fehlen; in der Regensburger Altstadt von 35 Objekten 8. Kirchtürme, Stadttore,
Kanäle, Stromleitungen und Flächen nimmt freemapper nicht.

Sachsen-Anhalt hat nur das vereinfachte ALKIS, und freemapper fragt sein Landschaftsmodell auf dieselbe Weise ab
(© GeoBasis-DE / LVermGeo ST, dl-de/by-2-0). Dort sind die meisten Felsen Linien: freemapper bietet sie als
Felswand-Kandidaten an (201), deren Striche nach dem Geländemodell bergab zeigen wie bei den anderen
Felswand-Kandidaten. Im Bodetal sind das 27 Felswände und 20 Felsen, 3 Dämme, eine Quelle, ein Denkmal und 11 Wege,
die OpenStreetMap fehlen; in Quedlinburg 7 kleine Wasserläufe.

Liegt eine OSM-Linie (Zaun, Mauer, Hecke, Bach oder Graben) zu mindestens 80 % ihrer Länge höchstens 1,5 m
neben einer Linie des vollständigen ALKIS mit demselben Symbol, lässt freemapper die OSM-Linie weg, wie in
Berlin. Die Reihenfolge ist in jedem Bundesland dieselbe: Register vor ALKIS vor Straßenbefahrung vor OSM.

In und um Potsdam lädt freemapper die Bäume der Stadtkarte (dl-de/zero-2-0). Sie liegen in `data/trees/`; die
Größenschätzung rechnet 1 MB je km². Die Daten kennen keine Krone, deshalb wird jeder Baum ein Punkt 418; mit `safe` bleibt er Kandidat, mit
`balanced` kommt er in die Karte.
Baumstümpfe fallen weg. Jeder Baum trägt sein eigenes Aufnahmedatum als Datenstand, von 1993 bis 2026, und
seine Art in `freemapper:baum`, z. B. `Laubbaum`. Ein OSM-Baum weniger als 2 m neben einem Potsdamer Baum fällt
weg. Ein Berliner Gebiet fragt dort nichts ab, auch innerhalb der Ausdehnung der Potsdamer Daten. Im Park
Sanssouci lädt freemapper 1964 Bäume; 1646 davon liegen im Kartengebiet mit Puffer. Im Beispiel bleiben 773 als
Punkte, die übrigen liegen in Baumgruppenflächen oder fallen beim Ausdünnen weg. Reicht der Platz auf dem Datenträger nicht, lässt freemapper das vollständige ALKIS und die
Bäume zusammen weg. Die gespeicherten bleiben dann. Eine Antwort über 256 MB bricht freemapper beim Lesen ab.

**Berlin: Bauwerke, Bäume und die K5.** Berührt ein Kartengebiet Berlin, lädt freemapper sechs weitere
Ebenen des Geoportals Berlin (dl-de/zero-2-0): die ALKIS-Bauwerke als Flächen und als Linien, die
Böschungskanten (nur für Sprintkarten), die Hecken und die Straßen- und Anlagenbäume. Sie liegen in
`data/berlin/`. Daraus entstehen:

- Überdachungen und Carports als Kartenobjekte (522) auf beiden Kartenarten. Liegt eine Überdachung zu 90 %
  oder mehr in einem Gebäude, lässt freemapper sie weg. Eine vorhandene Karte bekommt die Überdachungen erst
  mit `run --force`.
- Kandidaten: Treppen (532.6 bis 532.9) mit der Laufrichtung aus dem Geländemodell, Mauern (515),
  Stützmauern (513.2), Zäune (518), Hecken (410.1), Durchfahrten und Arkaden (522) und Denkmäler (526); auf
  Sprintkarten auch Brücken (501.5) und Böschungsoberkanten (104). Das Symbol hängt allein von der
  ALKIS-Bezeichnung ab.
- Bäume aus dem Baumkataster: 417 ab 10 m Kronendurchmesser, sonst 418. Steht ein OSM-Baum weniger als 2 m
  neben einem Katasterbaum, lässt freemapper den OSM-Baum weg.
- Zäune, Mauern, Stützmauern und Hecken stehen oft in ALKIS und in OSM. Liegt eine OSM-Linie zu mindestens 80 %
  ihrer Länge höchstens 1,5 m neben einer ALKIS-Linie mit demselben Symbol, lässt freemapper die OSM-Linie weg.
  Die ALKIS-Linie nennt sie im Tag `freemapper:also`, z. B. `osm/way/123`. Linien mit verschiedenen Symbolen
  für dasselbe Objekt kürzt freemapper danach (Kapitel 9, überlappende Mauern, Zäune und Hecken).

Das Treppensymbol wählt freemapper nach der Breite der Treppe auf dem Papier. Auf Sprintkarten wird eine Treppe ab
3,5 m Breite 532.9, auf Schulhofkarten schon ab etwa 1,1 m. Fast jede Schulhoftreppe ist also 532.9. Ist eine
Treppe breiter als dreimal 532.9 (auf Sprintkarten 12 m), werden daraus parallele Linien 532.9.

Die `Freitreppe`-Linien der ALKIS-Bauwerke sind Stufenkanten. freemapper fasst parallele Kanten mit höchstens 2 m
Abstand, die sich der Länge nach überlappen, zu einer Treppe zusammen. Doppelte Kanten zählen einmal. Die Treppe
läuft quer zu den Kanten, ist so breit, wie die Kanten lang sind, und so lang wie die ganze Folge. Eine einzelne
Kante ergibt keine Treppe.

Jeder Kandidat nennt seine Herkunft in den Objekt-Tags: `freemapper:source=geoportal-berlin/<Ebene>`,
`freemapper:alkis` mit der ALKIS-Bezeichnung (z. B. `Mauerkante, rechts`), bei Bäumen `freemapper:baum` mit
Art und Krone. Die Ebenen haben kein eigenes Datum. Als Datenstand (`freemapper:currency`) steht deshalb das
Datum des Ladens da. Bordsteine aus ALKIS übernimmt freemapper nicht, die der Straßenbefahrung schon.

**Berlin: Straßenbefahrung, Register und Gebäudedaten.** Dazu lädt freemapper die Straßenbefahrung, das
Beleuchtungskataster, die Register der Zier- und der Trinkwasserbrunnen und die Gebäudehöhen 2022 aus
dem Umweltatlas, alle unter dl-de/zero-2-0. Zusammen sind das im Stadtzentrum etwa 6,5 MB je km² mehr (am
Viktoriapark 6,4 MB). Die Straßenbefahrung hat den öffentlichen Straßenraum Berlins 2014 bis 2016 vermessen.
Eine neuere gibt es nicht, die Daten sind also rund zehn Jahre alt. Deshalb ersetzt sie ALKIS nie. Bis auf den
Grünausschnitt liefert sie nur Kandidaten. Aus diesen Ebenen entstehen:

- Auf Sprintkarten: freemapper schneidet die vermessenen Grünstreifen aus den befestigten Flächen (501.5)
  aus, wenn die Überlappung mindestens 1 mm auf dem Papier breit ist, höchstens aber 2 m im Gelände.
  Baumscheiben bleiben. Jeder Grünstreifen ist außerdem Kandidat 401, nur nicht dort, wo er auf einer nicht
  beschnittenen befestigten Fläche liegt. Vermessene Gehwege, Fahrbahnen,
  Radwege, Parkflächen und Plätze außerhalb der gezeichneten ALKIS-Flächen werden Kandidaten 501.5, etwa
  Parkwege und Vorplätze. Auch hier bleiben schmale Stücke ab 2 m Breite. Bordsteine werden Kandidaten
  501.1, Werbesäulen 531. Ein Bordstein, der um eine Baumscheibe läuft, wird begradigt: Ein Umweg unter 1,5 mm²
  auf dem Papier (24 m² bei 1:4000) wird zur Geraden, ein einzelner Ring dieser Größe entfällt.
- Auf beiden Kartenarten: Treppen (532.6 bis 532.9, wie die ALKIS-Treppen; das Feld `trs`, vermutlich die
  Stufenzahl, steht als `berlin:trs` dabei), Mauern (515), Geländer, Verkehrsschutzgitter und Leitplanken
  (518, wie Zäune), Fahrgastunterstände (522), Brunnen (311) und Trinkbrunnen (313) aus der Straßenbefahrung und
  den Brunnen-Registern.
- Auf Schulhofkarten: Bänke (543), Hydranten (321), Poller, Masten und Fahnenmasten (544), Spielgeräte
  (541) und die Laternen des Beleuchtungskatasters (545), nur die in Betrieb.
- Auf Sprintkarten als Kontrollstandorte (531, nur Kandidaten): Poller, Masten, Fahnenmasten, Bänke (die Mitte
  der vermessenen Linie), die Laternen des Beleuchtungskatasters (nur die in Betrieb) und Werbesäulen. Ein
  Standort, der ein gleichartiges innerhalb von 25 m hat, fehlt: Von den 1 077 Pollern am Viktoriapark bleiben
  3. Hydranten und Spielgeräte nimmt freemapper nicht: ISSprOM nennt Hydranten als nicht zu kartieren.
- Gebäude: Jedes ALKIS-Gebäude, das die Gebäudehöhen 2022 kennen, bekommt dessen Grundrissaktualität als
  Datenstand (`freemapper:currency`). Das ist der Stand des Grundrisses in diesen Daten, kein
  Vermessungsdatum. Ein Gebäude ohne Treffer bleibt ohne Datum.

Gibt es ein Objekt mehrfach, gewinnt das Register vor ALKIS, ALKIS vor der Straßenbefahrung und diese vor
OSM. Eine Laterne aus dem Beleuchtungskataster ersetzt OSM-Laternen bis 5 m Abstand und vermessene Masten
bis 2 m. Weiter entfernte vermessene Masten tragen meist Schilder oder Ampeln. Ein Brunnen aus einem Register
ersetzt die OSM- und die vermessenen Brunnen bis 3 m. Auf Schulhofkarten ersetzt ein vermessener Hydrant, eine
Bank, ein Mast, ein Fahnenmast oder ein Spielgerät das OSM-Gegenstück bis 2 m. freemapper lässt eine
vermessene Linie weg, die zu mindestens 80 % ihrer Länge höchstens 1,5 m neben einer ALKIS-Linie mit demselben
Symbol liegt, ebenso eine vermessene Treppe, die sich mindestens zur Hälfte mit einer ALKIS-Treppe deckt.
Auch ein vermessener Fahrgastunterstand, der mindestens zur Hälfte unter einer ALKIS-Überdachung liegt, fällt
weg, denn die Überdachung steht schon in der Karte. Eine
vermessene Mauer neben einer ALKIS-Stützmauer bleibt, denn die Symbole sind verschieden. Das bleibende Objekt
nennt die weggelassenen in `freemapper:also`, ein vermessenes etwa als
`geoportal-berlin/sb-gelaender/Li_2015-05-02_1`. Liegt ein Brunnen aus einem Register oder der
Straßenbefahrung in einem gezeichneten Gewässer, lässt freemapper ihn weg, wie die OSM-Brunnen.

ALKIS und die Straßenbefahrung zerlegen eine Mauer oder ein Geländer oft in kurze Stücke. Stoßen Stücke mit
demselben Symbol Ende an Ende aneinander, fügt freemapper sie zu einer Linie zusammen. Erst danach lässt es
Linien unter 1 mm auf dem Papier weg (bei 1:4000 sind das 4 m). Die zusammengefügte Linie nennt die übrigen
Stücke in `freemapper:also`. Eine vermessene trägt das älteste Aufnahmedatum ihrer Stücke.

Jeder Berliner Kandidat trägt `berlin:layer`. Bei der Straßenbefahrung und den Registern steht dort der
Objekttyp (z. B. `bd_bordstein`, `beleuchtung`), sonst der Name der Ebene (z. B. `bauwerke-linien`). Die
Codes der Straßenbefahrung (`material`, `hms`, `pot`, `bor`, `gws`, `sre`, `hdt`, `trs`) stehen als
`berlin:<Code>` dabei. Was sie bedeuten, ist nicht veröffentlicht. Ein vermessener Kandidat hat als
Datenstand sein Aufnahmedatum aus der `gis_id`. Ist es nicht lesbar, steht dort 2014-01-01 mit
`freemapper:currency_guessed=yes`. Eine beschnittene befestigte Fläche behält ihre ALKIS-Herkunft und nennt
die Grünstreifen an ihrem Rand: `freemapper:cut=geoportal-berlin/sb-gruenflaeche`, `freemapper:cut_ids` und
`freemapper:cut_currency`. Letzteres ist das älteste echte Aufnahmedatum. Gibt es nur geschätzte, kommt
`freemapper:cut_currency_guessed=yes` dazu. Eine vorhandene Karte bekommt Grünausschnitt und Gebäudedaten
erst mit `run --force`.

Brunnen, Pumpen und Trinkbrunnen liefern in Berlin das Register, die Straßenbefahrung, ALKIS und OSM. Liegen zwei
Punkte aus verschiedenen Quellen höchstens 0,75 mm auf dem Papier auseinander, im Gelände aber mindestens 3 m (bei
1:4000 sind es 3 m), behält freemapper den der stärkeren Quelle: Register vor ALKIS vor Straßenbefahrung vor OSM. Den
anderen nennt er in `freemapper:also`. Ein Brunnenpunkt im OSM-Brunnenbecken oder bis 1 m daneben entfällt, das Becken
nennt ihn. Zwei Brunnen aus derselben Quelle bleiben beide, auch wenn sie nah beieinanderliegen.

Die **K5** (Karte von Berlin 1:5000, farbig, Stand 02.01.2026) liegt als Vorlage `templates/k5.png` mit Weltdatei
bei, mit 0,25 m je Bildpunkt. Ist das Gebiet mit Puffer länger als 1,5 km, wird sie gröber. Sie zeigt Parkwege,
Treppen, Mauern, Zäune, Böschungen und Denkmäler und eignet sich zum Vergleichen. In OOM ist sie eingebunden,
aber ausgeblendet; in OCAD ist sie eine Hintergrundkarte. Reicht der Platz auf dem Datenträger nicht, lässt
freemapper sie weg, wie das Oberflächenmodell. Das gilt auch für die Berliner Ebenen; dann bleiben die
gespeicherten.

Für die Laufrichtung der Treppen, die Zacken von Erdböschungen und die Höhe von Felswänden braucht der Export
das Geländemodell. In einem Bundesland, dessen Geländemodell in Kacheln kommt, speichert `derive` das
Geländemosaik deshalb als `data/terrain.tif` im Projekt (etwa 4 MB je km²), für jede Karte (ADR 0134). So
arbeitet `export` ohne Internet und ohne Zwischenspeicher.

**Kleingärten** sind in jedem Bundesland Kandidaten für verbotenes Gebiet (520): die ALKIS-Nutzung „Sport-, Freizeit-
und Erholungsfläche“ mit `bez` „Kleingarten“. Parks, Sportanlagen und Spielplätze derselben Nutzung bleiben
offen.

**Koordinatensystem:** Brandenburg, Berlin, Sachsen und Mecklenburg-Vorpommern liefern in UTM-Zone 33, Sachsen-Anhalt, Hamburg, Hessen, Schleswig-Holstein, Nordrhein-Westfalen, Niedersachsen, Rheinland-Pfalz, das Saarland, Baden-Württemberg, Bremen, Bayern und Thüringen in Zone 32. Bayern bleibt auch östlich von 12° O in Zone 32, wie die Daten des Bundeslands.
Jede Karte bekommt die Zone des Bundeslandes, in dem ihre Mitte liegt; OOM und OCAD zeigen sie in der
Georeferenz an. Verschieben Sie ein Kartengebiet über die Zonengrenze oder in ein anderes Bundesland, lädt freemapper alles
neu.

**An einer Bundeslandgrenze** fragt freemapper das Kataster beider Bundesländer ab und liest beide OSM-Auszüge.
Luftbild und Gelände kommen aus dem Bundesland, in dem die Mitte des Kartengebiets liegt. Reicht das Gebiet
weit über die Grenze, bleiben die Vorlagen jenseits davon leer, soweit Luftbild und Höhenmodelle dieses
Bundeslandes dort enden. Manche Dienste reichen weiter: Luftbild und Höhenmodelle des LGLN decken auch die
Hamburger Ecke bei Harburg ab, und die Höhenmodelle des LVermGeo RP reichen bei Mainz über den Rhein. freemapper meldet, wenn ein Gebiet über eine Grenze reicht.

### Polen

Polen ist nutzbar. Die Karte kombiniert OpenStreetMap mit Gelände, Oberflächenmodell und Orthofoto der Behörde GUGiK
(Główny Urząd Geodezji i Kartografii, Quellenangabe „© GUGiK, geoportal.gov.pl“). Die Daten sind offen und brauchen
weder Schlüssel noch Konto. Welche Kacheln es für ein Gebiet gibt, fragt freemapper bei den Index-Diensten der GUGiK
ab (`mapy.geoportal.gov.pl`); die Dateien selbst liegen auf `opendata.geoportal.gov.pl` (ADR 0170). Gibt es mehrere
Jahrgänge, nimmt freemapper Laserscan vor Photogrammetrie, die feinere Auflösung vor der gröberen und den neueren
Flug vor dem älteren. Das Oberflächenmodell gibt es nur aus Laserscan (0,5 m); ohne Scan hat die Karte kein nDOM.
Infrarot-Orthofotos (CIR) nimmt freemapper nie, und beim Orthofoto nichts feiner als 0,25 m (ADR 0167).

Gebäude und Landnutzung kommen aus dem Kataster EGiB. Wo er nichts liefert (Gemeinden ohne Katasterdienst, Städte mit
leeren Nutzungsklassen), füllt BDOT10k auf, die topografische Datenbank der GUGiK, die „für jeden Zweck“ frei nutzbar
ist (ADR 0178). Dafür lädt freemapper das GML-Archiv des Powiats (7 bis 89 MB) in den Cache. Eine Waldkarte
übernimmt aus BDOT10k außerdem Straßen und Wege als Kandidaten, wo OpenStreetMap im Umkreis von 10 m keinen hat; dazu
liest freemapper nur zwei Dateien des Archivs (etwa 2 MB, ADR 0187). Das Gebiet muss ganz in Polen liegen. Die
Hinweise zu Genehmigungen stehen im Abschnitt „Hinweise zu Genehmigungen in Polen“ weiter vorn; die Quellen und
Dienste sind in `docs/regions/poland-reference.md` festgehalten.

### Tschechien

Tschechien ist nutzbar. Das Gelände (DMR 5G, 2-m-Raster), das Oberflächenmodell (DMP 1G), das Luftbild, die Gebäude
(Register RÚIAN) und die Landnutzung (ZABAGED, Straßen, Gewässer, Wald, Wiesen) kommen vom Amt für Vermessung und
Kataster ČÚZK. Alle Dienste liegen auf `ags.cuzk.gov.cz`, sind offen und brauchen weder Schlüssel noch Konto; die Daten
stehen unter CC BY 4.0, die Quellenangabe lautet „© ČÚZK (CC BY 4.0)“. Die Dienste liefern fertige Mosaike, ein
Kachelindex wie in Polen ist nicht nötig. Der OSM-Auszug des ganzen Landes (etwa 910 MB) wird einmal geladen, und das
Gebiet muss ganz in Tschechien liegen. Laserpunktwolken liest freemapper in
Tschechien noch nicht; Vegetation aus Laserdaten gibt es dort nicht. Die Höhenlinien schlängeln sich in dicht bebauten Altstädten, weil das Geländemodell dort ein
interpolierter Erdboden ist. Die Parzellen des RÚIAN sind seit Dezember 2021 veraltet und werden nicht verwendet. Die
Hinweise zu Genehmigungen stehen im Abschnitt „Hinweise zu Genehmigungen in Tschechien“ weiter vorn; die Quellen und
Dienste sind in `docs/regions/czech-reference.md` festgehalten.

### Schweden

Schweden ist nutzbar. Die Lantmäteriet liefert das Geländemodell (Höhenlinien, Schummerung, Neigung, Relief), die
Laserpunktwolken für die Vegetation und das nDSM, die Bodenbedeckung, die Gebäude (Byggnad) und das Luftbild (Ortofoto
Nedladdning, ADR 0254). Die Wege kommen aus OpenStreetMap. Die Daten stehen unter CC BY 4.0, nur die Laserdaten
haben im Katalog die Lizenz „other“, deren Bedingungen bei Geotorget stehen. Quellenangabe: "© Lantmäteriet". Die
Bodenbedeckung liefert auch Sumpf aus der Feuchtgebiets-Ebene von Marktäcke.

Das Oberflächenmodell der Lantmäteriet ist kostenpflichtig. Die nDSM-Vorlage entsteht deshalb aus den Laserdaten:
der höchste Punkt jeder 1-m-Zelle über dem Geländemodell (ADR 0255). Eine Befliegung kann im Vorfrühling liegen,
wenn Laubbäume kahl sind (in der Innenstadt von Stockholm war es März 2021); ihre Kronen wirken dann lichter als auf
dem Luftbild. Mit `--content-set vegetation=off`
gibt es keine Laserdaten und kein nDSM.

Vom Luftbild lädt freemapper nur den Ausschnitt unter der Karte: rund 110 MB je km², über 3 km² eine gröbere
Stufe (rund 0,32 m statt 0,16 m) mit rund 28 MB je km². Die neueste Befliegung zählt, ältere füllen Lücken. Auf dem
Luftbild können Menschen und Fahrzeuge zu erkennen sein. Ob Sie eine Karte mit diesem Bild veröffentlichen, ist Ihre
Entscheidung nach den Bedingungen, die Sie bei Geotorget angenommen haben.

Byggnad und Ortofoto unterliegen einer Veröffentlichungsbeschränkung. Wollen Sie eine Karte weitergeben, rufen Sie `init`,
`fetch` oder `run` mit `--open-sources-only` auf: Die Gebäude kommen dann aus OpenStreetMap, und die Karte hat kein
Luftbild. Die Wahl steht in `freemapper.toml`, `--open-sources-only false` nimmt sie zurück. Eine vorhandene Karte
ersetzen Sie mit `run <Ordner> --open-sources-only --force`. In Flandern lässt der Schalter die Punktwolken weg. Auf der Gebietsseite und im Fenster ist es das Häkchen „Nur offene Quellen“, gespeichert mit dem Gebiet.

Nennt der Katalog einen neueren Stand, lädt freemapper Gebäude und Marktäcke neu. Klappt das nicht, gilt der vorhandene
Stand, mit einer Warnung.

Die Downloads der Lantmäteriet brauchen ein privates Konto bei Geotorget, das diese Produkte bestellt hat: Markhöjdmodell
Nedladdning, Laserdata Skog, Marktäcke, Byggnad und Ortofoto Nedladdning. Für die private Nutzung sind sie kostenlos,
nötig sind Registrierung und Bestellung; für Byggnad und Ortofoto prüft die Lantmäteriet den Antrag, bevor sie
freischaltet. Ohne diese beiden entsteht die Karte trotzdem: mit Gebäuden aus OpenStreetMap und ohne Luftbild, und eine
Warnung nennt das fehlende Produkt. Das Konto richten Sie einmal ein:

1. Legen Sie auf `geotorget.lantmateriet.se` ein privates Konto an (E-Mail-Adresse und Passwort). Die Seite ist schwedisch;
   ein Browser-Übersetzer hilft.
2. Melden Sie sich an, suchen Sie die Produkte in der Produktliste und bestellen Sie jedes. Die Bestellung gilt einmalig für das
   Konto.
3. Geben Sie freemapper das Konto über zwei Umgebungsvariablen. freemapper liest das Konto nur dort und schreibt es in keine
   Datei und keine Meldung. In der Shell (macOS und Linux; die Zeilen in `~/.zshrc` oder `~/.bashrc` machen es
   dauerhaft):

```sh
export FREEMAPPER_LM_USER='die E-Mail-Adresse des Geotorget-Kontos'
export FREEMAPPER_LM_PASSWORD='das Passwort'
freemapper run <dir>
```

Unter Windows (PowerShell) gilt `$env:FREEMAPPER_LM_USER = '…'` für das Fenster, `setx FREEMAPPER_LM_USER '…'` dauerhaft
für neue Fenster. Das Passwort gehört nie in eine Projektdatei, ein Skript im Repository oder einen Chat.

Fehlen die Variablen, bricht ein Abruf in Schweden ab, bevor er das Netz fragt, und nennt beide Variablen und die
Produkte. Das Geländemodell liest freemapper per Bereichsabruf aus den 10-km-Kacheln, eine Karte kostet also wenige MB.
Eine Kachel der Laserpunktwolke hat 80 bis 125 MB (2,5 km Kantenlänge) und bleibt im Zwischenspeicher. Die
Lantmäteriet veröffentlicht ihre Download-Grenzen nicht. Lehnt sie einen Download mit HTTP 429 ab, endet der Lauf mit
einem Hinweis auf die Grenze des Kontos; starten Sie ihn später neu, Heruntergeladenes bleibt im Zwischenspeicher. Ein Konto
ohne eines der ersten drei Produkte bekommt einen Fehler, der das Produkt nennt. Fehlt dem Katalog eine Geländekachel für einen Teil des
Gebiets, nennt eine Warnung den fehlenden Anteil, und dort gibt es keine Höhenlinien. Die Bodenbedeckung (`Marktäcke`)
wird als Wald, Bebauung, Wasser und Platz gezeichnet; die Klasse „offene Fläche“ sagt zu wenig darüber, was dort wächst,
und bleibt weg. Ein GeoPackage der Bodenbedeckung über 1 GiB bricht den Lauf mit einer Meldung ab. Das Gebiet muss ganz
in Schweden liegen.

#### Hinweise zu Genehmigungen in Schweden

Für ein Kartengebiet in Schweden stammen die Hinweise aus dem Naturvårdsregistret der Naturvårdsverket
(`geodata.naturvardsverket.se`, ADR 0218), nicht von BfN und BKG. Der Dienst ist offen und braucht kein Konto; die
Daten stehen unter CC0, die Quellenangabe lautet „Källa: Naturvårdsverket“. freemapper liest die Schutzgebiete, die
Rechtskraft haben (Status „Gällande“): Nationalparks, Naturreservate (auch die alten Naturvårdsområden),
Kulturreservate, Naturdenkmale (naturminne), Biotopschutzgebiete, Tier- und Pflanzenschutzgebiete, Gebiete des
Landschaftsbildschutzes, Wasserschutzgebiete und vorläufige Verbote. Beschlossene oder angefochtene Gebiete, die noch
keine Rechtskraft haben, fehlen. Der Hinweis nennt das Umweltgesetzbuch (Miljöbalken, SFS 1998:808, Kapitel 7): Der
Beschluss über ein Naturreservat, ein Naturdenkmal oder ein Kulturreservat legt die Einschränkungen fest, bis hin zu
einem Betretungsverbot für das ganze Jahr oder einen Teil davon (7 kap. 5, 9 und 10 §), und die Länsstyrelse oder die
Gemeinde kann bei besonderen Gründen eine Ausnahme erteilen (7 kap. 7 §).

Die Denkmäler kommen aus dem Register des Riksantikvarieämbetet, des schwedischen Reichsamts für Denkmalpflege
(`pub.raa.se`, ADR 0219). Die Daten sind gemeinfrei, die Quellenangabe lautet „Källa: Riksantikvarieämbetet“. Der Abschnitt
zählt die Funde nach Einstufung: Fornlämning (durch das Kulturmiljögesetz geschützt), mögliche Fornlämning (muss noch
untersucht werden) und sonstige kulturhistorische Lämning (erfüllt die Voraussetzungen des Gesetzes nicht, hat aber
kulturhistorischen Wert), jeweils mit Links auf die Seite des Registers. Zerstörte, vollständig untersuchte, entfernte,
falsch eingetragene und nicht bestätigte Funde zeigt das Register nicht als Denkmal, und freemapper lässt sie weg. Der
Hinweis nennt das Kulturmiljögesetz (Kulturmiljölagen, SFS 1988:950): Eine Fornlämning ist geschützt (2 kap. 1 §); ohne
Genehmigung ist es verboten, sie zu verändern, zu entfernen, auszugraben, zu überdecken oder zu beschädigen (2 kap. 6 §),
zu ihr gehört die Fläche, die sie braucht (2 kap. 2 §), und die Länsstyrelse entscheidet über Grenzen und Genehmigungen
(2 kap. 2 § und 12 §). Das Register ist nicht qualitätsgesichert. freemapper lädt für ein Kartengebiet die Dateien der
Gemeinden, die es berührt (je 2 bis 10 MB, im Zwischenspeicher gehalten, bis der Server eine neuere hat). Welche
Gemeinde das ist, sagt eine Tabelle im Programm; ein Fund in einem 5-km-Feld, in dem beim Anlegen der Tabelle noch kein
Fund eingetragen war, fehlt. Nicht enthalten sind die Natura-2000-Gebiete, der Strandschutz (strandskydd) und
Verwaltungseinheiten; ein Hinweis zu Wald oder Straßen fehlt noch. Die Hinweise ersetzen keine Rechtsberatung.

### Schweiz

Die Schweiz ist nutzbar. Das Geländemodell swissALTI3D (Höhenlinien, Schummerung, Hangneigung, Relief), das
Oberflächenmodell swissSURFACE3D (das nDOM, also Bäume und Vegetation) und das Luftbild SWISSIMAGE kommen von der
swisstopo, die sie als Open Government Data ohne Schlüssel und ohne Konto bereitstellt (Quellenangabe „© swisstopo“).
Die Bodenbedeckung kommt aus swissTLM3D, den Vektordaten der swisstopo (ADR 0209, ADR 0210): Wald, Gebüsch, Sumpf und
Wasser werden zur Flächennutzung. Nackter Fels, Geröll und Blockfelder (auch mit lockerem Baumbestand) sind Kartenobjekte (ADR 0220): nackter Fels (214), Geröllboden (210) und Blockfeld (208). Wo das Gelände eine
Felswand zeigt (206, ein Kandidat), spart die Fläche sie aus; prüfen Sie den Rest am Luftbild und im Gelände, eine
Felsfläche kann auch ein Absatz sein. Gletscher und Schnee bleiben weg: Die Symbolsätze haben dafür nichts. Auch die Gebäude kommen aus swissTLM3D (ADR 0211): Gebäude, Türme, Kapellen und
Gewächshäuser als Gebäude, offene Gebäude und Flugdächer als Überdachungen; Tanks, große Mauern, Baustellen und unterirdische
Gebäude bleiben weg. Grundrisse, die sich überlappen oder berühren, sind eine Fläche (in der Berner Altstadt liegt ein Fünftel der Grundrissfläche über einem anderen), eine Häuserzeile ist also ein Block. In dieser Altstadt hat swissTLM3D 760 Grundrisse, wo OpenStreetMap 284 hat. Die Wege kommen aus OpenStreetMap
(ADR 0206, ADR 0208). Die Laser-Punktwolken der swissSURFACE3D (ADR 0213) speisen die Vegetation (standardmäßig Kandidat, `vegetation=off` schaltet sie ab): freemapper lädt die Kachel jedes Quadratkilometers (`.copc.laz` oder `.las.zip`, etwa 140 bis 160 MB je km²), rechnet die Punkte nach UTM 32 um und legt sie als Datei von 40 bis 70 MB im Cache ab. Eine Kachel, die sich nicht lesen lässt, wird mit einer Warnung übersprungen. Die Genehmigungshinweise für die Schweiz stehen im nächsten Abschnitt.

Die Programmtexte gibt es auf Deutsch, Französisch und Italienisch (`--lang fr`, `--lang it`).

Das Gelände wird per Bereichsanfrage aus den 1-km-Kacheln des neuesten Flugs gelesen, ein Quadratkilometer kostet also
rund 18 MB je Modell (ein Gebiet über 25 km² kommt aus den 2-m-Kacheln, 1,5 MB). Die erste Karte lädt außerdem den
OSM-Auszug der Schweiz (etwa 550 MB) in den Cache. Die Bodenbedeckung ist ein Shapefile von 1 bis 1,5 GB für die östliche
und eines für die westliche Landeshälfte, ohne Raumindex: Die erste Karte in einer Hälfte lädt 0,4 bis 0,6 GB, entpackt
sie in den Cache und liest sie Datensatz für Datensatz; die Gebäude sind ein zweites Paar Dateien von 0,4 bis 0,5 GB mit einer Tabelle von 1,2 GB, auf dieselbe Weise gelesen; jede weitere Karte in dieser Hälfte liest den Cache. Die Kacheln liegen im Schweizer System LV95; freemapper rechnet sie
mit den Näherungsformeln der swisstopo nach UTM 32 um, die auf etwa 0,3 m genau sind. Das Gebiet muss ganz in der
Schweiz oder in Liechtenstein liegen (ADR 0217); die Wege Liechtensteins kommen aus dessen eigenem OSM-Auszug von 3,5 MB, den ein Gebiet dort statt des Schweizer lädt.

#### Hinweise zu Genehmigungen in der Schweiz

Für ein Kartengebiet in der Schweiz stammen die Hinweise vom Bundesamt für Umwelt (BAFU) über den Identify-Dienst des
Bundesgeoportals (`api3.geo.admin.ch`, ADR 0221), nicht von BfN und BKG. Der Dienst ist offen und braucht kein Konto;
die Quellenangabe lautet „Quelle: Bundesamt für Umwelt BAFU“. freemapper fragt 13 Ebenen ab: die Bundesinventare (BLN,
Auen, Flachmoore, Hochmoore, Moorlandschaften, Amphibienlaichgebiete, Trockenwiesen und -weiden), die eidgenössischen
Jagdbanngebiete und die Wasser- und Zugvogelreservate, die Waldreservate, den Schweizerischen Nationalpark und die
anderen Pärke von nationaler Bedeutung, die Smaragd-Gebiete und die Wildruhezonen der Kantone. Füllt eine Ebene eine
ganze Antwort (200 Gebiete), bricht der Lauf mit einer Meldung ab, denn der Dienst gibt keine zweite Seite. Der Hinweis
zu den Schutzgebieten nennt das Natur- und Heimatschutzgesetz (NHG, SR 451, Art. 6: Ein Objekt in einem Bundesinventar
verdient in besonderem Masse die ungeschmälerte Erhaltung), das Jagdgesetz (JSG, SR 922.0, Art. 11 Abs. 5: In Jagdbann-
und Vogelreservaten ist die Jagd verboten, ein Betretungsverbot ist das nicht; Art. 7 Abs. 4: Die Kantone schützen das
Wild vor Störung) und das Waldgesetz (WaG, SR 921.0, Art. 20 Abs. 4: Waldreservate). Ein Kartengebiet mit Wald bekommt
dazu einen Hinweis auf Art. 14 des Waldgesetzes: Die Kantone können die Zugänglichkeit von Waldgebieten einschränken
und grosse Veranstaltungen im Wald einer Bewilligung unterstellen. Die Abschnitte „Verwaltungseinheiten“ und „Denkmäler“ kommen von zwei weiteren
Diensten desselben Geoportals (ADR 0222): Kanton, Bezirk und Gemeinde (die Gemeinde mit der Nummer des Bundesamts für Statistik, der Bezirk nur mit dem Namen, ADR 0225) aus
swissBOUNDARIES3D der swisstopo, und die Kulturgüter von nationaler Bedeutung (KGS-Inventar, ISOS-Ortsbilder,
UNESCO-Welterbe) als Denkmäler. Nicht enthalten sind die Schutzgebiete der Kantone und Gemeinden, die
Denkmallisten der Kantone und die Waldeigentümer; die Hinweise nennen die kantonalen Stellen nur allgemein und geben
keine Adresse an. Der Hinweis ersetzt keine Rechtsberatung.

### Frankreich

Frankreich ist nutzbar: das französische Mutterland und Korsika, ohne die Überseegebiete. Alle amtlichen Daten
kommen vom IGN über `data.geopf.fr`, offen unter der Licence Ouverte 2.0 und ohne Schlüssel: Gelände- und
Oberflächenmodell aus LiDAR HD, das Luftbild, Gebäude, Vegetation, Wasserflächen, Sportplätze und Friedhöfe aus BD
TOPO sowie Äcker, Wiesen und Dauerkulturen aus dem Parzellenregister der Landwirtschaft (RPG). Wege kommen aus
OpenStreetMap; geladen wird der Auszug der Region (35 bis 535 MB), nicht der des ganzen Landes. Die Karte liegt je
nach Mitte in ETRS89 / UTM 30N, 31N oder 32N.

Besonderheiten der Daten:

- Wo LiDAR HD noch nicht geflogen ist, kommen die Höhen aus dem allgemeinen Höhenmodell des IGN, das gröber sein
  kann. Der Lauf nennt dann den Anteil des Kartengebiets in einer Warnung. Das Oberflächenmodell und damit das nDSM
  fehlen dort.
- Das IGN macht empfindliche militärische Anlagen im Luftbild unkenntlich; dort ist es grob verpixelt, etwa am
  Marinestützpunkt in Brest.
- Leichtbauten werden wie andere Gebäude gezeichnet. Parks und Rasenflächen stehen nur in den Kandidaten aus
  OpenStreetMap.
- Für die Vegetation (als Kandidat eingeschaltet, `vegetation=off` schaltet sie ab) lädt freemapper von den Punktwolken von LiDAR HD nur den Ausschnitt unter der Karte, je km² etwa 170 bis 300 MB,
  und rechnet jede Kachel einmal in die UTM-Zone der Karte um. Eine Waldkarte von 4 km² braucht rund 1 GB; kleine Karten brauchen anteilig mehr als ihre Fläche,
  weil die groben Stufen der Kachel immer mitkommen. Das IGN gibt keine Jahreszeit vor; bei Befliegungen im Frühjahr und Sommer dringt der
  Laser schlechter durch das Laub.
- Genehmigungshinweise: siehe [Genehmigungshinweise in Frankreich](#genehmigungshinweise-in-frankreich). Beispielkarten zeigen die [Vieille ville d'Annecy und die Gorges de Franchard](../../examples/README.de.md#frankreich).

Das Kartengebiet muss vollständig in Frankreich liegen; Küstengewässer zählen dazu. Quellenangabe: „© IGN (Licence
Ouverte 2.0)“, mit Gebäuden und Landnutzung „© IGN, ASP (Licence Ouverte 2.0)“, jeweils mit dem Tag des Abrufs, und „© OpenStreetMap contributors, ODbL“. Die
[Quellenreferenz](../regions/france-reference.md) nennt Dienste und Ebenen (ADR 0235).

#### Genehmigungshinweise in Frankreich

Für ein Gebiet in Frankreich kommen die Hinweise aus vier Quellen der Géoplateforme des IGN, alle auf `data.geopf.fr` und
offen ohne Konto (ADR 0241, 0242), nicht vom BfN und vom BKG:

- **Schutzgebiete** des INPN (Muséum national d'histoire naturelle, Licence Ouverte 2.0): Nationalparks (Kernzone und
  Anschlussgebiet), nationale und regionale Naturschutzgebiete, Natura-2000-Gebiete für Lebensräume und für Vögel,
  Biotopschutzverordnungen, biologische Reservate, regionale Naturparks, Flächen des Conservatoire du littoral und die
  ZNIEFF vom Typ I und II. Eine ZNIEFF ist ein Inventar ohne rechtlichen Schutz: Sie wird zur Information aufgeführt und
  löst keinen Hinweis zu Schutzgebieten aus. Jeder Eintrag nennt den Verwalter in Klammern.
- **Öffentliche Wälder** des ONF (Licence Ouverte 2.0): die Wälder des Staates (forêt domaniale) und die Gemeinde- und
  anderen öffentlichen Wälder unter Forstregime, mit ihrem Namen. Private Wälder stehen in keiner offenen Ebene, und die
  Agenturen des ONF gibt es nur über unverschlüsseltes http, das freemapper nicht verwendet; der Hinweis nennt den ONF
  und rät, die Eigentümer privater Wälder zu fragen.
- **Denkmäler und Stätten** aus den Servituten des Géoportail de l'Urbanisme: geschützte historische Denkmäler und ihre
  Umgebung (abords, in der Regel 500 m Radius), klassifizierte und eingetragene Stätten und bemerkenswerte
  Kulturerbestätten, mit ihren Namen. Die Servituten sind die, die Behörden hochgeladen haben; die Liste ist daher nicht
  vollständig und kann veraltet sein. Das Denkmalregister (Mérimée) hat keinen Dienst mit Lagedaten, und archäologische
  Stätten stehen nicht in den Daten. Die Hinweise sagen das bei jedem Gebiet in Frankreich. Den Lizenztext nennt der Dienst nicht,
  daher nennt die Quellenangabe nur die Quelle.
- **Verwaltungseinheiten**: Region, Département und Gemeinde aus ADMIN EXPRESS des IGN (Licence Ouverte 2.0), mit dem INSEE-Code.

Die Hinweise nennen den Code de l'environnement (Nationalparks, Naturschutzgebiete, Biotopschutzverordnungen, die
Prüfung der Auswirkungen einer Veranstaltung auf ein Natura-2000-Gebiet), den Code forestier und den ONF, den Code du
patrimoine (die Zustimmung des Architecte des Bâtiments de France für Arbeiten in der Umgebung eines Denkmals) und den
Code du sport (Anmeldung oder Genehmigung einer Veranstaltung auf öffentlichen Straßen) und nennen den Verwalter des
Gebiets, die DREAL, die Agentur des ONF, die UDAP und die Mairie als Stellen, die man fragt. Sie sind ein Hinweis, keine
Rechtsberatung.

### Spanien

Spanien ist nutzbar: das Festland, die Balearen und die Kanarischen Inseln, ohne Ceuta und Melilla. Geländemodell
und Luftbild (PNOA) kommen vom Instituto Geográfico Nacional (IGN), offen unter CC BY 4.0 und ohne Schlüssel. Die
Gebäude kommen aus dem staatlichen oder regionalen INSPIRE-Kataster, ebenfalls ohne Schlüssel. Wege und
Landnutzung kommen aus OpenStreetMap; geladen wird der Auszug der Region (15 bis 275 MB), nicht der des ganzen Landes.
Die Karte liegt je nach Mitte in ETRS89 / UTM 29N, 30N oder 31N, auf den Kanarischen Inseln in UTM 28N.

Besonderheiten der Daten:

- Das feinste Geländemodell des IGN hat eine Zellgröße von 5 m. freemapper interpoliert es auf das 1-m-Raster der
  Karte, doch Höhenlinien, Schummerung und Hangneigung bleiben gröber als in den anderen Ländern, und kleine
  Böschungen, Kuppen und Gruben gehen verloren. Beim Laden sagt das eine Warnung. Zu den Daten passen
  Äquidistanzen ab 5 m.
- Feinere Dateien mit 2 m Zellgröße aus der zweiten LiDAR-Befliegung gibt es beim CNIG: MDT02 für das Gelände und
  MDS02 für die Oberfläche, aus der das nDSM entsteht. Das Portal verlangt für jede Datei ein CAPTCHA, deshalb laden
  Sie die Dateien selbst im Browser herunter. `terrain-tiles.md` im Projekt nennt Dateinamen, Größen, Links und
  Zielordner (`spain/mdt02/` und `spain/mds02/` im Zwischenspeicher). Bis dahin ist die Karte mit dem 5-m-Modell
  nutzbar. Starten Sie freemapper erneut online, sobald die Dateien im Ordner liegen. Um eine bereits exportierte Karte
  zu ersetzen, verwenden Sie `run --force`; eine Sicherung der alten Karte bleibt.
- Sie brauchen nicht alle Dateien. freemapper nutzt jede dort, wo sie liegt. Den Rest des Geländes füllt das
  5-m-Modell, und eine Warnung nennt dessen Anteil. Das nDSM reicht nur so weit wie die MDS02-Dateien.
- Liefert das CNIG keine Dateiliste, sagt das eine Warnung. Die Dateien im Zwischenspeicher und die gespeicherten
  2-m-Höhen bleiben in Gebrauch.
- Die Versionen 0.36.0 und 0.37.0 schrieben zusätzlich `second-coverage-tiles.md` und nannten den Ordner `data/second-coverage/` im
  Projekt. Dateien dort zählen weiterhin; die alte Liste löscht der nächste Online-Abruf.
- Der Katasterdienst liefert nur kleine Ausschnitte. freemapper fragt ihn in Quadraten von 300 m ab, zwei Anfragen in
  der Sekunde, und fragt ein Quadrat, das scheitert, einmal neu. Ein Kartengebiet von 4 km × 4 km braucht knapp 200
  Anfragen und mehrere Minuten. Bleiben Quadrate ohne Antwort, nennt eine Warnung ihren Anteil am Kartengebiet; der
  Lauf geht weiter, und dort können Gebäude fehlen.
- In Navarra, Araba/Álava, Gipuzkoa und Bizkaia fragt freemapper das jeweilige regionale Kataster ab. An einer
  Provinzgrenze kann es zwei Dienste für dasselbe Quadrat abfragen. Scheitern bei einem benötigten Dienst alle
  Anfragen, warnt freemapper und übernimmt die Gebäude für das Projekt aus OpenStreetMap.
- Die Lizenz des Katasters erlaubt die Weitergabe nur umgewandelter Daten. freemapper behält deshalb die gezeichneten
  Gebäude, nie die Rohantworten des Dienstes.
- Auf den Kanarischen Inseln kommt das Geländemodell aus einer eigenen Abdeckung in REGCAN95. Die Gebäude fragt
  freemapper dort in WGS 84 ab, weil der Katasterdienst nur so antwortet. Beide weichen weniger als etwa einen Meter von
  ETRS89 ab. Der OSM-Auszug der Inseln (58 MB) heißt bei Geofabrik `canary-islands` und liegt unter Afrika.
- Noch keine Punktwolken und keine Genehmigungshinweise: `freemapper permits` lehnt ein Gebiet in Spanien ab.
- Beispielkarten zeigen die [Altstadt von Segovia und den Wald über Cercedilla](../../examples/README.de.md#spanien).

Das Kartengebiet muss vollständig in Spanien liegen. Die Quellenangaben nennen das IGN, OpenStreetMap und jedes
Kataster, aus dem Gebäude gespeichert wurden. Die [Quellenreferenz](../regions/spain-reference.md) nennt Adressen und
Lizenzen der Dienste.

### Portugal

Portugal ist für das Festland nutzbar, ohne die Azoren und Madeira. Geländemodell, Luftbild und Landbedeckung
kommen von der Direção-Geral do Território (DGT), offen unter CC BY 4.0. Gebäude und Wege kommen aus OpenStreetMap;
der Auszug des Landes (etwa 430 MB) wird einmal geladen. Die Karte liegt in ETRS89 / UTM 29N.

Das Geländemodell ist das MDT-2m der LiDAR-Befliegung 2024 der DGT, in Kacheln von 1 km × 1 km (etwa 1 MB je
Kachel). Herunterladen lassen sich die Kacheln nur nach einer Anmeldung im Datenzentrum der DGT. Das Konto ist
kostenlos. freemapper meldet sich nicht für Sie an und fragt nie nach Ihren Zugangsdaten. Sie laden die Kacheln
deshalb selbst im Browser herunter:

1. Der erste `fetch` (oder `run`) sucht die Kacheln des Kartengebiets im Katalog der DGT, lädt das Luftbild und hält
   dann mit dem Exit-Code 1 an. Die Meldung nennt jede fehlende Kachel mit ihrem Link und den Kachelordner. Dieselbe
   Liste schreibt freemapper als `terrain-tiles.md` in den Projektordner.
2. Melden Sie sich unter <https://cdd.dgterritorio.gov.pt> an und öffnen Sie im selben Browser jeden Link der
   Liste. Der Link lädt die Kachel direkt herunter. Ohne Anmeldung führt er zur Anmeldeseite.
3. Legen Sie die Dateien in den Kachelordner `portugal/mdt-2m` im Zwischenspeicher: unter macOS
   `~/Library/Caches/freemapper/portugal/mdt-2m`, unter Linux `~/.cache/freemapper/portugal/mdt-2m`, unter Windows
   `%LOCALAPPDATA%\freemapper\portugal\mdt-2m` (mit `--cache-dir` liegt er dort). Die Datei heißt wie die Kachel,
   `<Kennung>.tif` oder `<Kennung>_v01.tif`, so wie der Download sie benennt.
4. Starten Sie freemapper erneut. Der Lauf liest die Kacheln, setzt sie zusammen und rechnet sie auf das 1-m-Raster
   der Karte um. `terrain-tiles.md` löscht er dabei.

Der Ordner gilt für alle Projekte; eine Kachel laden Sie also nur einmal herunter. freemapper prüft jede Datei: Sie
muss ein GeoTIFF mit Gleitkommahöhen in PT-TM06 (EPSG:3763) sein und genau die Fläche ihrer Kachel decken, sonst
nennt eine Fehlermeldung die Datei. Die Gebietsseite und das MCP-Werkzeug `estimate_download` zählen die Kacheln, die
noch fehlen. Die DGT ist gefragt, ob Programme die Kacheln laden dürfen; bis zu einer Antwort bleibt der Schritt
von Hand.

Besonderheiten der Daten:

- Das Luftbild ist die Befliegung 2025 mit 25 cm Bodenauflösung (Ortos 2025). Der Dienst antwortet nicht in UTM 29;
  freemapper fragt deshalb in PT-TM06 und rechnet das Bild um.
- Die Landbedeckung ist die COS 2025 mit einer kleinsten Fläche von 1 ha. Wald, Gestrüpp, Weiden, Felder,
  Wasserflächen, Friedhöfe und Grünanlagen kommen von dort. Straßen, Parkplätze, Schulen und andere Einrichtungen
  lässt freemapper aus, weil eine Fläche von 1 ha mit ihren Rändern zu grob wäre.
- Es gibt kein Oberflächenmodell und noch keine Punktwolken und Genehmigungshinweise: `freemapper permits` lehnt ein
  Gebiet in Portugal ab.
- Beispielkarten zeigen die [Oberstadt von Coimbra und die Serra de Sintra](../../examples/README.de.md#portugal).

Das Kartengebiet muss vollständig in Portugal liegen. Der Umriss folgt der Grenze grob; ein Gebiet nahe der Grenze
zu Spanien berührt beide Länder und wird abgelehnt. Quellenangabe: „Fonte: Direção-Geral do Território (DGT), CC BY
4.0“ mit dem Tag des Abrufs und „© OpenStreetMap contributors, ODbL“. Die
[Quellenreferenz](../regions/portugal-reference.md) nennt Dienste und Lizenzbedingungen (ADR 0249).

### Niederlande

Die Niederlande sind für den europäischen Teil nutzbar, ohne die karibischen Inseln. Alles kommt von PDOK, der
offenen Datenplattform des Kadasters, und braucht keinen Schlüssel: Gelände- und Oberflächenmodell des AHN
(Rijkswaterstaat, CC0), die Luftbilder von Beeldmateriaal Nederland, die Gebäude der BAG (Kadaster, CC0) sowie
Landnutzung und Straßen der BGT (CC0). Die Wege kommen aus OpenStreetMap; freemapper lädt dafür einmal den Auszug
des Landes (etwa 1,35 GB). Eine Karte liegt für das ganze Land in ETRS89 / UTM 31N.

Was jede Quelle liefert:

- **Punktwolken.** Die Laserpunkte des AHN liegen nicht bei PDOK, sondern als Potree-Oktrees auf `basisdata.nl`
  (je 100-m-Quadrat AHN5, wo er schon geflogen ist, sonst AHN4). Dieser Host leitet jede Datei an den Objektspeicher
  `fsn1.your-objectstorage.com` weiter; der Adapter nennt beide Hosts. freemapper liest nur die Knoten unter der
  Karte, rechnet sie vom RD-Netz (Amersfoort) nach UTM 31 um (höchstens 0,1 m daneben, weit unter einer 5-m-Zelle der
  Vegetation) und legt sie als LAZ-Kacheln im Cache ab. Der AHN trennt Vegetation nicht von anderen Objekten; benutzt
  werden Klasse 1 (alles über dem Boden, was kein Gebäude ist) und Klasse 2 (Boden), Freileitungen und Bauwerke
  bleiben draußen. Ein Quadratkilometer Stadt liest etwa 560 MB und braucht mehrere Minuten, offenes Land weniger; im
  Cache bleiben rund 40 MB je km². `--content-set vegetation=off` lässt die Wolken weg. Ob die Schwellen der
  Grünklassen zu niederländischem Wald passen, ist nicht geprüft; `--green-thresholds` ändert sie.
- **Gelände.** Der AHN hat ein Modell des Bodens (DTM) und eines der Oberfläche (DSM) in 0,5-m-Zellen. freemapper
  liest beide auf das 1-m-Raster der Karte. Das DTM hat unter Gebäuden und anderen Objekten keine Höhe; freemapper
  füllt diese Löcher vom Rand her bis 50 m auf, damit Höhenlinien an einem Haus nicht abreißen. Das Meer und das
  Ausland bleiben leer.
- **Luftbild.** Die Luftbilder mit 20-cm-Zellen (die Ebene `Actueel_orthoHR`). Die Metadaten nennen keine
  Nutzungsbeschränkung, erbitten aber die Quellenangabe „Beeldmateriaal.nl“, die die Zeile der Karte trägt.
- **Gebäude.** Das BAG-Register: Gebäude in Nutzung, im Umbau, außer Nutzung und mit Abbruchgenehmigung. Geplante
  und nie gebaute Gebäude bleiben draußen. Der Zweck (`gebruiksdoel`) bestimmt die Art der Nutzung.
- **Landnutzung und Straßen.** Die BGT liefert Wald, Gehölz, Heide, Sumpf, Grünland, Acker, Grünflächen,
  vegetationslosen Boden, Gewässer und die Straßenflächen: Fahrbahnen werden Straßenverkehrsflächen, Fuß- und
  Radwege werden Wege, Parkplätze und Fußgängerzonen werden Plätze, befestigter Boden daneben wird ebenfalls Platz.
  Hofflächen (`erf`), trockene Gräben und der Übergang zwischen Objekten bleiben draußen, weil sie nichts über den
  Boden sagen. Brücken und Tunnel bleiben ebenfalls draußen, da sie über oder unter einem anderen Objekt liegen;
  Treppen kommen aus OpenStreetMap.

Grenzen und Lücken:

- Die Vegetation kommt aus den Laserpunkten des AHN (siehe oben). Genehmigungshinweise: siehe
  [Genehmigungshinweise in den Niederlanden](#genehmigungshinweise-in-den-niederlanden).
- Eine Karte in Niedersachsen oder Nordrhein-Westfalen an der Grenze fragt auch das Kataster der Niederlande, und
  die Raster enden an der Grenze (die Karte sagt das in einer Warnung).
- Die BGT antwortet nur mit aktuellen Objekten; freemapper fragt in Grad, weil der Dienst kein UTM 31 kennt.
- Beispielkarten: eine Sprintkarte in Utrecht und eine Waldkarte in den Kaapse Bossen, siehe [Beispielübersicht](../../examples/README.de.md#niederlande).

Das Kartengebiet muss vollständig in den Niederlanden liegen. Der Umriss ist die Landesgrenze des Kadasters,
vereinfacht auf etwa 25 m. Quellenangabe: „Bron: PDOK (Kadaster, Rijkswaterstaat, Beeldmateriaal Nederland)“ mit dem
Tag des Abrufs und „© OpenStreetMap contributors, ODbL“. Die
[Quellenreferenz](../regions/netherlands-reference.md) nennt Dienste und Lizenzbedingungen (ADR 0262).

#### Genehmigungshinweise in den Niederlanden

Für ein Gebiet in den Niederlanden kommen die Hinweise aus drei Diensten von PDOK auf `service.pdok.nl`, offen ohne
Konto (ADR 0268), nicht vom BfN und vom BKG:

- **Natura-2000-Gebiete** der RVO (Public Domain Mark), für Lebensräume und Vögel zusammen, mit ihren Namen. Die
  Nationalparks und Naturschutzgebiete außerhalb von Natura 2000, das Natuurnetwerk Nederland und die geschützten
  Naturdenkmäler stehen nicht in den Daten.
- **Denkmäler** der RCE (CC BY 4.0): Rijksmonumente (nationale Denkmäler), geschützte Stadt- und Dorfbilder
  (beschermd stads- of dorpsgezicht) und Welterbe, jeweils mit einem Link auf ihren Eintrag. Denkmäler einer Provinz
  oder Gemeinde und archäologische Stätten stehen nicht in den Daten, und eine Karte liest höchstens 10 000 Denkmäler.
- **Verwaltungseinheiten**: Provinz und Gemeinde aus den Gebietseinteilungen des CBS (CC BY 4.0), mit dem CBS-Code.

Die Hinweise nennen das Umweltgesetz (Omgevingswet) für die Genehmigung oder Prüfung, die ein Natura-2000-Gebiet
brauchen kann, mit der Provinz als üblicher zuständiger Behörde, die Umgebungsgenehmigung (omgevingsvergunning) der
Gemeinde für Arbeiten an einem Rijksmonument, die Eigentümer des Waldes auf einer Waldkarte und die
Veranstaltungsgenehmigung (evenementenvergunning) des Bürgermeisters nach der allgemeinen örtlichen Verordnung (APV).
Sie zitieren keine Paragrafen und zeigen nicht, welche Regel an einem bestimmten Ort gilt. Für die Eigentümer des
Waldes gibt es keine offene Quelle.

### Dänemark

Dänemark ist nutzbar: Gelände, Oberflächenmodell und Luftbild kommen von Datafordeler, dem Datenportal der
Styrelsen for Dataforsyning og Infrastruktur (SDFI). Gebäude und Landnutzung kommen von GeoDanmark, ebenfalls von
Datafordeler. Wege kommen aus OpenStreetMap; freemapper lädt dafür einmal den Auszug des Landes (etwa 500 MB). Eine Karte liegt für das ganze Land in ETRS89 / UTM 32N,
auch auf Bornholm, wo UTM 32N noch gilt (der Maßstabsfehler bleibt unter 0,2 %).

**Ohne Schlüssel läuft nichts.** Datafordeler verlangt einen kostenlosen API-Schlüssel. Man legt ihn auf
<https://datafordeler.dk> an (IT-Systeme, API-Schlüssel) und setzt ihn in der Umgebungsvariable
`FREEMAPPER_DK_TOKEN`. freemapper schreibt ihn weder in eine Datei noch in eine Meldung, ein Protokoll oder die
Projektdateien. Ein neuer Schlüssel gilt erst nach etwa 15 Minuten und anfangs nicht auf allen Servern: einzelne
Anfragen antworten dann noch mit „Unrecognized Authentication key“; nach einigen Minuten ist das vorbei.

Was jede Quelle liefert:

- **Gelände.** Das DHM hat ein Modell des Bodens (`dhm_terraen`) und eines der Oberfläche (`dhm_overflade`) in
  0,4-m-Zellen. freemapper liest beide auf das 1-m-Raster der Karte, in Stücken von 1 km Kantenlänge. Das Bodenmodell
  hat unter Gebäuden eine Höhe. Das Meer bleibt leer.
- **Luftbild.** Das GeoDanmark-Orthofoto vom Frühjahr, die Ebene `orto_foraar_12_5` mit 12,5-cm-Zellen. Die 10-cm-Ebene `orto_foraar_10` hat nur um Kopenhagen Bilder und ist sonst weiß.
- **Gebäude und Landnutzung.** Der WFS von GeoDanmark Vektor liefert die Grundrisse der Gebäude, dazu Wald, Gehölz
  (auch Schutzpflanzungen), Heide, Feuchtgebiet, Seen und Sanddünen. GeoDanmark nennt keine Nutzung der Gebäude (die
  steht im BBR); sie erscheinen als Gebäude ohne bekannte Funktion. Antwortet der Gebäudedienst nicht, bleiben amtliche
  Gebäude, die für das Gebiet schon gespeichert sind; sonst kommen sie aus OpenStreetMap. Eine Warnung sagt, was gilt.

Grenzen und Lücken:

- Noch keine Punktwolken (keine Vegetation aus Laserpunkten).
- Genehmigungshinweise (`permits`): die Natura-2000-Gebiete der Miljøstyrelsen und die geschützten Fortidsminder
  (Bodendenkmäler) der Slots- og Kulturstyrelsen, beide ohne Schlüssel. Gemeinden, Naturschutzverfügungen
  (Fredninger), geschützte Gebäude und die Schutzlinien um die Denkmäler fehlen; die Hinweise sagen es (ADR 0273).
- Straßen, Plätze und Parkplätze zeichnet freemapper aus OpenStreetMap; GeoDanmark liefert sie als Mittellinien und
  Kanten, die noch nicht gelesen werden. Der Dienst `GEODKV` steht auf der Liste der auslaufenden Dienste von
  Datafordeler (ADR 0271).
- Der Umriss ist die Grenze aus OpenStreetMap mit etwa 2300 Punkten; an der Grenze zu Deutschland ist er grob.
- Das Kartengebiet muss vollständig in Dänemark liegen, ohne Grönland und die Färöer.

Quellenangabe: „Kilde: Styrelsen for Dataforsyning og Infrastruktur (SDFI)“ mit dem Tag des Abrufs und „©
OpenStreetMap contributors, ODbL“. Die Daten stehen unter den „Vilkår for brug af frie geografiske data“ der SDFI
(Stand November 2022): Sie dürfen kommerziell und nicht kommerziell genutzt werden, die Quelle muss genannt werden, und
die Nutzung darf nicht so wirken, als billige oder empfehle die Behörde sie. Beispielkarten zeigen
[Christianshavn in Kopenhagen und den Himmelbjerget](../../examples/README.de.md#dänemark). Die
[Quellenreferenz](../regions/denmark-reference.md) nennt die Dienste (ADR 0270).

### Belgien

Belgien ist nutzbar. Das Land hat keinen gemeinsamen Geodatendienst, deshalb nimmt eine Karte ihre Daten aus der Region, in
der sie liegt, in ETRS89 / UTM 31N für das ganze Land:

- **Flandern.** Gelände- und Oberflächenmodell des DHMV II (1 m) und Luftbilder von Digitaal Vlaanderen, Gebäude aus dem GRB.
  Alles offen und ohne Schlüssel. Die Dienste veröffentlichen im belgischen Lambert 72; freemapper rechnet die Höhen auf das
  1-m-Raster der Karte um (die Lage weicht höchstens 0,13 m vom Dienst ab). Laser-Punktwolken des DHMV II für die
  Vegetation (Open-LiDAR-Portal, etwa 30 MB je 500-m-Kachel; jede Kachel wird einmal nach UTM 31 umgerechnet im Cache
  abgelegt). Die Flüge sind zum Teil Winterflüge (z. B. März 2015) und unterschätzen Gebüsch und Laub; die Punktklassen
  kennen nur Boden, Wasser und „nicht klassifiziert“, Gebäude blendet freemapper über die GRB-Umrisse aus.
  Die Punktwolken sind standardmäßig aus (ADR 0286): Die Metadaten des Datensatzes erlauben die Nutzung nur für Aufgaben
  des Gemeinwohls nach einer Registrierung (DHMV-II-Lizenz), das Portal selbst gibt sie ohne Anmeldung heraus. Wer sie
  nutzen will, setzt `FREEMAPPER_BE_LIDAR=1` und trägt die Verantwortung für die Lizenz. Ohne die Variable bleibt die
  Vegetation ein Kandidat aus anderen Quellen. Namensnennung: „LiDAR, ruwe remote sensing data DHMV II, Digitaal Vlaanderen“.
- **Brüssel.** Geländemodell (1 m), Orthofoto (5 cm, mit 20 cm gelesen) und Gebäude von UrbIS. Ein Oberflächenmodell gibt es
  dort nicht, die Karte hat also kein nDOM.
- **Wallonien.** Orthofoto und Gebäude (PICC) des SPW. Das Geländemodell (MNT 2021-2022, 50 cm, CC BY 4.0) laden Sie selbst
  herunter: Der SPW gibt es nur als Dateien aus. Bestellen Sie die Fläche im Korb des Géoportail; die ZIPs je Provinz haben
  12 bis 56 GB und lohnen sich für eine Karte nicht. Legen Sie die GeoTIFFs (Lambert 72 oder Lambert 2008) in den Ordner `belgium/mnt-wallonia` des Caches. Ein
  Lauf ohne sie hält nach dem Orthofoto an und nennt die Fläche in Lambert 2008 und in Grad, die Seite und den Ordner.
- **Wege und Landnutzung** kommen für alle drei aus OpenStreetMap; freemapper lädt dafür einmal den Auszug des Landes
  (etwa 0,7 GB).

Eine Fläche darf über eine Regionsgrenze reichen (ADR 0284): freemapper fragt jede berührte Region nach der ganzen Fläche und
setzt die Antworten zusammen. Gelände füllt sich gegenseitig, das Orthofoto nimmt jeden Pixel aus dem Bild seiner Region, und
die Naht kann bis zu 2,5 m neben der Grenze liegen. Die Aufnahmen sind von verschiedenen Tagen, die Naht bleibt also zu sehen.
Es gibt kein Oberflächenmodell und keinen nDOM, weil nur Flandern eins hat; eine Warnung sagt es. Reicht die Fläche nach
Wallonien, müssen die Dateien des Geländes den wallonischen Teil decken. Die Gebäude einer Karte über Regionsgrenzen kommen
aus OpenStreetMap. Eine Region zählt ab 1 m² der Fläche, auch als schmaler Streifen am Rand. Das Meer vor der Küste ist keine Region, eine Karte eines Strands ist also eine Karte in Flandern. Die [Quellenübersicht](../regions/belgium-reference.md)
nennt die Dienste (ADR 0280). Quellenangaben: „Bron: Grootschalig Referentie Bestand Vlaanderen, Orthofotomozaïek Vlaanderen, DHMV II, Digitaal Vlaanderen“, „Source :
UrbIS (Paradigm, Région de Bruxelles-Capitale)“ oder „Source : Service public de Wallonie (SPW) - MNT 2021-2022,
orthophotos, PICC - https://geoportail.wallonie.be“ und „© OpenStreetMap contributors, ODbL“. Brüssel und Wallonien haben keine Punktwolken (Brüssel: ZIPs von 1,7 GB je Kachel; Wallonien: nur Provinz-ZIPs ohne
Einzelkachel). Genehmigungshinweise (ADR 0285): `permits` fragt je berührter Region Gemeinden und Provinzen
(`geo.api.vlaanderen.be`, UrbIS, SPW), die Natura-2000-Gebiete, Naturreservate, Naturgebiete, National- und Naturparks und
Ramsar-Gebiete (`www.mercator.vlaanderen.be`, `ows.environnement.brussels`, SPW) und das geschützte Kulturerbe
(`www.mercator.vlaanderen.be`, `gis.urban.brussels`, SPW). Kein Dienst braucht einen Schlüssel. Nicht in den Daten: die
Waldbesitzer und Kulturerbe, das nur in einem Inventar steht. Die Bedingungen des SPW erlauben ein statisches Dokument wie die
Notizen und verbieten die Weitergabe der Daten über einen Webdienst.

### Emilia-Romagna

Die Emilia-Romagna ist die erste nutzbare Region Italiens. Alle Daten der Region sind offen (CC BY 4.0) und brauchen
keinen Schlüssel; freemapper lädt außerdem einmal den OpenStreetMap-Auszug Nordost-Italiens (etwa 630 MB). Eine Karte
liegt in ETRS89 / UTM 32N, auch bei Rimini.

- **Gelände.** Die LiDAR-Modelle der Region mit 0,5-m-Zellen (2022 bis 2025/26, Bologna und Modena aus eigenen
  Befliegungen), auf das 1-m-Raster der Karte gelesen. Sie decken etwa zwei Drittel der Region ab. Wo sie fehlen,
  kommen die Höhen aus dem 5-m-Modell der Region, und eine Warnung nennt den Anteil. Höhenlinien, Schummerung und
  Hangneigung sind dort gröber; kleine Böschungen, Kuppen und Senken fehlen.
- **Luftbild.** Die offenen Befliegungen der Region, die neueste obenauf. Wo keine die Karte abdeckt, bleibt die Vorlage
  weiß und der Lauf nennt den Anteil; liegt gar keine darunter (zum Beispiel in Ferrara), hat die Karte keine
  Luftbild-Vorlage. Die flächendeckenden AGEA-Luftbilder sind nur eingeschränkt nutzbar und werden nicht geladen.
- **Gebäude, Straßen, Wege und Landnutzung** aus OpenStreetMap.
- Noch kein Oberflächenmodell (also kein nDOM), keine Punktwolken und keine Genehmigungshinweise.
- Das Kartengebiet muss vollständig in der Emilia-Romagna liegen.

Der Server der Region lehnt Verbindungen eine Zeit lang ab, wenn er viele Anfragen in kurzer Zeit bekommt. Bricht ein
Lauf so ab, versuchen Sie es später noch einmal. Quellenangabe: „© Regione Emilia-Romagna, Comune di Bologna, Comune di
Modena (CC BY 4.0)“ mit dem Tag des Abrufs und „© OpenStreetMap contributors, ODbL“. Die
[Quellenreferenz](../regions/italy-reference.md) nennt die Dienste (ADR 0289).

### Trentino

Alle Daten der Autonomen Provinz Trient sind offen (CC BY 4.0) und brauchen keinen Schlüssel; freemapper lädt außerdem
einmal den OpenStreetMap-Auszug Nordost-Italiens (etwa 630 MB). Eine Karte liegt in ETRS89 / UTM 32N.

- **Gelände und Oberfläche.** Die LiDAR-Befliegung von 2014 mit 0,5-m-Zellen, auf das 1-m-Raster der Karte gemittelt.
  Aus beiden Modellen entsteht das nDOM. Die Provinz gibt sie als unkomprimierte Dateien von 500 m aus: Die erste
  Karte eines Ortes lädt je km² etwa 32 MB pro Modell; danach liegen sie im Zwischenspeicher.
- **Luftbild** von 2015 (20 cm) aus dem Kartendienst der Provinz.
- **Gebäude, Straßen, Wege und Landnutzung** aus OpenStreetMap.
- Gebäude, Rodungen und Wege, die seit 2014/2015 neu sind, fehlen in Höhenmodellen und Luftbild.
- **Vegetation** aus den Laser-Punktwolken derselben Befliegung (unbelaubt), je km² etwa 40 MB.
- **Genehmigungshinweise** nennen Natura-2000-Gebiete, Naturparks, den Nationalpark und Reservate der Provinz,
  geschützte Bauten und Stätten und die Gemeinden (`siatservices.provincia.tn.it`, `siat.provincia.tn.it`). Die
  Provinz hat noch nicht alle Bindungen kartiert; örtliche Reservate und die Waldeigentümer fehlen.
- Das Kartengebiet muss vollständig im Trentino liegen.

Quellenangabe: „© Provincia autonoma di Trento (CC BY 4.0)“ mit dem Tag des Abrufs und „© OpenStreetMap contributors,
ODbL“. Die [Quellenreferenz](../regions/italy-reference.md) nennt die Dienste (ADR 0326, 0334).

### Südtirol

Alle Daten der Autonomen Provinz Bozen, die freemapper nutzt, sind offen und brauchen keinen Schlüssel; freemapper
lädt außerdem einmal den OpenStreetMap-Auszug Nordost-Italiens (etwa 630 MB). Eine Karte liegt in ETRS89 / UTM 32N.

- **Gelände und Oberfläche** (CC0). Die Provinz hat Modelle mit 0,5-m-Zellen für die Siedlungsgebiete und mit
  2,5-m-Zellen für das ganze Land. Wo das feine Modell keine Höhe hat, gilt das grobe, und eine Warnung nennt den
  Anteil am Kartengebiet; Höhenlinien, Schummerung und Hangneigung sind dort gröber, kleine Böschungen, Kuppen und
  Senken fehlen. Je km² lädt eine Karte etwa 17 MB pro Modell.
- **Luftbild** von 2023 (CC BY 4.0) aus dem Kartendienst der Provinz.
- **Gebäude, Straßen, Wege und Landnutzung** aus OpenStreetMap.
- Noch keine Punktwolken.
- **Genehmigungshinweise** nennen Natura-2000-Gebiete, Naturparks, den Nationalpark, Biotope, Naturdenkmäler,
  Landschaftsschutzgebiete, geschützte Landschaftselemente, Trinkwasserschutzgebiete, Baudenkmäler, archäologische
  Zonen und die Gemeinden, alles aus dem WFS der Provinz (`geoservices1.civis.bz.it`, CC0). Der Ensembleschutz,
  bloße archäologische Risikozonen und die Waldeigentümer fehlen.
- Das Kartengebiet muss vollständig in Südtirol liegen.

Quellenangabe: „© Provincia autonoma di Bolzano - Alto Adige (CC0, CC BY 4.0)“ mit dem Tag des Abrufs und
„© OpenStreetMap contributors, ODbL“. Die [Quellenreferenz](../regions/italy-reference.md) nennt die Dienste
(ADR 0338, 0348).

### Norwegen

Norwegen ist nutzbar: Gelände und Oberflächenmodell kommen von Kartverket über Geonorge, offen und ohne Schlüssel.
Gebäude, Wege und Landnutzung kommen aus OpenStreetMap; freemapper lädt dafür einmal den Auszug des Landes
(etwa 1,4 GB). Eine Karte liegt in ETRS89 / UTM 32N westlich von 12° Ost, in UTM 33N bis 18° Ost, in UTM 34N bis 24° Ost und darüber in UTM 35N, je
nach Kartenmitte.

Was jede Quelle liefert:

- **Gelände.** Das Höhenmodell `las_dtm` des Dienstes `hoyde-dtm_somlos` hat 0,25-m-Zellen. freemapper liest es auf das
  1-m-Raster der Karte, in Stücken von 1 km Kantenlänge.
- **Oberflächenmodell.** Die Ebene `las_dom` des Dienstes `hoyde-dom_somlos`, auf demselben Raster. Daraus entsteht das nDSM.
- **Gebäude, Wege, Landnutzung.** Aus OpenStreetMap. Die FKB-Vektordaten von Kartverket gehören zu Norge digitalt und
  stehen einer Privatperson nicht offen.

Grenzen und Lücken:

- **Kein Luftbild.** Norge i bilder verlangt ein Token aus einem GeoID-Konto, das eine Privatperson nicht bekommt. Die
  Karte hat keine Luftbild-Vorlage, und der Lauf sagt es in einer Warnzeile.
- Wo Kartverket nicht geflogen hat, liefert der Dienst leere Kacheln. freemapper liest das als „keine Höhe“. Fehlt jede
  Höhe im Gebiet, bricht der Lauf ab und nennt das Modell.
- Noch keine Punktwolken.
- Genehmigungshinweise (`permits`): die Schutzgebiete (Nationalparks, Naturreservate, Landschaftsschutzgebiete und
  weitere) der Naturvernområder des Miljødirektoratet, ohne Schlüssel und unter NLOD 2.0 (ADR 0275), und die Fylker und
  Kommunen des Kartengebiets mit ihrer Nummer, aus dem Dienst der Verwaltungseinheiten von Kartverket (CC BY 4.0, ADR 0275,
  Nachtrag). Die Hinweise sagen
  außerdem, wie das Kulturminneloven Denkmäler schützt (archäologische Stätten vor 1537 und samische Stätten über
  100 Jahre, Sicherungszone 5 m), und bei einer Waldkarte, dass der Eigentümer einer Veranstaltung zustimmen muss.
  Die Denkmäler der Riksantikvaren liest freemapper nicht: ihre Bedingungen verlangen eine schriftliche Erlaubnis, bevor
  die Daten weitergegeben werden. Vorgeschlagene Schutzgebiete und die Eigentümer des Waldes fehlen.
- Das Kartengebiet muss vollständig in Norwegen liegen.

Quellenangabe: „Kilde: Kartverket (CC BY 4.0)“ mit dem Tag des Abrufs und „© OpenStreetMap contributors, ODbL“. Beispielkarten
zeigen [Bergen und die Nordmarka bei Sognsvann](../../examples/README.de.md#norwegen). Die
[Quellenreferenz](../regions/norway-reference.md) nennt die Dienste (ADR 0274).

### Finnland

Finnland ist nutzbar: Gelände, Luftbild, Gebäude und Landnutzung kommen vom Maanmittauslaitos (Landesvermessung Finnlands, NLS).
Gebäude und Landnutzung kommen aus der Topografischen Datenbank des NLS, Wege aus OpenStreetMap; freemapper lädt dafür
einmal den Auszug des Landes (etwa 780 MB). Eine Karte liegt für das ganze Land in ETRS89 / UTM 35N. Das ist dieselbe Projektion wie ETRS-TM35FIN
(EPSG:3067), in der der NLS veröffentlicht. Im Osten und im Südwesten läge UTM 36N oder 34N näher; der Maßstabsfehler
bleibt unter 0,2 %.

**Ohne Schlüssel läuft nichts.** Der NLS verlangt für alle Dienste einen kostenlosen API-Schlüssel. Man legt ihn im
Dienst „My Account“ (Oma tili) auf maanmittauslaitos.fi an und setzt ihn in der Umgebungsvariable
`FREEMAPPER_FI_TOKEN`. freemapper schreibt ihn weder in eine Datei noch in eine Meldung, ein Protokoll oder die
Projektdateien.

Was jede Quelle liefert:

- **Gelände.** Das Höhenmodell 2 m (aus Laserdaten) holt freemapper über den Dateidienst: ein Auftrag, der nach
  wenigen Sekunden fertig ist. freemapper liest es bilinear auf das 1-m-Raster der Karte. Ein Gebiet darf höchstens
  100 km² haben. Wo keine Höhe vorliegt, etwa im Meer, bleibt es leer. Ein Oberflächenmodell gibt es nicht; den nDSM
  rechnet freemapper aus den Laserpunkten (siehe unten).
- **Luftbild.** Die Ebene `ortokuva` des offenen Kachel-Dienstes mit 25-cm-Zellen, auf dem Raster der Karte und ohne
  Umrechnung. Eine große Karte nimmt eine gröbere Stufe (höchstens 1600 Kacheln). Fehlen Kacheln, nennt eine Warnung den
  Anteil; die Lücke ist weiß.
- **Punktwolken.** Die Laserdaten (0,5 Punkte je m², LAZ) holt freemapper über denselben Dateidienst nach dem Blatt
  der Karte (Blattschnitt 1:5000, 3 km × 3 km, etwa 5 MB je km²) und legt sie im Zwischenspeicher ab; aus ihnen
  entsteht die Vegetation als Kandidat, wie in anderen Ländern. Ein Blatt ohne Daten (Meer) nennt der Lauf in einer Zeile. Die Punkte
  liegen schon in ETRS-TM35FIN, es wird nichts umgerechnet. Weil der NLS kein Oberflächenmodell veröffentlicht, gilt der höchste Punkt je Zelle
  als Oberfläche; daraus entsteht der nDSM wie in Schweden (ADR 0282). Ohne Punktwolken (`vegetation=off`) gibt es keinen nDSM.
- **Gebäude und Landnutzung.** Die Topografische Datenbank (Maastotietokanta) des NLS über ihre OGC API Features.
  Gebäude sind die Sammlung `rakennus`; die Datenbank nennt die Nutzung nur als Code, also gilt jedes als Gebäude ohne
  bekannte Nutzung. Die Landnutzung kommt aus den Sammlungen für Moor und Sumpf (`suo`, `soistuma`), Seen und Flüsse
  als Flächen (`jarvi`, `virtavesialue`), Fels, Blockfelder und Sand (`kallioalue`, `kivikko`, `hietikko`), Äcker und
  Wiesen (`maatalousmaa`, `niitty`), Friedhöfe, Sport- und Erholungsflächen und Parks. Die Datenbank hat keine
  Waldfläche: der Wald der Karte kommt aus OpenStreetMap. Antwortet der Dienst nicht oder lehnt er den Schlüssel ab,
  bleiben gespeicherte amtliche Gebäude, sonst kommen sie aus OpenStreetMap; eine Warnung sagt, was gilt.

- **Genehmigungshinweise.** `permits` nennt die Natura-2000-Gebiete, die Naturschutz- und Wildnisgebiete des Finnischen
  Umweltinstituts (Syke, `paikkatiedot.ymparisto.fi`) und das geschützte Kulturerbe des Museovirasto
  (`geoserver.museovirasto.fi`: Bodendenkmäler, RKY-Umgebungen, Welterbestätten, geschützte Gebäude). Beide Dienste
  brauchen keinen Schlüssel; der Schlüssel des NLS geht nicht an sie.

Grenzen und Lücken:

- Der nDSM kommt aus den Laserpunkten, nicht aus einem Oberflächenmodell: Bei dünnen Punkten (0,5 je m²) ist er gröber als anderswo.
- Die Genehmigungshinweise nennen keine Gemeinde: Die Gemeindegrenzen des NLS brauchen den Schlüssel, und der geht nur
  an die Dienste des NLS. Nicht in den Daten sind die Eigentümer des Waldes (Metsähallitus und Private), der
  Landschaftsschutz, durch einen Gemeindeplan geschützte Gebäude und regionales Erbe.
- Der Umriss ist die Grenze aus OpenStreetMap mit etwa 1000 Punkten, mit Hoheitsgewässern und Åland; an den Grenzen
  ist er grob.
- Das Kartengebiet muss vollständig in Finnland liegen.

Quellenangabe: „Sisältää Maanmittauslaitoksen aineistoa (CC BY 4.0)“ mit dem Tag des Abrufs und „© OpenStreetMap
contributors, ODbL“. Der NLS hat den Wortlaut nicht bestätigt. Die [Quellenreferenz](../regions/finland-reference.md)
nennt die Dienste (ADR 0276, 0277, 0278, 0279). Beispiele: [Porvoo](../../examples/finland-porvoo-sprint/) (Sprint) und [Nuuksio](../../examples/finland-nuuksio-forest/) (Wald), siehe [Beispielübersicht](../../examples/README.de.md#finnland).

### Estland

Estland ist nutzbar: Gelände, Oberflächenmodell und Luftbild kommen vom Maa- ja Ruumiamet (Land- und
Raumentwicklungsamt), ohne Konto und ohne Schlüssel. Gebäude und Landnutzung kommen aus der Estnischen Topografischen
Datenbank (ETAK), Wege aus OpenStreetMap; freemapper lädt dafür einmal den Auszug des Landes (etwa 130 MB). Eine Karte
liegt für das ganze Land in ETRS89 / UTM 35N.

Was jede Quelle liefert:

- **Gelände.** Das Geländemodell mit 1-m-Zellen. freemapper liest aus der Datei eines 5-km-Blatts nur die Blöcke unter
  der Karte.
- **Oberflächenmodell.** Das Modell mit 1-m-Zellen, eine Datei von etwa 4 MB je km². Sie bleibt im Zwischenspeicher.
- **Luftbild.** In Ortschaften das Blatt von 1 km mit 10-cm-Zellen (20 bis 55 MB), sonst das Blatt von 5 km mit
  20-cm-Zellen (170 bis 350 MB). Wurde das Blatt von 1 km mehr als drei Jahre vor dem von 5 km beflogen,
  nimmt freemapper das neuere Blatt von 5 km. Die Schätzung vor dem Lauf nennt immer die großen Blätter. Das Bild der Karte hat
  Zellen von 20 cm.
- **Gebäude und Landnutzung.** ETAK über den Dienst der Umweltbehörde: Wohn- und Nebengebäude (ohne Fundamente und
  Ruinen), Grünanlagen, Äcker, Wiesen, Wald und Gebüsch, Moore und Sümpfe, Gewässer und befestigte Flächen. Private
  Höfe und Produktionshöfe gelten als Privatgelände.
- **Punktwolken.** Für die Vegetation (als Kandidat eingeschaltet, `vegetation=off` schaltet sie ab) lädt freemapper je
  1-km-Blatt die neueste Frühjahrsbefliegung ohne Laub (`tava`), etwa 20 bis 60 MB je km², rechnet sie nach UTM 35 um
  und behält sie im Zwischenspeicher. Sommerbefliegungen des Amtes (mit Laub) und die dichten Befliegungen der
  Ortschaften nimmt freemapper nicht. Die Grünschwellen sind an Befliegungen in Deutschland eingestellt und in Estland
  nicht im Gelände geprüft (ADR 0312).

Grenzen und Lücken:

- Die Kartenauswahlseite zeigt kein Luftbild, weil der Kartendienst des Amtes ein Wasserzeichen trägt.
- Ein Blatt, zu dem das Geoportal nichts liefert, bleibt leer; eine Warnung nennt den Anteil. Blätter an Küste und
  Grenze sind nicht geprüft.
- Das Kartengebiet muss vollständig in Estland liegen.

Genehmigungshinweise (`permits`) nennen die Schutzgebiete aus EELIS (Natura 2000, Schutzgebiete, geschützte
Einzelobjekte), die Kulturdenkmäler aus dem Register des Muinsuskaitseamet sowie Landkreis und Gemeinde. Die
Schutzzonen um die Denkmäler, wertvolle Gebäude aus Plänen und die Waldeigentümer (staatliche RMK und Private) stehen
nicht in diesen Daten (ADR 0323).

Quellenangabe: „Republic of Estonia Land and Spatial Development Board“ mit den Daten und ihrem Datum, in
`ATTRIBUTION.txt` zusätzlich die [Lizenz](https://geoportaal.maaruum.ee/opendata-licence); dazu
„© OpenStreetMap contributors, ODbL“. Geben Sie die Karte weiter, geben Sie den Lizenzlink mit. Die
[Quellenreferenz](../regions/estonia-reference.md) nennt die Dienste (ADR 0304, ADR 0312). Beispiele: [Tartu](../../examples/estonia-tartu-sprint/) (Sprint) und [Taevaskoja](../../examples/estonia-taevaskoja-forest/) (Wald), siehe [Beispielübersicht](../../examples/README.de.md#estland).

### Großbritannien

freemapper erstellt Schulhof-, Sprint- und Waldkarten in England, Schottland und Wales.
Je nach Kartenmitte liegt die Karte in ETRS89 / UTM 29N, 30N oder 31N. Die Geländedaten
stammen aus 1-m-LiDAR in England und Wales und in Schottland aus den LiDAR-Befliegungen des
Remote Sensing Portal: zuerst die 0,5-m-Kacheln des Scottish Land LiDAR Programme, sonst frühere
Befliegungen mit 0,5 oder 1 m. OSTN15 richtet das Gelände an OpenStreetMap aus. Eine Karte über die Grenze zwischen England und Wales oder zwischen England und Schottland liest das LiDAR beider Seiten. Wo LiDAR
fehlt, auch in einem Teil der Karte, füllt OS Terrain 50 die Höhen, und eine Warnung nennt den Anteil. Das 50-m-Archiv
belegt rund 162 MB im Cache und wird einmal geladen. Luftbilder sind nicht eingebunden.
Siehe die [britischen Beispielkarten](../../examples/README.de.md#england) und die
[Quellenreferenz](../regions/great-britain-reference.md).

England nutzt die Geofabrik-Auszüge der Grafschaften, Schottland und Wales jeweils den
Landesauszug. Das Kartengebiet muss vollständig in Großbritannien liegen (ADR 0231).

`freemapper permits` nennt die örtlichen Verwaltungen aus dem Register des Office for National
Statistics, ihre Codes, veröffentlichte walisische Namen und ihre Anteile am Kartengebiet.
Die Hinweise führen auch die Flächenanteile der SSSI-Schutzgebiete und veröffentlichte Links
zu Scheduled Monuments und Listed Buildings auf. Bei Listed Buildings prüft freemapper
die Registerpunkte. Nach einem erfolgreichen Abruf stehen die Daten offline zur Verfügung.
Die [Quellenreferenz](../regions/great-britain-reference.md) nennt die Register.

### Nordirland

Nordirland ist nutzbar für Schulhof-, Sprint- und Waldkarten. Gebäude, Wege und Landnutzung kommen aus
OpenStreetMap, aus dem Geofabrik-Auszug für Irland und Nordirland (etwa 400 MB bei der ersten Karte). Das Gelände ist
das OSNI Open Data 50 m DTM von Land & Property Services, offen unter der Open Government Licence v3.0 und ohne
Schlüssel. Die erste Karte lädt es einmal herunter (37 MB) und legt es im Cache als Raster von etwa 41 MB ab. Eine
Karte liegt je nach ihrer Mitte in ETRS89 / UTM 29N oder 30N; freemapper überträgt die Höhen aus dem Irish Grid mit der
veröffentlichten Sieben-Parameter-Transformation, die auf etwa 1 m genau ist.

Das Modell hat alle 50 m eine Höhe. freemapper interpoliert es auf 5-m-Zellen, aber Höhenlinien, Schummerung und
Neigung zeigen nur die grobe Form des Geländes; Böschungen, Kuppen, Gruben und kleine Hügel gehen verloren. Für einen
flachen Schulhof oder Park reicht das, für eine Waldkarte kaum.

Entlang vieler Flüsse und um Belfast und den Lough Neagh gibt es LiDAR mit 1-m-Zellen: das River Basin LiDAR der OSNI
(2004 bis 2014) und die Befliegungen des Department for Infrastructure (Belfast 2006, Lough Neagh 2017), ebenfalls
offen unter der Open Government Licence. Sie liegen als große ZIPs auf OpenDataNI. freemapper weiß aus einem
mitgelieferten Index, welche 1-km-Kacheln wo liegen, und liest aus diesen ZIPs nur die Kacheln unter der Karte, je
einige hundert kB bis wenige MB; die Schätzung der Gebietsseite und `estimate_download` nennen sie. Die Kacheln bleiben im Cache.
Wo sich Befliegungen überlagern, gilt die neueste. Wo das LiDAR liegt, hat das Gelände 1-m-Zellen, und das
Oberflächenmodell derselben Befliegung liefert das nDSM und die Vegetationskandidaten. Wo es Lücken hat, kommen die
Höhen aus dem 50-m-Modell, und die Karte warnt mit dem Anteil der Fläche, der nur diese groben Höhen hat. Eine Karte
ganz ohne LiDAR behält die Warnung zum 50-m-Modell. Manche Befliegungen haben kein Oberflächenmodell als Raster (das
meiste von 2010); dort gibt es kein nDSM.

Es gibt kein Luftbild. Die Genehmigungshinweise (Kapitel 12) nennen den Council, die Schutzgebiete der Northern
Ireland Environment Agency und die Denkmäler des Department for Communities. Das Kartengebiet muss ganz in Nordirland
liegen (ADR 0248). Beispielkarten zeigen [Armagh und Belvoir Park Forest](../../examples/README.de.md#nordirland);
die [Quellenreferenz](../regions/northern-ireland-reference.md) nennt Dienste, Lizenzen und bekannte Lücken.

#### Genehmigungshinweise in Nordirland

Alle Quellen sind offen unter der Open Government Licence v3.0 und brauchen keinen Schlüssel:

- **Council**: der Bezirk der Kommunalverwaltung aus den Grenzen des Office for National Statistics
  (`services1.arcgis.com`, derselbe Dienst wie in Großbritannien), mit ONS-Code und Anteil am Kartengebiet.
- **Schutzgebiete** der Northern Ireland Environment Agency (NIEA): Areas of Special Scientific Interest (ASSI),
  Special Areas of Conservation (SAC) und Special Protection Areas (SPA) aus den ArcGIS-Diensten des DAERA
  (`services-eu1.arcgis.com`). Ramsar-Gebiete und Naturschutzgebiete haben keinen Dienst; OpenDataNI
  (`admin.opendatani.gov.uk`) hat sie als je eine Datei der Provinz vom August 2020 (1,2 und 4,3 MB). freemapper hält
  beide im Cache und lädt sie nach 30 Tagen neu. Die örtlichen Naturschutzgebiete der Councils stehen in keinen offenen
  Daten, und die Hinweise sagen das.
- **Denkmäler** der Historic Environment Division des Department for Communities (`services2.arcgis.com`, monatlich
  aktualisiert): Flächen der Scheduled Monuments und Listed Buildings der Grade A, B+, B1, B2 und B, jedes Gebäude mit
  Link auf seinen Eintrag in der Buildings Database. Gebäude, die das Verzeichnis nur als „Record Only“ führt, fehlen.

Die Hinweise nennen die NIEA für Schutzgebiete (die Ausweisung eines ASSI nennt die Handlungen, die ihre Zustimmung
brauchen), die Historic Environment Division für Denkmäler (Scheduled Monument Consent) und den Council für seine
Flächen. Viele Wälder gehören dem Forest Service des DAERA, der für Veranstaltungen darin Genehmigungen erteilt; seine
Flächen stehen in keinen offenen Daten, daher sagen die Hinweise bei Wald im Kartengebiet, beim Forest Service oder
beim Eigentümer zu fragen. Die Hinweise sind eine Orientierung, keine Rechtsberatung.

### Österreich

Österreich ist nutzbar. Das Geländemodell (Höhenlinien, Schummerung, Hangneigung, Relief) und das
Oberflächenmodell (das nDOM, also Bäume und Vegetation) stammen aus der Laserscan-Befliegung des BEV, des
Bundesamts für Eich- und Vermessungswesen, das sie als offene Daten unter CC BY 4.0 ohne Schlüssel und ohne Konto
bereitstellt (Quellenangabe „© BEV (CC BY 4.0)“). Das Luftbild kommt als Kacheln von basemap.at (Quellenangabe
„Datenquelle: basemap.at (CC BY 4.0)“) mit etwa 0,2 m Bodenauflösung; für ein Gebiet von mehr als etwa 2 km
Seitenlänge nimmt freemapper eine gröbere Stufe, damit es nicht Tausende Kacheln abruft (ADR 0216). Wo basemap.at keine Kachel hat, ist das Bild weiß, und eine Warnung nennt den Anteil. Wege
und Flächennutzung kommen aus OpenStreetMap (ADR 0206, ADR 0215). Die Gebäude kommen in Tirol und in Wien aus den Diensten der beiden Länder: Dachflächen des Landes Tirol
(„Datenquelle: Land Tirol – data.tirol.gv.at (CC BY 4.0)“) und die Mehrzweckkarte der Stadt Wien („Datenquelle: Stadt
Wien – data.wien.gv.at (CC BY 3.0 AT)“). Überall sonst kommen sie aus dem Kartendienst des BEV („© BEV (CC BY 4.0)“,
Bauwerke des DLM). Ein Gebiet nimmt eine Quelle ganz. Liegt es näher als 1 km an der Landesgrenze von Tirol oder Wien,
gilt das BEV, damit sich die Quellen nicht mischen (ADR 0223, ADR 0228). Auf dem Land hat das BEV bis zu 40 % mehr
Gebäude als OpenStreetMap. Ein Quadratkilometer kostet bis zu 1 MB, ein Gebiet von 2 km Seitenlänge eine Anfrage.
Überlappende Grundrisse werden zu einer Fläche vereint. Antwortet der Dienst für Gebäude nicht, bleiben amtliche
Gebäude, die für das Gebiet schon gespeichert sind, und eine Warnung nennt ihr Datum. Sonst kommen die Gebäude aus
OpenStreetMap, ebenfalls mit Warnung. Der nächste Lauf fragt den Dienst wieder. Das Kataster (18 GB)
liest freemapper nicht.

Das Gelände wird per Bereichsanfrage aus den 50-km-Kacheln des neuesten Jahrgangs gelesen. Jede Kachel ist 8 bis
13 GB groß, freemapper lädt aber nie eine ganze: Ein Quadratkilometer kostet rund 4 MB je Modell und 6 MB für das
Luftbild. Die erste Karte lädt außerdem den OSM-Auszug Österreichs (etwa 820 MB) in den Cache. Die Kacheln liegen
im europäischen System LAEA (EPSG:3035); freemapper rechnet sie in das UTM-System der Karte um, in Zone 32 westlich
von 12° Ost (Vorarlberg, Tirol) und in Zone 33 östlich davon. Das Gebiet muss ganz in Österreich liegen; die Grenze
stammt von Natural Earth und ist auf einige hundert Meter genau. In den Alpen nimmt `--contour-interval auto` im
steilen Gelände 10 m; 5 m bleibt mit `--contour-interval 5`.

#### Genehmigungshinweise in Österreich

Für ein Gebiet in Österreich kommen die Hinweise aus der Sammlung der Schutzgebiete des Umweltbundesamts
(`dservices7.arcgis.com`, ADR 0224), nicht vom BfN und vom BKG. Der Dienst ist offen und braucht kein Konto; die Daten
stehen unter CC BY 4.0, die Quellenangabe lautet „© Umweltbundesamt, Zusammenstellung der INSPIRE-Dienste der Länder“.
freemapper liest Nationalparks, Naturschutzgebiete, Europaschutzgebiete (Natura 2000), Landschaftsschutzgebiete,
geschützte Landschaftsteile, Naturparks, Biosphärenparks und sonstige Schutzgebiete der Länder, auch ihre Zonen. Der
Naturschutz ist in Österreich Sache der Länder; der Hinweis sagt, was für alle gilt (die Verordnung zum Gebiet regelt, was
dort erlaubt ist, und Veranstaltungen, das Verlassen der Wege und Kraftfahrzeuge können verboten oder bewilligungspflichtig
sein) und nennt als Behörde die Bezirksverwaltungsbehörde oder die Landesregierung. Die Verwaltungseinheiten, in denen das
Gebiet liegt (Bundesland, politischer Bezirk und Gemeinde), kommen vom offenen WFS „Regionale Gliederungen“ der Statistik
Austria (`www.statistik.at`, ADR 0229, CC BY 4.0, Quelle „Datenquelle: Statistik Austria - data.statistik.gv.at“); in Wien
nennt er die 23 Gemeindebezirke als Gemeinden und die Stadt als Bezirk „Wien“. Zu Denkmälern gibt es keine Quelle mit der
Lage (ADR 0230): Das Bundesdenkmalamt veröffentlicht je Bundesland eine Liste der geschützten unbeweglichen Denkmale nach
Gemeinde und Adresse, aber ohne Position. Die Hinweise sagen das bei jedem Gebiet in Österreich, damit niemand „keine
Denkmäler“ liest, nennen das Landeskonservatorat des Bundesdenkmalamts als Stelle für Fragen und weisen darauf hin, dass
Zerstörung oder Veränderung eines geschützten Denkmals bewilligungspflichtig ist. Nicht gelesen werden Wasserschutzgebiete
und Schutzwälder; die Hinweise zu Waldbesitzern und Straßen fehlen noch.

### Eigene Adapter

Die Bundesländer oben sind ins Programm eingebaut. Ein weiteres Bundesland oder Land lässt sich als Ordner
ergänzen, wenn seine Dienste Standarddienste sind: ein WFS oder ein Dienst nach OGC API Features für das
Kataster, ein WMS und ein WCS für Luftbild und Höhenmodelle. Der Ordner heißt wie die Kennung des Adapters und
enthält eine `manifest.toml` und eine Grenzdatei. freemapper liest solche Ordner aus Ihrem Adapterordner:

| System | Adapterordner |
|---|---|
| macOS | `~/Library/Application Support/freemapper/adapters` |
| Linux | `~/.config/freemapper/adapters` |
| Windows | `%APPDATA%\freemapper\adapters` |

Die Variable `FREEMAPPER_ADAPTER_DIR` nennt einen anderen Ordner, mit absolutem Pfad; ein relativer Pfad wird
mit einer Warnung ignoriert. `freemapper adapters list` zeigt jeden Adapter mit Herkunft, dem Tag der letzten
Prüfung und den Servern, die er anfragt, und nennt in der letzten Zeile Ihren Adapterordner. Ein Ordner mit
einem Fehler wird ausgelassen, mit einer Warnung, die Datei und Zeile nennt; die anderen Adapter laden
trotzdem. Was am Manifest nicht stimmt, steht in der Warnung auf Englisch, mit einem festen Code in eckigen
Klammern. Ein Adapter in Ihrem Adapterordner mit der Kennung eines eingebauten ersetzt diesen, mit einer Warnung
(siehe „Eine Adresse selbst ändern“). Liegt er mit eigener Kennung auf dem Gebiet eines anderen
Adapters, nennt die Liste diesen: Eine Karte dort bekommt die Objekte beider.

Die Gebietsseite und der KI-Assistent lesen den Adapterordner beim Start. Läuft eines von beiden schon, wenn
Sie einen Adapter ergänzen oder ändern, schließen Sie es und starten Sie es neu; bis dahin kennt es den Adapter
nicht.

Ein Adapter lässt freemapper die Server anfragen, die er nennt, und keine anderen. Lesen Sie ein Manifest
trotzdem, bevor Sie es in Ihren Adapterordner kopieren: `[net] hosts` zählt jeden Server auf.

Ein Projektordner kann Adapter in seinem Ordner `adapters` mitbringen. freemapper lädt sie nur, wenn Sie es
sagen, mit `--adapters-from-project` bei `init`, `fetch`, `derive`, `export` oder `run`, und nennt dann jeden in
einer Warnung mit den Servern, die er anfragen darf. Die Gebietsseite und der KI-Assistent laden sie nie. Nutzen
Sie den Schalter für ein eigenes Projekt.

`freemapper adapters check <Ordner>` prüft den Ordner eines Adapters, ohne einen Server anzufragen: ob er laden
würde und was sein Autor wissen sollte. Mit `--live --bbox minLon,minLat,maxLon,maxLat` fragt der Befehl
zusätzlich die Dienste des Adapters für ein kleines Rechteck innerhalb seiner Grenze an (150 m mal 150 m
genügen) und sagt je Fähigkeit, was ankam:

```sh
freemapper adapters check ~/meine-adapter/elbaue
freemapper adapters check ~/meine-adapter/elbaue --live --bbox 12.2430,51.8350,12.2452,51.8364
```

Der Exit-Code ist 0, wenn der Adapter besteht, 1 bei Befunden und 2, wenn die Prüfung nicht laufen konnte.

Wie man einen Adapter schreibt, steht in der [Anleitung für Beitragende](../adapters/de.md), mit einem
[Tutorial](../adapters/tutorial.de.md), das einen Schritt für Schritt baut, und einer
[Referenz](../adapters/manifest-v1.de.md) aller Schlüssel des Manifests. Die Manifeste der eingebauten
Bundesländer in `crates/adapters/de/manifests/` sind Beispiele.

### Wenn ein Dienst umzieht

Für ein eingebautes Bundesland fragt freemapper nur die Server an, die dessen Adapter nennt. Zieht ein Amt einen
Dienst auf einen anderen Server um, scheitert der Abruf mit einer Meldung, die mit der abgelehnten Adresse
beginnt, das Bundesland nennt und mit einem Kommando endet. Mit diesem Kommando geben Sie dem Bundesland den
einen Host frei, bis eine neue Version von freemapper ihn selbst kennt:

```sh
freemapper adapters allow-host hessen neuer-server.hessen.de
```

Die Gebietsseite und der KI-Assistent lesen die freigegebenen Hosts beim Start. Ist der Abruf dort
gescheitert, schließen Sie die Seite (oder beenden Sie den Assistenten) und starten Sie sie nach dem Befehl neu;
bis dahin lehnt sie den Host weiter ab.

Nehmen Sie den Host aus der Meldung und prüfen Sie, dass er zum Amt des Bundeslands gehört. Melden Sie den Umzug
(Kapitel 17), damit die nächste Version den Host mitbringt. Bringt eine neue Version den Host
mit, sagt das nächste `find`, `init`, `fetch`, `derive`, `export` oder `run` in einer Warnung, dass Ihr Eintrag
überflüssig ist, und entfernt ihn. Die Gebietsseite und der KI-Assistent über MCP ändern die Datei nie.

Die freigegebenen Hosts stehen in `allowed-hosts.toml` in Ihrem Konfigurationsordner (`freemapper` unter
`~/Library/Application Support`, `~/.config` oder `%APPDATA%`), und nur dort: Ein Projektordner, eine
Umgebungsvariable von freemapper, ein Schalter eines Laufs oder der KI-Assistent über MCP können keinen Host
hinzufügen. Wo der Konfigurationsordner liegt, bestimmt das System, unter Linux und macOS über `HOME` und
`XDG_CONFIG_HOME`; wer diese Variablen für freemapper setzt, etwa die Konfiguration eines MCP-Clients, wählt
damit die Datei. Ein Host muss ein DNS-Name sein; eine IP-Adresse, `localhost`, ein Name des lokalen Netzes, ein
Platzhalter oder ein Port werden abgelehnt. Auch für einen freigegebenen Host gilt: freemapper verbindet sich
nur mit Servern im Internet. `freemapper adapters list` zeigt die freigegebenen Hosts je Bundesland, `freemapper
adapters disallow-host hessen neuer-server.hessen.de` nimmt einen zurück.

### Eine Adresse selbst ändern

`allow-host` fügt nur einen Host hinzu. Ist ein Dienst eines Bundeslands an eine neue Adresse umgezogen, können
Sie die Adresse auch selbst ändern, ohne auf eine neue Version zu warten: Ein eigener Adapterordner mit der
Kennung des Bundeslands tritt an die Stelle des eingebauten Adapters. Sie schreiben den Ordner nicht von Grund
auf; `adapters export` schreibt den eingebauten, und Sie ändern die wenigen Stellen, die umgezogen sind.

Der kurze Weg ist `freemapper sources`: `sources list hessen` zeigt die Adressen des Bundeslands, jede mit ihrem
Pfad im Manifest (`alkis.url`, `permits.wfs[0].url`, `net.hosts[1]`) und mit der Angabe, ob das gültige Manifest
das eingebaute oder Ihres ist. `freemapper sources set hessen alkis.url https://neu.example.org/wfs` ändert eine
Adresse in Ihrem eigenen Adapterordner. Gibt es den Ordner noch nicht, wird er zuerst aus dem eingebauten Manifest
angelegt, so wie `adapters export` es tut. Das ganze Manifest wird geprüft, bevor etwas geschrieben wird; eine
Änderung, die nicht bestünde, wird abgelehnt und nichts geschrieben. Auch eine Adresse auf einem Host, den das
Manifest nicht erklärt, wird abgelehnt, außer Sie geben `--add-host` an: Dann kommt der Host in `[net] hosts`, und
der Befehl sagt es. `sources diff hessen` zeigt, was Ihr Ordner gegenüber dem eingebauten Manifest ändert,
`sources check hessen` ist `adapters check` auf Ihrem Ordner, `sources get hessen alkis.url` gibt eine Adresse für
ein Skript aus, und `sources schema` listet die Schlüssel eines Manifests, die eine Adresse enthalten (`--json`:
als JSON-Schema). Der Befehl schreibt nur in Ihren eigenen Adapterordner, nie in einen Projektordner. Quellenangabe
und Lizenz bleiben, wie das Manifest sie nennt; halten Sie sie richtig, wenn der Dienst den Betreiber gewechselt
hat. Starten Sie danach den MCP-Server oder die Gebietsseite neu.

Zieht ein Dienst um, kann die Korrektur auch ohne Ihr Zutun und ohne neues Release ankommen: als signierte Liste der
Korrekturen. `freemapper sources update` holt sie von GitHub (das Pre-Release `sources`), prüft die Signatur mit
demselben Schlüssel wie `freemapper update` und speichert sie in Ihrem Einstellungsordner (`sources/`). Bei jedem
Start prüft freemapper die gespeicherte Liste erneut und ändert die eingebauten Manifeste damit; eine Korrektur gilt
nur, wo das Manifest noch die alte Adresse hat, und das ganze Manifest muss danach seine Prüfung samt Host-Regeln
bestehen. Eine ungültige oder veränderte Liste wird nicht verwendet, mit einer Warnung; dann gelten die Adressen
des Programms. Ihr eigener Adapterordner hat Vorrang und bleibt unberührt. Ohne Ihr Zutun fragt nichts GitHub:
`sources update --mode on` schaltet eine tägliche Prüfung ein (nur bei Befehlen, die ohnehin das Netz brauchen,
nie mit `--offline`), `--mode off` schaltet sie wieder aus, `sources update --remove` löscht die gespeicherte Liste,
und `sources corrections` zeigt, was jede Korrektur an diesem Programm tut (`--json` für Skripte). Ein Programm, das
aus dem Quelltext gebaut ist, holt die Liste nicht. Die folgenden Schritte sind dasselbe von Hand.

1. Exportieren Sie das Bundesland. Die Kennung zeigt `freemapper adapters list`:
   `freemapper adapters export hessen ~/meine-adapter`. Das schreibt den Ordner `~/meine-adapter/hessen` mit dem
   Manifest (`manifest.toml`) und den Dateien, die es nennt (die Grenze, bei einigen Bundesländern die Grenzen
   der OSM-Auszüge). Der Befehl schreibt nie in einen Ordner, in dem Dateien liegen. Sachsen-Anhalt erklärt sein
   Orthofoto als Dienst, und ein solcher Adapter braucht einen eigenen Anbieter, um als Ersatz zu laden: Sein
   Export nennt den Anbieter `saxonyanhalt`, und seine Downloads landen dann in einem eigenen Cache-Ordner.
2. Ändern Sie die Adresse in `manifest.toml`: die `url` des umgezogenen Dienstes und, wenn der Host neu ist, den
   Host in `[net] hosts`. Erhöhen Sie `revision`, wenn sich die Daten einer Karte ändern. Rühren Sie nichts an,
   was Sie nicht brauchen.
3. Prüfen Sie den Ordner: `freemapper adapters check ~/meine-adapter/hessen`. Er nennt die eine Warnung
   `check.built-in-id` (die Kennung ist eingebaut, der Ordner ersetzt sie also); jeden anderen Befund beheben
   Sie. Mit `--live --bbox minLon,minLat,maxLon,maxLat` fragt er auch die Dienste an.
4. Legen Sie den Ordner in Ihren Adapterordner (`freemapper adapters list` nennt, wo er liegt, oder setzen Sie
   `FREEMAPPER_ADAPTER_DIR` auf einen absoluten Pfad). Ab dem nächsten Start ersetzt der Ordner den eingebauten
   Adapter.
5. Sehen Sie nach, dass es gewirkt hat: Jeder Start des Programms gibt die Warnung `adapter.replaces-built-in`
   aus, `freemapper adapters list` zeigt das Bundesland als `aus Ihrem Ordner`, und `adapters list --json` hat
   `"replaces_built_in": true`.
6. Zum Zurückgehen löschen Sie den Ordner. Beim nächsten Start ist der eingebaute Adapter wieder da.

Woran sich der Ersatz hält: Er fragt nur die Hosts an, die sein eigenes Manifest nennt; Hosts, die Sie mit
`allow-host` für den eingebauten Adapter freigegeben haben, gelten nicht mit. Quellenangabe und Lizenz sind die
des Manifests; halten Sie `[credit]` und die Lizenz richtig, wenn der Dienst die Lizenz wechselt. Eine neuere
Version von freemapper, die das eingebaute Bundesland ändert, erreicht kein Gebiet, dessen Ordner es ersetzt:
Hat der eingebaute Adapter eine höhere `revision`, sagen es `adapters check` (`check.built-in-newer`) und jeder
Start (`adapter.replacement-outdated`); exportieren Sie dann neu und übernehmen Sie Ihre Änderungen. Ein Ordner
in einem Projekt (`--adapters-from-project`) ersetzt nie einen eingebauten Adapter, und die Gebietsseite und der
KI-Assistent über MCP lesen nur Ihren eigenen Ordner.

Was ein Ordner nicht ersetzen kann: Im Export steht nur, was das Manifest beschreibt. Der Code des Bundeslands
gilt neben Ihrem Ordner weiter: das Kataster von Berlin, Baden-Württemberg, Bremen und Bayern, die
Laserpunktwolken, die Registerschichten und die Quellen der Genehmigungshinweise. Adressen, die in diesem Code
stehen, bleiben, wie sie sind: die Dienste Berlins, die das Programm mit Code abruft, das Kataster von Bremen,
die Feinkartierung Hamburgs, die Kachelübersicht des Orthofotos in Schleswig-Holstein, die Kacheladressen
Sachsens und die Quellen der Genehmigungshinweise, die keine Manifesttabelle beschreibt. Der
Adapter Polens ist Code und hat kein Manifest zum Exportieren. Ist der umgezogene Dienst einer davon, melden
Sie ihn (Kapitel 17) und helfen Sie sich bis zur nächsten Version mit `allow-host`.

Ein Assistent, der für Sie einen Dienst nachgetragen hat, schlägt die Änderung vor, zeigt sie und schreibt sie
erst, wenn Sie zugestimmt haben.

## 14. Später weiterarbeiten

- **Ihre Karte ist sicher:** Ein erneutes `run` (oder „bitte neu laden“) ändert eine vorhandene Karte
  nicht. Es aktualisiert nur die Vorlagen und die Kandidaten. Fehlen in der Karte Gebäude oder
  Überdachungen, weist freemapper darauf hin.
- **Neu schreiben:** `--force` ersetzt die Karte. Die alte bleibt als `.omap.bak` erhalten.
  Gibt es schon eine Sicherung mit anderem Inhalt, heißt sie danach `.omap.bak.1`, die nächste `.omap.bak.2`
  und so weiter. `.omap.bak` ist immer die jüngste. Das gilt auch für die Trainingskarte, ihre Ansichten und die OCAD-Karten
  (`.ocd.bak.1`). freemapper löscht keine Sicherung; nicht mehr benötigte können Sie selbst löschen.
- **Trainingskarte:** Auch sie bleibt bei einem erneuten `run --training`, wie sie ist. freemapper baut sie aus den
  Daten, Ihre Korrekturen in OOM kommen also nicht in sie hinein. Um nur die Trainingskarte neu zu schreiben, löschen
  Sie `<name>-training.omap` und rufen `run --training` auf. `run --training --force` ersetzt auch die Grundkarte
  (Kapitel 10).
- **Gewässer in einer älteren Karte:** Eine Karte, die vor dieser Version entstanden ist, enthält noch
  keine Gewässer. Ein erneutes `run` trägt sie nicht nach. Erst `run --force` schreibt die Karte neu,
  mit Gewässern, wie bei allen anderen Kartenobjekten. Die alte Karte bleibt als `.omap.bak` erhalten,
  die OCAD-Karte als `.ocd.bak`. Jedes `run` erneuert die Kandidaten und den Prüfausdruck (`--pdf-candidates`).
  Der Prüfausdruck zeigt die Gewässer deshalb auch ohne `--force`, die Kandidaten die Gewässer aus
  OSM und die schmalen aus dem Kataster.
- **Gebiet ändern:** `select` auf den vorhandenen Ordner und dann erneut `run`.
- **Ohne Internet:** `--offline` arbeitet mit den bereits geladenen Daten.
- **Datenstand:** freemapper lädt nur neu, was neu veröffentlicht wurde. Ändert sich eine Kachel beim
  Anbieter, gibt es eine Warnung „changed upstream“.

### In Gratic weiterzeichnen

[Gratic](https://gratic.app) ist ein Karteneditor im Browser. Hat Ihr Projekt eine Karte, steht auf der Gebietsseite und in
der Desktop-Anwendung der Knopf *In Gratic öffnen*:

1. Klicken Sie auf *In Gratic öffnen* und im Fenster auf *Weiter*. Gratic öffnet sich im Browser.
2. Melden Sie sich dort an oder legen Sie ein Konto an, und klicken Sie auf *Accept*. Dafür haben Sie 10 Minuten.
3. freemapper sendet die Karte. Sie öffnet sich im selben Browser-Tab.

Was Sie dazu wissen sollten:

- Gesendet werden die Grundkarte und die Kandidaten, wie sie im Projektordner liegen, mit Ihren gespeicherten Korrekturen
  aus OOM. In Gratic ist jede Kandidatenebene eine eigene Ebene und zunächst ausgeblendet. Als Hintergrund liegt das
  Luftbild von Esri darunter. Ihr eigenes Luftbild und die anderen Vorlagen kommen nicht mit.
- Die Symbole kommen aus freemappers Symbolsatz in der Größe Ihrer Karte. Haben Sie in OOM Farben oder Breiten eines
  Symbols geändert, sehen Sie in Gratic trotzdem das ursprüngliche.
- Dafür schreibt freemapper eine Datei im Format von Gratic (`.gratic`). Kann es eine Karte nicht so schreiben, etwa weil
  Sie in OOM ein eigenes Symbol angelegt oder eines verdoppelt haben, oder lehnt Gratic die Datei ab, sendet es wie früher
  nur die Grundkarte als `.omap` und sagt es Ihnen mit dem Grund; hat Gratic die Datei abgelehnt, steht dort Gratics
  Begründung.
  Bei sehr großen Karten bleiben die größten Kandidatenebenen weg; welche, steht dann neben dem Knopf.
- Jedes Mal entsteht in Gratic eine neue Karte. Was Sie dort ändern, kommt nicht in den Projektordner zurück.
- Vor *Accept* wird nichts gesendet. Bis dahin können Sie in freemapper abbrechen.
- Gratic nimmt Dateien bis 16 MB mit höchstens 50 000 Objekten, als `.omap` bis 13 MB.
- Die Karte liegt danach auf dem Server von Gratic. Kann sie Daten mit Veröffentlichungsbeschränkung enthalten, etwa die Gebäude
  aus Byggnad in Schweden, warnt freemapper vorher. Mit „Nur offene Quellen“ entsteht eine Karte ohne sie.
  Bei schwedischen Karten kommt die Warnung immer, denn freemapper sieht der fertigen Karte die Herkunft der Gebäude nicht an.
- Die Quellenzeilen müssen auf der Karte bleiben (Kapitel 16).

### Auf dem Android-Tablet weiterzeichnen

Mit OpenOrienteering Mapper für Android lässt sich die Karte im Gelände bearbeiten. `freemapper share` bringt das Projekt
aufs Tablet und die Änderungen zurück. Dieser Weg und die App freemapper-transfer sind nur für die Weiterbearbeitung mit OOM
gedacht. Die erzeugte OCAD-Datei bearbeitet man mobil stattdessen mit der OCAD App weiter.

**Das Tablet einrichten** (einmal, ab Android 8):

1. Installieren Sie OpenOrienteering Mapper. Die [Downloads von OOM](https://github.com/OpenOrienteering/mapper/releases/latest) enthalten Dateien für Android; auf
   fast alle Tablets passt die mit `Android-arm64-v8a.apk` am Ende.
2. Öffnen Sie auf dem Tablet [freemapper.de/de/app](https://freemapper.de/de/app/), laden Sie die APK-Datei der App
   freemapper-transfer und tippen Sie sie an. Beim ersten Mal fragt Android, ob der Browser Apps installieren darf.
3. Starten Sie die App, tippen Sie auf „Ordner wählen“ und öffnen Sie den Ordner `OOMapper`. Gibt es ihn noch nicht, legen
   Sie ihn dort an. Bestätigen Sie mit „Diesen Ordner verwenden“ und „Zulassen“.

Das [Handbuch der App](https://github.com/HenryJobst/freemapper-transfer/blob/main/docs/manual/de.md#installieren) zeigt jeden Schritt mit Bildern und hilft, wenn die
Installation nicht klappt. Es geht auch ohne sie, siehe unten.

**Das Projekt freigeben.** Am Rechner:

```sh
freemapper share mein-schulhof
```

![Seite von freemapper share mit QR-Code, Adresse, Code und dem, was vom Tablet zurückkam](images/share-de.webp)

Im Browser öffnet sich eine Seite mit QR-Code, Adresse und einem sechsstelligen Code; dasselbe steht im Terminal. Rechner und Tablet müssen im
selben Netzwerk sein. Lassen Sie den Befehl laufen, bis alles übertragen ist, und beenden Sie ihn mit Strg+C. Für den
Rückweg starten Sie ihn später einfach wieder. Fragt die Firewall unter Windows oder macOS, erlauben Sie
freemapper den Zugriff im privaten Netzwerk.

![Terminal mit der Ausgabe von freemapper share: Adresse, Code und QR-Code](images/share-terminal-de.webp)

**Mit der App:** Tippen Sie auf „Code scannen“ und richten Sie die Kamera auf den QR-Code. Dann tippen Sie auf „Projekt holen“;
die App legt das Projekt in den Ordner von OOM. Nach dem Zeichnen speichern und schließen Sie die Karte in OOM und tippen in
der App auf „Zurückschicken“. Sie schickt nur die geänderten und neuen Dateien.

**Ohne App:** Tippen Sie die Adresse im Browser des Tablets ein, zum Beispiel `192.168.178.23:8770`, und dann den Code.
Laden Sie das Projekt als ZIP-Datei und entpacken Sie es in den Ordner `OOMapper`. Zum Zurückschicken speichern und schließen
Sie die Karte in OOM, öffnen die Seite wieder und wählen die geänderten Dateien aus.

Was mit einer zurückgeschickten Datei geschieht:

| Lage am Rechner | Ergebnis |
|---|---|
| Datei seit dem Holen unverändert | wird ersetzt, die alte bleibt als `.bak` |
| Datei inzwischen geändert | bleibt; die vom Tablet liegt als `<name>-tablet-<Zeit>` daneben |
| Datei war noch nicht da, zum Beispiel ein GPS-Track | wird gespeichert |
| Vorlagen und Kandidaten, die freemapper selbst schreibt | bleiben; die vom Tablet liegt daneben |
| Datei kam über den Browser | ersetzt nie eine vorhandene, sondern liegt daneben |
| Karte ist unvollständig, zum Beispiel weil der Speicher des Tablets beim Sichern voll war | ersetzt nie eine vorhandene, sondern liegt daneben; die Meldung sagt es |

Alles, was zurückkommt, bewahrt freemapper zusätzlich unverändert in `returns/` im Projektordner auf und löscht dort nichts.
Eine Rückgabe darf höchstens 1 GiB und 1000 Dateien enthalten.
Rechnet gerade ein `run`, wartet die Rückgabe, bis er fertig ist.

Beachten Sie:

- Die Übertragung ist nicht verschlüsselt. Nutzen Sie sie im Heimnetz oder über Ihren eigenen Hotspot, nicht in einem
  offenen WLAN.
- Ist die Karte am Rechner in OOM offen, während sie ersetzt wird, schließen Sie sie dort ohne Speichern und öffnen sie
  neu.
- Nach der Arbeit im Gelände kein `run --force`: Es schreibt die Karte aus den Daten neu. Ihre Arbeit steckt dann nur
  noch in der Sicherung `.omap.bak`.
- Findet das Tablet die Adresse nicht, hat der Rechner vielleicht mehrere Netzwerke (VPN, Docker). Nennen Sie die Adresse
  des WLANs mit `--address`. Manche Gäste-WLANs lassen Geräte nicht miteinander sprechen; dann hilft ein Hotspot.

## 15. Meldungen und was zu tun ist

freemapper kennt Deutsch und Englisch und 19 weitere Sprachen (siehe unten). Die Sprache kommt aus `--lang de` oder `--lang en`, sonst aus der
Umgebungsvariable `FREEMAPPER_LANG`, sonst aus der Sprache des Systems (`LANG`), sonst ist sie Englisch. Unter
Windows ist `LANG` meist nicht gesetzt; dort hilft `--lang de`.

Das Programm spricht außerdem Polnisch, Tschechisch, Dänisch, Spanisch, Estnisch, Finnisch, Französisch, Ungarisch,
Italienisch, Litauisch, Lettisch, Norwegisch (Bokmål), Niederländisch, Portugiesisch, Russisch, Slowakisch,
Slowenisch, Schwedisch und Ukrainisch (`--lang pl`, `--lang cs` und so weiter). Diese Texte sind maschinell
entworfen, kein Muttersprachler hat sie gelesen, und Fehler sind möglich. Korrekturen sind willkommen, als Issue oder
als Pull Request: Die Texte liegen je Sprache in `crates/freemapper-cli/i18n/<Sprache>/freemapper.ftl` und
`crates/freemapper-adapter-api/i18n/<Sprache>/notes.ftl`, die Anleitung steht in `crates/freemapper-cli/i18n/README.md`.

Übersetzt sind die Zeilen, die das Programm am Ende eines Schritts ausgibt, etwa „… geschrieben“ und die Hinweise
nach `run` und `export`, und die Fehlermeldungen. Eine Fehlermeldung beginnt mit `Fehler:` (englisch `error:`),
das Programm endet dann mit dem Exit-Code 1. Auch der MCP-Server und die Gebietsseite melden Fehler in der
Sprache des Programms. Englisch bleibt in einer deutschen Fehlermeldung, was ein Server, das Betriebssystem oder
ein Parser dazu sagt.

Auch die Fortschrittszeilen und die Warnungen kommen in der Sprache des Programms; eine Warnung beginnt mit
`Warnung:` (englisch `warning:`). Auch die Hilfe (`--help`, `freemapper help <Befehl>`) und die Meldungen zu falschen Aufrufen sind übersetzt; nur die Platzhalter der Aufrufzeile wie `[OPTIONS]` und `<DIR>` bleiben. Der MCP-Server beschreibt dem Assistenten seine Werkzeuge in der Sprache des Programms und antwortet in ihr; mit `--lang en` hinter `mcp` bleibt er englisch. Die Gebietsseite nimmt die Sprache
des Programms, wenn `--lang`, `FREEMAPPER_LANG` oder das System eine nennt; sonst richtet sie sich nach der
Sprache des Browsers. Die Tabelle nennt die Meldungen im deutschen Wortlaut und in Klammern im englischen, wie
freemapper sie mit `--lang en` zeigt. Steht nur der englische Wortlaut da, meldet freemapper die Zeile in beiden
Sprachen so: Das sind Einzelheiten zu Servern und Dateiformaten. Die wichtigsten Meldungen:

| Meldung (Anfang) | Bedeutung | Was tun |
|---|---|---|
| `Das Kartengebiet liegt außerhalb der unterstützten Bundesländer` (englisch: `the map area lies outside the supported states`) | Das Gebiet liegt in keiner Region, für die freemapper Datenquellen hat; `freemapper adapters list` zeigt sie. | Ein anderes Gebiet wählen. |
| `Das Kartengebiet liegt auf beiden Seiten einer Landesgrenze` (englisch: `the map area lies on both sides of a country border`) | Karten über diese Grenze gibt es noch nicht. | Das Gebiet innerhalb eines Landes zeichnen. |
| `Ein anderer freemapper-Lauf verwendet diesen Ordner (seit …` (englisch: `another freemapper run is using this folder`) | Ein zweites freemapper (ein Terminal, ein KI-Assistent oder die Gebietsseite) arbeitet in diesem Projektordner. Die Datei `.freemapper-run.lock` im Ordner zeigt es an. | Warten Sie, bis der andere Lauf fertig ist, oder beenden Sie ihn. Ein abgebrochener Lauf lässt die Datei zurück; nach einer Minute ohne Lebenszeichen wird sie von selbst ersetzt. |
| `Das Kartengebiet mit Puffer misst … m, mehr als 4000 m je Seite` (englisch: `map area plus buffer is … more than 4000 m per side`) | Das Gebiet ist zu groß. | Kleiner zeichnen oder in mehrere Karten teilen, oder die Grenze erhöhen (siehe „Große Gebiete“ unten). |
| `Das Luftbild dieses Kartengebiets bräuchte etwa … MiB zum Dekodieren` (englisch: `the orthophoto of this map area would need about … MiB to decode`) | Das Gebiet liegt unter der Seitengrenze, sein Luftbild (0,2 m je Pixel) ist aber größer als die Grenze zum Dekodieren. Der Lauf endet vor dem Download. | Die Grenze mit `FREEMAPPER_MAX_IMAGE_MIB` erhöhen oder das Gebiet verkleinern. |
| `das Geländemodell MDT-2m (DGT) lässt sich nur nach einer Anmeldung herunterladen` (englisch: `the terrain model MDT-2m (DGT) needs a login to download`) | Für eine Karte in Portugal fehlen Geländekacheln im Kachelordner. Die Meldung nennt jede Kachel mit Link und den Ordner; dieselbe Liste steht in `terrain-tiles.md` im Projektordner. | Die Kacheln nach der Anmeldung herunterladen, in den genannten Ordner legen und freemapper erneut starten ([Portugal](#portugal)). |
| `Zu „…“ gibt es kein Gebiet` (englisch: `no area found for …`) | Der Ort wurde nicht gefunden, oder das Gelände besteht in OSM aus mehreren Teilen. | Anders schreiben, das Gebiet im Browser zeichnen, oder mit `--osm <id> --part <n>` einen Teil wählen. |
| `… ist eine Fläche aus … getrennten Teilen (…)` (englisch: `… is an area of … separate parts (…)`) | Das OSM-Objekt besteht aus mehreren getrennten Flächen. In Klammern stehen ihre Größen, die größte zuerst. | Mit `--part <n>` einen Teil wählen (1 ist der größte), im MCP mit `part`. Oder den Umriss als GeoJSON speichern und `--geojson` nutzen. |
| `… hat … Teile; einen Teil … gibt es nicht` (englisch: `… has … parts; there is no part …`) | Die Nummer bei `--part` ist größer als die Zahl der Teile. | Eine kleinere Nummer wählen. |
| `… nicht gefunden. Nominatim führt nur OSM-Objekte mit Tags …` (englisch: `… not found. Nominatim lists only tagged OSM objects …`) | Nominatim kennt das OSM-Objekt nicht. Oft ist es ein äußerer Weg einer Multipolygon-Relation ohne eigene Tags. | Die Relation nehmen (`--osm relation/…`), oder den Umriss als GeoJSON speichern und `--geojson` nutzen. |
| `--part wählt einen Teil eines OSM-Gebiets und braucht --osm` (englisch: `--part picks a part of an OSM area and needs --osm`) | `--part` gilt nur zusammen mit `--osm`. | Die OSM-Kennung suchen und `--osm <id> --part <n>` angeben. |
| `MultiPolygon mit … Teilen` (englisch: `MultiPolygon with … parts`) | Das gewählte Gelände besteht aus mehreren Teilen. | Im Browser ein zusammenhängendes Gebiet zeichnen. |
| `Warnung: Im Kartengebiet wurden keine ALKIS-Gebäude gefunden` (englisch: `warning: no ALKIS buildings found in the map area`) | Im Gebiet gibt es keine Gebäude, z. B. im Wald. | Nichts, wenn das stimmt. Sonst später erneut laden. |
| `Warnung: Das Luftbild-Modell ist nicht verfügbar (…)` (englisch: `warning: the aerial photo model is unavailable (…)`) oder `Warnung: Das Luftbild-Modell ist nicht im Cache (… fehlt)` | Das Modell ließ sich nicht laden, ist beschädigt oder fehlt im Zwischenspeicher. Die Karte entsteht ohne den [Bewuchs aus dem Luftbild](#bewuchs-aus-dem-luftbild). | Mit Netzverbindung noch einmal `run` oder `fetch`. |
| `Warnung: Für diesen Kartenausschnitt gibt es kein Orthofoto; die Karte hat keinen Bewuchs aus dem Orthophoto` (englisch: `warning: there is no orthophoto for this map area; the map has no vegetation from the orthophoto`) | Für das Gebiet gibt es kein Luftbild. | Nichts. |
| `Warnung: die gespeicherten OSM-Daten enthalten die Wohngebiete nicht` (englisch: `warning: the stored OSM data lack the residential land`) | Die Einstellung wurde nach dem letzten Laden eingeschaltet. | `run` oder `fetch` erneut ausführen. |
| `Warnung: die vorhandene Karte nennt templates/candidates-photo.omap nicht` (englisch: `warning: the existing map does not list templates/candidates-photo.omap`) | Die Karte wurde behalten; der Layer liegt daneben. | In OOM über *Vorlagen > Vorlage öffnen…* laden oder die Karte mit `--force` neu schreiben. |
| `Warnung: Die Karte ist geschrieben, ihre Vorschau fehlt aber: …` (englisch: `warning: the map is written, but its preview is missing: …`) | Die Karte wurde geschrieben, `<name>-preview.webp` aber nicht, etwa weil die Platte voll ist oder ein Ordner dieses Namens im Weg steht. OCAD-Dateien und PDFs entstehen trotzdem. | Platz schaffen oder das Hindernis entfernen, dann noch einmal mit „Vorhandene Karte ersetzen“ (`--force`) laufen lassen. |
| `Das Kartengebiet reicht über die Grenze des Bundeslands hinaus` (englisch: `the map area reaches beyond the state border`) | Ein Teil des Gebiets liegt im Nachbarbundesland. Luftbild und Höhenmodelle kommen aus dem Bundesland der Gebietsmitte, ALKIS und OSM aus beiden Bundesländern. | Die Vorlagen bleiben leer, wo Luftbild und Höhenmodelle dieses Bundeslandes enden. Den Teil von Hand zeichnen. |
| `Warnung: Ein Teil des Kartengebiets liegt außerhalb der unterstützten Bundesländer` (englisch: `warning: part of the map area lies outside the supported states`) | Ein Teil des Gebiets liegt außerhalb aller unterstützten Bundesländer: im Ausland oder auf dem Meer (alle deutschen Bundesländer sind unterstützt). Zum Meer gehören die Ostsee vor Schleswig-Holstein und Mecklenburg-Vorpommern und das schleswig-holsteinische Wattenmeer, etwa zwischen Föhr und Dagebüll. Die Landesgrenzen dieser beiden Bundesländer lassen dieses Wasser aus. Dort gibt es keine Landesdaten, das Luftbild kann weiß sein, und ALKIS liefert weder Gebäude noch Nutzung. freemapper meldet das beim Laden, nicht schon bei der Größenschätzung. Ein Streifen bis 50 m hinter der Grenze löst die Warnung nicht aus. | Den Teil von Hand zeichnen oder das Gebiet verschieben. |
| `Warnung: … hat für … % des Kartengebiets keine Höhen (Meer, Ausland oder Datenlücke) …` (englisch: `warning: … has no heights for … % of the map area (sea, abroad or a gap in the data) …`) | Das Geländemodell des Landes hat dort keine Werte. Auf dem Meer und jenseits der Grenze ist das normal; sonst fehlt eine Befliegung. | An der Küste nichts. Sonst dort Höhenlinien und Geländeformen von Hand zeichnen oder das Gebiet verschieben. |
| `Warnung: Für diese Region gibt es noch kein Geländemodell; die Karte hat keine Vorlagen für Schummerung, Hangneigung, Relief und nDOM, keine Höhenlinien und keine Geländekandidaten …` (englisch: `warning: this region has no terrain model yet …`) | Die Region hat keine Höhendaten (heute keine). Die Karte entsteht aus Luftbild, Kataster und OpenStreetMap; die Randangaben nennen keine Äquidistanz. Eine Waldkarte bricht beim Abruf ab mit `Fehler: Eine Waldkarte braucht ein Geländemodell, und diese Region hat noch keines`. | Nichts; eine Sprint- oder Schulhofkarte erstellen. |
| `Warnung: Für die Kachel 726_5434 liegt auf dem Server keine Gebäudedatei; der Karte können dort Gebäude fehlen` (englisch: `warning: no building file for tile 726_5434 on the server; the map may lack buildings there`) | Bayern: Für ein 2-km-Quadrat im Bundesland hat der Server keine Gebäudedatei. Für Quadrate ohne Gebäude führt er eine leere Datei; fehlt sie ganz, wurde sie vermutlich verschoben. Die Karte entsteht ohne die Gebäude dieses Quadrats. freemapper fragt bei jedem Laden mit Netzverbindung erneut nach der Datei. | Später erneut laden. Bleibt die Warnung, bitte als Issue melden. |
| `Warnung: Ob <Adresse> noch aktuell ist, ließ sich nicht prüfen (…); freemapper verwendet die Datei aus dem Zwischenspeicher und fragt für die übrigen Dateien dieses Servers nicht mehr nach` (englisch: `warning: could not check whether <address> is still current (…); using the cached file, and the other cached files of this server without asking`) | Bayern: Der Server hat nicht geantwortet, als freemapper fragte, ob eine Datei im Cache noch die aktuelle ist. Die Karte entsteht mit den Dateien aus dem Cache. Die Warnung kommt je Datenart höchstens einmal. | Nichts. Für den neuesten Stand später erneut laden. |
| `Das Herunterladen von … ist gescheitert` / `ungültige ALKIS-Daten` (englisch: `download of … failed` oder `invalid ALKIS data`) | Ein Server war nicht erreichbar oder hat Unsinn geschickt. | Später erneut versuchen. Bereits geladene Daten bleiben erhalten. |
| Gebietsauswahl: „access blocked“ / 403 von OpenStreetMap, oder die Hintergrundkarte bleibt grau | Die Hintergrundkarte kommt von `tile.openstreetmap.org`. Dessen Kachelrichtlinie verlangt eine erkennbare Anwendung (`User-Agent`) oder ein gültiges `Referer`; der Browser schickt hier keinen `Referer`. Bis 0.9.1 lud der Browser die Kacheln selbst und bekam deshalb 403. Seit 0.9.2 holt der lokale Server die Kacheln mit `User-Agent: freemapper/<Version> (+https://github.com/HenryJobst/freemapper)` und gibt sie an den Browser weiter. | freemapper aktualisieren. Der Rechner braucht Internet. Antwortet der Server mit 502, steht der Grund in der Antwort (z. B. HTTP 403 oder keine Verbindung). Die Luftbilder der Bundesländer sind nicht betroffen. |
| `…: Der Server hat die Anfrage abgelehnt (HTTP 400)` (englisch: `… refused the request (HTTP 400)`) | Ein Dienst lehnt die Anfrage ab. | Erneut versuchen. Bleibt es dabei, einen Fehler melden. |
| `…: freemapper sendet keine Anfragen an diese Adresse: Der Adapter für … nennt den Host … nicht` (englisch: `… freemapper does not send requests to this address: the adapter of … does not name the host …`) | freemapper fragt für ein Bundesland nur die Server an, die dessen Adapter nennt. Ein Dienst ist auf einen anderen Server umgezogen, hat dorthin weitergeleitet oder in seiner Antwort dorthin verwiesen. Die Meldung beginnt mit der abgelehnten Adresse und endet mit dem Kommando, das den Host freigibt. | Wenn Sie dem Server vertrauen (er gehört erkennbar zum Amt des Bundeslands): das Kommando aus der Meldung ausführen, `freemapper adapters allow-host <Adapter> <Host>`, den Lauf wiederholen und den Umzug melden (Kapitel 17). Siehe „Wenn ein Dienst umzieht“ in Kapitel 13. Hat sich die Adresse selbst geändert, können Sie sie ohne neue Version berichtigen („Eine Adresse selbst ändern“, Kapitel 13). Bei einem eigenen Adapter den Host in `[net] hosts` des Manifests eintragen. |
| `…: freemapper sendet keine Anfragen an diese Adresse: …` mit einem anderen Grund (englisch: `… freemapper does not send requests to this address: …`) | freemapper verbindet sich nie mit einer Adresse dieses Rechners oder des lokalen Netzes, folgt höchstens drei Weiterleitungen in Folge und keiner Weiterleitung auf `http`. | Nichts freizugeben. Bei einem eingebauten Bundesland einen Fehler melden. |
| `…: Der Server hat den Bytebereich … nicht beachtet` (englisch: `… ignored the byte range`) | Der Server (Höhenmodelle von Hamburg oder Hessen) schickt das ganze Archiv statt der Kachel; freemapper bricht ab, statt über 1 GB zu laden. | Später erneut versuchen, sonst einen Fehler melden. |
| `Die Datei von … ist größer als … MB; abgebrochen` (englisch: `download of … is larger than … MB; stopped`) | Ein Server (OSM-Auszug, Downloadportal Schleswig-Holstein, vollständiges ALKIS oder Potsdamer Baumkataster) schickt weit mehr, als die Datei groß sein kann; freemapper bricht ab und löscht den Teil-Download. Bei den Bäumen steht die Meldung in den Klammern von `warning: potsdam tree cadastre unavailable`. | Später erneut versuchen, sonst einen Fehler melden. |
| `… gibt es auf dem Server nicht` (englisch: `… not found on the server`) mit der Adresse eines Archivs `Gitternetz_…_ASCII_XYZ.zip` oder `…_2_bw.zip` | Bremen: Das Archiv eines Höhenmodells liegt nicht mehr unter seiner Adresse. Sein Name enthält das Jahr des Laserscans; vermutlich hat das Landesamt einen neueren Scan veröffentlicht. Baden-Württemberg: Das 2-km-Archiv eines Blocks mit einer Kachel im Bundesland liegt nicht unter seiner Adresse; vermutlich hat das LGL es umbenannt oder ersetzt es gerade. | Einen Fehler melden (Kapitel 17). Mit `--offline` arbeitet freemapper mit den Kacheln weiter, die es schon geladen hat. |
| `no tile of the … covers the map area` | Hamburg: Das landesweite Archiv enthält keine Kachel für das Gebiet; vermutlich wurde es umbenannt. Saarland: Keines der Landkreis-Archive enthält eine Kachel für das Gebiet; vermutlich hat das LVGL sie durch eine neuere Befliegung ersetzt. Baden-Württemberg: Keines der 2-km-Archive enthält eine Kachel für das Gebiet; vermutlich hat das LGL die Kacheln darin umbenannt. Bremen: Das Archiv der Stadt enthält keine Kachel für das Gebiet. Hessen: Das Downloadcenter hat sich vermutlich geändert. Schleswig-Holstein und Mecklenburg-Vorpommern: Das Downloadportal hat sich vermutlich geändert. Nordrhein-Westfalen: Die Kachelliste von Geobasis NRW nennt keine Kachel für das Gebiet. Rheinland-Pfalz: Nach dem Doppelpunkt steht für jede Kachel der Grund, z. B. `not on the server (404)`, `not in LVermGeo RP's tile list` oder `no flight year in LVermGeo RP's tile list (Laserbefliegung)`. | Einen Fehler melden. |
| `Warnung: … Ein Archiv ließ sich nicht lesen (…); es wurde übergangen …` / `…; verwendet wird sein Verzeichnis aus einem früheren Lauf …` (englisch: `warning: … an archive could not be read (…); it was passed over …` / `…; its directory kept from an earlier run is used …`) | Saarland: Eines der sechs Landkreis-Archive des Höhenmodells ließ sich nicht lesen; die Adresse in der Klammer nennt es. Im ersten Fall lagen die Kacheln Ihres Gebiets in anderen Archiven, und die Karte ist vollständig. Im zweiten Fall hat freemapper die Kachelliste verwendet, die es von einem früheren Lauf aufgehoben hat; die Kacheln im Zwischenspeicher passen dazu, aber eine Kachel, die das LVGL seither ersetzt hat, fiele nicht auf. | Nichts, wenn es einmal vorkommt. Bleibt es dabei, hat das LVGL das Archiv umbenannt: bitte melden (Kapitel 17). |
| `Warnung: …: In Hamburg fehlt die Kachel …` (englisch: `warning: the … has no tile(s) … inside Hamburg`) | Im Archiv fehlen einzelne Kacheln. | Die Vorlagen bleiben dort leer. |
| `Warnung: …: In Hessen fehlt die Kachel …` (englisch: `warning: the … has no tile(s) … inside Hesse`) | Im Downloadcenter-Archiv der Gemeinde fehlen einzelne Kacheln. | Die Vorlagen bleiben dort leer. |
| `Warnung: Das Downloadcenter hat keine Datei für "…"` (englisch: `warning: the Downloadcenter has no file for "…"`) | Für den Ort (z. B. ein gemeindefreies Gebiet) gibt es im Downloadcenter keine Datei. Die Kacheln, die danach nach einem Semikolon genannt werden (falls vorhanden), blieben leer, weil keine andere Gemeinde sie enthält. | Kacheln aus Nachbargemeinden brauchen nichts; die genannten Kacheln bleiben leer. |
| `Warnung: Die Metadatenliste hat kein lesbares Bildflugdatum für die Kachel …` (englisch: `warning: the metadata list has no readable Bildflugdatum for tile …`) | In der HVBG-Metadatenliste fehlt für diese Kacheln das Befliegungsdatum. | Es fehlt nur das Datum im Projekteintrag. |
| `Warnung: Die neue HVBG-Metadatenliste … ließ sich nicht lesen …` (englisch: `warning: the new HVBG metadata list … could not be read …`) | Die neu veröffentlichte Liste ließ sich nicht lesen; die ältere gespeicherte Liste wird verwendet. | Bei Dauer freemapper aktualisieren. |
| `Warnung: …: In Schleswig-Holstein fehlt die Kachel …` (englisch: `warning: the … has no tile(s) … inside Schleswig-Holstein`) | Im Downloadportal fehlen einzelne Kacheln. | Die Vorlagen bleiben dort leer. |
| `the Downloadportal lists at most … tiles per request` | (Schleswig-Holstein, Mecklenburg-Vorpommern) Das Gebiet braucht mehr Kacheln, als das Downloadportal je Anfrage nennt. | Das Gebiet kleiner wählen. |
| `the Downloadportal answered with an error page` | Das Downloadportal (Schleswig-Holstein) liefert statt der Kachel eine Fehlerseite. | Später erneut versuchen; freemapper lädt die Kachel einmal selbst erneut. |
| `Warnung: Die DGM1-Kachel … liegt nicht im INSPIRE-ATOM-Verzeichnis` / `… lässt sich nicht lesen (…); ihre XYZ-Datei aus dem Downloadportal wurde verwendet` (englisch: `warning: DGM1 tile … is not in the INSPIRE ATOM directory` / `… does not read (…); used its XYZ from the Downloadportal`) | Das GeoTIFF der Geländekachel fehlt im INSPIRE-ATOM-Verzeichnis oder lässt sich nicht lesen (Fehlerseite, anderes Raster, Serverfehler); freemapper hat dieselbe Kachel als XYZ aus dem Downloadportal genommen. Scheitert auch das, nennt der Fehler beide Gründe. | Nichts; die Höhen sind dieselben. |
| `…: Die Kachelliste des Downloadportals ließ sich nicht lesen` (englisch: `the Downloadportal's tile list … could not be read`) | (Schleswig-Holstein, Mecklenburg-Vorpommern) Die Kachelliste ließ sich nicht lesen; die aus einem früheren Lauf wird verwendet. | Nichts, sofern die Daten dieselben sind. |
| `Warnung: Das Oberflächenmodell (bDOM …) ist älter als das Orthophoto (…)` (englisch: `warning: the surface model (bDOM …) is older than the orthophoto (…)`) | Das bDOM ist mindestens ein Jahr älter als das Luftbild (in Schleswig-Holstein ab der 2025er Hälfte). | Neubauten im nDOM ggf. von Hand prüfen. |
| `Warnung: Oberflächenmodell (LVermGeo SH bDOM) nicht verfügbar` (englisch: `warning: surface model (LVermGeo SH bDOM) unavailable`) | Das bDOM ließ sich nicht laden; ein Fehler dabei ist nur eine Warnung. Mit `…; kept the surface model fetched on …` bleibt das Oberflächenmodell eines früheren Abrufs desselben Gebiets erhalten, und das nDOM kommt weiter daraus (auch beim DOM1 der HVBG). | Mit `no nDSM template` fehlt die nDOM-Vorlage; später erneut versuchen. |
| `bDOM-Kachel … wird geladen (105 MB, … von …)` (englisch: `downloading bDOM tile … (105 MB, … of …)`) | Fortschrittsmeldung: freemapper lädt eine ganze Kachel, das dauert etwa 90 s. | Abwarten. |
| `geodaten.schleswig-holstein.de answered with a redirect (HTTP …) to …` | Das Downloadportal leitet auf eine andere Adresse um. freemapper folgt dem nicht, weil es diesen Server nur gegen die eigenen Zertifikate prüft. | Einen Fehler melden. |
| `… certificate …` (Server `geodaten.schleswig-holstein.de`) | Die Zertifikatsprüfung für das Downloadportal schlug fehl, etwa weil dessen Zertifizierungsstelle gewechselt hat. | freemapper aktualisieren, sonst einen Fehler melden. |
| `Warnung: …: In Mecklenburg-Vorpommern fehlt die Kachel …` (englisch: `warning: the … has no tile(s) … inside Mecklenburg-Vorpommern`) | Im Downloadportal der Landesvermessung fehlen einzelne Kacheln (nur innerhalb des Bundeslandes). | Die Vorlagen bleiben dort leer. |
| `… Zellen innerhalb der Kacheln von Mecklenburg-Vorpommern haben keine Höhe` (englisch: `… cells inside the Mecklenburg-Vorpommern tiles have no height`) | Einzelne Zellen innerhalb der Landeskacheln haben im Höhenmodell keinen Wert. | Die Vorlagen bleiben dort leer. |
| `… kein Datum für die mittlere Kachel …` (englisch: `… no date for the centre tile …`) | Für die Kachel in der Mitte des Kartengebiets nennt das Downloadportal kein Datum (Grenzkarte, Mitte außerhalb der Landeskacheln). | Nur das Datum im Projekteintrag fehlt. |
| `no TIFF in the WCS answer: …` | Der WCS-Dienst der Höhenmodelle von Mecklenburg-Vorpommern oder Niedersachsen hat statt des Bildes eine Fehlermeldung geschickt; ihr Text steht dahinter. In Niedersachsen kann das eine HTML-Seite „MapServer Message“ sein. freemapper versucht es dreimal, bevor es aufgibt. | Später erneut versuchen, bei Dauer einen Fehler melden. |
| `the WCS answered with an error: …` / `not a JPEG (…): …` | Der WCS-Dienst des Luftbilds von Mecklenburg-Vorpommern hat statt des Bildes eine Fehlermeldung oder etwas anderes als ein JPEG geschickt; der bereinigte Anfang der Antwort steht dahinter. | Später erneut versuchen, bei Dauer einen Fehler melden. |
| `…; das gespeicherte Modell behält sein vermerktes Datum` (englisch: `…; the stored model keeps its recorded date`) | Offline: Die Kachelliste ließ sich nicht lesen; das gespeicherte Höhenmodell wird verwendet und behält das Datum seines Eintrags. | Einmal online laden. |
| `Für dieses Kartengebiet ist nichts gespeichert (…)` (englisch: `no … stored for this map area`) | Offline (Mecklenburg-Vorpommern, Niedersachsen): Es ist kein Höhenmodell gespeichert, das das ganze Gebiet abdeckt. Die Meldung nennt die Datei, die freemapper gesucht hat. | Einmal online laden. |
| `Warnung: … nicht verfügbar (…); keine nDSM-Vorlage` (englisch: `warning: … unavailable (…); no nDSM template` (DOM1 von LAiV M-V, LGLN und LVermGeo RP)) | Das DOM1 ließ sich nicht laden; ein Fehler dabei ist nur eine Warnung. | Die nDOM-Vorlage fehlt; später erneut versuchen. |
| `Warnung: …: In Nordrhein-Westfalen fehlt die Kachel …` (englisch: `warning: the … has no tile(s) … inside North Rhine-Westphalia`) | Einzelne Kacheln des Gebiets fehlen (nur innerhalb des Bundeslandes): Entweder nennt die Kachelliste von Geobasis NRW sie nicht, oder sie nennt sie und der Server hat keine Datei (HTTP 404). Ein 404 wird vermerkt, sodass spätere Läufe nicht erneut fragen, bis die Liste eine neue Ausgabe hat. | Die Vorlagen bleiben dort leer. |
| `…, Kachel …: … Zellen des Kartengebiets haben keine Höhe` (englisch: `… tile …: … cells of the map area have no height`) | Einzelne Zellen einer gelieferten Kachel haben keinen Höhenwert (Nordrhein-Westfalen, Rheinland-Pfalz, Bayern, Schleswig-Holstein, Hessen, Hamburg, Thüringen). An einer Landesgrenze ist das die Regel: Die Kachel endet dort. | Die Vorlagen bleiben dort leer. |
| `Warnung: die Höhen dieses Kartengebiets stammen aus zwei Befliegungen des TLBG: 2014-2019 für …, 2020-2025 für die übrigen Kacheln; …` (englisch: `warning: the heights of this map area come from two surveys of the TLBG: …`) | Thüringen: Die neuere Befliegung hat nicht jede Kachel der Karte, die genannten Kacheln kommen deshalb aus der älteren. Zwischen den Flügen liegen bis zu elf Jahre. | Prüfen Sie Höhenlinien, Böschungen und das nDOM an den Rändern der genannten Kacheln im Gelände. |
| `Warnung: das Luftbild hat für … % des Kartengebiets kein Bild; dort ist es weiß` (englisch: `warning: the orthophoto has no image for … % of the map area; it is white there`) | Österreich, Finnland, Estland: Der Dienst hat für einen Teil des Kartengebiets keine Kachel, meist jenseits der Grenze. | Nichts; kartieren Sie diesen Teil mit den anderen Vorlagen. |
| `Warnung: … buildings are in the reference system …, not 3006 (SWEREF 99 TM), and are left out of the map` (auch `… areas of the land cover …`) | Schweden: Die Datei von Lantmäteriet nennt ein anderes Bezugssystem, als freemapper liest. | Melden Sie es unter <https://github.com/HenryJobst/freemapper/issues>; bis dahin fehlen der Karte diese Objekte. |
| `Die Kachelliste nennt kein Datum für die Kachel …` / `…: Die Kachel … hat kein Datum: Die Kachelliste von LVermGeo RP (Laserbefliegung) …` / `…: Die Kachelliste nennt die Kachel … in der Mitte des Kartengebiets nicht, deshalb gibt es kein Datum` / `…: Die Kachel … in der Mitte des Kartengebiets fehlt, deshalb gibt es kein Datum` (englisch: `the tile list gives no date for the …` / `the … tile … has no date: LVermGeo RP's tile list (Laserbefliegung) …` / `the tile list names no … tile … at the centre of the map area, so there is no date` / `the … tile … at the centre of the map area is missing, so there is no date`) | Für die Kachel in der Mitte des Kartengebiets steht in der Kachelliste von Geobasis NRW oder in der Befliegungsübersicht des LVermGeo RP kein Datum oder keine Kachel, oder diese Kachel fehlt. | Nur das Datum im Projekteintrag fehlt. |
| `…: … Zeilen der Kachelliste haben keinen brauchbaren Kachelnamen; übersprungen` / `… haben kein lesbares Datum` (englisch: `… rows of the … tile list have no usable tile name; skipped` / `… have no readable date`) | Einzelne Zeilen der Kachelliste von Geobasis NRW oder des Kachelindex von GeoSN (Sachsen) ließen sich nicht lesen. | Nordrhein-Westfalen: nichts; die übrigen Zeilen gelten. Sachsen: Die Kachel einer solchen Zeile gilt als fehlend. |
| `…: Die Kachelliste ließ sich nicht lesen (…); die Liste aus einem früheren Lauf wurde verwendet` (englisch: `the tile list of the … could not be read (…); used the one kept from an earlier run`) | Die Kachelliste von Geobasis NRW ließ sich nicht lesen; die aus einem früheren Lauf wird verwendet. | Nichts, sofern die Daten dieselben sind. |
| `…: Die Kachelliste des Servers ist vom … und damit älter als die aufbewahrte` (englisch: `the server's tile list of the … dates from …, older than the kept one`) | Der Server liefert eine ältere Kachelliste als die gespeicherte (ein Spiegel hinter dem Original); freemapper behält die neuere. | Nichts. |
| `Warnung: Kein Kreis-Auszug für Nordrhein-Westfalen liegt näher als 100 m am Gebiet; der nächste wird gelesen, …` (englisch: `warning: no North Rhine-Westphalia district extract within 100 m of the area; reading the nearest, …`) | Das Gebiet liegt mehr als 100 m von allen fünf Regierungsbezirken entfernt, etwa knapp hinter der Bundeslandgrenze. freemapper liest den nächsten Auszug. | Nichts; Objekte jenseits davon kommen nicht aus OSM. |
| `Von … kam kein vollständiger OSM-Auszug: …` (englisch: `download of … is not a complete OSM extract: …`) | Ein OSM-Auszug (etwa der eines Regierungsbezirks) ist unvollständig oder beschädigt. freemapper verwirft ihn. | Erneut versuchen; der Auszug wird neu geladen. |
| `Warnung: Der OSM-Auszug … im Zwischenspeicher ist beschädigt (…). freemapper hat ihn entfernt` (englisch: `warning: the cached OSM extract … is damaged (…); freemapper removed it`) | Ein OSM-Auszug im Zwischenspeicher ist abgeschnitten, etwa weil eine ältere Version zwei Läufe in dieselbe Datei schreiben ließ. freemapper entfernt ihn. | Nichts: Ein Lauf mit Internet lädt den Auszug neu. Mit `--offline` einmal mit Internet abrufen. |
| `Das Orthophoto wurde am … geflogen, die Bäume waren unbelaubt` / `…, die Bäume waren belaubt; ihre Kronen verdecken, was darunter liegt` (englisch: `the orthophoto was flown on …, with the trees bare` / `…, with the trees in leaf; their crowns hide what lies below them`) | Niedersachsen: Fortschrittsmeldung mit dem Flugdatum des Luftbilds. Von Mai bis Oktober gelten die Bäume als belaubt, sonst als unbelaubt. | Bei belaubtem Luftbild Wege, Zäune und kleine Objekte unter den Kronen im Gelände prüfen. |
| `Warnung: Das Oberflächenmodell (LGLN DOM1) ist vom …, das Orthophoto vom …` (englisch: `warning: the surface model (LGLN DOM1) is from …, the orthophoto from …`) | Das DOM1 ist mehr als 24 Monate älter als das Luftbild, in Niedersachsen meist 5 bis 9 Jahre. Neubauten und junge Bäume können im nDOM fehlen, abgerissene Gebäude noch darin stehen. | Das nDOM mit dem Luftbild vergleichen und Abweichungen im Gelände prüfen. |
| `Warnung: Orthophoto (LGLN WMS): kein Flugdatum, …` / `Warnung: Orthophoto (LGLN WMS): die STAC-Suche …; das gespeicherte Orthophoto und sein Flugdatum … bleiben` (englisch: `warning: orthophoto (LGLN WMS): no flight date, …` / `warning: orthophoto (LGLN WMS): the STAC …; kept the stored orthophoto and its flight date …`) | Die STAC-Suche des LGLN nennt kein Luftbild in der Mitte des Kartengebiets (`the STAC lists no image …`), oder sie schlug fehl (`the STAC search failed (…)`, der Grund steht in Klammern). Ein gespeichertes Luftbild bleibt mit seinem Flugdatum erhalten, sonst lädt freemapper das Luftbild ohne Datum. Ohne Flugdatum entfällt der Vergleich mit dem DOM1. | Später erneut laden. Bleibt es dabei, einen Fehler melden. |
| `Warnung: Geländemodell (LGLN DGM1): kein Datum …` / `Warnung: Oberflächenmodell (LGLN DOM1): kein Datum …` (englisch: `warning: terrain model (LGLN DGM1): no date …` / `warning: surface model (LGLN DOM1): no date …`) | Die STAC-Suche nennt kein Höhenmodell in der Mitte des Kartengebiets, oder sie schlug fehl (der Grund steht in Klammern, z. B. `not a STAC search answer: …`). Das Modell selbst ist geladen. | Nichts; nur das Datum im Projekteintrag fehlt. Ohne Datum des DOM1 entfällt der Vergleich mit dem Luftbild. |
| `the terrain model (LGLN DGM1) has no height in the map area` / `the surface model (LGLN DOM1) has no height …` | Der WCS-Dienst des LGLN lieferte für das ganze Gebiet nur Zellen ohne Höhe. freemapper schreibt keine Datei. Beim DGM1 bricht das Laden ab, beim DOM1 fehlt die nDOM-Vorlage. | Später erneut versuchen. Liegt das Gebiet in Niedersachsen und bleibt es dabei, einen Fehler melden. |
| `Warnung: …: Im Kartengebiet fehlt die Kachel …` (englisch: `warning: the … has no tile(s) … inside the map area`) | Einzelne Kacheln des Gebiets fehlen. Entweder nennt die Befliegungsübersicht `Laserbefliegung` sie nicht (gemeldet nur für Kacheln mit der Mitte im Bundesland), oder sie nennt kein Flugjahr und die Metalink-Datei keine Datei, oder der Server antwortet mit 404. freemapper vermerkt einen 404 und fragt erst nach 30 Tagen wieder. | Die Vorlagen bleiben dort leer. |
| `Warnung: …, Kachel …: Dieses 1-km-Quadrat hat in der Karte keine Höhen` (englisch: `warning: … tile …: this 1 km square has no heights in the map`) | Rheinland-Pfalz: Die Befliegungsübersicht nennt für diese Kachel kein Flugjahr oder keine lesbaren, zueinander passenden Flugtage, daher ist der Dateiname unbekannt. Endet die Meldung mit `and its Metalink names no file for it either`, kennt auch die Metalink-Datei die Kachel nicht. | Die Vorlagen bleiben dort leer. Bleibt es dabei, einen Fehler melden. |
| `Die Kachelliste von LVermGeo RP ließ sich nicht lesen (…); die Liste aus einem früheren Lauf wurde verwendet` (englisch: `the LVermGeo RP tile list could not be read (…); used the one kept from an earlier run`) | Die Befliegungsübersicht ließ sich nicht laden; freemapper nimmt die aus einem früheren Lauf für dasselbe Gebiet. | Nichts, sofern die Daten dieselben sind. |
| `… Einträge der Kachelliste haben keinen brauchbaren Kachelschlüssel; übersprungen` (englisch: `… features of the tile list have no usable tile key; skipped`) | Einzelne Einträge der Befliegungsübersicht ließen sich nicht lesen. | Nichts; die übrigen Einträge gelten. |
| `…: Der Metalink von LVermGeo RP ließ sich nicht lesen (…); der Metalink aus einem früheren Lauf wurde verwendet` / `…; die Kacheln, für die die Kachelliste kein Flugjahr nennt, bleiben deshalb ohne Höhen` (englisch: `the LVermGeo RP Metalink of the … could not be read (…); used the one kept from an earlier run` / `…, so the tiles its tile list gives no flight year for stay without heights`) | Die Metalink-Datei ließ sich nicht laden. Bei der ersten Meldung nimmt freemapper die gespeicherte, bei der zweiten bleiben die Kacheln ohne Flugjahr leer. | Später erneut laden. |
| `… not a tile list (Laserbefliegung): …` / `… not a GeoTIFF: …` / `… not a Metalink: …` / `the tile list holds … of the … tiles it matched` | Ein Server des LVermGeo RP hat statt der Befliegungsübersicht, der Kachel oder der Metalink-Datei etwas anderes geschickt, meist eine HTML-Fehlerseite; der bereinigte Anfang der Antwort steht dahinter. Die letzte Meldung heißt, dass die Übersicht unvollständig ankam. | Später erneut versuchen, bei Dauer einen Fehler melden. |
| `Orthophoto unverändert (date of creation …)` (englisch: `orthophoto unchanged (date of creation …)`) | Rheinland-Pfalz: freemapper verwendet das gespeicherte Luftbild weiter, weil der Kartendienst dasselbe Erstellungsdatum nennt (oder gerade keines und das Bild jünger als 30 Tage ist). Dieses Datum gilt als Flugdatum. | Nichts. |
| `Berliner ALKIS-Bauwerke, Baumkataster, Straßenbefahrung und Punktebenen werden geladen` (englisch: `downloading Berlin ALKIS structures, tree cadastre, street survey and point layers`) | Fortschrittsmeldung: freemapper lädt die Berliner Ebenen, im Stadtzentrum etwa 12 MB je km² (am Viktoriapark 9,8 MB). | Abwarten. |
| `Warnung: Berliner Ebene … nicht verfügbar (…); die gespeicherte Ebene bleibt` / `…; Ebene übersprungen` (englisch: `warning: Berlin … unavailable (…); keeping the stored layer` / `…; layer skipped`) | Eine Ebene des Geoportals Berlin (z. B. `bauwerke-linien` oder `sb-moebel`) ließ sich nicht laden. Fasst eine Ebene mehrere Objekttypen zusammen, wie `sb-moebel` die Bänke, Poller und Hydranten, fehlt sie ganz, wenn einer davon scheitert. Mit `keeping the stored layer` bleibt die gespeicherte Ebene, die das Gebiet noch abdeckt. Mit `layer skipped` fehlen ihre Kandidaten. Das Laden geht weiter. | Später erneut laden. |
| ``Keine Berliner ALKIS-Bauwerke gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf …`` (englisch: ``no Berlin ALKIS structures stored; run `freemapper fetch` online …``) | Offline: Für das Berliner Gebiet sind keine Bauwerke, Bäume und Überdachungen gespeichert. | Einmal online laden. |
| `Die gespeicherten Berliner Ebenen werden entfernt: Das Kartengebiet liegt nicht mehr bei Berlin` (englisch: `removing the stored Berlin layers: the map area is no longer near Berlin`) | Das Gebiet liegt nicht mehr an Berlin. freemapper löscht die gespeicherten Berliner Ebenen. | Nichts. |
| `Warnung: freemapper.toml: Eintrag … der Berlin-Ebenen ignoriert` / `… der NAS-Ebenen` / `… der Baumebenen` (englisch: `warning: freemapper.toml: ignored the Berlin layer entry` / `… the NAS layer entry` / `… the tree layer entry`) | Die Projektdatei nennt eine Berliner Ebene, eine Ebene des vollständigen ALKIS oder ein Stadtbaumkataster unter einem Namen, den freemapper nicht kennt, oder unter einem Namen, der auf einen anderen Ordner zeigt (`../`, `/`, `\`, Laufwerksbuchstabe, Steuerzeichen). Jemand hat die Datei von Hand geändert, oder sie stammt von anderswo. freemapper übergeht den Eintrag, löscht keine Datei dafür und lässt ihn beim nächsten Speichern weg. | Nichts. Haben Sie die Datei nicht selbst geändert, prüfen Sie, woher das Projekt stammt. |
| `Warnung: Berliner Ebene … nicht verfügbar (data/berlin leads out of the project folder)` (englisch: `warning: Berlin … unavailable (data/berlin leads out of the project folder)`) | Der Ordner `data/berlin` im Projekt ist ein Link auf einen Ort außerhalb des Projektordners. freemapper schreibt und löscht dort keine Berliner Ebene, also fehlen die Berliner Kandidaten. | Den Link durch einen normalen Ordner ersetzen und erneut laden. |
| `…: a link leads out of the project folder, so freemapper writes nothing there` | Der genannte Ordner (`data`, `templates` oder `ocad`) oder der Ordner der genannten Datei ist ein Link auf einen Ort außerhalb des Projektordners. Das kommt bei Projektordnern von anderen vor. freemapper bricht ab, bevor es dort etwas schreibt. Ist nur eine einzelne Datei im Projekt ein Link, ersetzt freemapper ihn durch eine normale Datei und macht weiter. | Den Link durch einen normalen Ordner ersetzen und den Befehl erneut ausführen. |
| `…: a link or outside the project folder, so freemapper does not copy it` | Eine Datei, die freemapper kopieren würde, ist ein Link oder liegt außerhalb des Projektordners. Als Warnung (`…; the OCAD map gets no background from it`) betrifft es ein Vorlagenbild oder seine World-Datei: Der OCAD-Karte fehlt diese Hintergrundkarte, der Rest wird geschrieben. Als Fehler betrifft es die Kartendatei vor ihrer Sicherung `.omap.bak` oder `.ocd.bak`. | Den Link durch die echte Datei ersetzen und den Befehl erneut ausführen. |
| `Die vollständigen ALKIS-Bauwerke (NAS) werden geladen` (englisch: `downloading the full ALKIS structures (NAS)`) | Fortschrittsmeldung: In Brandenburg, Bremen, Hessen, Mecklenburg-Vorpommern, Niedersachsen und Nordrhein-Westfalen lädt freemapper das vollständige ALKIS, etwa 1 MB je km². Danach nennt jede Ebene ihre Zahl, z. B. `780 ALKIS NAS sonstiges-bauwerk features` im Park Sanssouci. | Warten. |
| `Warnung: ALKIS-NAS-Ebene … nicht verfügbar (…); die gespeicherte Ebene bleibt` / `…; Ebene übersprungen` (englisch: `warning: ALKIS NAS … unavailable (…); keeping the stored layer` / `…; layer skipped`) | Eine Ebene des vollständigen ALKIS (z. B. `sonstiges-bauwerk`) ließ sich nicht laden. In der Klammer steht der Grund, z. B. `LGB ALKIS (NAS) answered adv:AX_… with an exception report: …`. Mit `keeping the stored layer` bleibt die gespeicherte Ebene, die das Gebiet noch abdeckt. Mit `layer skipped` fehlen ihre Kandidaten. Das Laden geht weiter. | Später erneut laden. |
| `… returned … of … features; choose a smaller area` | Steht in der Klammer der Warnung davor. Das Gebiet enthält mehr Objekte, als der Dienst in einer Antwort schickt, auch nachdem freemapper es vier Stufen tief geviertelt hat. | Das Gebiet kleiner zeichnen oder auf mehrere Karten aufteilen. |
| `… Objekte der ALKIS-NAS-Ebene … übersprungen: …` (englisch: `skipped … ALKIS NAS … features: …`) | Einzelne Objekte einer Ebene des vollständigen ALKIS haben eine Geometrie, die freemapper nicht lesen kann, z. B. `unsupported GML element Clothoid` oder `no geometry`. freemapper nennt sie und lässt sie weg. | Nichts. Fehlen viele, einen Fehler melden. |
| ``Keine vollständigen ALKIS-Bauwerke gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf …`` (englisch: ``no full ALKIS structures stored; run `freemapper fetch` online …``) | Offline: Für das Gebiet sind keine Ebenen des vollständigen ALKIS gespeichert. | Einmal online laden. |
| `Die gespeicherten vollständigen ALKIS-Ebenen werden entfernt: Das Kartengebiet liegt nicht mehr in einem Bundesland mit NAS-Dienst` (englisch: `removing the stored full ALKIS layers: the map area is no longer in a state with a NAS service`) | Das Gebiet liegt nicht mehr in Brandenburg, Bremen, Hessen, Mecklenburg-Vorpommern, Niedersachsen oder Nordrhein-Westfalen. freemapper löscht die gespeicherten Ebenen des vollständigen ALKIS. | Nichts. |
| `Warnung: Vollständige ALKIS-Ebenen übersprungen (data/alkis-nas führt aus dem Projektordner hinaus)` (englisch: `warning: full ALKIS layers skipped (data/alkis-nas leads out of the project folder)`) | Der Ordner `data/alkis-nas` im Projekt ist ein Link auf einen Ort außerhalb des Projektordners. freemapper schreibt und löscht dort keine Ebene, also fehlen die Kandidaten des vollständigen ALKIS. Derselbe Grund kann in der Klammer von `warning: ALKIS NAS … unavailable` stehen. | Den Link durch einen normalen Ordner ersetzen und erneut laden. |
| `Die Objekte des ATKIS Basis-DLM werden geladen` (englisch: `downloading the objects of the ATKIS Basis-DLM`) | Fortschrittsmeldung: In Bayern, Hessen, Mecklenburg-Vorpommern, Rheinland-Pfalz, Sachsen-Anhalt und Schleswig-Holstein lädt freemapper Objekte des Landschaftsmodells. Danach nennt je Ebene eine Zeile `… Objekte in der Ebene dlm-… des ATKIS Basis-DLM` ihre Zahl. Die Meldungen der Zeilen darüber gibt es hier mit „ATKIS Basis-DLM“ statt „ALKIS NAS“; sie bedeuten dasselbe. | Warten. |
| `Die städtischen Baumkataster werden geladen` (englisch: `downloading the city tree cadastres`) | Fortschrittsmeldung: freemapper lädt das Baumkataster der Stadt (Potsdam, Frankfurt (Oder), Hamburg, Lübeck, Kiel, Norderstedt, Leipzig, Köln, Dortmund, Frankfurt am Main). Danach nennt `… potsdam trees` ihre Zahl, z. B. `1964 potsdam trees` im Park Sanssouci. | Warten. |
| `Warnung: Baumkataster potsdam nicht verfügbar (…); das gespeicherte bleibt` / `…; Bäume übersprungen` (englisch: `warning: potsdam tree cadastre unavailable (…); keeping the stored one` / `…; trees skipped`) | Das Baumkataster der genannten Stadt (hier Potsdam) ließ sich nicht laden. Hat es mehrere Datensätze, reicht es, wenn einer fehlschlägt. Mit `keeping the stored one` bleiben die gespeicherten Bäume, die das Gebiet noch abdecken. Mit `trees skipped` fehlen die Baumkandidaten. Steht `data/trees leads out of the project folder` in der Klammer, ist dieser Ordner ein Link auf einen Ort außerhalb des Projekts. | Später erneut laden. Einen verlinkten Ordner vorher durch einen normalen ersetzen. |
| `… Bäume aus potsdam übersprungen: …` (englisch: `skipped … potsdam trees: …`) | Einzelne Bäume ließen sich nicht lesen, z. B. `no point`. freemapper nennt sie und lässt sie weg. | Nichts. |
| ``Kein städtisches Baumkataster gespeichert; rufen Sie `freemapper fetch` mit Netzverbindung auf …`` (englisch: ``no city tree cadastre stored; run `freemapper fetch` online …``) | Offline: Für das Gebiet sind keine Bäume aus dem Baumkataster gespeichert. | Einmal online laden. |
| `Die gespeicherten Baumkataster werden entfernt: Das Kartengebiet liegt nicht mehr in einer Stadt mit Baumkataster` (englisch: `removing the stored tree cadastres: the map area is no longer in a city with one`) | Das Gebiet liegt in keiner Stadt mehr, deren Baumkataster freemapper liest. freemapper löscht die gespeicherten Bäume. | Nichts. |
| `Warnung: Die Kartenvorlage K5 ist nicht verfügbar (…); übersprungen` (englisch: `warning: the K5 map template is unavailable (…); skipped`) | Die K5 ließ sich nicht laden. Die Vorlage fehlt, das Laden geht weiter. | Später erneut laden. |
| `k5 gibt es noch nicht; rufen Sie freemapper fetch oder run auf …` (englisch: `k5 is not made yet; run freemapper fetch or run …`) | Assistent oder Vorschau fragen nach der K5-Vorlage, aber es gibt sie nicht: Das Gebiet liegt nicht in Berlin, es wurde noch nicht geladen, oder das Laden schlug fehl. | In Berlin `fetch` oder `run` ausführen. |
| `Warnung: Das Kartengebiet liegt jetzt in den Daten eines anderen Bundeslands` (englisch: `warning: the map area now lies in another state's data`) | Das Gebiet liegt jetzt bei einem anderen Anbieter. | Nichts; freemapper lädt alles neu. |
| `Ohne Netzverbindung und nicht im Zwischenspeicher` / `Im Zwischenspeicher liegt kein OSM-Auszug` (englisch: `offline and not cached` / `no OSM extract cached`) | Mit `--offline` fehlen Daten. | Einmal mit Internet laden. |
| `Es sind noch keine Kacheln geladen` / `Das Kartengebiet braucht die Kacheln …, die nicht geladen sind` (englisch: `no tiles fetched yet` / `the map area needs tiles … that were not fetched`) | Es wurde noch nicht geladen, oder das Gebiet hat sich geändert. | `run` bzw. `fetch` ausführen. |
| `Die Karte gibt es schon (sie kann Ihre Arbeit enthalten)` (englisch: `map already exists (it may contain your work)`) | Es gibt schon eine Karte. | `--force` nur benutzen, wenn sie ersetzt werden soll. |
| `Der Karte fehlen die ALKIS-Überdachungen und Carports (522), die inzwischen Kartenobjekte sind` (englisch: `The map lacks the ALKIS canopies and carports (522) that are now map objects`) | Die Karte stammt aus der Zeit vor den ALKIS-Überdachungen. freemapper hat die Karte behalten, die Überdachungen fehlen darin. | Mit `run --force` neu schreiben. Die alte Karte bleibt als `.omap.bak`. Oder die Überdachungen aus den Kandidaten von Hand übernehmen. |
| `Warnung: … hat sich beim Anbieter geändert` (englisch: `warning: … changed upstream`) | Der Anbieter hat neue Daten veröffentlicht. | Nichts; die Vorlagen sind jetzt aktuell. |
| `Warnung: Aus Platzmangel lässt freemapper … weg` (englisch: `warning: freemapper skips the … for lack of disk space`) | Für diesen Teil (Oberflächenmodell, Aktualisierung des OSM-Auszugs, die Berliner Ebenen mit Bauwerken, Bäumen, Straßenbefahrung und Registern, die Berliner K5, das vollständige ALKIS, die Stadtbaumkataster oder die Objekte des Landschaftsmodells) ist auf dem Datenträger kein Platz, wenn 1 GB frei bleiben soll. freemapper lässt ihn aus. Ein gespeichertes Oberflächenmodell desselben Gebiets bleibt, ebenso der ältere OSM-Auszug und die gespeicherten Berliner Ebenen, Ebenen des vollständigen ALKIS und Bäume. Die Meldung nennt, wie viel der Teil braucht und wie viel frei ist. | Platz schaffen und `freemapper fetch` erneut ausführen. |
| `freemapper behält das am … geladene Oberflächenmodell für die nDSM-Vorlage` / `freemapper behält das zwischengespeicherte Oberflächenmodell der Kachel(n) … für die nDSM-Vorlage` (englisch: `freemapper keeps the surface model fetched on … for the nDSM template` / `freemapper keeps the cached surface model of tile(s) … for the nDSM template`) | Folgt auf die Meldung davor: Das Oberflächenmodell eines früheren Abrufs (bzw. die genannten Kacheln aus dem Zwischenspeicher) deckt das Gebiet noch ab, die nDOM-Vorlage kommt weiter daraus. | Nichts. |
| `Der Speicherplatz reicht nicht für …` (englisch: `not enough disk space for the …`) | Für Kartendaten, Geländemodell oder Luftbild ist kein Platz. Ohne sie entsteht keine Karte, deshalb bricht freemapper ab, bevor es etwas lädt. | Platz schaffen oder den Zwischenspeicher mit `--cache-dir` auf ein anderes Laufwerk legen, dann erneut starten. |
| `Der Datenträger ist voll, deshalb konnte freemapper … nicht schreiben` (englisch: `the disk is full, so freemapper could not write …`) | Der Datenträger lief beim Schreiben voll, etwa weil ein anderes Programm gleichzeitig Platz belegt hat. freemapper löscht die halbe Datei, im Zwischenspeicher bleibt nichts Kaputtes. | Platz schaffen und erneut versuchen. |
| `Warnung: Der Datenträger ist voll, deshalb verwendet freemapper den OSM-Auszug vom … aus dem Zwischenspeicher` (englisch: `warning: the disk is full, so freemapper uses the cached OSM extract from …`) | Der neue OSM-Auszug passte nicht mehr auf den Datenträger. freemapper nimmt den älteren. | Platz schaffen und später erneut laden. |
| `Warnung: Der freie Plattenplatz von … lässt sich nicht lesen` (englisch: `warning: cannot read the free disk space of …`) | Das System nennt den freien Platz nicht, etwa bei manchen Netzlaufwerken. freemapper lädt ohne Prüfung. | Nichts. Läuft der Datenträger voll, meldet freemapper `the disk is full`. |
| `freemapper … ist verfügbar (Sie haben …). Aktualisieren mit: freemapper update` (englisch: `freemapper … is available (you have …). Update with: freemapper update`) | Die tägliche Prüfung hat eine neuere Version gefunden (Kapitel 3, „Aktualisieren“). Die Zeile kommt nach der Ausgabe des Befehls, auch nach einem Fehler. | `freemapper update` aufrufen, wenn es passt, oder die Prüfung mit `freemapper update --mode off` ausschalten. |
| `Dieses freemapper wurde aus dem Quellcode gebaut.` (englisch: `This freemapper was built from source.`) | `freemapper update` in einem selbst mit cargo gebauten freemapper. | Mit `git pull` und `cargo build --release --locked` aktualisieren. |
| `Die Eingabe ist kein Terminal, deshalb kann freemapper vor der Installation nicht fragen.` (englisch: `the input is not a terminal, so freemapper cannot ask before installing`) | `freemapper update` lief in einem Skript oder an einer anderen Stelle, an der es nicht fragen kann. | `freemapper update --yes` aufrufen. |
| `In den Programmordner … kann nicht geschrieben werden` (englisch: `cannot write to the program folder …`) | freemapper darf nicht in seinen eigenen Ordner schreiben und fragt nicht nach Administratorrechten. | Die neue Version dort von Hand entpacken oder freemapper in einen Ordner verschieben, in den Sie schreiben dürfen. |
| `Die neue Version ließ sich nicht verifizieren (…). Es wurde nichts installiert.` (englisch: `the release could not be verified (…); nothing was installed`) | Die Signatur der Version passt nicht zum Schlüssel, den freemapper eingebaut hat. Das alte Programm bleibt. | Später erneut versuchen. Bleibt es dabei, einen Fehler melden und das Archiv von Hand laden. |
| `Warnung: Die neueste freemapper-Version ließ sich nicht verifizieren (…). Es wurde nichts installiert.` (englisch: `warning: the newest freemapper release could not be verified (…); nothing was installed`) | Die tägliche Prüfung nach einem Befehl hat eine Version gefunden, deren Signatur nicht passt. Die Zeile kommt nach der Ausgabe des Befehls und höchstens einmal am Tag; der Exit-Code bleibt gleich. | Jetzt nichts tun und nichts auf anderem Weg installieren. Bleibt es dabei, einen Fehler melden. |
| `Die neueste Version kann sich nicht selbst installieren (ihr fehlt das Aktualisierungsmanifest). Laden Sie sie von … herunter.` (englisch: `the newest release cannot install itself (it has no update manifest); download it from …`) | Der neuesten Version fehlt `freemapper-update.json`, deshalb kann `freemapper update` sie nicht installieren. Die tägliche Prüfung meldet in diesem Fall nichts. | Das Archiv von der verlinkten Release-Seite laden und wie in Kapitel 3 entpacken. |
| `Die Version … gibt es nicht, oder sie kann sich nicht selbst installieren (ihr fehlt das Aktualisierungsmanifest)` (englisch: `release … does not exist or cannot install itself (it has no update manifest)`) | `freemapper update --version` nennt eine Version, die es nicht gibt oder der `freemapper-update.json` fehlt. | Die Version auf der verlinkten Seite aller Releases prüfen. |
| `freemapper … lässt sich nicht durch die Selbstaktualisierung von … installieren` (englisch: `freemapper … cannot be installed by the self-update of …`) | Die neue Version braucht eine neuere Ausgangsversion als Ihre. Auch hier endet `update --check` mit 10. | Die genannte Version von Hand von der verlinkten Release-Seite installieren, wie in Kapitel 3. |
| `Die neue Version enthält kein Programm für dieses System (…)` (englisch: `the release has no program for this system (…)`) | Zu Ihrem System gibt es in dieser Version keine Programmdatei. | Einen Fehler melden. |
| `Im Programmordner läuft schon eine Aktualisierung oder ein Zurücksetzen` (englisch: `another update or rollback is running in the program folder`) | Ein zweites `freemapper update` arbeitet im selben Ordner. | Warten, bis es fertig ist, und erneut versuchen. |
| `Es gibt keine vorherige Version, zu der zurückgekehrt werden kann` (englisch: `there is no previous version to go back to`) | `--rollback` findet kein `freemapper.previous`, weil noch keine Aktualisierung lief oder die Datei gelöscht wurde. | Nichts rückgängig zu machen. Eine ältere Version bei Bedarf mit `freemapper update --version <x.y.z>` installieren. |
| `Die Aktualisierung ist fehlgeschlagen: …` (englisch: `the update failed: …`) | Ein anderer Fehler bei der Aktualisierung, etwa ein abgebrochener Download. Das alte Programm bleibt. | Später erneut versuchen. |
| `Warnung: freemapper … wurde nicht installiert: …` (englisch: `warning: freemapper … was not installed: …`) | Im Modus `install` ist die Installation nach dem Befehl gescheitert. Der Befehl selbst lief und behält seinen Exit-Code. | `freemapper update` von Hand versuchen; der Grund steht nach dem Doppelpunkt. |
| `Keine Quelle der Genehmigungshinweise ließ sich lesen (…)` (englisch: `no source of the permit notes could be read (…)`) | `freemapper permits` bekam weder von VG250 noch vom BfN noch aus OSM Daten. Mit `--offline` gibt es noch keine gespeicherten Daten, oder sie gehören zu einem anderen Kartengebiet. | Ohne `--offline` und mit Netz erneut aufrufen. Fehlt der OSM-Auszug, zuerst `freemapper fetch`. |
| `Warnung: … ließ sich nicht lesen, die Genehmigungshinweise lassen die Quelle aus: …` / `Warnung: Die Genehmigungshinweise lassen … aus: …` (englisch: `warning: … could not be read, so the permit notes leave it out: …` / `warning: the permit notes leave out …: …`) | Ein Dienst des Bundes war nicht erreichbar, oder es lag kein OSM-Auszug im Zwischenspeicher. Die Datei ist trotzdem geschrieben und nennt die fehlende Quelle. | Später erneut `freemapper permits` aufrufen. Für OSM zuerst `freemapper fetch`. |
| `Warnung: Die Genehmigungshinweise ließen sich nicht schreiben: …` (englisch: `warning: the permit notes could not be written: …`) | Bei `run --permits` scheiterten die Hinweise. Die Karte ist geschrieben, der Lauf gilt als gelungen. | Den Grund nach dem Doppelpunkt lesen und `freemapper permits` später allein aufrufen. |

### Große Gebiete

Zwei Umgebungsvariablen erhöhen die Grenzen für große Gebiete, etwa für eine Ultralang-Strecke. Beide werden bei jedem
Befehl neu gelesen und stehen nicht in `freemapper.toml`.

| Variable | Standard | Bedeutung |
|---|---|---|
| `FREEMAPPER_MAX_AREA_SIDE_M` | `4000` | Die längste Seite von Kartengebiet plus Puffer in Metern, gemessen im Gitter der Karte (ihrer UTM-Zone). Eine positive Zahl; alles andere wird ignoriert. Die Gebietsseite zeigt den geltenden Wert. |
| `FREEMAPPER_MAX_IMAGE_MIB` | `4096` | Der Speicher in MiB, den das Dekodieren eines großen Bildes (des Luftbilds) belegen darf. `0` schaltet die Grenze ab. Ein Lauf prüft die Größe vor dem Download und endet sofort, wenn das Gebiet mehr braucht. |

Die Fläche wächst im Quadrat: Bei 0,2 m je Pixel hat ein Gebiet von 7 km × 7 km rund 1,2 Milliarden Pixel, allein das
Luftbild braucht etwa 3,5 GB, der ganze Schritt `derive` ein Mehrfaches davon. Erhöhen Sie die Seite nur so weit, wie der
Speicher Ihres Rechners es erlaubt, und beide Variablen gemeinsam. Beispiel (macOS und Linux):
`FREEMAPPER_MAX_AREA_SIDE_M=6000 FREEMAPPER_MAX_IMAGE_MIB=8192 freemapper run <dir>`; in PowerShell zuerst
`$env:FREEMAPPER_MAX_AREA_SIDE_M = "6000"` setzen. Auch der Download wächst mit der Fläche.

## 16. Namensnennung

Die Geodaten stehen unter offenen Lizenzen, verlangen aber eine Namensnennung. freemapper schreibt sie
in die Randangaben, in die Kartennotizen und in `ATTRIBUTION.txt`, z. B.:

- `© OpenStreetMap contributors, ODbL`
- `Orthophoto <Flugtag>, Republic of Estonia Land and Spatial Development Board` (Estland; ebenso für
  Höhendaten und die Topografische Datenbank)
- `© GeoBasis-DE/LGB <Jahr>, dl-de/by-2-0, Daten geändert` (Brandenburg; in Berlin mit dem Zusatz
  `© Geoportal Berlin, dl-de/zero-2-0`)
- `© Geoportal Berlin / ALKIS Berlin, dl-de/zero-2-0, Daten geändert` (Berlin, mit ALKIS-Daten); dazu
  `Geoportal Berlin / Karte 1:5000 von Berlin (K5), dl-de/zero-2-0`, wenn die K5 geladen wurde, und
  `Geoportal Berlin / Baumbestand Berlin, dl-de/zero-2-0`, wenn Bäume aus dem Kataster kamen; außerdem
  `Geoportal Berlin / Straßenbefahrung 2014, dl-de/zero-2-0, Daten geändert`, wenn Objekte der
  Straßenbefahrung geladen wurden, `Geoportal Berlin / Öffentliche Beleuchtung, Zierbrunnen,
  Trinkwasserbrunnen, dl-de/zero-2-0` mit nur den Registern, die Objekte in Karte oder Kandidaten geliefert
  haben (auf einer Sprintkarte etwa `Geoportal Berlin / Zierbrunnen, dl-de/zero-2-0`), und
  `Geoportal Berlin / Gebäudehöhen (Umweltatlas), dl-de/zero-2-0`, wenn Gebäudehöhen geladen wurden
- `Landeshauptstadt Potsdam / Bäume der Stadtkarte, dl-de/zero-2-0` (Potsdam, wenn seine Bäume unter den
  Kandidaten oder in einer als Fläche gezeichneten Baumgruppe stehen). Das vollständige ALKIS Brandenburgs
  braucht keine eigene Zeile, die LGB-Zeile deckt es ab.
- `Quelle: GeoSN, dl-de/by-2-0, Daten geändert` (Sachsen)
- `© GeoBasis-DE / LVermGeo ST <Jahr>, dl-de/by-2-0, Daten geändert` (Sachsen-Anhalt)
- `Freie und Hansestadt Hamburg, Landesbetrieb Geoinformation und Vermessung (LGV) <Jahr>, dl-de/by-2-0, Daten geändert` (Hamburg)
- `Geobasisdaten © Hessische Verwaltung für Bodenmanagement und Geoinformation (HVBG) <Jahr>, dl-de/zero-2-0, verändert` (Hessen)
- `© GeoBasis-DE/LVermGeo SH/CC BY 4.0 (Quelle verändert)` und der Lizenzlink https://creativecommons.org/licenses/by/4.0/ (Schleswig-Holstein)
- `©GeoBasis-DE/MV/CC BY 4.0 (Quelle verändert)` und der Lizenzlink https://creativecommons.org/licenses/by/4.0/ (Mecklenburg-Vorpommern)
- `Geobasisdaten © Geobasis NRW (Bezirksregierung Köln) <Jahr>, dl-de/zero-2-0` (Nordrhein-Westfalen; die Lizenz verlangt weder Namensnennung noch Änderungsvermerk, freemapper nennt die Quelle trotzdem)
- `© GeoBasis-DE/LGLN <Jahr>, Daten geändert, CC BY 4.0` und der Lizenzlink https://creativecommons.org/licenses/by/4.0/ (Niedersachsen; `<Jahr>` ist das Jahr des Downloads)
- `©GeoBasis-DE / LVermGeoRP<Jahr>, dl-de/by-2-0, www.lvermgeo.rlp.de [Daten bearbeitet]` und der Lizenzhinweis `Lizenz dl-de/by-2-0 (Datenlizenz Deutschland – Namensnennung – Version 2.0): https://www.govdata.de/dl-de/by-2-0` (Rheinland-Pfalz; `<Jahr>` ist das Jahr des Downloads, der Lizenzhinweis steht nur in den Kartennotizen und in `ATTRIBUTION.txt`)
- `© GeoBasis DE/LVGL-SL (<Jahr>), dl-de/by-2-0, Daten geändert` und derselbe Lizenzhinweis wie bei Rheinland-Pfalz (Saarland; `<Jahr>` ist das Jahr des Downloads, der Lizenzhinweis steht nur in `ATTRIBUTION.txt` und in den Kartennotizen)
- `Datenquelle: LGL, www.lgl-bw.de, dl-de/by-2-0 (Daten geändert, <Jahr>)` und derselbe Lizenzhinweis wie bei Rheinland-Pfalz (Baden-Württemberg; `<Jahr>` ist das Jahr des Downloads, der Lizenzhinweis steht nur in `ATTRIBUTION.txt` und in den Kartennotizen)
- `© GeoBasis-DE / Landesamt GeoInformation Bremen (<Jahr>), CC BY 4.0, Daten geändert` und derselbe Lizenzlink wie bei Niedersachsen (Bremen; `<Jahr>` ist das Jahr des Downloads)
- `Geobasisdaten: Bayerische Vermessungsverwaltung – www.geodaten.bayern.de (Daten verändert), Lizenz: CC BY 4.0` und derselbe Lizenzlink wie bei Niedersachsen (Bayern; die Vermessungsverwaltung nennt kein Jahr)
- `Geobasisdaten: © GDI-Th, CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/), verändert` (Thüringen)
- Die Quellenangaben der anderen Länder stehen in ihren Abschnitten in Kapitel 13.
- `Vegetation estimated from the orthophoto with a model of IGN (FLAIR, Etalab 2.0)` (mit [Bewuchs aus dem Luftbild](#bewuchs-aus-dem-luftbild), in `ATTRIBUTION.txt` und auf dem Blatt einer Trainingskarte, die die Flächen zeigt; dort in der Sprache des Kartenrands, deutsch „Bewuchs aus dem Luftbild geschätzt mit einem Modell des IGN (FLAIR, Etalab 2.0)“; das Modell steht unter der Licence Ouverte 2.0)
- `Erstellt mit freemapper – https://github.com/HenryJobst/freemapper`

Lassen Sie diese Zeilen auf gedruckten und veröffentlichten Karten stehen.

Die Hinweise zu Genehmigungen nennen ihre Quellen in `permits.md` selbst (Kapitel 12). `ATTRIBUTION.txt` führt
BfN und BKG nicht, denn auf die Karte kommt nichts von ihnen.

## 17. Hilfe und Fehler melden

Fragen, Fehler und Wünsche bitte als [Issue auf GitHub](https://github.com/HenryJobst/freemapper/issues).
Hilfreich sind:

- die Meldung;
- der Ort (Name oder Koordinaten);
- die Datei `freemapper.toml` des Projekts.
