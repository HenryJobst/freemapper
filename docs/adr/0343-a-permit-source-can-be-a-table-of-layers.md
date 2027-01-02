# ADR 0343: A permit source can be a table of layers

Date: 2027-01-02

Status: Accepted

## Context

Most permit sources ask a service for a box, cut every feature down to a few properties and turn it into a
finding. Each adapter wrote this loop again, with its own request builder (GitLab issue 51).

## Decision

* `freemapper_sources::layer_source` holds `LayerSource`, a permit source read from a table of layers:
  key, requests, properties to keep and the function that says what a feature means.
* It holds the two request builders for a box in WGS 84: `arcgis_query_url` and `wfs_geojson_url`.
* Denmark, Finland, the Netherlands and the protected areas of Norway use it. A source with requests of
  another form (a projected box, GML, one request per cell) stays a `PermitSource` of its own.
* Other countries move over when their source changes anyway.

## Consequences

`permits.json` and the requests stay the same. The Danish requests now write the WFS parameter names in the
same case as the other countries; WFS reads them without regard to case. Hints and the manifest format
are not part of the table.
