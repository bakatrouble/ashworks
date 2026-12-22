// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineBitsJPEG3Tag`.
//! Documented deferrals: image decoding/rendering,
//! `getImageFormat` transparency promotion and the
//! `setImageAlpha` JPEG/dimension validation (Java
//! recompresses the alpha; the port compresses
//! with flate2 and skips validation).

use std::io::Write as _;
use std::sync::Arc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::alone_tag::AloneTag;
use super::base::character_id_tag::CharacterIdTag;
use super::base::has_separate_alpha_channel::HasSeparateAlphaChannel;
use super::base::image_tag::ImageTag;
use super::tag::Tag;

/// Zlib-inflate a range (Java
/// `SWFInputStream.uncompressByteArray`; empty on
/// failure — documented deviation, Java throws).
pub(crate) fn zlib_decompress_range(range: &ByteArrayRange) -> Vec<u8> {
    let bytes = range.get_range_data();
    SwfInputStream::uncompress_byte_array(&bytes, 0, bytes.len()).unwrap_or_default()
}

/// Zlib-compress bytes into a range (Java
/// `setImageAlpha` compression step).
pub(crate) fn zlib_compress_range(data: &[u8]) -> ByteArrayRange {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = encoder.write_all(data);
    let compressed = encoder.finish().unwrap_or_default();
    ByteArrayRange::new(Arc::from(compressed))
}

/// DefineBitsJPEG3 tag (Java `DefineBitsJPEG3Tag`).
#[derive(Debug, Clone)]
pub struct DefineBitsJpeg3Tag {
    /// Base tag state (Java `ImageTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `ImageTag.characterID`).
    pub character_id: i32,
    /// Alpha data offset (Java `alphaDataOffset`).
    pub alpha_data_offset: i64,
    /// Image data (Java `imageData`).
    pub image_data: ByteArrayRange,
    /// Bitmap alpha data (Java `bitmapAlphaData`).
    pub bitmap_alpha_data: ByteArrayRange,
}

impl DefineBitsJpeg3Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 35;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineBitsJPEG3";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `bitmapAlphaData = ByteArrayRange.EMPTY`,
    /// `forceWriteAsLong = true`; next-id/empty-image
    /// deferred as in `DefineBitsTag`).
    #[must_use]
    pub fn new() -> Self {
        let mut tag = Tag::new(Self::ID, Self::NAME, None);
        tag.set_force_write_as_long(true);
        Self {
            tag,
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            alpha_data_offset: 0,
            image_data: ByteArrayRange::empty(),
            bitmap_alpha_data: ByteArrayRange::empty(),
        }
    }

    /// Parts constructor (Java `(SWF, data,
    /// characterID, imageData)` constructor).
    #[must_use]
    pub fn with_parts(tag: Tag, character_id: i32, image_data: Vec<u8>) -> Self {
        Self {
            tag,
            export_name: None,
            class_names: Vec::new(),
            character_id,
            alpha_data_offset: 0,
            image_data: ByteArrayRange::new(Arc::from(image_data)),
            bitmap_alpha_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let payload_total = sis.available();
        let character_id = sis.read_ui16()?;
        let alpha_data_offset = sis.read_ui32()?;
        let header_len = data.get_length() - i32::try_from(payload_total).unwrap_or(i32::MAX);
        let image_len = usize::try_from(alpha_data_offset).unwrap_or(usize::MAX);
        let image_data = data.get_sub_range(
            usize::try_from(i64::from(header_len) + sis.get_pos()).unwrap_or(0),
            image_len,
        );
        sis.skip_bytes_ex(alpha_data_offset)?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let bitmap_alpha_data =
            super::tag_stub::remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            alpha_data_offset,
            image_data,
            bitmap_alpha_data,
        })
    }
}

impl Default for DefineBitsJpeg3Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageTag for DefineBitsJpeg3Tag {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineBitsJpeg3Tag {}

impl AloneTag for DefineBitsJpeg3Tag {}

impl HasSeparateAlphaChannel for DefineBitsJpeg3Tag {
    fn has_alpha_channel(&self) -> bool {
        self.bitmap_alpha_data.get_length() > 0
    }

    fn get_image_alpha(&self) -> Vec<u8> {
        zlib_decompress_range(&self.bitmap_alpha_data)
    }

    fn set_image_alpha(&mut self, data: Vec<u8>) {
        self.bitmap_alpha_data = zlib_compress_range(&data);
    }
}
