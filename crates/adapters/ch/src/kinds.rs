// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// The Swiss National Park (ADR 0221).
pub const NATIONAL_PARK_CH: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 350,
    name: "national-park-ch",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Swiss park of national importance other than the National Park: a regional nature park
/// or a nature discovery park.
pub const NATURE_PARK_CH: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 360,
    name: "nature-park-ch",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// An object of a federal inventory of nature conservation in Switzerland (BLN, floodplains,
/// fens, bogs, mire landscapes, amphibian spawning sites, dry meadows and pastures).
pub const FEDERAL_INVENTORY_CH: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 370,
        name: "federal-inventory-ch",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A federal game reserve (Jagdbanngebiet) or a water and migratory bird reserve of
/// Switzerland.
pub const GAME_RESERVE_CH: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 380,
    name: "game-reserve-ch",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A forest reserve (Waldreservat) of a canton, as the federal office collects them.
pub const FOREST_RESERVE_CH: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 390,
    name: "forest-reserve-ch",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Swiss site of the Emerald network of the Bern Convention.
pub const EMERALD_SITE_CH: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 400,
    name: "emerald-site-ch",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A wildlife quiet zone (Wildruhezone) of a canton.
pub const WILDLIFE_QUIET_ZONE_CH: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 410,
        name: "wildlife-quiet-zone-ch",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[
    NATIONAL_PARK_CH,
    NATURE_PARK_CH,
    FEDERAL_INVENTORY_CH,
    GAME_RESERVE_CH,
    FOREST_RESERVE_CH,
    EMERALD_SITE_CH,
    WILDLIFE_QUIET_ZONE_CH,
];
