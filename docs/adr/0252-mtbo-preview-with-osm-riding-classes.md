# 0252. MTBO preview with OSM riding classes

Date: 2026-12-13
Status: Accepted

[Issue #220](https://github.com/HenryJobst/freemapper/issues/220) asks for mountain bike orienteering starter maps.
OSM records riding difficulty, surface, width and access. Riding speed and off-track permissions require a field survey.

## Decision

- Add `sport = "mtbo"` alongside the existing map kinds. Foot orienteering is the default.
  Each sport and kind can override its initial scale via `FREEMAPPER_DEFAULT_SCALE_<SPORT>_<KIND>`.
  The kind still sets its allowed scales, terrain processing and base symbols.
- Overlay the ISMTBOM 2022 Revision 4 route symbols on the selected map kind. The [IOF PDF](https://www.orienteeringaustria.at/wp-content/uploads/2025/04/ISMTBOM-2022-Revision-4-January-2025.pdf)
  uses CC BY-ND 4.0. The [Mapper ticket](https://github.com/OpenOrienteering/mapper/issues/1107) for a new set is open.
  Implement 815–822 from the IOF dimensions in AGPL-licensed XML.
- Classify width from OSM `width` with the revision's 1.8 m threshold, falling back to highway
  class. Use the least favourable supported indication from `mtb:scale`, `tracktype`, `surface`
  and `smoothness`. A supported paved road can use 502. Missing evidence, access restrictions, one-way information
  and paths from other registers use the survey symbol 996 in the paths candidates. Off-track access requires a survey.
- For basic access, use the most specific of `bicycle`, `vehicle` and `access`. Restrictions by direction, lane or
  condition require a survey decision. An explicit `oneway:bicycle=no` can override a general one-way restriction.
  Keep the original tags on the candidate. [OSM access hierarchy](https://wiki.openstreetmap.org/wiki/Key:access#Transport_mode_restrictions) ·
  [OSM conditional restrictions](https://wiki.openstreetmap.org/wiki/Conditional_restrictions)
- While reading the OSM extract, use the way's node IDs to identify gates, cycle barriers and
  other barrier nodes that require survey. Mark the way as 996 and keep the relevant node tags
  with its ID for review. [OSM barrier nodes](https://wiki.openstreetmap.org/wiki/Key:barrier#How_to_map_barrier_nodes)
- Exclude symbol 996 from training maps. Isolated dashed ways use the symbol minima. Close
  parallel ways keep their separate geometry and can trigger a warning for the 0.5 mm gap at
  the base scale. Building passages narrower than 1 mm at the base scale trigger a warning.
  Check the length of the dashed sections of 817–822 after the final junction repair. Warn about
  short sections left on the map so the mapper can review the junction and the riding class.
  Apply minimum areas and widths to symbols 401, 402, 403 and 521.

## Consequences

The preview supports survey and editing. Full ISMTBOM symbols, topology, directional and conditional access,
and checks of all graphical minimum widths require further work. The shared contract still needs to carry
the sport alongside the map kind.
The bundled example uses synthetic geometry.
