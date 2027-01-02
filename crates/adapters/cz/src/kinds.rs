// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Czech national park (národní park, NP; ADR 0201).
pub const NATIONAL_PARK_CZ: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 150,
    name: "national-park-cz",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Czech protected landscape area (chráněná krajinná oblast, CHKO).
pub const PROTECTED_LANDSCAPE_AREA_CZ: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 160,
        name: "protected-landscape-area-cz",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Czech national nature reserve (národní přírodní rezervace, NPR).
pub const NATIONAL_NATURE_RESERVE: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 170,
        name: "national-nature-reserve",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Czech national natural monument (národní přírodní památka, NPP).
pub const NATIONAL_NATURE_MONUMENT: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 180,
        name: "national-nature-monument",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Czech nature reserve (přírodní rezervace, PR).
pub const NATURE_RESERVE_CZ: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 190,
    name: "nature-reserve-cz",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Czech natural monument (přírodní památka, PP).
pub const NATURE_MONUMENT_CZ: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 200,
    name: "nature-monument-cz",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// The protective zone (ochranné pásmo) of a Czech reserve or natural monument.
pub const PROTECTIVE_ZONE_CZ: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 210,
    name: "protective-zone-cz",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A zone of nature protection of a Czech national park or protected landscape area
/// (zóna ochrany přírody); its name carries the zone.
pub const NATURE_ZONE_CZ: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 220,
    name: "nature-zone-cz",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Czech Natura 2000 site for habitats (evropsky významná lokalita, EVL).
pub const NATURA2000_HABITATS_CZ: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 230,
        name: "natura2000-habitats-cz",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Czech Natura 2000 site for birds (ptačí oblast, PO).
pub const NATURA2000_BIRDS_CZ: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 240,
    name: "natura2000-birds-cz",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Czech memorial tree (památný strom), a single tree or a group.
pub const MEMORIAL_TREE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 250,
    name: "memorial-tree",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[
    NATIONAL_PARK_CZ,
    PROTECTED_LANDSCAPE_AREA_CZ,
    NATIONAL_NATURE_RESERVE,
    NATIONAL_NATURE_MONUMENT,
    NATURE_RESERVE_CZ,
    NATURE_MONUMENT_CZ,
    PROTECTIVE_ZONE_CZ,
    NATURE_ZONE_CZ,
    NATURA2000_HABITATS_CZ,
    NATURA2000_BIRDS_CZ,
    MEMORIAL_TREE,
];
