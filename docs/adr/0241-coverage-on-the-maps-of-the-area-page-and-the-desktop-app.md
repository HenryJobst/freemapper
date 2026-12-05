# 0241. Coverage on the maps of the area page and the desktop app

Date: 2026-12-05
Status: Accepted

## Context

A person learned only after drawing an area that it lies outside what freemapper supports. The user wants the maps of
both interfaces to show which ground is covered.

## Decision

- `freemapper::coverage` makes the outlines once per process from the boundaries of the registry: the union of all
  regions and, apart, each region that lacks something (no terrain model, no official cadastre, OpenStreetMap only).
  Boundaries are simplified to 300 m; parts and holes under 20 km² are left out, which removes the slivers between
  separately simplified borders. Adapters of the person's folder are part of the registry and so show too.
- All rings follow the even-odd rule. The maps darken the ground outside and mark the limited regions; neither colours
  the supported ground, so the base map stays as readable as before.
- The outlines are shown below zoom 12 only and can be switched off (the layer control of the page, a checkbox in the
  window).
- The area page gets them from `api/coverage` and draws them with Leaflet, with a tooltip on a limited region. The
  window's canvas fills rectangles only, so it fills them in rows of 2 pixels and writes the name of a limited region
  where the region is wide enough.
- The outlines are for display. Whether an area is covered is still decided on the exact boundaries.

## Consequences

Close to a border the drawn line can be off by some hundred metres; the exact check answers there. A very small
region (under 20 km²) of a person's adapter would not be drawn.
