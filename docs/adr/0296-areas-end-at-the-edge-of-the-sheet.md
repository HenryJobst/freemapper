# 0296. Areas end at the edge of the sheet

Date: 2026-12-28

## Status

Accepted, extends ADR 0069

## Context

Land use, paving and the water of the cadastre are cut at the map area plus buffer. Buildings, canopies and the areas
of OSM (lakes above all) were taken whole as soon as they touched it. In OpenOrienteering Mapper they reached beyond
the brown ground of a sprint map: in 28 of the 34 sprint examples, by 48 mm on paper for the Orangery of Sanssouci and by
291 mm for the harbour of Copenhagen. The PDF hid it, because it clips the page to the map content.

## Decision

- As the last step before the documents are made, every area object of the map, the candidates and the training map is
  cut at the rectangle of the map content on paper, the same one the PDF clips to and the walkable area fills.
- Areas are area symbols and combined symbols with an area among their parts (521, 522, 301). Lines and points stay.
- A piece keeps the tags of its object, so several objects may carry one `freemapper:source_id`.

## Alternatives

- Cut at the map area plus buffer, as the land use is. That rectangle stands askew on the sheet, by the grivation, so
  buildings would lose parts the PDF showed until now.
- Cut in each builder. Every new source would have to remember it, and the rules that compare buildings with walls,
  canopies and passages would see the cut edge as a wall.

## Consequences

- The map in OOM and OCAD shows what the PDF shows.
- A building cut at the edge has its outline there too, as the symbol draws it around the whole area.
- An existing map keeps its overhanging objects until it is written again with `--force`.
