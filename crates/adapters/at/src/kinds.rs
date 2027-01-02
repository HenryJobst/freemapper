// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// An Austrian national park (Nationalpark), or a zone of it (ADR 0224). Nature conservation
/// is a matter of the states, so each park has an act of its state.
pub const NATIONAL_PARK_AT: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 420,
    name: "national-park-at",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// An Austrian nature reserve (Naturschutzgebiet), or a zone of it.
pub const NATURE_RESERVE_AT: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 430,
    name: "nature-reserve-at",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// An Austrian European protected area (Europaschutzgebiet): a Natura 2000 site for habitats
/// or for birds.
pub const EUROPEAN_PROTECTED_AREA_AT: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 440,
        name: "european-protected-area-at",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// An Austrian landscape protection area (Landschaftsschutzgebiet).
pub const LANDSCAPE_PROTECTION_AT: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 450,
        name: "landscape-protection-at",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// An Austrian protected landscape part (geschützter Landschaftsteil).
pub const PROTECTED_LANDSCAPE_PART_AT: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 460,
        name: "protected-landscape-part-at",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// An Austrian nature park (Naturpark).
pub const NATURE_PARK_AT: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 470,
    name: "nature-park-at",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// An Austrian biosphere park (Biosphärenpark), or a zone of it.
pub const BIOSPHERE_RESERVE_AT: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 480,
        name: "biosphere-reserve-at",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// Another Austrian protected area of a state: a quiet area (Ruhegebiet), a plant protection
/// area, a special protection area and the like.
pub const OTHER_PROTECTED_AREA_AT: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 490,
        name: "other-protected-area-at",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[
    NATIONAL_PARK_AT,
    NATURE_RESERVE_AT,
    EUROPEAN_PROTECTED_AREA_AT,
    LANDSCAPE_PROTECTION_AT,
    PROTECTED_LANDSCAPE_PART_AT,
    NATURE_PARK_AT,
    BIOSPHERE_RESERVE_AT,
    OTHER_PROTECTED_AREA_AT,
];
