# 0242. France: permit notes, stage B: monuments, sites and administrative units

Date: 2026-12-06
Status: Accepted, extends ADR 0241

## Context

Stage A (ADR 0241) gave the protected areas and the public forests. Two questions are left: which monuments and sites
lie in the map area, and in which region, department and commune the area lies. The monument register of the Ministry
of Culture (Mérimée, on POP) has no live service that answers a box: the search API answers 404, the Opendatasoft
interface was moved to a single-page application, and the bulk CSV (100 MB) can be filtered by commune but not by
position. The only open source with positions is the layer of the servitudes of public utility of the Géoportail de
l'Urbanisme (GPU) on the same WFS as stage A.

## Decision

- **Source `gpu-servitudes`** (`crates/adapters/fr/src/gpu.rs`): the polygons of `wfs_sup:assiette_sup_s` for three
  servitudes, each a layer: `ac1` (protected historic monuments and their `abords`, usually a buffer of 500 m), `ac2`
  (classified and inscribed sites) and `ac4` (remarkable heritage sites, also the older ZPPAUP and AVAP). The unfiltered
  layer holds the polygons of every servitude (energy, water and others), so each request filters by `suptype`. A box
  and a filter cannot be combined as parameters, so both go in one `CQL_FILTER` (`suptype='ac1' AND
  BBOX(the_geom,lon,lat,lon,lat,'EPSG:4326')`, percent-encoded, longitude first).
- **Findings are `Monument`s** counted by kind in the existing section, not a new kind of protected object: the kind
  is "Abords de monument historique", "Monument historique", "Site classé", "Site inscrit" or "Site patrimonial
  remarquable", with the name of the monument or site in brackets. A classified site and an inscribed one are told
  apart by the file name of the act (`AC2_SC…`, `AC2_SI…`); a file without that pattern gives "Site classé ou
  inscrit". The notes therefore show which monument a perimeter belongs to.
- **The gaps are said every time.** The source has `gaps`: the servitudes are those the authorities uploaded, so they
  are not complete and can be out of date; Mérimée has no service with positions; archaeological sites are not in
  it. The hint `permits-hint-monuments-fr` comes with every map area in France, with or without a finding, as the
  Austrian one does (ADR 0230), so that nobody reads "no monuments". It names the zone of the abords and the agreement
  of the Architecte des Bâtiments de France for works there (Code du patrimoine, art. L. 632-2; the older L. 621-32 was
  replaced), the classified and inscribed sites (Code de l'environnement, art. L. 341-1 ff.) and the remarkable heritage
  sites (Code du patrimoine, book VI), and the departmental unit of architecture and heritage (UDAP) as the place to ask.
- **Source `admin-express`** (`crates/adapters/fr/src/boundaries.rs`): the communes from `ADMINEXPRESS-COG.LATEST:commune`
  by box (exact: one hit in Fontainebleau and in Annecy), the department and region from the codes each commune
  carries. The layers of the departments and regions answer a box with the neighbours of a big polygon (Ain, Savoie and
  Haute-Savoie for a 2 km box in Annecy) and weigh hundreds of kilobytes each, so one request asks for their names
  without shapes (`CQL_FILTER=code_insee IN (…)`, `PROPERTYNAME=nom_officiel,code_insee`) and their findings take the
  shape of their communes: the share of the map area a department holds is the share of its communes. The codes are
  restricted to letters and digits before they reach the filter. Names carry their level ("Région: Île-de-France",
  "Département: Seine-et-Marne", "Commune: Fontainebleau"), the code is the INSEE code, which the notes print as "INSEE
  77186".
- **Hint `permits-hint-communes-fr`** with the communes of the map area (those that are more than an edge): the mayor
  decides on the public space and the municipal roads, and a sports event on public roads needs a declaration or an
  authorisation of the prefecture (Code du sport, cited without an article). Both hints are in all 21 languages
  (English, German and French by hand, the others drafted by machine and unreviewed, as agreed in ADR 0175).

## Not built, and why

- **Mérimée.** The tabular API of data.gouv (`tabular-api.data.gouv.fr`) can filter the bulk CSV by commune, but it is a
  third host, has no position filter and carries long free text; it would name monuments without telling whether they
  lie in the map area.
- **The municipal arrondissements** of Paris, Lyon and Marseille: the commune is one unit.
- **A licence text for the servitudes.** The service names none and the data.gouv listing of regional extracts says "not
  specified", so the credit names the Géoportail de l'Urbanisme, the ministry and IGN, and no licence. To be checked with
  the publisher.

## Licence

ADMIN EXPRESS is under the Licence Ouverte 2.0: "Source : IGN, ADMIN EXPRESS (Licence Ouverte 2.0), via la Géoplateforme
de l'IGN". The credit of the servitudes is "Source : Géoportail de l'Urbanisme (servitudes d'utilité publique),
ministère chargé de l'urbanisme et IGN, via la Géoplateforme de l'IGN".
