// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound export format routing (Java `SoundExportFormat` +
//! `SoundFormat.getNativeExportFormat`,
//! `SoundFormat.java:73-89`, and the `rateMap` of
//! `DefineSoundTag.java:207`): leaf types shared by the SWF
//! sound tags and the sound exporter.

use super::sound_format;

/// Native export format (Java `SoundExportFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundExportFormat {
    /// WAV (PCM native formats).
    Wav,
    /// MP3.
    Mp3,
    /// FLV (ADPCM/Nellymoser/Speex/unknown).
    Flv,
}

/// Native format for a sound format id (Java
/// `SoundFormat.getNativeExportFormat`, lines 73-89).
#[must_use]
pub const fn native_export_format(format_id: i32) -> SoundExportFormat {
    match format_id {
        sound_format::format::UNCOMPRESSED_NATIVE_ENDIAN
        | sound_format::format::UNCOMPRESSED_LITTLE_ENDIAN => SoundExportFormat::Wav,
        sound_format::format::MP3 => SoundExportFormat::Mp3,
        _ => SoundExportFormat::Flv,
    }
}

/// Sampling rate in Hz for a rate code (Java `rateMap`,
/// `DefineSoundTag.java:207`); unknown codes clamp to the last
/// entry like the Java array index would fail — callers pass
/// UB[2] values only, so the fallback is defensive.
#[must_use]
pub const fn sound_rate_hz(rate_code: i32) -> i32 {
    match rate_code {
        0 => 5512,
        1 => 11025,
        2 => 22050,
        _ => 44100,
    }
}
