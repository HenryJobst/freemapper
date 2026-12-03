# 0232. British local authorities in the permit notes

Date: 2026-12-04
Status: Accepted

## Context

The Great Britain preview (ADR 0231) can make maps from LiDAR and OpenStreetMap. An organiser
also needs the names of the local authorities covering the area. A map can cross an authority
boundary, so a lookup at its centre would lose part of the area.

## Decision

Use the ONS [May 2026 Local Authority Districts][ons] FeatureServer layer. ONS marks this
edition authoritative. It has full-resolution boundaries clipped at the mean high-water mark
(BFC). The ArcGIS query selects the districts intersecting the map's bounding box. The permit
engine then intersects their polygons with the exact map outline and computes their shares in
the project's UTM zone. The ONS code and published name identify the district. Add the Welsh
name when it differs from the English name. The ONS digital boundary [licence and attribution][licence] apply.

Store the GeoJSON in the project's permit cache to support offline use. The nightly check
requests the layer metadata, which also lets it report a service error inside an HTTP 200
answer. The hint names the councils and suggests whom to ask about events on council-managed
land. For other land it points to the owner or manager. The data describe administrative
areas. Registers of protected areas and monuments remain separate work.

Source: [ONS boundary layer][ons] and [ONS digital boundary licensing][licence].

[ons]: https://www.arcgis.com/home/item.html?id=3030fda24bc34e3080d326db2942feaf
[licence]: https://www.ons.gov.uk/methodology/geography/licences
