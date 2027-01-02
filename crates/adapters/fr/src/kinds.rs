// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A French national park (parc national), its core zone (ADR 0241).
pub const NATIONAL_PARK_FR: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 510,
    name: "national-park-fr",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A French national nature reserve (réserve naturelle nationale).
pub const NATIONAL_NATURE_RESERVE_FR: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 520,
        name: "national-nature-reserve-fr",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A French regional nature reserve (réserve naturelle régionale).
pub const REGIONAL_NATURE_RESERVE_FR: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 530,
        name: "regional-nature-reserve-fr",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A French Natura 2000 site for habitats (site d'importance communautaire, zone spéciale de
/// conservation).
pub const NATURA2000_HABITATS_FR: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 540,
        name: "natura2000-habitats-fr",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A French Natura 2000 site for birds (zone de protection spéciale).
pub const NATURA2000_BIRDS_FR: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 550,
    name: "natura2000-birds-fr",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A ZNIEFF of type I (zone naturelle d'intérêt écologique, faunistique et floristique): an
/// inventory, not a protection, so the notes give no authority for it.
pub const ZNIEFF1_FR: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 560,
    name: "znieff1-fr",
    nature_authority: false,
    public_forest: false,
    gmina_form: false,
});

/// A ZNIEFF of type II, an inventory like type I.
pub const ZNIEFF2_FR: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 570,
    name: "znieff2-fr",
    nature_authority: false,
    public_forest: false,
    gmina_form: false,
});

/// An order for the protection of a biotope (arrêté de protection de biotope).
pub const BIOTOPE_ORDER_FR: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 580,
    name: "biotope-order-fr",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A French regional nature park (parc naturel régional).
pub const REGIONAL_NATURE_PARK_FR: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 590,
        name: "regional-nature-park-fr",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// Land of the Conservatoire du littoral.
pub const COASTAL_CONSERVATORY_FR: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 600,
        name: "coastal-conservatory-fr",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A biological reserve (réserve biologique) of the forest of the State or of a commune.
pub const BIOLOGICAL_RESERVE_FR: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 610,
        name: "biological-reserve-fr",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A forest of the State (forêt domaniale), under the forest regime and managed by the ONF.
pub const STATE_FOREST_FR: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 620,
    name: "state-forest-fr",
    nature_authority: false,
    public_forest: true,
    gmina_form: false,
});

/// Another public forest (forêt communale, départementale, of an établissement public),
/// under the forest regime and managed by the ONF.
pub const PUBLIC_FOREST_FR: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 630,
    name: "public-forest-fr",
    nature_authority: false,
    public_forest: true,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[
    NATIONAL_PARK_FR,
    NATIONAL_NATURE_RESERVE_FR,
    REGIONAL_NATURE_RESERVE_FR,
    NATURA2000_HABITATS_FR,
    NATURA2000_BIRDS_FR,
    ZNIEFF1_FR,
    ZNIEFF2_FR,
    BIOTOPE_ORDER_FR,
    REGIONAL_NATURE_PARK_FR,
    COASTAL_CONSERVATORY_FR,
    BIOLOGICAL_RESERVE_FR,
    STATE_FOREST_FR,
    PUBLIC_FOREST_FR,
];
