// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Swedish national park (nationalpark; 7 kap. 2 § miljöbalken, ADR 0218).
pub const NATIONAL_PARK_SE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 260,
    name: "national-park-se",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Swedish nature reserve (naturreservat), also an old naturvårdsområde, which the Code
/// counts as a nature reserve.
pub const NATURE_RESERVE_SE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 270,
    name: "nature-reserve-se",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Swedish cultural reserve (kulturreservat).
pub const CULTURE_RESERVE_SE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 280,
    name: "culture-reserve-se",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Swedish nature monument (naturminne).
pub const NATURE_MONUMENT_SE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 290,
    name: "nature-monument-se",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Swedish biotope protection area (biotopskyddsområde).
pub const BIOTOPE_PROTECTION_SE: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 300,
        name: "biotope-protection-se",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Swedish animal and plant protection area (djur- och växtskyddsområde).
pub const ANIMAL_PLANT_PROTECTION_SE: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 310,
        name: "animal-plant-protection-se",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Swedish landscape image protection area (landskapsbildsskyddsområde), the older form.
pub const LANDSCAPE_IMAGE_PROTECTION_SE: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 320,
        name: "landscape-image-protection-se",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Swedish water protection area (vattenskyddsområde).
pub const WATER_PROTECTION_AREA_SE: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 330,
        name: "water-protection-area-se",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Swedish temporary ban (interimistiskt förbud) before an area is protected.
pub const INTERIM_BAN_SE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 340,
    name: "interim-ban-se",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[
    NATIONAL_PARK_SE,
    NATURE_RESERVE_SE,
    CULTURE_RESERVE_SE,
    NATURE_MONUMENT_SE,
    BIOTOPE_PROTECTION_SE,
    ANIMAL_PLANT_PROTECTION_SE,
    LANDSCAPE_IMAGE_PROTECTION_SE,
    WATER_PROTECTION_AREA_SE,
    INTERIM_BAN_SE,
];
