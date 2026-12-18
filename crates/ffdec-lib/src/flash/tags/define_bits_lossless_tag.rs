// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineBitsLosslessTag`.
//! Documented deferrals: zlib bitmap decompression
//! into color-map/bitmap pixel data (the raw
//! `zlibBitmapData` is retained, like upstream's
//! lazy `decompressed` flag initial state).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::alone_tag::AloneTag;
use super::base::character_id_tag::CharacterIdTag;
use super::base::image_tag::ImageTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// DefineBitsLossless tag (Java `DefineBitsLosslessTag`).
#[derive(Debug, Clone)]
pub struct DefineBitsLosslessTag {
    /// Base tag state (Java `ImageTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `ImageTag.characterID`).
    pub character_id: i32,
    /// Bitmap format (Java `bitmapFormat`).
    pub bitmap_format: i32,
    /// Bitmap width (Java `bitmapWidth`).
    pub bitmap_width: i32,
    /// Bitmap height (Java `bitmapHeight`).
    pub bitmap_height: i32,
    /// Color table size (Java `bitmapColorTableSize`,
    /// colormapped only).
    pub bitmap_color_table_size: i32,
    /// Zlib bitmap data (Java `zlibBitmapData`).
    pub zlib_bitmap_data: ByteArrayRange,
}

impl DefineBitsLosslessTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 20;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineBitsLossless";

    /// 8-bit colormapped format (Java
    /// `FORMAT_8BIT_COLORMAPPED`).
    pub const FORMAT_8BIT_COLORMAPPED: i32 = 3;
    /// 15-bit RGB format (Java `FORMAT_15BIT_RGB`).
    pub const FORMAT_15BIT_RGB: i32 = 4;
    /// 24-bit RGB format (Java `FORMAT_24BIT_RGB`).
    pub const FORMAT_24BIT_RGB: i32 = 5;

    /// Fresh tag (Java `(SWF)` constructor via
    /// `ImageTag`; next-id deferred as in
    /// `DefineBitsTag`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            bitmap_format: 0,
            bitmap_width: 0,
            bitmap_height: 0,
            bitmap_color_table_size: 0,
            zlib_bitmap_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let bitmap_format = sis.read_ui8()?;
        let bitmap_width = sis.read_ui16()?;
        let bitmap_height = sis.read_ui16()?;
        let bitmap_color_table_size = if bitmap_format == Self::FORMAT_8BIT_COLORMAPPED {
            sis.read_ui8()?
        } else {
            0
        };
        let consumed = sis.get_pos();
        let available = sis.available();
        let zlib_bitmap_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            bitmap_format,
            bitmap_width,
            bitmap_height,
            bitmap_color_table_size,
            zlib_bitmap_data,
        })
    }
}

impl Default for DefineBitsLosslessTag {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageTag for DefineBitsLosslessTag {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineBitsLosslessTag {}

impl AloneTag for DefineBitsLosslessTag {}
