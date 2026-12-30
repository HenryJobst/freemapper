# ADR 0306: Scree of OpenStreetMap is stony ground on the map

Date: 2026-12-30

Status: Accepted, extends ADR 0100

## Context

No rule read `natural=scree`. On the Thuringian forest example near Jena-Wöllnitz the pale limestone scree
slopes, the most visible feature of the orthophoto, were white forest, although OpenStreetMap holds them
(15 areas in the map, whose edges follow the orthophoto). The state's land use has no such class there.
swissTLM3D scree is already a map object, symbol 210 (ADR 0220).

## Decision

- `natural=scree` is an area of 210 (stony ground) on sprint and forest maps.
- 210 belongs to the group `slopes`. So the default profile puts scree of OpenStreetMap on the map, `safe`
  keeps it a candidate, and `slopes` moves it either way.
- `natural=shingle` and `natural=bare_rock` are not changed.

## Consequences

- Forest maps in scree country show the slopes. How fast the ground is (210, 211 or 212) is for the mapper to
  check.
- The group `slopes` now also moves the scree of swissTLM3D.

Source: issue raised by a reader of the Jena example, 2026-12-30.
