// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DefineFontInfo2Tag`
//! (Java `FontInfoTag`).

use std::collections::HashMap;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::lang_code::LangCode;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::base::font_info_tag::FontInfoTag;
use super::tag::Tag;

/// DefineFontInfo2 tag (Java `DefineFontInfo2Tag`).
#[expect(
    clippy::struct_excessive_bools,
    reason = "DefineFontInfo2 fontFlags byte: smallText/shiftJIS/ANSI/italic/bold/wideCodes bits mirror the SWF spec fields in wire order"
)]
#[derive(Debug, Clone)]
pub struct DefineFontInfo2Tag {
    /// Base tag state (Java `FontInfoTag`).
    pub tag: Tag,
    /// Font id (Java `FontInfoTag.fontID`).
    pub font_id: i32,
    /// Font name (Java `fontName`, netstring).
    pub font_name: String,
    /// Reserved UB[2] (Java `reserved`).
    pub reserved: i32,
    /// Small-text flag (Java `fontFlagsSmallText`).
    pub font_flags_small_text: bool,
    /// Shift-JIS flag (Java `fontFlagsShiftJIS`).
    pub font_flags_shift_jis: bool,
    /// ANSI flag (Java `fontFlagsANSI`).
    pub font_flags_ansi: bool,
    /// Italic flag (Java `fontFlagsItalic`).
    pub font_flags_italic: bool,
    /// Bold flag (Java `fontFlagsBold`).
    pub font_flags_bold: bool,
    /// Wide-codes flag (Java `fontFlagsWideCodes`).
    pub font_flags_wide_codes: bool,
    /// Language code (Java `languageCode`).
    pub language_code: LangCode,
    /// Code table (Java `codeTable`: remaining
    /// UI16s).
    pub code_table: Vec<i32>,
}

impl DefineFontInfo2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 62;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineFontInfo2";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `fontName = "New Font Info Name"`,
    /// `languageCode = new LANGCODE()`, empty
    /// code table).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            font_id: 0,
            font_name: "New Font Info Name".to_string(),
            reserved: 0,
            font_flags_small_text: false,
            font_flags_shift_jis: false,
            font_flags_ansi: false,
            font_flags_italic: false,
            font_flags_bold: false,
            font_flags_wide_codes: false,
            language_code: LangCode::default(),
            code_table: Vec::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        let font_name = sis.read_net_string()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "(int) cast of the UB[2] reserved long"
        )]
        let reserved = sis.read_ub(2)? as i32;
        let font_flags_small_text = sis.read_ub(1)? == 1;
        let font_flags_shift_jis = sis.read_ub(1)? == 1;
        let font_flags_ansi = sis.read_ub(1)? == 1;
        let font_flags_italic = sis.read_ub(1)? == 1;
        let font_flags_bold = sis.read_ub(1)? == 1;
        let font_flags_wide_codes = sis.read_ub(1)? == 1;
        let language_code = sis.read_lang_code()?;
        let ct_len = sis.available() / 2;
        let mut code_table: Vec<i32> = Vec::new();
        for _ in 0..ct_len {
            code_table.push(sis.read_ui16()?);
        }
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            font_id,
            font_name,
            reserved,
            font_flags_small_text,
            font_flags_shift_jis,
            font_flags_ansi,
            font_flags_italic,
            font_flags_bold,
            font_flags_wide_codes,
            language_code,
            code_table,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`, mirroring the
    /// `DefineFontInfoTag` port).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(
        &self,
        needed: &mut std::collections::HashSet<i32, S>,
    ) {
        needed.insert(self.font_id);
    }

    /// Name properties (Java inherited from
    /// `FontInfoTag`: `fid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        self.font_info_name_properties(&self.tag.get_name_properties())
    }
}

impl Default for DefineFontInfo2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineFontInfo2Tag {
    fn get_character_id(&self) -> i32 {
        self.font_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.font_id = character_id;
    }
}

impl CharacterIdTag for DefineFontInfo2Tag {}

impl CharacterModifier for DefineFontInfo2Tag {}

impl FontInfoTag for DefineFontInfo2Tag {
    fn font_id(&self) -> i32 {
        self.font_id
    }

    fn set_font_id(&mut self, font_id: i32) {
        self.font_id = font_id;
    }

    fn get_code_table(&self) -> &Vec<i32> {
        &self.code_table
    }

    fn add_font_character(&mut self, index: i32, character: i32) {
        if character > 255 {
            self.font_flags_wide_codes = true;
        }
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        self.code_table.insert(index, character);
        self.tag.set_modified(true);
    }

    fn remove_font_character(&mut self, index: i32) {
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        self.code_table.remove(index);
        self.tag.set_modified(true);
    }

    fn get_font_name(&self) -> &str {
        &self.font_name
    }

    fn get_font_flags_bold(&self) -> bool {
        self.font_flags_bold
    }

    fn set_font_flags_bold(&mut self, value: bool) {
        self.font_flags_bold = value;
    }

    fn get_font_flags_italic(&self) -> bool {
        self.font_flags_italic
    }

    fn set_font_flags_italic(&mut self, value: bool) {
        self.font_flags_italic = value;
    }

    fn is_shift_jis(&self) -> bool {
        self.font_flags_shift_jis
    }

    fn is_ansi(&self) -> bool {
        self.font_flags_ansi
    }
}
