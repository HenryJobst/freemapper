# 0257. MTBO access by direction, lane and condition

Date: 2026-12-19
Status: Accepted, extends ADR 0252

[Issue #554](https://github.com/HenryJobst/freemapper/issues/554) lists what ADR 0252 left open for the
MTBO preview. ADR 0252 sent every way with a restriction by direction, lane or condition to the survey
candidates. Most of those ways can be ridden, in one direction or outside a condition, and the riding
classes 815–822 describe the surface, not the access.

## Decision

- Read the restrictions per direction of the OSM way. `oneway:bicycle`, `oneway:vehicle`, `oneway` and
  `junction=roundabout` close the direction against the way; `-1` closes the direction along it.
  The most specific one-way key decides, so `oneway:bicycle=no` lifts a general one-way restriction.
  `access`, `vehicle`, `bicycle` and `mtb` with `:forward` or `:backward` close one direction; the
  hierarchy `bicycle`, `vehicle`, `access` holds per direction.
- Read lane lists (`bicycle:lanes:forward=no|yes`): a direction stays open when at least one lane is open.
- A conditional restriction (`…:conditional=no @ (wet)`) does not close the way. It stays on the object in its tag.
- A way with at least one open direction is drawn with its riding class. A one-way way gets the note
  `mtbo-access=one direction only, along the OSM way` (or `against`) in `freemapper:osm`. The note names the
  direction of the OSM way, because a repair can join or reverse the drawn line; `freemapper:source_id` names the way.
- Survey symbol 996 stays for ways with no open direction, values that cannot be read (`oneway=reversible`,
  an unknown lane value), a conditional value without `@`, and every restriction that ADR 0252 did not release.
  Barrier nodes still send the way to the survey.
- Minimum widths and areas of the ISMTBOM 2022 Revision 4 symbol pages apply to every area symbol that has
  the same number in the ISOM and ISSprOM sets: 213, 214, 401 to 406, 501, 520 to 522 and 709 (ADR 0252
  had 401, 402, 403 and 521). Symbols with only an inside width (301, 307), a rectangle (308) or a line count (407) stay out.

## Consequences

A one-way path no longer needs a survey decision, but the map shows no arrow: the direction is a note in the
object. A conditional closure is visible only in the tags. The full ISMTBOM symbol set (blocked by the
CC BY-ND 4.0 licence of the PDF and the open Mapper ticket), the sport in the shared contract (a change in
freemapper-core) and an example with real data remain open in #554.
