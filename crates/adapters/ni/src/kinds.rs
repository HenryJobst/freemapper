// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// An Area of Special Scientific Interest in Northern Ireland (ADR 0248).
pub const AREA_OF_SPECIAL_SCIENTIFIC_INTEREST: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 640,
        name: "area-of-special-scientific-interest",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Special Area of Conservation of the United Kingdom, a Natura 2000 site for habitats.
pub const SPECIAL_AREA_OF_CONSERVATION: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 650,
        name: "special-area-of-conservation",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Special Protection Area of the United Kingdom, a Natura 2000 site for birds.
pub const SPECIAL_PROTECTION_AREA: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 660,
        name: "special-protection-area",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A wetland of international importance under the Ramsar Convention.
pub const RAMSAR_SITE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 670,
    name: "ramsar-site",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A national nature reserve or a nature reserve in Northern Ireland.
pub const NATURE_RESERVE_NI: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 680,
    name: "nature-reserve-ni",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[
    AREA_OF_SPECIAL_SCIENTIFIC_INTEREST,
    SPECIAL_AREA_OF_CONSERVATION,
    SPECIAL_PROTECTION_AREA,
    RAMSAR_SITE,
    NATURE_RESERVE_NI,
];
