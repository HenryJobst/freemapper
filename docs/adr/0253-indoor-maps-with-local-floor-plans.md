# 0253. Indoor maps with local floor plans

Date: 2026-12-13
Status: Proposed

## Context

[Milestone W23](https://github.com/HenryJobst/freemapper/milestone/23) adds the `indoor` map kind
for ISInOM 2027, revision 6.7. The [IOF Mapper symbol set](https://orienteering.sport/iof/mapping/)
uses CC BY 4.0 and local coordinates at 1:700. Indoor courses need separate sections for the floors
of a building on the same sheet. The source data is a floor plan supplied by the mapper.

## Decision

- Use a local metric coordinate system, independent of the building's geographic location. Write
  `Local` in the `.omap` and omit `crs` from the sidecar for `indoor`. The contract checks these two
  together. Existing geographic projects keep their EPSG numbers. The indoor pipeline uses local
  files and skips regions, downloads, terrain, contours and north lines. This follows the IOF file's
  coordinate model. The norm allows free orientation and specifies no indoor contour interval.
- Use 1:700 as the base, default and usual scale. W23 accepts whole denominators from 300 to 1500.
  Enlarge map and course symbols by `max(1, 700 / denominator)`. The suite's factor limit of 4 is
  above the largest factor in this range. ISInOM §3.1 gives 1:700 and the scaling rule and uses
  1:1500 as an example. The supported range belongs to freemapper.
- Limit the sheet to DIN A3, following the recommendation in §3.5. Use one scale for the sheet and
  a separate section per floor. Keep all segments of the same floor together and show a semi-floor
  with its main floor. Use identifiers that match the building's signs. The floor designator 1782,
  separator 1784 or 1785 and optional building designator 1783 provide the sheet markings.
- Start with an empty, editable Mapper project. Import per-floor vector data from GeoJSON or DXF
  in the next stage. Standard GeoJSON uses WGS 84. A local-metre input with GeoJSON structure
  needs an explicit convention and must be distinguishable from geographic data. DXF needs known
  units and a floor assignment. IFC follows if a suitable reader or conversion can be verified.
  Treat OSM indoor data as a later source. PDF, images and DWG can serve as tracing references,
  with the exact reference import handled separately. [RFC 7946, §4](https://www.rfc-editor.org/rfc/rfc7946.html#section-4)
- Draw walls, door openings and other fixtures when the source gives enough evidence. Keep
  uncertain restrictions, sparse or dense movable obstacles, and geometry that needs a field check
  in candidate layers. A physically non-runnable area can use 1222. Restrictions and temporary
  closures use the applicable symbols for their own conditions. Checks report defects for review.
- Use the IOF symbol file with source credit and CC BY 4.0. Identify changes in generated material
  and keep any freemapper additions separate. Course setting and the Purple Pen symbol vocabulary
  belong to freemapper-courseplan. The `gym` equipment workflow and the schoolyard scale range are
  separate from this milestone.

## Consequences

Resolve the shared contract in [#537](https://github.com/HenryJobst/freemapper/issues/537), release
Core and update the app pins before [#532](https://github.com/HenryJobst/freemapper/issues/532).
[The symbol set ticket](https://github.com/HenryJobst/freemapper/issues/531) can progress in parallel.
[Import](https://github.com/HenryJobst/freemapper/issues/533),
[IFC](https://github.com/HenryJobst/freemapper/issues/534),
[checks](https://github.com/HenryJobst/freemapper/issues/535) and
[output and documentation](https://github.com/HenryJobst/freemapper/issues/536) follow the project format.
