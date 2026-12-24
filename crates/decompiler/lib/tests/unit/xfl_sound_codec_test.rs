// SPDX-License-Identifier: LGPL-3.0-or-later
//! Per-codec sound round-trip: synthetic SWF
//! `DefineSound` (ADPCM / MP3+seek / MP3 passthrough
//! / Nellymoser / uncompressed) + `StartSound` ->
//! XFL package (media file + `soundDataHRef` dat) ->
//! repo compiler XFL entry -> recompiled SWF whose
//! `DefineSound` must carry the real decoded audio
//! (never a header-only WAV / empty payload).

use ash_driver::adapters::xfl::lower_document;
use ash_driver::adapters::xfl::open_package;
use ffdec_swf::swf::Swf;
use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_xfl::xfl::FlaVersion;
use ffdec_xfl::xfl::XflExportSettings;
use ffdec_xfl::xfl::export::export_package_with;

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

/// One synthetic silent MPEG1 Layer-III frame:
/// 128 kbps, 44.1 kHz, stereo (417 bytes, 1152
/// samples per channel).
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

fn fixture_swf(
    compression: swf::AudioCompression,
    sample_rate: u16,
    is_stereo: bool,
    data: &[u8],
    num_samples: u32,
) -> Vec<u8> {
    let header = swf::Header {
        compression: swf::Compression::None,
        version: 10,
        stage_size: swf::Rectangle {
            x_min: swf::Twips::new(0),
            x_max: swf::Twips::new(11000),
            y_min: swf::Twips::new(0),
            y_max: swf::Twips::new(8000),
        },
        frame_rate: swf::Fixed8::from_f32(24.0),
        num_frames: 2,
    };
    let tags = vec![
        swf::Tag::FileAttributes(swf::FileAttributes::IS_ACTION_SCRIPT_3),
        swf::Tag::DefineSound(swf::Sound {
            id: 7,
            format: swf::SoundFormat {
                compression,
                sample_rate,
                is_stereo,
                is_16_bit: true,
            },
            num_samples,
            data,
        }),
        swf::Tag::StartSound(swf::StartSound {
            id: 7,
            sound_info: Box::new(swf::SoundInfo {
                event: swf::SoundEvent::Start,
                in_sample: None,
                out_sample: None,
                num_loops: 1,
                envelope: None,
            }),
        }),
        swf::Tag::ShowFrame,
        swf::Tag::ShowFrame,
    ];
    let mut out = Vec::new();
    swf::write_swf(&header, &tags, &mut out).expect("fixture swf");
    out
}

struct RoundTrip {
    dir: std::path::PathBuf,
    /// (media file bytes, dat bytes, sampleCount attr)
    media: Vec<u8>,
    dat: Vec<u8>,
    sample_count: String,
    href: String,
    /// Recompiled (format id, sample count, payload bytes).
    recompiled: Vec<u8>,
    recompiled_samples: i64,
    recompiled_format: i32,
}

fn export_and_recompile(fixture: &[u8], label: &str) -> RoundTrip {
    let orig = Swf::from_bytes(fixture).expect("fixture parses");
    let dir = std::env::temp_dir().join(format!(
        "ffdec-xfl-sound-codec-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let export = export_package_with(
        &orig,
        &dir,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "SoundCodecFixture",
    )
    .expect("XFL export succeeds");
    let item = export
        .document
        .media
        .iter()
        .find(|m| m.kind == ash_xfl::MediaKind::Sound)
        .expect("sound media item exported");
    let href = item.href.clone().expect("sound href");
    let media = std::fs::read(dir.join("LIBRARY").join(&href)).expect("media file present");
    let dat_name = item
        .raw_attrs
        .get("soundDataHRef")
        .expect("soundDataHRef present")
        .clone();
    let dat_path_bin = dir.join("bin").join(&dat_name);
    let dat_path_root = dir.join(&dat_name);
    let dat = std::fs::read(if dat_path_bin.exists() {
        dat_path_bin
    } else {
        dat_path_root
    })
    .expect("dat file present");
    let sample_count = item
        .raw_attrs
        .get("sampleCount")
        .cloned()
        .unwrap_or_default();

    let (package, document, symbols) = open_package(&dir).expect("package opens");
    let (tags, classes) = lower_document(
        &document,
        &symbols,
        &package,
        &ash_resolve::abc_emit::EmitOptions::default(),
        None,
    )
    .expect("sound fixture lowers");
    assert!(classes.is_empty(), "no frame scripts in fixture");
    let header = swf::Header {
        compression: swf::Compression::None,
        version: u8::try_from(orig.version).unwrap_or(10),
        stage_size: swf::Rectangle {
            x_min: swf::Twips::new(orig.display_rect.x_min),
            x_max: swf::Twips::new(orig.display_rect.x_max),
            y_min: swf::Twips::new(orig.display_rect.y_min),
            y_max: swf::Twips::new(orig.display_rect.y_max),
        },
        frame_rate: swf::Fixed8::from_f32(orig.frame_rate),
        num_frames: u16::try_from(orig.frame_count).unwrap_or(1),
    };
    let mut out = Vec::new();
    swf::write_swf(&header, &tags, &mut out).expect("assemble swf");
    let re = Swf::from_bytes(&out).expect("recompiled parses");
    let sound = re
        .tags
        .iter()
        .find_map(|t| match t {
            ResolvedTag::DefineSound(s) => Some(s),
            _ => None,
        })
        .expect("recompiled carries DefineSound");
    RoundTrip {
        recompiled: sound.sound_data.get_range_data(),
        recompiled_samples: sound.sound_sample_count,
        recompiled_format: sound.sound_format,
        dir,
        media,
        dat,
        sample_count,
        href,
    }
}

fn has_ext(href: &str, ext: &str) -> bool {
    std::path::Path::new(href)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn wav_payload(wav: &[u8]) -> &[u8] {
    assert_eq!(&wav[0..4], b"RIFF", "wav magic");
    assert_eq!(&wav[12..16], b"fmt ", "wav fmt chunk");
    &wav[44..]
}

#[test]
fn adpcm_sound_round_trips_with_real_pcm() {
    let data = adpcm_mono_fixture(&[1, 2, 4, 8, 15, 0]);
    let fixture = fixture_swf(swf::AudioCompression::Adpcm, 22050, false, &data, 6);
    let rt = export_and_recompile(&fixture, "adpcm");
    assert!(has_ext(&rt.href, "wav"), "adpcm exports wav: {}", rt.href);
    assert_eq!(wav_payload(&rt.media).len(), 12, "6 samples x 16 bit");
    assert_eq!(rt.dat.len(), 12);
    assert_eq!(rt.sample_count, "6");
    assert_eq!(rt.recompiled.len(), 12, "recompiled payload");
    assert_eq!(rt.recompiled_samples, 6);
    let _ = std::fs::remove_dir_all(&rt.dir);
}

#[test]
fn mp3_with_seek_round_trips_as_wav_pcm() {
    // 4 frames = 4608 samples/channel; seek 100
    // leaves 4508 (Java converts seeked MP3 to WAV).
    let mut data = 100i16.to_le_bytes().to_vec();
    data.extend_from_slice(&silent_mp3_frames(4));
    let fixture = fixture_swf(swf::AudioCompression::Mp3, 44100, true, &data, 4508);
    let rt = export_and_recompile(&fixture, "mp3seek");
    assert!(
        has_ext(&rt.href, "wav"),
        "seeked mp3 exports wav: {}",
        rt.href
    );
    assert_eq!(wav_payload(&rt.media).len(), 4508 * 4);
    assert_eq!(rt.dat.len(), 4508 * 4);
    assert_eq!(rt.sample_count, "4508");
    assert_eq!(rt.recompiled.len(), 4508 * 4);
    assert_eq!(rt.recompiled_samples, 4508);
    let _ = std::fs::remove_dir_all(&rt.dir);
}

#[test]
fn mp3_without_seek_passes_through_with_dat_pcm() {
    // Java exports the raw MP3 file and still
    // decodes a dat PCM stream for the bin data.
    let frames = silent_mp3_frames(4);
    // Real MP3 DefineSound payloads always carry
    // the 2-byte seekSamples prefix (here zero).
    let mut data = vec![0u8, 0u8];
    data.extend_from_slice(&frames);
    let fixture = fixture_swf(swf::AudioCompression::Mp3, 44100, true, &data, 4608);
    let rt = export_and_recompile(&fixture, "mp3raw");
    assert!(
        has_ext(&rt.href, "mp3"),
        "seekless mp3 stays mp3: {}",
        rt.href
    );
    assert_eq!(rt.media, frames, "mp3 file is the raw frames");
    assert_eq!(rt.dat.len(), 4608 * 4);
    assert_eq!(rt.sample_count, "4608");
    assert_eq!(rt.recompiled.len(), 4608 * 4);
    assert_eq!(rt.recompiled_samples, 4608);
    let _ = std::fs::remove_dir_all(&rt.dir);
}

#[test]
fn nellymoser_sound_round_trips_with_real_pcm() {
    let mut data = Vec::new();
    for i in 0..128u32 {
        data.push(((i * 37 + 11) % 251) as u8);
    }
    let fixture = fixture_swf(swf::AudioCompression::Nellymoser, 22050, false, &data, 512);
    let rt = export_and_recompile(&fixture, "nelly");
    assert!(has_ext(&rt.href, "wav"), "nelly exports wav: {}", rt.href);
    assert_eq!(wav_payload(&rt.media).len(), 1024);
    assert_eq!(rt.dat.len(), 1024);
    assert_eq!(rt.sample_count, "512");
    assert_eq!(rt.recompiled.len(), 1024);
    assert_eq!(rt.recompiled_samples, 512);
    let _ = std::fs::remove_dir_all(&rt.dir);
}

#[test]
fn uncompressed_sound_round_trips_verbatim() {
    let samples: [i16; 6] = [0, 1000, -1000, 32767, -32768, 12345];
    let mut data = Vec::new();
    for s in samples {
        data.extend_from_slice(&s.to_le_bytes());
    }
    let fixture = fixture_swf(swf::AudioCompression::Uncompressed, 22050, false, &data, 6);
    let rt = export_and_recompile(&fixture, "pcm");
    assert!(has_ext(&rt.href, "wav"), "pcm exports wav: {}", rt.href);
    assert_eq!(wav_payload(&rt.media), data.as_slice());
    assert_eq!(rt.dat, data);
    assert_eq!(rt.recompiled, data);
    assert_eq!(rt.recompiled_samples, 6);
    assert_eq!(rt.recompiled_format, 3);
    let _ = std::fs::remove_dir_all(&rt.dir);
}

#[test]
fn uncompressed_native_swaps_to_little_endian() {
    // Format 0 (native endian) 16-bit samples are
    // byte-swapped into the little-endian WAV/dat
    // (the port's documented host-order rule).
    let data: Vec<u8> = vec![0x01, 0x00, 0x02, 0x00, 0xFF, 0x7F, 0x00, 0x80];
    let fixture = fixture_swf(
        swf::AudioCompression::UncompressedUnknownEndian,
        22050,
        false,
        &data,
        4,
    );
    let rt = export_and_recompile(&fixture, "pcmnative");
    let swapped: Vec<u8> = vec![0x00, 0x01, 0x00, 0x02, 0x7F, 0xFF, 0x80, 0x00];
    assert_eq!(wav_payload(&rt.media), swapped.as_slice());
    assert_eq!(rt.dat, swapped);
    assert_eq!(rt.recompiled, swapped);
    assert_eq!(rt.recompiled_samples, 4);
    let _ = std::fs::remove_dir_all(&rt.dir);
}
