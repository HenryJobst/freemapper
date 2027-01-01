// SPDX-License-Identifier: AGPL-3.0-or-later

//! Permit sources that are shapefiles in a zip for a whole state (ADR 0131), and the reading
//! they share with the forest sources of North Rhine-Westphalia (ADR 0124): the zip is
//! downloaded (50 MB at most), its `.shp` and `.dbf` read, the records whose box meets the map
//! box kept and turned into GeoJSON features as longitude, latitude with only the fields their
//! reading needs. A table without a `.cpg` in Latin-1 keeps its umlauts (the shapefile reader
//! falls back to it).
//!
//! The engine hands these sources the shared download cache (ADR 0132): a zip is kept there,
//! named by the date the server gives for it, and downloaded again only when the server has a
//! newer one. A server that cannot be asked leaves the cached copy in use.

use std::path::Path;

use freemapper_adapter_api::permits::{DeclaredWfs, PermitFinding, PermitSource, PermitSourceInfo};
use freemapper_sources::shape_zip::{cached_shape_records, record_feature, shape_records};
use freemapper_sources::shapefile::ShapeRecord;
use geo_types::Rect;
use serde_json::Value;

use crate::crs::Crs;
use crate::fetch::{CacheDir, FetchError, Fetcher};
use crate::wfs_permits::{Reading, finding, kept, kept_all, reading, stored, wording};

/// A shapefile of a state read by one [`Reading`], as the table sources of WFS are.
pub struct ShapeTableSource {
    info: PermitSourceInfo,
    url: &'static str,
    crs: Crs,
    reading: Reading,
}

/// The source a manifest declares as `[[permits.shapefile]]` (issue #273): the zip, its CRS and
/// its one layer with the reading it names. The validator holds a declaration to one layer and
/// to a CRS of Germany, so a declaration that does not is a mistake of the program.
pub(crate) fn declared_shape_source(declared: &DeclaredWfs) -> Box<dyn PermitSource> {
    let layer = &declared.layers[0];
    Box::new(ShapeTableSource {
        info: PermitSourceInfo {
            key: kept(&declared.key),
            label: wording(&declared.label),
            what: wording(&declared.what),
            credit: kept(&declared.credit),
            note: declared.note.as_deref().map(kept),
            sampled: false,
            gaps: declared.gaps.as_ref().map(wording),
            layers: kept_all(vec![kept(&layer.key)]),
            sections: kept_all(declared.sections.clone()),
            offices: None,
        },
        url: kept(&declared.url),
        crs: declared
            .native_crs
            .and_then(Crs::from_epsg)
            .unwrap_or(Crs::Utm32),
        reading: reading(&layer.reading),
    })
}

impl PermitSource for ShapeTableSource {
    fn info(&self) -> &PermitSourceInfo {
        &self.info
    }

    fn fetch(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let records = shape_records(fetcher, self.url, self.crs, bbox, part)?;
        Ok(vec![self.features(&records)])
    }

    fn fetch_cached(
        &self,
        fetcher: &dyn Fetcher,
        bbox: &Rect<f64>,
        part: &Path,
        cache: &CacheDir,
    ) -> Result<Vec<Vec<Value>>, FetchError> {
        let records = cached_shape_records(fetcher, self.url, self.crs, bbox, part, cache)?;
        Ok(vec![self.features(&records)])
    }

    fn findings(&self, layer: &str, features: &[Value]) -> Vec<PermitFinding> {
        if layer != self.info.layers[0] {
            return Vec::new();
        }
        features
            .iter()
            .filter_map(|f| finding(self.reading, f))
            .collect()
    }
}

impl ShapeTableSource {
    /// The records as stored features.
    fn features(&self, records: &[ShapeRecord]) -> Vec<Value> {
        let kept = self.reading.kept();
        records
            .iter()
            .filter_map(|r| record_feature(r, &kept, self.crs))
            .filter_map(|f| stored(&f, self.reading))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crs::ProjectedPoint;
    use crate::fetch::test_support::MapFetcher;
    use freemapper_adapter_api::permits::FindingKind;
    use freemapper_sources::shape_zip::current_zip;
    use freemapper_sources::shapefile::test_support::{Entry, shape_files};
    use geo_types::Coord;
    use std::io::{Read as _, Write as _};

    /// A zip of the files of `records`.
    fn zip_of(records: &[Entry<'_>]) -> Vec<u8> {
        let (shp, dbf) = shape_files(records);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in [("wsg.shp", shp), ("wsg.dbf", dbf)] {
            zip.start_file(name, options).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// A square of 200 m at the south-west corner `(e, n)`.
    fn square(e: f64, n: f64) -> Vec<[f64; 2]> {
        vec![
            [e, n],
            [e, n + 200.0],
            [e + 200.0, n + 200.0],
            [e + 200.0, n],
            [e, n],
        ]
    }

    /// The source `key` of the manifest `text` of the adapter `id`.
    fn declared(id: &str, text: &str, key: &str) -> Box<dyn PermitSource> {
        freemapper_manifest::parse(text, std::path::Path::new(id))
            .unwrap()
            .permits
            .iter()
            .find(|w| w.key == key)
            .map(crate::wfs_permits::declared_source)
            .unwrap()
    }

    /// The box around 1 km of `crs` at `(e, n)` in WGS 84.
    fn around(crs: Crs, e: f64, n: f64) -> Rect<f64> {
        let corner = |e, n| {
            let p = crs
                .inverse(ProjectedPoint {
                    easting: e,
                    northing: n,
                })
                .unwrap();
            Coord { x: p.lon, y: p.lat }
        };
        Rect::new(corner(e - 500.0, n - 500.0), corner(e + 500.0, n + 500.0))
    }

    fn fetch(source: &dyn PermitSource, url: &str, zip: Vec<u8>, bbox: &Rect<f64>) -> Vec<Value> {
        let fetcher = MapFetcher::default();
        fetcher.insert(url, zip);
        let part = tempfile::tempdir().unwrap();
        let mut layers = source
            .fetch(&fetcher, bbox, &part.path().join("x.part"))
            .unwrap();
        assert_eq!(layers.len(), 1);
        layers.remove(0)
    }

    /// Brandenburg's zones keep their name, zone and ordinance, nothing else; a zone far from
    /// the map is not kept.
    #[test]
    fn brandenburg_water_zones_from_the_shapefile() {
        let near = [
            ("KLARNAME", "Beispielhausen"),
            ("SCHUTZZONE", "Zone II"),
            ("FUNDSTELLE", "GVBl.II/08, [Nr. 1], S.1"),
            ("DURCH", "Ministerium"),
            ("LANDKREIS", "Musterkreis"),
        ];
        let far = [("KLARNAME", "Fernab"), ("SCHUTZZONE", "Zone III")];
        let zip = zip_of(&[
            (&near, &[square(390_000.0, 5_800_000.0)]),
            (&far, &[square(450_000.0, 5_900_000.0)]),
        ]);
        let source = declared(
            "brandenburg",
            include_str!("../manifests/brandenburg/manifest.toml"),
            "wasserschutzgebiete",
        );
        let features = fetch(
            source.as_ref(),
            "https://data.geobasis-bb.de/geofachdaten/Wasser/Gewaesserbewirtschaftung/wsg.zip",
            zip,
            &around(Crs::Utm33, 390_100.0, 5_800_100.0),
        );
        assert_eq!(features.len(), 1, "{features:?}");
        let keys: Vec<&String> = features[0]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .collect();
        assert_eq!(keys, ["FUNDSTELLE", "KLARNAME", "SCHUTZZONE"]);
        assert_eq!(
            source.findings("wasserschutzgebiete", &features)[0].kind,
            FindingKind::WaterProtection {
                name: Some("Beispielhausen".into()),
                zone: Some("Zone II".into()),
                citation: Some("GVBl.II/08, [Nr. 1], S.1".into()),
                authority: None,
            }
        );
    }

    /// NRW's table is Latin-1 without a `.cpg`; a planned zone says so.
    #[test]
    fn nrw_water_zones_keep_umlauts_and_mark_planned_ones() {
        let set = [
            ("name", "D\u{fc}sterm\u{fc}hle"),
            ("wsg_zone", "1"),
            ("areastatus", "F"),
        ];
        let planned = [
            ("name", "Genkeltalsperre"),
            ("wsg_zone", "3B"),
            ("areastatus", "P"),
        ];
        let mut zip = zip_of(&[
            (&set, &[square(365_000.0, 5_617_000.0)]),
            (&planned, &[square(365_300.0, 5_617_000.0)]),
        ]);
        // The test tables are UTF-8; write the umlauts as the state does, one Latin-1 byte.
        let utf8 = "D\u{fc}sterm\u{fc}hle".as_bytes().to_vec();
        let latin1: Vec<u8> = "D\u{fc}sterm\u{fc}hle".chars().map(|c| c as u8).collect();
        zip = rezip_replacing(&zip, &utf8, &latin1);
        let source = declared(
            "nordrheinwestfalen",
            include_str!("../manifests/nordrheinwestfalen/manifest.toml"),
            "wasserschutzgebiete",
        );
        let features = fetch(
            source.as_ref(),
            "https://www.opengeodata.nrw.de/produkte/umwelt_klima/wasser/trinkwasser/wasserschutzgebiete/Wasserschutzgebiete-NRW_EPSG25832_Shape.zip",
            zip,
            &around(Crs::Utm32, 365_200.0, 5_617_100.0),
        );
        let kinds: Vec<FindingKind> = source
            .findings("wasserschutzgebiete", &features)
            .into_iter()
            .map(|f| f.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                FindingKind::WaterProtection {
                    name: Some("D\u{fc}sterm\u{fc}hle".into()),
                    zone: Some("Schutzzone 1".into()),
                    citation: None,
                    authority: None,
                },
                FindingKind::WaterProtection {
                    name: Some("Genkeltalsperre".into()),
                    zone: Some("Schutzzone 3B (geplant)".into()),
                    citation: None,
                    authority: None,
                },
            ]
        );
    }

    /// The zip with `from` replaced by `to` in its `.dbf` (padded with spaces to the width).
    fn rezip_replacing(zip: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
        let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            let name = file.name().unwrap().to_string();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            if name.ends_with(".dbf") {
                let at = bytes.windows(from.len()).position(|w| w == from).unwrap();
                let mut padded = to.to_vec();
                padded.resize(from.len(), b' ');
                bytes[at..at + from.len()].copy_from_slice(&padded);
            }
            out.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(&bytes).unwrap();
        }
        out.finish().unwrap().into_inner()
    }

    /// The cache (ADR 0132): the first fetch downloads and keeps the zip by the server's
    /// date; the same date asks only for the date; a newer one downloads and drops the older
    /// copy; a server that cannot be asked leaves the copy in use.
    #[test]
    fn statewide_zips_are_kept_in_the_cache() {
        let url =
            "https://data.geobasis-bb.de/geofachdaten/Wasser/Gewaesserbewirtschaftung/wsg.zip";
        let zone = [("KLARNAME", "Beispielhausen"), ("SCHUTZZONE", "Zone III")];
        let zip = zip_of(&[(&zone, &[square(390_000.0, 5_800_000.0)])]);
        let source = declared(
            "brandenburg",
            include_str!("../manifests/brandenburg/manifest.toml"),
            "wasserschutzgebiete",
        );
        let root = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(root.path().to_path_buf());
        let part = root.path().join("x.part");
        let bbox = around(Crs::Utm33, 390_100.0, 5_800_100.0);
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 10, d).unwrap();
        let copies = || {
            let mut names: Vec<String> = std::fs::read_dir(cache.provider_dir("permits"))
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        let fetcher = MapFetcher::default();
        fetcher.insert(url, zip.clone());
        fetcher.set_modified(url, day(5));
        let first = source.fetch_cached(&fetcher, &bbox, &part, &cache).unwrap();
        assert_eq!(first[0].len(), 1);
        assert_eq!(copies(), ["data_geobasis-bb_de-wsg-20261005.zip"]);
        let asked = fetcher.calls.get();

        // The same date: only the date is asked.
        let again = source.fetch_cached(&fetcher, &bbox, &part, &cache).unwrap();
        assert_eq!(again, first);
        assert_eq!(fetcher.calls.get(), asked + 1);

        // A newer file: downloaded, the older copy goes.
        fetcher.set_modified(url, day(12));
        source.fetch_cached(&fetcher, &bbox, &part, &cache).unwrap();
        assert_eq!(copies(), ["data_geobasis-bb_de-wsg-20261012.zip"]);

        // The server down: the copy is used.
        let down = MapFetcher::default();
        down.failing.borrow_mut().push(url.to_string());
        let cached = source.fetch_cached(&down, &bbox, &part, &cache).unwrap();
        assert_eq!(cached, first);

        // Without a copy, a server that is down is an error.
        let empty = tempfile::tempdir().unwrap();
        let nothing = CacheDir::new(empty.path().to_path_buf());
        assert!(source.fetch_cached(&down, &bbox, &part, &nothing).is_err());
    }

    /// A server that gives no date: the undated copy serves for a week.
    #[test]
    fn an_undated_zip_is_kept_for_a_week() {
        let url =
            "https://data.geobasis-bb.de/geofachdaten/Wasser/Gewaesserbewirtschaftung/wsg.zip";
        let zone = [("KLARNAME", "Beispielhausen"), ("SCHUTZZONE", "Zone III")];
        let fetcher = MapFetcher::default();
        fetcher.insert(url, zip_of(&[(&zone, &[square(390_000.0, 5_800_000.0)])]));
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("permits");
        let part = root.path().join("x.part");
        current_zip(&fetcher, url, &part, &dir).unwrap();
        let asked = fetcher.calls.get();
        current_zip(&fetcher, url, &part, &dir).unwrap();
        assert_eq!(fetcher.calls.get(), asked + 1, "only the date is asked");
        assert!(dir.join("data_geobasis-bb_de-wsg-undated.zip").exists());
    }

    #[test]
    fn a_download_that_is_no_zip_is_an_error() {
        let fetcher = MapFetcher::default();
        let url =
            "https://data.geobasis-bb.de/geofachdaten/Wasser/Gewaesserbewirtschaftung/wsg.zip";
        fetcher.insert(url, b"<html>moved</html>".to_vec());
        let part = tempfile::tempdir().unwrap();
        let err = shape_records(
            &fetcher,
            url,
            Crs::Utm33,
            &around(Crs::Utm33, 390_100.0, 5_800_100.0),
            &part.path().join("x.part"),
        )
        .unwrap_err();
        assert!(
            matches!(&err, FetchError::Http { url: u, .. } if u == url),
            "{err:?}"
        );
    }
}
