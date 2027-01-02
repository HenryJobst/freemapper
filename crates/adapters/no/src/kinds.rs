// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Norwegian protected area (verneområde): national park, nature reserve, landscape
/// protection area and the other protections of the Nature Diversity Act (ADR 0275).
pub const PROTECTED_AREA_NO: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 710,
    name: "protected-area-no",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[PROTECTED_AREA_NO];
