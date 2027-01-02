// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Finnish Natura 2000 area (special area of conservation, special protection area or a
/// proposed site, ADR 0279).
pub const NATURA2000_FI: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 720,
    name: "natura2000-fi",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A Finnish nature reserve (luonnonsuojelualue) of the State or of private land, or a
/// wilderness area (erämaa-alue, ADR 0279).
pub const PROTECTED_AREA_FI: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 730,
    name: "protected-area-fi",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[NATURA2000_FI, PROTECTED_AREA_FI];
