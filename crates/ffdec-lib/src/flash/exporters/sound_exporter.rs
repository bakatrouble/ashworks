// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `SoundExporter.java`
//! (`flash/exporters/SoundExporter.java:62-212`) over
//! `DefineSoundTag`, plus the `SoundFormat` pieces it calls
//! (`flash/types/sound/SoundFormat.java`): native-format
//! routing (`getNativeExportFormat`, lines 73-89), the WAV
//! writer (`createWavFromPcmData`, lines 416-447) and the
//! `rateMap` (`DefineSoundTag.java:207`).
//!
//! Java decodes non-native formats to WAV through
//! `SoundFormat.createWav` decoders (`AdpcmDecoder`,
//! `MP3Decoder` — JLayer-based — `NellyMoserDecoder`); those
//! decoder ports are deferred (enum [`SoundExportError`]), so
//! ADPCM/Nelly/MP3-to-WAV conversions report
//! `UnsupportedDecoder` instead of guessing. MP3 passthrough
//! writes the raw sound bytes verbatim (Java
//! `getRawSoundData`, `SoundExporter.java:176-180`); FLV mode
//! wraps one audio tag (`FLVOutputStream.writeHeader`/
//! `writeTag`, `flash/flv/FLVOutputStream.java:157-186`, and
//! `AUDIODATA.getBytes`, `flash/flv/AUDIODATA.java:153-166`).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "SWF sound fields are UB[2]/UB[4] codes and RIFF sizes bounded by in-memory buffers"
)]

use crate::flash::tags::define_sound_tag::DefineSoundTag;

use super::modes::sound_export_mode::SoundExportMode;

/// Sound format ids (Java `SoundFormat.FORMAT_*`,
/// `SoundFormat.java:53-67`).
pub mod sound_format {
    /// Uncompressed native-endian PCM.
    pub const UNCOMPRESSED_NATIVE_ENDIAN: i32 = 0;
    /// ADPCM.
    pub const ADPCM: i32 = 1;
    /// MP3.
    pub const MP3: i32 = 2;
    /// Uncompressed little-endian PCM.
    pub const UNCOMPRESSED_LITTLE_ENDIAN: i32 = 3;
    /// Nellymoser 16 kHz.
    pub const NELLYMOSER_16KHZ: i32 = 4;
    /// Nellymoser 8 kHz.
    pub const NELLYMOSER_8KHZ: i32 = 5;
    /// Nellymoser.
    pub const NELLYMOSER: i32 = 6;
    /// Speex.
    pub const SPEEX: i32 = 11;
}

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
        sound_format::UNCOMPRESSED_NATIVE_ENDIAN | sound_format::UNCOMPRESSED_LITTLE_ENDIAN => {
            SoundExportFormat::Wav
        }
        sound_format::MP3 => SoundExportFormat::Mp3,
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

/// Export extension without dot (Java `getExportExtension`,
/// `SoundExporter.java:62-80`).
#[must_use]
pub fn export_extension(format_id: i32, mode: SoundExportMode) -> &'static str {
    let mut ext = "wav";
    match native_export_format(format_id) {
        SoundExportFormat::Mp3 => {
            if mode.has_mp3() {
                ext = "mp3";
            }
        }
        SoundExportFormat::Flv => {
            if mode.has_flv() {
                ext = "flv";
            }
        }
        SoundExportFormat::Wav => {}
    }
    if mode == SoundExportMode::Flv {
        ext = "flv";
    }
    ext
}

/// Failure modes of [`export_sound`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SoundExportError {
    /// WAV conversion needs a decoder port (Java
    /// `SoundFormat.createWav` decoder path).
    #[error("sound format {0} needs a decoder port for WAV export")]
    UnsupportedDecoder(i32),
}

fn write_le(out: &mut Vec<u8>, value: u32, bytes: usize) {
    for i in 0..bytes {
        out.push((value >> (8 * i)) as u8);
    }
}

/// WAV writer (Java `SoundFormat.createWavFromPcmData`,
/// lines 416-447): canonical PCM RIFF chunk.
fn create_wav_from_pcm(rate_hz: i32, sample16bit: bool, stereo: bool, data: &[u8]) -> Vec<u8> {
    let num_channels: u32 = if stereo { 2 } else { 1 };
    let bits_per_sample: u32 = if sample16bit { 16 } else { 8 };
    let byte_rate = (rate_hz.max(0) as u32) * num_channels * bits_per_sample / 8;
    let block_align = num_channels * bits_per_sample / 8;

    let mut fmt_chunk = Vec::new();
    write_le(&mut fmt_chunk, 1, 2); // PCM
    write_le(&mut fmt_chunk, num_channels, 2);
    write_le(&mut fmt_chunk, rate_hz.max(0) as u32, 4);
    write_le(&mut fmt_chunk, byte_rate, 4);
    write_le(&mut fmt_chunk, block_align, 2);
    write_le(&mut fmt_chunk, bits_per_sample, 2);

    let mut chunks = Vec::new();
    chunks.extend_from_slice(b"fmt ");
    write_le(&mut chunks, fmt_chunk.len() as u32, 4);
    chunks.extend_from_slice(&fmt_chunk);
    chunks.extend_from_slice(b"data");
    write_le(&mut chunks, data.len() as u32, 4);
    chunks.extend_from_slice(data);

    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    write_le(&mut out, 4 + chunks.len() as u32, 4);
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&chunks);
    out
}

/// FLV wrap with one audio tag (Java `FLVOutputStream`
/// header + `AUDIODATA`, `SoundExporter.java:182-190`).
fn wrap_flv(tag: &DefineSoundTag, data: &[u8]) -> Vec<u8> {
    let mut audio = Vec::new();
    // AUDIODATA.getBytes: UB[4] format, UB[2] rate, UB[1] size, UB[1] type.
    let first = ((tag.sound_format as u8) << 4)
        | (((tag.sound_rate as u8) & 0x3) << 2)
        | ((u8::from(tag.sound_size)) << 1)
        | u8::from(tag.sound_type);
    audio.push(first);
    audio.extend_from_slice(data);

    let mut out = Vec::new();
    // Header (audio only), header size 9, PreviousTagSize 0.
    out.extend_from_slice(b"FLV");
    out.push(1);
    out.push(0b0000_0100);
    out.extend_from_slice(&9u32.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes());
    // Tag: type 8 (audio), UI24 size, UI24+UI8 timestamp 0,
    // UI24 stream id 0, payload, PreviousTagSize.
    out.push(8);
    let size = audio.len();
    out.push((size >> 16) as u8);
    out.push((size >> 8) as u8);
    out.push(size as u8);
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&[0, 0, 0]);
    out.extend_from_slice(&audio);
    let tag_size = (11 + audio.len()) as u32;
    out.extend_from_slice(&tag_size.to_be_bytes());
    out
}

/// Export one sound (Java `exportSound`,
/// `SoundExporter.java:163-212`): MP3 passthrough when the
/// mode allows MP3, FLV wrap when it allows FLV (or `FLV`
/// mode), else WAV — verbatim PCM for the uncompressed
/// formats, [`SoundExportError::UnsupportedDecoder`] for the
/// decoder-backed formats.
pub fn export_sound(
    tag: &DefineSoundTag,
    mode: SoundExportMode,
) -> Result<Vec<u8>, SoundExportError> {
    let data = tag.sound_data.get_range_data();
    let native = native_export_format(tag.sound_format);
    if native == SoundExportFormat::Mp3 && mode.has_mp3() {
        return Ok(data);
    }
    if (native == SoundExportFormat::Flv && mode.has_flv()) || mode == SoundExportMode::Flv {
        return Ok(wrap_flv(tag, &data));
    }
    match tag.sound_format {
        // NoDecoder identity path (SoundFormat.createWav with
        // soundInfo == null writes decoded PCM verbatim).
        sound_format::UNCOMPRESSED_NATIVE_ENDIAN | sound_format::UNCOMPRESSED_LITTLE_ENDIAN => {
            Ok(create_wav_from_pcm(
                sound_rate_hz(tag.sound_rate),
                tag.sound_size,
                tag.sound_type,
                &data,
            ))
        }
        other => Err(SoundExportError::UnsupportedDecoder(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SoundExportFormat, export_extension, export_sound, native_export_format, sound_rate_hz,
    };
    use crate::flash::exporters::modes::sound_export_mode::SoundExportMode;
    use crate::flash::helpers::byte_array_range::ByteArrayRange;
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "SWF sound fields are UB[2]/UB[4] codes and RIFF sizes bounded by in-memory buffers"
    )]
    use crate::flash::tags::define_sound_tag::DefineSoundTag;

    fn tag(format: i32, bytes: &[u8]) -> DefineSoundTag {
        let mut t = DefineSoundTag::new();
        t.sound_format = format;
        t.sound_data = ByteArrayRange::new(bytes.into());
        t
    }

    #[test]
    fn native_format_mapping() {
        assert_eq!(native_export_format(0), SoundExportFormat::Wav);
        assert_eq!(native_export_format(2), SoundExportFormat::Mp3);
        assert_eq!(native_export_format(1), SoundExportFormat::Flv);
        assert_eq!(native_export_format(99), SoundExportFormat::Flv);
        assert_eq!(sound_rate_hz(3), 44100);
    }

    #[test]
    fn extensions_follow_mode() {
        assert_eq!(export_extension(2, SoundExportMode::Mp3Wav), "mp3");
        assert_eq!(export_extension(2, SoundExportMode::Wav), "wav");
        assert_eq!(export_extension(1, SoundExportMode::Flv), "flv");
        assert_eq!(export_extension(0, SoundExportMode::Flv), "flv");
        assert_eq!(export_extension(0, SoundExportMode::Wav), "wav");
    }

    #[test]
    fn mp3_passthrough_is_verbatim() {
        let t = tag(2, b"\x00\x00mp3bytes");
        assert_eq!(
            export_sound(&t, SoundExportMode::Mp3Wav).expect("mp3"),
            b"\x00\x00mp3bytes"
        );
    }

    #[test]
    fn pcm_wav_header_shape() {
        let mut t = tag(3, &[1, 2, 3, 4]);
        t.sound_rate = 3;
        t.sound_size = true;
        let wav = export_sound(&t, SoundExportMode::Wav).expect("wav");
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        // 44100 Hz at byte 24, 16-bit at 34, data payload at 44.
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 44100);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16);
        assert_eq!(&wav[44..], &[1, 2, 3, 4]);
    }

    #[test]
    fn adpcm_to_wav_is_named_unsupported() {
        let t = tag(1, b"\x00");
        // FLV mode wraps it instead (native FLV + hasFlv).
        let flv = export_sound(&t, SoundExportMode::Mp3WavFlv).expect("flv");
        assert_eq!(&flv[0..3], b"FLV");
        // WAV-only mode needs the ADPCM decoder port.
        assert!(export_sound(&t, SoundExportMode::Wav).is_err());
    }
}
