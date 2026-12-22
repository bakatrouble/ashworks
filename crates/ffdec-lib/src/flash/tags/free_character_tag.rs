// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.FreeCharacterTag`.

use std::collections::{HashMap, HashSet};

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::tag::Tag;

/// FreeCharacter tag (Java `FreeCharacterTag`).
#[derive(Debug, Clone)]
pub struct FreeCharacterTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterId`).
    pub character_id: i32,
}

impl FreeCharacterTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 3;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "FreeCharacter";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`: adds `characterId`;
    /// the class-name/SWF params are unused here).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.character_id);
    }

    /// Name properties (Java `getNameProperties`:
    /// base + `chid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("chid".to_string(), self.character_id.to_string());
        ret
    }
}

impl Default for FreeCharacterTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for FreeCharacterTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for FreeCharacterTag {}
