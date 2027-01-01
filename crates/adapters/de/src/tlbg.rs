// SPDX-License-Identifier: AGPL-3.0-or-later

//! TLBG Thuringia (GDI-Th, CC BY 4.0, "© GDI-Th"), all in EPSG:25832: the orthophoto from the
//! WMS of the Geoproxy, the terrain model (DGM1) and the surface model (DOM1) from the open-data
//! host of the state.
//!
//! The host has one archive per 1 km tile and product, in two surveys: `2020-2025` (the newer
//! flights, GeoTIFF and XYZ in the archive) and `2014-2019` (the first survey of the whole
//! state, XYZ only). A tile is read from the newer survey where it has one, else from the older
//! (a missing archive is a 404); the surface model of a tile comes from the survey of its
//! terrain, so the nDSM never mixes two flights. The archives are read member by member with
//! range requests, like the other states do (ADR 0299). Only the `.tif` or `.xyz` member of an
//! archive is downloaded; the XYZ text has 29 MB per tile and is kept as a GeoTIFF.
//!
//! The XYZ of the older survey names the south-west corner of each 1 m cell
//! (`636000.00 5621999.00`), the newer one its centre (`636000.50 5621999.50`); both are read
//! onto the cells of the tile. A host that serves a maintenance page instead of an archive is an
//! error that names the address.

use std::collections::BTreeMap;
use std::path::PathBuf;

use freemapper_adapter_api::env::AdapterEnv;
use freemapper_adapter_api::error::AdapterError;
use freemapper_adapter_api::project::RasterProject;
use freemapper_adapter_api::rasters::{ProviderInfo, RasterBackend, RasterConfig, RasterKind};
use freemapper_adapter_api::records::AdapterId;
use freemapper_sources::raster_fetch::{
    Within, fetch_area_heights, fetch_wms_orthophoto, warn_beyond_state,
};
use freemapper_sources::wms::{OrthophotoSource, WmsService};

use crate::boundaries::{THUERINGEN, tile_centre_in};
use crate::crs::BoundingBox;
use crate::fetch::{CacheDir, FetchError, FetchMode, Fetcher};
use crate::note::note;
use crate::raster::{GridSpec, Raster};
use crate::sources::float_tiff::{decode_float_tiff, write_float_raster};
use crate::sources::height_model::{
    HeightModel, centre_tile, names, paste_tile, short_name, whole_tile,
};
use crate::sources::zip_range::{Member, cached_member, find_member, read_member, refused};
use crate::tiles::{TileId, tiles_covering};
use crate::xyz_archive::{kept_directory, not_cached, xyz_tile};

/// The provider id of the adapter.
const PROVIDER: &str = "tlbg";

/// The state as the warnings write it.
const STATE: &str = "Thüringen";

/// The open-data host of the height data, as the manifest says it; the tests are held to it.
#[cfg(any(test, feature = "testing"))]
pub const FILES: &str = "https://opengeodata.thueringen.de/hoehendaten";

/// The orthophoto WMS of the Geoproxy (DOP20, RGB), as the manifest says it; the tests are held
/// to it. The service is the fastest of the states and takes 5000 px a side.
#[cfg(any(test, feature = "testing"))]
pub const WMS: WmsService = WmsService {
    url: std::borrow::Cow::Borrowed("https://www.geoproxy.geoportal-th.de/geoproxy/services/DOP"),
    layer: std::borrow::Cow::Borrowed("th_dop"),
    crs: crate::crs::Crs::Utm32,
    extra: std::borrow::Cow::Borrowed(""),
    max_px: 5000,
};

/// A survey of the height data. The newer one comes first: a tile is read from the first survey
/// that has an archive of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Survey {
    /// 2020 to 2025: new flights, GeoTIFF and XYZ in each archive.
    Newer,
    /// 2014 to 2019: the first survey of the whole state, XYZ only.
    Older,
}

impl Survey {
    const ALL: [Self; 2] = [Self::Newer, Self::Older];

    /// The years as the host writes them in folders and names.
    fn years(self) -> &'static str {
        match self {
            Self::Newer => "2020-2025",
            Self::Older => "2014-2019",
        }
    }

    /// The first year, which keeps the files of the two surveys apart in the cache.
    fn tag(self) -> &'static str {
        match self {
            Self::Newer => "2020",
            Self::Older => "2014",
        }
    }
}

/// A height model of the host: one archive per 1 km tile and survey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    /// DGM1, the terrain model.
    Dgm1,
    /// DOM1, the surface model (the heights of the highest returns, not above the terrain).
    Dom1,
}

impl Model {
    /// The lower-case product name, which starts the folder and file names: `dgm` and `dom`.
    fn product(self) -> &'static str {
        match self {
            Self::Dgm1 => "dgm",
            Self::Dom1 => "dom",
        }
    }

    /// Start of the file names, e.g. `dgm1`.
    fn prefix(self) -> &'static str {
        match self {
            Self::Dgm1 => "dgm1",
            Self::Dom1 => "dom1",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dgm1 => "terrain model (TLBG DGM1)",
            Self::Dom1 => "surface model (TLBG DOM1)",
        }
    }

    /// The archive of `tile` in `survey`. The newer survey names the zone (`dgm1_32_636_5621…`),
    /// the older one does not.
    pub fn archive_url(self, files: &str, survey: Survey, tile: TileId) -> String {
        let (product, prefix, years) = (self.product(), self.prefix(), survey.years());
        let zone = match survey {
            Survey::Newer => "32_",
            Survey::Older => "",
        };
        format!(
            "{files}/{}/{product}_{years}/{prefix}_{zone}{:03}_{:04}_1_th_{years}.zip",
            product.to_uppercase(),
            tile.east_km,
            tile.north_km
        )
    }

    /// The folder of the cache that holds the tiles and the directories of the model.
    fn cache_folder(self, cache: &CacheDir) -> PathBuf {
        cache.provider_dir(PROVIDER).join(self.prefix())
    }

    /// The start of the name of every cache file of `tile`.
    fn cache_name(self, tile: TileId) -> String {
        format!(
            "{}_{:03}_{:04}_",
            self.prefix(),
            tile.east_km,
            tile.north_km
        )
    }

    /// Whether the cache holds `tile` of this model, from either survey.
    pub fn is_cached(self, cache: &CacheDir, tile: TileId) -> bool {
        let start = self.cache_name(tile);
        std::fs::read_dir(self.cache_folder(cache)).is_ok_and(|files| {
            files.flatten().any(|file| {
                let name = file.file_name();
                let name = name.to_string_lossy();
                name.starts_with(&start) && name.ends_with(".tif")
            })
        })
    }
}

/// The archive of a tile in the survey that has it, with its members.
struct Archive {
    survey: Survey,
    url: String,
    members: Vec<Member>,
}

/// The archive of `tile` in the first survey (of `only`, when it is given) that has one. The
/// directory of the archive is kept in the cache. `None`: no survey has the tile; offline also
/// when the directory was never read. A 404 is the answer of the host to a tile it lacks; every
/// other failure stops the fetch, so a newer tile is never replaced by an older one on a hiccup.
fn locate(
    fetcher: &dyn Fetcher,
    files: &str,
    cache: &CacheDir,
    mode: FetchMode,
    model: Model,
    tile: TileId,
    only: Option<Survey>,
) -> Result<Option<Archive>, FetchError> {
    for survey in Survey::ALL {
        if only.is_some_and(|only| only != survey) {
            continue;
        }
        let url = model.archive_url(files, survey, tile);
        let file = model.cache_folder(cache).join(format!(
            "directory-{:03}_{:04}_{}.bin",
            tile.east_km,
            tile.north_km,
            survey.tag()
        ));
        match kept_directory(fetcher, mode, &url, &file) {
            Ok(members) if members.is_empty() => {}
            Ok(members) => {
                return Ok(Some(Archive {
                    survey,
                    url,
                    members,
                }));
            }
            Err(FetchError::NotFound(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}

/// The member that holds the heights of an archive: the GeoTIFF where there is one, else the
/// XYZ text.
fn height_member(members: &[Member]) -> Option<&Member> {
    find_member(members, |name| name.ends_with(".tif"))
        .or_else(|| find_member(members, |name| name.ends_with(".xyz")))
}

/// The heights of a terrain or surface tile from the XYZ text: one cell per line, `E N height`.
/// The older survey names the south-west corner of a cell (`636000.00 5621999.00`), the newer
/// one its centre (`636000.50 5621999.50`); the first line says which. A tile at the border of
/// the state may lack rows; those cells stay empty. A line that fits neither is an error.
fn parse_xyz(bytes: &[u8], tile: TileId) -> Result<Raster<f32>, String> {
    let grid = GridSpec {
        west: f64::from(tile.east_km) * 1000.0,
        north: f64::from(tile.north_km + 1) * 1000.0,
        pixel_size: 1.0,
        width: 1000,
        height: 1000,
    };
    let mut raster = Raster::filled(grid, f32::NAN);
    // The offset from the east and the north edge of the cell to the point of its line.
    let mut shift: Option<(f64, f64)> = None;
    let mut points = 0_u32;
    for (index, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        let text = String::from_utf8_lossy(line);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let mut fields = text.split_ascii_whitespace().map(str::parse::<f64>);
        let (Some(Ok(e)), Some(Ok(n)), Some(Ok(z)), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            let excerpt: String = text.chars().take(60).collect();
            return Err(format!("line {} is not `E N height`: {excerpt}", index + 1));
        };
        let shift = *shift.get_or_insert(if (e.fract() - 0.5).abs() < 0.01 {
            (0.5, 0.5)
        } else {
            (0.0, 1.0)
        });
        let (col, row) = (e - grid.west - shift.0, grid.north - n - shift.1);
        if (col - col.round()).abs() > 0.01 || (row - row.round()).abs() > 0.01 {
            return Err(format!(
                "line {}: E {e:.2} N {n:.2} is no cell of the 1 m grid",
                index + 1
            ));
        }
        let (col, row) = (col.round(), row.round());
        if !(0.0..1000.0).contains(&col) || !(0.0..1000.0).contains(&row) {
            return Err(format!(
                "line {}: E {e:.2} N {n:.2} lies outside the tile",
                index + 1
            ));
        }
        let height = if z < -9998.0 { f32::NAN } else { z as f32 };
        raster.set(col as u32, row as u32, height);
        points += 1;
    }
    if points == 0 {
        return Err("no point in the file".to_string());
    }
    Ok(raster)
}

/// The heights of `tile` from the `member` of its archive, kept in the cache as a GeoTIFF named
/// after the tile, the survey and the checksum of the member, so a tile the TLBG replaces is
/// read anew. The name of the member comes from the server and never becomes a path.
fn tile_heights(
    fetcher: &dyn Fetcher,
    cache: &CacheDir,
    mode: FetchMode,
    model: Model,
    (tile, archive): (TileId, &Archive),
    member: &Member,
) -> Result<Raster<f32>, FetchError> {
    let name = format!(
        "{}{}_{:08x}",
        model.cache_name(tile),
        archive.survey.tag(),
        member.crc
    );
    let url = &archive.url;
    if member.name.to_lowercase().ends_with(".tif") {
        let file = model.cache_folder(cache).join(format!("{name}.tif"));
        let bytes = cached_member(fetcher, mode, url, member, &file, || {
            not_cached(url, member)
        })?;
        decode_float_tiff(&bytes)
            .and_then(|raster| whole_tile(raster, tile, &[1.0]))
            .map_err(|message| refused(url, format!("{}: {message}", member.name)))
    } else {
        // The XYZ text of a tile has 29 MB; the cache keeps its heights as a GeoTIFF.
        let file = model.cache_folder(cache).join(format!("{name}-xyz.tif"));
        xyz_tile(fetcher, mode, (url, member), &file, tile, parse_xyz)
    }
}

/// The acquisition month of an archive, from its `.meta` text (`Erfassungsdatum: 2021-03`).
fn meta_date(text: &str) -> Option<String> {
    let value = text
        .lines()
        .find_map(|line| line.strip_prefix("Erfassungsdatum:"))?
        .trim();
    let (year, month) = value.split_once('-')?;
    let digits =
        |text: &str, len: usize| text.len() == len && text.bytes().all(|b| b.is_ascii_digit());
    (digits(year, 4) && digits(month, 2)).then(|| value.to_string())
}

/// The 1 km tiles of `model` over `bbox` (EPSG:25832) on its 1 m grid, read out of their
/// archives and cached, and what the fetch found besides: the tiles inside the state that no
/// survey holds, and online the acquisition month of the tile at the centre of the area (or of
/// the first other tile that has one). A tile outside the state has no archive and stays empty.
/// No tile at all is an error, and so is an archive that cannot be read.
///
/// `surveys` holds the survey of each tile of the terrain. The terrain pass fills it; the pass
/// of the surface model reads each tile from the survey of its terrain and leaves out a tile the
/// terrain lacks.
fn mosaic(
    fetcher: &dyn Fetcher,
    files: &str,
    cache: &CacheDir,
    mode: FetchMode,
    model: Model,
    bbox: &BoundingBox,
    surveys: &mut BTreeMap<TileId, Survey>,
) -> Result<(Raster<f32>, HeightModel), FetchError> {
    let folder = format!("{files}/{}", model.product().to_uppercase());
    let mut raster = Raster::filled(GridSpec::covering(bbox, 1.0), f32::NAN);
    let mut found = HeightModel::default();
    let mut archives: BTreeMap<TileId, Archive> = BTreeMap::new();
    for tile in tiles_covering(bbox) {
        let only = match model {
            Model::Dgm1 => None,
            Model::Dom1 => match surveys.get(&tile) {
                Some(survey) => Some(*survey),
                // The terrain lacks the tile; it said so already.
                None => continue,
            },
        };
        let Some(archive) = locate(fetcher, files, cache, mode, model, tile, only)? else {
            if tile_centre_in(tile, THUERINGEN) {
                found.missing.push(tile);
            }
            continue;
        };
        let Some(member) = height_member(&archive.members) else {
            return Err(refused(
                &archive.url,
                "the archive holds neither a GeoTIFF nor an XYZ file",
            ));
        };
        let part = tile_heights(fetcher, cache, mode, model, (tile, &archive), member)?;
        let empty = paste_tile(&mut raster, &part).map_err(|e| refused(&folder, e))?;
        if empty > 0 {
            found.warnings.push(note!(
                "warning-model-tile-cells-empty",
                model = crate::note::model(model.label()),
                tile = short_name(tile),
                count = empty
            ));
        }
        if model == Model::Dgm1 {
            surveys.insert(tile, archive.survey);
        }
        archives.insert(tile, archive);
    }
    if archives.is_empty() {
        return Err(refused(
            &folder,
            match mode {
                FetchMode::Offline => format!(
                    "offline and not cached: {}; run `freemapper fetch` online",
                    model.label()
                ),
                FetchMode::Online => {
                    format!("no tile of the {} covers the map area", model.label())
                }
            },
        ));
    }
    found.missing.sort();
    // The surface model follows the terrain tile by tile, so the mix is told once, with the
    // terrain.
    let older: Vec<TileId> = archives
        .iter()
        .filter(|(_, archive)| archive.survey == Survey::Older)
        .map(|(tile, _)| *tile)
        .collect();
    if model == Model::Dgm1 && !older.is_empty() && older.len() < archives.len() {
        found.warnings.push(note!(
            in crate::messages::NOTES, "warning-tlbg-surveys-mixed",
            names = names(&older),
            older = Survey::Older.years(),
            newer = Survey::Newer.years()
        ));
    }
    if mode == FetchMode::Online {
        found.date = date(fetcher, bbox, &archives);
    }
    Ok((raster, found))
}

/// The acquisition month of the first of `tiles` whose archive has a `.meta` that reads.
fn month(
    fetcher: &dyn Fetcher,
    archives: &BTreeMap<TileId, Archive>,
    tiles: impl Iterator<Item = TileId>,
) -> Option<String> {
    tiles.into_iter().find_map(|tile| {
        let archive = archives.get(&tile)?;
        let member = find_member(&archive.members, |name| name.ends_with(".meta"))?;
        let bytes = read_member(fetcher, &archive.url, member).ok()?;
        meta_date(&String::from_utf8_lossy(&bytes))
    })
}

/// The acquisition month at the centre of `bbox`, from the `.meta` of the centre tile; from that
/// of the first other tile of the area that has one when the centre tile has no archive.
///
/// Tiles of two surveys give two entries, each with the years of its survey, the survey of the
/// centre first: `2022-02 (2020-2025), 2015-03 (2014-2019)`. The month is that of one tile of
/// the survey, as the single month is that of one tile of the area.
fn date(
    fetcher: &dyn Fetcher,
    bbox: &BoundingBox,
    archives: &BTreeMap<TileId, Archive>,
) -> Option<String> {
    let centre = centre_tile(bbox);
    let ordered = || {
        let others = archives.keys().copied().filter(move |tile| *tile != centre);
        std::iter::once(centre).chain(others)
    };
    let of = |survey: Survey| {
        ordered().filter(move |tile| archives.get(tile).is_some_and(|a| a.survey == survey))
    };
    let mut surveys: Vec<Survey> = Vec::new();
    for tile in ordered() {
        if let Some(archive) = archives.get(&tile)
            && !surveys.contains(&archive.survey)
        {
            surveys.push(archive.survey);
        }
    }
    if surveys.len() < 2 {
        return month(fetcher, archives, ordered());
    }
    let entries: Vec<String> = surveys
        .into_iter()
        .map(|survey| match month(fetcher, archives, of(survey)) {
            Some(month) => format!("{month} ({})", survey.years()),
            None => survey.years().to_string(),
        })
        .collect();
    Some(entries.join(", "))
}

/// The rasters of the TLBG (Thuringia): requested for the area and stored in the project folder.
pub struct TlbgBackend {
    info: ProviderInfo,
    /// The orthophoto WMS, as the manifest says it.
    wms: WmsService,
    /// The open-data host of the height data, as the manifest says it.
    files: String,
}

impl TlbgBackend {
    /// The backend that asks `wms` for the orthophoto and the host `files` for the heights.
    pub fn with_files(wms: WmsService, files: String) -> Self {
        Self {
            wms,
            files,
            info: ProviderInfo {
                id: AdapterId::built_in(PROVIDER),
                cache_dir: Some(PROVIDER.to_string()),
                terrain_source: "tlbg-dgm1".to_string(),
                kind: RasterKind::PerArea,
            },
        }
    }

    /// The host of the height data `config` states.
    pub fn files_of(config: &RasterConfig) -> Result<String, String> {
        config.require("tlbg", "files")
    }
}

#[cfg(any(test, feature = "testing"))]
impl TlbgBackend {
    /// The backend with the addresses the manifest of the state declares.
    pub fn new() -> Self {
        Self::with_files(WMS, FILES.to_string())
    }
}

#[cfg(any(test, feature = "testing"))]
impl Default for TlbgBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl RasterBackend for TlbgBackend {
    fn provider(&self) -> &ProviderInfo {
        &self.info
    }

    fn fetch(
        &self,
        env: &mut AdapterEnv<'_>,
        project: &mut dyn RasterProject,
        bbox: &BoundingBox,
    ) -> Result<(), AdapterError> {
        fetch_rasters(env, project, bbox, (&self.wms, &self.files))
    }
}

/// The TLBG rasters of `bbox` (EPSG:25832): the orthophoto from the WMS, DGM1 and DOM1 read out
/// of the archives of the host. The DOM1 is a surface model as it stands (the nDSM is its
/// difference to the DGM1), so it is stored without the terrain added. The surface model is only
/// a template: an unavailable one costs a warning, and a stored one stays while it covers the
/// area.
fn fetch_rasters(
    env: &mut AdapterEnv<'_>,
    project: &mut dyn RasterProject,
    bbox: &BoundingBox,
    (wms, files): (&WmsService, &str),
) -> Result<(), AdapterError> {
    let (fetcher, mode, cache) = (env.fetcher, env.mode, env.cache);
    let root = project.dir().to_path_buf();
    project.records().tiles.clear();
    project.records().ndsm_tiles.clear();
    warn_beyond_state(env, project, PROVIDER, "TLBG");
    // The flight date comes with the tile of a GetFeatureInfo that is not read yet.
    fetch_wms_orthophoto(
        env,
        project,
        bbox,
        (&OrthophotoSource::Wms(wms.clone()), "TLBG", &|| None, None),
    )?;
    let mut surveys: BTreeMap<TileId, Survey> = BTreeMap::new();
    fetch_area_heights(
        env,
        project,
        bbox,
        Within::State(STATE),
        (Model::Dgm1.label(), Model::Dom1.label()),
        &mut |surface, out, progress| {
            let model = if surface { Model::Dom1 } else { Model::Dgm1 };
            let (raster, mut found) =
                mosaic(fetcher, files, cache, mode, model, bbox, &mut surveys)?;
            write_float_raster(
                &raster,
                &root,
                out,
                &format!("{files}/{}", model.product().to_uppercase()),
            )?;
            // Told here, with the state as it is written: the shared warning makes a key of
            // the name, and the catalogs have none with an umlaut.
            for warning in std::mem::take(&mut found.warnings) {
                progress(warning);
            }
            let missing = std::mem::take(&mut found.missing);
            if !missing.is_empty() {
                progress(note!(
                    "warning-model-tiles-missing",
                    model = crate::note::model(model.label()),
                    count = missing.len(),
                    names = names(&missing),
                    state = STATE
                ));
            }
            Ok(found)
        },
        &mut |_, _, _, _| {},
    )?;
    project.save()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crs::Crs;
    use crate::fetch::test_support::{MapFetcher, geotiff, solid_jpeg};
    use crate::sources::zip_range::test_support::archive;
    use freemapper_adapter_api::geometry::RegionBox;
    use freemapper_adapter_api::records::{WcsRecord, stored_bbox};
    use freemapper_sources::raster_fetch::{SURFACE_RELPATH, TERRAIN_RELPATH};
    use std::path::Path;

    fn tile(east_km: u32, north_km: u32) -> TileId {
        TileId { east_km, north_km }
    }

    /// The school of Jena (Carl-Zeiss-Gymnasium), as the survey measured it: inside the tile
    /// 683_5647.
    fn jena() -> BoundingBox {
        BoundingBox {
            min_e: 683_147.0,
            min_n: 5_647_678.0,
            max_e: 683_351.0,
            max_n: 5_647_940.0,
        }
    }

    /// A strip across the edge between the tiles 683 and 684 of Jena, in their ten northern rows.
    fn strip() -> BoundingBox {
        BoundingBox {
            min_e: 683_900.0,
            min_n: 5_647_990.0,
            max_e: 684_100.0,
            max_n: 5_648_000.0,
        }
    }

    /// The northern `rows` rows of a tile as the older survey writes them: the south-west corner
    /// of each cell, `E N height` with two decimals. The height is `base` plus the column in
    /// centimetres.
    fn corner_xyz(east_km: u32, north_km: u32, rows: u32, base: f32) -> Vec<u8> {
        let mut text = String::new();
        for row in 0..rows {
            for col in 0..1000 {
                text.push_str(&format!(
                    "{}.00 {}.00 {:.2}\n",
                    east_km * 1000 + col,
                    (north_km + 1) * 1000 - 1 - row,
                    base + col as f32 / 100.0
                ));
            }
        }
        text.into_bytes()
    }

    /// A whole tile of one height as the newer survey writes the GeoTIFF.
    fn whole(east_km: u32, north_km: u32, value: f32) -> Vec<u8> {
        let grid = GridSpec {
            west: f64::from(east_km) * 1000.0,
            north: f64::from(north_km + 1) * 1000.0,
            pixel_size: 1.0,
            width: 1000,
            height: 1000,
        };
        geotiff(&grid, &vec![value; 1000 * 1000])
    }

    fn meta(month: &str) -> Vec<u8> {
        format!(
            "Datei: x\nErfassungsdatum: {month}\nErfassungsmethode: Airborne Laserscanning\n\
             (c) GDI-Th, Freistaat Thueringen\n"
        )
        .into_bytes()
    }

    fn insert_archive(fetcher: &MapFetcher, url: &str, members: &[(String, Vec<u8>)]) {
        let members: Vec<(&str, Vec<u8>, bool)> = members
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.clone(), true))
            .collect();
        fetcher.insert(url, archive(&members));
    }

    /// The archive of a tile of the newer survey: the GeoTIFF of one height, its XYZ left out
    /// (it is never read where the GeoTIFF is), and the metadata.
    fn serve_newer(fetcher: &MapFetcher, model: Model, t: TileId, value: f32, month: &str) {
        let name = format!(
            "{}_32_{}_{}_1_th_2020-2025",
            model.prefix(),
            t.east_km,
            t.north_km
        );
        insert_archive(
            fetcher,
            &model.archive_url(FILES, Survey::Newer, t),
            &[
                (format!("{name}.meta"), meta(month)),
                (format!("{name}.tif"), whole(t.east_km, t.north_km, value)),
            ],
        );
    }

    /// The archive of a tile of the older survey: the XYZ text of the ten northern rows.
    fn serve_older(fetcher: &MapFetcher, model: Model, t: TileId, base: f32) {
        let name = format!(
            "{}_{}_{}_1_th_2014-2019",
            model.prefix(),
            t.east_km,
            t.north_km
        );
        insert_archive(
            fetcher,
            &model.archive_url(FILES, Survey::Older, t),
            &[
                (format!("{name}.meta"), meta("2015-03")),
                (
                    format!("{name}.xyz"),
                    corner_xyz(t.east_km, t.north_km, 10, base),
                ),
            ],
        );
    }

    fn mosaic_of(
        fetcher: &MapFetcher,
        cache: &CacheDir,
        mode: FetchMode,
        model: Model,
        bbox: &BoundingBox,
        surveys: &mut BTreeMap<TileId, Survey>,
    ) -> Result<(Raster<f32>, HeightModel), FetchError> {
        mosaic(fetcher, FILES, cache, mode, model, bbox, surveys)
    }

    fn read(out: &Path) -> Raster<f32> {
        crate::derive::terrain::read_float_raster(out).unwrap()
    }

    #[test]
    fn the_two_surveys_name_their_archives_differently() {
        assert_eq!(
            Model::Dgm1.archive_url(FILES, Survey::Newer, tile(636, 5621)),
            "https://opengeodata.thueringen.de/hoehendaten/DGM/dgm_2020-2025/dgm1_32_636_5621_1_th_2020-2025.zip"
        );
        assert_eq!(
            Model::Dgm1.archive_url(FILES, Survey::Older, tile(636, 5621)),
            "https://opengeodata.thueringen.de/hoehendaten/DGM/dgm_2014-2019/dgm1_636_5621_1_th_2014-2019.zip"
        );
        assert_eq!(
            Model::Dom1.archive_url(FILES, Survey::Newer, tile(636, 5621)),
            "https://opengeodata.thueringen.de/hoehendaten/DOM/dom_2020-2025/dom1_32_636_5621_1_th_2020-2025.zip"
        );
        assert_eq!(
            Model::Dom1.archive_url(FILES, Survey::Older, tile(561, 5609)),
            "https://opengeodata.thueringen.de/hoehendaten/DOM/dom_2014-2019/dom1_561_5609_1_th_2014-2019.zip"
        );
    }

    #[test]
    fn the_xyz_of_either_survey_lands_on_the_cells_of_the_tile() {
        let t = tile(636, 5621);
        // The older survey names the south-west corner of a cell: the first line is the
        // north-west cell.
        let corner = parse_xyz(
            b"636000.00 5621999.00 441.91\n636001.00 5621999.00 441.83\n",
            t,
        )
        .unwrap();
        assert_eq!(corner.get(0, 0), 441.91);
        assert_eq!(corner.get(1, 0), 441.83);
        assert!(corner.get(0, 1).is_nan());
        // The newer one names the centre.
        let centre = parse_xyz(
            b"636000.50 5621999.50 442.00\r\n636999.50 5621000.50 -9999.00\r\n",
            t,
        )
        .unwrap();
        assert_eq!(centre.get(0, 0), 442.0);
        assert!(centre.get(999, 999).is_nan());
        // Corner of the last cell of the older survey.
        let last = parse_xyz(b"636999.00 5621000.00 5.00\n", t).unwrap();
        assert_eq!(last.get(999, 999), 5.0);
    }

    /// A point a hundredth of a metre beside the grid is still on it; the column is compared
    /// without any rounding in the western-most tile.
    #[test]
    fn a_point_a_hundredth_beside_the_grid_is_accepted() {
        let raster = parse_xyz(b"0.01 999.00 5.00\n", tile(0, 0)).unwrap();
        assert_eq!(raster.get(0, 0), 5.0);
    }

    #[test]
    fn an_xyz_with_a_wrong_line_is_refused_with_its_number() {
        let t = tile(636, 5621);
        let wrong = |text: &str| parse_xyz(text.as_bytes(), t).unwrap_err();
        assert!(wrong("").contains("no point"));
        assert!(wrong("636000.50 5621999.50 442.00\nnot a line\n").contains("line 2"));
        assert!(wrong("636000.50 5621999.50 442.00 7\n").contains("line 1"));
        // A point off the grid in the row only, with its column on the grid.
        assert!(wrong("636000.50 5621999.50 1\n636001.50 5621998.80 1\n").contains("line 2"));
        // A point off the 1 m grid of the first line, and one beyond the tile.
        assert!(wrong("636000.50 5621999.50 1\n636001.20 5621999.50 1\n").contains("line 2"));
        assert!(wrong("637000.50 5621999.50 1\n").contains("outside the tile"));
    }

    #[test]
    fn the_month_of_the_survey_comes_from_the_metadata() {
        assert_eq!(
            meta_date("Datei: x\nErfassungsdatum: 2021-03\n").as_deref(),
            Some("2021-03")
        );
        assert_eq!(meta_date("Erfassungsdatum: 03.2021\n"), None);
        assert_eq!(meta_date("Erfassungsdatum: 2021-3\n"), None);
        assert_eq!(meta_date("Lasergebiet: x\n"), None);
    }

    #[test]
    fn a_tile_of_the_newer_survey_is_read_from_its_geotiff_and_kept_in_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        serve_newer(&fetcher, Model::Dgm1, tile(683, 5647), 250.5, "2021-03");
        let mut surveys = BTreeMap::new();
        let (raster, found) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &jena(),
            &mut surveys,
        )
        .unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (204, 262));
        assert_eq!(raster.get(100, 100), 250.5);
        assert_eq!(surveys.get(&tile(683, 5647)), Some(&Survey::Newer));
        assert!(found.missing.is_empty());
        assert_eq!(found.date.as_deref(), Some("2021-03"));
        assert!(Model::Dgm1.is_cached(&cache, tile(683, 5647)));
        assert!(!Model::Dom1.is_cached(&cache, tile(683, 5647)));
        // Another tile of the same folder is not cached because this one is, and a directory is
        // no tile.
        assert!(!Model::Dgm1.is_cached(&cache, tile(683, 5648)));
        // A second run asks the archive for its directory only; offline nothing is asked and
        // there is no date.
        let asked = fetcher.calls.get();
        let (again, _) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &jena(),
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(again, raster);
        assert!(fetcher.calls.get() > asked);
        let asked = fetcher.calls.get();
        let (offline, found) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Offline,
            Model::Dgm1,
            &jena(),
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(offline, raster);
        assert_eq!(found.date, None);
        assert_eq!(fetcher.calls.get(), asked);
    }

    /// A tile the newer survey lacks (a 404) is read from the older one, in the XYZ text, and
    /// each tile of a map may come from another survey.
    #[test]
    fn a_tile_the_newer_survey_lacks_comes_from_the_older_one() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        serve_older(&fetcher, Model::Dgm1, tile(683, 5647), 300.0);
        serve_newer(&fetcher, Model::Dgm1, tile(684, 5647), 400.0, "2022-02");
        let mut surveys = BTreeMap::new();
        let (raster, found) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &strip(),
            &mut surveys,
        )
        .unwrap();
        assert_eq!((raster.grid.width, raster.grid.height), (200, 10));
        // Column 900 of the western tile (older survey), column 0 of the eastern one.
        assert_eq!(raster.get(0, 5), 309.0);
        assert_eq!(raster.get(100, 5), 400.0);
        assert_eq!(surveys.get(&tile(683, 5647)), Some(&Survey::Older));
        assert_eq!(surveys.get(&tile(684, 5647)), Some(&Survey::Newer));
        assert!(found.missing.is_empty());
        // The centre of the strip lies on the edge; the eastern tile holds it, so its survey
        // comes first.
        assert_eq!(
            found.date.as_deref(),
            Some("2022-02 (2020-2025), 2015-03 (2014-2019)")
        );
        // The older tile is kept as a GeoTIFF: a second run reads it from the cache, offline too.
        let (offline, _) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Offline,
            Model::Dgm1,
            &strip(),
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(offline, raster);
    }

    /// A map wholly on the older survey joins nothing measured apart: no warning.
    #[test]
    fn tiles_of_the_older_survey_only_are_no_mix() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        serve_older(&fetcher, Model::Dgm1, tile(683, 5647), 300.0);
        serve_older(&fetcher, Model::Dgm1, tile(684, 5647), 400.0);
        let (_, found) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &strip(),
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert!(found.warnings.is_empty(), "{:?}", found.warnings);
    }

    /// The two surveys keep their files apart in the cache: the name of a tile and of a
    /// directory carries the year the survey starts.
    #[test]
    fn the_cache_names_the_survey_of_each_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        serve_older(&fetcher, Model::Dgm1, tile(683, 5647), 300.0);
        serve_newer(&fetcher, Model::Dgm1, tile(684, 5647), 400.0, "2022-02");
        mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &strip(),
            &mut BTreeMap::new(),
        )
        .unwrap();
        let names: Vec<String> = std::fs::read_dir(Model::Dgm1.cache_folder(&cache))
            .unwrap()
            .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        let named = |start: &str| names.iter().any(|name| name.starts_with(start));
        assert!(named("dgm1_683_5647_2014_"), "{names:?}");
        assert!(named("dgm1_684_5647_2020_"), "{names:?}");
        assert!(named("directory-683_5647_2014"), "{names:?}");
        assert!(named("directory-684_5647_2020"), "{names:?}");
        // The directory of the newer survey that the host lacks is not kept.
        assert!(!named("directory-683_5647_2020"), "{names:?}");
    }

    /// The surface model of a tile comes from the survey of its terrain, and a tile the terrain
    /// lacks is left out without a word: the terrain said it.
    #[test]
    fn the_surface_of_a_tile_comes_from_the_survey_of_its_terrain() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        serve_older(&fetcher, Model::Dgm1, tile(683, 5647), 300.0);
        serve_older(&fetcher, Model::Dom1, tile(683, 5647), 320.0);
        // The newer survey has a surface model of the western tile, which must not be used with
        // the terrain of the older survey.
        serve_newer(&fetcher, Model::Dom1, tile(683, 5647), 999.0, "2022-02");
        serve_newer(&fetcher, Model::Dgm1, tile(684, 5647), 400.0, "2022-02");
        // The eastern tile has no surface model in the newer survey, and none in the older.
        let mut surveys = BTreeMap::new();
        mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &strip(),
            &mut surveys,
        )
        .unwrap();
        let (surface, found) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dom1,
            &strip(),
            &mut surveys,
        )
        .unwrap();
        assert_eq!(surface.get(0, 5), 329.0);
        assert!(surface.get(150, 5).is_nan());
        assert_eq!(found.missing, [tile(684, 5647)]);
        // A tile the terrain does not have is not asked for.
        let asked = fetcher.log.borrow().len();
        let mut none = BTreeMap::new();
        let error = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dom1,
            &strip(),
            &mut none,
        )
        .unwrap_err();
        assert!(error.to_string().contains("no tile"), "{error}");
        assert_eq!(fetcher.log.borrow().len(), asked);
    }

    /// The month of the survey comes from the centre tile, and from another tile of the area
    /// when the centre tile has no archive.
    #[test]
    fn the_month_comes_from_another_tile_when_the_centre_tile_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        // The centre of the strip lies in the tile 684; only 683 has an archive.
        serve_newer(&fetcher, Model::Dgm1, tile(683, 5647), 400.0, "2022-02");
        let (_, found) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &strip(),
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(found.missing, [tile(684, 5647)]);
        assert!(
            format!("{:?}", found.date).contains("2022-02"),
            "{:?}",
            found.date
        );
    }

    /// A tile inside the state that no survey holds is told as missing; one outside is not.
    #[test]
    fn a_tile_that_no_survey_holds_is_missing_inside_the_state_only() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        serve_newer(&fetcher, Model::Dgm1, tile(684, 5647), 400.0, "2022-02");
        let (_, found) = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &strip(),
            &mut BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(found.missing, [tile(683, 5647)]);
        // The strip at the edge of Bavaria: the tile 600_5560 lies in Franconia (Bayern).
        let outside = BoundingBox {
            min_e: 600_100.0,
            min_n: 5_560_100.0,
            max_e: 600_200.0,
            max_n: 5_560_200.0,
        };
        serve_newer(&fetcher, Model::Dgm1, tile(684, 5647), 400.0, "2022-02");
        let error = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &outside,
            &mut BTreeMap::new(),
        )
        .unwrap_err();
        assert!(error.to_string().contains("no tile"), "{error}");
    }

    /// Offline, an area whose tiles were never fetched says so.
    #[test]
    fn offline_without_the_tiles_says_to_fetch_online() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        let error = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Offline,
            Model::Dgm1,
            &jena(),
            &mut BTreeMap::new(),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("offline and not cached"),
            "{error}"
        );
        assert!(fetcher.log.borrow().is_empty());
    }

    /// The maintenance page the host showed before 2026-12-29 is no archive: an error that names
    /// the address. A failing newer survey stops the fetch; the older one never replaces it.
    #[test]
    fn a_maintenance_page_is_an_error_that_names_the_address() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        let newer = Model::Dgm1.archive_url(FILES, Survey::Newer, tile(683, 5647));
        fetcher.insert(
            &newer,
            b"<html>Serviceinformation: Dieser Geodaten-Dienst ist im Moment nicht verfuegbar</html>"
                .to_vec(),
        );
        serve_older(&fetcher, Model::Dgm1, tile(683, 5647), 300.0);
        let error = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &jena(),
            &mut BTreeMap::new(),
        )
        .unwrap_err();
        assert!(error.to_string().contains(&newer), "{error}");
        // No request went to the older survey.
        assert!(
            fetcher
                .log
                .borrow()
                .iter()
                .all(|url| !url.contains("2014-2019")),
            "{:?}",
            fetcher.log.borrow()
        );
    }

    #[test]
    fn an_archive_without_heights_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(dir.path().join("cache"));
        let fetcher = MapFetcher::default();
        insert_archive(
            &fetcher,
            &Model::Dgm1.archive_url(FILES, Survey::Newer, tile(683, 5647)),
            &[("x.meta".to_string(), meta("2021-03"))],
        );
        let error = mosaic_of(
            &fetcher,
            &cache,
            FetchMode::Online,
            Model::Dgm1,
            &jena(),
            &mut BTreeMap::new(),
        )
        .unwrap_err();
        assert!(error.to_string().contains("neither a GeoTIFF"), "{error}");
    }

    #[test]
    fn the_backend_has_terrain_and_names_its_source() {
        let backend = TlbgBackend::new();
        assert!(backend.has_terrain());
        let info = backend.provider();
        assert_eq!(info.id.as_str(), "tlbg");
        assert_eq!(info.cache_dir.as_deref(), Some("tlbg"));
        assert_eq!(info.terrain_source, "tlbg-dgm1");
    }

    #[test]
    fn the_host_of_the_heights_is_the_one_the_config_states() {
        let config = RasterConfig {
            endpoints: BTreeMap::from([("files".to_string(), FILES.to_string())]),
            ..RasterConfig::default()
        };
        assert_eq!(TlbgBackend::files_of(&config), Ok(FILES.to_string()));
        assert!(TlbgBackend::files_of(&RasterConfig::default()).is_err());
    }

    /// A project folder with its raster records, which the fetch of this backend writes into.
    struct TestProject {
        dir: PathBuf,
        tiles: Vec<freemapper_adapter_api::records::TileRecord>,
        ndsm: Vec<freemapper_adapter_api::records::NdsmRecord>,
        orthophoto: Option<freemapper_adapter_api::records::WmsRecord>,
        terrain: Option<WcsRecord>,
        surface: Option<WcsRecord>,
    }

    impl TestProject {
        fn new(dir: PathBuf) -> Self {
            std::fs::create_dir_all(&dir).unwrap();
            Self {
                dir,
                tiles: Vec::new(),
                ndsm: Vec::new(),
                orthophoto: None,
                terrain: None,
                surface: None,
            }
        }
    }

    impl RasterProject for TestProject {
        fn records(&mut self) -> freemapper_adapter_api::project::RasterRecords<'_> {
            freemapper_adapter_api::project::RasterRecords {
                tiles: &mut self.tiles,
                ndsm_tiles: &mut self.ndsm,
                orthophoto: &mut self.orthophoto,
                terrain: &mut self.terrain,
                surface: &mut self.surface,
            }
        }

        fn save(&mut self) -> Result<(), AdapterError> {
            Ok(())
        }

        fn dir(&self) -> &Path {
            &self.dir
        }

        fn region_bbox(&self) -> RegionBox {
            RegionBox::utm33(jena())
        }

        fn crs(&self) -> Crs {
            Crs::Utm32
        }
    }

    fn serve_orthophoto(fetcher: &MapFetcher, bbox: &BoundingBox) {
        let photo = GridSpec::covering(bbox, crate::sources::wms::ORTHOPHOTO_PIXEL_M);
        for (piece, url) in crate::sources::wms::pieces(&WMS, &photo) {
            fetcher.insert(&url, solid_jpeg(piece.width, piece.height, [90, 110, 70]));
        }
    }

    fn fetch_in(
        fetcher: &MapFetcher,
        project: &mut TestProject,
        mode: FetchMode,
        bbox: &BoundingBox,
    ) -> (Result<(), AdapterError>, Vec<String>) {
        let scratch = tempfile::tempdir().unwrap();
        let cache = CacheDir::new(scratch.path().to_path_buf());
        let registry = freemapper_adapter_api::registry::Registry::new();
        let mut notes = Vec::new();
        let mut env = AdapterEnv {
            fetcher,
            regions: &registry,
            cache: &cache,
            mode,
            today: "2026-12-29".parse().unwrap(),
            skip_surface: false,
            progress: &mut |n| notes.push(n.to_string()),
        };
        let result = TlbgBackend::new().fetch(&mut env, project, bbox);
        (result, notes)
    }

    fn fetch_with(
        fetcher: &MapFetcher,
        project: &mut TestProject,
        mode: FetchMode,
    ) -> (Result<(), AdapterError>, Vec<String>) {
        fetch_in(fetcher, project, mode, &jena())
    }

    /// A tile of the newer survey of one height, with a hole of 10 × 10 cells inside the school
    /// of Jena (columns 200 to 209, rows 100 to 109 of the tile).
    fn holed(east_km: u32, north_km: u32, value: f32) -> Vec<u8> {
        let grid = GridSpec {
            west: f64::from(east_km) * 1000.0,
            north: f64::from(north_km + 1) * 1000.0,
            pixel_size: 1.0,
            width: 1000,
            height: 1000,
        };
        let mut heights = vec![value; 1000 * 1000];
        for row in 100..110 {
            for col in 200..210 {
                heights[row * 1000 + col] = f32::NAN;
            }
        }
        geotiff(&grid, &heights)
    }

    /// A map across the edge of the newer flights joins heights measured years apart. The run
    /// says so once, names the tiles of the older survey, and the record of each model names
    /// both surveys.
    #[test]
    fn a_mosaic_of_two_surveys_warns_and_records_both() {
        let fetcher = MapFetcher::default();
        serve_orthophoto(&fetcher, &strip());
        for model in [Model::Dgm1, Model::Dom1] {
            serve_older(&fetcher, model, tile(683, 5647), 300.0);
            serve_newer(&fetcher, model, tile(684, 5647), 400.0, "2022-02");
        }
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, notes) = fetch_in(&fetcher, &mut project, FetchMode::Online, &strip());
        result.unwrap();
        let mixed: Vec<&String> = notes.iter().filter(|n| n.contains("two surveys")).collect();
        assert_eq!(mixed.len(), 1, "{notes:?}");
        assert!(
            mixed[0].starts_with("warning:")
                && mixed[0].contains("2014-2019 for 32_683_5647")
                && mixed[0].contains("2020-2025 for the other tiles"),
            "{mixed:?}"
        );
        let both = Some("2022-02 (2020-2025), 2015-03 (2014-2019)");
        assert_eq!(project.terrain.as_ref().unwrap().date.as_deref(), both);
        assert_eq!(project.surface.as_ref().unwrap().date.as_deref(), both);
    }

    /// Tiles of one survey are no mix: the record keeps the month alone and no warning comes.
    #[test]
    fn tiles_of_one_survey_are_no_mix() {
        let fetcher = MapFetcher::default();
        serve_orthophoto(&fetcher, &strip());
        for model in [Model::Dgm1, Model::Dom1] {
            serve_newer(&fetcher, model, tile(683, 5647), 300.0, "2021-03");
            serve_newer(&fetcher, model, tile(684, 5647), 400.0, "2022-02");
        }
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, notes) = fetch_in(&fetcher, &mut project, FetchMode::Online, &strip());
        result.unwrap();
        assert!(
            notes.iter().all(|n| !n.contains("two surveys")),
            "{notes:?}"
        );
        assert_eq!(
            project.terrain.as_ref().unwrap().date.as_deref(),
            Some("2022-02")
        );
    }

    /// Cells without a height inside a tile the host delivered are counted and told, as the
    /// other states do it: the contours and the hillshade have a hole there.
    #[test]
    fn a_hole_in_a_delivered_tile_is_told_with_its_cells() {
        let fetcher = MapFetcher::default();
        serve_orthophoto(&fetcher, &jena());
        let t = tile(683, 5647);
        let name = "dgm1_32_683_5647_1_th_2020-2025";
        insert_archive(
            &fetcher,
            &Model::Dgm1.archive_url(FILES, Survey::Newer, t),
            &[
                (format!("{name}.meta"), meta("2021-03")),
                (format!("{name}.tif"), holed(683, 5647, 250.0)),
            ],
        );
        serve_newer(&fetcher, Model::Dom1, t, 262.5, "2021-04");
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, notes) = fetch_with(&fetcher, &mut project, FetchMode::Online);
        result.unwrap();
        let holes: Vec<&String> = notes
            .iter()
            .filter(|n| n.contains("have no height"))
            .collect();
        assert_eq!(holes.len(), 1, "{notes:?}");
        assert!(
            holes[0].starts_with("warning:")
                && holes[0].contains("terrain model (TLBG DGM1)")
                && holes[0].contains("32_683_5647")
                && holes[0].contains("100 cells"),
            "{holes:?}"
        );
    }

    /// The fetch stores the orthophoto, the terrain and the surface model as they are (the DOM
    /// is no height above the ground), and the records carry the month of each survey.
    #[test]
    fn the_fetch_stores_the_orthophoto_the_terrain_and_the_surface_model() {
        let fetcher = MapFetcher::default();
        serve_orthophoto(&fetcher, &jena());
        let t = tile(683, 5647);
        serve_newer(&fetcher, Model::Dgm1, t, 250.0, "2021-03");
        serve_newer(&fetcher, Model::Dom1, t, 262.5, "2021-04");
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, notes) = fetch_with(&fetcher, &mut project, FetchMode::Online);
        result.unwrap();
        assert!(project.orthophoto.is_some());
        assert!(project.tiles.is_empty() && project.ndsm.is_empty());
        let terrain = read(&project.dir.join(TERRAIN_RELPATH));
        let surface = read(&project.dir.join(SURFACE_RELPATH));
        assert_eq!(terrain.get(10, 10), 250.0);
        assert_eq!(surface.get(10, 10), 262.5);
        let record = |date: &str| {
            Some(WcsRecord {
                source: None,
                fetched: "2026-12-29".parse().unwrap(),
                bbox: stored_bbox(&jena()),
                date: Some(date.to_string()),
            })
        };
        assert_eq!(project.terrain, record("2021-03"));
        assert_eq!(project.surface, record("2021-04"));
        assert!(
            notes.iter().all(|n| !n.contains("has no tile")),
            "{notes:?}"
        );
    }

    /// A surface model that no tile of the area has costs a warning, not the fetch: the terrain
    /// stays and the project keeps no surface model.
    #[test]
    fn a_surface_model_without_any_tile_costs_a_warning_only() {
        let fetcher = MapFetcher::default();
        serve_orthophoto(&fetcher, &jena());
        serve_newer(&fetcher, Model::Dgm1, tile(683, 5647), 250.0, "2021-03");
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, notes) = fetch_with(&fetcher, &mut project, FetchMode::Online);
        result.unwrap();
        assert!(project.terrain.is_some());
        assert!(project.surface.is_none());
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with("warning:") && n.contains("surface model (TLBG DOM1)")),
            "{notes:?}"
        );
    }

    /// Without any height file the fetch fails with an error that names the host, and no
    /// orthophoto is a failure of its own.
    #[test]
    fn a_host_without_heights_fails_the_fetch() {
        let fetcher = MapFetcher::default();
        serve_orthophoto(&fetcher, &jena());
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, _) = fetch_with(&fetcher, &mut project, FetchMode::Online);
        let error = result.unwrap_err().to_string();
        assert!(error.contains("opengeodata.thueringen.de"), "{error}");
    }

    /// Offline nothing is asked of the host: the stored orthophoto must cover the area.
    #[test]
    fn offline_the_host_is_not_asked_and_a_missing_orthophoto_is_reported() {
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, notes) = fetch_with(&fetcher, &mut project, FetchMode::Offline);
        assert!(
            matches!(result, Err(AdapterError::OrthophotoNotFetched)),
            "{result:?}"
        );
        assert!(notes.is_empty(), "{notes:?}");
        assert!(fetcher.log.borrow().is_empty());
    }

    /// An orthophoto that cannot be fetched fails the fetch with its own error, not with a
    /// message about heights.
    #[test]
    fn a_failing_orthophoto_fails_the_fetch() {
        let fetcher = MapFetcher::default();
        let scratch = tempfile::tempdir().unwrap();
        let mut project = TestProject::new(scratch.path().join("project"));
        let (result, _) = fetch_with(&fetcher, &mut project, FetchMode::Online);
        assert!(
            matches!(result, Err(AdapterError::Fetch(FetchError::NotFound(_)))),
            "{result:?}"
        );
        assert!(project.orthophoto.is_none());
    }
}
