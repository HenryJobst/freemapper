// SPDX-License-Identifier: AGPL-3.0-or-later

//! The list of the terrain tiles a person downloads after logging in (Portugal), written into
//! the project as `terrain-tiles.md` in the language of the run when a fetch stops for them.

use std::path::PathBuf;

use freemapper::project::{ProjectError, TERRAIN_TILES_MD, TilesToDownload};

use crate::text::{Lang, TEXTS, v};

/// The list as Markdown: a title, what to do, and a link to the page of each tile.
pub fn markdown(tiles: &TilesToDownload, lang: &Lang) -> String {
    let intro = TEXTS.text(
        lang,
        "cli-terrain-tiles-intro",
        &[
            ("source", v(&tiles.source)),
            ("size", v(tiles.megabytes_each)),
            ("folder", v(tiles.folder.display())),
        ],
    );
    let mut text = format!(
        "# {}\n\n{intro}\n\n",
        TEXTS.text(lang, "cli-terrain-tiles-title", &[])
    );
    for tile in &tiles.tiles {
        text += &format!("- [{}]({})\n", tile.id, tile.page);
    }
    text
}

/// Writes the list into the project folder when `error` is a stop for tiles to download, and
/// returns the file; `None` for any other error or when it cannot be written (the error message
/// carries the list all the same).
pub fn write_for(error: &anyhow::Error, lang: &Lang) -> Option<PathBuf> {
    let Some(ProjectError::TilesToDownload(tiles)) = error.downcast_ref::<ProjectError>() else {
        return None;
    };
    let path = tiles.project.join(TERRAIN_TILES_MD);
    std::fs::write(&path, markdown(tiles, lang)).ok()?;
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use freemapper::project::{TileToDownload, TilesToDownload};
    use std::path::PathBuf;

    fn tiles(project: PathBuf) -> TilesToDownload {
        TilesToDownload {
            source: "MDT-2m (DGT)".into(),
            folder: PathBuf::from("/cache/portugal/mdt-2m"),
            project,
            tiles: vec![
                TileToDownload {
                    id: "MDT-2m-091204-07-2024".into(),
                    page: "https://example.org/items/MDT-2m-091204-07-2024".into(),
                },
                TileToDownload {
                    id: "MDT-2m-091203-07-2024".into(),
                    page: "https://example.org/items/MDT-2m-091203-07-2024".into(),
                },
            ],
            megabytes_each: 1.0,
        }
    }

    #[test]
    fn the_list_has_a_title_the_folder_and_a_link_per_tile_in_the_language_of_the_run() {
        let text = markdown(
            &tiles(PathBuf::from("/maps/x")),
            &crate::text::Lang::english(),
        );
        assert!(
            text.starts_with("# Terrain tiles to download\n\n"),
            "{text}"
        );
        assert!(text.contains("/cache/portugal/mdt-2m"), "{text}");
        assert!(text.contains("MDT-2m (DGT)"), "{text}");
        assert!(
            text.contains(
                "\n- [MDT-2m-091204-07-2024](https://example.org/items/MDT-2m-091204-07-2024)\n"
            ),
            "{text}"
        );
        assert!(text.ends_with(
            "- [MDT-2m-091203-07-2024](https://example.org/items/MDT-2m-091203-07-2024)\n"
        ));
        let german = markdown(
            &tiles(PathBuf::from("/maps/x")),
            &crate::text::TEXTS.parse_lang_arg("de").unwrap(),
        );
        assert!(
            german.starts_with("# Geländekacheln zum Herunterladen"),
            "{german}"
        );
    }

    #[test]
    fn the_list_is_written_into_the_project_only_for_tiles_to_download() {
        let project = tempfile::tempdir().unwrap();
        let error = anyhow::Error::new(freemapper::project::ProjectError::TilesToDownload(
            Box::new(tiles(project.path().to_path_buf())),
        ));
        let written = write_for(&error, &crate::text::Lang::english()).unwrap();
        assert_eq!(written, project.path().join("terrain-tiles.md"));
        let text = std::fs::read_to_string(&written).unwrap();
        assert!(text.contains("MDT-2m-091203-07-2024"), "{text}");
        let other = anyhow::Error::new(freemapper::project::ProjectError::NotFetched);
        assert_eq!(write_for(&other, &crate::text::Lang::english()), None);
    }
}
