// SPDX-License-Identifier: AGPL-3.0-or-later

//! Contour candidates from the contour lines of `derive`.

use freemapper_adapter_api::codes;
use freemapper_adapter_api::tags;
use geo::{Contains as _, Distance as _, InteriorPoint as _};
use geo_types::{MultiPolygon, Polygon};

use crate::build::line_cuts::MIN_PIECE_MM;
use crate::build::water::outside_water;
use crate::crs::ProjectedPoint;
use crate::derive::contours::ContourLine;
use crate::georef::{GeorefError, Georeferencing};
use crate::omap::coord::MapCoord;
use crate::omap::{MapObject, MapObjectKind, SymbolSet, closed_ring};

/// ISSprOM contour and index contour.
pub const CONTOUR_CODE: &str = codes::CONTOUR;
pub const INDEX_CONTOUR_CODE: &str = codes::INDEX_CONTOUR;

/// The contour lines of `derive`, with the interval they were traced at and the terrain model
/// they come from: its source and the newest currency of its tiles, as tag values.
pub struct Contours {
    pub lines: Vec<ContourLine>,
    pub interval: f64,
    pub source: String,
    pub currency: Option<String>,
}

/// Whether the contour at `height`, traced at `interval`, is an index contour: every fifth one,
/// counted from zero. The height is `k * interval`, which is no exact multiple in binary for
/// most intervals (0.7 m, 1.1 m), so the level `k` is counted, not the remainder of the height.
fn is_index(height: f64, interval: f64) -> bool {
    ((height / interval).round() as i64).rem_euclid(5) == 0
}

/// 101/102 candidate objects for `contours`, within `buffer_m` of `map_area`. They stop at the
/// drawn ALKIS `water`: ISSprOM shows no contours in uncrossable water.
pub fn contour_objects(
    contours: &Contours,
    footprints: &[Polygon<f64>],
    water: &MultiPolygon<f64>,
    map_area: &Polygon<f64>,
    buffer_m: f64,
    georef: &Georeferencing,
    symbol_set: &SymbolSet,
) -> Result<Vec<MapObject>, GeorefError> {
    let Contours {
        lines,
        interval,
        source,
        currency,
    } = contours;
    let id = |code: &str| {
        symbol_set
            .id_for_code(code)
            .expect("symbol set defines contours")
    };
    let (contour, index) = (id(CONTOUR_CODE), id(INDEX_CONTOUR_CODE));
    // Stubs of a cut contour along the shore are noise.
    let min_piece_m = MIN_PIECE_MM.metres(georef.scale_denominator);
    // DGM1 is interpolated under buildings: closed rings there are artefacts.
    let on_a_building = |ring: &geo_types::LineString<f64>| {
        geo_types::Polygon::new(ring.clone(), vec![])
            .interior_point()
            .is_some_and(|p| footprints.iter().any(|f| f.contains(&p)))
    };
    let objects = lines
        .iter()
        .filter(|line| {
            let ls = geo_types::LineString::from(line.points.clone());
            let near = geo::Euclidean.distance(&ls, map_area) <= buffer_m;
            near && !(ls.is_closed() && ls.0.len() > 3 && on_a_building(&ls))
        })
        .flat_map(|line| {
            let ls = geo_types::LineString::from(line.points.clone());
            outside_water(&ls, water, min_piece_m)
                .into_iter()
                .map(move |piece| (line, piece))
        })
        .map(|(line, piece)| {
            let coords: Vec<(i32, i32)> = piece
                .coords()
                .map(|c| {
                    georef
                        .projected_to_map(ProjectedPoint {
                            easting: c.x,
                            northing: c.y,
                        })
                        .map(|c| (c.x, c.y))
                })
                .collect::<Result<_, _>>()?;
            let closed = coords.len() > 3 && coords.first() == coords.last();
            let mut tags = vec![
                (tags::SOURCE_KEY.to_string(), source.clone()),
                (tags::HEIGHT_KEY.to_string(), format!("{}", line.height)),
            ];
            if let Some(currency) = currency {
                tags.push((tags::CURRENCY_KEY.to_string(), currency.clone()));
            }
            Ok(MapObject {
                symbol_id: if is_index(line.height, *interval) {
                    index
                } else {
                    contour
                },
                kind: MapObjectKind::Path,
                coords: if closed {
                    closed_ring(&coords)
                } else {
                    coords
                        .into_iter()
                        .map(|(x, y)| MapCoord::new(x, y))
                        .collect()
                },
                tags,
            })
        })
        .collect::<Result<_, GeorefError>>()?;
    Ok(objects)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heights are `k * interval`, as `derive` traces them. Every fifth one is an index
    /// contour at any interval `--contour-interval` takes, also where `k * interval` is no round
    /// number in binary (0.7 m, 1.1 m).
    #[test]
    fn every_fifth_contour_is_an_index_contour_at_any_interval() {
        for interval in [0.25, 0.3, 0.7, 1.1, 1.25, 2.5, 3.3, 5.0, 10.0, 100.0] {
            let wrong: Vec<i64> = (-400..=2000)
                .filter(|k| is_index(*k as f64 * interval, interval) != (k % 5 == 0))
                .collect();
            assert!(
                wrong.is_empty(),
                "{interval} m: {} of 2401 levels are wrong, the first at k = {}",
                wrong.len(),
                wrong[0]
            );
        }
    }
}
