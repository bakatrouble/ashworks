// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineTextFormatTag`
//! (serialization deferred with the reflective tag
//! machinery).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::rect::Rect;
use crate::flash::types::text::format::text_format_record::TextFormatRecord;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// DefineTextFormat tag (Java `DefineTextFormatTag`).
#[derive(Debug, Clone)]
pub struct DefineTextFormatTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Text id (Java `textId`).
    pub text_id: i32,
    /// Bounds (Java `bounds`).
    pub bounds: Rect,
    /// Format records (Java `records`).
    pub records: Vec<TextFormatRecord>,
}

impl DefineTextFormatTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 42;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineTextFormat";

    /// Fresh tag (Java `(SWF)` constructor; records
    /// start empty like the Java field initializer).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            text_id: 0,
            bounds: Rect::default(),
            records: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let text_id = sis.read_ui16()?;
        let bounds = sis.read_rect()?;
        let records = sis.read_text_format_records()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            text_id,
            bounds,
            records,
        })
    }
}

impl Default for DefineTextFormatTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineTextFormatTag {
    fn get_character_id(&self) -> i32 {
        self.text_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.text_id = character_id;
    }
}

impl CharacterIdTag for DefineTextFormatTag {}

impl CharacterModifier for DefineTextFormatTag {}
