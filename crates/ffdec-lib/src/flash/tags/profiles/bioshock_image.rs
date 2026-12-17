// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `BioshockImage.java`
//! (`flash/tags/profiles/bioshock/BioshockImage.java`):
//! DXT-compressed image tag (parse/write + pixel decode via
//! the `dxt` subset port). The Java `SerializableImage`
//! failures (1x1 transparent) port as `None` from
//! `pixels()`.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "UI16/UI32 tag fields bounded by the SWF stream"
)]

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::base::character_id_tag::CharacterIdTag;
use crate::flash::tags::base::image_tag::ImageTag;
use crate::flash::tags::tag::Tag;
use crate::flash::tags::tag_stub::remaining_payload_range;

use super::dxt;

/// BioshockImage tag (Java `BioshockImage`).
#[derive(Debug, Clone)]
pub struct BioshockImage {
    /// Base tag state (Java `ImageTag` superclass).
    pub tag: Tag,
    /// Character id (Java `characterID`).
    pub character_id: i32,
    /// Pixel width (Java `width`).
    pub width: i32,
    /// Pixel height (Java `height`).
    pub height: i32,
    /// Format id (Java `formatID`).
    pub format_id: i64,
    /// DXT image data (Java `imageData`).
    pub image_data: ByteArrayRange,
}

impl BioshockImage {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 512;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "BioshockImage";
    /// DXT1 format (Java `FORMAT_DXT1`).
    pub const FORMAT_DXT1: i64 = 0;
    /// DXT5 format (Java `FORMAT_DXT5`).
    pub const FORMAT_DXT5: i64 = 4;

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            width: 0,
            height: 0,
            format_id: 0,
            image_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` constructor /
    /// `readData`, `BioshockImage.java:63-73`).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let width = sis.read_ui16()?;
        let height = sis.read_ui16()?;
        let format_id = sis.read_ui32()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let image_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            width,
            height,
            format_id,
            image_data,
        })
    }

    /// Write tag payload (Java `getData`,
    /// `BioshockImage.java:76-83`).
    pub fn write_data(&self, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
        sos.write_ui16(self.character_id)?;
        sos.write_ui16(self.width)?;
        sos.write_ui16(self.height)?;
        sos.write_ui32(self.format_id)?;
        sos.write_range(&self.image_data);
        Ok(())
    }

    /// Decoded ARGB pixels (Java `getImage`,
    /// `BioshockImage.java:90-108`); `None` for the failed
    /// image case (unknown format / bad dims). Infallible
    /// shapes that Java would throw on (truncated DXT)
    /// also yield `None` here.
    #[must_use]
    pub fn pixels(&self) -> Option<Vec<u32>> {
        let data = self.image_data.get_range_data();
        match self.format_id {
            Self::FORMAT_DXT1 => dxt::decode_dxt1(self.width, self.height, &data),
            Self::FORMAT_DXT5 => dxt::decode_dxt5(self.width, self.height, &data),
            _ => None,
        }
    }
}

impl Default for BioshockImage {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterIdTag for BioshockImage {}

impl ImageTag for BioshockImage {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

#[cfg(test)]
mod tests {
    use super::BioshockImage;
    use crate::flash::helpers::byte_array_range::ByteArrayRange;

    #[test]
    fn dxt1_pixels_decode_via_tag() {
        let mut t = BioshockImage::new();
        t.width = 4;
        t.height = 4;
        t.format_id = BioshockImage::FORMAT_DXT1;
        t.image_data = ByteArrayRange::new(vec![0xFF, 0xFF, 0, 0, 0, 0, 0, 0].into());
        let px = t.pixels().expect("pixels");
        assert!(px.iter().all(|&p| p == 0xFFFF_FFFF));
    }

    #[test]
    fn unknown_format_is_failed_image() {
        let mut t = BioshockImage::new();
        t.width = 4;
        t.height = 4;
        t.format_id = 99;
        assert!(t.pixels().is_none());
    }
}
