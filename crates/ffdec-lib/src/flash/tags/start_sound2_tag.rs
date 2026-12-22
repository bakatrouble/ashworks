// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.StartSound2Tag`.

use std::collections::{HashMap, HashSet};

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf::Swf;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::sound_info::SoundInfo;

use super::base::start_sound_base::StartSoundBase;
use super::tag::Tag;

/// StartSound2 tag (Java `StartSound2Tag`).
#[derive(Debug, Clone)]
pub struct StartSound2Tag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Sound class name (Java `soundClassName`).
    pub sound_class_name: String,
    /// Sound info (Java `soundInfo`).
    pub sound_info: SoundInfo,
}

impl StartSound2Tag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 89;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "StartSound2";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `soundClassName = "NewSoundClass"`,
    /// `soundInfo = new SOUNDINFO()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            sound_class_name: "NewSoundClass".to_string(),
            sound_info: SoundInfo::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let sound_class_name = sis.read_string()?;
        let sound_info = sis.read_sound_info()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            sound_class_name,
            sound_info,
        })
    }

    /// Needed characters (Java
    /// `getNeededCharacters`, StartSound2Tag.java:97-100:
    /// resolves `soundClassName` through the SWF
    /// container; an unresolved class inserts -1,
    /// matching `SWF.getCharacterId`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(
        &self,
        needed: &mut HashSet<i32, S>,
        swf: &Swf,
    ) {
        let character_id = swf
            .get_character_id_by_class(&self.sound_class_name)
            .unwrap_or(-1);
        needed.insert(character_id);
    }

    /// Name properties (Java `getNameProperties`:
    /// `cls`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("cls".to_string(), self.sound_class_name.clone());
        ret
    }
}

impl Default for StartSound2Tag {
    fn default() -> Self {
        Self::new()
    }
}

impl StartSoundBase for StartSound2Tag {
    fn get_sound_id(&self) -> i32 {
        -1
    }

    fn get_sound_class_name(&self) -> Option<&str> {
        Some(&self.sound_class_name)
    }

    fn get_sound_info(&self) -> &SoundInfo {
        &self.sound_info
    }

    fn set_sound_info(&mut self, sound_info: SoundInfo) {
        self.sound_info = sound_info;
    }
}
