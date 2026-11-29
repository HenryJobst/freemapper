# 0212. Passages are cut out of the buildings they lie in

Date: 2026-11-29
Status: Accepted, extends ADR 0076 and ADR 0078

## Context

A passage through a building (a gateway, an arcade) is a 522 canopy: from the cadastre (`Durchfahrt`, `Arkade`) or from
OSM (`tunnel=building_passage`, `covered=*`). In the symbol sets the canopy has a fill of Black 20 % and an outline,
the building (521) a fill of Black 50 % and an outline. The fill of the canopy lies under the fill of the building by
colour priority (the test `canopy_fill_lies_under_the_building_fill` pins that, on both map kinds), so a passage that
lies in its building shows as a thin black outline in the grey of the building and not as a light grey way. In the old
town of Bern, 75 canopies, 62 of them from OSM passages and arcades, were such lines.

## Decision

- `passages::open_buildings` cuts the passages (522 with the tags of a passage, `passages::is_passage`, which the olive
  step of the training map used already) out of the buildings (521) of the map. A building a passage crosses becomes one
  object a piece; one that has a passage in its middle gets a hole. Pieces below 0.25 mm² (the norm's minimum area) go. A
  building no passage cuts, or one a passage only touches, stays as it is, and the order of the objects is kept. The pieces
  keep the tags of the building and get `freemapper:generalized` = `cut: passage through building`.
- It runs in `Built::place` right after `route`: only then it is known which passages are on the map. A passage that is a
  candidate cuts nothing. The candidates are not touched.
- A roof on posts or a carport (`Überdachung`, `Carport`) is no passage and cuts nothing; the engine cuts such a canopy
  against the buildings itself (`canopy_objects`).
- The symbol sets and the colour priorities stay as the norm has them.

## Consequences

- The passages show as light grey ways with their outline through the building block, as an arcade is walked, and the
  building grey no longer covers them. On the trial map of the old town of Bern 21 pieces of buildings came out of the
  cuts; the buildings of 45 objects stay.
- The change reaches every country, wherever passages from OSM or a cadastre lie in buildings. Three recorded goldens
  changed on purpose (G4: the map, the training map, the check print and the OCAD file of Brandenburg, Hesse and
  Saxony-Anhalt): in their golden areas 1, 1 and 6 buildings are cut at a passage. Berlin and the other layers stay as they
  were.
- The files of earlier runs are not changed; a new `export --force` writes the cut buildings.
