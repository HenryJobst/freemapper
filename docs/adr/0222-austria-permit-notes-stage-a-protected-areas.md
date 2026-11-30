# 0222. Austria: permit notes, stage A: protected areas

Date: 2026-11-30
Status: Accepted, extends ADR 0175, ADR 0201 and ADR 0218

## Context

`freemapper permits` refused a map area in Austria with "not available for this region yet". Like Poland, Czechia and
Sweden, Austria has an open service for the first question the notes ask, which protected areas lie in the map area,
and a law of its own, so the German national sources and the German authorities do not apply. Nature conservation is a
matter of the nine states (Länder) in Austria: each has its own act and its own ordinances on its protected areas, and
there is no federal register. The Umweltbundesamt (Environment Agency Austria) collects the INSPIRE services of the
states once a year into one collection.

The service was probed by hand on 30 November 2026 without a login, over https.

## Decision

- **One adapter source, `umweltbundesamt`**, in `crates/adapters/at/src/permits.rs`: the collection "Naturschutzgebiete
  Österreich, Gesamtdatensatz 2025" as a WFS 2.0 at `https://dservices7.arcgis.com/JhrnFQUbVgiJfOG5/arcgis/services/
  SG_AT_2025_v_April/WFSServer`, `outputFormat=GEOJSON`, `srsName=EPSG:4326`. The host joins the hosts of the adapter.
  The source is code, not a declared table: the adapter has no manifest.
- **One quirk of the service.** The box of a WFS 2.0 in EPSG:4326 is read with the axes of the EPSG URN, latitude first
  (`bbox=47.28,11.38,47.31,11.42,EPSG:4326`); the same box with longitude first finds nothing and gives no error. The
  answer comes with longitude first. The service has no paging that a map area needs: a window holds a few dozen
  areas, 0.9 MB for the zones of the Hohe Tauern; the answer is read up to 50 MiB.
- **Eight layers, eight `ProtectedObjectKind`s**, because the German, Polish, Czech and Swedish labels name their own
  terms: `NationalParkAt` (`NP_AT`), `NatureReserveAt` (`NSG_AT`), `EuropeanProtectedAreaAt` (`ESG_AT`: the Natura 2000
  sites for habitats and for birds), `LandscapeProtectionAt` (`LSG_AT`), `ProtectedLandscapePartAt` (`GLT_AT`),
  `NatureParkAt` (`NAP_AT`), `BiosphereReserveAt` (`BP_AT_2025__exkl._St_-_Untere_Mur_`) and `OtherProtectedAreaAt`
  (`S_AT`: quiet areas, plant protection areas, special protection areas and the like). The layers of the IUCN
  categories repeat these, Ramsar and UNESCO sites overlap them, and the UNESCO layer says it is incomplete; they are
  left out.
- **Zones are kept.** A zone of a national park, a nature reserve or a biosphere park is a feature of its own in the
  layer of its kind, and some parks (Kalkalpen, Gesäuse) have only zones there. The name is "park, zone" (Hohe
  Tauern, Kernzone). The shares that the notes sum may count a part twice where a park and its zones are both in the
  layer.
- **What is stored.** The shape, the name, the zone and the category, not the law, the district or the ids.
- **Hint `permits-hint-protected-areas-at`**, in all 21 languages (English and German by hand, the 19 others drafted by
  machine and unreviewed, as agreed in ADR 0175). The engine picks the Austrian hints by the country `at` of the
  source. The hint says what holds for all nine states and names no section of a state act, because none was read: the
  state acts and the ordinances differ, the ordinance on an area states what is allowed there, it can ban or restrict
  events, leaving the marked paths and motor vehicles or make them depend on a permit of the nature conservation
  authority, and the authority is the district administrative authority (Bezirksverwaltungsbehörde) or the state
  government (Landesregierung), as the state has it. It is a hint, not legal advice, like those of the other countries.
- **Fixtures.** `crates/adapters/at/tests/fixtures/permits/` are synthetic: the attributes of the service with invented
  squares in place of shapes.

## Not built, and why

- **Administrative units.** The BEV publishes the administrative boundaries as a GeoPackage of 296 MB or a shapefile
  archive of 152 MB for the whole country; its WFS is switched off and its WMS answers a point with the INSPIRE ids only
  (`AT.0002.I.4.PB.701`), without the names. The notes would download 152 MB once for a list of districts and
  municipalities; that is for a later stage, with the Statistik Austria register of municipalities as the alternative.
- **Monuments.** The Bundesdenkmalamt publishes no open geometry; only Vienna and single states do.
- **Forest owners, roads, water protection areas.** The access to the forest is a federal matter (Forstgesetz) and the
  roads are state and municipal matters; they are for later stages. The source says in its `gaps` that water
  protection areas, protected forests and monuments are not in the collection.

## Licence

The item of the service (ArcGIS Online, owner Umweltbundesamt) says "CC-BY 4.0", that the Umweltbundesamt compiles
the data the states publish, and asks for "Zusammenstellung durch Umweltbundesamt basierend auf INSPIRE-Services der
Länder: © Land Burgenland, Land Kärnten, Land Niederösterreich, Land Oberösterreich, Land Salzburg, Land Steiermark,
Land Tirol, Land Vorarlberg, Stadt Wien", and does not vouch for correctness, currency or completeness. The credit is
"© Umweltbundesamt, Zusammenstellung der INSPIRE-Dienste der Länder (CC BY 4.0)".
