// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Dutch Natura 2000 area (Natura 2000-gebied, ADR 0268), for habitats, for birds or both.
pub const NATURA2000_NL: ProtectedObjectKind = ProtectedObjectKind::Regional(&RegionalKind {
    order: 690,
    name: "natura2000-nl",
    nature_authority: true,
    public_forest: false,
    gmina_form: false,
});

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[NATURA2000_NL];
