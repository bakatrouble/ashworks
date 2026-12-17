// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineFont4Tag`
//! (Java `FontTag`; raw embedded font data kept
//! as bytes, serialization deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;

/// DefineFont4 tag (Java `DefineFont4Tag`).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java fields are individual flag booleans"
)]
#[derive(Debug, Clone)]
pub struct DefineFont4Tag {
    /// Base tag state (Java `FontTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Font id (Java `fontID`).
    pub font_id: i32,
    /// Reserved UB[5] (Java `reserved`).
    pub reserved: i32,
    /// Has font data flag (Java `fontFlagsHasFontData`).
    pub font_flags_has_font_data: bool,
    /// Italic flag (Java `fontFlagsItalic`).
    pub font_flags_italic: bool,
    /// Bold flag (Java `fontFlagsBold`).
    pub font_flags_bold: bool,
    /// Font name (Java `fontName`).
    pub font_name: String,
    /// Raw font data (Java `fontData`).
    pub font_data: ByteArrayRange,
}

impl DefineFont4Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 91;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineFont4";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `FontTag`; empty font data).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            font_id: 0,
            reserved: 0,
            font_flags_has_font_data: false,
            font_flags_italic: false,
            font_flags_bold: false,
            font_name: String::new(),
            font_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the UB[5] reserved long"
        )]
        let reserved = sis.read_ub(5)? as i32;
        let font_flags_has_font_data = sis.read_ub(1)? == 1;
        let font_flags_italic = sis.read_ub(1)? == 1;
        let font_flags_bold = sis.read_ub(1)? == 1;
        let font_name = sis.read_string()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let font_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            font_id,
            reserved,
            font_flags_has_font_data,
            font_flags_italic,
            font_flags_bold,
            font_name,
            font_data,
        })
    }
}

impl Default for DefineFont4Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineFont4Tag {
    fn get_character_id(&self) -> i32 {
        self.font_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.font_id = character_id;
    }
}

impl CharacterIdTag for DefineFont4Tag {}

impl CharacterTag for DefineFont4Tag {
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
