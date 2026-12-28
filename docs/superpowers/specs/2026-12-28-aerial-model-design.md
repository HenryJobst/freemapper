# Entwurf: Bewuchs aus dem Luftbild mit einem Modell (#674)

Stand 2026-12-28, noch nicht freigegeben. Messungen: Kommentare an #673.

## Ziel

Wo weder Kataster noch OpenStreetMap noch Höhendaten den Bewuchs zeigen, kann man ihn je Karte aus dem Luftbild schätzen lassen. Ohne Schalter ändert sich nichts, auch keine Downloads.

Nicht das Ziel: die Grundkarte füllen, Höhendaten ersetzen, ein eigenes Modell trainieren.

## Wege

1. Farb- und Texturregeln (#673): kein Download, aber schlechter bei offenem Land und Weinberg und auf kahlen Bäumen in Brisighella. Verworfen.
2. Fertiges Modell `FLAIR-INC_rgb_15cl_resnet34-unet` des IGN (Etalab 2.0), in Rust mit `tract` gerechnet. **Gewählt.**
3. Python oder ein Dienst im Netz: widerspricht „ein Programm ohne Abhängigkeiten“ bzw. schickt Luftbilder weg. Verworfen.

## Bedienung

- Eine Einstellung je Projekt: `photo_vegetation = "off" | "candidates" | "training"` in `freemapper.toml`, Standard `off`.
- `--photo-vegetation` bei `init`, `derive`, `run`; MCP-Parameter `photo_vegetation`. („aerial“ heißt im Fenster schon das Luftbild der Ortsauswahl.)
- `candidates`: eigener, ausgeblendeter Layer `candidates-photo.omap`.
- `training`: zusätzlich in die Trainingskarte. Ein eigener Schritt, weil man sie ungeprüft druckt.
- Zunächst nur Sprintkarten.
- Gebietsseite und Fenster: dieselbe Einstellung als Auswahl mit drei Werten (Aus, Kandidaten-Layer, auch Trainingskarte), deutsch und englisch, gleich mit der ersten Version.
  - Daneben steht, dass beim ersten Mal 98 MB geladen werden und dass die Flächen geschätzt sind.
  - Bei Schulhof- und Waldkarten ist die Auswahl gesperrt.
  - Ein vorhandenes Projekt zeigt seinen gespeicherten Wert.

## Klassen

| Modell | Symbol |
|---|---|
| Nadel-, Laubwald, Gebüsch | 405 |
| Wiese, Acker, gepflügt | 401 |
| Weinberg | 414 |

Befestigtes, Gebäude, Wasser werden nicht übernommen. Eine Fläche zählt ab einer Sicherheit von 0,6.

## Nur Lücken füllen

- Kataster, OpenStreetMap, Punktwolken und Gebäude haben Vorrang, das Modell füllt nur, was sonst belaufbare Fläche wäre.
- Wo `data/tree-cover.tif` (aus dem nDOM) Bäume zeigt, entsteht kein offenes Land. Wald aus dem Modell bleibt auch dort: freemapper zeichnet aus dem nDOM selbst keinen Wald.
- Innerhalb von `landuse=residential` wird nichts übernommen (Privatgärten).
- Flächen unter 100 m² fallen weg.
- Die Objekte tragen `freemapper:source=photo-model`.

## Modell und Abhängigkeit

- Die ONNX-Datei (98 MB) liegt als Release-Asset im freemapper-Repository, SHA-256 fest im Programm, Namensnennung des IGN in `ATTRIBUTION.txt`. Geladen beim ersten Einschalten in den Cache, mit Größenangabe.
- `tract-onnx` 0.23 (cargo-deny: keine Funde). Braucht Rust 1.91, die zugesagte Mindestversion steigt von 1.89. Baut auf allen fünf Release-Zielen. Das Testprogramm ist 18 MB groß, freemapper wächst also von 66 MB auf höchstens rund 84 MB.
- Rechnen: Kacheln 512 × 512 bei 0,2 m, 0,43 s je Kachel auf Apple M1 (rund 75 s je km²), etwa 460 MB Arbeitsspeicher.

## Fehlerfälle

Kein Luftbild, Modell nicht ladbar oder Prüfsumme falsch: eine `warning:`, die Karte entsteht ohne den Layer.

## Dokumentation

Gehört in denselben PR wie der Einbau.

- Handbuch `docs/manual/de.md` und `en.md`: was die Einstellung tut, wann sie sich lohnt und wann nicht (Höhendaten, kahle Bäume, Weinberge im Frühjahr, Oliven), Download, Arbeitsspeicher, Prüfen im Gelände. Screenshots der Gebietsseite neu.
- `AGENTS.md`: Schalter, MCP-Parameter, Download-Größe. Ein Assistent fragt die Person, bevor er die Einstellung einschaltet.
- `README.md` und `README.en.md`: ein Satz zur Funktion.
- ADR, Changelog (DE und EN), Glossar (Begriffe zuerst dort).
- SBOM und Lizenznachweis: `tract`, Modell des IGN (Etalab 2.0).
- Website (freemapper-site): erst mit dem Release, das die Funktion enthält.

## Offen, beim Bauen zu klären

- Schwellen (0,6, 100 m²) an Brisighella nach Augenschein nachstellen.
- Luftbilder gröber als 0,2 m werden hochgerechnet, Wirkung nicht gemessen.
