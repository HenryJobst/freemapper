// SPDX-License-Identifier: AGPL-3.0-or-later

//! The rasters of the Brussels-Capital Region from UrbIS, the geodata service of the region: the
//! terrain model `Altitude2019` (1 m, Float64) and the orthophoto `Ortho` (5 cm, RGBA) of one
//! WCS. UrbIS has no surface model. Both coverages are native in Lambert 72, so each piece of the
//! UTM grid of the map is cut from a box in Lambert 72 on whole metres and warped back, as for
//! Flanders ([`crate::flanders`]). The server turns a request in UTM into a grid of its own with
//! pixels of 1.018 m and an edge that is none of the box asked for, so it is never asked in UTM.
//! The orthophoto comes as PNG (the server cannot write a JPEG of four bands) at 0.2 m, which the
//! WCS scales itself.

use std::path::Path;

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{Fetcher, get_with_retries, one_line, write_inside};
use freemapper_georef::crs::{BoundingBox, Crs, ProjectedPoint};
use freemapper_sources::float_tiff::decode_float_tiff;
use freemapper_sources::raster::{GridSpec, Raster};
use freemapper_sources::wcs::exception_text;
use freemapper_sources::wms::ORTHOPHOTO_PIXEL_M;
use serde_json::{Value, json};

use crate::grb::PAGE;

use crate::flanders::{pieces, source_box, warp_piece};
use crate::grb::fetch_pages;
use crate::lambert72::Lambert72;

/// The WCS of UrbIS.
pub const URBIS_WCS: &str = "https://geoservices-urbis.irisnet.be/geoserver/urbisgrid/ows";

const TERRAIN: &str = "urbisgrid__Altitude2019";
const ORTHOPHOTO: &str = "urbisgrid__Ortho";

/// The WFS of the vector data of UrbIS.
pub const URBIS_WFS: &str = "https://geoservices-vector.irisnet.be/geoserver/urbisvector/wfs";

/// The request for one page of the building outlines inside `bbox` (in `crs`), as GeoJSON in the
/// same CRS, in a stable order, from object number `start` on.
pub fn building_url(bbox: &BoundingBox, crs: Crs, start: usize) -> String {
    let epsg = crs.epsg();
    format!(
        "{URBIS_WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames=urbisvector:Buildings\
         &outputFormat=application/json&srsName=EPSG:{epsg}\
         &bbox={},{},{},{},urn:ogc:def:crs:EPSG::{epsg}\
         &sortBy=INSPIRE_ID&count={PAGE}&startIndex={start}",
        bbox.min_e, bbox.min_n, bbox.max_e, bbox.max_n
    )
}

/// Every building outline of UrbIS inside `bbox`, page by page.
pub fn fetch_buildings(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Vec<Value>, FetchError> {
    fetch_pages(fetcher, URBIS_WFS, &|start| building_url(bbox, crs, start))
}

/// The buildings of UrbIS as the engine reads them. UrbIS tells nothing about the use of a
/// building. An outline without a shape or a number is left out.
pub fn buildings(features: &[Value], crs: Crs) -> freemapper_adapter_api::alkis::AlkisPart {
    let features = features
        .iter()
        .filter_map(|f| {
            let id = f
                .get("properties")?
                .get("INSPIRE_ID")?
                .as_str()?
                .rsplit('/')
                .next()?
                .to_string();
            let geometry = f.get("geometry").filter(|g| !g.is_null())?;
            let oid = format!("urbis-{id}");
            Some(json!({
                "type": "Feature",
                "id": oid,
                "geometry": geometry,
                "properties": {
                    "oid": oid,
                    "gebnutzbez": "Gebäude",
                    "funktion": "Sonstiges Gebäude",
                },
            }))
        })
        .collect();
    freemapper_adapter_api::alkis::AlkisPart { features, crs }
}

/// The name of the terrain model as the log and the record name it.
pub const TERRAIN_LABEL: &str = "terrain model (UrbIS Altitude 2019)";

/// The source of the terrain model as the record names it.
pub const TERRAIN_SOURCE: &str = "UrbIS Altitude 2019";

/// JPEG quality of the stitched orthophoto, as for the other countries.
const JPEG_QUALITY: u8 = 90;

/// What the terrain model holds outside the region, and nowhere inside it: no height of Brussels
/// is lower than the Senne at 15 m, and the service has no NoData value, only zeros.
const NODATA_AT_MOST: f32 = 0.5;

/// The request for the terrain in the box `b` (Lambert 72, whole metres).
pub fn terrain_url(b: &BoundingBox) -> String {
    format!(
        "{URBIS_WCS}?service=WCS&version=2.0.1&request=GetCoverage&coverageId={TERRAIN}\
         &subset=X({},{})&subset=Y({},{})&format=image/tiff",
        b.min_e, b.max_e, b.min_n, b.max_n
    )
}

/// The request for the orthophoto in the box `b` (Lambert 72, whole metres), scaled to
/// [`ORTHOPHOTO_PIXEL_M`], as PNG. The edge of the answer is the edge of the box because a box of
/// whole metres lies on the 5 cm grid of the service.
pub fn orthophoto_url(b: &BoundingBox) -> String {
    let (width, height) = orthophoto_size(b);
    format!(
        "{URBIS_WCS}?service=WCS&version=2.0.1&request=GetCoverage&coverageId={ORTHOPHOTO}\
         &subset=X({},{})&subset=Y({},{})&format=image/png&scalesize=i({width}),j({height})",
        b.min_e, b.max_e, b.min_n, b.max_n
    )
}

/// The size in pixels of the orthophoto of `b` at [`ORTHOPHOTO_PIXEL_M`].
fn orthophoto_size(b: &BoundingBox) -> (u32, u32) {
    (
        ((b.max_e - b.min_e) / ORTHOPHOTO_PIXEL_M).round() as u32,
        ((b.max_n - b.min_n) / ORTHOPHOTO_PIXEL_M).round() as u32,
    )
}

fn refused(url: &str, message: String) -> FetchError {
    FetchError::Http {
        url: url.to_string(),
        message,
    }
}

/// An answer that is an exception report or a page, not the image asked for.
fn not_an_image(bytes: &[u8], url: &str, what: &str) -> FetchError {
    let start = one_line(
        &String::from_utf8_lossy(&bytes[..bytes.len().min(200)]),
        200,
    );
    refused(
        url,
        format!(
            "no {what} in the answer ({}): {start}",
            exception_text(bytes)
        ),
    )
}

/// One answer of the terrain request as a raster in Lambert 72; the zeros outside the region are
/// `NaN`.
pub fn decode_terrain(bytes: &[u8], url: &str) -> Result<Raster<f32>, FetchError> {
    if bytes.first() == Some(&b'<') {
        return Err(not_an_image(bytes, url, "terrain model"));
    }
    let mut raster = decode_float_tiff(bytes)
        .map_err(|e| refused(url, format!("the terrain model is unreadable: {e}")))?;
    for z in &mut raster.data {
        if *z <= NODATA_AT_MOST {
            *z = f32::NAN;
        }
    }
    Ok(raster)
}

/// The terrain model over `bbox` (the CRS `crs` of the map) on the 1 m grid of the area, read in
/// pieces. An area without any height is an error.
pub fn read_terrain(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
) -> Result<Raster<f32>, FetchError> {
    let grid = GridSpec::covering(bbox, 1.0);
    let mut all = Raster::filled(grid, f32::NAN);
    for piece in pieces(&grid) {
        let Some(source) = source_box(&piece, crs) else {
            continue;
        };
        let url = terrain_url(&source);
        let part = get_with_retries(fetcher, &url, |bytes| decode_terrain(bytes, &url))?;
        all.paste(&warp_piece(&part, &piece, crs))
            .map_err(|e| refused(&url, e.to_string()))?;
    }
    if all.data.iter().all(|z| z.is_nan()) {
        return Err(refused(
            URBIS_WCS,
            format!(
                "the {TERRAIN_LABEL} holds no height inside the map area; it covers the Brussels-Capital Region only"
            ),
        ));
    }
    Ok(all)
}

/// One answer of the orthophoto request as an image of `width` × `height` pixels.
pub fn decode_orthophoto(
    bytes: &[u8],
    url: &str,
    (width, height): (u32, u32),
) -> Result<image::RgbaImage, FetchError> {
    if bytes.first() == Some(&b'<') {
        return Err(not_an_image(bytes, url, "orthophoto"));
    }
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| refused(url, format!("the orthophoto is no PNG ({e})")))?
        .into_rgba8();
    if (image.width(), image.height()) != (width, height) {
        return Err(refused(
            url,
            format!(
                "{} × {} pixels instead of {width} × {height}",
                image.width(),
                image.height()
            ),
        ));
    }
    Ok(image)
}

/// The colour of `src` (pixels of [`ORTHOPHOTO_PIXEL_M`] from the north-west corner `west`,
/// `north` in Lambert 72) at the position `e`, `n`, read bilinearly; `None` outside the image.
fn colour_at(src: &image::RgbaImage, (west, north): (f64, f64), e: f64, n: f64) -> Option<[u8; 3]> {
    let fx = (e - west) / ORTHOPHOTO_PIXEL_M - 0.5;
    let fy = (north - n) / ORTHOPHOTO_PIXEL_M - 0.5;
    let (w, h) = (f64::from(src.width()), f64::from(src.height()));
    if fx < -0.5 || fy < -0.5 || fx > w - 0.5 || fy > h - 0.5 {
        return None;
    }
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let at = |x: f64, y: f64| {
        let x = x.clamp(0.0, w - 1.0) as u32;
        let y = y.clamp(0.0, h - 1.0) as u32;
        src.get_pixel(x, y).0
    };
    let corners = [
        (at(x0, y0), (1.0 - tx) * (1.0 - ty)),
        (at(x0 + 1.0, y0), tx * (1.0 - ty)),
        (at(x0, y0 + 1.0), (1.0 - tx) * ty),
        (at(x0 + 1.0, y0 + 1.0), tx * ty),
    ];
    // The service marks what it holds nothing of with a transparent pixel.
    if corners.iter().all(|(p, _)| p[3] == 0) {
        return None;
    }
    let mut out = [0_u8; 3];
    for (c, slot) in out.iter_mut().enumerate() {
        let v: f64 = corners.iter().map(|(p, k)| f64::from(p[c]) * k).sum();
        *slot = v.round().clamp(0.0, 255.0) as u8;
    }
    Some(out)
}

/// `src` (the box `source`, Lambert 72) on the grid `piece` of the CRS `crs`, pasted into
/// `mosaic` whose north-west corner is `grid`'s.
pub fn warp_orthophoto(
    src: &image::RgbaImage,
    source: &BoundingBox,
    piece: &GridSpec,
    crs: Crs,
    (grid, mosaic): (&GridSpec, &mut image::RgbImage),
) {
    let origin = (source.min_e, source.max_n);
    let x0 = ((piece.west - grid.west) / grid.pixel_size).round() as u32;
    let y0 = ((grid.north - piece.north) / grid.pixel_size).round() as u32;
    for y in 0..piece.height {
        for x in 0..piece.width {
            let easting = piece.west + (f64::from(x) + 0.5) * piece.pixel_size;
            let northing = piece.north - (f64::from(y) + 0.5) * piece.pixel_size;
            let Some(at) = crs.inverse(ProjectedPoint { easting, northing }) else {
                continue;
            };
            let p = Lambert72::forward(at);
            if let Some(rgb) = colour_at(src, origin, p.easting, p.northing) {
                mosaic.put_pixel(x0 + x, y0 + y, image::Rgb(rgb));
            }
        }
    }
}

/// The orthophoto of `bbox` (the CRS `crs` of the map) as the JPEG `out` with its world file
/// (`.jgw`), on the template grid of `bbox`.
pub fn fetch_orthophoto(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    crs: Crs,
    root: &Path,
    out: &Path,
) -> Result<(), FetchError> {
    let grid = GridSpec::covering(bbox, ORTHOPHOTO_PIXEL_M);
    let mut mosaic = image::RgbImage::from_pixel(grid.width, grid.height, image::Rgb([255; 3]));
    for piece in pieces(&grid) {
        let Some(source) = source_box(&piece, crs) else {
            continue;
        };
        let url = orthophoto_url(&source);
        let size = orthophoto_size(&source);
        let image = get_with_retries(fetcher, &url, |bytes| decode_orthophoto(bytes, &url, size))?;
        warp_orthophoto(&image, &source, &piece, crs, (&grid, &mut mosaic));
    }
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode(
            mosaic.as_raw(),
            mosaic.width(),
            mosaic.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|e| refused(URBIS_WCS, e.to_string()))?;
    write_inside(root, out, &jpeg)?;
    write_inside(
        root,
        &out.with_extension("jgw"),
        grid.world_file().as_bytes(),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lambert_box() -> BoundingBox {
        BoundingBox {
            min_e: 149_000.0,
            min_n: 170_600.0,
            max_e: 149_100.0,
            max_n: 170_700.0,
        }
    }

    #[test]
    fn the_requests_name_the_coverage_the_box_in_lambert_72_and_the_size() {
        assert_eq!(
            terrain_url(&lambert_box()),
            "https://geoservices-urbis.irisnet.be/geoserver/urbisgrid/ows?service=WCS&version=2.0.1\
             &request=GetCoverage&coverageId=urbisgrid__Altitude2019\
             &subset=X(149000,149100)&subset=Y(170600,170700)&format=image/tiff"
        );
        assert_eq!(
            orthophoto_url(&lambert_box()),
            "https://geoservices-urbis.irisnet.be/geoserver/urbisgrid/ows?service=WCS&version=2.0.1\
             &request=GetCoverage&coverageId=urbisgrid__Ortho\
             &subset=X(149000,149100)&subset=Y(170600,170700)&format=image/png&scalesize=i(500),j(500)"
        );
    }

    #[test]
    fn the_building_request_names_the_type_the_box_and_a_stable_order() {
        let b = BoundingBox {
            min_e: 595_400.0,
            min_n: 5_633_500.0,
            max_e: 595_600.0,
            max_n: 5_633_700.0,
        };
        assert_eq!(
            building_url(&b, Crs::Utm31, 0),
            "https://geoservices-vector.irisnet.be/geoserver/urbisvector/wfs?service=WFS&version=2.0.0\
             &request=GetFeature&typeNames=urbisvector:Buildings&outputFormat=application/json\
             &srsName=EPSG:25831&bbox=595400,5633500,595600,5633700,urn:ogc:def:crs:EPSG::25831\
             &sortBy=INSPIRE_ID&count=1000&startIndex=0"
        );
    }

    #[test]
    fn a_building_gets_the_number_of_its_inspire_id_and_one_without_a_shape_goes() {
        let shape = json!({"type": "MultiPolygon", "coordinates": []});
        let features = [
            json!({"type": "Feature", "geometry": shape,
                   "properties": {"INSPIRE_ID": "https://databrussels.be/id/building/1651480"}}),
            json!({"type": "Feature", "geometry": null,
                   "properties": {"INSPIRE_ID": "https://databrussels.be/id/building/2"}}),
            json!({"type": "Feature", "geometry": shape, "properties": {}}),
        ];
        let part = buildings(&features, Crs::Utm31);
        assert_eq!(part.features.len(), 1);
        assert_eq!(part.features[0]["properties"]["oid"], "urbis-1651480");
        assert_eq!(part.features[0]["geometry"]["type"], "MultiPolygon");
    }

    #[test]
    fn an_exception_report_is_an_error_that_says_what_the_service_wrote() {
        let report = br#"<?xml version="1.0"?><ows:ExceptionReport><ows:Exception exceptionCode="NoApplicableCode"><ows:ExceptionText>Illegal output type!</ows:ExceptionText></ows:Exception></ows:ExceptionReport>"#;
        let error = decode_terrain(report, "https://x").unwrap_err().to_string();
        assert!(error.contains("no terrain model"), "{error}");
        let error = decode_orthophoto(report, "https://x", (1, 1))
            .unwrap_err()
            .to_string();
        assert!(error.contains("no orthophoto"), "{error}");
    }

    fn png(width: u32, height: u32, pixel: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba(pixel));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .unwrap();
        bytes
    }

    #[test]
    fn an_image_of_the_wrong_size_is_refused() {
        let bytes = png(4, 4, [10, 20, 30, 255]);
        assert!(decode_orthophoto(&bytes, "https://x", (4, 4)).is_ok());
        let error = decode_orthophoto(&bytes, "https://x", (5, 4))
            .unwrap_err()
            .to_string();
        assert!(error.contains("4 × 4 pixels instead of 5 × 4"), "{error}");
    }

    #[test]
    fn a_colour_is_read_between_pixels_and_a_transparent_corner_is_no_colour() {
        let mut image = image::RgbaImage::from_pixel(2, 1, image::Rgba([0, 0, 0, 255]));
        image.put_pixel(1, 0, image::Rgba([200, 100, 50, 255]));
        let origin = (0.0, 0.2);
        // The centre of the left pixel, of the right one, and half way between them.
        assert_eq!(colour_at(&image, origin, 0.1, 0.1), Some([0, 0, 0]));
        assert_eq!(colour_at(&image, origin, 0.3, 0.1), Some([200, 100, 50]));
        assert_eq!(colour_at(&image, origin, 0.2, 0.1), Some([100, 50, 25]));
        // Outside the image.
        assert_eq!(colour_at(&image, origin, 0.5, 0.1), None);
        let nothing = image::RgbaImage::from_pixel(2, 2, image::Rgba([9, 9, 9, 0]));
        assert_eq!(colour_at(&nothing, origin, 0.2, 0.1), None);
    }
}
