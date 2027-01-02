// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// An Italian Natura 2000 site (ZSC or ZPS, ADR 0334).
pub const NATURA2000_IT: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 760,
    name: "natura2000-it",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A natural park of Trentino or the national park of the Stelvio (ADR 0334).
pub const PARK_TN: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 770,
    name: "park-tn",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// A provincial nature reserve of Trentino (riserva naturale provinciale, ADR 0334).
pub const RESERVE_TN: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 780,
    name: "reserve-tn",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[NATURA2000_IT, PARK_TN, RESERVE_TN];
