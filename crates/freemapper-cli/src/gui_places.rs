// SPDX-License-Identifier: AGPL-3.0-or-later

//! The place search of the native window: Nominatim, as on the area selection page, behind a
//! trait so the tests need no network.

use freemapper::area::MapArea;
use freemapper::fetch::HttpFetcher;
use freemapper::places::{find_places, place_area};

use crate::text::Lang;

/// One hit of the search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlaceHit {
    /// `way/<id>`, `relation/<id>` or `node/<id>`.
    pub(crate) osm_id: String,
    pub(crate) name: String,
    pub(crate) display_name: String,
    /// The place has an outline and can be the map area; a point cannot.
    pub(crate) has_area: bool,
}

/// Where places come from. Errors are texts for the user.
pub(crate) trait PlaceFinder: Send + Sync {
    fn find(&self, query: &str) -> Result<Vec<PlaceHit>, String>;
    fn area(&self, osm_id: &str) -> Result<MapArea, String>;
}

/// Nominatim, at most one request a second for the whole process.
pub(crate) struct Nominatim {
    lang: Lang,
}

impl Nominatim {
    pub(crate) fn new(lang: Lang) -> Self {
        Self { lang }
    }
}

impl PlaceFinder for Nominatim {
    fn find(&self, query: &str) -> Result<Vec<PlaceHit>, String> {
        crate::nominatim::wait_turn_blocking();
        let found = find_places(&HttpFetcher::new(), query)
            .map_err(|e| crate::errors::message(&e, &self.lang))?;
        Ok(found
            .into_iter()
            .map(|p| PlaceHit {
                osm_id: p.osm_id,
                name: p.name,
                display_name: p.display_name,
                has_area: p.has_area,
            })
            .collect())
    }

    fn area(&self, osm_id: &str) -> Result<MapArea, String> {
        crate::nominatim::wait_turn_blocking();
        place_area(&HttpFetcher::new(), osm_id, None)
            .map_err(|e| crate::errors::message(&e, &self.lang))
    }
}
