// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineBitsJPEG2Tag`
//! (deferrals as `DefineBitsTag`).

use std::sync::Arc;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::base::alone_tag::AloneTag;
use super::base::character_id_tag::CharacterIdTag;
use super::base::image_tag::ImageTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// DefineBitsJPEG2 tag (Java `DefineBitsJPEG2Tag`).
#[derive(Debug, Clone)]
pub struct DefineBitsJpeg2Tag {
    /// Base tag state (Java `ImageTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `ImageTag.characterID`).
    pub character_id: i32,
    /// Image data (Java `imageData`).
    pub image_data: ByteArrayRange,
}

impl DefineBitsJpeg2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 21;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineBitsJPEG2";

    /// Fresh tag (Java `(SWF)` constructor:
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
            image_data: ByteArrayRange::empty(),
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
            image_data: ByteArrayRange::new(Arc::from(image_data)),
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
        let image_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            image_data,
        })
    }

    /// Image bytes (Java `getData` payload).
    #[must_use]
    pub fn get_data(&self) -> Vec<u8> {
        self.image_data.get_range_data()
    }
}

impl Default for DefineBitsJpeg2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageTag for DefineBitsJpeg2Tag {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineBitsJpeg2Tag {}

impl AloneTag for DefineBitsJpeg2Tag {}
