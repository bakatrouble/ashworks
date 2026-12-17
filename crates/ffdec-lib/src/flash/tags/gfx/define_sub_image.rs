// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineSubImage`
//! (Java `AbstractGfxImageTag`; image decoding
//! deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::base::character_id_tag::CharacterIdTag;
use super::super::base::image_tag::ImageTag;
use super::super::tag::Tag;

/// DefineSubImage GFX tag (Java `DefineSubImage`).
#[derive(Debug, Clone)]
pub struct DefineSubImage {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterID`).
    pub character_id: i32,
    /// Image id (Java `imageId`).
    pub image_id: i32,
    /// X1 (Java `x1`).
    pub x1: i32,
    /// Y1 (Java `y1`).
    pub y1: i32,
    /// X2 (Java `x2`).
    pub x2: i32,
    /// Y2 (Java `y2`).
    pub y2: i32,
}

impl DefineSubImage {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1008;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineSubImage";

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            image_id: 0,
            x1: 0,
            y1: 0,
            x2: 0,
            y2: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let image_id = sis.read_ui16()?;
        let x1 = sis.read_ui16()?;
        let y1 = sis.read_ui16()?;
        let x2 = sis.read_ui16()?;
        let y2 = sis.read_ui16()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            image_id,
            x1,
            y1,
            x2,
            y2,
        })
    }
}

impl Default for DefineSubImage {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterIdTag for DefineSubImage {}

impl ImageTag for DefineSubImage {
    fn image_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_image_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}
