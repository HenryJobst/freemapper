// SPDX-License-Identifier: AGPL-3.0-or-later

//! The `.gratic` file of a project, the map format of the editor gratic.app
//! (<https://gratic.app/partners#3-the-gratic-file>): the base map and each candidate layer as a
//! layer of its own.

mod objects;
mod symbols;

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use freemapper_omap::MapDocument;
use freemapper_omap::read::read_map_file;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use self::objects::{Objects, georeferencing, objects};
use crate::build::candidate_layers::CandidateLayer;
use crate::build::peripheral::MapLanguage;
use crate::project::{OLD_CANDIDATES_RELPATH, PHOTO_LAYER_RELPATH, ProjectFile, map_path};

/// The longest map name Gratic takes.
const MAX_NAME_CHARS: usize = 200;

/// A `.gratic` file and what it does not hold, by layer name.
pub struct Package {
    pub bytes: Vec<u8>,
    /// Left out because the file would be larger than Gratic takes.
    pub left_out: Vec<String>,
    /// Candidate files that could not be read or written.
    pub broken: Vec<String>,
}

/// Why the map of a project cannot go as a `.gratic` file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoPackage {
    /// The map has a symbol set or a symbol freemapper has no template for, or two symbols share
    /// a number.
    Symbols,
    /// The map alone is over Gratic's limits.
    Size,
    /// No readable map, or a CRS freemapper does not know.
    Other,
}

/// What Gratic takes of one file.
#[derive(Clone, Copy)]
struct Limits {
    zipped: usize,
    unpacked: usize,
    objects: usize,
    nodes: usize,
}

impl Limits {
    const GRATIC: Self = Self {
        zipped: 16 * 1024 * 1024,
        unpacked: 64 * 1024 * 1024,
        objects: 50_000,
        nodes: 500_000,
    };
}

/// A vector layer.
struct Layer {
    id: String,
    name: String,
    objects: Objects,
}

/// The `.gratic` file of the project in `dir`, from the maps as they are now. An error when its
/// map cannot be written as one; the `.omap` is what can be sent then.
pub fn package(dir: &Path) -> Result<Package, NoPackage> {
    package_within(dir, Limits::GRATIC)
}

fn package_within(dir: &Path, limits: Limits) -> Result<Package, NoPackage> {
    let map = read_map_file(&map_path(dir)).map_err(|_| NoPackage::Other)?;
    let codes: BTreeSet<String> = map
        .symbol_set
        .codes()
        .map(|(code, _)| code.to_string())
        .collect();
    let project = ProjectFile::load(dir).ok();
    let set = symbols::set_of(
        &map.symbol_set.name,
        &codes,
        project.as_ref().map(|project| project.map_kind),
    )
    .ok_or(NoPackage::Symbols)?;
    let factor = symbols::factor(set, &map.symbol_set.symbols_xml).ok_or(NoPackage::Symbols)?;
    let mut classifier = symbols::classifier(set, factor);
    // As in Gratic's own exports: the symbols are drawn for the scale of the map.
    classifier["scale"] = json!(map.georef.scale_denominator);
    let georef = georeferencing(&map).ok_or(NoPackage::Other)?;
    // Gratic wants the name in the file, also when the request names the map.
    let title = match &project {
        Some(project) => project.display_title(dir),
        None => dir
            .file_name()
            .ok_or(NoPackage::Other)?
            .to_string_lossy()
            .into_owned(),
    };
    let language = project
        .and_then(|project| project.map_language)
        .unwrap_or_default();
    let name = |de: &str, en: &str| match language {
        MapLanguage::De => de.to_string(),
        MapLanguage::En => en.to_string(),
    };

    let base = Layer {
        id: "map".to_string(),
        name: name("Karte", "Map"),
        objects: known(&map, &classifier).ok_or(NoPackage::Symbols)?,
    };
    let mut candidates = Vec::new();
    let mut broken = Vec::new();
    for (relpath, id, de, en) in candidate_files() {
        let path = dir.join(relpath);
        // A run that keeps a map naming the old file refills it with what the layers hold.
        let refilled = relpath == OLD_CANDIDATES_RELPATH
            && CandidateLayer::ALL
                .iter()
                .any(|layer| dir.join(layer.relpath()).exists());
        if refilled || !path.exists() {
            continue;
        }
        let layer_name = if id == "candidates" {
            name("Kandidaten", "Candidates")
        } else {
            format!("{}{}", name("Kandidaten: ", "Candidates: "), name(de, en))
        };
        let read = read_map_file(&path).ok();
        match read.and_then(|map| known(&map, &classifier)) {
            Some(objects) if objects.list.is_empty() => {}
            Some(objects) => candidates.push(Layer {
                id: id.to_string(),
                name: layer_name,
                objects,
            }),
            None => broken.push(layer_name),
        }
    }

    let head = json!({
        "format": "gratic",
        "version": 2,
        "name": title.chars().take(MAX_NAME_CHARS).collect::<String>(),
        "project": {
            "scale": map.georef.scale_denominator,
            "crs": format!("EPSG:{}", georef.epsg),
            "declination": georef.declination_deg,
        },
        "classifiers": {"set": {"embedded": classifier}},
    });
    let aerial = json!({
        "type": "tiles",
        "id": "aerial",
        "name": name("Luftbild", "Aerial"),
        "source": "esri-imagery",
    });
    let mut left_out = Vec::new();
    loop {
        let layers: Vec<&Layer> = std::iter::once(&base).chain(&candidates).collect();
        let objects: usize = layers.iter().map(|l| l.objects.list.len()).sum();
        let nodes: usize = layers.iter().map(|l| l.objects.nodes).sum();
        if objects <= limits.objects && nodes <= limits.nodes {
            let text = document(&head, &aerial, &layers);
            if text.len() <= limits.unpacked {
                let bytes = zipped(&text).ok_or(NoPackage::Other)?;
                if bytes.len() <= limits.zipped {
                    return Ok(Package {
                        bytes,
                        left_out,
                        broken,
                    });
                }
            }
        }
        // The largest layer goes first, so that as many as possible stay.
        let largest = candidates
            .iter()
            .enumerate()
            .max_by_key(|(_, l)| l.objects.nodes)
            .map(|(i, _)| i)
            .ok_or(NoPackage::Size)?;
        left_out.push(candidates.remove(largest).name);
    }
}

/// Where the candidate layers that go to Gratic lie, relative to the project folder.
pub(crate) fn candidate_relpaths() -> impl Iterator<Item = &'static str> {
    candidate_files().map(|(relpath, ..)| relpath)
}

/// The candidate files a project may hold, each with its layer id and name, German and English.
fn candidate_files()
-> impl Iterator<Item = (&'static str, &'static str, &'static str, &'static str)> {
    let layers = CandidateLayer::ALL.into_iter().map(|layer| {
        let (de, en) = match layer {
            CandidateLayer::Terrain => ("Gelände", "terrain"),
            CandidateLayer::Water => ("Gewässer", "water"),
            CandidateLayer::Vegetation => ("Vegetation", "vegetation"),
            CandidateLayer::LaserVegetation => ("Vegetation (Laser)", "laser vegetation"),
            CandidateLayer::Paths => ("Wege", "paths"),
            CandidateLayer::Barriers => ("Zäune und Mauern", "walls and fences"),
            CandidateLayer::GateFences => ("Zäune an offenen Toren", "fences at open gates"),
            CandidateLayer::Features => ("Einzelobjekte", "features"),
            CandidateLayer::OutOfBounds => ("Sperrgebiete", "out of bounds"),
        };
        (layer.relpath(), layer.name(), de, en)
    });
    layers.chain([
        (
            PHOTO_LAYER_RELPATH,
            "photo",
            "Vegetation (Luftbild)",
            "photo vegetation",
        ),
        // The one layer of projects from before the candidate layers (ADR 0156).
        (OLD_CANDIDATES_RELPATH, "candidates", "", ""),
    ])
}

/// The objects of `map`, `None` when the classifier lacks the symbol of one.
fn known(map: &MapDocument, classifier: &Value) -> Option<Objects> {
    let objects = objects(map)?;
    let all = objects.list.iter().all(|object| {
        object["code"]
            .as_str()
            .is_some_and(|code| classifier["symbols"].get(code).is_some())
    });
    all.then_some(objects)
}

/// The text of `gratic.json`; `serde_json` writes the keys in order, `classifiers` before
/// `layers`, as Gratic wants them.
fn document(head: &Value, aerial: &Value, layers: &[&Layer]) -> String {
    let mut all = vec![aerial.clone()];
    all.extend(layers.iter().map(|layer| {
        let mut value = json!({
            "type": "vector",
            "id": layer.id,
            "name": layer.name,
            "opacity": 1,
            "classifier": "set",
            "objects": layer.objects.list,
        });
        if layer.id != "map" {
            value["hidden"] = json!(true);
        }
        value
    }));
    let mut document = head.clone();
    document["layers"] = Value::Array(all);
    document.to_string()
}

fn zipped(text: &str) -> Option<Vec<u8>> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("gratic.json", options).ok()?;
    zip.write_all(text.as_bytes()).ok()?;
    Some(zip.finish().ok()?.into_inner())
}

#[cfg(test)]
mod tests;
