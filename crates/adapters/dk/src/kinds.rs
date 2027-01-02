// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Danish Natura 2000 area (habitat or bird protection area, ADR 0273).
pub const NATURA2000_DK: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 700,
    name: "natura2000-dk",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[NATURA2000_DK];
