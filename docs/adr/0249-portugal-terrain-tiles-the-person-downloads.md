# 0249. Portugal: terrain tiles the person downloads

Date: 2026-12-07
Status: Accepted

## Context

Portugal was deferred in ADR 0245 because it has no open terrain model service. The DGT serves its orthophoto and
land cover openly under CC BY 4.0, but the LiDAR 2024 terrain model (MDT-2m, 1 km tiles in PT-TM06) can be
downloaded only after a browser login (Keycloak) at its data centre. The tile catalogue (STAC) needs no login and
listens on port 8081. The probes and licence terms are in the [source reference](../regions/portugal-reference.md).

## Decision

- One code adapter `portugal` for the mainland, maps in ETRS89 / UTM 29N. The Azores and Madeira are outside.
- Terrain from the MDT-2m tiles, which the person downloads into `<cache>/portugal/mdt-2m/`. When a tile is missing,
  the fetch stops (`AdapterError::TilesToDownload`), lists every tile with its link and the folder, and writes
  `terrain-tiles.md` into the project. The link is the tile's download: the open item of the tile in the data
  centre (`/dgt-be/v1/collections/MDT-2m/items/<id>`) names it, one request per missing tile; it works in a browser
  with a session and otherwise leads to the login. When the item cannot be read, the link is the item itself.
  The web catalogue has no page per tile that a link could name (404). freemapper does not fill in the login form for the person: that breaks when
  the form changes, and the terms of use do not cover it. freemapper never asks for, stores or sends the credentials.
  The DGT was asked on 2026-12-07 about access for programs; this decision is revisited when it answers.
- The 25 m contours of the open altimetry service were rejected: too coarse for any map kind.
- `UrlPolicy::with_port` allows one declared host on one other port, here the STAC host on 8081. Every other port
  stays refused.
- The orthophoto WMS refuses EPSG:25829, so freemapper asks it in EPSG:3763 in blocks and warps them into UTM 29.
  The terrain tiles are warped the same way. PT-TM06 is a Transverse Mercator on GRS80, both sides ETRS89.
- Land use from COS 2025, mapped class by class to the land-use classes of the engine (table in the reference).
  Roads, car parks, facilities, beaches and rock are left out: at 1 ha they are too coarse for map objects.
- Buildings and paths from the Geofabrik extract `europe/portugal`; the DGT has no open building service.

## Consequences

- A first map in Portugal needs a second run after the person downloaded the tiles. The orthophoto is stored before
  the fetch stops.
- No surface model, point clouds, permit notes or examples; `permits` refuses a map in Portugal.
- An area near the Spanish border touches both outlines and is refused.
