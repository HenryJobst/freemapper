# ADR 0286: Belgium, point clouds only on request, credit of Brussels

Status: Accepted, extends ADR 0283 and ADR 0280, 2026-12-24. Source: metadata record 242ddabc-3cbc-44f0-9623-bee874b29549
of `metadata.vlaanderen.be`, the catalogue `geobru-geonetwork.irisnet.be`, read on 2026-12-24.

## Context

ADR 0283 left the licence of the Flemish point clouds open: the portal says they are open, the metadata do not. A closer
reading settles the direction. The metadata of the DHMV II point clouds say that use and reuse are allowed under the
DHMV II licence, for tasks of the public good, service needs or a legal duty to inform, and that the licence applies
after a registration at the BvK portal. The text of that licence was not readable. The portal hands the files out
without a login.

The orthophotos of UrbIS are CC BY 4.0 (the catalogue entries of 2019 and 2021); the credit of ADR 0280 named only the
producer and spoke of CC0, which holds for the vector data and the terrain model.

## Decision

- The point clouds of Flanders are off by default. `FREEMAPPER_BE_LIDAR=1` (or `true`, `yes`) turns them on; the person
  then answers for the licence. Without it the adapter offers no point cloud backend, so neither the estimate nor the
  fetch asks for tiles.
- The manual, the reference and the changelog name the licence and the credit the metadata ask for.
- The credit of Brussels names the licence of the orthophotos: `Source : UrbIS (Paradigm, Région de Bruxelles-Capitale),
  orthophotos CC BY 4.0`.
- Wallonia: the conditions of the services (`LicServicesSPW`) do not forbid reading through a programme; the ban on
  passing data on through a web service is in the data conditions (`DataSPW-CGU`) and does not hold for a static file,
  which the permit notes are. They ask for the source `Sources des données : Service public de Wallonie`. No change.

## Consequences

Flemish maps lose the laser vegetation layer unless the person turns it on. An answer of Digitaal Vlaanderen that allows
the use would end the switch; the backend stays as it is.
