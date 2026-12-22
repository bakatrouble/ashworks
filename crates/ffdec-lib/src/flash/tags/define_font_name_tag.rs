// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.DefineFontNameTag`.

use std::collections::{HashMap, HashSet};

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// DefineFontName tag (Java `DefineFontNameTag`).
#[derive(Debug, Clone)]
pub struct DefineFontNameTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Font id (Java `fontId`).
    pub font_id: i32,
    /// Font name (Java `fontName`).
    pub font_name: String,
    /// Font copyright (Java `fontCopyright`).
    pub font_copyright: String,
}

impl DefineFontNameTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 88;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineFontName";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `fontName = "New Font Name"`,
    /// `fontCopyright = "Copyright text"`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            font_id: 0,
            font_name: "New Font Name".to_string(),
            font_copyright: "Copyright text".to_string(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let font_id = sis.read_ui16()?;
        let font_name = sis.read_string()?;
        let font_copyright = sis.read_string()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            font_id,
            font_name,
            font_copyright,
        })
    }

    /// Name properties (Java `getNameProperties`:
    /// `fid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("fid".to_string(), self.font_id.to_string());
        ret
    }

    /// Needed characters (Java
    /// `getNeededCharacters`: adds `fontId`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.font_id);
    }
}

impl Default for DefineFontNameTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineFontNameTag {
    fn get_character_id(&self) -> i32 {
        self.font_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.font_id = character_id;
    }
}

impl CharacterIdTag for DefineFontNameTag {}

impl CharacterModifier for DefineFontNameTag {}
