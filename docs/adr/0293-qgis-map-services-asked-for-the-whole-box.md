# 0293. QGIS map services asked for the whole map box

Date: 2026-12-27

## Status

Accepted

## Context

The Landesbetrieb Forst Brandenburg replaced its GeoServer with a geoportal on QGIS Server. The old WFS addresses
answer 404 since 2026-12-16 (issue #546). The new forest structure service still has a WFS, but the services of the
forest functions have none: they are WMS only, spread over several addresses. So the Reviere, the forest functions and
the Naturdenkmale were missing in the permit notes of Brandenburg.

QGIS Server answers one `GetFeatureInfo` with `FILTER_GEOM` and `WITH_GEOMETRY=true` with every feature of a box and
its geometry. Asking at points, as in Saxony (ADR 0139), would only estimate shares and would miss single trees.

## Decision

A `[[permits.wfs]]` source with `feature_info = true` is asked this way: one request per layer, `type_name` is the WMS
layer and `output_format` the `INFO_FORMAT`. The pixel of the request is about 5 m, because QGIS leaves out a layer
whose scale limits the request does not meet and says nothing about it. An answer with 1000 features is refused, as it
may be cut.

A Revier names its Forstamt only in the link of its contact. The reading `unit` has two keys for that:
`office_after` (the office is what follows this text, up to the next `<`) and `unit_after` (the number before the
name of the Revier goes).

## Consequences

The findings keep their real geometry. The service says nothing when a layer is renamed or its scale limits change:
the answer is then empty, as for ground without a finding.
