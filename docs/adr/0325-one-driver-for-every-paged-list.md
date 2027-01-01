# ADR 0325: One driver for every paged list

Date: 2026-12-31

Status: Accepted

## Context

About twenty loops read a list page by page, each in its own words (GitLab issue 45). The review of
2026-12-30 found that they had drifted apart: only some compared with the number the service names,
only some noticed a service that ignores the start or a `next` link that leads back. The ArcGIS
reader of the German permit notes stopped after 20 pages and returned a part of the list as the
whole, and it counted the next start as full pages even when the server had sent less, which skips
objects.

## Decision

`freemapper_sources::pages` has two drivers. `fetch_pages` asks by start number, which is the number
of objects sent so far. `follow_links` follows `next` links. Both end with an error where part of a
list would pass for all of it: a page sent twice, a link that leads back, more pages than the cap,
fewer objects than the service names.

What a service does on purpose stays with its caller, as a choice of the next address or of `more`:

- PDOK sends short pages with more to follow, so the BAG buildings and the Dutch monument points
  end at the first empty page. The points still end at their page limit without an error.
- GUGiK may name a page read before as the next one. That ends the Polish cadastre read.
- An empty ArcGIS page ends the Czech permit layers even when it says more follow.
- A list without the doubles (French cadastre) is checked again against the number named.

The GeoJSON answers of the adapters are read by `geojson_page::read_document`. The newest-item
search of `dates` keeps its own loop: it looks for one item and is content with part of the list.

## Consequences

A fix to paging is made once. A service that sends a page twice now stops a run at the second
request where some loops asked until their cap. The wording of some errors changed.
