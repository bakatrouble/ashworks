// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineSoundTag`
//! (`SoundTag` export accessors landed
//! tags2 slice 10; the MP3 bitrate probe stays
//! deferred with MP3 frame parsing).

use std::collections::HashSet;

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_tag::CharacterTag;
use super::tag::Tag;
use super::tag_stub::remaining_payload_range;
use crate::flash::exporters::sound_exporter::SoundExportFormat;
use crate::flash::exporters::sound_exporter::sound_rate_hz;
use crate::flash::types::sound::sound_format::SoundFormat;

/// DefineSound tag (Java `DefineSoundTag`).
#[derive(Debug, Clone)]
pub struct DefineSoundTag {
    /// Base tag state (Java `CharacterTag`).
    pub tag: Tag,
    /// Export name (Java `CharacterTag.exportName`).
    pub export_name: Option<String>,
    /// Class names (Java `CharacterTag.classNames`).
    pub class_names: Vec<String>,
    /// Sound id (Java `soundId`).
    pub sound_id: i32,
    /// Sound format (Java `soundFormat`, UB[4]).
    pub sound_format: i32,
    /// Sound rate code (Java `soundRate`, UB[2]).
    pub sound_rate: i32,
    /// Sound size flag (Java `soundSize`).
    pub sound_size: bool,
    /// Sound type flag (Java `soundType`).
    pub sound_type: bool,
    /// Sample count (Java `soundSampleCount`, UI32).
    pub sound_sample_count: i64,
    /// Sound data (Java `soundData`).
    pub sound_data: ByteArrayRange,
}

impl DefineSoundTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 14;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineSound";

    /// Fresh tag (Java `(SWF)` constructor via
    /// `CharacterTag`; `soundData` empty).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            export_name: None,
            class_names: Vec::new(),
            sound_id: 0,
            sound_format: 0,
            sound_rate: 0,
            sound_size: false,
            sound_type: false,
            sound_sample_count: 0,
            sound_data: ByteArrayRange::empty(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let sound_id = sis.read_ui16()?;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "(int) cast of the UB[4] sound format long"
        )]
        let sound_format = sis.read_ub(4)? as i32;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "(int) cast of the UB[2] sound rate long"
        )]
        let sound_rate = sis.read_ub(2)? as i32;
        let sound_size = sis.read_ub(1)? == 1;
        let sound_type = sis.read_ub(1)? == 1;
        let sound_sample_count = sis.read_ui32()?;
        let consumed = sis.get_pos();
        let available = sis.available();
        let sound_data = remaining_payload_range(&data, consumed, available);
        sis.skip_bytes(available);
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            export_name: None,
            class_names: Vec::new(),
            sound_id,
            sound_format,
            sound_rate,
            sound_size,
            sound_type,
            sound_sample_count,
            sound_data,
        })
    }

    /// Needed characters (Java `CharacterTag`
    /// default via `getCharacterId`).
    pub fn get_needed_characters<S: std::hash::BuildHasher>(&self, needed: &mut HashSet<i32, S>) {
        needed.insert(self.sound_id);
    }

    /// Sound format descriptor (Java
    /// `getSoundFormat`, DefineSoundTag.java:206-209:
    /// rateMap[soundRate], stereo = soundType,
    /// 16-bit = soundSize).
    #[must_use]
    pub fn get_sound_format(&self) -> SoundFormat {
        SoundFormat::with_params_16bit(
            self.sound_format,
            sound_rate_hz(self.sound_rate),
            self.sound_type,
            self.sound_size,
        )
    }

    /// Initial latency (Java `getInitialLatency`
    /// :257-269: MP3 seek samples from the first
    /// two data bytes, else 0; short data reads 0
    /// like the Java catch).
    #[must_use]
    pub fn get_initial_latency(&self) -> i32 {
        use crate::flash::types::sound::sound_format::format;
        if self.sound_format != format::MP3 {
            return 0;
        }
        let data = self.sound_data.get_range_data();
        if data.len() < 2 {
            return 0;
        }
        SwfInputStream::new(&data[..2]).read_si16().unwrap_or(0)
    }

    /// MP3 bitrate probe (Java
    /// `isMp3HigherThan160Kbps` :270+ reads the
    /// first MP3 frame; MP3 frame parsing is
    /// deferred — false like the empty-frames
    /// path).
    #[must_use]
    pub const fn is_mp3_higher_than_160_kbps(&self) -> bool {
        false
    }

    /// Export format (Java `getExportFormat`
    /// :141-162).
    #[must_use]
    pub fn get_export_format(&self) -> SoundExportFormat {
        use crate::flash::exporters::sound_exporter::SoundExportFormat;
        use crate::flash::types::sound::sound_format::format;
        match self.sound_format {
            format::MP3 => {
                if self.get_initial_latency() > 0 || self.is_mp3_higher_than_160_kbps() {
                    SoundExportFormat::Wav
                } else {
                    SoundExportFormat::Mp3
                }
            }
            format::ADPCM
            | format::UNCOMPRESSED_LITTLE_ENDIAN
            | format::UNCOMPRESSED_NATIVE_ENDIAN
            | format::NELLYMOSER
            | format::NELLYMOSER16KHZ
            | format::NELLYMOSER8KHZ => SoundExportFormat::Wav,
            _ => SoundExportFormat::Flv,
        }
    }

    /// Raw sound data ranges (Java
    /// `getRawSoundData` :179-188: MP3 strips the
    /// 2-byte seek header).
    #[must_use]
    pub fn get_raw_sound_data(&self) -> Vec<ByteArrayRange> {
        use crate::flash::types::sound::sound_format::format;
        if self.sound_format == format::MP3 {
            let len = self.sound_data.get_length();
            vec![
                self.sound_data
                    .get_sub_range(2, usize::try_from((len - 2).max(0)).unwrap_or(0)),
            ]
        } else {
            vec![self.sound_data.clone()]
        }
    }

    /// Import supported (Java `importSupported`
    /// :164-166).
    #[must_use]
    pub const fn import_supported(&self) -> bool {
        true
    }

    /// FLA export name (Java `getFlaExportName`
    /// :249-254: first class name, else sound<id>).
    #[must_use]
    pub fn get_fla_export_name(&self) -> String {
        match self.class_names.first() {
            Some(class_name) => format!("sound_{class_name}"),
            None => format!("sound{}", self.sound_id),
        }
    }
}

impl Default for DefineSoundTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineSoundTag {
    fn get_character_id(&self) -> i32 {
        self.sound_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.sound_id = character_id;
    }
}

impl CharacterIdTag for DefineSoundTag {}

impl CharacterTag for DefineSoundTag {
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
