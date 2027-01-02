// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Polish national park (park narodowy), without its buffer zone (ADR 0175).
pub const NATIONAL_PARK: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 40,
    name: "national-park",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// The buffer zone (otulina) of a Polish national or landscape park.
pub const PARK_BUFFER_ZONE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 50,
    name: "park-buffer-zone",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Polish landscape park (park krajobrazowy).
pub const LANDSCAPE_PARK: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 60,
    name: "landscape-park",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Polish nature reserve (rezerwat przyrody).
pub const NATURE_RESERVE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 70,
    name: "nature-reserve",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Polish protected landscape area (obszar chronionego krajobrazu).
pub const PROTECTED_LANDSCAPE_AREA: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 80,
        name: "protected-landscape-area",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// A Natura 2000 site for habitats (special area of conservation, `PLH` or `PLC`).
pub const NATURA2000_HABITATS: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 90,
    name: "natura2000-habitats",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Natura 2000 site for birds (special protection area, `PLB`).
pub const NATURA2000_BIRDS: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 100,
    name: "natura2000-birds",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Polish ecological site (użytek ekologiczny).
pub const ECOLOGICAL_SITE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 110,
    name: "ecological-site",
    nature_authority: true,
    public_forest: false,
    gmina_form: true,
});

/// A Polish nature and landscape complex (zespół przyrodniczo-krajobrazowy).
pub const LANDSCAPE_COMPLEX: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 120,
    name: "landscape-complex",
    nature_authority: true,
    public_forest: false,
    gmina_form: true,
});

/// A Polish documentation site (stanowisko dokumentacyjne): a geological or similar
/// site of scientific interest.
pub const DOCUMENTATION_SITE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 130,
    name: "documentation-site",
    nature_authority: true,
    public_forest: false,
    gmina_form: true,
});

/// A Polish natural monument (pomnik przyrody): a tree, a boulder or a small area. Not
/// the German natural monument, whose notes name the German term and law.
pub const NATURAL_MONUMENT_PL: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 140,
    name: "natural-monument-pl",
    nature_authority: true,
    public_forest: false,
    gmina_form: true,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[
    NATIONAL_PARK,
    PARK_BUFFER_ZONE,
    LANDSCAPE_PARK,
    NATURE_RESERVE,
    PROTECTED_LANDSCAPE_AREA,
    NATURA2000_HABITATS,
    NATURA2000_BIRDS,
    ECOLOGICAL_SITE,
    LANDSCAPE_COMPLEX,
    DOCUMENTATION_SITE,
    NATURAL_MONUMENT_PL,
];
