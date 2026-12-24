# ADR 0284: Belgium, maps across the border of two regions

Status: Accepted, extends ADR 0280, 2026-12-24.

## Context

ADR 0280 refused a map area that lies in more than one region of Belgium, because every region has services,
projections and terms of its own. Many places lie at a border: Brussels and its Flemish ring, Leuven and Wavre, Ghent
and its Walloon neighbours. A person who draws such an area got an error and had to cut it.

## Decision

- An area in several regions is read from each region it touches. Each region is asked for the whole area; a service
  holds nothing outside its region, so nothing is cut by hand.
- The terrain model of the regions is put together cell by cell: the first region that holds a height fills the cell
  (`crates/adapters/be/src/across.rs`). Wallonia still needs the files a person downloads; they must cover the Walloon
  part of the area, and the check of the missing share counts only the cells inside Wallonia.
- The orthophoto takes each pixel from the image of the region it lies in. The region is looked up on a grid of 5 m cells,
  so the seam can lie up to 2.5 m beside the border; the three services shoot at different dates, so a seam stays visible.
- There is no surface model, so no nDSM: only Flanders has one, and an nDSM that stops at the border would mislead. The
  run says so in the warning "surface model unavailable".
- The buildings stay as before: OpenStreetMap across regions. The credit names each region the map touches. The point
  clouds of Flanders cover the Flemish part.
- The estimate names the downloads of each region by its share of the area.

- Checked live on 2026-12-24: a service answers HTTP 404 for a piece wholly outside its region (the DHMV II also holds
  Brussels). Such a piece stays empty; a service that holds none of the pieces is an error.

## Consequences

An area across a border becomes a map, with a terrain model and orthophoto of mixed origin and no nDSM. The user must
accept different heights models (1 m in Flanders and Brussels, 0.5 m in Wallonia, all read onto 1 m) and visible seams.
A region that fails stops the run, as it does for a map in one region.
