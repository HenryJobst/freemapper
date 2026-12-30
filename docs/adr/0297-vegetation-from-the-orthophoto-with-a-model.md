# 0297. Vegetation from the orthophoto with a model

Date: 2026-12-28

## Status

Accepted

## Context

Where neither the cadastre nor OpenStreetMap nor height data show the vegetation, a sprint map keeps walkable area,
above all in countries without cadastre land use (#672 to #674). The orthophoto shows the vegetation. Rules on colour
and texture (#673) need no download but did worse on open land, vineyards and the bare trees of Brisighella.

## Decision

- A setting per project, `photo_vegetation = off | candidates | training`, default `off`, for sprint maps only.
  Without it nothing changes, downloads included.
- The model is the IGN's `FLAIR-INC_rgb_15cl_resnet34-unet` (Licence Ouverte / Etalab 2.0), converted to ONNX
  (`scripts/photo-model.py`) and run with `tract` inside the program, on tiles of 512 pixels at 0.2 m. A pixel counts
  from a summed class probability of 0.6. Cells of 2 m take what most of their pixels show.
- The file (98 MB) is an asset of the release `models`; its SHA-256 is compiled in. It is downloaded into the cache
  the first time the setting is on. `ATTRIBUTION.txt` of a project with such areas names the IGN.
- Conifer, broadleaved wood and brush become 405, herbaceous, agricultural and ploughed land 401, vineyard 414.
  Buildings, sealed ground and water are not taken.
- The areas only fill gaps: areas of the map and of the candidate layers, residential land from OSM and, for open
  land, trees of the height model take precedence. Patches under 100 m² are left out.
- They are a candidate layer of their own, `templates/candidates-photo.omap`; `training` also puts them on the
  training map, as a step of its own because that map is printed unchecked. Never on the base map.
- A missing orthophoto, model or residential land gives a warning, and the map is made without the layer.

## Alternatives

- Colour and texture rules (#673): no download, weaker results.
- Python or a web service: the program would no longer be one file without dependencies, or orthophotos would leave
  the computer.
- Training a model of our own: no labelled data.

## Consequences

- The dependency `tract-onnx` (pinned at 0.23.11, ADR 0012) raises the minimum Rust version from 1.89 to 1.91.
- The release binary for macOS arm64 is about 91.8 MB (measured locally). The design promised at most about 84 MB
  (from 66 MB); that is not met.
- The model takes about 75 s per km² on an Apple M1, about 20 minutes at the largest area (4 km × 4 km), and every
  derive runs it again.
- Without residential land from OSM in the map area the run warns that the areas need checking for private ground.
- In a trial on Brisighella (spring photo, release build) the run took 92 s with a peak of about 1.4 GB. 61 areas of
  wood and 71 of open land; wooded slopes and fields fit. Vineyards and olive groves came out as open land, not one
  area was 414. Private gardens were painted where OSM has no residential land.
- The model does not see heights, underestimates bare trees and was trained on French imagery. Photos coarser than
  0.2 m are scaled up, the effect is not measured.
- The thresholds 0.6 and 100 m² are first choices.

## Addendum 2026-12-30

From the review of 2026-12-30 (GitLab-Issue 28): the training map takes its sheet from the base map, which has no area
of the model, so with `photo_vegetation = training` the map and its PDF showed the areas without the credit of the
IGN. Etalab 2.0 asks for the credit where the data are shown. The sheet of a training map that starts from such areas
is built again with the line before the freemapper credit, and its PDF and the PDFs of its views carry it too. The
line follows the language of the map margin: "Bewuchs aus dem Luftbild geschätzt mit einem Modell des IGN (FLAIR,
Etalab 2.0)" on a German map, the English text of `ATTRIBUTION.txt` on an English one. With `--pdf-sources
credit-only` the PDF leaves it out like every other source line, and the person names the sources.
