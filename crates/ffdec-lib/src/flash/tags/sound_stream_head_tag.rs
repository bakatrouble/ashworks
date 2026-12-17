// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.SoundStreamHeadTag`
//! plus the shared head-field reader both head
//! tags use (identical `readData` upstream).
//!
//! Documented deferrals: `SoundTag` export-format
//! accessors and tag-info rendering pending the
//! sound-format/timeline slices.

use std::collections::HashMap;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::sound::sound_format::format;

use super::base::character_id_tag::CharacterIdTag;
use super::base::sound_stream_head_type_tag::SoundStreamHeadTypeTag;
use super::tag::Tag;

/// Shared sound-stream head fields (Java field
/// declarations common to both head tags).
#[allow(
    clippy::struct_excessive_bools,
    reason = "Java sound-stream head fields are individual flag booleans"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SoundStreamHeadFields {
    /// Reserved UB[4] (Java `reserved`).
    pub reserved: i32,
    /// Playback rate code (Java `playBackSoundRate`).
    pub play_back_sound_rate: i32,
    /// Playback size flag (Java `playBackSoundSize`).
    pub play_back_sound_size: bool,
    /// Playback type flag (Java `playBackSoundType`).
    pub play_back_sound_type: bool,
    /// Stream compression (Java
    /// `streamSoundCompression`).
    pub stream_sound_compression: i32,
    /// Stream rate code (Java `streamSoundRate`).
    pub stream_sound_rate: i32,
    /// Stream size flag (Java `streamSoundSize`).
    pub stream_sound_size: bool,
    /// Stream type flag (Java `streamSoundType`).
    pub stream_sound_type: bool,
    /// Sample count (Java `streamSoundSampleCount`).
    pub stream_sound_sample_count: i32,
    /// Latency seek (Java `latencySeek`, MP3 only).
    pub latency_seek: i32,
}

/// Reads the shared head fields (Java `readData`
/// body common to Head/Head2, incl. the MP3
/// latencySeek availability guard).
pub(crate) fn read_head_fields(
    sis: &mut SwfInputStream<'_>,
) -> Result<SoundStreamHeadFields, EndOfStreamException> {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) casts of the UB field longs"
    )]
    let reserved = sis.read_ub(4)? as i32;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the UB field long"
    )]
    let play_back_sound_rate = sis.read_ub(2)? as i32;
    let play_back_sound_size = sis.read_ub(1)? == 1;
    let play_back_sound_type = sis.read_ub(1)? == 1;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the UB field long"
    )]
    let stream_sound_compression = sis.read_ub(4)? as i32;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "Java (int) cast of the UB field long"
    )]
    let stream_sound_rate = sis.read_ub(2)? as i32;
    let stream_sound_size = sis.read_ub(1)? == 1;
    let stream_sound_type = sis.read_ub(1)? == 1;
    let stream_sound_sample_count = sis.read_ui16()?;
    let latency_seek = if stream_sound_compression == format::MP3 {
        if sis.available() >= 2 {
            sis.read_si16()?
        } else {
            0
        }
    } else {
        0
    };
    Ok(SoundStreamHeadFields {
        reserved,
        play_back_sound_rate,
        play_back_sound_size,
        play_back_sound_type,
        stream_sound_compression,
        stream_sound_rate,
        stream_sound_size,
        stream_sound_type,
        stream_sound_sample_count,
        latency_seek,
    })
}

/// SoundStreamHead tag (Java `SoundStreamHeadTag`).
#[derive(Debug, Clone)]
pub struct SoundStreamHeadTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Head fields (Java field declarations).
    pub fields: SoundStreamHeadFields,
    /// Virtual character id (Java
    /// `virtualCharacterId`, default -1).
    pub virtual_character_id: i32,
}

impl SoundStreamHeadTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 18;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "SoundStreamHead";

    /// Fresh tag (Java `(SWF)` constructor).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            fields: SoundStreamHeadFields::default(),
            virtual_character_id: -1,
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let fields = read_head_fields(sis)?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            fields,
            virtual_character_id: -1,
        })
    }

    /// Name properties (Java `getNameProperties`:
    /// `cid`).
    #[must_use]
    pub fn get_name_properties(&self) -> HashMap<String, String> {
        let mut ret = self.tag.get_name_properties();
        ret.insert("cid".to_string(), self.virtual_character_id.to_string());
        ret
    }

    /// Unique id (Java `getUniqueId`).
    #[must_use]
    pub fn get_unique_id(&self) -> String {
        self.virtual_character_id.to_string()
    }
}

impl Default for SoundStreamHeadTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for SoundStreamHeadTag {
    fn get_character_id(&self) -> i32 {
        self.virtual_character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.virtual_character_id = character_id;
    }
}

impl CharacterIdTag for SoundStreamHeadTag {}

impl SoundStreamHeadTypeTag for SoundStreamHeadTag {
    fn get_sound_size(&self) -> bool {
        self.fields.stream_sound_size
    }

    fn get_sound_sample_count(&self) -> i64 {
        i64::from(self.fields.stream_sound_sample_count)
    }
}
