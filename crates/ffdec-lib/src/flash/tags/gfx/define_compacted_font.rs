// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (parse core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineCompactedFont`.
//! The GFx `FontType` payload parses on read
//! (slice 6e-43); the raw blob is also retained
//! for the later serialization slice (Java
//! regenerates it on write).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::gfx::font_type::FontType;
use crate::flash::types::gfx::gfx_input_stream::GFxInputStream;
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
    /// Raw GFx font blob (retained for the
    /// serialization slice; Java regenerates).
    pub font_data: ByteArrayRange,
    /// Parsed fonts (Java `fonts`; normally one).
    pub fonts: Vec<FontType>,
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
            fonts: vec![FontType::default()],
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
        let mut gis = GFxInputStream::new(&font_data);
        let mut fonts: Vec<FontType> = Vec::new();
        while gis.available() > 0 {
            fonts.push(FontType::from_data(&mut gis)?);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            font_id,
            font_data,
            fonts,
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
