// SPDX-License-Identifier: LGPL-3.0-or-later
//! Bitmap character lowering (decode, transcode, dedupe).

use crate::xfl_sprite::Lowerer;

impl<'a> Lowerer<'a> {
    /// Bitmap character for one package-relative source, deduped
    /// by (width, height, zlib payload). `None` gates: no resolver,
    /// missing file, or undecodable bytes.
    pub(crate) fn bitmap_char(&mut self, source: &str) -> Option<u16> {
        // Name-form references read through the item's href;
        // href-form and unregistered sources read verbatim.
        let file_source = self.bitmap_hrefs.get(source).map_or(source, String::as_str);
        let Some(bytes) = self
            .file_resolver
            .as_ref()
            .and_then(|read| read(file_source))
        else {
            self.note_gate(format!(
                "bitmap '{source}': package entry '{file_source}' is missing or unreadable"
            ));
            return None;
        };
        if let Some(choice) = self.bitmap_media.get(source).copied()
            && choice.imported_jpeg
        {
            // Imported JPEG bytes publish verbatim.
            let asset = match ash_media::image::transcode_jpeg(&bytes) {
                Ok(asset) => asset,
                Err(error) => {
                    self.note_gate(format!(
                        "bitmap '{source}' ('{file_source}'): imported JPEG is not decodable: {error}"
                    ));
                    return None;
                }
            };
            if let Some(id) = self.imported_jpeg_ids.get(&asset.data) {
                return Some(*id);
            }
            let id = self.alloc()?;
            self.imported_jpeg_ids.insert(asset.data.clone(), id);
            let data: &'a [u8] = Box::leak(asset.data.into_boxed_slice());
            self.defs.push(swf::Tag::DefineBitsJpeg2 {
                id,
                jpeg_data: data,
            });
            return Some(id);
        }
        if let Some(choice) = self.bitmap_media.get(source).copied()
            && choice.jpeg
        {
            let asset = match ash_media::image::transcode_jpeg3(&bytes, choice.quality) {
                Ok(asset) => asset,
                Err(error) => {
                    self.note_gate(format!(
                        "bitmap '{source}' ('{file_source}'): image is not decodable for JPEG publish: {error}"
                    ));
                    return None;
                }
            };
            let key = (
                asset.width,
                asset.height,
                asset.jpeg_data.clone(),
                asset.alpha_data.clone(),
            );
            if let Some(id) = self.jpeg_ids.get(&key) {
                return Some(*id);
            }
            let id = self.alloc()?;
            self.jpeg_ids.insert(key, id);
            let data: &'a [u8] = Box::leak(asset.jpeg_data.into_boxed_slice());
            let alpha_data: &'a [u8] = Box::leak(asset.alpha_data.into_boxed_slice());
            self.defs
                .push(swf::Tag::DefineBitsJpeg3(swf::DefineBitsJpeg3 {
                    id,
                    version: 3,
                    deblocking: swf::Fixed8::ZERO,
                    data,
                    alpha_data,
                }));
            return Some(id);
        }
        let asset = match ash_media::image::transcode_png(&bytes) {
            Ok(asset) => asset,
            Err(error) => {
                self.note_gate(format!(
                    "bitmap '{source}' ('{file_source}'): image is not decodable: {error}"
                ));
                return None;
            }
        };
        let zlib = ash_media::zlib::zlib_compress_best(&asset.argb);
        let key = (asset.width, asset.height, zlib.clone());
        if let Some(id) = self.bitmap_ids.get(&key) {
            return Some(*id);
        }
        let id = self.alloc()?;
        self.bitmap_ids.insert(key, id);
        // Tags borrow with the input lifetime; the generated
        // payload is leaked (few chars per run; same pattern as
        // `initial_text` in xfl_text).
        let data: &'a [u8] = Box::leak(zlib.into_boxed_slice());
        self.defs
            .push(swf::Tag::DefineBitsLossless(swf::DefineBitsLossless {
                version: 2,
                id,
                format: swf::BitmapFormat::Rgb32,
                width: asset.width,
                height: asset.height,
                data,
            }));
        Some(id)
    }
}
