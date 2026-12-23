// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.sound.SoundFormat`:
//! format id constants plus the format registry
//! struct (rate forcing, format names, native
//! export format; tags2 slice 10).
//! Documented deferrals: playback `play`, decoder
//! dispatch `getDecoder` and the `decode`/
//! `createWav` decoder paths stay OUT OF SCOPE
//! (2026-12-18 — compressed-to-WAV decoding; the
//! `UnsupportedDecoder` gate in the sound
//! exporter stands); `createWavFromPcmData`
//! lives in `exporters::sound_exporter`.

/// Sound format ids (Java `SoundFormat.FORMAT_*`).
use crate::flash::types::sound::export_format::SoundExportFormat;
use crate::flash::types::sound::export_format::native_export_format;
pub mod format {
    /// Uncompressed native endian (Java
    /// `FORMAT_UNCOMPRESSED_NATIVE_ENDIAN`).
    pub const UNCOMPRESSED_NATIVE_ENDIAN: i32 = 0;
    /// ADPCM (Java `FORMAT_ADPCM`).
    pub const ADPCM: i32 = 1;
    /// MP3 (Java `FORMAT_MP3`).
    pub const MP3: i32 = 2;
    /// Uncompressed little endian (Java
    /// `FORMAT_UNCOMPRESSED_LITTLE_ENDIAN`).
    pub const UNCOMPRESSED_LITTLE_ENDIAN: i32 = 3;
    /// Nellymoser 16kHz (Java
    /// `FORMAT_NELLYMOSER16KHZ`).
    pub const NELLYMOSER16KHZ: i32 = 4;
    /// Nellymoser 8kHz (Java
    /// `FORMAT_NELLYMOSER8KHZ`).
    pub const NELLYMOSER8KHZ: i32 = 5;
    /// Nellymoser (Java `FORMAT_NELLYMOSER`).
    pub const NELLYMOSER: i32 = 6;
    /// Speex (Java `FORMAT_SPEEX`).
    pub const SPEEX: i32 = 11;
}

/// Sound format descriptor (Java `SoundFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundFormat {
    /// Compression format id (Java `formatId`).
    pub format_id: i32,
    /// Sampling rate in Hz (Java `samplingRate`;
    /// Nellymoser formats are forced by the
    /// constructors via `ensure_format`).
    pub sampling_rate: i32,
    /// Stereo flag (Java `stereo`).
    pub stereo: bool,
    /// 16-bit samples (Java `sample16bit`,
    /// default true).
    pub sample16bit: bool,
}

impl Default for SoundFormat {
    /// Java field defaults (sample16bit = true).
    fn default() -> Self {
        Self {
            format_id: 0,
            sampling_rate: 0,
            stereo: false,
            sample16bit: true,
        }
    }
}

impl SoundFormat {
    /// Fresh format (Java no-arg constructor,
    /// SoundFormat.java:69-71).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            format_id: 0,
            sampling_rate: 0,
            stereo: false,
            sample16bit: true,
        }
    }

    /// Format with 16-bit samples (Java
    /// three-arg constructor :91-93).
    #[must_use]
    pub fn with_params(format_id: i32, sampling_rate: i32, stereo: bool) -> Self {
        Self::with_params_16bit(format_id, sampling_rate, stereo, true)
    }

    /// Full format (Java four-arg constructor
    /// :102-109; runs `ensureFormat`).
    #[must_use]
    pub fn with_params_16bit(
        format_id: i32,
        sampling_rate: i32,
        stereo: bool,
        sample16bit: bool,
    ) -> Self {
        let mut ret = Self {
            format_id,
            sampling_rate,
            stereo,
            sample16bit,
        };
        ret.ensure_format();
        ret
    }

    /// Forces Nellymoser sampling rates (Java
    /// `ensureFormat`, SoundFormat.java:141-149).
    pub fn ensure_format(&mut self) {
        match self.format_id {
            format::NELLYMOSER16KHZ => self.sampling_rate = 16000,
            format::NELLYMOSER8KHZ => self.sampling_rate = 8000,
            format::NELLYMOSER => self.sampling_rate = 22050,
            _ => {}
        }
    }

    /// Native export format (Java
    /// `getNativeExportFormat`, SoundFormat.java:73-89;
    /// delegates to the exporter-side mapping).
    #[must_use]
    pub fn get_native_export_format(&self) -> SoundExportFormat {
        native_export_format(self.format_id)
    }

    /// Format display name (Java `getFormatName`,
    /// SoundFormat.java:174-209; `None` where
    /// Java returns null).
    #[must_use]
    pub fn get_format_name(&self) -> Option<&'static str> {
        match self.format_id {
            format::UNCOMPRESSED_NATIVE_ENDIAN => Some("Uncompressed native endian"),
            format::ADPCM => Some("ADPCM"),
            format::MP3 => Some("MP3"),
            format::UNCOMPRESSED_LITTLE_ENDIAN => Some("Uncompressed little endian"),
            format::NELLYMOSER16KHZ => Some("NellyMoser 16kHz"),
            format::NELLYMOSER8KHZ => Some("NellyMoser 8kHz"),
            format::NELLYMOSER => Some("NellyMoser"),
            format::SPEEX => Some("Speex"),
            _ => None,
        }
    }

    /// Whether decoded samples are 16-bit (Java
    /// `isDecoded16Bit`, SoundFormat.java:135-138).
    #[must_use]
    pub const fn is_decoded_16bit(&self) -> bool {
        self.sample16bit
            || (self.format_id != format::UNCOMPRESSED_NATIVE_ENDIAN
                && self.format_id != format::UNCOMPRESSED_LITTLE_ENDIAN)
    }
}
