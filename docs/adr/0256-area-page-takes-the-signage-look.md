# 0256. The area page takes the signage look of the suite

Date: 2026-12-17
Status: Accepted

## Context
freemapper-print gave its editor a new look, and core ADR 0055 offers it to the other suite pages as an opt-in
stylesheet, `suite/suite-signage.css`, active under `body.frame.signage`. It brings an orange accent. On the area
page the map shows orange and yellow as map colours. The user decided that freemapper takes the look with the
orange, so that the suite looks alike *(user)*.

## Decision
- The area page loads the file and sets the class, without overriding any token. freemapper-core moves to v0.46.0.
- Orange stays in the panel and its controls. Shapes drawn on the map keep their own colours.
- Small links use the blue of `--sev-hint`, because orange text on the light ground is hard to read.
- The page keeps its layout of map and side panel. It gets no menu bar or status bar.
- Checkbox and radio rows keep the normal weight; the layer sets every label bold, which fits field names only.

## Consequences
- The area page matches the editors of the suite in surfaces, controls and accent, not in their frame.
- A later change of the layer reaches the page with the next core tag.
