// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound media conversion (Java
//! `convertSoundMedia`, `XFLConverter.java:2779-2877`
//! subset): format/bitrate probing, PCM->WAV
//! wrapping, MP3 passthrough.

use ash_xfl::{MediaItem, MediaKind, RawAttrs};

use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::sound::decode::{DecodedSound, decode_sound_data};
use ffdec_swf::types::sound::sound_format::SoundFormat;

use super::context::Converter;

/// Sampling rates by code (Java
/// `SoundFormat` rateMap {5512,11025,22050,44100}).
pub const RATE_MAP: [i32; 4] = [5512, 11025, 22050, 44100];
const RATE_DISPLAY: [i32; 4] = [5, 11, 22, 44];

/// Sound header fields for media conversion.
#[derive(Debug, Clone)]
pub struct SoundMediaSource {
    /// SWF sound format id.
    pub format: i32,
    /// Rate code 0..3.
    pub rate_code: i32,
    /// 16-bit flag.
    pub size16: bool,
    /// Stereo flag.
    pub stereo: bool,
    /// Declared sample count.
    pub sample_count: i64,
    /// Raw sound data (includes MP3 latency
    /// for DefineSound; stream blocks joined
    /// for stream ranges).
    pub data: Vec<u8>,
    /// Stream sound (MP3 seek handling differs).
    pub is_stream: bool,
}

pub(crate) struct Mp3Probe {
    seek_samples: i32,
    bitrate_kbps: Option<i32>,
}

pub(crate) fn mp3_probe(data: &[u8], is_stream: bool) -> Mp3Probe {
    let (seek_samples, offset) = if is_stream {
        (0, 4.min(data.len()))
    } else {
        (
            if data.len() >= 2 {
                i32::from(i16::from_le_bytes([data[0], data[1]]))
            } else {
                0
            },
            2,
        )
    };
    let bitrate = first_mp3_frame_bitrate(&data[offset..]);
    Mp3Probe {
        seek_samples,
        bitrate_kbps: bitrate,
    }
}

pub(crate) fn first_mp3_frame_bitrate(data: &[u8]) -> Option<i32> {
    // Scan for the first MPEG audio frame sync
    // and read its Layer III bitrate index
    // (Java MP3FRAME via JLayer; deviation:
    // no ID3/frame-walk validation).
    let mut i = 0usize;
    while i + 4 <= data.len() {
        if data[i] == 0xFF && data[i + 1] & 0xE0 == 0xE0 {
            let version_bits = (data[i + 1] >> 3) & 0x03;
            let layer_bits = (data[i + 1] >> 1) & 0x03;
            let bitrate_index = (data[i + 2] >> 4) & 0x0F;
            if layer_bits == 0x01 && bitrate_index > 0 && bitrate_index < 15 {
                let table: &[i32] = if version_bits == 0x03 {
                    &[
                        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
                    ]
                } else {
                    &[0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]
                };
                return table.get(usize::from(bitrate_index)).copied();
            }
        }
        i += 1;
    }
    None
}

/// MP3 `exportBits` per bitrate (Java
/// `XFLConverter.java:2386-2428` switch): returns
/// `(bits, known)`; unknown bitrates map to 17
/// and force WAV export (Java default arm).
fn mp3_bits_for_bitrate(bitrate_kbps: i32) -> (i32, bool) {
    match bitrate_kbps {
        8 => (6, true),
        16 => (7, true),
        20 => (8, true),
        24 => (9, true),
        32 => (10, true),
        48 => (11, true),
        56 => (12, true),
        64 => (13, true),
        80 => (14, true),
        112 => (15, true),
        128 => (16, true),
        160 => (17, true),
        _ => (17, false),
    }
}

fn wav_wrap(pcm: &[u8], rate_hz: i32, size16: bool, stereo: bool) -> Vec<u8> {
    let channels = if stereo { 2 } else { 1 };
    let bits = if size16 { 16 } else { 8 };
    let byte_rate = rate_hz * channels * bits / 8;
    let block_align = channels * bits / 8;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(
        &u32::try_from(36 + pcm.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&u16::try_from(channels).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&rate_hz.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&u16::try_from(block_align).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&u16::try_from(bits).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&u32::try_from(pcm.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// PCM decode (Java `SoundFormat.decode(null,
/// ranges, seekSamples)`, `XFLConverter.java:2444`):
/// uncompressed formats pass through
/// (native-endian treated as little-endian, the
/// port's host order for authored SWFs);
/// ADPCM/MP3/Nellymoser decode through the
/// ffdec-swf decoder ports with the MP3 seek
/// prefix stripped and seek samples skipped
/// (stream MP3 skips samples never:
/// `MP3SOUNDDATA` raw mode, seek stays 0).
/// Speex/unknown formats yield `None`.
pub(crate) fn decode_pcm(source: &SoundMediaSource) -> Option<DecodedSound> {
    let rate_hz = RATE_MAP
        .get(usize::try_from(source.rate_code).unwrap_or(usize::MAX))
        .copied()
        .unwrap_or(44100);
    match source.format {
        3 => Some(DecodedSound {
            pcm: source.data.clone(),
            sample_rate_hz: rate_hz,
            stereo: source.stereo,
        }),
        0 => {
            let pcm = if source.size16 {
                // Big-endian native samples:
                // swap to little-endian WAV.
                let mut swapped: Vec<u8> = source
                    .data
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .flat_map(|c| [c[1], c[0]])
                    .collect();
                if source.data.len() % 2 == 1 {
                    swapped.push(*source.data.last().unwrap_or(&0));
                }
                swapped
            } else {
                source.data.clone()
            };
            Some(DecodedSound {
                pcm,
                sample_rate_hz: rate_hz,
                stereo: source.stereo,
            })
        }
        1 | 2 | 4 | 5 | 6 => {
            let (raw, skip_samples) = if source.format == 2 {
                if source.is_stream {
                    (source.data.get(4..).unwrap_or(&[]), 0)
                } else {
                    let seek = if source.data.len() >= 2 {
                        i32::from(i16::from_le_bytes([source.data[0], source.data[1]]))
                    } else {
                        0
                    };
                    (
                        source.data.get(2..).unwrap_or(&[]),
                        if seek > 0 { seek } else { 0 },
                    )
                }
            } else {
                (source.data.as_slice(), 0)
            };
            let fmt = SoundFormat::with_params_16bit(
                source.format,
                rate_hz,
                source.stereo,
                source.size16,
            );
            decode_sound_data(&fmt, raw, skip_samples)
        }
        _ => None,
    }
}

pub(crate) fn sound_format_bits(source: &SoundMediaSource) -> (&'static str, i32, i32, bool) {
    let mut export_format = "wav";
    let mut format_code = 0_i32;
    let mut bits = 0_i32;
    let mut convert_to_wav = false;
    if matches!(source.format, 1 | 3 | 0) {
        if source.stereo {
            format_code += 1;
        }
        format_code += match source.rate_code {
            0 => 2,
            1 => 6,
            2 => 10,
            _ => 14,
        };
        if source.format == 1 && !source.data.is_empty() {
            bits = 2 + i32::from(source.data[0] >> 6);
        }
    }
    if source.format == 11 {
        bits = 18;
    }
    if source.format == 2 {
        export_format = "mp3";
        if !source.stereo {
            format_code += 1;
        }
        format_code += 4;
        let probe = mp3_probe(&source.data, source.is_stream);
        if probe.seek_samples > 0 {
            export_format = "wav";
            convert_to_wav = true;
        }
        if let Some(bitrate) = probe.bitrate_kbps {
            let (mapped_bits, known) = mp3_bits_for_bitrate(bitrate);
            bits = mapped_bits;
            if !known {
                // Java default arm: unknown bitrate
                // exports as WAV.
                export_format = "wav";
                convert_to_wav = true;
            }
        } else {
            bits = 17;
            export_format = "wav";
            convert_to_wav = true;
        }
    }
    (export_format, format_code, bits, convert_to_wav)
}

/// Convert one sound into a media item plus
/// files (Java `convertSoundMedia`).
pub fn convert_sound_media(
    converter: &mut Converter<'_>,
    character_id: i32,
    source: &SoundMediaSource,
    timestamp: i64,
    symbol_name_override: Option<&str>,
) -> MediaItem {
    let (export_format, format_code, bits, convert_to_wav) = sound_format_bits(source);
    let rate_hz = RATE_MAP
        .get(usize::try_from(source.rate_code).unwrap_or(usize::MAX))
        .copied()
        .unwrap_or(44100);
    // Java always decodes for the dat file +
    // sampleCount (`XFLConverter.java:2442-2459`),
    // even when the exported file itself is the
    // raw MP3 passthrough.
    let decoded = decode_pcm(source);
    // WAV header follows `SoundFormat.createWav`
    // (`SoundFormat.java:333-414`): decoder-mutated
    // rate/channels, 16-bit whenever the decoded
    // stream is 16-bit (compressed codecs always).
    let wav_size16 = source.size16 || !matches!(source.format, 0 | 3);
    let data: Vec<u8> = if source.format == 2 && !convert_to_wav {
        if source.is_stream {
            source.data.iter().skip(4).copied().collect()
        } else {
            source.data.iter().skip(2).copied().collect()
        }
    } else {
        let (header_rate, header_stereo) = decoded
            .as_ref()
            .map_or((rate_hz, source.stereo), |d| (d.sample_rate_hz, d.stereo));
        wav_wrap(
            decoded.as_ref().map_or(&[], |d| d.pcm.as_slice()),
            header_rate,
            wav_size16,
            header_stereo,
        )
    };
    let symbol_name = match symbol_name_override {
        Some(name) => name.to_string(),
        None => converter.symbol_name(character_id, "Sound"),
    };
    let symbol_file = format!("{symbol_name}.{export_format}");
    converter.files.push((symbol_file.clone(), data.clone()));
    let mut raw_attrs = RawAttrs::new();
    raw_attrs.insert("itemID".to_string(), converter.next_item_id());
    raw_attrs.insert("sourceLastImported".to_string(), timestamp.to_string());
    raw_attrs.insert("externalFileSize".to_string(), data.len().to_string());
    let mut sample_count = source.sample_count;
    // Java recomputes `soundSize` from the decoded
    // stream (`XFLConverter.java:2446-2449`) and the
    // format attr reflects the recomputed value.
    let mut effective_size16 = source.size16;
    if let Some(decoded) = &decoded {
        let dat_name = converter.dat_file_name(timestamp);
        raw_attrs.insert("soundDataHRef".to_string(), dat_name.clone());
        converter.dat_files.push((dat_name, decoded.pcm.clone()));
        effective_size16 = wav_size16;
        sample_count = i64::try_from(
            decoded.pcm.len()
                / ((if effective_size16 { 2 } else { 1 }) * (if source.stereo { 2 } else { 1 })),
        )
        .unwrap_or(i64::MAX);
    }
    let rate_display = RATE_DISPLAY
        .get(usize::try_from(source.rate_code).unwrap_or(usize::MAX))
        .copied()
        .unwrap_or(44);
    raw_attrs.insert(
        "format".to_string(),
        format!(
            "{rate_display}kHz {} {}",
            if effective_size16 { "16bit" } else { "8bit" },
            if source.stereo { "Stereo" } else { "Mono" }
        ),
    );
    raw_attrs.insert("exportFormat".to_string(), format_code.to_string());
    raw_attrs.insert("exportBits".to_string(), bits.to_string());
    raw_attrs.insert("sampleCount".to_string(), sample_count.to_string());
    // Linkage (Java writeLinkage after the call).
    for (name, value) in converter.linkage_attrs(character_id) {
        raw_attrs.entry(name).or_insert(value);
    }
    MediaItem {
        kind: MediaKind::Sound,
        name: Some(symbol_file.clone()),
        href: Some(symbol_file),
        compression_type: None,
        quality: None,
        raw_attrs,
    }
}

/// DefineSound source extraction (Java
/// `convertSoundMedia` DefineSoundTag arm).
#[must_use]
pub fn define_sound_source(tag: &ResolvedTag) -> Option<SoundMediaSource> {
    match tag {
        ResolvedTag::DefineSound(t) => Some(SoundMediaSource {
            format: t.sound_format,
            rate_code: t.sound_rate,
            size16: t.sound_size,
            stereo: t.sound_type,
            sample_count: t.sound_sample_count,
            data: t.sound_data.get_range_data(),
            is_stream: false,
        }),
        _ => None,
    }
}
