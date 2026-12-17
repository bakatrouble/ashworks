// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineExternalImage`
//! (Java `AbstractGfxImageTag`/`ImageTag`;
//! image decoding deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::base::character_id_tag::CharacterIdTag;
use super::super::base::image_tag::ImageTag;
use super::super::tag::Tag;

/// DefineExternalImage GFX tag (Java
/// `DefineExternalImage`).
#[derive(Debug, Clone)]
pub struct DefineExternalImage {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterID`).
    pub character_id: i32,
    /// Bitmap format (Java `bitmapFormat`).
    pub bitmap_format: i32,
    /// Target width (Java `targetWidth`).
    pub target_width: i32,
    /// Target height (Java `targetHeight`).
    pub target_height: i32,
    /// Short format flag (Java `shortFormat`;
    /// true when no file name follows).
    pub short_format: bool,
    /// Export name (Java `exportName`, netstring).
    pub export_name: String,
    /// File name (Java `fileName`, netstring tail).
    pub file_name: Option<String>,
}

impl DefineExternalImage {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1001;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineExternalImage";

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            bitmap_format: 0,
            target_width: 0,
            target_height: 0,
            short_format: false,
            export_name: String::new(),
            file_name: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let bitmap_format = sis.read_ui16()?;
        let target_width = sis.read_ui16()?;
        let target_height = sis.read_ui16()?;
        let export_name = sis.read_net_string()?;
        let (file_name, short_format) = if sis.available() > 0 {
            (Some(sis.read_net_string()?), false)
        } else {
            (None, true)
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            bitmap_format,
            target_width,
            target_height,
            short_format,
            export_name,
            file_name,
        })
    }
}

impl Default for DefineExternalImage {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterIdTag for DefineExternalImage {}

impl ImageTag for DefineExternalImage {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}
