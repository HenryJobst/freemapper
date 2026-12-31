# ADR 0323: Estonia, permit notes from EELIS, the heritage register and the administrative units

Status: Accepted, 2026-12-31. Extends [ADR 0304](0304-estonia-one-adapter-with-the-data-of-the-land-and-spatial-development-board.md);
the model is [ADR 0279](0279-finland-permit-notes-from-syke-and-museovirasto.md).

## Context

`freemapper permits` refused an area in Estonia. The public GeoServer `gsavalik.envir.ee/geoserver/wfs`, which the
adapter already uses for ETAK, also serves without a key:

- the Estonian Nature Information System EELIS (`eelis:kr_loodusala`, `kr_linnuala`, `kr_kaitseala`, `kr_hoiuala`,
  `kr_yksikobjektid`, `kr_kohalik_objekt`); the layers state CC BY 4.0,
- the objects of the register of cultural monuments (`muinsuskaitse:kpo_malestised`: immovable monuments as points and
  polygons and the heritage conservation areas); the metadata of the geoportal name the open data licence of the Board,
  which follows CC BY 4.0,
- the municipalities with their county (`ehak:omavalitsuste_piirid`).

## Decision

- Three permit sources for `Country::Ee`: `eelis-kaitsealad` (layers `natura` and `reserves`, kinds `Natura2000Ee` and
  `ProtectedAreaEe`), `muinsus-malestised` (the kind of a monument is its `tyyp_nimi`, its link the register page of
  `vk_registrinumber`) and `ehak-omavalitsused` (county as region, municipality).
- A box is asked latitude first with `srsName=EPSG:4326`; one request reads one layer, at most 10 000 features.
- Hints in 21 languages: protected areas (looduskaitseseadus, Keskkonnaamet), monuments (muinsuskaitseseadus,
  Muinsuskaitseamet, protection zones usually 50 m), forest (RMK and private owners, igaüheõigus) and the
  municipalities of the map.
- The adapter's revision rises to 3; no new host.

## Consequences

- `permits` works in Estonia.
- Not in the data: the protection zones of monuments (the layer `kpo_kaitsevoondid` is not read), valuable buildings of
  plans, the habitats of protected species and the owners of forest.
