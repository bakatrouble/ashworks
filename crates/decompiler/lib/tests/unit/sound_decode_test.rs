// SPDX-License-Identifier: LGPL-3.0-or-later
//! Sound decoder ports (Java `AdpcmDecoder`,
//! `MP3Decoder`, `NellyMoserDecoder` via
//! `types::sound::decode`) and the WAV branch of
//! `SoundExporter.exportSound`: synthetic fixtures
//! per codec with hand-computed expectations.

use ffdec_swf::exporters::modes::sound_export_mode::SoundExportMode;
use ffdec_swf::exporters::sound_exporter::{SoundExportError, export_sound};
use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
use ffdec_swf::tags::define_sound_tag::DefineSoundTag;
use ffdec_swf::types::sound::decode::decode_sound_data;
use ffdec_swf::types::sound::sound_format::SoundFormat;

/// MSB-first bit writer for ADPCM fixtures.
struct BitWriter {
    bytes: Vec<u8>,
    used: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            used: 0,
        }
    }

    fn push(&mut self, value: u32, bits: u32) {
        for shift in (0..bits).rev() {
            if self.used == 0 {
                self.bytes.push(0);
            }
            if (value >> shift) & 1 == 1 {
                let last = self.bytes.len() - 1;
                self.bytes[last] |= 1 << (7 - self.used);
            }
            self.used = (self.used + 1) % 8;
        }
    }
}

/// ADPCM mono fixture: code size 4 bits (`UB[2]` =
/// 2), initial sample 100, initial index 0, then
/// the given 4-bit codes.
fn adpcm_mono_fixture(codes: &[u32]) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.push(2, 2);
    w.push(100, 16);
    w.push(0, 6);
    for &code in codes {
        w.push(code, 4);
    }
    w.bytes
}

fn pcm_i16(bytes: &[u8]) -> Vec<i16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect()
}

fn tag(format: i32, rate_code: i32, stereo: bool, data: &[u8]) -> DefineSoundTag {
    let mut t = DefineSoundTag::new();
    t.sound_format = format;
    t.sound_rate = rate_code;
    t.sound_size = true;
    t.sound_type = stereo;
    t.sound_data = ByteArrayRange::new(data.to_vec().into());
    t
}

/// One synthetic silent MPEG1 Layer-III frame:
/// 128 kbps, 44.1 kHz, stereo (417 bytes; decodes
/// to 1152 silent samples per channel).
fn silent_mp3_frames(count: usize) -> Vec<u8> {
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    let mut bytes = Vec::new();
    for _ in 0..count {
        bytes.extend_from_slice(&frame);
    }
    bytes
}

#[test]
fn adpcm_mono_decodes_hand_computed_samples() {
    // Java decode4bit from sample 100, index 0
    // (step 7): codes [1,2,4,8,15,0] walk
    // 101, 104, 111, 110, 95, 97 (see
    // AdpcmDecoder.java:138-172).
    let data = adpcm_mono_fixture(&[1, 2, 4, 8, 15, 0]);
    let fmt = SoundFormat::with_params(1, 22050, false);
    let decoded = decode_sound_data(&fmt, &data, 0).expect("adpcm decodes");
    assert_eq!(pcm_i16(&decoded.pcm), vec![101, 104, 111, 110, 95, 97]);
    assert_eq!(decoded.sample_rate_hz, 22050);
    assert!(!decoded.stereo);
}

#[test]
fn adpcm_stereo_interleaves_channels() {
    let mut w = BitWriter::new();
    w.push(2, 2); // 4 bits per code
    w.push(0, 16); // initial left
    w.push(0, 6); // index left
    w.push(1000, 16); // initial right
    w.push(0, 6); // index right
    for _ in 0..2 {
        w.push(1, 4); // left code
        w.push(1, 4); // right code
    }
    let fmt = SoundFormat::with_params(1, 44100, true);
    let decoded = decode_sound_data(&fmt, &w.bytes, 0).expect("adpcm decodes");
    assert_eq!(pcm_i16(&decoded.pcm), vec![1, 1001, 2, 1002]);
    assert!(decoded.stereo);
}

#[test]
fn adpcm_wav_export_carries_real_pcm() {
    let data = adpcm_mono_fixture(&[1, 2, 4, 8, 15, 0]);
    let t = tag(1, 2, false, &data);
    let wav = export_sound(&t, SoundExportMode::Wav).expect("adpcm wav");
    assert_eq!(wav.len(), 44 + 12);
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 22050);
    assert_eq!(pcm_i16(&wav[44..]), vec![101, 104, 111, 110, 95, 97]);
}

#[test]
fn nellymoser_blocks_decode_to_mono_pcm16() {
    // Two patterned 64-byte blocks (Java
    // NellyMoserDecoder:42-64): 256 mono samples
    // per block at the format-forced 22050 Hz.
    let mut data = Vec::new();
    for i in 0..128u32 {
        data.push(((i * 37 + 11) % 251) as u8);
    }
    let fmt = SoundFormat::with_params(6, 22050, false);
    let decoded = decode_sound_data(&fmt, &data, 0).expect("nellymoser decodes");
    assert_eq!(decoded.pcm.len(), 1024);
    assert_eq!(decoded.sample_rate_hz, 22050);
    assert!(!decoded.stereo);
    assert!(
        pcm_i16(&decoded.pcm).iter().any(|&s| s != 0),
        "patterned blocks must not decode to silence"
    );
    // A zero block still decodes to a full block.
    let silent = decode_sound_data(&fmt, &[0u8; 64], 0).expect("zero block decodes");
    assert_eq!(silent.pcm.len(), 512);
}

#[test]
fn nellymoser_wav_export_has_pcm_payload() {
    let mut data = Vec::new();
    for i in 0..64u32 {
        data.push(u8::try_from((i * 91 + 7) % 256).unwrap_or(0));
    }
    let t = tag(6, 2, false, &data);
    let wav = export_sound(&t, SoundExportMode::Wav).expect("nellymoser wav");
    assert_eq!(wav.len(), 44 + 512);
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 22050);
}

#[test]
fn mp3_decode_skips_seek_samples() {
    // 4 silent frames = 4608 samples/channel;
    // skipping 100 seek samples leaves 4508.
    let frames = silent_mp3_frames(4);
    let fmt = SoundFormat::with_params(2, 44100, true);
    let decoded = decode_sound_data(&fmt, &frames, 100).expect("mp3 decodes");
    assert_eq!(decoded.pcm.len(), 4508 * 2 * 2);
    assert_eq!(decoded.sample_rate_hz, 44100);
    assert!(decoded.stereo);
}

#[test]
fn mp3_wav_export_skips_initial_latency() {
    // DefineSound payload: seekSamples (100) +
    // silent frames. WAV mode decodes and skips
    // the latency (Java createWav skipSamples).
    let mut data = 100i16.to_le_bytes().to_vec();
    data.extend_from_slice(&silent_mp3_frames(4));
    let t = tag(2, 3, true, &data);
    let wav = export_sound(&t, SoundExportMode::Wav).expect("mp3 wav");
    assert_eq!(wav.len(), 44 + 4508 * 2 * 2);
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 44100);
    assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 2);
}

#[test]
fn mp3_passthrough_strips_seek_prefix() {
    // Java getRawSoundData drops the 2-byte seek
    // header for MP3 (DefineSoundTag.java:181-183).
    let mut data = 100i16.to_le_bytes().to_vec();
    let frames = silent_mp3_frames(2);
    data.extend_from_slice(&frames);
    let t = tag(2, 3, true, &data);
    assert_eq!(
        export_sound(&t, SoundExportMode::Mp3Wav).expect("mp3"),
        frames
    );
}

#[test]
fn speex_has_no_decoder() {
    // Java SoundFormat.getDecoder returns null
    // for Speex (SoundFormat.java:167-168).
    let fmt = SoundFormat::with_params(11, 44100, false);
    assert!(decode_sound_data(&fmt, &[1, 2, 3, 4], 0).is_none());
    let t = tag(11, 3, false, &[1, 2, 3, 4]);
    assert_eq!(
        export_sound(&t, SoundExportMode::Wav),
        Err(SoundExportError::UnsupportedDecoder(11))
    );
}

#[test]
fn uncompressed_exports_verbatim_pcm() {
    let t = tag(3, 2, false, &[1, 0, 2, 0, 3, 0]);
    let wav = export_sound(&t, SoundExportMode::Wav).expect("pcm wav");
    assert_eq!(&wav[44..], &[1, 0, 2, 0, 3, 0]);
    assert_eq!(wav.len(), 50);
}
