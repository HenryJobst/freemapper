// SPDX-License-Identifier: AGPL-3.0-or-later

//! The map preview of the native window: the picture of the map objects that the last export wrote
//! next to the map (`<name>-preview.webp`), with the question whether it still belongs to the
//! saved project. The record `data/map-preview.json` is the authority, as on the area page: an
//! image without a record is no preview, and a record whose fingerprint differs from the
//! project's belongs to another area, kind or scale.

use std::path::Path;
use std::sync::Arc;

use freemapper::build::content::ContentSettings;
use freemapper::project::{
    ProjectFile, project_fingerprint, read_map_preview, stored_map_preview_record,
};

use crate::gui_tiles::Picture;

/// The longest side of the picture the window keeps; a bigger one is scaled down.
const MAX_SIDE: u32 = 1600;

/// What the folder holds as a preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Preview {
    /// No map has been exported with a preview yet.
    None,
    /// The picture; `fresh` when it was exported for the saved project as it is now.
    Stored {
        picture: Arc<Picture>,
        fresh: bool,
        /// The content settings the picture was placed with.
        content: ContentSettings,
    },
}

/// The stored preview of the project in `dir`.
pub(crate) fn load(dir: &Path) -> Preview {
    let Some(record) = stored_map_preview_record(dir) else {
        return Preview::None;
    };
    let Some(picture) = read_map_preview(dir).as_deref().and_then(decode) else {
        return Preview::None;
    };
    let fresh = ProjectFile::load(dir).is_ok_and(|project| {
        project_fingerprint(&project).is_ok_and(|fingerprint| fingerprint == record.fingerprint)
    });
    Preview::Stored {
        picture: Arc::new(picture),
        fresh,
        content: record.content,
    }
}

/// A WebP picture as RGBA, scaled down to [`MAX_SIDE`]; none when it does not decode.
pub(crate) fn decode(bytes: &[u8]) -> Option<Picture> {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP).ok()?;
    let image = if image.width() > MAX_SIDE || image.height() > MAX_SIDE {
        image.thumbnail(MAX_SIDE, MAX_SIDE)
    } else {
        image
    };
    let rgba = image.into_rgba8();
    Some(Picture {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::tests::saved_project;
    use freemapper::project::{MapPreviewRecord, map_preview_path};

    /// A WebP picture of `width` × `height` pixels.
    fn webp(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([10, 200, 30, 255]));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::WebP,
            )
            .unwrap();
        bytes
    }

    fn write_preview(dir: &Path, bytes: &[u8], fingerprint: &str) {
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(map_preview_path(dir), bytes).unwrap();
        let record = MapPreviewRecord {
            fingerprint: fingerprint.to_string(),
            content: ContentSettings::default(),
        };
        std::fs::write(
            dir.join("data/map-preview.json"),
            serde_json::to_vec(&record).unwrap(),
        )
        .unwrap();
    }

    fn fingerprint(dir: &Path) -> String {
        project_fingerprint(&ProjectFile::load(dir).unwrap()).unwrap()
    }

    #[test]
    fn a_folder_without_a_preview_has_none() {
        let (_root, dir) = saved_project();
        assert_eq!(load(&dir), Preview::None);
    }

    #[test]
    fn a_preview_of_the_saved_project_is_fresh() {
        let (_root, dir) = saved_project();
        write_preview(&dir, &webp(40, 20), &fingerprint(&dir));

        let Preview::Stored { picture, fresh, .. } = load(&dir) else {
            panic!("no preview");
        };

        assert!(fresh);
        assert_eq!((picture.width, picture.height), (40, 20));
        assert_eq!(picture.rgba.len(), 40 * 20 * 4);
    }

    #[test]
    fn the_preview_knows_the_content_settings_it_shows() {
        let (_root, dir) = saved_project();
        let record = freemapper::project::MapPreviewRecord {
            fingerprint: fingerprint(&dir),
            content: ContentSettings::with_profile(freemapper::build::content::Profile::Full),
        };
        write_preview(&dir, &webp(8, 8), &fingerprint(&dir));
        std::fs::write(
            dir.join("data/map-preview.json"),
            serde_json::to_vec(&record).unwrap(),
        )
        .unwrap();

        let Preview::Stored { content, .. } = load(&dir) else {
            panic!("no preview");
        };

        assert_eq!(content, record.content);
    }

    #[test]
    fn a_preview_of_another_project_state_is_stale() {
        let (_root, dir) = saved_project();
        write_preview(&dir, &webp(8, 8), "another fingerprint");

        let Preview::Stored { fresh, .. } = load(&dir) else {
            panic!("no preview");
        };

        assert!(!fresh);
    }

    #[test]
    fn an_image_without_its_record_is_no_preview() {
        let (_root, dir) = saved_project();
        std::fs::write(map_preview_path(&dir), webp(8, 8)).unwrap();

        assert_eq!(load(&dir), Preview::None);
    }

    #[test]
    fn a_picture_that_does_not_decode_is_no_preview() {
        let (_root, dir) = saved_project();
        write_preview(&dir, b"not a picture", &fingerprint(&dir));

        assert_eq!(load(&dir), Preview::None);
    }

    #[test]
    fn a_large_picture_is_scaled_down() {
        let (_root, dir) = saved_project();
        write_preview(&dir, &webp(3200, 1600), &fingerprint(&dir));

        let Preview::Stored { picture, .. } = load(&dir) else {
            panic!("no preview");
        };

        assert_eq!((picture.width, picture.height), (1600, 800));
    }
}
