//! Unit tests for `flex_media::mp3` (public API only).
use flex_media::mp3::*;
/// One synthetic MPEG1 Layer-III frame: 128 kbps, 44.1 kHz, stereo.
/// Header `FF FB 90 00`; frame length `144*128000/44100 = 417` bytes.
fn mpeg1_layer3_44100_frame() -> Vec<u8> {
    let mut frame = vec![0u8; 417];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x90;
    frame[3] = 0x00;
    frame
}

/// Same but 48 kHz (`FF FB 94 00`, length `144*128000/48000 = 384`).
fn mpeg1_layer3_48000_frame() -> Vec<u8> {
    let mut frame = vec![0u8; 384];
    frame[0] = 0xFF;
    frame[1] = 0xFB;
    frame[2] = 0x94;
    frame[3] = 0x00;
    frame
}

fn three_frames() -> Vec<u8> {
    let mut bytes = Vec::new();
    for _ in 0..3 {
        bytes.extend_from_slice(&mpeg1_layer3_44100_frame());
    }
    bytes
}

#[test]
fn probes_synthetic_44100_stereo() {
    let bytes = three_frames();
    let (info, payload) = probe_mp3(&bytes).expect("synthetic frames must probe");
    assert_eq!(info.frames, 3);
    assert_eq!(info.sample_rate_hz, 44100);
    assert_eq!(info.rate_flag, 3);
    assert!(info.stereo);
    assert_eq!(info.sample_count, 3 * 1152);
    assert_eq!(info.data_offset, 0);
    assert_eq!(payload.len(), bytes.len());
    assert!((info.duration_secs() - 3456.0 / 44100.0).abs() < 1e-9);
}

#[test]
fn strips_leading_id3v2_and_trailing_id3v1() {
    let mut bytes = b"ID3\x04\x00\x00\x00\x00\x00\x0D".to_vec();
    bytes.extend_from_slice(&[0u8; 13]); // fake tag body
    let audio_start = bytes.len();
    bytes.extend_from_slice(&three_frames());
    bytes.extend_from_slice(b"TAG");
    bytes.extend_from_slice(&[0u8; 125]); // ID3v1 trailer
    let (info, payload) = probe_mp3(&bytes).expect("tagged frames must probe");
    assert_eq!(info.frames, 3);
    assert_eq!(info.data_offset, audio_start);
    assert_eq!(payload.len(), 3 * 417);
    assert_eq!(info.stripped_len, 3 * 417);
}

#[test]
fn rejects_48khz_like_java() {
    let mut bytes = Vec::new();
    for _ in 0..3 {
        bytes.extend_from_slice(&mpeg1_layer3_48000_frame());
    }
    assert_eq!(
        probe_mp3(&bytes),
        Err(Mp3Error::UnsupportedSamplingRate(48000))
    );
}

#[test]
fn rejects_non_mp3() {
    assert_eq!(probe_mp3(b""), Err(Mp3Error::NotMp3));
    assert_eq!(probe_mp3(b"\xFF\xFB"), Err(Mp3Error::NotMp3));
    assert_eq!(
        probe_mp3(&[0u8; 64]),
        Err(Mp3Error::NotMp3),
        "all-zero input has no sync"
    );
}

#[test]
fn id3v2_only_has_no_frames() {
    // `detect` is satisfied by a bare ID3v2 tag, but there are no
    // audio frames to count.
    let bytes = b"ID3\x04\x00\x00\x00\x00\x00\x00".to_vec();
    assert_eq!(
        probe_mp3(&bytes),
        Err(Mp3Error::CouldNotDetermineSampleFrameCount)
    );
}

/// One synthetic MPEG2 Layer-III frame: 112 kbps, 22050 Hz, 576 samples
/// per frame (`576*112000/(8*22050) = 365` bytes). `FF F3 B0` header:
/// MPEG2, Layer III, no CRC, 112 kbps, 22050 Hz, no padding.
fn mpeg2_layer3_22050_frame() -> Vec<u8> {
    let mut frame = vec![0u8; 365];
    frame[0] = 0xFF;
    frame[1] = 0xF3;
    frame[2] = 0xB0;
    frame
}

#[test]
fn java_count_frames_undercounts_mpeg2_stream() {
    // Java `SoundTranscoder.countFrames` steps 144*bitrate/rate = 731
    // bytes from each frame header, but an MPEG2 frame holds 576 samples
    // and is only 365 bytes. The step therefore lands mid-frame, resyncs
    // to the next header, and counts fewer frames than are actually
    // present; `DefineSound.sampleCount` is still frames*1152. This is a
    // rule of the Java walk, exercised on a fully synthetic stream.
    let java_step = 144 * 112_000 / 22_050; // 731
    let real_frame = 365;
    assert!(java_step > real_frame, "MPEG2 frame is half the Java step");

    let frame_count: u32 = 7;
    let mut bytes = Vec::new();
    for _ in 0..frame_count {
        bytes.extend_from_slice(&mpeg2_layer3_22050_frame());
    }
    let (info, _stripped) = probe_mp3(&bytes).expect("synthetic mpeg2 stream must probe");
    assert_eq!(info.sample_rate_hz, 22050);
    assert_eq!(info.rate_flag, 2);
    assert!(
        info.frames > 0 && info.frames < frame_count,
        "Java's oversized step must undercount the stream: {info:?}"
    );
    assert_eq!(info.sample_count, info.frames * 1152);
}

#[test]
fn define_sound_body_has_skip_header_and_format() {
    let bytes = three_frames();
    let (info, stripped) = probe_mp3(&bytes).expect("probe");
    let data = define_sound_data(stripped);
    assert_eq!(&data[..2], &[0, 0], "2-byte zero skip header");
    assert_eq!(&data[2..], bytes.as_slice());
    let sound = make_sound(5, &info, &data);
    assert_eq!(sound.id, 5);
    assert_eq!(sound.format.compression, swf::AudioCompression::Mp3);
    assert_eq!(sound.format.sample_rate, 44100);
    assert!(sound.format.is_16_bit);
    assert!(sound.format.is_stereo);
    assert_eq!(sound.num_samples, 3 * 1152);
    // Round-trip as a real DefineSound tag.
    let tags = vec![swf::Tag::DefineSound(sound), swf::Tag::ShowFrame];
    let header = flex_swf::roundtrip::test_header(swf::Compression::None);
    let original = flex_swf::roundtrip::encode(&header, &tags).expect("encode DefineSound");
    let mem = flex_swf::roundtrip::roundtrip_bytes(
        &original,
        &flex_swf::roundtrip::RoundTripOptions::default(),
    )
    .expect("round-trip DefineSound");
    assert_eq!(mem.reencoded, original);
    assert!(mem.tag_names.contains(&"DefineSound".to_string()));
    // Payload identity after re-parse.
    let buf = swf::decompress_swf(&mem.reencoded[..]).unwrap();
    let parsed = swf::parse_swf(&buf).unwrap();
    match &parsed.tags[0] {
        swf::Tag::DefineSound(back) => {
            assert_eq!(back.num_samples, 3 * 1152);
            assert_eq!(back.data, data.as_slice());
        }
        other => panic!("expected DefineSound, got {other:?}"),
    }
}
