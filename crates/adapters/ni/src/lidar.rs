// SPDX-License-Identifier: AGPL-3.0-or-later

//! The LiDAR of OpenDataNI (ADR 0248, stage 2): 1 m terrain and surface models as ESRI ASCII
//! grids in the Irish Grid, one member of a large ZIP per tile. `scripts/ni-lidar-index.py`
//! lists them from the central directories of the ZIPs; a map reads the members it needs by
//! byte ranges and keeps them in the cache.

use std::path::{Path, PathBuf};

use freemapper_adapter_api::error::FetchError;
use freemapper_adapter_api::fetch::{FetchMode, Fetcher};
use freemapper_georef::crs::BoundingBox;
use freemapper_sources::asc::read_asc;
use freemapper_sources::raster::Raster;
use freemapper_sources::zip_range::{Member, cached_member, refused};

/// The index as `scripts/ni-lidar-index.py` writes it: a gzip'd CSV.
const EMBEDDED: &[u8] = include_bytes!("../data/lidar-index.csv.gz");
/// The CSV of the index unpacked; more is refused.
const MAX_INDEX_BYTES: usize = 4 << 20;

/// What a tile holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The ground (DTM).
    Terrain,
    /// The ground with trees and buildings on it (DSM).
    Surface,
}

impl Kind {
    fn letter(self) -> char {
        match self {
            Self::Terrain => 'T',
            Self::Surface => 'S',
        }
    }
}

/// One ZIP of a survey.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Survey {
    pub year: u16,
    /// The factor from the numbers of the grids to metres (the surveys of 2012 give millimetres).
    scale: f32,
    pub url: String,
}

impl Survey {
    /// The name of the ZIP without `.zip`, as the cache folder and the estimate name it.
    pub fn name(&self) -> String {
        let file = self.url.rsplit('/').next().unwrap_or_default();
        safe(file.strip_suffix(".zip").unwrap_or(file))
    }
}

/// One grid of a survey.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tile {
    pub survey: usize,
    pub kind: Kind,
    local_header: u64,
    pub packed: u64,
    unpacked: u64,
    method: u16,
    crc: u32,
    west: f64,
    south: f64,
    columns: u32,
    rows: u32,
    cell: f64,
    pub name: String,
}

impl Tile {
    /// Where the tile lies in the Irish Grid.
    pub fn bounds(&self) -> BoundingBox {
        BoundingBox {
            min_e: self.west,
            min_n: self.south,
            max_e: self.west + f64::from(self.columns) * self.cell,
            max_n: self.south + f64::from(self.rows) * self.cell,
        }
    }

    /// The file the tile is kept in below the cache folder of the provider.
    pub fn cache_file(&self, dir: &Path, survey: &Survey) -> PathBuf {
        dir.join("lidar").join(survey.name()).join(format!(
            "{}-{}.asc",
            safe(&self.name),
            self.kind.letter()
        ))
    }
}

/// A name from the server as a file name: letters, digits and `-`, everything else `_`.
fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// The surveys and their tiles.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Index {
    pub surveys: Vec<Survey>,
    pub tiles: Vec<Tile>,
}

impl Index {
    /// The index that ships with the program.
    pub fn embedded() -> Self {
        let text = gunzip(EMBEDDED).expect("embedded LiDAR index");
        Self::parse(&text).expect("embedded LiDAR index")
    }

    /// Reads the CSV of the index; `#` starts a comment line.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut index = Self::default();
        for (number, line) in text.lines().enumerate() {
            let bad = |what: &str| format!("line {}: {what}", number + 1);
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split(',').collect();
            if fields[0] == "Z" {
                let [_, id, year, scale, url] = fields[..] else {
                    return Err(bad("a survey has five fields"));
                };
                if id.parse() != Ok(index.surveys.len()) {
                    return Err(bad("the surveys are not numbered in order"));
                }
                index.surveys.push(Survey {
                    year: year.parse().map_err(|_| bad("no year"))?,
                    scale: scale
                        .parse()
                        .ok()
                        .filter(|s: &f32| *s > 0.0)
                        .ok_or_else(|| bad("no scale"))?,
                    url: url.to_string(),
                });
                continue;
            }
            let [
                survey,
                kind,
                local_header,
                packed,
                unpacked,
                method,
                crc,
                west,
                south,
                columns,
                rows,
                cell,
                name,
            ] = fields[..]
            else {
                return Err(bad("a tile has thirteen fields"));
            };
            let number = |text: &str| text.parse::<u64>().map_err(|_| bad("not a number"));
            let float = |text: &str| {
                text.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| bad("not a number"))
            };
            let count = |text: &str| {
                text.parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| bad("no count"))
            };
            let survey = number(survey)? as usize;
            if survey >= index.surveys.len() {
                return Err(bad("an unknown survey"));
            }
            index.tiles.push(Tile {
                survey,
                kind: match kind {
                    "T" => Kind::Terrain,
                    "S" => Kind::Surface,
                    _ => return Err(bad("no kind")),
                },
                local_header: number(local_header)?,
                packed: number(packed)?,
                unpacked: number(unpacked)?,
                method: method.parse().map_err(|_| bad("no method"))?,
                crc: u32::from_str_radix(crc, 16).map_err(|_| bad("no CRC"))?,
                west: float(west)?,
                south: float(south)?,
                columns: count(columns)?,
                rows: count(rows)?,
                cell: float(cell).and_then(|c| {
                    if c > 0.0 {
                        Ok(c)
                    } else {
                        Err(bad("no cell size"))
                    }
                })?,
                name: name.to_string(),
            });
        }
        Ok(index)
    }

    /// The tiles of `kind` that overlap `bounds` (Irish Grid), the newest survey first; tiles of
    /// one year keep the order of the index.
    pub fn touching(&self, bounds: &BoundingBox, kind: Kind) -> Vec<&Tile> {
        let mut tiles: Vec<&Tile> = self
            .tiles
            .iter()
            .filter(|t| t.kind == kind && overlaps(&t.bounds(), bounds))
            .collect();
        tiles.sort_by_key(|t| std::cmp::Reverse(self.surveys[t.survey].year));
        tiles
    }

    /// The heights of `tile` in metres, from the cache or (online) by two byte ranges of its
    /// ZIP; `NaN` where the grid has none.
    pub fn read(
        &self,
        fetcher: &dyn Fetcher,
        mode: FetchMode,
        dir: &Path,
        tile: &Tile,
    ) -> Result<Raster<f32>, FetchError> {
        let survey = &self.surveys[tile.survey];
        let url = survey.url.as_str();
        let member = Member::new(
            tile.name.clone(),
            tile.method,
            (tile.packed, tile.unpacked),
            tile.crc,
            tile.local_header,
        );
        let file = tile.cache_file(dir, survey);
        let bytes = cached_member(fetcher, mode, url, &member, &file, || {
            FetchError::NotStored {
                label: format!("LiDAR tile {}", tile.name),
                path: file.clone(),
            }
        })?;
        let mut raster =
            read_asc(&bytes).map_err(|e| refused(url, format!("{}: {e}", tile.name)))?;
        let grid = raster.grid;
        let expected = tile.bounds();
        if grid.width != tile.columns
            || grid.height != tile.rows
            || grid.pixel_size != tile.cell
            || grid.west != expected.min_e
            || grid.north != expected.max_n
        {
            return Err(refused(
                url,
                format!("{}: the grid does not lie where the index says", tile.name),
            ));
        }
        for z in &mut raster.data {
            *z *= survey.scale;
        }
        Ok(raster)
    }
}

fn overlaps(a: &BoundingBox, b: &BoundingBox) -> bool {
    a.min_e < b.max_e && b.min_e < a.max_e && a.min_n < b.max_n && b.min_n < a.max_n
}

/// The content of a gzip file without a file name or other optional fields, as Python's
/// `gzip` writes it with `filename=""`.
fn gunzip(bytes: &[u8]) -> Result<String, String> {
    let [0x1f, 0x8b, 8, 0, ..] = bytes else {
        return Err("not a plain gzip file".into());
    };
    let deflated = bytes.get(10..).ok_or("a cut gzip file")?;
    let text = miniz_oxide::inflate::decompress_to_vec_with_limit(deflated, MAX_INDEX_BYTES)
        .map_err(|e| format!("{:?}", e.status))?;
    String::from_utf8(text).map_err(|e| e.to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use freemapper_adapter_api::fetch::ByteRange;
    use freemapper_adapter_api::policy::UrlPolicy;
    use freemapper_adapter_api::testing::MapFetcher;
    use std::cell::RefCell;
    use std::io::{Cursor, Read, Write};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    pub(crate) const ZIP_URL: &str = "https://lidar.example/survey_15_03_2010.zip";

    /// A ZIP of `members` (name, text, deflated) and the index lines of its grids, of survey 0.
    pub(crate) fn survey_zip(members: &[(&str, &str, bool)]) -> (Vec<u8>, Vec<String>) {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text, deflate) in members {
            let method = if *deflate {
                zip::CompressionMethod::Deflated
            } else {
                zip::CompressionMethod::Stored
            };
            writer
                .start_file(
                    *name,
                    SimpleFileOptions::default().compression_method(method),
                )
                .unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        let bytes = writer.finish().unwrap().into_inner();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes.clone())).unwrap();
        let mut lines = Vec::new();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).unwrap();
            let mut text = String::new();
            let (header_start, packed, size, crc) = (
                file.header_start(),
                file.compressed_size(),
                file.size(),
                file.crc32(),
            );
            let name = file.name().unwrap().to_string();
            let method = if file.compression() == zip::CompressionMethod::Deflated {
                8
            } else {
                0
            };
            file.read_to_string(&mut text).unwrap();
            // A member that is no grid lies at the origin, one cell of a metre.
            let header = read_asc(text.as_bytes()).map_or(
                freemapper_sources::raster::GridSpec {
                    west: 0.0,
                    north: 1.0,
                    pixel_size: 1.0,
                    width: 1,
                    height: 1,
                },
                |r| r.grid,
            );
            let kind = if name.contains("DSM") { 'S' } else { 'T' };
            let stem = name.rsplit('/').next().unwrap().trim_end_matches(".asc");
            lines.push(format!(
                "0,{kind},{header_start},{packed},{size},{method},{crc:08x},{},{},{},{},{},{stem}",
                header.west,
                header.north - f64::from(header.height) * header.pixel_size,
                header.width,
                header.height,
                header.pixel_size
            ));
        }
        (bytes, lines)
    }

    /// An ESRI ASCII grid of `columns` × `rows` cells of `cell` metres from (`west`, `south`),
    /// each holding `z(column, row)` (rows from the north), `-9999` where it is `None`.
    pub(crate) fn grid(
        (west, south): (f64, f64),
        (columns, rows): (u32, u32),
        cell: f64,
        z: impl Fn(u32, u32) -> Option<f64>,
    ) -> String {
        let mut text = format!(
            "ncols {columns}\nnrows {rows}\nxllcorner {west}\nyllcorner {south}\ncellsize {cell}\nNODATA_value -9999\n"
        );
        for row in 0..rows {
            let line: Vec<String> = (0..columns)
                .map(|c| z(c, row).map_or("-9999".into(), |v| format!("{v}")))
                .collect();
            text += &line.join(" ");
            text += "\n";
        }
        text
    }

    fn index(scale: &str, lines: &[String]) -> Index {
        let text = format!("# test\nZ,0,2010,{scale},{ZIP_URL}\n{}\n", lines.join("\n"));
        Index::parse(&text).unwrap()
    }

    /// A server that answers byte ranges of the files of `inner` and records them; a whole file
    /// is asked for through `inner`.
    #[derive(Default)]
    pub(crate) struct Ranges {
        pub inner: MapFetcher,
        pub asked: RefCell<Vec<(String, ByteRange)>>,
    }

    impl Fetcher for Ranges {
        fn get(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.inner.get(url)
        }

        fn get_range(&self, url: &str, range: ByteRange) -> Result<Vec<u8>, FetchError> {
            self.asked.borrow_mut().push((url.to_string(), range));
            let responses = self.inner.responses.borrow();
            let bytes = responses
                .get(url)
                .ok_or_else(|| FetchError::NotFound(url.to_string()))?;
            let ByteRange::From { start, len } = range else {
                panic!("a range from the end: {range:?}");
            };
            let end = (start + len).min(bytes.len() as u64) as usize;
            Ok(bytes[(start as usize).min(end)..end].to_vec())
        }
    }

    pub(crate) fn served(bytes: Vec<u8>) -> Ranges {
        let fetcher = Ranges::default();
        fetcher.inner.insert(ZIP_URL, bytes);
        fetcher
    }

    #[test]
    fn the_embedded_index_holds_every_survey_and_lies_in_the_province() {
        let index = Index::embedded();
        assert!(index.surveys.len() > 60, "{}", index.surveys.len());
        assert!(index.tiles.len() > 3000, "{}", index.tiles.len());
        let policy = UrlPolicy::new(
            toml::from_str::<toml::Value>(crate::SOURCES_TOML).unwrap()["net"]["hosts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|h| h.as_str().unwrap()),
        )
        .unwrap();
        for survey in &index.surveys {
            assert!(policy.check_url(&survey.url).is_ok(), "{}", survey.url);
            assert!((2004..=2017).contains(&survey.year), "{survey:?}");
        }
        for tile in &index.tiles {
            let b = tile.bounds();
            // The 50 m lattice of the province, in the Irish Grid.
            assert!(
                b.min_e >= 180_000.0 && b.max_e <= 370_000.0,
                "{}: {b:?}",
                tile.name
            );
            assert!(
                b.min_n >= 305_000.0 && b.max_n <= 460_000.0,
                "{}: {b:?}",
                tile.name
            );
            assert!(tile.cell <= 1.0, "{}", tile.name);
        }
        assert!(index.tiles.iter().any(|t| t.kind == Kind::Surface));
    }

    #[test]
    fn a_gzip_file_must_be_plain() {
        assert!(gunzip(EMBEDDED).is_ok());
        let mut named = EMBEDDED.to_vec();
        named[3] = 8;
        assert!(gunzip(&named).is_err());
        assert!(gunzip(&EMBEDDED[..9]).is_err());
        assert!(gunzip(b"plain text").is_err());
        assert!(gunzip(&EMBEDDED[..200]).is_err(), "cut off");
    }

    #[test]
    fn the_index_is_read_and_broken_lines_are_refused_with_their_number() {
        let text = "# built\nZ,0,2010,0.001,https://a.example/x.zip\n\
                    0,S,10,20,30,8,0000ff01,1000,2000,3,4,0.5,A1\n";
        let index = Index::parse(text).unwrap();
        assert_eq!(
            index.surveys,
            [Survey {
                year: 2010,
                scale: 0.001,
                url: "https://a.example/x.zip".into()
            }]
        );
        let tile = &index.tiles[0];
        assert_eq!(
            (
                tile.survey,
                tile.kind,
                tile.local_header,
                tile.packed,
                tile.unpacked
            ),
            (0, Kind::Surface, 10, 20, 30)
        );
        assert_eq!(
            (tile.method, tile.crc, tile.name.as_str()),
            (8, 0xff01, "A1")
        );
        assert_eq!(
            tile.bounds(),
            BoundingBox {
                min_e: 1000.0,
                min_n: 2000.0,
                max_e: 1001.5,
                max_n: 2002.0
            }
        );
        let survey = "Z,0,2010,1,https://a.example/x.zip\n";
        let tile = "0,T,10,20,30,8,ff,1000,2000,3,4,1,A1";
        for (text, line) in [
            ("Z,0,2010,1\n".to_string(), 1),
            ("Z,1,2010,1,u\n".into(), 1),
            ("Z,0,year,1,u\n".into(), 1),
            ("Z,0,2010,0,u\n".into(), 1),
            ("Z,0,2010,-1,u\n".into(), 1),
            (format!("{survey}{tile},extra\n"), 2),
            (format!("{survey}{}\n", tile.replacen("0,T", "1,T", 1)), 2),
            (format!("{survey}{}\n", tile.replace(",T,", ",X,")), 2),
            (format!("{survey}{}\n", tile.replace(",ff,", ",gg,")), 2),
            (format!("{survey}{}\n", tile.replace(",8,", ",x,")), 2),
            (format!("{survey}{}\n", tile.replace(",10,", ",-1,")), 2),
            (format!("{survey}{}\n", tile.replace(",1000,", ",inf,")), 2),
            (format!("{survey}{}\n", tile.replace(",3,", ",0,")), 2),
            (format!("{survey}{}\n", tile.replace(",1,A1", ",0,A1")), 2),
            (format!("{survey}{}\n", tile.replace(",1,A1", ",-1,A1")), 2),
        ] {
            let error = Index::parse(&text).unwrap_err();
            assert!(
                error.starts_with(&format!("line {line}:")),
                "{text:?}: {error}"
            );
        }
    }

    #[test]
    fn the_tiles_under_an_area_come_newest_first() {
        let text = "Z,0,2004,1,https://a.example/old.zip\nZ,1,2014,1,https://a.example/new.zip\n\
                    0,T,0,1,1,8,0,1000,2000,1000,1000,1,OLD\n\
                    1,T,0,1,1,8,0,1000,2000,1000,1000,1,NEW\n\
                    1,S,0,1,1,8,0,1000,2000,1000,1000,1,NEWS\n\
                    1,T,0,1,1,8,0,2000,2000,1000,1000,1,EAST\n";
        let index = Index::parse(text).unwrap();
        let names = |b: BoundingBox, kind| {
            index
                .touching(&b, kind)
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
        };
        let area = |min_e, max_e| BoundingBox {
            min_e,
            min_n: 2_500.0,
            max_e,
            max_n: 2_600.0,
        };
        assert_eq!(names(area(1_500.0, 1_600.0), Kind::Terrain), ["NEW", "OLD"]);
        assert_eq!(
            names(area(1_500.0, 2_500.0), Kind::Terrain),
            ["NEW", "EAST", "OLD"]
        );
        assert_eq!(names(area(1_500.0, 1_600.0), Kind::Surface), ["NEWS"]);
        // Touching an edge is no overlap.
        assert_eq!(
            names(area(3_000.0, 3_100.0), Kind::Terrain),
            Vec::<&str>::new()
        );
        assert_eq!(
            names(area(900.0, 1_000.0), Kind::Terrain),
            Vec::<&str>::new()
        );
        let below = BoundingBox {
            min_e: 1_500.0,
            min_n: 1_000.0,
            max_e: 1_600.0,
            max_n: 2_000.0,
        };
        assert!(index.touching(&below, Kind::Terrain).is_empty());
        let above = BoundingBox {
            min_n: 3_000.0,
            max_n: 3_100.0,
            ..below
        };
        assert!(index.touching(&above, Kind::Terrain).is_empty());
    }

    #[test]
    fn a_tile_is_read_by_range_in_metres_and_kept_in_the_cache() {
        let text = grid((1_000.0, 2_000.0), (3, 2), 1.0, |c, r| {
            (c != 1 || r != 0).then_some(f64::from(c * 1000 + r * 10))
        });
        let (bytes, lines) = survey_zip(&[
            (
                "S/DTM_1m/notes.txt.asc",
                &grid((0.0, 0.0), (1, 1), 1.0, |_, _| Some(1.0)),
                false,
            ),
            ("S/DTM_1m/A1.asc", &text, true),
        ]);
        let index = index("0.001", &lines);
        let fetcher = served(bytes);
        let scratch = tempfile::tempdir().unwrap();
        let tile = &index.tiles[1];
        let raster = index
            .read(&fetcher, FetchMode::Online, scratch.path(), tile)
            .unwrap();
        assert_eq!((raster.grid.west, raster.grid.north), (1_000.0, 2_002.0));
        assert_eq!(raster.get(0, 0), 0.0);
        assert!(raster.get(1, 0).is_nan());
        assert!((raster.get(2, 1) - 2.01).abs() < 1e-6);
        // Two ranges: the local header and the data; never the whole ZIP.
        assert_eq!(fetcher.asked.borrow().len(), 2);
        assert!(fetcher.inner.log.borrow().is_empty());
        let file = scratch.path().join("lidar/survey_15_03_2010/A1-T.asc");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        let again = index
            .read(&fetcher, FetchMode::Offline, scratch.path(), tile)
            .unwrap();
        assert_eq!(again.data.len(), 6);
        assert_eq!(fetcher.asked.borrow().len(), 2);
        // Offline a tile that is not cached is not stored.
        let other = &index.tiles[0];
        let result = index.read(&fetcher, FetchMode::Offline, scratch.path(), other);
        assert!(
            matches!(result, Err(FetchError::NotStored { .. })),
            "{result:?}"
        );
    }

    #[test]
    fn a_tile_that_does_not_lie_where_the_index_says_is_refused() {
        let text = grid((1_000.0, 2_000.0), (2, 2), 1.0, |_, _| Some(5.0));
        let (bytes, lines) = survey_zip(&[("DTM/A1.asc", &text, true)]);
        let fetcher = served(bytes);
        let scratch = tempfile::tempdir().unwrap();
        let good = index("1", &lines);
        assert!(
            good.read(&fetcher, FetchMode::Online, scratch.path(), &good.tiles[0])
                .is_ok()
        );
        let fields: Vec<&str> = lines[0].split(',').collect();
        for (at, value) in [(7, "1001"), (8, "1999"), (9, "3"), (10, "1"), (11, "0.5")] {
            let mut changed = fields.clone();
            changed[at] = value;
            let index = index("1", &[changed.join(",")]);
            let scratch = tempfile::tempdir().unwrap();
            let result = index.read(&fetcher, FetchMode::Online, scratch.path(), &index.tiles[0]);
            assert!(
                matches!(&result, Err(FetchError::Http { message, .. }) if message.contains("where the index says")),
                "{at}: {result:?}"
            );
        }
    }

    #[test]
    fn a_member_that_is_no_grid_is_refused() {
        let (bytes, mut lines) = survey_zip(&[(
            "DTM/A1.asc",
            &grid((0.0, 0.0), (1, 1), 1.0, |_, _| Some(1.0)),
            true,
        )]);
        let mut fields: Vec<String> = lines.remove(0).split(',').map(str::to_string).collect();
        // The same member with another CRC: the download is damaged.
        fields[6] = "00000000".into();
        let damaged = index("1", &[fields.join(",")]);
        let scratch = tempfile::tempdir().unwrap();
        let result = damaged.read(
            &served(bytes),
            FetchMode::Online,
            scratch.path(),
            &damaged.tiles[0],
        );
        assert!(
            matches!(&result, Err(FetchError::Http { message, .. }) if message.contains("CRC")),
            "{result:?}"
        );
        // A member that is no grid of heights.
        let (bytes, lines) = survey_zip(&[(
            "DTM/A1.asc",
            "ncols 2\nnrows 1\nxllcorner 0\nyllcorner 0\ncellsize 1\n1 x\n",
            true,
        )]);
        let index = index("1", &lines);
        let result = index.read(
            &served(bytes),
            FetchMode::Online,
            scratch.path(),
            &index.tiles[0],
        );
        assert!(
            matches!(&result, Err(FetchError::Http { message, .. }) if message.starts_with("A1: ")),
            "{result:?}"
        );
    }

    #[test]
    fn the_cache_file_is_named_after_the_survey_and_the_tile_alone() {
        let survey = Survey {
            year: 2017,
            scale: 1.0,
            url: "https://h.example/dfi/Lough%20Neagh%20North%20East_DSM_DTM.zip".into(),
        };
        assert_eq!(survey.name(), "Lough_20Neagh_20North_20East_DSM_DTM");
        let mut tile = Index::parse("Z,0,2017,1,u\n0,S,0,1,1,8,0,1,1,1,1,1,../x y")
            .unwrap()
            .tiles
            .remove(0);
        assert_eq!(
            tile.cache_file(Path::new("/c"), &survey),
            Path::new("/c/lidar/Lough_20Neagh_20North_20East_DSM_DTM/___x_y-S.asc")
        );
        tile.kind = Kind::Terrain;
        assert!(
            tile.cache_file(Path::new("/c"), &survey)
                .ends_with("___x_y-T.asc")
        );
        let bare = Survey {
            url: "east-belfast_29_05_2013".into(),
            ..survey
        };
        assert_eq!(bare.name(), "east-belfast_29_05_2013");
    }
}
