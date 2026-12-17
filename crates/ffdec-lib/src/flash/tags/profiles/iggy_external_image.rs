// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `IggyExternalImage.java`
//! (`flash/tags/profiles/iggy/IggyExternalImage.java`):
//! externalized bitmap tag (parse/write, lines 74-139).
//! Resource-file resolution (`getResourceFile`, lines
//! 145+) and replacement-image rendering are app-level
//! (source-directory state) and deferred; the stored fields
//! port 1:1.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "UI8/UI16/UI32 tag fields bounded by the SWF stream"
)]

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::base::character_id_tag::CharacterIdTag;
use crate::flash::tags::base::image_tag::ImageTag;
use crate::flash::tags::tag::Tag;
use crate::flash::tags::tag_stub::remaining_payload_range;

/// IggyExternalImage tag (Java `IggyExternalImage`).
#[derive(Debug, Clone)]
pub struct IggyExternalImage {
    /// Base tag state (Java `ImageTag` superclass).
    pub tag: Tag,
    /// Character id (Java `characterID`).
    pub character_id: i32,
    /// Pixel width (Java `width`, default 1).
    pub width: i32,
    /// Pixel height (Java `height`, default 1).
    pub height: i32,
    /// Pixel format (Java `pixelFormat`, default 4).
    pub pixel_format: i32,
    /// Original tag code (Java `originalTag`, default 36).
    pub original_tag: i32,
    /// Original bitmap format (Java `originalBitmapFormat`,
    /// default 5).
    pub original_bitmap_format: i32,
    /// Original data length (Java `originalDataLength`).
    pub original_data_length: i64,
    /// Scale X (Java `scaleX`, default 1).
    pub scale_x: f32,
    /// Scale Y (Java `scaleY`, default 1).
    pub scale_y: f32,
    /// Offset X (Java `offsetX`).
    pub offset_x: f32,
    /// Offset Y (Java `offsetY`).
    pub offset_y: f32,
    /// External file name (Java `fileName`).
    pub file_name: String,
    /// Resource type (Java `resourceType`).
    pub resource_type: i32,
    /// Resource offset, -1 for none (Java `resourceOffset`).
    pub resource_offset: i64,
    /// Resource format (Java `resourceFormat`, default 65535).
    pub resource_format: i32,
    /// Resource width (Java `resourceWidth`).
    pub resource_width: i32,
    /// Resource height (Java `resourceHeight`).
    pub resource_height: i32,
    /// Replacement image bytes (Java `replacementImage`).
    pub replacement_image: ByteArrayRange,
}

impl IggyExternalImage {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 513;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "IggyExternalImage";

    /// Fresh tag (Java `(SWF)` constructor field defaults,
    /// lines 41-68; next-character-id allocation deferred
    /// as 0, per the other image tags).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            width: 1,
            height: 1,
            pixel_format: 4,
            original_tag: 36,
            original_bitmap_format: 5,
            original_data_length: 0,
            scale_x: 1.0,
            scale_y: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            file_name: String::new(),
            resource_type: 0,
            resource_offset: -1,
            resource_format: 65535,
            resource_width: 0,
            resource_height: 0,
            replacement_image: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `readData`, lines 88-116).
    /// Version != 1 and truncated/trailing replacement data
    /// surface as `EndOfStreamException` (Java `IOException`).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let version = sis.read_ui8()?;
        if version != 1 {
            return Err(EndOfStreamException::new());
        }
        let character_id = sis.read_ui16()?;
        let width = sis.read_ui16()?;
        let height = sis.read_ui16()?;
        let pixel_format = sis.read_ui8()?;
        let original_tag = sis.read_ui8()?;
        let original_bitmap_format = sis.read_ui8()?;
        let original_data_length = sis.read_ui32()?;
        let scale_x = sis.read_float()?;
        let scale_y = sis.read_float()?;
        let offset_x = sis.read_float()?;
        let offset_y = sis.read_float()?;
        let file_name = sis.read_string()?;
        let resource_type = sis.read_ui8()?;
        let mut resource_offset = sis.read_ui32()?;
        if resource_offset == 0xFFFF_FFFF {
            resource_offset = -1;
        }
        let resource_format = sis.read_ui16()?;
        let resource_width = sis.read_ui16()?;
        let resource_height = sis.read_ui16()?;
        let length = sis.read_ui32()?;
        if length < 0 || length > sis.available() {
            return Err(EndOfStreamException::new());
        }
        let consumed = sis.get_pos();
        let replacement_image = remaining_payload_range(&data, consumed, length);
        sis.skip_bytes(length);
        if sis.available() != 0 {
            return Err(EndOfStreamException::new());
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            width,
            height,
            pixel_format,
            original_tag,
            original_bitmap_format,
            original_data_length,
            scale_x,
            scale_y,
            offset_x,
            offset_y,
            file_name,
            resource_type,
            resource_offset,
            resource_format,
            resource_width,
            resource_height,
            replacement_image,
        })
    }

    /// Write tag payload (Java `getData`, lines 118-139).
    pub fn write_data(&self, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
        sos.write_ui8(1)?;
        sos.write_ui16(self.character_id)?;
        sos.write_ui16(self.width)?;
        sos.write_ui16(self.height)?;
        sos.write_ui8(self.pixel_format)?;
        sos.write_ui8(self.original_tag)?;
        sos.write_ui8(self.original_bitmap_format)?;
        sos.write_ui32(self.original_data_length)?;
        sos.write_float(self.scale_x)?;
        sos.write_float(self.scale_y)?;
        sos.write_float(self.offset_x)?;
        sos.write_float(self.offset_y)?;
        sos.write_string(&self.file_name)?;
        sos.write_ui8(self.resource_type)?;
        sos.write_ui32(if self.resource_offset < 0 {
            0xFFFF_FFFF
        } else {
            self.resource_offset
        })?;
        sos.write_ui16(self.resource_format)?;
        sos.write_ui16(self.resource_width)?;
        sos.write_ui16(self.resource_height)?;
        sos.write_ui32(i64::from(self.replacement_image.get_length()))?;
        sos.write_range(&self.replacement_image);
        Ok(())
    }
}

impl Default for IggyExternalImage {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterIdTag for IggyExternalImage {}

impl ImageTag for IggyExternalImage {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

#[cfg(test)]
mod tests {
    use super::IggyExternalImage;
    use crate::flash::helpers::byte_array_range::ByteArrayRange;
    use crate::flash::swf_input_stream::SwfInputStream;
    use crate::flash::swf_output_stream::SwfOutputStream;

    #[test]
    fn round_trip_parse_write() {
        let mut t = IggyExternalImage::new();
        t.character_id = 12;
        t.width = 64;
        t.height = 32;
        t.file_name = "tex.dds".into();
        t.replacement_image = ByteArrayRange::new(vec![9, 8, 7].into());
        let mut sos = SwfOutputStream::new(8, "UTF-8");
        t.write_data(&mut sos).expect("write");
        let bytes = sos.finish();
        let data = ByteArrayRange::new(bytes.clone().into());
        let mut sis = SwfInputStream::new(&bytes);
        let parsed = IggyExternalImage::from_data(&mut sis, data).expect("parse");
        assert_eq!(parsed.character_id, 12);
        assert_eq!(parsed.width, 64);
        assert_eq!(parsed.file_name, "tex.dds");
        assert_eq!(parsed.resource_offset, -1);
        assert_eq!(parsed.replacement_image.get_range_data(), vec![9, 8, 7]);
        assert_eq!(parsed.original_tag, 36);
    }

    #[test]
    fn bad_version_rejected() {
        let bytes = vec![2u8, 0, 0];
        let data = ByteArrayRange::new(bytes.clone().into());
        let mut sis = SwfInputStream::new(&bytes);
        assert!(IggyExternalImage::from_data(&mut sis, data).is_err());
    }
}
