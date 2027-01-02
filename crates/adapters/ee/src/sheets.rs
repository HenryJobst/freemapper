// SPDX-License-Identifier: AGPL-3.0-or-later

//! The map sheets of the Board (1 km and 5 km squares of L-EST97), the addresses of the files of a
//! sheet on the geoportal, and the list of the files of a sheet. The portal reports an error as a
//! web page with status 200 or 206, so every answer is read by what it holds, never by its status.

use freemapper_georef::crs::BoundingBox;

/// The host of the files.
pub const PORTAL_HOST: &str = "geoportaal.maaruum.ee";

pub(crate) const PORTAL: &str =
    "https://geoportaal.maaruum.ee/index.php?lang_id=2&plugin_act=otsing";

/// A product of the geoportal: its page and its data type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    /// The terrain model of 1 m, sheets of 5 km.
    Terrain,
    /// The surface model of 1 m, sheets of 1 km.
    Surface,
    /// The orthophoto of 0.1 m of the built-up areas, sheets of 1 km.
    OrthophotoBuiltUp,
    /// The orthophoto of 0.2 m of the whole country, sheets of 5 km.
    Orthophoto,
    /// The laser points of the regular flights in spring, sheets of 1 km.
    PointCloud,
}

impl Product {
    fn query(self) -> (u32, &'static str) {
        match self {
            Self::Terrain => (664, "dem_1m_geotiff"),
            Self::Surface => (664, "ndsm_abs_1m_geotiff"),
            Self::OrthophotoBuiltUp => (662, "ortofoto_asulad_rgb"),
            Self::Orthophoto => (662, "ortofoto_eesti_rgb"),
            Self::PointCloud => (664, "lidar_laz_tava"),
        }
    }
}

/// The sheet of 1 km of the point (`easting`, `northing`).
pub fn sheet_1km(easting: f64, northing: f64) -> String {
    let (e, n) = (easting as i64, northing as i64);
    format!("{}{}", n / 1000 - 6000, e / 1000)
}

/// The sheet of 5 km of the point (`easting`, `northing`).
pub fn sheet_5km(easting: f64, northing: f64) -> String {
    let (e, n) = (easting as i64, northing as i64);
    let quadrant = 1 + i64::from(e % 10_000 >= 5000) + 2 * i64::from(n % 10_000 >= 5000);
    format!(
        "{}{}{}{}{quadrant}",
        n / 100_000 - 59,
        e / 100_000 - 2,
        n / 10_000 % 10,
        e / 10_000 % 10
    )
}

/// The sheets of `km` (1 or 5) that reach under `area` (in L-EST97), each with a point of it (its
/// centre), row by row from the south.
pub fn sheets_under(area: &BoundingBox, km: u32) -> Vec<(String, f64, f64)> {
    let side = f64::from(km) * 1000.0;
    let span = |min: f64, max: f64| {
        let first = (min / side).floor() as i64;
        // An edge on a line of the sheets does not reach the sheet beyond it.
        let last = ((max / side).ceil() as i64 - 1).max(first);
        first..=last
    };
    let mut out = Vec::new();
    for row in span(area.min_n, area.max_n) {
        for column in span(area.min_e, area.max_e) {
            let (e, n) = ((column as f64 + 0.5) * side, (row as f64 + 0.5) * side);
            let name = if km == 1 {
                sheet_1km(e, n)
            } else {
                sheet_5km(e, n)
            };
            out.push((name, e, n));
        }
    }
    out
}

/// The address of the list of the files of `sheet`.
pub fn list_url(product: Product, sheet: &str) -> String {
    let (page, kind) = product.query();
    format!("{PORTAL}&page_id={page}&andmetyyp={kind}&kaardiruut={sheet}")
}

/// The address of the file `file` of `sheet`.
pub fn file_url(product: Product, sheet: &str, file: &str) -> String {
    format!("{}&dl=1&f={file}", list_url(product, sheet))
}

/// One orthophoto of a sheet: the file and the day of the flight (`YYYY-MM-DD`, or the year).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub file: String,
    pub flight: String,
}

/// The newest RGB GeoTIFF of `sheet` in a list page; `Ok(None)` when the portal has no such sheet
/// (or no such file), `Err` when the page is not a list.
pub fn newest_photo(page: &[u8], sheet: &str) -> Result<Option<Photo>, String> {
    let text = String::from_utf8_lossy(page);
    let prefix = format!("{sheet}_OF_RGB_GeoTIFF_");
    let newest = text
        .match_indices(&prefix)
        .filter_map(|(at, _)| {
            let rest = &text[at..];
            let file = &rest[..rest.find(".zip")? + 4];
            let date = file.get(prefix.len()..file.len() - 4)?;
            // The name becomes a file in the cache: nothing but a date may stand in it.
            if !date
                .chars()
                .all(|c| c.is_ascii_digit() || c == '_' || c == '-')
            {
                return None;
            }
            // `2021_06_03-06_08`: the first day of the flight; `1995`: a year alone.
            let flight = date.split('-').next()?.replace('_', "-");
            (!flight.is_empty()).then(|| Photo {
                file: file.to_string(),
                flight,
            })
        })
        .max_by(|a, b| a.flight.cmp(&b.flight));
    if newest.is_some() {
        return Ok(newest);
    }
    // What the portal writes for a sheet it has not, and a list without a GeoTIFF.
    if text.contains("Map sheet not found") || text.contains("class=\"list-unstyled\"") {
        return Ok(None);
    }
    Err("the portal answered with a web page instead of the list of the files".to_string())
}

/// The year of the newest spring flight of `sheet` in a list page of its laser points;
/// `Ok(None)` when the sheet has none, `Err` when the page is not a whole list.
pub fn newest_cloud(page: &[u8], sheet: &str) -> Result<Option<u16>, String> {
    let text = String::from_utf8_lossy(page);
    let whole = text
        .split_once("class=\"list-unstyled\"")
        .is_some_and(|(_, list)| list.contains("</ul>"));
    if !whole {
        // What the portal writes for a sheet without files.
        return if text.contains("File not found") || text.contains("Map sheet not found") {
            Ok(None)
        } else {
            Err("the portal answered with a web page instead of the list of the files".to_string())
        };
    }
    let prefix = format!("f={sheet}_");
    Ok(text
        .match_indices(&prefix)
        .filter_map(|(at, _)| {
            // Four digits and nothing else: the year becomes part of a file name in the cache.
            let rest = &text[at + prefix.len()..];
            let year = rest.get(..4)?;
            (rest[4..].starts_with("_tava.laz") && year.bytes().all(|b| b.is_ascii_digit()))
                .then(|| year.parse().ok())?
        })
        .max())
}

/// The name of the file of the spring flight of `sheet` in `year`.
pub fn cloud_file(sheet: &str, year: u16) -> String {
    format!("{sheet}_{year}_tava.laz")
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUILT_UP: &[u8] =
        include_bytes!("../tests/fixtures/list_ortofoto_asulad_rgb_474659.html");
    const NOT_FOUND: &[u8] =
        include_bytes!("../tests/fixtures/list_ortofoto_asulad_rgb_450700.html");

    #[test]
    fn tartu_lies_on_the_sheets_the_geoportal_names() {
        assert_eq!(sheet_1km(659_500.0, 6_474_500.0), "474659");
        assert_eq!(sheet_5km(659_000.0, 6_474_000.0), "54752");
    }

    #[test]
    fn the_last_digit_of_a_5km_sheet_counts_east_then_north() {
        assert_eq!(sheet_5km(650_000.0, 6_470_000.0), "54751");
        assert_eq!(sheet_5km(655_000.0, 6_470_000.0), "54752");
        assert_eq!(sheet_5km(650_000.0, 6_475_000.0), "54753");
        assert_eq!(sheet_5km(655_000.0, 6_475_000.0), "54754");
    }

    #[test]
    fn an_area_across_a_line_reaches_every_sheet_it_touches() {
        let area = BoundingBox {
            min_e: 659_900.0,
            min_n: 6_474_900.0,
            max_e: 660_100.0,
            max_n: 6_475_100.0,
        };
        let names = |km| {
            sheets_under(&area, km)
                .into_iter()
                .map(|s| s.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(names(1), ["474659", "474660", "475659", "475660"]);
        assert_eq!(names(5), ["54752", "54761", "54754", "54763"]);
        // The point of a sheet lies in it.
        for (name, e, n) in sheets_under(&area, 1) {
            assert_eq!(sheet_1km(e, n), name);
        }
        // An area that ends on a line does not reach the next sheet.
        let west = BoundingBox {
            max_e: 660_000.0,
            max_n: 6_475_000.0,
            ..area
        };
        assert_eq!(sheets_under(&west, 1).len(), 1);
    }

    #[test]
    fn the_addresses_are_those_of_the_geoportal() {
        assert_eq!(
            list_url(Product::OrthophotoBuiltUp, "474659"),
            "https://geoportaal.maaruum.ee/index.php?lang_id=2&plugin_act=otsing&page_id=662\
             &andmetyyp=ortofoto_asulad_rgb&kaardiruut=474659"
        );
        assert_eq!(
            file_url(Product::Terrain, "54752", "54752_dtm_1m.tif"),
            "https://geoportaal.maaruum.ee/index.php?lang_id=2&plugin_act=otsing&page_id=664\
             &andmetyyp=dem_1m_geotiff&kaardiruut=54752&dl=1&f=54752_dtm_1m.tif"
        );
    }

    #[test]
    fn the_newest_geotiff_of_a_list_is_taken() {
        assert_eq!(
            newest_photo(BUILT_UP, "474659").unwrap(),
            Some(Photo {
                file: "474659_OF_RGB_GeoTIFF_2024_04_27.zip".into(),
                flight: "2024-04-27".into(),
            })
        );
    }

    #[test]
    fn a_flight_of_several_days_is_dated_by_its_first_and_an_ecw_file_is_no_geotiff() {
        let page = br#"<ul><li><a href="x?f=54752_OF_RGB_ECW_2025_07_18.zip&amp;p=1">e</a></li>
            <li><a href="x?f=54752_OF_RGB_GeoTIFF_2021_06_03-06_08.zip&amp;p=1">a</a></li>
            <li><a href="x?f=54752_OF_RGB_GeoTIFF_1995.zip">b</a></li></ul>"#;
        let photo = newest_photo(page, "54752").unwrap().unwrap();
        assert_eq!(photo.file, "54752_OF_RGB_GeoTIFF_2021_06_03-06_08.zip");
        assert_eq!(photo.flight, "2021-06-03");
        let old = br#"<a href="x?f=54752_OF_RGB_GeoTIFF_1995.zip">b</a>"#;
        assert_eq!(newest_photo(old, "54752").unwrap().unwrap().flight, "1995");
    }

    #[test]
    fn a_file_name_that_holds_more_than_a_date_is_not_taken() {
        let page = br#"<ul><li><a href="x?f=474659_OF_RGB_GeoTIFF_2024-/../../x.zip">a</a></li>
            <li><a href="x?f=474659_OF_RGB_GeoTIFF_2025_..\x.zip">b</a></li>
            <li><a href="x?f=474659_OF_RGB_GeoTIFF_2021_05_01.zip">c</a></li></ul>"#;
        let photo = newest_photo(page, "474659").unwrap().unwrap();
        assert_eq!(photo.file, "474659_OF_RGB_GeoTIFF_2021_05_01.zip");
    }

    const CLOUDS: &[u8] = include_bytes!("../tests/fixtures/list_lidar_laz_tava_459644.html");
    const NO_CLOUDS: &[u8] = include_bytes!("../tests/fixtures/list_lidar_laz_tava_620500.html");

    /// The list of a sheet holds every type of flight: only those of spring count.
    #[test]
    fn the_newest_spring_flight_of_a_list_of_laser_points_is_taken() {
        assert_eq!(newest_cloud(CLOUDS, "459644").unwrap(), Some(2023));
        let summer_only = br#"<ul class="list-unstyled"><li><a href="x?f=459644_2025_mets.laz">
            </a></li><li><a href="x?f=459644_2026_madal.laz"></a></li></ul>"#;
        assert_eq!(newest_cloud(summer_only, "459644").unwrap(), None);
        // Another sheet and a name with more than a year in it are not taken.
        let odd = br#"<ul class="list-unstyled"><li><a href="x?f=459645_2023_tava.laz">
            </a></li><li><a href="x?f=459644_20/../x_tava.laz"></a></li></ul>"#;
        assert_eq!(newest_cloud(odd, "459644").unwrap(), None);
    }

    #[test]
    fn a_sheet_without_laser_points_has_none_and_a_cut_list_or_another_page_is_an_error() {
        assert_eq!(newest_cloud(NO_CLOUDS, "620500").unwrap(), None);
        assert_eq!(newest_cloud(NOT_FOUND, "450700").unwrap(), None);
        let cut = &CLOUDS[..CLOUDS.len() / 2];
        assert!(newest_cloud(cut, "459644").is_err());
        assert!(newest_cloud(b"<html>Maintenance</html>", "459644").is_err());
    }

    #[test]
    fn a_sheet_the_portal_does_not_have_has_no_photo_and_another_page_is_an_error() {
        assert_eq!(newest_photo(NOT_FOUND, "450700").unwrap(), None);
        let error = newest_photo(b"<html><body>Maintenance</body></html>", "474659").unwrap_err();
        assert!(error.contains("web page"), "{error}");
    }
}
