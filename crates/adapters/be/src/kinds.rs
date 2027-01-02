// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Belgian Natura 2000 area of one of the three regions (ADR 0285).
pub const NATURA2000_BE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 790,
    name: "natura2000-be",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Belgian nature reserve, a nationally or regionally protected nature area, a national
/// park or a Ramsar site of one of the three regions (ADR 0285).
pub const PROTECTED_AREA_BE: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 800,
    name: "protected-area-be",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[NATURA2000_BE, PROTECTED_AREA_BE];
