// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.NameCharacterTag`.

use std::collections::HashMap;

use crate::flash::abc::avm2::instructions::asm_render::escape_pcode_string;
use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// NameCharacter tag (Java `NameCharacterTag`).
#[derive(Debug, Clone)]
pub struct NameCharacterTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Character name (Java `name`).
    pub name: String,
    /// Character type (Java `type`).
    pub character_type: i32,
}

impl NameCharacterTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 40;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "NameCharacter";

    /// Bitmap type (Java `TYPE_BITMAP`).
    pub const TYPE_BITMAP: i32 = 1;
    /// Symbol type (Java `TYPE_SYMBOL`).
    pub const TYPE_SYMBOL: i32 = 6;
    /// Sound type (Java `TYPE_SOUND`).
    pub const TYPE_SOUND: i32 = 0xffff;
    /// Unset type (Java `TYPE_NOT_SET`).
    pub const TYPE_NOT_SET: i32 = -1;

    /// Fresh tag (Java `(SWF)` constructor:
    /// field defaults `characterId = 0`,
    /// `name = "Symbol"`, `type = TYPE_SYMBOL`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            name: "Symbol".to_string(),
            character_type: Self::TYPE_SYMBOL,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; absent type reads
    /// `TYPE_NOT_SET`).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let name = sis.read_string()?;
        let character_type = if sis.available() > 0 {
            sis.read_ui16()?
        } else {
            Self::TYPE_NOT_SET
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            name,
            character_type,
        })
    }

    /// Name properties (Java `getNameProperties`:
    /// `chid` + quoted `nm`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("chid".to_string(), self.character_id.to_string());
        ret.insert(
            "nm".to_string(),
            format!("\"{}\"", escape_pcode_string(&self.name)),
        );
        ret
    }
}

impl Default for NameCharacterTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for NameCharacterTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for NameCharacterTag {}

impl CharacterModifier for NameCharacterTag {}
