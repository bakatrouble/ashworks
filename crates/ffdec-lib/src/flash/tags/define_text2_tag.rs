// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineText2Tag`
//! (Java `StaticTextTag`; fresh-ctor next-id
//! allocation ports as 0, documented as in the
//! bitmap tags).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rect::Rect;
use crate::flash::types::text_record::TextRecord;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;

/// DefineText2 tag (Java `DefineText2Tag`).
#[derive(Debug, Clone)]
pub struct DefineText2Tag {
    /// Base tag state (Java `StaticTextTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `StaticTextTag.characterID`).
    pub character_id: i32,
    /// Glyph bits (Java `StaticTextTag.glyphBits`).
    pub glyph_bits: i32,
    /// Advance bits (Java `StaticTextTag.advanceBits`).
    pub advance_bits: i32,
    /// Text bounds (Java `StaticTextTag.textBounds`).
    pub text_bounds: Rect,
    /// Text matrix (Java `StaticTextTag.textMatrix`).
    pub text_matrix: Matrix,
    /// Text records (Java `StaticTextTag.textRecords`).
    pub text_records: Vec<TextRecord>,
}

impl DefineText2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 33;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineText2";
    /// Text number (Java `getTextNum`).
    pub const TEXT_NUM: i32 = 2;

    /// Fresh tag (Java `(SWF)` constructor:
    /// bounds/matrix defaults, empty records,
    /// `glyphBits = advanceBits = 0`; next-id
    /// allocation deferred as 0).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            glyph_bits: 0,
            advance_bits: 0,
            text_bounds: Rect::default(),
            text_matrix: Matrix::default(),
            text_records: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor via `StaticTextTag.readData`).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let text_bounds = sis.read_rect()?;
        let text_matrix = sis.read_matrix()?;
        let glyph_bits = sis.read_ui8()?;
        let advance_bits = sis.read_ui8()?;
        let text_records = sis.read_text_record_list(Self::TEXT_NUM, glyph_bits, advance_bits)?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            glyph_bits,
            advance_bits,
            text_bounds,
            text_matrix,
            text_records,
        })
    }

    /// Text number (Java `getTextNum` returns
    /// 2, DefineText2Tag.java:81-83).
    #[must_use]
    pub const fn get_text_num(&self) -> i32 {
        2
    }

    /// Needed characters (Java `TextTag`: own id
    /// plus record font ids — documented core).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        for record in &self.text_records {
            if record.style_flags_has_font {
                needed.insert(record.font_id);
            }
        }
    }
}

impl Default for DefineText2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineText2Tag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineText2Tag {}

impl CharacterTag for DefineText2Tag {
    fn export_name(&self) -> &Option<String> {
        &self.export_name
    }

    fn export_name_mut(&mut self) -> &mut Option<String> {
        &mut self.export_name
    }

    fn class_names(&self) -> &Vec<String> {
        &self.class_names
    }

    fn class_names_mut(&mut self) -> &mut Vec<String> {
        &mut self.class_names
    }
}
