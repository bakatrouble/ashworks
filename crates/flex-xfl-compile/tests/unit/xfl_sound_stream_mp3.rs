//! MP3 stream envelope pins (follow-up 80): envelopes
//! decode, bake, and re-encode via the workspace encoder;
//! round-trip probes decode the emitted blocks back with
//! nanomp3 and assert gain, seek/head priming seating,
//! trim/loop behavior, and malformed-envelope gates.

use super::xfl_sound_pkg::{mp3_frames, mp3_splice, mp3_tone};
use super::xfl_sound_stream_loop::blocks_of;
use super::xfl_sound_stream_pkg::trim_package;

/// Decode concatenated stream-block MP3 frames back to
/// interleaved i16 (nanomp3 round-trip probe).
fn decode_blocks(tags: &[swf::Tag<'_>]) -> (Vec<(u16, i16)>, Vec<i16>) {
    decode_blocks_at(tags, 44100)
}

fn decode_blocks_at(tags: &[swf::Tag<'_>], rate_hz: u32) -> (Vec<(u16, i16)>, Vec<i16>) {
    let mut headers = Vec::new();
    let mut joined = Vec::new();
    for data in blocks_of(tags) {
        headers.push((
            u16::from_le_bytes([data[0], data[1]]),
            i16::from_le_bytes([data[2], data[3]]),
        ));
        joined.extend_from_slice(&data[4..]);
    }
    let decoded = nanomp3::decode_all::<i16>(&joined);
    assert_eq!(decoded.sample_rate, rate_hz);
    (headers, decoded.samples)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "test windows hold a few thousand samples, far under f64 exact-integer range"
)]
fn rms(samples: &[i16]) -> f64 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    (sum / samples.len().max(1) as f64).sqrt()
}

#[test]
fn mp3_stream_envelope_bakes_and_reencodes() {
    // Stereo 440 Hz tone, envelope ramps silence->full over
    // the played span (mark44 == samples @44.1 kHz). The
    // re-encoded blocks decode back with audibly ramped
    // gain; the head/first block seat the encoder priming
    // (528) as SeekSamples.
    let mp3 = mp3_tone(44100, true, 22050, 440.0, 12000.0);
    let (dir, package, doc) = trim_package(
        "mp3-env",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        "",
        r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="0" level1="0"/><SoundEnvelopePoint mark44="5513" level0="32768" level1="32768"/></SoundEnvelope>"#,
        &[("bin/asset0.dat", &mp3)],
    );
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package)
        .expect("mp3 envelope lowers");
    let head = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::SoundStreamHead(h) | swf::Tag::SoundStreamHead2(h) => Some(h.clone()),
            _ => None,
        })
        .expect("stream head");
    assert_eq!(head.stream_format.compression, swf::AudioCompression::Mp3);
    assert_eq!(head.latency_seek, 528);
    let (headers, decoded) = decode_blocks(&tags);
    assert_eq!(headers[0].1, 528, "first block seats encoder priming");
    // Played span is 3 frames @24fps = 5513 samples/channel;
    // decoded (priming included) stays within a few frames.
    let per_channel = decoded.len() / 2;
    assert!(
        (4000..9000).contains(&per_channel),
        "decoded length {per_channel}"
    );
    let early = rms(&decoded[3000..6000]);
    let late = rms(&decoded[decoded.len() - 4000..]);
    assert!(
        late > 2.0 * early && late > 3000.0,
        "ramp: early {early:.0} late {late:.0}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_envelope_silence_and_full_gain() {
    // Single-point envelopes: zero gain decodes to near
    // silence; full gain preserves the tone.
    let mp3 = mp3_tone(44100, true, 22050, 440.0, 12000.0);
    for (tag, level, silent) in [
        ("mp3-env-zero", "0", true),
        ("mp3-env-full", "32768", false),
    ] {
        let envelope = format!(
            r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="{level}" level1="{level}"/></SoundEnvelope>"#
        );
        let (dir, package, doc) = trim_package(
            tag,
            r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
            "",
            &envelope,
            &[("bin/asset0.dat", &mp3)],
        );
        let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package)
            .expect("mp3 envelope lowers");
        let (_headers, decoded) = decode_blocks(&tags);
        let mid = rms(&decoded[4000..8000]);
        if silent {
            assert!(mid < 100.0, "zero gain near-silent: {mid:.0}");
        } else {
            assert!(mid > 3000.0, "full gain preserves tone: {mid:.0}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn mp3_stream_envelope_trim_and_loop_reencode() {
    // Trim [4410,13230) + repeat 2 + full-gain envelope:
    // sample-accurate trim on the encode route (first
    // block seek is only the encoder priming, no trim
    // skip), loop replication in the PCM domain.
    let mp3 = mp3_tone(44100, true, 22050, 440.0, 12000.0);
    let (dir, package, doc) = trim_package(
        "mp3-env-trimloop",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        r#"inPoint44="4410" outPoint44="13230" soundLoopMode="repeat" soundLoop="2""#,
        r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="32768" level1="32768"/></SoundEnvelope>"#,
        &[("bin/asset0.dat", &mp3)],
    );
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package)
        .expect("mp3 envelope trim/loop lowers");
    let (headers, decoded) = decode_blocks(&tags);
    assert_eq!(headers[0].1, 528);
    assert!(rms(&decoded[4000..8000]) > 3000.0, "trimmed tone preserved");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_envelope_mono_mpeg2_reencodes() {
    // Mono 22050 Hz (MPEG-2, 576-sample frames) full-gain
    // envelope: re-encoded blocks decode back to the tone.
    let mp3 = mp3_tone(22050, false, 11025, 440.0, 12000.0);
    let (dir, package, doc) = trim_package(
        "mp3-env-mono",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        "",
        r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="32768" level1="32768"/></SoundEnvelope>"#,
        &[("bin/asset0.dat", &mp3)],
    );
    let tags = flex_xfl_compile::lower_document_with_package(&doc, &[], &package)
        .expect("mono mp3 envelope lowers");
    let (headers, decoded) = decode_blocks_at(&tags, 22050);
    assert_eq!(headers[0].1, 528);
    assert!(rms(&decoded[1500..2500]) > 3000.0, "mono tone preserved");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_envelope_format_change_gates() {
    // FU80 permanent gate: mid-stream rate/channel changes
    // gate on the envelope route (decode/bake/re-encode
    // needs one declared-rate PCM domain; no reference
    // decode-domain semantics exist — see the FU80 note in
    // docs/workflow/xfl-compilation.md). Fixtures are
    // frame-verified mixed-format splices.
    let seg1 = mp3_tone(44100, true, 22050, 440.0, 12000.0);
    let rate_splice = mp3_splice(&seg1, &mp3_tone(22050, true, 11025, 440.0, 12000.0));
    let chan_splice = mp3_splice(&seg1, &mp3_tone(44100, false, 22050, 440.0, 12000.0));
    let rates: Vec<u32> = nanomp3::frames(&rate_splice)
        .map(|f| f.sample_rate)
        .collect();
    assert!(
        rates.contains(&44100) && rates.contains(&22050),
        "{rates:?}"
    );
    let chans: Vec<bool> = nanomp3::frames(&chan_splice)
        .map(|f| matches!(f.channels, nanomp3::Channels::Stereo))
        .collect();
    assert!(chans.contains(&true) && chans.contains(&false), "{chans:?}");
    assert!(nanomp3::decode_all::<i16>(&rate_splice).format_changed);
    assert!(nanomp3::decode_all::<i16>(&chan_splice).format_changed);
    let env = r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="32768" level1="32768"/></SoundEnvelope>"#;
    for (tag, payload) in [
        ("mp3-env-ratechange", rate_splice.as_slice()),
        ("mp3-env-chanchange", chan_splice.as_slice()),
    ] {
        let (dir, package, doc) = trim_package(
            tag,
            r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
            "",
            env,
            &[("bin/asset0.dat", payload)],
        );
        assert!(
            flex_xfl_compile::lower_document_with_package(&doc, &[], &package).is_none(),
            "{tag} gates"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn mp3_stream_plain_rate_change_gates() {
    // Plain route re-verified: prep_mp3's per-frame rate
    // gate rejects the same rate splice (whole-frame
    // pass-through cannot honor the head's declared rate).
    let seg1 = mp3_tone(44100, true, 22050, 440.0, 12000.0);
    let splice = mp3_splice(&seg1, &mp3_tone(22050, true, 11025, 440.0, 12000.0));
    let (dir, package, doc) = trim_package(
        "mp3-plain-ratechange",
        r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
        "",
        "",
        &[("bin/asset0.dat", &splice)],
    );
    assert!(
        flex_xfl_compile::lower_document_with_package(&doc, &[], &package).is_none(),
        "plain rate-change gates"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mp3_stream_envelope_malformed_gates() {
    // Invalid envelope points gate on the MP3 route too
    // (missing mark44; level out of range) via the shared
    // PCM bake validation.
    let mp3 = mp3_frames(2);
    for (tag, envelope) in [
        (
            "mp3-env-nomark",
            r#"<SoundEnvelope><SoundEnvelopePoint level0="32768" level1="32768"/></SoundEnvelope>"#,
        ),
        (
            "mp3-env-badlevel",
            r#"<SoundEnvelope><SoundEnvelopePoint mark44="0" level0="40000" level1="32768"/></SoundEnvelope>"#,
        ),
    ] {
        let (dir, package, doc) = trim_package(
            tag,
            r#"<DOMSoundItem name="beep.wav" soundDataHRef="bin/asset0.dat"/>"#,
            "",
            envelope,
            &[("bin/asset0.dat", &mp3)],
        );
        assert!(
            flex_xfl_compile::lower_document_with_package(&doc, &[], &package).is_none(),
            "{tag} gates"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
