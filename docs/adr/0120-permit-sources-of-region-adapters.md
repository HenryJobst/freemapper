# 0120. Permit sources of region adapters

Date: 2026-11-13
Status: Accepted

Design: [`2026-11-13-permit-notes-berlin-design.md`](../superpowers/specs/2026-11-13-permit-notes-berlin-design.md).
Builds on [0117](0117-permit-notes-from-national-sources.md) (permit notes), [0114](0114-the-extra-layers-and-raster-templates-of-an-adapter.md)
(what an adapter fetches with code of its own) and [0106](0106-requests-go-to-public-addresses-and-declared-hosts.md)
(host rules).

## Context

For a map area in Berlin, step 1 of the permit notes could only say "Land Berlin" and that the Bezirk is not
determined. For a sprint map that is the gap that matters: the Bezirksamt is in charge of streets, parks and
monuments, and much of the land belongs to the Land. The Geoportal Berlin publishes all of it openly under
dl-de/zero-2-0, in five GeoServer WFS on `gdi.berlin.de`, a host Berlin's manifest already names. A live check on
2026-11-13 (24 requests) found the attributes and the axis rules: GeoJSON as `application/json`, a box in WGS 84
latitude first with the CRS at its end, coordinates back as longitude, latitude; blanks are a single space.

The engine must not name a region (ADR 0082, 0114). Berlin is a code adapter, so the hook is code too.

## Decision

- **A hook on the region adapter.** `RegionAdapter::permit_sources()` returns the services of a region that give
  findings for the permit notes; it is empty by default. Each `PermitSource` has a key, a publisher name and a
  short description in German and English, the credit and an optional note of the publisher, both verbatim, the
  keys of its layers, and the sections of the notes it fills. It fetches raw GeoJSON features, one list per layer,
  and turns stored features into typed findings.
- **Typed findings, the same for every region.** `District`, `GreenSpace` (name, district, dedication),
  `Playground`, `OwnerShare` (owner, or none for a public owner the source does not name), `Monument` (kind, link) and `ProtectedObject` (Naturdenkmal, geschützter
  Landschaftsbestandteil or an area with special rules; name, citation), each with its geometry in WGS 84.
  The engine knows these kinds, not Berlin's attribute names.
- **Asked only on request and only on the adapter's ground.** `permits::fetch` asks the sources of an adapter
  when permit notes are asked for and the map polygon intersects the adapter's boundary (no margin), each through
  `adapters::asking`, so the adapter's own hosts hold and the policy of the national sources does not.
- **Stored like the national sources.** The features go to `data/permits/<adapter id>/<source>-<layer>.geojson`,
  their state into `sources.json` under `regional`. Offline, the stored layers are parsed again by the adapter.
  The layout keeps version 1: an older record without `regional` reads as before.
- **One source per service, one line per publisher.** A service that fails is "not reachable" in the table, and
  the sections it fills drop; the other services and the national sources stay. The table gives the services of
  one publisher one line, with the licence verbatim; the publisher's note follows the table.
- **Assembly on the map polygon.** Shares are area(map ∩ finding) / area(map) as in step 1. Points count as on the
  map when they lie inside the polygon. Green spaces are summed by name, district and dedication; playgrounds are
  counted. Owners get one line each: the sum of their parcels on the map. Monuments are counted per kind, with at
  most 20 links; rarer kinds keep theirs first, the rest are counted. Equal protected points are one entry with a
  count.
- **Hints that use the district.** When a source read the districts, the city-state hint of step 1 and the
  Ordnungsamt hint of the Gemeinde give way to one hint for each district that is more than an edge of the map
  (0.5 % or more; Ordnungsamt and Straßen- und Grünflächenamt of the Bezirksamt), plus the lower monument
  authority and the lower nature conservation authority for the districts that hold a monument, or a
  Naturdenkmal or geschützter Landschaftsbestandteil, of the map. The same edge rule holds there: an object names
  the districts holding it that are more than an edge, and only an object that lies in edge districts alone names
  those. The owner hint names the share of each public owner and keeps the honest text for the rest. Without the
  districts the hints of step 1 come back; Hamburg keeps them.
- **Berlin brings five services.** `alkis_bezirke`, `gruenanlagen` (with the playgrounds), `liegenschaftsplan`,
  `denkmale` and `schutzgebiete` (layers `a_nd`, `e_fnd`, `g_glb`, `f_fspr`). The NSG, LSG, FFH, SPA and Naturpark
  layers of Berlin are left out: the BfN has them for every state, and each kind comes from one source. The parts of
  a park carry the park's name ("Viktoriapark, Rosengarten" counts as "Viktoriapark"). Links to monuments are kept
  only into the Denkmaldatenbank Berlin; they are text, never fetched. Of the owners in the Liegenschaftsplan only
  "Land Berlin" and "Bundesrepublik Deutschland" are named; a parcel of any other owner counts under one line
  "other public owners" without its name, so the notes cannot carry a private name the data might hold.
- **`permits.json` stays schema 1.** The regional part is a new optional field `regional`; notes without it are
  written and read as before.

## Consequences

- Another state with open district, park or monument data can bring its sources the same way without a change to
  the engine; a manifest cannot declare them yet (no `[[info_layer]]`).
- The texts of the district hints follow Berlin's office structure: a Bezirksamt with an Ordnungsamt, a Straßen-
  und Grünflächenamt and lower monument and nature conservation authorities. Hamburg's Bezirksämter are organised
  differently and Hamburg has one central Denkmalschutzamt, so a future city state may need hint texts of its
  own, even when its sources fit the finding kinds.
- The Bezirk hints depend on one service. When `alkis_bezirke` is down, the notes fall back to the city-state hint.
- The liegenschaftsplan names only public owners, and Berlin's adapter names only the two of its list; the notes
  never show a parcel number or a person.
- `freemapper.toml`, `ATTRIBUTION.txt`, the map, the PDFs and the golden files do not change.

## Addendum 2026-12-30: a section with several sources, and findings across the border

The decision above says that the sections of a failed service drop. It was written when each section had one
source. Since then several sources can fill one section: in France the INPN and the ONF both fill the protected
objects. With the old rule a réserve naturelle the INPN gave was lost when the ONF service timed out, and its hint
with it; the only trace was "not reachable" in the table of sources. That is a false all-clear, and the rule for
the notes is "rather too much than too little".

- **A section is there when one of its sources was read.** It keeps what that source found, and the hints read
  it. Below its heading it names each source of the section that was not read and says that the section may lack
  entries (`permits-section-incomplete`).
- **A section none of whose sources was read keeps its heading** and says in place of its entries that the data
  were not read (`permits-section-not-read`, the sentence of the national sections). In `permits.json` the section
  is still absent (`null`); `sources` of the regional part names each source with its sections and its state, so a
  reader of the JSON sees the same gap.
- **Every source left out online is a `warning:` line.** A source whose answer does not fit its layers is a fault
  of the adapter, not of the service; it is left out like a failed one and now says so like one.
- **`permits.md` and `permits.json` are written together** (`write_files_inside`): both are written beside their
  places and then take them, the text first. A text that cannot take its place (on Windows a file open in another
  program) leaves the notes of the run before. Two renames are not one step: if the second fails, the new text
  lies beside the old JSON.
- **The Amt of a Gemeinde is the one whose Regionalschlüssel starts the key of the Gemeinde.** The hint on the
  Ordnungsamt took the largest Gemeinde and, apart from it, the largest Verwaltungsgemeinschaft that is no
  amtsfreie Gemeinde. On a map mostly in Strausberg and partly in Rehfelde it named "Amt Märkische Schweiz" for
  Strausberg. `permits.json` now carries the `ars` of each administrative unit. Notes stored without it name the
  Amt only when the map holds one Gemeinde.
- **Findings of another country bring no German hint.** A map in Germany that reaches over the border asks the
  permit sources of the neighbouring region too. Their findings stay in their sections, but the hints of such a map
  name German authorities, which are not in charge across the border: a Dutch rijksmonument no longer brings the
  lower monument authority of the Kreis. A source that names no country (Poland) counts as one of its region's
  country on a map in Germany. The hints of the neighbouring country are not written for such a map; the manual
  says to ask its authorities.

The boundaries of all adapters are in EPSG:25833 by contract, and `on_ground` only asks whether the map polygon
touches one. It measures no distance and no share (those are computed in the CRS of the project), so the zone far
from 15° E does no harm there.
