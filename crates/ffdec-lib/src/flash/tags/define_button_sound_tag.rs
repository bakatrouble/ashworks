// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineButtonSoundTag`
//! (serialization deferred with the reflective tag
//! machinery; needed-characters/remove/replace
//! character logic ported).

use std::collections::{HashMap, HashSet};

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::sound_info::SoundInfo;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// DefineButtonSound tag (Java
/// `DefineButtonSoundTag`).
#[derive(Debug, Clone)]
pub struct DefineButtonSoundTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Button id (Java `buttonId`).
    pub button_id: i32,
    /// OverUpToIdle sound character (Java
    /// `buttonSoundChar0`).
    pub button_sound_char0: i32,
    /// OverUpToIdle sound info (Java
    /// `buttonSoundInfo0`, present when char != 0).
    pub button_sound_info0: Option<SoundInfo>,
    /// IdleToOverUp sound character (Java
    /// `buttonSoundChar1`).
    pub button_sound_char1: i32,
    /// IdleToOverUp sound info (Java
    /// `buttonSoundInfo1`).
    pub button_sound_info1: Option<SoundInfo>,
    /// OverUpToOverDown sound character (Java
    /// `buttonSoundChar2`).
    pub button_sound_char2: i32,
    /// OverUpToOverDown sound info (Java
    /// `buttonSoundInfo2`).
    pub button_sound_info2: Option<SoundInfo>,
    /// OverDownToOverUp sound character (Java
    /// `buttonSoundChar3`).
    pub button_sound_char3: i32,
    /// OverDownToOverUp sound info (Java
    /// `buttonSoundInfo3`).
    pub button_sound_info3: Option<SoundInfo>,
}

impl DefineButtonSoundTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 17;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineButtonSound";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            button_id: 0,
            button_sound_char0: 0,
            button_sound_info0: None,
            button_sound_char1: 0,
            button_sound_info1: None,
            button_sound_char2: 0,
            button_sound_info2: None,
            button_sound_char3: 0,
            button_sound_info3: None,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor; each sound info is read only
    /// when its character id is nonzero).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let button_id = sis.read_ui16()?;
        let button_sound_char0 = sis.read_ui16()?;
        let button_sound_info0 = if button_sound_char0 != 0 {
            Some(sis.read_sound_info()?)
        } else {
            None
        };
        let button_sound_char1 = sis.read_ui16()?;
        let button_sound_info1 = if button_sound_char1 != 0 {
            Some(sis.read_sound_info()?)
        } else {
            None
        };
        let button_sound_char2 = sis.read_ui16()?;
        let button_sound_info2 = if button_sound_char2 != 0 {
            Some(sis.read_sound_info()?)
        } else {
            None
        };
        let button_sound_char3 = sis.read_ui16()?;
        let button_sound_info3 = if button_sound_char3 != 0 {
            Some(sis.read_sound_info()?)
        } else {
            None
        };
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            button_id,
            button_sound_char0,
            button_sound_info0,
            button_sound_char1,
            button_sound_info1,
            button_sound_char2,
            button_sound_info2,
            button_sound_char3,
            button_sound_info3,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        if self.button_sound_char0 != 0 {
            needed.insert(self.button_sound_char0);
        }
        if self.button_sound_char1 != 0 {
            needed.insert(self.button_sound_char1);
        }
        if self.button_sound_char2 != 0 {
            needed.insert(self.button_sound_char2);
        }
        if self.button_sound_char3 != 0 {
            needed.insert(self.button_sound_char3);
        }
        needed.insert(self.button_id);
    }

    /// Name properties (Java `getNameProperties`:
    /// base + `bid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("bid".to_string(), self.button_id.to_string());
        ret
    }

    /// Removes a sound character reference (Java
    /// `removeCharacter`).
    pub fn remove_character(&mut self, character_id: i32) -> bool {
        let mut modified = false;
        if self.button_sound_char0 == character_id {
            self.button_sound_char0 = 0;
            self.button_sound_info0 = None;
            modified = true;
        }
        if self.button_sound_char1 == character_id {
            self.button_sound_char1 = 0;
            self.button_sound_info1 = None;
            modified = true;
        }
        if self.button_sound_char2 == character_id {
            self.button_sound_char2 = 0;
            self.button_sound_info2 = None;
            modified = true;
        }
        if self.button_sound_char3 == character_id {
            self.button_sound_char3 = 0;
            self.button_sound_info3 = None;
            modified = true;
        }
        if modified {
            self.tag.set_modified(true);
        }
        modified
    }

    /// Replaces character ids (Java
    /// `replaceCharacter`).
    pub fn replace_character(&mut self, old_character_id: i32, new_character_id: i32) -> bool {
        let mut modified = false;
        if self.button_id == old_character_id {
            self.button_id = new_character_id;
            modified = true;
        }
        if self.button_sound_char0 == old_character_id {
            self.button_sound_char0 = new_character_id;
            modified = true;
        }
        if self.button_sound_char1 == old_character_id {
            self.button_sound_char1 = new_character_id;
            modified = true;
        }
        if self.button_sound_char2 == old_character_id {
            self.button_sound_char2 = new_character_id;
            modified = true;
        }
        if self.button_sound_char3 == old_character_id {
            self.button_sound_char3 = new_character_id;
            modified = true;
        }
        if modified {
            self.tag.set_modified(true);
        }
        modified
    }
}

impl Default for DefineButtonSoundTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineButtonSoundTag {
    fn get_character_id(&self) -> i32 {
        self.button_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.button_id = character_id;
    }
}

impl CharacterIdTag for DefineButtonSoundTag {}

impl CharacterModifier for DefineButtonSoundTag {}
