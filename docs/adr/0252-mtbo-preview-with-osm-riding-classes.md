# 0252. MTBO preview with OSM riding classes

Date: 2026-12-13
Status: Accepted

[Issue #220](https://github.com/HenryJobst/freemapper/issues/220) asks for mountain bike orienteering starter maps.
OSM records riding difficulty, surface, width and access. Riding speed and off-track permissions require a field survey.

## Decision

- Add `mtbo` at exactly 1:7500, 1:10000 and 1:15000, with 1:15000 as the default. Use the
  150% enlargement of [ISMTBOM 2022 Revision 4](https://www.orienteeringaustria.at/wp-content/uploads/2025/04/ISMTBOM-2022-Revision-4-January-2025.pdf)
  at the two larger scales. The current suite contract selects the forest datasets for MTBO.
- Use the forest terrain pipeline and its automatic contour intervals. Reuse the GPL-licensed ISOM background.
  Implement 815–822 from the IOF dimensions in AGPL-licensed XML and adjust the paved-road casing and blue north lines.
  The IOF PDF uses CC BY-ND 4.0. The [Mapper ticket](https://github.com/OpenOrienteering/mapper/issues/1107) for an updated MTBO set is open.
- Classify width from OSM `width` with the revision's 1.8 m threshold, falling back to highway
  class. Use the least favourable supported indication from `mtb:scale`, `tracktype`, `surface`
  and `smoothness`. A supported paved road can use 502. Missing evidence, access restrictions, one-way information
  and paths from other registers use the survey symbol 996 in the paths candidates. Off-track access requires a survey.
- Exclude symbol 996 from training maps. Isolated dashed ways use the symbol minima. Close
  parallel ways keep their separate geometry and can trigger a warning for the 0.5 mm gap at
  the base scale. Building passages narrower than 1 mm at the base scale trigger a warning.
  Apply minimum areas and widths to symbols 401, 402, 403 and 521.

## Consequences

The preview supports survey and editing. Full ISMTBOM symbols, topology, directional and conditional access,
and checks of all graphical minimum widths require further work. The core suite needs its own MTBO kind.
The bundled example uses synthetic geometry.
