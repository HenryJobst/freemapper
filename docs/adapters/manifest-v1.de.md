# Das Adaptermanifest, Format 1

Referenz für `manifest.toml`, die Datei, die einen Regionsadapter beschreibt. Die [Anleitung](de.md) erklärt,
wie man eines schreibt, das [Tutorial](tutorial.de.md) baut eines Schritt für Schritt. Englisch:
[manifest-v1.en.md](manifest-v1.en.md).

Ordner-Adapter liest freemapper ab Version 0.14.0.

## Der Ordner

```
<Kennung>/
  manifest.toml       diese Datei, höchstens 64 KiB
  boundary.geojson    die Grenze, die das Manifest nennt
```

- Der Ordner heißt wie die Kennung des Adapters.
- Er enthält höchstens 64 Dateien. Der Ordner und die Dateien, die freemapper liest, müssen echte sein; einer
  Verknüpfung folgt das Programm nicht.
- Eine `rules.toml` im Ordner wird nicht gelesen (Warnung `adapter.rules-not-read`); der Adapter lädt trotzdem.
- Im Adapterordner werden neben den Ordnern der Adapter einfache Dateien übergangen, ebenso alles, dessen Name
  mit einem Punkt beginnt (`.git`, der Ordner eines Sync-Werkzeugs).

## Regeln, die überall gelten

- Ein unbekannter Schlüssel ist ein Befund, ebenso ein Schlüssel, der nicht zur `kind` seiner Tabelle gehört.
- Ein Text hat mindestens ein Zeichen, keinen Zeilenumbruch und kein anderes Steuerzeichen. Die Tabellen unten
  nennen die größte Länge.
- Eine **URL** beginnt mit `https://`, hat keinen Benutzernamen, keinen anderen Port als 443, keine Abfrage
  und kein Fragment (Anfrageparameter gehören in `params`), und ihr Host ist ein DNS-Name aus `[net] hosts`.
  Eine IP-Adresse, `localhost` und ein Name aus nur einem Teil werden abgelehnt. Ein Manifest enthält
  höchstens 64 URLs.
- Ein **Koordinatensystem** ist eine EPSG-Nummer. Eine Karte liegt in 25832 oder 25833, jede Diensttabelle
  auch. Eine Grenzdatei liegt in 4326 oder 25833.
- Eine **Ebene**, ein **Coverage**: 1 bis 100 Buchstaben, Ziffern und `_.:-`. Ein **Feld**: beginnt mit
  einem Buchstaben oder `_`, dann Buchstaben, Ziffern, `_.-` und einzelne Leerzeichen im Inneren (die
  Kopfzeile einer CSV-Datei kann sie haben), höchstens 60. Ein **Objekttyp**: ein Name oder `Präfix:Name`;
  jeder Teil ist wie ein Feld gebaut, ohne Leerzeichen.
- Die Prüfung macht nach einem Befund weiter. Ein Lauf nennt also alle, jeden mit Datei, Zeile, Schlüssel und
  einem Code.

## `format`

Die erste Zeile der Datei: `format = 1`. Eine andere Zahl ist `manifest.format`.

## `[adapter]`

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `id` | Text | ja | Ein Kleinbuchstabe, dann 1 bis 31 Kleinbuchstaben oder Ziffern. Der Name des Ordners. Die Projektdatei speichert sie. |
| `provider` | Text | nein | Wer die Raster liefert; dasselbe Muster wie `id`, die auch die Vorgabe ist. Der Ordner der Raster im Zwischenspeicher heißt danach. Zwei Adapter teilen sich einen Anbieter nur, wenn beide dasselbe Backend nennen. |
| `revision` | ganze Zahl | ja | Ab 1. Erhöhen Sie sie, wenn Sie das Manifest so ändern, dass sich die Daten ändern. `adapters list` zeigt sie. |
| `min_freemapper` | Text | ja | `x.y.z`: das älteste freemapper, das dieses Manifest liest. Ein älteres Programm lässt den Adapter aus und sagt, welche Version er braucht. Für einen Ordner-Adapter ist das `0.14.0` oder neuer. |
| `crs` | ganze Zahl | ja | 25832 oder 25833: das Koordinatensystem einer Karte, deren Mitte in der Region liegt. |
| `object_id_prefix` | Text | nein | Womit die Objektkennungen des Katasters der Region beginnen (`DEST`, `DESL`): 2 bis 12 Großbuchstaben oder Ziffern. An einer Grenze sagt es, zu welcher Region ein Objekt gehört. |
| `names` | Tabelle | ja | `en` (Pflicht) und `de` (Vorgabe: `en`), je höchstens 80 Zeichen. |
| `agency` | Text | nein | Der Kurzname dessen, der die Daten liefert, für Meldungen; höchstens 40. Vorgabe: `names.en`. |
| `maintainers` | Liste von Texten | nein | Wer sich um den Adapter kümmert; höchstens 8 Einträge mit höchstens 100 Zeichen, zum Beispiel `github:name`. Keine E-Mail-Adresse: Die Datei ist öffentlich. |
| `last_verified` | Text | nein | `JJJJ-MM-TT`: der Tag, an dem die Dienste zuletzt gegen das Manifest geprüft wurden. `adapters check` warnt, wenn er fehlt oder älter als zwölf Monate ist. |
| `licence_of_manifest` | Text | nein | Die Lizenz des Manifests selbst; höchstens 100. |

## `[net]`

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `hosts` | Liste von Texten | ja | Jeder Server, den der Adapter anfragen darf, als DNS-Name, höchstens 32. Kein Platzhalter. Eine Anfrage an einen anderen Host wird abgelehnt, auch eine, zu der eine Umleitung oder ein Link in einer Antwort führt. |

## `[boundary]`

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `file` | Text | ja | Ein Dateiname im Ordner, der auf `.geojson` endet: Buchstaben, Ziffern und `._-`, höchstens 64. Kein Pfad. |
| `crs` | ganze Zahl | ja | 4326 (Länge, Breite) oder 25833. |
| `simplify_m` | Zahl | nein | Wie weit die Grenze vereinfacht wurde, in Metern: 0 oder über 0 bis 1000. Vorgabe 25. |

Die Datei ist GeoJSON: ein `Feature` oder eine `FeatureCollection` mit genau einem Feature, dessen Geometrie
ein `Polygon` oder `MultiPolygon` ist. Höchstens 2 MiB und eine Million Stützpunkte. Die Geometrie muss gültig
sein (kein Ring, der sich selbst kreuzt), und ihre Positionen müssen im genannten Koordinatensystem möglich
sein: Grad bei 4326, Meter bei 25833.

## `[[osm.extract]]`

Mindestens einer, höchstens 16. Der OpenStreetMap-Auszug, den eine Karte in der Region liest.

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `geofabrik` | Text | ja | Der Pfad des Auszugs auf `download.geofabrik.de` ohne `-latest.osm.pbf`, wie in `europe/germany/hessen`. |
| `megabytes` | Zahl | ja | Die Größe des Auszugs, für die Download-Schätzung; über 0. |
| `label` | Text | ja | Wie der Auszug in Meldungen heißt; höchstens 80. |
| `boundary` | Text | bei mehreren Auszügen | Die Grenzdatei dieses Auszugs, benannt wie `[boundary] file`. Ein Adapter mit mehreren Auszügen gibt jedem eine. |
| `cache_prefix` | Text | nein | Womit der Name der Datei im Zwischenspeicher beginnt: Kleinbuchstaben, Ziffern und Bindestriche, höchstens 40. Vorgabe: der letzte Teil von `geofabrik`. Zwei Auszüge können ihn nicht teilen. |

## `[attribution]`

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `licence` | Text | ja | Eine von `dl-de/zero-2-0`, `dl-de/by-2-0`, `cc-by-4.0`, `odbl`, `cc0-1.0`, `other`. |
| `licence_text` | Text | bei `other` | Der Text der Lizenz, höchstens 2000. Nur mit `licence = "other"`. |
| `text` | Text | ja | Die Quellenangabe, höchstens 400. `{year}` darf einmal vorkommen und steht für das Jahr des neuesten Abrufs. Kein anderer Platzhalter. |
| `year` | Text | nein | Nur `newest-fetch`; das geschieht auch ohne den Schlüssel. |
| `short` | Text | nein | Eine kurze Quellenangabe für Stellen, an denen die volle keinen Platz hat; höchstens 60. |
| `note` | Text | nein | Eine Zeile zur Lizenz für `ATTRIBUTION.txt`, zum Beispiel die Adresse des Lizenztexts; höchstens 400. |

## `[alkis]`

Das Kataster: Gebäude und Nutzung im vereinfachten ALKIS-Schema der AdV („ALKIS vereinfacht“). Die Tabelle
kann fehlen, aber ein Adapter hat `[alkis]`, `[orthophoto]` oder beide.

| Schlüssel | Typ | `wfs` | `ogc-api-features` | Bedeutung und Grenzen |
|---|---|---|---|---|
| `kind` | Text | ja | ja | `wfs`, `ogc-api-features` oder `stac-gpkg` (nur Bodenbedeckung). |
| `crs` | ganze Zahl | nein | nein | Das Koordinatensystem, in dem der Dienst gefragt wird. Vorgabe: `[adapter] crs`. |
| `name` | Text | nein | – | Der Name des Dienstes in Meldungen; höchstens 80. Vorgabe: `<names.en> ALKIS`. |
| `url` | URL | ja | – | Der WFS, ohne Abfrage. |
| `buildings_type` | Objekttyp | ja | – | Der Typ mit den Gebäuden, wie `ave:GebaeudeBauwerk`. |
| `land_use_type` | Objekttyp | ja | – | Der Typ mit der Nutzung, wie `ave:Nutzung` oder `ave:NutzungFlurstueck`. |
| `square_bez` | Text | nein | – | Die `bez`, die ein Platz ohne eigene bekommt; höchstens 100. Ein solcher Platz bleibt Kandidat. |
| `sorted` | wahr oder falsch | nein | – | `false` für einen WFS, der `SORTBY` mit einer Exception beantwortet; freemapper blättert dann ohne und sortiert die Objekte selbst. Vorgabe `true`. |
| `buildings` | URL | – | ja | Der Items-Endpunkt der Gebäude-Collection. |
| `land_use` | URL | – | ja | Der Items-Endpunkt der Nutzungs-Collection. |
| `normalise` | Text | nein | nein | `lgb` (Vorgabe): Der Dienst schreibt die Klassennamen wie die LGB. `hamburg-ascii`: Er schreibt sie in ASCII (`Wohnbauflaeche`). `thuringia-ascii`: wie `hamburg-ascii`, und ein Gebäude mit der Funktion `Tiefgarage` gilt als unterirdisch, weil der Dienst kein `rellage` kennt. |

`stac-gpkg` (nur Bodenbedeckung, keine Gebäude): `kind`, `stac` (die STAC-API, https, ein Host aus `[net] hosts`,
keine Abfrage, kein Schrägstrich am Ende) und `collection` (die Sammlung mit einem GeoPackage je Gemeinde: 1 bis 64
Buchstaben, Ziffern, `_` und `-`), sonst kein Schlüssel. Den Code, der die Dateien liest, bringt der Adapter mit.

`[alkis.fallback]`, nur bei `ogc-api-features`: ein WFS, der gefragt wird, wenn die API ausfällt, im
Koordinatensystem der API. Schlüssel: `url`, `buildings_type`, `land_use_type` (Pflicht), `name`, `square_bez`
und `kind`, die nur `wfs` sein kann.

Der Leser nimmt die Attributnamen des Schemas in Kleinbuchstaben (`oid`, `gebnutzbez`, `funktion`, `nutzart`,
`bez`) oder ganz in Großbuchstaben und die Geometrie aus `geometrie` oder `SHAPE`.

Die Antwort wird in der Kodierung gelesen, die ihre XML-Deklaration nennt: UTF-8 (auch ohne Deklaration) oder
ISO-8859-1. Jede andere Kodierung lässt den Abruf scheitern. Ein Objekt, dessen `posList` einen Wert enthält, der
keine Zahl ist, wird übersprungen wie eines mit einer Geometrie, die der Leser nicht kennt.

## `[orthophoto]`, `[terrain]`, `[surface]`

Die Raster. Entweder keine der drei Tabellen oder `[orthophoto]` und `[terrain]`, mit oder ohne `[surface]`, oder
`[terrain]` allein (eine Region mit Höhenmodell und ohne Orthofoto: Die Karte hat dann keine Orthofoto-Vorlage, und
`derive` warnt). Die Tabellen sind alle Dienste, oder sie nennen alle dasselbe Backend. Ein `[terrain]` ohne
`[orthophoto]`, das ein Backend nennt, gibt dessen `endpoints` selbst an, wie es `[orthophoto]` tut; neben einem
`[orthophoto]` nimmt es keine.

Eine Tabelle, die ein Backend nennt, hat einen Schlüssel:

| Schlüssel | Typ | Bedeutung und Grenzen |
|---|---|---|
| `backend` | Text | Der Name eines Rasterbackends, das in freemapper eingebaut ist: 2 bis 32 Kleinbuchstaben, Ziffern und Bindestriche. Ein Name, den das Programm nicht hat, ist `manifest.backend-missing`. `kind = "backend"` darf daneben stehen, dazu bei manchen Backends Adressen (`url`, `layer`, `max_px`, `endpoints`, siehe unten). |

`[orthophoto]` von elf Backends (`tlbg`, `geosn`, `hvbg`, `lvermgeo-rp`, `lgl-bw`, `lvermgeo-sh`, `lvgl`, `geobasis-nrw`,
`ldbv`, `lgln`, `lgv`) nennt, wo das Backend das Orthofoto abfragt, mit denselben Schlüsseln wie ein WMS (Issue #273). Jeder
Schlüssel ist optional; was fehlt, nimmt das Backend aus dem eingebauten Manifest des Bundeslands, ein Ordner, der ein
Bundesland ersetzt (ADR 0188), nennt also nur, was umgezogen ist. Das Koordinatensystem, den Namen der Info-Ebene und
das Lesen der Antworten behält der Code. `[terrain]` und `[surface]` nehmen keinen dieser Schlüssel, und ein Backend
außerhalb dieser Liste nimmt in keiner Tabelle einen.

| Schlüssel | Typ | Bedeutung und Grenzen |
|---|---|---|
| `url` | Text | Die WMS-Adresse, https auf einem Host aus `[net] hosts`, ohne Query. |
| `layer` | Text | Die Ebene des Orthofotos: 1 bis 100 Buchstaben, Ziffern und `_.:-`. |
| `max_px` | Ganzzahl | Die längste Seite einer Anfrage in Pixeln, 256 bis 10000. |

Fünfzehn Backends nennen weitere Adressen in `endpoints`, einer Tabelle aus Namen und Adressen (`[orthophoto.endpoints]`
oder eine Inline-Tabelle), jede eine https-Adresse auf einem Host aus `[net] hosts`, ohne Query (Issue #273). Ein Name,
den das Backend nicht abfragt, ist `manifest.unknown-key`; was fehlt, nimmt das Backend aus dem eingebauten Manifest. Ein Manifest, das `endpoints` oder die Schlüssel `url`, `layer` und `max_px` eines Backends nutzt, braucht freemapper 0.29.0 oder neuer (`min_freemapper`).
Der Code behält, was er mit den Dateien tut: die Kachellisten, die Coverages und Ausdehnungen der Dienste sowie die
Namen der Ebenen und Jahre.

| Backend | Namen | Adresse von |
|---|---|---|
| `lgv` (Hamburg) | `metadata`, `dgm1`, `bdom` | den Befliegungsdaten des Orthofotos, dem DGM1-Archiv, dem bDOM-Archiv |
| `geobasis-nrw` | `hm` | dem Ordner der Höhenmodell-Dateien |
| `lgln` (Niedersachsen) | `dop-stac`, `dgm-stac`, `dom-stac`, `dgm-wcs`, `dom-wcs` | den STAC-Schnittstellen und den WCS der Höhenmodelle |
| `laiv-mv` | `overview`, `dop-wcs`, `dgm-wcs`, `dom-wcs` | dem Kachelindex des Downloadportals und den drei WCS |
| `geobremen` | `wms`, `files` | dem WMS der Orthofotos (die Ebenen kommen aus seinen Capabilities) und dem Dateiserver |
| `lgb` (Brandenburg, Berlin) | `data`, `currency` | dem Ordner der Kachelarchive (Orthofoto, DGM, bDOM) und der nDOM-Punktwolken und dem Ordner der Aktualitätslisten (CSV) |
| `lantmateriet` (Schweden, in `[terrain]`) | `stac-hojd`, `stac-vektor`, `stac-bild` | den STAC-APIs der Höhenprodukte, der Vektorprodukte und der Orthofotos |
| `tlbg` (Thüringen) | `files` | dem Dateiserver der Höhendaten (ein Archiv je 1-km-Kachel und Befliegung, DGM1 und DOM1) |
| `lgl-bw` (Baden-Württemberg) | `flights`, `files` | dem WFS der Befliegungskacheln des Orthofotos und dem Dateiserver (Archive von DGM1 und nDOM1) |
| `lvgl` (Saarland) | `share` | der Freigabe mit den Archiven von DGM1 und DOM1 |
| `lvermgeo-rp` (Rheinland-Pfalz) | `tile-list`, `data` | dem WFS mit der Kachelliste der Laserbefliegung und dem Dateiserver (DGM1, DOM1 und ihre Metalinks) |
| `hvbg` (Hessen) | `rest` | der REST-Schnittstelle des Downloadcenters (Produktbäume und Dateilisten von DGM1 und DOM1); Dateien, auf die sie per Pfad verweist, liegen auf demselben Host |
| `lvermgeo-sh` (Schleswig-Holstein) | `portal`, `atom` | dem Downloadportal (Kachelsuche und Downloads von DGM1 und bDOM) und dem INSPIRE-ATOM-Verzeichnis der DGM1-Kacheln |
| `geosn` (Sachsen) | `index`, `dgm1`, `dom1` | dem ArcGIS-Kachelindex von DGM1 und DOM1 und den Freigaben, aus denen eine Kachel ohne Link im Index geladen wird |
| `ldbv` (Bayern) | `files` | dem Dateiserver der DGM1- und DOM20-Kacheln |

Der Cache-Ordner der Hamburger Archive folgt dem Dateinamen der Adresse: Ein Archiv unter neuer Adresse bekommt einen
eigenen Ordner; die Download-Schätzung schaut weiter in den der eingebauten Adresse.

`[orthophoto]` als Dienst:

| Schlüssel | Typ | `wms` | `wcs` | Bedeutung und Grenzen |
|---|---|---|---|---|
| `kind` | Text | ja | ja | `wms` oder `wcs`. |
| `url` | URL | ja | ja | Der Dienst, ohne Abfrage. |
| `layer` | Ebene | ja | – | Die Ebene des WMS. |
| `coverage` | Coverage | – | ja | Das Coverage des WCS. |
| `max_px` | ganze Zahl | ja | ja | Die längste Seite einer Anfrage in Pixeln, 256 bis 10000. Ein größeres Gebiet wird in Teilen gefragt. |
| `crs` | ganze Zahl | nein | nein | Vorgabe: `[adapter] crs`. |
| `label` | Text | nein | nein | Wie das Raster in der Schätzung und in Meldungen heißt; höchstens 80. Vorgabe: `orthophoto (<names.en> WMS)` oder `… WCS)`. |
| `params` | Tabelle | nein | – | Weitere GetMap-Parameter, siehe unten. |
| `date` | Tabelle | nein | nein | Wo das Flugdatum erfragt wird, siehe unten. |

`[terrain]` und `[surface]` als Dienst sind ein WCS 2.0, der ein GeoTIFF mit Höhen antwortet:

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `kind` | Text | ja | `wcs`. |
| `url` | URL | ja | Der Dienst, ohne Abfrage. |
| `coverage` | Coverage | ja | Die Coverage-Kennung. |
| `envelope` | Liste aus vier Zahlen | ja | Die Ausdehnung des Coverage im Koordinatensystem des Adapters: `[min_e, min_n, max_e, max_n]`. |
| `max_m` | Zahl | ja | Die längste Seite einer Anfrage in Metern, über 99 bis 20000. |
| `multipart` | wahr oder falsch | nein | `true`, wenn das TIFF in einer `multipart/related`-Antwort kommt. Vorgabe `false`. |
| `nodata` | Zahl | nein | Der Wert, den der Dienst schreibt, wo er keine Höhe hat, etwa `-9999` oder `0`. Nötig nur, wenn das GeoTIFF den Wert nicht selbst nennt. |
| `label` | Text | nein | Vorgabe: `terrain model (<names.en> WCS)` oder `surface model (…)`. |
| `params` | Tabelle | nein | Weitere GetCoverage-Parameter, siehe unten. |
| `date` | Tabelle | nein | Wo das Datum des Modells erfragt wird. |
| `source_label` | Text | nein | Nur `[terrain]`: der Name des Modells im Tag `freemapper:source` der Höhenlinien: 2 bis 40 Kleinbuchstaben, Ziffern und Bindestriche. |

Eine Zelle mit dem Wert von `nodata` oder mit dem Wert, den das GeoTIFF in seinem Tag `GDAL_NODATA` nennt, hat
keine Höhe. Sie ist eine Lücke im Modell und keine Höhe von `-9999` m. Hat in einer Antwort keine Zelle des
Kartengebiets eine Höhe, scheitert der Abruf mit `the <label> has no height in the map area`, und das Modell wird
nicht vermerkt.

Das GeoTIFF hat ein Band mit 32- oder 64-Bit-Gleitkommazahlen, quadratische Pixel und Norden oben. Sein
Bezugspunkt (Tiepoint) darf jedes Pixel nennen. Sagen seine GeoKeys, dass ein Pixel ein Punkt ist
(`GTRasterTypeGeoKey` 2), ist der Bezugspunkt die Mitte dieses Pixels. Jede andere Datei lässt den Abruf scheitern.

### `params`

Eine Tabelle mit höchstens 16 Anfrageparametern, die freemapper jeder Anfrage der Tabelle anhängt. Ein Name
beginnt mit einem Buchstaben und hat Buchstaben, Ziffern und `_.:-`, höchstens 40; ein Wert hat höchstens 200
Zeichen. Diese setzt freemapper selbst, ein Manifest darf sie also nicht setzen: `service`, `version`,
`request`, `layers`, `styles`, `crs`, `srs`, `bbox`, `width`, `height`, `format`, `coverageid`, `subset`,
`query_layers` (in jeder Schreibweise). Eine TOML-Tabelle kann einen Namen nicht zweimal enthalten. Ein
Dienst, der einen Parameter zweimal braucht, lässt sich deshalb nicht deklarieren.

### `date`

`[orthophoto.date]`, `[terrain.date]`, `[surface.date]`. Ohne die Tabelle hat das Raster kein Datum.

| `kind` | Schlüssel | Was gefragt wird |
|---|---|---|
| `none` | keine | Nichts. |
| `wfs-geojson` | `url`, `layer` (ein Objekttyp), `field`, `format` (`DD.MM.YYYY` oder `YYYY-MM-DD`) | Ein WFS, der GeoJSON antwortet: das `field` des Objekts von `layer` in der Mitte des Gebiets. |
| `stac-newest` | `url` | Eine STAC-API: das neueste Item in der Mitte des Gebiets. |
| `wms-featureinfo` | `layer`, `field` | GetFeatureInfo auf einer Ebene des WMS des Luftbilds. Nur in `[orthophoto.date]` mit `kind = "wms"`. |

## `[[extra.nas]]`

Höchstens einer je Modell: ein WFS mit dem vollen ALKIS (NAS), aus dem freemapper Bauwerke,
Vegetationsmerkmale und kleine Gewässer liest, und einer mit dem Landschaftsmodell (`model = "basis-dlm"`). Hessen
nennt beide.

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `name` | Text | ja | Höchstens 80. |
| `url` | URL | ja | Der WFS. |
| `crs` | ganze Zahl | nein | Vorgabe: `[adapter] crs`. |
| `max_count` | ganze Zahl | ja | Objekte je Anfrage, 1 bis 1 000 000. |
| `max_bytes` | ganze Zahl | ja | Die größte Antwort, die gelesen wird, 1 bis 268 435 456 (256 MiB). |
| `layers` | Liste von Texten | nein | Die Ebenen, die der Dienst liefert, aus `sonstiges-bauwerk`, `vegetationsmerkmal`, `strukturlinie`, `bauwerk-verkehr`, `bauwerk-gewaesser`, `untergeordnetes-gewaesser`; für das Modell `basis-dlm` aus `dlm-bauwerk`, `dlm-vegetation`, `dlm-felsen`, `dlm-hoehle`, `dlm-gewaessermerkmal`, `dlm-damm`, `dlm-turm`, `dlm-gewaesserachse`, `dlm-weg`, `dlm-fahrweg`. Vorgabe: alle des Modells. |
| `namespaces` | Text | nein | Der Parameter `NAMESPACES` der Anfragen; höchstens 300. |
| `model` | Text | nein | `alkis` (Standard): das Kataster. `basis-dlm`: das Landschaftsmodell ATKIS Basis-DLM, dessen Ebenen mit `dlm-` beginnen. Ein Dienst wird nur nach den Ebenen seines Modells gefragt. Objekte des Landschaftsmodells bleiben Kandidaten und entfallen, wo eine andere Quelle dasselbe Objekt hat. |
| `schema` | Text | nein | `nas` (Standard): Die Antworten sind NAS, die AdV-Objektarten als Elemente. `forest-roads`: Die Antworten sind GeoJSON (`OUTPUTFORMAT=GEOJSON`) des Forstwegenetzes des Saarlandes; die Wegeklasse (`WKLASSE`) bestimmt Objektart und Schlüssel der Ebenen `dlm-fahrweg` und `dlm-weg`, Maschinenwege und Rückegassen bleiben draußen; nur mit `model = "basis-dlm"` und `type_name` (ADR 0155). `shape`: Die Antworten folgen dem AdV-Shape-Schema (eine Objektart je Thema und Geometrie wie `Relief_REL01_P`, die AdV-Objektart in `objart_txt`, die Codes unter Kurznamen wie `bwf`), so wie Rheinland-Pfalz sein Landschaftsmodell anbietet; nur mit `model = "basis-dlm"`. |
| `type_name` | Text | bei `forest-roads` | Die eine Objektart des Wegenetzes, etwa `Forstwirtschaft:Forstwegenetz`. Nur mit `schema = "forest-roads"`. |

## `[[extra.trees]]`

Höchstens 32: die Baumkataster von Städten, gelesen aus einem GeoJSON-Export von Opendatasoft, einer OGC API, einer
CSV-Datei oder einem WFS mit GeoJSON.

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `id` | Text | ja | 2 bis 32 Kleinbuchstaben, Ziffern und Bindestriche; einmal je Manifest. |
| `name` | Text | ja | Höchstens 80. |
| `crs` | ganze Zahl | nein | Vorgabe: `[adapter] crs`. |
| `envelope` | Liste aus vier Zahlen | ja | Die Ausdehnung der Daten in `crs`. |
| `format` | Text | ja | `ods-geojson-export` (ein OpenDataSoft-Export, gefragt über ein Positionsfeld) oder `ogc-api` (die Objekte einer OGC-API-Features-Sammlung, gefragt mit einem Rechteck in CRS84, 10 000 je Seite, weitere Seiten über ihre `next`-Links; ein Point oder ein MultiPoint aus einem Punkt) oder `csv` (eine Datei für die ganze Stadt, ganz gelesen und auf das Gebiet zugeschnitten: eine Kopfzeile, keine Anführungszeichen, Dezimalkomma oder -punkt) oder `wfs-geojson` (ein WFS, gefragt nach `type_name` im Rechteck des Gebiets mit `OUTPUTFORMAT=<output_format>` und bis zu 100 000 Objekten; GeoJSON im CRS, das sein `crs`-Eintrag nennt, ohne ihn in Länge/Breite; eine abgeschnittene Antwort wird abgelehnt). |
| `geo_field` | Feld | bei `ods-geojson-export` | Das Feld mit der Position. Nicht bei den anderen Formaten. |
| `x_field`, `y_field` | Feld | bei `csv` | Die Spalten mit Rechtswert und Hochwert, in `crs`. Nicht bei den anderen Formaten. |
| `separator` | Text | bei `csv` | Das eine Zeichen zwischen den Werten, etwa `;`. Nicht bei den anderen Formaten. |
| `type_name` | Text | bei `wfs-geojson` | Die Objektart, etwa `OpenData:Baeume`. Nicht bei den anderen Formaten. |
| `output_format` | Text | bei `wfs-geojson` | Das Ausgabeformat, das der Server für GeoJSON nennt, etwa `application/json` oder `GEOJSON`. Nicht bei den anderen Formaten. |
| `endpoints` | Liste von URLs | ja | 1 bis 8. |
| `fields` | Tabelle | ja | `kind`, `id` (beide Pflicht), `date`, `species`, `crown`, `gone`: die Namen der Felder. Ohne `date` gilt das Abrufdatum als Stand der Bäume. Ein Baum mit einem Wert in `gone` (etwa dem Fälldatum) entfällt. |
| `skipped_kinds` | Liste von Texten | nein | Arten, die keine Bäume sind; höchstens 16. |
| `attribution` | Text | ja | Die Quellenangabe des Katasters, höchstens 400, mit `{year}` höchstens einmal. |
| `max_bytes` | ganze Zahl | ja | 1 bis 268 435 456. |

## `[[permits.wfs]]`

Eine Quelle der Genehmigungshinweise: ein WFS-Dienst, der GeoJSON (oder GML 3.2) liefert, gelesen nach einer
Tabelle seiner Schichten. Jede Schicht sagt, welche Attribute Name, Zone oder Amt eines Funds ergeben; das
Programm behält diese Attribute und sonst nichts. Höchstens 12 Quellen mit je 1 bis 8 Schichten. Ein Manifest,
das eine erklärt, braucht freemapper 0.28.0 oder neuer (`min_freemapper`). Die Tabellen der eingebauten
Bundesländer ziehen nach und nach hierher um (Issue #273); `adapters probe` fragt jede `url` an.

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `key` | Text | ja | Der Name der Quelle: Kleinbuchstaben, Ziffern und Bindestriche, höchstens 40; einmalig je Manifest. Das Programm speichert ihre Schichten als `<key>-<Schicht>.geojson`. |
| `label` | `{ en, de }` | ja | Wer veröffentlicht, dieselben Worte für alle Quellen eines Portals; je höchstens 200 Zeichen. |
| `what` | `{ en, de }` | ja | Was die Quelle enthält, kurz; je höchstens 300 Zeichen. |
| `credit` | Text | ja | Die Quellenangabe oder der Lizenztext, wörtlich wie der Herausgeber sie nennt; höchstens 400. Die Hinweise drucken sie. |
| `gaps` | `{ en, de }` | nein | Wo die Daten nicht vollständig sind, obwohl sie die Region abdecken; bis zu 400 Zeichen je Sprache. |
| `sections` | Liste von Texten | ja | Die Abschnitte der Hinweise, die sie füllt: `districts`, `green-spaces`, `owners`, `monuments`, `protected-objects`, `forest-units`, `state-forest`, `water-protection`, `forest-functions`, `admin-units`, … (die Namen des Programms). |
| `url` | URL | ja | Die Adresse des Dienstes, auf einem Host aus `[net] hosts`. Anders als jede andere URL darf sie eine feste Query aus einfachen `name=wert`-Paaren tragen, die den Dienst auf dem Server wählt (`?mapfile=glb`); die Anfragen hängen ihre eigenen Parameter an. |
| `output_format` | Text | ja | Das `outputFormat`, mit dem der Dienst GeoJSON nennt, URL-kodiert, wie er es braucht (`application/geo%2Bjson`). Mit `gml = true` das für GML 3.2. |
| `gml` | ja/nein | nein | Der Dienst antwortet nur mit GML 3.2. |
| `feature_info` | ja/nein | nein | Ein WMS eines QGIS-Servers ohne WFS: je Schicht eine `GetFeatureInfo`-Abfrage über das ganze Kartenrechteck, mit Geometrie (ADR 0293). `type_name` ist die WMS-Schicht, `output_format` das `INFO_FORMAT`. Nicht mit `gml` oder `native_crs`. |
| `note` | Text | nein | Ein Hinweis des Herausgebers dazu, was die Daten wert sind, wörtlich; höchstens 600 Zeichen. Die Hinweise drucken ihn bei der Quelle. |
| `offices` | Text | nein | `berlin` oder `hamburg`: Die Quelle hält die Bezirke dieses Stadtstaats, und die Hinweise nennen die Ämter seiner Bezirke (eine Quelle mit der Leseart `district`). |
| `native_crs` | ganze Zahl | nein | 25832 oder 25833: Der Dienst findet nichts mit einem Rechteck in WGS 84 oder antwortet nur in seinem eigenen KBS und wird deshalb darin gefragt. |
| `layers` | Liste von Tabellen | ja | Die Schichten, unten. |

Eine Schicht hat `key` (ein Name wie oben, einmalig in ihrer Quelle), `type_name` (der WFS-Objekttyp; Buchstaben wie `ä` sind erlaubt und gehen prozentkodiert in die Anfrage) und
`reading`, das sagt, wie ihre Objekte zu Funden werden und welche weiteren Schlüssel sie nimmt:

| `reading` | Schlüssel | Bedeutung |
|---|---|---|
| `water` | `name`, `zone` (beide Pflicht), `citation`, `planned_attribute` mit `planned_value` und `planned_label`, `authority`, `name_form` | Ein Wasserschutzgebiet oder eine Zone; hat die Schicht geplante Zonen, das Attribut und der Wert, die eine kennzeichnen (die Zone sagt dann `planned_label` in Klammern, standardmäßig `geplant`). `authority` ist das Attribut der zuständigen Behörde. `name_form = "register"` liest den Namen, wie ein Register ihn schreibt: ohne Anführungszeichen und die Nummer am Ende, in der Schreibweise eines Namens. |
| `function` | `function` (Pflicht: `recreation`, `protected`, `natural`, `closed`), `name` | Wald mit einer Funktion oder einem Schutz. |
| `unit` | `administration`, `prefix`, `office` (alle Pflicht), `administration_attribute`, `unit_attribute` mit `unit_prefix`, `office_after`, `unit_after` | Eine Einheit einer Forstverwaltung; das Amt ist `prefix` und das Attribut `office`. Mit `administration_attribute` ist die Verwaltung `administration` und der Text dieses Attributs (`Bezirksamt ` und der Bezirk). Mit `unit_attribute` und `unit_prefix` nennt der Fund auch eine kleinere Einheit im Amt (`Revier ` und sein Name). `office_unless` und `office_exceptions` (1 bis 4 Paare aus `name` und `prefix`) sagen, wie aus einem Amtsnamen der Name der Hinweise wird: Ein Name, der `office_unless` enthält (in jeder Schreibweise), bleibt wie er ist, ein Name der Ausnahmen bekommt diesen Vorsatz statt `prefix`. `office_renames` (1 oder 2 Paare aus `starts_with` und `name`) gibt einem Amt, dessen Name mit dem Text beginnt, den ganzen Namen (wo ein Dienst einen langen Namen abschneidet). Mit `office_after` ist der Amtsname das, was im Attribut auf diesen Text folgt, bis zum nächsten `<` (ein Name, den nur ein Link nennt); ohne den Text entfällt der Fund. Mit `unit_after` beginnt der Name der Einheit nach dem ersten Vorkommen dieses Textes (eine vorangestellte Nummer). |
| `district` | `name` (Pflicht) | Ein Bezirk eines Stadtstaats, benannt durch das Attribut. |
| `green-space` | `name` (Pflicht), `fallback`, `district_attribute` mit `districts` (1 bis 16 Namen), `dedication`, `name_form` | Eine öffentliche Grünanlage: ihr Name, oder wo er leer ist das Attribut `fallback`. `district_attribute` hält die Nummer ihres Bezirks (ab 1) in der Liste `districts`, ohne die Liste den Namen des Bezirks. `dedication` ist das Attribut, das sagt, ob sie für die Öffentlichkeit gewidmet ist. `name_form = "park"` nimmt den Teil des Namens vor einem Komma (den Park, zu dem ein Teil gehört). |
| `playground` | keine | Ein öffentlicher Spielplatz; die Hinweise zählen sie. |
| `owner` | `owner_attribute` (Pflicht), `owners` (Pflicht, 1 bis 8 Namen) | Ein Flurstück eines öffentlichen Eigentümers: Das Attribut nennt den Eigentümer, und nur ein Eigentümer der Liste kommt mit Namen; den Namen jedes anderen lassen die Hinweise weg. |
| `state-forest` | `owner`, `prefix`, `office` (alle Pflicht), `office_unless`, `office_exceptions` | Landeswald und das Amt, das ihn betreut; der Amtsname folgt denselben Regeln wie bei einer `unit`. |
| `object` | `object` (Pflicht: die Art des Schutzobjekts, etwa `natural-monument`, `protected-landscape-part`, `biotope`), `name`, `citation`, `only_attribute` mit `only_values` (1 bis 8), `point_names` (1 bis 4 Attribute) | Ein geschütztes Objekt des Naturschutzrechts; mit `only` zählt ein Objekt nur, wenn das Attribut einen der Werte hat. Ein Punkt (ein Baum, ein Findling) nimmt seinen Namen aus dem ersten Attribut von `point_names`, das einen Wert hat; eine Fläche nimmt `name`. |
| `monument` | `monument` (Pflicht: die Art), `kind_from`, `link_attribute` mit `link_prefix` | Ein Denkmal der Liste; der Link zählt, wenn das Attribut mit `link_prefix` beginnt. |
| `function-code` | `code_attribute`, `codes` (1 bis 8 Tabellen aus `code`, `function` und `label`) (alle Pflicht), `name` und zusammen `water_prefix`, `water_length`, `zone`, `zone_after` | Die Funktion eines Waldes, die ein Code nennt. Ein Objekt, dessen Code in `codes` steht, ist Wald dieser `function` (`recreation`, `protected`, `natural`, `closed`), benannt vom Attribut `name` oder von `label`. Ein Code aus `water_length` Zeichen, der mit `water_prefix` beginnt, ist eine Zone eines Trinkwasserschutzgebiets: Das Attribut `zone` endet auf die Zone, nach dem Text `zone_after`. Jeder andere Code bleibt weg. |

Ein Schlüssel einer anderen Leseart ist `manifest.unknown-key`; ein Schlüssel, den eine Leseart braucht und der
Schicht fehlt, ist `manifest.missing-key`. Ein Programm ohne den Leser dieser Tabellen antwortet mit
`manifest.backend-missing`.

## `[[permits.shapefile]]`

Eine Quelle der Genehmigungshinweise, die ein Shapefile in einer Zip-Datei für das ganze Bundesland ist. Sie hat die
Schlüssel einer `[[permits.wfs]]`-Quelle, mit diesen Unterschieden: `url` ist die Adresse der Zip-Datei (https, ein
Host aus `[net] hosts`, keine Abfrage), `crs` ist das KBS ihrer Positionen (25832 oder 25833), und sie hat kein
`output_format`, `gml`, `native_crs` und `offices`. `layers` hat genau eine Schicht mit `key` und `reading` wie oben,
aber ohne `type_name`; das Programm liest `.shp` und `.dbf` der Zip-Datei, behält die Datensätze, deren Rechteck das
Kartengebiet trifft, und von jedem nur die Attribute, die die Leseart nennt. Die Zip-Datei liegt im Download-Cache und
wird nur neu geladen, wenn der Server eine neuere hat (höchstens 50 MB). Alle fünf Tabellen `[[permits.…]]` zusammen
halten höchstens 12 Quellen; die Quellen von `[[permits.wfs]]` kommen in den Hinweisen zuerst, dann die von `[[permits.shapefile]]`,
je in der Reihenfolge des Manifests. `adapters probe` fragt die Zip-Datei mit einem HEAD an.

## `[[permits.geojson]]`

Eine Quelle der Genehmigungshinweise, die eine GeoJSON-Datei für das ganze Bundesland ist. Sie hat die Schlüssel einer
`[[permits.shapefile]]`-Quelle: `url` ist die Adresse der Datei (https, ein Host aus `[net] hosts`, keine Abfrage),
`crs` das KBS ihrer Positionen (25832 oder 25833), `layers` hat genau eine Schicht ohne `type_name`; `output_format`,
`gml`, `native_crs` und `offices` gibt es nicht. Das Programm liest die Datei als `FeatureCollection`, behält die
Objekte, deren Rechteck das Kartengebiet trifft, und von jedem nur die Attribute, die die Leseart nennt. Die Datei liegt
im Download-Cache und wird nur neu geladen, wenn der Server eine neuere hat (höchstens 150 MB); eine Antwort, die keine
`FeatureCollection` ist, ersetzt sie nicht. Die Hinweise führen die Quellen von `[[permits.wfs]]` zuerst, dann die von
`[[permits.shapefile]]` und `[[permits.geojson]]`.

## `[[permits.arcgis]]`

Eine Quelle der Genehmigungshinweise, die ein ArcGIS-REST-Kartendienst ist. Sie hat die Schlüssel einer
`[[permits.wfs]]`-Quelle, aber `url` ist die Adresse des Kartendienstes (bis `MapServer`, https, ein Host aus
`[net] hosts`, keine Abfrage), und `output_format`, `gml`, `crs`, `native_crs` und `offices` gibt es nicht. Das
`type_name` einer Schicht ist ihre Nummer im Kartendienst (ein bis vier Ziffern). Das Programm fragt die `query` jeder
Schicht mit dem Rechteck des Kartengebiets in WGS 84, Seite für Seite, solange der Dienst weitere meldet, und behält von
jedem Objekt nur die Attribute, die die Leseart nennt. Ein Dienst hat 1 bis 8 Schichten. Die Hinweise führen die Quellen
von `[[permits.wfs]]` zuerst, dann die von `[[permits.shapefile]]`, `[[permits.geojson]]` und `[[permits.arcgis]]`.

## `[[permits.getfeatureinfo]]`

Eine Quelle der Genehmigungshinweise, die ein WMS ist, den das Programm an Punkten fragt: Seine GetFeatureInfo nennt,
was an einem Punkt liegt, ohne dessen Geometrie. Sie hat `key`, `label`, `what`, `credit`, `gaps`, `note` und
`sections` wie eine `[[permits.wfs]]`-Quelle, aber kein `url`, `output_format`, `gml`, `crs`, `native_crs` und
`offices`: Jede Schicht nennt ihren Dienst. Eine Schicht hat `key` und `reading` wie oben, `url` (https, ein Host aus
`[net] hosts`, keine Abfrage), `wms_layers` (bis zu 24 Schichtnamen des WMS, durch Kommas getrennt, zusammen
angefragt) und `one` (Standard `false`; `true`, wo die Schichten sich nicht überlappen, etwa die Reviere eines
Bundeslandes: Ein Punkt behält dann nur sein erstes Objekt, weil ein Server nahe einer Grenze für beide Seiten
antwortet); ein `type_name` hat sie nicht. Das Programm legt ein Raster aus höchstens 25 Zellen über das Kartengebiet,
keine Seite kürzer als 50 m, fragt in der Mitte jeder Zelle an und speichert jede Antwort mit ihrer Zelle als Fläche.
Die Hinweise nennen die Anteile Schätzungen (ADR 0139). Die Tabellen aller fünf Arten halten zusammen höchstens
12 Quellen; die Hinweise führen die Quellen von `[[permits.wfs]]` zuerst, dann die von `[[permits.shapefile]]`,
`[[permits.geojson]]`, `[[permits.arcgis]]` und `[[permits.getfeatureinfo]]`, je in der Reihenfolge des Manifests.

## `[point_cloud]`

Woher die LAZ-Kacheln der Vegetationskandidaten kommen. Optional; nur die eingebauten Adapter nutzen sie. Das Backend des
Bundeslandes behält die Namen der Kacheln und die Art, die Antworten zu lesen; das Manifest nennt, wo (ADR 0189,
Nachtrag). Ein Ordner-Adapter, der ein eingebautes Bundesland ersetzt, behält keine Vegetation aus Punktwolken, weil
dafür Code nötig ist. Ein Manifest mit `[point_cloud]` braucht freemapper 0.29.0 oder neuer (`min_freemapper`).

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `kind` | Text | ja | `laz-tiles` (Kacheln nach Rasterposition in einem Ordner), `index-json` (der Ordner listet seine Kacheln in einem JSON-Index), `meta4` (ein Metalink listet die Kacheln), `currency-csv` (eine CSV nennt die Befliegungsdaten) `zip-archives` (Archive, die je viele Kacheln halten) oder `stac-copc` (COPC-Dateien, die eine STAC-API listet; `url` ist die API, kein Index). |
| `url` | URL | ja | Der Ordner der Kacheln oder Archive, ohne Schrägstrich am Ende. https, ein Host aus `[net] hosts`, keine Abfrage. |
| `index_url` | URL | bei `index-json`, `meta4`, `currency-csv` | Die Indexdatei; die anderen Arten lehnen sie ab. |

## `[auth]`

HTTP-Basic-Zugangsdaten für einen Host, gelesen aus zwei Umgebungsvariablen. Optional; **nur die in freemapper
eingebauten Adapter dürfen sie angeben**: Ein Ordner-Adapter mit dieser Tabelle wird ausgelassen
(`manifest.auth-builtin-only`), weil die Tabelle ein Passwort an einen Host schicken würde, den der Ordner nennt.

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `host` | Text | ja | Der eine Host, der den Kopf `Authorization` bekommt, einer aus `[net] hosts` (sonst `manifest.auth-host`). Kein anderer Host bekommt ihn, auch nicht über eine Weiterleitung. |
| `user_env` | Text | ja | Die Variable mit dem Benutzernamen: `FREEMAPPER_` und 1 bis 40 Großbuchstaben, Ziffern oder `_`. |
| `password_env` | Text | ja | Die Variable mit dem Passwort, wie `user_env`. |
| `products` | Liste von Texten | ja | 1 bis 6 Namen dessen, was man bestellt, um ein Konto zu bekommen, das funktioniert, je höchstens 80 Zeichen; die Meldung nennt sie, wenn eine Variable fehlt. |

## `[preview]`

Das Luftbild auf der Karte der Gebietsseite. Die Tabelle kann fehlen.

| Schlüssel | Typ | Pflicht | Bedeutung und Grenzen |
|---|---|---|---|
| `wms` | URL | ja | Ein WMS, der EPSG:3857 liefert. |
| `layer` | Ebene | ja | |
| `format` | Text | ja | `image/png` oder `image/jpeg`. |
| `params` | Tabelle | nein | Wie oben. |
| `attribution` | Text | ja | Die Quellenangabe auf der Karte, höchstens 200, mit `{year}` (dem laufenden Jahr) höchstens einmal. |
| `agency` | Text | ja | Der Kurzname des Amts, für den Namen der Ebene; höchstens 40. |

## `[estimate]`

Megabyte je km² für die Download-Schätzung, wo der Adapter es besser weiß als die Vorgaben (8 für ein Luftbild
aus einem WMS, 4 für ein Höhenmodell aus einem WCS). Jeder Wert über 0 bis 10 000: `orthophoto_mb_per_km2`,
`terrain_mb_per_km2`, `surface_mb_per_km2`.

## Befunde

`freemapper adapters check` und der Lader nennen jeden Befund mit seinem Code. Ein Befund hält den Adapter
draußen, eine Warnung nicht. Die Texte der Befunde sind englisch.

| Code | Was er bedeutet |
|---|---|
| `manifest.too-large` | Das Manifest ist größer als 64 KiB. |
| `manifest.syntax` | Kein TOML. |
| `manifest.format` | `format` fehlt oder ist nicht 1. |
| `manifest.unknown-key` | Ein Schlüssel, den das Format nicht hat, oder einer einer anderen `kind`. |
| `manifest.missing-key` | Ein Schlüssel, den die Tabelle oder ihre `kind` braucht. |
| `manifest.type` | Ein Wert vom falschen Typ. |
| `manifest.id` | Eine Kennung, die nicht zum Muster passt oder nicht der Name des Ordners ist. |
| `manifest.min-freemapper` | Keine Version `x.y.z`. |
| `manifest.crs` | Ein Koordinatensystem, das der Schlüssel nicht erlaubt. |
| `manifest.names` | Ein leerer oder zu langer Name. |
| `manifest.value` | Ein Wert außerhalb seines Bereichs oder Musters. |
| `manifest.auth-host` | Der Host von `[auth]` steht nicht in `[net] hosts`. |
| `manifest.auth-builtin-only` | Ein Ordner-Adapter gibt `[auth]` an. |
| `manifest.file-name` | Ein Dateiname, der kein einfacher Name im Ordner ist. |
| `manifest.geofabrik` | Kein Pfad eines Auszugs auf dem Geofabrik-Server. |
| `manifest.osm` | Die Auszüge passen nicht zusammen. |
| `manifest.licence` | Eine Lizenz außerhalb der Liste oder `other` ohne ihren Text. |
| `manifest.attribution` | Eine Quellenangabe, die leer oder zu lang ist oder einen Zeilenumbruch oder einen zweiten Platzhalter hat. |
| `manifest.kind` | Eine unbekannte `kind`, oder `kind` und `backend` widersprechen sich. |
| `manifest.date-kind` | Eine unbekannte `kind` einer Datumsabfrage, oder `wms-featureinfo` ohne WMS. |
| `manifest.normalise` | Eine unbekannte Voreinstellung für `normalise`. |
| `manifest.params` | Ein Anfrageparameter, den das Manifest nicht setzen darf. |
| `manifest.too-many-urls` | Mehr als 64 URLs. |
| `manifest.empty` | Weder `[alkis]` noch `[orthophoto]`. |
| `manifest.rasters` | Rastertabellen, die nicht zusammenpassen. |
| `manifest.backend-missing` | Ein Rasterbackend, das dieses Programm nicht hat. |
| `manifest.file-missing` | Eine Datei, die das Manifest nennt, fehlt oder lässt sich nicht lesen. |
| `adapter.folder` | Der Ordner ist eine Verknüpfung, hat zu viele Dateien oder lässt sich nicht lesen. |
| `adapter.needs-newer` | Das Manifest verlangt ein neueres freemapper. |
| `adapter.duplicate` | Die Kennung ist vergeben. Ein Ordner ersetzt einen eingebauten Adapter, einmal, und keinen anderen. |
| `adapter.replaces-built-in` | Ein Hinweis, der Adapter lädt: Er tritt an die Stelle des eingebauten Adapters mit seiner Kennung. |
| `adapter.replacement-outdated` | Ein Hinweis, der Adapter lädt: Der eingebaute Adapter, den er ersetzt, hat eine höhere `revision`. |
| `adapter.provider-shared` | Eigene Dienste unter dem Anbieter eines anderen Adapters. Auch `adapters check` meldet das. |
| `boundary.too-large` | Eine Grenzdatei über 2 MiB oder mit mehr als einer Million Stützpunkten. |
| `boundary.format` | Kein GeoJSON mit einem Polygon-Feature. |
| `boundary.crs` | Positionen, die nicht zum genannten Koordinatensystem gehören können. |
| `boundary.invalid` | Keine gültige Geometrie. |
| `policy.url` | Eine URL, die nicht `https` auf Port 443 mit DNS-Name und ohne Abfrage ist. |
| `policy.host` | Ein Eintrag von `[net] hosts`, der kein DNS-Name ist. |
| `policy.host-not-declared` | Eine URL, deren Host nicht in `[net] hosts` steht. |

Warnungen:

| Code | Was er bedeutet |
|---|---|
| `adapter.rules-not-read` | Der Ordner hat eine `rules.toml`, die dieses freemapper nicht liest. |
| `check.never-verified` | Das Manifest hat kein `last_verified`. |
| `check.verified-long-ago` | `last_verified` liegt mehr als zwölf Monate zurück. |
| `check.built-in-id` | Ein Adapter mit dieser Kennung ist ins Programm eingebaut; aus einem Adapterordner ersetzt dieser ihn. |
| `check.built-in-newer` | Der eingebaute Adapter mit dieser Kennung hat eine höhere `revision` als der Ordner; `adapters export` schreibt ihn neu. |
| `check.prefix-shared` | Ein eingebauter Adapter hat dasselbe `object_id_prefix`. |
| `check.boundary-area` | Die Grenze umschließt weniger als 1 km² oder mehr als 2 000 000 km²: wahrscheinlich die falsche Einheit. |
| `check.shares-ground` | Der Adapter liegt auf dem Gebiet eines anderen: Beide haben mehr als ein Hundertstel der kleineren Region gemeinsam. Eine Karte dort bekommt die Objekte beider. |

## Vollständige Beispiele

Die Manifeste der eingebauten Bundesländer liegen in
[`crates/adapters/de/manifests/`](https://github.com/HenryJobst/freemapper/tree/main/crates/adapters/de/manifests). Sachsen-Anhalt deklariert jede Quelle
als Dienst. Das Saarland deklariert das Kataster und nennt ein Backend für die Raster. Hamburg nutzt eine OGC
API mit einem WFS als Ersatz. Brandenburg hat das volle ALKIS (`[[extra.nas]]`) und zwei Baumkataster. Berlin hat
kein `[alkis]`: Sein Kataster ist Code.
