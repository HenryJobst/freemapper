// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// An Estonian Natura 2000 area (loodusala or linnuala, ADR 0323).
pub const NATURA2000_EE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 740,
    name: "natura2000-ee",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// An Estonian protected area (kaitseala, hoiuala) or protected single object of nature
/// (kaitstav looduse üksikobjekt, ADR 0323).
pub const PROTECTED_AREA_EE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 750,
    name: "protected-area-ee",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[NATURA2000_EE, PROTECTED_AREA_EE];
