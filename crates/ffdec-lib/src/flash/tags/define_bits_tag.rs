// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineBitsTag`.
//! Documented deferrals: the `ImageTag` image
//! accessors and the change-listener behavior;
//! the fresh constructor's next-character-id
//! allocation and empty-image generation (SWF
//! container/AWT pending) port as `0`/empty.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::character_id_tag::CharacterIdTag;
use super::base::image_tag::ImageTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// DefineBits tag (Java `DefineBitsTag`).
#[derive(Debug, Clone)]
pub struct DefineBitsTag {
    /// Base tag state (Java `ImageTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `ImageTag.characterID`).
    pub character_id: i32,
    /// JPEG data (Java `jpegData`).
    pub jpeg_data: ByteArrayRange,
}

impl DefineBitsTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 6;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineBits";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `jpegData = ByteArrayRange.EMPTY`,
    /// `forceWriteAsLong = true`; next-id deferred).
    #[must_use]
    pub fn new() -> Self {
        let mut tag = Tag::new(Self::ID, Self::NAME, None);
        tag.set_force_write_as_long(true);
        Self {
            tag,
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            jpeg_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let jpeg_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            jpeg_data,
        })
    }

    /// Image data bytes (Java `getData` writes
    /// UI16 id + `jpegData`).
    #[must_use]
    pub fn get_data(&self) -> Vec<u8> {
        self.jpeg_data.get_range_data()
    }
}

impl Default for DefineBitsTag {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageTag for DefineBitsTag {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineBitsTag {}
