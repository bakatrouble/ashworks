// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineExternalSound`
//! (Java `CharacterTag`/`SoundTag`; sound export
//! accessors deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::super::base::character_id_tag::CharacterIdTag;
use super::super::base::character_tag::CharacterTag;
use super::super::tag::Tag;

/// DefineExternalSound GFX tag (Java
/// `DefineExternalSound`).
#[derive(Debug, Clone)]
pub struct DefineExternalSound {
    /// Base tag state (Java `CharacterTag` superclass).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Sound format (Java `soundFormat`).
    pub sound_format: i32,
    /// Bits (Java `bits`).
    pub bits: i32,
    /// Channels (Java `channels`).
    pub channels: i32,
    /// Sample rate (Java `sampleRate`, UI32).
    pub sample_rate: i64,
    /// Sample count (Java `sampleCount`, UI32).
    pub sample_count: i64,
    /// Seek sample (Java `seekSample`, UI32).
    pub seek_sample: i64,
    /// File export name (Java `exportName` field —
    /// distinct from `CharacterTag.exportName`).
    pub file_export_name: String,
    /// File name (Java `fileName`, netstring).
    pub file_name: String,
}

impl DefineExternalSound {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1006;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineExternalSound";
    /// WAV sound format (Java `SOUND_FORMAT_WAV`).
    pub const SOUND_FORMAT_WAV: i32 = 0;

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            character_id: 0,
            sound_format: 0,
            bits: 0,
            channels: 0,
            sample_rate: 0,
            sample_count: 0,
            seek_sample: 0,
            file_export_name: String::new(),
            file_name: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let sound_format = sis.read_ui16()?;
        let bits = sis.read_ui16()?;
        let channels = sis.read_ui16()?;
        let sample_rate = sis.read_ui32()?;
        let sample_count = sis.read_ui32()?;
        let seek_sample = sis.read_ui32()?;
        let file_export_name = sis.read_net_string()?;
        let file_name = sis.read_net_string()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            character_id,
            sound_format,
            bits,
            channels,
            sample_rate,
            sample_count,
            seek_sample,
            file_export_name,
            file_name,
        })
    }
}

impl Default for DefineExternalSound {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineExternalSound {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineExternalSound {}

impl CharacterTag for DefineExternalSound {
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
