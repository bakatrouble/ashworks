// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.tags.StartSoundTag`.

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::sound_info::SoundInfo;

use super::base::character_id_tag::CharacterIdTag;
use super::base::start_sound_base::StartSoundBase;
use super::tag::Tag;

/// StartSound tag (Java `StartSoundTag`).
#[derive(Debug, Clone)]
pub struct StartSoundTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Sound id (Java `soundId`).
    pub sound_id: i32,
    /// Sound info (Java `soundInfo`).
    pub sound_info: SoundInfo,
}

impl StartSoundTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 15;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "StartSound";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `soundInfo = new SOUNDINFO()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            sound_id: 0,
            sound_info: SoundInfo::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let sound_id = sis.read_ui16()?;
        let sound_info = sis.read_sound_info()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            sound_id,
            sound_info,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`: adds `soundId`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.sound_id);
    }
}

impl Default for StartSoundTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for StartSoundTag {
    fn get_character_id(&self) -> i32 {
        self.sound_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.sound_id = character_id;
    }
}

impl CharacterIdTag for StartSoundTag {}

impl StartSoundBase for StartSoundTag {
    fn get_sound_id(&self) -> i32 {
        self.sound_id
    }

    fn get_sound_class_name(&self) -> Option<&str> {
        None
    }

    fn get_sound_info(&self) -> &SoundInfo {
        &self.sound_info
    }

    fn set_sound_info(&mut self, sound_info: SoundInfo) {
        self.sound_info = sound_info;
    }
}
