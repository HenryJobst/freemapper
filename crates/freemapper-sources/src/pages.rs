// SPDX-License-Identifier: AGPL-3.0-or-later

//! One loop for a list a service gives out page by page, which ends only when the list is
//! complete.
//!
//! A service may cap a page below what was asked for, ignore the start index or send no word on
//! a following page. A loop that takes the first short page for the end then stores a part of
//! the list as the whole. [`fetch_pages`] reads what the service says about the whole list
//! ([`Page::matched`], [`Page::more`]) and ends with an error where the pages do not add up to
//! it.

use serde_json::Value;

use crate::fetch::FetchError;

/// One page of a list and what its answer says about the whole list.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Page {
    pub features: Vec<Value>,
    /// How many objects the whole list has, where the answer names it (`numberMatched`,
    /// `totalFeatures`).
    pub matched: Option<usize>,
    /// The answer says that more objects follow (`exceededTransferLimit` of an ArcGIS server).
    pub more: bool,
}

impl Page {
    /// The page of a GeoJSON answer whose `features` are already taken out: `numberMatched` of a
    /// WFS 2.0 (GeoServer writes `totalFeatures` beside it; either may be the text `unknown`) and
    /// `exceededTransferLimit`, which an ArcGIS server writes at the top or in `properties`.
    pub fn of_geojson(features: Vec<Value>, answer: &Value) -> Self {
        let matched = [&answer["numberMatched"], &answer["totalFeatures"]]
            .iter()
            .find_map(|v| v.as_u64())
            .map(|n| n as usize);
        let more = [
            &answer["exceededTransferLimit"],
            &answer["properties"]["exceededTransferLimit"],
        ]
        .iter()
        .any(|v| v.as_bool() == Some(true));
        Self {
            features,
            matched,
            more,
        }
    }
}

/// How a list is asked for.
#[derive(Debug, Clone, Copy)]
pub struct Paging<'a> {
    /// The service, as the errors name it (its address).
    pub service: &'a str,
    /// What the list holds, in the plural, for the errors: `buildings`, `objects of skov`.
    pub what: &'a str,
    /// The objects asked for per page.
    pub page_size: usize,
    /// After this many pages the list counts as one that never ends.
    pub max_pages: usize,
}

/// Every object of a list: `page_at(start)` asks for the page from object number `start` on,
/// which is the number of objects the pages before gave.
///
/// The list is complete when it holds as many objects as the service names; without a number,
/// when a page is short and does not say that more follow. It is an error when the service names
/// more than it sends, sends a page a second time (it ignores the start), or sends more than
/// [`Paging::max_pages`] pages.
pub fn fetch_pages(
    paging: &Paging<'_>,
    mut page_at: impl FnMut(usize) -> Result<Page, FetchError>,
) -> Result<Vec<Value>, FetchError> {
    let error = |message: String| FetchError::Http {
        url: paging.service.to_string(),
        message,
    };
    let what = paging.what;
    let mut out: Vec<Value> = Vec::new();
    for _ in 0..paging.max_pages {
        let page = page_at(out.len())?;
        let answered = page.features.len();
        if answered > 0 && out.ends_with(&page.features) {
            return Err(error(format!(
                "the service sent the same page twice (it ignores where a page starts), so the \
                 {} {what} it sent may not be all",
                out.len()
            )));
        }
        out.extend(page.features);
        let more = match page.matched {
            Some(matched) if out.len() >= matched => false,
            Some(matched) if answered == 0 => {
                return Err(error(format!(
                    "the service sent {} of {matched} {what} and no more",
                    out.len()
                )));
            }
            Some(_) => true,
            None if page.more && answered == 0 => {
                return Err(error(format!(
                    "the service sent {} {what}, said that more follow and sent no more",
                    out.len()
                )));
            }
            None => page.more || answered >= paging.page_size,
        };
        if !more {
            return Ok(out);
        }
    }
    Err(error(format!(
        "the service lists more than {} {what} for the map area",
        paging.max_pages * paging.page_size
    )))
}

/// For a list asked for in one request with a cap (`maxFeatures`, `count`) and no paging: an
/// answer with as many objects as the cap may be cut there, so it is an error that names the
/// service. `what` is what the list holds, in the plural.
pub fn whole_below_cap(
    service: &str,
    what: &str,
    answered: usize,
    cap: usize,
) -> Result<(), FetchError> {
    if answered < cap {
        return Ok(());
    }
    Err(FetchError::Http {
        url: service.to_string(),
        message: format!(
            "the service sent {answered} {what}, as many as one answer may hold ({cap}), so \
             the list may be cut; reduce the map area"
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    #[test]
    fn an_answer_as_long_as_its_cap_counts_as_cut() {
        assert!(whole_below_cap("https://example.org/wfs", "tiles", 1999, 2000).is_ok());
        assert!(whole_below_cap("https://example.org/wfs", "tiles", 0, 2000).is_ok());
        let error = whole_below_cap("https://example.org/wfs", "tiles", 2000, 2000)
            .unwrap_err()
            .to_string();
        assert!(error.contains("2000 tiles"), "{error}");
        assert!(error.contains("https://example.org/wfs"), "{error}");
    }

    const PAGING: Paging<'static> = Paging {
        service: "https://example.org/wfs",
        what: "buildings",
        page_size: 4,
        max_pages: 5,
    };

    fn objects(range: std::ops::Range<usize>) -> Vec<Value> {
        range.map(|i| json!({"id": i})).collect()
    }

    /// A service with `total` objects that sends at most `cap` per page and names the whole
    /// number or not. Returns the list read and the starts asked for.
    fn read(total: usize, cap: usize, names_total: bool) -> (Result<usize, String>, Vec<usize>) {
        let starts = RefCell::new(Vec::new());
        let list = fetch_pages(&PAGING, |start| {
            starts.borrow_mut().push(start);
            let end = total.min(start + cap.min(PAGING.page_size));
            Ok(Page {
                features: objects(start.min(end)..end),
                matched: names_total.then_some(total),
                more: false,
            })
        });
        (
            list.map(|l| l.len()).map_err(|e| e.to_string()),
            starts.into_inner(),
        )
    }

    #[test]
    fn a_short_page_ends_a_list_without_a_number() {
        assert_eq!(read(6, 4, false), (Ok(6), vec![0, 4]));
        assert_eq!(read(3, 4, false), (Ok(3), vec![0]));
    }

    #[test]
    fn a_list_whose_number_is_reached_asks_no_further_page() {
        // Exactly one full page: without the number a second request would be needed.
        assert_eq!(read(4, 4, true), (Ok(4), vec![0]));
        assert_eq!(read(0, 4, true), (Ok(0), vec![0]));
    }

    #[test]
    fn a_page_capped_below_what_was_asked_for_is_followed_to_the_number() {
        // The service sends two per page where four were asked for.
        assert_eq!(read(7, 2, true), (Ok(7), vec![0, 2, 4, 6]));
    }

    #[test]
    fn a_list_that_ends_before_its_number_is_an_error() {
        let list = fetch_pages(&PAGING, |start| {
            Ok(Page {
                features: if start == 0 {
                    objects(0..3)
                } else {
                    Vec::new()
                },
                matched: Some(9),
                more: false,
            })
        });
        let error = list.unwrap_err().to_string();
        assert!(error.contains("3 of 9 buildings"), "{error}");
        assert!(error.contains("https://example.org/wfs"), "{error}");
    }

    #[test]
    fn a_page_sent_twice_is_an_error() {
        // A service that ignores the start answers every request with the first page.
        for matched in [None, Some(9)] {
            let asked = RefCell::new(0);
            let list = fetch_pages(&PAGING, |_| {
                *asked.borrow_mut() += 1;
                Ok(Page {
                    features: objects(0..4),
                    matched,
                    more: false,
                })
            });
            let error = list.unwrap_err().to_string();
            assert!(error.contains("same page twice"), "{error}");
            assert_eq!(asked.into_inner(), 2);
        }
    }

    #[test]
    fn a_short_page_that_says_more_follow_is_followed() {
        // An ArcGIS server with a transfer limit of two.
        let starts = RefCell::new(Vec::new());
        let list = fetch_pages(&PAGING, |start| {
            starts.borrow_mut().push(start);
            let end = 5.min(start + 2);
            Ok(Page {
                features: objects(start..end),
                matched: None,
                more: end < 5,
            })
        });
        assert_eq!(list.unwrap().len(), 5);
        assert_eq!(starts.into_inner(), [0, 2, 4]);
    }

    #[test]
    fn a_service_that_says_more_follow_and_sends_none_is_an_error() {
        let list = fetch_pages(&PAGING, |start| {
            Ok(Page {
                features: if start == 0 {
                    objects(0..2)
                } else {
                    Vec::new()
                },
                matched: None,
                more: true,
            })
        });
        let error = list.unwrap_err().to_string();
        assert!(error.contains("2 buildings"), "{error}");
        assert!(error.contains("no more"), "{error}");
    }

    #[test]
    fn a_list_without_end_is_stopped() {
        let asked = RefCell::new(0);
        let list = fetch_pages(&PAGING, |start| {
            *asked.borrow_mut() += 1;
            Ok(Page {
                features: objects(start..start + 4),
                matched: None,
                more: false,
            })
        });
        let error = list.unwrap_err().to_string();
        assert!(error.contains("more than 20 buildings"), "{error}");
        assert_eq!(asked.into_inner(), 5);
    }

    #[test]
    fn the_numbers_of_a_geojson_answer_are_read() {
        let page = |answer: Value| Page::of_geojson(Vec::new(), &answer);
        assert_eq!(page(json!({"numberMatched": 7})).matched, Some(7));
        assert_eq!(
            page(json!({"totalFeatures": 5, "numberMatched": 5})).matched,
            Some(5)
        );
        assert_eq!(
            page(json!({"totalFeatures": "unknown", "numberMatched": "unknown"})).matched,
            None
        );
        assert_eq!(page(json!({"totalFeatures": 3})).matched, Some(3));
        assert!(!page(json!({})).more);
        assert!(page(json!({"exceededTransferLimit": true})).more);
        assert!(page(json!({"properties": {"exceededTransferLimit": true}})).more);
        assert!(!page(json!({"exceededTransferLimit": false})).more);
    }
}
