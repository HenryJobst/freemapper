// SPDX-License-Identifier: AGPL-3.0-or-later

//! The kinds of protected object the sources of this region find. The key is the name of the kind
//! in `permits.json` and in the catalogs of the program.

use freemapper_adapter_api::permits::{ProtectedObjectKind, RegionalKind};

/// A Site of Special Scientific Interest in Great Britain.
pub const SITE_OF_SPECIAL_SCIENTIFIC_INTEREST: ProtectedObjectKind =
    ProtectedObjectKind::Regional(&RegionalKind {
        order: 500,
        name: "site-of-special-scientific-interest",
        nature_authority: true,
        public_forest: false,
        gmina_form: false,
    });

/// Every kind of the region.
pub const ALL: &[ProtectedObjectKind] = &[SITE_OF_SPECIAL_SCIENTIFIC_INTEREST];
