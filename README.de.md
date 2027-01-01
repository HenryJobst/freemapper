<p align="center"><img src="docs/banner/banner.de.svg" alt="freemapper – Orientierungslaufkarten aus offenen Geodaten"></p>

[Website](https://freemapper.de/de/) · [English version](README.md) · [Handbuch](docs/manual/de.md) · [Glossar](docs/glossary.md) · [Änderungen](CHANGELOG.de.md) · [Beispiele](examples/README.de.md)


<!-- badges:start -->
[![Version](https://img.shields.io/github/v/release/HenryJobst/freemapper?label=Version)](https://github.com/HenryJobst/freemapper/releases/latest) [![Downloads](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/HenryJobst/freemapper/badges/downloads.json)](https://github.com/HenryJobst/freemapper/releases/latest) [![Commits](https://img.shields.io/github/commit-activity/t/HenryJobst/freemapper?label=Commits)](https://github.com/HenryJobst/freemapper/commits/main) [![CI](https://img.shields.io/github/actions/workflow/status/HenryJobst/freemapper/ci.yml?branch=main&label=CI)](https://github.com/HenryJobst/freemapper/actions/workflows/ci.yml)

[![Tests](https://img.shields.io/badge/Tests-6100%2B-blue)](docs/tests.json) [![Rust LoC](https://img.shields.io/badge/Rust_LoC-305k%2B-blue)](crates) [![Testbudget](https://img.shields.io/badge/Testbudget-20_min-blue)](docs/tests.json) [![Zeilenabdeckung](https://img.shields.io/badge/Coverage-96.3%25-brightgreen)](docs/coverage.json) [![Hygiene](https://img.shields.io/badge/Hygiene-20-brightgreen)](scripts/check.sh)

[![MSRV](https://img.shields.io/badge/MSRV-1.91-blue)](Cargo.toml) [![ADRs](https://img.shields.io/badge/ADRs-330%2B-blue)](docs/adr/README.md) [![Lizenz](https://img.shields.io/badge/Lizenz-AGPL--3.0--or--later-blue)](LICENSE)
<!-- badges:end -->

<!-- claude-cost:start -->
[![KI-Aufwand (Claude API): 5.802 $](https://img.shields.io/badge/KI--Aufwand%20%28Claude%20API%29-5.802%20%24-8A2BE2)](docs/ai-cost/history.csv)
<!-- claude-cost:end -->

[![Sponsor](https://img.shields.io/badge/Sponsor-GitHub%20Sponsors-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/HenryJobst)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-freemapper-FF5E5B?logo=kofi&logoColor=white)](https://ko-fi.com/freemapper)

<p align="center"><a href="examples/berlin-viktoriapark/preview.webp"><img src="examples/berlin-viktoriapark/preview-medium.webp" alt="Trainingskarte Viktoriapark, Berlin-Kreuzberg, von freemapper erzeugt" width="760"></a><br><sub>Viktoriapark, Berlin-Kreuzberg (Sprint 1:4000), von freemapper aus offenen Daten erzeugt. Das Bild ist die Trainingskarte, die man so drucken und laufen kann; ein Klick zeigt sie in voller Größe, als <a href="examples/berlin-viktoriapark/berlin-viktoriapark-training.pdf">PDF</a> zum Drucken. Der <a href="examples/berlin-viktoriapark/berlin-viktoriapark-candidates.pdf">Prüfausdruck</a> zeigt alle Kandidaten lagetreu; mehr unter <a href="examples/README.de.md">Beispiele</a>.</sub></p>

<p align="center"><b>Die Ebenen derselben Karte</b>: die Grundkarte selbst, die sieben Kandidaten-Layer und die Vorlagen hinter der Karte. Ein Klick zeigt eine Ebene in voller Größe, wie die Karte darüber.</p>

<p align="center"><b>Grundkarte</b></p>

<table align="center">
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/map.webp"><img src="examples/berlin-viktoriapark/layers/map-thumb.webp" width="151" height="151" alt="Grundkarte (ohne Kandidaten)" loading="lazy"></a><br><sub>Grundkarte</sub></td></tr>
</table>

<p align="center"><b>Kandidaten-Layer</b></p>

<table align="center">
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-terrain.webp"><img src="examples/berlin-viktoriapark/layers/candidates-terrain-thumb.webp" width="151" height="151" alt="Gelände" loading="lazy"></a><br><sub>Gelände</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-water.webp"><img src="examples/berlin-viktoriapark/layers/candidates-water-thumb.webp" width="151" height="151" alt="Gewässer (hier leer)" loading="lazy"></a><br><sub>Gewässer (hier leer)</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-vegetation.webp"><img src="examples/berlin-viktoriapark/layers/candidates-vegetation-thumb.webp" width="151" height="151" alt="Vegetation" loading="lazy"></a><br><sub>Vegetation</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-paths.webp"><img src="examples/berlin-viktoriapark/layers/candidates-paths-thumb.webp" width="151" height="151" alt="Wege" loading="lazy"></a><br><sub>Wege</sub></td></tr>
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-barriers.webp"><img src="examples/berlin-viktoriapark/layers/candidates-barriers-thumb.webp" width="151" height="151" alt="Barrieren" loading="lazy"></a><br><sub>Barrieren</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-features.webp"><img src="examples/berlin-viktoriapark/layers/candidates-features-thumb.webp" width="151" height="151" alt="Objekte" loading="lazy"></a><br><sub>Objekte</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/candidates-out-of-bounds.webp"><img src="examples/berlin-viktoriapark/layers/candidates-out-of-bounds-thumb.webp" width="151" height="151" alt="Sperrgebiete" loading="lazy"></a><br><sub>Sperrgebiete</sub></td></tr>
</table>

<p align="center"><b>Vorlagen hinter der Karte</b></p>

<table align="center">
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/orthophoto.webp"><img src="examples/berlin-viktoriapark/layers/orthophoto-thumb.webp" width="151" height="151" alt="Orthofoto" loading="lazy"></a><br><sub>Orthofoto</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/hillshade.webp"><img src="examples/berlin-viktoriapark/layers/hillshade-thumb.webp" width="151" height="151" alt="Schummerung" loading="lazy"></a><br><sub>Schummerung</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/slope.webp"><img src="examples/berlin-viktoriapark/layers/slope-thumb.webp" width="151" height="151" alt="Hangneigung" loading="lazy"></a><br><sub>Hangneigung</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/relief.webp"><img src="examples/berlin-viktoriapark/layers/relief-thumb.webp" width="151" height="151" alt="Lokales Relief" loading="lazy"></a><br><sub>Lokales Relief</sub></td></tr>
<tr><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/ndsm.webp"><img src="examples/berlin-viktoriapark/layers/ndsm-thumb.webp" width="151" height="151" alt="nDOM" loading="lazy"></a><br><sub>nDOM</sub></td><td width="170" align="center" valign="top"><a href="examples/berlin-viktoriapark/layers/k5.webp"><img src="examples/berlin-viktoriapark/layers/k5-thumb.webp" width="151" height="151" alt="K5 (Berlin)" loading="lazy"></a><br><sub>K5 (Berlin)</sub></td></tr>
</table>

freemapper erzeugt aus amtlichen Geodaten (Geländemodell, nDOM, Luftbild, ALKIS) und OpenStreetMap
ein **Startprojekt für OpenOrienteering Mapper (OOM) und auf Wunsch auch für OCAD**: eine
georeferenzierte Karte, in der verlässliche Kartenobjekte schon symbolisiert sind, plus Kartenvorlagen
für alles, was der Kartierer selbst beurteilen muss. Gezeichnet und im Gelände geprüft wird weiterhin
in OOM oder OCAD.

- **Ausgabe:**
  - immer eine OOM-Karte (`.omap`);
  - mit `--ocad` zusätzlich eine OCAD-Karte (`.ocd`, OCAD 12 und neuer), siehe
    [Ausgangsstand für OCAD](#ausgangsstand-für-ocad);
  - mit `--pdf` die druckfertige Karte als PDF, mit `--pdf-candidates` den Prüfausdruck mit allen Kandidaten, mit
    `--training` die Trainingskarte, die man druckt und läuft, wie sie ist (OOM-Karte und PDF), siehe
    [Karte als PDF](#karte-als-pdf).
- Läuft als ein einzelnes Programm unter Linux, macOS und Windows, ohne GIS-Installation.
- Bedienung per Kommandozeile, über eine Seite im Browser oder die Desktop-Anwendung, in denen man das
  Kartengebiet wählt und die Karte mit allen Optionen gleich erzeugt (siehe
  [Gebiet im Browser wählen](#gebiet-im-browser-wählen) und
  [Gebiet in der Desktop-Anwendung wählen](#gebiet-in-der-desktop-anwendung-wählen)), oder über KI-Agenten
  (MCP-Server).
- Regionen: alle 16 Bundesländer und weitere Länder, siehe [Unterstützte Länder](#unterstützte-länder).
  Die Datenquellen je Bundesland stehen unter [Regionen](#regionen).
- Kartenarten: Schulhofkarten 1:1000, Sprintkarten 1:500 bis 1:8000 (üblich 1:3000, 1:4000, 1:5000; 1:5000 steht nicht
  in der Norm, freemapper-print warnt dort) und Waldkarten 1:5000 bis 1:25 000 (üblich 1:7500, 1:10 000, 1:15 000).
- Beispiele: je Bundesland ein fertiges Projekt mit OOM-Karte, OCAD-Ausgangsstand und PDF, siehe
  [Beispiele](#beispiele).

## Unterstützte Länder

| Land | Stand | Gebiet |
|---|---|---|
| Belgien\* | nutzbar | Schulhof-, Sprint- und Waldkarten für ganz Belgien mit Gelände, Orthofoto und Gebäuden von Digitaal Vlaanderen (Flandern) und UrbIS (Brüssel), ohne Schlüssel. Wallonien: Orthofoto und Gebäude des SPW; das Gelände lädt man selbst herunter. Wege und Landnutzung aus OpenStreetMap. Punktwolken nur in Flandern und nur auf Wunsch; Genehmigungshinweise je Region (Gemeinden, Schutzgebiete, Kulturerbe). [Handbuch](docs/manual/de.md#belgien), [Beispiele](examples/README.de.md#belgien) |
| Dänemark\* | nutzbar | Schulhof-, Sprint- und Waldkarten mit Gelände, Oberflächenmodell und Luftbild von Datafordeler. Braucht einen kostenlosen API-Schlüssel (`FREEMAPPER_DK_TOKEN`). Gebäude und Landnutzung von GeoDanmark, Wege aus OpenStreetMap, Genehmigungshinweise zu Natura-2000-Gebieten und Fortidsminder, noch ohne Punktwolken. [Handbuch](docs/manual/de.md#dänemark), [Beispiele](examples/README.de.md#dänemark) |
| Deutschland | nutzbar | alle 16 Bundesländer ([Tabelle](#regionen)) |
| Emilia-Romagna\* | nutzbar | Schulhof-, Sprint- und Waldkarten mit LiDAR-Gelände (0,5 m, sonst 5 m), Luftbild der offenen Befliegungen der Region, ohne Schlüssel. Gebäude, Wege und Landnutzung aus OpenStreetMap. Noch kein nDOM, keine Punktwolken, keine Genehmigungshinweise. [Handbuch](docs/manual/de.md#emilia-romagna), [Beispiele](examples/README.de.md#italien) |
| Estland\* | nutzbar | Schulhof-, Sprint- und Waldkarten mit Gelände und Oberflächenmodell (1 m) und Luftbild (10 oder 20 cm) des Maa- ja Ruumiamet, in UTM 35N, ohne Schlüssel. Gebäude und Landnutzung aus der Topografischen Datenbank ETAK, Wege aus OpenStreetMap, Vegetation aus Laser-Punktwolken. Mit Genehmigungshinweisen (Schutzgebiete, Denkmäler, Gemeinden). [Handbuch](docs/manual/de.md#estland), [Beispiele](examples/README.de.md#estland) |
| Finnland\* | nutzbar | Schulhof-, Sprint- und Waldkarten mit Gelände (2 m) und Luftbild (25 cm) des Maanmittauslaitos, in UTM 35N. Braucht einen kostenlosen API-Schlüssel (`FREEMAPPER_FI_TOKEN`). Gebäude und Landnutzung aus der Topografischen Datenbank, Wege aus OpenStreetMap, Vegetation aus Laser-Punktwolken, Genehmigungshinweise aus Syke und Museovirasto. [Handbuch](docs/manual/de.md#finnland), [Beispiele](examples/README.de.md#finnland) |
| Frankreich | nutzbar | Schulhof-, Sprint- und Waldkarten für das Mutterland und Korsika mit offenen Daten des IGN, Punktwolken für die Vegetation und Genehmigungshinweisen. [Handbuch](docs/manual/de.md#frankreich), [Beispiele](examples/README.de.md#frankreich) |
| Großbritannien\* | nutzbar | Schulhof-, Sprint- und Waldkarten für England, Wales und Schottland aus OpenStreetMap und LiDAR, mit Genehmigungshinweisen. Kein Luftbild. [Handbuch](docs/manual/de.md#großbritannien), [Beispiele](examples/README.de.md#england) |
| Niederlande\* | nutzbar | Schulhof-, Sprint- und Waldkarten für die europäischen Niederlande mit offenen Daten von PDOK (ohne Schlüssel). Mit Laser-Punktwolken des AHN für die Vegetation und Genehmigungshinweisen (Natura 2000, Denkmäler, Gemeinden). [Handbuch](docs/manual/de.md#niederlande), [Beispiele](examples/README.de.md#niederlande) |
| Nordirland\* | nutzbar | Schulhof-, Sprint- und Waldkarten mit Gelände aus LiDAR, wo es beflogen wurde, sonst aus einem groben 50-m-Modell. Kein Luftbild, Genehmigungshinweise vorhanden. [Handbuch](docs/manual/de.md#nordirland), [Beispiele](examples/README.de.md#nordirland) |
| Norwegen\* | nutzbar | Schulhof-, Sprint- und Waldkarten mit Gelände und Oberflächenmodell von Kartverket (0,25 m, ohne Schlüssel). Gebäude, Wege und Landnutzung aus OpenStreetMap. Kein Luftbild, Genehmigungshinweise für Schutzgebiete, Fylker und Kommunen, noch ohne Punktwolken. [Handbuch](docs/manual/de.md#norwegen), [Beispiele](examples/README.de.md#norwegen) |
| Österreich\* | nutzbar | Karten für ganz Österreich mit offenen Daten des BEV, Luftbild von basemap.at und Genehmigungshinweisen. [Handbuch](docs/manual/de.md#österreich), [Beispiele](examples/README.de.md#österreich) |
| Polen | nutzbar | Sprint- und Waldkarten für ganz Polen mit Daten von GUGiK (Kataster EGiB) und Genehmigungshinweisen. [Handbuch](docs/manual/de.md#polen), [Beispiele](examples/README.de.md#polen) |
| Portugal\* | nutzbar | Schulhof-, Sprint- und Waldkarten für das Festland. Das Geländemodell lädt man nach einer kostenlosen Anmeldung selbst herunter. Noch ohne Genehmigungshinweise. [Handbuch](docs/manual/de.md#portugal), [Beispiele](examples/README.de.md#portugal) |
| Schweden\* | nutzbar | Daten der Lantmäteriet (kostenloses Geotorget-Konto nötig), Wege aus OpenStreetMap, Genehmigungshinweise zu Schutzgebieten und Denkmälern. [Handbuch](docs/manual/de.md#schweden), [Beispiele](examples/README.de.md#schweden) |
| Schweiz | nutzbar | Karten für die ganze Schweiz und Liechtenstein mit offenen Daten der swisstopo (ohne Schlüssel) und Genehmigungshinweisen. Programmtexte auch auf Französisch und Italienisch. [Handbuch](docs/manual/de.md#schweiz), [Beispiele](examples/README.de.md#schweiz) |
| Spanien\* | nutzbar | Schulhof-, Sprint- und Waldkarten für das Festland, die Balearen und die Kanarischen Inseln mit Daten des IGN. Das 2-m-Gelände lädt man optional von Hand, sonst gilt ein 5-m-Modell. Noch ohne Genehmigungshinweise. [Handbuch](docs/manual/de.md#spanien), [Beispiele](examples/README.de.md#spanien) |
| Trentino\* | nutzbar | Schulhof-, Sprint- und Waldkarten mit Gelände und Oberflächenmodell (LiDAR 2014) und Luftbild (2015) der Autonomen Provinz Trient, ohne Schlüssel. Gebäude, Wege und Landnutzung aus OpenStreetMap. Vegetation aus Laser-Punktwolken; noch ohne Genehmigungshinweise. [Handbuch](docs/manual/de.md#trentino) |
| Tschechien | nutzbar | Karten für ganz Tschechien mit Daten des ČÚZK und Genehmigungshinweisen. [Handbuch](docs/manual/de.md#tschechien), [Beispiele](examples/README.de.md#tschechien) |

\* Einschränkungen:

- Belgien: eine Fläche darf über Regionsgrenzen reichen (Flandern, Brüssel, Wallonien), dann ohne nDOM; in Wallonien hält die erste Karte an, bis das Gelände (GeoTIFF des SPW) von Hand in den Ordner gelegt ist; die erste Karte lädt den OpenStreetMap-Auszug des Landes (0,7 GB).
- Dänemark: ohne API-Schlüssel von Datafordeler läuft keine Karte; die erste Karte lädt den OpenStreetMap-Auszug des Landes (500 MB).
- Trentino: Gelände von 2014 und Luftbild von 2015, neuere Gebäude und Rodungen fehlen darin; je km² lädt die erste Karte etwa 64 MB Höhenmodelle. Südtirol wird noch nicht unterstützt.
- Emilia-Romagna: auf etwa einem Drittel der Fläche Gelände nur mit 5 m; nicht überall ein offenes Luftbild.
- Estland: außerhalb der Ortschaften lädt die erste Karte ein Luftbildblatt von 5 km (170 bis 350 MB).
- Finnland: ohne API-Schlüssel des Maanmittauslaitos läuft keine Karte; die erste Karte lädt den OpenStreetMap-Auszug des Landes (780 MB).
- Großbritannien: kein Luftbild, Gebäude nur aus OpenStreetMap; wo LiDAR fehlt, nur grobes 50-m-Gelände.
- Niederlande: die erste Karte lädt den OpenStreetMap-Auszug des Landes (1,35 GB), und die Punktwolken brauchen Minuten je km².
- Nordirland: kein Luftbild, Gebäude nur aus OpenStreetMap; abseits der LiDAR-Gebiete nur grobes 50-m-Gelände.
- Norwegen: kein Luftbild (Norge i bilder verlangt ein GeoID-Konto); die erste Karte lädt den OpenStreetMap-Auszug des Landes (1,4 GB).
- Österreich: Denkmäler nur als allgemeiner Hinweis, ohne ihre Lage.
- Portugal: das Geländemodell lädt man nach einer Anmeldung selbst herunter; kein Oberflächenmodell, keine Genehmigungshinweise.
- Schweden: nötig ist ein kostenloses Geotorget-Konto; das nDSM entsteht aus den Laserpunkten.
- Spanien: Das 5-m-Gelände dient als Ersatz. Optionale 2-m-Dateien (MDT02, MDS02), die man selbst herunterlädt, ersetzen es dort, wo sie liegen. Keine Genehmigungshinweise.

Weitere Länder sind geplant; Liste und Fortschritt stehen in [Issue 227](https://github.com/HenryJobst/freemapper/issues/227).

## Die freemapper-Suite

freemapper ist der erste Schritt einer Werkzeugkette für Orientierungslauf-Karten. Die letzten beiden Schritte sind
eigene Projekte und noch in Entwicklung:

1. freemapper liefert den Ausgangsstand der Karte.
2. Die Karte zeichnet man in OOM oder OCAD weiter, am Rechner oder im Gelände. Für OOM bringt die App
   [freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer) sie auf ein Android-Tablet und zurück; die OCAD-Datei
   bearbeitet man mobil mit der OCAD App.
3. [freemapper-courseplan](https://github.com/HenryJobst/freemapper-courseplan) legt die Bahnen in einem
   Editor im Browser und prüft sie gegen die Wettkampfbestimmungen.
4. [freemapper-print](https://github.com/HenryJobst/freemapper-print) druckt die Kartenblätter, ein Blatt je
   Bahn, mit Bahnaufdruck und Postenbeschreibung.

Code, den mehrere dieser Programme brauchen, liegt in einer gemeinsamen Bibliothek:
[freemapper-core](https://github.com/HenryJobst/freemapper-core). Das sind kleine Rust-Crates, zum Beispiel
`freemapper-fs` für Dateizugriffe, die das Projekt nie verlassen. Die Programme binden sie nach und
nach in einer festen Version ein, statt den Code zu kopieren.

## Status

Aktuelle Version ist [v0.42.0](https://github.com/HenryJobst/freemapper/releases/tag/v0.42.0) vom
31. Dezember 2026 (was sich geändert hat, steht in den [Änderungen](CHANGELOG.de.md)).

freemapper ist noch in Entwicklung.

- **Karten:** Schulhof-, Sprint- und Waldkarten. Welche Länder nutzbar sind, steht unter
  [Unterstützte Länder](#unterstützte-länder), die Daten je Bundesland unter [Regionen](#regionen).
- **Ausgaben:** Karte für OpenOrienteering Mapper, auf Wunsch PDF, Trainingskarte, OCAD-Ausgangsstand und
  [Hinweise zu Genehmigungen](docs/manual/de.md#12-hinweise-zu-genehmigungen) (keine Rechtsauskunft).
- **Sprachen:** Deutsch, Englisch, Polnisch und 18 weitere, die maschinell entworfen sind; Korrekturen sind
  willkommen ([Handbuch](docs/manual/de.md), Kapitel 15).
- **Als Nächstes:** weitere Länder. Die deutschen Bundesländer sind fertig.
- **Mitmachen:** Ein Land, das der Autor nicht selbst einbaut, kann als Beitrag dazukommen
  ([Anleitung](docs/adapters/de.md)).

## Handbuch

Das [Handbuch](docs/manual/de.md) führt Schritt für Schritt vom Gebiet zur fertigen Karte, auch ohne Erfahrung
mit der Kommandozeile. Die meistgebrauchten Kapitel:

- [Installation](docs/manual/de.md#3-installation)
- [Mit einem KI-Assistenten](docs/manual/de.md#4-weg-a-mit-einem-ki-assistenten) oder
  [ohne Assistent](docs/manual/de.md#5-weg-b-ohne-assistent)
- [Das Kartengebiet wählen](docs/manual/de.md#6-das-kartengebiet-wählen): im Browser oder in der Desktop-Anwendung
- [Was im Gelände zu prüfen ist](docs/manual/de.md#9-was-im-gelände-zu-prüfen-ist)
- [Meldungen und was zu tun ist](docs/manual/de.md#15-meldungen-und-was-zu-tun-ist)

## Beispiele

Für jedes unterstützte Bundesland liegt ein fertiges Sprintkarten-Projekt im Repository, mit OOM-Karte,
OCAD-Datei, Trainingskarte und Prüfausdruck. Zwei Beispiele vorab. Die Bilder zeigen die Trainingskarte; ein Klick
zeigt sie in voller Größe, der Link darunter öffnet sie als PDF, daneben steht der Prüfausdruck:

| Bundesland | Gebiet | Vorschau |
|---|---|---|
| Berlin | [Viktoriapark, Kreuzberg](https://github.com/HenryJobst/freemapper/tree/main/examples/berlin-viktoriapark/) | <a href="examples/berlin-viktoriapark/preview.webp"><img src="examples/berlin-viktoriapark/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="examples/berlin-viktoriapark/berlin-viktoriapark-training.pdf">PDF</a> · <a href="examples/berlin-viktoriapark/berlin-viktoriapark-candidates.pdf">Prüfausdruck</a> · <a href="examples/berlin-viktoriapark/layers.de.md">Ebenen</a> |
| Rheinland-Pfalz | [Reichsburg und Altstadt Cochem](https://github.com/HenryJobst/freemapper/tree/main/examples/rheinland-pfalz-cochem/) | <a href="examples/rheinland-pfalz-cochem/preview.webp"><img src="examples/rheinland-pfalz-cochem/preview-thumb.webp" width="220" alt="" loading="lazy"></a><br><a href="examples/rheinland-pfalz-cochem/rheinland-pfalz-cochem-training.pdf">PDF</a> · <a href="examples/rheinland-pfalz-cochem/rheinland-pfalz-cochem-candidates.pdf">Prüfausdruck</a> · <a href="examples/rheinland-pfalz-cochem/layers.de.md">Ebenen</a> |

Alle Beispiele mit Vorschau, wie die Gebiete ausgewählt wurden und wie viele Objekte jede Karte hat, stehen in
der [Beispielübersicht](https://github.com/HenryJobst/freemapper/blob/main/examples/README.de.md), nach Ländern geordnet. Die aus Deutschland, je Bundesland eine Sprint- und eine
Waldkarte, stehen auf der Seite [Beispiele aus Deutschland](https://github.com/HenryJobst/freemapper/blob/main/examples/deutschland.md). Dasselbe Gebiet in den drei Inhaltsprofilen
`safe`, `balanced` und `full` zeigt die [Gegenüberstellung](https://github.com/HenryJobst/freemapper/blob/main/examples/vergleich.md).

## Gebiet im Browser wählen

Am einfachsten zeichnet man das Kartengebiet im Browser:

```sh
freemapper select mein-schulhof --kind schoolyard
```

[![Gebietsauswahl im Browser](docs/manual/images/area-selector-thumb.webp)](docs/manual/images/area-selector.jpg)

Auf der Seite sucht man einen Ort oder zeichnet ein Rechteck oder Polygon. Der Hintergrund ist
OpenStreetMap oder das Luftbild des Bundeslandes. Die Seite zeigt die Größe mit Puffer und den
geschätzten Download. Ein Papierrahmen von A6 bis A2 zeigt, wie viel Gelände ein Blatt im gewählten Maßstab
abdeckt; der nächste Lauf schreibt übernommene Rahmen als
ausgeblendete Vorlagenkarte neben die Karte, und eine neu geschriebene Karte nennt sie ([Handbuch, Kapitel 6](docs/manual/de.md#papierrahmen)).

„Speichern“ legt das Projekt an. Darunter erzeugt „Karte erzeugen“ die Karte mit den
Optionen OCAD, PDF, Prüfausdruck, Trainingskarte, Maßstabsleiste, Quellenangabe und „nur Zwischenspeicher“, zeigt den
Fortschritt, lässt sich abbrechen und öffnet am Ende den Ordner. Ein Terminal braucht man dafür nicht. Die
Seite läuft nur auf diesem Rechner (127.0.0.1). Mehr im
[Handbuch, Kapitel 6](docs/manual/de.md#karte-im-browser-erzeugen).

## Mit dem Android-Tablet ins Gelände

`freemapper share mein-schulhof` zeigt einen QR-Code, über den ein Android-Tablet im selben Netzwerk das Projekt holt.
Nach der Arbeit mit OpenOrienteering Mapper kommen die geänderten Dateien auf demselben Weg zurück, ohne dass auf einer Seite
Arbeit verloren geht. Dafür gibt es die App [freemapper-transfer](https://github.com/HenryJobst/freemapper-transfer); ohne
sie genügt der Browser des Tablets ([Handbuch, Kapitel 14](docs/manual/de.md#auf-dem-android-tablet-weiterzeichnen)). Das gilt nur für die Weiterbearbeitung mit
OOM; die erzeugte OCAD-Datei bearbeitet man mobil stattdessen mit der OCAD App weiter.

## Gebiet in der Desktop-Anwendung wählen

```sh
freemapper gui mein-schulhof
```

[![Gebietsauswahl in der Desktop-Anwendung](docs/manual/images/desktop-app-de-thumb.webp)](docs/manual/images/desktop-app-de.jpg)

Die Desktop-Anwendung tut dasselbe wie die Seite, ohne Browser und ohne lokalen Webserver. Links ist die Karte,
rechts das Feld mit den Einstellungen.

1. **Gebiet wählen:** einen Ort suchen oder ein Rechteck oder Polygon zeichnen. Der Hintergrund ist
   OpenStreetMap oder ein Luftbild. Rechts stehen die Größe mit Puffer, die Datenkacheln und der geschätzte
   Download.
2. **Speichern:** In einem Ordner ohne Projekt fragt die Anwendung nach Kartentyp, Maßstab und Titel und legt es an.
3. **Einstellen:** Papierrahmen, Höhenlinien-Intervall, Geländeschwellen und was auf die Karte kommt. Die
   Kartenvorschau zeigt auch Einstellungen, die noch nicht gespeichert sind.
4. **Karte erzeugen:** mit denselben Optionen wie auf der Seite, mit Fortschritt, Protokoll und Abbruch. Am Ende
   stehen die Dateiliste und *Ordner öffnen*.

Die Desktop-Anwendung gehört zu den üblichen Builds; `cargo build --no-default-features` lässt sie weg. Bisher ist
sie nur unter macOS auf Apple Silicon im echten Betrieb ausprobiert
([Issue 453](https://github.com/HenryJobst/freemapper/issues/453)). Mehr im
[Handbuch, Kapitel 6](docs/manual/de.md#die-desktop-anwendung-statt-des-browsers).

## Installation

freemapper ist ein einzelnes Programm ohne Installer. Es muss nicht selbst gebaut werden:

1. Auf der [Release-Seite](https://github.com/HenryJobst/freemapper/releases/latest) das Archiv für
   das eigene System herunterladen:
   - Windows: `freemapper-…-windows-x86_64.zip`
   - macOS mit Apple-Chip (M1 und neuer): `freemapper-…-macos-arm64.tar.gz`
   - macOS mit Intel-Prozessor: `freemapper-…-macos-x86_64.tar.gz`
   - Linux: `freemapper-…-linux-x86_64.tar.gz` (ARM-Rechner: `linux-arm64`)

   Die `.gz`-Dateien und `freemapper-update.json` auf der Seite sind für `freemapper update`.
2. Das Archiv entpacken (Doppelklick). Der Ordner enthält `freemapper` bzw. `freemapper.exe`.
3. Beim ersten Start warnt das System, weil das Programm nicht signiert ist:
   - **Windows:** „Der Computer wurde durch Windows geschützt“ → *Weitere Informationen* →
     *Trotzdem ausführen*.
   - **macOS:** „kann nicht geöffnet werden, da der Entwickler nicht verifiziert werden kann“ →
     *Systemeinstellungen › Datenschutz & Sicherheit* → *Trotzdem öffnen*; oder im Terminal im
     entpackten Ordner `xattr -d com.apple.quarantine freemapper`.
   - **Linux:** keine Warnung; ggf. `chmod +x freemapper`.
4. Prüfen im Terminal (Windows: PowerShell) im entpackten Ordner: `./freemapper --version`
   (Windows: `.\freemapper.exe --version`). Unter Windows und macOS öffnet ein Doppelklick die Gebietsseite im Browser; alle anderen
   Befehle gibt man im Terminal ein (Windows: PowerShell, im Explorer in der Adresszeile `powershell` eingeben).

`freemapper update` lädt nach einer Rückfrage die neueste Version und ersetzt das Programm an
derselben Stelle. Vorher prüft es die Signatur der Version, und das alte Programm bleibt für
`freemapper update --rollback` liegen. Nach `find`, `init`, `select`, `gui`, `fetch`, `run` und `permits` sieht freemapper höchstens
einmal am Tag nach, ob es eine neuere Version gibt, und meldet sie in einer Zeile; `freemapper update --mode off`
schaltet das ab. Die Versionen bis 0.11.0 können sich noch nicht selbst aktualisieren und werden einmal von Hand ersetzt,
wie oben beschrieben. Einzelheiten stehen im [Handbuch](docs/manual/de.md#aktualisieren).

Bequemer geht es mit einem KI-Assistenten (siehe [Mit einem KI-Agenten](#mit-einem-ki-agenten-mcp)):
dort wird freemapper einmal mit seinem vollständigen Pfad angemeldet, danach erledigt der Assistent
den Rest. Ein Assistent, der Befehle ausführen kann (Claude Code, Codex), übernimmt mit
[`AGENTS.md`](AGENTS.md) auch Download und Anmeldung.

## Selbst bauen (für Entwickler)

```sh
cargo build --release --locked
./target/release/freemapper --version
```

Ein Tag `v<Version>` (passend zur Version in `Cargo.toml`) erzeugt über
`.github/workflows/release.yml` die Archive für alle Systeme und das GitHub-Release, dazu die nackten
Programmdateien als `.gz` und das mit dem Release-Schlüssel signierte Update-Manifest. Von Hand mit `dry_run`
gestartet, baut und signiert der Workflow den aktuellen Branch und legt das Ergebnis als Workflow-Artefakt ab,
ohne etwas zu veröffentlichen.

Entwicklung: `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
Git-Hooks: `lefthook install`.

Gemeinsamer Code der Suite kommt nach und nach aus
[freemapper-core](https://github.com/HenryJobst/freemapper-core). Die `Cargo.toml` bindet ihn über Git mit
einem festen Release-Tag ein, deshalb lädt der erste Build ihn von GitHub. Wer dort mitändert, legt
freemapper-core neben freemapper ab und bindet es während der Entwicklung über einen lokalen `[patch]` ein,
der vor dem Merge wieder herauskommt. Die Einzelheiten stehen in der README von freemapper-core und in
[ADR 0067](https://github.com/HenryJobst/freemapper/blob/main/docs/adr/0067-shared-crates-from-freemapper-core.md).

## Benutzung

```sh
freemapper init clara-zetkin-schule --geojson tests/fixtures/clara-zetkin-schule.geojson --kind schoolyard \
  --title "Clara-Zetkin-Schule Strausberg"
freemapper run clara-zetkin-schule
```

Statt einer GeoJSON-Datei geht auch das OSM-Objekt (`--osm way/992423119`, bei mehreren getrennten Flächen
mit `--part <n>`) oder der Name
(`--place "Clara-Zetkin-Schule Strausberg"`; genommen wird der beste Treffer mit Fläche, gesucht über
Nominatim von OpenStreetMap).

Oder das Gebiet auf der Karte wählen, [im Browser](#gebiet-im-browser-wählen) oder
[in der Desktop-Anwendung](#gebiet-in-der-desktop-anwendung-wählen).

`run` führt drei Schritte nacheinander aus, die es auch einzeln gibt:

- `freemapper fetch <ordner>` – lädt für Kartengebiet plus Puffer Luftbild, Geländemodell und nDOM des
  zuständigen Bundeslandes, die ALKIS-Gebäude und -Nutzung sowie den OSM-Auszug des Bundeslandes von Geofabrik
  (beim ersten Mal in Deutschland etwa 20 bis 500 MB, in anderen Ländern bis 1,4 GB, danach nur, wenn er mehr als 7 Tage alt ist) in den Zwischenspeicher.
  Neu geladen wird nur, was neu veröffentlicht wurde; `--offline` nutzt nur bereits geladene Daten.
  Woher die Daten je Bundesland kommen, steht unter [Regionen](#regionen).
- `freemapper derive <ordner>` – berechnet daraus Luftbild, Schummerung, Hangneigung, lokales Relief
  und das nDOM (Höhe über Grund: Hecken, Mauern, Bäume, Spielgeräte) als Vorlagen sowie Höhenlinien
  (Schulhof 1 m, Sprint 2 m; jede fünfte als Zählkurve), kleine Kuppen, Senken, Erdböschungen und
  Felswände als Kandidaten; in Brandenburg, Berlin,
  Nordrhein-Westfalen, Rheinland-Pfalz, im Saarland, in Bayern, Schweden, der Schweiz, Frankreich, den Niederlanden
  und Finnland auch die Vegetation aus Laserpunktwolken (in Flandern nur auf Wunsch).
  Auf Wunsch schätzt ein Modell bei Sprintkarten den Bewuchs aus dem Luftbild (`--photo-vegetation`, [Handbuch](docs/manual/de.md#bewuchs-aus-dem-luftbild)); die Flächen sind Kandidaten zum Prüfen.
- `freemapper export <ordner>` – schreibt die OOM-Karte mit den Gebäuden als fertigen Kartenobjekten
  (Symbol 521, mit Herkunft: ALKIS-Objekt-ID und Datenstand). Übernommen werden Gebäude bis zum Puffer
  um das Kartengebiet; unterirdische Bauteile und Bauwerke wie Schornsteine entfallen, sehr kleine
  Gebäude ebenso, Umrisse werden leicht vereinfacht. `--force` ersetzt eine vorhandene Karte und legt
  die alte als `.omap.bak` ab; `run` lässt eine vorhandene Karte ohne `--force` unverändert.

Ergebnis im Projektordner:

- `freemapper.toml` – Kartengebiet, Kartenart, Maßstab, Datum der Missweisung, verwendete Kacheln mit
  Datenstand
- `clara-zetkin-schule.omap` – georeferenzierte OOM-Karte (EPSG:25833, 1:1000, IOF-Schulsymbolsatz 2019)
- `clara-zetkin-schule-preview.webp` – ein Bild der Kartenobjekte, mit der Karte geschrieben; die
  Gebietsseite zeigt es
- `templates/orthophoto.jpg`, `hillshade.png`, `slope.png`, `relief.png`, `ndsm.png` – Vorlagen hinter
  der Karte, jeweils mit Weltdatei (`.jgw`/`.pgw`); Schummerung, Hangneigung, lokales Relief und nDOM
  lassen sich in OOM einblenden. nDOM-Farben: gelb 0,3–1 m, orange 1–2,5 m, hellgrün 2,5–8 m,
  dunkelgrün über 8 m
- `templates/candidates-<layer>.omap` – acht Vorlagenkarten (Gelände, Gewässer, Vegetation, Laser-Vegetation, Wege,
  Barrieren, Objekte, Sperrgebiete), beim Öffnen der Karte ausgeblendet, jede mit dem Umriss des
  Kartengebiets und den Kandidaten ihrer Art zum Prüfen und Übernehmen: Hydranten, Bänke, Tische, Laternen, Masten, Spielgeräte,
  Bäume, Hecken, Mauern, Zäune, Felskanten, Sportplätze (Regeln in `assets/rules/osm-candidates.toml`),
  Höhenlinien und verbotenes Gebiet (520) aus der ALKIS-Nutzung: auf der Schulhofkarte alles außer
  dem Schulgrundstück, auf der Sprintkarte Privatgelände (Wohn-, Gewerbe-, Mischnutzungs- und
  Bahnflächen)
- `templates/paper-frame.omap` – nur mit übernommenen Papierrahmen: die Rahmen als ausgeblendete
  Vorlagenkarte, eine geschlossene Linie je Blatt
- Nordlinien über dem Kartenbild, als Kartenobjekte im Kartenteil „default part“
- Randangaben unter dem Kartenbild (Kartenteil „peripheral information“): Titel (`--title`, sonst der
  Ordnername), Maßstab und Äquidistanz, Maßstabsleiste, Namensnennung der Datenquellen und der Hinweis
  auf freemapper
- `data/osm-candidates.geojson` – die OSM-Objekte des Kartengebiets, aus denen die Kandidaten entstehen
- `data/contours.geojson` – die Höhenlinien aus `derive`
- `data/landforms.geojson`, `data/vegetation.geojson` – Geländeformen und, wenn gewählt, Vegetation aus
  `derive`
- `data/alkis-land-use.geojson` – die geladene ALKIS-Nutzung der Flurstücke
- `data/alkis-buildings.geojson` – die geladenen ALKIS-Gebäude (für `--offline` und spätere Abgleiche)
- `ATTRIBUTION.txt` – Namensnennung der Datenquellen

Der Zwischenspeicher liegt im Cache-Ordner des Systems (macOS `~/Library/Caches/freemapper`, Linux
`~/.cache/freemapper`, Windows `%LOCALAPPDATA%\freemapper`) und wird von allen Projekten geteilt;
`--cache-dir` wählt einen anderen Ordner.

Kartenarten: `schoolyard` (Schulhofkarte, 1:1000), `sprint` (Sprintkarte, ISSprOM 2019, 1:4000, frei von 1:500 bis 1:8000) und `forest`
(Waldkarte, ISOM 2017-2, 1:15 000, frei von 1:5000 bis 1:25 000). Ein ungebräuchlicher Maßstab braucht `--accept-unusual-scale`. Was die Waldkarte zeichnet, steht im
[Handbuch](docs/manual/de.md#waldkarten).

Die [MTBO-Vorschau](docs/manual/de.md#mtbo-karten) ergänzt `--sport mtbo` für alle drei Kartenarten.

Die Sprintkarte enthält zusätzlich, als fertige Kartenobjekte:

- die belaufbare Fläche (990), eine Fläche im unteren Braun von 501.5 unter dem ganzen Blatt. Sie füllt
  jede Lücke, die nichts anderes zeigt.
- Parks, Grünanlagen und Grünland aus der ALKIS-Nutzung als offenes Gelände (401), Wald und Gehölz als
  Wald (405). Friedhöfe, anderes Landwirtschaftsland und OSM-Parks sind Kandidaten.
- befestigte Flächen (501.5) aus der ALKIS-Nutzung: Fahrbahnen mit Gehwegen und Parkstreifen
  (`Straßenverkehr`) sowie Plätze, Parkplätze, Marktplätze und Fußgängerzonen (`Platz`). Begleitflächen
  (Grünstreifen, Baumreihen) werden nicht gezeichnet. Nur als Kandidat kommen: ALKIS-`Weg` (in der Stadt
  Gehwege und Gassen, im Wald unbefestigte Wege), andere Plätze (z. B. Festplätze) und Straßenflurstücke,
  auf denen OSM eine unbefestigte Straße kennt (Sandstraßen). Straßenflächen unter Baumkronen am
  Luftbild prüfen.
- unbefestigte Wege aus OSM mit Angabe zur Oberfläche (`surface=dirt`, `gravel`, `compacted` …):
  Wirtschaftswege 505.2, Fußwege und Pfade 505.1, schmale (`width` unter 1,5 m) oder schwer
  erkennbare Pfade 506. Kandidaten (505.1) sind Wege ohne `surface` oder mit ungewöhnlicher Oberfläche
  sowie Durchgänge durch Gebäude, überdachte Wege und Fußgängerflächen; unbefestigte Straßen sind
  Kandidaten 505.2. Befestigte Wege (Asphalt, Pflaster, Beton …) werden wie Kieswege 501.6 bis 501.9 mit schwarzem
  Rand; wo eine Pflasterfläche liegt, entfällt der Weg. Gehwege an Straßen übernimmt freemapper nicht,
  die zeigen ALKIS-Flächen und Luftbild. Alle Linien enden am Puffer um das Kartengebiet.

Beispiel Strausberg Vorstadt:

```sh
freemapper init vorstadt --geojson tests/fixtures/strausberg-vorstadt-sprint.geojson --kind sprint \
  --title "Strausberg Vorstadt"
freemapper run vorstadt
```

## Regionen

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
[Handbuch, Kapitel 13](docs/manual/de.md#13-regionen-und-grenzgebiete). Ein Beispielprojekt je Bundesland liegt unter
[`examples/`](https://github.com/HenryJobst/freemapper/tree/main/examples/).

## Karte als PDF

```sh
freemapper export clara-zetkin-schule --pdf                    # oder: freemapper run clara-zetkin-schule --pdf
freemapper export clara-zetkin-schule --pdf-candidates         # Prüfausdruck mit allen Kandidaten
freemapper export clara-zetkin-schule --training               # Trainingskarte, OOM-Karte und PDF
```

`--pdf` schreibt `<name>.pdf`: die druckfertige Karte (A4 oder A3, CMYK) mit genau den Objekten der OOM-Karte, also
ohne Kandidaten, dazu die Randangaben mit der Namensnennung und dem Hinweis auf freemapper. Das Luftbild gehört nicht
dazu. Gezeichnet wird mit dem Symbolsatz des Projekts so, wie OOM ihn zeichnet (Strichelungen, Zeichen auf Linien,
Farbreihenfolge).

Die Maßstabsleiste fehlt standardmäßig (deutsche OL-Karten haben meist keine); `--pdf-scale-bar` zeichnet sie, die
Maßstabszahl steht immer im Titelblock. `--pdf-sources` wählt die Quellenzeilen: `auto` (Standard) kürzt eine lange
Liste, `full` kürzt nie, `credit-only` druckt nur die freemapper-Zeile; die freemapper-Zeile steht immer da.

`--pdf-candidates` schreibt `<name>-candidates.pdf`, den Prüfausdruck: Hier werden **alle Kandidaten zu
Kartenobjekten**: Möblierung, Barrieren, Wege ohne Oberflächenangabe, Höhenlinien, Sperrgebiete und ALKIS-Wege.
Punkte in Sperrgebiet-Kandidaten fehlen. Alles liegt dort, wo die Quelle es hat, auch wenn sich Symbole überdecken; der
Ausdruck ist zum Prüfen im Gelände. Mit beiden Schaltern entstehen beide Dateien nebeneinander.

`--training` schreibt die Trainingskarte `<name>-training.omap` und `<name>-training.pdf` (mit `--ocad` auch
`ocad/<name>-training.ocd`). Sie nimmt Karte und Kandidaten zusammen und räumt sie so auf, dass man sie unverändert
drucken und laufen kann: Linien werden verbunden, wo zwei Symbole sich zu nah kommen, weicht das schwächere, zu Kleines
entfällt, in olivgrünen Flächen bleiben nur Gebäude, Gewässer, Höhenlinien und Wege, die hindurchführen, und Bäume rücken
von Wegen ab. Linien einer Art, die nebeneinander laufen, etwa zwei Fahrbahnen, werden eine, und eine Linie, die zu nah
an etwas liegt, rückt bis 0,5 mm ab, bevor sie geschnitten wird. Gezeichnet und geprüft wird
weiter in der Karte und den Kandidaten ([Handbuch, Kapitel 10](docs/manual/de.md#die-trainingskarte)).

Was direkt auf die Karte kommt und was Kandidat bleibt, stellt `--content` ein: `safe` lässt es bei den Gebäuden, den ALKIS-Flächen
(Verkehr, Gewässer, Parks) und den Wegen mit bekannter Oberfläche, `balanced` (Standard) legt zusätzlich Straßen mit Bordsteinen und Treppen aus ALKIS, den Registern und der
Straßenbefahrung sowie Mauern, Zäune, Hecken, Wasser, Bäume, Wege, Gleise, Böschungen, Durchgänge, Denkmäler, Türme und oberirdische Rohrleitungen auch aus OSM sowie die Höhenlinien und die Sperrgebiete an Bahngleisen auf die Karte, `full` alles. Einzelne Gruppen stellt `--content-set` ein, etwa
`--content-set fences=candidates`; die Wahl steht in `freemapper.toml` und gilt auch im Browser und über MCP.

## Ausgangsstand für OCAD

```sh
freemapper export clara-zetkin-schule --ocad      # oder: freemapper run clara-zetkin-schule --ocad
```

schreibt zusätzlich den Ordner `ocad/`:

- `<name>.ocd`: Karte im OCAD-12-Format (sollte sich in OCAD 12 und neuer öffnen), mit Georeferenz
  (ETRS89/UTM 33), Farben, den Kartenobjekten und den Vorlagen als Hintergrundkarten.
- `<name>-candidates-<layer>.ocd`: die Kandidaten, eine OCAD-Karte je Layer, als ausgeblendete Hintergrundkarten.
- Luftbild, Schummerung, Hangneigung, lokales Relief und nDOM mit Weltdateien, direkt neben der `.ocd`.

Die Symbole in der `.ocd` sind Platzhalter: richtige Nummer, Name und Hauptfarbe, aber einfache
Grafik. In OCAD lädt man den offiziellen Satz (*Symbol › Farben und Symbole laden aus…*, ISSprOM 2019
für Sprint, IOF-Schulsatz 2019 für Schulhof, ISOM 2017-2 für Waldkarten), der die Platzhalter nach Nummer ersetzt.
- Die Nummern folgen OCADs offiziellen Sätzen, z. B. 501.001 für befestigte Fläche und 505.000/505.001
  für Wege.
- Eine vorhandene `.ocd` wird nur mit `--force` ersetzt (die alte bleibt als `.ocd.bak`); eine
  vorhandene OOM-Karte bleibt bei `--ocad` ohne `--force` unverändert.

Die Dateien sind noch nicht in OCAD geprüft. Was zu prüfen ist, steht in
[`docs/ocad/test-checklist.md`](https://github.com/HenryJobst/freemapper/blob/main/docs/ocad/test-checklist.md), z. B. ob „Ersetzen“ beim Laden des
Symbolsatzes die Randangaben-Symbole (991–994) behält und ob OCAD die neun Kandidaten-Layer
(`<name>-candidates-<layer>.ocd`) als ausgeblendete Hintergrundkarten führt und eingeblendet deckungsgleich zeigt
(sonst als Hintergrundkarte von Hand öffnen). Ordnernamen mit Umlauten werden für die
OCAD-Dateien in ASCII geschrieben („Straußberg“ → „Straussberg“).

## Mit einem KI-Agenten (MCP)

`freemapper mcp` ist ein MCP-Server auf stdin/stdout. Ein KI-Agent kann damit die Karte für jemanden
erstellen, der keine Kommandozeile benutzen möchte: Man nennt dem Agenten die Schule, er erledigt den Rest.
Für den Agenten selbst gibt es [`AGENTS.md`](AGENTS.md) (Englisch), auch im Release-Archiv: Sie beschreibt,
wie er freemapper installiert und benutzt. Es reicht, dem Agenten zu sagen: „Lies AGENTS.md von
github.com/HenryJobst/freemapper und richte freemapper ein.“

In Claude Code anmelden (mit dem Pfad, unter dem freemapper entpackt wurde):

```sh
claude mcp add freemapper -- /Pfad/zu/freemapper mcp
```

Andere MCP-Clients (allgemeine Konfiguration; `--cache-dir <ordner>` ist optional):

```json
{
  "mcpServers": {
    "freemapper": { "command": "/Pfad/zu/freemapper", "args": ["mcp"] }
  }
}
```

Ablauf, wie der Agent ihn geht:

1. `find_place` – sucht die Schule per Name und zeigt die Treffer; ein Treffer mit Fläche wird das
   Kartengebiet.
2. `create_project` – legt den Projektordner an (absoluter Pfad oder `~/…`), Kartenart und Maßstab
   wählbar.
3. `estimate_download` – sagt, wie viel geladen werden muss (beim ersten Mal vor allem der OSM-Auszug, je nach Region bis 1,4 GB).
4. `start_pipeline` – startet Laden, Berechnen und Schreiben im Hintergrund und gibt eine Job-ID zurück
   (mit `ocad: true` auch den OCAD-Ausgangsstand, mit `pdf: true` das PDF der Karte, mit `pdf_candidates: true` das PDF mit Kandidaten, mit `training: true` die Trainingskarte).
5. `project_status` – fragt den Fortschritt ab, bis der Job fertig, fehlgeschlagen oder auf der Gebietsseite abgebrochen ist.
6. `list_layers` und `preview_layer` – zeigen die Ebenen und Vorschaubilder (PNG) der Karte und der Vorlagen.

Passt kein Suchtreffer oder will man das Gebiet selbst zeichnen, öffnet `open_area_selector` die
Gebietsauswahl im Browser und gibt die Adresse zurück; nach dem Speichern geht es mit Schritt 3 weiter.

`permits_for_area` schreibt die Hinweise zu Genehmigungen im Hintergrund und gibt eine Job-ID zurück; ist der Job
fertig, liefert `project_status` den Text von `permits.md` mit. `start_pipeline` und `open_area_selector` nehmen dafür
`permits: true`.

`check_update` sagt, ob es eine neuere freemapper-Version gibt. `install_update` installiert sie, aber nur mit
`confirm: true`, nachdem die Nutzerin oder der Nutzer zugestimmt hat; danach startet der Assistent den Server neu.

Danach öffnet man die `.omap`-Datei im Projektordner mit OpenOrienteering Mapper.

## Projekt unterstützen

freemapper ist frei und bleibt es. Die Entwicklung läuft mit KI-Modellen. Dafür zahle ich laufende Abonnements bei Anthropic und ChatGPT. Das Badge „KI-Aufwand“ oben zeigt nicht diese Kosten, sondern was dieselbe Nutzung bei Abrechnung nach Token kosten würde. Wer das Projekt nutzt und etwas beitragen möchte, kann es über [GitHub Sponsors](https://github.com/sponsors/HenryJobst) tun, einmalig oder monatlich. Ohne GitHub-Konto geht es über [Ko-fi](https://ko-fi.com/freemapper). Das ist freiwillig; der Funktionsumfang hängt nicht davon ab.

## Lizenz und Namensnennung

AGPL-3.0-or-later, siehe [LICENSE](LICENSE). Die Symbolsätze von OpenOrienteering Mapper behalten ihre eigene Lizenz, GPL-3.0 (siehe `assets/symbol-sets/README.md`). Das Modell für den Bewuchs aus dem Luftbild (FLAIR des IGN, Licence Ouverte / Etalab 2.0) lädt freemapper nur auf Wunsch. Die Rust-Abhängigkeiten, darunter `tract` für das Modell, stehen mit ihren Lizenzen in [docs/sbom.cdx.json](docs/sbom.cdx.json). Erzeugte Karten enthalten die Pflichtvermerke der
Datenquellen, z. B. `© GeoBasis-DE/LGB <Jahr>, dl-de/by-2-0, Daten geändert` und
`© OpenStreetMap contributors, ODbL`. In Berlin lautet der LGB-Vermerk, wie vom LGB verlangt,
`© GeoBasis-DE/LGB <Jahr>, dl-de/by-2-0; © Geoportal Berlin, dl-de/zero-2-0, Daten geändert`; wurden
Berliner ALKIS-Daten geladen, kommt `© Geoportal Berlin / ALKIS Berlin, dl-de/zero-2-0, Daten geändert` hinzu,
für K5 und Baumkataster je eine eigene Zeile. Die Potsdamer Bäume ergänzen `Landeshauptstadt Potsdam / Bäume
der Stadtkarte, dl-de/zero-2-0` (siehe [Handbuch, Kapitel 16](docs/manual/de.md#16-namensnennung)).
In Sachsen lautet der Vermerk `Quelle: GeoSN, dl-de/by-2-0, Daten geändert`.
