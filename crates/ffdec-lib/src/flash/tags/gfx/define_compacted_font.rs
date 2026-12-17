// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineCompactedFont`.
//! Documented deferral: the GFx `FontType` payload
//! parsing (`types/gfx/FontType` +
//! `GFxInputStream`) lands in a later slice; the
//! font blob is captured raw here.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::super::base::character_id_tag::CharacterIdTag;
use super::super::tag::Tag;
use super::super::tag_stub::remaining_payload_range;

/// DefineCompactedFont GFX tag (Java
/// `DefineCompactedFont`).
#[derive(Debug, Clone)]
pub struct DefineCompactedFont {
    /// Base tag state (Java `FontTag` superclass).
    pub tag: Tag,
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Raw GFx font blob (Java `fonts` FontType
    /// list, parsing deferred).
    pub font_data: ByteArrayRange,
}

impl DefineCompactedFont {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1005;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineCompactedFont";

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            font_id: 0,
            font_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor:
    /// fontId, then the FontType blob).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let font_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            font_id,
            font_data,
        })
    }
}

impl Default for DefineCompactedFont {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineCompactedFont {
    fn get_character_id(&self) -> i32 {
        self.font_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.font_id = character_id;
    }
}

impl CharacterIdTag for DefineCompactedFont {}
