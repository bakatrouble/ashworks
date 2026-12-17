// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineExternalImage2`
//! (Java `AbstractGfxImageTag`; image decoding
//! deferred; `extraData` tail captured when
//! present).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::base::character_id_tag::CharacterIdTag;
use super::super::base::image_tag::ImageTag;
use super::super::tag::Tag;
use super::super::tag_stub::remaining_payload_range;

/// DefineExternalImage2 GFX tag (Java
/// `DefineExternalImage2`).
#[derive(Debug, Clone)]
pub struct DefineExternalImage2 {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Image id (Java `imageID`).
    pub image_id: i32,
    /// Id type (Java `idType`).
    pub id_type: i32,
    /// Bitmap format (Java `bitmapFormat`).
    pub bitmap_format: i32,
    /// Target width (Java `targetWidth`).
    pub target_width: i32,
    /// Target height (Java `targetHeight`).
    pub target_height: i32,
    /// Export name (Java `exportName`, netstring).
    pub export_name: String,
    /// File name (Java `fileName`, netstring).
    pub file_name: String,
    /// Extra trailing data (Java `extraData`;
    /// usually one zero byte upstream).
    pub extra_data: Option<ByteArrayRange>,
}

impl DefineExternalImage2 {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1009;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineExternalImage2";

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            image_id: 0,
            id_type: 0,
            bitmap_format: 0,
            target_width: 0,
            target_height: 0,
            export_name: String::new(),
            file_name: String::new(),
            extra_data: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let image_id = sis.read_ui16()?;
        let id_type = sis.read_ui16()?;
        let bitmap_format = sis.read_ui16()?;
        let target_width = sis.read_ui16()?;
        let target_height = sis.read_ui16()?;
        let export_name = sis.read_net_string()?;
        let file_name = sis.read_net_string()?;
        let extra_data = if sis.available() > 0 {
            let consumed = sis.get_pos();
            let available = sis.available();
            let captured = remaining_payload_range(&data, consumed, available);
            sis.skip_bytes(available);
            Some(captured)
        } else {
            None
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            image_id,
            id_type,
            bitmap_format,
            target_width,
            target_height,
            export_name,
            file_name,
            extra_data,
        })
    }
}

impl Default for DefineExternalImage2 {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterIdTag for DefineExternalImage2 {}

impl ImageTag for DefineExternalImage2 {
    fn image_character_id(&self) -> i32 {
        self.image_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.image_id = character_id;
    }
}
