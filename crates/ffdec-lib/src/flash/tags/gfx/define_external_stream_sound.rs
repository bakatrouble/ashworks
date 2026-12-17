// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.gfx.DefineExternalStreamSound`
//! (Java `SoundTag` export accessors deferred).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;

use super::super::tag::Tag;

/// DefineExternalStreamSound GFX tag (Java
/// `DefineExternalStreamSound`).
#[derive(Debug, Clone)]
pub struct DefineExternalStreamSound {
    /// Base tag state (Java superclass).
    pub tag: Tag,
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
    /// Start frame (Java `startFrame`, UI32).
    pub start_frame: i64,
    /// Last frame (Java `lastFrame`, UI32).
    pub last_frame: i64,
    /// File name (Java `fileName`, netstring).
    pub file_name: String,
}

impl DefineExternalStreamSound {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 1007;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineExternalStreamSound";
    /// WAV sound format (Java `SOUND_FORMAT_WAV`).
    pub const SOUND_FORMAT_WAV: i32 = 0;

    /// Fresh tag (Java `(SWF)` constructor defaults).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            sound_format: 0,
            bits: 0,
            channels: 0,
            sample_rate: 0,
            sample_count: 0,
            seek_sample: 0,
            start_frame: 0,
            last_frame: 0,
            file_name: String::new(),
        }
    }

    /// From parsed bytes (Java `(sis, data)` ctor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let sound_format = sis.read_ui16()?;
        let bits = sis.read_ui16()?;
        let channels = sis.read_ui16()?;
        let sample_rate = sis.read_ui32()?;
        let sample_count = sis.read_ui32()?;
        let seek_sample = sis.read_ui32()?;
        let start_frame = sis.read_ui32()?;
        let last_frame = sis.read_ui32()?;
        let file_name = sis.read_net_string()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            sound_format,
            bits,
            channels,
            sample_rate,
            sample_count,
            seek_sample,
            start_frame,
            last_frame,
            file_name,
        })
    }
}

impl Default for DefineExternalStreamSound {
    fn default() -> Self {
        Self::new()
    }
}
