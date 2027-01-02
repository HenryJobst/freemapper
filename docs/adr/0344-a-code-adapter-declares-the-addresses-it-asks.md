# ADR 0344: A code adapter declares the addresses it asks

Date: 2027-01-02

Status: Accepted, extends ADR 0186

## Context

The service check read the manifests of the German states and of Great Britain and Northern Ireland. The
adapters written in code were not asked, so a moved service there showed only when a person ran into it
(GitLab issue 52).

## Decision

* `RegionAdapter::endpoints` returns the addresses of an adapter, each with a name, an `https` address and
  what the service is (WMS, WCS, WFS, an ArcGIS layer, an API or a folder). The kind says how to ask.
* The service check reads the manifests and then the registry: the endpoints of every adapter and the OSM
  extracts of every adapter.
* A keyed service that refuses the request without a key counts as answering.
* Denmark, Finland, the Netherlands and Norway declare their addresses first. The other code adapters follow
  one by one.

## Consequences

The nightly check asks about 340 addresses. `sources list` and the corrections of addresses still read
manifests only.
